#ifndef WANG_PRIVATE_SESSION_WINDOWS_H
#define WANG_PRIVATE_SESSION_WINDOWS_H
#include <stddef.h>
#include <stdint.h>

/* Internal Win64 COFF companion. The typed runtime passes its own authorized
 * sandbox root, never a language-supplied filename. Returns 1 only for an
 * independently verified 64-byte lowercase-hex token. Refusal clears out. */
int32_t wg_read_private_session(const char *absolute_utf8, size_t length, uint8_t out[64]);
#endif
