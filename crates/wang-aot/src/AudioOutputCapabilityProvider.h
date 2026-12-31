#ifndef WANG_AUDIO_OUTPUT_CAPABILITY_PROVIDER_H
#define WANG_AUDIO_OUTPUT_CAPABILITY_PROVIDER_H
#include <stdint.h>
// Internal status codes; only the availability bool or a fixed error crosses
// the Wang ABI. The provider never exports device identifiers or handles.
enum WadcStatus {
    WADC_NO_DEFAULT_ROUTE = 0,
    WADC_AVAILABLE = 1,
    WADC_UNSUPPORTED = 2,
    WADC_QUERY_FAILED = 3,
    WADC_INVALID_VERSION = 4
};
static inline enum WadcStatus wadc_classify(int32_t status, uint32_t returned_bytes, int has_default) {
    if (status != 0 || returned_bytes != sizeof(uint32_t)) return WADC_QUERY_FAILED;
    return has_default ? WADC_AVAILABLE : WADC_NO_DEFAULT_ROUTE;
}
#endif
