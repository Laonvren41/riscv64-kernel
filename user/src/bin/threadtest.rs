#![no_std]
#![no_main]

use user_lib::*;

/// Test for thread creation
#[no_mangle]
fn main() -> i32 {
    println("threadtest: Testing thread creation...");

    // In a real implementation, this would test thread_create()
    // For now, demonstrate the concept with fork
    println("  Creating threads via fork (simulated)...");

    let pid = fork();
    if pid == 0 {
        println("  Thread-like child 1: working...");
        for _ in 0..3 {
            yield_();
        }
        println("  Thread-like child 1: done");
        exit(0);
    }

    let pid2 = fork();
    if pid2 == 0 {
        println("  Thread-like child 2: working...");
        for _ in 0..2 {
            yield_();
        }
        println("  Thread-like child 2: done");
        exit(0);
    }

    // Wait for both
    let mut status: i32 = 0;
    waitpid(pid as i32, &mut status);
    waitpid(pid2 as i32, &mut status);

    println("threadtest: Complete!");

    0
}
