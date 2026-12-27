#include "wang_embed.h"
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static size_t read_fixture(const char *path, uint8_t *bytes, size_t limit) {
    FILE *file = fopen(path, "rb");
    assert(file);
    size_t len = fread(bytes, 1, limit, file);
    assert(!ferror(file) && fgetc(file) == EOF && len > 0);
    assert(fclose(file) == 0);
    return len;
}

static int64_t frame(WangEngine *engine, uint64_t handle) {
    WangValue arg = {0};
    arg.kind = WANG_KIND_HANDLE;
    arg.u = handle;
    WangValue result = {0};
    assert(wang_embed_call(engine, NULL, 0, "project_frame", 13, &arg, 1, &result) == WANG_OK);
    assert(result.kind == WANG_KIND_INT);
    return result.i;
}

int main(int argc, char **argv) {
    assert(argc == 6);
    uint8_t base[65536], next[65536], incompatible[65536], key[32];
    size_t base_len = read_fixture(argv[1], base, sizeof(base));
    size_t next_len = read_fixture(argv[2], next, sizeof(next));
    size_t incompatible_len = read_fixture(argv[3], incompatible, sizeof(incompatible));
    assert(read_fixture(argv[4], key, sizeof(key)) == sizeof(key));
    const char *product = "blackengine-fixture";
    const char *channel = "stable";
    WangProtectedUpdateConfig trust = {
        .struct_size = sizeof(trust),
        .minimum_epoch = 1,
        .public_key = key,
        .public_key_len = sizeof(key),
        .product = product,
        .product_len = strlen(product),
        .channel = channel,
        .channel_len = strlen(channel),
        .state_directory = argv[5],
        .state_directory_len = strlen(argv[5]),
    };
    WangConfig config = {0};
    WangEngine *engine = NULL;
    assert(wang_embed_init(&config, &engine) == WANG_OK);
    assert(wang_embed_load_bytecode(engine, base, base_len) == WANG_OK);
    WangProtectedUpdateConfig wrong_size = trust;
    wrong_size.struct_size = 0;
    assert(wang_embed_enable_signed_updates(engine, &wrong_size) == WANG_ERR_INVALID);
    assert(wang_embed_enable_signed_updates(engine, &trust) == WANG_OK);

    WangValue result = {0};
    assert(wang_embed_call(engine, NULL, 0, "project_create", 14, NULL, 0, &result) == WANG_OK);
    uint64_t session = wang_embed_result_handle(engine);
    assert(session && frame(engine, session) == 1101);
    assert(wang_embed_apply_signed_update(engine, next, next_len) == WANG_OK);
    assert(wang_embed_signed_update_epoch(engine) == 2 && frame(engine, session) == 1402);
    assert(wang_embed_apply_signed_update(engine, incompatible, incompatible_len) != WANG_OK);
    assert(wang_embed_signed_update_epoch(engine) == 2 && frame(engine, session) == 1703);
    assert(wang_embed_value_release(engine, session) == WANG_OK);
    wang_embed_shutdown(engine);
    puts("wang-embed signed C ABI activated with a pinned Session");
    return 0;
}
