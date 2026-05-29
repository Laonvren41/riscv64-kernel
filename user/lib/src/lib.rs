#![no_std]
#![feature(linkage)]
#![feature(panic_info_message)]

use core::panic::PanicInfo;

// 系统调用封装
unsafe fn syscall(id: usize, args: [usize; 6]) -> isize {
    let mut ret: isize;
    core::arch::asm!(
        "ecall",
        inlateout("x10") args[0] => ret,
        in("x11") args[1], in("x12") args[2],
        in("x13") args[3], in("x14") args[4],
        in("x15") args[5], in("x17") id,
    );
    ret
}

// ---- 系统调用 ----
pub fn read(fd: usize, buf: &mut [u8]) -> isize {
    unsafe { syscall(63, [fd, buf.as_mut_ptr() as usize, buf.len(), 0, 0, 0]) }
}
pub fn write(fd: usize, buf: &[u8]) -> isize {
    unsafe { syscall(64, [fd, buf.as_ptr() as usize, buf.len(), 0, 0, 0]) }
}
pub fn open(path: &str, flags: usize) -> isize {
    unsafe { syscall(56, [path.as_ptr() as usize, flags, 0, 0, 0, 0]) }
}
pub fn close(fd: usize) -> isize {
    unsafe { syscall(57, [fd, 0, 0, 0, 0, 0]) }
}
pub fn pipe(pipe_fd: &mut [u32; 2]) -> isize {
    unsafe { syscall(59, [pipe_fd.as_mut_ptr() as usize, 0, 0, 0, 0, 0]) }
}
pub fn fork() -> isize {
    unsafe { syscall(220, [0, 0, 0, 0, 0, 0]) }
}
pub fn exec(path: &str) -> isize {
    unsafe { syscall(221, [path.as_ptr() as usize, 0, 0, 0, 0, 0]) }
}
pub fn exit(code: i32) -> ! {
    unsafe { syscall(93, [code as usize, 0, 0, 0, 0, 0]); }
    unreachable!()
}
pub fn waitpid(pid: i32, status: &mut i32) -> isize {
    unsafe { syscall(260, [pid as usize, status as *mut i32 as usize, 0, 0, 0, 0]) }
}
pub fn getpid() -> isize {
    unsafe { syscall(172, [0, 0, 0, 0, 0, 0]) }
}
pub fn yield_() -> isize {
    unsafe { syscall(124, [0, 0, 0, 0, 0, 0]) }
}
pub fn sleep(ms: usize) -> isize {
    unsafe { syscall(101, [ms, 0, 0, 0, 0, 0]) }
}

// 辅助函数
pub fn print(s: &str) { write(1, s.as_bytes()); }
pub fn println(s: &str) { print(s); print("\n"); }

// 入口
#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    exit(main());
}

#[linkage = "weak"]
#[no_mangle]
fn main() -> i32 { panic!("no main"); }

// panic处理
#[panic_handler]
fn panic_handler(info: &PanicInfo) -> ! {
    print("panic: ");
    if let Some(loc) = info.location() {
        print(loc.file());
        print(":");
        // 简单打印行号
        let line = loc.line();
        let mut buf = [0u8; 10]; let mut i = 0; let mut n = line as usize;
        if n == 0 { buf[0] = b'0'; i = 1; }
        while n > 0 && i < 10 { buf[i] = b'0' + (n % 10) as u8; n /= 10; i += 1; }
        for j in 0..i/2 { buf.swap(j, i-1-j); }
        write(2, &buf[..i]);
    }
    print("\n");
    exit(-1);
}

// 简单的全局分配器
pub struct SimpleAlloc;
unsafe impl core::alloc::GlobalAlloc for SimpleAlloc {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        let sz = layout.size().max(layout.align());
        let ptr = syscall(214, [sz, 0, 0, 0, 0, 0]); // sbrk
        if ptr < 0 { core::ptr::null_mut() } else { ptr as *mut u8 }
    }
    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: core::alloc::Layout) {}
}

#[global_allocator]
static ALLOCATOR: SimpleAlloc = SimpleAlloc;
