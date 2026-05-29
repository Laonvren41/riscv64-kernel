//! Boot assembly for RISC-V 64-bit
//!
//! This is included via global_asm! in main.rs

# RISC-V 64-bit boot entry point
# CPU starts here in M-mode (or S-mode with SBI)
# We assume RustSBI has already prepared S-mode for us

.section .text.entry
.globl _start
_start:
    # Only boot hart continues, others wait
    csrr    a0, mhartid
    bnez    a0, secondary_hart

    # Set up stack pointer for boot hart
    la      sp, boot_stack_top

    # Disable interrupts during initialization
    csrw    sie, zero
    csrw    sip, zero

    # Clear BSS section
    la      a0, sbss
    la      a1, ebss
    bgeu    a0, a1, 2f
1:
    sd      zero, (a0)
    addi    a0, a0, 8
    bltu    a0, a1, 1b
2:

    # Jump to Rust main
    tail    rust_main

# Secondary harts spin-wait for now
secondary_hart:
    wfi
    j       secondary_hart

.section .bss.stack
.align 12  # 4 KiB page alignment
.globl boot_stack_bottom
boot_stack_bottom:
    .space 4096 * 64   # 256 KiB
.globl boot_stack_top
boot_stack_top:
