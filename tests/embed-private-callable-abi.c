/* Independent C11 v2 host: exact private source and WBC class projections,
 * historical handles, and private callable preflight. No runtime internals. */
#include "wang_embed.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"embed private line %d: %s\n",__LINE__,#expr); return 0; } } while(0)
#define BYTES(s) (s),(sizeof(s)-1u)
static WangValue integer(int64_t n){WangValue v={0};v.kind=WANG_KIND_INT;v.i=n;return v;}
static int text(WangValue v,const char *name){return v.kind==WANG_KIND_STR&&v.s&&v.s_len==strlen(name)&&memcmp(v.s,name,v.s_len)==0;}
static const char source[]=
    "class Child {value:int32;}"
    "class Vault {private secret:int32; private hidden:Child; visible:int32; child:Child;}"
    "pub fn Make()->Vault {return new Vault {secret:41,hidden:new Child{value:19},visible:7,child:new Child{value:23}};}"
    "var calls:int32=0;"
    "fn factory(value:int64)->owned closure()->int64 {calls+=1; const op:owned closure()->int64=()=>value+7;return op;}"
    "fn consume(op:owned closure()->int64)->int64 {calls+=1; return op();}"
    "fn scopedconsume(op:closure()->int64)->int64 {calls+=1; return op();}"
    "fn identity(value:int64)->int64 {return value;}"
    "fn namedfactory()->fn(int64)->int64 {calls+=1;return identity;}"
    "pub fn Probe()->int64 {const op:owned closure()->int64=factory(10);return op();}"
    "pub fn Seen()->int32 {return calls;}";
static const char replacement[]=
    "class Vault {secret:int32;visible:int32;}"
    "pub fn Make()->Vault {return new Vault {secret:51,visible:13};}";

static int private_projection(WangEngine *e,wang_value_handle_t h,int64_t expected){
    WangValue out=integer(-777),key=integer(-777),item=integer(-777);
    wang_value_handle_t child=777;
    size_t len=777,cursor=0;
    CHECK(wang_embed_value_get_key(e,h,BYTES("secret"),&out)==WANG_ERR_INVALID);
    CHECK(out.kind==WANG_KIND_INT&&out.i==-777);
    CHECK(wang_embed_value_get_key(e,h,BYTES("hidden"),&out)==WANG_ERR_INVALID);
    CHECK(wang_embed_value_retain_key(e,h,BYTES("hidden"),&child)==WANG_ERR_INVALID&&child==777);
    WangValue wrong=integer(99);
    CHECK(wang_embed_value_set_key(e,h,BYTES("secret"),&wrong)==WANG_ERR_INVALID);
    CHECK(wang_embed_value_len(e,h,&len)==WANG_OK&&len==2);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&cursor==1&&text(key,"visible")&&item.i==expected);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&cursor==2&&text(key,"child")&&item.kind==WANG_KIND_OBJ);
    key=integer(-777);item=integer(-777);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_ERR_INVALID&&cursor==2&&key.i==-777&&item.i==-777);
    CHECK(wang_embed_value_get_key(e,h,BYTES("visible"),&out)==WANG_OK&&out.i==expected);
    CHECK(wang_embed_value_retain_key(e,h,BYTES("child"),&child)==WANG_OK&&child!=0&&child!=777);
    CHECK(wang_embed_value_get_key(e,child,BYTES("value"),&out)==WANG_OK&&out.i==23);
    CHECK(wang_embed_value_release(e,child)==WANG_OK);
    return 1;
}
static int source_probe(WangEngine *e){
    WangValue out=integer(-777),arg=integer(10);
    CHECK(wang_embed_eval(e,BYTES(source),NULL)==WANG_OK);
    CHECK(wang_embed_call(e,NULL,0,BYTES("factory"),&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-777);
    CHECK(wang_embed_call(e,NULL,0,BYTES("consume"),&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-777);
    CHECK(wang_embed_call(e,NULL,0,BYTES("scopedconsume"),&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-777);
    CHECK(wang_embed_call(e,NULL,0,BYTES("namedfactory"),NULL,0,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-777);
    CHECK(wang_embed_call(e,NULL,0,BYTES("Seen"),NULL,0,&out)==WANG_OK&&out.i==0);
    CHECK(wang_embed_call(e,NULL,0,BYTES("Probe"),NULL,0,&out)==WANG_OK&&out.i==17);
    CHECK(wang_embed_call(e,NULL,0,BYTES("Seen"),NULL,0,&out)==WANG_OK&&out.i==1);
    CHECK(wang_embed_call(e,NULL,0,BYTES("Make"),NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_OBJ);
    const wang_value_handle_t old=wang_embed_result_handle(e);CHECK(old);
    CHECK(private_projection(e,old,7));
    WangValue nine=integer(9);
    CHECK(wang_embed_value_set_key(e,old,BYTES("visible"),&nine)==WANG_OK);
    CHECK(private_projection(e,old,9));
    CHECK(wang_embed_eval(e,BYTES(replacement),NULL)==WANG_OK);
    CHECK(private_projection(e,old,9));
    CHECK(wang_embed_call(e,NULL,0,BYTES("Make"),NULL,0,&out)==WANG_OK);
    const wang_value_handle_t fresh=wang_embed_result_handle(e);CHECK(fresh&&fresh!=old);
    CHECK(wang_embed_value_get_key(e,fresh,BYTES("secret"),&out)==WANG_OK&&out.i==51);
    CHECK(wang_embed_value_release(e,fresh)==WANG_OK);
    CHECK(wang_embed_value_release(e,old)==WANG_OK);
    return 1;
}
static int wbc_probe(WangEngine *e,const char *path){
    FILE *file=fopen(path,"rb");CHECK(file);
    if(fseek(file,0,SEEK_END)!=0){fclose(file);return 0;}
    long size=ftell(file);
    if(size<=0||size>16*1024*1024||fseek(file,0,SEEK_SET)!=0){fclose(file);return 0;}
    uint8_t *bytes=malloc((size_t)size);
    if(!bytes){fclose(file);return 0;}
    const size_t read=fread(bytes,1,(size_t)size,file);fclose(file);
    int status=read==(size_t)size?wang_embed_load_bytecode(e,bytes,read):WANG_ERR_INVALID;
    free(bytes);CHECK(status==WANG_OK);
    WangValue out=integer(-777);
    CHECK(wang_embed_call(e,NULL,0,BYTES("MakeWest"),NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_OBJ);
    const wang_value_handle_t west=wang_embed_result_handle(e);CHECK(west);
    CHECK(private_projection(e,west,7));
    CHECK(wang_embed_call(e,NULL,0,BYTES("MakeEast"),NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_OBJ);
    const wang_value_handle_t east=wang_embed_result_handle(e);CHECK(east&&east!=west);
    CHECK(wang_embed_value_get_key(e,east,BYTES("secret"),&out)==WANG_OK&&out.i==51);
    CHECK(private_projection(e,west,7));
    WangValue public_value=integer(73);
    CHECK(wang_embed_value_set_key(e,east,BYTES("secret"),&public_value)==WANG_OK);
    CHECK(wang_embed_value_get_key(e,east,BYTES("secret"),&out)==WANG_OK&&out.i==73);
    CHECK(wang_embed_value_set_key(e,west,BYTES("visible"),&public_value)==WANG_OK);
    CHECK(private_projection(e,west,73));
    CHECK(wang_embed_value_release(e,east)==WANG_OK);
    CHECK(wang_embed_value_release(e,west)==WANG_OK);
    return 1;
}
int main(int argc,char **argv){
    WangEngine *e=NULL;WangConfig cfg={0};
    if(argc!=2||wang_embed_abi_version()!=2||wang_embed_init(&cfg,&e)!=WANG_OK||!e)return 1;
    int ok=source_probe(e);wang_embed_shutdown(e);e=NULL;
    if(ok&&wang_embed_init(&cfg,&e)==WANG_OK&&e){ok=wbc_probe(e,argv[1]);wang_embed_shutdown(e);}else ok=0;
    if(!ok)return 1;
    puts("embed private source/historical + exact WBC same-name + callable preflight passed");
    return 0;
}
