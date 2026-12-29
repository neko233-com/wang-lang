/* Hosted sockets. The registry owns a single descriptor per live handle.
 * An operation borrows a CLOEXEC duplicate so another thread closing the
 * handle cannot redirect in-flight I/O to a reused descriptor. */
#include <ctype.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <stdarg.h>
#include <sys/socket.h>
#include <sys/time.h>

/* Defined in runtime_types.c; forward-declared so recoverable net entries can
 * build the boxed Result cell before that definition is reached. */
int64_t wang_result_new(int64_t tag, slot_t payload);

static int64_t pn_fail(const char *format, ...) {
    char msg[512];
    va_list args;
    va_start(args, format);
    vsnprintf(msg, sizeof(msg), format, args);
    va_end(args);
    /* Native net transport failures (connect/accept/recv/send) cross the
     * trap boundary with the same stable IO-unavailable label as the VM. */
    char labelled[512];
    snprintf(labelled, sizeof(labelled), "[E_TRAP_IO_UNAVAILABLE] %s", msg);
    wang_fail(labelled, (int64_t)strlen(labelled));
    return 0;
}

#include "posix_net_registry.inc"

#if defined(PN_PERSISTENT_READY)
slot_t wang_posix_tcp_ready(int64_t op, slot_t a, slot_t b, slot_t c, slot_t d) {
    if (op == 0) {
        enum PnrError error=PNR_INVALID_CAPACITY;
        int64_t id=-2;
        if (a >= INT32_MIN && a <= INT32_MAX) id=pnr_create((int32_t)a,&error);
        if (id>0) return wang_result_new(0,id);
        const char *kind=error==PNR_INVALID_CAPACITY ? "InvalidCapacity" :
            error==PNR_CAPACITY_EXCEEDED ? "CapacityExceeded" : "IoError";
        return wang_result_new(1,(slot_t)(intptr_t)t_wstr_new(kind,t_strlen_(kind)));
    }
    if (op == 1) {
        if (b<INT32_MIN || b>INT32_MAX || d<INT32_MIN || d>INT32_MAX) return -2;
        return pnr_set(a,(int32_t)b,c,(int32_t)d);
    }
    if (op == 2) {
        TWangStr *output=(TWangStr *)(intptr_t)b;
        if (!output || output->owner!=output || c<0 || c>1000 || output->len>4096U) return -2;
        return pnr_wait(a,(unsigned char *)output->data,(size_t)output->len,(int32_t)c);
    }
    return op==3 ? pnr_close(a) : -2;
}
#endif

/* Duplicated descriptors share the owned socket's file status flags; only
 * an explicit mode change on that handle may turn would-block into -1. */
static int pn_is_nonblocking(int fd) {
    int flags = fcntl(fd, F_GETFL);
    return flags >= 0 && (flags & O_NONBLOCK);
}
static int pn_would_block(int error) {
    return error == EAGAIN || error == EWOULDBLOCK;
}

/* Only host:decimal-port and [IPv6]:decimal-port. No service-name
 * lookup, implicit schemes or truncation at an embedded NUL. */
static const char *pn_resolve(const char *addr, int type, struct addrinfo **out) {
    const char *colon = addr ? strrchr(addr, ':') : NULL;
    if (!colon || colon == addr || !colon[1]) return "invalid socket address";
    size_t n = (size_t)(colon - addr);
    if (*addr == '[') {
        if (n < 3 || colon[-1] != ']') return "invalid IPv6 address";
        ++addr;
        n -= 2;
    } else if (memchr(addr, ':', n)) return "expected [IPv6]:port";
    char host[1025];
    if (n >= sizeof(host)) return "host too long";
    memcpy(host, addr, n);
    host[n] = 0;
    unsigned port = 0;
    for (const char *p = colon + 1; *p; ++p) {
        if (*p < '0' || *p > '9' || (port = port * 10 + (unsigned)(*p - '0')) > 65535)
            return "invalid port";
    }
    struct addrinfo hints = {0};
    hints.ai_socktype = type;
    hints.ai_family = AF_UNSPEC;
    hints.ai_flags = AI_NUMERICSERV;
    int rc = getaddrinfo(host, colon + 1, &hints, out);
    return rc ? gai_strerror(rc) : NULL;
}

static int pn_setup(int fd) {
    if (fd < 0) return -1;
#if !defined(__linux__)
    if (fcntl(fd, F_SETFD, FD_CLOEXEC) < 0) goto fail;
#endif
#if defined(SO_NOSIGPIPE)
    int yes = 1;
    if (setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof(yes))) goto fail;
#endif
    return fd;
#if !defined(__linux__) || defined(SO_NOSIGPIPE)
fail: {
    int error = errno;
    close(fd);
    errno = error;
    return -1;
}
#endif
}

/* Use common t_net_ipv4_literal_mode with allow_zero=1; existing
 * t_net_ipv4_literal delegates with allow_zero=0, preserving connect API. */
static const char *pn_socket_bind_kind(int error){
    if(error==EADDRINUSE)return "AddressInUse";
    if(error==EADDRNOTAVAIL)return "AddressUnavailable";
    if(error==EACCES||error==EPERM)return "PermissionDenied";
    return "IoError";
}

static slot_t pn_checked_bind_result(slot_t address,int listener) {
    TWangStr *text=(TWangStr *)(intptr_t)address;
    unsigned char ip[4];unsigned port=0;
    if(!text||!t_net_ipv4_literal_mode(text->data,text->len,ip,&port,1))return t_net_bind_error("InvalidAddress");
    struct sockaddr_in addr={0};addr.sin_family=AF_INET;addr.sin_port=htons((uint16_t)port);memcpy(&addr.sin_addr,ip,4);
    int type=listener?SOCK_STREAM:SOCK_DGRAM;
#if defined(__linux__)
    type|=SOCK_CLOEXEC;
#endif
    int fd=pn_setup(socket(AF_INET,type,0));
    if(fd<0)return t_net_bind_error(pn_socket_bind_kind(errno));
    if(listener){int yes=1;if(setsockopt(fd,SOL_SOCKET,SO_REUSEADDR,&yes,sizeof(yes))){int error=errno;close(fd);return t_net_bind_error(pn_socket_bind_kind(error));}}
    if(bind(fd,(struct sockaddr *)&addr,sizeof(addr))||(listener&&listen(fd,64))){int error=errno;close(fd);return t_net_bind_error(pn_socket_bind_kind(error));}
    int64_t id=pn_register_checked(fd,listener?PX_LISTENER:PX_UDP,0); /* closes fd on failure */
    return id>0?wang_result_new(0,(slot_t)id):t_net_bind_error("IoError");
}

static int pn_open_recoverable(slot_t address, enum PxSocketKind kind) {
    const char *addr = px_text(address);
    struct addrinfo *all = NULL;
    if (pn_resolve(addr, kind == PX_UDP ? SOCK_DGRAM : SOCK_STREAM, &all)) {
        freeaddrinfo(all);
        return -1;
    }
    int fd = -1, error = EADDRNOTAVAIL;
    for (struct addrinfo *it = all; it; it = it->ai_next) {
        int type = it->ai_socktype;
#if defined(__linux__)
        type |= SOCK_CLOEXEC;
#endif
        fd = pn_setup(socket(it->ai_family, type, it->ai_protocol));
        if (fd < 0) { error = errno; continue; }
        int yes = 1;
        if (kind == PX_STREAM) {
            if (!connect(fd, it->ai_addr, it->ai_addrlen)) {
                setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
                break;
            }
        } else {
            if (kind == PX_LISTENER) setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));
            if (!bind(fd, it->ai_addr, it->ai_addrlen) &&
                (kind != PX_LISTENER || !listen(fd, SOMAXCONN))) break;
        }
        error = errno;
        close(fd);
        fd = -1;
    }
    freeaddrinfo(all);
    return fd;
}

/* Only numeric IPv4; bounded nonblocking connect and blocking-mode
 * restoration before publishing the owned connected handle. */
static int64_t pn_monotonic_ms(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_MONOTONIC, &now)) return -1;
    return (int64_t)now.tv_sec * 1000 + now.tv_nsec / 1000000;
}
static slot_t pn_try_open_start(slot_t address, slot_t timeout) {
    TWangStr *text = (TWangStr *)(intptr_t)address;
    unsigned char ip[4];
    unsigned port;
    if (!text || timeout < 1 || timeout > 60000 || !t_net_ipv4_literal(text->data, text->len, ip, &port)) return -2;
    int64_t start = pn_monotonic_ms();
    if (start < 0) return -2;
    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)port);
    memcpy(&addr.sin_addr, ip, 4);
    int type = SOCK_STREAM;
#if defined(__linux__)
    type |= SOCK_CLOEXEC;
#endif
    int fd = pn_setup(socket(AF_INET, type, 0));
    if (fd < 0) return -2;
    if (pn_set_mode(fd, 1)) { close(fd); return -2; }
    if (connect(fd, (struct sockaddr *)&addr, sizeof(addr))) {
        int error = errno;
        if (error != EINPROGRESS && error != EALREADY && error != EINTR && !pn_would_block(error)) {
            close(fd); return -2;
        }
    }
    return pn_register_deadline(fd, PX_PENDING, 0, start + timeout);
}
static slot_t pn_try_open_finish(slot_t id) {
    /* The bounded zero-wait operation keeps the registry mutex; closing
     * or descriptor reuse cannot race the pending-to-connected transition. */
    pthread_mutex_lock(&pn_guard);
    PxSocket *s = pn_find_locked(id);
    slot_t result = -2;
    if (!s) goto finish;
    if (s->kind == PX_STREAM) { result = 1; goto finish; }
    if (s->kind != PX_PENDING) goto finish;
    int64_t now = pn_monotonic_ms();
    if (now < 0 || now >= s->deadline_ms) { s->kind = PX_FAILED; goto finish; }
    struct pollfd event = {s->fd, POLLOUT, 0};
    int status = poll(&event, 1, 0);
    int poll_error = errno;
    now = pn_monotonic_ms();
    if (now < 0 || now >= s->deadline_ms) { s->kind = PX_FAILED; goto finish; }
    if (!status || (status < 0 && poll_error == EINTR)) { result = 0; goto finish; }
    int error = 0;
    socklen_t size = sizeof(error);
    struct sockaddr_storage peer;
    socklen_t peer_len = sizeof(peer);
    if (status < 0 || getsockopt(s->fd, SOL_SOCKET, SO_ERROR, &error, &size) || error ||
        getpeername(s->fd, (struct sockaddr *)&peer, &peer_len)) { s->kind = PX_FAILED; goto finish; }
    int yes = 1;
    setsockopt(s->fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
    s->kind = PX_STREAM;
    result = 1;
finish:
    pthread_mutex_unlock(&pn_guard);
    return result;
}

static slot_t pn_try_open(slot_t address, slot_t timeout) {
    TWangStr *text = (TWangStr *)(intptr_t)address;
    unsigned char ip[4];
    unsigned port = 0;
    if (!text || timeout < 1 || timeout > 60000 || !t_net_ipv4_literal(text->data, text->len, ip, &port)) return -2;
    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)port);
    memcpy(&addr.sin_addr, ip, 4);
    int type = SOCK_STREAM;
#if defined(__linux__)
    type |= SOCK_CLOEXEC;
#endif
    int fd = pn_setup(socket(AF_INET, type, 0));
    if (fd < 0) return -2;
    if (pn_set_mode(fd, 1)) { close(fd); return -2; }
    int64_t start = pn_monotonic_ms();
    if (start < 0) { close(fd); return -2; }
    if (connect(fd, (struct sockaddr *)&addr, sizeof(addr))) {
        int error = errno;
        if (error != EINPROGRESS && error != EALREADY && error != EINTR && !pn_would_block(error)) {
            close(fd); return -2;
        }
        struct pollfd event = {fd, POLLOUT, 0};
        int status;
        do {
            int64_t now = pn_monotonic_ms();
            if (now < 0 || now - start >= timeout) { close(fd); return -2; }
            status = poll(&event, 1, (int)(timeout - (now - start)));
        } while (status < 0 && errno == EINTR);
        if (status <= 0) { close(fd); return -2; }
        error = 0;
        socklen_t size = sizeof(error);
        if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &error, &size) || error) {
            close(fd); return -2;
        }
    }
    if (pn_set_mode(fd, 0)) { close(fd); return -2; }
    int yes = 1;
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &yes, sizeof(yes));
    return pn_register_checked(fd, PX_STREAM, 0);
}

static int pn_open(slot_t address, enum PxSocketKind kind) {
    const char *addr = px_text(address);
    const char *action = kind == PX_STREAM ? "connect" : kind == PX_UDP ? "bind udp" : "bind";
    int fd = pn_open_recoverable(address, kind);
    if (fd < 0) pn_fail("%s %s: %s", action, addr, strerror(errno));
    return fd;
}

static int pn_accept(int listener) {
    int fd;
    do {
#if defined(__linux__)
        fd = accept4(listener, NULL, NULL, SOCK_CLOEXEC);
#else
        fd = accept(listener, NULL, NULL);
#endif
    } while (fd < 0 && errno == EINTR);
    return pn_setup(fd);
}

static slot_t pn_address(int fd, int peer) {
    struct sockaddr_storage ss;
    socklen_t len = sizeof(ss);
    struct sockaddr *sa = (struct sockaddr *)&ss;
    if (peer ? getpeername(fd, sa, &len) : getsockname(fd, sa, &len)) return 0;
    char host[128], port[8], addr[144];
    int error = getnameinfo(sa, len, host, sizeof(host), port, sizeof(port),
                            NI_NUMERICHOST | NI_NUMERICSERV);
    if (error) { errno = EINVAL; return 0; }
    snprintf(addr, sizeof(addr), sa->sa_family == AF_INET6 ? "[%s]:%s" : "%s:%s", host, port);
    return px_string(addr);
}

static int pn_send_full(int fd, const char *data, size_t len) {
    while (len) {
#if defined(MSG_NOSIGNAL)
        ssize_t n = send(fd, data, len, MSG_NOSIGNAL);
#else
        ssize_t n = send(fd, data, len, 0);
#endif
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return n < 0 ? errno : EPIPE;
        data += n;
        len -= (size_t)n;
    }
    return 0;
}

static ssize_t pn_send_count_mode(int fd, const char *data, size_t len, int *error, int nonblocking) {
    *error = 0;
    if (!nonblocking) {
        *error = pn_send_full(fd, data, len);
        return *error ? 0 : (ssize_t)len;
    }
    if (!len) return 0;
    if (len > INT32_MAX) len = INT32_MAX;
    ssize_t n;
    do {
#if defined(MSG_NOSIGNAL)
        n = send(fd, data, len, MSG_NOSIGNAL);
#else
        n = send(fd, data, len, 0);
#endif
    } while (n < 0 && errno == EINTR);
    if (n < 0 && !pn_would_block(errno)) *error = errno;
    return n;
}
static ssize_t pn_send_count(int fd, const char *data, size_t len, int *error) {
    return pn_send_count_mode(fd, data, len, error, pn_is_nonblocking(fd));
}
static ssize_t pn_recv(int fd, char *data, size_t len) {
    ssize_t n;
    do { n = recv(fd, data, len, 0); } while (n < 0 && errno == EINTR);
    return n;
}

/* One receive, not read_exact. UDP returns just the first datagram and
 * discards a truncated tail. TCP permits the caller to assemble a frame. */
static ssize_t pn_read(int64_t id, int udp, char *dst, size_t size, int allow_would_block) {
    int fd = pn_borrow(id, udp ? PX_UDP : PX_STREAM, NULL, 1);
    if (fd < 0) return allow_would_block ? 0 : -1;
    int nonblocking = !udp && allow_would_block && pn_is_nonblocking(fd);
    ssize_t count = size || udp ? pn_recv(fd, dst, size) : 0;
    int error = errno;
    close(fd);
    if (count < 0 && nonblocking && pn_would_block(error)) return -1;
    if (count < 0) {
        pn_fail("%srecv on handle %lld: %s", udp ? "udp " : "",
                (long long)id, strerror(error));
        return allow_would_block ? 0 : -1;
    }
    return count;
}

slot_t wang_posix_recv_into(int64_t op, slot_t id, slot_t bytes, slot_t offset, slot_t length) {
    if (op == 19 || op == 20) {
        int udp = op == 20;
        TWangStr *buf = (TWangStr *)(intptr_t)id;
        if (!buf || (buf->owner && buf->owner != buf) || bytes < 0 || offset < 0 || offset > 256 ||
            length < 0 || length > 1000 || (uint64_t)bytes > buf->len ||
            (uint64_t)offset * 16 > buf->len - (uint64_t)bytes) return -2;
        struct pollfd fds[256];
        PxSocket *pins[256];
        unsigned short unique_slots[512] = {0};
        unsigned short record_slots[256] = {0};
        unsigned char results[256];
        unsigned used = 0;
        int ready_count = 0;
        char *base = buf->data + bytes;
        pthread_mutex_lock(&pn_guard);
        for (int i = 0; i < offset; ++i) {
            char *record = base + i*16;
            int64_t handle = (int64_t)rpc_load(record, 8);
            unsigned interests = (unsigned)rpc_load(record+8, 4);
            rpc_store(record+12, 0, 4);
            if (!handle || !interests) continue;
            unsigned bucket = (uint64_t)handle & 511U;
            while (unique_slots[bucket] && pins[unique_slots[bucket] - 1]->id != handle) bucket = (bucket + 1) & 511U;
            unsigned entry = unique_slots[bucket];
            PxSocket *pin = entry ? pins[entry - 1] : pn_pin_socket_poll_locked(handle, interests, udp);
            if (!pn_poll_valid(pin, interests, udp)) {
                rpc_store(record+12, 16, 4); ++ready_count; continue;
            }
            short events = (short)((interests & 1 ? POLLIN : 0) | (interests & 2 ? POLLOUT : 0));
            if (entry) {
                fds[entry - 1].events |= events;
            } else {
                fds[used] = (struct pollfd){pin->fd, events, 0};
                pins[used] = pin;
                entry = unique_slots[bucket] = (unsigned short)(++used);
            }
            record_slots[i] = (unsigned short)entry;
        }
        pthread_mutex_unlock(&pn_guard);
        if (!used) return ready_count;
        int wait = ready_count ? 0 : (int)length;
        int64_t start = pn_monotonic_ms();
        int status = -1;
        if (start >= 0) {
            int remaining = wait;
            do {
                status = poll(fds, used, remaining);
                if (status >= 0 || errno != EINTR) break;
                if (!remaining) { status = 0; break; }
                int64_t now = pn_monotonic_ms();
                if (now < 0) break;
                remaining = now - start >= wait ? 0 : wait - (int)(now - start);
            } while (1);
        }
        pthread_mutex_lock(&pn_guard);
        for (unsigned i = 0; i < used; ++i) {
            int removed = pn_unpin_locked(pins[i]);
            short event = fds[i].revents;
            results[i] = (unsigned char)(removed ? 16U : ((event & POLLIN ? 1 : 0) | (event & POLLOUT ? 2 : 0) |
                (event & POLLHUP ? 4 : 0) | (event & POLLERR ? 8 : 0) | (event & POLLNVAL ? 16 : 0)));
        }
        pthread_mutex_unlock(&pn_guard);
        if (status >= 0) {
            /* OS poll may coalesce duplicate descriptors (macOS does). Fan
             * out the unique readiness, filtering each record's interests. */
            for (int i = 0; i < offset; ++i) {
                unsigned entry = record_slots[i];
                if (!entry) continue;
                char *record = base + i*16;
                unsigned interests = (unsigned)rpc_load(record+8, 4);
                unsigned ready = results[entry - 1] & (interests | 28U);
                rpc_store(record+12, ready, 4);
                if (ready) ++ready_count;
            }
        }
        return status < 0 ? -2 : ready_count;
    }
    if (op == 17 || op == 18) {
        TWangStr *buf = (TWangStr *)(intptr_t)bytes;
        if (!buf || (buf->owner && buf->owner != buf) || offset < 0 || length < 0 || length > 2147483647 ||
            (uint64_t)offset > buf->len || (uint64_t)length > buf->len - (uint64_t)offset) return -2;
        int nonblocking = 0;
        PxSocket *pin = pn_pin_stream(id, &nonblocking);
        if (!pin) return -2;
        if (!length) { pn_unpin_io(pin); return 0; }
        if (op == 18) {
            int error = 0;
            ssize_t count = pn_send_count_mode(pin->fd, buf->data + offset, (size_t)length, &error, nonblocking);
            pn_unpin_io(pin);
            return error || !count ? -2 : count;
        }
        ssize_t count = pn_recv(pin->fd, buf->data + offset, (size_t)length);
        int error = errno;
        pn_unpin_io(pin);
        if (count < 0) return nonblocking && pn_would_block(error) ? -1 : -2;
        return count;
    }
    TWangStr *buf = (TWangStr *)(intptr_t)bytes;
    if (!buf || offset < 0 || length < 0 || (uint64_t)offset > buf->len ||
        (uint64_t)length > buf->len - (uint64_t)offset) {
        return t_net_bad_window(offset, length, buf ? buf->len : 0);
    }
    ssize_t n = pn_read(id, op == 11, buf->data + offset, (size_t)length, 1);
    return n;
}

/* Fixed owner/peer windows, IPv4 only. No allocation or DNS in the hot path. */
slot_t wang_posix_udp_window(int64_t op, slot_t id, slot_t owner, slot_t offset, slot_t length, slot_t endpoint) {
    TWangStr *buf = (TWangStr *)(intptr_t)owner;
    TWangStr *peer = (TWangStr *)(intptr_t)endpoint;
    if ((op != 0 && op != 1) || !buf || !peer || buf == peer || buf->owner != buf || peer->owner != peer || peer->len != 8 ||
        offset < 0 || length < 0 || length > 65507 || (uint64_t)offset > buf->len || (uint64_t)length > buf->len - (uint64_t)offset) return -2;
    int nonblocking = 0;
    PxSocket *pin = pn_pin_socket(id, PX_UDP, &nonblocking);
    if (!pin) return -2;
    char unused = 0;
    char *data = length ? buf->data + offset : &unused;
    struct sockaddr_in address = {0};
    ssize_t count;
    slot_t result = -2;
    if (op == 1) {
        if (peer->data[6] || peer->data[7] || !(peer->data[4] || peer->data[5])) goto done;
        address.sin_family = AF_INET;
#if defined(__APPLE__)
        address.sin_len = sizeof(address);
#endif
        memcpy(&address.sin_addr.s_addr, peer->data, 4);
        memcpy(&address.sin_port, peer->data + 4, 2);
        do { count = sendto(pin->fd, data, (size_t)length, 0, (struct sockaddr *)&address, sizeof(address)); }
        while (count < 0 && errno == EINTR);
        if (count < 0 && pn_would_block(errno)) result = -1;
        else if (count == length) result = count;
    } else {
        struct iovec iov = {data, length ? (size_t)length : 1U};
        struct msghdr msg = {0};
        msg.msg_name = &address;
        msg.msg_namelen = sizeof(address);
        msg.msg_iov = &iov;
        msg.msg_iovlen = 1;
        do { count = recvmsg(pin->fd, &msg, 0); } while (count < 0 && errno == EINTR);
        if (count < 0) { if (pn_would_block(errno)) result = -1; }
        else if ((msg.msg_flags & MSG_TRUNC) || count > length) result = -3;
        else if (address.sin_family == AF_INET && msg.msg_namelen >= sizeof(address)) {
            memcpy(peer->data, &address.sin_addr.s_addr, 4);
            memcpy(peer->data + 4, &address.sin_port, 2);
            peer->data[6] = peer->data[7] = 0;
            result = count;
        }
    }
done:
    pn_unpin_io(pin);
    return result;
}

static slot_t pn_tcp_send(int64_t id, int hex, TWangStr *buf) {
    if (!buf) return pn_fail("net: expected TCP payload");
    const char *data = buf->data;
    size_t n = buf->len;
    unsigned char *decoded = NULL;
    if (hex) {
        while (n && isspace((unsigned char)*data)) { ++data; --n; }
        while (n && isspace((unsigned char)data[n - 1])) --n;
        decoded = malloc(n / 2 + 1);
        if (!decoded) return pn_fail("net.tcp_send_hex: allocation failed");
        if (t_sys_hex_dec(data, n, decoded)) {
            free(decoded);
            return pn_fail("net.tcp_send_hex: invalid hexadecimal data");
        }
        data = (const char *)decoded;
        n /= 2;
    }
    int fd = pn_borrow(id, PX_STREAM, NULL, 1);
    if (fd < 0) { free(decoded); return 0; }
    int error = 0;
    ssize_t count = pn_send_count(fd, data, n, &error);
    close(fd);
    free(decoded);
    if (error) return pn_fail("send on handle %lld: %s", (long long)id, strerror(error));
    return (int64_t)count;
}

static slot_t pn_udp_send(int64_t id, const char *addr, TWangStr *buf) {
    if (!buf) return pn_fail("net: expected UDP payload");
    int fd = pn_borrow(id, PX_UDP, NULL, 1);
    if (fd < 0) return 0;
    struct addrinfo *all = NULL;
    const char *reason = pn_resolve(addr, SOCK_DGRAM, &all);
    if (reason) {
        close(fd);
        return pn_fail("udp send to %s: %s", addr ? addr : "", reason);
    }
    int error = EADDRNOTAVAIL;
    ssize_t n = -1;
    for (struct addrinfo *it = all; it; it = it->ai_next) {
        do {
            n = sendto(fd, buf->data, buf->len, 0, it->ai_addr, it->ai_addrlen);
        } while (n < 0 && errno == EINTR);
        if (n >= 0) break;
        error = errno;
    }
    freeaddrinfo(all);
    close(fd);
    if (n < 0) return pn_fail("udp send to %s: %s", addr, strerror(error));
    return n;
}

slot_t wang_posix_net(int64_t op, slot_t a, slot_t b, slot_t c) {
    switch (op) {
        case T_SYS_NET_TRY_UDP_BIND: case T_SYS_NET_TRY_TCP_LISTEN: return pn_checked_bind_result(a,op==T_SYS_NET_TRY_TCP_LISTEN);
        case T_SYS_NET_TRY_OPEN: return pn_try_open(a, b);
        case T_SYS_NET_TRY_OPEN_START: return pn_try_open_start(a, b);
        case T_SYS_NET_TRY_OPEN_FINISH: return pn_try_open_finish(a);
        case T_SYS_NET_TRY_SHUTDOWN_WRITE: {
            pthread_mutex_lock(&pn_guard);
            PxSocket *s = pn_find_locked(a);
            slot_t result = -2;
            if (s && s->kind == PX_STREAM && (s->write_shutdown || shutdown(s->fd, SHUT_WR) == 0)) {
                s->write_shutdown = 1;
                result = 1;
            }
            pthread_mutex_unlock(&pn_guard);
            return result;
        }
        case T_SYS_NET_CONNECT: case T_SYS_NET_LISTEN: case T_SYS_NET_UDP_BIND: {
            enum PxSocketKind kind = op == T_SYS_NET_CONNECT ? PX_STREAM :
                op == T_SYS_NET_LISTEN ? PX_LISTENER : PX_UDP;
            int fd = pn_open(a, kind);
            return fd < 0 ? 0 : pn_register(fd, kind);
        }
        case T_SYS_NET_TRY_CONNECT: {
            int fd = pn_open_recoverable(a, PX_STREAM);
            if (fd < 0) {
                /* Err(1): packed Result<bool,int32> — tag bit 1<<32, err payload 1. */
                return (slot_t)((1LL << 32) | 1);
            }
            int h = pn_register(fd, PX_STREAM);
            /* Probe reports reachability only; drop the connected handle. */
            pn_close(h);
            /* Ok(true): tag 0, bool payload 1. */
            return 1;
        }
        case T_SYS_NET_TRY_EXCHANGE: {
            /* Recoverable connect+send+recv round trip. Stage failures map to
             * distinct Err codes: 1 connect, 2 send, 3 receive. The Ok reply
             * is owned by the boxed Result cell; the socket closes on every
             * path, so no handle leaks into the registry. */
            int fd = pn_open_recoverable(a, PX_STREAM);
            if (fd < 0) return wang_result_new(1, 1);
            int h = pn_register(fd, PX_STREAM);
            TWangStr *payload = (TWangStr *)(intptr_t)b;
            const char *pdata = payload ? payload->data : "";
            size_t plen = payload ? payload->len : 0;
            if (pn_send_full(fd, pdata, plen)) {
                pn_close(h);
                return wang_result_new(1, 2);
            }
            size_t cap = 65536;
            char *buf = (char *)malloc(cap);
            if (!buf) {
                pn_close(h);
                return pn_fail("net: exchange allocation failed");
            }
            ssize_t n = pn_recv(fd, buf, cap);
            slot_t reply = 0;
            if (n >= 0) reply = t_utf8_lossy((TStrBuf){buf, n, (int64_t)cap});
            free(buf);
            pn_close(h);
            if (n < 0) return wang_result_new(1, 3);
            return wang_result_new(0, reply);
        }
        case T_SYS_NET_TRY_SEND: {
            /* Recoverable stream send. Failure packs Err(2); Ok carries the
             * number of bytes written in the low payload word. */
            TWangStr *payload = (TWangStr *)(intptr_t)b;
            int fd = pn_borrow(a, PX_STREAM, NULL, 0);
            if (fd < 0) return (slot_t)((1LL << 32) | 2);
            const char *pdata = payload ? payload->data : "";
            size_t plen = payload ? payload->len : 0;
            int error = 0;
            ssize_t count = pn_send_count(fd, pdata, plen, &error);
            close(fd);
            if (error) return (slot_t)((1LL << 32) | 2);
            return (slot_t)((uint64_t)count & 0xFFFFFFFFULL);
        }
        case T_SYS_NET_TRY_RECV: {
            /* Recoverable stream receive. Failure builds Err(3); Ok reply is
             * owned by the boxed Result cell. */
            int32_t size = (int32_t)b;
            int limit = 65536;
            size = size < 1 ? 1 : size > limit ? limit : size;
            int fd = pn_borrow(a, PX_STREAM, NULL, 0);
            if (fd < 0) return wang_result_new(1, 3);
            char *buf = (char *)malloc((size_t)size);
            if (!buf) {
                close(fd);
                return pn_fail("net: recv allocation failed");
            }
            ssize_t n = pn_recv(fd, buf, (size_t)size);
            slot_t reply = 0;
            if (n >= 0) reply = t_utf8_lossy((TStrBuf){buf, n, (int64_t)size});
            free(buf);
            close(fd);
            if (n < 0) return wang_result_new(1, 3);
            return wang_result_new(0, reply);
        }
        case T_SYS_NET_SET_NONBLOCKING: return pn_set_handle_mode(a, b != 0);
        case T_SYS_NET_UDP_SET_NONBLOCKING: return pn_set_handle_mode_kind(a, b != 0, 1);
        case T_SYS_NET_ACCEPT: {
            int fd = pn_borrow(a, PX_LISTENER, NULL, 1);
            if (fd < 0) return 0;
            int nonblocking = pn_is_nonblocking(fd);
            int client = pn_accept(fd);
            int error = errno;
            close(fd);
            if (client < 0 && nonblocking && pn_would_block(error)) return -1;
            if (client < 0) return pn_fail("accept on handle %lld: %s", (long long)a, strerror(error));
            if (nonblocking && pn_set_mode(client, 0)) {
                error = errno;
                close(client);
                return pn_fail("reset accepted socket: %s", strerror(error));
            }
            return pn_register(client, PX_STREAM);
        }
        case T_SYS_NET_CLOSE: return pn_close(a);
        case T_SYS_NET_TRY_CLOSE: return pn_retire(a) ? wang_result_new(0,1) : t_net_bind_error("InvalidHandle");
        case T_SYS_NET_LOCAL_ADDR: case T_SYS_NET_PEER_ADDR: {
            enum PxSocketKind kind;
            int fd = pn_borrow(a, PX_ANY, &kind, 1);
            if (fd < 0) return 0;
            if (kind == PX_PENDING || kind == PX_FAILED) { close(fd); return pn_fail("TCP connect not finished"); }
            int peer = op == T_SYS_NET_PEER_ADDR;
            slot_t result = peer && kind == PX_LISTENER ? px_string("") : pn_address(fd, peer);
            int error = errno;
            close(fd);
            return result ? result : pn_fail("address on handle %lld: %s", (long long)a, strerror(error));
        }
        case T_SYS_NET_SET_TIMEOUT: {
            enum PxSocketKind kind;
            int fd = pn_borrow(a, PX_ANY, &kind, 1);
            if (fd < 0) return 0;
            if (kind != PX_STREAM && kind != PX_UDP) {
                close(fd);
                return pn_fail("handle %lld does not support timeouts", (long long)a);
            }
            int32_t ms = (int32_t)b;
            if (ms < 0) ms = 0;
            struct timeval timeout = {ms / 1000, (ms % 1000) * 1000};
            int error = setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, sizeof(timeout)) ? errno : 0;
            close(fd);
            return error ? pn_fail("set_timeout on handle %lld: %s", (long long)a, strerror(error)) : 0;
        }
        case T_SYS_NET_SEND: case T_SYS_NET_SEND_HEX:
            return pn_tcp_send(a, op == T_SYS_NET_SEND_HEX, (TWangStr *)(intptr_t)b);
        case T_SYS_NET_UDP_SEND:
            return pn_udp_send(a, px_text(b), (TWangStr *)(intptr_t)c);
        case T_SYS_NET_RECV: case T_SYS_NET_RECV_HEX: case T_SYS_NET_UDP_RECV: {
            int udp = op == T_SYS_NET_UDP_RECV;
            int32_t size = (int32_t)b;
            int limit = udp ? 65535 : 16 * 1024 * 1024;
            size = size < 1 ? 1 : size > limit ? limit : size;
            char *buf = malloc(size);
            if (!buf) return pn_fail("net: receive allocation failed");
            ssize_t n = pn_read(a, udp, buf, size, 0);
            slot_t result = 0;
            if (n >= 0) result = op == T_SYS_NET_RECV_HEX ?
                t_sys_hex_enc((const unsigned char *)buf, n) : t_utf8_lossy((TStrBuf){buf, n, size});
            free(buf);
            return result;
        }
        default: return pn_fail("net: unknown operation");
    }
}
