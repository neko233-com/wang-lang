use std::{collections::BTreeMap,fs,path::Path};
use sha2::{Digest,Sha256};
fn digest(b:impl AsRef<[u8]>)->String{format!("{:x}",Sha256::digest(b))}
fn read(p:&Path)->Result<Vec<u8>,String>{println!("cargo:rerun-if-changed={}",p.display());fs::read(p).map_err(|e|format!("{}: {e}",p.display()))}
fn manifest(bytes:&[u8])->Result<BTreeMap<String,String>,String>{let text=std::str::from_utf8(bytes).map_err(|_|"invalid GUI source manifest")?;let mut m=BTreeMap::new();for line in text.lines(){let (h,n)=line.split_once("  ").ok_or("invalid GUI source row")?;if h.len()!=64||!h.bytes().all(|b|b.is_ascii_hexdigit()&&!b.is_ascii_uppercase())||n.is_empty()||n=="."||n==".."||!n.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))||m.insert(n.to_owned(),h.to_owned()).is_some(){return Err("invalid GUI source member".into());}}Ok(m)}
pub fn validate(root:&Path)->Result<(),String>{
    // The unchanged ordinary runtime include graph is the shared exact base;
    // the GUI asset has a separate derived types TU and provider closure.
    super::apple_stock_asset::validate(root)?;
    let src=root.join("src");let assets=root.join("assets");let repo=root.parent().and_then(Path::parent).ok_or("GUI source root")?;
    let base=read(&assets.join("runtime-arm64-macos.sources"))?;let mut expected=manifest(&base)?;
    for n in ["GuiMetalProvider.m","GuiMetalProvider.h","GuiSurfaceRuntime.inc","gui_stock_abi.txt"]{expected.insert(n.to_owned(),digest(read(&src.join(n))?));}
    let sources=read(&assets.join("runtime-arm64-macos-gui.sources"))?;if manifest(&sources)?!=expected{return Err("stale or unexpected GUI source closure".into());}
    let asset=read(&assets.join("runtime-arm64-macos-gui.macho"))?;if asset.is_empty()||asset.len()>=2*1024*1024{return Err("GUI asset length".into());}
    let hash=digest(&asset);let expected_hash=read(&assets.join("runtime-arm64-macos-gui.sha256"))?;if std::str::from_utf8(&expected_hash).map_err(|_|"GUI asset SHA UTF8")?.trim()!=hash{return Err("GUI asset hash mismatch".into());}
    let notices=read(&assets.join("stock-apple-gui-NOTICES.txt"))?;let receipt=read(&assets.join("runtime-arm64-macos-gui.release.json"))?;
    let receipt=std::str::from_utf8(&receipt).map_err(|_|"GUI receipt UTF8")?;
    let renderer=digest(read(&repo.join("scripts/build-aot-apple-gui-stock.py"))?);let base_renderer=digest(read(&repo.join("scripts/build-aot-apple-stock.py"))?);
    for(k,v)in [("asset_sha256",hash),("notices_sha256",digest(notices)),("source_manifest_sha256",digest(sources)),("renderer_sha256",renderer),("base_renderer_sha256",base_renderer),("provider_abi_sha256",expected["gui_stock_abi.txt"].clone())]{let prefix=format!("  \"{k}\": ");let mut f=receipt.lines().filter_map(|line|line.strip_prefix(&prefix));let want=format!("\"{v}\",");if f.next()!=Some(want.as_str())||f.next().is_some(){return Err(format!("GUI receipt mismatch: {k}"));}}
    for(k,v)in [("layout","\"sparse-virtual-user-segments/1\","),("provider","\"offscreen-metal/2\","),("repeat_link_equal","true,"),("sdk_stubs_redistributed","false,"),("slots_bytes_each","16384,"),("virtual_slot_capacity_bytes_each","4194304,")]{let prefix=format!("  \"{k}\": ");let mut f=receipt.lines().filter_map(|line|line.strip_prefix(&prefix));if f.next()!=Some(v)||f.next().is_some(){return Err(format!("GUI receipt profile mismatch: {k}"));}}
    let imports="  \"system_imports\": [\n    \"/System/Library/Frameworks/Foundation.framework/Versions/C/Foundation\",\n    \"/System/Library/Frameworks/Metal.framework/Versions/A/Metal\",\n    \"/usr/lib/libSystem.B.dylib\",\n    \"/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation\",\n    \"/usr/lib/libobjc.A.dylib\"\n  ],";
    if receipt.matches(imports).count()!=1||receipt.matches("\"system_imports\":").count()!=1{return Err("GUI receipt system imports mismatch".into());}Ok(())
}

pub fn validate_window(root: &Path) -> Result<(), String> {
    super::apple_stock_asset::validate(root)?;
    let assets = root.join("assets");
    let mut expected = manifest(&read(&assets.join("runtime-arm64-macos.sources"))?)?;
    for name in ["GuiAppleWindowProvider.m", "GuiCpuWindowProvider.h",
                 "GuiCpuWindowRuntime.inc", "gui_cpu_window_abi.txt"] {
        expected.insert(name.to_owned(), digest(read(&root.join("src").join(name))?));
    }
    if manifest(&read(&assets.join("runtime-arm64-macos-window.sources"))?)? != expected {
        return Err("stale CPU window profile source closure".into());
    }
    let data = read(&assets.join("runtime-arm64-macos-window.macho"))?;
    let sha = read(&assets.join("runtime-arm64-macos-window.sha256"))?;
    if data.is_empty() || data.len() >= 2*1024*1024 ||
        sha != format!("{}\n", digest(data)).as_bytes() {
        return Err("invalid CPU window profile image".into());
    }
    Ok(())
}
