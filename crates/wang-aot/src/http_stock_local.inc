/* Private opt-in native HTTP profile only. Included after the exact runtime
 * string/JSON helpers by a future separately signed producer, never old stock
 * assets. Typed ABI: URL, exact port, canonical DER hex (empty for plain),
 * timeout milliseconds and response byte limit. No arbitrary Any/options. */
_Static_assert(sizeof(unsigned short)==2 && (unsigned short)65535u==65535u, "private HTTP ABI requires unsigned 16-bit port");
extern uint32_t wang_http_provider_version_v1(void);
extern uint64_t wang_http_begin_v1(const uint8_t *,uint64_t,unsigned short,const uint8_t *,uint64_t,uint32_t,uint32_t);
extern uint64_t wang_http_result_size_v1(uint64_t);
extern uint32_t wang_http_result_copy_v1(uint64_t,uint64_t,uint8_t *,uint64_t);
extern uint32_t wang_http_result_drop_v1(uint64_t);
static int t_http_local_str(const TWangStr *s,uint64_t cap) {
    return s && s->data && !s->owner && s->owner_len==0 && s->len<=s->cap && s->len<=cap;
}
static int t_http_local_hex(unsigned char ch) {
    if (ch>='0' && ch<='9') return ch-'0';
    if (ch>='a' && ch<='f') return ch-'a'+10;
    return -1;
}
static int64_t t_http_local_fail(void) {
    const char msg[]="private local HTTP profile refused";
    wang_fail(msg,sizeof(msg)-1);
    return 0;
}
int64_t wang_http_fetch_h1_checked(int64_t url_h,int64_t port,int64_t ca_hex_h,int64_t timeout,int64_t limit) {
    const TWangStr *url=(const TWangStr*)(intptr_t)url_h;
    const TWangStr *hex=(const TWangStr*)(intptr_t)ca_hex_h;
    if (wang_http_provider_version_v1()!=1 || !t_http_local_str(url,2048) || !url->len ||
        !t_http_local_str(hex,32768) || (hex->len & 1) || port<1 || port>65535 ||
        timeout<1 || timeout>60000 || limit<1 || limit>4194304) return t_http_local_fail();
    uint8_t der[16384];
    uint64_t n=hex->len/2;
    for (uint64_t i=0;i<n;++i) {
        int a=t_http_local_hex((unsigned char)hex->data[2*i]), b=t_http_local_hex((unsigned char)hex->data[2*i+1]);
        if (a<0 || b<0) return t_http_local_fail();
        der[i]=(uint8_t)(a*16+b);
    }
    uint64_t token=wang_http_begin_v1((const uint8_t*)url->data,url->len,(unsigned short)port,
        n?der:0,n,(uint32_t)timeout,(uint32_t)limit);
    if (!token) return t_http_local_fail();
    uint64_t size=wang_http_result_size_v1(token);
    if (!size || size>6u*(4194304u+65536u)+8192u) {
        (void)wang_http_result_drop_v1(token); return t_http_local_fail();
    }
    TWangStr *wire=t_wstr_new(0,(int64_t)size);
    if (!wire) { (void)wang_http_result_drop_v1(token); return t_http_local_fail(); }
    uint32_t copied=wang_http_result_copy_v1(token,0,(uint8_t*)wire->data,size);
    uint32_t retired=wang_http_result_drop_v1(token);
    if (copied!=1 || retired!=1) { t_drop_owned_string(wire); return t_http_local_fail(); }
    // Result token is already retired before parsing or publishing JSON.
    int64_t result=wang_json_parse((int64_t)(intptr_t)wire);
    t_drop_owned_string(wire);
    return result;
}
