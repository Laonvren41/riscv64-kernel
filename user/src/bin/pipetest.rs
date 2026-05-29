#![no_std]
#![no_main]

use user_lib::*;

// 测试管道
#[no_mangle]
fn main() -> i32 {
    println("testing pipe...");

    let mut fds: [u32; 2] = [0; 2];
    if pipe(&mut fds) < 0 {
        println("pipe failed!"); return -1;
    }

    let rfd = fds[0] as usize;
    let wfd = fds[1] as usize;

    let pid = fork();
    if pid == 0 {
        // 子进程读
        close(wfd);
        let mut buf: [u8; 64] = [0; 64];
        let n = read(rfd, &mut buf);
        if n > 0 {
            print("  child got: ");
            write(1, &buf[..n as usize]);
            println("");
        }
        close(rfd);
        exit(0);
    } else if pid > 0 {
        // 父进程写
        close(rfd);
        let msg = b"hello from parent!";
        write(wfd, msg);
        close(wfd);
        let mut s: i32 = 0;
        waitpid(pid as i32, &mut s);
        println("pipe test done");
    }
    0
}
