//! `Build` / `CheckedProject` → `wanglib/2`。P1 切片：
//!
//! - 镜像包含所有模块（`TypeHandle == module id`）与标量签名的顶层自由函数（ABI = WyABI v1）；
//! - 可由标量寄存器图标量降低的函数写入 WBC 字节码并得到 `code: Some(...)`；
//! - 其余函数保留为 `code: None`（AOT-only）或被列出原因，绝不静默错译；
//! - 每个字节码方法按类型格生成精确 safepoint 栈图，引用槽与标量槽逐一标注；
//! - 导出 = `is_pub` 且已降到字节码的方法（公共 API 即热更边界）。

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::checker::{CheckedProject, FnDef};
use crate::driver::Build;
use crate::hybrid::abi::{
    AbiScalar, AbiSignature, AbiType, FieldHandle, ImageId, MethodHandle, TypeHandle,
    STRING_TYPE_HANDLE,
};
use crate::hybrid::bytecode::CodeUnit;
use crate::hybrid::container::{
    Lib2Error, Lib2Image, WbcSchemaDefaultEntry, WbcSchemaDefaultValue, WbcSchemaFieldIdentity,
    WbcSchemaIdentity,
};
use crate::hybrid::image::{
    compute_struct_layout, layout_hash, CodeRef, ExportEntry, ExportKind, FieldDef,
    FieldLayoutInput, MethodDef, MethodFlags, TypeDef, TypeKind, TypeLayout, TypeRef, WangImage,
    WANGMETA_VERSION,
};
use crate::hybrid::bytecode::PoolConst;
use crate::hybrid::lower::{lower_scalar_graph_mapped, CallTarget, LowerMaps};
use crate::hybrid::program::{
    FunctionEntry, GlobalEntry, ModuleEntry, ProgramConst, TypeEntry as ProgramTypeEntry,
    WbcProgram,
};
use crate::hybrid::stackmap::{Safepoint, SlotKind, StackMap, ANY_TYPE};
use crate::types::{FixedArrayElement, FloatTy, IntTy, Type, UIntTy};
use crate::wanglib::ArchiveTarget;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnloweredFunction {
    pub key: String,
    pub reason: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BuildReport {
    /// 已进入字节码单元的函数 key（顺序即代码下标）。
    pub lowered: Vec<String>,
    /// 有标量签名但未降低的函数（保留为 AOT-only / 或被上级调用方引用时拒绝）。
    pub aot_only: Vec<UnloweredFunction>,
    /// 签名超出标量范围、未写入镜像的顶层函数数量。
    pub skipped_functions: usize,
    /// Number of final methods linked from this same fresh graph's provisional scalar lowering.
    pub reused_scalar_lowering: usize,
}

pub(crate) fn scalar_of_type(ty: &Type) -> Option<(TypeRef, AbiType)> {
    Some(match ty {
        Type::Bool => (TypeRef::Bool, AbiType::Scalar(AbiScalar::Bool)),
        Type::Int(i) => {
            let (t, s) = match i {
                IntTy::I8 => (TypeRef::I8, AbiScalar::I8),
                IntTy::I16 => (TypeRef::I16, AbiScalar::I16),
                IntTy::I32 => (TypeRef::I32, AbiScalar::I32),
                IntTy::I64 => (TypeRef::I64, AbiScalar::I64),
            };
            (t, AbiType::Scalar(s))
        }
        Type::UInt(u) => {
            let (t, s) = match u {
                UIntTy::U8 => (TypeRef::U8, AbiScalar::U8),
                UIntTy::U16 => (TypeRef::U16, AbiScalar::U16),
                UIntTy::U32 => (TypeRef::U32, AbiScalar::U32),
                UIntTy::U64 => (TypeRef::U64, AbiScalar::U64),
            };
            (t, AbiType::Scalar(s))
        }
        Type::Float(FloatTy::F32) => (TypeRef::F32, AbiType::Scalar(AbiScalar::F32)),
        Type::Float(FloatTy::F64) => (TypeRef::F64, AbiType::Scalar(AbiScalar::F64)),
        Type::Enum(_) => (TypeRef::I64, AbiType::Scalar(AbiScalar::I64)),
        Type::PayloadEnum(_) => (TypeRef::I64, AbiType::Scalar(AbiScalar::I64)),
        Type::Str => (TypeRef::Ref(STRING_TYPE_HANDLE), AbiType::Ref),
        _ => return None,
    })
}

fn signature_type_ref(
    ty: &Type,
    type_handles: &HashMap<String, TypeHandle>,
) -> Option<(TypeRef, AbiType)> {
    if let Some(pair) = scalar_of_type(ty) {
        return Some(pair);
    }
    match ty {
        Type::InlineSum(layout) if layout.has_nested()=>Some((TypeRef::NestedSum(layout.code()),AbiType::NestedSum(layout.code()))),
        Type::Fn(..)=>{let code=crate::ir::delegate::DelegateSig::from_type(ty)?.code();Some((TypeRef::Delegate(code),AbiType::Delegate(code)))},
        Type::ScopedCallable(_)|Type::OwnedCallable(_)=>{let code=crate::ir::scoped_callable::ScopedCallableSig::from_type(ty)?.code();Some((TypeRef::ScopedCallable(code),AbiType::ScopedCallable(code)))},
        Type::Struct(key) => {
            let handle = *type_handles.get(key)?;
            Some((TypeRef::Ref(handle), AbiType::Ref))
        }
        Type::Any
        | Type::Json
        | Type::Bytes
        | Type::MemView
        | Type::Int32x4
        | Type::Float32x4
        | Type::Task
        | Type::TaskResult(_)
        | Type::AsyncTask(_)
        | Type::Cancellation
        | Type::Channel(_)
        | Type::InlineSum(_)
        | Type::RcOption(_)
        | Type::Rc(_)
        | Type::Arc(_)
        | Type::Weak(_)
        | Type::Arena
        | Type::ArenaRef(_)
        | Type::Array(_)
        | Type::List(_)
        | Type::ReadOnlyList(_)
        | Type::Map(_, _)
        | Type::ReadOnlyMap(_, _)
        | Type::Set(_)
        | Type::ReadOnlySet(_)
        | Type::Queue(_) => Some((TypeRef::Ref(TypeHandle(0)), AbiType::Ref)),
        _ => None,
    }
}

fn fixed_element_type_ref(
    element: &FixedArrayElement,
    type_handles: &HashMap<String, TypeHandle>,
) -> Option<TypeRef> {
    Some(match element {
        FixedArrayElement::Int32 => TypeRef::I32,
        FixedArrayElement::Int64 => TypeRef::I64,
        FixedArrayElement::UInt32 => TypeRef::U32,
        FixedArrayElement::UInt64 => TypeRef::U64,
        FixedArrayElement::Float32 => TypeRef::F32,
        FixedArrayElement::Record(key) => TypeRef::Ref(*type_handles.get(key)?),
    })
}

fn value_field_type_ref(
    ty: &Type,
    type_handles: &HashMap<String, TypeHandle>,
) -> Option<TypeRef> {
    Some(match ty {
        Type::Int(IntTy::I32) => TypeRef::I32,
        Type::Int(IntTy::I64) => TypeRef::I64,
        Type::UInt(UIntTy::U32) => TypeRef::U32,
        Type::UInt(UIntTy::U64) => TypeRef::U64,
        Type::Float(FloatTy::F32) => TypeRef::F32,
        Type::Struct(key) => TypeRef::Ref(*type_handles.get(key)?),
        Type::FixedFieldArray(shape) => TypeRef::FixedArray(
            Box::new(fixed_element_type_ref(&shape.element, type_handles)?),
            shape.count() as u32,
        ),
        _ => return None,
    })
}

fn field_type_ref(
    ty: &Type,
    type_handles: &HashMap<String, TypeHandle>,
) -> TypeRef {
    match signature_type_ref(ty, type_handles) {
        Some((r, _)) => r,
        None => TypeRef::Ref(TypeHandle(0)),
    }
}

pub(crate) fn field_layout(ty: &TypeRef) -> FieldLayoutInput {
    match ty {
        TypeRef::NestedSum(_) | TypeRef::ScopedCallable(_) | TypeRef::Delegate(_) | TypeRef::Ref(_) | TypeRef::Array(_) | TypeRef::FixedArray(_, _) | TypeRef::Generic(_) => {
            FieldLayoutInput { size: 8, align: 8, is_ref: true }
        }
        TypeRef::Bool | TypeRef::I8 | TypeRef::U8 => {
            FieldLayoutInput { size: 1, align: 1, is_ref: false }
        }
        TypeRef::I16 | TypeRef::U16 => FieldLayoutInput { size: 2, align: 2, is_ref: false },
        TypeRef::I32 | TypeRef::U32 | TypeRef::F32 => {
            FieldLayoutInput { size: 4, align: 4, is_ref: false }
        }
        TypeRef::I64 | TypeRef::U64 | TypeRef::F64 => {
            FieldLayoutInput { size: 8, align: 8, is_ref: false }
        }
        TypeRef::Void => FieldLayoutInput { size: 8, align: 8, is_ref: false },
    }
}

fn type_ref_offset_size(ty: &TypeRef) -> (u32, u32) {
    let l = field_layout(ty);
    (l.size, l.align)
}

fn signature_of(
    project: &CheckedProject,
    type_handles: &HashMap<String, TypeHandle>,
    f: &FnDef,
    receiver: Option<TypeHandle>,
) -> Option<(Vec<TypeRef>, TypeRef, AbiSignature)> {
    signature_of_kind(project, type_handles, f, receiver, false)
}

fn signature_of_decl(
    project: &CheckedProject,
    type_handles: &HashMap<String, TypeHandle>,
    f: &FnDef,
    receiver: TypeHandle,
) -> Option<(Vec<TypeRef>, TypeRef, AbiSignature)> {
    signature_of_kind(project, type_handles, f, Some(receiver), true)
}

fn signature_of_kind(
    project: &CheckedProject,
    type_handles: &HashMap<String, TypeHandle>,
    f: &FnDef,
    receiver: Option<TypeHandle>,
    declaration: bool,
) -> Option<(Vec<TypeRef>, TypeRef, AbiSignature)> {
    let class_mut=!declaration&&receiver.is_none()&&crate::ir::wbc_class_mut_formals(project,f);
    let class_take=!declaration&&receiver.is_none()&&crate::ir::wbc_class_take_formals(project,f);
    if (!declaration && !f.is_extern && f.body.is_none())
        || !f.type_params.is_empty()
        || (!f.take_params.is_empty()&&!class_take)
        || (!f.mutable_params.is_empty()&&!class_mut
            && !f.mutable_params.iter().all(|&i| {
                matches!(f.params.get(i), Some((_, Type::MemView | Type::Bytes)))
            }))
    {
        return None;
    }
    let _ = project;
    let nested=std::iter::once(&f.ret).chain(f.params.iter().map(|(_,ty)|ty)).any(|ty|ty.direct_inline_sum().is_some_and(crate::types::InlineSum::has_nested));
    let lane=|ty:&Type|{if nested {if let Some(layout)=ty.direct_inline_sum().filter(|layout|layout.private_scalar_sum_boundary()){return Some((TypeRef::NestedSum(layout.code()),AbiType::NestedSum(layout.code())));}} signature_type_ref(ty,type_handles)};
    let mut refs = Vec::with_capacity(f.params.len() + usize::from(receiver.is_some()));
    let mut abi_params = Vec::with_capacity(refs.capacity());
    if let Some(handle) = receiver {
        refs.push(TypeRef::Ref(handle));
        abi_params.push(AbiType::Ref);
    }
    for (slot,(_, ty)) in f.params.iter().enumerate() {
        let (r,a)=if class_take&&f.take_params.binary_search(&slot).is_ok(){
            let Type::Struct(key)=ty else{return None;};let nominal=*type_handles.get(key)?;
            (TypeRef::Ref(nominal),AbiType::PrivateClassTake(nominal))
        }else if class_mut&&f.mutable_params.binary_search(&slot).is_ok(){
            let Type::Struct(key)=ty else{return None;};let nominal=*type_handles.get(key)?;
            (TypeRef::Ref(nominal),AbiType::PrivateClassMut(nominal))
        }else if super::channel_field::source_kind(ty)==Some(super::channel_field::Kind::String)
            &&super::channel_field::string_flow(project).parameters.contains(&(f.key.clone(),slot)){
            (TypeRef::Ref(super::channel_field::PARAM_STRING_CHANNEL),AbiType::Ref)
        }else{lane(ty)?};
        refs.push(r);
        abi_params.push(a);
    }
    let (ret_ref, ret_abi) = if f.ret == Type::Void {
        (TypeRef::Void, AbiType::Void)
    } else {
        lane(&f.ret)?
    };
    Some((refs, ret_ref, AbiSignature::new(abi_params, ret_abi)))
}

fn top_level_key(f: &FnDef) -> bool {
    f.key == format!("m{}::{}", f.module, f.name)
}

fn class_owner_key(f: &FnDef) -> Option<String> {
    let rest = f.key.strip_prefix(&format!("m{}::", f.module))?;
    let (owner, method) = rest.rsplit_once("::")?;
    if owner.is_empty() || method.is_empty() || f.name != format!("{owner}.{method}") {
        return None;
    }
    Some(format!("m{}::{owner}", f.module))
}

fn is_class_method(f: &FnDef) -> bool {
    class_owner_key(f).is_some()
}

fn is_candidate(f: &FnDef) -> bool {
    top_level_key(f) || is_class_method(f)
}

fn global_reg_code(ty: &Type) -> Option<u8> {
    Some(match ty {
        Type::Int(IntTy::I32) | Type::UInt(UIntTy::U32) => 0,
        Type::Int(IntTy::I64) | Type::UInt(UIntTy::U64) | Type::Bool | Type::Enum(_) => 1,
        Type::Float(FloatTy::F64) => 2,
        Type::Int(IntTy::I8) => 4,
        Type::Int(IntTy::I16) => 5,
        Type::UInt(UIntTy::U8) => 6,
        Type::UInt(UIntTy::U16) => 7,
        Type::Float(FloatTy::F32) => 8,
        Type::Any
        | Type::Str
        | Type::Fn(_, _)
        | Type::Struct(_)
        | Type::Bytes
        | Type::MemView
        | Type::Int32x4
        | Type::Float32x4
        | Type::Task
        | Type::TaskResult(_)
        | Type::AsyncTask(_)
        | Type::Cancellation
        | Type::Channel(_)
        | Type::Rc(_)
        | Type::Arc(_)
        | Type::Weak(_)
        | Type::Arena
        | Type::ArenaRef(_)
        | Type::Array(_)
        | Type::List(_)
        | Type::ReadOnlyList(_)
        | Type::Map(_, _)
        | Type::ReadOnlyMap(_, _)
        | Type::Set(_)
        | Type::ReadOnlySet(_)
        | Type::Queue(_)
        | Type::Json => 3,
        Type::InlineSum(layout) if layout.has_owned_payload() => 3,
        _ => return None,
    })
}


// This template belongs to one fresh CheckedProject/one lower_candidates
// invocation. The candidate token is NOT a persistent or cross-project symbol.
struct ScalarTemplate {
    code: crate::hybrid::bytecode::MethodCode,
    relocations: Vec<(usize, String)>,
}
fn scalar_template_function(f: &FnDef) -> bool {
    let scalar = |ty: &Type| matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(FloatTy::F64) | Type::Void);
    top_level_key(f) && f.name != "main" && !f.is_extern && !f.is_async
        && f.type_params.is_empty() && f.generic_instance.is_none()
        && f.annotations.is_empty() && f.take_params.is_empty() && f.mutable_params.is_empty()
        && scalar(&f.ret) && f.params.iter().all(|(_, ty)| scalar(ty))
}
impl ScalarTemplate {
    fn extract(
        mut code: crate::hybrid::bytecode::MethodCode,
        expected: &[String],
        candidates: &[String],
    ) -> Option<Self> {
        use crate::hybrid::bytecode::{Op, RegType};
        let scalar = |ty: &RegType| !matches!(ty, RegType::Ref);
        if code.code.len() > 8192 || code.pool.len() > 256 || expected.len() > 64
            || !code.handlers.is_empty() || !scalar(&code.sig.ret)
            || !code.sig.params.iter().all(scalar)
            || !code.pool.iter().all(|p| matches!(p, PoolConst::I64(_) | PoolConst::F64(_))) {
            return None;
        }
        let mut relocations = Vec::new();
        for (pc, ins) in code.code.iter_mut().enumerate() {
            // Exhaustive allowlist for the method-local numeric/control lane.
            // Unknown ops, graph-local metadata and host effects never enter.
            match ins.op {
                Op::CallLocal => {
                    let key = candidates.get(ins.imm as usize)?;
                    if expected.get(relocations.len()) != Some(key) || key.len() > 256 {
                        return None;
                    }
                    relocations.push((pc, key.clone()));
                    ins.imm = u32::MAX; // non-executable until fresh exact link
                }
                Op::Nop | Op::Mov | Op::Const32 | Op::Const64
                | Op::AddI32 | Op::SubI32 | Op::MulI32 | Op::DivI32
                | Op::AddI64 | Op::SubI64 | Op::MulI64 | Op::DivI64
                | Op::AddF64 | Op::SubF64 | Op::MulF64 | Op::DivF64
                | Op::EqI64 | Op::LtI64 | Op::LeI64 | Op::GtI64 | Op::GeI64
                | Op::EqI32 | Op::LtI32 | Op::Jmp | Op::Jz | Op::Jnz | Op::Ret
                | Op::NegI64 | Op::NotI64 | Op::ModI64 | Op::AndI64 | Op::OrI64
                | Op::WrapI64 | Op::IncI64 | Op::NeI64 | Op::ModI32 | Op::NeI32
                | Op::LeI32 | Op::GtI32 | Op::GeI32 | Op::NegI32 | Op::IncI32
                | Op::WrapI32 | Op::TruncI64ToI32 | Op::WidenI32ToI64
                | Op::XorI64 | Op::ShlI64 | Op::ShrSI64 | Op::ShrUI64
                | Op::XorI32 | Op::ShlI32
                | Op::ShrSI32 | Op::ShrUI32
                | Op::NegF64 | Op::EqF64 | Op::NeF64 | Op::LtF64 | Op::LeF64
                | Op::GtF64 | Op::GeF64 | Op::ConvertI32ToF64 | Op::ConvertI64ToF64
                | Op::ConvertF64ToI32 | Op::ConvertF64ToI64 | Op::RemF64
                | Op::ConvertU32ToF64 | Op::ConvertU64ToF64 | Op::ConvertF64ToU32
                | Op::ConvertF64ToU64 | Op::LtU32 | Op::LeU32 | Op::GtU32 | Op::GeU32
                | Op::LtU64 | Op::LeU64 | Op::GtU64 | Op::GeU64
                | Op::DivU32 | Op::RemU32 | Op::DivU64 | Op::RemU64 => {}
                _ => return None,
            }
        }
        (relocations.len() == expected.len()).then_some(Self { code, relocations })
    }
    fn absent<'a>(&'a self, provision: &BTreeSet<String>) -> Option<&'a str> {
        self.relocations.iter().find_map(|(_, key)| (!provision.contains(key)).then_some(key.as_str()))
    }
    fn link(mut self, indices: &HashMap<&str, u32>) -> Result<crate::hybrid::bytecode::MethodCode, String> {
        use crate::hybrid::bytecode::Op;
        let mut rows = self.relocations.into_iter().peekable();
        for (pc, ins) in self.code.code.iter_mut().enumerate() {
            if ins.op == Op::CallLocal {
                let Some((expected_pc, key)) = rows.next() else { return Err("missing scalar relocation".into()); };
                if expected_pc != pc || ins.imm != u32::MAX {
                    return Err("scalar relocation preimage mismatch".into());
                }
                ins.imm = *indices.get(key.as_str()).ok_or("missing current scalar target")?;
            } else if rows.peek().is_some_and(|(expected_pc, _)| *expected_pc <= pc) {
                return Err("scalar relocation targets a different opcode".into());
            }
        }
        if rows.next().is_some() { return Err("extra scalar relocation".into()); }
        Ok(self.code)
    }
}

fn lower_candidates(
    project: &CheckedProject,
    candidates: &[String],
    maps: &LowerMaps<'_>,
    include_main: bool,
    reuse: bool,
) -> (BTreeSet<String>, HashMap<String, String>, HashMap<String, ScalarTemplate>) {
    let mut provision: BTreeSet<String> = candidates.iter().cloned().collect();
    let mut failures: HashMap<String, String> = HashMap::new();
    let mut templates: HashMap<String, ScalarTemplate> = HashMap::new();
    loop {
        let mut newly_failed: Vec<(String, String)> = Vec::new();
        for key in &provision {
            if let Some(template) = templates.get(key) {
                if let Some(absent) = template.absent(&provision) {
                    newly_failed.push((key.clone(), crate::hybrid::lower::LowerError::UnsupportedCall(absent.to_owned()).to_string()));
                }
                continue;
            }
            let f = &project.functions[key];
            let graph = if include_main && f.name == "main" && f.module == project.entry {
                crate::ir::checked_scalar_register_graph_wbc_entry(project, f)
            } else {
                crate::ir::checked_scalar_register_graph_wbc(project, f)
            };
            let Some(graph) = graph else {
                newly_failed.push((key.clone(), "not a scalar register graph".into()));
                continue;
            };
            let expected = if reuse && templates.len() < 128 && key.len() <= 256 && scalar_template_function(f) {
                use crate::ir::{ScalarRegisterKind as Kind, ScalarRegisterOp};
                let scalar = |kind: &Kind| matches!(kind, Kind::Integer(_) | Kind::Float(FloatTy::F64) | Kind::Bool | Kind::Void);
                let mut calls = Vec::new();
                let mut admitted = graph.register_kinds().iter().all(scalar) && scalar(&graph.result());
                if admitted {
                    for op in graph.instructions() {
                        if let ScalarRegisterOp::Call { module, name, .. } = op {
                            let target = format!("m{module}::{name}");
                            if calls.len() == 64 || target.len() > 256 || !provision.contains(&target)
                                || !project.functions.get(&target).is_some_and(scalar_template_function) {
                                admitted = false;
                                break;
                            }
                            calls.push(target);
                        }
                    }
                }
                admitted.then_some(calls)
            } else { None };
            let resolve = |module: usize, name: &str| -> Option<CallTarget> {
                let callee = format!("m{module}::{name}");
                if provision.contains(&callee) {
                    // An ordinary non-template lowering preserves the old 0
                    // placeholder. Only an admitted template gets symbolic
                    // tokens, chosen directly from its checked exact calls.
                    let token = expected.as_ref().and_then(|calls|calls.iter().position(|key|key==&callee)).unwrap_or(0);
                    return Some(CallTarget::Local(token as u32));
                }
                if project.functions.get(&callee).is_some_and(|f| f.is_extern) {
                    return maps
                        .method_handles
                        .and_then(|handles| handles.get(&callee).copied())
                        .map(CallTarget::Native);
                }
                None
            };
            match lower_scalar_graph_mapped(&graph, &resolve, maps) {
                Err(err) => newly_failed.push((key.clone(), err.to_string())),
                Ok(code) if expected.is_some() => {
                    let calls=expected.as_ref().expect("admitted bounded template");
                    if let Some(template) = ScalarTemplate::extract(code,calls,calls) {
                        templates.insert(key.clone(),template);
                    }
                }
                Ok(_) => {}
            }
        }
        if newly_failed.is_empty() {
            break;
        }
        for (key, reason) in newly_failed {
            provision.remove(&key);
            templates.remove(&key);
            failures.insert(key, reason);
        }
    }
    (provision, failures, templates)
}

/// Lexical path of `path` relative to `base`, without touching the filesystem.
fn lexical_relative(base: &Path, path: &Path) -> Option<PathBuf> {
    if base.is_absolute() != path.is_absolute() {
        return None;
    }
    let base: Vec<Component> = base
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    let path: Vec<Component> = path
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect();
    let common = base.iter().zip(path.iter()).take_while(|(a, b)| a == b).count();
    let mut relative = PathBuf::new();
    for _ in common..base.len() {
        relative.push("..");
    }
    for component in &path[common..] {
        relative.push(component.as_os_str());
    }
    Some(relative)
}

/// WANGMETA module names are logical project-relative paths. They never embed
/// a host checkout root, so the same project produces identical wanglib/2
/// bytes on macOS, Linux and Windows.
fn logical_module_path(build: &Build, module: &crate::checker::CheckedModule, checked_paths: bool) -> String {
    let raw = Path::new(&module.path);
    let root = Path::new(&build.root);
    let relative = if checked_paths {
        // The scoped loader already admitted this immutable SourceFile path.
        // Artifact production must not reinterpret a live redirected path.
        lexical_relative(root, &module.source.path)
    } else {
        match (root.canonicalize(), raw.canonicalize()) {
            (Ok(canonical_root), Ok(canonical_path)) => {
                lexical_relative(&canonical_root, &canonical_path)
            }
            _ => lexical_relative(root, raw),
        }
    }
    .or_else(|| raw.file_name().map(PathBuf::from))
    .unwrap_or_else(|| raw.to_path_buf());
    relative.to_string_lossy().replace('\\', "/")
}

fn annotation_literal_default(
    ty: &Type,
    literal: &crate::ast::AnnoValue,
) -> Result<WbcSchemaDefaultValue, String> {
    match (ty, literal) {
        (Type::Bool, crate::ast::AnnoValue::Bool(value)) => {
            Ok(WbcSchemaDefaultValue::Bool(*value))
        }
        (Type::Int(bits), crate::ast::AnnoValue::Int(value)) if bits.wrap(*value) == *value => {
            Ok(WbcSchemaDefaultValue::Int(*value))
        }
        (Type::UInt(bits), crate::ast::AnnoValue::Int(value))
            if *value >= 0 && (*value as u64) <= bits.max() =>
        {
            Ok(WbcSchemaDefaultValue::UInt(*value as u64))
        }
        (Type::Float(bits), crate::ast::AnnoValue::Float(_) | crate::ast::AnnoValue::Int(_)) => {
            let value = match literal {
                crate::ast::AnnoValue::Float(value) => *value,
                crate::ast::AnnoValue::Int(value) => *value as f64,
                _ => unreachable!(),
            };
            let value = if *bits == FloatTy::F32 {
                (value as f32) as f64
            } else {
                value
            };
            if value.is_finite() {
                Ok(WbcSchemaDefaultValue::Float(value))
            } else {
                Err(format!("@Default literal exceeds {ty}"))
            }
        }
        (Type::Str, crate::ast::AnnoValue::Str(text)) => {
            Ok(WbcSchemaDefaultValue::Str(text.clone()))
        }
        _ => Err(format!(
            "@Default literal `{}` does not match field type {ty}",
            literal.as_string()
        )),
    }
}

fn schema_field_default(
    ty: &Type,
    annotations: &[crate::ast::Annotation],
) -> Result<WbcSchemaDefaultValue, String> {
    let mut defaults = annotations
        .iter()
        .filter(|a| a.name == crate::ast::HOT_FIELD_DEFAULT_ANNOTATION);
    let Some(anno) = defaults.next() else {
        return Ok(match ty {
            Type::Bool => WbcSchemaDefaultValue::Bool(false),
            Type::Int(bits) => WbcSchemaDefaultValue::Int(bits.wrap(0)),
            Type::UInt(bits) => WbcSchemaDefaultValue::UInt(bits.wrap(0)),
            Type::Float(_) => WbcSchemaDefaultValue::Float(0.0),
            Type::Str => WbcSchemaDefaultValue::Str(String::new()),
            _ => WbcSchemaDefaultValue::Invalid(format!("no implicit default for {ty}")),
        });
    };
    let literal = match anno.args.as_slice() {
        [crate::ast::AnnoArg::Pos(value)] if defaults.next().is_none() => value,
        [crate::ast::AnnoArg::Named(name, value)]
            if name == "value" && defaults.next().is_none() =>
        {
            value
        }
        _ => return Err("expected one @Default literal matching the field type".into()),
    };
    annotation_literal_default(ty, literal)
}

/// One namespace source for all schema metadata paths. A scoped local
/// build cannot read a manifest even if a graph metadata path is reached.
fn schema_package_namespace(build:&Build, consumed:Option<Option<&str>>, root:&Path)->Option<String>{
    match consumed{
        Some(namespace) => if root==build.root {namespace.map(str::to_owned)} else {None},
        None => crate::manifest::Manifest::load(root).ok().and_then(|manifest|manifest.package.stable_id),
    }.filter(|id|crate::hot_schema::valid_id(id))
}

/// Collect checked schema/field identities that have an author-declared
/// package namespace. Builds without a readable manifest or stable_id simply
/// omit persistent metadata; archive encoding never invents an identity.
fn collect_wbc_schema_metadata(build: &Build, consumed: Option<Option<&str>>) -> (Vec<WbcSchemaIdentity>, Vec<WbcSchemaDefaultEntry>) {
    let project = build.program.as_ref();
    let mut namespaces: HashMap<PathBuf, Option<String>> = HashMap::new();
    let mut defs: Vec<_> = project
        .structs
        .values()
        .filter(|def| !def.is_value && def.type_params.is_empty() && def.generic_instance.is_none())
        .collect();
    defs.sort_by_key(|def| (def.module, def.span.start));
    let mut entries = Vec::new();
    let mut defaults = Vec::new();
    for def in defs {
        let module = &project.modules[def.module];
        let namespace = namespaces
            .entry(module.package_root.clone())
            .or_insert_with(|| {
                schema_package_namespace(build,consumed,&module.package_root)
            })
            .clone();
        let Some(namespace) = namespace else { continue };
        let Ok(module_path) = crate::stable_symbols::module_path(module) else { continue };
        for (kind, parsed) in [
            ("hot", crate::hot_schema::read(def)),
            ("record", crate::hot_schema::read_record(def)),
        ] {
            let Ok(Some(schema)) = parsed else { continue };
            let schema_id = crate::stable_symbols::schema_identity_id(&namespace, kind, schema.id);
            let fields: Vec<_> = schema
                .fields
                .iter()
                .map(|(id, field)| WbcSchemaFieldIdentity {
                    field_id: crate::stable_symbols::field_identity_id(&schema_id, *id),
                    declared_id: *id,
                    name: Some(field.name.to_string()),
                    ty: Some(if kind=="hot" {crate::hot_schema::field_identity_type(project,&namespace,field.ty)} else {crate::record::v2::metadata_type(project,def.module,field.ty)}),
                    wire: None,
                })
                .collect();
            if kind == "hot" {
                for (id, field) in &schema.fields {
                    let Some((_, _, annotations)) = def
                        .fields
                        .iter()
                        .find(|(name, _, _)| name == field.name)
                    else {
                        continue;
                    };
                    if !annotations
                        .iter()
                        .any(|a| a.name == crate::ast::HOT_FIELD_DEFAULT_ANNOTATION)
                    {
                        continue;
                    }
                    let value = schema_field_default(field.ty, annotations)
                        .unwrap_or_else(WbcSchemaDefaultValue::Invalid);
                    defaults.push(WbcSchemaDefaultEntry {
                        schema_id: schema_id.clone(),
                        declared_id: *id,
                        value,
                    });
                }
            }
            let reserved = schema
                .reserved
                .iter()
                .map(|id| WbcSchemaFieldIdentity {
                    field_id: crate::stable_symbols::field_identity_id(&schema_id, *id),
                    declared_id: *id,
                    name: None,
                    ty: None,
                    wire: schema.pinned_retired.get(id).map(|wire| wire.name().to_string()),
                })
                .collect();
            entries.push(WbcSchemaIdentity {
                schema_id,
                package_namespace: namespace.clone(),
                module: module_path.clone(),
                kind: kind.to_string(),
                declared_id: schema.id.to_string(),
                version: schema.version,
                class: def.name.clone(),
                fields,
                reserved,
            });
        }
    }
    entries.sort_by(|a, b| a.schema_id.cmp(&b.schema_id));
    defaults.sort_by(|a, b| {
        (&a.schema_id, a.declared_id).cmp(&(&b.schema_id, b.declared_id))
    });
    (entries, defaults)
}

pub fn build_lib2(
    build: &Build,
    target: ArchiveTarget,
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    build_lib2_inner(build, target, false, None, true)
}

/// Build a self-contained WBC executable image that includes and exports `main`.
pub fn build_wbc_executable(
    build: &Build,
    target: ArchiveTarget,
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    build_lib2_inner(build, target, true, None, true)
}

/// Strict local-session lowering input. Root-local declared schema identities
/// derive only from the exact consumed manifest, not a live filesystem reread.
#[doc(hidden)]
pub fn build_lib2_checked_local(
    build: &Build,
    readset: &crate::driver::LocalWbcReadset,
    target: ArchiveTarget,
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    build_lib2_inner(build, target, false, Some(readset.schema_namespace(build)?), true)
}

// A selected test archive is an ephemeral execution product, not a release
// library. Its exact test roots are determined from checked discovery.
mod selected_test;

#[doc(hidden)]
pub fn build_wbc_test_executable(
    build: &Build,
    roots: &[String],
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    let selected: std::collections::BTreeSet<String> = roots.iter().cloned().collect();
    if selected.is_empty() || selected.len() != roots.len() {
        return Err("E_WBC_TEST_SELECTION: missing or duplicate test identity".into());
    }
    for key in &selected {
        let f = build.program.functions.get(key).ok_or("E_WBC_TEST_SELECTION: missing checked test")?;
        if f.key != *key || !f.params.is_empty() || f.is_extern || f.body.is_none()
            || !f.annotations.iter().any(|a| a.name == crate::ast::test_annotation::TEST)
        { return Err("E_WBC_TEST_SELECTION: invalid checked test root".into()); }
    }
    // Keep the whole-image strict lane as the default. In particular, never
    // discard a builder error (including mandatory global-init errors).
    let whole = build_lib2_with_test_roots(build, ArchiveTarget::Server, true, None, true, Some(&selected), None)?;
    if super::ExecutionContract::for_wbc_build(&whole.2, ArchiveTarget::Server).require_strict_wbc().is_ok() {
        return Ok(whole);
    }
    let Ok(proof)=selected_test::selected_direct_closure(&build.program,roots) else { return Ok(whole); };
    if proof.selected != selected { return Err("E_WBC_TEST_SELECTION: inconsistent proof roots".into()); }
    // Never publish a partial proof or treat verification failure as a pass.
    // Re-lower selected methods against freshly assigned handles only.
    let narrow=build_lib2_with_test_roots(build, ArchiveTarget::Server, false, None, false, Some(&selected), Some(&proof))?;
    super::ExecutionContract::for_wbc_build(&narrow.2, ArchiveTarget::Server).require_strict_wbc()?;
    if narrow.0.native_slab.is_some() || narrow.0.source.is_some() {
        return Err("E_WBC_TEST_SELECTION: unexpected source/native carrier".into());
    }
    super::vm::LoadedLib::decode(&narrow.1).map_err(|e|format!("E_WBC_TEST_SELECTION: final verifier: {e}"))?;
    Ok(narrow)
}

fn build_lib2_inner(
    build: &Build,
    target: ArchiveTarget,
    include_main: bool,
    consumed: Option<Option<&str>>,
    reuse_scalar: bool,
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    build_lib2_with_test_roots(build, target, include_main, consumed, reuse_scalar, None, None)
}

fn build_lib2_with_test_roots(
    build: &Build,
    target: ArchiveTarget,
    include_main: bool,
    consumed: Option<Option<&str>>,
    reuse_scalar: bool,
    test_roots: Option<&std::collections::BTreeSet<String>>,
    selection: Option<&selected_test::DirectClosure>,
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    let project = build.program.as_ref();
    if project.structs.values().any(|d|super::channel_field::eligible_class(d)&&d.fields.iter().any(|(_,ty,_)|super::channel_field::source_kind(ty)==Some(super::channel_field::Kind::String)))
        &&super::channel_field::string_flow(project).global_unproved{return Err("E_WBC_INCOMPLETE: unproved String Channel global field initializer".into());}
    project.wbc_shared_class_candidates.get_or_init(||crate::ir::shared_class_owner::candidates(project)).as_ref().map_err(Clone::clone)?;
    let checked_paths=consumed.is_some();
    if let Some(namespace)=consumed {
        let reject=|| "E_WBC_BUILD_SESSION_SCHEMA: root-local schema and valid consumed package stable_id required".to_owned();
        for def in project.structs.values(){
            for schema in [crate::hot_schema::read(def),crate::hot_schema::read_record(def)] {
                let Some(_schema)=schema.map_err(|_|reject())? else {continue;};
                let module=&project.modules[def.module];
                if !namespace.is_some_and(crate::hot_schema::valid_id)
                    || def.is_value||!def.type_params.is_empty()||def.generic_instance.is_some()
                    || module.package_root!=build.root
                    || crate::stable_symbols::module_path(module).ok().as_deref()!=Some(logical_module_path(build,module,true).as_str())
                {return Err(reject());}
            }
        }
    }
    let mut report = BuildReport::default();
    let mut schema_type_map=if crate::hot_schema::graph::type_map_feature(project){
        let root=&project.modules[project.entry].package_root;
        let namespace=schema_package_namespace(build,consumed,root).ok_or("E_HOT_SCHEMA_INVALID: nominal schema map requires package stable_id")?;
        let mut modules=Vec::new();
        for module in &project.modules{
            if &module.package_root!=root{continue;}
            let path=crate::stable_symbols::module_path(module)?;
            if path!=logical_module_path(build,module,checked_paths){return Err("E_HOT_SCHEMA_INVALID: cross-package nominal graph requires root-local module provenance".into());}
            modules.push((module.id as u32,path));
        }
        modules.sort_by_key(|module|module.0);
        Some(crate::hybrid::container::SchemaTypeMap{namespace,modules,types:Vec::new()})
    }else{None};


    let mut image = WangImage::new(ImageId(1), 1, WANGMETA_VERSION);
    for module in &project.modules {
        let layout = compute_struct_layout(&[]).map_err(|e| e.to_string())?;
        let fields: Vec<FieldDef> = Vec::new();
        let name = logical_module_path(build, module, checked_paths);
        let hash = layout_hash(&name, TypeKind::Interface, &layout, &fields);
        image.types.push(TypeDef {
            id: TypeHandle(module.id as u32),
            name,
            kind: TypeKind::Interface,
            generic_params: 0,
            fields,
            interfaces: Vec::new(),
            layout,
            layout_hash: hash,
        });
    }

    // 内建 string 类型元数据：解释档反射/异常/泛型实例不依赖首发 AOT。
    {
        let layout = compute_struct_layout(&[]).map_err(|e| e.to_string())?;
        let fields: Vec<FieldDef> = Vec::new();
        let hash = layout_hash("String", TypeKind::Class, &layout, &fields);
        image.types.push(TypeDef {
            id: STRING_TYPE_HANDLE,
            name: "String".into(),
            kind: TypeKind::Class,
            generic_params: 0,
            fields,
            interfaces: Vec::new(),
            layout,
            layout_hash: hash,
        });
    }

    // 类与接口元数据：句柄位于模块表之后，字段句柄按镜像类型/字段声明顺序分配。
    let mut type_handles: HashMap<String, TypeHandle> = HashMap::new();
    let mut interface_keys: Vec<String> = project.interfaces.keys().cloned().collect();
    interface_keys.sort();
    let mut class_keys: Vec<String> = project
        .structs
        .iter()
        .filter(|(_, def)| !def.is_value && def.type_params.is_empty())
        .map(|(key, _)| key.clone())
        .collect();
    class_keys.sort();
    let mut value_keys: Vec<String> = project
        .structs
        .iter()
        .filter(|(key, def)| {
            def.is_value
                && def.type_params.is_empty()
                && project.value_layout(key).is_some_and(|layout| layout.is_pod() || layout.is_local_wide())
        })
        .map(|(key, _)| key.clone())
        .collect();
    value_keys.sort();
    let mut next_type = project.modules.len() as u32;
    for key in interface_keys
        .iter()
        .chain(class_keys.iter())
        .chain(value_keys.iter())
    {
        type_handles.insert(key.clone(), TypeHandle(next_type));
        next_type += 1;
    }
    for key in &interface_keys {
        let def = &project.interfaces[key];
        let layout = compute_struct_layout(&[]).map_err(|e| e.to_string())?;
        let fields: Vec<FieldDef> = Vec::new();
        let hash = layout_hash(&def.name, TypeKind::Interface, &layout, &fields);
        image.types.push(TypeDef {
            id: type_handles[key],
            name: def.name.clone(),
            kind: TypeKind::Interface,
            generic_params: 0,
            fields,
            interfaces: Vec::new(),
            layout,
            layout_hash: hash,
        });
    }
    let private_modules=project.structs.values().filter_map(|def|(!def.private_fields.is_empty()).then_some(def.module)).collect::<std::collections::HashSet<_>>();
    let mut field_handles: HashMap<(String, String), FieldHandle> = HashMap::new();
    let mut next_field = 0u32;
    for key in &class_keys {
        let def = &project.structs[key];
        let mut fields_def = Vec::with_capacity(def.fields.len());
        let mut layout_inputs = Vec::with_capacity(def.fields.len());
        let mut offset = 0u32;
        let embed_fields=def.type_params.is_empty()&&def.generic_instance.is_none()
            &&!def.annotations.iter().any(|anno|matches!(anno.name.as_str(),"WangSchema"|"WangRecord"));
        for (fname, ty, _) in &def.fields {
            let t = if super::task_field::eligible(def,ty){TypeRef::Ref(super::task_field::FIELD_TASK)}
            else if let Some(kind)=super::channel_field::source_kind(ty).filter(|_|super::channel_field::eligible_class(def)){
                TypeRef::Ref(kind.sentinel())
            }else{field_type_ref(ty,&type_handles)};
            let input = field_layout(&t);
            let align = input.align.max(1);
            let aligned = (offset + align - 1) & !(align - 1);
            let (size, _) = type_ref_offset_size(&t);
            offset = aligned.saturating_add(size);
            use crate::hybrid::image::FieldAccess;
            let access=if !embed_fields{FieldAccess::Legacy}
                else if def.readonly_fields.contains(fname){FieldAccess::Readonly}
                else if scalar_of_type(ty).is_some()||matches!(ty,Type::Struct(key)
                    if type_handles.contains_key(key)&&(
                        project.interfaces.contains_key(key)||project.structs.get(key).is_some_and(|row|
                            !row.is_value&&row.type_params.is_empty()&&row.generic_instance.is_none()))){
                    FieldAccess::Writable
                }else{FieldAccess::Excluded};
            fields_def.push(FieldDef {
                name: fname.clone(),
                ty: t,
                offset: aligned,
                size,
                access,
            });
            layout_inputs.push(input);
            field_handles.insert((key.clone(), fname.clone()), FieldHandle(next_field));
            next_field += 1;
        }
        let layout = compute_struct_layout(&layout_inputs).map_err(|e| e.to_string())?;
        let interfaces: Vec<TypeHandle> = def
            .implements
            .iter()
            .filter_map(|ikey| type_handles.get(ikey).copied())
            .collect();
        let mapped=if let Some(map)=schema_type_map.as_ref(){
            if let Ok(Some(schema))=crate::hot_schema::read(def){
                let path=map.module_path(def.module as u32).ok_or("E_HOT_SCHEMA_INVALID: external package nominal schema map not supported")?;
                let id=crate::stable_symbols::schema_identity_id(&map.namespace,"hot",schema.id);
                let name=crate::hybrid::container::schema_type_map::qualified(&id,path,&def.name);
                Some((id,name))
            }else{None}
        }else{None};
        let name=mapped.as_ref().map(|(_,name)|name.clone()).unwrap_or_else(||{
            // Ordinary sibling classes carry the declaring module as well,
            // so their methods can prove authority without trusting a
            // forged Program.module row or a same-spelled class.
            if private_modules.contains(&def.module)&&def.generic_instance.is_none()
                && !def.annotations.iter().any(|anno|matches!(anno.name.as_str(),"WangSchema"|"WangRecord")) {
                let indices=def.fields.iter().enumerate().filter_map(|(index,(name,_,_))|
                    def.private_fields.contains(name).then_some(index as u32)).collect::<Vec<_>>();
                crate::hybrid::container::private_field_map::qualified(def.module as u32,
                    &logical_module_path(build,&project.modules[def.module],checked_paths),&def.name,&indices)
            }else{def.name.clone()}
        });
        let hash = layout_hash(&name, TypeKind::Class, &layout, &fields_def);
        if let (Some(map),Some((schema_id,_)))=(schema_type_map.as_mut(),mapped){
            map.types.push(crate::hybrid::container::SchemaTypeEntry{schema_id,module:def.module as u32,handle:type_handles[key],layout_hash:hash});
        }
        image.types.push(TypeDef {
            id: type_handles[key],
            name,
            kind: TypeKind::Class,
            generic_params: 0,
            fields: fields_def,
            interfaces,
            layout,
            layout_hash: hash,
        });
    }

    for key in &value_keys {
        let def = &project.structs[key];
        let value_layout = project.value_layout(key).expect("POD value layout");
        let mut fields_def = Vec::with_capacity(def.fields.len());
        for (fname, ty, _) in &def.fields {
            let Some(field_ref) = value_field_type_ref(ty, &type_handles) else {
                continue;
            };
            let Some(field_layout) = value_layout.fields.iter().find(|f| &f.name == fname) else {
                continue;
            };
            fields_def.push(FieldDef {
                name: fname.clone(),
                ty: field_ref,
                offset: field_layout.offset,
                size: field_layout.size,
                access: crate::hybrid::image::FieldAccess::Legacy,
            });
            field_handles.insert((key.clone(), fname.clone()), FieldHandle(next_field));
            next_field += 1;
        }
        if fields_def.len() != def.fields.len() {
            continue;
        }
        let layout = TypeLayout {
            size_bytes: value_layout.size,
            align_bytes: value_layout.align,
            ref_offsets: Vec::new(),
        };
        let hash = layout_hash(&def.name, TypeKind::Struct, &layout, &fields_def);
        image.types.push(TypeDef {
            id: type_handles[key],
            name: def.name.clone(),
            kind: TypeKind::Struct,
            generic_params: 0,
            fields: fields_def,
            interfaces: Vec::new(),
            layout,
            layout_hash: hash,
        });
    }

    #[derive(Clone)]
    struct MethodPlan {
        handle: MethodHandle,
        owner: TypeHandle,
        name: String,
        params: Vec<TypeRef>,
        ret: TypeRef,
        abi: AbiSignature,
        flags: MethodFlags,
        source_key: Option<String>,
        interface_key: Option<String>,
        module: u32,
    }
    let wide_types=super::pod_tree::shapes(&image).map_err(|e|e.to_string())?.all.keys().copied().collect::<std::collections::HashSet<_>>();
    let mut plans: Vec<MethodPlan> = Vec::new();
    let mut method_handles: HashMap<String, MethodHandle> = HashMap::new();

    let mut top_keys: Vec<String> = project
        .functions
        .values()
        // Checked specialization templates are compile-time certificates,
        // never executable methods. Their concrete clones are separate
        // ordinary functions; only genuinely unlowered executable methods
        // count against strict WBC completeness.
        .filter(|f| top_level_key(f) && !f.is_specialization_template()
            && !crate::ir::register::wbc_unused_rc_option_identity(project, f)
            && selection.is_none_or(|proof|proof.methods.contains(&f.key)))
        .map(|f| f.key.clone())
        .collect();
    top_keys.sort();
    top_keys.dedup();
    for key in &top_keys {
        let f = &project.functions[key];
        match signature_of(project, &type_handles, f, None) {
            Some((params, ret, mut abi)) => {
                let private_wide=|ty:&TypeRef|if let TypeRef::Ref(handle)=ty{wide_types.contains(handle).then_some(AbiType::PrivateWidePod(*handle))}else{None};
                for (ty,lane) in params.iter().zip(&mut abi.params){if let Some(wide)=private_wide(ty){*lane=wide;}}
                if let Some(wide)=private_wide(&ret){abi.ret=wide;}
                let scoped_bytes = f.mutable_params.iter().any(|&i| matches!(f.params.get(i), Some((_, Type::Bytes))));
                let flags = if crate::checker::is_nominal_bound_instance_name(&f.name) {
                    MethodFlags(MethodFlags::STATIC).with(MethodFlags::PRIVATE_NOMINAL_BOUND)
                } else if crate::ir::scoped_callable::thunk_name(&f.name){MethodFlags(MethodFlags::STATIC).with(MethodFlags::SCOPED_CALLABLE_THUNK)}else if f.has_payload_signature() || scoped_bytes || f.has_wide_task_capture() {
                    MethodFlags(MethodFlags::STATIC).with(MethodFlags::SOURCE_ONLY)
                } else if f.is_extern {
                    MethodFlags(MethodFlags::STATIC).with(MethodFlags::NATIVE)
                } else if selection.map_or(f.is_pub || test_roots.is_some_and(|roots|roots.contains(key)), |proof|proof.selected.contains(key)) {
                    MethodFlags(MethodFlags::STATIC)
                        .with(MethodFlags::EXPORTED)
                        .with(MethodFlags::HOT_UPDATABLE)
                } else {
                    MethodFlags(MethodFlags::STATIC)
                };
                let handle = MethodHandle(plans.len() as u32);
                method_handles.insert(key.clone(), handle);
                plans.push(MethodPlan {
                    handle,
                    owner: TypeHandle(f.module as u32),
                    name: f.name.clone(),
                    params,
                    ret,
                    abi,
                    flags,
                    source_key: Some(key.clone()),
                    interface_key: None,
                    module: f.module as u32,
                });
            }
            None => report.skipped_functions += 1,
        }
    }

    let mut class_method_keys: Vec<String> = project
        .functions
        .iter()
        .filter(|(_, f)| {
            class_owner_key(f)
                .is_some_and(|owner| type_handles.contains_key(&owner))
        })
        .map(|(key, _)| key.clone())
        .collect();
    class_method_keys.sort();
    for key in &class_method_keys {
        let f = &project.functions[key];
        let owner_key = class_owner_key(f).expect("filtered class method");
        let owner_handle = type_handles[&owner_key];
        let Some((params, ret, abi)) = signature_of(project, &type_handles, f, Some(owner_handle)) else {
            continue;
        };
        let handle = MethodHandle(plans.len() as u32);
        method_handles.insert(key.clone(), handle);
        plans.push(MethodPlan {
            handle,
            owner: owner_handle,
            name: f.name.clone(),
            params,
            ret,
            abi,
            flags: MethodFlags(MethodFlags::VIRTUAL).with(MethodFlags::VERIFIED_VIRTUAL),
            source_key: Some(key.clone()),
            interface_key: Some(owner_key),
            module: f.module as u32,
        });
    }

    for iface_key in &interface_keys {
        let def = &project.interfaces[iface_key];
        let iface_handle = type_handles[iface_key];
        let mut methods: Vec<&FnDef> = def.methods.iter().collect();
        methods.sort_by(|a, b| a.key.cmp(&b.key));
        for method in methods {
            let Some((params, ret, abi)) =
                signature_of_decl(project, &type_handles, method, iface_handle)
            else {
                continue;
            };
            let handle = MethodHandle(plans.len() as u32);
            method_handles.insert(method.key.clone(), handle);
            plans.push(MethodPlan {
                handle,
                owner: iface_handle,
                name: method.name.clone(),
                params,
                ret,
                abi,
                flags: MethodFlags(MethodFlags::VIRTUAL).with(MethodFlags::VERIFIED_VIRTUAL),
                source_key: None,
                interface_key: Some(iface_key.clone()),
                module: def.module as u32,
            });
        }
    }

    for plan in &plans {
        image.methods.push(MethodDef {
            handle: plan.handle,
            owner: plan.owner,
            name: plan.name.clone(),
            params: plan.params.clone(),
            ret: plan.ret.clone(),
            abi: plan.abi.clone(),
            flags: plan.flags,
            code: None,
        });
    }
    let _ = &method_handles;

    // 可降级集合：顶层函数与具体类方法；接口方法由 CallVirtual 运行时解析。
    let candidates: Vec<String> = plans
        .iter()
        .filter_map(|plan| {
            let key = plan.source_key.as_ref()?;
            let f = &project.functions[key];
            (is_candidate(f)
                && !f.is_extern
                && (f.name != "main"
                    || (include_main && f.module == project.entry)))
                .then(|| key.clone())
        })
        .collect();
    let mut global_keys: Vec<String> = project.globals.keys().cloned().collect();
    global_keys.sort();
    let global_slots: HashMap<String, u32> = global_keys
        .iter()
        .enumerate()
        .map(|(i, key)| (key.clone(), i as u32))
        .collect();
    let init_entries: Vec<(u32, &crate::checker::GlobalDef)> = project
        .globals_in_initialization_order()
        .filter_map(|g| global_slots.get(&g.key).map(|slot| (*slot, g)))
        .collect();
    // Initialization is an executable obligation even when no lowered
    // function reads a global. A partial method archive may not erase any
    // checked module initializer or publish a differently initialized image.
    if init_entries.len() != global_keys.len() {
        return Err("E_WBC_INCOMPLETE: mandatory module global initialization order incomplete".into());
    }
    let mut global_entries: Vec<GlobalEntry> = Vec::new();
    let mut global_init_program = None;
    if !init_entries.is_empty() {
        for (i, key) in global_keys.iter().enumerate() {
            let g = &project.globals[key];
            let rc_option_nominal = super::rc_option_global::source_nominal(project, g)
                .and_then(|nominal| type_handles.get(nominal).copied());
            let reg_type = if rc_option_nominal.is_some() { 9 }
                else { global_reg_code(&g.ty).ok_or_else(||
                    format!("E_WBC_INCOMPLETE: mandatory module global slot {key} cannot be represented"))? };
            global_entries.push(GlobalEntry {
                slot: i as u32,
                module: g.module as u32,
                name: g.name.clone(),
                reg_type,
                rc_option_nominal,
                mutable: g.mutable,
                hot: g.hot,
            });
        }
        global_init_program = Some(
            crate::ir::register::compile_global_inits(project, 0, &init_entries)
                .ok_or("E_WBC_INCOMPLETE: mandatory module global initializer cannot be lowered")?
        );
    }
    let globals_enabled = global_init_program.is_some();
    let (provision, mut failures, mut templates) = {
        let maps = LowerMaps {
            type_handles: Some(&type_handles),
            field_handles: Some(&field_handles),
            method_handles: Some(&method_handles),
            global_slots: globals_enabled.then_some(&global_slots),
        };
        let (provision, failures, templates) = lower_candidates(project, &candidates, &maps, include_main, reuse_scalar);
        if let Some(graph) = &global_init_program {
            let resolve = |module: usize, name: &str| -> Option<CallTarget> {
                let callee = format!("m{module}::{name}");
                if provision.contains(&callee) {
                    return Some(CallTarget::Local(0));
                }
                if project.functions.get(&callee).is_some_and(|f| f.is_extern) {
                    return maps
                        .method_handles
                        .and_then(|handles| handles.get(&callee).copied())
                        .map(CallTarget::Native);
                }
                None
            };
            let graph = crate::ir::register::ScalarRegisterGraph::new(graph);
            lower_scalar_graph_mapped(&graph, &resolve, &maps).map_err(|e|
                format!("E_WBC_INCOMPLETE: mandatory module global initializer unresolved: {e}"))?;
        }
        (provision, failures, templates)
    };
    let maps = LowerMaps {
        type_handles: Some(&type_handles),
        field_handles: Some(&field_handles),
        method_handles: Some(&method_handles),
        global_slots: globals_enabled.then_some(&global_slots),
    };

    let lowered_keys: Vec<String> = candidates
        .iter()
        .filter(|key| provision.contains(*key))
        .cloned()
        .collect();
    let index_of: HashMap<&str, u32> = lowered_keys
        .iter()
        .enumerate()
        .map(|(i, k)| (k.as_str(), i as u32))
        .collect();
    let mut methods = Vec::with_capacity(lowered_keys.len());
    for key in &lowered_keys {
        if let Some(template) = templates.remove(key) {
            let code = template.link(&index_of).map_err(|e| format!("E_HYBRID_LOWER: {e}"))?;
            methods.push(code);
            report.reused_scalar_lowering += 1;
            continue;
        }
        let f = &project.functions[key];
        let graph = if include_main && f.name == "main" && f.module == project.entry {
            crate::ir::checked_scalar_register_graph_wbc_entry(project, f)
        } else {
            crate::ir::checked_scalar_register_graph_wbc(project, f)
        };
        let Some(graph) = graph else {
            failures.insert(key.clone(), "no scalar register graph".into());
            continue;
        };
        let resolve = |module: usize, name: &str| -> Option<CallTarget> {
            let callee = format!("m{module}::{name}");
            if let Some(index) = index_of.get(callee.as_str()).copied() {
                return Some(CallTarget::Local(index));
            }
            if project.functions.get(&callee).is_some_and(|f| f.is_extern) {
                return maps
                    .method_handles
                    .and_then(|handles| handles.get(&callee).copied())
                    .map(CallTarget::Native);
            }
            None
        };
        match lower_scalar_graph_mapped(&graph, &resolve, &maps) {
            Ok(code) => methods.push(code),
            Err(err) => {
                failures.insert(key.clone(), err.to_string());
            }
        }
    }
    if methods.len() != lowered_keys.len() {
        return Err(format!(
            "E_HYBRID_LOWER: unstable lowering plan ({} methods, {} keys): {:?}",
            methods.len(),
            lowered_keys.len(),
            failures
        ));
    }
    let mut global_init_handle = u32::MAX;
    if let (true, Some(graph)) = (globals_enabled, &global_init_program) {
        let resolve = |module: usize, name: &str| -> Option<CallTarget> {
            let callee = format!("m{module}::{name}");
            if let Some(index) = index_of.get(callee.as_str()).copied() {
                return Some(CallTarget::Local(index));
            }
            if project.functions.get(&callee).is_some_and(|f| f.is_extern) {
                return maps
                    .method_handles
                    .and_then(|handles| handles.get(&callee).copied())
                    .map(CallTarget::Native);
            }
            None
        };
        let graph = crate::ir::register::ScalarRegisterGraph::new(graph);
        let code = lower_scalar_graph_mapped(&graph, &resolve, &maps)
            .map_err(|e| format!("E_HYBRID_GLOBAL_INIT: {e}"))?;
        let code_index = methods.len() as u32;
        methods.push(code);
        let handle = MethodHandle(image.methods.len() as u32);
        let abi = AbiSignature::new(vec![], AbiType::Scalar(AbiScalar::I64));
        image.methods.push(MethodDef {
            handle,
            owner: TypeHandle(0),
            name: "__wang_globals_init".into(),
            params: Vec::new(),
            ret: TypeRef::I64,
            abi: abi.clone(),
            flags: MethodFlags(MethodFlags::STATIC),
            code: Some(CodeRef { unit: 0, method: code_index }),
        });
        plans.push(MethodPlan {
            handle,
            owner: TypeHandle(0),
            name: "__wang_globals_init".into(),
            params: Vec::new(),
            ret: TypeRef::I64,
            abi,
            flags: MethodFlags(MethodFlags::STATIC),
            source_key: None,
            interface_key: None,
            module: 0,
        });
        global_init_handle = handle.0;
    }
    report.lowered = lowered_keys.clone();
    if let Some(proof)=selection {
        if report.skipped_functions != 0 || lowered_keys.iter().cloned().collect::<std::collections::BTreeSet<_>>() != proof.methods {
            return Err("E_WBC_INCOMPLETE: selected verified closure did not lower completely".into());
        }
    }
    for (i, key) in lowered_keys.iter().enumerate() {
        let handle = method_handles[key];
        let method = image
            .methods
            .iter_mut()
            .find(|m| m.handle == handle)
            .ok_or_else(|| format!("E_HYBRID_IMAGE: lowered function {key} missing from image"))?;
        method.code = Some(CodeRef { unit: 0, method: i as u32 });
    }

    for plan in &plans {
        let Some(key) = &plan.source_key else { continue };
        if provision.contains(key) || project.functions.get(key).is_some_and(|f| f.is_extern) {
            continue;
        }
        let reason = failures
            .get(key)
            .cloned()
            .unwrap_or_else(|| "not a scalar register graph".into());
        report.aot_only.push(UnloweredFunction { key: key.clone(), reason });
    }
    for plan in &plans {
        let Some(key) = &plan.source_key else { continue };
        let f = &project.functions[key];
        let entry = include_main && f.name == "main" && f.module == project.entry;
        let exported = selection.map_or(f.is_pub || entry || test_roots.is_some_and(|roots|roots.contains(key)), |proof|proof.selected.contains(key));
        if !exported || plan.flags.contains(MethodFlags::SOURCE_ONLY) || !provision.contains(key) {
            continue;
        }
        let module_name = logical_module_path(build, &project.modules[f.module], checked_paths);
        // Opaque embedding results are an explicit static export ABI, not a
        // virtual method flag. Retain virtual collection returns in their
        // existing checked Ref carrier without widening host authority.
        if let Some(mode)=super::embed_call::OpaqueResult::from_type(&f.ret).filter(|_| plan.flags.contains(MethodFlags::STATIC)){
            let method=image.methods.get_mut(plan.handle.0 as usize).ok_or("missing exported method metadata")?;
            if matches!(method.ret,TypeRef::Ref(id) if id.0==0){
                method.flags=method.flags.with((mode as u32)<<super::embed_call::OPAQUE_SHIFT);
            }
        }
        image.exports.push(ExportEntry {
            name: format!("{}.{}", module_name, f.name),
            kind: ExportKind::Method,
            handle: plan.handle.0,
        });
    }

    let code = CodeUnit { methods };
    let symbols = crate::hybrid::vm::LoadedSymbols::from_image(&image);
    let ctx = symbols.verify_context();
    let mut stackmaps = Vec::with_capacity(code.methods.len());
    for (index, mc) in code.methods.iter().enumerate() {
        let types = crate::hybrid::bytecode::verify_method_types(&code.methods, index, mc, &ctx)
            .map_err(|e| format!("E_HYBRID_STACKMAP: method {index}: {e}"))?;
        let mut safepoint_pcs = std::collections::BTreeSet::new();
        for (pc, ins) in mc.code.iter().enumerate() {
            if ins.op.is_safepoint() {
                safepoint_pcs.insert(pc as u32);
            }
        }
        for h in &mc.handlers {
            safepoint_pcs.insert(h.handler_pc);
            if h.cleanup_pc != u32::MAX {
                safepoint_pcs.insert(h.cleanup_pc);
            }
        }
        let mut safepoints = Vec::new();
        for pc in safepoint_pcs {
            let slots = match types.get(pc as usize).and_then(|s| s.as_ref()) {
                Some(state) => (0..mc.num_regs as usize)
                    .map(|r| match state[r] {
                        Some(crate::hybrid::bytecode::RegType::Ref) => SlotKind::Ref(ANY_TYPE),
                        Some(_) => SlotKind::Scalar,
                        None => SlotKind::Dead,
                    })
                    .collect(),
                None => vec![SlotKind::Dead; mc.num_regs as usize],
            };
            safepoints.push(Safepoint { pc, slots });
        }
        stackmaps.push(StackMap::new(safepoints).map_err(|e| format!("E_HYBRID_STACKMAP: {e}"))?);
    }
    let mut modules = Vec::with_capacity(project.modules.len());
    for module in &project.modules {
        modules.push(ModuleEntry {
            id: module.id as u32,
            name: logical_module_path(build, module, checked_paths),
            is_entry: module.id == 0,
            imports: Vec::new(),
            policy_hash: [0u8; 32],
        });
    }
    let types = image
        .types
        .iter()
        .map(|t| ProgramTypeEntry {
            id: t.id,
            name: t.name.clone(),
            generic_params: t.generic_params as u16,
            interfaces: t.interfaces.clone(),
            mirror_ref: t.id.0,
        })
        .collect();
    let mut constants = Vec::new();
    for method_code in &code.methods {
        for c in &method_code.pool {
            let entry = match c {
                PoolConst::I64(v) => ProgramConst::I64(*v),
                PoolConst::F64(v) => ProgramConst::F64(*v),
                PoolConst::Str(s) => ProgramConst::String(s.clone()),
                PoolConst::Bytes(b) => ProgramConst::Bytes(b.clone()),
            };
            if !constants.contains(&entry) {
                constants.push(entry);
            }
        }
    }
    let functions: Vec<FunctionEntry> = image
        .methods
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let code_index = m.code.map(|c| c.method).unwrap_or(u32::MAX);
            let num_regs = m
                .code
                .and_then(|c| code.methods.get(c.method as usize))
                .map(|mc| mc.num_regs)
                .unwrap_or(m.params.len() as u16);
            FunctionEntry {
                id: i as u32,
                module: plans.get(i).map(|p| p.module).unwrap_or(m.owner.0),
                name: m.name.clone(),
                param_regs: (0..m.params.len() as u8).collect(),
                num_regs,
                code_index,
                exception_table: u32::MAX,
                debug_index: u32::MAX,
            }
        })
        .collect();
    let program = WbcProgram {
        modules,
        types,
        functions,
        constants,
        globals: global_entries,
        global_init: global_init_handle,
        ..Default::default()
    };
    program
        .validate(code.methods.len() as u32)
        .map_err(|e| format!("E_HYBRID_PROGRAM: {e}"))?;
    let mut lib = Lib2Image::new(target, image, code, stackmaps, None, Some(program))
        .map_err(|e: Lib2Error| format!("E_HYBRID_IMAGE: {e}"))?;
    let (schema_identities, schema_defaults) = collect_wbc_schema_metadata(build, consumed);
    // Scoped admission cannot silently omit a marked declaration.
    if checked_paths {
        let count=project.structs.values().map(|def|usize::from(matches!(crate::hot_schema::read(def),Ok(Some(_))))+usize::from(matches!(crate::hot_schema::read_record(def),Ok(Some(_))))).sum::<usize>();
        if schema_identities.len()!=count{return Err("E_WBC_BUILD_SESSION_SCHEMA: incomplete marked schema identities".into());}
    }
    lib.schema_identities = schema_identities;
    lib.schema_defaults = schema_defaults;
    for def in project.structs.values(){if let Ok(Some(schema))=crate::hot_schema::read_record(def){if crate::record::v2::schema_v2(&schema){
        let module=&project.modules[def.module];let namespace=schema_package_namespace(build,consumed,&module.package_root).ok_or("E_RECORD_SCHEMA_INVALID: WNGR2 requires package stable_id")?;
        let id=crate::stable_symbols::schema_identity_id(&namespace,"record",schema.id);
        if lib.schema_identities.binary_search_by(|entry|entry.schema_id.cmp(&id)).is_err(){return Err("E_RECORD_SCHEMA_INVALID: WNGR2 schema identity missing".into());}
    }}}
    if let Some(map)=schema_type_map.as_mut(){map.types.sort_by(|a,b|a.schema_id.cmp(&b.schema_id));}
    lib.schema_type_map=schema_type_map;
    if crate::hot_schema::graph::collection_feature(project) {
        let mut namespaces:HashMap<PathBuf,Option<String>>=HashMap::new();
        let mut namespace=|module:usize|{
            let root=&project.modules[module].package_root;
            namespaces.entry(root.clone()).or_insert_with(||schema_package_namespace(build,consumed,root)).clone()
        };
        // Do not emit an erased graph image if a marked collection schema
        // lacks an author-declared persistent package namespace.
        for def in project.structs.values(){
            if let Ok(Some(schema))=crate::hot_schema::read(def){
                if schema.fields.values().any(|field|crate::hot_schema::graph::collection(field.ty)){
                    let ns=namespace(def.module).ok_or("E_HOT_SCHEMA_INVALID: typed collection schema requires package stable_id")?;
                    let id=crate::stable_symbols::schema_identity_id(&ns,"hot",schema.id);
                    if lib.schema_identities.binary_search_by(|entry|entry.schema_id.cmp(&id)).is_err(){
                        return Err("E_HOT_SCHEMA_INVALID: typed collection schema identity missing".into());
                    }
                }
            }
        }
        for (key,g) in &project.globals{
            if !g.hot||!crate::hot_schema::graph::collection(&g.ty)
                ||!crate::hot_schema::graph::valid_field(project,g.module,&g.ty){continue;}
            let ns=namespace(g.module).ok_or("E_HOT_SCHEMA_INVALID: typed hot collection root requires package stable_id")?;
            let slot=*global_slots.get(key).ok_or("E_HOT_SCHEMA_INVALID: typed hot collection root has no WBC slot")?;
            let ty=crate::hot_schema::field_identity_type(project,&ns,&g.ty);
            lib.hot_graph_globals.push(crate::hybrid::container::HotGraphGlobalEntry{slot,ty});
        }
        lib.hot_graph_globals.sort_by_key(|root|root.slot);
    }
    let mut capabilities: Vec<String> = project
        .required_capabilities()
        .chain(project.referenced_capabilities())
        .map(str::to_owned)
        .collect();
    capabilities.sort();
    capabilities.dedup();
    lib.required_capabilities = capabilities;
    if let Some(allowed) = &build.allowed_modules {
        let mut allow: Vec<String> = allowed.iter().cloned().collect();
        allow.sort();
        let mut deny: Vec<String> = build.pruned_modules.iter().cloned().collect();
        deny.sort();
        let mut policy = crate::manifest::ModulePolicy {
            allow,
            deny,
            profiles: std::collections::BTreeMap::new(),
        };
        if policy.is_default() {
            // Preserve the distinction between an open default and an
            // explicitly empty selected profile.
            policy.profiles.insert(
                "default".into(),
                crate::manifest::ModuleProfile::default(),
            );
        }
        lib.policy = Some(policy);
    }
    lib.selected_profile = build.profile.clone();
    lib.static_paths = project.static_paths.clone();
    let bytes = lib.encode().map_err(|e| format!("E_HYBRID_ENCODE: {e}"))?;
    Ok((lib, bytes, report))
}

/// 供测试与调用方使用：直接对已检查工程构建（`single_file` 根目录为空）。
pub fn build_lib2_project(
    project: Arc<CheckedProject>,
    name: &str,
) -> Result<(Lib2Image, Vec<u8>, BuildReport), String> {
    let build = Build::from_checked(project, std::path::PathBuf::from("."), name, "0.0.0");
    build_lib2(&build, ArchiveTarget::Server)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;
    use crate::hybrid::bytecode::{verify_unit, VerifyContext, VmHost, Value};
    use crate::hybrid::abi::FieldHandle;
    use std::collections::HashMap;
    use std::sync::Arc;

    struct NoHost;
    impl VmHost for NoHost {
        fn call_native(&mut self, _m: MethodHandle, _a: &[Value]) -> Result<Value, crate::hybrid::bytecode::VmError> {
            Err(crate::hybrid::bytecode::VmError::Native("unexpected".into()))
        }
        fn new_object(&mut self, _t: crate::hybrid::abi::TypeHandle) -> Result<u64, crate::hybrid::bytecode::VmError> {
            Err(crate::hybrid::bytecode::VmError::Native("unexpected".into()))
        }
        fn get_field(&mut self, _o: u64, _f: FieldHandle) -> Result<Value, crate::hybrid::bytecode::VmError> {
            Err(crate::hybrid::bytecode::VmError::Native("unexpected".into()))
        }
        fn set_field(&mut self, _o: u64, _f: FieldHandle, _v: Value) -> Result<(), crate::hybrid::bytecode::VmError> {
            Err(crate::hybrid::bytecode::VmError::Native("unexpected".into()))
        }
    }


    #[test]
    fn provisional_scalar_relocation_is_byte_exact_and_fixed_point_safe() {
        let entry = "Main.wang";
        // Same fresh checked graph, compare old lowering with exact template link.
        let src = "pub fn Leaf(n:int32)->int32 { return n+2; } pub fn Branch(n:int32)->int32 { if(n<0){ return Leaf(0); } return Leaf(n)*2; } fn main() {}";
        let project = build_sources(entry, &[(entry.into(), src.into())]).unwrap();
        let build = Build::from_checked(project, PathBuf::from("."), "scalar-relocation", "0.0.0");
        let (image,bytes,report) = build_lib2_inner(&build, ArchiveTarget::Server, false, None, true).unwrap();
        let (_,cold,mut old_report) = build_lib2_inner(&build, ArchiveTarget::Server,false,None,false).unwrap();
        assert_eq!(bytes,cold);
        assert_eq!(report.reused_scalar_lowering,2);
        old_report.reused_scalar_lowering=2;
        assert_eq!(report,old_report);
        let loaded=Lib2Image::decode(&bytes).unwrap();
        assert_eq!(loaded,image);
        let methods=&loaded.code.methods;
        let branch=loaded.image.methods.iter().find(|m|m.name=="Branch").unwrap().code.unwrap().method as usize;
        let natives=HashMap::new();
        let fields=HashMap::new();
        let ctx=VerifyContext{natives:&natives,fields:&fields};
        verify_unit(methods,&ctx).unwrap();
        for (n,result) in [(-1,2),(5,14)] {
            assert_eq!(crate::hybrid::bytecode::run(&loaded.code,branch,&[Value::I32(n)],&mut NoHost,&ctx).unwrap(),Value::I32(result));
        }
        // A removed provisional callee invalidates its cached caller, preserving
        // the prior fixed point and exact error/bytes. No source fallback is added.
        let source="fn helper(){ const _=Ptr.Alloc(8); } pub fn Sum(n:int32)->int32 {helper(); return n;} fn main(){}";
        let project=build_sources(entry,&[(entry.into(),source.into())]).unwrap();
        let build=Build::from_checked(project,PathBuf::from("."),"scalar-reject","0.0.0");
        let (_,bytes,report)=build_lib2_inner(&build,ArchiveTarget::Server,false,None,true).unwrap();
        let (_,cold,old)=build_lib2_inner(&build,ArchiveTarget::Server,false,None,false).unwrap();
        assert_eq!(bytes,cold);
        assert_eq!(report,old);
        assert!(report.aot_only.iter().any(|f|f.key.ends_with("::Sum")));
    }

    #[test]
    fn scalar_template_exact_relocation_preimages_and_current_targets() {
        use crate::hybrid::bytecode::{Instruction,MethodCode,MethodSig,Op,RegType};
        let candidates=vec!["m0::Branch".to_owned(),"m1::Leaf".to_owned()];
        let expected=vec![candidates[1].clone()];
        let code=MethodCode{sig:MethodSig::new(vec![],RegType::I32),num_regs:1,
            code:vec![Instruction::new(Op::CallLocal,0,0,0,1),Instruction::new(Op::Ret,0,1,0,0)],
            pool:vec![],handlers:vec![]};
        let make=||ScalarTemplate::extract(code.clone(),&expected,&candidates).unwrap();
        let index=HashMap::from([("m1::Leaf",0),("m0::Branch",1)]);
        assert_eq!(make().link(&index).unwrap().code[0].imm,0);
        assert!(make().link(&HashMap::from([("m9::Leaf",0)])).is_err());
        let mut duplicate=make();
        duplicate.relocations.push(duplicate.relocations[0].clone());
        assert!(duplicate.link(&index).is_err());
        let mut stale=make();stale.code.code[0].imm=0;
        assert!(stale.link(&index).is_err());
        assert!(ScalarTemplate::extract(code.clone(),&[],&candidates).is_none());
        let mut bad=code;
        bad.code[0]=Instruction::new(Op::CallNative,0,0,0,1);
        assert!(ScalarTemplate::extract(bad,&expected,&candidates).is_none());
    }


    #[test]
    fn fresh_scalar_templates_link_across_distinct_checked_graph_orders_and_changes(){
        fn checked(source:&str,shared:&str,independent:bool)->Build{
            let mut files=vec![
                ("Main.wang".into(),source.into()),
                ("Shared.wang".into(),shared.into()),
                ("Bridge.wang".into(),"import \"Shared.wang\"; pub fn Total(n:int32)->int32{ if(n<0){return Shared.Value(0);} return Shared.Value(n)*2; }".into()),
            ];
            if independent{
                files.push(("Independent.wang".into(),"pub fn Extra(n:int32)->int32{return n-1;}".into()));
            }
            let graph=build_sources("Main.wang",&files).unwrap();
            Build::from_checked(graph,PathBuf::from("."),"scalar-graph-reuse","1.0.0")
        }
        let shared="pub fn Value(n:int32)->int32{return n+2;}";
        let a_src="import \"Bridge.wang\"; import \"Shared.wang\"; pub fn Probe(n:int32)->int32{return Bridge.Total(n)+Shared.Value(n);} fn main(){}";
        let b_src="import \"Independent.wang\"; import \"Shared.wang\"; import \"Bridge.wang\"; pub fn Probe(n:int32)->int32{return Bridge.Total(n)+Shared.Value(n);} fn main(){}";
        let a=checked(a_src,shared,false);
        let b=checked(b_src,shared,true);
        let read_index=|lib:&Lib2Image,name:&str|lib.image.methods.iter().find(|m|m.name==name).unwrap().code.unwrap().method;
        let run_probe=|lib:&Lib2Image,n:i32|{
            let natives=HashMap::new();
            let fields=HashMap::new();
            let ctx=VerifyContext{natives:&natives,fields:&fields};
            verify_unit(&lib.code.methods,&ctx).unwrap();
            crate::hybrid::bytecode::run(&lib.code,read_index(lib,"Probe") as usize,&[Value::I32(n)],&mut NoHost,&ctx).unwrap()
        };
        let build_exact=|build:&Build|{
            let (image,bytes,report)=build_lib2_inner(build,ArchiveTarget::Server,false,None,true).unwrap();
            let (_,old,mut old_report)=build_lib2_inner(build,ArchiveTarget::Server,false,None,false).unwrap();
            assert_eq!(bytes,old);
            old_report.reused_scalar_lowering=report.reused_scalar_lowering;
            assert_eq!(report,old_report);
            let decoded=Lib2Image::decode(&bytes).unwrap();
            assert_eq!(decoded,image);
            (decoded,bytes,report)
        };
        let (first,a_bytes,a_stats)=build_exact(&a);
        let (second,b_bytes,b_stats)=build_exact(&b);
        assert!(a_stats.reused_scalar_lowering>=3);
        assert!(b_stats.reused_scalar_lowering>=4);
        // A/B are distinct checked graph orders; the additional independent
        // module shifts at least one actual code index, not just a source name.
        assert!(read_index(&first,"Value")!=read_index(&second,"Value")
            || read_index(&first,"Total")!=read_index(&second,"Total"));
        for lib in [&first,&second]{assert_eq!(run_probe(lib,5),Value::I32(21));assert_eq!(run_probe(lib,-1),Value::I32(3));}
        let (_,repeat,repeat_stats)=build_exact(&a);
        assert_eq!(repeat,a_bytes);
        assert_eq!(repeat_stats.reused_scalar_lowering,a_stats.reused_scalar_lowering);
        // A fresh leaf body changes both consumer outputs; independent code
        // in the second graph is identical. No previous template escapes a
        // build, so this is not cross-member or persistent artifact reuse.
        let changed="pub fn Value(n:int32)->int32{return n+3;}";
        let (edit_a,edit_a_bytes,_)=build_exact(&checked(a_src,changed,false));
        let (edit_b,edit_b_bytes,_)=build_exact(&checked(b_src,changed,true));
        assert_ne!(edit_a_bytes,a_bytes);assert_ne!(edit_b_bytes,b_bytes);
        assert_eq!(run_probe(&edit_a,5),Value::I32(24));
        assert_eq!(run_probe(&edit_b,5),Value::I32(24));
        assert_eq!(second.code.methods[read_index(&second,"Extra") as usize],edit_b.code.methods[read_index(&edit_b,"Extra") as usize]);
        // Actual separate checked profile/version inputs, not policy fields
        // edited on an already-authorized graph. No template crosses builds.
        use crate::{manifest::{Manifest,ModuleProfile,Project},parser::ScriptInput};
        let profiled=|version:&str,body:&str|{
            let root=PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let mut manifest=Manifest::synthetic("scalar-policy","Probe.wang");
            manifest.package.version=version.into();
            manifest.modules.profiles.insert("isolated".into(),ModuleProfile::default());
            let project=Project{entry:root.join("Probe.wang"),root,manifest,single_file:true};
            crate::driver::build_script(&project,Some("isolated"),body.into(),ScriptInput::None).map(|pair|pair.0)
        };
        let scalar="pub fn Probe(n:int32)->int32{return n+2;} fn main(){}";
        for version in ["1.0.0","1.0.1"]{
            let build=profiled(version,scalar).unwrap();
            assert_eq!(build.package_version,version);
            let (changed_policy,_,policy_stats)=build_exact(&build);
            assert_eq!(changed_policy.selected_profile.as_deref(),Some("isolated"));
            assert_eq!(policy_stats.reused_scalar_lowering,1);
            assert_eq!(run_probe(&changed_policy,5),Value::I32(7));
        }
        let errors=profiled("1.0.1","pub fn Probe(n:int32)->int32{Io.Println(n);return n;} fn main(){}").err().unwrap();
        assert!(errors.iter().any(|d|d.code.as_deref()==Some("E_MODULE_DENIED")));
    }

    #[test]
    fn builds_valid_lib2_with_scalar_functions_and_aot_only_rest() {
        let source = "pub fn fib(n: int) -> int { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); }\n\
pub fn add(a: int, b: int) -> int { return a + b; }\n\
fn main() { const _x = add(1, 2); }";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (lib, bytes, report) = build_lib2_project(project, "demo").unwrap();

        // 线格式可被独立解码且摘要校验通过。
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(decoded, lib);
        assert_eq!(decoded.image.generation, 1);
        let program = decoded.program.as_ref().expect("build emits wbc-program/1");
        assert!(!program.modules.is_empty());
        assert_eq!(program.functions.len(), decoded.image.methods.len());
        assert!(program.functions.iter().any(|f| f.name == "fib" && f.code_index != u32::MAX));
        assert!(program.functions.iter().any(|f| f.name == "main" && f.code_index == u32::MAX));
        assert!(report.lowered.contains(&"m0::fib".to_string()));
        assert!(report.lowered.contains(&"m0::add".to_string()));
        // main 没有标量返回值，但签名是 void() 仍在镜像里，且必须保持 AOT-only。
        assert!(report.aot_only.iter().any(|u| u.key == "m0::main"));
        let main_def = decoded.image.methods.iter().find(|m| m.name == "main").unwrap();
        assert!(main_def.code.is_none());

        // 导出的都是公开且已降到字节码的方法。
        let exported: Vec<&str> = decoded.image.exports.iter().map(|e| e.name.as_str()).collect();
        assert!(exported.iter().any(|n| n.ends_with(".fib")));
        assert!(exported.iter().any(|n| n.ends_with(".add")));
        assert!(!exported.iter().any(|n| n.ends_with(".main")));

        // 字节码通过验证器并真的能跑：fib(10) == 55。
        let natives = HashMap::new();
        let fields = HashMap::new();
        let ctx = VerifyContext { natives: &natives, fields: &fields };
        verify_unit(&decoded.code.methods, &ctx).unwrap();
        let fib_index = decoded
            .image
            .methods
            .iter()
            .find(|m| m.name == "fib")
            .and_then(|m| m.code)
            .unwrap()
            .method as usize;
        let mut host = NoHost;
        assert_eq!(
            crate::hybrid::bytecode::run(&decoded.code, fib_index, &[Value::I64(10)], &mut host, &ctx).unwrap(),
            Value::I64(55)
        );
        let add_index = decoded
            .image
            .methods
            .iter()
            .find(|m| m.name == "add")
            .and_then(|m| m.code)
            .unwrap()
            .method as usize;
        assert_eq!(
            crate::hybrid::bytecode::run(&decoded.code, add_index, &[Value::I64(20), Value::I64(22)], &mut host, &ctx).unwrap(),
            Value::I64(42)
        );
    }

    #[test]
    fn caller_of_unlowered_function_is_not_lowered() {
        // `sum` 调用的 `helper` 使用了未 lowering 的 Ptr 命名空间（保持 AOT-only），
        // sum 必须保持 AOT-only，而不是生成一个悬空调用。
        let source = "fn helper() { const _ = Ptr.Alloc(8); }\n\
pub fn sum(n: int) -> int { helper(); return n; }\nfn main() {}";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, _bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(report.aot_only.iter().any(|u| u.key == "m0::helper"));
        assert!(!report.lowered.contains(&"m0::sum".to_string()), "{report:?}");
        assert!(report.aot_only.iter().any(|u| u.key == "m0::sum"));
    }

    #[test]
    fn lowers_class_fields_methods_and_interface_dispatch() {
        let source = "class Counter {\n\
    n: int;\n\
    fn inc(delta: int) -> int {\n\
        self.n = self.n + delta;\n\
        return self.n;\n\
    }\n\
}\n\
interface Shape {\n\
    fn area() -> int;\n\
}\n\
class Square implements Shape {\n\
    side: int;\n\
    fn area() -> int {\n\
        return self.side * self.side;\n\
    }\n\
}\n\
class Rect implements Shape {\n\
    w: int;\n\
    h: int;\n\
    fn area() -> int {\n\
        return self.w * self.h;\n\
    }\n\
}\n\
pub fn counter_run() -> int {\n\
    const c = new Counter { n: 5 };\n\
    c.inc(3);\n\
    return c.inc(2) + c.n;\n\
}\n\
pub fn poly_run() -> int {\n\
    const s: Shape = new Square { side: 4 };\n\
    const r: Shape = new Rect { w: 3, h: 5 };\n\
    return s.area() + r.area();\n\
}\n\
fn main() {}";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in [
            "m0::Counter::inc",
            "m0::Square::area",
            "m0::Rect::area",
            "m0::counter_run",
            "m0::poly_run",
        ] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".counter_run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(20));
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".poly_run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(31));
    }
    #[test]
    fn lowers_string_builtins_and_runs_through_hybrid_host() {
        let source = "pub fn shout(s: string) -> string { return s.Trim().ToUpper(); }\n\
pub fn count(s: string) -> int { return s.Trim().Len(); }\n\
pub fn has(s: string, part: string) -> bool { return s.Contains(part); }\n\
pub fn cut(s: string) -> string { return s.Substr(1, 2); }\nfn main() {}";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(report.lowered.contains(&"m0::shout".to_string()), "{:?}", report.aot_only);
        assert!(report.lowered.contains(&"m0::count".to_string()), "{:?}", report.aot_only);
        assert!(report.lowered.contains(&"m0::has".to_string()), "{:?}", report.aot_only);
        assert!(report.lowered.contains(&"m0::cut".to_string()), "{:?}", report.aot_only);
        assert!(report.aot_only.iter().all(|u| u.key == "m0::main"), "{:?}", report.aot_only);

        let decoded = Lib2Image::decode(&bytes).unwrap();
        let program = decoded.program.as_ref().unwrap();
        assert!(program.types.iter().any(|t| t.name == "String"));
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let s = registry.handles_mut().intern_string("  AbCd  ");
        let part = registry.handles_mut().intern_string("Cd");
        let shout = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".shout"))
            .unwrap();
        let count = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".count"))
            .unwrap();
        let has = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".has"))
            .unwrap();
        let cut = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".cut"))
            .unwrap();
        let Value::Ref(shouted) = registry
            .call_export(&shout, &[Value::Ref(s)])
            .unwrap()
        else {
            panic!("string return must be a ref")
        };
        assert!(
            matches!(registry.resolve_handle(shouted), Some(crate::value::Value::Str(v)) if &*v == "ABCD")
        );
        assert_eq!(
            registry.call_export(&count, &[Value::Ref(s)]).unwrap(),
            Value::I64(4)
        );
        assert_eq!(
            registry
                .call_export(&has, &[Value::Ref(s), Value::Ref(part)])
                .unwrap(),
            Value::I64(1)
        );
        let raw = registry.handles_mut().intern_string("a王bc");
        let Value::Ref(cut_out) = registry
            .call_export(&cut, &[Value::Ref(raw)])
            .unwrap()
        else {
            panic!("substr must be a ref")
        };
        assert!(
            matches!(registry.resolve_handle(cut_out), Some(crate::value::Value::Str(v)) if &*v == "王b")
        );
    }

    #[test]
    fn lowers_collections_and_bytes_to_wbc_and_runs() {
        let source = "pub fn list_sum() -> int {\
    const xs: List<int> = [1, 2, 3];\
    xs.Push(4);\
    return xs.Get(0) + xs.Get(1) + xs.Get(2) + xs.Get(3) + xs.Len();\
}\
pub fn list_join() -> string {\
    const xs: List<string> = [\"a\", \"b\"];\
    xs.Add(\"c\");\
    return xs.Join(\"-\");\
}\
pub fn list_has() -> bool {\
    const xs: List<int> = [7, 9];\
    return xs.Contains(9);\
}\
pub fn bytes_roundtrip() -> string {\
    const b = b\"abc\";\
    return b.AsString();\
}\
pub fn bytes_slice_len() -> int {\
    const b = b\"abcdef\";\
    const c = b.Slice(1, 4);\
    return c.Len() + b.Get(0) + c[1];\
}\
pub fn map_set_get() -> string {\
    const m: Map<string, string> = Map.New();\
    m.Set(\"k\", \"v\");\
    m.Set(\"k2\", \"w\");\
    const has = m.Has(\"k\");\
    const out = m.GetOr(\"none\", \"fb\");\
    return out;\
}\
pub fn set_roundtrip() -> bool {\
    const s: Set<string> = Set.New();\
    s.Add(\"a\");\
    const again = s.Add(\"a\");\
    return s.Has(\"a\");\
}\
fn main() {}";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in [
            "list_sum", "list_join", "list_has", "bytes_roundtrip",
            "bytes_slice_len", "map_set_get", "set_roundtrip",
        ] {
            let key = format!("m0::{name}");
            assert!(
                report.lowered.contains(&key),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry
                .export_names()
                .into_iter()
                .find(|n| n.ends_with(suffix))
                .unwrap()
        };
        let name = export(&registry, ".list_sum");
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(14));
        let name = export(&registry, ".list_join");
        let Value::Ref(joined) = registry.call_export(&name, &[]).unwrap() else { panic!() };
        assert!(matches!(registry.resolve_handle(joined), Some(crate::value::Value::Str(v)) if &*v == "a-b-c"));
        let name = export(&registry, ".list_has");
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(1));
        let name = export(&registry, ".bytes_roundtrip");
        let Value::Ref(text) = registry.call_export(&name, &[]).unwrap() else { panic!() };
        assert!(matches!(registry.resolve_handle(text), Some(crate::value::Value::Str(v)) if &*v == "abc"));
        let name = export(&registry, ".bytes_slice_len");
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(199));
        let name = export(&registry, ".map_set_get");
        let Value::Ref(v) = registry.call_export(&name, &[]).unwrap() else { panic!() };
        assert!(matches!(registry.resolve_handle(v), Some(crate::value::Value::Str(s)) if &*s == "fb"));
        let name = export(&registry, ".set_roundtrip");
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(1));
    }

    #[test]
    fn lowers_scalar_generic_instances() {
        let source = "fn identity<T>(value: T) -> T { return value; }\n\
fn first<T, U>(left: T, right: U) -> T { return left; }\n\
pub fn generic_i64() -> int { return identity(42); }\n\
pub fn generic_str() -> string { return identity(\"neko\"); }\n\
pub fn generic_mixed() -> int { return first(7, \"ignored\"); }\n\
fn main() {}";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["generic_i64", "generic_str", "generic_mixed"] {
            let key = format!("m0::{name}");
            assert!(
                report.lowered.contains(&key),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry
                .export_names()
                .into_iter()
                .find(|n| n.ends_with(suffix))
                .unwrap()
        };
        assert_eq!(registry.call_export(&export(&registry, ".generic_i64"), &[]).unwrap(), Value::I64(42));
        let Value::Ref(s) = registry.call_export(&export(&registry, ".generic_str"), &[]).unwrap() else { panic!() };
        assert!(matches!(registry.resolve_handle(s), Some(crate::value::Value::Str(v)) if &*v == "neko"));
        assert_eq!(registry.call_export(&export(&registry, ".generic_mixed"), &[]).unwrap(), Value::I64(7));
    }

    #[test]
    fn lowers_enum_constants_matches_and_abi() {
        let source = "enum Color { Red = 1, Green = 2 }\n\
pub fn pick(flag: bool) -> Color { if (flag) { return Color.Green; } return Color.Red; }\n\
pub fn score(c: Color) -> int { return match (c) { Color.Red => 10, Color.Green => 20 }; }\n\
pub fn is_green(c: Color) -> bool { return c == Color.Green; }\n\
fn main() {}";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["pick", "score", "is_green"] {
            let key = format!("m0::{name}");
            assert!(
                report.lowered.contains(&key),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry
                .export_names()
                .into_iter()
                .find(|n| n.ends_with(suffix))
                .unwrap()
        };
        let pick = export(&registry, ".pick");
        assert_eq!(registry.call_export(&pick, &[Value::I64(1)]).unwrap(), Value::I64(2));
        assert_eq!(registry.call_export(&pick, &[Value::I64(0)]).unwrap(), Value::I64(1));
        let score = export(&registry, ".score");
        assert_eq!(registry.call_export(&score, &[Value::I64(1)]).unwrap(), Value::I64(10));
        assert_eq!(registry.call_export(&score, &[Value::I64(2)]).unwrap(), Value::I64(20));
                let is_green = export(&registry, ".is_green");
        assert_eq!(registry.call_export(&is_green, &[Value::I64(2)]).unwrap(), Value::I64(1));
        assert_eq!(registry.call_export(&is_green, &[Value::I64(1)]).unwrap(), Value::I64(0));
    }

    #[test]
    fn lowers_string_interpolation_and_tostring() {
        let source = "pub fn render(n: int, s: string, f: float64, b: bool) -> string {\n\
    return \"n={n}|s={s}|f={f}|b={b}\";\n\
}\n\
pub fn stringify(n: int) -> string { return ToString(n); }\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["render", "stringify"] {
            let key = format!("m0::{name}");
            assert!(report.lowered.contains(&key), "missing {key}; aot_only={:?}", report.aot_only);
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry.export_names().into_iter().find(|n| n.ends_with(suffix)).unwrap()
        };
        let render = export(&registry, ".render");
        let stringify = export(&registry, ".stringify");
        let mut vm = crate::Vm::new(crate::BufferHost::new());
        vm.load_hybrid_module(&bytes).unwrap();
        let out = vm.call_hybrid_export(&render, &[
            crate::Value::Int(7),
            crate::Value::str("neko"),
            crate::Value::Float(2.5),
            crate::Value::Bool(true),
        ]).unwrap();
        assert_eq!(out.display(), "n=7|s=neko|f=2.5|b=true");
        let out = vm.call_hybrid_export(&stringify, &[crate::Value::Int(-42)]).unwrap();
        assert_eq!(out.display(), "-42");
    }

    #[test]
    fn lowers_scalar_map_and_set_methods() {
        let source = "pub fn map_ops() -> int {\n\
    const m: Map<int32, int32> = Map.New();\n\
    m.Set(1, 10);\n\
    m.Set(2, 20);\n\
    if (!m.Has(2)) { return 0; }\n\
    const a = m.Get(1);\n\
    const b = m.GetOr(3, 30);\n\
    const r = m.Remove(2);\n\
    return a + b + r + m.Len();\n\
}\n\
pub fn set_ops() -> int {\n\
    const s: Set<int32> = Set.New();\n\
    s.Add(4);\n\
    s.Add(5);\n\
    s.Add(4);\n\
    if (!s.Has(5)) { return 0; }\n\
    const removed = s.Remove(4);\n\
    if (removed) { return s.Len() * 10 + 1; }\n\
    return s.Len() * 10;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["map_ops", "set_ops"] {
            let key = format!("m0::{name}");
            assert!(report.lowered.contains(&key), "missing {key}; aot_only={:?}", report.aot_only);
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let map_ops = registry.export_names().into_iter().find(|n| n.ends_with(".map_ops")).unwrap();
        let set_ops = registry.export_names().into_iter().find(|n| n.ends_with(".set_ops")).unwrap();
        assert_eq!(registry.call_export(&map_ops, &[]).unwrap(), Value::I64(61));
        assert_eq!(registry.call_export(&set_ops, &[]).unwrap(), Value::I64(11));
    }

    #[test]
    fn lowers_linq_callbacks_to_wbc_and_runs() {
        let source = r#"fn is_even(n: int) -> bool {
    return n % 2 == 0;
}
fn square(n: int) -> int {
    return n * n;
}
fn suffix(n: int) -> string {
    return ToString(n);
}
pub fn linq_ops() -> int {
    const xs: List<int> = List.New();
    xs.Push(1);
    xs.Push(2);
    xs.Push(3);
    xs.Push(4);
    const evens = xs.Where(is_even);
    const squares = evens.Map(square);
    const any = xs.Any(is_even);
    const all = xs.All(is_even);
    const count = xs.Count(is_even);
    const first = xs.First(is_even);
    const labels = xs.Map(suffix);
    const label0 = labels.First();
    const label_count = labels.Count();
    if (!any || all || count != 2 || first != 2) { return -1; }
    if (!label0.Contains("1") || label_count != 4) { return -2; }
    if (squares.Count() != 2 || evens.Count() != 2 || squares.First() != 4) { return -3; }
    return squares.First();
}
fn main() {}
"#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["linq_ops", "is_even", "square", "suffix"] {
            let key = format!("m0::{name}");
            assert!(report.lowered.contains(&key), "missing {key}; aot_only={:?}", report.aot_only);
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let linq_ops = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".linq_ops"))
            .unwrap();
        assert_eq!(registry.call_export(&linq_ops, &[]).unwrap(), Value::I64(4));
    }

    #[test]
    fn lowers_json_and_yaml_builtins() {
        let source = r##"pub fn json_ops() -> int {
    const j = Json.Parse(r#"{"a":[4,5],"name":"neko"}"#);
    const name = j.Get("name").AsString();
    const first = j.Get("a[0]").AsI64();
    const obj = Json.Object();
    obj.Put("n", Json.FromString(name));
    obj.Put("v", Json.FromI64(first));
    const text = obj.Stringify();
    if (!obj.Has("v")) { return 0; }
    if (!text.Contains("neko")) { return 0; }
    return obj.Get("v").AsI64() + obj.Len();
}
pub fn yaml_ops() -> string {
    const j = Yaml.Parse("name: neko\ncount: 7\n");
    return j.Get("name").AsString();
}
fn main() {}
"##;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["json_ops", "yaml_ops"] {
            let key = format!("m0::{name}");
            assert!(report.lowered.contains(&key), "missing {key}; aot_only={:?}", report.aot_only);
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry.export_names().into_iter().find(|n| n.ends_with(suffix)).unwrap()
        };
        let json_ops = export(&registry, ".json_ops");
        let yaml_ops = export(&registry, ".yaml_ops");
        assert_eq!(registry.call_export(&json_ops, &[]).unwrap(), Value::I64(6));
        let Value::Ref(h) = registry.call_export(&yaml_ops, &[]).unwrap() else { panic!() };
        assert!(matches!(registry.resolve_handle(h), Some(crate::value::Value::Str(v)) if &*v == "neko"));
    }

    #[test]
    fn lowers_globals_and_runs_with_init_order() {
        let source = "const base: int = 10;\n\
var visits: int = 0;\n\
var unset: int;\n\
const tag: string = \"go\";\n\
pub fn bump(n: int) -> int { visits += n; return visits + base; }\n\
pub fn unset_value() -> int { return unset; }\n\
pub fn tag_text() -> string { return tag; }\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for name in ["bump", "unset_value", "tag_text"] {
            let key = format!("m0::{name}");
            assert!(report.lowered.contains(&key), "missing {key}; aot_only={:?}", report.aot_only);
        }
        let program = lib.program.as_ref().unwrap();
        assert_eq!(program.globals.len(), 4);
        assert_ne!(program.global_init, u32::MAX);
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry.export_names().into_iter().find(|n| n.ends_with(suffix)).unwrap()
        };
        let bump = export(&registry, ".bump");
        assert_eq!(registry.call_export(&bump, &[Value::I64(2)]).unwrap(), Value::I64(12));
        assert_eq!(registry.call_export(&bump, &[Value::I64(3)]).unwrap(), Value::I64(15));
        let unset = export(&registry, ".unset_value");
        assert_eq!(registry.call_export(&unset, &[]).unwrap(), Value::I64(0));
        let tag = export(&registry, ".tag_text");
        let Value::Ref(h) = registry.call_export(&tag, &[]).unwrap() else { panic!() };
        assert!(matches!(registry.resolve_handle(h), Some(crate::value::Value::Str(v)) if &*v == "go"));
    }

    #[test]
    fn hot_globals_survive_reload_and_cold_globals_reset() {
        let v1 = "hot var session: int = 10;\n\
var plain: int = 5;\n\
pub fn bump(n: int) -> int { session += n; plain += n; return session * 100 + plain; }\n\
pub fn state() -> int { return session * 100 + plain; }\n\
fn main() {}\n";
        let v2 = "hot var session: int = 999;\n\
var plain: int = 50;\n\
pub fn bump(n: int) -> int { session += n; plain += n; return session * 100 + plain; }\n\
pub fn state() -> int { return session * 100 + plain; }\n\
fn main() {}\n";
        let build = |source: &str| {
            let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
            build_lib2_project(project, "demo").unwrap()
        };
        let (_l1, bytes1, r1) = build(v1);
        let (_l2, bytes2, r2) = build(v2);
        for r in [&r1, &r2] {
            for name in ["bump", "state"] {
                assert!(r.lowered.contains(&format!("m0::{name}")), "{:?}", r.aot_only);
            }
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes1).unwrap();
        let export = |registry: &crate::hybrid::vm::HybridRegistry, suffix: &str| {
            registry.export_names().into_iter().find(|n| n.ends_with(suffix)).unwrap()
        };
        let bump = export(&registry, ".bump");
        let state = export(&registry, ".state");
        assert_eq!(registry.call_export(&bump, &[Value::I64(3)]).unwrap(), Value::I64(1308));

        registry.load(&bytes2).unwrap();
        let state2 = registry.export_names().into_iter().find(|n| n.ends_with(".state")).unwrap();
        let _ = state;
        // session kept 13; plain reinitialized to 50 => 1350.
        assert_eq!(registry.call_export(&state2, &[]).unwrap(), Value::I64(1350));
        let bump2 = registry.export_names().into_iter().find(|n| n.ends_with(".bump")).unwrap();
        assert_eq!(registry.call_export(&bump2, &[Value::I64(1)]).unwrap(), Value::I64(1451));
    }

    #[test]
    fn narrow_and_float32_globals_lower_with_dependents() {
        let source = "const ratio: float32 = 1.0;\n\
const small: int8 = -7;\n\
pub fn read_it() -> float32 { return ratio; }\n\
pub fn read_small() -> int8 { return small; }\n\
pub fn pure(a: int) -> int { return a + 1; }\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (lib, _bytes, report) = build_lib2_project(project, "demo").unwrap();
        let program = lib.program.as_ref().unwrap();
        assert_eq!(program.globals.len(), 2);
        assert_eq!(program.globals[0].reg_type, 8);
        assert_eq!(program.globals[1].reg_type, 4);
        assert_ne!(program.global_init, u32::MAX);
        for key in ["m0::pure", "m0::read_it", "m0::read_small"] {
            assert!(report.lowered.contains(&key.to_string()), "missing {key}");
        }
    }

    #[test]
    fn lowers_inline_option_result_try_combinators_and_equality() {
        let source = "fn inc(x: int32) -> int32 { return x + 1; }\n\
fn half(x: int32) -> Result<int32, int32> {\n\
    if (x < 0) { return Result.Error(9); }\n\
    return Result.Ok(x / 2);\n\
}\n\
fn recover(e: int32) -> Result<int32, int32> { return Result.Ok(e + 100); }\n\
fn try_parse(v: int32) -> Result<int32, int32> {\n\
    if (v < 0) { return Result.Error(-1); }\n\
    return Result.Ok(v * 2);\n\
}\n\
fn relay(v: int32) -> Result<int32, int32> {\n\
    const x = Result.Try(try_parse(v));\n\
    return Result.Ok(x + 1);\n\
}\n\
pub fn option_pass() -> int {\n\
    const a: Option<int32> = Option.Some(7);\n\
    const b: Option<int32> = Option.None();\n\
    const c = match (a) { Option.Some(x) => x, Option.None() => 0 };\n\
    const d = match (b) { Option.Some(x) => x, Option.None() => 3 };\n\
    return c * 10 + d;\n\
}\n\
pub fn split_option() -> int {\n\
    const a: Option<int64> = Option.Some(10000000000);\n\
    const b: Option<int64> = Option.None();\n\
    const x = match (a) { Option.Some(v) => v, Option.None() => 0 };\n\
    const y = match (b) { Option.Some(v) => v, Option.None() => 5 };\n\
    return (x as int) + y;\n\
}\n\
pub fn result_ops() -> int {\n\
    const a: Result<int32, int32> = Result.Ok(20);\n\
    const b: Result<int32, int32> = Result.Error(-3);\n\
    const c = Result.Map(a, inc);\n\
    const d = Result.AndThen(c, half);\n\
    const e = Result.AndThen(Result.Error(7), half);\n\
    const f = Result.OrElse(e, recover);\n\
    const g = Result.MapErr(b, inc);\n\
    const x = Result.UnwrapOr(d, 0);\n\
    const y = Result.ErrorOr(g, 0);\n\
    const z = Result.UnwrapOr(f, 0);\n\
    return x * 1000 + (y + 10) * 10 + (z - 107);\n\
}\n\
pub fn try_ops() -> int {\n\
    const ok = Result.UnwrapOr(relay(5), -99);\n\
    const bad = Result.ErrorOr(relay(-1), -99);\n\
    return ok * 100 + (bad + 99);\n\
}\n\
pub fn eq_ops() -> int {\n\
    const a: Result<int32, int32> = Result.Ok(1);\n\
    const b: Result<int32, int32> = Result.Ok(1);\n\
    const c: Result<int32, int32> = Result.Error(1);\n\
    const x: Option<bool> = Option.Some(false);\n\
    const y: Option<bool> = Option.Some(false);\n\
    var score: int = 0;\n\
    if (a == b) { score += 1; }\n\
    if (a != c) { score += 2; }\n\
    if (x == y) { score += 4; }\n\
    if (x != Option.None()) { score += 8; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in [
            "m0::option_pass",
            "m0::split_option",
            "m0::result_ops",
            "m0::try_ops",
            "m0::eq_ops",
        ] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let call = |registry: &mut crate::hybrid::vm::HybridRegistry, suffix: &str| {
            let name = registry
                .export_names()
                .into_iter()
                .find(|n| n.ends_with(suffix))
                .unwrap();
            registry.call_export(&name, &[]).unwrap()
        };
        assert_eq!(call(&mut registry, ".option_pass"), Value::I64(73));
        assert_eq!(call(&mut registry, ".split_option"), Value::I64(10000000005));
        assert_eq!(call(&mut registry, ".result_ops"), Value::I64(10080));
        assert_eq!(call(&mut registry, ".try_ops"), Value::I64(1198));
        assert_eq!(call(&mut registry, ".eq_ops"), Value::I64(15));
    }

    #[test]
    fn lowers_owned_string_result_payloads_and_equality() {
        let source = "fn ok_text() -> Result<string, int32> { return Result.Ok(\"yes\"); }\n\
fn err_text() -> Result<string, int32> { return Result.Error(-5); }\n\
fn read_text(r: Result<string, int32>) -> int32 {\n\
    return match (r) {\n\
        Result.Ok(s) => s.Len(),\n\
        Result.Error(e) => e,\n\
    };\n\
}\n\
pub fn owned_result() -> int {\n\
    const a = ok_text();\n\
    const b = err_text();\n\
    const same: bool = ok_text() == ok_text();\n\
    var extra: int = 0;\n\
    if (same) { extra = 1; }\n\
    return read_text(a) * 10 + read_text(b) * 100 + extra;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::ok_text", "m0::err_text", "m0::read_text", "m0::owned_result"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".owned_result"))
            .unwrap();
        // 3*10 + (-5)*100 + 1 = 30 - 500 + 1 = -469
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(-469));
    }

    #[test]
    fn lowers_sequence_patterns_with_prefix_suffix_nesting_and_bool_heads() {
        let source = "fn classify(xs: ReadOnlyList<int>) -> int {\n\
    return match (xs) {\n\
        [] => 0,\n\
        [1, .., 9] => 1,\n\
        [_, 9] => 2,\n\
        [1, ..] => 3,\n\
        [.., 9] => 4,\n\
        [_, ..] => 5,\n\
    };\n\
}\n\
fn bools(xs: [bool]) -> int {\n\
    return match (xs) {\n\
        [] => 0,\n\
        [true, ..] => 1,\n\
        [false, ..] => 2,\n\
    };\n\
}\n\
pub fn run() -> int {\n\
    const a: List<int> = [];\n\
    const b: List<int> = [1];\n\
    b.Push(9);\n\
    const c: List<int> = [2, 9];\n\
    const d: List<int> = [1, 2];\n\
    const e: List<int> = [2, 3, 9];\n\
    const f: List<int> = [2, 3];\n\
    const nested: [[int]] = [[1, 2], [3, 4]];\n\
    const n = match (nested) { [[1, ..], [.., 4]] => 10, _ => 0 };\n\
    const empty: [bool] = [];\n\
    const yes: [bool] = [true, false];\n\
    const no: [bool] = [false];\n\
    return classify(a) + classify(b) * 10 + classify(c) * 100\n\
        + classify(d) * 1000 + classify(e) * 10000 + classify(f) * 100000\n\
        + n + bools(empty) * 1000000 + bools(yes) * 10000000 + bools(no) * 100000000;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::classify", "m0::bools", "m0::run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        // classify: 0,1,2,3,4,5; n=10; bools: 0,1,2
        assert_eq!(
            registry.call_export(&name, &[]).unwrap(),
            Value::I64(0 + 10 + 200 + 3000 + 40000 + 500000 + 10 + 0 + 10000000 + 200000000)
        );
    }

    #[test]
    fn lowers_string_equality_and_string_sequence_patterns() {
        let source = "pub fn classify(s: string) -> int {\n\
    var score: int = 0;\n\
    const a = match (s) { \"yes\" => 1, _ => 0 };\n\
    if (s == \"yes\") { score += 2; }\n\
    if (s != \"no\") { score += 4; }\n\
    const xs: List<string> = [s, \"tail\"];\n\
    const b = match (xs) { [\"yes\", ..] => 8, _ => 0 };\n\
    return a + score + b;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::classify".to_string()),
            "missing classify; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".classify"))
            .unwrap();
        let yes = registry.handles_mut().intern_string("yes");
        let no = registry.handles_mut().intern_string("no");
        // yes: 1 + 2 + 4 + 8 = 15; no: 0 + 0 + 0 + 0 = 0
        assert_eq!(
            registry.call_export(&name, &[Value::Ref(yes)]).unwrap(),
            Value::I64(15)
        );
        assert_eq!(
            registry.call_export(&name, &[Value::Ref(no)]).unwrap(),
            Value::I64(0)
        );
    }

    #[test]
    fn lowers_narrow_signed_and_unsigned_integer_operations_and_casts() {
        let source = "pub fn narrow() -> int {\n\
    const a: int8 = -128;\n\
    const b: int8 = -1;\n\
    const c: int8 = a - 1;\n\
    const d: uint8 = 255;\n\
    const e: uint8 = d + 2;\n\
    const f: uint16 = 65535;\n\
    const g: uint16 = f + 2;\n\
    const h: int16 = -32768;\n\
    const i: int16 = h - 1;\n\
    const q: int8 = a / b;\n\
    const u: uint8 = d / 2;\n\
    const j: int32 = c as int32;\n\
    const k: uint32 = d as uint32;\n\
    const l: int64 = c as int64;\n\
    const m: uint64 = d as uint64;\n\
    var score: int = 0;\n\
    if (c < b) { score += 1; }\n\
    if (d > 1) { score += 2; }\n\
    if (e == 1) { score += 4; }\n\
    if (g == 1) { score += 8; }\n\
    if (i == 32767) { score += 16; }\n\
    if (q == -128) { score += 32; }\n\
    if (u == 127) { score += 64; }\n\
    return score + (j as int) * 100 + (k as int) * 1000 + (l as int) * 10000 + (m as int) * 100000;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::narrow".to_string()),
            "missing narrow; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".narrow"))
            .unwrap();
        // score = 2+4+8+16+32+64 = 126 (c<b false)
        // j=127, k=255, l=127, m=255
        assert_eq!(
            registry.call_export(&name, &[]).unwrap(),
            Value::I64(126 + 12700 + 255000 + 1270000 + 25500000)
        );
    }

    #[test]
    fn lowers_narrow_result_payloads_and_try_propagation() {
        let source = "fn digit(code: uint8, zero: uint8) -> Result<int8, uint16> {\n\
    const difference = (code as int32) - (zero as int32);\n\
    if (difference < 0 || difference > 9) { return Result.Error(65535); }\n\
    return Result.Ok(difference as int8);\n\
}\n\
fn pair(a: uint8, b: uint8) -> Result<uint32, uint16> {\n\
    const first = Result.Try(digit(a, 48));\n\
    const second: int8 = Result.Try(digit(b, 48));\n\
    return Result.Ok((first as uint32) * 10 + (second as uint32));\n\
}\n\
pub fn run() -> int {\n\
    const a = Result.UnwrapOr(pair(48, 48), 0);\n\
    const b = Result.UnwrapOr(pair(55, 57), 0);\n\
    const c = Result.ErrorOr(pair(48, 123), 0);\n\
    const d = Result.UnwrapOr(pair(1, 48), 0);\n\
    return (a as int) * 1000000 + (b as int) * 1000 + (c as int) + (d as int);\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::digit", "m0::pair", "m0::run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(144535));
    }

    #[test]
    fn lowers_fixed_width_integer_shifts_across_signed_unsigned_and_narrow_widths() {
        let source = "pub fn shifts() -> int {\n\
    const one8: int8 = 1;\n\
    const a: int64 = Math.ShiftLeft(one8, 7);\n\
    const b: int64 = Math.ShiftLeft(one8 as int64, 7);\n\
    const neg8: int8 = -3;\n\
    const c: int8 = Math.ShiftRight(neg8, 1);\n\
    const oneu: uint8 = 1;\n\
    const d: uint8 = Math.ShiftLeft(oneu, 7);\n\
    const e: uint8 = Math.ShiftRight(d, 7);\n\
    const one32: uint32 = 1;\n\
    const f: uint32 = Math.ShiftLeft(one32, 31);\n\
    const g: uint32 = Math.ShiftRight(f, 31);\n\
    const all: uint64 = 18446744073709551615;\n\
    const h: uint64 = Math.ShiftRight(all, 63);\n\
    const high: uint32 = 2147483648;\n\
    var score: int = 0;\n\
    if (a == -128) { score += 1; }\n\
    if (b == 128) { score += 2; }\n\
    if (c == -2) { score += 4; }\n\
    if (d == 128) { score += 8; }\n\
    if (e == 1) { score += 16; }\n\
    if (f == high) { score += 32; }\n\
    if (g == 1) { score += 64; }\n\
    if (h == 1) { score += 128; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::shifts".to_string()),
            "missing shifts; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".shifts"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(255));
    }

    #[test]
    fn lowers_extension_calls_and_extension_functions() {
        let source = "class Box { n: int32; }\n\
@Extension(\"Plus\")\n\
pub fn box_plus(b: Box, d: int32) -> int32 { return b.n + d; }\n\
pub fn run() -> int {\n\
    const b = new Box { n: 40 };\n\
    return b.Plus(2);\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::box_plus", "m0::run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(42));
    }

    #[test]
    fn lowers_reflect_type_of_for_sequences_objects_and_strings() {
        let source = "class Order { id: int32; }\n\
pub fn run() -> bool {\n\
    const arr: [int] = [1, 2];\n\
    const list: List<int> = [1, 2];\n\
    const order = new Order { id: 7 };\n\
    return Reflect.TypeOf(arr) == \"array\"\n\
        && Reflect.TypeOf(list) == \"list\"\n\
        && Reflect.TypeOf(order) == \"Order\"\n\
        && Reflect.TypeOf(\"x\") == \"string\";\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::run".to_string()),
            "missing run; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(1));
    }

    #[test]
    fn lowers_scalar_math_builtins() {
        let source = "pub fn math_ops() -> bool {\n\
    const a = Math.Abs(-3.5);\n\
    const b = Math.Sqrt(9.0);\n\
    const c = Math.Round(2.5);\n\
    const d = Math.Pow(2.0, 3.0);\n\
    const e = Math.Floor(2.9);\n\
    const f = Math.Ceil(2.1);\n\
    const g = Math.Iabs(-7);\n\
    const h = Math.Imax(2, 9);\n\
    const i = Math.Imin(2, 9);\n\
    return a == 3.5 && b == 3.0 && c == 2.0 && d == 8.0\n\
        && e == 2.0 && f == 3.0 && g == 7 && h == 9 && i == 2\n\
        && Math.Pi() > 3.14;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::math_ops".to_string()),
            "missing math_ops; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".math_ops"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(1));
    }

    #[test]
    fn lowers_pod_value_structs_fields_nested_records_and_fixed_arrays() {
        let source = "struct Inner { value: int64; }\n\
struct Packet { inner: Inner; lane: [uint32; 2]; }\n\
struct Tagged { tag: uint32; id: int32; }\n\
pub fn run() -> int {\n\
    const p = new Packet {\n\
        lane: [7, 4294967295],\n\
        inner: new Inner { value: -9223372036854775807 - 1 },\n\
    };\n\
    const tagged = new Tagged { id: -7, tag: 2147483648 };\n\
    var copy = p;\n\
    copy = new Packet { inner: new Inner { value: 42 }, lane: [3, 4] };\n\
    const full: uint32 = 4294967295;\n\
    const high: uint32 = 2147483648;\n\
    const min: int64 = -9223372036854775807 - 1;\n\
    const idx: int32 = 1;\n\
    const dynamic = p.lane[idx];\n\
    var score: int = 0;\n\
    if (tagged.id == -7) { score += 1; }\n\
    if (p.inner.value == min) { score += 2; }\n\
    if (tagged.tag == high) { score += 4; }\n\
    if (p.lane[1] == full) { score += 8; }\n\
    if (copy.lane[0] == 3) { score += 16; }\n\
    if (copy.inner.value == 42) { score += 32; }\n\
    if (dynamic == full) { score += 64; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::run".to_string()),
            "missing run; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(127));
    }

    #[test]
    fn lowers_float32_value_struct_fields_and_arithmetic() {
        let source = "struct Sample { id: int32; x: float32; count: int32; scale: float32; }\n\
fn pack(x: float32) -> Sample {\n\
    return new Sample { id: 0, x: x, count: 1, scale: 3.0 };\n\
}\n\
pub fn run() -> int {\n\
    const p = pack(2.0);\n\
    const big = pack(16777216.0);\n\
    const one = pack(1.0);\n\
    const result = pack((big.x + one.x) - big.x);\n\
    var score: int = 0;\n\
    if (p.x == 2.0) { score += 1; }\n\
    if (p.scale == 3.0) { score += 2; }\n\
    if (result.x == 0.0) { score += 4; }\n\
    if (p.count == 1) { score += 8; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::run".to_string()),
            "missing run; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(15));
    }

    #[test]
    fn lowers_fma32_through_the_shared_exact_recipe() {
        let source = "pub fn fma() -> int {\n\
    const a = Math.Fma32(1.0, 1.5, 0.5);\n\
    const b = Math.Fma32(1.0, 0.5, 0.25);\n\
    var score: int = 0;\n\
    if (a == 2.0) { score += 1; }\n\
    if (b == 0.75) { score += 2; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::fma".to_string()),
            "missing fma; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".fma"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(3));
    }

    #[test]
    fn mandatory_global_buffer_defaults_before_effects() {
        let source = include_str!("../../../../tests/F2GlobalBufferQuery.test.wang");
        let project = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
        let build = Build::from_checked(project, PathBuf::from("."), "global-buffer-defaults", "0.0.0");
        let (_, bytes, report) = build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let entry = summary.exports.iter().find(|n| n.ends_with(".main")).unwrap();
        assert_eq!(registry.call_export(entry, &[]).unwrap(), Value::I64(0));
        let rejected = format!("{source}\nconst unsupported: ptr = Ptr.Null();");
        let project = build_sources("Main.wang", &[("Main.wang".into(), rejected)]).unwrap();
        let build = Build::from_checked(project, PathBuf::from("."), "global-buffer-negative", "0.0.0");
        assert!(build_wbc_executable(&build, ArchiveTarget::Server).unwrap_err().contains("mandatory module global slot"));
    }

    #[test]
    fn mandatory_global_any_literals_and_forwarding() {
        let source = include_str!("../../../../tests/InitializedAnyGlobals.test.wang");
        let project = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
        let build = Build::from_checked(project, PathBuf::from("."), "global-any-literal", "0.0.0");
        let (_, bytes, report) = build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let entry = summary.exports.iter().find(|n| n.ends_with(".main")).unwrap();
        assert_eq!(registry.call_export(entry, &[]).unwrap(), Value::I64(0));
        for source in ["const early: any = late; const late: any = 3;", "var missing: any;"] {
            let errors = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap_err();
            assert!(errors.iter().any(|e| matches!(e.code.as_deref(), Some("E_GLOBAL_INIT_ORDER" | "E_GLOBAL_INIT_REQUIRED"))));
        }
    }

    #[test]
    fn any_literal_preserves_current_generation_and_refuses_replacements() {
        let source = |literal:i64| format!("const slot: any = {literal}; pub fn selected() -> int64 {{ return slot as int64; }} fn main() {{}}");
        let make = |source:&str| {
            let p=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
            let build=Build::from_checked(p,PathBuf::from("."),"literal-reload","0.0.0");
            let (_,bytes,report)=build_wbc_executable(&build,ArchiveTarget::Server).unwrap();
            assert!(report.aot_only.is_empty(),"{report:?}");
            bytes
        };
        let old=make(&source(7));
        let changed=make(&source(8));
        let plain=make("pub fn selected() -> int64 { return 9; } fn main() {}");
        let mut registry=crate::hybrid::vm::HybridRegistry::new();
        let summary=registry.load(&old).unwrap();
        let entry=summary.exports.iter().find(|n|n.ends_with(".selected")).unwrap();
        for bytes in [&changed,&plain]{
            for preserve in [true,false]{
                let error=if preserve{registry.load(bytes)}else{registry.load_cold(bytes)}.unwrap_err();
                assert!(format!("{error:?}").contains("E_WBC_ANY_LITERAL_RELOAD"),"{error:?}");
                assert_eq!(registry.call_export(entry,&[]).unwrap(),Value::I64(7));
                assert_eq!(registry.archived_count(),0);
            }
        }
        let mut registry=crate::hybrid::vm::HybridRegistry::new();
        let summary=registry.load(&plain).unwrap();
        let entry=summary.exports.iter().find(|n|n.ends_with(".selected")).unwrap();
        assert!(format!("{:?}",registry.load(&changed).unwrap_err()).contains("E_WBC_ANY_LITERAL_RELOAD"));
        assert_eq!(registry.call_export(entry,&[]).unwrap(),Value::I64(9));
        assert_eq!(registry.archived_count(),0);
    }

    #[test]
    fn mandatory_unused_global_initializer_cannot_be_omitted() {
        let entry = "Main.wang";
        let valid = r#"
fn effect() -> int64 { Io.Println("INIT-WITNESS"); return 1; }
const witness: int64 = effect();
pub fn selected() -> int64 { return 7; }
fn main() {}
"#;
        let make = |source: &str| Build::from_checked(
            build_sources(entry, &[(entry.into(), source.into())]).unwrap(),
            PathBuf::from("."), "mandatory-global-init", "0.0.0");
        let build=make(valid);
        let (image, _, report)=build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        assert_ne!(image.program.as_ref().unwrap().global_init,u32::MAX);
        assert_eq!(image.program.as_ref().unwrap().globals.len(),1);
        let invalid=make(&format!("{valid}\nconst unused: ptr = Ptr.Null();\n"));
        for result in [
            build_wbc_executable(&invalid, ArchiveTarget::Server),
            build_lib2(&invalid, ArchiveTarget::Server),
        ] {
            let error=result.unwrap_err();
            assert!(error.contains("E_WBC_INCOMPLETE: mandatory module global slot"), "{error}");
            assert!(error.contains("unused"), "{error}");
        }
    }

    #[test]
    fn wbc_executable_bundle_lowers_and_exports_main() {
        let source = "fn main() {\n    var total: int = 0;\n    for i in 0..5 { total += i; }\n    if (total == 10) { Io.Println(\"wbc main ok\"); }\n}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let build = Build::from_checked(project, std::path::PathBuf::from("."), "demo", "0.0.0");
        let (_image, bytes, report) =
            build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(report.lowered.contains(&"m0::main".to_string()), "{report:?}");
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let entry = summary
            .exports
            .iter()
            .find(|name| name.ends_with(".main"))
            .cloned()
            .expect("main export");
        assert_eq!(registry.call_export(&entry, &[]).unwrap(), Value::I64(0));
    }

    #[test]
    fn lowers_dynamic_reflection_queries_through_string_dispatch() {
        let source = "@Entity(\"total\", \"units\")\nclass Report {\n    @Column(\"code\")\n    count: int32;\n}\n\
fn mark(text: string) -> string { return text; }\n\
pub fn reflect_dynamic() -> int {\n\
    var score: int = 0;\n\
    const target = mark(\"type:Report\");\n\
    if (Reflect.Kind(target) == \"type\") { score += 1; }\n\
    if (Reflect.Get(target, mark(\"Entity\"), mark(\"0\")) == \"total\") { score += 2; }\n\
    if (Reflect.Has(target, mark(\"Entity\"))) { score += 4; }\n\
    const fields = Reflect.Fields(mark(\"Report\"));\n\
    if (fields[0] == \"count\") { score += 8; }\n\
    if (Reflect.FieldType(target, mark(\"count\")) == \"int32\") { score += 16; }\n\
    if (Reflect.Annotations(target)[0] == \"Entity\") { score += 32; }\n\
    if (Reflect.FieldAnnotations(target, mark(\"count\"))[0] == \"Column\") { score += 64; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::reflect_dynamic".to_string()),
            "missing reflect_dynamic; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect_dynamic"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(127));
    }

    #[test]
    fn lowers_reflect_new_and_field_set() {
        let source = "class Probe {\n    hp: int;\n    label: string;\n}\n\
pub fn reflect_write() -> int {\n\
    const p = new Probe { hp: 0, label: \"\" };\n\
    Assert(Reflect.FieldSet(p, \"hp\", 7));\n\
    Assert(Reflect.FieldSet(p, \"label\", \"ok\"));\n\
    const q = Reflect.New(\"Probe\");\n\
    Assert(Reflect.IsType(q, \"Probe\"));\n\
    AssertEq(Reflect.TypeOf(q), \"Probe\");\n\
    var total: int = p.hp;\n\
    if (p.label == \"ok\") { total += 35; }\n\
    return total;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::reflect_write".to_string()),
            "missing reflect_write; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect_write"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(42));
    }

    #[test]
    fn lowers_sys_fs_native_queries_through_host_free_bridge() {
        let dir = format!(".wang-wbc-sysfs-{}", std::process::id());
        let source = format!(
            "pub fn sys_fs_case() -> int {{\n\
    Assert(Json.AsBool(Json.Get(Sys.FsGrant(\"all\"), \"ok\")));\n\
    Assert(Json.AsBool(Json.Get(Sys.FsMkdirAll(\"{dir}\"), \"ok\")));\n\
    const file = \"{dir}/a.txt\";\n\
    Assert(Json.AsBool(Json.Get(Sys.FsWriteText(file, \"hello\"), \"ok\")));\n\
    Assert(Json.AsBool(Json.Get(Sys.FsExists(file), \"value\")));\n\
    AssertEq(Json.AsString(Json.Get(Sys.FsReadText(file), \"value\")), \"hello\");\n\
    AssertEq(Json.Type(Json.Get(Sys.FsWalk(\"{dir}\"), \"value\")), \"array\");\n\
    Assert(Json.AsBool(Json.Get(Sys.FsRemoveAll(\"{dir}\"), \"ok\")));\n\
    Assert(!Json.AsBool(Json.Get(Sys.FsExists(\"{dir}\"), \"value\")));\n\
    Assert(Json.AsBool(Json.Get(Sys.FsRevoke(\"all\"), \"ok\")));\n\
    return 31;\n\
}}\n\
\nfn main() {{}}\n"
        );
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::sys_fs_case".to_string()),
            "missing sys_fs_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".sys_fs_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(31));
    }

    #[test]
    fn lowers_io_read_line_and_handle_byte_streams() {
        let path = format!(".wang-wbc-io-bytes-{}.bin", std::process::id());
        let source = format!(
            "class Handle {{\n    handle: int64;\n}}\n\
fn read_line_branch(flag: bool) -> string {{\n\
    if (flag) {{ return Io.ReadLine(); }}\n\
    return \"skipped\";\n\
}}\n\
fn io_write_case(path: string) -> int64 {{\n\
    Assert(Json.AsBool(Json.Get(Sys.FsGrant(\"all\"), \"ok\")));\n\
    const opened = Sys.FsOpenWriter(path);\n\
    Assert(Json.AsBool(Json.Get(opened, \"ok\")));\n\
    const wh = new Handle {{ handle: Json.AsI64(Json.Get(opened, \"value\")) }};\n\
    const data = Bytes.New(4);\n\
    data[0] = 0;\n\
    data[1] = 255;\n\
    data[2] = 65;\n\
    data[3] = 66;\n\
    const written = Io.WriteBytes(wh, data);\n\
    Assert(Json.AsBool(Json.Get(Sys.FsClose(wh.handle), \"ok\")));\n\
    return written;\n\
}}\n\
fn io_read_case(path: string) -> int {{\n\
    const read_open = Sys.FsOpenReader(path);\n\
    Assert(Json.AsBool(Json.Get(read_open, \"ok\")));\n\
    const rh = new Handle {{ handle: Json.AsI64(Json.Get(read_open, \"value\")) }};\n\
    const head = Io.ReadBytes(rh, 2);\n\
    AssertEq(head.Len(), 2);\n\
    AssertEq(Crypto.HexEncode(head), \"00ff\");\n\
    const tail = Io.ReadBytes(rh, 16);\n\
    AssertEq(tail.Len(), 2);\n\
    AssertEq(Crypto.HexEncode(tail), \"4142\");\n\
    const eof = Io.ReadBytes(rh, 16);\n\
    AssertEq(eof.Len(), 0);\n\
    Assert(Json.AsBool(Json.Get(Sys.FsClose(rh.handle), \"ok\")));\n\
    Assert(Json.AsBool(Json.Get(Sys.FsRemove(path), \"ok\")));\n\
    return 13;\n\
}}\n\
pub fn io_bytes_case() -> int {{\n\
    const written = io_write_case(\"{path}\");\n\
    AssertEq(written, 4);\n\
    const score = io_read_case(\"{path}\");\n\
    AssertEq(read_line_branch(false), \"skipped\");\n\
    Assert(Json.AsBool(Json.Get(Sys.FsRevoke(\"all\"), \"ok\")));\n\
    return score;\n\
}}\n\
\nfn main() {{}}\n"
        );
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in [
            "m0::io_bytes_case",
            "m0::io_write_case",
            "m0::io_read_case",
            "m0::read_line_branch",
        ] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".io_bytes_case"))
            .unwrap();
        let result = registry.call_export(&name, &[]).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(result, Value::I64(13));
    }

    #[test]
    fn lowers_sys_os_queries_through_host_free_bridge() {
        let source = "pub fn sys_os_case() -> int {\n\
    const now = Json.AsI64(Json.Get(Sys.OsNowMs(), \"value\"));\n\
    Assert(now > 0);\n\
    const mono = Json.AsI64(Json.Get(Sys.OsMonotonicMs(), \"value\"));\n\
    Assert(mono >= 0);\n\
    Assert(Json.AsString(Json.Get(Sys.OsPlatform(), \"value\")) != \"\");\n\
    Assert(Json.AsString(Json.Get(Sys.OsCwd(), \"value\")).Len() > 0);\n\
    AssertEq(Json.Type(Json.Get(Sys.OsArgs(), \"value\")), \"array\");\n\
    AssertEq(Json.Type(Json.Get(Sys.OsEnvAll(), \"value\")), \"array\");\n\
    AssertEq(Json.AsString(Json.Get(Sys.OsEnv(\"WANG_WBC_MISSING_ENV\"), \"value\")), \"\");\n\
    Assert(Json.AsString(Json.Get(Sys.OsLocale(), \"value\")) != \"\");\n\
    return 29;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::sys_os_case".to_string()),
            "missing sys_os_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".sys_os_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(29));
    }

    #[test]
    fn lowers_sys_sync_atomics_and_waitgroup() {
        let source = "fn number(reply: json) -> int64 {\n\
    Assert(Json.AsBool(Json.Get(reply, \"ok\")));\n\
    return Json.AsI64(Json.Get(reply, \"value\"));\n\
}\n\
fn flag(reply: json) -> bool {\n\
    Assert(Json.AsBool(Json.Get(reply, \"ok\")));\n\
    return Json.AsBool(Json.Get(reply, \"value\"));\n\
}\n\
fn atom_case() -> int {\n\
    const atom = number(Sys.SyncAtomI64New(10));\n\
    AssertEq(number(Sys.SyncAtomI64Load(atom)), 10);\n\
    AssertEq(number(Sys.SyncAtomI64Add(atom, 5)), 10);\n\
    AssertEq(number(Sys.SyncAtomI64Load(atom)), 15);\n\
    Assert(flag(Sys.SyncAtomI64Cas(atom, 15, 20)));\n\
    AssertEq(number(Sys.SyncAtomI64Load(atom, \"acquire\")), 20);\n\
    AssertEq(number(Sys.SyncAtomI64Sub(atom, 5)), 20);\n\
    Assert(Json.AsBool(Json.Get(Sys.SyncAtomI64Store(atom, 30, \"release\"), \"ok\")));\n\
    AssertEq(number(Sys.SyncAtomI64Load(atom, \"relaxed\")), 30);\n\
    const bits = number(Sys.SyncAtomBoolNew(false));\n\
    Assert(!flag(Sys.SyncAtomBoolLoad(bits)));\n\
    Assert(Json.AsBool(Json.Get(Sys.SyncAtomBoolStore(bits, true), \"ok\")));\n\
    Assert(flag(Sys.SyncAtomBoolLoad(bits)));\n\
    return 1;\n\
}\n\
fn wg_case() -> int {\n\
    const wg = number(Sys.SyncWgNew());\n\
    Assert(Json.AsBool(Json.Get(Sys.SyncWgAdd(wg, 1), \"ok\")));\n\
    Assert(!Json.AsBool(Json.Get(Sys.SyncWgWait(wg, 1), \"value\")));\n\
    Assert(Json.AsBool(Json.Get(Sys.SyncWgDone(wg), \"ok\")));\n\
    Assert(Json.AsBool(Json.Get(Sys.SyncWgWait(wg, 0), \"value\")));\n\
    return 2;\n\
}\n\
pub fn sys_sync_case() -> int {\n\
    const a = atom_case();\n\
    const b = wg_case();\n\
    return a + b + 20;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::sys_sync_case".to_string()),
            "missing sys_sync_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".sys_sync_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(23));
    }

    #[test]
    fn lowers_log_namespace_to_host_logging() {
        let log_path = std::env::temp_dir().join(format!(
            "wang-wbc-log-{}.log",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&log_path);
        let path_text = log_path.to_string_lossy().replace('\\', "\\\\");
        let source = format!(
            "pub fn log_case() -> int {{\n\
    Log.Configure(\"{path_text}\", \"info\", 1048576, 2);\n\
    Log.SetLogger(\"game\");\n\
    Log.SetClock(0);\n\
    Log.SetMaxLines(0);\n\
    Log.SetAppender(\"file\");\n\
    Log.SetFormat(\"json\");\n\
    Log.SetLevel(\"debug\");\n\
    AssertEq(Log.Level(), \"DEBUG\");\n\
    Log.Debug(\"hello \\{{}}\", 7);\n\
    Log.InfoFields(\"joined\", Json.Parse(r#\"{{}}\"#));\n\
    Log.Event(\"warning\", \"warned\", Json.Parse(r#\"{{}}\"#));\n\
    Log.Error(\"done\");\n\
    Log.Flush();\n\
    const text = Fs.ReadToString(\"{path_text}\");\n\
    Assert(text.Contains(\"\\\"message\\\":\\\"hello 7\\\"\"));\n\
    Assert(text.Contains(\"\\\"message\\\":\\\"joined\\\"\"));\n\
    Assert(text.Contains(\"\\\"level\\\":\\\"WARN\\\"\"));\n\
    Assert(text.Contains(\"\\\"message\\\":\\\"done\\\"\"));\n\
    return 21;\n\
}}\n\
\nfn main() {{}}\n"
        );
        let project = build_sources("main.wang", &[("main.wang".into(), source)]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::log_case".to_string()),
            "missing log_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".log_case"))
            .unwrap();
        let result = registry.call_export(&name, &[]);
        let _ = std::fs::remove_file(&log_path);
        assert_eq!(result.unwrap(), Value::I64(21));
    }

    #[test]
    fn lowers_and_blocks_channel_select_pair() {
        let source = "fn delayed_send(ch: Channel<int>) {\n\
    Time.SleepMs(20);\n\
    ch.Send(5);\n\
}\n\
fn select_block(armed: Channel<int>, left: Channel<int>, right: Channel<int>) {\n\
    armed.Send(1);\n\
    const _ = Channel.Select([left, right]);\n\
}\n\
fn select_unproven(left: Channel<int>, right: Channel<int>, result: Channel<int>) {\n\
    result.Send(Channel.Select([left, right]));\n\
}\n\
pub fn channel_select_case() -> int {\n\
    const a: Channel<int> = Channel.Create(1);\n\
    const b: Channel<int> = Channel.Create(1);\n\
    b.Send(9);\n\
    AssertEq(Channel.Select([a, b]), 1);\n\
    AssertEq(b.Receive(), 9);\n\
    a.Send(3);\n\
    b.Send(7);\n\
    AssertEq(Channel.Select([a, b]), 0);\n\
    AssertEq(Channel.Select([b, a]), 0);\n\
    AssertEq(Channel.Select([a, a]), 0);\n\
    AssertEq(a.Receive(), 3);\n\
    AssertEq(Channel.Select([a, b]), 1);\n\
    a.Close();\n\
    AssertEq(Channel.Select([a, b]), 0);\n\
    AssertEq(b.Receive(), 7);\n\
    const pending: Channel<int> = Channel.Create(1);\n\
    const closed: Channel<int> = Channel.Create(1);\n\
    const armed: Channel<int> = Channel.Create(1);\n\
    const result: Channel<int> = Channel.Create(1);\n\
    const unproven = Task.LaunchScoped(select_unproven, pending, closed, result);\n\
    Assert(unproven.Join());\n\
    AssertEq(result.Receive(), -1);\n\
    const first = Task.LaunchFallible(select_block, armed, pending, closed);\n\
    armed.Receive();\n\
    Assert(first.Cancel());\n\
    Assert(!first.Join());\n\
    Assert(first.IsCancelled());\n\
    const second: Channel<int> = Channel.Create(1);\n\
    const third: Channel<int> = Channel.Create(1);\n\
    const waiter = Task.Launch(delayed_send, third);\n\
    AssertEq(Channel.Select([second, third]), 1);\n\
    AssertEq(third.Receive(), 5);\n\
    Assert(waiter.Join());\n\
    return 15;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::channel_select_case".to_string()),
            "missing channel_select_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".channel_select_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(15));
    }

    #[test]
    fn runs_wbc_tasks_on_worker_threads_with_blocking_channels() {
        let source = "fn wait_for_release(ch: Channel<int>) {\n\
    const result = ch.Receive();\n\
    AssertEq(result, 1);\n\
}\n\
fn consume(ch: Channel<int>, out: Channel<int>) {\n\
    const value = ch.Receive();\n\
    out.Send(value + 1);\n\
}\n\
fn blocking(ch: Channel<int>) {\n\
    const _ = ch.Receive();\n\
}\n\
pub fn task_blocking() -> int {\n\
    const ch: Channel<int> = Channel.Create(1);\n\
    const t = Task.Launch(wait_for_release, ch);\n\
    ch.Send(1);\n\
    Assert(t.Join());\n\
    Assert(t.IsDone());\n\
    Assert(t.IsCompleted());\n\
    Assert(!t.IsCancelled());\n\
    const input: Channel<int> = Channel.Create(1);\n\
    const output: Channel<int> = Channel.Create(1);\n\
    const consumer = Task.Launch(consume, input, output);\n\
    input.Send(41);\n\
    AssertEq(output.Receive(), 42);\n\
    Assert(consumer.Join());\n\
    const empty: Channel<int> = Channel.Create(1);\n\
    const cancelled = Task.Launch(blocking, empty);\n\
    Assert(cancelled.Cancel());\n\
    Assert(!cancelled.Join());\n\
    Assert(cancelled.IsCancelled());\n\
    Assert(!cancelled.IsFailed());\n\
    const token = Cancel.Token();\n\
    const token_cancelled = Task.LaunchWith(token, blocking, empty);\n\
    token.Cancel();\n\
    Assert(!token_cancelled.Join());\n\
    Assert(token_cancelled.IsCancelled());\n\
    return 13;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::task_blocking".to_string()),
            "missing task_blocking; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".task_blocking"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(13));
    }

    #[test]
    fn lowers_task_after_ms_deadline_codes_and_cancellation() {
        let source = "fn computed(ms: int32) -> int32 { return ms; }\n\
pub fn deadline_more() -> int {\n\
    const zero = Task.AfterMs(0);\n\
    Assert(zero.Join());\n\
    Assert(Task.DeadlineFailureCode(zero) == 0);\n\
    const negative = Task.AfterMs(computed(-1));\n\
    Assert(negative.IsDone());\n\
    Assert(negative.IsFailed());\n\
    Assert(!negative.Cancel());\n\
    Assert(!negative.Join());\n\
    Assert(Task.DeadlineFailureCode(negative) == 1);\n\
    const pending = Task.AfterMs(computed(30));\n\
    Assert(!pending.IsDone());\n\
    Assert(Task.DeadlineFailureCode(pending) == 0);\n\
    Assert(pending.Join());\n\
    Assert(pending.IsCompleted());\n\
    Assert(Task.DeadlineFailureCode(pending) == 0);\n\
    const cancelled = Task.AfterMs(60000);\n\
    Assert(cancelled.Cancel());\n\
    Assert(!cancelled.Join());\n\
    Assert(cancelled.IsCancelled());\n\
    Assert(Task.DeadlineFailureCode(cancelled) == 0);\n\
    return 11;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::deadline_more".to_string()),
            "missing deadline_more; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".deadline_more"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(11));
    }

    #[test]
    fn lowers_runtime_info_and_hex_crypto_aliases() {
        let source = "pub fn runtime_more() -> int {\n\
    const platform = Runtime.Platform();\n\
    Assert(Json.AsString(Json.Get(platform, \"os\")) != \"\");\n\
    Assert(Json.AsI64(Json.Get(platform, \"pointer_bits\")) == 64);\n\
    const cpu = Runtime.Cpu();\n\
    Assert(Json.AsI64(Json.Get(cpu, \"logical_cores\")) >= 1);\n\
    const memory = Runtime.Memory();\n\
    Assert(Json.AsI64(Json.Get(memory, \"total_bytes\")) > 0);\n\
    AssertEq(Json.Type(Runtime.Gpus()), \"array\");\n\
    AssertEq(Json.Type(Runtime.Disks()), \"array\");\n\
    const info = Runtime.Info();\n\
    AssertEq(Json.AsString(Json.Get(info, \"language\")), \"wang/__VERSION__\");\n\
    AssertEq(Crypto.HmacSha256Hex(\"6b6579\", \"6d7367\"), Crypto.HmacSha256(\"key\", \"msg\"));\n\
    AssertEq(Crypto.Pbkdf2Sha256Hex(\"7077\", \"73616c74\", 2), Crypto.Pbkdf2Sha256(\"pw\", \"salt\", 2));\n\
    return 3;\n\
}\n\
\nfn main() {}\n";
        let source = source.replace("__VERSION__", env!("CARGO_PKG_VERSION"));
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::runtime_more".to_string()),
            "missing runtime_more; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".runtime_more"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(3));
    }

    #[test]
    fn lowers_channel_receive_or_and_try_receive_option() {
        let source = "pub fn channel_option() -> int {\n\
    const ch: Channel<int> = Channel.Create(1);\n\
    AssertEq(ch.ReceiveOr(-1), -1);\n\
    ch.Send(7);\n\
    AssertEq(ch.ReceiveOr(-1), 7);\n\
    AssertEq(ch.ReceiveOr(-1), -1);\n\
    const words: Channel<int64> = Channel.Create(2);\n\
    const empty = words.TryReceiveOption();\n\
    const empty_present = match (empty) {\n\
        Option.Some(_) => true,\n\
        Option.None() => false,\n\
    };\n\
    Assert(!empty_present);\n\
    words.Send(42);\n\
    const item = words.TryReceiveOption();\n\
    const present = match (item) {\n\
        Option.Some(_) => true,\n\
        Option.None() => false,\n\
    };\n\
    Assert(present);\n\
    const value = match (item) {\n\
        Option.Some(v) => v,\n\
        Option.None() => 0,\n\
    };\n\
    AssertEq(value, 42);\n\
    const flags: Channel<bool> = Channel.Create(1);\n\
    Assert(flags.ReceiveOr(true));\n\
    flags.Send(false);\n\
    Assert(!flags.ReceiveOr(true));\n\
    return 9;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::channel_option".to_string()),
            "missing channel_option; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".channel_option"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(9));
    }

    #[test]
    fn lowers_buffered_channel_send_receive_try_and_close() {
        let source = "pub fn channel_basic() -> int {\n\
    const ch: Channel<int> = Channel.Create(1);\n\
    Assert(ch.TrySend(41));\n\
    Assert(!ch.TrySend(42));\n\
    AssertEq(ch.Len(), 1);\n\
    AssertEq(ch.Receive(), 41);\n\
    Assert(ch.TrySend(43));\n\
    ch.Close();\n\
    Assert(ch.IsClosed());\n\
    Assert(!ch.TrySend(44));\n\
    AssertEq(ch.Receive(), 43);\n\
    Assert(!ch.TrySend(45));\n\
    AssertEq(ch.Len(), 0);\n\
    const flags: Channel<bool> = Channel.Create(1);\n\
    flags.Send(false);\n\
    Assert(!flags.Receive());\n\
    return 7;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::channel_basic".to_string()),
            "missing channel_basic; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".channel_basic"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(7));
    }

    #[test]
    fn lowers_crypto_compress_random_uuid_os_and_fs_namespaces() {
        let source = "pub fn stdlib_more() -> int {\n\
    AssertEq(Crypto.Sha256(\"abc\"), \"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\");\n\
    AssertEq(Crypto.Sha256Hex(\"616263\"), \"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\");\n\
    AssertEq(Crypto.Sha1(\"abc\"), \"a9993e364706816aba3e25717850c26c9cd0d89d\");\n\
    AssertEq(Crypto.Base64Decode(Crypto.Base64Encode(\"hello\")), \"hello\");\n\
    AssertEq(Crypto.HexDecode(Crypto.HexEncode(\"Hi\")), \"Hi\");\n\
    AssertEq(Compress.GunzipBase64(Compress.GzipBase64(\"compress me\")), \"compress me\");\n\
    AssertEq(Compress.UnzlibBase64(Compress.ZlibBase64(\"zlib me\")), \"zlib me\");\n\
    Assert(Crypto.HmacSha256(\"key\", \"msg\").Len() == 64);\n\
    Assert(Crypto.Pbkdf2Sha256(\"pw\", \"salt\", 2).Len() == 64);\n\
    const r = Random.Int(1, 10);\n\
    Assert(r >= 1 && r <= 10);\n\
    const f = Random.Float();\n\
    Assert(f >= 0.0 && f < 1.0);\n\
    Assert(Uuid.New().Len() == 36);\n\
    Assert(Uuid.V7().Len() == 36);\n\
    Assert(Os.Platform() != \"\");\n\
    Assert(Fs.Exists(\".\"));\n\
    Assert(Fs.Cwd().Len() > 0);\n\
    Assert(Fs.ListDir(\".\").Len() > 0);\n\
    Assert(Runtime.Version().Len() > 0);\n\
    return 5;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::stdlib_more".to_string()),
            "missing stdlib_more; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".stdlib_more"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(5));
    }

    #[test]
    fn lowers_dynamic_reflect_field_get_with_numeric_normalization() {
        let source = "class Summary {\n    @Column(\"code\", \"units\")\n    count: int32;\n}\n\
fn mark(text: string) -> string { return text; }\n\
pub fn reflect_field_get_case() -> int {\n\
    const target = mark(\"type:Summary\");\n\
    const column = Reflect.FieldGet(mark(target), mark(\"count\"), mark(\"Column\"), mark(\"+001\"));\n\
    AssertEq(column, \"units\");\n\
    AssertEq(Reflect.FieldGet(\"Summary\", \"count\", \"Column\", \"+001\"), \"units\");\n\
    AssertEq(Reflect.FieldGet(mark(\"Unknown\"), mark(\"absent\"), mark(\"Column\"), mark(\"0\")), \"\");\n\
    return 41;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::reflect_field_get_case".to_string()),
            "missing reflect_field_get_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect_field_get_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(41));
    }

    #[test]
    fn lowers_string_concatenation_through_string_concat_builtin() {
        let source = "pub fn concat_case() -> int {\n\
    const a = \"ab\" + \"cd\";\n\
    const b = \"x\" + ToString(5);\n\
    AssertEq(a, \"abcd\");\n\
    AssertEq(b, \"x5\");\n\
    AssertEq(a.Len(), 4);\n\
    return 3;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::concat_case".to_string()),
            "missing concat_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".concat_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(3));
    }

    #[test]
    fn lowers_json_order_ordered_object_namespace() {
        let source = r##"pub fn json_order_case() -> int {
    const doc = Json.Order.New();
    Json.Order.Set(doc, "b", 1);
    Json.Order.Set(doc, "a", true);
    Json.Order.Set(doc, "b", 31);
    Assert(Json.Order.Has(doc, "b"));
    Assert(!Json.Order.Has(doc, "missing"));
    const value = Json.Order.Get(doc, "b");
    AssertEq(Json.Order.AsI64(value), 31);
    Assert(Json.Order.AsBool(Json.Order.Get(doc, "a")));
    AssertEq(Json.Order.AsString(Json.Order.Get(doc, "missing")), "");
    Json.Order.Remove(doc, "a");
    const keys = Json.Order.Keys(doc);
    AssertEq(keys.Len(), 1);
    AssertEq(keys[0], "b");
    const parsed = Json.Order.Parse(r#"{"x":2,"y":[1,true],"x":3}"#);
    AssertEq(Json.Order.AsI64(Json.Order.Get(parsed, "x")), 3);
    AssertEq(Json.Order.Stringify(parsed), r#"{"x":3,"y":[1,true]}"#);
    const parsed_float = Json.Order.Parse(r#"{"f":1.5}"#);
    const f = Json.Order.AsF64(Json.Order.Get(parsed_float, "f"));
    AssertEq(f, 1.5);
    return 37;
}

fn main() {}
"##;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::json_order_case".to_string()),
            "missing json_order_case; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".json_order_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(37));
    }

    #[test]
    fn lowers_dynamic_reflect_new_with_container_defaults() {
        let source = "class Defaults {\n\
    id: int32;\n\
    title: string;\n\
    active: bool;\n\
    data: json;\n\
    history: List<int>;\n\
    weights: ReadOnlyMap<string, float32>;\n\
    tags: ReadOnlySet<string>;\n\
    samples: [int32];\n\
    pending: Queue<int>;\n\
}\n\
class Parent {\n\
    item: Defaults;\n\
}\n\
fn pick_defaults() -> string { return \"Defaults\"; }\n\
pub fn reflect_defaults() -> int {\n\
    const first = Reflect.New(pick_defaults()) as Defaults;\n\
    const second = Reflect.New(pick_defaults()) as Defaults;\n\
    AssertEq(first.id, 0);\n\
    AssertEq(first.title, \"\");\n\
    Assert(!first.active);\n\
    AssertEq(Json.Type(first.data), \"null\");\n\
    AssertEq(first.history.Len(), 0);\n\
    AssertEq(first.weights.Len(), 0);\n\
    AssertEq(first.tags.Len(), 0);\n\
    AssertEq(first.samples.Len(), 0);\n\
    AssertEq(first.pending.Len(), 0);\n\
    first.history.Push(5);\n\
    AssertEq(first.history[0], 5);\n\
    AssertEq(second.history.Len(), 0);\n\
    Assert(Reflect.FieldSet(first, \"title\", \"ready\"));\n\
    AssertEq(second.title, \"\");\n\
    AssertEq(Reflect.TypeOf(first), \"Defaults\");\n\
    return 7;\n\
}\n\
fn pick_parent() -> string { return \"Parent\"; }\n\
pub fn reflect_reject_required() -> int {\n\
    const value = Reflect.New(pick_parent());\n\
    return 1;\n\
}\n\
\nfn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::reflect_defaults".to_string()),
            "missing reflect_defaults; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect_defaults"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(7));
        let reject = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect_reject_required"))
            .unwrap();
        let err = registry.call_export(&reject, &[]).unwrap_err();
        let text = format!("{err:?}");
        assert!(text.contains("Parent.item") && text.contains("explicit fields"), "{text}");
    }

    #[test]
    fn lowers_dynamic_reflect_new_and_field_set() {
        let source = "class Probe {\n    hp: int;\n    label: string;\n}\n\
fn pick_type() -> string { return \"Probe\"; }\n\
fn pick_field() -> string { return \"hp\"; }\n\
pub fn reflect_dyn_new() -> int {\n\
    const q = Reflect.New(pick_type());\n\
    Assert(Reflect.IsType(q, \"Probe\"));\n\
    AssertEq(Reflect.TypeOf(q), \"Probe\");\n\
    const p = new Probe { hp: 0, label: \"\" };\n\
    Assert(Reflect.FieldSet(p, pick_field(), 9));\n\
    Assert(Reflect.FieldSet(p, \"label\", \"ok\"));\n\
    var total: int = p.hp;\n\
    if (p.label == \"ok\") { total += 33; }\n\
    return total;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::reflect_dyn_new".to_string()),
            "missing reflect_dyn_new; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect_dyn_new"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(42));
    }

    #[test]
    fn lowers_literal_reflection_queries_to_constants() {
        let source = "@Entity(\"total\", \"units\")\n@Entity(\"ignored\")\nclass Report {\n    @Column(\"code\")\n    count: int32;\n}\n\
@Route(\"cells\")\nfn Cell() {}\n\
pub fn reflect() -> int {\n\
    var score: int = 0;\n\
    if (Reflect.Kind(\"type:Report\") == \"type\") { score += 1; }\n\
    const tags = Reflect.Annotations(\"type:Report\");\n\
    if (tags[0] == \"Entity\" && tags[1] == \"Entity\") { score += 2; }\n\
    if (Reflect.Has(\"Report\", \"Entity\")) { score += 4; }\n\
    if (Reflect.Get(\"type:Report\", \"Entity\", \"value\") == \"total\") { score += 8; }\n\
    if (Reflect.Get(\"fn:Cell\", \"Route\", \"value\") == \"cells\") { score += 16; }\n\
    const fields = Reflect.Fields(\"Summary\");\n\
    if (fields.Len() == 0) { score += 32; }\n\
    if (Reflect.FieldType(\"Report\", \"count\") == \"int32\") { score += 64; }\n\
    if (Reflect.FieldAnnotations(\"Report\", \"count\")[0] == \"Column\") { score += 128; }\n\
    if (Reflect.Kind(\"Missing\") == \"\") { score += 256; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::reflect".to_string()),
            "missing reflect; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".reflect"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(511));
    }

    #[test]
    fn lowers_simd_vectors_and_vector_equality() {
        let source = "pub fn simd() -> int {\n\
    const words = Simd.Int32x4(1, 2, 3, 4);\n\
    const sum = Simd.SumWideInt32(words);\n\
    const lane = Simd.Lane(Simd.Add(words, Simd.Int32x4(1, 1, 1, 1)), 2);\n\
    const f = Simd.Float32x4(1.0, 2.0, 3.0, 4.0);\n\
    const fs = Simd.SumFloat32(f);\n\
    const bits = Simd.Float32x4ToRawBits(f);\n\
    const mask = Simd.MaskBits(Simd.LessInt32(words, Simd.Int32x4(2, 2, 2, 2)));\n\
    var score: int = 0;\n\
    if (sum == 10) { score += 1; }\n\
    if (lane == 4) { score += 2; }\n\
    if (fs == 10.0) { score += 4; }\n\
    if (Simd.Lane(bits, 0) == 1065353216) { score += 8; }\n\
    if (mask == 1) { score += 16; }\n\
    if (Simd.Float32x4ToRawBits(Simd.Float32x4FromRawBits(bits)) == bits) { score += 32; }\n\
    return score;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::simd".to_string()),
            "missing simd; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".simd"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(63));
    }

    #[test]
    fn lowers_generic_class_instances_in_wbc() {
        let source = "class Box<T> {\n\
    readonly value: T;\n\
    fn get() -> T { return self.value; }\n\
}\n\
pub fn generic_class_run() -> int32 {\n\
    const number = new Box { value: 7 };\n\
    const number_copy = number;\n\
    const text = new Box { value: \"hi\" };\n\
    const flag = new Box { value: true };\n\
    AssertEq(text.get(), \"hi\");\n\
    Assert(flag.get());\n\
    return number_copy.get();\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::generic_class_run".to_string()),
            "missing generic_class_run; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".generic_class_run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I32(7));
    }

    #[test]
    fn lowers_value_struct_float32_fields_and_printing_in_wbc() {
        let source = "struct Vector3 {\n\
    x: float32;\n\
    y: float32;\n\
    z: float32;\n\
}\n\
fn translated(v: Vector3) -> Vector3 {\n\
    return new Vector3 { x: v.x + 1.0, y: v.y, z: v.z };\n\
}\n\
pub fn value_float32_run() -> int32 {\n\
    const original = new Vector3 { x: 1.0, y: 2.0, z: 3.0 };\n\
    const moved = translated(original);\n\
    Io.Println(original.x);\n\
    Io.Println(moved.x);\n\
    return 1;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::translated", "m0::value_float32_run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".value_float32_run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I32(1));
    }

    #[test]
    fn lowers_unannotated_mutable_integer_locals_and_compound_assignments() {
        let source = "pub fn mutable_local() -> int32 {\n\
    var i = 0;\n\
    i = i + 1;\n\
    var total = 0;\n\
    while (i < 5) {\n\
        total += i;\n\
        i += 1;\n\
    }\n\
    return total;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::mutable_local".to_string()),
            "missing mutable_local; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".mutable_local"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I32(10));
    }

    #[test]
    fn lowers_assertions_host_stdlib_and_void_functions() {
        let source = "fn stop(n: int32) { if (n > 0) { return; } }\n\
pub fn stdlib() -> int {\n\
    stop(1);\n\
    const b = Bytes.New(2);\n\
    const grew = Bytes.TryGrow(b, 4);\n\
    Assert(grew);\n\
    b[0] = 65;\n\
    b[1] = 66;\n\
    AssertEq(b.Len(), 4);\n\
    Assert(Bytes.IsValidUtf8(b));\n\
    AssertEq(Crypto.HexEncode(b\"Hi\"), \"4869\");\n\
    AssertEq(Crypto.HexDecodeBytes(\"4869\").Len(), 2);\n\
    AssertEq(Bytes.SnapshotUtf8Window(b\"hello\", 1, 4), \"ell\");\n\
    AssertEq(ParseI32(\" -42 \"), -42);\n\
    AssertEq(ParseI64(\"9000000000\"), 9000000000);\n\
    Assert(Time.NowMs() > 0);\n\
    Assert(Thread.Id() > 0);\n\
    const r = Math.Random();\n\
    Assert(r >= 0.0 && r < 1.0);\n\
    Assert(Reflect.IsType(b\"x\", \"byte[]\"));\n\
    Io.Println(\"stdlib ok\");\n\
    return 7;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::stop", "m0::stdlib"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".stdlib"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(7));
    }

    #[test]
    fn lowers_task_launch_await_cancel_and_async_helpers() {
        let source = "fn worker(n: int32) -> int32 { Time.SleepMs(20); return n + 1; }\n\
async fn async_add(n: int32) -> int32 { return n + 2; }\n\
pub async fn task_run() -> int {\n\
    const t = Task.Launch(worker, 41);\n\
    Assert(t.Join());\n\
    Assert(t.IsDone());\n\
    Assert(!t.IsCancelled());\n\
    const u = Task.Launch(worker, 5);\n\
    Assert(Task.Cancel(u));\n\
    Assert(Task.IsCancelled(u));\n\
    Assert(!Task.Join(u));\n\
    const added = async_add(3);\n\
    const outcome = await added;\n\
    AssertEq(match (outcome) {\n\
        TaskOutcome.Ready(v) => v,\n\
        TaskOutcome.Cancelled() => -1,\n\
        TaskOutcome.Failed() => -2,\n\
    }, 5);\n\
    const token = Cancel.Token();\n\
    Assert(!token.IsCancelled());\n\
    token.Cancel();\n\
    Assert(token.IsCancelled());\n\
    return 99;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::worker", "m0::async_add", "m0::task_run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".task_run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(99));
    }

    #[test]
    fn runs_deadline_token_ordinary_waits_in_wbc() {
        let source = include_str!("../../../../tests/TaskDeadlineToken.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "deadline_token").unwrap();
        let key = "m0::RunDeadlineTokenFixtures";
        assert!(report.lowered.contains(&key.to_string()), "missing {key}: {:?}", report.aot_only);
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry.export_names().into_iter()
            .find(|n| n.ends_with(".RunDeadlineTokenFixtures")).unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(1));
    }

    #[test]
    fn runs_scoped_token_tasks_with_linked_wbc_cancellation() {
        let source = include_str!("../../../../tests/TaskScopedWithToken.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "scoped_token").unwrap();
        let key = "m0::RunScopedWithTokenFixtures";
        assert!(report.lowered.contains(&key.to_string()), "missing {key}: {:?}", report.aot_only);
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry.export_names().into_iter()
            .find(|n| n.ends_with(".RunScopedWithTokenFixtures")).unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(1));
    }

    #[test]
    fn lowers_task_launch_with_cancellation() {
        // A delayed runner may finish a sleeping worker before the caller
        // cancels it. Make pending work explicit rather than assuming timing.
        let source = r#"
fn worker(n: int32, ready: Channel<int>, release: Channel<int>, output: Channel<int>) -> int32 {
    ready.Send(1);
    release.Receive();
    output.Send(n + 1);
    return n + 1;
}
pub fn task_more() -> int {
    const ready: Channel<int> = Channel.Create(1);
    const release: Channel<int> = Channel.Create(1);
    const output: Channel<int> = Channel.Create(1);
    const token = Cancel.Token();
    const t = Task.LaunchWith(token, worker, 5, ready, release, output);
    AssertEq(ready.Receive(), 1);
    Assert(!Task.IsDone(t));
    token.Cancel();
    Assert(!Task.Join(t));
    Assert(Task.IsCancelled(t));
    Assert(!t.IsFailed());
    AssertEq(output.Len(), 0);

    const token2 = Cancel.Token();
    const t2 = Task.LaunchWith(token2, worker, 7, ready, release, output);
    AssertEq(ready.Receive(), 1);
    Assert(!Task.IsDone(t2));
    Assert(Task.Cancel(t2));
    Assert(!Task.Cancel(t2));
    Assert(!Task.Join(t2));
    Assert(Task.IsCancelled(t2));
    Assert(!t2.IsFailed());
    Assert(!token2.IsCancelled());
    AssertEq(output.Len(), 0);

    const pre_cancelled = Cancel.Token();
    pre_cancelled.Cancel();
    const t0 = Task.LaunchWith(pre_cancelled, worker, 9, ready, release, output);
    Assert(!Task.Join(t0));
    Assert(Task.IsCancelled(t0));
    Assert(!t0.IsFailed());
    AssertEq(ready.Len(), 0);
    AssertEq(output.Len(), 0);

    const t3 = Task.Launch(worker, 41, ready, release, output);
    AssertEq(ready.Receive(), 1);
    Assert(!Task.IsDone(t3));
    release.Send(1);
    AssertEq(output.Receive(), 42);
    Assert(Task.Join(t3));
    Assert(t3.IsCompleted());
    Assert(!Task.IsCancelled(t3));
    Assert(!Task.Cancel(t3));
    return 42;
}
fn main() {}
"#;
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::worker", "m0::task_more"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".task_more"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(42));
    }

    #[test]
    fn lowers_memview_methods_indexes_and_byte_windows() {
        let source = "fn head(window: memview) -> int32 { return window.Get(0); }\n\
fn patch(var window: memview) -> int32 {\n\
    window[0] = window[0] + 1;\n\
    return window[0];\n\
}\n\
pub fn run() -> int {\n\
    const owner = b\"ABCD\";\n\
    const a = Bytes.WithReadWindow(owner, 0, 4, head);\n\
    const b = Bytes.WithReadWindow(owner, 1, 2, head);\n\
    const c = Bytes.WithWriteWindow(owner, 1, 2, patch);\n\
    const d = owner[1];\n\
    return a * 1000000 + b * 10000 + c * 100 + d;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::head", "m0::patch", "m0::run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(65_666_767));
    }

    #[test]
    fn lowers_named_payload_enums_constructors_matches_and_source_only_boundary() {
        let source = "pub enum Motion { Idle(), Moving(int32), Disabled() }\n\
fn seed(initial: int32) -> Motion { return Motion.Moving(initial); }\n\
pub fn step(current: Motion, delta: int32) -> Motion {\n\
    return match (current) {\n\
        Motion.Idle() => Motion.Moving(delta),\n\
        Motion.Moving(speed) => Motion.Moving(speed + delta),\n\
        Motion.Disabled() => Motion.Disabled(),\n\
    };\n\
}\n\
fn score(current: Motion) -> int32 {\n\
    return match (current) {\n\
        Motion.Idle() => -1,\n\
        Motion.Moving(speed) => speed,\n\
        Motion.Disabled() => -2,\n\
    };\n\
}\n\
pub fn run() -> int {\n\
    const a = step(seed(7), 5);\n\
    const b = score(a);\n\
    const c = step(Motion.Disabled(), 1);\n\
    return b * 10 + score(c);\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::seed", "m0::step", "m0::score", "m0::run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let step = lib.image.methods.iter().find(|m| m.name == "step").unwrap();
        let step_handle = step.handle;
        assert!(step.flags.contains(MethodFlags::SOURCE_ONLY));
        assert!(!lib.image.exports.iter().any(|e| e.name.ends_with(".step")));
        assert!(lib.image.exports.iter().any(|e| e.name.ends_with(".run")));

        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let run = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        assert_eq!(registry.call_export(&run, &[]).unwrap(), Value::I64(118));

        let loaded = crate::hybrid::vm::LoadedLib::from_image(lib).unwrap();
        let mut host = NoHost;
        let err = loaded
            .call_method(step_handle, &[Value::I64(0), Value::I32(1)], &mut host)
            .unwrap_err();
        assert!(
            matches!(err, crate::hybrid::vm::VmModuleError::SourceOnlyMethod(h) if h == step_handle),
            "{err:?}"
        );
    }

    #[test]
    fn lowers_typed_payload_lanes_with_guards_and_lazy_order() {
        let source = "pub enum Contact { Pending(), OnGround(bool), Correction(int32), LayerMask(uint32) }\n\
fn ground(c: Contact) -> int32 {\n\
    return match (c) {\n\
        Contact.Pending() => -1,\n\
        Contact.OnGround(flag) if (flag) => 1,\n\
        Contact.OnGround(_) => 0,\n\
        _ => -2,\n\
    };\n\
}\n\
fn correction(c: Contact) -> int32 {\n\
    return match (c) {\n\
        Contact.Correction(steps) => steps,\n\
        _ => 0,\n\
    };\n\
}\n\
fn mask_is_high(c: Contact) -> bool {\n\
    return match (c) {\n\
        Contact.LayerMask(mask) => mask == 4294967295,\n\
        _ => false,\n\
    };\n\
}\n\
pub fn run() -> int {\n\
    const off = Contact.OnGround(false);\n\
    const on = Contact.OnGround(true);\n\
    const high = Contact.LayerMask(4294967295);\n\
    const zero = Contact.LayerMask(0);\n\
    const delta = Contact.Correction(-2147483648);\n\
    const a = ground(off) * 100 + ground(on) * 10 + ground(delta);\n\
    const b = correction(delta) + 1;\n\
    var c: int = 0;\n\
    if (mask_is_high(high)) { c = 1; }\n\
    var d: int = 0;\n\
    if (mask_is_high(zero)) { d = 1; }\n\
    return a + b + c + d;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::ground", "m0::correction", "m0::mask_is_high", "m0::run"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let run = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run"))
            .unwrap();
        // ground(off)=0, ground(on)=1, ground(delta)=-2 => 10 - 2 = 8
        // correction(delta)+1 = -2147483647; c=1, d=0
        assert_eq!(registry.call_export(&run, &[]).unwrap(), Value::I64(-2147483638));
    }

    #[test]
    fn lowers_cross_module_source_payload_calls_without_host_exports() {
        let main = include_str!("../../../../tests/b05-source-payload-call.test.wang");
        let motion = include_str!("../../../../tests/fixtures/b05-source-payload-call/motion.wang");
        let physics = include_str!("../../../../tests/fixtures/b05-source-payload-call/physics.wang");
        let project = build_sources(
            "main.wang",
            &[
                ("main.wang".into(), main.into()),
                ("fixtures/b05-source-payload-call/motion.wang".into(), motion.into()),
                ("fixtures/b05-source-payload-call/physics.wang".into(), physics.into()),
            ],
        )
        .unwrap();
        let (lib, _bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m2::step", "m2::Seed", "m2::Score", "m2::Trace"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        for name in ["step", "Seed", "Score"] {
            let method = lib.image.methods.iter().find(|m| m.name == name).unwrap();
            assert!(method.flags.contains(MethodFlags::SOURCE_ONLY), "{name}");
            assert!(
                !lib.image.exports.iter().any(|e| e.name.ends_with(&format!(".{name}"))),
                "{name} must not be a host export"
            );
        }
    }

    #[test]
    fn global_storage_rejects_type_mismatches_and_out_of_range_slots() {
        let (lib, _bytes, _report) = {
            let source = "var value: int = 1;\nfn main() {}\n";
            let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
            build_lib2_project(project, "demo").unwrap()
        };
        let program = lib.program.as_ref().unwrap();
        let mut storage = crate::hybrid::vm::GlobalStorage::from_entries(&program.globals);
        assert!(storage.get(1, crate::hybrid::bytecode::RegType::I64).is_err());
        assert!(storage.get(0, crate::hybrid::bytecode::RegType::F64).is_err());
        assert!(storage.set(0, Value::F64(1.0)).is_err());
        assert!(storage.set(0, Value::I64(7)).is_ok());
        assert_eq!(storage.get(0, crate::hybrid::bytecode::RegType::I64).unwrap(), Value::I64(7));
    }

    #[test]
    fn task_worker_reads_and_mutates_module_globals_shared_with_main_thread() {
        // The shared-write gate scans launched workers directly; the write goes
        // through an ordinary function call so the WBC worker remains lowerable.
        let source = "var shared: int64 = 0;\n\
fn write_shared(value: int64) {\n\
    shared = value;\n\
}\n\
fn worker_bump() {\n\
    const current = shared;\n\
    write_shared(current * 10 + 3);\n\
}\n\
pub fn task_global() -> int64 {\n\
    shared = 7;\n\
    const t = Task.Launch(worker_bump);\n\
    Assert(t.Join());\n\
    return shared;\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::worker_bump", "m0::task_global"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".task_global"))
            .unwrap();
        // Main sets shared=7; worker reads 7 and writes 7*10+3=73; Join makes it visible.
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(73));
    }

    #[test]
    fn lowers_stdlib_fs_virtual_path_and_index_helpers() {
        let source = "import FileSystem;\n\
pub fn probe() -> int {\n\
    const ok = FileSystem.virtual_path(\"a/./b/../c\");\n\
    Assert(ok.ok);\n\
    AssertEq(ok.value, \"a/c\");\n\
    const bad = FileSystem.virtual_path(\"../escape\");\n\
    Assert(!bad.ok);\n\
    AssertEq(bad.code, \"parent_escape\");\n\
    const resolved = FileSystem.resolve_virtual(\"base/x\", \"z\");\n\
    Assert(resolved.ok);\n\
    AssertEq(resolved.value, \"base/x/z\");\n\
    const indexed = FileSystem.index_virtual_files(\"root\", [\"a/b\", \"c\"], 10, 100000, 100000);\n\
    Assert(indexed.ok);\n\
    AssertEq(indexed.keys.Join(\",\"), \"root/a/b,root/c\");\n\
    return indexed.keys.Len();\n\
}\n\
fn main() {}\n";
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::probe".to_string()),
            "missing probe; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".probe"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(2));
    }

    #[test]
    fn lowers_checked_channel_erasure_fixture_and_runs_main() {
        let source = include_str!("../../../../tests/CheckedChannelErasure.test.wang");
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let build = Build::from_checked(
            project,
            std::path::PathBuf::from("."),
            "demo",
            "0.0.0",
        );
        let (_lib, bytes, report) =
            build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(
            report.lowered.contains(&"m0::main".to_string()),
            "{report:?}"
        );
        assert!(
            report.lowered.contains(&"m0::opaque_intact".to_string()),
            "{report:?}"
        );
        assert!(
            report.lowered.contains(&"m0::same_type".to_string()),
            "{report:?}"
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let main = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".main"))
            .unwrap();
        assert_eq!(registry.call_export(&main, &[]).unwrap(), Value::I64(0));
    }

    #[test]
    fn lowers_cross_module_bytes_and_memview_globals_in_initializer() {
        let sources = vec![
            (
                "shared.wang".to_string(),
                "pub const backing_src = b\"wang\";\n\
pub const backing: memview = backing_src.View();\n\
pub const seed: int = 7;\n\
pub fn size() -> int32 { return backing.Len(); }\n"
                    .to_string(),
            ),
            (
                "main.wang".to_string(),
                "import \"shared.wang\" as Shared;\n\
fn main() {\n\
    AssertEq(Shared.seed, 7);\n\
    AssertEq(Shared.size(), 4);\n\
    AssertEq(Shared.backing.AsString(), \"wang\");\n\
}\n"
                    .to_string(),
            ),
        ];
        let project = build_sources("main.wang", &sources).unwrap();
        let build = Build::from_checked(
            project,
            std::path::PathBuf::from("."),
            "demo",
            "0.0.0",
        );
        let (lib, bytes, report) =
            build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        let program = lib.program.as_ref().unwrap();
        assert!(!program.globals.is_empty());
        assert_ne!(program.global_init, u32::MAX);
        assert!(
            report.lowered.contains(&"m0::main".to_string()),
            "{report:?}"
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let main = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".main"))
            .unwrap();
        assert_eq!(registry.call_export(&main, &[]).unwrap(), Value::I64(0));
    }

    #[test]
    fn lowers_json_paths_probe_with_imported_main() {
        let paths = include_str!("../../../../tests/JsonPaths.test.wang");
        let probe = r#"
import "paths.wang" as Paths;

fn main() {
    const args = Os.Args();
    const doc = Json.Null();
    if (args.Len() > 0) {
        if (args[0] == "push") {
            doc.Push(Json.Null());
        } else if (args[0] == "bool") {
            doc.AsBool();
        } else if (args[0] == "put") {
            Json.Put(doc, "key", Json.Null());
        } else {
            doc.Set(args[0], Json.FromI64(42));
        }
        return;
    }
    Paths.verify_paths();
    doc.Set("items[1].id", Json.FromString("A"));
    doc.Put("count", Json.FromI64(2));
    Io.Println(doc);
}
"#;
        let project = build_sources(
            "probe.wang",
            &[
                ("probe.wang".into(), probe.into()),
                ("paths.wang".into(), paths.into()),
            ],
        )
        .unwrap();
        let entry = project.entry;
        let build = Build::from_checked(project, std::path::PathBuf::from("."), "demo", "0.0.0");
        let (lib, bytes, report) = build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(report.lowered.contains(&format!("m{entry}::main")), "{report:?}");
        assert_eq!(
            lib.image
                .exports
                .iter()
                .filter(|e| e.name.ends_with(".main"))
                .count(),
            1,
            "{:?}",
            lib.image.exports
        );
        assert!(lib.image.exports.iter().any(|e| e.name == "probe.wang.main"));
        assert!(!lib.image.exports.iter().any(|e| e.name == "paths.wang.main"));
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.set_host_args(Vec::new());
        registry.load(&bytes).unwrap();
        let main = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".main"))
            .unwrap();
        assert_eq!(registry.call_export(&main, &[]).unwrap(), Value::I64(0));
        assert_eq!(registry.call_export(&main, &[]).unwrap(), Value::I64(0));
    }

    #[test]
    fn lowers_string_loops_field_conditions_contextual_casts_insert_and_ref_equality() {
        let source = r#"
class Counter {
    label: string;
    count: int32;
    fn repeated() -> string {
        var out = "";
        var i: int32 = 0;
        while (i < self.count) {
            out += self.label;
            i += 1;
        }
        return out;
    }
}
var trace: string = "";
fn mark(value: string) -> string { trace += value; return value; }
fn cast_width() -> int {
    const size: int64 = 3;
    const data = Bytes.New(size as int32);
    return data.Len();
}
fn insert_middle() -> int64 {
    const xs: List<int64> = List.New();
    xs.Push(1);
    xs.Push(3);
    xs.Insert(1, 2);
    return xs.Get(1) * 10 + xs.Len();
}
pub fn run_case() -> int {
    const c = new Counter { label: "ab", count: 2 };
    AssertEq(c.repeated(), "abab");
    trace = "";
    AssertEq(mark("a") + mark("b"), "ab");
    AssertEq(trace, "ab");
    AssertEq(cast_width(), 3);
    AssertEq(insert_middle(), 23);
    const a = Json.Array();
    const b = Json.Array();
    Assert(a == b);
    Assert(a != Json.Null());
    const big: uint32 = 4294967295;
    AssertEq(ToString(big), "4294967295");
    const big64: uint64 = 18446744073709551615;
    AssertEq(ToString(big64), "18446744073709551615");
    return 7;
}
fn main() {}
"#;
        let project =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in [
            "m0::run_case",
            "m0::mark",
            "m0::cast_width",
            "m0::insert_middle",
            "m0::Counter::repeated",
        ] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run_case"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(7));
    }

    #[test]
    fn lowers_annotated_reflection_methods_and_mixed_projection_side_effects() {
        let source = r#"
class Tool {
    name: string;
    @Route("GET", "/t")
    fn describe() -> string { return self.name; }
}
var trace: string = "";
fn mark(value: string) -> string { trace += value; return value; }
pub fn run_reflection() -> int {
    const key = "1";
    AssertEq(Reflect.Kind("fn:Tool.describe"), "method");
    AssertEq(Reflect.Get("fn:Tool.describe", "Route", key), "/t");
    AssertEq(Reflect.FieldGet("Missing", mark("a"), mark("b"), mark("c")), "");
    AssertEq(trace, "abc");
    return 11;
}
fn main() {}
"#;
        let project =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        for key in ["m0::run_reflection", "m0::Tool::describe"] {
            assert!(
                report.lowered.contains(&key.to_string()),
                "missing {key}; aot_only={:?}",
                report.aot_only
            );
        }
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".run_reflection"))
            .unwrap();
        assert_eq!(registry.call_export(&name, &[]).unwrap(), Value::I64(11));
    }

    #[test]
    fn lowers_ordered_enum_match_fixture_with_guards_and_string_results() {
        let source = include_str!("../../../../tests/MatchExpressions.test.wang");
        let project =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let build =
            Build::from_checked(project, std::path::PathBuf::from("."), "demo", "0.0.0");
        let (_lib, bytes, report) =
            build_wbc_executable(&build, ArchiveTarget::Server).unwrap();
        assert!(
            report.lowered.contains(&"m0::main".to_string()),
            "{report:?}"
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let main = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".main"))
            .unwrap();
        assert_eq!(registry.call_export(&main, &[]).unwrap(), Value::I64(0));
    }

    #[test]
    fn lowers_bigint_division_with_multi_limb_list_insert() {
        let source = r#"
import BigInt;
pub fn quotient() -> string {
    return BigInt.div("1000000000000000000000000000000", "1000000000000000000");
}
fn main() {}
"#;
        let project =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::quotient".to_string()),
            "missing quotient; aot_only={:?}",
            report.aot_only
        );
        let mut registry = crate::hybrid::vm::HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let name = registry
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".quotient"))
            .unwrap();
        let Value::Ref(handle) = registry.call_export(&name, &[]).unwrap() else {
            panic!("quotient must return a string handle")
        };
        assert!(
            matches!(registry.resolve_handle(handle), Some(crate::value::Value::Str(text)) if &*text == "1000000000000")
        );
    }

    #[test]
    fn generates_precise_safepoint_stackmaps_for_lowered_methods() {
        let source = r#"
pub fn join(a: string, b: string) -> string {
    return a + b;
}
fn main() {
    Io.Println(join("a", "b"));
}
"#;
        let project =
            build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_lib, bytes, report) = build_lib2_project(project, "safepoint-demo").unwrap();
        assert!(
            report.lowered.contains(&"m0::join".to_string()),
            "missing join; aot_only={:?}",
            report.aot_only
        );
        let lib = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(lib.stackmaps.len(), lib.code.methods.len());
        let join = lib
            .code
            .methods
            .iter()
            .position(|m| m.code.iter().any(|i| i.op == crate::hybrid::bytecode::Op::CallBuiltin))
            .expect("join calls the string concat builtin");
        let sp = &lib.stackmaps[join].safepoints;
        assert!(!sp.is_empty(), "safepoints must cover builtin calls");
        assert!(
            sp.iter().all(|s| s.slots.len() == lib.code.methods[join].num_regs as usize),
            "every safepoint must describe the full register frame"
        );
        assert!(
            sp.iter().any(|s| s.slots.iter().any(|k| k.is_ref())),
            "live string references must be described as Ref slots"
        );
        crate::hybrid::vm::LoadedLib::decode(&bytes).unwrap();
    }

}
