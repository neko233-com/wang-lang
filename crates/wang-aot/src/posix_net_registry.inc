/* Logical IDs never reuse a descriptor. A pinned poll reference keeps the
 * exact underlying socket and registry object alive until the bounded wait
 * completes. Other I/O keeps the existing duplicate-descriptor borrow. */
#include <limits.h>
enum PxSocketKind { PX_ANY, PX_LISTENER, PX_STREAM, PX_UDP, PX_PENDING, PX_FAILED };
typedef struct PxSocket {
    struct PxSocket *next;
    int64_t id;
    int fd;
    enum PxSocketKind kind;
    int64_t deadline_ms;
    int write_shutdown;
    unsigned poll_pins;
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
    *s = (PxSocket){*bucket, id, fd, kind, deadline_ms, 0, 0, 0};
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
    if (!pn_poll_valid(s, interests) || s->poll_pins == UINT_MAX) return NULL;
    ++s->poll_pins;
    return s;
}
/* Returns whether this logical ID expired while the poll was outstanding.
 * A duplicated record owns a separate pin, so the last unpin alone frees. */
static int pn_unpin_poll_locked(PxSocket *s) {
    int removed = s->removed;
    --s->poll_pins;
    if (removed && !s->poll_pins) { close(s->fd); free(s); }
    return removed;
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
    if (!s->poll_pins) { close(s->fd); free(s); }
    pthread_mutex_unlock(&pn_guard);
    return 0;
}
