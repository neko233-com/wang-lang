/* Included only in compiler-owned stock text provider runtime_types.c. */
#include "FontProvider.h"
static slot_t font_error(int32_t code){
    const char*msg="FontError";switch(code){case WF_INVALID:msg="InvalidFontArgument";break;case WF_UNSUPPORTED:msg="UnsupportedFontFormatOrMode";break;case WF_LIMIT:msg="FontCapacityExceeded";break;case WF_HANDLE:msg="InvalidFontHandle";break;case WF_OWNER:msg="WrongOwner";break;case WF_DIGEST:msg="FontDigestMismatch";break;case WF_FORMAT:msg="MalformedFont";break;case WF_MISSING:msg="MissingFontGlyph";break;case WF_SHAPE:msg="FontShapeFailed";break;case WF_RASTER:msg="FontRasterFailed";break;case WF_INCOMPLETE:msg="IncompleteFontUpload";break;case WF_OUTLINE:msg="FontOutlineFailed";break;default:break;}
    return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new(msg,t_strlen_(msg)));
}
static int font_i32(int64_t v){return v>=INT32_MIN&&v<=INT32_MAX;}
static TWangStr*font_bytes(int64_t h,size_t cap){TWangStr*b=(TWangStr*)(intptr_t)h;return b&&(!b->owner||b->owner==b)&&b->owner_len==0&&b->data&&b->len<=b->cap&&b->len<=cap?b:NULL;}
static TWangStr*font_string(int64_t h,size_t cap){TWangStr*b=(TWangStr*)(intptr_t)h;return b&&!b->owner&&b->owner_len==0&&b->data&&b->len<=b->cap&&b->len<=cap?b:NULL;}
static TWangStr*font_output(size_t cap){TWangStr*b=(TWangStr*)malloc(sizeof(TWangStr));if(!b)return NULL;b->data=(char*)malloc(cap+1);if(!b->data){free(b);return NULL;}b->len=0;b->cap=cap;b->owner_len=0;b->owner=b;return b;}
static slot_t font_output_done(TWangStr*b,int32_t code,size_t got){if(code!=WF_OK||got>b->cap){free(b->data);free(b);return font_error(code==WF_OK?WF_LIMIT:code);}b->len=got;b->data[got]=0;return wang_result_new(0,(slot_t)(intptr_t)b);}
int64_t wang_font_face_begin(int64_t length,int64_t expected,int64_t face_index){
    TWangStr*s=font_string(expected,64);if(!s||s->len!=64||length<12||length>33554432||!font_i32(face_index))return font_error(WF_INVALID);uint8_t digest[32];
    for(unsigned i=0;i<64;i++){unsigned char c=(unsigned char)s->data[i];unsigned v;if(c>='0'&&c<='9')v=c-'0';else if(c>='a'&&c<='f')v=c-'a'+10;else return font_error(WF_INVALID);if(i%2==0)digest[i/2]=(uint8_t)(v<<4);else digest[i/2]|=(uint8_t)v;}
    int64_t out=0;int32_t code=wg_font_begin((size_t)length,digest,(int32_t)face_index,&out);return code==WF_OK?wang_result_new(0,(slot_t)out):font_error(code);
}
int64_t wang_font_face_append(int64_t upload,int64_t offset,int64_t data){TWangStr*b=font_bytes(data,1048576);if(!b||offset<0||offset>33554432)return font_error(WF_INVALID);int32_t code=wg_font_append(upload,(size_t)offset,(const uint8_t*)b->data,b->len);return code==WF_OK?wang_result_new(0,1):font_error(code);}
int64_t wang_font_face_finish(int64_t upload){int64_t out=0;int32_t code=wg_font_finish(upload,t_sha256,&out);return code==WF_OK?wang_result_new(0,(slot_t)out):font_error(code);}
int64_t wang_font_face_abort(int64_t upload){int32_t code=wg_font_abort(upload);return code==WF_OK?wang_result_new(0,1):font_error(code);}
int64_t wang_font_face_close(int64_t face){int32_t code=wg_font_close(face);return code==WF_OK?wang_result_new(0,1):font_error(code);}
int64_t wang_font_face_info(int64_t face){TWangStr*b=font_output(WF_INFO_CAP);if(!b)return font_error(WF_LIMIT);size_t got=0;int32_t code=wg_font_info(face,(uint8_t*)b->data,b->cap,&got);return font_output_done(b,code,got);}
int64_t wang_font_face_shape(int64_t face,int64_t ppem,int64_t direction,int64_t script,int64_t language,int64_t features,int64_t text,int64_t hint){
    TWangStr*l=font_string(language,32),*f=font_bytes(features,256),*t=font_string(text,4096);if(!l||!f||!t||!font_i32(ppem)||!font_i32(direction)||!font_i32(script)||script<0||!font_i32(hint))return font_error(WF_INVALID);
    TWangStr*b=font_output(WF_SHAPE_CAP);if(!b)return font_error(WF_LIMIT);size_t got=0;int32_t code=wg_font_shape(face,(int32_t)ppem,(int32_t)direction,(uint32_t)script,l->data,l->len,(const uint8_t*)f->data,f->len,t->data,t->len,(int32_t)hint,(uint8_t*)b->data,b->cap,&got);return font_output_done(b,code,got);
}
int64_t wang_font_face_shape_at_size(int64_t face,int64_t ppem,int64_t direction,int64_t script,int64_t language,int64_t features,int64_t text,int64_t hint){
    TWangStr*l=font_string(language,32),*f=font_bytes(features,256),*t=font_string(text,4096);if(!l||!f||!t||!font_i32(ppem)||!font_i32(direction)||!font_i32(script)||script<0||!font_i32(hint))return font_error(WF_INVALID);
    TWangStr*b=font_output(WF_SHAPE_CAP);if(!b)return font_error(WF_LIMIT);size_t got=0;int32_t code=wg_font_shape_at_size(face,(int32_t)ppem,(int32_t)direction,(uint32_t)script,l->data,l->len,(const uint8_t*)f->data,f->len,t->data,t->len,(int32_t)hint,(uint8_t*)b->data,b->cap,&got);return font_output_done(b,code,got);
}
int64_t wang_font_face_raster(int64_t face,int64_t glyph,int64_t ppem,int64_t px,int64_t py,int64_t hint){
    if(!font_i32(glyph)||!font_i32(ppem)||!font_i32(px)||!font_i32(py)||!font_i32(hint))return font_error(WF_INVALID);
    TWangStr*b=font_output(WF_MASK_CAP);if(!b)return font_error(WF_LIMIT);size_t got=0;int32_t code=wg_font_raster(face,(int32_t)glyph,(int32_t)ppem,(int32_t)px,(int32_t)py,(int32_t)hint,(uint8_t*)b->data,b->cap,&got);return font_output_done(b,code,got);
}

/* Owned WFO1 bytes; not admitted by any compiler profile until exact ABI/assets. */
int64_t wang_font_face_outline(int64_t face,int64_t glyph){
    if(!font_i32(glyph)||glyph<1)return font_error(WF_INVALID);
    TWangStr*b=font_output(WF_OUTLINE_CAP);if(!b)return font_error(WF_LIMIT);
    size_t got=0;int32_t code=wg_font_outline(face,(int32_t)glyph,(uint8_t*)b->data,b->cap,&got);
    return font_output_done(b,code,got);
}

/* WFR1 owned destination alpha tile, no raw data/outline pointer ABI. */
int64_t wang_font_face_raster_region(int64_t face,int64_t glyph,int64_t ppem,int64_t px,int64_t py,int64_t hint,int64_t left,int64_t top,int64_t width,int64_t height){
    if(!font_i32(glyph)||!font_i32(ppem)||!font_i32(px)||!font_i32(py)||!font_i32(hint)||!font_i32(left)||!font_i32(top)||!font_i32(width)||!font_i32(height))return font_error(WF_INVALID);
    TWangStr*b=font_output(WF_REGION_CAP);if(!b)return font_error(WF_LIMIT);size_t got=0;int32_t code=wg_font_raster_region(face,(int32_t)glyph,(int32_t)ppem,(int32_t)px,(int32_t)py,(int32_t)hint,(int32_t)left,(int32_t)top,(int32_t)width,(int32_t)height,(uint8_t*)b->data,b->cap,&got);return font_output_done(b,code,got);
}
