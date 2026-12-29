/* Independent C11 checked WBC direct exports and scalar field projection. */
#include "wang_embed.h"
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define CHECK(x) do {if(!(x)){fprintf(stderr,"checked WBC line %d: %s\n",__LINE__,#x);return 0;}}while(0)
#define B(s) (s),(sizeof(s)-1u)
static WangValue sint(int64_t n){WangValue v={0};v.kind=WANG_KIND_INT;v.i=n;return v;}
static WangValue uintv(uint64_t n){WangValue v={0};v.kind=WANG_KIND_UINT;v.u=n;return v;}
static WangValue token(wang_value_handle_t h){WangValue v={0};v.kind=WANG_KIND_HANDLE;v.u=h;return v;}
static int text(WangValue v,const char *s,size_t n){return v.kind==WANG_KIND_STR&&v.s&&v.s_len==n&&memcmp(v.s,s,n)==0;}
static int invoke(WangEngine *e,const char *f,const WangValue *args,size_t count,WangValue *out){
    return wang_embed_call(e,NULL,0,f,strlen(f),args,count,out);
}
static int64_t calls(WangEngine *e){
    WangValue out={0};
    return invoke(e,"Calls",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_INT?out.i:-99999;
}
static int load(WangEngine *e,const char *path){
#if defined(_WIN32)
    FILE *file=NULL;CHECK(fopen_s(&file,path,"rb")==0&&file);
#else
    FILE *file=fopen(path,"rb");CHECK(file);
#endif
    if(fseek(file,0,SEEK_END)!=0){fclose(file);return 0;}
    long n=ftell(file);
    if(n<=0||n>16*1024*1024||fseek(file,0,SEEK_SET)!=0){fclose(file);return 0;}
    uint8_t *data=malloc((size_t)n);
    if(!data){fclose(file);return 0;}
    const size_t read=fread(data,1,(size_t)n,file);fclose(file);
    int status=read==(size_t)n?wang_embed_load_bytecode(e,data,read):WANG_ERR_INVALID;
    free(data);CHECK(status==WANG_OK);return 1;
}
static int field_projection(WangEngine *e){
    WangValue out={0},key={0},item={0};
    CHECK(invoke(e,"MakeFlags",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_OBJ);
    const wang_value_handle_t h=wang_embed_result_handle(e);CHECK(h);
    CHECK(wang_embed_value_get_key(e,h,B("active"),&out)==WANG_OK&&out.kind==WANG_KIND_BOOL&&out.i==1);
    CHECK(wang_embed_value_get_key(e,h,B("counter"),&out)==WANG_OK&&out.kind==WANG_KIND_UINT&&out.u==UINT32_MAX);
    CHECK(wang_embed_value_get_key(e,h,B("wide"),&out)==WANG_OK&&out.kind==WANG_KIND_UINT&&out.u==UINT64_MAX);
    CHECK(wang_embed_value_get_key(e,h,B("tiny"),&out)==WANG_OK&&out.kind==WANG_KIND_INT&&out.i==-7);
    CHECK(wang_embed_value_get_key(e,h,B("floating"),&out)==WANG_OK&&out.kind==WANG_KIND_FLOAT&&out.f==1.25);
    size_t cursor=0;
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"active",6)&&item.kind==WANG_KIND_BOOL&&item.i==1);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"counter",7)&&item.kind==WANG_KIND_UINT&&item.u==UINT32_MAX);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"wide",4)&&item.kind==WANG_KIND_UINT&&item.u==UINT64_MAX);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"tiny",4)&&item.kind==WANG_KIND_INT&&item.i==-7);
    CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"floating",8)&&item.kind==WANG_KIND_FLOAT&&item.f==1.25);
    CHECK(cursor==5);
    CHECK(wang_embed_value_release(e,h)==WANG_OK);
    return 1;
}
static int scalar_calls(WangEngine *e){
    WangValue out=sint(-999),arg=sint(13); const int64_t start=calls(e);
    CHECK(start>=0&&invoke(e,"Narrow",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_INT&&out.i==13);
    arg=sint(-128);CHECK(invoke(e,"Signed8",&arg,1,&out)==WANG_OK&&out.i==-128);
    const int64_t prior=calls(e);CHECK(prior==start+2);
    out=sint(-999);arg=sint(128);
    CHECK(invoke(e,"Signed8",&arg,1,&out)==WANG_ERR_INVALID&&out.i==-999);
    arg=uintv(13);CHECK(invoke(e,"Narrow",&arg,1,&out)==WANG_ERR_INVALID&&out.i==-999);
    CHECK(invoke(e,"Narrow",NULL,0,&out)==WANG_ERR_INVALID&&out.i==-999);
    CHECK(calls(e)==prior);
    arg=uintv(UINT32_MAX);CHECK(invoke(e,"Unsigned32",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_UINT&&out.u==UINT32_MAX);
    arg=uintv(UINT64_MAX);CHECK(invoke(e,"Unsigned64",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_UINT&&out.u==UINT64_MAX);
    arg=uintv((uint64_t)UINT32_MAX+1u);CHECK(invoke(e,"Unsigned32",&arg,1,&out)==WANG_ERR_INVALID);
    arg=sint(5);arg.kind=WANG_KIND_BOOL;CHECK(invoke(e,"Flag",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_BOOL&&out.i==1);
    arg.kind=WANG_KIND_FLOAT;arg.f=-0.0;CHECK(invoke(e,"FloatEcho",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_FLOAT&&signbit(out.f));
    const char bytes[3]={'a',0,'z'};
    arg.kind=WANG_KIND_STR;arg.s=bytes;arg.s_len=3;
    CHECK(invoke(e,"TextEcho",&arg,1,&out)==WANG_OK&&text(out,bytes,3));
    CHECK(invoke(e,"Notify",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_VOID);
    CHECK(calls(e)==prior+6);
    return 1;
}
static int exact_refs(WangEngine *e,WangEngine *other){
    WangValue out={0};
    CHECK(invoke(e,"MakeEastChild",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t wrong=wang_embed_result_handle(e);CHECK(wrong);
    CHECK(invoke(e,"MakeWestChild",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t right=wang_embed_result_handle(e);CHECK(right);
    const int64_t prior=calls(e);
    WangValue arg=token(wrong);out=sint(-999);
    CHECK(invoke(e,"IgnoreWest",&arg,1,&out)==WANG_ERR_INVALID&&out.i==-999);
    CHECK(calls(e)==prior);
    arg=token(right);CHECK(invoke(e,"IgnoreWest",&arg,1,&out)==WANG_OK&&out.i==19);
    CHECK(calls(e)==prior+1);
    CHECK(invoke(other,"MakeWestChild",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t foreign=wang_embed_result_handle(other);CHECK(foreign&&foreign!=right);
    arg=token(foreign);
    CHECK(invoke(e,"IgnoreWest",&arg,1,&out)==WANG_ERR_STALE_HANDLE);
    CHECK(wang_embed_value_release(other,foreign)==WANG_OK);
    CHECK(wang_embed_value_release(e,right)==WANG_OK);
    arg=token(right);CHECK(invoke(e,"IgnoreWest",&arg,1,&out)==WANG_ERR_STALE_HANDLE);
    CHECK(wang_embed_value_release(e,wrong)==WANG_OK);
    CHECK(calls(e)==prior+1);
    return 1;
}
static int opaque_results(WangEngine *e,int legacy){
    WangValue out=sint(-999),arg=sint(5);const int64_t prior=calls(e);
    CHECK(invoke(e,"Erased",&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-999);
    CHECK(invoke(e,"BytesReturn",NULL,0,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-999);
    CHECK(calls(e)==prior);
    if(legacy){
        CHECK(invoke(e,"Snapshot",NULL,0,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-999);
        CHECK(calls(e)==prior);
        return 1;
    }
    CHECK(invoke(e,"Snapshot",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_ARRAY);
    wang_value_handle_t h=wang_embed_result_handle(e);CHECK(h);
    WangValue wrong=sint(19);
    CHECK(wang_embed_value_push(e,h,&wrong)==WANG_ERR_UNSUPPORTED_VALUE);
    CHECK(wang_embed_value_set_index(e,h,0,&wrong)==WANG_ERR_UNSUPPORTED_VALUE);
    CHECK(wang_embed_value_get_index(e,h,1,&out)==WANG_OK&&out.i==9);
    CHECK(wang_embed_value_release(e,h)==WANG_OK);
    CHECK(calls(e)==prior+1);
    const char *names[]={"MakeList","MakeMap","MakeSet","MakeQueue","MakeJson"};
    const int kinds[]={WANG_KIND_ARRAY,WANG_KIND_ARRAY,WANG_KIND_ARRAY,WANG_KIND_ARRAY,WANG_KIND_OBJ};
    const int expected[]={11,13,17,19,0};
    for(size_t i=0;i<5;i++){
        const int status=invoke(e,names[i],NULL,0,&out);
        if(status!=WANG_OK||out.kind!=kinds[i])fprintf(stderr,"opaque result %s: status %d kind %d expected %d\n",names[i],status,out.kind,kinds[i]);
        CHECK(status==WANG_OK&&out.kind==kinds[i]);
        h=wang_embed_result_handle(e);CHECK(h);
        if(i==1){
            CHECK(wang_embed_value_set_key(e,h,B("a"),&wrong)==WANG_ERR_UNSUPPORTED_VALUE);
        }else if(i<4){
            CHECK(wang_embed_value_push(e,h,&wrong)==WANG_ERR_UNSUPPORTED_VALUE);
            CHECK(wang_embed_value_set_index(e,h,0,&wrong)==WANG_ERR_UNSUPPORTED_VALUE);
        }
        if(i==1){CHECK(wang_embed_value_get_key(e,h,B("a"),&out)==WANG_OK&&out.i==expected[i]);}
        else if(i<4){CHECK(wang_embed_value_get_index(e,h,0,&out)==WANG_OK&&out.i==expected[i]);}
        else{size_t len=0;CHECK(wang_embed_value_len(e,h,&len)==WANG_OK&&len==1);}
        CHECK(wang_embed_value_release(e,h)==WANG_OK);
    }
    return 1;
}
static int record_apply(WangEngine *e,const char *global,const char *schema,int nested){
    size_t needed=0;WangValue out={0},key={0},item={0};
    CHECK(wang_embed_record_export(e,NULL,0,global,strlen(global),NULL,0,&needed)==WANG_OK&&needed>5&&needed<=4096);
    uint8_t *wire=malloc(needed);CHECK(wire);
    size_t used=0;int status=wang_embed_record_export(e,NULL,0,global,strlen(global),wire,needed,&used);
    if(status!=WANG_OK||used!=needed){free(wire);return 0;}
    CHECK(memcmp(wire,"WNGR",4)==0&&wire[4]==(nested?2:1));
    wang_value_handle_t h=0;status=wang_embed_record_import(e,schema,strlen(schema),wire,used,&h);free(wire);
    CHECK(status==WANG_OK&&h);
    WangValue arg=token(h);size_t cursor=0;
    if(nested){
        CHECK(invoke(e,"ApplyNested",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_UINT&&out.u==UINT64_MAX-8u);
        wang_value_handle_t actor=0;
        CHECK(wang_embed_value_retain_key(e,h,B("actor"),&actor)==WANG_OK&&actor);
        arg=token(actor);CHECK(invoke(e,"ApplyRecord",&arg,1,&out)==WANG_OK&&out.i==7);
        CHECK(wang_embed_value_release(e,actor)==WANG_OK);
        CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"actor",5)&&item.kind==WANG_KIND_OBJ);
    }else{
        CHECK(invoke(e,"ApplyRecord",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_INT&&out.i==7);
        CHECK(wang_embed_value_next(e,h,&cursor,&key,&item)==WANG_OK&&text(key,"label",5)&&text(item,"exact",5));
    }
    CHECK(wang_embed_value_release(e,h)==WANG_OK);return 1;
}
int main(int argc,char **argv){
    if(argc!=2&&argc!=3)return 1;
    WangConfig cfg={0};WangEngine *e=NULL,*other=NULL;
    if(wang_embed_init(&cfg,&e)!=WANG_OK||!e||wang_embed_init(&cfg,&other)!=WANG_OK||!other)return 1;
    int ok=load(e,argv[1])&&load(other,argv[1])&&scalar_calls(e)&&exact_refs(e,other)&&field_projection(e)
        &&opaque_results(e,0)&&record_apply(e,"savedRecord","embed.record",0)&&record_apply(e,"savedNested","embed.nested",1);
    wang_embed_shutdown(other);
    if(ok&&argc==3){ok=load(e,argv[2])&&opaque_results(e,1)&&field_projection(e)
        &&record_apply(e,"savedRecord","embed.record",0)&&record_apply(e,"savedNested","embed.nested",1);}
    wang_embed_shutdown(e);
    if(!ok)return 1;
    puts("checked WBC scalar+nominal calls, exact opaque returns, field kinds and WNGR1/2 materialized arguments passed");
    return 0;
}
