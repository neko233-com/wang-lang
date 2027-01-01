//! Explicit optional HTTP stock selection refusal boundary.
//! This source stage does not activate an HTTP provider or permit linking.
//! Existing ordinary/secure profiles are not routed through this module.
use crate::{linker,targets};
const TARGET:&str="x86_64-unknown-linux-musl";
const UNACTIVATED:&str="CWANG=0 HTTP-local profile: reviewed asset exists but native checked lowering/link selection is not activated";

#[derive(Clone,Copy)]
struct Boundary<'a>{
 host_linux_x64:bool,
 stock:bool,
 native:bool,
 plugins:bool,
 ordinary_server:bool,
 target:Option<&'a str>,
 feature_enabled:bool,
 validation_error:Option<&'a str>,
 template_present:bool,
 notices_present:bool,
}
fn refuse(b:Boundary<'_>)->String{
 if !b.stock{return "CWANG=0 HTTP-local profile requires stock mode".into();}
 if !b.native{return "CWANG=0 HTTP-local profile requires native backend".into();}
 if b.plugins{return "CWANG=0 HTTP-local profile refuses plugins".into();}
 if !b.ordinary_server{return "CWANG=0 HTTP-local profile requires an ordinary cold server build".into();}
 if !b.host_linux_x64||b.target!=Some(TARGET){return "CWANG=0 HTTP-local profile requires native Linux x64 host and explicit x86_64-unknown-linux-musl target".into();}
 if !b.feature_enabled{return "CWANG=0 HTTP-local profile build feature disabled".into();}
 if let Some(e)=b.validation_error{return format!("CWANG=0 HTTP-local profile asset unavailable: {e}");}
 if !b.template_present||!b.notices_present{return "CWANG=0 HTTP-local profile incomplete admitted asset".into();}
 // No success path in this source-only stage. Future separately reviewed
 // checked source and linker selection must introduce an owned authority,
 // not turn this error into a raw user import/profile inference.
 UNACTIVATED.into()
}
/// Early refusal for the explicit CLI option, before loading source, output
/// creation, codegen, cache selection or any application network request.
/// No caller can substitute an asset or override the actual build feature.
pub fn stock_http_local_refusal(target:Option<&str>,native:bool,plugins:bool,ordinary_server:bool)->String{
 let stock=match targets::cwang_mode(){Ok(mode)=>mode==targets::CwangMode::Stock,Err(e)=>return e};
 refuse(Boundary{host_linux_x64:cfg!(all(target_os="linux",target_arch="x86_64")),stock,native,plugins,ordinary_server,target,
  feature_enabled:cfg!(feature="linux-x64-stock-http-local"),
  validation_error:linker::HTTP_LOCAL_STOCK_VALIDATION_ERROR,
  template_present:linker::HTTP_LOCAL_STOCK_TEMPLATE.is_some(),
  notices_present:linker::HTTP_LOCAL_STOCK_NOTICES.is_some()})
}

#[cfg(test)]
mod tests{
 use super::*;
 fn request()->Boundary<'static>{Boundary{host_linux_x64:true,stock:true,native:true,plugins:false,ordinary_server:true,target:Some(TARGET),
  feature_enabled:true,validation_error:Some("stock Linux HTTP local asset: no reviewed admission record"),template_present:false,notices_present:false}}
 #[test] fn http_local_selector_refuses_incompatible_request_before_asset(){
  let mut b=request();b.stock=false;assert!(refuse(b).contains("stock mode"));
  let mut b=request();b.native=false;assert!(refuse(b).contains("native backend"));
  let mut b=request();b.plugins=true;assert!(refuse(b).contains("refuses plugins"));
  let mut b=request();b.ordinary_server=false;assert!(refuse(b).contains("ordinary cold server"));
  let mut b=request();b.target=None;assert!(refuse(b).contains("explicit x86_64"));
  let mut b=request();b.target=Some("aarch64-unknown-linux-musl");assert!(refuse(b).contains("explicit x86_64"));
  let mut b=request();b.host_linux_x64=false;assert!(refuse(b).contains("native Linux x64 host"));
 }
 #[test] fn http_local_selector_never_activates_from_synthetic_or_absent_asset(){
  let b=request();assert!(refuse(b).contains("no reviewed admission record"));
  let mut b=request();b.feature_enabled=false;assert!(refuse(b).contains("build feature disabled"));
  let mut b=request();b.validation_error=None;assert!(refuse(b).contains("incomplete admitted asset"));
  b.template_present=true;assert!(refuse(b).contains("incomplete admitted asset"));
  b.notices_present=true;assert_eq!(refuse(b),UNACTIVATED);
  assert!(linker::HTTP_LOCAL_STOCK_TEMPLATE.is_none()&&linker::HTTP_LOCAL_STOCK_NOTICES.is_none());
  assert!(linker::HTTP_LOCAL_STOCK_VALIDATION_ERROR.is_some());
 }
}
