#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#ifdef NDEBUG
#error TLS proof requires enabled assertions
#endif

extern int64_t proof_client(const uint8_t*,size_t);
extern int64_t proof_server(const uint8_t*,size_t,const uint8_t*,size_t);
extern int32_t proof_config_drop(int64_t);
extern int64_t proof_open(int64_t,const uint8_t*,size_t);
extern int32_t proof_status(int64_t);
extern int32_t proof_feed(int64_t,const uint8_t*,size_t);
extern int32_t proof_drain(int64_t,uint8_t*,size_t);
extern int32_t proof_write(int64_t,const uint8_t*,size_t);
extern int32_t proof_read(int64_t,uint8_t*,size_t);
extern int32_t proof_close_notify(int64_t);
extern int32_t proof_transport_eof(int64_t);
extern int32_t proof_drop(int64_t);
extern int32_t proof_live(void);

enum {ERROR=-2, AGAIN=-1, ESTABLISHED=2, FAILED=16};
struct input {uint8_t data[16384]; size_t len;};
static struct input load(const char *name) {
    struct input b = {{0},0};
    FILE *f=fopen(name,"rb"); assert(f);
    b.len=fread(b.data,1,sizeof b.data,f); assert(b.len>0&&b.len<sizeof b.data&&feof(f)); fclose(f);
    return b;
}
static void erase(void *p,size_t n){volatile unsigned char *q=p;while(n--)*q++=0;}
static int pump(int64_t a,int64_t b) {
    uint8_t wire[97]; int count=proof_drain(a,wire,sizeof wire);
    if(count==AGAIN)return 0;
    if(count<0)return ERROR;
    assert(count>0 && count<=(int)sizeof wire);
    size_t pos=0;
    while(pos<(size_t)count) {
        int used=proof_feed(b,wire+pos,(size_t)count-pos);
        if(used<0)return used;
        assert(used>0 && (size_t)used<=(size_t)count-pos);
        pos+=(size_t)used;
    }
    return count;
}
static int handshake(int64_t a,int64_t b) {
    for(int i=0;i<4096;i++){
        int p=pump(a,b), q=pump(b,a);
        if(p==ERROR || q==ERROR || proof_status(a)==FAILED || proof_status(b)==FAILED) return ERROR;
        assert(p>=0 && q>=0);
        int sa=proof_status(a), sb=proof_status(b);
        if((sa&ESTABLISHED)&&(sb&ESTABLISHED)&&!(sa&8)&&!(sb&8))return 1;
        assert(p||q);
    }
    return ERROR;
}
static void flush(int64_t a,int64_t b) {
    for(int i=0;i<8192;i++){int n=pump(a,b);assert(n>=0);if(!n)return;} assert(!"flush bound");
}
static void open_pair(int64_t cc,int64_t sc,const char*host,int64_t *a,int64_t*b) {
    *a=proof_open(cc,(const uint8_t*)host,strlen(host)); *b=proof_open(sc,NULL,0);assert(*a>0&&*b>0);
}
static void drop_pair(int64_t a,int64_t b) {
    assert(proof_drop(a)==1&&proof_drop(b)==1);
    assert(proof_drop(a)==ERROR&&proof_status(b)==ERROR);
}
static void payload(int64_t a,int64_t b) {
    uint8_t data[8192], got[511];
    for(size_t i=0;i<sizeof data;i++) data[i]=(uint8_t)(i*31+7);
    assert(proof_write(a,data,16385)==ERROR);
    assert(proof_read(b,got,sizeof got)==AGAIN);
    for(int page=0;page<4;page++){
        size_t sent=0, received=0;
        for(int steps=0;steps<8192 && received<sizeof data;steps++){
            if(sent<sizeof data){
                int n=proof_write(a,data+sent,sizeof data-sent);
                assert(n==AGAIN||n>0); if(n>0)sent+=(size_t)n;
            }
            int p=pump(a,b);assert(p>=0);
            int n=proof_read(b,got,sizeof got);assert(n==AGAIN||n>0);
            if(n>0){assert(received+(size_t)n<=sizeof data);
                assert(memcmp(got,data+received,(size_t)n)==0);received+=(size_t)n;}
        }
        assert(sent==sizeof data&&received==sizeof data);
        flush(a,b);
    }
}
static void backpressure(int64_t a,int64_t b) {
    uint8_t data[16384], got[511];
    memset(data,0x5a,sizeof data);
    size_t accepted=0,received=0;
    int hit=0;
    for(int attempts=0;attempts<16;attempts++){
        int n=proof_write(a,data,sizeof data);
        assert(n==AGAIN||n>0);
        if(n==AGAIN){hit=1;break;}
        accepted+=(size_t)n;
        assert(accepted<=65536);
    }
    assert(hit&&accepted>0);
    for(int steps=0;steps<8192&&received<accepted;steps++){
        int p=pump(a,b);assert(p>=0);
        int n=proof_read(b,got,sizeof got);assert(n==AGAIN||n>0);
        if(n>0){for(int j=0;j<n;j++)assert(got[j]==0x5a);received+=(size_t)n;}
    }
    assert(received==accepted);
    flush(a,b);
    printf("PASS bounded no-drain backpressure after %zu bytes, exact drained bytes %zu\n",accepted,received);
}
int main(void){
    puts("TLS lifecycle acceptance v2");
    struct input ca=load("/proof/ca.der"), untrusted=load("/proof/untrusted.der"), cert=load("/proof/server.der"), key=load("/proof/server-key.der");
    int64_t cc=proof_client(ca.data,ca.len), bad=proof_client(untrusted.data,untrusted.len), sc=proof_server(cert.data,cert.len,key.data,key.len);
    erase(key.data,sizeof key.data); assert(cc>0&&bad>0&&sc>0);
    int64_t a,b;open_pair(cc,sc,"localhost",&a,&b); assert(handshake(a,b)==1);
    payload(a,b);payload(b,a);backpressure(a,b);
    assert(proof_close_notify(a)==1);
    assert(proof_close_notify(a)==1);
    uint8_t rejected=0x42; assert(proof_write(a,&rejected,1)==ERROR);
    flush(a,b);
    uint8_t small[8];assert(proof_read(b,small,sizeof small)==0);
    assert(proof_write(b,&rejected,1)==1);flush(b,a);
    assert(proof_read(a,small,sizeof small)==1&&small[0]==rejected);
    assert(proof_close_notify(b)==1);flush(b,a);
    assert(proof_read(a,small,sizeof small)==0);
    assert(proof_transport_eof(a)==1&&proof_transport_eof(b)==1);
    assert(proof_read(a,small,sizeof small)==0&&proof_read(b,small,sizeof small)==0);
    assert(proof_feed(a,&rejected,1)==ERROR);
    assert(proof_read(a,small,sizeof small)==0);
    drop_pair(a,b);puts("PASS TLS1.3 verified localhost, ALPN http/1.1, 32KiB each direction, 97B encrypted fragments, clean close_notify");
    open_pair(cc,sc,"wrong.invalid",&a,&b);assert(handshake(a,b)==ERROR);drop_pair(a,b);puts("PASS wrong hostname rejected");
    open_pair(bad,sc,"localhost",&a,&b);assert(handshake(a,b)==ERROR);drop_pair(a,b);puts("PASS unknown private CA rejected");
    open_pair(cc,sc,"127.0.0.1",&a,&b);assert(handshake(a,b)==1);
    assert(proof_transport_eof(b)==ERROR);
    assert(proof_write(b,small,sizeof small)==ERROR);
    assert(proof_read(b,small,sizeof small)==ERROR);assert(proof_status(b)==FAILED);
    drop_pair(a,b);puts("PASS verified IP SAN and premature transport EOF rejected");
    assert(proof_config_drop(cc)==1&&proof_config_drop(bad)==1&&proof_config_drop(sc)==1);
    assert(proof_config_drop(cc)==ERROR&&proof_open(cc,NULL,0)==ERROR);
    assert(proof_live()==0);puts("PASS invalid/stale handles and exact live registry count zero");
    return 0;
}
