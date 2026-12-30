/* Optional freestanding Win64 COFF companion. The ordinary runtime owns
 * strings, allocations, results and startup, including console arguments. */
#include "GuiCpuWindowProvider.c"

typedef int64_t slot_t;
typedef struct TWangStr {
    char *data;
    size_t len, cap, owner_len;
    struct TWangStr *owner;
} TWangStr;
_Static_assert(sizeof(TWangStr) == 40 && offsetof(TWangStr, owner) == 32,
               "runtime_types.c string ABI");

extern void *wang_rt_alloc(size_t);
extern void wang_rt_free(void *);
extern TWangStr *wang_str_new(const char *, size_t);
extern int64_t wang_result_new(int64_t, slot_t);
#define t_alloc wang_rt_alloc
#define t_free wang_rt_free
#define t_wstr_new wang_str_new
static size_t t_strlen_(const char *s) {
    size_t n = 0;
    while (s[n]) ++n;
    return n;
}
#include "GuiCpuWindowRuntime.inc"
