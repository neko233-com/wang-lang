/* Maintainer direct provider fixture. Actual execution required separately. */
#include "FontProvider.h"
#include <CommonCrypto/CommonDigest.h>
#include <assert.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define TAG(a,b,c,d) ((uint32_t)(a)<<24|(uint32_t)(b)<<16|(uint32_t)(c)<<8|(uint32_t)(d))
static void hash(const unsigned char*p,int64_t n,unsigned char out[32]){assert(n>=0&&n<=UINT32_MAX);CC_SHA256(p,(CC_LONG)n,out);}
static uint32_t u32(const uint8_t*p){return (uint32_t)p[0]|(uint32_t)p[1]<<8|(uint32_t)p[2]<<16|(uint32_t)p[3]<<24;}
static int32_t i32(const uint8_t*p){uint32_t n=u32(p);return n<=INT32_MAX?(int32_t)n:(int32_t)((int64_t)n-INT64_C(4294967296));}
static int64_t open_font(const char*path,uint8_t digest[32]){
    FILE*f=fopen(path,"rb");assert(f);assert(!fseek(f,0,SEEK_END));long n=ftell(f);assert(n>0&&n<65536);rewind(f);
    uint8_t*p=malloc((size_t)n);assert(p&&fread(p,1,(size_t)n,f)==(size_t)n&&!fclose(f));
    hash(p,n,digest);int64_t upload=0,face=0;assert(wg_font_begin((size_t)n,digest,0,&upload)==WF_OK);
    assert(wg_font_append(upload,0,p,(size_t)n)==WF_OK);free(p);assert(wg_font_finish(upload,hash,&face)==WF_OK);return face;
}
static uint8_t a[WF_OUTLINE_CAP],b[WF_OUTLINE_CAP],before[WF_MASK_CAP],after[WF_MASK_CAP],shape1[WF_SHAPE_CAP],shape2[WF_SHAPE_CAP];
static void head(const uint8_t*p,size_t n,const uint8_t digest[32],uint32_t glyph,uint32_t contours,uint32_t commands,const int32_t box[4]){
    assert(n==WF_OUTLINE_HEADER+(size_t)commands*WF_OUTLINE_RECORD&&!memcmp(p,"WFO1",4)&&!memcmp(p+4,digest,32));
    assert(u32(p+36)==0&&u32(p+40)==glyph&&u32(p+44)==1000&&(u32(p+48)&~3u)==0&&u32(p+52)==contours&&u32(p+56)==commands);
    for(unsigned i=0;i<4;i++)assert(i32(p+60+i*4)==box[i]);
    assert(u32(p+76)==WF_OUTLINE_RECORD);
}
static void row(const uint8_t*p,unsigned i,uint32_t op,int32_t a,int32_t b,int32_t c,int32_t d,int32_t e,int32_t f){
    const uint8_t*r=p+WF_OUTLINE_HEADER+(size_t)i*WF_OUTLINE_RECORD;
    assert(u32(r)==op&&i32(r+4)==a&&i32(r+8)==b&&i32(r+12)==c&&i32(r+16)==d&&i32(r+20)==e&&i32(r+24)==f);
}
static void quad(const uint8_t*p,int32_t dx,int32_t dy){
    row(p,0,1,dx,dy,0,0,0,0);row(p,1,3,250+dx,700+dy,500+dx,dy,0,0);
    row(p,2,2,dx,dy,0,0,0,0);row(p,3,5,0,0,0,0,0,0);
}
static void *foreign(void*p){
    size_t got=99;uint8_t local[WF_OUTLINE_HEADER];assert(wg_font_outline(*(int64_t*)p,1,local,sizeof(local),&got)==WF_OWNER&&got==0);return NULL;
}
int main(int argc,char**argv){
    assert(argc==3);uint8_t digest[32],cffdigest[32];int64_t f=open_font(argv[1],digest),cff=open_font(argv[2],cffdigest);size_t got=99,n=0,m=0,s1=0,s2=0;
    assert(wg_font_shape(f,48,1,TAG('L','a','t','n'),"en",2,NULL,0,"A",1,0,shape1,sizeof(shape1),&s1)==WF_OK);
    assert(wg_font_raster(f,1,48,1,2,0,before,sizeof(before),&n)==WF_OK);
    assert(wg_font_outline(f,1,a,sizeof(a),&got)==WF_OK);const int32_t original[4]={0,0,500,700};
    head(a,got,digest,1,1,4,original);quad(a,0,0);
    assert(wg_font_outline(f,1,b,sizeof(b),&m)==WF_OK&&m==got&&!memcmp(a,b,m));
    assert(wg_font_raster(f,1,48,1,2,0,after,sizeof(after),&m)==WF_OK&&m==n&&!memcmp(before,after,n));
    assert(wg_font_shape(f,48,1,TAG('L','a','t','n'),"en",2,NULL,0,"A",1,0,shape2,sizeof(shape2),&s2)==WF_OK&&s1==s2&&!memcmp(shape1,shape2,s1));
    const int32_t composite[4]={100,-50,600,650};
    assert(wg_font_outline(f,2,a,sizeof(a),&got)==WF_OK);head(a,got,digest,2,1,4,composite);quad(a,100,-50);
    const int32_t empty[4]={0,0,0,0};
    assert(wg_font_outline(f,3,a,sizeof(a),&got)==WF_OK);head(a,got,digest,3,0,0,empty);
    const int32_t two[4]={0,0,500,500};
    assert(wg_font_outline(f,4,a,sizeof(a),&got)==WF_OK);head(a,got,digest,4,2,12,two);
    row(a,0,1,0,0,0,0,0,0);row(a,1,2,0,500,0,0,0,0);row(a,2,2,500,500,0,0,0,0);row(a,3,2,500,0,0,0,0,0);row(a,4,2,0,0,0,0,0,0);row(a,5,5,0,0,0,0,0,0);
    row(a,6,1,100,100,0,0,0,0);row(a,7,2,400,100,0,0,0,0);row(a,8,2,400,400,0,0,0,0);row(a,9,2,100,400,0,0,0,0);row(a,10,2,100,100,0,0,0,0);row(a,11,5,0,0,0,0,0,0);
    const int32_t cubic[4]={100,0,500,400};
    assert(wg_font_outline(cff,1,a,sizeof(a),&got)==WF_OK);head(a,got,cffdigest,1,1,4,cubic);
    row(a,0,1,100,0,0,0,0,0);row(a,1,4,100,400,500,400,500,0);row(a,2,2,100,0,0,0,0,0);row(a,3,5,0,0,0,0,0,0);
    /* Before-output failures leave exact sentinel and got=0. */
    memset(a,0xa5,sizeof(a));assert(wg_font_outline(f,1,a,WF_OUTLINE_HEADER,&got)==WF_LIMIT&&got==0);
    assert(wg_font_outline(f,0,a,sizeof(a),&got)==WF_INVALID&&got==0);
    assert(wg_font_outline(f,1,a,WF_OUTLINE_HEADER-1,&got)==WF_INVALID&&got==0);
    assert(wg_font_outline(f,INT32_MAX,a,sizeof(a),&got)==WF_MISSING&&got==0);
    assert(wg_font_outline(f,5,a,sizeof(a),&got)==WF_LIMIT&&got==0);
    assert(wg_font_outline(f,6,a,sizeof(a),&got)==WF_LIMIT&&got==0);
    for(size_t k=0;k<sizeof(a);k++)assert(a[k]==0xa5);
    pthread_t t;assert(!pthread_create(&t,NULL,foreign,&f)&&!pthread_join(t,NULL));
    assert(wg_font_close(f)==WF_OK&&wg_font_outline(f,1,a,sizeof(a),&got)==WF_HANDLE&&got==0);
    assert(wg_font_close(cff)==WF_OK);
    puts("WFO1 exact synthetic quadratic/composite/cubic/empty/contours, cap and owner negatives; shape/raster state unchanged");return 0;
}
