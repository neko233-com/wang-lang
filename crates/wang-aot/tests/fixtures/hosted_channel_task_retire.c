/* Exercise the real hosted scheduler without changing a public symbol or
 * requiring console heap diagnostics. Pointers are read only while owned. */
#include "../../src/runtime.c"

#define CHECK(p) do { if (!(p)) { fprintf(stderr,"line %d\n", __LINE__); return 1; } } while(0)
static void worker(void *ctx) { (void)ctx; }
static void receive(void *ctx) {
    int64_t q = ((int64_t*)ctx)[1];
    wang_channel_receive(q);
}
static int64_t spawn(void (*entry)(void *), int64_t q) {
    return wang_task_spawn((int64_t)(intptr_t)entry, wang_task_ctx_new(1,q,0,0,0),0);
}
static int retained_parent;
static int64_t resume(void *slots, int64_t pc, int64_t status) {
    (void)slots; (void)pc; (void)status;
    return 0;
}
static void link_resume(void *ctx) {
    int64_t child = wang_task_spawn_resumable((int64_t)(intptr_t)resume, 1, 1 << 16, 0,
                                             ((int64_t*)ctx)[1], 0, 0, 0);
    retained_parent = child && wang_current_task->had_children;
}
int main(void) {
    int64_t q = wang_channel_create(4096);
    WChannel *alias = (WChannel *)(intptr_t)q;
    CHECK(wang_channel_send(q, 23));
    CHECK(wang_channel_try_send(q, 0));
    CHECK(wang_channel_close(q));
    CHECK(!wang_channel_try_send(q, 55));
    CHECK(wang_channel_try_receive(q) == 23 && alias->data != NULL);
    CHECK(wang_channel_receive_or(q, 88) == 0 && alias->data == NULL);
    CHECK(wang_channel_capacity(q) == 4096 && wang_channel_len(q) == 0);
    CHECK(wang_channel_close(q) && wang_channel_receive_or(q, 17) == 17);
    wang_channel_local_drop(q);
    CHECK(wang_channels == NULL);

    int64_t live = wang_channel_create(1);
    int64_t reading = spawn(receive, live);
    CHECK(wang_task_cancel(reading));
    CHECK(!wang_task_join(reading) && wang_task_cancelled(reading));
    wang_task_local_drop(reading);

    int64_t held = spawn(worker, 0);
    for (int i=0; i<2048; ++i) {
        int64_t t = spawn(worker, 0);
        if (i%2) { CHECK(wang_task_join(t)); CHECK(wang_task_join(t)); }
        wang_task_local_drop(t);
    }
    wang_task_drain();
    CHECK(wang_task_join(held));
    CHECK(wang_pool.registry == (WTask *)(intptr_t)held);
    CHECK(!wang_pool.registry->registry_next);
    CHECK(wang_channels == (WChannel *)(intptr_t)live);
    wang_task_domain_drop();
    wang_channel_domain_drop();
    CHECK(!wang_pool.registry && !wang_channels);
    /* Local repeated cleanup has already happened; the empty domain is safe. */
    wang_task_domain_drop();
    wang_channel_domain_drop();
    int64_t dependency = spawn(worker, 0);
    int64_t parent = spawn(link_resume, dependency);
    CHECK(wang_task_join(parent));
    CHECK(retained_parent);
    wang_task_local_drop(parent);
    wang_task_drain();
    wang_task_domain_drop();
    puts("hosted-channel-task-retire-ok");
    return 0;
}
