use wang_core::{
    checker::Res,
    driver::build_sources,
    ir::PayloadLane,
    types::{IntTy, Type, UIntTy},
    BufferHost, Vm,
};

const MAIN: &str = include_str!("../../../tests/b05-typed-payload-lanes.test.wang");
const SENSOR: &str = include_str!("../../../tests/fixtures/b05-typed-payload-lanes/sensor.wang");
const PHYSICS: &str = include_str!("../../../tests/fixtures/b05-typed-payload-lanes/physics.wang");
const EXPECTED: &str = "-1\n0\n1\n0\n2147483648\n4294967295\n-2147483648\n0\n123123\n";

#[test]
fn existing_checked_calls_and_matches_use_one_closed_typed_named_case() {
    let program = build_sources("main.wang", &[
        ("main.wang".into(), MAIN.into()),
        ("fixtures/b05-typed-payload-lanes/sensor.wang".into(), SENSOR.into()),
        ("fixtures/b05-typed-payload-lanes/physics.wang".into(), PHYSICS.into()),
    ]).unwrap();
    let owner = program.modules[program.entry].aliases["state"];
    assert_eq!(program.modules[program.entry].aliases["also"], owner);
    let mut constructed = [false; 4];
    let mut matched = [false; 4];
    for res in &program.resolutions {
        let (case, track) = match res {
            Res::PayloadConstructor(case) => (case, &mut constructed),
            Res::PayloadPattern { case, .. } => (case, &mut matched),
            _ => continue,
        };
        assert_eq!(case.owner_module(), owner);
        let (index, ty) = match case.lane() {
            PayloadLane::Unit => (Some(0), None),
            PayloadLane::Bool => (Some(1), Some(Type::Bool)),
            PayloadLane::Int32 => (Some(2), Some(Type::Int(IntTy::I32))),
            PayloadLane::UInt32 => (Some(3), Some(Type::UInt(UIntTy::U32))),
            other => (None, other.ty()),
        };
        assert_eq!(case.lane().ty(), ty);
        if let Some(index) = index {
            track[index] = true;
        }
    }
    assert_eq!(constructed, [true; 4]);
    assert_eq!(matched, [true; 4]);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, EXPECTED);
}

fn rejects(source: String, code: Option<&str>, text: &str) {
    let diagnostics = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap_err();
    assert!(diagnostics.iter().any(|d| code.is_none_or(|expected| d.code.as_deref() == Some(expected))
        && d.message.contains(text)), "{source}\n{diagnostics:?}");
}

#[test]
fn constructors_require_exact_typed_values_and_checked_literal_ranges() {
    for (body, diagnostic, text) in [
        ("const v = Contact.OnGround(0);", Some("E_PAYLOAD_ENUM_VALUE"), "exact bool"),
        ("const v = Contact.OnGround(1);", Some("E_PAYLOAD_ENUM_VALUE"), "exact bool"),
        ("const v = Contact.OnGround();", Some("E_PAYLOAD_ENUM_CASE"), "wrong number"),
        ("const v = Contact.Pending(false);", Some("E_PAYLOAD_ENUM_CASE"), "wrong number"),
        ("const v = Contact.LayerMask(true);", Some("E_PAYLOAD_ENUM_VALUE"), "exact uint32"),
        ("const mask: int32 = 7; const v = Contact.LayerMask(mask);", Some("E_PAYLOAD_ENUM_VALUE"), "exact uint32"),
        ("const mask: uint16 = 7; const v = Contact.LayerMask(mask);", Some("E_PAYLOAD_ENUM_VALUE"), "exact uint32"),
        ("const mask: uint64 = 7; const v = Contact.LayerMask(mask);", Some("E_PAYLOAD_ENUM_VALUE"), "exact uint32"),
        ("const v = Contact.LayerMask(-1);", None, "does not fit"),
        ("const v = Contact.LayerMask(4294967296);", None, "does not fit"),
        ("const v = Contact.Correction(2147483648);", None, "does not fit"),
    ] {
        rejects(format!("{SENSOR}\nfn main() {{ {body} }}"), diagnostic, text);
    }
}

#[test]
fn new_lanes_do_not_relax_declarations_nominal_matching_or_unguarded_coverage() {
    for decl in [
        "enum Wider { Pending(), Sample(uint64) }",
        "enum WideFloat { Pending(), Sample(float64) }",
        "enum Textual { Pending(), Sample(string) }",
        "enum Nested { Pending(), Sample(Option<bool>) }",
        "enum NoPayload { Left(), Right() }",
    ] {
        rejects(format!("{decl}\nfn main() {{}}"), Some("E_PAYLOAD_ENUM_DECL"), "named");
    }
    rejects(
        "enum Mixed { Pending = 2, Sample(bool) }\nfn main() {}".into(),
        Some("E_PAYLOAD_ENUM_DECL"),
        "integral enum values are unsupported",
    );
    // Every case may carry a value. Without a unit case, both patterns are
    // still required to cover the two different payload lanes.
    let all_payload = "enum NoUnit { Left(bool), Right(uint32) } fn main() { \
        const value = NoUnit.Left(true); \
        const result = match (value) { NoUnit.Left(flag) => flag, NoUnit.Right(_) => false }; \
        Assert(result); }";
    build_sources("main.wang", &[("main.wang".into(), all_payload.into())]).unwrap();
    rejects(
        all_payload.replace(", NoUnit.Right(_) => false", ""),
        Some("E_MATCH_MISSING"),
        "NoUnit.Right",
    );
    for (body, code, text) in [
        ("const v = match (Contact.OnGround(false)) { Other.OnGround(flag) => 0, _ => 1 };",
            "E_PAYLOAD_ENUM_PATTERN", "exact enum"),
        ("const v = match (Contact.OnGround(false)) { Contact.OnGround(false) => 0, _ => 1 };",
            "E_PAYLOAD_ENUM_PATTERN", "one payload binding"),
        ("const v = match (Contact.OnGround(false)) { Contact.Pending() => 0, Contact.OnGround(g) if (g) => 1, Contact.LayerMask(_) => 2, Contact.Correction(_) => 3 };",
            "E_MATCH_MISSING", "Contact.OnGround"),
    ] {
        rejects(format!("{SENSOR}\nenum Other {{ Pending(), OnGround(bool), LayerMask(uint32), Correction(int32) }}\nfn main() {{ {body} }}"),
            Some(code), text);
    }
}
