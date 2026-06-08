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

mod config;
mod lang_items;
mod sbi;
mod mm;
mod task;
mod fs;
mod sync;
mod driver;

mod arch;

use core::arch::global_asm;
use core::ptr;

global_asm!(include_str!("arch/riscv/boot.S"));
global_asm!(include_str!("arch/riscv/switch.S"));

fn uart_puts(s: &[u8]) {
    let uart = 0x1000_0000 as *mut u8;
    for &b in s {
        unsafe { core::ptr::write_volatile(uart, b); }
    }
}

#[no_mangle]
pub extern "C" fn rust_main() -> ! {
    clear_bss();
    // 先不初始化uart驱动，直接写寄存器
    uart_puts(b"\n--- kernel start ---\n");
    uart_puts(b"step0\n");

    driver::uart::init();
    uart_puts(b"step1: uart ok\n");

    arch::riscv::init();
    uart_puts(b"step2: arch ok\n");

    mm::init();
    uart_puts(b"step3: mm ok\n");

    fs::init();
    uart_puts(b"step4: fs ok\n");

    task::init();
    uart_puts(b"step5: task ok\n");

    task::run_first_task();
    uart_puts(b"step6: should not reach\n");
    panic!("end");
}

fn clear_bss() {
    extern "C" {
        fn sbss();
        fn ebss();
    }
    unsafe {
        let start = sbss as *mut u8;
        let len = ebss as usize - start as usize;
        core::ptr::write_bytes(start, 0u8, len);
    }
}
