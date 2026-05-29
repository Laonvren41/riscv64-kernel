#![no_std]
#![no_main]

use user_lib::*;

// 简单的shell
#[no_mangle]
fn main() -> i32 {
    println("=== riscv64-kernel Shell ===");

    let mut buf: [u8; 256] = [0; 256];
    let mut cur = 0;

    loop {
        print("$ ");

        // 读一行
        cur = 0;
        loop {
            let mut c: [u8; 1] = [0; 1];
            if read(0, &mut c) <= 0 { yield_(); continue; }
            let ch = c[0];
            if ch == b'\n' || ch == b'\r' {
                print("\n"); buf[cur] = 0; break;
            } else if ch == 8 || ch == 127 {
                if cur > 0 { cur -= 1; print("\x08 \x08"); }
            } else if cur < 255 {
                buf[cur] = ch; cur += 1; write(1, &[ch]);
            }
        }

        if cur == 0 { continue; }
        let cmd = core::str::from_utf8(&buf[..cur]).unwrap_or("").trim();

        match cmd {
            "help" => {
                println("commands: hello, forktest, pipetest, exit");
            }
            "hello" => run("/bin/hello"),
            "forktest" => run("/bin/forktest"),
            "pipetest" => run("/bin/pipetest"),
            "exit" => { println("bye!"); exit(0); }
            "" => {}
            _ => { print("unknown: "); println(cmd); }
        }
    }
}

fn run(path: &str) {
    let pid = fork();
    if pid == 0 {
        exec(path);
        print("exec failed: "); println(path);
        exit(0);
    } else if pid > 0 {
        let mut s: i32 = 0;
        waitpid(pid as i32, &mut s);
    }
}
