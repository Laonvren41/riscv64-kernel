#![no_std]
#![no_main]

use user_lib::*;

// 测试fork
#[no_mangle]
fn main() -> i32 {
    println("testing fork...");

    for i in 0..3 {
        let pid = fork();
        if pid == 0 {
            print("  child, pid=");
            print_num(getpid() as usize);
            println("");
            exit(0);
        } else if pid > 0 {
            print("  parent forked ");
            print_num(pid as usize);
            let mut s: i32 = 0;
            waitpid(pid as i32, &mut s);
            print(" child done, status=");
            print_num(s as usize);
            println("");
        } else {
            println("  fork failed!");
            return -1;
        }
    }
    println("fork test done");
    0
}

fn print_num(n: usize) {
    let mut buf = [0u8; 10]; let mut i = 0; let mut n = n;
    if n == 0 { buf[0] = b'0'; i = 1; }
    while n > 0 && i < 10 { buf[i] = b'0' + (n % 10) as u8; n /= 10; i += 1; }
    for j in 0..i/2 { buf.swap(j, i-1-j); }
    write(1, &buf[..i]);
}
