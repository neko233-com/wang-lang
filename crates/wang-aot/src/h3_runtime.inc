/* Native standalone H3 typed owned-window boundary. No host pointer escapes
 * checked call; Rust adapter owns its bounded copies and runtime lifetime. */
extern int64_t wang_h3_listen(const uint8_t *, int32_t, const uint8_t *, int32_t, const uint8_t *, int32_t);
extern int64_t wang_h3_connect(const uint8_t *, int32_t, const uint8_t *, int32_t, const uint8_t *, int32_t);
extern int32_t wang_h3_drive(int64_t,int32_t);
extern int32_t wang_h3_status(int64_t);
extern int32_t wang_h3_local_addr(int64_t,uint8_t *,int32_t);
extern int32_t wang_h3_next_event(int64_t,uint8_t *,int32_t);
extern int64_t wang_h3_request(int64_t,int64_t,const uint8_t *,int32_t,int32_t);
extern int32_t wang_h3_response(int64_t,int64_t,const uint8_t *,int32_t,int32_t);
extern int32_t wang_h3_data(int64_t,int64_t,const uint8_t *,int32_t,int32_t);
extern int32_t wang_h3_trailers(int64_t,int64_t,const uint8_t *,int32_t);
extern int32_t wang_h3_consume(int64_t,int64_t,int32_t);
extern int32_t wang_h3_cancel(int64_t,int64_t);
extern int32_t wang_h3_close_connection(int64_t,int64_t);
extern int32_t wang_h3_close(int64_t);

static int wang_h3_window(int64_t descriptor,int64_t offset,int64_t length,int64_t limit,
                          int writable,uint8_t **out) {
    TWangStr *b=(TWangStr *)(intptr_t)descriptor;
    if(!b||(b->owner&&b->owner!=b)||(writable&&b->owner!=b)||b->len>b->cap||
       offset<0||length<0||length>limit||(writable&&length==0)||
       (uint64_t)offset>b->len||(uint64_t)length>b->len-(uint64_t)offset||
       (!b->data&&(b->len||b->cap||length)))return 0;
    *out=length?(uint8_t *)b->data+offset:NULL;return 1;
}
static int wang_h3_whole(int64_t descriptor,int limit,int text,uint8_t **out,int32_t *len){
    TWangStr *b=(TWangStr *)(intptr_t)descriptor;
    if(!b||b->len==0||b->len>(size_t)limit||(text&&b->owner))return 0;
    if(!wang_h3_window(descriptor,0,(int64_t)b->len,limit,0,out))return 0;
    *len=(int32_t)b->len;return 1;
}
static int wang_h3_bool(int64_t n){return n==0||n==1;}
int64_t wang_h3_op(int64_t op,int64_t a,int64_t b,int64_t c,int64_t d,int64_t e,int64_t f){
    uint8_t *p=NULL,*q=NULL,*r=NULL;int32_t pn=0,qn=0,rn=0;
    if(op==0||op==1){
        if(!wang_h3_whole(a,16384,0,&p,&pn)||!wang_h3_whole(b,op==0?16384:253,op==1,&q,&qn)||!wang_h3_whole(c,32,1,&r,&rn))return -2;
        return op==0?wang_h3_listen(p,pn,q,qn,r,rn):wang_h3_connect(p,pn,q,qn,r,rn);
    }
    if(a<=0)return -2;
    switch(op){
        case 2: return b>=0&&b<=5?wang_h3_drive(a,(int32_t)b):-2;
        case 3: return wang_h3_status(a);
        case 4: case 5:
            if(!wang_h3_window(b,c,d,op==4?64:16416,1,&p))return -2;
            return op==4?wang_h3_local_addr(a,p,(int32_t)d):wang_h3_next_event(a,p,(int32_t)d);
        case 6: case 7: case 8: case 9:
            if(b<=0||(op!=9&&!wang_h3_bool(f))||!wang_h3_window(c,d,e,op==8?8192:16384,0,&p))return -2;
            if(op==6)return wang_h3_request(a,b,p,(int32_t)e,(int32_t)f);
            if(op==7)return wang_h3_response(a,b,p,(int32_t)e,(int32_t)f);
            if(op==8)return wang_h3_data(a,b,p,(int32_t)e,(int32_t)f);
            return wang_h3_trailers(a,b,p,(int32_t)e);
        case 10: return b>0&&c>0&&c<=INT32_MAX?wang_h3_consume(a,b,(int32_t)c):-2;
        case 11: return b>0?wang_h3_cancel(a,b):-2;
        case 12: return b>0?wang_h3_close_connection(a,b):-2;
        case 13: return wang_h3_close(a);
        default:return -2;
    }
}


#ifdef WANG_H3_DRAIN
/* Optional distinct symbol: existing standalone H3 imports/archives do not
 * need the drain export unless caller explicitly requests GOAWAY. */
extern int32_t wang_h3_begin_drain(int64_t);
int64_t wang_h3_drain_op(int64_t op,int64_t a,int64_t b,int64_t c,int64_t d,int64_t e,int64_t f){
    (void)b;(void)c;(void)d;(void)e;(void)f;
    return op==14&&a>0?wang_h3_begin_drain(a):-2;
}
#endif
