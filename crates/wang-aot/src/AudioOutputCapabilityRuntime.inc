/* Included only by the separately frozen compiler-owned capability profile.
 * Physical ABI one exact i64 slot -> one Result handle; no raw OS pointer. */
#include "AppleAudioOutputCapabilityProvider.c"

int64_t wang_audio_output_default_availability(int64_t version) {
    const enum WadcStatus code = wadc_query_default_output(version);
    if (code == WADC_AVAILABLE || code == WADC_NO_DEFAULT_ROUTE)
        return wang_result_new(0, code == WADC_AVAILABLE ? 1 : 0);
    const char *message = "QueryFailed";
    if (code == WADC_INVALID_VERSION) message = "InvalidArgument";
    else if (code == WADC_UNSUPPORTED) message = "Unsupported";
    return wang_result_new(1, (slot_t)(intptr_t)t_wstr_new(message, t_strlen_(message)));
}
