/* Maintainer only: actual production ownership_runtime.inc, no user hooks. */
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <pthread.h>
#include <stdatomic.h>
typedef int64_t slot_t;
typedef struct WangObj {int64_t field_count;slot_t *slots;int64_t type_id;} WangObj;
static atomic_int live,failures;
static pthread_mutex_t barrier=PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t changed=PTHREAD_COND_INITIALIZER;
static void *pause_free; static int reached,proceed;
#define CHECK(x) do{if(!(x)){fprintf(stderr,"class RC check failed at %d: %s\n",__LINE__,#x);abort();}}while(0)
static void *t_alloc(uint64_t n){void *p=malloc((size_t)n);CHECK(p);atomic_fetch_add(&live,1);return p;}
static void t_free(void *p){CHECK(p);pthread_mutex_lock(&barrier);if(p==pause_free){reached=1;pthread_cond_broadcast(&changed);while(!proceed)pthread_cond_wait(&changed,&barrier);}pthread_mutex_unlock(&barrier);atomic_fetch_sub(&live,1);free(p);}
static void wang_fail(const char *p,int64_t n){CHECK(p&&n>0);atomic_fetch_add(&failures,1);}
#define t_copy memcpy
#define t_zero(p,n) memset(p,0,n)
#include "../../src/ownership_runtime.inc"
static slot_t make(slot_t nominal,unsigned kind){return wang_ownership(236,nominal,((slot_t)1<<56)|1|((slot_t)kind<<8));}
static void op(int code,slot_t h){wang_ownership(code,h,0);}
static slot_t *field(slot_t h){return ((WangObj *)(intptr_t)h)->slots;}
static void *last_strong(void *h){op(222,(slot_t)(intptr_t)h);return NULL;}
int main(void){
 CHECK(sizeof(WangObj)==24);CHECK(wang_ownership(236,1,((slot_t)1<<56)|1|(3<<8))==0);CHECK(wang_ownership(236,1,((slot_t)2<<56)|1)==0);CHECK(atomic_load(&failures)==2);
 slot_t leaf=make(1,0);field(leaf)[0]=7;
 slot_t root=wang_ownership(239,leaf,0);op(238,leaf);slot_t weak=wang_ownership(223,root,0);
 slot_t holder=make(2,1);field(holder)[0]=wang_ownership(221,root,0);
 slot_t wrapper=wang_ownership(239,holder,0);op(238,holder);
 slot_t alias=wang_ownership(244,wrapper,0);op(222,wrapper);
 CHECK(wang_ownership(226,weak,0)==2);slot_t projected=wang_ownership(244,field(alias)[0],0);CHECK(field(projected)[0]==7);op(238,projected);
 slot_t old=field(alias)[0];field(alias)[0]=wang_ownership(221,old,0);op(222,old);CHECK(wang_ownership(226,weak,0)==2);
 op(238,alias);CHECK(wang_ownership(226,weak,0)==1);op(222,root);CHECK(wang_ownership(225,weak,0)==0);op(224,weak);CHECK(atomic_load(&live)==0);
 /* Intrusive destruction path has no recursion or new allocations. */
 slot_t chain=make(3,0);for(int i=0;i<4096;i++){slot_t parent=make(4,2);field(parent)[0]=wang_ownership(237,chain,0);op(238,chain);chain=parent;}op(238,chain);CHECK(atomic_load(&live)==0);
 /* Real weak last-release while the final wrapper's class drop is paused. */
 slot_t held=make(5,0),owner=wang_ownership(239,held,0),w=wang_ownership(223,owner,0);
 pause_free=field(held);op(238,held);pthread_t thread;CHECK(!pthread_create(&thread,NULL,last_strong,(void *)(intptr_t)owner));
 pthread_mutex_lock(&barrier);while(!reached)pthread_cond_wait(&changed,&barrier);pthread_mutex_unlock(&barrier);
 CHECK(wang_ownership(225,w,0)==0);op(224,w);CHECK(atomic_load(&live)==3);
 pthread_mutex_lock(&barrier);proceed=1;pthread_cond_broadcast(&changed);pthread_mutex_unlock(&barrier);
 CHECK(!pthread_join(thread,NULL));CHECK(atomic_load(&live)==0);CHECK(atomic_load(&failures)==2);
 puts("native class RC exact runtime primitive PASS");return 0;
}
