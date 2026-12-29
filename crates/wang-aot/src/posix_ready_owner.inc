/* Persistent Linux x64 readiness owner. Requires the existing POSIX logical
 * socket registry guard and one backreference per PxSocket; Linux only.
 * All kernel control and owner/slot state under pn_guard; wait holds only
 * owner lease, never keeps stale socket descriptors or pointers pinned. */
#include <sys/epoll.h>
#include <sys/eventfd.h>
#include <time.h>
#include <stdint.h>
#include <limits.h>
#include <stdlib.h>
#include <unistd.h>

#define PNR_LIMIT 256U
#define PNR_OWNERS 16U
#define PNR_OWNER_BASE (INT64_C(1) << 61)
enum PnrError { PNR_OK, PNR_INVALID_CAPACITY, PNR_CAPACITY_EXCEEDED, PNR_IO_ERROR };
typedef struct PxReadySlot {
    PxSocket *socket;
    int64_t id;
    uint64_t token;
    unsigned interest;
} PxReadySlot;
typedef struct PxReadyOwner {
    int64_t id;
    int epfd, wakefd;
    unsigned capacity;
    unsigned waiting, removed, failed, wake_pending;
    uint64_t generation;
    uint64_t invalid[4];
    PxReadySlot slots[PNR_LIMIT];
} PxReadyOwner;
typedef struct PxReadyRecord {
    unsigned slot, mask;
    int64_t id;
} PxReadyRecord;
static PxReadyOwner *pnr_owners[PNR_OWNERS];
static int64_t pnr_next;

static PxReadyOwner *pnr_find_locked(int64_t id) {
    if (id < PNR_OWNER_BASE) return NULL;
    for (unsigned i = 0; i < PNR_OWNERS; ++i)
        if (pnr_owners[i] && !pnr_owners[i]->removed && pnr_owners[i]->id == id) return pnr_owners[i];
    return NULL;
}
static int pnr_ctl(int fd, int op, int socket, uint64_t token, unsigned interest) {
    struct epoll_event event = {0};
    if (interest & 1U) event.events |= EPOLLIN;
    if (interest & 2U) event.events |= EPOLLOUT;
    event.data.u64 = token;
    int rc;
    do { rc = epoll_ctl(fd, op, socket, op==EPOLL_CTL_DEL ? NULL : &event); } while (rc < 0 && errno == EINTR);
    return rc;
}
static void pnr_clear_invalid(PxReadyOwner *o, unsigned slot) {
    o->invalid[slot / 64U] &= ~(UINT64_C(1) << (slot % 64U));
}
static int pnr_has_invalid(const PxReadyOwner *o) {
    return (o->invalid[0] | o->invalid[1] | o->invalid[2] | o->invalid[3]) != 0;
}
static void pnr_unlink_slot_locked(PxReadyOwner *o, unsigned slot) {
    PxReadySlot *s = &o->slots[slot];
    if (s->socket && s->socket->ready_owner == o && s->socket->ready_slot == slot) {
        s->socket->ready_owner = NULL;
        s->socket->ready_slot = 0;
    }
    *s = (PxReadySlot){0};
    pnr_clear_invalid(o, slot);
}
static void pnr_unlink_all_locked(PxReadyOwner *o) {
    if (!o->removed && !o->failed) return;
    // epfd is closed only when no waiter remains. No active pointer survives
    // while a failed/removed owner is waiting; stale epoll events ignored.
    for (unsigned i = 0; i < o->capacity; ++i) pnr_unlink_slot_locked(o,i);
}
static void pnr_close_fds_locked(PxReadyOwner *o) {
    if (o->epfd >= 0) { close(o->epfd); o->epfd = -1; }
    if (o->wakefd >= 0) { close(o->wakefd); o->wakefd = -1; }
    o->wake_pending = 0;
}
static int pnr_wake_locked(PxReadyOwner *o) {
    if (!o->waiting || o->wake_pending) return 1;
    uint64_t one = 1; ssize_t n;
    do { n = write(o->wakefd, &one, sizeof(one)); } while (n < 0 && errno == EINTR);
    if (n == (ssize_t)sizeof(one) || (n < 0 && errno == EAGAIN)) { o->wake_pending = 1; return 1; }
    return 0;
}
static int pnr_drain_locked(PxReadyOwner *o) {
    if (!o->wake_pending) return 1;
    uint64_t value; ssize_t n;
    do { n = read(o->wakefd,&value,sizeof(value)); } while(n < 0 && errno == EINTR);
    if (n == (ssize_t)sizeof(value) || (n < 0 && errno == EAGAIN)) { o->wake_pending = 0; return 1; }
    return 0;
}
static void pnr_fail_locked(PxReadyOwner *o) {
    o->failed = 1;
    pnr_unlink_all_locked(o);
    if (o->waiting) (void)pnr_wake_locked(o); // even failed wake has max1s wait
    else pnr_close_fds_locked(o);
}
static int pnr_valid_socket(PxSocket *s, unsigned interest) {
    return pn_poll_valid(s,interest,0) && s->nonblocking && !s->removed;
}

static int64_t pnr_create(int32_t capacity, enum PnrError *error) {
    *error = PNR_INVALID_CAPACITY;
    if(capacity < 1 || capacity > (int32_t)PNR_LIMIT) return -2;
    *error = PNR_IO_ERROR;
    pthread_mutex_lock(&pn_guard);
    unsigned i=0;
    while(i<PNR_OWNERS && pnr_owners[i]) ++i;
    if(i==PNR_OWNERS || pnr_next>=PNR_OWNER_BASE-1) {
        pthread_mutex_unlock(&pn_guard);*error=PNR_CAPACITY_EXCEEDED;return -2;
    }
    PxReadyOwner *o = calloc(1,sizeof(*o));
    if(!o){pthread_mutex_unlock(&pn_guard);return -2;}
    o->epfd = epoll_create1(EPOLL_CLOEXEC);
    o->wakefd = eventfd(0,EFD_CLOEXEC|EFD_NONBLOCK);
    if(o->epfd<0 || o->wakefd<0 || pnr_ctl(o->epfd,EPOLL_CTL_ADD,o->wakefd,0,1)) {
        pnr_close_fds_locked(o);free(o);pthread_mutex_unlock(&pn_guard);return -2;
    }
    int64_t id=PNR_OWNER_BASE + ++pnr_next;
    o->id=id;o->capacity=(unsigned)capacity;pnr_owners[i]=o;
    pthread_mutex_unlock(&pn_guard);
    *error=PNR_OK;return id;
}
static int pnr_set(int64_t owner, int32_t index, int64_t socket, int32_t interest) {
    pthread_mutex_lock(&pn_guard);
    int result=-2;
    PxReadyOwner *o=pnr_find_locked(owner);
    if(!o || o->waiting || o->removed || o->failed || index<0 || (unsigned)index>=o->capacity) goto done;
    unsigned i=(unsigned)index;
    PxReadySlot *slot=&o->slots[i];
    if(socket==0 && interest==0){
        if(slot->socket && pnr_ctl(o->epfd,EPOLL_CTL_DEL,slot->socket->fd,0,0)<0){pnr_fail_locked(o);goto done;}
        pnr_unlink_slot_locked(o,i);result=1;goto done;
    }
    if(socket<=0 || !interest || (interest & ~3)) goto done;
    PxSocket *s=pn_find_locked(socket);
    if(!pnr_valid_socket(s,(unsigned)interest)) goto done;
    if(s->ready_owner && (s->ready_owner!=o || s->ready_slot!=i || slot->socket!=s)) goto done;
    if(slot->socket==s && slot->interest==(unsigned)interest){result=1;goto done;}
    if(o->generation>=(UINT64_MAX>>8)){pnr_fail_locked(o);goto done;}
    uint64_t token=(++o->generation<<8)|i;
    if(slot->socket==s){
        if(pnr_ctl(o->epfd,EPOLL_CTL_MOD,s->fd,token,(unsigned)interest)<0){pnr_fail_locked(o);goto done;}
    }else{
        // Add before deleting the prior slot. An unsuccessful ADD preserves
        // the old registration; if DEL fails after add, retire owner closed.
        if(pnr_ctl(o->epfd,EPOLL_CTL_ADD,s->fd,token,(unsigned)interest)<0) goto done;
        if(slot->socket && pnr_ctl(o->epfd,EPOLL_CTL_DEL,slot->socket->fd,0,0)<0){pnr_fail_locked(o);goto done;}
        pnr_unlink_slot_locked(o,i);
        s->ready_owner=o;s->ready_slot=i;
    }
    *slot=(PxReadySlot){s,socket,token,(unsigned)interest};
    result=1;
done:
    pthread_mutex_unlock(&pn_guard);return result;
}
/* Called only under pn_guard, before actual descriptor close/detach free. */
static void pn_ready_socket_closed_locked(PxSocket *socket) {
    PxReadyOwner *o=socket->ready_owner;
    if(!o)return;
    unsigned slot=socket->ready_slot;
    if(slot>=o->capacity || o->slots[slot].socket!=socket){
        socket->ready_owner=NULL;socket->ready_slot=0;pnr_fail_locked(o);return;
    }
    int64_t id=socket->id;
    if(pnr_ctl(o->epfd,EPOLL_CTL_DEL,socket->fd,0,0)<0){pnr_fail_locked(o);return;}
    pnr_unlink_slot_locked(o,slot);
    o->slots[slot].id=id;
    o->invalid[slot/64U]|=UINT64_C(1)<<(slot%64U);
    if(!pnr_wake_locked(o))pnr_fail_locked(o);
}
static void pnr_dispose_locked(PxReadyOwner *o) {
    for(unsigned i=0;i<PNR_OWNERS;i++) if(pnr_owners[i]==o){pnr_owners[i]=NULL;break;}
    pnr_close_fds_locked(o);free(o);
}
static int pnr_close(int64_t id) {
    pthread_mutex_lock(&pn_guard);
    PxReadyOwner *o=pnr_find_locked(id);
    if(!o){pthread_mutex_unlock(&pn_guard);return -2;}
    o->removed=1;pnr_unlink_all_locked(o);
    if(o->waiting){(void)pnr_wake_locked(o);}
    else pnr_dispose_locked(o);
    pthread_mutex_unlock(&pn_guard);return 1;
}
static int64_t pnr_now_ms(void) {
    struct timespec t;
    if(clock_gettime(CLOCK_MONOTONIC,&t)<0 || t.tv_sec<0 || (uint64_t)t.tv_sec>(uint64_t)(INT64_MAX-1001)/1000U) return -1;
    return (int64_t)t.tv_sec*1000+t.tv_nsec/1000000;
}
static void pnr_le(unsigned char *out,uint64_t x,unsigned n){
    for(unsigned i=0;i<n;i++){out[i]=(unsigned char)(x&255U);x>>=8;}
}
static void pnr_records(unsigned char *out,const PxReadyRecord *r,unsigned n){
    for(unsigned i=0;i<n;i++){
        pnr_le(out+i*16,r[i].slot,4);pnr_le(out+i*16+4,r[i].mask,4);
        pnr_le(out+i*16+8,(uint64_t)r[i].id,8);
    }
}
/* Single waiter; compact output prefix. Only narrow runtime wrapper passes
 * an exact owned mutable Wang byte array, with checked physical length. */
static int pnr_wait(int64_t id,unsigned char *out,size_t length,int32_t timeout) {
    pthread_mutex_lock(&pn_guard);
    PxReadyOwner *o=pnr_find_locked(id);
    if(!o || o->waiting || o->failed || o->removed || !out || length!=(size_t)o->capacity*16U || timeout<0 || timeout>1000){
        pthread_mutex_unlock(&pn_guard);return -2;
    }
    if(!pnr_drain_locked(o)){pnr_fail_locked(o);pthread_mutex_unlock(&pn_guard);return -2;}
    int64_t start=pnr_now_ms();
    if(start<0){pthread_mutex_unlock(&pn_guard);return -2;}
    int64_t deadline=start+timeout;int result=-2;
    o->waiting=1;int epfd=o->epfd;
    for(;;){
        int64_t now=pnr_now_ms();
        if(now<0){pnr_fail_locked(o);break;}
        int wait=pnr_has_invalid(o)?0:(deadline<=now?0:(int)(deadline-now));
        pthread_mutex_unlock(&pn_guard);
        struct epoll_event events[PNR_LIMIT+1];
        int n=epoll_wait(epfd,events,(int)o->capacity+1,wait), os_error=errno;
        pthread_mutex_lock(&pn_guard);
        if(o->removed || o->failed) break;
        if(n<0 && os_error!=EINTR){pnr_fail_locked(o);break;}
        if(!pnr_drain_locked(o)){pnr_fail_locked(o);break;}
        PxReadyRecord ready[PNR_LIMIT];unsigned short indices[PNR_LIMIT]={0};unsigned used=0;
        for(unsigned word=0;word<4;word++){
            uint64_t bits=o->invalid[word];
            while(bits){
                unsigned bit=(unsigned)__builtin_ctzll(bits);bits&=bits-1;
                unsigned slot=word*64+bit;
                ready[used]=(PxReadyRecord){slot,16U,o->slots[slot].id};indices[slot]=(unsigned short)(++used);
                pnr_unlink_slot_locked(o,slot);
            }
        }
        for(int j=0;j<n;j++){
            uint64_t token=events[j].data.u64;
            if(!token)continue;
            unsigned slot=(unsigned)(token&255U);
            if(slot>=o->capacity)continue;
            PxReadySlot *r=&o->slots[slot];
            if(r->token!=token || !r->socket)continue;
            PxSocket *s=pn_find_locked(r->id);
            if(!s || s!=r->socket || s->ready_owner!=o || s->ready_slot!=slot){pnr_fail_locked(o);break;}
            unsigned mask=0;
            if(!pnr_valid_socket(s,r->interest)){
                if(pnr_ctl(o->epfd,EPOLL_CTL_DEL,s->fd,0,0)<0){pnr_fail_locked(o);break;}
                int64_t old_id=r->id;pnr_unlink_slot_locked(o,slot);
                if(!indices[slot]){ready[used]=(PxReadyRecord){slot,16U,old_id};indices[slot]=(unsigned short)(++used);}
                continue;
            }
            if((events[j].events&EPOLLIN)&&(r->interest&1U))mask|=1;
            if((events[j].events&EPOLLOUT)&&(r->interest&2U))mask|=2;
            if(events[j].events&EPOLLHUP)mask|=4;
            if(events[j].events&EPOLLERR)mask|=8;
            if(!mask)continue;
            if(indices[slot])ready[indices[slot]-1U].mask|=mask;
            else {ready[used]=(PxReadyRecord){slot,mask,r->id};indices[slot]=(unsigned short)(++used);}
        }
        if(o->failed)break;
        if(used){pnr_records(out,ready,used);result=(int)used;break;}
        now=pnr_now_ms();
        if(now<0){pnr_fail_locked(o);break;}
        // EINTR or stale token/spurious wake does not shorten positive timeout.
        if(timeout==0||now>=deadline){result=0;break;}
    }
    o->waiting=0;
    if(o->removed) pnr_dispose_locked(o);
    else if(o->failed) pnr_close_fds_locked(o);
    pthread_mutex_unlock(&pn_guard);return result;
}
