//! One exact typed Windows MSI authoring dispatcher, never raw MSI SQL or OS ABI.
use cranelift_codegen::ir::{types,Type};
use object::{Object,ObjectSymbol};
pub(super) fn expected_arity(symbol:&str)->Option<usize>{(symbol=="wang_msi_authoring_database").then_some(2)}
pub(super) fn matches_physical(symbol:&str,params:&[Type],returns:&[Type])->bool{expected_arity(symbol)==Some(params.len())&&params==[types::I64;2]&&returns==[types::I64]}
pub(super) fn provider_imports(bytes:&[u8])->Result<bool,String>{
    let file=object::File::parse(bytes).map_err(|e|format!("MSI provider object: {e}"))?;let mut required=false;
    for sym in file.symbols().filter(|s|s.is_undefined()){
        let n=sym.name().map_err(|_|"invalid imported MSI symbol")?;if n.starts_with("__imp_Msi"){return Err("raw MSI import is not admitted".into());}let n=n.strip_prefix('_').unwrap_or(n);
        if n.starts_with("wang_msi_"){if expected_arity(n).is_none(){return Err("unknown official MSI provider dispatcher".into());}required=true;}
        if n.starts_with("wmsi_")||n.starts_with("Msi")||n.starts_with("__imp_Msi"){return Err("raw MSI provider or OS symbol is not an admitted Wang import".into());}
    }Ok(required)
}
