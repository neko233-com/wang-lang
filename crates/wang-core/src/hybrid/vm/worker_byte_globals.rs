//! A narrowly certified fresh worker-global snapshot. Parent-local handles
//! never cross task boundaries. Only a linear literal Bytes/View/Sub global
//! initializer can create this exact initial-value receipt.
use super::{
    BcValue, GlobalEntry, GlobalStorage, HostHandleTable, HostValue, LoadedLib, TypeHandle, VmError,
};
use crate::hybrid::bytecode::{MethodCode, Op, PoolConst, BUILTIN_BYTES_NEW, BUILTIN_BYTES_VIEW, BUILTIN_MEMVIEW_SUB};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

// Same aggregate byte budget as checked worker/channel payload copies.
const MAX_BACKING_BYTES: usize = 64 * 1024 * 1024;
#[derive(Clone, Debug)]
struct Window {
    backing: usize,
    view: Option<(usize, usize)>,
}
#[derive(Clone, Debug)]
pub(super) struct Snapshot {
    backing: Vec<Arc<[u8]>>,
    slots: Vec<Window>,
}

fn static_initializer(entries: &[GlobalEntry], code: &MethodCode) -> bool {
    if entries.is_empty()
        || entries
            .iter()
            .any(|g| g.mutable || g.hot || g.reg_type != 3)
        || !code.sig.params.is_empty()
        || !code.handlers.is_empty()
        || code.code.last().is_none_or(|ins| ins.op != Op::Ret)
    {
        return false;
    }
    let mut written = vec![false; entries.len()];
    // The checked global lowerer first constructs each default Bytes with
    // literal zero capacity, then stores the actual initializers in dependency
    // order. Admit only its exact four-instruction pure prefix; no allocator
    // calls or repeated defaults after any explicit initializer has begun.
    let mut prefix = 0;
    while let Some(chunk) = code.code.get(prefix..prefix + 4) {
        let [zero, arg, call, store] = chunk else { unreachable!() };
        if !(zero.op == Op::Const64
            && matches!(code.pool.get(zero.imm as usize), Some(PoolConst::I64(0)))
            && arg.op == Op::Mov && arg.b == zero.a
            && call.op == Op::CallBuiltin && call.imm == BUILTIN_BYTES_NEW
            && call.b == arg.a && call.c == 1
            && store.op == Op::SetGlobalRef && store.a == call.a) {
            break;
        }
        let Some(slot) = written.get_mut(store.imm as usize) else { return false; };
        if *slot { return false; }
        *slot = true;
        prefix += 4;
    }
    let mut explicit = vec![false; entries.len()];
    for (pc, ins) in code.code.iter().enumerate().skip(prefix) {
        match ins.op {
            Op::Nop | Op::Mov | Op::Const32 | Op::TruncI64ToI32 | Op::WidenI32ToI64 => {}
            Op::Const64
                if code
                    .pool
                    .get(ins.imm as usize)
                    .is_some_and(|c| matches!(c, PoolConst::Bytes(_) | PoolConst::I64(_))) => {}
            Op::CallBuiltin if matches!(ins.imm, BUILTIN_BYTES_VIEW | BUILTIN_MEMVIEW_SUB) => {}
            Op::GetGlobalRef if written.get(ins.imm as usize).copied() == Some(true) => {}
            Op::SetGlobalRef => {
                let index = ins.imm as usize;
                let Some(slot) = written.get_mut(index) else { return false; };
                if explicit[index] { return false; }
                explicit[index] = true;
                *slot = true;
            }
            Op::Ret if pc + 1 == code.code.len() => {}
            _ => return false,
        }
    }
    written.into_iter().all(|x| x)
}

impl Snapshot {
    pub(super) fn capture(
        lib: &LoadedLib,
        storage: &GlobalStorage,
        handles: &HostHandleTable,
    ) -> Option<Arc<Self>> {
        let init = lib.global_init()?;
        let code = lib.image.methods.iter().find(|m| m.handle == init)?.code?;
        let code = lib.code.methods.get(code.method as usize)?;
        if !static_initializer(lib.globals(), code) {
            return None;
        }
        Self::capture_values(storage, handles)
    }
    fn capture_values(storage: &GlobalStorage, handles: &HostHandleTable) -> Option<Arc<Self>> {
        let mut snapshot = Self {
            backing: Vec::new(),
            slots: Vec::with_capacity(storage.slots.len()),
        };
        let mut seen: HashMap<usize, usize> = HashMap::new();
        let mut remaining = MAX_BACKING_BYTES;
        for value in &storage.slots {
            let BcValue::Ref(handle) = value else {
                return None;
            };
            let (data, view) = match handles.resolve(*handle)? {
                HostValue::Bytes(data) => (data, None),
                HostValue::MemView(view) => {
                    if crate::value::bytes_generation(&view.data) != view.generation {
                        return None;
                    }
                    (&view.data, Some((view.offset, view.len)))
                }
                _ => return None,
            };
            let bytes = data.try_borrow().ok()?;
            if view.is_some_and(|(offset, len)| {
                offset.checked_add(len).is_none_or(|end| end > bytes.len())
            }) {
                return None;
            }
            let identity = Rc::as_ptr(data) as usize;
            let backing = if let Some(index) = seen.get(&identity) {
                *index
            } else {
                remaining = remaining.checked_sub(bytes.len())?;
                let index = snapshot.backing.len();
                snapshot.backing.push(Arc::from(bytes.as_slice()));
                seen.insert(identity, index);
                index
            };
            snapshot.slots.push(Window { backing, view });
        }
        Some(Arc::new(snapshot))
    }
}

#[derive(Debug)]
pub(super) struct WorkerGlobals {
    allow_static: bool,
    backing: HashMap<usize, Rc<RefCell<Vec<u8>>>>,
    refs: HashMap<u32, u64>,
}
impl WorkerGlobals {
    pub(super) fn new(allow_static: bool) -> Self {
        Self {
            allow_static,
            backing: HashMap::new(),
            refs: HashMap::new(),
        }
    }
    pub(super) fn get(
        &mut self,
        slot: u32,
        snapshot: Option<&Snapshot>,
        handles: &mut HostHandleTable,
    ) -> Result<BcValue, VmError> {
        let refuse = || {
            VmError::Native("E_WBC_WORKER_GLOBAL_OWNER: worker local reference global lacks exact static byte/view authority".into())
        };
        if !self.allow_static {
            return Err(refuse());
        }
        let snapshot = snapshot.ok_or_else(refuse)?;
        let window = snapshot.slots.get(slot as usize).ok_or_else(refuse)?;
        if let Some(&raw) = self.refs.get(&slot) {
            return handles
                .resolve(raw)
                .map(|_| BcValue::Ref(raw))
                .ok_or_else(refuse);
        }
        let bytes = snapshot.backing.get(window.backing).ok_or_else(refuse)?;
        let data = self
            .backing
            .entry(window.backing)
            .or_insert_with(|| Rc::new(RefCell::new(bytes.to_vec())))
            .clone();
        let value = match window.view {
            Some((offset, len)) => HostValue::memview(data, offset, len),
            None => HostValue::Bytes(data),
        };
        let raw = handles.insert_pinned(value, TypeHandle(0));
        self.refs.insert(slot, raw);
        Ok(BcValue::Ref(raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hybrid::bytecode::{Instruction, MethodSig, RegType};
    fn entries() -> Vec<GlobalEntry> {
        ["Backing", "Window"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| GlobalEntry {
                slot: i as u32,
                module: 0,
                name: name.into(),
                reg_type: 3,
                rc_option_nominal: None,
                mutable: false,
                hot: false,
            })
            .collect()
    }
    #[test]
    fn static_initializer_refuses_effects_mutable_and_duplicate_slots() {
        let entries = entries();
        let mut method = MethodCode {
            sig: MethodSig::new(vec![], RegType::I64),
            num_regs: 4,
            pool: vec![PoolConst::Bytes(vec![65, 90])],
            handlers: Vec::new(),
            code: vec![
                Instruction::new(Op::Const64, 0, 0, 0, 0),
                Instruction::new(Op::SetGlobalRef, 0, 0, 0, 0),
                Instruction::new(Op::GetGlobalRef, 0, 0, 0, 0),
                Instruction::new(Op::CallBuiltin, 1, 0, 1, BUILTIN_BYTES_VIEW),
                Instruction::new(Op::SetGlobalRef, 1, 0, 0, 1),
                Instruction::new(Op::Ret, 0, 0, 0, 0),
            ],
        };
        assert!(static_initializer(&entries, &method));
        let mut mutable = entries.clone();
        mutable[0].mutable = true;
        assert!(!static_initializer(&mutable, &method));
        let mut hot = entries.clone();
        hot[0].hot = true;
        assert!(!static_initializer(&hot, &method));
        method.code[3].imm = crate::hybrid::bytecode::BUILTIN_MEMVIEW_SET;
        assert!(!static_initializer(&entries, &method));
        method.code[3].imm = BUILTIN_BYTES_VIEW;
        method.code[4].imm = 0;
        assert!(!static_initializer(&entries, &method));
    }
    #[test]
    fn static_initializer_admits_only_exact_default_bytes_prefix() {
        let entries = entries();
        // Actual checked two-phase Bytes literal and derived view lowering:
        // default Bytes.New(0), explicit replacement, then View/Sub.
        let code = MethodCode {
            sig: MethodSig::new(vec![], RegType::I64),
            num_regs: 10,
            pool: vec![PoolConst::I64(0), PoolConst::Bytes(vec![65, 90])],
            handlers: Vec::new(),
            code: vec![
                Instruction::new(Op::Const64, 1, 0, 0, 0),
                Instruction::new(Op::Mov, 9, 1, 0, 0),
                Instruction::new(Op::CallBuiltin, 0, 9, 1, BUILTIN_BYTES_NEW),
                Instruction::new(Op::SetGlobalRef, 0, 0, 0, 0),
                Instruction::new(Op::Const64, 0, 0, 0, 1),
                Instruction::new(Op::SetGlobalRef, 0, 0, 0, 0),
                Instruction::new(Op::GetGlobalRef, 3, 0, 0, 0),
                Instruction::new(Op::Mov, 6, 3, 0, 0),
                Instruction::new(Op::CallBuiltin, 2, 6, 1, BUILTIN_BYTES_VIEW),
                Instruction::new(Op::Const32, 4, 0, 0, 1),
                Instruction::new(Op::Const32, 5, 0, 0, 2),
                Instruction::new(Op::Mov, 6, 2, 0, 0),
                Instruction::new(Op::Mov, 7, 4, 0, 0),
                Instruction::new(Op::Mov, 8, 5, 0, 0),
                Instruction::new(Op::CallBuiltin, 0, 6, 3, BUILTIN_MEMVIEW_SUB),
                Instruction::new(Op::SetGlobalRef, 0, 0, 0, 1),
                Instruction::new(Op::Const64, 1, 0, 0, 0),
                Instruction::new(Op::Ret, 1, 1, 0, 0),
            ],
        };
        assert!(static_initializer(&entries, &code));
        let mut bad = code.clone();
        bad.pool[0] = PoolConst::I64(1);
        assert!(!static_initializer(&entries, &bad));
        let mut bad = code.clone();
        bad.code[2].b = 8; // other argument register, no literal-zero proof
        assert!(!static_initializer(&entries, &bad));
        let mut bad = code.clone();
        bad.code[3].imm = 2; // foreign slot
        assert!(!static_initializer(&entries, &bad));
        let mut bad = code.clone();
        bad.code.splice(4..4, code.code[..4].iter().copied());
        assert!(!static_initializer(&entries, &bad)); // duplicate default
        let mut bad = code.clone();
        bad.code.splice(6..6, code.code[..4].iter().copied());
        assert!(!static_initializer(&entries, &bad)); // allocator after explicit store
        let mut bad = code.clone();
        bad.code.insert(6, code.code[5]);
        assert!(!static_initializer(&entries, &bad)); // duplicate explicit store
    }
    #[test]
    fn worker_snapshot_executes_original_index_trap_cases() {
        let source = include_str!("../../../../../tests/IndexTaskTraps.test.wang");
        let checked = crate::driver::build_sources("IndexTaskTraps.test.wang",
            &[("IndexTaskTraps.test.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(checked,
            "worker-snapshot-original-index-traps").unwrap();
        assert_eq!(report.skipped_functions, 0, "{report:?}");
        let lib = LoadedLib::decode(&bytes).unwrap();
        for name in ["checked_array_load_rejects_negative_and_huge_offsets",
            "checked_list_and_empty_array_use_their_actual_extent",
            "checked_bytes_and_view_use_separate_bounds_and_offsets"] {
            let handle = lib.image().methods.iter().find(|m| m.name==name && m.code.is_some())
                .unwrap_or_else(|| panic!("missing WBC method {name}")).handle;
            // Mirror the independent fresh root used by strict WBC tests.
            let mut registry = super::super::HybridRegistry::new();
            let installed = registry.load(&bytes).unwrap();
            let result = registry.call_method_handle(installed.image_id, handle, &[]);
            assert!(result.is_ok(), "{name}: {result:?}");
        }
    }
    #[test]
    fn worker_snapshot_recreates_alias_and_never_uses_parent_numeric_handle() {
        let entries = entries();
        let mut parent = HostHandleTable::new();
        let data = Rc::new(RefCell::new(vec![65, 90]));
        let backing = parent.insert(HostValue::Bytes(data.clone()), TypeHandle(0));
        let window = parent.insert(HostValue::memview(data.clone(), 1, 1), TypeHandle(0));
        let mut storage = GlobalStorage::from_entries(&entries);
        storage.set(0, BcValue::Ref(backing)).unwrap();
        storage.set(1, BcValue::Ref(window)).unwrap();
        let snap = Snapshot::capture_values(&storage, &parent).unwrap();
        assert_eq!(snap.backing.len(), 1);
        // Parent changes after initialization must not change new workers.
        data.borrow_mut()[1] = 77;
        let mut worker = HostHandleTable::new();
        let collision = worker.insert(HostValue::str("foreign collision"), TypeHandle(0));
        assert_eq!(collision, backing);
        let mut local = WorkerGlobals::new(true);
        assert!(local.get(0, None, &mut worker).is_err());
        let BcValue::Ref(local_bytes) = local.get(0, Some(&snap), &mut worker).unwrap() else {
            panic!()
        };
        assert_ne!(local_bytes, collision);
        let BcValue::Ref(local_view) = local.get(1, Some(&snap), &mut worker).unwrap() else {
            panic!()
        };
        let HostValue::Bytes(bytes) = worker.resolve(local_bytes).unwrap() else {
            panic!()
        };
        let HostValue::MemView(view) = worker.resolve(local_view).unwrap() else {
            panic!()
        };
        assert!(Rc::ptr_eq(bytes, &view.data));
        assert_eq!((view.offset, view.len), (1, 1));
        assert_eq!(view.data.borrow()[1], 90);
        bytes.borrow_mut()[1] = 88;
        assert_eq!(view.data.borrow()[1], 88);
        assert_eq!(data.borrow()[1], 77);
        assert!(WorkerGlobals::new(false)
            .get(1, Some(&snap), &mut worker)
            .is_err());
        let mut another = HostHandleTable::new();
        let BcValue::Ref(v) = WorkerGlobals::new(true)
            .get(1, Some(&snap), &mut another)
            .unwrap()
        else {
            panic!()
        };
        let HostValue::MemView(v) = another.resolve(v).unwrap() else {
            panic!()
        };
        assert_eq!(v.data.borrow()[1], 90);
    }
}
