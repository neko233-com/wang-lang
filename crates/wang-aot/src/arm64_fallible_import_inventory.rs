//! Test-only typed import inventory of the historical Windows ARM64 fallible fixture.
//! No source body is machine-defined by this test, no object/PE is emitted.
//! Nested thunks and native wrapper retain their ordinary stock definition path.
use super::*;
use cranelift_codegen::{
    dominator_tree::DominatorTree,
    entity::EntityRef,
    flowgraph::ControlFlowGraph,
    ir::{ArgumentPurpose, ExternalName, Function, InstructionData},
};
use std::cell::RefCell;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Import {
    kind: &'static str,
    symbol: String,
    signature: String,
    colocated: bool,
}
type Rows = BTreeMap<String, BTreeSet<Import>>;
thread_local! { static ACTIVE: RefCell<Option<Rows>> = RefCell::new(None); }

fn check_known_signature(name: &str, signature: &Signature) -> Result<(), String> {
    let arity = match name {
        "wang_task_failure_pending" => 0,
        "wang_task_spawn_fallible" => 3,
        "wang_task_record_panic" | "wang_channel_send" => 2,
        _ => return Ok(()),
    };
    if signature.call_conv != CallConv::WindowsFastcall || signature.params.len() != arity
        || signature.returns.len() != 1
        || signature.params.iter().chain(&signature.returns)
            .any(|p| p.value_type != types::I64 || p.purpose != ArgumentPurpose::Normal) {
        return Err(format!("unexpected exact ARM64 historical ABI for {name}: {signature:?}"));
    }
    Ok(())
}

fn inventory(module: &NativeObject, body: &Function) -> Result<BTreeSet<Import>, String> {
    let cfg = ControlFlowGraph::with_function(body);
    let dom = DominatorTree::with_function(body, &cfg);
    let mut rows = BTreeSet::new();
    for block in body.layout.blocks().filter(|&b| dom.is_reachable(b)) {
        for inst in body.layout.block_insts(block) {
            let (reference, kind) = match &body.dfg.insts[inst] {
                InstructionData::Call { func_ref, .. } => (*func_ref, "call"),
                InstructionData::FuncAddr { func_ref, .. } => (*func_ref, "address"),
                other if other.opcode().is_call() => return Err(format!("unexpected call form: {other:?}")),
                _ => continue,
            };
            let ext = &body.dfg.ext_funcs[reference];
            let ExternalName::User(reference) = &ext.name else {
                return Err(format!("unexpected non-module symbol: {:?}", ext.name));
            };
            let external = &body.params.user_named_funcs()[*reference];
            if external.namespace != 0 { return Err(format!("unexpected namespace: {external:?}")); }
            let id = <FuncId as EntityRef>::new(external.index as usize);
            let decl = module.declarations().get_function_decl(id);
            if body.dfg.signatures[ext.signature] != decl.signature {
                return Err(format!("mismatched imported/defined function ABI: {:?}", decl.name));
            }
            if decl.linkage != Linkage::Import { continue; }
            let name = decl.name.as_ref().ok_or("unnamed runtime import")?;
            check_known_signature(name, &decl.signature)?;
            rows.insert(Import { kind, symbol: name.clone(), signature: format!("{:?}", decl.signature),
                colocated: ext.colocated });
        }
    }
    Ok(rows)
}

fn record(label: String, rows: BTreeSet<Import>) -> Result<(), String> {
    ACTIVE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let all = slot.as_mut().ok_or("inventory not active")?;
        if all.insert(label.clone(), rows).is_some() {
            return Err(format!("duplicate inventoried body {label}"));
        }
        Ok(())
    })
}

/// Test-only observer for the ordinary generated-thunk and wrapper definition path.
/// Nothing happens in unrelated tests; errors remain real test failures, not admission overrides.
pub(super) fn observe_generated(module: &NativeObject, id: FuncId, body: &Function) -> Result<(), String> {
    if !ACTIVE.with(|v| v.borrow().is_some()) { return Ok(()); }
    let decl = module.declarations().get_function_decl(id);
    let name = decl.name.as_ref().ok_or("unnamed generated function")?;
    record(format!("generated:{name}"), inventory(module, body)?)
}

fn lower_historical_without_object(build: &Build) -> Result<BTreeSet<String>, String> {
    let mut compiler = AotCompiler::with_source_symbols_mode(
        build, false, Some("aarch64-pc-windows-msvc"), Vec::new(), false,
        &BTreeSet::new(), None, private_symbols::Policy::Preserve, true)?;
    if !compiler.module.stock_arm64() || compiler.reachable_prelinked_secure
        || compiler.root_plan.is_some() || compiler.test_mode {
        return Err("unexpected historical ARM64 fixture profile".into());
    }
    compiler.check_register_storage()?;
    // The historical fixture has no global declarations. Refuse if it drifts.
    if compiler.program.globals.values().any(|g| !compiler.pruned_modules.contains_key(&g.module)) {
        return Err("unexpected historical globals; inventory must mirror actual global lowering".into());
    }
    let reachable = compiler.reachable.clone();
    for f in reachable {
        if compiler.frame_replaces_main(&f.key) { return Err("unexpected replacement main".into()); }
        let (id, sig) = compiler.funcs.get(&f.key).cloned().ok_or("missing declared historical function")?;
        compiler.declare_hybrid_method(&f);
        let mut ctx = Context::new();
        ctx.func = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut local = FunctionBuilderContext::new();
        {
            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut local);
            compiler.compile_function_body(&mut builder, &mut FnState::new(), &f, None)
                .map_err(|e| format!("historical lowering {}: {e}", f.key))?;
            builder.seal_all_blocks();
            builder.finalize(compiler.module.target_config());
        }
        cranelift_codegen::verify_function(&ctx.func, compiler.module.isa())
            .map_err(|e| format!("historical CLIF verification {}: {e}", f.key))?;
        record(format!("body:{}", f.key), inventory(&compiler.module, &ctx.func)?)?;
        // Deliberately no source-body machine definition in this inventory.
    }
    // This is the real wrapper definition, including its ordinary imports. Any
    // real nested thunk or wrapper definition error is propagated unchanged.
    compiler.emit_main()?;
    // No calls to emit/finish the object, no asset or executable is produced.
    Ok(win_arm64_stock::base_authority()?.linked_names())
}

#[test]
fn arm64_checked_fallible_reachable_import_inventory_before_assets() {
    let build = tests::in_memory_build(include_str!("../../../tests/FallibleCheckedStatements.test.wang"));
    ACTIVE.with(|v| assert!(v.replace(Some(BTreeMap::new())).is_none()));
    let result = lower_historical_without_object(&build);
    let all = ACTIVE.with(|v| v.replace(None).expect("active inventory"));
    for (body, imports) in &all {
        println!("ARM64_FALLIBLE_BODY {body}");
        for row in imports {
            println!("  {} {} colocated={} {}", row.kind, row.symbol, row.colocated, row.signature);
        }
    }
    let authority = result.unwrap_or_else(|e| panic!("historical lowering inventory incomplete: {e}"));
    for name in ["assignment_worker","legacy_worker","locate","index","rhs",
                 "fallible_closure_ignores_only_the_guaranteed_dead_suffix",
                 "fallible_store_operands_follow_set_and_compound_order"] {
        assert!(all.contains_key(&format!("body:m0::{name}")), "missing complete body {name}");
    }
    assert!(all.contains_key("generated:main"));
    assert_eq!(all.keys().filter(|name| name.starts_with("generated:wang_task_thunk_")).count(), 2);
    let missing: BTreeSet<_> = all.values().flatten()
        .filter(|row| !authority.contains(&row.symbol)).map(|row| row.symbol.clone()).collect();
    for name in ["wang_task_failure_pending", "wang_task_spawn_fallible", "wang_task_record_panic",
                 "wang_channel_send"] {
        assert!(missing.contains(name), "expected current missing authority {name}");
    }
    for row in all.values().flatten().filter(|row| missing.contains(&row.symbol)) {
        assert!(!row.colocated, "unadmitted import falsely colocated: {}", row.symbol);
    }
    println!("ARM64_FALLIBLE_MISSING {missing:?}");
    println!("ARM64_FALLIBLE_TYPED_INVENTORY_ONLY_NO_OBJECT");
}
