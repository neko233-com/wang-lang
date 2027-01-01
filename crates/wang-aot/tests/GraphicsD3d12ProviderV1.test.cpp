/* Maintainer-only exact tiny WARP witness. No visible window, user PC,
 * physical GPU, CPU raster substitute, arbitrary shader or Wang executable. */
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include "../src/GraphicsD3d12ProviderV1.h"

namespace {
constexpr uint32_t Clear=UINT32_C(0xff030201),Red=UINT32_C(0xff0000ff),Blue=UINT32_C(0xffff0000);
#define CHECK(x) do {if(!(x)){std::fprintf(stderr,"check failed line %d: %s\n",__LINE__,#x);return 1;}}while(0)
void w16(uint8_t* p,uint16_t n){p[0]=uint8_t(n);p[1]=uint8_t(n>>8);}
void w32(uint8_t* p,uint32_t n){for(unsigned i=0;i<4;++i)p[i]=uint8_t(n>>(8*i));}
void w64(uint8_t* p,uint64_t n){w32(p,uint32_t(n));w32(p+4,uint32_t(n>>32));}
void wf(uint8_t* p,float f){uint32_t n=0;std::memcpy(&n,&f,sizeof(n));w32(p,n);}
void prefix(uint8_t* p,char type,uint32_t length){
    p[0]='W';p[1]='G';p[2]='G';p[3]=uint8_t(type);w16(p+4,1);w16(p+6,1);w32(p+8,length);
}
void geometry(uint8_t raw[320],float y){
    std::memset(raw,0,320);prefix(raw,'B',320);w32(raw+12,3);w32(raw+16,3);w32(raw+20,1);
    w16(raw+24,80);w16(raw+26,12);w16(raw+28,4);
    for(uint32_t i=0;i<3;++i){
        uint8_t* b=raw+32+80*i;uint8_t* d=raw+272+12*i;
        wf(b,i==1?3.0f:1.0f);wf(b+4,i==2?y+2.0f:y);wf(b+20,1.0f);
        for(uint32_t j=0;j<4;++j)wf(b+24+4*j,1.0f);
        wf(b+56,1.0f);wf(d,2.0f);w32(raw+308+4*i,i);
    }
}
void frame(uint8_t raw[368],int64_t session,uint64_t seq,uint32_t width,uint32_t height,int64_t a,int64_t b,bool swap){
    std::memset(raw,0,368);prefix(raw,'F',368);w32(raw+12,4);w64(raw+16,uint64_t(session));w64(raw+24,seq);
    w32(raw+32,width);w32(raw+36,height);w32(raw+40,Clear);
    for(uint32_t i=0;i<4;++i){
        uint8_t* d=raw+48+80*i;w64(d,uint64_t(i%2?b:a));w32(d+8,i/2);w32(d+12,i<2?Red:Blue);
        wf(d+16,((i<2)==swap)?0.5f:0.0f);w32(d+20,1);w32(d+24,48);
        wf(d+32,2.0f);wf(d+44,1.0f);wf(d+52,1.0f);wf(d+72,1.0f);
    }
}
uint32_t pixel(const uint8_t* raw,uint32_t x,uint32_t y){
    const uint8_t* p=raw+4u*(33u*y+x);
    return uint32_t(p[0])|(uint32_t(p[1])<<8)|(uint32_t(p[2])<<16)|(uint32_t(p[3])<<24);
}
bool sentinel(const uint8_t* raw,size_t n){
    for(size_t i=0;i<n;++i)if(raw[i]!=0xa5)return false;
    return true;
}
void print_hex(const char* name,const uint8_t* raw,size_t count){
    std::printf("%s=",name);for(size_t i=0;i<count;++i)std::printf("%02x",unsigned(raw[i]));std::putchar('\n');
}
struct SessionGuard {
    int64_t h=0;
    ~SessionGuard(){if(h>0&&wg3_warp_close(h)!=WG3W_OK)std::fprintf(stderr,"owned session cleanup refused\n");}
    bool close(){if(wg3_warp_close(h)!=WG3W_OK)return false;h=0;return true;}
};
struct ForeignCall {int64_t session;const uint8_t* packet;int32_t status;int64_t result;};
DWORD WINAPI foreign_upload(void* raw){
    auto& call=*static_cast<ForeignCall*>(raw);
    call.status=wg3_warp_upload(call.session,call.packet,320,&call.result);
    return 0;
}
bool equal_witness(const Wg3WarpWitness& w,uint64_t sequence,uint64_t uploads,uint32_t resources){
    return w.backend==WG3W_EXPLICIT_WARP&&w.software==1&&w.adapter_luid_match==1&&w.completed==1&&
           w.pitch==256&&w.active_bytes==2244&&w.resources==resources&&w.sequence==sequence&&
           w.uploads==uploads&&w.fence_value==sequence;
}
int selected(){
    SessionGuard session,other,reopened;
    int64_t a=0,b=0,c=0,out=0;
    uint8_t ga[320],gb[320],f[368],pixels[2244],previous[2244];
    size_t n=0,written=0;Wg3WarpWitness witness{};
    CHECK(wg3_warp_open(33,17,1,1,&out)==WG3W_UNSUPPORTED&&out==0);
    CHECK(wg3_warp_open(33,17,2,1,&out)==WG3W_UNSUPPORTED&&out==0);
    CHECK(wg3_warp_open(33,17,WG3W_EXPLICIT_WARP,2,&out)==WG3W_UNSUPPORTED&&out==0);
    CHECK(wg3_warp_open(2048,2048,WG3W_EXPLICIT_WARP,1,&out)==WG3W_LIMIT&&out==0);
    const auto opened=wg3_warp_open(33,17,WG3W_EXPLICIT_WARP,WG3W_FIXED_POSITION,&session.h);
    if(opened!=WG3W_OK){
        const auto error=wg3_warp_last_open_failure();
        std::fprintf(stderr,"explicit WARP open failed status=%d stage=%u HRESULT=0x%08x\n",
                     opened,unsigned(error.stage),unsigned(uint32_t(error.hresult)));
        return 1;
    }
    geometry(ga,3.0f);geometry(gb,10.0f);
    CHECK(wg3_warp_upload(session.h,ga,sizeof(ga),&a)==WG3W_OK&&a>0);
    CHECK(wg3_warp_upload(session.h,gb,sizeof(gb),&b)==WG3W_OK&&b>0&&a!=b);
    ga[0]=0;out=123;CHECK(wg3_warp_upload(session.h,ga,sizeof(ga),&out)==WG3W_INVALID&&out==0);
    ForeignCall foreign{session.h,gb,-1,123};
    HANDLE worker=CreateThread(nullptr,0,foreign_upload,&foreign,0,nullptr);CHECK(worker!=nullptr);
    // Worker only performs an owner refusal; never enters a device path. If
    // wait fails, terminate the test process rather than return into a live stack.
    const DWORD joined=WaitForSingleObject(worker,5000);
    if(joined!=WAIT_OBJECT_0){std::fprintf(stderr,"owner refusal join failed\n");ExitProcess(1);}
    CHECK(CloseHandle(worker)!=FALSE);
    CHECK(foreign.status==WG3W_OWNER&&foreign.result==0);
    frame(f,session.h,1,33,17,a,b,false);
    CHECK(wg3_warp_readback_length(session.h,1,sizeof(pixels),&n)==WG3W_NO_FRAME&&n==0);
    f[44]=1;CHECK(wg3_warp_submit(session.h,f,sizeof(f))==WG3W_INVALID);f[44]=0;
    CHECK(wg3_warp_submit(session.h,f,sizeof(f))==WG3W_OK);
    CHECK(wg3_warp_submit(session.h,f,sizeof(f))==WG3W_STALE);
    std::memset(pixels,0xa5,sizeof(pixels));
    CHECK(wg3_warp_readback(session.h,1,pixels,sizeof(pixels)-1,&written)==WG3W_CAP&&written==0&&sentinel(pixels,sizeof(pixels)));
    CHECK(wg3_warp_readback(session.h,2,pixels,sizeof(pixels),&written)==WG3W_STALE&&written==0&&sentinel(pixels,sizeof(pixels)));
    CHECK(wg3_warp_readback_length(session.h,1,sizeof(pixels),&n)==WG3W_OK&&n==sizeof(pixels));
    CHECK(wg3_warp_readback(session.h,1,pixels,sizeof(pixels),&written)==WG3W_OK&&written==sizeof(pixels));
    CHECK(pixel(pixels,2,3)==Clear&&pixel(pixels,3,3)==Red&&pixel(pixels,7,3)==Blue);
    CHECK(pixel(pixels,3,10)==Red&&pixel(pixels,7,10)==Blue&&pixel(pixels,32,16)==Clear);
    CHECK(wg3_warp_witness(session.h,&witness)==WG3W_OK&&equal_witness(witness,1,2,2));
    std::memcpy(previous,pixels,sizeof(pixels));print_hex("FRAME1",pixels,sizeof(pixels));
    frame(f,session.h,2,33,17,a,b,true);
    f[44]=1;CHECK(wg3_warp_submit(session.h,f,sizeof(f))==WG3W_INVALID);f[44]=0;
    CHECK(wg3_warp_readback(session.h,1,pixels,sizeof(pixels),&written)==WG3W_OK&&
          written==sizeof(pixels)&&std::memcmp(previous,pixels,sizeof(pixels))==0);
    CHECK(wg3_warp_submit(session.h,f,sizeof(f))==WG3W_OK);
    CHECK(wg3_warp_readback(session.h,2,pixels,sizeof(pixels),&written)==WG3W_OK&&written==sizeof(pixels));
    CHECK(pixel(pixels,3,3)==Blue&&pixel(pixels,7,3)==Red);
    CHECK(pixel(pixels,3,10)==Blue&&pixel(pixels,7,10)==Red&&pixel(pixels,32,16)==Clear);
    CHECK(wg3_warp_witness(session.h,&witness)==WG3W_OK&&equal_witness(witness,2,2,2));
    print_hex("FRAME2",pixels,sizeof(pixels));
    CHECK(wg3_warp_open(7,5,WG3W_EXPLICIT_WARP,1,&other.h)==WG3W_OK&&other.h!=session.h);
    CHECK(wg3_warp_upload(other.h,gb,sizeof(gb),&c)==WG3W_OK&&c!=a&&c!=b);
    frame(f,other.h,1,7,5,b,c,false);CHECK(wg3_warp_submit(other.h,f,sizeof(f))==WG3W_STALE);
    CHECK(wg3_warp_retire(other.h,a)==WG3W_STALE);CHECK(other.close());
    CHECK(wg3_warp_retire(session.h,a)==WG3W_OK&&wg3_warp_retire(session.h,a)==WG3W_STALE);
    CHECK(wg3_warp_upload(session.h,gb,sizeof(gb),&c)==WG3W_OK&&c!=a&&c!=b);
    frame(f,session.h,3,33,17,a,b,false);CHECK(wg3_warp_submit(session.h,f,sizeof(f))==WG3W_STALE);
    CHECK(wg3_warp_witness(session.h,&witness)==WG3W_OK&&equal_witness(witness,2,3,2));
    const int64_t retired=session.h;CHECK(session.close());
    CHECK(wg3_warp_close(retired)==WG3W_STALE&&wg3_warp_submit(retired,f,sizeof(f))==WG3W_STALE);
    CHECK(wg3_warp_open(33,17,WG3W_EXPLICIT_WARP,1,&reopened.h)==WG3W_OK&&reopened.h!=retired);
    CHECK(wg3_warp_readback_length(reopened.h,1,sizeof(pixels),&n)==WG3W_NO_FRAME&&n==0);
    CHECK(wg3_warp_retire(reopened.h,b)==WG3W_STALE&&reopened.close());
    std::printf("WARP explicit software=1 LUID-match=1 completed frames=2 extent=33x17 pitch=256 active=2244 uploads=2 reset/stale/refusal OK\n");
    return 0;
}
} // namespace
int main(int argc,char**){return argc==1?selected():2;}
