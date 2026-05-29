#![no_std]
#![no_main]

use user_lib::*;

/// Init process - the first user-space process
/// Responsible for spawning the shell and reaping orphans
#[no_mangle]
fn main() -> i32 {
    println("initproc: Starting user space...");

    loop {
        let pid = fork();
        if pid == 0 {
            // Child: execute shell
            exec("/bin/sh");
            println("initproc: exec /bin/sh failed!");
            exit(-1);
        } else if pid > 0 {
            // Parent: wait for child
            let mut status: i32 = 0;
            loop {
                let result = waitpid(pid as i32, &mut status);
                if result > 0 {
                    println("initproc: Shell exited, restarting...");
                    break;
                }
                yield_();
            }
        } else {
            println("initproc: fork failed!");
            sleep(1000);
        }
    }
}
