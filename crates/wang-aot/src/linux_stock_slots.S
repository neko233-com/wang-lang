.section .wang_user_rx,"ax",@progbits
.byte 0xcc
.section .wang_user_r,"a",@progbits
.byte 0
.section .wang_user_rw,"aw",@nobits
.space 0x1000000
.section .note.GNU-stack,"",@progbits
