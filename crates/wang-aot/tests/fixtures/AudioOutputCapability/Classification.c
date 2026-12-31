// Synthetic, platform-independent classification; no CoreAudio or OS call.
#include "../../../src/AudioOutputCapabilityProvider.h"
#include <assert.h>

int main(void) {
    assert(wadc_classify(0, 4, 0) == WADC_NO_DEFAULT_ROUTE);
    assert(wadc_classify(0, 4, 1) == WADC_AVAILABLE);
    assert(wadc_classify(-1, 4, 1) == WADC_QUERY_FAILED);
    assert(wadc_classify(0, 0, 1) == WADC_QUERY_FAILED);
    assert(wadc_classify(0, 8, 1) == WADC_QUERY_FAILED);
    return 0;
}
