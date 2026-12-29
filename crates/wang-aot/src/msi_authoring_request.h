/* Compiler-owned fixed MSI authoring request parser. No I/O, no SQL,
 * no dynamic allocation, no caller-supplied path, no Windows API dispatch. */
#ifndef WANG_MSI_AUTHORING_REQUEST_H
#define WANG_MSI_AUTHORING_REQUEST_H
#include <stdint.h>
#include <stddef.h>
#define WMSI_MAX_FILES 64u
#define WMSI_MAX_PAYLOAD 4194304u
#define WMSI_MAX_REQUEST 4210000u
#define WMSI_BLOCK 32768u
#define WMSI_MAX_DATABASE 8388608u
typedef struct {const uint8_t *p; uint32_t n;} WmsiSlice;
typedef struct {WmsiSlice name,guid;uint32_t size;} WmsiFile;
typedef struct {WmsiSlice product,upgrade,package,shortcut,version,name,manufacturer,folder,entry,cabinet;uint32_t count,total,entry_index;WmsiFile files[WMSI_MAX_FILES];} WmsiRequest;
typedef struct {const uint8_t *p;uint32_t n,at;} WmsiCursor;
static uint32_t wmsi_u16(const uint8_t *p){return (uint32_t)p[0]|((uint32_t)p[1]<<8);}
static uint32_t wmsi_u32(const uint8_t *p){return wmsi_u16(p)|(wmsi_u16(p+2)<<16);}
static int wmsi_eq(WmsiSlice a,WmsiSlice b){if(a.n!=b.n)return 0;for(uint32_t i=0;i<a.n;i++)if(a.p[i]!=b.p[i])return 0;return 1;}
static uint8_t wmsi_upper(uint8_t c){return c>='a'&&c<='z'?(uint8_t)(c-32):c;}
static int wmsi_eqi(WmsiSlice a,WmsiSlice b){if(a.n!=b.n)return 0;for(uint32_t i=0;i<a.n;i++)if(wmsi_upper(a.p[i])!=wmsi_upper(b.p[i]))return 0;return 1;}
static WmsiSlice wmsi_literal(const char *s){uint32_t n=0;while(s[n])n++;return(WmsiSlice){(const uint8_t *)s,n};}
static int wmsi_take(WmsiCursor *c,uint32_t n,WmsiSlice *s){if(c->at>c->n||n>c->n-c->at)return 0;s->p=c->p+c->at;s->n=n;c->at+=n;return 1;}
static int wmsi_field(WmsiCursor *c,uint32_t limit,WmsiSlice *s){WmsiSlice len;if(!wmsi_take(c,2,&len))return 0;uint32_t n=wmsi_u16(len.p);return n>0&&n<=limit&&wmsi_take(c,n,s);}
static int wmsi_guid(WmsiSlice s){if(s.n!=38||s.p[0]!='{'||s.p[37]!='}')return 0;int nonzero=0;for(uint32_t i=1;i<37;i++){uint8_t c=s.p[i];if(i==9||i==14||i==19||i==24){if(c!='-')return 0;}else{if(!((c>='0'&&c<='9')||(c>='A'&&c<='F')))return 0;if(c!='0')nonzero=1;}}return nonzero;}
static int wmsi_alnum(uint8_t c){return (c>='0'&&c<='9')||(c>='A'&&c<='Z')||(c>='a'&&c<='z');}
static int wmsi_reserved(WmsiSlice s){uint32_t n=0;while(n<s.n&&s.p[n]!='.')n++;WmsiSlice stem={s.p,n};if(wmsi_eqi(stem,wmsi_literal("CON"))||wmsi_eqi(stem,wmsi_literal("PRN"))||wmsi_eqi(stem,wmsi_literal("AUX"))||wmsi_eqi(stem,wmsi_literal("NUL")))return 1;if(n==4&&s.p[3]>='1'&&s.p[3]<='9'){WmsiSlice prefix={s.p,3};if(wmsi_eqi(prefix,wmsi_literal("COM"))||wmsi_eqi(prefix,wmsi_literal("LPT")))return 1;}return 0;}
static int wmsi_label(WmsiSlice s){if(!s.n||s.n>64||s.p[0]==' '||s.p[s.n-1]==' ')return 0;for(uint32_t i=0;i<s.n;i++){uint8_t c=s.p[i];if(!wmsi_alnum(c)&&c!=' '&&c!='_'&&c!='-')return 0;}return 1;}
static int wmsi_filename(WmsiSlice s,int folder){if(!s.n||s.n>12||wmsi_reserved(s))return 0;uint32_t dot=s.n;for(uint32_t i=0;i<s.n;i++){uint8_t c=s.p[i];if(c=='.'){if(folder||dot!=s.n)return 0;dot=i;}else if(!wmsi_alnum(c)&&c!='_'&&c!='-')return 0;}return dot>=1&&dot<=8&&(dot==s.n||(s.n-dot-1>=1&&s.n-dot-1<=3));}
static int wmsi_exe(WmsiSlice s){if(s.n<5)return 0;WmsiSlice ext={s.p+s.n-4,4};return wmsi_eqi(ext,wmsi_literal(".EXE"));}
static int wmsi_version(WmsiSlice s){uint32_t at=0;for(uint32_t j=0;j<3;j++){uint32_t start=at,n=0;while(at<s.n&&s.p[at]!='.'){uint8_t c=s.p[at++];if(c<'0'||c>'9'||at-start>5)return 0;n=n*10+(uint32_t)(c-'0');}if(at==start||(at-start>1&&s.p[start]=='0')||n>(j==2?65535u:255u))return 0;if(j<2){if(at>=s.n||s.p[at++]!='.')return 0;}else if(at!=s.n)return 0;}return 1;}
static uint32_t wmsi_file_id(uint32_t index,uint8_t id[4]){uint32_t n=index+1;id[0]='F';if(n>=10){id[1]=(uint8_t)('0'+n/10);id[2]=(uint8_t)('0'+n%10);id[3]=0;return 3;}id[1]=(uint8_t)('0'+n);id[2]=0;return 2;}
static int wmsi_zero(const uint8_t *p,uint32_t n){for(uint32_t i=0;i<n;i++)if(p[i])return 0;return 1;}
static int wmsi_cabinet(const WmsiRequest *r){
 const uint8_t *p=r->cabinet.p;uint32_t len=r->cabinet.n;uint32_t blocks=(r->total+WMSI_BLOCK-1)/WMSI_BLOCK;
 if(len<44||!wmsi_eq((WmsiSlice){p,4},wmsi_literal("MSCF"))||!wmsi_zero(p+4,4)||wmsi_u32(p+8)!=len||!wmsi_zero(p+12,4)||wmsi_u32(p+16)!=44||!wmsi_zero(p+20,4)||p[24]!=3||p[25]!=1||wmsi_u16(p+26)!=1||wmsi_u16(p+28)!=r->count||wmsi_u16(p+30)!=0||wmsi_u16(p+32)!=1||wmsi_u16(p+34)!=0||wmsi_u16(p+40)!=blocks||wmsi_u16(p+42)!=0)return 0;
 uint32_t data_start=wmsi_u32(p+36),at=44,offset=0;if(data_start>len||data_start<44||len-data_start!=r->total+8*blocks)return 0;
 for(uint32_t i=0;i<r->count;i++){uint8_t key[4];uint32_t k=wmsi_file_id(i,key);if(data_start-at<17+k||wmsi_u32(p+at)!=r->files[i].size||wmsi_u32(p+at+4)!=offset||wmsi_u16(p+at+8)!=0||wmsi_u16(p+at+10)!=33||wmsi_u16(p+at+12)!=0||wmsi_u16(p+at+14)!=32||!wmsi_eq((WmsiSlice){p+at+16,k},(WmsiSlice){key,k})||p[at+16+k])return 0;at+=17+k;offset+=r->files[i].size;}
 if(at!=data_start||offset!=r->total)return 0;uint32_t remaining=r->total;
 for(uint32_t i=0;i<blocks;i++){uint32_t block=remaining>WMSI_BLOCK?WMSI_BLOCK:remaining;if(len-at<8+block||wmsi_u32(p+at)!=0||wmsi_u16(p+at+4)!=block||wmsi_u16(p+at+6)!=block)return 0;at+=8+block;remaining-=block;}
 return at==len&&remaining==0;
}
/* Input may be forged independently of Wang checked source. No partial result
 * on reject; caller should discard stack-local r whenever return is false. */
static int wmsi_parse(const uint8_t *p,uint32_t len,WmsiRequest *r){
 if(!p||!r||len<16||len>WMSI_MAX_REQUEST||!wmsi_eq((WmsiSlice){p,8},wmsi_literal("WMSI0001"))||wmsi_u32(p+8)!=len||wmsi_u16(p+14)!=0)return 0;
 r->count=wmsi_u16(p+12);if(!r->count||r->count>WMSI_MAX_FILES)return 0;WmsiCursor c={p,len,16};WmsiSlice *codes[4]={&r->product,&r->upgrade,&r->package,&r->shortcut};
 for(uint32_t i=0;i<4;i++){if(!wmsi_field(&c,38,codes[i])||!wmsi_guid(*codes[i]))return 0;for(uint32_t j=0;j<i;j++)if(wmsi_eq(*codes[i],*codes[j]))return 0;}
 if(!wmsi_field(&c,13,&r->version)||!wmsi_version(r->version)||!wmsi_field(&c,64,&r->name)||!wmsi_label(r->name)||wmsi_reserved(r->name)||!wmsi_field(&c,64,&r->manufacturer)||!wmsi_label(r->manufacturer)||!wmsi_field(&c,8,&r->folder)||!wmsi_filename(r->folder,1)||!wmsi_field(&c,12,&r->entry)||!wmsi_filename(r->entry,0)||!wmsi_exe(r->entry))return 0;
 r->total=0;r->entry_index=WMSI_MAX_FILES;
 for(uint32_t i=0;i<r->count;i++){WmsiFile *f=&r->files[i];WmsiSlice raw;if(!wmsi_field(&c,12,&f->name)||!wmsi_filename(f->name,0)||!wmsi_field(&c,38,&f->guid)||!wmsi_guid(f->guid)||!wmsi_take(&c,4,&raw))return 0;for(uint32_t j=0;j<4;j++)if(wmsi_eq(f->guid,*codes[j]))return 0;for(uint32_t j=0;j<i;j++)if(wmsi_eq(f->guid,r->files[j].guid)||wmsi_eqi(f->name,r->files[j].name))return 0;f->size=wmsi_u32(raw.p);if(f->size>WMSI_MAX_PAYLOAD-r->total)return 0;r->total+=f->size;if(wmsi_eq(f->name,r->entry)){if(!f->size)return 0;r->entry_index=i;}}
 WmsiSlice raw;if(r->entry_index==WMSI_MAX_FILES||!r->total||!wmsi_take(&c,4,&raw)||!wmsi_take(&c,wmsi_u32(raw.p),&r->cabinet)||c.at!=c.n)return 0;return wmsi_cabinet(r);
}
#endif
