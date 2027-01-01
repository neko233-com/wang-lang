#ifndef WANG_GRAPHICS_D3D12_PROVIDER_V1_H
#define WANG_GRAPHICS_D3D12_PROVIDER_V1_H
#ifndef WG3_WARP_MAINTAINER_WITNESS
#error This private diagnostic has no product/runtime admission.
#endif
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
enum {
    WG3W_OK=0, WG3W_INVALID=1, WG3W_UNSUPPORTED=2, WG3W_LIMIT=3,
    WG3W_STALE=4, WG3W_OWNER=5, WG3W_NO_FRAME=6, WG3W_DEVICE=7,
    WG3W_CAP=8, WG3W_BUSY=9, WG3W_TIMEOUT=10
};
/* Private diagnostic selector only; not an allocated Wang ABI or dispatcher. */
enum { WG3W_EXPLICIT_WARP=4, WG3W_FIXED_POSITION=1 };
typedef struct Wg3WarpWitness {
    uint32_t backend, software, adapter_luid_match, completed, pitch, active_bytes, resources;
    uint64_t sequence, uploads, fence_value;
} Wg3WarpWitness;
typedef struct Wg3WarpOpenFailure { uint32_t stage; int32_t hresult; } Wg3WarpOpenFailure;
/* Stable owned input extents only. No public raw pointers/FFI. */
int32_t wg3_warp_open(int32_t width,int32_t height,int32_t backend,int32_t profile,int64_t *out);
int32_t wg3_warp_upload(int64_t session,const uint8_t *packet,size_t length,int64_t *out);
int32_t wg3_warp_submit(int64_t session,const uint8_t *packet,size_t length);
int32_t wg3_warp_readback_length(int64_t session,int64_t sequence,size_t cap,size_t *length);
int32_t wg3_warp_readback(int64_t session,int64_t sequence,uint8_t *out,size_t cap,size_t *written);
int32_t wg3_warp_retire(int64_t session,int64_t resource);
int32_t wg3_warp_close(int64_t session);
int32_t wg3_warp_witness(int64_t session,Wg3WarpWitness *out);
Wg3WarpOpenFailure wg3_warp_last_open_failure(void);
#ifdef __cplusplus
}
#endif
#endif
