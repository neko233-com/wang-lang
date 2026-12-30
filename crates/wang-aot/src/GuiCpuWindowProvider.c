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
    int64_t next_seq;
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
static uint64_t g_backing_bytes = 0;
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
        TlsSetValue(g_owner_tls, (LPVOID)(uintptr_t)v);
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

static size_t utf8_boundary(const char *s, size_t n, size_t limit) {
    if (n <= limit) return n;
    size_t cut = limit;
    while (cut > 0 && ((uint8_t)s[cut] & 0xc0) == 0x80) cut--;
    return cut;
}

static void destroy_backing(Backing *b) {
    if (!b->valid && !b->bmp && !b->dc) { b->bits = NULL; b->w = b->h = 0; b->bytes = 0; return; }
    if (b->dc && b->old) SelectObject(b->dc, b->old);
    if (b->bmp) DeleteObject(b->bmp);
    if (b->dc) DeleteDC(b->dc);
    if (g_backing_bytes >= b->bytes) g_backing_bytes -= b->bytes; else g_backing_bytes = 0;
    memset(b, 0, sizeof(*b));
}

static int make_backing(Backing *b, uint32_t w, uint32_t h, Backing *copy_from) {
    if (w < 1 || h < 1 || w > 4096 || h > 4096) return WG_INVALID;
    uint64_t px = (uint64_t)w * (uint64_t)h;
    uint64_t bytes = px * 4ULL;
    if (px > WG_MAX_BACKING_PIXELS || bytes > WG_MAX_BACKING_BYTES) return WG_LIMIT;
    if (g_backing_bytes + bytes > WG_MAX_BACKING_BYTES) return WG_LIMIT;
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
    g_backing_bytes += bytes;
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

static void enqueue_event(Win *w, uint8_t kind, uint8_t flags, uint16_t mods,
                          int32_t xq8, int32_t yq8, int32_t a, int32_t b,
                          int32_t c, int32_t d, const char *text, size_t text_len) {
    int64_t seq = w->next_seq++;
    if (w->overflow) { w->overflow_last = seq; return; }
    if (text_len > WG_MAX_TEXT || !valid_utf8((const uint8_t *)text, text_len) ||
        w->qcount >= WG_MAX_QUEUE || w->qpayload + (uint32_t)text_len > 16384) {
        w->overflow = 1;
        w->overflow_last = seq;
        w->qcount = 0;
        w->qpayload = 0;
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

static void enqueue_text_split(Win *w, uint8_t kind, const char *text, size_t len, int32_t a, int32_t b) {
    if (len == 0) {
        if (kind == 8) enqueue_event(w, kind, 0, 0, 0, 0, a, b, 0, 0, "", 0);
        return;
    }
    size_t off = 0;
    while (off < len) {
        size_t remain = len - off;
        size_t take = remain > WG_MAX_TEXT ? WG_MAX_TEXT : remain;
        if (take < remain) take = utf8_boundary(text + off, remain, take);
        if (take == 0) break;
        int32_t aa = a, bb = b;
        if (kind == 7) { aa = 0; bb = 0; }
        else {
            aa = a - (int32_t)off; if (aa < 0) aa = 0; if (aa > (int32_t)take) aa = (int32_t)take;
            bb = 0;
        }
        enqueue_event(w, kind, 0, 0, 0, 0, aa, bb, 0, 0, text + off, take);
        off += take;
        if (kind == 8) break; /* composition update stays a single event when possible */
    }
}

static void enqueue_reset_snapshot(Win *w) {
    w->overflow = 0;
    w->qcount = 0;
    w->qpayload = 0;
    w->last_time_us = now_micros();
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

static int clampi32(int64_t v) {
    if (v < -2147483647LL) return -2147483647;
    if (v > 2147483647LL) return 2147483647;
    return (int32_t)v;
}

static int32_t key_hid(uint32_t vk) {
    if (vk >= 'A' && vk <= 'Z') return 4 + (int32_t)(vk - 'A');
    if (vk >= '1' && vk <= '9') return 30 + (int32_t)(vk - '1');
    if (vk == '0') return 39;
    if (vk >= VK_F1 && vk <= VK_F12) return 58 + (int32_t)(vk - VK_F1);
    switch (vk) {
        case VK_RETURN: return 40; case VK_ESCAPE: return 41; case VK_BACK: return 42;
        case VK_TAB: return 43; case VK_SPACE: return 44; case VK_CAPITAL: return 57;
        case VK_LEFT: return 80; case VK_RIGHT: return 79; case VK_UP: return 82; case VK_DOWN: return 81;
        case VK_INSERT: return 73; case VK_DELETE: return 76; case VK_HOME: return 74;
        case VK_END: return 77; case VK_PRIOR: return 75; case VK_NEXT: return 78;
        case VK_LSHIFT: return 225; case VK_RSHIFT: return 229; case VK_LCONTROL: return 224; case VK_RCONTROL: return 228;
        case VK_LMENU: return 226; case VK_RMENU: return 230; case VK_LWIN: return 227; case VK_RWIN: return 231;
        case VK_OEM_MINUS: return 45; case VK_OEM_PLUS: return 46; case VK_OEM_4: return 47; case VK_OEM_6: return 48;
        case VK_OEM_5: return 49; case VK_OEM_1: return 51; case VK_OEM_7: return 52; case VK_OEM_3: return 53;
        case VK_OEM_COMMA: return 54; case VK_OEM_PERIOD: return 55; case VK_OEM_2: return 56;
        default: return 0;
    }
}

static void update_client_metrics(Win *w, int emit_event, int bump_epoch) {
    RECT rc;
    GetClientRect(w->hwnd, &rc);
    uint32_t nw = (uint32_t)(rc.right - rc.left);
    uint32_t nh = (uint32_t)(rc.bottom - rc.top);
    int valid = 0;
    uint32_t lw = 0, lh = 0;
    if (nw >= 1 && nh >= 1 && nw <= 4096 && nh <= 4096 &&
        (uint64_t)nw * (uint64_t)nh <= WG_MAX_BACKING_PIXELS) {
        UINT dpi = 96;
        HMONITOR mon = MonitorFromWindow(w->hwnd, MONITOR_DEFAULTTONEAREST);
        if (mon) {
            typedef HRESULT (WINAPI *GetDpiForMonitorFn)(HMONITOR, int, UINT *, UINT *);
            HMODULE shcore = GetModuleHandleW(L"shcore.dll");
            if (shcore) {
                GetDpiForMonitorFn fn = (GetDpiForMonitorFn)(void *)GetProcAddress(shcore, "GetDpiForMonitor");
                UINT dx = 96, dy = 96;
                if (fn && fn(mon, 0, &dx, &dy) == 0 && dx >= 48 && dx <= 960) dpi = dx;
            }
        }
        if (dpi == 96) {
            typedef UINT (WINAPI *GetDpiForWindowFn)(HWND);
            HMODULE user = GetModuleHandleW(L"user32.dll");
            GetDpiForWindowFn fn = user ? (GetDpiForWindowFn)(void *)GetProcAddress(user, "GetDpiForWindow") : NULL;
            UINT d = fn ? fn(w->hwnd) : 0;
            if (d >= 48 && d <= 960) dpi = d;
        }
        uint64_t qx = ((uint64_t)nw * 256ULL * 96ULL + (uint64_t)dpi / 2ULL) / (uint64_t)dpi;
        uint64_t qy = ((uint64_t)nh * 256ULL * 96ULL + (uint64_t)dpi / 2ULL) / (uint64_t)dpi;
        if (qx >= 1 && qy >= 1 && qx <= 1048576 && qy <= 1048576) {
            uint32_t ext = w->tile_extent;
            uint64_t cols = ((uint64_t)nw + ext - 1) / ext;
            uint64_t rows = ((uint64_t)nh + ext - 1) / ext;
            if (cols * rows <= 256) {
                valid = 1; lw = (uint32_t)qx; lh = (uint32_t)qy;
            }
        }
    }
    int changed = !w->metrics_valid || valid != w->metrics_valid ||
                  (valid && (nw != w->w || nh != w->h || lw != w->lw_q8 || lh != w->lh_q8));
    if (bump_epoch && (changed || valid)) {
        cancel_pending(w);
        w->epoch += 1;
        w->frame_ready = 0;
        w->painted_rev = 0;
        w->metrics_valid = valid ? 1 : 0;
        if (valid) {
            w->w = nw; w->h = nh; w->lw_q8 = lw; w->lh_q8 = lh;
        } else {
            w->w = w->h = w->lw_q8 = w->lh_q8 = 0;
            w->active_rev = 0;
            w->active_rev = 0;
        }
        if (emit_event && valid) {
            enqueue_event(w, 11, 0, 0, 0, 0, (int32_t)nw, (int32_t)nh, (int32_t)lw, (int32_t)lh, "", 0);
        }
    } else {
        w->metrics_valid = valid ? 1 : 0;
        if (valid) { w->w = nw; w->h = nh; w->lw_q8 = lw; w->lh_q8 = lh; }
        else { w->w = w->h = w->lw_q8 = w->lh_q8 = 0; w->frame_ready = 0; w->painted_rev = 0; }
    }
}

static void paint_client(Win *w, HDC dc) {
    if (!w->active.valid || !w->metrics_valid || !w->frame_ready ||
        w->active.w != w->w || w->active.h != w->h) {
        PatBlt(dc, 0, 0, (int)w->w, (int)w->h, BLACKNESS);
        return;
    }
    BitBlt(dc, 0, 0, (int)w->w, (int)w->h, w->active.dc, 0, 0, SRCCOPY);
    GdiFlush();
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

static size_t utf16_to_utf8(const uint16_t *src, int u16_len, char *dst, size_t cap) {
    size_t used = 0;
    int i = 0;
    while (i < u16_len) {
        uint32_t cp = src[i++];
        if (cp >= 0xd800 && cp <= 0xdbff && i < u16_len) {
            uint16_t lo = src[i];
            if (lo >= 0xdc00 && lo <= 0xdfff) {
                i++;
                cp = 0x10000 + (((cp - 0xd800) << 10) | (lo - 0xdc00));
            }
        }
        char b[4]; size_t n = 0;
        utf8_from_codepoint(cp, b, &n);
        if (used + n > cap) break;
        memcpy(dst + used, b, n); used += n;
    }
    return used;
}

static void ime_update_preedit(Win *w) {
    HIMC himc = ImmGetContext(w->hwnd);
    if (!himc) return;
    LONG bytes = ImmGetCompositionStringW(himc, GCS_COMPSTR, NULL, 0);
    if (bytes > 0) {
        uint16_t wbuf[512];
        LONG got = ImmGetCompositionStringW(himc, GCS_COMPSTR, wbuf, (DWORD)sizeof(wbuf));
        if (got > 0) {
            char utf8[2048];
            int chars = (int)(got / 2);
            if (chars > 512) chars = 512;
            size_t n = utf16_to_utf8(wbuf, chars, utf8, sizeof(utf8));
            if (n > WG_MAX_TEXT) n = utf8_boundary(utf8, n, WG_MAX_TEXT);
            if (n > 0 && valid_utf8((const uint8_t *)utf8, n)) {
                int32_t cursor_byte = (int32_t)n;
                LONG cpos = ImmGetCompositionStringW(himc, GCS_CURSORPOS, NULL, 0);
                if (cpos > 0 && cpos < chars) {
                    char prefix[2048];
                    size_t pn = utf16_to_utf8(wbuf, (int)cpos, prefix, sizeof(prefix));
                    if (pn <= n) cursor_byte = (int32_t)pn;
                }
                if (cursor_byte < 0) cursor_byte = 0;
                if (cursor_byte > (int32_t)n) cursor_byte = (int32_t)n;
                uint8_t c = (uint8_t)utf8[cursor_byte];
                if (cursor_byte < (int32_t)n && (c & 0xc0) == 0x80) cursor_byte = 0;
                enqueue_event(w, 8, 0, 0, 0, 0, 0, cursor_byte, 0, 0, utf8, n);
                w->ime_preedit = 1;
                ImmReleaseContext(w->hwnd, himc);
                return;
            }
        }
    }
    if (w->ime_preedit) {
        enqueue_event(w, 9, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
        w->ime_preedit = 0;
    }
    ImmReleaseContext(w->hwnd, himc);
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
        case WM_SIZE:
            update_client_metrics(w, 1, 1);
            return 0;
        case WM_DPICHANGED: {
            RECT *sug = (RECT *)(void *)lp;
            if (sug) SetWindowPos(hwnd, NULL, sug->left, sug->top,
                                  sug->right - sug->left, sug->bottom - sug->top,
                                  SWP_NOZORDER | SWP_NOACTIVATE);
            update_client_metrics(w, 1, 1);
            return 0;
        }
        case WM_SHOWWINDOW:
            if (!wp) {
                w->visible = 0;
                enqueue_event(w, 13, 0, 0, 0, 0, 0, 0, 0, 0, "", 0);
            } else {
                w->visible = 1;
                enqueue_event(w, 13, 0, 0, 0, 0, 1, 0, 0, 0, "", 0);
            }
            return 0;
        case WM_SETFOCUS:
            w->focused = 1;
            enqueue_event(w, 10, 0, 0, 0, 0, 1, 0, 0, 0, "", 0);
            return 0;
        case WM_KILLFOCUS:
            w->focused = 0;
            if (w->ime_preedit) { enqueue_event(w, 9, 0, 0, 0, 0, 0, 0, 0, 0, "", 0); w->ime_preedit = 0; }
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
            paint_client(w, dc);
            EndPaint(hwnd, &ps);
            if (w->active.valid && w->metrics_valid && w->frame_ready &&
                w->active.w == w->w && w->active.h == w->h) w->painted_rev = w->active_rev;
            else w->painted_rev = 0;
            return 0;
        }
        case WM_PRINTCLIENT:
            if ((lp & PRF_CLIENT) != 0 || lp == 0) paint_client(w, (HDC)(uintptr_t)wp);
            return 0;
        case WM_MOUSEMOVE:
        case WM_LBUTTONDOWN: case WM_LBUTTONUP:
        case WM_RBUTTONDOWN: case WM_RBUTTONUP:
        case WM_MBUTTONDOWN: case WM_MBUTTONUP:
        case WM_XBUTTONDOWN: case WM_XBUTTONUP: {
            RECT rc;
            GetClientRect(hwnd, &rc);
            int x = (int16_t)(short)LOWORD(lp), y = (int16_t)(short)HIWORD(lp);
            int32_t xq8 = (int32_t)((int64_t)x * 256);
            int32_t yq8 = (int32_t)((int64_t)y * 256);
            if (msg == WM_MOUSEMOVE) {
                enqueue_event(w, 1, 0, 0, xq8, yq8, 0, 0, 0, 0, "", 0);
            } else {
                int down = (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN || msg == WM_XBUTTONDOWN);
                int32_t button = 1;
                if (msg == WM_RBUTTONDOWN || msg == WM_RBUTTONUP) button = 2;
                else if (msg == WM_MBUTTONDOWN || msg == WM_MBUTTONUP) button = 3;
                else if (msg == WM_XBUTTONDOWN || msg == WM_XBUTTONUP) button = (HIWORD(wp) == XBUTTON2) ? 5 : 4;
                enqueue_event(w, (uint8_t)(down ? 2 : 3), 0, 0, xq8, yq8, button, 0, 0, 0, "", 0);
            }
            return 0;
        }
        case WM_MOUSEWHEEL:
        case WM_MOUSEHWHEEL: {
            int delta = (int16_t)(short)HIWORD(wp);
            POINT pt; pt.x = (int16_t)(short)LOWORD(lp); pt.y = (int16_t)(short)HIWORD(lp);
            ScreenToClient(hwnd, &pt);
            int32_t xq8 = (int32_t)((int64_t)pt.x * 256);
            int32_t yq8 = (int32_t)((int64_t)pt.y * 256);
            int32_t q = (int32_t)((int64_t)delta * 256 * 3 / 4);
            if (msg == WM_MOUSEWHEEL) enqueue_event(w, 4, 0, 0, xq8, yq8, 0, -q, 0, 0, "", 0);
            else enqueue_event(w, 4, 0, 0, xq8, yq8, q, 0, 0, 0, "", 0);
            return 0;
        }
        case WM_KEYDOWN:
        case WM_SYSKEYDOWN: {
            uint32_t vk = (uint32_t)wp;
            uint8_t flags = (lp & (1LL << 30)) ? 1 : 0;
            enqueue_event(w, 5, flags, query_modifiers(), 0, 0, key_hid(vk), (int32_t)vk, 0, 0, "", 0);
            return 0;
        }
        case WM_KEYUP:
        case WM_SYSKEYUP: {
            uint32_t vk = (uint32_t)wp;
            enqueue_event(w, 6, 0, query_modifiers(), 0, 0, key_hid(vk), (int32_t)vk, 0, 0, "", 0);
            return 0;
        }
        case WM_CHAR: {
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
            if (lp & GCS_COMPSTR) ime_update_preedit(w);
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
    memset(w, 0, sizeof(*w));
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
    if (slot < 0) { ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT; }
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

    static int dpi_set = 0;
    if (!dpi_set) {
        typedef BOOL (WINAPI *SetDpiCtxFn)(HANDLE);
        HMODULE user = GetModuleHandleW(L"user32.dll");
        SetDpiCtxFn fn = user ? (SetDpiCtxFn)(void *)GetProcAddress(user, "SetProcessDpiAwarenessContext") : NULL;
        if (fn) fn((HANDLE)(intptr_t)-4); /* PER_MONITOR_AWARE_V2 */
        dpi_set = 1;
    }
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
    UINT dpi = 96;
    typedef UINT (WINAPI *GetDpiForSystemFn)(void);
    HMODULE user = GetModuleHandleW(L"user32.dll");
    GetDpiForSystemFn sysfn = user ? (GetDpiForSystemFn)(void *)GetProcAddress(user, "GetDpiForSystem") : NULL;
    if (sysfn) { UINT d = sysfn(); if (d >= 48 && d <= 960) dpi = d; }
    uint64_t pxw = ((uint64_t)logical_width * (uint64_t)dpi + 48ULL) / 96ULL;
    uint64_t pxh = ((uint64_t)logical_height * (uint64_t)dpi + 48ULL) / 96ULL;
    if (pxw < 1 || pxh < 1 || pxw > 4096 || pxh > 4096 ||
        pxw * pxh > WG_MAX_BACKING_PIXELS) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT; }
    DWORD style = show_policy == 1 ? WS_OVERLAPPEDWINDOW : WS_POPUP;
    DWORD ex = show_policy == 1 ? WS_EX_APPWINDOW : (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW);
    RECT rc;
    rc.left = 0; rc.top = 0; rc.right = (LONG)pxw; rc.bottom = (LONG)pxh;
    typedef BOOL (WINAPI *AdjustForDpiFn)(LPRECT, DWORD, BOOL, DWORD, UINT);
    AdjustForDpiFn adj = user ? (AdjustForDpiFn)(void *)GetProcAddress(user, "AdjustWindowRectExForDpi") : NULL;
    if (adj) adj(&rc, style, FALSE, ex, dpi);
    else AdjustWindowRectEx(&rc, style, FALSE, ex);
    wchar_t wtitle[1025];
    int wn = 0;
    if (title_len) {
        int got = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, title, (int)title_len, wtitle, 1024);
        if (got < 0 || got > 1024) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
        wn = got;
    }
    if (wn == 0) { wtitle[0] = L'W'; wtitle[1] = L'a'; wtitle[2] = L'n'; wtitle[3] = L'g'; wn = 4; }
    wtitle[wn] = 0;
    int x = 80, y = 80;
    if (show_policy == 0) { y = 500; }
    HWND hwnd = CreateWindowExW(ex, L"WangCpuWindow1", wtitle, style, x, y,
                                rc.right - rc.left, rc.bottom - rc.top,
                                NULL, NULL, GetModuleHandleW(NULL), w);
    if (!hwnd) { clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_DEVICE; }
    RECT client;
    GetClientRect(hwnd, &client);
    uint32_t cw = (uint32_t)(client.right - client.left), ch = (uint32_t)(client.bottom - client.top);
    if (cw < 1 || ch < 1 || cw > 4096 || ch > 4096 || (uint64_t)cw * (uint64_t)ch > WG_MAX_BACKING_PIXELS) {
        DestroyWindow(hwnd); clear_window(w); ReleaseSRWLockExclusive(&g_lock); return WG_LIMIT;
    }
    UINT wdpi = dpi;
    typedef UINT (WINAPI *GetDpiForWindowFn)(HWND);
    GetDpiForWindowFn wfn = user ? (GetDpiForWindowFn)(void *)GetProcAddress(user, "GetDpiForWindow") : NULL;
    if (wfn) { UINT d = wfn(hwnd); if (d >= 48 && d <= 960) wdpi = d; }
    uint64_t qx = ((uint64_t)cw * 256ULL * 96ULL + (uint64_t)wdpi / 2ULL) / (uint64_t)wdpi;
    uint64_t qy = ((uint64_t)ch * 256ULL * 96ULL + (uint64_t)wdpi / 2ULL) / (uint64_t)wdpi;
    w->metrics_valid = 1;
    w->w = cw; w->h = ch; w->lw_q8 = (uint32_t)qx; w->lh_q8 = (uint32_t)qy;
    w->frame_ready = 0; w->active_rev = 0; w->last_issued = 0; w->painted_rev = 0;
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    if (show_policy == 0) SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    else SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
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
    int64_t last_seq = w->next_seq - 1;
    if (expected_sequence > last_seq) { ReleaseSRWLockExclusive(&g_lock); return WG_STALE; }
    int need_reset = w->overflow || expected_sequence < last_seq;
    if (need_reset && w->overflow) {
        need_reset = 1;
    } else if (expected_sequence < last_seq) {
        if (w->qcount > 0 && w->queue[0].seq != expected_sequence + 1) need_reset = 1;
        else if (w->qcount == 0) need_reset = 1;
    }
    if (need_reset) {
        int64_t reset_last = w->overflow ? w->overflow_last : last_seq;
        if (reset_last <= expected_sequence) {
            if (w->overflow_last > expected_sequence) reset_last = w->overflow_last;
            else if (last_seq > expected_sequence) reset_last = last_seq;
            else { ReleaseSRWLockExclusive(&g_lock); return WG_STALE; }
        }
        memset(out, 0, 48);
        out[0] = 'W'; out[1] = 'G'; out[2] = 'I'; out[3] = 'E';
        wr16(out + 4, 1); wr16(out + 6, 48);
        wr32(out + 8, 0); wr32(out + 12, 64); wr32(out + 16, 0); wr32(out + 20, 1);
        wr64(out + 24, (int64_t)w->handle);
        wr64(out + 32, expected_sequence);
        wr64(out + 40, reset_last);
        *written = 48;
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
        size_t add = 64 + e->text_len;
        if (header_and_records_base + (count + 1) * 64 + payload + e->text_len > (size_t)max_bytes) break;
        payload += e->text_len;
        count++;
        used++;
    }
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
    }
    *written = total;
    ReleaseSRWLockExclusive(&g_lock);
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
    if (ww != win->w || wh != win->h) { ReleaseSRWLockExclusive(&g_lock); return WG_INVALID; }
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
        rc = make_backing(pending, win->w, win->h, win->frame_ready ? &win->active : NULL);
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
    void *bits = NULL;
    BITMAPINFO bmi;
    memset(&bmi, 0, sizeof(bmi));
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = (LONG)w->w;
    bmi.bmiHeader.biHeight = -(LONG)w->h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    HDC memdc = CreateCompatibleDC(NULL);
    HGDIOBJ old = NULL;
    HBITMAP bmp = CreateDIBSection(NULL, &bmi, DIB_RGB_COLORS, &bits, NULL, 0);
    int ok = 0;
    if (memdc && bmp && bits) {
        old = SelectObject(memdc, bmp);
        memset(bits, 0, (size_t)w->w * w->h * 4);
        SendMessageW(w->hwnd, WM_PRINTCLIENT, (WPARAM)(uintptr_t)memdc, PRF_CLIENT);
        GdiFlush();
        uint32_t stride = w->w * 4;
        for (uint32_t row = 0; row < th; row++) {
            const uint8_t *src = (const uint8_t *)bits + (size_t)(ty + row) * stride + (size_t)tx * 4;
            uint8_t *dst = out + (size_t)row * tw * 4;
            for (uint32_t x = 0; x < tw; x++) {
                dst[x * 4 + 0] = src[x * 4 + 2];
                dst[x * 4 + 1] = src[x * 4 + 1];
                dst[x * 4 + 2] = src[x * 4 + 0];
                dst[x * 4 + 3] = src[x * 4 + 3];
            }
        }
        ok = 1;
    }
    if (memdc) {
        if (old) SelectObject(memdc, old);
        DeleteDC(memdc);
    }
    if (bmp) DeleteObject(bmp);
    ReleaseSRWLockExclusive(&g_lock);
    if (!ok) return WG_DEVICE;
    *written = need;
    return WG_OK;
}


