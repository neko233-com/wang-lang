//! Interpreter-side FFI binding.
//!
//! The native AOT path resolves exports through the runtime thunk; this module
//! gives the interpreter a narrower checked call surface. Library
//! loading goes through the cross-platform loader in `ffi_loader`
//! (Windows `LoadLibraryW`/`GetProcAddress`/`FreeLibrary`, Unix
//! `dlopen`/`dlsym`/`dlclose`). The host ABI is selected by the target Rust
//! target: Win64 on Windows x64, System V AMD64 on Linux x86_64, AAPCS64 on
//! ARM64; the slot model lives in `ffi_abi`.
//!
//! Library declarations accept signed and unsigned integer, floating-point
//! and ptr slots. Only a return may be void. Buffer/view arguments can bind
//! to a ptr parameter. Bare host callbacks have their own value contract.
//! A VM DLL import uses exact zero/one-argument integer and pointer slots,
//! with void permitted as a result. Windows x64 MSVC also supports both
//! floating widths at that same arity, and a fixed pair of numeric slots
//! (int32/uint32/int64/uint64/float32/float64) with a numeric result in that
//! same set or void. Native lowering has its own positional ABI adapter.
//! Neither changes the raw pointer API.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use crate::checker::FnDef;
use crate::interp::RuntimeError;
use crate::source::Span;
use crate::types::Type;
use crate::value::Value;

use crate::ffi_loader;

mod signature;
mod vm_import;
pub(crate) use signature::{declaration_error, library_name_error, LIBRARY_NAME_CODE};

type R<T> = Result<T, RuntimeError>;

/// Module-policy capability token for the host boundary: an `extern` host
/// callback or a bound dynamic-library (DLL) import. A restricted policy must
/// list `Ffi` before a checked program may declare or call either form.
pub const FFI_CAPABILITY: &str = "Ffi";

/// Module-policy capability token for the raw native pointer surface: `Ptr.*`
/// allocation/dereference/call thunks and `Lib.Open`/`Lib.Sym`/`Lib.Close`
/// dynamic-symbol resolution. A restricted policy must list `NativePointer`
/// before a checked program may use either root.
pub const NATIVE_POINTER_CAPABILITY: &str = "NativePointer";

/// Map a builtin root namespace to its policy token. Raw pointer roots are
/// admitted under the dedicated native-pointer token instead of their root
/// spelling; every other root keeps its own module token.
pub fn root_capability(root: &str) -> &str {
    match root {
        "Ptr" | "Lib" => NATIVE_POINTER_CAPABILITY,
        other => other,
    }
}

fn err(module: usize, span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(module, span, message)
}

/// Maximum scalar arguments a single FFI call may carry.
///
/// This bounds packing storage, not the calling convention. The independent
/// floating-point cap below is also enforced; mixed-lane parity is separate.
pub const MAX_ARGS: usize = 14;
/// Maximum floating-point arguments; any ABI in this module exposes at most 8.
pub const MAX_FLOAT_ARGS: usize = 8;
struct ProcCache {
    procs: HashMap<String, usize>,
}

fn proc_cache() -> &'static Mutex<ProcCache> {
    static CACHE: OnceLock<Mutex<ProcCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ProcCache { procs: HashMap::new() }))
}

/// Resolve a dynamic-library export to its raw machine address (used by
/// `ptr.resolve` and the extern thunk).
pub(crate) fn require_external_c(module:usize,span:Span)->R<()> {
    match std::env::var_os("CWANG") {
        None=>Err(err(module,span,"external C FFI requires CWANG=1")),
        Some(mode) if mode=="1"=>Ok(()),
        Some(mode) if mode=="0"=>Err(err(module,span,"external C FFI requires CWANG=1")),
        _=>Err(err(module,span,"CWANG must be exactly 0 or 1")),
    }
}
pub fn resolve_export(dll: &str, fn_name: &str) -> R<usize> {
    require_external_c(0,Span::default())?;
    let key = format!("{}!{}", dll, fn_name);
    if let Some(addr) = proc_cache().lock().unwrap().procs.get(&key) {
        return Ok(*addr);
    }
    let handle = ffi_loader::open(dll)?;
    let addr = ffi_loader::sym(handle, dll, fn_name)?;
    proc_cache().lock().unwrap().procs.insert(key, addr);
    Ok(addr)
}

/// Recheck the imported signature before constructing a target-specific
/// adapter. This checks the declared binding, not availability of a symbol.
pub fn validate_dll_signature(f: &FnDef) -> Result<(), String> {
    if let Some(reason) = f.dll.as_deref().and_then(library_name_error) {
        return Err(reason.into());
    }
    signature::binding(f).map(|_| ())
}

/// Return the raw machine address an argument carries when it binds to a C
/// pointer. `Ptr` passes through; a `byte[]`/`memview` exposes the backing
/// buffer's address zero-copy (no clone), with the `MemView` offset applied.
pub fn value_ffi_ptr(v: &Value, module: usize, span: Span) -> R<u64> {
    match v {
        Value::Ptr(p) => Ok(*p),
        Value::Bytes(b) => Ok(b.borrow().as_ptr() as u64),
        Value::MemView(m) => Ok(m.data.borrow().as_ptr() as u64 + m.offset as u64),
        other => Err(err(module, span, format!("expected pointer/byte[], found `{}`", other.type_name()))),
    }
}

/// Call the bound dynamic-library export under the host ABI.
pub fn call_dll(f: &FnDef, args: &[Value], span: Span) -> R<Value> {
    require_external_c(f.module,span)?;
    let dll = f.dll.as_deref().ok_or_else(|| {
        err(f.module, span, format!("extern function `{}` has no library binding", f.name))
    })?;
    vm_import::call(f, dll, args, span)
}

/// The raw pointer API admits explicit register-sized integer, pointer and
/// float64 arguments. For a declared narrow or aggregate ABI use a typed
/// external binding; a raw value is not a signature discovery mechanism.
#[derive(Clone, Copy)]
enum RawArg {
    I64(i64),
    U64(u64),
    F64(f64),
    Pointer(*mut c_void),
}

/// Return convention for a raw function-pointer call.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RawRet {
    I32,
    I64,
    F64,
    Ptr,
    Void,
}

enum RawPlan {
    Empty,
    Single(RawArg),
    Pair(RawArg, RawArg),
    Triple(RawArg, RawArg, RawArg),
    Signed(Vec<i64>),
    Unsigned(Vec<u64>),
    Floats(Vec<f64>),
    Pointers(Vec<*mut c_void>),
}

/// Validate arity and value classes before constructing any machine call.
/// No argument reordering, synthesized slots, variadic call or guessed type.
fn prepare_raw(args: &[Value], module: usize, span: Span) -> R<RawPlan> {
    if args.len() > MAX_ARGS {
        return Err(err(module, span, format!(
            "ptr.call: more than {} arguments (unsupported)", MAX_ARGS)));
    }
    let mut prepared = Vec::with_capacity(args.len());
    for v in args {
        prepared.push(match v {
            Value::Int(i) => RawArg::I64(*i),
            Value::UInt(u) => RawArg::U64(*u),
            Value::Float(f) => RawArg::F64(*f),
            Value::Ptr(p) => RawArg::Pointer(*p as *mut c_void),
            Value::Bytes(_) | Value::MemView(_) => return Err(err(module, span,
                "ptr.call: raw byte[]/memview arguments are unsupported; use an explicitly owned pointer")
                .with_code("E_FFI_VM_ABI")),
            _ => return Err(err(module, span, "ptr.call: expected an integer, float64 or pointer argument")),
        });
    }
    let float_count = prepared.iter().filter(|v| matches!(v, RawArg::F64(_))).count();
    if float_count > MAX_FLOAT_ARGS {
        return Err(err(module, span, format!(
            "ptr.call: more than {} floating-point arguments (unsupported)", MAX_FLOAT_ARGS)));
    }
    match prepared.as_slice() {
        [] => Ok(RawPlan::Empty),
        [a] => Ok(RawPlan::Single(*a)),
        [a, b] => Ok(RawPlan::Pair(*a, *b)),
        [a, b, c] => Ok(RawPlan::Triple(*a, *b, *c)),
        _ => {
            // Longer heterogeneous signatures are not yet supported by the VM.
            // Treat the raw argument slots distinctly even when the ABI puts
            // two types in the same register class.
            macro_rules! homogeneous {
                ($variant:ident, $plan:ident) => {
                    if prepared.iter().all(|v| matches!(v, RawArg::$variant(_))) {
                        return Ok(RawPlan::$plan(prepared.iter().filter_map(|v|
                            if let RawArg::$variant(x) = v { Some(*x) } else { None }
                        ).collect()));
                    }
                };
            }
            homogeneous!(I64, Signed);
            homogeneous!(U64, Unsigned);
            homogeneous!(F64, Floats);
            homogeneous!(Pointer, Pointers);
            Err(err(module, span, "ptr.call: VM mixed argument signatures above three are unsupported")
                .with_code("E_FFI_VM_ABI"))
        }
    }
}

macro_rules! with_raw_arg {
    ($arg:expr, $v:ident => $body:expr) => {
        match $arg {
            RawArg::I64($v) => $body,
            RawArg::U64($v) => $body,
            RawArg::F64($v) => $body,
            RawArg::Pointer($v) => $body,
        }
    };
}

unsafe fn raw_one<A, Ret>(address: usize, a: A) -> Ret {
    let f: unsafe extern "system" fn(A) -> Ret = unsafe { std::mem::transmute(address) };
    unsafe { f(a) }
}
unsafe fn raw_two<A, B, Ret>(address: usize, a: A, b: B) -> Ret {
    let f: unsafe extern "system" fn(A, B) -> Ret = unsafe { std::mem::transmute(address) };
    unsafe { f(a, b) }
}
unsafe fn raw_three<A, B, C, Ret>(address: usize, a: A, b: B, c: C) -> Ret {
    let f: unsafe extern "system" fn(A, B, C) -> Ret = unsafe { std::mem::transmute(address) };
    unsafe { f(a, b, c) }
}

macro_rules! raw_arg_type {
    ($value:expr, $ty:ty) => { $ty };
}
macro_rules! call_raw_homogeneous {
    ($address:expr, $arg:ty, $ret:ty; $($value:expr),+) => {{
        let f: unsafe extern "system" fn($(raw_arg_type!($value, $arg)),+) -> $ret =
            unsafe { std::mem::transmute($address) };
        unsafe { f($($value),+) }
    }};
}

unsafe fn raw_homogeneous<Arg: Copy, Ret>(address: usize, args: &[Arg]) -> Ret {
    match args {
        [a0, a1, a2, a3] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3),
        [a0, a1, a2, a3, a4] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4),
        [a0, a1, a2, a3, a4, a5] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5),
        [a0, a1, a2, a3, a4, a5, a6] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6),
        [a0, a1, a2, a3, a4, a5, a6, a7] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7),
        [a0, a1, a2, a3, a4, a5, a6, a7, a8] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7, *a8),
        [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7, *a8, *a9),
        [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7, *a8, *a9, *a10),
        [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7, *a8, *a9, *a10, *a11),
        [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7, *a8, *a9, *a10, *a11, *a12),
        [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13] => call_raw_homogeneous!(address, Arg, Ret; *a0, *a1, *a2, *a3, *a4, *a5, *a6, *a7, *a8, *a9, *a10, *a11, *a12, *a13),
        // Only prepare_raw constructs the longer homogeneous plans.
        _ => unreachable!("validated raw homogeneous argument count"),
    }
}

unsafe fn invoke_raw<Ret>(address: usize, plan: RawPlan) -> Ret {
    match plan {
        RawPlan::Empty => {
            let f: unsafe extern "system" fn() -> Ret = unsafe { std::mem::transmute(address) };
            unsafe { f() }
        }
        RawPlan::Single(a) => with_raw_arg!(a, av => unsafe { raw_one(address, av) }),
        RawPlan::Pair(a, b) => with_raw_arg!(a, av => with_raw_arg!(b, bv =>
            unsafe { raw_two(address, av, bv) })),
        RawPlan::Triple(a, b, c) => with_raw_arg!(a, av => with_raw_arg!(b, bv =>
            with_raw_arg!(c, cv => unsafe { raw_three(address, av, bv, cv) }))),
        RawPlan::Signed(xs) => unsafe { raw_homogeneous(address, &xs) },
        RawPlan::Unsigned(xs) => unsafe { raw_homogeneous(address, &xs) },
        RawPlan::Floats(xs) => unsafe { raw_homogeneous(address, &xs) },
        RawPlan::Pointers(xs) => unsafe { raw_homogeneous(address, &xs) },
    }
}

/// Invoke a raw pointer under the host ABI. The caller must supply an
/// address matching the exact raw slot types, order, arity and result.
/// This API remains external-FFI opt-in; null or unsupported calls refuse
/// before any foreign effect. It does not discover a C declaration.
///
/// # Safety
/// For an admitted, non-null call, the caller must ensure the address is a
/// live function with precisely the selected system ABI, arguments and result.
/// Pointer arguments must have valid provenance, alignment, bounds, lifetime
/// and ownership for the foreign operation. Foreign code must not unwind
/// through Wang or invalidate live VM state. Validation does not establish
/// foreign pointer validity. Raw borrowed byte[]/memview values are refused.
pub unsafe fn call_raw(addr: usize, args: &[Value], ret: RawRet, module: usize, span: Span) -> R<Value> {
    require_external_c(module, span)?;
    if addr == 0 {
        return Err(err(module, span, "ptr.call: null function pointer"));
    }
    let plan = prepare_raw(args, module, span)?;
    // SAFETY: the admitted raw signature is exact; foreign address and
    // pointer validity are the unsafe caller's contract, not inferred here.
    unsafe {
        Ok(match ret {
            RawRet::I32 => Value::Int(invoke_raw::<i32>(addr, plan) as i64),
            RawRet::I64 => Value::Int(invoke_raw::<i64>(addr, plan)),
            RawRet::F64 => Value::Float(invoke_raw::<f64>(addr, plan)),
            RawRet::Ptr => Value::ptr(invoke_raw::<*mut c_void>(addr, plan) as u64),
            RawRet::Void => {
                invoke_raw::<()>(addr, plan);
                Value::Void
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "system" fn sum14(
        a: i64, b: i64, c: i64, d: i64, e: i64, f: i64, g: i64,
        h: i64, i: i64, j: i64, k: i64, l: i64, m: i64, n: i64,
    ) -> i64 {
        a + b + c + d + e + f + g + h + i + j + k + l + m + n
    }

    extern "system" fn raw_i32() -> i32 { -73 }
    extern "system" fn raw_float(x: f64) -> f64 { x * 3.0 }
    extern "system" fn raw_pair(a: u64, b: f64) -> f64 { a as f64 - b }
    extern "system" fn raw_pointer(p: *mut c_void, delta: i64, scale: f64) {
        // Only the exact fixture's live i64 pointer is supplied.
        unsafe { *p.cast::<i64>() += delta * scale as i64; }
    }
    extern "system" fn raw_identity(p: *mut c_void) -> *mut c_void { p }
    extern "system" fn raw_four(a: i64, b: i64, c: i64, d: i64) -> i64 {
        a + 10*b + 100*c + 1000*d
    }

    #[test]
    fn raw_vm_exact_abi_shapes_and_refusal() {
        const ISOLATED: &str = "WANG_TEST_RAW_EXACT_ABI";
        if std::env::var_os(ISOLATED).is_none() {
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "ffi::tests::raw_vm_exact_abi_shapes_and_refusal"])
                .env(ISOLATED, "1").env("CWANG", "1").output().unwrap();
            let log = String::from_utf8_lossy(&result.stdout);
            assert!(result.status.success() && log.contains("1 passed; 0 failed"), "{log}");
            return;
        }
        let span = Span::default();
        // SAFETY: only the fixture's exact system signatures or null are called.
        let call = |addr, args: &[Value], ret| unsafe { call_raw(addr, args, ret, 0, span) };
        assert!(matches!(call(raw_i32 as *const () as usize, &[], RawRet::I32).unwrap(), Value::Int(-73)));
        assert!(matches!(call(raw_float as *const () as usize, &[Value::Float(2.5)], RawRet::F64).unwrap(),
            Value::Float(n) if n == 7.5));
        assert!(matches!(call(raw_pair as *const () as usize, &[Value::UInt(9), Value::Float(2.5)], RawRet::F64).unwrap(),
            Value::Float(n) if n == 6.5));
        let mut value = 7i64;
        let address = (&mut value as *mut i64) as u64;
        assert!(matches!(call(raw_identity as *const () as usize, &[Value::ptr(address)], RawRet::Ptr).unwrap(),
            Value::Ptr(p) if p == address));
        assert!(matches!(call(raw_pointer as *const () as usize,
            &[Value::ptr(address), Value::Int(3), Value::Float(2.0)], RawRet::Void).unwrap(), Value::Void));
        assert_eq!(value, 13);
        let same = [Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)];
        assert!(matches!(call(raw_four as *const () as usize, &same, RawRet::I64).unwrap(), Value::Int(4321)));
        // Negative shape tests exercise the exact admission function without
        // ever manufacturing an invalid callable address.
        let mixed = [Value::Int(1), Value::UInt(2), Value::Float(3.0), Value::Int(4)];
        assert!(prepare_raw(&mixed, 0, span).err().unwrap().message.contains("mixed argument"));
        assert!(prepare_raw(&vec![Value::Int(1); MAX_ARGS + 1], 0, span).is_err());
        assert!(prepare_raw(&vec![Value::Float(1.0); MAX_FLOAT_ARGS + 1], 0, span).is_err());
        assert!(prepare_raw(&[Value::Void], 0, span).is_err());
        let bytes = Value::bytes(vec![7u8]);
        let Value::Bytes(data) = &bytes else { unreachable!() };
        let view = Value::memview(data.clone(), 0, 1);
        for value in [&bytes, &view] {
            assert!(prepare_raw(std::slice::from_ref(value), 0, span).err().unwrap()
                .message.contains("raw byte[]/memview arguments are unsupported"));
        }
        assert_eq!(data.borrow().as_slice(), &[7u8]);
        assert!(call(0, &[], RawRet::Void).unwrap_err().message.contains("null function pointer"));
    }

    #[test]
    fn raw_call_forwards_fourteen_integer_arguments() {
        let args: Vec<Value> = (1i64..=14).map(Value::Int).collect();
        // External FFI is opt-in. Exercise both stock refusal and the exact
        // hosted ABI without mutating process-global environment in parallel tests.
        const ISOLATED: &str = "WANG_TEST_RAW_CALL_CWANG";
        if std::env::var_os(ISOLATED).is_none() {
            for mode in ["0", "1"] {
                let result = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "ffi::tests::raw_call_forwards_fourteen_integer_arguments"])
                    .env(ISOLATED, "1")
                    .env("CWANG", mode)
                    .output().unwrap();
                let log = String::from_utf8_lossy(&result.stdout);
                assert!(result.status.success() && log.contains("1 passed; 0 failed"), "{log}");
            }
            return;
        }
        if std::env::var_os("CWANG").is_some_and(|value| value == "0") {
            // SAFETY: the fixture exactly matches the raw signature, and stock refuses before calling.
            let error = unsafe { call_raw(sum14 as *const () as usize, &args, RawRet::I64, 0, Span::default()) }
                .unwrap_err();
            assert_eq!(error.message, "external C FFI requires CWANG=1");
            return;
        }
        assert_eq!(std::env::var("CWANG").as_deref(), Ok("1"));
        // SAFETY: sum14 is a live, exact fourteen-i64 system ABI fixture.
        let got = unsafe { call_raw(sum14 as *const () as usize, &args, RawRet::I64, 0, Span::default()) }
            .expect("14 integer arguments must be supported");
        match got {
            Value::Int(v) => assert_eq!(v, 105),
            other => panic!("expected Int(105), got {:?}", other),
        }
    }
}
