#define _GNU_SOURCE
#include <assert.h>
#include <fcntl.h>
#include <pthread.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <unistd.h>
#include <errno.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <dirent.h>
#include <time.h>
#include <poll.h>
#include <signal.h>
typedef int64_t slot_t;
static slot_t pn_fail(const char *fmt, ...){(void)fmt;return -2;}
#include "../../src/posix_net_registry.inc"
static unsigned read32(const unsigned char *p){unsigned v=0;for(int i=3;i>=0;i--)v=v*256U+p[i];return v;}
static int64_t read64(const unsigned char *p){uint64_t v=0;for(int i=7;i>=0;i--)v=v*256U+p[i];return (int64_t)v;}
static void record(unsigned char *out,int count,unsigned slot,int64_t id,unsigned flags){
    int found=0;for(int i=0;i<count;i++,out+=16){if(read32(out)==slot){assert(read64(out+8)==id);assert((read32(out+4)&flags)==flags);found++;}} assert(found==1);
}
static int fd_count(void){
#if defined(__APPLE__)
    DIR *d=opendir("/dev/fd");
#else
    DIR *d=opendir("/proc/self/fd");
#endif
assert(d);int n=0;struct dirent *e;while((e=readdir(d)))if(strcmp(e->d_name,".")&&strcmp(e->d_name,".."))n++;closedir(d);return n;}
static int listener(struct sockaddr_in *addr){
    int fd=socket(AF_INET,SOCK_STREAM,0);assert(fd>=0);
    *addr=(struct sockaddr_in){.sin_family=AF_INET,.sin_addr.s_addr=htonl(INADDR_LOOPBACK)};
    assert(!bind(fd,(struct sockaddr *)addr,sizeof(*addr)));socklen_t n=sizeof(*addr);
    assert(!getsockname(fd,(struct sockaddr *)addr,&n));assert(!listen(fd,4));assert(!pn_set_mode(fd,1));return fd;
}
static int peer_connect(struct sockaddr_in *addr){int fd=socket(AF_INET,SOCK_STREAM,0);assert(fd>=0);assert(!connect(fd,(struct sockaddr*)addr,sizeof(*addr)));return fd;}
static int accept_ready(int listener_fd){
    struct pollfd p={listener_fd,POLLIN,0};
    for(int tries=0;tries<20;tries++){
        int ready=poll(&p,1,50);
        if(ready<0&&errno==EINTR)continue;
        if(ready>0){int s=accept(listener_fd,NULL,NULL);if(s>=0)return s;if(errno!=EAGAIN&&errno!=EWOULDBLOCK&&errno!=EINTR)break;}
    }
    return -1;
}
typedef struct Pair {int raw,tracked;int64_t id;} Pair;
static Pair make_pair_at(int desired){
    struct sockaddr_in addr;int l=listener(&addr),p=peer_connect(&addr);
    int s=accept_ready(l);assert(s>=0);close(l);assert(!pn_set_mode(s,1));
    if(desired>=0&&desired!=s){assert(fcntl(desired,F_GETFD)==-1&&errno==EBADF);
#if defined(__APPLE__)
        assert(dup2(s,desired)==desired);assert(!fcntl(desired,F_SETFD,FD_CLOEXEC));
#else
        assert(dup3(s,desired,O_CLOEXEC)==desired);
#endif
close(s);s=desired;}
    int64_t id=pn_register_checked(s,PX_STREAM,0);assert(id>0);return (Pair){p,s,id};
}
static Pair make_pair(void){return make_pair_at(-1);}
typedef struct Waiter {int64_t id;int timeout;int result;unsigned char bytes[16];int64_t elapsed;} Waiter;
static void *waiter(void *arg){Waiter *w=arg;int64_t start=pnr_now_ms();w->result=pnr_wait(w->id,w->bytes,sizeof(w->bytes),w->timeout?w->timeout:1000);w->elapsed=pnr_now_ms()-start;return NULL;}
static void wait_armed(int64_t owner){
    for(unsigned i=0;i<500;i++){pthread_mutex_lock(&pn_guard);PxReadyOwner *o=pnr_find_locked(owner);int active=o&&o->waiting;pthread_mutex_unlock(&pn_guard);if(active)return;usleep(1000);}assert(0);
}
static void harmless_signal(int signo){(void)signo;}
int main(void){
    int baseline=fd_count();enum PnrError e;
    assert(pnr_create(0,&e)==-2&&e==PNR_INVALID_CAPACITY);assert(pnr_create(257,&e)==-2&&e==PNR_INVALID_CAPACITY);
    int64_t o=pnr_create(2,&e);assert(o>PNR_OWNER_BASE&&e==PNR_OK);
    pthread_mutex_lock(&pn_guard);assert(fcntl(pnr_find_locked(o)->epfd,F_GETFD)&FD_CLOEXEC);pthread_mutex_unlock(&pn_guard);unsigned char b[32];memset(b,0xCC,sizeof(b));
    assert(pnr_wait(o,b,31,0)==-2&&pnr_wait(o,b,32,-1)==-2&&pnr_wait(o,b,32,1001)==-2);
    assert(pnr_wait(o,b,32,0)==0&&b[0]==0xcc);
    struct sockaddr_in addr;int l=listener(&addr);int64_t lid=pn_register_checked(l,PX_LISTENER,0);assert(lid>0);
    assert(pnr_set(o,0,lid,1)==1&&pnr_set(o,0,lid,1)==1&&pnr_set(o,1,lid,1)==-2);
    assert(pn_set_handle_mode(lid,0)==-2);
    int64_t t=pnr_now_ms();assert(pnr_wait(o,b,32,25)==0&&pnr_now_ms()-t>=20&&b[0]==0xcc);
    int raw=peer_connect(&addr);assert(pnr_wait(o,b,32,100)==1);record(b,1,0,lid,1);
    int s=accept_ready(l);assert(s>=0);assert(!pn_set_mode(s,1));int64_t sid=pn_register_checked(s,PX_STREAM,0);assert(sid>lid);
    Pair p=make_pair();assert(pnr_set(o,0,sid,1)==1&&pnr_set(o,1,p.id,1)==1);assert(pn_close(lid)==0);
    int64_t other=pnr_create(1,&e);assert(other>o&&pnr_set(other,0,p.id,1)==-2);
    int udp=socket(AF_INET,SOCK_DGRAM,0);assert(udp>=0&&!pn_set_mode(udp,1));int64_t uid=pn_register_checked(udp,PX_UDP,0);assert(uid>0&&pnr_set(other,0,uid,1)==-2);assert(!pn_close(uid));
    assert(send(raw,"A",1,0)==1&&send(p.raw,"B",1,0)==1);
    struct pollfd both[2]={{s,POLLIN,0},{p.tracked,POLLIN,0}};
    for(int retries=0;retries<100;retries++){if(poll(both,2,1)==2)break;usleep(1000);}
    assert((both[0].revents&POLLIN)&&(both[1].revents&POLLIN));
    assert(pnr_wait(o,b,32,100)==2);record(b,2,0,sid,1);record(b,2,1,p.id,1);
    char c;assert(recv(s,&c,1,0)==1&&c=='A');assert(recv(p.tracked,&c,1,0)==1&&c=='B');
    assert(pnr_set(o,0,sid,2)==1&&pnr_wait(o,b,32,100)==1);record(b,1,0,sid,2);
    assert(pnr_set(o,0,sid,3)==1&&pnr_set(o,1,0,0)==1&&pnr_set(o,1,0,0)==1);
    assert(send(raw,"M",1,0)==1);
    int merged=0;
    for(int tries=0;tries<100;tries++){
        assert(pnr_wait(o,b,32,10)==1);
        if((read32(b+4)&3)==3){merged=1;break;}usleep(1000);
    }
    assert(merged);record(b,1,0,sid,3);assert(recv(s,&c,1,0)==1&&c=='M');
    assert(pnr_set(o,0,sid,1)==1&&pnr_wait(o,b,32,0)==0);

    assert(shutdown(raw,SHUT_WR)==0&&pnr_wait(o,b,32,100)==1);record(b,1,0,sid,1);
    assert(recv(s,&c,1,0)==0&&send(s,"R",1,0)==1&&recv(raw,&c,1,0)==1&&c=='R');
    assert(!shutdown(s,SHUT_WR));int hup=0;
    for(int attempts=0;attempts<100;attempts++){
        assert(pnr_wait(o,b,32,10)==1);if(read32(b+4)&4U){hup=1;break;}usleep(1000);
    }
    assert(hup);record(b,1,0,sid,4);
    assert(pn_close(sid)==0&&pnr_wait(o,b,32,0)==1);record(b,1,0,sid,16);
    assert(pnr_wait(o,b,32,0)==0);close(raw);assert(pn_close(p.id)==0);close(p.raw);
    assert(pnr_close(o)==1&&pnr_close(other)==1&&pnr_close(o)==-2);
    struct sockaddr_in pending_addr;int pending_listener=listener(&pending_addr);
    int pending=socket(AF_INET,SOCK_STREAM,0);assert(pending>=0&&!pn_set_mode(pending,1));
    int connected=connect(pending,(struct sockaddr*)&pending_addr,sizeof(pending_addr));assert(!connected||(connected<0&&errno==EINPROGRESS));
    int64_t pending_id=pn_register_deadline(pending,PX_PENDING,0,pnr_now_ms()+1000);assert(pending_id>0);
    int64_t pending_owner=pnr_create(1,&e);assert(pnr_set(pending_owner,0,pending_id,1)==-2);assert(pnr_set(pending_owner,0,pending_id,2)==1);
    assert(pnr_wait(pending_owner,b,16,100)==1);record(b,1,0,pending_id,2);
    int so_error=-1;socklen_t error_len=sizeof(so_error);assert(!getsockopt(pending,SOL_SOCKET,SO_ERROR,&so_error,&error_len)&&!so_error);
    // Simulate the exact checked connect-finish kind update; the real Wang
    // TryTcpConnectFinish integration is a separate runtime gate.
    pthread_mutex_lock(&pn_guard);PxSocket *ps=pn_find_locked(pending_id);assert(ps&&ps->kind==PX_PENDING);ps->kind=PX_STREAM;pthread_mutex_unlock(&pn_guard);
    assert(pnr_set(pending_owner,0,pending_id,1)==1);int accepted=accept_ready(pending_listener);assert(accepted>=0);
    assert(send(accepted,"P",1,0)==1&&pnr_wait(pending_owner,b,16,100)==1);record(b,1,0,pending_id,1);
    assert(recv(pending,&c,1,0)==1&&c=='P');assert(pnr_close(pending_owner)==1&&!pn_close(pending_id));close(accepted);close(pending_listener);

    struct sigaction sa={0};sa.sa_handler=harmless_signal;assert(!sigemptyset(&sa.sa_mask));assert(!sigaction(SIGUSR1,&sa,NULL));
    Pair timeout_pair=make_pair();int64_t timeout_owner=pnr_create(1,&e);assert(pnr_set(timeout_owner,0,timeout_pair.id,1)==1);
    Waiter interrupted={.id=timeout_owner,.timeout=100};pthread_t interrupted_thread;
    assert(!pthread_create(&interrupted_thread,NULL,waiter,&interrupted));wait_armed(timeout_owner);
    assert(!pthread_kill(interrupted_thread,SIGUSR1));assert(!pthread_join(interrupted_thread,NULL));
    assert(interrupted.result==0&&interrupted.elapsed>=80&&interrupted.elapsed<500);
    assert(pnr_close(timeout_owner)==1&&!pn_close(timeout_pair.id));close(timeout_pair.raw);
    Pair first=make_pair(),second=make_pair();int64_t both_owner=pnr_create(2,&e);
    assert(pnr_set(both_owner,0,first.id,1)==1&&pnr_set(both_owner,1,second.id,1)==1);
    assert(!pn_close(first.id)&&!pn_close(second.id));assert(pnr_wait(both_owner,b,32,0)==2);
    record(b,2,0,first.id,16);record(b,2,1,second.id,16);assert(pnr_wait(both_owner,b,32,0)==0);
    assert(pnr_close(both_owner)==1);close(first.raw);close(second.raw);
    unsigned reused=0;
    for(int i=0;i<64;i++){
        Pair a=make_pair_at(100);int64_t own=pnr_create(1,&e);assert(pnr_set(own,0,a.id,1)==1);
        Waiter w={.id=own};pthread_t th;assert(!pthread_create(&th,NULL,waiter,&w));wait_armed(own);
        assert(pnr_set(own,0,0,0)==-2);assert(!pn_close(a.id));assert(!pthread_join(th,NULL));
        assert(w.result==1&&w.elapsed<500);record(w.bytes,1,0,a.id,16);close(a.raw);
        Pair fresh=make_pair_at(100);assert(fresh.tracked==a.tracked);reused++;assert(fresh.id>a.id);
        assert(pnr_set(own,0,fresh.id,1)==1&&send(fresh.raw,"N",1,0)==1);
        assert(pnr_wait(own,b,16,100)==1);record(b,1,0,fresh.id,1);assert(recv(fresh.tracked,&c,1,0)==1&&c=='N');
        w=(Waiter){.id=own};assert(!pthread_create(&th,NULL,waiter,&w));wait_armed(own);assert(pnr_close(own)==1&&!pthread_join(th,NULL));
        assert(w.result==-2&&w.elapsed<500&&pnr_wait(own,b,16,0)==-2);
        int64_t n=pnr_create(1,&e);assert(n>own&&pnr_set(n,0,fresh.id,1)==1);
        assert(pnr_close(n)==1&&!pn_close(fresh.id));close(fresh.raw);
    }
    int64_t owners[16];for(int i=0;i<16;i++){owners[i]=pnr_create(256,&e);assert(owners[i]>0);}
    assert(pnr_create(1,&e)==-2&&e==PNR_CAPACITY_EXCEEDED);
    for(int i=0;i<16;i++)assert(pnr_close(owners[i])==1);
    assert(reused==64&&fd_count()==baseline);printf("persistent checked TCP owner PASS close-wake64/64 owner-close64/64 merged READ+WRITE, EINTR bounded, two INVALID, exact reused-fd=%u fd=%d->%d\n",reused,baseline,fd_count());
    return 0;
}
