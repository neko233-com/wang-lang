//! Compiler-owned Windows ARM64 same-image import authority.
//! Requires an independently validated stock profile; this module cannot
//! admit a target or manufacture a provider by itself.
use cranelift_codegen::{ir::{AbiParam,Signature,types},isa::CallConv};
use cranelift_module::{FunctionDeclaration,Linkage};
use std::collections::{BTreeMap,BTreeSet};

// Actual on-demand ordinary compiler declarations:
// lib.rs5038+ recv_into, 8365+ UDP window, 8773+ ordered atomic,
// 8791+ selected exact Windows dispatch. Logging remains x64-only;
// eprintln needs coordinated C guard and actual ABI qualification first.
const DYNAMIC: &[(&str,usize)] = &[
    ("wang_win_atomic",5),
    ("wang_win_exec",4),
    ("wang_win_fs",4),
    ("wang_win_net",4),
    ("wang_win_os",4),
    ("wang_win_read_buffer",4),
    ("wang_win_recv_into",5),
    ("wang_win_server",4),
    ("wang_win_sync",4),
    ("wang_win_udp_window",6),
    ("wang_frame_codec",4),
];

// Both cohorts use existing exact C ABI imports only, never general task/Ref words.
const ORDINARY_TASK: &[&str] = &[
    "wang_task_ctx_new","wang_task_spawn_owned_ctx","wang_cancel_check",
    "wang_task_local_drop","wang_task_domain_drop","wang_task_drain",
    "wang_task_join","wang_task_done","wang_task_completed","wang_task_cancel",
    "wang_task_cancelled","wang_task_failed",
];
const LOCAL_I64_CHANNEL: &[&str] = &[
    "wang_channel_create","wang_channel_try_send","wang_channel_receive_or",
    "wang_channel_close","wang_channel_closed","wang_channel_len","wang_channel_capacity",
    "wang_channel_local_drop","wang_channel_domain_drop",
];

const SIGNED_FALLIBLE: &[(&str,usize)] = &[
    ("wang_channel_send",2),
    ("wang_task_failure_pending",0),
    ("wang_task_record_panic",2),
    ("wang_task_spawn_fallible",3),
];

pub(super) struct StockArm64RuntimeAuthority {
    signatures:BTreeMap<String,Signature>,
    ordinary_task:bool,
    local_i64_channel:bool,
}
impl StockArm64RuntimeAuthority {
    /// Must run only with the immutable qualified provider's exact export
    /// map after source/asset/OS-import/ABI validation. Compiler catalog
    /// authority and provider address ownership are independent checks.
    pub(super) fn from_checked_profile(exports:&BTreeSet<String>)->Result<Self,String>{Self::checked_profile(exports,false,false)}
    pub(super) fn from_checked_secure_profile(exports:&BTreeSet<String>)->Result<Self,String>{Self::checked_profile(exports,true,false)}
    pub(super) fn from_checked_signed_base_profile(exports:&BTreeSet<String>)->Result<Self,String>{
        if exports.len()!=214||!SIGNED_FALLIBLE.iter().all(|(n,_)|exports.contains(*n)){
            return Err("incomplete exact signed BASE214 fallible cohort".into());
        }
        Self::checked_profile(exports,false,true)
    }
    // Separate signed SECURE223 exact typed authority after source/archive/PE/notice custody.
    pub(super) fn from_checked_signed_secure_profile(
        exports:&BTreeSet<String>,
        _permit:super::win_arm64_stock::signed_metadata::ReviewedSignedSecurePermit,
    )->Result<Self,String>{
        if exports.len()!=223||!SIGNED_FALLIBLE.iter().all(|(n,_)|exports.contains(*n))||
           !super::secure_stock_abi::declarations().all(|(n,_)|exports.contains(n)){
            return Err("incomplete exact signed SECURE223 typed cohort".into());
        }
        Self::checked_profile(exports,true,true)
    }
    fn checked_profile(exports:&BTreeSet<String>,secure:bool,signed_fallible:bool)->Result<Self,String>{
        let ordinary_task=exports.contains("wang_rt_free")&&ORDINARY_TASK.iter().all(|n|exports.contains(*n));
        let local_i64_channel=LOCAL_I64_CHANNEL.iter().all(|n|exports.contains(*n));
        if ORDINARY_TASK.iter().any(|n|exports.contains(*n))&&!ordinary_task{return Err("incomplete exact ARM64 ordinary task profile".into());}
        if LOCAL_I64_CHANNEL.iter().any(|n|exports.contains(*n))&&!local_i64_channel{return Err("incomplete exact ARM64 local Channel<int64> profile".into());}
        let catalog=super::Runtime::catalog_mode(types::I64,CallConv::WindowsFastcall,false,false,ordinary_task)?;
        let mut allowed:BTreeMap<_,_>=catalog.imports.into_iter()
            .filter(|i|!matches!(i.name.as_str(),"wang_ffi_resolve"|"wang_ffi_resolve_typed_utf8"|"wang_ptr_resolve"|"wang_plugin_bootstrap"))
            .map(|i|(i.name,i.signature)).collect();
        for &(n,arity) in DYNAMIC{
            let mut sig=Signature::new(CallConv::WindowsFastcall);
            sig.params.resize(arity,AbiParam::new(types::I64));
            sig.returns.push(AbiParam::new(types::I64));
            if allowed.insert(n.to_owned(),sig).is_some(){return Err(format!("duplicate exact Windows ARM64 runtime declaration {n}"));}
        }
        if signed_fallible {
            if !ordinary_task||!local_i64_channel{return Err("incomplete signed BASE214 owned task/channel cohort".into());}
            for &(n,arity) in SIGNED_FALLIBLE {
                let mut sig=Signature::new(CallConv::WindowsFastcall);
                sig.params.resize(arity,AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I64));
                if let Some(previous)=allowed.insert(n.to_owned(),sig.clone()){
                    if previous!=sig{return Err(format!("signed BASE214 typed declaration disagrees for {n}"));}
                }
            }
        }
        if secure {
            // The nine checked ABI rows, never the raw Rust proof symbols.
            for (n,arity) in super::secure_stock_abi::declarations(){
                if !exports.contains(n){return Err(format!("missing exact ARM64 secure dispatcher {n}"));}
                let mut sig=Signature::new(CallConv::WindowsFastcall);
                sig.params.resize(arity,AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I64));
                if allowed.insert(n.to_owned(),sig).is_some(){return Err(format!("duplicate ARM64 secure ABI declaration {n}"));}
            }
        }
        if exports.is_empty()||exports.iter().any(|n|
            (n.starts_with("wang_task_")&&(!ordinary_task||!ORDINARY_TASK.contains(&n.as_str())&&! (signed_fallible&&SIGNED_FALLIBLE.iter().any(|(name,_)|*name==n.as_str()))))||
            (n.starts_with("wang_channel_")&&(!local_i64_channel||!LOCAL_I64_CHANNEL.contains(&n.as_str())&&! (signed_fallible&&SIGNED_FALLIBLE.iter().any(|(name,_)|*name==n.as_str()))))||
            n.starts_with("wang_token_")||n.starts_with("wang_ptr_")||n.starts_with("wang_plugin")||n.starts_with("wang_ffi_resolve")){
            return Err("unsupported Windows ARM64 checked runtime map".into());
        }
        let mut signatures=BTreeMap::new();
        for n in exports{
            let sig=allowed.remove(n).ok_or_else(||format!("unqualified Windows ARM64 provider export {n}"))?;
            signatures.insert(n.clone(),sig);
        }
        Ok(Self{signatures,ordinary_task,local_i64_channel})
    }
    /// Called exclusively from AotCompiler::runtime_ref after compiler
    /// typed declaration. Keep non-runtime/local/native foreign import
    /// behavior untouched; check physical signature as well as symbol.
    pub(super) fn permits_colocation(&self,decl:&FunctionDeclaration)->bool{
        decl.linkage==Linkage::Import&&decl.name.as_ref()
            .and_then(|name|self.signatures.get(name))
            .is_some_and(|sig|sig==&decl.signature)
    }
    pub(super) fn ordinary_task(&self)->bool{self.ordinary_task}
    pub(super) fn local_i64_channel(&self)->bool{self.local_i64_channel}
    /// Exact four-i64 ordinary dispatch authority. Do not widen a target
    /// predicate to accept an unavailable provider or differently typed symbol.
    pub(super) fn permits_dispatch4(&self,name:&str)->bool{
        if !matches!(name,"wang_win_fs"|"wang_win_net"|"wang_win_server"){return false;}
        let mut sig=Signature::new(CallConv::WindowsFastcall);
        sig.params.resize(4,AbiParam::new(types::I64));
        sig.returns.push(AbiParam::new(types::I64));
        self.signatures.get(name)==Some(&sig)
    }
    pub(super) fn linked_names(&self)->BTreeSet<String>{
        self.signatures.keys().cloned().collect()
    }
}

#[cfg(test)]
mod ordinary_profile_tests {
    use super::*;
    #[test]
    fn exact_arm64_task_channel_cohorts_refuse_partial_or_raw_variants(){
        let base=BTreeSet::from(["wang_println_int".to_owned(),"wang_rt_free".to_owned()]);
        let a=StockArm64RuntimeAuthority::from_checked_profile(&base).unwrap();assert!(!a.ordinary_task()&&!a.local_i64_channel());
        let mut partial=base.clone();partial.insert("wang_task_spawn_owned_ctx".into());assert!(StockArm64RuntimeAuthority::from_checked_profile(&partial).is_err());
        let mut all=base.clone();all.extend(ORDINARY_TASK.iter().chain(LOCAL_I64_CHANNEL).map(|s|(*s).to_owned()));
        let a=StockArm64RuntimeAuthority::from_checked_profile(&all).unwrap();assert!(a.ordinary_task()&&a.local_i64_channel());
        for rejected in ["wang_task_spawn","wang_task_spawn_resumable","wang_task_after_ms","wang_channel_select_pair","wang_token_new","wang_ptr_alloc"]{
            let mut invalid=all.clone();invalid.insert(rejected.to_owned());assert!(StockArm64RuntimeAuthority::from_checked_profile(&invalid).is_err(),"{rejected}");
        }
        all.remove("wang_rt_free");assert!(StockArm64RuntimeAuthority::from_checked_profile(&all).is_err());
    }
}

#[cfg(test)]
mod dispatch_tests{
    use super::*;
    #[test]
    fn ordinary_dispatch_requires_exact_linked_signature(){
        let names=["wang_win_fs","wang_win_net","wang_win_server","wang_win_atomic"].into_iter().map(str::to_owned).collect();
        let mut authority=StockArm64RuntimeAuthority::from_checked_profile(&names).unwrap();
        for name in ["wang_win_fs","wang_win_net","wang_win_server"]{assert!(authority.permits_dispatch4(name));}
        assert!(!authority.permits_dispatch4("wang_win_atomic"));
        assert!(!authority.permits_dispatch4("wang_unknown"));
        authority.signatures.remove("wang_win_net");
        assert!(!authority.permits_dispatch4("wang_win_net"));
        authority.signatures.get_mut("wang_win_fs").unwrap().params[0]=AbiParam::new(types::I32);
        assert!(!authority.permits_dispatch4("wang_win_fs"));
    }
}
