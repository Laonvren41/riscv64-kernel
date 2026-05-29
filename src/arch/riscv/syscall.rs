//! System call dispatch layer
//!
//! Dispatches system calls from user mode to the appropriate kernel handler.
//! Maps syscall numbers to kernel functions.

use crate::arch::riscv::context::TrapContext;
use crate::fs;
use crate::task;

/// System call numbers
pub const SYS_READ: usize = 63;
pub const SYS_WRITE: usize = 64;
pub const SYS_OPEN: usize = 56;
pub const SYS_CLOSE: usize = 57;
pub const SYS_PIPE: usize = 59;
pub const SYS_DUP: usize = 23;
pub const SYS_LSEEK: usize = 62;
pub const SYS_GETPID: usize = 172;
pub const SYS_FORK: usize = 220;
pub const SYS_EXEC: usize = 221;
pub const SYS_EXIT: usize = 93;
pub const SYS_WAITPID: usize = 260;
pub const SYS_SBRK: usize = 214;
pub const SYS_SLEEP: usize = 101;
pub const SYS_YIELD: usize = 124;
pub const SYS_GETTIME: usize = 169;
pub const SYS_MMAP: usize = 222;
pub const SYS_MUNMAP: usize = 215;
pub const SYS_SPAWN: usize = 400;
pub const SYS_THREAD_CREATE: usize = 1000;
pub const SYS_GETTIMEOFDAY: usize = 169;
pub const SYS_TIMES: usize = 153;
pub const SYS_UNAME: usize = 160;
pub const SYS_MKDIR: usize = 34;
pub const SYS_RMDIR: usize = 35;
pub const SYS_UNLINK: usize = 36;
pub const SYS_LINK: usize = 37;
pub const SYS_FSTAT: usize = 80;
pub const SYS_GETCWD: usize = 17;
pub const SYS_CHDIR: usize = 49;
pub const SYS_IOCTL: usize = 29;
pub const SYS_SIGNAL: usize = 134;
pub const SYS_KILL: usize = 129;

/// Dispatch a system call
///
/// System call convention (RISC-V):
/// - a7 (x17): syscall number
/// - a0 (x10): argument 0 / return value
/// - a1 (x11): argument 1
/// - a2 (x12): argument 2
/// - a3 (x13): argument 3
/// - a4 (x14): argument 4
/// - a5 (x15): argument 5
pub fn syscall(trap_ctx: &mut TrapContext) {
    let syscall_id = trap_ctx.x(17); // a7
    let args = [
        trap_ctx.x(10), // a0
        trap_ctx.x(11), // a1
        trap_ctx.x(12), // a2
        trap_ctx.x(13), // a3
        trap_ctx.x(14), // a4
        trap_ctx.x(15), // a5
    ];

    trace!("[syscall] #{} args={:?}", syscall_id, args);

    let result = match syscall_id {
        SYS_READ => sys_read(args[0], args[1] as *mut u8, args[2]),
        SYS_WRITE => sys_write(args[0], args[1] as *const u8, args[2]),
        SYS_OPEN => sys_open(args[0] as *const u8, args[1]),
        SYS_CLOSE => sys_close(args[0]),
        SYS_PIPE => sys_pipe(args[0] as *mut u32),
        SYS_DUP => sys_dup(args[0]),
        SYS_LSEEK => sys_lseek(args[0], args[1] as i64, args[2]),
        SYS_GETPID => sys_getpid(),
        SYS_FORK => sys_fork(),
        SYS_EXEC => sys_exec(args[0] as *const u8),
        SYS_EXIT => sys_exit(args[0] as i32),
        SYS_WAITPID => sys_waitpid(args[0] as i32, args[1] as *mut i32, args[2]),
        SYS_SBRK => sys_sbrk(args[0] as i32),
        SYS_SLEEP => sys_sleep(args[0]),
        SYS_YIELD => sys_yield(),
        SYS_GETTIME => sys_gettime(),
        SYS_MMAP => sys_mmap(args[0], args[1], args[2], args[3], args[4], args[5]),
        SYS_MUNMAP => sys_munmap(args[0], args[1]),
        SYS_THREAD_CREATE => sys_thread_create(args[0], args[1]),
        SYS_GETTIMEOFDAY => sys_gettimeofday(args[0] as *mut u64, args[1] as *mut u64),
        SYS_TIMES => sys_times(args[0] as *mut u64),
        SYS_UNAME => sys_uname(args[0] as *mut u8),
        SYS_MKDIR => sys_mkdir(args[0] as *const u8, args[1]),
        SYS_RMDIR => sys_rmdir(args[0] as *const u8),
        SYS_UNLINK => sys_unlink(args[0] as *const u8),
        SYS_LINK => sys_link(args[0] as *const u8, args[1] as *const u8),
        SYS_FSTAT => sys_fstat(args[0], args[1] as *mut u8),
        SYS_GETCWD => sys_getcwd(args[0] as *mut u8, args[1]),
        SYS_CHDIR => sys_chdir(args[0] as *const u8),
        SYS_SIGNAL => sys_signal(args[0], args[1]),
        SYS_KILL => sys_kill(args[0], args[1]),
        _ => {
            error!("[syscall] Unknown syscall #{}", syscall_id);
            -(isize::try_from(38).unwrap()) // ENOSYS
        }
    };

    // Set return value in a0
    *trap_ctx.x_mut(10) = result as usize;
}

// ─── Process management system calls ───

fn sys_fork() -> isize {
    task::fork()
}

fn sys_exec(path: *const u8) -> isize {
    task::exec(path)
}

fn sys_exit(exit_code: i32) -> ! {
    task::exit(exit_code);
}

fn sys_waitpid(pid: i32, status: *mut i32, options: usize) -> isize {
    task::waitpid(pid, status, options)
}

fn sys_getpid() -> isize {
    task::current_pid() as isize
}

fn sys_yield() -> isize {
    task::yield_curr();
    0
}

fn sys_sbrk(increment: i32) -> isize {
    task::sbrk(increment)
}

fn sys_thread_create(entry: usize, arg: usize) -> isize {
    task::thread_create(entry, arg)
}

// ─── File system system calls ───

fn sys_read(fd: usize, buf: *mut u8, count: usize) -> isize {
    fs::read(fd, buf, count)
}

fn sys_write(fd: usize, buf: *const u8, count: usize) -> isize {
    fs::write(fd, buf, count)
}

fn sys_open(path: *const u8, flags: usize) -> isize {
    fs::open(path, flags)
}

fn sys_close(fd: usize) -> isize {
    fs::close(fd)
}

fn sys_pipe(pipe_fd: *mut u32) -> isize {
    fs::pipe(pipe_fd)
}

fn sys_dup(fd: usize) -> isize {
    fs::dup(fd)
}

fn sys_lseek(fd: usize, offset: i64, whence: usize) -> isize {
    fs::lseek(fd, offset, whence)
}

fn sys_mkdir(path: *const u8, mode: usize) -> isize {
    fs::mkdir(path, mode)
}

fn sys_rmdir(path: *const u8) -> isize {
    fs::rmdir(path)
}

fn sys_unlink(path: *const u8) -> isize {
    fs::unlink(path)
}

fn sys_link(old_path: *const u8, new_path: *const u8) -> isize {
    fs::link(old_path, new_path)
}

fn sys_fstat(fd: usize, stat: *mut u8) -> isize {
    fs::fstat(fd, stat)
}

fn sys_getcwd(buf: *mut u8, size: usize) -> isize {
    fs::getcwd(buf, size)
}

fn sys_chdir(path: *const u8) -> isize {
    fs::chdir(path)
}

// ─── Memory management system calls ───

fn sys_mmap(start: usize, len: usize, prot: usize, flags: usize, fd: usize, offset: usize) -> isize {
    crate::mm::mmap(start, len, prot, flags, fd, offset)
}

fn sys_munmap(start: usize, len: usize) -> isize {
    crate::mm::munmap(start, len)
}

// ─── Time and system information system calls ───

fn sys_gettime() -> isize {
    crate::arch::riscv::get_time() as isize
}

fn sys_sleep(ms: usize) -> isize {
    task::sleep(ms);
    0
}

fn sys_gettimeofday(sec: *mut u64, usec: *mut u64) -> isize {
    let time = crate::arch::riscv::get_time();
    let ticks_per_sec = 10_000_000u64;
    if !sec.is_null() {
        unsafe { *sec = time / ticks_per_sec; }
    }
    if !usec.is_null() {
        unsafe { *usec = (time % ticks_per_sec) * 100 / 1000; }
    }
    0
}

fn sys_times(buf: *mut u64) -> isize {
    if !buf.is_null() {
        let time = crate::arch::riscv::get_time();
        unsafe {
            *buf = time; // user time
        }
    }
    0
}

fn sys_uname(buf: *mut u8) -> isize {
    let info = b"riscv64-kernel 1.0.0\0";
    if !buf.is_null() {
        unsafe {
            let ptr = buf;
            for (i, &byte) in info.iter().enumerate() {
                *ptr.add(i) = byte;
            }
        }
    }
    0
}

// ─── Signal system calls ───

fn sys_signal(signum: usize, handler: usize) -> isize {
    task::signal(signum, handler)
}

fn sys_kill(pid: usize, signum: usize) -> isize {
    task::kill(pid, signum)
}
