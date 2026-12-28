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
