// 系统调用分发

use crate::arch::riscv::context::TrapContext;
use crate::fs;
use crate::task;

pub fn syscall(trap_ctx: &mut TrapContext) {
    let id = trap_ctx.x(17);
    let pid = crate::task::current_pid();
    trace!("syscall #{} from pid {}", id, pid);
    let a = [
        trap_ctx.x(10), trap_ctx.x(11), trap_ctx.x(12),
        trap_ctx.x(13), trap_ctx.x(14), trap_ctx.x(15),
    ];

    let ret = match id {
        63 => fs::read(a[0], a[1] as *mut u8, a[2]),           // read
        64 => fs::write(a[0], a[1] as *const u8, a[2]),         // write
        56 => fs::open(a[0] as *const u8, a[1]),                 // open
        57 => fs::close(a[0]),                                    // close
        59 => fs::pipe(a[0] as *mut u32),                         // pipe
        23 => fs::dup(a[0]),                                      // dup
        62 => fs::lseek(a[0], a[1] as i64, a[2]),               // lseek
        172 => task::current_pid() as isize,                      // getpid
        220 => task::fork(),                                      // fork
        221 => task::exec(a[0] as *const u8),                     // exec
        93 => { task::exit(a[0] as i32); },                       // exit
        260 => task::waitpid(a[0] as i32, a[1] as *mut i32, a[2]), // waitpid
        214 => task::sbrk(a[0] as i32),                           // sbrk
        101 => { task::sleep(a[0]); 0 },                          // sleep
        124 => { task::yield_curr(); 0 },                         // yield
        169 => crate::arch::riscv::get_time() as isize,           // gettime
        222 => crate::mm::mmap(a[0], a[1], a[2], a[3], a[4], a[5]), // mmap
        215 => crate::mm::munmap(a[0], a[1]),                     // munmap
        1000 => task::thread_create(a[0], a[1]),                  // thread_create
        160 => sys_uname(a[0] as *mut u8),                        // uname
        34 => fs::mkdir(a[0] as *const u8, a[1]),                // mkdir
        35 => fs::rmdir(a[0] as *const u8),                      // rmdir
        36 => fs::unlink(a[0] as *const u8),                     // unlink
        80 => fs::fstat(a[0], a[1] as *mut u8),                  // fstat
        17 => fs::getcwd(a[0] as *mut u8, a[1]),                 // getcwd
        49 => fs::chdir(a[0] as *const u8),                      // chdir
        134 => task::signal(a[0], a[1]),                          // signal
        129 => task::kill(a[0], a[1]),                            // kill
        _ => {
            error!("unknown syscall: {}", id);
            -(38isize)
        }
    };
    *trap_ctx.x_mut(10) = ret as usize;
}

fn sys_uname(buf: *mut u8) -> isize {
    let info = b"riscv64-kernel\0";
    if !buf.is_null() {
        unsafe { for (i, &b) in info.iter().enumerate() { *buf.add(i) = b; } }
    }
    0
}
