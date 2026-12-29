/* Logical IDs never reuse a descriptor. A pinned poll reference keeps the
 * exact underlying socket and registry object alive until the operation
 * completes. Poll and recoverable windows pin; legacy I/O still duplicates. */
#include <limits.h>
enum PxSocketKind { PX_ANY, PX_LISTENER, PX_STREAM, PX_UDP, PX_PENDING, PX_FAILED };
typedef struct PxSocket {
    struct PxSocket *next;
    int64_t id;
    int fd;
    enum PxSocketKind kind;
    int64_t deadline_ms;
    int write_shutdown;
    unsigned pins;
    unsigned io_pins;
    int nonblocking;
    int removed;
} PxSocket;
#define PN_BUCKET_COUNT 2048U
static pthread_mutex_t pn_guard = PTHREAD_MUTEX_INITIALIZER;
static PxSocket *pn_buckets[PN_BUCKET_COUNT];
static int64_t pn_next;

static PxSocket **pn_bucket(int64_t id) {
    return &pn_buckets[(uint64_t)id & (PN_BUCKET_COUNT - 1U)];
}
/* Registry guard is held for all lookup, pin, unpin and detach operations. */
static PxSocket *pn_find_locked(int64_t id) {
    PxSocket *s = *pn_bucket(id);
    while (s && s->id != id) s = s->next;
    return s;
}

static int64_t pn_register_deadline(int fd, enum PxSocketKind kind, int trap, int64_t deadline_ms) {
    int flags = fcntl(fd, F_GETFL);
    if (flags < 0) { close(fd); return trap ? pn_fail("net: cannot read socket mode") : -2; }
    PxSocket *s = malloc(sizeof(*s));
    if (!s) { close(fd); return trap ? pn_fail("net: cannot allocate handle") : -2; }
    pthread_mutex_lock(&pn_guard);
    if (pn_next == INT64_MAX) {
        pthread_mutex_unlock(&pn_guard);
        close(fd); free(s);
        return trap ? pn_fail("net: logical handles exhausted") : -2;
    }
    int64_t id = ++pn_next;
    PxSocket **bucket = pn_bucket(id);
    *s = (PxSocket){*bucket, id, fd, kind, deadline_ms, 0, 0, 0, !!(flags & O_NONBLOCK), 0};
    *bucket = s;
    pthread_mutex_unlock(&pn_guard);
    return id;
}
static int64_t pn_register_checked(int fd, enum PxSocketKind kind, int trap) {
    return pn_register_deadline(fd, kind, trap, 0);
}
static int64_t pn_register(int fd, enum PxSocketKind kind) {
    return pn_register_checked(fd, kind, 1);
}
static int pn_borrow(int64_t id, enum PxSocketKind expected, enum PxSocketKind *actual, int trap) {
    pthread_mutex_lock(&pn_guard);
    PxSocket *s = pn_find_locked(id);
    enum PxSocketKind kind = s ? s->kind : PX_ANY;
    int fd = s && (!expected || kind == expected) ? fcntl(s->fd, F_DUPFD_CLOEXEC, 0) : -1;
    int error = errno;
    pthread_mutex_unlock(&pn_guard);
    if (!kind) { if (trap) pn_fail("unknown network handle %lld", (long long)id); }
    else if (expected && expected != kind) {
        if (trap)
            pn_fail("handle %lld is not a %s", (long long)id, expected == PX_STREAM ? "TCP stream" :
                    expected == PX_LISTENER ? "TCP listener" : "UDP socket");
    }
    else if (fd < 0) { if (trap) pn_fail("network handle %lld: %s", (long long)id, strerror(error)); }
    if (actual) *actual = kind;
    return fd;
}

static int pn_poll_valid(PxSocket *s, unsigned interests) {
    return s && !(interests & ~3U) && interests &&
        (s->kind == PX_LISTENER || s->kind == PX_STREAM || (s->kind == PX_PENDING && interests == 2));
}
static PxSocket *pn_pin_poll_locked(int64_t id, unsigned interests) {
    PxSocket *s = pn_find_locked(id);
    if (!pn_poll_valid(s, interests) || s->pins == UINT_MAX) return NULL;
    ++s->pins;
    return s;
}
/* Returns whether this logical ID expired while pinned. Every distinct
 * batch socket or independent I/O window owns one pin; last unpin frees. */
static int pn_unpin_locked(PxSocket *s) {
    int removed = s->removed;
    --s->pins;
    if (removed && !s->pins) { close(s->fd); free(s); }
    return removed;
}
/* A recoverable byte window pins the same owned descriptor and snapshots
 * its exact OS-acknowledged mode. Closing the logical ID cannot redirect it. */
static PxSocket *pn_pin_stream(int64_t id, int *nonblocking) {
    pthread_mutex_lock(&pn_guard);
    PxSocket *s = pn_find_locked(id);
    if (!s || s->kind != PX_STREAM || s->pins == UINT_MAX || s->io_pins == UINT_MAX) s = NULL;
    if (s) {
        ++s->pins;
        ++s->io_pins;
        *nonblocking = s->nonblocking;
    }
    pthread_mutex_unlock(&pn_guard);
    return s;
}
static void pn_unpin_stream(PxSocket *s) {
    pthread_mutex_lock(&pn_guard);
    --s->io_pins;
    pn_unpin_locked(s);
    pthread_mutex_unlock(&pn_guard);
}
static int pn_set_mode(int fd, int enabled) {
    int flags = fcntl(fd, F_GETFL);
    if (flags < 0) return -1;
    return fcntl(fd, F_SETFL, enabled ? flags | O_NONBLOCK : flags & ~O_NONBLOCK);
}
static slot_t pn_set_handle_mode(int64_t id, int enabled) {
    pthread_mutex_lock(&pn_guard);
    PxSocket *s = pn_find_locked(id);
    if (!s || (s->kind != PX_STREAM && s->kind != PX_LISTENER)) {
        int missing = !s;
        pthread_mutex_unlock(&pn_guard);
        return pn_fail(missing ? "unknown network handle %lld" : "expected TCP handle, got %lld", (long long)id);
    }
    // Mode changes on the same logical socket are owner-serialized. Refuse
    // a racing mode change while a pinned recoverable read/write is in flight.
    if (s->io_pins) {
        pthread_mutex_unlock(&pn_guard);
        return pn_fail("set_nonblocking on handle %lld: active I/O", (long long)id);
    }
    int error = pn_set_mode(s->fd, enabled) ? errno : 0;
    if (!error) s->nonblocking = enabled;
    pthread_mutex_unlock(&pn_guard);
    return error ? pn_fail("set_nonblocking on handle %lld: %s", (long long)id, strerror(error)) : 0;
}
static slot_t pn_close(int64_t id) {
    pthread_mutex_lock(&pn_guard);
    PxSocket **link = pn_bucket(id);
    while (*link && (*link)->id != id) link = &(*link)->next;
    PxSocket *s = *link;
    if (!s) {
        pthread_mutex_unlock(&pn_guard);
        return pn_fail("unknown network handle %lld", (long long)id);
    }
    *link = s->next;
    s->removed = 1;
    /* Wake any stream wait and existing duplicate I/O. Listener/pending
     * shutdown is best-effort: a pinned poll still has a bounded timeout. */
    if (s->kind == PX_STREAM || s->kind == PX_LISTENER || s->kind == PX_PENDING)
        shutdown(s->fd, SHUT_RDWR);
    if (!s->pins) { close(s->fd); free(s); }
    pthread_mutex_unlock(&pn_guard);
    return 0;
}
