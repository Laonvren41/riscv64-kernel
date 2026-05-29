#![no_std]
#![no_main]

use user_lib::*;

#[no_mangle]
fn main() -> i32 {
    println("Hello from riscv64-kernel!");
    print("PID: ");
    // 打印PID
    let pid = getpid();
    let mut n = pid as usize;
    let mut buf = [0u8; 10]; let mut i = 0;
    if n == 0 { buf[0] = b'0'; i = 1; }
    while n > 0 && i < 10 { buf[i] = b'0' + (n % 10) as u8; n /= 10; i += 1; }
    for j in 0..i/2 { buf.swap(j, i-1-j); }
    write(1, &buf[..i]);
    println("");
    0
}
