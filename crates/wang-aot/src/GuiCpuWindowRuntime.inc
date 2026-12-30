/* Compiler-owned typed adapter for the Windows stock0 CPU window provider.
 * Only this fixed typed ABI is registered; no raw pointers or symbol dispatch. */
#include "GuiCpuWindowProvider.h"
#include <string.h>
static slot_t gui_cpu_window_error(int32_t code){
    const char *msg="DeviceUnavailable";
    switch(code){
        case WG_INVALID:msg="InvalidArgument";break;
        case WG_UNSUPPORTED:msg="Unsupported";break;
        case WG_LIMIT:msg="CapacityExceeded";break;
        case WG_STALE:msg="InvalidHandle";break;
        case WG_OWNER:msg="WrongOwner";break;
        case WG_NO_FRAME:msg="NoFrame";break;
        case WG_CAP:msg="InvalidArgument";break;
        case WG_STALE_REV:msg="StaleRevision";break;
        default:break;
    }
    return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new(msg,t_strlen_(msg)));
}
static int gui_cpu_wstr_ok(TWangStr *b,size_t max){
    return b&&(!b->owner||b->owner==b)&&b->data&&b->len<=b->cap&&b->owner_len==0&&b->len<=max;
}
int64_t wang_gui_cpu_window_open(int64_t width,int64_t height,int64_t title_owned,int64_t show_policy){
    if(width<INT32_MIN||width>INT32_MAX||height<INT32_MIN||height>INT32_MAX||show_policy<INT32_MIN||show_policy>INT32_MAX)return gui_cpu_window_error(WG_INVALID);
    TWangStr *t=(TWangStr *)(intptr_t)title_owned;
    if(!gui_cpu_wstr_ok(t,1024))return gui_cpu_window_error(WG_INVALID);
    int64_t handle=0;
    int32_t code=wg_cpu_window_open((int32_t)width,(int32_t)height,t->data,t->len,(int32_t)show_policy,&handle);
    return code==WG_OK?wang_result_new(0,(slot_t)handle):gui_cpu_window_error(code);
}
int64_t wang_gui_window_info(int64_t handle){
    uint8_t raw[80];
    int32_t code=wg_cpu_window_info(handle,raw);
    if(code!=WG_OK)return gui_cpu_window_error(code);
    TWangStr *b=(TWangStr *)t_alloc(sizeof(TWangStr));
    if(!b)return gui_cpu_window_error(WG_LIMIT);
    b->data=(char *)t_alloc(81);
    if(!b->data){t_free(b);return gui_cpu_window_error(WG_LIMIT);}
    memcpy(b->data,raw,80);b->data[80]=0;b->len=b->cap=80;b->owner_len=0;b->owner=b;
    return wang_result_new(0,(slot_t)(intptr_t)b);
}
int64_t wang_gui_window_poll(int64_t handle,int64_t expected_sequence,int64_t max_bytes){
    if(max_bytes<48||max_bytes>20528)return gui_cpu_window_error(WG_CAP);
    TWangStr *b=(TWangStr *)t_alloc(sizeof(TWangStr));
    if(!b)return gui_cpu_window_error(WG_LIMIT);
    b->data=(char *)t_alloc((size_t)max_bytes+1);
    if(!b->data){t_free(b);return gui_cpu_window_error(WG_LIMIT);}
    b->len=0;b->cap=(size_t)max_bytes;b->owner_len=0;b->owner=b;b->data[max_bytes]=0;
    size_t got=0;
    int32_t code=wg_cpu_window_poll(handle,expected_sequence,(int32_t)max_bytes,(uint8_t *)b->data,(size_t)max_bytes,&got);
    if(code!=WG_OK||got>(size_t)max_bytes||got<48){t_free(b->data);t_free(b);return gui_cpu_window_error(code==WG_OK?WG_LIMIT:code);}
    b->len=got;b->data[got]=0;
    return wang_result_new(0,(slot_t)(intptr_t)b);
}
int64_t wang_gui_window_close(int64_t handle){
    int32_t code=wg_cpu_window_close(handle);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_window_resize(int64_t handle,int64_t width,int64_t height){
    if(width<1||width>4096||height<1||height>4096)return gui_cpu_window_error(WG_INVALID);
    int32_t code=wg_cpu_window_resize(handle,(int32_t)width,(int32_t)height);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_window_set_icon(int64_t handle,int64_t ico_owned){
    TWangStr *b=(TWangStr *)(intptr_t)ico_owned;
    if(!gui_cpu_wstr_ok(b,WG_MAX_ICON_BYTES))return gui_cpu_window_error(WG_INVALID);
    int32_t code=wg_cpu_window_set_icon(handle,(const uint8_t *)b->data,b->len);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_window_app_directory(int64_t handle){
    uint8_t *raw=(uint8_t *)t_alloc(WG_MAX_DIRECTORY_BYTES);
    if(!raw)return gui_cpu_window_error(WG_LIMIT);
    size_t length=0;
    int32_t code=wg_cpu_window_app_directory(handle,raw,WG_MAX_DIRECTORY_BYTES,&length);
    if(code!=WG_OK||!length||length>WG_MAX_DIRECTORY_BYTES){
        t_free(raw);
        return gui_cpu_window_error(code==WG_OK?WG_DEVICE:code);
    }
    TWangStr *b=(TWangStr *)t_alloc(sizeof(TWangStr));
    if(!b){t_free(raw);return gui_cpu_window_error(WG_LIMIT);}
    b->data=(char *)t_alloc(length+1);
    if(!b->data){t_free(raw);t_free(b);return gui_cpu_window_error(WG_LIMIT);}
    memcpy(b->data,raw,length);
    t_free(raw);
    b->data[length]=0;b->len=b->cap=length;b->owner_len=0;b->owner=b;
    return wang_result_new(0,(slot_t)(intptr_t)b);
}
int64_t wang_gui_cpu_window_begin(int64_t handle,int64_t manifest_owned){
    TWangStr *b=(TWangStr *)(intptr_t)manifest_owned;
    if(!gui_cpu_wstr_ok(b,96)||b->len!=96)return gui_cpu_window_error(WG_INVALID);
    int32_t code=wg_cpu_window_begin(handle,(const uint8_t *)b->data,b->len);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_cpu_window_write_tile(int64_t handle,int64_t epoch,int64_t revision,int64_t index,int64_t rgba_owned){
    if(index<INT32_MIN||index>INT32_MAX)return gui_cpu_window_error(WG_INVALID);
    TWangStr *b=(TWangStr *)(intptr_t)rgba_owned;
    if(!gui_cpu_wstr_ok(b,262144))return gui_cpu_window_error(WG_INVALID);
    int32_t code=wg_cpu_window_write_tile(handle,epoch,revision,(int32_t)index,(const uint8_t *)b->data,b->len);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_cpu_window_commit(int64_t handle,int64_t epoch,int64_t revision){
    int32_t code=wg_cpu_window_commit(handle,epoch,revision);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_cpu_window_cancel(int64_t handle,int64_t epoch,int64_t revision){
    int32_t code=wg_cpu_window_cancel(handle,epoch,revision);
    return code==WG_OK?wang_result_new(0,1):gui_cpu_window_error(code);
}
int64_t wang_gui_cpu_window_readback_tile(int64_t handle,int64_t epoch,int64_t revision,int64_t index){
    if(index<INT32_MIN||index>INT32_MAX)return gui_cpu_window_error(WG_INVALID);
    TWangStr *b=(TWangStr *)t_alloc(sizeof(TWangStr));
    if(!b)return gui_cpu_window_error(WG_LIMIT);
    size_t cap=262144;
    b->data=(char *)t_alloc(cap+1);
    if(!b->data){t_free(b);return gui_cpu_window_error(WG_LIMIT);}
    b->len=0;b->cap=cap;b->owner_len=0;b->owner=b;b->data[cap]=0;
    size_t got=0;
    int32_t code=wg_cpu_window_readback_tile(handle,epoch,revision,(int32_t)index,(uint8_t *)b->data,cap,&got);
    if(code!=WG_OK||got==0||got>cap){t_free(b->data);t_free(b);return gui_cpu_window_error(code==WG_OK?WG_DEVICE:code);}
    b->len=got;b->data[got]=0;
    return wang_result_new(0,(slot_t)(intptr_t)b);
}

