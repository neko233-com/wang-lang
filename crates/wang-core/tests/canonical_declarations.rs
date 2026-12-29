use wang_core::{driver::build_sources, BufferHost, Vm};

fn run(source: &str) -> Result<(), String> {
    let project = build_sources("Main.wang", &[("Main.wang".into(), source.into())])
        .map_err(|errors| errors.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("\n"))?;
    let mut vm = Vm::new(BufferHost::default());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    Ok(())
}

#[test]
fn canonical_immutable_and_public_static_global_bindings() {
    run(r#"
        public static const GlobalName: string = "xxx";
        public static var count: int32 = 1;
        @Test fn Check() {}
        fn ReadName() -> string { return GlobalName; }
        fn main() {
            const local: string = ReadName();
            count = count + 1;
            AssertEq(local, "xxx");
            AssertEq(count, 2);
        }
    "#).unwrap();
}

#[test]
fn immutable_assignments_and_non_pascal_annotations_are_rejected() {
    for source in [
        "fn main() { const x = 1; x = 2; }",
        "public static const Number: int32 = 1; fn main() { Number = 2; }",
        "@test fn Check() {} fn main() {}",
        "@editor.Button fn Check() {} fn main() {}",
        "@Editor.button fn Check() {} fn main() {}",
        "@unknown fn Check() {} fn main() {}",
        "fn main() { let old = 1; }",
        "fn main() { val old = 1; }",
    ] {
        assert!(run(source).is_err(), "unexpected success: {source}");
    }
}

#[test]
fn annotation_segments_reject_word_separators_but_preserve_identifier_syntax() {
    use wang_core::{parser::parse_file, SourceFile};
    for name in ["Meta.Some_value", "Tools.X__Y", "Meta.Beta_", "Feature_A1", "A.B.C_d", "中文"] {
        let input = format!("@{name} fn demo_handler() {{}}");
        let (_, diagnostics) = parse_file(SourceFile::new("Bad.wang", input));
        assert!(
            diagnostics.iter().any(|d| d.message.contains("PascalCase") && d.message.contains(name)),
            "missing PascalCase diagnostic for @{name}: {diagnostics:?}"
        );
    }
    run(r#"
        @UI.HTTP2View.Écran2("中文")
        fn demo_handler() {}
        fn main() {
            const 数量_1 = 42;
            AssertEq(数量_1, 42);
            AssertEq(Reflect.Get("fn:demo_handler", "UI.HTTP2View.Écran2", "0"), "中文");
        }
    "#).unwrap();
}

#[test]
fn migration_joins_annotation_words_only_and_preserves_acronyms() {
    use wang_core::{lexer::canonicalize_legacy_declarations_and_annotations as migrate, SourceFile};
    let input = r#"// @editor.show_if
@editor.show_if("some_flag")
@profile.HTTP2__mesh_ID_2
@ui.écran_名称
fn some_flag() { let value_name = "@editor.show_if"; }"#;
    let expected = r#"// @editor.show_if
@Editor.ShowIf("some_flag")
@Profile.HTTP2MeshID2
@Ui.Écran名称
fn some_flag() { const value_name = "@editor.show_if"; }"#;
    let actual = migrate(SourceFile::new("Preview.wang", input)).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(migrate(SourceFile::new("Again.wang", actual)).unwrap(), expected);
    for name in ["_", "__", "_2", "中文"] {
        let source = format!("@Meta.{name} fn main() {{}}");
        assert!(migrate(SourceFile::new("Invalid.wang", source)).is_err());
    }
}

#[test]
fn migration_preserves_comment_literal_and_existing_identifier() {
    use wang_core::{lexer::canonicalize_legacy_declarations_and_annotations, SourceFile};
    let old = r##"@test fn Check() {}
@editor.button fn Click() {}
fn main() {
    // let example = 1; @test
    let code = r#"@group(0) @binding(1) let shader = 1;"#;
    val value = 3;
    var let = 4;
    Io.Println("let marker = 2");
}"##;
    let expected = r##"@Test fn Check() {}
@Editor.Button fn Click() {}
fn main() {
    // let example = 1; @test
    const code = r#"@group(0) @binding(1) let shader = 1;"#;
    const value = 3;
    var let = 4;
    Io.Println("let marker = 2");
}"##;
    let actual = canonicalize_legacy_declarations_and_annotations(SourceFile::new("Migration.wang", old)).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(canonicalize_legacy_declarations_and_annotations(SourceFile::new("Migration.wang", actual)).unwrap(), expected);
}

#[test]
fn contextual_public_and_static_preserve_ordinary_identifiers_and_associated_functions() {
    use wang_core::{ast::Item, parser::parse_file, SourceFile};
    let (parsed, diagnostics) = parse_file(SourceFile::new("Associated.wang", r#"
        @Default class First {
            static: bool;
            public: int32;
            public static fn Default() -> First { return new First { static: true, public: 7 }; }
        }
        @Default class Second {
            Number: int32;
            pub static fn Default() -> Second { return new Second { Number: 9 }; }
        }
    "#));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let Item::Struct(first) = &parsed.items[0] else { panic!("expected First") };
    let Item::Struct(second) = &parsed.items[1] else { panic!("expected Second") };
    assert_eq!(first.fields.iter().map(|field| field.name.as_str()).collect::<Vec<_>>(), ["static", "public"]);
    for decl in [first, second] {
        assert_eq!(decl.associated.len(), 1);
        assert_eq!(decl.associated[0].name, "Default");
        assert!(decl.associated[0].is_pub);
        assert!(decl.methods.is_empty());
    }
    // The public in-memory compiler deliberately excludes built-in derive expansion.
    // Verify ordinary identifiers independently; the filesystem CLI covers @Default.
    run(r#"
        class Flags { static: bool; public: int32; }
        public static const GlobalName: string = "xxx";
        public static var GlobalCount: int32 = 0;
        fn main() {
            const public = 3;
            var static = 2;
            static = static + public;
            const first = new Flags { static: true, public: 7 };
            Assert(first.static);
            AssertEq(first.public, 7);
            AssertEq(static, 5);
            AssertEq(GlobalName, "xxx");
            GlobalCount = public;
            AssertEq(GlobalCount, 3);
        }
    "#).unwrap();
}

#[test]
fn canonical_rule_diagnostics_keep_exact_source_tokens_without_reserving_identifiers() {
    let cases = [
        ("@test fn Probe(){} fn main(){}", "E_ANNOTATION_RENAMED", "test"),
        ("@App.bad fn Probe(){} fn main(){}", "E_ANNOTATION_CASE", "App.bad"),
        ("fn main(){ let old = 1; }", "E_LEGACY_BINDING", "old"),
        ("fn main(){ val old: int32 = 1; }", "E_LEGACY_BINDING", "old"),
        ("fn main(){ const value = 1; value = 2; }", "E_IMMUTABLE_BINDING", "value"),
        ("const Value: int32 = 1; fn main(){ Value = 2; }", "E_IMMUTABLE_BINDING", "Value"),
    ];
    for (source, code, token) in cases {
        let errors = build_sources("Main.wang", &[("Main.wang".into(), source.into())]).err().expect(source);
        let matched = errors.iter().filter(|d| d.code.as_deref() == Some(code)).collect::<Vec<_>>();
        assert_eq!(matched.len(), 1, "{source}: {errors:?}");
        let span = matched[0].span.expect("source token span");
        assert_eq!(&source[span.start as usize..span.end as usize], token, "{source}");
    }
    run("fn main(){var let=1;var val=2;let=let+1;val=val+1;AssertEq(let+val,5);}").unwrap();
    let src = "import \"Holder.wang\" as holder; fn main(){const a=new holder.Holder{Value:1};AssertEq(a.hidden(),1);}";
    let lib = "class Holder{Value:int32;fn hidden()->int32{return self.Value;}fn Read()->int32{return self.hidden();}}";
    let sources = vec![("Main.wang".into(),src.into()),("Holder.wang".into(),lib.into())];
    let errors=build_sources("Main.wang",&sources).err().unwrap();
    let matched=errors.iter().filter(|d|d.code.as_deref()==Some("E_PRIVATE_METHOD")).collect::<Vec<_>>();
    assert_eq!(matched.len(),1,"{errors:?}");
    let span=matched[0].span.unwrap();assert_eq!(&src[span.start as usize..span.end as usize],"a.hidden");
    let positive=src.replace("a.hidden()","a.Read()");
    assert!(build_sources("Main.wang",&[("Main.wang".into(),positive),("Holder.wang".into(),lib.into())]).is_ok());
}
