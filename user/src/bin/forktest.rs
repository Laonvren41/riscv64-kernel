#![no_std]
#![no_main]

use user_lib::*;

/// Test for fork() system call
#[no_mangle]
fn main() -> i32 {
    println("forktest: Testing fork()...");

    for i in 0..5 {
        let pid = fork();
        if pid == 0 {
            // Child process
            print("  Child process ");
            print_num(i);
            print(", pid=");
            print_num(getpid() as usize);
            println("");
            exit(0);
        } else if pid > 0 {
            // Parent process
            print("  Parent forked child with pid=");
            print_num(pid as usize);
            println("");

            // Wait for child
            let mut status: i32 = 0;
            waitpid(pid as i32, &mut status);
            print("  Child ");
            print_num(i);
            print(" exited with status ");
            print_num(status as usize);
            println("");
        } else {
            println("  fork failed!");
            return -1;
        }
    }

    println("forktest: All tests passed!");

    // Test nested fork
    println("");
    println("forktest: Testing nested fork...");
    let pid = fork();
    if pid == 0 {
        // First child
        println("  First child, forking again...");
        let pid2 = fork();
        if pid2 == 0 {
            println("  Grandchild process");
            exit(0);
        } else {
            let mut status: i32 = 0;
            waitpid(pid2 as i32, &mut status);
            println("  First child done");
            exit(0);
        }
    } else {
        let mut status: i32 = 0;
        waitpid(pid as i32, &mut status);
        println("  Parent: nested fork test done");
    }

    println("forktest: Complete!");

    0
}

fn print_num(n: usize) {
    let mut buf: [u8; 10] = [0; 10];
    let mut i = 0;
    let mut n = n;
    if n == 0 { buf[0] = b'0'; i = 1; }
    while n > 0 && i < 10 {
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        i += 1;
    }
    let mut j = 0;
    let mut k = i.saturating_sub(1);
    while j < k {
        buf.swap(j, k);
        j += 1;
        k -= 1;
    }
    write(1, &buf[..i]);
}
