/* ARM64 base PE layout. Renderer must retain the original virtual reserve
 * and trim only verified-zero trailing raw payload to the 4KiB seed. */
.section .wangrx,"xr"
.balign 4096
.globl wang_user_slot_entry
wang_user_slot_entry:
.inst 0xd4200000
.space 4194300,0
.section .wangro,"dr"
.balign 4096
.space 4194304,0
.section .wangrw,"dw"
.balign 4096
.space 4194304,0
.section .wangrel,"dr"
.balign 4096
.space 4194304,0
.section .wangmap,"dr"
.balign 8
.globl wang_provider_map
wang_provider_map:
.quad 0x00314d50474e4157
/* Exact reviewed count and typed function pointers (not guessed from
 * local source or an arbitrary PE export table) supplied after bootstrap. */
#include "win_arm64_secure_map.inc"
