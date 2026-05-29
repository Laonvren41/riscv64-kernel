// 进程和任务管理

pub mod process;
pub mod scheduler;
pub mod signal;
pub mod switch;

use crate::arch::riscv::context::TaskContext;
use crate::config;
use crate::fs;
use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;
use lazy_static::lazy_static;
use process::Process;
use scheduler::Scheduler;
use spin::Mutex;

pub type Pid = usize;
pub type Fd = usize;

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

    fn add_process(&mut self, process: Process) -> Pid {
        let pid = self.alloc_pid();
        let mut proc = process;
        proc.pid = pid;
        self.processes.insert(pid, Arc::new(Mutex::new(proc)));
        self.scheduler.enqueue(pid);
        pid
    }

    fn get_process(&self, pid: Pid) -> Option<Arc<Mutex<Process>>> {
        self.processes.get(&pid).cloned()
    }

    fn current_process(&mut self) -> Option<Arc<Mutex<Process>>> {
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
    info!("starting first task");
    let init_proc = Process::new_kernel_thread(init_task_entry, "init".to_string());
    let pid = PROCESS_MANAGER.lock().add_process(init_proc);
    switch::switch_to(pid);
    unreachable!()
}

// init进程, 启动shell
fn init_task_entry() {
    info!("init started");
    loop {
        let pid = fork();
        if pid == 0 {
            // 子进程执行shell
            let path = b"/bin/sh\0";
            exec(path.as_ptr());
            panic!("exec sh failed!");
        }
        // 父进程等待
        let mut s: i32 = 0;
        waitpid(pid as i32, &mut s as *mut i32, 0);
    }
}

// ---- 公开接口 ----

pub fn fork() -> isize {
    let pm = PROCESS_MANAGER.lock();
    let cur = match pm.current_process() {
        Some(p) => p,
        None => return -1,
    };
    let cur = cur.lock();
    let child = match cur.fork() {
        Some(c) => c,
        None => return -1,
    };
    drop(cur);
    let child_pid = PROCESS_MANAGER.lock().add_process(child);
    // fork返回: 子进程返回0, 父进程返回子进程pid
    if PROCESS_MANAGER.lock().current_pid == child_pid { 0 } else { child_pid as isize }
}

pub fn exec(path: *const u8) -> isize {
    let s = match read_user_str(path) { Some(s) => s, None => return -1 };
    info!("exec: {}", s);
    let pm = PROCESS_MANAGER.lock();
    let cur = match pm.current_process() { Some(p) => p, None => return -1 };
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

pub fn waitpid(pid: i32, status: *mut i32, options: usize) -> isize {
    let pm = PROCESS_MANAGER.lock();
    let cur_pid = pm.current_pid;
    if let Some(p) = pm.get_process(cur_pid) {
        p.lock().wait_child(pid, status, options)
    } else { -1 }
}

pub fn yield_curr() { schedule(); }

pub fn current_pid() -> Pid { PROCESS_MANAGER.lock().current_pid }

pub fn current_process() -> Option<Arc<Mutex<Process>>> {
    PROCESS_MANAGER.lock().current_process()
}

pub fn sleep(_ms: usize) { schedule(); }

pub fn sbrk(inc: i32) -> isize {
    let pm = PROCESS_MANAGER.lock();
    if let Some(p) = pm.current_process() { p.lock().sbrk(inc) } else { -1 }
}

pub fn thread_create(entry: usize, arg: usize) -> isize {
    let pm = PROCESS_MANAGER.lock();
    if let Some(p) = pm.current_process() { p.lock().create_thread(entry, arg) } else { -1 }
}

pub fn schedule() {
    let next = PROCESS_MANAGER.lock().scheduler.next_task();
    if let Some(pid) = next {
        switch::switch_to(pid);
    }
}

pub fn signal(signum: usize, handler: usize) -> isize {
    let pm = PROCESS_MANAGER.lock();
    if let Some(p) = pm.current_process() { p.lock().register_signal(signum, handler); 0 } else { -1 }
}

pub fn kill(pid: usize, signum: usize) -> isize {
    if let Some(p) = PROCESS_MANAGER.lock().get_process(pid) {
        p.lock().send_signal(signum); 0
    } else { -1 }
}

// 从用户空间读字符串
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
