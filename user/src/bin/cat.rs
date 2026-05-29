#![no_std]
#![no_main]

use user_lib::*;

/// Simple cat - print file contents
#[no_mangle]
fn main() -> i32 {
    println("cat: Reading files...");

    // Try to read some files
    let files = ["/bin/sh", "/bin/hello", "/tmp/test"];

    for file in files.iter() {
        print("--- ");
        print(file);
        println(" ---");

        let fd = open(file, 0);
        if fd >= 0 {
            let fd = fd as usize;
            let mut buf: [u8; 256] = [0; 256];
            let n = read(fd, &mut buf);
            if n > 0 {
                write(1, &buf[..n as usize]);
                println("");
            }
            close(fd);
        } else {
            print("  Cannot open: ");
            println(file);
        }
    }

    0
}
