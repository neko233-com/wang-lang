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
        import "lib.wang" as FixtureLib;
        @Editor.Button(onClick=FixtureLib.Gauge.Run)
        @Editor.ShowIf(FixtureLib.Gauge.CanRun)
        @Editor.EnableIf(nameof(FixtureLib.Gauge.enabled))
        @Editor.OnValueChanged(FixtureLib.Run)
        @Editor.Label("Ready")
        @Hint("lib.Gauge.Missing")
        class Entry { flag: bool; }
        fn main() {
            AssertEq(Reflect.Get(typeof(Entry), "Editor.ShowIf", "0"), "FixtureLib.Gauge.CanRun");
            AssertEq(Reflect.Get(typeof(Entry), "Editor.EnableIf", "0"), "enabled");
            AssertEq(Reflect.Get(typeof(Entry), "Editor.Button", "onClick"), "FixtureLib.Gauge.Run");
            AssertEq(Reflect.Get(typeof(Entry), "Editor.OnValueChanged", "0"), "FixtureLib.Run");
            AssertEq(Reflect.Get(typeof(Entry), "Editor.Label", "0"), "Ready");
            AssertEq(Reflect.Get(typeof(Entry), "Hint", "0"), "lib.Gauge.Missing");
        }
    "#,
    )
    .unwrap();
}

#[test]
fn callable_validation_rejects_misspellings_fields_private_and_wrong_predicates() {
    for annotation in [
        "Editor.Button(onClick=Missing)",
        "Editor.Button(onClick=Gauge.enabled)",
        "Editor.ShowIf(Gauge.Missing)",
        "Editor.ShowIf(Gauge.Mark)",
        "Editor.EnableIf(Gauge.Mark)",
        "Editor.Button(onClick=FixtureLib.Gauge.hidden)",
        "Editor.Button(onClick=FixtureLib.secret.Run)",
        "Editor.EnableIf(nameof(FixtureLib.Gauge.missing))",
        "Editor.OnValueChanged(FixtureLib.local)",
        "Editor.OnValueChanged(missing.Fn)",
        "Editor.OnValueChanged(FixtureLib.Unknown)",
        "ThirdParty.Link(missing.Fn)",
    ] {
        let source = format!(
            r#"import "lib.wang" as FixtureLib;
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
        "@Editor.Button(onClick=Gauge.Execute())",
        "@Editor.ShowIf(CanPlay())",
        "@Editor.OnValueChanged(1 + 1)",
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
        "Editor.ShowIf(nameof(Work.NotBoolean))",
        "Editor.EnableIf(Work.TakesArg)",
        "Editor.ShowIf(Work.Change)",
        "Editor.OnValueChanged(Work.TwoArgs)",
        "Editor.Button(onClick=Work.TwoArgs)",
        "Editor.OnValueChanged(Typo)",
    ] {
        let source = format!("{names} @{annotation} fn Entry() {{}} fn main() {{}}");
        assert!(check(&source)
            .expect_err(annotation)
            .contains("E_ANNOTATION_CALLBACK"));
    }
    let good = r#"
        @Editor.ShowIf(nameof(Work.Enabled))
        @Editor.EnableIf(Work.Enabled)
        @Editor.Button(Restore, onClick=Work.Change)
        @Editor.OnValueChanged(Work.Change)
        fn Entry() {}
        fn main() {
            const target = "fn:" + nameof(Entry);
            AssertEq(Reflect.Get(target, "Editor.ShowIf", "0"), "Enabled");
            AssertEq(Reflect.Get(target, "Editor.EnableIf", "0"), "Work.Enabled");
            AssertEq(Reflect.Get(target, "Editor.Button", "0"), "Restore");
            AssertEq(Reflect.Get(target, "Editor.OnValueChanged", "0"), "Work.Change");
        }
    "#;
    check(&format!("{names} {good}")).unwrap();
}

#[test]
fn third_party_captions_and_bare_values_stay_opaque() {
    check(
        r#"
        @ShowIf(VendorFlag)
        @EnableIf(VendorMode)
        @OnValueChanged(VendorUpdate)
        @Button(onClick=VendorAction)
        @Editor.Button(Reset)
        @ThirdParty.Link(Gauge.Label)
        class Gauge { fn Label() -> string { return "gauge"; } }
        fn main() {
            const target = typeof(Gauge);
            AssertEq(Reflect.Get(target, "ShowIf", "0"), "VendorFlag");
            AssertEq(Reflect.Get(target, "EnableIf", "0"), "VendorMode");
            AssertEq(Reflect.Get(target, "OnValueChanged", "0"), "VendorUpdate");
            AssertEq(Reflect.Get(target, "Button", "onClick"), "VendorAction");
            AssertEq(Reflect.Get(target, "Editor.Button", "0"), "Reset");
            AssertEq(Reflect.Get(target, "ThirdParty.Link", "0"), "Gauge.Label");
        }
    "#,
    )
    .unwrap();
}

#[test]
fn callback_slots_reject_quoted_names_even_for_existing_targets() {
    for annotation in [
        r#"Editor.ShowIf("Unknown")"#,
        r#"Editor.EnableIf("Work.Visible")"#,
        r#"Editor.Button(onClick="Work.Reset")"#,
        r#"Editor.OnValueChanged("Work.Reset")"#,
    ] {
        let source = format!(
            r#"class Work {{
                @{annotation} value: int32;
                fn Visible() -> bool {{ return true; }}
                fn Reset() {{ self.value = 0; }}
            }}
            fn main() {{}}"#
        );
        let error = check(&source).expect_err(annotation);
        assert!(
            error.contains("E_ANNOTATION_CALLBACK"),
            "{annotation}: {error}"
        );
    }
}
