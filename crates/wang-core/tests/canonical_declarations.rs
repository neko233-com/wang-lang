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
