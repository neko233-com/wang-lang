/* Independent C11 source List backing-cell admission/alias contract. */
#include "wang_embed.h"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#define B(s) (s),sizeof(s)-1u
#define CK(x) do{if(!(x)){fprintf(stderr,"checked List line %d: %s\n",__LINE__,#x);return 0;}}while(0)
static WangValue sint(int64_t n){WangValue v={0};v.kind=WANG_KIND_INT;v.i=n;return v;}
static WangValue flag(void){WangValue v={0};v.kind=WANG_KIND_BOOL;v.i=1;return v;}
static WangValue token(wang_value_handle_t u){WangValue v={0};v.kind=WANG_KIND_HANDLE;v.u=u;return v;}
static int call(WangEngine*e,const char*name,const WangValue*args,size_t n,WangValue*out){
    return wang_embed_call(e,NULL,0,name,strlen(name),args,n,out);
}
static int64_t effects(WangEngine*e){
    WangValue out={0};return call(e,"Effects",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_INT?out.i:-999;
}
static const char source[]=
    "class Item{value:int32;} class Other{value:int32;} class Holder{bag:List<int32>;}"
    "var effects:int64=0; var shared:List<int32> = List.New();"
    "pub fn Effects()->int64{return effects;}"
    "pub fn Make()->Holder{const list:List<int32> = List.New();list.Push(11);return new Holder{bag:list};}"
    "pub fn Read(h:Holder)->int32{return h.bag.Get(0);}"
    "pub fn Accept(items:List<int32>)->int64{effects+=1;return 7;}"
    "pub fn Two(items:List<int32>,later:int32)->int64{effects+=1;return 7;}"
    "pub fn Conflict(left:List<int32>,right:List<string>)->int64{effects+=1;return 7;}"
    "pub fn Trap(items:List<int32>){Assert(false);}"
    "pub fn Borrow(items:ReadOnlyList<int32>)->int32{return items.Len();}"
    "pub fn Mutable()->List<int32>{return shared;}"
    "pub fn View()->ReadOnlyList<int32>{return shared;}"
    "pub fn Opaque()->any{return shared;}"
    "pub fn NewItem()->Item{return new Item{value:19};}"
    "pub fn NewOther()->Other{return new Other{value:23};}"
    "pub fn Party()->List<Item>{const list:List<Item> = List.New();list.Push(NewItem());return list;}";
static const char replacement[]=
    "class Item{value:string;} var effects:int64=0;"
    "pub fn Effects()->int64{return effects;}"
    "pub fn NewItem()->Item{return new Item{value:\"new\"};}"
    "pub fn AcceptParty(items:List<Item>)->int64{effects+=1;return 7;}";
static int host_dynamic(WangEngine*e){
    WangValue wrong=flag(),item=sint(23);wang_value_handle_t list=0,map=0,retained=0;
    CK(wang_embed_value_new_list(e,&list)==WANG_OK);
    CK(wang_embed_value_push(e,list,&wrong)==WANG_OK&&wang_embed_value_push(e,list,&item)==WANG_OK);
    CK(wang_embed_value_new_map(e,&map)==WANG_OK);
    WangValue arg=token(list);
    CK(wang_embed_value_set_key(e,map,B("list"),&arg)==WANG_OK);
    CK(wang_embed_value_retain_key(e,map,B("list"),&retained)==WANG_OK);
    CK(wang_embed_value_release(e,list)==WANG_OK&&wang_embed_value_release(e,map)==WANG_OK);
    CK(wang_embed_value_push(e,retained,&wrong)==WANG_OK);
    size_t len=0;CK(wang_embed_value_len(e,retained,&len)==WANG_OK&&len==3);
    CK(wang_embed_value_release(e,retained)==WANG_OK);
    return 1;
}
static int transactional_arguments(WangEngine*e){
    WangValue wrong=flag(),item=sint(23),out=sint(-999);
    wang_value_handle_t wrong_list=0,partial=0,conflict=0,valid=0,trapped=0;
    CK(wang_embed_value_new_list(e,&wrong_list)==WANG_OK&&wang_embed_value_push(e,wrong_list,&wrong)==WANG_OK);
    WangValue arg=token(wrong_list);CK(call(e,"Accept",&arg,1,&out)==WANG_ERR_INVALID&&out.i==-999&&effects(e)==0);
    CK(wang_embed_value_push(e,wrong_list,&wrong)==WANG_OK);
    CK(wang_embed_value_new_list(e,&partial)==WANG_OK&&wang_embed_value_push(e,partial,&item)==WANG_OK);
    WangValue args[2]={token(partial),wrong};CK(call(e,"Two",args,2,&out)==WANG_ERR_INVALID&&effects(e)==0);
    CK(wang_embed_value_push(e,partial,&wrong)==WANG_OK);
    CK(wang_embed_value_new_list(e,&conflict)==WANG_OK);
    args[0]=token(conflict);args[1]=token(conflict);
    CK(call(e,"Conflict",args,2,&out)==WANG_ERR_INVALID&&effects(e)==0);
    CK(wang_embed_value_push(e,conflict,&wrong)==WANG_OK);
    CK(wang_embed_value_new_list(e,&valid)==WANG_OK&&wang_embed_value_push(e,valid,&item)==WANG_OK);
    arg=token(valid);CK(call(e,"Accept",&arg,1,&out)==WANG_OK&&out.i==7&&effects(e)==1);
    CK(wang_embed_value_push(e,valid,&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_set_index(e,valid,0,&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_set_index(e,valid,0,&item)==WANG_OK&&wang_embed_value_push(e,valid,&item)==WANG_OK);
    CK(wang_embed_value_new_list(e,&trapped)==WANG_OK);
    arg=token(trapped);CK(call(e,"Trap",&arg,1,&out)==WANG_ERR_RUNTIME);
    CK(wang_embed_value_push(e,trapped,&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_push(e,trapped,&item)==WANG_OK);
    CK(wang_embed_value_release(e,wrong_list)==WANG_OK&&wang_embed_value_release(e,partial)==WANG_OK&&wang_embed_value_release(e,conflict)==WANG_OK);
    CK(wang_embed_value_release(e,valid)==WANG_OK&&wang_embed_value_release(e,trapped)==WANG_OK);
    return 1;
}
static int retained_fields(WangEngine*e){
    WangValue out={0},wrong=flag(),good=sint(23);
    CK(call(e,"Make",NULL,0,&out)==WANG_OK);
    wang_value_handle_t holder=wang_embed_result_handle(e),bag=0,alias=0;
    CK(wang_embed_value_retain_key(e,holder,B("bag"),&bag)==WANG_OK);
    CK(wang_embed_value_retain_key(e,holder,B("bag"),&alias)==WANG_OK);
    CK(wang_embed_value_set_index(e,bag,0,&wrong)==WANG_ERR_INVALID&&wang_embed_value_push(e,alias,&wrong)==WANG_ERR_INVALID);
    WangValue arg=token(holder);CK(call(e,"Read",&arg,1,&out)==WANG_OK&&out.kind==WANG_KIND_INT&&out.i==11);
    CK(wang_embed_value_set_index(e,alias,0,&good)==WANG_OK);
    CK(call(e,"Read",&arg,1,&out)==WANG_OK&&out.i==23);
    wang_value_handle_t replacement_list=0;CK(wang_embed_value_new_list(e,&replacement_list)==WANG_OK);
    CK(wang_embed_value_push(e,replacement_list,&good)==WANG_OK);
    arg=token(replacement_list);
    CK(wang_embed_value_set_key(e,holder,B("bag"),&arg)==WANG_OK);
    CK(wang_embed_value_push(e,replacement_list,&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_push(e,replacement_list,&good)==WANG_OK);
    CK(wang_embed_value_release(e,holder)==WANG_OK);
    CK(wang_embed_value_push(e,bag,&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_push(e,bag,&good)==WANG_OK);
    CK(wang_embed_value_release(e,bag)==WANG_OK&&wang_embed_value_release(e,alias)==WANG_OK&&wang_embed_value_release(e,replacement_list)==WANG_OK);
    return 1;
}
static int readonly_views(WangEngine*e){
    WangValue out={0},item=sint(13);
    CK(call(e,"Mutable",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t owner=wang_embed_result_handle(e);CK(owner);
    CK(call(e,"View",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t view=wang_embed_result_handle(e);CK(view&&view!=owner);
    CK(call(e,"Opaque",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t opaque=wang_embed_result_handle(e);CK(opaque&&opaque!=view);
    CK(wang_embed_value_push(e,view,&item)==WANG_ERR_UNSUPPORTED_VALUE);
    CK(wang_embed_value_push(e,opaque,&item)==WANG_ERR_UNSUPPORTED_VALUE);
    CK(wang_embed_value_push(e,owner,&item)==WANG_OK);
    size_t len=0;CK(wang_embed_value_len(e,view,&len)==WANG_OK&&len==1);
    WangValue arg=token(view);CK(call(e,"Borrow",&arg,1,&out)==WANG_OK&&out.i==1);
    CK(call(e,"Accept",&arg,1,&out)==WANG_ERR_UNSUPPORTED_VALUE);
    CK(wang_embed_value_release(e,owner)==WANG_OK&&wang_embed_value_release(e,view)==WANG_OK&&wang_embed_value_release(e,opaque)==WANG_OK);
    return 1;
}
static int old_nominal(WangEngine*e){
    WangValue out={0};
    CK(call(e,"Party",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t party=wang_embed_result_handle(e);CK(party);
    CK(call(e,"NewItem",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t old_item=wang_embed_result_handle(e);CK(old_item);
    CK(call(e,"NewOther",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t other=wang_embed_result_handle(e);CK(other);
    WangValue arg=token(other);CK(wang_embed_value_set_index(e,party,0,&arg)==WANG_ERR_INVALID);
    arg=token(old_item);CK(wang_embed_value_set_index(e,party,0,&arg)==WANG_OK);
    CK(wang_embed_value_release(e,other)==WANG_OK);
    CK(wang_embed_eval(e,B(replacement),NULL)==WANG_OK);
    CK(call(e,"NewItem",NULL,0,&out)==WANG_OK);
    const wang_value_handle_t fresh_item=wang_embed_result_handle(e);CK(fresh_item);
    arg=token(fresh_item);CK(wang_embed_value_push(e,party,&arg)==WANG_ERR_INVALID);
    arg=token(old_item);CK(wang_embed_value_push(e,party,&arg)==WANG_OK);
    arg=token(party);CK(call(e,"AcceptParty",&arg,1,&out)==WANG_ERR_INVALID&&effects(e)==0);
    wang_value_handle_t retained=0;CK(wang_embed_value_retain_index(e,party,0,&retained)==WANG_OK);
    CK(wang_embed_value_get_key(e,retained,B("value"),&out)==WANG_OK&&out.kind==WANG_KIND_INT&&out.i==19);
    CK(wang_embed_value_release(e,retained)==WANG_OK&&wang_embed_value_release(e,fresh_item)==WANG_OK&&wang_embed_value_release(e,old_item)==WANG_OK&&wang_embed_value_release(e,party)==WANG_OK);
    return 1;
}
int main(void){
    WangConfig cfg={0};WangEngine*e=NULL;
    if(wang_embed_init(&cfg,&e)!=WANG_OK||!e)return 1;
    int ok=wang_embed_eval(e,B(source),NULL)==WANG_OK&&host_dynamic(e)&&transactional_arguments(e)&&retained_fields(e)&&readonly_views(e)&&old_nominal(e);
    wang_embed_shutdown(e);
    if(!ok)return 1;
    puts("checked source List cell aliases, transactional promotion, readonly and historical nominal contracts passed");
    return 0;
}
