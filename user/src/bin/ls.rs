#![no_std]
#![no_main]

use user_lib::*;

/// Simple ls - list directory contents
#[no_mangle]
fn main() -> i32 {
    println("Directory listing:");

    // Try to open and read standard directories
    let dirs = ["/", "/bin", "/dev", "/tmp", "/home"];
    for dir in dirs.iter() {
        print("  ");
        print(dir);
        println(":");

        // In a real implementation, we'd use getdents() or similar
        // For now, try to stat common files
        let files = ["/bin/sh", "/bin/hello", "/bin/ls", "/bin/cat",
                     "/dev/stdin", "/dev/stdout", "/dev/stderr",
                     "/tmp/test"];
        for file in files.iter() {
            if file.starts_with(dir) || *dir == "/" {
                let fd = open(file, 0);
                if fd >= 0 {
                    print("    ");
                    println(file);
                    close(fd as usize);
                }
            }
        }
    }

    println("ls: Done");
    0
}
