#include <stdint.h>
#include <stddef.h>
typedef struct TWangStr { char *data; size_t len,cap,owner_len; struct TWangStr *owner; } TWangStr;
#include "crypto_runtime.inc"
