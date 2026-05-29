//! User-space standard library
//!
//! Provides system call wrappers and basic runtime support
//! for user-space applications running on riscv64-kernel.

#![no_std]
#![feature(linkage)]
#![feature(panic_info_message)]

use core::panic::PanicInfo;

// ─── System Call Interface ───

/// System call wrapper function
unsafe fn syscall(id: usize, args: [usize; 6]) -> isize {
    let mut ret: isize;
    core::arch::asm!(
        "ecall",
        inlateout("x10") args[0] => ret,
        in("x11") args[1],
        in("x12") args[2],
        in("x13") args[3],
        in("x14") args[4],
        in("x15") args[5],
        in("x17") id,
    );
    ret
}

// System call numbers
const SYS_READ: usize = 63;
const SYS_WRITE: usize = 64;
const SYS_OPEN: usize = 56;
const SYS_CLOSE: usize = 57;
const SYS_PIPE: usize = 59;
const SYS_DUP: usize = 23;
const SYS_FORK: usize = 220;
const SYS_EXEC: usize = 221;
const SYS_EXIT: usize = 93;
const SYS_WAITPID: usize = 260;
const SYS_SBRK: usize = 214;
const SYS_YIELD: usize = 124;
const SYS_GETPID: usize = 172;
const SYS_GETTIME: usize = 169;
const SYS_SLEEP: usize = 101;
const SYS_MMAP: usize = 222;
const SYS_MUNMAP: usize = 215;
const SYS_THREAD_CREATE: usize = 1000;
const SYS_KILL: usize = 129;
const SYS_SIGNAL: usize = 134;

// ─── Public API ───

pub fn read(fd: usize, buf: &mut [u8]) -> isize {
    unsafe { syscall(SYS_READ, [fd, buf.as_mut_ptr() as usize, buf.len(), 0, 0, 0]) }
}

pub fn write(fd: usize, buf: &[u8]) -> isize {
    unsafe { syscall(SYS_WRITE, [fd, buf.as_ptr() as usize, buf.len(), 0, 0, 0]) }
}

pub fn open(path: &str, flags: usize) -> isize {
    unsafe { syscall(SYS_OPEN, [path.as_ptr() as usize, flags, 0, 0, 0, 0]) }
}

pub fn close(fd: usize) -> isize {
    unsafe { syscall(SYS_CLOSE, [fd, 0, 0, 0, 0, 0]) }
}

pub fn pipe(pipe_fd: &mut [u32; 2]) -> isize {
    unsafe { syscall(SYS_PIPE, [pipe_fd.as_mut_ptr() as usize, 0, 0, 0, 0, 0]) }
}

pub fn dup(fd: usize) -> isize {
    unsafe { syscall(SYS_DUP, [fd, 0, 0, 0, 0, 0]) }
}

pub fn fork() -> isize {
    unsafe { syscall(SYS_FORK, [0, 0, 0, 0, 0, 0]) }
}

pub fn exec(path: &str) -> isize {
    unsafe {
        syscall(SYS_EXEC, [
            path.as_ptr() as usize,
            0, 0, 0, 0, 0,
        ])
    }
}

pub fn exit(exit_code: i32) -> ! {
    unsafe {
        syscall(SYS_EXIT, [exit_code as usize, 0, 0, 0, 0, 0]);
    }
    unreachable!()
}

pub fn waitpid(pid: i32, status: &mut i32) -> isize {
    unsafe {
        syscall(SYS_WAITPID, [
            pid as usize,
            status as *mut i32 as usize,
            0, 0, 0, 0,
        ])
    }
}

pub fn getpid() -> isize {
    unsafe { syscall(SYS_GETPID, [0, 0, 0, 0, 0, 0]) }
}

pub fn gettime() -> isize {
    unsafe { syscall(SYS_GETTIME, [0, 0, 0, 0, 0, 0]) }
}

pub fn yield_() -> isize {
    unsafe { syscall(SYS_YIELD, [0, 0, 0, 0, 0, 0]) }
}

pub fn sleep(ms: usize) -> isize {
    unsafe { syscall(SYS_SLEEP, [ms, 0, 0, 0, 0, 0]) }
}

pub fn sbrk(increment: i32) -> isize {
    unsafe { syscall(SYS_SBRK, [increment as usize, 0, 0, 0, 0, 0]) }
}

pub fn mmap(start: usize, len: usize, prot: usize, flags: usize, fd: usize, offset: usize) -> isize {
    unsafe {
        syscall(SYS_MMAP, [start, len, prot, flags, fd, offset])
    }
}

pub fn munmap(start: usize, len: usize) -> isize {
    unsafe { syscall(SYS_MUNMAP, [start, len, 0, 0, 0, 0]) }
}

pub fn thread_create(entry: usize, arg: usize) -> isize {
    unsafe { syscall(SYS_THREAD_CREATE, [entry, arg, 0, 0, 0, 0]) }
}

pub fn kill(pid: usize, signum: usize) -> isize {
    unsafe { syscall(SYS_KILL, [pid, signum, 0, 0, 0, 0]) }
}

pub fn signal(signum: usize, handler: usize) -> isize {
    unsafe { syscall(SYS_SIGNAL, [signum, handler, 0, 0, 0, 0]) }
}

// ─── Console helpers ───

pub fn print(s: &str) {
    write(1, s.as_bytes());
}

pub fn println(s: &str) {
    print(s);
    print("\n");
}

// ─── Entry point ───

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    // Call main and exit
    let exit_code = main();
    exit(exit_code);
}

#[linkage = "weak"]
#[no_mangle]
fn main() -> i32 {
    panic!("No main() function defined!");
}

// ─── Panic handler ───

#[panic_handler]
fn panic_handler(info: &PanicInfo) -> ! {
    if let Some(location) = info.location() {
        print("User panic at ");
        print(location.file());
        print(":");
        // Print line number
        let line = location.line();
        let mut buf = [0u8; 20];
        let mut i = 0;
        let mut n = line as usize;
        if n == 0 {
            buf[0] = b'0';
            i = 1;
        }
        while n > 0 && i < 20 {
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
            i += 1;
        }
        // Reverse
        let slice = &mut buf[..i];
        slice.reverse();
        write(2, slice);
        print("\n");
    }
    exit(-1);
}

// ─── Allocator support (optional) ───

/// Global allocator for user programs
/// (Not fully implemented - use static allocation for simplicity)
pub struct DummyAllocator;

unsafe impl core::alloc::GlobalAlloc for DummyAllocator {
    unsafe fn alloc(&self, _layout: core::alloc::Layout) -> *mut u8 {
        // Use sbrk for heap allocation
        let ptr = sbrk(_layout.size() as i32);
        if ptr < 0 {
            core::ptr::null_mut()
        } else {
            ptr as *mut u8
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: core::alloc::Layout) {
        // memory is not freed in simple user programs
    }
}

#[global_allocator]
static ALLOCATOR: DummyAllocator = DummyAllocator;

#[alloc_error_handler]
fn handle_alloc_error(_layout: core::alloc::Layout) -> ! {
    print("User allocation error!\n");
    exit(-1);
}
