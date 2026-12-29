#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <assert.h>
#ifdef NDEBUG
#error raw TLS proof requires assertions
#endif
#define WANG_TLS_RAW 1
typedef struct TWangStr { char *data; size_t len, cap, owner_len; struct TWangStr *owner; } TWangStr;
#include "tls_runtime.inc"
extern int64_t proof_raw_server(const uint8_t *, size_t, const uint8_t *, size_t);
extern int32_t proof_live(void);
struct blob { unsigned char data[16384]; size_t size; };
static struct blob load(const char *name) {
    struct blob b={{0},0}; FILE *f=fopen(name,"rb"); assert(f);
    b.size=fread(b.data,1,sizeof b.data,f); assert(b.size>0&&b.size<sizeof b.data&&feof(f)); fclose(f); return b;
}
static int64_t raw(struct blob *b) {
    TWangStr owner={(char*)b->data,b->size,b->size,0,NULL};
    assert(wang_tls_raw_config(0)==-2);
    TWangStr view=owner;view.owner=&owner;
    assert(wang_tls_raw_config((intptr_t)&view)==-2);
    return wang_tls_raw_config((intptr_t)&owner);
}
static int move(int64_t a,int64_t b) {
    uint8_t wire[113]; int n=proof_drain(a,wire,sizeof wire);
    if(n==-1)return 0;if(n<0)return -1;
    for(int p=0;p<n;){int k=proof_feed(b,wire+p,n-p); if(k<0)return -1;assert(k>0&&k<=n-p);p+=k;}return n;
}
static int hand(int64_t a,int64_t b) {
    for(int i=0;i<4096;i++){
        int p=move(a,b),q=move(b,a);
        if(p<0||q<0)return 0;
        int sa=proof_status(a),sb=proof_status(b);
        if((sa&16)||(sb&16))return 0;
        if((sa&2)&&(sb&2)&&!(sa&8)&&!(sb&8))return 1;
        assert(p||q);
    }return 0;
}
static void pair(int64_t cc,int64_t sc,const char *name,int expected) {
    int64_t a=proof_open(cc,(const uint8_t*)name,strlen(name)),b=proof_open(sc,NULL,0);assert(a>0&&b>0);
    assert(hand(a,b)==expected);
    if(expected){ const uint8_t data[]={0x00,0xff,0x61};uint8_t result[3]={0};
        assert(proof_write(a,data,3)==3);
        int out=-1;
        for(int i=0;i<128&&out==-1;i++){assert(move(a,b)>=0);out=proof_read(b,result,3);}
        assert(out==3&&memcmp(data,result,3)==0);
    }
    assert(proof_drop(a)==1&&proof_drop(b)==1);
}
int main(void) {
    struct blob ca=load("/proof/ca.der"),bad=load("/proof/untrusted.der"),cert=load("/proof/server.der"),key=load("/proof/server-key.der");
    int64_t cc=raw(&ca),bc=raw(&bad),sc=proof_raw_server(cert.data,cert.size,key.data,key.size);
    int64_t hc=proof_client(ca.data,ca.size),hs=proof_server(cert.data,cert.size,key.data,key.size);
    assert(cc>0&&bc>0&&sc>0&&hc>0&&hs>0);
    pair(cc,sc,"localhost",1);
    pair(cc,sc,"127.0.0.1",1);
    pair(bc,sc,"localhost",0);
    pair(cc,sc,"wrong.invalid",0);
    pair(cc,hs,"localhost",0);
    pair(hc,sc,"localhost",0);
    pair(hc,hs,"localhost",1);
    assert(proof_config_drop(cc)==1&&proof_config_drop(bc)==1&&proof_config_drop(sc)==1&&proof_config_drop(hc)==1&&proof_config_drop(hs)==1);
    assert(proof_live()==0);
    puts("raw TLS exact no-ALPN, verified name/CA, incompatible HTTP ALPN rejection, HTTP default unchanged, zero live handles PASS");
}
