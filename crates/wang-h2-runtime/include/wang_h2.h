#ifndef WANG_H2_STATIC_PROOF_H
#define WANG_H2_STATIC_PROOF_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Isolated proof ABI. Negative results: -1 AGAIN, -2 ERROR, -3 event
 * buffer too small (non-consuming). All pointer windows are caller-owned,
 * accessible during the call only. No pointer is retained. */
int64_t wang_h2_open(int32_t server_mode);
/* HTTPS pseudo-header scheme; caller owns strictly authenticated ALPN. */
int64_t wang_h2_open_https(int32_t server_mode);
int32_t wang_h2_close(int64_t handle);
int32_t wang_h2_feed(int64_t handle, const uint8_t *window, int32_t length);
int32_t wang_h2_drain(int64_t handle, uint8_t *window, int32_t length);
int32_t wang_h2_transport_eof(int64_t handle);
int32_t wang_h2_drive(int64_t handle);
int32_t wang_h2_status(int64_t handle);
int32_t wang_h2_next_event(int64_t handle, uint8_t *window, int32_t length);
/* Same event format; initial request/response code bit0 indicates receive-half end. */
int32_t wang_h2_next_event_with_end(int64_t handle, uint8_t *window, int32_t length);
int32_t wang_h2_consume(int64_t handle, int32_t stream_id, int32_t length);
int32_t wang_h2_request(int64_t handle, const uint8_t *headers, int32_t length, int32_t end_stream);
int32_t wang_h2_response(int64_t handle, int32_t stream_id, const uint8_t *headers, int32_t length, int32_t end_stream);
int32_t wang_h2_data(int64_t handle, int32_t stream_id, const uint8_t *window, int32_t length, int32_t end_stream);
int32_t wang_h2_trailers(int64_t handle, int32_t stream_id, const uint8_t *headers, int32_t length);
int32_t wang_h2_reset(int64_t handle, int32_t stream_id, int32_t reason);
int32_t wang_h2_goaway(int64_t handle);

#ifdef __cplusplus
}
#endif
#endif
