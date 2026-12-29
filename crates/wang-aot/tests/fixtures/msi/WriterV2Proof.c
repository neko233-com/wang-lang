/* Isolated WMSI2 mock: exact order/callback and lifetime, not Windows SQL/encoding. */
#define _WIN64 1
#include "msi_authoring_database.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static uint32_t step,fail_at,next_handle,live,commits,duplicates;
static uint8_t types[512];
static uint32_t expected_cp,expected_shortcuts,expected_folders,imports,dds,actions,folders,shortcuts,hkcu,bad,text_calls,summary_cp;
static const WmsiWide *active_sql;static WmsiWide texts[16][256];static int32_t ints[16];static uint8_t fields[16];
static int eqascii(const WmsiWide *s,const char *a){if(!s||!a)return 0;while(*s&&*a){if(*s++!=(uint8_t)*a++)return 0;}return !*s&&!*a;}
static int begins(const WmsiWide *s,const char *a){if(!s||!a)return 0;while(*a){if(*s++!=(uint8_t)*a++)return 0;}return 1;}
static const char *want_actions[]={"FindRelatedProducts","LaunchConditions","ValidateProductID","CostInitialize","FileCost","CostFinalize","InstallValidate","InstallInitialize","RemoveExistingProducts","ProcessComponents","UnpublishFeatures","RemoveRegistryValues","RemoveShortcuts","RemoveFiles","RemoveFolders","CreateFolders","InstallFiles","CreateShortcuts","WriteRegistryValues","RegisterUser","RegisterProduct","PublishFeatures","PublishProduct","InstallFinalize"};
static const int want_orders[]={25,100,700,800,900,1000,1400,1500,1510,1600,1800,2600,3200,3500,3600,3700,4000,4500,5000,6000,6100,6300,6400,6600};
static int reject(void){return ++step==fail_at;}
static WmsiHandle make(uint8_t type){if(reject()||next_handle>=511)return 0;WmsiHandle h=++next_handle;types[h]=type;live++;return h;}
static int has(WmsiHandle h,uint8_t type){return h&&h<=next_handle&&types[h]==type;}
static WmsiStatus op(WmsiHandle h,uint8_t type){return !has(h,type)||reject()?1603:0;}
static WmsiStatus open_db(const WmsiWide *path,const WmsiWide *mode,WmsiHandle *h){if(!path||!h||(uintptr_t)mode!=3)return 1603;*h=make(1);return *h?0:1603;}
static WmsiStatus open_view(WmsiHandle db,const WmsiWide *sql,WmsiHandle *h){if(!has(db,1)||!sql||!*sql||imports!=1)return 1603;active_sql=sql;*h=make(2);return *h?0:1603;}
static WmsiHandle record(uint32_t n){if(!n||n>16)return 0;memset(fields,0,sizeof(fields));memset(texts,0,sizeof(texts));memset(ints,0,sizeof(ints));return make(3);}
static WmsiStatus set_str(WmsiHandle h,uint32_t i,const WmsiWide *v){if(!i||i>16||!v)return 1603;WmsiStatus rc=op(h,3);if(rc)return rc;uint32_t n=0;while(v[n]&&n<255){texts[i-1][n]=v[n];n++;}if(v[n])return 1603;fields[i-1]=1;return 0;}
static WmsiStatus set_int(WmsiHandle h,uint32_t i,int32_t v){if(!i||i>16)return 1603;WmsiStatus rc=op(h,3);if(!rc){ints[i-1]=v;fields[i-1]=2;}return rc;}
static WmsiStatus exec_view(WmsiHandle v,WmsiHandle r){if(r&&!has(r,3))return 1603;WmsiStatus rc=op(v,2);if(rc)return rc;
 if(begins(active_sql,"CREATE TABLE ")){dds++;}
 if(begins(active_sql,"INSERT INTO `InstallExecuteSequence`")){if(actions>=24||!eqascii(texts[0],want_actions[actions])||fields[2]!=2||ints[2]!=want_orders[actions]||(actions==0?!eqascii(texts[1],"NOT Installed"):actions==8?!eqascii(texts[1],"NOT Installed AND WANGOLD"):fields[1]!=0)){bad++;return 1603;}actions++;}
 if(begins(active_sql,"INSERT INTO `CreateFolder`")){if(folders==0?!eqascii(texts[0],"INSTALLDIR"):!eqascii(texts[0],"MENUDIR")){bad++;return 1603;}folders++;}
 if(begins(active_sql,"INSERT INTO `Shortcut`")){if(!eqascii(texts[4],"[#F1]")||!eqascii(texts[5],"INSTALLDIR")){bad++;return 1603;}shortcuts++;}
 if(begins(active_sql,"INSERT INTO `Registry`")){if(fields[1]!=2||ints[1]!=1){bad++;return 1603;}hkcu++;}
 return 0;}
static WmsiStatus close_view(WmsiHandle v){return op(v,2);}
static WmsiStatus close_handle(WmsiHandle h){if(!h||h>next_handle||!types[h]){duplicates++;return 1603;}types[h]=0;live--;return reject()?1603:0;}
static WmsiStatus summary(WmsiHandle db,const WmsiWide *p,uint32_t cap,WmsiHandle *h){if(p||!has(db,1)||cap!=20)return 1603;*h=make(4);return *h?0:1603;}
static WmsiStatus summary_set(WmsiHandle h,uint32_t id,uint32_t vt,int32_t n,const void *f,const WmsiWide *v){if(!id||f||((vt==30)!=(v!=0)))return 1603;WmsiStatus rc=op(h,4);if(rc)return rc;if(id==1){if(vt!=2||n!=(int32_t)expected_cp||summary_cp){bad++;return 1603;}summary_cp=1;}else if(!summary_cp){bad++;return 1603;}return 0;}
static WmsiStatus summary_persist(WmsiHandle h){return op(h,4);}
static WmsiStatus commit(WmsiHandle h){if(op(h,1))return 1603;commits++;return 0;}
static WmsiStatus unused_fetch(WmsiHandle h,WmsiHandle *out){(void)h;(void)out;return 1603;}
static WmsiStatus unused_get_string(WmsiHandle h,uint32_t n,WmsiWide *s,uint32_t *sz){(void)h;(void)n;(void)s;(void)sz;return 1603;}
static int32_t unused_get_int(WmsiHandle h,uint32_t n){(void)h;(void)n;return -1;}
static uint32_t unused_size(WmsiHandle h,uint32_t n){(void)h;(void)n;return 0;}
static int unused_null(WmsiHandle h,uint32_t n){(void)h;(void)n;return 0;}
static WmsiStatus unused_read(WmsiHandle h,uint32_t n,char *p,uint32_t *size){(void)h;(void)n;(void)p;(void)size;return 1603;}
static WmsiStatus unused_summary(WmsiHandle h,uint32_t n,uint32_t *vt,int32_t *i,void *ft,WmsiWide *s,uint32_t *size){(void)h;(void)n;(void)vt;(void)i;(void)ft;(void)s;(void)size;return 1603;}
static WmsiStatus import_db(WmsiHandle db,const WmsiWide *folder,const WmsiWide *name){if(!has(db,1)||!folder||!eqascii(name,"code-in.idt")||imports||dds)return 1603;if(reject())return 1603;imports++;return 0;}
static WmsiStatus export_db(WmsiHandle db,const WmsiWide *table,const WmsiWide *folder,const WmsiWide *name){(void)db;(void)table;(void)folder;(void)name;return 1603;}
static int verify_text(uint32_t cp,const WmsiWide *wide,uint32_t n){if(cp!=expected_cp||n>255||!wide||reject())return 0;for(uint32_t i=0;i<n;i++)if(!wide[i]||(wide[i]>=128&&(cp!=936||wide[i]<19968||wide[i]>40869)))return 0;text_calls++;return 1;}
static void reset(uint32_t fail){imports=dds=actions=folders=shortcuts=hkcu=bad=text_calls=summary_cp=0;step=next_handle=live=commits=duplicates=0;fail_at=fail;memset(types,0,sizeof(types));}
int main(int argc,char **argv){if(argc!=2)return 2;FILE *f=fopen(argv[1],"rb");if(!f)return 2;uint8_t data[2048];size_t n=fread(data,1,sizeof(data),f);fclose(f);WmsiLocalizedRequest r;if(!wmsi_parse2(data,(uint32_t)n,&r))return 2;expected_cp=r.codepage;expected_shortcuts=wmsi_db_menu(&r)+wmsi_db_desktop(&r);expected_folders=1+wmsi_db_menu(&r);
 WmsiApi a={open_db,open_view,record,set_str,set_int,set_str,exec_view,close_view,close_handle,summary,summary_set,summary_persist,commit,unused_fetch,unused_get_string,unused_get_int,unused_size,unused_null,unused_read,unused_summary,import_db,export_db,verify_text,0};reset(0);if(!wmsi_write_database2(&a,&r,(const WmsiWide *)L"db",(const WmsiWide *)L"cab",(const WmsiWide *)L"private")||live||commits!=1||duplicates||imports!=1||dds!=14||actions!=24||folders!=expected_folders||shortcuts!=expected_shortcuts||hkcu!=3+expected_shortcuts||bad||!summary_cp||!text_calls)return 3;uint32_t total=step;
 for(uint32_t fail=1;fail<=total;fail++){reset(fail);int ok=wmsi_write_database2(&a,&r,(const WmsiWide *)L"db",(const WmsiWide *)L"cab",(const WmsiWide *)L"private");if(ok||live||duplicates){fprintf(stderr,"inject %u: ok=%d live=%u duplicate=%u\n",fail,ok,live,duplicates);return 4;}if(commits&&fail!=total){fprintf(stderr,"commit after injected error %u\n",fail);return 5;}}
 printf("WMSI2 fixed writer mock codepage/order pass: %u injected API failures, no leaked/double-close handles; no actual Windows DB evidence\n",total);return 0;}
