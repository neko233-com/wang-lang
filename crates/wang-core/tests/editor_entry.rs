use wang_core::{driver::build_sources, BufferHost, Vm};

const HOST: &str = r#"
@Editor.Host
pub fn Open()->Request{return new Request{total:0};}
pub class Request {
    total:int32;
    pub fn Declare(owner:string,buttons:bool){
        AssertEq(owner,"Level");Assert(buttons);self.total+=1;
    }
    pub fn Method(owner:string,name:string,id:string){
        AssertEq(owner,"Level");AssertEq(name,"Reset");AssertEq(id,"reset");self.total+=1;
    }
    pub fn Hooks(){self.total+=1;}
    pub fn Active(owner:string)->bool{return owner=="Level";}
    pub fn Read(owner:string,key:string)->string{if(key=="amount"){return "42";}return "true";}
    pub fn Matches(id:string)->bool{return id=="reset";}
    pub fn Edited(owner:string,key:string)->bool{return false;}
    pub fn Change(key:string,value:string){AssertEq(key,"amount");AssertEq(value,"9");self.total+=1;}
    pub fn Finish(owner:string){self.total+=1;}
    pub fn Predicate(owner:string,name:string,flag:bool){AssertEq(name,"Visible");Assert(flag);self.total+=1;}
    pub fn Trigger(name:string,id:string)->bool{return id=="check";}
}
"#;

const FORM: &str = r#"
@Editor.Inspector("level")
class Level {
    enabled:bool;
    @Editor.ShowIf(Level.Visible) @Editor.OnValueChanged(Level.Recalculate)
    amount:int32;
    fn Visible()->bool{return self.enabled && self.amount==9;}
    fn Recalculate(){self.amount=33;}
    @Editor.Button("Reset",id="reset")
    fn Reset(r:app.Request){AssertEq(self.amount,42);self.amount=9;}
}
@Editor.Toolbar("Check", id="check")
fn Verify(r:app.Request){AssertEq(r.total,6);Io.Println("bound");}
"#;

fn run(program: &str) -> Result<String, String> {
    run_with(program, HOST, "")
}

fn sources(program: &str, host: &str, other: &str) -> [(String, String); 3] {
    [
        (
            "main.wang".to_string(),
            format!("import \"api.wang\" as app;\n{program}"),
        ),
        ("api.wang".to_string(), host.to_string()),
        ("controls.wang".to_string(), other.to_string()),
    ]
}

fn entry_error(program: &str, host: &str, other: &str) -> wang_core::Diagnostic {
    let errors = build_sources("main.wang", &sources(program, host, other))
        .err()
        .unwrap_or_else(|| panic!("unexpectedly accepted {program}\n{host}\n{other}"));
    errors
        .iter()
        .find(|d| d.code.as_deref() == Some("E_EDITOR_ENTRY"))
        .unwrap_or_else(|| panic!("unexpected diagnostics: {errors:?}"))
        .clone()
}

fn run_with(program: &str, host: &str, other: &str) -> Result<String, String> {
    let p = build_sources("main.wang", &sources(program, host, other)).map_err(|errors| {
        errors
            .iter()
            .map(|e| format!("{:?} {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let mut vm = Vm::new(BufferHost::default());
    vm.load(p, false).unwrap();
    vm.run()
        .map_err(|diagnostics| format!("unexpected execution: {}", diagnostics[0].message))?;
    Ok(vm.host().take_out())
}

#[test]
fn misplaced_bindings_are_rejected_on_their_own_span_in_both_modules() {
    for decl in [
        "pub class Tool { @Editor.Button pub fn Run(){} }",
        "pub class Tool { @Editor.Toolbar pub fn Run(){} }",
        "pub class Tool { @Editor.Inspect value:int32; }",
        "@Editor.Inspector pub fn Run(){}",
        "@Editor.Toolbar pub class Tool { value:int32; }",
        "@Editor.Button const label:string=\"test\";",
        "@Editor.Inspector enum Mode { Off = 0 }",
        "enum Mode { @Editor.Preview(\".off\") Off = 0 }",
        "@Editor.ProjectSettings interface Tool { fn Run(); }",
        "interface Tool { @Editor.Button fn Run(); }",
    ] {
        for (program, other, path) in [
            (decl, "", "main.wang"),
            (
                "import \"controls.wang\" as controls;",
                decl,
                "controls.wang",
            ),
        ] {
            let issue = entry_error(program, HOST, other);
            let file = issue.file.unwrap();
            assert!(file.path.ends_with(path));
            assert_eq!(
                issue.span.unwrap().start as usize,
                file.text.find("@Editor.").unwrap()
            );
        }
    }
}

#[test]
fn qualified_form_callbacks_cannot_resolve_to_an_import_instead_of_the_receiver() {
    let import = "import \"controls.wang\" as Level;";
    let other = "pub fn Reset(){} pub fn Ready()->bool{return true;}";
    for binding in [
        "@Editor.Button(onClick=Level.Reset) fn Apply(){}",
        "@Editor.OnValueChanged(nameof(Level.Reset)) amount:int32;",
        "@Editor.ShowIf(Level.Ready) amount:int32;",
    ] {
        let program = format!(
            "{import} @Editor.Inspector class Level {{
            fn Reset(){{}} fn Ready()->bool{{return true;}} {binding} }}"
        );
        let issue = entry_error(&program, HOST, other);
        assert!(issue.message.contains("import alias"), "{}", issue.message);
        let short = program.replace("Level.", "");
        build_sources("main.wang", &sources(&short, HOST, other)).unwrap();
    }
}

#[test]
fn sdk_factory_cannot_be_selected_twice_or_reused_as_a_handler() {
    let factory = "@Editor.Host pub fn Extra()->int32{return 1;}";
    let issue = entry_error(factory, HOST, "");
    assert!(issue.message.contains("@Editor.Host"));
    assert!(issue.file.unwrap().path.ends_with("main.wang"));
    for host in [
        HOST.replace("@Editor.Host", "@Editor.Host\n@Editor.Toolbar(id=\"check\")"),
        HOST.replace("@Editor.Host", "@Editor.Preview(\".tool\")\n@Editor.Host"),
        format!("{HOST}\n@Editor.Button(id=\"check\",onClick=Open) pub fn Wrong(){{}}"),
        format!("{HOST}\n@Editor.Inspector pub class Panel {{ @Editor.OnValueChanged(Open) amount:int32; }}"),
    ] {
        let issue = entry_error("", &host, "");
        assert!(issue.message.contains("@Editor.Host"), "{}", issue.message);
    }
}

#[test]
fn duplicate_roles_report_both_locations_even_in_direct_imports() {
    let other = "// 测试 🐾\n@Editor.Toolbar\n@Editor.Button pub fn Run(){}";
    let issue = entry_error("import \"controls.wang\" as controls;", HOST, other);
    assert_eq!(
        issue.span.unwrap().start as usize,
        other.find("@Editor.Button").unwrap()
    );
    assert!(issue.message.contains("@Editor.Button") && issue.message.contains("@Editor.Toolbar"));
    assert!(issue
        .notes
        .iter()
        .any(|note| note.contains("controls.wang:2:1")));
}

#[test]
fn direct_dependencies_preserve_opaque_metadata_and_custom_sdk_options() {
    let other = r#"
        @Button("vendor") pub fn ThirdParty(){}
        @Inspector pub class Ordinary {
            @Range(0, 3) amount:int32;
            @Button pub fn Change(){}
        }
        @Editor.Toolbar("Run", id="check", vendorOption=true)
        pub fn Run(){ Io.Println("custom"); }
    "#;
    assert_eq!(
        run_with("import \"controls.wang\" as c;", HOST, other)
            .unwrap()
            .trim(),
        "custom"
    );
}

#[test]
fn synthesized_entry_uses_checked_calls_and_marshals_only_deltas() {
    assert_eq!(run(FORM).unwrap().trim(), "bound");
}

#[test]
fn legacy_bootstraps_and_ambiguous_bindings_are_rejected() {
    for source in [
        "fn main(){}",
        "@Inspector class Old { value:int32; }",
        "@Editor.Button(id=\"bad id\") fn Broken(){}",
        "@Editor.Button(id=\"same\") fn First(){} @Editor.Toolbar(id=\"same\") fn Second(){}",
        "@Editor.Inspector class Mixed { @Range(0,9) value:int32; }",
        "@Editor.Inspector class Mixed { @Editor.ShowIf(\"Gone\") value:int32; }",
        "@Editor.Inspector class Mixed { @Editor.Button fn Missing(a:int32,b:int32){} }",
    ] {
        let e = run(source).expect_err(source);
        assert!(
            e.contains("E_EDITOR_") || e.contains("E_ANNOTATION_CALLBACK"),
            "{source}\n{e}"
        );
    }
}

#[test]
fn public_controls_in_direct_imports_use_their_own_module() {
    let other = format!(
        "import \"api.wang\" as app;\n{}",
        FORM.replace("class Level", "pub class Level")
            .replace("fn ", "pub fn ")
    );
    let file = r#"import "controls.wang" as controls;"#;
    assert_eq!(run_with(file, HOST, &other).unwrap().trim(), "bound");
    for private in [
        other
            .replace("pub class Level", "class level")
            .replace("Level.", "level."),
        other.replace("pub fn Reset", "fn reset"),
    ] {
        assert!(run_with(file, HOST, &private)
            .unwrap_err()
            .contains("E_EDITOR_ENTRY"));
    }
}

#[test]
fn generated_ids_follow_names_across_reorder_and_label_changes() {
    let host = HOST.replace(
        "return id==\"check\";",
        "Io.Println(name+\"=\"+id);return false;",
    );
    let first = run_with(
        "@Editor.Button(\"A\") fn First(){} @Editor.Toolbar fn Second(){}",
        &host,
        "",
    )
    .unwrap();
    let second = run_with(
        "@Editor.Toolbar fn Second(){} @Editor.Button(\"B\") fn First(){}",
        &host,
        "",
    )
    .unwrap();
    assert_eq!(first.lines().count(), 2);
    assert_eq!(
        first.lines().collect::<Vec<_>>(),
        second.lines().rev().collect::<Vec<_>>()
    );
    assert!(first
        .lines()
        .all(|line| line.split_once('=').unwrap().1.len() == 17));
}

#[test]
fn edited_fields_and_button_dispatch_use_the_selected_target() {
    let host = HOST
        .replace("return id==\"reset\";", "return false;")
        .replace(
            "key:string)->bool{return false;",
            "key:string)->bool{return key==\"amount\";",
        )
        .replace("\"9\"", "\"33\"");
    assert_eq!(
        run_with(&FORM.replace("amount==9", "amount==33"), &host, "")
            .unwrap()
            .trim(),
        "bound"
    );
    let bound = FORM
        .replace("id=\"reset\"", "id=\"reset\",onClick=Level.Restore")
        .replace(
            "fn Reset(r:app.Request)",
            "fn Reset(){Panic(\"wrong handler\");} fn Restore(r:app.Request)",
        );
    assert_eq!(run(&bound).unwrap().trim(), "bound");
}

#[test]
fn reject_ambiguous_host_and_unaddressable_function_names() {
    let import = r#"import "controls.wang" as c;"#;
    for (source, other) in [
        ("", HOST),
        ("@Editor.Button fn Shared(){}", "pub fn Shared(){}"),
        (
            "class Level {}",
            "@Editor.Inspector pub class Level { enabled:bool; }",
        ),
    ] {
        let file = format!("{import}\n{source}");
        assert!(run_with(&file, HOST, other)
            .expect_err(&file)
            .contains("E_EDITOR_ENTRY"));
    }
}

#[test]
fn reject_unsupported_member_placement_and_obsolete_callback_slots() {
    let mut accepted = vec![];
    for item in [
        "@Editor.Button(onClick=\"Action\") fn Entry(){}",
        "@Editor.Toolbar(onClick=\"Action\") fn Entry(){}",
        "@Editor.Button(callback=Action) fn Entry(){}",
        "@Editor.Toolbar(id=\"be_evaluate\") fn Entry(){}",
        "@Editor.ShowIf(value=true) @Editor.Button fn Entry(){}",
        "@Editor.Inspector class Entry { @Editor.HideIf(true) a:int32; }",
        "@Editor.Inspector class Entry { @Editor.DisableIf(true) a:int32; }",
        "@Editor.Inspector class Entry { @Editor.Button a:int32; }",
        "@Editor.Inspector class Entry { @Editor.ShowIf(condition=true) a:int32; }",
        "@Editor.Inspector class Entry { @Editor.OnValueChanged(Action,Action) a:int32; }",
        "@Editor.Inspector class Entry { @Editor.OnValueChanged(Action) @Editor.HideInInspector a:int32; }",
        "@Editor.Button class Entry { a:int32; }",
        "class Entry { @Button fn Old() {} }",
        "@Editor.Inspector class Entry { x:int32; @Editor.Button fn Run(){} } fn ParseI32(s:string)->int32{return 4;}",
        "@Editor.Inspector class Entry { x:int32; @Editor.Button fn Run(){} } fn ToString(s:int32)->string{return \"a\";}",
        "@Editor.Inspector class Entry { a:List<int32>; }",
        "@Editor.Inspector class Entry { @Editor.Toolbar(onClick=Action) fn Run(){} }",
        "@Editor.Inspector class Entry { @Editor.Preview(\".aa\") fn Run(){} }",
        "@Editor.Inspector class Entry { @Editor.ShowIf(nameof(Other.visible)) visible:bool; } class Other {visible:bool;}",
    ] {
        let source=format!("{item}\nfn Action(){{}}");
        match run(&source) {
            Err(e) if e.contains("E_EDITOR_ENTRY") || e.contains("E_ANNOTATION_CALLBACK") => (),
            other=>accepted.push((item,other)),
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn alias_scalars_and_hidden_collections_use_the_declared_width() {
    let source = FORM
        .replace(
            "amount:int32;",
            "amount:int; scale:float; @Editor.HideInInspector cache:List<int32>;",
        )
        .replace("self.amount,42", "self.amount,4294967297");
    let host = HOST
        .replace("return \"42\";", "return \"4294967297\";")
        .replace(
            "return \"true\";",
            "if(key==\"scale\"){return \"1.25\";} return \"true\";",
        );
    assert_eq!(run_with(&source, &host, "").unwrap().trim(), "bound");
}
