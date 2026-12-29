/* Bounded process-owned SHA-256 sessions. The compression primitive is
 * the existing t_sha256_compress. No new cryptographic algorithm, file
 * permission, external provider, pointer handle or replay. */
#define T_SHA_STREAM_CAP 64
#define T_SHA_STREAM_TOTAL (1LL<<40)
#define T_SHA_STREAM_WINDOW (1LL<<20)
#define T_SHA_STREAM_FIRST (1LL<<59)
#define T_SHA_STREAM_LIMIT (1LL<<60)
typedef struct {int64_t id,expected,accepted;uint32_t h[8];unsigned pending;unsigned char block[64];} TShaStream;
static TShaStream t_sha_streams[T_SHA_STREAM_CAP];
static int64_t t_sha_stream_next=T_SHA_STREAM_FIRST;
static volatile int64_t t_sha_stream_guard;
static void t_sha_stream_enter(void){
#if defined(_MSC_VER)
    while(_InterlockedCompareExchange64(&t_sha_stream_guard,1,0)!=0){}
#else
    while(__sync_lock_test_and_set(&t_sha_stream_guard,1)!=0){}
#endif
}
static void t_sha_stream_leave(void){
#if defined(_MSC_VER)
    _InterlockedExchange64(&t_sha_stream_guard,0);
#else
    __sync_lock_release(&t_sha_stream_guard);
#endif
}
static TShaStream *t_sha_stream_find(int64_t id){if(id<T_SHA_STREAM_FIRST||id>=T_SHA_STREAM_LIMIT)return 0;for(int i=0;i<T_SHA_STREAM_CAP;i++)if(t_sha_streams[i].id==id)return &t_sha_streams[i];return 0;}
static void t_sha_stream_clear(TShaStream *s){unsigned char *p=(unsigned char*)s;for(unsigned i=0;i<sizeof(*s);i++)p[i]=0;}
static slot_t t_sha_stream_call(int64_t op,slot_t a,slot_t b,slot_t c){
    t_sha_stream_enter();
    if(op==T_SYS_SHA256_BEGIN){
        int64_t total=(int64_t)a;if(total<0||total>T_SHA_STREAM_TOTAL){t_sha_stream_leave();return t_fs_range_error("InvalidRange");}
        TShaStream *s=0;for(int i=0;i<T_SHA_STREAM_CAP;i++)if(!t_sha_streams[i].id){s=&t_sha_streams[i];break;}
        if(!s||t_sha_stream_next>=T_SHA_STREAM_LIMIT){t_sha_stream_leave();return t_fs_range_error("CapacityExceeded");}
        const uint32_t iv[8]={0x6a09e667,0xbb67ae85,0x3c6ef372,0xa54ff53a,0x510e527f,0x9b05688c,0x1f83d9ab,0x5be0cd19};
        t_sha_stream_clear(s);s->id=t_sha_stream_next++;s->expected=total;for(unsigned i=0;i<8;i++)s->h[i]=iv[i];int64_t id=s->id;
        t_sha_stream_leave();return wang_result_new(0,(slot_t)id);
    }
    TShaStream *s=t_sha_stream_find((int64_t)a);if(!s){t_sha_stream_leave();return t_fs_range_error("InvalidHandle");}
    if(op==T_SYS_SHA256_ABORT){t_sha_stream_clear(s);t_sha_stream_leave();return wang_result_new(0,(slot_t)1);}
    if(op==T_SYS_SHA256_APPEND){
        TWangStr *value=(TWangStr*)(intptr_t)c;int64_t offset=(int64_t)b;
        if(!value||!value->data||!value->len||value->len>T_SHA_STREAM_WINDOW||offset!=s->accepted||offset<0||value->len>(uint64_t)(s->expected-s->accepted)){t_sha_stream_leave();return t_fs_range_error("InvalidRange");}
        const unsigned char *p=(const unsigned char*)value->data;uint64_t n=value->len;
        if(s->pending){uint64_t take=64-s->pending;if(take>n)take=n;for(uint64_t i=0;i<take;i++)s->block[s->pending+i]=p[i];s->pending+=(unsigned)take;p+=take;n-=take;if(s->pending==64){t_sha256_compress(s->h,s->block);s->pending=0;}}
        while(n>=64){t_sha256_compress(s->h,p);p+=64;n-=64;}
        if(n){for(uint64_t i=0;i<n;i++)s->block[i]=p[i];s->pending=(unsigned)n;}
        s->accepted+=(int64_t)value->len;int64_t next=s->accepted;t_sha_stream_leave();return wang_result_new(0,(slot_t)next);
    }
    if(op==T_SYS_SHA256_FINISH){
        if(s->accepted!=s->expected){t_sha_stream_clear(s);t_sha_stream_leave();return t_fs_range_error("Incomplete");}
        uint64_t bits=(uint64_t)s->accepted*8;unsigned rem=s->pending;unsigned char out[32];char text[65];s->block[rem]=0x80;for(unsigned i=rem+1;i<64;i++)s->block[i]=0;
        if(rem>=56){t_sha256_compress(s->h,s->block);for(unsigned i=0;i<56;i++)s->block[i]=0;}
        for(unsigned i=0;i<8;i++)s->block[56+i]=(unsigned char)(bits>>(56-8*i));t_sha256_compress(s->h,s->block);
        for(unsigned i=0;i<8;i++)for(unsigned j=0;j<4;j++)out[4*i+j]=(unsigned char)(s->h[i]>>(24-8*j));
        t_sha_stream_clear(s);t_sha_stream_leave();t_to_hex(out,32,text);
        TWangStr *result=t_wstr_new(text,64);if(!result)return t_fs_range_error("IoError");
        return wang_result_new(0,(slot_t)(intptr_t)result);
    }
    t_sha_stream_leave();return t_fs_range_error("Unsupported");
}
