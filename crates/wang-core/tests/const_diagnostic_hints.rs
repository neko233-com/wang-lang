//! The checker must suggest usable declaration syntax, not retired `let`.
use wang_core::driver::build_sources;

#[test]
fn immutable_binding_diagnostics_use_const() {
    let cases = [
        (
            "E_BYTES_GROW_SITE",
            "fn f() { const b = Bytes.New(2); if (true) { const ok = Bytes.TryGrow(b, 5); } }",
        ),
        (
            "E_BYTES_GROW_SITE",
            "fn f() { const b = Bytes.New(2); var ok = Bytes.TryGrow(b, 5); }",
        ),
        (
            "E_TCP_SEND_WINDOW_SITE",
            "fn f(socket: int64) { const b = Bytes.New(2); if (true) { const sent = Net.TcpSendWindow(socket, b, 0, 1); } }",
        ),
        (
            "E_OPTION_RC_MUTABLE",
            "fn f(weak: Weak<int64>) { var v = weak.Upgrade(); }",
        ),
        (
            "E_PACKED_LIST_CONTEXT",
            "fn main() { var rows: PackedList<float32> = List.NewPackedFloat32(4); }",
        ),
        (
            "E_PACKED_READ_SCOPE",
            "fn main() { const rows: PackedList<float32> = List.NewPackedFloat32(4); var r: PackedRead<float32> = rows.ReadSpan(0, 4); }",
        ),
        (
            "E_PACKED_WRITE_SCOPE",
            "fn main() { const rows: PackedList<float32> = List.NewPackedFloat32(4); var r: PackedWrite<float32> = rows.WriteSpan(0, 4); }",
        ),
    ];
    for (code, source) in cases {
        let diagnostics = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect_err(source);
        let matching = diagnostics
            .iter()
            .filter(|d| d.code.as_deref() == Some(code))
            .collect::<Vec<_>>();
        assert!(matching.iter().any(|d| d.message.contains("const")),
            "{source}: {diagnostics:?}");
        for d in matching {
            assert!(!d.message.split(|c: char| !c.is_alphanumeric()).any(|word| word == "let"),
                "{source}: {}", d.message);
        }
    }
}
