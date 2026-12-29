/* Maintainer-only fake MSI API. Checks handle lifetime / fail-stop, not Windows SQL. */
#define _WIN64 1
#include "msi_authoring_database.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static uint32_t step,fail_at,next_handle,live,commits,duplicates;
static uint8_t types[256];
static int reject(void){return ++step==fail_at;}
static WmsiHandle make(uint8_t type){if(reject()||next_handle>=255)return 0;WmsiHandle h=++next_handle;types[h]=type;live++;return h;}
static int has(WmsiHandle h,uint8_t type){return h&&h<=next_handle&&types[h]==type;}
static WmsiStatus op(WmsiHandle h,uint8_t type){return !has(h,type)||reject()?1603:0;}
static WmsiStatus open_db(const WmsiWide *path,const WmsiWide *mode,WmsiHandle *h){if(!path||!h||(uintptr_t)mode!=3)return 1603;*h=make(1);return *h?0:1603;}
static WmsiStatus open_view(WmsiHandle db,const WmsiWide *sql,WmsiHandle *h){if(!has(db,1)||!sql||!*sql)return 1603;*h=make(2);return *h?0:1603;}
static WmsiHandle record(uint32_t n){if(!n||n>16)return 0;return make(3);}
static WmsiStatus set_str(WmsiHandle h,uint32_t i,const WmsiWide *v){return !i||!v?1603:op(h,3);}
static WmsiStatus set_int(WmsiHandle h,uint32_t i,int32_t v){(void)v;return !i?1603:op(h,3);}
static WmsiStatus exec_view(WmsiHandle v,WmsiHandle r){if(r&&!has(r,3))return 1603;return op(v,2);}
static WmsiStatus close_view(WmsiHandle v){return op(v,2);}
static WmsiStatus close_handle(WmsiHandle h){if(!h||h>next_handle||!types[h]){duplicates++;return 1603;}types[h]=0;live--;return reject()?1603:0;}
static WmsiStatus summary(WmsiHandle db,const WmsiWide *p,uint32_t cap,WmsiHandle *h){if(p||!has(db,1)||cap!=20)return 1603;*h=make(4);return *h?0:1603;}
static WmsiStatus summary_set(WmsiHandle h,uint32_t id,uint32_t vt,int32_t n,const void *f,const WmsiWide *v){(void)n;if(!id||f||((vt==30)!=(v!=0)))return 1603;return op(h,4);}
static WmsiStatus summary_persist(WmsiHandle h){return op(h,4);}
static WmsiStatus commit(WmsiHandle h){if(op(h,1))return 1603;commits++;return 0;}
static WmsiStatus unused_fetch(WmsiHandle h,WmsiHandle *out){(void)h;(void)out;return 1603;}
static WmsiStatus unused_get_string(WmsiHandle h,uint32_t n,WmsiWide *s,uint32_t *sz){(void)h;(void)n;(void)s;(void)sz;return 1603;}
static int32_t unused_get_int(WmsiHandle h,uint32_t n){(void)h;(void)n;return -1;}
static uint32_t unused_size(WmsiHandle h,uint32_t n){(void)h;(void)n;return 0;}
static int unused_null(WmsiHandle h,uint32_t n){(void)h;(void)n;return 0;}
static WmsiStatus unused_read(WmsiHandle h,uint32_t n,char *p,uint32_t *size){(void)h;(void)n;(void)p;(void)size;return 1603;}
static WmsiStatus unused_summary(WmsiHandle h,uint32_t n,uint32_t *vt,int32_t *i,void *ft,WmsiWide *s,uint32_t *size){(void)h;(void)n;(void)vt;(void)i;(void)ft;(void)s;(void)size;return 1603;}
static void reset(uint32_t fail){step=next_handle=live=commits=duplicates=0;fail_at=fail;memset(types,0,sizeof(types));}
int main(int argc,char **argv){if(argc!=2)return 2;FILE *f=fopen(argv[1],"rb");if(!f)return 2;uint8_t data[2048];size_t n=fread(data,1,sizeof(data),f);fclose(f);WmsiRequest r;if(!wmsi_parse(data,(uint32_t)n,&r))return 2;
 WmsiApi a={open_db,open_view,record,set_str,set_int,set_str,exec_view,close_view,close_handle,summary,summary_set,summary_persist,commit,unused_fetch,unused_get_string,unused_get_int,unused_size,unused_null,unused_read,unused_summary};reset(0);if(!wmsi_write_database(&a,&r,(const WmsiWide *)L"db",(const WmsiWide *)L"cab")||live||commits!=1||duplicates)return 3;uint32_t total=step;
 for(uint32_t fail=1;fail<=total;fail++){reset(fail);int ok=wmsi_write_database(&a,&r,(const WmsiWide *)L"db",(const WmsiWide *)L"cab");if(ok||live||duplicates){fprintf(stderr,"inject %u: ok=%d live=%u duplicate=%u\n",fail,ok,live,duplicates);return 4;}if(commits&&fail!=total){fprintf(stderr,"commit after injected error %u\n",fail);return 5;}}
 printf("fixed writer mock handle ownership pass: %u injected API failures, no leaked/double-close handles; no actual Windows DB evidence\n",total);return 0;}
