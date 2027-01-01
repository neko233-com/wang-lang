/* Maintainer-only tiny real offscreen Metal witness. No Wang runtime,
 * no visible window, no system capture or arbitrary user shader. */
#import <Foundation/Foundation.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include "../src/GraphicsMetalProviderV1.h"

#define RGBA_CLEAR UINT32_C(0xff030201)
#define RGBA_RED UINT32_C(0xff0000ff)
#define RGBA_BLUE UINT32_C(0xffff0000)
#define CHECK(x) do {if(!(x)){fprintf(stderr,"check failed line %d: %s\n",__LINE__,#x);goto done;}}while(0)
static void w16(uint8_t *p,uint16_t n){p[0]=(uint8_t)n;p[1]=(uint8_t)(n>>8);}
static void w32(uint8_t *p,uint32_t n){for(unsigned i=0;i<4;++i)p[i]=(uint8_t)(n>>(8*i));}
static void w64(uint8_t *p,uint64_t n){w32(p,(uint32_t)n);w32(p+4,(uint32_t)(n>>32));}
static void wf(uint8_t *p,float f){uint32_t n;memcpy(&n,&f,sizeof(n));w32(p,n);}
static void prefix(uint8_t *p,char type,uint32_t length){
    p[0]='W';p[1]='G';p[2]='G';p[3]=(uint8_t)type;w16(p+4,1);w16(p+6,1);w32(p+8,length);
}
static void geometry(uint8_t raw[320],float y){
    memset(raw,0,320);prefix(raw,'B',320);w32(raw+12,3);w32(raw+16,3);w32(raw+20,1);
    w16(raw+24,80);w16(raw+26,12);w16(raw+28,4);
    for(uint32_t i=0;i<3;++i){
        uint8_t *b=raw+32+80*i,*d=raw+272+12*i;
        wf(b,i==1?3.0f:1.0f);wf(b+4,i==2?y+2.0f:y);wf(b+20,1.0f);
        for(uint32_t j=0;j<4;++j)wf(b+24+4*j,1.0f);
        wf(b+56,1.0f);wf(d,2.0f);w32(raw+308+4*i,i);
    }
}
static void frame(uint8_t raw[368],int64_t session,uint64_t seq,uint32_t width,uint32_t height,int64_t a,int64_t b,int swap){
    memset(raw,0,368);prefix(raw,'F',368);w32(raw+12,4);w64(raw+16,(uint64_t)session);w64(raw+24,seq);
    w32(raw+32,width);w32(raw+36,height);w32(raw+40,RGBA_CLEAR);
    for(uint32_t i=0;i<4;++i){
        uint8_t *d=raw+48+80*i;
        w64(d,(uint64_t)(i%2?b:a));w32(d+8,i/2);w32(d+12,i<2?RGBA_RED:RGBA_BLUE);
        wf(d+16,((i<2)==(swap!=0))?0.5f:0.0f);w32(d+20,1);w32(d+24,48);
        wf(d+32,2.0f);wf(d+44,1.0f);wf(d+52,1.0f);wf(d+72,1.0f);
    }
}
static uint32_t pixel(const uint8_t *raw,uint32_t x,uint32_t y){
    const uint8_t *p=raw+4u*(33u*y+x);
    return (uint32_t)p[0]|((uint32_t)p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);
}
static int clear_sentinel(const uint8_t *raw,size_t n){for(size_t i=0;i<n;++i)if(raw[i]!=0xa5)return 0;return 1;}
static void print_hex(const char *name,const uint8_t *raw,size_t length){
    printf("%s=",name);for(size_t i=0;i<length;++i)printf("%02x",(unsigned)raw[i]);putchar('\n');
}
typedef struct ForeignCall {int64_t session;const uint8_t *raw;int32_t result;int64_t word;} ForeignCall;
static void *foreign(void *raw){
    ForeignCall *call=(ForeignCall *)raw;
    call->result=wg_graphics_upload(call->session,call->raw,320,&call->word);return NULL;
}
typedef struct ExitCall {int64_t session;int32_t status;int render;} ExitCall;
static void *exit_owner(void *raw) {
    ExitCall *call=(ExitCall *)raw;
    call->status=wg_graphics_open(33,17,1,1,&call->session);
    if(call->status!=WG3_OK||!call->render)return NULL;
    uint8_t ga[320],gb[320],f[368],pixels[2244];int64_t a=0,b=0;size_t got=0;
    geometry(ga,3.0f);geometry(gb,10.0f);
    if((call->status=wg_graphics_upload(call->session,ga,sizeof(ga),&a))!=WG3_OK)return NULL;
    if((call->status=wg_graphics_upload(call->session,gb,sizeof(gb),&b))!=WG3_OK)return NULL;
    frame(f,call->session,1,33,17,a,b,0);
    if((call->status=wg_graphics_submit(call->session,f,sizeof(f)))!=WG3_OK)return NULL;
    if((call->status=wg_graphics_readback(call->session,1,pixels,sizeof(pixels),&got))!=WG3_OK)return NULL;
    if(got!=sizeof(pixels)||pixel(pixels,3,3)!=RGBA_RED||pixel(pixels,7,3)!=RGBA_BLUE)call->status=WG3_DEVICE;
    /* Deliberately omit Close: normal pthread exit retires owner authority. */
    return NULL;
}
static int owner_exit_witness(void) {
    @autoreleasepool {
        int rc=1;int64_t other=0;pthread_t worker;
        int64_t abandoned[6]={0};
        for(unsigned i=0;i<6;++i){
            ExitCall exit_call={0,WG3_DEVICE,i==5};
            CHECK(pthread_create(&worker,NULL,exit_owner,&exit_call)==0);
            CHECK(pthread_join(worker,NULL)==0&&exit_call.status==WG3_OK&&exit_call.session>0);
            for(unsigned j=0;j<i;++j)CHECK(abandoned[j]!=exit_call.session);
            abandoned[i]=exit_call.session;
            CHECK(wg_graphics_close(exit_call.session)==WG3_STALE);
        }
        CHECK(wg_graphics_open(7,5,1,1,&other)==WG3_OK);
        for(unsigned i=0;i<6;++i)CHECK(other!=abandoned[i]&&wg_graphics_close(abandoned[i])==WG3_STALE);
        CHECK(wg_graphics_close(other)==WG3_OK);other=0;
        printf("Normal joined owner exit: six unique abandoned sessions, one completed frame, terminal slot reuse and stale refusal OK\n");
        rc=0;
done:
        if(other>0){if(wg_graphics_close(other)!=WG3_OK)rc=1;}
        return rc;
    }
}
int main(int argc,char **argv) {
    if(argc==2&&strcmp(argv[1],"--owner-exit")==0)return owner_exit_witness();
    if(argc!=1)return 2;
    @autoreleasepool {
        int rc=1;int64_t session=0,other=0,a=0,b=0,c=0,out=0;
        uint8_t ga[320],gb[320],f[368],pixels[2244];size_t n=0,written=0;
        Wg3MetalWitness witness={0};
        CHECK(wg_graphics_open(33,17,4,1,&out)==WG3_UNSUPPORTED&&out==0);
        CHECK(wg_graphics_open(33,17,1,2,&out)==WG3_UNSUPPORTED&&out==0);
        CHECK(wg_graphics_open(2048,2048,1,1,&out)==WG3_LIMIT&&out==0);
        const int32_t opened=wg_graphics_open(33,17,WG3_BACKEND_METAL,WG3_PROFILE_FIXED_POSITION,&session);
        if(opened!=WG3_OK){fprintf(stderr,"Metal offscreen open status=%d\n",opened);goto done;}
        geometry(ga,3.0f);geometry(gb,10.0f);
        CHECK(wg_graphics_upload(session,ga,320,&a)==WG3_OK&&a>0);
        CHECK(wg_graphics_upload(session,gb,320,&b)==WG3_OK&&b>0&&a!=b);
        ga[0]=0;CHECK(wg_graphics_upload(session,ga,320,&out)==WG3_INVALID&&out==0);
        ForeignCall foreign_call={session,gb,0,0};pthread_t worker;
        CHECK(pthread_create(&worker,NULL,foreign,&foreign_call)==0);
        CHECK(pthread_join(worker,NULL)==0&&foreign_call.result==WG3_OWNER&&foreign_call.word==0);
        frame(f,session,1,33,17,a,b,0);
        CHECK(wg_graphics_readback_length(session,1,sizeof(pixels),&n)==WG3_NO_FRAME&&n==0);
        f[44]=1;CHECK(wg_graphics_submit(session,f,368)==WG3_INVALID);f[44]=0;
        CHECK(wg_graphics_submit(session,f,368)==WG3_OK);
        CHECK(wg_graphics_submit(session,f,368)==WG3_STALE);
        memset(pixels,0xa5,sizeof(pixels));
        CHECK(wg_graphics_readback(session,1,pixels,sizeof(pixels)-1,&written)==WG3_CAP&&written==0&&clear_sentinel(pixels,sizeof(pixels)));
        CHECK(wg_graphics_readback(session,2,pixels,sizeof(pixels),&written)==WG3_STALE&&written==0&&clear_sentinel(pixels,sizeof(pixels)));
        CHECK(wg_graphics_readback_length(session,1,sizeof(pixels),&n)==WG3_OK&&n==sizeof(pixels));
        CHECK(wg_graphics_readback(session,1,pixels,sizeof(pixels),&written)==WG3_OK&&written==sizeof(pixels));
        CHECK(pixel(pixels,2,3)==RGBA_CLEAR&&pixel(pixels,3,3)==RGBA_RED&&pixel(pixels,7,3)==RGBA_BLUE);
        CHECK(pixel(pixels,3,10)==RGBA_RED&&pixel(pixels,7,10)==RGBA_BLUE&&pixel(pixels,32,16)==RGBA_CLEAR);
        CHECK(wg_graphics_maintainer_witness(session,&witness)==WG3_OK&&witness.backend==1&&witness.completed==1&&witness.pitch==256&&witness.active_bytes==2244&&witness.resources==2&&witness.sequence==1&&witness.uploads==2);
        print_hex("FRAME1",pixels,sizeof(pixels));
        frame(f,session,2,33,17,a,b,1);
        CHECK(wg_graphics_submit(session,f,368)==WG3_OK);
        CHECK(wg_graphics_readback(session,2,pixels,sizeof(pixels),&written)==WG3_OK&&written==sizeof(pixels));
        CHECK(pixel(pixels,3,3)==RGBA_BLUE&&pixel(pixels,7,3)==RGBA_RED);
        CHECK(pixel(pixels,3,10)==RGBA_BLUE&&pixel(pixels,7,10)==RGBA_RED&&pixel(pixels,32,16)==RGBA_CLEAR);
        CHECK(wg_graphics_maintainer_witness(session,&witness)==WG3_OK&&witness.backend==1&&witness.completed==1&&witness.pitch==256&&witness.active_bytes==2244&&witness.resources==2&&witness.sequence==2&&witness.uploads==2);
        print_hex("FRAME2",pixels,sizeof(pixels));
        CHECK(wg_graphics_open(7,5,1,1,&other)==WG3_OK&&other!=session);
        CHECK(wg_graphics_upload(other,gb,320,&c)==WG3_OK&&c!=a&&c!=b);
        frame(f,other,1,7,5,b,c,0);CHECK(wg_graphics_submit(other,f,368)==WG3_STALE);
        CHECK(wg_graphics_retire(other,a)==WG3_STALE);
        CHECK(wg_graphics_close(other)==WG3_OK);other=0;
        CHECK(wg_graphics_retire(session,a)==WG3_OK&&wg_graphics_retire(session,a)==WG3_STALE);
        CHECK(wg_graphics_upload(session,gb,320,&c)==WG3_OK&&c!=a&&c!=b);
        frame(f,session,3,33,17,a,b,0);CHECK(wg_graphics_submit(session,f,368)==WG3_STALE);
        CHECK(wg_graphics_maintainer_witness(session,&witness)==WG3_OK&&witness.sequence==2&&witness.resources==2&&witness.uploads==3);
        const int64_t closed=session;CHECK(wg_graphics_close(session)==WG3_OK);session=0;
        CHECK(wg_graphics_close(closed)==WG3_STALE&&wg_graphics_submit(closed,f,368)==WG3_STALE);
        printf("Metal explicit backend=1 completed frames=2 extent=33x17 pitch=256 active=2244 uploads before swap=2 stale/owner/refusal controls OK\n");
        rc=0;
done:
        if(other>0){if(wg_graphics_close(other)!=WG3_OK)rc=1;}
        if(session>0){if(wg_graphics_close(session)!=WG3_OK)rc=1;}
        return rc;
    }
}
