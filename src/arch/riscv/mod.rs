//! Architecture-specific code - RISC-V 64-bit

pub mod context;
pub mod trap;
pub mod syscall;

use crate::config;
use riscv::register::*;

/// Global assembly: boot sequence
global_asm!(r#"
.section .text.entry
.globl _start
_start:
    # Set up per-CPU stack pointer for boot hart
    la sp, boot_stack_top
    # Clear sstatus.SIE (disable supervisor interrupts during init)
    csrw sie, zero
    # Jump to Rust entry point
    j rust_main

.section .bss.stack
.align 12  # 4 KiB alignment
boot_stack_bottom:
    .space 4096 * 64  # 256 KiB kernel boot stack
boot_stack_top:
"#);

/// Initialize RISC-V architecture components
pub fn init() {
    // Enable supervisor-level interrupts
    unsafe {
        // Set up trap handler address
        stvec::write(trap::trap_vector as usize, stvec::TrapMode::Direct);
        // Enable interrupts: timer + external (keyboard, disk, etc.)
        sie::set_sext();
        sie::set_stimer();
        // Enable FPU if available
        sstatus::set_fs(sstatus::FS::Dirty);
    }
    info!("[arch] RISC-V architecture initialized");
}

/// Get current time from the machine timer
pub fn get_time() -> u64 {
    riscv::register::time::read64()
}

/// Get current CPU hart ID
pub fn hart_id() -> usize {
    riscv::register::mhartid::read()
}

/// Disable interrupts and return previous interrupt state
pub fn intr_off() -> bool {
    let sstatus = sstatus::read();
    let enabled = sstatus.sie();
    unsafe { sstatus::clear_sie() };
    enabled
}

/// Enable interrupts
pub fn intr_on() {
    unsafe { sstatus::set_sie() };
}

/// Restore interrupt state
pub fn intr_restore(enabled: bool) {
    if enabled {
        intr_on();
    } else {
        intr_off();
    }
}
