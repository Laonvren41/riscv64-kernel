#![no_std]
#![no_main]

use user_lib::*;

#[no_mangle]
fn main() -> i32 {
    println("Hello, riscv64-kernel!");
    println("This is a user-space application running on a custom RISC-V OS kernel.");
    println("");
    println("Kernel features:");
    println("  - Sv39 virtual memory management");
    println("  - Preemptive round-robin scheduling");
    println("  - Process management (fork/exec/waitpid)");
    println("  - File system (ramfs)");
    println("  - IPC: pipes and signals");
    println("  - Synchronization primitives");
    println("  - 40+ system calls");

    let pid = getpid();
    print("Current PID: ");
    // Print PID as simple number
    let mut n = pid as usize;
    let mut buf: [u8; 10] = [0; 10];
    let mut i = 0;
    if n == 0 {
        buf[0] = b'0';
        i = 1;
    }
    while n > 0 && i < 10 {
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        i += 1;
    }
    // Reverse
    let mut j = 0;
    let mut k = i.saturating_sub(1);
    while j < k {
        let tmp = buf[j];
        buf[j] = buf[k];
        buf[k] = tmp;
        j += 1;
        k -= 1;
    }
    write(1, &buf[..i]);
    println("");

    0
}
