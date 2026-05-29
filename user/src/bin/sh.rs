#![no_std]
#![no_main]

use user_lib::*;

/// Simple interactive shell
#[no_mangle]
fn main() -> i32 {
    println("====================================");
    println("  riscv64-kernel Shell v1.0");
    println("  Type 'help' for commands");
    println("====================================");

    let mut cmd_buf: [u8; 256] = [0; 256];
    let mut cursor = 0;

    loop {
        print("> ");

        // Read a line
        cursor = 0;
        loop {
            let mut ch_buf: [u8; 1] = [0; 1];
            let n = read(0, &mut ch_buf);
            if n <= 0 {
                yield_();
                continue;
            }

            let ch = ch_buf[0];

            if ch == b'\n' || ch == b'\r' {
                print("\n");
                cmd_buf[cursor] = 0;
                break;
            } else if ch == 8 || ch == 127 {
                // Backspace
                if cursor > 0 {
                    cursor -= 1;
                    print("\x08 \x08"); // Erase character
                }
            } else if cursor < 255 {
                cmd_buf[cursor] = ch;
                cursor += 1;
                // Echo
                write(1, &[ch]);
            }
        }

        if cursor == 0 {
            continue;
        }

        // Parse command
        let cmd = core::str::from_utf8(&cmd_buf[..cursor]).unwrap_or("");

        match cmd.trim() {
            "help" => {
                println("Available commands:");
                println("  help     - Show this help");
                println("  hello    - Run hello world");
                println("  ls       - List files");
                println("  cat      - Print file contents");
                println("  forktest - Test fork() system call");
                println("  pipetest - Test pipe IPC");
                println("  ttest    - Test threads");
                println("  exit     - Exit shell");
            }
            "hello" => {
                run_program("hello");
            }
            "ls" => {
                run_program("ls");
            }
            "cat" => {
                run_program("cat");
            }
            "forktest" | "fork" => {
                run_program("forktest");
            }
            "pipetest" | "pipe" => {
                run_program("pipetest");
            }
            "ttest" | "thread" => {
                run_program("threadtest");
            }
            "exit" | "quit" => {
                println("Goodbye!");
                exit(0);
            }
            "" => {}
            _ => {
                print("Unknown command: ");
                println(cmd.trim());
                println("Type 'help' for available commands");
            }
        }
    }
}

/// Run a program by forking and exec'ing
fn run_program(name: &str) {
    let pid = fork();
    if pid == 0 {
        // Child
        let mut path: [u8; 64] = [0; 64];
        let mut i = 0;
        // Construct path: /bin/<name>
        for &b in b"/bin/" {
            if i < 63 { path[i] = b; i += 1; }
        }
        for &b in name.as_bytes() {
            if i < 63 { path[i] = b; i += 1; }
        }

        let path_str = core::str::from_utf8(&path[..i]).unwrap_or("/bin/hello");
        let ret = exec(path_str);
        if ret < 0 {
            print("exec failed for: ");
            println(path_str);
        }
        exit(0);
    } else if pid > 0 {
        let mut status: i32 = 0;
        waitpid(pid as i32, &mut status);
    }
}
