#[path = "../build_support/apple_stock_asset.rs"]
mod apple_stock_asset;
#[path = "../build_support/apple_audio_output_capability_stock_asset.rs"]
mod apple_audio_output_capability_stock_asset;

use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}};

// A downloaded compile-only witness must use its explicitly staged closure.
// Ordinary cargo test may use the original checkout only when runtime cwd is
// exactly the canonical compile-time crate root, followed by the same hashes.
fn exact_file(path:&Path,expected:&str)->Vec<u8>{
    let metadata=fs::symlink_metadata(path).expect("reviewed fixture file");
    assert!(metadata.is_file() && !metadata.file_type().is_symlink());
    assert!(metadata.len()>0 && metadata.len()<2*1024*1024);
    assert_eq!(path.canonicalize().expect("canonical fixture file").as_path(),path);
    let data=fs::read(path).expect("read reviewed fixture");
    assert_eq!(data.len() as u64,metadata.len());
    assert_eq!(format!("{:x}",Sha256::digest(&data)),expected,"{}",path.display());
    data
}

#[test]
fn audio_capability_frozen_asset_receipt_validate(){
    let root=match std::env::var_os("WANG_TEST_AUDIO_CAPABILITY_ASSET_ROOT"){
        Some(value)=>PathBuf::from(value),
        None=>{
            let cwd=std::env::current_dir().expect("cargo test cwd")
                .canonicalize().expect("canonical cargo test cwd");
            let original=PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .canonicalize().expect("downloaded witness requires WANG_TEST_AUDIO_CAPABILITY_ASSET_ROOT");
            assert_eq!(cwd,original,"downloaded witness requires WANG_TEST_AUDIO_CAPABILITY_ASSET_ROOT");
            cwd
        }
    };
    assert!(root.is_absolute() && root.ends_with("crates/wang-aot"));
    assert_eq!(root.canonicalize().expect("canonical staged fixture root"),root);
    let repo=root.parent().and_then(Path::parent).expect("fixture repo root");
    let assets=root.join("assets");
    for (name,hash) in [
        ("runtime-arm64-macos.macho","a64a41a283a791126a3d07486ee038a49002b69eb30c118e279a66e2a2638084"),
        ("runtime-arm64-macos.sha256","e38b2a51c1fe6f78a0caa810b3ef8d628a9cdf05835a2a93ded4b6d7453a605d"),
        ("runtime-arm64-macos.sources","db722d26de85de793daa2c125b85c3ee576df6ee1ad3728d3b009396f03ac518"),
        ("runtime-arm64-macos.release.json","19abf06a5e180441923beb636da30dab32ca6caa3b1eb0c70cca2d7336c8c831"),
        ("stock-apple-NOTICES.txt","43330e2385dfeb2b0eb9056889ffee7346dedfa6a990b813ee94857452b11b32"),
        ("runtime-arm64-macos-audio-capability.macho","2d02ba889107636b0852aaaaa763238c537159870639967c15e5981ee9149931"),
        ("runtime-arm64-macos-audio-capability.sha256","2d6726d2b19af9da279fe4feb75b5fb251389cf8d3ae2acbf4ab2b169e89df88"),
        ("runtime-arm64-macos-audio-capability.release.json","c00db16a39178434b673754a029a825612506906884226709ebb621338cfd0b2"),
        ("stock-apple-audio-capability-NOTICES.txt","c6f8e33c19c45b40e1ad05bcf064c20f2c308a94d7ee8c3fabe96bdb9a1b0a6e"),
    ] {exact_file(&assets.join(name),hash);}
    let manifest=exact_file(&assets.join("runtime-arm64-macos-audio-capability.sources"),
        "b2ec5aed2a04aaa2e57c19a8241ab1bcf69bed74feb20c87a4493c4448c1f59d");
    let text=std::str::from_utf8(&manifest).expect("reviewed manifest UTF8");
    assert_eq!(text.lines().count(),33);
    for line in text.lines(){
        let (hash,name)=line.split_once("  ").expect("exact manifest row");
        assert!(hash.len()==64 && !name.is_empty() && name!="." && name!=".."
            && name.bytes().all(|byte|byte.is_ascii_alphanumeric()||b"_.-".contains(&byte)));
        exact_file(&root.join("src").join(name),hash);
    }
    for (path,hash) in [
        ("LICENSE","87beca26fe32aab3f58a3bac3aa1c8e44bc2c04d216f7632039297a5a8f6a67c"),
        ("scripts/build-aot-apple-stock.py","2be35f6a5cc6ac3b87a16a7199d4362c7b56f47065f6bdb0ab4aff28456b03cb"),
        ("scripts/build-aot-apple-audio-output-capability-stock.py","c60cf168cbf0b0c005190728b07d4a262b95f614905bbe10628f2db2c4846fb7"),
    ] {exact_file(&repo.join(path),hash);}
    apple_audio_output_capability_stock_asset::validate(&root)
        .expect("complete exact frozen capability source and asset closure");
}
