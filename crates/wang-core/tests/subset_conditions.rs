use std::path::Path;
use wang_core::{editor::Index, formatter::validate_syntax};

const INVALID: &[&str] = &[
    "if ready() {}",
    "if (a) {} else if b {}",
    "while flag {}",
    "if (a) || b {}",
    "if (a) {} else if (b) && c {}",
    "while (a) && (b) {}",
    "while (false {}",
];

#[test]
fn production_editor_and_formatter_require_the_same_envelope() {
    let path = Path::new("main.wang");
    let source = "fn f(flag: bool) { if ((flag)) {} else if (!flag) {} while (flag) { break; } }";
    validate_syntax(path, source).unwrap();
    let index = Index::new(source).unwrap();
    let uses: Vec<_> = source.match_indices("flag").map(|(p, _)| p).collect();
    assert_eq!(index.query(uses[3], None).unwrap().offsets, uses);
    for &header in INVALID {
        let input = format!("fn f() {{ {header} }}");
        assert!(Index::new(&input).is_err(), "{header}");
        assert!(validate_syntax(path, &input).is_err(), "{header}");
    }
}
