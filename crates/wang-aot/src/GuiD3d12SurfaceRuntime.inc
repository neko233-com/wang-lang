/* Compiler-owned typed adapter, prototype for isolated runtime_types.c.
 * Included only in the explicit Windows stock D3D12 provider asset. */
#include "GuiD3d12Provider.h"
static slot_t gui_surface_error(int32_t code){
    const char *msg="DeviceUnavailable";
    switch(code){case WG_INVALID:msg="InvalidFrame";break;case WG_UNSUPPORTED:msg="Unsupported";break;case WG_LIMIT:msg="CapacityExceeded";break;case WG_STALE:msg="InvalidHandle";break;case WG_OWNER:msg="WrongOwner";break;case WG_NO_FRAME:msg="NoFrame";break;case WG_CAP:msg="InvalidReadbackCap";break;default:break;}
    return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new(msg,t_strlen_(msg)));
}
int64_t wang_gui_surface_open(int64_t width,int64_t height,int64_t backend,int64_t mode){
    if(width<INT32_MIN||width>INT32_MAX||height<INT32_MIN||height>INT32_MAX||backend<INT32_MIN||backend>INT32_MAX||mode<INT32_MIN||mode>INT32_MAX)return gui_surface_error(WG_INVALID);
    int64_t handle=0;int32_t code=wg_gui_open((int32_t)width,(int32_t)height,(int32_t)backend,(int32_t)mode,&handle);return code==WG_OK?wang_result_new(0,(slot_t)handle):gui_surface_error(code);
}
int64_t wang_gui_submit_frame(int64_t handle,int64_t owned){
    TWangStr *b=(TWangStr *)(intptr_t)owned;
    if(!b||(b->owner&&b->owner!=b)||!b->data||b->len>b->cap||b->len<32||b->owner_len!=0||b->len>393248)return gui_surface_error(WG_INVALID);
    int32_t code=wg_gui_submit(handle,(const uint8_t *)b->data,b->len);return code==WG_OK?wang_result_new(0,1):gui_surface_error(code);
}
int64_t wang_gui_readback(int64_t handle,int64_t maximum){
    if(maximum<1||maximum>8388608)return gui_surface_error(WG_CAP);
    size_t length=0;int32_t code=wg_gui_readback_length(handle,(size_t)maximum,&length);if(code!=WG_OK)return gui_surface_error(code);
    if(length==0||length>(size_t)maximum)return gui_surface_error(WG_CAP);
    TWangStr *b=(TWangStr *)t_alloc(sizeof(TWangStr));if(!b)return gui_surface_error(WG_LIMIT);
    b->data=(char *)t_alloc(length+1);if(!b->data){t_free(b);return gui_surface_error(WG_LIMIT);}
    b->len=b->cap=length;b->owner_len=0;b->owner=b;b->data[length]=0;
    size_t got=0;code=wg_gui_readback(handle,(uint8_t *)b->data,length,&got);
    if(code!=WG_OK||got!=length){t_free(b->data);t_free(b);return gui_surface_error(code==WG_OK?WG_DEVICE:code);}return wang_result_new(0,(slot_t)(intptr_t)b);
}
int64_t wang_gui_surface_close(int64_t handle){int32_t code=wg_gui_close(handle);return code==WG_OK?wang_result_new(0,1):gui_surface_error(code);}
int64_t wang_gui_texture_upload(int64_t surface,int64_t width,int64_t height,int64_t owned){
    if(width<INT32_MIN||width>INT32_MAX||height<INT32_MIN||height>INT32_MAX)return gui_surface_error(WG_INVALID);
    TWangStr *b=(TWangStr *)(intptr_t)owned;if(!b||(b->owner&&b->owner!=b)||!b->data||b->len>b->cap||b->owner_len!=0||b->len>8388608)return gui_surface_error(WG_INVALID);
    int64_t texture=0;int32_t code=wg_gui_texture_upload(surface,(int32_t)width,(int32_t)height,(const uint8_t*)b->data,b->len,&texture);
    return code==WG_OK?wang_result_new(0,(slot_t)texture):gui_surface_error(code);
}
int64_t wang_gui_texture_close(int64_t surface,int64_t texture){int32_t code=wg_gui_texture_close(surface,texture);return code==WG_OK?wang_result_new(0,1):gui_surface_error(code);}
