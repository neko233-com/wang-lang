/* Fixed-size binary buffers share the pointer + explicit length ABI with
 * strings. Mutable views never own or resize their parent's allocation.
 * Only the copying operations cross the boundary into immutable strings. */
/* Valid prefix length; invalid sequences point to their leading byte,
 * matching std::str::Utf8Error::valid_up_to, not the bad continuation. */
static t_u64 bytes_utf8_prefix(const unsigned char *s, t_u64 n) {
    for (t_u64 i = 0; i < n;) {
        t_u64 start = i;
        unsigned char lead = s[i++];
        if (lead < 0x80) continue;
        if (lead < 0xc2 || lead > 0xf4) return start;
        unsigned count = lead < 0xe0 ? 1 : lead < 0xf0 ? 2 : 3;
        if (n - i < count) return start;
        if ((lead == 0xe0 && s[i] < 0xa0) || (lead == 0xed && s[i] >= 0xa0) ||
            (lead == 0xf0 && s[i] < 0x90) || (lead == 0xf4 && s[i] >= 0x90)) return start;
        while (count--) if ((s[i++] & 0xc0) != 0x80) return start;
    }
    return n;
}

static int bytes_valid_utf8(const unsigned char *s, t_u64 n) {
    return bytes_utf8_prefix(s, n) == n;
}

static void bytes_fail_utf8(t_u64 offset) {
    const char prefix[] = "bytes.as_string: invalid UTF-8 at byte ";
    char message[sizeof(prefix) - 1 + 20]; /* uint64 needs at most 20 decimal digits. */
    char digits[20];
    unsigned n = 0;
    do {
        digits[n++] = (char)('0' + offset % 10);
        offset /= 10;
    } while (offset != 0);
    unsigned used = sizeof(prefix) - 1;
    for (unsigned i = 0; i < used; ++i) message[i] = prefix[i];
    while (n) message[used++] = digits[--n];
    wang_fail(message, used);
}

#define BYTES_ERROR(msg) do { wang_fail(msg, sizeof(msg) - 1); return 0; } while (0)

/* A view is stale when its ultimate owner's generation no longer matches the
 * snapshot taken at creation. Owners store the generation in owner_len and
 * link themselves; immutable strings leave the link null, so neither reports
 * a stale owner. */
static int wang_view_stale(const TWangStr *v) {
    return v->owner != 0 && v->owner != v && v->owner->owner_len != v->owner_len;
}

static void wang_view_require_fresh(const TWangStr *v) {
    if (wang_view_stale(v)) {
        static const char msg[] = "[E_TRAP_VIEW_EXPIRED] memview window no longer covers backing storage";
        wang_fail(msg, sizeof(msg) - 1);
        return;
    }
}
#if defined(_WIN32)
/* New UDP windows require explicit nonblocking mode. Hold the registry lock
 * across this one bounded Winsock operation so close cannot recycle a socket. */
int64_t wang_win_udp_window(int64_t op, int64_t id, int64_t owner, int64_t offset, int64_t length, int64_t endpoint) {
    TWangStr *buf = (TWangStr *)(intptr_t)owner;
    TWangStr *peer = (TWangStr *)(intptr_t)endpoint;
    if ((op != 0 && op != 1) || !buf || !peer || buf == peer || buf->owner != buf || peer->owner != peer || peer->len != 8 ||
        offset < 0 || length < 0 || length > 65507 || (t_u64)offset > buf->len || (t_u64)length > buf->len - (t_u64)offset) return -2;
    char unused = 0;
    char *data = length ? buf->data + offset : &unused;
    char address[16] = {0};
    int64_t result = -2;
    AcquireSRWLockExclusive(&t_net_lock);
    TNetHandle *entry = t_net_handles;
    while (entry && entry->id != id) entry = entry->next;
    if (!entry || entry->kind != TN_UDP || !entry->nonblocking) goto udp_done;
    if (op == 1) {
        if (peer->data[6] || peer->data[7] || !(peer->data[4] || peer->data[5])) goto udp_done;
        address[0] = T_AF_INET;
        t_copy(address + 2, peer->data + 4, 2);
        t_copy(address + 4, peer->data, 4);
        int n = sendto(entry->socket, data, (int)length, 0, address, 16);
        if (n < 0 && WSAGetLastError() == T_WSAEWOULDBLOCK) result = -1;
        else if (n == length) result = n;
    } else {
        int size = 16;
        int n = recvfrom(entry->socket, data, length ? (int)length : 1, 0, address, &size);
        if (n < 0) {
            int error = WSAGetLastError();
            if (error == T_WSAEWOULDBLOCK) result = -1;
            else if (error == T_WSAEMSGSIZE) result = -3;
        } else if (n > length) result = -3;
        else if (size >= 16 && address[0] == T_AF_INET && address[1] == 0) {
            t_copy(peer->data, address + 4, 4);
            t_copy(peer->data + 4, address + 2, 2);
            peer->data[6] = peer->data[7] = 0;
            result = n;
        }
    }
udp_done:
    ReleaseSRWLockExclusive(&t_net_lock);
    return result;
}
int64_t wang_win_recv_into(int64_t op, int64_t a, int64_t b, int64_t c, int64_t d) {
    if (op == 19 || op == 20) {
        int udp = op == 20;
        TWangStr *buf = (TWangStr *)(intptr_t)a;
        if (!buf || (buf->owner && buf->owner != buf) || b < 0 || c < 0 || c > 256 || d < 0 || d > 1000 ||
            (t_u64)b > buf->len || (t_u64)c * 16 > buf->len - (t_u64)b) return -2;
        RpcPollFd fds[256];
        int64_t ids[256];
        unsigned short unique_slots[512] = {0};
        unsigned short record_slots[256] = {0};
        unsigned used = 0;
        int ready_count = 0;
        char *base = buf->data + b;
        for (int i = 0; i < c; ++i) {
            char *record = base + i*16;
            int64_t handle = (int64_t)rpc_load(record, 8);
            unsigned interests = (unsigned)rpc_load(record+8, 4);
            rpc_store(record+12, 0, 4);
            if (!handle || !interests) continue;
            enum TNetKind kind = TN_ANY;
            t_u64 sock = t_net_lookup_mode(handle, TN_ANY, &kind, 0, 0);
            if (!sock || (udp ? kind != TN_UDP : (kind != TN_LISTENER && kind != TN_STREAM && !(kind == TN_PENDING && interests == 2))) || (interests & ~3U)) {
                rpc_store(record+12, 16, 4); ++ready_count; continue;
            }
            unsigned bucket = (t_u64)handle & 511U;
            while (unique_slots[bucket] && ids[unique_slots[bucket] - 1] != handle) bucket = (bucket + 1) & 511U;
            unsigned entry = unique_slots[bucket];
            short events = (short)((interests & 1 ? 0x0100 : 0) | (interests & 2 ? 0x0010 : 0));
            if (entry) fds[entry - 1].events |= events;
            else {
                fds[used] = (RpcPollFd){sock, events, 0};
                ids[used] = handle;
                entry = unique_slots[bucket] = (unsigned short)(++used);
            }
            record_slots[i] = (unsigned short)entry;
        }
        if (!used) return ready_count;
        int status = WSAPoll(fds, used, ready_count ? 0 : (int)d);
        if (status < 0) return -2;
        if (!status) return ready_count;
        for (int i = 0; i < c; ++i) {
            unsigned entry = record_slots[i];
            if (!entry) continue;
            char *record = base + i*16;
            unsigned interests = (unsigned)rpc_load(record+8, 4);
            short event = fds[entry - 1].revents;
            unsigned ready = ((event & 0x0100 ? 1 : 0) | (event & 0x0010 ? 2 : 0) |
                (event & 0x0002 ? 4 : 0) | (event & 0x0001 ? 8 : 0) | (event & 0x0004 ? 16 : 0)) & (interests | 28U);
            rpc_store(record+12, ready, 4);
            if (ready) ++ready_count;
        }
        return ready_count;
    }
    if (op == 17 || op == 18) {
        TWangStr *buf = (TWangStr *)(intptr_t)b;
        if (!buf || (buf->owner && buf->owner != buf) || c < 0 || d < 0 || d > 2147483647 ||
            (t_u64)c > buf->len || (t_u64)d > buf->len - (t_u64)c) return -2;
        int nonblocking = 0;
        t_u64 socket = t_net_lookup_mode(a, TN_STREAM, 0, 0, &nonblocking);
        if (!socket) return -2;
        if (!d) return 0;
        if (op == 18) {
            int error = 0;
            int64_t count = t_net_write(socket, buf->data + c, d, nonblocking, &error);
            return error || !count ? -2 : count;
        }
        int count = recv(socket, buf->data + c, (int)d, 0);
        if (count < 0) return nonblocking && WSAGetLastError() == T_WSAEWOULDBLOCK ? -1 : -2;
        return count;
    }
    TWangStr *dst = (TWangStr *)(intptr_t)b;
    if (!dst || c < 0 || d < 0 || d > 2147483647 || (t_u64)c > dst->len ||
        (t_u64)d > dst->len - (t_u64)c) return t_net_bad_window(c, d, dst ? dst->len : 0);
    int nonblocking = 0;
    t_u64 socket = t_net_lookup_mode(a, op == 10 ? TN_STREAM : TN_UDP, 0, 1, &nonblocking);
    if (!socket || (!d && op == 10)) return 0;
    int n = op == 10 ? recv(socket, dst->data + c, (int)d, 0)
                     : recvfrom(socket, dst->data + c, (int)d, 0, 0, 0);
    if (n < 0 && op == 11 && WSAGetLastError() == T_WSAEMSGSIZE) return d;
    if (n < 0 && op == 10 && nonblocking && WSAGetLastError() == T_WSAEWOULDBLOCK) return -1;
    if (n < 0) BYTES_ERROR("[E_TRAP_IO_UNAVAILABLE] net: recv_into failed");
    return n;
}
#endif

int64_t wang_bytes_op(int64_t op, int64_t a, int64_t b, int64_t c, int64_t d) {
    if (op == 0) {
        if (a < 0) a = 0;
        TWangStr *out = t_wstr_new(0, a);
        if (!out) BYTES_ERROR("bytes: allocation failed");
        for (int64_t i = 0; i < a; ++i) out->data[i] = 0;
        out->owner = out;
        out->owner_len = 0;
        return (intptr_t)out;
    }
    TWangStr *buf = (TWangStr *)(intptr_t)a;
    if (!buf) BYTES_ERROR("bytes: invalid buffer");
    switch (op) {
    case 1: return (int64_t)buf->len;
    case 2: case 3:
        wang_view_require_fresh(buf);
        if (b < 0 || (t_u64)b >= buf->len) BYTES_ERROR("[E_TRAP_BOUNDS] byte[] index out of bounds");
        if (op == 2) return (unsigned char)buf->data[b];
        buf->data[b] = (char)(unsigned char)c;
        return 0;
    case 4: case 5: case 12: {
        wang_view_require_fresh(buf);
        if (b < 0 || c < b || (t_u64)c > buf->len) {
            if (op == 12) BYTES_ERROR("[E_TRAP_BOUNDS] read window range out of bounds");
            BYTES_ERROR("[E_TRAP_BOUNDS] byte[] slice out of bounds");
        }
        if (op == 4) return (intptr_t)t_wstr_new(buf->data + b, c - b);
        if (op == 12 && c - b > 2147483647) BYTES_ERROR("[E_TRAP_BOUNDS] read window range out of bounds");
        /* op12 uses the caller's aligned stack slot, not a second heap header. */
        typedef char wang_read_window_header_size[(sizeof(TWangStr) == 40) ? 1 : -1];
        TWangStr *view = op == 12 ? (TWangStr *)(intptr_t)d : (TWangStr *)t_alloc(sizeof(TWangStr));
        if (!view) {
            if (op == 12) BYTES_ERROR("read window descriptor is unavailable");
            BYTES_ERROR("bytes: allocation failed");
        }
        TWangStr *ultimate = buf->owner != 0 ? buf->owner : buf;
        view->data = buf->data + b;
        view->len = view->cap = c - b;
        view->owner = ultimate;
        view->owner_len = ultimate->owner_len;
        return (intptr_t)view;
    }
    case 6: {
        wang_view_require_fresh(buf);
        t_u64 prefix = bytes_utf8_prefix((const unsigned char *)buf->data, buf->len);
        if (prefix != buf->len) {
            bytes_fail_utf8(prefix);
            return 0;
        }
        /* fall through */
    }
    case 7: return (intptr_t)t_wstr_new(buf->data, buf->len);
    case 8: {
        TWangStr *out = t_decode_crypto_hex(buf);
        if (!out) BYTES_ERROR("crypto.hex_decode_bytes: invalid hex data");
        return (intptr_t)out;
    }
    case 9: return a; /* whole-buffer view */
    /* A checked uint8 option uses zero for None and the compiler-provided
     * Some tag above the byte lane. Bounds are tested before reading data. */
    case 13:
        if (b < 0 || (t_u64)b >= buf->len) return 0;
        return c | (unsigned char)buf->data[b];
    case 14: {
        /* Only a proved, unexposed op0 owner reaches this operation. Never
         * replace a view header or invalidate storage during a scoped loan. */
        if (b < 0 || b > 2147483647 || (t_u64)b < buf->len) return 0;
        t_u64 end = (t_u64)b;
        if (end == buf->len) return 1;
        char *next = (char *)t_alloc(end + 1u);
        if (!next) return 0;
        char *previous = buf->data;
        if (buf->len) t_copy(next, previous, buf->len);
        t_zero(next + buf->len, end - buf->len + 1u);
        buf->data = next;
        buf->len = buf->cap = end;
        t_free(previous);
        {
            TWangStr *root = buf->owner != 0 ? buf->owner : buf;
            root->owner_len += 1u;
        }
        return 1;
    }
    case 15:
        /* Unlike AsString, malformed input is data, not a runtime failure. */
        return bytes_valid_utf8((const unsigned char *)buf->data, buf->len);
    case 16:
        /* Clear: truncate the backing; held views become stale and must be
         * rejected by the caller-side guard before any indexed access. */
        buf->len = 0;
        {
            TWangStr *root = buf->owner != 0 ? buf->owner : buf;
            root->owner_len += 1u;
        }
        return 0;
    default: BYTES_ERROR("unknown bytes operation");
    }
}
#undef BYTES_ERROR
