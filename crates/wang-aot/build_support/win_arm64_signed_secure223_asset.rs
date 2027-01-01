//! Private exact SECURE223 preimage gate. No provider permit before actual
//! archive, PE, metadata, import, reproducibility and notice custody.
use sha2::{Digest,Sha256};
use std::{fs,path::Path};
const SOURCES:&[(&str,usize,&str)]=&[
    ("crates/wang-aot/src/crypto_runtime.inc",1544,"5ef276889e652dee9faf65d26d9d37a4dcb21a925cb8b3d87655a2d2b609ee06"),
    ("crates/wang-aot/src/h2_runtime.inc",5001,"8df42cfcabdfda9cfbb41932754bc8e46cff149a3704f3f81d4e2d583671f127"),
    ("crates/wang-aot/src/h3_runtime.inc",3854,"778f711d25a8ba7f54ddec893861c217bebb4b21a894549a084b16fee811e3e9"),
    ("crates/wang-aot/src/secure_stock_abi.txt",241,"be2cf2edbde1b813b0d84f0db4b1c95ceb62f4d094a8f8e040f41b9dd79810ad"),
    ("crates/wang-aot/src/tls_runtime.inc",4993,"2488fff9c3f51599bb4bc7f33a63f0a9c9fb75c6850c978c57603c60c5fc1f39"),
    ("crates/wang-aot/src/win_arm64_secure_exports.txt",3681,"1af5f4a7b2958bf34b4d764ed2be4a1b0dcacc4982301ab4d853c12add91460e"),
    ("crates/wang-aot/src/win_arm64_secure_imports.txt",6004,"fd93478e0a163bf98a8c8fb3a6f08fa9896b8b9431e8da9f6e096f2b5ad25fb3"),
    ("crates/wang-aot/src/win_arm64_secure_map.inc",5005,"7d4da3a5430727f28a44ee07aa052b24790f4af89c337ae50f99533c9ead13e5"),
    ("crates/wang-aot/src/win_arm64_secure_slots.S",710,"6a775db34ecfb806cda99d7793e94c1eb6796d9f2d6f053865f044014327a84c"),
    ("crates/wang-h2-runtime/Cargo.lock",4137,"dcf58e7e65b2d69c8791b7cb1208e5f9605fed04dbaa8e24a50b3c2f3b3b99ee"),
    ("crates/wang-h2-runtime/Cargo.toml",267,"236fe9e1f457e549ed263ac275e44087007b2194b34caf7864213383854d1b56"),
    ("crates/wang-h2-runtime/src/lib.rs",50685,"2d88ff0e515f1938bdceb18992897183822f06b2fe7cbcbc956b84aaf823267b"),
    ("crates/wang-h3-runtime/Cargo.lock",20191,"345ab5951a5ca6e58f76c88567671eb5b52c0d4e35aabae393e9acef33d90bbb"),
    ("crates/wang-h3-runtime/Cargo.toml",817,"c443cbb8eddace58957dc938490dcf72f3891aac92d9c2cbdce232fac7935e89"),
    ("crates/wang-h3-runtime/src/lib.rs",37294,"398846b01307ac6a03b2ab133701d7c29becd5967d68597d4cfcd58bdd928179"),
    ("crates/wang-h3-runtime/src/main.rs",11981,"55be1d258422f3af8b898bcef264309e0c6ea807f1d12ceae7b8214bec905fd6"),
    ("crates/wang-h3-runtime/src/metadata.rs",6661,"17e8de68fc87327cb5d90743b546dfef86a7434261f344dc3cbb1713eda1859a"),
    ("crates/wang-h3-runtime/src/transport.rs",3779,"d0d67cfbde32a0f23198a23129e1b25d048dc15102b29690ea445cdef3c6492e"),
    ("crates/wang-secure-stock-runtime/Cargo.lock",19941,"c800053b8d19792e9845116cf5d80ca94c8f040924ec750b3a6d868a7d980b67"),
    ("crates/wang-secure-stock-runtime/Cargo.toml",465,"997bd103533e63e04bea61ce98d949428b01ccd4fc6c84d0f66c786c1263acf3"),
    ("crates/wang-secure-stock-runtime/src/lib.rs",790,"4ec221e5e931694a8d8627448156aa1e29f530413e2b93eb5c8633c6a3f34096"),
    ("crates/wang-tls-runtime/Cargo.lock",5804,"77241896085d6c5267079833e7448aa824d5fc27b45f08db316a5ac1ce4002cf"),
    ("crates/wang-tls-runtime/Cargo.toml",625,"372c28d47d5cb81a055520dcb082865c40a5a3109432c4ed0f6d742444160f49"),
    ("crates/wang-tls-runtime/src/lib.rs",23727,"1cb965446d9f7fee5cb9dc4781081e5a04ad103b5877831920b0de5bf5514b88"),
];
fn checked(p:&Path,n:usize,sha:&str)->Result<Vec<u8>,String>{
    println!("cargo:rerun-if-changed={}",p.display());
    let m=fs::symlink_metadata(p).map_err(|e|e.to_string())?;
    if !m.file_type().is_file()||m.len()!=n as u64{return Err(format!("signed SECURE223 source extent {}",p.display()));}
    let b=fs::read(p).map_err(|e|e.to_string())?;
    if b.len()!=n||format!("{:x}",Sha256::digest(&b))!=sha{return Err(format!("signed SECURE223 source identity {}",p.display()));}
    Ok(b)
}
pub fn validate_sources(root:&Path)->Result<(),String>{
    let repo=root.parent().and_then(Path::parent).ok_or("missing signed SECURE223 root")?;
    // Secure is additive to the independently validated BASE214 source cohort.
    super::win_arm64_signed_base214_asset::validate(root)?;
    for &(p,n,sha) in SOURCES {checked(&repo.join(p),n,sha)?;}
    let base=checked(&root.join("src/win_arm64_signed_base214_exports.txt"),3622,
        "a100dc7a71ea975aa3d226e931f9a006a73ab4b348dc08a83f0059c0277ef8e7")?;
    let abi=checked(&root.join("src/secure_stock_abi.txt"),241,
        "be2cf2edbde1b813b0d84f0db4b1c95ceb62f4d094a8f8e040f41b9dd79810ad")?;
    let base=std::str::from_utf8(&base).map_err(|e|e.to_string())?;
    let abi=std::str::from_utf8(&abi).map_err(|e|e.to_string())?;
    let mut names:Vec<_>=base.lines().collect();
    for line in abi.lines(){
        let fields:Vec<_>=line.split_ascii_whitespace().collect();
        if fields.len()!=4||fields[1].parse::<usize>().ok().is_none_or(|n|n==0||n>7)||fields[2]!="i64"||fields[3]!="i64"{
            return Err("signed SECURE223 physical ABI row".into());
        }
        names.push(fields[0]);
    }
    names.sort_unstable();
    if names.len()!=223||names.windows(2).any(|x|x[0]==x[1]){return Err("signed SECURE223 exact export union".into());}
    let exports=checked(&root.join("src/win_arm64_signed_secure223_exports.txt"),3773,
        "b3ac910757d3d9ac097e3719b71774c38590b33bacc889f5d073c6744c6636d0")?;
    if exports!=format!("{}\n",names.join("\n")).as_bytes(){return Err("signed SECURE223 transformed exports mismatch".into());}
    Ok(())
}
// Final exact bytes/SHA/Git arrive only after actual compact-custody artifact
// verification. This function is not invoked while validate() is pending.
fn validate_materialized(root:&Path,receipt_pin:(usize,&str),manifest_pin:(usize,&str,&str))->Result<(),String>{
    let repo=root.parent().and_then(Path::parent).ok_or("missing signed SECURE223 repository")?;
    let asset=checked(&root.join("assets/runtime-arm64-windows-signed-secure223.exe"),3140096,
        "7439fa421ba5d5dc50c7d47f760c7043ba260fa5cca9e517229c81f49cd6c19a")?;
    let pe=u32::from_le_bytes(asset.get(60..64).ok_or("signed SECURE223 DOS extent")?.try_into().map_err(|_|"signed SECURE223 DOS width")?) as usize;
    if pe!=120||asset.get(..2)!=Some(b"MZ")||asset.get(pe..pe+4)!=Some(b"PE\0\0")||asset.get(pe+4..pe+6)!=Some(&[0x64,0xaa]){
        return Err("signed SECURE223 PE identity".into());
    }
    checked(&root.join("assets/stock-windows-arm64-signed-secure223-NOTICES.txt"),924327,
        "d6b8e65cb4292ceb8d7c1e94553ea1295e9c7b48d33b2bfa905bf12c3fb7c665")?;
    let imports=checked(&repo.join("scripts/package-1.1.0/WindowsArm64SignedSecure223Imports.txt"),6902,
        "762816aad24def573089ad95831b4f9ec2452517a837da511fa992e1132dbdf1")?;
    let imports=std::str::from_utf8(&imports).map_err(|e|e.to_string())?;
    if imports.lines().count()!=209||imports.as_bytes().contains(&b'\r')||!imports.ends_with('\n'){
        return Err("signed SECURE223 exact canonical import map".into());
    }
    let receipt=checked(&root.join("assets/runtime-arm64-windows-signed-secure223.materialization.json"),receipt_pin.0,receipt_pin.1)?;
    let manifest=checked(&repo.join("scripts/package-1.1.0/WindowsArm64SignedSecure223Materialization.json"),manifest_pin.0,manifest_pin.1)?;
    let r:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
    let m:serde_json::Value=serde_json::from_slice(&manifest).map_err(|e|e.to_string())?;
    use serde_json::json;
    if r["format"]!="wang-win-arm64-signed-secure223-compact-custody/1"||
       m["format"]!="wang-win-arm64-signed-secure223-materialization-manifest/1"||
       r["compact_custody_authorized"]!=true||r["provider_release"]!=false||
       r["actual_archive_builds"]!=1||r["actual_normal_builds"]!=1||
       r["actual_shadow_links"]!=0||r["actual_tests"]!=0||r["actual_executed"]!=0||
       r["commit"]!="cc1bdc0f61eef35a7a522f85d66a91267628c349"||r["tree"]!="11c51b9269a13a201292d6580ce90ed4f15b7975"||
       r["run"]!="53101743931"||r["attempt"]!="1"||
       r["generated_ordinary_metadata"]!=json!({"bytes":223401,"sha256":"0ee527f7e2e3682122502efe6d69e52b0f73cac743f1ba6e2282f22ba4746d9c"})||
       r["prior_R6_run"]!=53096973425u64||
       r["prior_R6_receipt_sha256"]!="f8975b26f9613dc4042e6cf967bb5bb760b2cc220f9862d333a7c2067b6589d3"||
       r["compact"]!=json!({"bytes":3140096,"sha256":"7439fa421ba5d5dc50c7d47f760c7043ba260fa5cca9e517229c81f49cd6c19a"})||
       r["raw_pe"]!=json!({"bytes":19900928,"sha256":"aff33c2de916e86ba413da3196f7b1a1e3981406ba3886048ec0ae7179348893"})||
       r["raw_map"]!=json!({"bytes":5982773,"sha256":"1107068c61120a281c0835600b14b70a5910d2767c6b394b85a8c55280d17086"})||
       r["notice"]!=json!({"bytes":924327,"sha256":"d6b8e65cb4292ceb8d7c1e94553ea1295e9c7b48d33b2bfa905bf12c3fb7c665"})||
       r["imports"]!=json!({"bytes":6902,"sha256":"762816aad24def573089ad95831b4f9ec2452517a837da511fa992e1132dbdf1","git":"4e49633fa319d869061e82d8c1815d4c41f6fed5","count":209})||
       r["exports"]!=json!({"bytes":3773,"sha256":"b3ac910757d3d9ac097e3719b71774c38590b33bacc889f5d073c6744c6636d0","git":"89bbddf75608e6296f6bad2b8da52f9a0b942f66","count":223})||
       r["manifest"]!=json!({"bytes":manifest_pin.0,"sha256":manifest_pin.1,"git":manifest_pin.2})||
       r["security_semantic_sha256"]!="1ac2f46579fc5edb3eb8835eea73b34f5767dc21b6610f003eb917ef4f4190fb"||
       r["typed_map_sha256"]!="5f29ac7224403948c7e7660e1c85b752c58dd09a7a6b49189c3c615952c7e679"||
       r["generated_ordinary_metadata"]!=m["generated_ordinary_metadata"]||
       m["actual_typed_map"].as_array().map(Vec::len)!=Some(223){
        return Err("signed SECURE223 exact custody scope".into());
    }
    Ok(())
}
pub fn validate(root:&Path)->Result<(),String>{
    validate_sources(root)?;
    validate_materialized(root,(1683,"40563dface980a2b7dfc5f64f8a3e81a9154970991bf0b0003322b26e4b7e9eb"),
        (33884,"dfb58cb183508a488c54aba955e18e8ee1339247a02362c0b0071c404404daae","3d0c5adaf892a78ec605a40d2159b455257579ae"))
}
