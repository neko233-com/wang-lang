#[path="local_rc_list.rs"] pub(super) mod local_rc_list;
use super::*;
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::hybrid::bytecode::{BUILTIN_USING_ACQUIRE_READER,BUILTIN_USING_IS_OK,BUILTIN_USING_ERROR,BUILTIN_USING_RELEASE,BUILTIN_USING_READER_SIZE,BUILTIN_USING_READER_RANGE,BUILTIN_USING_ACQUIRE_LISTENER,BUILTIN_USING_LISTENER_ADDR,BUILTIN_USING_LISTENER_NONBLOCKING,BUILTIN_USING_LISTENER_ACCEPT};
use crate::hybrid::bytecode::{
    BUILTIN_ARRAY_NEW, BUILTIN_BYTES_AS_STRING, BUILTIN_BYTES_CLEAR,
    BUILTIN_BYTES_FROM_STRING, BUILTIN_BYTES_GET, BUILTIN_BYTES_LEN, BUILTIN_BYTES_NEW,
    BUILTIN_BYTES_SET, BUILTIN_BYTES_SLICE, BUILTIN_COLLECTION_CLEAR, BUILTIN_COLLECTION_LEN,
    BUILTIN_LIST_NEW, BUILTIN_MAP_GET_REF, BUILTIN_MAP_GETOR_REF, BUILTIN_MAP_HAS_REF,
    BUILTIN_MAP_KEYS_REF, BUILTIN_MAP_NEW, BUILTIN_MAP_REMOVE_REF, BUILTIN_MAP_SET_REF,
    BUILTIN_MAP_VALUES_REF, BUILTIN_QUEUE_NEW, BUILTIN_SEQ_CONTAINS_BOOL,
    BUILTIN_SEQ_CONTAINS_F64, BUILTIN_SEQ_CONTAINS_I32, BUILTIN_SEQ_CONTAINS_I64,
    BUILTIN_SEQ_CONTAINS_REF, BUILTIN_SEQ_GET_BOOL, BUILTIN_SEQ_GET_F64, BUILTIN_SEQ_GET_I32,
    BUILTIN_SEQ_GET_I64, BUILTIN_SEQ_GET_REF, BUILTIN_SEQ_INSERT_BOOL,
    BUILTIN_SEQ_INSERT_F64, BUILTIN_SEQ_INSERT_I32, BUILTIN_SEQ_INSERT_I64,
    BUILTIN_SEQ_INSERT_REF, BUILTIN_SEQ_IS_EMPTY, BUILTIN_SEQ_JOIN_REF,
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
    BUILTIN_SEQ_POP_BOOL, BUILTIN_SEQ_POP_F64, BUILTIN_SEQ_POP_I32, BUILTIN_SEQ_POP_I64,
    BUILTIN_SEQ_POP_REF, BUILTIN_SEQ_PUSH_BOOL, BUILTIN_SEQ_PUSH_F64, BUILTIN_SEQ_PUSH_I32,
    BUILTIN_SEQ_PUSH_I64, BUILTIN_SEQ_PUSH_REF, BUILTIN_SEQ_SET_BOOL, BUILTIN_SEQ_SET_F64,
    BUILTIN_SEQ_SET_I32, BUILTIN_SEQ_SET_I64, BUILTIN_SEQ_SET_REF, BUILTIN_SET_ADD_REF,
    BUILTIN_SET_HAS_REF, BUILTIN_SET_NEW, BUILTIN_SET_REMOVE_REF, BUILTIN_SET_VALUES_REF,
    BUILTIN_STRING_AS_BYTES, BUILTIN_STRING_CONCAT, BUILTIN_STRING_CONTAINS,
    BUILTIN_STRING_ENDS_WITH, BUILTIN_STRING_INDEX_OF, BUILTIN_STRING_LEN,
    BUILTIN_STRING_REPLACE, BUILTIN_STRING_SPLIT, BUILTIN_STRING_STARTS_WITH,
    BUILTIN_STRING_SUBSTR, BUILTIN_STRING_TO_F64, BUILTIN_STRING_TO_I64,
    BUILTIN_STRING_TO_INT, BUILTIN_STRING_TO_LOWER, BUILTIN_STRING_TO_UPPER,
    BUILTIN_STRING_TRIM, BUILTIN_STRING_EQUALS, BUILTIN_STRING_COMPARE, BUILTIN_REFLECT_TYPE_OF,
    BUILTIN_MATH_ABS, BUILTIN_MATH_SQRT, BUILTIN_MATH_FLOOR, BUILTIN_MATH_CEIL,
    BUILTIN_MATH_ROUND, BUILTIN_MATH_SIN, BUILTIN_MATH_COS, BUILTIN_MATH_TAN,
    BUILTIN_MATH_LOG, BUILTIN_MATH_EXP, BUILTIN_MATH_ATAN2, BUILTIN_MATH_POW,
    BUILTIN_MATH_MIN, BUILTIN_MATH_MAX, BUILTIN_MATH_IABS, BUILTIN_MATH_IMIN,
    BUILTIN_MATH_IMAX, BUILTIN_MATH_PI, BUILTIN_RECORD_GET_I32, BUILTIN_RECORD_GET_I64,
    BUILTIN_RECORD_GET_F64, BUILTIN_RECORD_GET_REF, BUILTIN_RECORD_SET_I32,
    BUILTIN_RECORD_SET_I64, BUILTIN_RECORD_SET_F64, BUILTIN_RECORD_SET_REF,
    BUILTIN_F32_ADD, BUILTIN_F32_SUB, BUILTIN_F32_MUL, BUILTIN_F32_DIV,
    BUILTIN_F32_FROM_SIGNED_I64, BUILTIN_F32_FROM_UNSIGNED_U64, BUILTIN_F32_FROM_F64,
    BUILTIN_F32_FMA, BUILTIN_FLOAT64_TO_BITS, BUILTIN_FLOAT64_FROM_BITS,
    BUILTIN_FLOAT32_TO_BITS, BUILTIN_FLOAT32_FROM_BITS, BUILTIN_MEMVIEW_NEW,
    BUILTIN_MEMVIEW_LEN, BUILTIN_MEMVIEW_GET, BUILTIN_MEMVIEW_SET,
    BUILTIN_MEMVIEW_SUB, BUILTIN_MEMVIEW_AS_STRING, BUILTIN_BYTES_VIEW,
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
    BUILTIN_TASK_AFTER_MS, BUILTIN_TASK_DEADLINE_FAILURE_CODE, BUILTIN_TASK_JOIN,
    BUILTIN_TASK_CANCEL, BUILTIN_TASK_IS_DONE, BUILTIN_TASK_IS_CANCELLED,
    BUILTIN_TASK_IS_COMPLETED, BUILTIN_TASK_IS_FAILED, BUILTIN_TASK_JOIN_RESULT,
    BUILTIN_TASK_CANCEL_AND_JOIN, BUILTIN_TASK_AWAIT_I32, BUILTIN_TASK_AWAIT_I64,
    BUILTIN_TASK_AWAIT_F64, BUILTIN_TASK_AWAIT_REF, BUILTIN_TASK_AWAIT_OUTCOME_I32, BUILTIN_TASK_AWAIT_OUTCOME_BOOL, BUILTIN_TASK_AWAIT_OUTCOME_INT8, BUILTIN_TASK_AWAIT_OUTCOME_INT16, BUILTIN_TASK_AWAIT_OUTCOME_UINT8, BUILTIN_TASK_AWAIT_OUTCOME_UINT16, BUILTIN_TASK_AWAIT_OUTCOME_UINT32, BUILTIN_TASK_AWAIT_OUTCOME_FLOAT32, BUILTIN_TASK_AWAIT_OUTCOME, BUILTIN_TASK_AWAIT_BOOL,
    BUILTIN_CANCEL_TOKEN, BUILTIN_CANCEL_WITH_TIMEOUT, BUILTIN_CANCEL_CANCEL, BUILTIN_CANCEL_IS_CANCELLED,
    BUILTIN_CANCEL_THROW_IF_CANCELLED, BUILTIN_TASK_JOIN_ALL,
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
    BUILTIN_ANY_CAST_STR, BUILTIN_CHANNEL_SEND_U32, BUILTIN_CHANNEL_TRY_SEND_U32,
    BUILTIN_CHANNEL_SEND_U64, BUILTIN_CHANNEL_TRY_SEND_U64,
    ANY_CAST_INT_TAG_I8, ANY_CAST_INT_TAG_I16,
    ANY_CAST_INT_TAG_I32, ANY_CAST_INT_TAG_I64, ANY_CAST_INT_TAG_U8,
    ANY_CAST_INT_TAG_U16, ANY_CAST_INT_TAG_U32, ANY_CAST_INT_TAG_U64,
    ANY_CAST_FLOAT_TAG_F32, ANY_CAST_FLOAT_TAG_F64,
    BUILTIN_OWNERSHIP_REF, BUILTIN_OWNERSHIP_I32, BUILTIN_OWNERSHIP_I64, BUILTIN_OWNERSHIP_F64,
    BUILTIN_OWNER_BIND, BUILTIN_OWNER_RELEASE, BUILTIN_OWNER_END_TEMPS,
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
    BUILTIN_NET_TRY_TCP_SEND, BUILTIN_NET_TRY_TCP_RECV, BUILTIN_FS_READ_BYTE_RANGE, BUILTIN_FS_OPEN_BYTE_READER, BUILTIN_FS_BYTE_READER_SIZE, BUILTIN_FS_READ_BYTE_READER_RANGE, BUILTIN_FS_CLOSE_BYTE_READER, BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE, BUILTIN_FS_READ_PRIVATE_SESSION_TOKEN, BUILTIN_FS_READ_PRIVATE_BYTE_READER, BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC, BUILTIN_CRYPTO_SECURE_RANDOM_BYTES, BUILTIN_CRYPTO_VERIFY_ED25519, BUILTIN_GUI_SURFACE_OPEN, BUILTIN_GUI_SUBMIT_FRAME, BUILTIN_GUI_READBACK, BUILTIN_GUI_SURFACE_CLOSE, BUILTIN_GUI_TEXTURE_UPLOAD, BUILTIN_GUI_TEXTURE_CLOSE, BUILTIN_GUI_CPU_WINDOW_OPEN, BUILTIN_GUI_WINDOW_RESIZE, BUILTIN_GUI_WINDOW_SET_ICON, BUILTIN_GUI_WINDOW_APP_DIRECTORY, BUILTIN_GUI_WINDOW_INFO, BUILTIN_GUI_WINDOW_POLL, BUILTIN_GUI_WINDOW_CLOSE, BUILTIN_GUI_CPU_WINDOW_BEGIN, BUILTIN_GUI_CPU_WINDOW_WRITE_TILE, BUILTIN_GUI_CPU_WINDOW_COMMIT, BUILTIN_GUI_CPU_WINDOW_CANCEL, BUILTIN_GUI_CPU_WINDOW_READBACK_TILE, BUILTIN_FONT_FACE_BEGIN, BUILTIN_FONT_FACE_APPEND, BUILTIN_FONT_FACE_FINISH, BUILTIN_FONT_FACE_ABORT, BUILTIN_FONT_FACE_CLOSE, BUILTIN_FONT_FACE_INFO, BUILTIN_FONT_FACE_SHAPE, BUILTIN_FONT_FACE_RASTER, BUILTIN_FONT_FACE_OUTLINE, BUILTIN_FONT_FACE_RASTER_REGION, BUILTIN_FONT_FACE_SHAPE_AT_SIZE, BUILTIN_MSI_AUTHORING_DATABASE, BUILTIN_FS_OPEN_NEW_BYTE_WRITER, BUILTIN_CRYPTO_SHA256_BEGIN, BUILTIN_CRYPTO_SHA256_APPEND, BUILTIN_CRYPTO_SHA256_FINISH, BUILTIN_CRYPTO_SHA256_ABORT, BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER, BUILTIN_FS_APPEND_BYTE_WRITER, BUILTIN_FS_COMMIT_BYTE_WRITER, BUILTIN_FS_ABORT_BYTE_WRITER,    BUILTIN_I32_TO_STRING, BUILTIN_I64_TO_STRING,
    BUILTIN_F64_TO_STRING, BUILTIN_BOOL_TO_STRING, BUILTIN_U32_TO_STRING,
    BUILTIN_U64_TO_STRING, BUILTIN_REF_TO_STRING, BUILTIN_MAP_SET_BASE,
    BUILTIN_MAP_GET_BASE, BUILTIN_MAP_GETOR_BASE, BUILTIN_MAP_HAS_BASE,
    BUILTIN_MAP_REMOVE_BASE, BUILTIN_SET_ADD_BASE, BUILTIN_SET_HAS_BASE,
    BUILTIN_SET_REMOVE_BASE, BUILTIN_JSON_PARSE, BUILTIN_JSON_STRINGIFY,
    BUILTIN_JSON_PRETTY, BUILTIN_JSON_GET, BUILTIN_JSON_SET, BUILTIN_JSON_REMOVE,
    BUILTIN_JSON_HAS, BUILTIN_JSON_AS_STRING, BUILTIN_JSON_AS_I64,
    BUILTIN_JSON_AS_F64, BUILTIN_JSON_AS_BOOL, BUILTIN_JSON_TYPE,
    BUILTIN_JSON_LEN, BUILTIN_JSON_KEYS, BUILTIN_JSON_ARRAY, BUILTIN_JSON_OBJECT,
    BUILTIN_JSON_NULL, BUILTIN_JSON_FROM_STRING, BUILTIN_JSON_FROM_I64,
    BUILTIN_JSON_FROM_F64, BUILTIN_JSON_FROM_BOOL, BUILTIN_JSON_PUSH,
    BUILTIN_JSON_PUT, BUILTIN_YAML_PARSE, BUILTIN_YAML_STRINGIFY,
    BUILTIN_LINQ_WHERE_BASE, BUILTIN_LINQ_ANY_BASE, BUILTIN_LINQ_ALL_BASE,
    BUILTIN_LINQ_COUNT_BASE, BUILTIN_LINQ_COUNT_PRED_BASE, BUILTIN_LINQ_FIRST_BASE,
    BUILTIN_LINQ_FIRST_PRED_BASE, BUILTIN_LINQ_MAP_BASE, BUILTIN_LINQ_LIMIT,
};
use crate::checker::Res;
use crate::types::{SumPayload, SumWidth};
use crate::ir::{
    Call, CallTarget, ConstructorPlan, DynamicFixedFieldIndex, FixedFieldIndex, Inputs, Jump,
    LoopId, MatchPlan, PatternIndex, PatternLength, PatternPlan, Place, RangeBounds,
    ResultSuccess, SequencePlan, Statement, Store, StoreValue, ValueFieldKind,
};
use std::collections::{HashMap,HashSet};


/// Select the typed WBC host-call variant matching the checked return kind.
fn host_call_variant(want: Kind) -> (u32, Kind) {
    let i64_kind = Kind::SIGNED64;
    let i32_kind = Kind::Integer(Integer::Signed(IntTy::I32));
    let f64_kind = Kind::Float(crate::types::FloatTy::F64);
    match want {
        Kind::Void => (BUILTIN_HOST_CALL_VOID, i64_kind),
        Kind::Str => (BUILTIN_HOST_CALL_STR, Kind::Ref),
        Kind::Integer(Integer::Signed(IntTy::I32))
        | Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)) => {
            (BUILTIN_HOST_CALL_I32, i32_kind)
        }
        Kind::Integer(_) | Kind::Bool => (BUILTIN_HOST_CALL_I64, i64_kind),
        Kind::Float(crate::types::FloatTy::F64) => (BUILTIN_HOST_CALL_F64, f64_kind),
        _ => (BUILTIN_HOST_CALL_REF, Kind::Ref),
    }
}

fn call_receiver_and_args(expr: &Expr) -> Option<(&Expr, &[Expr])> {
    let ExprKind::Call { callee, args } = &expr.kind else { return None };
    let callee = match &callee.kind {
        ExprKind::TypeApply { callee, .. } => callee.as_ref(),
        _ => callee.as_ref(),
    };
    match &callee.kind {
        ExprKind::Field { base, .. } => Some((base.as_ref(), args.as_slice())),
        _ => None,
    }
}

fn kind_same(a: Kind, b: Kind) -> bool {
    a == b
        || matches!((a, b), (Kind::Str | Kind::Ref, Kind::Str | Kind::Ref))
}

fn static_type_name(ty: &Type) -> Option<&'static str> {
    Some(match ty {
        Type::Bool => "bool",
        Type::Int(_) | Type::LitInt(_) => "int",
        Type::UInt(_) => "uint",
        Type::Float(_) => "float64",
        Type::Str => "string",
        Type::Int32x4 => "int32x4",
        Type::Float32x4 => "float32x4",
        Type::Bytes => "byte[]",
        Type::MemView => "memview",
        Type::Json => "json",
        Type::Array(_) => "array",
        Type::List(_) | Type::ReadOnlyList(_) => "list",
        Type::Map(_, _) | Type::ReadOnlyMap(_, _) => "map",
        Type::Set(_) | Type::ReadOnlySet(_) => "set",
        Type::Queue(_) => "queue",
        _ => return None,
    })
}

fn narrow_array_ops(ty:&Type)->Option<(Kind,u32,u32)>{
    use crate::hybrid::bytecode::*;
    let Type::Array(inner)=ty else{return None;};
    let kind=Kind::of(inner)?;
    let (push,get)=match kind{
        Kind::Integer(Integer::Signed(IntTy::I8))=>(BUILTIN_I8_ARRAY_PUSH,BUILTIN_I8_ARRAY_GET),
        Kind::Integer(Integer::Signed(IntTy::I16))=>(BUILTIN_I16_ARRAY_PUSH,BUILTIN_I16_ARRAY_GET),
        Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U8))=>(BUILTIN_U8_ARRAY_PUSH,BUILTIN_U8_ARRAY_GET),
        Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U16))=>(BUILTIN_U16_ARRAY_PUSH,BUILTIN_U16_ARRAY_GET),
        _=>return None,
    };Some((kind,push,get))
}
fn u64_sequence_type(ty:&Type)->bool{
    matches!(ty,Type::Array(inner)|Type::List(inner) if **inner==Type::UInt(crate::types::UIntTy::U64))
}

#[derive(Clone, Copy)]
enum ElemOps {
    Ref,
    InlineSum,
    I32,
    I64,
    F32,
    F64,
    Bool,
}

impl ElemOps {
    fn of(ty: &Type) -> Option<Self> {
        match Kind::of(ty)? {
            Kind::Str | Kind::Ref => Some(Self::Ref),
            Kind::InlineSum => Some(Self::InlineSum),
            Kind::Bool => Some(Self::Bool),
            Kind::Float(crate::types::FloatTy::F32) => Some(Self::F32),
            Kind::Float(crate::types::FloatTy::F64) => Some(Self::F64),
            Kind::Integer(
                Integer::Signed(IntTy::I32) | Integer::Unsigned(crate::types::UIntTy::U32),
            ) => Some(Self::I32),
            Kind::Integer(
                Integer::Signed(IntTy::I64) | Integer::Unsigned(crate::types::UIntTy::U64),
            ) => Some(Self::I64),
            _ => None,
        }
    }
    fn push(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => BUILTIN_SEQ_PUSH_REF,
            Self::I32 => BUILTIN_SEQ_PUSH_I32,
            Self::I64 => BUILTIN_SEQ_PUSH_I64,
            Self::F32 | Self::F64 => BUILTIN_SEQ_PUSH_F64,
            Self::Bool => BUILTIN_SEQ_PUSH_BOOL,
        }
    }
    fn pop(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => BUILTIN_SEQ_POP_REF,
            Self::I32 => BUILTIN_SEQ_POP_I32,
            Self::I64 => BUILTIN_SEQ_POP_I64,
            Self::F32 | Self::F64 => BUILTIN_SEQ_POP_F64,
            Self::Bool => BUILTIN_SEQ_POP_BOOL,
        }
    }
    fn get(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => BUILTIN_SEQ_GET_REF,
            Self::I32 => BUILTIN_SEQ_GET_I32,
            Self::I64 => BUILTIN_SEQ_GET_I64,
            Self::F32 | Self::F64 => BUILTIN_SEQ_GET_F64,
            Self::Bool => BUILTIN_SEQ_GET_BOOL,
        }
    }
    fn set(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => BUILTIN_SEQ_SET_REF,
            Self::I32 => BUILTIN_SEQ_SET_I32,
            Self::I64 => BUILTIN_SEQ_SET_I64,
            Self::F32 | Self::F64 => BUILTIN_SEQ_SET_F64,
            Self::Bool => BUILTIN_SEQ_SET_BOOL,
        }
    }
    fn insert(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => BUILTIN_SEQ_INSERT_REF,
            Self::I32 => BUILTIN_SEQ_INSERT_I32,
            Self::I64 => BUILTIN_SEQ_INSERT_I64,
            Self::F32 | Self::F64 => BUILTIN_SEQ_INSERT_F64,
            Self::Bool => BUILTIN_SEQ_INSERT_BOOL,
        }
    }
    fn contains(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => BUILTIN_SEQ_CONTAINS_REF,
            Self::I32 => BUILTIN_SEQ_CONTAINS_I32,
            Self::I64 => BUILTIN_SEQ_CONTAINS_I64,
            Self::F32 | Self::F64 => BUILTIN_SEQ_CONTAINS_F64,
            Self::Bool => BUILTIN_SEQ_CONTAINS_BOOL,
        }
    }
    fn kind(self) -> Kind {
        match self {
            Self::Ref | Self::InlineSum => match self { Self::InlineSum => Kind::InlineSum, _ => Kind::Ref },
            Self::I32 => Kind::Integer(Integer::Signed(IntTy::I32)),
            Self::I64 => Kind::SIGNED64,
            Self::F32 => Kind::Float(crate::types::FloatTy::F32),
            Self::F64 => Kind::Float(crate::types::FloatTy::F64),
            Self::Bool => Kind::Bool,
        }
    }
    fn tag(self) -> u32 {
        match self {
            Self::Ref | Self::InlineSum => 0,
            Self::I32 => 1,
            Self::I64 => 2,
            Self::F32 | Self::F64 => 3,
            Self::Bool => 4,
        }
    }
}

/// Overapproximate lexical aliases within one ordinary method only. The
/// actual fresh constructor, not this name walk, grants the runtime stamp.
/// No cross-call factory/field/global guess, no whole-program cell overhead.
fn collection_origins(project:&CheckedProject,f:&FnDef)->HashSet<crate::ast::ExprId>{
    use crate::ast::{Block,Stmt,ExprKind};
    let mut origins=HashSet::new();let mut names=HashSet::new();
    let Some(mut block)=f.body.clone()else{return origins};
    fn constructors(project:&CheckedProject,expr:&Expr)->bool{
        matches!(expr.kind,ExprKind::Array(_))||matches!(project.resolutions.get(expr.id as usize),Some(Res::Builtin{name}) if matches!(name.as_str(),"List.New"|"Map.New"|"Set.New"|"Queue.New"))
    }
    fn observe(project:&CheckedProject,expr:&Expr,origins:&mut HashSet<crate::ast::ExprId>,names:&mut HashSet<String>){
        let expr=if let ExprKind::Cast{expr:inner,..}=&expr.kind{inner.as_ref()}else{expr};
        if let ExprKind::Ident(name)=&expr.kind{names.insert(name.clone());}else if constructors(project,expr){origins.insert(expr.id);}
    }
    crate::ast::visit_block_mut(&mut block,&mut |expr|{
        if project.wbc_collection_erasure_sites.contains_key(&expr.id){observe(project,expr,&mut origins,&mut names);}
    });
    if names.is_empty(){return origins;}
    fn bindings<'a>(block:&'a Block,out:&mut Vec<(&'a str,&'a Expr)>){
        for stmt in &block.stmts{match stmt{
            Stmt::Let{name,init,..}=>out.push((name,init)),
            Stmt::Assign{target,value,..}=>if let ExprKind::Ident(name)=&target.kind{out.push((name,value));},
            Stmt::If{then_block,else_block,..}=>{bindings(then_block,out);if let Some(else_block)=else_block{bindings(else_block,out);}},
            Stmt::While{body,..}|Stmt::For{body,..}|Stmt::Block(body)=>bindings(body,out),_=>{}
        }}
    }
    let mut edges=Vec::new();bindings(&block,&mut edges);
    if edges.len()>4096{return HashSet::new();}
    // Names may shadow; conservatively mark both fresh creators. This cannot
    // forge a descriptor, since each new operation binds its own actual type.
    for _ in 0..=edges.len(){let before=names.len();for (name,expr) in &edges{if names.contains(*name){observe(project,expr,&mut origins,&mut names);}}if names.len()==before{break;}}
    origins
}

pub(super) fn compile(
    project: &CheckedProject,
    f: &FnDef,
    body: &Body,
    params: Vec<Kind>,
    result: Kind,
    wbc_annotations: bool,
) -> Option<Program> {
    if wbc_annotations&&(task_list_type(&f.ret)||f.ret==Type::TaskCompletionOwner||f.params.iter().any(|(_,ty)|task_list_type(ty)||*ty==Type::TaskCompletionOwner)){return None;}
    let count = params.len();
    let is_method = is_class_method(f);
    let mut scope = HashMap::new();
    if is_method {
        scope.insert("self".to_owned(), LocalBinding::Register(Reg(0)));
    }
    let offset = u8::from(is_method);
    for (i, (name, _)) in f.params.iter().enumerate() {
        scope.insert(name.clone(), LocalBinding::Register(Reg(i as u8 + offset)));
    }
    let mut lower = Lower {
        project,
        module: f.module,
        is_global_initializer: false,
        kinds: params,
        result,
        scopes: vec![scope],
        spills:lexical_spill_plan(project,f,is_method,wbc_annotations).then(||LexicalSpills{next:0,scopes:vec![Vec::new()]}),
        packed_rows: HashMap::new(),
        scope_pinned: vec![Vec::new()],
        owners:vec![Vec::new()],
        using_scopes:vec![Vec::new()],
        packed_owners:[None,None],packed_loans:HashMap::new(),packed_loan_scopes:vec![Vec::new()],
        owner_expressions: 0,
        scalar_sum_seen:false,
        ops: Vec::new(),
        loops: Vec::new(),
        reflect_new_table: None,
        free: Vec::new(),
        free_ranges:Vec::new(),
        pinned: vec![false; count],
        frames: Vec::new(),
        wbc_annotations,
        definite_control: wbc_annotations && !is_method && !f.is_async && !f.is_extern
            && project.continuation(&f.key).is_none() && result != Kind::Void,
        checked_resume: project.continuation(&f.key),
        collection_erasure: wbc_annotations&&!is_method&&!f.is_async&&!project.collection_restore_sites.is_empty(),
        collection_origins: if wbc_annotations&&!is_method&&!f.is_async&&!project.collection_restore_sites.is_empty(){collection_origins(project,f)}else{HashSet::new()},
        local_rc_lists:if wbc_annotations{local_rc_list::plan(project,f)}else{local_rc_list::Plan::default()},
        scoped_classes:if wbc_annotations&&!is_method&&!f.is_async&&!project.functions.values().any(|f|f.is_extern){crate::ir::ScopedClassPlan::checked(project,f)}else{crate::ir::ScopedClassPlan::default()},
        shared_classes:wbc_annotations&&!is_method&&!f.is_async&&!project.functions.values().any(|f|f.is_extern),shared_owner_keys:HashMap::new(),collection_owner_specs:HashMap::new(),
    };
    if wbc_annotations&&crate::ir::wbc_class_take_formals(project,f)&&lower.scoped_classes.take_formals.len()!=f.take_params.len(){return None;}
    for (i,(_,ty)) in f.params.iter().enumerate(){if let Some(spec)=lower.shared_collection_spec(ty){lower.emit(Op::SharedCollectionOwner{op:super::SharedCollectionOwnerOp::Parameter,dst:Reg(i as u8+offset),input:None,spec,span:f.span})?;}}
    if wbc_annotations {
        for (i,(_,ty)) in f.params.iter().enumerate(){
            if matches!(ty,Type::RcOption(_)){
                lower.owner_op(crate::hybrid::bytecode::BUILTIN_RC_OPTION_PARAM_BIND,Reg(i as u8+offset),f.span)?;
            }
        }
    }
    if lower.body(body, false)? {
        if result != Kind::Void {
            return None;
        }
        lower.end_local_rc_lists(f.span)?;
        lower.emit(Op::ReturnVoid)?;
    }
    Some(Program {
        direct_leaf: false,
        wbc_annotations,
        params: count,
        kinds: lower.kinds.into_boxed_slice(),
        ops: lower.ops.into_boxed_slice(),
        result,
    })
}

fn reflect_new_table_json(project: &CheckedProject) -> String {
    use crate::reflection::FieldDefault;
    let mut classes = serde_json::Map::new();
    for def in project.structs.values() {
        if def.is_value || def.generic_instance.is_some() || !def.type_params.is_empty() {
            continue;
        }
        let entry = match crate::reflection::DefaultConstructor::resolve(
            &def.name,
            project.structs.values(),
        ) {
            Ok(constructor) => {
                let fields: Vec<serde_json::Value> = constructor
                    .fields()
                    .map(|(name, _, default)| {
                        let kind = match default {
                            FieldDefault::Bool => "bool",
                            FieldDefault::SignedZero => "signed",
                            FieldDefault::UnsignedZero => "unsigned",
                            FieldDefault::FloatZero => "float",
                            FieldDefault::EmptyString => "string",
                            FieldDefault::JsonNull => "json",
                            FieldDefault::Array => "array",
                            FieldDefault::List => "list",
                            FieldDefault::Map => "map",
                            FieldDefault::Set => "set",
                            FieldDefault::Queue => "queue",
                            FieldDefault::NullPtr => "ptr",
                            FieldDefault::DynamicNil => "void",
                        };
                        serde_json::json!([name, kind])
                    })
                    .collect();
                serde_json::json!({
                    "ok": true,
                    "key": def.key,
                    "name": def.name,
                    "fields": fields,
                })
            }
            Err(error) => serde_json::json!({
                "ok": false,
                "error": error.to_string(),
            }),
        };
        classes.insert(def.name.clone(), entry);
    }
    serde_json::json!({ "classes": classes }).to_string()
}

#[derive(Clone,Copy,PartialEq,Eq)]
enum LexicalOwner{Strong,Scalar,LocalRcList,Class,Shared,SharedMaybeMoved,Collection,CollectionMaybeMoved}

#[derive(Clone,Copy)]
enum LocalBinding {
    Register(Reg),
    Spill { slot:u32, kind:Kind },
    // Closed, checked lexical value only. Never a raw object/record/ref
    // carrier; each lane is one independent counted Arc owner register.
    OwnedPair { declaration: crate::ast::ExprId, owners: [Reg; 2] },
    // Exact checked U32 tag and independent Arc claim; no whole-value carrier.
    OwnedTagged { declaration: crate::ast::ExprId, tag: Reg, owner: Reg },
}
/// Only activated for a checked forward scalar method or one checked scalar while at lexical pressure.
struct LexicalSpills{next:u32,scopes:Vec<Vec<(u32,Kind)>>}
fn lexical_spill_plan(project:&CheckedProject,f:&FnDef,is_method:bool,wbc:bool)->bool{
    if !wbc||is_method||f.is_async||f.is_extern||project.continuation(&f.key).is_some()
        ||f.params.iter().any(|(_,ty)|!super::spill::source_primitive(ty))
        ||!(f.ret==Type::Void||super::spill::source_primitive(&f.ret)){return false;}
    let Some(body)=f.body.as_ref()else{return false};let mut todo=vec![(body,f.params.len())];let(mut peak,mut work,mut loops)=(f.params.len(),0usize,0usize);
    while let Some((block,mut live))=todo.pop(){for stmt in &block.stmts{let Some(next)=work.checked_add(1)else{return false};work=next;if work>super::spill::MAX_IR_OPS{return false;}
        match stmt{
          crate::ast::Stmt::Let{init,using_resource,..}=>{if *using_resource||!project.types.get(init.id as usize).is_some_and(super::spill::source_primitive){return false;}let Some(next)=live.checked_add(1)else{return false};live=next;peak=peak.max(live);},
          crate::ast::Stmt::If{then_block,else_block,..}=>{todo.push((then_block,live));if let Some(child)=else_block{todo.push((child,live));}},
          crate::ast::Stmt::Block(child)=>todo.push((child,live)),
          crate::ast::Stmt::While{body,..}=>{loops+=1;if loops>1{return false;}todo.push((body,live));},
          crate::ast::Stmt::Assign{..}|crate::ast::Stmt::Expr(_)|crate::ast::Stmt::Return{..}=>{},
          _=>return false,
        }
    }}
    peak>MAX_REGISTERS-MAX_ARGS-16
}

struct Lower<'a> {
    project: &'a CheckedProject,
    module: usize,
    is_global_initializer: bool,
    kinds: Vec<Kind>,
    result: Kind,
    scopes: Vec<HashMap<String, LocalBinding>>,
    spills:Option<LexicalSpills>,
    // Each checked local POD row has a lexical register. No public array
    // or mutable collection alias is created for the packed binding.
    packed_rows: HashMap<crate::ast::ExprId, Vec<Reg>>,
    /// Pinned binding registers introduced in each lexical scope, released on pop.
    scope_pinned: Vec<Vec<Reg>>,
    owners:Vec<Vec<(Reg,LexicalOwner)>>,
    local_rc_lists:local_rc_list::Plan,
    scoped_classes:crate::ir::ScopedClassPlan,
    shared_classes:bool,
    shared_owner_keys:HashMap<usize,String>,
    collection_owner_specs:HashMap<usize,super::SharedCollectionSpec>,
    using_scopes:Vec<Vec<Reg>>,
    packed_owners:[Option<(crate::ir::PackedPlace,Reg)>;2],
    packed_loans:HashMap<crate::ast::ExprId,Reg>,
    packed_loan_scopes:Vec<Vec<(crate::ast::ExprId,Reg)>>,
    owner_expressions: usize,
    scalar_sum_seen:bool,
    ops: Vec<Op>,
    loops: Vec<LoopEdges>,
    reflect_new_table: Option<Reg>,
    free: Vec<(Kind, Reg)>,
    // Hidden range registers are never used as ordinary temporaries.
    free_ranges:Vec<(Kind,Reg,Reg)>,
    pinned: Vec<bool>,
    frames: Vec<Vec<Reg>>,
    wbc_annotations: bool,
    definite_control: bool,
    checked_resume: Option<&'a crate::ir::ContinuationPlan>,
    collection_erasure:bool,
    collection_origins:HashSet<crate::ast::ExprId>,
}

struct LoopEdges {
    id: LoopId,
    outer_scopes: usize,
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

// A checked inert Boolean decision. Only actually evaluated primitive
// literal/not/short-circuit nodes may justify omission of a control edge.
// Calls, loads, casts, dynamic operators and malformed IDs are never folded.
fn inert_checked_bool(project: &CheckedProject, expr: &Expr, depth: usize) -> Option<bool> {
    if depth > 32 || project.types.get(expr.id as usize) != Some(&Type::Bool) {
        return None;
    }
    let resolution = project.resolutions.get(expr.id as usize)?;
    match (&expr.kind, resolution) {
        (ExprKind::Bool(value), Res::None) => Some(*value),
        (ExprKind::Unary { op: crate::ast::UnOp::Not, .. }, Res::Compute { op })
            if op.code == crate::ir::Code::Unary(crate::ast::UnOp::Not)
                && op.integer.is_none() && op.result_type(Type::Bool) == Type::Bool => {
            let crate::ir::Inputs::Unary(crate::ast::UnOp::Not, input) = op.bind(expr).ok()? else { return None; };
            inert_checked_bool(project, input, depth + 1).map(|value| !value)
        }
        (ExprKind::Binary { op: crate::ast::BinOp::And | crate::ast::BinOp::Or, .. }, Res::Compute { op })
            if op.integer.is_none() && op.result_type(Type::Bool) == Type::Bool => {
            let stop = match &expr.kind {
                ExprKind::Binary { op: crate::ast::BinOp::And, .. } => false,
                ExprKind::Binary { op: crate::ast::BinOp::Or, .. } => true,
                _ => return None,
            };
            if op.code != crate::ir::Code::StopOn(stop) { return None; }
            let crate::ir::Inputs::StopOn(checked_stop, left, right) = op.bind(expr).ok()? else { return None; };
            if checked_stop != stop { return None; }
            let first = inert_checked_bool(project, left, depth + 1)?;
            if first == stop { Some(first) } else { inert_checked_bool(project, right, depth + 1) }
        }
        _ => None,
    }
}

// For an inert known-true while, prove its first body visit has no path to
// the iteration edge. A break is a real continuation after THIS loop, not
// a return. Nested loops consume their own breaks; unknown/nondischarged
// loops and ranges conservatively keep a possible following edge.
#[derive(Clone, Copy)]
struct OneVisitPaths { next: bool, breaks: bool, continues: bool }
impl OneVisitPaths {
    const NEXT: Self = Self { next: true, breaks: false, continues: false };
    const RETURN: Self = Self { next: false, breaks: false, continues: false };
    fn union(self, other: Self) -> Self {
        Self { next: self.next || other.next, breaks: self.breaks || other.breaks,
            continues: self.continues || other.continues }
    }
}
fn one_visit_paths(project: &CheckedProject, body: &Body, loop_id: LoopId,
    depth: usize, work: &mut usize) -> Option<OneVisitPaths> {
    if depth > 32 { return None; }
    let mut out = OneVisitPaths::NEXT;
    for stmt in body.executable_prefix() {
        *work = work.checked_add(1)?;
        if *work > 4096 { return None; }
        if !out.next { break; }
        let paths = match &stmt.op {
            Statement::Return(_) => OneVisitPaths::RETURN,
            Statement::PropagateResult { success, .. } if success.returns() => OneVisitPaths::RETURN,
            Statement::Jump(jump) if jump.loop_id() == loop_id => match jump {
                Jump::Break(_) => OneVisitPaths { next: false, breaks: true, continues: false },
                Jump::Continue(_) => OneVisitPaths { next: false, breaks: false, continues: true },
            },
            Statement::Jump(_) => return None,
            Statement::Scope(body) => one_visit_paths(project, body, loop_id, depth + 1, work)?,
            Statement::Branch { condition, if_true, if_false } => {
                match inert_checked_bool(project, condition, 0) {
                    Some(true) => one_visit_paths(project, if_true, loop_id, depth + 1, work)?,
                    Some(false) => if let Some(other) = if_false {
                        one_visit_paths(project, other, loop_id, depth + 1, work)?
                    } else { OneVisitPaths::NEXT },
                    None => {
                        let yes = one_visit_paths(project, if_true, loop_id, depth + 1, work)?;
                        let no = if let Some(other) = if_false {
                            one_visit_paths(project, other, loop_id, depth + 1, work)?
                        } else { OneVisitPaths::NEXT };
                        yes.union(no)
                    }
                }
            }
            Statement::While { id, condition, body } if inert_checked_bool(project, condition, 0) == Some(true) => {
                let nested = one_visit_paths(project, body, *id, depth + 1, work)?;
                OneVisitPaths { next: nested.next || nested.continues || nested.breaks,
                    breaks: false, continues: false }
            }
            _ => OneVisitPaths::NEXT,
        };
        out.next = paths.next;
        out.breaks |= paths.breaks;
        out.continues |= paths.continues;
    }
    Some(out)
}

fn task_list_type(ty:&Type)->bool{matches!(ty,Type::List(inner) if **inner==Type::Task)}
fn scalar_sum_owner_type(ty:&Type)->bool{
    matches!(ty,Type::InlineSum(layout) if !layout.has_owned_payload()&&!layout.has_nested()&&!layout.owns_rc())
}
fn is_scoped_owner(ty: &Type) -> bool {
    matches!(ty, Type::Rc(_) | Type::Arc(_) | Type::Weak(_) | Type::RcOption(_) | Type::TaskCompletionOwner) || crate::ir::WideTaskKind::from_outcome(ty).is_some()
}

fn record_slot_kind(kind: ValueFieldKind) -> Option<Kind> {
    Some(match kind {
        ValueFieldKind::Int32 => Kind::Integer(Integer::Signed(IntTy::I32)),
        ValueFieldKind::UInt32 => Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)),
        ValueFieldKind::Int64 => Kind::SIGNED64,
        ValueFieldKind::UInt64 => Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)),
        ValueFieldKind::Record => Kind::Ref,
        ValueFieldKind::Float32 => Kind::Float(crate::types::FloatTy::F32),
        ValueFieldKind::FixedArray(_) | ValueFieldKind::OwnedArcI64 => return None,
    })
}

fn is_integer_literal_expr(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::WideInt(_) => true,
        ExprKind::Unary {
            op: UnOp::Neg,
            expr: inner,
        } => is_integer_literal_expr(inner),
        _ => false,
    }
}

// The checker may widen an operand at its use site. Its recorded operation
// still computes in the original width, including any wrap before promotion.
fn integer_widens(from: Integer, to: Integer) -> bool {
    matches!(
        (from, to),
        (Integer::Signed(_), Integer::Signed(_)) | (Integer::Unsigned(_), Integer::Unsigned(_))
    ) && from.bits() <= to.bits()
}

/// 为模块级全局初始化合成一个内部 WBC 方法体（无参数，返回 i64）。
pub(crate) fn compile_global_inits(
    project: &CheckedProject,
    module: usize,
    entries: &[(u32, &crate::checker::GlobalDef)],
) -> Option<Program> {
    let typed=entries.iter().any(|(_,g)|match &g.ty{Type::List(inner)|Type::Map(_,inner)=>matches!(inner.as_ref(),Type::Struct(key) if project.wbc_shared_class_candidates.get_or_init(||crate::ir::shared_class_owner::candidates(project)).as_ref().is_ok_and(|keys|keys.contains(key))),_=>false});
    let mut lower = Lower {
        project,
        module,
        is_global_initializer: true,
        kinds: Vec::new(),
        result: Kind::SIGNED64,
        scopes: vec![HashMap::new()],
        spills:None,
        packed_rows: HashMap::new(),
        scope_pinned: vec![Vec::new()],
        owners:vec![Vec::new()],
        using_scopes:vec![Vec::new()],
        packed_owners:[None,None],packed_loans:HashMap::new(),packed_loan_scopes:vec![Vec::new()],
        owner_expressions: 0,
        scalar_sum_seen:false,
        ops: Vec::new(),
        loops: Vec::new(),
        reflect_new_table: None,
        free: Vec::new(),
        free_ranges:Vec::new(),
        pinned: Vec::new(),
        frames: Vec::new(),
        wbc_annotations: typed,
        definite_control: false,
        checked_resume: None,
        collection_erasure:false,
        collection_origins:HashSet::new(),
        local_rc_lists:local_rc_list::Plan::default(),
        scoped_classes:crate::ir::ScopedClassPlan::default(),shared_classes:typed,shared_owner_keys:HashMap::new(),collection_owner_specs:HashMap::new(),
    };
    // Allocate all supported default reference values before evaluating a
    // single explicit initializer. Every slot owns a distinct carrier; an
    // earlier view retains the old backing when its source slot is replaced.
    // Scalar defaults are already supplied by GlobalStorage; a declaration
    // without a checked default must not be manufactured as Ref(0).
    for (_, g) in entries {
        lower.module = g.module;
        let kind = Kind::of(&g.ty)?;
        let has_reference_default = matches!(&g.ty,
            Type::Str | Type::Json | Type::Bytes | Type::Array(_)
            | Type::List(_) | Type::ReadOnlyList(_) | Type::Map(_, _)
            | Type::ReadOnlyMap(_, _) | Type::Set(_) | Type::ReadOnlySet(_)
            | Type::Queue(_));
        if !has_reference_default && g.init.is_some() { continue; }
        lower.frames.push(Vec::new());
        let value = lower.default_global(&g.ty, kind, g.span)?;
        lower.store_global_initializer(g, value)?;
        let frame = lower.frames.pop()?;
        lower.release_frame(frame);
    }
    // The checked project supplies the dependency/module/declaration order.
    // A missing initializer never runs a second default construction.
    for (_, g) in entries {
        let Some(init) = &g.init else { continue; };
        lower.module = g.module;
        lower.frames.push(Vec::new());
        let kind = Kind::of(&g.ty)?;
        let value = lower.expr(init)?;
        let value = lower.coerce_literal(init, value, kind)?;
        lower.store_global_initializer(g, value)?;
        let frame = lower.frames.pop()?;
        lower.release_frame(frame);
    }
    let ret = lower.reg(Kind::SIGNED64)?;
    lower.emit(Op::Const(ret, 0))?;
    lower.emit(Op::Return(ret))?;
    Some(Program {
        direct_leaf: false,
        wbc_annotations: typed,
        params: 0,
        kinds: lower.kinds.into_boxed_slice(),
        ops: lower.ops.into_boxed_slice(),
        result: Kind::SIGNED64,
    })
}

impl Lower<'_> {
    fn store_global_initializer(&mut self, g: &crate::checker::GlobalDef, value: Reg) -> Option<()> {
        if let Some(spec) = self.shared_collection_spec(&g.ty) {
            self.emit(Op::SharedCollectionGlobal { reg: value, module: g.module,
                name: g.name.clone().into_boxed_str(), spec, get: false, span: g.span })?;
            self.end_owner_temps(0, g.span)?;
        } else {
            self.emit(Op::GlobalSet { module: g.module, name: g.name.clone().into_boxed_str(),
                input: value, span: g.span })?;
        }
        Some(())
    }

    fn default_global(&mut self, ty: &Type, kind: Kind, span: Span) -> Option<Reg> {
        let dst = self.reg(kind)?;
        if let Some(spec)=self.shared_collection_spec(ty){self.owner_expressions+=1;self.shared_collection_owner(super::SharedCollectionOwnerOp::New,dst,None,spec,span)?;return Some(dst);}
        match ty {
            Type::Str => {
                self.emit(Op::StrConst(dst, Box::from("")))?;
            }
            Type::Bytes => {
                let zero = self.reg(Kind::SIGNED64)?;
                self.emit(Op::Const(zero, 0))?;
                self.emit(Op::Builtin { dst, builtin: BUILTIN_BYTES_NEW,
                    args: vec![zero].into_boxed_slice(), span })?;
            }
            Type::Json => {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_JSON_NULL,
                    args: Box::from([]),
                    span,
                })?;
            }
            Type::Array(_) => {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_ARRAY_NEW,
                    args: Box::from([]),
                    span,
                })?;
            }
            Type::List(_) | Type::ReadOnlyList(_) => {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_LIST_NEW,
                    args: Box::from([]),
                    span,
                })?;
            }
            Type::Map(_, _) | Type::ReadOnlyMap(_, _) => {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_MAP_NEW,
                    args: Box::from([]),
                    span,
                })?;
            }
            Type::Set(_) | Type::ReadOnlySet(_) => {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_SET_NEW,
                    args: Box::from([]),
                    span,
                })?;
            }
            Type::Queue(_) => {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_QUEUE_NEW,
                    args: Box::from([]),
                    span,
                })?;
            }
            _ if matches!(kind, Kind::Ref) => return None,
            _ => {
                self.emit(Op::Const(dst, 0))?;
            }
        }
        Some(dst)
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        if let Some(spills)=self.spills.as_mut(){spills.scopes.push(Vec::new());}
        self.scope_pinned.push(Vec::new());
        self.owners.push(Vec::new());
        self.using_scopes.push(Vec::new());
        self.packed_loan_scopes.push(Vec::new());
    }

    fn pop_scope(&mut self) -> Option<()> {
        self.scopes.pop()?;
        if let Some(spills)=self.spills.as_mut(){spills.scopes.pop()?;}
        self.owners.pop()?;
        self.using_scopes.pop()?;
        for (site,_) in self.packed_loan_scopes.pop()?{self.packed_loans.remove(&site);}
        for reg in self.scope_pinned.pop()? {
            if let Some(pinned) = self.pinned.get_mut(reg.index()) {
                if *pinned {
                    *pinned = false;
                    let kind = self.kinds[reg.index()];
                    self.free.push((kind, reg));
                }
            }
        }
        Some(())
    }

    fn shared_collection_spec(&self,ty:&Type)->Option<super::SharedCollectionSpec>{
        use crate::hybrid::typed_collection_wire::Key;
        let (inner,key)=match ty{Type::List(inner)=>(inner,Key::Index),Type::Map(k,inner)=>(inner,match k.as_ref(){Type::Str=>Key::String,Type::Bool=>Key::Bool,Type::Int(IntTy::I64)=>Key::I64,Type::Int(_)=>Key::I32,Type::UInt(crate::types::UIntTy::U64)=>Key::U64,Type::UInt(_)=>Key::U32,_=>return None}),_=>return None};
        let element=self.shared_key(inner)?.into_boxed_str();Some(super::SharedCollectionSpec{element,key:key as u8})
    }
    fn shared_collection_owner(&mut self,op:super::SharedCollectionOwnerOp,dst:Reg,input:Option<Reg>,spec:super::SharedCollectionSpec,span:Span)->Option<()>{self.emit(Op::SharedCollectionOwner{op,dst,input,spec,span})?;Some(())}
    fn shared_collection_call(&mut self,receiver:&Expr,call_args:&[Expr],dst:Reg,want:Kind,spec:super::SharedCollectionSpec,name:&str,span:Span)->Option<Reg>{
        use crate::hybrid::typed_collection_wire::{Action,Descriptor,Key};use Action::*;
        let action=match name{"Push"|"Add"=>Push,"Get"=>Get,"Set"=>Set,"Insert"=>Insert,"Remove"|"RemoveAt"=>Remove,"Pop"=>Pop,"Clear"=>Clear,"Len"=>Len,"IsEmpty"=>IsEmpty,"Has"=>Has,"Last"=>Last,"Swap"=>Swap,"Reverse"=>Reverse,_=>return None};
        let desc=Descriptor::decode(1|((spec.key as u32)<<20))?;if action.arity(desc)? as usize!=call_args.len()+1{return None;}
        let mut args=vec![self.expr(receiver)?];for(i,arg)in call_args.iter().enumerate(){let offset=i as u8+1;let value=if action.class_arg(desc)==Some(offset){self.expr(arg)?}else if desc.key==Key::Index{self.index_arg(arg)?}else{let value=self.expr(arg)?;let key_kind=match desc.key{Key::String=>Kind::Str,Key::Bool=>Kind::Bool,Key::I32=>Kind::Integer(Integer::Signed(IntTy::I32)),Key::U32=>Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)),Key::I64=>Kind::SIGNED64,Key::U64=>Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)),Key::Index=>unreachable!()};self.coerce_literal(arg,value,key_kind)?};args.push(value);}
        let actual=if action.class_result(){Kind::Ref}else if action==Len{Kind::Integer(Integer::Signed(IntTy::I32))}else if action.scalar_result(){Kind::Bool}else{Kind::Void};
        let real=if actual==Kind::Void||want==actual{dst}else{self.reg(actual)?};self.emit(Op::SharedCollectionCall{dst:real,args:args.into_boxed_slice(),spec,action:action as u8,span})?;
        if want==Kind::Void||real==dst{Some(dst)}else{let converted=self.coerce_kind(real,want)?;self.emit(Op::Copy(dst,converted))?;Some(dst)}
    }
    fn shared_key(&self,ty:&Type)->Option<String>{
        let Type::Struct(key)=ty else{return None;};
        (self.shared_classes&&self.project.wbc_shared_class_candidates.get_or_init(||crate::ir::shared_class_owner::candidates(self.project)).as_ref().is_ok_and(|keys|keys.contains(key))).then(||key.clone())
    }
    fn owner_op(&mut self, builtin: u32, reg: Reg, span: Span) -> Option<()> {
        self.emit(Op::Builtin {
            dst: reg,
            builtin,
            args: Box::new([reg]),
            span,
        })?;
        Some(())
    }

    // A normal return transfers the result through the existing owner frame
    // protocol. Retire only the lexical list carriers explicitly after the
    // return operand is evaluated; other owner handling stays unchanged.
    fn end_local_rc_lists(&mut self,span:Span)->Option<()>{
        for i in (0..self.owners.len()).rev(){for j in (0..self.owners[i].len()).rev(){
            let (reg,owner)=self.owners[i][j];
            if owner==LexicalOwner::LocalRcList{self.owner_op(crate::hybrid::bytecode::BUILTIN_LOCAL_RC_LIST_RELEASE,reg,span)?;}
        }}
        Some(())
    }

    fn end_scopes(&mut self, from: usize, span: Span) -> Option<()> {
        for i in (from..self.owners.len()).rev(){
            if let Some(spills)=self.spills.as_ref(){let count=spills.scopes.get(i)?.len();for j in (0..count).rev(){let(slot,kind)=self.spills.as_ref()?.scopes[i][j];self.emit(Op::SpillClear{slot,kind})?;}}
            for j in (0..self.packed_loan_scopes[i].len()).rev(){self.owner_op(crate::ir::packed_wbc::Op::End.id(),self.packed_loan_scopes[i][j].1,span)?;}
            for j in (0..self.using_scopes[i].len()).rev(){self.owner_op(BUILTIN_USING_RELEASE,self.using_scopes[i][j],span)?;}
            for j in (0..self.owners[i].len()).rev(){
                let (reg,owner)=self.owners[i][j];
                match owner{LexicalOwner::LocalRcList=>self.owner_op(crate::hybrid::bytecode::BUILTIN_LOCAL_RC_LIST_RELEASE,reg,span)?,LexicalOwner::Class=>{self.emit(Op::ReleaseOwnedObj{owner:reg,span})?;},LexicalOwner::Shared=>{let key=self.shared_owner_keys.get(&reg.index())?.clone().into_boxed_str();self.emit(Op::ReleaseSharedClass{owner:reg,key,span})?;},LexicalOwner::SharedMaybeMoved=>{let key=self.shared_owner_keys.get(&reg.index())?.clone().into_boxed_str();self.emit(Op::ReleaseMaybeMovedClass{owner:reg,key,span})?;},LexicalOwner::Collection|LexicalOwner::CollectionMaybeMoved=>{let spec=self.collection_owner_specs.get(&reg.index())?.clone();self.shared_collection_owner(if owner==LexicalOwner::Collection{super::SharedCollectionOwnerOp::Release}else{super::SharedCollectionOwnerOp::ReleaseMaybeMoved},reg,None,spec,span)?;},LexicalOwner::Scalar=>self.owner_op(crate::hybrid::bytecode::BUILTIN_SCALAR_SUM_RELEASE,reg,span)?,LexicalOwner::Strong=>self.owner_op(BUILTIN_OWNER_RELEASE,reg,span)?,}
            }
        }
        Some(())
    }

    fn end_owner_temps(&mut self, start: usize, span: Span) -> Option<()> {
        if self.owner_expressions != start {
            let dst = self.reg(Kind::SIGNED64)?;
            self.emit(Op::Builtin {
                dst,
                builtin: if self.scalar_sum_seen{crate::hybrid::bytecode::BUILTIN_SCALAR_SUM_END_TEMPS}else{BUILTIN_OWNER_END_TEMPS},
                args: Box::new([]),
                span,
            })?;
        }
        Some(())
    }

    fn reg(&mut self, kind: Kind) -> Option<Reg> {
        let reg = if let Some(pos) = self.free.iter().rposition(|(k, _)| *k == kind) {
            self.free.swap_remove(pos).1
        } else {
            if self.kinds.len() == MAX_REGISTERS {
                return None;
            }
            let reg = Reg(self.kinds.len() as u8);
            self.kinds.push(kind);
            self.pinned.push(false);
            reg
        };
        if let Some(frame) = self.frames.last_mut() {
            frame.push(reg);
        }
        Some(reg)
    }

    /// Allocate a register that never reuses an earlier temporary. Range
    /// cursor/limit registers are globally hidden to the verifier, so they
    /// must not have been written anywhere earlier in the program.
    fn reg_fresh_pinned(&mut self, kind: Kind) -> Option<Reg> {
        if self.kinds.len() == MAX_REGISTERS {
            return None;
        }
        let reg = Reg(self.kinds.len() as u8);
        self.kinds.push(kind);
        self.pinned.push(true);
        Some(reg)
    }

    fn pin(&mut self, reg: Reg) {
        if let Some(slot) = self.pinned.get_mut(reg.index()) {
            *slot = true;
        }
    }

    fn release_frame(&mut self, frame: Vec<Reg>) {
        for reg in frame {
            if self.pinned.get(reg.index()).copied().unwrap_or(false) {
                continue;
            }
            if self.free.iter().any(|(_, held)| *held == reg) {
                continue;
            }
            let kind = self.kinds[reg.index()];
            self.free.push((kind, reg));
        }
    }

    // A StopOn operand has no successor use of its value after the
    // consuming Copy and (for the left operand) If. The enclosing result
    // remains live across both paths. Preserve everything except plain
    // scalar temporaries whose operand started no checked owner lifetime.
    // Pinned locals cannot be released by release_frame.
    fn end_stop_on_operand(&mut self, owners_before: usize) -> Option<()> {
        let frame = self.frames.pop()?;
        if self.owner_expressions != owners_before {
            self.frames.last_mut()?.extend(frame);
            return Some(());
        }
        let (plain, retained): (Vec<_>, Vec<_>) = frame.into_iter().partition(|reg|
            matches!(self.kinds[reg.index()], Kind::Bool | Kind::Integer(_) | Kind::Float(_)));
        self.frames.last_mut()?.extend(retained);
        self.release_frame(plain);
        Some(())
    }

    fn emit(&mut self, op: Op) -> Option<usize> {
        let at = self.ops.len();
        if at >= if self.spills.is_some(){super::spill::MAX_IR_OPS}else{MAX_OPS} {
            return None;
        }
        self.ops.push(op);
        Some(at)
    }

    fn patch(&mut self, at: usize) {
        let next = self.ops.len();
        match &mut self.ops[at] {
            Op::If { target, .. } | Op::Jump(target) => *target = next,
            Op::RangeCheck { exit, .. } | Op::WhileHead { exit, .. } => *exit = next,
            _ => unreachable!("lowerer only patches branches"),
        }
    }

    /// True means a reachable fallthrough. Source was fully checked earlier.
    fn body(&mut self, body: &Body, child: bool) -> Option<bool> {
        if child {
            self.push_scope();
        }
        let mut live = true;
        for stmt in body.executable_prefix() {
            if !live {
                break;
            }
            self.emit(Op::Statement(body.span))?;
            self.frames.push(Vec::new());
            let owners_before = self.owner_expressions;
            let next_live = match &stmt.op {
                Statement::Bind { name, init }
                    if self.wbc_annotations && crate::ir::owned_transfer(self.project, init, None).ok()?.is_some() =>
                {
                    let plan=crate::ir::owned_transfer(self.project,init,None).ok()??;
                    if plan.owns_first(){self.bind_owned_pair(name,init,plan,stmt.span)?;}
                    else{self.bind_owned_tagged(name,init,plan,stmt.span)?;}
                    true
                }
                Statement::Bind { init, .. }
                    if self.wbc_annotations && crate::ir::packed_record_init(self.project, init).ok()?.is_some() =>
                {
                    let packed = crate::ir::packed_record_init(self.project, init).ok()??;
                    let mut rows = Vec::with_capacity(packed.layout.rows());
                    for item in packed.items {
                        let row = self.expr(item)?;
                        if self.kinds[row.index()] != Kind::Ref { return None; }
                        self.pin(row);
                        self.scope_pinned.last_mut()?.push(row);
                        rows.push(row);
                    }
                    self.packed_rows.insert(init.id, rows);
                    true
                }
                Statement::Bind { init, .. } if self.wbc_annotations && crate::ir::packed_span_binding(self.project,self.module,init).ok()?.is_some()=>{
                    let plan=crate::ir::packed_span_binding(self.project,self.module,init).ok()??;
                    self.packed_bind_loan(plan,stmt.span)?;true
                }
                Statement::Bind { init, .. } if self.wbc_annotations && crate::ir::packed_binding(self.project,self.module,init).ok()?.is_some()=>{
                    let plan=crate::ir::packed_binding(self.project,self.module,init).ok()??;
                    self.packed_bind_owner(plan,stmt.span)?;true
                }
                Statement::Bind { name, init } => {
                    let reg = self.expr(init)?;
                    let ty=self.project.types.get(init.id as usize)?;
                    if self.spills.is_some(){
                        if !super::spill::source_primitive(ty){return None;}
                        let kind=self.kinds[reg.index()];super::spill::tag(kind)?;
                        let spills=self.spills.as_mut()?;let slot=spills.next;if slot as usize>=super::spill::MAX_SLOTS{return None;}spills.next=slot.checked_add(1)?;
                        spills.scopes.last_mut()?.push((slot,kind));
                        self.emit(Op::SpillStore{input:reg,slot,kind})?;
                        if self.scopes.last_mut()?.insert(name.clone(),LocalBinding::Spill{slot,kind}).is_some(){return None;}
                        // No pin: the initializer is an ordinary expression temporary.
                        true
                    }else{
                    let scalar=self.wbc_annotations&&scalar_sum_owner_type(ty);
                    if self.local_rc_lists.roots.contains_key(&init.id){self.owners.last_mut()?.push((reg,LexicalOwner::LocalRcList));}
                    else if self.scoped_classes.roots.contains(&init.id){self.owners.last_mut()?.push((reg,LexicalOwner::Class));}
                    else if let Some(spec)=self.shared_collection_spec(ty){
                        if let Some(site)=self.project.typed_container_move(init.id){if site.module!=self.module||site.assignment||site.ty!=*ty{return None;}let source=self.local(&site.source)?;if source==reg||self.collection_owner_specs.get(&source.index())!=Some(&spec){return None;}let(_,owner)=self.owners.iter_mut().flatten().find(|(r,_)|*r==source)?;if *owner!=LexicalOwner::Collection{return None;}*owner=LexicalOwner::CollectionMaybeMoved;self.shared_collection_owner(super::SharedCollectionOwnerOp::Move,reg,Some(source),spec.clone(),stmt.span)?;}else{self.shared_collection_owner(super::SharedCollectionOwnerOp::Bind,reg,Some(reg),spec.clone(),stmt.span)?;}
                        self.collection_owner_specs.insert(reg.index(),spec);self.owners.last_mut()?.push((reg,LexicalOwner::Collection));
                    }
                    else if let Some(key)=self.shared_key(ty){
                        if let Some(plan)=self.project.source_class_moves.by_expr.get(&init.id){
                            if plan.module!=self.module||plan.owner!=key{return None;}
                            let source=self.local(&plan.source)?;
                            if source==reg||self.shared_owner_keys.get(&source.index())!=Some(&key){return None;}
                            let (_,old)=self.owners.iter_mut().flatten().find(|(r,_)|*r==source)?;
                            if *old!=LexicalOwner::Shared{return None;}
                            *old=LexicalOwner::SharedMaybeMoved;
                            self.emit(Op::MoveSharedClass{dst:reg,source,key:key.clone().into_boxed_str(),span:stmt.span})?;
                        }else{self.emit(Op::BindSharedClass{dst:reg,input:reg,key:key.clone().into_boxed_str(),span:stmt.span})?;}
                        self.shared_owner_keys.insert(reg.index(),key);self.owners.last_mut()?.push((reg,LexicalOwner::Shared));
                    }
                    else if scalar||is_scoped_owner(ty)||(self.wbc_annotations&&task_list_type(ty)) {
                        self.owner_op(if scalar{crate::hybrid::bytecode::BUILTIN_SCALAR_SUM_BIND}else{BUILTIN_OWNER_BIND},reg,stmt.span)?;
                        self.owners.last_mut()?.push((reg,if scalar{LexicalOwner::Scalar}else{LexicalOwner::Strong}));
                    }
                    self.pin(reg);
                    self.scope_pinned.last_mut()?.push(reg);
                    self.scopes.last_mut()?.insert(name.clone(), LocalBinding::Register(reg));
                    true
                    }
                }
                Statement::Assign(store) => {
                    self.store(store, stmt.span)?;
                    true
                }
                Statement::Range {
                    id,
                    binding,
                    bounds,
                    body,
                } => {
                    self.range(*id, binding, bounds, body, stmt.span)?;
                    true
                }
                Statement::While {
                    id,
                    condition,
                    body,
                } => {
                    let mut work = 0;
                    if self.definite_control
                        && inert_checked_bool(self.project, condition, 0) == Some(true)
                        && one_visit_paths(self.project, body, *id, 0, &mut work)
                            .is_some_and(|p| !p.next && !p.continues)
                    {
                        // The checked decision is inert and the body has no
                        // iteration edge. Keep a real lexical loop destination
                        // for cleanup on each break, without a fake false path.
                        self.loops.push(LoopEdges { id: *id, outer_scopes: self.owners.len(),
                            breaks: Vec::new(), continues: Vec::new() });
                        let body_live = self.body(body, true)?;
                        let edges = self.loops.pop()?;
                        if body_live || !edges.continues.is_empty() { return None; }
                        let live = !edges.breaks.is_empty();
                        for jump in edges.breaks { self.patch(jump); }
                        live
                    } else {
                        self.while_loop(*id, condition, body)?;
                        true
                    }
                }
                Statement::Jump(jump) => {
                    self.end_scopes(self.loops.last()?.outer_scopes, stmt.span)?;
                    let at = self.emit(Op::Jump(usize::MAX))?;
                    let target = self.loops.last_mut()?;
                    if target.id != jump.loop_id() {
                        return None;
                    }
                    match jump {
                        Jump::Break(_) => target.breaks.push(at),
                        Jump::Continue(_) => target.continues.push(at),
                    }
                    false
                }
                Statement::Evaluate(expr) => {
                    self.expr(expr)?;
                    true
                }
                Statement::PropagateResult {
                    success,
                    operand,
                    plan,
                } => self.propagate_result(success, operand, *plan, stmt.span)?,
                Statement::Return(Some(expr)) => {
                    let reg = if let Some(checked) = self.project.const_eval_return(expr.id) {
                        let dst = self.reg(self.result)?;
                        match checked {
                            crate::ir::ConstantScalar::Bool(value)
                                if self.result == Kind::Bool =>
                            {
                                self.emit(Op::Const(dst, i64::from(value)))?;
                            }
                            crate::ir::ConstantScalar::Integer { bits, .. }
                                if matches!(self.result, Kind::Integer(_)) =>
                            {
                                self.emit(Op::Const(dst, bits))?;
                            }
                            _ => return None,
                        }
                        dst
                    } else {
                        self.expr(expr)?
                    };
                    let reg = if self.wbc_annotations && matches!(self.result, Kind::Float(_)) {
                        self.coerce_kind(reg, self.result)?
                    } else if self.wbc_annotations && self.result.integer().is_some() && self.kinds[reg.index()].integer().is_some() {
                        // A return can contextually extend a narrow binding.
                        // Do not use the legacy generic narrowing path.
                        self.coerce_global_widen(reg, self.result)?
                    } else {
                        reg
                    };
                    if self.kinds[reg.index()] != self.result {
                        return None;
                    }
                    let reg=if let Some(spec)=self.shared_collection_spec(self.project.types.get(expr.id as usize)?){let result=self.reg(Kind::Ref)?;self.shared_collection_owner(super::SharedCollectionOwnerOp::Return,result,Some(reg),spec,stmt.span)?;result}else{reg};
                    self.end_local_rc_lists(stmt.span)?;
                    self.emit(Op::Return(reg))?;
                    false
                }
                Statement::Return(None) => {
                    if self.result != Kind::Void {
                        return None;
                    }
                    self.end_local_rc_lists(stmt.span)?;
                    self.emit(Op::ReturnVoid)?;
                    false
                }
                Statement::Spawn(call) => {
                    self.expr(call)?;
                    true
                }
                Statement::Scope(body) => self.body(body, true)?,
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    if self.definite_control {
                        if let Some(decision) = inert_checked_bool(self.project, condition, 0) {
                            if decision { self.body(if_true, true)? }
                            else if let Some(other) = if_false { self.body(other, true)? }
                            else { true }
                        } else {
                            self.branch(condition, if_true, if_false.as_ref(), owners_before, stmt.span)?
                        }
                    } else {
                        self.branch(condition, if_true, if_false.as_ref(), owners_before, stmt.span)?
                    }
                }
                _ => return None,
            };
            if next_live && !matches!(stmt.op, Statement::Branch { .. } | Statement::Scope(_)
                | Statement::Range { .. } | Statement::While { .. })
            {
                self.end_owner_temps(owners_before, stmt.span)?;
            }
            let frame = self.frames.pop()?;
            self.release_frame(frame);
            live = next_live;
            if live {
                self.emit(Op::EndStatement)?;
            }
        }
        if child {
            if live {
                self.end_scopes(self.owners.len() - 1, body.span)?;
            }
            self.pop_scope()?;
        }
        Some(live)
    }

    // Existing dynamic branch lowering, unchanged for every unproved condition.
    fn branch(&mut self, condition: &Expr, if_true: &Body, if_false: Option<&Body>, owners_before: usize, span: Span) -> Option<bool> {
        let input = self.expr(condition)?;
        self.end_owner_temps(owners_before, span)?;
        let otherwise = self.emit(Op::If {
            input,
            equals: false,
            target: usize::MAX,
        })?;
        let true_live = self.body(if_true, true)?;
        if let Some(if_false) = if_false {
            let join = if true_live { Some(self.emit(Op::Jump(usize::MAX))?) } else { None };
            self.patch(otherwise);
            let false_live = self.body(if_false, true)?;
            if let Some(join) = join { self.patch(join); }
            Some(true_live || false_live)
        } else {
            self.patch(otherwise);
            Some(true)
        }

    }

    fn binding(&self,name:&str)->Option<LocalBinding>{self.scopes.iter().rev().find_map(|scope|scope.get(name).copied())}
    fn local(&self,name:&str)->Option<Reg>{match self.binding(name)?{LocalBinding::Register(reg)=>Some(reg),LocalBinding::Spill{..}|LocalBinding::OwnedPair{..}|LocalBinding::OwnedTagged{..}=>None}}
    fn read_local(&mut self,name:&str)->Option<Reg>{match self.binding(name)?{LocalBinding::Register(reg)=>Some(reg),LocalBinding::Spill{slot,kind}=>{let dst=self.reg(kind)?;self.emit(Op::SpillLoad{dst,slot,kind})?;Some(dst)},LocalBinding::OwnedPair{..}|LocalBinding::OwnedTagged{..}=>None}}

    fn owned_pair_slots(&self, source:&Expr, declaration:crate::ast::ExprId)->Option<[Reg;2]> {
        let ExprKind::Ident(name)=&source.kind else{return None;};
        let LocalBinding::OwnedPair{declaration:actual,owners}=self.binding(name)? else{return None;};
        (actual==declaration).then_some(owners)
    }

    // The existing OWNER_BIND runtime distinguishes a fresh temporary
    // (transfer) from a lexical claim (retain). Acquire into a new register
    // even for identical Arc members: every lane must get its own claim.
    fn acquire_pair_claim(&mut self, source:Reg, span:Span)->Option<Reg> {
        if self.kinds[source.index()]!=Kind::Ref{return None;}
        let slot=self.reg(Kind::Ref)?;
        self.emit(Op::Copy(slot,source))?;
        self.owner_op(BUILTIN_OWNER_BIND,slot,span)?;
        Some(slot)
    }
    fn acquire_owned_pair(&mut self, rhs:&Expr, plan:crate::ir::OwnedTransfer<'_>, span:Span)->Option<[Reg;2]> {
        use crate::ir::OwnedInput;
        if !plan.owns_first(){return None;}
        match plan.input {
            OwnedInput::Copy{source}=>{
                let old=self.owned_pair_slots(rhs,source)?;
                let first=self.acquire_pair_claim(old[0],span)?;
                let second=self.acquire_pair_claim(old[1],span)?;
                Some([first,second])
            }
            OwnedInput::Pair{owners,retained:_}=>{
                // Source proof has already certified exact declaration order,
                // Arc<int64>, and the fresh/retained origins of both operands.
                let first_value=self.expr(owners[0])?;
                let first=self.acquire_pair_claim(first_value,owners[0].span)?;
                // A failure during the second expression unwinds the first
                // runtime owner claim at the mandatory owner-frame exit.
                // No previous destination has been retired on this edge.
                let last_value=self.expr(owners[1])?;
                let last=self.acquire_pair_claim(last_value,owners[1].span)?;
                Some([first,last])
            }
            OwnedInput::New{..}=>None,
        }
    }
    fn bind_owned_pair(&mut self,name:&str,init:&Expr,plan:crate::ir::OwnedTransfer<'_>,span:Span)->Option<()> {
        let declaration=plan.destination;
        let owners=self.acquire_owned_pair(init,plan,span)?;
        for owner in owners {
            self.pin(owner);
            self.scope_pinned.last_mut()?.push(owner);
            self.owners.last_mut()?.push((owner,LexicalOwner::Strong));
        }
        // Preserve ordinary lexical name shadowing while prohibiting all
        // generic local/Ref reads from the pair binding.
        if self.scopes.last_mut()?.insert(name.to_owned(),LocalBinding::OwnedPair{declaration,owners}).is_some(){return None;}
        Some(())
    }
    fn replace_owned_pair(&mut self,store:&Store,plan:crate::ir::OwnedTransfer<'_>,span:Span)->Option<()> {
        let previous=self.owned_pair_slots(&store.target,plan.destination)?;
        // Complete RHS first, acquiring both new runtime claims before any
        // old release. Self-copy and repeated identical fields stay neutral.
        let next=self.acquire_owned_pair(&store.rhs,plan,span)?;
        for old in previous.into_iter().rev(){self.owner_op(BUILTIN_OWNER_RELEASE,old,span)?;}
        for (old,new) in previous.into_iter().zip(next){self.emit(Op::Copy(old,new))?;}
        Some(())
    }
    fn owned_tagged_slots(&self,source:&Expr,declaration:crate::ast::ExprId)->Option<(Reg,Reg)>{
        let ExprKind::Ident(name)=&source.kind else{return None;};
        let LocalBinding::OwnedTagged{declaration:actual,tag,owner}=self.binding(name)? else{return None;};
        let tag_kind=Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32));
        (actual==declaration&&self.kinds[tag.index()]==tag_kind&&self.kinds[owner.index()]==Kind::Ref).then_some((tag,owner))
    }
    fn acquire_owned_tagged(&mut self,rhs:&Expr,plan:crate::ir::OwnedTransfer<'_>,span:Span)->Option<(Reg,Reg)>{
        use crate::ir::OwnedInput;
        if plan.owns_first(){return None;}
        let tag_kind=Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32));
        match plan.input{
            OwnedInput::Copy{source}=>{
                let (old_tag,old_owner)=self.owned_tagged_slots(rhs,source)?;
                let tag=self.reg(tag_kind)?;
                self.emit(Op::Copy(tag,old_tag))?;
                let owner=self.acquire_pair_claim(old_owner,span)?;
                Some((tag,owner))
            }
            OwnedInput::New{tag,owner,retained:_}=>{
                // ConstructorPlan already verifies the declared unsigned slot;
                // recheck the exact checked operand before contextual lowering.
                if !crate::layout::unsigned_operand(crate::types::UIntTy::U32,self.project.types.get(tag.id as usize)?){return None;}
                let value=self.expr(tag)?;
                let tag_value=self.coerce_literal(tag,value,tag_kind)?;
                if self.kinds[tag_value.index()]!=tag_kind{return None;}
                // Declaration order, not literal spelling. Freeze the scalar
                // before evaluating/acquiring the potentially fallible owner.
                let tag_slot=self.reg(tag_kind)?;
                self.emit(Op::Copy(tag_slot,tag_value))?;
                let owner_value=self.expr(owner)?;
                let owner_slot=self.acquire_pair_claim(owner_value,owner.span)?;
                Some((tag_slot,owner_slot))
            }
            OwnedInput::Pair{..}=>None,
        }
    }
    fn bind_owned_tagged(&mut self,name:&str,init:&Expr,plan:crate::ir::OwnedTransfer<'_>,span:Span)->Option<()>{
        let declaration=plan.destination;
        let (tag,owner)=self.acquire_owned_tagged(init,plan,span)?;
        for lane in [tag,owner]{self.pin(lane);self.scope_pinned.last_mut()?.push(lane);}
        self.owners.last_mut()?.push((owner,LexicalOwner::Strong));
        if self.scopes.last_mut()?.insert(name.to_owned(),LocalBinding::OwnedTagged{declaration,tag,owner}).is_some(){return None;}
        Some(())
    }
    fn replace_owned_tagged(&mut self,store:&Store,plan:crate::ir::OwnedTransfer<'_>,span:Span)->Option<()>{
        let (old_tag,old_owner)=self.owned_tagged_slots(&store.target,plan.destination)?;
        // Keep the old record intact until both new lanes are fully evaluated.
        // Only the old Arc claim is retired. The tag is plain U32, never a Ref.
        let (tag,owner)=self.acquire_owned_tagged(&store.rhs,plan,span)?;
        self.owner_op(BUILTIN_OWNER_RELEASE,old_owner,span)?;
        self.emit(Op::Copy(old_tag,tag))?;
        self.emit(Op::Copy(old_owner,owner))?;
        Some(())
    }
    fn store_spill(&mut self,slot:u32,dst_kind:Kind,store:&Store,span:Span)->Option<()>{
        let src=match store.value_plan(){
          StoreValue::Set(rhs)=>{let src=self.expr(rhs)?;if matches!(self.project.resolutions.get(rhs.id as usize),Some(Res::Global{..}))&&!kind_same(self.kinds[src.index()],dst_kind){self.coerce_global_widen(src,dst_kind)?}else{self.coerce_kind(src,dst_kind)?}},
          StoreValue::Compound{read,operator,rhs}=>{
              let left=self.expr(read)?;let right=self.expr(rhs)?;let kind=Kind::of(&store.ty)?;super::spill::tag(kind)?;
              let tmp=self.reg(kind)?;
              if dst_kind==kind&&matches!(kind,Kind::Integer(_)|Kind::Float(_)){self.wbc_numeric_update(tmp,left,right,operator,span)?;}
              else{let left=self.coerce_kind(left,kind)?;let right=self.coerce_kind(right,kind)?;self.emit(Op::Binary{dst:tmp,operator,left,right,width:kind.integer(),span})?;}
              self.coerce_kind(tmp,dst_kind)?
          }
        };self.emit(Op::SpillStore{input:src,slot,kind:dst_kind})?;Some(())
    }

    // Select a checked POD row without truncating a wide index. Reads
    // snapshot the current value. Writes replace only the selected slot
    // after the complete RHS, never mutating an earlier snapshot.
    fn packed_access(
        &mut self,
        declaration: crate::ast::ExprId,
        index: &Expr,
        write: Option<Reg>,
        span: Span,
    ) -> Option<Reg> {
        let rows = self.packed_rows.get(&declaration)?.clone();
        let index = self.expr(index)?;
        let index = if self.kinds[index.index()] == Kind::SIGNED64 {
            index
        } else {
            let wide = self.reg(Kind::SIGNED64)?;
            self.emit(Op::CastInteger { dst: wide, input: index })?;
            wide
        };
        let result = if let Some(src) = write {
            if self.kinds[src.index()] != Kind::Ref { return None; }
            src
        } else {
            let dst = self.reg(Kind::Ref)?;
            // The verifier also sees the syntactic fallthrough of Panic.
            self.emit(Op::Copy(dst, *rows.first()?))?;
            dst
        };
        let position = self.reg(Kind::SIGNED64)?;
        let equal = self.reg(Kind::Bool)?;
        let mut exits = Vec::with_capacity(rows.len());
        for (i, row) in rows.into_iter().enumerate() {
            self.emit(Op::Const(position, i as i64))?;
            self.emit_equality(equal, index, position, false, span)?;
            let next = self.emit(Op::If { input: equal, equals: false, target: usize::MAX })?;
            self.emit(if let Some(src) = write { Op::Copy(row, src) } else { Op::Copy(result, row) })?;
            exits.push(self.emit(Op::Jump(usize::MAX))?);
            self.patch(next);
        }
        let message = self.reg(Kind::Str)?;
        self.emit(Op::StrConst(message, crate::ir::PACKED_INDEX_ERROR.into()))?;
        self.emit(Op::Builtin {
            dst: position, builtin: BUILTIN_PANIC, args: vec![message].into_boxed_slice(), span,
        })?;
        for exit in exits { self.patch(exit); }
        Some(result)
    }

    /// Both operands have already been evaluated. A wider RHS must not be
    /// narrowed before division or remainder. Round or wrap only on write.
    fn wbc_numeric_update(
        &mut self, dst: Reg, left: Reg, right: Reg, operator: BinOp, span: Span,
    ) -> Option<()> {
        let target = self.kinds[dst.index()];
        let rhs = self.kinds[right.index()];
        let narrow = Kind::Float(crate::types::FloatTy::F32);
        let wide = Kind::Float(crate::types::FloatTy::F64);
        let compute = match (target, rhs) {
            (Kind::Float(_), Kind::Float(_)) => {
                if target == wide || rhs == wide || operator == BinOp::Mod { wide } else { narrow }
            }
            (Kind::Integer(a), Kind::Integer(b)) => {
                if b.bits() > a.bits() { Kind::Integer(b) } else { target }
            }
            _ => return None,
        };
        let mut operand = |reg: Reg| -> Option<Reg> {
            if self.kinds[reg.index()] == compute { return Some(reg); }
            if compute.integer().is_some() {
                let wider = self.reg(compute)?;
                self.emit(Op::CastInteger { dst: wider, input: reg })?;
                Some(wider)
            } else {
                self.coerce_kind(reg, compute)
            }
        };
        let left = operand(left)?;
        let right = operand(right)?;
        let tmp = if target == compute { dst } else { self.reg(compute)? };
        self.emit(Op::Binary { dst: tmp, operator, left, right, width: compute.integer(), span })?;
        if tmp != dst {
            if target == narrow {
                self.emit(Op::Builtin {
                    dst, builtin: BUILTIN_F32_FROM_F64, args: vec![tmp].into_boxed_slice(), span,
                })?;
            } else {
                self.emit(Op::CastInteger { dst, input: tmp })?;
            }
        }
        Some(())
    }

    fn store(&mut self, store: &Store, span: Span) -> Option<()> {
        if self.wbc_annotations {
            if let Some(plan)=crate::ir::owned_transfer(self.project,&store.rhs,Some(store)).ok()? {
                return if plan.owns_first(){self.replace_owned_pair(store,plan,span)}else{self.replace_owned_tagged(store,plan,span)};
            }
        }
        match store.destination() {
            Place::PackedRecord { declaration, index, .. } if self.wbc_annotations => {
                let StoreValue::Set(rhs) = store.value_plan() else { return None; };
                let value = self.expr(rhs)?;
                self.packed_access(declaration, index, Some(value), span)?;
                Some(())
            }
            Place::Local(name) => {
                if let LocalBinding::Spill{slot,kind}=self.binding(name)?{return self.store_spill(slot,kind,store,span);}
                let dst = self.local(name)?;
                if self.owners.iter().flatten().any(|(r,owner)|*r==dst&&matches!(owner,LexicalOwner::Class|LexicalOwner::LocalRcList)){return None;}
                let dst_kind = self.kinds[dst.index()];
                let kind = Kind::of(&store.ty)?;
                match store.value_plan() {
                    StoreValue::Set(rhs) => {
                        let src = self.expr(rhs)?;
                        let src = if matches!(
                            self.project.resolutions.get(rhs.id as usize),
                            Some(Res::Global { .. })
                        ) && !kind_same(self.kinds[src.index()], dst_kind)
                        {
                            self.coerce_global_widen(src, dst_kind)?
                        } else {
                            self.coerce_kind(src, dst_kind)?
                        };
                        if let Some((_,owner))=self.owners.iter().flatten().find(|(reg,_)|*reg==dst).copied().filter(|(_,owner)|match owner{LexicalOwner::Scalar=>self.wbc_annotations&&scalar_sum_owner_type(&store.ty),LexicalOwner::Strong=>is_scoped_owner(&store.ty)||(self.wbc_annotations&&task_list_type(&store.ty)),LexicalOwner::LocalRcList|LexicalOwner::Class|LexicalOwner::Shared|LexicalOwner::SharedMaybeMoved|LexicalOwner::Collection|LexicalOwner::CollectionMaybeMoved=>false}) {
                            let scalar=owner==LexicalOwner::Scalar;
                            // Evaluate and adopt first, including when the RHS
                            // borrows the slot being overwritten.
                            self.owner_op(if scalar{crate::hybrid::bytecode::BUILTIN_SCALAR_SUM_BIND}else{BUILTIN_OWNER_BIND},src,span)?;
                            self.owner_op(if scalar{crate::hybrid::bytecode::BUILTIN_SCALAR_SUM_RELEASE}else{BUILTIN_OWNER_RELEASE},dst,span)?;
                        }
                        if let Some(spec)=self.shared_collection_spec(&store.ty){
                            let (_,dest_owner)=self.owners.iter().flatten().find(|(reg,owner)|*reg==dst&&matches!(owner,LexicalOwner::Collection|LexicalOwner::CollectionMaybeMoved)).copied()?;
                            if let Some(site)=self.project.typed_container_move(rhs.id){if site.module!=self.module||!site.assignment||site.ty!=store.ty{return None;}let source=self.local(&site.source)?;if source==dst{return Some(());}if self.collection_owner_specs.get(&source.index())!=Some(&spec){return None;}let(_,owner)=self.owners.iter_mut().flatten().find(|(r,_)|*r==source)?;if *owner!=LexicalOwner::Collection{return None;}*owner=LexicalOwner::CollectionMaybeMoved;self.shared_collection_owner(super::SharedCollectionOwnerOp::Move,src,Some(source),spec.clone(),span)?;}else{self.shared_collection_owner(super::SharedCollectionOwnerOp::Bind,src,Some(src),spec.clone(),span)?;}
                            self.shared_collection_owner(if dest_owner==LexicalOwner::Collection{super::SharedCollectionOwnerOp::Release}else{super::SharedCollectionOwnerOp::ReleaseMaybeMoved},dst,None,spec,span)?;
                        }
                        if self.owners.iter().flatten().any(|(reg,owner)|*reg==dst&&*owner==LexicalOwner::Shared){
                            let key=self.shared_owner_keys.get(&dst.index())?.clone().into_boxed_str();
                            self.emit(Op::BindSharedClass{dst:src,input:src,key:key.clone(),span})?;
                            self.emit(Op::ReleaseSharedClass{owner:dst,key,span})?;
                        }
                        if self.scoped_classes.take_reinit.contains(&rhs.id){
                            if !self.scoped_classes.roots.contains(&rhs.id)||self.owners.iter().flatten().any(|(r,_)|*r==dst){return None;}
                            let scope=self.scopes.iter().rposition(|scope|scope.contains_key(name))?;
                            self.owners.get_mut(scope)?.push((dst,LexicalOwner::Class));
                        }
                        self.emit(Op::Copy(dst, src))?;
                    }
                    StoreValue::Compound {
                        read,
                        operator,
                        rhs,
                    } => {
                        let left = self.expr(read)?;
                        let right = self.expr(rhs)?;
                        if self.wbc_annotations && dst_kind == kind
                            && matches!(kind, Kind::Integer(_) | Kind::Float(_))
                        {
                            return self.wbc_numeric_update(dst, left, right, operator, span);
                        }
                        let left = self.coerce_kind(left, kind)?;
                        let right = self.coerce_kind(right, kind)?;
                        // An unannotated integer binding settles to a narrow
                        // type while its initializer register may stay wide.
                        // Compute in the binding's declared type, then widen
                        // the stored slot so later reads keep the same value.
                        let target = if dst_kind == kind {
                            dst
                        } else {
                            self.reg(kind)?
                        };
                        if kind == Kind::Str && operator == BinOp::Add {
                            self.emit(Op::Builtin {
                                dst: target,
                                builtin: BUILTIN_STRING_CONCAT,
                                args: vec![left, right].into_boxed_slice(),
                                span,
                            })?;
                        } else {
                            self.emit(Op::Binary {
                                dst: target,
                                operator,
                                left,
                                right,
                                // Float lanes derive their width from register kinds;
                                // `width` remains the integer arithmetic width contract.
                                width: kind.integer(),
                                span,
                            })?;
                        }
                        if target != dst {
                            let widened = self.coerce_kind(target, dst_kind)?;
                            self.emit(Op::Copy(dst, widened))?;
                        }
                    }
                }
                Some(())
            }
            Place::Field { base, name } => {
                let owner = match self.project.types.get(base.id as usize)? {
                    Type::Struct(key) => {
                        let def = self.project.structs.get(key)?;
                        if def.is_value || !def.type_params.is_empty() {
                            return None;
                        }
                        key.clone()
                    }
                    _ => return None,
                };
                let kind = Kind::of(&store.ty)?;
                match store.value_plan() {
                    StoreValue::Set(rhs) => {
                        if self.wbc_annotations&&crate::hybrid::channel_field::source_kind(&store.ty)==Some(crate::hybrid::channel_field::Kind::String)
                            &&(!self.project.structs.get(&owner).is_some_and(crate::hybrid::channel_field::eligible_class)||!crate::hybrid::channel_field::string_flow(self.project).stores.contains(&rhs.id)){return None;}
                        let input = self.expr(rhs)?;
                        if !kind_same(self.kinds[input.index()], kind) {
                            return None;
                        }
                        let base_reg = self.expr(base)?;
                        if self.kinds[base_reg.index()] != Kind::Ref {
                            return None;
                        }
                        self.emit(Op::SetField {
                            base: base_reg,
                            owner: owner.into_boxed_str(),
                            field: name.to_owned().into_boxed_str(),
                            input,
                            span,
                        })?;
                    }
                    StoreValue::Compound {
                        read,
                        operator,
                        rhs,
                    } => {
                        let left = self.expr(read)?;
                        let right = self.expr(rhs)?;
                        let tmp = self.reg(kind)?;
                        if self.wbc_annotations && matches!(kind, Kind::Integer(_) | Kind::Float(_)) {
                            self.wbc_numeric_update(tmp, left, right, operator, span)?;
                        } else if kind == Kind::Str && operator == BinOp::Add {
                            self.emit(Op::Builtin {
                                dst: tmp,
                                builtin: BUILTIN_STRING_CONCAT,
                                args: vec![left, right].into_boxed_slice(),
                                span,
                            })?;
                        } else {
                            self.emit(Op::Binary {
                                dst: tmp,
                                operator,
                                left,
                                right,
                                width: kind.integer(),
                                span,
                            })?;
                        }
                        let base_reg = self.expr(base)?;
                        if self.kinds[base_reg.index()] != Kind::Ref {
                            return None;
                        }
                        self.emit(Op::SetField {
                            base: base_reg,
                            owner: owner.into_boxed_str(),
                            field: name.to_owned().into_boxed_str(),
                            input: tmp,
                            span,
                        })?;
                    }
                }
                Some(())
            }
            Place::Global { module, name } => {
                let kind = Kind::of(&store.ty)?;
                if let Some(spec)=self.shared_collection_spec(&store.ty){let StoreValue::Set(rhs)=store.value_plan() else{return None;};let input=self.expr(rhs)?;let mut moved=false;
                    if let Some(site)=self.project.typed_container_move(rhs.id){if site.module!=self.module||!site.assignment||site.ty!=store.ty{return None;}let source=self.local(&site.source)?;if self.collection_owner_specs.get(&source.index())!=Some(&spec){return None;}let(_,owner)=self.owners.iter_mut().flatten().find(|(r,_)|*r==source)?;if *owner!=LexicalOwner::Collection{return None;}*owner=LexicalOwner::CollectionMaybeMoved;self.shared_collection_owner(super::SharedCollectionOwnerOp::Move,input,Some(source),spec.clone(),span)?;moved=true;}
                    self.emit(Op::SharedCollectionGlobal{reg:input,module,name:name.to_owned().into_boxed_str(),spec:spec.clone(),get:false,span})?;
                    if moved{self.shared_collection_owner(super::SharedCollectionOwnerOp::Release,input,None,spec,span)?;}return Some(());
                }
                let write = |this: &mut Self, input: Reg, span: Span| -> Option<()> {
                    this.emit(Op::GlobalSet {
                        module,
                        name: name.to_owned().into_boxed_str(),
                        input,
                        span,
                    })?;
                    Some(())
                };
                match store.value_plan() {
                    StoreValue::Set(rhs) => {
                        let input = self.expr(rhs)?;
                        if !kind_same(self.kinds[input.index()], kind) {
                            return None;
                        }
                        write(self, input, span)?;
                    }
                    StoreValue::Compound {
                        read,
                        operator,
                        rhs,
                    } => {
                        let left = self.reg(kind)?;
                        self.emit(Op::GlobalGet {
                            dst: left,
                            module,
                            name: name.to_owned().into_boxed_str(),
                            span,
                        })?;
                        let right = self.expr(rhs)?;
                        if kind == Kind::Str && operator == BinOp::Add {
                            let combined = self.reg(kind)?;
                            self.emit(Op::Builtin {
                                dst: combined,
                                builtin: BUILTIN_STRING_CONCAT,
                                args: vec![left, right].into_boxed_slice(),
                                span,
                            })?;
                            write(self, combined, span)?;
                        } else {
                            self.emit(Op::Binary {
                                dst: left,
                                operator,
                                left,
                                right,
                                width: kind.integer(),
                                span,
                            })?;
                            write(self, left, span)?;
                        }
                    }
                }
                Some(())
            }
            Place::Index { base, index } => {
                let base_ty = self.project.types.get(base.id as usize)?.clone();
                if let Some(spec)=self.shared_collection_spec(&base_ty){let StoreValue::Set(rhs)=store.value_plan()else{return None;};let value=self.expr(rhs)?;let r=self.expr(base)?;let idx=self.index_arg(index)?;let dst=self.reg(Kind::SIGNED64)?;self.emit(Op::SharedCollectionCall{dst,args:vec![r,idx,value].into_boxed_slice(),spec,action:crate::hybrid::typed_collection_wire::Action::Set as u8,span})?;return Some(());}
                let i32_kind = Kind::Integer(Integer::Signed(IntTy::I32));
                let (builtin, elem_kind) = match &base_ty {
                    ty if self.wbc_annotations&&task_list_type(ty)=>(crate::hybrid::bytecode::BUILTIN_TASK_LIST_SET,Kind::Ref),
                    Type::Bytes => (BUILTIN_BYTES_SET, i32_kind),
                    Type::MemView => (BUILTIN_MEMVIEW_SET, i32_kind),
                    Type::Array(inner) | Type::List(inner) | Type::ReadOnlyList(inner) => {
                        let ops = ElemOps::of(inner)?;
                        (ops.set(), ops.kind())
                    }
                    _ => return None,
                };
                let kind = Kind::of(&store.ty)?;
                if !kind_same(kind, elem_kind) {
                    return None;
                }
                let write = |this: &mut Self, value: Reg| -> Option<()> {
                    let base_reg = this.expr(base)?;
                    if this.kinds[base_reg.index()] != Kind::Ref {
                        return None;
                    }
                    let idx = this.index_arg(index)?;
                    let scratch = this.reg(Kind::SIGNED64)?;
                    this.emit(Op::Builtin {
                        dst: scratch,
                        builtin,
                        args: vec![base_reg, idx, value].into_boxed_slice(),
                        span,
                    })?;
                    Some(())
                };
                match store.value_plan() {
                    StoreValue::Set(rhs) => {
                        let value = self.expr(rhs)?;
                        let value = self.coerce_literal(rhs, value, kind)?;
                        if self.kinds[value.index()] != kind {
                            return None;
                        }
                        write(self, value)?;
                    }
                    StoreValue::Compound {
                        read,
                        operator,
                        rhs,
                    } => {
                        let left = self.expr(read)?;
                        let right = self.expr(rhs)?;
                        let tmp = self.reg(kind)?;
                        if self.wbc_annotations && matches!(kind, Kind::Integer(_) | Kind::Float(_)) {
                            self.wbc_numeric_update(tmp, left, right, operator, span)?;
                        } else if kind == Kind::Str && operator == BinOp::Add {
                            self.emit(Op::Builtin {
                                dst: tmp,
                                builtin: BUILTIN_STRING_CONCAT,
                                args: vec![left, right].into_boxed_slice(),
                                span,
                            })?;
                        } else {
                            self.emit(Op::Binary {
                                dst: tmp,
                                operator,
                                left,
                                right,
                                width: kind.integer(),
                                span,
                            })?;
                        }
                        write(self, tmp)?;
                    }
                }
                Some(())
            }
            _ => None,
        }
    }

    fn range(
        &mut self,
        id: LoopId,
        binding: &str,
        bounds: &RangeBounds,
        body: &Body,
        span: Span,
    ) -> Option<()> {
        if !self.wbc_annotations && !matches!(
            bounds.integer,
            Integer::Signed(IntTy::I32 | IntTy::I64)
        ) {
            return None;
        }
        let range_kind = Kind::Integer(bounds.integer);
        let start = self.expr(&bounds.start)?;
        let end = self.expr(&bounds.end)?;
        if self.kinds[start.index()] != range_kind || self.kinds[end.index()] != range_kind {
            return None;
        }
        let (cursor,limit)=if let Some(index)=self.free_ranges.iter().rposition(|(kind,_,_)|*kind==range_kind){
            let (_,cursor,limit)=self.free_ranges.swap_remove(index);
            (cursor,limit)
        }else{
            (self.reg_fresh_pinned(range_kind)?,self.reg_fresh_pinned(range_kind)?)
        };
        self.pin(cursor);
        self.pin(limit);
        self.emit(Op::RangeStart {
            cursor,
            limit,
            start,
            end,
        })?;
        let header = self.emit(Op::RangeCheck {
            cursor,
            limit,
            exit: usize::MAX,
            span,
        })?;
        self.push_scope();
        self.scopes
            .last_mut()?
            .insert(binding.to_owned(), LocalBinding::Register(cursor));
        let breaks = self.loop_body(id, header, body)?;
        self.pop_scope()?;
        self.patch_loop_exit(header, breaks);
        self.free_ranges.push((range_kind,cursor,limit));
        Some(())
    }

    fn while_loop(&mut self, id: LoopId, condition: &Expr, body: &Body) -> Option<()> {
        let header = self.emit(Op::WhileHead {
            check: usize::MAX,
            exit: usize::MAX,
            span: condition.span,
        })?;
        let owners_before = self.owner_expressions;
        let input = self.expr(condition)?;
        self.end_owner_temps(owners_before, condition.span)?;
        let pc = self.emit(Op::WhileCheck { input, header })?;
        let Op::WhileHead { check, .. } = &mut self.ops[header] else {
            unreachable!("lowerer just emitted the header")
        };
        *check = pc;
        let breaks = self.loop_body(id, header, body)?;
        self.patch_loop_exit(header, breaks);
        Some(())
    }

    fn loop_body(&mut self, id: LoopId, header: usize, body: &Body) -> Option<Vec<usize>> {
        self.loops.push(LoopEdges {
            id,
            outer_scopes: self.owners.len(),
            breaks: Vec::new(),
            continues: Vec::new(),
        });
        let body_live = self.body(body, true)?;
        let edges = self.loops.pop()?;
        if body_live || !edges.continues.is_empty() {
            for at in edges.continues {
                self.patch(at);
            }
            self.emit(Op::LoopNext { header })?;
        }
        Some(edges.breaks)
    }

    fn patch_loop_exit(&mut self, header: usize, breaks: Vec<usize>) {
        self.patch(header);
        for at in breaks {
            self.patch(at);
        }
    }

    fn match_value(&mut self, plan: MatchPlan<'_>, dst: Reg) -> Option<Reg> {
        self.match_value_inner(plan, dst, false)
    }

    /// Closed enum matches are exhaustive in the checked source; a final
    /// unguarded variant arm is the residual fallback when the result type is
    /// outside the scalar-only `MatchPlan::exact_scalar` fast path (e.g. string).
    fn match_value_with_enum_tail(&mut self, plan: MatchPlan<'_>, dst: Reg) -> Option<Reg> {
        self.match_value_inner(plan, dst, true)
    }

    fn match_value_inner(
        &mut self,
        plan: MatchPlan<'_>,
        dst: Reg,
        enum_tail: bool,
    ) -> Option<Reg> {
        let arms: Vec<_> = plan.arms().collect();
        if arms.is_empty() {
            return None;
        }
        let last = arms.len() - 1;
        if enum_tail {
            if arms[last].guard.is_some()
                || !matches!(arms[last].pattern, PatternPlan::Constant(_))
                || arms[..last].iter().any(|arm| {
                    !matches!(arm.pattern, PatternPlan::Constant(_) | PatternPlan::Any)
                })
            {
                return None;
            }
        }
        let subject = self.expr(plan.subject)?;
        let mut successes = Vec::new();
        for (index, arm) in arms.iter().enumerate() {
            let forced_tail = enum_tail && index == last;
            let misses_pattern = if forced_tail {
                None
            } else {
                match arm.pattern {
                    PatternPlan::Any => None,
                    PatternPlan::Constant(value) => {
                        let right = self.expr(value)?;
                        let right =
                            self.coerce_literal(value, right, self.kinds[subject.index()])?;
                        let input = self.reg(Kind::Bool)?;
                        self.emit_equality(input, subject, right, false, value.span)?;
                        Some(self.emit(Op::If {
                            input,
                            equals: false,
                            target: usize::MAX,
                        })?)
                    }
                    _ => return None,
                }
            };
            let misses_guard = if let Some(guard) = arm.guard {
                let input = self.expr(guard)?;
                Some(self.emit(Op::If {
                    input,
                    equals: false,
                    target: usize::MAX,
                })?)
            } else {
                None
            };
            let result = self.expr(arm.result)?;
            let result = self.coerce_literal(arm.result, result, self.kinds[dst.index()])?;
            self.emit(Op::Copy(dst, result))?;
            if arm.is_fallback() || forced_tail {
                // The verifier sees one write on each predecessor, including
                // this unconditionally selected final arm.
                for jump in successes {
                    self.patch(jump);
                }
                return Some(dst);
            }
            successes.push(self.emit(Op::Jump(usize::MAX))?);
            for miss in misses_pattern.into_iter().chain(misses_guard) {
                self.patch(miss);
            }
        }
        None
    }

    fn match_payload(&mut self, plan: MatchPlan<'_>, dst: Reg) -> Option<Reg> {
        let subject_ty = self.project.types.get(plan.subject.id as usize)?;
        if !matches!(subject_ty, Type::PayloadEnum(_)) {
            return None;
        }
        let subject = self.expr(plan.subject)?;
        let wide = crate::ir::WideTaskKind::from_outcome(subject_ty);
        if self.kinds[subject.index()] != if wide.is_some() { Kind::Ref } else { Kind::PayloadEnum } {
            return None;
        }
        let arms: Vec<_> = plan.arms().collect();
        if arms.is_empty() {
            return None;
        }
        let last_index = arms.len() - 1;
        if arms[last_index].guard.is_some() {
            return None;
        }
        let mut successes = Vec::new();
        for (index, arm) in arms.iter().enumerate() {
            let is_last = index == last_index;
            let mut misses_pattern = None;
            let mut binding_reg = None;
            match arm.pattern {
                PatternPlan::Any => {}
                PatternPlan::PayloadCase(case, binding) => {
                    if !is_last {
                        let test = self.reg(Kind::Bool)?;
                        if let Some(kind) = wide {
                            let selector = self.reg(Kind::SIGNED64)?;
                            self.emit(Op::Const(selector, i64::from(kind.code()) * 4 + i64::from(case.ordinal() + 1)))?;
                            self.emit(Op::Builtin { dst: test, builtin: crate::hybrid::bytecode::BUILTIN_TASK_WIDE_TAG, args: vec![subject, selector].into_boxed_slice(), span: arm.result.span })?;
                        } else { self.emit(Op::PayloadTest {
                            dst: test,
                            input: subject,
                            tag_word: case.tag_word() as i64,
                            mask: case.tag_mask() as i64,
                            span: arm.result.span,
                        })?; }
                        misses_pattern = Some(self.emit(Op::If {
                            input: test,
                            equals: false,
                            target: usize::MAX,
                        })?);
                    }
                    if let Some(name) = binding {
                        let payload_ty = case.lane().ty()?;
                        let payload_kind = Kind::of(&payload_ty)?;
                        let payload_reg = self.reg(payload_kind)?;
                        if let Some(kind) = wide {
                            use crate::hybrid::bytecode::{BUILTIN_TASK_WIDE_READ_I64, BUILTIN_TASK_WIDE_READ_U64, BUILTIN_TASK_WIDE_READ_F64};
                            let builtin = match kind {
                                crate::ir::WideTaskKind::Int64 => BUILTIN_TASK_WIDE_READ_I64,
                                crate::ir::WideTaskKind::UInt64 => BUILTIN_TASK_WIDE_READ_U64,
                                crate::ir::WideTaskKind::Float64 => BUILTIN_TASK_WIDE_READ_F64,
                            };
                            self.emit(Op::Builtin { dst: payload_reg, builtin, args: vec![subject].into_boxed_slice(), span: arm.result.span })?;
                        } else { self.emit(Op::PayloadExtract {
                            dst: payload_reg,
                            input: subject,
                            mask: case.lane().mask() as i64,
                            span: arm.result.span,
                        })?; }
                        binding_reg = Some((name.to_owned(), payload_reg));
                    }
                }
                _ => return None,
            }
            let has_binding = binding_reg.is_some();
            if let Some((name, reg)) = binding_reg {
                self.push_scope();
                self.scopes.last_mut()?.insert(name, LocalBinding::Register(reg));
            }
            let misses_guard = if let Some(guard) = arm.guard {
                let input = self.expr(guard)?;
                Some(self.emit(Op::If {
                    input,
                    equals: false,
                    target: usize::MAX,
                })?)
            } else {
                None
            };
            let result = self.expr(arm.result)?;
            let result = self.coerce_literal(arm.result, result, self.kinds[dst.index()])?;
            if has_binding {
                self.pop_scope()?;
            }
            self.emit(Op::Copy(dst, result))?;
            if is_last {
                for jump in successes {
                    self.patch(jump);
                }
                return Some(dst);
            }
            successes.push(self.emit(Op::Jump(usize::MAX))?);
            for miss in misses_pattern.into_iter().chain(misses_guard) {
                self.patch(miss);
            }
        }
        None
    }

    fn emit_sequence_check(
        &mut self,
        sequence: SequencePlan<'_>,
        subject: Reg,
        subject_ty: &Type,
        fail_jumps: &mut Vec<usize>,
        span: Span,
    ) -> Option<()> {
        let elem_ty = match subject_ty {
            Type::Array(inner) | Type::List(inner) | Type::ReadOnlyList(inner) => {
                inner.as_ref().clone()
            }
            _ => return None,
        };
        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
        let len = self.reg(i32k)?;
        self.emit(Op::Builtin {
            dst: len,
            builtin: BUILTIN_COLLECTION_LEN,
            args: vec![subject].into_boxed_slice(),
            span,
        })?;
        match sequence.length() {
            PatternLength::Exactly(count) => {
                let expected = self.reg(i32k)?;
                self.emit(Op::Const(expected, count as i64))?;
                let ok = self.reg(Kind::Bool)?;
                self.emit(Op::Binary {
                    dst: ok,
                    operator: BinOp::Eq,
                    left: len,
                    right: expected,
                    width: None,
                    span,
                })?;
                fail_jumps.push(self.emit(Op::If {
                    input: ok,
                    equals: false,
                    target: usize::MAX,
                })?);
            }
            PatternLength::AtLeast(minimum) => {
                if minimum > 0 {
                    let expected = self.reg(i32k)?;
                    self.emit(Op::Const(expected, minimum as i64))?;
                    let ok = self.reg(Kind::Bool)?;
                    self.emit(Op::Binary {
                        dst: ok,
                        operator: BinOp::Ge,
                        left: len,
                        right: expected,
                        width: None,
                        span,
                    })?;
                    fail_jumps.push(self.emit(Op::If {
                        input: ok,
                        equals: false,
                        target: usize::MAX,
                    })?);
                }
            }
        }
        let elem_ops = ElemOps::of(&elem_ty)?;
        let elem_kind = if elem_ty == Type::Str {
            Kind::Str
        } else {
            elem_ops.kind()
        };
        for (index, part) in sequence.parts() {
            let idx = self.reg(i32k)?;
            match index {
                PatternIndex::FromStart(value) => {
                    self.emit(Op::Const(idx, value as i64))?;
                }
                PatternIndex::FromEnd(offset) => {
                    let offset_reg = self.reg(i32k)?;
                    self.emit(Op::Const(offset_reg, offset as i64))?;
                    self.emit(Op::Binary {
                        dst: idx,
                        operator: BinOp::Sub,
                        left: len,
                        right: offset_reg,
                        width: Some(Integer::Signed(IntTy::I32)),
                        span,
                    })?;
                }
            }
            let item = self.reg(elem_kind)?;
            self.emit(Op::Builtin {
                dst: item,
                builtin: elem_ops.get(),
                args: vec![subject, idx].into_boxed_slice(),
                span,
            })?;
            self.emit_pattern_check(part, item, &elem_ty, fail_jumps, span)?;
        }
        Some(())
    }

    fn emit_pattern_check(
        &mut self,
        pattern: PatternPlan<'_>,
        subject: Reg,
        subject_ty: &Type,
        fail_jumps: &mut Vec<usize>,
        span: Span,
    ) -> Option<()> {
        match pattern {
            PatternPlan::Any => Some(()),
            PatternPlan::Constant(value) => {
                let subject_kind = self.kinds[subject.index()];
                if matches!(subject_kind, Kind::Ref | Kind::InlineSum) {
                    return None;
                }
                let right = self.expr(value)?;
                let right = self.coerce_literal(value, right, subject_kind)?;
                let ok = self.reg(Kind::Bool)?;
                self.emit_equality(ok, subject, right, false, span)?;
                fail_jumps.push(self.emit(Op::If {
                    input: ok,
                    equals: false,
                    target: usize::MAX,
                })?);
                Some(())
            }
            PatternPlan::Sequence(inner) => {
                self.emit_sequence_check(inner, subject, subject_ty, fail_jumps, span)
            }
            _ => None,
        }
    }

    fn match_sequence(&mut self, plan: MatchPlan<'_>, dst: Reg) -> Option<Reg> {
        let subject_ty = self.project.types.get(plan.subject.id as usize)?.clone();
        if !matches!(
            subject_ty,
            Type::Array(_) | Type::List(_) | Type::ReadOnlyList(_)
        ) {
            return None;
        }
        let subject = self.expr(plan.subject)?;
        if self.kinds[subject.index()] != Kind::Ref {
            return None;
        }
        let arms: Vec<_> = plan.arms().collect();
        if arms.is_empty() {
            return None;
        }
        let last_index = arms.len() - 1;
        if arms[last_index].guard.is_some() {
            return None;
        }
        let mut successes = Vec::new();
        for (index, arm) in arms.iter().enumerate() {
            let is_last = index == last_index;
            let mut fail_jumps = Vec::new();
            if !is_last {
                match arm.pattern {
                    PatternPlan::Any => {}
                    PatternPlan::Sequence(sequence) => {
                        self.emit_sequence_check(
                            sequence,
                            subject,
                            &subject_ty,
                            &mut fail_jumps,
                            arm.result.span,
                        )?;
                    }
                    _ => return None,
                }
            }
            if let Some(guard) = arm.guard {
                let input = self.expr(guard)?;
                fail_jumps.push(self.emit(Op::If {
                    input,
                    equals: false,
                    target: usize::MAX,
                })?);
            }
            let result = self.expr(arm.result)?;
            let result = self.coerce_literal(arm.result, result, self.kinds[dst.index()])?;
            self.emit(Op::Copy(dst, result))?;
            if is_last {
                for jump in successes {
                    self.patch(jump);
                }
                return Some(dst);
            }
            successes.push(self.emit(Op::Jump(usize::MAX))?);
            for miss in fail_jumps {
                self.patch(miss);
            }
        }
        None
    }

    fn inline_extract(
        &mut self,
        subject: Reg,
        layout: InlineSum,
        variant: InlineVariant,
        span: Span,
    ) -> Option<Reg> {
        let payload_ty = layout.payload_type(variant)?;
        let kind = Kind::of(&payload_ty)?;
        let dst = self.reg(kind)?;
        self.emit(Op::InlineSumPayload {
            dst,
            input: subject,
            variant,
            layout,
            span,
        })?;
        Some(dst)
    }

    fn call_named_callback(
        &mut self,
        module: usize,
        name: &str,
        args: &[Reg],
        span: Span,
    ) -> Option<Reg> {
        let target = self.project.functions.get(&format!("m{module}::{name}"))?;
        let (params, ret) = self.target_signature(target)?;
        if params.len() != args.len() {
            return None;
        }
        let mut coerced = Vec::with_capacity(args.len());
        for (arg, want) in args.iter().zip(params) {
            coerced.push(self.coerce_kind(*arg, want)?);
        }
        let dst = self.reg(ret)?;
        self.emit(Op::Call {
            dst,
            module,
            name: name.to_owned().into_boxed_str(),
            args: coerced.into_boxed_slice(),
            source_file: None,
            span,
        })?;
        Some(dst)
    }

    fn lower_result_combinator(
        &mut self,
        expr: &Expr,
        dst: Reg,
        name: &str,
        input: InlineSum,
        output: InlineSum,
        callback_module: usize,
        callback_name: &str,
    ) -> Option<Reg> {
        let ExprKind::Call { args, .. } = &expr.kind else {
            return None;
        };
        let [receiver, _callback] = args.as_slice() else {
            return None;
        };
        let subject = self.expr(receiver)?;
        if self.kinds[subject.index()] != Kind::InlineSum {
            return None;
        }
        let test = self.reg(Kind::Bool)?;
        self.emit(Op::InlineSumVariant {
            dst: test,
            input: subject,
            variant: InlineVariant::Ok,
            layout: input,
            span: expr.span,
        })?;
        let else_jump = self.emit(Op::If {
            input: test,
            equals: false,
            target: usize::MAX,
        })?;

        let ok_payload = self.inline_extract(subject, input, InlineVariant::Ok, expr.span)?;
        let ok_result = match name {
            "Result.Map" => {
                let mapped =
                    self.call_named_callback(callback_module, callback_name, &[ok_payload], expr.span)?;
                let expected = Kind::of(&output.payload(InlineVariant::Ok)?.ty())?;
                let mapped = self.coerce_kind(mapped, expected)?;
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::Ok,
                    layout: output,
                    input: Some(mapped),
                    span: expr.span,
                })?;
                packed
            }
            "Result.AndThen" => {
                self.call_named_callback(callback_module, callback_name, &[ok_payload], expr.span)?
            }
            "Result.MapErr" | "Result.OrElse" => {
                let expected = Kind::of(&output.payload(InlineVariant::Ok)?.ty())?;
                let ok_payload = self.coerce_kind(ok_payload, expected)?;
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::Ok,
                    layout: output,
                    input: Some(ok_payload),
                    span: expr.span,
                })?;
                packed
            }
            _ => return None,
        };
        let ok_result = self.coerce_kind(ok_result, Kind::InlineSum)?;
        self.emit(Op::Copy(dst, ok_result))?;
        let join = self.emit(Op::Jump(usize::MAX))?;

        self.patch(else_jump);
        let err_payload = self.inline_extract(subject, input, InlineVariant::Err, expr.span)?;
        let err_result = match name {
            "Result.MapErr" => {
                let mapped = self.call_named_callback(
                    callback_module,
                    callback_name,
                    &[err_payload],
                    expr.span,
                )?;
                let expected = Kind::of(&output.payload(InlineVariant::Err)?.ty())?;
                let mapped = self.coerce_kind(mapped, expected)?;
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::Err,
                    layout: output,
                    input: Some(mapped),
                    span: expr.span,
                })?;
                packed
            }
            "Result.OrElse" => {
                self.call_named_callback(callback_module, callback_name, &[err_payload], expr.span)?
            }
            "Result.Map" | "Result.AndThen" => {
                let expected = Kind::of(&output.payload(InlineVariant::Err)?.ty())?;
                let err_payload = self.coerce_kind(err_payload, expected)?;
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::Err,
                    layout: output,
                    input: Some(err_payload),
                    span: expr.span,
                })?;
                packed
            }
            _ => return None,
        };
        let err_result = self.coerce_kind(err_result, Kind::InlineSum)?;
        self.emit(Op::Copy(dst, err_result))?;
        self.patch(join);
        Some(dst)
    }

    fn lower_option_combinator(
        &mut self,
        expr: &Expr,
        dst: Reg,
        name: &str,
        input: InlineSum,
        output: InlineSum,
        callback_module: usize,
        callback_name: &str,
    ) -> Option<Reg> {
        let ExprKind::Call { args, .. } = &expr.kind else {
            return None;
        };
        let [receiver, _callback] = args.as_slice() else {
            return None;
        };
        let subject = self.expr(receiver)?;
        if self.kinds[subject.index()] != Kind::InlineSum {
            return None;
        }
        let test = self.reg(Kind::Bool)?;
        self.emit(Op::InlineSumVariant {
            dst: test,
            input: subject,
            variant: InlineVariant::Some,
            layout: input,
            span: expr.span,
        })?;
        let none_jump = self.emit(Op::If {
            input: test,
            equals: false,
            target: usize::MAX,
        })?;

        if name == "Option.Filter" {
            let payload = self.inline_extract(subject, input, InlineVariant::Some, expr.span)?;
            let keep = self.call_named_callback(
                callback_module,
                callback_name,
                &[payload],
                expr.span,
            )?;
            let keep = self.coerce_kind(keep, Kind::Bool)?;
            let reject_jump = self.emit(Op::If {
                input: keep,
                equals: false,
                target: usize::MAX,
            })?;
            let keep_result = self.reg(Kind::InlineSum)?;
            self.emit(Op::InlineSumPack {
                dst: keep_result,
                variant: InlineVariant::Some,
                layout: output,
                input: Some(payload),
                span: expr.span,
            })?;
            self.emit(Op::Copy(dst, keep_result))?;
            let keep_join = self.emit(Op::Jump(usize::MAX))?;

            self.patch(reject_jump);
            let reject_result = self.reg(Kind::InlineSum)?;
            self.emit(Op::InlineSumPack {
                dst: reject_result,
                variant: InlineVariant::None,
                layout: output,
                input: None,
                span: expr.span,
            })?;
            self.emit(Op::Copy(dst, reject_result))?;
            let reject_join = self.emit(Op::Jump(usize::MAX))?;

            self.patch(none_jump);
            let none_result = self.reg(Kind::InlineSum)?;
            self.emit(Op::InlineSumPack {
                dst: none_result,
                variant: InlineVariant::None,
                layout: output,
                input: None,
                span: expr.span,
            })?;
            self.emit(Op::Copy(dst, none_result))?;
            self.patch(keep_join);
            self.patch(reject_join);
            return Some(dst);
        }

        let some_result = match name {
            "Option.Map" => {
                let payload = self.inline_extract(subject, input, InlineVariant::Some, expr.span)?;
                let mapped = self.call_named_callback(
                    callback_module,
                    callback_name,
                    &[payload],
                    expr.span,
                )?;
                let expected = Kind::of(&output.payload(InlineVariant::Some)?.ty())?;
                let mapped = self.coerce_kind(mapped, expected)?;
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::Some,
                    layout: output,
                    input: Some(mapped),
                    span: expr.span,
                })?;
                packed
            }
            "Option.AndThen" => {
                let payload = self.inline_extract(subject, input, InlineVariant::Some, expr.span)?;
                self.call_named_callback(
                    callback_module,
                    callback_name,
                    &[payload],
                    expr.span,
                )?
            }
            "Option.OrElse" => subject,
            _ => return None,
        };
        let some_result = self.coerce_kind(some_result, Kind::InlineSum)?;
        self.emit(Op::Copy(dst, some_result))?;
        let join = self.emit(Op::Jump(usize::MAX))?;

        self.patch(none_jump);
        let none_result = match name {
            "Option.Map" | "Option.AndThen" => {
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::None,
                    layout: output,
                    input: None,
                    span: expr.span,
                })?;
                packed
            }
            "Option.OrElse" => self.call_named_callback(
                callback_module,
                callback_name,
                &[],
                expr.span,
            )?,
            _ => return None,
        };
        let none_result = self.coerce_kind(none_result, Kind::InlineSum)?;
        self.emit(Op::Copy(dst, none_result))?;
        self.patch(join);
        Some(dst)
    }

    fn lower_option_ok_or(
        &mut self,
        expr: &Expr,
        dst: Reg,
        input: InlineSum,
        output: InlineSum,
    ) -> Option<Reg> {
        let ExprKind::Call { args, .. } = &expr.kind else {
            return None;
        };
        let [receiver, error] = args.as_slice() else {
            return None;
        };
        let subject = self.expr(receiver)?;
        let error_reg = self.expr(error)?;
        if self.kinds[subject.index()] != Kind::InlineSum {
            return None;
        }
        let expected_err = Kind::of(&output.payload(InlineVariant::Err)?.ty())?;
        let error_reg = self.coerce_kind(error_reg, expected_err)?;
        let test = self.reg(Kind::Bool)?;
        self.emit(Op::InlineSumVariant {
            dst: test,
            input: subject,
            variant: InlineVariant::Some,
            layout: input,
            span: expr.span,
        })?;
        let error_jump = self.emit(Op::If {
            input: test,
            equals: false,
            target: usize::MAX,
        })?;
        let payload = self.inline_extract(subject, input, InlineVariant::Some, expr.span)?;
        let expected_ok = Kind::of(&output.payload(InlineVariant::Ok)?.ty())?;
        let payload = self.coerce_kind(payload, expected_ok)?;
        let ok_packed = self.reg(Kind::InlineSum)?;
        self.emit(Op::InlineSumPack {
            dst: ok_packed,
            variant: InlineVariant::Ok,
            layout: output,
            input: Some(payload),
            span: expr.span,
        })?;
        let ok_packed = self.coerce_kind(ok_packed, Kind::InlineSum)?;
        self.emit(Op::Copy(dst, ok_packed))?;
        let join = self.emit(Op::Jump(usize::MAX))?;

        self.patch(error_jump);
        let err_packed = self.reg(Kind::InlineSum)?;
        self.emit(Op::InlineSumPack {
            dst: err_packed,
            variant: InlineVariant::Err,
            layout: output,
            input: Some(error_reg),
            span: expr.span,
        })?;
        let err_packed = self.coerce_kind(err_packed, Kind::InlineSum)?;
        self.emit(Op::Copy(dst, err_packed))?;
        self.patch(join);
        Some(dst)
    }

    fn match_inline_sum(&mut self, plan: MatchPlan<'_>, dst: Reg, match_id:crate::ast::ExprId) -> Option<Reg> {
        let subject_ty = self.project.types.get(plan.subject.id as usize)?.clone();
        let layout = match &subject_ty {
            Type::InlineSum(layout) => *layout,
            Type::RcOption(_) => InlineSum::RcOptionI64,
            _ => return None,
        };
        let take=self.scoped_classes.take_matches.get(&match_id).cloned();
        // Snapshot only the compiler's exact lexical-owner rows. No runtime
        // copy or ownership transfer occurs until a successful arm executes.
        let branch_owner=if let Some(take)=take.as_ref(){
            if !self.wbc_annotations||layout!=InlineSum::Option(crate::types::SumPayload::Bool)
                ||!self.scoped_classes.roots.contains(&take.root){return None;}
            let root=self.local(&take.binding)?;
            let mut after=self.owners.clone();let mut found=false;
            for rows in &mut after{if let Some(index)=rows.iter().position(|(r,kind)|*r==root&&*kind==LexicalOwner::Class){
                if found||rows.iter().filter(|(r,kind)|*r==root&&*kind==LexicalOwner::Class).count()!=1{return None;}
                found=true;rows.remove(index);
            }}
            if !found{return None;}
            Some((root,self.owners.clone(),after,take.take_arm))
        }else{None};
        let subject = self.expr(plan.subject)?;
        if branch_owner.as_ref().is_some_and(|(_,before,_,_)|&self.owners!=before){return None;}
        if self.kinds[subject.index()] != Kind::InlineSum {
            return None;
        }
        let owned_match=self.wbc_annotations&&layout.owns_rc();
        if owned_match{
            // Identifier subject copies have a distinct counted claim; a
            // fresh operand already owns the evaluated temporary.
            self.owner_op(BUILTIN_OWNER_BIND,subject,plan.subject.span)?;
            self.owner_expressions+=1;
        }
        let arms: Vec<_> = plan.arms().collect();
        if arms.is_empty() {
            return None;
        }
        let last_index = arms.len() - 1;
        if arms[last_index].guard.is_some() {
            return None;
        }
        let mut successes = Vec::new();
        for (index, arm) in arms.iter().enumerate() {
            let is_last = index == last_index;
            if let Some((_,before,_,_))=branch_owner.as_ref(){
                if index!=0{self.owners=before.clone();}
            }
            let mut misses_pattern = None;
            let mut binding_reg = None;
            match arm.pattern {
                PatternPlan::Any => {}
                PatternPlan::InlineSum(variant, binding) => {
                    if !is_last {
                        let test = self.reg(Kind::Bool)?;
                        self.emit(Op::InlineSumVariant {
                            dst: test,
                            input: subject,
                            variant,
                            layout,
                            span: arm.result.span,
                        })?;
                        misses_pattern = Some(self.emit(Op::If {
                            input: test,
                            equals: false,
                            target: usize::MAX,
                        })?);
                    }
                    if let Some(name) = binding {
                        let payload_ty = match &subject_ty {
                            Type::RcOption(handle) if variant == InlineVariant::Some => {
                                (**handle).clone()
                            }
                            _ => layout.payload_type(variant)?,
                        };
                        // The host projects a real counted Rc payload into a
                        // temporary handle even if the subject is a local.
                        // Retire it at the existing statement owner boundary.
                        // Scalar payloads do not participate in this custody.
                        if self.wbc_annotations && layout.owns_rc() && is_scoped_owner(&payload_ty) {
                            self.owner_expressions += 1;
                        }
                        let payload_kind = Kind::of(&payload_ty)?;
                        let payload_reg = self.reg(payload_kind)?;
                        self.emit(Op::InlineSumPayload {
                            dst: payload_reg,
                            input: subject,
                            variant,
                            layout,
                            span: arm.result.span,
                        })?;
                        if owned_match&&variant==InlineVariant::Some{
                            self.owner_op(BUILTIN_OWNER_BIND,payload_reg,arm.result.span)?;
                        }
                        binding_reg = Some((name.to_owned(), payload_reg));
                    }
                }
                _ => return None,
            }
            let has_binding = binding_reg.is_some();
            let owned_binding=owned_match.then(||binding_reg.as_ref().map(|(_,reg)|*reg)).flatten();
            if let Some((name, reg)) = binding_reg {
                self.push_scope();
                self.scopes.last_mut()?.insert(name, LocalBinding::Register(reg));
            }
            let misses_guard = if let Some(guard) = arm.guard {
                let input = self.expr(guard)?;
                Some(self.emit(Op::If {
                    input,
                    equals: false,
                    target: usize::MAX,
                })?)
            } else {
                None
            };
            let result = self.expr(arm.result)?;
            let result = self.coerce_literal(arm.result, result, self.kinds[dst.index()])?;
            if has_binding {
                self.pop_scope()?;
            }
            if let Some((root,before,after,take_arm))=branch_owner.as_ref(){
                if arm.result.id==*take_arm{
                    // The ordinary checked take lowering already removed
                    // exactly this lexical owner and the callee retires it.
                    if &self.owners!=after{return None;}
                }else{
                    if &self.owners!=before{return None;}
                    self.emit(Op::ReleaseOwnedObj{owner:*root,span:arm.result.span})?;
                    self.owners=after.clone();
                }
            }
            let owned_result=owned_match&&self.project.types.get(arm.result.id as usize).is_some_and(is_scoped_owner);
            if owned_result{self.owner_op(BUILTIN_OWNER_BIND,result,arm.result.span)?;}
            self.emit(Op::Copy(dst, result))?;
            if owned_match{
                if let Some(reg)=owned_binding{self.owner_op(BUILTIN_OWNER_RELEASE,reg,arm.result.span)?;}
                self.owner_op(BUILTIN_OWNER_RELEASE,subject,arm.result.span)?;
                if owned_result{self.owner_op(crate::hybrid::bytecode::BUILTIN_OWNER_DEMOTE_TEMP,dst,arm.result.span)?;}
            }
            if is_last {
                for jump in successes {
                    self.patch(jump);
                }
                return Some(dst);
            }
            successes.push(self.emit(Op::Jump(usize::MAX))?);
            // A failed guard already owns its pattern payload; retire that
            // claim before the next arm. A failed tag has no such claim.
            if let Some(miss)=misses_guard{
                self.patch(miss);
                if let Some(reg)=owned_binding{self.owner_op(BUILTIN_OWNER_RELEASE,reg,arm.result.span)?;}
            }
            if let Some(miss)=misses_pattern{self.patch(miss);}
        }
        None
    }

    fn propagate_using(&mut self,name:&str,kind:crate::ir::resource_using::ResourceKind,operand:&Expr,plan:crate::ir::ResultPropagation,span:Span)->Option<bool>{
        // The structured source runner owns lexical scopes itself. WBC uses
        // opaque lease handles, never the underlying integer resource token.
        if !self.wbc_annotations{return None;}
        let crate::checker::Res::Builtin{name:acquire}=self.project.resolutions.get(operand.id as usize)? else{return None;};
        if acquire!=kind.acquire(){return None;}
        let ExprKind::Call{args,..}=&operand.kind else{return None;};
        let [path]=args.as_slice()else{return None;};
        let path=self.expr(path)?;
        let outcome=self.reg(Kind::Ref)?;
        let acquisition=match kind{crate::ir::resource_using::ResourceKind::HeldByteReader=>BUILTIN_USING_ACQUIRE_READER,crate::ir::resource_using::ResourceKind::TcpListener=>BUILTIN_USING_ACQUIRE_LISTENER};
        self.emit(Op::Builtin{dst:outcome,builtin:acquisition,args:Box::new([path]),span})?;
        let test=self.reg(Kind::Bool)?;
        self.emit(Op::Builtin{dst:test,builtin:BUILTIN_USING_IS_OK,args:Box::new([outcome]),span})?;
        let err_jump=self.emit(Op::If{input:test,equals:false,target:usize::MAX})?;
        self.pin(outcome);self.scope_pinned.last_mut()?.push(outcome);
        self.using_scopes.last_mut()?.push(outcome);
        self.scopes.last_mut()?.insert(name.to_owned(),LocalBinding::Register(outcome));
        let join=self.emit(Op::Jump(usize::MAX))?;
        self.patch(err_jump);
        let error=self.reg(Kind::Str)?;
        self.emit(Op::Builtin{dst:error,builtin:BUILTIN_USING_ERROR,args:Box::new([outcome]),span})?;
        let packed=self.reg(Kind::InlineSum)?;
        self.emit(Op::InlineSumPack{dst:packed,variant:InlineVariant::Err,layout:plan.output(),input:Some(error),span})?;
        self.emit(Op::Return(packed))?;
        self.patch(join);
        Some(true)
    }
    fn propagate_result(
        &mut self,
        success: &ResultSuccess,
        operand: &Expr,
        plan: crate::ir::ResultPropagation,
        span: Span,
    ) -> Option<bool> {
        if let ResultSuccess::BindResource{name,kind}=success{return self.propagate_using(name,*kind,operand,plan,span);}
        let input=plan.input();
        let output=plan.output();
        let raw=self.expr(operand)?;
        if self.kinds[raw.index()] != Kind::InlineSum {
            return None;
        }
        let test = self.reg(Kind::Bool)?;
        self.emit(Op::InlineSumVariant {
            dst: test,
            input: raw,
            variant: InlineVariant::Ok,
            layout: input,
            span,
        })?;
        let err_jump = self.emit(Op::If {
            input: test,
            equals: false,
            target: usize::MAX,
        })?;
        let mut join = None;
        let live = match success {
            ResultSuccess::Bind(name) => {
                let payload_ty = input.payload(InlineVariant::Ok)?.ty();
                let kind = Kind::of(&payload_ty)?;
                let payload = self.reg(kind)?;
                self.emit(Op::InlineSumPayload {
                    dst: payload,
                    input: raw,
                    variant: InlineVariant::Ok,
                    layout: input,
                    span,
                })?;
                self.pin(payload);
                self.scopes.last_mut()?.insert(name.clone(), LocalBinding::Register(payload));
                join = Some(self.emit(Op::Jump(usize::MAX))?);
                true
            }
            ResultSuccess::BindResource{..}=>return None,
            ResultSuccess::ReturnOk => {
                let payload = self.inline_extract(raw, input, InlineVariant::Ok, span)?;
                let expected = Kind::of(&output.payload(InlineVariant::Ok)?.ty())?;
                let payload = self.coerce_kind(payload, expected)?;
                let packed = self.reg(Kind::InlineSum)?;
                self.emit(Op::InlineSumPack {
                    dst: packed,
                    variant: InlineVariant::Ok,
                    layout: output,
                    input: Some(payload),
                    span,
                })?;
                self.emit(Op::Return(packed))?;
                false
            }
        };
        self.patch(err_jump);
        let err_payload = self.inline_extract(raw, input, InlineVariant::Err, span)?;
        let expected = Kind::of(&output.payload(InlineVariant::Err)?.ty())?;
        let err_payload = self.coerce_kind(err_payload, expected)?;
        let packed = self.reg(Kind::InlineSum)?;
        self.emit(Op::InlineSumPack {
            dst: packed,
            variant: InlineVariant::Err,
            layout: output,
            input: Some(err_payload),
            span,
        })?;
        self.emit(Op::Return(packed))?;
        if let Some(join) = join {
            self.patch(join);
        }
        Some(live)
    }

    fn emit_reflection_answer(
        &mut self,
        dst: Reg,
        kind: Kind,
        answer: crate::reflection::Answer,
        span: Span,
    ) -> Option<()> {
        match answer {
            crate::reflection::Answer::Text(text) => {
                if kind != Kind::Str {
                    return None;
                }
                self.emit(Op::StrConst(dst, text.into_boxed_str()))?;
            }
            crate::reflection::Answer::Flag(flag) => {
                if kind != Kind::Bool {
                    return None;
                }
                self.emit(Op::Const(dst, i64::from(flag)))?;
            }
            crate::reflection::Answer::Names(names) => {
                if kind != Kind::Ref {
                    return None;
                }
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_ARRAY_NEW,
                    args: Box::new([]),
                    span,
                })?;
                if !names.is_empty() {
                    let item = self.reg(Kind::Str)?;
                    let scratch = self.reg(Kind::SIGNED64)?;
                    for name in names {
                        self.emit(Op::StrConst(item, name.into_boxed_str()))?;
                        self.emit(Op::Builtin {
                            dst: scratch,
                            builtin: BUILTIN_SEQ_PUSH_REF,
                            args: vec![dst, item].into_boxed_slice(),
                            span,
                        })?;
                    }
                }
            }
        }
        Some(())
    }

    fn lower_erased_value(&mut self, expr: &Expr) -> Option<Reg> {
        let ty = self.project.types.get(expr.id as usize)?;
        if *ty != Type::Any {
            return self.expr(expr);
        }
        match &expr.kind {
            ExprKind::BytesLit(bytes) => {
                let dst = self.reg(Kind::Ref)?;
                self.emit(Op::BytesConst(dst, bytes.clone().into_boxed_slice()))?;
                Some(dst)
            }
            ExprKind::Str(segments) => {
                let dst = self.reg(Kind::Str)?;
                self.lower_string(segments, dst, expr.span)?;
                Some(dst)
            }
            ExprKind::Int(value) => {
                let dst = self.reg(Kind::SIGNED64)?;
                self.emit(Op::Const(dst, *value))?;
                Some(dst)
            }
            ExprKind::Bool(value) => {
                let dst = self.reg(Kind::Bool)?;
                self.emit(Op::Const(dst, i64::from(*value)))?;
                Some(dst)
            }
            // A checked global is not a lexical local, even if its type is
            // Any. Preserve its actual Ref carrier and ordinary global slot
            // access; the existing typed cast validates the payload.
            ExprKind::Ident(_) if matches!(self.project.resolutions.get(expr.id as usize),Some(Res::Global{..})) => self.expr(expr),
            ExprKind::Ident(name) => self.read_local(name),
            _ => self.expr(expr),
        }
    }

    fn emit_builtin_result(
        &mut self,
        dst: Reg,
        want: Kind,
        builtin: u32,
        args: Vec<Reg>,
        ret: Kind,
        span: Span,
    ) -> Option<Reg> {
        if want == Kind::Void {
            let tmp = self.reg(ret)?;
            self.emit(Op::Builtin {
                dst: tmp,
                builtin,
                args: args.into_boxed_slice(),
                span,
            })?;
            return Some(dst);
        }
        if kind_same(want, ret) {
            self.emit(Op::Builtin {
                dst,
                builtin,
                args: args.into_boxed_slice(),
                span,
            })?;
            Some(dst)
        } else if self.wbc_annotations
            && builtin == BUILTIN_FLOAT32_FROM_BITS
            && ret == Kind::Float(crate::types::FloatTy::F32)
            && want == Kind::Float(crate::types::FloatTy::F64)
        {
            // The checker may widen the builtin's result for its consumer,
            // but the builtin must retain its checked binary32 result lane.
            // Both lanes already share the WBC floating carrier.
            let tmp = self.reg(ret)?;
            self.emit(Op::Builtin {
                dst: tmp,
                builtin,
                args: args.into_boxed_slice(),
                span,
            })?;
            self.emit(Op::FloatWiden { dst, input: tmp })?;
            Some(dst)
        } else if want == Kind::SIGNED64
            && ret == Kind::Integer(Integer::Signed(IntTy::I32))
        {
            let tmp = self.reg(ret)?;
            self.emit(Op::Builtin {
                dst: tmp,
                builtin,
                args: args.into_boxed_slice(),
                span,
            })?;
            self.emit(Op::CastInteger { dst, input: tmp })?;
            Some(dst)
        } else {
            None
        }
    }

    fn coerce_kind(&mut self, reg: Reg, want: Kind) -> Option<Reg> {
        let have = self.kinds[reg.index()];
        if kind_same(have, want) {
            return Some(reg);
        }
        if self.wbc_annotations
            && have == Kind::Float(crate::types::FloatTy::F32)
            && want == Kind::Float(crate::types::FloatTy::F64)
        {
            let dst = self.reg(want)?;
            self.emit(Op::FloatWiden { dst, input: reg })?;
            return Some(dst);
        }
        // The checker can contextualize a narrow local or operand to a
        // wider same-sign lane. Preserve its already-evaluated canonical
        // bits; this is an extension only, never an implicit narrowing.
        if self.wbc_annotations && have.integer().zip(want.integer()).is_some_and(|(from,to)| integer_widens(from,to)) {
            return self.coerce_global_widen(reg, want);
        }
        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
        let u32k = Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32));
        if (have == i32k && want == Kind::SIGNED64)
            || (self.wbc_annotations && have==u32k && want==Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)))
            || ((have == Kind::SIGNED64
                || have == Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)))
                && (want == i32k || want == u32k))
        {
            let dst = self.reg(want)?;
            self.emit(Op::CastInteger { dst, input: reg })?;
            return Some(dst);
        }
        None
    }

    fn coerce_global_widen(&mut self, reg: Reg, want: Kind) -> Option<Reg> {
        let have = self.kinds[reg.index()];
        if kind_same(have, want) {
            return Some(reg);
        }
        if !integer_widens(have.integer()?, want.integer()?) {
            return None;
        }
        let dst = self.reg(want)?;
        self.emit(Op::CastInteger { dst, input: reg })?;
        Some(dst)
    }

    fn coerce_literal(&mut self, expr: &Expr, reg: Reg, want: Kind) -> Option<Reg> {
        let have = self.kinds[reg.index()];
        if kind_same(have, want) {
            return Some(reg);
        }
        if is_integer_literal_expr(expr) && have.integer().is_some() && want.integer().is_some() {
            let dst = self.reg(want)?;
            self.emit(Op::CastInteger { dst, input: reg })?;
            return Some(dst);
        }
        self.coerce_kind(reg, want)
    }

    fn emit_payload_enum_equality(&mut self, dst: Reg, left: Reg, right: Reg, key: &str,
        negate: bool, span: Span) -> Option<()> {
        if self.kinds[left.index()] != Kind::PayloadEnum || self.kinds[right.index()] != Kind::PayloadEnum {
            return None;
        }
        let cases = self.project.enums.get(key)?.payload_cases()?;
        let mut successes = Vec::new();
        for case in cases {
            let lmatch = self.reg(Kind::Bool)?;
            let rmatch = self.reg(Kind::Bool)?;
            self.emit(Op::PayloadTest { dst:lmatch, input:left, tag_word:case.tag_word() as i64, mask:case.tag_mask() as i64, span })?;
            let lmiss = self.emit(Op::If { input:lmatch, equals:false, target:usize::MAX })?;
            self.emit(Op::PayloadTest { dst:rmatch, input:right, tag_word:case.tag_word() as i64, mask:case.tag_mask() as i64, span })?;
            let rmiss = self.emit(Op::If { input:rmatch, equals:false, target:usize::MAX })?;
            if let Some(ty) = case.lane().ty() {
                let kind = Kind::of(&ty)?;
                let a = self.reg(kind)?;
                let b = self.reg(kind)?;
                self.emit(Op::PayloadExtract { dst:a, input:left, mask:case.lane().mask() as i64, span })?;
                self.emit(Op::PayloadExtract { dst:b, input:right, mask:case.lane().mask() as i64, span })?;
                self.emit_equality(dst, a, b, negate, span)?;
            } else {
                self.emit(Op::Const(dst, i64::from(!negate)))?;
            }
            successes.push(self.emit(Op::Jump(usize::MAX))?);
            self.patch(lmiss);
            self.patch(rmiss);
        }
        self.emit(Op::Const(dst, i64::from(negate)))?;
        for jump in successes { self.patch(jump); }
        Some(())
    }

    fn emit_equality(
        &mut self,
        dst: Reg,
        left: Reg,
        right: Reg,
        negate: bool,
        span: Span,
    ) -> Option<()> {
        let lk = self.kinds[left.index()];
        let rk = self.kinds[right.index()];
        if lk == Kind::Str || rk == Kind::Str {
            if !kind_same(lk, Kind::Str) || !kind_same(rk, Kind::Str) {
                return None;
            }
            if negate {
                let tmp = self.reg(Kind::Bool)?;
                self.emit(Op::Builtin {
                    dst: tmp,
                    builtin: BUILTIN_STRING_EQUALS,
                    args: vec![left, right].into_boxed_slice(),
                    span,
                })?;
                self.emit(Op::Unary {
                    dst,
                    operator: UnOp::Not,
                    input: tmp,
                })?;
            } else {
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_STRING_EQUALS,
                    args: vec![left, right].into_boxed_slice(),
                    span,
                })?;
            }
            return Some(());
        }
        let right = self.coerce_kind(right, lk)?;
        self.emit(Op::Binary {
            dst,
            operator: if negate { BinOp::Ne } else { BinOp::Eq },
            left,
            right,
            width: None,
            span,
        })?;
        Some(())
    }

    fn index_arg(&mut self, expr: &Expr) -> Option<Reg> {
        let reg = self.expr(expr)?;
        let kind = self.kinds[reg.index()];
        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
        let i64k = Kind::SIGNED64;
        if kind == i32k {
            return Some(reg);
        }
        if kind == i64k {
            // 索引收敛到 i32；越界由运行时检查（与 checked i32 索引语义一致）。
            let dst = self.reg(i32k)?;
            self.emit(Op::CastInteger { dst, input: reg })?;
            return Some(dst);
        }
        None
    }

    fn render_to_string(&mut self, value: Reg, span: Span) -> Option<Reg> {
        let mut value = value;
        let mut kind = self.kinds[value.index()];
        if matches!(
            kind,
            Kind::Integer(
                Integer::Signed(IntTy::I8 | IntTy::I16)
                    | Integer::Unsigned(crate::types::UIntTy::U8 | crate::types::UIntTy::U16)
            )
        ) {
            let wide = self.reg(Kind::SIGNED64)?;
            self.emit(Op::CastInteger { dst: wide, input: value })?;
            value = wide;
            kind = Kind::SIGNED64;
        }
        if kind == Kind::Float(crate::types::FloatTy::F32) {
            let wide = self.reg(Kind::Float(crate::types::FloatTy::F64))?;
            self.emit(Op::FloatWiden { dst: wide, input: value })?;
            value = wide;
            kind = Kind::Float(crate::types::FloatTy::F64);
        }
        let value_kind = kind;
        if value_kind == Kind::Str {
            return Some(value);
        }
        let builtin = match value_kind {
            Kind::Integer(Integer::Signed(IntTy::I32)) => BUILTIN_I32_TO_STRING,
            Kind::Integer(Integer::Signed(IntTy::I64)) => BUILTIN_I64_TO_STRING,
            Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)) => {
                BUILTIN_U32_TO_STRING
            }
            Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)) => {
                BUILTIN_U64_TO_STRING
            }
            Kind::Float(crate::types::FloatTy::F64) => BUILTIN_F64_TO_STRING,
            Kind::Bool => BUILTIN_BOOL_TO_STRING,
            Kind::Ref => BUILTIN_REF_TO_STRING,
            Kind::Str | Kind::PayloadEnum => return None,
            _ => return None,
        };
        let rendered = self.reg(Kind::Str)?;
        self.emit(Op::Builtin {
            dst: rendered,
            builtin,
            args: vec![value].into_boxed_slice(),
            span,
        })?;
        Some(rendered)
    }

    fn ownership_call(
        &mut self,
        name: &str,
        args: &[Expr],
        ret: Kind,
        span: Span,
    ) -> Option<Reg> {
        let op = self.reg(Kind::Str)?;
        self.pin(op);
        self.emit(Op::StrConst(op, name.to_owned().into_boxed_str()))?;
        let builtin = if ret == Kind::Void {
            BUILTIN_OWNERSHIP_REF
        } else {
            match ret {
                Kind::Integer(Integer::Signed(IntTy::I32))
                | Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)) => {
                    BUILTIN_OWNERSHIP_I32
                }
                Kind::Integer(_) | Kind::Bool => BUILTIN_OWNERSHIP_I64,
                Kind::Float(crate::types::FloatTy::F64) => BUILTIN_OWNERSHIP_F64,
                _ => BUILTIN_OWNERSHIP_REF,
            }
        };
        let dst = self.reg(ret)?;
        let op_dst = if ret == Kind::Void {
            self.reg(Kind::Ref)?
        } else {
            dst
        };
        let mut regs = Vec::with_capacity(args.len() + 1);
        regs.push(op);
        for arg in args {
            regs.push(self.expr(arg)?);
        }
        self.emit(Op::Builtin {
            dst: op_dst,
            builtin,
            args: regs.into_boxed_slice(),
            span,
        })?;
        Some(dst)
    }

    fn lower_string(&mut self, segments: &[StrSeg], dst: Reg, span: Span) -> Option<Reg> {
        if segments.iter().all(|s| matches!(s, StrSeg::Text(_))) {
            let mut text = String::new();
            for seg in segments {
                if let StrSeg::Text(part) = seg {
                    text.push_str(part);
                }
            }
            self.emit(Op::StrConst(dst, text.into_boxed_str()))?;
            return Some(dst);
        }
        let mut current = self.reg(Kind::Str)?;
        self.emit(Op::StrConst(current, Box::from("")))?;
        for seg in segments {
            let piece = match seg {
                StrSeg::Text(text) if text.is_empty() => continue,
                StrSeg::Text(text) => {
                    let reg = self.reg(Kind::Str)?;
                    self.emit(Op::StrConst(reg, text.clone().into_boxed_str()))?;
                    reg
                }
                StrSeg::Expr(inner) => {
                    let value = self.expr(inner)?;
                    self.render_to_string(value, inner.span)?
                }
            };
            let next = self.reg(Kind::Str)?;
            self.emit(Op::Builtin {
                dst: next,
                builtin: BUILTIN_STRING_CONCAT,
                args: vec![current, piece].into_boxed_slice(),
                span,
            })?;
            current = next;
        }
        if self.kinds[dst.index()] == Kind::Str {
            self.emit(Op::Copy(dst, current))?;
            Some(dst)
        } else {
            None
        }
    }

    fn target_signature(&self, target: &FnDef) -> Option<(Vec<Kind>, Kind)> {
        super::signature_with_annotations(target, self.wbc_annotations)
    }

    fn collection_descriptor_reg(&mut self,descriptor:crate::ir::erased_collection::Descriptor)->Option<Reg>{
        let reg=self.reg(Kind::Integer(Integer::Signed(IntTy::I32)))?;
        self.emit(Op::Const(reg,i64::from(descriptor.code())))?;Some(reg)
    }
    fn collection_new(&mut self,expr:&Expr,ty:&Type,dst:Reg,ordinary:u32)->Option<()>{
        if self.wbc_annotations&&narrow_array_ops(ty).is_some(){
            if self.collection_origins.contains(&expr.id){return None;}
            let descriptor=crate::ir::erased_collection::Descriptor::of(ty)?;
            let tag=self.collection_descriptor_reg(descriptor)?;
            return self.emit(Op::Builtin{dst,builtin:crate::hybrid::bytecode::BUILTIN_NARROW_ARRAY_NEW,args:vec![tag].into_boxed_slice(),span:expr.span}).map(|_|());
        }
        if self.wbc_annotations&&u64_sequence_type(ty){
            if self.collection_origins.contains(&expr.id){return None;}
            let descriptor=crate::ir::erased_collection::Descriptor::of(ty)?;
            let tag=self.collection_descriptor_reg(descriptor)?;
            self.emit(Op::Builtin{dst,builtin:crate::hybrid::bytecode::BUILTIN_U64_SEQ_NEW,args:vec![tag].into_boxed_slice(),span:expr.span})?;
            return Some(());
        }
        if self.collection_origins.contains(&expr.id){
            let descriptor=crate::ir::erased_collection::Descriptor::of(ty)?.mutable_constructor();descriptor.wbc_lanes()?;
            let tag=self.collection_descriptor_reg(descriptor)?;
            self.emit(Op::Builtin{dst,builtin:crate::hybrid::bytecode::BUILTIN_TYPED_COLLECTION_NEW,args:vec![tag].into_boxed_slice(),span:expr.span})?;
        }else{self.emit(Op::Builtin{dst,builtin:ordinary,args:Box::new([]),span:expr.span})?;}
        Some(())
    }
    fn packed_emit(&mut self,op:crate::ir::packed_wbc::Op, mut args:Vec<Reg>,span:Span)->Option<Reg>{
        let (kinds,result)=op.kinds();
        if args.len()!=kinds.len(){return None;}
        for (arg,kind) in args.iter_mut().zip(kinds){*arg=self.coerce_kind(*arg,kind)?;}
        let dst=self.reg(result)?;
        self.emit(Op::Builtin{dst,builtin:op.id(),args:args.into_boxed_slice(),span})?;
        Some(dst)
    }
    fn packed_owner_reg(&self,place:crate::ir::PackedPlace)->Option<Reg>{
        self.packed_owners.get(place.slot())?.filter(|(p,_)|*p==place).map(|(_,r)|r)
    }
    fn packed_bind_owner(&mut self,plan:crate::ir::PackedBinding<'_>,span:Span)->Option<()>{
        match plan{
            crate::ir::PackedBinding::Alias{owner}=>{self.packed_owner_reg(owner)?;}
            crate::ir::PackedBinding::Allocate{owner,capacity}=>{
                if self.packed_owners[owner.slot()].is_some(){return None;}
                let capacity=self.expr(capacity)?;
                let reg=self.packed_emit(crate::ir::packed_wbc::Op::New(owner.element()),vec![capacity],span)?;
                self.pin(reg);self.scope_pinned.last_mut()?.push(reg);
                self.packed_owners[owner.slot()]=Some((owner,reg));
            }
        }Some(())
    }
    fn packed_bind_loan(&mut self,plan:crate::ir::PackedSpanBinding<'_>,span:Span)->Option<()>{
        use crate::ir::{PackedLoanMode,packed_wbc::Op as P};
        let parent=if let Some(parent)=plan.parent{*self.packed_loans.get(&parent.view)?}else{self.packed_owner_reg(plan.loan.owner)?};
        let start=self.expr(plan.start)?;let count=self.expr(plan.count)?;
        let op=match plan.loan.mode{PackedLoanMode::Read=>P::Read,PackedLoanMode::Write=>P::Write};
        let reg=self.packed_emit(op,vec![parent,start,count],span)?;
        self.pin(reg);self.scope_pinned.last_mut()?.push(reg);
        if self.packed_loans.insert(plan.loan.view,reg).is_some(){return None;}
        self.packed_loan_scopes.last_mut()?.push((plan.loan.view,reg));
        Some(())
    }
    fn packed_owner_call(&mut self,plan:crate::ir::PackedCall<'_>,span:Span)->Option<Reg>{
        use crate::ir::{PackedOp as O,packed_wbc::Op as P};
        let e=plan.owner.element();let op=match plan.op{O::Len=>P::Len,O::Capacity=>P::Capacity,O::Get=>P::Get(e),O::Set=>P::Set(e),O::TryPush=>P::Push(e)};
        let mut args=vec![self.packed_owner_reg(plan.owner)?];
        for arg in plan.args{args.push(self.expr(arg)?);}
        self.packed_emit(op,args,span)
    }
    fn packed_loan_call(&mut self,plan:crate::ir::PackedSpanCall<'_>,span:Span)->Option<Reg>{
        use crate::ir::{PackedOp as O,PackedFloatPacket,packed_wbc::Op as P};
        let mut args=vec![*self.packed_loans.get(&plan.loan.view)?];
        let op=if let Some((source,operands))=plan.copy(){
            args.push(*self.packed_loans.get(&source.view)?);
            for operand in operands{args.push(self.expr(operand)?);}P::Copy
        }else if let Some(operands)=plan.copy_within(){
            for operand in operands{args.push(self.expr(operand)?);}P::Within
        }else if let Some(packet)=plan.float_packet(){
            match packet{
                PackedFloatPacket::Load{offset}=>{args.push(self.expr(offset)?);P::Load4}
                PackedFloatPacket::Store{offset,value}=>{args.push(self.expr(offset)?);args.push(self.expr(value)?);P::Store4}
            }
        }else{
            let (op,operands)=plan.lane()?;for operand in operands{args.push(self.expr(operand)?);}
            let e=plan.loan.owner.element();match op{O::Len=>P::SpanLen,O::Get=>P::SpanGet(e),O::Set=>P::SpanSet(e),_=>return None}
        };
        self.packed_emit(op,args,span)
    }

    fn expr(&mut self, expr: &Expr) -> Option<Reg> {
        if self.wbc_annotations{
            if let Some(plan)=crate::ir::packed_span_call(self.project,self.module,expr).ok()?{
                let reg=self.packed_loan_call(plan,expr.span)?;
                let want=Kind::of(self.project.types.get(expr.id as usize)?)?;
                return if want==Kind::Void{Some(reg)}else{self.coerce_kind(reg,want)}
            }
            if let Some(plan)=crate::ir::packed_call(self.project,self.module,expr).ok()?{
                let reg=self.packed_owner_call(plan,expr.span)?;
                let want=Kind::of(self.project.types.get(expr.id as usize)?)?;
                return if want==Kind::Void{Some(reg)}else{self.coerce_kind(reg,want)}
            }
        }
        // Narrow arrays have a local exact carrier, never a checked erased
        // collection conversion or a direct Any-return/argument escape.
        if self.wbc_annotations&&self.project.wbc_collection_erasure_sites.get(&expr.id).is_some_and(|ty|narrow_array_ops(ty).is_some()){return None;}
        let site=self.collection_erasure.then(||self.project.wbc_collection_erasure_sites.get(&expr.id)).flatten();
        if let Some(ty)=site{
            let descriptor=crate::ir::erased_collection::Descriptor::of(ty)?;descriptor.wbc_lanes()?;
            let raw=if let ExprKind::Cast{expr:inner,..}=&expr.kind{self.expr(inner)?}else{self.expr_inner(expr)?};
            let dst=self.reg(Kind::Ref)?;let tag=self.collection_descriptor_reg(descriptor)?;
            self.emit(Op::Builtin{dst,builtin:crate::hybrid::bytecode::BUILTIN_TYPED_COLLECTION_ERASE,args:vec![raw,tag].into_boxed_slice(),span:expr.span})?;
            return Some(dst);
        }
        self.expr_inner(expr)
    }
    fn expr_inner(&mut self, expr: &Expr) -> Option<Reg> {
        let project = self.project;
        let id = expr.id as usize;
        if self.wbc_annotations && matches!(expr.kind, ExprKind::Index { .. }) {
            if let Some(read) = crate::ir::packed_record_read(project, expr).ok()? {
                return self.packed_access(read.declaration, read.index, None, expr.span);
            }
        }
        let ty = if self.collection_erasure{project.wbc_collection_erasure_sites.get(&expr.id).or_else(||project.types.get(id))?}else{project.types.get(id)?};
        let scalar=self.wbc_annotations&&scalar_sum_owner_type(ty);
        if (scalar||is_scoped_owner(ty)||(self.wbc_annotations&&task_list_type(ty))||self.shared_key(ty).is_some()||self.shared_collection_spec(ty).is_some()) && !matches!(expr.kind, ExprKind::Ident(_)) {
            self.owner_expressions += 1;
            self.scalar_sum_seen|=scalar;
        }
        let resolution = project.resolutions.get(id)?;
        // Contextual checked signed literal only: it is impossible to feed
        // an arbitrary register, unsigned WideInt, cast or reference into
        // the private literal-pool opcode.
        if (self.wbc_annotations || self.is_global_initializer)
            && *ty == Type::Any && matches!(resolution, Res::None)
        {
            if let ExprKind::Int(value) = &expr.kind {
                let dst = self.reg(Kind::Ref)?;
                self.emit(Op::AnyI64Const(dst, *value))?;
                return Some(dst);
            }
        }
        let kind = if matches!(ty, Type::Any)
            && matches!(
                resolution,
                Res::Builtin { name } if name == "Reflect.New" || name == "Json.Order.Get"
            )
        {
            Kind::Ref
        } else {
            Kind::of(ty)?
        };
        if let Res::None = resolution {
            if let ExprKind::Ident(name) = &expr.kind {
                let src = self.read_local(name)?;
                let src_kind = self.kinds[src.index()];
                // Expressions capture a value, not the binding's mutable slot.
                // Bind can therefore safely own this expression register. A
                // hidden range cursor may only be read by Copy; snapshot it
                // before any width coercion so CastInteger never reads it.
                let dst = self.reg(kind)?;
                if kind_same(src_kind, kind) {
                    self.emit(Op::Copy(dst, src))?;
                } else {
                    let snapshot = self.reg(src_kind)?;
                    self.emit(Op::Copy(snapshot, src))?;
                    let coerced = self.coerce_kind(snapshot, kind)?;
                    self.emit(Op::Copy(dst, coerced))?;
                }
                return Some(dst);
            }
        }
        if let Res::None = resolution {
            if let Some(plan) = MatchPlan::checked(expr, &project.resolutions) {
                if let Some(selected) =
                    plan.literal_bool_arm(&project.types, &project.resolutions, ty)
                {
                    return self.expr(selected);
                }
                let subject_ty = project.types.get(plan.subject.id as usize).cloned();
                let dst = self.reg(kind)?;
                if matches!(subject_ty, Some(Type::PayloadEnum(_))) {
                    return self.match_payload(plan, dst);
                }
                if matches!(subject_ty, Some(Type::InlineSum(_) | Type::RcOption(_))) {
                    return self.match_inline_sum(plan, dst, expr.id);
                }
                if matches!(
                    subject_ty,
                    Some(Type::Array(_) | Type::List(_) | Type::ReadOnlyList(_))
                ) {
                    return self.match_sequence(plan, dst);
                }
                if matches!(subject_ty, Some(Type::Str)) {
                    return self.match_value(plan, dst);
                }
                if matches!(subject_ty, Some(Type::Enum(_))) && matches!(ty, Type::Str) {
                    return self.match_value_with_enum_tail(plan, dst);
                }
                let exact = if self.wbc_annotations {
                    if matches!(ty, Type::InlineSum(InlineSum::Option(_))) {
                        plan.exact_wbc_flat_option(&project.types, ty)?
                    } else if matches!(ty, Type::Struct(_)) {
                        if self.shared_key(ty).is_some() || plan.arms().any(|arm| self.scoped_classes.constructors.contains_key(&arm.result.id)) { return None; }
                        plan.exact_wbc_fresh_scalar_class(project, ty)?
                    } else {
                        plan.exact_wbc_scalar(&project.types, ty)?
                    }
                } else {
                    plan.exact_scalar(&project.types, ty)?
                };
                return self.match_value(exact, dst);
            }
        }
        if let ExprKind::Cast { expr: inner, .. } = &expr.kind {
            let inner_ty = project.types.get(inner.id as usize)?;
            if *inner_ty == Type::Any {
                let src = self.lower_erased_value(inner)?;
                if self.kinds[src.index()] != Kind::Ref {
                    return None;
                }
                match kind {
                    Kind::Ref => {
                        if crate::ir::erased_collection::is_collection(ty){
                            if !self.collection_erasure||!project.collection_restore_sites.contains(&expr.id){return None;}
                            let descriptor=crate::ir::erased_collection::Descriptor::of(ty)?;descriptor.wbc_lanes()?;
                            let dst=self.reg(Kind::Ref)?;let tag=self.collection_descriptor_reg(descriptor)?;
                            self.emit(Op::Builtin{dst,builtin:crate::hybrid::bytecode::BUILTIN_TYPED_COLLECTION_RESTORE,args:vec![src,tag].into_boxed_slice(),span:expr.span})?;
                            return Some(dst);
                        }
                        let dst = self.reg(Kind::Ref)?;
                        self.emit(Op::Copy(dst, src))?;
                        return Some(dst);
                    }
                    Kind::Str => {
                        let dst = self.reg(kind)?;
                        return self.emit_builtin_result(
                            dst,
                            Kind::Str,
                            BUILTIN_ANY_CAST_STR,
                            vec![src],
                            Kind::Str,
                            expr.span,
                        );
                    }
                    Kind::Bool => {
                        let dst = self.reg(kind)?;
                        return self.emit_builtin_result(
                            dst,
                            Kind::Bool,
                            BUILTIN_ANY_CAST_BOOL,
                            vec![src],
                            Kind::Bool,
                            expr.span,
                        );
                    }
                    Kind::Integer(width) => {
                        let tag = match width {
                            Integer::Signed(IntTy::I8) => ANY_CAST_INT_TAG_I8,
                            Integer::Signed(IntTy::I16) => ANY_CAST_INT_TAG_I16,
                            Integer::Signed(IntTy::I32) => ANY_CAST_INT_TAG_I32,
                            Integer::Signed(IntTy::I64) => ANY_CAST_INT_TAG_I64,
                            Integer::Unsigned(crate::types::UIntTy::U8) => ANY_CAST_INT_TAG_U8,
                            Integer::Unsigned(crate::types::UIntTy::U16) => ANY_CAST_INT_TAG_U16,
                            Integer::Unsigned(crate::types::UIntTy::U32) => ANY_CAST_INT_TAG_U32,
                            Integer::Unsigned(crate::types::UIntTy::U64) => ANY_CAST_INT_TAG_U64,
                        };
                        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
                        let tag_reg = self.reg(i32k)?;
                        self.emit(Op::Const(tag_reg, i64::from(tag)))?;
                        let wide = self.reg(Kind::SIGNED64)?;
                        self.emit(Op::Builtin {
                            dst: wide,
                            builtin: BUILTIN_ANY_CAST_INT,
                            args: vec![src, tag_reg].into_boxed_slice(),
                            span: expr.span,
                        })?;
                        if kind == Kind::SIGNED64 {
                            return Some(wide);
                        }
                        let dst = self.reg(kind)?;
                        self.emit(Op::CastInteger { dst, input: wide })?;
                        return Some(dst);
                    }
                    Kind::Float(crate::types::FloatTy::F64) => {
                        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
                        let tag_reg = self.reg(i32k)?;
                        self.emit(Op::Const(tag_reg, i64::from(ANY_CAST_FLOAT_TAG_F64)))?;
                        let dst = self.reg(kind)?;
                        return self.emit_builtin_result(
                            dst,
                            Kind::Float(crate::types::FloatTy::F64),
                            BUILTIN_ANY_CAST_F64,
                            vec![src, tag_reg],
                            Kind::Float(crate::types::FloatTy::F64),
                            expr.span,
                        );
                    }
                    Kind::Float(crate::types::FloatTy::F32) => {
                        let f64k = Kind::Float(crate::types::FloatTy::F64);
                        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
                        let tag_reg = self.reg(i32k)?;
                        self.emit(Op::Const(tag_reg, i64::from(ANY_CAST_FLOAT_TAG_F32)))?;
                        let temp = self.reg(f64k)?;
                        self.emit(Op::Builtin {
                            dst: temp,
                            builtin: BUILTIN_ANY_CAST_F64,
                            args: vec![src, tag_reg].into_boxed_slice(),
                            span: expr.span,
                        })?;
                        let dst = self.reg(kind)?;
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            BUILTIN_F32_FROM_F64,
                            vec![temp],
                            kind,
                            expr.span,
                        );
                    }
                    _ => return None,
                }
            }
        }
        let dst = self.reg(kind)?;
        let op = match resolution {
            Res::None => match (&expr.kind, kind) {
                (ExprKind::Field { base, name }, _) => {
                    if self.wbc_annotations {
                        if let Ok(crate::ir::FieldPlan::Instance(member))=crate::ir::FieldPlan::lower(project,expr) {
                            if let Some(read)=crate::ir::owned_projection(project,expr.id,member).ok()? {
                                use crate::ir::OwnedProjection;
                                let lane=match read{
                                    OwnedProjection::PairArc{declaration,first} if kind==Kind::Ref=>self.owned_pair_slots(base,declaration)?[usize::from(!first)],
                                    OwnedProjection::Tag(declaration) if kind==Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32))=>self.owned_tagged_slots(base,declaration)?.0,
                                    OwnedProjection::BorrowArc(declaration) if kind==Kind::Ref=>self.owned_tagged_slots(base,declaration)?.1,
                                    _=>return None,
                                };
                                // Exact tag snapshot or checked member Get /
                                // local Downgrade only, never a whole-value Ref.
                                self.emit(Op::Copy(dst,lane))?;
                                return Some(dst);
                            }
                        }
                    }
                    let owner = match project.types.get(base.id as usize)? {
                        Type::Struct(key) => {
                            let def = project.structs.get(key)?;
                            if !def.type_params.is_empty() {
                                return None;
                            }
                            if def.is_value
                                && matches!(def.field_type(name)?, Type::FixedFieldArray(_))
                            {
                                return None;
                            }
                            key.clone()
                        }
                        _ => return None,
                    };
                    let def = project.structs.get(&owner)?;
                    let field_ty = def.field_type(name)?;
                    let field_kind = Kind::of(field_ty)?;
                    let base_reg = self.expr(base)?;
                    if self.kinds[base_reg.index()] != Kind::Ref {
                        return None;
                    }
                    if !kind_same(field_kind, kind) {
                        let tmp = self.reg(field_kind)?;
                        self.emit(Op::GetField {
                            dst: tmp,
                            base: base_reg,
                            owner: owner.into_boxed_str(),
                            field: name.clone().into_boxed_str(),
                            span: expr.span,
                        })?;
                        let converted = self.coerce_kind(tmp, kind)?;
                        self.emit(Op::Copy(dst, converted))?;
                        return Some(dst);
                    }
                    if self.shared_key(field_ty).is_some()&&self.shared_key(&Type::Struct(owner.clone())).is_some(){
                        Op::GetSharedClassField{dst,base:base_reg,owner:owner.into_boxed_str(),field:name.clone().into_boxed_str(),span:expr.span}
                    }else{Op::GetField {
                        dst,
                        base: base_reg,
                        owner: owner.into_boxed_str(),
                        field: name.clone().into_boxed_str(),
                        span: expr.span,
                    }}
                }
                (ExprKind::Index { base, index }, _) => {
                    let base_ty = project.types.get(base.id as usize)?;
                    if let Some(spec)=self.shared_collection_spec(base_ty){return self.shared_collection_call(base,std::slice::from_ref(index.as_ref()),dst,kind,spec,"Get",expr.span);}
                    if self.wbc_annotations{
                        if let Some((element,_,get))=narrow_array_ops(base_ty){
                            let base_reg=self.expr(base)?;let idx=self.index_arg(index)?;
                            let value=self.reg(element)?;
                            self.emit(Op::Builtin{dst:value,builtin:get,args:vec![base_reg,idx].into_boxed_slice(),span:expr.span})?;
                            let value=self.coerce_kind(value,kind)?;
                            self.emit(Op::Copy(dst,value))?;return Some(dst);
                        }
                    }
                    if self.wbc_annotations&&u64_sequence_type(base_ty){
                        let base_reg=self.expr(base)?;
                        let idx=self.index_arg(index)?;
                        return self.emit_builtin_result(dst,kind,crate::hybrid::bytecode::BUILTIN_U64_SEQ_GET,vec![base_reg,idx],Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)),expr.span);
                    }
                    let (builtin, elem_kind) = match base_ty {
                        ty if self.wbc_annotations&&task_list_type(ty)=>(crate::hybrid::bytecode::BUILTIN_TASK_LIST_GET,Kind::Ref),
                        Type::Array(inner)
                        | Type::List(inner)
                        | Type::ReadOnlyList(inner) => {
                            let ops = ElemOps::of(inner)?;
                            (ops.get(), ops.kind())
                        }
                        Type::Bytes => (
                            BUILTIN_BYTES_GET,
                            Kind::Integer(Integer::Signed(IntTy::I32)),
                        ),
                        Type::MemView => (
                            BUILTIN_MEMVIEW_GET,
                            Kind::Integer(Integer::Signed(IntTy::I32)),
                        ),
                        _ => return None,
                    };
                    let base_reg = self.expr(base)?;
                    let idx = self.index_arg(index)?;
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![base_reg, idx],
                        elem_kind,
                        expr.span,
                    );
                }
                (ExprKind::Int(n), Kind::Integer(Integer::Signed(_))) => Op::Const(dst, *n),
                (ExprKind::Int(n), Kind::Integer(Integer::Unsigned(_))) if *n >= 0 => {
                    Op::Const(dst, *n)
                }
                (ExprKind::Int(n), Kind::Float(crate::types::FloatTy::F64)) => {
                    Op::Const(dst, (*n as f64).to_bits() as i64)
                }
                (ExprKind::WideInt(n), Kind::Float(crate::types::FloatTy::F64)) => {
                    Op::Const(dst, (*n as f64).to_bits() as i64)
                }
                (ExprKind::Int(n), Kind::Float(crate::types::FloatTy::F32)) => {
                    Op::Const(dst, i64::from((*n as f32).to_bits()))
                }
                (ExprKind::WideInt(n), Kind::Float(crate::types::FloatTy::F32)) => {
                    Op::Const(dst, i64::from((*n as f32).to_bits()))
                }
                (ExprKind::Float(literal), Kind::Float(crate::types::FloatTy::F64)) => {
                    Op::Const(dst, literal.binary64().to_bits() as i64)
                }
                (ExprKind::Float(literal), Kind::Float(crate::types::FloatTy::F32)) => Op::Const(
                    dst,
                    i64::from((literal.widened_binary32() as f32).to_bits()),
                ),
                (ExprKind::Bool(p), Kind::Bool) => Op::Const(dst, i64::from(*p)),
                (
                    ExprKind::EnumVariant { value, .. },
                    Kind::Integer(Integer::Signed(IntTy::I64)),
                ) => Op::Const(dst, *value),
                (ExprKind::Str(segments), Kind::Str) => {
                    return self.lower_string(segments, dst, expr.span);
                }
                (ExprKind::BytesLit(bytes), Kind::Ref) => {
                    Op::BytesConst(dst, bytes.clone().into_boxed_slice())
                }
                (ExprKind::Array(items), Kind::Ref) => {
                    if self.wbc_annotations{
                        if let Some((element,push,_))=narrow_array_ops(ty){
                            self.collection_new(expr,ty,dst,BUILTIN_ARRAY_NEW)?;
                            for item in items{
                                let value=self.expr(item)?;let value=self.coerce_literal(item,value,element)?;
                                if self.kinds[value.index()]!=element{return None;}
                                let scratch=self.reg(Kind::SIGNED64)?;
                                self.emit(Op::Builtin{dst:scratch,builtin:push,args:vec![dst,value].into_boxed_slice(),span:expr.span})?;
                            }
                            return Some(dst);
                        }
                    }
                    let (inner, new_builtin) = match ty {
                        Type::List(inner) | Type::ReadOnlyList(inner) => {
                            (inner.as_ref(), BUILTIN_LIST_NEW)
                        }
                        Type::Array(inner) => (inner.as_ref(), BUILTIN_ARRAY_NEW),
                        _ => return None,
                    };
                    let ops = ElemOps::of(inner)?;
                    self.collection_new(expr,ty,dst,new_builtin)?;
                    for item in items {
                        let value = self.expr(item)?;
                        let scratch = self.reg(Kind::SIGNED64)?;
                        self.emit(Op::Builtin {
                            dst: scratch,
                            builtin: if self.wbc_annotations&&u64_sequence_type(ty){crate::hybrid::bytecode::BUILTIN_U64_SEQ_PUSH}else{ops.push()},
                            args: vec![dst, value].into_boxed_slice(),
                            span: expr.span,
                        })?;
                    }
                    return Some(dst);
                }
                _ => return None,
            },
            Res::StructCtor { key } => {
                let def = project.structs.get(key)?;
                if !def.type_params.is_empty()
                    || kind != Kind::Ref
                {
                    return None;
                }
                if def.is_value {
                    let layout = project.value_layout(key)?;
                    if !layout.is_pod() && !layout.is_local_wide() {
                        return None;
                    }
                    let plan = ConstructorPlan::lower(project, expr).ok()?;
                    self.emit(Op::NewObj {
                        dst,
                        key: key.clone().into_boxed_str(),
                        span: expr.span,
                        leased:false,
                    })?;
                    for init in plan.initializers() {
                        let init = init.ok()?;
                        if let Some(elements) = init.fixed_elements().ok()? {
                            for (lane, (slot, item)) in elements.enumerate() {
                                let expected = record_slot_kind(slot.kind)?;
                                let input = self.expr(item)?;
                                let input = self.coerce_literal(item, input, expected)?;
                                if self.kinds[input.index()] != expected {
                                    return None;
                                }
                                self.emit(Op::RecordSetLane {
                                    base: dst,
                                    owner: key.clone().into_boxed_str(),
                                    field: init.name.to_owned().into_boxed_str(),
                                    lane: lane as u8,
                                    kind: slot.kind,
                                    input,
                                    span: item.span,
                                })?;
                            }
                        } else {
                            if matches!(init.ty, Type::FixedFieldArray(_)) {
                                return None;
                            }
                            let expected = Kind::of(init.ty)?;
                            let input = self.expr(init.expression)?;
                            let input = self.coerce_literal(init.expression, input, expected)?;
                            if self.kinds[input.index()] != expected {
                                return None;
                            }
                            self.emit(Op::SetField {
                                base: dst,
                                owner: key.clone().into_boxed_str(),
                                field: init.name.to_owned().into_boxed_str(),
                                input,
                                span: init.expression.span,
                            })?;
                        }
                    }
                    return Some(dst);
                }
                let ExprKind::StructLit { fields, .. } = &expr.kind else {
                    return None;
                };
                let leased=self.scoped_classes.constructors.contains_key(&expr.id);
                if !leased&&self.shared_key(ty).is_some(){self.emit(Op::NewSharedClass{dst,key:key.clone().into_boxed_str(),span:expr.span})?;}
                else{self.emit(Op::NewObj {dst,key:key.clone().into_boxed_str(),span:expr.span,leased})?;}
                for (fname, _, _) in &def.fields {
                    let (_, value) = fields.iter().find(|(n, _)| n == fname)?;
                    let field_ty = def.field_type(fname)?;
                    if self.wbc_annotations&&crate::hybrid::channel_field::source_kind(field_ty)==Some(crate::hybrid::channel_field::Kind::String)
                        &&(!crate::hybrid::channel_field::eligible_class(def)||!crate::hybrid::channel_field::string_flow(project).stores.contains(&value.id)){return None;}
                    let input = self.expr(value)?;
                    if self.kinds[input.index()] != Kind::of(field_ty)? {
                        return None;
                    }
                    self.emit(Op::SetField {
                        base: dst,
                        owner: key.clone().into_boxed_str(),
                        field: fname.clone().into_boxed_str(),
                        input,
                        span: value.span,
                    })?;
                }
                return Some(dst);
            }
            Res::Simd { op } => {
                use crate::ir::{SimdOp, SimdWordBits, SimdWordShiftKind};
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                let operands = op.operands(args);
                let (builtin, immediate) = match op {
                    SimdOp::Int32x4 => (BUILTIN_SIMD_INT32X4, None),
                    SimdOp::Float32x4 => (BUILTIN_SIMD_FLOAT32X4, None),
                    SimdOp::AddFloat32 => (BUILTIN_SIMD_ADD_FLOAT32, None),
                    SimdOp::MulFloat32 => (BUILTIN_SIMD_MUL_FLOAT32, None),
                    SimdOp::AddFloat32Canonical => (BUILTIN_SIMD_ADD_FLOAT32_CANONICAL, None),
                    SimdOp::SubFloat32Canonical => (BUILTIN_SIMD_SUB_FLOAT32_CANONICAL, None),
                    SimdOp::MulFloat32Canonical => (BUILTIN_SIMD_MUL_FLOAT32_CANONICAL, None),
                    SimdOp::DivFloat32Canonical => (BUILTIN_SIMD_DIV_FLOAT32_CANONICAL, None),
                    SimdOp::Float32x4ToRawBits => (BUILTIN_SIMD_FLOAT32X4_TO_RAW_BITS, None),
                    SimdOp::Float32x4FromRawBits => (BUILTIN_SIMD_FLOAT32X4_FROM_RAW_BITS, None),
                    SimdOp::PermuteInt32(p) => (BUILTIN_SIMD_PERMUTE_INT32, Some(i64::from(p.bits()))),
                    SimdOp::PermuteFloat32(p) => (BUILTIN_SIMD_PERMUTE_FLOAT32, Some(i64::from(p.bits()))),
                    SimdOp::Int32WordBits(SimdWordBits::And) => (BUILTIN_SIMD_AND_INT32, None),
                    SimdOp::Int32WordBits(SimdWordBits::Or) => (BUILTIN_SIMD_OR_INT32, None),
                    SimdOp::Int32WordBits(SimdWordBits::Xor) => (BUILTIN_SIMD_XOR_INT32, None),
                    SimdOp::Int32WordBits(SimdWordBits::Not) => (BUILTIN_SIMD_NOT_INT32, None),
                    SimdOp::Int32WordBits(SimdWordBits::Select) => (BUILTIN_SIMD_BITSELECT_INT32, None),
                    SimdOp::Int32WordShift(shift) => {
                        let builtin = match shift.kind() {
                            SimdWordShiftKind::Left => BUILTIN_SIMD_SHL_INT32,
                            SimdWordShiftKind::RightLogical => BUILTIN_SIMD_SHR_LOGICAL_INT32,
                            SimdWordShiftKind::RightArithmetic => BUILTIN_SIMD_SHR_ARITHMETIC_INT32,
                        };
                        (builtin, Some(i64::from(shift.count())))
                    }
                    SimdOp::LessFloat32 => (BUILTIN_SIMD_LESS_FLOAT32, None),
                    SimdOp::SelectFloat32 => (BUILTIN_SIMD_SELECT_FLOAT32, None),
                    SimdOp::LessInt32 => (BUILTIN_SIMD_LESS_INT32, None),
                    SimdOp::SelectInt32 => (BUILTIN_SIMD_SELECT_INT32, None),
                    SimdOp::MaskBits => (BUILTIN_SIMD_MASK_BITS, None),
                    SimdOp::MinInt32 => (BUILTIN_SIMD_MIN_INT32, None),
                    SimdOp::MaxInt32 => (BUILTIN_SIMD_MAX_INT32, None),
                    SimdOp::ClampInt32 => (BUILTIN_SIMD_CLAMP_INT32, None),
                    SimdOp::SumWideInt32 => (BUILTIN_SIMD_SUM_WIDE_INT32, None),
                    SimdOp::SumFloat32 => (BUILTIN_SIMD_SUM_FLOAT32, None),
                    SimdOp::MinFloat32 => (BUILTIN_SIMD_MIN_FLOAT32, None),
                    SimdOp::MaxFloat32 => (BUILTIN_SIMD_MAX_FLOAT32, None),
                    SimdOp::LaneFloat32(index) => (BUILTIN_SIMD_LANE_FLOAT32, Some(i64::from(*index))),
                    SimdOp::Add => (BUILTIN_SIMD_ADD, None),
                    SimdOp::Sub => (BUILTIN_SIMD_SUB, None),
                    SimdOp::Mul => (BUILTIN_SIMD_MUL, None),
                    SimdOp::Lane(index) => (BUILTIN_SIMD_LANE, Some(i64::from(*index))),
                    SimdOp::SizeOf => (BUILTIN_SIMD_SIZE_OF, None),
                    SimdOp::AlignOf => (BUILTIN_SIMD_ALIGN_OF, None),
                    SimdOp::Load => (BUILTIN_SIMD_LOAD, None),
                    SimdOp::Store => (BUILTIN_SIMD_STORE, None),
                    SimdOp::LoadFloat32 => (BUILTIN_SIMD_LOAD_FLOAT32, None),
                    SimdOp::StoreFloat32 => (BUILTIN_SIMD_STORE_FLOAT32, None),
                    SimdOp::LoadFloat32Tail => (BUILTIN_SIMD_LOAD_FLOAT32_TAIL, None),
                    SimdOp::StoreFloat32Tail => (BUILTIN_SIMD_STORE_FLOAT32_TAIL, None),
                    SimdOp::LoadInt32Tail => (BUILTIN_SIMD_LOAD_INT32_TAIL, None),
                    SimdOp::StoreInt32Tail => (BUILTIN_SIMD_STORE_INT32_TAIL, None),
                };
                let (params, ret_ty) = op.signature();
                if operands.len() > params.len() {
                    return None;
                }
                let mut regs = Vec::with_capacity(operands.len() + usize::from(immediate.is_some()));
                for (arg, expected_ty) in operands.iter().zip(params.iter()) {
                    let expected = Kind::of(expected_ty)?;
                    let reg = self.expr(arg)?;
                    let reg = self.coerce_literal(arg, reg, expected)?;
                    if self.kinds[reg.index()] != expected {
                        return None;
                    }
                    regs.push(reg);
                }
                if let Some(value) = immediate {
                    let imm = self.reg(Kind::SIGNED64)?;
                    self.emit(Op::Const(imm, value))?;
                    regs.push(imm);
                }
                let ret_kind = if ret_ty == Type::Void {
                    Kind::SIGNED64
                } else {
                    Kind::of(&ret_ty)?
                };
                return self.emit_builtin_result(
                    dst,
                    kind,
                    builtin,
                    regs,
                    ret_kind,
                    expr.span,
                );
            }
            Res::Fma32 { op } => {
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                let _ = op;
                if args.len() != 3 {
                    return None;
                }
                let f32k = Kind::Float(crate::types::FloatTy::F32);
                if kind != f32k {
                    return None;
                }
                let mut regs = Vec::with_capacity(3);
                for arg in args {
                    let reg = self.expr(arg)?;
                    if self.kinds[reg.index()] != f32k {
                        return None;
                    }
                    regs.push(reg);
                }
                self.emit(Op::Builtin {
                    dst,
                    builtin: BUILTIN_F32_FMA,
                    args: regs.into_boxed_slice(),
                    span: expr.span,
                })?;
                return Some(dst);
            }
            Res::ReadWindow { module, reader } | Res::WriteWindow { module, writer: reader } => {
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                let [owner, start, end, _consumer] = args.as_slice() else {
                    return None;
                };
                let owner_reg = self.expr(owner)?;
                if self.kinds[owner_reg.index()] != Kind::Ref {
                    return None;
                }
                let start_reg = self.expr(start)?;
                let start_reg = self.coerce_literal(start, start_reg, Kind::SIGNED64)?;
                let end_reg = self.expr(end)?;
                let end_reg = self.coerce_literal(end, end_reg, Kind::SIGNED64)?;
                if self.kinds[start_reg.index()] != Kind::SIGNED64
                    || self.kinds[end_reg.index()] != Kind::SIGNED64
                {
                    return None;
                }
                let view = self.reg(Kind::Ref)?;
                self.emit(Op::Builtin {
                    dst: view,
                    builtin: BUILTIN_MEMVIEW_NEW,
                    args: vec![owner_reg, start_reg, end_reg].into_boxed_slice(),
                    span: expr.span,
                })?;
                let target = project.functions.get(&format!("m{module}::{reader}"))?;
                let (params, ret) = self.target_signature(target)?;
                if params.len() != 1 || params[0] != Kind::Ref || ret != Kind::Integer(Integer::Signed(IntTy::I32)) {
                    return None;
                }
                if kind != ret {
                    return None;
                }
                self.emit(Op::Call {
                    dst,
                    module: *module,
                    name: reader.clone().into_boxed_str(),
                    args: vec![view].into_boxed_slice(),
                    source_file: None,
                    span: expr.span,
                })?;
                return Some(dst);
            }
            Res::IntegerShift { op } => {
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                let [value, _immediate] = args.as_slice() else {
                    return None;
                };
                let input = self.expr(value)?;
                let input_kind = Kind::Integer(op.integer());
                if self.kinds[input.index()] != input_kind {
                    return None;
                }
                let shifted = self.reg(input_kind)?;
                self.emit(Op::IntegerShift {
                    dst: shifted,
                    input,
                    operation: op.operation(),
                    integer: op.integer(),
                    count: op.count(),
                    span: expr.span,
                })?;
                let value = if self.kinds[shifted.index()] == kind {
                    shifted
                } else if self.kinds[shifted.index()].integer().is_some()
                    && kind.integer().is_some()
                {
                    let cast = self.reg(kind)?;
                    self.emit(Op::CastInteger {
                        dst: cast,
                        input: shifted,
                    })?;
                    cast
                } else {
                    return None;
                };
                self.emit(Op::Copy(dst, value))?;
                return Some(dst);
            }
            Res::InlineSum { variant, layout } if kind == Kind::InlineSum => {
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                let input = if variant.has_payload() {
                    let [arg] = args.as_slice() else {
                        return None;
                    };
                    let payload_ty = layout.payload_type(*variant)?;
                    let expected = Kind::of(&payload_ty)?;
                    let reg = self.expr(arg)?;
                    Some(self.coerce_literal(arg, reg, expected)?)
                } else {
                    if !args.is_empty() {
                        return None;
                    }
                    None
                };
                Op::InlineSumPack {
                    dst,
                    variant: *variant,
                    layout: *layout,
                    input,
                    span: expr.span,
                }
            }
            Res::ResultCombinator {
                name,
                input,
                output,
                callback_module,
                callback_name,
            } => {
                return self.lower_result_combinator(
                    expr,
                    dst,
                    name,
                    *input,
                    *output,
                    *callback_module,
                    callback_name,
                );
            }
            Res::OptionCombinator {
                name,
                input,
                output,
                callback_module,
                callback_name,
            } => {
                return self.lower_option_combinator(
                    expr,
                    dst,
                    name,
                    *input,
                    *output,
                    *callback_module,
                    callback_name,
                );
            }
            Res::OptionOkOr { input, output } => {
                return self.lower_option_ok_or(expr, dst, *input, *output);
            }
            Res::PayloadConstructor(case) if kind == Kind::PayloadEnum => {
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                let input = match (case.lane().ty(), args.as_slice()) {
                    (None, []) => None,
                    (Some(payload_ty), [arg]) => {
                        let expected = Kind::of(&payload_ty)?;
                        let reg = self.expr(arg)?;
                        if self.kinds[reg.index()] != expected {
                            return None;
                        }
                        Some(reg)
                    }
                    _ => return None,
                };
                Op::PayloadPack {
                    dst,
                    input,
                    tag_word: case.tag_word() as i64,
                    mask: case.tag_mask() as i64,
                    span: expr.span,
                }
            }
            Res::FixedFieldIndex { lane } => {
                let fixed = FixedFieldIndex::lower(project, expr).ok()??;
                let ExprKind::Index { base, .. } = &expr.kind else {
                    return None;
                };
                let ExprKind::Field { base: receiver, name: field } = &base.kind else {
                    return None;
                };
                let Type::Struct(owner) = project.types.get(receiver.id as usize)? else {
                    return None;
                };
                let expected = record_slot_kind(fixed.slot.kind)?;
                if !kind_same(kind, expected) {
                    return None;
                }
                let base_reg = self.expr(fixed.receiver)?;
                if self.kinds[base_reg.index()] != Kind::Ref {
                    return None;
                }
                Op::RecordGetLane {
                    dst,
                    base: base_reg,
                    owner: owner.clone().into_boxed_str(),
                    field: field.clone().into_boxed_str(),
                    lane: *lane,
                    kind: fixed.slot.kind,
                    span: expr.span,
                }
            }
            Res::DynamicFixedFieldIndex { owner, .. } => {
                let dynamic = DynamicFixedFieldIndex::lower(project, expr).ok()??;
                let ExprKind::Index { base, .. } = &expr.kind else {
                    return None;
                };
                let ExprKind::Field { name: field, .. } = &base.kind else {
                    return None;
                };
                let kind_slot = dynamic.legal_slots().first()?.kind;
                let expected = record_slot_kind(kind_slot)?;
                if !kind_same(kind, expected) {
                    return None;
                }
                let base_reg = self.expr(dynamic.receiver)?;
                if self.kinds[base_reg.index()] != Kind::Ref {
                    return None;
                }
                let idx = self.expr(dynamic.index)?;
                if self.kinds[idx.index()] != Kind::Integer(Integer::Signed(IntTy::I32)) {
                    return None;
                }
                Op::RecordGetLaneDynamic {
                    dst,
                    base: base_reg,
                    index: idx,
                    owner: owner.clone().into_boxed_str(),
                    field: field.clone().into_boxed_str(),
                    kind: kind_slot,
                    span: expr.span,
                }
            }
            Res::PayloadPattern { .. } => return None,
            Res::EnumVariant { value, .. }
                if kind == Kind::Integer(Integer::Signed(IntTy::I64)) =>
            {
                Op::Const(dst, *value)
            }
            Res::ScopedCallableRef{module,name,captures,signature,capture_signature} if kind==Kind::Ref=>{
                let args=captures.iter().map(|(name,_)|self.local(name)).collect::<Option<Vec<_>>>()?;
                Op::ScopedCallableRef{dst,module:*module,name:name.clone().into_boxed_str(),args:args.into_boxed_slice(),signature:*signature,capture_signature:*capture_signature,span:expr.span}
            },
            Res::DelegateRef {module,name,signature} if kind==Kind::Ref=>Op::DelegateRef{dst,module:*module,name:name.clone().into_boxed_str(),signature:*signature,span:expr.span},
            Res::FnRef { module, name } if kind == Kind::Ref => Op::FnRef {
                dst,
                module: *module,
                name: name.clone().into_boxed_str(),
                span: expr.span,
            },
            Res::Global { module, name } => {
                let g = project.globals.get(&format!("m{module}::{name}"))?;
                let gkind = Kind::of(&g.ty)?;
                if let Some(spec)=self.shared_collection_spec(&g.ty){self.owner_expressions+=1;return self.emit(Op::SharedCollectionGlobal{reg:dst,module:*module,name:name.clone().into_boxed_str(),spec,get:true,span:expr.span}).map(|_|dst);}
                if kind_same(kind, gkind) {
                    Op::GlobalGet {
                        dst,
                        module: *module,
                        name: name.clone().into_boxed_str(),
                        span: expr.span,
                    }
                } else {
                    let tmp = self.reg(gkind)?;
                    self.emit(Op::GlobalGet {
                        dst: tmp,
                        module: *module,
                        name: name.clone().into_boxed_str(),
                        span: expr.span,
                    })?;
                    let converted = self.coerce_global_widen(tmp, kind)?;
                    self.emit(Op::Copy(dst, converted))?;
                    return Some(dst);
                }
            }
            Res::Compute { op } => match op.bind(expr).ok()? {
                Inputs::AwaitSync(inner) => {
                    let value = self.expr(inner)?;
                    let value = self.coerce_kind(value, kind)?;
                    self.emit(Op::Copy(dst, value))?;
                    return Some(dst);
                }
                Inputs::AwaitOutcome(inner) => {
                    let builtin = match project.types.get(inner.id as usize) {
                        Some(Type::AsyncTask(payload)) => match **payload {
                            Type::Int(IntTy::I32) => BUILTIN_TASK_AWAIT_OUTCOME_I32,
                            Type::Bool => BUILTIN_TASK_AWAIT_OUTCOME_BOOL,
                            Type::Int(IntTy::I8) => BUILTIN_TASK_AWAIT_OUTCOME_INT8,
                            Type::Int(IntTy::I16) => BUILTIN_TASK_AWAIT_OUTCOME_INT16,
                            Type::UInt(crate::types::UIntTy::U8) => {
                                BUILTIN_TASK_AWAIT_OUTCOME_UINT8
                            }
                            Type::UInt(crate::types::UIntTy::U16) => {
                                BUILTIN_TASK_AWAIT_OUTCOME_UINT16
                            }
                            Type::UInt(crate::types::UIntTy::U32) => {
                                BUILTIN_TASK_AWAIT_OUTCOME_UINT32
                            }
                            Type::Float(crate::types::FloatTy::F32) => {
                                BUILTIN_TASK_AWAIT_OUTCOME_FLOAT32
                            }
                            Type::Int(IntTy::I64) => crate::hybrid::bytecode::BUILTIN_TASK_WIDE_AWAIT_I64,
                            Type::UInt(crate::types::UIntTy::U64) => crate::hybrid::bytecode::BUILTIN_TASK_WIDE_AWAIT_U64,
                            Type::Float(crate::types::FloatTy::F64) => crate::hybrid::bytecode::BUILTIN_TASK_WIDE_AWAIT_F64,
                            _ => return None,
                        },
                        _ => BUILTIN_TASK_AWAIT_OUTCOME,
                    };
                    let certified_alternate = self.checked_resume.is_some_and(|plan|
                        plan.sites.iter().any(|site| site.await_id == expr.id && site.alternate_task.is_some()));
                    let task_reg = if certified_alternate && matches!(project.types.get(inner.id as usize),
                        Some(Type::AsyncTask(payload)) if crate::ir::WideTaskKind::from_payload(payload).is_some()) {
                        // The continuation checker proves two exhaustive bool
                        // arms, one exact same-kind captured handle each, and
                        // the bounded induction predicate. No erased general
                        // reference match is admitted through this path.
                        let match_plan = MatchPlan::checked(inner, &project.resolutions)?;
                        let arms: Vec<_> = match_plan.arms().collect();
                        if arms.len() != 2 || arms.iter().any(|arm| arm.guard.is_some()
                            || !matches!(arm.pattern, PatternPlan::Constant(test) if matches!(test.kind, ExprKind::Bool(_)))
                            || !matches!(arm.result.kind, ExprKind::Ident(_))
                            || project.types.get(arm.result.id as usize) != project.types.get(inner.id as usize)) {
                            return None;
                        }
                        let literal = |arm: &crate::ir::MatchArmPlan<'_>| match arm.pattern {
                            PatternPlan::Constant(test) => match test.kind { ExprKind::Bool(b) => Some(b), _ => None },
                            _ => None,
                        };
                        if literal(&arms[0]) == literal(&arms[1]) { return None; }
                        let dst = self.reg(Kind::Ref)?;
                        self.match_value_with_enum_tail(match_plan, dst)?
                    } else {
                        self.expr(inner)?
                    };
                    if self.kinds[task_reg.index()] != Kind::Ref {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![task_reg],
                        if crate::ir::WideTaskKind::from_outcome(project.types.get(expr.id as usize)?).is_some() { Kind::Ref } else { Kind::PayloadEnum },
                        expr.span,
                    );
                }
                Inputs::AwaitTaskJoin(join) => {
                    let task_reg = self.expr(join.task)?;
                    if self.kinds[task_reg.index()] != Kind::Ref {
                        return None;
                    }
                    let (builtin, ret_kind) = match kind {
                        Kind::Integer(Integer::Signed(IntTy::I32)) => {
                            (BUILTIN_TASK_AWAIT_I32, Kind::Integer(Integer::Signed(IntTy::I32)))
                        }
                        Kind::SIGNED64 => (BUILTIN_TASK_AWAIT_I64, Kind::SIGNED64),
                        Kind::Float(crate::types::FloatTy::F64) => (
                            BUILTIN_TASK_AWAIT_F64,
                            Kind::Float(crate::types::FloatTy::F64),
                        ),
                        Kind::Bool => (BUILTIN_TASK_AWAIT_BOOL, Kind::Bool),
                        Kind::Ref | Kind::Str => (BUILTIN_TASK_AWAIT_REF, Kind::Ref),
                        _ => return None,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![task_reg],
                        ret_kind,
                        expr.span,
                    );
                }
                Inputs::Float32Arithmetic(operation, left, right) => {
                    let f32k = Kind::Float(crate::types::FloatTy::F32);
                    // The checked outer consumer may request binary64, but
                    // the recorded operation must still round in binary32.
                    let result = dst;
                    let dst = if kind == f32k { dst }
                        else if self.wbc_annotations && kind == Kind::Float(crate::types::FloatTy::F64) {
                            self.reg(f32k)?
                        } else { return None; };
                    let left = self.expr(left)?;
                    let right = self.expr(right)?;
                    if self.kinds[left.index()] != f32k || self.kinds[right.index()] != f32k {
                        return None;
                    }
                    let builtin = match operation {
                        crate::ir::Float32Arithmetic::Add => BUILTIN_F32_ADD,
                        crate::ir::Float32Arithmetic::Sub => BUILTIN_F32_SUB,
                        crate::ir::Float32Arithmetic::Mul => BUILTIN_F32_MUL,
                        crate::ir::Float32Arithmetic::Div => BUILTIN_F32_DIV,
                    };
                    self.emit(Op::Builtin {
                        dst,
                        builtin,
                        args: vec![left, right].into_boxed_slice(),
                        span: expr.span,
                    })?;
                    if result != dst {
                        self.emit(Op::FloatWiden { dst: result, input: dst })?;
                    }
                    return Some(result);
                }
                Inputs::ToFloat32(cast, input) => {
                    let f32k = Kind::Float(crate::types::FloatTy::F32);
                    let result = dst;
                    let dst = if kind == f32k { dst }
                        else if self.wbc_annotations && kind == Kind::Float(crate::types::FloatTy::F64) {
                            self.reg(f32k)?
                        } else { return None; };
                    let input_reg = self.expr(input)?;
                    let input_kind = self.kinds[input_reg.index()];
                    match cast {
                        crate::ir::Float32Cast::Floating => {
                            if input_kind == f32k {
                                self.emit(Op::Copy(dst, input_reg))?;
                            } else if input_kind == Kind::Float(crate::types::FloatTy::F64) {
                                self.emit(Op::Builtin {
                                    dst,
                                    builtin: BUILTIN_F32_FROM_F64,
                                    args: vec![input_reg].into_boxed_slice(),
                                    span: expr.span,
                                })?;
                            } else {
                                return None;
                            }
                        }
                        crate::ir::Float32Cast::Signed => {
                            if input_kind.integer().is_none() {
                                return None;
                            }
                            let wide = if input_kind == Kind::SIGNED64 {
                                input_reg
                            } else {
                                let cast = self.reg(Kind::SIGNED64)?;
                                self.emit(Op::CastInteger {
                                    dst: cast,
                                    input: input_reg,
                                })?;
                                cast
                            };
                            self.emit(Op::Builtin {
                                dst,
                                builtin: BUILTIN_F32_FROM_SIGNED_I64,
                                args: vec![wide].into_boxed_slice(),
                                span: expr.span,
                            })?;
                        }
                        crate::ir::Float32Cast::Unsigned => {
                            if input_kind.integer().is_none()
                                || !matches!(
                                    input_kind,
                                    Kind::Integer(Integer::Unsigned(_))
                                )
                            {
                                return None;
                            }
                            // The builtin reads the unsigned bits through the i64
                            // transport. A 64-bit integer cast preserves every bit.
                            let wide = self.reg(Kind::SIGNED64)?;
                            self.emit(Op::CastInteger { dst: wide, input: input_reg })?;
                            self.emit(Op::Builtin {
                                dst,
                                builtin: BUILTIN_F32_FROM_UNSIGNED_U64,
                                args: vec![wide].into_boxed_slice(),
                                span: expr.span,
                            })?;
                        }
                    }
                    if result != dst {
                        self.emit(Op::FloatWiden { dst: result, input: dst })?;
                    }
                    return Some(result);
                }
                Inputs::Constant(bits) => {
                    if let Some(width) = op.integer {
                        // Folded bits are already normalized in the narrower
                        // lane. A same-sign extension preserves their i64 value.
                        if !integer_widens(width, kind.integer()?) || width.wrap(bits) != bits {
                            return None;
                        }
                    } else if kind != Kind::Float(crate::types::FloatTy::F64)
                        || op.float_result != Some(crate::types::FloatTy::F64)
                    {
                        return None;
                    }
                    Op::Const(dst, bits)
                }
                Inputs::Cast(input) => {
                    let source_ty = project.types.get(input.id as usize)?;
                    let from_kind = Kind::of(source_ty)?;
                    let is_literal = matches!(
                        &input.kind,
                        ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_)
                    );

                    // A checked bool identity cast has no conversion or
                    // integer-width operand. This also preserves the frozen
                    // result type of a scoped scalar closure.
                    if kind == Kind::Bool && from_kind == Kind::Bool && ty == &Type::Bool {
                        let input_reg=self.expr(input)?;
                        if self.kinds[input_reg.index()]!=Kind::Bool { return None; }
                        self.emit(Op::Copy(dst,input_reg))?;
                        return Some(dst);
                    }
                    // Exact, nonowning flat scalar sum identity casts are
                    // copies, not a representation conversion or Any restore.
                    if kind==Kind::InlineSum&&from_kind==Kind::InlineSum&&source_ty==ty&&scalar_sum_owner_type(ty){
                        let input_reg=self.expr(input)?;
                        if self.kinds[input_reg.index()]!=Kind::InlineSum{return None;}
                        self.emit(Op::Copy(dst,input_reg))?;return Some(dst);
                    }
                    if kind == Kind::Ref && from_kind == Kind::Ref && !is_literal {
                        let input_reg = self.expr(input)?;
                        if self.kinds[input_reg.index()] != from_kind {
                            return None;
                        }
                        self.emit(Op::Copy(dst, input_reg))?;
                        return Some(dst);
                    } else if kind == Kind::Float(crate::types::FloatTy::F64) {
                        if op.float_result != Some(crate::types::FloatTy::F64)
                            || ty != &crate::Type::Float(crate::types::FloatTy::F64)
                            || !matches!(
                                from_kind,
                                Kind::Integer(
                                    Integer::Signed(IntTy::I32 | IntTy::I64)
                                        | Integer::Unsigned(
                                            crate::types::UIntTy::U32
                                                | crate::types::UIntTy::U64
                                        )
                                ) | Kind::Float(
                                    crate::types::FloatTy::F64 | crate::types::FloatTy::F32
                                )
                            )
                        {
                            return None;
                        }
                        let input_reg = self.expr(input)?;
                        let cast = if from_kind == kind {
                            Op::Copy(dst, input_reg)
                        } else if from_kind == Kind::Float(crate::types::FloatTy::F32)
                            && kind == Kind::Float(crate::types::FloatTy::F64)
                        {
                            Op::FloatWiden { dst, input: input_reg }
                        } else {
                            Op::CastInteger { dst, input: input_reg }
                        };
                        self.emit(cast)?;
                        return Some(dst);
                    }

                    // The recorded cast target may differ from the expression's
                    // contextual numeric type (for example `x as int32` widened
                    // to `int` at the use site): perform the checked target cast
                    // first, then promote the result to the outer register kind.
                    let to = op.integer?;
                    // Uncontextualized signed literals (including -1) have
                    // a checked i64 carrier. Wide literals are checked u64.
                    let valid_integer_cast = matches!(
                        source_ty,
                        Type::Int(_) | Type::UInt(_) | Type::LitInt(_)
                    );
                    let valid_float_to_integer = matches!(
                        (from_kind, to),
                        (
                            Kind::Float(
                                crate::types::FloatTy::F64 | crate::types::FloatTy::F32
                            ),
                            Integer::Signed(IntTy::I32 | IntTy::I64)
                                | Integer::Unsigned(
                                    crate::types::UIntTy::U32 | crate::types::UIntTy::U64
                                )
                        )
                    );
                    if !(valid_integer_cast || valid_float_to_integer) {
                        return None;
                    }
                    let target_kind = Kind::Integer(to);
                    let expression_integer = kind.integer()?;
                    let promote = expression_integer != to;
                    if promote && !integer_widens(to, expression_integer) {
                        return None;
                    }
                    let input_reg = self.expr(input)?;
                    if self.kinds[input_reg.index()] != from_kind {
                        return None;
                    }
                    let cast_dst = if promote {
                        self.reg(target_kind)?
                    } else {
                        dst
                    };
                    self.emit(Op::CastInteger {
                        dst: cast_dst,
                        input: input_reg,
                    })?;
                    if promote {
                        self.emit(Op::CastInteger { dst, input: cast_dst })?;
                    }
                    return Some(dst);
                }
                Inputs::BooleanToInteger(input) => {
                    let to = op.integer?;
                    let contextual = kind.integer()?;
                    let promote = to != contextual;
                    if (promote && (!self.wbc_annotations || !integer_widens(to, contextual)))
                        || Integer::of(ty) != Some(contextual)
                        || project.types.get(input.id as usize) != Some(&crate::Type::Bool)
                    {
                        return None;
                    }
                    let input = self.expr(input)?;
                    if self.kinds[input.index()] != Kind::Bool {
                        return None;
                    }
                    // Evaluate the checked operand once. Both outgoing paths
                    // define the same exact-width result, one as 0 and one as 1.
                    let result = if promote { self.reg(Kind::Integer(to))? } else { dst };
                    self.emit(Op::Const(result, 0))?;
                    let when_false = self.emit(Op::If {
                        input,
                        equals: false,
                        target: usize::MAX,
                    })?;
                    self.emit(Op::Const(result, 1))?;
                    self.patch(when_false);
                    if promote {
                        self.emit(Op::CastInteger { dst, input: result })?;
                    }
                    return Some(dst);
                }
                Inputs::IntegerToBoolean(from, input) => {
                    if kind != Kind::Bool
                        || Integer::of(project.types.get(input.id as usize)?) != Some(from)
                    {
                        return None;
                    }
                    let input = self.expr(input)?;
                    let source = Kind::Integer(from);
                    if self.kinds[input.index()] != source {
                        return None;
                    }
                    // Existing integer lanes already carry canonical source bits.
                    // An exact typed zero compare neither narrows the lane nor erases it.
                    let zero = self.reg(source)?;
                    self.emit(Op::Const(zero, 0))?;
                    Op::Binary {
                        dst,
                        operator: BinOp::Ne,
                        left: input,
                        right: zero,
                        width: None,
                        span: expr.span,
                    }
                }
                Inputs::Unary(UnOp::Neg, input)
                    if kind.integer().is_some() && kind != Kind::SIGNED64 =>
                {
                    let lane = kind.integer()?;
                    if op.integer.is_some_and(|width| width != lane) {
                        return None;
                    }
                    let right = self.expr(input)?;
                    let right = if op.integer.is_none() {
                        self.coerce_literal(input, right, kind)?
                    } else if self.kinds[right.index()] == kind {
                        right
                    } else {
                        return None;
                    };
                    if self.kinds[right.index()] != kind {
                        return None;
                    }
                    // The operand has already executed once. Reuse checked
                    // fixed-width subtraction from a zero in the same lane.
                    let left = self.reg(kind)?;
                    self.emit(Op::Const(left, 0))?;
                    Op::Binary {
                        dst,
                        operator: BinOp::Sub,
                        left,
                        right,
                        width: Some(lane),
                        span: expr.span,
                    }
                }
                Inputs::Unary(UnOp::Neg, input)
                    if self.wbc_annotations
                        && kind == Kind::Float(crate::types::FloatTy::F32)
                        && matches!(project.types.get(input.id as usize), Some(Type::LitFloat(_)))
                        && matches!(&input.kind, ExprKind::Float(_)) =>
                {
                    // A comparison can contextualize the outer negative
                    // literal to binary32 after its untyped child was checked.
                    // Round the pure literal in the same exact lane as a
                    // positive literal and flip its sign bit (including -0).
                    // Never narrow an evaluated floating expression.
                    let ExprKind::Float(literal) = &input.kind else { return None; };
                    Op::Const(dst, i64::from((literal.widened_binary32() as f32).to_bits() ^ 0x8000_0000))
                }
                Inputs::Unary(operator, input) => Op::Unary {
                    dst,
                    operator,
                    input: self.expr(input)?,
                },
                Inputs::Binary(operator, left, right) => {
                    if matches!(operator, BinOp::Eq | BinOp::Ne) {
                        if let Some(Type::PayloadEnum(key)) = project.types.get(left.id as usize) {
                            if project.types.get(right.id as usize) != Some(&Type::PayloadEnum(key.clone())) { return None; }
                            let left_reg = self.expr(left)?;
                            let right_reg = self.expr(right)?;
                            self.emit_payload_enum_equality(dst, left_reg, right_reg, key, operator == BinOp::Ne, expr.span)?;
                            return Some(dst);
                        }
                    }
                    if matches!(operator, BinOp::Eq | BinOp::Ne)
                        && matches!(
                            project.types.get(left.id as usize),
                            Some(Type::Int32x4 | Type::Float32x4)
                        )
                    {
                        let left_reg = self.expr(left)?;
                        let right_reg = self.expr(right)?;
                        if self.kinds[left_reg.index()] != Kind::Ref
                            || self.kinds[right_reg.index()] != Kind::Ref
                        {
                            return None;
                        }
                        let equal = self.reg(Kind::Bool)?;
                        self.emit(Op::Builtin {
                            dst: equal,
                            builtin: BUILTIN_SIMD_EQUALS,
                            args: vec![left_reg, right_reg].into_boxed_slice(),
                            span: expr.span,
                        })?;
                        if operator == BinOp::Ne {
                            self.emit(Op::Unary {
                                dst,
                                operator: UnOp::Not,
                                input: equal,
                            })?;
                        } else {
                            self.emit(Op::Copy(dst, equal))?;
                        }
                        return Some(dst);
                    }
                    if matches!(operator, BinOp::Eq | BinOp::Ne)
                        && matches!(project.types.get(left.id as usize), Some(Type::Str))
                    {
                        let left_reg = self.expr(left)?;
                        let right_reg = self.expr(right)?;
                        self.emit_equality(
                            dst,
                            left_reg,
                            right_reg,
                            operator == BinOp::Ne,
                            expr.span,
                        )?;
                        return Some(dst);
                    }
                    if matches!(operator, BinOp::Eq | BinOp::Ne) {
                        if let Some(Type::InlineSum(layout)) =
                            project.types.get(left.id as usize).cloned()
                        {
                            let left_reg = self.expr(left)?;
                            let right_reg = self.expr(right)?;
                            if self.kinds[left_reg.index()] != Kind::InlineSum
                                || self.kinds[right_reg.index()] != Kind::InlineSum
                            {
                                return None;
                            }
                            let equal = self.reg(Kind::Bool)?;
                            self.emit(Op::InlineSumEquals {
                                dst: equal,
                                left: left_reg,
                                right: right_reg,
                                layout,
                                span: expr.span,
                            })?;
                            if operator == BinOp::Ne {
                                self.emit(Op::Unary {
                                    dst,
                                    operator: UnOp::Not,
                                    input: equal,
                                })?;
                            } else {
                                self.emit(Op::Copy(dst, equal))?;
                            }
                            return Some(dst);
                        }
                    }
                    if operator == BinOp::Add
                        && matches!(project.types.get(left.id as usize), Some(Type::Str))
                    {
                        let left_reg = self.expr(left)?;
                        let right_reg = self.expr(right)?;
                        if !kind_same(self.kinds[left_reg.index()], Kind::Str)
                            || !kind_same(self.kinds[right_reg.index()], Kind::Str)
                        {
                            return None;
                        }
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            BUILTIN_STRING_CONCAT,
                            vec![left_reg, right_reg],
                            Kind::Str,
                            expr.span,
                        );
                    }
                    let mut left = self.expr(left)?;
                    let mut right = self.expr(right)?;
                    let mut width = op.integer;
                    // The checked arithmetic lane is the operation, not the
                    // contextual result. Compute in that lane before a
                    // same-sign extension; never reinterpret signedness or
                    // narrow a wider dynamic operand to make it fit.
                    if self.wbc_annotations && matches!(operator, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod) {
                        if let Some(lane) = width {
                            let operand = Kind::Integer(lane);
                            if !integer_widens(lane, kind.integer()?) {
                                return None;
                            }
                            left = self.coerce_global_widen(left, operand)?;
                            right = self.coerce_global_widen(right, operand)?;
                            let result = if operand == kind { dst } else { self.reg(operand)? };
                            self.emit(Op::Binary { dst: result, operator, left, right, width: Some(lane), span: expr.span })?;
                            if result != dst {
                                self.emit(Op::CastInteger { dst, input: result })?;
                            }
                            return Some(dst);
                        }
                    }
                    if self.wbc_annotations {
                        let narrow = Kind::Float(crate::types::FloatTy::F32);
                        let wide = Kind::Float(crate::types::FloatTy::F64);
                        let lk = self.kinds[left.index()];
                        let rk = self.kinds[right.index()];
                        if lk == Kind::Str && rk == Kind::Str
                            && matches!(operator, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
                        {
                            let int = Kind::Integer(Integer::Signed(IntTy::I32));
                            let cmp = self.reg(int)?;
                            self.emit(Op::Builtin {
                                dst: cmp, builtin: BUILTIN_STRING_COMPARE,
                                args: vec![left, right].into_boxed_slice(), span: expr.span,
                            })?;
                            let zero = self.reg(int)?;
                            self.emit(Op::Const(zero, 0))?;
                            self.emit(Op::Binary {
                                dst, operator, left: cmp, right: zero, width: None, span: expr.span,
                            })?;
                            return Some(dst);
                        }
                        if operator == BinOp::Mod && kind == narrow && lk == narrow && rk == narrow {
                            // The remainder of two finite binary32 operands is exact
                            // in binary64. Convert it back before any subsequent use.
                            let first = self.coerce_kind(left, wide)?;
                            let second = self.coerce_kind(right, wide)?;
                            let rem = self.reg(wide)?;
                            self.emit(Op::Binary {
                                dst: rem, operator, left: first, right: second, width: None, span: expr.span,
                            })?;
                            return self.emit_builtin_result(
                                dst, narrow, BUILTIN_F32_FROM_F64, vec![rem], narrow, expr.span,
                            );
                        }
                        if (lk == narrow && rk == wide) || (lk == wide && rk == narrow) {
                            left = self.coerce_kind(left, wide)?;
                            right = self.coerce_kind(right, wide)?;
                        }
                    }
                    // `int` 的默认宽度为 i64；i32 方法结果参与 int 运算时按值拓宽。
                    if kind == Kind::SIGNED64 {
                        let lk = self.kinds[left.index()];
                        let rk = self.kinds[right.index()];
                        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
                        let i64k = Kind::SIGNED64;
                        if lk == i32k && (rk == i32k || rk == i64k) {
                            left = self.coerce_kind(left, i64k)?;
                        }
                        if rk == i32k && (lk == i32k || lk == i64k) {
                            right = self.coerce_kind(right, i64k)?;
                        }
                        if self.kinds[left.index()] == i64k
                            && self.kinds[right.index()] == i64k
                        {
                            width = Some(Integer::Signed(IntTy::I64));
                        }
                    }
                    Op::Binary {
                        dst,
                        operator,
                        left,
                        right,
                        width,
                        span: expr.span,
                    }
                }
                Inputs::StopOn(equals, left, right) => {
                    // The left value is consumed by Copy+If, and the right
                    // value by Copy, before their join. Keep the result in
                    // the enclosing frame. Only plain scalar temporaries
                    // of an owner-free operand may become free early.
                    // Reference/string/payload/owner cleanup stays exactly
                    // at the original statement boundary.
                    let recycle = self.wbc_annotations && self.spills.is_none()
                        && kind == Kind::Bool && !self.frames.is_empty();
                    let owners = self.owner_expressions;
                    if recycle { self.frames.push(Vec::new()); }
                    let left = self.expr(left)?;
                    self.emit(Op::Copy(dst, left))?;
                    let skip = self.emit(Op::If {
                        input: left,
                        equals,
                        target: usize::MAX,
                    })?;
                    if recycle { self.end_stop_on_operand(owners)?; }
                    let owners = self.owner_expressions;
                    if recycle { self.frames.push(Vec::new()); }
                    let right = self.expr(right)?;
                    self.emit(Op::Copy(dst, right))?;
                    if recycle { self.end_stop_on_operand(owners)?; }
                    self.patch(skip);
                    return Some(dst);
                }
                _ => return None,
            },
            Res::UserMethod { key, .. } => {
                let (base, args_expr) = call_receiver_and_args(expr)?;
                let target = project.functions.get(key)?;
                if target.params.len() + 1 != args_expr.len() + 1
                    || !kind_same(kind, Kind::of(&target.ret)?)
                {
                    return None;
                }
                let receiver = self.expr(base)?;
                if self.kinds[receiver.index()] != Kind::Ref {
                    return None;
                }
                let mut args = Vec::with_capacity(1 + args_expr.len());
                args.push(receiver);
                for arg in args_expr {
                    args.push(self.expr(arg)?);
                }
                Op::CallMethod {
                    dst,
                    key: key.clone().into_boxed_str(),
                    args: args.into_boxed_slice(),
                    span: expr.span,
                }
            }
            Res::InterfaceMethod { interface, method } => {
                let (base, args_expr) = call_receiver_and_args(expr)?;
                let iface = project.interfaces.get(interface)?;
                let target = iface.method(method)?;
                if target.params.len() != args_expr.len()
                    || !kind_same(kind, Kind::of(&target.ret)?)
                {
                    return None;
                }
                let key = format!("{interface}::{method}");
                let receiver = self.expr(base)?;
                if self.kinds[receiver.index()] != Kind::Ref {
                    return None;
                }
                let mut args = Vec::with_capacity(1 + args_expr.len());
                args.push(receiver);
                for arg in args_expr {
                    args.push(self.expr(arg)?);
                }
                Op::CallInterface {
                    dst,
                    key: key.into_boxed_str(),
                    args: args.into_boxed_slice(),
                    span: expr.span,
                }
            }
            Res::Builtin { name } => {
                let i32_kind = Kind::Integer(Integer::Signed(IntTy::I32));
                let i64_kind = Kind::SIGNED64;
                if matches!(
                    name.as_str(),
                    "Result.IsOk" | "Result.IsErr" | "Result.UnwrapOr" | "Result.ErrorOr"
                    | "Result.ToOption"
                    | "Option.IsSome" | "Option.IsNone" | "Option.UnwrapOr"
                ) {
                    let option = name.starts_with("Option.");
                    let ExprKind::Call { args, .. } = &expr.kind else {
                        return None;
                    };
                    let matches_family = |layout: InlineSum| if option {
                        matches!(layout, InlineSum::Option(_))
                    } else {
                        matches!(layout, InlineSum::Result(..))
                    };
                    if matches!(name.as_str(), "Result.IsOk" | "Result.IsErr" | "Option.IsSome" | "Option.IsNone") {
                        let [receiver] = args.as_slice() else {
                            return None;
                        };
                        let Some(Type::InlineSum(layout)) =
                            project.types.get(receiver.id as usize).cloned()
                        else {
                            return None;
                        };
                        if !matches_family(layout) {
                            return None;
                        }
                        let subject = self.expr(receiver)?;
                        if self.kinds[subject.index()] != Kind::InlineSum {
                            return None;
                        }
                        let test = self.reg(Kind::Bool)?;
                        let variant = if option {
                            if name == "Option.IsSome" {
                                InlineVariant::Some
                            } else {
                                InlineVariant::None
                            }
                        } else if name == "Result.IsOk" {
                            InlineVariant::Ok
                        } else {
                            InlineVariant::Err
                        };
                        self.emit(Op::InlineSumVariant {
                            dst: test,
                            input: subject,
                            variant,
                            layout,
                            span: expr.span,
                        })?;
                        if kind != Kind::Bool {
                            return None;
                        }
                        self.emit(Op::Copy(dst, test))?;
                        return Some(dst);
                    }
                    if name == "Result.ToOption" {
                        let [receiver] = args.as_slice() else {
                            return None;
                        };
                        let Some(Type::InlineSum(input @ InlineSum::Result(okp, _))) =
                            project.types.get(receiver.id as usize).cloned()
                        else {
                            return None;
                        };
                        if kind != Kind::InlineSum {
                            return None;
                        };
                        let output = InlineSum::Option(okp);
                        let subject = self.expr(receiver)?;
                        if self.kinds[subject.index()] != Kind::InlineSum {
                            return None;
                        }
                        let test = self.reg(Kind::Bool)?;
                        self.emit(Op::InlineSumVariant {
                            dst: test,
                            input: subject,
                            variant: InlineVariant::Ok,
                            layout: input,
                            span: expr.span,
                        })?;
                        let err_jump = self.emit(Op::If {
                            input: test,
                            equals: false,
                            target: usize::MAX,
                        })?;
                        let payload =
                            self.inline_extract(subject, input, InlineVariant::Ok, expr.span)?;
                        let expected = Kind::of(&output.payload(InlineVariant::Some)?.ty())?;
                        let payload = self.coerce_kind(payload, expected)?;
                        let packed = self.reg(Kind::InlineSum)?;
                        self.emit(Op::InlineSumPack {
                            dst: packed,
                            variant: InlineVariant::Some,
                            layout: output,
                            input: Some(payload),
                            span: expr.span,
                        })?;
                        let packed = self.coerce_kind(packed, Kind::InlineSum)?;
                        self.emit(Op::Copy(dst, packed))?;
                        let join = self.emit(Op::Jump(usize::MAX))?;
                        self.patch(err_jump);
                        let none = self.reg(Kind::InlineSum)?;
                        self.emit(Op::InlineSumPack {
                            dst: none,
                            variant: InlineVariant::None,
                            layout: output,
                            input: None,
                            span: expr.span,
                        })?;
                        let none = self.coerce_kind(none, Kind::InlineSum)?;
                        self.emit(Op::Copy(dst, none))?;
                        self.patch(join);
                        return Some(dst);
                    }
                    let [receiver, fallback] = args.as_slice() else {
                        return None;
                    };
                    let Some(Type::InlineSum(layout)) =
                        project.types.get(receiver.id as usize).cloned()
                    else {
                        return None;
                    };
                    if !matches_family(layout) {
                        return None;
                    }
                    let variant = match name.as_str() {
                        "Result.UnwrapOr" | "Option.UnwrapOr" => {
                            if option { InlineVariant::Some } else { InlineVariant::Ok }
                        }
                        _ => InlineVariant::Err,
                    };
                    let payload_ty = layout.payload(variant)?.ty();
                    let payload_kind = Kind::of(&payload_ty)?;
                    let subject = self.expr(receiver)?;
                    if self.kinds[subject.index()] != Kind::InlineSum {
                        return None;
                    }
                    // Wang call arguments evaluate eagerly left-to-right.
                    // Evaluate the fallback before branching so WBC matches
                    // the AST interpreter and native AOT side effects.
                    let fallback_reg = self.expr(fallback)?;
                    let fallback_reg = self.coerce_literal(fallback, fallback_reg, kind)?;
                    let test = self.reg(Kind::Bool)?;
                    self.emit(Op::InlineSumVariant {
                        dst: test,
                        input: subject,
                        variant,
                        layout,
                        span: expr.span,
                    })?;
                    let fallback_jump = self.emit(Op::If {
                        input: test,
                        equals: false,
                        target: usize::MAX,
                    })?;
                    let payload = self.reg(payload_kind)?;
                    self.emit(Op::InlineSumPayload {
                        dst: payload,
                        input: subject,
                        variant,
                        layout,
                        span: expr.span,
                    })?;
                    let payload = self.coerce_kind(payload, kind)?;
                    self.emit(Op::Copy(dst, payload))?;
                    let join = self.emit(Op::Jump(usize::MAX))?;
                    self.patch(fallback_jump);
                    self.emit(Op::Copy(dst, fallback_reg))?;
                    self.patch(join);
                    return Some(dst);
                }
                if name == "ToString" {
                    let ExprKind::Call { args, .. } = &expr.kind else {
                        return None;
                    };
                    if args.len() != 1 {
                        return None;
                    }
                    let value = self.expr(&args[0])?;
                    let rendered = self.render_to_string(value, expr.span)?;
                    if Kind::Str != kind {
                        return None;
                    }
                    self.emit(Op::Copy(dst, rendered))?;
                    return Some(dst);
                }
                if name == "Len" {
                    let ExprKind::Call { args, .. } = &expr.kind else {
                        return None;
                    };
                    let [arg] = args.as_slice() else {
                        return None;
                    };
                    let arg_ty = project.types.get(arg.id as usize)?;
                    let builtin = match arg_ty {
                        ty if self.wbc_annotations&&task_list_type(ty)=>crate::hybrid::bytecode::BUILTIN_TASK_LIST_LEN,
                        Type::Str => BUILTIN_STRING_LEN,
                        Type::Json => BUILTIN_JSON_LEN,
                        Type::Bytes => BUILTIN_BYTES_LEN,
                        Type::MemView => BUILTIN_MEMVIEW_LEN,
                        Type::Array(_)
                        | Type::List(_)
                        | Type::ReadOnlyList(_)
                        | Type::Map(_, _)
                        | Type::ReadOnlyMap(_, _)
                        | Type::Set(_)
                        | Type::ReadOnlySet(_)
                        | Type::Queue(_) => BUILTIN_COLLECTION_LEN,
                        _ => return None,
                    };
                    let value = self.expr(arg)?;
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![value],
                        i32_kind,
                        expr.span,
                    );
                }
                let call_args = match &expr.kind {
                    ExprKind::Call { args, .. } => args.as_slice(),
                    _ => return None,
                };
                if name.starts_with("Json.Order.") {
                    let builtin = match name.as_str() {
                        "Json.Order.New" if call_args.is_empty() => {
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_NEW, Vec::new(), Kind::Ref, expr.span,
                            );
                        }
                        "Json.Order.Parse" if call_args.len() == 1 => {
                            let text = self.expr(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_PARSE, vec![text], Kind::Ref, expr.span,
                            );
                        }
                        "Json.Order.Set" if call_args.len() == 3 => {
                            let object = self.expr(&call_args[0])?;
                            let key = self.expr(&call_args[1])?;
                            let value = self.lower_erased_value(&call_args[2])?;
                            let builtin = if self.kinds[value.index()] == Kind::Bool {
                                BUILTIN_JSON_ORDER_SET_BOOL
                            } else {
                                BUILTIN_JSON_ORDER_SET
                            };
                            return self.emit_builtin_result(
                                dst,
                                kind,
                                builtin,
                                vec![object, key, value],
                                i64_kind,
                                expr.span,
                            );
                        }
                        "Json.Order.Get" if call_args.len() == 2 => {
                            let object = self.expr(&call_args[0])?;
                            let key = self.expr(&call_args[1])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_GET, vec![object, key], Kind::Ref, expr.span,
                            );
                        }
                        "Json.Order.Has" if call_args.len() == 2 => {
                            let object = self.expr(&call_args[0])?;
                            let key = self.expr(&call_args[1])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_HAS, vec![object, key], Kind::Bool, expr.span,
                            );
                        }
                        "Json.Order.Keys" if call_args.len() == 1 => {
                            let object = self.expr(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_KEYS, vec![object], Kind::Ref, expr.span,
                            );
                        }
                        "Json.Order.Remove" if call_args.len() == 2 => {
                            let object = self.expr(&call_args[0])?;
                            let key = self.expr(&call_args[1])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_REMOVE, vec![object, key], i64_kind, expr.span,
                            );
                        }
                        "Json.Order.Stringify" if call_args.len() == 1 => {
                            let value = self.lower_erased_value(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_STRINGIFY, vec![value], Kind::Str, expr.span,
                            );
                        }
                        "Json.Order.AsI64" if call_args.len() == 1 => {
                            let value = self.lower_erased_value(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_AS_I64, vec![value], i64_kind, expr.span,
                            );
                        }
                        "Json.Order.AsF64" if call_args.len() == 1 => {
                            let value = self.lower_erased_value(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst,
                                kind,
                                BUILTIN_JSON_ORDER_AS_F64,
                                vec![value],
                                Kind::Float(crate::types::FloatTy::F64),
                                expr.span,
                            );
                        }
                        "Json.Order.AsBool" if call_args.len() == 1 => {
                            let value = self.lower_erased_value(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_AS_BOOL, vec![value], Kind::Bool, expr.span,
                            );
                        }
                        "Json.Order.AsString" if call_args.len() == 1 => {
                            let value = self.lower_erased_value(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_JSON_ORDER_AS_STRING, vec![value], Kind::Str, expr.span,
                            );
                        }
                        _ => return None,
                    };
                }
                if matches!(name.as_str(), "Mock.Set" | "Mock.Get" | "Mock.GetI64" | "Mock.GetBool" | "Mock.Has" | "Mock.Clear") {
                    let mut inputs = Vec::with_capacity(call_args.len());
                    for arg in call_args {
                        inputs.push(self.lower_erased_value(arg)?);
                    }
                    // The checked logical Bool register uses an I64 physical
                    // carrier in WBC. Preserve its identity in the mock
                    // registry instead of turning false into integer zero.
                    let operation = if name == "Mock.Set" && inputs.len() == 2
                        && self.kinds[inputs[1].index()] == Kind::Bool {
                        "Mock.SetBool"
                    } else { name.as_str() };
                    let op = self.reg(Kind::Str)?;
                    self.emit(Op::StrConst(op, operation.to_owned().into_boxed_str()))?;
                    let builtin = if matches!(kind, Kind::Bool | Kind::Integer(_)) {
                        BUILTIN_MOCK_I64
                    } else {
                        BUILTIN_MOCK_REF
                    };
                    let dst = self.reg(kind)?;
                    let mut regs = Vec::with_capacity(inputs.len() + 1);
                    regs.push(op);
                    regs.extend(inputs);
                    self.emit(Op::Builtin {
                        dst,
                        builtin,
                        args: regs.into_boxed_slice(),
                        span: expr.span,
                    })?;
                    return Some(dst);
                }
                if matches!(name.as_str(), "Rc.New" | "Arc.New" | "Weak.New" | "Arena.Begin") {
                    return self.ownership_call(name, call_args, kind, expr.span);
                }
                if matches!(name.as_str(),"Sys.FsOpenNewByteWriter"|"Sys.FsOpenCooperatingByteWriter"|"Sys.FsAppendByteWriter"|"Sys.FsCommitByteWriter"|"Sys.FsAbortByteWriter"){
                    let i64ty=crate::types::Type::Int(crate::types::IntTy::I64);
                    let (builtin,expected,ret,payload)=match name.as_str(){
                        "Sys.FsOpenNewByteWriter"=>(BUILTIN_FS_OPEN_NEW_BYTE_WRITER,vec![crate::types::Type::Str,i64ty],Kind::InlineSum,Some(SumPayload::Signed(SumWidth::W64))),
                        "Sys.FsOpenCooperatingByteWriter"=>(BUILTIN_FS_OPEN_COOPERATING_BYTE_WRITER,vec![crate::types::Type::Str,i64ty],Kind::InlineSum,Some(SumPayload::Signed(SumWidth::W64))),
                        "Sys.FsAppendByteWriter"=>(BUILTIN_FS_APPEND_BYTE_WRITER,vec![i64ty.clone(),i64ty,crate::types::Type::Bytes],Kind::InlineSum,Some(SumPayload::Signed(SumWidth::W64))),
                        "Sys.FsAbortByteWriter"=>(BUILTIN_FS_ABORT_BYTE_WRITER,vec![i64ty],Kind::InlineSum,Some(SumPayload::Bool)),
                        _=>(BUILTIN_FS_COMMIT_BYTE_WRITER,vec![i64ty],Kind::Ref,None),
                    };
                    if kind!=ret||call_args.len()!=expected.len()||call_args.iter().zip(expected).any(|(arg,ty)|self.project.types.get(arg.id as usize)!=Some(&ty)){return None;}
                    if let Some(payload)=payload{if self.project.types.get(expr.id as usize)?.inline_sum()!=Some(InlineSum::Result(payload,SumPayload::OwnedStr)){return None;}}
                    let mut regs=Vec::with_capacity(call_args.len());for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,builtin,regs,ret,expr.span);
                }
                if name == "Sys.FsWriteByteBufNewAtomic" {
                    if kind != Kind::Ref || call_args.len() != 2
                        || self.project.types.get(call_args[0].id as usize) != Some(&crate::types::Type::Str)
                        || self.project.types.get(call_args[1].id as usize) != Some(&crate::types::Type::Bytes)
                    { return None; }
                    let path = self.expr(&call_args[0])?;
                    let data = self.expr(&call_args[1])?;
                    return self.emit_builtin_result(dst, kind, BUILTIN_FS_WRITE_BYTE_BUF_NEW_ATOMIC, vec![path, data], Kind::Ref, expr.span);
                }
                // A raw range returns a checked dual-owned sum. Never lower it
                // through the generic operation-string/ref result bridge.
                if matches!(name.as_str(), "Sys.FsOpenByteReader" | "Sys.FsByteReaderSize" | "Sys.FsReadByteReaderRange" | "Sys.FsCloseByteReader" | "Sys.FsByteReaderValidatePrivate" | "Sys.FsReadPrivateByteReader" | "Sys.FsReadPrivateSessionToken") {
                    let (op, arity, payload) = match name.as_str() {
                        "Sys.FsReadPrivateSessionToken" => (BUILTIN_FS_READ_PRIVATE_SESSION_TOKEN, 0, SumPayload::OwnedBytes),
                        "Sys.FsOpenByteReader" => (BUILTIN_FS_OPEN_BYTE_READER, 1, SumPayload::Signed(SumWidth::W64)),
                        "Sys.FsByteReaderSize" => (BUILTIN_FS_BYTE_READER_SIZE, 1, SumPayload::Signed(SumWidth::W64)),
                        "Sys.FsReadByteReaderRange" => (BUILTIN_FS_READ_BYTE_READER_RANGE, 3, SumPayload::OwnedBytes),
                        "Sys.FsByteReaderValidatePrivate" => (BUILTIN_FS_BYTE_READER_VALIDATE_PRIVATE, 1, SumPayload::Bool),
                        "Sys.FsReadPrivateByteReader" => (BUILTIN_FS_READ_PRIVATE_BYTE_READER, 2, SumPayload::OwnedBytes),
                        _ => (BUILTIN_FS_CLOSE_BYTE_READER, 1, SumPayload::Bool),
                    };
                    let layout = InlineSum::Result(payload,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum||call_args.len()!=arity||self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout){return None;}
                    if let Some(Expr{kind:ExprKind::Ident(local),..})=call_args.first(){
                        if let Some(lease)=self.local(local).filter(|reg|self.using_scopes.iter().flatten().any(|r|r==reg)){
                            let borrow=match name.as_str(){
                                "Sys.FsByteReaderSize"=>BUILTIN_USING_READER_SIZE,
                                "Sys.FsReadByteReaderRange"=>BUILTIN_USING_READER_RANGE,
                                _=>return None,
                            };
                            let mut regs=vec![lease];
                            for arg in &call_args[1..]{regs.push(self.expr(arg)?);}
                            return self.emit_builtin_result(dst,kind,borrow,regs,Kind::InlineSum,expr.span);
                        }
                    }
                    let mut regs=Vec::with_capacity(arity);
                    for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,op,regs,Kind::InlineSum,expr.span);
                }
                if name=="Sys.MsiAuthoringDatabase" {
                    let layout=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum||call_args.len()!=2||self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout)||self.project.types.get(call_args[0].id as usize)!=Some(&crate::types::Type::Bytes)||self.project.types.get(call_args[1].id as usize)!=Some(&crate::types::Type::Str){return None;}
                    let values=vec![self.expr(&call_args[0])?,self.expr(&call_args[1])?];
                    return self.emit_builtin_result(dst,kind,BUILTIN_MSI_AUTHORING_DATABASE,values,Kind::InlineSum,expr.span);
                }
                if matches!(name.as_str(),"Sys.FontFaceBegin" | "Sys.FontFaceAppend" | "Sys.FontFaceFinish" | "Sys.FontFaceAbort" | "Sys.FontFaceClose" | "Sys.FontFaceInfo" | "Sys.FontFaceShape" | "Sys.FontFaceRaster" | "Sys.FontFaceOutline" | "Sys.FontFaceRasterRegion" | "Sys.FontFaceShapeAtSize") {
                    let (id,arity,payload)=match name.as_str(){
                        "Sys.FontFaceBegin"=>(BUILTIN_FONT_FACE_BEGIN,3,SumPayload::Signed(SumWidth::W64)),
                        "Sys.FontFaceAppend"=>(BUILTIN_FONT_FACE_APPEND,3,SumPayload::Bool),
                        "Sys.FontFaceFinish"=>(BUILTIN_FONT_FACE_FINISH,1,SumPayload::Signed(SumWidth::W64)),
                        "Sys.FontFaceAbort"=>(BUILTIN_FONT_FACE_ABORT,1,SumPayload::Bool),
                        "Sys.FontFaceClose"=>(BUILTIN_FONT_FACE_CLOSE,1,SumPayload::Bool),
                        "Sys.FontFaceInfo"=>(BUILTIN_FONT_FACE_INFO,1,SumPayload::OwnedBytes),
                        "Sys.FontFaceShape"=>(BUILTIN_FONT_FACE_SHAPE,8,SumPayload::OwnedBytes),
                        "Sys.FontFaceShapeAtSize"=>(BUILTIN_FONT_FACE_SHAPE_AT_SIZE,8,SumPayload::OwnedBytes),
                        "Sys.FontFaceRaster"=>(BUILTIN_FONT_FACE_RASTER,6,SumPayload::OwnedBytes),
                        "Sys.FontFaceOutline"=>(BUILTIN_FONT_FACE_OUTLINE,2,SumPayload::OwnedBytes),
                        "Sys.FontFaceRasterRegion"=>(BUILTIN_FONT_FACE_RASTER_REGION,10,SumPayload::OwnedBytes),
                        _=>unreachable!(),
                    };
                    let layout=InlineSum::Result(payload,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum||call_args.len()!=arity||self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout){return None;}
                    let mut regs=Vec::with_capacity(arity);for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,id,regs,Kind::InlineSum,expr.span);
                }
                if matches!(name.as_str(),"Sys.GuiSurfaceOpen"|"Sys.GuiSubmitFrame"|"Sys.GuiReadback"|"Sys.GuiSurfaceClose"|"Sys.GuiTextureUpload"|"Sys.GuiTextureClose") {
                    let (id,arity,payload)=match name.as_str(){
                        "Sys.GuiSurfaceOpen"=>(BUILTIN_GUI_SURFACE_OPEN,4,SumPayload::Signed(SumWidth::W64)),
                        "Sys.GuiSubmitFrame"=>(BUILTIN_GUI_SUBMIT_FRAME,2,SumPayload::Bool),
                        "Sys.GuiReadback"=>(BUILTIN_GUI_READBACK,2,SumPayload::OwnedBytes),
                        "Sys.GuiTextureUpload"=>(BUILTIN_GUI_TEXTURE_UPLOAD,4,SumPayload::Signed(SumWidth::W64)),
                        "Sys.GuiTextureClose"=>(BUILTIN_GUI_TEXTURE_CLOSE,2,SumPayload::Bool),
                        _=>(BUILTIN_GUI_SURFACE_CLOSE,1,SumPayload::Bool),
                    };
                    let layout=InlineSum::Result(payload,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum||call_args.len()!=arity||self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout){return None;}
                    let mut regs=Vec::with_capacity(arity);for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,id,regs,Kind::InlineSum,expr.span);
                }
                if matches!(name.as_str(),"Sys.GuiCpuWindowOpen"|"Sys.GuiWindowResize"|"Sys.GuiWindowSetIcon"|"Sys.GuiWindowAppDirectory"|"Sys.GuiWindowInfo"|"Sys.GuiWindowPoll"|"Sys.GuiWindowClose"|"Sys.GuiCpuWindowBegin"|"Sys.GuiCpuWindowWriteTile"|"Sys.GuiCpuWindowCommit"|"Sys.GuiCpuWindowCancel"|"Sys.GuiCpuWindowReadbackTile") {
                    let (id,arity,payload)=match name.as_str(){
                        "Sys.GuiCpuWindowOpen"=>(BUILTIN_GUI_CPU_WINDOW_OPEN,4,SumPayload::Signed(SumWidth::W64)),
                        "Sys.GuiWindowResize"=>(BUILTIN_GUI_WINDOW_RESIZE,3,SumPayload::Bool),
                        "Sys.GuiWindowSetIcon"=>(BUILTIN_GUI_WINDOW_SET_ICON,2,SumPayload::Bool),
                        "Sys.GuiWindowAppDirectory"=>(BUILTIN_GUI_WINDOW_APP_DIRECTORY,1,SumPayload::OwnedBytes),
                        "Sys.GuiWindowInfo"=>(BUILTIN_GUI_WINDOW_INFO,1,SumPayload::OwnedBytes),
                        "Sys.GuiWindowPoll"=>(BUILTIN_GUI_WINDOW_POLL,3,SumPayload::OwnedBytes),
                        "Sys.GuiWindowClose"=>(BUILTIN_GUI_WINDOW_CLOSE,1,SumPayload::Bool),
                        "Sys.GuiCpuWindowBegin"=>(BUILTIN_GUI_CPU_WINDOW_BEGIN,2,SumPayload::Bool),
                        "Sys.GuiCpuWindowWriteTile"=>(BUILTIN_GUI_CPU_WINDOW_WRITE_TILE,5,SumPayload::Bool),
                        "Sys.GuiCpuWindowCommit"=>(BUILTIN_GUI_CPU_WINDOW_COMMIT,3,SumPayload::Bool),
                        "Sys.GuiCpuWindowCancel"=>(BUILTIN_GUI_CPU_WINDOW_CANCEL,3,SumPayload::Bool),
                        _=>(BUILTIN_GUI_CPU_WINDOW_READBACK_TILE,4,SumPayload::OwnedBytes),
                    };
                    let layout=InlineSum::Result(payload,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum||call_args.len()!=arity||self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout){return None;}
                    let mut regs=Vec::with_capacity(arity);for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,id,regs,Kind::InlineSum,expr.span);
                }
                if matches!(name.as_str(),"Crypto.Sha256Begin"|"Crypto.Sha256Append"|"Crypto.Sha256Finish"|"Crypto.Sha256Abort"){
                    let i64ty=crate::types::Type::Int(crate::types::IntTy::I64);
                    let (id,expected,payload)=match name.as_str(){
                        "Crypto.Sha256Begin"=>(BUILTIN_CRYPTO_SHA256_BEGIN,vec![i64ty],SumPayload::Signed(SumWidth::W64)),
                        "Crypto.Sha256Append"=>(BUILTIN_CRYPTO_SHA256_APPEND,vec![i64ty.clone(),i64ty,crate::types::Type::Bytes],SumPayload::Signed(SumWidth::W64)),
                        "Crypto.Sha256Finish"=>(BUILTIN_CRYPTO_SHA256_FINISH,vec![i64ty],SumPayload::OwnedStr),
                        _=>(BUILTIN_CRYPTO_SHA256_ABORT,vec![i64ty],SumPayload::Bool)
                    };
                    if kind!=Kind::InlineSum||call_args.len()!=expected.len()||call_args.iter().zip(expected).any(|(arg,ty)|self.project.types.get(arg.id as usize)!=Some(&ty))||self.project.types.get(expr.id as usize)?.inline_sum()!=Some(InlineSum::Result(payload,SumPayload::OwnedStr)){return None;}
                    let mut regs=Vec::with_capacity(call_args.len());for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,id,regs,Kind::InlineSum,expr.span);
                }
                if name=="Crypto.VerifyEd25519" {
                    let layout=InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum || call_args.len()!=3
                        || self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout)
                        || call_args.iter().any(|a|self.project.types.get(a.id as usize)!=Some(&crate::types::Type::Bytes))
                    {return None;}
                    let mut regs=Vec::with_capacity(3);
                    for arg in call_args{regs.push(self.expr(arg)?);}
                    return self.emit_builtin_result(dst,kind,BUILTIN_CRYPTO_VERIFY_ED25519,regs,Kind::InlineSum,expr.span);
                }
                if name == "Crypto.SecureRandomBytes" {
                    let layout=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
                    if kind!=Kind::InlineSum || call_args.len()!=1
                        || self.project.types.get(expr.id as usize)?.inline_sum()!=Some(layout)
                        || self.project.types.get(call_args[0].id as usize)!=Some(&crate::types::Type::Int(crate::types::IntTy::I64))
                    { return None; }
                    let count=self.expr(&call_args[0])?;
                    return self.emit_builtin_result(dst,kind,BUILTIN_CRYPTO_SECURE_RANDOM_BYTES,vec![count],Kind::InlineSum,expr.span);
                }
                if name == "Sys.FsReadByteRange" {
                    let layout = InlineSum::Result(SumPayload::OwnedBytes, SumPayload::OwnedStr);
                    if kind != Kind::InlineSum || call_args.len() != 3
                        || self.project.types.get(expr.id as usize)?.inline_sum() != Some(layout)
                    {
                        return None;
                    }
                    let mut regs = Vec::with_capacity(3);
                    for arg in call_args { regs.push(self.expr(arg)?); }
                    return self.emit_builtin_result(dst, kind, BUILTIN_FS_READ_BYTE_RANGE, regs, Kind::InlineSum, expr.span);
                }
                let sys_op = if name.starts_with("Sys.Sync") {
                    Some(BUILTIN_SYS_SYNC_CALL)
                } else if matches!(
                    name.as_str(),
                    "Sys.OsNowMs"
                        | "Sys.OsMonotonicMs"
                        | "Sys.OsCwd"
                        | "Sys.OsPlatform"
                        | "Sys.OsArgs"
                        | "Sys.OsEnv"
                        | "Sys.OsLocale"
                        | "Sys.OsEnvAll"
                ) {
                    Some(BUILTIN_SYS_OS_CALL)
                } else if name.starts_with("Sys.") {
                    Some(BUILTIN_SYS_NATIVE_CALL)
                } else {
                    None
                };
                if let Some(builtin) = sys_op {
                    let (builtin, ret) = if builtin == BUILTIN_SYS_NATIVE_CALL {
                        host_call_variant(kind)
                    } else {
                        (builtin, Kind::Ref)
                    };
                    let op = self.reg(Kind::Str)?;
                    self.emit(Op::StrConst(op, name.clone().into_boxed_str()))?;
                    let mut regs = Vec::with_capacity(call_args.len() + 1);
                    regs.push(op);
                    for arg in call_args {
                        regs.push(self.expr(arg)?);
                    }
                    return self.emit_builtin_result(dst, kind, builtin, regs, ret, expr.span);
                }
                if let Some(Expr{kind:ExprKind::Ident(local),..})=call_args.first(){
                    if let Some(lease)=self.local(local).filter(|reg|self.using_scopes.iter().flatten().any(|r|r==reg)){
                        let (builtin,ret)=match name.as_str(){
                            "Net.LocalAddr"=>(BUILTIN_USING_LISTENER_ADDR,Kind::Str),
                            "Net.TcpSetNonblocking"=>(BUILTIN_USING_LISTENER_NONBLOCKING,i64_kind),
                            "Net.TcpAccept"=>(BUILTIN_USING_LISTENER_ACCEPT,i64_kind),
                            _=>return None,
                        };
                        let mut regs=vec![lease];for arg in &call_args[1..]{regs.push(self.expr(arg)?);}
                        return self.emit_builtin_result(dst,kind,builtin,regs,ret,expr.span);
                    }
                }
                if let Some((builtin, layout)) = match name.as_str() {
                    "Net.TryClose"=>Some((BUILTIN_NET_TRY_CLOSE,InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr))),
                    "Net.TryTcpListen" => Some((BUILTIN_NET_TRY_TCP_LISTEN,
                        InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr))),
                    "Net.TryUdpBind" => Some((BUILTIN_NET_TRY_UDP_BIND,
                        InlineSum::Result(SumPayload::Signed(SumWidth::W64), SumPayload::OwnedStr))),
                    "Net.TryTcpConnect" => Some((BUILTIN_NET_TRY_TCP_CONNECT,
                        InlineSum::Result(SumPayload::Bool, SumPayload::Signed(SumWidth::W32)))),
                    "Net.TryTcpExchange" => Some((BUILTIN_NET_TRY_TCP_EXCHANGE,
                        InlineSum::Result(SumPayload::OwnedStr, SumPayload::Signed(SumWidth::W32)))),
                    "Net.TryTcpSend" => Some((BUILTIN_NET_TRY_TCP_SEND,
                        InlineSum::Result(SumPayload::Signed(SumWidth::W32), SumPayload::Signed(SumWidth::W32)))),
                    "Net.TryTcpRecv" => Some((BUILTIN_NET_TRY_TCP_RECV,
                        InlineSum::Result(SumPayload::OwnedStr, SumPayload::Signed(SumWidth::W32)))),
                    _ => None,
                } {
                    if kind != Kind::InlineSum || self.project.types.get(expr.id as usize)?.inline_sum() != Some(layout) {
                        return None;
                    }
                    let mut regs = Vec::with_capacity(call_args.len());
                    for arg in call_args { regs.push(self.expr(arg)?); }
                    return self.emit_builtin_result(dst, kind, builtin, regs, Kind::InlineSum, expr.span);
                }
                if let Some(value)=match name.as_str(){"Net.ReadyRead"=>Some(1),"Net.ReadyWrite"=>Some(2),"Net.ReadyHangup"=>Some(4),"Net.ReadyError"=>Some(8),"Net.ReadyTimeout"=>Some(0),"Net.ReadyClosed"=>Some(-1),"Net.ReadyFailure"=>Some(-2),_=>None}{
                    if !call_args.is_empty(){return None;}self.emit(Op::Const(dst,value))?;return Some(dst);
                }
                if let Some((builtin,ret))=match name.as_str(){
                    "Net.MonotonicMs"=>Some((crate::hybrid::bytecode::BUILTIN_NET_MONOTONIC_MS,Kind::Integer(Integer::Signed(IntTy::I64)))),
                    "Net.TcpAwaitReady"=>Some((crate::hybrid::bytecode::BUILTIN_NET_TCP_AWAIT_READY,Kind::Ref)),
                    "Net.TryTcpOpenStart"=>Some((crate::hybrid::bytecode::BUILTIN_NET_TCP_OPEN_START,Kind::Integer(Integer::Signed(IntTy::I64)))),
                    "Net.TryTcpOpenFinish"=>Some((crate::hybrid::bytecode::BUILTIN_NET_TCP_OPEN_FINISH,Kind::Integer(Integer::Signed(IntTy::I32)))),
                    "Net.TryTcpSendWindow"=>Some((crate::hybrid::bytecode::BUILTIN_NET_TCP_SEND_WINDOW,Kind::Integer(Integer::Signed(IntTy::I32)))),
                    "Net.TryTcpRecvInto"=>Some((crate::hybrid::bytecode::BUILTIN_NET_TCP_RECV_INTO,Kind::Integer(Integer::Signed(IntTy::I32)))),
                    _=>None
                }{
                    let regs=call_args.iter().map(|arg|self.expr(arg)).collect::<Option<Vec<_>>>()?;
                    return self.emit_builtin_result(dst,kind,builtin,regs,ret,expr.span);
                }
                if let Some((builtin,handle))=crate::hybrid::bytecode::raw_tls_builtin(name.as_str()){
                    let regs=call_args.iter().map(|arg|self.expr(arg)).collect::<Option<Vec<_>>>()?;
                    let ret=Kind::Integer(Integer::Signed(if handle{IntTy::I64}else{IntTy::I32}));
                    return self.emit_builtin_result(dst,kind,builtin,regs,ret,expr.span);
                }
                // Never lower unsupported TLS modes as erased host strings.
                if name.starts_with("Net.Tls"){return None;}
                // Native-only readiness has no WBC opcode or erased
                // generic host-call fallback. Unsupported lowering fails closed.
                if matches!(name.as_str(), "Net.TcpReadyCreate" | "Net.TcpReadySet" | "Net.TcpReadyWait" | "Net.TcpReadyClose") {
                    return None;
                }
                if name.starts_with("Net.")
                    || name.starts_with("Http.")
                    || name.starts_with("Websocket")
                {
                    let (builtin, ret) = host_call_variant(kind);
                    let op = self.reg(Kind::Str)?;
                    self.emit(Op::StrConst(op, name.clone().into_boxed_str()))?;
                    let mut regs = Vec::with_capacity(call_args.len() + 1);
                    regs.push(op);
                    for arg in call_args {
                        regs.push(self.lower_erased_value(arg)?);
                    }
                    return self.emit_builtin_result(dst, kind, builtin, regs, ret, expr.span);
                }
                if matches!(
                    name.as_str(),
                    "Log.Trace" | "Log.Debug" | "Log.Info" | "Log.Warn" | "Log.Error"
                ) {
                    let Some((template, rest)) = call_args.split_first() else {
                        return None;
                    };
                    let template = self.expr(template)?;
                    if self.kinds[template.index()] != Kind::Str {
                        return None;
                    }
                    let mut regs = Vec::with_capacity(call_args.len());
                    regs.push(template);
                    for arg in rest {
                        let value = self.expr(arg)?;
                        // The variadic host ABI carries physical registers, not
                        // their checked logical scalar kind. Render only the
                        // bool/unsigned cases that would otherwise be decoded
                        // as signed integers by the ordinary host conversion.
                        // Keep all other arguments and logger filtering rules.
                        let value = match self.kinds[value.index()] {
                            Kind::Bool | Kind::Integer(Integer::Unsigned(_)) =>
                                self.render_to_string(value, arg.span)?,
                            _ => value,
                        };
                        regs.push(value);
                    }
                    let builtin = match name.as_str() {
                        "Log.Trace" => BUILTIN_LOG_TRACE,
                        "Log.Debug" => BUILTIN_LOG_DEBUG,
                        "Log.Info" => BUILTIN_LOG_INFO,
                        "Log.Warn" => BUILTIN_LOG_WARN,
                        _ => BUILTIN_LOG_ERROR,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        regs,
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Channel.Select" {
                    let [array] = call_args else { return None; };
                    let ExprKind::Array(arms) = &array.kind else { return None; };
                    let [left, right] = arms.as_slice() else { return None; };
                    let left = self.expr(left)?;
                    let right = self.expr(right)?;
                    if !kind_same(self.kinds[left.index()], Kind::Ref)
                        || !kind_same(self.kinds[right.index()], Kind::Ref)
                    {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_CHANNEL_SELECT,
                        vec![left, right],
                        i32_kind,
                        expr.span,
                    );
                }
                if name == "Assert" {
                    let [condition] = call_args else { return None; };
                    let condition = self.expr(condition)?;
                    if self.kinds[condition.index()] != Kind::Bool {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_ASSERT_BOOL,
                        vec![condition],
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "AssertEq" || name == "AssertNe" {
                    let [left_expr, right_expr] = call_args else { return None; };
                    let negative = name == "AssertNe";
                    let left = self.expr(left_expr)?;
                    let right = self.expr(right_expr)?;
                    let lk = self.kinds[left.index()];
                    let rk = self.kinds[right.index()];
                    let (builtin, left, right) = if lk == Kind::Bool && rk == Kind::Bool {
                        (
                            if negative { BUILTIN_ASSERT_NE_BOOL } else { BUILTIN_ASSERT_EQ_BOOL },
                            left,
                            right,
                        )
                    } else if lk.integer().is_some() && rk.integer().is_some() {
                        let widen = |this: &mut Self, reg: Reg| -> Option<Reg> {
                            if this.kinds[reg.index()] == Kind::SIGNED64 {
                                Some(reg)
                            } else {
                                let dst = this.reg(Kind::SIGNED64)?;
                                this.emit(Op::CastInteger { dst, input: reg })?;
                                Some(dst)
                            }
                        };
                        (
                            if negative { BUILTIN_ASSERT_NE_I64 } else { BUILTIN_ASSERT_EQ_I64 },
                            widen(self, left)?,
                            widen(self, right)?,
                        )
                    } else if matches!(lk, Kind::Float(_)) || matches!(rk, Kind::Float(_)) {
                        let f64k = Kind::Float(crate::types::FloatTy::F64);
                        let widen = |this: &mut Self, reg: Reg| -> Option<Reg> {
                            let k = this.kinds[reg.index()];
                            if k == f64k {
                                Some(reg)
                            } else if k == Kind::Float(crate::types::FloatTy::F32) {
                                let dst = this.reg(f64k)?;
                                this.emit(Op::FloatWiden { dst, input: reg })?;
                                Some(dst)
                            } else if k.integer().is_some() {
                                let dst = this.reg(f64k)?;
                                this.emit(Op::CastInteger { dst, input: reg })?;
                                Some(dst)
                            } else {
                                None
                            }
                        };
                        (
                            if negative { BUILTIN_ASSERT_NE_F64 } else { BUILTIN_ASSERT_EQ_F64 },
                            widen(self, left)?,
                            widen(self, right)?,
                        )
                    } else if lk == Kind::Integer(Integer::Signed(IntTy::I32))
                        || lk == Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32))
                    {
                        let i32k = Kind::Integer(Integer::Signed(IntTy::I32));
                        let narrow = |this: &mut Self, reg: Reg| -> Option<Reg> {
                            if this.kinds[reg.index()] == i32k {
                                Some(reg)
                            } else {
                                let dst = this.reg(i32k)?;
                                this.emit(Op::CastInteger { dst, input: reg })?;
                                Some(dst)
                            }
                        };
                        (
                            if negative { BUILTIN_ASSERT_NE_I32 } else { BUILTIN_ASSERT_EQ_I32 },
                            narrow(self, left)?,
                            narrow(self, right)?,
                        )
                    } else if kind_same(lk, Kind::Ref) && kind_same(rk, Kind::Ref) {
                        (
                            if negative { BUILTIN_ASSERT_NE_REF } else { BUILTIN_ASSERT_EQ_REF },
                            left,
                            right,
                        )
                    } else {
                        return None;
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![left, right],
                        i64_kind,
                        expr.span,
                    );
                }
                if matches!(name.as_str(), "Io.Print" | "Io.Println" | "Io.Eprintln") {
                    let [arg] = call_args else { return None; };
                    let value = self.expr(arg)?;
                    let rendered = self.render_to_string(value, arg.span)?;
                    let builtin = match name.as_str() {
                        "Io.Print" => BUILTIN_IO_PRINT,
                        "Io.Println" => BUILTIN_IO_PRINTLN,
                        _ => BUILTIN_IO_EPRINTLN,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![rendered],
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Io.Flush" {
                    if !call_args.is_empty() {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_IO_FLUSH,
                        Vec::new(),
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Io.ReadLine" {
                    if !call_args.is_empty() {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_IO_READ_LINE,
                        Vec::new(),
                        Kind::Str,
                        expr.span,
                    );
                }
                if name == "Io.ReadBytes" {
                    let [handle_expr, max_expr] = call_args else {
                        return None;
                    };
                    let handle = self.lower_erased_value(handle_expr)?;
                    if self.kinds[handle.index()] != Kind::Ref {
                        return None;
                    }
                    let max = self.expr(max_expr)?;
                    let max = self.coerce_literal(max_expr, max, i64_kind)?;
                    if self.kinds[max.index()] != i64_kind {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_IO_READ_BYTES,
                        vec![handle, max],
                        Kind::Ref,
                        expr.span,
                    );
                }
                if name == "Io.WriteBytes" {
                    let [handle_expr, data_expr] = call_args else {
                        return None;
                    };
                    let handle = self.lower_erased_value(handle_expr)?;
                    if self.kinds[handle.index()] != Kind::Ref {
                        return None;
                    }
                    let data = self.expr(data_expr)?;
                    if self.kinds[data.index()] != Kind::Ref {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_IO_WRITE_BYTES,
                        vec![handle, data],
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Reflect.New" {
                    let [target_expr] = call_args else { return None; };
                    let Some(target) = crate::reflection::literal(target_expr) else {
                        if kind != Kind::Ref {
                            return None;
                        }
                        let target_reg = self.expr(target_expr)?;
                        if !kind_same(self.kinds[target_reg.index()], Kind::Str) {
                            return None;
                        }
                        let table_reg = match self.reflect_new_table {
                            Some(reg) => reg,
                            None => {
                                let reg = self.reg(Kind::Str)?;
                                self.pin(reg);
                                let table = reflect_new_table_json(project);
                                self.emit(Op::StrConst(reg, table.into_boxed_str()))?;
                                self.reflect_new_table = Some(reg);
                                reg
                            }
                        };
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            BUILTIN_REFLECT_NEW,
                            vec![target_reg, table_reg],
                            Kind::Ref,
                            expr.span,
                        );
                    };
                    let constructor = crate::reflection::DefaultConstructor::resolve(
                        &target,
                        project.structs.values(),
                    )
                    .ok()?;
                    let def = constructor.definition();
                    if kind != Kind::Ref {
                        return None;
                    }
                    self.emit(Op::NewObj {
                        dst,
                        key: def.key.clone().into_boxed_str(),
                        span: expr.span,
                        leased:false,
                    })?;
                    for (field, field_ty, default) in constructor.fields() {
                        let expected = Kind::of(field_ty)?;
                        let value = self.reg(expected)?;
                        match default {
                            crate::reflection::FieldDefault::Bool
                            | crate::reflection::FieldDefault::SignedZero
                            | crate::reflection::FieldDefault::UnsignedZero
                            | crate::reflection::FieldDefault::FloatZero
                            | crate::reflection::FieldDefault::NullPtr => {
                                self.emit(Op::Const(value, 0))?;
                            }
                            crate::reflection::FieldDefault::EmptyString => {
                                self.emit(Op::StrConst(value, Box::from("")))?;
                            }
                            crate::reflection::FieldDefault::JsonNull => {
                                self.emit(Op::Builtin {
                                    dst: value,
                                    builtin: BUILTIN_JSON_NULL,
                                    args: Box::new([]),
                                    span: expr.span,
                                })?;
                            }
                            crate::reflection::FieldDefault::Array => {
                                self.emit(Op::Builtin {
                                    dst: value,
                                    builtin: BUILTIN_ARRAY_NEW,
                                    args: Box::new([]),
                                    span: expr.span,
                                })?;
                            }
                            crate::reflection::FieldDefault::List => {
                                self.emit(Op::Builtin {
                                    dst: value,
                                    builtin: BUILTIN_LIST_NEW,
                                    args: Box::new([]),
                                    span: expr.span,
                                })?;
                            }
                            crate::reflection::FieldDefault::Map => {
                                self.emit(Op::Builtin {
                                    dst: value,
                                    builtin: BUILTIN_MAP_NEW,
                                    args: Box::new([]),
                                    span: expr.span,
                                })?;
                            }
                            crate::reflection::FieldDefault::Set => {
                                self.emit(Op::Builtin {
                                    dst: value,
                                    builtin: BUILTIN_SET_NEW,
                                    args: Box::new([]),
                                    span: expr.span,
                                })?;
                            }
                            crate::reflection::FieldDefault::Queue => {
                                self.emit(Op::Builtin {
                                    dst: value,
                                    builtin: BUILTIN_QUEUE_NEW,
                                    args: Box::new([]),
                                    span: expr.span,
                                })?;
                            }
                            crate::reflection::FieldDefault::DynamicNil => return None,
                        }
                        self.emit(Op::SetField {
                            base: dst,
                            owner: def.key.clone().into_boxed_str(),
                            field: field.to_owned().into_boxed_str(),
                            input: value,
                            span: expr.span,
                        })?;
                    }
                    return Some(dst);
                }
                if name == "Reflect.FieldSet" {
                    let [receiver, field_expr, value_expr] = call_args else {
                        return None;
                    };
                    if kind != Kind::Bool {
                        return None;
                    }
                    let receiver_ty = project.types.get(receiver.id as usize);
                    if let Some(Type::Struct(key)) = receiver_ty {
                        let def = project.structs.get(key)?;
                        if let Some(field) = crate::reflection::literal(field_expr) {
                            if let Some(write) = crate::reflection::FieldWrite::resolve(def, &field) {
                                if matches!(write.slot,crate::reflection::FieldWriteSlot::Missing) {
                                    // A checked literal has no evaluation
                                    // effects. Evaluate receiver and value
                                    // once, in language operand order, but
                                    // never enter the generic mutation path.
                                    let base=self.expr(receiver)?;
                                    if self.kinds[base.index()]!=Kind::Ref{return None;}
                                    self.expr(value_expr)?;
                                    self.emit(Op::Const(dst,0))?;
                                    return Some(dst);
                                }
                                if let crate::reflection::FieldWriteSlot::Writable { ty, .. } = write.slot {
                                    let base = self.expr(receiver)?;
                                    if self.kinds[base.index()] != Kind::Ref {
                                        return None;
                                    }
                                    let expected = Kind::of(ty)?;
                                    let input = self.expr(value_expr)?;
                                    let input = self.coerce_literal(value_expr, input, expected)?;
                                    if self.kinds[input.index()] != expected {
                                        return None;
                                    }
                                    self.emit(Op::SetField {
                                        base,
                                        owner: key.clone().into_boxed_str(),
                                        field: field.into_boxed_str(),
                                        input,
                                        span: expr.span,
                                    })?;
                                    self.emit(Op::Const(dst, 1))?;
                                    return Some(dst);
                                }
                            }
                        }
                    }
                    let base = self.lower_erased_value(receiver)?;
                    if self.kinds[base.index()] != Kind::Ref {
                        return None;
                    }
                    let field = self.expr(field_expr)?;
                    if !kind_same(self.kinds[field.index()], Kind::Str) {
                        return None;
                    }
                    let value = self.lower_erased_value(value_expr)?;
                    let value_kind = self.kinds[value.index()];
                    let builtin = match value_kind {
                        Kind::Integer(Integer::Signed(IntTy::I32))
                        | Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)) => {
                            BUILTIN_REFLECT_FIELD_SET_I32
                        }
                        Kind::Integer(_) => BUILTIN_REFLECT_FIELD_SET_I64,
                        Kind::Float(crate::types::FloatTy::F64)
                        | Kind::Float(crate::types::FloatTy::F32) => {
                            BUILTIN_REFLECT_FIELD_SET_F64
                        }
                        Kind::Bool => BUILTIN_REFLECT_FIELD_SET_BOOL,
                        Kind::Ref | Kind::Str => BUILTIN_REFLECT_FIELD_SET_REF,
                        _ => return None,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![base, field, value],
                        Kind::Bool,
                        expr.span,
                    );
                }
                if matches!(
                    name.as_str(),
                    "Reflect.Kind"
                        | "Reflect.Fields"
                        | "Reflect.Annotations"
                        | "Reflect.Has"
                        | "Reflect.Get"
                        | "Reflect.FieldType"
                        | "Reflect.FieldAnnotations"
                        | "Reflect.FieldGet"
                ) {
                    let projection = crate::reflection::project(project, &name, call_args)?;
                    if projection.dynamic.is_empty() {
                        if let Some(answer) = projection.constant().cloned() {
                            self.emit_reflection_answer(dst, kind, answer, expr.span)?;
                            return Some(dst);
                        }
                    }
                    let answer_json = |answer: &crate::reflection::Answer| match answer {
                        crate::reflection::Answer::Text(text) => serde_json::json!({
                            "kind": "text",
                            "value": text,
                        }),
                        crate::reflection::Answer::Flag(flag) => serde_json::json!({
                            "kind": "flag",
                            "value": flag,
                        }),
                        crate::reflection::Answer::Names(names) => serde_json::json!({
                            "kind": "names",
                            "value": names,
                        }),
                    };
                    let dynamic = &projection.dynamic;
                    let mut rows = Vec::with_capacity(projection.rows.len());
                    for row in &projection.rows {
                        let mut selectors = row.selectors.iter();
                        let mut full = Vec::with_capacity(call_args.len());
                        for (index, arg) in call_args.iter().enumerate() {
                            if dynamic.contains(&index) {
                                full.push(selectors.next()?.clone());
                            } else {
                                full.push(crate::reflection::literal(arg)?);
                            }
                        }
                        rows.push(serde_json::json!({
                            "selectors": full,
                            "answer": answer_json(&row.answer),
                        }));
                    }
                    let table = serde_json::json!({
                        "normalize_last": projection.normalize_last,
                        "fallback": answer_json(&projection.fallback),
                        "rows": rows,
                    });
                    let table_reg = self.reg(Kind::Str)?;
                    self.emit(Op::StrConst(
                        table_reg,
                        table.to_string().into_boxed_str(),
                    ))?;
                    let mut args = vec![table_reg];
                    for arg in call_args {
                        let reg = self.expr(arg)?;
                        if !kind_same(self.kinds[reg.index()], Kind::Str) {
                            return None;
                        }
                        args.push(reg);
                    }
                    let (builtin, ret_kind) = match name.as_str() {
                        "Reflect.Kind" => (BUILTIN_REFLECT_KIND, Kind::Str),
                        "Reflect.Fields" => (BUILTIN_REFLECT_FIELDS, Kind::Ref),
                        "Reflect.Annotations" => (BUILTIN_REFLECT_ANNOTATIONS, Kind::Ref),
                        "Reflect.Has" => (BUILTIN_REFLECT_HAS, Kind::Bool),
                        "Reflect.Get" => (BUILTIN_REFLECT_GET, Kind::Str),
                        "Reflect.FieldType" => (BUILTIN_REFLECT_FIELD_TYPE, Kind::Str),
                        "Reflect.FieldAnnotations" => (BUILTIN_REFLECT_FIELD_ANNOTATIONS, Kind::Ref),
                        "Reflect.FieldGet" => (BUILTIN_REFLECT_FIELD_GET, Kind::Str),
                        _ => return None,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        args,
                        ret_kind,
                        expr.span,
                    );
                }
                if name == "Reflect.TypeOf" {
                    let [arg] = call_args else { return None; };
                    let value = self.lower_erased_value(arg)?;
                    let value_kind = self.kinds[value.index()];
                    if matches!(value_kind, Kind::Str | Kind::Ref | Kind::InlineSum) {
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            BUILTIN_REFLECT_TYPE_OF,
                            vec![value],
                            Kind::Str,
                            expr.span,
                        );
                    }
                    let name = match value_kind {
                        Kind::Bool => "bool",
                        Kind::Integer(Integer::Signed(_)) => "int",
                        Kind::Integer(Integer::Unsigned(_)) => "uint",
                        Kind::Float(_) => "float64",
                        Kind::Void => "void",
                        Kind::PayloadEnum => "enum",
                        _ => return None,
                    };
                    if kind != Kind::Str {
                        return None;
                    }
                    self.emit(Op::StrConst(dst, name.into()))?;
                    return Some(dst);
                }
                if name == "Reflect.IsType" {
                    let [value_expr, target_expr] = call_args else { return None; };
                    let target = self.expr(target_expr)?;
                    if self.kinds[target.index()] != Kind::Str {
                        return None;
                    }
                    let value = self.lower_erased_value(value_expr)?;
                    let value_kind = self.kinds[value.index()];
                    if matches!(value_kind, Kind::Str | Kind::Ref | Kind::InlineSum) {
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            BUILTIN_REFLECT_IS_TYPE,
                            vec![value, target],
                            Kind::Bool,
                            expr.span,
                        );
                    }
                    let name = match value_kind {
                        Kind::Bool => "bool",
                        Kind::Integer(Integer::Signed(_)) => "int",
                        Kind::Integer(Integer::Unsigned(_)) => "uint",
                        Kind::Float(_) => "float64",
                        Kind::Void => "void",
                        Kind::PayloadEnum => "enum",
                        _ => return None,
                    };
                    if kind != Kind::Bool {
                        return None;
                    }
                    let actual = self.reg(Kind::Str)?;
                    self.emit(Op::StrConst(actual, name.into()))?;
                    self.emit(Op::Builtin {
                        dst,
                        builtin: BUILTIN_STRING_EQUALS,
                        args: vec![actual, target].into_boxed_slice(),
                        span: expr.span,
                    })?;
                    return Some(dst);
                }
                if matches!(name.as_str(), "ParseI32" | "ParseI64" | "ParseF64") {
                    let [arg] = call_args else { return None; };
                    let value = self.expr(arg)?;
                    if !kind_same(self.kinds[value.index()], Kind::Str) {
                        return None;
                    }
                    let (builtin, ret_kind) = match name.as_str() {
                        "ParseI32" => (BUILTIN_PARSE_I32, i32_kind),
                        "ParseI64" => (BUILTIN_PARSE_I64, i64_kind),
                        _ => (BUILTIN_PARSE_F64, Kind::Float(crate::types::FloatTy::F64)),
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![value],
                        ret_kind,
                        expr.span,
                    );
                }
                if name == "Panic" {
                    let [arg] = call_args else { return None; };
                    let value = self.expr(arg)?;
                    if !kind_same(self.kinds[value.index()], Kind::Str) {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_PANIC,
                        vec![value],
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Math.Random" {
                    if !call_args.is_empty() {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_MATH_RANDOM,
                        Vec::new(),
                        Kind::Float(crate::types::FloatTy::F64),
                        expr.span,
                    );
                }
                if matches!(name.as_str(), "Time.NowMs" | "Time.NowUs") {
                    if !call_args.is_empty() {
                        return None;
                    }
                    let builtin = if name == "Time.NowMs" {
                        BUILTIN_TIME_NOW_MS
                    } else {
                        BUILTIN_TIME_NOW_US
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        Vec::new(),
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Time.SleepMs" {
                    let [arg] = call_args else { return None; };
                    let ms = self.expr(arg)?;
                    let ms = self.coerce_literal(arg, ms, i32_kind)?;
                    if self.kinds[ms.index()] != i32_kind {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_TIME_SLEEP_MS,
                        vec![ms],
                        i64_kind,
                        expr.span,
                    );
                }
                if matches!(
                    name.as_str(),
                    "Thread.Id" | "Thread.AvailableParallelism" | "Thread.YieldNow"
                ) {
                    if !call_args.is_empty() {
                        return None;
                    }
                    let builtin = match name.as_str() {
                        "Thread.Id" => BUILTIN_THREAD_ID,
                        "Thread.AvailableParallelism" => BUILTIN_THREAD_AVAILABLE_PARALLELISM,
                        _ => BUILTIN_THREAD_YIELD_NOW,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        Vec::new(),
                        i64_kind,
                        expr.span,
                    );
                }
                if name == "Crypto.HexEncode" {
                    let [arg] = call_args else { return None; };
                    let value = self.expr(arg)?;
                    if !kind_same(self.kinds[value.index()], Kind::Ref) {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_CRYPTO_HEX_ENCODE,
                        vec![value],
                        Kind::Str,
                        expr.span,
                    );
                }
                if name == "Crypto.HexDecodeBytes" {
                    let [arg] = call_args else { return None; };
                    let value = self.expr(arg)?;
                    if !kind_same(self.kinds[value.index()], Kind::Str) {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_CRYPTO_HEX_DECODE_BYTES,
                        vec![value],
                        Kind::Ref,
                        expr.span,
                    );
                }
                if matches!(
                    name.as_str(),
                    "Channel.Create" | "Channel.Buffered" | "Channel.Rendezvous"
                ) {
                    let [capacity] = call_args else { return None; };
                    let capacity = self.expr(capacity)?;
                    let capacity = self.coerce_literal(&call_args[0], capacity, i32_kind)?;
                    if self.kinds[capacity.index()] != i32_kind {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        if self.wbc_annotations&&crate::hybrid::channel_field::source_kind(ty)==Some(crate::hybrid::channel_field::Kind::String)&&crate::hybrid::channel_field::string_flow(project).constructors.contains(&expr.id){crate::hybrid::bytecode::BUILTIN_CHANNEL_CREATE_FIELD_STRING}
                        else if self.wbc_annotations&&crate::hybrid::channel_field::source_field_kind(project,ty)==Some(crate::hybrid::channel_field::Kind::I64){crate::hybrid::bytecode::BUILTIN_CHANNEL_CREATE_FIELD_I64}else{BUILTIN_CHANNEL_CREATE},
                        vec![capacity],
                        Kind::Ref,
                        expr.span,
                    );
                }
                if name == "Channel.Unlimited" {
                    if !call_args.is_empty() {
                        return None;
                    }
                    if self.wbc_annotations&&crate::hybrid::channel_field::source_field_kind(project,ty)==Some(crate::hybrid::channel_field::Kind::I64){
                        let capacity=self.reg(Kind::Integer(Integer::Signed(IntTy::I32)))?;
                        self.emit(Op::Const(capacity,1_000_000))?;
                        return self.emit_builtin_result(dst,kind,crate::hybrid::bytecode::BUILTIN_CHANNEL_CREATE_FIELD_I64,vec![capacity],Kind::Ref,expr.span);
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_CHANNEL_UNLIMITED,
                        Vec::new(),
                        Kind::Ref,
                        expr.span,
                    );
                }
                if name == "Bytes.TryGrow" {
                    let [owner_expr, length_expr] = call_args else { return None; };
                    let owner = self.expr(owner_expr)?;
                    if self.kinds[owner.index()] != Kind::Ref {
                        return None;
                    }
                    let length = self.expr(length_expr)?;
                    let length = self.coerce_literal(length_expr, length, i32_kind)?;
                    if self.kinds[length.index()] != i32_kind {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_BYTES_TRY_GROW,
                        vec![owner, length],
                        Kind::Bool,
                        expr.span,
                    );
                }
                if name == "Bytes.IsValidUtf8" {
                    let [owner] = call_args else { return None; };
                    let owner = self.expr(owner)?;
                    if self.kinds[owner.index()] != Kind::Ref {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_BYTES_IS_VALID_UTF8,
                        vec![owner],
                        Kind::Bool,
                        expr.span,
                    );
                }
                if name == "Bytes.SnapshotUtf8Window" {
                    let [owner, start, end] = call_args else { return None; };
                    let owner = self.expr(owner)?;
                    if self.kinds[owner.index()] != Kind::Ref {
                        return None;
                    }
                    let start = self.expr(start)?;
                    let start = self.coerce_literal(&call_args[1], start, Kind::SIGNED64)?;
                    let end = self.expr(end)?;
                    let end = self.coerce_literal(&call_args[2], end, Kind::SIGNED64)?;
                    if self.kinds[start.index()] != Kind::SIGNED64
                        || self.kinds[end.index()] != Kind::SIGNED64
                    {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_BYTES_SNAPSHOT_UTF8_WINDOW,
                        vec![owner, start, end],
                        Kind::Str,
                        expr.span,
                    );
                }
                if name == "Bytes.TryGetOption" {
                    let [owner, index] = call_args else { return None; };
                    let owner = self.expr(owner)?;
                    if self.kinds[owner.index()] != Kind::Ref {
                        return None;
                    }
                    let index = self.expr(index)?;
                    let index = self.coerce_literal(&call_args[1], index, Kind::SIGNED64)?;
                    if self.kinds[index.index()] != Kind::SIGNED64 {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_BYTES_TRY_GET_OPTION,
                        vec![owner, index],
                        Kind::InlineSum,
                        expr.span,
                    );
                }
                if matches!(
                    name.as_str(),
                    "Task.Launch"
                        | "Task.LaunchScoped"
                        | "Task.LaunchFallible"
                        | "Task.LaunchWith"
                        | "Task.LaunchScopedWith"
                        | "Task.LaunchResumable"
                ) {
                    if kind != Kind::Ref {
                        return None;
                    }
                    let (token_reg, worker_expr, worker_args) = if matches!(name.as_str(), "Task.LaunchWith" | "Task.LaunchScopedWith") {
                        let [token, worker, rest @ ..] = call_args else {
                            return None;
                        };
                        let token_reg = self.expr(token)?;
                        if self.kinds[token_reg.index()] != Kind::Ref {
                            return None;
                        }
                        (Some(token_reg), worker, rest)
                    } else {
                        let [worker, rest @ ..] = call_args else {
                            return None;
                        };
                        (None, worker, rest)
                    };
                    let func = self.expr(worker_expr)?;
                    if self.kinds[func.index()] != Kind::Ref {
                        return None;
                    }
                    let worker_key = match project.resolutions.get(worker_expr.id as usize) {
                        Some(Res::FnRef { module, name })
                        | Some(Res::Fn { module, name, .. }) => {
                            Some(format!("m{module}::{name}"))
                        }
                        _ => None,
                    };
                    let worker_params = worker_key
                        .as_deref()
                        .and_then(|key| project.functions.get(key))
                        .map(|f| f.params.as_slice());
                    let mut args = Vec::with_capacity(worker_args.len());
                    for (i, arg) in worker_args.iter().enumerate() {
                        let reg = self.expr(arg)?;
                        let reg = if let Some(expected_ty) = worker_params
                            .and_then(|params| params.get(i))
                            .map(|(_, ty)| ty)
                        {
                            let expected = Kind::of(expected_ty)?;
                            self.coerce_literal(arg, reg, expected)?
                        } else {
                            reg
                        };
                        args.push(reg);
                    }
                    let resumable = name == "Task.LaunchResumable";
                    self.emit(Op::TaskLaunch {
                        dst,
                        func,
                        args: args.into_boxed_slice(),
                        token: token_reg,
                        detached: matches!(name.as_str(), "Task.Launch" | "Task.LaunchWith"),
                        pair_wait: name == "Task.LaunchFallible",
                        resumable,
                        span: expr.span,
                    })?;
                    return Some(dst);
                }
                if matches!(
                    name.as_str(),
                    "Task.Join"
                        | "Task.Cancel"
                        | "Task.IsDone"
                        | "Task.IsCancelled"
                        | "Task.IsCompleted"
                        | "Task.IsFailed"
                        | "Task.CancelAndJoin"
                ) {
                    let [task] = call_args else { return None; };
                    let task_reg = self.expr(task)?;
                    if self.kinds[task_reg.index()] != Kind::Ref {
                        return None;
                    }
                    let builtin = match name.as_str() {
                        "Task.Join" => BUILTIN_TASK_JOIN,
                        "Task.Cancel" => BUILTIN_TASK_CANCEL,
                        "Task.IsDone" => BUILTIN_TASK_IS_DONE,
                        "Task.IsCancelled" => BUILTIN_TASK_IS_CANCELLED,
                        "Task.IsCompleted" => BUILTIN_TASK_IS_COMPLETED,
                        "Task.IsFailed" => BUILTIN_TASK_IS_FAILED,
                        _ => BUILTIN_TASK_CANCEL_AND_JOIN,
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![task_reg],
                        Kind::Bool,
                        expr.span,
                    );
                }
                if name=="Task.NoCompletion"{
                    if !call_args.is_empty()||kind!=Kind::SIGNED64{return None;}
                    self.emit(Op::Const(dst,-1))?;return Some(dst);
                }
                if name=="Task.Completions"{
                    if !self.wbc_annotations{return None;}
                    let [cap]=call_args else{return None;};
                    let cap=self.index_arg(cap)?;
                    return self.emit_builtin_result(dst,kind,crate::hybrid::bytecode::BUILTIN_TASK_COMPLETION_NEW,vec![cap],Kind::Ref,expr.span);
                }
                if matches!(name.as_str(),"Task.AfterMs"|"Task.CooperativeAfterMs") {
                    let [ms] = call_args else { return None; };
                    let ms = self.expr(ms)?;
                    let ms = self.coerce_literal(&call_args[0], ms, i32_kind)?;
                    if self.kinds[ms.index()] != i32_kind {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        if name=="Task.CooperativeAfterMs"{crate::hybrid::bytecode::BUILTIN_TASK_COOPERATIVE_AFTER_MS}else{BUILTIN_TASK_AFTER_MS},
                        vec![ms],
                        Kind::Ref,
                        expr.span,
                    );
                }
                if name == "Task.DeadlineFailureCode" {
                    let [task] = call_args else { return None; };
                    let task_reg = self.expr(task)?;
                    if self.kinds[task_reg.index()] != Kind::Ref {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_TASK_DEADLINE_FAILURE_CODE,
                        vec![task_reg],
                        i32_kind,
                        expr.span,
                    );
                }
                if name == "Task.JoinAll" {
                    let [first, second] = call_args else { return None; };
                    let first = self.expr(first)?;
                    let second = self.expr(second)?;
                    if self.kinds[first.index()] != Kind::Ref
                        || self.kinds[second.index()] != Kind::Ref
                    {
                        return None;
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_TASK_JOIN_ALL,
                        vec![first, second],
                        Kind::Ref,
                        expr.span,
                    );
                }
                if name == "Task.JoinResult" {
                    let [task] = call_args else { return None; };
                    let task_reg = self.expr(task)?;
                    if self.kinds[task_reg.index()] != Kind::Ref {
                        return None;
                    }
                    let Type::InlineSum(layout) = project.types.get(expr.id as usize)?.clone() else {
                        return None;
                    };
                    let code = self.reg(Kind::SIGNED64)?;
                    self.emit(Op::Const(code, i64::from(layout.code())))?;
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        BUILTIN_TASK_JOIN_RESULT,
                        vec![task_reg, code],
                        Kind::InlineSum,
                        expr.span,
                    );
                }
                if matches!(
                    name.as_str(),
                    "Cancel.Token"
                        | "Cancellation.Token"
                        | "Cancel.WithTimeout"
                        | "Cancellation.WithTimeout"
                        | "Cancel.Cancel"
                        | "Cancellation.Cancel"
                        | "Cancel.IsCancelled"
                        | "Cancellation.IsCancelled"
                        | "Cancel.ThrowIfCancelled"
                        | "Cancellation.ThrowIfCancelled"
                ) {
                    if name.ends_with(".WithTimeout") {
                        let [delay] = call_args else { return None; };
                        let reg = self.expr(delay)?;
                        let reg = self.coerce_literal(delay, reg, i32_kind)?;
                        if self.kinds[reg.index()] != i32_kind { return None; }
                        return self.emit_builtin_result(dst, kind, BUILTIN_CANCEL_WITH_TIMEOUT, vec![reg], Kind::Ref, expr.span);
                    }
                    if name.ends_with(".Token") {
                        if !call_args.is_empty() {
                            return None;
                        }
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            BUILTIN_CANCEL_TOKEN,
                            Vec::new(),
                            Kind::Ref,
                            expr.span,
                        );
                    }
                    let [token] = call_args else { return None; };
                    let token_reg = self.expr(token)?;
                    if self.kinds[token_reg.index()] != Kind::Ref {
                        return None;
                    }
                    let (builtin, ret) = if name.ends_with(".IsCancelled") {
                        (BUILTIN_CANCEL_IS_CANCELLED, Kind::Bool)
                    } else if name.ends_with(".ThrowIfCancelled") {
                        (BUILTIN_CANCEL_THROW_IF_CANCELLED, i64_kind)
                    } else {
                        (BUILTIN_CANCEL_CANCEL, i64_kind)
                    };
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        vec![token_reg],
                        ret,
                        expr.span,
                    );
                }
                if let Some(spec)=self.shared_collection_spec(ty){if matches!(name.as_str(),"List.New"|"Map.New"){if !call_args.is_empty()||kind!=Kind::Ref{return None;}self.shared_collection_owner(super::SharedCollectionOwnerOp::New,dst,None,spec,expr.span)?;return Some(dst);}}
                if self.wbc_annotations&&name=="List.New"&&local_rc_list::element(self.project,ty).is_some(){
                    if !call_args.is_empty()||kind!=Kind::Ref{return None;}
                    let key=self.local_rc_lists.roots.get(&expr.id)?.clone().into_boxed_str();
                    self.emit(Op::NewLocalRcList{dst,key,span:expr.span})?;return Some(dst);
                }
                if self.wbc_annotations&&name=="List.New"&&u64_sequence_type(ty){
                    if !call_args.is_empty()||kind!=Kind::Ref{return None;}
                    self.collection_new(expr,ty,dst,BUILTIN_LIST_NEW)?;return Some(dst);
                }
                if self.wbc_annotations&&name=="List.New"&&task_list_type(ty){
                    if !call_args.is_empty()||kind!=Kind::Ref{return None;}
                    return self.emit_builtin_result(dst,kind,crate::hybrid::bytecode::BUILTIN_TASK_LIST_NEW,vec![],Kind::Ref,expr.span);
                }
                if self.collection_origins.contains(&expr.id)&&matches!(name.as_str(),"List.New"|"Map.New"|"Set.New"|"Queue.New"){
                    if !call_args.is_empty()||kind!=Kind::Ref{return None;}
                    let ordinary=match name.as_str(){"List.New"=>BUILTIN_LIST_NEW,"Map.New"=>BUILTIN_MAP_NEW,"Set.New"=>BUILTIN_SET_NEW,_=>BUILTIN_QUEUE_NEW};
                    self.collection_new(expr,ty,dst,ordinary)?;return Some(dst);
                }
                let (builtin, ret_kind, expected_args) = match name.as_str() {
                    "List.New" => (BUILTIN_LIST_NEW, Kind::Ref, 0),
                    "Map.New" => (BUILTIN_MAP_NEW, Kind::Ref, 0),
                    "Set.New" => (BUILTIN_SET_NEW, Kind::Ref, 0),
                    "Queue.New" => (BUILTIN_QUEUE_NEW, Kind::Ref, 0),
                    "Bytes.New" => (BUILTIN_BYTES_NEW, Kind::Ref, 1),
                    "Bytes.FromString" => (BUILTIN_BYTES_FROM_STRING, Kind::Ref, 1),
                    "Json.Parse" => (BUILTIN_JSON_PARSE, Kind::Ref, 1),
                    "Json.Stringify" => (BUILTIN_JSON_STRINGIFY, Kind::Str, 1),
                    "Json.Pretty" => (BUILTIN_JSON_PRETTY, Kind::Str, 1),
                    "Json.Get" => (BUILTIN_JSON_GET, Kind::Ref, 2),
                    "Json.Set" => (BUILTIN_JSON_SET, i64_kind, 3),
                    "Json.Remove" => (BUILTIN_JSON_REMOVE, i64_kind, 2),
                    "Json.Has" => (BUILTIN_JSON_HAS, Kind::Bool, 2),
                    "Json.AsString" => (BUILTIN_JSON_AS_STRING, Kind::Str, 1),
                    "Json.AsI64" => (BUILTIN_JSON_AS_I64, i64_kind, 1),
                    "Json.AsF64" => (BUILTIN_JSON_AS_F64, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Json.AsBool" => (BUILTIN_JSON_AS_BOOL, Kind::Bool, 1),
                    "Json.Type" => (BUILTIN_JSON_TYPE, Kind::Str, 1),
                    "Json.Len" => (BUILTIN_JSON_LEN, i32_kind, 1),
                    "Json.Keys" => (BUILTIN_JSON_KEYS, Kind::Ref, 1),
                    "Json.Array" => (BUILTIN_JSON_ARRAY, Kind::Ref, 0),
                    "Json.Object" => (BUILTIN_JSON_OBJECT, Kind::Ref, 0),
                    "Json.Null" => (BUILTIN_JSON_NULL, Kind::Ref, 0),
                    "Json.FromString" => (BUILTIN_JSON_FROM_STRING, Kind::Ref, 1),
                    "Json.FromI64" => (BUILTIN_JSON_FROM_I64, Kind::Ref, 1),
                    "Json.FromF64" => (BUILTIN_JSON_FROM_F64, Kind::Ref, 1),
                    "Json.FromBool" => (BUILTIN_JSON_FROM_BOOL, Kind::Ref, 1),
                    "Json.Push" => (BUILTIN_JSON_PUSH, i64_kind, 2),
                    "Json.Put" => (BUILTIN_JSON_PUT, i64_kind, 3),
                    "Yaml.Parse" => (BUILTIN_YAML_PARSE, Kind::Ref, 1),
                    "Yaml.Stringify" => (BUILTIN_YAML_STRINGIFY, Kind::Str, 1),
                    "Reflect.TypeOf" => (BUILTIN_REFLECT_TYPE_OF, Kind::Str, 1),
                    "Math.Abs" => (BUILTIN_MATH_ABS, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Sqrt" => (BUILTIN_MATH_SQRT, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Floor" => (BUILTIN_MATH_FLOOR, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Ceil" => (BUILTIN_MATH_CEIL, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Round" => (BUILTIN_MATH_ROUND, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Sin" => (BUILTIN_MATH_SIN, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Cos" => (BUILTIN_MATH_COS, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Tan" => (BUILTIN_MATH_TAN, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Log" => (BUILTIN_MATH_LOG, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Exp" => (BUILTIN_MATH_EXP, Kind::Float(crate::types::FloatTy::F64), 1),
                    "Math.Atan2" => (BUILTIN_MATH_ATAN2, Kind::Float(crate::types::FloatTy::F64), 2),
                    "Math.Pow" => (BUILTIN_MATH_POW, Kind::Float(crate::types::FloatTy::F64), 2),
                    "Math.Min" => (BUILTIN_MATH_MIN, Kind::Float(crate::types::FloatTy::F64), 2),
                    "Math.Max" => (BUILTIN_MATH_MAX, Kind::Float(crate::types::FloatTy::F64), 2),
                    "Math.Iabs" => (BUILTIN_MATH_IABS, i64_kind, 1),
                    "Math.Imin" => (BUILTIN_MATH_IMIN, i64_kind, 2),
                    "Math.Imax" => (BUILTIN_MATH_IMAX, i64_kind, 2),
                    "Math.Pi" => (BUILTIN_MATH_PI, Kind::Float(crate::types::FloatTy::F64), 0),
                    "Math.Float64ToBits" => (
                        BUILTIN_FLOAT64_TO_BITS,
                        Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)),
                        1,
                    ),
                    "Math.Float64FromBits" => (
                        BUILTIN_FLOAT64_FROM_BITS,
                        Kind::Float(crate::types::FloatTy::F64),
                        1,
                    ),
                    "Math.Float32ToBits" => (
                        BUILTIN_FLOAT32_TO_BITS,
                        Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U32)),
                        1,
                    ),
                    "Math.Float32FromBits" => (
                        BUILTIN_FLOAT32_FROM_BITS,
                        Kind::Float(crate::types::FloatTy::F32),
                        1,
                    ),
                    "Crypto.Sha256" => (BUILTIN_CRYPTO_SHA256, Kind::Str, 1),
                    "Crypto.Sha1" => (BUILTIN_CRYPTO_SHA1, Kind::Str, 1),
                    "Crypto.Sha512" => (BUILTIN_CRYPTO_SHA512, Kind::Str, 1),
                    "Crypto.Sha1Hex" => (BUILTIN_CRYPTO_SHA1_HEX, Kind::Str, 1),
                    "Crypto.Sha256Hex" => (BUILTIN_CRYPTO_SHA256_HEX, Kind::Str, 1),
                    "Crypto.HmacSha256" => (BUILTIN_CRYPTO_HMAC_SHA256, Kind::Str, 2),
                    "Crypto.HmacSha256Hex" => (BUILTIN_CRYPTO_HMAC_SHA256_HEX, Kind::Str, 2),
                    "Crypto.Pbkdf2Sha256" => (BUILTIN_CRYPTO_PBKDF2_SHA256, Kind::Str, 3),
                    "Crypto.Pbkdf2Sha256Hex" => {
                        (BUILTIN_CRYPTO_PBKDF2_SHA256_HEX, Kind::Str, 3)
                    }
                    "Crypto.Base64Encode" => (BUILTIN_CRYPTO_BASE64_ENCODE, Kind::Str, 1),
                    "Crypto.Base64Decode" => (BUILTIN_CRYPTO_BASE64_DECODE, Kind::Str, 1),
                    "Crypto.HexDecode" => (BUILTIN_CRYPTO_HEX_DECODE, Kind::Str, 1),
                    "Compress.GzipBase64" => (BUILTIN_COMPRESS_GZIP_BASE64, Kind::Str, 1),
                    "Compress.GunzipBase64" => (BUILTIN_COMPRESS_GUNZIP_BASE64, Kind::Str, 1),
                    "Compress.ZlibBase64" => (BUILTIN_COMPRESS_ZLIB_BASE64, Kind::Str, 1),
                    "Compress.UnzlibBase64" => (BUILTIN_COMPRESS_UNZLIB_BASE64, Kind::Str, 1),
                    "Random.Int" => (BUILTIN_RANDOM_INT, i32_kind, 2),
                    "Random.Float" => (
                        BUILTIN_RANDOM_FLOAT,
                        Kind::Float(crate::types::FloatTy::F64),
                        0,
                    ),
                    "Fs.ReadToString" => (BUILTIN_FS_READ_TO_STRING, Kind::Str, 1),
                    "Fs.WriteString" => (BUILTIN_FS_WRITE_STRING, i64_kind, 2),
                    "Fs.Exists" => (BUILTIN_FS_EXISTS, Kind::Bool, 1),
                    "Fs.Remove" => (BUILTIN_FS_REMOVE, i64_kind, 1),
                    "Fs.CreateDirAll" => (BUILTIN_FS_CREATE_DIR_ALL, i64_kind, 1),
                    "Fs.ListDir" => (BUILTIN_FS_LIST_DIR, Kind::Ref, 1),
                    "Fs.Cwd" => (BUILTIN_FS_CWD, Kind::Str, 0),
                    "Fs.Canonicalize" => (BUILTIN_FS_CANONICALIZE, Kind::Str, 1),
                    "Os.Getenv" => (BUILTIN_OS_GETENV, Kind::Str, 1),
                    "Os.Args" => (BUILTIN_OS_ARGS, Kind::Ref, 0),
                    "Os.Platform" => (BUILTIN_OS_PLATFORM, Kind::Str, 0),
                    "Uuid.New" | "Uuid.V7" => (
                        if name == "Uuid.New" { BUILTIN_UUID_NEW } else { BUILTIN_UUID_V7 },
                        Kind::Str,
                        0,
                    ),
                    "Runtime.Version" => (BUILTIN_RUNTIME_VERSION, Kind::Str, 0),
                    "Runtime.Platform" => (BUILTIN_RUNTIME_PLATFORM, Kind::Ref, 0),
                    "Runtime.Cpu" => (BUILTIN_RUNTIME_CPU, Kind::Ref, 0),
                    "Runtime.Memory" => (BUILTIN_RUNTIME_MEMORY, Kind::Ref, 0),
                    "Runtime.Disks" => (BUILTIN_RUNTIME_DISKS, Kind::Ref, 0),
                    "Runtime.Gpus" => (BUILTIN_RUNTIME_GPUS, Kind::Ref, 0),
                    "Runtime.Info" => (BUILTIN_RUNTIME_INFO, Kind::Ref, 0),
                    "Log.Configure" => (BUILTIN_LOG_CONFIGURE, i64_kind, 4),
                    "Log.SetLevel" => (BUILTIN_LOG_SET_LEVEL, i64_kind, 1),
                    "Log.SetFormat" => (BUILTIN_LOG_SET_FORMAT, i64_kind, 1),
                    "Log.SetAppender" => (BUILTIN_LOG_SET_APPENDER, i64_kind, 1),
                    "Log.SetLogger" => (BUILTIN_LOG_SET_LOGGER, i64_kind, 1),
                    "Log.SetMaxLines" => (BUILTIN_LOG_SET_MAX_LINES, i64_kind, 1),
                    "Log.SetClock" => (BUILTIN_LOG_SET_CLOCK, i64_kind, 1),
                    "Log.Level" => (BUILTIN_LOG_LEVEL, Kind::Str, 0),
                    "Log.Flush" => (BUILTIN_LOG_FLUSH, i64_kind, 0),
                    "Log.InfoFields" => (BUILTIN_LOG_INFO_FIELDS, i64_kind, 2),
                    "Log.Event" => (BUILTIN_LOG_EVENT, i64_kind, 3),
                    _ => return None,
                };
                let ExprKind::Call { args, .. } = &expr.kind else {
                    return None;
                };
                if args.len() != expected_args {
                    return None;
                }
                let mut regs = Vec::with_capacity(args.len());
                for arg in args {
                    regs.push(self.expr(arg)?);
                }
                return self.emit_builtin_result(
                    dst,
                    kind,
                    builtin,
                    regs,
                    ret_kind,
                    expr.span,
                );
            }
            Res::Method { name } => {
                let (receiver, call_args) = call_receiver_and_args(expr)?;
                let receiver_ty = project.types.get(receiver.id as usize)?;
                let s_kind = Kind::Str;
                let i32_kind = Kind::Integer(Integer::Signed(IntTy::I32));
                let i64_kind = Kind::SIGNED64;
                if self.wbc_annotations&&u64_sequence_type(receiver_ty){
                    let recv=self.expr(receiver)?;
                    let uint=Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64));
                    let (builtin,args,ret)=match (name.as_str(),call_args){
                        ("Len",[]) => (BUILTIN_COLLECTION_LEN,vec![recv],i32_kind),
                        ("Get",[index]) => (crate::hybrid::bytecode::BUILTIN_U64_SEQ_GET,vec![recv,self.index_arg(index)?],uint),
                        ("Push"|"Add",[value]) => (crate::hybrid::bytecode::BUILTIN_U64_SEQ_PUSH,vec![recv,self.expr(value)?],i64_kind),
                        _=>return None,
                    };
                    return self.emit_builtin_result(dst,kind,builtin,args,ret,expr.span);
                }
                let i32_ptr = i32_kind;
                let _ = i32_ptr;
                if matches!(
                    receiver_ty,
                    Type::Rc(_)
                        | Type::Arc(_)
                        | Type::Weak(_)
                        | Type::Arena
                        | Type::ArenaRef(_)
                ) {
                    if name=="Get"&&call_args.is_empty(){if let Type::Rc(inner)=receiver_ty{if let Some(key)=self.shared_key(inner){let input=self.expr(receiver)?;self.emit(Op::GetSharedClassRc{dst,input,key:key.into_boxed_str(),span:expr.span})?;return Some(dst);}}}
                    let mut args = Vec::with_capacity(call_args.len() + 1);
                    args.push(receiver.clone());
                    args.extend_from_slice(call_args);
                    return self.ownership_call(name, &args, kind, expr.span);
                }
                if receiver_ty == &Type::Str {
                    let (builtin, argc, ret_kind) = match name.as_str() {
                        "Len" => (BUILTIN_STRING_LEN, 0, i32_kind),
                        "Contains" => (BUILTIN_STRING_CONTAINS, 1, Kind::Bool),
                        "StartsWith" => (BUILTIN_STRING_STARTS_WITH, 1, Kind::Bool),
                        "EndsWith" => (BUILTIN_STRING_ENDS_WITH, 1, Kind::Bool),
                        "Substr" => (BUILTIN_STRING_SUBSTR, 2, s_kind),
                        "Split" => (BUILTIN_STRING_SPLIT, 1, Kind::Ref),
                        "Trim" => (BUILTIN_STRING_TRIM, 0, s_kind),
                        "ToUpper" => (BUILTIN_STRING_TO_UPPER, 0, s_kind),
                        "ToLower" => (BUILTIN_STRING_TO_LOWER, 0, s_kind),
                        "ToInt" => (BUILTIN_STRING_TO_INT, 0, i32_kind),
                        "ToI64" => (BUILTIN_STRING_TO_I64, 0, i64_kind),
                        "ToF64" => {
                            (BUILTIN_STRING_TO_F64, 0, Kind::Float(crate::types::FloatTy::F64))
                        }
                        "Replace" => (BUILTIN_STRING_REPLACE, 2, s_kind),
                        "IndexOf" => (BUILTIN_STRING_INDEX_OF, 1, i32_kind),
                        "AsBytes" => (BUILTIN_STRING_AS_BYTES, 0, Kind::Ref),
                        _ => return None,
                    };
                    if call_args.len() != argc {
                        return None;
                    }
                    let receiver_reg = self.expr(receiver)?;
                    let mut regs = Vec::with_capacity(1 + argc);
                    regs.push(receiver_reg);
                    for arg in call_args {
                        regs.push(self.expr(arg)?);
                    }
                    return self.emit_builtin_result(
                        dst,
                        kind,
                        builtin,
                        regs,
                        ret_kind,
                        expr.span,
                    );
                }
                if self.wbc_annotations&&*receiver_ty==Type::TaskCompletionOwner{
                    use crate::hybrid::bytecode::*;
                    let r=self.expr(receiver)?;
                    let (builtin,args,ret)=match (name.as_str(),call_args){
                        ("Track",[slot,task])=>{let value=self.expr(slot)?;let slot=self.coerce_literal(slot,value,i64_kind)?;(BUILTIN_TASK_COMPLETION_TRACK,vec![r,slot,self.expr(task)?],Kind::Bool)},
                        ("WaitNext",[timeout])=>(BUILTIN_TASK_COMPLETION_WAIT,vec![r,self.index_arg(timeout)?],i64_kind),
                        ("Status",[slot])=>{let value=self.expr(slot)?;let slot=self.coerce_literal(slot,value,i64_kind)?;(BUILTIN_TASK_COMPLETION_STATUS,vec![r,slot],Kind::PayloadEnum)},
                        ("Ack",[slot])=>{let value=self.expr(slot)?;let slot=self.coerce_literal(slot,value,i64_kind)?;(BUILTIN_TASK_COMPLETION_ACK,vec![r,slot],Kind::Bool)},
                        ("Close",[])=>(BUILTIN_TASK_COMPLETION_CLOSE,vec![r],Kind::Bool),
                        _=>return None,
                    };
                    return self.emit_builtin_result(dst,kind,builtin,args,ret,expr.span);
                }
                if self.wbc_annotations&&task_list_type(receiver_ty){
                    use crate::hybrid::bytecode::*;
                    let r=self.expr(receiver)?;
                    let (builtin,args,ret)=match (name.as_str(),call_args){
                        ("Len",[])=>(BUILTIN_TASK_LIST_LEN,vec![r],i32_kind),
                        ("Push"|"Add",[v])=>(BUILTIN_TASK_LIST_PUSH,vec![r,self.expr(v)?],i64_kind),
                        ("Get",[i])=>(BUILTIN_TASK_LIST_GET,vec![r,self.index_arg(i)?],Kind::Ref),
                        ("Set",[i,v])=>(BUILTIN_TASK_LIST_SET,vec![r,self.index_arg(i)?,self.expr(v)?],i64_kind),
                        ("Pop",[])=>(BUILTIN_TASK_LIST_POP,vec![r],Kind::Ref),
                        ("Remove"|"RemoveAt",[i])=>(BUILTIN_TASK_LIST_REMOVE,vec![r,self.index_arg(i)?],Kind::Ref),
                        ("Clear",[])=>(BUILTIN_TASK_LIST_CLEAR,vec![r],i64_kind),
                        _=>return None,
                    };
                    return self.emit_builtin_result(dst,kind,builtin,args,ret,expr.span);
                }
                if self.local_rc_lists.calls.contains(&expr.id){
                    use crate::hybrid::bytecode::*;
                    let r=self.expr(receiver)?;
                    let (builtin,args,ret)=match (name.as_str(),call_args){
                        ("Push",[v])=>(BUILTIN_LOCAL_RC_LIST_PUSH,vec![r,self.expr(v)?],i64_kind),
                        ("Get",[i])=>(BUILTIN_LOCAL_RC_LIST_GET,vec![r,self.index_arg(i)?],Kind::Ref),
                        ("Len",[])=>(BUILTIN_LOCAL_RC_LIST_LEN,vec![r],i32_kind),
                        ("Clear",[])=>(BUILTIN_LOCAL_RC_LIST_CLEAR,vec![r],i64_kind),
                        ("Set",[i,v])=>(BUILTIN_LOCAL_RC_LIST_SET,vec![r,self.index_arg(i)?,self.expr(v)?],i64_kind),
                        _=>return None,
                    };
                    return self.emit_builtin_result(dst,kind,builtin,args,ret,expr.span);
                }
                if let Some(spec)=self.shared_collection_spec(receiver_ty){return self.shared_collection_call(receiver,call_args,dst,kind,spec,name,expr.span);}
                // 集合 / 字节串方法：按 receiver 与元素类型映射到 WBC 内置调用。
                match receiver_ty {
                    Type::Array(inner)
                    | Type::List(inner)
                    | Type::ReadOnlyList(inner) => {
                        if let Some(op) = crate::ir::ListRangeOp::from_method(name) {
                            use crate::hybrid::bytecode::{BUILTIN_LIST_INSERT_RANGE, BUILTIN_LIST_REMOVE_RANGE, BUILTIN_LIST_GET_RANGE, BUILTIN_LIST_LAST_INDEX_OF_BASE};
                            use crate::ir::ListRangeOp::*;
                            let lane = crate::ir::ListRangeLane::checked(inner)?;
                            if op.mutates() && matches!(receiver_ty, Type::ReadOnlyList(_)) { return None; }
                            let r = self.expr(receiver)?;
                            let (builtin, mut regs, result) = match op {
                                InsertRange if call_args.len() == 2 => (
                                    BUILTIN_LIST_INSERT_RANGE,
                                    vec![r, self.index_arg(&call_args[0])?, self.expr(&call_args[1])?], i64_kind),
                                RemoveRange | GetRange if call_args.len() == 2 => (
                                    if op == RemoveRange { BUILTIN_LIST_REMOVE_RANGE } else { BUILTIN_LIST_GET_RANGE },
                                    vec![r, self.index_arg(&call_args[0])?, self.index_arg(&call_args[1])?],
                                    if op == RemoveRange { i64_kind } else { Kind::Ref }),
                                LastIndexOf if call_args.len() == 1 => (
                                    BUILTIN_LIST_LAST_INDEX_OF_BASE + lane.needle_tag(),
                                    vec![r, self.expr(&call_args[0])?], i32_kind),
                                _ => return None,
                            };
                            let descriptor = self.reg(i32_kind)?;
                            self.emit(Op::Const(descriptor, i64::from(lane.code())))?;
                            regs.push(descriptor);
                            return self.emit_builtin_result(dst, kind, builtin, regs, result, expr.span);
                        }
                        let ops = ElemOps::of(inner)?;
                        let elem_kind = ops.kind();
                        let tag = ops.tag();
                        if matches!(name.as_str(), "Where" | "Map" | "Any" | "All" | "Count" | "First") {
                            let (builtin, ret_kind) = match name.as_str() {
                                "Where" if call_args.len() == 1 => {
                                    (BUILTIN_LINQ_WHERE_BASE + tag, Kind::Ref)
                                }
                                "Map" if call_args.len() == 1 => {
                                    let out_tag = match ty {
                                        Type::Array(out)
                                        | Type::List(out)
                                        | Type::ReadOnlyList(out) => ElemOps::of(out)?.tag(),
                                        _ => return None,
                                    };
                                    (BUILTIN_LINQ_MAP_BASE + tag * 5 + out_tag, Kind::Ref)
                                }
                                "Any" if call_args.len() == 1 => {
                                    (BUILTIN_LINQ_ANY_BASE + tag, Kind::Bool)
                                }
                                "All" if call_args.len() == 1 => {
                                    (BUILTIN_LINQ_ALL_BASE + tag, Kind::Bool)
                                }
                                "Count" if call_args.is_empty() => {
                                    (BUILTIN_LINQ_COUNT_BASE + tag, i32_kind)
                                }
                                "Count" if call_args.len() == 1 => {
                                    (BUILTIN_LINQ_COUNT_PRED_BASE + tag, i32_kind)
                                }
                                "First" if call_args.is_empty() => {
                                    (BUILTIN_LINQ_FIRST_BASE + tag, elem_kind)
                                }
                                "First" if call_args.len() == 1 => {
                                    (BUILTIN_LINQ_FIRST_PRED_BASE + tag, elem_kind)
                                }
                                _ => return None,
                            };
                            let r = self.expr(receiver)?;
                            if self.kinds[r.index()] != Kind::Ref {
                                return None;
                            }
                            let mut regs = vec![r];
                            if !call_args.is_empty() {
                                let callback = self.expr(&call_args[0])?;
                                if self.kinds[callback.index()] != Kind::Ref {
                                    return None;
                                }
                                regs.push(callback);
                            }
                            return self.emit_builtin_result(
                                dst,
                                kind,
                                builtin,
                                regs,
                                ret_kind,
                                expr.span,
                            );
                        }
                        let is_queue = false;
                        let _ = is_queue;
                        match name.as_str() {
                            "Len" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_COLLECTION_LEN,
                                    vec![r],
                                    i32_kind,
                                    expr.span,
                                );
                            }
                            "Push" | "Add" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    ops.push(),
                                    vec![r, v],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            "Pop" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, ops.pop(), vec![r], elem_kind, expr.span,
                                );
                            }
                            "Get" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let idx = self.index_arg(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst, kind, ops.get(), vec![r, idx], elem_kind, expr.span,
                                );
                            }
                            "Set" if call_args.len() == 2 => {
                                let r = self.expr(receiver)?;
                                let idx = self.index_arg(&call_args[0])?;
                                let v = self.expr(&call_args[1])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    ops.set(),
                                    vec![r, idx, v],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            "Insert" if call_args.len() == 2 => {
                                let r = self.expr(receiver)?;
                                let idx = self.index_arg(&call_args[0])?;
                                let v = self.expr(&call_args[1])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    ops.insert(),
                                    vec![r, idx, v],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            "Remove" | "RemoveAt" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let idx = self.index_arg(&call_args[0])?;
                                let builtin = match ops {
                                    ElemOps::Ref | ElemOps::InlineSum => BUILTIN_SEQ_SUM_REMOVE_AT,
                                    ElemOps::I32 => BUILTIN_SEQ_REMOVE_AT_I32,
                                    ElemOps::I64 => BUILTIN_SEQ_REMOVE_AT_I64,
                                    ElemOps::F32 | ElemOps::F64 => BUILTIN_SEQ_REMOVE_AT_F64,
                                    ElemOps::Bool => BUILTIN_SEQ_REMOVE_AT_BOOL,
                                };
                                return self.emit_builtin_result(
                                    dst, kind, builtin,
                                    vec![r, idx], elem_kind, expr.span,
                                );
                            }
                            "AddRange" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let other = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_SUM_ADD_RANGE,
                                    vec![r, other], i64_kind, expr.span,
                                );
                            }
                            "Fill" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                let builtin = match ops {
                                    ElemOps::Ref | ElemOps::InlineSum => BUILTIN_SEQ_SUM_FILL,
                                    ElemOps::I32 => BUILTIN_SEQ_FILL_I32,
                                    ElemOps::I64 => BUILTIN_SEQ_FILL_I64,
                                    ElemOps::F32 | ElemOps::F64 => BUILTIN_SEQ_FILL_F64,
                                    ElemOps::Bool => BUILTIN_SEQ_FILL_BOOL,
                                };
                                return self.emit_builtin_result(
                                    dst, kind, builtin,
                                    vec![r, v], i64_kind, expr.span,
                                );
                            }
                            "Truncate" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let idx = self.index_arg(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_SUM_TRUNCATE,
                                    vec![r, idx], i64_kind, expr.span,
                                );
                            }
                            "Swap" if call_args.len() == 2 => {
                                let r = self.expr(receiver)?;
                                let a = self.index_arg(&call_args[0])?;
                                let b = self.index_arg(&call_args[1])?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_SUM_SWAP,
                                    vec![r, a, b], i64_kind, expr.span,
                                );
                            }
                            "Reverse" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_SUM_REVERSE,
                                    vec![r], i64_kind, expr.span,
                                );
                            }
                            "IsEmpty" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_IS_EMPTY,
                                    vec![r], Kind::Bool, expr.span,
                                );
                            }
                            "Last" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                let builtin = match ops {
                                    ElemOps::InlineSum | ElemOps::Ref => BUILTIN_SEQ_SUM_LAST,
                                    ElemOps::I32 => BUILTIN_SEQ_LAST_I32,
                                    ElemOps::I64 => BUILTIN_SEQ_LAST_I64,
                                    ElemOps::F32 | ElemOps::F64 => BUILTIN_SEQ_LAST_F64,
                                    ElemOps::Bool => BUILTIN_SEQ_LAST_BOOL,
                                };
                                return self.emit_builtin_result(
                                    dst, kind, builtin,
                                    vec![r], elem_kind, expr.span,
                                );
                            }
                            "Contains" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    ops.contains(),
                                    vec![r, v],
                                    Kind::Bool,
                                    expr.span,
                                );
                            }
                            "IndexOf" | "CountOf" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                let builtin = match (ops, name.as_str()) {
                                    (ElemOps::InlineSum | ElemOps::Ref, "IndexOf") =>
                                        BUILTIN_SEQ_SUM_INDEX_OF,
                                    (ElemOps::InlineSum | ElemOps::Ref, _) =>
                                        BUILTIN_SEQ_SUM_COUNT_OF,
                                    (ElemOps::I32, "IndexOf") => BUILTIN_SEQ_INDEX_OF_I32,
                                    (ElemOps::I32, _) => BUILTIN_SEQ_COUNT_OF_I32,
                                    (ElemOps::I64, "IndexOf") => BUILTIN_SEQ_INDEX_OF_I64,
                                    (ElemOps::I64, _) => BUILTIN_SEQ_COUNT_OF_I64,
                                    (ElemOps::F32 | ElemOps::F64, "IndexOf") => BUILTIN_SEQ_INDEX_OF_F64,
                                    (ElemOps::F32 | ElemOps::F64, _) => BUILTIN_SEQ_COUNT_OF_F64,
                                    (ElemOps::Bool, "IndexOf") => BUILTIN_SEQ_INDEX_OF_BOOL,
                                    (ElemOps::Bool, _) => BUILTIN_SEQ_COUNT_OF_BOOL,
                                };
                                return self.emit_builtin_result(
                                    dst, kind, builtin, vec![r, v], i32_kind, expr.span,
                                );
                            }
                            "RemoveValue" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                let builtin = match ops {
                                    ElemOps::Ref | ElemOps::InlineSum => BUILTIN_SEQ_SUM_REMOVE_VALUE,
                                    ElemOps::I32 => BUILTIN_SEQ_REMOVE_VALUE_I32,
                                    ElemOps::I64 => BUILTIN_SEQ_REMOVE_VALUE_I64,
                                    ElemOps::F32 | ElemOps::F64 => BUILTIN_SEQ_REMOVE_VALUE_F64,
                                    ElemOps::Bool => BUILTIN_SEQ_REMOVE_VALUE_BOOL,
                                };
                                return self.emit_builtin_result(
                                    dst, kind, builtin,
                                    vec![r, v], Kind::Bool, expr.span,
                                );
                            }
                            "Clear" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_COLLECTION_CLEAR,
                                    vec![r],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            "Join" if call_args.len() == 1 && matches!(**inner, Type::Str) => {
                                let r = self.expr(receiver)?;
                                let sep = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_SEQ_JOIN_REF,
                                    vec![r, sep],
                                    s_kind,
                                    expr.span,
                                );
                            }
                            _ => return None,
                        }
                    }
                    Type::Queue(inner) => {
                        let ops = ElemOps::of(inner)?;
                        let elem_kind = ops.kind();
                        if let Some(op) = crate::ir::QueueFallbackOp::from_method(name) {
                            use crate::hybrid::bytecode::*;
                            if !crate::ir::QueueFallbackOp::supports(inner) || call_args.len() != 1 { return None; }
                            let base = if op.removes() { BUILTIN_QUEUE_DEQUEUE_OR_BASE } else { BUILTIN_QUEUE_PEEK_OR_BASE };
                            let r = self.expr(receiver)?;
                            let fallback = self.expr(&call_args[0])?;
                            return self.emit_builtin_result(dst, kind, base + ops.tag(), vec![r, fallback], elem_kind, expr.span);
                        }
                        match name.as_str() {
                            "IsEmpty" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_IS_EMPTY, vec![r], Kind::Bool, expr.span,
                                );
                            }
                            "Len" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_COLLECTION_LEN,
                                    vec![r],
                                    i32_kind,
                                    expr.span,
                                );
                            }
                            "Push" | "Enqueue" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    ops.push(),
                                    vec![r, v],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            "Pop" | "Dequeue" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, ops.pop(), vec![r], elem_kind, expr.span,
                                );
                            }
                            "Peek" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                let idx = self.reg(i32_kind)?;
                                self.emit(Op::Const(idx, 0))?;
                                return self.emit_builtin_result(
                                    dst, kind, ops.get(), vec![r, idx], elem_kind, expr.span,
                                );
                            }
                            "Clear" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_COLLECTION_CLEAR,
                                    vec![r],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            _ => return None,
                        }
                    }
                    Type::Bytes => match name.as_str() {
                        "Len" if call_args.is_empty() => {
                            let r = self.expr(receiver)?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_BYTES_LEN, vec![r], i32_kind, expr.span,
                            );
                        }
                        "Get" if call_args.len() == 1 => {
                            let r = self.expr(receiver)?;
                            let idx = self.index_arg(&call_args[0])?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_BYTES_GET, vec![r, idx], i32_kind, expr.span,
                            );
                        }
                        "Set" if call_args.len() == 2 => {
                            let r = self.expr(receiver)?;
                            let idx = self.index_arg(&call_args[0])?;
                            let v = self.expr(&call_args[1])?;
                            return self.emit_builtin_result(
                                dst,
                                kind,
                                BUILTIN_BYTES_SET,
                                vec![r, idx, v],
                                i64_kind,
                                expr.span,
                            );
                        }
                        "Slice" if call_args.len() == 2 => {
                            let r = self.expr(receiver)?;
                            let start = self.index_arg(&call_args[0])?;
                            let end = self.index_arg(&call_args[1])?;
                            return self.emit_builtin_result(
                                dst,
                                kind,
                                BUILTIN_BYTES_SLICE,
                                vec![r, start, end],
                                Kind::Ref,
                                expr.span,
                            );
                        }
                        "Clear" if call_args.is_empty() => {
                            let r = self.expr(receiver)?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_BYTES_CLEAR, vec![r], i64_kind, expr.span,
                            );
                        }
                        "View" if call_args.is_empty() => {
                            let r = self.expr(receiver)?;
                            return self.emit_builtin_result(
                                dst, kind, BUILTIN_BYTES_VIEW, vec![r], Kind::Ref, expr.span,
                            );
                        }
                        "AsString" if call_args.is_empty() => {
                            let r = self.expr(receiver)?;
                            return self.emit_builtin_result(
                                dst,
                                kind,
                                BUILTIN_BYTES_AS_STRING,
                                vec![r],
                                s_kind,
                                expr.span,
                            );
                        }
                        _ => return None,
                    },
                    Type::MemView => {
                        let (builtin, argc, ret_kind) = match name.as_str() {
                            "Len" => (BUILTIN_MEMVIEW_LEN, 0, i32_kind),
                            "Get" => (BUILTIN_MEMVIEW_GET, 1, i32_kind),
                            "Set" => (BUILTIN_MEMVIEW_SET, 2, i64_kind),
                            "Sub" => (BUILTIN_MEMVIEW_SUB, 2, Kind::Ref),
                            "AsString" => (BUILTIN_MEMVIEW_AS_STRING, 0, s_kind),
                            _ => return None,
                        };
                        if call_args.len() != argc {
                            return None;
                        }
                        let receiver_reg = self.expr(receiver)?;
                        let mut regs = Vec::with_capacity(1 + argc);
                        regs.push(receiver_reg);
                        for arg in call_args {
                            regs.push(self.expr(arg)?);
                        }
                        return self.emit_builtin_result(
                            dst, kind, builtin, regs, ret_kind, expr.span,
                        );
                    }
                    Type::Json => {
                        let (builtin, argc, ret_kind) = match name.as_str() {
                            "Get" => (BUILTIN_JSON_GET, 1, Kind::Ref),
                            "Stringify" => (BUILTIN_JSON_STRINGIFY, 0, s_kind),
                            "Pretty" => (BUILTIN_JSON_PRETTY, 0, s_kind),
                            "AsString" => (BUILTIN_JSON_AS_STRING, 0, s_kind),
                            "AsI64" => (BUILTIN_JSON_AS_I64, 0, i64_kind),
                            "AsF64" => (
                                BUILTIN_JSON_AS_F64,
                                0,
                                Kind::Float(crate::types::FloatTy::F64),
                            ),
                            "AsBool" => (BUILTIN_JSON_AS_BOOL, 0, Kind::Bool),
                            "Type" | "TypeName" => (BUILTIN_JSON_TYPE, 0, s_kind),
                            "Len" => (BUILTIN_JSON_LEN, 0, i32_kind),
                            "Keys" => (BUILTIN_JSON_KEYS, 0, Kind::Ref),
                            "Has" => (BUILTIN_JSON_HAS, 1, Kind::Bool),
                            "Set" => (BUILTIN_JSON_SET, 2, i64_kind),
                            "Push" => (BUILTIN_JSON_PUSH, 1, i64_kind),
                            "Put" => (BUILTIN_JSON_PUT, 2, i64_kind),
                            "Remove" => (BUILTIN_JSON_REMOVE, 1, i64_kind),
                            _ => return None,
                        };
                        if call_args.len() != argc {
                            return None;
                        }
                        let receiver_reg = self.expr(receiver)?;
                        let mut regs = Vec::with_capacity(1 + argc);
                        regs.push(receiver_reg);
                        for arg in call_args {
                            regs.push(self.expr(arg)?);
                        }
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            builtin,
                            regs,
                            ret_kind,
                            expr.span,
                        );
                    }
                    Type::Map(key_ty, value_ty) | Type::ReadOnlyMap(key_ty, value_ty) => {
                        let key_ops = ElemOps::of(key_ty)?;
                        let value_ops = ElemOps::of(value_ty)?;
                        let value_kind = Kind::of(value_ty)?;
                        let combo = key_ops.tag() * 5 + value_ops.tag();
                        if let Some(op) = crate::ir::MapConditionalOp::from_method(name) {
                            use crate::hybrid::bytecode::*;
                            use crate::ir::MapConditionalOp::*;
                            if !matches!(receiver_ty, Type::Map(_, _))
                                || !crate::ir::MapConditionalOp::supports(key_ty, value_ty)
                                || call_args.len() != if op.has_value() { 2 } else { 1 }
                            { return None; }
                            let base = match op {
                                AddIfAbsent => BUILTIN_MAP_ADD_IF_ABSENT_BASE,
                                ReplaceIfPresent => BUILTIN_MAP_REPLACE_IF_PRESENT_BASE,
                                RemoveIfPresent => BUILTIN_MAP_REMOVE_IF_PRESENT_BASE,
                                GetOrInsert => BUILTIN_MAP_GET_OR_INSERT_BASE,
                            };
                            let r = self.expr(receiver)?;
                            let k = self.expr(&call_args[0])?;
                            let mut regs = vec![r, k];
                            if op.has_value() { regs.push(self.expr(&call_args[1])?); }
                            return self.emit_builtin_result(
                                dst, kind, base + combo, regs,
                                if op.returns_value() { value_kind } else { Kind::Bool }, expr.span,
                            );
                        }
                        match name.as_str() {
                            "Len" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_COLLECTION_LEN, vec![r], i32_kind, expr.span,
                                );
                            }
                            "Set" if call_args.len() == 2 => {
                                let r = self.expr(receiver)?;
                                let k = self.expr(&call_args[0])?;
                                let v = self.expr(&call_args[1])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_MAP_SET_BASE + combo,
                                    vec![r, k, v],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            "IsEmpty" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_IS_EMPTY, vec![r], Kind::Bool, expr.span,
                                );
                            }
                            "Get" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let k = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_MAP_GET_BASE + combo,
                                    vec![r, k],
                                    value_kind,
                                    expr.span,
                                );
                            }
                            "GetOr" if call_args.len() == 2 => {
                                let r = self.expr(receiver)?;
                                let k = self.expr(&call_args[0])?;
                                let f = self.expr(&call_args[1])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_MAP_GETOR_BASE + combo,
                                    vec![r, k, f],
                                    value_kind,
                                    expr.span,
                                );
                            }
                            "Has" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let k = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_MAP_HAS_BASE + combo,
                                    vec![r, k],
                                    Kind::Bool,
                                    expr.span,
                                );
                            }
                            "Remove" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let k = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_MAP_REMOVE_BASE + combo,
                                    vec![r, k],
                                    value_kind,
                                    expr.span,
                                );
                            }
                            "Clear" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_COLLECTION_CLEAR, vec![r], i64_kind, expr.span,
                                );
                            }
                            "Keys" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_MAP_KEYS_REF, vec![r], Kind::Ref, expr.span,
                                );
                            }
                            "Values" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_MAP_VALUES_REF, vec![r], Kind::Ref, expr.span,
                                );
                            }
                            _ => return None,
                        }
                    }
                    Type::Set(inner) | Type::ReadOnlySet(inner) => {
                        let elem_ops = ElemOps::of(inner)?;
                        let tag = elem_ops.tag();
                        if let Some(op) = crate::ir::SetBulkOp::from_method(name) {
                            use crate::hybrid::bytecode::*;
                            use crate::ir::SetBulkOp::*;
                            if !crate::ir::SetBulkOp::supports(inner) || call_args.len() != 1
                                || (op.mutates() && matches!(receiver_ty, Type::ReadOnlySet(_))) { return None; }
                            let base = match op {
                                AddRange => BUILTIN_SET_ADD_RANGE_BASE,
                                RemoveRange => BUILTIN_SET_REMOVE_RANGE_BASE,
                                Union => BUILTIN_SET_UNION_BASE,
                                Intersection => BUILTIN_SET_INTERSECTION_BASE,
                            };
                            let r = self.expr(receiver)?;
                            let other = self.expr(&call_args[0])?;
                            return self.emit_builtin_result(dst, kind, base + tag, vec![r, other], if op.mutates() { i32_kind } else { Kind::Ref }, expr.span);
                        }
                        match name.as_str() {
                            "Len" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_COLLECTION_LEN, vec![r], i32_kind, expr.span,
                                );
                            }
                            "IsEmpty" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SEQ_IS_EMPTY, vec![r], Kind::Bool, expr.span,
                                );
                            }
                            "Add" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_SET_ADD_BASE + tag,
                                    vec![r, v],
                                    Kind::Bool,
                                    expr.span,
                                );
                            }
                            "Has" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_SET_HAS_BASE + tag,
                                    vec![r, v],
                                    Kind::Bool,
                                    expr.span,
                                );
                            }
                            "Remove" if call_args.len() == 1 => {
                                let r = self.expr(receiver)?;
                                let v = self.expr(&call_args[0])?;
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_SET_REMOVE_BASE + tag,
                                    vec![r, v],
                                    Kind::Bool,
                                    expr.span,
                                );
                            }
                            "Clear" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_COLLECTION_CLEAR, vec![r], i64_kind, expr.span,
                                );
                            }
                            "Values" if call_args.is_empty() => {
                                let r = self.expr(receiver)?;
                                return self.emit_builtin_result(
                                    dst, kind, BUILTIN_SET_VALUES_REF, vec![r], Kind::Ref, expr.span,
                                );
                            }
                            _ => return None,
                        }
                    }
                    Type::Channel(inner) => {
                        let receiver = self.expr(receiver)?;
                        if self.kinds[receiver.index()] != Kind::Ref {
                            return None;
                        }
                        let elem_kind = Kind::of(inner)?;
                        let (send, try_send, receive, receive_or) = match elem_kind {
                            Kind::Ref | Kind::Str => (
                                BUILTIN_CHANNEL_SEND_REF,
                                BUILTIN_CHANNEL_TRY_SEND_REF,
                                BUILTIN_CHANNEL_RECEIVE_REF,
                                BUILTIN_CHANNEL_RECEIVE_OR_REF,
                            ),
                            Kind::Integer(Integer::Signed(
                                IntTy::I8 | IntTy::I16 | IntTy::I32,
                            )) => (
                                BUILTIN_CHANNEL_SEND_I32,
                                BUILTIN_CHANNEL_TRY_SEND_I32,
                                BUILTIN_CHANNEL_RECEIVE_I32,
                                BUILTIN_CHANNEL_RECEIVE_OR_I32,
                            ),
                            Kind::Integer(Integer::Unsigned(
                                crate::types::UIntTy::U8
                                | crate::types::UIntTy::U16
                                | crate::types::UIntTy::U32,
                            )) => (
                                BUILTIN_CHANNEL_SEND_U32,
                                BUILTIN_CHANNEL_TRY_SEND_U32,
                                BUILTIN_CHANNEL_RECEIVE_I32,
                                BUILTIN_CHANNEL_RECEIVE_OR_I32,
                            ),
                            Kind::Integer(Integer::Unsigned(crate::types::UIntTy::U64)) => (
                                BUILTIN_CHANNEL_SEND_U64,
                                BUILTIN_CHANNEL_TRY_SEND_U64,
                                BUILTIN_CHANNEL_RECEIVE_I64,
                                BUILTIN_CHANNEL_RECEIVE_OR_I64,
                            ),
                            Kind::Integer(_) => (
                                BUILTIN_CHANNEL_SEND_I64,
                                BUILTIN_CHANNEL_TRY_SEND_I64,
                                BUILTIN_CHANNEL_RECEIVE_I64,
                                BUILTIN_CHANNEL_RECEIVE_OR_I64,
                            ),
                            Kind::Float(_) => (
                                BUILTIN_CHANNEL_SEND_F64,
                                BUILTIN_CHANNEL_TRY_SEND_F64,
                                BUILTIN_CHANNEL_RECEIVE_F64,
                                BUILTIN_CHANNEL_RECEIVE_OR_F64,
                            ),
                            Kind::Bool => (
                                BUILTIN_CHANNEL_SEND_BOOL,
                                BUILTIN_CHANNEL_TRY_SEND_BOOL,
                                BUILTIN_CHANNEL_RECEIVE_BOOL,
                                BUILTIN_CHANNEL_RECEIVE_OR_BOOL,
                            ),
                            _ => return None,
                        };
                        match name.as_str() {
                            "Send" | "SendBlocking" | "TrySend" => {
                                let [value_expr] = call_args else { return None; };
                                let value = self.expr(value_expr)?;
                                let value = self.coerce_literal(value_expr, value, elem_kind)?;
                                if self.kinds[value.index()] != elem_kind {
                                    return None;
                                }
                                let (builtin, ret_kind) = if name == "TrySend" {
                                    (try_send, Kind::Bool)
                                } else {
                                    (send, i64_kind)
                                };
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    builtin,
                                    vec![receiver, value],
                                    ret_kind,
                                    expr.span,
                                );
                            }
                            "Receive" | "Recv" if call_args.is_empty() => {
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    receive,
                                    vec![receiver],
                                    elem_kind,
                                    expr.span,
                                );
                            }
                            "TryReceive" | "TryRecv" if call_args.is_empty() => {
                                if kind != Kind::Ref {
                                    return None;
                                }
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_CHANNEL_TRY_RECEIVE_ANY,
                                    vec![receiver],
                                    Kind::Ref,
                                    expr.span,
                                );
                            }
                            "ReceiveOr" => {
                                let [fallback_expr] = call_args else { return None; };
                                let fallback = self.expr(fallback_expr)?;
                                let fallback = self.coerce_literal(fallback_expr, fallback, elem_kind)?;
                                if self.kinds[fallback.index()] != elem_kind {
                                    return None;
                                }
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    receive_or,
                                    vec![receiver, fallback],
                                    elem_kind,
                                    expr.span,
                                );
                            }
                            "TryReceiveOption" if call_args.is_empty() => {
                                let builtin = match inner.as_ref() {
                                    Type::Int(IntTy::I64) => {
                                        BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_I64
                                    }
                                    Type::UInt(crate::types::UIntTy::U64) => {
                                        BUILTIN_CHANNEL_TRY_RECEIVE_OPTION_U64
                                    }
                                    _ => return None,
                                };
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    builtin,
                                    vec![receiver],
                                    Kind::InlineSum,
                                    expr.span,
                                );
                            }
                            "Capacity" if call_args.is_empty() => {
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_CHANNEL_CAPACITY,
                                    vec![receiver],
                                    i32_kind,
                                    expr.span,
                                );
                            }
                            "Closed" | "IsClosed" | "IsClosedForSend"
                            | "IsClosedForReceive" if call_args.is_empty() => {
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_CHANNEL_CLOSED,
                                    vec![receiver],
                                    Kind::Bool,
                                    expr.span,
                                );
                            }
                            "Len" | "Size" if call_args.is_empty() => {
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_CHANNEL_LENGTH,
                                    vec![receiver],
                                    i32_kind,
                                    expr.span,
                                );
                            }
                            "Close" if call_args.is_empty() => {
                                return self.emit_builtin_result(
                                    dst,
                                    kind,
                                    BUILTIN_CHANNEL_CLOSE,
                                    vec![receiver],
                                    i64_kind,
                                    expr.span,
                                );
                            }
                            _ => return None,
                        }
                    }
                    Type::Task | Type::AsyncTask(_) => {
                        if !call_args.is_empty() {
                            return None;
                        }
                        let receiver = self.expr(receiver)?;
                        if self.kinds[receiver.index()] != Kind::Ref {
                            return None;
                        }
                        let builtin = match name.as_str() {
                            "Cancel" => BUILTIN_TASK_CANCEL,
                            "Join" | "Await" => BUILTIN_TASK_JOIN,
                            "IsDone" => BUILTIN_TASK_IS_DONE,
                            "IsCancelled" => BUILTIN_TASK_IS_CANCELLED,
                            "IsCompleted" => BUILTIN_TASK_IS_COMPLETED,
                            "IsFailed" => BUILTIN_TASK_IS_FAILED,
                            _ => return None,
                        };
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            builtin,
                            vec![receiver],
                            Kind::Bool,
                            expr.span,
                        );
                    }
                    Type::Cancellation => {
                        if !call_args.is_empty() {
                            return None;
                        }
                        let receiver = self.expr(receiver)?;
                        if self.kinds[receiver.index()] != Kind::Ref {
                            return None;
                        }
                        let (builtin, ret) = match name.as_str() {
                            "Cancel" => (BUILTIN_CANCEL_CANCEL, i64_kind),
                            "IsCancelled" => (BUILTIN_CANCEL_IS_CANCELLED, Kind::Bool),
                            "ThrowIfCancelled" => (BUILTIN_CANCEL_THROW_IF_CANCELLED, i64_kind),
                            _ => return None,
                        };
                        return self.emit_builtin_result(
                            dst,
                            kind,
                            builtin,
                            vec![receiver],
                            ret,
                            expr.span,
                        );
                    }
                    _ => return None,
                }
            }
            Res::ScopedCallableCall{signature}=>{
                let ExprKind::Call{callee,args}=&expr.kind else{return None;};
                if !args.is_empty(){return None;}
                let result=Kind::of(&signature.result().ty())?;
                let widened=if kind==result{None}else if kind==Kind::SIGNED64&&result==Kind::Integer(Integer::Signed(IntTy::I32)){Some(self.reg(result)?)}else{return None;};
                let target=self.expr(callee)?;if self.kinds[target.index()]!=Kind::Ref{return None;}
                self.emit(Op::ScopedCallableCall{dst:widened.unwrap_or(dst),target,signature:*signature,span:expr.span})?;
                if let Some(input)=widened{self.emit(Op::CastInteger{dst,input})?;}return Some(dst);
            }
            Res::DelegateCall {signature}=>{
                let ExprKind::Call{callee,args}=&expr.kind else{return None;};
                if args.len()!=signature.arity() as usize{return None;}
                let ret=Kind::of(&signature.ret().ty())?;
                let widened=if ret==kind{None}else if kind==Kind::SIGNED64&&ret==Kind::Integer(Integer::Signed(IntTy::I32)){Some(self.reg(ret)?)}else{return None;};
                let target=self.expr(callee)?;if self.kinds[target.index()]!=Kind::Ref{return None;}
                let mut values=Vec::new();for (arg,scalar) in args.iter().zip(signature.params()){let value=self.expr(arg)?;values.push(self.coerce_literal(arg,value,Kind::of(&scalar.ty())?)?);}
                self.emit(Op::DelegateCall{dst:widened.unwrap_or(dst),target,args:values.into_boxed_slice(),signature:*signature,span:expr.span})?;
                if let Some(input)=widened{self.emit(Op::CastInteger{dst,input})?;}return Some(dst);
            }
            Res::Extension { module, name } => {
                let ExprKind::Call { callee, args } = &expr.kind else {
                    return None;
                };
                let ExprKind::Field { base, .. } = &callee.kind else {
                    return None;
                };
                let target = project.functions.get(&format!("m{module}::{name}"))?;
                let (params, ret) = self.target_signature(target)?;
                if params.len() != args.len() + 1 {
                    return None;
                }
                let widened = if ret == kind {
                    None
                } else if kind == Kind::SIGNED64
                    && ret == Kind::Integer(Integer::Signed(IntTy::I32))
                {
                    Some(self.reg(ret)?)
                } else {
                    return None;
                };
                let receiver = self.expr(base)?;
                let receiver = self.coerce_kind(receiver, params[0])?;
                let mut regs = Vec::with_capacity(1 + args.len());
                regs.push(receiver);
                for (arg, expected) in args.iter().zip(params[1..].iter()) {
                    let reg = self.expr(arg)?;
                    let reg = self.coerce_literal(arg, reg, *expected)?;
                    regs.push(reg);
                }
                let result_reg = widened.unwrap_or(dst);
                self.emit(Op::Call {
                    dst: result_reg,
                    module: *module,
                    name: name.clone().into_boxed_str(),
                    args: regs.into_boxed_slice(),
                    source_file: None,
                    span: expr.span,
                })?;
                if let Some(tmp) = widened {
                    self.emit(Op::CastInteger { dst, input: tmp })?;
                }
                return Some(dst);
            }
            Res::Fn { .. } => {
                let call = Call::lower(expr, resolution)?;
                let CallTarget::Function {
                    module,
                    name,
                    is_extern,
                } = call.target
                else {
                    return None;
                };
                let target = project.functions.get(&format!("m{module}::{name}"))?;
                // This exact declaration has no emitted method or dynamic
                // target. Transfer the evaluated optional owner locally just
                // as its ordinary parameter-bind/return would have done.
                if self.wbc_annotations && super::wbc_unused_rc_option_identity(project, target) {
                    let ExprKind::Call { callee, .. } = &expr.kind else { return None; };
                    let [arg] = call.arguments() else { return None; };
                    if is_extern || module != self.module
                        || !matches!(&callee.kind, ExprKind::Ident(callee_name) if callee_name == name)
                        || project.types.get(arg.id as usize) != Some(&target.params[0].1)
                        || ty != &target.ret || kind != Kind::InlineSum { return None; }
                    let input = self.expr(arg)?;
                    if self.kinds[input.index()] != Kind::InlineSum { return None; }
                    self.emit(Op::Copy(dst, input))?;
                    self.owner_op(BUILTIN_OWNER_BIND, dst, expr.span)?;
                    self.owner_op(crate::hybrid::bytecode::BUILTIN_OWNER_DEMOTE_TEMP, dst, expr.span)?;
                    return Some(dst);
                }
                if target.is_async
                    && (target.ret == Type::Void
                        || matches!(
                            target.ret,
                            Type::Int(IntTy::I8 | IntTy::I16 | IntTy::I32 | IntTy::I64)
                                | Type::UInt(crate::types::UIntTy::U8 | crate::types::UIntTy::U16 | crate::types::UIntTy::U32 | crate::types::UIntTy::U64)
                                | Type::Bool
                                | Type::Float(crate::types::FloatTy::F32 | crate::types::FloatTy::F64)
                        ))
                {
                    if !kind_same(kind, Kind::Ref) {
                        return None;
                    }
                    let func = self.reg(Kind::Ref)?;
                    self.emit(Op::FnRef {
                        dst: func,
                        module,
                        name: name.into(),
                        span: expr.span,
                    })?;
                    let mut args = Vec::with_capacity(call.arguments().len());
                    for arg in call.arguments() {
                        args.push(self.expr(arg)?);
                    }
                    self.emit(Op::TaskLaunch {
                        dst,
                        func,
                        args: args.into_boxed_slice(),
                        token: None,
                        detached: false,
                        pair_wait: false,
                        resumable: true,
                        span: expr.span,
                    })?;
                    return Some(dst);
                }
                let (params, ret) = if is_extern {
                    let params = target
                        .params
                        .iter()
                        .map(|(_, ty)| Kind::of(ty))
                        .collect::<Option<Vec<_>>>()?;
                    (params, Kind::of(&target.ret)?)
                } else if self.wbc_annotations {
                    super::wbc_class_mut_signature(project,target).or_else(||self.target_signature(target))?
                } else {
                    self.target_signature(target)?
                };
                if params.len() != call.arguments().len() {
                    return None;
                }
                let widened = if ret == kind {
                    None
                } else if kind == Kind::SIGNED64
                    && ret == Kind::Integer(Integer::Signed(IntTy::I32))
                {
                    Some(self.reg(ret)?)
                } else {
                    return None;
                };
                let args = call
                    .operands()
                    .map(|arg| self.expr(arg))
                    .collect::<Option<Vec<_>>>()?;
                if self.wbc_annotations&&crate::ir::wbc_class_take_formals(project,target){
                    if !self.scoped_classes.take_calls.contains(&expr.id){return None;}
                    let slot=*target.take_params.first()?;let value=call.arguments().get(slot)?;
                    if let ExprKind::Ident(name)=&value.kind{
                        let root=self.local(name)?;let snapshot=*args.get(slot)?;
                        // Checked identifier evaluation copies the lexical binding
                        // to an expression snapshot. The last argument must be
                        // exactly that copy, not an erased or arbitrary Ref.
                        if self.kinds[root.index()]!=Kind::Ref||self.kinds[snapshot.index()]!=Kind::Ref
                            ||!matches!(self.ops.last(),Some(Op::Copy(dst,src)) if *dst==snapshot&&*src==root){return None;}
                        let mut found=false;
                        for owners in &mut self.owners{if let Some(index)=owners.iter().position(|(reg,kind)|*reg==root&&*kind==LexicalOwner::Class){if found{return None;}found=true;owners.remove(index);}}
                        // Taken formal is already an owned frame root, not a
                        // declaration cleanup row. The VM frame retires it.
                        if !found&&!self.scoped_classes.take_formals.contains(&root.index()){return None;}
                    }else if !matches!(value.kind,ExprKind::StructLit{..})||!self.scoped_classes.constructors.contains_key(&value.id){return None;}
                }
                let source_file = match &expr.kind {
                    ExprKind::Call { callee, .. } => match &callee.kind {
                        ExprKind::Field { base, name: member } if member == name => {
                            match &base.kind {
                                ExprKind::Ident(alias)
                                    if source_file_call_matches(
                                        project,
                                        self.module,
                                        module,
                                        alias,
                                        name,
                                    ) =>
                                {
                                    Some((self.module, alias.as_str().into()))
                                }
                                _ => None,
                            }
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let result_reg = widened.unwrap_or(dst);
                self.emit(Op::Call {
                    dst: result_reg,
                    module,
                    name: name.into(),
                    args: args.into_boxed_slice(),
                    source_file,
                    span: expr.span,
                })?;
                if let Some(tmp) = widened {
                    self.emit(Op::CastInteger { dst, input: tmp })?;
                }
                return Some(dst);
            }
            _ => return None,
        };
        self.emit(op)?;
        Some(dst)
    }
}
