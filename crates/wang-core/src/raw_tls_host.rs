//! Typed raw TLS host transport. No socket I/O or user generic host dispatch.
use crate::Value;
use std::{collections::HashMap, sync::Mutex};
use wang_tls_static_proof::{ConfigId, SessionId, TlsDomain, TlsProgress, TlsProtocol};

const ERROR:i64=-2;
const WINDOW:usize=16_384;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RawTlsOp {
    ClientConfig, OpenClient, CloseConfig, Status, Feed, Drain, Write, Read,
    CloseNotify, TransportEof, CloseSession,
}
impl RawTlsOp {
    pub(crate) fn from_name(name:&str)->Option<Self>{
        use RawTlsOp::*;
        Some(match name {
            "Net.TlsRawClientConfig"=>ClientConfig, "Net.TlsOpenClient"=>OpenClient,
            "Net.TlsCloseConfig"=>CloseConfig, "Net.TlsStatus"=>Status,
            "Net.TlsFeed"=>Feed, "Net.TlsDrain"=>Drain, "Net.TlsWrite"=>Write,
            "Net.TlsRead"=>Read, "Net.TlsCloseNotify"=>CloseNotify,
            "Net.TlsTransportEof"=>TransportEof, "Net.TlsCloseSession"=>CloseSession,
            _=>return None,
        })
    }
    pub(crate) fn from_builtin(id:u32)->Option<Self>{
        use crate::hybrid::bytecode::*;
        Some(match id {
            BUILTIN_NET_TLS_RAW_CLIENT_CONFIG=>Self::ClientConfig,
            BUILTIN_NET_TLS_RAW_OPEN_CLIENT=>Self::OpenClient,
            BUILTIN_NET_TLS_RAW_CLOSE_CONFIG=>Self::CloseConfig,
            BUILTIN_NET_TLS_RAW_STATUS=>Self::Status,
            BUILTIN_NET_TLS_RAW_FEED=>Self::Feed,
            BUILTIN_NET_TLS_RAW_DRAIN=>Self::Drain,
            BUILTIN_NET_TLS_RAW_WRITE=>Self::Write,
            BUILTIN_NET_TLS_RAW_READ=>Self::Read,
            BUILTIN_NET_TLS_RAW_CLOSE_NOTIFY=>Self::CloseNotify,
            BUILTIN_NET_TLS_RAW_TRANSPORT_EOF=>Self::TransportEof,
            BUILTIN_NET_TLS_RAW_CLOSE_SESSION=>Self::CloseSession,
            _=>return None,
        })
    }
    pub(crate) fn returns_handle(self)->bool{matches!(self,Self::ClientConfig|Self::OpenClient)}
}
#[derive(Clone,Copy)]
enum Handle { Config(ConfigId), Session(SessionId) }
struct Handles { next:u64, values:HashMap<i64,Handle> }
pub(crate) struct RawTlsHost {
    // Reserved with the SAME monotonic generation allocator as NetRegistry,
    // never derived from caller input and never reused by a different root.
    generation:i64,
    handles:Mutex<Handles>,
    domain:TlsDomain,
}
impl RawTlsHost {
    pub(crate) fn new(generation:i64)->Option<Self> {
        if !(1..=i64::from(i32::MAX)).contains(&generation){return None;}
        Some(Self{generation, handles:Mutex::new(Handles{next:1,values:HashMap::new()}),
            domain:TlsDomain::new(8,256).ok()?})
    }
    fn insert(&self,value:Handle)->Option<i64>{
        let mut handles=self.handles.lock().ok()?;
        if handles.next>u32::MAX as u64{return None;}
        let id=(self.generation<<32)|(handles.next as i64);
        handles.next+=1;
        handles.values.insert(id,value);
        Some(id)
    }
    fn lookup(&self,id:i64)->Option<Handle>{self.handles.lock().ok()?.values.get(&id).copied()}
    fn config(&self,id:i64)->Option<ConfigId>{match self.lookup(id)?{Handle::Config(v)=>Some(v),_=>None}}
    fn session(&self,id:i64)->Option<SessionId>{match self.lookup(id)?{Handle::Session(v)=>Some(v),_=>None}}
    fn remove(&self,id:i64,session:bool)->Option<Handle>{
        let mut handles=self.handles.lock().ok()?;
        if matches!(handles.values.get(&id)?,Handle::Session(_))!=session{return None;}
        handles.values.remove(&id)
    }
    pub(crate) fn call(&self,op:RawTlsOp,args:&[Value])->i64{self.try_call(op,args).unwrap_or(ERROR)}
    fn try_call(&self,op:RawTlsOp,args:&[Value])->Option<i64>{
        use RawTlsOp::*;
        match (op,args) {
            (ClientConfig,[Value::Bytes(owner)])=>{
                let bytes=owner.try_borrow().ok()?;
                if !(1..=WINDOW).contains(&bytes.len()){return None;}
                let config=self.domain.client_config(&bytes,TlsProtocol::Raw).ok()?;
                match self.insert(Handle::Config(config)){
                    Some(v)=>Some(v),None=>{let _=self.domain.config_drop(config);None}
                }
            }
            (OpenClient,[Value::Int(id),Value::Str(name)])=>{
                let config=self.config(*id)?;
                let session=self.domain.open(config,Some(name.as_bytes())).ok()?;
                match self.insert(Handle::Session(session)){
                    Some(v)=>Some(v),None=>{let _=self.domain.session_drop(session);None}
                }
            }
            (CloseConfig,[Value::Int(id)])=>{
                let Handle::Config(config)=self.remove(*id,false)? else{return None;};
                self.domain.config_drop(config).ok().map(|()|1)
            }
            (CloseSession,[Value::Int(id)])=>{
                let Handle::Session(session)=self.remove(*id,true)? else{return None;};
                self.domain.session_drop(session).ok().map(|()|1)
            }
            (Status,[Value::Int(id)])=>{
                let status=self.domain.status(self.session(*id)?).ok()?;
                Some(if status.failed{16}else{(if status.handshaking{1}else{2}) |
                    (if status.wants_read{4}else{0}) | (if status.wants_write{8}else{0}) |
                    (if status.peer_closed{32}else{0})})
            }
            (CloseNotify,[Value::Int(id)])=>self.domain.close_notify(self.session(*id)?).ok().map(|()|1),
            (TransportEof,[Value::Int(id)])=>self.domain.transport_eof(self.session(*id)?).ok().map(|()|1),
            (Feed|Drain|Write|Read,[Value::Int(id),Value::Bytes(owner),Value::Int(offset),Value::Int(count)])=>{
                let session=self.session(*id)?;
                let offset=usize::try_from(*offset).ok()?;
                let count=usize::try_from(*count).ok()?;
                if !(1..=WINDOW).contains(&count){return None;}
                let end=offset.checked_add(count)?;
                let outcome=match op {
                    Drain|Read=>{
                        let mut bytes=owner.try_borrow_mut().ok()?;
                        let window=bytes.get_mut(offset..end)?;
                        if op==Drain{self.domain.drain(session,window)}else{self.domain.read(session,window)}
                    }
                    Feed|Write=>{
                        let bytes=owner.try_borrow().ok()?;
                        let window=bytes.get(offset..end)?;
                        if op==Feed{self.domain.feed(session,window)}else{self.domain.write(session,window)}
                    }
                    _=>return None,
                }.ok()?;
                Some(match outcome{TlsProgress::Again=>-1,TlsProgress::Count(n) if n<=count=>n as i64,_=>return None})
            }
            _=>None,
        }
    }
}
