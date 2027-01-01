#ifndef WANG_GRAPHICS_PACKET_V1_H
#define WANG_GRAPHICS_PACKET_V1_H
#include <stddef.h>
#include <stdint.h>

/* Private fixed graphics packet parser. No OS/GPU calls or raw Wang FFI.
 * Callers must own a stable copy of the byte extent throughout parsing. */
enum {
    WG3_MAX_VERTICES=4096, WG3_MAX_INDICES=12288, WG3_MAX_JOINTS=128,
    WG3_MAX_DRAWS=16, WG3_RESOURCE_SLOTS=8, WG3_MAX_GEOMETRY=426016,
    WG3_MAX_FRAME=98864, WG3_MAX_PIXELS=1048576
};
#define WG3_MAX_GENERATION INT64_C(2147483647)

typedef enum Wg3ParseCode {
    WG3_PARSE_OK=0,
    WG3_GEOMETRY_EXTENT, WG3_GEOMETRY_HEADER, WG3_GEOMETRY_SHAPE,
    WG3_GEOMETRY_FINITE, WG3_GEOMETRY_TEXTURE, WG3_GEOMETRY_LANE,
    WG3_GEOMETRY_WEIGHT_SUM, WG3_GEOMETRY_INDEX,
    WG3_FRAME_EXTENT, WG3_FRAME_HEADER, WG3_FRAME_SHAPE, WG3_DRAW_EXTENT,
    WG3_DRAW_SHAPE, WG3_ACTOR_ORDER, WG3_ACTOR_MISMATCH,
    WG3_DUPLICATE_ACTOR_RESOURCE, WG3_PALETTE_FINITE, WG3_FRAME_TAIL
} Wg3ParseCode;

typedef struct Wg3GeometryInfo {
    uint32_t vertices, indices, joints;
    uint32_t base_offset, delta_offset, index_offset;
} Wg3GeometryInfo;

typedef struct Wg3DrawInfo {
    uint64_t handle;
    uint32_t actor, rgba, weight_bits, joints, palette_offset, palette_bytes;
} Wg3DrawInfo;

typedef struct Wg3FrameInfo {
    uint64_t owner, sequence;
    uint32_t width, height, clear_rgba, draws;
    Wg3DrawInfo draw[WG3_MAX_DRAWS];
} Wg3FrameInfo;

/* Metadata is written only on complete success. A valid packet does not
 * authenticate owner/handle, sequence, resource state or backend authority. */
Wg3ParseCode wg3_parse_geometry(const uint8_t *raw, size_t length, Wg3GeometryInfo *out);
Wg3ParseCode wg3_parse_frame(const uint8_t *raw, size_t length, Wg3FrameInfo *out);

#endif
