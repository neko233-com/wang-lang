/* Compiler-owned exact stock font provider, no caller pointer/path API. */
#ifndef WANG_FONT_PROVIDER_H
#define WANG_FONT_PROVIDER_H
#include <stddef.h>
#include <stdint.h>
enum { WF_OK=0, WF_INVALID=1, WF_UNSUPPORTED=2, WF_LIMIT=3, WF_HANDLE=4, WF_OWNER=5, WF_DIGEST=6, WF_FORMAT=7, WF_MISSING=8, WF_SHAPE=9, WF_RASTER=10, WF_INCOMPLETE=11, WF_OUTLINE=12 };
#define WF_SHAPE_CAP (16u+1024u*28u)
#define WF_MASK_CAP (28u+128u*128u)
#define WF_INFO_CAP 72u
/* WFO1: owned, unscaled design-space path, explicit close per contour. */
#define WF_OUTLINE_HEADER 80u
#define WF_OUTLINE_RECORD 28u
#define WF_OUTLINE_COMMANDS (4096u+4u*128u)
#define WF_OUTLINE_CAP (WF_OUTLINE_HEADER+WF_OUTLINE_RECORD*WF_OUTLINE_COMMANDS)
typedef void (*wf_hash_fn)(const unsigned char*,int64_t,unsigned char[32]);
int32_t wg_font_begin(size_t length,const uint8_t digest[32],int32_t face,int64_t *out);
int32_t wg_font_append(int64_t upload,size_t offset,const uint8_t *bytes,size_t length);
int32_t wg_font_finish(int64_t upload,wf_hash_fn hash,int64_t *out);
int32_t wg_font_abort(int64_t upload);
int32_t wg_font_close(int64_t face);
int32_t wg_font_info(int64_t face,uint8_t *out,size_t cap,size_t *got);
int32_t wg_font_shape(int64_t face,int32_t ppem,int32_t direction,uint32_t script,const char *language,size_t language_len,const uint8_t *features,size_t feature_len,const char *text,size_t text_len,int32_t hint,uint8_t *out,size_t cap,size_t *got);
int32_t wg_font_shape_at_size(int64_t face,int32_t ppem,int32_t direction,uint32_t script,const char *language,size_t language_len,const uint8_t *features,size_t feature_len,const char *text,size_t text_len,int32_t hint,uint8_t *out,size_t cap,size_t *got);
int32_t wg_font_raster(int64_t face,int32_t glyph,int32_t ppem,int32_t phase_x,int32_t phase_y,int32_t hint,uint8_t *out,size_t cap,size_t *got);
int32_t wg_font_outline(int64_t face,int32_t glyph,uint8_t *out,size_t cap,size_t *got);
/* WFR1: clipped raster on destination pixel grid, no whole-glyph buffer. */
#define WF_REGION_HEADER 108u
#define WF_REGION_CAP (WF_REGION_HEADER+128u*128u)
int32_t wg_font_raster_region(int64_t face,int32_t glyph,int32_t ppem,int32_t phase_x,int32_t phase_y,int32_t hint,int32_t left,int32_t top,int32_t width,int32_t height,uint8_t *out,size_t cap,size_t *got);
#endif
