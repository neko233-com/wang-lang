/* Compiler-owned Windows x64 stock0 CPU window provider.
 * Win32/GDI only: own HWND, top-down 32-bit DIB sections, WGCP/1 present
 * transactions, WGIE/1 bounded input queue, WGW1/1 info. No D3D/GPU,
 * no external runtime, no arbitrary symbol dispatch, no screen capture. */
#define WINVER 0x0A00
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <imm.h>
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include "GuiCpuWindowProvider.h"

/* The same checked freestanding allocator used by the typed byte carrier.
 * Large path buffers and DWORD-aligned icon data never use the UI stack. */
extern void *wang_rt_alloc(size_t);
extern void wang_rt_free(void *);

#define WG_MAX_WINDOWS 2
#define WG_MAX_QUEUE 64
#define WG_MAX_TEXT 1024
#define WG_MAX_POLL_BYTES 20528
#define WG_MAX_BACKING_PIXELS 8388608ULL
#define WG_MAX_BACKING_BYTES (64ULL * 1024ULL * 1024ULL)
#define WG_TILE_EXTENT 128u
#define WG_BACKING_LIMIT 64

typedef struct QEvent {
    uint8_t kind;
    uint8_t flags;
    uint16_t modifiers;
    int64_t seq;
    int64_t time_us;
    int32_t xq8, yq8;
    int32_t a, b, c, d;
    uint32_t text_len;
    char text[WG_MAX_TEXT];
} QEvent;

typedef struct Backing {
    HBITMAP bmp;
    HDC dc;
    HGDIOBJ old;
    uint8_t *bits;
    uint32_t w, h;
    size_t bytes;
    int valid;
} Backing;

typedef struct Win {
    int used;
    int initializing;
    uint64_t handle;
    uint64_t owner;
    HWND hwnd;
    HICON large_icon, small_icon;
    int32_t show_policy;
    uint32_t tile_extent;
    int visible, focused, metrics_valid, frame_ready;
    int64_t epoch, active_rev, last_issued, painted_rev;
    uint32_t w, h, lw_q8, lh_q8;
    Backing active;
    Backing pending;
    int pending_valid, pending_zero;
    int64_t pe_epoch, pe_rev;
    uint32_t pe_w, pe_h, pe_extent, pe_dirty, pe_tiles;
    uint32_t pe_expected[8];
    uint32_t pe_written[8];
    int overflow;
    int64_t overflow_last;
    int64_t next_seq, delivered;
    uint32_t buttons;
    int64_t last_time_us;
    QEvent queue[WG_MAX_QUEUE];
    int qcount;
    uint32_t qpayload;
    int ime_preedit;
    uint16_t high_surrogate;
} Win;

static SRWLOCK g_lock = SRWLOCK_INIT;
static Win g_wins[WG_MAX_WINDOWS];
static uint64_t g_serial = 0;
static uint64_t g_owner_serial = 0;
static DWORD g_owner_tls = TLS_OUT_OF_INDEXES;
/* Creation is serialized by g_lock. Owner-thread resize can retire a DIB
 * during dispatch without that lock, so charge and retire atomically. */
static volatile LONG64 g_backing_bytes = 0;
static int g_class_ready = 0;

static uint64_t owner_token(int create) {
    if (g_owner_tls == TLS_OUT_OF_INDEXES) {
        if (!create) return 0;
        DWORD idx = TlsAlloc();
        if (idx == TLS_OUT_OF_INDEXES) return 0;
        g_owner_tls = idx;
    }
    uint64_t v = (uint64_t)(uintptr_t)TlsGetValue(g_owner_tls);
    if (v == 0 && create) {
        v = ++g_owner_serial;
        if (v == 0) v = ++g_owner_serial;
        if (!TlsSetValue(g_owner_tls, (LPVOID)(uintptr_t)v)) return 0;
    }
    return v;
}

static int64_t now_micros(void) {
    LARGE_INTEGER f, c;
    if (!QueryPerformanceFrequency(&f) || f.QuadPart <= 0) return 0;
    QueryPerformanceCounter(&c);
    return (int64_t)((c.QuadPart / f.QuadPart) * 1000000LL +
                     ((c.QuadPart % f.QuadPart) * 1000000LL) / f.QuadPart);
}

static uint16_t rd16(const uint8_t *p) {
    return (uint16_t)(p[0] | ((uint16_t)p[1] << 8));
}
static uint32_t rd32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8) | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
}
static int64_t rd64(const uint8_t *p) {
    uint64_t u = (uint64_t)rd32(p) | ((uint64_t)rd32(p + 4) << 32);
    return (int64_t)u;
}
static void wr16(uint8_t *p, uint16_t v) { p[0] = (uint8_t)v; p[1] = (uint8_t)(v >> 8); }
static void wr32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)v; p[1] = (uint8_t)(v >> 8); p[2] = (uint8_t)(v >> 16); p[3] = (uint8_t)(v >> 24);
}
static void wr64(uint8_t *p, int64_t v) { wr32(p, (uint32_t)(uint64_t)v); wr32(p + 4, (uint32_t)((uint64_t)v >> 32)); }

static int valid_utf8(const uint8_t *s, size_t n) {
    size_t i = 0;
    while (i < n) {
        uint8_t c = s[i];
        if (c == 0) return 0;
        if (c < 0x80) { i++; continue; }
        size_t need;
        uint32_t cp;
        if ((c & 0xe0) == 0xc0) { need = 2; cp = c & 0x1f; if (cp == 0) return 0; }
        else if ((c & 0xf0) == 0xe0) { need = 3; cp = c & 0x0f; }
        else if ((c & 0xf8) == 0xf0) { need = 4; cp = c & 0x07; }
        else return 0;
        if (i + need > n) return 0;
        for (size_t k = 1; k < need; k++) {
            if ((s[i + k] & 0xc0) != 0x80) return 0;
            cp = (cp << 6) | (s[i + k] & 0x3f);
        }
        if ((need == 3 && cp < 0x800) || (need == 4 && cp < 0x10000) ||
            cp > 0x10ffff || (cp >= 0xd800 && cp <= 0xdfff)) return 0;
        i += need;
    }
    return 1;
}

static void destroy_backing(Backing *b) {
    if (!b->valid && !b->bmp && !b->dc) { b->bits = NULL; b->w = b->h = 0; b->bytes = 0; return; }
    if (b->dc && b->old) SelectObject(b->dc, b->old);
    if (b->bmp) DeleteObject(b->bmp);
    if (b->dc) DeleteDC(b->dc);
    if (b->bytes) InterlockedExchangeAdd64(&g_backing_bytes, -(LONG64)b->bytes);
    memset(b, 0, sizeof(*b));
}

static int make_backing(Backing *b, uint32_t w, uint32_t h, Backing *copy_from) {
    if (w < 1 || h < 1 || w > 4096 || h > 4096) return WG_INVALID;
    uint64_t px = (uint64_t)w * (uint64_t)h;
    uint64_t bytes = px * 4ULL;
    if (px > WG_MAX_BACKING_PIXELS || bytes > WG_MAX_BACKING_BYTES) return WG_LIMIT;
    if ((uint64_t)InterlockedExchangeAdd64(&g_backing_bytes, 0) + bytes > WG_MAX_BACKING_BYTES) return WG_LIMIT;
    memset(b, 0, sizeof(*b));
    BITMAPINFO bmi;
    memset(&bmi, 0, sizeof(bmi));
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = (LONG)w;
    bmi.bmiHeader.biHeight = -(LONG)h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    void *bits = NULL;
    b->bmp = CreateDIBSection(NULL, &bmi, DIB_RGB_COLORS, &bits, NULL, 0);
    if (!b->bmp || !bits) { if (b->bmp) DeleteObject(b->bmp); memset(b, 0, sizeof(*b)); return WG_DEVICE; }
    b->bits = (uint8_t *)bits;
    b->dc = CreateCompatibleDC(NULL);
    if (!b->dc) { DeleteObject(b->bmp); memset(b, 0, sizeof(*b)); return WG_DEVICE; }
    b->old = SelectObject(b->dc, b->bmp);
    if (!b->old) { DeleteDC(b->dc); DeleteObject(b->bmp); memset(b, 0, sizeof(*b)); return WG_DEVICE; }
    b->w = w; b->h = h; b->bytes = (size_t)bytes; b->valid = 1;
    InterlockedExchangeAdd64(&g_backing_bytes, (LONG64)bytes);
    if (copy_from && copy_from->valid && copy_from->w == w && copy_from->h == h) {
        memcpy(b->bits, copy_from->bits, b->bytes);
    } else {
        memset(b->bits, 0, b->bytes);
    }
    return WG_OK;
}

static void cancel_pending(Win *w) {
    if (!w->pending_valid) return;
    destroy_backing(&w->pending);
    w->pending_valid = 0;
    w->pending_zero = 0;
    memset(w->pe_expected, 0, sizeof(w->pe_expected));
    memset(w->pe_written, 0, sizeof(w->pe_written));
    w->pe_dirty = 0;
}

static void reset_stream(Win *w, int64_t seq) {
    w->overflow = 1;
    w->overflow_last = seq;
    w->qcount = 0;
    w->qpayload = 0;
}

static void enqueue_event(Win *w, uint8_t kind, uint8_t flags, uint16_t mods,
                          int32_t xq8, int32_t yq8, int32_t a, int32_t b,
                          int32_t c, int32_t d, const char *text, size_t text_len) {
    if (w->next_seq == INT64_MAX) return; /* Poll fails closed on exhaustion. */
    int64_t seq = w->next_seq++;
    if (w->overflow) { w->overflow_last = seq; return; }
    if (text_len > WG_MAX_TEXT || !valid_utf8((const uint8_t *)text, text_len) ||
        w->qcount >= WG_MAX_QUEUE || w->qpayload + (uint32_t)text_len > 16384) {
        reset_stream(w, seq);
        return;
    }
    int64_t t = now_micros();
    if (t < w->last_time_us) t = w->last_time_us;
    w->last_time_us = t;
    QEvent *e = &w->queue[w->qcount++];
    e->kind = kind; e->flags = flags; e->modifiers = mods;
    e->seq = seq; e->time_us = t;
    e->xq8 = xq8; e->yq8 = yq8; e->a = a; e->b = b; e->c = c; e->d = d;
    e->text_len = (uint32_t)text_len;
    if (text_len) memcpy(e->text, text, text_len);
    w->qpayload += (uint32_t)text_len;
}

static void cancel_pointer(Win *w) {
    if (!w->buttons) return;
    w->buttons = 0;
    if (GetCapture() == w->hwnd) ReleaseCapture();
    enqueue_event(w, 14, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
}

static void cancel_interaction(Win *w) {
    cancel_pointer(w);
    w->high_surrogate = 0;
    if (w->ime_preedit) {
        w->ime_preedit = 0;
        enqueue_event(w, 9, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
    }
}

static void enqueue_reset_snapshot(Win *w) {
    w->overflow = 0;
    w->qcount = 0;
    w->qpayload = 0;
    if (w->metrics_valid) {
        enqueue_event(w, 11, 0, 0, 0, 0, (int32_t)w->w, (int32_t)w->h,
                      (int32_t)w->lw_q8, (int32_t)w->lh_q8, "", 0);
    }
    enqueue_event(w, 13, 0, 0, 0, 0, w->visible ? 1 : 0, 0, 0, 0, "", 0);
    enqueue_event(w, 10, 0, 0, 0, 0, w->focused ? 1 : 0, 0, 0, 0, "", 0);
}

static uint16_t query_modifiers(void) {
    uint16_t m = 0;
    if (GetKeyState(VK_SHIFT) & 0x8000) m |= 1;
    if (GetKeyState(VK_CONTROL) & 0x8000) m |= 2;
    if (GetKeyState(VK_MENU) & 0x8000) m |= 4;
    if ((GetKeyState(VK_LWIN) & 0x8000) || (GetKeyState(VK_RWIN) & 0x8000)) m |= 8;
    if (GetKeyState(VK_CAPITAL) & 1) m |= 16;
    return m;
}

/* WGIE A is USB HID physical position, independent of active layout. B
 * carries the original virtual key for diagnostics, never text. */
static int32_t key_hid(LPARAM lp) {
    static const uint8_t set1[] = {
         0,41,30,31,32,33,34,35,36,37,38,39,45,46,42,43,
        20,26, 8,21,23,28,24,12,18,19,47,48,40,224,4,22,
         7, 9,10,11,13,14,15,51,52,53,225,49,29,27,6,25,
         5,17,16,54,55,56,229,85,226,44,57,58,59,60,61,62,
        63,64,65,66,67,83,71,95,96,97,86,92,93,94,87,89,
        90,91,98,99,0,0,100,68,69
    };
    unsigned scan = ((uintptr_t)lp >> 16) & 0xff;
    if (!(lp & (1L << 24))) return scan < sizeof(set1) ? set1[scan] : 0;
    switch (scan) {
        case 0x1c: return 88; case 0x1d: return 228;
        case 0x35: return 84; case 0x37: return 70; case 0x38: return 230;
        case 0x45: return 83; case 0x47: return 74; case 0x48: return 82;
        case 0x49: return 75; case 0x4b: return 80; case 0x4d: return 79;
        case 0x4f: return 77; case 0x50: return 81; case 0x51: return 78;
        case 0x52: return 73; case 0x53: return 76;
        case 0x5b: return 227; case 0x5c: return 231; case 0x5d: return 101;
        default: return 0;
    }
}

static void update_client_metrics(Win *w, int emit_event, int bump_epoch) {
    RECT rc;
    uint32_t nw = 0, nh = 0, lw = 0, lh = 0, extent = WG_TILE_EXTENT;
    UINT dpi = GetDpiForWindow(w->hwnd);
    int valid = 0;
    if (!IsIconic(w->hwnd) && GetClientRect(w->hwnd, &rc) && dpi >= 48 && dpi <= 960) {
        nw = (uint32_t)(rc.right - rc.left);
        nh = (uint32_t)(rc.bottom - rc.top);
        if (nw && nh && nw <= 4096 && nh <= 4096 && (uint64_t)nw * nh <= WG_MAX_BACKING_PIXELS) {
            lw = (uint32_t)(((uint64_t)nw * 256 * 96 + dpi / 2) / dpi);
            lh = (uint32_t)(((uint64_t)nh * 256 * 96 + dpi / 2) / dpi);
            if (((nw + 127) / 128) * ((nh + 127) / 128) > 256) extent = 256;
            valid = lw && lh && lw <= 1048576 && lh <= 1048576;
        }
    }
    if (!valid) nw = nh = lw = lh = 0;
    if (w->metrics_valid == valid && nw == w->w && nh == w->h &&
        lw == w->lw_q8 && lh == w->lh_q8) return;
    if (bump_epoch) {
        cancel_interaction(w);
        cancel_pending(w);
        destroy_backing(&w->active);
        /* ActiveRevision remains historical until a complete new commit.
         * WM_DPICHANGED can synchronously trigger WM_SIZE: only one epoch. */
        w->epoch++;
        w->frame_ready = 0;
        w->painted_rev = 0;
    }
    w->metrics_valid = valid;
    w->w = nw; w->h = nh; w->lw_q8 = lw; w->lh_q8 = lh;
    w->tile_extent = extent;
    if (emit_event && valid)
        enqueue_event(w, 11, 0, 0, 0, 0, (int32_t)nw, (int32_t)nh, (int32_t)lw, (int32_t)lh, "", 0);
}

static int paint_client(Win *w, HDC dc) {
    if (!w->active.valid || !w->metrics_valid || !w->frame_ready ||
        w->active.w != w->w || w->active.h != w->h) {
        RECT rc;
        if (GetClientRect(w->hwnd, &rc)) PatBlt(dc, 0, 0, rc.right, rc.bottom, BLACKNESS);
        return 0;
    }
    return BitBlt(dc, 0, 0, (int)w->w, (int)w->h, w->active.dc, 0, 0, SRCCOPY) && GdiFlush();
}

static void utf8_from_codepoint(uint32_t cp, char out[4], size_t *n) {
    if (cp <= 0x7f) { out[0] = (char)cp; *n = 1; }
    else if (cp <= 0x7ff) { out[0] = (char)(0xc0 | (cp >> 6)); out[1] = (char)(0x80 | (cp & 0x3f)); *n = 2; }
    else if (cp <= 0xffff) {
        out[0] = (char)(0xe0 | (cp >> 12)); out[1] = (char)(0x80 | ((cp >> 6) & 0x3f));
        out[2] = (char)(0x80 | (cp & 0x3f)); *n = 3;
    } else {
        out[0] = (char)(0xf0 | (cp >> 18)); out[1] = (char)(0x80 | ((cp >> 12) & 0x3f));
        out[2] = (char)(0x80 | ((cp >> 6) & 0x3f)); out[3] = (char)(0x80 | (cp & 0x3f)); *n = 4;
    }
}

static void ime_update_preedit(Win *w) {
    HIMC himc = ImmGetContext(w->hwnd);
    if (!himc) return;
    uint16_t source[WG_MAX_TEXT];
    char text[WG_MAX_TEXT];
    LONG count = ImmGetCompositionStringW(himc, GCS_COMPSTR, NULL, 0);
    LONG cursor = ImmGetCompositionStringW(himc, GCS_CURSORPOS, NULL, 0);
    LONG got = 0;
    if (count > 0 && count <= (LONG)sizeof(source) && (count & 1) == 0)
        got = ImmGetCompositionStringW(himc, GCS_COMPSTR, source, (DWORD)sizeof(source));
    ImmReleaseContext(w->hwnd, himc);
    if (count == 0) {
        if (w->ime_preedit) enqueue_event(w, 9, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
        w->ime_preedit = 0;
        return;
    }
    /* One preedit update is indivisible. Oversize or malformed text resets
     * the stream, never reports a truncated selection or a false commit. */
    int valid = got > 0 && got == count && cursor >= 0 && cursor <= got / 2;
    int32_t caret = -1;
    size_t used = 0;
    for (int i = 0; valid && i < got / 2;) {
        if (cursor == i) caret = (int32_t)used;
        uint32_t cp = source[i++];
        if (cp >= 0xd800 && cp <= 0xdbff && i < got / 2 &&
            source[i] >= 0xdc00 && source[i] <= 0xdfff) {
            cp = 0x10000 + ((cp - 0xd800) << 10) + (source[i++] - 0xdc00);
        }
        if ((cp >= 0xd800 && cp <= 0xdfff) || cp == 127 ||
            (cp < 32 && cp != 9 && cp != 10 && cp != 13)) { valid = 0; break; }
        char b[4]; size_t n;
        utf8_from_codepoint(cp, b, &n);
        if (used + n > sizeof(text)) { valid = 0; break; }
        memcpy(text + used, b, n);
        used += n;
    }
    if (cursor == got / 2) caret = (int32_t)used;
    if (valid && caret >= 0) {
        enqueue_event(w, 8, 0, 0, 0, 0, caret, 0, 0, 0, text, used);
        w->ime_preedit = 1;
    } else if (w->next_seq < INT64_MAX) reset_stream(w, w->next_seq++);
}

static LRESULT CALLBACK wnd_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    Win *w = (Win *)(uintptr_t)GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if (msg == WM_NCCREATE) {
        CREATESTRUCTW *cs = (CREATESTRUCTW *)(void *)lp;
        w = (Win *)(void *)cs->lpCreateParams;
        if (!w) return 0;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (LONG_PTR)(uintptr_t)w);
        w->hwnd = hwnd;
        return 1;
    }
    if (!w) return DefWindowProcW(hwnd, msg, wp, lp);
    if (w->initializing) return DefWindowProcW(hwnd, msg, wp, lp);
    switch (msg) {
        case WM_CLOSE:
            enqueue_event(w, 12, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
            return 0;
        case WM_SIZE: {
            int visible = wp != SIZE_MINIMIZED && IsWindowVisible(hwnd);
            if (visible != w->visible) {
                w->visible = visible;
                enqueue_event(w, 13, 0, 0, 0, 0, visible, 0, 0, 0, "", 0);
            }
            update_client_metrics(w, 1, 1);
            return 0;
        }
        case WM_DPICHANGED: {
            RECT *sug = (RECT *)(void *)lp;
            if (sug) SetWindowPos(hwnd, NULL, sug->left, sug->top,
                                  sug->right - sug->left, sug->bottom - sug->top,
                                  SWP_NOZORDER | SWP_NOACTIVATE);
            update_client_metrics(w, 1, 1);
            return 0;
        }
        case WM_SHOWWINDOW:
            if (!wp) cancel_interaction(w);
            if (w->visible != (wp && !IsIconic(hwnd))) {
                w->visible = wp && !IsIconic(hwnd);
                enqueue_event(w, 13, 0, 0, 0, 0, w->visible, 0, 0, 0, "", 0);
            }
            return 0;
        case WM_SETFOCUS:
            w->focused = 1;
            enqueue_event(w, 10, 0, 0, 0, 0, 1, 0, 0, 0, "", 0);
            return 0;
        case WM_KILLFOCUS:
            w->focused = 0;
            cancel_interaction(w);
            enqueue_event(w, 10, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
            return 0;
        case WM_GETMINMAXINFO: {
            MINMAXINFO *mmi = (MINMAXINFO *)(void *)lp;
            mmi->ptMaxTrackSize.x = 4096;
            mmi->ptMaxTrackSize.y = 4096;
            if (mmi->ptMinTrackSize.x < 1) mmi->ptMinTrackSize.x = 1;
            if (mmi->ptMinTrackSize.y < 1) mmi->ptMinTrackSize.y = 1;
            return 0;
        }
        case WM_ERASEBKGND:
            return 1;
        case WM_PAINT: {
            PAINTSTRUCT ps;
            HDC dc = BeginPaint(hwnd, &ps);
            int painted = dc && paint_client(w, dc);
            EndPaint(hwnd, &ps);
            if (painted) w->painted_rev = w->active_rev;
            return 0;
        }
        case WM_PRINTCLIENT:
            if ((lp & PRF_CLIENT) != 0 || lp == 0) return paint_client(w, (HDC)(uintptr_t)wp);
            return 0;
        case WM_CAPTURECHANGED:
        case WM_CANCELMODE:
            cancel_pointer(w);
            return DefWindowProcW(hwnd, msg, wp, lp);
        case WM_NCHITTEST:
            if (!w->show_policy) return HTTRANSPARENT;
            return DefWindowProcW(hwnd, msg, wp, lp);
        case WM_MOUSEMOVE:
        case WM_LBUTTONDOWN: case WM_LBUTTONUP:
        case WM_RBUTTONDOWN: case WM_RBUTTONUP:
        case WM_MBUTTONDOWN: case WM_MBUTTONUP:
        case WM_XBUTTONDOWN: case WM_XBUTTONUP: {
            if (!w->show_policy || !w->metrics_valid || !w->visible) return 0;
            int x = (int16_t)(short)LOWORD(lp), y = (int16_t)(short)HIWORD(lp);
            int32_t xq8 = (int32_t)((int64_t)x * 256);
            int32_t yq8 = (int32_t)((int64_t)y * 256);
            if (msg == WM_MOUSEMOVE) {
                enqueue_event(w, 1, 0, query_modifiers(), xq8, yq8, 0, 0, 0, 0, "", 0);
            } else {
                int down = (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN || msg == WM_XBUTTONDOWN);
                int32_t button = 1;
                if (msg == WM_RBUTTONDOWN || msg == WM_RBUTTONUP) button = 2;
                else if (msg == WM_MBUTTONDOWN || msg == WM_MBUTTONUP) button = 3;
                else if (msg == WM_XBUTTONDOWN || msg == WM_XBUTTONUP) button = (HIWORD(wp) == XBUTTON2) ? 5 : 4;
                uint32_t bit = 1u << (button - 1);
                if (down) {
                    if (!w->buttons) SetCapture(hwnd);
                    if (GetCapture() != hwnd) {
                        enqueue_event(w, 14, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
                        return 0;
                    }
                    w->buttons |= bit;
                } else {
                    if (!(w->buttons & bit)) return 0;
                    w->buttons &= ~bit;
                    if (!w->buttons && GetCapture() == hwnd) ReleaseCapture();
                }
                enqueue_event(w, (uint8_t)(down ? 2 : 3), 0, query_modifiers(), xq8, yq8, button, 0, 0, 0, "", 0);
            }
            return 0;
        }
        case WM_MOUSEWHEEL:
        case WM_MOUSEHWHEEL: {
            int delta = (int16_t)(short)HIWORD(wp);
            POINT pt; pt.x = (int16_t)(short)LOWORD(lp); pt.y = (int16_t)(short)HIWORD(lp);
            if (!w->show_policy || !w->metrics_valid || !w->visible || !delta || !ScreenToClient(hwnd, &pt)) return 0;
            if (pt.x < -1000000 || pt.x > 1000000 || pt.y < -1000000 || pt.y > 1000000) return 0;
            int32_t xq8 = (int32_t)((int64_t)pt.x * 256);
            int32_t yq8 = (int32_t)((int64_t)pt.y * 256);
            int32_t q = (int32_t)((int64_t)delta * 256 * 3 / 4);
            if (msg == WM_MOUSEWHEEL) enqueue_event(w, 4, 0, query_modifiers(), xq8, yq8, 0, -q, 0, 0, "", 0);
            else enqueue_event(w, 4, 0, query_modifiers(), xq8, yq8, q, 0, 0, 0, "", 0);
            return 0;
        }
        case WM_KEYDOWN:
        case WM_SYSKEYDOWN: {
            uint32_t vk = (uint32_t)wp;
            uint8_t flags = (lp & (1LL << 30)) ? 1 : 0;
            if (w->show_policy && w->focused && vk <= 65535)
                enqueue_event(w, 5, flags, query_modifiers(), 0, 0, key_hid(lp), (int32_t)vk, 0, 0, "", 0);
            if (msg == WM_SYSKEYDOWN) return DefWindowProcW(hwnd, msg, wp, lp);
            return 0;
        }
        case WM_KEYUP:
        case WM_SYSKEYUP: {
            uint32_t vk = (uint32_t)wp;
            if (w->show_policy && w->focused && vk <= 65535)
                enqueue_event(w, 6, 0, query_modifiers(), 0, 0, key_hid(lp), (int32_t)vk, 0, 0, "", 0);
            if (msg == WM_SYSKEYUP) return DefWindowProcW(hwnd, msg, wp, lp);
            return 0;
        }
        case WM_CHAR: {
            if (!w->show_policy || !w->focused) return 0;
            uint32_t unit = (uint32_t)wp & 0xffffu;
            if (unit >= 0xd800 && unit <= 0xdbff) {
                w->high_surrogate = (uint16_t)unit;
                return 0;
            }
            uint32_t cp = unit;
            if (w->high_surrogate) {
                if (unit >= 0xdc00 && unit <= 0xdfff) {
                    cp = 0x10000 + (((uint32_t)w->high_surrogate - 0xd800) << 10) + (unit - 0xdc00);
                }
                w->high_surrogate = 0;
            }
            if (cp < 0x20 || cp == 0x7f) return 0;
            char b[4]; size_t n = 0;
            utf8_from_codepoint(cp, b, &n);
            enqueue_event(w, 7, 0, 0, 0, 0, 0, 0, 0, 0, b, n);
            return 0;
        }
        case WM_IME_STARTCOMPOSITION:
            w->ime_preedit = 0;
            return DefWindowProcW(hwnd, msg, wp, lp);
        case WM_IME_COMPOSITION:
            if (w->show_policy && w->focused && (lp & GCS_COMPSTR)) ime_update_preedit(w);
            return DefWindowProcW(hwnd, msg, wp, lp);
        case WM_IME_ENDCOMPOSITION:
            if (w->ime_preedit) {
                enqueue_event(w, 9, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
                w->ime_preedit = 0;
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        default:
            return DefWindowProcW(hwnd, msg, wp, lp);
    }
}

static Win *find_window(int64_t handle, uint64_t owner, int32_t *err) {
    if (handle <= 0) { *err = WG_INVALID; return NULL; }
    for (int i = 0; i < WG_MAX_WINDOWS; i++) {
        if (g_wins[i].used && g_wins[i].handle == (uint64_t)handle) {
            if (g_wins[i].owner != owner) { *err = WG_OWNER; return NULL; }
            *err = WG_OK;
            return &g_wins[i];
        }
    }
    *err = WG_STALE;
    return NULL;
}

static void clear_window(Win *w) {
    cancel_pending(w);
    destroy_backing(&w->active);
    if (w->large_icon) DestroyIcon(w->large_icon);
    if (w->small_icon) DestroyIcon(w->small_icon);
    memset(w, 0, sizeof(*w));
}

static DPI_AWARENESS_CONTEXT enter_window_dpi(void) {
    DPI_AWARENESS_CONTEXT prior = SetThreadDpiAwarenessContext((DPI_AWARENESS_CONTEXT)(intptr_t)-4);
    if (!prior) prior = SetThreadDpiAwarenessContext((DPI_AWARENESS_CONTEXT)(intptr_t)-3);
    return prior;
}

int32_t wg_cpu_window_open(int32_t logical_width, int32_t logical_height,
                           const char *title, size_t title_len,
                           int32_t show_policy, int64_t *out_handle) {
    if (!out_handle) return WG_INVALID;
    *out_handle = 0;
    if (logical_width < 1 || logical_height < 1 || logical_width > 4096 ||
        logical_height > 4096 || (show_policy != 0 && show_policy != 1) ||
        title_len > 1024 || (!title && title_len != 0)) return WG_INVALID;
    if (title_len && !valid_utf8((const uint8_t *)title, title_len)) return WG_INVALID;
    AcquireSRWLockExclusive(&g_lock);
    uint64_t owner = owner_token(1);
    if (!owner) { ReleaseSRWLockExclusive(&g_lock); return WG_OWNER; }
    int slot = -1;
    for (int i = 0; i < WG_MAX_WINDOWS; i++) if (!g_wins[i].used) { slot = i; break; }
    if (slot < 0 || g_serial >= UINT32_MAX) { ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT; }
    Win *w = &g_wins[slot];
    memset(w, 0, sizeof(*w));
    w->used = 1;
    w->owner = owner;
    w->handle = (0x57494E31ULL << 32) | (++g_serial & 0xffffffffULL);
    if (w->handle <= 0) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT; }
    w->show_policy = show_policy;
    w->tile_extent = WG_TILE_EXTENT;
    w->epoch = 1;
    w->next_seq = 1;
    w->initializing = 1;

    if (!g_class_ready) {
        WNDCLASSEXW wc;
        memset(&wc, 0, sizeof(wc));
        wc.cbSize = sizeof(wc);
        wc.style = CS_HREDRAW | CS_VREDRAW;
        wc.lpfnWndProc = wnd_proc;
        wc.hInstance = GetModuleHandleW(NULL);
        wc.hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW);
        wc.lpszClassName = L"WangCpuWindow1";
        if (!RegisterClassExW(&wc)) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_DEVICE; }
        g_class_ready = 1;
    }
    wchar_t wtitle[1025];
    int wn = 0;
    if (title_len) {
        wn = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, title, (int)title_len, wtitle, 1024);
        if (wn <= 0 || wn > 1024) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    }
    if (!wn) { wtitle[0] = L'W'; wtitle[1] = L'a'; wtitle[2] = L'n'; wtitle[3] = L'g'; wn = 4; }
    wtitle[wn] = 0;

    /* Windows 10 1607+: scope awareness to creation. An HWND retains its
     * creation context and USER32 restores it for each window callback. */
    DPI_AWARENESS_CONTEXT previous = enter_window_dpi();
    if (!previous) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_UNSUPPORTED; }
    UINT dpi = GetDpiForSystem();
    uint64_t pxw = ((uint64_t)logical_width * dpi + 48) / 96;
    uint64_t pxh = ((uint64_t)logical_height * dpi + 48) / 96;
    if (!pxw || !pxh || pxw > 4096 || pxh > 4096 || pxw * pxh > WG_MAX_BACKING_PIXELS) {
        SetThreadDpiAwarenessContext(previous);
        clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT;
    }
    DWORD style = show_policy == 1 ? WS_OVERLAPPEDWINDOW : WS_POPUP;
    DWORD ex = show_policy == 1 ? WS_EX_APPWINDOW : (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW);
    RECT rc = {0, 0, (LONG)pxw, (LONG)pxh};
    HWND hwnd = NULL;
    if (AdjustWindowRectExForDpi(&rc, style, FALSE, ex, dpi)) {
        hwnd = CreateWindowExW(ex, L"WangCpuWindow1", wtitle, style, 80, show_policy ? 80 : 500,
                               rc.right - rc.left, rc.bottom - rc.top,
                               NULL, NULL, GetModuleHandleW(NULL), w);
    }
    if (!hwnd) {
        SetThreadDpiAwarenessContext(previous);
        clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_DEVICE;
    }
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    if (show_policy == 0) SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    else SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    update_client_metrics(w, 0, 0);
    SetThreadDpiAwarenessContext(previous);
    if (!w->metrics_valid) {
        DestroyWindow(hwnd); clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT;
    }
    w->initializing = 0;
    w->visible = IsWindowVisible(hwnd) ? 1 : 0;
    w->focused = (GetFocus() == hwnd) ? 1 : 0;
    w->last_time_us = now_micros();
    enqueue_event(w, 13, 0, 0, 0, 0, w->visible ? 1 : 0, 0, 0, 0, "", 0);
    enqueue_event(w, 11, 0, 0, 0, 0, (int32_t)w->w, (int32_t)w->h, (int32_t)w->lw_q8, (int32_t)w->lh_q8, "", 0);
    enqueue_event(w, 10, 0, 0, 0, 0, w->focused ? 1 : 0, 0, 0, 0, "", 0);
    *out_handle = (int64_t)w->handle;
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_info(int64_t handle, uint8_t out[80]) {
    if (!out) return WG_INVALID;
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    memset(out, 0, 80);
    out[0] = 'W'; out[1] = 'G'; out[2] = 'W'; out[3] = '1';
    wr16(out + 4, 1); wr16(out + 6, 80); wr32(out + 8, 5);
    uint32_t flags = (w->visible ? 1u : 0u) | (w->focused ? 2u : 0u) |
                     (w->metrics_valid ? 4u : 0u) | (w->frame_ready ? 8u : 0u);
    wr32(out + 12, flags);
    wr64(out + 16, (int64_t)w->handle);
    wr64(out + 24, w->epoch);
    wr64(out + 32, w->active_rev);
    wr64(out + 40, w->last_issued);
    if (w->metrics_valid) {
        wr32(out + 48, w->w); wr32(out + 52, w->h);
        wr32(out + 56, w->lw_q8); wr32(out + 60, w->lh_q8);
    }
    wr32(out + 64, w->tile_extent);
    wr64(out + 72, w->frame_ready && w->painted_rev > 0 ? w->painted_rev : 0);
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_poll(int64_t handle, int64_t expected_sequence,
                           int32_t max_bytes, uint8_t *out, size_t cap,
                           size_t *written) {
    if (!written) return WG_INVALID;
    *written = 0;
    if (expected_sequence < 0 || max_bytes < 48 || max_bytes > WG_MAX_POLL_BYTES ||
        !out || cap < (size_t)max_bytes) return WG_INVALID;
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (expected_sequence != w->delivered) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE; }
    /* A stale poll cannot consume observations. Dispatch only this owner's
     * HWND, never through a process-wide lock (move/size can be modal).
     * Throttle on queued records to preserve edges under backpressure. */
    HWND hwnd = w->hwnd;
    ReleaseSRWLockExclusive(&g_lock);
    MSG msg;
    for (unsigned i = 0; i < 32 && !w->overflow && w->qcount < 48; ++i) {
        if (!PeekMessageW(&msg, hwnd, 0, 0, PM_REMOVE)) break;
        if (msg.message == WM_QUIT) {
            PostQuitMessage((int)msg.wParam);
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if (w->overflow) cancel_interaction(w);
    AcquireSRWLockExclusive(&g_lock);
    w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (expected_sequence != w->delivered) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE; }
    if (w->next_seq == INT64_MAX) { ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT; }
    if (w->overflow) {
        int64_t reset_last = w->overflow_last;
        memset(out, 0, 48);
        out[0] = 'W'; out[1] = 'G'; out[2] = 'I'; out[3] = 'E';
        wr16(out + 4, 1); wr16(out + 6, 48);
        wr32(out + 8, 0); wr32(out + 12, 64); wr32(out + 16, 0); wr32(out + 20, 1);
        wr64(out + 24, (int64_t)w->handle);
        wr64(out + 32, expected_sequence);
        wr64(out + 40, reset_last);
        *written = 48;
        w->delivered = reset_last;
        enqueue_reset_snapshot(w);
        ReleaseSRWLockExclusive(&g_lock);
        return WG_OK;
    }
    /* Collect consecutive events starting at expected_sequence + 1 that fit. */
    uint32_t count = 0, payload = 0;
    size_t used = 0;
    const size_t header_and_records_base = 48;
    while (used < (size_t)w->qcount && count < WG_MAX_QUEUE) {
        QEvent *e = &w->queue[used];
        if (e->seq != expected_sequence + count + 1) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE; }
        if (header_and_records_base + (count + 1) * 64 + payload + e->text_len > (size_t)max_bytes) break;
        payload += e->text_len;
        count++;
        used++;
    }
    if (!count && w->qcount) { ReleaseSRWLockExclusive(&g_lock); return WG_CAP; }
    size_t total = 48 + (size_t)count * 64 + payload;
    if (total > cap) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    memset(out, 0, total);
    out[0] = 'W'; out[1] = 'G'; out[2] = 'I'; out[3] = 'E';
    wr16(out + 4, 1); wr16(out + 6, 48);
    wr32(out + 8, count); wr32(out + 12, 64); wr32(out + 16, (uint32_t)payload); wr32(out + 20, 0);
    wr64(out + 24, (int64_t)w->handle);
    wr64(out + 32, expected_sequence);
    wr64(out + 40, expected_sequence + (int64_t)count);
    size_t poff = 48 + (size_t)count * 64;
    uint32_t toff = 0;
    for (uint32_t i = 0; i < count; i++) {
        QEvent *e = &w->queue[i];
        uint8_t *r = out + 48 + (size_t)i * 64;
        r[0] = e->kind; r[1] = e->flags; wr16(r + 2, e->modifiers);
        wr64(r + 8, e->seq); wr64(r + 16, e->time_us);
        wr32(r + 24, (uint32_t)e->xq8); wr32(r + 28, (uint32_t)e->yq8);
        wr32(r + 32, (uint32_t)e->a); wr32(r + 36, (uint32_t)e->b);
        wr32(r + 40, (uint32_t)e->c); wr32(r + 44, (uint32_t)e->d);
        wr32(r + 48, toff); wr32(r + 52, e->text_len);
        if (e->text_len) memcpy(out + poff + toff, e->text, e->text_len);
        toff += e->text_len;
    }
    if (used > 0) {
        memmove(&w->queue[0], &w->queue[used], (size_t)(w->qcount - used) * sizeof(QEvent));
        w->qcount -= (int)used;
        w->qpayload -= payload;
        w->delivered += count;
    }
    *written = total;
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

/* Only the issuing thread may resize, replace an icon, or query a live
 * window's resource directory. No registry lock spans USER32 dispatch. */
static Win *owned_window(int64_t handle, int32_t *err) {
    AcquireSRWLockExclusive(&g_lock);
    Win *w = find_window(handle, owner_token(0), err);
    ReleaseSRWLockExclusive(&g_lock);
    return w;
}

int32_t wg_cpu_window_resize(int64_t handle, int32_t width, int32_t height) {
    if (width < 1 || width > 4096 || height < 1 || height > 4096) return WG_INVALID;
    int32_t err;
    Win *w = owned_window(handle, &err);
    if (!w) return err;
    if (IsIconic(w->hwnd)) return WG_NO_FRAME;
    DWORD style = (DWORD)GetWindowLongPtrW(w->hwnd, GWL_STYLE);
    DWORD ex = (DWORD)GetWindowLongPtrW(w->hwnd, GWL_EXSTYLE);
    /* Never unminimize, restore or activate another window on behalf of a
     * dimension request. A maximized HWND belongs to the shell's layout. */
    if (style & WS_MAXIMIZE) return WG_UNSUPPORTED;
    UINT dpi = GetDpiForWindow(w->hwnd);
    if (dpi < 48 || dpi > 960) return WG_DEVICE;
    uint32_t px = ((uint32_t)width * dpi + 48) / 96;
    uint32_t py = ((uint32_t)height * dpi + 48) / 96;
    if (!px || !py || px > 4096 || py > 4096 || (uint64_t)px * py > WG_MAX_BACKING_PIXELS)
        return WG_LIMIT;
    if (w->metrics_valid && w->w == px && w->h == py) return WG_OK;
    DPI_AWARENESS_CONTEXT prior = enter_window_dpi();
    if (!prior) return WG_UNSUPPORTED;
    RECT rc = {0, 0, (LONG)px, (LONG)py};
    BOOL ok = AdjustWindowRectExForDpi(&rc, style, FALSE, ex, dpi) &&
              SetWindowPos(w->hwnd, NULL, 0, 0, rc.right - rc.left, rc.bottom - rc.top,
                           SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER);
    /* WM_SIZE normally did this synchronously. Recheck the actual client,
     * preserving the revision/epoch for a no-op and retiring pending writes
     * exactly once when the backing changed. Never report a clamped size. */
    update_client_metrics(w, 1, 1);
    SetThreadDpiAwarenessContext(prior);
    return ok && w->metrics_valid && w->w == px && w->h == py ? WG_OK : WG_DEVICE;
}

typedef struct IconChoice {
    const uint8_t *dib;
    uint32_t length, score, target;
} IconChoice;

static void consider_icon(IconChoice *choice, const uint8_t *dib, uint32_t length,
                          uint32_t width, uint32_t height, uint32_t depth) {
    uint32_t target = choice->target;
    uint32_t dx = width > target ? width - target : target - width;
    uint32_t dy = height > target ? height - target : target - height;
    uint32_t score = (dx + dy) * 64 + (32 - depth);
    if (!choice->dib || score < choice->score) {
        choice->dib = dib;
        choice->length = length;
        choice->score = score;
    }
}

/* Deliberately narrow ICO subset: bottom-up, uncompressed BITMAPINFOHEADER
 * DIBs with complete palettes, XOR and 1-bit AND planes. Validate every
 * entry before forwarding any selected bytes to the OS. No PNG dispatch,
 * hidden fallback to a malformed alternate, or path-based icon loader. */
static int icon_choices(const uint8_t *ico, size_t length, IconChoice *big_choice, IconChoice *tiny_choice) {
    if (!ico || length < 22 || length > WG_MAX_ICON_BYTES ||
        rd16(ico) != 0 || rd16(ico + 2) != 1) return 0;
    uint32_t count = rd16(ico + 4);
    uint32_t directory = 6 + count * 16;
    if (count < 1 || count > 64 || directory > length) return 0;
    size_t covered = directory;
    for (uint32_t i = 0; i < count; ++i) {
        const uint8_t *entry = ico + 6 + i * 16;
        uint32_t width = entry[0] ? entry[0] : 256;
        uint32_t height = entry[1] ? entry[1] : 256;
        uint32_t size = rd32(entry + 8), offset = rd32(entry + 12);
        if (entry[3] || rd16(entry + 4) > 1 || offset < directory ||
            offset > length || size < 40 || size > length - offset) return 0;
        for (uint32_t j = 0; j < i; ++j) {
            const uint8_t *prev = ico + 6 + j * 16;
            uint32_t start = rd32(prev + 12), end = start + rd32(prev + 8);
            if (offset < end && start < offset + size) return 0;
        }
        const uint8_t *dib = ico + offset;
        uint32_t depth = rd16(dib + 14);
        if (rd32(dib) != 40 || rd32(dib + 4) != width || rd32(dib + 8) != height * 2 ||
            rd16(dib + 12) != 1 || rd32(dib + 16) != BI_RGB ||
            (depth != 1 && depth != 4 && depth != 8 && depth != 24 && depth != 32) ||
            (rd16(entry + 6) && rd16(entry + 6) != depth)) return 0;
        uint32_t palette = depth <= 8 ? 1u << depth : 0;
        if ((entry[2] && entry[2] != palette) ||
            (rd32(dib + 32) && rd32(dib + 32) != palette) ||
            rd32(dib + 36) > palette) return 0;
        uint32_t color_bytes = ((width * depth + 31) / 32) * 4 * height;
        uint32_t mask_bytes = ((width + 31) / 32) * 4 * height;
        uint32_t image_bytes = rd32(dib + 20);
        if (image_bytes && image_bytes != color_bytes && image_bytes != color_bytes + mask_bytes)
            return 0;
        if (size != 40 + palette * 4 + color_bytes + mask_bytes) return 0;
        covered += size;
        consider_icon(big_choice, dib, size, width, height, depth);
        consider_icon(tiny_choice, dib, size, width, height, depth);
    }
    return covered == length;
}

static HICON create_window_icon(const IconChoice *choice, uint8_t *aligned) {
    memcpy(aligned, choice->dib, choice->length);
    return CreateIconFromResourceEx(aligned, choice->length, TRUE, 0x00030000,
                                    (int)choice->target, (int)choice->target, LR_DEFAULTCOLOR);
}

int32_t wg_cpu_window_set_icon(int64_t handle, const uint8_t *ico, size_t length) {
    int32_t err;
    Win *w = owned_window(handle, &err);
    if (!w) return err;
    UINT dpi = GetDpiForWindow(w->hwnd);
    if (dpi < 48 || dpi > 960) return WG_DEVICE;
    IconChoice big_choice = {NULL, 0, 0, (32 * dpi + 48) / 96};
    IconChoice tiny_choice = {NULL, 0, 0, (16 * dpi + 48) / 96};
    if (!icon_choices(ico, length, &big_choice, &tiny_choice)) return WG_INVALID;
    /* An ICO's first image often begins at byte 22. USER32 requires DWORD
     * alignment and must never receive an alias into the caller's bytes. */
    uint8_t *aligned = wang_rt_alloc(big_choice.length > tiny_choice.length ? big_choice.length : tiny_choice.length);
    if (!aligned) return WG_LIMIT;
    HICON big = create_window_icon(&big_choice, aligned);
    HICON tiny = big ? create_window_icon(&tiny_choice, aligned) : NULL;
    wang_rt_free(aligned);
    if (!tiny) {
        if (big) DestroyIcon(big);
        return WG_DEVICE;
    }
    SendMessageW(w->hwnd, WM_SETICON, ICON_BIG, (LPARAM)big);
    SendMessageW(w->hwnd, WM_SETICON, ICON_SMALL, (LPARAM)tiny);
    if ((HICON)SendMessageW(w->hwnd, WM_GETICON, ICON_BIG, 0) != big ||
        (HICON)SendMessageW(w->hwnd, WM_GETICON, ICON_SMALL, 0) != tiny) {
        SendMessageW(w->hwnd, WM_SETICON, ICON_BIG, (LPARAM)w->large_icon);
        SendMessageW(w->hwnd, WM_SETICON, ICON_SMALL, (LPARAM)w->small_icon);
        DestroyIcon(big); DestroyIcon(tiny);
        return WG_DEVICE;
    }
    /* Never free an arbitrary value returned by a window message. */
    if (w->large_icon) DestroyIcon(w->large_icon);
    if (w->small_icon) DestroyIcon(w->small_icon);
    w->large_icon = big;
    w->small_icon = tiny;
    return WG_OK;
}

int32_t wg_cpu_window_app_directory(int64_t handle, uint8_t *out, size_t cap, size_t *written) {
    if (!out || !written || !cap || cap > WG_MAX_DIRECTORY_BYTES) return WG_INVALID;
    *written = 0;
    int32_t err;
    if (!owned_window(handle, &err)) return err;
    WCHAR *path = wang_rt_alloc(WG_MAX_MODULE_UNITS * sizeof(WCHAR));
    if (!path) return WG_LIMIT;
    DWORD count = GetModuleFileNameW(NULL, path, WG_MAX_MODULE_UNITS);
    if (!count || count >= WG_MAX_MODULE_UNITS) {
        wang_rt_free(path);
        return count ? WG_LIMIT : WG_DEVICE;
    }
    DWORD end = count;
    while (end && path[end - 1] != L'\\' && path[end - 1] != L'/') --end;
    if (!end || end == count) { wang_rt_free(path); return WG_DEVICE; }
    /* Preserve the separator in drive roots (including extended paths). */
    if (end > 1 && path[end - 2] != L':') --end;
    int bytes = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, path, (int)end,
                                    (char *)out, (int)cap, NULL, NULL);
    wang_rt_free(path);
    if (!bytes) return WG_DEVICE;
    *written = (size_t)bytes;
    return WG_OK;
}

int32_t wg_cpu_window_close(int64_t handle) {
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    HWND hwnd = w->hwnd;
    if (hwnd) {
        w->initializing = 1;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        DestroyWindow(hwnd);
    }
    clear_window(w);
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_begin(int64_t handle, const uint8_t *manifest, size_t length) {
    if (!manifest || length != 96) return WG_INVALID;
    if (manifest[0] != 'W' || manifest[1] != 'G' || manifest[2] != 'C' || manifest[3] != 'P') return WG_INVALID;
    if ((uint32_t)manifest[4] != 1 || manifest[5] != 0 || (uint32_t)manifest[6] != 96 || manifest[7] != 0) return WG_INVALID;
    uint32_t ww = rd32(manifest + 8), wh = rd32(manifest + 12);
    uint32_t extent = rd32(manifest + 16), tiles = rd32(manifest + 20);
    uint32_t dirty = rd32(manifest + 24), reserved = rd32(manifest + 28);
    int64_t owner = rd64(manifest + 32), epoch = rd64(manifest + 40);
    int64_t expected = rd64(manifest + 48), candidate = rd64(manifest + 56);
    if (owner != handle || reserved != 0) return WG_INVALID;
    if (ww < 1 || wh < 1 || ww > 4096 || wh > 4096 ||
        (uint64_t)ww * (uint64_t)wh > WG_MAX_BACKING_PIXELS) return WG_INVALID;
    if (extent != 128 && extent != 256) return WG_INVALID;
    uint64_t cols = ((uint64_t)ww + extent - 1) / extent;
    uint64_t rows = ((uint64_t)wh + extent - 1) / extent;
    uint64_t expect_tiles = cols * rows;
    if (expect_tiles > 256 || tiles != expect_tiles) return WG_INVALID;
    uint32_t mask[8];
    uint32_t pop = 0;
    for (int i = 0; i < 8; i++) {
        mask[i] = rd32(manifest + 64 + i * 4);
        uint32_t bits = mask[i];
        while (bits) { pop += bits & 1u; bits >>= 1; }
    }
    for (uint32_t i = tiles; i < 256; i++) {
        if ((mask[i / 32] >> (i % 32)) & 1u) return WG_INVALID;
    }
    if (pop != dirty) return WG_INVALID;
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *win = find_window(handle, owner_token(0), &err);
    if (!win) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (!win->metrics_valid || win->w == 0) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    if (ww != win->w || wh != win->h || extent != win->tile_extent) {
        ReleaseSRWLockExclusive(&g_lock); return WG_INVALID;
    }
    if (epoch != win->epoch || expected != win->active_rev || candidate <= win->last_issued ||
        candidate <= expected) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE_REV; }
    if (win->pending_valid) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    if (!win->frame_ready) {
        if (dirty != tiles) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
        for (uint32_t i = 0; i < tiles; i++) {
            if (((mask[i / 32] >> (i % 32)) & 1u) == 0) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
        }
    }
    Backing *pending = &win->pending;
    int rc = WG_OK;
    if (dirty == 0) {
        if (!win->frame_ready) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    } else {
        rc = make_backing(pending, win->w, win->h, dirty < tiles ? &win->active : NULL);
        if (rc != WG_OK) { ReleaseSRWLockExclusive(&g_lock); return rc; }
    }
    win->pending_valid = 1;
    win->pending_zero = dirty == 0 ? 1 : 0;
    win->pe_epoch = epoch; win->pe_rev = candidate;
    win->pe_w = ww; win->pe_h = wh; win->pe_extent = extent;
    win->pe_dirty = dirty; win->pe_tiles = tiles;
    memcpy(win->pe_expected, mask, sizeof(mask));
    memset(win->pe_written, 0, sizeof(win->pe_written));
    win->last_issued = candidate;
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_write_tile(int64_t handle, int64_t epoch, int64_t revision,
                                 int32_t index, const uint8_t *rgba, size_t length) {
    if (!rgba) return WG_INVALID;
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (!w->pending_valid) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    if (epoch != w->pe_epoch || revision != w->pe_rev) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE_REV; }
    if (index < 0 || (uint32_t)index >= w->pe_tiles) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    uint32_t bit = 1u << ((uint32_t)index % 32);
    if ((w->pe_expected[(uint32_t)index / 32] & bit) == 0 ||
        (w->pe_written[(uint32_t)index / 32] & bit) != 0) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    uint32_t cols = (w->w + w->pe_extent - 1) / w->pe_extent;
    uint32_t tx = ((uint32_t)index % cols) * w->pe_extent;
    uint32_t ty = ((uint32_t)index / cols) * w->pe_extent;
    uint32_t tw = w->w - tx; if (tw > w->pe_extent) tw = w->pe_extent;
    uint32_t th = w->h - ty; if (th > w->pe_extent) th = w->pe_extent;
    if (!w->pending_zero) {
        if ((uint64_t)tw * th * 4ULL != (uint64_t)length || !w->pending.valid ||
            w->pending.w != w->w || w->pending.h != w->h) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
        for (size_t i = 3; i < length; i += 4) {
            if (rgba[i] != 255) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
        }
        uint32_t stride = w->w * 4;
        for (uint32_t row = 0; row < th; row++) {
            uint8_t *dst = w->pending.bits + (size_t)(ty + row) * stride + (size_t)tx * 4;
            const uint8_t *src = rgba + (size_t)row * tw * 4;
            for (uint32_t x = 0; x < tw; x++) {
                dst[x * 4 + 0] = src[x * 4 + 2];
                dst[x * 4 + 1] = src[x * 4 + 1];
                dst[x * 4 + 2] = src[x * 4 + 0];
                dst[x * 4 + 3] = src[x * 4 + 3];
            }
        }
    } else {
        if (length != 0) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    }
    w->pe_written[(uint32_t)index / 32] |= bit;
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_commit(int64_t handle, int64_t epoch, int64_t revision) {
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (!w->pending_valid) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    if (epoch != w->pe_epoch || revision != w->pe_rev) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE_REV; }
    if (epoch != w->epoch) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE_REV; }
    if (!w->pending_zero) {
        for (int i = 0; i < 8; i++) {
            if ((w->pe_written[i] & w->pe_expected[i]) != w->pe_expected[i]) {
                ReleaseSRWLockExclusive(&g_lock);
                return WG_NO_FRAME;
            }
        }
        if (!w->pending.valid || w->pending.w != w->w || w->pending.h != w->h) {
            ReleaseSRWLockExclusive(&g_lock);
            return WG_NO_FRAME;
        }
        Backing tmp = w->active;
        w->active = w->pending;
        w->pending = tmp;
        destroy_backing(&w->pending);
    } else {
        if (!w->frame_ready) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    }
    w->pending_valid = 0;
    w->pending_zero = 0;
    memset(w->pe_expected, 0, sizeof(w->pe_expected));
    memset(w->pe_written, 0, sizeof(w->pe_written));
    w->active_rev = revision;
    w->frame_ready = 1;
    w->painted_rev = 0;
    if (w->hwnd) {
        InvalidateRect(w->hwnd, NULL, FALSE);
        RedrawWindow(w->hwnd, NULL, NULL, RDW_INVALIDATE | RDW_UPDATENOW | RDW_NOERASE);
    }
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_cancel(int64_t handle, int64_t epoch, int64_t revision) {
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (!w->pending_valid) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    if (epoch != w->pe_epoch || revision != w->pe_rev) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE_REV; }
    cancel_pending(w);
    w->painted_rev = w->frame_ready ? w->painted_rev : 0;
    ReleaseSRWLockExclusive(&g_lock);
    return WG_OK;
}

int32_t wg_cpu_window_readback_tile(int64_t handle, int64_t epoch, int64_t revision,
                                    int32_t index, uint8_t *out, size_t cap,
                                    size_t *written) {
    if (!written || !out) return WG_INVALID;
    *written = 0;
    AcquireSRWLockExclusive(&g_lock);
    int32_t err;
    Win *w = find_window(handle, owner_token(0), &err);
    if (!w) { ReleaseSRWLockExclusive(&g_lock); return err; }
    if (!w->metrics_valid || !w->frame_ready || !w->active.valid) { ReleaseSRWLockExclusive(&g_lock); return WG_NO_FRAME; }
    if (epoch != w->epoch || revision != w->active_rev) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE_REV; }
    uint32_t extent = w->tile_extent;
    uint32_t cols = (w->w + extent - 1) / extent;
    uint32_t rows = (w->h + extent - 1) / extent;
    if (index < 0 || (uint32_t)index >= cols * rows) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
    uint32_t tx = ((uint32_t)index % cols) * extent;
    uint32_t ty = ((uint32_t)index / cols) * extent;
    uint32_t tw = w->w - tx; if (tw > extent) tw = extent;
    uint32_t th = w->h - ty; if (th > extent) th = extent;
    size_t need = (size_t)tw * th * 4;
    if (cap < need) { ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT; }
    /* Clip the real owned WM_PRINTCLIENT path into a single bounded tile.
     * Do not allocate another full-window buffer for every readback. */
    Backing tile;
    int rc = make_backing(&tile, tw, th, NULL);
    if (rc != WG_OK) { ReleaseSRWLockExclusive(&g_lock); return rc; }
    int ok = SetViewportOrgEx(tile.dc, -(int)tx, -(int)ty, NULL) &&
             SendMessageW(w->hwnd, WM_PRINTCLIENT, (WPARAM)(uintptr_t)tile.dc, PRF_CLIENT);
    if (ok) {
        for (size_t at = 0; at < need; at += 4) {
            out[at + 0] = tile.bits[at + 2];
            out[at + 1] = tile.bits[at + 1];
            out[at + 2] = tile.bits[at + 0];
            out[at + 3] = 255; /* BI_RGB is BGRX. WGCP admits opaque pixels only. */
        }
    }
    destroy_backing(&tile);
    ReleaseSRWLockExclusive(&g_lock);
    if (!ok) return WG_DEVICE;
    *written = need;
    return WG_OK;
}


