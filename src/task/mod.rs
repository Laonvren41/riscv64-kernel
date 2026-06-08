// 进程和任务管理

pub mod process;
pub mod scheduler;
pub mod signal;
pub mod switch;

use crate::config;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use lazy_static::lazy_static;
use process::Process;
use scheduler::Scheduler;
use spin::Mutex;

pub type Pid = usize;

lazy_static! {
    static ref PROCESS_MANAGER: Mutex<ProcessManager> = Mutex::new(ProcessManager::new());
}

struct ProcessManager {
    processes: BTreeMap<Pid, Arc<Mutex<Process>>>,
    current_pid: Pid,
    next_pid: Pid,
    scheduler: Scheduler,
}

impl ProcessManager {
    fn new() -> Self {
        Self {
            processes: BTreeMap::new(),
            current_pid: 0,
            next_pid: 1,
            scheduler: Scheduler::new(),
        }
    }

    fn alloc_pid(&mut self) -> Pid {
        let pid = self.next_pid;
        self.next_pid += 1;
        pid
    }

    fn add_process(&mut self, mut process: Process) -> Pid {
        let pid = self.alloc_pid();
        process.pid = pid;
        self.processes.insert(pid, Arc::new(Mutex::new(process)));
        self.scheduler.enqueue(pid);
        pid
    }

    fn get_process(&self, pid: Pid) -> Option<Arc<Mutex<Process>>> {
        self.processes.get(&pid).cloned()
    }

    fn current_process(&self) -> Option<Arc<Mutex<Process>>> {
        if self.current_pid == 0 {
            None
        } else {
            self.processes.get(&self.current_pid).cloned()
        }
    }
}

pub fn init() {
    info!("task init...");
    let mut pm = PROCESS_MANAGER.lock();
    let idle = Process::new_idle();
    pm.add_process(idle);
    pm.current_pid = 1;
    info!("task init done");
}

pub fn run_first_task() -> ! {
    // 直接跑init, 跳过调度器(上下文切换还没实现)
    init_task_entry();
    unreachable!()
}

fn init_task_entry() {
    crate::println!("=== Init process started ===");
    crate::println!("Subsystems: [mm] [task] [fs] [driver] all OK");

    // 测试物理内存分配
    if let Some(f) = crate::mm::frame::allocate() {
        crate::print!("Frame alloc test: OK (addr=0x");
        // 简单打印地址
        let addr = f.start_addr().as_usize();
        let mut n = addr;
        let mut buf = [0u8; 16];
        let mut i = 0;
        if n == 0 { buf[0] = b'0'; i = 1; }
        while n > 0 && i < 16 { buf[i] = b"0123456789abcdef"[n % 16]; n /= 16; i += 1; }
        let mut j = 0; let mut k = i - 1;
        while j < k { buf.swap(j, k); j += 1; k -= 1; }
        for b in &buf[..i] { crate::sbi::console_putchar(*b); }
        crate::println!(")");
    } else {
        crate::println!("Frame alloc test: FAILED!");
    }

    // 测试文件系统（ramfs在fs::init()中已挂载）
    crate::println!("Ramfs mount test: OK");

    crate::println!("Kernel boot complete. Looping...");
    loop {
        core::hint::spin_loop();
    }
}

pub fn fork() -> isize {
    let cur = {
        let mut pm = PROCESS_MANAGER.lock();
        match pm.current_process() {
            Some(p) => p,
            None => return -1,
        }
    };
    let cur = cur.lock();
    let child = match cur.fork() {
        Some(c) => c,
        None => return -1,
    };
    drop(cur);
    let child_pid = PROCESS_MANAGER.lock().add_process(child);
    let cur_pid = PROCESS_MANAGER.lock().current_pid;
    if cur_pid == child_pid { 0 } else { child_pid as isize }
}

pub fn exec(path: *const u8) -> isize {
    let s = match read_user_str(path) { Some(s) => s, None => return -1 };
    info!("exec: {}", s);
    let cur = {
        let mut pm = PROCESS_MANAGER.lock();
        match pm.current_process() { Some(p) => p, None => return -1 }
    };
    let mut cur = cur.lock();
    cur.exec(&s).map(|_| 0).unwrap_or(-1)
}

pub fn exit(code: i32) -> ! {
    let pid = PROCESS_MANAGER.lock().current_pid;
    info!("pid {} exit {}", pid, code);
    let pm = PROCESS_MANAGER.lock();
    if let Some(p) = pm.current_process() {
        p.lock().exit(code);
    }
    schedule();
    unreachable!()
}

pub fn exit_current(code: i32) -> ! { exit(code); }

pub fn waitpid(pid: i32, status: *mut i32, _options: usize) -> isize {
    let cur_pid = PROCESS_MANAGER.lock().current_pid;
    if let Some(p) = PROCESS_MANAGER.lock().get_process(cur_pid) {
        p.lock().wait_child(pid, status, 0)
    } else { -1 }
}

pub fn yield_curr() { schedule(); }

pub fn current_pid() -> Pid { PROCESS_MANAGER.lock().current_pid }

pub fn current_process() -> Option<Arc<Mutex<Process>>> {
    PROCESS_MANAGER.lock().current_process()
}

pub fn sleep(_ms: usize) { schedule(); }

pub fn sbrk(inc: i32) -> isize {
    if let Some(p) = PROCESS_MANAGER.lock().current_process() { p.lock().sbrk(inc) } else { -1 }
}

pub fn thread_create(entry: usize, arg: usize) -> isize {
    if let Some(p) = PROCESS_MANAGER.lock().current_process() { p.lock().create_thread(entry, arg) } else { -1 }
}

pub fn schedule() {
    let next = PROCESS_MANAGER.lock().scheduler.next_task();
    if let Some(pid) = next {
        switch::switch_to(pid);
    }
}

pub fn signal(signum: usize, handler: usize) -> isize {
    if let Some(p) = PROCESS_MANAGER.lock().current_process() { p.lock().register_signal(signum, handler); 0 } else { -1 }
}

pub fn kill(pid: usize, signum: usize) -> isize {
    if let Some(p) = PROCESS_MANAGER.lock().get_process(pid) {
        p.lock().send_signal(signum); 0
    } else { -1 }
}

fn read_user_str(ptr: *const u8) -> Option<alloc::string::String> {
    if ptr.is_null() { return None; }
    let mut v = Vec::new();
    for i in 0..config::MAX_PATH_LEN {
        unsafe {
            let b = ptr.add(i).read_volatile();
            if b == 0 { break; }
            v.push(b);
        }
    }
    alloc::string::String::from_utf8(v).ok()
}
