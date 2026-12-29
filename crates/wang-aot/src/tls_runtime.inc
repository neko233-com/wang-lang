/* Opt-in hosted TLS boundary. Not included by the default runtime yet.
 * A future checked lowering may pass only a concrete owned byte[] or an
 * immutable string and scalar integers. Never expose these pointers to Wang.
 * The Rust adapter does not retain a borrow across a call. */
extern int64_t proof_client(const uint8_t *, size_t);
extern int64_t proof_server(const uint8_t *, size_t, const uint8_t *, size_t);
extern int32_t proof_config_drop(int64_t);
extern int64_t proof_open(int64_t, const uint8_t *, size_t);
extern int32_t proof_status(int64_t);
extern int32_t proof_feed(int64_t, const uint8_t *, size_t);
extern int32_t proof_drain(int64_t, uint8_t *, size_t);
extern int32_t proof_write(int64_t, const uint8_t *, size_t);
extern int32_t proof_read(int64_t, uint8_t *, size_t);
extern int32_t proof_close_notify(int64_t);
extern int32_t proof_transport_eof(int64_t);
extern int32_t proof_drop(int64_t);
#ifdef WANG_TLS_RAW
extern int64_t proof_raw_client(const uint8_t *, size_t);
#endif

#ifdef WANG_TLS_COMBINED
extern unsigned int wang_h2_tls_archive_version(void);
extern int64_t proof_h2_client(const uint8_t *, size_t);
extern int64_t proof_h2_server(const uint8_t *, size_t, const uint8_t *, size_t);
#endif

static uint8_t *wang_tls_window(int64_t handle, int64_t offset, int64_t length) {
    /* The checked type is byte[]. Constructors may use a self link or the
     * ordinary unlinked owned header (e.g. FsReadByteBuf, HexDecodeBytes).
     * Only views link another header; never accept one. */
    TWangStr *buffer = (TWangStr *)(intptr_t)handle;
    if (!buffer || (buffer->owner && buffer->owner != buffer) || !buffer->data || buffer->len > buffer->cap ||
        offset < 0 || length <= 0 || length > 16384 ||
        (uint64_t)offset > buffer->len || (uint64_t)length > buffer->len - (uint64_t)offset) {
        return NULL;
    }
    return (uint8_t *)buffer->data + offset;
}

/* Stable local operation mapping, intentionally private until checked
 * lowering and opt-in archive resolution are implemented. */
int64_t wang_tls_op(int64_t op, int64_t a, int64_t b, int64_t c, int64_t d) {
#ifdef WANG_TLS_COMBINED
    if (wang_h2_tls_archive_version() != 1) return -2;
#endif
    if (op == 0 || op == 1) {
        TWangStr *first = (TWangStr *)(intptr_t)a;
        if (!first || first->len > 16384) return -2;
        uint8_t *p = wang_tls_window(a, 0, (int64_t)first->len);
        if (!p) return -2;
        if (op == 0) return proof_client(p, first->len);
        TWangStr *second = (TWangStr *)(intptr_t)b;
        if (!second || second->len > 16384) return -2;
        uint8_t *q = wang_tls_window(b, 0, (int64_t)second->len);
        return q ? proof_server(p, first->len, q, second->len) : -2;
    }
    if (op == 2) {
        if (!b) return proof_open(a, NULL, 0);
        TWangStr *name = (TWangStr *)(intptr_t)b;
        if (name->owner || !name->data || !name->len || name->len > 253 || name->len > name->cap) return -2;
        return proof_open(a, (const uint8_t *)name->data, name->len);
    }
    switch (op) {
        case 3: return proof_config_drop(a);
        case 4: return proof_status(a);
        case 9: return proof_close_notify(a);
        case 10: return proof_transport_eof(a);
        case 11: return proof_drop(a);
        default: break;
    }
    if (op < 5 || op > 8) return -2;
    uint8_t *p = wang_tls_window(b, c, d);
    if (!p) return -2;
    switch (op) {
        case 5: return proof_feed(a,p,(size_t)d);
        case 6: return proof_drain(a,p,(size_t)d);
        case 7: return proof_write(a,p,(size_t)d);
        case 8: return proof_read(a,p,(size_t)d);
        default: return -2;
    }
}


#ifdef WANG_TLS_COMBINED
/* Separate imported symbol means pure HTTP/1 TLS preserves its existing
 * archive ABI; H2 ALPN can only resolve via the explicit combined archive. */
int64_t wang_tls_h2_config(int64_t server, int64_t a, int64_t b) {
    if (wang_h2_tls_archive_version() != 1 || (server != 0 && server != 1)) return -2;
    TWangStr *first = (TWangStr *)(intptr_t)a;
    if (!first || first->len > 16384) return -2;
    uint8_t *p = wang_tls_window(a, 0, (int64_t)first->len);
    if (!p) return -2;
    if (!server) return proof_h2_client(p, first->len);
    TWangStr *second = (TWangStr *)(intptr_t)b;
    if (!second || second->len > 16384) return -2;
    uint8_t *q = wang_tls_window(b, 0, (int64_t)second->len);
    return q ? proof_h2_server(p, first->len, q, second->len) : -2;
}
#endif

#ifdef WANG_TLS_RAW
/* Link this symbol only when the native object explicitly requests raw TLS.
 * Existing HTTP/H2-only builds do not need the new archive symbol. */
int64_t wang_tls_raw_config(int64_t a) {
#ifdef WANG_TLS_COMBINED
    if (wang_h2_tls_archive_version() != 1) return -2;
#endif
    TWangStr *first = (TWangStr *)(intptr_t)a;
    if (!first || first->len > 16384) return -2;
    uint8_t *p = wang_tls_window(a, 0, (int64_t)first->len);
    return p ? proof_raw_client(p, first->len) : -2;
}
#endif
