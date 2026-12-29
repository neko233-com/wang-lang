/* Included only by the Windows Types lane after its existing held-ancestry
 * and filesystem primitives. No Linux/Apple asset source changes. */
#if defined(_WIN64) && defined(WANG_FREESTANDING)
#include "msi_authoring_database.h"
#define WMSI_READ_CONTROL 0x00020000ul
#define WMSI_DELETE 0x00010000ul
#define WMSI_READ_ATTR 0x80ul
#define WMSI_SHARE_READ 1ul
#define WMSI_OPEN_EXISTING 3ul
#define WMSI_CREATE_NEW 1ul
#define WMSI_REPARSE 0x00200000ul
#define WMSI_BACKUP 0x02000000ul
#define WMSI_GENERIC_READ 0x80000000ul
#define WMSI_GENERIC_WRITE 0x40000000ul
#define WMSI_PATH_CAP 260u
/* Exact system DLL discovery; no user DLL path, arbitrary symbols or external
 * provider. All references live only during this operation. */
typedef struct {
 void *msi,*advapi;WmsiApi api;
 int (*open_token)(void *,unsigned long,void **);
 int (*token_info)(void *,int,void *,unsigned long,unsigned long *);
 int (*sid_to_string)(void *,TWide **);
 int (*sddl_to_sd)(const TWide *,unsigned long,void **,unsigned long *);
 int (*sid_valid)(void *);unsigned long (*sid_len)(void *);int (*sid_equal)(void *,void *);
 unsigned long (*security_info)(void *,int,unsigned long,void **,void **,void **,void **,void **);
 int (*sd_control)(void *,unsigned short *,unsigned long *);
 int (*get_ace)(void *,unsigned long,void **);void *(*local_free)(void *);
} WmsiWindows;
static int wmsi_windows_unload(WmsiWindows *w){int ok=1;if(w->advapi&&!FreeLibrary(w->advapi))ok=0;if(w->msi&&!FreeLibrary(w->msi))ok=0;w->advapi=0;w->msi=0;return ok;}
/* Built-in Windows conversion only, never best fit or a default replacement. */
static int wmsi_windows_cp_validate(uint32_t cp,const WmsiWide *wide,uint32_t n){
 if((cp!=936&&cp!=1252)||n>255||!wide)return 0;if(!n)return 1;
 char encoded[512];TWide again[256];int used=0;
 int size=WideCharToMultiByte(cp,0x400u/*WC_NO_BEST_FIT_CHARS*/,wide,(int)n,encoded,sizeof(encoded),0,&used);
 if(size<=0||size>(int)sizeof(encoded)||used)return 0;
 int chars=MultiByteToWideChar(cp,8u/*MB_ERR_INVALID_CHARS*/,encoded,size,again,256);
 if(chars!=(int)n)return 0;for(uint32_t i=0;i<n;i++)if(again[i]!=wide[i])return 0;return 1;
}
static int wmsi_windows_load(WmsiWindows *w,int localized){
 t_zero(w,sizeof(*w));w->msi=LoadLibraryExW(L"msi.dll",0,0x800u);w->advapi=LoadLibraryExW(L"advapi32.dll",0,0x800u);void *kernel=GetModuleHandleW(L"kernel32.dll");if(!w->msi||!w->advapi||!kernel)goto bad;
 #define WMSI_LOAD(field,lib,name) do{void *address=GetProcAddress(lib,name);if(!address||sizeof(w->field)!=sizeof(address))goto bad;t_copy(&w->field,&address,sizeof(address));}while(0)
 WMSI_LOAD(api.open_database,w->msi,"MsiOpenDatabaseW");WMSI_LOAD(api.open_view,w->msi,"MsiDatabaseOpenViewW");WMSI_LOAD(api.create_record,w->msi,"MsiCreateRecord");WMSI_LOAD(api.set_string,w->msi,"MsiRecordSetStringW");WMSI_LOAD(api.set_integer,w->msi,"MsiRecordSetInteger");WMSI_LOAD(api.set_stream,w->msi,"MsiRecordSetStreamW");WMSI_LOAD(api.execute,w->msi,"MsiViewExecute");WMSI_LOAD(api.close_view,w->msi,"MsiViewClose");WMSI_LOAD(api.close_handle,w->msi,"MsiCloseHandle");WMSI_LOAD(api.summary,w->msi,"MsiGetSummaryInformationW");WMSI_LOAD(api.summary_set,w->msi,"MsiSummaryInfoSetPropertyW");WMSI_LOAD(api.summary_persist,w->msi,"MsiSummaryInfoPersist");WMSI_LOAD(api.commit,w->msi,"MsiDatabaseCommit");WMSI_LOAD(api.fetch,w->msi,"MsiViewFetch");WMSI_LOAD(api.get_string,w->msi,"MsiRecordGetStringW");WMSI_LOAD(api.get_integer,w->msi,"MsiRecordGetInteger");WMSI_LOAD(api.get_data_size,w->msi,"MsiRecordDataSize");WMSI_LOAD(api.is_null,w->msi,"MsiRecordIsNull");WMSI_LOAD(api.read_stream,w->msi,"MsiRecordReadStream");WMSI_LOAD(api.summary_get,w->msi,"MsiSummaryInfoGetPropertyW");
 WMSI_LOAD(open_token,w->advapi,"OpenProcessToken");WMSI_LOAD(token_info,w->advapi,"GetTokenInformation");WMSI_LOAD(sid_to_string,w->advapi,"ConvertSidToStringSidW");WMSI_LOAD(sddl_to_sd,w->advapi,"ConvertStringSecurityDescriptorToSecurityDescriptorW");WMSI_LOAD(sid_valid,w->advapi,"IsValidSid");WMSI_LOAD(sid_len,w->advapi,"GetLengthSid");WMSI_LOAD(sid_equal,w->advapi,"EqualSid");WMSI_LOAD(security_info,w->advapi,"GetSecurityInfo");WMSI_LOAD(sd_control,w->advapi,"GetSecurityDescriptorControl");WMSI_LOAD(get_ace,w->advapi,"GetAce");WMSI_LOAD(local_free,kernel,"LocalFree");
 if(localized){WMSI_LOAD(api.database_import,w->msi,"MsiDatabaseImportW");WMSI_LOAD(api.database_export,w->msi,"MsiDatabaseExportW");w->api.validate_unicode=wmsi_windows_cp_validate;}
 #undef WMSI_LOAD
 return 1;bad:(void)wmsi_windows_unload(w);return 0;
}
/* Current token owner only; explicit protected inheritable single ACE.
 * Same Windows principal is part of the trusted runtime boundary, not
 * defended against intentional concurrent same-principal path manipulation. */
typedef struct {void *sid;void *sd;uint8_t token_buf[1024];} WmsiOwner;
typedef struct {uint32_t length;void *sd;int inherit;} WmsiSecurityAttributes;
typedef char WmsiSecurityAttributesSize[(sizeof(WmsiSecurityAttributes)==24)?1:-1];
static int wmsi_append_wide(TWide *out,uint32_t cap,uint32_t *at,const TWide *text){while(*text){if(*at+1>=cap)return 0;out[(*at)++]=*text++;}out[*at]=0;return 1;}
static int wmsi_owner_init(WmsiWindows *w,WmsiOwner *owner){void *token=0;TWide *sid_text=0;unsigned long needed=0;int ok=0;t_zero(owner,sizeof(*owner));
 if(!w->open_token((void *)(intptr_t)-1,8u,&token)||!token||!w->token_info(token,1,owner->token_buf,sizeof(owner->token_buf),&needed)||needed<16||needed>sizeof(owner->token_buf))goto done;
 owner->sid=*(void **)owner->token_buf;uintptr_t addr=(uintptr_t)owner->sid,base=(uintptr_t)owner->token_buf;if(addr<base||addr-base>=needed||!w->sid_valid(owner->sid)||w->sid_len(owner->sid)>needed-(addr-base)||!w->sid_to_string(owner->sid,&sid_text)||!sid_text)goto done;
 TWide sddl[384];uint32_t at=0;if(!wmsi_append_wide(sddl,384,&at,L"O:")||!wmsi_append_wide(sddl,384,&at,sid_text)||!wmsi_append_wide(sddl,384,&at,L"D:P(A;OICI;FA;;;")||!wmsi_append_wide(sddl,384,&at,sid_text)||!wmsi_append_wide(sddl,384,&at,L")")||!w->sddl_to_sd(sddl,1,&owner->sd,0)||!owner->sd)goto done;ok=1;
 done:if(sid_text&&w->local_free(sid_text))ok=0;if(token&&!CloseHandle(token))ok=0;if(!ok&&owner->sd){(void)w->local_free(owner->sd);owner->sd=0;}return ok;
}
static int wmsi_owner_close(WmsiWindows *w,WmsiOwner *owner){int ok=!owner->sd||!w->local_free(owner->sd);t_zero(owner,sizeof(*owner));return ok;}
static int wmsi_owner_acl(WmsiWindows *w,const WmsiOwner *owner,void *h,int directory){void *actual_owner=0,*acl=0,*sd=0,*ace=0;int ok=0;unsigned short control=0;unsigned long rev=0;
 if(w->security_info(h,1,5,&actual_owner,0,&acl,0,&sd)!=0||!sd||!actual_owner||!acl||!w->sid_valid(actual_owner)||!w->sid_equal(actual_owner,owner->sid)||!w->sd_control(sd,&control,&rev)||(directory&&!(control&0x1000u)))goto done;
 const uint8_t *a=(const uint8_t *)acl;uint32_t size=wmsi_u16(a+2);if(size<16||wmsi_u16(a+4)!=1||!w->get_ace(acl,0,&ace)||!ace)goto done;const uint8_t *p=(const uint8_t *)ace;uintptr_t delta=(uintptr_t)p-(uintptr_t)a;if(delta>size-8||p[0]!=0||(p[1]&8u)||(directory&&(p[1]&3u)!=3u)||wmsi_u16(p+2)<16||wmsi_u16(p+2)>size-delta)goto done;
 void *sid=(void *)(p+8);if(!w->sid_valid(sid)||w->sid_len(sid)>wmsi_u16(p+2)-8u||!w->sid_equal(sid,owner->sid))goto done;ok=1;
 done:if(sd&&w->local_free(sd))ok=0;return ok;
}
static int wmsi_handle_valid(void *h){return h&&h!=(void *)(intptr_t)-1;}
static int wmsi_exact_held(WmsiWindows *w,const WmsiOwner *owner,void *h,TWide *path,int units,int directory,TSysRenameIdentity *identity,TWide *check){return wmsi_handle_valid(h)&&t_sys_rename_identity(h,directory,identity)&&t_sys_rename_exact(h,path,units,check)&&wmsi_owner_acl(w,owner,h,directory);}
static int wmsi_close_file(void **h){int ok=!wmsi_handle_valid(*h)||CloseHandle(*h);*h=0;return ok;}
/* No name-based deletion. Open exact ordinary owner object without sharing,
 * compare held identity when available, mark deletion through same handle. */
static int wmsi_remove_owned(WmsiWindows *w,const WmsiOwner *owner,TWide *path,int units,int directory,const TSysRenameIdentity *expected,TWide *check){void *h=CreateFileW(path,WMSI_DELETE|WMSI_READ_CONTROL|WMSI_READ_ATTR,0,0,WMSI_OPEN_EXISTING,WMSI_REPARSE|(directory?WMSI_BACKUP:0),0);if(!wmsi_handle_valid(h)){unsigned long e=GetLastError();return !expected&&(e==2u||e==3u);}TSysRenameIdentity now;int ok=wmsi_exact_held(w,owner,h,path,units,directory,&now,check)&&(!expected||t_sys_rename_same(&now,expected));unsigned char remove=1;if(ok)ok=SetFileInformationByHandle(h,4,&remove,sizeof(remove));if(!CloseHandle(h))ok=0;return ok;}
static int wmsi_append_leaf(TWide out[WMSI_PATH_CAP],const TWide *parent,int parent_units,const TWide *leaf,int *units){if(parent_units<7||parent_units>=WMSI_PATH_CAP)return 0;for(int i=0;i<parent_units;i++)out[i]=parent[i];uint32_t at=(uint32_t)parent_units;if(out[at-1]!='\\')out[at++]='\\';if(!wmsi_append_wide(out,WMSI_PATH_CAP,&at,leaf))return 0;*units=(int)at;return 1;}
static int wmsi_write_cabinet(void *h,WmsiSlice cab){uint32_t at=0;while(at<cab.n){unsigned long n=0;if(!WriteFile(h,cab.p+at,cab.n-at,&n,0)||!n||n>cab.n-at)return 0;at+=n;}return FlushFileBuffers(h);}
static int wmsi_read_cabinet(void *h,WmsiSlice cab){long long size=0;if(!GetFileSizeEx(h,&size)||size!=(long long)cab.n)return 0;uint8_t tmp[4096];uint32_t at=0;while(at<cab.n){unsigned long n=cab.n-at;if(n>sizeof(tmp))n=sizeof(tmp);unsigned long got=0;if(!ReadFile(h,tmp,n,&got,0)||got!=n)return 0;for(uint32_t i=0;i<got;i++)if(tmp[i]!=cab.p[at+i])return 0;at+=got;}return 1;}
static TWangStr *wmsi_read_result(void *h){long long n=0;if(!GetFileSizeEx(h,&n)||n<512||n>WMSI_MAX_DATABASE)return 0;TWangStr *buf=(TWangStr *)t_alloc(sizeof(TWangStr));if(!buf)return 0;buf->data=(char *)t_alloc((t_u64)n+1u);if(!buf->data){t_free(buf);return 0;}buf->len=(t_u64)n;buf->cap=(t_u64)n;buf->owner=buf;buf->owner_len=0;buf->data[n]=0;uint32_t at=0;while(at<(uint32_t)n){unsigned long got=0;if(!ReadFile(h,buf->data+at,(uint32_t)n-at,&got,0)||!got||got>(uint32_t)n-at){t_free(buf->data);t_free(buf);return 0;}at+=got;}static const uint8_t magic[]={0xd0,0xcf,0x11,0xe0,0xa1,0xb1,0x1a,0xe1};for(uint32_t i=0;i<8;i++)if((uint8_t)buf->data[i]!=magic[i]){t_free(buf->data);t_free(buf);return 0;}buf->owner=buf;return buf;}
/* Fixed codepage file owners. Caller owns and holds the exact private parent
 * throughout; unknown output can never become success. */
typedef struct {
 TWide input[WMSI_PATH_CAP],output[WMSI_PATH_CAP];int input_units,output_units;
 int input_created,input_known,export_attempted,output_known;void *in_hold,*out_hold;
 TSysRenameIdentity input_id,output_id;
} WmsiCodepageScratch;
static int wmsi_cp_begin(WmsiWindows *w,WmsiOwner *owner,WmsiCodepageScratch *cp,const TWide *directory,int units,const TSysRenameIdentity *parent,TWide *check,uint32_t page){
 if(!wmsi_append_leaf(cp->input,directory,units,L"code-in.idt",&cp->input_units)||!wmsi_append_leaf(cp->output,directory,units,L"code-out.idt",&cp->output_units))return 0;
 if(GetFileAttributesW(cp->output)!=T_INVALID_ATTRIBUTES||GetLastError()!=2u)return 0;
 WmsiSlice idt=wmsi_codepage_document(page);if(!idt.n)return 0;
 cp->in_hold=CreateFileW(cp->input,WMSI_GENERIC_WRITE|WMSI_READ_CONTROL|WMSI_READ_ATTR,WMSI_SHARE_READ,0,WMSI_CREATE_NEW,WMSI_REPARSE,0);
 if(!wmsi_handle_valid(cp->in_hold))return 0;cp->input_created=1;
 if(!wmsi_exact_held(w,owner,cp->in_hold,cp->input,cp->input_units,0,&cp->input_id,check)||cp->input_id.volume!=parent->volume)return 0;cp->input_known=1;
 if(!wmsi_write_cabinet(cp->in_hold,idt)||!wmsi_close_file(&cp->in_hold))return 0;
 cp->in_hold=CreateFileW(cp->input,WMSI_GENERIC_READ|WMSI_READ_CONTROL|WMSI_READ_ATTR,WMSI_SHARE_READ,0,WMSI_OPEN_EXISTING,WMSI_REPARSE,0);TSysRenameIdentity now;
 return wmsi_exact_held(w,owner,cp->in_hold,cp->input,cp->input_units,0,&now,check)&&t_sys_rename_same(&now,&cp->input_id)&&wmsi_read_cabinet(cp->in_hold,idt);
}
static int wmsi_cp_verify_export(WmsiWindows *w,WmsiOwner *owner,WmsiCodepageScratch *cp,const TSysRenameIdentity *parent,TWide *check,uint32_t page){
 cp->out_hold=CreateFileW(cp->output,WMSI_GENERIC_READ|WMSI_READ_CONTROL|WMSI_READ_ATTR,WMSI_SHARE_READ,0,WMSI_OPEN_EXISTING,WMSI_REPARSE,0);
 if(!wmsi_exact_held(w,owner,cp->out_hold,cp->output,cp->output_units,0,&cp->output_id,check)||cp->output_id.volume!=parent->volume)return 0;cp->output_known=1;
 long long size=0;uint8_t raw[128];unsigned long n=0;
 return GetFileSizeEx(cp->out_hold,&size)&&size>0&&size<=128&&ReadFile(cp->out_hold,raw,(unsigned long)size,&n,0)&&n==(unsigned long)size&&wmsi_codepage_export_valid((WmsiSlice){raw,(uint32_t)n},page);
}
static int wmsi_cp_close_handles(WmsiCodepageScratch *cp){int ok=wmsi_close_file(&cp->in_hold);if(!wmsi_close_file(&cp->out_hold))ok=0;return ok;}
static int wmsi_cp_remove_owned(WmsiWindows *w,WmsiOwner *owner,WmsiCodepageScratch *cp,TWide *check){
 int ok=1;
 if(cp->export_attempted&&!wmsi_remove_owned(w,owner,cp->output,cp->output_units,0,cp->output_known?&cp->output_id:0,check))ok=0;
 if(cp->input_created&&!wmsi_remove_owned(w,owner,cp->input,cp->input_units,0,cp->input_known?&cp->input_id:0,check))ok=0;
 return ok;
}
/* Requires read/write/delete/traverse capability. User specifies existing
 * scratch root; no arbitrary output destination or user SQL is dispatched.
 * Born files are cleaned only in exact held private directory. No fallback. */
static slot_t wmsi_authoring_error(const char *reason){return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new(reason,t_strlen_(reason)));}
static slot_t wmsi_authoring_windows(const TWangStr *request,const TWangStr *scratch){
 if(!t_sys_cap_read||!t_sys_cap_write||!t_sys_cap_delete||!t_sys_cap_traverse)return wmsi_authoring_error("PermissionDenied");if(!request||!request->data||request->len<8||request->len>WMSI2_MAX_REQUEST)return wmsi_authoring_error("InvalidAuthoringRequest");if(!scratch||!scratch->data||scratch->len<1||scratch->len!=(t_u64)t_sys_len(scratch->data))return wmsi_authoring_error("InvalidScratchRoot");WmsiLocalizedRequest parsed;WmsiRequest *r=&parsed.common;const uint8_t *wire=(const uint8_t *)request->data;uint32_t n=(uint32_t)request->len;int localized=wmsi_eq((WmsiSlice){wire,8},wmsi_literal("WMSI0002"));
 if(localized){if(!wmsi_parse2(wire,n,&parsed))return wmsi_authoring_error("InvalidAuthoringRequest");}
 else if(!wmsi_eq((WmsiSlice){wire,8},wmsi_literal("WMSI0001"))||!wmsi_parse(wire,n,r))return wmsi_authoring_error("InvalidAuthoringRequest");
 WmsiCodepageScratch cp={0};TSysLocalPath root;slot_t path_error=0;if(!t_sys_local_path(scratch,&root,&path_error,TS_FOLLOW))return t_fs_range_open_error(path_error);WmsiWindows w;WmsiOwner owner;int directory_failure=0,loaded=0,owner_ready=0,dir_created=0,cab_created=0,db_attempted=0,dir_known=0,cab_known=0,db_known=0,clean=1;void *dir=0,*cab=0,*db=0;TWangStr *result=0;const char *error="AuthoringFailed";
 TSysRenameChain *chain=(TSysRenameChain *)t_alloc(sizeof(TSysRenameChain));TWide *check=(TWide *)t_alloc((T_SYS_RENAME_PATH+1)*sizeof(TWide));TWide directory[WMSI_PATH_CAP],cab_path[WMSI_PATH_CAP],db_path[WMSI_PATH_CAP];int dir_units=0,cab_units=0,db_units=0;TSysRenameIdentity dir_id,cab_id,db_id;
 if(chain)t_zero(chain,sizeof(*chain));if(!chain||!check){error="OutOfMemory";goto done;}
 if(root.length<8||root.length>180){error="InvalidScratchRoot";goto done;}if(!wmsi_windows_load(&w,localized)){error="Unsupported";goto done;}loaded=1;if(!wmsi_owner_init(&w,&owner)){error="ScratchOwnerUnavailable";goto done;}owner_ready=1;
 uint8_t entropy[16];if(!t_windows_system_random(entropy,sizeof(entropy))){error="EntropyUnavailable";goto done;}TWide leaf[42];const TWide prefix[]=L"WangMsi-";for(int i=0;i<8;i++)leaf[i]=prefix[i];const TWide hex[]=L"0123456789abcdef";for(int i=0;i<16;i++){leaf[8+2*i]=hex[entropy[i]>>4];leaf[9+2*i]=hex[entropy[i]&15];}leaf[40]=0;
 if(!wmsi_append_leaf(directory,root.wide,root.length,leaf,&dir_units)||!wmsi_append_leaf(cab_path,directory,dir_units,L"payload.cab",&cab_units)||!wmsi_append_leaf(db_path,directory,dir_units,L"author.msi",&db_units)){error="InvalidScratchRoot";goto done;}
 TSysLocalPath held=root;held.wide=directory;held.length=dir_units;int leaf_start=dir_units-40;const char *cause=t_sys_rename_hold(&held,chain,leaf_start,check,1);if(cause){error="ScratchCustodyFailed";goto done;}if(!t_sys_rename_chain_valid(&held,chain,check,0)){error="ScratchCustodyFailed";goto done;}
 WmsiSecurityAttributes sa={sizeof(sa),owner.sd,0};if(!CreateDirectoryW(directory,&sa)){error="ScratchCreateFailed";goto done;}dir_created=1;
 dir=CreateFileW(directory,WMSI_READ_CONTROL|WMSI_READ_ATTR|0x20u,WMSI_SHARE_READ,0,WMSI_OPEN_EXISTING,WMSI_REPARSE|WMSI_BACKUP,0);
 if(!wmsi_handle_valid(dir)){directory_failure=1;error="ScratchDirectoryOpenFailed";goto done;}
 if(!t_sys_rename_identity(dir,1,&dir_id)){directory_failure=2;error="ScratchDirectoryIdentityFailed";goto done;}
 if(!t_sys_rename_exact(dir,directory,dir_units,check)){directory_failure=3;error="ScratchDirectoryPathFailed";goto done;}
 if(!wmsi_owner_acl(&w,&owner,dir,1)){directory_failure=4;error="ScratchDirectoryAclFailed";goto done;}
 dir_known=1;if(dir_id.volume!=chain->held[0].identity.volume){error="ScratchCustodyFailed";goto done;}
 if(localized&&!wmsi_cp_begin(&w,&owner,&cp,directory,dir_units,&dir_id,check,parsed.codepage)){error="CodepageImportCustodyFailed";goto done;}
 cab=CreateFileW(cab_path,WMSI_GENERIC_WRITE|WMSI_READ_CONTROL|WMSI_READ_ATTR,WMSI_SHARE_READ,0,WMSI_CREATE_NEW,WMSI_REPARSE,0);if(!wmsi_handle_valid(cab))goto done;cab_created=1;
 if(!wmsi_exact_held(&w,&owner,cab,cab_path,cab_units,0,&cab_id,check))goto done;cab_known=1;if(!wmsi_write_cabinet(cab,r->cabinet)||!wmsi_close_file(&cab))goto done;
 cab=CreateFileW(cab_path,WMSI_GENERIC_READ|WMSI_READ_CONTROL|WMSI_READ_ATTR,WMSI_SHARE_READ,0,WMSI_OPEN_EXISTING,WMSI_REPARSE,0);TSysRenameIdentity current;
 if(!wmsi_exact_held(&w,&owner,cab,cab_path,cab_units,0,&current,check)||!t_sys_rename_same(&cab_id,&current)||!wmsi_read_cabinet(cab,r->cabinet)||!t_sys_rename_chain_valid(&held,chain,check,0))goto done;
 if(GetFileAttributesW(db_path)!=T_INVALID_ATTRIBUTES||GetLastError()!=2u){error="ScratchDatabaseExists";goto done;}db_attempted=1;
 /* APIs use ordinary bounded Win32 path (without extended prefix); held
  * exact path chain and leaf identities use extended path comparison. */
 if(localized){if(!wmsi_write_database2(&w.api,&parsed,db_path+4,cab_path+4,directory+4))goto done;}
 else if(!wmsi_write_database(&w.api,r,db_path+4,cab_path+4))goto done;
 db=CreateFileW(db_path,WMSI_GENERIC_READ|WMSI_READ_CONTROL|WMSI_READ_ATTR,WMSI_SHARE_READ,0,WMSI_OPEN_EXISTING,WMSI_REPARSE,0);if(!wmsi_exact_held(&w,&owner,db,db_path,db_units,0,&db_id,check))goto done;db_known=1;
 if(localized){
  if(GetFileAttributesW(cp.output)!=T_INVALID_ATTRIBUTES||GetLastError()!=2u){error="CodepageExportExists";goto done;}
  cp.export_attempted=1;if(!wmsi_verify_database2(&w.api,&parsed,db_path+4,directory+4)||!wmsi_cp_verify_export(&w,&owner,&cp,&dir_id,check,parsed.codepage)){error="CodepageAuthoringReadbackFailed";goto done;}
 }else if(!wmsi_verify_database(&w.api,r,db_path+4)){error="AuthoringReadbackFailed";goto done;}
 if(!t_sys_rename_chain_valid(&held,chain,check,0)||!wmsi_exact_held(&w,&owner,db,db_path,db_units,0,&current,check)||!t_sys_rename_same(&current,&db_id)){error="AuthoringReadbackFailed";goto done;}
 result=wmsi_read_result(db);if(!result){error="AuthoringReadbackFailed";goto done;}
 done:if(!wmsi_close_file(&db))clean=0;if(!wmsi_close_file(&cab))clean=0;if(!wmsi_cp_close_handles(&cp))clean=0;
 if(dir_known&&owner_ready&&t_sys_rename_chain_valid(&held,chain,check,0)&&wmsi_exact_held(&w,&owner,dir,directory,dir_units,1,&current,check)&&t_sys_rename_same(&current,&dir_id)){if(localized&&!wmsi_cp_remove_owned(&w,&owner,&cp,check))clean=0;if(db_attempted&&!wmsi_remove_owned(&w,&owner,db_path,db_units,0,db_known?&db_id:0,check))clean=0;if(cab_created&&!wmsi_remove_owned(&w,&owner,cab_path,cab_units,0,cab_known?&cab_id:0,check))clean=0;}
 else if(dir_created)clean=0;
 if(!wmsi_close_file(&dir))clean=0;if(dir_known&&owner_ready&&t_sys_rename_chain_valid(&held,chain,check,0)){if(!wmsi_remove_owned(&w,&owner,directory,dir_units,1,&dir_id,check))clean=0;}else if(dir_created)clean=0;
 if(chain){if(!t_sys_rename_close(chain))clean=0;t_free(chain);}if(check)t_free(check);if(owner_ready&&!wmsi_owner_close(&w,&owner))clean=0;if(loaded&&!wmsi_windows_unload(&w))clean=0;t_sys_release_local(&root);
 if(!clean){if(result){t_free(result->data);t_free(result);}/* Only fixed non-sensitive phase names; never expose scratch paths or owner SID. */
 if(directory_failure==1)return wmsi_authoring_error("ScratchCleanupUncertain:ScratchDirectoryOpenFailed");
 if(directory_failure==2)return wmsi_authoring_error("ScratchCleanupUncertain:ScratchDirectoryIdentityFailed");
 if(directory_failure==3)return wmsi_authoring_error("ScratchCleanupUncertain:ScratchDirectoryPathFailed");
 if(directory_failure==4)return wmsi_authoring_error("ScratchCleanupUncertain:ScratchDirectoryAclFailed");
 return wmsi_authoring_error("ScratchCleanupUncertain");}return result?wang_result_new(0,(slot_t)(intptr_t)result):wmsi_authoring_error(error);
}
#endif
