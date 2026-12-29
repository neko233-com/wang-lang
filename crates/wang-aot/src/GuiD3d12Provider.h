#ifndef WANG_GUI_D3D12_PROVIDER_H
#define WANG_GUI_D3D12_PROVIDER_H
#include <stdint.h>
#include <stddef.h>
// Maintainer prototype C ABI. No exposed OS pointer/symbol selection.
enum { WG_OK=0, WG_INVALID=1, WG_UNSUPPORTED=2, WG_LIMIT=3, WG_STALE=4, WG_OWNER=5, WG_NO_FRAME=6, WG_DEVICE=7, WG_CAP=8 };
int32_t wg_gui_open(int32_t width,int32_t height,int32_t backend,int32_t mode,int64_t *out);
int32_t wg_gui_submit(int64_t handle,const uint8_t *packet,size_t length);
int32_t wg_gui_readback_length(int64_t handle,size_t cap,size_t *length);
int32_t wg_gui_readback(int64_t handle,uint8_t *out,size_t cap,size_t *written);
int32_t wg_gui_close(int64_t handle);
int32_t wg_gui_texture_upload(int64_t surface,int32_t width,int32_t height,const uint8_t *rgba,size_t length,int64_t *out);
int32_t wg_gui_texture_close(int64_t surface,int64_t texture);
#endif
