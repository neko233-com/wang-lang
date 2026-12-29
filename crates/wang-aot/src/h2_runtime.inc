/* Opt-in H2C byte-window boundary. Typed compiler lowering only; no host
 * pointer exposed to Wang. The isolated h2 archive never retains a window.
 * Mutable output requires a self-linked byte owner, not a view or string. */
extern int64_t wang_h2_open(int32_t);
extern int32_t wang_h2_close(int64_t);
extern int32_t wang_h2_feed(int64_t, const uint8_t *, int32_t);
extern int32_t wang_h2_drain(int64_t, uint8_t *, int32_t);
extern int32_t wang_h2_transport_eof(int64_t);
extern int32_t wang_h2_drive(int64_t);
extern int32_t wang_h2_status(int64_t);
extern int32_t wang_h2_next_event(int64_t, uint8_t *, int32_t);
extern int32_t wang_h2_consume(int64_t, int32_t, int32_t);
extern int32_t wang_h2_request(int64_t, const uint8_t *, int32_t, int32_t);
extern int32_t wang_h2_response(int64_t, int32_t, const uint8_t *, int32_t, int32_t);
extern int32_t wang_h2_data(int64_t, int32_t, const uint8_t *, int32_t, int32_t);
extern int32_t wang_h2_trailers(int64_t, int32_t, const uint8_t *, int32_t);
extern int32_t wang_h2_reset(int64_t, int32_t, int32_t);
extern int32_t wang_h2_goaway(int64_t);

static int wang_h2_window(int64_t descriptor, int64_t offset, int64_t length,
                          int64_t limit, int writable, uint8_t **out) {
    TWangStr *buffer = (TWangStr *)(intptr_t)descriptor;
    if (!buffer || (buffer->owner && buffer->owner != buffer) ||
        (writable && buffer->owner != buffer) ||
        buffer->len > buffer->cap || offset < 0 || length < 0 ||
        length > limit || (writable && length == 0) ||
        (uint64_t)offset > buffer->len ||
        (uint64_t)length > buffer->len - (uint64_t)offset ||
        (!buffer->data && (buffer->len || buffer->cap || length))) {
        return 0;
    }
    /* Zero-length input is valid for feed and end-of-stream DATA; Rust
     * checks operation-specific validity. Avoid null pointer arithmetic. */
    *out = length ? (uint8_t *)buffer->data + offset : NULL;
    return 1;
}

static int wang_h2_stream(int64_t value) {
    return value > 0 && value <= INT32_MAX;
}

static int wang_h2_bool(int64_t value) {
    return value == 0 || value == 1;
}

/* Single private dispatcher prevents per-operation linker shims. All
 * narrowing is checked before calling fixed-width C ABI functions. */
int64_t wang_h2_op(int64_t op, int64_t a, int64_t b, int64_t c,
                   int64_t d, int64_t e, int64_t f) {
    if (op == 0) return wang_h2_bool(a) ? wang_h2_open((int32_t)a) : -2;
    if (a <= 0) return -2;
    switch (op) {
        case 1: return wang_h2_close(a);
        case 4: return wang_h2_transport_eof(a);
        case 5: return wang_h2_drive(a);
        case 6: return wang_h2_status(a);
        case 8:
            if (!wang_h2_stream(b) || c < 0 || c > INT32_MAX) return -2;
            return wang_h2_consume(a, (int32_t)b, (int32_t)c);
        case 13:
            if (!wang_h2_stream(b) || c < 0 || c > 13) return -2;
            return wang_h2_reset(a, (int32_t)b, (int32_t)c);
        case 14: return wang_h2_goaway(a);
        default: break;
    }
    uint8_t *window = NULL;
    switch (op) {
        case 2: case 3: case 7:
            if (!wang_h2_window(b, c, d, op == 7 ? 16400 : 65536,
                                op != 2, &window)) return -2;
            if (op == 2) return wang_h2_feed(a, window, (int32_t)d);
            if (op == 3) return wang_h2_drain(a, window, (int32_t)d);
            return wang_h2_next_event(a, window, (int32_t)d);
        case 9:
            if (!wang_h2_bool(e) || !wang_h2_window(b, c, d, 16384, 0, &window)) return -2;
            return wang_h2_request(a, window, (int32_t)d, (int32_t)e);
        case 10: case 11: case 12:
            if (!wang_h2_stream(b) ||
                (op != 12 && !wang_h2_bool(f)) ||
                !wang_h2_window(c, d, e, 16384, 0, &window)) return -2;
            if (op == 10) return wang_h2_response(a, (int32_t)b, window, (int32_t)e, (int32_t)f);
            if (op == 11) return wang_h2_data(a, (int32_t)b, window, (int32_t)e, (int32_t)f);
            return wang_h2_trailers(a, (int32_t)b, window, (int32_t)e);
        default: return -2;
    }
}


#ifdef WANG_H2_COMBINED
extern unsigned int wang_h2_tls_archive_version(void);
extern int64_t wang_h2_open_https(int32_t);
int64_t wang_h2_op_https(int64_t server) {
    if (wang_h2_tls_archive_version() != 1 || !wang_h2_bool(server)) return -2;
    return wang_h2_open_https((int32_t)server);
}
#endif


#ifdef WANG_H2_EVENT_V2
extern int32_t wang_h2_next_event_with_end(int64_t, uint8_t *, int32_t);
/* Separate imported symbol: old H2 archives and old event bytes remain
 * unchanged unless caller explicitly opts into semantic header end. */
int64_t wang_h2_event_v2(int64_t op, int64_t a, int64_t b, int64_t c,
                         int64_t d, int64_t e, int64_t f) {
    (void)e; (void)f;
    uint8_t *out = NULL;
    if (op != 15 || a <= 0 || !wang_h2_window(b,c,d,16400,1,&out)) return -2;
    return wang_h2_next_event_with_end(a,out,(int32_t)d);
}
#endif
