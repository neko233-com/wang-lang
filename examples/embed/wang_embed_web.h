/* Buffer helpers for Wang Embed ABI 2 on wasm32. Native SDKs do not
 * export these helpers. Use wang_embed.h for the general Embed API. */
#ifndef WANG_EMBED_WEB_H
#define WANG_EMBED_WEB_H

#include "wang_embed.h"

#ifdef __cplusplus
extern "C" {
#endif

#define WANG_EMBED_WEB_SCRATCH_VERSION 1
#define WANG_EMBED_WEB_SCRATCH_MAX_BYTES (16u * 1024u * 1024u)

uint32_t wang_embed_web_scratch_version(void);

/*
 * Returns eight-byte-aligned storage owned by this WebAssembly instance.
 * A zero-byte or over-limit request returns NULL and keeps valid storage.
 * Initialize all ABI records before using them. A successful reserve may
 * move storage or grow linear memory, so reacquire host views afterward.
 * Do not reserve or clear while an Embed call is using the storage.
 */
uint8_t* wang_embed_web_scratch_reserve(size_t bytes);

/* Release temporary storage. Engine handles remain owned by the host. */
void wang_embed_web_scratch_clear(void);

#ifdef __cplusplus
}
#endif

#endif
