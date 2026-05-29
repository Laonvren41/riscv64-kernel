#![no_std]
#![no_main]

use user_lib::*;

/// Test for pipe() IPC
#[no_mangle]
fn main() -> i32 {
    println("pipetest: Testing pipe IPC...");

    let mut pipe_fds: [u32; 2] = [0; 2];
    let ret = pipe(&mut pipe_fds);
    if ret < 0 {
        println("pipetest: pipe() failed!");
        return -1;
    }

    let read_fd = pipe_fds[0] as usize;
    let write_fd = pipe_fds[1] as usize;

    let pid = fork();
    if pid == 0 {
        // Child: reader
        close(write_fd);

        let mut buf: [u8; 64] = [0; 64];
        let n = read(read_fd, &mut buf);
        if n > 0 {
            print("  Child received: ");
            write(1, &buf[..n as usize]);
            println("");
        }
        close(read_fd);
        println("  Child exiting");
        exit(0);
    } else if pid > 0 {
        // Parent: writer
        close(read_fd);

        let msg = b"Hello from parent!";
        let n = write(write_fd, msg);
        print("  Parent wrote ");
        print_num(n as usize);
        println(" bytes");

        close(write_fd);

        // Wait for child
        let mut status: i32 = 0;
        waitpid(pid as i32, &mut status);
        println("  Child finished");
    }

    println("pipetest: Complete!");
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
