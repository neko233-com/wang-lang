#define _WIN64 1
#include "msi_authoring_database.h"
#include <stdio.h>
#include <string.h>
static uint32_t step,fail,next,live,dup,mode,fetched,offset;static uint8_t types[32];static uint8_t data[117];
static int reject(void){return ++step==fail;}
static WmsiHandle make(uint8_t type){if(reject()||next>=31)return 0;WmsiHandle h=++next;types[h]=type;live++;return h;}
static int has(WmsiHandle h,uint8_t type){return h&&h<=next&&types[h]==type;}
static WmsiStatus closeh(WmsiHandle h){if(!h||h>next||!types[h]){dup++;return 1603;}types[h]=0;live--;return reject()?1603:0;}
static WmsiStatus openview(WmsiHandle db,const WmsiWide *sql,WmsiHandle *h){if(!db||!sql)return 1603;*h=make(1);return *h?0:1603;}
static WmsiHandle create(uint32_t n){return n==1?make(2):0;}
static WmsiStatus setstr(WmsiHandle h,uint32_t i,const WmsiWide *v){return !has(h,2)||i!=1||!v||reject()?1603:0;}
static WmsiStatus execute(WmsiHandle h,WmsiHandle r){return !has(h,1)||(r&&!has(r,2))||reject()?1603:0;}
static WmsiStatus closeview(WmsiHandle h){return !has(h,1)||reject()?1603:0;}
static WmsiStatus fetch(WmsiHandle h,WmsiHandle *r){if(!has(h,1)||reject())return 1603;if(fetched++){*r=0;return WMSI_NO_MORE_ITEMS;}*r=make(3);return *r?0:1603;}
static WmsiStatus getstr(WmsiHandle h,uint32_t i,WmsiWide *out,uint32_t *n){
 if(!has(h,3)||reject())return 1603;const WmsiWide *s=0;static const WmsiWide han[]={0x957f,0x540d,0};
 if(mode==1&&i==1)s=han;else if(mode==3&&i==1)s=(const WmsiWide *)L"F1";else if(mode==3&&i==2)s=(const WmsiWide *)L"C1";else if(mode==3&&i==3)s=(const WmsiWide *)L"APP.EXE|LongExample.exe";else return 1603;
 uint32_t len=0;while(s[len])len++;if(*n<=len)return 1603;for(uint32_t j=0;j<=len;j++)out[j]=s[j];*n=len;return 0;}
static int32_t getint(WmsiHandle h,uint32_t i){if(!has(h,3)||reject())return -99;if(mode==1&&i==3)return 42;if(mode==3&&i==4)return 3;if(mode==3&&i==5)return 16896;if(mode==3&&i==6)return 1;return -99;}
static int isnull(WmsiHandle h,uint32_t i){int yes=mode==1?i==2:mode==3&&(i==7||i==8);if(!has(h,3)||reject())return !yes;return yes;}
static uint32_t datasize(WmsiHandle h,uint32_t i){return !has(h,3)||i!=1||reject()?0:117;}
static WmsiStatus readstream(WmsiHandle h,uint32_t i,char *out,uint32_t *n){if(!has(h,3)||i!=1||reject())return 1603;uint32_t m=117-offset;if(m>*n)m=*n;memcpy(out,data+offset,m);offset+=m;*n=m;return 0;}
static WmsiStatus summaryget(WmsiHandle h,uint32_t field,uint32_t *vt,int32_t *integer,void *ft,WmsiWide *out,uint32_t *n){(void)h;(void)ft;if(reject())return 1603;if(field==1){*vt=WMSI_VT_I2;*integer=936;return 0;}if(field==3&&out&&*n>=3){*vt=WMSI_VT_LPSTR;out[0]=0x957f;out[1]=0x540d;out[2]=0;*n=2;return 0;}return 1603;}
static void reset(uint32_t f,uint32_t m){step=next=live=dup=fetched=offset=0;fail=f;mode=m;memset(types,0,sizeof(types));}
static int attempt(const WmsiApi *a,uint32_t m){
 if(m==1){const WmsiValue expected[]={wmsi_text(wmsi_literal("\xe9\x95\xbf\xe5\x90\x8d")),wmsi_null(),wmsi_int(42)};return wmsi_select_row(a,99,(const WmsiWide *)L"fixed",wmsi_str("key"),expected,3);}
 if(m==2)return wmsi_stream_eq(a,99,(WmsiSlice){data,117});
 if(m==3){WmsiLocalizedRequest r={0};r.common.count=1;r.common.files[0].name=wmsi_literal("APP.EXE");r.common.files[0].size=3;r.long_names[0]=wmsi_literal("LongExample.exe");return wmsi_file_rows(a,99,&r.common,&r);}
 return wmsi_summary_string_eq(a,99,3,wmsi_literal("\xe9\x95\xbf\xe5\x90\x8d"))&&wmsi_summary_number_eq(a,99,1,WMSI_VT_I2,936);
}
int main(void){for(uint32_t i=0;i<117;i++)data[i]=(uint8_t)i;
 WmsiApi a={0};a.open_view=openview;a.create_record=create;a.set_string=setstr;a.execute=execute;a.close_view=closeview;a.close_handle=closeh;a.fetch=fetch;a.get_string=getstr;a.get_integer=getint;a.is_null=isnull;a.get_data_size=datasize;a.read_stream=readstream;a.summary_get=summaryget;
 for(uint32_t m=1;m<=4;m++){reset(0,m);if(!attempt(&a,m)||live||dup){fprintf(stderr,"positive mode %u\n",m);return 2;}uint32_t total=step;for(uint32_t f=1;f<=total;f++){reset(f,m);if(attempt(&a,m)||live||dup){fprintf(stderr,"failure mode %u call %u\n",m,f);return 3;}}printf("readback helper mode %u %u injected failures no leaked handles\n",m,total);}
 return 0;}
