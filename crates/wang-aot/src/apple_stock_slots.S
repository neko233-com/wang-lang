.text
.p2align 2
.globl _main
_main:
 b _wang_stock_rx_slot
.section __WANG_RX,__wangrx,regular,pure_instructions
.p2align 14
.globl _wang_stock_rx_slot
_wang_stock_rx_slot:
 b .
.space 16380,0
.section __WANG_RO,__wangro,regular
.p2align 14
.globl _wang_stock_ro_slot
_wang_stock_ro_slot:
.space 16384,0
.section __WANG_RW,__wangrw,regular
.p2align 14
.globl _wang_stock_rw_slot
_wang_stock_rw_slot:
.space 16384,0
