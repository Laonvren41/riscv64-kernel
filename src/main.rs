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
mod syscall;
mod task;

use core::arch::global_asm;

global_asm!(include_str!("arch/riscv/boot.S"));
global_asm!(include_str!("arch/riscv/switch.S"));

#[no_mangle]
pub extern "C" fn rust_main() -> ! {
    clear_bss();
    driver::uart::init();
    info!("Hello, riscv64-kernel!");

    arch::riscv::init();
    mm::init();
    driver::init();
    fs::init();
    task::init();

    task::run_first_task();
    panic!("should not reach here");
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
