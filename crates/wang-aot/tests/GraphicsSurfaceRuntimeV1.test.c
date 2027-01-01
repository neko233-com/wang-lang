/* Isolated adapter contract fixture; mock provider and carrier allocation,
 * no actual Wang runtime, native compiler, GPU, or raw pointer authority. */
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <stddef.h>
#include "../src/GraphicsMetalProviderV1.h"
#include "../src/GraphicsPacketV1.h"

typedef int64_t slot_t;
typedef struct TWangStr {char *data;size_t len,cap,owner_len;struct TWangStr *owner;} TWangStr;
typedef struct Box {int64_t tag;slot_t payload;} Box;
static size_t live;
static int fail_alloc;
static void *t_alloc(size_t n){if(fail_alloc){--fail_alloc;if(!fail_alloc)return NULL;}void *p=malloc(n);if(p)++live;return p;}
static void t_free(void *p){if(p){--live;free(p);}}
static size_t t_strlen_(const char *s){return strlen(s);}
static TWangStr *t_wstr_new(const char *s,int64_t n){
    TWangStr *b=t_alloc(sizeof(*b));if(!b)return NULL;
    b->data=t_alloc((size_t)n+1);if(!b->data){t_free(b);return NULL;}
    memcpy(b->data,s,(size_t)n);b->data[n]=0;b->len=b->cap=(size_t)n;b->owner_len=0;b->owner=NULL;return b;
}
static void wang_fail(const char *msg,size_t n){(void)msg;(void)n;abort();}
static int64_t wang_result_new(int64_t tag,slot_t payload){
    Box *b=t_alloc(sizeof(*b));if(!b)abort();b->tag=tag;b->payload=payload;return (int64_t)(intptr_t)b;
}
static int calls[7],read_mode;
int32_t wg_graphics_open(int32_t w,int32_t h,int32_t backend,int32_t profile,int64_t *out){
    ++calls[0];if(w!=33||h!=17||backend!=1||profile!=1)return WG3_UNSUPPORTED;
    *out=11;return WG3_OK;
}
int32_t wg_graphics_upload(int64_t session,const uint8_t *p,size_t len,int64_t *out){
    ++calls[1];if(session!=11||!p||len!=32)return WG3_STALE;*out=17;return WG3_OK;
}
int32_t wg_graphics_submit(int64_t session,const uint8_t *p,size_t len){
    ++calls[2];return session==11&&p&&len==48?WG3_OK:WG3_TIMEOUT;
}
int32_t wg_graphics_readback_length(int64_t session,int64_t seq,size_t cap,size_t *len){
    ++calls[3];if(session!=11||seq!=1)return WG3_STALE;
    if(cap<4)return WG3_CAP;
    *len=read_mode==3?cap+1:4;return WG3_OK;
}
int32_t wg_graphics_readback(int64_t session,int64_t seq,uint8_t *p,size_t cap,size_t *got){
    ++calls[4];if(session!=11||seq!=1||cap!=4)return WG3_DEVICE;
    p[0]=1;p[1]=2;p[2]=3;p[3]=4;
    *got=read_mode==1?3:4;return read_mode==2?WG3_TIMEOUT:WG3_OK;
}
int32_t wg_graphics_retire(int64_t session,int64_t resource){++calls[5];return session==11&&resource==17?WG3_OK:WG3_STALE;}
int32_t wg_graphics_close(int64_t session){++calls[6];return session==11?WG3_OK:WG3_BUSY;}
#include "../src/GraphicsSurfaceRuntimeV1.inc"

#define CHECK(x) do{if(!(x)){fprintf(stderr,"failed %s line %d\n",#x,__LINE__);return 1;}}while(0)
static int scalar(int64_t h,int64_t want){Box *b=(Box *)(intptr_t)h;int ok=b&&b->tag==0&&b->payload==want;t_free(b);return ok;}
static int text(int64_t h,const char *want){
    Box *b=(Box *)(intptr_t)h;TWangStr *s=(TWangStr *)(intptr_t)b->payload;
    int ok=b->tag==1&&s&&s->len==strlen(want)&&!memcmp(s->data,want,s->len);
    if(s){t_free(s->data);t_free(s);}t_free(b);return ok;
}
static int bytes(int64_t h){
    Box *b=(Box *)(intptr_t)h;TWangStr *s=(TWangStr *)(intptr_t)b->payload;
    const uint8_t want[4]={1,2,3,4};
    int ok=b->tag==0&&s&&s->len==4&&s->cap==4&&s->owner==s&&s->owner_len==0
        &&s->data[4]==0&&!memcmp(s->data,want,4);
    if(s){t_free(s->data);t_free(s);}t_free(b);return ok;
}
int main(void){
    uint8_t raw[48]={0};
    TWangStr input={(char *)raw,32,48,0,NULL},view={(char *)raw,32,48,0,&input};
    const int64_t h=(int64_t)(intptr_t)&input;
    CHECK(text(wang_graphics_open(INT64_MAX,17,1,1),"InvalidPacket")&&calls[0]==0);
    CHECK(scalar(wang_graphics_open(33,17,1,1),11)&&calls[0]==1);
    CHECK(text(wang_graphics_upload(11,(int64_t)(intptr_t)&view),"InvalidPacket")&&calls[1]==0);
    input.len=49;CHECK(text(wang_graphics_upload(11,h),"InvalidPacket")&&calls[1]==0);
    input.len=32;CHECK(scalar(wang_graphics_upload(11,h),17)&&calls[1]==1);
    CHECK(text(wang_graphics_submit(11,h),"InvalidPacket")&&calls[2]==0);
    input.len=48;CHECK(scalar(wang_graphics_submit(11,h),1)&&calls[2]==1);
    CHECK(text(wang_graphics_submit(12,h),"Timeout")&&calls[2]==2);
    CHECK(text(wang_graphics_readback(11,1,4194305),"InvalidReadbackCap")&&calls[3]==0);
    CHECK(text(wang_graphics_readback(11,0,4),"InvalidHandleOrSequence")&&calls[3]==0);
    CHECK(bytes(wang_graphics_readback(11,1,4))&&calls[3]==1&&calls[4]==1);
    read_mode=1;CHECK(text(wang_graphics_readback(11,1,4),"DeviceUnavailable")&&live==0);
    read_mode=2;CHECK(text(wang_graphics_readback(11,1,4),"Timeout")&&live==0);
    read_mode=3;CHECK(text(wang_graphics_readback(11,1,4),"DeviceUnavailable")&&calls[4]==3&&live==0);
    read_mode=0;fail_alloc=2;CHECK(text(wang_graphics_readback(11,1,4),"CapacityExceeded")&&calls[4]==3&&live==0);
    CHECK(scalar(wang_graphics_retire(11,17),1)&&text(wang_graphics_retire(11,18),"InvalidHandleOrSequence"));
    CHECK(scalar(wang_graphics_close(11),1)&&text(wang_graphics_close(12),"Busy"));
    CHECK(live==0);puts("Exact six adapter carriers, bounded readback, refused views, status and allocation cleanup OK");return 0;
}
