//! Process and task management subsystem
//!
//! Provides:
//! - Process abstraction (PID, memory space, file descriptors)
//! - Thread support (multiple threads per process)
//! - Preemptive round-robin scheduler
//! - Process lifecycle: fork, exec, exit, waitpid
//! - Inter-process communication: signals

pub mod process;
pub mod scheduler;
pub mod signal;
pub mod switch;

use crate::arch::riscv::context::TaskContext;
use crate::config;
use crate::fs;
use crate::mm;
use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;
use lazy_static::lazy_static;
use process::Process;
use scheduler::Scheduler;
use spin::Mutex;

/// Process ID type
pub type Pid = usize;

/// File descriptor type
pub type Fd = usize;

/// Signal number type
pub type Signal = i32;

/// Global process table and scheduler
lazy_static! {
    static ref PROCESS_MANAGER: Mutex<ProcessManager> = Mutex::new(ProcessManager::new());
}

/// The global process manager
struct ProcessManager {
    /// Map from PID to process
    processes: BTreeMap<Pid, Arc<Mutex<Process>>>,
    /// Current process ID
    current_pid: Pid,
    /// Next PID counter
    next_pid: Pid,
    /// Process scheduler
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

/// Initialize the task subsystem
pub fn init() {
    info!("[task] Initializing task subsystem...");

    // Initialize with the idle process
    let mut pm = PROCESS_MANAGER.lock();
    let idle = Process::new_idle();
    pm.add_process(idle);
    pm.current_pid = 1;

    info!("[task] Task subsystem initialized");
}

/// Run the first user process (init process)
pub fn run_first_task() ! {
    info!("[task] Starting first task (init)");

    // Create the init process
    let init_proc = Process::new_kernel_thread(init_task_entry, "init".to_string());
    let pid = PROCESS_MANAGER.lock().add_process(init_proc);

    // Switch to the init process
    switch::switch_to(pid);

    // Should never reach here
    unreachable!("run_first_task returned!");
}

/// Init process entry - spawns the first user shell
fn init_task_entry() {
    info!("[init] Init process started");

    // Create user shell process
    match fork() {
        0 => {
            // Child: execute the shell
            let shell_path = b"/bin/sh\0";
            exec(shell_path.as_ptr());
            panic!("[init] exec /bin/sh failed!");
        }
        pid => {
            // Parent: wait for shell to exit
            loop {
                let mut status: i32 = 0;
                if waitpid(pid as i32, &mut status as *mut i32, 0) > 0 {
                    info!("[init] Shell exited with status {}", status);
                    // Restart shell
                    match fork() {
                        0 => {
                            let shell_path = b"/bin/sh\0";
                            exec(shell_path.as_ptr());
                            panic!("[init] exec /bin/sh failed!");
                        }
                        _ => continue,
                    }
                }
            }
        }
    }
}

// ─── Public API ───

/// Fork the current process
pub fn fork() -> isize {
    let pm = PROCESS_MANAGER.lock();
    let current = match pm.current_process() {
        Some(p) => p,
        None => return -1,
    };

    let current = current.lock();
    let child = match current.fork() {
        Some(c) => c,
        None => return -1,
    };

    drop(current);
    let child_pid = PROCESS_MANAGER.lock().add_process(child);

    // Return 0 to child, child's PID to parent
    let current_pid = PROCESS_MANAGER.lock().current_pid;
    if current_pid == child_pid {
        0
    } else {
        child_pid as isize
    }
}

/// Execute a new program
pub fn exec(path: *const u8) -> isize {
    // Read path string from user space
    let path_str = match read_user_string(path) {
        Some(s) => s,
        None => return -1,
    };

    info!("[task] exec: {}", path_str);

    let pm = PROCESS_MANAGER.lock();
    let current = match pm.current_process() {
        Some(p) => p,
        None => return -1,
    };

    let mut current = current.lock();
    match current.exec(&path_str) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Exit the current process
pub fn exit(exit_code: i32) -> ! {
    let pid = PROCESS_MANAGER.lock().current_pid;
    info!("[task] Process {} exiting with code {}", pid, exit_code);

    let pm = PROCESS_MANAGER.lock();
    if let Some(proc) = pm.current_process() {
        let mut proc = proc.lock();
        proc.exit(exit_code);
    }

    // Switch to next task
    schedule();

    unreachable!("exit: schedule returned!");
}

/// Exit the current process (from trap handler context)
pub fn exit_current(exit_code: i32) -> ! {
    exit(exit_code);
}

/// Wait for a child process to exit
pub fn waitpid(pid: i32, status: *mut i32, options: usize) -> isize {
    let pm = PROCESS_MANAGER.lock();
    let current_pid = pm.current_pid;

    if let Some(proc) = pm.get_process(current_pid) {
        let mut proc = proc.lock();
        proc.wait_child(pid, status, options)
    } else {
        -1
    }
}

/// Yield the CPU to the scheduler
pub fn yield_curr() {
    schedule();
}

/// Get the current process ID
pub fn current_pid() -> Pid {
    PROCESS_MANAGER.lock().current_pid
}

/// Get the current process
pub fn current_process() -> Option<Arc<Mutex<Process>>> {
    PROCESS_MANAGER.lock().current_process()
}

/// Sleep current task for N milliseconds
pub fn sleep(_ms: usize) {
    // Block current task and schedule next
    let pid = PROCESS_MANAGER.lock().current_pid;
    // Mark as sleeping
    schedule();
}

/// Grow the process heap (sbrk)
pub fn sbrk(increment: i32) -> isize {
    let pm = PROCESS_MANAGER.lock();
    if let Some(proc) = pm.current_process() {
        let mut proc = proc.lock();
        proc.sbrk(increment)
    } else {
        -1
    }
}

/// Create a new thread
pub fn thread_create(entry: usize, arg: usize) -> isize {
    let pm = PROCESS_MANAGER.lock();
    if let Some(proc) = pm.current_process() {
        let mut proc = proc.lock();
        proc.create_thread(entry, arg)
    } else {
        -1
    }
}

/// Schedule the next runnable task
pub fn schedule() {
    let next_pid = PROCESS_MANAGER.lock().scheduler.next_task();
    if let Some(pid) = next_pid {
        switch::switch_to(pid);
    }
}

// ─── Signal API ───

/// Register a signal handler
pub fn signal(signum: usize, handler: usize) -> isize {
    let pm = PROCESS_MANAGER.lock();
    if let Some(proc) = pm.current_process() {
        let mut proc = proc.lock();
        proc.register_signal(signum, handler);
        0
    } else {
        -1
    }
}

/// Send a signal to a process
pub fn kill(pid: usize, signum: usize) -> isize {
    if let Some(proc) = PROCESS_MANAGER.lock().get_process(pid) {
        let mut proc = proc.lock();
        proc.send_signal(signum);
        0
    } else {
        -1
    }
}

// ─── Utility ───

/// Read a null-terminated string from user space
fn read_user_string(ptr: *const u8) -> Option<alloc::string::String> {
    if ptr.is_null() {
        return None;
    }

    let mut bytes = Vec::new();
    for i in 0..config::MAX_PATH_LEN {
        unsafe {
            let byte = ptr.add(i).read_volatile();
            if byte == 0 {
                break;
            }
            bytes.push(byte);
        }
    }

    alloc::string::String::from_utf8(bytes).ok()
}
