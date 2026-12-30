/* Native implementation used only by compiler-selected stock font assets.
 * FreeType/HarfBuzz exact source releases; no discovery, I/O, or fallback. */
#include "FontProvider.h"
#include <ft2build.h>
#include FT_FREETYPE_H
#include FT_MODULE_H
#include FT_SYSTEM_H
#include FT_FONT_FORMATS_H
#include FT_OUTLINE_H
#include <hb.h>
#include <hb-ft.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <limits.h>

#define FONT_CAP (32u*1024u*1024u)
#define FONT_TOTAL_CAP (64u*1024u*1024u)
#define FT_TOTAL_CAP (32u*1024u*1024u)
#define FT_FACE_CAP (16u*1024u*1024u)
#define HB_TOTAL_CAP (16u*1024u*1024u)
#define UPLOAD_CHUNK (1024u*1024u)
#define FONT_SLOTS 4

typedef union { max_align_t align; size_t length; } Header;
typedef struct { size_t live; } FtMemory;
static _Atomic size_t ft_total,hb_total;
static bool reserve(_Atomic size_t *total,size_t length,size_t cap){
    size_t before=atomic_load(total);do {if(before>cap||length>cap-before)return false;}while(!atomic_compare_exchange_weak(total,&before,before+length));return true;
}
static void release_bytes(_Atomic size_t *total,size_t length){atomic_fetch_sub(total,length);}
static void *allocate(_Atomic size_t *total,size_t cap,size_t n){
    if(!n)n=1;if(n>cap-sizeof(Header))return NULL;size_t count=n+sizeof(Header);if(!reserve(total,count,cap))return NULL;
    Header *p=malloc(count);if(!p){release_bytes(total,count);return NULL;}p->length=n;return p+1;
}
static void deallocate(_Atomic size_t *total,void *ptr){if(!ptr)return;Header *p=(Header*)ptr-1;size_t n=p->length+sizeof(Header);free(p);release_bytes(total,n);}
static void *resize(_Atomic size_t *total,size_t cap,void *ptr,size_t n){
    if(!ptr)return allocate(total,cap,n);if(!n){deallocate(total,ptr);return NULL;}
    if(n>cap-sizeof(Header))return NULL;Header*p=(Header*)ptr-1;size_t before=p->length;
    if(n>before&&!reserve(total,n-before,cap))return NULL;Header*q=realloc(p,n+sizeof(Header));
    if(!q){if(n>before)release_bytes(total,n-before);return NULL;}q->length=n;if(n<before)release_bytes(total,before-n);return q+1;
}
/* HarfBuzz supported compile-time custom allocator (no hidden system allocation
 * through its allocator seam). Header overhead included in process cap. */
void *hb_malloc_impl(size_t size){return allocate(&hb_total,HB_TOTAL_CAP,size);}
void *hb_calloc_impl(size_t count,size_t size){if(count&&size>SIZE_MAX/count)return NULL;size_t n=count*size;void*p=hb_malloc_impl(n);if(p)memset(p,0,n);return p;}
void *hb_realloc_impl(void *ptr,size_t size){return resize(&hb_total,HB_TOTAL_CAP,ptr,size);}
void hb_free_impl(void *ptr){deallocate(&hb_total,ptr);}
static void *ft_alloc(FT_Memory mem,long n){
    FtMemory*m=mem->user;if(n<=0||(size_t)n>FT_FACE_CAP-sizeof(Header)||m->live>FT_FACE_CAP-((size_t)n+sizeof(Header)))return NULL;
    void*p=allocate(&ft_total,FT_TOTAL_CAP,(size_t)n);if(p)m->live+=(size_t)n+sizeof(Header);return p;
}
static void ft_free(FT_Memory mem,void *ptr){if(!ptr)return;FtMemory*m=mem->user;Header*p=(Header*)ptr-1;m->live-=p->length+sizeof(Header);deallocate(&ft_total,ptr);}
static void *ft_realloc(FT_Memory mem,long cur,long n,void *ptr){
    if(!ptr)return ft_alloc(mem,n);if(n<=0){ft_free(mem,ptr);return NULL;}FtMemory*m=mem->user;Header*p=(Header*)ptr-1;size_t before=p->length;
    if(cur<0||(size_t)cur!=before||(size_t)n>FT_FACE_CAP-sizeof(Header)||((size_t)n>before&&m->live>FT_FACE_CAP-((size_t)n-before)))return NULL;
    void*q=resize(&ft_total,FT_TOTAL_CAP,ptr,(size_t)n);if(q)m->live=m->live-before+(size_t)n;return q;
}
typedef struct {
    int64_t handle;uintptr_t owner;uint8_t state;uint8_t digest[32];
    uint8_t *bytes;size_t size,used;int32_t index;
    FtMemory budget;struct FT_MemoryRec_ memory;FT_Library lib;FT_Face face;hb_font_t *hb;
    int32_t ppem,hint;
} Slot;
static Slot slots[FONT_SLOTS];static size_t font_bytes;static uint32_t serial;
static uintptr_t owner_serial;static pthread_mutex_t registry=PTHREAD_MUTEX_INITIALIZER;
static pthread_key_t owner_key;static pthread_once_t key_once=PTHREAD_ONCE_INIT;static int key_ok;
static void discard_locked(Slot*s){
    if(s->hb)hb_font_destroy(s->hb);if(s->face)FT_Done_Face(s->face);if(s->lib)FT_Done_Library(s->lib);
    if(s->bytes){free(s->bytes);font_bytes-=s->size;}memset(s,0,sizeof(*s));
}
static void owner_exit(void *value){uintptr_t owner=(uintptr_t)value;if(!owner)return;pthread_mutex_lock(&registry);for(size_t i=0;i<FONT_SLOTS;i++)if(slots[i].owner==owner)discard_locked(&slots[i]);pthread_mutex_unlock(&registry);}
static void key_init(void){key_ok=pthread_key_create(&owner_key,owner_exit)==0;}
static uintptr_t current_owner(bool create){
    pthread_once(&key_once,key_init);if(!key_ok)return 0;uintptr_t id=(uintptr_t)pthread_getspecific(owner_key);if(id||!create)return id;
    pthread_mutex_lock(&registry);if(owner_serial!=UINTPTR_MAX)id=++owner_serial;pthread_mutex_unlock(&registry);
    if(!id||pthread_setspecific(owner_key,(void*)id))return 0;return id;
}
static int64_t new_handle_locked(void){if(serial==UINT32_MAX)return 0;uint32_t nonce=arc4random()&0x7fffffffU;if(!nonce)nonce=1;return (int64_t)(((uint64_t)nonce<<32)|++serial);}
static int32_t lookup(int64_t handle,int state,Slot **out){
    *out=NULL;if(handle<=0)return WF_HANDLE;uintptr_t owner=current_owner(false);int32_t code=WF_HANDLE;
    pthread_mutex_lock(&registry);for(size_t i=0;i<FONT_SLOTS;i++){Slot*s=&slots[i];if(s->handle!=handle||s->state!=state)continue;if(!owner||s->owner!=owner)code=WF_OWNER;else{*out=s;code=WF_OK;}break;}pthread_mutex_unlock(&registry);return code;
}
/* Only this internal owner can subsequently mutate a looked-up face. No
 * callback to Wang or concurrent access; registry slot remains stable. */
static void discard(Slot*s){pthread_mutex_lock(&registry);discard_locked(s);pthread_mutex_unlock(&registry);}
int32_t wg_font_begin(size_t length,const uint8_t digest[32],int32_t index,int64_t *out){
    if(!out)return WF_INVALID;*out=0;if(!digest||length<12||length>FONT_CAP||index<0||index>=64)return WF_INVALID;
    uintptr_t owner=current_owner(true);if(!owner)return WF_OWNER;pthread_mutex_lock(&registry);int32_t code=WF_LIMIT;
    if(font_bytes<=FONT_TOTAL_CAP-length){for(size_t i=0;i<FONT_SLOTS;i++){Slot*s=&slots[i];if(s->state)continue;int64_t h=new_handle_locked();if(!h)break;uint8_t*p=malloc(length);if(!p)break;
        s->bytes=p;s->size=length;s->handle=h;s->owner=owner;s->state=1;s->index=index;memcpy(s->digest,digest,32);font_bytes+=length;*out=h;code=WF_OK;break;}}
    pthread_mutex_unlock(&registry);return code;
}
int32_t wg_font_append(int64_t upload,size_t offset,const uint8_t *bytes,size_t length){
    Slot*s;int32_t code=lookup(upload,1,&s);if(code)return code;if(!bytes||!length||length>UPLOAD_CHUNK||offset!=s->used||length>s->size-s->used)return WF_INVALID;
    memcpy(s->bytes+s->used,bytes,length);s->used+=length;return WF_OK;
}
static bool font_magic(const uint8_t*p){return !memcmp(p,"\0\1\0\0",4)||!memcmp(p,"OTTO",4)||!memcmp(p,"ttcf",4);}
int32_t wg_font_finish(int64_t upload,wf_hash_fn hash,int64_t *out){
    if(!out||!hash)return WF_INVALID;*out=0;Slot*s;int32_t code=lookup(upload,1,&s);if(code)return code;
    if(s->used!=s->size){discard(s);return WF_INCOMPLETE;}uint8_t digest[32];hash(s->bytes,(int64_t)s->size,digest);if(memcmp(digest,s->digest,32)){discard(s);return WF_DIGEST;}
    if(!font_magic(s->bytes)){discard(s);return WF_UNSUPPORTED;}
    s->memory=(struct FT_MemoryRec_){.user=&s->budget,.alloc=ft_alloc,.free=ft_free,.realloc=ft_realloc};
    if(FT_New_Library(&s->memory,&s->lib)){discard(s);return WF_FORMAT;}FT_Add_Default_Modules(s->lib);
    if(FT_New_Memory_Face(s->lib,s->bytes,(FT_Long)s->size,s->index,&s->face)){discard(s);return WF_FORMAT;}
    FT_Face f=s->face;const char*format=FT_Get_Font_Format(f);
    if(!FT_IS_SCALABLE(f)||FT_HAS_MULTIPLE_MASTERS(f)||FT_HAS_COLOR(f)||!format||(strcmp(format,"TrueType")&&strcmp(format,"CFF"))||f->num_faces<1||f->num_faces>64||s->index>=f->num_faces||f->num_glyphs<1||f->num_glyphs>262144||f->units_per_EM<16||f->units_per_EM>16384||FT_Select_Charmap(f,FT_ENCODING_UNICODE)){discard(s);return WF_UNSUPPORTED;}
    if(FT_Set_Char_Size(f,0,32*16,72,72)){discard(s);return WF_FORMAT;}s->ppem=32;s->hint=-1;
    s->hb=hb_ft_font_create_referenced(f);if(!s->hb||s->hb==hb_font_get_empty()){discard(s);return WF_LIMIT;}
    pthread_mutex_lock(&registry);int64_t h=new_handle_locked();if(!h){discard_locked(s);pthread_mutex_unlock(&registry);return WF_LIMIT;}s->handle=h;s->state=2;*out=h;pthread_mutex_unlock(&registry);return WF_OK;
}
int32_t wg_font_abort(int64_t handle){Slot*s;int32_t code=lookup(handle,1,&s);if(!code)discard(s);return code;}
int32_t wg_font_close(int64_t handle){Slot*s;int32_t code=lookup(handle,2,&s);if(!code)discard(s);return code;}
static void u16(uint8_t*p,uint16_t n){p[0]=(uint8_t)n;p[1]=(uint8_t)(n>>8);}
static void u32(uint8_t*p,uint32_t n){for(unsigned i=0;i<4;i++)p[i]=(uint8_t)(n>>(8*i));}
static uint32_t read32(const uint8_t*p){return (uint32_t)p[0]|(uint32_t)p[1]<<8|(uint32_t)p[2]<<16|(uint32_t)p[3]<<24;}
int32_t wg_font_info(int64_t handle,uint8_t*out,size_t cap,size_t*got){
    if(!out||!got||cap<WF_INFO_CAP)return WF_INVALID;*got=0;Slot*s;int32_t code=lookup(handle,2,&s);if(code)return code;FT_Face f=s->face;
    memcpy(out,"WFI1",4);memcpy(out+4,s->digest,32);u32(out+36,(uint32_t)s->index);u32(out+40,(uint32_t)f->num_faces);u32(out+44,(uint32_t)f->num_glyphs);u32(out+48,f->units_per_EM);u32(out+52,(uint32_t)(int32_t)f->ascender);u32(out+56,(uint32_t)(int32_t)f->descender);u32(out+60,(uint32_t)(int32_t)f->height);u32(out+64,!strcmp(FT_Get_Font_Format(f),"CFF")?2:1);u32(out+68,0);*got=WF_INFO_CAP;return WF_OK;
}
static bool raster_args(int32_t ppem,int32_t hint){return ppem>=32&&ppem<=256&&hint>=0&&hint<=3;}
static FT_Int32 load_flags(int32_t hint){FT_Int32 f=FT_LOAD_NO_BITMAP;if(hint==1)return f|FT_LOAD_FORCE_AUTOHINT|FT_LOAD_TARGET_NORMAL;if(hint==2)return f|FT_LOAD_FORCE_AUTOHINT|FT_LOAD_TARGET_LIGHT;if(hint==3)return f|FT_LOAD_NO_HINTING;return f|FT_LOAD_TARGET_NORMAL;}
static bool set_size(Slot*s,int32_t ppem,int32_t hint){
    FT_Set_Transform(s->face,NULL,NULL);if(s->ppem!=ppem){if(FT_Set_Char_Size(s->face,0,ppem*16,72,72))return false;s->ppem=ppem;s->hint=-1;}
    if(s->hint!=hint){hb_ft_font_changed(s->hb);hb_ft_font_set_load_flags(s->hb,load_flags(hint));s->hint=hint;}return true;
}
static bool ascii_alpha(uint8_t c){return (c>='A'&&c<='Z')||(c>='a'&&c<='z');}
static bool ascii_alnum(uint8_t c){return ascii_alpha(c)||(c>='0'&&c<='9');}
static bool utf8(const uint8_t*p,size_t n,uint8_t boundaries[4097]){
    if(n>4096||(!p&&n))return false;memset(boundaries,0,4097);unsigned count=0;size_t i=0;
    while(i<n){if(++count>1024)return false;boundaries[i]=1;uint8_t c=p[i++];uint32_t value;unsigned len;
        if(c<0x80){if(c<32||c==127)return false;continue;}if(c>=0xc2&&c<=0xdf){value=c&31;len=1;}else if(c>=0xe0&&c<=0xef){value=c&15;len=2;}else if(c>=0xf0&&c<=0xf4){value=c&7;len=3;}else return false;
        if(len>n-i)return false;for(unsigned j=0;j<len;j++){uint8_t t=p[i++];if((t&0xc0)!=0x80)return false;value=(value<<6)|(t&63);}
        if((len==1&&value<0x80)||(len==2&&value<0x800)||(len==3&&value<0x10000)||value>0x10ffff||(value>=0xd800&&value<=0xdfff))return false;
    }boundaries[n]=1;return true;
}
static bool q6(int32_t n){return n>=-16777216&&n<=16777216;}
int32_t wg_font_shape(int64_t handle,int32_t ppem,int32_t direction,uint32_t script,const char*language,size_t language_len,const uint8_t*features,size_t feature_len,const char*text,size_t text_len,int32_t hint,uint8_t*out,size_t cap,size_t*got){
    if(!out||!got||cap<16||!raster_args(ppem,hint)||(direction!=1&&direction!=2)||!language||language_len<1||language_len>32||feature_len>16*16||feature_len%16||(!features&&feature_len))return WF_INVALID;*got=0;
    char lang[33];for(size_t i=0;i<language_len;i++){uint8_t c=(uint8_t)language[i];if(!ascii_alnum(c)&&(c!='-'||i==0||i+1==language_len||language[i-1]=='-'))return WF_INVALID;lang[i]=(char)c;}lang[language_len]=0;
    // HB interns language tags globally. Admit a bounded exact supported set
    // rather than allow arbitrary user strings to grow process-lifetime state.
    static const char*const languages[]={"und","en","zh","zh-cn","zh-tw","zh-hk","ja","ko","ar","he","hi","bn","th","ta","te","mr","gu","pa","ur","fa","my","km","lo","si","vi","ru","uk","el","tr","de","fr","it","es","pt","pt-br","nl","pl","cs","sv","no","fi","da","id","ms","tl"};
    bool known=false;for(size_t i=0;i<sizeof(languages)/sizeof(languages[0]);i++)if(!strcmp(lang,languages[i])){known=true;break;}if(!known)return WF_UNSUPPORTED;
    for(unsigned i=0;i<4;i++)if(!ascii_alpha((uint8_t)(script>>(24-i*8))))return WF_INVALID;
    hb_script_t hbscript=hb_script_from_iso15924_tag(script);if(hbscript==HB_SCRIPT_INVALID||hbscript==HB_SCRIPT_UNKNOWN||hb_script_to_iso15924_tag(hbscript)!=script)return WF_UNSUPPORTED;
    uint8_t boundaries[4097];if(!utf8((const uint8_t*)text,text_len,boundaries))return WF_INVALID;
    hb_feature_t fs[16];unsigned count=(unsigned)(feature_len/16);for(unsigned i=0;i<count;i++){const uint8_t*p=features+i*16;for(unsigned j=0;j<4;j++)if(!ascii_alnum(p[j]))return WF_INVALID;uint32_t a=read32(p+8),b=read32(p+12),v=read32(p+4);if(a>b||b>text_len||!boundaries[a]||!boundaries[b]||v>65535)return WF_INVALID;fs[i]=(hb_feature_t){HB_TAG(p[0],p[1],p[2],p[3]),v,a,b};}
    Slot*s;int32_t code=lookup(handle,2,&s);if(code)return code;if(!set_size(s,ppem,hint))return WF_SHAPE;
    if(!text_len){memcpy(out,"WFS1",4);u32(out+4,0);u16(out+8,28);u16(out+10,0);u32(out+12,0);*got=16;return WF_OK;}
    hb_buffer_t*b=hb_buffer_create();if(!hb_buffer_allocation_successful(b)){hb_buffer_destroy(b);return WF_LIMIT;}
    hb_buffer_set_cluster_level(b,HB_BUFFER_CLUSTER_LEVEL_MONOTONE_GRAPHEMES);hb_buffer_set_direction(b,direction==1?HB_DIRECTION_LTR:HB_DIRECTION_RTL);hb_buffer_set_script(b,hbscript);hb_language_t hblang=hb_language_from_string(lang,(int)language_len);if(hblang==HB_LANGUAGE_INVALID){hb_buffer_destroy(b);return WF_LIMIT;}hb_buffer_set_language(b,hblang);hb_buffer_set_flags(b,HB_BUFFER_FLAG_BOT|HB_BUFFER_FLAG_EOT);
    hb_buffer_add_utf8(b,text,(int)text_len,0,(int)text_len);const char*shapers[]={"ot",NULL};
    if(!hb_buffer_allocation_successful(b)||!hb_shape_full(s->hb,b,fs,count,shapers)||!hb_buffer_allocation_successful(b)){hb_buffer_destroy(b);return WF_SHAPE;}
    unsigned total=0;const hb_glyph_info_t*info=hb_buffer_get_glyph_infos(b,&total);const hb_glyph_position_t*pos=hb_buffer_get_glyph_positions(b,NULL);
    if(total>1024||16u+total*28u>cap||(total&&(!info||!pos))||!hb_buffer_allocation_successful(b)){hb_buffer_destroy(b);return WF_LIMIT;}
    uint32_t previous=direction==1?0:(uint32_t)text_len;for(unsigned i=0;i<total;i++){uint32_t cl=info[i].cluster;if(cl>=text_len||!boundaries[cl]||(direction==1?cl<previous:cl>previous)||info[i].codepoint>=(uint32_t)s->face->num_glyphs||!q6(pos[i].x_advance)||!q6(pos[i].y_advance)||!q6(pos[i].x_offset)||!q6(pos[i].y_offset)){hb_buffer_destroy(b);return WF_SHAPE;}previous=cl;}
    memcpy(out,"WFS1",4);u32(out+4,total);u16(out+8,28);u16(out+10,direction==2?1:0);u32(out+12,(uint32_t)text_len);
    for(unsigned i=0;i<total;i++){uint8_t*p=out+16+i*28;uint32_t flags=(uint32_t)hb_glyph_info_get_glyph_flags(&info[i]);if(!info[i].codepoint)flags|=1u<<16;u32(p,info[i].codepoint);u32(p+4,info[i].cluster);u32(p+8,flags);u32(p+12,(uint32_t)pos[i].x_advance);u32(p+16,(uint32_t)pos[i].y_advance);u32(p+20,(uint32_t)pos[i].x_offset);u32(p+24,(uint32_t)pos[i].y_offset);}
    *got=16+total*28;hb_buffer_destroy(b);return WF_OK;
}
static long floor64(long n){long q=n/64;if(n<0&&n%64)q--;return q;}
static long ceil64(long n){long q=n/64;if(n>0&&n%64)q++;return q;}
int32_t wg_font_raster(int64_t handle,int32_t glyph,int32_t ppem,int32_t px,int32_t py,int32_t hint,uint8_t*out,size_t cap,size_t*got){
    if(!out||!got||cap<28||glyph<1||!raster_args(ppem,hint)||px<0||px>3||py<0||py>3)return WF_INVALID;*got=0;
    Slot*s;int32_t code=lookup(handle,2,&s);if(code)return code;if(glyph>=s->face->num_glyphs)return WF_MISSING;if(!set_size(s,ppem,hint))return WF_RASTER;
    FT_Vector delta={px*16,-py*16};FT_Set_Transform(s->face,NULL,&delta);FT_Error err=FT_Load_Glyph(s->face,(FT_UInt)glyph,load_flags(hint));FT_GlyphSlot g=s->face->glyph;
    if(err||g->format!=FT_GLYPH_FORMAT_OUTLINE||g->outline.n_points<0||g->outline.n_contours<0||g->outline.n_points>4096||g->outline.n_contours>128){FT_Set_Transform(s->face,NULL,NULL);return WF_RASTER;}
    FT_BBox box;FT_Outline_Get_CBox(&g->outline,&box);if(box.xMin < -16777216||box.xMax>16777216||box.yMin < -16777216||box.yMax>16777216||ceil64(box.xMax)-floor64(box.xMin)>128||ceil64(box.yMax)-floor64(box.yMin)>128){FT_Set_Transform(s->face,NULL,NULL);return WF_LIMIT;}
    err=FT_Render_Glyph(g,FT_RENDER_MODE_NORMAL);FT_Set_Transform(s->face,NULL,NULL);if(err)return WF_RASTER;
    FT_Bitmap*m=&g->bitmap;size_t w=m->width,h=m->rows,n=w*h;if(w>128||h>128||n>cap-28||g->bitmap_left < -262144||g->bitmap_left>262144||g->bitmap_top < -262144||g->bitmap_top>262144||g->advance.x< -16777216||g->advance.x>16777216||g->advance.y< -16777216||g->advance.y>16777216)return WF_LIMIT;
    if(n&&(!m->buffer||m->pixel_mode!=FT_PIXEL_MODE_GRAY||m->num_grays!=256||m->pitch<0||(size_t)m->pitch<w))return WF_RASTER;
    if(!n){w=h=0;}memcpy(out,"WFM1",4);u16(out+4,(uint16_t)w);u16(out+6,(uint16_t)h);u32(out+8,(uint32_t)(int32_t)g->bitmap_left);u32(out+12,(uint32_t)(int32_t)-g->bitmap_top);u32(out+16,(uint32_t)(int32_t)g->advance.x);u32(out+20,(uint32_t)(int32_t)g->advance.y);u32(out+24,(uint32_t)n);
    for(size_t y=0;y<h;y++)memcpy(out+28+y*w,m->buffer+y*(size_t)m->pitch,w);*got=28+n;return WF_OK;
}

/* WFO1: an independently bounded canonical unscaled design-space path.
 * Do not flatten curves, guess contour orientation, or expose FT memory.
 * Existing provider owner/custody and heap caps apply. No raster-size change.
 * A counting/validation pass precedes output writes; output header is last. */
enum { WF_MOVE=1, WF_LINE=2, WF_QUAD=3, WF_CUBIC=4, WF_CLOSE=5 };
#define WF_OUTLINE_COORD INT32_C(1048576)
typedef struct {
    uint8_t *records;
    FT_BBox box;
    uint32_t commands,contours,command_limit;
    int32_t error;
    bool open;
} OutlineWire;
static bool outline_coord(FT_Pos p){return p>=-WF_OUTLINE_COORD&&p<=WF_OUTLINE_COORD;}
static bool outline_box(FT_BBox b){
    return outline_coord(b.xMin)&&outline_coord(b.yMin)&&outline_coord(b.xMax)&&outline_coord(b.yMax)&&
        b.xMin<=b.xMax&&b.yMin<=b.yMax;
}
static bool outline_point(const OutlineWire*w,const FT_Vector*p){
    return p&&outline_coord(p->x)&&outline_coord(p->y)&&p->x>=w->box.xMin&&p->x<=w->box.xMax&&
        p->y>=w->box.yMin&&p->y<=w->box.yMax;
}
static int outline_emit(OutlineWire*w,uint32_t op,const FT_Vector*a,const FT_Vector*b,const FT_Vector*c){
    if(w->commands>=w->command_limit||w->commands>=WF_OUTLINE_COMMANDS){w->error=WF_LIMIT;return 1;}
    unsigned count=op==WF_CLOSE?0:op==WF_QUAD?2:op==WF_CUBIC?3:1;
    const FT_Vector*coords[3]={a,b,c};
    for(unsigned i=0;i<count;i++)if(!outline_point(w,coords[i])){w->error=WF_LIMIT;return 1;}
    if(w->records){
        uint8_t*p=w->records+(size_t)w->commands*WF_OUTLINE_RECORD;
        u32(p,op);
        for(unsigned i=0;i<3;i++){
            int32_t x=i<count?(int32_t)coords[i]->x:0,y=i<count?(int32_t)coords[i]->y:0;
            u32(p+4+i*8,(uint32_t)x);u32(p+8+i*8,(uint32_t)y);
        }
    }
    ++w->commands;return 0;
}
static int outline_close(OutlineWire*w){
    if(!w->open)return 0;
    if(outline_emit(w,WF_CLOSE,NULL,NULL,NULL))return 1;
    w->open=false;return 0;
}
static int outline_move(const FT_Vector*to,void*user){
    OutlineWire*w=user;if(outline_close(w))return 1;
    if(w->contours>=128){w->error=WF_LIMIT;return 1;}
    if(outline_emit(w,WF_MOVE,to,NULL,NULL))return 1;
    ++w->contours;w->open=true;return 0;
}
static int outline_line(const FT_Vector*to,void*user){
    OutlineWire*w=user;if(!w->open){w->error=WF_OUTLINE;return 1;}return outline_emit(w,WF_LINE,to,NULL,NULL);
}
static int outline_quad(const FT_Vector*control,const FT_Vector*to,void*user){
    OutlineWire*w=user;if(!w->open){w->error=WF_OUTLINE;return 1;}return outline_emit(w,WF_QUAD,control,to,NULL);
}
static int outline_cubic(const FT_Vector*a,const FT_Vector*b,const FT_Vector*to,void*user){
    OutlineWire*w=user;if(!w->open){w->error=WF_OUTLINE;return 1;}return outline_emit(w,WF_CUBIC,a,b,to);
}
static int32_t outline_pass(FT_Outline*outline,OutlineWire*w){
    if(!outline->n_points)return outline->n_contours==0?WF_OK:WF_OUTLINE;
    static const FT_Outline_Funcs funcs={.move_to=outline_move,.line_to=outline_line,.conic_to=outline_quad,.cubic_to=outline_cubic,.shift=0,.delta=0};
    FT_Error err=FT_Outline_Decompose(outline,&funcs,w);
    if(err||outline_close(w)||w->contours!=(uint32_t)outline->n_contours)
        return w->error?w->error:WF_OUTLINE;
    return WF_OK;
}
int32_t wg_font_outline(int64_t handle,int32_t glyph,uint8_t*out,size_t cap,size_t*got){
    if(!got)return WF_INVALID;*got=0;
    if(!out||cap<WF_OUTLINE_HEADER||glyph<1)return WF_INVALID;
    Slot*s;int32_t code=lookup(handle,2,&s);if(code)return code;
    if(glyph>=s->face->num_glyphs)return WF_MISSING;
    /* Unscaled geometry of tricky fonts may depend on hint instructions.
     * Do not claim a canonical design-space path for an unproved face. */
    if(FT_IS_TRICKY(s->face))return WF_UNSUPPORTED;
    FT_Set_Transform(s->face,NULL,NULL);
    if(FT_Load_Glyph(s->face,(FT_UInt)glyph,FT_LOAD_NO_SCALE|FT_LOAD_NO_HINTING|FT_LOAD_NO_BITMAP|FT_LOAD_IGNORE_TRANSFORM))
        return WF_OUTLINE;
    FT_GlyphSlot g=s->face->glyph;
    if(g->format!=FT_GLYPH_FORMAT_OUTLINE)return WF_UNSUPPORTED;
    FT_Outline*o=&g->outline;
    if(o->n_points<0||o->n_contours<0||o->n_points>4096||o->n_contours>128)return WF_LIMIT;
    if(o->n_points&&(!o->points||!o->tags||!o->contours))return WF_OUTLINE;
    if(FT_Outline_Check(o))return WF_OUTLINE;
    if((o->n_points==0)!=(o->n_contours==0))return WF_OUTLINE;
    FT_BBox box={0,0,0,0};if(o->n_points)FT_Outline_Get_CBox(o,&box);
    if(!outline_box(box))return WF_LIMIT;
    /* Validate original points too: the callbacks may replace implicit
     * conic midpoints, but never license unchecked source coordinates. */
    for(int i=0;i<o->n_points;i++)if(!outline_coord(o->points[i].x)||!outline_coord(o->points[i].y))return WF_LIMIT;
    OutlineWire measure={.box=box,.command_limit=WF_OUTLINE_COMMANDS};code=outline_pass(o,&measure);if(code)return code;
    size_t bytes=WF_OUTLINE_HEADER+(size_t)measure.commands*WF_OUTLINE_RECORD;
    if(bytes>cap||bytes>WF_OUTLINE_CAP)return WF_LIMIT;
    OutlineWire emit={.records=out+WF_OUTLINE_HEADER,.box=box,.command_limit=measure.commands};
    code=outline_pass(o,&emit);
    if(code||emit.commands!=measure.commands||emit.contours!=measure.contours){
        memset(out,0,bytes);return code?code:WF_OUTLINE;
    }
    uint32_t flags=0;if(o->flags&FT_OUTLINE_EVEN_ODD_FILL)flags|=1;
    if(o->flags&FT_OUTLINE_REVERSE_FILL)flags|=2;
    memcpy(out,"WFO1",4);memcpy(out+4,s->digest,32);u32(out+36,(uint32_t)s->index);
    u32(out+40,(uint32_t)glyph);u32(out+44,(uint32_t)s->face->units_per_EM);u32(out+48,flags);
    u32(out+52,emit.contours);u32(out+56,emit.commands);
    u32(out+60,(uint32_t)(int32_t)box.xMin);u32(out+64,(uint32_t)(int32_t)box.yMin);
    u32(out+68,(uint32_t)(int32_t)box.xMax);u32(out+72,(uint32_t)(int32_t)box.yMax);
    u16(out+76,WF_OUTLINE_RECORD);u16(out+78,0);*got=bytes;return WF_OK;
}
