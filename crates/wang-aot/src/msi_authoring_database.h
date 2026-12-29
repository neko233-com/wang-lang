/* Fixed typed msi.dll database writer, independent of filesystem custody.
 * Native wrapper must first validate WMSI envelope and own exclusive ordinary
 * temp dir/paths; this helper never accepts a caller path or arbitrary SQL.
 * No MsiInstallProduct API, no service or registry action. Windows x64 ABI. */
#ifndef WANG_MSI_AUTHORING_DATABASE_H
#define WANG_MSI_AUTHORING_DATABASE_H
#include "msi_authoring_request2.h"
#if defined(_WIN64)
typedef unsigned short WmsiWide;
typedef uint32_t WmsiHandle;
typedef uint32_t WmsiStatus;
#define WMSI_OK 0u
#define WMSI_NO_MORE_ITEMS 259u
#define WMSI_VT_I2 2u
#define WMSI_VT_I4 3u
#define WMSI_VT_LPSTR 30u
#define WMSI_VALUE_NULL 0u
#define WMSI_VALUE_TEXT 1u
#define WMSI_VALUE_INT 2u
#define WMSI_VALUE_STREAM 3u
typedef struct {
 WmsiStatus (*open_database)(const WmsiWide *,const WmsiWide *,WmsiHandle *);
 WmsiStatus (*open_view)(WmsiHandle,const WmsiWide *,WmsiHandle *);
 WmsiHandle (*create_record)(uint32_t);
 WmsiStatus (*set_string)(WmsiHandle,uint32_t,const WmsiWide *);
 WmsiStatus (*set_integer)(WmsiHandle,uint32_t,int32_t);
 WmsiStatus (*set_stream)(WmsiHandle,uint32_t,const WmsiWide *);
 WmsiStatus (*execute)(WmsiHandle,WmsiHandle);
 WmsiStatus (*close_view)(WmsiHandle);
 WmsiStatus (*close_handle)(WmsiHandle);
 WmsiStatus (*summary)(WmsiHandle,const WmsiWide *,uint32_t,WmsiHandle *);
 WmsiStatus (*summary_set)(WmsiHandle,uint32_t,uint32_t,int32_t,const void *,const WmsiWide *);
 WmsiStatus (*summary_persist)(WmsiHandle);
 WmsiStatus (*commit)(WmsiHandle);
 WmsiStatus (*fetch)(WmsiHandle,WmsiHandle *);
 WmsiStatus (*get_string)(WmsiHandle,uint32_t,WmsiWide *,uint32_t *);
 int32_t (*get_integer)(WmsiHandle,uint32_t);
 uint32_t (*get_data_size)(WmsiHandle,uint32_t);
 int (*is_null)(WmsiHandle,uint32_t);
 WmsiStatus (*read_stream)(WmsiHandle,uint32_t,char *,uint32_t *);
 WmsiStatus (*summary_get)(WmsiHandle,uint32_t,uint32_t *,int32_t *,void *,WmsiWide *,uint32_t *);
 /* Only localized route requires these exact callbacks; legacy v1 retains
  * existing ASCII authoring behavior with codepage==0. */
 WmsiStatus (*database_import)(WmsiHandle,const WmsiWide *,const WmsiWide *);
 WmsiStatus (*database_export)(WmsiHandle,const WmsiWide *,const WmsiWide *,const WmsiWide *);
 int (*validate_unicode)(uint32_t,const WmsiWide *,uint32_t);
 uint32_t codepage;
} WmsiApi;
typedef struct {uint8_t kind; WmsiSlice text; int32_t integer; const WmsiWide *stream;} WmsiValue;
static WmsiValue wmsi_text(WmsiSlice v){return(WmsiValue){WMSI_VALUE_TEXT,v,0,0};}
static WmsiValue wmsi_str(const char *s){return wmsi_text(wmsi_literal(s));}
static WmsiValue wmsi_int(int32_t n){return(WmsiValue){WMSI_VALUE_INT,{0,0},n,0};}
static WmsiValue wmsi_null(void){return(WmsiValue){WMSI_VALUE_NULL,{0,0},0,0};}
static WmsiValue wmsi_stream(const WmsiWide *p){return(WmsiValue){WMSI_VALUE_STREAM,{0,0},0,p};}
static int wmsi_wide_units(WmsiSlice s,WmsiWide out[256],uint32_t *units){
 uint32_t n=0,at=0;while(at<s.n){if(n>=255)return 0;uint32_t v=s.p[at++];
  if(v<128){if(!v)return 0;}
  else if(v>=194&&v<=223){if(s.n-at<1||s.p[at]<128||s.p[at]>191)return 0;v=(v-192)*64+s.p[at++]-128;}
  else if(v>=224&&v<=239){if(s.n-at<2||s.p[at]<128||s.p[at]>191||s.p[at+1]<128||s.p[at+1]>191)return 0;v=(v-224)*4096+(s.p[at]-128)*64+s.p[at+1]-128;at+=2;if(v<2048||(v>=55296&&v<=57343))return 0;}
  else return 0;out[n++]=(WmsiWide)v;
 }out[n]=0;*units=n;return 1;
}
static int wmsi_wide(WmsiSlice s,WmsiWide out[256]){uint32_t n;return wmsi_wide_units(s,out,&n);}
static int wmsi_text_wide(const WmsiApi *a,WmsiSlice s,WmsiWide out[256]){uint32_t n;if(!wmsi_wide_units(s,out,&n))return 0;return !a->codepage||(a->validate_unicode&&a->validate_unicode(a->codepage,out,n));}
static int wmsi_api_valid(const WmsiApi *a){return a&&a->open_database&&a->open_view&&a->create_record&&a->set_string&&a->set_integer&&a->set_stream&&a->execute&&a->close_view&&a->close_handle&&a->summary&&a->summary_set&&a->summary_persist&&a->commit&&a->fetch&&a->get_string&&a->get_integer&&a->get_data_size&&a->is_null&&a->read_stream&&a->summary_get;}
static int wmsi_close(const WmsiApi *a,WmsiHandle h){return !h||a->close_handle(h)==WMSI_OK;}
static int wmsi_exec(const WmsiApi *a,WmsiHandle db,const WmsiWide *sql,const WmsiValue *values,uint32_t count){
 WmsiHandle view=0,record=0;int ok=0;if(count>16||a->open_view(db,sql,&view)!=WMSI_OK||!view)goto cleanup;
 if(count){record=a->create_record(count);if(!record)goto cleanup;for(uint32_t i=0;i<count;i++){WmsiValue v=values[i];WmsiWide wide[256];WmsiStatus code=WMSI_OK;switch(v.kind){case WMSI_VALUE_NULL:break;case WMSI_VALUE_TEXT:if(!wmsi_text_wide(a,v.text,wide))goto cleanup;code=a->set_string(record,i+1,wide);break;case WMSI_VALUE_INT:code=a->set_integer(record,i+1,v.integer);break;case WMSI_VALUE_STREAM:if(!v.stream)goto cleanup;code=a->set_stream(record,i+1,v.stream);break;default:goto cleanup;}if(code!=WMSI_OK)goto cleanup;}}
 ok=a->execute(view,record)==WMSI_OK;
 cleanup: if(view&&a->close_view(view)!=WMSI_OK)ok=0;if(!wmsi_close(a,record))ok=0;if(!wmsi_close(a,view))ok=0;return ok;
}
#define WMSI_ROW(sql,...) do{const WmsiValue v[]={__VA_ARGS__};if(!wmsi_exec(a,db,(const WmsiWide *)L##sql,v,(uint32_t)(sizeof(v)/sizeof(v[0]))))goto failed;}while(0)
#define WMSI_DDL(sql) do{if(!wmsi_exec(a,db,(const WmsiWide *)L##sql,0,0))goto failed;}while(0)
static WmsiSlice wmsi_concat(uint8_t *out,uint32_t cap,WmsiSlice a,WmsiSlice b){if(a.n>cap||b.n>cap-a.n)return(WmsiSlice){0,0};for(uint32_t i=0;i<a.n;i++)out[i]=a.p[i];for(uint32_t i=0;i<b.n;i++)out[a.n+i]=b.p[i];return(WmsiSlice){out,a.n+b.n};}
static int wmsi_summary_text(const WmsiApi *a,WmsiHandle h,uint32_t id,WmsiSlice text){WmsiWide wide[256];return wmsi_text_wide(a,text,wide)&&a->summary_set(h,id,WMSI_VT_LPSTR,0,0,wide)==WMSI_OK;}
static int wmsi_summary_int(const WmsiApi *a,WmsiHandle h,uint32_t id,uint32_t vt,int32_t n){return a->summary_set(h,id,vt,n,0,0)==WMSI_OK;}
/* One shared typed table writer view. Exact v1 and v2 magic are checked
 * by separate parsers; no fallback, arbitrary row or SQL input. */
typedef struct {const char *id,*component,*marker,*directory,*marker_name;WmsiSlice guid,name;} WmsiDbShortcut;
typedef struct {const char *name,*condition;int32_t number;} WmsiDbAction;
static const WmsiDbAction wmsi_db_actions[]={
 {"FindRelatedProducts","NOT Installed",25},{"LaunchConditions",0,100},{"ValidateProductID",0,700},{"CostInitialize",0,800},{"FileCost",0,900},{"CostFinalize",0,1000},{"InstallValidate",0,1400},{"InstallInitialize",0,1500},{"RemoveExistingProducts","NOT Installed AND WANGOLD",1510},{"ProcessComponents",0,1600},{"UnpublishFeatures",0,1800},{"RemoveRegistryValues",0,2600},{"RemoveShortcuts",0,3200},{"RemoveFiles",0,3500},{"RemoveFolders",0,3600},{"CreateFolders",0,3700},{"InstallFiles",0,4000},{"CreateShortcuts",0,4500},{"WriteRegistryValues",0,5000},{"RegisterUser",0,6000},{"RegisterProduct",0,6100},{"PublishFeatures",0,6300},{"PublishProduct",0,6400},{"InstallFinalize",0,6600}
};
#define WMSI_DB_ACTION_COUNT ((uint32_t)(sizeof(wmsi_db_actions)/sizeof(wmsi_db_actions[0])))
static WmsiSlice wmsi_db_pair(uint8_t *buf,uint32_t cap,WmsiSlice short_name,WmsiSlice long_name){
 if(wmsi_eq(short_name,long_name))return short_name;
 if(short_name.n>=cap||long_name.n>cap-short_name.n-1)return(WmsiSlice){0,0};
 for(uint32_t i=0;i<short_name.n;i++)buf[i]=short_name.p[i];buf[short_name.n]='|';
 for(uint32_t i=0;i<long_name.n;i++)buf[short_name.n+1+i]=long_name.p[i];
 return(WmsiSlice){buf,short_name.n+1+long_name.n};
}
static uint32_t wmsi_db_menu(const WmsiLocalizedRequest *l){return !l||!!(l->flags&WMSI2_MENU);}
static uint32_t wmsi_db_desktop(const WmsiLocalizedRequest *l){return l&&!!(l->flags&WMSI2_DESKTOP);}
static WmsiSlice wmsi_db_language(const WmsiLocalizedRequest *l){return wmsi_literal(l&&l->language==2052?"2052":"1033");}
static WmsiSlice wmsi_db_template(const WmsiLocalizedRequest *l){return wmsi_literal(l&&l->language==2052?"x64;2052":"x64;1033");}
static int32_t wmsi_db_codepage(const WmsiLocalizedRequest *l){return l?(int32_t)l->codepage:1252;}
/* Only the two reviewed database string-pool encodings. Import uses exact
 * ASCII IDT; export readback admits CRLF/LF blank lines and no other data. */
static WmsiSlice wmsi_codepage_document(uint32_t cp){
 if(cp==936)return wmsi_literal("\r\n\r\n936\t_ForceCodepage\r\n");
 if(cp==1252)return wmsi_literal("\r\n\r\n1252\t_ForceCodepage\r\n");
 return(WmsiSlice){0,0};
}
static int wmsi_codepage_line_end(WmsiSlice text,uint32_t *at){
 if(*at<text.n&&text.p[*at]=='\r')(*at)++;
 if(*at>=text.n||text.p[*at]!='\n')return 0;(*at)++;return 1;
}
static int wmsi_codepage_export_valid(WmsiSlice text,uint32_t cp){
 if(!text.n||text.n>128)return 0;
 WmsiSlice expected=cp==936?wmsi_literal("936\t_ForceCodepage"):cp==1252?wmsi_literal("1252\t_ForceCodepage"):(WmsiSlice){0,0};
 uint32_t at=0;if(!expected.n||!wmsi_codepage_line_end(text,&at)||!wmsi_codepage_line_end(text,&at)||expected.n>text.n-at||!wmsi_eq((WmsiSlice){text.p+at,expected.n},expected))return 0;
 at+=expected.n;while(at<text.n)if(!wmsi_codepage_line_end(text,&at))return 0;return 1;
}

static WmsiSlice wmsi_db_folder(uint8_t buf[512],const WmsiRequest *r,const WmsiLocalizedRequest *l){return l?wmsi_db_pair(buf,512,r->folder,l->folder_long):r->folder;}
static WmsiSlice wmsi_db_file(uint8_t buf[512],const WmsiRequest *r,const WmsiLocalizedRequest *l,uint32_t i){return l?wmsi_db_pair(buf,512,r->files[i].name,l->long_names[i]):r->files[i].name;}
static WmsiDbShortcut wmsi_db_shortcut(uint8_t buf[512],const WmsiRequest *r,const WmsiLocalizedRequest *l,uint32_t i){
 if(!l)return(WmsiDbShortcut){"ProductShortcut","ShortcutComponent","ShortcutMarker","MENUDIR","shortcut",r->shortcut,wmsi_concat(buf,512,wmsi_literal("APP|"),r->name)};
 if(wmsi_db_menu(l)&&i==0)return(WmsiDbShortcut){"StartMenuShortcut","StartMenuComponent","StartMenuMarker","MENUDIR","shortcut_start_menu",l->menu.guid,wmsi_db_pair(buf,512,l->menu.short_name,l->menu.long_name)};
 return(WmsiDbShortcut){"DesktopShortcut","DesktopComponent","DesktopMarker","DesktopFolder","shortcut_desktop",l->desktop.guid,wmsi_db_pair(buf,512,l->desktop.short_name,l->desktop.long_name)};
}
static WmsiSlice wmsi_db_entry_component(uint8_t id[4],const WmsiRequest *r){uint32_t n=wmsi_file_id(r->entry_index,id);id[0]='C';return(WmsiSlice){id,n};}
static int wmsi_db_locale_valid(const WmsiApi *a,const WmsiLocalizedRequest *l,const WmsiWide *dir){return !l?(!a->codepage):(a->codepage==l->codepage&&a->database_import&&a->database_export&&a->validate_unicode&&dir);}
/* Creates only a data database, incomplete install sequence by design. All
 * optional/nullable fields absent rather than substituted arbitrary strings. */
static int wmsi_write_database_common(const WmsiApi *a,const WmsiRequest *r,const WmsiLocalizedRequest *l,const WmsiWide *db_path,const WmsiWide *cab_path,const WmsiWide *code_dir){
 if(!wmsi_api_valid(a)||!wmsi_db_locale_valid(a,l,code_dir)||!r||!r->count||r->count>WMSI_MAX_FILES||!db_path||!cab_path)return 0;WmsiHandle db=0,summary=0;int ok=0;
 if(a->open_database(db_path,(const WmsiWide *)(uintptr_t)3,&db)!=WMSI_OK||!db)goto failed;
 if(l&&a->database_import(db,code_dir,(const WmsiWide *)L"code-in.idt")!=WMSI_OK)goto failed;
 WMSI_DDL("CREATE TABLE `Property` (`Property` CHAR(72) NOT NULL, `Value` LONGCHAR NOT NULL LOCALIZABLE PRIMARY KEY `Property`)");
 WMSI_DDL("CREATE TABLE `Directory` (`Directory` CHAR(72) NOT NULL, `Directory_Parent` CHAR(72), `DefaultDir` CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY `Directory`)");
 WMSI_DDL("CREATE TABLE `Component` (`Component` CHAR(72) NOT NULL, `ComponentId` CHAR(38), `Directory_` CHAR(72) NOT NULL, `Attributes` SHORT NOT NULL, `Condition` CHAR(255), `KeyPath` CHAR(72) PRIMARY KEY `Component`)");
 WMSI_DDL("CREATE TABLE `File` (`File` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) NOT NULL LOCALIZABLE, `FileSize` LONG NOT NULL, `Version` CHAR(72), `Language` CHAR(20), `Attributes` SHORT, `Sequence` SHORT NOT NULL PRIMARY KEY `File`)");
 WMSI_DDL("CREATE TABLE `Registry` (`Registry` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL LOCALIZABLE, `Name` CHAR(255) LOCALIZABLE, `Value` LONGCHAR LOCALIZABLE, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Registry`)");
 WMSI_DDL("CREATE TABLE `Media` (`DiskId` SHORT NOT NULL, `LastSequence` SHORT NOT NULL, `DiskPrompt` CHAR(64) LOCALIZABLE, `Cabinet` CHAR(255), `VolumeLabel` CHAR(32), `Source` CHAR(72) PRIMARY KEY `DiskId`)");
 WMSI_DDL("CREATE TABLE `Upgrade` (`UpgradeCode` CHAR(38) NOT NULL, `VersionMin` CHAR(20), `VersionMax` CHAR(20), `Language` CHAR(255), `Attributes` SHORT NOT NULL, `Remove` CHAR(255), `ActionProperty` CHAR(72) NOT NULL PRIMARY KEY `UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`)");
 WMSI_DDL("CREATE TABLE `Feature` (`Feature` CHAR(38) NOT NULL, `Feature_Parent` CHAR(38), `Title` CHAR(64) LOCALIZABLE, `Description` CHAR(255) LOCALIZABLE, `Display` SHORT, `Level` SHORT NOT NULL, `Directory_` CHAR(72), `Attributes` SHORT NOT NULL PRIMARY KEY `Feature`)");
 WMSI_DDL("CREATE TABLE `FeatureComponents` (`Feature_` CHAR(38) NOT NULL, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Feature_`, `Component_`)");
 WMSI_DDL("CREATE TABLE `Shortcut` (`Shortcut` CHAR(72) NOT NULL, `Directory_` CHAR(72) NOT NULL, `Name` CHAR(128) NOT NULL LOCALIZABLE, `Component_` CHAR(72) NOT NULL, `Target` CHAR(72) NOT NULL, `Arguments` CHAR(255), `Description` CHAR(255) LOCALIZABLE, `Hotkey` SHORT, `Icon_` CHAR(72), `IconIndex` SHORT, `ShowCmd` SHORT, `WkDir` CHAR(72), `DisplayResourceDLL` CHAR(255), `DisplayResourceId` LONG, `DescriptionResourceDLL` CHAR(255), `DescriptionResourceId` LONG PRIMARY KEY `Shortcut`)");
 WMSI_DDL("CREATE TABLE `RemoveFile` (`FileKey` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) LOCALIZABLE, `DirProperty` CHAR(72) NOT NULL, `InstallMode` SHORT NOT NULL PRIMARY KEY `FileKey`)");
 WMSI_DDL("CREATE TABLE `LaunchCondition` (`Condition` CHAR(255) NOT NULL, `Description` CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY `Condition`)");
 if(l){
 WMSI_DDL("CREATE TABLE `CreateFolder` (`Directory_` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Directory_`, `Component_`)");
 WMSI_DDL("CREATE TABLE `InstallExecuteSequence` (`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT PRIMARY KEY `Action`)");
 }
 #define PROP(k,v) WMSI_ROW("INSERT INTO `Property` (`Property`,`Value`) VALUES (?,?)",wmsi_str(k),v)
 PROP("ProductCode",wmsi_text(r->product));PROP("UpgradeCode",wmsi_text(r->upgrade));PROP("ProductVersion",wmsi_text(r->version));PROP("ProductName",wmsi_text(r->name));PROP("Manufacturer",wmsi_text(r->manufacturer));PROP("ProductLanguage",wmsi_text(wmsi_db_language(l)));PROP("SecureCustomProperties",wmsi_str("WANGOLD;WANGNEWER"));if(l){PROP("REBOOT",wmsi_str("ReallySuppress"));}
 #undef PROP
 #define DIR(id,parent,name) WMSI_ROW("INSERT INTO `Directory` (`Directory`,`Directory_Parent`,`DefaultDir`) VALUES (?,?,?)",wmsi_str(id),parent,name)
 uint8_t folder_buf[512];WmsiSlice folder=wmsi_db_folder(folder_buf,r,l);if(!folder.n)goto failed;
 DIR("TARGETDIR",wmsi_null(),wmsi_str("SourceDir"));DIR("LocalAppDataFolder",wmsi_str("TARGETDIR"),wmsi_str("."));DIR("INSTALLDIR",wmsi_str("LocalAppDataFolder"),wmsi_text(folder));
 if(wmsi_db_menu(l)){DIR("ProgramMenuFolder",wmsi_str("TARGETDIR"),wmsi_str("."));DIR("MENUDIR",wmsi_str("ProgramMenuFolder"),wmsi_text(folder));}
 if(wmsi_db_desktop(l)){DIR("DesktopFolder",wmsi_str("TARGETDIR"),wmsi_str("."));}
 #undef DIR
 WMSI_ROW("INSERT INTO `Feature` (`Feature`,`Title`,`Level`,`Attributes`) VALUES (?,?,?,?)",wmsi_str("MainFeature"),wmsi_text(r->name),wmsi_int(1),wmsi_int(0));
 uint8_t key_buffer[128];WmsiSlice reg_key=wmsi_concat(key_buffer,sizeof(key_buffer),wmsi_literal("Software\\WangInstaller\\"),r->upgrade);if(!reg_key.n)goto failed;
 #define COMP(id,code,dir,key) WMSI_ROW("INSERT INTO `Component` (`Component`,`ComponentId`,`Directory_`,`Attributes`,`KeyPath`) VALUES (?,?,?,?,?)",id,code,wmsi_str(dir),wmsi_int(260),key)
 #define REG(id,name,comp) WMSI_ROW("INSERT INTO `Registry` (`Registry`,`Root`,`Key`,`Name`,`Value`,`Component_`) VALUES (?,?,?,?,?,?)",id,wmsi_int(1),wmsi_text(reg_key),name,wmsi_str("1"),comp)
 #define FC(id) WMSI_ROW("INSERT INTO `FeatureComponents` (`Feature_`,`Component_`) VALUES (?,?)",wmsi_str("MainFeature"),id)
 for(uint32_t i=0;i<r->count;i++){uint8_t file[4],component[4],registry[4],marker[32],upper[12];uint32_t idn=wmsi_file_id(i,file);for(uint32_t k=0;k<idn;k++){component[k]=file[k];registry[k]=file[k];}component[0]='C';registry[0]='R';WmsiSlice f={file,idn},c={component,idn},rg={registry,idn};for(uint32_t k=0;k<r->files[i].name.n;k++)upper[k]=wmsi_upper(r->files[i].name.p[k]);WmsiSlice mark=wmsi_concat(marker,sizeof(marker),wmsi_literal("file_"),(WmsiSlice){upper,r->files[i].name.n});if(!mark.n)goto failed;
  uint8_t file_pair[512];COMP(wmsi_text(c),wmsi_text(r->files[i].guid),"INSTALLDIR",wmsi_text(rg));
  WMSI_ROW("INSERT INTO `File` (`File`,`Component_`,`FileName`,`FileSize`,`Attributes`,`Sequence`) VALUES (?,?,?,?,?,?)",wmsi_text(f),wmsi_text(c),wmsi_text(wmsi_db_file(file_pair,r,l,i)),wmsi_int((int32_t)r->files[i].size),wmsi_int(16896),wmsi_int((int32_t)i+1));
  REG(wmsi_text(rg),wmsi_text(mark),wmsi_text(c));FC(wmsi_text(c));}
 uint32_t shortcuts=wmsi_db_menu(l)+wmsi_db_desktop(l);uint8_t short_buf[512];
 for(uint32_t i=0;i<shortcuts;i++){WmsiDbShortcut sc=wmsi_db_shortcut(short_buf,r,l,i);if(!sc.name.n)goto failed;COMP(wmsi_str(sc.component),wmsi_text(sc.guid),sc.directory,wmsi_str(sc.marker));REG(wmsi_str(sc.marker),wmsi_str(sc.marker_name),wmsi_str(sc.component));FC(wmsi_str(sc.component));}
 #undef COMP
 #undef REG
 #undef FC
 uint8_t entry_id[4],target[8];uint32_t entry_n=wmsi_file_id(r->entry_index,entry_id);target[0]='[';target[1]='#';for(uint32_t i=0;i<entry_n;i++)target[2+i]=entry_id[i];target[2+entry_n]=']';
 for(uint32_t i=0;i<shortcuts;i++){WmsiDbShortcut sc=wmsi_db_shortcut(short_buf,r,l,i);
 WMSI_ROW("INSERT INTO `Shortcut` (`Shortcut`,`Directory_`,`Name`,`Component_`,`Target`,`WkDir`) VALUES (?,?,?,?,?,?)",wmsi_str(sc.id),wmsi_str(sc.directory),wmsi_text(sc.name),wmsi_str(sc.component),wmsi_text(((WmsiSlice){target,entry_n+3})),wmsi_str("INSTALLDIR"));}
 if(wmsi_db_menu(l)){WMSI_ROW("INSERT INTO `RemoveFile` (`FileKey`,`Component_`,`DirProperty`,`InstallMode`) VALUES (?,?,?,?)",wmsi_str("RemoveMenuDirectory"),wmsi_str(l?"StartMenuComponent":"ShortcutComponent"),wmsi_str("MENUDIR"),wmsi_int(2));}
 WMSI_ROW("INSERT INTO `LaunchCondition` (`Condition`,`Description`) VALUES (?,?)",wmsi_str("Installed OR NOT WANGNEWER"),wmsi_str("Another same or newer product version is installed."));
 if(l){
 WMSI_ROW("INSERT INTO `LaunchCondition` (`Condition`,`Description`) VALUES (?,?)",wmsi_str("NOT SHORTFILENAMES"),wmsi_str("Long filename support is required."));
 WMSI_ROW("INSERT INTO `LaunchCondition` (`Condition`,`Description`) VALUES (?,?)",wmsi_str("NOT ALLUSERS"),wmsi_str("Only the current user context is supported."));
 WMSI_ROW("INSERT INTO `LaunchCondition` (`Condition`,`Description`) VALUES (?,?)",wmsi_str("NOT RollbackDisabled"),wmsi_str("Windows Installer rollback must be enabled."));
 uint8_t entry_component[4];WMSI_ROW("INSERT INTO `CreateFolder` (`Directory_`,`Component_`) VALUES (?,?)",wmsi_str("INSTALLDIR"),wmsi_text(wmsi_db_entry_component(entry_component,r)));
 if(wmsi_db_menu(l)){WMSI_ROW("INSERT INTO `CreateFolder` (`Directory_`,`Component_`) VALUES (?,?)",wmsi_str("MENUDIR"),wmsi_str("StartMenuComponent"));}
 for(uint32_t i=0;i<WMSI_DB_ACTION_COUNT;i++){const WmsiDbAction *sc=&wmsi_db_actions[i];WMSI_ROW("INSERT INTO `InstallExecuteSequence` (`Action`,`Condition`,`Sequence`) VALUES (?,?,?)",wmsi_str(sc->name),sc->condition?wmsi_str(sc->condition):wmsi_null(),wmsi_int(sc->number));}
 }
 WMSI_ROW("INSERT INTO `Media` (`DiskId`,`LastSequence`,`Cabinet`) VALUES (?,?,?)",wmsi_int(1),wmsi_int((int32_t)r->count),wmsi_str("#WangPayload.cab"));
 WMSI_ROW("INSERT INTO `Upgrade` (`UpgradeCode`,`VersionMin`,`VersionMax`,`Attributes`,`ActionProperty`) VALUES (?,?,?,?,?)",wmsi_text(r->upgrade),wmsi_null(),wmsi_text(r->version),wmsi_int(0),wmsi_str("WANGOLD"));
 WMSI_ROW("INSERT INTO `Upgrade` (`UpgradeCode`,`VersionMin`,`VersionMax`,`Attributes`,`ActionProperty`) VALUES (?,?,?,?,?)",wmsi_text(r->upgrade),wmsi_text(r->version),wmsi_null(),wmsi_int(258),wmsi_str("WANGNEWER"));
 WMSI_ROW("INSERT INTO `_Streams` (`Name`,`Data`) VALUES (?,?)",wmsi_str("WangPayload.cab"),wmsi_stream(cab_path));
 if(a->summary(db,0,20,&summary)!=WMSI_OK||!summary||!wmsi_summary_int(a,summary,1,WMSI_VT_I2,wmsi_db_codepage(l))||!wmsi_summary_text(a,summary,2,wmsi_literal("Installation Database"))||!wmsi_summary_text(a,summary,3,r->name)||!wmsi_summary_text(a,summary,4,r->manufacturer)||!wmsi_summary_text(a,summary,7,wmsi_db_template(l))||!wmsi_summary_text(a,summary,9,r->package)||!wmsi_summary_int(a,summary,14,WMSI_VT_I4,500)||!wmsi_summary_int(a,summary,15,WMSI_VT_I4,10)||!wmsi_summary_text(a,summary,18,wmsi_literal("Wang MSI authoring"))||!wmsi_summary_int(a,summary,19,WMSI_VT_I4,0)||a->summary_persist(summary)!=WMSI_OK)goto failed;
 {WmsiHandle old=summary;summary=0;if(!wmsi_close(a,old))goto failed;}if(a->commit(db)!=WMSI_OK)goto failed;ok=1;
 failed:if(!wmsi_close(a,summary))ok=0;if(!wmsi_close(a,db))ok=0;return ok;
}
static int wmsi_write_database(const WmsiApi *a,const WmsiRequest *r,const WmsiWide *db_path,const WmsiWide *cab_path){return wmsi_write_database_common(a,r,0,db_path,cab_path,0);}
static int wmsi_write_database2(const WmsiApi *a,const WmsiLocalizedRequest *r,const WmsiWide *db_path,const WmsiWide *cab_path,const WmsiWide *dir){if(!a||!r)return 0;WmsiApi localized=*a;localized.codepage=r->codepage;return wmsi_write_database_common(&localized,&r->common,r,db_path,cab_path,dir);}
#undef WMSI_ROW
#undef WMSI_DDL
/* Read back fixed selected fields and exact stream, reject extra rows in every
 * generated table. This validates authoring data only; no ICE/install. */
static int wmsi_string_eq(const WmsiApi *a,WmsiHandle record,uint32_t field,WmsiSlice expected){WmsiWide out[256],want[256];uint32_t n=256,units=0;if(!wmsi_wide_units(expected,want,&units)||a->get_string(record,field,out,&n)!=WMSI_OK||n!=units)return 0;for(uint32_t i=0;i<n;i++)if(out[i]!=want[i])return 0;return 1;}
static int wmsi_summary_string_eq(const WmsiApi *a,WmsiHandle summary,uint32_t field,WmsiSlice expected){WmsiWide out[256],want[256];uint32_t n=256,units=0,vt=0;int32_t integer=0;if(!wmsi_wide_units(expected,want,&units)||a->summary_get(summary,field,&vt,&integer,0,out,&n)!=WMSI_OK||n!=units||vt!=WMSI_VT_LPSTR)return 0;for(uint32_t i=0;i<n;i++)if(out[i]!=want[i])return 0;return 1;}
static int wmsi_summary_number_eq(const WmsiApi *a,WmsiHandle summary,uint32_t field,uint32_t want_type,int32_t expected){uint32_t n=0,vt=0;int32_t integer=0;return a->summary_get(summary,field,&vt,&integer,0,0,&n)==WMSI_OK&&vt==want_type&&integer==expected;}
static int wmsi_select_one(const WmsiApi *a,WmsiHandle db,const WmsiWide *sql,WmsiSlice key,WmsiSlice expected){WmsiHandle v=0,bind=0,result=0,extra=0;int ok=0;WmsiWide wide[256];if(!wmsi_wide(key,wide)||a->open_view(db,sql,&v)!=WMSI_OK||!v)goto done;bind=a->create_record(1);if(!bind||a->set_string(bind,1,wide)!=WMSI_OK||a->execute(v,bind)!=WMSI_OK||a->fetch(v,&result)!=WMSI_OK||!result||!wmsi_string_eq(a,result,1,expected))goto done;ok=a->fetch(v,&extra)==WMSI_NO_MORE_ITEMS&&!extra;done:if(v&&a->close_view(v)!=WMSI_OK)ok=0;if(!wmsi_close(a,extra))ok=0;if(!wmsi_close(a,result))ok=0;if(!wmsi_close(a,bind))ok=0;if(!wmsi_close(a,v))ok=0;return ok;}
static int wmsi_count(const WmsiApi *a,WmsiHandle db,const WmsiWide *sql,uint32_t count){WmsiHandle v=0,row=0;int ok=0;if(a->open_view(db,sql,&v)!=WMSI_OK||!v||a->execute(v,0)!=WMSI_OK)goto done;for(uint32_t i=0;i<count;i++){if(a->fetch(v,&row)!=WMSI_OK||!row)goto done;WmsiHandle old=row;row=0;if(!wmsi_close(a,old))goto done;}ok=a->fetch(v,&row)==WMSI_NO_MORE_ITEMS&&!row;done:if(v&&a->close_view(v)!=WMSI_OK)ok=0;if(!wmsi_close(a,row))ok=0;if(!wmsi_close(a,v))ok=0;return ok;}
static int wmsi_file_rows(const WmsiApi *a,WmsiHandle db,const WmsiRequest *r,const WmsiLocalizedRequest *l){WmsiHandle v=0,row=0;int ok=0;if(a->open_view(db,(const WmsiWide *)L"SELECT `File`,`Component_`,`FileName`,`FileSize`,`Attributes`,`Sequence`,`Version`,`Language` FROM `File` ORDER BY `Sequence`",&v)!=WMSI_OK||!v||a->execute(v,0)!=WMSI_OK)goto done;for(uint32_t i=0;i<r->count;i++){uint8_t f[4],c[4],pair[512];uint32_t n=wmsi_file_id(i,f);for(uint32_t j=0;j<n;j++)c[j]=f[j];c[0]='C';if(a->fetch(v,&row)!=WMSI_OK||!row||!wmsi_string_eq(a,row,1,(WmsiSlice){f,n})||!wmsi_string_eq(a,row,2,(WmsiSlice){c,n})||!wmsi_string_eq(a,row,3,wmsi_db_file(pair,r,l,i))||a->get_integer(row,4)!=(int32_t)r->files[i].size||a->get_integer(row,5)!=16896||a->get_integer(row,6)!=(int32_t)i+1||!a->is_null(row,7)||!a->is_null(row,8))goto done;WmsiHandle old=row;row=0;if(!wmsi_close(a,old))goto done;}ok=a->fetch(v,&row)==WMSI_NO_MORE_ITEMS&&!row;done:if(v&&a->close_view(v)!=WMSI_OK)ok=0;if(!wmsi_close(a,row))ok=0;if(!wmsi_close(a,v))ok=0;return ok;}
static int wmsi_stream_eq(const WmsiApi *a,WmsiHandle db,WmsiSlice cabinet){WmsiHandle view=0,record=0,extra=0;int ok=0;if(a->open_view(db,(const WmsiWide *)L"SELECT `Data` FROM `_Streams` WHERE `Name`='WangPayload.cab'",&view)!=WMSI_OK||!view||a->execute(view,0)!=WMSI_OK||a->fetch(view,&record)!=WMSI_OK||!record||a->get_data_size(record,1)!=cabinet.n)goto done;uint8_t buf[4096];uint32_t at=0;while(at<cabinet.n){uint32_t chunk=cabinet.n-at;if(chunk>sizeof(buf))chunk=sizeof(buf);uint32_t actual=chunk;if(a->read_stream(record,1,(char *)buf,&actual)!=WMSI_OK||actual!=chunk)goto done;for(uint32_t i=0;i<actual;i++)if(buf[i]!=cabinet.p[at+i])goto done;at+=actual;}uint32_t remaining=1;if(a->read_stream(record,1,(char *)buf,&remaining)!=WMSI_OK||remaining!=0)goto done;ok=a->fetch(view,&extra)==WMSI_NO_MORE_ITEMS&&!extra;done:if(view&&a->close_view(view)!=WMSI_OK)ok=0;if(!wmsi_close(a,extra))ok=0;if(!wmsi_close(a,record))ok=0;if(!wmsi_close(a,view))ok=0;return ok;}
static int wmsi_select_row(const WmsiApi *a,WmsiHandle db,const WmsiWide *sql,WmsiValue key,const WmsiValue *expected,uint32_t count){WmsiHandle view=0,bind=0,row=0,extra=0;int ok=0;WmsiWide wide[256];if(!count||count>16||a->open_view(db,sql,&view)!=WMSI_OK||!view)goto done;bind=a->create_record(1);if(!bind)goto done;if(key.kind==WMSI_VALUE_TEXT){if(!wmsi_wide(key.text,wide)||a->set_string(bind,1,wide)!=WMSI_OK)goto done;}else if(key.kind==WMSI_VALUE_INT){if(a->set_integer(bind,1,key.integer)!=WMSI_OK)goto done;}else goto done;if(a->execute(view,bind)!=WMSI_OK||a->fetch(view,&row)!=WMSI_OK||!row)goto done;for(uint32_t i=0;i<count;i++){WmsiValue v=expected[i];if(v.kind==WMSI_VALUE_NULL){if(!a->is_null(row,i+1))goto done;}else if(v.kind==WMSI_VALUE_TEXT){if(a->is_null(row,i+1)||!wmsi_string_eq(a,row,i+1,v.text))goto done;}else if(v.kind==WMSI_VALUE_INT){if(a->is_null(row,i+1)||a->get_integer(row,i+1)!=v.integer)goto done;}else goto done;}ok=a->fetch(view,&extra)==WMSI_NO_MORE_ITEMS&&!extra;done:if(view&&a->close_view(view)!=WMSI_OK)ok=0;if(!wmsi_close(a,extra))ok=0;if(!wmsi_close(a,row))ok=0;if(!wmsi_close(a,bind))ok=0;if(!wmsi_close(a,view))ok=0;return ok;}
static int wmsi_verify_database_common(const WmsiApi *a,const WmsiRequest *r,const WmsiLocalizedRequest *l,const WmsiWide *db_path,const WmsiWide *code_dir){WmsiHandle db=0,summary=0;int ok=0;uint32_t shortcuts=wmsi_db_menu(l)+wmsi_db_desktop(l);if(!wmsi_api_valid(a)||!wmsi_db_locale_valid(a,l,code_dir)||!r||!db_path||a->open_database(db_path,0,&db)!=WMSI_OK||!db)goto done;
 #define VROW(sql,key,...) do{const WmsiValue expected[]={__VA_ARGS__};if(!wmsi_select_row(a,db,(const WmsiWide *)L##sql,key,expected,(uint32_t)(sizeof(expected)/sizeof(expected[0]))))goto done;}while(0)
 #define PROP_GET(k,v) VROW("SELECT `Value` FROM `Property` WHERE `Property`=?",wmsi_str(k),wmsi_text(v))
 PROP_GET("ProductCode",r->product);PROP_GET("UpgradeCode",r->upgrade);PROP_GET("ProductVersion",r->version);PROP_GET("ProductName",r->name);PROP_GET("Manufacturer",r->manufacturer);PROP_GET("ProductLanguage",wmsi_db_language(l));PROP_GET("SecureCustomProperties",wmsi_literal("WANGOLD;WANGNEWER"));if(l){PROP_GET("REBOOT",wmsi_literal("ReallySuppress"));}
 #undef PROP_GET
 #define COUNT(sql,n) if(!wmsi_count(a,db,(const WmsiWide *)L##sql,n))goto done
 COUNT("SELECT `Property` FROM `Property`",7+!!l);COUNT("SELECT `Property` FROM `Property` WHERE `Property`='ALLUSERS'",0);
 COUNT("SELECT `Directory` FROM `Directory`",3+2*wmsi_db_menu(l)+wmsi_db_desktop(l));
 COUNT("SELECT `Component` FROM `Component`",r->count+shortcuts);COUNT("SELECT `Registry` FROM `Registry`",r->count+shortcuts);COUNT("SELECT `Feature` FROM `Feature`",1);COUNT("SELECT `Feature_` FROM `FeatureComponents`",r->count+shortcuts);COUNT("SELECT `Shortcut` FROM `Shortcut`",shortcuts);COUNT("SELECT `FileKey` FROM `RemoveFile`",wmsi_db_menu(l));COUNT("SELECT `Condition` FROM `LaunchCondition`",l?4:1);COUNT("SELECT `DiskId` FROM `Media`",1);COUNT("SELECT `UpgradeCode` FROM `Upgrade`",2);COUNT("SELECT `Name` FROM `_Tables` WHERE `Name`='CustomAction'",0);COUNT("SELECT `Name` FROM `_Tables` WHERE `Name`='InstallExecuteSequence'",!!l);COUNT("SELECT `Name` FROM `_Tables` WHERE `Name`='InstallUISequence'",0);
 if(l){COUNT("SELECT `Directory_` FROM `CreateFolder`",1+wmsi_db_menu(l));COUNT("SELECT `Action` FROM `InstallExecuteSequence`",WMSI_DB_ACTION_COUNT);}
 #undef COUNT
 #define DROW(id,parent,name) VROW("SELECT `Directory_Parent`,`DefaultDir` FROM `Directory` WHERE `Directory`=?",wmsi_str(id),parent,name)
 uint8_t folder_buf[512];WmsiSlice folder=wmsi_db_folder(folder_buf,r,l);if(!folder.n)goto done;
 DROW("TARGETDIR",wmsi_null(),wmsi_str("SourceDir"));DROW("LocalAppDataFolder",wmsi_str("TARGETDIR"),wmsi_str("."));DROW("INSTALLDIR",wmsi_str("LocalAppDataFolder"),wmsi_text(folder));
 if(wmsi_db_menu(l)){DROW("ProgramMenuFolder",wmsi_str("TARGETDIR"),wmsi_str("."));DROW("MENUDIR",wmsi_str("ProgramMenuFolder"),wmsi_text(folder));}
 if(wmsi_db_desktop(l)){DROW("DesktopFolder",wmsi_str("TARGETDIR"),wmsi_str("."));}
 #undef DROW
 VROW("SELECT `Feature_Parent`,`Title`,`Description`,`Display`,`Level`,`Directory_`,`Attributes` FROM `Feature` WHERE `Feature`=?",wmsi_str("MainFeature"),wmsi_null(),wmsi_text(r->name),wmsi_null(),wmsi_null(),wmsi_int(1),wmsi_null(),wmsi_int(0));
 uint8_t key_buffer[128];WmsiSlice reg_key=wmsi_concat(key_buffer,sizeof(key_buffer),wmsi_literal("Software\\WangInstaller\\"),r->upgrade);if(!reg_key.n)goto done;
 #define CROW(id,code,dir,key) VROW("SELECT `ComponentId`,`Directory_`,`Attributes`,`Condition`,`KeyPath` FROM `Component` WHERE `Component`=?",id,code,wmsi_str(dir),wmsi_int(260),wmsi_null(),key)
 #define RROW(id,name,comp) VROW("SELECT `Root`,`Key`,`Name`,`Value`,`Component_` FROM `Registry` WHERE `Registry`=?",id,wmsi_int(1),wmsi_text(reg_key),name,wmsi_str("1"),comp)
 #define FROW(id) VROW("SELECT `Feature_` FROM `FeatureComponents` WHERE `Component_`=?",id,wmsi_str("MainFeature"))
 for(uint32_t i=0;i<r->count;i++){uint8_t f[4],c[4],reg[4],upper[12],marker[32];uint32_t n=wmsi_file_id(i,f);for(uint32_t j=0;j<n;j++){c[j]=f[j];reg[j]=f[j];}c[0]='C';reg[0]='R';for(uint32_t j=0;j<r->files[i].name.n;j++)upper[j]=wmsi_upper(r->files[i].name.p[j]);WmsiSlice cid={c,n},rid={reg,n},mark=wmsi_concat(marker,sizeof(marker),wmsi_literal("file_"),(WmsiSlice){upper,r->files[i].name.n});if(!mark.n)goto done;CROW(wmsi_text(cid),wmsi_text(r->files[i].guid),"INSTALLDIR",wmsi_text(rid));RROW(wmsi_text(rid),wmsi_text(mark),wmsi_text(cid));FROW(wmsi_text(cid));}
 uint8_t short_buf[512];for(uint32_t i=0;i<shortcuts;i++){WmsiDbShortcut sc=wmsi_db_shortcut(short_buf,r,l,i);if(!sc.name.n)goto done;CROW(wmsi_str(sc.component),wmsi_text(sc.guid),sc.directory,wmsi_str(sc.marker));RROW(wmsi_str(sc.marker),wmsi_str(sc.marker_name),wmsi_str(sc.component));FROW(wmsi_str(sc.component));}
 #undef CROW
 #undef RROW
 #undef FROW
 uint8_t eid[4],target[8];uint32_t en=wmsi_file_id(r->entry_index,eid);target[0]='[';target[1]='#';for(uint32_t i=0;i<en;i++)target[2+i]=eid[i];target[2+en]=']';
 for(uint32_t i=0;i<shortcuts;i++){WmsiDbShortcut sc=wmsi_db_shortcut(short_buf,r,l,i);
 VROW("SELECT `Directory_`,`Name`,`Component_`,`Target`,`WkDir`,`Arguments`,`Description`,`Hotkey`,`Icon_`,`IconIndex`,`ShowCmd`,`DisplayResourceDLL`,`DisplayResourceId`,`DescriptionResourceDLL`,`DescriptionResourceId` FROM `Shortcut` WHERE `Shortcut`=?",wmsi_str(sc.id),wmsi_str(sc.directory),wmsi_text(sc.name),wmsi_str(sc.component),wmsi_text(((WmsiSlice){target,en+3})),wmsi_str("INSTALLDIR"),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null(),wmsi_null());}
 if(wmsi_db_menu(l)){VROW("SELECT `Component_`,`FileName`,`DirProperty`,`InstallMode` FROM `RemoveFile` WHERE `FileKey`=?",wmsi_str("RemoveMenuDirectory"),wmsi_str(l?"StartMenuComponent":"ShortcutComponent"),wmsi_null(),wmsi_str("MENUDIR"),wmsi_int(2));}
 VROW("SELECT `Description` FROM `LaunchCondition` WHERE `Condition`=?",wmsi_str("Installed OR NOT WANGNEWER"),wmsi_str("Another same or newer product version is installed."));
 if(l){
 VROW("SELECT `Description` FROM `LaunchCondition` WHERE `Condition`=?",wmsi_str("NOT SHORTFILENAMES"),wmsi_str("Long filename support is required."));
 VROW("SELECT `Description` FROM `LaunchCondition` WHERE `Condition`=?",wmsi_str("NOT ALLUSERS"),wmsi_str("Only the current user context is supported."));
 VROW("SELECT `Description` FROM `LaunchCondition` WHERE `Condition`=?",wmsi_str("NOT RollbackDisabled"),wmsi_str("Windows Installer rollback must be enabled."));
 uint8_t entry_component[4];VROW("SELECT `Component_` FROM `CreateFolder` WHERE `Directory_`=?",wmsi_str("INSTALLDIR"),wmsi_text(wmsi_db_entry_component(entry_component,r)));
 if(wmsi_db_menu(l)){VROW("SELECT `Component_` FROM `CreateFolder` WHERE `Directory_`=?",wmsi_str("MENUDIR"),wmsi_str("StartMenuComponent"));}
 for(uint32_t i=0;i<WMSI_DB_ACTION_COUNT;i++){const WmsiDbAction *sc=&wmsi_db_actions[i];VROW("SELECT `Condition`,`Sequence` FROM `InstallExecuteSequence` WHERE `Action`=?",wmsi_str(sc->name),sc->condition?wmsi_str(sc->condition):wmsi_null(),wmsi_int(sc->number));}
 }
 VROW("SELECT `LastSequence`,`DiskPrompt`,`Cabinet`,`VolumeLabel`,`Source` FROM `Media` WHERE `DiskId`=?",wmsi_int(1),wmsi_int((int32_t)r->count),wmsi_null(),wmsi_str("#WangPayload.cab"),wmsi_null(),wmsi_null());
 VROW("SELECT `UpgradeCode`,`VersionMin`,`VersionMax`,`Language`,`Attributes`,`Remove` FROM `Upgrade` WHERE `ActionProperty`=?",wmsi_str("WANGOLD"),wmsi_text(r->upgrade),wmsi_null(),wmsi_text(r->version),wmsi_null(),wmsi_int(0),wmsi_null());
 VROW("SELECT `UpgradeCode`,`VersionMin`,`VersionMax`,`Language`,`Attributes`,`Remove` FROM `Upgrade` WHERE `ActionProperty`=?",wmsi_str("WANGNEWER"),wmsi_text(r->upgrade),wmsi_text(r->version),wmsi_null(),wmsi_null(),wmsi_int(258),wmsi_null());
 #undef VROW
 if(!wmsi_file_rows(a,db,r,l)||!wmsi_stream_eq(a,db,r->cabinet)||a->summary(db,0,0,&summary)!=WMSI_OK||!summary||!wmsi_summary_string_eq(a,summary,9,r->package)||!wmsi_summary_string_eq(a,summary,7,wmsi_db_template(l))||!wmsi_summary_string_eq(a,summary,3,r->name)||!wmsi_summary_string_eq(a,summary,4,r->manufacturer)||!wmsi_summary_number_eq(a,summary,14,WMSI_VT_I4,500)||!wmsi_summary_number_eq(a,summary,15,WMSI_VT_I4,10)|| (l&&!wmsi_summary_number_eq(a,summary,1,WMSI_VT_I2,wmsi_db_codepage(l))))goto done;
 if(l&&a->database_export(db,(const WmsiWide *)L"_ForceCodepage",code_dir,(const WmsiWide *)L"code-out.idt")!=WMSI_OK)goto done;ok=1;
 done:if(!wmsi_close(a,summary))ok=0;if(!wmsi_close(a,db))ok=0;return ok;}
static int wmsi_verify_database(const WmsiApi *a,const WmsiRequest *r,const WmsiWide *db_path){return wmsi_verify_database_common(a,r,0,db_path,0);}
static int wmsi_verify_database2(const WmsiApi *a,const WmsiLocalizedRequest *r,const WmsiWide *db_path,const WmsiWide *dir){if(!a||!r)return 0;WmsiApi localized=*a;localized.codepage=r->codepage;return wmsi_verify_database_common(&localized,&r->common,r,db_path,dir);}
#endif
#endif
