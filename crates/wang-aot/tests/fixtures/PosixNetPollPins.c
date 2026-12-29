/* Exercise the exact private registry implementation without an alternate
 * copy or a production test hook. No NDEBUG-dependent assertions. */
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <netinet/in.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>
typedef int64_t slot_t;
static int expected_trap;
static int64_t pn_fail(const char *format, ...) {
    if (expected_trap && strstr(format, "active I/O")) return -2;
    fprintf(stderr, "unexpected trap: %s\n", format);
    abort();
}
#include "../../src/posix_net_registry.inc"
#define REQUIRE(x) do { if (!(x)) { fprintf(stderr, "failed line %d: %s\n", __LINE__, #x); abort(); } } while (0)
static void *close_worker(void *arg) {
    REQUIRE(pn_close(*(int64_t *)arg) == 0);
    return NULL;
}
static void stream_race(void) {
    int pair[2], fresh[2];
    REQUIRE(socketpair(AF_UNIX, SOCK_STREAM, 0, pair) == 0);
    int oldfd = pair[0];
    int64_t id = pn_register(pair[0], PX_STREAM);
    REQUIRE(id > 0);
    pthread_mutex_lock(&pn_guard);
    PxSocket *pins[256];
    for (unsigned i = 0; i < 256; ++i) {
        pins[i] = pn_pin_poll_locked(id, i % 2 ? 1U : 2U);
        REQUIRE(pins[i] && pins[i]->fd == oldfd);
    }
    REQUIRE(pins[0]->pins == 256);
    REQUIRE(!pn_pin_poll_locked(id, 4));
    pthread_mutex_unlock(&pn_guard);
    pthread_t closer;
    REQUIRE(pthread_create(&closer, NULL, close_worker, &id) == 0);
    struct pollfd event = {oldfd, POLLIN, 0};
    REQUIRE(poll(&event, 1, 1000) == 1);
    REQUIRE(pthread_join(closer, NULL) == 0);
    REQUIRE(fcntl(oldfd, F_GETFD) >= 0); // still pinned: no reuse
    char byte;
    REQUIRE(recv(pair[1], &byte, 1, 0) == 0); // shutdown woke peer
    REQUIRE(socketpair(AF_UNIX, SOCK_STREAM, 0, fresh) == 0);
    REQUIRE(fresh[0] != oldfd && fresh[1] != oldfd);
    int64_t successor = pn_register(fresh[0], PX_STREAM);
    REQUIRE(successor > id);
    pthread_mutex_lock(&pn_guard);
    REQUIRE(!pn_find_locked(id));
    REQUIRE(!pn_pin_poll_locked(id, 1));
    REQUIRE(pn_find_locked(successor)->fd == fresh[0]);
    for (unsigned i = 0; i < 256; ++i) {
        REQUIRE(pn_unpin_locked(pins[i]) == 1);
        if (i != 255) REQUIRE(fcntl(oldfd, F_GETFD) >= 0);
    }
    pthread_mutex_unlock(&pn_guard);
    REQUIRE(fcntl(oldfd, F_GETFD) == -1 && errno == EBADF);
    REQUIRE(send(fresh[1], "z", 1, 0) == 1);
    REQUIRE(recv(fresh[0], &byte, 1, 0) == 1 && byte == 'z');
    REQUIRE(pn_close(successor) == 0);
    close(fresh[1]); close(pair[1]);
}
static void stream_io_pin_race(void) {
    int pair[2], fresh[2];
    REQUIRE(socketpair(AF_UNIX, SOCK_STREAM, 0, pair) == 0);
    const int fd = pair[0];
    int64_t id = pn_register(fd, PX_STREAM);
    REQUIRE(pn_set_handle_mode(id, 1) == 0);
    REQUIRE(fcntl(fd, F_GETFL) & O_NONBLOCK);
    int mode = 0;
    PxSocket *pin = pn_pin_stream(id, &mode);
    REQUIRE(pin && pin->fd == fd && mode == 1);
    expected_trap = 1;
    REQUIRE(pn_set_handle_mode(id, 0) == -2);
    expected_trap = 0;
    REQUIRE(fcntl(fd, F_GETFL) & O_NONBLOCK);
    char byte;
    REQUIRE(recv(fd, &byte, 1, 0) == -1 && (errno == EAGAIN || errno == EWOULDBLOCK));
    pn_unpin_stream(pin);
    REQUIRE(pn_set_handle_mode(id, 0) == 0);
    REQUIRE(!(fcntl(fd, F_GETFL) & O_NONBLOCK));
    pin = pn_pin_stream(id, &mode);
    REQUIRE(pin && mode == 0);
    pthread_t closer;
    REQUIRE(pthread_create(&closer, NULL, close_worker, &id) == 0);
    // Close shuts down the stream and wakes a read while the original fd
    // remains pinned, whether close runs before or after the read begins.
    REQUIRE(recv(pin->fd, &byte, 1, 0) == 0);
    REQUIRE(pthread_join(closer, NULL) == 0);
    REQUIRE(!pn_pin_stream(id, &mode));
    REQUIRE(fcntl(fd, F_GETFD) >= 0);
    REQUIRE(socketpair(AF_UNIX, SOCK_STREAM, 0, fresh) == 0);
    REQUIRE(fresh[0] != fd && fresh[1] != fd);
    pn_unpin_stream(pin);
    REQUIRE(fcntl(fd, F_GETFD) == -1 && errno == EBADF);
    REQUIRE(send(fresh[1], "x", 1, 0) == 1);
    REQUIRE(recv(fresh[0], &byte, 1, 0) == 1 && byte == 'x');
    close(fresh[0]); close(fresh[1]); close(pair[1]);
}
static void listener_and_collision(void) {
    int listener = socket(AF_INET, SOCK_STREAM, 0);
    int udp = socket(AF_INET, SOCK_DGRAM, 0);
    REQUIRE(listener >= 0 && udp >= 0);
    struct sockaddr_in address = {0};
    address.sin_family = AF_INET; address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    REQUIRE(bind(listener, (struct sockaddr *)&address, sizeof(address)) == 0);
    REQUIRE(listen(listener, 1) == 0);
    int64_t a = pn_register(listener, PX_LISTENER);
    pthread_mutex_lock(&pn_guard);
    PxSocket *pin = pn_pin_poll_locked(a, 1);
    REQUIRE(pin && pin->fd == listener);
    // Force an ID collision, not thousands of opened test sockets.
    pn_next = a + PN_BUCKET_COUNT - 1;
    pthread_mutex_unlock(&pn_guard);
    int64_t b = pn_register(udp, PX_UDP);
    REQUIRE(b == a + PN_BUCKET_COUNT);
    pthread_mutex_lock(&pn_guard);
    REQUIRE(pn_find_locked(a)->fd == listener);
    REQUIRE(pn_find_locked(b)->fd == udp);
    REQUIRE(!pn_pin_poll_locked(b, 1));
    pthread_mutex_unlock(&pn_guard);
    REQUIRE(pn_close(a) == 0);
    REQUIRE(fcntl(listener, F_GETFD) >= 0);
    pthread_mutex_lock(&pn_guard);
    REQUIRE(!pn_find_locked(a) && pn_find_locked(b));
    REQUIRE(pn_unpin_locked(pin) == 1);
    pthread_mutex_unlock(&pn_guard);
    REQUIRE(fcntl(listener, F_GETFD) == -1 && errno == EBADF);
    REQUIRE(pn_close(b) == 0);
    REQUIRE(fcntl(udp, F_GETFD) == -1 && errno == EBADF);
}
int main(void) {
    for (int i = 0; i < 128; ++i) { stream_race(); stream_io_pin_race(); }
    listener_and_collision();
    puts("POSIX poll + I/O pins, 128 each close races, mode, duplicate and collision gates passed");
    return 0;
}
