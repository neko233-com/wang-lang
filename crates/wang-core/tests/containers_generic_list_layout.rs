//! Generic `List` layout boundary audit.
//!
//! The ordinary `List<T>` runtime backing is `Rc<RefCell<Vec<Value>>>`: a
//! growable vector of tagged value slots, not a tight stride of raw element
//! bytes. This probe records that representation on the VM and checks that
//! the narrow raw-word `dense_list` proof does not admit any ordinary List
//! use off its Win64 frame. Tight consecutive storage on this target is
//! limited to the explicit `PackedList`, the fixed SoA `bytes` column, and
//! `bytes` itself; the generic List contract makes no tight-storage promise.

use std::sync::Arc;
use wang_core::ast::{Block, Stmt};
use wang_core::driver::build_sources;
use wang_core::ir::{dense_list_binding, dense_list_call, DenseListBinding, DenseListOp};
use wang_core::{BufferHost, CheckedProject, Value, Vm};

fn checked(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

#[test]
fn ordinary_list_backing_is_a_vector_of_tagged_value_slots() {
    let source = r#"
fn build() -> List<int32> {
    const rows: List<int32> = List.New();
    rows.Push(1);
    rows.Push(2);
    rows.Push(3);
    return rows;
}
fn main() { }
"#;
    let project = checked(source);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    let returned = vm.run_function(0, "build", vec![]).unwrap();
    let Value::List(items) = returned else {
        panic!("generic List must stay on the ordinary Value vector path");
    };
    let slots = items.borrow();
    assert_eq!(slots.len(), 3);
    for (at, slot) in slots.iter().enumerate() {
        assert!(matches!(slot, Value::Int(n) if *n == at as i64 + 1));
    }
    // A tagged Value slot is wider than the raw 4-byte i32 lane; the generic
    // List does not pack elements into a consecutive binary stride.
    assert!(std::mem::size_of::<Value>() > 4);
    println!(
        "generic List len={} capacity={} size_of_value={} bytes_per_slot={}",
        slots.len(),
        slots.capacity(),
        std::mem::size_of::<Value>(),
        std::mem::size_of::<Value>()
    );
}

fn walk_block<'a>(block: &'a Block, inits: &mut Vec<&'a wang_core::ast::Expr>, calls: &mut Vec<&'a wang_core::ast::Expr>) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::Let { init, .. } => inits.push(init),
            Stmt::Expr(expr) => calls.push(expr),
            Stmt::Block(inner) => walk_block(inner, inits, calls),
            Stmt::If { then_block, else_block, .. } => {
                walk_block(then_block, inits, calls);
                if let Some(else_block) = else_block {
                    walk_block(else_block, inits, calls);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => walk_block(body, inits, calls),
            _ => {}
        }
    }
}

#[test]
fn only_proved_non_escaping_list_pushes_use_the_win64_dense_representation() {
    let cases: &[(&str, &str)] = &[
        ("", "rows.Push(2); rows.Push(3);"),
        ("", "const removed = rows.Pop();"),
        ("", "var alias = rows; alias.Push(9);"),
        ("", "const alias = rows; const selected = alias[0];"),
        ("", "{ const rows: List<int32> = [2]; rows.Push(3); }"),
        ("", "const dynamic: any = rows;"),
        (" -> List<int32>", "return rows;"),
    ];
    for &(sig, tail) in cases {
        let source = format!(
            "fn holder(){sig} {{ const rows: List<int32> = List.New(); rows.Push(1); {tail} }}"
        );
        let project = checked(&source);
        let f = &project.functions[&format!("m{}::holder", project.entry)];
        let body = f.body.as_ref().unwrap();
        let mut inits = Vec::new();
        let mut calls = Vec::new();
        walk_block(body, &mut inits, &mut calls);
        if tail == "rows.Push(2); rows.Push(3);"
            && cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))
        {
            assert_eq!(inits.len(), 1);
            let Some(DenseListBinding::Allocate { owner }) =
                dense_list_binding(&project, f.module, inits[0]).unwrap()
            else { panic!("local int32 pushes need one proved owner") };
            assert_eq!(calls.len(), 3);
            for call in calls {
                let site = dense_list_call(&project, f.module, call).unwrap().unwrap();
                assert_eq!(site.owner, owner);
                assert_eq!(site.op, DenseListOp::Push);
                assert_eq!(site.operands.len(), 1);
            }
            continue;
        }
        for init in inits {
            assert!(
                dense_list_binding(&project, f.module, init).unwrap().is_none(),
                "{tail}: ordinary List binding must not admit the dense raw-word path"
            );
        }
        for call in calls {
            assert!(
                dense_list_call(&project, f.module, call).unwrap().is_none(),
                "{tail}: ordinary List call must not admit the dense raw-word path"
            );
        }
    }
}
