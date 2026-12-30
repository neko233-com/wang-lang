//! Compiler-owned Windows x64 TLS/H2/H3/QUIC+Ed profile; no host linking.
use super::win_ed_stock::{self, Profile};
const TEMPLATE: &[u8]=include_bytes!("../assets/runtime-x64-windows-secure.exe");
const SHA: &str=include_str!("../assets/runtime-x64-windows-secure.sha256");
const EXPORTS: &str=include_str!("WinSecureExports.txt");
const IMPORTS: &str=include_str!("WinSecureImports.txt");
const NOTICES: &[u8]=include_bytes!("../assets/stock-windows-secure-NOTICES.txt");
pub(super) fn source_builtin(name:&str)->bool {
    matches!(name,"Net.TlsClientConfig"|"Net.TlsServerConfig"|"Net.TlsOpenClient"|"Net.TlsOpenServer"|"Net.TlsCloseConfig"|"Net.TlsStatus"|"Net.TlsFeed"|"Net.TlsDrain"|"Net.TlsWrite"|"Net.TlsRead"|"Net.TlsCloseNotify"|"Net.TlsTransportEof"|"Net.TlsCloseSession"|"Net.TlsRawClientConfig"|"Net.TlsH2ClientConfig"|"Net.TlsH2ServerConfig"|"Net.H2OpenForHttps") || super::h2_link::operation(name).is_some() || super::h3_link::operation(name).is_some()
}
pub(super) fn colocated_runtime_import(name:&str)->bool {
    win_ed_stock::colocated_runtime_import(name) || EXPORTS.lines().any(|s|s==name)
}
pub(super) fn requested(bytes:&[u8])->Result<bool,String>{
    let set=win_ed_stock::secure_official_set(bytes)?;
    if !set.iter().any(|n|n!="wang_crypto_verify_ed25519"){return Ok(false);}
    if super::gui_stock_abi::provider_imports(bytes)?||super::msi_stock_abi::provider_imports(bytes)?||super::font_stock_abi::provider_imports(bytes)? {
        return Err("combined Windows secure with GUI/MSI/font profile is not bundled; no fallback".into());
    }
    Ok(true)
}
fn profile<'a>(template:&'a [u8],sha:&'a str)->Profile<'a>{Profile{template,sha,exports:EXPORTS,imports:IMPORTS,notices:NOTICES,capacity:4*1024*1024,seed:4096,scalable:true}}
pub(super) fn prepare(bytes:&[u8])->Result<Vec<u8>,String>{
    if !requested(bytes)? {return Err("missing typed Windows secure import".into());}
    win_ed_stock::prepare_profile(profile(TEMPLATE,SHA),bytes).map_err(|e|e.replace("stock Windows Ed25519 PE:","stock Windows secure PE:"))
}
#[cfg(test)] mod tests {
    use super::*;use sha2::{Digest,Sha256};
    #[test] fn win_secure_actual_coff_and_strict_import_refusal(){
        assert!(crate::linker::WIN_SECURE_STOCK_VALIDATION_ERROR.is_none(),"{:?}",crate::linker::WIN_SECURE_STOCK_VALIDATION_ERROR);
        let source="fn main(){Io.Println(Net.TlsStatus(0 as int64));Io.Println(Net.H2Status(0 as int64));Io.Println(Net.H3Status(0 as int64));Io.Println(Net.TlsRawClientConfig(Bytes.New(1)));Io.Println(Net.TlsH2ClientConfig(Bytes.New(1)));Io.Println(Net.H2OpenForHttps(false));Io.Println(Net.H2NextEventWithEnd(0 as int64,Bytes.New(1),0,1));Io.Println(Net.H3BeginDrain(0 as int64));const r=Crypto.VerifyEd25519(Bytes.New(32),Bytes.New(0),Bytes.New(64));Assert(Result.IsOk(r));}";
        let b=crate::tests::in_memory_build(source);let mut c=crate::AotCompiler::new(&b,false,Some("x86_64-pc-windows-msvc"), Vec::new(),false).unwrap();c.stock_no_external_ffi=true;let obj=c.compile().unwrap().0;
        assert_eq!(win_ed_stock::secure_official_set(&obj).unwrap().len(),9); let image=prepare(&obj).unwrap();assert_eq!(image,prepare(&obj).unwrap());assert!(image.windows(NOTICES.len()).any(|w|w==NOTICES));
        let mut unknown=obj.clone();let name=b"wang_tls_op\0";let at=unknown.windows(name.len()).position(|w|w==name).unwrap();unknown[at..at+name.len()].copy_from_slice(b"wang_tls_no\0");assert!(requested(&unknown).is_err());
        // Reinstate one redundant descriptor using the original unused 20-byte tail.
        // Hash the forged template deliberately so the independent strict PE parser,
        // not the digest guard, rejects duplicate imports before any Wang output.
        let mut forged=TEMPLATE.to_vec();let u32at=|b:&[u8],p:usize|u32::from_le_bytes(b[p..p+4].try_into().unwrap()) as usize;
        let pe=u32at(&forged,0x3c);let opt=pe+24;let r=u32at(&forged,opt+120);let n=u32at(&forged,opt+124);assert_eq!(n,380);
        let cnt=u16::from_le_bytes(forged[pe+6..pe+8].try_into().unwrap()) as usize;let mut at=None;
        for i in 0..cnt{let q=opt+240+i*40;let va=u32at(&forged,q+12);let len=u32at(&forged,q+16);let raw=u32at(&forged,q+20);if va<=r && r+n+20<=va+len {at=Some(raw+r-va);}}
        let at=at.unwrap();assert!(forged[at+n..at+n+20].iter().all(|&x|x==0));let again=forged[at+40..at+60].to_vec();forged.copy_within(at+60..at+n,at+80);forged[at+60..at+80].copy_from_slice(&again);forged[opt+124..opt+128].copy_from_slice(&(400u32).to_le_bytes());let digest=format!("{:x}",Sha256::digest(&forged));assert!(win_ed_stock::prepare_profile(profile(&forged,&digest),&obj).unwrap_err().contains("duplicate import"));
    }
}
