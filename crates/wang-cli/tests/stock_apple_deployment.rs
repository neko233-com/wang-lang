//! Exact stock Apple minimum deployment admission; no external tool or user data.
use std::{fs,path::PathBuf,process::Command,sync::atomic::{AtomicUsize,Ordering}};
struct Scratch(PathBuf);
impl Scratch {fn new()->Self{static NEXT:AtomicUsize=AtomicUsize::new(0);for _ in 0..32{let p=std::env::temp_dir().join(format!("wang-apple-deployment-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));if fs::create_dir(&p).is_ok(){return Self(p.canonicalize().unwrap());}}panic!("no owned scratch dir")}}
impl Drop for Scratch{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn u32at(b:&[u8],i:usize)->u32{u32::from_le_bytes(b[i..i+4].try_into().unwrap())}
fn command(root:&std::path::Path)->Command{let mut c=Command::new(env!("CARGO_BIN_EXE_wang"));c.current_dir(root).env_clear().env("HOME",root).env("WANG_HOME",root.join("wang-home")).env("CWANG","0").env("PATH",root.join("no-tools")).env("TARGET_CC","must-not-execute").env("WANG_AOT_CC","must-not-execute");c}
#[test]
fn stock_apple_deployment_floor_refuses_before_output_and_reports_exact_asset_minimum(){
 let scratch=Scratch::new();let root=&scratch.0;fs::write(root.join("Main.wang"),"fn main(){Io.Println(\"deployment\");}\n").unwrap();
 for raw in ["aarch64-apple-macosx10.14.6","aarch64-apple-macosx11.7.0","aarch64-apple-darwin20.6.0"]{let out=root.join("refused");let x=command(root).args(["build-bin","Main.wang","--backend","native","--no-plugins","--target",raw,"-o"]).arg(&out).output().unwrap();assert!(!x.status.success()&&String::from_utf8_lossy(&x.stderr).contains("E_APPLE_STOCK_DEPLOYMENT"),"{raw}: {x:?}");assert!(!out.exists());}
 for (i,raw) in ["aarch64-apple-macosx12.0.0","aarch64-apple-darwin21.0.0"].into_iter().enumerate(){let out=root.join(format!("valid{i}"));let x=command(root).args(["build-bin","Main.wang","--backend","native","--no-plugins","--target",raw,"-o"]).arg(&out).output().unwrap();assert!(x.status.success(),"{raw}: {x:?}");let b=fs::read(out.join("Main")).unwrap();assert_eq!(u32at(&b,0),0xfeedfacf);let mut p=32;let mut versions=Vec::new();for _ in 0..u32at(&b,16){let c=u32at(&b,p);let n=u32at(&b,p+4) as usize;assert!(n>=8&&p+n<=b.len());if c==0x32{versions.push((u32at(&b,p+8),u32at(&b,p+12)));}p+=n;}assert_eq!(versions,[(1,12<<16)]);}
 let x=command(root).args(["targets","--json"]).output().unwrap();assert!(x.status.success(),"{x:?}");let doc:serde_json::Value=serde_json::from_slice(&x.stdout).unwrap();let row=doc["native"].as_array().unwrap().iter().find(|r|r["name"]=="macos").unwrap();assert_eq!(row["toolchain"],"in-tree-macho-experimental");assert_eq!(row["minimum_deployment"]["declared"],"12.0.0");assert_eq!(row["minimum_deployment"]["minimum_version_physically_verified"],false);
}
