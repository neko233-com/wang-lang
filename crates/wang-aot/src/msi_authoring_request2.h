/* Isolated WMSI0002 candidate. No runtime dispatch, I/O or SQL. Reuse the
 * reviewed WMSI0001 GUID/alias/version/CAB primitives without changing them. */
#ifndef WANG_MSI_AUTHORING_REQUEST2_H
#define WANG_MSI_AUTHORING_REQUEST2_H
#include "msi_authoring_request.h"
#define WMSI2_MAX_REQUEST 4250000u
#define WMSI2_MENU 1u
#define WMSI2_DESKTOP 2u
typedef struct {WmsiSlice guid,short_name,long_name;} Wmsi2Shortcut;
typedef struct {
 WmsiRequest common; /* shared file IDs, short aliases, sizes, CAB, product fields */
 uint32_t language,codepage,flags;
 WmsiSlice folder_long,entry_long,long_names[WMSI_MAX_FILES];
 Wmsi2Shortcut menu,desktop;
} WmsiLocalizedRequest;
static int wmsi2_long(WmsiSlice s,uint32_t language,int dots,uint32_t limit){
 if(!s.n||s.n>3*limit||s.p[0]==' '||s.p[0]=='.'||s.p[s.n-1]==' '||s.p[s.n-1]=='.'||wmsi_reserved(s))return 0;
 uint32_t at=0,count=0,stem=s.n;
 while(at<s.n){
  uint8_t c=s.p[at];
  if(c<128){
   if(!wmsi_alnum(c)&&c!=' '&&c!='_'&&c!='-'&&!(dots&&c=='.'))return 0;
   if(c=='.'){if(stem==s.n)stem=at;if(at+1<s.n&&s.p[at+1]=='.')return 0;}
   at++;
  }else{
   if(language!=2052||c<224||c>239||s.n-at<3)return 0;
   uint8_t b=s.p[at+1],d=s.p[at+2];if(b<128||b>191||d<128||d>191)return 0;
   uint32_t scalar=((uint32_t)c-224)*4096+((uint32_t)b-128)*64+(uint32_t)d-128;
   if(scalar<19968||scalar>40869)return 0;
   at+=3;
  }
  if(++count>limit)return 0;
 }
 return stem&&s.p[stem-1]!=' ';
}
static int wmsi2_unique_guid(WmsiSlice guid,WmsiSlice seen[WMSI_MAX_FILES+5],uint32_t *n){
 if(!wmsi_guid(guid)||*n>=WMSI_MAX_FILES+5)return 0;
 for(uint32_t i=0;i<*n;i++)if(wmsi_eq(guid,seen[i]))return 0;
 seen[(*n)++]=guid;return 1;
}
static int wmsi2_shortcut(WmsiCursor *c,Wmsi2Shortcut *s,uint32_t language,WmsiSlice seen[WMSI_MAX_FILES+5],uint32_t *n){
 return wmsi_field(c,38,&s->guid)&&wmsi2_unique_guid(s->guid,seen,n)
    &&wmsi_field(c,8,&s->short_name)&&wmsi_filename(s->short_name,1)
    &&wmsi_field(c,192,&s->long_name)&&wmsi2_long(s->long_name,language,0,64);
}
/* Out remains untouched unless every bounded field, identity, cross-name
 * collision, exact entry and cabinet byte shape is validated. */
static int wmsi_parse2(const uint8_t *p,uint32_t len,WmsiLocalizedRequest *out){
 if(!p||!out||len<24||len>WMSI2_MAX_REQUEST||!wmsi_eq((WmsiSlice){p,8},wmsi_literal("WMSI0002"))||wmsi_u32(p+8)!=len||wmsi_u32(p+20))return 0;
 WmsiLocalizedRequest r={0};WmsiRequest *b=&r.common;b->count=wmsi_u16(p+12);r.flags=wmsi_u16(p+14);r.language=wmsi_u16(p+16);r.codepage=wmsi_u16(p+18);
 if(!b->count||b->count>WMSI_MAX_FILES||r.flags>3||!((r.language==1033&&r.codepage==1252)||(r.language==2052&&r.codepage==936)))return 0;
 WmsiCursor c={p,len,24};WmsiSlice seen[WMSI_MAX_FILES+5];uint32_t n=0;
 WmsiSlice *codes[3]={&b->product,&b->upgrade,&b->package};
 for(uint32_t i=0;i<3;i++)if(!wmsi_field(&c,38,codes[i])||!wmsi2_unique_guid(*codes[i],seen,&n))return 0;
 if(!wmsi_field(&c,13,&b->version)||!wmsi_version(b->version)
    ||!wmsi_field(&c,192,&b->name)||!wmsi2_long(b->name,r.language,0,64)
    ||!wmsi_field(&c,192,&b->manufacturer)||!wmsi2_long(b->manufacturer,r.language,0,64)
    ||!wmsi_field(&c,8,&b->folder)||!wmsi_filename(b->folder,1)
    ||!wmsi_field(&c,192,&r.folder_long)||!wmsi2_long(r.folder_long,r.language,1,64)
    ||!wmsi_field(&c,384,&r.entry_long)||!wmsi2_long(r.entry_long,r.language,1,128))return 0;
 if((r.flags&WMSI2_MENU)&&!wmsi2_shortcut(&c,&r.menu,r.language,seen,&n))return 0;
 if((r.flags&WMSI2_DESKTOP)&&!wmsi2_shortcut(&c,&r.desktop,r.language,seen,&n))return 0;
 b->entry_index=WMSI_MAX_FILES;
 for(uint32_t i=0;i<b->count;i++){
  WmsiFile *f=&b->files[i];WmsiSlice raw,*l=&r.long_names[i];
  if(!wmsi_field(&c,12,&f->name)||!wmsi_filename(f->name,0)
    ||!wmsi_field(&c,384,l)||!wmsi2_long(*l,r.language,1,128)
    ||!wmsi_field(&c,38,&f->guid)||!wmsi2_unique_guid(f->guid,seen,&n)||!wmsi_take(&c,4,&raw))return 0;
  for(uint32_t j=0;j<i;j++){
   WmsiSlice ps=b->files[j].name,pl=r.long_names[j];
   if(wmsi_eqi(f->name,ps)||wmsi_eqi(f->name,pl)||wmsi_eqi(*l,ps)||wmsi_eqi(*l,pl))return 0;
  }
  f->size=wmsi_u32(raw.p);if(f->size>WMSI_MAX_PAYLOAD-b->total)return 0;b->total+=f->size;
  if(wmsi_eq(*l,r.entry_long)){
   if(b->entry_index!=WMSI_MAX_FILES||!f->size||!wmsi_exe(f->name)||!wmsi_exe(*l))return 0;
   b->entry_index=i;b->entry=f->name;
  }
 }
 WmsiSlice raw;
 if(b->entry_index==WMSI_MAX_FILES||!b->total||!wmsi_take(&c,4,&raw)||!wmsi_take(&c,wmsi_u32(raw.p),&b->cabinet)||c.at!=c.n||!wmsi_cabinet(b))return 0;
 *out=r;return 1;
}
#endif
