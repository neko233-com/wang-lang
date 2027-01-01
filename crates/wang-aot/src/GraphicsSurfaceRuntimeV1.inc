/* Dormant compiler-owned stock graphics carrier adapter. Include only in a
 * separately authenticated future target asset after the exact checked-source
 * ABI is proved. No default inclusion, public raw FFI, or prior GUI changes. */
#include "GraphicsMetalProviderV1.h"
#include "GraphicsPacketV1.h"

static int64_t graphics_v1_error(int32_t code) {
    const char *msg="DeviceUnavailable";
    switch(code){
    case WG3_INVALID:msg="InvalidPacket";break;
    case WG3_UNSUPPORTED:msg="Unsupported";break;
    case WG3_LIMIT:msg="CapacityExceeded";break;
    case WG3_STALE:msg="InvalidHandleOrSequence";break;
    case WG3_OWNER:msg="WrongOwner";break;
    case WG3_NO_FRAME:msg="NoFrame";break;
    case WG3_CAP:msg="InvalidReadbackCap";break;
    case WG3_BUSY:msg="Busy";break;
    case WG3_TIMEOUT:msg="Timeout";break;
    default:break;
    }
    TWangStr *text=t_wstr_new(msg,t_strlen_(msg));
    if(!text)wang_fail("graphics result allocation failed",sizeof("graphics result allocation failed")-1);
    return wang_result_new(1,(slot_t)(intptr_t)text);
}
static int64_t graphics_v1_bool(int32_t code) {
    return code==WG3_OK?wang_result_new(0,1):graphics_v1_error(code);
}
static const TWangStr *graphics_v1_bytes(int64_t owned,size_t minimum,size_t maximum) {
    const TWangStr *buffer=(const TWangStr *)(intptr_t)owned;
    if(!buffer||(buffer->owner&&buffer->owner!=buffer)||!buffer->data||
       buffer->len>buffer->cap||buffer->len<minimum||buffer->len>maximum)return NULL;
    return buffer;
}
int64_t wang_graphics_open(int64_t width,int64_t height,int64_t backend,int64_t profile) {
    if(width<INT32_MIN||width>INT32_MAX||height<INT32_MIN||height>INT32_MAX||
       backend<INT32_MIN||backend>INT32_MAX||profile<INT32_MIN||profile>INT32_MAX)
        return graphics_v1_error(WG3_INVALID);
    int64_t handle=0;
    const int32_t code=wg_graphics_open((int32_t)width,(int32_t)height,(int32_t)backend,(int32_t)profile,&handle);
    if(code!=WG3_OK)return graphics_v1_error(code);
    if(handle<=0)return graphics_v1_error(WG3_DEVICE);
    return wang_result_new(0,(slot_t)handle);
}
int64_t wang_graphics_upload(int64_t session,int64_t owned) {
    const TWangStr *buffer=graphics_v1_bytes(owned,32,WG3_MAX_GEOMETRY);
    if(!buffer)return graphics_v1_error(WG3_INVALID);
    int64_t handle=0;
    const int32_t code=wg_graphics_upload(session,(const uint8_t *)buffer->data,buffer->len,&handle);
    if(code!=WG3_OK)return graphics_v1_error(code);
    if(handle<=0)return graphics_v1_error(WG3_DEVICE);
    return wang_result_new(0,(slot_t)handle);
}
int64_t wang_graphics_submit(int64_t session,int64_t owned) {
    const TWangStr *buffer=graphics_v1_bytes(owned,48,WG3_MAX_FRAME);
    if(!buffer)return graphics_v1_error(WG3_INVALID);
    return graphics_v1_bool(wg_graphics_submit(session,(const uint8_t *)buffer->data,buffer->len));
}
int64_t wang_graphics_readback(int64_t session,int64_t sequence,int64_t maximum) {
    if(maximum<1||maximum>(int64_t)WG3_MAX_PIXELS*4)return graphics_v1_error(WG3_CAP);
    if(sequence<=0)return graphics_v1_error(WG3_STALE);
    size_t length=0,got=0;
    int32_t code=wg_graphics_readback_length(session,sequence,(size_t)maximum,&length);
    if(code!=WG3_OK)return graphics_v1_error(code);
    if(!length||length>(size_t)maximum||length%4u)return graphics_v1_error(WG3_DEVICE);
    TWangStr *buffer=(TWangStr *)t_alloc(sizeof(TWangStr));
    if(!buffer)return graphics_v1_error(WG3_LIMIT);
    buffer->data=(char *)t_alloc(length+1u);
    if(!buffer->data){t_free(buffer);return graphics_v1_error(WG3_LIMIT);}
    buffer->len=buffer->cap=length;buffer->owner=buffer;buffer->owner_len=0;
    buffer->data[length]=0;
    code=wg_graphics_readback(session,sequence,(uint8_t *)buffer->data,length,&got);
    if(code!=WG3_OK||got!=length){
        t_free(buffer->data);t_free(buffer);
        return graphics_v1_error(code==WG3_OK?WG3_DEVICE:code);
    }
    return wang_result_new(0,(slot_t)(intptr_t)buffer);
}
int64_t wang_graphics_retire(int64_t session,int64_t resource) {
    return graphics_v1_bool(wg_graphics_retire(session,resource));
}
int64_t wang_graphics_close(int64_t session) {
    return graphics_v1_bool(wg_graphics_close(session));
}
