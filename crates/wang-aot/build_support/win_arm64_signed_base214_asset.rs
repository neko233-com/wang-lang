//! Signed BASE214 is a separate exact artifact cohort. Historical v1 is not modified.
use sha2::{Digest,Sha256};
use std::{fs,path::Path};
const SOURCES:&[(&str,usize,&str)]=&[
    ("LICENSE",1068,"87beca26fe32aab3f58a3bac3aa1c8e44bc2c04d216f7632039297a5a8f6a67c"),
    ("crates/wang-aot/src/bytes_runtime.inc",12881,"41a23341a88cb6427d21a2e32ad91a15ff9cf5f1a5997ce070bb607bcf049182"),
    ("crates/wang-aot/src/clock_us.h",1595,"54210eb737672b5c302f0217e482feed8855a15c161a6baf1c2ec20fa1feca5e"),
    ("crates/wang-aot/src/compress_runtime.inc",4888,"d5e5d4a7e563c1fd0d2840316dd4f53dede8d61a5c42474dc0daa2c01a670c4a"),
    ("crates/wang-aot/src/deadline_queue.inc",976,"d9e68faff2bde64f7744b1487f56d555e6ad2e58198f8bad4921251635f6d17e"),
    ("crates/wang-aot/src/deadline_runtime_fs.inc",15393,"57d2d507ef22c733a2d705db595d89a3ef0da9b21fac419abbca0565701d5f15"),
    ("crates/wang-aot/src/dense_list_runtime.inc",4096,"41a59b40502ebec31dcc2acc4d31c5c89b671b225aea73de5306a2029536dd20"),
    ("crates/wang-aot/src/held_byte_writer.inc",10372,"dc956ceae1ad26c99bbab49066fc8f9084642dd7a89ad3f03b31c1afc911941c"),
    ("crates/wang-aot/src/json_parse.inc",6750,"2ec44775204ec8bb2a89a09b5e5d35f6823ed2a43e429bd4f5ba7c855f9578c9"),
    ("crates/wang-aot/src/local_io_fs.inc",17992,"8e3bfed6035f98ac6c7f3b265372fa6b9e5ff944c3505675f9c4ca58ea657af9"),
    ("crates/wang-aot/src/log_runtime.c",24217,"6b8d8ff52d7212f63228db06ec3761d659b489f7d5f560723d300dd9b419ad87"),
    ("crates/wang-aot/src/mac_cooperating_writer.inc",9545,"d91484130e57209ff97503867eb26cfe7328faa1349f40000f680cb4212d914a"),
    ("crates/wang-aot/src/ordinary_worker_retire_fs.inc",7942,"f2fe404a656b764b0b45b8bcdce5c8019e9da8e480a2f6fce8215fe7e8309fd2"),
    ("crates/wang-aot/src/ownership_runtime.inc",17827,"8fb32fc65066ed792cf23a7a800f08e5fe377fb7860ab31d613f0102a0b0bae6"),
    ("crates/wang-aot/src/plugin_windows.inc",7311,"d6e0dbe3340f444e234bc79d38bee7839da3da8d965c9a9ba39041665fd56f85"),
    ("crates/wang-aot/src/posix_exec.inc",4459,"32c5aa96816f67141e6a824fec022a94828eed0ebafd8553e629ff5afc8c4cb1"),
    ("crates/wang-aot/src/posix_fs.inc",45369,"04a0d35594db5aa17106ccb6b346e5ddf2d4f93d9a3ea5cfd9d570ee13753eba"),
    ("crates/wang-aot/src/posix_net.inc",31643,"8696018bf38dec2d7ded051b1709b40f2b8ef36b4748dc5e53617590c5476e54"),
    ("crates/wang-aot/src/posix_net_registry.inc",7880,"996ab11877046fa6bc6aee61213bd8497f5b86b7b967bbc94715d7167e3d041f"),
    ("crates/wang-aot/src/posix_os.inc",13592,"90f9890e4da64f58dc61622cdae8ac7173ceb3845188a8813b483fd2418aa22a"),
    ("crates/wang-aot/src/posix_ready_owner.inc",16255,"ba4936b56b36ef71e4e321b1d16d3547278c0dfd4629194e727857383034b74b"),
    ("crates/wang-aot/src/posix_server.inc",6895,"cdd803bb82c8f49f934a30fc7dca4731b5d763d71288ec7fbbdc198925bccf8b"),
    ("crates/wang-aot/src/posix_sync.inc",11064,"d0fc02e2f98185d7fb8e7cedec9c83aeffe49b78aa858a1190f204bc4836295c"),
    ("crates/wang-aot/src/resume_worker_retire_fs.inc",6751,"b396831dfb395f3ec6e1a2caad064a03cc205aa2ec6eccc122cb8eb864454cc5"),
    ("crates/wang-aot/src/runtime.c",194688,"108b688d4e6849b64dc0b8d8f609ae3e9a828154ab9996e578a8f204c325956f"),
    ("crates/wang-aot/src/runtime_types.c",366790,"50feddd748b0d88c07099f6e5138d0e320ee12b59cd3394f3b770249f8a61686"),
    ("crates/wang-aot/src/server_runtime.inc",7973,"7a82b24ce23f1563d0da9a3a5008c80af1f61a43d2929677bac72fb4028650fb"),
    ("crates/wang-aot/src/sha_stream.inc",4270,"37dfd2817b822d71a92f7968780fad2eff4a8b92ee6d69bfee87e1b42f536147"),
    ("crates/wang-aot/src/sync_runtime.c",16379,"f070fdd6bd3351705431025163f7fb0fb5dfbc4ed0079c37645ee9ee30037a41"),
    ("crates/wang-aot/src/typed_deadline_custody_probe.inc",12174,"40ddf02a35d65bd779f3a6d7153ea26ed509332ac87876cc10c0e32432877fdb"),
    ("crates/wang-aot/src/win_arm64_base_exports.txt",3530,"a12f518b576ebd6c5e13f6805e1aae49a547eafe9e42e888cc476c52420e1273"),
    ("crates/wang-aot/src/win_arm64_base_imports.txt",4494,"7603c547232f930122d809d6d47529de8ac5a4675008acf2c447a32df7614021"),
    ("crates/wang-aot/src/win_arm64_base_map.inc",4800,"2075f0f9323a86ceda21ad975642a8f09a882d2d79b6873a3cdf40bd1cd44ea2"),
    ("crates/wang-aot/src/win_arm64_base_runtime.c",1081,"4863b2b6206858ce092b8e97038df14205926f8e59bc65d3669e0183405f9362"),
    ("crates/wang-aot/src/win_arm64_base_slots.S",708,"b9faa89fd8a8f498aa4166d01837f02997d13557fcc832c325e924ec01571e28"),
];
fn read_exact(p:&Path,bytes:usize,sha:&str)->Result<Vec<u8>,String>{
    println!("cargo:rerun-if-changed={}",p.display());
    let meta=fs::symlink_metadata(p).map_err(|e|format!("{}: {e}",p.display()))?;
    if !meta.file_type().is_file()||meta.len()!=bytes as u64{return Err(format!("signed BASE214 file extent {}",p.display()));}
    let b=fs::read(p).map_err(|e|e.to_string())?;
    if b.len()!=bytes||format!("{:x}",Sha256::digest(&b))!=sha{return Err(format!("signed BASE214 identity {}",p.display()));}
    Ok(b)
}
pub fn validate(root:&Path)->Result<(),String>{
    let repo=root.parent().and_then(Path::parent).ok_or("missing signed BASE214 repository")?;
    for &(path,bytes,sha) in SOURCES{read_exact(&repo.join(path),bytes,sha)?;}
    let asset=read_exact(&root.join("assets/runtime-arm64-windows-signed-base214.exe"),262144,
        "0bce8cc78119a35052af4f23be7917e581b2fa96e2b4ef8e3ad4a59b8ca7fab6")?;
    let pe=u32::from_le_bytes(asset.get(60..64).ok_or("signed BASE214 DOS extent")?.try_into().map_err(|_|"signed BASE214 DOS width")?) as usize;
    if pe!=120||asset.get(..2)!=Some(b"MZ")||asset.get(pe..pe+4)!=Some(b"PE\0\0")||asset.get(pe+4..pe+6)!=Some(&[0x64,0xaa]){return Err("signed BASE214 PE identity".into());}
    let receipt=read_exact(&root.join("assets/runtime-arm64-windows-signed-base214.materialization.json"),10879,
        "7192144d9f96f131e0ba7e0144c573479f0795e7c45dfd9711ae0ad061cc986c")?;
    let v:serde_json::Value=serde_json::from_slice(&receipt).map_err(|e|e.to_string())?;
    if v["format"]!="wang-win-arm64-signed-base214-compact-custody/1"||
       v["compact_custody_authorized"]!=true||v["actual_normal_builds"]!=1||v["actual_executed"]!=0||
       v["compact"]["sha256"]!="0bce8cc78119a35052af4f23be7917e581b2fa96e2b4ef8e3ad4a59b8ca7fab6"{
        return Err("signed BASE214 exact receipt scope".into());
    }
    read_exact(&repo.join("scripts/package-1.1.0/WindowsArm64SignedBase214Materialization.json"),149979,
        "338b4a6d01e61e3b254b583c0a03b7916c7ec6c383aa5ac8e51d545de42f7501")?;
    read_exact(&root.join("assets/stock-windows-arm64-signed-base214-NOTICES.txt"),96389,
        "dd0b54fb23dd74be83d47f0505ae1d1969eb8fa73ae3c43baa4f63762eeeb33e")?;
    let exports=read_exact(&root.join("src/win_arm64_signed_base214_exports.txt"),3622,
        "a100dc7a71ea975aa3d226e931f9a006a73ab4b348dc08a83f0059c0277ef8e7")?;
    let prior=read_exact(&root.join("src/win_arm64_base_exports.txt"),3530,
        "a12f518b576ebd6c5e13f6805e1aae49a547eafe9e42e888cc476c52420e1273")?;
    let prior=std::str::from_utf8(&prior).map_err(|e|e.to_string())?;
    let mut names:Vec<_>=prior.lines().collect();
    names.extend(["wang_channel_send","wang_task_failure_pending","wang_task_record_panic","wang_task_spawn_fallible"]);
    names.sort_unstable();
    if names.len()!=214||names.windows(2).any(|w|w[0]==w[1])||exports!=format!("{}\n",names.join("\n")).as_bytes(){
        return Err("signed BASE214 transformed map mismatch".into());
    }
    read_exact(&repo.join("scripts/package-1.1.0/WindowsArm64SignedBase214Imports.txt"),4835,
        "fd2984ecfcc64e8345012a4057174617f08c4fd95bb0f86c765071df0be14218")?;
    Ok(())
}
