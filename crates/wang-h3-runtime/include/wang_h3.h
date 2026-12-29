#ifndef WANG_H3_STATIC_ABI_H
#define WANG_H3_STATIC_ABI_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
/* Isolated opt-in H3, numeric IPv4 loopback, TLS1.3 exact ALPN.
 * All calls must be made by the endpoint-creating thread.
 * Borrowed windows valid only during the synchronous call; never retained.
 * Negative -1 AGAIN, -2 invalid/error/stale, -3 output too small without pop. */
int64_t wang_h3_listen(const uint8_t *cert,int32_t cert_len,const uint8_t *pkcs8,int32_t key_len,const uint8_t *address,int32_t address_len);
int64_t wang_h3_connect(const uint8_t *ca,int32_t ca_len,const uint8_t *name,int32_t name_len,const uint8_t *address,int32_t address_len);
int32_t wang_h3_drive(int64_t endpoint,int32_t milliseconds);
int32_t wang_h3_status(int64_t endpoint);
int32_t wang_h3_local_addr(int64_t endpoint,uint8_t *out,int32_t length);
int32_t wang_h3_next_event(int64_t endpoint,uint8_t *out,int32_t length);
int64_t wang_h3_request(int64_t endpoint,int64_t connection,const uint8_t *metadata,int32_t length,int32_t end);
int32_t wang_h3_response(int64_t endpoint,int64_t stream,const uint8_t *metadata,int32_t length,int32_t end);
int32_t wang_h3_data(int64_t endpoint,int64_t stream,const uint8_t *window,int32_t length,int32_t end);
int32_t wang_h3_trailers(int64_t endpoint,int64_t stream,const uint8_t *metadata,int32_t length);
int32_t wang_h3_consume(int64_t endpoint,int64_t stream,int32_t count);
int32_t wang_h3_cancel(int64_t endpoint,int64_t stream);
int32_t wang_h3_close_connection(int64_t endpoint,int64_t connection);
/* Server endpoint stop admission + mature GOAWAY; caller bounds peer wait. */
int32_t wang_h3_begin_drain(int64_t endpoint);
int32_t wang_h3_close(int64_t endpoint);
#ifdef __cplusplus
}
#endif
#endif
