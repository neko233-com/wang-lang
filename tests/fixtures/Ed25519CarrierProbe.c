#include <stdint.h>
#include <stddef.h>
#include <assert.h>
#include <string.h>
typedef struct TWangStr { char *data; size_t len,cap,owner_len; struct TWangStr *owner; } TWangStr;
static int calls=0; static int64_t tag, payload;
static TWangStr error;
int64_t wang_result_new(int64_t t,int64_t p){tag=t;payload=p;return 7;}
TWangStr *wang_str_new(const char *p,size_t n){error.data=(char *)p;error.len=n;return &error;}
int32_t wang_secure_verify_ed25519(const uint8_t *k,size_t kl,const uint8_t *m,size_t ml,const uint8_t *s,size_t sl){assert(k&&m&&s&&kl==32&&ml==0&&sl==64);++calls;return 1;}
#include "crypto_runtime.inc"
static void denied(TWangStr *k,TWangStr *m,TWangStr *s,const char *why){assert(wang_crypto_verify_ed25519((int64_t)(intptr_t)k,(int64_t)(intptr_t)m,(int64_t)(intptr_t)s)==7);assert(tag==1&&payload==(int64_t)(intptr_t)&error&&error.len==strlen(why)&&memcmp(error.data,why,error.len)==0&&calls==0);}
int main(void){
    char k[32]={0},m[1]={0},s[64]={0};
    TWangStr key={k,32,32,0,NULL},message={m,0,0,0,NULL},signature={s,64,64,0,NULL};
    TWangStr forged=key;forged.owner=&key;denied(&forged,&message,&signature,"InvalidBytes");
    forged=key;forged.data=NULL;denied(&forged,&message,&signature,"InvalidBytes");
    forged=key;forged.owner_len=1;denied(&forged,&message,&signature,"InvalidBytes");
    forged=key;forged.cap=31;denied(&forged,&message,&signature,"InvalidBytes");
    denied(NULL,&message,&signature,"InvalidBytes");
    forged=key;forged.len=31;denied(&forged,&message,&signature,"InvalidPublicKeyLength");
    forged=signature;forged.len=63;denied(&key,&message,&forged,"InvalidSignatureLength");
    // Only logical descriptor size; provider must not read this single-byte allocation.
    forged=message;forged.len=1048577;forged.cap=1048577;denied(&key,&forged,&signature,"MessageTooLarge");
    key.owner=&key;signature.owner=&signature;
    assert(wang_crypto_verify_ed25519((int64_t)(intptr_t)&key,(int64_t)(intptr_t)&message,(int64_t)(intptr_t)&signature)==7&&tag==0&&payload==1&&calls==1);
    return 0;
}
