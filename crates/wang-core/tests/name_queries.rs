use wang_core::{driver::build_sources, BufferHost, Vm};

fn check(main: &str) -> Result<(), String> {
    let sources = [
        ("main.wang".into(), main.to_owned()),
        (
            "lib.wang".into(),
            r#"
            pub class Gauge {
                level: int32;
                pub fn Value() -> int32 { return self.level; }
                fn secret() -> int32 { return 0; }
            }
            class hidden { unknown: int32; }
            pub fn Read() -> int32 { return 7; }
            pub fn Preview() {}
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
fn declarations_and_imports() {
    check(
        r#"
        import "lib.wang" as lib;
        @Widget(key = nameof(lib.Gauge.level), editor = typeof(lib.Gauge))
        class Options { @Editor.Range(1, 10) level: int32; }
        @Editor.Toolbar("Preview") fn Preview() {}
        fn main() {
            Assert(Reflect.Has("fn:" + nameof(Preview), "Editor.Toolbar"));
            AssertEq(nameof(lib.Preview), "Preview");
            AssertEq(Reflect.Fields(typeof(Options))[0], nameof(Options.level));
            AssertEq(Reflect.FieldGet(typeof(Options), nameof(Options.level), "Editor.Range", "0"), "1");
            AssertEq(nameof(lib.Gauge), "Gauge");
            AssertEq(typeof(lib.Gauge), "Gauge");
            AssertEq(nameof(lib.Gauge.Value), "Value");
            AssertEq(nameof(lib.Read), "Read");
            AssertEq(Reflect.Get(typeof(Options), "Widget", "key"), "level");
            AssertEq(Reflect.Get(typeof(Options), "Widget", "editor"), "Gauge");
            const Gauge = 4;
            AssertEq(typeof(Gauge), "int32");
        }
    "#,
    )
    .unwrap();
}

#[test]
fn malformed_queries_are_refused() {
    for query in [
        "nameof()",
        "typeof()",
        "nameof(1)",
        "nameof(1+1)",
        "nameof(lib.Read())",
        "nameof(lib.Gauge.missing)",
        "nameof(lib.Gauge.secret)",
        "nameof(lib.hidden)",
        "typeof(lib.hidden)",
        "typeof(lib.Missing)",
        "typeof(unknown)",
        "nameof(unknown)",
        "typeof(1, 2)",
        "nameof(lib.Read, lib.Gauge)",
    ] {
        let src = format!(r#"import "lib.wang" as lib; fn main() {{ const name={query}; }}"#);
        assert!(check(&src).is_err(), "{query}");
    }
    for query in [
        "nameof(Options.levle)",
        "nameof(ghost)",
        "typeof(Unknown)",
        "nameof(1)",
        "nameof(Options.level + 2)",
    ] {
        let src = format!("@Probe({query}) class Options {{ level:int32; }} fn main() {{}}");
        assert!(check(&src).is_err(), "{query}");
    }
}

#[test]
fn constructors_and_field_writes_keep_static_diagnostics() {
    let source = r#"
        import "lib.wang" as lib;
        class Gauge { level: int32; }
        fn main() { Reflect.New(typeof(Gauge)); }
    "#;
    assert!(check(source)
        .unwrap_err()
        .contains("E_REFLECT_AMBIGUOUS_TYPE"));
    let source = r#"
        class Gauge { readonly level: int32; }
        fn main() {
            const x = new Gauge {level: 1};
            Reflect.FieldSet(x, nameof(Gauge.level), 3);
        }
    "#;
    assert!(check(source).unwrap_err().contains("readonly"));
}

#[test]
fn user_code_uses_checked_constants_only() {
    let file = include_str!("../../../tests/NameQueries.test.wang");
    let source = format!("{file}\nfn main() {{ NamesAreCheckedAndNeverEvaluated(); StaticTypesIgnoreRuntimeState(); AnnotationsAndReflectionUseTheSameNames(); }}");
    check(&source).unwrap();
}

#[test]
fn normal_declarations_shadow_queries() {
    check(
        r#"
        fn nameof(x: int32) -> int32 { return x + 5; }
        fn main() {
            const item = 4;
            AssertEq(nameof(item), 9);
            AssertEq(typeof(nameof(item)), "int32");
        }
    "#,
    )
    .unwrap();
}
