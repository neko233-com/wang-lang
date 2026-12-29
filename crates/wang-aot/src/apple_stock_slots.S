.section __TEXT,__wangrx,regular,pure_instructions
.p2align 14
.globl _main
_main:
  b .
.space 65532,0
.section __WANG_RO,__wangro,regular
.p2align 14
.globl _wang_stock_ro_slot
_wang_stock_ro_slot:
.space 65536,0
.section __DATA,__wangrw,regular
.p2align 14
.globl _wang_stock_rw_slot
_wang_stock_rw_slot:
.space 65536,0
