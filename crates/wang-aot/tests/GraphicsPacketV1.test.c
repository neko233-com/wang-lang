/* Maintainer-only inert parser fixture. No provider or GPU calls. */
#include "../src/GraphicsPacketV1.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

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
static void frame(uint8_t raw[368],int swap){
    memset(raw,0,368);prefix(raw,'F',368);w32(raw+12,4);w64(raw+16,7);w64(raw+24,swap?2:1);
    w32(raw+32,33);w32(raw+36,17);w32(raw+40,UINT32_C(0xff030201));
    for(uint32_t i=0;i<4;++i){
        uint8_t *d=raw+48+80*i;
        w64(d,17+i%2);w32(d+8,i/2);w32(d+12,i<2?UINT32_C(0xff0000ff):UINT32_C(0xffff0000));
        wf(d+16,((i<2)==(swap!=0))?0.5f:0.0f);w32(d+20,1);w32(d+24,48);
        wf(d+32,2.0f);wf(d+44,1.0f);wf(d+52,1.0f);wf(d+72,1.0f);
    }
}
static void print_hex(const char *name,const uint8_t *raw,size_t length){
    printf("%s=",name);
    for(size_t i=0;i<length;++i)printf("%02x",(unsigned)raw[i]);
    putchar('\n');
}
static unsigned controls=0;
static void geometry_bad(uint8_t *raw,size_t length,Wg3ParseCode reason){
    Wg3GeometryInfo out;memset(&out,0xa5,sizeof(out));uint8_t old[sizeof(out)];memcpy(old,&out,sizeof(out));
    assert(wg3_parse_geometry(raw,length,&out)==reason);
    assert(memcmp(old,&out,sizeof(out))==0);++controls;
}
static void frame_bad(uint8_t *raw,size_t length,Wg3ParseCode reason){
    Wg3FrameInfo out;memset(&out,0xa5,sizeof(out));uint8_t old[sizeof(out)];memcpy(old,&out,sizeof(out));
    assert(wg3_parse_frame(raw,length,&out)==reason);
    assert(memcmp(old,&out,sizeof(out))==0);++controls;
}
int main(void){
    uint8_t g[320],f[368];
    geometry(g,3.0f);Wg3GeometryInfo info={0};
    assert(wg3_parse_geometry(g,sizeof(g),&info)==WG3_PARSE_OK);
    assert(info.vertices==3&&info.indices==3&&info.joints==1&&info.base_offset==32&&info.delta_offset==272&&info.index_offset==308);
    frame(f,0);Wg3FrameInfo fi={0};
    assert(wg3_parse_frame(f,sizeof(f),&fi)==WG3_PARSE_OK);
    assert(fi.owner==7&&fi.sequence==1&&fi.width==33&&fi.height==17&&fi.draws==4);
    assert(fi.draw[0].handle==17&&fi.draw[1].handle==18&&fi.draw[2].actor==1&&fi.draw[3].palette_offset==320);
    assert(fi.draw[0].weight_bits==0&&fi.draw[3].weight_bits==UINT32_C(0x3f000000));
    print_hex("WGGB",g,sizeof(g));print_hex("WGGF",f,sizeof(f));
    frame(f,1);assert(wg3_parse_frame(f,sizeof(f),&fi)==WG3_PARSE_OK);
    assert(fi.sequence==2&&fi.draw[0].weight_bits==UINT32_C(0x3f000000)&&fi.draw[3].weight_bits==0);

    geometry_bad(NULL,320,WG3_GEOMETRY_EXTENT);geometry_bad(g,31,WG3_GEOMETRY_EXTENT);
    g[4]=2;geometry_bad(g,320,WG3_GEOMETRY_HEADER);g[4]=1;
    w32(g+12,4097);geometry_bad(g,320,WG3_GEOMETRY_SHAPE);w32(g+12,3);
    w32(g+20,129);geometry_bad(g,320,WG3_GEOMETRY_SHAPE);w32(g+20,1);
    w32(g+32,UINT32_C(0x7fc00000));geometry_bad(g,320,WG3_GEOMETRY_FINITE);wf(g+32,1.0f);
    wf(g+104,0.25f);geometry_bad(g,320,WG3_GEOMETRY_TEXTURE);wf(g+104,0.0f);
    wf(g+56,0.5f);geometry_bad(g,320,WG3_GEOMETRY_LANE);wf(g+56,1.0f);
    wf(g+72,0.5f);geometry_bad(g,320,WG3_GEOMETRY_LANE);wf(g+72,0.0f);
    wf(g+88,0.5f);geometry_bad(g,320,WG3_GEOMETRY_WEIGHT_SUM);wf(g+88,1.0f);
    w32(g+308,3);geometry_bad(g,320,WG3_GEOMETRY_INDEX);w32(g+308,0);
    w32(g+312,0);geometry_bad(g,320,WG3_GEOMETRY_INDEX);w32(g+312,1);
    assert(wg3_parse_geometry(g,320,&info)==WG3_PARSE_OK);

    frame(f,0);
    frame_bad(NULL,368,WG3_FRAME_EXTENT);frame_bad(f,47,WG3_FRAME_EXTENT);
    f[44]=1;frame_bad(f,368,WG3_FRAME_HEADER);f[44]=0;
    w32(f+12,17);frame_bad(f,368,WG3_FRAME_SHAPE);w32(f+12,4);
    w64(f+16,UINT64_C(0x8000000000000000));frame_bad(f,368,WG3_FRAME_SHAPE);w64(f+16,7);
    w64(f+24,0);frame_bad(f,368,WG3_FRAME_SHAPE);w64(f+24,1);
    w32(f+32,2048);w32(f+36,2048);frame_bad(f,368,WG3_FRAME_SHAPE);w32(f+32,33);w32(f+36,17);
    w64(f+48,16);frame_bad(f,368,WG3_DRAW_SHAPE);w64(f+48,17);
    w32(f+64,UINT32_C(0x7fc00000));frame_bad(f,368,WG3_DRAW_SHAPE);wf(f+64,0.0f);
    w32(f+72,47);frame_bad(f,368,WG3_DRAW_SHAPE);w32(f+72,48);
    w32(f+56,1);frame_bad(f,368,WG3_ACTOR_ORDER);w32(f+56,0);
    wf(f+144,0.25f);frame_bad(f,368,WG3_ACTOR_MISMATCH);wf(f+144,0.0f);
    w32(f+144,UINT32_C(0x80000000));frame_bad(f,368,WG3_ACTOR_MISMATCH);wf(f+144,0.0f);
    w64(f+128,17);frame_bad(f,368,WG3_DUPLICATE_ACTOR_RESOURCE);w64(f+128,18);
    w32(f+80,UINT32_C(0x7f800000));frame_bad(f,368,WG3_PALETTE_FINITE);wf(f+80,2.0f);
    w32(f+12,3);frame_bad(f,368,WG3_FRAME_TAIL);w32(f+12,4);
    w32(f+8,80);frame_bad(f,80,WG3_DRAW_SHAPE);w32(f+8,368);
    assert(wg3_parse_frame(f,368,&fi)==WG3_PARSE_OK);
    printf("WGGB 320 bytes, WGGF 368 bytes, 3 positives, %u exact refusal controls\n",controls);
    return 0;
}
