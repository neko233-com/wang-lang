#ifndef WANG_GRAPHICS_METAL_PROVIDER_V1_H
#define WANG_GRAPHICS_METAL_PROVIDER_V1_H
#include <stddef.h>
#include <stdint.h>

/* Compiler-owned fixed graphics C adapter, not a public raw FFI API. */
enum {
    WG3_OK=0, WG3_INVALID=1, WG3_UNSUPPORTED=2, WG3_LIMIT=3,
    WG3_STALE=4, WG3_OWNER=5, WG3_NO_FRAME=6, WG3_DEVICE=7,
    WG3_CAP=8, WG3_BUSY=9, WG3_TIMEOUT=10
};
enum { WG3_BACKEND_METAL=1, WG3_PROFILE_FIXED_POSITION=1 };
int32_t wg_graphics_open(int32_t width,int32_t height,int32_t backend,int32_t profile,int64_t *out);
int32_t wg_graphics_upload(int64_t session,const uint8_t *packet,size_t length,int64_t *out);
int32_t wg_graphics_submit(int64_t session,const uint8_t *packet,size_t length);
int32_t wg_graphics_readback_length(int64_t session,int64_t sequence,size_t cap,size_t *length);
int32_t wg_graphics_readback(int64_t session,int64_t sequence,uint8_t *out,size_t cap,size_t *written);
int32_t wg_graphics_retire(int64_t session,int64_t resource);
int32_t wg_graphics_close(int64_t session);

#ifdef WG3_MAINTAINER_WITNESS
/* Excluded from every production provider build and dispatcher table. */
typedef struct Wg3MetalWitness {
    uint32_t backend, completed, pitch, active_bytes, resources;
    uint64_t sequence, uploads;
} Wg3MetalWitness;
int32_t wg_graphics_maintainer_witness(int64_t session,Wg3MetalWitness *out);
#endif
#endif
