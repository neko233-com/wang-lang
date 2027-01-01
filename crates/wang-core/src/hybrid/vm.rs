//! wanglib/1 WBC 运行期模块：加载校验、导出分发、宿主适配与热更改绑。
//!
//! - [`LoadedLib`]：从 WANGWBC1 / `wanglib/1` 字节流加载并校验一个库（magic/版本/摘要/镜像/栈图），
//!   解析方法表与导出表，按导出名或方法句柄经 [`bytecode::run`] 执行 WBC。
//! - [`HybridRegistry`]：主 VM 侧的模块注册表。持有 [`MethodTable`]，首次加载 `bind`、
//!   重新加载 `rebind`（代际严格递增），旧代库归档保留，供在途帧退出前解析旧代码。
//! - [`HostHandleTable`]：跨边界引用句柄表。主 VM 的 Obj/Array/Map/Rc 等引用值以
//!   稳定 `u64` 句柄穿过边界；槽位复用时代际递增，旧句柄自动失效（ABA 防护），
//!   句柄表在热更 reload 期间不清空，旧句柄不悬垂。
//! - [`HybridHost`]：真实 [`VmHost`] 适配，操作主 VM 堆对象/字段表，Ref 返回值经句柄表
//!   映射回主 VM 引用；外部原生方法经闭包/钩子回跳。

mod hot_graph;
mod worker_byte_globals;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use crate::interp::GameRandom;
use super::resource::{self, Pin};
use crate::hybrid::abi::{
    AbiError, AbiScalar, AbiType, FieldHandle, ImageId, MethodHandle, MethodImpl, MethodKey,
    MethodTable, TypeHandle, WY_ABI_VERSION,
};
use crate::hybrid::bytecode::{
    BytecodeError, CodeUnit, MethodSig, RegType, Value as BcValue, VmError, VmHost, VerifyContext, TaskOutcomeKind,
    BUILTIN_ARRAY_NEW, BUILTIN_BYTES_AS_STRING, BUILTIN_BYTES_GET, BUILTIN_BYTES_LEN,
    BUILTIN_COLLECTION_CLEAR, BUILTIN_COLLECTION_LEN, BUILTIN_LIST_NEW, BUILTIN_MAP_GET_REF,
    BUILTIN_MAP_GETOR_REF, BUILTIN_MAP_HAS_REF, BUILTIN_MAP_NEW, BUILTIN_MAP_REMOVE_REF,
    BUILTIN_MAP_SET_REF, BUILTIN_QUEUE_NEW, BUILTIN_SEQ_CONTAINS_BOOL, BUILTIN_SEQ_CONTAINS_F64,
    BUILTIN_SEQ_CONTAINS_I32, BUILTIN_SEQ_CONTAINS_I64, BUILTIN_SEQ_CONTAINS_REF,
    BUILTIN_SEQ_GET_BOOL, BUILTIN_SEQ_GET_F64, BUILTIN_SEQ_GET_I32, BUILTIN_SEQ_GET_I64,
    BUILTIN_SEQ_GET_REF, BUILTIN_SEQ_JOIN_REF, BUILTIN_SEQ_POP_BOOL, BUILTIN_SEQ_POP_F64,
    BUILTIN_SEQ_POP_I32, BUILTIN_SEQ_POP_I64, BUILTIN_SEQ_POP_REF, BUILTIN_SEQ_PUSH_BOOL,
    BUILTIN_SEQ_SUM_REMOVE_AT, BUILTIN_SEQ_SUM_ADD_RANGE, BUILTIN_SEQ_SUM_FILL,
    BUILTIN_SEQ_SUM_TRUNCATE, BUILTIN_SEQ_SUM_SWAP, BUILTIN_SEQ_SUM_REVERSE,
    BUILTIN_SEQ_SUM_LAST, BUILTIN_SEQ_SUM_INDEX_OF, BUILTIN_SEQ_SUM_COUNT_OF,
    BUILTIN_SEQ_SUM_REMOVE_VALUE, BUILTIN_SEQ_LAST_I32, BUILTIN_SEQ_LAST_I64,
    BUILTIN_SEQ_LAST_F64, BUILTIN_SEQ_LAST_BOOL, BUILTIN_SEQ_INDEX_OF_I32,
    BUILTIN_SEQ_INDEX_OF_I64, BUILTIN_SEQ_INDEX_OF_F64, BUILTIN_SEQ_INDEX_OF_BOOL,
    BUILTIN_SEQ_COUNT_OF_I32, BUILTIN_SEQ_COUNT_OF_I64, BUILTIN_SEQ_COUNT_OF_F64,
    BUILTIN_SEQ_COUNT_OF_BOOL,
    BUILTIN_SEQ_FILL_I32, BUILTIN_SEQ_FILL_I64, BUILTIN_SEQ_FILL_F64, BUILTIN_SEQ_FILL_BOOL,
    BUILTIN_SEQ_REMOVE_VALUE_I32, BUILTIN_SEQ_REMOVE_VALUE_I64, BUILTIN_SEQ_REMOVE_VALUE_F64,
    BUILTIN_SEQ_REMOVE_VALUE_BOOL, BUILTIN_SEQ_REMOVE_AT_I32, BUILTIN_SEQ_REMOVE_AT_I64,
    BUILTIN_SEQ_REMOVE_AT_F64, BUILTIN_SEQ_REMOVE_AT_BOOL,
    BUILTIN_SEQ_PUSH_F64, BUILTIN_SEQ_PUSH_I32, BUILTIN_SEQ_PUSH_I64, BUILTIN_SEQ_PUSH_REF,
    BUILTIN_SEQ_SET_BOOL, BUILTIN_SEQ_SET_F64, BUILTIN_SEQ_SET_I32, BUILTIN_SEQ_SET_I64,
    BUILTIN_SEQ_SET_REF, BUILTIN_SET_ADD_REF, BUILTIN_SET_HAS_REF, BUILTIN_SET_NEW,
    BUILTIN_SET_REMOVE_REF, BUILTIN_BYTES_NEW, BUILTIN_BYTES_FROM_STRING,
    BUILTIN_BYTES_SET, BUILTIN_BYTES_SLICE, BUILTIN_BYTES_CLEAR,
    BUILTIN_MAP_KEYS_REF, BUILTIN_MAP_VALUES_REF, BUILTIN_SET_VALUES_REF,
    BUILTIN_SEQ_IS_EMPTY, BUILTIN_STRING_AS_BYTES, BUILTIN_STRING_CONCAT,
    BUILTIN_STRING_CONTAINS, BUILTIN_STRING_ENDS_WITH, BUILTIN_STRING_INDEX_OF,
    BUILTIN_STRING_LEN, BUILTIN_STRING_REPLACE, BUILTIN_STRING_SPLIT,
    BUILTIN_STRING_STARTS_WITH, BUILTIN_STRING_SUBSTR, BUILTIN_STRING_TO_F64,
    BUILTIN_STRING_TO_I64, BUILTIN_STRING_TO_INT, BUILTIN_STRING_TO_LOWER,
    BUILTIN_STRING_TO_UPPER, BUILTIN_STRING_TRIM, BUILTIN_I32_TO_STRING,
    BUILTIN_I64_TO_STRING, BUILTIN_F64_TO_STRING, BUILTIN_BOOL_TO_STRING,
    BUILTIN_U32_TO_STRING, BUILTIN_U64_TO_STRING, BUILTIN_REF_TO_STRING,
    BUILTIN_MAP_SET_BASE, BUILTIN_MAP_GET_BASE, BUILTIN_MAP_GETOR_BASE,
    BUILTIN_MAP_HAS_BASE, BUILTIN_MAP_REMOVE_BASE, BUILTIN_SET_ADD_BASE,
    BUILTIN_SET_HAS_BASE, BUILTIN_SET_REMOVE_BASE,
    BUILTIN_JSON_PARSE, BUILTIN_JSON_STRINGIFY, BUILTIN_JSON_PRETTY,
    BUILTIN_JSON_GET, BUILTIN_JSON_SET, BUILTIN_JSON_REMOVE, BUILTIN_JSON_HAS,
    BUILTIN_JSON_AS_STRING, BUILTIN_JSON_AS_I64, BUILTIN_JSON_AS_F64,
    BUILTIN_JSON_AS_BOOL, BUILTIN_JSON_TYPE, BUILTIN_JSON_LEN, BUILTIN_JSON_KEYS,
    BUILTIN_JSON_ARRAY, BUILTIN_JSON_OBJECT, BUILTIN_JSON_NULL,
    BUILTIN_JSON_FROM_STRING, BUILTIN_JSON_FROM_I64, BUILTIN_JSON_FROM_F64,
    BUILTIN_JSON_FROM_BOOL, BUILTIN_JSON_PUSH, BUILTIN_JSON_PUT,
    BUILTIN_YAML_PARSE, BUILTIN_YAML_STRINGIFY, BUILTIN_STRING_EQUALS, BUILTIN_STRING_COMPARE,
    BUILTIN_REF_EQUALS, BUILTIN_SEQ_INSERT_REF, BUILTIN_SEQ_INSERT_I32,
    BUILTIN_SEQ_INSERT_I64, BUILTIN_SEQ_INSERT_F64, BUILTIN_SEQ_INSERT_BOOL,
    BUILTIN_REFLECT_TYPE_OF, BUILTIN_MATH_ABS, BUILTIN_MATH_SQRT, BUILTIN_MATH_FLOOR,
    BUILTIN_MATH_CEIL, BUILTIN_MATH_ROUND, BUILTIN_MATH_SIN, BUILTIN_MATH_COS,
    BUILTIN_MATH_TAN, BUILTIN_MATH_LOG, BUILTIN_MATH_EXP, BUILTIN_MATH_ATAN2,
    BUILTIN_MATH_POW, BUILTIN_MATH_MIN, BUILTIN_MATH_MAX, BUILTIN_MATH_IABS,
    BUILTIN_MATH_IMIN, BUILTIN_MATH_IMAX, BUILTIN_MATH_PI,
    BUILTIN_RECORD_GET_I32, BUILTIN_RECORD_GET_I64, BUILTIN_RECORD_GET_F64,
    BUILTIN_RECORD_GET_REF, BUILTIN_RECORD_SET_I32, BUILTIN_RECORD_SET_I64,
    BUILTIN_RECORD_SET_F64, BUILTIN_RECORD_SET_REF, BUILTIN_F32_ADD, BUILTIN_F32_SUB,
    BUILTIN_F32_MUL, BUILTIN_F32_DIV, BUILTIN_F32_FROM_SIGNED_I64,
    BUILTIN_F32_FROM_UNSIGNED_U64, BUILTIN_F32_FROM_F64, BUILTIN_F32_FMA,
    BUILTIN_FLOAT64_TO_BITS, BUILTIN_FLOAT64_FROM_BITS, BUILTIN_FLOAT32_TO_BITS,
    BUILTIN_FLOAT32_FROM_BITS, BUILTIN_MEMVIEW_NEW, BUILTIN_MEMVIEW_LEN,
    BUILTIN_MEMVIEW_GET, BUILTIN_MEMVIEW_SET, BUILTIN_MEMVIEW_SUB,
    BUILTIN_MEMVIEW_AS_STRING, BUILTIN_BYTES_VIEW,
    BUILTIN_SIMD_INT32X4, BUILTIN_SIMD_FLOAT32X4, BUILTIN_SIMD_ADD_FLOAT32,
    BUILTIN_SIMD_MUL_FLOAT32, BUILTIN_SIMD_ADD_FLOAT32_CANONICAL,
    BUILTIN_SIMD_SUB_FLOAT32_CANONICAL, BUILTIN_SIMD_MUL_FLOAT32_CANONICAL,
    BUILTIN_SIMD_DIV_FLOAT32_CANONICAL, BUILTIN_SIMD_FLOAT32X4_TO_RAW_BITS,
    BUILTIN_SIMD_FLOAT32X4_FROM_RAW_BITS, BUILTIN_SIMD_PERMUTE_INT32,
    BUILTIN_SIMD_PERMUTE_FLOAT32, BUILTIN_SIMD_AND_INT32, BUILTIN_SIMD_OR_INT32,
    BUILTIN_SIMD_XOR_INT32, BUILTIN_SIMD_NOT_INT32, BUILTIN_SIMD_BITSELECT_INT32,
    BUILTIN_SIMD_SHL_INT32, BUILTIN_SIMD_SHR_LOGICAL_INT32,
    BUILTIN_SIMD_SHR_ARITHMETIC_INT32, BUILTIN_SIMD_LESS_FLOAT32,
    BUILTIN_SIMD_SELECT_FLOAT32, BUILTIN_SIMD_LESS_INT32, BUILTIN_SIMD_SELECT_INT32,
    BUILTIN_SIMD_MASK_BITS, BUILTIN_SIMD_MIN_INT32, BUILTIN_SIMD_MAX_INT32,
    BUILTIN_SIMD_CLAMP_INT32, BUILTIN_SIMD_SUM_WIDE_INT32, BUILTIN_SIMD_SUM_FLOAT32,
    BUILTIN_SIMD_MIN_FLOAT32, BUILTIN_SIMD_MAX_FLOAT32, BUILTIN_SIMD_LANE_FLOAT32,
    BUILTIN_SIMD_ADD, BUILTIN_SIMD_SUB, BUILTIN_SIMD_MUL, BUILTIN_SIMD_LANE,
    BUILTIN_SIMD_SIZE_OF, BUILTIN_SIMD_ALIGN_OF, BUILTIN_SIMD_LOAD,
    BUILTIN_SIMD_STORE, BUILTIN_SIMD_LOAD_FLOAT32, BUILTIN_SIMD_STORE_FLOAT32,
    BUILTIN_SIMD_LOAD_FLOAT32_TAIL, BUILTIN_SIMD_STORE_FLOAT32_TAIL,
    BUILTIN_SIMD_LOAD_INT32_TAIL, BUILTIN_SIMD_STORE_INT32_TAIL,
    BUILTIN_SIMD_EQUALS,
    BUILTIN_ASSERT_BOOL, BUILTIN_ASSERT_EQ_BOOL, BUILTIN_ASSERT_EQ_I32,
    BUILTIN_ASSERT_EQ_I64, BUILTIN_ASSERT_EQ_F64, BUILTIN_ASSERT_EQ_REF,
    BUILTIN_ASSERT_NE_BOOL, BUILTIN_ASSERT_NE_I32, BUILTIN_ASSERT_NE_I64,
    BUILTIN_ASSERT_NE_F64, BUILTIN_ASSERT_NE_REF, BUILTIN_IO_PRINT,
    BUILTIN_IO_PRINTLN, BUILTIN_IO_EPRINTLN, BUILTIN_IO_FLUSH,
    BUILTIN_IO_READ_LINE, BUILTIN_IO_READ_BYTES, BUILTIN_IO_WRITE_BYTES,
    BUILTIN_JSON_ORDER_NEW, BUILTIN_JSON_ORDER_PARSE, BUILTIN_JSON_ORDER_SET,
    BUILTIN_JSON_ORDER_GET, BUILTIN_JSON_ORDER_HAS, BUILTIN_JSON_ORDER_KEYS,
    BUILTIN_JSON_ORDER_REMOVE, BUILTIN_JSON_ORDER_STRINGIFY,
    BUILTIN_JSON_ORDER_AS_I64, BUILTIN_JSON_ORDER_AS_F64,
    BUILTIN_JSON_ORDER_AS_BOOL, BUILTIN_JSON_ORDER_AS_STRING, BUILTIN_JSON_ORDER_SET_BOOL,
    BUILTIN_REFLECT_IS_TYPE, BUILTIN_MATH_RANDOM, BUILTIN_TIME_NOW_MS,
    BUILTIN_TIME_NOW_US, BUILTIN_TIME_SLEEP_MS, BUILTIN_THREAD_ID,
    BUILTIN_THREAD_AVAILABLE_PARALLELISM, BUILTIN_THREAD_YIELD_NOW,
    BUILTIN_CRYPTO_HEX_ENCODE, BUILTIN_CRYPTO_HEX_DECODE_BYTES,
    BUILTIN_BYTES_TRY_GROW, BUILTIN_BYTES_IS_VALID_UTF8,
    BUILTIN_BYTES_SNAPSHOT_UTF8_WINDOW, BUILTIN_BYTES_TRY_GET_OPTION,
    BUILTIN_PARSE_I32, BUILTIN_PARSE_I64, BUILTIN_PARSE_F64, BUILTIN_PANIC,
    BUILTIN_REFLECT_KIND, BUILTIN_REFLECT_FIELDS, BUILTIN_REFLECT_ANNOTATIONS,
    BUILTIN_REFLECT_HAS, BUILTIN_REFLECT_GET, BUILTIN_REFLECT_FIELD_TYPE,
    BUILTIN_REFLECT_FIELD_ANNOTATIONS, BUILTIN_REFLECT_FIELD_GET,
    BUILTIN_REFLECT_NEW, BUILTIN_REFLECT_FIELD_SET_I32, BUILTIN_REFLECT_FIELD_SET_I64,
    BUILTIN_REFLECT_FIELD_SET_F64, BUILTIN_REFLECT_FIELD_SET_BOOL,
    BUILTIN_REFLECT_FIELD_SET_REF,
    BUILTIN_CRYPTO_SHA256, BUILTIN_CRYPTO_SHA1, BUILTIN_CRYPTO_SHA512,
    BUILTIN_CRYPTO_SHA1_HEX, BUILTIN_CRYPTO_SHA256_HEX, BUILTIN_CRYPTO_HMAC_SHA256,
    BUILTIN_CRYPTO_PBKDF2_SHA256, BUILTIN_CRYPTO_BASE64_ENCODE,
    BUILTIN_CRYPTO_BASE64_DECODE, BUILTIN_CRYPTO_HEX_DECODE,
    BUILTIN_COMPRESS_GZIP_BASE64, BUILTIN_COMPRESS_GUNZIP_BASE64,
    BUILTIN_COMPRESS_ZLIB_BASE64, BUILTIN_COMPRESS_UNZLIB_BASE64,
    BUILTIN_RANDOM_INT, BUILTIN_RANDOM_FLOAT, BUILTIN_FS_READ_TO_STRING,
    BUILTIN_FS_WRITE_STRING, BUILTIN_FS_EXISTS, BUILTIN_FS_REMOVE,
    BUILTIN_FS_CREATE_DIR_ALL, BUILTIN_FS_LIST_DIR, BUILTIN_FS_CWD,
    BUILTIN_FS_CANONICALIZE, BUILTIN_OS_GETENV, BUILTIN_OS_ARGS,
    BUILTIN_OS_PLATFORM, BUILTIN_UUID_NEW, BUILTIN_UUID_V7, BUILTIN_RUNTIME_VERSION,
    BUILTIN_CHANNEL_CREATE, BUILTIN_CHANNEL_UNLIMITED, BUILTIN_CHANNEL_SEND_REF,
    BUILTIN_CHANNEL_SEND_I32, BUILTIN_CHANNEL_SEND_I64, BUILTIN_CHANNEL_SEND_F64,
    BUILTIN_CHANNEL_SEND_BOOL, BUILTIN_CHANNEL_TRY_SEND_REF, BUILTIN_CHANNEL_TRY_SEND_I32,
    BUILTIN_CHANNEL_TRY_SEND_I64, BUILTIN_CHANNEL_TRY_SEND_F64, BUILTIN_CHANNEL_TRY_SEND_BOOL,
    BUILTIN_CHANNEL_RECEIVE_REF, BUILTIN_CHANNEL_RECEIVE_I32, BUILTIN_CHANNEL_RECEIVE_I64,
    BUILTIN_CHANNEL_RECEIVE_F64, BUILTIN_CHANNEL_RECEIVE_BOOL, BUILTIN_CHANNEL_CAPACITY,
    BUILTIN_CHANNEL_CLOSED, BUILTIN_CHANNEL_LENGTH, BUILTIN_CHANNEL_CLOSE,
    BUILTIN_CHANNEL_RECEIVE_OR_REF, BUILTIN_CHANNEL_RECEIVE_OR_I32,
    BUILTIN_CHANNEL_RECEIVE_OR_I64, BUILTIN_CHANNEL_RECEIVE_OR_F64,
    BUILTIN_CHANNEL_RECEIVE_OR_BOOL, BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_I64,
    BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_U64,
    BUILTIN_CHANNEL_TRY_RECEIVE_ANY, BUILTIN_ANY_AS_I64,
    BUILTIN_ANY_CAST_INT, BUILTIN_ANY_CAST_BOOL, BUILTIN_ANY_CAST_F64,
    BUILTIN_ANY_CAST_STR, ANY_CAST_INT_TAG_I8, ANY_CAST_INT_TAG_I16,
    ANY_CAST_INT_TAG_I32, ANY_CAST_INT_TAG_I64, ANY_CAST_INT_TAG_U8,
    ANY_CAST_INT_TAG_U16, ANY_CAST_INT_TAG_U32, ANY_CAST_INT_TAG_U64,
    ANY_CAST_FLOAT_TAG_F32, ANY_CAST_FLOAT_TAG_F64,
    BUILTIN_CHANNEL_SEND_U32, BUILTIN_CHANNEL_TRY_SEND_U32,
    BUILTIN_CHANNEL_SEND_U64, BUILTIN_CHANNEL_TRY_SEND_U64,
    BUILTIN_OWNERSHIP_REF, BUILTIN_OWNERSHIP_I32, BUILTIN_OWNERSHIP_I64, BUILTIN_OWNERSHIP_F64,
    BUILTIN_OWNER_BIND, BUILTIN_OWNER_RELEASE,
    BUILTIN_MOCK_REF, BUILTIN_MOCK_I64,
    BUILTIN_RUNTIME_PLATFORM, BUILTIN_RUNTIME_CPU, BUILTIN_RUNTIME_MEMORY,
    BUILTIN_RUNTIME_DISKS, BUILTIN_RUNTIME_GPUS, BUILTIN_RUNTIME_INFO,
    BUILTIN_CRYPTO_HMAC_SHA256_HEX, BUILTIN_CRYPTO_PBKDF2_SHA256_HEX,
    BUILTIN_CHANNEL_SELECT,
    BUILTIN_LOG_CONFIGURE, BUILTIN_LOG_SET_LEVEL, BUILTIN_LOG_SET_FORMAT,
    BUILTIN_LOG_SET_APPENDER, BUILTIN_LOG_SET_LOGGER, BUILTIN_LOG_SET_MAX_LINES,
    BUILTIN_LOG_SET_CLOCK, BUILTIN_LOG_LEVEL, BUILTIN_LOG_FLUSH,
    BUILTIN_LOG_INFO_FIELDS, BUILTIN_LOG_EVENT, BUILTIN_LOG_TRACE,
    BUILTIN_LOG_DEBUG, BUILTIN_LOG_INFO, BUILTIN_LOG_WARN, BUILTIN_LOG_ERROR,
    BUILTIN_SYS_SYNC_CALL, BUILTIN_SYS_OS_CALL, BUILTIN_SYS_NATIVE_CALL,
    BUILTIN_HOST_CALL_REF, BUILTIN_HOST_CALL_STR, BUILTIN_HOST_CALL_I32,
    BUILTIN_HOST_CALL_I64, BUILTIN_HOST_CALL_VOID, BUILTIN_HOST_CALL_F64,
    BUILTIN_NET_TRY_UDP_BIND, BUILTIN_NET_TRY_TCP_LISTEN, BUILTIN_NET_TRY_CLOSE, BUILTIN_NET_TRY_TCP_CONNECT, BUILTIN_NET_TRY_TCP_EXCHANGE,
    BUILTIN_NET_TRY_TCP_SEND, BUILTIN_NET_TRY_TCP_RECV, BUILTIN_FS_READ_BYTE_RANGE, BUILTIN_FS_OPEN_BYTE_READER, BUILTIN_FS_BYTE_READER_SIZE, BUILTIN_FS_READ_BYTE_READER_RANGE, BUILTIN_FS_CLOSE_BYTE_READER, BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE, BUILTIN_FS_READ_PRIVATE_SESSION_TOKEN, BUILTIN_FS_READ_PRIVATE_BYTE_READER, BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC, BUILTIN_CRYPTO_SECURE_RANDOM_BYTES, BUILTIN_CRYPTO_VERIFY_ED25519, BUILTIN_GUI_SURFACE_OPEN, BUILTIN_GUI_SUBMIT_FRAME, BUILTIN_GUI_READBACK, BUILTIN_GUI_SURFACE_CLOSE, BUILTIN_GUI_TEXTURE_UPLOAD, BUILTIN_GUI_TEXTURE_CLOSE, BUILTIN_GUI_CPU_WINDOW_OPEN, BUILTIN_GUI_WINDOW_RESIZE, BUILTIN_GUI_WINDOW_SET_ICON, BUILTIN_GUI_WINDOW_APP_DIRECTORY, BUILTIN_GUI_WINDOW_INFO, BUILTIN_GUI_WINDOW_POLL, BUILTIN_GUI_WINDOW_CLOSE, BUILTIN_GUI_CPU_WINDOW_BEGIN, BUILTIN_GUI_CPU_WINDOW_WRITE_TILE, BUILTIN_GUI_CPU_WINDOW_COMMIT, BUILTIN_GUI_CPU_WINDOW_CANCEL, BUILTIN_GUI_CPU_WINDOW_READBACK_TILE, BUILTIN_FONT_FACE_BEGIN, BUILTIN_FONT_FACE_APPEND, BUILTIN_FONT_FACE_FINISH, BUILTIN_FONT_FACE_ABORT, BUILTIN_FONT_FACE_CLOSE, BUILTIN_FONT_FACE_INFO, BUILTIN_FONT_FACE_SHAPE, BUILTIN_FONT_FACE_RASTER, BUILTIN_FONT_FACE_OUTLINE, BUILTIN_FONT_FACE_RASTER_REGION, BUILTIN_FONT_FACE_SHAPE_AT_SIZE, BUILTIN_MSI_AUTHORING_DATABASE, BUILTIN_FS_OPEN_NEW_BYTE_WRITER, BUILTIN_CRYPTO_SHA256_BEGIN, BUILTIN_CRYPTO_SHA256_APPEND, BUILTIN_CRYPTO_SHA256_FINISH, BUILTIN_CRYPTO_SHA256_ABORT, BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER, BUILTIN_FS_APPEND_BYTE_WRITER, BUILTIN_FS_COMMIT_BYTE_WRITER, BUILTIN_FS_ABORT_BYTE_WRITER,};
use crate::hybrid::container::{Lib2Error, Lib2Image};
use crate::hybrid::image::{ExportKind, FieldDef, TypeDef, TypeKind, TypeRef, WangImage};
use crate::hybrid::program::GlobalEntry;
use crate::hybrid::slab::{
    FallbackEntry, MethodFallbackTable, NativeSlab, ResolvedDispatch, SlabError, WbcFallback,
    WBC_ABI_VERSION,
};
use crate::hybrid::execution::ExecutionMode;
use crate::hybrid::stackmap::{SlotKind, StackMap, STACKMAP_VERSION};
use crate::value::{values_equal, LocalRcOption, Obj, Value as HostValue};
use crate::types::{InlineSum, InlineVariant, SumPayload, SumWidth};
use crate::wanglib::ArchiveTarget;

#[cfg(not(target_arch = "wasm32"))]
type NetRegistryArc = Arc<Mutex<crate::net::NetRegistry>>;
#[cfg(target_arch = "wasm32")]
type NetRegistryArc = ();
#[cfg(any(unix,windows))]
type SocketDomainArc=Arc<crate::net::SocketDomain>;
#[cfg(not(any(unix,windows)))]
type SocketDomainArc=();


// ------------------------- 错误类型 -------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum VmModuleError {
    /// 容器解码 / 校验失败（magic、版本、摘要、镜像、栈图等）。
    Load(Lib2Error),
    /// 导出名不存在。
    ExportNotFound(String),
    /// 导出项不是方法（类型导出不可直接调用）。
    ExportNotMethod(String),
    /// 方法槽未绑定实现。
    UnboundMethod(MethodHandle),
    /// 方法存在但没有字节码实现（纯 AOT 方法）。
    NoCode(MethodHandle),
    ArgCountMismatch { expected: usize, found: usize },
    TypeFault { expected: RegType, found: RegType },
    Verify(BytecodeError),
    Run(VmError),
    /// 方法槽表操作失败（未绑定、代际回退、重复绑定等）。
    Abi(AbiError),
    /// 装载期自洽校验失败（导出悬空、代码下标越界、外部符号未解析等）。
    BadImage(String),
    /// Hybrid 回退表/native slab 自洽校验失败。
    Slab(SlabError),
    /// Method has no host/native ABI (e.g. named payload enum signatures).
    SourceOnlyMethod(MethodHandle),
}

impl From<Lib2Error> for VmModuleError {
    fn from(e: Lib2Error) -> Self {
        VmModuleError::Load(e)
    }
}

impl From<BytecodeError> for VmModuleError {
    fn from(e: BytecodeError) -> Self {
        VmModuleError::Verify(e)
    }
}

impl From<AbiError> for VmModuleError {
    fn from(e: AbiError) -> Self {
        VmModuleError::Abi(e)
    }
}

impl std::fmt::Display for VmModuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VmModuleError {}

// ------------------------- 中间值形态 -------------------------

/// 与宿主 Value 解耦的适配值。跨边界转换由宿主侧完成；这里只做 WBC 标量/引用映射。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AdapterValue {
    Void,
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    /// 宿主对象句柄键；`0` 表示空引用。
    Ref(u64),
}

impl AdapterValue {
    pub fn from_bc(v: BcValue) -> Self {
        match v {
            BcValue::I32(i) => AdapterValue::I32(i),
            BcValue::I64(i) => AdapterValue::I64(i),
            BcValue::F64(x) => AdapterValue::F64(x),
            BcValue::Bool(b) => AdapterValue::Bool(b),
            BcValue::Ref(r) => AdapterValue::Ref(r),
        }
    }

    pub fn to_bc(self) -> BcValue {
        match self {
            AdapterValue::Void => BcValue::I64(0),
            AdapterValue::Bool(b) => BcValue::Bool(b),
            AdapterValue::I32(i) => BcValue::I32(i),
            AdapterValue::I64(i) => BcValue::I64(i),
            AdapterValue::F64(x) => BcValue::F64(x),
            AdapterValue::Ref(r) => BcValue::Ref(r),
        }
    }

    pub fn reg_type(&self) -> RegType {
        match self {
            AdapterValue::Void => RegType::Void,
            AdapterValue::Bool(_) => RegType::Bool,
            AdapterValue::I32(_) => RegType::I32,
            AdapterValue::I64(_) => RegType::I64,
            AdapterValue::F64(_) => RegType::F64,
            AdapterValue::Ref(_) => RegType::Ref,
        }
    }
}

// ------------------------- 镜像符号表 -------------------------

// Use the exact checked source parser for both WBC builtin and method IDs.
// Width-specific parsing validates the i32 range before its physical carrier.
fn checked_signed_decimal(width: crate::ir::SignedDecimal, text: &str) -> Result<BcValue, VmError> {
    width.parse(text)
        .map(|value| match width {
            crate::ir::SignedDecimal::I32 => BcValue::I32(value as i32),
            crate::ir::SignedDecimal::I64 => BcValue::I64(value),
        })
        .map_err(|_| VmError::Native(format!("cannot parse `{text}` as {}", width.error_type())))
}

fn abi_type_to_reg(ty: AbiType) -> RegType {
    match ty {
        AbiType::Void => RegType::Void,
        AbiType::Scalar(AbiScalar::Bool) => RegType::I64,
        AbiType::Scalar(s) if s.is_float() => RegType::F64,
        AbiType::Scalar(
            AbiScalar::I8
            | AbiScalar::I16
            | AbiScalar::I32
            | AbiScalar::U8
            | AbiScalar::U16
            | AbiScalar::U32,
        ) => RegType::I32,
        AbiType::Scalar(_) => RegType::I64,
        AbiType::Ref | AbiType::Delegate(_) | AbiType::ScopedCallable(_) | AbiType::PrivateWidePod(_) | AbiType::PrivateClassMut(_) | AbiType::PrivateClassTake(_) | AbiType::NestedSum(_) | AbiType::Aggregate { .. } => RegType::Ref,
    }
}

fn type_ref_to_reg(ty: &TypeRef) -> RegType {
    match ty {
        TypeRef::Void => RegType::Void,
        TypeRef::Bool => RegType::I64,
        TypeRef::F32 | TypeRef::F64 => RegType::F64,
        TypeRef::I8
        | TypeRef::I16
        | TypeRef::I32
        | TypeRef::U8
        | TypeRef::U16
        | TypeRef::U32 => RegType::I32,
        TypeRef::I64 | TypeRef::U64 => RegType::I64,
        TypeRef::NestedSum(_) | TypeRef::ScopedCallable(_) | TypeRef::Delegate(_) | TypeRef::Ref(_) | TypeRef::Array(_) | TypeRef::FixedArray(_, _) | TypeRef::Generic(_) => {
            RegType::Ref
        }
    }
}

fn scoped_callable_definition(image:&WangImage,program:Option<&crate::hybrid::program::WbcProgram>,method:MethodHandle)->Option<(crate::ir::delegate::DelegateSig,usize)>{
    let def=image.method_by_handle(method)?;let signature=crate::ir::scoped_callable::verified_thunk(def)?;let code=def.code?;
    let program=program?;let function=program.functions.get(method.0 as usize)?;
    if function.id!=method.0||function.module!=def.owner.0||function.name!=def.name||function.code_index!=code.method||code.unit!=0||!program.modules.iter().any(|module|module.id==function.module){return None;}
    Some((signature,code.method as usize))
}
fn delegate_definition(image:&WangImage,program:Option<&crate::hybrid::program::WbcProgram>,method:MethodHandle)->Option<(crate::ir::delegate::DelegateSig,usize)>{
    let def=image.method_by_handle(method)?;let signature=crate::ir::delegate::DelegateSig::from_method(def)?;let code=def.code?;
    let program=program?;let function=program.functions.get(method.0 as usize)?;
    if function.id!=method.0||function.module!=def.owner.0||function.code_index!=code.method||code.unit!=0||!program.modules.iter().any(|module|module.id==function.module){return None;}
    Some((signature,code.method as usize))
}

/// 从镜像派生的验证/运行期符号表：外部方法签名、字段类型、字段名与类型定义解析。
#[derive(Debug, Clone, Default)]
pub struct LoadedSymbols {
    natives: HashMap<MethodHandle, MethodSig>,
    fields: HashMap<FieldHandle, RegType>,
    field_names: HashMap<FieldHandle, (TypeHandle, String)>,
    channel_fields:HashMap<FieldHandle,super::channel_field::Kind>,
    channel_param_guards:HashMap<usize,Vec<usize>>,
    task_field_slots:HashSet<FieldHandle>,
    task_field_sites:HashSet<(usize,usize)>,
    local_rc_list_sites:std::collections::BTreeMap<(usize,usize),TypeHandle>,
    rc_option_global_slots:std::collections::BTreeMap<u32,TypeHandle>,
    rc_option_global_init_sites:std::collections::BTreeMap<u32,(usize,usize)>,
    rc_option_global_set_sites:std::collections::BTreeMap<(usize,usize),u32>,
    method_names: HashMap<MethodHandle, String>,
    local_methods: HashSet<MethodHandle>,
    private_class_mut_methods:HashSet<MethodHandle>,
    method_outcomes: HashMap<MethodHandle, TaskOutcomeKind>,
    method_owners: HashMap<MethodHandle, TypeHandle>,
    delegate_boundaries:HashMap<usize,(Vec<(usize,crate::ir::delegate::DelegateSig)>,Option<crate::ir::delegate::DelegateSig>)>,
    nested_sum_boundaries:HashMap<usize,(Vec<(usize,InlineSum)>,Option<InlineSum>)>,
    using_resource_enabled:bool,
    packed_wbc_enabled:bool,
    task_list_enabled:bool,
    task_completion_enabled:bool,
    scalar_sum_owners_enabled:bool,
    class_owner:Option<super::class_lease::Authority>,
    shared_class_owner:Option<super::shared_class::Authority>,
    scalar_spills:super::scalar_spill::Layouts,
    scoped_callable_boundaries:HashMap<usize,Vec<(usize,crate::ir::scoped_callable::ScopedCallableSig)>>,
    owned_callable_results:HashMap<usize,crate::ir::scoped_callable::ScopedCallableSig>,
    wide_pod_boundaries:HashMap<usize,(Vec<(usize,TypeHandle,[u8;32])>,Option<(TypeHandle,[u8;32])>)>,
    private_pod_shapes:HashMap<TypeHandle,crate::layout::LocalWideShape>,
    private_pod_trees:HashSet<TypeHandle>,
    private_fields:private_field_scope::PrivateFields,
    private_nominal_bounds:HashMap<usize,Vec<super::nominal_bound_abi::Row>>,
    concrete_methods: HashMap<(TypeHandle, String), MethodHandle>,
    virtual_plan:super::virtual_abi::VirtualPlan,
    types: HashMap<TypeHandle, TypeDef>,
    types_by_name: HashMap<String, TypeHandle>,
    // Clones of one loaded symbol table share this identity. A different
    // image cannot reinterpret a runtime-local numeric type handle.
    nominal_namespace: Arc<()>,
}

impl LoadedSymbols {
    pub(crate) fn from_image(image: &WangImage) -> Self {
        let mut natives = HashMap::new();
        let mut method_names = HashMap::new();
        let mut local_methods = HashSet::new();
        let mut method_outcomes = HashMap::new();
        let mut method_owners = HashMap::new();
        let mut delegate_boundaries=HashMap::new();
        let mut nested_sum_boundaries=HashMap::new();
        let mut scoped_callable_boundaries=HashMap::new();
        let mut owned_callable_results=HashMap::new();
        let mut wide_pod_boundaries=HashMap::new();
        let (private_pod_shapes,private_pod_trees)=super::pod_tree::shapes(image).map(|s|(s.all,s.tree)).unwrap_or_default();
        let wide_layouts=if image.methods.iter().any(|m|m.has_private_wide_pod_abi()){image.types.iter().filter(|t|private_pod_shapes.contains_key(&t.id)).map(|t|(t.id,t.layout_hash)).collect::<HashMap<_,_>>()}else{HashMap::new()};
        let mut concrete_methods = HashMap::new();
        let type_kinds: HashMap<TypeHandle, TypeKind> =
            image.types.iter().map(|t| (t.id, t.kind)).collect();
        for m in &image.methods {
            if m.has_nested_sum_abi(){
                let args=m.params.iter().enumerate().filter_map(|(i,t)|if let TypeRef::NestedSum(code)=t{InlineSum::from_code(*code).map(|layout|(i,layout))}else{None}).collect();
                let ret=if let TypeRef::NestedSum(code)=m.ret{InlineSum::from_code(code)}else{None};
                if let Some(code)=m.code{nested_sum_boundaries.insert(code.method as usize,(args,ret));}
            }
            if m.has_private_wide_pod_abi(){
                let args=m.abi.params.iter().enumerate().filter_map(|(i,a)|if let AbiType::PrivateWidePod(nominal)=a{wide_layouts.get(nominal).map(|hash|(i,*nominal,*hash))}else{None}).collect();
                let ret=if let AbiType::PrivateWidePod(nominal)=m.abi.ret{wide_layouts.get(&nominal).map(|hash|(nominal,*hash))}else{None};
                if let Some(code)=m.code{wide_pod_boundaries.insert(code.method as usize,(args,ret));}
            }
            if m.has_scoped_callable_abi(){
                let args=m.params.iter().enumerate().filter_map(|(i,t)|if let TypeRef::ScopedCallable(code)=t{crate::ir::scoped_callable::ScopedCallableSig::decode(*code).map(|sig|(i,sig))}else{None}).collect();
                if let Some(code)=m.code{
                    scoped_callable_boundaries.insert(code.method as usize,args);
                    if let TypeRef::ScopedCallable(sig)=m.ret{
                        if let Some(sig)=crate::ir::scoped_callable::ScopedCallableSig::decode(sig).filter(|sig|sig.owned()){
                            owned_callable_results.insert(code.method as usize,sig);
                        }
                    }
                }
            }
            if m.has_delegate_abi(){
                let args=m.params.iter().enumerate().filter_map(|(i,t)|if let TypeRef::Delegate(code)=t{crate::ir::delegate::DelegateSig::decode(*code).map(|sig|(i,sig))}else{None}).collect();
                let ret=if let TypeRef::Delegate(code)=m.ret{crate::ir::delegate::DelegateSig::decode(code)}else{None};
                if let Some(code)=m.code{delegate_boundaries.insert(code.method as usize,(args,ret));}
            }
            let params = m.abi.params.iter().map(|p| abi_type_to_reg(*p)).collect();
            let ret = abi_type_to_reg(m.abi.ret);
            natives.insert(m.handle, MethodSig::new(params, ret));
            method_names.insert(m.handle, m.name.clone());
            if m.code.is_some() { local_methods.insert(m.handle); }
            method_outcomes.insert(m.handle, match &m.ret {
                TypeRef::Void => TaskOutcomeKind::Unit,
                TypeRef::Bool => TaskOutcomeKind::Bool,
                TypeRef::I8 => TaskOutcomeKind::Int8,
                TypeRef::I16 => TaskOutcomeKind::Int16,
                TypeRef::I32 => TaskOutcomeKind::Int32,
                TypeRef::U8 => TaskOutcomeKind::UInt8,
                TypeRef::U16 => TaskOutcomeKind::UInt16,
                TypeRef::U32 => TaskOutcomeKind::UInt32,
                TypeRef::F32 => TaskOutcomeKind::Float32,
                TypeRef::I64 => TaskOutcomeKind::Int64,
                TypeRef::U64 => TaskOutcomeKind::UInt64,
                TypeRef::F64 => TaskOutcomeKind::Float64,
                _ => TaskOutcomeKind::Unsupported,
            });
            method_owners.insert(m.handle, m.owner);
            if matches!(type_kinds.get(&m.owner), Some(TypeKind::Class)) {
                if let Some((_, simple)) = m.name.rsplit_once('.') {
                    concrete_methods.insert((m.owner, simple.to_string()), m.handle);
                }
            }
        }
        let mut fields = HashMap::new();
        let mut field_names = HashMap::new();
        let mut channel_fields=HashMap::new();
        let mut channel_param_guards:HashMap<usize,Vec<usize>>=HashMap::new();
        for method in &image.methods{
            if let Some(code)=method.code{
                for (slot,ty) in method.params.iter().enumerate(){
                    if super::channel_field::is_string_param(ty){channel_param_guards.entry(code.method as usize).or_default().push(slot);}
                }
            }
        }
        let mut fid = 0u32;
        for t in &image.types {
            for f in &t.fields {
                let h = FieldHandle(fid);
                fields.insert(h, type_ref_to_reg(&f.ty));
                field_names.insert(h, (t.id, f.name.clone()));
                if let Some(kind)=super::channel_field::field_kind(&f.ty){channel_fields.insert(h,kind);}
                fid += 1;
            }
        }
        let mut private_nominal_bounds=HashMap::<usize,Vec<_>>::new();
        if let Ok(rows)=super::nominal_bound_abi::rows(image){for row in rows{private_nominal_bounds.entry(row.code).or_default().push(row);}}
        let types = image.types.iter().map(|t| (t.id, t.clone())).collect();
        // Name lookup exists for legacy host-created untagged objects only.
        // A duplicate display name cannot choose a nominal owner.
        let mut types_by_name = HashMap::new();
        let mut ambiguous = HashSet::new();
        for ty in &image.types {
            let display=crate::hybrid::container::schema_type_map::display(&ty.name);
            if display!=ty.name{types_by_name.insert(ty.name.clone(),ty.id);}
            if ambiguous.contains(display){continue;}
            if types_by_name.insert(display.to_owned(),ty.id).is_some(){
                types_by_name.remove(display);ambiguous.insert(display.to_owned());
            }
        }
        Self {
            natives,
            fields,
            field_names,
            channel_fields,
            channel_param_guards,
            task_field_slots:HashSet::new(),
            task_field_sites:HashSet::new(),
            local_rc_list_sites:std::collections::BTreeMap::new(),
            rc_option_global_slots:std::collections::BTreeMap::new(),
            rc_option_global_init_sites:std::collections::BTreeMap::new(),
            rc_option_global_set_sites:std::collections::BTreeMap::new(),
            method_names,
            local_methods,
            private_class_mut_methods:image.methods.iter().filter(|m|m.has_private_class_owner_abi()).map(|m|m.handle).collect(),
            method_outcomes,
            method_owners,
            delegate_boundaries,
            nested_sum_boundaries,
            using_resource_enabled:false,
            packed_wbc_enabled:false,
            task_list_enabled:false,
            task_completion_enabled:false,
            scalar_sum_owners_enabled:false,
            class_owner:None,
            shared_class_owner:None,
            scalar_spills:Default::default(),
            scoped_callable_boundaries,
            owned_callable_results,
            wide_pod_boundaries,
            private_pod_shapes,
            private_pod_trees,
            private_fields:private_field_scope::PrivateFields::from_image(image),
            private_nominal_bounds,
            concrete_methods,
            virtual_plan:Default::default(),
            types,
            types_by_name,
            nominal_namespace: Arc::new(()),
        }
    }

    pub(crate) fn verify_context(&self) -> crate::hybrid::bytecode::VerifyContext<'_> {
        crate::hybrid::bytecode::VerifyContext {
            natives: &self.natives,
            fields: &self.fields,
        }
    }

    pub fn native_sig(&self, handle: MethodHandle) -> Option<&MethodSig> {
        self.natives.get(&handle)
    }

    pub fn field_type(&self, field: FieldHandle) -> Option<RegType> {
        self.fields.get(&field).copied()
    }

    pub fn field_name(&self, field: FieldHandle) -> Option<&(TypeHandle, String)> {
        self.field_names.get(&field)
    }

    pub fn method_name(&self, handle: MethodHandle) -> Option<&str> {
        self.method_names.get(&handle).map(String::as_str)
    }

    pub fn type_def(&self, ty: TypeHandle) -> Option<&TypeDef> {
        self.types.get(&ty)
    }

    pub fn type_by_name(&self, name: &str) -> Option<TypeHandle> {
        self.types_by_name.get(name).copied()
    }

    /// 运行期虚/接口分发：按 receiver 的实际类型解析具体方法句柄。
    pub fn resolve_virtual(
        &self,
        receiver_ty: TypeHandle,
        method: MethodHandle,
    ) -> Result<MethodHandle, VmError> {
        let owner = *self
            .method_owners
            .get(&method)
            .ok_or_else(|| VmError::Native(format!("unknown virtual method {}", method.0)))?;
        if self.virtual_plan.strict&&!self.virtual_plan.methods.contains(&method){
            return Err(VmError::Native("E_VIRTUAL_SIGNATURE: unknown verified virtual method".into()));
        }
        let owner_kind = self.types.get(&owner).map(|t| t.kind);
        let method_name = self
            .method_names
            .get(&method)
            .ok_or_else(|| VmError::Native(format!("unknown virtual method {}", method.0)))?;
        if owner_kind == Some(TypeKind::Interface) {
            let receiver_def = self.types.get(&receiver_ty).ok_or_else(|| {
                VmError::Native(format!(
                    "virtual dispatch: receiver type {} has no metadata",
                    receiver_ty.0
                ))
            })?;
            if !receiver_def.interfaces.contains(&owner) {
                return Err(VmError::Native(format!(
                    "virtual dispatch: type `{}` does not implement interface {}",
                    crate::hybrid::container::schema_type_map::display(&receiver_def.name), owner.0
                )));
            }
            if self.virtual_plan.methods.contains(&method){
                return self.virtual_plan.targets.get(&(receiver_ty,method)).copied()
                    .ok_or_else(||VmError::Native("E_VIRTUAL_SIGNATURE: exact checked interface implementation missing".into()));
            }
            return self
                .concrete_methods
                .get(&(receiver_ty, method_name.clone()))
                .copied()
                .ok_or_else(|| {
                    VmError::Native(format!(
                        "virtual dispatch: type `{}` has no method `{method_name}`",
                        crate::hybrid::container::schema_type_map::display(&receiver_def.name)
                    ))
                });
        }
        if receiver_ty == owner {
            return Ok(method);
        }
        Err(VmError::Native(format!(
            "virtual dispatch: receiver type {} is not owner {}",
            receiver_ty.0, owner.0
        )))
    }
}

// ------------------------- 跨边界句柄表 -------------------------

fn pack_handle(index: u32, generation: u32) -> u64 {
    (generation as u64) << 32 | index as u64
}

fn unpack_handle(handle: u64) -> (u32, u32) {
    (handle as u32, (handle >> 32) as u32)
}

#[derive(Debug,Clone)]
struct DelegateTag{namespace:Arc<()>,method:MethodHandle,signature:crate::ir::delegate::DelegateSig}
#[derive(Debug,Clone)]
struct ScopedCallableTag{signature:crate::ir::scoped_callable::ScopedCallableSig,creator_depth:usize,captures:Vec<BcValue>}
#[derive(Debug, Clone)]
struct HostSlot {
    generation: u32,
    occupied: bool,
    pinned: bool,
    value: HostValue,
    ty: TypeHandle,
    delegate:Option<DelegateTag>,
}

#[derive(Debug, Default, Clone)]
struct OwnerFrame {
    depth: usize,
    temps: HashSet<u64>,
    locals: HashSet<u64>,
    // Exact caller-temporary transfers and one-shot retired receipts.
    transfer_candidates:HashSet<u64>,
    transferred_params:HashSet<u64>,
    retired_params:HashSet<u64>,
    scoped_callables:Vec<u64>,
    // Views created in a synchronous cooperative helper are not statement
    // temporaries. Retire only exact unescaped cells at the helper boundary.
    cooperative_views:Vec<u64>,
    // Exact fresh narrow arrays cannot cross the creator invocation.
    narrow_arrays:Vec<u64>,
    local_rc_lists:Vec<u64>,
    wide_pod_records:Vec<u64>,
    shared_move_tickets:std::collections::BTreeSet<(usize,usize)>,
    using_leases:Vec<u64>,
    using_failures:Vec<String>,
    packed:Option<Rc<std::cell::RefCell<packed_wbc::Frame>>>,
}

fn scoped_scalar_sum(value:&HostValue)->bool{
    matches!(value,HostValue::InlineSum(sum) if !sum.layout().has_owned_payload()&&!sum.layout().has_nested()&&!sum.layout().owns_rc())
}
fn scoped_owner(value: &HostValue) -> bool {
    matches!(
        value,
        HostValue::Rc(_) | HostValue::Arc(_) | HostValue::RcFromArc(_)
            | HostValue::WeakRc(_) | HostValue::WeakArc(_) | HostValue::LocalRcOption(_) | HostValue::WideTaskOutcome(_) | HostValue::WbcTaskList(_)
    )
}

#[derive(Debug,Clone)]
struct LocalRcListStamp{nominal:TypeHandle,namespace:Arc<()>,depth:usize}
fn local_rc_list_error()->VmError{VmError::Native("E_WBC_LOCAL_RC_LIST: exact live local Rc list or nominal required".into())}
/// 代际句柄表：主 VM 引用值穿过 WBC 边界的存放处。
///
/// 句柄 = 低 32 位槽下标 | 高 32 位代际；槽位复用时代际递增，旧句柄自动失效（ABA 防护）。
/// 句柄表随注册表存活，热更 reload 不清空，已在册句柄跨代际保持有效。
#[derive(Debug, Default, Clone)]
pub struct HostHandleTable {
    // The same root owns all synchronous calls, workers and resumptions.
    // Reload and handle snapshots must not reset its granted capabilities.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fs_grants: Arc<crate::builtins::FsGrants>,
    // Stable process handles escaping an exported call belong to this host.
    process_roots: HashMap<u64, Pin>,
    task_root:Option<Arc<()>>,
    task_list_authority:task_list::Authority,
    task_list_seen:bool,
    task_list_provenance:Option<Arc<super::bytecode::TaskListProvenance>>,
    slots: Vec<HostSlot>,
    free: Vec<u32>,
    live: usize,
    /// 字符串常量驻留缓存；句柄失效后惰性重建。
    strings: HashMap<String, u64>,
    // Exact reverse key for each interned generation; shares the original
    // immutable string backing, even if a host later replaces slot.value.
    // Never scan the full forward cache when retiring an unrelated handle.
    string_keys: HashMap<u64, Rc<str>>,
    // Finite immutable literals from verified code pools. Both maps are
    // owned by this root; no raw handle or mutable alias is accepted.
    any_i64_literals: HashMap<i64,u64>,
    any_i64_literal_handles: HashMap<u64,i64>,
    delegates:HashMap<(usize,u32),u64>,
    scoped_callables:HashMap<u64,ScopedCallableTag>,
    affine_objects:HashMap<usize,std::rc::Weak<crate::value::ObjectCell>>,
    // Exact worker-created Rc identities; the registry never owns payloads.
    affine_rc:HashMap<usize,std::rc::Weak<RefCell<HostValue>>>,
    wide_pod_namespaces:HashMap<u64,Arc<()>>,
    has_nested_sum_values:bool,
    using_leases:HashMap<u64,using_resource::Lease>,
    collection_stamps:super::collection_erasure::Stamps,
    local_rc_lists:HashMap<u64,LocalRcListStamp>,
    /// Test-only mock registry backing WBC `Mock.*` builtins.
    mocks: HashMap<String, HostValue>,
    owner_frames: Vec<OwnerFrame>,
    pending_counted_transfer:HashSet<u64>,
    owner_depth: usize,
    scalar_sum_owners:bool,
    class_scope:class_lease::Scope,
    shared_classes:shared_class::SharedSlots,
}

impl HostHandleTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一个主 VM 引用值，返回稳定句柄；`0` 保留为空引用。
    pub fn insert(&mut self, value: HostValue, ty: TypeHandle) -> u64 {
        self.insert_with_pin(value, ty, false)
    }

    /// 登记宿主显式持有的句柄；在宿主调用 `remove` 前不会被内部清理回收。
    pub fn insert_pinned(&mut self, value: HostValue, ty: TypeHandle) -> u64 {
        self.insert_with_pin(value, ty, true)
    }

    fn insert_with_pin(&mut self, value: HostValue, ty: TypeHandle, pinned: bool) -> u64 {
        // Only the dedicated lexical class creation/field read path may
        // return a canonical private class handle. Generic inserts cannot
        // resurrect a stamped cell or mint another pinned/root alias.
        if Self::reject_lexical_cell_insert(&value)||matches!(value,HostValue::WbcClassCollection(_)|HostValue::WbcFieldTask(_)){return 0;}
        let track = !pinned && self.owner_depth > 0 && (scoped_owner(&value)||(self.scalar_sum_owners&&scoped_scalar_sum(&value)));
        let helper_view=!pinned&&self.owner_depth>1&&super::bytecode::wbc_cooperative_active()&&matches!(&value,HostValue::MemView(_));
        let handle = self.insert_slot(value, ty, pinned);
        if track { self.active_owners().temps.insert(handle); }
        if helper_view { self.active_owners().cooperative_views.push(handle); }
        handle
    }

    fn insert_slot(&mut self, value: HostValue, ty: TypeHandle, pinned: bool) -> u64 {
        self.has_nested_sum_values|=value.inline_layout().is_some_and(InlineSum::has_nested);
        self.task_list_seen|=matches!(value,HostValue::WbcTaskList(_));
        self.live += 1;
        while let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            if slot.generation >= packed_wbc::PACKED_TAG - 1 { continue; }
            slot.generation += 1;
            slot.occupied = true;
            slot.pinned = pinned;
            slot.value = value;
            slot.ty = ty;
            slot.delegate=None;
            return pack_handle(index, slot.generation);
        }
        let index = self.slots.len() as u32;
        self.slots.push(HostSlot {
            generation: 1,
            occupied: true,
            pinned,
            value,
            ty,
            delegate:None,
        });
        pack_handle(index, 1)
    }

    // Scalar-only invocations update a depth counter, without allocating a
    // frame or touching any parent's local handles.
    fn active_owners(&mut self) -> &mut OwnerFrame {
        debug_assert!(self.owner_depth > 0);
        if self.owner_frames.last().is_none_or(|f| f.depth != self.owner_depth) {
            self.owner_frames.push(OwnerFrame { depth: self.owner_depth, ..OwnerFrame::default() });
        }
        self.owner_frames.last_mut().unwrap()
    }

    fn bind_owner(&mut self, handle: u64, scalar:bool) -> Result<u64, VmError> {
        if self.owner_depth == 0 {
            return Err(VmError::Native("missing WBC owner frame".into()));
        }
        let value = self.resolve(handle).filter(|v| if scalar{self.scalar_sum_owners&&scoped_scalar_sum(v)}else{scoped_owner(v)})
            .ok_or_else(|| VmError::Native("invalid WBC owner handle".into()))?;
        let local = if self.owner_frames.last().is_some_and(|f| {
            f.depth == self.owner_depth && f.temps.contains(&handle)
        }) {
            handle
        } else {
            // A caller, another binding or a global still owns the source.
            self.insert_slot(value.clone(), TypeHandle(0), false)
        };
        let frame = self.active_owners();
        frame.temps.remove(&local);
        frame.locals.insert(local);
        Ok(local)
    }

    /// 驻留不可变字符串常量，命中有效句柄时不重复分配。
    pub fn intern_string(&mut self, value: &str) -> u64 {
        if let Some(handle) = self.strings.get(value).copied() {
            if self.resolve(handle).is_some() {
                return handle;
            }
            self.forget_interned_string(handle);
        }
        let key: Rc<str> = Rc::from(value);
        let handle = self.insert(HostValue::Str(key.clone()), TypeHandle(0));
        self.strings.insert(value.to_owned(), handle);
        self.string_keys.insert(handle, key);
        handle
    }

    // Only direct exact-generation removal; a stale association must not
    // delete a newer forward binding. Not derived from mutable slot.value.
    fn forget_interned_string(&mut self, handle: u64) {
        if let Some(key) = self.string_keys.remove(&handle) {
            if self.strings.get(key.as_ref()).copied() == Some(handle) {
                self.strings.remove(key.as_ref());
            }
        }
    }

    fn intern_any_i64_literal(&mut self,value:i64)->Result<u64,VmError>{
        if let Some(handle)=self.any_i64_literals.get(&value).copied(){
            if self.any_i64_literal_handles.get(&handle)==Some(&value)
                && matches!(self.resolve(handle),Some(HostValue::Int(actual)) if *actual==value)
            { return Ok(handle); }
            // An invariant fault cannot silently replace a live/stale root.
            return Err(VmError::Native("E_WBC_ANY_LITERAL: inconsistent literal owner cache".into()));
        }
        let handle=self.insert(HostValue::Int(value),TypeHandle(0));
        self.any_i64_literals.insert(value,handle);
        self.any_i64_literal_handles.insert(handle,value);
        Ok(handle)
    }

    pub fn resolve(&self, handle: u64) -> Option<&HostValue> {
        if self.local_rc_lists.contains_key(&handle){return None;}
        self.slot(handle).filter(|slot|slot.delegate.is_none()).map(|slot| &slot.value)
    }

    fn intern_delegate(&mut self,namespace:Arc<()>,method:MethodHandle,signature:crate::ir::delegate::DelegateSig)->u64{
        let key=(Arc::as_ptr(&namespace) as usize,method.0);
        if let Some(handle)=self.delegates.get(&key).copied(){if self.slot(handle).and_then(|slot|slot.delegate.as_ref()).is_some_and(|tag|Arc::ptr_eq(&tag.namespace,&namespace)&&tag.method==method&&tag.signature==signature){return handle;}}
        let handle=self.insert_slot(HostValue::Void,TypeHandle(0),false);
        self.slots[unpack_handle(handle).0 as usize].delegate=Some(DelegateTag{namespace,method,signature});
        self.delegates.insert(key,handle);handle
    }
    fn drain_delegates(&mut self,live:&HashSet<usize>){
        let stale:Vec<_>=self.delegates.iter().filter(|((namespace,_),_)|!live.contains(namespace)).map(|(_,handle)|*handle).collect();
        for handle in stale{self.remove(handle);}
    }

    /// Remove a slot and transfer ownership of its value to the caller.
    fn take(&mut self, handle: u64) -> Option<HostValue> {
        if self.local_rc_lists.contains_key(&handle){return None;}
        if self.class_scope.contains(handle)||self.shared_classes.contains(handle){return None;}
        let (index, generation) = unpack_handle(handle);
        let slot = self.slots.get_mut(index as usize)?;
        if !slot.occupied || slot.generation != generation || slot.delegate.is_some() {
            return None;
        }
        slot.occupied = false;
        slot.pinned = false;
        let value = std::mem::replace(&mut slot.value, HostValue::Void);
        self.live -= 1;
        self.free.push(index);
        self.wide_pod_namespaces.remove(&handle);
        self.forget_interned_string(handle);
        Some(value)
    }

    /// 返回有效句柄登记时的静态类型。
    pub fn type_of(&self, handle: u64) -> Option<TypeHandle> {
        self.slot(handle).filter(|slot|slot.delegate.is_none()).map(|slot| slot.ty)
    }

    fn slot(&self, handle: u64) -> Option<&HostSlot> {
        let (index, generation) = unpack_handle(handle);
        let slot = self.slots.get(index as usize)?;
        if !slot.occupied || slot.generation != generation {
            return None;
        }
        Some(slot)
    }

    pub fn resolve_mut(&mut self, handle: u64) -> Option<&mut HostValue> {
        if self.local_rc_lists.contains_key(&handle){return None;}
        if self.any_i64_literal_handles.contains_key(&handle)||self.shared_classes.is_collection(handle){return None;}
        let (index, generation) = unpack_handle(handle);
        let slot = self.slots.get_mut(index as usize)?;
        if !slot.occupied || slot.generation != generation || slot.delegate.is_some() {
            return None;
        }
        Some(&mut slot.value)
    }

    /// 显式释放句柄；返回是否命中在册槽位。
    pub fn remove(&mut self, handle: u64) -> bool {
        if self.local_rc_lists.contains_key(&handle){return false;}
        if self.class_scope.contains(handle){return false;}
        if self.shared_classes.contains(handle){return !self.shared_classes.local(handle)&&self.retire_shared_slot(handle,0).unwrap_or(false);}
        if self.process_roots.remove(&handle).is_some() { return true; }
        let (index, generation) = unpack_handle(handle);
        let Some(slot) = self.slots.get_mut(index as usize) else {
            return false;
        };
        if !slot.occupied || slot.generation != generation {
            return false;
        }
        slot.occupied = false;
        slot.pinned = false;
        slot.value = HostValue::Void;
        if let Some(tag)=slot.delegate.take(){self.delegates.remove(&(Arc::as_ptr(&tag.namespace) as usize,tag.method.0));}
        self.scoped_callables.remove(&handle);
        self.wide_pod_namespaces.remove(&handle);
        self.free.push(index);
        self.live -= 1;
        self.forget_interned_string(handle);
        if let Some(value)=self.any_i64_literal_handles.remove(&handle){
            if self.any_i64_literals.get(&value)==Some(&handle){self.any_i64_literals.remove(&value);}
        }
        true
    }

    /// 是否为宿主显式持有、必须由宿主 `remove` 释放的句柄。
    pub fn is_pinned(&self, handle: u64) -> bool {
        self.slot(handle).is_some_and(|slot| slot.pinned)
    }

    pub fn live(&self) -> usize {
        self.live + self.process_roots.len()
    }

    /// 返回当前仍在册的有效句柄（含槽下标与代际）。
    pub fn live_handles(&self) -> Vec<u64> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                slot.occupied
                    .then(|| pack_handle(index as u32, slot.generation))
            })
            .chain(self.process_roots.keys().copied())
            .collect()
    }

    /// 句柄当前代际；已失效句柄返回 `None`。
    pub fn generation_of(&self, handle: u64) -> Option<u32> {
        let (index, generation) = unpack_handle(handle);
        let slot = self.slots.get(index as usize)?;
        if !slot.occupied || slot.generation != generation {
            return None;
        }
        Some(generation)
    }
}

// ------------------------- 外部原生方法 -------------------------

/// 注册表内显式注册的原生闭包。
pub struct RegisteredNative {
    pub sig: MethodSig,
    pub call: Box<
        dyn FnMut(&[BcValue], &mut HostHandleTable) -> Result<BcValue, VmError> + Send,
    >,
}

impl std::fmt::Debug for RegisteredNative {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisteredNative")
            .field("sig", &self.sig)
            .finish()
    }
}

// ------------------------- 值映射 -------------------------

/// 主 VM 值 → WBC 值；引用类型进入句柄表，返回句柄。
pub fn host_to_bc(value: &HostValue, handles: &mut HostHandleTable) -> BcValue {
    match value {
        HostValue::Void => BcValue::I64(0),
        HostValue::Bool(b) => BcValue::I64(i64::from(*b)),
        HostValue::Int(i) => BcValue::I64(*i),
        HostValue::UInt(u) => BcValue::I64(*u as i64),
        HostValue::Float(f) => BcValue::F64(*f),
        HostValue::Ptr(p) => BcValue::Ref(*p),
        other => {
            let h = handles.insert(other.clone(), TypeHandle(0));
            BcValue::Ref(h)
        }
    }
}

fn host_field_to_bc(value: HostValue, ty: RegType, handles: &mut HostHandleTable) -> BcValue {
    match (ty, &value) {
        (RegType::I32, HostValue::Int(v)) => BcValue::I32(*v as i32),
        (RegType::I32, HostValue::UInt(v)) => BcValue::I32(*v as i32),
        (RegType::I64, HostValue::Int(v)) => BcValue::I64(*v),
        (RegType::I64, HostValue::UInt(v)) => BcValue::I64(*v as i64),
        (RegType::I64, HostValue::Bool(v)) => BcValue::I64(i64::from(*v)),
        (RegType::F64, HostValue::Float(v)) => BcValue::F64(*v),
        (RegType::Ref, _) => BcValue::Ref(handles.insert(value, TypeHandle(0))),
        (RegType::Bool, HostValue::Bool(v)) => BcValue::I64(i64::from(*v)),
        (RegType::Bool, HostValue::Int(v)) => BcValue::I64(i64::from(*v != 0)),
        _ => host_to_bc(&value, handles),
    }
}

fn type_ref_words(ty: &TypeRef, symbols: &LoadedSymbols) -> Option<usize> {
    Some(match ty {
        TypeRef::Bool | TypeRef::I8 | TypeRef::U8 | TypeRef::I16 | TypeRef::U16
        | TypeRef::I32 | TypeRef::U32 | TypeRef::F32 => 1,
        TypeRef::I64 | TypeRef::U64 | TypeRef::F64 => 2,
        TypeRef::Ref(handle) => {
            let def = symbols.type_def(*handle)?;
            if def.kind == TypeKind::Struct {
                ((def.layout.size_bytes as usize) + 3) / 4
            } else {
                1
            }
        }
        TypeRef::FixedArray(inner, count) => {
            type_ref_words(inner, symbols)? * (*count as usize)
        }
        TypeRef::Void | TypeRef::NestedSum(_) | TypeRef::ScopedCallable(_) | TypeRef::Delegate(_) | TypeRef::Generic(_) | TypeRef::Array(_) => return None,
    })
}

fn field_def_for(symbols: &LoadedSymbols, field: FieldHandle) -> Result<FieldDef, VmError> {
    let (owner, name) = symbols
        .field_name(field)
        .ok_or_else(|| VmError::Native(format!("unknown field handle {}", field.0)))?;
    symbols
        .type_def(*owner)
        .and_then(|def| def.fields.iter().find(|f| &f.name == name))
        .cloned()
        .ok_or_else(|| VmError::Native(format!("missing field definition {}", field.0)))
}

fn field_words(field: &FieldDef) -> Result<std::ops::Range<usize>, VmError> {
    let start = (field.offset as usize) / 4;
    let end = ((field.offset + field.size) as usize) / 4;
    if start >= end || end > 4 {
        return Err(VmError::Native("value record field exceeds four words".into()));
    }
    Ok(start..end)
}

fn bc_to_typed_host(
    value: BcValue,
    ty: &TypeRef,
    handles: &mut HostHandleTable,
) -> Result<HostValue, VmError> {
    Ok(match ty {
        TypeRef::I32 => match value {
            BcValue::I32(v) => HostValue::Int(i64::from(v)),
            BcValue::I64(v) => HostValue::Int(v),
            _ => return Err(VmError::Native("value record field expects i32".into())),
        },
        TypeRef::U32 => match value {
            BcValue::I32(v) => HostValue::UInt(u64::from(v as u32)),
            BcValue::I64(v) => HostValue::UInt(v as u64),
            _ => return Err(VmError::Native("value record field expects u32".into())),
        },
        TypeRef::I64 => match value {
            BcValue::I64(v) => HostValue::Int(v),
            BcValue::I32(v) => HostValue::Int(i64::from(v)),
            _ => return Err(VmError::Native("value record field expects i64".into())),
        },
        TypeRef::U64 => match value {
            BcValue::I64(v) => HostValue::UInt(v as u64),
            BcValue::I32(v) => HostValue::UInt(u64::from(v as u32)),
            _ => return Err(VmError::Native("value record field expects u64".into())),
        },
        TypeRef::F32 | TypeRef::F64 => match value {
            BcValue::F64(v) => HostValue::Float(v),
            _ => return Err(VmError::Native("value record field expects float".into())),
        },
        TypeRef::Ref(_) => match value {
            BcValue::Ref(handle) => handles
                .resolve(handle)
                .cloned()
                .ok_or_else(|| VmError::Native("invalid value record nested handle".into()))?,
            _ => return Err(VmError::Native("value record field expects record ref".into())),
        },
        _ => return Err(VmError::Native("unsupported value record field type".into())),
    })
}

fn pack_typed_record(
    bits: &mut [u32; 4],
    ty: &TypeRef,
    words: std::ops::Range<usize>,
    value: HostValue,
    symbols: &LoadedSymbols,
) -> Result<(), VmError> {
    if words.end > 4 || words.start >= words.end || words.len() != type_ref_words(ty, symbols).unwrap_or(0) {
        return Err(VmError::Native("value record field range mismatch".into()));
    }
    match ty {
        TypeRef::I32 => match value {
            HostValue::Int(v) => bits[words.start] = v as u32,
            HostValue::UInt(v) => bits[words.start] = v as u32,
            _ => return Err(VmError::Native("value record i32 mismatch".into())),
        },
        TypeRef::U32 => match value {
            HostValue::UInt(v) => {
                bits[words.start] = u32::try_from(v)
                    .map_err(|_| VmError::Native("value record u32 out of range".into()))?
            }
            HostValue::Int(v) if v >= 0 => bits[words.start] = v as u32,
            _ => return Err(VmError::Native("value record u32 mismatch".into())),
        },
        TypeRef::I64 => match value {
            HostValue::Int(v) => {
                let raw = v as u64;
                bits[words.start] = raw as u32;
                bits[words.start + 1] = (raw >> 32) as u32;
            }
            HostValue::UInt(v) => {
                bits[words.start] = v as u32;
                bits[words.start + 1] = (v >> 32) as u32;
            }
            _ => return Err(VmError::Native("value record i64 mismatch".into())),
        },
        TypeRef::U64 => match value {
            HostValue::UInt(v) => {
                bits[words.start] = v as u32;
                bits[words.start + 1] = (v >> 32) as u32;
            }
            HostValue::Int(v) => {
                let raw = v as u64;
                bits[words.start] = raw as u32;
                bits[words.start + 1] = (raw >> 32) as u32;
            }
            _ => return Err(VmError::Native("value record u64 mismatch".into())),
        },
        TypeRef::F32 => match value {
            HostValue::Float(v) => bits[words.start] = (v as f32).to_bits(),
            _ => return Err(VmError::Native("value record f32 mismatch".into())),
        },
        TypeRef::Ref(_) => match value {
            HostValue::Record(child) => {
                bits[words.start..words.end].copy_from_slice(&child[..words.len()]);
            }
            _ => return Err(VmError::Native("value record nested mismatch".into())),
        },
        _ => return Err(VmError::Native("unsupported value record field type".into())),
    }
    Ok(())
}

fn unpack_typed_record(
    bits: &[u32; 4],
    ty: &TypeRef,
    words: std::ops::Range<usize>,
    symbols: &LoadedSymbols,
) -> Result<HostValue, VmError> {
    if words.end > 4 || words.start >= words.end || words.len() != type_ref_words(ty, symbols).unwrap_or(0) {
        return Err(VmError::Native("value record field range mismatch".into()));
    }
    let first = bits[words.start];
    Ok(match ty {
        TypeRef::I32 => HostValue::Int(i64::from(first as i32)),
        TypeRef::U32 => HostValue::UInt(u64::from(first)),
        TypeRef::I64 => {
            let hi = bits[words.start + 1];
            HostValue::Int((u64::from(first) | (u64::from(hi) << 32)) as i64)
        }
        TypeRef::U64 => {
            let hi = bits[words.start + 1];
            HostValue::UInt(u64::from(first) | (u64::from(hi) << 32))
        }
        TypeRef::F32 => HostValue::Float(f64::from(f32::from_bits(first))),
        TypeRef::Ref(_) => {
            let mut copy = [0u32; 4];
            copy[..words.len()].copy_from_slice(&bits[words.start..words.end]);
            HostValue::Record(copy)
        }
        _ => return Err(VmError::Native("unsupported value record field type".into())),
    })
}

const WBC_CHANNEL_HANDLE_TAG: u32 = 0xFFFF_FFFD;
const WBC_CHANNEL_HANDLE_BASE: u64 = (WBC_CHANNEL_HANDLE_TAG as u64) << 32;

fn wbc_process_handle(handle: u64) -> bool {
    matches!(
        (handle >> 32) as u32,
        WBC_CHANNEL_HANDLE_TAG | 0xFFFF_FFFE | 0xFFFF_FFFF
    )
}

fn serialize_wbc_regs(
    host: &mut HybridHost<'_>,
    suspend: crate::hybrid::bytecode::WbcSuspend,
) -> Option<crate::hybrid::bytecode::WbcResumeFrame> {
    use crate::hybrid::bytecode::{WbcFrameValue, WbcFrameOwned, WbcResumeFrame};
    // All byte cells are checked before consuming any host slot; unique
    // ownership makes the move deterministic and leaves no foreign aliases.
    if !host.can_suspend_regs(&suspend.regs){return None;}
    if affine_frame::can_park(host,&suspend.regs){return affine_frame::park(host,suspend);}
    let mut regs = Vec::with_capacity(suspend.regs.len());
    let mut shared = Vec::new();
    let mut seen = HashMap::new();
    let mut owners = Vec::new();
    for value in suspend.regs {
        match value {
            BcValue::Ref(0) => regs.push(WbcFrameValue::RawHandle(0)),
            BcValue::Ref(handle) if wbc_process_handle(handle) => regs.push(WbcFrameValue::RawHandle(handle)),
            BcValue::Ref(handle) if host.is_wbc_method_ref(handle) => {
                regs.push(WbcFrameValue::MethodRef(MethodHandle(handle as u32)));
            }
            BcValue::Ref(handle) => {
                let index = if let Some(&index) = seen.get(&handle) {
                    index
                } else {
                    let owned = host.handles.take(handle)?;
                    let copied=match owned{
                        HostValue::Bytes(cell)=>WbcFrameOwned::Bytes(Rc::try_unwrap(cell).ok()?.into_inner()),
                        value=>WbcFrameOwned::Send(crate::interp::SendValue::take_value(value).ok()?),
                    };
                    let index = shared.len();
                    if let Some(frame) = host.handles.owner_frames.last() {
                        if frame.locals.contains(&handle) {
                            owners.push((index, true));
                        } else if frame.temps.contains(&handle) {
                            owners.push((index, false));
                        }
                    }
                    shared.push(copied);
                    seen.insert(handle, index);
                    index
                };
                regs.push(WbcFrameValue::Shared(index));
            }
            scalar => regs.push(WbcFrameValue::Scalar(scalar)),
        }
    }
    Some(WbcResumeFrame {
        charge:None,affine:None,
        channel_wait:suspend.channel_wait,
        pins: suspend.pins,
        pc: suspend.pc,
        target: suspend.target,
        random: host.random,
        nominal_namespace: host.symbols.map(|symbols| symbols.nominal_namespace.clone()),
        regs,
        shared,
        owners,
    })
}

fn parked_frame_memory(host:&HybridHost<'_>,regs:&[BcValue])->Result<usize,VmError>{
    if let Some(size)=affine_frame::measure(host,regs)?{return Ok(size);}
    let mut size=4096usize.saturating_add(regs.len().saturating_mul(128));
    let mut seen=HashSet::new();
    for value in regs {
        let BcValue::Ref(handle)=*value else{continue;};
        if handle==0||wbc_process_handle(handle)||host.is_wbc_method_ref(handle)||!seen.insert(handle){continue;}
        if let Some(value)=host.handles.resolve(handle){
            size=size.saturating_add(match value{
                HostValue::Bytes(cell)=>cell.try_borrow().map_err(|_|super::bytecode::frame_admission_error())?.capacity().saturating_add(96),
                HostValue::Str(text)=>text.len().saturating_add(64),
                _=>128,
            });
        }
    }
    if size>super::bytecode::FRAME_MEMORY_LIMIT{return Err(super::bytecode::frame_admission_error());}
    Ok(size)
}

fn wbc_step_outcome(
    host: &mut HybridHost<'_>,
    result: Result<BcValue, VmError>,
) -> crate::hybrid::bytecode::WbcStepOutcome {
    use crate::hybrid::bytecode::WbcStepOutcome;
    match result {
        Err(VmError::Suspend(suspend)) => {
            let charge=match parked_frame_memory(host,&suspend.regs).and_then(super::bytecode::FrameCharge::reserve){
                Ok(charge)=>charge,Err(error)=>return WbcStepOutcome::Done(Err(error)),
            };
            match serialize_wbc_regs(host, *suspend) {
            Some(mut frame) => {frame.charge=Some(charge);WbcStepOutcome::Suspended(frame)},
            None => WbcStepOutcome::Done(Err(VmError::Native(
                "cannot capture resumable WBC frame".into(),
            ))),
        }},
        other => WbcStepOutcome::Done(other),
    }
}
static WBC_CHANNEL_NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Clone, Debug)]
enum WbcChannelValue {
    I32(i32),
    I64(i64),
    UInt(u64),
    F64(f64),
    Bool(bool),
    Str(String),
    Bytes(Vec<u8>),
    Ref(u64, Option<Pin>),
}

struct WbcChannelState {
    capacity: usize,
    closed: bool,
    queue: VecDeque<WbcChannelValue>,
}

/// Private exact WBC field resource owner. A cloned field retains the
/// authentic process lease, not a guessed integer or public pointer.
#[derive(Debug)]
#[doc(hidden)]
pub struct WbcFieldChannel{raw:u64,pin:Pin}
#[derive(Debug)]
pub struct WbcFieldTask{raw:u64,pin:Pin}

struct WbcChannel {
    waiters:super::channel_wait::ChannelWaiters,
    field_identity:Option<(Arc<()>,super::channel_field::Kind)>,
    state: Mutex<WbcChannelState>,
    not_empty: Condvar,
    not_full: Condvar,
}

struct WbcChannelWake {
    version: Mutex<u64>,
    condvar: Condvar,
}

fn wbc_channel_wake() -> &'static WbcChannelWake {
    static WAKE: OnceLock<WbcChannelWake> = OnceLock::new();
    WAKE.get_or_init(|| WbcChannelWake {
        version: Mutex::new(0),
        condvar: Condvar::new(),
    })
}

fn wbc_channel_bump() {
    let wake = wbc_channel_wake();
    let mut version = wake.version.lock().expect("channel wake poisoned");
    *version = version.wrapping_add(1);
    wake.condvar.notify_all();
}

fn wbc_channel_version() -> u64 {
    *wbc_channel_wake().version.lock().expect("channel wake poisoned")
}

fn wbc_channel_wait_wake(observed: u64) {
    let wake = wbc_channel_wake();
    let version = wake.version.lock().expect("channel wake poisoned");
    let _ = wake
        .condvar
        .wait_timeout_while(version, std::time::Duration::from_millis(10), |current| {
            *current == observed
        })
        .expect("channel wake poisoned");
}

fn wbc_channel_table() -> &'static Mutex<HashMap<u64, Arc<WbcChannel>>> {
    static TABLE: OnceLock<Mutex<HashMap<u64, Arc<WbcChannel>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn release_channel(id: u64) {
    let removed = wbc_channel_table().lock().expect("channel table poisoned").remove(&id);
    drop(removed);
}

fn create_wbc_channel(capacity: usize) -> Result<u64,VmError> {create_wbc_channel_with_identity(capacity,None)}
fn create_wbc_channel_with_identity(capacity:usize,field_identity:Option<(Arc<()>,super::channel_field::Kind)>)->Result<u64,VmError>{
    let id = resource::next_id(&WBC_CHANNEL_NEXT)
        .ok_or_else(||VmError::Native("WBC Channel ID space exhausted".into()))?;
    let channel = Arc::new(WbcChannel {
        field_identity,
        waiters:Default::default(),
        state: Mutex::new(WbcChannelState {
            capacity,
            closed: false,
            queue: VecDeque::new(),
        }),
        not_empty: Condvar::new(),
        not_full: Condvar::new(),
    });
    wbc_channel_table()
        .lock()
        .expect("channel table poisoned")
        .insert(id, channel);
    Ok(resource::publish(WBC_CHANNEL_HANDLE_BASE | id))
}

fn wbc_channel_lookup(value: BcValue) -> Result<Arc<WbcChannel>, VmError> {
    let BcValue::Ref(handle) = value else {
        return Err(VmError::Native("expected a Channel receiver".into()));
    };
    if (handle >> 32) as u32 != WBC_CHANNEL_HANDLE_TAG {
        return Err(VmError::Native("expected a Channel receiver".into()));
    }
    let id = handle & 0xFFFF_FFFF;
    wbc_channel_table()
        .lock()
        .expect("channel table poisoned")
        .get(&id)
        .cloned()
        .ok_or_else(|| VmError::Native("unknown channel handle".into()))
}

fn field_channel_error()->VmError{VmError::Native("E_CHANNEL_FIELD_IDENTITY: expected live exact typed Channel field resource in the pinned image".into())}
fn check_field_channel_namespace(channel:&WbcChannel,symbols:Option<&LoadedSymbols>)->Result<(),VmError>{
    if let Some((namespace,_))=channel.field_identity.as_ref(){
        if symbols.is_none_or(|s|!Arc::ptr_eq(namespace,&s.nominal_namespace)){return Err(field_channel_error());}
    }
    Ok(())
}
fn exact_field_channel(value:BcValue,symbols:&LoadedSymbols,kind:super::channel_field::Kind)->Result<Pin,VmError>{
    let channel=wbc_channel_lookup(value).map_err(|_|field_channel_error())?;
    if channel.field_identity.as_ref().is_none_or(|(ns,actual)|*actual!=kind||!Arc::ptr_eq(ns,&symbols.nominal_namespace)){return Err(field_channel_error());}
    resource::borrow(value).ok_or_else(field_channel_error)
}
fn exact_channel_owner<'a>(handles:&'a HostHandleTable,symbols:&LoadedSymbols,object:u64,owner:TypeHandle)->Result<&'a Rc<crate::value::ObjectCell>,VmError>{
    let Some(HostValue::Obj(cell))=handles.resolve(object)else{return Err(field_channel_error())};
    if cell.wbc_nominal.as_ref().is_none_or(|(namespace,id)|*id!=owner.0||!Arc::ptr_eq(namespace,&symbols.nominal_namespace)){
        return Err(field_channel_error());
    }
    Ok(cell)
}

fn rc_option_global_error()->VmError{VmError::Native("E_RC_OPTION_GLOBAL: expected exact live root-local RcOption global custody".into())}
fn field_task_error()->VmError{VmError::Native("E_TASK_FIELD_IDENTITY: expected exact live ordinary Task field in pinned root/image".into())}
fn exact_task_field_owner<'a>(handles:&'a HostHandleTable,symbols:&LoadedSymbols,object:u64,owner:TypeHandle)->Result<&'a Rc<crate::value::ObjectCell>,VmError>{
    if super::bytecode::in_task()||super::bytecode::in_coroutine_worker(){return Err(field_task_error());}
    exact_channel_owner(handles,symbols,object,owner).map_err(|_|field_task_error())
}
fn exact_field_task(value:BcValue,handles:&HostHandleTable,symbols:&LoadedSymbols)->Result<Pin,VmError>{
    let root=handles.task_root.as_ref().ok_or_else(field_task_error)?;
    if !super::bytecode::task_field_provenance_matches(value,root,&symbols.nominal_namespace){return Err(field_task_error());}
    resource::borrow(value).ok_or_else(field_task_error)
}
fn wbc_channel_send_value(
    id: u32,
    args: &[BcValue],
    handles: &HostHandleTable,
) -> Result<WbcChannelValue, VmError> {
    let arg = args.get(1).copied().unwrap_or(BcValue::I64(0));
    Ok(match id {
        BUILTIN_CHANNEL_SEND_REF | BUILTIN_CHANNEL_TRY_SEND_REF => match arg {
            BcValue::Ref(0) => WbcChannelValue::Ref(0,None),
            BcValue::Ref(handle) => {
                let tag = (handle >> 32) as u32;
                if tag == 0xFFFF_FFFF || tag == 0xFFFF_FFFE || tag == 0xFFFF_FFFD {
                    let pin=resource::borrow(arg).ok_or_else(||VmError::Native("invalid process handle".into()))?;
                    WbcChannelValue::Ref(handle,Some(pin))
                } else {
                    match handles.resolve(handle) {
                        Some(HostValue::Str(text)) => WbcChannelValue::Str(text.to_string()),
                        Some(HostValue::Bytes(bytes)) => WbcChannelValue::Bytes(bytes.borrow().clone()),
                        Some(HostValue::Int(value)) => WbcChannelValue::I64(*value),
                        Some(HostValue::UInt(value)) => WbcChannelValue::UInt(*value),
                        Some(HostValue::Float(value)) => WbcChannelValue::F64(*value),
                        Some(HostValue::Bool(value)) => WbcChannelValue::Bool(*value),
                        Some(_) => WbcChannelValue::Ref(handle,None),
                        None => return Err(VmError::Native("invalid channel ref".into())),
                    }
                }
            }
            other => WbcChannelValue::I64(match other {
                BcValue::I32(v) => i64::from(v),
                BcValue::I64(v) => v,
                BcValue::Bool(v) => i64::from(v),
                _ => 0,
            }),
        },
        BUILTIN_CHANNEL_SEND_I32 | BUILTIN_CHANNEL_TRY_SEND_I32 => match arg {
            BcValue::I32(v) => WbcChannelValue::I32(v),
            BcValue::I64(v) => WbcChannelValue::I32(v as i32),
            _ => return Err(VmError::Native("channel send expects i32".into())),
        },
        BUILTIN_CHANNEL_SEND_I64 | BUILTIN_CHANNEL_TRY_SEND_I64 => match arg {
            BcValue::I64(v) => WbcChannelValue::I64(v),
            BcValue::I32(v) => WbcChannelValue::I64(i64::from(v)),
            _ => return Err(VmError::Native("channel send expects i64".into())),
        },
        BUILTIN_CHANNEL_SEND_F64 | BUILTIN_CHANNEL_TRY_SEND_F64 => match arg {
            BcValue::F64(v) => WbcChannelValue::F64(v),
            _ => return Err(VmError::Native("channel send expects f64".into())),
        },
        BUILTIN_CHANNEL_SEND_U32 | BUILTIN_CHANNEL_TRY_SEND_U32 => match arg {
            BcValue::I32(v) => WbcChannelValue::UInt(u64::from(v as u32)),
            BcValue::I64(v) => WbcChannelValue::UInt(u64::from(v as u32)),
            _ => return Err(VmError::Native("channel send expects u32".into())),
        },
        BUILTIN_CHANNEL_SEND_U64 | BUILTIN_CHANNEL_TRY_SEND_U64 => match arg {
            BcValue::I64(v) => WbcChannelValue::UInt(v as u64),
            BcValue::I32(v) => WbcChannelValue::UInt(u64::from(v as u32)),
            _ => return Err(VmError::Native("channel send expects u64".into())),
        },
        _ => match arg {
            BcValue::Bool(v) => WbcChannelValue::Bool(v),
            BcValue::I64(v) => WbcChannelValue::Bool(v != 0),
            BcValue::I32(v) => WbcChannelValue::Bool(v != 0),
            _ => return Err(VmError::Native("channel send expects bool".into())),
        },
    })
}

fn wbc_channel_send(
    channel: &Arc<WbcChannel>,
    value: WbcChannelValue,
    try_only: bool,
) -> Result<bool, VmError> {
    if channel.field_identity.as_ref().is_some_and(|(_,kind)|match kind{
        super::channel_field::Kind::I64=>!matches!(&value,WbcChannelValue::I64(_)),
        super::channel_field::Kind::String=>!matches!(&value,WbcChannelValue::Str(_)),
    }){return Err(field_channel_error());}
    let mut state = channel.state.lock().expect("channel poisoned");
    loop {
        if state.closed {
            if try_only {
                return Ok(false);
            }
            return Err(VmError::Native("channel is closed".into()));
        }
        if state.queue.len() < state.capacity {
            state.queue.push_back(value);
            channel.not_empty.notify_one();
            let wakes=channel.waiters.notify();drop(state);
            wbc_channel_bump();
            for lease in wakes{super::bytecode::notify_channel_waiter(&lease);}
            return Ok(true);
        }
        if try_only {
            return Ok(false);
        }
        if crate::hybrid::bytecode::wbc_current_task_cancelled() {
            return Err(VmError::Native("task cancelled".into()));
        }
        let (next, _) = channel
            .not_full
            .wait_timeout(state, std::time::Duration::from_millis(10))
            .expect("channel poisoned");
        state = next;
    }
}

fn wbc_channel_try_receive(channel: &Arc<WbcChannel>) -> Option<WbcChannelValue> {
    let mut state = channel.state.lock().expect("channel poisoned");
    let value = state.queue.pop_front();
    if value.is_some() {
        channel.not_full.notify_one();
    }
    value
}

fn wbc_channel_receive(channel: &Arc<WbcChannel>) -> Result<WbcChannelValue, VmError> {
    let mut state = channel.state.lock().expect("channel poisoned");
    loop {
        if let Some(value) = state.queue.pop_front() {
            channel.not_full.notify_one();
            return Ok(value);
        }
        if state.closed {
            return Err(VmError::Native("channel is empty or closed".into()));
        }
        if crate::hybrid::bytecode::wbc_current_task_cancelled() {
            return Err(VmError::Native("task cancelled".into()));
        }
        let (next, _) = channel
            .not_empty
            .wait_timeout(state, std::time::Duration::from_millis(10))
            .expect("channel poisoned");
        state = next;
    }
}

fn wbc_channel_close(channel: &Arc<WbcChannel>) {
    let mut state = channel.state.lock().expect("channel poisoned");
    state.closed = true;
    channel.not_empty.notify_all();
    channel.not_full.notify_all();
    let wakes=channel.waiters.notify();drop(state);
    wbc_channel_bump();
    for lease in wakes{super::bytecode::notify_channel_waiter(&lease);}
}

fn wbc_channel_select(left: &Arc<WbcChannel>, right: &Arc<WbcChannel>) -> Result<i32, VmError> {
    if !super::bytecode::wbc_can_select_pair() {
        return Ok(crate::ir::ChannelSelectPair::UNSUPPORTED_SCOPE as i32);
    }
    let ready = |state: &WbcChannelState| !state.queue.is_empty() || state.closed;
    loop {
        let observed = wbc_channel_version();
        if crate::hybrid::bytecode::wbc_current_task_cancelled() {
            return Err(VmError::Native("task cancelled".into()));
        }
        let index = if Arc::ptr_eq(left, right) {
            ready(&left.state.lock().expect("channel poisoned")).then_some(0)
        } else {
            // Observe both states at one instant; source order only breaks a tie.
            let left_first = (Arc::as_ptr(left) as usize) < (Arc::as_ptr(right) as usize);
            let (first, second) = if left_first { (left, right) } else { (right, left) };
            let first = first.state.lock().expect("channel poisoned");
            let second = second.state.lock().expect("channel poisoned");
            let (l, r) = if left_first { (&first, &second) } else { (&second, &first) };
            if ready(l) { Some(0) } else if ready(r) { Some(1) } else { None }
        };
        if crate::hybrid::bytecode::wbc_current_task_cancelled() {
            return Err(VmError::Native("task cancelled".into()));
        }
        if let Some(index) = index { return Ok(index); }
        // Sample before observing either channel so a publisher between scan
        // and park cannot be lost. Bounded wait also observes private cancel.
        wbc_channel_wait_wake(observed);
    }
}

fn wbc_channel_to_bc(
    id: u32,
    value: WbcChannelValue,
    handles: &mut HostHandleTable,
) -> Result<BcValue, VmError> {
    Ok(match id {
        BUILTIN_CHANNEL_RECEIVE_REF | BUILTIN_CHANNEL_RECEIVE_OR_REF => match value {
            WbcChannelValue::Ref(handle, pin) => {
                if let Some(pin)=pin {
                    if handles.owner_depth==0 { handles.process_roots.insert(handle,pin); }
                    else { resource::handoff(Some(pin)); }
                }
                BcValue::Ref(handle)
            },
            WbcChannelValue::Str(text) => BcValue::Ref(handles.insert(HostValue::str(text), TypeHandle(0))),
            WbcChannelValue::Bytes(bytes) => BcValue::Ref(handles.insert(HostValue::bytes(bytes), TypeHandle(0))),
            WbcChannelValue::I32(v) => BcValue::Ref(handles.insert(HostValue::Int(i64::from(v)), TypeHandle(0))),
            WbcChannelValue::I64(v) => BcValue::Ref(handles.insert(HostValue::Int(v), TypeHandle(0))),
            WbcChannelValue::UInt(v) => BcValue::Ref(handles.insert(HostValue::UInt(v), TypeHandle(0))),
            WbcChannelValue::F64(v) => BcValue::Ref(handles.insert(HostValue::Float(v), TypeHandle(0))),
            WbcChannelValue::Bool(v) => BcValue::Ref(handles.insert(HostValue::Bool(v), TypeHandle(0))),
        },
        BUILTIN_CHANNEL_RECEIVE_I32 | BUILTIN_CHANNEL_RECEIVE_OR_I32 => match value {
            WbcChannelValue::I32(v) => BcValue::I32(v),
            WbcChannelValue::I64(v) => BcValue::I32(v as i32),
            WbcChannelValue::UInt(v) => BcValue::I32(v as i32),
            _ => return Err(VmError::Native("channel element is not i32".into())),
        },
        BUILTIN_CHANNEL_RECEIVE_I64 | BUILTIN_CHANNEL_RECEIVE_OR_I64 => match value {
            WbcChannelValue::I64(v) => BcValue::I64(v),
            WbcChannelValue::I32(v) => BcValue::I64(i64::from(v)),
            WbcChannelValue::UInt(v) => BcValue::I64(v as i64),
            _ => return Err(VmError::Native("channel element is not i64".into())),
        },
        BUILTIN_CHANNEL_RECEIVE_F64 | BUILTIN_CHANNEL_RECEIVE_OR_F64 => match value {
            WbcChannelValue::F64(v) => BcValue::F64(v),
            _ => return Err(VmError::Native("channel element is not f64".into())),
        },
        _ => match value {
            WbcChannelValue::Bool(v) => BcValue::I64(i64::from(v)),
            WbcChannelValue::I64(v) => BcValue::I64(i64::from(v != 0)),
            WbcChannelValue::I32(v) => BcValue::I64(i64::from(v != 0)),
            _ => return Err(VmError::Native("channel element is not bool".into())),
        },
    })
}

fn check_memview(view: &crate::value::MemView) -> Result<(), VmError> {
    if crate::value::bytes_generation(&view.data) != view.generation {
        return Err(VmError::Native(
            "memview window no longer covers backing storage (backing changed)".into(),
        ));
    }
    let data = view.data.borrow();
    let end = view
        .offset
        .checked_add(view.len)
        .ok_or_else(|| VmError::Native("memview window overflow".into()))?;
    if end > data.len() {
        return Err(VmError::Native(format!(
            "memview window {}..{} no longer covers backing length {}",
            view.offset,
            end,
            data.len()
        )));
    }
    Ok(())
}

/// WBC 值 → 主 VM 值；引用句柄回查句柄表，失效句柄映射为空引用。
pub fn bc_to_host(value: BcValue, handles: &HostHandleTable) -> HostValue {
    match value {
        BcValue::I32(i) => HostValue::Int(i as i64),
        BcValue::I64(i) => HostValue::Int(i),
        BcValue::F64(f) => HostValue::Float(f),
        BcValue::Bool(b) => HostValue::Bool(b),
        BcValue::Ref(0) => HostValue::Void,
        BcValue::Ref(h) => handles.resolve(h).cloned().unwrap_or(HostValue::Void),
    }
}

fn any_int_cast_target(tag: i32) -> Option<crate::types::Type> {
    use crate::types::{IntTy, Type, UIntTy};
    Some(match tag {
        ANY_CAST_INT_TAG_I8 => Type::Int(IntTy::I8),
        ANY_CAST_INT_TAG_I16 => Type::Int(IntTy::I16),
        ANY_CAST_INT_TAG_I32 => Type::Int(IntTy::I32),
        ANY_CAST_INT_TAG_I64 => Type::Int(IntTy::I64),
        ANY_CAST_INT_TAG_U8 => Type::UInt(UIntTy::U8),
        ANY_CAST_INT_TAG_U16 => Type::UInt(UIntTy::U16),
        ANY_CAST_INT_TAG_U32 => Type::UInt(UIntTy::U32),
        ANY_CAST_INT_TAG_U64 => Type::UInt(UIntTy::U64),
        _ => return None,
    })
}

fn any_float_cast_target(tag: i32) -> Option<crate::types::Type> {
    use crate::types::{FloatTy, Type};
    Some(match tag {
        ANY_CAST_FLOAT_TAG_F32 => Type::Float(FloatTy::F32),
        ANY_CAST_FLOAT_TAG_F64 => Type::Float(FloatTy::F64),
        _ => return None,
    })
}

fn wbc_mock_call(
    name: &str,
    args: &[BcValue],
    handles: &mut HostHandleTable,
) -> Result<HostValue, VmError> {
    let key = |i: usize| -> Result<String, VmError> {
        match args.get(i) {
            Some(BcValue::Ref(h)) => match handles.resolve(*h) {
                Some(HostValue::Str(text)) => Ok(text.to_string()),
                _ => Err(VmError::Native("WBC mock key expects a string".into())),
            },
            _ => Err(VmError::Native("WBC mock key expects a string".into())),
        }
    };
    match name {
        "Mock.Set" => {
            let k = key(1)?;
            let value = bc_to_host(args.get(2).copied().unwrap_or(BcValue::Ref(0)), handles);
            handles.mocks.insert(k, value);
            Ok(HostValue::Void)
        }
        "Mock.SetBool" => {
            let k = key(1)?;
            let value = match args.get(2) {
                Some(BcValue::Bool(value)) => *value,
                Some(BcValue::I64(0)) => false,
                Some(BcValue::I64(1)) => true,
                _ => return Err(VmError::Native("WBC Mock.SetBool expects a canonical bool carrier".into())),
            };
            handles.mocks.insert(k, HostValue::Bool(value));
            Ok(HostValue::Void)
        }
        "Mock.GetBool" => {
            let k = key(1)?;
            match handles.mocks.get(&k) {
                Some(HostValue::Bool(value)) => Ok(HostValue::Bool(*value)),
                Some(_) => Err(VmError::Native(format!("mock value `{k}` is not a bool"))),
                None => Err(VmError::Native(format!("mock value `{k}` is not registered"))),
            }
        }
        "Mock.Get" => {
            let k = key(1)?;
            match handles.mocks.get(&k) {
                Some(HostValue::Str(text)) => Ok(HostValue::Str(text.clone())),
                Some(_) => Err(VmError::Native(format!("mock value `{k}` is not a string"))),
                None => Err(VmError::Native(format!("mock value `{k}` is not registered"))),
            }
        }
        "Mock.GetI64" => {
            let k = key(1)?;
            match handles.mocks.get(&k) {
                Some(HostValue::Int(value)) => Ok(HostValue::Int(*value)),
                Some(_) => Err(VmError::Native(format!("mock value `{k}` is not an integer"))),
                None => Err(VmError::Native(format!("mock value `{k}` is not registered"))),
            }
        }
        "Mock.Has" => Ok(HostValue::Bool(handles.mocks.contains_key(&key(1)?))),
        "Mock.Clear" => {
            handles.mocks.clear();
            Ok(HostValue::Void)
        }
        other => Err(VmError::Native(format!("WBC mock builtin `{other}` is not supported"))),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn wbc_host_call_values(
    op: &str,
    grants: &crate::builtins::FsGrants,
    args: &[HostValue],
    cli_args: Option<&[String]>,
    net: Option<&Arc<Mutex<crate::net::NetRegistry>>>,
) -> Result<HostValue, VmError> {
    if op.starts_with("Sys.") {
        let mut host_args = args.to_vec();
        if op == "Sys.FsStat" {
            if let Some(HostValue::Int(value)) = host_args.get(1).cloned() {
                host_args[1] = HostValue::Bool(value != 0);
            }
        }
        return crate::builtins::sys_host_call_values(
            op,
            &host_args,
            grants,
            cli_args,
        )
        .map_err(|error| VmError::Native(error.message));
    }
    if op.starts_with("Net.") || op.starts_with("Websocket") {
        let Some(net) = net else {
            return Err(VmError::Native("WBC network registry is not installed".into()));
        };
        if crate::hybrid::bytecode::in_coroutine_worker(){return Err(VmError::Native("E_TCP_AWAIT: legacy network dispatch cannot enter cooperative worker".into()));}
        let mut registry=net.lock().map_err(|_|VmError::Native("WBC network registry lock poisoned".into()))?;
        // Bool registers use the WBC integer lane; recover this exact checked
        // parameter before dispatch, not arbitrary integer-to-bool coercions.
        let mut normalized;
        let args = if matches!(op, "Net.TcpSetNonblocking" | "Net.UdpSetNonblocking") {
            normalized = args.to_vec();
            if let Some(HostValue::Int(v @ (0 | 1))) = normalized.get(1) {
                normalized[1] = HostValue::Bool(*v != 0);
            }
            normalized.as_slice()
        } else { args };
        return crate::builtins::net_call_registry(&mut registry, op, args, 0, Default::default())
            .map_err(|error| VmError::Native(error.message));
    }
    let text = |i: usize| -> Result<&str, VmError> {
        match args.get(i) {
            Some(HostValue::Str(value)) => Ok(value),
            _ => Err(VmError::Native(format!(
                "WBC {op} arg {i}: expected string"
            ))),
        }
    };
    let integer = |i: usize| -> Result<i64, VmError> {
        match args.get(i) {
            Some(HostValue::Int(value)) => Ok(*value),
            _ => Err(VmError::Native(format!(
                "WBC {op} arg {i}: expected integer"
            ))),
        }
    };
    match op {
        "Http.Method" => Ok(HostValue::Str(crate::builtins::http_request_method(text(0)?).into())),
        "Http.Path" => Ok(HostValue::Str(crate::builtins::http_request_path(text(0)?).into())),
        "Http.Query" => Ok(HostValue::Str(crate::builtins::http_request_query(text(0)?).into())),
        "Http.Header" => Ok(HostValue::Str(
            crate::builtins::http_request_header(text(0)?, text(1)?).into(),
        )),
        "Http.Response" => Ok(HostValue::Str(
            crate::builtins::http_response_text(integer(0)?, text(1)?, text(2)?).into(),
        )),
        "Http.Get" | "Http.Post" => crate::builtins::http_get_or_post_values(
            op,
            args,
            0,
            Default::default(),
        )
        .map_err(|error| VmError::Native(error.message)),
        other => Err(VmError::Native(format!(
            "WBC host builtin `{other}` is not supported"
        ))),
    }
}

fn wbc_ownership_call(
    name: &str,
    args: &[BcValue],
    handles: &mut HostHandleTable,
) -> Result<HostValue, VmError> {
    use crate::value::{ArenaBox, ArenaRefInner, Shared};
    let host = |i: usize| -> HostValue {
        bc_to_host(args.get(i).copied().unwrap_or(BcValue::Ref(0)), handles)
    };
    let err = |message: &str| VmError::Native(message.to_string());
    match name {
        "Rc.New" => {
            let cell=Rc::new(RefCell::new(host(1)));
            // A bounded proof registry is separate from ordinary Rc semantics.
            // Unrecorded cells remain usable, but cannot suspend as local roots.
            if super::bytecode::in_coroutine_worker()&&handles.affine_rc.len()<affine_frame::MAX_RC_IDENTITIES{
                let key=Rc::as_ptr(&cell) as usize;
                handles.affine_rc.insert(key,Rc::downgrade(&cell));
            }
            return Ok(HostValue::Rc(cell));
        },
        "Arc.New" => {
            let shared = Shared::from_value(&host(1)).map_err(VmError::Native)?;
            return Ok(HostValue::Arc(Arc::new(Mutex::new(shared))));
        }
        "Weak.New" => return Ok(HostValue::WeakRc(std::rc::Weak::new())),
        "Arena.Begin" => {
            let arena = ArenaBox {
                slots: RefCell::new(Vec::new()),
                alive: std::cell::Cell::new(true),
            };
            return Ok(HostValue::Arena(Rc::new(RefCell::new(arena))));
        }
        _ => {}
    }
    match host(1) {
        HostValue::Rc(inner) => match name {
            "Clone" => Ok(HostValue::Rc(Rc::clone(&inner))),
            "Get" => Ok(inner.borrow().clone()),
            "StrongCount" => Ok(HostValue::Int(Rc::strong_count(&inner) as i64)),
            "Downgrade" => Ok(HostValue::WeakRc(Rc::downgrade(&inner))),
            other => Err(err(&format!("`rc` has no method `{other}`"))),
        },
        HostValue::WeakRc(weak) => match name {
            "Upgrade" => Ok(HostValue::LocalRcOption(match weak.upgrade() {
                Some(strong) => LocalRcOption::Local(strong),
                None => LocalRcOption::None,
            })),
            "StrongCount" => Ok(HostValue::Int(weak.strong_count() as i64)),
            other => Err(err(&format!("`weak` has no method `{other}`"))),
        },
        owner @ (HostValue::Arc(_) | HostValue::RcFromArc(_)) => {
            let (HostValue::Arc(inner) | HostValue::RcFromArc(inner)) = &owner else {
                unreachable!("only shared backing reaches this arm");
            };
            match name {
                "Clone" => Ok(owner),
                "Get" => Ok(inner.lock().expect("arc poisoned").clone().into_value()),
                "StrongCount" => Ok(HostValue::Int(Arc::strong_count(inner) as i64)),
                "Downgrade" => Ok(HostValue::WeakArc(Arc::downgrade(inner))),
                other => Err(err(&format!("`arc` has no method `{other}`"))),
            }
        }
        HostValue::WeakArc(weak) => match name {
            "Upgrade" => Ok(HostValue::LocalRcOption(match weak.upgrade() {
                Some(strong) => LocalRcOption::Shared(strong),
                None => LocalRcOption::None,
            })),
            "StrongCount" => Ok(HostValue::Int(weak.strong_count() as i64)),
            other => Err(err(&format!("`weak` has no method `{other}`"))),
        },
        HostValue::Arena(arena) => match name {
            "Alloc" => {
                if !arena.borrow().alive.get() {
                    return Err(err("arena slot released: `end()` already ran on this arena"));
                }
                let value = host(2);
                let index = {
                    let arena_ref = arena.borrow();
                    let mut slots = arena_ref.slots.borrow_mut();
                    let index = slots.len();
                    slots.push(value);
                    index
                };
                Ok(HostValue::ArenaRef(Rc::new(ArenaRefInner {
                    arena: Rc::downgrade(&arena),
                    index,
                })))
            }
            "End" => {
                ArenaBox::end(&arena);
                Ok(HostValue::Void)
            }
            "Len" => Ok(HostValue::Int(arena.borrow().slots.borrow().len() as i64)),
            other => Err(err(&format!("`arena` has no method `{other}`"))),
        },
        HostValue::ArenaRef(reference) => match name {
            "Get" => {
                let Some(strong) = reference.arena.upgrade() else {
                    return Err(err("arena reference expired: arena was dropped"));
                };
                let boxed = strong.borrow();
                if !boxed.alive.get() {
                    return Err(err("arena reference released: `end()` already ran on this arena"));
                }
                let slots = boxed.slots.borrow();
                slots
                    .get(reference.index)
                    .cloned()
                    .ok_or_else(|| err("arena reference index out of bounds"))
            }
            other => Err(err(&format!("`arenaref` has no method `{other}`"))),
        },
        other => Err(err(&format!("`{}` has no ownership method `{name}`", other.type_name()))),
    }
}

// ------------------------- 已加载库 -------------------------

/// 一个装载完成、可直接分发调用的 WANGWBC1 / `wanglib/1` 库。
#[derive(Debug, Clone)]
pub struct LoadedLib {
    target: ArchiveTarget,
    image: WangImage,
    // Installation-local generation; the authenticated wire metadata remains
    // immutable. Ordinary builds may all declare wire generation 1.
    runtime_generation:u32,
    code: CodeUnit,
    stackmaps: Vec<StackMap>,
    source: Option<String>,
    symbols: LoadedSymbols,
    /// 可选全语言程序段（模块/类型/函数/导入/异常/async/调试）。
    program: Option<crate::hybrid::program::WbcProgram>,
    /// 全局变量元数据（来自程序段）。
    globals: Vec<GlobalEntry>,
    /// 全局初始化方法句柄。
    global_init: Option<MethodHandle>,
    /// 显式 @WangSchema/@WangRecord 持久身份（来自 section 13；无 stable_id 时为空）。
    schema_identities: Vec<crate::hybrid::container::WbcSchemaIdentity>,
    /// 与持久 schema 字段对应的已解析默认值（来自可选 section 14）。
    schema_defaults: Vec<crate::hybrid::container::WbcSchemaDefaultEntry>,
    hot_graph_globals:Vec<crate::hybrid::container::HotGraphGlobalEntry>,
    schema_type_map:Option<crate::hybrid::container::SchemaTypeMap>,
    collection_graph:bool,
    /// 可选首发包 native slab（热更准入拒绝携带 slab 的包）。
    native_slab: Option<NativeSlab>,
    /// 方法级 native/WBC 回退表。
    fallback: MethodFallbackTable,
    /// 导出名 → (句柄, 导出种类)。
    exports: HashMap<String, (MethodHandle, ExportKind)>,
}

/// 加载期栈图验证：每个实际 safepoint（跨边界调用/抛出/任务启动）以及
/// 异常处理器入口/清理 PC 都必须有精确栈图，且只能出现这些 PC；每个
/// safepoint 必须落在有效指令边界、帧宽等于方法寄存器数，且 Ref 槽与类型格一致。
fn validate_stackmaps(
    lib: &Lib2Image,
    ctx: &crate::hybrid::bytecode::VerifyContext<'_>,
) -> Result<(), VmModuleError> {
    let bad = |detail: String| VmModuleError::BadImage(format!("stackmap: {detail}"));
    for (index, (mc, map)) in lib.code.methods.iter().zip(lib.stackmaps.iter()).enumerate() {
        if map.version != STACKMAP_VERSION {
            return Err(bad(format!("method {index} has version {}", map.version)));
        }
        map.validate().map_err(|e| bad(format!("method {index}: {e}")))?;
        let mut required = std::collections::BTreeSet::new();
        for (pc, instruction) in mc.code.iter().enumerate() {
            if instruction.op.is_safepoint() {
                required.insert(pc as u32);
            }
        }
        for handler in &mc.handlers {
            if handler.catch_type != u32::MAX
                && !lib.image.types.iter().any(|t| t.id.0 == handler.catch_type)
            {
                return Err(bad(format!(
                    "method {index} exception catch type {} is not in the image",
                    handler.catch_type
                )));
            }
            required.insert(handler.handler_pc);
            if handler.cleanup_pc != u32::MAX {
                required.insert(handler.cleanup_pc);
            }
        }
        let mut present = std::collections::BTreeSet::new();
        for sp in &map.safepoints {
            if !present.insert(sp.pc) {
                return Err(bad(format!(
                    "method {index} duplicate safepoint pc {}",
                    sp.pc
                )));
            }
            if !required.contains(&sp.pc) {
                return Err(bad(format!(
                    "method {index} stackmap names non-safepoint pc {}",
                    sp.pc
                )));
            }
        }
        if let Some(missing) = required.iter().find(|pc| !present.contains(pc)) {
            return Err(bad(format!(
                "method {index} missing required safepoint pc {missing}"
            )));
        }
        if map.safepoints.is_empty() {
            continue;
        }
        let types = crate::hybrid::bytecode::verify_method_types(&lib.code.methods, index, mc, ctx)
            .map_err(|e| bad(format!("method {index} type lattice failed: {e}")))?;
        for sp in &map.safepoints {
            let pc = sp.pc as usize;
            if pc >= mc.code.len() {
                return Err(bad(format!(
                    "method {index} safepoint pc {} out of {} instructions",
                    sp.pc,
                    mc.code.len()
                )));
            }
            if sp.slots.len() != mc.num_regs as usize {
                return Err(bad(format!(
                    "method {index} safepoint pc {} has {} slots, expected {}",
                    sp.pc,
                    sp.slots.len(),
                    mc.num_regs
                )));
            }
            let state = types[pc]
                .as_ref()
                .ok_or_else(|| bad(format!("method {index} safepoint pc {pc} unreachable")))?;
            for (reg, (slot, ty)) in sp.slots.iter().zip(state.iter()).enumerate() {
                let expect_ref = *ty == Some(RegType::Ref);
                if slot.is_ref() != expect_ref {
                    return Err(bad(format!(
                        "method {index} safepoint pc {} reg {} slot {:?} conflicts with type {:?}",
                        sp.pc, reg, slot, ty
                    )));
                }
                if matches!(slot, SlotKind::Dead) && ty.is_some() {
                    return Err(bad(format!(
                        "method {index} safepoint pc {} reg {} live {:?} marked Dead",
                        sp.pc, reg, ty
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Validate WBC program exception and async resume tables against the actual
/// method bytecode lengths/registers/image type handles before installation.
fn validate_program_tables(lib: &Lib2Image) -> Result<(), VmModuleError> {
    let Some(program) = &lib.program else {
        return Ok(());
    };
    let bad = |detail: String| VmModuleError::BadImage(format!("program: {detail}"));
    for entry in &program.functions {
        if entry.exception_table != u32::MAX
            && entry.exception_table as usize >= program.exceptions.len()
        {
            return Err(bad(format!(
                "function {} exception table {} out of {}",
                entry.id, entry.exception_table, program.exceptions.len()
            )));
        }
    }
    let method_for = |function: u32| -> Result<&crate::hybrid::bytecode::MethodCode, VmModuleError> {
        let entry = program
            .functions
            .get(function as usize)
            .ok_or_else(|| bad(format!("unknown function {function}")))?;
        if entry.id != function {
            return Err(bad(format!(
                "function table index {function} carries id {}",
                entry.id
            )));
        }
        if entry.exception_table != u32::MAX
            && entry.exception_table as usize >= program.exceptions.len()
        {
            return Err(bad(format!(
                "function {function} exception table {} out of {}",
                entry.exception_table,
                program.exceptions.len()
            )));
        }
        if entry.code_index == u32::MAX {
            return Err(bad(format!("function {function} has no code for table entry")));
        }
        lib.code
            .methods
            .get(entry.code_index as usize)
            .ok_or_else(|| bad(format!(
                "function {function} code index {} out of {}",
                entry.code_index,
                lib.code.methods.len()
            )))
    };
    for entry in &program.functions {
        if entry.code_index != u32::MAX {
            let mc = lib
                .code
                .methods
                .get(entry.code_index as usize)
                .ok_or_else(|| bad(format!(
                    "function {} code index {} out of {}",
                    entry.id, entry.code_index, lib.code.methods.len()
                )))?;
            if entry.num_regs as usize != mc.num_regs as usize {
                return Err(bad(format!(
                    "function {} registers {} != code frame {}",
                    entry.id, entry.num_regs, mc.num_regs
                )));
            }
            if entry.param_regs.iter().any(|&reg| reg as usize >= mc.num_regs as usize) {
                return Err(bad(format!(
                    "function {} parameter register outside frame {}",
                    entry.id, mc.num_regs
                )));
            }
        }
        if entry.exception_table != u32::MAX {
            let table = &program.exceptions[entry.exception_table as usize];
            if table.function != entry.id {
                return Err(bad(format!(
                    "function {} exception table belongs to function {}",
                    entry.id, table.function
                )));
            }
        }
    }
    for table in &program.exceptions {
        let mc = method_for(table.function)?;
        let len = mc.code.len();
        for h in &table.handlers {
            if h.try_start as usize >= len
                || h.try_end as usize > len
                || h.try_start >= h.try_end
                || h.handler_pc as usize >= len
                || (h.cleanup_pc != u32::MAX && h.cleanup_pc as usize >= len)
            {
                return Err(bad(format!(
                    "function {} exception handler pc {} outside {len} instructions",
                    table.function, h.handler_pc
                )));
            }
            if h.catch_type != u32::MAX
                && !lib.image.types.iter().any(|t| t.id.0 == h.catch_type)
            {
                return Err(bad(format!(
                    "function {} exception catch type {} is not in the image",
                    table.function, h.catch_type
                )));
            }
        }
    }
    for resume in &program.resumes {
        let mc = method_for(resume.function)?;
        if resume.await_pc as usize >= mc.code.len() {
            return Err(bad(format!(
                "function {} resume await pc {} outside {} instructions",
                resume.function,
                resume.await_pc,
                mc.code.len()
            )));
        }
        if resume.result_slot != u8::MAX && resume.result_slot as usize >= mc.num_regs as usize {
            return Err(bad(format!(
                "function {} resume result reg {} outside frame {}",
                resume.function, resume.result_slot, mc.num_regs
            )));
        }
        if resume
            .live_slots
            .iter()
            .any(|slot| *slot as usize >= mc.num_regs as usize)
        {
            return Err(bad(format!(
                "function {} resume live slot outside frame {}",
                resume.function, mc.num_regs
            )));
        }
        let mut live = std::collections::HashSet::new();
        if resume.live_slots.iter().any(|slot| !live.insert(*slot)) {
            return Err(bad(format!(
                "function {} resume repeats a live slot",
                resume.function
            )));
        }
    }
    for import in &program.imports {
        if import.target != u32::MAX
            && lib.image.method_by_handle(crate::hybrid::abi::MethodHandle(import.target)).is_none()
        {
            return Err(bad(format!(
                "import {} target method {} is not in the image",
                import.index, import.target
            )));
        }
    }
    Ok(())
}

impl LoadedLib {
    /// 解码并校验字节流。
    pub fn decode(bytes: &[u8]) -> Result<Self, VmModuleError> {
        let lib = Lib2Image::decode(bytes)?;
        Self::from_image(lib)
    }

    pub fn from_image(lib: Lib2Image) -> Result<Self, VmModuleError> {
        lib.validate_canonical_authority().map_err(VmModuleError::Load)?;
        lib.validate_schema_type_map().map_err(VmModuleError::Load)?;
        lib.validate_delegate_abi().map_err(VmModuleError::Load)?;
        crate::hybrid::container::private_field_map::section(&lib.image,lib.program.as_ref()).map_err(VmModuleError::Load)?;
        super::embed_fields::section(&lib.image,lib.program.as_ref()).map_err(VmModuleError::Load)?;
        super::embed_call::section(&lib.image,lib.program.as_ref()).map_err(VmModuleError::Load)?;
        super::nominal_bound_abi::section(&lib.image,lib.program.as_ref()).map_err(|e|VmModuleError::Load(e.into()))?;
        // 导出表自洽：方法导出必须能在方法表中解析。
        let mut exports = HashMap::new();
        for e in &lib.image.exports {
            let handle = MethodHandle(e.handle);
            if e.kind == ExportKind::Method {
                let Some(method) = lib.image.method_by_handle(handle) else {
                    return Err(VmModuleError::BadImage(format!(
                        "export `{}` points to missing method {}",
                        e.name, e.handle
                    )));
                };
                if method.flags.contains(crate::hybrid::image::MethodFlags::SOURCE_ONLY) {
                    return Err(VmModuleError::SourceOnlyMethod(handle));
                }
            }
            exports.insert(e.name.clone(), (handle, e.kind));
        }
        // 代码下标自洽：有 code 引用的方法必须落在代码单元范围内。
        for m in &lib.image.methods {
            if let Some(code) = m.code {
                if code.method as usize >= lib.code.methods.len() {
                    return Err(VmModuleError::BadImage(format!(
                        "method {} references code index {} out of {} methods",
                        m.handle.0,
                        code.method,
                        lib.code.methods.len()
                    )));
                }
                if m.has_delegate_abi()||m.has_scoped_callable_abi()||m.has_private_wide_pod_abi()||m.has_private_nominal_bound()||m.has_nested_sum_abi()||m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK){
                    let sig=MethodSig::new(m.abi.params.iter().copied().map(abi_type_to_reg).collect(),abi_type_to_reg(m.abi.ret));
                    if lib.code.methods[code.method as usize].sig!=sig{return Err(VmModuleError::BadImage("E_DELEGATE_ABI: method code signature does not match exact typed boundary".into()));}
                }
            }
        }
        // 程序段若存在，必须与镜像方法表一一对应；WBC 执行下标以镜像 `code` 为准。
        if let Some(program) = &lib.program {
            if program.functions.len() != lib.image.methods.len() {
                return Err(VmModuleError::BadImage(format!(
                    "program has {} functions but image has {} methods",
                    program.functions.len(),
                    lib.image.methods.len()
                )));
            }
            for m in &lib.image.methods {
                let f = program
                    .functions
                    .get(m.handle.0 as usize)
                    .ok_or_else(|| {
                        VmModuleError::BadImage(format!(
                            "program has no function entry for method {}",
                            m.handle.0
                        ))
                    })?;
                if f.id != m.handle.0 {
                    return Err(VmModuleError::BadImage(format!(
                        "program function {} does not match method {}",
                        f.id, m.handle.0
                    )));
                }
                let expected = m.code.map(|c| c.method).unwrap_or(u32::MAX);
                if f.code_index != expected {
                    return Err(VmModuleError::BadImage(format!(
                        "program function {} code index {} != image code {}",
                        f.id, f.code_index, expected
                    )));
                }
            }
        }
        for method in &lib.code.methods{for ins in &method.code{if ins.op==crate::hybrid::bytecode::Op::MakeDelegate&&delegate_definition(&lib.image,lib.program.as_ref(),MethodHandle(ins.imm)).is_none(){return Err(VmModuleError::BadImage("E_DELEGATE_TARGET: invalid typed delegate creation target".into()));}}}
        for method in &lib.code.methods{for ins in &method.code{
            if ins.op==crate::hybrid::bytecode::Op::MakeScopedCallable&&scoped_callable_definition(&lib.image,lib.program.as_ref(),MethodHandle(ins.imm)).is_none(){
                return Err(VmModuleError::BadImage("E_SCOPED_CALLABLE_TARGET: invalid private capture thunk".into()));
            }
        }}
        let virtual_plan=super::virtual_abi::plan(&lib.image,lib.program.as_ref(),&lib.code).map_err(VmModuleError::Load)?;
        let mut symbols=LoadedSymbols::from_image(&lib.image);
        let task_fields=super::task_field::plan(&lib.image,lib.program.as_ref(),&lib.code).map_err(VmModuleError::Load)?;
        if task_fields.marker.is_some()&&lib.native_slab.is_some(){return Err(VmModuleError::Run(field_task_error()));}
        symbols.task_field_slots=task_fields.fields;symbols.task_field_sites=task_fields.sites;
        let rc_lists=super::local_rc_list::plan(&lib.image,lib.program.as_ref(),&lib.code).map_err(VmModuleError::Load)?;
        if rc_lists.marker.is_some()&&lib.native_slab.is_some(){return Err(VmModuleError::Run(local_rc_list_error()));}
        symbols.local_rc_list_sites=rc_lists.sites;
        let rc_global=super::rc_option_global::plan(&lib.image,lib.program.as_ref(),&lib.code).map_err(VmModuleError::Load)?;
        if rc_global.marker.is_some()&&lib.native_slab.is_some(){return Err(VmModuleError::Run(rc_option_global_error()));}
        symbols.rc_option_global_slots=rc_global.slots;
        symbols.rc_option_global_init_sites=rc_global.init_sites;
        symbols.rc_option_global_set_sites=rc_global.set_sites;
        symbols.using_resource_enabled=lib.validate_using_resources().map_err(VmModuleError::Load)?;
        symbols.packed_wbc_enabled=lib.validate_packed_wbc().map_err(VmModuleError::Load)?;
        symbols.task_list_enabled=lib.validate_task_lists().map_err(VmModuleError::Load)?;
        symbols.task_completion_enabled=lib.validate_task_completions().map_err(VmModuleError::Load)?;
        symbols.scalar_sum_owners_enabled=lib.validate_scalar_sum_owners().map_err(VmModuleError::Load)?;
        symbols.class_owner=lib.validate_class_owners().map_err(VmModuleError::Load)?;
        symbols.shared_class_owner=lib.validate_shared_class_owners().map_err(VmModuleError::Load)?;
        symbols.scalar_spills=lib.validate_scalar_spills().map_err(VmModuleError::Load)?;
        symbols.virtual_plan=virtual_plan;
        // Reject malformed bytecode before any install/activation. Previously
        // verification only ran on the first call, so a bad candidate could
        // publish method slots before failing.
        let verify = VerifyContext {
            natives: &symbols.natives,
            fields: &symbols.fields,
        };
        crate::hybrid::bytecode::verify_unit(&lib.code.methods, &verify)?;
        validate_stackmaps(&lib, &verify)?;
        validate_program_tables(&lib)?;
        let globals = lib
            .program
            .as_ref()
            .map(|p| p.globals.clone())
            .unwrap_or_default();
        let global_init = lib
            .program
            .as_ref()
            .filter(|p| p.global_init != u32::MAX)
            .map(|p| MethodHandle(p.global_init));
        let mut slab_by_handle: HashMap<MethodHandle, u32> = HashMap::new();
        if let Some(slab) = &lib.native_slab {
            for (index, entry) in slab.methods.iter().enumerate() {
                slab_by_handle.insert(entry.method, index as u32);
            }
        }
        let mut entries = Vec::new();
        for m in &lib.image.methods {
            let native = slab_by_handle.remove(&m.handle);
            let wbc = m
                .code
                .map(|c| WbcFallback::Local(c.method))
                .unwrap_or(WbcFallback::None);
            if native.is_some() || !matches!(wbc, WbcFallback::None) {
                entries.push(FallbackEntry { method: m.handle, native, wbc });
            }
        }
        if !slab_by_handle.is_empty() {
            return Err(VmModuleError::BadImage(format!(
                "native slab references method(s) absent from image: {:?}",
                slab_by_handle.keys().map(|h| h.0).collect::<Vec<_>>()
            )));
        }
        let fallback = MethodFallbackTable { entries };
        let mode = if lib.native_slab.is_some() {
            ExecutionMode::Hybrid
        } else {
            ExecutionMode::Wbc
        };
        fallback
            .validate(mode, lib.native_slab.as_ref())
            .map_err(VmModuleError::Slab)?;
        let schema_identities = lib.schema_identities.clone();
        let schema_defaults = lib.schema_defaults.clone();
        let collection_graph=crate::hybrid::container::collection_graph_fields(&lib.schema_identities)||!lib.hot_graph_globals.is_empty();
        let hot_graph_globals=lib.hot_graph_globals.clone();
        let schema_type_map=lib.schema_type_map.clone();
        let runtime_generation=lib.image.generation;
        Ok(Self {
            target: lib.target,
            image: lib.image,
            runtime_generation,
            code: lib.code,
            stackmaps: lib.stackmaps,
            source: lib.source,
            symbols,
            program: lib.program,
            globals,
            global_init,
            schema_identities,
            schema_defaults,
            hot_graph_globals,
            schema_type_map,
            collection_graph,
            native_slab: lib.native_slab,
            fallback,
            exports,
        })
    }

    pub fn program(&self) -> Option<&crate::hybrid::program::WbcProgram> {
        self.program.as_ref()
    }

    pub fn globals(&self) -> &[GlobalEntry] {
        &self.globals
    }

    pub fn schema_identities(&self) -> &[crate::hybrid::container::WbcSchemaIdentity] {
        &self.schema_identities
    }

    pub fn schema_defaults(&self) -> &[crate::hybrid::container::WbcSchemaDefaultEntry] {
        &self.schema_defaults
    }

    pub(crate) fn graph_global(&self,slot:u32)->Option<&str>{
        self.hot_graph_globals.binary_search_by_key(&slot,|root|root.slot).ok()
            .and_then(|index|self.hot_graph_globals.get(index)).map(|root|root.ty.as_str())
    }

    pub fn global_init(&self) -> Option<MethodHandle> {
        self.global_init
    }

    pub fn native_slab(&self) -> Option<&NativeSlab> {
        self.native_slab.as_ref()
    }

    pub fn fallback_table(&self) -> &MethodFallbackTable {
        &self.fallback
    }

    pub fn image(&self) -> &WangImage {
        &self.image
    }

    pub(crate) fn embedding_class_writes(&self)->Arc<super::embed_fields::WbcClassWrites>{
        Arc::new(super::embed_fields::WbcClassWrites::new(&self.image,self.symbols.nominal_namespace.clone()))
    }

    /// Stamp only record imports which already resolved their checked
    /// schema TypeHandle. Wire/stable-field ID ordering is independent of
    /// the object's exact declaration slot order.
    pub(crate) fn materialize_checked_record(&self,id:TypeHandle,values:Vec<(String,HostValue)>)->Result<HostValue,String>{
        let ty=self.image.types.iter().find(|ty|ty.id==id&&ty.kind==TypeKind::Class&&ty.generic_params==0)
            .ok_or("missing checked record class")?;
        if values.len()!=ty.fields.len(){return Err("record field count differs from checked class".into());}
        let mut fields=HashMap::with_capacity(values.len());
        for (name,value) in values{if fields.insert(name,value).is_some(){return Err("duplicate decoded record field".into());}}
        let declared=ty.fields.iter().map(|field|fields.remove(&field.name).map(|value|(field.name.clone(),value))
            .ok_or("missing checked record field")).collect::<Result<Vec<_>,_>>()?;
        if !fields.is_empty(){return Err("unexpected decoded record field".into());}
        let object=Obj{key:ty.name.clone(),name:crate::hybrid::container::schema_type_map::display(&ty.name).to_owned(),fields:declared};
        Ok(HostValue::wbc_obj(object,self.symbols.nominal_namespace.clone(),id.0))
    }

    pub fn code(&self) -> &CodeUnit {
        &self.code
    }

    pub fn target(&self) -> ArchiveTarget {
        self.target
    }

    pub fn stackmaps(&self) -> &[StackMap] {
        &self.stackmaps
    }

    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    pub fn generation(&self) -> u32 {
        self.runtime_generation
    }

    pub fn image_id(&self) -> u32 {
        self.image.image_id.0
    }

    pub fn symbols(&self) -> &LoadedSymbols {
        &self.symbols
    }

    pub fn export_names(&self) -> Vec<String> {
        self.exports.keys().cloned().collect()
    }

    fn program_function_by_name(&self, name: &str) -> Option<MethodHandle> {
        self.program
            .as_ref()?
            .functions
            .iter()
            .find(|f| f.name == name && f.code_index != u32::MAX)
            .map(|f| MethodHandle(f.id))
    }

    pub fn find_export(&self, name: &str) -> Option<(MethodHandle, ExportKind)> {
        self.exports.get(name).copied()
    }

    /// 按导出名调用。
    pub fn call_export(
        &self,
        name: &str,
        args: &[BcValue],
        host: &mut dyn VmHost,
    ) -> Result<BcValue, VmModuleError> {
        let (handle, kind) = self
            .find_export(name)
            .ok_or_else(|| VmModuleError::ExportNotFound(name.to_string()))?;
        if kind == ExportKind::Type {
            return Err(VmModuleError::ExportNotMethod(name.to_string()));
        }
        self.call_method(handle, args, host)
    }

    /// 按方法句柄调用。
    pub fn call_method(
        &self,
        handle: MethodHandle,
        args: &[BcValue],
        host: &mut dyn VmHost,
    ) -> Result<BcValue, VmModuleError> {
        // Generic public hosts can override trait hooks; they cannot enforce a
        // typed image's transitive parameter contract. Never enter such an image
        // through this API, even via an unguarded caller.
        if !self.symbols.channel_param_guards.is_empty(){return Err(VmModuleError::Run(field_channel_error()));}
        if !self.symbols.task_field_slots.is_empty(){return Err(VmModuleError::Run(field_task_error()));}
        if !self.symbols.local_rc_list_sites.is_empty(){return Err(VmModuleError::Run(local_rc_list_error()));}
        if !self.symbols.rc_option_global_slots.is_empty(){return Err(VmModuleError::Run(rc_option_global_error()));}
        if self.symbols.class_owner.as_ref().is_some_and(|auth|!auth.borrows.is_empty()){
            return Err(VmModuleError::Run(VmError::Native("E_WBC_CLASS_OWNER: marked class borrow requires exact loaded host".into())));
        }
        self.call_method_inner(handle,args,host)
    }

    // Only actual HybridHost instances built by the registry or its owned HTTP
    // service path may enter typed parameter images. Namespace clones retain
    // the identity and immutable guard map of the exact loaded image.
    fn call_method_concrete(&self,handle:MethodHandle,args:&[BcValue],host:&mut HybridHost<'_>)->Result<BcValue,VmModuleError>{
        if !self.symbols.channel_param_guards.is_empty() && host.symbols.is_none_or(|symbols|
            !Arc::ptr_eq(&symbols.nominal_namespace,&self.symbols.nominal_namespace)
            || symbols.channel_param_guards!=self.symbols.channel_param_guards)
        {return Err(VmModuleError::Run(field_channel_error()));}
        if !self.symbols.local_rc_list_sites.is_empty()&&host.symbols.is_none_or(|sym|!Arc::ptr_eq(&sym.nominal_namespace,&self.symbols.nominal_namespace)||sym.local_rc_list_sites!=self.symbols.local_rc_list_sites){return Err(VmModuleError::Run(local_rc_list_error()));}
        if !self.symbols.task_field_slots.is_empty()&&host.symbols.is_none_or(|s|!Arc::ptr_eq(&s.nominal_namespace,&self.symbols.nominal_namespace)||s.task_field_slots!=self.symbols.task_field_slots||s.task_field_sites!=self.symbols.task_field_sites){return Err(VmModuleError::Run(field_task_error()));}
        if !self.symbols.rc_option_global_slots.is_empty() && (
            host.symbols.is_none_or(|s| !Arc::ptr_eq(&s.nominal_namespace,&self.symbols.nominal_namespace)
                || s.rc_option_global_slots!=self.symbols.rc_option_global_slots
                || s.rc_option_global_init_sites!=self.symbols.rc_option_global_init_sites
                || s.rc_option_global_set_sites!=self.symbols.rc_option_global_set_sites)
            || host.rc_option_globals.as_ref().and_then(|s|s.try_borrow().ok()).is_none_or(|s|
                !s.matches(&self.symbols.nominal_namespace,&self.symbols.rc_option_global_slots)))
        {return Err(VmModuleError::Run(rc_option_global_error()));}
        if let Some(auth)=self.symbols.class_owner.as_ref().filter(|auth|!auth.borrows.is_empty()){
            if host.symbols.is_none_or(|s|!Arc::ptr_eq(&s.nominal_namespace,&self.symbols.nominal_namespace)
                ||s.class_owner.as_ref().is_none_or(|actual|actual.borrows!=auth.borrows||actual.mutables!=auth.mutables||actual.var_calls!=auth.var_calls||actual.takes!=auth.takes||actual.take_calls!=auth.take_calls)){
                return Err(VmModuleError::Run(VmError::Native("E_WBC_CLASS_OWNER: foreign marked class host authority".into())));
            }
        }
        self.call_method_inner(handle,args,host)
    }

    fn call_method_inner(&self,handle:MethodHandle,args:&[BcValue],host:&mut dyn VmHost)->Result<BcValue,VmModuleError>{
        let method = self
            .image
            .method_by_handle(handle)
            .ok_or(VmModuleError::UnboundMethod(handle))?;
        if method.flags.contains(crate::hybrid::image::MethodFlags::SOURCE_ONLY) {
            return Err(VmModuleError::SourceOnlyMethod(handle));
        }
        if method.has_private_class_owner_abi()||method.has_delegate_abi()||method.has_scoped_callable_abi()||method.has_private_wide_pod_abi()||method.has_private_nominal_bound()||method.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK){return Err(VmModuleError::BadImage("E_DELEGATE_ABI: host cannot invoke internal callable signature".into()));}
        let code_ref = method.code.ok_or(VmModuleError::NoCode(handle))?;
        let method_index = code_ref.method as usize;
        let mc = self
            .code
            .methods
            .get(method_index)
            .ok_or(VmModuleError::BadImage(format!("code index {method_index} missing")))?;
        if args.len() != mc.sig.params.len() {
            return Err(VmModuleError::ArgCountMismatch {
                expected: mc.sig.params.len(),
                found: args.len(),
            });
        }
        for (arg, expected) in args.iter().zip(mc.sig.params.iter()) {
            if bc_reg_type(*arg) != *expected {
                return Err(VmModuleError::TypeFault {
                    expected: *expected,
                    found: bc_reg_type(*arg),
                });
            }
        }

        // 验证上下文由镜像符号表填充：外部方法签名、字段静态类型全部来自本库镜像；
        // 验证器遇到符号表之外的 CallNative / GetField / SetField 即拒绝装载。
        let ctx = VerifyContext {
            natives: &self.symbols.natives,
            fields: &self.symbols.fields,
        };
        let method_codes: HashMap<MethodHandle, u32> = self
            .image
            .methods
            .iter()
            .filter(|m|!m.has_private_class_owner_abi())
            .filter_map(|m| m.code.map(|c| (m.handle, c.method)))
            .collect();
        crate::hybrid::bytecode::run_with_pinned_methods(
            &self.code,
            method_index,
            args,
            host,
            &ctx,
            &method_codes,
            Some(&self.symbols.scalar_spills),
        )
        .map_err(map_run_err)
    }
}

fn bc_reg_type(v: BcValue) -> RegType {
    match v {
        BcValue::I32(_) => RegType::I32,
        BcValue::I64(_) => RegType::I64,
        BcValue::F64(_) => RegType::F64,
        BcValue::Bool(_) => RegType::Bool,
        BcValue::Ref(_) => RegType::Ref,
    }
}

fn map_run_err(e: VmError) -> VmModuleError {
    match e {
        VmError::TypeFault { expected, found } => VmModuleError::TypeFault { expected, found },
        VmError::ArgCountMismatch { expected, found } => {
            VmModuleError::ArgCountMismatch { expected, found }
        }
        VmError::Bytecode(b) => VmModuleError::Verify(b),
        other => VmModuleError::Run(other),
    }
}

// ------------------------- 全局变量存储 -------------------------

fn global_reg_type(code: u8) -> Option<RegType> {
    Some(match code {
        0 | 4 | 5 | 6 | 7 => RegType::I32,
        1 => RegType::I64,
        2 | 8 => RegType::F64,
        3 | 9 => RegType::Ref,
        _ => return None,
    })
}

fn default_global_value(ty: RegType) -> BcValue {
    match ty {
        RegType::I32 => BcValue::I32(0),
        RegType::I64 => BcValue::I64(0),
        RegType::F64 => BcValue::F64(0.0),
        RegType::Bool => BcValue::I64(0),
        RegType::Ref | RegType::Void => BcValue::Ref(0),
    }
}

/// 每个已加载代库的全局变量槽位状态。
#[derive(Debug, Clone)]
pub(crate) struct GlobalStorage {
    process_pins: HashMap<usize, Pin>,
    static_byte_globals: Option<Arc<worker_byte_globals::Snapshot>>,
    slots: Vec<BcValue>,
    kinds: Vec<RegType>,
    rc_option_slots:std::collections::BTreeSet<usize>,
}

impl GlobalStorage {
    pub(crate) fn from_entries(entries: &[GlobalEntry]) -> Self {
        let mut storage = Self {
            process_pins: HashMap::new(),
            static_byte_globals: None,
            slots: Vec::with_capacity(entries.len()),
            kinds: Vec::with_capacity(entries.len()),
            rc_option_slots:std::collections::BTreeSet::new(),
        };
        for g in entries {
            let ty = global_reg_type(g.reg_type).unwrap_or(RegType::Ref);
            storage.slots.push(default_global_value(ty));
            storage.kinds.push(ty);
            if g.reg_type==9{storage.rc_option_slots.insert(g.slot as usize);}
        }
        storage
    }

    pub(crate) fn get(&self, slot: u32, expected: RegType) -> Result<BcValue, VmError> {
        let index = slot as usize;
        if self.rc_option_slots.contains(&index){return Err(rc_option_global_error());}
        let kind = *self
            .kinds
            .get(index)
            .ok_or_else(|| VmError::Native(format!("WBC global slot {slot} does not exist")))?;
        if kind != expected && !(matches!(kind, RegType::I64) && matches!(expected, RegType::Bool)) {
            return Err(VmError::TypeFault {
                expected,
                found: kind,
            });
        }
        Ok(self.slots[index])
    }

    pub(crate) fn set(&mut self, slot: u32, value: BcValue) -> Result<(), VmError> {
        let index = slot as usize;
        if self.rc_option_slots.contains(&index){return Err(rc_option_global_error());}
        let kind = *self
            .kinds
            .get(index)
            .ok_or_else(|| VmError::Native(format!("WBC global slot {slot} does not exist")))?;
        let found = match value {
            BcValue::I32(_) => RegType::I32,
            BcValue::I64(_) => RegType::I64,
            BcValue::F64(_) => RegType::F64,
            BcValue::Bool(_) => RegType::Bool,
            BcValue::Ref(_) => RegType::Ref,
        };
        if kind != found && !(matches!(kind, RegType::I64) && matches!(found, RegType::Bool)) {
            return Err(VmError::TypeFault {
                expected: kind,
                found,
            });
        }
        if let Some(pin)=resource::borrow(value) { self.process_pins.insert(index,pin); }
        else { self.process_pins.remove(&index); }
        self.slots[index] = value;
        Ok(())
    }

    /// 热更新时按逻辑模块路径 + 名称保留标记为 `hot` 且类型一致的全局值。
    /// 带 `@WangSchema` 的类实例按 section 13 的持久 SchemaId/FieldId/声明编号
    /// 迁移字段：保留编号取旧字段值、新增编号取类型零值、退役编号丢弃；标记类
    /// 的版本/保留编号/类型不兼容必须拒绝候选，而不是静默丢弃状态。
    fn copy_hot_from(
        &mut self,
        handles: &mut HostHandleTable,
        old: &GlobalStorage,
        old_lib: &LoadedLib,
        new_lib: &LoadedLib,
    ) -> Result<(), VmModuleError> {
        let module_name = |lib: &LoadedLib, module: u32| -> Option<String> {
            lib.program()
                .and_then(|program| program.modules.iter().find(|entry| entry.id == module))
                .map(|entry| entry.name.clone())
                .or_else(|| {
                    lib.symbols()
                        .type_def(TypeHandle(module))
                        .map(|def| def.name.clone())
                })
        };
        let mut migrated=hot_graph::Migration::default();
        for new in new_lib.globals() {
            if !new.hot {
                continue;
            }
            let Some(new_module) = module_name(new_lib, new.module) else { continue };
            let Some(old_entry) = old_lib.globals().iter().find(|o| {
                o.hot
                    && o.name == new.name
                    && module_name(old_lib, o.module).as_deref() == Some(new_module.as_str())
            }) else {
                continue;
            };
            if old_entry.reg_type != new.reg_type {
                return Err(VmModuleError::BadImage(format!(
                    "E_HOT_SCHEMA_INCOMPATIBLE: hot global `{new_module}::{}` type changed",
                    new.name
                )));
            }
            let old_slot = old_entry.slot as usize;
            let new_slot = new.slot as usize;
            if let (Some(&value), Some(&kind)) = (old.slots.get(old_slot), old.kinds.get(old_slot)) {
                if new_slot >= self.slots.len() || self.kinds[new_slot] != kind {
                    return Err(VmModuleError::BadImage(format!(
                        "E_HOT_SCHEMA_INCOMPATIBLE: hot global `{new_module}::{}` slot type changed",
                        new.name
                    )));
                }
                let migrated_value = if old_entry.reg_type == 3 {
                    migrate_wbc_hot_ref(
                        handles,
                        &mut migrated,
                        value,
                        self.slots[new_slot],
                        old_lib,
                        new_lib,
                        module_name(old_lib, old_entry.module).as_deref(),
                        old_lib.graph_global(old_entry.slot),new_lib.graph_global(new.slot),
                        &format!("{new_module}::{}", new.name),
                    )?
                } else {
                    value
                };
                self.set(new.slot, migrated_value).map_err(VmModuleError::Run)?;
            }
        }
        Ok(())
    }
}

fn hot_schema_bad(detail: String) -> VmModuleError {
    VmModuleError::BadImage(format!("E_HOT_SCHEMA_INCOMPATIBLE: {detail}"))
}

fn wbc_schema_default(ty: &str) -> Option<HostValue> {
    Some(match ty {
        "bool" => HostValue::Bool(false),
        "int8" | "int16" | "int32" | "int64" | "uint8" | "uint16" | "uint32" | "uint64" => {
            HostValue::Int(0)
        }
        "float32" | "float64" => HostValue::Float(0.0),
        "string" => HostValue::str(""),
        "byte[]" | "bytes" => HostValue::bytes(Vec::new()),
        "json" => HostValue::json(serde_json::Value::Null),
        _ => return None,
    })
}

fn wbc_schema_default_to_host(
    value: &crate::hybrid::container::WbcSchemaDefaultValue,
    path: &str,
) -> Result<HostValue, VmModuleError> {
    use crate::hybrid::container::WbcSchemaDefaultValue as V;
    Ok(match value {
        V::Bool(value) => HostValue::Bool(*value),
        V::Int(value) => HostValue::Int(*value),
        V::UInt(value) => HostValue::UInt(*value),
        V::Float(value) => HostValue::Float(*value),
        V::Str(text) => HostValue::str(text.clone()),
        V::Invalid(reason) => {
            return Err(hot_schema_bad(format!("`{path}`: {reason}")));
        }
    })
}

fn hot_schema_for_class<'a>(
    lib: &'a LoadedLib,
    class: &str,
    module: Option<&str>,
) -> Result<Option<&'a crate::hybrid::container::WbcSchemaIdentity>, VmModuleError> {
    let candidates: Vec<_> = lib
        .schema_identities()
        .iter()
        .filter(|schema| schema.kind == "hot" && schema.class == class)
        .collect();
    match candidates.as_slice() {
        [] => Ok(None),
        [only] => Ok(Some(*only)),
        many => {
            if let Some(module) = module {
                if let Some(found) = many.iter().find(|schema| schema.module == module) {
                    return Ok(Some(*found));
                }
            }
            Err(hot_schema_bad(format!(
                "hot class `{class}` matches multiple schema identities; load cold"
            )))
        }
    }
}

fn validate_hot_schema_evolution(old_lib: &LoadedLib, new_lib: &LoadedLib) -> Result<(), VmModuleError> {
    use std::collections::BTreeMap;
    for old in old_lib.schema_identities().iter().filter(|schema| schema.kind == "hot") {
        let Some(new) = new_lib
            .schema_identities()
            .iter()
            .find(|schema| schema.kind == "hot" && schema.schema_id == old.schema_id)
        else {
            return Err(hot_schema_bad(format!(
                "hot schema `{}` on class `{}` was removed or changed identity",
                old.declared_id, old.class
            )));
        };
        if new.class != old.class {
            return Err(hot_schema_bad(format!(
                "hot class `{}` cannot be renamed to `{}`; load cold",
                old.class, new.class
            )));
        }
        if new.module != old.module {
            return Err(hot_schema_bad(format!(
                "hot class `{}` module changed from `{}` to `{}`; load cold",
                old.class, old.module, new.module
            )));
        }
        if new.version < old.version {
            return Err(hot_schema_bad(format!(
                "hot schema `{}` version {} cannot downgrade to {}",
                old.declared_id, old.version, new.version
            )));
        }
        let active = |schema: &crate::hybrid::container::WbcSchemaIdentity| {
            schema
                .fields
                .iter()
                .map(|field| {
                    (
                        field.declared_id,
                        (
                            field.name.clone().unwrap_or_default(),
                            field.ty.clone().unwrap_or_default(),
                        ),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        };
        let reserved = |schema: &crate::hybrid::container::WbcSchemaIdentity| {
            schema
                .reserved
                .iter()
                .map(|field| (field.declared_id, field.wire.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        let old_active = active(old);
        let new_active = active(new);
        let old_reserved = reserved(old);
        let new_reserved = reserved(new);
        if new.version == old.version
            && (old_active != new_active || old_reserved != new_reserved)
        {
            return Err(hot_schema_bad(format!(
                "hot schema `{}` changed fields without incrementing version {}",
                old.declared_id, old.version
            )));
        }
        for (id, (_, old_ty)) in &old_active {
            match new_active.get(id) {
                Some((_, new_ty)) if old_ty == new_ty => {}
                Some((_, new_ty)) => {
                    return Err(hot_schema_bad(format!(
                        "hot schema `{}` field {id} type changed from `{old_ty}` to `{new_ty}`",
                        old.declared_id
                    )));
                }
                None if !new_reserved.contains_key(id) => {
                    return Err(hot_schema_bad(format!(
                        "hot schema `{}` removed field {id} without @WangReservedField",
                        old.declared_id
                    )));
                }
                None => {}
            }
        }
        for (id,(_,ty)) in &new_active {
            if !old_active.contains_key(id)&&ty.starts_with("schema:"){
                return Err(hot_schema_bad(format!("hot schema `{}` added nested field {id} requires explicit object default migration",old.declared_id)));
            }
        }
        for (id, old_wire) in &old_reserved {
            if new_active.contains_key(id) {
                return Err(hot_schema_bad(format!(
                    "hot schema `{}` reused reserved field id {id}",
                    old.declared_id
                )));
            }
            match new_reserved.get(id) {
                Some(new_wire) if old_wire == new_wire => {}
                Some(_) => {
                    return Err(hot_schema_bad(format!(
                        "hot schema `{}` reserved field {id} changed wire type",
                        old.declared_id
                    )));
                }
                None => {
                    return Err(hot_schema_bad(format!(
                        "hot schema `{}` removed reserved field id {id}",
                        old.declared_id
                    )));
                }
            }
        }
    }
    for new in new_lib.schema_identities().iter().filter(|schema| schema.kind == "hot") {
        if old_lib
            .schema_identities()
            .iter()
            .any(|old| old.kind == "hot" && old.schema_id == new.schema_id)
        {
            continue;
        }
        if old_lib
            .image()
            .types
            .iter()
            .any(|ty| ty.kind == crate::hybrid::image::TypeKind::Class && crate::hybrid::container::schema_type_map::display(&ty.name) == new.class)
        {
            return Err(hot_schema_bad(format!(
                "hot schema marking cannot be added to existing class `{}`; load cold",
                new.class
            )));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn migrate_wbc_hot_ref(
    handles: &mut HostHandleTable,
    migrated: &mut hot_graph::Migration,
    old_value: BcValue,
    new_default: BcValue,
    old_lib: &LoadedLib,
    new_lib: &LoadedLib,
    old_module: Option<&str>,
    old_shape:Option<&str>,new_shape:Option<&str>,
    path: &str,
) -> Result<BcValue, VmModuleError> {
    if old_shape.is_some()||new_shape.is_some(){
        if old_shape!=new_shape{return Err(hot_schema_bad(format!("`{path}`: hot collection descriptor changed or missing; load cold")));}
        let descriptor=old_shape.expect("checked matching descriptors");
        let shape=crate::hot_schema::graph::parse(descriptor)
            .ok_or_else(||hot_schema_bad(format!("`{path}`: invalid collection descriptor")))?;
        let (BcValue::Ref(old_handle),BcValue::Ref(new_handle))=(old_value,new_default)
            else{return Err(hot_schema_bad(format!("`{path}`: typed collection root requires references")));};
        let old=handles.resolve(old_handle).cloned().ok_or_else(||hot_schema_bad(format!("`{path}`: old typed collection root missing")))?;
        let candidate=handles.resolve(new_handle).cloned().ok_or_else(||hot_schema_bad(format!("`{path}`: candidate typed collection root missing")))?;
        return migrated.collection_root(handles,&old,&candidate,&shape,old_lib,new_lib,path);
    }
    let BcValue::Ref(old_handle) = old_value else {
        return Ok(old_value);
    };
    if old_handle == 0 {
        return Ok(old_value);
    }
    let Some(old_host) = handles.resolve(old_handle).cloned() else {
        return Ok(old_value);
    };
    let new_default_class: Option<Result<String, String>> = match new_default {
        BcValue::Ref(handle) if handle != 0 => match handles.resolve(handle) {
            Some(HostValue::Obj(obj)) => Some(Ok(obj.borrow().name.clone())),
            Some(other) => Some(Err(other.type_name().to_string())),
            None => Some(Err("invalid reference".into())),
        },
        BcValue::Ref(_) => None,
        _ => Some(Err("non-reference value".into())),
    };
    let HostValue::Obj(old_obj_rc) = &old_host else {
        if (old_lib.collection_graph||new_lib.collection_graph)&&matches!(old_host,
            HostValue::List(_)|HostValue::Array(_)|HostValue::Map(_)|HostValue::Set(_)|HostValue::Queue(_)){
            return Err(hot_schema_bad(format!("`{path}`: collection graph hot root lacks exact typed descriptor; load cold")));
        }
        if matches!(old_host,HostValue::Bytes(_)|HostValue::Json(_)) {
            let candidate=match new_default { BcValue::Ref(handle)=>handles.resolve(handle).cloned(), _=>None }
                .ok_or_else(||hot_schema_bad(format!("`{path}`: hot owned buffer default missing")))?;
            if let Some(value)=migrated.buffer_root(handles,&old_host,&candidate,path)? {return Ok(value);}
        }
        if let Some(Ok(new_class)) = &new_default_class {
            if new_lib
                .schema_identities()
                .iter()
                .any(|schema| schema.kind == "hot" && schema.class == *new_class)
            {
                return Err(hot_schema_bad(format!(
                    "`{path}`: hot global type changed to schema class `{new_class}`"
                )));
            }
        }
        return Ok(old_value);
    };
    let old_key=old_obj_rc.try_borrow().map_err(|_|hot_schema_bad(format!("`{path}`: borrowed hot object")))?.name.clone();
    let exact_schema=if let Some(map)=old_lib.schema_type_map.as_ref(){
        let tag=old_obj_rc.wbc_nominal.as_ref().filter(|(namespace,_)|Arc::ptr_eq(namespace,&old_lib.symbols().nominal_namespace));
        tag.and_then(|(_,handle)|map.types.iter().find(|entry|entry.handle.0==*handle))
            .and_then(|entry|old_lib.schema_identities().iter().find(|schema|schema.schema_id==entry.schema_id))
    }else{hot_schema_for_class(old_lib,&old_key,old_module)?};
    let Some(old_schema) = exact_schema else {
        if new_lib
            .schema_identities()
            .iter()
            .any(|schema| schema.kind == "hot" && schema.class == old_key)
        {
            return Err(hot_schema_bad(format!(
                "`{path}`: hot schema marking cannot be added to existing class `{old_key}`; load cold"
            )));
        }
        if old_obj_rc.wbc_nominal.is_some() {
            return Err(hot_schema_bad(format!(
                "`{path}`: WBC object has no stable schema identity for cross-image migration; load cold"
            )));
        }
        return Ok(old_value);
    };
    let new_schema = new_lib
        .schema_identities()
        .iter()
        .find(|schema| schema.kind == "hot" && schema.schema_id == old_schema.schema_id)
        .ok_or_else(|| {
            hot_schema_bad(format!(
                "`{path}`: hot schema `{}` on class `{}` was removed",
                old_schema.declared_id, old_schema.class
            ))
        })?;
    match &new_default_class {
        Some(Ok(new_name)) if new_name == &new_schema.class => {}
        Some(Ok(new_name)) => {
            return Err(hot_schema_bad(format!(
                "`{path}`: hot class type changed from `{}` to `{new_name}`",
                old_schema.class
            )));
        }
        Some(Err(found)) => {
            return Err(hot_schema_bad(format!(
                "`{path}`: hot global type changed from class `{}` to {found}",
                old_schema.class
            )));
        }
        None => {
            return Err(hot_schema_bad(format!(
                "`{path}`: hot global no longer initializes class `{}`",
                old_schema.class
            )));
        }
    }
    let new_def=hot_graph::schema_type(new_lib,new_schema,path)?;
    let BcValue::Ref(candidate)=new_default else { return Err(hot_schema_bad(format!("`{path}`: missing candidate schema object"))); };
    let Some(HostValue::Obj(candidate))=handles.resolve(candidate) else {return Err(hot_schema_bad(format!("`{path}`: missing candidate schema object")));};
    hot_graph::validate_object(candidate,new_lib,new_def,path)?;
    migrated.root(handles,old_obj_rc,old_lib,new_lib,old_schema,new_schema,path)
}

// ------------------------- 宿主适配 -------------------------

/// 真实 [`VmHost`] 适配：操作主 VM 堆对象/字段表，外部原生方法经注册表闭包回跳。
/// Shared mailbox for validated WBC replacement images.
pub type WbcReloadSlot = Arc<Mutex<Option<Vec<u8>>>>;

mod private_field_scope;
mod using_resource;
mod task_list;
pub use task_list::WbcTaskList;
mod packed_wbc;
#[path="affine_frame.rs"]
mod affine_frame;
mod class_lease;
mod shared_class;
mod typed_class_collection;
mod pure_test_batch;
pub use pure_test_batch::{pure_test_handles, PureTestBatch, PURE_TEST_BATCH_LIMIT};
pub use typed_class_collection::WbcClassCollection;
pub(super) fn discard_affine_frame(key:super::bytecode::AffineFrameKey){affine_frame::discard(key);}

pub struct HybridHost<'a> {
    handles: &'a mut HostHandleTable,
    random: GameRandom,
    natives: Option<Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>>>,
    symbols: Option<&'a LoadedSymbols>,
    /// 与主调用及同代 worker 共享的全局槽位状态。
    globals: Option<Arc<Mutex<GlobalStorage>>>,
    worker_globals: Option<worker_byte_globals::WorkerGlobals>,
    rc_option_globals:Option<Rc<RefCell<super::rc_option_global::RootStorage>>>,
    host_args: Option<Arc<Vec<String>>>,
    reload_slot: Option<WbcReloadSlot>,
    /// 网络/WS 句柄注册表，与 WBC 宿主同代存活。
    net: Option<NetRegistryArc>,
    socket_domain:Option<SocketDomainArc>,
    /// 当前执行库，用于 `Http.Serve` 等需要回调受检函数的宿主调用。
    lib: Option<&'a LoadedLib>,
    pending_class_take:Option<(usize,usize,u64)>,
}

impl<'a> HybridHost<'a> {
    fn check_virtual_reference(&self,symbols:&LoadedSymbols,expected:TypeHandle,value:BcValue)->Result<(),VmError>{
        let invalid=||VmError::Native("E_VIRTUAL_SIGNATURE: virtual nominal argument or result mismatches pinned class/interface/string".into());
        let BcValue::Ref(handle)=value else{return Err(invalid());};
        let actual=self.handles.resolve(handle).ok_or_else(invalid)?;
        if expected==crate::hybrid::abi::STRING_TYPE_HANDLE{
            return if matches!(actual,HostValue::Str(_)){Ok(())}else{Err(invalid())};
        }
        let HostValue::Obj(object)=actual else{return Err(invalid());};
        let Some((namespace,id))=object.wbc_nominal.as_ref() else{return Err(invalid());};
        if !Arc::ptr_eq(namespace,&symbols.nominal_namespace){return Err(invalid());}
        let actual=TypeHandle(*id);
        let def=symbols.type_def(actual).filter(|t|t.kind==TypeKind::Class).ok_or_else(invalid)?;
        match symbols.type_def(expected).map(|t|t.kind){
            Some(TypeKind::Class) if actual==expected=>Ok(()),
            Some(TypeKind::Interface) if def.interfaces.contains(&expected)=>Ok(()),
            _=>Err(invalid()),
        }
    }
    fn copy_owned_callable(&mut self,handle:u64,signature:crate::ir::scoped_callable::ScopedCallableSig)->Result<u64,VmError>{
        if !signature.owned(){return Err(VmError::Native("E_OWNED_CALLABLE_SIGNATURE: borrowed callable cannot be copied as owner".into()));}
        let (_,_,captures)=self.resolve_scoped_callable(handle,signature)?;
        let method=self.handles.slot(handle).and_then(|slot|slot.delegate.as_ref()).map(|tag|tag.method).ok_or_else(||VmError::Native("E_OWNED_CALLABLE_SIGNATURE: stale source".into()))?;
        self.make_scoped_callable(method,&captures)
    }
    fn copy_private_wide(&mut self,handle:u64,nominal:TypeHandle,layout:[u8;32])->Result<u64,VmError>{
        let symbols=self.symbols.ok_or_else(||VmError::Native("missing pinned private wide POD symbols".into()))?;
        let _def=symbols.type_def(nominal).filter(|def|def.layout_hash==layout).ok_or_else(||VmError::Native("E_WIDE_POD_SIGNATURE: invalid nominal layout descriptor".into()))?;
        let shape=symbols.private_pod_shapes.get(&nominal).copied().ok_or_else(||VmError::Native("E_WIDE_POD_SIGNATURE: missing verified POD shape".into()))?;
        if self.handles.owner_depth==0||self.handles.type_of(handle)!=Some(nominal)||self.handles.wide_pod_namespaces.get(&handle).is_none_or(|ns|!Arc::ptr_eq(ns,&symbols.nominal_namespace)){
            return Err(VmError::Native("E_WIDE_POD_SIGNATURE: wrong nominal wide record or stale namespace".into()));
        }
        let Some(HostValue::WideRecord(record))=self.handles.resolve(handle) else{return Err(VmError::Native("E_WIDE_POD_SIGNATURE: expected real wide record storage".into()));};
        if !record.complete()||!record.matches_shape(shape){return Err(VmError::Native("E_WIDE_POD_SIGNATURE: unsealed or mismatched wide record".into()));}
        let copy=record.clone();
        let namespace=symbols.nominal_namespace.clone();
        let out=self.handles.insert(HostValue::WideRecord(copy),nominal);
        self.handles.wide_pod_namespaces.insert(out,namespace);
        self.handles.active_owners().wide_pod_records.push(out);
        Ok(out)
    }
    fn release_scoped_owner(&mut self, handle: u64) {
        // Fields and containers hold cloned host values. A global slot holds
        // the handle itself and keeps it live beyond this method invocation.
        if self.handles.is_pinned(handle) || self.globals.as_ref().is_some_and(|globals| {
            globals.lock().map(|s| s.slots.contains(&BcValue::Ref(handle))).unwrap_or(true)
        }) {
            return;
        }
        self.handles.remove(handle);
    }

    fn is_wbc_method_ref(&self, handle: u64) -> bool {
        u32::try_from(handle).ok().is_some_and(|id|
            self.symbols.is_some_and(|symbols| symbols.local_methods.contains(&MethodHandle(id))))
    }

    pub fn new(
        handles: &'a mut HostHandleTable,
        natives: Option<Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>>>,
        symbols: Option<&'a LoadedSymbols>,
    ) -> Self {
        Self::new_with_globals(handles, natives, symbols, None, GameRandom::default())
    }

    pub(crate) fn with_lib(mut self, lib: &'a LoadedLib) -> Self {
        self.lib = Some(lib);
        self
    }

    pub(crate) fn with_net(mut self, net: Option<NetRegistryArc>) -> Self {
        #[cfg(any(unix,windows))]
        {self.socket_domain=net.as_ref().and_then(|n|n.lock().ok().map(|r|r.socket_domain()));}
        self.net = net;
        self
    }
    fn with_net_domain(mut self,net:Option<NetRegistryArc>,domain:Option<SocketDomainArc>)->Self{
        self.net=net;self.socket_domain=domain;self
    }

    pub(crate) fn with_reload_slot(mut self, slot: Option<WbcReloadSlot>) -> Self {
        self.reload_slot = slot;
        self
    }

    pub(crate) fn with_host_args(mut self, args: Option<Arc<Vec<String>>>) -> Self {
        self.host_args = args;
        self
    }

    pub(crate) fn new_with_globals(
        handles: &'a mut HostHandleTable,
        natives: Option<Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>>>,
        symbols: Option<&'a LoadedSymbols>,
        globals: Option<Arc<Mutex<GlobalStorage>>>,
        random: GameRandom,
    ) -> Self {
        handles.scalar_sum_owners=symbols.is_some_and(|s|s.scalar_sum_owners_enabled);
        Self {
            handles,
            random,
            natives,
            symbols,
            globals,
            worker_globals: None,
            rc_option_globals:None,
            host_args: None,
            reload_slot: None,
            net: None,
            socket_domain:None,
            lib: None,
            pending_class_take:None,
        }
    }

    fn with_rc_option_globals(mut self,storage:Option<Rc<RefCell<super::rc_option_global::RootStorage>>>)->Self{
        self.rc_option_globals=storage;self
    }
    fn with_worker_globals(mut self, allow_static:bool)->Self {
        self.worker_globals=Some(worker_byte_globals::WorkerGlobals::new(allow_static));self
    }

    fn default_field_value(ty: RegType) -> HostValue {
        match ty {
            RegType::I32 => HostValue::Int(0),
            RegType::I64 => HostValue::Int(0),
            RegType::F64 => HostValue::Float(0.0),
            RegType::Bool => HostValue::Bool(false),
            RegType::Ref | RegType::Void => HostValue::Void,
        }
    }
}

fn seq_index(
    coll: &HostValue,
    builtin: u32,
    index: i64,
) -> Result<HostValue, VmError> {
    let len = match coll {
        HostValue::Array(items) | HostValue::List(items) | HostValue::Set(items) => {
            items.borrow().len()
        }
        HostValue::Queue(items) => items.borrow().len(),
        _ => {
            return Err(VmError::Native(format!(
                "WBC builtin {builtin} arg 0: expected array/list/queue"
            )))
        }
    };
    if index < 0 || index as usize >= len {
        return Err(VmError::Native(format!(
            "WBC builtin {builtin} index {index} out of bounds (length {len})"
        )));
    }
    let index = index as usize;
    Ok(match coll {
        HostValue::Array(items) | HostValue::List(items) | HostValue::Set(items) => {
            items.borrow()[index].clone()
        }
        HostValue::Queue(items) => items.borrow()[index].clone(),
        _ => unreachable!(),
    })
}

fn seq_index_mut<'a>(
    coll: &'a HostValue,
    builtin: u32,
    index: i64,
) -> Result<std::cell::RefMut<'a, HostValue>, VmError> {
    let items = match coll {
        HostValue::Array(items) | HostValue::List(items) => items,
        _ => {
            return Err(VmError::Native(format!(
                "WBC builtin {builtin} arg 0: expected array/list"
            )))
        }
    };
    let len = items.borrow().len();
    if index < 0 || index as usize >= len {
        return Err(VmError::Native(format!(
            "WBC builtin {builtin} set index {index} out of bounds (length {len})"
        )));
    }
    Ok(std::cell::RefMut::map(items.borrow_mut(), |v| {
        &mut v[index as usize]
    }))
}

fn pop_or_get_result(
    builtin: u32,
    handles: &mut HostHandleTable,
    item: HostValue,
) -> Result<BcValue, VmError> {
    match builtin {
        BUILTIN_SEQ_POP_REF | BUILTIN_SEQ_GET_REF => {
            Ok(BcValue::Ref(handles.insert(item, TypeHandle(0))))
        }
        BUILTIN_SEQ_POP_I32 | BUILTIN_SEQ_GET_I32 => match item {
            HostValue::Int(v) => Ok(BcValue::I32(v as i32)),
            HostValue::UInt(v) => Ok(BcValue::I32(v as i32)),
            _ => Err(VmError::Native(format!(
                "WBC builtin {builtin}: expected integer element"
            ))),
        },
        BUILTIN_SEQ_POP_I64 | BUILTIN_SEQ_GET_I64 => match item {
            HostValue::Int(v) => Ok(BcValue::I64(v)),
            HostValue::UInt(v) => Ok(BcValue::I64(v as i64)),
            _ => Err(VmError::Native(format!(
                "WBC builtin {builtin}: expected integer element"
            ))),
        },
        BUILTIN_SEQ_POP_F64 | BUILTIN_SEQ_GET_F64 => match item {
            HostValue::Float(v) => Ok(BcValue::F64(v)),
            _ => Err(VmError::Native(format!(
                "WBC builtin {builtin}: expected f64 element"
            ))),
        },
        BUILTIN_SEQ_POP_BOOL | BUILTIN_SEQ_GET_BOOL => match item {
            HostValue::Bool(v) => Ok(BcValue::I64(i64::from(v))),
            HostValue::Int(v) => Ok(BcValue::I64(i64::from(v != 0))),
            _ => Err(VmError::Native(format!(
                "WBC builtin {builtin}: expected bool element"
            ))),
        },
        _ => unreachable!(),
    }
}

fn serde_yaml_to_json(yaml: serde_yaml::Value) -> Result<serde_json::Value, VmError> {
    use serde_json::{Map as JsonMap, Number as JsonNumber, Value as JsonValue};
    Ok(match yaml {
        serde_yaml::Value::Null => JsonValue::Null,
        serde_yaml::Value::Bool(b) => JsonValue::Bool(b),
        serde_yaml::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                JsonValue::Number(JsonNumber::from(i))
            } else if let Some(u) = n.as_u64() {
                JsonValue::Number(JsonNumber::from(u))
            } else if let Some(f) = n.as_f64() {
                JsonValue::Number(JsonNumber::from_f64(f).ok_or_else(|| {
                    VmError::Native("cannot convert non-finite yaml number".into())
                })?)
            } else {
                return Err(VmError::Native("unsupported yaml number".into()));
            }
        }
        serde_yaml::Value::String(s) => JsonValue::String(s),
        serde_yaml::Value::Sequence(items) => JsonValue::Array(
            items
                .into_iter()
                .map(serde_yaml_to_json)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        serde_yaml::Value::Mapping(map) => {
            let mut out = JsonMap::new();
            for (k, v) in map {
                let key = match k {
                    serde_yaml::Value::String(s) => s,
                    other => serde_yaml::to_string(&other)
                        .map_err(|e| VmError::Native(format!("cannot convert yaml key: {e}")))?
                        .trim()
                        .to_string(),
                };
                out.insert(key, serde_yaml_to_json(v)?);
            }
            JsonValue::Object(out)
        }
        serde_yaml::Value::Tagged(t) => serde_yaml_to_json(t.value)?,
    })
}

fn typed_elem_to_host(
    value: &BcValue,
    handles: &HostHandleTable,
    tag: u32,
) -> Result<HostValue, VmError> {
    Ok(match tag {
        0 => match value {
            BcValue::Ref(h) => handles
                .resolve(*h)
                .cloned()
                .ok_or_else(|| VmError::Native("invalid reference handle".into()))?,
            _ => return Err(VmError::Native("expected reference element".into())),
        },
        1 => match value {
            BcValue::I32(v) => HostValue::Int(*v as i64),
            BcValue::I64(v) => HostValue::Int(*v),
            _ => return Err(VmError::Native("expected i32 element".into())),
        },
        2 => match value {
            BcValue::I64(v) => HostValue::Int(*v),
            BcValue::I32(v) => HostValue::Int(*v as i64),
            _ => return Err(VmError::Native("expected i64 element".into())),
        },
        3 => match value {
            BcValue::F64(v) => HostValue::Float(*v),
            _ => return Err(VmError::Native("expected f64 element".into())),
        },
        4 => match value {
            BcValue::I64(v) => HostValue::Bool(*v != 0),
            BcValue::Bool(v) => HostValue::Bool(*v),
            BcValue::I32(v) => HostValue::Bool(*v != 0),
            _ => return Err(VmError::Native("expected bool element".into())),
        },
        _ => return Err(VmError::Native("unknown element tag".into())),
    })
}

fn typed_elem_to_bc(
    value: HostValue,
    handles: &mut HostHandleTable,
    tag: u32,
) -> Result<BcValue, VmError> {
    Ok(match tag {
        0 => BcValue::Ref(handles.insert(value, TypeHandle(0))),
        1 => match value {
            HostValue::Int(v) => BcValue::I32(v as i32),
            HostValue::UInt(v) => BcValue::I32(v as i32),
            _ => return Err(VmError::Native("map/set value is not integer".into())),
        },
        2 => match value {
            HostValue::Int(v) => BcValue::I64(v),
            HostValue::UInt(v) => BcValue::I64(v as i64),
            _ => return Err(VmError::Native("map/set value is not integer".into())),
        },
        3 => match value {
            HostValue::Float(v) => BcValue::F64(v),
            _ => return Err(VmError::Native("map/set value is not f64".into())),
        },
        4 => match value {
            HostValue::Bool(v) => BcValue::I64(i64::from(v)),
            HostValue::Int(v) => BcValue::I64(i64::from(v != 0)),
            _ => return Err(VmError::Native("map/set value is not bool".into())),
        },
        _ => return Err(VmError::Native("unknown element tag".into())),
    })
}

fn typed_collection_op(id: u32) -> Option<(u8, u32, u32)> {
    // kind: 0 map set, 1 map get, 2 map getor, 3 map has, 4 map remove,
    // 5 set add, 6 set has, 7 set remove
    let maps = [
        (BUILTIN_MAP_SET_BASE, 0u8),
        (BUILTIN_MAP_GET_BASE, 1),
        (BUILTIN_MAP_GETOR_BASE, 2),
        (BUILTIN_MAP_HAS_BASE, 3),
        (BUILTIN_MAP_REMOVE_BASE, 4),
    ];
    for (base, kind) in maps {
        if id >= base && id < base + 25 {
            let combo = (id - base) as usize;
            return Some((kind, (combo / 5) as u32, (combo % 5) as u32));
        }
    }
    let sets = [
        (BUILTIN_SET_ADD_BASE, 5u8),
        (BUILTIN_SET_HAS_BASE, 6),
        (BUILTIN_SET_REMOVE_BASE, 7),
    ];
    for (base, kind) in sets {
        if id >= base && id < base + 5 {
            let tag = id - base;
            return Some((kind, tag, tag));
        }
    }
    None
}

fn serve_http_wbc(host: &mut HybridHost<'_>, args: &[BcValue]) -> Result<BcValue, VmError> {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let port = match args.get(1).copied() {
            Some(BcValue::I32(v)) => i64::from(v),
            Some(BcValue::I64(v)) => v,
            _ => return Err(VmError::Native("http.serve expects an integer port".into())),
        };
        let handler = match args.get(2).copied() {
            Some(BcValue::Ref(h)) => match host.handles.resolve(h) {
                Some(HostValue::Str(name)) => name.to_string(),
                _ => return Err(VmError::Native("http.serve expects a handler name string".into())),
            },
            _ => return Err(VmError::Native("http.serve expects a handler name string".into())),
        };
        if !(1..=65535).contains(&port) {
            return Err(VmError::Native("http.serve: port must be in 1..=65535".into()));
        }
        let Some(lib) = host.lib else {
            return Err(VmError::Native(
                "WBC http.serve requires a loaded program context".into(),
            ));
        };
        let Some(handle) = lib.program_function_by_name(&handler) else {
            return Err(VmError::Native(format!(
                "http.serve: unknown handler `{handler}`"
            )));
        };
        let listener = TcpListener::bind(("0.0.0.0", port as u16))
            .map_err(|e| VmError::Native(format!("http.serve: cannot bind port {port}: {e}")))?;
        for incoming in listener.incoming() {
            let mut stream = match incoming {
                Ok(stream) => stream,
                Err(_) => continue,
            };
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let header_end = loop {
                match stream.read(&mut buf) {
                    Ok(0) => break None,
                    Ok(n) => {
                        raw.extend_from_slice(&buf[..n]);
                        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                            break Some(pos + 4);
                        }
                        if raw.len() > 1024 * 1024 {
                            break None;
                        }
                    }
                    Err(_) => break None,
                }
            };
            let Some(header_end) = header_end else {
                continue;
            };
            let header_text = String::from_utf8_lossy(&raw[..header_end]).to_string();
            let content_length = header_text
                .lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    key.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
            let mut body = raw[header_end..].to_vec();
            while body.len() < content_length {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => body.extend_from_slice(&buf[..n]),
                }
            }
            body.truncate(content_length);
            let request = format!(
                "{}{}",
                header_text,
                String::from_utf8_lossy(&body)
            );
            let req_handle = host.handles.intern_string(&request);
            let response = match lib.call_method_concrete(handle, &[BcValue::Ref(req_handle)], host) {
                Ok(value) => match bc_to_host(value, &host.handles) {
                    HostValue::Str(text) => text.to_string(),
                    other => other.display(),
                },
                Err(error) => format!(
                    "HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{error}"
                ),
            };
            let response = if response.starts_with("HTTP/") {
                response
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                    response.len(),
                    response
                )
            };
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
        Ok(BcValue::I64(0))
    }

impl HybridHost<'_> {
    fn spawn_task_inner(
        &mut self,
        method: u64,
        args: Vec<BcValue>,
        token: Option<u64>,
        unit: &CodeUnit,
        method_codes: &HashMap<MethodHandle, u32>,
        resumable: bool,
        detached: bool,
        pair_wait: bool,
    ) -> Option<u64> {
        if self.handles.collection_stamps.crosses_boundary(&args,self.handles)||args.iter().any(|v|self.reject_nested_sum_escape(*v).is_err()||self.reject_using_escape(*v).is_err()){return None;}
        if self.reject_local_narrow_array_boundary(&args).is_err(){return None;}
        let symbols = self.symbols?.clone();
        let globals = self.globals.clone();
        let host_args = self.host_args.clone();
        let natives = self.natives.clone();
        let net = self.net.clone();
        let domain=self.socket_domain.clone();
        let unit = unit.clone();
        let method_codes = method_codes.clone();
        let Some(&local) = method_codes.get(&MethodHandle(method as u32)) else {
            return None;
        };
        if symbols.delegate_boundaries.contains_key(&(local as usize))||symbols.scoped_callable_boundaries.contains_key(&(local as usize))||symbols.wide_pod_boundaries.contains_key(&(local as usize))||symbols.private_nominal_bounds.contains_key(&(local as usize))||symbols.nested_sum_boundaries.contains_key(&(local as usize)){return None;}
        let cooperative_preflight = if resumable {
            let mut targets:HashMap<MethodHandle,Vec<usize>>=HashMap::new();
            if symbols.virtual_plan.strict{
                // Concrete virtual method calls have a single exact class
                // receiver edge, while interface declarations fan out only
                // through the verified section24 implementation rows.
                for &method in &symbols.virtual_plan.methods{
                    if symbols.method_owners.get(&method).and_then(|owner|symbols.type_def(*owner)).is_some_and(|def|def.kind==TypeKind::Class){
                        targets.entry(method).or_default().push(method_codes.get(&method).map_or(usize::MAX,|code|*code as usize));
                    }
                }
                for ((_,required),concrete) in &symbols.virtual_plan.targets{
                    if let Some(&code)=method_codes.get(concrete){targets.entry(*required).or_default().push(code as usize);}
                    else{targets.entry(*required).or_default().push(usize::MAX);}
                }
            }
            crate::hybrid::bytecode::coroutine_preflight(&unit,local as usize,&targets)
        } else { Ok(()) };
        if cooperative_preflight.as_ref().err().is_some_and(|e|matches!(e,VmError::Native(text) if text.starts_with("E_WBC_COROUTINE_CHANNEL:"))){return None;}
        let outcome_kind = if resumable {
            symbols.method_outcomes.get(&MethodHandle(method as u32)).copied()
        } else { Some(TaskOutcomeKind::Unit) };
        enum WorkerInput {
            Scalar(BcValue),
            Null,
            Shared(crate::interp::SendValue),
        }
        let mut worker_inputs = Vec::with_capacity(args.len());
        for arg in &args {
            match arg {
                BcValue::Ref(0) => worker_inputs.push(WorkerInput::Null),
                BcValue::Ref(handle)
                    if matches!(
                        (handle >> 32) as u32,
                        WBC_CHANNEL_HANDLE_TAG | 0xFFFF_FFFE | 0xFFFF_FFFF
                    ) =>
                {
                    // Channel/cancellation/task handles live in process-wide
                    // tables and keep their exact identity across worker threads.
                    worker_inputs.push(WorkerInput::Scalar(BcValue::Ref(*handle)));
                }
                BcValue::Ref(handle) => {
                    let value = self.handles.resolve(*handle)?;
                    let shared = crate::interp::SendValue::from_value(value).ok()?;
                    worker_inputs.push(WorkerInput::Shared(shared));
                }
                scalar => worker_inputs.push(WorkerInput::Scalar(*scalar)),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let fs_grants = self.handles.fs_grants.clone();
        if symbols.task_list_enabled||symbols.task_completion_enabled{let _=self.handles.task_root.get_or_insert_with(||Arc::new(()));}
        let task_root=self.handles.task_root.clone();
        let worker_inputs = Arc::new(Mutex::new(Some(worker_inputs)));
        let runner_inputs = Arc::clone(&worker_inputs);
        let drop_slot = Arc::clone(&worker_inputs);
        let drop_inputs = Box::new(move || {
            drop_slot
                .lock()
                .map(|mut slot| slot.take().is_some())
                .unwrap_or(false)
        });
        let resumer: Option<crate::hybrid::bytecode::WbcResumer> = if resumable {
            let resume_symbols = symbols.clone();
            let resume_globals = globals.clone();
            let resume_host_args = host_args.clone();
            let resume_natives = natives.clone();
            let resume_net = net.clone();
            let resume_domain=domain.clone();
            let resume_task_root=task_root.clone();
            #[cfg(not(target_arch = "wasm32"))]
            let resume_fs_grants = fs_grants.clone();
            let resume_unit = unit.clone();
            let resume_method_codes = method_codes.clone();
            Some(Arc::new(move |frame| {
            use crate::hybrid::bytecode::WbcFrameValue;
            let crate::hybrid::bytecode::WbcResumeFrame { charge,affine,pc,regs,shared,random,nominal_namespace,owners,pins:_pins,.. }=frame;
            if !nominal_namespace.as_ref().is_some_and(|namespace| Arc::ptr_eq(namespace, &resume_symbols.nominal_namespace))
                || regs.iter().any(|reg| matches!(reg, WbcFrameValue::MethodRef(method) if !resume_symbols.local_methods.contains(method))) {
                return crate::hybrid::bytecode::WbcStepOutcome::Done(Err(VmError::Native("WBC resume frame does not belong to the pinned code generation".into())));
            }
            let (mut handles,regs,random,pc,_local_pins)=if let Some(key)=affine{
                let Some(local)=affine_frame::take(key)else{return crate::hybrid::bytecode::WbcStepOutcome::Done(Err(VmError::Native("E_WBC_AFFINE_FRAME: stale or foreign owner".into())));};
                let affine_frame::LocalFrame{handles,suspend,random,..}=local;
                (handles,suspend.regs,random,suspend.pc,suspend.pins)
            }else{
            let mut handles = HostHandleTable {
                #[cfg(not(target_arch = "wasm32"))]
                fs_grants: resume_fs_grants.clone(),
                task_root:resume_task_root.clone(),
                ..Default::default()
            };
            let mut shared_handles = Vec::with_capacity(shared.len());
            for value in shared {
                shared_handles.push(handles.insert(value.into_value(), TypeHandle(0)));
            }
            if !owners.is_empty() {
                let mut restored = OwnerFrame { depth: 1, ..OwnerFrame::default() };
                for (index, bound) in owners {
                    let handle = shared_handles[index];
                    if bound {
                        restored.locals.insert(handle);
                    } else {
                        restored.temps.insert(handle);
                    }
                }
                handles.owner_frames.push(restored);
            }
            let regs = regs
                .into_iter()
                .map(|value| match value {
                    WbcFrameValue::Scalar(value) => value,
                    WbcFrameValue::RawHandle(handle) => BcValue::Ref(handle),
                    WbcFrameValue::MethodRef(method) => BcValue::Ref(u64::from(method.0)),
                    WbcFrameValue::Shared(index) => BcValue::Ref(shared_handles[index]),
                })
                .collect();
            (handles,regs,random,pc,Vec::new())
            };
            drop(charge);
            let natives_map = HashMap::new();
            let fields = HashMap::new();
            let ctx = VerifyContext { natives: &natives_map, fields: &fields };
            let mut host = HybridHost::new_with_globals(
                &mut handles,
                resume_natives.clone(),
                Some(&resume_symbols),
                resume_globals.clone(),
                random,
            )
            .with_worker_globals(false)
            .with_host_args(resume_host_args.clone())
            .with_net_domain(resume_net.clone(),resume_domain.clone());
            let result = crate::hybrid::bytecode::run_worker_method_from(
                &resume_unit,
                local as usize,
                regs,
                pc,
                &mut host,
                &ctx,
                &resume_method_codes,
            );
            wbc_step_outcome(&mut host, result)
            }))
        } else {
            None
        };
        crate::hybrid::bytecode::spawn_wbc_task_with_scope(
            method,
            outcome_kind,
            args,
            token,
            move || {
                if let Err(error)=cooperative_preflight {return crate::hybrid::bytecode::WbcStepOutcome::Done(Err(error));}
                let Some(worker_inputs) = runner_inputs
                    .lock()
                    .ok()
                    .and_then(|mut slot| slot.take())
                else {
                    return crate::hybrid::bytecode::WbcStepOutcome::Done(Err(
                        VmError::Native("operation cancelled".into()),
                    ));
                };
                let mut handles = HostHandleTable {
                    #[cfg(not(target_arch = "wasm32"))]
                    fs_grants,
                    task_root,
                    ..Default::default()
                };
                let worker_args: Vec<BcValue> = worker_inputs
                    .into_iter()
                    .map(|input| match input {
                        WorkerInput::Scalar(value) => value,
                        WorkerInput::Null => BcValue::Ref(0),
                        WorkerInput::Shared(shared) => {
                            BcValue::Ref(handles.insert(shared.into_value(), TypeHandle(0)))
                        }
                    })
                    .collect();
                let natives_map = HashMap::new();
                let fields = HashMap::new();
                let ctx = VerifyContext { natives: &natives_map, fields: &fields };
                let mut host = HybridHost::new_with_globals(
                    &mut handles,
                    natives.clone(),
                    Some(&symbols),
                    globals.clone(),
                    GameRandom::default(),
                )
                .with_worker_globals(!resumable && !detached)
                .with_host_args(host_args.clone())
                .with_net_domain(net.clone(),domain.clone());
                let result = crate::hybrid::bytecode::run_worker_method(
                    &unit,
                    local as usize,
                    &worker_args,
                    &mut host,
                    &ctx,
                    &method_codes,
                );
                wbc_step_outcome(&mut host, result)
            },
            resumer,
            resumable,
            detached,
            pair_wait,
            Some(drop_inputs),
        )
    }
}

impl HybridHost<'_> {
    fn exact_local_rc_list_symbols(&self)->Result<&LoadedSymbols,VmError>{
        let lib=self.lib.ok_or_else(local_rc_list_error)?;
        self.symbols.filter(|s|Arc::ptr_eq(&s.nominal_namespace,&lib.symbols().nominal_namespace)&&s.local_rc_list_sites==lib.symbols().local_rc_list_sites).ok_or_else(local_rc_list_error)
    }
    fn local_rc_list_builtin(&mut self,builtin:u32,args:&[BcValue])->Result<BcValue,VmError>{
        use super::bytecode::*;
        self.exact_local_rc_list_symbols()?;
        let Some(BcValue::Ref(handle))=args.first().copied()else{return Err(local_rc_list_error());};
        let stamp=self.handles.local_rc_lists.get(&handle).filter(|s|s.depth==self.handles.owner_depth).cloned().ok_or_else(local_rc_list_error)?;
        if self.symbols.is_none_or(|s|!Arc::ptr_eq(&stamp.namespace,&s.nominal_namespace))||self.handles.owner_depth==0||super::bytecode::in_task()||self.worker_globals.is_some(){return Err(local_rc_list_error());}
        if args.iter().skip(1).any(|v|matches!(v,BcValue::Ref(h) if self.handles.local_rc_lists.contains_key(h))){return Err(local_rc_list_error());}
        // The marked backing is inaccessible through generic resolve/take.
        let Some(HostValue::List(items))=self.handles.slot(handle).filter(|slot|slot.delegate.is_none()).map(|slot|&slot.value)else{return Err(local_rc_list_error());};
        let items=items.clone();
        let valid=|value:&HostValue|->bool{
            let HostValue::Rc(rc)=value else{return false;};
            let Ok(inner)=rc.try_borrow()else{return false;};
            let HostValue::Obj(obj)=&*inner else{return false;};
            obj.wbc_nominal.as_ref().is_some_and(|(ns,id)|Arc::ptr_eq(ns,&stamp.namespace)&&*id==stamp.nominal.0)
                &&obj.lease.is_none()
                &&obj.class_lease.try_borrow().is_ok_and(|v|v.is_none())
                &&obj.shared_class_init.try_borrow().is_ok_and(|v|v.is_none())
        };
        let arg_value=|v:&BcValue,handles:&HostHandleTable|->Result<HostValue,VmError>{
            let BcValue::Ref(h)=v else{return Err(local_rc_list_error());};
            let value=handles.resolve(*h).filter(|v|valid(v)).ok_or_else(local_rc_list_error)?;Ok(value.clone())
        };
        match (builtin,args){
            (BUILTIN_LOCAL_RC_LIST_PUSH,[_,v])=>{
                let element=arg_value(v,self.handles)?;let mut list=items.try_borrow_mut().map_err(|_|local_rc_list_error())?;
                if list.len()>=i32::MAX as usize{return Err(local_rc_list_error());}list.try_reserve(1).map_err(|_|local_rc_list_error())?;list.push(element);Ok(BcValue::I64(0))
            }
            (BUILTIN_LOCAL_RC_LIST_GET,[_,BcValue::I32(i)])=>{
                let index=usize::try_from(*i).map_err(|_|local_rc_list_error())?;
                let value={let list=items.try_borrow().map_err(|_|local_rc_list_error())?;list.get(index).filter(|v|valid(v)).cloned().ok_or_else(local_rc_list_error)?};
                let h=self.handles.insert(value,TypeHandle(0));if h==0{return Err(local_rc_list_error());}Ok(BcValue::Ref(h))
            }
            (BUILTIN_LOCAL_RC_LIST_SET,[_,BcValue::I32(i),v])=>{
                let index=usize::try_from(*i).map_err(|_|local_rc_list_error())?;
                let mut list=items.try_borrow_mut().map_err(|_|local_rc_list_error())?;
                if index>=list.len(){return Err(local_rc_list_error());}let element=arg_value(v,self.handles)?;list[index]=element;Ok(BcValue::I64(0))
            }
            (BUILTIN_LOCAL_RC_LIST_LEN,[_])=>{let list=items.try_borrow().map_err(|_|local_rc_list_error())?;Ok(BcValue::I32(i32::try_from(list.len()).map_err(|_|local_rc_list_error())?))}
            (BUILTIN_LOCAL_RC_LIST_CLEAR,[_])=>{items.try_borrow_mut().map_err(|_|local_rc_list_error())?.clear();Ok(BcValue::I64(0))}
            (BUILTIN_LOCAL_RC_LIST_RELEASE,[_])=>{
                let depth=self.handles.owner_depth;
                let frame=self.handles.owner_frames.last_mut().filter(|f|f.depth==depth).ok_or_else(local_rc_list_error)?;
                let pos=frame.local_rc_lists.iter().position(|&h|h==handle).ok_or_else(local_rc_list_error)?;
                frame.local_rc_lists.swap_remove(pos);self.handles.local_rc_lists.remove(&handle);
                drop(items);if !self.handles.remove(handle){return Err(local_rc_list_error());}Ok(BcValue::Ref(0))
            }
            _=>Err(local_rc_list_error()),
        }
    }
    fn nested_sum_layout(&self,value:BcValue)->Option<InlineSum>{
        let BcValue::Ref(h)=value else{return None;};
        self.handles.resolve(h).and_then(HostValue::inline_layout)
    }
    fn reject_nested_sum_escape(&self,value:BcValue)->Result<(),VmError>{
        if self.handles.has_nested_sum_values&&self.nested_sum_layout(value).is_some_and(InlineSum::has_nested){
            return Err(VmError::Native("E_NESTED_SUM_BOUNDARY: nested scalar sum cannot cross erased or external storage".into()));
        }
        Ok(())
    }
    fn validate_nested_sum_args(&self,method:usize,args:&[BcValue])->Result<(),VmError>{
        let expected=self.symbols.and_then(|s|s.nested_sum_boundaries.get(&method));
        if expected.is_none()&&!self.handles.has_nested_sum_values{return Ok(());}
        if let Some((params,_))=expected{
            for &(slot,layout) in params{
                if args.get(slot).and_then(|v|self.nested_sum_layout(*v))!=Some(layout){
                    return Err(VmError::Native("E_NESTED_SUM_SIGNATURE: private argument has wrong exact sum shape".into()));
                }
            }
        }
        for (i,value) in args.iter().enumerate(){
            if expected.is_none_or(|(params,_)|!params.iter().any(|(slot,_)|*slot==i)){
                self.reject_nested_sum_escape(*value)?;
            }
        }
        Ok(())
    }
    fn validate_nested_sum_return(&self,method:usize,value:BcValue)->Result<(),VmError>{
        if let Some(layout)=self.symbols.and_then(|s|s.nested_sum_boundaries.get(&method)).and_then(|(_,ret)|*ret){
            if self.nested_sum_layout(value)!=Some(layout){return Err(VmError::Native("E_NESTED_SUM_SIGNATURE: private return has wrong exact sum shape".into()));}
            Ok(())
        } else{self.reject_nested_sum_escape(value)}
    }
}

impl VmHost for HybridHost<'_> {
    fn validate_channel_field_params(&self,method:usize,args:&[BcValue])->Result<(),VmError>{
        let Some(symbols)=self.symbols else{return Ok(());};
        if let Some(slots)=symbols.channel_param_guards.get(&method){
            if super::bytecode::in_coroutine_worker(){return Err(field_channel_error());}
            for slot in slots{
                exact_field_channel(*args.get(*slot).ok_or_else(field_channel_error)?,symbols,super::channel_field::Kind::String)?;
            }
        }
        Ok(())
    }
    fn cooperative_channel_receive_i64(&mut self,args:&[BcValue],can_park:bool)->Result<super::bytecode::ChannelReceive,VmError>{
        use super::bytecode::ChannelReceive;
        let [value @ BcValue::Ref(raw)]=args else{return Err(VmError::Native("expected exact Channel receiver".into()));};
        let channel=wbc_channel_lookup(*value)?;check_field_channel_namespace(&channel,self.symbols)?;
        if channel.field_identity.as_ref().is_some_and(|(_,kind)|*kind!=super::channel_field::Kind::I64){return Err(field_channel_error());}
        let id=super::bytecode::wbc_current_task_id().ok_or_else(||VmError::Native("E_WBC_COROUTINE_CHANNEL: missing worker identity".into()))?;
        let mut state=channel.state.lock().expect("channel poisoned");
        if super::bytecode::wbc_current_task_cancelled(){return Err(VmError::Native("operation cancelled".into()));}
        if let Some(front)=state.queue.front(){
            let value=match front{WbcChannelValue::I64(v)=>*v,WbcChannelValue::I32(v)=>i64::from(*v),_=>return Err(VmError::Native("channel element is not i64".into()))};
            state.queue.pop_front();channel.not_full.notify_one();return Ok(ChannelReceive::Ready(value));
        }
        if state.closed{return Err(VmError::Native("channel is empty or closed".into()));}
        if !can_park{return Err(VmError::Native("E_WBC_COROUTINE_FRAME: live value cannot suspend".into()));}
        let lease=channel.waiters.register(id,*raw).ok_or_else(||VmError::Native("E_WBC_COROUTINE_CHANNEL: wait admission failed".into()))?;
        Ok(ChannelReceive::Pending(lease))
    }
    fn make_delegate(&mut self,method:MethodHandle)->Result<u64,VmError>{
        let lib=self.lib.ok_or_else(||VmError::Native("E_DELEGATE_TARGET: missing pinned library".into()))?;
        let namespace=lib.symbols().nominal_namespace.clone();
        if self.symbols.is_none_or(|symbols|!Arc::ptr_eq(&symbols.nominal_namespace,&namespace)){return Err(VmError::Native("E_DELEGATE_TARGET: mismatched pinned library".into()));}
        let (signature,_)=delegate_definition(lib.image(),lib.program(),method).ok_or_else(||VmError::Native("E_DELEGATE_TARGET: invalid scalar delegate".into()))?;
        Ok(self.handles.intern_delegate(namespace,method,signature))
    }
    fn validate_local_rc_list_entry(&self,method:usize)->Result<(),VmError>{
        if self.symbols.is_some_and(|s|s.local_rc_list_sites.range((method,0)..=(method,usize::MAX)).next().is_some())
            && (super::bytecode::in_task()||self.worker_globals.is_some()) {return Err(local_rc_list_error());}
        Ok(())
    }
    fn reject_local_narrow_array_boundary(&self,args:&[BcValue])->Result<(),VmError>{
        if args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.local_rc_lists.contains_key(h))){return Err(local_rc_list_error());}
        if self.handles.collection_stamps.crosses_narrow_boundary(args,self.handles){return Err(VmError::Native("E_NARROW_ARRAY: local narrow array cannot cross call/return/throw boundary".into()));}
        Ok(())
    }
    fn validate_private_nominal_args(&self,method:usize,args:&[BcValue])->Result<(),VmError>{
        let Some(symbols)=self.symbols else{return Ok(());};
        let Some(rows)=symbols.private_nominal_bounds.get(&method) else{return Ok(());};
        for row in rows{
            let invalid=||VmError::Native("E_GENERIC_BOUND_ARGUMENT: private nominal specialization requires exact pinned concrete class".into());
            let Some(BcValue::Ref(handle))=args.get(row.slot) else{return Err(invalid());};
            let Some(HostValue::Obj(object))=self.handles.resolve(*handle) else{return Err(invalid());};
            let Some((namespace,id))=object.wbc_nominal.as_ref() else{return Err(invalid());};
            if !Arc::ptr_eq(namespace,&symbols.nominal_namespace)||TypeHandle(*id)!=row.class
                ||symbols.type_def(row.class).is_none_or(|def|def.kind!=TypeKind::Class||def.layout_hash!=row.layout){
                return Err(invalid());
            }
        }
        Ok(())
    }
    fn prepare_private_wide_args(&mut self,method:usize,args:&[BcValue])->Result<Option<Vec<BcValue>>,VmError>{
        let scoped=self.symbols.and_then(|s|s.scoped_callable_boundaries.get(&method)).cloned().unwrap_or_default();
        let mut owned=None;
        for (i,signature) in scoped.into_iter().filter(|(_,sig)|sig.owned()){
            let Some(BcValue::Ref(handle))=args.get(i) else{return Err(VmError::Native("E_OWNED_CALLABLE_SIGNATURE: expected exact owned parameter".into()));};
            let copy=self.copy_owned_callable(*handle,signature)?;
            owned.get_or_insert_with(||args.to_vec())[i]=BcValue::Ref(copy);
        }
        let descriptor=self.symbols.and_then(|s|s.wide_pod_boundaries.get(&method)).cloned();
        if descriptor.is_none()&&self.handles.wide_pod_namespaces.is_empty(){return Ok(owned);}
        let params=descriptor.as_ref().map(|(args,_)|args.as_slice()).unwrap_or(&[]);
        if params.is_empty() {
            if args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(h))){return Err(VmError::Native("E_WIDE_POD_ESCAPE: private wide record requires exact by-value parameter".into()));}
            return Ok(owned);
        }
        let mut values=owned.unwrap_or_else(||args.to_vec());
        for (i,nominal,layout) in params{
            let Some(BcValue::Ref(handle))=args.get(*i)else{return Err(VmError::Native("E_WIDE_POD_SIGNATURE: expected private wide record parameter".into()));};
            values[*i]=BcValue::Ref(self.copy_private_wide(*handle,*nominal,*layout)?);
        }
        for (i,value) in args.iter().enumerate(){
            if matches!(value,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(h))&&!params.iter().any(|(slot,_,_)|*slot==i){
                return Err(VmError::Native("E_WIDE_POD_ESCAPE: private wide record in untyped parameter".into()));
            }
        }
        Ok(Some(values))
    }
    fn finish_private_wide_result(&mut self,method:usize,value:BcValue)->Result<BcValue,VmError>{
        let expected=self.symbols.and_then(|s|s.wide_pod_boundaries.get(&method)).and_then(|(_,ret)|*ret);
        match (expected,value){
            (Some((nominal,layout)),BcValue::Ref(handle))=>Ok(BcValue::Ref(self.copy_private_wide(handle,nominal,layout)?)),
            (Some(_),_)=>Err(VmError::Native("E_WIDE_POD_SIGNATURE: expected checked private wide return".into())),
            (None,BcValue::Ref(handle)) if self.handles.wide_pod_namespaces.contains_key(&handle)=>Err(VmError::Native("E_WIDE_POD_ESCAPE: private wide record cannot return through erased/public ABI".into())),
            _=>Ok(value),
        }
    }
    fn reject_private_wide_throw(&mut self,value:BcValue)->Result<(),VmError>{
        self.reject_using_escape(value)?;
        self.reject_nested_sum_escape(value)?;
        if matches!(value,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(&h)){return Err(VmError::Native("E_WIDE_POD_ESCAPE: private wide record cannot throw through erased ABI".into()));}
        Ok(())
    }
    fn make_scoped_callable(&mut self,method:MethodHandle,captures:&[BcValue])->Result<u64,VmError>{
        self.reject_local_narrow_array_boundary(captures)?;
        let lib=self.lib.ok_or_else(||VmError::Native("E_SCOPED_CALLABLE_TARGET: missing pinned library".into()))?;
        let (capture_sig,_)=scoped_callable_definition(lib.image(),lib.program(),method).ok_or_else(||VmError::Native("E_SCOPED_CALLABLE_TARGET: invalid private thunk".into()))?;
        let def=lib.image().method_by_handle(method).ok_or_else(||VmError::Native("missing callable method".into()))?;
        let owned=def.name.starts_with(crate::ir::scoped_callable::OWNED_THUNK_PREFIX);
        let signature=(if owned{crate::ir::scoped_callable::ScopedCallableSig::from_owned_return(&capture_sig.ret().ty())}else{crate::ir::scoped_callable::ScopedCallableSig::from_capture_signature(capture_sig)}).ok_or_else(||VmError::Native("invalid scoped callable result".into()))?;
        let count=self.handles.owner_frames.last().filter(|f|f.depth==self.handles.owner_depth).map_or(0,|f|f.scoped_callables.iter().filter(|h|self.handles.scoped_callables.get(h).is_some_and(|tag|tag.signature.owned()==owned)).count());
        let limit=if owned{crate::ir::scoped_callable::MAX_OWNED_FRAME_VALUES}else{crate::ir::scoped_callable::MAX_CREATOR_SITES};
        if self.handles.owner_depth==0||count>=limit||captures.len()!=usize::from(capture_sig.arity()){
            return Err(VmError::Native("E_SCOPED_CALLABLE_CONTEXT: invalid creator frame or capture count".into()));
        }
        let values=captures.iter().copied().zip(capture_sig.params()).map(|(word,lane)|lane.canonical_word(word).ok_or_else(||VmError::Native("E_SCOPED_CALLABLE_CAPTURE: noncanonical captured scalar".into()))).collect::<Result<Vec<_>,_>>()?;
        let handle=self.handles.insert_slot(HostValue::Void,TypeHandle(0),false);
        self.handles.slots[unpack_handle(handle).0 as usize].delegate=Some(DelegateTag{namespace:lib.symbols().nominal_namespace.clone(),method,signature:capture_sig});
        let creator_depth=self.handles.owner_depth;
        self.handles.scoped_callables.insert(handle,ScopedCallableTag{signature,creator_depth,captures:values});
        self.handles.active_owners().scoped_callables.push(handle);
        Ok(handle)
    }
    fn resolve_scoped_callable(&mut self,handle:u64,signature:crate::ir::scoped_callable::ScopedCallableSig)->Result<(usize,crate::ir::delegate::DelegateSig,Vec<BcValue>),VmError>{
        let lib=self.lib.ok_or_else(||VmError::Native("E_SCOPED_CALLABLE_TARGET: missing pinned library".into()))?;
        let data=self.handles.scoped_callables.get(&handle).ok_or_else(||VmError::Native("E_SCOPED_CALLABLE_TARGET: stale/non-closure handle".into()))?;
        let tag=self.handles.slot(handle).and_then(|slot|slot.delegate.as_ref()).ok_or_else(||VmError::Native("E_SCOPED_CALLABLE_TARGET: stale slot".into()))?;
        if data.signature!=signature||!Arc::ptr_eq(&tag.namespace,&lib.symbols().nominal_namespace)||!self.handles.owner_frames.iter().any(|frame|frame.depth==data.creator_depth&&frame.scoped_callables.contains(&handle)){
            return Err(VmError::Native("E_SCOPED_CALLABLE_SIGNATURE: expired owner or wrong signature".into()));
        }
        let (actual,code)=scoped_callable_definition(lib.image(),lib.program(),tag.method).ok_or_else(||VmError::Native("missing scoped callable target".into()))?;
        if actual!=tag.signature||lib.image().method_by_handle(tag.method).is_none_or(|def|!signature.matches_thunk(&def.name)){return Err(VmError::Native("E_SCOPED_CALLABLE_TARGET: exact thunk metadata changed".into()));}
        Ok((code,tag.signature,data.captures.clone()))
    }
    fn finish_scoped_callable_result(&mut self,method:usize,value:BcValue)->Result<BcValue,VmError>{
        self.validate_shared_return(method,value)?;
        let expected=self.symbols.and_then(|s|s.owned_callable_results.get(&method)).copied();
        if let Some(signature)=expected{
            let BcValue::Ref(handle)=value else{return Err(VmError::Native("E_OWNED_CALLABLE_SIGNATURE: expected owned callable return".into()));};
            if self.handles.owner_depth<=1{return Err(VmError::Native("E_OWNED_CALLABLE_ESCAPE: host cannot receive a private owning callable".into()));}
            let parent=self.handles.owner_depth-1;
            let count=self.handles.owner_frames.iter().find(|f|f.depth==parent).map_or(0,|f|f.scoped_callables.iter().filter(|h|self.handles.scoped_callables.get(h).is_some_and(|tag|tag.signature.owned())).count());
            if count>=crate::ir::scoped_callable::MAX_OWNED_FRAME_VALUES{return Err(VmError::Native("E_OWNED_CALLABLE_CONTEXT: parent frame value bound".into()));}
            return Ok(BcValue::Ref(self.copy_owned_callable(handle,signature)?));
        }
        self.reject_scoped_callable_escape(value)?;
        Ok(value)
    }
    fn reject_scoped_callable_suspend(&mut self)->Result<(),VmError>{if !self.handles.local_rc_lists.is_empty(){return Err(local_rc_list_error());}if self.handles.owner_frames.iter().any(|frame|!frame.narrow_arrays.is_empty()){return Err(VmError::Native("E_NARROW_ARRAY: local narrow array cannot suspend".into()));}if (self.handles.shared_classes.active()||self.handles.owner_frames.iter().any(|f|!f.shared_move_tickets.is_empty())){return Err(VmError::Native("E_WBC_SHARED_CLASS: shared slot suspension not admitted".into()));}if self.handles.class_scope.active(){return Err(VmError::Native("E_WBC_CLASS_OWNER: lexical class cannot suspend".into()));}if self.packed_live(){return Err(VmError::Native("E_PACKED_ESCAPE: packed owner cannot cross suspension".into()));}if !self.handles.using_leases.is_empty(){return Err(VmError::Native("E_RESOURCE_ESCAPE: using owner cannot cross suspension".into()));}if !self.handles.scoped_callables.is_empty()||self.handles.owner_frames.iter().any(|frame|!frame.wide_pod_records.is_empty()){return Err(VmError::Native("E_SCOPED_CALLABLE_ESCAPE: borrowed callable cannot cross suspension".into()));}Ok(())}
    fn reject_shared_class_boundary(&self,args:&[BcValue])->Result<(),VmError>{self.reject_shared_escape_args(args)}
    fn reject_using_value(&self,value:BcValue)->Result<(),VmError>{self.reject_class_escape(value)?;self.reject_using_escape(value)}
    fn finish_using_owner_frame(&mut self,result:Result<BcValue,VmError>)->Result<BcValue,VmError>{let result=self.finish_class_owner_frame(result);let result=if matches!(&result,Ok(value) if self.is_task_list(*value)){Err(VmError::Native("E_TASK_LIST_ESCAPE: local Task list cannot return".into()))}else if matches!(&result,Ok(value) if packed_wbc::is_private(*value)){Err(VmError::Native("E_PACKED_ESCAPE: packed carrier cannot return".into()))}else{result};self.finish_packed_frame();let result=self.finish_using_owners(result);self.finish_shared_class_frame(result)}
    fn validate_builtin_resource_args(&mut self,builtin:u32,args:&[BcValue])->Result<(),VmError>{
        if (super::bytecode::BUILTIN_SCALAR_SUM_BIND..=super::bytecode::BUILTIN_SCALAR_SUM_END_TEMPS).contains(&builtin)
            && !self.symbols.is_some_and(|s|s.scalar_sum_owners_enabled){
            return Err(VmError::Native("E_WBC_SCALAR_SUM_OWNER: missing exact pinned ownership marker".into()));
        }
        if task_list::is_builtin(builtin)||matches!(builtin,BUILTIN_OWNER_BIND|BUILTIN_OWNER_RELEASE)&&args.first().is_some_and(|v|self.is_task_list(*v)){
            return self.reject_callable_escape_args(args.get(1..).unwrap_or(&[]));
        }
        if let Some(op)=crate::ir::packed_wbc::Op::decode(builtin){
            use crate::ir::packed_wbc::Op;
            let count=match op{Op::New(_)=>0,Op::Copy=>2,_=>1};
            return self.reject_callable_escape_args(args.get(count..).unwrap_or(&[]));
        }
        if using_resource::is_builtin(builtin)&&!matches!(builtin,super::bytecode::BUILTIN_USING_ACQUIRE_READER|super::bytecode::BUILTIN_USING_ACQUIRE_LISTENER){
            self.reject_callable_escape_args(args.get(1..).unwrap_or(&[]))
        }else{self.reject_callable_escape_args(args)}
    }
    fn reject_callable_escape_args(&mut self,args:&[BcValue])->Result<(),VmError>{
        for &value in args{self.reject_class_escape(value)?;self.reject_using_escape(value)?;}
        if self.handles.has_nested_sum_values{for value in args{self.reject_nested_sum_escape(*value)?;}}
        if self.handles.scoped_callables.is_empty(){return Ok(());}
        for value in args{self.reject_scoped_callable_escape(*value)?;}
        Ok(())
    }
    fn reject_scoped_callable_escape(&mut self,value:BcValue)->Result<(),VmError>{
        if matches!(value,BcValue::Ref(h) if self.handles.scoped_callables.contains_key(&h)){return Err(VmError::Native("E_SCOPED_CALLABLE_ESCAPE: borrowed callable cannot return or escape its creator frame".into()));}Ok(())
    }
    fn prepare_lexical_class_args(&mut self,method:usize,args:&[BcValue])->Result<(),VmError>{self.validate_shared_args(method,args)?;self.install_class_borrows(method,args)}
    fn validate_delegate_args(&mut self,method:usize,args:&[BcValue])->Result<(),VmError>{
        self.validate_class_borrows(self.handles.owner_depth,method,args)?;
        for &value in args{self.reject_using_escape(value)?;}
        self.validate_nested_sum_args(method,args)?;
        let scoped=self.symbols.and_then(|s|s.scoped_callable_boundaries.get(&method)).cloned().unwrap_or_default();
        for &(i,sig) in &scoped{
            let Some(BcValue::Ref(handle))=args.get(i) else{return Err(VmError::Native("E_SCOPED_CALLABLE_SIGNATURE: expected typed scoped argument".into()));};
            self.resolve_scoped_callable(*handle,sig)?;
        }
        if !self.handles.scoped_callables.is_empty(){
            for (i,arg) in args.iter().enumerate(){
                if matches!(arg,BcValue::Ref(h) if self.handles.scoped_callables.contains_key(h))&&!scoped.iter().any(|(slot,_)|*slot==i){
                    return Err(VmError::Native("E_SCOPED_CALLABLE_ESCAPE: callable in erased argument".into()));
                }
            }
        }
        let checked=self.symbols.and_then(|s|s.delegate_boundaries.get(&method)).map(|(args,_)|args.clone()).unwrap_or_default();
        for (i,sig) in checked{let Some(BcValue::Ref(handle))=args.get(i)else{return Err(VmError::Native("E_DELEGATE_SIGNATURE: expected typed argument".into()));};self.resolve_delegate(*handle,sig)?;}
        Ok(())
    }
    fn validate_delegate_return(&mut self,method:usize,value:BcValue)->Result<(),VmError>{
        self.reject_class_escape(value)?;self.reject_using_escape(value)?;
        self.validate_nested_sum_return(method,value)?;
        if let Some(signature)=self.symbols.and_then(|s|s.owned_callable_results.get(&method)).copied(){
            let BcValue::Ref(handle)=value else{return Err(VmError::Native("E_OWNED_CALLABLE_SIGNATURE: expected exact return".into()));};
            self.resolve_scoped_callable(handle,signature)?;
        }
        if let Some(sig)=self.symbols.and_then(|s|s.delegate_boundaries.get(&method)).and_then(|(_,ret)|*ret){
            let BcValue::Ref(handle)=value else{return Err(VmError::Native("E_DELEGATE_SIGNATURE: expected typed return".into()));};
            self.resolve_delegate(handle,sig)?;
        }
        Ok(())
    }
    fn resolve_delegate(&mut self,handle:u64,signature:crate::ir::delegate::DelegateSig)->Result<usize,VmError>{
        let lib=self.lib.ok_or_else(||VmError::Native("E_DELEGATE_TARGET: missing pinned library".into()))?;
        let tag=self.handles.slot(handle).and_then(|slot|slot.delegate.as_ref()).ok_or_else(||VmError::Native("E_DELEGATE_TARGET: not a current typed delegate handle".into()))?;
        if !Arc::ptr_eq(&tag.namespace,&lib.symbols().nominal_namespace)||self.symbols.is_none_or(|symbols|!Arc::ptr_eq(&symbols.nominal_namespace,&tag.namespace)){return Err(VmError::Native("E_DELEGATE_TARGET: stale delegate generation".into()));}
        let (actual,code)=delegate_definition(lib.image(),lib.program(),tag.method).ok_or_else(||VmError::Native("E_DELEGATE_TARGET: delegate target missing".into()))?;
        if tag.signature!=signature||actual!=signature{return Err(VmError::Native("E_DELEGATE_SIGNATURE: delegate signature mismatch".into()));}Ok(code)
    }
    fn stamp_task_list_provenance(&mut self,value:BcValue)->Result<(),VmError>{
        if self.symbols.is_some_and(|s|s.task_list_enabled||s.task_completion_enabled){
            let provenance=self.task_list_provenance()?;
            super::bytecode::stamp_task_list_provenance(value,provenance)?;
        }
        Ok(())
    }
    fn validate_direct_class_mut_call(&mut self,caller:usize,pc:usize,callee:usize,args:&[BcValue])->Result<(),VmError>{
        let Some(auth)=self.symbols.and_then(|s|s.class_owner.as_ref())else{return Ok(());};
        let index=u32::try_from(callee).map_err(|_|VmError::EntryOutOfRange(callee))?;
        if auth.mutables.range((index,0)..=(index,usize::MAX)).next().is_some(){
            if !auth.var_calls.contains(&(caller,pc,callee)){return Err(VmError::Native("E_WBC_CLASS_OWNER: unverified mutable class callsite".into()));}
            self.validate_class_borrows(self.handles.owner_depth,callee,args)?;
        }
        if let Some((&(_,slot),_))=auth.takes.range((index,0)..=(index,usize::MAX)).next(){
            if self.pending_class_take.is_some()||!auth.take_calls.contains(&(caller,pc,callee)){return Err(VmError::Native("E_WBC_CLASS_OWNER: unverified take class callsite".into()));}
            self.validate_class_borrows(self.handles.owner_depth,callee,args)?;
            let Some(BcValue::Ref(handle))=args.get(slot).copied()else{return Err(VmError::Native("E_WBC_CLASS_OWNER: missing take actual".into()));};
            self.pending_class_take=Some((callee,self.handles.owner_depth,handle));
        }
        Ok(())
    }
    fn clear_transferred_class_aliases(&mut self,callee:usize,args:&[BcValue],regs:&mut [BcValue]){
        // Includes failures before new-frame admission (e.g. call depth).
        if self.pending_class_take.is_some_and(|(method,depth,_)|method==callee&&depth==self.handles.owner_depth){self.pending_class_take=None;}
        self.clear_taken_class_registers(callee,args,regs);
    }
    fn reject_private_class_mut_target(&self,target:u64)->Result<(),VmError>{
        if self.symbols.is_some_and(|s|s.private_class_mut_methods.contains(&MethodHandle(target as u32))){return Err(VmError::Native("E_WBC_CLASS_OWNER: mutable class formal requires direct CallLocal".into()));}Ok(())
    }
    fn stamp_task_field_provenance(&mut self,method:usize,pc:usize,target:u64,value:BcValue)->Result<(),VmError>{
        let Some(symbols)=self.symbols.filter(|s|s.task_field_sites.contains(&(method,pc)))else{return Ok(());};
        if super::bytecode::in_task()||super::bytecode::in_coroutine_worker(){return Ok(());}
        let target_handle=u32::try_from(target).map(MethodHandle).map_err(|_|field_task_error())?;
        // Unrelated ordinary tasks remain unchanged; only an actual local
        // void worker can acquire field custody, never an ignored typed result.
        if !symbols.local_methods.contains(&target_handle)||symbols.method_outcomes.get(&target_handle)!=Some(&TaskOutcomeKind::Unit){return Ok(());}
        let root=self.handles.task_root.get_or_insert_with(||Arc::new(())).clone();
        let provenance=Arc::new(super::bytecode::TaskFieldProvenance{root,namespace:symbols.nominal_namespace.clone()});
        super::bytecode::stamp_task_field_provenance(value,target,provenance)
    }
    fn task_outcome_kind(&self, method: u64) -> Option<TaskOutcomeKind> {
        let key = MethodHandle(u32::try_from(method).ok()?);
        self.symbols?.method_outcomes.get(&key).copied()
    }

    fn begin_counted_parameter_transfer(&mut self,args:&[BcValue]){
        self.handles.pending_counted_transfer.clear();
        let depth=self.handles.owner_depth;
        let candidates=if let Some(frame)=self.handles.owner_frames.last().filter(|frame|frame.depth==depth&&!frame.temps.is_empty()){
            args.iter().filter_map(|arg|match *arg{
                BcValue::Ref(handle) if frame.temps.contains(&handle)&&matches!(self.handles.resolve(handle),Some(HostValue::LocalRcOption(_)))=>Some(handle),
                _=>None,
            }).collect::<HashSet<_>>()
        }else{HashSet::new()};
        self.handles.pending_counted_transfer=candidates;
    }
    fn enter_owner_frame(&mut self, _resumed: bool) {
        self.handles.owner_depth += 1;
        if !self.handles.pending_counted_transfer.is_empty(){
            let candidates=std::mem::take(&mut self.handles.pending_counted_transfer);
            self.handles.active_owners().transfer_candidates=candidates;
        }
    }

    fn leave_owner_frame(&mut self, result: &Result<BcValue, VmError>) {
        let escape = match result {
            Err(VmError::Suspend(_)) => return,
            Ok(BcValue::Ref(h)) | Err(VmError::Thrown(BcValue::Ref(h))) => Some(*h),
            _ => None,
        };
        let depth = self.handles.owner_depth;
        self.handles.owner_depth -= 1;
        if depth == 1 && !crate::hybrid::bytecode::in_task() {
            if let Some(handle)=escape {
                if let Some(pin)=resource::claim(BcValue::Ref(handle)){
                    self.handles.process_roots.insert(handle,pin);
                }
            }
        }
        if self.handles.owner_frames.last().is_none_or(|f| f.depth != depth) {
            return;
        }
        let frame = self.handles.owner_frames.pop().unwrap();
        for handle in frame.local_rc_lists{
            // Only the exact generation admitted by NEW is registered here.
            if self.handles.local_rc_lists.get(&handle).is_some_and(|s|s.depth==depth){
                self.handles.local_rc_lists.remove(&handle);
                self.handles.remove(handle);
            }
        }
        for handle in frame.narrow_arrays{
            // Only NEW registered the exact handle. No alias/export path
            // can transfer it; retire the weak stamp and slot once.
            if let Some(value)=self.handles.resolve(handle).cloned(){
                if self.handles.collection_stamps.retire_narrow_array(&value){
                    self.handles.remove(handle);
                }
            }
        }
        for handle in frame.scoped_callables{
            if Some(handle)==escape&&self.handles.owner_depth>0&&self.handles.scoped_callables.get(&handle).is_some_and(|tag|tag.signature.owned()){
                self.handles.scoped_callables.get_mut(&handle).unwrap().creator_depth=self.handles.owner_depth;
                self.handles.active_owners().scoped_callables.push(handle);
            }else{self.handles.remove(handle);}
        }
        for handle in frame.cooperative_views{
            if Some(handle)==escape{
                if self.handles.owner_depth>0{self.handles.active_owners().cooperative_views.push(handle);}
            }else if matches!(self.handles.resolve(handle),Some(HostValue::MemView(view)) if Rc::strong_count(view)==1){
                // release_scoped_owner preserves pinned/global references.
                // A hidden actual view alias retains its backing and therefore
                // still fails the unchanged suspension ownership check.
                self.release_scoped_owner(handle);
            }
        }
        for handle in frame.wide_pod_records{
            if Some(handle)==escape&&self.handles.owner_depth>0{
                self.handles.active_owners().wide_pod_records.push(handle);
            }else{self.handles.remove(handle);}
        }
        let transfers=frame.transferred_params;
        for handle in frame.locals.into_iter().chain(frame.temps) {
            if Some(handle) == escape {
                if self.handles.owner_depth != 0 {
                    self.handles.active_owners().temps.insert(handle);
                }
            } else {
                self.release_scoped_owner(handle);
            }
        }
        for handle in transfers{
            if Some(handle)!=escape&&self.handles.owner_depth!=0{
                // The caller registers may still contain aliases of this
                // terminal ticket. Only the exact transfer can retire them.
                self.handles.active_owners().retired_params.insert(handle);
            }
        }
    }

    fn clear_retired_parameter_claims(&mut self,args:&[BcValue],regs:&mut [BcValue]){
        // Also clear an admission whose method signature refused before entry.
        self.handles.pending_counted_transfer.clear();
        let depth=self.handles.owner_depth;
        let Some(frame)=self.handles.owner_frames.last_mut().filter(|frame|frame.depth==depth)else{return;};
        for &arg in args{
            if let BcValue::Ref(handle)=arg{
                if frame.retired_params.remove(&handle){
                    for reg in regs.iter_mut(){if *reg==arg{*reg=BcValue::Ref(0);}}
                }
            }
        }
    }

    fn end_owner_temporaries(&mut self, regs: &mut [BcValue]) -> Result<(), VmError> {
        let Some(frame) = self.handles.owner_frames.last_mut()
            .filter(|f| f.depth == self.handles.owner_depth) else { return Ok(()) };
        if frame.temps.is_empty() {
            return Ok(());
        }
        let temps = std::mem::take(&mut frame.temps);
        for reg in regs {
            if matches!(*reg, BcValue::Ref(h) if temps.contains(&h)) {
                *reg = BcValue::Ref(0);
            }
        }
        for h in temps {
            if self.handles.retire_shared_slot(h,self.handles.owner_depth)?{continue;}
            self.release_scoped_owner(h);
        }
        Ok(())
    }

    fn call_native(
        &mut self,
        method: MethodHandle,
        args: &[BcValue],
    ) -> Result<BcValue, VmError> {
        if !self.handles.local_rc_lists.is_empty(){return Err(local_rc_list_error());}
        // Native registrants receive the entire mutable table, even for a
        // nullary call. Do not expose live local narrow certified cells.
        if self.handles.collection_stamps.has_live_narrow_array(){
            return Err(VmError::Native("E_NARROW_ARRAY: live local narrow array cannot enter native callback scope".into()));
        }
        self.reject_class_host_call()?;if args.iter().any(|v|matches!(*v,BcValue::Ref(h) if self.handles.shared_classes.contains(h))){return Err(VmError::Native("E_WBC_SHARED_CLASS: native callback slot escape".into()));}for &value in args{self.reject_class_escape(value)?;self.reject_using_escape(value)?;}
        self.reject_private_class_mut_target(u64::from(method.0))?;
        if self.handles.has_nested_sum_values{for value in args{self.reject_nested_sum_escape(*value)?;}}
        if self.handles.collection_stamps.crosses_boundary(args,self.handles){return Err(VmError::Native("E_ANY_COLLECTION_IDENTITY: certified collection cannot enter native callback ABI".into()));}
        if args.iter().any(|value|matches!(value,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(h))){return Err(VmError::Native("E_WIDE_POD_ESCAPE: wide POD cannot enter host callback ABI".into()));}
        if self.lib.and_then(|lib|lib.image().method_by_handle(method)).is_some_and(|m|m.has_private_class_owner_abi()||m.has_delegate_abi()||m.has_scoped_callable_abi()||m.has_private_wide_pod_abi()||m.has_private_nominal_bound()||m.has_nested_sum_abi()||m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK)){
            return Err(VmError::Native("E_DELEGATE_ABI: internal function type cannot cross a native trampoline".into()));
        }
        let Some(natives) = self.natives.as_ref() else {
            return Err(VmError::Native(format!(
                "hybrid host: native trampoline not installed for method {}",
                method.0
            )));
        };
        let mut natives = natives.lock().map_err(|_| {
            VmError::Native("hybrid host: native registry lock poisoned".into())
        })?;
        let Some(native) = natives.get_mut(&method) else {
            return Err(VmError::Native(format!(
                "hybrid host: no registered native for method {}",
                method.0
            )));
        };
        (native.call)(args, self.handles)
    }

    fn spawn_task(
        &mut self,
        method: u64,
        args: Vec<BcValue>,
        token: Option<u64>,
        unit: &CodeUnit,
        method_codes: &HashMap<MethodHandle, u32>,
        resumable: bool,
    ) -> Option<u64> {
        self.spawn_task_inner(method, args, token, unit, method_codes, resumable, false, false)
    }

    fn spawn_pair_wait_task(
        &mut self, method: u64, args: Vec<BcValue>, unit: &CodeUnit,
        method_codes: &HashMap<MethodHandle, u32>,
    ) -> Option<u64> {
        self.spawn_task_inner(method, args, None, unit, method_codes, false, false, true)
    }

    fn spawn_detached_task(
        &mut self,
        method: u64,
        args: Vec<BcValue>,
        token: Option<u64>,
        unit: &CodeUnit,
        method_codes: &HashMap<MethodHandle, u32>,
    ) -> Option<u64> {
        self.spawn_task_inner(method, args, token, unit, method_codes, false, true, false)
    }

    fn validate_virtual_args(&self,method:MethodHandle,args:&[BcValue])->Result<(),VmError>{
        let Some(symbols)=self.symbols else{return Ok(());};
        let Some(boundary)=symbols.virtual_plan.refs.get(&method) else{return Ok(());};
        for (slot,expected) in &boundary.params{
            let value=*args.get(*slot).ok_or_else(||VmError::Native("E_VIRTUAL_SIGNATURE: virtual argument missing".into()))?;
            self.check_virtual_reference(symbols,*expected,value)?;
        }
        Ok(())
    }
    fn validate_virtual_result(&self,method:MethodHandle,value:BcValue)->Result<(),VmError>{
        let Some(symbols)=self.symbols else{return Ok(());};
        let Some(expected)=symbols.virtual_plan.refs.get(&method).and_then(|boundary|boundary.ret) else{return Ok(());};
        self.check_virtual_reference(symbols,expected,value)
    }

    fn resolve_virtual(
        &mut self,
        receiver: &BcValue,
        method: MethodHandle,
    ) -> Result<MethodHandle, VmError> {
        let BcValue::Ref(h) = receiver else {
            return Err(VmError::TypeFault {
                expected: RegType::Ref,
                found: receiver.reg_type(),
            });
        };
        let symbols = self.symbols.ok_or_else(|| {
            VmError::Native("hybrid host: virtual dispatch requires image symbols".into())
        })?;
        let mut ty = self.handles.type_of(*h).unwrap_or(TypeHandle(0));
        let Some(HostValue::Obj(obj))=self.handles.resolve(*h) else{
            return Err(VmError::Native("E_VIRTUAL_SIGNATURE: receiver is not a live object".into()));
        };
        {
            if symbols.virtual_plan.strict&&obj.wbc_nominal.is_none(){
                return Err(VmError::Native("E_VIRTUAL_SIGNATURE: verified virtual receiver requires pinned nominal identity".into()));
            }
            if let Some((namespace, type_id)) = &obj.wbc_nominal {
                if !Arc::ptr_eq(namespace, &symbols.nominal_namespace) {
                    return Err(VmError::Native("virtual dispatch: stale object nominal identity".into()));
                }
                let actual = TypeHandle(*type_id);
                if symbols.type_def(actual).is_none_or(|def| def.kind != TypeKind::Class)
                    || (ty.0 != 0 && ty != actual)
                {
                    return Err(VmError::Native("virtual dispatch: inconsistent object nominal identity".into()));
                }
                ty = actual;
            } else if ty.0 == 0 {
                // Only uniquely named, untagged legacy host objects can be
                // resolved this way; duplicate module names fail closed.
                if let Some(found) = symbols.type_by_name(&obj.borrow().name) {
                    ty = found;
                }
            }
        }
        symbols.resolve_virtual(ty, method)
    }

    fn authorize_new_object(&self,method:usize,ty:TypeHandle)->Result<(),VmError>{
        if let Some(symbols)=self.symbols { symbols.private_fields.check_constructor(method,ty)?; }
        Ok(())
    }
    fn authorize_field(&self,method:usize,object:u64,field:FieldHandle)->Result<(),VmError>{
        self.authorize_class_field(method,object,field)
    }

    fn new_local_rc_list(&mut self,method:usize,pc:usize,nominal:TypeHandle)->Result<u64,VmError>{
        let symbols=self.exact_local_rc_list_symbols()?;
        if symbols.local_rc_list_sites.get(&(method,pc))!=Some(&nominal){return Err(local_rc_list_error());}
        let depth=self.handles.owner_depth;
        if depth==0||super::bytecode::in_task()||self.worker_globals.is_some(){return Err(local_rc_list_error());}
        let namespace=symbols.nominal_namespace.clone();
        self.handles.local_rc_lists.try_reserve(1).map_err(|_|local_rc_list_error())?;
        self.handles.active_owners().local_rc_lists.try_reserve(1).map_err(|_|local_rc_list_error())?;
        let handle=self.handles.insert(HostValue::list(Vec::new()),TypeHandle(0));
        if handle==0{return Err(local_rc_list_error());}
        self.handles.local_rc_lists.insert(handle,LocalRcListStamp{nominal,namespace,depth});
        self.handles.active_owners().local_rc_lists.push(handle);
        Ok(handle)
    }
    fn new_shared_collection(&mut self,method:usize,pc:usize,desc:u32)->Result<u64,VmError>{self.shared_collection_new(method,pc,desc)}
    fn call_shared_collection(&mut self,method:usize,pc:usize,desc:u32,args:&[BcValue])->Result<BcValue,VmError>{self.shared_collection_call(method,pc,desc,args)}
    fn shared_collection_param(&mut self,method:usize,pc:usize,desc:u32,h:u64)->Result<(),VmError>{self.shared_collection_param_checked(method,pc,desc,h)}
    fn shared_collection_return(&mut self,method:usize,pc:usize,desc:u32,h:u64)->Result<u64,VmError>{self.shared_collection_return_checked(method,pc,desc,h)}
    fn shared_collection_global_type(&mut self,method:usize,pc:usize,desc:u32,h:u64)->Result<(),VmError>{self.shared_collection_global_type_checked(method,pc,desc,h)}
    fn shared_collection_global_get(&mut self,method:usize,pc:usize,slot:u32)->Result<u64,VmError>{self.shared_collection_global_read(method,pc,slot)}
    fn shared_collection_global_set(&mut self,method:usize,pc:usize,slot:u32,h:u64)->Result<(),VmError>{self.shared_collection_global_write(method,pc,slot,h)}
    fn move_shared_class(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<u64,VmError>{self.shared_move(method,pc,source,ty)}
    fn release_maybe_moved_class(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<(),VmError>{self.shared_release_maybe(method,pc,source,ty)}
    fn new_shared_class(&mut self,method:usize,pc:usize,ty:TypeHandle)->Result<u64,VmError>{self.shared_new(method,pc,ty)}
    fn bind_shared_class(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<u64,VmError>{self.shared_bind(method,pc,source,ty)}
    fn release_shared_class(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<(),VmError>{self.shared_release(method,pc,source,ty)}
    fn get_shared_class_field(&mut self,method:usize,pc:usize,source:u64,field:FieldHandle)->Result<u64,VmError>{self.shared_get_field(method,pc,source,field)}
    fn get_shared_class_rc(&mut self,method:usize,pc:usize,source:u64,ty:TypeHandle)->Result<u64,VmError>{self.shared_get_rc(method,pc,source,ty)}
    fn scalar_spill_layout(&self,method:usize)->Option<Arc<[u8]>>{self.symbols?.scalar_spills.get(&method).cloned()}
    fn new_class_owner(&mut self,method:usize,pc:usize,ty:TypeHandle)->Result<u64,VmError>{self.create_class_owner(method,pc,ty)}
    fn release_lexical_class(&mut self,handle:u64)->Result<(),VmError>{self.release_class_owner(handle)}
    fn validate_field_input(&mut self,object:u64,field:FieldHandle,value:BcValue)->Result<(),VmError>{self.validate_class_field_input(object,field,value)}
    fn new_object(&mut self, ty: TypeHandle) -> Result<u64, VmError> {
        let def = self
            .symbols
            .and_then(|s| s.type_def(ty))
            .ok_or_else(|| VmError::Native(format!("unknown type handle {}", ty.0)))?;
        if def.kind == TypeKind::Struct {
            if let Some(required)=self.symbols.and_then(|s|s.private_pod_shapes.get(&ty)).copied(){
                if self.handles.owner_depth==0&&self.symbols.is_some_and(|s|s.private_pod_trees.contains(&ty)){return Err(VmError::Native("E_WIDE_POD_SIGNATURE: private POD construction requires a frame".into()));}
                let record = crate::value::WideLocalRecord::new(required)
                    .ok_or_else(|| VmError::Native("invalid wide local record size".into()))?;
                let namespace=self.symbols.ok_or_else(||VmError::Native("missing wide POD namespace".into()))?.nominal_namespace.clone();
                let handle=self.handles.insert(HostValue::WideRecord(Box::new(record)),ty);
                self.handles.wide_pod_namespaces.insert(handle,namespace);
                if self.handles.owner_depth>0{self.handles.active_owners().wide_pod_records.push(handle);}
                return Ok(handle);
            }
            if def.layout.size_bytes>16{return Err(VmError::Native("invalid wide local record layout".into()));}
            return Ok(self.handles.insert(HostValue::Record([0u32; 4]), ty));
        }
        if def.kind != TypeKind::Class {
            return Err(VmError::Native("new object requires a class type".into()));
        }
        let fields = def
            .fields
            .iter()
            .map(|f| {
                let reg = type_ref_to_reg(&f.ty);
                (f.name.clone(), Self::default_field_value(reg))
            })
            .collect();
        let obj = Obj {
            key: def.name.clone(),
            name: crate::hybrid::container::schema_type_map::display(&def.name).to_owned(),
            fields,
        };
        let namespace = self.symbols.expect("checked object symbols").nominal_namespace.clone();
        let handle = self.handles.insert(HostValue::wbc_obj(obj, namespace, ty.0), ty);
        if super::bytecode::in_coroutine_worker(){
            if let Some(HostValue::Obj(cell))=self.handles.resolve(handle){
                let (key,weak)=(Rc::as_ptr(cell) as usize,Rc::downgrade(cell));self.handles.affine_objects.insert(key,weak);
            }
        }
        Ok(handle)
    }

    fn get_field(&mut self, object: u64, field: FieldHandle) -> Result<BcValue, VmError> {
        self.validate_shared_field_read(object,field)?;
        if let Some(value)=self.validate_class_get(object,field)?{return Ok(value);}
        let field_ty = self
            .symbols
            .and_then(|s| s.field_type(field))
            .unwrap_or(RegType::Ref);
        let (field_owner, name) = self
            .symbols
            .and_then(|s| s.field_name(field))
            .ok_or_else(|| VmError::Native(format!("unknown field handle {}", field.0)))?
            .clone();
        if let Some(symbols)=self.symbols.filter(|s|s.task_field_slots.contains(&field)){
            let (raw,pin)={
                let cell=exact_task_field_owner(self.handles,symbols,object,field_owner)?;
                let borrowed=cell.try_borrow().map_err(|_|field_task_error())?;
                let Some(HostValue::WbcFieldTask(task))=borrowed.get(&name)else{return Err(field_task_error());};
                let raw=task.raw;exact_field_task(BcValue::Ref(raw),self.handles,symbols)?;
                (raw,task.pin.clone())
            };
            if self.handles.owner_depth==0{self.handles.process_roots.insert(raw,pin);}else{resource::handoff(Some(pin));}
            return Ok(BcValue::Ref(raw));
        }
        if let Some((symbols,kind))=self.symbols.and_then(|s|s.channel_fields.get(&field).copied().map(|kind|(s,kind))){
            let (raw,pin)={
                let cell=exact_channel_owner(self.handles,symbols,object,field_owner)?;
                let borrowed=cell.try_borrow().map_err(|_|field_channel_error())?;
                let Some(HostValue::WbcFieldChannel(channel))=borrowed.get(&name)else{return Err(field_channel_error())};
                let raw=channel.raw;exact_field_channel(BcValue::Ref(raw),symbols,kind)?;
                (raw,channel.pin.clone())
            };
            if self.handles.owner_depth==0{self.handles.process_roots.insert(raw,pin);}else{resource::handoff(Some(pin));}
            return Ok(BcValue::Ref(raw));
        }
        if let Some(HostValue::WideRecord(record))=self.handles.resolve(object){
            let symbols=self.symbols.ok_or_else(||VmError::Native("E_POD_TREE: missing pinned symbols".into()))?;
            let definition=field_def_for(symbols,field)?;
            if let TypeRef::Ref(child)=definition.ty{
                if self.handles.owner_depth==0||self.handles.type_of(object)!=Some(field_owner)||self.handles.wide_pod_namespaces.get(&object).is_none_or(|n|!Arc::ptr_eq(n,&symbols.nominal_namespace)){
                    return Err(VmError::Native("E_POD_TREE: foreign parent".into()));
                }
                let shape=symbols.private_pod_shapes.get(&child).copied().ok_or_else(||VmError::Native("E_POD_TREE: unverified child descriptor".into()))?;
                let parent=symbols.private_pod_shapes.get(&field_owner).copied().ok_or_else(||VmError::Native("E_POD_TREE: unverified parent descriptor".into()))?;
                if !record.matches_shape(parent)||definition.size as usize!=shape.words*4||definition.offset%4!=0{return Err(VmError::Native("E_POD_TREE: malformed child interval".into()));}
                let child_record=record.child((definition.offset/4)as usize,shape).ok_or_else(||VmError::Native("E_POD_TREE: unsealed parent or child interval".into()))?;
                let ns=symbols.nominal_namespace.clone();
                let out=self.handles.insert(HostValue::WideRecord(Box::new(child_record)),child);
                self.handles.wide_pod_namespaces.insert(out,ns);
                self.handles.active_owners().wide_pod_records.push(out);
                return Ok(BcValue::Ref(out));
            }
        }
        let slot = {
            let value = self
                .handles
                .resolve(object)
                .ok_or(VmError::NullReference)?;
            match value {
                HostValue::Obj(obj) => obj
                    .borrow()
                    .get(&name)
                    .cloned()
                    .ok_or_else(|| VmError::Native(format!("object has no field `{name}`")))?,
                HostValue::WideRecord(record) => {
                    if self.symbols.zip(self.handles.wide_pod_namespaces.get(&object)).is_none_or(|(symbols,namespace)|!Arc::ptr_eq(namespace,&symbols.nominal_namespace)){return Err(VmError::Native("E_WIDE_POD_SIGNATURE: foreign wide record namespace".into()));}
                    if self.handles.type_of(object) != Some(field_owner) {
                        return Err(VmError::Native("wide record exact nominal field mismatch".into()));
                    }
                    let symbols = self.symbols.ok_or_else(|| VmError::Native("wide record field requires symbols".into()))?;
                    let definition = field_def_for(symbols, field)?;
                    if !matches!(definition.size,4|8) || definition.offset % definition.size != 0 {
                        return Err(VmError::Native("invalid wide record field interval".into()));
                    }
                    let word = record.get((definition.offset / 4) as usize,(definition.size / 4) as usize)
                        .ok_or_else(|| VmError::Native("wide record field read before complete initialization".into()))?;
                    match (definition.ty,definition.size) {
                        (TypeRef::I32,4) => HostValue::Int(i64::from(word as i32)),
                        (TypeRef::U32,4) => HostValue::UInt(word),
                        (TypeRef::F32,4) => HostValue::Float(f64::from(f32::from_bits(word as u32))),
                        (TypeRef::I64,8) => HostValue::Int(word as i64),
                        (TypeRef::U64,8) => HostValue::UInt(word),
                        _ => return Err(VmError::Native("invalid wide record field kind".into())),
                    }
                }
                HostValue::Record(bits) => {
                    let symbols = self
                        .symbols
                        .ok_or_else(|| VmError::Native("record field access requires symbols".into()))?;
                    let field_def = field_def_for(symbols, field)?;
                    if matches!(field_def.ty, TypeRef::FixedArray(..)) {
                        return Err(VmError::Native("inline array requires a checked index".into()));
                    }
                    let words = field_words(&field_def)?;
                    unpack_typed_record(bits, &field_def.ty, words, symbols)?
                }
                _ => {
                    return Err(VmError::Native(
                        "field access is only supported on object references".into(),
                    ))
                }
            }
        };
        Ok(host_field_to_bc(slot, field_ty, self.handles))
    }

    fn set_field(
        &mut self,
        object: u64,
        field: FieldHandle,
        value: BcValue,
    ) -> Result<(), VmError> {
        self.reject_local_narrow_array_boundary(&[value])?;
        if matches!(value,BcValue::Ref(h) if self.handles.shared_classes.is_collection(h)){return Err(VmError::Native("E_WBC_CLASS_COLLECTION_OWNER: ordinary field storage refused".into()));}
        if self.class_set_field(object,field,value)?{return Ok(());}
        self.check_shared_field_cycle(object,field,value)?;
        self.reject_using_escape(value)?;
        self.reject_nested_sum_escape(value)?;
        if super::bytecode::in_coroutine_worker(){
            if let (Some(HostValue::Obj(target)),BcValue::Ref(h))=(self.handles.resolve(object),value){
                if let Some(candidate@HostValue::Obj(_))=self.handles.resolve(h){
                    if !affine_frame::can_set_object(self,target,candidate){return Err(VmError::Native("E_WBC_AFFINE_FRAME: cyclic, foreign or unproved local object graph".into()));}
                }
            }
        }
        if self.handles.collection_stamps.crosses_boundary(&[value],self.handles){return Err(VmError::Native("E_ANY_COLLECTION_IDENTITY: certified collection cannot enter object field storage".into()));}
        if matches!(value,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(&h))&&!matches!(self.handles.resolve(object),Some(HostValue::WideRecord(_))){return Err(VmError::Native("E_WIDE_POD_ESCAPE: private POD record cannot be stored in unrelated fields".into()));}
        let (field_owner, name) = self
            .symbols
            .and_then(|s| s.field_name(field))
            .ok_or_else(|| VmError::Native(format!("unknown field handle {}", field.0)))?
            .clone();
        if let Some(symbols)=self.symbols.filter(|s|s.task_field_slots.contains(&field)){
            let pin=exact_field_task(value,self.handles,symbols)?;
            let BcValue::Ref(raw)=value else{return Err(field_task_error());};
            let cell=exact_task_field_owner(self.handles,symbols,object,field_owner)?;
            let mut borrowed=cell.try_borrow_mut().map_err(|_|field_task_error())?;
            let slot=borrowed.get_mut(&name).ok_or_else(field_task_error)?;
            if field_def_for(symbols,field)?.access==crate::hybrid::image::FieldAccess::Readonly&&!matches!(slot,HostValue::Void){return Err(field_task_error());}
            *slot=HostValue::WbcFieldTask(Rc::new(WbcFieldTask{raw,pin}));return Ok(());
        }
        if let Some((symbols,kind))=self.symbols.and_then(|s|s.channel_fields.get(&field).copied().map(|kind|(s,kind))){
            let pin=exact_field_channel(value,symbols,kind)?;
            let BcValue::Ref(raw)=value else{return Err(field_channel_error())};
            let cell=exact_channel_owner(self.handles,symbols,object,field_owner)?;
            let mut borrowed=cell.try_borrow_mut().map_err(|_|field_channel_error())?;
            let slot=borrowed.get_mut(&name).ok_or_else(field_channel_error)?;
            if field_def_for(symbols,field)?.access==crate::hybrid::image::FieldAccess::Readonly&&!matches!(slot,HostValue::Void){return Err(field_channel_error());}
            *slot=HostValue::WbcFieldChannel(Rc::new(WbcFieldChannel{raw,pin}));
            return Ok(());
        }
        // Never silently turn a raw process Channel into Void in an untyped
        // field. Older broken field images fail explicitly; direct channels stay unchanged.
        if matches!(value,BcValue::Ref(raw) if (raw>>32)as u32==WBC_CHANNEL_HANDLE_TAG){return Err(field_channel_error());}
        if matches!(value,BcValue::Ref(raw) if (raw>>32)as u32==super::bytecode::WBC_TASK_HANDLE_TAG){return Err(field_task_error());}

        if matches!(self.handles.resolve(object), Some(HostValue::WideRecord(_))) {
            if self.symbols.zip(self.handles.wide_pod_namespaces.get(&object)).is_none_or(|(symbols,namespace)|!Arc::ptr_eq(namespace,&symbols.nominal_namespace)){return Err(VmError::Native("E_WIDE_POD_SIGNATURE: foreign wide record namespace".into()));}
            if self.handles.type_of(object) != Some(field_owner) {
                return Err(VmError::Native("wide record exact nominal field mismatch".into()));
            }
            let symbols = self.symbols.ok_or_else(|| VmError::Native("wide record field requires symbols".into()))?;
            let definition = field_def_for(symbols, field)?;
            if let TypeRef::Ref(child)=definition.ty{
                let shape=symbols.private_pod_shapes.get(&child).copied().ok_or_else(||VmError::Native("E_POD_TREE: missing child descriptor".into()))?;
                let BcValue::Ref(handle)=value else{return Err(VmError::Native("E_POD_TREE: expected exact sealed child".into()));};
                if self.handles.type_of(handle)!=Some(child)||self.handles.wide_pod_namespaces.get(&handle).is_none_or(|ns|!Arc::ptr_eq(ns,&symbols.nominal_namespace))||definition.size as usize!=shape.words*4||definition.offset%4!=0{
                    return Err(VmError::Native("E_POD_TREE: wrong nominal, foreign or malformed child".into()));
                }
                let Some(HostValue::WideRecord(child_record))=self.handles.resolve(handle)else{return Err(VmError::Native("E_POD_TREE: raw equal-size child is not sealed".into()));};
                let copy=(**child_record).clone();
                let Some(HostValue::WideRecord(parent))=self.handles.resolve_mut(object)else{return Err(VmError::NullReference);};
                parent.set_child((definition.offset/4)as usize,shape,&copy).ok_or_else(||VmError::Native("E_POD_TREE: unsealed, duplicate or invalid child initialization".into()))?;
                return Ok(());
            }
            if !matches!(definition.size,4|8) || definition.offset % definition.size != 0 {
                return Err(VmError::Native("invalid wide record field interval".into()));
            }
            let word = match (&definition.ty,definition.size,value) {
                (TypeRef::I32 | TypeRef::U32,4,BcValue::I32(word)) => u64::from(word as u32),
                (TypeRef::F32,4,BcValue::F64(word)) => u64::from((word as f32).to_bits()),
                (TypeRef::I64 | TypeRef::U64,8,BcValue::I64(word)) => word as u64,
                _ => return Err(VmError::Native("wide record field register kind mismatch".into())),
            };
            let Some(HostValue::WideRecord(record)) = self.handles.resolve_mut(object) else { return Err(VmError::NullReference); };
            let words = [word as u32,(word >> 32) as u32];
            record.set((definition.offset / 4) as usize,&words[..(definition.size / 4) as usize])
                .ok_or_else(|| VmError::Native("wide record field already initialized or out of bounds".into()))?;
            return Ok(());
        }
        let is_record = matches!(
            self.handles.resolve(object),
            Some(HostValue::Record(_))
        );
        let record_write = if is_record {
            let symbols = self
                .symbols
                .ok_or_else(|| VmError::Native("record field write requires symbols".into()))?;
            let field_def = field_def_for(symbols, field)?;
            if matches!(field_def.ty, TypeRef::FixedArray(..)) {
                return Err(VmError::Native("inline array requires a checked index".into()));
            }
            let host = bc_to_typed_host(value, &field_def.ty, self.handles)?;
            Some((field_def, host))
        } else {
            None
        };
        let class_value = if is_record {
            None
        } else {
            Some(bc_to_host(value, self.handles))
        };
        let slot = self
            .handles
            .resolve_mut(object)
            .ok_or(VmError::NullReference)?;
        match slot {
            HostValue::Obj(obj) => {
                let host_value = class_value
                    .ok_or_else(|| VmError::Native("object field write expected object receiver".into()))?;
                let mut borrow = obj.borrow_mut();
                if let Some(existing) = borrow.get_mut(&name) {
                    *existing = host_value;
                } else {
                    borrow.fields.push((name.clone(), host_value));
                }
            }
            HostValue::Record(bits) => {
                let symbols = self
                    .symbols
                    .ok_or_else(|| VmError::Native("record field write requires symbols".into()))?;
                let (field_def, host_value) = record_write.ok_or_else(|| {
                    VmError::Native("record field write expected record receiver".into())
                })?;
                let words = field_words(&field_def)?;
                pack_typed_record(bits, &field_def.ty, words, host_value, symbols)?;
            }
            _ => {
                return Err(VmError::Native(
                    "field access is only supported on object references".into(),
                ))
            }
        }
        self.mark_class_field_initialized(object,field);
        self.mark_shared_initialized(object,field)?;
        Ok(())
    }

    fn intern_any_i64_literal(&mut self,value:i64)->Result<u64,VmError>{
        if super::bytecode::in_task()||self.worker_globals.is_some(){
            return Err(VmError::Native("E_WBC_ANY_LITERAL: worker literal owner unsupported".into()));
        }
        self.handles.intern_any_i64_literal(value)
    }

    fn intern_string(&mut self, value: &str) -> Result<u64, VmError> {
        Ok(self.handles.intern_string(value))
    }

    fn intern_bytes(&mut self, value: &[u8]) -> Result<u64, VmError> {
        Ok(self
            .handles
            .insert(HostValue::bytes(value.to_vec()), TypeHandle(0)))
    }


    fn suspend_check(&self,regs:&[BcValue])->Result<bool,VmError>{
        affine_frame::measure(self,regs)?;
        Ok(self.can_suspend_regs(regs))
    }
    fn can_suspend_regs(&self, regs:&[BcValue])->bool{
        if self.handles.owner_frames.iter().any(|frame|!frame.narrow_arrays.is_empty())||self.handles.collection_stamps.crosses_narrow_boundary(regs,self.handles){return false;}
        if !self.handles.local_rc_lists.is_empty(){return false;}
        if self.packed_live()||!self.handles.using_leases.is_empty()||regs.iter().any(|v|using_resource::is_lease(*v)||packed_wbc::is_private(*v)){return false;}
        if self.handles.has_nested_sum_values&&regs.iter().any(|v|self.reject_nested_sum_escape(*v).is_err()){return false;}
        if affine_frame::can_park(self,regs){return true;}
        let mut byte_slots=HashSet::new();
        let mut byte_capacity=0usize;
        regs.iter().all(|value| match value {
            BcValue::Ref(0) => true,
            BcValue::Ref(handle) if wbc_process_handle(*handle) || self.is_wbc_method_ref(*handle) => true,
            BcValue::Ref(handle) => self.handles.resolve(*handle).is_some_and(|resolved| {
                if let HostValue::Bytes(cell)=resolved{
                    if self.handles.slot(*handle).is_none_or(|slot|slot.pinned||slot.ty!=TypeHandle(0))||Rc::strong_count(cell)!=1{return false;}
                    let Ok(buffer)=cell.try_borrow()else{return false;};
                    if buffer.capacity()>1_048_576{return false;}
                    if byte_slots.insert(*handle){byte_capacity=byte_capacity.saturating_add(buffer.capacity());}
                    return byte_capacity<=8*1_048_576;
                }
                matches!(
                    resolved,
                    HostValue::Void
                        | HostValue::Bool(_)
                        | HostValue::Int(_)
                        | HostValue::UInt(_)
                        | HostValue::Float(_)
                        | HostValue::WideTaskOutcome(_)
                        | HostValue::Str(_)
                        | HostValue::Arc(_)
                        | HostValue::CancellationToken(_)
                )
            }),
            _ => true,
        })
    }

    fn call_builtin(&mut self,builtin:u32,args:&[BcValue])->Result<BcValue,VmError>{
        if super::local_rc_list::builtin(builtin){return self.local_rc_list_builtin(builtin,args);}
        if args.iter().any(|v|matches!(v,BcValue::Ref(h) if self.handles.local_rc_lists.contains_key(h))){return Err(local_rc_list_error());}
        // Special host branches precede the ordinary collection guard; guard
        // narrow local carriers here before any host effect or ownership change.
        if self.handles.collection_stamps.crosses_narrow_boundary(args,self.handles)
            && !(super::bytecode::BUILTIN_NARROW_ARRAY_NEW..=super::bytecode::BUILTIN_U16_ARRAY_GET).contains(&builtin)
            && !self.handles.collection_stamps.guard(builtin,args,self.handles){
            return Err(VmError::Native("E_NARROW_ARRAY: local narrow array host escape refused".into()));
        }
        self.validate_shared_builtin(builtin,args)?;
        for &value in args{self.reject_class_escape(value)?;}
        if let Some(op)=crate::ir::packed_wbc::Op::decode(builtin){return self.packed_builtin(op,args);}
        if using_resource::is_builtin(builtin){return self.using_builtin(builtin,args);}
        if task_list::is_builtin(builtin){return self.task_list_builtin(builtin,args);}
        if super::bytecode::in_coroutine_worker(){
            if builtin==BUILTIN_BYTES_NEW&&!matches!(args,[BcValue::I64(n)] if (0..=1_048_576).contains(n)){return Err(VmError::Native("E_WBC_COROUTINE_FUEL: byte buffer exceeds bounded step admission".into()));}
            if builtin==BUILTIN_BYTES_FROM_STRING&&!matches!(args,[BcValue::Ref(h)] if matches!(self.handles.resolve(*h),Some(HostValue::Str(s)) if s.len()<=1_048_576)){return Err(VmError::Native("E_WBC_COROUTINE_FUEL: byte conversion exceeds bounded step admission".into()));}
        }

        if (super::bytecode::BUILTIN_NET_TLS_RAW_CLIENT_CONFIG..=super::bytecode::BUILTIN_NET_TLS_RAW_CLOSE_SESSION).contains(&builtin){
            #[cfg(not(target_arch = "wasm32"))]
            {
                use crate::raw_tls_host::RawTlsOp;
                use RawTlsOp::*;
                let bad=||VmError::Native("E_TLS_HOST_ARGUMENT: invalid typed raw TLS operation arguments".into());
                if super::bytecode::in_task(){return Err(VmError::Native("E_TLS_HOST_OWNER: raw TLS currently requires the ordinary root coordinator".into()));}
                let op=RawTlsOp::from_builtin(builtin).ok_or_else(bad)?;
                // Only exact carriers, never generic bc_to_host or arbitrary Ref.
                let values=match (op,args){
                    (ClientConfig,[BcValue::Ref(h)])=>{
                        let Some(HostValue::Bytes(owner))=self.handles.resolve(*h)else{return Err(bad());};
                        vec![HostValue::Bytes(owner.clone())]
                    }
                    (OpenClient,[BcValue::I64(id),BcValue::Ref(h)])=>{
                        let Some(HostValue::Str(name))=self.handles.resolve(*h)else{return Err(bad());};
                        vec![HostValue::Int(*id),HostValue::Str(name.clone())]
                    }
                    (Feed|Drain|Write|Read,[BcValue::I64(id),BcValue::Ref(h),BcValue::I64(offset),BcValue::I64(count)])=>{
                        let Some(HostValue::Bytes(owner))=self.handles.resolve(*h)else{return Err(bad());};
                        vec![HostValue::Int(*id),HostValue::Bytes(owner.clone()),HostValue::Int(*offset),HostValue::Int(*count)]
                    }
                    (CloseConfig|Status|CloseNotify|TransportEof|CloseSession,[BcValue::I64(id)])=>vec![HostValue::Int(*id)],
                    _=>return Err(bad()),
                };
                let net=self.net.as_ref().ok_or_else(||VmError::Native("E_TLS_HOST_OWNER: network registry unavailable".into()))?;
                // Arc clone ends the shared network lock before any provider work.
                let raw={net.lock().map_err(|_|bad())?.raw_tls_host(op==ClientConfig)};
                let result=raw.map_or(-2,|host|host.call(op,&values));
                return if op.returns_handle(){Ok(BcValue::I64(result))}else{Ok(BcValue::I32(i32::try_from(result).map_err(|_|bad())?))};
            }
            #[cfg(target_arch = "wasm32")]
            {return Err(VmError::Native("E_TLS_HOST_UNSUPPORTED: raw TLS unavailable in WebAssembly".into()));}
        }

        use super::bytecode::{BUILTIN_NET_MONOTONIC_MS,BUILTIN_NET_TCP_AWAIT_READY,BUILTIN_NET_TCP_OPEN_START,BUILTIN_NET_TCP_OPEN_FINISH,BUILTIN_NET_TCP_SEND_WINDOW,BUILTIN_NET_TCP_RECV_INTO};
        if (BUILTIN_NET_MONOTONIC_MS..=BUILTIN_NET_TCP_RECV_INTO).contains(&builtin) {
            #[cfg(any(unix,windows))]
            {
                let bad=||VmError::Native("E_TCP_AWAIT: invalid exact network arguments".into());
                if builtin==BUILTIN_NET_MONOTONIC_MS {if !args.is_empty(){return Err(bad());}return Ok(BcValue::I64(super::bytecode::monotonic_ms()));}
                let net=self.net.as_ref().ok_or_else(||VmError::Native("WBC network registry unavailable".into()))?;
                let domain=self.socket_domain.as_ref().ok_or_else(||VmError::Native("WBC socket domain unavailable".into()))?;
                if builtin==BUILTIN_NET_TCP_AWAIT_READY {
                    let [BcValue::I64(id),BcValue::I32(interest),BcValue::I64(deadline),token@BcValue::Ref(_)]=args else{return Err(bad());};
                    let value=super::bytecode::create_socket_readiness(domain,*id,*interest,*deadline,*token)?;
                    self.stamp_task_list_provenance(value)?;
                    return Ok(value);
                }
                let cooperative=super::bytecode::in_coroutine_worker();
                return match (builtin,args) {
                    (BUILTIN_NET_TCP_OPEN_START,[BcValue::Ref(h),BcValue::I32(ms)])=>{
                        if cooperative{return Err(VmError::Native("E_TCP_AWAIT: connect admission belongs to the coordinator".into()));}
                        let Some(HostValue::Str(addr))=self.handles.resolve(*h)else{return Err(bad());};
                        Ok(BcValue::I64(net.lock().map_err(|_|bad())?.tcp_open_start(addr,*ms)))
                    }
                    (BUILTIN_NET_TCP_OPEN_FINISH,[BcValue::I64(id)])=>{
                        if cooperative{return Err(VmError::Native("E_TCP_AWAIT: connect completion belongs to the coordinator".into()));}
                        Ok(BcValue::I32(net.lock().map_err(|_|bad())?.tcp_open_finish(*id)))
                    }
                    (BUILTIN_NET_TCP_SEND_WINDOW|BUILTIN_NET_TCP_RECV_INTO,[BcValue::I64(id),BcValue::Ref(h),BcValue::I64(offset),BcValue::I64(count)])=>{
                        let Some(HostValue::Bytes(owner))=self.handles.resolve(*h)else{return Err(bad());};
                        let (Ok(offset),Ok(count))=(usize::try_from(*offset),usize::try_from(*count))else{return Ok(BcValue::I32(-2));};
                        if count>i32::MAX as usize||(cooperative&&count>1_048_576){return Ok(BcValue::I32(-2));}
                        let Some(end)=offset.checked_add(count)else{return Ok(BcValue::I32(-2));};
                        let outcome=if builtin==BUILTIN_NET_TCP_RECV_INTO {
                            let Ok(mut bytes)=owner.try_borrow_mut()else{return Ok(BcValue::I32(-2));};
                            let Some(window)=bytes.get_mut(offset..end)else{return Ok(BcValue::I32(-2));};
                            if cooperative{domain.recv(*id,window)}else{net.lock().map_err(|_|bad())?.tcp_recv_into(*id,window)}
                        }else{
                            let Ok(bytes)=owner.try_borrow()else{return Ok(BcValue::I32(-2));};
                            let Some(window)=bytes.get(offset..end)else{return Ok(BcValue::I32(-2));};
                            if cooperative{domain.send(*id,window)}else{net.lock().map_err(|_|bad())?.tcp_send_bytes(*id,window)}
                        };
                        Ok(BcValue::I32(match outcome {Ok(0) if builtin==BUILTIN_NET_TCP_SEND_WINDOW&&count!=0=>-2,Ok(n)=>n,Err(_)=>-2}))
                    }
                    _=>Err(bad())
                };
            }
            #[cfg(not(any(unix,windows)))]
            {return Err(VmError::Native("E_TCP_AWAIT: OS readiness unsupported".into()));}
        }

        if matches!(builtin,BUILTIN_OWNER_BIND|BUILTIN_OWNER_RELEASE)&&args.first().is_some_and(|v|self.is_task_list(*v)){
            self.task_list_resolve(*args.first().unwrap())?;
            for &value in &args[1..]{self.reject_using_escape(value)?;}
        }else{for &value in args{self.reject_using_escape(value)?;}}
        if self.handles.has_nested_sum_values{for value in args{self.reject_nested_sum_escape(*value)?;}}
        use super::bytecode::{BUILTIN_TYPED_COLLECTION_NEW,BUILTIN_TYPED_COLLECTION_ERASE,BUILTIN_TYPED_COLLECTION_RESTORE};
        if matches!(builtin,super::bytecode::BUILTIN_CHANNEL_CREATE_FIELD_I64|super::bytecode::BUILTIN_CHANNEL_CREATE_FIELD_STRING){
            let [BcValue::I32(capacity)]=args else{return Err(field_channel_error())};
            let kind=if builtin==super::bytecode::BUILTIN_CHANNEL_CREATE_FIELD_I64{super::channel_field::Kind::I64}else{super::channel_field::Kind::String};
            let symbols=self.symbols.filter(|s|s.channel_fields.values().any(|actual|*actual==kind)).ok_or_else(field_channel_error)?;
            let raw=create_wbc_channel_with_identity((*capacity).max(1)as usize,Some((symbols.nominal_namespace.clone(),kind)))?;
            if self.handles.owner_depth==0{if let Some(pin)=resource::claim(BcValue::Ref(raw)){self.handles.process_roots.insert(raw,pin);}}
            return Ok(BcValue::Ref(raw));
        }

        use super::bytecode::{BUILTIN_NARROW_ARRAY_NEW,BUILTIN_I8_ARRAY_PUSH,BUILTIN_I8_ARRAY_GET,BUILTIN_I16_ARRAY_PUSH,BUILTIN_I16_ARRAY_GET,BUILTIN_U8_ARRAY_PUSH,BUILTIN_U8_ARRAY_GET,BUILTIN_U16_ARRAY_PUSH,BUILTIN_U16_ARRAY_GET};
        if (BUILTIN_NARROW_ARRAY_NEW..=BUILTIN_U16_ARRAY_GET).contains(&builtin){
            use crate::ir::erased_collection::Descriptor;
            let invalid=||VmError::Native("E_NARROW_ARRAY: exact local narrow array or range required".into());
            if builtin==BUILTIN_NARROW_ARRAY_NEW{
                let [BcValue::I32(code)]=args else{return Err(invalid());};
                if self.handles.owner_depth==0||super::bytecode::in_coroutine_worker(){return Err(invalid());}
                let descriptor=u16::try_from(*code).ok().and_then(Descriptor::from_code).filter(|d|d.narrow_array()).ok_or_else(invalid)?;
                self.handles.active_owners().narrow_arrays.try_reserve(1).map_err(|_|invalid())?;
                let value=self.handles.collection_stamps.create_narrow_array(descriptor).ok_or_else(invalid)?;
                let handle=self.handles.insert(value,TypeHandle(0));
                if handle==0{return Err(invalid());}
                self.handles.active_owners().narrow_arrays.push(handle);
                return Ok(BcValue::Ref(handle));
            }
            let (code,push)=match builtin{
                BUILTIN_I8_ARRAY_PUSH=>(33,true),BUILTIN_I8_ARRAY_GET=>(33,false),
                BUILTIN_I16_ARRAY_PUSH=>(49,true),BUILTIN_I16_ARRAY_GET=>(49,false),
                BUILTIN_U8_ARRAY_PUSH=>(97,true),BUILTIN_U8_ARRAY_GET=>(97,false),
                BUILTIN_U16_ARRAY_PUSH=>(113,true),BUILTIN_U16_ARRAY_GET=>(113,false),
                _=>return Err(invalid()),
            };
            let [BcValue::Ref(handle),BcValue::I32(arg)]=args else{return Err(invalid());};
            let value=self.handles.resolve(*handle).ok_or_else(invalid)?;
            let descriptor=Descriptor::from_code(code).ok_or_else(invalid)?;
            let items=self.handles.collection_stamps.narrow_array(value,descriptor).ok_or_else(invalid)?;
            let canonical=|word:i32|->Option<HostValue>{Some(match code{
                33=>HostValue::Int(i64::from(i8::try_from(word).ok()?)),
                49=>HostValue::Int(i64::from(i16::try_from(word).ok()?)),
                97=>HostValue::UInt(u64::from(u8::try_from(word).ok()?)),
                113=>HostValue::UInt(u64::from(u16::try_from(word).ok()?)),
                _=>return None,
            })};
            if push{
                let element=canonical(*arg).ok_or_else(invalid)?;
                let mut items=items.try_borrow_mut().map_err(|_|invalid())?;
                if items.len()>=i32::MAX as usize{return Err(invalid());}
                items.try_reserve(1).map_err(|_|invalid())?;
                items.push(element);return Ok(BcValue::I64(0));
            }
            let index=usize::try_from(*arg).map_err(|_|invalid())?;
            let items=items.try_borrow().map_err(|_|invalid())?;
            let word=match (code,items.get(index).ok_or_else(invalid)?){
                (33,HostValue::Int(v))=>i32::from(i8::try_from(*v).map_err(|_|invalid())?),
                (49,HostValue::Int(v))=>i32::from(i16::try_from(*v).map_err(|_|invalid())?),
                (97,HostValue::UInt(v))=>i32::from(u8::try_from(*v).map_err(|_|invalid())?),
                (113,HostValue::UInt(v))=>i32::from(u16::try_from(*v).map_err(|_|invalid())?),
                _=>return Err(invalid()),
            };
            return Ok(BcValue::I32(word));
        }
        use super::bytecode::{BUILTIN_U64_SEQ_NEW,BUILTIN_U64_SEQ_PUSH,BUILTIN_U64_SEQ_GET};
        if matches!(builtin,BUILTIN_U64_SEQ_NEW|BUILTIN_U64_SEQ_PUSH|BUILTIN_U64_SEQ_GET){
            use crate::ir::erased_collection::Descriptor;
            let invalid=||VmError::Native("E_U64_SEQUENCE: exact fresh unsigned sequence or operand required".into());
            if builtin==BUILTIN_U64_SEQ_NEW{
                let [BcValue::I32(code)]=args else{return Err(invalid());};
                let descriptor=u16::try_from(*code).ok().and_then(Descriptor::from_code).filter(|d|d.u64_sequence()).ok_or_else(invalid)?;
                let value=self.handles.collection_stamps.create_u64_sequence(descriptor).ok_or_else(invalid)?;
                return Ok(BcValue::Ref(self.handles.insert(value,TypeHandle(0))));
            }
            let Some(BcValue::Ref(handle))=args.first()else{return Err(invalid());};
            let value=self.handles.resolve(*handle).ok_or_else(invalid)?;
            let items=self.handles.collection_stamps.u64_sequence(value).ok_or_else(invalid)?;
            if builtin==BUILTIN_U64_SEQ_PUSH{
                let [_,BcValue::I64(bits)]=args else{return Err(invalid());};
                let mut items=items.try_borrow_mut().map_err(|_|invalid())?;
                if items.len()>=i32::MAX as usize{return Err(invalid());}
                items.try_reserve(1).map_err(|_|invalid())?;
                items.push(HostValue::UInt(*bits as u64));
                return Ok(BcValue::I64(0));
            }
            let [_,BcValue::I32(index)]=args else{return Err(invalid());};
            let index=usize::try_from(*index).map_err(|_|invalid())?;
            let items=items.try_borrow().map_err(|_|invalid())?;
            let Some(HostValue::UInt(value))=items.get(index)else{return Err(invalid());};
            return Ok(BcValue::I64(*value as i64));
        }
        if (BUILTIN_TYPED_COLLECTION_NEW..=BUILTIN_TYPED_COLLECTION_RESTORE).contains(&builtin){
            use crate::ir::erased_collection::Descriptor;
            let invalid=||VmError::Native("E_ANY_COLLECTION_IDENTITY: invalid, missing or mismatched certified collection descriptor".into());
            let descriptor=|value:&BcValue|match value{BcValue::I32(code)=>u16::try_from(*code).ok().and_then(Descriptor::from_code).filter(|d|d.wbc_lanes().is_some()),_=>None};
            let value=match (builtin,args){
                (BUILTIN_TYPED_COLLECTION_NEW,[tag])=>self.handles.collection_stamps.create(descriptor(tag).ok_or_else(invalid)?),
                (BUILTIN_TYPED_COLLECTION_ERASE,[BcValue::Ref(handle),tag])=>{
                    let value=self.handles.resolve(*handle).ok_or_else(invalid)?.clone();
                    self.handles.collection_stamps.erase(value,descriptor(tag).ok_or_else(invalid)?)
                }
                (BUILTIN_TYPED_COLLECTION_RESTORE,[BcValue::Ref(handle),tag])=>{
                    let value=self.handles.resolve(*handle).ok_or_else(invalid)?;
                    self.handles.collection_stamps.restore(value,descriptor(tag).ok_or_else(invalid)?)
                }
                _=>None,
            }.ok_or_else(invalid)?;
            return Ok(BcValue::Ref(self.handles.insert(value,TypeHandle(0))));
        }
        if !self.handles.collection_stamps.guard(builtin,args,self.handles){
            return Err(VmError::Native("E_ANY_COLLECTION_IDENTITY: uncertified collection operation or element carrier".into()));
        }
        for (i,arg) in args.iter().enumerate(){
            if matches!(arg,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(h))&&!(i==0&&matches!(builtin,BUILTIN_RECORD_GET_I32|BUILTIN_RECORD_GET_I64|BUILTIN_RECORD_GET_F64|BUILTIN_RECORD_SET_I32|BUILTIN_RECORD_SET_I64|BUILTIN_RECORD_SET_F64)){
                return Err(VmError::Native("E_WIDE_POD_ESCAPE: wide POD cannot enter a generic builtin".into()));
            }
        }
        use crate::hybrid::bytecode::{BUILTIN_TASK_WIDE_TAG, BUILTIN_TASK_WIDE_READ_I64, BUILTIN_TASK_WIDE_READ_U64, BUILTIN_TASK_WIDE_READ_F64};
        if matches!(builtin, BUILTIN_TASK_WIDE_TAG | BUILTIN_TASK_WIDE_READ_I64 | BUILTIN_TASK_WIDE_READ_U64 | BUILTIN_TASK_WIDE_READ_F64) {
            use crate::ir::{WideTaskKind, WideTaskState};
            let Some(BcValue::Ref(handle)) = args.first() else { return Err(VmError::Native("wide TaskOutcome requires a reference".into())); };
            let Some(HostValue::WideTaskOutcome(outcome)) = self.handles.resolve(*handle) else { return Err(VmError::Native("wide TaskOutcome exact descriptor required".into())); };
            let (outcome, kind) = (*outcome, outcome.kind());
            if builtin == BUILTIN_TASK_WIDE_TAG {
                let [_, BcValue::I64(selector)] = args else { return Err(VmError::Native("wide TaskOutcome tag requires two operands".into())); };
                let selector = u8::try_from(*selector).map_err(|_| VmError::Native("invalid wide TaskOutcome selector".into()))?;
                let expected = WideTaskKind::from_code(selector / 4).ok_or_else(|| VmError::Native("invalid wide TaskOutcome kind".into()))?;
                let tag = WideTaskState::from_tag(selector % 4).ok_or_else(|| VmError::Native("invalid wide TaskOutcome tag".into()))?;
                if expected != kind { return Err(VmError::Native("wide TaskOutcome kind mismatch".into())); }
                return Ok(BcValue::I64(i64::from(outcome.state() == tag)));
            }
            if args.len() != 1 { return Err(VmError::Native("wide TaskOutcome payload requires one operand".into())); }
            let expected = match builtin { BUILTIN_TASK_WIDE_READ_I64 => WideTaskKind::Int64, BUILTIN_TASK_WIDE_READ_U64 => WideTaskKind::UInt64, _ => WideTaskKind::Float64 };
            let bits = outcome.payload(expected).ok_or_else(|| VmError::Native("wide TaskOutcome payload not Ready or wrong kind".into()))?;
            return Ok(if expected == WideTaskKind::Float64 { BcValue::F64(f64::from_bits(bits)) } else { BcValue::I64(bits as i64) });
        }
        if matches!(builtin,super::bytecode::BUILTIN_RC_OPTION_PARAM_BIND|super::bytecode::BUILTIN_OWNER_DEMOTE_TEMP){
            let [BcValue::Ref(handle)]=args else{return Err(VmError::Native("invalid counted owner operand".into()));};
            let depth=self.handles.owner_depth;
            if depth==0{return Err(VmError::Native("missing counted owner frame".into()));}
            if builtin==super::bytecode::BUILTIN_RC_OPTION_PARAM_BIND{
                if !matches!(self.handles.resolve(*handle),Some(HostValue::LocalRcOption(_))){return Err(VmError::Native("expected exact Rc Option parameter".into()));}
                // Transfer an exact evaluated caller temporary into this
                // owner frame; lexical bindings instead acquire a new claim.
                let admitted=self.handles.owner_frames.last_mut().is_some_and(|frame|frame.depth==depth&&frame.transfer_candidates.remove(handle));
                if admitted&&self.handles.owner_frames.iter_mut().rev().find(|frame|frame.depth+1==depth).is_some_and(|frame|frame.temps.remove(handle)){
                    let frame=self.handles.active_owners();
                    frame.locals.insert(*handle);frame.transferred_params.insert(*handle);
                    return Ok(BcValue::Ref(*handle));
                }
                return self.handles.bind_owner(*handle,false).map(BcValue::Ref);
            }
            if !self.handles.resolve(*handle).is_some_and(scoped_owner)||!self.handles.owner_frames.last_mut().is_some_and(|frame|frame.depth==depth&&frame.locals.remove(handle)){
                return Err(VmError::Native("invalid or borrowed WBC temporary demotion".into()));
            }
            self.handles.active_owners().temps.insert(*handle);
            return Ok(BcValue::Ref(*handle));
        }
        if matches!(builtin, BUILTIN_OWNER_BIND | BUILTIN_OWNER_RELEASE | super::bytecode::BUILTIN_SCALAR_SUM_BIND | super::bytecode::BUILTIN_SCALAR_SUM_RELEASE) {
            let scalar=matches!(builtin,super::bytecode::BUILTIN_SCALAR_SUM_BIND|super::bytecode::BUILTIN_SCALAR_SUM_RELEASE);
            if scalar&&!self.symbols.is_some_and(|s|s.scalar_sum_owners_enabled){return Err(VmError::Native("E_WBC_SCALAR_SUM_OWNER: invalid authority".into()));}
            let [BcValue::Ref(handle)] = args else {
                return Err(VmError::Native("WBC ownership requires one reference".into()));
            };
            if matches!(builtin,BUILTIN_OWNER_BIND|super::bytecode::BUILTIN_SCALAR_SUM_BIND) {
                return self.handles.bind_owner(*handle,scalar).map(BcValue::Ref);
            }
            let depth = self.handles.owner_depth;
            if !self.handles.resolve(*handle).is_some_and(|v|if scalar{scoped_scalar_sum(v)}else{scoped_owner(v)})
                || !self.handles.owner_frames.last_mut().is_some_and(|f| {
                    f.depth == depth && f.locals.remove(handle)
                })
            {
                return Err(VmError::Native("invalid or borrowed WBC owner release".into()));
            }
            self.release_scoped_owner(*handle);
            return Ok(BcValue::Ref(0));
        }
        if (BUILTIN_HOST_CALL_REF..=BUILTIN_HOST_CALL_F64).contains(&builtin) {
            if let Some(BcValue::Ref(h)) = args.first().copied() {
                let is_http_serve = matches!(
                    self.handles.resolve(h),
                    Some(HostValue::Str(text)) if text.as_ref() == "Http.Serve"
                );
                if is_http_serve {
                    return serve_http_wbc(self, args);
                }
            }
        }
        let symbols = self.symbols;
        let host_args = self.host_args.clone();
        let handles = &mut *self.handles;
        let ref_arg = |handles: &HostHandleTable, i: usize| -> Result<HostValue, VmError> {
            let Some(BcValue::Ref(h)) = args.get(i) else {
                return Err(VmError::Native(format!(
                    "WBC builtin {builtin} arg {i}: expected ref"
                )));
            };
            handles
                .resolve(*h)
                .map(|value|if i==0&&super::collection_erasure::unwrap_read(builtin){value.erased_collection_inner().unwrap_or(value).clone()}else{value.clone()})
                .ok_or_else(|| VmError::Native(format!("WBC builtin {builtin}: invalid handle")))
        };
        let str_arg = |handles: &HostHandleTable, i: usize| -> Result<Rc<str>, VmError> {
            match ref_arg(handles, i)? {
                HostValue::Str(s) => Ok(s),
                _ => Err(VmError::Native(format!(
                    "WBC builtin {builtin} arg {i}: expected string"
                ))),
            }
        };
        let int_arg = |i: usize| -> Result<i64, VmError> {
            match args.get(i) {
                Some(BcValue::I32(v)) => Ok(*v as i64),
                Some(BcValue::I64(v)) => Ok(*v),
                _ => Err(VmError::Native(format!(
                    "WBC builtin {builtin} arg {i}: expected integer"
                ))),
            }
        };
        let ret_str = |handles: &mut HostHandleTable, s: String| -> BcValue {
            BcValue::Ref(handles.intern_string(&s))
        };
        let ret_value = |handles: &mut HostHandleTable, v: HostValue| -> BcValue {
            BcValue::Ref(handles.insert(v, TypeHandle(0)))
        };
        let json_arg = |handles: &HostHandleTable, i: usize| -> Result<Rc<RefCell<serde_json::Value>>, VmError> {
            match ref_arg(handles, i)? {
                HostValue::Json(j) => Ok(j),
                _ => Err(VmError::Native(format!(
                    "WBC builtin {builtin} arg {i}: expected json"
                ))),
            }
        };
        let ret_json = |handles: &mut HostHandleTable, v: serde_json::Value| -> BcValue {
            BcValue::Ref(handles.insert(HostValue::json(v), TypeHandle(0)))
        };
        match builtin {
            BUILTIN_STRING_LEN => {
                let s = str_arg(handles, 0)?;
                Ok(BcValue::I32(crate::simd_bytes::count_utf8_chars(s.as_bytes()) as i32))
            }
            BUILTIN_STRING_CONCAT => {
                let a = str_arg(handles, 0)?;
                let b = str_arg(handles, 1)?;
                Ok(ret_str(handles, format!("{a}{b}")))
            }
            BUILTIN_STRING_CONTAINS => {
                let s = str_arg(handles, 0)?;
                let needle = str_arg(handles, 1)?;
                Ok(BcValue::I64(i64::from(
                    crate::simd_bytes::find_subslice(s.as_bytes(), needle.as_bytes()).is_some(),
                )))
            }
            BUILTIN_REF_EQUALS => {
                let left = ref_arg(handles, 0)?;
                let right = ref_arg(handles, 1)?;
                Ok(BcValue::I64(i64::from(values_equal(&left, &right))))
            }
            BUILTIN_STRING_COMPARE => {
                let a = str_arg(handles, 0)?;
                let b = str_arg(handles, 1)?;
                Ok(BcValue::I32(a.as_bytes().cmp(b.as_bytes()) as i32))
            }
            BUILTIN_STRING_EQUALS => {
                let a = str_arg(handles, 0)?;
                let b = str_arg(handles, 1)?;
                Ok(BcValue::I64(i64::from(a == b)))
            }
            BUILTIN_REFLECT_TYPE_OF => {
                let value = ref_arg(handles, 0)?;
                Ok(ret_str(handles, value.type_name()))
            }
            id if (BUILTIN_ASSERT_BOOL..=BUILTIN_PANIC).contains(&id) => {
                match id {
                    BUILTIN_ASSERT_BOOL => {
                        let ok = match args.first() {
                            Some(BcValue::I64(v)) => *v != 0,
                            Some(BcValue::I32(v)) => *v != 0,
                            Some(BcValue::Bool(v)) => *v,
                            _ => return Err(VmError::Native("Assert expects a bool".into())),
                        };
                        if !ok {
                            return Err(VmError::Native("assertion failed".into()));
                        }
                        Ok(BcValue::I64(0))
                    }
                    id if (BUILTIN_ASSERT_EQ_BOOL..=BUILTIN_ASSERT_NE_REF).contains(&id) => {
                        let negative = id >= BUILTIN_ASSERT_NE_BOOL;
                        let (equal, label) = match id {
                            BUILTIN_ASSERT_EQ_BOOL | BUILTIN_ASSERT_NE_BOOL => {
                                let left = match args.first() {
                                    Some(BcValue::I64(v)) => *v != 0,
                                    Some(BcValue::I32(v)) => *v != 0,
                                    Some(BcValue::Bool(v)) => *v,
                                    _ => return Err(VmError::Native("AssertEq expects bool".into())),
                                };
                                let right = match args.get(1) {
                                    Some(BcValue::I64(v)) => *v != 0,
                                    Some(BcValue::I32(v)) => *v != 0,
                                    Some(BcValue::Bool(v)) => *v,
                                    _ => return Err(VmError::Native("AssertEq expects bool".into())),
                                };
                                (left == right, format!("{left} vs {right}"))
                            }
                            BUILTIN_ASSERT_EQ_I32 | BUILTIN_ASSERT_NE_I32 => {
                                let left = int_arg(0)? as i32;
                                let right = int_arg(1)? as i32;
                                (left == right, format!("{left} vs {right}"))
                            }
                            BUILTIN_ASSERT_EQ_I64 | BUILTIN_ASSERT_NE_I64 => {
                                let left = int_arg(0)?;
                                let right = int_arg(1)?;
                                (left == right, format!("{left} vs {right}"))
                            }
                            BUILTIN_ASSERT_EQ_F64 | BUILTIN_ASSERT_NE_F64 => {
                                let left = match args.first() {
                                    Some(BcValue::F64(v)) => *v,
                                    _ => return Err(VmError::Native("AssertEq expects f64".into())),
                                };
                                let right = match args.get(1) {
                                    Some(BcValue::F64(v)) => *v,
                                    _ => return Err(VmError::Native("AssertEq expects f64".into())),
                                };
                                (left == right, format!("{left} vs {right}"))
                            }
                            BUILTIN_ASSERT_EQ_REF | BUILTIN_ASSERT_NE_REF => {
                                let left = ref_arg(handles, 0)?;
                                let right = ref_arg(handles, 1)?;
                                (values_equal(&left, &right), format!("{left:?} vs {right:?}"))
                            }
                            _ => unreachable!(),
                        };
                        let passed = if negative { !equal } else { equal };
                        if !passed {
                            return Err(VmError::Native(format!(
                                "assertion failed: {label}"
                            )));
                        }
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_IO_PRINT | BUILTIN_IO_PRINTLN | BUILTIN_IO_EPRINTLN => {
                        let text = str_arg(handles, 0)?;
                        if super::bytecode::wbc_cooperative_active() {
                            let stream = if builtin == BUILTIN_IO_EPRINTLN { super::console::Stream::Err } else { super::console::Stream::Out };
                            super::console::enqueue(stream, &text, builtin != BUILTIN_IO_PRINT).map_err(VmError::Native)?;
                        } else {
                            // Prior accepted async events have crossed the owner barrier
                            // before ordinary/root output, including after Task.Join.
                            super::console::drain().map_err(VmError::Native)?;
                            match builtin { BUILTIN_IO_PRINT => print!("{text}"), BUILTIN_IO_PRINTLN => println!("{text}"), _ => eprintln!("{text}") }
                        }
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_IO_FLUSH => {
                        use std::io::Write as _;
                        super::console::drain().map_err(VmError::Native)?;
                        let _ = std::io::stdout().flush();
                        let _ = std::io::stderr().flush();
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_REFLECT_IS_TYPE => {
                        let value = if matches!(args.first(), Some(BcValue::Ref(0))) {
                            HostValue::Void
                        } else {
                            ref_arg(handles, 0)?
                        };
                        let target = str_arg(handles, 1)?;
                        if target.as_ref() == "Any" || value.type_name() == target.as_ref() {
                            return Ok(BcValue::I64(1));
                        }
                        let mut matches = false;
                        if let HostValue::Obj(obj) = &value {
                            let borrowed = obj.borrow();
                            if borrowed.key == target.as_ref() || borrowed.name == target.as_ref() {
                                matches = true;
                            }
                            if !matches {
                                if let Some(symbols) = symbols {
                                    if let Some(target_handle) = symbols.type_by_name(&target) {
                                        if let Some(actual_handle) = symbols
                                            .type_by_name(&borrowed.name)
                                            .or_else(|| symbols.type_by_name(&borrowed.key))
                                        {
                                            if let Some(def) = symbols.type_def(actual_handle) {
                                                matches = def.interfaces.contains(&target_handle)
                                                    || crate::hybrid::container::schema_type_map::display(&def.name) == target.as_ref();
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Ok(BcValue::I64(i64::from(matches)))
                    }
                    BUILTIN_MATH_RANDOM => Ok(BcValue::F64(self.random.unit())),
                    BUILTIN_TIME_NOW_MS => {
                        let ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0);
                        Ok(BcValue::I64(ms))
                    }
                    BUILTIN_TIME_NOW_US => {
                        let us = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_micros() as i64)
                            .unwrap_or(0);
                        Ok(BcValue::I64(us))
                    }
                    BUILTIN_TIME_SLEEP_MS => {
                        let ms = int_arg(0)?;
                        if ms > 0 {
                            if super::bytecode::wbc_current_task_id().is_some() {
                                let mut remaining = ms as u64;
                                loop {
                                    if super::bytecode::wbc_current_task_cancelled() {
                                        return Err(VmError::Native("task cancelled".into()));
                                    }
                                    if remaining == 0 { break; }
                                    let slice = remaining.min(10);
                                    std::thread::sleep(std::time::Duration::from_millis(slice));
                                    remaining -= slice;
                                }
                            } else {
                                std::thread::sleep(std::time::Duration::from_millis(ms as u64));
                            }
                        }
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_THREAD_ID => Ok(BcValue::I64(1)),
                    BUILTIN_THREAD_AVAILABLE_PARALLELISM => {
                        let n = std::thread::available_parallelism()
                            .map(|n| n.get() as i64)
                            .unwrap_or(1);
                        Ok(BcValue::I64(n))
                    }
                    BUILTIN_THREAD_YIELD_NOW => {
                        std::thread::yield_now();
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_CRYPTO_HEX_ENCODE => {
                        let value = ref_arg(handles, 0)?;
                        let raw: Vec<u8> = match &value {
                            HostValue::Str(s) => s.as_bytes().to_vec(),
                            HostValue::Bytes(b) => b.borrow().clone(),
                            HostValue::MemView(m) => {
                                check_memview(m)?;
                                m.data.borrow()[m.offset..m.offset + m.len].to_vec()
                            }
                            _ => {
                                return Err(VmError::Native(
                                    "Crypto.HexEncode expects string, byte[] or memview".into(),
                                ))
                            }
                        };
                        Ok(ret_str(handles, hex::encode(raw)))
                    }
                    BUILTIN_CRYPTO_HEX_DECODE_BYTES => {
                        let text = str_arg(handles, 0)?;
                        let bytes = hex::decode(text.trim())
                            .map_err(|e| VmError::Native(format!("Crypto.HexDecodeBytes: {e}")))?;
                        Ok(ret_value(handles, HostValue::bytes(bytes)))
                    }
                    BUILTIN_BYTES_TRY_GROW => {
                        let owner = match ref_arg(handles, 0)? {
                            HostValue::Bytes(owner) => owner,
                            _ => return Err(VmError::Native("Bytes.TryGrow expects byte[]".into())),
                        };
                        let length = int_arg(1)?;
                        if !(0..=i64::from(i32::MAX)).contains(&length) {
                            return Ok(BcValue::I64(0));
                        }
                        let end = length as usize;
                        let old_len = owner.borrow().len();
                        let ok = {
                            let mut data = owner.borrow_mut();
                            if end <= data.len() {
                                end == data.len()
                            } else {
                                let mut next = Vec::new();
                                if next.try_reserve_exact(end).is_err() {
                                    false
                                } else {
                                    next.extend_from_slice(&data);
                                    next.resize(end, 0);
                                    *data = next;
                                    true
                                }
                            }
                        };
                        if ok && end > old_len {
                            crate::value::bump_bytes_generation(&owner);
                        }
                        Ok(BcValue::I64(i64::from(ok)))
                    }
                    BUILTIN_BYTES_IS_VALID_UTF8 => {
                        let owner = match ref_arg(handles, 0)? {
                            HostValue::Bytes(owner) => owner,
                            _ => return Err(VmError::Native("Bytes.IsValidUtf8 expects byte[]".into())),
                        };
                        let ok = std::str::from_utf8(&owner.borrow()).is_ok();
                        Ok(BcValue::I64(i64::from(ok)))
                    }
                    BUILTIN_BYTES_SNAPSHOT_UTF8_WINDOW => {
                        let owner = match ref_arg(handles, 0)? {
                            HostValue::Bytes(owner) => owner,
                            _ => {
                                return Err(VmError::Native(
                                    "Bytes.SnapshotUtf8Window expects byte[]".into(),
                                ))
                            }
                        };
                        let start = int_arg(1)?;
                        let end = int_arg(2)?;
                        let data = owner.borrow();
                        if !(start >= 0 && end >= start && end - start <= i64::from(i32::MAX)) {
                            return Err(VmError::Native("read window range out of bounds".into()));
                        }
                        let window = data
                            .get(start as usize..end as usize)
                            .ok_or_else(|| VmError::Native("read window range out of bounds".into()))?;
                        let text = std::str::from_utf8(window).map_err(|e| {
                            VmError::Native(format!(
                                "bytes.as_string: invalid UTF-8 at byte {}",
                                e.valid_up_to()
                            ))
                        })?;
                        Ok(ret_str(handles, text.to_owned()))
                    }
                    BUILTIN_BYTES_TRY_GET_OPTION => {
                        use crate::types::{InlineSum, InlineVariant, SumPayload, SumWidth};
                        let owner = match ref_arg(handles, 0)? {
                            HostValue::Bytes(owner) => owner,
                            _ => {
                                return Err(VmError::Native(
                                    "Bytes.TryGetOption expects byte[]".into(),
                                ))
                            }
                        };
                        let index = int_arg(1)?;
                        let byte = usize::try_from(index)
                            .ok()
                            .and_then(|index| owner.borrow().get(index).copied());
                        let payload = byte.map(|byte| HostValue::UInt(u64::from(byte)));
                        let variant = if byte.is_some() {
                            InlineVariant::Some
                        } else {
                            InlineVariant::None
                        };
                        let layout = InlineSum::Option(SumPayload::Unsigned(SumWidth::W8));
                        let value = HostValue::sum_value(layout, variant, payload.as_ref())
                            .ok_or_else(|| VmError::Native("invalid option layout".into()))?;
                        Ok(ret_value(handles, value))
                    }
                    BUILTIN_PARSE_I32 => checked_signed_decimal(crate::ir::SignedDecimal::I32, &str_arg(handles, 0)?),
                    BUILTIN_PARSE_I64 => checked_signed_decimal(crate::ir::SignedDecimal::I64, &str_arg(handles, 0)?),
                    BUILTIN_PARSE_F64 => {
                        let text = str_arg(handles, 0)?;
                        let value = text
                            .trim()
                            .parse::<f64>()
                            .map_err(|_| VmError::Native(format!("cannot parse `{text}` as f64")))?;
                        Ok(BcValue::F64(value))
                    }
                    BUILTIN_PANIC => {
                        let text = str_arg(handles, 0)?;
                        Err(VmError::Native(text.to_string()))
                    }
                    _ => unreachable!(),
                }
            }
            BUILTIN_ANY_AS_I64 => {
                let Some(BcValue::Ref(h)) = args.first().copied() else {
                    return Err(VmError::Native("WBC any-to-i64 expects a reference".into()));
                };
                let value = if h == 0 {
                    HostValue::Void
                } else {
                    handles.resolve(h).cloned().unwrap_or(HostValue::Void)
                };
                let number = match value {
                    HostValue::Int(v) => v,
                    HostValue::UInt(v) => v as i64,
                    HostValue::Bool(v) => i64::from(v),
                    HostValue::Float(v) => v as i64,
                    other => {
                        return Err(VmError::Native(format!(
                            "cannot cast `{}` to int64",
                            other.type_name()
                        )))
                    }
                };
                Ok(BcValue::I64(number))
            }
            BUILTIN_ANY_CAST_INT => {
                let value = match args.first().copied() {
                    Some(BcValue::Ref(0)) | None => HostValue::Void,
                    Some(BcValue::Ref(h)) => handles
                        .resolve(h)
                        .cloned()
                        .ok_or_else(|| VmError::Native("invalid any reference handle".into()))?,
                    Some(other) => return Err(VmError::Native(format!(
                        "any cast expected a reference, found {:?}",
                        other.reg_type()
                    ))),
                };
                let tag = int_arg(1)? as i32;
                let target = any_int_cast_target(tag)
                    .ok_or_else(|| VmError::Native(format!("unknown any integer cast tag {tag}")))?;
                let Some(target_int) = crate::ir::Integer::of(&target) else {
                    return Err(VmError::Native("invalid any integer cast target".into()));
                };
                let payload = match &value {
                    HostValue::Int(v) => Some(crate::ir::IntegerPayload::Signed(*v)),
                    HostValue::UInt(v) => Some(crate::ir::IntegerPayload::Unsigned(*v)),
                    _ => None,
                };
                let Some(recovered) = payload.and_then(|p| p.recover(target_int)) else {
                    return Err(VmError::Native(format!(
                        "cannot cast `any` holding `{}` to `{}`",
                        value.type_name(),
                        target
                    )));
                };
                let bits = match recovered {
                    crate::ir::IntegerPayload::Signed(v) => v,
                    crate::ir::IntegerPayload::Unsigned(v) => v as i64,
                };
                Ok(BcValue::I64(bits))
            }
            BUILTIN_ANY_CAST_BOOL => {
                let value = match args.first().copied() {
                    Some(BcValue::Ref(0)) | None => HostValue::Void,
                    Some(BcValue::Ref(h)) => handles
                        .resolve(h)
                        .cloned()
                        .ok_or_else(|| VmError::Native("invalid any reference handle".into()))?,
                    Some(other) => return Err(VmError::Native(format!(
                        "any cast expected a reference, found {:?}",
                        other.reg_type()
                    ))),
                };
                match value {
                    HostValue::Bool(v) => Ok(BcValue::I64(i64::from(v))),
                    other => Err(VmError::Native(format!(
                        "cannot cast `any` holding `{}` to `bool`",
                        other.type_name()
                    ))),
                }
            }
            BUILTIN_ANY_CAST_F64 => {
                let value = match args.first().copied() {
                    Some(BcValue::Ref(0)) | None => HostValue::Void,
                    Some(BcValue::Ref(h)) => handles
                        .resolve(h)
                        .cloned()
                        .ok_or_else(|| VmError::Native("invalid any reference handle".into()))?,
                    Some(other) => return Err(VmError::Native(format!(
                        "any cast expected a reference, found {:?}",
                        other.reg_type()
                    ))),
                };
                let tag = int_arg(1)? as i32;
                let target = any_float_cast_target(tag)
                    .ok_or_else(|| VmError::Native(format!("unknown any float cast tag {tag}")))?;
                let HostValue::Float(v) = value else {
                    return Err(VmError::Native(format!(
                        "cannot cast `any` holding `{}` to `{}`",
                        value.type_name(),
                        target
                    )));
                };
                let exact = tag == ANY_CAST_FLOAT_TAG_F64 || v == (v as f32) as f64;
                if !exact {
                    return Err(VmError::Native(format!(
                        "cannot cast `any` holding `{}` to `{}`",
                        value.type_name(),
                        target
                    )));
                }
                Ok(BcValue::F64(v))
            }
            BUILTIN_ANY_CAST_STR => {
                let value = match args.first().copied() {
                    Some(BcValue::Ref(0)) | None => HostValue::Void,
                    Some(BcValue::Ref(h)) => handles
                        .resolve(h)
                        .cloned()
                        .ok_or_else(|| VmError::Native("invalid any reference handle".into()))?,
                    Some(other) => return Err(VmError::Native(format!(
                        "any cast expected a reference, found {:?}",
                        other.reg_type()
                    ))),
                };
                match value {
                    HostValue::Str(text) => Ok(ret_str(handles, text.to_string())),
                    other => Err(VmError::Native(format!(
                        "cannot cast `any` holding `{}` to `string`",
                        other.type_name()
                    ))),
                }
            }
            BUILTIN_NET_TRY_UDP_BIND | BUILTIN_NET_TRY_TCP_LISTEN | BUILTIN_NET_TRY_CLOSE | BUILTIN_NET_TRY_TCP_CONNECT | BUILTIN_NET_TRY_TCP_EXCHANGE |
            BUILTIN_NET_TRY_TCP_SEND | BUILTIN_NET_TRY_TCP_RECV => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let signed32 = SumPayload::Signed(SumWidth::W32);
                    // No free-form operation string or result descriptor from the archive.
                    // Validate exact host arguments before performing the network operation once.
                    let (op, layout, values) = match (builtin, args) {
                        (BUILTIN_NET_TRY_CLOSE,[BcValue::I64(id)])=>("Net.TryClose",InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr),vec![HostValue::Int(*id)]),
                        (BUILTIN_NET_TRY_TCP_LISTEN, [BcValue::Ref(_)]) => ("Net.TryTcpListen",
                            InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr), vec![HostValue::Str(str_arg(handles, 0)?)]),
                        (BUILTIN_NET_TRY_UDP_BIND, [BcValue::Ref(_)]) => ("Net.TryUdpBind",
                            InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr), vec![HostValue::Str(str_arg(handles, 0)?)]),
                        (BUILTIN_NET_TRY_TCP_CONNECT, [BcValue::Ref(_)]) => ("Net.TryTcpConnect",
                            InlineSum::Result(SumPayload::Bool, signed32), vec![HostValue::Str(str_arg(handles, 0)?)]),
                        (BUILTIN_NET_TRY_TCP_EXCHANGE, [BcValue::Ref(_), BcValue::Ref(_)]) => ("Net.TryTcpExchange",
                            InlineSum::Result(SumPayload::OwnedStr, signed32), vec![HostValue::Str(str_arg(handles, 0)?), HostValue::Str(str_arg(handles, 1)?)]),
                        (BUILTIN_NET_TRY_TCP_SEND, [BcValue::I64(id), BcValue::Ref(_)]) => ("Net.TryTcpSend",
                            InlineSum::Result(signed32, signed32), vec![HostValue::Int(*id), HostValue::Str(str_arg(handles, 1)?)]),
                        (BUILTIN_NET_TRY_TCP_RECV, [BcValue::I64(id), BcValue::I32(max)]) => ("Net.TryTcpRecv",
                            InlineSum::Result(SumPayload::OwnedStr, signed32), vec![HostValue::Int(*id), HostValue::Int(i64::from(*max))]),
                        _ => return Err(VmError::Native("invalid checked network Result arguments".into())),
                    };
                    let result = wbc_host_call_values(op, &handles.fs_grants, &values, self.host_args.as_ref().map(|a| a.as_slice()), self.net.as_ref())?;
                    if result.inline_layout() != Some(layout) {
                        return Err(VmError::Native("checked network Result layout mismatch".into()));
                    }
                    let variant = result.inline_variant().ok_or_else(|| VmError::Native("missing checked network Result tag".into()))?;
                    let payload = result.inline_payload().ok_or_else(|| VmError::Native("missing checked network Result payload".into()))?;
                    let checked = HostValue::sum_value(layout, variant, Some(&payload))
                        .ok_or_else(|| VmError::Native("invalid checked network Result payload".into()))?;
                    Ok(ret_value(handles, checked))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    Err(VmError::Native("checked network Result calls are not available on WebAssembly".into()))
                }
            }
            BUILTIN_FS_OPEN_BYTE_READER | BUILTIN_FS_BYTE_READER_SIZE | BUILTIN_FS_READ_BYTE_READER_RANGE | BUILTIN_FS_CLOSE_BYTE_READER | BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE | BUILTIN_FS_READ_PRIVATE_BYTE_READER => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let (name, payload, values) = match builtin {
                        BUILTIN_FS_OPEN_BYTE_READER => {
                            let [BcValue::Ref(_)] = args else { return Err(VmError::Native("invalid held reader open arguments".into())); };
                            ("Sys.FsOpenByteReader", SumPayload::Signed(SumWidth::W64), vec![HostValue::Str(str_arg(handles, 0)?)])
                        }
                        BUILTIN_FS_BYTE_READER_SIZE | BUILTIN_FS_CLOSE_BYTE_READER | BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE => {
                            let [BcValue::I64(handle)] = args else { return Err(VmError::Native("invalid held reader handle".into())); };
                            if builtin == BUILTIN_FS_BYTE_READER_SIZE {
                                ("Sys.FsByteReaderSize", SumPayload::Signed(SumWidth::W64), vec![HostValue::Int(*handle)])
                            } else if builtin==BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE {
                                ("Sys.FsByteReaderValidatePrivate", SumPayload::Bool, vec![HostValue::Int(*handle)])
                            } else {
                                ("Sys.FsCloseByteReader", SumPayload::Bool, vec![HostValue::Int(*handle)])
                            }
                        }
                        BUILTIN_FS_READ_PRIVATE_BYTE_READER => {
                            let [BcValue::I64(handle),BcValue::I64(maximum)]=args else{return Err(VmError::Native("invalid private held reader arguments".into()));};
                            ("Sys.FsReadPrivateByteReader",SumPayload::OwnedBytes,vec![HostValue::Int(*handle),HostValue::Int(*maximum)])
                        }
                        _ => {
                            let [BcValue::I64(handle), BcValue::I64(offset), BcValue::I64(length)] = args else { return Err(VmError::Native("invalid held reader range arguments".into())); };
                            ("Sys.FsReadByteReaderRange", SumPayload::OwnedBytes, vec![HostValue::Int(*handle), HostValue::Int(*offset), HostValue::Int(*length)])
                        }
                    };
                    let layout = InlineSum::Result(payload, SumPayload::OwnedStr);
                    let result = wbc_host_call_values(name, &handles.fs_grants, &values, self.host_args.as_ref().map(|a| a.as_slice()), self.net.as_ref())?;
                    if result.inline_layout() != Some(layout) { return Err(VmError::Native("held reader Result layout mismatch".into())); }
                    let variant = result.inline_variant().ok_or_else(|| VmError::Native("missing held reader tag".into()))?;
                    let payload = result.inline_payload().ok_or_else(|| VmError::Native("missing held reader payload".into()))?;
                    let checked = HostValue::sum_value(layout, variant, Some(&payload)).ok_or_else(|| VmError::Native("invalid held reader payload".into()))?;
                    Ok(ret_value(handles, checked))
                }
                #[cfg(target_arch = "wasm32")]
                { Err(VmError::Native("checked desktop held readers are not available on WebAssembly".into())) }
            }
            BUILTIN_CRYPTO_SHA256_BEGIN|BUILTIN_CRYPTO_SHA256_APPEND|BUILTIN_CRYPTO_SHA256_FINISH|BUILTIN_CRYPTO_SHA256_ABORT=>{
                #[cfg(not(target_arch="wasm32"))]{
                    let (op,values,payload)=match builtin{
                        BUILTIN_CRYPTO_SHA256_APPEND=>{
                            let [BcValue::I64(id),BcValue::I64(offset),BcValue::Ref(_)]=args else{return Err(VmError::Native("invalid SHA stream append arguments".into()));};
                            let data=match ref_arg(handles,2)?{data@HostValue::Bytes(_)=>data,_=>return Err(VmError::Native("SHA stream requires owned bytes".into()))};
                            ("Crypto.Sha256Append",vec![HostValue::Int(*id),HostValue::Int(*offset),data],SumPayload::Signed(SumWidth::W64))
                        },
                        _=>{
                            let [BcValue::I64(id)]=args else{return Err(VmError::Native("invalid SHA stream scalar arguments".into()));};
                            let (name,payload)=match builtin{BUILTIN_CRYPTO_SHA256_BEGIN=>("Crypto.Sha256Begin",SumPayload::Signed(SumWidth::W64)),BUILTIN_CRYPTO_SHA256_FINISH=>("Crypto.Sha256Finish",SumPayload::OwnedStr),_=>("Crypto.Sha256Abort",SumPayload::Bool)};
                            (name,vec![HostValue::Int(*id)],payload)
                        }
                    };
                    let layout=InlineSum::Result(payload,SumPayload::OwnedStr);
                    let value=crate::builtins::sha_stream_call(&handles.fs_grants,op,&values,0,Default::default()).map_err(|e|VmError::Native(e.message))?;
                    if value.inline_layout()!=Some(layout){return Err(VmError::Native("SHA stream Result layout mismatch".into()));}
                    Ok(ret_value(handles,value))
                }
                #[cfg(target_arch="wasm32")] {Err(VmError::Native("SHA stream desktop scope unavailable on WebAssembly".into()))}
            }
            BUILTIN_FS_OPEN_NEW_BYTE_WRITER | BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER | BUILTIN_FS_APPEND_BYTE_WRITER | BUILTIN_FS_COMMIT_BYTE_WRITER | BUILTIN_FS_ABORT_BYTE_WRITER => {
                #[cfg(not(target_arch="wasm32"))]
                {
                    let (name,values,layout)=match builtin {
                        BUILTIN_FS_OPEN_NEW_BYTE_WRITER|BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER=>{
                            let [BcValue::Ref(_),BcValue::I64(total)]=args else{return Err(VmError::Native("invalid held writer open arguments".into()));};
                            (if builtin==BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER{"Sys.FsOpenCooperatingByteWriter"}else{"Sys.FsOpenNewByteWriter"},vec![HostValue::Str(str_arg(handles,0)?),HostValue::Int(*total)],Some(InlineSum::Result(SumPayload::Signed(SumWidth::W64),SumPayload::OwnedStr)))
                        }
                        BUILTIN_FS_APPEND_BYTE_WRITER=>{
                            let [BcValue::I64(id),BcValue::I64(offset),BcValue::Ref(_)] =args else{return Err(VmError::Native("invalid held writer append arguments".into()));};
                            let data=match ref_arg(handles,2)?{data@HostValue::Bytes(_)=>data,_=>return Err(VmError::Native("held writer requires owned bytes".into()))};
                            ("Sys.FsAppendByteWriter",vec![HostValue::Int(*id),HostValue::Int(*offset),data],Some(InlineSum::Result(SumPayload::Signed(SumWidth::W64),SumPayload::OwnedStr)))
                        }
                        BUILTIN_FS_ABORT_BYTE_WRITER=>{
                            let [BcValue::I64(id)]=args else{return Err(VmError::Native("invalid held writer abort arguments".into()));};
                            ("Sys.FsAbortByteWriter",vec![HostValue::Int(*id)],Some(InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr)))
                        }
                        _=>{
                            let [BcValue::I64(id)]=args else{return Err(VmError::Native("invalid held writer commit arguments".into()));};
                            ("Sys.FsCommitByteWriter",vec![HostValue::Int(*id)],None)
                        }
                    };
                    let result=wbc_host_call_values(name,&handles.fs_grants,&values,self.host_args.as_ref().map(|a|a.as_slice()),self.net.as_ref())?;
                    if let Some(layout)=layout{
                        if result.inline_layout()!=Some(layout){return Err(VmError::Native("held writer Result layout mismatch".into()));}
                        let variant=result.inline_variant().ok_or_else(||VmError::Native("missing held writer tag".into()))?;
                        let payload=result.inline_payload().ok_or_else(||VmError::Native("missing held writer payload".into()))?;
                        let checked=HostValue::sum_value(layout,variant,Some(&payload)).ok_or_else(||VmError::Native("invalid held writer payload".into()))?;
                        Ok(ret_value(handles,checked))
                    }else{
                        if !matches!(result,HostValue::Json(_)){return Err(VmError::Native("held writer commit result is not JSON".into()));}
                        Ok(ret_value(handles,result))
                    }
                }
                #[cfg(target_arch="wasm32")]
                {Err(VmError::Native("checked desktop held writer unavailable on WebAssembly".into()))}
            }
            BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let [BcValue::Ref(_), BcValue::Ref(_)] = args else {
                        return Err(VmError::Native("invalid checked atomic byte publication arguments".into()));
                    };
                    let path = str_arg(handles, 0)?;
                    let data = match ref_arg(handles, 1)? {
                        data @ HostValue::Bytes(_) => data,
                        _ => return Err(VmError::Native("atomic byte publication requires owned bytes".into())),
                    };
                    let result = wbc_host_call_values("Sys.FsWriteByteBufNewAtomic", &handles.fs_grants,
                        &[HostValue::Str(path), data], self.host_args.as_ref().map(|a| a.as_slice()), self.net.as_ref())?;
                    if !matches!(result, HostValue::Json(_)) {
                        return Err(VmError::Native("atomic byte publication result is not JSON".into()));
                    }
                    Ok(ret_value(handles, result))
                }
                #[cfg(target_arch = "wasm32")]
                { Err(VmError::Native("checked atomic byte publication is unavailable on WebAssembly".into())) }
            }
            BUILTIN_MSI_AUTHORING_DATABASE=>{
                if !matches!(args,[BcValue::Ref(_),BcValue::Ref(_)])||!matches!(ref_arg(handles,0)?,HostValue::Bytes(_))||!matches!(ref_arg(handles,1)?,HostValue::Str(_)){return Err(VmError::Native("invalid MSI authoring carriers".into()));}
                let result=HostValue::sum_value(InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr),InlineVariant::Err,Some(&HostValue::str("Unsupported"))).ok_or_else(||VmError::Native("invalid MSI unavailable result".into()))?;
                Ok(ret_value(handles,result))
            }
            BUILTIN_FONT_FACE_BEGIN | BUILTIN_FONT_FACE_APPEND | BUILTIN_FONT_FACE_FINISH | BUILTIN_FONT_FACE_ABORT | BUILTIN_FONT_FACE_CLOSE | BUILTIN_FONT_FACE_INFO | BUILTIN_FONT_FACE_SHAPE | BUILTIN_FONT_FACE_RASTER | BUILTIN_FONT_FACE_OUTLINE | BUILTIN_FONT_FACE_RASTER_REGION | BUILTIN_FONT_FACE_SHAPE_AT_SIZE=>{
                let payload=match builtin {
                    BUILTIN_FONT_FACE_BEGIN=>{if !matches!(args,[BcValue::I64(_),BcValue::Ref(_),BcValue::I32(_)])||!matches!(ref_arg(handles,1)?,HostValue::Str(_)){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::Signed(SumWidth::W64)},
                    BUILTIN_FONT_FACE_APPEND=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_),BcValue::Ref(_)])||!matches!(ref_arg(handles,2)?,HostValue::Bytes(_)){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::Bool},
                    BUILTIN_FONT_FACE_FINISH=>{if !matches!(args,[BcValue::I64(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::Signed(SumWidth::W64)},
                    BUILTIN_FONT_FACE_ABORT=>{if !matches!(args,[BcValue::I64(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::Bool},
                    BUILTIN_FONT_FACE_CLOSE=>{if !matches!(args,[BcValue::I64(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::Bool},
                    BUILTIN_FONT_FACE_INFO=>{if !matches!(args,[BcValue::I64(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_FONT_FACE_SHAPE|BUILTIN_FONT_FACE_SHAPE_AT_SIZE=>{if !matches!(args,[BcValue::I64(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::Ref(_),BcValue::Ref(_),BcValue::Ref(_),BcValue::I32(_)])||!matches!(ref_arg(handles,4)?,HostValue::Str(_))||!matches!(ref_arg(handles,5)?,HostValue::Bytes(_))||!matches!(ref_arg(handles,6)?,HostValue::Str(_)){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_FONT_FACE_RASTER=>{if !matches!(args,[BcValue::I64(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_FONT_FACE_OUTLINE=>{if !matches!(args,[BcValue::I64(_),BcValue::I32(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_FONT_FACE_RASTER_REGION=>{if !matches!(args,[BcValue::I64(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_)]){return Err(VmError::Native("invalid font face carriers".into()));}SumPayload::OwnedBytes},
                    _=>unreachable!(),
                };
                let result=HostValue::sum_value(InlineSum::Result(payload,SumPayload::OwnedStr),InlineVariant::Err,Some(&HostValue::str("Unsupported"))).ok_or_else(||VmError::Native("invalid font unavailable Result".into()))?;
                Ok(ret_value(handles,result))
            }
            BUILTIN_GUI_SURFACE_OPEN|BUILTIN_GUI_SUBMIT_FRAME|BUILTIN_GUI_READBACK|BUILTIN_GUI_SURFACE_CLOSE|BUILTIN_GUI_TEXTURE_UPLOAD|BUILTIN_GUI_TEXTURE_CLOSE=>{
                let payload=match builtin {
                    BUILTIN_GUI_SURFACE_OPEN=>{if !matches!(args,[BcValue::I32(_),BcValue::I32(_),BcValue::I32(_),BcValue::I32(_)]){return Err(VmError::Native("invalid GUI surface open carriers".into()));}SumPayload::Signed(SumWidth::W64)},
                    BUILTIN_GUI_SUBMIT_FRAME=>{if !matches!(args,[BcValue::I64(_),BcValue::Ref(_)])||!matches!(ref_arg(handles,1)?,HostValue::Bytes(_)){return Err(VmError::Native("invalid GUI surface submit carriers".into()));}SumPayload::Bool},
                    BUILTIN_GUI_READBACK=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_)]){return Err(VmError::Native("invalid GUI surface readback carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_GUI_TEXTURE_UPLOAD=>{if !matches!(args,[BcValue::I64(_),BcValue::I32(_),BcValue::I32(_),BcValue::Ref(_)])||!matches!(ref_arg(handles,3)?,HostValue::Bytes(_)){return Err(VmError::Native("invalid GUI texture upload carriers".into()));}SumPayload::Signed(SumWidth::W64)},
                    BUILTIN_GUI_TEXTURE_CLOSE=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_)]){return Err(VmError::Native("invalid GUI texture close carriers".into()));}SumPayload::Bool},
                    _=>{if !matches!(args,[BcValue::I64(_)]){return Err(VmError::Native("invalid GUI surface close carrier".into()));}SumPayload::Bool},
                };
                let layout=InlineSum::Result(payload,SumPayload::OwnedStr);
                let result=HostValue::sum_value(layout,InlineVariant::Err,Some(&HostValue::str("Unsupported"))).ok_or_else(||VmError::Native("invalid GUI surface unavailable Result".into()))?;
                Ok(ret_value(handles,result))
            }
            BUILTIN_FS_READ_PRIVATE_SESSION_TOKEN=>{
                if !args.is_empty(){return Err(VmError::Native("invalid private session arity".into()));}
                let layout=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
                let result=HostValue::sum_value(layout,InlineVariant::Err,Some(&HostValue::str("Unsupported")))
                    .ok_or_else(||VmError::Native("invalid private session result".into()))?;
                Ok(ret_value(handles,result))
            }
            BUILTIN_GUI_CPU_WINDOW_OPEN|BUILTIN_GUI_WINDOW_RESIZE|BUILTIN_GUI_WINDOW_SET_ICON|BUILTIN_GUI_WINDOW_APP_DIRECTORY|BUILTIN_GUI_WINDOW_INFO|BUILTIN_GUI_WINDOW_POLL|BUILTIN_GUI_WINDOW_CLOSE|BUILTIN_GUI_CPU_WINDOW_BEGIN|BUILTIN_GUI_CPU_WINDOW_WRITE_TILE|BUILTIN_GUI_CPU_WINDOW_COMMIT|BUILTIN_GUI_CPU_WINDOW_CANCEL|BUILTIN_GUI_CPU_WINDOW_READBACK_TILE=>{
                let payload=match builtin {
                    BUILTIN_GUI_CPU_WINDOW_OPEN=>{if !matches!(args,[BcValue::I32(_),BcValue::I32(_),BcValue::Ref(_),BcValue::I32(_)])||!matches!(ref_arg(handles,2)?,HostValue::Str(_)){return Err(VmError::Native("invalid CPU window open carriers".into()));}SumPayload::Signed(SumWidth::W64)},
                    BUILTIN_GUI_WINDOW_RESIZE=>{
                        if !matches!(args,[BcValue::I64(_),BcValue::I32(_),BcValue::I32(_)]) {
                            return Err(VmError::Native("invalid CPU window resize carriers".into()));
                        }
                        SumPayload::Bool
                    },
                    BUILTIN_GUI_WINDOW_SET_ICON=>{
                        if !matches!(args,[BcValue::I64(_),BcValue::Ref(_)]) || !matches!(ref_arg(handles,1)?,HostValue::Bytes(_)) {
                            return Err(VmError::Native("invalid CPU window icon carriers".into()));
                        }
                        SumPayload::Bool
                    },
                    BUILTIN_GUI_WINDOW_APP_DIRECTORY | BUILTIN_GUI_WINDOW_INFO=>{if !matches!(args,[BcValue::I64(_)]){return Err(VmError::Native("invalid CPU window info carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_GUI_WINDOW_POLL=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_),BcValue::I32(_)]){return Err(VmError::Native("invalid CPU window poll carriers".into()));}SumPayload::OwnedBytes},
                    BUILTIN_GUI_WINDOW_CLOSE=>{
                        if !matches!(args,[BcValue::I64(_)]) {return Err(VmError::Native("invalid CPU window close carrier".into()));}
                        SumPayload::Bool
                    },
                    BUILTIN_GUI_CPU_WINDOW_COMMIT|BUILTIN_GUI_CPU_WINDOW_CANCEL=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_),BcValue::I64(_)]){return Err(VmError::Native("invalid CPU window lifecycle carriers".into()));}SumPayload::Bool},
                    BUILTIN_GUI_CPU_WINDOW_BEGIN=>{if !matches!(args,[BcValue::I64(_),BcValue::Ref(_)])||!matches!(ref_arg(handles,1)?,HostValue::Bytes(_)){return Err(VmError::Native("invalid CPU window begin carriers".into()));}SumPayload::Bool},
                    BUILTIN_GUI_CPU_WINDOW_WRITE_TILE=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_),BcValue::I64(_),BcValue::I32(_),BcValue::Ref(_)])||!matches!(ref_arg(handles,4)?,HostValue::Bytes(_)){return Err(VmError::Native("invalid CPU window write tile carriers".into()));}SumPayload::Bool},
                    _=>{if !matches!(args,[BcValue::I64(_),BcValue::I64(_),BcValue::I64(_),BcValue::I32(_)]){return Err(VmError::Native("invalid CPU window readback carriers".into()));}SumPayload::OwnedBytes},
                };
                let layout=InlineSum::Result(payload,SumPayload::OwnedStr);
                let result=HostValue::sum_value(layout,InlineVariant::Err,Some(&HostValue::str("Unsupported"))).ok_or_else(||VmError::Native("invalid CPU window unavailable Result".into()))?;
                Ok(ret_value(handles,result))
            }
            BUILTIN_CRYPTO_VERIFY_ED25519 => {
                if args.len()!=3 {return Err(VmError::Native("invalid Ed25519 arity".into()));}
                let (k,m,s)=(ref_arg(handles,0)?,ref_arg(handles,1)?,ref_arg(handles,2)?);
                let (HostValue::Bytes(k),HostValue::Bytes(m),HostValue::Bytes(s))=(k,m,s) else {
                    return Err(VmError::Native("Ed25519 requires exact owned bytes".into()));
                };
                let result=crate::ed25519_verify::value(&k.borrow(),&m.borrow(),&s.borrow());
                Ok(ret_value(handles,result))
            }
            BUILTIN_CRYPTO_SECURE_RANDOM_BYTES => {
                let [BcValue::I64(count)] = args else {
                    return Err(VmError::Native("invalid secure random count arguments".into()));
                };
                let result=crate::secure_random::secure_random_value(*count);
                Ok(ret_value(handles,result))
            }
            BUILTIN_FS_READ_BYTE_RANGE => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let [BcValue::Ref(_), BcValue::I64(offset), BcValue::I64(length)] = args else {
                        return Err(VmError::Native("invalid checked file range arguments".into()));
                    };
                    let values = [HostValue::Str(str_arg(handles, 0)?), HostValue::Int(*offset), HostValue::Int(*length)];
                    let layout = InlineSum::Result(SumPayload::OwnedBytes, SumPayload::OwnedStr);
                    let result = wbc_host_call_values("Sys.FsReadByteRange", &handles.fs_grants, &values, self.host_args.as_ref().map(|a| a.as_slice()), self.net.as_ref())?;
                    if result.inline_layout() != Some(layout) {
                        return Err(VmError::Native("checked file range Result layout mismatch".into()));
                    }
                    let variant = result.inline_variant().ok_or_else(|| VmError::Native("missing checked file range Result tag".into()))?;
                    let payload = result.inline_payload().ok_or_else(|| VmError::Native("missing checked file range Result payload".into()))?;
                    let checked = HostValue::sum_value(layout, variant, Some(&payload))
                        .ok_or_else(|| VmError::Native("invalid checked file range Result payload".into()))?;
                    Ok(ret_value(handles, checked))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    Err(VmError::Native("checked desktop file ranges are not available on WebAssembly".into()))
                }
            }
            id if (BUILTIN_HOST_CALL_REF..=BUILTIN_HOST_CALL_F64).contains(&id) => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let op = str_arg(handles, 0)?.to_string();
                    let mut values = Vec::with_capacity(args.len().saturating_sub(1));
                    for value in args.iter().skip(1) {
                        values.push(bc_to_host(*value, handles));
                    }
                    let result = wbc_host_call_values(
                        &op,
                        &handles.fs_grants,
                        &values,
                        self.host_args.as_ref().map(|a| a.as_slice()),
                        self.net.as_ref(),
                    )?;
                    let ty = match id {
                        BUILTIN_HOST_CALL_I32 => RegType::I32,
                        BUILTIN_HOST_CALL_I64 | BUILTIN_HOST_CALL_VOID => RegType::I64,
                        BUILTIN_HOST_CALL_F64 => RegType::F64,
                        _ => RegType::Ref,
                    };
                    Ok(host_field_to_bc(result, ty, handles))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = (handles, args, id);
                    Err(VmError::Native(
                        "typed WBC host-call builtins are not available on WebAssembly".into(),
                    ))
                }
            }
            id if (BUILTIN_MOCK_REF..=BUILTIN_MOCK_I64).contains(&id) => {
                let name = str_arg(handles, 0)?.to_string();
                let value = wbc_mock_call(&name, args, handles)?;
                let ty = if id == BUILTIN_MOCK_I64 {
                    RegType::I64
                } else {
                    RegType::Ref
                };
                Ok(host_field_to_bc(value, ty, handles))
            }
            id if (BUILTIN_OWNERSHIP_REF..=BUILTIN_OWNERSHIP_F64).contains(&id) => {
                let name = str_arg(handles, 0)?.to_string();
                let value = wbc_ownership_call(&name, args, handles)?;
                let ty = match id {
                    BUILTIN_OWNERSHIP_REF => RegType::Ref,
                    BUILTIN_OWNERSHIP_I32 => RegType::I32,
                    BUILTIN_OWNERSHIP_I64 => RegType::I64,
                    BUILTIN_OWNERSHIP_F64 => RegType::F64,
                    _ => unreachable!(),
                };
                Ok(host_field_to_bc(value, ty, handles))
            }
            id if (BUILTIN_CHANNEL_CREATE..=BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_U64).contains(&id)
                || id == BUILTIN_CHANNEL_TRY_RECEIVE_ANY
                || (BUILTIN_CHANNEL_SEND_U32..=BUILTIN_CHANNEL_TRY_SEND_U64).contains(&id) =>
            {
                let channel_of = |args: &[BcValue]| -> Result<Arc<WbcChannel>, VmError> {
                    let value = args.first().copied().unwrap_or(BcValue::Ref(0));
                    let channel=wbc_channel_lookup(value)?;
                    check_field_channel_namespace(&channel,self.symbols)?;
                    if let Some((_,kind))=channel.field_identity.as_ref(){
                        match kind{
                            super::channel_field::Kind::I64=>{
                                if !matches!(id,BUILTIN_CHANNEL_SEND_I64|BUILTIN_CHANNEL_TRY_SEND_I64|BUILTIN_CHANNEL_RECEIVE_I64|BUILTIN_CHANNEL_RECEIVE_OR_I64|BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_I64|BUILTIN_CHANNEL_CAPACITY|BUILTIN_CHANNEL_CLOSED|BUILTIN_CHANNEL_LENGTH|BUILTIN_CHANNEL_CLOSE){return Err(field_channel_error());}
                                if matches!(id,BUILTIN_CHANNEL_SEND_I64|BUILTIN_CHANNEL_TRY_SEND_I64|BUILTIN_CHANNEL_RECEIVE_OR_I64)&&!matches!(args.get(1),Some(BcValue::I64(_))){return Err(field_channel_error());}
                            }
                            super::channel_field::Kind::String=>{
                                if !matches!(id,BUILTIN_CHANNEL_SEND_REF|BUILTIN_CHANNEL_TRY_SEND_REF|BUILTIN_CHANNEL_RECEIVE_REF|BUILTIN_CHANNEL_RECEIVE_OR_REF|BUILTIN_CHANNEL_CAPACITY|BUILTIN_CHANNEL_CLOSED|BUILTIN_CHANNEL_LENGTH|BUILTIN_CHANNEL_CLOSE){return Err(field_channel_error());}
                                if matches!(id,BUILTIN_CHANNEL_SEND_REF|BUILTIN_CHANNEL_TRY_SEND_REF|BUILTIN_CHANNEL_RECEIVE_OR_REF)&&!matches!(args.get(1),Some(BcValue::Ref(h)) if matches!(handles.resolve(*h),Some(HostValue::Str(_)))){return Err(field_channel_error());}
                                if super::bytecode::in_coroutine_worker(){return Err(field_channel_error());}
                            }
                        }
                    }
                    Ok(channel)
                };
                match id {
                    BUILTIN_CHANNEL_CREATE | BUILTIN_CHANNEL_UNLIMITED => {
                        let capacity = if id == BUILTIN_CHANNEL_UNLIMITED {
                            1_000_000
                        } else {
                            int_arg(0)?.max(1)
                        };
                        let handle = create_wbc_channel(capacity as usize)?;
                        if handles.owner_depth==0 {
                            if let Some(pin)=resource::claim(BcValue::Ref(handle)){
                                handles.process_roots.insert(handle,pin);
                            }
                        }
                        Ok(BcValue::Ref(handle))
                    }
                    id if (BUILTIN_CHANNEL_SEND_REF..=BUILTIN_CHANNEL_TRY_SEND_BOOL).contains(&id)
                        || (BUILTIN_CHANNEL_SEND_U32..=BUILTIN_CHANNEL_TRY_SEND_U64).contains(&id) => {
                        let try_only = matches!(
                            id,
                            BUILTIN_CHANNEL_TRY_SEND_REF
                                | BUILTIN_CHANNEL_TRY_SEND_I32
                                | BUILTIN_CHANNEL_TRY_SEND_I64
                                | BUILTIN_CHANNEL_TRY_SEND_F64
                                | BUILTIN_CHANNEL_TRY_SEND_BOOL
                                | BUILTIN_CHANNEL_TRY_SEND_U32
                                | BUILTIN_CHANNEL_TRY_SEND_U64
                        );
                        let channel = channel_of(args)?;
                        let value = wbc_channel_send_value(id, args, handles)?;
                        let cooperative = crate::hybrid::bytecode::in_coroutine_worker();
                        let accepted = wbc_channel_send(&channel, value, try_only || cooperative)?;
                        if cooperative && !try_only && !accepted {
                            return Err(VmError::Native("E_WBC_COROUTINE_BLOCKING: Channel.Send would wait; use TrySend".into()));
                        }
                        Ok(BcValue::I64(if try_only { i64::from(accepted) } else { 0 }))
                    }
                    id if (BUILTIN_CHANNEL_RECEIVE_REF..=BUILTIN_CHANNEL_RECEIVE_BOOL).contains(&id) => {
                        let channel = channel_of(args)?;
                        let value = wbc_channel_receive(&channel)?;
                        wbc_channel_to_bc(id, value, handles)
                    }
                    BUILTIN_CHANNEL_CAPACITY => {
                        let channel = channel_of(args)?;
                        let capacity = channel.state.lock().expect("channel poisoned").capacity;
                        Ok(BcValue::I32(capacity as i32))
                    }
                    BUILTIN_CHANNEL_CLOSED => {
                        let channel = channel_of(args)?;
                        let closed = channel.state.lock().expect("channel poisoned").closed;
                        Ok(BcValue::I64(i64::from(closed)))
                    }
                    BUILTIN_CHANNEL_LENGTH => {
                        let channel = channel_of(args)?;
                        let len = channel.state.lock().expect("channel poisoned").queue.len() as i32;
                        Ok(BcValue::I32(len))
                    }
                    BUILTIN_CHANNEL_CLOSE => {
                        let channel = channel_of(args)?;
                        wbc_channel_close(&channel);
                        Ok(BcValue::I64(0))
                    }
                    id if (BUILTIN_CHANNEL_RECEIVE_OR_REF..=BUILTIN_CHANNEL_RECEIVE_OR_BOOL)
                        .contains(&id) =>
                    {
                        let channel = channel_of(args)?;
                        let maybe = wbc_channel_try_receive(&channel);
                        match maybe {
                            Some(value) => wbc_channel_to_bc(id, value, handles),
                            None => match id {
                                BUILTIN_CHANNEL_RECEIVE_OR_REF => match args.get(1).copied() {
                                    Some(value @ BcValue::Ref(_)) => Ok(value),
                                    Some(BcValue::I64(v)) => Ok(BcValue::Ref(v as u64)),
                                    _ => Ok(BcValue::Ref(0)),
                                },
                                BUILTIN_CHANNEL_RECEIVE_OR_I32 => match args.get(1) {
                                    Some(BcValue::I32(v)) => Ok(BcValue::I32(*v)),
                                    Some(BcValue::I64(v)) => Ok(BcValue::I32(*v as i32)),
                                    _ => Ok(BcValue::I32(0)),
                                },
                                BUILTIN_CHANNEL_RECEIVE_OR_I64 => match args.get(1) {
                                    Some(BcValue::I64(v)) => Ok(BcValue::I64(*v)),
                                    Some(BcValue::I32(v)) => Ok(BcValue::I64(i64::from(*v))),
                                    _ => Ok(BcValue::I64(0)),
                                },
                                BUILTIN_CHANNEL_RECEIVE_OR_F64 => match args.get(1) {
                                    Some(BcValue::F64(v)) => Ok(BcValue::F64(*v)),
                                    _ => Ok(BcValue::F64(0.0)),
                                },
                                _ => match args.get(1) {
                                    Some(BcValue::I64(v)) => Ok(BcValue::I64(*v)),
                                    Some(BcValue::Bool(v)) => Ok(BcValue::I64(i64::from(*v))),
                                    _ => Ok(BcValue::I64(0)),
                                },
                            },
                        }
                    }
                    BUILTIN_CHANNEL_TRY_RECEIVE_ANY => {
                        let channel = channel_of(args)?;
                        Ok(match wbc_channel_try_receive(&channel) {
                            Some(value) => {
                                wbc_channel_to_bc(BUILTIN_CHANNEL_RECEIVE_REF, value, handles)?
                            }
                            None => BcValue::Ref(0),
                        })
                    }
                    BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_I64
                    | BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_U64 => {
                        use crate::types::{InlineSum, InlineVariant, SumPayload, SumWidth};
                        let channel = channel_of(args)?;
                        let maybe = wbc_channel_try_receive(&channel);
                        let (layout, payload) = if id == BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_I64 {
                            let payload = maybe.map(|value| match value {
                                WbcChannelValue::I64(v) => HostValue::Int(v),
                                WbcChannelValue::I32(v) => HostValue::Int(i64::from(v)),
                                WbcChannelValue::UInt(v) => HostValue::Int(v as i64),
                                _ => HostValue::Int(0),
                            });
                            (InlineSum::Option(SumPayload::Signed(SumWidth::W64)), payload)
                        } else {
                            let payload = maybe.map(|value| match value {
                                WbcChannelValue::UInt(v) => HostValue::UInt(v),
                                WbcChannelValue::I64(v) => HostValue::UInt(v as u64),
                                WbcChannelValue::I32(v) => HostValue::UInt(v as u32 as u64),
                                _ => HostValue::UInt(0),
                            });
                            (InlineSum::Option(SumPayload::Unsigned(SumWidth::W64)), payload)
                        };
                        let variant = if payload.is_some() {
                            InlineVariant::Some
                        } else {
                            InlineVariant::None
                        };
                        let sum = HostValue::sum_value(layout, variant, payload.as_ref())
                            .ok_or_else(|| VmError::Native("invalid channel option layout".into()))?;
                        Ok(ret_value(handles, sum))
                    }
                    other => Err(VmError::Native(format!(
                        "WBC channel builtin {other} is not implemented"
                    ))),
                }
            }
            id if id == BUILTIN_SYS_OS_CALL => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let op = str_arg(handles, 0)?.to_string();
                    let mut host_args = Vec::with_capacity(args.len().saturating_sub(1));
                    for value in args.iter().skip(1) {
                        host_args.push(bc_to_host(*value, handles));
                    }
                    let result = crate::builtins::sys_os_call_values_with_args(
                        &op,
                        &host_args,
                        self.host_args.as_ref().map(|args| args.as_slice()),
                    )
                    .map_err(|error| VmError::Native(error.message))?;
                    Ok(ret_value(handles, result))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = (handles, args);
                    Err(VmError::Native(
                        "Sys.Os* builtins are not available in the WebAssembly runtime".into(),
                    ))
                }
            }
            id if id == BUILTIN_SYS_NATIVE_CALL => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let op = str_arg(handles, 0)?.to_string();
                    let mut host_args = Vec::with_capacity(args.len().saturating_sub(1));
                    for value in args.iter().skip(1) {
                        host_args.push(bc_to_host(*value, handles));
                    }
                    if op == "Sys.FsStat" {
                        if let Some(HostValue::Int(value)) = host_args.get(1).cloned() {
                            host_args[1] = HostValue::Bool(value != 0);
                        }
                    }
                    let result = crate::builtins::sys_native_call_values(
                        &op,
                        &host_args,
                        &handles.fs_grants,
                    )
                    .map_err(|error| VmError::Native(error.message))?;
                    Ok(ret_value(handles, result))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = (handles, args);
                    Err(VmError::Native(
                        "Sys.* builtins are not available in the WebAssembly runtime".into(),
                    ))
                }
            }
            id if id == BUILTIN_SYS_SYNC_CALL => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let op = str_arg(handles, 0)?.to_string();
                    let mut host_args = Vec::with_capacity(args.len().saturating_sub(1));
                    for value in args.iter().skip(1) {
                        host_args.push(bc_to_host(*value, handles));
                    }
                    let bool_positions: &[usize] = match op.as_str() {
                        "Sys.SyncAtomBoolNew" => &[0],
                        "Sys.SyncAtomBoolStore" => &[1],
                        "Sys.SyncAtomBoolCas" => &[1, 2],
                        _ => &[],
                    };
                    for &index in bool_positions {
                        if let Some(HostValue::Int(value)) = host_args.get(index).cloned() {
                            host_args[index] = HostValue::Bool(value != 0);
                        }
                    }
                    let result = crate::builtins::sys_sync_call_values(&op, &host_args)
                        .map_err(|error| VmError::Native(error.message))?;
                    Ok(ret_value(handles, result))
                }
                #[cfg(target_arch = "wasm32")]
                {
                    let _ = (handles, args);
                    Err(VmError::Native(
                        "Sys.Sync* builtins are not available in the WebAssembly runtime".into(),
                    ))
                }
            }
            id if (BUILTIN_LOG_CONFIGURE..=BUILTIN_LOG_ERROR).contains(&id) => {
                use crate::logging::{self, Appender, Format, Level};
                let emit = |level: Level, line: &str| {
                    if line.is_empty() {
                        return;
                    }
                    if level >= Level::Warn {
                        eprintln!("{line}");
                    } else {
                        println!("{line}");
                    }
                };
                let level_arg = |index: usize| -> Result<Level, VmError> {
                    let text = str_arg(handles, index)?;
                    Level::parse(text.as_ref())
                        .ok_or_else(|| VmError::Native(format!("unknown log level `{text}`")))
                };
                match id {
                    BUILTIN_LOG_CONFIGURE => {
                        let path = str_arg(handles, 0)?.to_string();
                        let level = level_arg(1)?;
                        let max_bytes = int_arg(2)?;
                        let max_files = int_arg(3)?;
                        let path = if path.is_empty() {
                            None
                        } else {
                            Some(std::path::PathBuf::from(path))
                        };
                        logging::configure(path, level, max_bytes, max_files, false)
                            .map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_SET_LEVEL => {
                        logging::set_level(level_arg(0)?).map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_SET_FORMAT => {
                        let text = str_arg(handles, 0)?;
                        let format = Format::parse(text.as_ref()).ok_or_else(|| {
                            VmError::Native(format!("unknown log format `{text}`"))
                        })?;
                        logging::set_format(format).map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_SET_APPENDER => {
                        let text = str_arg(handles, 0)?;
                        let appender = Appender::parse(text.as_ref()).ok_or_else(|| {
                            VmError::Native(format!("unknown log appender `{text}`"))
                        })?;
                        logging::set_appender(appender).map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_SET_LOGGER => {
                        logging::set_logger(str_arg(handles, 0)?.to_string())
                            .map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_SET_MAX_LINES => {
                        logging::set_max_lines(int_arg(0)?).map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_SET_CLOCK => {
                        let ms = int_arg(0)?;
                        logging::set_clock(if ms < 0 { None } else { Some(ms) })
                            .map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_LEVEL => Ok(ret_str(handles, logging::level_name())),
                    BUILTIN_LOG_FLUSH => Ok(BcValue::I64(0)),
                    BUILTIN_LOG_INFO_FIELDS | BUILTIN_LOG_EVENT => {
                        let (level, message, fields) = if id == BUILTIN_LOG_INFO_FIELDS {
                            (
                                Level::Info,
                                str_arg(handles, 0)?.to_string(),
                                ref_arg(handles, 1)?,
                            )
                        } else {
                            (
                                level_arg(0)?,
                                str_arg(handles, 1)?.to_string(),
                                ref_arg(handles, 2)?,
                            )
                        };
                        let line = logging::record(level, &message, Some(&fields))
                            .map_err(VmError::Native)?;
                        if logging::console_enabled() {
                            emit(level, &line);
                        }
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_LOG_TRACE
                    | BUILTIN_LOG_DEBUG
                    | BUILTIN_LOG_INFO
                    | BUILTIN_LOG_WARN
                    | BUILTIN_LOG_ERROR => {
                        let level = match id {
                            BUILTIN_LOG_TRACE => Level::Trace,
                            BUILTIN_LOG_DEBUG => Level::Debug,
                            BUILTIN_LOG_INFO => Level::Info,
                            BUILTIN_LOG_WARN => Level::Warn,
                            _ => Level::Error,
                        };
                        if !logging::enabled(level) {
                            return Ok(BcValue::I64(0));
                        }
                        let template = str_arg(handles, 0)?.to_string();
                        let mut values = Vec::with_capacity(args.len().saturating_sub(1));
                        for value in args.iter().skip(1) {
                            values.push(bc_to_host(*value, handles));
                        }
                        let message = logging::format_message(&template, &values)
                            .map_err(VmError::Native)?;
                        let line = logging::record(level, &message, None)
                            .map_err(VmError::Native)?;
                        if logging::console_enabled() {
                            emit(level, &line);
                        }
                        Ok(BcValue::I64(0))
                    }
                    _ => unreachable!(),
                }
            }
            id if id == BUILTIN_CHANNEL_SELECT => {
                let left = wbc_channel_lookup(args.first().copied().unwrap_or(BcValue::Ref(0)))?;
                let right = wbc_channel_lookup(args.get(1).copied().unwrap_or(BcValue::Ref(0)))?;
                check_field_channel_namespace(&left,self.symbols)?;check_field_channel_namespace(&right,self.symbols)?;
                if [&left,&right].iter().any(|channel|channel.field_identity.as_ref().is_some_and(|(_,kind)|*kind==super::channel_field::Kind::String)){return Err(field_channel_error());}
                let index = wbc_channel_select(&left, &right)?;
                Ok(BcValue::I32(index))
            }
            id if (BUILTIN_CRYPTO_SHA256..=BUILTIN_RUNTIME_VERSION).contains(&id)
                || (BUILTIN_RUNTIME_PLATFORM..=BUILTIN_CRYPTO_PBKDF2_SHA256_HEX)
                    .contains(&id) =>
            {
                use base64::Engine as _;
                use sha2::Digest as _;
                let text_arg = |handles: &HostHandleTable, i: usize| -> Result<String, VmError> {
                    Ok(str_arg(handles, i)?.to_string())
                };
                match id {
                    BUILTIN_CRYPTO_SHA256 => {
                        let text = text_arg(handles, 0)?;
                        Ok(ret_str(handles, hex::encode(sha2::Sha256::digest(text.as_bytes()))))
                    }
                    BUILTIN_CRYPTO_SHA1 => {
                        let text = text_arg(handles, 0)?;
                        Ok(ret_str(handles, hex::encode(sha1::Sha1::digest(text.as_bytes()))))
                    }
                    BUILTIN_CRYPTO_SHA512 => {
                        let text = text_arg(handles, 0)?;
                        Ok(ret_str(handles, hex::encode(sha2::Sha512::digest(text.as_bytes()))))
                    }
                    BUILTIN_CRYPTO_SHA1_HEX | BUILTIN_CRYPTO_SHA256_HEX => {
                        let text = text_arg(handles, 0)?;
                        let bytes = hex::decode(text.trim())
                            .map_err(|e| VmError::Native(format!("Crypto hash hex: {e}")))?;
                        let digest = if id == BUILTIN_CRYPTO_SHA1_HEX {
                            hex::encode(sha1::Sha1::digest(&bytes))
                        } else {
                            hex::encode(sha2::Sha256::digest(&bytes))
                        };
                        Ok(ret_str(handles, digest))
                    }
                    BUILTIN_CRYPTO_HMAC_SHA256 => {
                        let key = text_arg(handles, 0)?;
                        let message = text_arg(handles, 1)?;
                        let bytes = crate::builtins::hmac_sha256_bytes(key.as_bytes(), message.as_bytes())
                            .map_err(VmError::Native)?;
                        Ok(ret_str(handles, hex::encode(bytes)))
                    }
                    BUILTIN_CRYPTO_PBKDF2_SHA256 => {
                        let password = text_arg(handles, 0)?;
                        let salt = text_arg(handles, 1)?;
                        let iterations = int_arg(2)?;
                        if iterations <= 0 || iterations > i64::from(u32::MAX) {
                            return Err(VmError::Native(
                                "crypto.pbkdf2_sha256: iterations must be between 1 and 4294967295"
                                    .into(),
                            ));
                        }
                        let text = crate::builtins::pbkdf2_sha256_hex(
                            password.as_bytes(),
                            salt.as_bytes(),
                            iterations as u32,
                        )
                        .map_err(VmError::Native)?;
                        Ok(ret_str(handles, text))
                    }
                    BUILTIN_CRYPTO_BASE64_ENCODE => {
                        let text = text_arg(handles, 0)?;
                        Ok(ret_str(
                            handles,
                            base64::engine::general_purpose::STANDARD.encode(text.as_bytes()),
                        ))
                    }
                    BUILTIN_CRYPTO_BASE64_DECODE => {
                        let text = text_arg(handles, 0)?;
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(text.as_bytes())
                            .map_err(|e| VmError::Native(format!("crypto.base64_decode: {e}")))?;
                        Ok(ret_str(handles, String::from_utf8_lossy(&bytes).to_string()))
                    }
                    BUILTIN_CRYPTO_HEX_DECODE => {
                        let text = text_arg(handles, 0)?;
                        let bytes = hex::decode(text.trim())
                            .map_err(|e| VmError::Native(format!("crypto.hex_decode: {e}")))?;
                        Ok(ret_str(handles, String::from_utf8_lossy(&bytes).to_string()))
                    }
                    BUILTIN_COMPRESS_GZIP_BASE64 | BUILTIN_COMPRESS_ZLIB_BASE64 => {
                        use flate2::write::{GzEncoder, ZlibEncoder};
                        use std::io::Write as _;
                        let text = text_arg(handles, 0)?;
                        let bytes = if id == BUILTIN_COMPRESS_GZIP_BASE64 {
                            let mut encoder =
                                GzEncoder::new(Vec::new(), flate2::Compression::default());
                            encoder
                                .write_all(text.as_bytes())
                                .map_err(|e| VmError::Native(format!("compress: {e}")))?;
                            encoder
                                .finish()
                                .map_err(|e| VmError::Native(format!("compress: {e}")))?
                        } else {
                            let mut encoder =
                                ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                            encoder
                                .write_all(text.as_bytes())
                                .map_err(|e| VmError::Native(format!("compress: {e}")))?;
                            encoder
                                .finish()
                                .map_err(|e| VmError::Native(format!("compress: {e}")))?
                        };
                        Ok(ret_str(
                            handles,
                            base64::engine::general_purpose::STANDARD.encode(bytes),
                        ))
                    }
                    BUILTIN_COMPRESS_GUNZIP_BASE64 | BUILTIN_COMPRESS_UNZLIB_BASE64 => {
                        use flate2::read::{GzDecoder, ZlibDecoder};
                        use std::io::Read as _;
                        let text = text_arg(handles, 0)?;
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(text.as_bytes())
                            .map_err(|e| VmError::Native(format!("compress: {e}")))?;
                        let mut out = Vec::new();
                        if id == BUILTIN_COMPRESS_GUNZIP_BASE64 {
                            GzDecoder::new(bytes.as_slice())
                                .read_to_end(&mut out)
                                .map_err(|e| VmError::Native(format!("compress: {e}")))?;
                        } else {
                            ZlibDecoder::new(bytes.as_slice())
                                .read_to_end(&mut out)
                                .map_err(|e| VmError::Native(format!("compress: {e}")))?;
                        }
                        Ok(ret_str(handles, String::from_utf8_lossy(&out).to_string()))
                    }
                    BUILTIN_RANDOM_INT => {
                        let min = int_arg(0)? as i32;
                        let max = int_arg(1)? as i32;
                        if max <= min {
                            return Ok(BcValue::I32(min));
                        }
                        let range = (i64::from(max) - i64::from(min)) as u64;
                        let value = self.random.draw() % range;
                        Ok(BcValue::I32((i64::from(min) + value as i64) as i32))
                    }
                    BUILTIN_RANDOM_FLOAT => Ok(BcValue::F64(self.random.unit())),
                    BUILTIN_FS_READ_TO_STRING => {
                        let path = text_arg(handles, 0)?;
                        let text = std::fs::read_to_string(&path).map_err(|e| {
                            VmError::Native(format!("fs.read_to_string({path}): {e}"))
                        })?;
                        Ok(ret_str(handles, text))
                    }
                    BUILTIN_FS_WRITE_STRING => {
                        let path = text_arg(handles, 0)?;
                        let text = text_arg(handles, 1)?;
                        std::fs::write(&path, text).map_err(|e| {
                            VmError::Native(format!("fs.write_string({path}): {e}"))
                        })?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_FS_EXISTS => {
                        let path = text_arg(handles, 0)?;
                        Ok(BcValue::I64(i64::from(std::path::Path::new(&path).exists())))
                    }
                    BUILTIN_FS_REMOVE => {
                        let path = text_arg(handles, 0)?;
                        let p = std::path::Path::new(&path);
                        let result = if p.is_dir() {
                            std::fs::remove_dir_all(p)
                        } else {
                            std::fs::remove_file(p)
                        };
                        result.map_err(|e| VmError::Native(format!("fs.remove({path}): {e}")))?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_FS_CREATE_DIR_ALL => {
                        let path = text_arg(handles, 0)?;
                        std::fs::create_dir_all(&path).map_err(|e| {
                            VmError::Native(format!("fs.create_dir_all({path}): {e}"))
                        })?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_FS_LIST_DIR => {
                        let path = text_arg(handles, 0)?;
                        let mut entries = Vec::new();
                        for entry in std::fs::read_dir(&path).map_err(|e| {
                            VmError::Native(format!("fs.list_dir({path}): {e}"))
                        })? {
                            entries.push(entry.map_err(|e| VmError::Native(format!("fs.list_dir: {e}")))?.file_name().to_string_lossy().to_string());
                        }
                        entries.sort();
                        let values = entries.into_iter().map(HostValue::str).collect();
                        Ok(ret_value(handles, HostValue::array(values)))
                    }
                    BUILTIN_FS_CWD => {
                        let cwd = std::env::current_dir()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                        Ok(ret_str(handles, cwd))
                    }
                    BUILTIN_FS_CANONICALIZE => {
                        let path = text_arg(handles, 0)?;
                        let canon = std::fs::canonicalize(&path).map_err(|e| {
                            VmError::Native(format!("fs.canonicalize({path}): {e}"))
                        })?;
                        Ok(ret_str(handles, canon.display().to_string()))
                    }
                    BUILTIN_OS_GETENV => {
                        let key = text_arg(handles, 0)?;
                        Ok(ret_str(handles, std::env::var(&key).unwrap_or_default()))
                    }
                    BUILTIN_OS_ARGS => {
                        let values = host_args
                            .as_deref()
                            .map(|args| args.iter().cloned().map(HostValue::str).collect())
                            .unwrap_or_default();
                        Ok(ret_value(handles, HostValue::array(values)))
                    }
                    BUILTIN_OS_PLATFORM => {
                        Ok(ret_str(handles, std::env::consts::OS.to_string()))
                    }
                    BUILTIN_UUID_NEW | BUILTIN_UUID_V7 => {
                        let mut bytes = [0u8; 16];
                        for chunk in bytes.chunks_mut(8) {
                            chunk.copy_from_slice(&self.random.draw().to_le_bytes());
                        }
                        if id == BUILTIN_UUID_V7 {
                            let millis = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(0);
                            let stamp = millis.to_be_bytes();
                            bytes[..6].copy_from_slice(&stamp[2..]);
                            bytes[6] = (bytes[6] & 0x0f) | 0x70;
                        } else {
                            bytes[6] = (bytes[6] & 0x0f) | 0x40;
                        }
                        bytes[8] = (bytes[8] & 0x3f) | 0x80;
                        let hex = hex::encode(bytes);
                        let uuid = format!(
                            "{}-{}-{}-{}-{}",
                            &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]
                        );
                        Ok(ret_str(handles, uuid))
                    }
                    BUILTIN_RUNTIME_VERSION => {
                        Ok(ret_str(handles, crate::runtime_info::LANGUAGE_VERSION.to_string()))
                    }
                    BUILTIN_RUNTIME_PLATFORM
                    | BUILTIN_RUNTIME_CPU
                    | BUILTIN_RUNTIME_MEMORY
                    | BUILTIN_RUNTIME_DISKS
                    | BUILTIN_RUNTIME_GPUS
                    | BUILTIN_RUNTIME_INFO => {
                        let name = match id {
                            BUILTIN_RUNTIME_PLATFORM => "Runtime.Platform",
                            BUILTIN_RUNTIME_CPU => "Runtime.Cpu",
                            BUILTIN_RUNTIME_MEMORY => "Runtime.Memory",
                            BUILTIN_RUNTIME_DISKS => "Runtime.Disks",
                            BUILTIN_RUNTIME_GPUS => "Runtime.Gpus",
                            _ => "Runtime.Info",
                        };
                        let value = crate::runtime_info::call(name)
                            .ok_or_else(|| VmError::Native(format!("unknown runtime builtin {name}")))?;
                        Ok(ret_json(handles, value))
                    }
                    BUILTIN_CRYPTO_HMAC_SHA256_HEX => {
                        let key_hex = text_arg(handles, 0)?;
                        let msg_hex = text_arg(handles, 1)?;
                        let key = hex::decode(key_hex.trim()).map_err(|e| {
                            VmError::Native(format!("Crypto.HmacSha256Hex: {e}"))
                        })?;
                        let msg = hex::decode(msg_hex.trim()).map_err(|e| {
                            VmError::Native(format!("Crypto.HmacSha256Hex: {e}"))
                        })?;
                        let bytes = crate::builtins::hmac_sha256_bytes(&key, &msg)
                            .map_err(VmError::Native)?;
                        Ok(ret_str(handles, hex::encode(bytes)))
                    }
                    BUILTIN_CRYPTO_PBKDF2_SHA256_HEX => {
                        let password_hex = text_arg(handles, 0)?;
                        let salt_hex = text_arg(handles, 1)?;
                        let iterations = int_arg(2)?;
                        if iterations <= 0 || iterations > i64::from(u32::MAX) {
                            return Err(VmError::Native(
                                "crypto.pbkdf2_sha256_hex: iterations must be between 1 and 4294967295"
                                    .into(),
                            ));
                        }
                        let password = hex::decode(password_hex.trim()).map_err(|e| {
                            VmError::Native(format!("Crypto.Pbkdf2Sha256Hex: {e}"))
                        })?;
                        let salt = hex::decode(salt_hex.trim()).map_err(|e| {
                            VmError::Native(format!("Crypto.Pbkdf2Sha256Hex: {e}"))
                        })?;
                        let text = crate::builtins::pbkdf2_sha256_hex(
                            &password,
                            &salt,
                            iterations as u32,
                        )
                        .map_err(VmError::Native)?;
                        Ok(ret_str(handles, text))
                    }
                    _ => unreachable!(),
                }
            }
            BUILTIN_REFLECT_NEW => {
                let target = str_arg(handles, 0)?.to_string();
                if symbols.is_some_and(|s|s.private_fields.cannot_reflect_construct(&target)){
                    return Err(VmError::Native("E_PRIVATE_FIELD_SCOPE: Reflect.New cannot construct private-bearing class".into()));
                }
                let table_text = str_arg(handles, 1)?;
                let table: serde_json::Value = serde_json::from_str(&table_text)
                    .map_err(|e| VmError::Native(format!("invalid reflection constructor table: {e}")))?;
                let Some(entry) = table
                    .get("classes")
                    .and_then(|classes| classes.get(&target))
                else {
                    return Err(VmError::Native(format!("unknown type `{target}`")));
                };
                if entry.get("ok").and_then(|value| value.as_bool()) != Some(true) {
                    let message = entry
                        .get("error")
                        .and_then(|value| value.as_str())
                        .unwrap_or("Reflect.New cannot initialize this class");
                    return Err(VmError::Native(message.to_string()));
                }
                let key = entry
                    .get("key")
                    .and_then(|value| value.as_str())
                    .unwrap_or(&target)
                    .to_string();
                let name = entry
                    .get("name")
                    .and_then(|value| value.as_str())
                    .unwrap_or(&target)
                    .to_string();
                if key.starts_with(crate::hybrid::container::private_field_map::PREFIX)||symbols.is_some_and(|s|s.private_fields.cannot_reflect_construct(&name)
                    || s.private_fields.cannot_reflect_construct(key.rsplit("::").next().unwrap_or(&key))){
                    return Err(VmError::Native("E_PRIVATE_FIELD_SCOPE: reflected class table cannot construct private-bearing class".into()));
                }
                let mut fields = Vec::new();
                for field in entry
                    .get("fields")
                    .and_then(|value| value.as_array())
                    .into_iter()
                    .flatten()
                {
                    let Some(field_name) = field.get(0).and_then(|value| value.as_str()) else {
                        continue;
                    };
                    let kind = field.get(1).and_then(|value| value.as_str()).unwrap_or("void");
                    let value = match kind {
                        "bool" => HostValue::Bool(false),
                        "signed" => HostValue::Int(0),
                        "unsigned" => HostValue::UInt(0),
                        "float" => HostValue::Float(0.0),
                        "string" => HostValue::str(""),
                        "json" => HostValue::json(serde_json::Value::Null),
                        "array" => HostValue::array(Vec::new()),
                        "list" => HostValue::list(Vec::new()),
                        "map" => HostValue::map(Vec::new()),
                        "set" => HostValue::set(Vec::new()),
                        "queue" => HostValue::queue(VecDeque::new()),
                        "ptr" => HostValue::Ptr(0),
                        _ => HostValue::Void,
                    };
                    fields.push((field_name.to_string(), value));
                }
                let object = Obj { key, name, fields };
                Ok(ret_value(handles, HostValue::obj(object)))
            }
            id if (BUILTIN_REFLECT_FIELD_SET_I32..=BUILTIN_REFLECT_FIELD_SET_REF)
                .contains(&id) =>
            {
                let receiver = ref_arg(handles, 0)?;
                let field = str_arg(handles, 1)?;
                let value = match id {
                    BUILTIN_REFLECT_FIELD_SET_I32 => {
                        HostValue::Int(i64::from(int_arg(2)? as i32))
                    }
                    BUILTIN_REFLECT_FIELD_SET_I64 => HostValue::Int(int_arg(2)?),
                    BUILTIN_REFLECT_FIELD_SET_F64 => match args.get(2) {
                        Some(BcValue::F64(v)) => HostValue::Float(*v),
                        _ => return Err(VmError::Native("field_set expects f64".into())),
                    },
                    BUILTIN_REFLECT_FIELD_SET_BOOL => match args.get(2) {
                        Some(BcValue::I64(v)) => HostValue::Bool(*v != 0),
                        Some(BcValue::Bool(v)) => HostValue::Bool(*v),
                        _ => return Err(VmError::Native("field_set expects bool".into())),
                    },
                    _ => match args.get(2).copied() {
                        Some(BcValue::Ref(0)) => HostValue::Void,
                        Some(BcValue::Ref(h)) => handles
                            .resolve(h)
                            .cloned()
                            .ok_or_else(|| VmError::Native("invalid field_set handle".into()))?,
                        Some(other) => bc_to_host(other, handles),
                        None => HostValue::Void,
                    },
                };
                let HostValue::Obj(object) = receiver else {
                    return Err(VmError::Native("Reflect.FieldSet expects a class instance".into()));
                };
                if symbols.is_some_and(|s|s.private_fields.check_reflected_write(s,&object,field.as_ref()).is_err()){
                    return Ok(BcValue::I64(0));
                }
                // Reflective writes have no verified Task field authority.
                // Deny declared field slots (even empty) and any foreign
                // wrapper still holding an exact task pin before mutation.
                if symbols.is_some_and(|s|object.wbc_nominal.as_ref().and_then(|(_,id)|s.type_def(TypeHandle(*id))).is_some_and(|def|def.fields.iter().any(|f|f.name==field.as_ref()&&super::task_field::is_field(&f.ty)))){
                    return Ok(BcValue::I64(0));
                }
                let mut borrowed = object
                    .try_borrow_mut()
                    .map_err(|_| VmError::Native("Reflect.FieldSet receiver is borrowed".into()))?;
                let Some((_, slot)) = borrowed
                    .fields
                    .iter_mut()
                    .find(|(name, _)| name == field.as_ref())
                else {
                    return Ok(BcValue::I64(0));
                };
                if matches!(slot,HostValue::WbcFieldTask(_))||matches!(value,HostValue::WbcFieldTask(_)){return Ok(BcValue::I64(0));}
                *slot = value;
                Ok(BcValue::I64(1))
            }
            id if (BUILTIN_REFLECT_KIND..=BUILTIN_REFLECT_FIELD_GET).contains(&id) => {
                let table_text = str_arg(handles, 0)?;
                let table: serde_json::Value = serde_json::from_str(&table_text)
                    .map_err(|e| VmError::Native(format!("invalid reflection table: {e}")))?;
                let arity = match id {
                    BUILTIN_REFLECT_KIND | BUILTIN_REFLECT_FIELDS | BUILTIN_REFLECT_ANNOTATIONS => 1,
                    BUILTIN_REFLECT_HAS | BUILTIN_REFLECT_FIELD_TYPE
                    | BUILTIN_REFLECT_FIELD_ANNOTATIONS => 2,
                    BUILTIN_REFLECT_GET => 3,
                    BUILTIN_REFLECT_FIELD_GET => 4,
                    _ => unreachable!(),
                };
                let mut runtime_args = Vec::with_capacity(arity);
                for i in 0..arity {
                    runtime_args.push(str_arg(handles, i + 1)?.to_string());
                }
                if table.get("normalize_last").and_then(|v| v.as_bool()) == Some(true) {
                    if let Some(last) = runtime_args.last_mut() {
                        if let Some(index) = crate::ast::parse_reflect_index(last) {
                            *last = index.to_string();
                        }
                    }
                }
                let mut selected = table.get("fallback");
                if let Some(rows) = table.get("rows").and_then(|v| v.as_array()) {
                    for row in rows {
                        let Some(selectors) = row.get("selectors").and_then(|v| v.as_array()) else {
                            continue;
                        };
                        if selectors.len() != runtime_args.len() {
                            continue;
                        }
                        if selectors.iter().zip(runtime_args.iter()).all(|(selector, arg)| {
                            selector.as_str() == Some(arg.as_str())
                        }) {
                            selected = row.get("answer");
                            break;
                        }
                    }
                }
                let answer = selected
                    .ok_or_else(|| VmError::Native("reflection table has no answer".into()))?;
                let kind = answer.get("kind").and_then(|v| v.as_str()).unwrap_or("text");
                match kind {
                    "text" => {
                        let text = answer
                            .get("value")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        Ok(ret_str(handles, text.to_owned()))
                    }
                    "flag" => {
                        let flag = answer
                            .get("value")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        Ok(BcValue::I64(i64::from(flag)))
                    }
                    "names" => {
                        let names = answer
                            .get("value")
                            .and_then(|v| v.as_array())
                            .cloned()
                            .unwrap_or_default();
                        let values = names
                            .into_iter()
                            .filter_map(|v| v.as_str().map(|s| HostValue::str(s.to_owned())))
                            .collect();
                        Ok(ret_value(handles, HostValue::array(values)))
                    }
                    _ => Err(VmError::Native("unknown reflection answer kind".into())),
                }
            }
            id if (BUILTIN_SIMD_INT32X4..=BUILTIN_SIMD_EQUALS).contains(&id) => {
                if id == BUILTIN_SIMD_EQUALS {
                    let left = ref_arg(handles, 0)?;
                    let right = ref_arg(handles, 1)?;
                    return Ok(BcValue::I64(i64::from(values_equal(&left, &right))));
                }
                use crate::ir::{SimdLanePermutation, SimdOp, SimdWordBits, SimdWordShift, SimdWordShiftKind};
                let immediate = match id {
                    BUILTIN_SIMD_PERMUTE_INT32 | BUILTIN_SIMD_PERMUTE_FLOAT32
                    | BUILTIN_SIMD_SHL_INT32 | BUILTIN_SIMD_SHR_LOGICAL_INT32
                    | BUILTIN_SIMD_SHR_ARITHMETIC_INT32 | BUILTIN_SIMD_LANE_FLOAT32
                    | BUILTIN_SIMD_LANE => Some(int_arg(1)?),
                    _ => None,
                };
                let immediate_value = immediate.unwrap_or(0);
                let op = match id {
                    BUILTIN_SIMD_INT32X4 => SimdOp::Int32x4,
                    BUILTIN_SIMD_FLOAT32X4 => SimdOp::Float32x4,
                    BUILTIN_SIMD_ADD_FLOAT32 => SimdOp::AddFloat32,
                    BUILTIN_SIMD_MUL_FLOAT32 => SimdOp::MulFloat32,
                    BUILTIN_SIMD_ADD_FLOAT32_CANONICAL => SimdOp::AddFloat32Canonical,
                    BUILTIN_SIMD_SUB_FLOAT32_CANONICAL => SimdOp::SubFloat32Canonical,
                    BUILTIN_SIMD_MUL_FLOAT32_CANONICAL => SimdOp::MulFloat32Canonical,
                    BUILTIN_SIMD_DIV_FLOAT32_CANONICAL => SimdOp::DivFloat32Canonical,
                    BUILTIN_SIMD_FLOAT32X4_TO_RAW_BITS => SimdOp::Float32x4ToRawBits,
                    BUILTIN_SIMD_FLOAT32X4_FROM_RAW_BITS => SimdOp::Float32x4FromRawBits,
                    BUILTIN_SIMD_PERMUTE_INT32 => SimdOp::PermuteInt32(
                        SimdLanePermutation::from_bits(immediate_value as u8),
                    ),
                    BUILTIN_SIMD_PERMUTE_FLOAT32 => SimdOp::PermuteFloat32(
                        SimdLanePermutation::from_bits(immediate_value as u8),
                    ),
                    BUILTIN_SIMD_AND_INT32 => SimdOp::Int32WordBits(SimdWordBits::And),
                    BUILTIN_SIMD_OR_INT32 => SimdOp::Int32WordBits(SimdWordBits::Or),
                    BUILTIN_SIMD_XOR_INT32 => SimdOp::Int32WordBits(SimdWordBits::Xor),
                    BUILTIN_SIMD_NOT_INT32 => SimdOp::Int32WordBits(SimdWordBits::Not),
                    BUILTIN_SIMD_BITSELECT_INT32 => SimdOp::Int32WordBits(SimdWordBits::Select),
                    BUILTIN_SIMD_SHL_INT32 => SimdOp::Int32WordShift(SimdWordShift::from_parts(
                        SimdWordShiftKind::Left,
                        immediate_value as u8,
                    )),
                    BUILTIN_SIMD_SHR_LOGICAL_INT32 => {
                        SimdOp::Int32WordShift(SimdWordShift::from_parts(
                            SimdWordShiftKind::RightLogical,
                            immediate_value as u8,
                        ))
                    }
                    BUILTIN_SIMD_SHR_ARITHMETIC_INT32 => {
                        SimdOp::Int32WordShift(SimdWordShift::from_parts(
                            SimdWordShiftKind::RightArithmetic,
                            immediate_value as u8,
                        ))
                    }
                    BUILTIN_SIMD_LESS_FLOAT32 => SimdOp::LessFloat32,
                    BUILTIN_SIMD_SELECT_FLOAT32 => SimdOp::SelectFloat32,
                    BUILTIN_SIMD_LESS_INT32 => SimdOp::LessInt32,
                    BUILTIN_SIMD_SELECT_INT32 => SimdOp::SelectInt32,
                    BUILTIN_SIMD_MASK_BITS => SimdOp::MaskBits,
                    BUILTIN_SIMD_MIN_INT32 => SimdOp::MinInt32,
                    BUILTIN_SIMD_MAX_INT32 => SimdOp::MaxInt32,
                    BUILTIN_SIMD_CLAMP_INT32 => SimdOp::ClampInt32,
                    BUILTIN_SIMD_SUM_WIDE_INT32 => SimdOp::SumWideInt32,
                    BUILTIN_SIMD_SUM_FLOAT32 => SimdOp::SumFloat32,
                    BUILTIN_SIMD_MIN_FLOAT32 => SimdOp::MinFloat32,
                    BUILTIN_SIMD_MAX_FLOAT32 => SimdOp::MaxFloat32,
                    BUILTIN_SIMD_LANE_FLOAT32 => SimdOp::LaneFloat32(immediate_value as u8),
                    BUILTIN_SIMD_ADD => SimdOp::Add,
                    BUILTIN_SIMD_SUB => SimdOp::Sub,
                    BUILTIN_SIMD_MUL => SimdOp::Mul,
                    BUILTIN_SIMD_LANE => SimdOp::Lane(immediate_value as u8),
                    BUILTIN_SIMD_SIZE_OF => SimdOp::SizeOf,
                    BUILTIN_SIMD_ALIGN_OF => SimdOp::AlignOf,
                    BUILTIN_SIMD_LOAD => SimdOp::Load,
                    BUILTIN_SIMD_STORE => SimdOp::Store,
                    BUILTIN_SIMD_LOAD_FLOAT32 => SimdOp::LoadFloat32,
                    BUILTIN_SIMD_STORE_FLOAT32 => SimdOp::StoreFloat32,
                    BUILTIN_SIMD_LOAD_FLOAT32_TAIL => SimdOp::LoadFloat32Tail,
                    BUILTIN_SIMD_STORE_FLOAT32_TAIL => SimdOp::StoreFloat32Tail,
                    BUILTIN_SIMD_LOAD_INT32_TAIL => SimdOp::LoadInt32Tail,
                    BUILTIN_SIMD_STORE_INT32_TAIL => SimdOp::StoreInt32Tail,
                    _ => unreachable!(),
                };
                let sig = crate::hybrid::bytecode::builtin_sig(id)
                    .ok_or_else(|| VmError::Native(format!("unknown SIMD builtin {id}")))?;
                let runtime_len = if immediate.is_some() {
                    sig.params.len() - 1
                } else {
                    sig.params.len()
                };
                let mut host_args = Vec::with_capacity(runtime_len);
                for i in 0..runtime_len {
                    let value = args
                        .get(i)
                        .copied()
                        .ok_or_else(|| VmError::Native(format!("missing SIMD arg {i}")))?;
                    host_args.push(bc_to_host(value, handles));
                }
                let value = crate::builtins::call_simd(
                    op,
                    &host_args,
                    0,
                    crate::Span::default(),
                )
                .map_err(|e| VmError::Native(e.message))?;
                let result = match sig.ret {
                    RegType::I32 => match value {
                        HostValue::Int(v) => BcValue::I32(v as i32),
                        HostValue::UInt(v) => BcValue::I32(v as u32 as i32),
                        HostValue::Void => BcValue::I32(0),
                        _ => return Err(VmError::Native("SIMD result is not i32".into())),
                    },
                    RegType::I64 => match value {
                        HostValue::Int(v) => BcValue::I64(v),
                        HostValue::UInt(v) => BcValue::I64(v as i64),
                        HostValue::Bool(v) => BcValue::I64(i64::from(v)),
                        HostValue::Void => BcValue::I64(0),
                        _ => return Err(VmError::Native("SIMD result is not i64".into())),
                    },
                    RegType::F64 => match value {
                        HostValue::Float(v) => BcValue::F64(v),
                        _ => return Err(VmError::Native("SIMD result is not f64".into())),
                    },
                    RegType::Ref => BcValue::Ref(handles.insert(value, TypeHandle(0))),
                    RegType::Bool => match value {
                        HostValue::Bool(v) => BcValue::Bool(v),
                        HostValue::Int(v) => BcValue::Bool(v != 0),
                        _ => return Err(VmError::Native("SIMD result is not bool".into())),
                    },
                    RegType::Void => BcValue::I64(0),
                };
                Ok(result)
            }
            id if (BUILTIN_MEMVIEW_NEW..=BUILTIN_BYTES_VIEW).contains(&id) => {
                match id {
                    BUILTIN_MEMVIEW_NEW => {
                        let data = match ref_arg(handles, 0)? {
                            HostValue::Bytes(data) => data,
                            _ => return Err(VmError::Native("window owner must be byte[]".into())),
                        };
                        let start = int_arg(1)?;
                        let end = int_arg(2)?;
                        let n = data.borrow().len() as i64;
                        if start < 0 || end < start || end > n {
                            return Err(VmError::Native("window range out of bounds".into()));
                        }
                        let value = HostValue::memview(data, start as usize, (end - start) as usize);
                        Ok(BcValue::Ref(handles.insert(value, TypeHandle(0))))
                    }
                    BUILTIN_BYTES_VIEW => {
                        let data = match ref_arg(handles, 0)? {
                            HostValue::Bytes(data) => data,
                            _ => return Err(VmError::Native("View expects byte[]".into())),
                        };
                        let len = data.borrow().len();
                        let value = HostValue::memview(data, 0, len);
                        Ok(BcValue::Ref(handles.insert(value, TypeHandle(0))))
                    }
                    BUILTIN_MEMVIEW_LEN => {
                        let view = match ref_arg(handles, 0)? {
                            HostValue::MemView(view) => view,
                            _ => return Err(VmError::Native("memview.Len expects memview".into())),
                        };
                        check_memview(&view)?;
                        Ok(BcValue::I32(view.len as i32))
                    }
                    BUILTIN_MEMVIEW_GET => {
                        let view = match ref_arg(handles, 0)? {
                            HostValue::MemView(view) => view,
                            _ => return Err(VmError::Native("memview.Get expects memview".into())),
                        };
                        check_memview(&view)?;
                        let index = int_arg(1)?;
                        if index < 0 || index as usize >= view.len {
                            return Err(VmError::Native(format!(
                                "memview index {index} out of bounds (view length {})",
                                view.len
                            )));
                        }
                        let byte = view.data.borrow()[view.offset + index as usize];
                        Ok(BcValue::I32(i32::from(byte)))
                    }
                    BUILTIN_MEMVIEW_SET => {
                        let view = match ref_arg(handles, 0)? {
                            HostValue::MemView(view) => view,
                            _ => return Err(VmError::Native("memview.Set expects memview".into())),
                        };
                        check_memview(&view)?;
                        let index = int_arg(1)?;
                        let value = int_arg(2)? as u8;
                        if index < 0 || index as usize >= view.len {
                            return Err(VmError::Native(format!(
                                "memview index {index} out of bounds (view length {})",
                                view.len
                            )));
                        }
                        view.data.borrow_mut()[view.offset + index as usize] = value;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_MEMVIEW_SUB => {
                        let view = match ref_arg(handles, 0)? {
                            HostValue::MemView(view) => view,
                            _ => return Err(VmError::Native("memview.Sub expects memview".into())),
                        };
                        check_memview(&view)?;
                        let start = int_arg(1)?;
                        let end = int_arg(2)?;
                        if start < 0 || end < start || end > view.len as i64 {
                            return Err(VmError::Native(format!(
                                "memview sub {start}..{end} out of bounds (view length {})",
                                view.len
                            )));
                        }
                        let value = HostValue::memview(
                            view.data.clone(),
                            view.offset + start as usize,
                            (end - start) as usize,
                        );
                        Ok(BcValue::Ref(handles.insert(value, TypeHandle(0))))
                    }
                    BUILTIN_MEMVIEW_AS_STRING => {
                        let view = match ref_arg(handles, 0)? {
                            HostValue::MemView(view) => view,
                            _ => return Err(VmError::Native("memview.AsString expects memview".into())),
                        };
                        check_memview(&view)?;
                        let text = std::str::from_utf8(
                            &view.data.borrow()[view.offset..view.offset + view.len],
                        )
                        .map_err(|e| {
                            VmError::Native(format!(
                                "bytes.as_string: invalid UTF-8 at byte {}",
                                e.valid_up_to()
                            ))
                        })?
                        .to_owned();
                        Ok(ret_str(handles, text))
                    }
                    _ => unreachable!(),
                }
            }
            id if (BUILTIN_RECORD_GET_I32..=BUILTIN_RECORD_SET_REF).contains(&id) => {
                let symbols = self
                    .symbols
                    .ok_or_else(|| VmError::Native("value record builtins require symbols".into()))?;
                let record_handle = match args.first() {
                    Some(BcValue::Ref(handle)) => *handle,
                    _ => return Err(VmError::Native(format!("WBC builtin {id}: expected record ref"))),
                };
                let field_handle = FieldHandle(int_arg(1)? as u32);
                let lane = int_arg(2)?;
                let field_def = field_def_for(symbols, field_handle)?;
                let TypeRef::FixedArray(element_ty, count) = &field_def.ty else {
                    return Err(VmError::Native(format!(
                        "WBC builtin {id}: field is not an inline array"
                    )));
                };
                if lane < 0 || lane as usize >= *count as usize {
                    return Err(VmError::Native(format!(
                        "WBC builtin {id}: value record index {lane} out of bounds"
                    )));
                }
                let stride = type_ref_words(element_ty, symbols)
                    .ok_or_else(|| VmError::Native("invalid inline element layout".into()))?;
                let start = (field_def.offset as usize) / 4 + (lane as usize) * stride;
                let words = start..start + stride;
                let element_ty = (**element_ty).clone();
                match id {
                    BUILTIN_RECORD_GET_I32 | BUILTIN_RECORD_GET_I64
                    | BUILTIN_RECORD_GET_F64 | BUILTIN_RECORD_GET_REF => {
                        let bits = match handles.resolve(record_handle) {
                            Some(HostValue::Record(bits)) => *bits,
                            _ => {
                                return Err(VmError::Native(format!(
                                    "WBC builtin {id}: expected value record"
                                )))
                            }
                        };
                        let value = unpack_typed_record(&bits, &element_ty, words, symbols)?;
                        let ty = match id {
                            BUILTIN_RECORD_GET_I32 => RegType::I32,
                            BUILTIN_RECORD_GET_I64 => RegType::I64,
                            BUILTIN_RECORD_GET_F64 => RegType::F64,
                            _ => RegType::Ref,
                        };
                        Ok(host_field_to_bc(value, ty, handles))
                    }
                    _ => {
                        let value = args.get(3).copied().ok_or_else(|| {
                            VmError::Native(format!("WBC builtin {id}: missing value"))
                        })?;
                        let host_value = bc_to_typed_host(value, &element_ty, handles)?;
                        let slot = handles
                            .resolve_mut(record_handle)
                            .ok_or_else(|| VmError::Native("invalid value record handle".into()))?;
                        let HostValue::Record(bits) = slot else {
                            return Err(VmError::Native(format!(
                                "WBC builtin {id}: expected value record"
                            )));
                        };
                        pack_typed_record(bits, &element_ty, words, host_value, symbols)?;
                        Ok(BcValue::I64(0))
                    }
                }
            }
            id if (BUILTIN_FLOAT64_TO_BITS..=BUILTIN_FLOAT32_FROM_BITS).contains(&id) => {
                match id {
                    BUILTIN_FLOAT64_TO_BITS => match args.first() {
                        Some(BcValue::F64(v)) => Ok(BcValue::I64(
                            crate::ir::canonical_f64_bits(v.to_bits()) as i64,
                        )),
                        _ => Err(VmError::Native("Float64ToBits expects float64".into())),
                    },
                    BUILTIN_FLOAT64_FROM_BITS => match args.first() {
                        Some(BcValue::I64(v)) => Ok(BcValue::F64(f64::from_bits(
                            crate::ir::canonical_f64_bits(*v as u64),
                        ))),
                        _ => Err(VmError::Native("Float64FromBits expects uint64".into())),
                    },
                    BUILTIN_FLOAT32_TO_BITS => match args.first() {
                        Some(BcValue::F64(v)) => {
                            let bits = crate::builtins::numeric_f32_bits(*v);
                            Ok(BcValue::I32(bits as i32))
                        }
                        _ => Err(VmError::Native("Float32ToBits expects float32".into())),
                    },
                    BUILTIN_FLOAT32_FROM_BITS => match args.first() {
                        Some(BcValue::I32(v)) => Ok(BcValue::F64(
                            crate::builtins::numeric_f32_value(*v as u32),
                        )),
                        _ => Err(VmError::Native("Float32FromBits expects uint32".into())),
                    },
                    _ => unreachable!(),
                }
            }
            id if (BUILTIN_F32_ADD..=BUILTIN_F32_FMA).contains(&id) => {
                let f64_arg = |i: usize| -> Result<f64, VmError> {
                    match args.get(i) {
                        Some(BcValue::F64(v)) => Ok(*v),
                        _ => Err(VmError::Native(format!(
                            "WBC builtin {id} arg {i}: expected f64"
                        ))),
                    }
                };
                match id {
                    BUILTIN_F32_ADD => {
                        let a = f64_arg(0)? as f32;
                        let b = f64_arg(1)? as f32;
                        Ok(BcValue::F64(f64::from(a + b)))
                    }
                    BUILTIN_F32_SUB => {
                        let a = f64_arg(0)? as f32;
                        let b = f64_arg(1)? as f32;
                        Ok(BcValue::F64(f64::from(a - b)))
                    }
                    BUILTIN_F32_MUL => {
                        let a = f64_arg(0)? as f32;
                        let b = f64_arg(1)? as f32;
                        Ok(BcValue::F64(f64::from(a * b)))
                    }
                    BUILTIN_F32_DIV => {
                        let a = f64_arg(0)? as f32;
                        let b = f64_arg(1)? as f32;
                        Ok(BcValue::F64(f64::from(a / b)))
                    }
                    BUILTIN_F32_FROM_SIGNED_I64 => Ok(BcValue::F64(f64::from(int_arg(0)? as f32))),
                    BUILTIN_F32_FROM_UNSIGNED_U64 => {
                        Ok(BcValue::F64(f64::from((int_arg(0)? as u64) as f32)))
                    }
                    BUILTIN_F32_FROM_F64 => Ok(BcValue::F64(f64::from(f64_arg(0)? as f32))),
                    BUILTIN_F32_FMA => {
                        let value = crate::ir::Fma32::evaluate([f64_arg(0)?, f64_arg(1)?, f64_arg(2)?])
                            .ok_or_else(|| VmError::Native("invalid Fma32 operands".into()))?;
                        Ok(BcValue::F64(value))
                    }
                    _ => unreachable!(),
                }
            }
            id if (BUILTIN_MATH_ABS..=BUILTIN_MATH_PI).contains(&id) => {
                let f64_arg = |i: usize| -> Result<f64, VmError> {
                    match args.get(i) {
                        Some(BcValue::F64(v)) => Ok(*v),
                        _ => Err(VmError::Native(format!(
                            "WBC builtin {id} arg {i}: expected f64"
                        ))),
                    }
                };
                match id {
                    BUILTIN_MATH_ABS => Ok(BcValue::F64(f64_arg(0)?.abs())),
                    BUILTIN_MATH_SQRT => Ok(BcValue::F64(f64_arg(0)?.sqrt())),
                    BUILTIN_MATH_FLOOR => Ok(BcValue::F64(f64_arg(0)?.floor())),
                    BUILTIN_MATH_CEIL => Ok(BcValue::F64(f64_arg(0)?.ceil())),
                    BUILTIN_MATH_ROUND => Ok(BcValue::F64(f64_arg(0)?.round_ties_even())),
                    BUILTIN_MATH_SIN => Ok(BcValue::F64(f64_arg(0)?.sin())),
                    BUILTIN_MATH_COS => Ok(BcValue::F64(f64_arg(0)?.cos())),
                    BUILTIN_MATH_TAN => Ok(BcValue::F64(f64_arg(0)?.tan())),
                    BUILTIN_MATH_LOG => Ok(BcValue::F64(f64_arg(0)?.ln())),
                    BUILTIN_MATH_EXP => Ok(BcValue::F64(f64_arg(0)?.exp())),
                    BUILTIN_MATH_ATAN2 => Ok(BcValue::F64(f64_arg(0)?.atan2(f64_arg(1)?))),
                    BUILTIN_MATH_POW => {
                        let a = f64_arg(0)?;
                        let b = f64_arg(1)?;
                        let value = crate::ir::DyadicFloat64Pow::evaluate(a, b)
                            .unwrap_or_else(|| a.powf(b));
                        Ok(BcValue::F64(value))
                    }
                    BUILTIN_MATH_MIN => {
                        let a = f64_arg(0)?;
                        let b = f64_arg(1)?;
                        Ok(BcValue::F64(if a == 0.0 && b == 0.0 {
                            f64::from_bits(a.to_bits() | b.to_bits())
                        } else {
                            a.min(b)
                        }))
                    }
                    BUILTIN_MATH_MAX => {
                        let a = f64_arg(0)?;
                        let b = f64_arg(1)?;
                        Ok(BcValue::F64(if a == 0.0 && b == 0.0 {
                            f64::from_bits(a.to_bits() & b.to_bits())
                        } else {
                            a.max(b)
                        }))
                    }
                    BUILTIN_MATH_IABS => Ok(BcValue::I64(int_arg(0)?.wrapping_abs())),
                    BUILTIN_MATH_IMIN => Ok(BcValue::I64(int_arg(0)?.min(int_arg(1)?))),
                    BUILTIN_MATH_IMAX => Ok(BcValue::I64(int_arg(0)?.max(int_arg(1)?))),
                    BUILTIN_MATH_PI => Ok(BcValue::F64(std::f64::consts::PI)),
                    _ => unreachable!(),
                }
            }
            BUILTIN_STRING_STARTS_WITH => {
                let s = str_arg(handles, 0)?;
                let needle = str_arg(handles, 1)?;
                Ok(BcValue::I64(i64::from(s.starts_with(&*needle))))
            }
            BUILTIN_STRING_ENDS_WITH => {
                let s = str_arg(handles, 0)?;
                let needle = str_arg(handles, 1)?;
                Ok(BcValue::I64(i64::from(s.ends_with(&*needle))))
            }
            BUILTIN_STRING_SUBSTR => {
                let s = str_arg(handles, 0)?;
                let start = int_arg(1)?;
                let len = int_arg(2)?;
                if start < 0 || len < 0 {
                    return Err(VmError::Native(
                        "substr start and length must be non-negative".into(),
                    ));
                }
                let chars: Vec<char> = s.chars().collect();
                let start = start as usize;
                if start > chars.len() {
                    return Err(VmError::Native("substr start is out of bounds".into()));
                }
                let end = (start + len as usize).min(chars.len());
                Ok(ret_str(handles, chars[start..end].iter().collect()))
            }
            BUILTIN_STRING_SPLIT => {
                let s = str_arg(handles, 0)?;
                let sep = str_arg(handles, 1)?;
                let parts: Vec<HostValue> = if sep.is_empty() {
                    s.chars().map(|c| HostValue::str(c.to_string())).collect()
                } else {
                    s.split(&*sep).map(HostValue::str).collect()
                };
                Ok(ret_value(handles, HostValue::array(parts)))
            }
            BUILTIN_STRING_TRIM => Ok(ret_str(handles, str_arg(handles, 0)?.trim().to_string())),
            BUILTIN_STRING_TO_UPPER => Ok(ret_str(
                handles,
                crate::unicode_case::uppercase(&str_arg(handles, 0)?),
            )),
            BUILTIN_STRING_TO_LOWER => Ok(ret_str(
                handles,
                crate::unicode_case::lowercase(&str_arg(handles, 0)?),
            )),
            BUILTIN_STRING_TO_INT => checked_signed_decimal(crate::ir::SignedDecimal::I32, &str_arg(handles, 0)?),
            BUILTIN_STRING_TO_I64 => checked_signed_decimal(crate::ir::SignedDecimal::I64, &str_arg(handles, 0)?),
            BUILTIN_STRING_TO_F64 => {
                let s = str_arg(handles, 0)?;
                s.trim()
                    .parse::<f64>()
                    .map(BcValue::F64)
                    .map_err(|_| VmError::Native(format!("cannot parse `{s}` as f64")))
            }
            BUILTIN_STRING_REPLACE => {
                let s = str_arg(handles, 0)?;
                let from = str_arg(handles, 1)?;
                let to = str_arg(handles, 2)?;
                Ok(ret_str(handles, s.replace(&*from, &*to)))
            }
            BUILTIN_STRING_INDEX_OF => {
                let s = str_arg(handles, 0)?;
                let needle = str_arg(handles, 1)?;
                let index = crate::simd_bytes::find_subslice(s.as_bytes(), needle.as_bytes())
                    .map(|i| crate::simd_bytes::count_utf8_chars(&s.as_bytes()[..i]) as i32)
                    .unwrap_or(-1);
                Ok(BcValue::I32(index))
            }
            BUILTIN_STRING_AS_BYTES => {
                let s = str_arg(handles, 0)?;
                Ok(ret_value(handles, HostValue::bytes(s.as_bytes().to_vec())))
            }
            BUILTIN_COLLECTION_LEN => {
                let value = ref_arg(handles, 0)?;
                let len = match &value {
                    HostValue::Array(items) | HostValue::List(items) => items.borrow().len(),
                    HostValue::Map(items) => items.borrow().len(),
                    HostValue::Set(items) => items.borrow().len(),
                    HostValue::Queue(items) => items.borrow().len(),
                    HostValue::Str(s) => s.chars().count(),
                    HostValue::Bytes(b) => b.borrow().len(),
                    _ => {
                        return Err(VmError::Native(
                            "len expects a string or collection value".into(),
                        ))
                    }
                };
                Ok(BcValue::I32(len as i32))
            }
            BUILTIN_BYTES_LEN => match ref_arg(handles, 0)? {
                HostValue::Bytes(b) => Ok(BcValue::I32(b.borrow().len() as i32)),
                _ => Err(VmError::Native("bytes.len expects byte[]".into())),
            },
            BUILTIN_BYTES_AS_STRING => match ref_arg(handles, 0)? {
                HostValue::Bytes(b) => {
                    let text = std::str::from_utf8(&b.borrow())
                        .map_err(|e| {
                            VmError::Native(format!(
                                "bytes.as_string: invalid UTF-8 at byte {}",
                                e.valid_up_to()
                            ))
                        })?
                        .to_owned();
                    Ok(ret_str(handles, text))
                }
                _ => Err(VmError::Native("bytes.as_string expects byte[]".into())),
            },
            BUILTIN_BYTES_GET => {
                let data = match ref_arg(handles, 0)? {
                    HostValue::Bytes(b) => b,
                    _ => return Err(VmError::Native("bytes.get expects byte[]".into())),
                };
                let index = int_arg(1)?;
                let bytes = data.borrow();
                if index < 0 || index as usize >= bytes.len() {
                    return Err(VmError::Native(format!(
                        "byte[] index {index} out of bounds (length {})",
                        bytes.len()
                    )));
                }
                Ok(BcValue::I32(bytes[index as usize] as i32))
            }
            BUILTIN_LIST_NEW => Ok(ret_value(handles, HostValue::list(Vec::new()))),
            BUILTIN_ARRAY_NEW => Ok(ret_value(handles, HostValue::array(Vec::new()))),
            BUILTIN_MAP_NEW => Ok(ret_value(handles, HostValue::map(Vec::new()))),
            BUILTIN_SET_NEW => Ok(ret_value(handles, HostValue::set(Vec::new()))),
            BUILTIN_QUEUE_NEW => Ok(ret_value(handles, HostValue::queue(VecDeque::new()))),
            BUILTIN_SEQ_PUSH_REF
            | BUILTIN_SEQ_PUSH_I32
            | BUILTIN_SEQ_PUSH_I64
            | BUILTIN_SEQ_PUSH_F64
            | BUILTIN_SEQ_PUSH_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let value = match builtin {
                    BUILTIN_SEQ_PUSH_REF => ref_arg(handles, 1)?,
                    BUILTIN_SEQ_PUSH_I32 | BUILTIN_SEQ_PUSH_I64 => HostValue::Int(int_arg(1)?),
                    BUILTIN_SEQ_PUSH_F64 => match args.get(1) {
                        Some(BcValue::F64(v)) => HostValue::Float(*v),
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 1: expected f64"
                            )))
                        }
                    },
                    _ => HostValue::Bool(int_arg(1)? != 0),
                };
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        items.borrow_mut().push(value);
                    }
                    HostValue::Queue(items) => items.borrow_mut().push_back(value),
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected array/list/queue"
                        )))
                    }
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_POP_REF
            | BUILTIN_SEQ_POP_I32
            | BUILTIN_SEQ_POP_I64
            | BUILTIN_SEQ_POP_F64
            | BUILTIN_SEQ_POP_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let item = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        items.borrow_mut().pop()
                    }
                    HostValue::Queue(items) => items.borrow_mut().pop_front(),
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected array/list/queue"
                        )))
                    }
                }
                .ok_or_else(|| {
                    VmError::Native(format!("WBC builtin {builtin}: pop from empty collection"))
                })?;
                pop_or_get_result(builtin, handles, item)
            }
            BUILTIN_SEQ_GET_REF
            | BUILTIN_SEQ_GET_I32
            | BUILTIN_SEQ_GET_I64
            | BUILTIN_SEQ_GET_F64
            | BUILTIN_SEQ_GET_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let index = int_arg(1)?;
                let item = seq_index(&coll, builtin, index)?;
                pop_or_get_result(builtin, handles, item)
            }
            BUILTIN_SEQ_SET_REF
            | BUILTIN_SEQ_SET_I32
            | BUILTIN_SEQ_SET_I64
            | BUILTIN_SEQ_SET_F64
            | BUILTIN_SEQ_SET_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let index = int_arg(1)?;
                let value = match builtin {
                    BUILTIN_SEQ_SET_REF => ref_arg(handles, 2)?,
                    BUILTIN_SEQ_SET_I32 | BUILTIN_SEQ_SET_I64 => {
                        HostValue::Int(match args.get(2) {
                            Some(BcValue::I32(v)) => *v as i64,
                            Some(BcValue::I64(v)) => *v,
                            _ => {
                                return Err(VmError::Native(format!(
                                    "WBC builtin {builtin} arg 2: expected integer"
                                )))
                            }
                        })
                    }
                    BUILTIN_SEQ_SET_F64 => match args.get(2) {
                        Some(BcValue::F64(v)) => HostValue::Float(*v),
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 2: expected f64"
                            )))
                        }
                    },
                    _ => HostValue::Bool(match args.get(2) {
                        Some(BcValue::I64(v)) => *v != 0,
                        Some(BcValue::Bool(v)) => *v,
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 2: expected bool"
                            )))
                        }
                    }),
                };
                let mut slot = seq_index_mut(&coll, builtin, index)?;
                *slot = value;
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_INSERT_REF
            | BUILTIN_SEQ_INSERT_I32
            | BUILTIN_SEQ_INSERT_I64
            | BUILTIN_SEQ_INSERT_F64
            | BUILTIN_SEQ_INSERT_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let index = int_arg(1)?;
                let value = match builtin {
                    BUILTIN_SEQ_INSERT_REF => ref_arg(handles, 2)?,
                    BUILTIN_SEQ_INSERT_I32 | BUILTIN_SEQ_INSERT_I64 => {
                        HostValue::Int(match args.get(2) {
                            Some(BcValue::I32(v)) => *v as i64,
                            Some(BcValue::I64(v)) => *v,
                            _ => {
                                return Err(VmError::Native(format!(
                                    "WBC builtin {builtin} arg 2: expected integer"
                                )))
                            }
                        })
                    }
                    BUILTIN_SEQ_INSERT_F64 => match args.get(2) {
                        Some(BcValue::F64(v)) => HostValue::Float(*v),
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 2: expected f64"
                            )))
                        }
                    },
                    _ => HostValue::Bool(match args.get(2) {
                        Some(BcValue::I64(v)) => *v != 0,
                        Some(BcValue::Bool(v)) => *v,
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 2: expected bool"
                            )))
                        }
                    }),
                };
                let (HostValue::Array(items) | HostValue::List(items)) = &coll else {
                    return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    )));
                };
                let mut items = items.borrow_mut();
                if index < 0 || index as usize > items.len() {
                    return Err(VmError::Native("insert index out of bounds".into()));
                }
                items.insert(index as usize, value);
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_CONTAINS_REF
            | BUILTIN_SEQ_CONTAINS_I32
            | BUILTIN_SEQ_CONTAINS_I64
            | BUILTIN_SEQ_CONTAINS_F64
            | BUILTIN_SEQ_CONTAINS_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let needle = match builtin {
                    BUILTIN_SEQ_CONTAINS_REF => ref_arg(handles, 1)?,
                    BUILTIN_SEQ_CONTAINS_I32 | BUILTIN_SEQ_CONTAINS_I64 => {
                        HostValue::Int(int_arg(1)?)
                    }
                    BUILTIN_SEQ_CONTAINS_F64 => match args.get(1) {
                        Some(BcValue::F64(v)) => HostValue::Float(*v),
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 1: expected f64"
                            )))
                        }
                    },
                    _ => HostValue::Bool(int_arg(1)? != 0),
                };
                let found = match &coll {
                    HostValue::Array(items)
                    | HostValue::List(items)
                    | HostValue::Set(items) => {
                        items.borrow().iter().any(|v| values_equal(v, &needle))
                    }
                    HostValue::Queue(items) => {
                        items.borrow().iter().any(|v| values_equal(v, &needle))
                    }
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected collection"
                        )))
                    }
                };
                Ok(BcValue::I64(i64::from(found)))
            }
            BUILTIN_COLLECTION_CLEAR => {
                let coll = ref_arg(handles, 0)?;
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items.borrow_mut().clear(),
                    HostValue::Map(items) => items.borrow_mut().clear(),
                    HostValue::Set(items) => items.borrow_mut().clear(),
                    HostValue::Queue(items) => items.borrow_mut().clear(),
                    _ => {
                        return Err(VmError::Native(
                            "WBC clear arg 0: expected collection".into(),
                        ))
                    }
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_JOIN_REF => {
                let coll = ref_arg(handles, 0)?;
                let sep = str_arg(handles, 1)?;
                let parts: Vec<String> = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        items.borrow().iter().map(|v| v.display()).collect()
                    }
                    HostValue::Queue(items) => {
                        items.borrow().iter().map(|v| v.display()).collect()
                    }
                    _ => {
                        return Err(VmError::Native(
                            "WBC join arg 0: expected array/list/queue".into(),
                        ))
                    }
                };
                Ok(ret_str(handles, parts.join(&*sep)))
            }
            id if (BUILTIN_JSON_ORDER_NEW..=BUILTIN_JSON_ORDER_SET_BOOL).contains(&id) => {
                let map_arg = |handles: &HostHandleTable, index: usize| -> Result<Rc<RefCell<Vec<(HostValue, HostValue)>>>, VmError> {
                    match ref_arg(handles, index)? {
                        HostValue::Map(map) => Ok(map),
                        other => Err(VmError::Native(format!(
                            "json.order object expected, found `{}`",
                            other.type_name()
                        ))),
                    }
                };
                match id {
                    BUILTIN_JSON_ORDER_NEW => Ok(ret_value(handles, HostValue::map(Vec::new()))),
                    BUILTIN_JSON_ORDER_PARSE => {
                        let text = str_arg(handles, 0)?;
                        let parsed = crate::json_order::parse(text.as_ref())
                            .map_err(|e| VmError::Native(format!("invalid json: {e}")))?;
                        Ok(ret_value(handles, crate::builtins::wj_to_value(parsed)))
                    }
                    BUILTIN_JSON_ORDER_SET | BUILTIN_JSON_ORDER_SET_BOOL => {
                        let map = map_arg(handles, 0)?;
                        let key = str_arg(handles, 1)?.to_string();
                        let value = if id == BUILTIN_JSON_ORDER_SET_BOOL {
                            match args.get(2).copied().unwrap_or(BcValue::I64(0)) {
                                BcValue::Bool(flag) => HostValue::Bool(flag),
                                BcValue::I64(bits) => HostValue::Bool(bits != 0),
                                BcValue::I32(bits) => HostValue::Bool(bits != 0),
                                other => bc_to_host(other, handles),
                            }
                        } else {
                            bc_to_host(
                                args.get(2).copied().unwrap_or(BcValue::I64(0)),
                                handles,
                            )
                        };
                        let mut map = map.borrow_mut();
                        if let Some((_, slot)) = map.iter_mut().find(|(candidate, _)| {
                            matches!(candidate, HostValue::Str(text) if text.as_ref() == key)
                        }) {
                            *slot = value;
                        } else {
                            map.push((HostValue::str(key), value));
                        }
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_JSON_ORDER_GET => {
                        let map = map_arg(handles, 0)?;
                        let key = str_arg(handles, 1)?;
                        let found = map
                            .borrow()
                            .iter()
                            .find(|(candidate, _)| {
                                matches!(candidate, HostValue::Str(text) if text.as_ref() == key.as_ref())
                            })
                            .map(|(_, value)| value.clone())
                            .unwrap_or(HostValue::Void);
                        Ok(ret_value(handles, found))
                    }
                    BUILTIN_JSON_ORDER_HAS => {
                        let map = map_arg(handles, 0)?;
                        let key = str_arg(handles, 1)?;
                        let exists = map.borrow().iter().any(|(candidate, _)| {
                            matches!(candidate, HostValue::Str(text) if text.as_ref() == key.as_ref())
                        });
                        Ok(BcValue::I64(i64::from(exists)))
                    }
                    BUILTIN_JSON_ORDER_KEYS => {
                        let map = map_arg(handles, 0)?;
                        let keys: Vec<HostValue> =
                            map.borrow().iter().map(|(key, _)| key.clone()).collect();
                        Ok(ret_value(handles, HostValue::array(keys)))
                    }
                    BUILTIN_JSON_ORDER_REMOVE => {
                        let map = map_arg(handles, 0)?;
                        let key = str_arg(handles, 1)?;
                        let mut map = map.borrow_mut();
                        if let Some(pos) = map.iter().position(|(candidate, _)| {
                            matches!(candidate, HostValue::Str(text) if text.as_ref() == key.as_ref())
                        }) {
                            map.remove(pos);
                        }
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_JSON_ORDER_STRINGIFY => {
                        let value = bc_to_host(
                            args.first().copied().unwrap_or(BcValue::Ref(0)),
                            handles,
                        );
                        let mut out = String::new();
                        crate::builtins::value_json_write(
                            &value,
                            &mut out,
                            0,
                            crate::Span::default(),
                        )
                        .map_err(|error| VmError::Native(error.message))?;
                        Ok(ret_str(handles, out))
                    }
                    BUILTIN_JSON_ORDER_AS_I64 => {
                        let value = bc_to_host(
                            args.first().copied().unwrap_or(BcValue::Ref(0)),
                            handles,
                        );
                        value.as_i64().map(BcValue::I64).ok_or_else(|| {
                            VmError::Native(format!(
                                "expected an integer, found `{}`",
                                value.type_name()
                            ))
                        })
                    }
                    BUILTIN_JSON_ORDER_AS_F64 => {
                        let value = bc_to_host(
                            args.first().copied().unwrap_or(BcValue::Ref(0)),
                            handles,
                        );
                        value.as_f64().map(BcValue::F64).ok_or_else(|| {
                            VmError::Native(format!(
                                "expected a number, found `{}`",
                                value.type_name()
                            ))
                        })
                    }
                    BUILTIN_JSON_ORDER_AS_BOOL => {
                        let value = bc_to_host(
                            args.first().copied().unwrap_or(BcValue::Ref(0)),
                            handles,
                        );
                        match value {
                            HostValue::Bool(flag) => Ok(BcValue::I64(i64::from(flag))),
                            other => Err(VmError::Native(format!(
                                "expected `bool`, found `{}`",
                                other.type_name()
                            ))),
                        }
                    }
                    BUILTIN_JSON_ORDER_AS_STRING => {
                        let value = bc_to_host(
                            args.first().copied().unwrap_or(BcValue::Ref(0)),
                            handles,
                        );
                        let text = match &value {
                            HostValue::Str(text) => text.to_string(),
                            other => other.display(),
                        };
                        Ok(ret_str(handles, text))
                    }
                    _ => unreachable!(),
                }
            }
            id if (BUILTIN_JSON_PARSE..=BUILTIN_YAML_STRINGIFY).contains(&id) => {
                use crate::builtins::{json_get, json_remove, json_set, parse_json_path};
                use serde_json::{Map as JsonMap, Value as JsonValue};
                match id {
                    BUILTIN_JSON_PARSE => {
                        let text = str_arg(handles, 0)?;
                        let value: JsonValue = serde_json::from_str(&text)
                            .map_err(|e| VmError::Native(format!("invalid json: {e}")))?;
                        Ok(ret_json(handles, value))
                    }
                    BUILTIN_JSON_STRINGIFY => {
                        let j = json_arg(handles, 0)?;
                        let text = serde_json::to_string(&*j.borrow())
                            .map_err(|e| VmError::Native(format!("cannot serialize json: {e}")))?;
                        Ok(ret_str(handles, text))
                    }
                    BUILTIN_JSON_PRETTY => {
                        let j = json_arg(handles, 0)?;
                        let text = serde_json::to_string_pretty(&*j.borrow())
                            .map_err(|e| VmError::Native(format!("cannot serialize json: {e}")))?;
                        Ok(ret_str(handles, text))
                    }
                    BUILTIN_JSON_GET => {
                        let j = json_arg(handles, 0)?;
                        let path = str_arg(handles, 1)?;
                        let segments = parse_json_path(&path);
                        let found = json_get(&j.borrow(), &segments)
                            .cloned()
                            .unwrap_or(JsonValue::Null);
                        Ok(ret_json(handles, found))
                    }
                    BUILTIN_JSON_HAS => {
                        let j = json_arg(handles, 0)?;
                        let path = str_arg(handles, 1)?;
                        let segments = parse_json_path(&path);
                        let found = json_get(&j.borrow(), &segments).is_some();
                        Ok(BcValue::I64(i64::from(found)))
                    }
                    BUILTIN_JSON_SET => {
                        let j = json_arg(handles, 0)?;
                        let path = str_arg(handles, 1)?;
                        let new_value = json_arg(handles, 2)?;
                        let value = new_value.borrow().clone();
                        let segments = parse_json_path(&path);
                        json_set(&mut j.borrow_mut(), &segments, value)
                            .map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_JSON_REMOVE => {
                        let j = json_arg(handles, 0)?;
                        let path = str_arg(handles, 1)?;
                        let segments = parse_json_path(&path);
                        json_remove(&mut j.borrow_mut(), &segments)
                            .map_err(VmError::Native)?;
                        Ok(BcValue::I64(0))
                    }
                    BUILTIN_JSON_AS_STRING => {
                        let j = json_arg(handles, 0)?;
                        let j = j.borrow();
                        let text = match &*j {
                            JsonValue::String(s) => s.clone(),
                            JsonValue::Null => String::new(),
                            JsonValue::Bool(b) => b.to_string(),
                            JsonValue::Number(n) => n.to_string(),
                            other => serde_json::to_string(other).unwrap_or_default(),
                        };
                        Ok(ret_str(handles, text))
                    }
                    BUILTIN_JSON_AS_I64 => {
                        let j = json_arg(handles, 0)?;
                        let j = j.borrow();
                        if let Some(v) = j.as_i64() {
                            Ok(BcValue::I64(v))
                        } else if let Some(v) = j.as_f64() {
                            Ok(BcValue::I64(v as i64))
                        } else if let Some(s) = j.as_str() {
                            s.trim()
                                .parse::<i64>()
                                .map(BcValue::I64)
                                .map_err(|_| VmError::Native(format!("cannot parse `{s}` as i64")))
                        } else {
                            Err(VmError::Native("json value is not a number".into()))
                        }
                    }
                    BUILTIN_JSON_AS_F64 => {
                        let j = json_arg(handles, 0)?;
                        let j = j.borrow();
                        if let Some(v) = j.as_f64() {
                            Ok(BcValue::F64(v))
                        } else if let Some(s) = j.as_str() {
                            s.trim()
                                .parse::<f64>()
                                .map(BcValue::F64)
                                .map_err(|_| VmError::Native(format!("cannot parse `{s}` as f64")))
                        } else {
                            Err(VmError::Native("json value is not a number".into()))
                        }
                    }
                    BUILTIN_JSON_AS_BOOL => {
                        let j = json_arg(handles, 0)?;
                        let j = j.borrow();
                        if let Some(v) = j.as_bool() {
                            Ok(BcValue::I64(i64::from(v)))
                        } else if let Some(v) = j.as_i64() {
                            Ok(BcValue::I64(i64::from(v != 0)))
                        } else {
                            Err(VmError::Native("json value is not a bool".into()))
                        }
                    }
                    BUILTIN_JSON_TYPE => {
                        let j = json_arg(handles, 0)?;
                        let j = j.borrow();
                        let ty = match &*j {
                            JsonValue::Null => "null",
                            JsonValue::Bool(_) => "bool",
                            JsonValue::Number(n) if n.is_i64() || n.is_u64() => "int",
                            JsonValue::Number(_) => "float",
                            JsonValue::String(_) => "string",
                            JsonValue::Array(_) => "array",
                            JsonValue::Object(_) => "object",
                        };
                        Ok(ret_str(handles, ty.to_string()))
                    }
                    BUILTIN_JSON_LEN => {
                        let j = json_arg(handles, 0)?;
                        let j = j.borrow();
                        let len = match &*j {
                            JsonValue::Array(a) => a.len(),
                            JsonValue::Object(o) => o.len(),
                            JsonValue::String(s) => s.chars().count(),
                            _ => 0,
                        };
                        Ok(BcValue::I32(len as i32))
                    }
                    BUILTIN_JSON_KEYS => {
                        let j = json_arg(handles, 0)?;
                        let keys: Vec<String> = match &*j.borrow() {
                            JsonValue::Object(o) => o.keys().cloned().collect(),
                            JsonValue::Array(a) => (0..a.len()).map(|i| i.to_string()).collect(),
                            _ => Vec::new(),
                        };
                        let items: Vec<HostValue> =
                            keys.into_iter().map(HostValue::str).collect();
                        Ok(ret_value(handles, HostValue::array(items)))
                    }
                    BUILTIN_JSON_ARRAY => Ok(ret_json(handles, JsonValue::Array(Vec::new()))),
                    BUILTIN_JSON_OBJECT => Ok(ret_json(handles, JsonValue::Object(JsonMap::new()))),
                    BUILTIN_JSON_NULL => Ok(ret_json(handles, JsonValue::Null)),
                    BUILTIN_JSON_FROM_STRING => {
                        let s = str_arg(handles, 0)?;
                        Ok(ret_json(handles, JsonValue::String(s.to_string())))
                    }
                    BUILTIN_JSON_FROM_I64 => Ok(ret_json(handles, JsonValue::from(int_arg(0)?))),
                    BUILTIN_JSON_FROM_F64 => {
                        let value = match args.first() {
                            Some(BcValue::F64(v)) => *v,
                            _ => return Err(VmError::Native("expected f64".into())),
                        };
                        Ok(ret_json(handles, JsonValue::from(value)))
                    }
                    BUILTIN_JSON_FROM_BOOL => {
                        let value = match args.first() {
                            Some(BcValue::I64(v)) => *v != 0,
                            Some(BcValue::Bool(v)) => *v,
                            _ => return Err(VmError::Native("expected bool".into())),
                        };
                        Ok(ret_json(handles, JsonValue::Bool(value)))
                    }
                    BUILTIN_JSON_PUSH => {
                        let j = json_arg(handles, 0)?;
                        let value = json_arg(handles, 1)?.borrow().clone();
                        let mut guard = j.borrow_mut();
                        match &mut *guard {
                            JsonValue::Array(items) => {
                                items.push(value);
                                Ok(BcValue::I64(0))
                            }
                            _ => Err(VmError::Native("json.push requires an array".into())),
                        }
                    }
                    BUILTIN_JSON_PUT => {
                        let j = json_arg(handles, 0)?;
                        let key = str_arg(handles, 1)?;
                        let value = json_arg(handles, 2)?.borrow().clone();
                        let mut guard = j.borrow_mut();
                        match &mut *guard {
                            JsonValue::Object(obj) => {
                                obj.insert(key.to_string(), value);
                                Ok(BcValue::I64(0))
                            }
                            _ => Err(VmError::Native("json.put requires an object".into())),
                        }
                    }
                    BUILTIN_YAML_PARSE => {
                        let text = str_arg(handles, 0)?;
                        let yaml: serde_yaml::Value = serde_yaml::from_str(&text)
                            .map_err(|e| VmError::Native(format!("invalid yaml: {e}")))?;
                        let json = serde_yaml_to_json(yaml)?;
                        Ok(ret_json(handles, json))
                    }
                    BUILTIN_YAML_STRINGIFY => {
                        let j = json_arg(handles, 0)?;
                        let text = serde_yaml::to_string(&*j.borrow())
                            .map_err(|e| VmError::Native(format!("cannot serialize yaml: {e}")))?;
                        Ok(ret_str(handles, text))
                    }
                    _ => unreachable!(),
                }
            }
            super::bytecode::BUILTIN_LIST_INSERT_RANGE
            | super::bytecode::BUILTIN_LIST_REMOVE_RANGE
            | super::bytecode::BUILTIN_LIST_GET_RANGE => {
                use super::bytecode::*;
                let receiver = ref_arg(handles, 0)?;
                let (HostValue::Array(items) | HostValue::List(items)) = receiver else {
                    return Err(VmError::Native("List range expects list/array receiver".into()));
                };
                let index = int_arg(1)?;
                let lane = crate::ir::ListRangeLane::decode(int_arg(3)?)
                    .ok_or_else(|| VmError::Native("invalid List range element descriptor".into()))?;
                let result = if builtin == BUILTIN_LIST_INSERT_RANGE {
                    let other = ref_arg(handles, 2)?;
                    let (HostValue::Array(other) | HostValue::List(other)) = other else {
                        return Err(VmError::Native("List.InsertRange expects list/array".into()));
                    };
                    crate::builtins::list_insert_range(&items, &other, index, Some(lane))
                        .map(|()| HostValue::Int(0))
                } else {
                    let count = int_arg(2)?;
                    if builtin == BUILTIN_LIST_REMOVE_RANGE {
                        crate::builtins::list_remove_range(&items, index, count, Some(lane))
                            .map(|()| HostValue::Int(0))
                    } else {
                        crate::builtins::list_get_range(&items, index, count, Some(lane))
                    }
                };
                let result = result.map_err(|message| {
                    if message == crate::ir::LIST_RANGE_BOUNDS {
                        VmError::Native(format!("[E_TRAP_BOUNDS] {message}"))
                    } else { VmError::Native(message.into()) }
                })?;
                if builtin == BUILTIN_LIST_GET_RANGE { Ok(ret_value(handles, result)) }
                else { Ok(BcValue::I64(0)) }
            }
            id if (super::bytecode::BUILTIN_LIST_LAST_INDEX_OF_BASE..
                super::bytecode::BUILTIN_LIST_LAST_INDEX_OF_LIMIT).contains(&id) => {
                let receiver = ref_arg(handles, 0)?;
                let (HostValue::Array(items) | HostValue::List(items)) = receiver else {
                    return Err(VmError::Native("List.LastIndexOf expects list/array receiver".into()));
                };
                let lane = crate::ir::ListRangeLane::decode(int_arg(2)?)
                    .ok_or_else(|| VmError::Native("invalid List range element descriptor".into()))?;
                let tag = id - super::bytecode::BUILTIN_LIST_LAST_INDEX_OF_BASE;
                if lane.needle_tag() != tag {
                    return Err(VmError::Native("List.LastIndexOf descriptor/needle mismatch".into()));
                }
                let needle = typed_elem_to_host(args.get(1).ok_or_else(|| VmError::Native("missing List needle".into()))?,
                    handles, if tag == 5 { 0 } else { tag })?;
                let result = crate::builtins::list_last_index_of(&items, &needle, Some(lane))
                    .map_err(|message| {
                        if message == crate::ir::LIST_RANGE_BOUNDS {
                            VmError::Native(format!("[E_TRAP_BOUNDS] {message}"))
                        } else { VmError::Native(message.into()) }
                    })?;
                Ok(BcValue::I32(result))
            }
            id if super::bytecode::set_bulk_builtin(id).is_some() => {
                let (op, tag) = super::bytecode::set_bulk_builtin(id).unwrap();
                let HostValue::Set(set) = ref_arg(handles, 0)? else {
                    return Err(VmError::Native("Set bulk operation expects receiver".into()));
                };
                let HostValue::Set(other) = ref_arg(handles, 1)? else {
                    return Err(VmError::Native("Set bulk operation expects Set argument".into()));
                };
                let result = crate::builtins::set_bulk_update(op, &set, &other, Some(tag))
                    .map_err(|message| VmError::Native(message.into()))?;
                typed_elem_to_bc(result, handles, if op.mutates() { 1 } else { 0 })
            }
            id if super::bytecode::queue_fallback_builtin(id).is_some() => {
                let (op, tag) = super::bytecode::queue_fallback_builtin(id).unwrap();
                let HostValue::Queue(queue) = ref_arg(handles, 0)? else {
                    return Err(VmError::Native("Queue fallback expects queue".into()));
                };
                let fallback = typed_elem_to_host(
                    args.get(1).ok_or_else(|| VmError::Native("missing Queue fallback".into()))?,
                    handles, tag,
                )?;
                let result = crate::builtins::queue_fallback_read(op, &queue, fallback, Some(tag))
                    .map_err(|message| VmError::Native(message.into()))?;
                typed_elem_to_bc(result, handles, tag)
            }
            id if super::bytecode::conditional_map_builtin(id).is_some() => {
                let (op, key_tag, value_tag) = super::bytecode::conditional_map_builtin(id).unwrap();
                let coll = ref_arg(handles, 0)?;
                let key = typed_elem_to_host(
                    args.get(1).ok_or_else(|| VmError::Native("missing conditional Map key".into()))?,
                    handles, key_tag,
                )?;
                // The source lane only admits ordinary scalar keys or strings,
                // not arbitrary raw refs disguised as the string key tag.
                if key_tag == 0 && !matches!(key, HostValue::Str(_)) {
                    return Err(VmError::Native("conditional Map reference key must be a string".into()));
                }
                let value = if op.has_value() {
                    Some(typed_elem_to_host(
                        args.get(2).ok_or_else(|| VmError::Native("missing conditional Map value".into()))?,
                        handles, value_tag,
                    )?)
                } else { None };
                let HostValue::Map(map) = coll else {
                    return Err(VmError::Native("conditional Map update expects map".into()));
                };
                let result = crate::builtins::conditional_map_update(op, &map, key, value, Some(value_tag))
                    .map_err(|message| VmError::Native(message.into()))?;
                typed_elem_to_bc(result, handles, if op.returns_value() { value_tag } else { 4 })
            }
            id if typed_collection_op(id).is_some() => {
                let (kind, key_tag, val_tag) = typed_collection_op(id).unwrap();
                let coll = ref_arg(handles, 0)?;
                match kind {
                    0 => {
                        let key = typed_elem_to_host(
                            args.get(1).ok_or_else(|| VmError::Native("missing key".into()))?,
                            handles,
                            key_tag,
                        )?;
                        let value = typed_elem_to_host(
                            args.get(2).ok_or_else(|| VmError::Native("missing value".into()))?,
                            handles,
                            val_tag,
                        )?;
                        let HostValue::Map(map) = &coll else {
                            return Err(VmError::Native("map.set expects map".into()));
                        };
                        let mut map = map.borrow_mut();
                        if let Some((_, slot)) =
                            map.iter_mut().find(|(k, _)| values_equal(k, &key))
                        {
                            *slot = value;
                        } else {
                            map.push((key, value));
                        }
                        Ok(BcValue::I64(0))
                    }
                    1 | 2 | 4 => {
                        let key = typed_elem_to_host(
                            args.get(1).ok_or_else(|| VmError::Native("missing key".into()))?,
                            handles,
                            key_tag,
                        )?;
                        let HostValue::Map(map) = &coll else {
                            return Err(VmError::Native("map op expects map".into()));
                        };
                        if kind == 4 {
                            let removed = {
                                let mut map = map.borrow_mut();
                                map.iter()
                                    .position(|(k, _)| values_equal(k, &key))
                                    .map(|index| map.remove(index).1)
                            };
                            let removed = removed.ok_or_else(|| {
                                VmError::Native("map key not found".into())
                            })?;
                            return typed_elem_to_bc(removed, handles, val_tag);
                        }
                        let found = map
                            .borrow()
                            .iter()
                            .find(|(k, _)| values_equal(k, &key))
                            .map(|(_, v)| v.clone());
                        let value = match found {
                            Some(v) => v,
                            None if kind == 2 => typed_elem_to_host(
                                args.get(2).ok_or_else(|| {
                                    VmError::Native("missing default value".into())
                                })?,
                                handles,
                                val_tag,
                            )?,
                            None => return Err(VmError::Native("map key not found".into())),
                        };
                        typed_elem_to_bc(value, handles, val_tag)
                    }
                    3 => {
                        let key = typed_elem_to_host(
                            args.get(1).ok_or_else(|| VmError::Native("missing key".into()))?,
                            handles,
                            key_tag,
                        )?;
                        let HostValue::Map(map) = &coll else {
                            return Err(VmError::Native("map.has expects map".into()));
                        };
                        let found = map.borrow().iter().any(|(k, _)| values_equal(k, &key));
                        Ok(BcValue::I64(i64::from(found)))
                    }
                    5 | 6 | 7 => {
                        let value = typed_elem_to_host(
                            args.get(1)
                                .ok_or_else(|| VmError::Native("missing element".into()))?,
                            handles,
                            key_tag,
                        )?;
                        let HostValue::Set(set) = &coll else {
                            return Err(VmError::Native("set op expects set".into()));
                        };
                        let mut set = set.borrow_mut();
                        match kind {
                            5 => {
                                if set.iter().any(|v| values_equal(v, &value)) {
                                    Ok(BcValue::I64(0))
                                } else {
                                    set.push(value);
                                    Ok(BcValue::I64(1))
                                }
                            }
                            6 => {
                                let found =
                                    set.iter().any(|v| values_equal(v, &value));
                                Ok(BcValue::I64(i64::from(found)))
                            }
                            _ => {
                                if let Some(pos) =
                                    set.iter().position(|v| values_equal(v, &value))
                                {
                                    set.remove(pos);
                                    Ok(BcValue::I64(1))
                                } else {
                                    Ok(BcValue::I64(0))
                                }
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
            BUILTIN_MAP_SET_REF => {
                let coll = ref_arg(handles, 0)?;
                let key = ref_arg(handles, 1)?;
                let value = ref_arg(handles, 2)?;
                let HostValue::Map(map) = &coll else {
                    return Err(VmError::Native("WBC map set arg 0: expected map".into()));
                };
                let mut map = map.borrow_mut();
                if let Some((_, slot)) = map.iter_mut().find(|(k, _)| values_equal(k, &key)) {
                    *slot = value;
                } else {
                    map.push((key, value));
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_MAP_GET_REF | BUILTIN_MAP_GETOR_REF => {
                let coll = ref_arg(handles, 0)?;
                let key = ref_arg(handles, 1)?;
                let HostValue::Map(map) = &coll else {
                    return Err(VmError::Native(
                        "WBC map get arg 0: expected map".into(),
                    ));
                };
                let found = map
                    .borrow()
                    .iter()
                    .find(|(k, _)| values_equal(k, &key))
                    .map(|(_, v)| v.clone());
                let value = match found {
                    Some(v) => v,
                    None if builtin == BUILTIN_MAP_GETOR_REF => ref_arg(handles, 2)?,
                    None => return Err(VmError::Native("map key not found".into())),
                };
                Ok(ret_value(handles, value))
            }
            BUILTIN_MAP_HAS_REF => {
                let coll = ref_arg(handles, 0)?;
                let key = ref_arg(handles, 1)?;
                let HostValue::Map(map) = &coll else {
                    return Err(VmError::Native(
                        "WBC map has arg 0: expected map".into(),
                    ));
                };
                let found = map.borrow().iter().any(|(k, _)| values_equal(k, &key));
                Ok(BcValue::I64(i64::from(found)))
            }
            BUILTIN_MAP_REMOVE_REF => {
                let coll = ref_arg(handles, 0)?;
                let key = ref_arg(handles, 1)?;
                let HostValue::Map(map) = &coll else {
                    return Err(VmError::Native(
                        "WBC map remove arg 0: expected map".into(),
                    ));
                };
                let removed = {
                    let mut map = map.borrow_mut();
                    map.iter()
                        .position(|(k, _)| values_equal(k, &key))
                        .map(|index| map.remove(index).1)
                }
                .ok_or_else(|| VmError::Native("map key not found".into()))?;
                Ok(ret_value(handles, removed))
            }
            BUILTIN_SET_ADD_REF | BUILTIN_SET_REMOVE_REF => {
                let coll = ref_arg(handles, 0)?;
                let value = ref_arg(handles, 1)?;
                let HostValue::Set(set) = &coll else {
                    return Err(VmError::Native(
                        "WBC set op arg 0: expected set".into(),
                    ));
                };
                let mut set = set.borrow_mut();
                if builtin == BUILTIN_SET_ADD_REF {
                    if set.iter().any(|v| values_equal(v, &value)) {
                        Ok(BcValue::I64(0))
                    } else {
                        set.push(value);
                        Ok(BcValue::I64(1))
                    }
                } else if let Some(pos) = set.iter().position(|v| values_equal(v, &value)) {
                    set.remove(pos);
                    Ok(BcValue::I64(1))
                } else {
                    Ok(BcValue::I64(0))
                }
            }
            BUILTIN_SET_HAS_REF => {
                let coll = ref_arg(handles, 0)?;
                let value = ref_arg(handles, 1)?;
                let HostValue::Set(set) = &coll else {
                    return Err(VmError::Native(
                        "WBC set has arg 0: expected set".into(),
                    ));
                };
                let found = set.borrow().iter().any(|v| values_equal(v, &value));
                Ok(BcValue::I64(i64::from(found)))
            }
            BUILTIN_BYTES_NEW => {
                let n = int_arg(0)?;
                let n = n.max(0) as usize;
                Ok(ret_value(handles, HostValue::bytes(vec![0u8; n])))
            }
            BUILTIN_BYTES_FROM_STRING => {
                let s = str_arg(handles, 0)?;
                Ok(ret_value(handles, HostValue::bytes(s.as_bytes().to_vec())))
            }
            BUILTIN_BYTES_SET => {
                let data = match ref_arg(handles, 0)? {
                    HostValue::Bytes(b) => b,
                    _ => return Err(VmError::Native("bytes.set expects byte[]".into())),
                };
                let index = int_arg(1)?;
                let value = int_arg(2)? as u8;
                let mut bytes = data.borrow_mut();
                if index < 0 || index as usize >= bytes.len() {
                    return Err(VmError::Native(format!(
                        "byte[] index {index} out of bounds (length {})",
                        bytes.len()
                    )));
                }
                bytes[index as usize] = value;
                Ok(BcValue::I64(0))
            }
            BUILTIN_BYTES_SLICE => {
                let data = match ref_arg(handles, 0)? {
                    HostValue::Bytes(b) => b,
                    _ => return Err(VmError::Native("bytes.slice expects byte[]".into())),
                };
                let start = int_arg(1)?;
                let end = int_arg(2)?;
                let bytes = data.borrow();
                let n = bytes.len() as i64;
                if start < 0 || end < 0 || start > end || end > n {
                    return Err(VmError::Native(format!(
                        "byte[] slice {start}..{end} out of bounds (length {n})"
                    )));
                }
                let slice = bytes[start as usize..end as usize].to_vec();
                drop(bytes);
                Ok(ret_value(handles, HostValue::bytes(slice)))
            }
            BUILTIN_BYTES_CLEAR => {
                let data = match ref_arg(handles, 0)? {
                    HostValue::Bytes(b) => b,
                    _ => return Err(VmError::Native("bytes.clear expects byte[]".into())),
                };
                data.borrow_mut().clear();
                crate::value::bump_bytes_generation(&data);
                Ok(BcValue::I64(0))
            }
            BUILTIN_MAP_KEYS_REF | BUILTIN_MAP_VALUES_REF => {
                let coll = ref_arg(handles, 0)?;
                let HostValue::Map(map) = &coll else {
                    return Err(VmError::Native(
                        "WBC map keys/values arg 0: expected map".into(),
                    ));
                };
                let map = map.borrow();
                let items: Vec<HostValue> = if builtin == BUILTIN_MAP_KEYS_REF {
                    map.iter().map(|(k, _)| k.clone()).collect()
                } else {
                    map.iter().map(|(_, v)| v.clone()).collect()
                };
                drop(map);
                Ok(ret_value(handles, HostValue::array(items)))
            }
            BUILTIN_SET_VALUES_REF => {
                let coll = ref_arg(handles, 0)?;
                let HostValue::Set(set) = &coll else {
                    return Err(VmError::Native(
                        "WBC set.values arg 0: expected set".into(),
                    ));
                };
                let items = set.borrow().clone();
                Ok(ret_value(handles, HostValue::array(items)))
            }
            BUILTIN_I32_TO_STRING | BUILTIN_U32_TO_STRING => {
                let text = match args.first() {
                    Some(BcValue::I32(v)) => {
                        if builtin == BUILTIN_U32_TO_STRING {
                            (*v as u32).to_string()
                        } else {
                            v.to_string()
                        }
                    }
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected i32"
                        )))
                    }
                };
                Ok(ret_str(handles, text))
            }
            BUILTIN_I64_TO_STRING | BUILTIN_U64_TO_STRING => {
                let text = match args.first() {
                    Some(BcValue::I64(v)) => {
                        if builtin == BUILTIN_U64_TO_STRING {
                            (*v as u64).to_string()
                        } else {
                            v.to_string()
                        }
                    }
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected i64"
                        )))
                    }
                };
                Ok(ret_str(handles, text))
            }
            BUILTIN_F64_TO_STRING => match args.first() {
                Some(BcValue::F64(v)) => Ok(ret_str(handles, crate::value::format_float(*v))),
                _ => Err(VmError::Native("WBC builtin f64_to_string: expected f64".into())),
            },
            BUILTIN_BOOL_TO_STRING => {
                let value = match args.first() {
                    Some(BcValue::Bool(v)) => *v,
                    Some(BcValue::I64(v)) => *v != 0,
                    Some(BcValue::I32(v)) => *v != 0,
                    _ => {
                        return Err(VmError::Native(
                            "WBC builtin bool_to_string: expected bool".into(),
                        ))
                    }
                };
                Ok(ret_str(handles, value.to_string()))
            }
            BUILTIN_REF_TO_STRING => {
                let value = ref_arg(handles, 0)?;
                Ok(ret_str(handles, value.display()))
            }
            BUILTIN_SEQ_IS_EMPTY => {
                let coll = ref_arg(handles, 0)?;
                let empty = match &coll {
                    HostValue::Array(items)
                    | HostValue::List(items)
                    | HostValue::Set(items) => items.borrow().is_empty(),
                    HostValue::Map(items) => items.borrow().is_empty(),
                    HostValue::Queue(items) => items.borrow().is_empty(),
                    HostValue::Bytes(b) => b.borrow().is_empty(),
                    HostValue::Str(s) => s.is_empty(),
                    _ => {
                        return Err(VmError::Native(
                            "WBC is_empty arg 0: expected collection".into(),
                        ))
                    }
                };
                Ok(BcValue::I64(i64::from(empty)))
            }
            BUILTIN_SEQ_SUM_REMOVE_AT => {
                let coll = ref_arg(handles, 0)?;
                let index = int_arg(1)?;
                let item = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        let mut items = items.borrow_mut();
                        if index < 0 || index as usize >= items.len() {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} remove index out of bounds (length {})",
                                items.len()
                            )));
                        }
                        items.remove(index as usize)
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                };
                Ok(ret_value(handles, item))
            }
            BUILTIN_SEQ_SUM_ADD_RANGE => {
                let coll = ref_arg(handles, 0)?;
                let other = ref_arg(handles, 1)?;
                let copied = match &other {
                    HostValue::Array(items) | HostValue::List(items) => items.borrow().clone(),
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 1: expected array/list"
                    ))),
                };
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        items.borrow_mut().extend(copied);
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_SUM_FILL => {
                let coll = ref_arg(handles, 0)?;
                let value = ref_arg(handles, 1)?;
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        for slot in items.borrow_mut().iter_mut() {
                            *slot = value.clone();
                        }
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_SUM_TRUNCATE => {
                let coll = ref_arg(handles, 0)?;
                let n = int_arg(1)?;
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        let mut items = items.borrow_mut();
                        let keep = n.max(0) as usize;
                        if keep < items.len() {
                            items.truncate(keep);
                        }
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_SUM_SWAP => {
                let coll = ref_arg(handles, 0)?;
                let left = int_arg(1)?;
                let right = int_arg(2)?;
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        let mut items = items.borrow_mut();
                        if left < 0 || right < 0
                            || left as usize >= items.len() || right as usize >= items.len()
                        {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} swap index out of bounds (length {})",
                                items.len()
                            )));
                        }
                        items.swap(left as usize, right as usize);
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_SUM_REVERSE => {
                let coll = ref_arg(handles, 0)?;
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items.borrow_mut().reverse(),
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_SUM_LAST => {
                let coll = ref_arg(handles, 0)?;
                let item = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        items.borrow().last().cloned()
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }.ok_or_else(|| VmError::Native("Last on an empty list".into()))?;
                Ok(ret_value(handles, item))
            }
            BUILTIN_SEQ_LAST_I32 | BUILTIN_SEQ_LAST_I64 | BUILTIN_SEQ_LAST_F64
            | BUILTIN_SEQ_LAST_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let item = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        items.borrow().last().cloned()
                    }
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                }.ok_or_else(|| VmError::Native("Last on an empty list".into()))?;
                let value = match (builtin, item) {
                    (BUILTIN_SEQ_LAST_I32, HostValue::Int(v)) => BcValue::I32(v as i32),
                    (BUILTIN_SEQ_LAST_I32, HostValue::UInt(v)) => BcValue::I32(v as i32),
                    (BUILTIN_SEQ_LAST_I64, HostValue::Int(v)) => BcValue::I64(v),
                    (BUILTIN_SEQ_LAST_I64, HostValue::UInt(v)) => BcValue::I64(v as i64),
                    (BUILTIN_SEQ_LAST_F64, HostValue::Float(v)) => BcValue::F64(v),
                    (BUILTIN_SEQ_LAST_BOOL, HostValue::Bool(v)) => BcValue::I64(i64::from(v)),
                    (BUILTIN_SEQ_LAST_BOOL, HostValue::Int(v)) => BcValue::I64(i64::from(v != 0)),
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin}: element kind mismatch"
                    ))),
                };
                Ok(value)
            }
            BUILTIN_SEQ_INDEX_OF_I32 | BUILTIN_SEQ_INDEX_OF_I64
            | BUILTIN_SEQ_INDEX_OF_F64 | BUILTIN_SEQ_INDEX_OF_BOOL
            | BUILTIN_SEQ_COUNT_OF_I32 | BUILTIN_SEQ_COUNT_OF_I64
            | BUILTIN_SEQ_COUNT_OF_F64 | BUILTIN_SEQ_COUNT_OF_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let tag = match builtin {
                    BUILTIN_SEQ_INDEX_OF_I32 | BUILTIN_SEQ_COUNT_OF_I32 => 1,
                    BUILTIN_SEQ_INDEX_OF_I64 | BUILTIN_SEQ_COUNT_OF_I64 => 2,
                    BUILTIN_SEQ_INDEX_OF_F64 | BUILTIN_SEQ_COUNT_OF_F64 => 3,
                    _ => 4,
                };
                let needle = typed_elem_to_host(
                    args.get(1).ok_or_else(|| VmError::Native("missing query value".into()))?,
                    handles,
                    tag,
                )?;
                let items = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items,
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                };
                let is_index = matches!(builtin, BUILTIN_SEQ_INDEX_OF_I32
                    | BUILTIN_SEQ_INDEX_OF_I64 | BUILTIN_SEQ_INDEX_OF_F64
                    | BUILTIN_SEQ_INDEX_OF_BOOL);
                let result = if is_index {
                    items.borrow().iter().position(|v| values_equal(v, &needle)).map_or(-1, |i| i as i32)
                } else {
                    items.borrow().iter().filter(|v| values_equal(v, &needle)).count() as i32
                };
                Ok(BcValue::I32(result))
            }
            BUILTIN_SEQ_SUM_INDEX_OF => {
                let coll = ref_arg(handles, 0)?;
                let needle = ref_arg(handles, 1)?;
                let items = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items,
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                };
                let found = items.borrow().iter().position(|v| values_equal(v, &needle));
                Ok(BcValue::I32(found.map_or(-1, |index| index as i32)))
            }
            BUILTIN_SEQ_SUM_COUNT_OF => {
                let coll = ref_arg(handles, 0)?;
                let needle = ref_arg(handles, 1)?;
                let items = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items,
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                };
                let count = items.borrow().iter().filter(|v| values_equal(v, &needle)).count();
                Ok(BcValue::I32(count as i32))
            }
            BUILTIN_SEQ_SUM_REMOVE_VALUE => {
                let coll = ref_arg(handles, 0)?;
                let needle = ref_arg(handles, 1)?;
                let items = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items,
                    _ => return Err(VmError::Native(format!(
                        "WBC builtin {builtin} arg 0: expected array/list"
                    ))),
                };
                let mut items = items.borrow_mut();
                let Some(index) = items.iter().position(|v| values_equal(v, &needle)) else {
                    return Ok(BcValue::I64(0));
                };
                items.remove(index);
                Ok(BcValue::I64(1))
            }
            BUILTIN_SEQ_FILL_I32
            | BUILTIN_SEQ_FILL_I64
            | BUILTIN_SEQ_FILL_F64
            | BUILTIN_SEQ_FILL_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let value = match builtin {
                    BUILTIN_SEQ_FILL_I32 => HostValue::Int(match args.get(1) {
                        Some(BcValue::I32(v)) => i64::from(*v),
                        Some(BcValue::I64(v)) => *v,
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 1: expected i32"
                            )))
                        }
                    }),
                    BUILTIN_SEQ_FILL_I64 => HostValue::Int(int_arg(1)?),
                    BUILTIN_SEQ_FILL_F64 => match args.get(1) {
                        Some(BcValue::F64(v)) => HostValue::Float(*v),
                        _ => {
                            return Err(VmError::Native(format!(
                                "WBC builtin {builtin} arg 1: expected f64"
                            )))
                        }
                    },
                    _ => HostValue::Bool(int_arg(1)? != 0),
                };
                match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        for slot in items.borrow_mut().iter_mut() {
                            *slot = value.clone();
                        }
                    }
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected array/list"
                        )))
                    }
                }
                Ok(BcValue::I64(0))
            }
            BUILTIN_SEQ_REMOVE_VALUE_I32
            | BUILTIN_SEQ_REMOVE_VALUE_I64
            | BUILTIN_SEQ_REMOVE_VALUE_F64
            | BUILTIN_SEQ_REMOVE_VALUE_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let tag = match builtin {
                    BUILTIN_SEQ_REMOVE_VALUE_I32 => 1,
                    BUILTIN_SEQ_REMOVE_VALUE_I64 => 2,
                    BUILTIN_SEQ_REMOVE_VALUE_F64 => 3,
                    _ => 4,
                };
                let needle = typed_elem_to_host(
                    args.get(1)
                        .ok_or_else(|| VmError::Native("missing remove value".into()))?,
                    handles,
                    tag,
                )?;
                let items = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => items,
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected array/list"
                        )))
                    }
                };
                let mut items = items.borrow_mut();
                let Some(index) = items.iter().position(|v| values_equal(v, &needle)) else {
                    return Ok(BcValue::I64(0));
                };
                items.remove(index);
                Ok(BcValue::I64(1))
            }
            BUILTIN_SEQ_REMOVE_AT_I32
            | BUILTIN_SEQ_REMOVE_AT_I64
            | BUILTIN_SEQ_REMOVE_AT_F64
            | BUILTIN_SEQ_REMOVE_AT_BOOL => {
                let coll = ref_arg(handles, 0)?;
                let index = int_arg(1)?;
                let item = match &coll {
                    HostValue::Array(items) | HostValue::List(items) => {
                        let mut items = items.borrow_mut();
                        if index < 0 || index as usize >= items.len() {
                            return Err(VmError::Native("remove index out of bounds".into()));
                        }
                        items.remove(index as usize)
                    }
                    _ => {
                        return Err(VmError::Native(format!(
                            "WBC builtin {builtin} arg 0: expected array/list"
                        )))
                    }
                };
                Ok(match builtin {
                    BUILTIN_SEQ_REMOVE_AT_I32 => match item {
                        HostValue::Int(v) => BcValue::I32(v as i32),
                        HostValue::UInt(v) => BcValue::I32(v as i32),
                        _ => {
                            return Err(VmError::Native(
                                "WBC remove_at: expected integer element".into(),
                            ))
                        }
                    },
                    BUILTIN_SEQ_REMOVE_AT_I64 => match item {
                        HostValue::Int(v) => BcValue::I64(v),
                        HostValue::UInt(v) => BcValue::I64(v as i64),
                        _ => {
                            return Err(VmError::Native(
                                "WBC remove_at: expected integer element".into(),
                            ))
                        }
                    },
                    BUILTIN_SEQ_REMOVE_AT_F64 => match item {
                        HostValue::Float(v) => BcValue::F64(v),
                        _ => {
                            return Err(VmError::Native(
                                "WBC remove_at: expected float element".into(),
                            ))
                        }
                    },
                    _ => match item {
                        HostValue::Bool(v) => BcValue::I64(i64::from(v)),
                        HostValue::Int(v) => BcValue::I64(i64::from(v != 0)),
                        _ => {
                            return Err(VmError::Native(
                                "WBC remove_at: expected bool element".into(),
                            ))
                        }
                    },
                })
            }
            BUILTIN_IO_READ_LINE => Ok(ret_str(
                handles,
                crate::builtins::io_read_line_default(),
            )),
            BUILTIN_IO_READ_BYTES | BUILTIN_IO_WRITE_BYTES => {
                let mut host_args = Vec::with_capacity(args.len());
                for value in args.iter() {
                    host_args.push(bc_to_host(*value, handles));
                }
                let result = if builtin == BUILTIN_IO_READ_BYTES {
                    crate::builtins::io_read_bytes_values(&host_args, 0, crate::Span::default())
                } else {
                    crate::builtins::io_write_bytes_values(&host_args, 0, crate::Span::default())
                }
                .map_err(|error| VmError::Native(error.message))?;
                Ok(host_to_bc(&result, handles))
            }
            other => Err(VmError::Native(format!(
                "WBC builtin {other} is not supported by hybrid host"
            ))),
        }
    }

    fn collection_snapshot(
        &mut self,
        value: &BcValue,
        tag: u32,
    ) -> Result<Vec<BcValue>, VmError> {
        let BcValue::Ref(handle) = *value else {
            return Err(VmError::Native(
                "WBC collection callback: receiver is not a reference".into(),
            ));
        };
        let collection = self
            .handles
            .resolve(handle)
            .cloned()
            .ok_or_else(|| VmError::Native("WBC collection callback: invalid receiver handle".into()))?;
        let items = match collection {
            HostValue::Array(items) | HostValue::List(items) => items.borrow().clone(),
            _ => {
                return Err(VmError::Native(
                    "WBC collection callback: receiver is not an array/list".into(),
                ))
            }
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let converted = match tag {
                0 => host_to_bc(&item, self.handles),
                1 => match item {
                    HostValue::Int(v) => BcValue::I32(v as i32),
                    HostValue::UInt(v) => BcValue::I32(v as i32),
                    _ => return Err(VmError::Native("WBC collection callback: expected i32".into())),
                },
                2 => match item {
                    HostValue::Int(v) => BcValue::I64(v),
                    HostValue::UInt(v) => BcValue::I64(v as i64),
                    _ => return Err(VmError::Native("WBC collection callback: expected i64".into())),
                },
                3 => match item {
                    HostValue::Float(v) => BcValue::F64(v),
                    _ => return Err(VmError::Native("WBC collection callback: expected f64".into())),
                },
                4 => match item {
                    HostValue::Bool(v) => BcValue::I64(i64::from(v)),
                    HostValue::Int(v) => BcValue::I64(i64::from(v != 0)),
                    HostValue::UInt(v) => BcValue::I64(i64::from(v != 0)),
                    _ => return Err(VmError::Native("WBC collection callback: expected bool".into())),
                },
                _ => return Err(VmError::Native("WBC collection callback: unknown element tag".into())),
            };
            out.push(converted);
        }
        Ok(out)
    }

    fn make_collection_like(
        &mut self,
        template: &BcValue,
        tag: u32,
        items: Vec<BcValue>,
    ) -> Result<BcValue, VmError> {
        let BcValue::Ref(handle) = *template else {
            return Err(VmError::Native(
                "WBC collection callback: template is not a reference".into(),
            ));
        };
        let is_array = match self.handles.resolve(handle) {
            Some(HostValue::Array(_)) => true,
            Some(HostValue::List(_)) => false,
            _ => {
                return Err(VmError::Native(
                    "WBC collection callback: template is not an array/list".into(),
                ))
            }
        };
        let mut converted = Vec::with_capacity(items.len());
        for item in items {
            let host = match tag {
                0 => match item {
                    BcValue::Ref(h) => self
                        .handles
                        .resolve(h)
                        .cloned()
                        .ok_or_else(|| VmError::Native("WBC collection callback: invalid element handle".into()))?,
                    _ => return Err(VmError::Native("WBC collection callback: expected reference element".into())),
                },
                1 => match item {
                    BcValue::I32(v) => HostValue::Int(v as i64),
                    BcValue::I64(v) => HostValue::Int(v),
                    _ => return Err(VmError::Native("WBC collection callback: expected i32 element".into())),
                },
                2 => match item {
                    BcValue::I64(v) => HostValue::Int(v),
                    BcValue::I32(v) => HostValue::Int(v as i64),
                    _ => return Err(VmError::Native("WBC collection callback: expected i64 element".into())),
                },
                3 => match item {
                    BcValue::F64(v) => HostValue::Float(v),
                    _ => return Err(VmError::Native("WBC collection callback: expected f64 element".into())),
                },
                4 => match item {
                    BcValue::I64(v) => HostValue::Bool(v != 0),
                    BcValue::I32(v) => HostValue::Bool(v != 0),
                    BcValue::Bool(v) => HostValue::Bool(v),
                    _ => return Err(VmError::Native("WBC collection callback: expected bool element".into())),
                },
                _ => return Err(VmError::Native("WBC collection callback: unknown element tag".into())),
            };
            converted.push(host);
        }
        let value = if is_array {
            HostValue::array(converted)
        } else {
            HostValue::list(converted)
        };
        Ok(BcValue::Ref(self.handles.insert(value, TypeHandle(0))))
    }

    fn exception_is_type(&mut self, thrown: &BcValue, catch_type: TypeHandle) -> bool {
        let BcValue::Ref(handle) = thrown else {
            return false;
        };
        let Some(actual) = self.handles.type_of(*handle) else {
            return false;
        };
        if actual == catch_type {
            return true;
        }
        // 当前 WangMeta 类型段只直接记录接口实现；类继承字段接入后在此继续沿父类链判定。
        self.symbols
            .and_then(|symbols| symbols.type_def(actual))
            .is_some_and(|def| def.interfaces.contains(&catch_type))
    }

    fn get_global(&mut self, slot: u32, expected: RegType) -> Result<BcValue, VmError> {
        if let Some((symbols,nominal))=self.symbols.and_then(|s|s.rc_option_global_slots.get(&slot).map(|n|(s,*n))){
            if expected!=RegType::Ref||self.worker_globals.is_some()||super::bytecode::in_task()||self.handles.owner_depth==0{return Err(rc_option_global_error());}
            let storage=self.rc_option_globals.as_ref().ok_or_else(rc_option_global_error)?;
            let value={
                let storage=storage.try_borrow().map_err(|_|rc_option_global_error())?;
                if !storage.owns_slot(&symbols.nominal_namespace,slot,nominal){return Err(rc_option_global_error());}
                storage.get(slot).ok_or_else(rc_option_global_error)?
            };
            // Every read has an independent counted temporary; the root value
            // itself is never a HostHandleTable slot or a shared raw Ref.
            return Ok(BcValue::Ref(self.handles.insert(HostValue::LocalRcOption(value),TypeHandle(0))));
        }
        let Some(globals) = self.globals.as_ref() else {
            return Err(VmError::Native(format!(
                "hybrid host: global slots are not attached (slot {slot})"
            )));
        };
        let storage = globals.lock().map_err(|_| {
            VmError::Native("hybrid host: global storage lock poisoned".into())
        })?;
        let value = storage.get(slot, expected)?;
        if let Some(worker)=self.worker_globals.as_mut() {
            if let BcValue::Ref(raw)=value {
                if let Some(snapshot)=storage.static_byte_globals.clone(){
                    drop(storage);return worker.get(slot,Some(&snapshot),self.handles);
                }
                // Process resources have a root-owned storage pin. Do not try
                // resolving a parent-local numeric slot in the fresh table.
                if raw!=0 && !storage.process_pins.contains_key(&(slot as usize)){
                    return Err(VmError::Native("E_WBC_WORKER_GLOBAL_OWNER: foreign local reference global".into()));
                }
            }
        }
        if matches!(value,BcValue::Ref(h) if self.handles.shared_classes.is_collection(h)){return Err(VmError::Native("E_WBC_CLASS_COLLECTION_OWNER: ordinary global read refused".into()));}
        if let Some(pin)=resource::borrow(value){
            if self.handles.owner_depth==0 {
                if let BcValue::Ref(raw)=value { self.handles.process_roots.insert(raw,pin); }
            } else { resource::handoff(Some(pin)); }
        }
        Ok(value)
    }

    fn set_global_at(&mut self,method:usize,pc:usize,slot:u32,value:BcValue)->Result<(),VmError>{
        if let Some((symbols,nominal))=self.symbols.and_then(|s|s.rc_option_global_slots.get(&slot).map(|n|(s,*n))){
            if symbols.rc_option_global_set_sites.get(&(method,pc))!=Some(&slot){return Err(rc_option_global_error());}
            let init=symbols.rc_option_global_init_sites.get(&slot)==Some(&(method,pc));
            if self.worker_globals.is_some()||super::bytecode::in_task()||self.handles.owner_depth==0{return Err(rc_option_global_error());}
            let BcValue::Ref(handle)=value else{return Err(rc_option_global_error());};
            let Some(HostValue::LocalRcOption(value))=self.handles.resolve(handle) else{return Err(rc_option_global_error());};
            let storage=self.rc_option_globals.as_ref().ok_or_else(rc_option_global_error)?;
            let mut storage=storage.try_borrow_mut().map_err(|_|rc_option_global_error())?;
            if !storage.owns_slot(&symbols.nominal_namespace,slot,nominal)||!storage.set(slot,value,init){return Err(rc_option_global_error());}
            return Ok(());
        }
        self.set_global(slot,value)
    }
    fn set_global(&mut self, slot:u32,value:BcValue)->Result<(),VmError>{
        if matches!(value,BcValue::Ref(h) if self.handles.local_rc_lists.contains_key(&h)){return Err(local_rc_list_error());}
        if self.symbols.is_some_and(|s|s.rc_option_global_slots.contains_key(&slot)){return Err(rc_option_global_error());}
        // A forged ordinary slot must not steal the new typed root owner or
        // keep a counted option ticket alive through raw global aliasing.
        if matches!(value,BcValue::Ref(h) if matches!(self.handles.resolve(h),Some(HostValue::LocalRcOption(_)))){return Err(rc_option_global_error());}
        if self.worker_globals.is_some() && matches!(value,BcValue::Ref(_)) {
            return Err(VmError::Native("E_WBC_WORKER_GLOBAL_OWNER: reference global write is not admitted from a worker".into()));
        }
        if matches!(value,BcValue::Ref(h) if self.handles.shared_classes.local(h)||self.handles.shared_classes.is_collection(h)){return Err(VmError::Native("E_WBC_SHARED_CLASS: explicit global class owner not admitted".into()));}
        self.reject_class_escape(value)?;
        self.reject_using_escape(value)?;
        self.reject_nested_sum_escape(value)?;
        self.reject_scoped_callable_escape(value)?;
        if self.handles.collection_stamps.crosses_boundary(&[value],self.handles){return Err(VmError::Native("E_ANY_COLLECTION_IDENTITY: certified collection cannot enter global storage".into()));}
        if matches!(value,BcValue::Ref(h) if self.handles.wide_pod_namespaces.contains_key(&h)){return Err(VmError::Native("E_WIDE_POD_ESCAPE: private record cannot enter global storage".into()));}
        let Some(globals) = self.globals.as_ref() else {
            return Err(VmError::Native(format!(
                "hybrid host: global slots are not attached (slot {slot})"
            )));
        };
        let mut storage = globals.lock().map_err(|_| {
            VmError::Native("hybrid host: global storage lock poisoned".into())
        })?;
        storage.set(slot, value)
    }

    fn make_wide_task_outcome(&mut self, value: crate::ir::WideTaskOutcome) -> Result<BcValue, VmError> {
        Ok(BcValue::Ref(self.handles.insert(HostValue::WideTaskOutcome(value), TypeHandle(0))))
    }

    fn inline_sum_make(
        &mut self,
        layout_code: u32,
        variant_high: u32,
        payload: Option<BcValue>,
    ) -> Result<BcValue, VmError> {
        let layout = InlineSum::from_code(layout_code)
            .ok_or_else(|| VmError::Native(format!("invalid inline sum layout {layout_code}")))?;
        let variant = match variant_high {
            0 => layout.family().variants()[0],
            1 => layout.family().variants()[1],
            _ => return Err(VmError::Native("invalid inline sum variant".into())),
        };
        let host_payload = match payload {
            Some(value) => {
                if layout == InlineSum::RcOptionI64 {
                    Some(bc_to_host(value, &*self.handles))
                } else {
                    let codec = layout
                        .payload(variant)
                        .ok_or_else(|| VmError::Native("inline sum variant has no payload".into()))?;
                    if layout.has_nested(){
                        let canonical=match (codec,value){
                            (SumPayload::Bool,BcValue::I64(0|1)|BcValue::Bool(_))=>true,
                            (SumPayload::Signed(SumWidth::W8),BcValue::I32(v))=>i8::try_from(v).is_ok(),
                            (SumPayload::Signed(SumWidth::W16),BcValue::I32(v))=>i16::try_from(v).is_ok(),
                            (SumPayload::Signed(SumWidth::W32),BcValue::I32(_))=>true,
                            (SumPayload::Unsigned(SumWidth::W8),BcValue::I32(v))=>u8::try_from(v).is_ok(),
                            (SumPayload::Unsigned(SumWidth::W16),BcValue::I32(v))=>u16::try_from(v).is_ok(),
                            (SumPayload::Unsigned(SumWidth::W32),BcValue::I32(_))=>true,
                            (SumPayload::Float(crate::types::FloatTy::F32),BcValue::F64(v))=>v.is_nan()||f64::from(v as f32)==v,
                            (SumPayload::Nested(_),BcValue::Ref(_))=>true,
                            _=>false,
                        };
                        if !canonical{return Err(VmError::Native("E_NESTED_SUM_SIGNATURE: noncanonical scalar carrier".into()));}
                    }
                    Some(match (codec, value) {
                        (SumPayload::Bool, BcValue::I64(value)) => HostValue::Bool(value != 0),
                        (SumPayload::Bool, BcValue::Bool(value)) => HostValue::Bool(value),
                        (SumPayload::Bool, BcValue::I32(value)) => HostValue::Bool(value != 0),
                        (SumPayload::Signed(width), BcValue::I32(value)) => {
                            if matches!(width, SumWidth::W64) {
                                HostValue::Int(i64::from(value))
                            } else {
                                HostValue::Int(i64::from(value))
                            }
                        }
                        (SumPayload::Signed(_), BcValue::I64(value)) => HostValue::Int(value),
                        (SumPayload::Unsigned(width), BcValue::I32(value)) => {
                            if matches!(width, SumWidth::W64) {
                                HostValue::UInt(u64::from(value as u32))
                            } else {
                                HostValue::UInt(u64::from(value as u32))
                            }
                        }
                        (SumPayload::Unsigned(_), BcValue::I64(value)) => {
                            HostValue::UInt(value as u64)
                        }
                        (SumPayload::Float(_), BcValue::F64(value)) => HostValue::Float(value),
                        (SumPayload::Nested(inner),BcValue::Ref(handle))=>{
                            let value=self.handles.resolve(handle).cloned().ok_or_else(||VmError::Native("E_NESTED_SUM_SIGNATURE: invalid child sum handle".into()))?;
                            if value.inline_layout()!=Some(inner.layout()){return Err(VmError::Native("E_NESTED_SUM_SIGNATURE: child sum layout mismatch".into()));}value
                        },
                        (SumPayload::OwnedStr, BcValue::Ref(handle))
                        | (SumPayload::OwnedBytes, BcValue::Ref(handle)) => self
                            .handles
                            .resolve(handle)
                            .cloned()
                            .ok_or_else(|| VmError::Native("invalid inline sum payload handle".into()))?,
                        _ => {
                            return Err(VmError::Native(
                                "inline sum payload does not match its declared layout".into(),
                            ))
                        }
                    })
                }
            }
            None => None,
        };
        let value = if layout == InlineSum::RcOptionI64 {
            match variant {
                InlineVariant::None => HostValue::LocalRcOption(LocalRcOption::None),
                _ => {
                    return Err(VmError::Native(
                        "an owned Some requires Weak.Upgrade".into(),
                    ))
                }
            }
        } else {
            HostValue::sum_value(layout, variant, host_payload.as_ref())
                .ok_or_else(|| VmError::Native("invalid checked inline-sum payload".into()))?
        };
        Ok(BcValue::Ref(self.handles.insert(value, TypeHandle(0))))
    }

    fn inline_sum_variant(
        &mut self,
        value: BcValue,
        layout_code: u32,
    ) -> Result<u32, VmError> {
        let layout = InlineSum::from_code(layout_code)
            .ok_or_else(|| VmError::Native(format!("invalid inline sum layout {layout_code}")))?;
        let BcValue::Ref(handle) = value else {
            return Err(VmError::TypeFault {
                expected: RegType::Ref,
                found: value.reg_type(),
            });
        };
        let host = self
            .handles
            .resolve(handle)
            .ok_or_else(|| VmError::Native("invalid inline sum handle".into()))?;
        if host.inline_layout() != Some(layout) {
            return Err(VmError::Native("inline sum layout mismatch".into()));
        }
        let variant = host
            .inline_variant()
            .ok_or_else(|| VmError::Native("expected an inline sum value".into()))?;
        Ok(u32::from(matches!(
            variant,
            InlineVariant::Some | InlineVariant::Err
        )))
    }

    fn inline_sum_payload(
        &mut self,
        value: BcValue,
        layout_code: u32,
        variant_high: u32,
    ) -> Result<BcValue, VmError> {
        let layout = InlineSum::from_code(layout_code)
            .ok_or_else(|| VmError::Native(format!("invalid inline sum layout {layout_code}")))?;
        let BcValue::Ref(handle) = value else {
            return Err(VmError::TypeFault {
                expected: RegType::Ref,
                found: value.reg_type(),
            });
        };
        let host = self
            .handles
            .resolve(handle)
            .cloned()
            .ok_or_else(|| VmError::Native("invalid inline sum handle".into()))?;
        if host.inline_layout() != Some(layout) {
            return Err(VmError::Native("inline sum layout mismatch".into()));
        }
        let variant = match variant_high {
            0 => layout.family().variants()[0],
            1 => layout.family().variants()[1],
            _ => return Err(VmError::Native("invalid inline sum variant".into())),
        };
        if host.inline_variant() != Some(variant) {
            return Err(VmError::Native("inline sum variant mismatch".into()));
        }
        let payload = host
            .inline_payload()
            .ok_or_else(|| VmError::Native("inline sum payload missing".into()))?;
        if layout == InlineSum::RcOptionI64 {
            return Ok(BcValue::Ref(self.handles.insert(payload, TypeHandle(0))));
        }
        let codec = layout
            .payload(variant)
            .ok_or_else(|| VmError::Native("inline sum variant has no payload".into()))?;
        Ok(match (codec, payload) {
            (SumPayload::Bool, HostValue::Bool(value)) => BcValue::I64(i64::from(value)),
            (SumPayload::Signed(width), HostValue::Int(value)) => {
                if matches!(width, SumWidth::W64) {
                    BcValue::I64(value)
                } else {
                    BcValue::I32(value as i32)
                }
            }
            (SumPayload::Signed(width), HostValue::UInt(value)) => {
                if matches!(width, SumWidth::W64) {
                    BcValue::I64(value as i64)
                } else {
                    BcValue::I32(value as i32)
                }
            }
            (SumPayload::Unsigned(width), HostValue::UInt(value)) => {
                if matches!(width, SumWidth::W64) {
                    BcValue::I64(value as i64)
                } else {
                    BcValue::I32(value as i32)
                }
            }
            (SumPayload::Unsigned(width), HostValue::Int(value)) => {
                if matches!(width, SumWidth::W64) {
                    BcValue::I64(value)
                } else {
                    BcValue::I32(value as i32)
                }
            }
            (SumPayload::Float(_), HostValue::Float(value)) => BcValue::F64(value),
            (SumPayload::Nested(inner),payload @ HostValue::InlineSum(_)) if payload.inline_layout()==Some(inner.layout())=>BcValue::Ref(self.handles.insert(payload,TypeHandle(0))),
            (SumPayload::OwnedStr, payload @ HostValue::Str(_))
            | (SumPayload::OwnedBytes, payload @ HostValue::Bytes(_)) => {
                BcValue::Ref(self.handles.insert(payload, TypeHandle(0)))
            }
            _ => {
                return Err(VmError::Native(
                    "inline sum payload does not match its declared layout".into(),
                ))
            }
        })
    }

    fn poll_reload(&mut self) -> Result<(), VmError> {
        if let Some(slot) = &self.reload_slot {
            if slot.lock().expect("reload slot poisoned").is_some() {
                return Err(VmError::Reload);
            }
        }
        Ok(())
    }

    fn make_i32_list(&mut self, items: Vec<i32>) -> Result<BcValue, VmError> {
        let values = items
            .into_iter()
            .map(|item| HostValue::Int(i64::from(item)))
            .collect();
        Ok(BcValue::Ref(
            self.handles.insert(HostValue::list(values), TypeHandle(0)),
        ))
    }

    fn inline_sum_equals(
        &mut self,
        left: BcValue,
        right: BcValue,
        layout_code: u32,
    ) -> Result<bool, VmError> {
        let layout = InlineSum::from_code(layout_code)
            .ok_or_else(|| VmError::Native(format!("invalid inline sum layout {layout_code}")))?;
        let (BcValue::Ref(left_handle), BcValue::Ref(right_handle)) = (left, right) else {
            return Err(VmError::TypeFault {
                expected: RegType::Ref,
                found: left.reg_type(),
            });
        };
        let left = self
            .handles
            .resolve(left_handle)
            .ok_or_else(|| VmError::Native("invalid inline sum handle".into()))?;
        let right = self
            .handles
            .resolve(right_handle)
            .ok_or_else(|| VmError::Native("invalid inline sum handle".into()))?;
        if left.inline_layout() != Some(layout) || right.inline_layout() != Some(layout) {
            return Err(VmError::Native("inline sum layout mismatch".into()));
        }
        Ok(values_equal(left, right))
    }
}

// ------------------------- 注册表 / 热更改绑 -------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct LoadSummary {
    pub image_id: u32,
    pub generation: u32,
    pub exports: Vec<String>,
    pub method_count: usize,
    /// 本次改绑（rebind）的方法槽数量；首次加载为 0。
    pub rebound: usize,
}

/// 宿主侧 slab 匹配上下文：target / CPU 特性 / 布局摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlabHostContext {
    pub target: ArchiveTarget,
    pub cpu_features: String,
    pub layout_digest: String,
}

struct PreparedLoad {
    lib: LoadedLib,
    generation: u32,
    storage: Arc<Mutex<GlobalStorage>>,
    rc_option_globals:Option<Rc<RefCell<super::rc_option_global::RootStorage>>>,
    random: GameRandom,
}

/// 主 VM 持有的 hybrid 模块注册表。
#[derive(Default)]
pub struct HybridRegistry {
    /// One cursor per VM, shared by its source interpreter and WBC exports.
    pub(crate) random: GameRandom,
    table: MethodTable,
    libs: HashMap<u32, LoadedLib>,
    exports: HashMap<String, (u32, MethodHandle, ExportKind)>,
    /// 归档的旧代库；在途帧退出前保留其代码与镜像，不参与新调用分发。
    archived: Vec<LoadedLib>,
    /// 跨边界引用句柄表（跨 reload 存活，不清空）。
    handles: HostHandleTable,
    /// 显式注册的原生方法闭包。
    natives: Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>>,
    /// 当前在途 WBC 帧计数；热更归档的旧代库在计数归零前不回收。
    inflight: u32,
    /// 宿主匹配上下文；未设置时 native slab 一律回退 WBC。
    slab_context: Option<SlabHostContext>,
    /// `(image_id, generation)` → 全局变量槽位状态；同代主调用与 worker 共享。
    globals: HashMap<(u32, u32), Arc<Mutex<GlobalStorage>>>,
    rc_option_globals:HashMap<(u32,u32),Rc<RefCell<super::rc_option_global::RootStorage>>>,
    /// 已校验的替换镜像邮箱；由宿主 watch 线程写入，WBC 在语句边界协作重载。
    reload_slot: WbcReloadSlot,
    /// 当前宿主进程参数，供 WBC `Sys.OsArgs`/`Os.Args` 与 VM 对齐。
    host_args: Option<Arc<Vec<String>>>,
    /// 网络/WS 句柄注册表，跨 WBC 调用存活。
    net: NetRegistryArc,
}

impl HybridRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start the registry's WBC random stream at the exact replay seed.
    pub fn with_random_seed(seed: std::num::NonZeroU64) -> Self {
        Self {
            random: GameRandom::seeded(seed),
            ..Self::default()
        }
    }

    pub fn set_host_args(&mut self, args: Vec<String>) {
        self.host_args = Some(Arc::new(args));
    }

    pub fn reload_slot(&self) -> WbcReloadSlot {
        self.reload_slot.clone()
    }

    pub fn offer_reload(&self, bytes: Vec<u8>) {
        *self.reload_slot.lock().expect("reload slot poisoned") = Some(bytes);
    }

    pub fn take_reload(&self) -> Option<Vec<u8>> {
        self.reload_slot.lock().expect("reload slot poisoned").take()
    }

    pub fn set_slab_context(&mut self, context: SlabHostContext) {
        self.slab_context = Some(context);
    }

    pub fn clear_slab_context(&mut self) {
        self.slab_context = None;
    }

    /// 原生 slab 是否可在当前宿主执行，且存在已注册的原生闭包。
    fn native_usable(&self, lib: &LoadedLib, handle: MethodHandle) -> bool {
        let Some(slab) = lib.native_slab() else {
            return false;
        };
        let Some(ctx) = &self.slab_context else {
            return false;
        };
        if slab
            .check_host(
                ctx.target,
                WY_ABI_VERSION,
                WBC_ABI_VERSION,
                &ctx.cpu_features,
                &ctx.layout_digest,
            )
            .is_err()
        {
            return false;
        }
        // 没有可执行原生入口时，按方法级回退表继续走 WBC 冷路径。
        self.natives.lock().map(|n| n.contains_key(&handle)).unwrap_or(false)
    }

    /// 查询某个库中方法的实际分发决策（Native / Wbc）。
    pub fn resolve_dispatch(
        &self,
        image_id: u32,
        handle: MethodHandle,
    ) -> Option<ResolvedDispatch> {
        let lib = self.resolve_lib(image_id)?;
        let native_usable = self.native_usable(lib, handle);
        lib.fallback_table().resolve(handle, native_usable)
    }

    pub fn table(&self) -> &MethodTable {
        &self.table
    }

    pub fn export_names(&self) -> Vec<String> {
        self.exports.keys().cloned().collect()
    }

    pub(crate) fn record_library(&self) -> Result<&LoadedLib, String> {
        if self.libs.len() != 1 { return Err("expected one active WBC image".into()); }
        self.libs.values().next().ok_or_else(|| "missing active WBC image".to_owned())
    }

    pub(crate) fn export_record(&self, module: &str, name: &str) -> Result<Vec<u8>, String> {
        let lib = self.record_library()?;
        let program = lib.program().ok_or("missing WBC program")?;
        let mut modules = program.modules.iter().filter(|m| {
            if module.is_empty() { m.is_entry } else { m.name == module }
        });
        let owner = modules.next().ok_or("missing record module")?;
        if modules.next().is_some() { return Err("ambiguous record module".into()); }
        let mut globals = lib.globals().iter().filter(|g| g.module == owner.id && g.name == name);
        let global = globals.next().ok_or("missing record global")?;
        if globals.next().is_some() { return Err("ambiguous record global".into()); }
        let storage = self.globals.get(&(lib.image_id(), lib.generation()))
            .ok_or("missing active global storage")?;
        let slot = storage.lock().map_err(|_| "WBC global storage unavailable")?
            .get(global.slot, RegType::Ref).map_err(|_| "expected WBC object global")?;
        let value = bc_to_host(slot, &self.handles);
        crate::record::export_wbc(lib, &owner.name, &value)
    }

    /// 显式注册一个原生方法闭包；若已加载镜像包含同一方法句柄，注册签名
    /// 必须与镜像 ABI 签名一致，否则拒绝注册。
    pub fn register_native(
        &mut self,
        handle: MethodHandle,
        sig: MethodSig,
        call: Box<
            dyn FnMut(&[BcValue], &mut HostHandleTable) -> Result<BcValue, VmError> + Send,
        >,
    ) -> Result<(), VmModuleError> {
        for lib in self.libs.values().chain(self.archived.iter()) {
            if let Some(expected) = lib.symbols().native_sig(handle) {
                if *expected != sig {
                    return Err(VmModuleError::BadImage(format!(
                        "E_NATIVE_SIGNATURE_MISMATCH: native signature for method {} is {:?}, image requires {:?}",
                        handle.0, sig, expected
                    )));
                }
            }
        }
        self.natives
            .lock()
            .expect("native registry poisoned")
            .insert(handle, RegisteredNative { sig, call });
        Ok(())
    }

    pub fn native_sig(&self, handle: MethodHandle) -> Option<MethodSig> {
        self.natives
            .lock()
            .ok()
            .and_then(|n| n.get(&handle).map(|native| native.sig.clone()))
    }

    pub fn handles(&self) -> &HostHandleTable {
        &self.handles
    }

    pub fn handles_mut(&mut self) -> &mut HostHandleTable {
        &mut self.handles
    }

    /// 登记主 VM 引用值，返回跨边界句柄。
    pub fn register_handle(&mut self, value: HostValue) -> u64 {
        self.handles.insert_pinned(value, TypeHandle(0))
    }

    /// 回查句柄对应的主 VM 引用值（克隆）；失效返回 `None`。
    pub fn resolve_handle(&self, handle: u64) -> Option<HostValue> {
        self.handles.resolve(handle).cloned()
    }

    pub fn release_handle(&mut self, handle: u64) -> bool {
        self.handles.remove(handle)
    }

    pub fn handle_count(&self) -> usize {
        self.handles.live()
    }

    /// 该句柄是否仍被任一当前/归档代全局槽引用。
    pub fn handle_referenced_by_globals(&self, handle: u64) -> bool {
        self.globals.values().any(|storage| {
            storage
                .lock()
                .map(|storage| {
                    storage
                        .slots
                        .iter()
                        .any(|slot| matches!(*slot, BcValue::Ref(held) if held == handle))
                })
                // A poisoned lock cannot prove the handle unreferenced.
                .unwrap_or(true)
        })
    }

    /// 仅释放候选中未被全局槽引用的句柄；返回实际释放数量。
    pub fn release_handles_unreferenced(&mut self, candidates: &[u64]) -> usize {
        let mut removed = 0usize;
        for &handle in candidates {
            if self.handles.is_pinned(handle) || self.handle_referenced_by_globals(handle) {
                continue;
            }
            if self.handles.remove(handle) {
                removed += 1;
            }
        }
        removed
    }

    /// 进入一个在途 WBC 帧；返回代际计数快照。
    pub fn enter_frame(&mut self) -> u32 {
        self.inflight += 1;
        self.inflight
    }

    /// 退出一个在途 WBC 帧；归零后可回收归档旧代库。
    pub fn exit_frame(&mut self) {
        self.inflight = self.inflight.saturating_sub(1);
    }

    pub fn inflight(&self) -> u32 {
        self.inflight
    }

    /// 在途帧全部退出后，回收归档的旧代库代码与镜像。
    pub fn drain_archived(&mut self) {
        if self.inflight == 0 {
            self.archived.clear();
            let live: std::collections::HashSet<(u32, u32)> = self
                .libs
                .iter()
                .map(|(id, lib)| (*id, lib.generation()))
                .collect();
            self.globals.retain(|key, _| live.contains(key));
            self.rc_option_globals.retain(|key,_|live.contains(key));
            let namespaces=self.libs.values().map(|lib|Arc::as_ptr(&lib.symbols().nominal_namespace) as usize).collect();
            self.handles.drain_delegates(&namespaces);
        }
    }

    /// Verify a signed WBC hot-update envelope, enforce strict WBC / target /
    /// ABI / pure-interpreter / anti-rollback admission, then install the
    /// payload and commit the security epoch.
    #[cfg(all(feature = "publisher-archives", not(target_arch = "wasm32")))]
    pub fn load_signed_update(
        &mut self,
        envelope: &[u8],
        policy: &crate::hybrid::update::signed::UpdateSigningPolicy<'_>,
        host: crate::hybrid::update::HotUpdateHost,
        store: Option<&dyn crate::hybrid::update::RollbackStore>,
    ) -> Result<LoadSummary, VmModuleError> {
        let verified = crate::hybrid::update::signed::verify_envelope(envelope, policy)
            .map_err(|e| VmModuleError::BadImage(format!("signed update rejected: {e:?}")))?;
        self.load_verified_update(&verified, host, store)
    }

    /// Install an envelope already verified by a [`TrustProvider`]. The caller
    /// must only pass a `VerifiedEnvelope` produced by a trusted provider.
    #[cfg(all(feature = "publisher-archives", not(target_arch = "wasm32")))]
    pub(crate) fn load_verified_update(
        &mut self,
        verified: &crate::hybrid::update::signed::VerifiedEnvelope<'_>,
        host: crate::hybrid::update::HotUpdateHost,
        store: Option<&dyn crate::hybrid::update::RollbackStore>,
    ) -> Result<LoadSummary, VmModuleError> {
        use crate::hybrid::update::{admit_wbc_update,validate_protected_wbc, HotUpdateFacts, RollbackStore};
        let image = Lib2Image::decode(verified.payload).map_err(VmModuleError::Load)?;
        validate_protected_wbc(&image,verified.target,verified.wbc_abi)
            .map_err(|error|VmModuleError::BadImage(format!("signed update rejected: {error}")))?;
        let contract = crate::hybrid::ExecutionContract {
            requested: crate::hybrid::ExecutionMode::Wbc,
            wbc_methods: image.code.methods.len(),
            unresolved_methods: 0,
            skipped_functions: 0,
            native_slab_present: false,
            hot_update_native_allowed: false,
            apple_pure_interpreter_required: host.pure_interpreter_only,
            wbc_complete: true,
        };
        let facts = HotUpdateFacts {
            target: verified.target,
            wbc_abi: verified.wbc_abi,
            security_epoch: verified.security_epoch,
            contract: &contract,
        };
        let installed = match store {
            Some(store) => store
                .load()
                .map_err(|e| VmModuleError::BadImage(format!("E_UPDATE_ROLLBACK: {e}")))?,
            None => 0,
        };
        let admitted = admit_wbc_update(&facts, installed, &host)
            .map_err(|e| VmModuleError::BadImage(format!("signed update rejected: {e}")))?;
        // Preflight the complete load (decode, imports, global init) before
        // advancing the rollback epoch or touching installed image state.
        // Reuse the exact validated decoded signed image instead of decoding
        // the entire payload a second time before preparation.
        let lib=LoadedLib::from_image(image)?;
        if (self.handles.shared_classes.any()||self.handles.owner_frames.iter().any(|f|!f.shared_move_tickets.is_empty())){return Err(VmModuleError::BadImage("E_WBC_SHARED_CLASS: live shared class slots cannot enter reload snapshot".into()));}if self.handles.class_scope.active(){return Err(VmModuleError::BadImage("E_WBC_CLASS_OWNER: active lexical class cannot enter reload snapshot".into()));}
        let handles_before = self.handles.clone();
        let prepared = match self.prepare_load_inner(lib,true,self.natives.clone()) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.handles = handles_before;
                return Err(error);
            }
        };
        if let Some(store) = store {
            if let Err(error) = store.commit(admitted.security_epoch) {
                self.handles = handles_before;
                return Err(VmModuleError::BadImage(format!(
                    "E_UPDATE_ROLLBACK: {error}"
                )));
            }
        }
        self.install_prepared(prepared)
    }

    /// Embed binds names in the candidate's own handle space. No callback
    /// from either generation is callable by an uncommitted hot initializer.
    pub(crate) fn install_embedded(
        &mut self,
        bytes: &[u8],
        preserve_hot: bool,
        bindings: Vec<(MethodHandle, RegisteredNative)>,
    ) -> Result<LoadSummary, VmModuleError> {
        let lib = LoadedLib::decode(bytes)?;
        let mut published = HashMap::new();
        let mut provisional = HashMap::new();
        for (handle, native) in bindings {
            if !lib.image.methods.iter().any(|m| m.handle == handle && m.flags.contains(
                crate::hybrid::image::MethodFlags::NATIVE,
            )) || lib.symbols().native_sig(handle) != Some(&native.sig)
                || published.contains_key(&handle)
            {
                return Err(VmModuleError::BadImage("invalid candidate native binding".into()));
            }
            if preserve_hot {
                provisional.insert(handle, RegisteredNative {
                    sig: native.sig.clone(),
                    call: Box::new(|_, _| Err(VmError::Native(
                        "E_HOT_RELOAD_UNCOMMITTED_HOST_CALL".into(),
                    ))),
                });
            }
            published.insert(handle, native);
        }
        let published = Arc::new(Mutex::new(published));
        let initializers = if preserve_hot { Arc::new(Mutex::new(provisional)) } else { published.clone() };
        if (self.handles.shared_classes.any()||self.handles.owner_frames.iter().any(|f|!f.shared_move_tickets.is_empty())){return Err(VmModuleError::BadImage("E_WBC_SHARED_CLASS: live shared class slots cannot enter reload snapshot".into()));}if self.handles.class_scope.active(){return Err(VmModuleError::BadImage("E_WBC_CLASS_OWNER: active lexical class cannot enter reload snapshot".into()));}
        let handles_before = self.handles.clone();
        let result = self.prepare_load_inner(lib, preserve_hot, initializers)
            .and_then(|prepared| self.install_prepared(prepared));
        if result.is_ok() {
            self.natives = published;
        } else {
            self.handles = handles_before;
        }
        result
    }

    fn prepare_load_inner(
        &mut self,
        mut lib: LoadedLib,
        preserve_hot: bool,
        natives: Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>>,
    ) -> Result<PreparedLoad, VmModuleError> {
        let image_id = lib.image_id();
        if preserve_hot && self.libs.get(&image_id).is_some_and(|old|
            !old.symbols().rc_option_global_slots.is_empty()||!lib.symbols().rc_option_global_slots.is_empty()) {
            return Err(VmModuleError::Run(rc_option_global_error()));
        }
        // Literal handles belong to this root, not yet a retireable image
        // generation. Refuse either hot or cold replacement involving this
        // feature before any initializer, method binding, or epoch commit.
        // A first install through the normal load() entry remains valid.
        let has_literal=|loaded:&LoadedLib| loaded.code().methods.iter()
            .any(|method|method.code.iter().any(|ins|ins.op==super::bytecode::Op::ConstAnyI64));
        if let Some(old)=self.libs.get(&image_id){
            if has_literal(old)||has_literal(&lib){
                return Err(VmModuleError::BadImage("E_WBC_ANY_LITERAL_RELOAD: literal generation retirement unsupported".into()));
            }
        }
        let next_generation=if let Some(old)=self.libs.get(&image_id){
            old.generation().checked_add(1).ok_or_else(||VmModuleError::BadImage("installation generation exhausted".into()))?
        }else{1};
        lib.runtime_generation=lib.image.generation.max(next_generation);
        // Every method-table failure that can be known in advance must be
        // refused before initialization or the durable security epoch commit.
        // The registry is exclusively borrowed for preparation and install.
        let mut method_keys=HashSet::new();let mut executable_keys=HashSet::new();let mut new_keys=0usize;
        for method in &lib.image.methods{
            let key=method.key(ImageId(image_id));
            let first=method_keys.insert(key);
            if method.code.is_some()&&!executable_keys.insert(key){return Err(VmModuleError::BadImage("duplicate executable nominal method key in candidate".into()));}
            if let Some(handle)=self.table.handle_of(&key){
                let entry=self.table.get(handle)?;
                if method.code.is_some()&&entry.imp!=MethodImpl::Unresolved&&entry.generation==u32::MAX{
                    return Err(VmModuleError::BadImage("method generation exhausted".into()));
                }
            }else if first{new_keys+=1;}
        }
        if self.table.len().checked_add(new_keys).is_none_or(|count|count>u32::MAX as usize){return Err(VmModuleError::BadImage("method table capacity exhausted".into()));}
        if preserve_hot {
            if let Some(old) = self.libs.get(&image_id) {
                validate_hot_schema_evolution(old, &lib)?;
            }
        }

        // 外部符号解析：镜像 imports 声明的 MethodKey 必须能在本库方法表或既有槽表中解析；
        // 未知符号拒绝装载。
        for imp in &lib.image.imports {
            let known = self.table.handle_of(&imp.key).is_some()
                || lib.image.methods.iter().any(|m| {
                    m.key(ImageId(image_id)) == imp.key
                });
            if !known {
                return Err(VmModuleError::BadImage(format!(
                    "unresolved native import: owner={}, name_hash={:016x}, sig_hash={:016x}",
                    imp.key.owner.0, imp.key.name_hash, imp.key.signature_hash
                )));
            }
        }

        // 初始化全局槽位（在提交方法表前执行；失败不污染当前代）。
        let generation = lib.generation();
        let storage = Arc::new(Mutex::new(GlobalStorage::from_entries(lib.globals())));
        let rc_option_globals=(!lib.symbols().rc_option_global_slots.is_empty()).then(||
            Rc::new(RefCell::new(super::rc_option_global::RootStorage::new(
                lib.symbols().nominal_namespace.clone(),&lib.symbols().rc_option_global_slots))));
        // Stage draws until admission, migration and method binding all succeed.
        let mut random = self.random;
        if let Some(init) = lib.global_init() {
            let symbols = lib.symbols().clone();
            let mut host = HybridHost::new_with_globals(
                &mut self.handles,
                Some(natives),
                Some(&symbols),
                Some(Arc::clone(&storage)),
                random,
            )
            .with_lib(&lib)
            .with_rc_option_globals(rc_option_globals.clone())
            .with_host_args(self.host_args.clone())
            .with_net(Some(self.net.clone()));
            lib.call_method_concrete(init, &[], &mut host)?;
            random = host.random;
        }
        if rc_option_globals.as_ref().is_some_and(|s|s.try_borrow_mut().map_or(true,|mut s|!s.seal())){
            return Err(VmModuleError::Run(rc_option_global_error()));
        }
        // Capture only the verified pure initializer's initial reference
        // contents, before any ordinary caller or hot-state migration.
        {
            let mut guard=storage.lock().map_err(|_|VmModuleError::Run(VmError::Native("hybrid registry: global storage lock poisoned".into())))?;
            guard.static_byte_globals=worker_byte_globals::Snapshot::capture(&lib,&guard,&self.handles);
        }
        if preserve_hot {
            if let Some(old) = self.libs.get(&image_id).cloned() {
                let old_gen = old.generation();
                if let Some(old_storage) = self.globals.get(&(image_id, old_gen)).cloned() {
                    let old_guard = old_storage.lock().map_err(|_| {
                        VmModuleError::Run(VmError::Native(
                            "hybrid registry: old global storage lock poisoned".into(),
                        ))
                    })?;
                    let mut new_guard = storage.lock().map_err(|_| {
                        VmModuleError::Run(VmError::Native(
                            "hybrid registry: new global storage lock poisoned".into(),
                        ))
                    })?;
                    new_guard.copy_hot_from(&mut self.handles, &old_guard, &old, &lib)?;
                }
            }
        }
        Ok(PreparedLoad {
            lib,
            generation,
            storage,
            rc_option_globals,
            random,
        })
    }

    fn install_prepared(&mut self, prepared: PreparedLoad) -> Result<LoadSummary, VmModuleError> {
        let PreparedLoad {
            lib,
            generation,
            storage,
            rc_option_globals,
            random,
        } = prepared;
        let image_id = lib.image_id();
        let mut rebound = 0usize;
        let mut snapshots: Vec<(MethodHandle, crate::hybrid::abi::MethodEntry)> = Vec::new();
        let bind_result = (|| -> Result<(), VmModuleError> {
            for m in &lib.image.methods {
                let key = MethodKey::new(
                    ImageId(image_id),
                    m.owner,
                    &m.name,
                    &m.abi,
                );
                let handle = self.table.declare(key);
                let Some(code) = m.code else { continue };
                let imp = MethodImpl::Interpreted {
                    unit: code.unit,
                    method: code.method,
                };
                let entry = self.table.get(handle)?;
                snapshots.push((handle, entry));
                if entry.imp == MethodImpl::Unresolved {
                    self.table.bind(handle, imp)?;
                } else {
                    let next_generation = entry.generation.checked_add(1).ok_or_else(||VmModuleError::BadImage("method generation exhausted".into()))?;
                    self.table.rebind(handle, next_generation, imp)?;
                    rebound += 1;
                }
            }
            Ok(())
        })();
        if let Err(err) = bind_result {
            // 回滚：已改绑的槽位恢复旧代实现与代际；旧代库不归档、句柄表不动。
            for (handle, entry) in snapshots {
                self.table.restore(handle, entry);
            }
            return Err(err);
        }

        // 归档被替换的旧代库。在途帧退出前保留；句柄表不清空，旧句柄继续有效。
        if let Some(old) = self.libs.remove(&image_id) {
            self.archived.push(old);
        }
        // A dropped export must never dispatch a reused ordinal in the replacement.
        self.exports.retain(|_, (owner, _, _)| *owner != image_id);
        for e in &lib.image.exports {
            self.exports.insert(
                e.name.clone(),
                (image_id, MethodHandle(e.handle), e.kind),
            );
        }
        let export_names = lib.export_names();
        let method_count = lib.image.methods.len();
        self.globals.insert((image_id, generation), storage);
        if let Some(storage)=rc_option_globals{self.rc_option_globals.insert((image_id,generation),storage);}
        self.libs.insert(image_id, lib);
        self.random = random;
        Ok(LoadSummary {
            image_id,
            generation,
            exports: export_names,
            method_count,
            rebound,
        })
    }

    /// 冷加载一个库：首次加载 `bind`，替换时按代际 `rebind` 但重置 hot 全局。
    pub fn load_cold(&mut self, bytes: &[u8]) -> Result<LoadSummary, VmModuleError> {
        self.load_unsigned(bytes,false)
    }

    /// 加载或重新加载一个库并保留兼容的 hot 全局。首次加载 `bind`，后续同槽 `rebind`（代际严格递增）。
    pub fn load(&mut self, bytes: &[u8]) -> Result<LoadSummary, VmModuleError> {
        self.load_unsigned(bytes,true)
    }

    fn load_unsigned(&mut self,bytes:&[u8],preserve_hot:bool)->Result<LoadSummary,VmModuleError>{
        let lib=LoadedLib::decode(bytes)?;
        if (self.handles.shared_classes.any()||self.handles.owner_frames.iter().any(|f|!f.shared_move_tickets.is_empty())){return Err(VmModuleError::BadImage("E_WBC_SHARED_CLASS: live shared class slots cannot enter reload snapshot".into()));}if self.handles.class_scope.active(){return Err(VmModuleError::BadImage("E_WBC_CLASS_OWNER: active lexical class cannot enter reload snapshot".into()));}
        let handles_before=self.handles.clone();
        let result=self.prepare_load_inner(lib,preserve_hot,self.natives.clone())
            .and_then(|prepared|self.install_prepared(prepared));
        if result.is_err(){self.handles=handles_before;}
        result
    }

    fn resolve_lib(&self, image_id: u32) -> Option<&LoadedLib> {
        self.libs
            .get(&image_id)
            .or_else(|| self.archived.iter().find(|l| l.image_id() == image_id))
    }

    /// 按导出名分发到当前代库执行。
    pub fn call_export(
        &mut self,
        name: &str,
        args: &[BcValue],
    ) -> Result<BcValue, VmModuleError> {
        let (image_id, handle, kind) = self
            .exports
            .get(name)
            .copied()
            .ok_or_else(|| VmModuleError::ExportNotFound(name.to_string()))?;
        if kind == ExportKind::Type {
            return Err(VmModuleError::ExportNotMethod(name.to_string()));
        }
        self.call_method_handle(image_id, handle, args)
    }

    /// 按方法句柄经槽表分发：先当前代库，再归档旧代库（在途帧兼容）。
    pub fn call_method_handle(
        &mut self,
        image_id: u32,
        handle: MethodHandle,
        args: &[BcValue],
    ) -> Result<BcValue, VmModuleError> {
        let lib = self
            .resolve_lib(image_id)
            .cloned()
            .ok_or_else(|| VmModuleError::ExportNotFound(format!("image {image_id}")))?;
        if !lib.symbols().rc_option_global_slots.is_empty()
            && !super::rc_option_global::exported_scalar(&lib.image,handle) {
            return Err(VmModuleError::Run(rc_option_global_error()));
        }
        if lib
            .image
            .method_by_handle(handle)
            .is_some_and(|m| m.flags.contains(crate::hybrid::image::MethodFlags::SOURCE_ONLY))
        {
            return Err(VmModuleError::SourceOnlyMethod(handle));
        }
        if lib.image.method_by_handle(handle).is_some_and(|m|m.has_private_class_owner_abi()||m.has_delegate_abi()||m.has_scoped_callable_abi()||m.has_private_wide_pod_abi()||m.has_private_nominal_bound()||m.has_nested_sum_abi()||m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK)){return Err(VmModuleError::BadImage("E_DELEGATE_ABI: host cannot invoke internal delegate signature".into()));}
        let native_usable = self.native_usable(&lib, handle);
        let dispatch = lib
            .fallback_table()
            .resolve(handle, native_usable)
            .ok_or_else(|| VmModuleError::BadImage(format!(
                "method {} has neither native entry nor WBC fallback",
                handle.0
            )))?;
        if let ResolvedDispatch::Native(_) = dispatch {
            let sig = lib
                .symbols()
                .native_sig(handle)
                .ok_or_else(|| VmModuleError::UnboundMethod(handle))?
                .clone();
            if args.len() != sig.params.len() {
                return Err(VmModuleError::ArgCountMismatch {
                    expected: sig.params.len(),
                    found: args.len(),
                });
            }
            for (arg, expected) in args.iter().zip(sig.params.iter()) {
                if bc_reg_type(*arg) != *expected {
                    return Err(VmModuleError::TypeFault {
                        expected: *expected,
                        found: bc_reg_type(*arg),
                    });
                }
            }
            self.enter_frame();
            let call_result = {
                let mut natives = self.natives.lock().map_err(|_| {
                    VmModuleError::Run(VmError::Native(
                        "hybrid registry: native registry lock poisoned".into(),
                    ))
                })?;
                match natives.get_mut(&handle) {
                    Some(native) => (native.call)(args, &mut self.handles),
                    None => Err(VmError::Native(format!(
                        "hybrid registry: native slot {} missing",
                        handle.0
                    ))),
                }
            };
            self.exit_frame();
            return call_result.map_err(VmModuleError::Run);
        }
        let symbols = lib.symbols().clone();
        let global_key = (image_id, lib.generation());
        self.enter_frame();
        let result = {
            let storage = self.globals.get(&global_key).cloned();
            let mut host = HybridHost::new_with_globals(
                &mut self.handles,
                Some(self.natives.clone()),
                Some(&symbols),
                storage,
                self.random,
            )
            .with_lib(&lib)
            .with_rc_option_globals(self.rc_option_globals.get(&global_key).cloned())
            .with_reload_slot(Some(self.reload_slot.clone()))
            .with_host_args(self.host_args.clone())
            .with_net(Some(self.net.clone()));
            let result = lib.call_method_concrete(handle, args, &mut host);
            self.random = host.random;
            result
        };
        self.exit_frame();
        result
    }

    /// 按方法句柄全局分发：当前代库优先，归档旧代库兜底（在途帧兼容）。
    pub fn call_method_global(
        &mut self,
        handle: MethodHandle,
        args: &[BcValue],
    ) -> Result<BcValue, VmModuleError> {
        let current = self
            .libs
            .values()
            .find(|l| l.image.method_by_handle(handle).is_some())
            .map(|l| l.image_id());
        let image_id = current.or_else(|| {
            self.archived
                .iter()
                .find(|l| l.image.method_by_handle(handle).is_some())
                .map(|l| l.image_id())
        });
        let image_id = image_id.ok_or(VmModuleError::UnboundMethod(handle))?;
        self.call_method_handle(image_id, handle, args)
    }

    /// 已归档的旧代库数量（供诊断/代际清理）。
    pub fn archived_count(&self) -> usize {
        self.archived.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hybrid::bytecode::{Instruction, MethodCode, Op};

    #[test]
    fn local_rc_list_exact_scope_and_failure_retirement(){
        use crate::hybrid::{build::build_lib2_project,bytecode::*};
        let source=include_str!("../../../../tests/WbcLocalRcList.test.wang");
        let checked=crate::driver::build_sources("List.test.wang",&[("List.test.wang".into(),source.into())]).unwrap();
        let (image,bytes,report)=build_lib2_project(checked,"local-rc-list").unwrap();
        assert_eq!(report.skipped_functions,0,"{report:?}");
        assert!(report.aot_only.is_empty()&&report.lowered.iter().any(|k|k.ends_with("::owned"))&&report.lowered.iter().any(|k|k.ends_with("::ExactLocalRcListRetiresWithoutKillingIndependentGetAlias")),"{report:?}");
        let plan=super::super::local_rc_list::plan(&image.image,image.program.as_ref(),&image.code).unwrap();
        assert_eq!(plan.sites.len(),1);assert!(plan.marker.is_some());
        let (&(method,pc),&nominal)=plan.sites.iter().next().unwrap();
        let loaded=LoadedLib::decode(&bytes).unwrap();
        // Removing section43 and rehashing all retained bytes cannot erase
        // the independently recomputed marker obligation.
        {use sha2::{Digest,Sha256};let body=&bytes[..bytes.len()-32];let tag_len=u32::from_le_bytes(body[12..16].try_into().unwrap()) as usize;let mut at=16+tag_len;let mut missing=body[..at].to_vec();let mut found=false;
        while at<body.len(){let end=at+37+u32::from_le_bytes(body[at+1..at+5].try_into().unwrap()) as usize;if body[at]==43{assert!(!found);found=true;}else{missing.extend_from_slice(&body[at..end]);}at=end;}
        assert!(found);let digest=Sha256::digest(&missing);missing.extend_from_slice(&digest);let err=Lib2Image::decode(&missing).unwrap_err();assert!(format!("{err:?}").contains("E_WBC_LOCAL_RC_LIST"));}
        // A public custom host may override its hooks, but raw bytecode may
        // not start any entry (including earlier observable frame effects).
        struct RawHost{entered:usize}
        impl VmHost for RawHost{
            fn enter_owner_frame(&mut self,_:bool){self.entered+=1;}
            fn new_local_rc_list(&mut self,_:usize,_:usize,_:TypeHandle)->Result<u64,VmError>{Ok(123)}
            fn call_native(&mut self,_:MethodHandle,_:&[BcValue])->Result<BcValue,VmError>{panic!("unexpected raw effect")}
            fn new_object(&mut self,_:TypeHandle)->Result<u64,VmError>{panic!("unexpected raw allocation")}
            fn get_field(&mut self,_:u64,_:FieldHandle)->Result<BcValue,VmError>{panic!("unexpected raw field read")}
            fn set_field(&mut self,_:u64,_:FieldHandle,_:BcValue)->Result<(),VmError>{panic!("unexpected raw field write")}
        }
        let mut raw_host=RawHost{entered:0};let ctx=VerifyContext{natives:&loaded.symbols().natives,fields:&loaded.symbols().fields};
        let error=super::super::bytecode::run(&image.code,method,&[],&mut raw_host,&ctx).unwrap_err();assert!(format!("{error:?}").contains("E_WBC_LOCAL_RC_LIST"));assert_eq!(raw_host.entered,0);
        let mut registry=HybridRegistry::new();let install=registry.load(&bytes).unwrap();
        let test=loaded.image().methods.iter().find(|m|m.name=="ExactLocalRcListRetiresWithoutKillingIndependentGetAlias").unwrap().handle;
        assert!(registry.call_method_handle(install.image_id,test,&[]).is_ok());
        // Same generated ordinary builtin replacement must not bypass the
        // exact independent marker proof, and release omission cannot pass.
        let mut forged=image.clone();let body=&mut forged.code.methods[method];
        let len=body.code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_LOCAL_RC_LIST_LEN).unwrap();len.imm=BUILTIN_COLLECTION_LEN;
        assert!(super::super::local_rc_list::plan(&forged.image,forged.program.as_ref(),&forged.code).is_err());
        let mut forged=image.clone();let release=forged.code.methods[method].code.iter_mut().find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_LOCAL_RC_LIST_RELEASE).unwrap();
        *release=Instruction::new(Op::Nop,0,0,0,0);
        assert!(super::super::local_rc_list::plan(&forged.image,forged.program.as_ref(),&forged.code).is_err());
        // Concrete host negative controls: live exact owner, foreign image
        // nominal, ordinary raw List, stale handle, index failure and unwind.
        let foreign=LoadedLib::decode(&bytes).unwrap();let mut table=HostHandleTable::new();
        let foreign_object=HybridHost::new(&mut table,None,Some(foreign.symbols())).new_object(nominal).unwrap();
        let foreign_value=HostValue::rc(table.resolve(foreign_object).unwrap().clone());let foreign_rc=table.insert_pinned(foreign_value,TypeHandle(0));
        let object=HybridHost::new(&mut table,None,Some(loaded.symbols())).new_object(nominal).unwrap();
        let root=HostValue::rc(table.resolve(object).unwrap().clone());
        let HostValue::Rc(owner)=&root else{panic!()};let watch=Rc::downgrade(owner);
        let root_handle=table.insert_pinned(root,TypeHandle(0));
        let raw=table.insert_pinned(HostValue::list(Vec::new()),TypeHandle(0));
        // Public raw host construction cannot mint archive site authority.
        {let mut host=HybridHost::new(&mut table,None,Some(loaded.symbols()));host.enter_owner_frame(false);
        assert!(host.new_local_rc_list(method,pc,nominal).is_err());host.leave_owner_frame(&Ok(BcValue::I64(0)));}
        // Even the concrete pinned host cannot admit the marker in a worker.
        {let mut host=HybridHost::new(&mut table,None,Some(loaded.symbols())).with_lib(&loaded).with_worker_globals(false);host.enter_owner_frame(false);
        assert!(host.new_local_rc_list(method,pc,nominal).is_err());assert!(host.validate_local_rc_list_entry(method).is_err());host.leave_owner_frame(&Ok(BcValue::I64(0)));}
        let mut host=HybridHost::new(&mut table,None,Some(loaded.symbols())).with_lib(&loaded);
        host.enter_owner_frame(false);
        assert!(host.new_local_rc_list(method,pc+1,nominal).is_err());
        let list=host.new_local_rc_list(method,pc,nominal).unwrap();let value=BcValue::Ref(list);let root=BcValue::Ref(root_handle);
        assert!(host.handles.resolve(list).is_none());assert!(host.handles.resolve_mut(list).is_none());assert!(host.handles.take(list).is_none());assert!(!host.handles.remove(list));
        assert!(host.call_builtin(BUILTIN_LOCAL_RC_LIST_PUSH,&[BcValue::Ref(raw),root]).is_err());
        assert!(host.call_builtin(BUILTIN_LOCAL_RC_LIST_PUSH,&[value,BcValue::Ref(foreign_rc)]).is_err());
        assert_eq!(watch.strong_count(),1);
        host.call_builtin(BUILTIN_LOCAL_RC_LIST_PUSH,&[value,root]).unwrap();assert_eq!(watch.strong_count(),2);
        assert!(host.call_builtin(BUILTIN_COLLECTION_LEN,&[value]).is_err());
        assert!(host.reject_local_narrow_array_boundary(&[value]).is_err());
        assert!(host.call_builtin(BUILTIN_LOCAL_RC_LIST_SET,&[value,BcValue::I32(1),root]).is_err());
        assert!(host.call_builtin(BUILTIN_LOCAL_RC_LIST_SET,&[value,BcValue::I32(0),BcValue::Ref(foreign_rc)]).is_err());
        assert_eq!(watch.strong_count(),2);
        let got=host.call_builtin(BUILTIN_LOCAL_RC_LIST_GET,&[value,BcValue::I32(0)]).unwrap();assert_eq!(watch.strong_count(),3);
        host.call_builtin(BUILTIN_LOCAL_RC_LIST_CLEAR,&[value]).unwrap();assert_eq!(watch.strong_count(),2);
        host.call_builtin(BUILTIN_LOCAL_RC_LIST_PUSH,&[value,got]).unwrap();assert_eq!(watch.strong_count(),3);
        host.leave_owner_frame(&Err(VmError::Native("synthetic failure".into())));
        assert!(host.handles.resolve(list).is_none()&&host.handles.local_rc_lists.is_empty());
        assert_eq!(watch.strong_count(),1);
        host.enter_owner_frame(false);assert!(host.call_builtin(BUILTIN_LOCAL_RC_LIST_GET,&[value,BcValue::I32(0)]).is_err());
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
    }

    #[test]
    fn local_rc_list_source_escape_is_not_silently_admitted(){
        let source=r#"class Node{n:int32;} fn escaped()->List<Rc<Node>>{const x:List<Rc<Node>> = List.New();return x;} fn main(){AssertEq(escaped().Len(),0);}"#;
        let checked=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (image,_,report)=crate::hybrid::build::build_lib2_project(checked,"local-rc-list-escape").unwrap();
        assert!(report.aot_only.iter().any(|f|f.key=="m0::escaped"&&f.reason=="not a scalar register graph")&&!report.lowered.iter().any(|k|k=="m0::escaped"),"{report:?}");
        assert!(image.image.methods.iter().filter(|m|m.name=="escaped").all(|m|m.code.is_none()));
    }

    #[test]
    fn marked_class_borrow_host_ingress_refuses_foreign_nominal_before_effects(){
        use crate::driver::build_sources;
        use crate::hybrid::build::build_lib2_project;
        let source=r#"
class Child { value:int32; }
class Holder { child:Option<Rc<Child>>; }
class Other { child:Option<Rc<Child>>; }
var trace:int64=0;
pub fn Read(h:Holder)->int32{trace+=1;return 7;}
pub fn Trace()->int64{return trace;}
pub fn MakeRoot()->Rc<Child>{return Rc.New(new Child{value:7});}
pub fn MakeWeak(root:Rc<Child>)->Weak<Child>{return root.Downgrade();}
pub fn Scope(w:Weak<Child>)->int32{const h=new Holder{child:w.Upgrade()};return Read(h);}
fn main(){}
"#;
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,bytes,report)=build_lib2_project(checked,"marked-class-borrow-ingress").unwrap();
        assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{report:?}");
        let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
        let lib=registry.record_library().unwrap();
        let symbols=lib.symbols().clone();
        let foreign=LoadedLib::decode(&bytes).unwrap();
        let owner=lib.image().types.iter().find(|t|t.name=="Holder").unwrap().id;
        let other=lib.image().types.iter().find(|t|t.name=="Other").unwrap().id;
        let method=lib.image().methods.iter().find(|m|m.name=="Read").unwrap().code.unwrap().method;
        assert_eq!(symbols.class_owner.as_ref().unwrap().borrows.get(&(method,0)),Some(&owner.0));
        let find=|r:&HybridRegistry,suffix:&str|r.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();
        let read=find(&registry,".Read");let trace=find(&registry,".Trace");
        let make=find(&registry,".MakeRoot");let weak=find(&registry,".MakeWeak");let scope=find(&registry,".Scope");
        let root=registry.call_export(&make,&[]).unwrap();let weak=registry.call_export(&weak,&[root]).unwrap();
        assert_eq!(registry.call_export(&scope,&[weak]).unwrap(),BcValue::I32(7));
        let (good,wrong,stale)={
            let mut host=HybridHost::new(registry.handles_mut(),None,Some(&symbols));
            (host.new_object(owner).unwrap(),host.new_object(other).unwrap(),host.new_object(owner).unwrap())
        };
        assert!(registry.release_handle(stale));
        let foreign_raw=HybridHost::new(registry.handles_mut(),None,Some(foreign.symbols())).new_object(owner).unwrap();
        // Foreign allocation may reuse the stale slot with a new generation;
        // never assert that distinct tables' numeric handles are unique.
        assert_ne!(foreign_raw,stale);
        assert_eq!(registry.call_export(&read,&[BcValue::Ref(good)]).unwrap(),BcValue::I32(7));
        // Ordinary aliases rehydrated through the public host boundary may
        // carry erased slot type 0; the immutable object tag still proves it.
        let same=registry.resolve_handle(good).unwrap();let alias=registry.register_handle(same);
        assert_eq!(registry.handles.type_of(alias),Some(TypeHandle(0)));
        assert_eq!(registry.call_export(&read,&[BcValue::Ref(alias)]).unwrap(),BcValue::I32(7));
        // A mere matching source name and nominal slot number do not mint
        // the immutable WBC object identity.
        let unmarked=registry.handles_mut().insert(HostValue::obj(Obj{key:"Holder".into(),name:"Holder".into(),fields:Vec::new()}),owner);
        assert_eq!(registry.call_export(&trace,&[]).unwrap(),BcValue::I64(3));
        let mut observed=Vec::new();
        for (label,arg) in [("wrong nominal",wrong),("null",0),("stale",stale),("foreign image",foreign_raw),("untagged lookalike",unmarked)]{
            let before=registry.call_export(&trace,&[]).unwrap();
            let result=registry.call_export(&read,&[BcValue::Ref(arg)]);
            let after=registry.call_export(&trace,&[]).unwrap();
            if result.is_ok()||before!=after{observed.push((label,result,before,after));}
        }
        assert!(observed.is_empty(),"invalid marked formal ran effects: {observed:?}");
        assert_eq!(registry.call_export(&trace,&[]).unwrap(),BcValue::I64(3));
        // A generic public host can omit validation hooks, even if it
        // forwards other operations to a concrete host. Refuse the image
        // before entering the body, including an unguarded caller.
        struct DefaultHost{entered:usize}
        impl VmHost for DefaultHost{
            fn enter_owner_frame(&mut self,_:bool){self.entered+=1;}
            fn call_native(&mut self,_:MethodHandle,_:&[BcValue])->Result<BcValue,VmError>{panic!("unexpected native")}
            fn new_object(&mut self,_:TypeHandle)->Result<u64,VmError>{panic!("unexpected allocation")}
            fn get_field(&mut self,_:u64,_:FieldHandle)->Result<BcValue,VmError>{panic!("unexpected field read")}
            fn set_field(&mut self,_:u64,_:FieldHandle,_:BcValue)->Result<(),VmError>{panic!("unexpected field write")}
        }
        let image=LoadedLib::decode(&bytes).unwrap();let mut host=DefaultHost{entered:0};
        for (name,args) in [(&read,vec![BcValue::Ref(0)]),(&scope,vec![weak])]{
            let error=image.call_export(name,&args,&mut host).unwrap_err();
            assert!(format!("{error:?}").contains("E_WBC_CLASS_OWNER"));assert_eq!(host.entered,0);
        }
        let source="pub fn Probe()->int32{return 42;}fn main(){}";
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,bytes,_)=build_lib2_project(checked,"marked-class-ordinary-custom").unwrap();
        let image=LoadedLib::decode(&bytes).unwrap();let probe=image.export_names().into_iter().find(|n|n.ends_with(".Probe")).unwrap();
        assert_eq!(image.call_export(&probe,&[],&mut host).unwrap(),BcValue::I32(42));assert_eq!(host.entered,1);
    }

    #[test]
    fn wide_task_outcome_host_rejects_other_kind_result_and_inactive_payload() {
        use crate::hybrid::bytecode::{BUILTIN_TASK_WIDE_TAG, BUILTIN_TASK_WIDE_READ_I64, BUILTIN_TASK_WIDE_READ_U64, BUILTIN_TASK_WIDE_READ_F64};
        use crate::ir::{WideTaskKind, WideTaskOutcome, WideTaskState};
        let mut handles = HostHandleTable::new();
        let mut host = HybridHost::new(&mut handles, None, None);
        let ready = host.make_wide_task_outcome(WideTaskOutcome::ready(WideTaskKind::UInt64, u64::MAX)).unwrap();
        let cancelled = host.make_wide_task_outcome(WideTaskOutcome::terminal(WideTaskKind::UInt64, WideTaskState::Cancelled).unwrap()).unwrap();
        let good = i64::from(WideTaskKind::UInt64.code()) * 4 + 1;
        assert_eq!(host.call_builtin(BUILTIN_TASK_WIDE_TAG, &[ready, BcValue::I64(good)]).unwrap(), BcValue::I64(1));
        assert_eq!(host.call_builtin(BUILTIN_TASK_WIDE_READ_U64, &[ready]).unwrap(), BcValue::I64(-1));
        assert!(host.call_builtin(BUILTIN_TASK_WIDE_READ_I64, &[ready]).is_err());
        assert!(host.call_builtin(BUILTIN_TASK_WIDE_READ_F64, &[ready]).is_err());
        assert!(host.call_builtin(BUILTIN_TASK_WIDE_READ_U64, &[cancelled]).is_err());
        for selector in [0, 4, 5, 255, 256, -1] {
            assert!(host.call_builtin(BUILTIN_TASK_WIDE_TAG, &[ready, BcValue::I64(selector)]).is_err());
        }
        let ordinary_result = host.inline_sum_make(InlineSum::Result(SumPayload::Unsigned(SumWidth::W64), SumPayload::Signed(SumWidth::W32)).code(), 0, Some(BcValue::I64(-1))).unwrap();
        assert!(host.call_builtin(BUILTIN_TASK_WIDE_READ_U64, &[ordinary_result]).is_err());
        assert!(host.call_builtin(BUILTIN_TASK_WIDE_TAG, &[ordinary_result, BcValue::I64(good)]).is_err());
    }

    #[test]
    fn private_wide_boundary_rejects_unsealed_and_foreign_namespace_actual_call() {
        let source="struct Wide { a:int32; b:int32; c:int32; d:int32; e:int32; } fn ignore(value:Wide)->int32{return 9;} fn main(){}";
        let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,bytes,_)=crate::hybrid::build::build_lib2_project(project,"private-wide-unsealed").unwrap();
        let first=LoadedLib::from_image(Lib2Image::decode(&bytes).unwrap()).unwrap();
        let second=LoadedLib::from_image(Lib2Image::decode(&bytes).unwrap()).unwrap();
        let nominal=first.image().types.iter().find(|t|t.name=="Wide").unwrap().id;
        let method=first.image().methods.iter().find(|m|m.name=="ignore").unwrap().code.unwrap().method as usize;
        let field=|name:&str|*first.symbols().field_names.iter().find(|(_, (owner,n))|*owner==nominal&&n==name).unwrap().0;
        let mut table=HostHandleTable::new();
        let sealed;
        {
            let mut host=HybridHost::new(&mut table,None,Some(first.symbols())).with_lib(&first);
            sealed=host.new_object(nominal).unwrap();
            let err=format!("{:?}",crate::hybrid::bytecode::run(&first.code,method,&[BcValue::Ref(sealed)],&mut host,&first.symbols().verify_context()).unwrap_err());
            assert!(err.contains("unsealed"),"{err}");
            for name in ["a","b","c","d","e"]{host.set_field(sealed,field(name),BcValue::I32(1)).unwrap();}
            assert_eq!(crate::hybrid::bytecode::run(&first.code,method,&[BcValue::Ref(sealed)],&mut host,&first.symbols().verify_context()).unwrap(),BcValue::I32(9));
        }
        {
            let mut host=HybridHost::new(&mut table,None,Some(second.symbols())).with_lib(&second);
            let err=format!("{:?}",crate::hybrid::bytecode::run(&second.code,method,&[BcValue::Ref(sealed)],&mut host,&second.symbols().verify_context()).unwrap_err());
            assert!(err.contains("stale namespace"),"{err}");
        }
        assert_eq!(table.live(),1,"only explicit caller-owned record remains; all boundary copies released");
        assert!(table.remove(sealed));
        assert_eq!(table.live(),0);
    }

    #[test]
    fn wide_local_record_rejects_unsealed_wrong_nominal_and_mutated_image() {
        use crate::hybrid::image::{ExportEntry, ExportKind, ImageError};
        let source = "struct First { a:int32; b:int32; c:int32; d:int32; e:int32; } struct Second { a:int32; b:int32; c:int32; d:int32; e:int32; } fn main() {}";
        let project = crate::driver::build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
        let (lib, _, _) = crate::hybrid::build::build_lib2_project(project, "wide-negative").unwrap();
        let first = lib.image.types.iter().find(|ty| ty.name == "First").unwrap().id;
        let second = lib.image.types.iter().find(|ty| ty.name == "Second").unwrap().id;
        let symbols = LoadedSymbols::from_image(&lib.image);
        let field = |owner, name: &str| *symbols.field_names.iter().find(|(_, (type_id, field_name))| *type_id == owner && field_name == name).unwrap().0;
        let a = field(first, "a");
        let foreign = field(second, "a");
        let mut handles = HostHandleTable::new();
        let mut host = HybridHost::new(&mut handles, None, Some(&symbols));
        let object = host.new_object(first).unwrap();
        assert!(host.get_field(object, a).is_err());
        assert!(host.set_field(object, foreign, BcValue::I32(6)).is_err());
        assert!(host.set_field(object, a, BcValue::F64(1.0)).is_err());
        host.set_field(object, a, BcValue::I32(-11)).unwrap();
        assert!(host.set_field(object, a, BcValue::I32(7)).is_err());
        assert!(host.get_field(object, a).is_err());
        for name in ["b", "c", "d", "e"] {
            host.set_field(object, field(first, name), BcValue::I32(2)).unwrap();
        }
        assert_eq!(host.get_field(object, a).unwrap(), BcValue::I32(-11));
        assert!(host.get_field(object, foreign).is_err());
        assert!(host.set_field(object, a, BcValue::I32(9)).is_err());
        let mut forged = lib.image.clone();
        forged.exports.push(ExportEntry { name: "bad-wide-export".into(), kind: ExportKind::Type, handle: first.0 });
        assert_eq!(forged.validate(), Err(ImageError::WideLocalRecordBoundary(first.0)));
        let mut forged = lib.image.clone();
        let method = forged.methods.first_mut().unwrap();
        let handle = method.handle.0;
        method.ret = TypeRef::Ref(first);
        assert_eq!(forged.validate(), Err(ImageError::WideLocalRecordBoundary(handle)));
    }

    #[test]
    fn aligned_wide_record_rejects_padding_half_pair_and_wrong_nominal() {
        use crate::hybrid::image::ImageError;
        let source = "struct First { head:int32; signed:int64; tail:uint64; } struct Second { head:int32; signed:int64; tail:uint64; } fn main() {}";
        let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (lib,_,_)=crate::hybrid::build::build_lib2_project(project,"wide-aligned-negative").unwrap();
        let first=lib.image.types.iter().find(|t|t.name=="First").unwrap();
        let other=lib.image.types.iter().find(|t|t.name=="Second").unwrap().id;
        let shape=first.wide_local_mask().unwrap();
        assert_eq!((shape.words,shape.required,shape.pairs),(6,0b111101,0b010100));
        let mut local=crate::value::WideLocalRecord::new(shape).unwrap();
        assert!(local.set(1,&[9]).is_none()); // padding
        assert!(local.set(2,&[1]).is_none()); // partial pair
        assert!(local.set(3,&[1]).is_none()); // second half
        assert!(local.set(0,&[1,2]).is_none()); // scalar + hole
        local.set(0,&[7]).unwrap();
        local.set(2,&[0,0x80000000]).unwrap();
        assert!(!local.complete());
        assert!(local.get(2,2).is_none());
        local.set(4,&[0xffffffff,0xffffffff]).unwrap();
        assert!(local.complete());
        assert_eq!(local.get(2,2),Some(1u64<<63));
        assert_eq!(local.get(4,2),Some(u64::MAX));
        assert!(local.get(1,1).is_none());
        assert!(local.get(2,1).is_none());
        assert!(local.get(3,1).is_none());
        assert!(local.set(2,&[9,9]).is_none());

        let mut forged=lib.image.clone();
        let t=forged.types.iter_mut().find(|t|t.id==first.id).unwrap();
        t.fields[1].offset=4; // misaligned half intersects padding
        t.layout_hash=crate::hybrid::image::layout_hash(&t.name,t.kind,&t.layout,&t.fields);
        assert_eq!(forged.validate(),Err(ImageError::WideLocalRecordBoundary(first.id.0)));
        let mut forged=lib.image.clone();
        let t=forged.types.iter_mut().find(|t|t.id==first.id).unwrap();
        t.fields[1].size=4;
        t.layout_hash=crate::hybrid::image::layout_hash(&t.name,t.kind,&t.layout,&t.fields);
        assert_eq!(forged.validate(),Err(ImageError::WideLocalRecordBoundary(first.id.0)));
        let mut forged=lib.image.clone();
        let t=forged.types.iter_mut().find(|t|t.id==first.id).unwrap();
        t.layout.align_bytes=4;
        t.layout_hash=crate::hybrid::image::layout_hash(&t.name,t.kind,&t.layout,&t.fields);
        assert_eq!(forged.validate(),Err(ImageError::WideLocalRecordBoundary(first.id.0)));

        let symbols=LoadedSymbols::from_image(&lib.image);
        let field=|owner,name:&str| *symbols.field_names.iter().find(|(_, (ty,n))|*ty==owner&&n==name).unwrap().0;
        let mut handles=HostHandleTable::new();
        let mut host=HybridHost::new(&mut handles,None,Some(&symbols));
        let obj=host.new_object(first.id).unwrap();
        assert!(host.set_field(obj,field(other,"signed"),BcValue::I64(7)).is_err());
        assert!(host.set_field(obj,field(first.id,"signed"),BcValue::I32(7)).is_err());
        host.set_field(obj,field(first.id,"head"),BcValue::I32(7)).unwrap();
        host.set_field(obj,field(first.id,"signed"),BcValue::I64(i64::MIN)).unwrap();
        assert!(host.get_field(obj,field(first.id,"signed")).is_err());
        host.set_field(obj,field(first.id,"tail"),BcValue::I64(-1)).unwrap();
        assert_eq!(host.get_field(obj,field(first.id,"signed")).unwrap(),BcValue::I64(i64::MIN));
        assert_eq!(host.get_field(obj,field(first.id,"tail")).unwrap(),BcValue::I64(-1));
        assert!(host.get_field(obj,field(other,"signed")).is_err());
    }

    #[test]
    fn scoped_callable_private_frame_limit_and_stale_handles(){
        use crate::ir::scoped_callable::ScopedCallableSig;
        let source="pub fn Probe(seed:int64)->int64{const c:closure() -> int64=()=>seed;return c();}fn main(){}";
        let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,bytes,_)=crate::hybrid::build::build_lib2_project(project,"scoped-callable-frame").unwrap();
        let lib=LoadedLib::from_image(Lib2Image::decode(&bytes).unwrap()).unwrap();
        let handle=lib.image().methods.iter().find(|m|m.flags.contains(crate::hybrid::image::MethodFlags::SCOPED_CALLABLE_THUNK)).unwrap().handle;
        let sig=ScopedCallableSig::from_return(&crate::types::Type::Int(crate::types::IntTy::I64)).unwrap();
        let wrong=ScopedCallableSig::from_return(&crate::types::Type::Bool).unwrap();
        let mut table=HostHandleTable::new();
        let mut host=HybridHost::new(&mut table,None,Some(lib.symbols())).with_lib(&lib);
        host.enter_owner_frame(false);
        let mut values=Vec::new();
        for n in 0..4{values.push(host.make_scoped_callable(handle,&[BcValue::I64(n)]).unwrap());}
        assert!(host.make_scoped_callable(handle,&[BcValue::I64(4)]).is_err());
        assert!(host.resolve_scoped_callable(values[0],wrong).is_err());
        assert!(host.resolve_delegate(values[0],crate::ir::delegate::DelegateSig::decode(sig.code()).unwrap()).is_err());
        assert!(host.handles.resolve(values[0]).is_none());
        assert!(host.reject_scoped_callable_suspend().is_err());
        assert!(host.set_global(0,BcValue::Ref(values[0])).is_err());
        host.enter_owner_frame(false);
        assert_eq!(host.resolve_scoped_callable(values[2],sig).unwrap().2,[BcValue::I64(2)]);
        host.leave_owner_frame(&Ok(BcValue::I64(2)));
        host.leave_owner_frame(&Err(VmError::Native("unwind proof".into())));
        assert_eq!(host.handles.live(),0);
        assert!(host.resolve_scoped_callable(values[0],sig).is_err());
        host.enter_owner_frame(false);
        let fresh=host.make_scoped_callable(handle,&[BcValue::I64(9)]).unwrap();
        assert!(!values.contains(&fresh));
        assert!(host.resolve_scoped_callable(values[0],sig).is_err());
        host.leave_owner_frame(&Ok(BcValue::I64(9)));
        assert_eq!(host.handles.live(),0);
    }

    #[test]
    fn owned_callable_return_copy_survives_creator_and_rejects_stale_namespace(){
        use crate::ir::scoped_callable::ScopedCallableSig;
        let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),include_str!("../../../../tests/fixtures/OwnedScalarClosure/Main.wang").into())]).unwrap();
        let (_,bytes,_)=crate::hybrid::build::build_lib2_project(project,"owned-callable-frame").unwrap();
        let lib=LoadedLib::decode(&bytes).unwrap();
        let next=LoadedLib::decode(&bytes).unwrap();
        let factory=lib.image().methods.iter().find(|m|m.name=="make").unwrap();
        let method=factory.code.unwrap().method as usize;
        let thunk=lib.image().methods.iter().find(|m|m.name.starts_with(crate::ir::scoped_callable::OWNED_THUNK_PREFIX)&&m.params.len()==2).unwrap().handle;
        let sig=ScopedCallableSig::from_owned_return(&crate::types::Type::Int(crate::types::IntTy::I64)).unwrap();
        let borrowed=ScopedCallableSig::from_return(&crate::types::Type::Int(crate::types::IntTy::I64)).unwrap();
        let mut table=HostHandleTable::new();
        let escaped;
        {
            let mut host=HybridHost::new(&mut table,None,Some(lib.symbols())).with_lib(&lib);
            host.enter_owner_frame(false);host.enter_owner_frame(false);
            let first=host.make_scoped_callable(thunk,&[BcValue::I64(10),BcValue::I64(7)]).unwrap();
            let result=host.finish_scoped_callable_result(method,BcValue::Ref(first)).unwrap();
            let BcValue::Ref(output)=result else{panic!("owned result must be reference")};escaped=output;
            assert_ne!(first,escaped);
            assert!(host.reject_scoped_callable_escape(BcValue::Ref(escaped)).is_err());
            host.leave_owner_frame(&Ok(result));
            assert!(host.resolve_scoped_callable(first,sig).is_err());
            assert_eq!(host.resolve_scoped_callable(escaped,sig).unwrap().2,vec![BcValue::I64(10),BcValue::I64(7)]);
            assert!(host.resolve_scoped_callable(escaped,borrowed).is_err());
            assert!(host.reject_scoped_callable_suspend().is_err());
        }
        {
            let mut host=HybridHost::new(&mut table,None,Some(next.symbols())).with_lib(&next);
            assert!(host.resolve_scoped_callable(escaped,sig).is_err(),"different pinned image namespace must not reuse callable");
        }
        let mut host=HybridHost::new(&mut table,None,Some(lib.symbols())).with_lib(&lib);
        host.leave_owner_frame(&Ok(BcValue::I64(17)));
        assert!(host.resolve_scoped_callable(escaped,sig).is_err());
        assert_eq!(host.handles.live(),0);
    }

    #[test]
    fn runtime_delegate_private_handles_reject_raw_wrong_signature_and_stale_image(){
        use crate::ir::delegate::DelegateSig;
        let (bytes,_,_)=demo_lib();let old=LoadedLib::decode(&bytes).unwrap();let next=LoadedLib::decode(&bytes).unwrap();
        let method=old.image().methods.iter().find(|method|method.name=="add").unwrap();let method_id=method.handle;let signature=DelegateSig::from_method(method).unwrap();
        let wrong=DelegateSig::from_type(&crate::types::Type::Fn(vec![crate::types::Type::UInt(crate::types::UIntTy::U64);2],Box::new(crate::types::Type::UInt(crate::types::UIntTy::U64)))).unwrap();
        let mut handles=HostHandleTable::new();let handle;
        {
            let mut host=HybridHost::new(&mut handles,None,Some(old.symbols())).with_lib(&old);
            handle=host.make_delegate(method_id).unwrap();
            assert_eq!(host.resolve_delegate(handle,signature).unwrap(),method.code.unwrap().method as usize);
            assert!(format!("{:?}",host.resolve_delegate(handle,wrong).unwrap_err()).contains("signature"));
            assert!(host.resolve_delegate(u64::from(method_id.0),signature).is_err());
            for _ in 0..64{assert_eq!(host.make_delegate(method_id).unwrap(),handle);}
        }
        assert_eq!(handles.live(),1);assert!(handles.resolve(handle).is_none());assert!(handles.resolve_mut(handle).is_none());
        {
            let mut host=HybridHost::new(&mut handles,None,Some(next.symbols())).with_lib(&next);
            assert!(format!("{:?}",host.resolve_delegate(handle,signature).unwrap_err()).contains("stale"));
        }
        assert!(handles.remove(handle));
        {
            let mut host=HybridHost::new(&mut handles,None,Some(old.symbols())).with_lib(&old);
            let replacement=host.make_delegate(method_id).unwrap();assert_ne!(handle,replacement);assert!(host.resolve_delegate(handle,signature).is_err());
        }
        let live=HashSet::new();handles.drain_delegates(&live);assert_eq!(handles.live(),0);
    }

    fn demo_lib() -> (Vec<u8>, String, String) {
        let source = "pub fn fib(n: int) -> int { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); }\n\
pub fn add(a: int, b: int) -> int { return a + b; }\nfn main() { const _x = add(1, 2); }";
        let project = crate::driver::build_sources(
            "main.wang",
            &[("main.wang".into(), source.into())],
        )
        .unwrap();
        let (_lib, bytes, _report) =
            crate::hybrid::build::build_lib2_project(project, "demo").unwrap();
        let decoded = LoadedLib::decode(&bytes).unwrap();
        let fib = decoded
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".fib"))
            .unwrap();
        let add = decoded
            .export_names()
            .into_iter()
            .find(|n| n.ends_with(".add"))
            .unwrap();
        (bytes, fib, add)
    }

    #[test]
    fn random_stream_moves_with_a_suspended_worker() {
        let mut handles = HostHandleTable::new();
        let seed = std::num::NonZeroU64::new(2).unwrap();
        let mut worker = HybridHost::new_with_globals(
            &mut handles, None, None, None, GameRandom::seeded(seed),
        );
        assert_eq!(
            worker.call_builtin(BUILTIN_RANDOM_INT, &[BcValue::I32(-7), BcValue::I32(41)]).unwrap(),
            BcValue::I32(11)
        );
        let frame = serialize_wbc_regs(&mut worker, crate::hybrid::bytecode::WbcSuspend {
            channel_wait:None,
            pins: vec![],
            pc: 1,
            target: 2,
            regs: vec![],
        }).unwrap();
        let mut next_handles = HostHandleTable::new();
        let mut resumed = HybridHost::new_with_globals(
            &mut next_handles, None, None, None, frame.random,
        );
        assert_eq!(
            resumed.call_builtin(BUILTIN_MATH_RANDOM, &[]).unwrap(),
            BcValue::F64(f64::from_bits(0x3fc0_0041_060c_0014))
        );
    }

    #[test]
    fn resumable_wbc_frame_suspends_and_resumes_across_tasks() {
        let source = r#"
fn gated(ready: Channel<int>, gate: Channel<int>) {
    ready.Send(1);
    gate.Receive();
}
async fn waiter(first: Task, second: Task, started: Channel<int>, middle: Channel<int>, out: Channel<int>) {
    started.TrySend(1);
    const a = await first;
    const ok1 = match (a) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    middle.TrySend(1);
    const b = await second;
    const ok2 = match (b) {
        TaskOutcome.Ready() => true,
        TaskOutcome.Cancelled() => false,
        TaskOutcome.Failed() => false,
    };
    if (ok1 && ok2) { out.TrySend(7); }
}
pub fn launch() -> int {
    const ready1: Channel<int> = Channel.Create(1);
    const gate1: Channel<int> = Channel.Create(1);
    const first = Task.Launch(gated, ready1, gate1);
    AssertEq(ready1.Receive(), 1);
    const ready2: Channel<int> = Channel.Create(1);
    const gate2: Channel<int> = Channel.Create(1);
    const second = Task.Launch(gated, ready2, gate2);
    AssertEq(ready2.Receive(), 1);
    const started: Channel<int> = Channel.Create(1);
    const middle: Channel<int> = Channel.Create(1);
    const out: Channel<int> = Channel.Create(1);
    const pending = waiter(first, second, started, middle, out);
    AssertEq(started.Receive(), 1);
    Time.SleepMs(20);
    Assert(!pending.IsDone());
    gate1.Send(1);
    Assert(first.Join());
    AssertEq(middle.Receive(), 1);
    Time.SleepMs(20);
    Assert(!pending.IsDone());
    gate2.Send(1);
    Assert(second.Join());
    Assert(pending.Join());
    return out.Receive();
}
"#;
        let project = crate::driver::build_sources(
            "main.wang",
            &[("main.wang".into(), source.into())],
        )
        .unwrap();
        let (_lib, bytes, _report) =
            crate::hybrid::build::build_lib2_project(project, "resume-demo").unwrap();
        let launch = LoadedLib::decode(&bytes)
            .unwrap()
            .export_names()
            .into_iter()
            .find(|name| name.ends_with(".launch"))
            .expect("launch export");
        let before = crate::hybrid::bytecode::wbc_suspension_count();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        assert_eq!(registry.call_export(&launch, &[]).unwrap(), BcValue::I64(7));
        let suspended = crate::hybrid::bytecode::wbc_suspension_count() - before;
        assert!(
            suspended >= 2,
            "each await transition must suspend its WBC frame, saw {suspended}"
        );
    }

    #[test]
    fn worker_affine_local_class_retains_identity_and_cleans_cancelled_frame(){
        let source=include_str!("../../../../tests/CheckedWbcAffineClass.test.wang");
        let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,bytes,report)=crate::hybrid::build::build_lib2_project(project,"affine-owned-operation").unwrap();
        assert!(report.aot_only.is_empty(),"{:?}",report.aot_only);
        let mut registry=HybridRegistry::new();registry.load(&bytes).unwrap();
        let name=registry.export_names().into_iter().find(|n|n.ends_with(".RunAffine")).unwrap();
        let (_,drops,parks)=affine_frame::observations();
        assert_eq!(registry.call_export(&name,&[]).unwrap(),BcValue::I64(26));
        let (live,after_drops,after_parks)=affine_frame::observations();
        assert_eq!(live,0);assert!(after_drops-drops>=1);
        assert!(after_parks-parks>=65,"actual local class suspension count {}",after_parks-parks);
        eprintln!("32 actual nested local operations retained identity across two awaits; 8 global pulse jobs complete before second deadline; cancelled affine graph retired; {} exact owner parks, zero frames retained",after_parks-parks);
    }

    #[test]
    fn unique_frame_bytes_move_allocation_and_reject_aliased_pinned_expired_or_oversized(){
        use crate::hybrid::bytecode::{WbcFrameOwned,WbcFrameValue,WbcSuspend};
        let mut handles=HostHandleTable::new();
        let original=handles.insert(HostValue::bytes(vec![17u8;16384]),TypeHandle(0));
        let pointer=match handles.resolve(original).unwrap(){HostValue::Bytes(cell)=>cell.borrow().as_ptr(),_=>panic!()};
        let mut host=HybridHost::new(&mut handles,None,None);
        let refs=vec![BcValue::Ref(original),BcValue::Ref(original)];
        assert!(host.can_suspend_regs(&refs));
        let frame=serialize_wbc_regs(&mut host,WbcSuspend{channel_wait:None,pc:1,target:7,regs:refs.clone(),pins:vec![]}).unwrap();
        assert_eq!(frame.shared.len(),1);
        assert!(matches!(&frame.regs[..],[WbcFrameValue::Shared(0),WbcFrameValue::Shared(0)]));
        assert!(!host.can_suspend_regs(&refs),"old handle is stale");
        let owned=frame.shared.into_iter().next().unwrap();
        assert!(matches!(&owned,WbcFrameOwned::Bytes(bytes) if bytes.as_ptr()==pointer));
        let restored=owned.into_value();
        match &restored{
            HostValue::Bytes(cell)=>{assert_eq!(cell.borrow().as_ptr(),pointer);cell.borrow_mut()[0]=90;assert_eq!(cell.borrow()[16383],17);}
            _=>panic!(),
        }
        let restored_handle=host.handles.insert(restored,TypeHandle(0));
        let alias=host.handles.resolve(restored_handle).unwrap().clone();
        let alias_handle=host.handles.insert(alias,TypeHandle(0));
        assert!(!host.can_suspend_regs(&[BcValue::Ref(restored_handle),BcValue::Ref(alias_handle)]));
        assert!(host.handles.remove(alias_handle));
        assert!(host.can_suspend_regs(&[BcValue::Ref(restored_handle)]));
        let pinned=host.handles.insert_pinned(HostValue::bytes(vec![1]),TypeHandle(0));
        assert!(!host.can_suspend_regs(&[BcValue::Ref(pinned)]));
        let oversize=host.handles.insert(HostValue::bytes(Vec::with_capacity(1_048_577)),TypeHandle(0));
        assert!(!host.can_suspend_regs(&[BcValue::Ref(oversize)]));
        let too_many=(0..9).map(|_|BcValue::Ref(host.handles.insert(HostValue::bytes(Vec::with_capacity(1_048_576)),TypeHandle(0)))).collect::<Vec<_>>();
        assert!(!host.can_suspend_regs(&too_many));
    }

    #[test]
    fn wide_wbc_continuation_parks_twice_and_retains_exact_prior_outcome() {
        let source = r#"
async fn signed(ready:Channel<int>,gate:Channel<int>)->int64 { ready.Send(1); gate.Receive(); return -9223372036854775808; }
async fn floating(ready:Channel<int>,gate:Channel<int>)->float64 { ready.Send(1); gate.Receive(); return Math.Float64FromBits(9223372036854775808); }
async fn observe(ready:Channel<int>,gate1:Channel<int>,gate2:Channel<int>,out:Channel<int>) {
    const first=signed(ready,gate1);
    const a=await first;
    const second=floating(ready,gate2);
    const b=await second;
    const signedOk=match(a) { TaskOutcome.Ready(v) => v == -9223372036854775808, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false };
    const floatOk=match(b) { TaskOutcome.Ready(v) => Math.Float64ToBits(v) == 9223372036854775808, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false };
    if (signedOk && floatOk) { out.TrySend(7); }
}
pub fn Launch()->int {
    const ready:Channel<int> = Channel.Create(1);
    const gate1:Channel<int> = Channel.Create(1);
    const gate2:Channel<int> = Channel.Create(1);
    const out:Channel<int> = Channel.Create(1);
    const worker=observe(ready,gate1,gate2,out);
    AssertEq(ready.Receive(),1); Time.SleepMs(20); Assert(!worker.IsDone()); gate1.Send(1);
    AssertEq(ready.Receive(),1); Time.SleepMs(20); Assert(!worker.IsDone()); gate2.Send(1);
    Assert(worker.Join()); return out.Receive();
}
fn main() {}
"#;
        let project = crate::driver::build_sources("Main.wang", &[("Main.wang".into(), source.into())]).unwrap();
        let (_, bytes, _) = crate::hybrid::build::build_lib2_project(project, "wide-wbc-resume").unwrap();
        let loaded = LoadedLib::decode(&bytes).unwrap();
        let launch = loaded.export_names().into_iter().find(|name| name.ends_with(".Launch")).unwrap();
        let known = loaded.image.methods.iter().find(|m| m.handle.0 > 0 && m.code.is_some()).unwrap().handle;
        let unknown = MethodHandle(u32::MAX);
        let mut handles = HostHandleTable::new();
        let mut host = HybridHost::new(&mut handles, None, Some(loaded.symbols()));
        assert!(host.can_suspend_regs(&[BcValue::Ref(u64::from(known.0))]));
        assert!(!host.can_suspend_regs(&[BcValue::Ref(u64::from(unknown.0))]));
        let frame = serialize_wbc_regs(&mut host, crate::hybrid::bytecode::WbcSuspend { channel_wait:None,pc: 0, target: 1, pins: vec![], regs: vec![BcValue::Ref(u64::from(known.0))] }).unwrap();
        assert!(matches!(frame.regs.as_slice(), [crate::hybrid::bytecode::WbcFrameValue::MethodRef(method)] if *method == known));
        let other_symbols = LoadedSymbols::from_image(&loaded.image);
        assert!(!Arc::ptr_eq(frame.nominal_namespace.as_ref().unwrap(), &other_symbols.nominal_namespace));
        assert!(serialize_wbc_regs(&mut host, crate::hybrid::bytecode::WbcSuspend { channel_wait:None,pc: 0, target: 1, pins: vec![], regs: vec![BcValue::Ref(u64::from(unknown.0))] }).is_none());
        let before = crate::hybrid::bytecode::wbc_suspension_count();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        assert_eq!(registry.call_export(&launch, &[]).unwrap(), BcValue::I64(7));
        let parked = crate::hybrid::bytecode::wbc_suspension_count() - before;
        assert!(parked >= 2, "expected both typed waits to park, observed {parked}");
    }

    #[test]
    fn wide_wbc_captured_multi_scalar_continuation_parks_three_times() {
        let source = format!("{}\npub fn MultiLaunch()->int {{ Run(1); return 1; }}",
            include_str!("../../../../tests/fixtures/wide-task-resume/MultiScalarSpills.wang"));
        let project = crate::driver::build_sources("Main.wang", &[("Main.wang".into(), source)]).unwrap();
        let (_, bytes, _) = crate::hybrid::build::build_lib2_project(project, "wide-wbc-captured-multi").unwrap();
        let loaded = LoadedLib::decode(&bytes).unwrap();
        let launch = loaded.export_names().into_iter().find(|name| name.ends_with(".MultiLaunch")).unwrap();
        let before = crate::hybrid::bytecode::wbc_suspension_count();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        assert_eq!(registry.call_export(&launch, &[]).unwrap(), BcValue::I64(1));
        let parked = crate::hybrid::bytecode::wbc_suspension_count() - before;
        assert!(parked >= 3, "expected captured wide waits to park; observed {parked}");
    }

    #[test]
    fn wide_wbc_branch_and_counted_loop_resume_actual_sites() {
        let source = format!("{}\npub fn ControlLaunch()->int {{ RunBranch(1); RunBranch(2); RunLoop(false); RunLoop(true); return 1; }}",
            include_str!("../../../../tests/fixtures/wide-task-resume/BranchAndCountedLoop.wang"));
        let project = crate::driver::build_sources("Main.wang", &[("Main.wang".into(), source)]).unwrap();
        let (_, bytes, _) = crate::hybrid::build::build_lib2_project(project, "wide-wbc-control").unwrap();
        let loaded = LoadedLib::decode(&bytes).unwrap();
        let launch = loaded.export_names().into_iter().find(|name| name.ends_with(".ControlLaunch")).unwrap();
        let before = crate::hybrid::bytecode::wbc_suspension_count();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        assert_eq!(registry.call_export(&launch, &[]).unwrap(), BcValue::I64(1));
        let parked = crate::hybrid::bytecode::wbc_suspension_count() - before;
        assert!(parked >= 8, "expected branch and loop pending typed waits; observed {parked}");
    }

    #[test]
    fn decode_rejects_bad_magic_and_tampered() {
        let (bytes, _, _) = demo_lib();
        assert!(matches!(
            LoadedLib::decode(b"junkjunkjunk"),
            Err(VmModuleError::Load(Lib2Error::BadMagic))
        ));
        let mut bad = bytes.clone();
        let idx = bad.len() / 2;
        bad[idx] ^= 0x01;
        assert!(matches!(
            LoadedLib::decode(&bad),
            Err(VmModuleError::Load(Lib2Error::DigestMismatch))
        ));
        assert!(LoadedLib::decode(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn registry_rejects_invalid_bytecode_before_install() {
        let (bytes, fib, _) = demo_lib();
        let mut bad = Lib2Image::decode(&bytes).unwrap();
        bad.code.methods[0].code = vec![
            Instruction::new(Op::CallNative, 0, 0, 0, 424242),
            Instruction::new(Op::Ret, 0, 0, 0, 0),
        ];
        let bad_bytes = bad.encode().unwrap();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
        let err = registry.load(&bad_bytes).unwrap_err();
        assert!(
            matches!(err, VmModuleError::Verify(BytecodeError::UnknownNative { handle: 424242, .. })),
            "{err:?}"
        );
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
    }

    #[test]
    fn registry_loads_calls_and_rebinds() {
        let (bytes, fib, add) = demo_lib();
        let mut registry = HybridRegistry::new();
        let first = registry.load(&bytes).unwrap();
        assert_eq!(first.rebound, 0);
        assert!(first.exports.iter().any(|n| n == &fib));

        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
        assert_eq!(
            registry
                .call_export(&add, &[BcValue::I64(20), BcValue::I64(22)])
                .unwrap(),
            BcValue::I64(42)
        );

        // 热更：同槽 rebind，代际递增，旧代归档。
        let second = registry.load(&bytes).unwrap();
        assert_eq!(second.rebound, first.exports.len());
        assert_eq!(registry.archived_count(), 1);
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
    }

    #[test]
    fn symbols_populate_native_and_field_tables_from_image() {
        let symbols = symbols_with_hero();
        assert_eq!(symbols.field_type(FieldHandle(0)), Some(RegType::I64));
        let (ty, name) = symbols.field_name(FieldHandle(0)).unwrap();
        assert_eq!(*ty, TypeHandle(3));
        assert_eq!(name, "hp");
        assert!(symbols.field_type(FieldHandle(99)).is_none());
    }

    #[test]
    fn call_method_global_dispatches_by_handle() {
        let (bytes, fib, _) = demo_lib();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let (_, handle, _) = registry.exports[&fib];
        let result = registry
            .call_method_global(handle, &[BcValue::I64(10)])
            .unwrap();
        assert_eq!(result, BcValue::I64(55));
    }

    #[test]
    fn unknown_export_errors() {
        let (bytes, _, _) = demo_lib();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        assert!(matches!(
            registry.call_export("nope", &[]),
            Err(VmModuleError::ExportNotFound(_))
        ));
    }

    #[test]
    fn adapter_value_roundtrip() {
        for bc in [
            BcValue::I32(-3),
            BcValue::I64(42),
            BcValue::F64(1.5),
            BcValue::Bool(true),
            BcValue::Ref(7),
        ] {
            assert_eq!(AdapterValue::from_bc(bc).to_bc(), bc);
        }
        assert_eq!(AdapterValue::Void.to_bc(), BcValue::I64(0));
    }

    // ---- 句柄表：稳定、代际回收、跨 reload 不悬垂 ----

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn task_outcome_rejects_wrong_checked_kind_in_hosted_archive() {
        use crate::hybrid::bytecode::{BUILTIN_TASK_AWAIT_OUTCOME_INT8, BUILTIN_TASK_AWAIT_OUTCOME_UINT8};
        let source = r#"
async fn signed() -> int8 { return -1; }
async fn observe() {
    const result = await signed();
    AssertEq(match (result) { TaskOutcome.Ready(v) => v as int, TaskOutcome.Cancelled() => 0, TaskOutcome.Failed() => 0 }, -1);
}
pub fn run() -> bool { const task = observe(); return task.Join(); }
"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "task-outcome").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let export = summary.exports.iter().find(|name| name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I64(1));
        // Same wire arity and register width, but wrong exact signed/unsigned result kind.
        let mut image = Lib2Image::decode(&bytes).unwrap();
        let call = image.code.methods.iter_mut().flat_map(|method| &mut method.code)
            .find(|ins| ins.op == Op::CallBuiltin && ins.imm == BUILTIN_TASK_AWAIT_OUTCOME_INT8).unwrap();
        call.imm = BUILTIN_TASK_AWAIT_OUTCOME_UINT8;
        registry.load(&image.encode().unwrap()).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I64(0));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_udp_bind_bridge_refuses_forged_archive_and_host_args() {
        let source = r#"pub fn run() -> int32 {
            const result = Net.TryUdpBind("localhost:0");
            if (Result.ErrorOr(result, "") == "InvalidAddress") { return 1; }
            return 0;
        }"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "udpbind").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let export = summary.exports.iter().find(|name| name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        let mut no_cap = Lib2Image::decode(&bytes).unwrap();
        assert!(no_cap.required_capabilities.iter().any(|cap| cap == "Net"));
        no_cap.required_capabilities.retain(|cap| cap != "Net");
        assert!(matches!(Lib2Image::decode(&no_cap.encode().unwrap()), Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        let mut image = Lib2Image::decode(&bytes).unwrap();
        let call = image.code.methods.iter_mut().flat_map(|m| &mut m.code)
            .find(|i| i.op == Op::CallBuiltin && i.imm == BUILTIN_NET_TRY_UDP_BIND).unwrap();
        call.imm = u32::MAX;
        assert!(registry.load(&image.encode().unwrap()).is_err());
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        let mut table = HostHandleTable::new();
        let bogus = table.insert(HostValue::Int(123), TypeHandle(0));
        let addr = table.insert(HostValue::str("localhost:0"), TypeHandle(0));
        let mut host = HybridHost::new(&mut table, None, None)
            .with_net(Some(Arc::new(Mutex::new(crate::net::NetRegistry::new()))));
        assert!(host.call_builtin(BUILTIN_NET_TRY_UDP_BIND, &[BcValue::Ref(bogus)]).is_err());
        assert!(host.call_builtin(BUILTIN_NET_TRY_UDP_BIND, &[BcValue::Ref(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_NET_TRY_UDP_BIND, &[BcValue::I64(0)]).is_err());
        let result = host.call_builtin(BUILTIN_NET_TRY_UDP_BIND, &[BcValue::Ref(addr)]).unwrap();
        let correct = InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr);
        let wrong = InlineSum::Result(SumPayload::Bool, SumPayload::OwnedStr);
        assert_eq!(host.inline_sum_variant(result, correct.code()).unwrap(), 1);
        assert!(matches!(host.inline_sum_payload(result, correct.code(), 1).unwrap(), BcValue::Ref(_)));
        assert!(host.inline_sum_variant(result, wrong.code()).is_err());
        assert!(host.inline_sum_payload(result, correct.code(), 0).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_raw_tls_host_rejects_forged_capabilities_carriers_and_foreign_roots(){
        use super::super::bytecode::*;
        let source=r#"pub fn run()->int64{return Net.TlsRawClientConfig(Bytes.New(1));}"#;
        let project=crate::driver::build_sources("main.wang", &[("main.wang".into(),source.into())]).unwrap();
        let (_,archive,report)=crate::hybrid::build::build_lib2_project(project,"RawTlsHostGate").unwrap();
        assert!(report.aot_only.is_empty(),"{report:?}");
        let mut registry=HybridRegistry::new();let summary=registry.load(&archive).unwrap();
        let export=summary.exports.iter().find(|n|n.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I64(-2));
        let image=Lib2Image::decode(&archive).unwrap();
        assert!(image.required_capabilities.iter().any(|c|c=="Net"));
        let mut missing=image.clone();missing.required_capabilities.retain(|c|c!="Net");
        assert!(matches!(Lib2Image::decode(&missing.encode().unwrap()),Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        let mut forged=image;let call=forged.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_NET_TLS_RAW_CLIENT_CONFIG).unwrap();
        call.imm=BUILTIN_NET_TLS_RAW_OPEN_CLIENT;assert!(registry.load(&forged.encode().unwrap()).is_err());
        let mut ca=rcgen::CertificateParams::default();ca.is_ca=rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca.key_usages=vec![rcgen::KeyUsagePurpose::KeyCertSign];let key=rcgen::KeyPair::generate().unwrap();
        let cert=ca.self_signed(&key).unwrap();
        let mut table=HostHandleTable::new();
        let owner=HostValue::bytes(cert.der().to_vec());let HostValue::Bytes(cell)=&owner else{unreachable!()};
        let ca_id=table.insert(owner.clone(),TypeHandle(0));let name=table.insert(HostValue::str("localhost"),TypeHandle(0));
        let bad=table.insert(HostValue::Int(1),TypeHandle(0));let before=std::rc::Rc::strong_count(cell);
        let net=Arc::new(Mutex::new(crate::net::NetRegistry::new()));
        let other_net=Arc::new(Mutex::new(crate::net::NetRegistry::new()));
        let (config,session)={
            let mut host=HybridHost::new(&mut table,None,None).with_net(Some(net.clone()));
            for forged in [BcValue::Ref(bad),BcValue::Ref(0),BcValue::I64(0)]{assert!(host.call_builtin(BUILTIN_NET_TLS_RAW_CLIENT_CONFIG,&[forged]).is_err());}
            let BcValue::I64(config)=host.call_builtin(BUILTIN_NET_TLS_RAW_CLIENT_CONFIG,&[BcValue::Ref(ca_id)]).unwrap() else{panic!()};assert!(config>0);
            assert!(host.call_builtin(BUILTIN_NET_TLS_RAW_OPEN_CLIENT,&[BcValue::I64(config),BcValue::Ref(ca_id)]).is_err());
            let BcValue::I64(session)=host.call_builtin(BUILTIN_NET_TLS_RAW_OPEN_CLIENT,&[BcValue::I64(config),BcValue::Ref(name)]).unwrap() else{panic!()};assert!(session>0);
            for id in [BUILTIN_NET_TLS_RAW_FEED,BUILTIN_NET_TLS_RAW_DRAIN,BUILTIN_NET_TLS_RAW_WRITE,BUILTIN_NET_TLS_RAW_READ]{
                let saved=cell.borrow().clone();
                assert_eq!(host.call_builtin(id,&[BcValue::I64(session),BcValue::Ref(ca_id),BcValue::I64(i64::MAX),BcValue::I64(2)]).unwrap(),BcValue::I32(-2));
                assert_eq!(&*cell.borrow(),&saved);
                assert!(host.call_builtin(id,&[BcValue::I64(session),BcValue::Ref(name),BcValue::I64(0),BcValue::I64(1)]).is_err());
            }
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_WRITE,&[BcValue::I64(session),BcValue::Ref(ca_id),BcValue::I64(0),BcValue::I64(1)]).unwrap(),BcValue::I32(-1));
            (config,session)
        };
        {let mut other=HybridHost::new(&mut table,None,None).with_net(Some(other_net.clone()));
            assert_eq!(other.call_builtin(BUILTIN_NET_TLS_RAW_STATUS,&[BcValue::I64(session)]).unwrap(),BcValue::I32(-2));
            let BcValue::I64(other_config)=other.call_builtin(BUILTIN_NET_TLS_RAW_CLIENT_CONFIG,&[BcValue::Ref(ca_id)]).unwrap() else{panic!()};
            assert_ne!(other_config,config);assert_eq!(other.call_builtin(BUILTIN_NET_TLS_RAW_OPEN_CLIENT,&[BcValue::I64(config),BcValue::Ref(name)]).unwrap(),BcValue::I64(-2));
            assert_eq!(other.call_builtin(BUILTIN_NET_TLS_RAW_CLOSE_CONFIG,&[BcValue::I64(other_config)]).unwrap(),BcValue::I32(1));
        }
        {let mut host=HybridHost::new(&mut table,None,None).with_net(Some(net.clone()));
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_CLOSE_CONFIG,&[BcValue::I64(session)]).unwrap(),BcValue::I32(-2));
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_TRANSPORT_EOF,&[BcValue::I64(session)]).unwrap(),BcValue::I32(-2));
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_STATUS,&[BcValue::I64(session)]).unwrap(),BcValue::I32(16));
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_CLOSE_SESSION,&[BcValue::I64(session)]).unwrap(),BcValue::I32(1));
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_STATUS,&[BcValue::I64(session)]).unwrap(),BcValue::I32(-2));
            assert_eq!(host.call_builtin(BUILTIN_NET_TLS_RAW_CLOSE_CONFIG,&[BcValue::I64(config)]).unwrap(),BcValue::I32(1));
        }
        assert_eq!(std::rc::Rc::strong_count(cell),before);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_tcp_listen_bridge_refuses_forged_archive_and_host_args() {
        let source = r#"pub fn run() -> int32 {
            const result = Net.TryTcpListen("localhost:0");
            if (Result.ErrorOr(result, "") == "InvalidAddress") { return 1; }
            return 0;
        }"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "tcplisten").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let export = summary.exports.iter().find(|name| name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        let mut no_cap = Lib2Image::decode(&bytes).unwrap();
        assert!(no_cap.required_capabilities.iter().any(|cap| cap == "Net"));
        no_cap.required_capabilities.retain(|cap| cap != "Net");
        assert!(matches!(Lib2Image::decode(&no_cap.encode().unwrap()), Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        let mut image = Lib2Image::decode(&bytes).unwrap();
        let call = image.code.methods.iter_mut().flat_map(|m| &mut m.code)
            .find(|i| i.op == Op::CallBuiltin && i.imm == BUILTIN_NET_TRY_TCP_LISTEN).unwrap();
        call.imm = u32::MAX;
        assert!(registry.load(&image.encode().unwrap()).is_err());
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        let mut table = HostHandleTable::new();
        let bogus = table.insert(HostValue::Int(123), TypeHandle(0));
        let addr = table.insert(HostValue::str("localhost:0"), TypeHandle(0));
        let mut host = HybridHost::new(&mut table, None, None)
            .with_net(Some(Arc::new(Mutex::new(crate::net::NetRegistry::new()))));
        assert!(host.call_builtin(BUILTIN_NET_TRY_TCP_LISTEN, &[BcValue::Ref(bogus)]).is_err());
        assert!(host.call_builtin(BUILTIN_NET_TRY_TCP_LISTEN, &[BcValue::Ref(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_NET_TRY_TCP_LISTEN, &[BcValue::I64(0)]).is_err());
        let result = host.call_builtin(BUILTIN_NET_TRY_TCP_LISTEN, &[BcValue::Ref(addr)]).unwrap();
        let correct = InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr);
        let wrong = InlineSum::Result(SumPayload::Bool, SumPayload::OwnedStr);
        assert_eq!(host.inline_sum_variant(result, correct.code()).unwrap(), 1);
        assert!(matches!(host.inline_sum_payload(result, correct.code(), 1).unwrap(), BcValue::Ref(_)));
        assert!(host.inline_sum_variant(result, wrong.code()).is_err());
        assert!(host.inline_sum_payload(result, correct.code(), 0).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_tcp_result_bridge_refuses_malformed_archive_and_host_args() {
        let source = r#"pub fn run() -> int32 {
            const result = Net.TryTcpRecv(0, 16);
            return Result.ErrorOr(result, 0);
        }"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "netresult").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let export = summary.exports.iter().find(|name| name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(3));
        for wrong in [BUILTIN_NET_TRY_TCP_CONNECT, BUILTIN_NET_TRY_TCP_SEND, u32::MAX] {
            let mut image = Lib2Image::decode(&bytes).unwrap();
            let call = image.code.methods.iter_mut().flat_map(|m| &mut m.code)
                .find(|i| i.op == Op::CallBuiltin && i.imm == BUILTIN_NET_TRY_TCP_RECV).unwrap();
            call.imm = wrong;
            assert!(registry.load(&image.encode().unwrap()).is_err(), "forged builtin {wrong}");
            assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(3));
        }
        let mut table = HostHandleTable::new();
        let bogus = table.insert(HostValue::Int(123), TypeHandle(0));
        let mut host = HybridHost::new(&mut table, None, None)
            .with_net(Some(Arc::new(Mutex::new(crate::net::NetRegistry::new()))));
        assert!(host.call_builtin(BUILTIN_NET_TRY_TCP_CONNECT, &[BcValue::Ref(bogus)]).is_err());
        assert!(host.call_builtin(BUILTIN_NET_TRY_TCP_CONNECT, &[BcValue::Ref(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_NET_TRY_TCP_RECV, &[BcValue::I32(0), BcValue::I32(16)]).is_err());
        let received = host.call_builtin(BUILTIN_NET_TRY_TCP_RECV, &[BcValue::I64(0), BcValue::I32(16)]).unwrap();
        let correct = InlineSum::Result(SumPayload::OwnedStr, SumPayload::Signed(SumWidth::W32));
        let wrong = InlineSum::Result(SumPayload::Bool, SumPayload::Signed(SumWidth::W32));
        assert_eq!(host.inline_sum_variant(received, correct.code()).unwrap(), 1);
        assert_eq!(host.inline_sum_payload(received, correct.code(), 1).unwrap(), BcValue::I32(3));
        assert!(host.inline_sum_variant(received, wrong.code()).is_err());
        assert!(host.inline_sum_payload(received, correct.code(), 0).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn fs_capabilities_are_scoped_to_the_registry_and_survive_reentry() {
        let source = r#"
pub fn revoke() -> int32 {
    Assert(Json.AsBool(Json.Get(Sys.FsRevoke("read"), "ok")));
    return 1;
}
pub fn read_state() -> int32 {
    const result = Sys.FsReadByteRange("unused", -1, 1);
    const kind = Result.ErrorOr(result, "");
    if (kind == "PermissionDenied") { return 0; }
    if (kind == "InvalidRange") { return 1; }
    return -1;
}
"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "grants").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut a = HybridRegistry::new();
        let mut b = HybridRegistry::new();
        let loaded = a.load(&bytes).unwrap();
        b.load(&bytes).unwrap();
        let revoke = loaded.exports.iter().find(|name| name.ends_with(".revoke")).unwrap();
        let read = loaded.exports.iter().find(|name| name.ends_with(".read_state")).unwrap();
        assert_eq!(a.call_export(read, &[]).unwrap(), BcValue::I32(1));
        assert_eq!(a.call_export(revoke, &[]).unwrap(), BcValue::I32(1));
        assert_eq!(a.call_export(read, &[]).unwrap(), BcValue::I32(0));
        assert_eq!(b.call_export(read, &[]).unwrap(), BcValue::I32(1));
        a.load(&bytes).unwrap();
        assert_eq!(a.call_export(read, &[]).unwrap(), BcValue::I32(0));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_fs_range_bridge_refuses_malformed_archive_and_host_args() {
        let source = r#"pub fn run() -> int32 {
            const result = Sys.FsReadByteRange("unused", -1, 1);
            if (Result.ErrorOr(result, "") == "InvalidRange") { return 1; }
            return 0;
        }"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "fsrange").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let export = summary.exports.iter().find(|name| name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        let mut no_cap = Lib2Image::decode(&bytes).unwrap();
        assert!(no_cap.required_capabilities.iter().any(|cap| cap == "Sys"));
        no_cap.required_capabilities.retain(|cap| cap != "Sys");
        assert!(matches!(Lib2Image::decode(&no_cap.encode().unwrap()), Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        for wrong in [BUILTIN_NET_TRY_TCP_RECV, u32::MAX] {
            let mut image = Lib2Image::decode(&bytes).unwrap();
            let call = image.code.methods.iter_mut().flat_map(|m| &mut m.code)
                .find(|i| i.op == Op::CallBuiltin && i.imm == BUILTIN_FS_READ_BYTE_RANGE).unwrap();
            call.imm = wrong;
            assert!(registry.load(&image.encode().unwrap()).is_err(), "forged builtin {wrong}");
            assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        }
        let mut table = HostHandleTable::new();
        let bogus = table.insert(HostValue::Int(123), TypeHandle(0));
        let path = table.insert(HostValue::str("unused"), TypeHandle(0));
        let mut host = HybridHost::new(&mut table, None, None);
        assert!(host.call_builtin(BUILTIN_FS_READ_BYTE_RANGE, &[BcValue::Ref(bogus), BcValue::I64(-1), BcValue::I64(1)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_READ_BYTE_RANGE, &[BcValue::Ref(0), BcValue::I64(-1), BcValue::I64(1)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_READ_BYTE_RANGE, &[BcValue::Ref(path), BcValue::I32(-1), BcValue::I64(1)]).is_err());
        let result = host.call_builtin(BUILTIN_FS_READ_BYTE_RANGE, &[BcValue::Ref(path), BcValue::I64(-1), BcValue::I64(1)]).unwrap();
        let correct = InlineSum::Result(SumPayload::OwnedBytes, SumPayload::OwnedStr);
        let wrong = InlineSum::Result(SumPayload::OwnedStr, SumPayload::OwnedBytes);
        assert_eq!(host.inline_sum_variant(result, correct.code()).unwrap(), 1);
        assert!(matches!(host.inline_sum_payload(result, correct.code(), 1).unwrap(), BcValue::Ref(_)));
        assert!(host.inline_sum_variant(result, wrong.code()).is_err());
        assert!(host.inline_sum_payload(result, correct.code(), 0).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_held_reader_bridge_refuses_forged_archive_and_host_args() {
        let source = r#"pub fn run() -> int32 {
            const open = Sys.FsOpenByteReader("unused-missing");
            const size = Sys.FsByteReaderSize(0);
            const read = Sys.FsReadByteReaderRange(0, 0, 1);
            const close = Sys.FsCloseByteReader(0);
            if (!Result.IsOk(open) && Result.ErrorOr(size, "") == "InvalidHandle"
                && Result.ErrorOr(read, "") == "InvalidHandle" && Result.ErrorOr(close, "") == "InvalidHandle") { return 1; }
            return 0;
        }"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "held_reader").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let export = summary.exports.iter().find(|name| name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        let mut no_cap = Lib2Image::decode(&bytes).unwrap();
        assert!(no_cap.required_capabilities.iter().any(|cap| cap == "Sys"));
        no_cap.required_capabilities.retain(|cap| cap != "Sys");
        assert!(matches!(Lib2Image::decode(&no_cap.encode().unwrap()), Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        for id in [BUILTIN_FS_OPEN_BYTE_READER, BUILTIN_FS_BYTE_READER_SIZE, BUILTIN_FS_READ_BYTE_READER_RANGE, BUILTIN_FS_CLOSE_BYTE_READER] {
            let mut image = Lib2Image::decode(&bytes).unwrap();
            let call = image.code.methods.iter_mut().flat_map(|m| &mut m.code)
                .find(|i| i.op == Op::CallBuiltin && i.imm == id).unwrap();
            call.imm = u32::MAX;
            assert!(registry.load(&image.encode().unwrap()).is_err());
            assert_eq!(registry.call_export(export, &[]).unwrap(), BcValue::I32(1));
        }
        let mut table = HostHandleTable::new();
        let bogus = table.insert(HostValue::Int(123), TypeHandle(0));
        let mut host = HybridHost::new(&mut table, None, None);
        assert!(host.call_builtin(BUILTIN_FS_OPEN_BYTE_READER, &[BcValue::Ref(bogus)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_OPEN_BYTE_READER, &[BcValue::Ref(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_BYTE_READER_SIZE, &[BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_CLOSE_BYTE_READER, &[BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_READ_BYTE_READER_RANGE, &[BcValue::I64(0), BcValue::I32(0), BcValue::I64(1)]).is_err());
        let result = host.call_builtin(BUILTIN_FS_READ_BYTE_READER_RANGE, &[BcValue::I64(0), BcValue::I64(0), BcValue::I64(1)]).unwrap();
        let correct = InlineSum::Result(SumPayload::OwnedBytes, SumPayload::OwnedStr);
        let wrong = InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr);
        assert_eq!(host.inline_sum_variant(result, correct.code()).unwrap(), 1);
        assert!(matches!(host.inline_sum_payload(result, correct.code(), 1).unwrap(), BcValue::Ref(_)));
        assert!(host.inline_sum_variant(result, wrong.code()).is_err());
        assert!(host.inline_sum_payload(result, correct.code(), 0).is_err());
    }

    #[cfg(any(all(target_os="linux",target_arch="x86_64"),all(target_os="macos",target_arch="aarch64")))]
    #[test]
    fn checked_private_held_reader_bridge_rejects_forged_capability_and_carriers() {
        let source=r#"pub fn run()->int32 {
            const validate=Sys.FsByteReaderValidatePrivate(0);
            const read=Sys.FsReadPrivateByteReader(0,16);
            if(Result.ErrorOr(validate,"")=="InvalidHandle"&&Result.ErrorOr(read,"")=="InvalidHandle"){return 1;}
            return 0;
        }"#;
        let project=crate::driver::build_sources("main.wang",&[("main.wang".into(),source.into())]).unwrap();
        let (_,bytes,report)=crate::hybrid::build::build_lib2_project(project,"private_reader").unwrap();
        assert!(report.aot_only.is_empty(),"{report:?}");
        let mut registry=HybridRegistry::new();
        let summary=registry.load(&bytes).unwrap();
        let export=summary.exports.iter().find(|name|name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(1));
        let mut denied=Lib2Image::decode(&bytes).unwrap();
        assert!(denied.required_capabilities.iter().any(|cap|cap=="Sys"));
        denied.required_capabilities.retain(|cap|cap!="Sys");
        assert!(matches!(Lib2Image::decode(&denied.encode().unwrap()),Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        for id in [BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE,BUILTIN_FS_READ_PRIVATE_BYTE_READER] {
            let mut forged=Lib2Image::decode(&bytes).unwrap();
            let call=forged.code.methods.iter_mut().flat_map(|m|&mut m.code)
                .find(|i|i.op==Op::CallBuiltin&&i.imm==id).unwrap();
            call.imm=u32::MAX;
            assert!(registry.load(&forged.encode().unwrap()).is_err());
            assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(1));
        }
        let mut table=HostHandleTable::new();
        let mut host=HybridHost::new(&mut table,None,None);
        assert!(host.call_builtin(BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE,&[BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_READ_PRIVATE_BYTE_READER,&[BcValue::I64(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_READ_PRIVATE_BYTE_READER,&[BcValue::I64(0),BcValue::I32(16)]).is_err());
        let result=host.call_builtin(BUILTIN_FS_READ_PRIVATE_BYTE_READER,&[BcValue::I64(0),BcValue::I64(16)]).unwrap();
        let correct=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
        let wrong=InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr);
        assert_eq!(host.inline_sum_variant(result,correct.code()).unwrap(),1);
        assert!(host.inline_sum_variant(result,wrong.code()).is_err());
    }

    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn secure_random_bridge_rejects_forged_capability_and_carriers() {
        let source=r#"pub fn run()->int32 {
            const result=Crypto.SecureRandomBytes(0);
            if(Result.ErrorOr(result,"")=="InvalidLength"){return 1;}
            return 0;
        }"#;
        let project=crate::driver::build_sources("main.wang",&[("main.wang".into(),source.into())]).unwrap();
        let (_,bytes,report)=crate::hybrid::build::build_lib2_project(project,"secure_random").unwrap();
        assert!(report.aot_only.is_empty(),"{report:?}");
        let mut registry=HybridRegistry::new();
        let summary=registry.load(&bytes).unwrap();
        let export=summary.exports.iter().find(|name|name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(1));
        let mut denied=Lib2Image::decode(&bytes).unwrap();
        assert!(denied.required_capabilities.iter().any(|cap|cap=="Crypto"));
        denied.required_capabilities.retain(|cap|cap!="Crypto");
        assert!(matches!(Lib2Image::decode(&denied.encode().unwrap()),Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        let mut forged=Lib2Image::decode(&bytes).unwrap();
        let call=forged.code.methods.iter_mut().flat_map(|m|&mut m.code)
            .find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_CRYPTO_SECURE_RANDOM_BYTES).unwrap();
        call.imm=u32::MAX;
        assert!(registry.load(&forged.encode().unwrap()).is_err());
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(1));
        let mut table=HostHandleTable::new();
        let mut host=HybridHost::new(&mut table,None,None);
        assert!(host.call_builtin(BUILTIN_CRYPTO_SECURE_RANDOM_BYTES,&[BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_CRYPTO_SECURE_RANDOM_BYTES,&[]).is_err());
        let result=host.call_builtin(BUILTIN_CRYPTO_SECURE_RANDOM_BYTES,&[BcValue::I64(0)]).unwrap();
        let right=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
        let wrong=InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr);
        assert_eq!(host.inline_sum_variant(result,right.code()).unwrap(),1);
        assert!(host.inline_sum_variant(result,wrong.code()).is_err());
        assert!(host.inline_sum_payload(result,right.code(),0).is_err());
    }

    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn ed25519_bridge_rejects_forged_capability_and_carriers() {
        let source=r#"pub fn run()->int32 {
            const result=Crypto.VerifyEd25519(Bytes.New(31),Bytes.New(0),Bytes.New(64));
            if(Result.ErrorOr(result,"")=="InvalidPublicKeyLength"){return 1;}
            return 0;
        }"#;
        let project=crate::driver::build_sources("main.wang",&[("main.wang".into(),source.into())]).unwrap();
        let (_,bytes,report)=crate::hybrid::build::build_lib2_project(project,"ed25519").unwrap();
        assert!(report.aot_only.is_empty(),"{report:?}");
        let mut registry=HybridRegistry::new();
        let summary=registry.load(&bytes).unwrap();
        let export=summary.exports.iter().find(|name|name.ends_with(".run")).unwrap();
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(1));
        let mut denied=Lib2Image::decode(&bytes).unwrap();
        assert!(denied.required_capabilities.iter().any(|cap|cap=="Crypto"));
        denied.required_capabilities.retain(|cap|cap!="Crypto");
        assert!(matches!(Lib2Image::decode(&denied.encode().unwrap()),Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        let mut forged=Lib2Image::decode(&bytes).unwrap();
        let call=forged.code.methods.iter_mut().flat_map(|m|&mut m.code).find(|i|i.op==Op::CallBuiltin&&i.imm==BUILTIN_CRYPTO_VERIFY_ED25519).unwrap();
        call.imm=u32::MAX;
        assert!(registry.load(&forged.encode().unwrap()).is_err());
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(1));
        let mut table=HostHandleTable::new();
        let key=table.insert(HostValue::bytes(vec![0;32]),TypeHandle(0));
        let msg=table.insert(HostValue::bytes(vec![]),TypeHandle(0));
        let sig=table.insert(HostValue::bytes(vec![0;64]),TypeHandle(0));
        let wrong=table.intern_string("not bytes");
        let mut host=HybridHost::new(&mut table,None,None);
        assert!(host.call_builtin(BUILTIN_CRYPTO_VERIFY_ED25519,&[BcValue::Ref(key),BcValue::Ref(msg),BcValue::Ref(wrong)]).is_err());
        assert!(host.call_builtin(BUILTIN_CRYPTO_VERIFY_ED25519,&[BcValue::Ref(key),BcValue::Ref(msg),BcValue::Ref(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_CRYPTO_VERIFY_ED25519,&[BcValue::I64(0),BcValue::Ref(msg),BcValue::Ref(sig)]).is_err());
        assert!(host.call_builtin(BUILTIN_CRYPTO_VERIFY_ED25519,&[BcValue::Ref(key),BcValue::Ref(msg)]).is_err());
        let result=host.call_builtin(BUILTIN_CRYPTO_VERIFY_ED25519,&[BcValue::Ref(key),BcValue::Ref(msg),BcValue::Ref(sig)]).unwrap();
        let right=InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr);
        let wrong_layout=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
        assert_eq!(host.inline_sum_variant(result,right.code()).unwrap(),0);
        assert!(host.inline_sum_variant(result,wrong_layout.code()).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn checked_binary_publication_bridge_rejects_forged_capabilities_and_carriers() {
        let source = r#"pub fn run() -> bool {
            return Json.AsBool(Json.Get(Sys.FsWriteByteBufNewAtomic("unused", b"x"), "ok"));
        }"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "atomic_binary").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut image = Lib2Image::decode(&bytes).unwrap();
        assert!(image.code.methods.iter().flat_map(|m| &m.code).any(|i|
            i.op == Op::CallBuiltin && i.imm == BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC));
        assert!(image.required_capabilities.iter().any(|cap| cap == "Sys"));
        image.required_capabilities.retain(|cap| cap != "Sys");
        assert!(matches!(Lib2Image::decode(&image.encode().unwrap()), Err(crate::hybrid::Lib2Error::InvalidCapabilities(_))));
        let mut table = HostHandleTable::new();
        let path = table.intern_string("unused");
        let wrong = table.intern_string("not bytes");
        let mut host = HybridHost::new(&mut table, None, None);
        assert!(host.call_builtin(BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC, &[BcValue::Ref(path), BcValue::Ref(wrong)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC, &[BcValue::Ref(path), BcValue::Ref(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC, &[BcValue::I64(0), BcValue::Ref(wrong)]).is_err());
    }

    #[test]
    fn scoped_owner_calls_have_verified_stack_maps() {
        use crate::hybrid::bytecode::BUILTIN_OWNER_END_TEMPS;
        let source = r#"
pub fn run() -> int {
    const root = Rc.New(18);
    { const other = root.Clone(); AssertEq(other.Get(), 18); }
    return root.Get();
}
"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "scope").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let lib = Lib2Image::decode(&bytes).unwrap();
        let mut found = HashSet::new();
        for (method, stack) in lib.code.methods.iter().zip(&lib.stackmaps) {
            for (pc, ins) in method.code.iter().enumerate() {
                if ins.op == Op::CallBuiltin && matches!(
                    ins.imm, BUILTIN_OWNER_BIND | BUILTIN_OWNER_RELEASE | BUILTIN_OWNER_END_TEMPS
                ) {
                    let point = stack.at(pc as u32).expect("missing owner safepoint");
                    assert_eq!(point.slots.len(), method.num_regs as usize);
                    if ins.imm != BUILTIN_OWNER_END_TEMPS {
                        assert!(point.slots[ins.b as usize].is_ref());
                        assert!(point.slots[ins.a as usize].is_ref());
                    }
                    found.insert(ins.imm);
                }
            }
        }
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn scoped_owner_global_survives_rebind_and_rejected_candidate() {
        let source = r#"
hot var active: Arc<int> = Arc.New(7);
pub fn publish() -> int {
    { const replacement: Arc<int> = Arc.New(91); active = replacement; }
    return active.Get();
}
pub fn read() -> int { return active.Get(); }
"#;
        let project = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let (_, bytes, report) = crate::hybrid::build::build_lib2_project(project, "scope").unwrap();
        assert!(report.aot_only.is_empty(), "{report:?}");
        let mut registry = HybridRegistry::new();
        let summary = registry.load(&bytes).unwrap();
        let entry = |suffix: &str| summary.exports.iter().find(|e| e.ends_with(suffix)).unwrap().clone();
        let read = entry(".read");
        assert_eq!(registry.call_export(&read, &[]).unwrap(), BcValue::I64(7));
        assert_eq!(registry.call_export(&entry(".publish"), &[]).unwrap(), BcValue::I64(91));
        let next = registry.load(&bytes).unwrap();
        assert!(next.rebound > 0);
        registry.drain_archived();
        assert_eq!(registry.call_export(&read, &[]).unwrap(), BcValue::I64(91));

        let mut bad = Lib2Image::decode(&bytes).unwrap();
        let call = bad.code.methods.iter_mut().flat_map(|m| &mut m.code)
            .find(|i| i.op == Op::CallBuiltin && i.imm == BUILTIN_OWNER_BIND).unwrap();
        call.imm = u32::MAX;
        let count = registry.handle_count();
        assert!(registry.load(&bad.encode().unwrap()).is_err());
        assert_eq!(registry.handle_count(), count);
        assert_eq!(registry.call_export(&read, &[]).unwrap(), BcValue::I64(91));
    }

    #[test]
    fn scalar_invocations_need_no_owner_frame_storage() {
        let mut table = HostHandleTable::new();
        let mut host = HybridHost::new(&mut table, None, None);
        for _ in 0..64 {
            host.enter_owner_frame(false);
        }
        for _ in 0..64 {
            host.leave_owner_frame(&Ok(BcValue::I64(1)));
        }
        assert_eq!(table.owner_frames.capacity(), 0);
    }

    #[test]
    fn rc_option_parameter_and_match_temporaries_require_exact_owner() {
        use crate::hybrid::bytecode::{BUILTIN_RC_OPTION_PARAM_BIND,BUILTIN_OWNER_DEMOTE_TEMP};
        let mut table=HostHandleTable::new();let mut host=HybridHost::new(&mut table,None,None);
        let cell=Rc::new(RefCell::new(HostValue::Int(7)));
        host.enter_owner_frame(false);
        let value=BcValue::Ref(host.handles.insert(HostValue::LocalRcOption(LocalRcOption::Local(cell.clone())),TypeHandle(0)));
        let local=host.call_builtin(BUILTIN_OWNER_BIND,&[value]).unwrap();
        assert_eq!(Rc::strong_count(&cell),2);
        host.enter_owner_frame(false);
        let param=host.call_builtin(BUILTIN_RC_OPTION_PARAM_BIND,&[local]).unwrap();
        assert_ne!(param,local);assert_eq!(Rc::strong_count(&cell),3);
        assert!(host.call_builtin(BUILTIN_OWNER_DEMOTE_TEMP,&[local]).is_err());
        assert_eq!(host.call_builtin(BUILTIN_OWNER_DEMOTE_TEMP,&[param]).unwrap(),param);
        assert!(host.call_builtin(BUILTIN_OWNER_DEMOTE_TEMP,&[param]).is_err());
        let mut registers=[param];host.end_owner_temporaries(&mut registers).unwrap();
        assert_eq!(registers,[BcValue::Ref(0)]);assert_eq!(Rc::strong_count(&cell),2);
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
        let temp=BcValue::Ref(host.handles.insert(HostValue::LocalRcOption(LocalRcOption::Local(cell.clone())),TypeHandle(0)));
        host.begin_counted_parameter_transfer(&[temp,temp]);
        host.enter_owner_frame(false);
        assert_eq!(host.call_builtin(BUILTIN_RC_OPTION_PARAM_BIND,&[temp]).unwrap(),temp);
        let duplicate=host.call_builtin(BUILTIN_RC_OPTION_PARAM_BIND,&[temp]).unwrap();
        assert_ne!(duplicate,temp);
        assert_eq!(Rc::strong_count(&cell),4);
        let invalid=BcValue::Ref(host.handles.insert(HostValue::str("not an option"),TypeHandle(0)));
        assert!(host.call_builtin(BUILTIN_RC_OPTION_PARAM_BIND,&[invalid]).is_err());
        assert!(host.call_builtin(BUILTIN_OWNER_DEMOTE_TEMP,&[local]).is_err());
        host.leave_owner_frame(&Err(VmError::Thrown(BcValue::I64(99))));
        assert_eq!(Rc::strong_count(&cell),2);
        let mut registers=[temp,local,temp];host.clear_retired_parameter_claims(&[temp],&mut registers);
        assert_eq!(registers,[BcValue::Ref(0),local,BcValue::Ref(0)]);
        // A repeated receipt cannot clear even a same-number register.
        let mut repeated=[temp];host.clear_retired_parameter_claims(&[temp],&mut repeated);
        assert_eq!(repeated,[temp]);
        // No direct receipt: e.g. callback or worker boundary, clone rather
        // than stealing a parent's temporary even if the bits match.
        let fresh=BcValue::Ref(host.handles.insert(HostValue::LocalRcOption(LocalRcOption::Local(cell.clone())),TypeHandle(0)));
        host.enter_owner_frame(false);
        let borrowed=host.call_builtin(BUILTIN_RC_OPTION_PARAM_BIND,&[fresh]).unwrap();
        assert_ne!(borrowed,fresh);assert_eq!(Rc::strong_count(&cell),4);
        host.leave_owner_frame(&Err(VmError::Native("operation cancelled".into())));
        assert_eq!(Rc::strong_count(&cell),3);
        // Returned transferred owner escapes to exact parent temp, not a
        // retirement receipt or additional strong count.
        host.begin_counted_parameter_transfer(&[fresh]);
        host.enter_owner_frame(false);
        assert_eq!(host.call_builtin(BUILTIN_RC_OPTION_PARAM_BIND,&[fresh]).unwrap(),fresh);
        host.leave_owner_frame(&Ok(fresh));
        let mut returned=[fresh];host.clear_retired_parameter_claims(&[fresh],&mut returned);
        assert_eq!(returned,[fresh]);assert_eq!(Rc::strong_count(&cell),3);
        host.end_owner_temporaries(&mut returned).unwrap();
        assert_eq!(returned,[BcValue::Ref(0)]);assert_eq!(Rc::strong_count(&cell),2);
        host.leave_owner_frame(&Ok(BcValue::I64(0)));assert_eq!(Rc::strong_count(&cell),1);
    }

    #[test]
    fn exact_narrow_array_width_and_stamp_precede_mutation(){
        use crate::hybrid::bytecode::{BUILTIN_NARROW_ARRAY_NEW,BUILTIN_I8_ARRAY_PUSH,BUILTIN_I8_ARRAY_GET,BUILTIN_I16_ARRAY_PUSH,BUILTIN_I16_ARRAY_GET,BUILTIN_U8_ARRAY_PUSH,BUILTIN_U8_ARRAY_GET,BUILTIN_U16_ARRAY_PUSH,BUILTIN_U16_ARRAY_GET,BUILTIN_SEQ_PUSH_I32};
        let count=Arc::new(std::sync::atomic::AtomicUsize::new(0));let counter=count.clone();
        let natives=Arc::new(Mutex::new(HashMap::from([(MethodHandle(9),RegisteredNative{
            sig:MethodSig::new(vec![],RegType::I64),
            call:Box::new(move|_,_|{counter.fetch_add(1,std::sync::atomic::Ordering::SeqCst);Ok(BcValue::I64(8))})
        })])));
        let mut handles=HostHandleTable::new();let mut host=HybridHost::new(&mut handles,Some(natives),None);
        assert_eq!(host.call_native(MethodHandle(9),&[]).unwrap(),BcValue::I64(8));
        assert!(host.call_builtin(BUILTIN_NARROW_ARRAY_NEW,&[BcValue::I32(33)]).is_err()); // no owner
        let baseline=host.handles.live;
        host.enter_owner_frame(false);
        let mut exact_handles=Vec::new();
        assert!(host.call_builtin(BUILTIN_NARROW_ARRAY_NEW,&[BcValue::I32(34)]).is_err()); // List
        let mut first=None;
        for (code,push,get,min,max) in [(33,BUILTIN_I8_ARRAY_PUSH,BUILTIN_I8_ARRAY_GET,-128,127),
            (49,BUILTIN_I16_ARRAY_PUSH,BUILTIN_I16_ARRAY_GET,-32768,32767),(97,BUILTIN_U8_ARRAY_PUSH,BUILTIN_U8_ARRAY_GET,0,255),(113,BUILTIN_U16_ARRAY_PUSH,BUILTIN_U16_ARRAY_GET,0,65535)]{
            let a=host.call_builtin(BUILTIN_NARROW_ARRAY_NEW,&[BcValue::I32(code)]).unwrap();
            let BcValue::Ref(raw)=a else{panic!("missing exact array");};
            exact_handles.push(raw);
            assert!(host.call_native(MethodHandle(9),&[]).is_err());
            assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),1);
            assert!(host.set_field(0,FieldHandle(0),a).is_err());
            assert!(host.set_global(0,a).is_err());
            for v in [min,max]{host.call_builtin(push,&[a,BcValue::I32(v)]).unwrap();}
            assert!(host.call_builtin(push,&[a,BcValue::I32(min-1)]).is_err());
            assert!(host.call_builtin(push,&[a,BcValue::I32(max+1)]).is_err());
            assert!(host.call_builtin(BUILTIN_SEQ_PUSH_I32,&[a,BcValue::I32(1)]).is_err());
            assert_eq!(host.call_builtin(get,&[a,BcValue::I32(0)]).unwrap(),BcValue::I32(min));
            assert_eq!(host.call_builtin(get,&[a,BcValue::I32(1)]).unwrap(),BcValue::I32(max));
            assert!(host.call_builtin(get,&[a,BcValue::I32(2)]).is_err());
            assert!(host.reject_local_narrow_array_boundary(&[a]).is_err());
            if let Some(old)=first{assert!(host.call_builtin(push,&[old,BcValue::I32(1)]).is_err());}
            else{first=Some(a);}
        }
        let foreign=BcValue::Ref(host.handles.insert(HostValue::array(vec![HostValue::Int(1)]),TypeHandle(0)));
        assert!(host.call_builtin(BUILTIN_I8_ARRAY_GET,&[foreign,BcValue::I32(0)]).is_err());
        let original=BcValue::Ref(exact_handles[0]);
        assert!(host.reject_scoped_callable_suspend().is_err());
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
        for raw in exact_handles{assert!(host.handles.resolve(raw).is_none());}
        assert!(!host.handles.collection_stamps.has_live_narrow_array());
        assert_eq!(host.handles.live,baseline+1); // ordinary foreign array only
        let replacement=BcValue::Ref(host.handles.insert(HostValue::array(vec![HostValue::Int(1)]),TypeHandle(0)));
        assert_ne!(replacement,original);
        assert!(host.call_builtin(BUILTIN_I8_ARRAY_GET,&[original,BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_I8_ARRAY_GET,&[replacement,BcValue::I32(0)]).is_err());
        assert_eq!(host.call_native(MethodHandle(9),&[]).unwrap(),BcValue::I64(8));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),2);
        let live=host.handles.live;
        for code in [33,49,97,113]{
            host.enter_owner_frame(false);
            let a=host.call_builtin(BUILTIN_NARROW_ARRAY_NEW,&[BcValue::I32(code)]).unwrap();
            assert!(host.reject_local_narrow_array_boundary(&[a]).is_err());
            host.leave_owner_frame(&Err(VmError::Native("deliberate failure".into())));
            assert_eq!(host.handles.live,live);
            assert!(!host.handles.collection_stamps.has_live_narrow_array());
        }
        assert_eq!(host.call_native(MethodHandle(9),&[]).unwrap(),BcValue::I64(8));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),3);
    }
    #[test]
    fn narrow_array_launch_refuses_before_fallback_and_retires_owner(){
        use crate::hybrid::bytecode::{run,PoolConst,BUILTIN_NARROW_ARRAY_NEW};
        let unit=CodeUnit{methods:vec![MethodCode{
            sig:MethodSig::new(vec![RegType::Ref],RegType::I64),num_regs:4,
            pool:vec![PoolConst::I64(7)],handlers:Vec::new(),
            code:vec![Instruction::new(Op::Const32,1,0,0,33),
                Instruction::new(Op::CallBuiltin,2,1,1,BUILTIN_NARROW_ARRAY_NEW),
                Instruction::new(Op::TaskLaunch,3,0,1,2),
                Instruction::new(Op::Const64,1,0,0,0),
                Instruction::new(Op::Ret,1,1,0,0)]
        }]};
        let natives=HashMap::new();let fields=HashMap::new();
        let ctx=VerifyContext{natives:&natives,fields:&fields};
        let mut handles=HostHandleTable::new();let mut host=HybridHost::new(&mut handles,None,None);
        // The worker operand is deliberately never resolved: the actual
        // stamped array argument must reject before spawn or lazy fallback.
        let error=run(&unit,0,&[BcValue::Ref(9)],&mut host,&ctx).unwrap_err();
        assert!(format!("{error:?}").contains("E_NARROW_ARRAY"),"{error:?}");
        assert_eq!(host.handles.live,0);
        assert!(!host.handles.collection_stamps.has_live_narrow_array());
        assert_eq!(host.handles.owner_depth,0);
    }
    #[test]
    fn unsigned_sequence_requires_descriptor_and_preserves_high_bits(){
        use crate::hybrid::bytecode::{BUILTIN_U64_SEQ_NEW,BUILTIN_U64_SEQ_PUSH,BUILTIN_U64_SEQ_GET};
        let mut handles=HostHandleTable::new();
        let mut host=HybridHost::new(&mut handles,None,None);
        let seq=host.call_builtin(BUILTIN_U64_SEQ_NEW,&[BcValue::I32(145)]).unwrap();
        let list=host.call_builtin(BUILTIN_U64_SEQ_NEW,&[BcValue::I32(146)]).unwrap();
        assert!(host.call_builtin(BUILTIN_U64_SEQ_NEW,&[BcValue::I32(147)]).is_err());
        assert!(host.call_builtin(BUILTIN_U64_SEQ_NEW,&[BcValue::I32(81)]).is_err());
        assert!(host.call_builtin(BUILTIN_SEQ_PUSH_I64,&[seq,BcValue::I64(-1)]).is_err());
        assert!(host.call_builtin(BUILTIN_U64_SEQ_PUSH,&[seq,BcValue::I32(-1)]).is_err());
        for bits in [i64::MIN,-1,0]{
            host.call_builtin(BUILTIN_U64_SEQ_PUSH,&[seq,BcValue::I64(bits)]).unwrap();
        }
        let BcValue::Ref(handle)=seq else{panic!()};
        let Some(HostValue::Array(items))=host.handles.resolve(handle)else{panic!()};
        assert!(matches!(items.borrow().as_slice(),[HostValue::UInt(9223372036854775808),HostValue::UInt(u64::MAX),HostValue::UInt(0)]));
        assert_eq!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[seq,BcValue::I32(1)]).unwrap(),BcValue::I64(-1));
        assert_eq!(host.call_builtin(BUILTIN_COLLECTION_LEN,&[seq]).unwrap(),BcValue::I32(3));
        assert!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[seq,BcValue::I32(-1)]).is_err());
        assert!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[seq,BcValue::I32(3)]).is_err());
        assert!(host.call_builtin(BUILTIN_SEQ_GET_I64,&[seq,BcValue::I32(0)]).is_err());
        let ordinary=BcValue::Ref(host.handles.insert(HostValue::array(vec![HostValue::UInt(u64::MAX)]),TypeHandle(0)));
        assert!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[ordinary,BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_U64_SEQ_PUSH,&[ordinary,BcValue::I64(-1)]).is_err());
        assert!(host.call_builtin(crate::hybrid::bytecode::BUILTIN_TYPED_COLLECTION_ERASE,&[seq,BcValue::I32(145)]).is_err());
        host.call_builtin(BUILTIN_U64_SEQ_PUSH,&[list,BcValue::I64(-1)]).unwrap();
        assert_eq!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[list,BcValue::I32(0)]).unwrap(),BcValue::I64(-1));
        let backing=host.handles.resolve(handle).unwrap().clone();
        let mut foreign_table=HostHandleTable::new();
        let mut foreign=HybridHost::new(&mut foreign_table,None,None);
        let foreign_ref=BcValue::Ref(foreign.handles.insert(backing,TypeHandle(0)));
        assert!(foreign.call_builtin(BUILTIN_U64_SEQ_GET,&[foreign_ref,BcValue::I32(0)]).is_err());
        assert!(foreign.call_builtin(BUILTIN_U64_SEQ_PUSH,&[foreign_ref,BcValue::I64(7)]).is_err());
        assert!(host.handles.remove(handle));
        let replacement=BcValue::Ref(host.handles.insert(HostValue::array(vec![HostValue::UInt(7)]),TypeHandle(0)));
        assert_ne!(replacement,seq);
        assert!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[seq,BcValue::I32(0)]).is_err());
        assert!(host.call_builtin(BUILTIN_U64_SEQ_PUSH,&[seq,BcValue::I64(9)]).is_err());
        assert!(host.call_builtin(BUILTIN_U64_SEQ_GET,&[replacement,BcValue::I32(0)]).is_err());
    }

    #[test]
    fn scoped_owners_keep_aliases_once_across_suspension_and_drop_on_cancel() {
        let mut table = HostHandleTable::new();
        let mut host = HybridHost::new(&mut table, None, None);
        host.enter_owner_frame(false);
        let value = Arc::new(Mutex::new(crate::value::Shared::from_value(&HostValue::Int(97)).unwrap()));
        let handle = host.handles.insert(HostValue::Arc(value.clone()), TypeHandle(0));
        let bound = host.call_builtin(BUILTIN_OWNER_BIND, &[BcValue::Ref(handle)]).unwrap();
        let frame = serialize_wbc_regs(&mut host, crate::hybrid::bytecode::WbcSuspend {
            channel_wait:None,
            pins: vec![],
            pc: 2,
            target: 3,
            regs: vec![bound, bound],
        }).unwrap();
        assert_eq!(frame.shared.len(), 1);
        assert_eq!(frame.owners, vec![(0, true)]);
        assert_eq!(Arc::strong_count(&value), 2);
        drop(frame);
        assert_eq!(Arc::strong_count(&value), 1);
        assert_eq!(table.live(), 0);
    }

    #[test]
    fn nested_cooperative_view_retirement_keeps_return_and_hidden_aliases(){
        let mut table=HostHandleTable::new();
        let mut host=HybridHost::new(&mut table,None,None);
        host.enter_owner_frame(false);
        let owner=host.handles.insert(HostValue::bytes(vec![65,66]),TypeHandle(0));
        let make=|host:&mut HybridHost<'_>|{
            let Some(HostValue::Bytes(data))=host.handles.resolve(owner)else{panic!("bytes")};
            let view=HostValue::memview(data.clone(),0,1);
            host.handles.insert(view,TypeHandle(0))
        };
        host.enter_owner_frame(false);
        let dead=make(&mut host);
        // Synthetic exact creation receipt; ordinary non-cooperative insertion
        // itself does not install one.
        assert!(host.handles.owner_frames.last().is_none_or(|f|f.cooperative_views.is_empty()));
        host.handles.active_owners().cooperative_views.push(dead);
        host.leave_owner_frame(&Ok(BcValue::I64(1)));
        assert!(host.handles.resolve(dead).is_none());
        assert!(host.can_suspend_regs(&[BcValue::Ref(owner)]));
        host.enter_owner_frame(false);
        let returned=make(&mut host);
        host.handles.active_owners().cooperative_views.push(returned);
        host.leave_owner_frame(&Ok(BcValue::Ref(returned)));
        assert!(host.handles.resolve(returned).is_some());
        assert!(!host.can_suspend_regs(&[BcValue::Ref(returned)]));
        host.enter_owner_frame(false);
        let hidden=make(&mut host);
        let alias=host.handles.resolve(hidden).unwrap().clone();
        host.handles.active_owners().cooperative_views.push(hidden);
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
        assert!(host.handles.resolve(hidden).is_some());
        assert!(!host.can_suspend_regs(&[BcValue::Ref(owner)]));
        drop(alias);
        host.enter_owner_frame(false);
        let ordinary=make(&mut host);
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
        assert!(host.handles.resolve(ordinary).is_some());
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
    }

    #[test]
    fn scoped_owners_reject_borrowed_stale_and_duplicate_release() {
        let mut table = HostHandleTable::new();
        let value = Rc::new(RefCell::new(HostValue::Int(9)));
        let pin = table.insert_pinned(HostValue::Rc(value.clone()), TypeHandle(0));
        let mut host = HybridHost::new(&mut table, None, None);
        host.enter_owner_frame(false);
        let pinned = BcValue::Ref(pin);
        assert!(host.call_builtin(BUILTIN_OWNER_RELEASE, &[pinned]).is_err());
        let first = host.call_builtin(BUILTIN_OWNER_BIND, &[pinned]).unwrap();
        assert_ne!(first, pinned);
        host.enter_owner_frame(false);
        assert!(host.call_builtin(BUILTIN_OWNER_RELEASE, &[first]).is_err());
        let nested = host.call_builtin(BUILTIN_OWNER_BIND, &[first]).unwrap();
        assert_ne!(first, nested);
        host.leave_owner_frame(&Err(VmError::NullReference));
        assert_eq!(Rc::strong_count(&value), 3);
        host.call_builtin(BUILTIN_OWNER_RELEASE, &[first]).unwrap();
        assert!(host.call_builtin(BUILTIN_OWNER_RELEASE, &[first]).is_err());
        let second = host.call_builtin(BUILTIN_OWNER_BIND, &[pinned]).unwrap();
        assert_ne!(second, first);
        assert!(host.call_builtin(BUILTIN_OWNER_RELEASE, &[first]).is_err());
        assert_eq!(Rc::strong_count(&value), 3);
        host.leave_owner_frame(&Ok(BcValue::I64(0)));
        assert_eq!(Rc::strong_count(&value), 2);
        assert!(table.is_pinned(pin));
        assert_eq!(table.live(), 1);
    }

    #[test]
    fn handle_table_generation_rejects_stale_and_reuses_slots() {
        fn eq(v: Option<&HostValue>, expect: &HostValue) -> bool {
            v.map(|x| crate::value::values_equal(x, expect))
                .unwrap_or(false)
        }
        let mut table = HostHandleTable::new();
        let a = table.insert(HostValue::Int(1), TypeHandle(1));
        let b = table.insert(HostValue::Int(2), TypeHandle(1));
        assert_ne!(a, 0);
        assert!(eq(table.resolve(a), &HostValue::Int(1)));
        assert_eq!(table.live(), 2);

        assert!(table.remove(a));
        assert!(table.resolve(a).is_none());
        assert!(!table.remove(a));

        // 槽位复用：新句柄复用下标但代际递增，旧句柄仍失效。
        let c = table.insert(HostValue::Int(3), TypeHandle(2));
        assert!(table.resolve(a).is_none());
        assert!(eq(table.resolve(c), &HostValue::Int(3)));
        assert_eq!(table.live(), 2);
        assert!(table.remove(b));
        assert_eq!(table.live(), 1);
    }

    #[test]
    fn string_constants_are_interned_until_handle_removed() {
        let mut table = HostHandleTable::new();
        let a = table.intern_string("王/WBC");
        let b = table.intern_string("王/WBC");
        assert_eq!(a, b);
        assert!(matches!(table.resolve(a), Some(HostValue::Str(s)) if &**s == "王/WBC"));

        assert!(table.remove(a));
        let c = table.intern_string("王/WBC");
        assert_ne!(a, c);
    }

    #[test]
    fn interned_string_reverse_index_preserves_owner_semantics() {
        fn consistent(table: &HostHandleTable) {
            assert_eq!(table.strings.len(), table.string_keys.len());
            for (key, handle) in &table.strings {
                assert_eq!(
                    table.string_keys.get(handle).map(|s| s.as_ref()),
                    Some(key.as_str())
                );
            }
        }

        let mut table = HostHandleTable::new();
        let first = table.intern_string("first");
        assert_eq!(first, table.intern_string("first"));
        let second = table.intern_string("second");
        let unrelated = table.insert(HostValue::Int(9), TypeHandle(0));
        assert!(table.remove(unrelated));
        consistent(&table);
        assert_eq!(first, table.intern_string("first"));
        assert_eq!(second, table.intern_string("second"));

        // A live host may replace the slot value. Preserve the existing
        // forward cache identity until the exact slot is actually retired.
        let alias = table.resolve(first).unwrap().clone();
        *table.resolve_mut(first).unwrap() = HostValue::Int(17);
        assert_eq!(first, table.intern_string("first"));
        assert!(matches!(table.take(first), Some(HostValue::Int(17))));
        assert!(matches!(alias, HostValue::Str(s) if s.as_ref() == "first"));
        assert!(table.strings.get("first").is_none());
        assert!(table.string_keys.get(&first).is_none());
        let replacement = table.intern_string("first");
        assert_ne!(first, replacement);
        assert!(!table.remove(first));
        assert!(table.take(first).is_none());
        assert_eq!(replacement, table.intern_string("first"));
        consistent(&table);

        // Exercise the existing defensive stale-forward path without
        // fabricating live slots or changing any generation.
        let stale = table.intern_string("stale");
        assert!(table.remove(stale));
        table.strings.insert("stale".into(), stale);
        table.string_keys.insert(stale, Rc::from("stale"));
        let fresh = table.intern_string("stale");
        assert_ne!(stale, fresh);
        assert!(table.string_keys.get(&stale).is_none());
        assert!(!table.remove(stale));
        assert_eq!(fresh, table.intern_string("stale"));
        consistent(&table);

        // Cloned handle tables retain independent maps and shared values.
        let mut snapshot = table.clone();
        assert!(snapshot.remove(second));
        assert_eq!(table.intern_string("second"), second);
        assert_ne!(snapshot.intern_string("second"), second);
        consistent(&table);
        consistent(&snapshot);

        let mut bulk = Vec::new();
        for i in 0..64 {
            let key = format!("dynamic-{i}");
            bulk.push(table.intern_string(&key));
        }
        consistent(&table);
        for h in bulk {
            assert!(table.remove(h));
        }
        consistent(&table);
        assert_eq!(table.intern_string("first"), replacement);

        // Exact existing bulk retirement retains both host pins and
        // ordinary interned handles held by global slots.
        let mut registry = HybridRegistry::new();
        let global = registry.handles_mut().intern_string("global");
        let pinned = registry.register_handle(HostValue::str("host-pin"));
        let temp = registry.handles_mut().intern_string("temporary");
        let entries = [GlobalEntry {
            slot: 0,
            module: 0,
            name: "g".into(),
            reg_type: 3,
            rc_option_nominal: None,
            mutable: false,
            hot: false,
        }];
        let mut storage = GlobalStorage::from_entries(&entries);
        storage.set(0, BcValue::Ref(global)).unwrap();
        registry.globals.insert((1, 1), Arc::new(Mutex::new(storage)));
        assert_eq!(registry.release_handles_unreferenced(&[global, pinned, temp]), 1);
        assert!(registry.handles().resolve(global).is_some());
        assert!(registry.handles().resolve(pinned).is_some());
        assert!(registry.handles().resolve(temp).is_none());
        assert_eq!(registry.handles_mut().intern_string("global"), global);
        assert!(registry.handles().strings.get("temporary").is_none());
        consistent(registry.handles());
        registry.globals.clear();
        assert_eq!(registry.release_handles_unreferenced(&[global, pinned]), 1);
        assert!(registry.handles().resolve(global).is_none());
        assert!(registry.handles().resolve(pinned).is_some());
        assert!(registry.handles().strings.get("global").is_none());
        assert_ne!(registry.handles_mut().intern_string("global"), global);
        consistent(registry.handles());
    }

    #[test]
    fn handles_survive_reload_and_ref_roundtrip() {
        let (bytes, fib, _) = demo_lib();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();

        // reload 前登记一个主 VM 对象引用；reload 不清空句柄表。
        let obj = HostValue::obj(Obj {
            key: "Hero".into(),
            name: "Hero".into(),
            fields: vec![("hp".into(), HostValue::Int(99))],
        });
        let handle = registry.register_handle(obj);
        assert!(registry.resolve_handle(handle).is_some());

        registry.reload_hybrid_for_test(&bytes);
        assert_eq!(registry.handle_count(), 1);
        let back = registry.resolve_handle(handle).unwrap();
        let HostValue::Obj(o) = back else { panic!("handle must map back to object") };
        let hp = o.borrow().get("hp").cloned().unwrap();
        assert!(crate::value::values_equal(&hp, &HostValue::Int(99)));

        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
        registry.release_handle(handle);
        assert_eq!(registry.handle_count(), 0);
    }

    // ---- 跨边界对象调用：传对象进 WBC、字段读写、返回引用 ----

    fn object_field_unit() -> CodeUnit {
        // fn make(v: i64) -> i64 { let o = new Hero; o.hp = v; o.hp }
        CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![RegType::I64], RegType::I64),
                num_regs: 4,
                pool: vec![],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::NewObj, 1, 0, 0, 3), // r1 = new Hero (TypeHandle 3)
                    Instruction::new(Op::IsNull, 2, 1, 0, 0), // r2 = r1 == null
                    Instruction::new(Op::Jz, 2, 0, 0, 5),    // if not null continue
                    Instruction::new(Op::Const32, 3, 0, 0, 0),
                    Instruction::new(Op::Throw, 3, 0, 0, 0),
                    Instruction::new(Op::SetField, 1, 0, 0, 0), // o.hp = v
                    Instruction::new(Op::GetField, 2, 1, 0, 0), // r2 = o.hp
                    Instruction::new(Op::Ret, 2, 1, 0, 0),
                ],
            }],
        }
    }

    #[test]
    fn exact_channel_field_rejects_wrong_owner_kind_width_foreign_and_stale_handles(){
        use crate::driver::build_sources;use crate::hybrid::{build::build_lib2_project,bytecode::*};
        let source="class Holder{Log:Channel<int>;}class Peer{Log:Channel<int>;}pub fn Probe()->int64{const c:Channel<int> = Channel.Create(2);const h=new Holder{Log:c};h.Log.Send(7);return h.Log.Receive();}fn main(){}";
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (image,_,report)=build_lib2_project(checked,"channel-field-guard").unwrap();
        assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
        let symbols=LoadedSymbols::from_image(&image.image);let foreign=LoadedSymbols::from_image(&image.image);
        let owner=image.image.types.iter().find(|t|t.name=="Holder").unwrap().id;
        let peer=image.image.types.iter().find(|t|t.name=="Peer").unwrap().id;
        let field=*symbols.field_names.iter().find(|(_,pair)|pair.0==owner&&pair.1=="Log").unwrap().0;
        let mut handles=HostHandleTable::new();
        let (obj,other,raw,legacy,stale,plain)={let mut host=HybridHost::new(&mut handles,None,Some(&symbols));
            let obj=host.new_object(owner).unwrap();let other=host.new_object(peer).unwrap();
            let raw=host.call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_I64,&[BcValue::I32(2)]).unwrap();
            let legacy=host.call_builtin(BUILTIN_CHANNEL_CREATE,&[BcValue::I32(2)]).unwrap();
            let stale=host.call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_I64,&[BcValue::I32(2)]).unwrap();
            let plain=host.call_builtin(BUILTIN_LIST_NEW,&[]).unwrap();
            host.set_field(obj,field,raw).unwrap();(obj,other,raw,legacy,stale,plain)};
        let foreign_raw=HybridHost::new(&mut handles,None,Some(&foreign)).call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_I64,&[BcValue::I32(2)]).unwrap();
        let BcValue::Ref(stale_id)=stale else{panic!("channel ref")};drop(handles.process_roots.remove(&stale_id));
        assert!(resource::borrow(stale).is_none());
        let BcValue::Ref(raw_id)=raw else{panic!("channel ref")};drop(handles.process_roots.remove(&raw_id));
        // Only the class field pin now keeps the process resource live.
        assert!(resource::borrow(raw).is_some());
        {
            let mut host=HybridHost::new(&mut handles,None,Some(&symbols));
            for wrong in [legacy,foreign_raw,stale,plain,BcValue::I64(7),BcValue::Ref(0)]{
                let err=host.set_field(obj,field,wrong).unwrap_err();assert!(format!("{err:?}").contains("E_CHANNEL_FIELD_IDENTITY"));
            }
            assert!(host.set_field(other,field,raw).is_err());assert!(host.get_field(other,field).is_err());
            let same=host.get_field(obj,field).unwrap();assert_eq!(same,raw);
            assert!(host.call_builtin(BUILTIN_CHANNEL_SEND_I32,&[same,BcValue::I32(7)]).is_err());
            assert!(host.call_builtin(BUILTIN_CHANNEL_SEND_I64,&[same,BcValue::I32(7)]).is_err());
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_LENGTH,&[same]).unwrap(),BcValue::I32(0));
            host.call_builtin(BUILTIN_CHANNEL_SEND_I64,&[same,BcValue::I64(37)]).unwrap();
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_RECEIVE_I64,&[same]).unwrap(),BcValue::I64(37));
        }
        assert!(handles.remove(obj));drop(handles.process_roots.remove(&raw_id));assert!(resource::borrow(raw).is_none());
    }

    #[test]
    fn exact_string_channel_field_rejects_wrong_owner_payload_and_foreign_or_stale_pin(){
        use crate::driver::build_sources;use crate::hybrid::{build::build_lib2_project,bytecode::*};
        let source="class Text{Reply:Channel<string>;}class Peer{Reply:Channel<string>;}class Numeric{Reply:Channel<int64>;}pub fn Probe()->int64{return 7;}fn main(){}";
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (image,_,report)=build_lib2_project(checked,"string-field-guard").unwrap();
        assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
        let symbols=LoadedSymbols::from_image(&image.image);let foreign=LoadedSymbols::from_image(&image.image);
        let owner=image.image.types.iter().find(|t|t.name=="Text").unwrap().id;
        let peer=image.image.types.iter().find(|t|t.name=="Peer").unwrap().id;
        let field=*symbols.field_names.iter().find(|(_,pair)|pair.0==owner&&pair.1=="Reply").unwrap().0;
        let mut handles=HostHandleTable::new();
        let (obj,other,raw,wrong_kind,legacy,stale,text,bytes)={let mut host=HybridHost::new(&mut handles,None,Some(&symbols));
            let obj=host.new_object(owner).unwrap();let other=host.new_object(peer).unwrap();
            let raw=host.call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_STRING,&[BcValue::I32(1)]).unwrap();
            let wrong_kind=host.call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_I64,&[BcValue::I32(1)]).unwrap();
            let legacy=host.call_builtin(BUILTIN_CHANNEL_CREATE,&[BcValue::I32(1)]).unwrap();
            let stale=host.call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_STRING,&[BcValue::I32(1)]).unwrap();
            let text=BcValue::Ref(host.handles.insert(HostValue::str("reply"),TypeHandle(0)));
            let bytes=BcValue::Ref(host.handles.insert(HostValue::bytes(vec![1]),TypeHandle(0)));
            host.set_field(obj,field,raw).unwrap();(obj,other,raw,wrong_kind,legacy,stale,text,bytes)};
        let foreign_raw=HybridHost::new(&mut handles,None,Some(&foreign)).call_builtin(BUILTIN_CHANNEL_CREATE_FIELD_STRING,&[BcValue::I32(1)]).unwrap();
        let BcValue::Ref(stale_id)=stale else{panic!()};drop(handles.process_roots.remove(&stale_id));
        let BcValue::Ref(raw_id)=raw else{panic!()};drop(handles.process_roots.remove(&raw_id));
        assert!(resource::borrow(stale).is_none());assert!(resource::borrow(raw).is_some());
        {
            let mut host=HybridHost::new(&mut handles,None,Some(&symbols));
            for wrong in [wrong_kind,legacy,foreign_raw,stale,text,bytes,BcValue::Ref(0)]{
                assert!(host.set_field(obj,field,wrong).is_err());
            }
            assert!(host.set_field(other,field,raw).is_err());assert!(host.get_field(other,field).is_err());
            let same=host.get_field(obj,field).unwrap();assert_eq!(same,raw);
            for wrong in [bytes,wrong_kind,BcValue::Ref(0),BcValue::I64(7)]{
                assert!(host.call_builtin(BUILTIN_CHANNEL_SEND_REF,&[same,wrong]).is_err());
                assert!(host.call_builtin(BUILTIN_CHANNEL_TRY_SEND_REF,&[same,wrong]).is_err());
            }
            assert!(wbc_channel_send(&wbc_channel_lookup(same).unwrap(),WbcChannelValue::Bytes(vec![1]),true).is_err());
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_LENGTH,&[same]).unwrap(),BcValue::I32(0));
            host.call_builtin(BUILTIN_CHANNEL_SEND_REF,&[same,text]).unwrap();
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_TRY_SEND_REF,&[same,text]).unwrap(),BcValue::I64(0));
            assert!(host.call_builtin(BUILTIN_CHANNEL_RECEIVE_I64,&[same]).is_err());
            assert!(host.call_builtin(BUILTIN_CHANNEL_SELECT,&[same,wrong_kind]).is_err());
            assert!(host.cooperative_channel_receive_i64(&[same],true).is_err());
            assert!(host.call_builtin(BUILTIN_CHANNEL_RECEIVE_OR_REF,&[same,bytes]).is_err());
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_LENGTH,&[same]).unwrap(),BcValue::I32(1));
            let BcValue::Ref(got)=host.call_builtin(BUILTIN_CHANNEL_RECEIVE_REF,&[same]).unwrap()else{panic!()};
            assert!(matches!(host.handles.resolve(got),Some(HostValue::Str(s)) if s.as_ref()=="reply"));
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_RECEIVE_OR_REF,&[same,text]).unwrap(),text);
            host.call_builtin(BUILTIN_CHANNEL_CLOSE,&[same]).unwrap();
            assert_eq!(host.call_builtin(BUILTIN_CHANNEL_TRY_SEND_REF,&[same,text]).unwrap(),BcValue::I64(0));
            assert!(host.call_builtin(BUILTIN_CHANNEL_RECEIVE_REF,&[same]).is_err());
        }
        assert!(handles.remove(obj));drop(handles.process_roots.remove(&raw_id));assert!(resource::borrow(raw).is_none());
    }

    #[test]
    fn ordinary_task_field_exact_pin_foreign_stale_overwrite_and_drop(){
        use crate::driver::build_sources;use crate::hybrid::{build::build_lib2_project,bytecode::*};
        let source=r#"
class Holder{Ticket:Task;}
class Other{Ticket:Task;}
class ReadonlyHolder{readonly Ticket:Task;}
class Untyped{Ticket:int64;}
fn Work(){}
fn FieldWorker(t:Task){const h=new Holder{Ticket:t};const _=h.Ticket.IsDone();}
pub fn WorkerRefused(t:Task)->bool{const worker=Task.Launch(FieldWorker,t);return !worker.Join()&&worker.IsFailed();}
fn Wait(gate:Channel<int64>){for i in 0..1000{if(gate.Len()>0){const _=gate.Receive();return;}Time.SleepMs(1);}Panic("bounded gate timeout");}
pub fn Launch()->Task{return Task.Launch(Work);}
pub fn LaunchWait(gate:Channel<int64>)->Task{return Task.Launch(Wait,gate);}
pub fn Gate()->Channel<int64>{return Channel.Create(1);}
pub fn Open(gate:Channel<int64>){gate.Send(1);}
pub fn JoinTask(t:Task)->bool{return t.Join();}
pub fn Done(t:Task)->bool{return t.IsDone();}
pub fn Deadline()->Task{return Task.AfterMs(1000);}
pub fn TokenTask()->Task{const token=Cancel.Token();return Task.LaunchWith(token,Work);}
pub fn Stop(t:Task)->bool{return t.Cancel();}
fn main(){}
"#;
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (_,bytes,report)=build_lib2_project(checked,"ordinary-task-field").unwrap();
        assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
        let mut reg=HybridRegistry::new();reg.load(&bytes).unwrap();let mut foreign=HybridRegistry::new();foreign.load(&bytes).unwrap();
        let invoke=|r:&mut HybridRegistry,suffix:&str,args:&[BcValue]|{
            let name=r.export_names().into_iter().find(|n|n.ends_with(suffix)).unwrap();r.call_export(&name,args).unwrap()
        };
        let first=invoke(&mut reg,".Launch",&[]);let second=invoke(&mut reg,".Launch",&[]);
        assert_eq!(invoke(&mut reg,".JoinTask",&[first]),BcValue::I64(1));assert_eq!(invoke(&mut reg,".JoinTask",&[second]),BcValue::I64(1));
        assert_eq!(invoke(&mut reg,".WorkerRefused",&[first]),BcValue::I64(1));
        let stale=invoke(&mut reg,".Launch",&[]);assert_eq!(invoke(&mut reg,".JoinTask",&[stale]),BcValue::I64(1));
        let remote=invoke(&mut foreign,".Launch",&[]);assert_eq!(invoke(&mut foreign,".JoinTask",&[remote]),BcValue::I64(1));
        let token_task=invoke(&mut reg,".TokenTask",&[]);assert_eq!(invoke(&mut reg,".JoinTask",&[token_task]),BcValue::I64(1));
        let deadline=invoke(&mut reg,".Deadline",&[]);
        let gate=invoke(&mut reg,".Gate",&[]);let pending=invoke(&mut reg,".LaunchWait",&[gate]);
        let raw=|v|match v{BcValue::Ref(h)=>h,_=>panic!("expected process handle")};
        drop(reg.handles.process_roots.remove(&raw(stale)));assert!(resource::borrow(stale).is_none());
        let symbols=reg.libs.values().next().unwrap().symbols().clone();
        let typ=|name:&str|symbols.types.values().find(|t|t.name==name).unwrap().id;
        let owner=typ("Holder");let other=typ("Other");let readonly=typ("ReadonlyHolder");let untyped=typ("Untyped");
        let field=|ty|*symbols.field_names.iter().find(|(_,row)|row.0==ty&&row.1=="Ticket").unwrap().0;
        let f=field(owner);let rf=field(readonly);let uf=field(untyped);
        let (obj,wrong_obj,plain)={let mut host=HybridHost::new(&mut reg.handles,None,Some(&symbols));
            let obj=host.new_object(owner).unwrap();let wrong_obj=host.new_object(other).unwrap();let plain=host.new_object(untyped).unwrap();
            host.set_field(obj,f,first).unwrap();
            for wrong in [remote,stale,deadline,token_task,gate,BcValue::Ref(0),BcValue::I64(7)]{
                assert!(format!("{:?}",host.set_field(obj,f,wrong).unwrap_err()).contains("E_TASK_FIELD_IDENTITY"));
            }
            assert!(host.set_field(wrong_obj,f,first).is_err());assert!(host.get_field(wrong_obj,f).is_err());
            assert!(host.set_field(plain,uf,first).is_err());
            let sealed=host.new_object(readonly).unwrap();host.set_field(sealed,rf,first).unwrap();
            assert!(host.set_field(sealed,rf,second).is_err());assert_eq!(host.get_field(sealed,rf).unwrap(),first);
            assert!(host.handles.remove(sealed));
            let name=BcValue::Ref(host.handles.intern_string("Ticket"));
            assert_eq!(host.call_builtin(BUILTIN_REFLECT_FIELD_SET_REF,&[BcValue::Ref(obj),name,BcValue::Ref(0)]).unwrap(),BcValue::I64(0));
            assert_eq!(host.get_field(obj,f).unwrap(),first);
            (obj,wrong_obj,plain)
        };
        drop(reg.handles.process_roots.remove(&raw(first)));assert!(resource::borrow(first).is_some());
        {let mut host=HybridHost::new(&mut reg.handles,None,Some(&symbols));host.set_field(obj,f,second).unwrap();}
        assert!(resource::borrow(first).is_none(),"only old field pin retired");
        drop(reg.handles.process_roots.remove(&raw(second)));assert!(resource::borrow(second).is_some());
        {let mut host=HybridHost::new(&mut reg.handles,None,Some(&symbols));host.set_field(obj,f,pending).unwrap();}
        assert!(resource::borrow(second).is_none());assert_eq!(invoke(&mut reg,".Done",&[pending]),BcValue::I64(0));
        assert!(reg.handles.remove(obj));assert!(reg.handles.remove(wrong_obj));assert!(reg.handles.remove(plain));
        // The independent caller pin keeps the pending task running after
        // dropping the field. No implicit cancellation or terminal mutation.
        assert_eq!(invoke(&mut reg,".Done",&[pending]),BcValue::I64(0));
        invoke(&mut reg,".Open",&[gate]);assert_eq!(invoke(&mut reg,".JoinTask",&[pending]),BcValue::I64(1));
        drop(reg.handles.process_roots.remove(&raw(pending)));assert!(resource::borrow(pending).is_none());
        invoke(&mut reg,".Stop",&[deadline]);invoke(&mut reg,".JoinTask",&[deadline]);
    }

    fn symbols_with_hero() -> LoadedSymbols {
        use crate::hybrid::image::{FieldDef, TypeDef, TypeKind, TypeLayout};
        let fields = vec![FieldDef {
            name: "hp".into(),
            ty: TypeRef::I64,
            offset: 0,
            size: 8,
            access: crate::hybrid::image::FieldAccess::Legacy,
        }];
        let types = vec![TypeDef {
            id: TypeHandle(3),
            name: "Hero".into(),
            kind: TypeKind::Struct,
            generic_params: 0,
            fields: fields.clone(),
            interfaces: vec![],
            layout: TypeLayout {
                size_bytes: 8,
                align_bytes: 8,
                ref_offsets: vec![],
            },
            layout_hash: [0u8; 32],
        }];
        let image = WangImage {
            image_id: ImageId(7),
            generation: 1,
            abi_version: 1,
            compiler_abi: 1,
            types,
            methods: vec![],
            exports: vec![],
            imports: vec![],
        };
        LoadedSymbols::from_image(&image)
    }

    #[test]
    fn host_adapter_object_field_roundtrip() {
        let mut handles = HostHandleTable::new();
        let symbols = symbols_with_hero();
        let natives: Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let mut host = HybridHost::new(&mut handles, Some(natives), Some(&symbols));

        let unit = object_field_unit();
        let fields: HashMap<FieldHandle, RegType> =
            [(FieldHandle(0), RegType::I64)].into_iter().collect();
        let natives_map: HashMap<MethodHandle, MethodSig> = HashMap::new();
        let ctx = VerifyContext {
            natives: &natives_map,
            fields: &fields,
        };
        let result = crate::hybrid::bytecode::run(&unit, 0, &[BcValue::I64(99)], &mut host, &ctx)
            .unwrap();
        assert_eq!(result, BcValue::I64(99));
        // new_object 产生的对象留在句柄表内。
        assert_eq!(handles.live(), 1);
    }

    #[test]
    fn wbc_nominal_object_tag_survives_rehydration_and_rejects_forged_or_stale_slots() {
        let mut handles = HostHandleTable::new();
        let mut symbols = symbols_with_hero();
        symbols.types.get_mut(&TypeHandle(3)).unwrap().kind = TypeKind::Class;
        let method = MethodHandle(700);
        symbols.method_names.insert(method, "Hero.read".into());
        symbols.method_owners.insert(method, TypeHandle(3));

        let object = {
            let mut host = HybridHost::new(&mut handles, None, Some(&symbols));
            let created = host.new_object(TypeHandle(3)).unwrap();
            host.handles.resolve(created).unwrap().clone()
        };
        // Rehydration through fields/containers inserts a slot without type
        // metadata. The immutable object tag still supplies the exact owner.
        let rehydrated = handles.insert(object.clone(), TypeHandle(0));
        let forged = handles.insert(object, TypeHandle(4));
        {
            let mut host = HybridHost::new(&mut handles, None, Some(&symbols));
            assert_eq!(host.resolve_virtual(&BcValue::Ref(rehydrated), method).unwrap(), method);
            let error = host.resolve_virtual(&BcValue::Ref(forged), method).unwrap_err();
            assert!(format!("{error:?}").contains("inconsistent object nominal identity"));
        }
        let other_image = symbols_with_hero();
        let mut host = HybridHost::new(&mut handles, None, Some(&other_image));
        let error = host.resolve_virtual(&BcValue::Ref(rehydrated), method).unwrap_err();
        assert!(format!("{error:?}").contains("stale object nominal identity"));
    }

    #[test]
    fn host_adapter_passes_host_object_through_boundary() {
        let mut handles = HostHandleTable::new();
        let symbols = symbols_with_hero();
        // 主 VM 侧已有一个对象，登记句柄后传入 WBC；WBC 读取字段并把引用带回。
        let obj = HostValue::obj(Obj {
            key: "Hero".into(),
            name: "Hero".into(),
            fields: vec![("hp".into(), HostValue::Int(42))],
        });
        let handle = handles.insert(obj, TypeHandle(3));
        let mut host = HybridHost::new(&mut handles, None, Some(&symbols));

        // 直接经适配器读字段：句柄 → 主 VM 对象 → 字段值映射回 WBC。
        let value = host.get_field(handle, FieldHandle(0)).unwrap();
        assert_eq!(value, BcValue::I64(42));

        // 写回主 VM 对象。
        host.set_field(handle, FieldHandle(0), BcValue::I64(77))
            .unwrap();
        let back = handles.resolve(handle).unwrap();
        let HostValue::Obj(o) = back else { panic!() };
        let hp = o.borrow().get("hp").cloned().unwrap();
        assert!(crate::value::values_equal(&hp, &HostValue::Int(77)));
    }

    // ---- 外部原生方法回跳 ----

    #[test]
    fn registered_native_closure_called_from_wbc() {
        let mut registry = HybridRegistry::new();
        let sig = MethodSig::new(vec![RegType::I64], RegType::I64);
        registry
            .register_native(
                MethodHandle(9),
                sig,
                Box::new(|args: &[BcValue], _h| Ok(BcValue::I64(args[0].as_i64_for_test() * 2))),
            )
            .unwrap();

        // fn caller(x: i64) -> i64 { NativeTwice(x) }
        let unit = CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![RegType::I64], RegType::I64),
                num_regs: 2,
                pool: vec![],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::CallNative, 1, 0, 1, 9),
                    Instruction::new(Op::Ret, 1, 1, 0, 0),
                ],
            }],
        };
        let mut natives = HashMap::new();
        natives.insert(
            MethodHandle(9),
            MethodSig::new(vec![RegType::I64], RegType::I64),
        );
        let fields = HashMap::new();
        let ctx = VerifyContext {
            natives: &natives,
            fields: &fields,
        };
        let symbols = LoadedSymbols::default();
        let natives_map = registry.natives.clone();
        let mut host = HybridHost::new(
            &mut registry.handles,
            Some(natives_map),
            Some(&symbols),
        );
        let result = crate::hybrid::bytecode::run(&unit, 0, &[BcValue::I64(21)], &mut host, &ctx)
            .unwrap();
        assert_eq!(result, BcValue::I64(42));
    }

    #[test]
    fn unknown_native_and_field_rejected_by_verifier() {
        let unit = CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![], RegType::Void),
                num_regs: 1,
                pool: vec![],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::CallNative, 0, 0, 0, 42),
                    Instruction::new(Op::Ret, 0, 0, 0, 0),
                ],
            }],
        };
        let natives = HashMap::new();
        let fields = HashMap::new();
        let ctx = VerifyContext {
            natives: &natives,
            fields: &fields,
        };
        let mut handles = HostHandleTable::new();
        let mut host = HybridHost::new(&mut handles, None, None);
        let err = crate::hybrid::bytecode::verify_unit(&unit.methods, &ctx).unwrap_err();
        assert!(matches!(err, BytecodeError::UnknownNative { handle: 42, .. }));

        // 未知字段同样拒绝。
        let field_unit = CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![RegType::Ref], RegType::I64),
                num_regs: 2,
                pool: vec![],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::GetField, 1, 0, 0, 7),
                    Instruction::new(Op::Ret, 1, 1, 0, 0),
                ],
            }],
        };
        let err = crate::hybrid::bytecode::verify_unit(&field_unit.methods, &ctx).unwrap_err();
        assert!(matches!(err, BytecodeError::UnknownField { handle: 7, .. }));
        let _ = &mut host;
    }

    // ---- 异常传播：WBC 错误映射后注册表状态不坏 ----

    #[test]
    fn thrown_error_propagates_and_registry_stays_usable() {
        let (bytes, fib, _) = demo_lib();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();

        // 构造一个必然 Throw 的单元；错误经 run 上抛。
        let unit = CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![], RegType::Void),
                num_regs: 1,
                pool: vec![],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::Const32, 0, 0, 0, 7),
                    Instruction::new(Op::Throw, 0, 0, 0, 0),
                ],
            }],
        };
        let natives = HashMap::new();
        let fields = HashMap::new();
        let ctx = VerifyContext {
            natives: &natives,
            fields: &fields,
        };
        let mut handles = HostHandleTable::new();
        let mut host = HybridHost::new(&mut handles, None, None);
        let err = crate::hybrid::bytecode::run(&unit, 0, &[], &mut host, &ctx).unwrap_err();
        assert!(matches!(err, VmError::Thrown(BcValue::I32(7))));

        // 注册表未被错误弄坏：后续正常调用仍走当前代代码。
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
    }

    // ---- 热更在途帧隔离 ----

    #[test]
    fn archived_old_lib_retained_while_inflight_and_drains_afterward() {
        let (bytes, _, _) = demo_lib();
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        registry.load(&bytes).unwrap();
        assert_eq!(registry.archived_count(), 1);

        // 模拟旧代帧仍在执行：在途计数 > 0 时归档不回收。
        registry.enter_frame();
        registry.drain_archived();
        assert_eq!(registry.archived_count(), 1);

        // 旧代帧退出后归档可回收。
        registry.exit_frame();
        registry.drain_archived();
        assert_eq!(registry.archived_count(), 0);
    }

    impl HybridRegistry {
        fn reload_hybrid_for_test(&mut self, bytes: &[u8]) {
            self.load(bytes).unwrap();
        }
    }

    // 测试辅助：避免在测试里暴露 as_i64 私有访问器。
    trait TestBcValue {
        fn as_i64_for_test(self) -> i64;
    }

    impl TestBcValue for BcValue {
        fn as_i64_for_test(self) -> i64 {
            match self {
                BcValue::I64(v) => v,
                BcValue::I32(v) => v as i64,
                other => panic!("not an int: {other:?}"),
            }
        }
    }
    #[test]
    fn host_builtin_string_and_bytes_ops_match_shared_semantics() {
        use crate::hybrid::bytecode::{
            Instruction, MethodCode, Op, PoolConst, BUILTIN_BYTES_AS_STRING, BUILTIN_BYTES_LEN,
            BUILTIN_STRING_AS_BYTES, BUILTIN_STRING_CONTAINS, BUILTIN_STRING_INDEX_OF,
            BUILTIN_STRING_LEN, BUILTIN_STRING_REPLACE, BUILTIN_STRING_SPLIT,
            BUILTIN_STRING_SUBSTR, BUILTIN_STRING_TO_F64, BUILTIN_STRING_TO_INT,
            BUILTIN_STRING_TO_UPPER, BUILTIN_STRING_TRIM,
        };
        let unit = CodeUnit {
            methods: vec![MethodCode {
                sig: MethodSig::new(vec![], RegType::I32),
                num_regs: 16,
                pool: vec![
                    PoolConst::Str("  wang  ".into()),
                    PoolConst::Str("Wang".into()),
                    PoolConst::Str("\u{738b}WBC".into()),
                ],
                handlers: Vec::new(),
                code: vec![
                    Instruction::new(Op::Const64, 0, 0, 0, 0),
                    Instruction::new(Op::Const64, 1, 0, 0, 1),
                    Instruction::new(Op::CallBuiltin, 2, 0, 1, BUILTIN_STRING_TRIM),
                    Instruction::new(Op::CallBuiltin, 3, 2, 1, BUILTIN_STRING_TO_UPPER),
                    Instruction::new(Op::Mov, 4, 1, 0, 0),
                    Instruction::new(Op::CallBuiltin, 5, 3, 2, BUILTIN_STRING_CONTAINS),
                    Instruction::new(Op::CallBuiltin, 6, 3, 2, BUILTIN_STRING_INDEX_OF),
                    Instruction::new(Op::CallBuiltin, 7, 3, 1, BUILTIN_STRING_LEN),
                    Instruction::new(Op::Const64, 8, 0, 0, 2),
                    Instruction::new(Op::Const32, 9, 0, 0, 1),
                    Instruction::new(Op::Const32, 10, 0, 0, 2),
                    Instruction::new(Op::CallBuiltin, 11, 8, 3, BUILTIN_STRING_SUBSTR),
                    Instruction::new(Op::CallBuiltin, 0, 3, 1, BUILTIN_STRING_AS_BYTES),
                    Instruction::new(Op::CallBuiltin, 12, 0, 1, BUILTIN_BYTES_LEN),
                    Instruction::new(Op::CallBuiltin, 13, 0, 1, BUILTIN_BYTES_AS_STRING),
                    Instruction::new(Op::Ret, 7, 1, 0, 0),
                ],
            }],
        };
        let natives = HashMap::new();
        let fields = HashMap::new();
        let ctx = VerifyContext { natives: &natives, fields: &fields };
        let mut handles = HostHandleTable::new();
        let mut host = HybridHost::new(&mut handles, None, None);
        let result = crate::hybrid::bytecode::run(&unit, 0, &[], &mut host, &ctx).unwrap();
        assert_eq!(result, BcValue::I32(4));

        let mut handles = HostHandleTable::new();
        let s = handles.intern_string("a,b,c");
        let sep = handles.intern_string(",");
        let split = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_STRING_SPLIT, &[BcValue::Ref(s), BcValue::Ref(sep)])
            .unwrap();
        let BcValue::Ref(split_h) = split else { panic!() };
        let HostValue::Array(items) = handles.resolve(split_h).unwrap() else { panic!() };
        assert_eq!(items.borrow().len(), 3);

        let from = handles.intern_string("b");
        let to = handles.intern_string("WBC");
        let mut host = HybridHost::new(&mut handles, None, None);
        let replaced = host
            .call_builtin(BUILTIN_STRING_REPLACE, &[BcValue::Ref(s), BcValue::Ref(from), BcValue::Ref(to)])
            .unwrap();
        let BcValue::Ref(rh) = replaced else { panic!() };
        assert!(matches!(handles.resolve(rh), Some(HostValue::Str(v)) if &**v == "a,WBC,c"));
        let num = handles.intern_string("42");
        let parsed = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_STRING_TO_INT, &[BcValue::Ref(num)])
            .unwrap();
        assert_eq!(parsed, BcValue::I32(42));
        let flt = handles.intern_string(" 1.5 ");
        let parsed = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_STRING_TO_F64, &[BcValue::Ref(flt)])
            .unwrap();
        assert_eq!(parsed, BcValue::F64(1.5));
    }

    #[test]
    fn host_signed_decimal_builtin_and_method_ids_share_checked_source_contract() {
        let routes = [
            (BUILTIN_PARSE_I32, BUILTIN_STRING_TO_INT, "i32", BcValue::I32(i32::MIN), BcValue::I32(i32::MAX), "-2147483648", "2147483647", "2147483648", "-2147483649"),
            (BUILTIN_PARSE_I64, BUILTIN_STRING_TO_I64, "i64", BcValue::I64(i64::MIN), BcValue::I64(i64::MAX), "-9223372036854775808", "9223372036854775807", "9223372036854775808", "-9223372036854775809"),
        ];
        let common_bad = ["", "\u{a0}\u{3000}", "+", "-", "12tail", "12\0", "12\u{feff}", "12\u{200b}", "１２", "1\u{202f}2", "1_000", "0x10"];
        let mut handles = HostHandleTable::new();
        for (builtin, method, width, min, max, min_text, max_text, over, under) in routes {
            for id in [builtin, method] {
                for (input, expected) in [
                    (format!("\u{85}\u{1680}\u{202f}{min_text}\u{3000}"), min),
                    (format!(" \t+{max_text}\r\n"), max),
                ] {
                    let arg = handles.intern_string(&input);
                    assert_eq!(HybridHost::new(&mut handles, None, None).call_builtin(id, &[BcValue::Ref(arg)]).unwrap(), expected);
                }
                for input in common_bad.into_iter().chain([over, under]) {
                    let arg = handles.intern_string(input);
                    let error = HybridHost::new(&mut handles, None, None).call_builtin(id, &[BcValue::Ref(arg)]).unwrap_err();
                    assert!(matches!(error, VmError::Native(ref message) if *message == format!("cannot parse `{input}` as {width}")), "{error:?}");
                }
            }
        }
    }

    #[test]
    fn list_range_descriptor_and_bounds_refuse_before_mutation() {
        use crate::hybrid::bytecode::*;
        use crate::ir::ListRangeLane;
        use crate::types::{InlineSum, InlineVariant, SumPayload};
        let mut handles = HostHandleTable::new();
        let call = |handles: &mut HostHandleTable, id, args: &[BcValue]| {
            HybridHost::new(handles, None, None).call_builtin(id, args)
        };
        let dst = call(&mut handles, BUILTIN_LIST_NEW, &[]).unwrap();
        let src = call(&mut handles, BUILTIN_LIST_NEW, &[]).unwrap();
        call(&mut handles, BUILTIN_SEQ_PUSH_I32, &[dst, BcValue::I32(7)]).unwrap();
        let text = BcValue::Ref(handles.intern_string("text"));
        call(&mut handles, BUILTIN_SEQ_PUSH_REF, &[src, text]).unwrap();
        assert!(call(&mut handles, BUILTIN_LIST_INSERT_RANGE, &[dst, BcValue::I32(0), src, BcValue::I32(1)]).is_err());
        assert!(call(&mut handles, BUILTIN_LIST_REMOVE_RANGE, &[dst, BcValue::I32(0), BcValue::I32(2), BcValue::I32(1)]).is_err());
        assert!(call(&mut handles, BUILTIN_LIST_GET_RANGE, &[dst, BcValue::I32(-1), BcValue::I32(1), BcValue::I32(1)]).is_err());
        assert!(call(&mut handles, BUILTIN_LIST_LAST_INDEX_OF_BASE + 1, &[dst, BcValue::I32(7), BcValue::I32(0)]).is_err());
        assert_eq!(call(&mut handles, BUILTIN_COLLECTION_LEN, &[dst]).unwrap(), BcValue::I32(1));
        assert_eq!(call(&mut handles, BUILTIN_SEQ_GET_I32, &[dst, BcValue::I32(0)]).unwrap(), BcValue::I32(7));

        let layout = InlineSum::Option(SumPayload::OwnedStr);
        let wrong_layout = InlineSum::Option(SumPayload::OwnedBytes);
        let payload = HostValue::str("owned");
        let owned = HostValue::sum_value(layout, InlineVariant::Some, Some(&payload)).unwrap();
        let wrong = HostValue::sum_value(wrong_layout, InlineVariant::None, None).unwrap();
        let owned = BcValue::Ref(handles.insert(owned, TypeHandle(0)));
        let wrong = BcValue::Ref(handles.insert(wrong, TypeHandle(0)));
        let left = call(&mut handles, BUILTIN_LIST_NEW, &[]).unwrap();
        let right = call(&mut handles, BUILTIN_LIST_NEW, &[]).unwrap();
        call(&mut handles, BUILTIN_SEQ_PUSH_REF, &[left, owned]).unwrap();
        call(&mut handles, BUILTIN_SEQ_PUSH_REF, &[right, wrong]).unwrap();
        let desc = BcValue::I32(ListRangeLane::Owned(layout).code() as i32);
        assert!(call(&mut handles, BUILTIN_LIST_INSERT_RANGE, &[left, BcValue::I32(0), right, desc]).is_err());
        assert_eq!(call(&mut handles, BUILTIN_COLLECTION_LEN, &[left]).unwrap(), BcValue::I32(1));
        assert_eq!(call(&mut handles, BUILTIN_LIST_LAST_INDEX_OF_BASE + 5, &[left, owned, desc]).unwrap(), BcValue::I32(0));
    }

    #[test]
    fn certified_collection_forgery_cannot_mint_identity_poison_or_escalate_readonly(){
        use crate::hybrid::bytecode::*;
        use crate::{ir::erased_collection::Descriptor,types::{Type,IntTy}};
        let tag=|ty:Type|BcValue::I32(i32::from(Descriptor::of(&ty).unwrap().code()));
        let int=Type::Int(IntTy::I32);let wide=Type::Int(IntTy::I64);
        let narrow=tag(Type::List(Box::new(int.clone())));let other=tag(Type::List(Box::new(wide)));
        let readonly=tag(Type::ReadOnlyList(Box::new(int)));
        let mut handles=HostHandleTable::new();
        let call=|handles:&mut HostHandleTable,id,args:&[BcValue]|HybridHost::new(handles,None,None).call_builtin(id,args);
        let plain=call(&mut handles,BUILTIN_LIST_NEW,&[]).unwrap();
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_ERASE,&[plain,narrow]).is_err());
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_RESTORE,&[plain,narrow]).is_err());
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_NEW,&[BcValue::I32(0)]).is_err());
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_NEW,&[readonly]).is_err());
        let owner=call(&mut handles,BUILTIN_TYPED_COLLECTION_NEW,&[narrow]).unwrap();
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_ERASE,&[owner,other]).is_err(),"empty same-layout owner cannot be retyped");
        assert!(call(&mut handles,BUILTIN_SEQ_PUSH_I64,&[owner,BcValue::I64(7)]).is_err());
        assert!(call(&mut handles,BUILTIN_SEQ_PUSH_BOOL,&[owner,BcValue::I64(1)]).is_err());
        assert_eq!(call(&mut handles,BUILTIN_COLLECTION_LEN,&[owner]).unwrap(),BcValue::I32(0));
        call(&mut handles,BUILTIN_SEQ_PUSH_I32,&[owner,BcValue::I32(7)]).unwrap();
        let erased=call(&mut handles,BUILTIN_TYPED_COLLECTION_ERASE,&[owner,narrow]).unwrap();
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_RESTORE,&[erased,other]).is_err());
        let view=call(&mut handles,BUILTIN_TYPED_COLLECTION_RESTORE,&[erased,readonly]).unwrap();
        assert_eq!(call(&mut handles,BUILTIN_SEQ_GET_I32,&[view,BcValue::I32(0)]).unwrap(),BcValue::I32(7));
        assert!(call(&mut handles,BUILTIN_SEQ_SET_I32,&[view,BcValue::I32(0),BcValue::I32(9)]).is_err());
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_ERASE,&[view,narrow]).is_err());
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_RESTORE,&[view,narrow]).is_err());
        let alias=call(&mut handles,BUILTIN_TYPED_COLLECTION_RESTORE,&[erased,narrow]).unwrap();
        call(&mut handles,BUILTIN_SEQ_SET_I32,&[alias,BcValue::I32(0),BcValue::I32(11)]).unwrap();
        assert_eq!(call(&mut handles,BUILTIN_SEQ_GET_I32,&[owner,BcValue::I32(0)]).unwrap(),BcValue::I32(11));
        assert_eq!(call(&mut handles,BUILTIN_SEQ_GET_I32,&[view,BcValue::I32(0)]).unwrap(),BcValue::I32(11));
        // Native registered callbacks receive a mutable handle table. The
        // scoped certificate has no external callback or task/field/global
        // ownership transfer contract, so deny before dispatch/storage.
        let count=Arc::new(std::sync::atomic::AtomicUsize::new(0));let counter=count.clone();
        let natives=Arc::new(Mutex::new(HashMap::from([(MethodHandle(9),RegisteredNative{
            sig:MethodSig::new(vec![RegType::Ref],RegType::I64),
            call:Box::new(move|_,_|{counter.fetch_add(1,std::sync::atomic::Ordering::SeqCst);Ok(BcValue::I64(7))})
        })])));
        let mut host=HybridHost::new(&mut handles,Some(natives),None);
        for value in [owner,erased,view,alias]{
            let error=host.call_native(MethodHandle(9),&[value]).unwrap_err();assert!(format!("{error:?}").contains("E_ANY_COLLECTION_IDENTITY"));
            assert!(format!("{:?}",host.set_global(0,value).unwrap_err()).contains("E_ANY_COLLECTION_IDENTITY"));
            assert!(format!("{:?}",host.set_field(0,FieldHandle(0),value).unwrap_err()).contains("E_ANY_COLLECTION_IDENTITY"));
            let unit=CodeUnit{methods:Vec::new()};assert!(host.spawn_task(9,vec![value],None,&unit,&HashMap::new(),false).is_none());
        }
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),0);
        assert_eq!(host.call_native(MethodHandle(9),&[plain]).unwrap(),BcValue::I64(7));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),1);
        drop(host);
        if let BcValue::Ref(handle)=erased{assert!(handles.remove(handle));}
        assert!(call(&mut handles,BUILTIN_TYPED_COLLECTION_RESTORE,&[erased,narrow]).is_err());
    }

    #[test]
    fn set_bulk_queue_fallback_reject_malformed_reference_before_mutation() {
        use crate::hybrid::bytecode::*;
        let mut handles = HostHandleTable::new();
        let call = |handles: &mut HostHandleTable, id, args: &[BcValue]| {
            HybridHost::new(handles, None, None).call_builtin(id, args)
        };
        let set = call(&mut handles, BUILTIN_SET_NEW, &[]).unwrap();
        let other = call(&mut handles, BUILTIN_SET_NEW, &[]).unwrap();
        let foreign = call(&mut handles, BUILTIN_LIST_NEW, &[]).unwrap();
        let word = BcValue::Ref(handles.intern_string("word"));
        call(&mut handles, BUILTIN_SET_ADD_REF, &[other, word]).unwrap();
        call(&mut handles, BUILTIN_SET_ADD_REF, &[other, foreign]).unwrap();
        assert!(call(&mut handles, BUILTIN_SET_ADD_RANGE_BASE, &[set, other]).is_err());
        assert_eq!(call(&mut handles, BUILTIN_COLLECTION_LEN, &[set]).unwrap(), BcValue::I32(0));
        let queue = call(&mut handles, BUILTIN_QUEUE_NEW, &[]).unwrap();
        call(&mut handles, BUILTIN_SEQ_PUSH_REF, &[queue, foreign]).unwrap();
        assert!(call(&mut handles, BUILTIN_QUEUE_DEQUEUE_OR_BASE, &[queue, word]).is_err());
        assert_eq!(call(&mut handles, BUILTIN_COLLECTION_LEN, &[queue]).unwrap(), BcValue::I32(1));
        assert_eq!((BUILTIN_SET_ADD_RANGE_BASE..BUILTIN_QUEUE_FALLBACK_LIMIT)
            .filter(|id| builtin_sig(*id).is_some()).count(), 26);
    }

    #[test]
    fn conditional_map_typed_host_refuses_forged_reference_without_mutation() {
        use crate::hybrid::bytecode::*;
        let mut handles = HostHandleTable::new();
        let map = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_MAP_NEW, &[]).unwrap();
        let foreign = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_LIST_NEW, &[]).unwrap();
        let key = BcValue::Ref(handles.intern_string("key"));
        let val = BcValue::Ref(handles.intern_string("value"));
        let call = |handles: &mut HostHandleTable, id, args: &[BcValue]| {
            HybridHost::new(handles, None, None).call_builtin(id, args)
        };
        assert!(call(&mut handles, BUILTIN_MAP_ADD_IF_ABSENT_BASE, &[map, foreign, val]).is_err());
        assert!(call(&mut handles, BUILTIN_MAP_ADD_IF_ABSENT_BASE, &[map, key, foreign]).is_err());
        assert_eq!(call(&mut handles, BUILTIN_COLLECTION_LEN, &[map]).unwrap(), BcValue::I32(0));
        assert_eq!(call(&mut handles, BUILTIN_MAP_ADD_IF_ABSENT_BASE, &[map, key, val]).unwrap(), BcValue::I64(1));
        assert_eq!(call(&mut handles, BUILTIN_MAP_ADD_IF_ABSENT_BASE, &[map, key, val]).unwrap(), BcValue::I64(0));
        // A raw legacy reference map can contain arbitrary objects. Do not
        // remove or return an incompatible touched slot as a string.
        call(&mut handles, BUILTIN_MAP_SET_REF, &[map, key, foreign]).unwrap();
        assert!(call(&mut handles, BUILTIN_MAP_REMOVE_IF_PRESENT_BASE, &[map, key]).is_err());
        assert!(call(&mut handles, BUILTIN_MAP_GET_OR_INSERT_BASE, &[map, key, val]).is_err());
        assert_eq!(call(&mut handles, BUILTIN_COLLECTION_LEN, &[map]).unwrap(), BcValue::I32(1));
        assert_eq!((BUILTIN_MAP_ADD_IF_ABSENT_BASE..BUILTIN_MAP_CONDITIONAL_LIMIT)
            .filter(|id| builtin_sig(*id).is_some()).count(), 80);
        assert!(builtin_sig(BUILTIN_MAP_ADD_IF_ABSENT_BASE + 15).is_none());
    }

    #[test]
    fn host_builtin_collection_ops_match_shared_semantics() {
        use crate::hybrid::bytecode::{
            BUILTIN_ARRAY_NEW, BUILTIN_COLLECTION_CLEAR, BUILTIN_COLLECTION_LEN,
            BUILTIN_LIST_NEW, BUILTIN_MAP_GET_REF, BUILTIN_MAP_GETOR_REF, BUILTIN_MAP_HAS_REF,
            BUILTIN_MAP_NEW, BUILTIN_MAP_REMOVE_REF, BUILTIN_MAP_SET_REF, BUILTIN_QUEUE_NEW,
            BUILTIN_SEQ_CONTAINS_I64, BUILTIN_SEQ_GET_I64, BUILTIN_SEQ_GET_REF,
            BUILTIN_SEQ_JOIN_REF, BUILTIN_SEQ_POP_I64, BUILTIN_SEQ_POP_REF,
            BUILTIN_SEQ_PUSH_I64, BUILTIN_SEQ_PUSH_REF, BUILTIN_SEQ_SET_I64,
            BUILTIN_SET_ADD_REF, BUILTIN_SET_HAS_REF, BUILTIN_SET_NEW, BUILTIN_SET_REMOVE_REF,
        };
        let mut handles = HostHandleTable::new();
        let call = |handles: &mut HostHandleTable, id, args: &[BcValue]| {
            HybridHost::new(handles, None, None)
                .call_builtin(id, args)
                .unwrap()
        };
        let list = call(&mut handles, BUILTIN_LIST_NEW, &[]);
        let BcValue::Ref(list_h) = list else { panic!() };
        call(&mut handles, BUILTIN_SEQ_PUSH_I64, &[BcValue::Ref(list_h), BcValue::I64(7)]);
        call(&mut handles, BUILTIN_SEQ_PUSH_I64, &[BcValue::Ref(list_h), BcValue::I64(9)]);
        assert_eq!(
            call(&mut handles, BUILTIN_COLLECTION_LEN, &[BcValue::Ref(list_h)]),
            BcValue::I32(2)
        );
        assert_eq!(
            call(&mut handles, BUILTIN_SEQ_GET_I64, &[BcValue::Ref(list_h), BcValue::I32(1)]),
            BcValue::I64(9)
        );
        call(
            &mut handles,
            BUILTIN_SEQ_SET_I64,
            &[BcValue::Ref(list_h), BcValue::I32(0), BcValue::I64(11)],
        );
        assert_eq!(
            call(&mut handles, BUILTIN_SEQ_CONTAINS_I64, &[BcValue::Ref(list_h), BcValue::I64(11)]),
            BcValue::I64(1)
        );
        assert_eq!(
            call(&mut handles, BUILTIN_SEQ_POP_I64, &[BcValue::Ref(list_h)]),
            BcValue::I64(9)
        );
        // 空集合弹出/越界访问拒绝。
        assert_eq!(
            call(&mut handles, BUILTIN_SEQ_POP_I64, &[BcValue::Ref(list_h)]),
            BcValue::I64(11)
        );
        let empty_err = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_SEQ_POP_REF, &[BcValue::Ref(list_h)]);
        assert!(empty_err.is_err());
        let oob = HybridHost::new(&mut handles, None, None)
            .call_builtin(BUILTIN_SEQ_GET_I64, &[BcValue::Ref(list_h), BcValue::I32(5)]);
        assert!(oob.is_err());

        // 引用元素与 join。
        let list2 = call(&mut handles, BUILTIN_LIST_NEW, &[]);
        let BcValue::Ref(list2_h) = list2 else { panic!() };
        let a = handles.intern_string("a");
        let b = handles.intern_string("b");
        call(&mut handles, BUILTIN_SEQ_PUSH_REF, &[BcValue::Ref(list2_h), BcValue::Ref(a)]);
        call(&mut handles, BUILTIN_SEQ_PUSH_REF, &[BcValue::Ref(list2_h), BcValue::Ref(b)]);
        let sep = handles.intern_string("-");
        let joined = call(
            &mut handles,
            BUILTIN_SEQ_JOIN_REF,
            &[BcValue::Ref(list2_h), BcValue::Ref(sep)],
        );
        let BcValue::Ref(jh) = joined else { panic!() };
        assert!(matches!(handles.resolve(jh), Some(HostValue::Str(v)) if &**v == "a-b"));
        let got = call(
            &mut handles,
            BUILTIN_SEQ_GET_REF,
            &[BcValue::Ref(list2_h), BcValue::I32(0)],
        );
        let BcValue::Ref(gh) = got else { panic!() };
        assert!(matches!(handles.resolve(gh), Some(HostValue::Str(v)) if &**v == "a"));

        // map/set/queue 基础语义。
        let map = call(&mut handles, BUILTIN_MAP_NEW, &[]);
        let BcValue::Ref(map_h) = map else { panic!() };
        let k = handles.intern_string("k");
        let v = handles.intern_string("v");
        call(
            &mut handles,
            BUILTIN_MAP_SET_REF,
            &[BcValue::Ref(map_h), BcValue::Ref(k), BcValue::Ref(v)],
        );
        assert_eq!(
            call(&mut handles, BUILTIN_MAP_HAS_REF, &[BcValue::Ref(map_h), BcValue::Ref(k)]),
            BcValue::I64(1)
        );
        let got = call(&mut handles, BUILTIN_MAP_GET_REF, &[BcValue::Ref(map_h), BcValue::Ref(k)]);
        let BcValue::Ref(mh) = got else { panic!() };
        assert!(matches!(handles.resolve(mh), Some(HostValue::Str(v)) if &**v == "v"));
        let missing = handles.intern_string("missing");
        let fallback = handles.intern_string("fb");
        let got = call(
            &mut handles,
            BUILTIN_MAP_GETOR_REF,
            &[BcValue::Ref(map_h), BcValue::Ref(missing), BcValue::Ref(fallback)],
        );
        let BcValue::Ref(mh) = got else { panic!() };
        assert!(matches!(handles.resolve(mh), Some(HostValue::Str(v)) if &**v == "fb"));
        let _ = call(&mut handles, BUILTIN_MAP_REMOVE_REF, &[BcValue::Ref(map_h), BcValue::Ref(k)]);
        assert_eq!(
            call(&mut handles, BUILTIN_MAP_HAS_REF, &[BcValue::Ref(map_h), BcValue::Ref(k)]),
            BcValue::I64(0)
        );
        let set = call(&mut handles, BUILTIN_SET_NEW, &[]);
        let BcValue::Ref(set_h) = set else { panic!() };
        assert_eq!(
            call(&mut handles, BUILTIN_SET_ADD_REF, &[BcValue::Ref(set_h), BcValue::Ref(a)]),
            BcValue::I64(1)
        );
        assert_eq!(
            call(&mut handles, BUILTIN_SET_ADD_REF, &[BcValue::Ref(set_h), BcValue::Ref(a)]),
            BcValue::I64(0)
        );
        assert_eq!(
            call(&mut handles, BUILTIN_SET_HAS_REF, &[BcValue::Ref(set_h), BcValue::Ref(a)]),
            BcValue::I64(1)
        );
        assert_eq!(
            call(&mut handles, BUILTIN_SET_REMOVE_REF, &[BcValue::Ref(set_h), BcValue::Ref(a)]),
            BcValue::I64(1)
        );
        let queue = call(&mut handles, BUILTIN_QUEUE_NEW, &[]);
        let BcValue::Ref(queue_h) = queue else { panic!() };
        call(&mut handles, BUILTIN_SEQ_PUSH_I64, &[BcValue::Ref(queue_h), BcValue::I64(1)]);
        call(&mut handles, BUILTIN_SEQ_PUSH_I64, &[BcValue::Ref(queue_h), BcValue::I64(2)]);
        assert_eq!(
            call(&mut handles, BUILTIN_SEQ_POP_I64, &[BcValue::Ref(queue_h)]),
            BcValue::I64(1)
        );
        let array = call(&mut handles, BUILTIN_ARRAY_NEW, &[]);
        let BcValue::Ref(array_h) = array else { panic!() };
        call(&mut handles, BUILTIN_SEQ_PUSH_I64, &[BcValue::Ref(array_h), BcValue::I64(5)]);
        call(&mut handles, BUILTIN_COLLECTION_CLEAR, &[BcValue::Ref(array_h)]);
        assert_eq!(
            call(&mut handles, BUILTIN_COLLECTION_LEN, &[BcValue::Ref(array_h)]),
            BcValue::I32(0)
        );
    }
    #[test]
    fn malformed_stackmaps_are_rejected_at_load_time() {
        use crate::hybrid::stackmap::{Safepoint, SlotKind, ANY_TYPE};

        let source = "pub fn join(a: string, b: string) -> string { return a + b; }\n\
            fn main() { Io.Println(join(\"a\", \"b\")); }";
        let project = crate::driver::build_sources(
            "main.wang",
            &[("main.wang".into(), source.into())],
        )
        .unwrap();
        let (_, bytes, _) =
            crate::hybrid::build::build_lib2_project(project, "stackmap-demo").unwrap();
        let base = Lib2Image::decode(&bytes).unwrap();
        // Pick a method whose code has a reference-typed register at some pc.
        let method_index = base
            .code
            .methods
            .iter()
            .position(|m| m.num_regs > 0 && m.code.iter().any(|i| i.op == Op::CallBuiltin))
            .expect("demo lib has a method calling a builtin");
        let mc = &base.code.methods[method_index];
        let symbols = LoadedSymbols::from_image(&base.image);
        let ctx = VerifyContext { natives: &symbols.natives, fields: &symbols.fields };
        let types = crate::hybrid::bytecode::verify_method_types(
            &base.code.methods,
            method_index,
            mc,
            &ctx,
        )
        .unwrap();
        let pc = mc
            .code
            .iter()
            .position(|i| i.op == Op::CallBuiltin)
            .unwrap() as u32;
        let mut slots = vec![SlotKind::Dead; mc.num_regs as usize];
        for (r, ty) in types[pc as usize].as_ref().unwrap().iter().enumerate() {
            slots[r] = if *ty == Some(RegType::Ref) {
                SlotKind::Ref(ANY_TYPE)
            } else {
                SlotKind::Scalar
            };
        }
        assert!(slots.iter().any(|s| s.is_ref()), "expected a live ref");

        let mut good = base.clone();
        good.stackmaps[method_index] = StackMap::new(vec![Safepoint { pc, slots: slots.clone() }]).unwrap();
        assert!(LoadedLib::from_image(good.clone()).is_ok());

        // 越界 pc 必须拒绝。
        let mut bad_pc = base.clone();
        bad_pc.stackmaps[method_index] = StackMap::new(vec![Safepoint {
            pc: mc.code.len() as u32,
            slots: slots.clone(),
        }])
        .unwrap();
        assert!(matches!(LoadedLib::from_image(bad_pc), Err(VmModuleError::BadImage(_))));

        // 帧字数与方法寄存器数不一致必须拒绝。
        let mut bad_width = base.clone();
        bad_width.stackmaps[method_index] = StackMap::new(vec![Safepoint {
            pc,
            slots: slots[..slots.len() - 1].to_vec(),
        }])
        .unwrap();
        assert!(matches!(LoadedLib::from_image(bad_width), Err(VmModuleError::BadImage(_))));

        // 引用槽漏标（Dead/Scalar）必须拒绝。
        let ref_reg = slots.iter().position(|s| s.is_ref()).unwrap();
        let mut bad_ref = base.clone();
        let mut wrong = slots.clone();
        wrong[ref_reg] = SlotKind::Dead;
        bad_ref.stackmaps[method_index] =
            StackMap::new(vec![Safepoint { pc, slots: wrong }]).unwrap();
        assert!(matches!(LoadedLib::from_image(bad_ref), Err(VmModuleError::BadImage(_))));

        // 标量槽误标为引用必须拒绝。
        let scalar_reg = slots.iter().position(|s| !s.is_ref()).unwrap();
        let mut bad_scalar = base.clone();
        let mut wrong = slots;
        wrong[scalar_reg] = SlotKind::Ref(ANY_TYPE);
        bad_scalar.stackmaps[method_index] =
            StackMap::new(vec![Safepoint { pc, slots: wrong }]).unwrap();
        assert!(matches!(LoadedLib::from_image(bad_scalar), Err(VmModuleError::BadImage(_))));

        // 缺少必需 safepoint 栈图（包括空栈图）必须在加载期拒绝。
        let mut missing_map = base.clone();
        missing_map.stackmaps[method_index] = StackMap::new(Vec::new()).unwrap();
        assert!(matches!(
            LoadedLib::from_image(missing_map),
            Err(VmModuleError::BadImage(message)) if message.contains("missing required safepoint")
        ));

        // 异常处理器入口/清理 PC 也必须由栈图覆盖。
        let non_safepoint = mc
            .code
            .iter()
            .enumerate()
            .find(|(_, ins)| !ins.op.is_safepoint() && !matches!(ins.op, Op::Nop))
            .map(|(index, _)| index as u32)
            .expect("demo method has a non-safepoint instruction");
        let mut missing_handler = base.clone();
        missing_handler.code.methods[method_index]
            .handlers
            .push(crate::hybrid::bytecode::ExceptionHandler {
                catch_type: u32::MAX,
                try_start: 0,
                try_end: 1,
                handler_pc: non_safepoint,
                cleanup_pc: u32::MAX,
                exception_reg: 0,
            });
        assert!(matches!(
            LoadedLib::from_image(missing_handler),
            Err(VmModuleError::BadImage(message))
                if message.contains("missing required safepoint") && message.contains(&non_safepoint.to_string())
        ));
        let mut bad_catch_type = base.clone();
        bad_catch_type.code.methods[method_index]
            .handlers
            .push(crate::hybrid::bytecode::ExceptionHandler {
                catch_type: 999_999,
                try_start: 0,
                try_end: 1,
                handler_pc: pc,
                cleanup_pc: u32::MAX,
                exception_reg: 0,
            });
        assert!(matches!(
            LoadedLib::from_image(bad_catch_type),
            Err(VmModuleError::BadImage(message)) if message.contains("catch type")
        ));
        let mut missing_cleanup = base.clone();
        missing_cleanup.code.methods[method_index]
            .handlers
            .push(crate::hybrid::bytecode::ExceptionHandler {
                catch_type: u32::MAX,
                try_start: 0,
                try_end: 1,
                handler_pc: pc,
                cleanup_pc: non_safepoint,
                exception_reg: 0,
            });
        assert!(matches!(
            LoadedLib::from_image(missing_cleanup),
            Err(VmModuleError::BadImage(message))
                if message.contains("missing required safepoint") && message.contains(&non_safepoint.to_string())
        ));

        // 栈图不能凭空命名非 safepoint 指令。
        let mut extra_map = base.clone();
        let mut entries = good.stackmaps[method_index].safepoints.clone();
        entries.push(Safepoint {
            pc: non_safepoint,
            slots: vec![SlotKind::Dead; mc.num_regs as usize],
        });
        entries.sort_by_key(|sp| sp.pc);
        extra_map.stackmaps[method_index] = StackMap::new(entries).unwrap();
        assert!(matches!(
            LoadedLib::from_image(extra_map),
            Err(VmModuleError::BadImage(message)) if message.contains("non-safepoint")
        ));
    }

    #[test]
    fn program_section_must_align_with_image_methods() {
        let (bytes, _, _) = demo_lib();
        let lib = Lib2Image::decode(&bytes).unwrap();
        assert!(lib.program.is_some());
        // 正常镜像装载成功并保留程序段描述。
        let loaded = LoadedLib::from_image(lib.clone()).unwrap();
        assert!(loaded.program().is_some());
        // 程序段函数数与镜像不一致时拒绝装载。
        let mut broken = lib;
        broken.program.as_mut().unwrap().functions.pop();
        assert!(matches!(
            LoadedLib::from_image(broken),
            Err(VmModuleError::BadImage(_))
        ));

        // Program exception/resume tables must point inside real method code.
        let mut bad_handler = Lib2Image::decode(&bytes).unwrap();
        bad_handler.program.as_mut().unwrap().exceptions.push(
            crate::hybrid::program::ExceptionTable {
                function: 0,
                handlers: vec![crate::hybrid::program::ExceptionHandler {
                    catch_type: u32::MAX,
                    try_start: 0,
                    try_end: 1,
                    handler_pc: 999,
                    cleanup_pc: u32::MAX,
                }],
            },
        );
        assert!(matches!(
            LoadedLib::from_image(bad_handler),
            Err(VmModuleError::BadImage(message)) if message.contains("exception handler")
        ));

        let mut bad_exception_ref = Lib2Image::decode(&bytes).unwrap();
        bad_exception_ref
            .program
            .as_mut()
            .unwrap()
            .functions[0]
            .exception_table = 0;
        assert!(matches!(
            LoadedLib::from_image(bad_exception_ref),
            Err(VmModuleError::BadImage(message)) if message.contains("exception table")
        ));

        let mut bad_resume = Lib2Image::decode(&bytes).unwrap();
        bad_resume.program.as_mut().unwrap().resumes.push(
            crate::hybrid::program::AsyncResume {
                function: 0,
                await_pc: 999,
                live_slots: vec![],
                result_slot: u8::MAX,
                cancelable: false,
            },
        );
        assert!(matches!(
            LoadedLib::from_image(bad_resume),
            Err(VmModuleError::BadImage(message)) if message.contains("resume await pc")
        ));

        let mut duplicate_resume = Lib2Image::decode(&bytes).unwrap();
        let program = duplicate_resume.program.as_mut().unwrap();
        let first_code = program
            .functions
            .iter()
            .find(|f| f.code_index != u32::MAX)
            .unwrap()
            .clone();
        program.resumes.push(crate::hybrid::program::AsyncResume {
            function: first_code.id,
            await_pc: 0,
            live_slots: vec![0, 0],
            result_slot: u8::MAX,
            cancelable: false,
        });
        assert!(matches!(
            LoadedLib::from_image(duplicate_resume),
            Err(VmModuleError::BadImage(message)) if message.contains("repeats a live slot")
        ));

        let mut bad_regs = Lib2Image::decode(&bytes).unwrap();
        bad_regs.program.as_mut().unwrap().functions[0].num_regs += 1;
        assert!(matches!(
            LoadedLib::from_image(bad_regs),
            Err(VmModuleError::BadImage(message)) if message.contains("registers")
        ));

        let mut bad_table_owner = Lib2Image::decode(&bytes).unwrap();
        let program = bad_table_owner.program.as_mut().unwrap();
        let function = program
            .functions
            .iter()
            .find(|f| f.code_index != u32::MAX)
            .unwrap()
            .clone();
        program.exceptions.push(crate::hybrid::program::ExceptionTable {
            function: function.id,
            handlers: vec![crate::hybrid::program::ExceptionHandler {
                catch_type: u32::MAX,
                try_start: 0,
                try_end: 1,
                handler_pc: 0,
                cleanup_pc: u32::MAX,
            }],
        });
        let other = program
            .functions
            .iter_mut()
            .find(|f| f.id != function.id && f.code_index != u32::MAX)
            .map(|f| f.id);
        if let Some(other) = other {
            program.functions[other as usize].exception_table = program.exceptions.len() as u32 - 1;
            assert!(matches!(
                LoadedLib::from_image(bad_table_owner),
                Err(VmModuleError::BadImage(message)) if message.contains("belongs to function")
            ));
        }

        let mut bad_import = Lib2Image::decode(&bytes).unwrap();
        bad_import.program.as_mut().unwrap().imports.push(
            crate::hybrid::program::ImportEntry {
                index: 0,
                capability: "host.io".into(),
                symbol: "missing".into(),
                signature_hash: 1,
                capability_version: 1,
                target: u32::MAX,
            },
        );
        let mut with_target = bad_import;
        let last = with_target.program.as_mut().unwrap().imports.last_mut().unwrap();
        last.index = 1;
        last.target = 999;
        let err = LoadedLib::from_image(with_target).err();
        assert!(
            matches!(&err, Some(VmModuleError::BadImage(message))
                if message.contains("import 1 target method 999")),
            "{err:?}"
        );
    }

    #[test]
    fn native_slab_dispatch_and_method_fallback() {
        let (bytes, fib, _) = demo_lib();
        let mut decoded = Lib2Image::decode(&bytes).unwrap();
        let fib_handle = decoded
            .image
            .methods
            .iter()
            .find(|m| m.name == "fib")
            .unwrap()
            .handle;
        let target = decoded.target;
        let slab = NativeSlab::new(
            target,
            "avx2, sse4.2",
            "0123456789abcdef",
            vec![0x90; 8],
            vec![crate::hybrid::slab::NativeMethodEntry {
                method: fib_handle,
                symbol: "wang_fib".into(),
                code_offset: 0,
                code_len: 8,
            }],
        )
        .unwrap();
        decoded.set_native_slab(slab).unwrap();
        let slabbed = decoded.encode().unwrap();

        let mut registry = HybridRegistry::new();
        let summary = registry.load(&slabbed).unwrap();
        let image_id = summary.image_id;
        registry
            .register_native(
                fib_handle,
                MethodSig::new(vec![RegType::I64], RegType::I64),
                Box::new(|args: &[BcValue], _h| Ok(BcValue::I64(args[0].as_i64_for_test() + 1000))),
            )
            .unwrap();

        // 未设置宿主上下文：slab 不可用，方法级回退到 WBC。
        assert_eq!(
            registry.resolve_dispatch(image_id, fib_handle),
            Some(ResolvedDispatch::Wbc(
                registry
                    .resolve_lib(image_id)
                    .unwrap()
                    .image()
                    .method_by_handle(fib_handle)
                    .unwrap()
                    .code
                    .unwrap()
                    .method
            ))
        );
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );

        // 上下文匹配：走 native slab 方法槽，调用已注册原生实现。
        registry.set_slab_context(SlabHostContext {
            target,
            cpu_features: "sse4.2,avx2".into(),
            layout_digest: "0123456789abcdef".into(),
        });
        assert_eq!(
            registry.resolve_dispatch(image_id, fib_handle),
            Some(ResolvedDispatch::Native(0))
        );
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(1010)
        );

        // CPU 特性或布局不匹配：回退 WBC。
        registry.set_slab_context(SlabHostContext {
            target,
            cpu_features: "sse4.2".into(),
            layout_digest: "0123456789abcdef".into(),
        });
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
        registry.set_slab_context(SlabHostContext {
            target,
            cpu_features: "sse4.2,avx2".into(),
            layout_digest: "ffffffffffffffff".into(),
        });
        assert_eq!(
            registry.call_export(&fib, &[BcValue::I64(10)]).unwrap(),
            BcValue::I64(55)
        );
    }


    #[test]
    fn worker_task_shares_registered_native_registry() {
        use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let natives: Arc<Mutex<HashMap<MethodHandle, RegisteredNative>>> =
            Arc::new(Mutex::new(HashMap::new()));
        natives.lock().unwrap().insert(
            MethodHandle(9),
            RegisteredNative {
                sig: MethodSig::new(vec![], RegType::I64),
                call: Box::new(move |_args, _handles| {
                    counter.fetch_add(1, AtomicOrdering::SeqCst);
                    Ok(BcValue::I64(7))
                }),
            },
        );
        let unit = CodeUnit {
            methods: vec![
                MethodCode {
                    sig: MethodSig::new(vec![], RegType::I64),
                    num_regs: 5,
                    pool: Vec::new(),
                    handlers: Vec::new(),
                    code: vec![
                        Instruction::new(Op::MakeFn, 1, 0, 0, 100),
                        Instruction::new(Op::TaskLaunch, 2, 1, 0, 0),
                        Instruction::new(Op::Mov, 3, 2, 0, 0),
                        Instruction::new(
                            Op::CallBuiltin,
                            4,
                            3,
                            1,
                            crate::hybrid::bytecode::BUILTIN_TASK_JOIN,
                        ),
                        Instruction::new(Op::Ret, 4, 1, 0, 0),
                    ],
                },
                MethodCode {
                    sig: MethodSig::new(vec![], RegType::I64),
                    num_regs: 1,
                    pool: Vec::new(),
                    handlers: Vec::new(),
                    code: vec![
                        Instruction::new(Op::CallNative, 0, 0, 0, 9),
                        Instruction::new(Op::Ret, 0, 1, 0, 0),
                    ],
                },
            ],
        };
        let mut handles = HostHandleTable::default();
        let symbols = LoadedSymbols::default();
        let mut host = HybridHost::new(&mut handles, Some(natives), Some(&symbols));
        let natives_ctx = HashMap::from([(
            MethodHandle(9),
            MethodSig::new(vec![], RegType::I64),
        )]);
        let fields = HashMap::new();
        let ctx = VerifyContext { natives: &natives_ctx, fields: &fields };
        let method_codes = HashMap::from([(MethodHandle(100), 1u32)]);
        let value = crate::hybrid::bytecode::run_with_methods(
            &unit,
            0,
            &[],
            &mut host,
            &ctx,
            &method_codes,
        )
        .unwrap();
        assert_eq!(value, BcValue::I64(1));
        assert_eq!(calls.load(AtomicOrdering::SeqCst), 1);
    }

    #[test]
    fn task_join_result_and_join_all_builtins_execute_in_wbc() {
        use crate::hybrid::bytecode::{
            run_with_methods, BuiltinSig, CodeUnit, MethodSig, PoolConst, VerifyContext,
            BUILTIN_SEQ_GET_I32, BUILTIN_TASK_JOIN_ALL, BUILTIN_TASK_JOIN_RESULT,
        };
        use crate::types::{InlineSum, SumPayload, SumWidth};

        let layout = InlineSum::Result(
            SumPayload::Signed(SumWidth::W32),
            SumPayload::Signed(SumWidth::W32),
        );
        let layout_code = layout.code();
        let unit = CodeUnit {
            methods: vec![
                MethodCode {
                    sig: MethodSig::new(vec![], RegType::I32),
                    num_regs: 27,
                    pool: vec![PoolConst::I64(i64::from(layout_code))],
                    handlers: Vec::new(),
                    code: vec![
                        Instruction::new(Op::MakeFn, 1, 0, 0, 100),
                        Instruction::new(Op::Const32, 4, 0, 0, 41),
                        Instruction::new(Op::TaskLaunch, 3, 1, 1, 4),
                        Instruction::new(Op::Const64, 5, 0, 0, 0),
                        Instruction::new(Op::Mov, 7, 3, 0, 0),
                        Instruction::new(Op::Mov, 8, 5, 0, 0),
                        Instruction::new(Op::CallBuiltin, 6, 7, 2, BUILTIN_TASK_JOIN_RESULT),
                        Instruction::new(Op::SumPayload, 9, 6, 0, layout_code),
                        Instruction::new(Op::MakeFn, 10, 0, 0, 101),
                        Instruction::new(Op::Const32, 12, 0, 0, 5),
                        Instruction::new(Op::TaskLaunch, 13, 10, 1, 12),
                        Instruction::new(Op::Const32, 14, 0, 0, 7),
                        Instruction::new(Op::TaskLaunch, 15, 10, 1, 14),
                        Instruction::new(Op::Mov, 17, 13, 0, 0),
                        Instruction::new(Op::Mov, 18, 15, 0, 0),
                        Instruction::new(Op::CallBuiltin, 16, 17, 2, BUILTIN_TASK_JOIN_ALL),
                        Instruction::new(Op::Mov, 20, 16, 0, 0),
                        Instruction::new(Op::Const32, 21, 0, 0, 0),
                        Instruction::new(Op::CallBuiltin, 19, 20, 2, BUILTIN_SEQ_GET_I32),
                        Instruction::new(Op::Mov, 22, 16, 0, 0),
                        Instruction::new(Op::Const32, 23, 0, 0, 1),
                        Instruction::new(Op::CallBuiltin, 24, 22, 2, BUILTIN_SEQ_GET_I32),
                        Instruction::new(Op::AddI32, 25, 9, 19, 0),
                        Instruction::new(Op::AddI32, 26, 25, 24, 0),
                        Instruction::new(Op::Ret, 26, 1, 0, 0),
                    ],
                },
                MethodCode {
                    sig: MethodSig::new(vec![RegType::I32], RegType::I32),
                    num_regs: 2,
                    pool: Vec::new(),
                    handlers: Vec::new(),
                    code: vec![
                        Instruction::new(Op::Const32, 1, 0, 0, 1),
                        Instruction::new(Op::AddI32, 0, 0, 1, 0),
                        Instruction::new(Op::Ret, 0, 1, 0, 0),
                    ],
                },
                MethodCode {
                    sig: MethodSig::new(vec![RegType::I32], RegType::I32),
                    num_regs: 1,
                    pool: Vec::new(),
                    handlers: Vec::new(),
                    code: vec![
                        Instruction::new(Op::AddI32, 0, 0, 0, 0),
                        Instruction::new(Op::Ret, 0, 1, 0, 0),
                    ],
                },
            ],
        };
        let mut handles = HostHandleTable::default();
        let mut host = HybridHost::new(&mut handles, None, None);
        let natives = HashMap::new();
        let fields = HashMap::new();
        let ctx = VerifyContext { natives: &natives, fields: &fields };
        let method_codes = HashMap::from([
            (MethodHandle(100), 1u32),
            (MethodHandle(101), 2u32),
        ]);
        let value = run_with_methods(&unit, 0, &[], &mut host, &ctx, &method_codes).unwrap();
        assert_eq!(value, BcValue::I32(66));
    }
    #[test]
    fn any_i64_literal_cache_is_root_local_immutable_and_generation_checked() {
        let mut table=HostHandleTable::new();
        let zero=table.intern_any_i64_literal(0).unwrap();
        let seven=table.intern_any_i64_literal(7).unwrap();
        for _ in 0..129 {
            assert_eq!(table.intern_any_i64_literal(0).unwrap(),zero);
            assert_eq!(table.intern_any_i64_literal(7).unwrap(),seven);
        }
        assert_eq!(table.live(),2);
        assert!(table.resolve_mut(seven).is_none());
        assert!(matches!(table.resolve(seven),Some(HostValue::Int(7))));
        assert!(table.remove(seven));
        assert!(table.resolve(seven).is_none());
        let new=table.intern_any_i64_literal(7).unwrap();
        assert_ne!(new,seven);
        assert_eq!(table.live(),2);
        let mut other=HostHandleTable::new();
        let own=other.insert(HostValue::str("foreign"),TypeHandle(0));
        assert!(matches!(other.resolve(own),Some(HostValue::Str(_))));
        let other_zero=other.intern_any_i64_literal(0).unwrap();
        assert_ne!(other_zero,own);
        assert!(matches!(other.resolve(other_zero),Some(HostValue::Int(0))));
        assert_eq!(other.live(),2);
        assert_eq!(table.intern_any_i64_literal(0).unwrap(),zero);
        assert!(matches!(table.resolve(new),Some(HostValue::Int(7))));
        for value in [i64::MIN,i64::MAX] {
            let h=table.intern_any_i64_literal(value).unwrap();
            assert!(matches!(table.resolve(h),Some(HostValue::Int(v)) if *v==value));
        }
    }

    #[test]
    fn rc_option_global_root_local_lifetime_and_foreign_or_stale_refusal() {
        use crate::driver::build_sources;
        use crate::hybrid::build::build_lib2_project;
        let source=r#"
class Node { n:int32; }
class Other { n:int32; }
var g:Option<Rc<Node>> = Option.None();
var trace:int32=0;
fn hidden()->Option<Rc<Node>>{trace+=10;return g;}
pub fn Fill()->int32{const owner=Rc.New(new Node{n:7});g=owner.Downgrade().Upgrade();trace+=1;return 42;}
pub fn Trace()->int32{return trace;}
fn main(){}
"#;
        let checked=build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        assert!(!checked.functions[ "m0::hidden" ].is_pub);
        let (_,bytes,report)=build_lib2_project(checked,"rc-option-custody").unwrap();
        assert!(report.aot_only.iter().all(|r|r.key.ends_with("::main")),"{:?}",report.aot_only);
        let lib=LoadedLib::decode(&bytes).unwrap();
        let symbols=lib.symbols();
        let (&slot,&nominal)=symbols.rc_option_global_slots.iter().next().unwrap();
        let init=symbols.rc_option_global_init_sites[&slot];
        let set=symbols.rc_option_global_set_sites.iter().find_map(|(&site,&s)|(s==slot&&site!=init).then_some(site)).unwrap();
        let other=lib.image.types.iter().find(|t|t.name=="Other").unwrap().id;
        let same=|ns:Arc<()>,id:TypeHandle| Rc::new(RefCell::new(HostValue::wbc_obj(Obj{key:"fixture".into(),name:"fixture".into(),fields:Vec::new()},ns,id.0)));
        let owner=same(symbols.nominal_namespace.clone(),nominal);
        let weak=Rc::downgrade(&owner);
        let foreign=same(Arc::new(()),nominal);
        let wrong=same(symbols.nominal_namespace.clone(),other);
        let root=Rc::new(RefCell::new(super::super::rc_option_global::RootStorage::new(symbols.nominal_namespace.clone(),&symbols.rc_option_global_slots)));
        let raw=Arc::new(Mutex::new(GlobalStorage::from_entries(lib.globals())));
        let mut handles=HostHandleTable::new();
        let value=handles.insert_pinned(HostValue::LocalRcOption(LocalRcOption::Local(owner.clone())),TypeHandle(0));
        let foreign=handles.insert_pinned(HostValue::LocalRcOption(LocalRcOption::Local(foreign)),TypeHandle(0));
        let wrong=handles.insert_pinned(HostValue::LocalRcOption(LocalRcOption::Local(wrong)),TypeHandle(0));
        let stale=handles.insert_pinned(HostValue::LocalRcOption(LocalRcOption::None),TypeHandle(0));assert!(handles.remove(stale));
        let none=handles.insert_pinned(HostValue::LocalRcOption(LocalRcOption::None),TypeHandle(0));
        assert!(!root.borrow().completed());
        assert!(raw.lock().unwrap().get(slot,RegType::Ref).is_err());
        assert!(raw.lock().unwrap().set(slot,BcValue::Ref(value)).is_err());
        {
            let mut host=HybridHost::new_with_globals(&mut handles,None,Some(symbols),Some(raw),GameRandom::default())
                .with_rc_option_globals(Some(root.clone()));
            host.enter_owner_frame(false);
            assert!(!root.borrow().completed());
            // Helper stores cannot satisfy the required explicit None.
            host.set_global_at(set.0,set.1,slot,BcValue::Ref(value)).unwrap();
            assert!(!root.borrow().completed());
            assert!(host.set_global_at(init.0,init.1,slot,BcValue::Ref(value)).is_err());
            host.set_global_at(init.0,init.1,slot,BcValue::Ref(none)).unwrap();
            assert!(root.borrow_mut().seal());
            assert!(host.set_global_at(init.0,init.1,slot,BcValue::Ref(none)).is_err());
            host.set_global_at(set.0,set.1,slot,BcValue::Ref(value)).unwrap();
            assert!(root.borrow().completed());
            assert_eq!(Rc::strong_count(&owner),3);
            for bad in [BcValue::Ref(foreign),BcValue::Ref(wrong),BcValue::Ref(stale),BcValue::Ref(0),BcValue::I64(7)]{
                assert!(host.set_global_at(set.0,set.1,slot,bad).is_err());assert_eq!(Rc::strong_count(&owner),3);
            }
            let first=host.get_global(slot,RegType::Ref).unwrap();
            let second=host.get_global(slot,RegType::Ref).unwrap();
            assert_ne!(first,second);assert_eq!(Rc::strong_count(&owner),5);
            host.set_global_at(set.0,set.1,slot,BcValue::Ref(none)).unwrap();
            assert_eq!(Rc::strong_count(&owner),4);
            host.leave_owner_frame(&Ok(BcValue::I64(0)));
            assert_eq!(Rc::strong_count(&owner),2);
            host.enter_owner_frame(false);
            host.set_global_at(set.0,set.1,slot,BcValue::Ref(value)).unwrap();
            host.leave_owner_frame(&Ok(BcValue::I64(0)));
        }
        assert!(handles.remove(value));drop(owner);
        assert_eq!(weak.strong_count(),1);
        drop(root);
        assert!(weak.upgrade().is_none());
        // Ordinary actual registry root survives the call and an explicitly
        // refused hot replacement; cold replacement retires only after drain.
        let mut registry=HybridRegistry::new();let installed=registry.load(&bytes).unwrap();
        let export=installed.exports.iter().find(|n|n.ends_with(".Fill")).unwrap();
        assert_eq!(registry.call_export(export,&[]).unwrap(),BcValue::I32(42));
        let trace=installed.exports.iter().find(|n|n.ends_with(".Trace")).unwrap();
        let init=lib.global_init().unwrap();
        let hidden=lib.image.methods.iter().find(|m|m.name=="hidden").unwrap().handle;
        for method in [init,hidden]{
            assert!(registry.call_method_handle(installed.image_id,method,&[]).is_err());
            assert!(registry.call_method_global(method,&[]).is_err());
            assert_eq!(registry.call_export(trace,&[]).unwrap(),BcValue::I32(1));
        }
        let state=registry.rc_option_globals.get(&(installed.image_id,installed.generation)).unwrap();
        let LocalRcOption::Local(held)=state.borrow().get(slot).unwrap() else{panic!("root owner");};
        let weak=Rc::downgrade(&held);drop(held);assert_eq!(weak.strong_count(),1);
        assert!(registry.load(&bytes).is_err());assert_eq!(weak.strong_count(),1);
        registry.load_cold(&bytes).unwrap();assert_eq!(weak.strong_count(),1);
        registry.drain_archived();assert!(weak.upgrade().is_none());
    }

    #[test]
    fn host_handle_lifecycle_listing_and_global_roots() {
        let mut table = HostHandleTable::new();
        let first = table.insert(HostValue::Int(1), TypeHandle(0));
        let second = table.insert(HostValue::Int(2), TypeHandle(0));
        assert_eq!(table.live_handles(), vec![first, second]);
        assert!(table.remove(first));
        assert_eq!(table.live_handles(), vec![second]);
        let replaced = table.insert(HostValue::Int(3), TypeHandle(0));
        assert_ne!(replaced, first, "slot reuse advances the generation");
        assert_eq!(table.live_handles(), vec![replaced, second]);

        let mut registry = HybridRegistry::new();
        let kept = registry.register_handle(HostValue::str("kept"));
        let temp = registry
            .handles_mut()
            .insert(HostValue::Int(9), TypeHandle(0));
        let entries = [GlobalEntry {
            slot: 0,
            module: 0,
            name: "g".into(),
            reg_type: 3,
            rc_option_nominal: None,
            mutable: false,
            hot: false,
        }];
        let mut storage = GlobalStorage::from_entries(&entries);
        storage.set(0, BcValue::Ref(kept)).unwrap();
        registry
            .globals
            .insert((1, 1), Arc::new(Mutex::new(storage)));
        assert!(registry.handle_referenced_by_globals(kept));
        assert!(!registry.handle_referenced_by_globals(temp));
        assert_eq!(registry.release_handles_unreferenced(&[kept, temp]), 1);
        assert!(registry.handles().resolve(kept).is_some());
        assert!(registry.handles().resolve(temp).is_none());
        assert_eq!(registry.handles().live_handles(), vec![kept]);
    }

    #[test]
    fn register_native_rejects_image_signature_mismatch() {
        let (bytes, _fib, _add) = demo_lib();
        let decoded = Lib2Image::decode(&bytes).unwrap();
        let fib_handle = decoded
            .image
            .methods
            .iter()
            .find(|m| m.name == "fib")
            .unwrap()
            .handle;
        let mut registry = HybridRegistry::new();
        registry.load(&bytes).unwrap();
        let error = registry
            .register_native(
                fib_handle,
                MethodSig::new(vec![RegType::I32], RegType::I64),
                Box::new(|_args, _handles| Ok(BcValue::I64(0))),
            )
            .unwrap_err();
        assert!(
            matches!(&error, VmModuleError::BadImage(message)
                if message.contains("E_NATIVE_SIGNATURE_MISMATCH")),
            "{error:?}"
        );
        assert!(registry.native_sig(fib_handle).is_none());
        registry
            .register_native(
                fib_handle,
                MethodSig::new(vec![RegType::I64], RegType::I64),
                Box::new(|_args, _handles| Ok(BcValue::I64(0))),
            )
            .unwrap();
        assert!(registry.native_sig(fib_handle).is_some());
    }

    #[cfg(all(feature = "publisher-archives", not(target_arch = "wasm32")))]
    #[test]
    fn signed_update_is_transactional_on_commit_and_preflight_failure() {
        use crate::driver::{build_sources, Build};
        use crate::hybrid::abi::{
            AbiSignature, AbiType, ImageId, MethodKey, TypeHandle as AbiTypeHandle,
        };
        use crate::hybrid::image::ImportRequirement;
        use crate::hybrid::update::signed::{
            UpdateSigningPolicy,
        };
        use crate::hybrid::update::{HotUpdateHost, RollbackStore, RollbackStoreError};
        use ring::signature::{Ed25519KeyPair, KeyPair};
        use std::cell::Cell;

        struct FailingCommitStore;
        impl RollbackStore for FailingCommitStore {
            fn load(&self) -> Result<u64, RollbackStoreError> {
                Ok(0)
            }
            fn commit(&self, _epoch: u64) -> Result<(), RollbackStoreError> {
                Err(RollbackStoreError::Io("injected commit failure".into()))
            }
        }
        struct RecordingStore {
            epoch: Cell<u64>,
        }
        impl RollbackStore for RecordingStore {
            fn load(&self) -> Result<u64, RollbackStoreError> {
                Ok(self.epoch.get())
            }
            fn commit(&self, epoch: u64) -> Result<(), RollbackStoreError> {
                self.epoch.set(epoch);
                Ok(())
            }
        }

        let payload = |source: &str| -> Vec<u8> {
            let project = build_sources(
                "main.wang",
                &[("main.wang".into(), source.into())],
            )
            .unwrap();
            let build =
                Build::from_checked(project, std::path::PathBuf::from("."), "demo", "0.0.0");
            let (_image, payload, _report) =
                crate::hybrid::build::build_lib2(&build, ArchiveTarget::Server).unwrap();
            payload
        };
        let first_payload = payload("pub fn version() -> int { return 1; } fn main() {}");
        let next_payload = payload(
            "const roll: float64 = Random.Float(); pub fn version() -> int { return 2; } fn main() {}",
        );

        let key = Ed25519KeyPair::from_seed_unchecked(&[73; 32]).unwrap();
        let public = key.public_key().as_ref().try_into().unwrap();
        let policy =
            UpdateSigningPolicy::new(public, "game-1", "stable", ArchiveTarget::Server).unwrap();
        let sign = |epoch: u64, body: &[u8]| -> Vec<u8> {
            let transcript = policy.transcript(epoch, 1, body).unwrap();
            let signature = key.sign(&transcript);
            let mut envelope = transcript;
            envelope.extend_from_slice(signature.as_ref());
            envelope
        };
        let host = HotUpdateHost {
            target: ArchiveTarget::Server,
            wbc_abi: 1,
            pure_interpreter_only: false,
        };

        let seed = std::num::NonZeroU64::new(2).unwrap();
        let mut registry = HybridRegistry::with_random_seed(seed);
        let mut expected = GameRandom::seeded(seed);
        registry.load(&first_payload).unwrap();
        let version = registry
            .export_names()
            .into_iter()
            .find(|name| name.ends_with(".version"))
            .unwrap();
        assert_eq!(
            registry.call_export(&version, &[]).unwrap(),
            BcValue::I64(1)
        );

        // A failing commit leaves the previous generation serving.
        let error = registry
            .load_signed_update(
                &sign(5, &next_payload),
                &policy,
                host,
                Some(&FailingCommitStore),
            )
            .unwrap_err();
        assert!(
            matches!(&error, VmModuleError::BadImage(message)
                if message.contains("E_UPDATE_ROLLBACK")),
            "{error:?}"
        );
        assert_eq!(
            registry.call_export(&version, &[]).unwrap(),
            BcValue::I64(1)
        );

        assert_eq!(registry.random.draw(), expected.draw(), "failed commit consumed a draw");

        // A payload that passes envelope/container decoding but fails load
        // preflight must not install or advance the rollback epoch.
        let mut bad_image = Lib2Image::decode(&next_payload).unwrap();
        bad_image.image.imports.push(ImportRequirement {
            key: MethodKey::new(
                ImageId(99),
                AbiTypeHandle(99),
                "missing",
                &AbiSignature::new(vec![], AbiType::Void),
            ),
        });
        let bad_payload = bad_image.encode().unwrap();
        let recording = RecordingStore {
            epoch: Cell::new(0),
        };
        let error = registry
            .load_signed_update(
                &sign(6, &bad_payload),
                &policy,
                host,
                Some(&recording),
            )
            .unwrap_err();
        assert!(
            matches!(&error, VmModuleError::BadImage(message)
                if message.contains("unresolved native import")),
            "{error:?}"
        );
        assert_eq!(recording.load().unwrap(), 0);
        assert_eq!(
            registry.call_export(&version, &[]).unwrap(),
            BcValue::I64(1)
        );

        // A valid preflight commits the epoch and installs the new generation.
        registry
            .load_signed_update(
                &sign(7, &next_payload),
                &policy,
                host,
                Some(&recording),
            )
            .unwrap();
        assert_eq!(recording.load().unwrap(), 7);
        expected.draw();
        assert_eq!(registry.random.draw(), expected.draw(), "committed initializer");
        assert_eq!(
            registry.call_export(&version, &[]).unwrap(),
            BcValue::I64(2)
        );
    }

    #[test]
    fn os_args_builtin_uses_injected_host_args_not_process_args() {
        let mut handles = HostHandleTable::new();
        let host_args = Arc::new(vec!["first".to_string(), "".to_string()]);
        let mut host = HybridHost::new(&mut handles, None, None)
            .with_host_args(Some(host_args));
        let result = host.call_builtin(crate::hybrid::bytecode::BUILTIN_OS_ARGS, &[]);
        let BcValue::Ref(handle) = result.unwrap() else {
            panic!("Os.Args must return an array handle")
        };
        let Some(HostValue::Array(values)) = host.handles.resolve(handle) else {
            panic!("Os.Args handle must resolve to an array")
        };
        let values = values.borrow().clone();
        assert_eq!(values.len(), 2);
        assert!(matches!(&values[0], HostValue::Str(v) if &**v == "first"));
        assert!(matches!(&values[1], HostValue::Str(v) if v.is_empty()));
    }

}

#[cfg(test)]
mod exact_nested_pod_tests{
    use super::*;
    #[test]
    fn nested_pod_raw_or_unsealed_child_and_padding_refused(){
        let source="private struct Coord{x:int64;y:float32;}private struct Pose{tag:int32;pos:Coord;flags:uint32;}fn main(){}";
        let project=crate::driver::build_sources("Main.wang",&[("Main.wang".into(),source.into())]).unwrap();
        let (lib,_,_)=crate::hybrid::build::build_lib2_project(project,"nested-pod-private").unwrap();
        let symbols=LoadedSymbols::from_image(&lib.image);
        let ty=|name:&str|lib.image.types.iter().find(|t|t.name==name).unwrap().id;
        let (coord,pose)=(ty("Coord"),ty("Pose"));
        let field=|owner,name:&str|*symbols.field_names.iter().find(|(_, (id,n))|*id==owner&&n==name).unwrap().0;
        let child_shape=symbols.private_pod_shapes[&coord];let outer_shape=symbols.private_pod_shapes[&pose];
        assert_eq!((child_shape.words,child_shape.required,child_shape.pairs),(4,7,1));
        let mut words=crate::value::WideLocalRecord::new(outer_shape).unwrap();
        assert!(words.set_child_words(2,child_shape,&[1,2,3,99]).is_none());
        assert!(words.set_child_words(2,child_shape,&[1,2,3,0]).is_some());
        words.set(0,&[5]).unwrap();words.set(6,&[7]).unwrap();
        assert_eq!(words.child(2,child_shape).unwrap().small_words(),Some([1,2,3,0]));
        let mut handles=HostHandleTable::new();
        let raw=handles.insert_pinned(HostValue::Record([0;4]),coord);
        let mut host=HybridHost::new(&mut handles,None,Some(&symbols));
        host.enter_owner_frame(false);
        let parent=host.new_object(pose).unwrap();
        let child=host.new_object(coord).unwrap();
        assert!(host.set_field(parent,field(pose,"pos"),BcValue::Ref(raw)).is_err());
        assert!(host.set_field(parent,field(pose,"pos"),BcValue::Ref(child)).is_err());
        host.set_field(child,field(coord,"x"),BcValue::I64(9)).unwrap();
        assert!(host.set_field(parent,field(pose,"pos"),BcValue::Ref(child)).is_err());
        host.set_field(child,field(coord,"y"),BcValue::F64(-0.0)).unwrap();
        host.set_field(parent,field(pose,"pos"),BcValue::Ref(child)).unwrap();
        host.set_field(parent,field(pose,"tag"),BcValue::I32(3)).unwrap();
        host.set_field(parent,field(pose,"flags"),BcValue::I32(-1)).unwrap();
        let BcValue::Ref(copy)=host.get_field(parent,field(pose,"pos")).unwrap() else{panic!("typed child copy");};
        assert_ne!(copy,child);assert_eq!(host.handles.type_of(copy),Some(coord));
        assert_eq!(host.get_field(copy,field(coord,"x")).unwrap(),BcValue::I64(9));
        assert!(host.set_field(copy,field(coord,"x"),BcValue::I64(8)).is_err());
        host.leave_owner_frame(&Ok(BcValue::I64(0)));drop(host);
        assert_eq!(handles.live(),1);assert!(handles.remove(raw));
    }
}
