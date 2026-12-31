//! WBC 容器（产品格式 `wanglib/1`，运行时 `wbc/1`）：`wangmeta` 类型镜像 +
//! WBC 字节码 + 栈图 + 可选全语言程序段 + 可选诊断源码。
//!
//! `decode` 在返回前完成魔数 / 版本 / 段摘要 / 整体摘要 / 镜像 / 程序段校验，调用方
//! 拿到的 [`Lib2Image`] 可以直接安装。源码段只用于诊断，不参与执行；旧
//! `WANGLIB\x01` / `WANGLIB\x02` 迁移期魔数不再被接受。

use sha2::{Digest, Sha256};

use crate::hybrid::bytecode::{BytecodeError, CodeUnit};
use crate::hybrid::image::{ImageError, WangImage};
use crate::hybrid::program::{ProgramError, WbcProgram};
use crate::hybrid::slab::{NativeSlab, SlabError};
use crate::hybrid::stackmap::{StackMap, StackMapError};
use crate::hybrid::wire::{Reader, WireError, Writer};
use crate::wanglib::ArchiveTarget;
pub(crate) mod schema_type_map;
pub(crate) mod private_field_map;
pub use schema_type_map::{SchemaTypeMap,SchemaTypeEntry};

/// 最终 WBC 线格式魔数（`WANGWBC1`）。
pub const WBC_MAGIC: &[u8; 8] = b"WANGWBC1";
/// 产品格式名与运行时标识（写入 pack sidecar / 策略比对）。
pub const WBC_PRODUCT: &str = "wanglib/1";
pub const WBC_RUNTIME: &str = "wbc/1";

const SECTION_META: u8 = 1;
const SECTION_CODE: u8 = 2;
const SECTION_STACKMAP: u8 = 3;
const SECTION_SOURCE: u8 = 4;
const SECTION_PROGRAM: u8 = 6;
/// 可选段：native-slab / assets；装载期可跳过。
const SECTION_NATIVE_SLAB: u8 = 7;
const SECTION_ASSETS: u8 = 8;
/// 可选能力声明段：WBC 包引用的模块/FFI/NativePointer 能力集合。
const SECTION_CAPABILITIES: u8 = 9;
/// 可选构建 profile 策略快照段（JSON `ModulePolicy`）。
const SECTION_POLICY: u8 = 10;
/// 可选所选构建 profile 名段（UTF-8，用于 `module <X> not allowed by profile <Y>` 诊断）。
const SECTION_PROFILE: u8 = 11;
/// 可选静态文件路径清单段（构建期字面量/常量拼接的 `Fs` 路径，宿主安装前预检）。
const SECTION_STATIC_PATHS: u8 = 12;
/// 可选持久 schema/字段身份段（检查期显式标注的 `@WangSchema`/`@WangRecord`）。
const SECTION_IDENTITY: u8 = 13;
/// 可选 schema 字段默认值段（用于 WBC 热更新增字段按源码 `@Default`/默认构造迁移）。
const SECTION_SCHEMA_DEFAULTS: u8 = 14;
// Required feature marker for nested graph semantics. Older readers reject
// unknown section 15 instead of shallow-copying a new graph's field values.
const SECTION_HOT_GRAPH: u8 = 15;
const HOT_GRAPH_MARKER:&[u8]=b"wang.hot-graph.dag/1";
const SECTION_HOT_GRAPH_COLLECTIONS:u8=16;
const SECTION_HOT_SCHEMA_TYPE_MAP:u8=17;
const SECTION_RECORD_V2:u8=18;
const SECTION_DELEGATE_ABI:u8=19;
const SECTION_SCOPED_CALLABLE:u8=20;
const SECTION_PRIVATE_WIDE_POD:u8=21;
const SECTION_PRIVATE_FIELD_SCOPE:u8=22;
const SECTION_PRIVATE_NOMINAL_BOUND:u8=23;
const SECTION_VERIFIED_VIRTUAL:u8=24;
const SECTION_OWNED_CALLABLE:u8=25;
const SECTION_EMBED_CLASS_FIELDS:u8=26;
const SECTION_EMBED_OPAQUE_RESULT:u8=27;
const SECTION_COLLECTION_ERASURE:u8=28;
const SECTION_CHANNEL_FIELD:u8=29;
const SECTION_NESTED_SCALAR_SUM:u8=30;
const SECTION_USING_RESOURCE:u8=31;
const USING_RESOURCE_MARKER:&[u8]=b"wang.lexical-resource/1";
fn using_resource_section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    use crate::hybrid::bytecode::*;
    let invalid=||Lib2Error::InvalidSchemaIdentities("E_RESOURCE_OWNER: checked using opcode/method provenance mismatch".into());
    let mut rows=Vec::new();
    for (method_index,body) in code.methods.iter().enumerate(){
        let mut found=None;
        for (pc,ins) in body.code.iter().enumerate(){
            if ins.op!=Op::CallBuiltin||!matches!(ins.imm,BUILTIN_USING_ACQUIRE_READER|BUILTIN_USING_IS_OK|BUILTIN_USING_ERROR|BUILTIN_USING_RELEASE|BUILTIN_USING_READER_SIZE|BUILTIN_USING_READER_RANGE|BUILTIN_USING_ACQUIRE_LISTENER|BUILTIN_USING_LISTENER_ADDR|BUILTIN_USING_LISTENER_NONBLOCKING|BUILTIN_USING_LISTENER_ACCEPT){continue;}
            let method=if let Some(method)=found{method}else{
                let mut matches=image.methods.iter().filter(|m|m.code.is_some_and(|c|c.unit==0&&c.method as usize==method_index));
                let method=matches.next().ok_or_else(invalid)?;
                if matches.next().is_some()||!method.flags.contains(crate::hybrid::image::MethodFlags::STATIC)||method.flags.0&(crate::hybrid::image::MethodFlags::NATIVE|crate::hybrid::image::MethodFlags::SOURCE_ONLY|crate::hybrid::image::MethodFlags::VIRTUAL)!=0{return Err(invalid());}
                let program=program.ok_or_else(invalid)?;
                let function=program.functions.iter().find(|f|f.id==method.handle.0);
                let module=program.modules.iter().find(|m|m.id==method.owner.0);
                let owner=image.types.iter().find(|t|t.id==method.owner);
                if !function.zip(module).zip(owner).is_some_and(|((f,m),t)|f.module==m.id&&f.code_index as usize==method_index&&f.name==method.name&&t.name==m.name){return Err(invalid());}
                found=Some(method);method
            };
            rows.push((method.handle.0,method.owner.0,method_index as u32,pc as u32,ins.imm,ins.a,ins.b,ins.c));
        }
    }
    if rows.is_empty(){return Ok(None);}
    let mut w=Writer::new();w.bytes(USING_RESOURCE_MARKER);w.u32(rows.len().try_into().map_err(|_|invalid())?);
    for (method,owner,body,pc,builtin,a,b,c) in rows{w.u32(method);w.u32(owner);w.u32(body);w.u32(pc);w.u32(builtin);w.u8(a);w.u8(b);w.u8(c);}
    Ok(Some(w.buf))
}
const SECTION_PACKED_WBC:u8=32;
const SECTION_POD_TREE:u8=33;
const SECTION_TASK_LIST:u8=34;
const SECTION_TASK_COMPLETIONS:u8=35;
const SECTION_SCALAR_SUM_OWNERS:u8=36;
const SECTION_CLASS_LEASE:u8=37;
const SECTION_SHARED_CLASS:u8=38;
const SECTION_SCALAR_SPILL:u8=39;
const SECTION_TYPED_CLASS_COLLECTION:u8=40;
const SECTION_TASK_FIELD:u8=41;
const SECTION_RC_OPTION_GLOBAL:u8=42;
const SECTION_LOCAL_RC_LIST:u8=43;
const PACKED_WBC_MARKER:&[u8]=b"wang.lexical-packed/1";
fn packed_wbc_section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    use crate::hybrid::bytecode::*;
    let invalid=||Lib2Error::InvalidSchemaIdentities("E_PACKED_OWNER: checked packed opcode/method provenance mismatch".into());
    let mut rows=Vec::new();
    for (method_index,body) in code.methods.iter().enumerate(){
        let mut found=None;
        for (pc,ins) in body.code.iter().enumerate(){
            if ins.op!=Op::CallBuiltin||crate::ir::packed_wbc::Op::decode(ins.imm).is_none(){continue;}
            let method=if let Some(method)=found{method}else{
                let mut matches=image.methods.iter().filter(|m|m.code.is_some_and(|c|c.unit==0&&c.method as usize==method_index));
                let method=matches.next().ok_or_else(invalid)?;
                if matches.next().is_some()||!method.flags.contains(crate::hybrid::image::MethodFlags::STATIC)||method.flags.0&(crate::hybrid::image::MethodFlags::NATIVE|crate::hybrid::image::MethodFlags::SOURCE_ONLY|crate::hybrid::image::MethodFlags::VIRTUAL)!=0{return Err(invalid());}
                let program=program.ok_or_else(invalid)?;
                let function=program.functions.iter().find(|f|f.id==method.handle.0);
                let module=program.modules.iter().find(|m|m.id==method.owner.0);
                let owner=image.types.iter().find(|t|t.id==method.owner);
                if !function.zip(module).zip(owner).is_some_and(|((f,m),t)|f.module==m.id&&f.code_index as usize==method_index&&f.name==method.name&&t.name==m.name){return Err(invalid());}
                found=Some(method);method
            };
            rows.push((method.handle.0,method.owner.0,method_index as u32,pc as u32,ins.imm,ins.a,ins.b,ins.c));
        }
    }
    if rows.is_empty(){return Ok(None);}
    let mut w=Writer::new();w.bytes(PACKED_WBC_MARKER);w.u32(rows.len().try_into().map_err(|_|invalid())?);
    for (method,owner,body,pc,builtin,a,b,c) in rows{w.u32(method);w.u32(owner);w.u32(body);w.u32(pc);w.u32(builtin);w.u8(a);w.u8(b);w.u8(c);}
    Ok(Some(w.buf))
}
const TASK_LIST_MARKER:&[u8]=b"wang.lexical-task-list/1";
fn task_owner_section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit,completion:bool)->Result<Option<Vec<u8>>,Lib2Error>{
    use crate::hybrid::bytecode::*;
    let invalid=||Lib2Error::InvalidSchemaIdentities("E_TASK_LIST_OWNER: exact task-list opcode/method provenance mismatch".into());
    let mut rows=Vec::new();
    for (method_index,body) in code.methods.iter().enumerate(){
        let mut found=None;
        for (pc,ins) in body.code.iter().enumerate(){
            if ins.op!=Op::CallBuiltin||!(if completion{BUILTIN_TASK_COMPLETION_NEW..=BUILTIN_TASK_COMPLETION_CLOSE}else{BUILTIN_TASK_LIST_NEW..=BUILTIN_TASK_LIST_CLEAR}).contains(&ins.imm){continue;}
            let method=if let Some(method)=found{method}else{
                let mut matches=image.methods.iter().filter(|m|m.code.is_some_and(|c|c.unit==0&&c.method as usize==method_index));
                let method=matches.next().ok_or_else(invalid)?;
                if matches.next().is_some()||!method.flags.contains(crate::hybrid::image::MethodFlags::STATIC)||method.flags.0&(crate::hybrid::image::MethodFlags::NATIVE|crate::hybrid::image::MethodFlags::SOURCE_ONLY|crate::hybrid::image::MethodFlags::VIRTUAL)!=0{return Err(invalid());}
                let program=program.ok_or_else(invalid)?;
                let function=program.functions.iter().find(|f|f.id==method.handle.0);
                let module=program.modules.iter().find(|m|m.id==method.owner.0);
                let owner=image.types.iter().find(|t|t.id==method.owner);
                if !function.zip(module).zip(owner).is_some_and(|((f,m),t)|f.module==m.id&&f.code_index as usize==method_index&&f.name==method.name&&t.name==m.name){return Err(invalid());}
                found=Some(method);method
            };
            rows.push((method.handle.0,method.owner.0,method_index as u32,pc as u32,ins.imm,ins.a,ins.b,ins.c));
        }
    }
    if rows.is_empty(){return Ok(None);}
    let mut w=Writer::new();w.bytes(if completion{b"wang.task-completion-owner/1"}else{TASK_LIST_MARKER});w.u32(rows.len().try_into().map_err(|_|invalid())?);
    for (method,owner,body,pc,builtin,a,b,c) in rows{w.u32(method);w.u32(owner);w.u32(body);w.u32(pc);w.u32(builtin);w.u8(a);w.u8(b);w.u8(c);}
    Ok(Some(w.buf))
}
fn task_list_section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    task_owner_section(image,program,code,false)
}
fn task_completion_section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    task_owner_section(image,program,code,true)
}
// Required exact method/instruction rows distinguish this lexical lifetime
// protocol from old archives that never tracked these scalar host slots.
fn scalar_sum_owner_section(image:&WangImage,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    use crate::hybrid::bytecode::*;
    let invalid=||Lib2Error::InvalidSchemaIdentities("E_WBC_SCALAR_SUM_OWNER: exact method/instruction provenance mismatch".into());
    let mut rows=Vec::new();
    for (i,body) in code.methods.iter().enumerate(){
        let mut method=None;
        for (pc,ins) in body.code.iter().enumerate(){
            if ins.op!=Op::CallBuiltin||!(BUILTIN_SCALAR_SUM_BIND..=BUILTIN_SCALAR_SUM_END_TEMPS).contains(&ins.imm){continue;}
            let m=if let Some(m)=method{m}else{
                let mut matches=image.methods.iter().filter(|m|m.code.is_some_and(|c|c.unit==0&&c.method as usize==i));
                let m=matches.next().ok_or_else(invalid)?;
                if matches.next().is_some()||m.flags.0&(crate::hybrid::image::MethodFlags::NATIVE|crate::hybrid::image::MethodFlags::SOURCE_ONLY)!=0{return Err(invalid());}
                method=Some(m);m
            };
            rows.push((m.handle.0,m.owner.0,i as u32,pc as u32,ins.imm,ins.a,ins.b,ins.c));
        }
    }
    if rows.is_empty(){return Ok(None);}
    let mut w=Writer::new();w.bytes(b"wang.scalar-sum-lexical-owners/1");w.u32(rows.len().try_into().map_err(|_|invalid())?);
    for (method,owner,body,pc,builtin,a,b,c) in rows{w.u32(method);w.u32(owner);w.u32(body);w.u32(pc);w.u32(builtin);w.u8(a);w.u8(b);w.u8(c);}
    Ok(Some(w.buf))
}
const NESTED_SCALAR_SUM_MARKER:&[u8]=b"wang.nested-scalar-sum/1";
/// Canonical exact boundary and instruction rows. Older readers reject the
/// required section; current readers reject missing and mismatched rows.
fn nested_scalar_sum_section(image:&WangImage,program:Option<&WbcProgram>,code:&CodeUnit)->Result<Option<Vec<u8>>,Lib2Error>{
    use crate::hybrid::abi::AbiType;
    use crate::hybrid::bytecode::Op;
    use crate::types::InlineSum;
    let mut signatures=Vec::new();
    for method in &image.methods{
        if !method.has_nested_sum_abi(){continue;}
        let Some(c)=method.code else{return Err(Lib2Error::InvalidSchemaIdentities("nested scalar sum method requires code".into()));};
        if c.unit!=0||code.methods.get(c.method as usize).is_none(){return Err(Lib2Error::InvalidSchemaIdentities("nested scalar sum method code missing".into()));}
        let program=program.ok_or_else(||Lib2Error::InvalidSchemaIdentities("nested scalar sum ABI requires exact Program provenance".into()))?;
        let function=program.functions.iter().find(|f|f.id==method.handle.0);
        let module=program.modules.iter().find(|m|m.id==method.owner.0);
        let owner=image.types.iter().find(|t|t.id==method.owner);
        if !function.zip(module).zip(owner).is_some_and(|((f,m),t)|f.module==m.id&&f.code_index==c.method&&f.name==method.name&&t.name==m.name){
            return Err(Lib2Error::InvalidSchemaIdentities("nested scalar sum ABI Program identity mismatch".into()));
        }
        let mut has_nested=false;
        for (slot,abi) in method.abi.params.iter().enumerate().map(|(i,t)|(i as u32,*t)).chain(std::iter::once((u32::MAX,method.abi.ret))){
            if let AbiType::NestedSum(layout)=abi{
                let checked=InlineSum::from_code(layout).filter(|l|l.private_scalar_sum_boundary()).ok_or_else(||Lib2Error::InvalidSchemaIdentities("nested scalar sum ABI descriptor invalid".into()))?;
                has_nested|=checked.has_nested();
                signatures.push((method.handle.0,method.owner.0,c.method,method.flags.0,slot,layout));
            }
        }
        if !has_nested{return Err(Lib2Error::InvalidSchemaIdentities("flat-only method cannot declare private nested scalar sum ABI".into()));}
    }
    signatures.sort_unstable();
    let mut operations=Vec::new();
    for (method,m) in code.methods.iter().enumerate(){
        for (pc,ins) in m.code.iter().enumerate(){
            let op=match ins.op{Op::SumMake=>0,Op::SumVariant=>1,Op::SumPayload=>2,Op::SumEquals=>3,_=>continue};
            if InlineSum::from_code(ins.imm).is_some_and(InlineSum::has_nested){
                operations.push((method as u32,pc as u32,op,ins.a,ins.b,ins.c,ins.imm));
            }
        }
    }
    if signatures.is_empty()&&operations.is_empty(){return Ok(None);}
    let mut w=Writer::new();w.bytes(NESTED_SCALAR_SUM_MARKER);
    w.u32(signatures.len().try_into().map_err(|_|Lib2Error::InvalidSchemaIdentities("too many nested scalar sum boundary rows".into()))?);
    for (method,owner,code,flags,slot,layout) in signatures{w.u32(method);w.u32(owner);w.u32(code);w.u32(flags);w.u32(slot);w.u32(layout);}
    w.u32(operations.len().try_into().map_err(|_|Lib2Error::InvalidSchemaIdentities("too many nested scalar sum operations".into()))?);
    for (method,pc,op,a,b,c,layout) in operations{w.u32(method);w.u32(pc);w.u8(op);w.u8(a);w.u8(b);w.u8(c);w.u32(layout);}
    Ok(Some(w.buf))
}
const OWNED_CALLABLE_MARKER:&[u8]=b"wang.owned-callable/1";
// Canonical method rows bind the new lifetime mode to the exact
// ABI bytes and private thunk identity rather than just a feature bit.
fn owned_callable_payload(image:&WangImage)->Option<Vec<u8>>{
    let mut methods=image.methods.iter().filter(|m|m.has_owned_callable_abi()||m.name.starts_with(crate::ir::scoped_callable::OWNED_THUNK_PREFIX)).collect::<Vec<_>>();
    if methods.is_empty(){return None;}
    methods.sort_by_key(|m|m.handle.0);
    let mut out=OWNED_CALLABLE_MARKER.to_vec();
    out.extend_from_slice(&(methods.len() as u32).to_le_bytes());
    for m in methods{
        out.extend_from_slice(&m.handle.0.to_le_bytes());
        out.extend_from_slice(&m.owner.0.to_le_bytes());
        out.extend_from_slice(&m.flags.0.to_le_bytes());
        out.extend_from_slice(&m.code.map_or(u32::MAX,|c|c.method).to_le_bytes());
        out.extend_from_slice(&(m.name.len() as u32).to_le_bytes());out.extend_from_slice(m.name.as_bytes());
        let abi=m.abi.canonical_bytes();
        out.extend_from_slice(&(abi.len() as u32).to_le_bytes());out.extend_from_slice(&abi);
    }
    Some(out)
}
const PRIVATE_WIDE_POD_MARKER:&[u8]=b"wang.private-wide-pod/1";
const SCOPED_CALLABLE_MARKER:&[u8]=b"wang.scoped-callable/1";
const DELEGATE_ABI_MARKER:&[u8]=b"wang.delegate.abi/1";
const RECORD_V2_MARKER:&[u8]=b"wang.record.graph/2";
const HOT_COLLECTION_MARKER:&str="wang.hot-graph.collections/1";
const MAX_HOT_GRAPH_GLOBALS:usize=4096;
const MAX_SCHEMA_IDENTITIES: usize = 4096;
const MAX_SCHEMA_FIELDS: usize = 4096;
const MAX_SCHEMA_DEFAULTS: usize = 65_536;
const MAX_SCHEMA_DEFAULT_DEPTH: usize = 32;
const MAX_IDENTITY_TEXT_BYTES: usize = 4096;
/// profile 名上限（字节）。
const MAX_PROFILE_NAME_BYTES: usize = 256;
/// 静态路径条数上限与单条字节上限。
const MAX_STATIC_PATHS: usize = 4096;
const MAX_STATIC_PATH_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub enum Lib2Error {
    BadMagic,
    UnsupportedVersion(u8),
    Truncated,
    AbiMismatch { expected: u32, found: u32 },
    BadTarget(String),
    DuplicateSection(u8),
    UnknownSection(u8),
    MissingMeta,
    MissingCode,
    MissingStackMap,
    SectionHashMismatch(u8),
    DigestMismatch,
    TrailingBytes,
    Wire(WireError),
    Image(ImageError),
    Code(BytecodeError),
    StackMap(StackMapError),
    Program(ProgramError),
    Slab(SlabError),
    Unit(crate::hybrid::bytecode::UnitError),
    InvalidCapabilities(String),
    InvalidPolicy(String),
    InvalidProfile(String),
    InvalidStaticPaths(String),
    InvalidSchemaIdentities(String),
    InvalidSchemaDefaults(String),
}

impl From<WireError> for Lib2Error {
    fn from(e: WireError) -> Self { Lib2Error::Wire(e) }
}
impl From<ImageError> for Lib2Error {
    fn from(e: ImageError) -> Self { Lib2Error::Image(e) }
}
impl From<BytecodeError> for Lib2Error {
    fn from(e: BytecodeError) -> Self { Lib2Error::Code(e) }
}
impl From<StackMapError> for Lib2Error {
    fn from(e: StackMapError) -> Self { Lib2Error::StackMap(e) }
}
impl From<SlabError> for Lib2Error {
    fn from(e: SlabError) -> Self { Lib2Error::Slab(e) }
}
impl From<ProgramError> for Lib2Error {
    fn from(e: ProgramError) -> Self { Lib2Error::Program(e) }
}
impl From<crate::hybrid::bytecode::UnitError> for Lib2Error {
    fn from(e: crate::hybrid::bytecode::UnitError) -> Self { Lib2Error::Unit(e) }
}

impl std::fmt::Display for Lib2Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Lib2Error {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WbcSchemaFieldIdentity {
    pub field_id: String,
    pub declared_id: u32,
    pub name: Option<String>,
    pub ty: Option<String>,
    pub wire: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WbcSchemaIdentity {
    pub schema_id: String,
    pub package_namespace: String,
    pub module: String,
    pub kind: String,
    pub declared_id: String,
    pub version: u32,
    pub class: String,
    pub fields: Vec<WbcSchemaFieldIdentity>,
    pub reserved: Vec<WbcSchemaFieldIdentity>,
}

fn valid_identity_hex_id(id: &str, prefix: &str) -> bool {
    id.len() == prefix.len() + 64
        && id.starts_with(prefix)
        && id[prefix.len()..].bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn validate_schema_identity(entry: &WbcSchemaIdentity) -> Result<(), Lib2Error> {
    let bad = |message: &str| Lib2Error::InvalidSchemaIdentities(message.to_string());
    if !valid_identity_hex_id(&entry.schema_id, "wsch1:") {
        return Err(bad("invalid schema id"));
    }
    if !crate::hot_schema::valid_id(&entry.package_namespace)
        || entry.package_namespace.is_empty()
        || entry.package_namespace.len() > MAX_IDENTITY_TEXT_BYTES
    {
        return Err(bad("invalid schema package namespace"));
    }
    if !matches!(entry.kind.as_str(), "hot" | "record") {
        return Err(bad("schema kind must be hot or record"));
    }
    if !crate::hot_schema::valid_id(&entry.declared_id)
        || entry.declared_id.is_empty()
        || entry.declared_id.len() > MAX_IDENTITY_TEXT_BYTES
    {
        return Err(bad("invalid declared schema id"));
    }
    if entry.version == 0 {
        return Err(bad("schema version must be positive"));
    }
    if entry.class.is_empty()
        || entry.module.is_empty()
        || entry.class.len() > MAX_IDENTITY_TEXT_BYTES
        || entry.module.len() > MAX_IDENTITY_TEXT_BYTES
    {
        return Err(bad("schema class or module is invalid"));
    }
    if entry.fields.len() > MAX_SCHEMA_FIELDS || entry.reserved.len() > MAX_SCHEMA_FIELDS {
        return Err(bad("schema field count exceeds limit"));
    }
    for (list, active) in [(&entry.fields, true), (&entry.reserved, false)] {
        let mut prior_id = 0u32;
        for field in list {
            if field.declared_id == 0 || field.declared_id <= prior_id {
                return Err(bad("schema field ids must be positive and strictly increasing"));
            }
            prior_id = field.declared_id;
            if !valid_identity_hex_id(&field.field_id, "wfld1:") {
                return Err(bad("invalid field id"));
            }
            if active {
                if field.name.as_deref().is_none_or(|v| v.is_empty() || v.len() > MAX_IDENTITY_TEXT_BYTES)
                    || field.ty.as_deref().is_none_or(|v| v.is_empty() || v.len() > MAX_IDENTITY_TEXT_BYTES)
                    || field.wire.is_some()
                {
                    return Err(bad("active schema field requires name and type only"));
                }
            } else if field.name.is_some()
                || field.ty.is_some()
                || field
                    .wire
                    .as_deref()
                    .is_some_and(|v| v.is_empty() || v.len() > MAX_IDENTITY_TEXT_BYTES)
            {
                return Err(bad("reserved schema field accepts only optional wire type"));
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum WbcSchemaDefaultValue {
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(String),
    /// 源码中的 `@Default` 注解非法或无法解析；迁移到该字段时显式拒绝。
    Invalid(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WbcSchemaDefaultEntry {
    pub schema_id: String,
    pub declared_id: u32,
    pub value: WbcSchemaDefaultValue,
}

fn validate_schema_default_value(
    value: &WbcSchemaDefaultValue,
    _depth: usize,
    nodes: &mut usize,
) -> Result<(), Lib2Error> {
    let bad = |message: &str| Lib2Error::InvalidSchemaDefaults(message.to_string());
    *nodes = nodes.checked_add(1).ok_or_else(|| bad("schema default node count overflow"))?;
    if *nodes > MAX_SCHEMA_DEFAULTS {
        return Err(bad("schema default node count exceeds limit"));
    }
    match value {
        WbcSchemaDefaultValue::Bool(_) | WbcSchemaDefaultValue::Int(_) | WbcSchemaDefaultValue::UInt(_) => {}
        WbcSchemaDefaultValue::Float(f) => {
            if !f.is_finite() {
                return Err(bad("schema default float must be finite"));
            }
        }
        WbcSchemaDefaultValue::Str(text) => {
            if text.len() > MAX_IDENTITY_TEXT_BYTES {
                return Err(bad("schema default string exceeds limit"));
            }
        }
        WbcSchemaDefaultValue::Invalid(text) => {
            if text.is_empty() || text.len() > MAX_IDENTITY_TEXT_BYTES {
                return Err(bad("schema default invalid reason is empty or too long"));
            }
        }
    }
    Ok(())
}

fn validate_schema_defaults(
    entries: &[WbcSchemaDefaultEntry],
    identities: &[WbcSchemaIdentity],
) -> Result<(), Lib2Error> {
    let bad = |message: &str| Lib2Error::InvalidSchemaDefaults(message.to_string());
    if entries.len() > MAX_SCHEMA_DEFAULTS {
        return Err(bad("schema default entry count exceeds limit"));
    }
    let mut prior: Option<(&str, u32)> = None;
    let mut nodes = 0usize;
    for entry in entries {
        if !valid_identity_hex_id(&entry.schema_id, "wsch1:") {
            return Err(bad("invalid schema default schema id"));
        }
        if entry.declared_id == 0 {
            return Err(bad("schema default declared id must be positive"));
        }
        if prior.is_some_and(|previous| previous >= (entry.schema_id.as_str(), entry.declared_id)) {
            return Err(bad("schema defaults must be unique and sorted by schema_id and declared_id"));
        }
        prior = Some((entry.schema_id.as_str(), entry.declared_id));
        validate_schema_default_value(&entry.value, 0, &mut nodes)?;
        let Some(schema) = identities.iter().find(|schema| schema.schema_id == entry.schema_id) else {
            return Err(bad("schema default references unknown schema id"));
        };
        if !schema.fields.iter().any(|field| field.declared_id == entry.declared_id) {
            return Err(bad("schema default references unknown active field id"));
        }
    }
    Ok(())
}

fn encode_schema_default_value(
    w: &mut Writer,
    value: &WbcSchemaDefaultValue,
) -> Result<(), Lib2Error> {
    match value {
        WbcSchemaDefaultValue::Bool(v) => {
            w.u8(0);
            w.u8(u8::from(*v));
        }
        WbcSchemaDefaultValue::Int(v) => {
            w.u8(1);
            w.u64(*v as u64);
        }
        WbcSchemaDefaultValue::UInt(v) => {
            w.u8(2);
            w.u64(*v);
        }
        WbcSchemaDefaultValue::Float(v) => {
            w.u8(3);
            w.u64(v.to_bits());
        }
        WbcSchemaDefaultValue::Str(text) => {
            w.u8(4);
            w.str(text);
        }
        WbcSchemaDefaultValue::Invalid(reason) => {
            w.u8(5);
            w.str(reason);
        }
    }
    Ok(())
}

fn decode_schema_default_value(
    r: &mut Reader,
    _depth: usize,
    nodes: &mut usize,
) -> Result<WbcSchemaDefaultValue, Lib2Error> {
    let bad = |message: &str| Lib2Error::InvalidSchemaDefaults(message.to_string());
    *nodes = nodes
        .checked_add(1)
        .ok_or_else(|| bad("schema default node count overflow"))?;
    if *nodes > MAX_SCHEMA_DEFAULTS {
        return Err(bad("schema default node count exceeds limit"));
    }
    match r.u8()? {
        0 => match r.u8()? {
            0 => Ok(WbcSchemaDefaultValue::Bool(false)),
            1 => Ok(WbcSchemaDefaultValue::Bool(true)),
            _ => Err(bad("invalid schema default bool")),
        },
        1 => Ok(WbcSchemaDefaultValue::Int(r.u64()? as i64)),
        2 => Ok(WbcSchemaDefaultValue::UInt(r.u64()?)),
        3 => {
            let value = f64::from_bits(r.u64()?);
            if !value.is_finite() {
                return Err(bad("schema default float must be finite"));
            }
            Ok(WbcSchemaDefaultValue::Float(value))
        }
        4 => Ok(WbcSchemaDefaultValue::Str(r.str()?)),
        5 => Ok(WbcSchemaDefaultValue::Invalid(r.str()?)),
        _ => Err(bad("invalid schema default value tag")),
    }
}

impl WbcSchemaDefaultEntry {
    pub fn encode(&self) -> Result<Vec<u8>, Lib2Error> {
        let mut w = Writer::new();
        w.str(&self.schema_id);
        w.u32(self.declared_id);
        encode_schema_default_value(&mut w, &self.value)?;
        Ok(w.buf)
    }

    pub fn decode(r: &mut Reader, nodes: &mut usize) -> Result<Self, Lib2Error> {
        let schema_id = r.str()?;
        let declared_id = r.u32()?;
        let value = decode_schema_default_value(r, 0, nodes)?;
        Ok(Self {
            schema_id,
            declared_id,
            value,
        })
    }
}

fn has_nested_hot_graph(entries:&[WbcSchemaIdentity])->bool{
    entries.iter().any(|entry|entry.fields.iter().any(|field|
        field.ty.as_deref().is_some_and(crate::hot_schema::graph::graph_text)))
}
pub(crate) fn collection_graph_fields(entries:&[WbcSchemaIdentity])->bool{
    entries.iter().any(|entry|entry.fields.iter().any(|field|
        field.ty.as_deref().is_some_and(crate::hot_schema::graph::collection_text)))
}
fn exact_graph_target<'a>(entries:&'a [WbcSchemaIdentity],target:&str)->Option<&'a WbcSchemaIdentity>{
    entries.binary_search_by(|child|child.schema_id.as_str().cmp(target)).ok()
        .and_then(|index|entries.get(index)).filter(|child|child.kind=="hot")
}
fn validate_canonical_graph_ids(entries:&[WbcSchemaIdentity])->Result<(),Lib2Error>{
    for entry in entries.iter().filter(|entry|entry.kind=="hot") {
        if entry.schema_id!=crate::stable_symbols::schema_identity_id(&entry.package_namespace,&entry.kind,&entry.declared_id)
            ||entry.fields.iter().chain(&entry.reserved).any(|field|
                field.field_id!=crate::stable_symbols::field_identity_id(&entry.schema_id,field.declared_id)){
            return Err(Lib2Error::InvalidSchemaIdentities("nested hot graph has noncanonical persistent schema or field identity".into()));
        }
    }
    Ok(())
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct HotGraphGlobalEntry {
    pub slot:u32,
    /// Canonical collection descriptor, never an erased Ref tag.
    pub ty:String,
}
fn validate_graph_globals(globals:&[HotGraphGlobalEntry],entries:&[WbcSchemaIdentity],program:Option<&WbcProgram>,type_map:Option<&SchemaTypeMap>)->Result<(),Lib2Error>{
    if globals.len()>MAX_HOT_GRAPH_GLOBALS{
        return Err(Lib2Error::InvalidSchemaIdentities("typed hot collection global limit exceeded".into()));
    }
    let modules:std::collections::HashMap<_,_>=program.into_iter().flat_map(|p|p.modules.iter()).map(|m|(m.id,m.name.as_str())).collect();
    let mut prior=None;
    for root in globals{
        if prior.is_some_and(|slot|slot>=root.slot){
            return Err(Lib2Error::InvalidSchemaIdentities("typed hot collection slots must be sorted unique".into()));
        }
        prior=Some(root.slot);
        let Some(shape)=crate::hot_schema::graph::parse(&root.ty).filter(|_|crate::hot_schema::graph::collection_text(&root.ty)) else{
            return Err(Lib2Error::InvalidSchemaIdentities("invalid hot global collection descriptor".into()));
        };
        let program=program.ok_or_else(||Lib2Error::InvalidSchemaIdentities("typed hot globals need program metadata".into()))?;
        let global=program.globals.get(root.slot as usize).filter(|g|g.slot==root.slot&&g.hot&&g.reg_type==3)
            .ok_or_else(||Lib2Error::InvalidSchemaIdentities("typed hot collection slot is not an exact hot Ref global".into()))?;
        if let Some(id)=shape.schema_id(){
            let module=modules.get(&global.module)
                .ok_or_else(||Lib2Error::InvalidSchemaIdentities("typed hot collection module missing".into()))?;
            if exact_graph_target(entries,id).is_none_or(|schema|schema.module!=*module && !type_map.is_some_and(|map|map.module_path(global.module)==Some(*module)&&map.namespace==schema.package_namespace)){
                return Err(Lib2Error::InvalidSchemaIdentities("typed hot collection root has no exact same-package target schema".into()));
            }
        }
    }
    if !globals.is_empty(){validate_canonical_graph_ids(entries)?;}
    Ok(())
}

fn validate_schema_identities(entries: &[WbcSchemaIdentity]) -> Result<(), Lib2Error> {
    if entries.len() > MAX_SCHEMA_IDENTITIES {
        return Err(Lib2Error::InvalidSchemaIdentities(format!(
            "schema identity count {} exceeds limit {MAX_SCHEMA_IDENTITIES}",
            entries.len()
        )));
    }
    let mut prior: Option<&str> = None;
    for entry in entries {
        validate_schema_identity(entry)?;
        if prior.is_some_and(|previous| previous >= entry.schema_id.as_str()) {
            return Err(Lib2Error::InvalidSchemaIdentities(
                "schema identities must be unique and sorted by schema_id".into(),
            ));
        }
        prior = Some(entry.schema_id.as_str());
    }
    for entry in entries {
        for field in &entry.fields {
            let Some(text)=field.ty.as_deref().filter(|ty|crate::hot_schema::graph::graph_text(ty)) else{continue;};
            let shape=crate::hot_schema::graph::parse(text).ok_or_else(||
                Lib2Error::InvalidSchemaIdentities("invalid nested hot field descriptor".into()))?;
            if entry.kind!="hot" || shape.schema_id().is_some_and(|target|
                exact_graph_target(entries,target).is_none_or(|child|child.package_namespace!=entry.package_namespace)){
                return Err(Lib2Error::InvalidSchemaIdentities("nested hot field has no exact same-package target schema".into()));
            }
        }
    }
    // Graph-enabled images authenticate persistent IDs, not printable shape.
    // Legacy scalar-only section13 encoding remains byte-compatible.
    if has_nested_hot_graph(entries){validate_canonical_graph_ids(entries)?;}
    Ok(())
}

fn encode_schema_field(w: &mut Writer, field: &WbcSchemaFieldIdentity) -> Result<(), Lib2Error> {
    w.str(&field.field_id);
    w.u32(field.declared_id);
    for value in [&field.name, &field.ty, &field.wire] {
        match value {
            Some(text) => {
                w.u8(1);
                w.str(text);
            }
            None => w.u8(0),
        }
    }
    Ok(())
}

fn decode_schema_field(r: &mut Reader) -> Result<WbcSchemaFieldIdentity, Lib2Error> {
    let field_id = r.str()?;
    let declared_id = r.u32()?;
    let mut optional = || -> Result<Option<String>, Lib2Error> {
        match r.u8()? {
            0 => Ok(None),
            1 => Ok(Some(r.str()?)),
            _ => Err(Lib2Error::InvalidSchemaIdentities(
                "invalid optional schema field text marker".into(),
            )),
        }
    };
    let name = optional()?;
    let ty = optional()?;
    let wire = optional()?;
    Ok(WbcSchemaFieldIdentity {
        field_id,
        declared_id,
        name,
        ty,
        wire,
    })
}

impl WbcSchemaIdentity {
    pub fn encode(&self) -> Result<Vec<u8>, Lib2Error> {
        validate_schema_identity(self)?;
        let mut w = Writer::new();
        w.str(&self.schema_id);
        w.str(&self.package_namespace);
        w.str(&self.module);
        w.str(&self.kind);
        w.str(&self.declared_id);
        w.u32(self.version);
        w.str(&self.class);
        w.u32(self.fields.len() as u32);
        for field in &self.fields {
            encode_schema_field(&mut w, field)?;
        }
        w.u32(self.reserved.len() as u32);
        for field in &self.reserved {
            encode_schema_field(&mut w, field)?;
        }
        Ok(w.buf)
    }

    pub fn decode(r: &mut Reader) -> Result<Self, Lib2Error> {
        let schema_id = r.str()?;
        let package_namespace = r.str()?;
        let module = r.str()?;
        let kind = r.str()?;
        let declared_id = r.str()?;
        let version = r.u32()?;
        let class = r.str()?;
        let fields_len = r.u32()? as usize;
        if fields_len > MAX_SCHEMA_FIELDS {
            return Err(Lib2Error::InvalidSchemaIdentities(
                "schema field count exceeds limit".into(),
            ));
        }
        let mut fields = Vec::with_capacity(fields_len.min(64));
        for _ in 0..fields_len {
            fields.push(decode_schema_field(r)?);
        }
        let reserved_len = r.u32()? as usize;
        if reserved_len > MAX_SCHEMA_FIELDS {
            return Err(Lib2Error::InvalidSchemaIdentities(
                "schema reserved field count exceeds limit".into(),
            ));
        }
        let mut reserved = Vec::with_capacity(reserved_len.min(64));
        for _ in 0..reserved_len {
            reserved.push(decode_schema_field(r)?);
        }
        let entry = Self {
            schema_id,
            package_namespace,
            module,
            kind,
            declared_id,
            version,
            class,
            fields,
            reserved,
        };
        validate_schema_identity(&entry)?;
        Ok(entry)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lib2Image {
    pub target: ArchiveTarget,
    pub image: WangImage,
    pub code: CodeUnit,
    /// 与 `code` 中方法一一对应的 safepoint 栈图按下标存放；纯标量无引用方法可用空栈图。
    pub stackmaps: Vec<StackMap>,
    pub source: Option<String>,
    /// 可选全语言程序段（模块 / 类型 / 函数 / 常量池 / 导入 / 异常 / async / 调试）。
    pub program: Option<WbcProgram>,
    /// 可选首发包 native slab（携带 target/ABI/CPU 特性/布局摘要；热更包永不携带）。
    pub native_slab: Option<NativeSlab>,
    /// 镜像声明的能力集合（排序去重）；宿主/Embed 在安装前校验。
    pub required_capabilities: Vec<String>,
    /// 构建时生效的 profile 策略快照；`None` 表示开放默认策略。
    pub policy: Option<crate::manifest::ModulePolicy>,
    /// 构建时显式选择的 profile 名；`None` 表示默认/未选择 profile。
    pub selected_profile: Option<String>,
    /// 构建期可静态判定的 `Fs` 路径字面量清单（排序去重）；宿主可在安装前预检。
    pub static_paths: Vec<String>,
    /// 包限定持久 schema/字段身份（按 schema_id 排序）；从显式标注构建，空表示没有可发布身份。
    pub schema_identities: Vec<WbcSchemaIdentity>,
    /// 与持久 schema 字段对应的已解析默认值（用于 WBC 热更新增字段迁移）。
    pub schema_defaults: Vec<WbcSchemaDefaultEntry>,
    pub hot_graph_globals:Vec<HotGraphGlobalEntry>,
    pub schema_type_map:Option<SchemaTypeMap>,
}

// Canonical required side section: only private-wide boundary rows carry
// full layout hashes, so the common AbiType remains compact.
fn private_wide_pod_section(image:&WangImage)->Result<Option<Vec<u8>>,Lib2Error>{
    use crate::hybrid::abi::AbiType;
    if !image.methods.iter().any(|m|m.has_private_wide_pod_abi()){return Ok(None);}
    let checked=super::pod_tree::shapes(image).map_err(|e|Lib2Error::InvalidSchemaIdentities(e.to_string()))?;
    let wide_defs=image.types.iter().filter(|t|checked.all.contains_key(&t.id)).map(|t|(t.id,t)).collect::<std::collections::HashMap<_,_>>();
    let mut rows=Vec::new();
    for method in &image.methods{
        for (i,ty) in method.abi.params.iter().enumerate().map(|(i,t)|(i as u32,*t)).chain(std::iter::once((u32::MAX,method.abi.ret))){
            if let AbiType::PrivateWidePod(nominal)=ty{
                let def=wide_defs.get(&nominal).copied().ok_or_else(||Lib2Error::InvalidSchemaIdentities("invalid private wide POD boundary nominal layout".into()))?;
                rows.push((method.handle.0,i,nominal.0,def.layout.size_bytes,def.layout.align_bytes,def.layout_hash));
            }
        }
    }
    if rows.is_empty(){return Ok(None);}
    rows.sort_by_key(|r|(r.0,r.1));
    let mut w=Writer::new();
    w.bytes(PRIVATE_WIDE_POD_MARKER);
    w.u32(rows.len().try_into().map_err(|_|Lib2Error::InvalidSchemaIdentities("too many private wide POD ABI rows".into()))?);
    for (method,slot,nominal,size,align,layout) in rows{
        w.u32(method);w.u32(slot);w.u32(nominal);w.u32(size);w.u32(align);w.buf.extend_from_slice(&layout);
    }
    Ok(Some(w.buf))
}
fn private_pod_tree_section(image:&WangImage)->Result<Option<Vec<u8>>,Lib2Error>{
    let shapes=super::pod_tree::shapes(image).map_err(|e|Lib2Error::InvalidSchemaIdentities(e.to_string()))?;
    if shapes.tree.is_empty(){return Ok(None);}
    let mut defs=image.types.iter().filter(|t|shapes.tree.contains(&t.id)).collect::<Vec<_>>();
    defs.sort_by_key(|t|t.id.0);
    let mut w=Writer::new();w.bytes(b"wang.private-pod-tree/1");w.u32(defs.len() as u32);
    for def in defs{
        let shape=shapes.all[&def.id];
        w.u32(def.id.0);w.u32(def.layout.size_bytes);w.u32(def.layout.align_bytes);
        w.u32(shape.required as u32);w.u32(shape.pairs as u32);w.buf.extend_from_slice(&def.layout_hash);
        let children=def.fields.iter().filter_map(|f|if let crate::hybrid::image::TypeRef::Ref(child)=f.ty{Some((f.offset,child))}else{None}).collect::<Vec<_>>();
        w.u32(children.len() as u32);
        for (offset,child) in children{w.u32(offset);w.u32(child.0);}
    }
    Ok(Some(w.buf))
}
impl Lib2Image {
    pub(crate) fn validate_packed_wbc(&self)->Result<bool,Lib2Error>{
        let enabled=packed_wbc_section(&self.image,self.program.as_ref(),&self.code)?.is_some();
        if enabled&&self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("packed owners have no external native slab ABI".into()));}
        if enabled{
            for cap in ["List","Bytes"]{if !self.required_capabilities.iter().any(|c|c==cap){return Err(Lib2Error::InvalidCapabilities(format!("checked packed owners require declared {cap} capability")));}}
            if self.code.methods.iter().flat_map(|m|m.code.iter()).any(|i|i.op==crate::hybrid::bytecode::Op::CallBuiltin&&matches!(crate::ir::packed_wbc::Op::decode(i.imm),Some(crate::ir::packed_wbc::Op::Load4|crate::ir::packed_wbc::Op::Store4)))&&!self.required_capabilities.iter().any(|c|c=="Simd"){
                return Err(Lib2Error::InvalidCapabilities("packed SIMD requires declared Simd capability".into()));
            }
        }
        Ok(enabled)
    }
    pub(crate) fn validate_task_lists(&self)->Result<bool,Lib2Error>{
        let enabled=task_list_section(&self.image,self.program.as_ref(),&self.code)?.is_some();
        if enabled{
            if self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("Task list has no external native slab ABI".into()));}
            for cap in ["List","Task"]{if !self.required_capabilities.iter().any(|c|c==cap){return Err(Lib2Error::InvalidCapabilities(format!("checked Task list requires declared {cap} capability")));}}
        }
        Ok(enabled)
    }
    pub(crate) fn validate_task_completions(&self)->Result<bool,Lib2Error>{
        let enabled=task_completion_section(&self.image,self.program.as_ref(),&self.code)?.is_some();
        if enabled && (self.native_slab.is_some()||!self.required_capabilities.iter().any(|c|c=="Task")){
            return Err(Lib2Error::InvalidCapabilities("completion owner requires exact Task capability and no native slab".into()));
        }
        Ok(enabled)
    }
    pub(crate) fn validate_shared_class_owners(&self)->Result<Option<super::shared_class::Authority>,Lib2Error>{
        super::shared_class::inspect(&self.image,self.program.as_ref(),&self.code).map_err(|e|Lib2Error::InvalidSchemaIdentities(format!("E_WBC_SHARED_CLASS: {e}")))
    }
    pub(crate) fn validate_scalar_spills(&self)->Result<super::scalar_spill::Layouts,Lib2Error>{
        let proof=super::scalar_spill::inspect(self.program.as_ref(),&self.code).map_err(|e|Lib2Error::InvalidSchemaIdentities(format!("E_WBC_SCALAR_SPILL: {e}")))?;
        if !proof.is_empty()&&self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_SCALAR_SPILL: native slab unsupported".into()));}Ok(proof)
    }
    pub(crate) fn validate_class_owners(&self)->Result<Option<super::class_lease::Authority>,Lib2Error>{
        let proof=super::class_lease::inspect(&self.image,self.program.as_ref(),&self.code).map_err(|e|Lib2Error::InvalidSchemaIdentities(format!("E_WBC_CLASS_OWNER: {e}")))?;
        if proof.is_some()&&self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_CLASS_OWNER: lexical classes have no native slab ABI".into()));}
        Ok(proof)
    }
    pub(crate) fn validate_scalar_sum_owners(&self)->Result<bool,Lib2Error>{
        Ok(scalar_sum_owner_section(&self.image,&self.code)?.is_some())
    }
    pub(crate) fn validate_using_resources(&self)->Result<bool,Lib2Error>{
        let enabled=using_resource_section(&self.image,self.program.as_ref(),&self.code)?.is_some();
        if enabled&&self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("using leases have no external native slab ABI".into()));}
        if enabled{
            use crate::hybrid::bytecode::*;
            let mut needs_sys=false;let mut needs_net=false;
            for ins in self.code.methods.iter().flat_map(|m|m.code.iter()).filter(|i|i.op==Op::CallBuiltin){
                needs_sys|=matches!(ins.imm,BUILTIN_USING_ACQUIRE_READER|BUILTIN_USING_READER_SIZE|BUILTIN_USING_READER_RANGE);
                needs_net|=matches!(ins.imm,BUILTIN_USING_ACQUIRE_LISTENER|BUILTIN_USING_LISTENER_ADDR|BUILTIN_USING_LISTENER_NONBLOCKING|BUILTIN_USING_LISTENER_ACCEPT);
            }
            if !needs_sys&&!needs_net{return Err(Lib2Error::InvalidSchemaIdentities("E_RESOURCE_OWNER: missing acquisition protocol".into()));}
            for (needed,cap) in [(needs_sys,"Sys"),(needs_net,"Net")]{if needed&&!self.required_capabilities.iter().any(|c|c==cap){return Err(Lib2Error::InvalidCapabilities(format!("checked using requires declared {cap} capability")));}}
        }
        Ok(enabled)
    }
    pub(crate) fn validate_delegate_abi(&self)->Result<(),Lib2Error>{
        self.image.validate()?;
        if self.image.methods.iter().any(|m|m.has_private_class_owner_abi()||m.has_delegate_abi()||m.has_scoped_callable_abi()||m.has_private_wide_pod_abi()||m.has_private_nominal_bound()||m.has_nested_sum_abi()||m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK))&&self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("typed delegate ABI is not a native slab boundary".into()));}
        Ok(())
    }
    pub(crate) fn validate_schema_type_map(&self)->Result<(),Lib2Error>{
        crate::record::v2::validate_metadata(&self.schema_identities).map_err(Lib2Error::InvalidSchemaIdentities)?;
        schema_type_map::validate(self.schema_type_map.as_ref(),&self.schema_identities,&self.hot_graph_globals,self.program.as_ref(),&self.image)?;
        validate_graph_globals(&self.hot_graph_globals,&self.schema_identities,self.program.as_ref(),self.schema_type_map.as_ref())
    }

    /// 构造并校验。栈图数量必须等于字节码方法数量；程序段按下标边界校验。
    pub fn new(
        target: ArchiveTarget,
        image: WangImage,
        code: CodeUnit,
        stackmaps: Vec<StackMap>,
        source: Option<String>,
        program: Option<WbcProgram>,
    ) -> Result<Self, Lib2Error> {
        image.validate()?;
        for map in &stackmaps {
            map.validate()?;
        }
        if stackmaps.len() != code.methods.len() {
            return Err(Lib2Error::MissingStackMap);
        }
        if let Some(program) = &program {
            program.validate(code.methods.len() as u32)?;
        }
        Ok(Self {
            target,
            image,
            code,
            stackmaps,
            source,
            program,
            native_slab: None,
            required_capabilities: Vec::new(),
            policy: None,
            selected_profile: None,
            static_paths: Vec::new(),
            schema_identities: Vec::new(),
            schema_defaults: Vec::new(),
            hot_graph_globals:Vec::new(),
            schema_type_map:None,
        })
    }

    fn validate_profile_name(profile: &str) -> Result<(), Lib2Error> {
        if profile.is_empty() {
            return Err(Lib2Error::InvalidProfile("empty profile name".into()));
        }
        if profile.len() > MAX_PROFILE_NAME_BYTES {
            return Err(Lib2Error::InvalidProfile(format!(
                "profile name is {} bytes, limit is {MAX_PROFILE_NAME_BYTES}",
                profile.len()
            )));
        }
        Ok(())
    }

    fn validate_static_paths(paths: &[String]) -> Result<(), Lib2Error> {
        if paths.len() > MAX_STATIC_PATHS {
            return Err(Lib2Error::InvalidStaticPaths(format!(
                "static path count {} exceeds limit {MAX_STATIC_PATHS}",
                paths.len()
            )));
        }
        for (index, path) in paths.iter().enumerate() {
            if path.is_empty() {
                return Err(Lib2Error::InvalidStaticPaths("empty static path".into()));
            }
            if path.len() > MAX_STATIC_PATH_BYTES {
                return Err(Lib2Error::InvalidStaticPaths(format!(
                    "static path is {} bytes, limit is {MAX_STATIC_PATH_BYTES}",
                    path.len()
                )));
            }
            if paths[..index].iter().any(|prior| prior == path) {
                return Err(Lib2Error::InvalidStaticPaths(format!(
                    "duplicate static path `{path}`"
                )));
            }
        }
        Ok(())
    }

    /// Common normal-activation authority check for disk and directly
    /// constructed in-memory images. Not an old-format migration parser.
    pub(crate) fn validate_canonical_authority(&self)->Result<(),Lib2Error>{
        if self.required_capabilities.len()>4096{return Err(Lib2Error::InvalidCapabilities("too many capabilities".into()));}
        let mut seen=std::collections::BTreeSet::new();
        for key in &self.required_capabilities{
            crate::manifest::validate_authority_key(key).map_err(Lib2Error::InvalidCapabilities)?;
            if !seen.insert(key){return Err(Lib2Error::InvalidCapabilities(format!("duplicate capability `{key}`")));}
        }
        if let Some(policy)=&self.policy{policy.validate_canonical().map_err(Lib2Error::InvalidPolicy)?;}
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, Lib2Error> {
        self.validate_canonical_authority()?;
        // 编码前再校验一次，防止绕过 `new` 直接构造出的不一致镜像被写出。
        self.image.validate()?;
        if self.stackmaps.len() != self.code.methods.len() {
            return Err(Lib2Error::MissingStackMap);
        }
        let mut sections: Vec<(u8, Vec<u8>)> = Vec::new();
        sections.push((SECTION_META, self.image.encode()));
        sections.push((SECTION_CODE, self.code.encode()));
        let mut sm = Writer::new();
        sm.u32(self.stackmaps.len() as u32);
        for map in &self.stackmaps {
            sm.bytes(&map.encode());
        }
        sections.push((SECTION_STACKMAP, sm.buf));
        if let Some(src) = &self.source {
            sections.push((SECTION_SOURCE, src.as_bytes().to_vec()));
        }
        if let Some(program) = &self.program {
            sections.push((SECTION_PROGRAM, program.encode()));
        }
        if let Some(slab) = &self.native_slab {
            slab.validate()?;
            sections.push((SECTION_NATIVE_SLAB, slab.encode()?));
        }
        if self.required_capabilities.len() > 4096 {
            return Err(Lib2Error::InvalidCapabilities(format!(
                "capability count {} exceeds limit",
                self.required_capabilities.len()
            )));
        }
        for (index, capability) in self.required_capabilities.iter().enumerate() {
            if capability.is_empty() {
                return Err(Lib2Error::InvalidCapabilities("empty capability name".into()));
            }
            if self.required_capabilities[..index].iter().any(|prior| prior == capability) {
                return Err(Lib2Error::InvalidCapabilities(format!(
                    "duplicate capability `{capability}`"
                )));
            }
        }
        if !self.required_capabilities.is_empty() {
            let mut cap = Writer::new();
            cap.u32(self.required_capabilities.len() as u32);
            for capability in &self.required_capabilities {
                cap.str(capability);
            }
            sections.push((SECTION_CAPABILITIES, cap.buf));
        }
        if let Some(policy) = &self.policy {
            let payload = serde_json::to_vec(policy)
                .map_err(|error| Lib2Error::InvalidPolicy(error.to_string()))?;
            sections.push((SECTION_POLICY, payload));
        }
        if let Some(profile) = &self.selected_profile {
            Self::validate_profile_name(profile)?;
            let mut payload = Writer::new();
            payload.str(profile);
            sections.push((SECTION_PROFILE, payload.buf));
        }
        if !self.static_paths.is_empty() {
            Self::validate_static_paths(&self.static_paths)?;
            let mut payload = Writer::new();
            payload.u32(self.static_paths.len() as u32);
            for path in &self.static_paths {
                payload.str(path);
            }
            sections.push((SECTION_STATIC_PATHS, payload.buf));
        }
        if !self.schema_identities.is_empty() {
            validate_schema_identities(&self.schema_identities)?;
            let mut payload = Writer::new();
            payload.u32(self.schema_identities.len() as u32);
            for entry in &self.schema_identities {
                let bytes = entry.encode()?;
                payload.bytes(&bytes);
            }
            sections.push((SECTION_IDENTITY, payload.buf));
        }
        if !self.schema_defaults.is_empty() {
            validate_schema_defaults(&self.schema_defaults, &self.schema_identities)?;
            let mut payload = Writer::new();
            payload.u32(self.schema_defaults.len() as u32);
            for entry in &self.schema_defaults {
                let bytes = entry.encode()?;
                payload.bytes(&bytes);
            }
            sections.push((SECTION_SCHEMA_DEFAULTS, payload.buf));
        }

        self.validate_schema_type_map()?;
        let collections=collection_graph_fields(&self.schema_identities)||!self.hot_graph_globals.is_empty();
        if has_nested_hot_graph(&self.schema_identities)||collections{
            sections.push((SECTION_HOT_GRAPH,HOT_GRAPH_MARKER.to_vec()));
        }
        if collections{
            let mut payload=Writer::new();
            payload.str(HOT_COLLECTION_MARKER);
            payload.u32(self.hot_graph_globals.len() as u32);
            for entry in &self.hot_graph_globals{payload.u32(entry.slot);payload.str(&entry.ty);}
            sections.push((SECTION_HOT_GRAPH_COLLECTIONS,payload.buf));
        }
        if let Some(map)=&self.schema_type_map{sections.push((SECTION_HOT_SCHEMA_TYPE_MAP,map.encode()));}
        if crate::record::v2::feature(&self.schema_identities){sections.push((SECTION_RECORD_V2,RECORD_V2_MARKER.to_vec()));}
        self.validate_delegate_abi()?;
        if self.image.methods.iter().any(|m|m.has_delegate_abi()){sections.push((SECTION_DELEGATE_ABI,DELEGATE_ABI_MARKER.to_vec()));}
        if self.image.methods.iter().any(|m|m.has_scoped_callable_abi()||m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK)){sections.push((SECTION_SCOPED_CALLABLE,SCOPED_CALLABLE_MARKER.to_vec()));}
        if let Some(payload)=owned_callable_payload(&self.image){sections.push((SECTION_OWNED_CALLABLE,payload));}
        if let Some(payload)=private_wide_pod_section(&self.image)?{sections.push((SECTION_PRIVATE_WIDE_POD,payload));}
        if let Some(payload)=private_field_map::section(&self.image,self.program.as_ref())?{sections.push((SECTION_PRIVATE_FIELD_SCOPE,payload));}
        if let Some(payload)=super::nominal_bound_abi::section(&self.image,self.program.as_ref())?{sections.push((SECTION_PRIVATE_NOMINAL_BOUND,payload));}
        if let Some(payload)=super::virtual_abi::section(&self.image,self.program.as_ref(),&self.code)?{sections.push((SECTION_VERIFIED_VIRTUAL,payload));}
        if let Some(payload)=super::embed_fields::section(&self.image,self.program.as_ref())?{sections.push((SECTION_EMBED_CLASS_FIELDS,payload));}
        if let Some(payload)=super::embed_call::section(&self.image,self.program.as_ref())?{sections.push((SECTION_EMBED_OPAQUE_RESULT,payload));}
        if let Some(payload)=super::collection_erasure::section(&self.code)?{
            if self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("typed collection erasure has no native slab ABI".into()));}
            sections.push((SECTION_COLLECTION_ERASURE,payload));
        }
        if let Some(payload)=super::channel_field::section(&self.image,self.program.as_ref(),&self.code)?{
            if self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("typed Channel field has no native slab handle ABI".into()));}
            sections.push((SECTION_CHANNEL_FIELD,payload));
        }

        if let Some(payload)=super::task_field::plan(&self.image,self.program.as_ref(),&self.code)?.marker{
            if self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("E_TASK_FIELD_IDENTITY: no native slab ABI".into()));}
            sections.push((SECTION_TASK_FIELD,payload));
        }
        if let Some(payload)=super::rc_option_global::plan(&self.image,self.program.as_ref(),&self.code)?.marker {
            if self.native_slab.is_some() { return Err(super::rc_option_global::invalid()); }
            sections.push((SECTION_RC_OPTION_GLOBAL,payload));
        }
        if let Some(payload)=super::local_rc_list::plan(&self.image,self.program.as_ref(),&self.code)?.marker {
            if self.native_slab.is_some(){return Err(super::local_rc_list::bad());}
            sections.push((SECTION_LOCAL_RC_LIST,payload));
        }
        if let Some(payload)=nested_scalar_sum_section(&self.image,self.program.as_ref(),&self.code)?{
            if self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("nested scalar sums have no native slab ABI".into()));}
            sections.push((SECTION_NESTED_SCALAR_SUM,payload));
        }

        if let Some(section)=private_pod_tree_section(&self.image)?{
            if self.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("private POD tree has no external native slab ABI".into()));}
            sections.push((SECTION_POD_TREE,section));
        }
        if self.validate_packed_wbc()?{
            sections.push((SECTION_PACKED_WBC,packed_wbc_section(&self.image,self.program.as_ref(),&self.code)?.expect("verified packed section")));
        }
        if self.validate_using_resources()?{
            let payload=using_resource_section(&self.image,self.program.as_ref(),&self.code)?.expect("verified using section");
            sections.push((SECTION_USING_RESOURCE,payload));
        }
        if self.validate_task_lists()?{
            sections.push((SECTION_TASK_LIST,task_list_section(&self.image,self.program.as_ref(),&self.code)?.expect("verified Task list section")));
        }
        if self.validate_task_completions()?{
            sections.push((SECTION_TASK_COMPLETIONS,task_completion_section(&self.image,self.program.as_ref(),&self.code)?.expect("verified completion section")));
        }
        if self.validate_scalar_sum_owners()?{
            sections.push((SECTION_SCALAR_SUM_OWNERS,scalar_sum_owner_section(&self.image,&self.code)?.expect("verified scalar owner section")));
        }
        if let Some(marker)=super::scalar_spill::section(&self.validate_scalar_spills()?){sections.push((SECTION_SCALAR_SPILL,marker));}
        if let Some(proof)=self.validate_class_owners()?{sections.push((SECTION_CLASS_LEASE,super::class_lease::section(&proof).map_err(|e|Lib2Error::InvalidSchemaIdentities(e.into()))?));}
        if let Some(proof)=self.validate_shared_class_owners()?{sections.push((SECTION_SHARED_CLASS,super::shared_class::section(&proof).map_err(|e|Lib2Error::InvalidSchemaIdentities(e.into()))?));if let Some(marker)=super::shared_class::collection_section(&proof).map_err(|e|Lib2Error::InvalidSchemaIdentities(e.into()))?{sections.push((SECTION_TYPED_CLASS_COLLECTION,marker));}}
        let mut out=Vec::new();
        out.extend_from_slice(WBC_MAGIC);
        out.extend_from_slice(&self.image.abi_version.to_le_bytes());
        let target_tag = self.target.tag();
        let mut head = Writer::new();
        head.str(target_tag);
        out.extend_from_slice(&head.buf);

        for (id, payload) in &sections {
            let digest = Sha256::digest(payload);
            out.push(*id);
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&digest);
            out.extend_from_slice(payload);
        }
        let total = Sha256::digest(&out);
        out.extend_from_slice(&total);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, Lib2Error> {
        // 1. 魔数与整体摘要。
        let magic = bytes.get(..8).ok_or(Lib2Error::Truncated)?;
        if magic != WBC_MAGIC {
            if magic.get(..7) == Some(b"WANGLIB") {
                return Err(Lib2Error::UnsupportedVersion(magic[7]));
            }
            return Err(Lib2Error::BadMagic);
        }
        if bytes.len() < 8 + 4 + 32 {
            return Err(Lib2Error::Truncated);
        }
        let body_end = bytes.len() - 32;
        let (body, digest) = bytes.split_at(body_end);
        let expected = Sha256::digest(body);
        if expected.as_slice() != digest {
            return Err(Lib2Error::DigestMismatch);
        }

        let mut r = Reader::new(body);
        r.take(8)?;
        let abi_version = r.u32()?;
        if abi_version != crate::hybrid::abi::WY_ABI_VERSION {
            return Err(Lib2Error::AbiMismatch {
                expected: crate::hybrid::abi::WY_ABI_VERSION,
                found: abi_version,
            });
        }
        let target_tag = r.str()?;
        let target = ArchiveTarget::parse_tag(&target_tag).map_err(|_| Lib2Error::BadTarget(target_tag))?;

        let mut meta: Option<Vec<u8>> = None;
        let mut code_bytes: Option<Vec<u8>> = None;
        let mut stack_bytes: Option<Vec<u8>> = None;
        let mut source: Option<String> = None;
        let mut program_bytes: Option<Vec<u8>> = None;
        let mut slab_bytes: Option<Vec<u8>> = None;
        let mut capability_bytes: Option<Vec<u8>> = None;
        let mut policy_bytes: Option<Vec<u8>> = None;
        let mut profile_bytes: Option<Vec<u8>> = None;
        let mut static_paths_bytes: Option<Vec<u8>> = None;
        let mut identity_bytes: Option<Vec<u8>> = None;
        let mut defaults_bytes: Option<Vec<u8>> = None;
        let mut graph_marker: Option<Vec<u8>> = None;
        let mut collection_bytes:Option<Vec<u8>>=None;
        let mut type_map_bytes:Option<Vec<u8>>=None;
        let mut record_v2_marker:Option<Vec<u8>>=None;
        let mut delegate_abi_marker=None;
        let mut scoped_callable_marker=None;
        let mut owned_callable_marker=None;
        let mut private_wide_marker=None;
        let mut private_field_marker=None;
        let mut embed_field_marker=None;
        let mut embed_opaque_result_marker=None;
        let mut collection_erasure_marker=None;
        let mut channel_field_marker=None;
        let mut task_field_marker=None;
        let mut rc_option_global_marker=None;let mut local_rc_list_marker=None;
        let mut nested_sum_marker=None;
        let mut using_resource_marker=None;
        let mut packed_wbc_marker=None;
        let mut pod_tree_marker=None;
        let mut task_list_marker=None;
        let mut task_completion_marker=None;
        let mut scalar_sum_owner_marker=None;
        let mut class_owner_marker=None;let mut shared_class_marker=None;let mut typed_collection_marker=None;
        let mut scalar_spill_marker=None;
        let mut private_nominal_marker=None;
        let mut verified_virtual_marker=None;
        let mut seen = [false; SECTION_LOCAL_RC_LIST as usize + 1];
        while r.remaining() > 0 {
            let id = r.u8()?;
            if id == 0 || id as usize >= seen.len() {
                return Err(Lib2Error::UnknownSection(id));
            }
            if seen[id as usize] {
                return Err(Lib2Error::DuplicateSection(id));
            }
            seen[id as usize] = true;
            let len = r.u32()? as usize;
            let hash = r.take(32)?;
            let payload = r.take(len)?;
            if Sha256::digest(payload).as_slice() != hash {
                return Err(Lib2Error::SectionHashMismatch(id));
            }
            match id {
                SECTION_META => meta = Some(payload.to_vec()),
                SECTION_CODE => code_bytes = Some(payload.to_vec()),
                SECTION_STACKMAP => stack_bytes = Some(payload.to_vec()),
                SECTION_SOURCE => {
                    source = Some(String::from_utf8(payload.to_vec()).map_err(|_| Lib2Error::Wire(WireError::BadUtf8))?)
                }
                SECTION_PROGRAM => program_bytes = Some(payload.to_vec()),
                SECTION_NATIVE_SLAB => slab_bytes = Some(payload.to_vec()),
                SECTION_CAPABILITIES => capability_bytes = Some(payload.to_vec()),
                SECTION_POLICY => policy_bytes = Some(payload.to_vec()),
                SECTION_PROFILE => profile_bytes = Some(payload.to_vec()),
                SECTION_STATIC_PATHS => static_paths_bytes = Some(payload.to_vec()),
                SECTION_IDENTITY => identity_bytes = Some(payload.to_vec()),
                SECTION_SCHEMA_DEFAULTS => defaults_bytes = Some(payload.to_vec()),
                SECTION_HOT_GRAPH => graph_marker=Some(payload.to_vec()),
                SECTION_HOT_GRAPH_COLLECTIONS=>collection_bytes=Some(payload.to_vec()),
                SECTION_HOT_SCHEMA_TYPE_MAP=>type_map_bytes=Some(payload.to_vec()),
                SECTION_RECORD_V2=>record_v2_marker=Some(payload.to_vec()),
                SECTION_DELEGATE_ABI=>delegate_abi_marker=Some(payload.to_vec()),
                SECTION_SCOPED_CALLABLE=>scoped_callable_marker=Some(payload.to_vec()),
                SECTION_OWNED_CALLABLE=>owned_callable_marker=Some(payload.to_vec()),
                SECTION_PRIVATE_WIDE_POD=>private_wide_marker=Some(payload.to_vec()),
                SECTION_PRIVATE_FIELD_SCOPE=>private_field_marker=Some(payload.to_vec()),
                SECTION_EMBED_CLASS_FIELDS=>embed_field_marker=Some(payload.to_vec()),
                SECTION_EMBED_OPAQUE_RESULT=>embed_opaque_result_marker=Some(payload.to_vec()),
                SECTION_COLLECTION_ERASURE=>collection_erasure_marker=Some(payload.to_vec()),
                SECTION_CHANNEL_FIELD=>channel_field_marker=Some(payload.to_vec()),
                SECTION_TASK_FIELD=>task_field_marker=Some(payload.to_vec()),
                SECTION_RC_OPTION_GLOBAL=>rc_option_global_marker=Some(payload.to_vec()),
                SECTION_LOCAL_RC_LIST=>local_rc_list_marker=Some(payload.to_vec()),
                SECTION_NESTED_SCALAR_SUM=>nested_sum_marker=Some(payload.to_vec()),
                SECTION_USING_RESOURCE=>using_resource_marker=Some(payload.to_vec()),
                SECTION_PACKED_WBC=>packed_wbc_marker=Some(payload.to_vec()),
                SECTION_POD_TREE=>pod_tree_marker=Some(payload.to_vec()),
                SECTION_TASK_LIST=>task_list_marker=Some(payload.to_vec()),
                SECTION_TASK_COMPLETIONS=>task_completion_marker=Some(payload.to_vec()),
                SECTION_SCALAR_SUM_OWNERS=>scalar_sum_owner_marker=Some(payload.to_vec()),
                SECTION_CLASS_LEASE=>class_owner_marker=Some(payload.to_vec()),
                SECTION_SHARED_CLASS=>shared_class_marker=Some(payload.to_vec()),
                SECTION_TYPED_CLASS_COLLECTION=>typed_collection_marker=Some(payload.to_vec()),
                SECTION_SCALAR_SPILL=>scalar_spill_marker=Some(payload.to_vec()),
                SECTION_PRIVATE_NOMINAL_BOUND=>private_nominal_marker=Some(payload.to_vec()),
                SECTION_VERIFIED_VIRTUAL=>verified_virtual_marker=Some(payload.to_vec()),
                // 可选段：assets 未识别时跳过，不参与校验。
                SECTION_ASSETS => {}
                _ => return Err(Lib2Error::UnknownSection(id)),
            }
        }

        let image = WangImage::decode(&meta.ok_or(Lib2Error::MissingMeta)?)?;
        if image.abi_version != abi_version {
            return Err(Lib2Error::AbiMismatch { expected: abi_version, found: image.abi_version });
        }
        let code = CodeUnit::decode(&code_bytes.ok_or(Lib2Error::MissingCode)?)?;
        let stack_section = stack_bytes.ok_or(Lib2Error::MissingStackMap)?;
        let mut sr = Reader::new(&stack_section);
        let map_count = sr.u32()? as usize;
        if map_count != code.methods.len() {
            return Err(Lib2Error::MissingStackMap);
        }
        let mut stackmaps = Vec::with_capacity(map_count.min(64));
        for _ in 0..map_count {
            stackmaps.push(StackMap::decode(sr.bytes()?)?);
        }
        if sr.remaining() != 0 {
            return Err(Lib2Error::TrailingBytes);
        }
        let program = match program_bytes {
            Some(bytes) => Some(WbcProgram::decode(&bytes, code.methods.len() as u32)?),
            None => None,
        };
        let mut lib = Self::new(target, image, code, stackmaps, source, program)?;
        if let Some(bytes) = slab_bytes {
            lib.set_native_slab(NativeSlab::decode(&bytes)?)?;
        }
        if let Some(bytes) = capability_bytes {
            let mut cr = Reader::new(&bytes);
            let count = cr.u32()? as usize;
            if count > 4096 {
                return Err(Lib2Error::InvalidCapabilities(format!(
                    "capability count {count} exceeds limit"
                )));
            }
            let mut capabilities = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                let capability = cr.str()?;
                if capability.is_empty() {
                    return Err(Lib2Error::InvalidCapabilities("empty capability name".into()));
                }
                if capabilities.iter().any(|existing| existing == &capability) {
                    return Err(Lib2Error::InvalidCapabilities(format!(
                        "duplicate capability `{capability}`"
                    )));
                }
                capabilities.push(capability);
            }
            if cr.remaining() != 0 {
                return Err(Lib2Error::InvalidCapabilities("trailing capability bytes".into()));
            }
            lib.required_capabilities = capabilities;
        }
        // A forged exact host opcode cannot omit the same Sys declaration
        // a checked source call requires. Admission then enforces host/profile.
        if lib.code.methods.iter().flat_map(|method| &method.code).any(|instruction| {
            instruction.op == crate::hybrid::bytecode::Op::CallBuiltin
                && matches!(instruction.imm, crate::hybrid::bytecode::BUILTIN_FS_READ_BYTE_RANGE | crate::hybrid::bytecode::BUILTIN_FS_OPEN_BYTE_READER | crate::hybrid::bytecode::BUILTIN_FS_BYTE_READER_SIZE | crate::hybrid::bytecode::BUILTIN_FS_READ_BYTE_READER_RANGE | crate::hybrid::bytecode::BUILTIN_FS_CLOSE_BYTE_READER | crate::hybrid::bytecode::BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE | crate::hybrid::bytecode::BUILTIN_FS_READ_PRIVATE_SESSION_TOKEN | crate::hybrid::bytecode::BUILTIN_FS_READ_PRIVATE_BYTE_READER | crate::hybrid::bytecode::BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC | crate::hybrid::bytecode::BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER | crate::hybrid::bytecode::BUILTIN_FS_OPEN_NEW_BYTE_WRITER | crate::hybrid::bytecode::BUILTIN_FS_APPEND_BYTE_WRITER | crate::hybrid::bytecode::BUILTIN_FS_COMMIT_BYTE_WRITER | crate::hybrid::bytecode::BUILTIN_FS_ABORT_BYTE_WRITER | crate::hybrid::bytecode::BUILTIN_GUI_SURFACE_OPEN | crate::hybrid::bytecode::BUILTIN_GUI_SUBMIT_FRAME | crate::hybrid::bytecode::BUILTIN_GUI_READBACK | crate::hybrid::bytecode::BUILTIN_GUI_SURFACE_CLOSE | crate::hybrid::bytecode::BUILTIN_GUI_TEXTURE_UPLOAD | crate::hybrid::bytecode::BUILTIN_GUI_CPU_WINDOW_OPEN | crate::hybrid::bytecode::BUILTIN_GUI_WINDOW_RESIZE | crate::hybrid::bytecode::BUILTIN_GUI_WINDOW_SET_ICON | crate::hybrid::bytecode::BUILTIN_GUI_WINDOW_APP_DIRECTORY | crate::hybrid::bytecode::BUILTIN_GUI_WINDOW_INFO | crate::hybrid::bytecode::BUILTIN_GUI_WINDOW_POLL | crate::hybrid::bytecode::BUILTIN_GUI_WINDOW_CLOSE | crate::hybrid::bytecode::BUILTIN_GUI_CPU_WINDOW_BEGIN | crate::hybrid::bytecode::BUILTIN_GUI_CPU_WINDOW_WRITE_TILE | crate::hybrid::bytecode::BUILTIN_GUI_CPU_WINDOW_COMMIT | crate::hybrid::bytecode::BUILTIN_GUI_CPU_WINDOW_CANCEL | crate::hybrid::bytecode::BUILTIN_GUI_CPU_WINDOW_READBACK_TILE | crate::hybrid::bytecode::BUILTIN_GUI_TEXTURE_CLOSE | crate::hybrid::bytecode::BUILTIN_FONT_FACE_BEGIN | crate::hybrid::bytecode::BUILTIN_FONT_FACE_APPEND | crate::hybrid::bytecode::BUILTIN_FONT_FACE_FINISH | crate::hybrid::bytecode::BUILTIN_FONT_FACE_ABORT | crate::hybrid::bytecode::BUILTIN_FONT_FACE_CLOSE | crate::hybrid::bytecode::BUILTIN_FONT_FACE_INFO | crate::hybrid::bytecode::BUILTIN_FONT_FACE_SHAPE | crate::hybrid::bytecode::BUILTIN_FONT_FACE_RASTER | crate::hybrid::bytecode::BUILTIN_FONT_FACE_OUTLINE | crate::hybrid::bytecode::BUILTIN_FONT_FACE_RASTER_REGION | crate::hybrid::bytecode::BUILTIN_FONT_FACE_SHAPE_AT_SIZE | crate::hybrid::bytecode::BUILTIN_MSI_AUTHORING_DATABASE | crate::hybrid::bytecode::BUILTIN_AUDIO_OUTPUT_DEFAULT_AVAILABILITY)        }) && !lib.required_capabilities.iter().any(|cap| cap == "Sys") {
            return Err(Lib2Error::InvalidCapabilities("checked file operation requires declared Sys capability".into()));
        }
        if lib.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==crate::hybrid::bytecode::Op::CallBuiltin&&i.imm==crate::hybrid::bytecode::BUILTIN_TASK_COOPERATIVE_AFTER_MS)&&!lib.required_capabilities.iter().any(|c|c=="Task"){
            return Err(Lib2Error::InvalidCapabilities("cooperative local timer requires Task capability".into()));
        }
        if lib.code.methods.iter().flat_map(|method|&method.code).any(|i|i.op==crate::hybrid::bytecode::Op::CallBuiltin && (crate::hybrid::bytecode::BUILTIN_NET_MONOTONIC_MS..=crate::hybrid::bytecode::BUILTIN_NET_TCP_RECV_INTO).contains(&i.imm)) {
            if !lib.required_capabilities.iter().any(|c|c=="Net"){return Err(Lib2Error::InvalidCapabilities("exact network readiness requires Net capability".into()));}
            if lib.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==crate::hybrid::bytecode::Op::CallBuiltin&&i.imm==crate::hybrid::bytecode::BUILTIN_NET_TCP_AWAIT_READY)&&!lib.required_capabilities.iter().any(|c|c=="Task"){return Err(Lib2Error::InvalidCapabilities("TCP readiness Task requires Task capability".into()));}
        }
        if lib.code.methods.iter().flat_map(|m|&m.code).any(|i|i.op==crate::hybrid::bytecode::Op::CallBuiltin &&
            (crate::hybrid::bytecode::BUILTIN_NET_TLS_RAW_CLIENT_CONFIG..=crate::hybrid::bytecode::BUILTIN_NET_TLS_RAW_CLOSE_SESSION).contains(&i.imm))
            && !lib.required_capabilities.iter().any(|c|c=="Net"){
            return Err(Lib2Error::InvalidCapabilities("typed raw TLS requires declared Net capability".into()));
        }
        if lib.code.methods.iter().flat_map(|method| &method.code).any(|instruction| {
            instruction.op == crate::hybrid::bytecode::Op::CallBuiltin
                && matches!(instruction.imm,crate::hybrid::bytecode::BUILTIN_NET_TRY_UDP_BIND | crate::hybrid::bytecode::BUILTIN_NET_TRY_TCP_LISTEN | crate::hybrid::bytecode::BUILTIN_NET_TRY_CLOSE)
        }) && !lib.required_capabilities.iter().any(|cap| cap == "Net") {
            return Err(Lib2Error::InvalidCapabilities("checked TCP listen/UDP bind requires declared Net capability".into()));
        }
        if lib.code.methods.iter().flat_map(|method| &method.code).any(|instruction| {
            instruction.op == crate::hybrid::bytecode::Op::CallBuiltin
                && matches!(instruction.imm, crate::hybrid::bytecode::BUILTIN_CRYPTO_SECURE_RANDOM_BYTES | crate::hybrid::bytecode::BUILTIN_CRYPTO_VERIFY_ED25519 | crate::hybrid::bytecode::BUILTIN_CRYPTO_SHA256_BEGIN | crate::hybrid::bytecode::BUILTIN_CRYPTO_SHA256_APPEND | crate::hybrid::bytecode::BUILTIN_CRYPTO_SHA256_FINISH | crate::hybrid::bytecode::BUILTIN_CRYPTO_SHA256_ABORT)
        }) && !lib.required_capabilities.iter().any(|cap| cap=="Crypto") {
            return Err(Lib2Error::InvalidCapabilities("secure random/Ed25519 operation requires declared Crypto capability".into()));
        }
        if let Some(bytes) = policy_bytes {
            let policy: crate::manifest::ModulePolicy = serde_json::from_slice(&bytes)
                .map_err(|error| Lib2Error::InvalidPolicy(error.to_string()))?;
            lib.policy = Some(policy);
        }
        lib.validate_canonical_authority()?;
        if let Some(bytes) = profile_bytes {
            let mut pr = Reader::new(&bytes);
            let profile = pr.str()?;
            if pr.remaining() != 0 {
                return Err(Lib2Error::InvalidProfile("trailing profile bytes".into()));
            }
            Self::validate_profile_name(&profile)?;
            lib.selected_profile = Some(profile);
        }
        if let Some(bytes) = static_paths_bytes {
            let mut sr = Reader::new(&bytes);
            let count = sr.u32()? as usize;
            if count > MAX_STATIC_PATHS {
                return Err(Lib2Error::InvalidStaticPaths(format!(
                    "static path count {count} exceeds limit {MAX_STATIC_PATHS}"
                )));
            }
            let mut paths = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                paths.push(sr.str()?);
            }
            if sr.remaining() != 0 {
                return Err(Lib2Error::InvalidStaticPaths("trailing static path bytes".into()));
            }
            Self::validate_static_paths(&paths)?;
            lib.static_paths = paths;
        }
        if let Some(bytes) = identity_bytes {
            let mut ir = Reader::new(&bytes);
            let count = ir.u32()? as usize;
            if count > MAX_SCHEMA_IDENTITIES {
                return Err(Lib2Error::InvalidSchemaIdentities(format!(
                    "schema identity count {count} exceeds limit {MAX_SCHEMA_IDENTITIES}"
                )));
            }
            let mut entries = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                let mut er = Reader::new(ir.bytes()?);
                let entry = WbcSchemaIdentity::decode(&mut er)?;
                if er.remaining() != 0 {
                    return Err(Lib2Error::InvalidSchemaIdentities(
                        "trailing schema identity bytes".into(),
                    ));
                }
                entries.push(entry);
            }
            if ir.remaining() != 0 {
                return Err(Lib2Error::InvalidSchemaIdentities(
                    "trailing schema identity section bytes".into(),
                ));
            }
            validate_schema_identities(&entries)?;
            lib.schema_identities = entries;
        }
        let has_collection_section=collection_bytes.is_some();
        if let Some(bytes)=collection_bytes{
            let mut cr=Reader::new(&bytes);
            if cr.str()?!=HOT_COLLECTION_MARKER{
                return Err(Lib2Error::InvalidSchemaIdentities("invalid typed hot collection feature marker".into()));
            }
            let count=cr.u32()? as usize;
            if count>MAX_HOT_GRAPH_GLOBALS{return Err(Lib2Error::InvalidSchemaIdentities("typed hot collection global limit exceeded".into()));}
            let mut entries=Vec::with_capacity(count.min(64));
            for _ in 0..count{entries.push(HotGraphGlobalEntry{slot:cr.u32()?,ty:cr.str()?});}
            if cr.remaining()!=0{return Err(Lib2Error::InvalidSchemaIdentities("trailing typed hot collection section bytes".into()));}
            lib.hot_graph_globals=entries;
        }
        lib.schema_type_map=type_map_bytes.as_deref().map(SchemaTypeMap::decode).transpose()?;
        lib.validate_schema_type_map()?;
        lib.validate_delegate_abi()?;
        let expected_virtual=super::virtual_abi::section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if verified_virtual_marker.as_deref()!=expected_virtual.as_deref(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_VIRTUAL_SIGNATURE: required verified virtual marker missing, invalid or unexpected".into()));
        }
        let expected_nominal=super::nominal_bound_abi::section(&lib.image,lib.program.as_ref())?;
        if private_nominal_marker.as_deref()!=expected_nominal.as_deref(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_GENERIC_BOUND_ARGUMENT: required private nominal bound marker missing, invalid or unexpected".into()));
        }
        let expected_using=using_resource_section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if using_resource_marker.as_deref()!=expected_using.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_RESOURCE_OWNER: required exact lexical-resource marker missing, invalid or unexpected".into()));}
        lib.validate_using_resources()?;
        let expected_packed=packed_wbc_section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if packed_wbc_marker.as_deref()!=expected_packed.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_PACKED_OWNER: required exact lexical packed marker missing, invalid or unexpected".into()));}
        lib.validate_packed_wbc()?;
        let expected_task_list=task_list_section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if task_list_marker.as_deref()!=expected_task_list.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_TASK_LIST_OWNER: missing or mismatched exact Task list marker".into()));}
        lib.validate_task_lists()?;
        let expected_completion=task_completion_section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if task_completion_marker.as_deref()!=expected_completion.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_TASK_COMPLETION_OWNER: missing or mismatched exact completion marker".into()));}
        lib.validate_task_completions()?;
        let expected_scalar=scalar_sum_owner_section(&lib.image,&lib.code)?;
        if scalar_sum_owner_marker.as_deref()!=expected_scalar.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_SCALAR_SUM_OWNER: missing or mismatched exact scalar sum ownership marker".into()));}
        lib.validate_scalar_sum_owners()?;
        let expected_spill=super::scalar_spill::section(&lib.validate_scalar_spills()?);
        if scalar_spill_marker.as_deref()!=expected_spill.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_SCALAR_SPILL: missing or mismatched exact layout".into()));}
        let expected_class=lib.validate_class_owners()?.as_ref().map(super::class_lease::section).transpose().map_err(|e|Lib2Error::InvalidSchemaIdentities(e.into()))?;
        if class_owner_marker.as_deref()!=expected_class.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_CLASS_OWNER: missing or mismatched exact lexical class marker".into()));}
        let shared_authority=lib.validate_shared_class_owners()?;
        let expected_shared=shared_authority.as_ref().map(super::shared_class::section).transpose().map_err(|e|Lib2Error::InvalidSchemaIdentities(e.into()))?;
        let expected_collection=shared_authority.as_ref().map(super::shared_class::collection_section).transpose().map_err(|e|Lib2Error::InvalidSchemaIdentities(e.into()))?.flatten();
        if typed_collection_marker.as_deref()!=expected_collection.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_CLASS_COLLECTION_OWNER: missing or mismatched exact typed collection marker".into()));}
        if shared_class_marker.as_deref()!=expected_shared.as_deref(){return Err(Lib2Error::InvalidSchemaIdentities("E_WBC_SHARED_CLASS: missing or mismatched exact shared class marker".into()));}


        let expected_tree=private_pod_tree_section(&lib.image)?;
        if pod_tree_marker.as_deref()!=expected_tree.as_deref()||expected_tree.is_some()&&lib.native_slab.is_some(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_POD_TREE: required exact nested POD marker missing, invalid or unexpected".into()));
        }

        let expected_nested=nested_scalar_sum_section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if nested_sum_marker.as_deref()!=expected_nested.as_deref()||expected_nested.is_some()&&lib.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("E_NESTED_SUM_BOUNDARY: required exact nested scalar sum marker missing, invalid or unexpected".into()));}
        let expected_channel=super::channel_field::section(&lib.image,lib.program.as_ref(),&lib.code)?;
        if channel_field_marker.as_deref()!=expected_channel.as_deref()||expected_channel.is_some()&&lib.native_slab.is_some(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_CHANNEL_FIELD_IDENTITY: required Channel field marker missing, invalid or unexpected".into()));
        }
        let expected_task_field=super::task_field::plan(&lib.image,lib.program.as_ref(),&lib.code)?.marker;
        if task_field_marker.as_deref()!=expected_task_field.as_deref()||expected_task_field.is_some()&&lib.native_slab.is_some(){return Err(Lib2Error::InvalidSchemaIdentities("E_TASK_FIELD_IDENTITY: required Task field marker missing, invalid or unexpected".into()));}
        let expected_rc_option_global=super::rc_option_global::plan(&lib.image,lib.program.as_ref(),&lib.code)?.marker;
        if rc_option_global_marker.as_deref()!=expected_rc_option_global.as_deref()
            || expected_rc_option_global.is_some()&&lib.native_slab.is_some() {
            return Err(super::rc_option_global::invalid());
        }
        let expected_rc_list=super::local_rc_list::plan(&lib.image,lib.program.as_ref(),&lib.code)?.marker;
        if local_rc_list_marker.as_deref()!=expected_rc_list.as_deref()||expected_rc_list.is_some()&&lib.native_slab.is_some(){return Err(super::local_rc_list::bad());}
        let expected_erasure=super::collection_erasure::section(&lib.code)?;
        if collection_erasure_marker.as_deref()!=expected_erasure.as_deref()||expected_erasure.is_some()&&lib.native_slab.is_some(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_ANY_COLLECTION_IDENTITY: required collection erasure opcode marker missing, invalid or unexpected".into()));
        }
        let expected_embed_opaque=super::embed_call::section(&lib.image,lib.program.as_ref())?;
        if embed_opaque_result_marker.as_deref()!=expected_embed_opaque.as_deref(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_EMBED_EXPORT_SIGNATURE: required opaque return marker missing, invalid or unexpected".into()));
        }
        let expected_embed_fields=super::embed_fields::section(&lib.image,lib.program.as_ref())?;
        if embed_field_marker.as_deref()!=expected_embed_fields.as_deref(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_EMBED_FIELD_AUTHORITY: required exact class field marker missing, invalid or unexpected".into()));
        }
        let expected_private=private_field_map::section(&lib.image,lib.program.as_ref())?;
        if private_field_marker.as_deref()!=expected_private.as_deref(){
            return Err(Lib2Error::InvalidSchemaIdentities("E_PRIVATE_FIELD_SCOPE: required provenance marker missing, invalid or unexpected".into()));
        }
        let expected_wide=private_wide_pod_section(&lib.image)?;
        if private_wide_marker.as_deref()!=expected_wide.as_deref(){
            return Err(Lib2Error::InvalidSchemaIdentities("required private wide POD feature marker missing, invalid or unexpected".into()));
        }
        let scoped=lib.image.methods.iter().any(|m|m.has_scoped_callable_abi()||m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK));
        if (scoped&&scoped_callable_marker.as_deref()!=Some(SCOPED_CALLABLE_MARKER))||(!scoped&&scoped_callable_marker.is_some()){
            return Err(Lib2Error::InvalidSchemaIdentities("required scoped callable marker missing, invalid or unexpected".into()));
        }
        let expected_owned=owned_callable_payload(&lib.image);
        if owned_callable_marker.as_deref()!=expected_owned.as_deref() {
            return Err(Lib2Error::InvalidSchemaIdentities("required owned callable feature rows missing, invalid or unexpected".into()));
        }
        if expected_owned.is_none()&&lib.code.methods.iter().any(|m|m.code.iter().any(|i|i.op==crate::hybrid::bytecode::Op::CallScopedCallable&&i.imm&crate::ir::scoped_callable::OWNED_SIGNATURE_BIT!=0)){
            return Err(Lib2Error::InvalidSchemaIdentities("owned callable instruction without typed descriptor".into()));
        }
        let delegate_abi=lib.image.methods.iter().any(|m|m.has_delegate_abi());
        if (delegate_abi&&delegate_abi_marker.as_deref()!=Some(DELEGATE_ABI_MARKER))||(!delegate_abi&&delegate_abi_marker.is_some()){
            return Err(Lib2Error::InvalidSchemaIdentities("required typed delegate ABI marker missing, invalid or unexpected".into()));
        }
        let records_v2=crate::record::v2::feature(&lib.schema_identities);
        if (records_v2&&record_v2_marker.as_deref()!=Some(RECORD_V2_MARKER))||(!records_v2&&record_v2_marker.is_some()){
            return Err(Lib2Error::InvalidSchemaIdentities("required WNGR2 record feature marker missing, invalid or unexpected".into()));
        }
        let collections=collection_graph_fields(&lib.schema_identities)||!lib.hot_graph_globals.is_empty();
        if collections!=has_collection_section{
            return Err(Lib2Error::InvalidSchemaIdentities("required typed hot collection feature section missing or unexpected".into()));
        }
        let nested=has_nested_hot_graph(&lib.schema_identities)||collections;
        if (nested&&graph_marker.as_deref()!=Some(HOT_GRAPH_MARKER))
            ||(!nested&&graph_marker.is_some()){
            return Err(Lib2Error::InvalidSchemaIdentities("required nested hot graph feature marker missing, invalid or unexpected".into()));
        }
        if let Some(bytes) = defaults_bytes {
            let mut dr = Reader::new(&bytes);
            let count = dr.u32()? as usize;
            if count > MAX_SCHEMA_DEFAULTS {
                return Err(Lib2Error::InvalidSchemaDefaults(format!(
                    "schema default count {count} exceeds limit {MAX_SCHEMA_DEFAULTS}"
                )));
            }
            let mut entries = Vec::with_capacity(count.min(64));
            let mut nodes = 0usize;
            for _ in 0..count {
                let mut er = Reader::new(dr.bytes()?);
                let entry = WbcSchemaDefaultEntry::decode(&mut er, &mut nodes)?;
                if er.remaining() != 0 {
                    return Err(Lib2Error::InvalidSchemaDefaults(
                        "trailing schema default bytes".into(),
                    ));
                }
                entries.push(entry);
            }
            if dr.remaining() != 0 {
                return Err(Lib2Error::InvalidSchemaDefaults(
                    "trailing schema defaults section bytes".into(),
                ));
            }
            validate_schema_defaults(&entries, &lib.schema_identities)?;
            lib.schema_defaults = entries;
        }
        Ok(lib)
    }

    /// 安装一个校验通过的 native slab（首发/Hybrid 构建期或装载期使用）。
    pub fn set_native_slab(&mut self, slab: NativeSlab) -> Result<(), Lib2Error> {
        slab.validate()?;
        if slab.target != self.target {
            return Err(Lib2Error::Slab(crate::hybrid::slab::SlabError::TargetMismatch {
                expected: self.target,
                found: slab.target,
            }));
        }
        self.native_slab = Some(slab);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hybrid::abi::{AbiScalar, AbiSignature, AbiType, ImageId, MethodHandle, TypeHandle};
    use crate::hybrid::bytecode::{Instruction, MethodCode, MethodSig, Op, RegType};
    use crate::hybrid::image::{CodeRef, MethodDef, MethodFlags, TypeRef};
    use crate::hybrid::stackmap::{Safepoint, SlotKind};

    fn sample() -> Lib2Image {
        let mut image = WangImage::new(ImageId(2), 5, 7);
        image.types.push({
            let layout = crate::hybrid::image::compute_struct_layout(&[
                crate::hybrid::image::FieldLayoutInput { size: 8, align: 8, is_ref: false },
            ])
            .unwrap();
            let fields = vec![crate::hybrid::image::FieldDef {
                name: "hp".into(),
                ty: TypeRef::I64,
                offset: 0,
                size: 8,
                access: crate::hybrid::image::FieldAccess::Legacy,
            }];
            let hash = crate::hybrid::image::layout_hash("Hero", crate::hybrid::image::TypeKind::Class, &layout, &fields);
            crate::hybrid::image::TypeDef {
                id: TypeHandle(1),
                name: "Hero".into(),
                kind: crate::hybrid::image::TypeKind::Class,
                generic_params: 0,
                fields,
                interfaces: vec![],
                layout,
                layout_hash: hash,
            }
        });
        image.methods.push(MethodDef {
            handle: MethodHandle(0),
            owner: TypeHandle(1),
            name: "Twice".into(),
            params: vec![TypeRef::I64],
            ret: TypeRef::I64,
            abi: AbiSignature::new(vec![AbiType::Scalar(AbiScalar::I64)], AbiType::Scalar(AbiScalar::I64)),
            flags: MethodFlags(MethodFlags::HOT_UPDATABLE | MethodFlags::EXPORTED),
            code: Some(CodeRef { unit: 0, method: 0 }),
        });
        let code = CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![RegType::I64], RegType::I64),
                num_regs: 3,
                pool: vec![],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::AddI64, 1, 0, 0, 0),
                    Instruction::new(Op::Ret, 1, 1, 0, 0),
                ],
            }],
        };
        let stackmaps = vec![StackMap::new(vec![Safepoint {
            pc: 0,
            slots: vec![SlotKind::Scalar, SlotKind::Dead, SlotKind::Dead],
        }])
        .unwrap()];
        Lib2Image::new(ArchiveTarget::Android, image, code, stackmaps, Some("fn Twice(x: int64) -> int64 { return x + x; }".into()), None).unwrap()
    }

    #[test]
    fn roundtrip_and_magic_check() {
        let lib = sample();
        let bytes = lib.encode().unwrap();
        assert_eq!(&bytes[..8], WBC_MAGIC);
        let back = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(lib, back);
        assert_eq!(back.image.generation, 5);
        assert_eq!(back.target, ArchiveTarget::Android);
    }

    #[test]
    fn tampering_is_rejected() {
        let bytes = sample().encode().unwrap();
        // 翻转任意负载字节 → 整体摘要失败。
        let mut bad = bytes.clone();
        let mid = bad.len() / 2;
        bad[mid] ^= 0x01;
        assert_eq!(Lib2Image::decode(&bad), Err(Lib2Error::DigestMismatch));

        // 截断 → 摘要失败或截断。
        let short = &bytes[..bytes.len() - 1];
        assert!(Lib2Image::decode(short).is_err());

        // 旧 WANGLIB 魔数（v1 源码归档 / v2 迁移期容器）一律拒绝，明确报告版本。
        let mut v1 = bytes.clone();
        v1[..8].copy_from_slice(b"WANGLIB\x01");
        assert_eq!(Lib2Image::decode(&v1), Err(Lib2Error::UnsupportedVersion(1)));
        let mut v2 = bytes.clone();
        v2[..8].copy_from_slice(b"WANGLIB\x02");
        assert_eq!(Lib2Image::decode(&v2), Err(Lib2Error::UnsupportedVersion(2)));
    }

    #[test]
    fn stackmap_count_must_match_methods() {
        let mut lib = sample();
        lib.stackmaps.clear();
        assert_eq!(lib.encode(), Err(Lib2Error::MissingStackMap));
    }

    #[test]
    fn capabilities_section_roundtrips_and_rejects_duplicates() {
        let mut lib = sample();
        lib.required_capabilities = vec!["Ffi".into(), "Io".into()];
        let bytes = lib.encode().unwrap();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(decoded.required_capabilities, vec!["Ffi".to_string(), "Io".to_string()]);

        let mut duplicate = sample();
        duplicate.required_capabilities = vec!["Io".into(), "Io".into()];
        assert!(matches!(
            duplicate.encode(),
            Err(Lib2Error::InvalidCapabilities(_))
        ));
    }

    #[test]
    fn policy_section_roundtrips_and_rejects_malformed_json() {
        let mut lib = sample();
        lib.policy = Some(crate::manifest::ModulePolicy {
            allow: vec!["Io".into()],
            deny: vec!["Net".into()],
            profiles: std::collections::BTreeMap::new(),
        });
        let bytes = lib.encode().unwrap();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(decoded.policy, lib.policy);
    }

    #[test]
    fn profile_section_roundtrips_and_rejects_invalid_names() {
        let mut lib = sample();
        lib.selected_profile = Some("locked".into());
        let bytes = lib.encode().unwrap();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(decoded.selected_profile.as_deref(), Some("locked"));

        let mut empty = sample();
        empty.selected_profile = Some(String::new());
        assert!(matches!(empty.encode(), Err(Lib2Error::InvalidProfile(_))));

        let mut too_long = sample();
        too_long.selected_profile = Some("p".repeat(MAX_PROFILE_NAME_BYTES + 1));
        assert!(matches!(too_long.encode(), Err(Lib2Error::InvalidProfile(_))));

        // Append a trailing byte to the section 11 payload, refresh its
        // section hash and the container digest: decode must reject it.
        let valid = lib.encode().unwrap();
        let body_end = valid.len() - 32;
        let mut out = valid[..body_end].to_vec();
        let target_len = u32::from_le_bytes(out[12..16].try_into().unwrap()) as usize;
        let mut pos = 16 + target_len;
        let (section_pos, payload_len) = loop {
            assert!(pos < out.len(), "profile section must be present");
            let id = out[pos];
            let len = u32::from_le_bytes(out[pos + 1..pos + 5].try_into().unwrap()) as usize;
            if id == SECTION_PROFILE {
                break (pos, len);
            }
            pos += 1 + 4 + 32 + len;
        };
        let payload_start = section_pos + 1 + 4 + 32;
        out.insert(payload_start + payload_len, 0);
        out[section_pos + 1..section_pos + 5]
            .copy_from_slice(&((payload_len + 1) as u32).to_le_bytes());
        let digest = Sha256::digest(&out[payload_start..payload_start + payload_len + 1]);
        out[section_pos + 5..section_pos + 37].copy_from_slice(&digest);
        let total = Sha256::digest(&out);
        out.extend_from_slice(&total);
        assert!(matches!(Lib2Image::decode(&out), Err(Lib2Error::InvalidProfile(_))));
    }

    #[test]
    fn static_paths_section_roundtrips_and_rejects_invalid_entries() {
        let mut lib = sample();
        lib.static_paths = vec!["config/app.toml".into(), "data/save.json".into()];
        let bytes = lib.encode().unwrap();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(
            decoded.static_paths,
            vec!["config/app.toml".to_string(), "data/save.json".to_string()]
        );

        let mut empty = sample();
        empty.static_paths = vec![String::new()];
        assert!(matches!(empty.encode(), Err(Lib2Error::InvalidStaticPaths(_))));

        let mut duplicate = sample();
        duplicate.static_paths = vec!["a".into(), "a".into()];
        assert!(matches!(duplicate.encode(), Err(Lib2Error::InvalidStaticPaths(_))));

        let mut too_long = sample();
        too_long.static_paths = vec!["p".repeat(MAX_STATIC_PATH_BYTES + 1)];
        assert!(matches!(too_long.encode(), Err(Lib2Error::InvalidStaticPaths(_))));

        let mut too_many = sample();
        too_many.static_paths = (0..=MAX_STATIC_PATHS).map(|i| format!("p{i}")).collect();
        assert!(matches!(too_many.encode(), Err(Lib2Error::InvalidStaticPaths(_))));
    }

    #[test]
    fn identity_section_roundtrips_and_rejects_invalid_entries() {
        let schema_id = format!("wsch1:{:064x}", 1u8);
        let field_id = format!("wfld1:{:064x}", 2u8);
        let entry = WbcSchemaIdentity {
            schema_id: schema_id.clone(),
            package_namespace: "test.app".into(),
            module: "src/main.wang".into(),
            kind: "hot".into(),
            declared_id: "game.room".into(),
            version: 2,
            class: "Room".into(),
            fields: vec![WbcSchemaFieldIdentity {
                field_id: field_id.clone(),
                declared_id: 1,
                name: Some("hp".into()),
                ty: Some("int".into()),
                wire: None,
            }],
            reserved: vec![WbcSchemaFieldIdentity {
                field_id: format!("wfld1:{:064x}", 3u8),
                declared_id: 2,
                name: None,
                ty: None,
                wire: Some("int64".into()),
            }],
        };
        let mut lib = sample();
        lib.schema_identities = vec![entry.clone()];
        let bytes = lib.encode().unwrap();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(decoded.schema_identities, vec![entry.clone()]);

        let mut invalid_kind = entry.clone();
        invalid_kind.kind = "other".into();
        let mut bad = sample();
        bad.schema_identities = vec![invalid_kind];
        assert!(matches!(bad.encode(), Err(Lib2Error::InvalidSchemaIdentities(_))));

        let mut invalid_field = entry.clone();
        invalid_field.fields[0].field_id = "wfld1:short".into();
        let mut bad = sample();
        bad.schema_identities = vec![invalid_field];
        assert!(matches!(bad.encode(), Err(Lib2Error::InvalidSchemaIdentities(_))));

        let mut unsorted = entry.clone();
        unsorted.schema_id = format!("wsch1:{:064x}", 9u8);
        let mut bad = sample();
        bad.schema_identities = vec![unsorted, entry];
        assert!(matches!(bad.encode(), Err(Lib2Error::InvalidSchemaIdentities(_))));
    }

    #[test]
    fn schema_defaults_section_roundtrips_and_rejects_invalid_entries() {
        let schema_id = format!("wsch1:{:064x}", 1u8);
        let identity = WbcSchemaIdentity {
            schema_id: schema_id.clone(),
            package_namespace: "test.app".into(),
            module: "src/main.wang".into(),
            kind: "hot".into(),
            declared_id: "game.room".into(),
            version: 2,
            class: "Room".into(),
            fields: vec![WbcSchemaFieldIdentity {
                field_id: format!("wfld1:{:064x}", 2u8),
                declared_id: 1,
                name: Some("hp".into()),
                ty: Some("int".into()),
                wire: None,
            }],
            reserved: vec![],
        };
        let entry = WbcSchemaDefaultEntry {
            schema_id: schema_id.clone(),
            declared_id: 1,
            value: WbcSchemaDefaultValue::Int(12),
        };
        let mut lib = sample();
        lib.schema_identities = vec![identity.clone()];
        lib.schema_defaults = vec![entry.clone()];
        let bytes = lib.encode().unwrap();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(decoded.schema_defaults, vec![entry]);

        let mut unknown_schema = sample();
        unknown_schema.schema_identities = vec![identity.clone()];
        unknown_schema.schema_defaults = vec![WbcSchemaDefaultEntry {
            schema_id: format!("wsch1:{:064x}", 9u8),
            declared_id: 1,
            value: WbcSchemaDefaultValue::Bool(true),
        }];
        assert!(matches!(
            unknown_schema.encode(),
            Err(Lib2Error::InvalidSchemaDefaults(_))
        ));

        let mut unknown_field = sample();
        unknown_field.schema_identities = vec![identity.clone()];
        unknown_field.schema_defaults = vec![WbcSchemaDefaultEntry {
            schema_id,
            declared_id: 2,
            value: WbcSchemaDefaultValue::Bool(true),
        }];
        assert!(matches!(
            unknown_field.encode(),
            Err(Lib2Error::InvalidSchemaDefaults(_))
        ));

        let mut non_finite = sample();
        non_finite.schema_identities = vec![identity];
        non_finite.schema_defaults = vec![WbcSchemaDefaultEntry {
            schema_id: format!("wsch1:{:064x}", 1u8),
            declared_id: 1,
            value: WbcSchemaDefaultValue::Float(f64::NAN),
        }];
        assert!(matches!(
            non_finite.encode(),
            Err(Lib2Error::InvalidSchemaDefaults(_))
        ));
    }

    #[test]
    fn native_slab_section_roundtrips_and_rejects_target_mismatch() {
        use crate::hybrid::slab::{NativeMethodEntry, NativeSlab, SlabError};
        let mut lib = sample();
        let slab = NativeSlab::new(
            lib.target,
            "sse4.2,avx2",
            "0123456789abcdef",
            vec![0x90, 0x90, 0x90, 0x90],
            vec![NativeMethodEntry {
                method: MethodHandle(0),
                symbol: "f".into(),
                code_offset: 0,
                code_len: 4,
            }],
        )
        .unwrap();
        lib.set_native_slab(slab.clone()).unwrap();
        let bytes = lib.encode().unwrap();
        let back = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(back.native_slab, Some(slab.clone()));

        let mut wrong_target = sample();
        let other = if wrong_target.target == ArchiveTarget::App {
            ArchiveTarget::Server
        } else {
            ArchiveTarget::App
        };
        let bad = NativeSlab::new(
            other,
            "",
            "0123456789abcdef",
            vec![0x90],
            vec![NativeMethodEntry {
                method: MethodHandle(0),
                symbol: "f".into(),
                code_offset: 0,
                code_len: 1,
            }],
        )
        .unwrap();
        assert!(matches!(
            wrong_target.set_native_slab(bad),
            Err(Lib2Error::Slab(SlabError::TargetMismatch { .. }))
        ));
    }

    #[test]
    fn program_section_roundtrips_through_container() {
        use crate::hybrid::program::{FunctionEntry, ModuleEntry, WbcProgram};
        let mut lib = sample();
        let program = WbcProgram {
            modules: vec![ModuleEntry {
                id: 0,
                name: "main.wang".into(),
                is_entry: true,
                imports: vec![],
                policy_hash: [0u8; 32],
            }],
            functions: vec![FunctionEntry {
                id: 0,
                module: 0,
                name: "Twice".into(),
                param_regs: vec![0],
                num_regs: 3,
                code_index: 0,
                exception_table: u32::MAX,
                debug_index: u32::MAX,
            }],
            ..Default::default()
        };
        lib.program = Some(program);
        let bytes = lib.encode().unwrap();
        let back = Lib2Image::decode(&bytes).unwrap();
        assert_eq!(lib, back);
        assert!(back.program.is_some());
    }
}