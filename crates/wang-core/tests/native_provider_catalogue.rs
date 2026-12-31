use wang_core::native_provider::{lookup, Family, OPERATIONS, VERSION};
#[test]
fn catalogue_is_closed_unique_and_target_specific() {
    assert_eq!(VERSION, 2); assert_eq!(OPERATIONS.len(), 30);
    for (i, a) in OPERATIONS.iter().enumerate() {
        assert_eq!(lookup(a.name), Some(a));
        assert!(OPERATIONS[..i].iter().all(|b| b.name != a.name && b.wbc_id != a.wbc_id && b.symbol != a.symbol));
        assert!(!a.family.supports(false, true, true));
        assert!(!a.family.supports(true, false, false));
        assert!(a.family.supports(true, true, false));
        assert_eq!(a.family.supports(true, false, true), !matches!(a.family, Family::Font | Family::AudioOutputCapability));
    }
    assert!(lookup("Sys.AudioOpen").is_none()); assert!(lookup("Sys.GuiSurfaceOpenExtra").is_none());
}
#[test]
fn exact_existing_stock_abi_tables() {
    for (family, table) in [(Family::Surface, include_str!("../../wang-aot/src/gui_stock_abi.txt")), (Family::Window, include_str!("../../wang-aot/src/gui_cpu_window_abi.txt")), (Family::Font, include_str!("../../wang-aot/src/font_stock_abi.txt")), (Family::AudioOutputCapability, include_str!("../../wang-aot/src/audio_output_capability_abi.txt"))] {
        let rows: Vec<_> = table.lines().collect();
        let ops: Vec<_> = OPERATIONS.iter().filter(|o| o.family == family).collect();
        assert_eq!(rows.len(), ops.len());
        for op in ops { assert_eq!(rows.iter().filter(|r| **r == format!("{} {} i64 i64", op.symbol, op.args.len())).count(), 1); }
    }
    assert_eq!(lookup("Sys.FontFaceShapeAtSize").unwrap().wbc_id, 932);
    assert_eq!(lookup("Sys.GuiCpuWindowReadbackTile").unwrap().wbc_id, 941);
    assert_eq!(lookup("Sys.AudioOutputDefaultAvailability").unwrap().wbc_id, 946);
    assert!(lookup("Sys.AudioOutputDefaultAvailabilityExtra").is_none());
}
