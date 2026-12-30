/* Maintainer proof only: independent FT library/face full bitmap oracle,
 * direct include permits forged internal span controls without a new API. */
#include "FontProvider.c"
#include <CommonCrypto/CommonDigest.h>
#include <assert.h>
#include <stdio.h>
static void hash(const unsigned char*p,int64_t n,unsigned char out[32]){assert(n>=0&&n<=UINT32_MAX);CC_SHA256(p,(CC_LONG)n,out);}
static int32_t i32(const uint8_t*p){uint32_t n=read32(p);return n<=INT32_MAX?(int32_t)n:(int32_t)((int64_t)n-INT64_C(4294967296));}
static uint8_t *read_font(const char*path,size_t*n){FILE*f=fopen(path,"rb");assert(f&&!fseek(f,0,SEEK_END));long len=ftell(f);assert(len>0&&len<=32*1024*1024);rewind(f);uint8_t*p=malloc((size_t)len);assert(p&&fread(p,1,(size_t)len,f)==(size_t)len&&!fclose(f));*n=(size_t)len;return p;}
static int64_t open_font(const uint8_t*p,size_t n,uint8_t digest[32]){hash(p,(int64_t)n,digest);int64_t u=0,f=0;assert(wg_font_begin(n,digest,0,&u)==WF_OK);for(size_t i=0;i<n;){size_t k=n-i;if(k>1024*1024)k=1024*1024;assert(wg_font_append(u,i,p+i,k)==WF_OK);i+=k;}assert(wg_font_finish(u,hash,&f)==WF_OK);return f;}
static uint8_t tile[WF_REGION_CAP],repeat[WF_REGION_CAP],small[WF_MASK_CAP],shape_before[WF_SHAPE_CAP],shape_after[WF_SHAPE_CAP];
static size_t total_tiles,total_pixels,total_ink;
static FT_Int32 oracle_flags(int hint){switch(hint){case 0:return FT_LOAD_NO_BITMAP|FT_LOAD_TARGET_NORMAL;case 1:return FT_LOAD_NO_BITMAP|FT_LOAD_FORCE_AUTOHINT|FT_LOAD_TARGET_NORMAL;case 2:return FT_LOAD_NO_BITMAP|FT_LOAD_FORCE_AUTOHINT|FT_LOAD_TARGET_LIGHT;default:return FT_LOAD_NO_BITMAP|FT_LOAD_NO_HINTING;}}
static void compare(FT_Face f,int64_t handle,const uint8_t digest[32],int glyph,int ppem,int px,int py,int hint){
    assert(!FT_Set_Char_Size(f,0,ppem*16,72,72));FT_Vector phase={px*16,-py*16};FT_Set_Transform(f,NULL,&phase);
    assert(!FT_Load_Glyph(f,(FT_UInt)glyph,oracle_flags(hint)));FT_GlyphSlot g=f->glyph;assert(g->format==FT_GLYPH_FORMAT_OUTLINE);
    FT_BBox control={0};if(g->outline.n_points)FT_Outline_Get_CBox(&g->outline,&control);
    int32_t ax=(int32_t)g->advance.x,ay=(int32_t)g->advance.y;
    assert(!FT_Render_Glyph(g,FT_RENDER_MODE_NORMAL));FT_Bitmap*b=&g->bitmap;
    int left=g->bitmap_left,top=-g->bitmap_top,w=(int)b->width,h=(int)b->rows;
    assert(w>=0&&h>=0&&w<=1024&&h<=1024&&b->pitch>=w);if(w&&h)assert(b->pixel_mode==FT_PIXEL_MODE_GRAY&&b->num_grays==256);
    int cl=(int)floor64(control.xMin),ct=-(int)ceil64(control.yMax),cr=(int)ceil64(control.xMax),cb=-(int)floor64(control.yMin);
    /* Entire independent bitmap plus margin, deliberately odd tile sizes. */
    for(int y=top-3;y<top+h+3;y+=61){int th=top+h+3-y;if(th>61)th=61;
        for(int x=left-3;x<left+w+3;x+=73){int tw=left+w+3-x;if(tw>73)tw=73;size_t got=0,n=0;
            assert(wg_font_raster_region(handle,glyph,ppem,px,py,hint,x,y,tw,th,tile,sizeof(tile),&got)==WF_OK);
            assert(got==WF_REGION_HEADER+(size_t)tw*th&&!memcmp(tile,"WFR1",4)&&!memcmp(tile+4,digest,32));
            assert(read32(tile+36)==0&&read32(tile+40)==(uint32_t)glyph&&read32(tile+44)==(uint32_t)ppem&&read32(tile+48)==(uint32_t)px&&read32(tile+52)==(uint32_t)py&&read32(tile+56)==(uint32_t)hint);
            assert(i32(tile+60)==x&&i32(tile+64)==y&&read32(tile+68)==(uint32_t)tw&&read32(tile+72)==(uint32_t)th);
            assert(i32(tile+76)==cl&&i32(tile+80)==ct&&i32(tile+84)==cr&&i32(tile+88)==cb&&i32(tile+92)==ax&&i32(tile+96)==ay&&read32(tile+100)==(uint32_t)(tw*th)&&read32(tile+104)==0);
            assert(wg_font_raster_region(handle,glyph,ppem,px,py,hint,x,y,tw,th,repeat,sizeof(repeat),&n)==WF_OK&&got==n&&!memcmp(tile,repeat,n));
            for(int j=0;j<th;++j)for(int i=0;i<tw;++i){int bx=x+i-left,by=y+j-top;uint8_t v=bx>=0&&bx<w&&by>=0&&by<h?b->buffer[(size_t)by*(size_t)b->pitch+(size_t)bx]:0;assert(tile[WF_REGION_HEADER+(size_t)j*tw+i]==v);total_ink+=(v!=0);++total_pixels;}++total_tiles;
        }
    }
    if(ppem<=256){size_t got=0;assert(wg_font_raster(handle,glyph,ppem,px,py,hint,small,sizeof(small),&got)==WF_OK);unsigned sw=small[4]|(unsigned)small[5]<<8,sh=small[6]|(unsigned)small[7]<<8;assert(sw==(unsigned)(w&&h?w:0)&&sh==(unsigned)(w&&h?h:0));assert(i32(small+8)==left&&i32(small+12)==top&&i32(small+16)==ax&&i32(small+20)==ay);for(unsigned yy=0;yy<sh;++yy)assert(!memcmp(small+28+(size_t)yy*sw,b->buffer+(size_t)yy*(size_t)b->pitch,sw));}
}
static void*foreign(void*p){uint8_t b[WF_REGION_HEADER+1];size_t got=99;assert(wg_font_raster_region(*(int64_t*)p,1,384,0,0,0,0,0,1,1,b,sizeof(b),&got)==WF_OWNER&&got==0);return NULL;}
static void span_controls(void){uint8_t pixels[4]={0};RegionWire a={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};FT_Span span={.x=-1,.len=2,.coverage=42};region_spans(0,1,&span,&a);assert(!a.failed&&a.count==2&&pixels[0]==42&&pixels[1]==42);region_spans(0,1,&span,&a);assert(a.failed);RegionWire b={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};span.x=-2;region_spans(0,1,&span,&b);assert(b.failed&&b.count==0);RegionWire c={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};span.x=-1;region_spans(INT32_MIN,1,&span,&c);assert(c.failed&&c.count==0);RegionWire terminal={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};span.x=1;span.len=0;uint8_t before[4];memcpy(before,pixels,4);region_spans(0,1,&span,&terminal);assert(!terminal.failed&&terminal.count==0&&!memcmp(pixels,before,4));region_spans(0,1,&span,&terminal);assert(terminal.failed&&terminal.count==0);RegionWire after={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};span.x=1;span.len=0;region_spans(0,1,&span,&after);assert(!after.failed);span.x=-1;span.len=1;region_spans(0,1,&span,&after);assert(after.failed&&after.count==0);span.len=0;RegionWire bad={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};span.x=0;region_spans(0,1,&span,&bad);assert(bad.failed&&bad.count==0);RegionWire nonempty={.left=-1,.top=-1,.width=2,.height=2,.scale=1,.pixels=pixels};span.x=1;span.len=1;region_spans(0,1,&span,&nonempty);assert(nonempty.failed&&nonempty.count==0);uint8_t overlap[1]={0};RegionWire super={.left=0,.top=-4,.width=1,.height=1,.scale=4,.pixels=overlap};FT_Span full={.x=0,.len=4,.coverage=255};for(int y=3;y>=0;--y)region_spans(y,1,&full,&super);assert(!super.failed&&super.count==16&&overlap[0]==255);region_spans(0,1,&full,&super);assert(super.failed);}
int main(int argc,char**argv){
    assert(argc>=3&&argc<=5);FT_Library lib;assert(!FT_Init_FreeType(&lib));
    for(int fno=1;fno<argc;++fno){size_t n=0,sn=0,sa=0;uint8_t digest[32];uint8_t*p=read_font(argv[fno],&n);FT_Face f;assert(!FT_New_Memory_Face(lib,p,(FT_Long)n,0,&f));int64_t handle=open_font(p,n,digest);
        int glyph=fno<=2?1:(int)FT_Get_Char_Index(f,0x4e2d);assert(glyph>0);
        assert(wg_font_shape(handle,48,1,0x4c61746e,"en",2,NULL,0,"A",1,0,shape_before,sizeof(shape_before),&sn)==WF_OK);
        compare(f,handle,digest,glyph,48,1,2,0);compare(f,handle,digest,glyph,256,3,1,1);compare(f,handle,digest,glyph,384,2,3,0);compare(f,handle,digest,glyph,512,0,0,2);compare(f,handle,digest,glyph,1024,1,3,3);compare(f,handle,digest,glyph,2048,3,2,0);
        if(fno>2){int latin=(int)FT_Get_Char_Index(f,65);assert(latin>0);compare(f,handle,digest,latin,384,1,1,0);compare(f,handle,digest,latin,512,2,3,2);compare(f,handle,digest,latin,1024,3,1,3);compare(f,handle,digest,latin,2048,0,2,0);}
        if(fno==1){compare(f,handle,digest,2,384,2,1,3);compare(f,handle,digest,3,2048,2,2,0);compare(f,handle,digest,4,512,1,0,0);}
        assert(wg_font_shape(handle,48,1,0x4c61746e,"en",2,NULL,0,"A",1,0,shape_after,sizeof(shape_after),&sa)==WF_OK&&sn==sa&&!memcmp(shape_before,shape_after,sn));
        size_t got=99;memset(tile,0xa5,sizeof(tile));assert(wg_font_raster_region(handle,glyph,2049,0,0,0,0,0,1,1,tile,sizeof(tile),&got)==WF_INVALID&&got==0);assert(wg_font_raster_region(handle,glyph,384,4,0,0,0,0,1,1,tile,sizeof(tile),&got)==WF_INVALID&&got==0);assert(wg_font_raster_region(handle,glyph,384,0,0,0,INT32_MAX,0,1,1,tile,sizeof(tile),&got)==WF_INVALID&&got==0);assert(wg_font_raster_region(handle,glyph,384,0,0,0,0,0,129,1,tile,sizeof(tile),&got)==WF_INVALID&&got==0);assert(wg_font_raster_region(handle,glyph,384,0,0,0,0,0,1,1,tile,WF_REGION_HEADER,&got)==WF_LIMIT&&got==0);for(size_t i=0;i<sizeof(tile);++i)assert(tile[i]==0xa5);
        pthread_t thread;assert(!pthread_create(&thread,NULL,foreign,&handle)&&!pthread_join(thread,NULL));assert(wg_font_close(handle)==WF_OK);assert(wg_font_raster_region(handle,glyph,384,0,0,0,0,0,1,1,tile,sizeof(tile),&got)==WF_HANDLE&&got==0);assert(!FT_Done_Face(f));free(p);
    }
    span_controls();assert(!FT_Done_FreeType(lib));assert(total_ink>0);printf("WFR1 independent full-bitmap crop parity tiles=%zu pixels=%zu ink=%zu, exact repeat/shape/owner/bounds/spans\n",total_tiles,total_pixels,total_ink);return 0;
}
