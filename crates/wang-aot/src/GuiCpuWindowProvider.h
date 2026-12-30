#ifndef WANG_GUI_CPU_WINDOW_PROVIDER_H
#define WANG_GUI_CPU_WINDOW_PROVIDER_H
#include <stdint.h>
#include <stddef.h>
/* Compiler-owned Windows stock0 CPU window provider. Fixed C ABI; no raw
 * Wang pointer, arbitrary DLL/symbol selection or GPU fallback. */
enum {
    WG_OK = 0,
    WG_INVALID = 1,
    WG_UNSUPPORTED = 2,
    WG_LIMIT = 3,
    WG_STALE = 4,
    WG_OWNER = 5,
    WG_NO_FRAME = 6,
    WG_DEVICE = 7,
    WG_CAP = 8,
    WG_STALE_REV = 9
};
int32_t wg_cpu_window_open(int32_t logical_width, int32_t logical_height,
                           const char *title, size_t title_len,
                           int32_t show_policy, int64_t *out_handle);
int32_t wg_cpu_window_info(int64_t handle, uint8_t out[80]);
int32_t wg_cpu_window_poll(int64_t handle, int64_t expected_sequence,
                           int32_t max_bytes, uint8_t *out, size_t cap,
                           size_t *written);
int32_t wg_cpu_window_close(int64_t handle);
/* Client dimensions are logical 96-DPI units. Icon data and the executable
 * directory are bounded values, never OS handles or file permissions. */
#define WG_MAX_ICON_BYTES 1048576u
#define WG_MAX_MODULE_UNITS 32768u
#define WG_MAX_DIRECTORY_BYTES (WG_MAX_MODULE_UNITS * 3u)
int32_t wg_cpu_window_resize(int64_t handle, int32_t width, int32_t height);
int32_t wg_cpu_window_set_icon(int64_t handle, const uint8_t *ico, size_t length);
int32_t wg_cpu_window_app_directory(int64_t handle, uint8_t *out, size_t cap, size_t *written);
int32_t wg_cpu_window_begin(int64_t handle, const uint8_t *manifest,
                            size_t length);
int32_t wg_cpu_window_write_tile(int64_t handle, int64_t epoch,
                                 int64_t revision, int32_t index,
                                 const uint8_t *rgba, size_t length);
int32_t wg_cpu_window_commit(int64_t handle, int64_t epoch, int64_t revision);
int32_t wg_cpu_window_cancel(int64_t handle, int64_t epoch, int64_t revision);
int32_t wg_cpu_window_readback_tile(int64_t handle, int64_t epoch,
                                    int64_t revision, int32_t index,
                                    uint8_t *out, size_t cap, size_t *written);
#endif
