/* Independent exact WGGB/1 + WGGF/1 fixed profile parser for the future
 * compiler-owned graphics provider. No OS/GPU calls; no allocation. */
#include "GraphicsPacketV1.h"
#include <float.h>
#include <limits.h>
#include <string.h>

typedef char Wg3Binary32[(CHAR_BIT==8&&sizeof(float)==4&&FLT_RADIX==2&&FLT_MANT_DIG==24&&FLT_MAX_EXP==128)?1:-1];

static uint16_t u16(const uint8_t *p) {
    return (uint16_t)((uint16_t)p[0]|((uint16_t)p[1]<<8));
}
static uint32_t u32(const uint8_t *p) {
    return (uint32_t)p[0]|((uint32_t)p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);
}
static uint64_t u64(const uint8_t *p) {
    return (uint64_t)u32(p)|((uint64_t)u32(p+4)<<32);
}
static double absd(double x) { return x<0.0?-x:x; }
static int lane(const uint8_t *p,double cap,double *out) {
    uint32_t bits=u32(p);
    /* Refuse infinities/NaNs before conversion (including signaling NaN). */
    if((bits&UINT32_C(0x7f800000))==UINT32_C(0x7f800000))return 0;
    float f;
    memcpy(&f,&bits,sizeof(f));
    const double d=(double)f;
    if(absd(d)>cap)return 0;
    *out=d;
    return 1;
}
static int prefix(const uint8_t *raw,uint8_t type,size_t length) {
    return raw[0]=='W'&&raw[1]=='G'&&raw[2]=='G'&&raw[3]==type&&
           u16(raw+4)==1&&u16(raw+6)==1&&u32(raw+8)==length;
}
static int opaque(uint32_t rgba){return (rgba>>24)==255u;}
static int extent(uint32_t w,uint32_t h) {
    return w>=1&&w<=2048&&h>=1&&h<=2048&&(uint64_t)w*h<=WG3_MAX_PIXELS;
}
static int handle_shape(uint64_t word) {
    return word>=17&&word<=(uint64_t)WG3_MAX_GENERATION*16u+WG3_RESOURCE_SLOTS&&
           word%16u>=1&&word%16u<=WG3_RESOURCE_SLOTS;
}
Wg3ParseCode wg3_parse_geometry(const uint8_t *raw,size_t length,Wg3GeometryInfo *out) {
    if(!raw||!out||length<32||length>WG3_MAX_GEOMETRY)return WG3_GEOMETRY_EXTENT;
    if(!prefix(raw,'B',length)||u16(raw+24)!=80||u16(raw+26)!=12||
       u16(raw+28)!=4||u16(raw+30)!=0)return WG3_GEOMETRY_HEADER;
    const uint32_t v=u32(raw+12),n=u32(raw+16),j=u32(raw+20);
    if(v<3||v>WG3_MAX_VERTICES||n<3||n>WG3_MAX_INDICES||n%3u||
       j<1||j>WG3_MAX_JOINTS||length!=32u+92u*v+4u*n)return WG3_GEOMETRY_SHAPE;
    const uint32_t delta=32u+80u*v,index=delta+12u*v;
    for(uint32_t k=0;k<v;++k){
        const uint8_t *b=raw+32u+80u*k,*d=raw+delta+12u*k;
        double value,sum=0.0;
        for(uint32_t l=0;l<3;++l){
            if(!lane(b+4u*l,1000000.0,&value)||!lane(b+12u+4u*l,1.0,&value)||
               !lane(d+4u*l,1000000.0,&value))return WG3_GEOMETRY_FINITE;
        }
        if(!lane(b+72,0.0,&value)||!lane(b+76,0.0,&value))return WG3_GEOMETRY_TEXTURE;
        for(uint32_t l=0;l<4;++l){
            double color,slot,weight;
            if(!lane(b+24u+4u*l,1.0,&color)||color!=1.0||
               !lane(b+40u+4u*l,128.0,&slot)||slot<0.0||slot>=(double)j||
               (double)(uint32_t)slot!=slot||
               !lane(b+56u+4u*l,1.0,&weight)||weight<0.0)return WG3_GEOMETRY_LANE;
            sum+=weight;
        }
        if(absd(sum-1.0)>0.00001)return WG3_GEOMETRY_WEIGHT_SUM;
    }
    for(uint32_t k=0;k<n;k+=3){
        const uint8_t *p=raw+index+4u*k;
        const uint32_t a=u32(p),b=u32(p+4),c=u32(p+8);
        if(a>=v||b>=v||c>=v||a==b||a==c||b==c)return WG3_GEOMETRY_INDEX;
    }
    const Wg3GeometryInfo result={v,n,j,32,delta,index};
    *out=result;
    return WG3_PARSE_OK;
}
Wg3ParseCode wg3_parse_frame(const uint8_t *raw,size_t length,Wg3FrameInfo *out) {
    if(!raw||!out||length<48||length>WG3_MAX_FRAME)return WG3_FRAME_EXTENT;
    if(!prefix(raw,'F',length)||u32(raw+44)!=0)return WG3_FRAME_HEADER;
    const uint32_t draws=u32(raw+12),width=u32(raw+32),height=u32(raw+36),clear=u32(raw+40);
    const uint64_t owner=u64(raw+16),sequence=u64(raw+24);
    if(draws<1||draws>WG3_MAX_DRAWS||!owner||owner>INT64_MAX||
       !sequence||sequence>INT64_MAX||!extent(width,height)||!opaque(clear))return WG3_FRAME_SHAPE;
    Wg3FrameInfo result={0};
    result.owner=owner;result.sequence=sequence;result.width=width;
    result.height=height;result.clear_rgba=clear;result.draws=draws;
    size_t at=48;
    int32_t actor=-1;
    uint32_t color=0,weight_bits=0,seen=0;
    for(uint32_t k=0;k<draws;++k){
        if(at>length||length-at<32)return WG3_DRAW_EXTENT;
        const uint8_t *d=raw+at;
        const uint64_t handle=u64(d);
        const uint32_t a=u32(d+8),c=u32(d+12),bits=u32(d+16),j=u32(d+20),bytes=u32(d+24);
        double weight;
        if(!handle_shape(handle)||a>=WG3_RESOURCE_SLOTS||!opaque(c)||
           !lane(d+16,1024.0,&weight)||j<1||j>WG3_MAX_JOINTS||bytes!=48u*j||
           u32(d+28)!=0||bytes>length-at-32)return WG3_DRAW_SHAPE;
        if((int32_t)a!=actor){
            if((int32_t)a!=actor+1)return WG3_ACTOR_ORDER;
            actor=(int32_t)a;color=c;weight_bits=bits;seen=0;
        }
        if(c!=color||bits!=weight_bits)return WG3_ACTOR_MISMATCH;
        const uint32_t bit=UINT32_C(1)<<((uint32_t)(handle%16u)-1u);
        if(seen&bit)return WG3_DUPLICATE_ACTOR_RESOURCE;
        seen|=bit;
        for(uint32_t i=0;i<bytes;i+=4){
            double value;
            if(!lane(d+32u+i,4096.0,&value))return WG3_PALETTE_FINITE;
        }
        const Wg3DrawInfo info={handle,a,c,bits,j,(uint32_t)(at+32),bytes};
        result.draw[k]=info;
        at+=32u+bytes;
    }
    if(at!=length)return WG3_FRAME_TAIL;
    *out=result;
    return WG3_PARSE_OK;
}
