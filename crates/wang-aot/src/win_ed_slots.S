.section .wangrx,"xr"
.balign 4096
.globl wang_user_slot_entry
wang_user_slot_entry:
 ud2
.space 65534,0
.section .wangro,"dr"
.balign 4096
.space 65536,0
.section .wangrw,"dw"
.balign 4096
.space 65536,0
.section .wangrel,"dr"
.balign 4096
.space 65536,0
.section .wangmap,"dr"
.balign 8
.globl wang_provider_map
wang_provider_map:
.quad 0x00314d50474e4157
.quad 17
.quad wang_bytes_op
.quad wang_crypto_verify_ed25519
.quad wang_fail
.quad wang_println_int
.quad wang_println_str
.quad wang_result_clone_payload
.quad wang_result_payload
.quad wang_result_release
.quad wang_result_tag
.quad wang_rt_free_str
.quad wang_set_loc
.quad wang_str_eq
.quad wang_str_len
.quad wang_str_new
.quad wang_test_begin
.quad wang_test_failure_pending
.quad wang_test_run
