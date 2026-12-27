use wang_core::{driver::build_sources, BufferHost, Vm};

fn check(main: &str) -> Result<(), String> {
    let sources = [
        ("main.wang".into(), main.to_owned()),
        (
            "lib.wang".into(),
            r#"
            pub class Gauge {
                enabled: bool;
                pub fn CanRun() -> bool { return self.enabled; }
                pub fn Run() {}
                fn hidden() {}
            }
            class secret { fn Run() {} }
            pub fn Run() {}
            fn local() {}
        "#
            .into(),
        ),
    ];
    let project = build_sources("main.wang", &sources).map_err(|errors| {
        errors
            .iter()
            .map(|e| format!("{:?}: {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    Ok(())
}

#[test]
fn local_declarations_and_static_metadata() {
    let file = include_str!("../../../tests/AnnotationCallbacks.test.wang");
    check(&format!(
        "{file}\nfn main() {{ CallbackReferencesRemainDataUntilDispatch(); }}"
    ))
    .unwrap();
}

#[test]
fn imported_methods_and_functions() {
    check(
        r#"
        import "lib.wang" as lib;
        @Button(onClick=lib.Gauge.Run)
        @ShowIf(lib.Gauge.CanRun)
        @OnChange(lib.Run)
        @Label(message=ready)
        @Hint("lib.Gauge.Missing")
        class Entry { flag: bool; }
        fn main() {
            AssertEq(Reflect.Get("Entry", "ShowIf", "0"), "lib.Gauge.CanRun");
            AssertEq(Reflect.Get("Entry", "Button", "onClick"), "lib.Gauge.Run");
            AssertEq(Reflect.Get("Entry", "OnChange", "0"), "lib.Run");
            AssertEq(Reflect.Get("Entry", "Label", "message"), "ready");
            AssertEq(Reflect.Get("Entry", "Hint", "0"), "lib.Gauge.Missing");
        }
    "#,
    )
    .unwrap();
}

#[test]
fn callable_validation_rejects_misspellings_fields_private_and_wrong_predicates() {
    for annotation in [
        "Button(onClick=Missing)",
        "Button(onClick=Gauge.enabled)",
        "ShowIf(Gauge.Missing)",
        "ShowIf(Gauge.Mark)",
        "HideIf(Gauge.Mark)",
        "Button(onClick=lib.Gauge.hidden)",
        "Button(onClick=lib.secret.Run)",
        "OnChange(lib.local)",
        "OnChange(missing.Fn)",
        "OnChange(lib.Unknown)",
    ] {
        let source = format!(
            r#"import "lib.wang" as lib;
            class Gauge {{ enabled: bool; fn Mark() -> int32 {{ return 1; }} }}
            @{annotation} fn Entry() {{}}
            fn main() {{}}"#
        );
        let err = check(&source).expect_err(annotation);
        assert!(
            err.contains("E_ANNOTATION_CALLBACK"),
            "{annotation} yielded {err}"
        );
    }
}

#[test]
fn annotation_expressions_cannot_invoke_functions() {
    for annotation in [
        "@Button(onClick=Gauge.Execute())",
        "@ShowIf(CanPlay())",
        "@OnChange(1 + 1)",
    ] {
        let source = format!("{annotation} fn Entry() {{}} fn main() {{}}");
        assert!(check(&source).is_err(), "{annotation}");
    }
}

#[test]
fn predicate_and_action_shapes_are_checked_even_with_nameof() {
    let names = r#"
        class Work {
            enabled: bool;
            fn Enabled() -> bool { return self.enabled; }
            fn NotBoolean() -> int32 { return 12; }
            fn TakesArg(x: int32) -> bool { return x > 0; }
            fn TwoArgs(x: int32, y: int32) {}
            fn Change(x: int32) {}
        }
    "#;
    for annotation in [
        "ShowIf(nameof(Work.NotBoolean))",
        "EnableIf(Work.TakesArg)",
        "DisableIf(Work.Change)",
        "OnValueChanged(Work.TwoArgs)",
        "Button(onClick=Work.TwoArgs)",
        "OnValueChanged(Typo)",
    ] {
        let source = format!("{names} @{annotation} fn Entry() {{}} fn main() {{}}");
        assert!(check(&source)
            .expect_err(annotation)
            .contains("E_ANNOTATION_CALLBACK"));
    }
    let good = r#"
        @ShowIf(nameof(Work.Enabled))
        @HideIf("Unknown")
        @EnableIf(Work.Enabled)
        @Button(label=Restore, onClick=Work.Change)
        @OnValueChanged(Work.Change)
        fn Entry() {}
        fn main() {
            AssertEq(Reflect.Get("Entry", "ShowIf", "0"), "Enabled");
            AssertEq(Reflect.Get("Entry", "HideIf", "0"), "Unknown");
            AssertEq(Reflect.Get("Entry", "Button", "label"), "Restore");
            AssertEq(Reflect.Get("Entry", "OnValueChanged", "0"), "Work.Change");
        }
    "#;
    check(&format!("{names} {good}")).unwrap();
}
