/* Independent C11 checked ordinary source signature admission. */
#include "wang_embed.h"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#define B(s) (s),sizeof(s)-1u
#define CK(x) do{if(!(x)){fprintf(stderr,"checked source call line %d: %s\n",__LINE__,#x);return 0;}}while(0)
static WangValue integer(int64_t i){WangValue v={0};v.kind=WANG_KIND_INT;v.i=i;return v;}
static WangValue token(wang_value_handle_t n){WangValue v={0};v.kind=WANG_KIND_HANDLE;v.u=n;return v;}
static int call(WangEngine*e,const char*name,const WangValue*args,size_t n,WangValue*out){return wang_embed_call(e,NULL,0,name,strlen(name),args,n,out);}
static const char source[]=
 "interface Reader{fn Read()->int64;} class Actor implements Reader{value:int64;fn Read()->int64{return self.value;}} class Other{value:int64;}"
 "struct Pod{value:int32;} enum Mode{Ready=1,Done=2} var effects:int64=0;"
 "pub fn Effects()->int64{return effects;}"
 "pub fn NeedBytes(v:bytes)->int64{effects+=1;return 9;} pub fn YieldBytes()->bytes{effects+=1;return Bytes.New(1);}"
 "pub fn NeedPod(v:Pod)->int64{effects+=1;return 9;} pub fn YieldPod()->Pod{effects+=1;return new Pod{value:7};}"
 "pub fn NeedMode(v:Mode)->int64{effects+=1;return 9;} pub fn YieldMode()->Mode{effects+=1;return Mode.Ready;}"
 "pub fn NeedReader(v:Reader)->int64{effects+=1;return v.Read();} pub fn YieldReader()->Reader{return new Actor{value:31};}"
 "pub fn ActorValue()->Actor{return new Actor{value:37};} pub fn OtherValue()->Other{return new Other{value:41};}"
 "pub fn NeedJson(v:json)->int64{effects+=1;return 17;} pub fn YieldJson()->json{return Json.Array();}"
 "pub fn AnyValue(v:any)->int64{effects+=1;return 13;} pub fn AnyResult()->any{return new Actor{value:43};}"
 "pub fn ArrayValue()->[int64]{return [53];} pub fn ArrayInput(v:[int64])->int64{return v[0];}";
static int run(WangEngine*e){
 CK(wang_embed_eval(e,B(source),NULL)==WANG_OK);
 WangValue out={0},arg=integer(7);
 CK(call(e,"ActorValue",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_OBJ);
 wang_value_handle_t actor=wang_embed_result_handle(e);CK(actor);
 const char *inputs[]={"NeedBytes","NeedPod","NeedMode"},*outputs[]={"YieldBytes","YieldPod","YieldMode"};
 for(size_t i=0;i<3;i++){
  out=integer(-77);CK(call(e,inputs[i],&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-77&&wang_embed_result_handle(e)==actor);
  out=integer(-77);CK(call(e,outputs[i],NULL,0,&out)==WANG_ERR_UNSUPPORTED_VALUE&&out.i==-77&&wang_embed_result_handle(e)==actor);
 }
 CK(call(e,"NeedReader",&arg,1,&out)==WANG_ERR_INVALID);
 CK(call(e,"NeedJson",&arg,1,&out)==WANG_ERR_INVALID);
 CK(call(e,"OtherValue",NULL,0,&out)==WANG_OK);wang_value_handle_t other=wang_embed_result_handle(e);CK(other);
 arg=token(other);CK(call(e,"NeedReader",&arg,1,&out)==WANG_ERR_INVALID&&call(e,"NeedJson",&arg,1,&out)==WANG_ERR_INVALID);
 CK(call(e,"ArrayValue",NULL,0,&out)==WANG_OK);wang_value_handle_t array=wang_embed_result_handle(e);CK(array);
 arg=token(array);CK(call(e,"AnyValue",&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE&&call(e,"ArrayInput",&arg,1,&out)==WANG_OK&&out.i==53);
 CK(call(e,"Effects",NULL,0,&out)==WANG_OK&&out.i==0);
 arg=token(actor);CK(call(e,"NeedReader",&arg,1,&out)==WANG_OK&&out.i==37);
 CK(call(e,"YieldReader",NULL,0,&out)==WANG_OK);wang_value_handle_t reader=wang_embed_result_handle(e);CK(reader);
 arg=token(reader);CK(call(e,"NeedReader",&arg,1,&out)==WANG_OK&&out.i==31);
 CK(call(e,"YieldJson",NULL,0,&out)==WANG_OK);wang_value_handle_t json=wang_embed_result_handle(e);CK(json);
 arg=token(json);CK(call(e,"NeedJson",&arg,1,&out)==WANG_OK&&out.i==17);
 CK(call(e,"AnyResult",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_OBJ);wang_value_handle_t any=wang_embed_result_handle(e);CK(any);
 arg=token(any);CK(call(e,"AnyValue",&arg,1,&out)==WANG_OK&&out.i==13);
 arg=token(json);CK(call(e,"AnyValue",&arg,1,&out)==WANG_OK&&out.i==13);
 arg=integer(5);CK(call(e,"AnyValue",&arg,1,&out)==WANG_OK&&out.i==13);
 CK(call(e,"Effects",NULL,0,&out)==WANG_OK&&out.i==6);
 CK(wang_embed_value_release(e,actor)==WANG_OK&&wang_embed_value_release(e,other)==WANG_OK&&wang_embed_value_release(e,array)==WANG_OK&&wang_embed_value_release(e,reader)==WANG_OK&&wang_embed_value_release(e,json)==WANG_OK&&wang_embed_value_release(e,any)==WANG_OK);
 return 1;
}
int main(void){WangConfig cfg={0};WangEngine*e=NULL;if(wang_embed_init(&cfg,&e)!=WANG_OK||!e)return 1;int ok=run(e);wang_embed_shutdown(e);if(!ok)return 1;puts("checked source direct signature preflight, interfaces, JSON and explicit Any compatibility passed");return 0;}
