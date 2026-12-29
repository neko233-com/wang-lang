//! Exact typed compiler-owned font AOT dispatcher allowlist. Not raw OS ABI.
use cranelift_codegen::ir::{types,Type};
use object::{Object,ObjectSymbol};
pub(super) const TABLE:&str=include_str!("font_stock_abi.txt");
pub(super) fn declarations()->impl Iterator<Item=(&'static str,usize)>{TABLE.lines().map(|line|{let mut f=line.split_ascii_whitespace();let name=f.next().expect("font ABI symbol");let arity=f.next().expect("font ABI arity").parse().expect("font ABI numeric arity");assert_eq!(f.next(),Some("i64"));assert_eq!(f.next(),Some("i64"));assert!(f.next().is_none());(name,arity)})}
pub(super) fn expected_arity(symbol:&str)->Option<usize>{declarations().find_map(|(s,n)|(s==symbol).then_some(n))}
pub(super) fn matches_physical(symbol:&str,params:&[Type],returns:&[Type])->bool{expected_arity(symbol)==Some(params.len())&&params.iter().all(|t|*t==types::I64)&&returns==[types::I64]}
pub(super) fn provider_imports(bytes:&[u8])->Result<bool,String>{
    let file=object::File::parse(bytes).map_err(|e|format!("font provider object: {e}"))?;let mut required=false;
    for sym in file.symbols().filter(|s|s.is_undefined()){
        let n=sym.name().map_err(|_|"invalid imported font symbol")?;let n=n.strip_prefix('_').unwrap_or(n);
        if n.starts_with("wang_font_") { if expected_arity(n).is_none(){return Err("unknown official font provider dispatcher".into());}required=true; }
        if n.starts_with("wg_font_")||n.starts_with("FT_")||n.starts_with("hb_") {return Err("raw font provider or engine symbol is not an admitted Wang import".into());}
    }Ok(required)
}
