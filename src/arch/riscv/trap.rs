// trap处理

use crate::arch::riscv::context::TrapContext;
use crate::arch::riscv::syscall;
use crate::config;
use crate::mm;
use crate::task;

#[no_mangle]
pub extern "C" fn trap_handler(trap_ctx: &mut TrapContext) -> &mut TrapContext {
    // 读取 scause
    let scause: usize;
    unsafe { core::arch::asm!("csrr {}, scause", out(reg) scause); }
    let is_interrupt = (scause >> 63) != 0;
    let code = scause & 0xFFF;

    if code == 8 && !is_interrupt {
        // 系统调用
        trap_ctx.sepc += 4;
        syscall::syscall(trap_ctx);
        return trap_ctx;
    }

    if is_interrupt {
        match code {
            5 => { // SupervisorTimer
                set_next_timer();
                task::schedule();
            }
            9 => { // SupervisorExternal
                crate::driver::plic::handle_external_interrupt();
            }
            _ => {}
        }
        return trap_ctx;
    }

    // 异常
    match code {
        12 | 13 | 15 => { // 页面错误
            let stval: usize;
            unsafe { core::arch::asm!("csrr {}, stval", out(reg) stval); }
            error!("page fault at 0x{:x}", stval);
            if let Some(p) = task::current_process() {
                let p = p.lock();
                if stval >= p.ustack_bottom().saturating_sub(config::PAGE_SIZE)
                    && stval < p.ustack_bottom() {
                    drop(p);
                    if mm::extend_stack(stval).is_err() {
                        task::exit_current(-1);
                    }
                    return trap_ctx;
                }
            }
            task::exit_current(-1);
        }
        2 => { // IllegalInstruction
            error!("illegal instruction at 0x{:x}", trap_ctx.sepc);
            task::exit_current(-1);
        }
        _ => {
            error!("unhandled trap: code={}", code);
            task::exit_current(-1);
        }
    }
    trap_ctx
}

// 陷阱入口汇编
core::arch::global_asm!(
    r#"
    .section .text.trap
    .align 4
    .globl trap_vector
trap_vector:
    csrrw   sp, sscratch, sp
    addi    sp, sp, -{sz}
    sd      x1, 8(sp)
    sd      x3, 24(sp)
    sd      x4, 32(sp)
    sd      x5, 40(sp)
    sd      x6, 48(sp)
    sd      x7, 56(sp)
    sd      x8, 64(sp)
    sd      x9, 72(sp)
    sd      x10, 80(sp)
    sd      x11, 88(sp)
    sd      x12, 96(sp)
    sd      x13, 104(sp)
    sd      x14, 112(sp)
    sd      x15, 120(sp)
    sd      x16, 128(sp)
    sd      x17, 136(sp)
    sd      x18, 144(sp)
    sd      x19, 152(sp)
    sd      x20, 160(sp)
    sd      x21, 168(sp)
    sd      x22, 176(sp)
    sd      x23, 184(sp)
    sd      x24, 192(sp)
    sd      x25, 200(sp)
    sd      x26, 208(sp)
    sd      x27, 216(sp)
    sd      x28, 224(sp)
    sd      x29, 232(sp)
    sd      x30, 240(sp)
    sd      x31, 248(sp)
    csrr    t0, sstatus
    csrr    t1, sepc
    sd      t0, 256(sp)
    sd      t1, 264(sp)
    csrr    t0, sscratch
    sd      t0, 16(sp)
    mv      a0, sp
    call    trap_handler
    ld      t0, 256(sp)
    ld      t1, 264(sp)
    csrw    sstatus, t0
    csrw    sepc, t1
    ld      x1, 8(sp)
    ld      x3, 24(sp)
    ld      x4, 32(sp)
    ld      x5, 40(sp)
    ld      x6, 48(sp)
    ld      x7, 56(sp)
    ld      x8, 64(sp)
    ld      x9, 72(sp)
    ld      x10, 80(sp)
    ld      x11, 88(sp)
    ld      x12, 96(sp)
    ld      x13, 104(sp)
    ld      x14, 112(sp)
    ld      x15, 120(sp)
    ld      x16, 128(sp)
    ld      x17, 136(sp)
    ld      x18, 144(sp)
    ld      x19, 152(sp)
    ld      x20, 160(sp)
    ld      x21, 168(sp)
    ld      x22, 176(sp)
    ld      x23, 184(sp)
    ld      x24, 192(sp)
    ld      x25, 200(sp)
    ld      x26, 208(sp)
    ld      x27, 216(sp)
    ld      x28, 224(sp)
    ld      x29, 232(sp)
    ld      x30, 240(sp)
    ld      x31, 248(sp)
    ld      t0, 16(sp)
    csrw    sscratch, t0
    addi    sp, sp, {sz}
    sret
"#,
    sz = const core::mem::size_of::<TrapContext>(),
);

pub extern "C" fn trap_vector() {}

pub fn set_next_timer() {
    let time = riscv::register::time::read64();
    crate::sbi::set_timer(time + config::TICKS_PER_SLICE as u64);
}
