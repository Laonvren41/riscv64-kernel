//! # riscv64-kernel
//!
//! A RISC-V 64-bit operating system kernel for the National University
//! Computer System Capability Contest (OS Kernel Implementation Track).
//!
//! ## Architecture
//! - **Target**: RISC-V 64-bit (rv64gc) with Sv39 MMU
//! - **Platform**: QEMU virt (preliminary), VisionFive 2 (finals)
//! - **SBI**: RustSBI / OpenSBI
//!
//! ## Features
//! - Memory management: Page-based virtual memory (Sv39), kernel heap, frame allocator
//! - Process management: fork/exec/waitpid/exit, preemptive scheduling
//! - File system: VFS layer with FAT32/in-memory FS support
//! - IPC: Pipes, signals
//! - Synchronization: Mutex, semaphore, condition variables
//! - Device drivers: UART, PLIC, block device
//! - 50+ system calls covering POSIX subset

#![no_std]
#![no_main]
#![feature(panic_info_message)]
#![feature(alloc_error_handler)]
#![feature(linkage)]
#![feature(asm_const)]
#![feature(naked_functions)]

#[macro_use]
extern crate log;
extern crate alloc;

mod arch;
mod config;
mod driver;
mod fs;
mod lang_items;
mod mm;
mod sbi;
mod sync;
mod syscall;
mod task;

use core::arch::global_asm;

global_asm!(include_str!("arch/riscv/boot.S"));
global_asm!(include_str!("arch/riscv/switch.S"));

/// Kernel main entry point - called from assembly in boot.S
#[no_mangle]
pub extern "C" fn rust_main() -> ! {
    // Clear BSS section
    clear_bss();

    // Initialize logging
    driver::uart::init();
    info!("[kernel] Hello, riscv64-kernel!");

    // Initialize architecture-specific components
    arch::riscv::init();

    // Initialize memory management
    mm::init();
    info!("[kernel] Memory management initialized");

    // Initialize device drivers
    driver::init();
    info!("[kernel] Device drivers initialized");

    // Initialize file system
    fs::init();
    info!("[kernel] File system initialized");

    // Initialize process management
    task::init();
    info!("[kernel] Task management initialized");

    // Run the first user process
    task::run_first_task();

    // Kernel should never reach here
    panic!("[kernel] Reached unreachable code after run_first_task()");
}

/// Clear the BSS section during early boot
fn clear_bss() {
    extern "C" {
        fn sbss();
        fn ebss();
    }
    unsafe {
        let start = sbss as *mut u8;
        let end = ebss as *mut u8;
        let len = end as usize - start as usize;
        core::ptr::write_bytes(start, 0u8, len);
    }
}
