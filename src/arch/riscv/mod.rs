// RISC-V架构代码

pub mod context;
pub mod trap;
pub mod syscall;

use riscv::register::*;

// 启动汇编在boot.S中，通过main.rs的global_asm!引入

pub fn init() {
    info!("arch: setting stvec...");
    unsafe {
        stvec::write(trap::trap_vector as usize, stvec::TrapMode::Direct);
    }
    info!("arch: enabling interrupts...");
    unsafe {
        sie::set_sext();
        sie::set_stimer();
    }
    info!("arch init done");
}

pub fn get_time() -> u64 {
    riscv::register::time::read64()
}

pub fn hart_id() -> usize {
    riscv::register::mhartid::read()
}

pub fn intr_off() -> bool {
    let s = sstatus::read();
    let enabled = s.sie();
    unsafe { sstatus::clear_sie() };
    enabled
}

pub fn intr_on() {
    unsafe { sstatus::set_sie() };
}
