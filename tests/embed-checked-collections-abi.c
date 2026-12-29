/* Independent C11 checked source Array/Set/Queue/Map cell authority. */
#include "wang_embed.h"
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#define B(s) (s),sizeof(s)-1u
#define CK(x) do{if(!(x)){fprintf(stderr,"checked collection line %d: %s\n",__LINE__,#x);return 0;}}while(0)
static WangValue sint(int64_t n){WangValue v={0};v.kind=WANG_KIND_INT;v.i=n;return v;}
static WangValue flag(void){WangValue v={0};v.kind=WANG_KIND_BOOL;v.i=1;return v;}
static WangValue token(wang_value_handle_t n){WangValue v={0};v.kind=WANG_KIND_HANDLE;v.u=n;return v;}
static int call(WangEngine*e,const char*name,const WangValue*args,size_t n,WangValue*out){
    return wang_embed_call(e,NULL,0,name,strlen(name),args,n,out);
}
static int text(WangValue v,const char*s){return v.kind==WANG_KIND_STR&&v.s&&v.s_len==strlen(s)&&memcmp(v.s,s,v.s_len)==0;}
static int64_t effects(WangEngine*e){WangValue out={0};return call(e,"Effects",NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_INT?out.i:-999;}
static const char source[]=
 "class Item{value:int32;} class Other{value:int32;} class Holder{stats:Map<string,int32>;slots:[int32];badges:Set<int32>;waiting:Queue<int32>;}"
 "var effects:int64=0; var sharedMap:Map<string,int32> = Map.New();var sharedSet:Set<int32> = Set.New();var sharedArray:[int32]=[3];"
 "pub fn Effects()->int64{return effects;}"
 "pub fn MakeArray()->[int32]{return [11,22];}"
 "pub fn MakeSet()->Set<int32>{const v:Set<int32> = Set.New();v.Add(11);v.Add(22);return v;}"
 "pub fn MakeQueue()->Queue<int32>{const v:Queue<int32> = Queue.New();v.Enqueue(11);v.Enqueue(22);return v;}"
 "pub fn MakeMap()->Map<string,int32>{const v:Map<string,int32> = Map.New();v.Set(\"x\",11);return v;}"
 "pub fn MakeIntMap()->Map<int32,int32>{const v:Map<int32,int32> = Map.New();v.Set(5,11);return v;}"
 "pub fn ReadArray(v:[int32])->int32{return v[0];}"
 "pub fn UseMap(v:Map<string,int32>)->int64{effects+=1;return 7;}"
 "pub fn UseIntMap(v:Map<int32,int32>)->int64{effects+=1;v.Set(7,29);return 9;}"
 "pub fn Two(v:Map<string,int32>,later:int32)->int64{effects+=1;return 7;}"
 "pub fn Conflict(a:Map<string,int32>,b:Map<int32,int32>)->int64{effects+=1;return 7;}"
 "pub fn NewItem()->Item{return new Item{value:31};} pub fn NewOther()->Other{return new Other{value:37};}"
 "pub fn NominalMap()->Map<string,Item>{const v:Map<string,Item> = Map.New();v.Set(\"x\",NewItem());return v;}"
 "pub fn MakeHolder()->Holder{return new Holder{stats:MakeMap(),slots:MakeArray(),badges:MakeSet(),waiting:MakeQueue()};}"
 "pub fn ReadHolder(h:Holder)->int32{return h.stats.GetOr(\"x\",0);}"
 "pub fn MapOwner()->Map<string,int32>{return sharedMap;} pub fn MapView()->ReadOnlyMap<string,int32>{return sharedMap;}"
 "pub fn SetOwner()->Set<int32>{return sharedSet;} pub fn SetView()->ReadOnlySet<int32>{return sharedSet;}"
 "pub fn ArrayOwner()->[int32]{return sharedArray;} pub fn ArrayView()->ReadOnlyList<int32>{return sharedArray;}"
 "pub fn Nested()->Map<string,List<int32>>{const v:Map<string,List<int32>> = Map.New();const l:List<int32> = List.New();l.Push(5);v.Set(\"x\",l);return v;}";
static const char replacement[]=
 "class Item{value:string;} var effects:int64=0;"
 "pub fn Effects()->int64{return effects;}"
 "pub fn NewItem()->Item{return new Item{value:\"new\"};}"
 "pub fn Use(v:Map<string,Item>)->int64{effects+=1;return 7;}";
static int sequences(WangEngine*e){
    WangValue out={0},wrong=flag(),a=sint(31),b=sint(41);
    const char*names[]={"MakeArray","MakeSet","MakeQueue"};
    for(size_t k=0;k<3;k++){
        CK(call(e,names[k],NULL,0,&out)==WANG_OK&&out.kind==WANG_KIND_ARRAY);
        wang_value_handle_t cell=wang_embed_result_handle(e);CK(cell);
        CK(wang_embed_value_set_index(e,cell,0,&wrong)==WANG_ERR_INVALID);
        CK(wang_embed_value_push(e,cell,&wrong)==WANG_ERR_INVALID);
        CK(wang_embed_value_set_index(e,cell,0,&a)==WANG_OK&&wang_embed_value_push(e,cell,&b)==WANG_OK);
        if(k==1){
            CK(wang_embed_value_push(e,cell,&b)==WANG_OK);
            CK(wang_embed_value_set_index(e,cell,1,&b)==WANG_ERR_INVALID);
        }
        size_t len=0;CK(wang_embed_value_len(e,cell,&len)==WANG_OK&&len==3);
        CK(wang_embed_value_get_index(e,cell,0,&out)==WANG_OK&&out.i==31);
        CK(wang_embed_value_get_index(e,cell,1,&out)==WANG_OK&&out.i==22);
        CK(wang_embed_value_get_index(e,cell,2,&out)==WANG_OK&&out.i==41);
        if(k==0){WangValue arg=token(cell);CK(call(e,"ReadArray",&arg,1,&out)==WANG_OK&&out.i==31);}
        CK(wang_embed_value_release(e,cell)==WANG_OK);
    }
    return 1;
}
static int maps(WangEngine*e){
    WangValue out={0},wrong=flag(),a=sint(31),b=sint(41),key={0};
    CK(call(e,"MakeMap",NULL,0,&out)==WANG_OK);
    wang_value_handle_t map=wang_embed_result_handle(e);CK(map);
    CK(wang_embed_value_set_key(e,map,B("x"),&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_set_key(e,map,B("x"),&a)==WANG_OK&&wang_embed_value_set_key(e,map,B("y"),&b)==WANG_OK);
    size_t cursor=0;
    CK(wang_embed_value_next(e,map,&cursor,&key,&out)==WANG_OK&&text(key,"x")&&out.i==31);
    CK(wang_embed_value_next(e,map,&cursor,&key,&out)==WANG_OK&&text(key,"y")&&out.i==41);
    WangValue arg=token(map);CK(call(e,"UseMap",&arg,1,&out)==WANG_OK&&out.i==7&&effects(e)==1);
    CK(wang_embed_value_release(e,map)==WANG_OK);
    CK(call(e,"MakeIntMap",NULL,0,&out)==WANG_OK);
    map=wang_embed_result_handle(e);CK(map);
    CK(wang_embed_value_set_key(e,map,B("wrong"),&a)==WANG_ERR_INVALID);
    cursor=0;CK(wang_embed_value_next(e,map,&cursor,&key,&out)==WANG_OK&&key.kind==WANG_KIND_INT&&key.i==5&&out.i==11);
    arg=token(map);CK(call(e,"UseIntMap",&arg,1,&out)==WANG_OK&&out.i==9);
    CK(wang_embed_value_next(e,map,&cursor,&key,&out)==WANG_OK&&key.i==7&&out.i==29);
    CK(wang_embed_value_release(e,map)==WANG_OK);
    const int64_t prior=effects(e);CK(prior==2);
    wang_value_handle_t wrong_map=0,partial=0,conflict=0,empty=0;
    CK(wang_embed_value_new_map(e,&wrong_map)==WANG_OK&&wang_embed_value_set_key(e,wrong_map,B("x"),&wrong)==WANG_OK);
    arg=token(wrong_map);CK(call(e,"UseMap",&arg,1,&out)==WANG_ERR_INVALID&&effects(e)==prior);
    CK(wang_embed_value_set_key(e,wrong_map,B("again"),&wrong)==WANG_OK);
    CK(wang_embed_value_new_map(e,&partial)==WANG_OK&&wang_embed_value_set_key(e,partial,B("x"),&a)==WANG_OK);
    WangValue args[2]={token(partial),wrong};CK(call(e,"Two",args,2,&out)==WANG_ERR_INVALID&&effects(e)==prior);
    CK(wang_embed_value_set_key(e,partial,B("stillDynamic"),&wrong)==WANG_OK);
    CK(wang_embed_value_new_map(e,&conflict)==WANG_OK);
    args[0]=token(conflict);args[1]=token(conflict);
    CK(call(e,"Conflict",args,2,&out)==WANG_ERR_INVALID&&effects(e)==prior);
    CK(wang_embed_value_set_key(e,conflict,B("stillDynamic"),&wrong)==WANG_OK);
    CK(wang_embed_value_new_map(e,&empty)==WANG_OK);
    arg=token(empty);CK(call(e,"UseIntMap",&arg,1,&out)==WANG_OK&&out.i==9);
    CK(wang_embed_value_set_key(e,empty,B("7"),&a)==WANG_ERR_INVALID);
    cursor=0;CK(wang_embed_value_next(e,empty,&cursor,&key,&out)==WANG_OK&&key.kind==WANG_KIND_INT&&key.i==7&&out.i==29);
    CK(wang_embed_value_release(e,wrong_map)==WANG_OK&&wang_embed_value_release(e,partial)==WANG_OK&&wang_embed_value_release(e,conflict)==WANG_OK&&wang_embed_value_release(e,empty)==WANG_OK);
    return 1;
}
static int field_aliases(WangEngine*e){
    WangValue out={0},wrong=flag(),a=sint(31);
    CK(call(e,"MakeHolder",NULL,0,&out)==WANG_OK);
    wang_value_handle_t holder=wang_embed_result_handle(e),map=0,array=0,set=0,queue=0,host=0;
    CK(wang_embed_value_retain_key(e,holder,B("stats"),&map)==WANG_OK);
    CK(wang_embed_value_retain_key(e,holder,B("slots"),&array)==WANG_OK);
    CK(wang_embed_value_retain_key(e,holder,B("badges"),&set)==WANG_OK);
    CK(wang_embed_value_retain_key(e,holder,B("waiting"),&queue)==WANG_OK);
    CK(wang_embed_value_set_key(e,map,B("x"),&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_push(e,array,&wrong)==WANG_ERR_INVALID&&wang_embed_value_push(e,set,&wrong)==WANG_ERR_INVALID&&wang_embed_value_push(e,queue,&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_push(e,array,&a)==WANG_OK&&wang_embed_value_push(e,set,&a)==WANG_OK&&wang_embed_value_push(e,queue,&a)==WANG_OK);
    CK(wang_embed_value_new_map(e,&host)==WANG_OK&&wang_embed_value_set_key(e,host,B("x"),&a)==WANG_OK);
    WangValue arg=token(host);CK(wang_embed_value_set_key(e,holder,B("stats"),&arg)==WANG_OK);
    CK(wang_embed_value_set_key(e,host,B("x"),&wrong)==WANG_ERR_INVALID);
    arg=token(holder);CK(call(e,"ReadHolder",&arg,1,&out)==WANG_OK&&out.i==31);
    CK(wang_embed_value_release(e,holder)==WANG_OK);
    CK(wang_embed_value_set_key(e,map,B("x"),&wrong)==WANG_ERR_INVALID);
    CK(wang_embed_value_set_key(e,map,B("x"),&a)==WANG_OK);
    CK(wang_embed_value_release(e,map)==WANG_OK&&wang_embed_value_release(e,array)==WANG_OK&&wang_embed_value_release(e,set)==WANG_OK&&wang_embed_value_release(e,queue)==WANG_OK&&wang_embed_value_release(e,host)==WANG_OK);
    return 1;
}
static int readonly(WangEngine*e){
    WangValue out={0},item=sint(31);
    const char*owners[]={"MapOwner","SetOwner","ArrayOwner"},*views[]={"MapView","SetView","ArrayView"};
    for(size_t i=0;i<3;i++){
        CK(call(e,owners[i],NULL,0,&out)==WANG_OK);wang_value_handle_t owner=wang_embed_result_handle(e);
        CK(call(e,views[i],NULL,0,&out)==WANG_OK);wang_value_handle_t view=wang_embed_result_handle(e);
        CK(owner&&view&&owner!=view);
        if(i==0){CK(wang_embed_value_set_key(e,view,B("x"),&item)==WANG_ERR_UNSUPPORTED_VALUE);CK(wang_embed_value_set_key(e,owner,B("x"),&item)==WANG_OK);}
        else{CK(wang_embed_value_push(e,view,&item)==WANG_ERR_UNSUPPORTED_VALUE);CK(wang_embed_value_push(e,owner,&item)==WANG_OK);}
        size_t len=0;CK(wang_embed_value_len(e,view,&len)==WANG_OK&&len==(i==2?2u:1u));
        CK(wang_embed_value_release(e,owner)==WANG_OK&&wang_embed_value_release(e,view)==WANG_OK);
    }
    CK(call(e,"Nested",NULL,0,&out)==WANG_OK);
    wang_value_handle_t nested=wang_embed_result_handle(e),child=0;CK(nested);
    CK(wang_embed_value_set_key(e,nested,B("wrong"),&item)==WANG_ERR_UNSUPPORTED_VALUE);
    CK(wang_embed_value_retain_key(e,nested,B("x"),&child)==WANG_OK&&child);
    CK(wang_embed_value_push(e,child,&item)==WANG_ERR_UNSUPPORTED_VALUE);
    CK(wang_embed_value_get_index(e,child,0,&out)==WANG_OK&&out.i==5);
    CK(wang_embed_value_release(e,nested)==WANG_OK&&wang_embed_value_release(e,child)==WANG_OK);
    return 1;
}
static int old_nominal(WangEngine*e){
    WangValue out={0};
    CK(call(e,"NominalMap",NULL,0,&out)==WANG_OK);wang_value_handle_t map=wang_embed_result_handle(e);
    CK(call(e,"NewItem",NULL,0,&out)==WANG_OK);wang_value_handle_t old_item=wang_embed_result_handle(e);
    CK(call(e,"NewOther",NULL,0,&out)==WANG_OK);wang_value_handle_t other=wang_embed_result_handle(e);
    WangValue arg=token(other);CK(wang_embed_value_set_key(e,map,B("x"),&arg)==WANG_ERR_INVALID);
    arg=token(old_item);CK(wang_embed_value_set_key(e,map,B("y"),&arg)==WANG_OK);
    CK(wang_embed_value_release(e,other)==WANG_OK);
    CK(wang_embed_eval(e,B(replacement),NULL)==WANG_OK);
    CK(call(e,"NewItem",NULL,0,&out)==WANG_OK);wang_value_handle_t fresh=wang_embed_result_handle(e);
    arg=token(fresh);CK(wang_embed_value_set_key(e,map,B("x"),&arg)==WANG_ERR_INVALID);
    arg=token(old_item);CK(wang_embed_value_set_key(e,map,B("x"),&arg)==WANG_OK);
    arg=token(map);CK(call(e,"Use",&arg,1,&out)==WANG_ERR_INVALID&&effects(e)==0);
    wang_value_handle_t retained=0;CK(wang_embed_value_retain_key(e,map,B("x"),&retained)==WANG_OK);
    CK(wang_embed_value_get_key(e,retained,B("value"),&out)==WANG_OK&&out.kind==WANG_KIND_INT&&out.i==31);
    CK(wang_embed_value_release(e,retained)==WANG_OK&&wang_embed_value_release(e,fresh)==WANG_OK&&wang_embed_value_release(e,old_item)==WANG_OK&&wang_embed_value_release(e,map)==WANG_OK);
    return 1;
}
int main(void){
    WangConfig cfg={0};WangEngine*e=NULL;
    if(wang_embed_init(&cfg,&e)!=WANG_OK||!e)return 1;
    int ok=wang_embed_eval(e,B(source),NULL)==WANG_OK&&sequences(e)&&maps(e)&&field_aliases(e)&&readonly(e)&&old_nominal(e);
    wang_embed_shutdown(e);if(!ok)return 1;
    puts("checked source Array/Set/Queue/Map cell contracts, exact keys/order, readonly and historical nominal values passed");
    return 0;
}
