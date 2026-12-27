/* Exercise the production resolver against a counted loader. No timing
 * threshold and no hooks in the shipped runtime. */
#include <assert.h>
#include <dlfcn.h>
#include <string.h>

static _Thread_local unsigned lookups;
static _Thread_local int worker_slot;
static void *lookup(void *handle, const char *name) {
    ++lookups;
    if (strcmp(name, "worker_slot") == 0) return &worker_slot;
    if (strlen(name) >= 128) return &lookups;
    return dlsym(handle, name);
}
#define dlsym lookup
#include "../../src/runtime.c"
#undef dlsym

static const char *lib = "/usr/lib/libSystem.B.dylib";

static void *probe(void *arg) {
    (void)arg;
    unsigned start = lookups;
    for (int i = 0; i < 512; ++i) {
        assert(wang_ffi_resolve(lib, "worker_slot") == &worker_slot);
    }
    assert(lookups == start + 1);
    return NULL;
}

int main(int argc, char **argv) {
    (void)argv;
    probe(NULL);
    pthread_t worker;
    assert(pthread_create(&worker, NULL, probe, NULL) == 0);
    assert(pthread_join(worker, NULL) == 0);

    char buffer[160] = "getpid";
    WangStr library = { .data = (char *)lib, .len = strlen(lib) };
    WangStr name = { .data = buffer, .len = strlen(buffer) };
    void *pid = wang_ptr_resolve(&library, &name);
    assert(((int(*)(void))pid)() == getpid());
    strcpy(buffer, "strlen");
    void *length = wang_ptr_resolve(&library, &name);
    assert(((size_t(*)(const char *))length)("Wang") == 4);
    unsigned before = lookups;
    strcpy(buffer, "getpid");
    assert(wang_ptr_resolve(&library, &name) == pid);
    assert(before == lookups);
    if (argc > 1) {
        name.len = 9;
        wang_ptr_resolve(&library, &name); /* embedded NUL after a cached prefix */
        return 3;
    }
    memset(buffer, 'x', sizeof(buffer));
    name.len = sizeof(buffer);
    assert(wang_ptr_resolve(&library, &name) == &lookups);
    assert(wang_ptr_resolve(&library, &name) == &lookups);
    assert(lookups == before + 2);
    return 0;
}
