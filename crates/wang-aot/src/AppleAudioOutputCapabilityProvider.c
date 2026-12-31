// Maintainer-compiled stock provider. Pure route metadata query, not audio I/O.
#include "AudioOutputCapabilityProvider.h"
#include <TargetConditionals.h>
#if !TARGET_OS_OSX || !(defined(__arm64__) || defined(__aarch64__))
#error "Audio output capability provider is macOS ARM64 only"
#endif
#include <CoreAudio/CoreAudio.h>
#include <stddef.h>
_Static_assert(sizeof(AudioDeviceID) == sizeof(uint32_t), "AudioDeviceID carrier changed");

static enum WadcStatus wadc_query_default_output(int64_t version) {
    // Fail closed before any system capability query for an unknown version.
    if (version != 1) return WADC_INVALID_VERSION;
    const AudioObjectPropertyAddress address = {
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain
    };
    if (!AudioObjectHasProperty(kAudioObjectSystemObject, &address))
        return WADC_UNSUPPORTED;
    AudioDeviceID device = kAudioObjectUnknown;
    UInt32 returned_bytes = sizeof(device);
    const OSStatus status = AudioObjectGetPropertyData(
        kAudioObjectSystemObject, &address, 0, NULL, &returned_bytes, &device);
    // Device identifier is intentionally local. No stream or device object is
    // opened, no default is changed, and no name or identifier is returned.
    return wadc_classify((int32_t)status, returned_bytes, device != kAudioObjectUnknown);
}
