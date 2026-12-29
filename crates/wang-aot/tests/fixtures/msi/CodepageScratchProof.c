#define _WIN64 1
#include "msi_authoring_database.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef WmsiWide TWide;
typedef struct{uint32_t volume,id;} TSysRenameIdentity;
typedef struct{int unused;} WmsiWindows;
typedef struct{int unused;} WmsiOwner;
#define WMSI_PATH_CAP 260
#define WMSI_GENERIC_WRITE 0x40000000u
#define WMSI_GENERIC_READ 0x80000000u
#define WMSI_READ_CONTROL 0x20000u
#define WMSI_READ_ATTR 0x80u
#define WMSI_SHARE_READ 1u
#define WMSI_CREATE_NEW 1u
#define WMSI_OPEN_EXISTING 3u
#define WMSI_REPARSE 0x200000u
#define T_INVALID_ATTRIBUTES 0xffffffffu
static uint32_t step,fail,live,input_exists,output_exists,foreign_output,unsafe,removes;
static uint8_t input_data[128],output_data[128];static uint32_t input_size,output_size;
static int reject(void){return ++step==fail;}
static int wmsi_append_leaf(TWide *out,const TWide *dir,int units,const TWide *leaf,int *n){(void)dir;(void)units;out[0]=(leaf[5]=='i')?1:2;out[1]=0;*n=1;return !reject();}
static unsigned long GetFileAttributesW(const TWide *path){if(path[0]!=2){unsafe++;return 0;}return (reject()||output_exists)?1:T_INVALID_ATTRIBUTES;}
static unsigned long GetLastError(void){return 2;}
static int wmsi_handle_valid(void *h){return h&&h!=(void *)(intptr_t)-1;}
static void *CreateFileW(const TWide *path,unsigned long access,unsigned long share,void *sa,unsigned long create,unsigned long flags,void *template){(void)access;(void)share;(void)sa;(void)flags;(void)template;uint32_t id=path[0];if(reject())return 0;if(id!=1&&id!=2){unsafe++;return 0;}uint32_t bit=1u<<id;if(live&bit){unsafe++;return 0;}if(create==1&&id==1){if(input_exists)return 0;input_exists=1;}else if(create==3){if(id==1?!input_exists:!output_exists)return 0;}else{unsafe++;return 0;}live|=bit;return (void *)(uintptr_t)id;}
static int wmsi_exact_held(WmsiWindows *w,WmsiOwner *o,void *h,TWide *path,int units,int directory,TSysRenameIdentity *id,TWide *check){(void)w;(void)o;(void)units;(void)directory;(void)check;if(reject()||!wmsi_handle_valid(h)||(uintptr_t)h!=path[0]||!(live&(1u<<path[0])))return 0;id->volume=7;id->id=path[0];return 1;}
static int t_sys_rename_same(const TSysRenameIdentity *a,const TSysRenameIdentity *b){return a->volume==b->volume&&a->id==b->id;}
static int wmsi_write_cabinet(void *h,WmsiSlice b){if(reject()||(uintptr_t)h!=1||b.n>128)return 0;memcpy(input_data,b.p,b.n);input_size=b.n;return 1;}
static int wmsi_read_cabinet(void *h,WmsiSlice b){return !reject()&&(uintptr_t)h==1&&b.n==input_size&&!memcmp(b.p,input_data,b.n);}
static int wmsi_close_file(void **h){if(!wmsi_handle_valid(*h)){*h=0;return 1;}uint32_t bit=1u<<(uintptr_t)*h;if(!(live&bit)){unsafe++;return 0;}live&=~bit;*h=0;return !reject();}
static int GetFileSizeEx(void *h,long long *n){if(reject()||(uintptr_t)h!=2)return 0;*n=output_size;return 1;}
static int ReadFile(void *h,void *buf,unsigned long n,unsigned long *got,void *overlap){(void)overlap;if(reject()||(uintptr_t)h!=2||n!=output_size)return 0;memcpy(buf,output_data,n);*got=n;return 1;}
static int wmsi_remove_owned(WmsiWindows *w,WmsiOwner *o,TWide *path,int units,int directory,const TSysRenameIdentity *expected,TWide *check){(void)w;(void)o;(void)units;(void)directory;(void)check;uint32_t id=path[0];if(id==2&&foreign_output){unsafe++;return 0;}if(id!=1&&id!=2){unsafe++;return 0;}if(live&(1u<<id)){unsafe++;return 0;}if(expected&&(expected->id!=id||expected->volume!=7)){unsafe++;return 0;}if(reject())return 0;removes++;if(id==1)input_exists=0;else output_exists=0;return 1;}
#include "CodepageScratchExact.inc"
static void reset(uint32_t failure){step=live=input_exists=output_exists=foreign_output=unsafe=removes=input_size=output_size=0;fail=failure;}
static int attempt(uint32_t page,int corrupt,int foreign){
 WmsiWindows w={0};WmsiOwner owner={0};WmsiCodepageScratch cp={0};TSysRenameIdentity parent={7,9};TWide path[2]={3,0},check[32];int ok=0;
 if(foreign)output_exists=foreign_output=1;
 if(wmsi_cp_begin(&w,&owner,&cp,path,1,&parent,check,page)){
  cp.export_attempted=1;output_exists=1;WmsiSlice doc=wmsi_codepage_document(page);memcpy(output_data,doc.p,doc.n);output_size=doc.n;
  if(corrupt)output_data[4]='9'==output_data[4]?'1':'9';
  ok=wmsi_cp_verify_export(&w,&owner,&cp,&parent,check,page);
 }
 if(!wmsi_cp_close_handles(&cp))ok=0;
 if(!wmsi_cp_remove_owned(&w,&owner,&cp,check))ok=0;
 if(live||unsafe){fprintf(stderr,"unsafe mock state live=%u unsafe=%u\n",live,unsafe);exit(2);}
 return ok;
}
int main(void){
 for(uint32_t page=936;page<=1252;page+=316){
  reset(0);if(!attempt(page,0,0)||input_exists||output_exists||removes!=2)return 3;uint32_t steps=step;
  for(uint32_t i=1;i<=steps;i++){reset(i);if(attempt(page,0,0)){fprintf(stderr,"failure accepted page=%u call=%u\n",page,i);return 4;}}
  reset(0);if(attempt(page,1,0)||input_exists||output_exists)return 5;
  reset(0);if(attempt(page,0,1)||!output_exists||input_exists||removes)return 6;
  printf("codepage %u scratch mock positive, %u injected failure paths, malformed export and existing output refused\n",page,steps);
 }
 WmsiWide wide[256];uint32_t n=0;
 if(!wmsi_wide_units(wmsi_literal("\xe9\x95\xbf\xe5\x90\x8d"),wide,&n)||n!=2||wide[0]!=0x957f||wide[1]!=0x540d)return 7;
 const char *bad_utf[]={"\xc0\x80","\xe9\x95","\xed\xa0\x80","\xf0\x9f\x98\x80"};for(uint32_t i=0;i<4;i++)if(wmsi_wide_units(wmsi_literal(bad_utf[i]),wide,&n))return 8;
 if(!wmsi_codepage_export_valid(wmsi_literal("\n\n936\t_ForceCodepage"),936)||!wmsi_codepage_export_valid(wmsi_literal("\r\n\r\n1252\t_ForceCodepage\r\n"),1252))return 9;
 const char *bad_cp[]={"\n936\t_ForceCodepage","\n\n1252\t_ForceCodepage","\n\n936\t_ForceCodepage\nextra","\r\r936\t_ForceCodepage","\n\n936\t_ForceCodepage\r"};for(uint32_t i=0;i<5;i++)if(wmsi_codepage_export_valid(wmsi_literal(bad_cp[i]),936))return 10;
 printf("strict UTF16 and fixed codepage IDT parser pass; mock is not Windows execution\n");return 0;
}
