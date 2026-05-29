// 系统调用分发

use crate::arch::riscv::context::TrapContext;
use crate::fs;
use crate::task;

// 系统调用号
const SYS_READ: usize = 63;
const SYS_WRITE: usize = 64;
const SYS_OPEN: usize = 56;
const SYS_CLOSE: usize = 57;
const SYS_PIPE: usize = 59;
const SYS_DUP: usize = 23;
const SYS_LSEEK: usize = 62;
const SYS_GETPID: usize = 172;
const SYS_FORK: usize = 220;
const SYS_EXEC: usize = 221;
const SYS_EXIT: usize = 93;
const SYS_WAITPID: usize = 260;
const SYS_SBRK: usize = 214;
const SYS_SLEEP: usize = 101;
const SYS_YIELD: usize = 124;
const SYS_GETTIME: usize = 169;
const SYS_MMAP: usize = 222;
const SYS_MUNMAP: usize = 215;
const SYS_THREAD_CREATE: usize = 1000;
const SYS_UNAME: usize = 160;
const SYS_MKDIR: usize = 34;
const SYS_RMDIR: usize = 35;
const SYS_UNLINK: usize = 36;
const SYS_FSTAT: usize = 80;
const SYS_GETCWD: usize = 17;
const SYS_CHDIR: usize = 49;
const SYS_SIGNAL: usize = 134;
const SYS_KILL: usize = 129;

pub fn syscall(trap_ctx: &mut TrapContext) {
    let id = trap_ctx.x(17);
    let a = [
        trap_ctx.x(10), trap_ctx.x(11), trap_ctx.x(12),
        trap_ctx.x(13), trap_ctx.x(14), trap_ctx.x(15),
    ];

    let ret = match id {
        SYS_READ => fs::read(a[0], a[1] as *mut u8, a[2]),
        SYS_WRITE => fs::write(a[0], a[1] as *const u8, a[2]),
        SYS_OPEN => fs::open(a[0] as *const u8, a[1]),
        SYS_CLOSE => fs::close(a[0]),
        SYS_PIPE => fs::pipe(a[0] as *mut u32),
        SYS_DUP => fs::dup(a[0]),
        SYS_LSEEK => fs::lseek(a[0], a[1] as i64, a[2]),
        SYS_GETPID => task::current_pid() as isize,
        SYS_FORK => task::fork(),
        SYS_EXEC => task::exec(a[0] as *const u8),
        SYS_EXIT => { task::exit(a[0] as i32); },
        SYS_WAITPID => task::waitpid(a[0] as i32, a[1] as *mut i32, a[2]),
        SYS_SBRK => task::sbrk(a[0] as i32),
        SYS_SLEEP => { task::sleep(a[0]); 0 },
        SYS_YIELD => { task::yield_curr(); 0 },
        SYS_GETTIME => crate::arch::riscv::get_time() as isize,
        SYS_MMAP => crate::mm::mmap(a[0], a[1], a[2], a[3], a[4], a[5]),
        SYS_MUNMAP => crate::mm::munmap(a[0], a[1]),
        SYS_THREAD_CREATE => task::thread_create(a[0], a[1]),
        SYS_UNAME => sys_uname(a[0] as *mut u8),
        SYS_MKDIR => fs::mkdir(a[0] as *const u8, a[1]),
        SYS_RMDIR => fs::rmdir(a[0] as *const u8),
        SYS_UNLINK => fs::unlink(a[0] as *const u8),
        SYS_FSTAT => fs::fstat(a[0], a[1] as *mut u8),
        SYS_GETCWD => fs::getcwd(a[0] as *mut u8, a[1]),
        SYS_CHDIR => fs::chdir(a[0] as *const u8),
        SYS_SIGNAL => task::signal(a[0], a[1]),
        SYS_KILL => task::kill(a[0], a[1]),
        _ => {
            error!("unknown syscall: {}", id);
            -(38isize) // ENOSYS
        }
    };
    *trap_ctx.x_mut(10) = ret as usize;
}

fn sys_uname(buf: *mut u8) -> isize {
    let info = b"riscv64-kernel\0";
    if !buf.is_null() {
        unsafe { for (i, &b) in info.iter().enumerate() { *buf.add(i) = b; } }
    }
    0
}
