//! Dormant exact V1 authority for fixed offscreen graphics. Not linked into
//! the current compiler, not a provider selector, and no WBC IDs allocated.
//! A caller must provide separately authenticated checked-source and object
//! provenance and must validate a distinct signed target asset before use.

pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Logical {
    I32,
    I64,
    Bytes,
    Bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Operation {
    pub name: &'static str,
    pub symbol: &'static str,
    pub args: &'static [Logical],
    // Result<success, string>; no general Result carrier change.
    pub success: Logical,
}

use Logical::*;
pub const OPERATIONS: &[Operation] = &[
    Operation { name: "Sys.GraphicsOpen", symbol: "wang_graphics_open", args: &[I32,I32,I32,I32], success: I64 },
    Operation { name: "Sys.GraphicsUpload", symbol: "wang_graphics_upload", args: &[I64,Bytes], success: I64 },
    Operation { name: "Sys.GraphicsSubmit", symbol: "wang_graphics_submit", args: &[I64,Bytes], success: Bool },
    Operation { name: "Sys.GraphicsReadback", symbol: "wang_graphics_readback", args: &[I64,I64,I64], success: Bytes },
    Operation { name: "Sys.GraphicsRetire", symbol: "wang_graphics_retire", args: &[I64,I64], success: Bool },
    Operation { name: "Sys.GraphicsClose", symbol: "wang_graphics_close", args: &[I64], success: Bool },
];

pub fn lookup(name: &str) -> Option<&'static Operation> {
    OPERATIONS.iter().find(|op| op.name == name)
}
pub fn symbol(symbol: &str) -> Option<&'static Operation> {
    OPERATIONS.iter().find(|op| op.symbol == symbol)
}

// Future emitter maps its real IR types into these lanes before declaring an
// import; this pure table does not validate actual IR by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Physical { I64, Other }
pub fn matches_physical(name: &str, args: &[Physical], returns: &[Physical]) -> bool {
    symbol(name).is_some_and(|op| args.len()==op.args.len()
        && args.iter().all(|lane| *lane==Physical::I64)
        && returns==[Physical::I64])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Import {
    Unrelated,
    Graphics(&'static Operation),
    Refused,
}

// Mach-O external symbols carry one leading underscore. Only the exact
// object-format spelling is admitted; alternate spellings are reserved
// rather than silently normalized. This is *classification*, not authority
// to link. In particular never use this on a provider asset as a substitute
// for its own independent signed import/export inventory validation.
pub fn classify_import(raw: &str, macho: bool) -> Import {
    let normalized = raw.trim_start_matches('_');
    let canonical = if macho {
        raw.strip_prefix('_')
    } else if raw.starts_with('_') {
        None
    } else {
        Some(raw)
    };
    if let Some(op) = canonical.and_then(symbol) {
        return Import::Graphics(op);
    }
    if normalized.starts_with("wang_graphics_")
        || normalized.starts_with("wg_graphics_")
        || normalized.starts_with("wg3_")
    {
        return Import::Refused;
    }
    Import::Unrelated
}

// A requirement is a closed planning outcome, not proof that an asset
// exists or can be selected. Future callers must collect all existing
// provider-family imports before calling; no early return from a legacy
// selector can waive this. No signed asset receipt or target support is
// invented by this module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Requirement {
    Unrelated,
    NeedsAppleArm64StockGraphicsV1,
    UnsupportedTarget,
    MixedProfile,
}

pub fn requirement(requested: bool, stock0: bool, target: &str, other_provider: bool) -> Requirement {
    if !requested {
        return Requirement::Unrelated;
    }
    if !stock0 || target != "aarch64-apple-darwin" {
        return Requirement::UnsupportedTarget;
    }
    if other_provider {
        return Requirement::MixedProfile;
    }
    Requirement::NeedsAppleArm64StockGraphicsV1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_graphics_authority_and_import_spelling() {
        let names = ["Open","Upload","Submit","Readback","Retire","Close"];
        let arities = [4,2,2,3,2,1];
        let successes = [I64,I64,Bool,Bytes,Bool,Bool];
        assert_eq!(OPERATIONS.len(), names.len());
        for (i, op) in OPERATIONS.iter().enumerate() {
            assert_eq!(op.name, format!("Sys.Graphics{}", names[i]));
            assert_eq!(op.symbol, format!("wang_graphics_{}", names[i].to_ascii_lowercase()));
            assert_eq!(op.args.len(), arities[i]);
            assert_eq!(op.success, successes[i]);
            assert_eq!(lookup(op.name), Some(op));
            assert_eq!(symbol(op.symbol), Some(op));
            let good=vec![Physical::I64; op.args.len()];
            assert!(matches_physical(op.symbol,&good,&[Physical::I64]));
            assert!(!matches_physical(op.symbol,&good[..good.len()-1],&[Physical::I64]));
            let mut bad=good.clone();bad[0]=Physical::Other;
            assert!(!matches_physical(op.symbol,&bad,&[Physical::I64]));
            assert!(!matches_physical(op.symbol,&good,&[Physical::Other]));
            assert!(!matches_physical(op.symbol,&good,&[Physical::I64,Physical::I64]));
            assert_eq!(classify_import(op.symbol,false), Import::Graphics(op));
            assert_eq!(classify_import(&format!("_{}",op.symbol),true), Import::Graphics(op));
            assert_eq!(classify_import(op.symbol,true), Import::Refused);
            assert_eq!(classify_import(&format!("_{}",op.symbol),false), Import::Refused);
        }
        assert_eq!(OPERATIONS[0].args, &[I32,I32,I32,I32]);
        assert_eq!(OPERATIONS[1].args, &[I64,Bytes]);
        assert_eq!(OPERATIONS[2].args, &[I64,Bytes]);
        assert_eq!(OPERATIONS[3].args, &[I64,I64,I64]);
        assert_eq!(OPERATIONS[4].args, &[I64,I64]);
        assert_eq!(OPERATIONS[5].args, &[I64]);
        for raw in ["wang_graphics_unknown","_wang_graphics_unknown","wg_graphics_open",
                    "_wg_graphics_open","wg3_parse_frame","_wg3_parse_frame",
                    "__wang_graphics_open","__wg3_parse_frame","___wg_graphics_open"] {
            assert_eq!(classify_import(raw,true), Import::Refused);
            assert_eq!(classify_import(raw,false), Import::Refused);
        }
        assert!(lookup("Sys.GraphicsUnknown").is_none());
        assert!(lookup("Sys.graphicsOpen").is_none());
        assert_eq!(classify_import("_wang_gui_surface_open",true), Import::Unrelated);
    }

    #[test]
    fn planning_is_not_asset_authority() {
        use Requirement::*;
        assert_eq!(requirement(false,false,"",true), Unrelated);
        assert_eq!(requirement(true,true,"aarch64-apple-darwin",false), NeedsAppleArm64StockGraphicsV1);
        assert_eq!(requirement(true,true,"aarch64-apple-darwin",true), MixedProfile);
        assert_eq!(requirement(true,false,"aarch64-apple-darwin",false), UnsupportedTarget);
        for target in ["x86_64-apple-darwin","aarch64-pc-windows-msvc",
                       "x86_64-pc-windows-msvc","aarch64-unknown-linux-musl",
                       "x86_64-unknown-linux-musl","wasm32-unknown-unknown"] {
            assert_eq!(requirement(true,true,target,false), UnsupportedTarget);
        }
    }
}
