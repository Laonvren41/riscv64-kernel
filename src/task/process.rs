//! Process abstraction
//!
//! A process encapsulates:
//! - Memory address space (page table)
//! - Execution state (task context, threads)
//! - File descriptors
//! - Signal handlers
//! - Parent/child relationships

use crate::arch::riscv::context::{TaskContext, TrapContext};
use crate::config;
use crate::fs::{self, FileTable};
use crate::mm;
use crate::mm::page_table::PageTable;
use crate::task::{Pid, Signal};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

/// Possible states of a process
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    /// Ready to run
    Ready,
    /// Currently executing
    Running,
    /// Waiting for an event
    Blocked,
    /// Terminated, waiting for parent to reap
    Zombie,
    /// Sleeping (timer-based)
    Sleeping,
}

/// A thread within a process
#[derive(Debug)]
pub struct Thread {
    /// Thread ID
    pub tid: usize,
    /// Saved task context
    pub context: TaskContext,
    /// Thread state
    pub state: ProcessState,
    /// Kernel stack top
    pub kstack_top: usize,
    /// User stack pointer
    pub ustack: usize,
    /// Trap context (for entering/exiting user mode)
    pub trap_ctx: Option<TrapContext>,
}

/// Process Control Block (PCB)
pub struct Process {
    /// Process ID
    pub pid: Pid,
    /// Parent process ID
    pub parent_pid: Pid,
    /// Process name
    pub name: String,
    /// Current state
    pub state: ProcessState,
    /// Memory page table
    pub page_table: Option<PageTable>,
    /// Threads (at least one main thread)
    pub threads: Vec<Thread>,
    /// Open file descriptors
    pub file_table: FileTable,
    /// Working directory
    pub cwd: String,
    /// Heap break (program break for sbrk)
    pub heap_break: usize,
    /// Signal handlers
    pub signal_handlers: [usize; 32],
    /// Pending signals
    pub pending_signals: Vec<usize>,
    /// Child process exit codes (PID -> exit code)
    pub zombie_children: BTreeMap<Pid, i32>,
    /// User stack bottom (for auto-growth)
    pub ustack_bottom: usize,
    /// User stack top
    pub ustack_top: usize,
    /// Exit code (if zombie)
    pub exit_code: i32,
    /// Next thread ID counter
    next_tid: usize,
}

impl Process {
    /// Create the idle process
    pub fn new_idle() -> Self {
        Self {
            pid: 0,
            parent_pid: 0,
            name: String::from("idle"),
            state: ProcessState::Ready,
            page_table: None,
            threads: Vec::new(),
            file_table: FileTable::new(),
            cwd: String::from("/"),
            heap_break: 0,
            signal_handlers: [0; 32],
            pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: 0,
            ustack_top: 0,
            exit_code: 0,
            next_tid: 0,
        }
    }

    /// Create a new user process
    pub fn new_user(
        name: String,
        entry: usize,
        ustack_top: usize,
        page_table: PageTable,
        file_table: FileTable,
    ) -> Self {
        let kstack_top = allocate_kernel_stack();
        let kstack_bottom = kstack_top - config::KERNEL_STACK_SIZE;

        let trap_ctx = TrapContext::new_user(
            ustack_top,
            entry,
            kstack_top,
            page_table.satp(),
            0, // trap_handler set by architecture
        );

        let task_ctx = TaskContext::new(
            trap_return as usize, // ra = trap restore entry
            kstack_bottom + core::mem::size_of::<TrapContext>(),
            page_table.satp(),
        );

        let thread = Thread {
            tid: 1,
            context: task_ctx,
            state: ProcessState::Ready,
            kstack_top,
            ustack: ustack_top,
            trap_ctx: Some(trap_ctx),
        };

        Self {
            pid: 0, // assigned by ProcessManager
            parent_pid: 0,
            name,
            state: ProcessState::Ready,
            page_table: Some(page_table),
            threads: vec![thread],
            file_table,
            cwd: String::from("/"),
            heap_break: 0x10000, // start above user code
            signal_handlers: [0; 32],
            pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: ustack_top - config::USER_STACK_SIZE,
            ustack_top,
            exit_code: 0,
            next_tid: 2,
        }
    }

    /// Create a kernel-only thread
    pub fn new_kernel_thread(entry: fn(), name: String) -> Self {
        let kstack_top = allocate_kernel_stack();
        let task_ctx = TaskContext::new(entry as usize, kstack_top, 0);

        let thread = Thread {
            tid: 1,
            context: task_ctx,
            state: ProcessState::Ready,
            kstack_top,
            ustack: 0,
            trap_ctx: None,
        };

        Self {
            pid: 0,
            parent_pid: 0,
            name,
            state: ProcessState::Ready,
            page_table: None,
            threads: vec![thread],
            file_table: FileTable::new(),
            cwd: String::from("/"),
            heap_break: 0,
            signal_handlers: [0; 32],
            pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: 0,
            ustack_top: 0,
            exit_code: 0,
            next_tid: 2,
        }
    }

    /// Fork this process - create an identical child
    pub fn fork(&self) -> Option<Self> {
        let child_page_table = PageTable::new()?;

        // Copy memory mappings
        if let Some(ref pt) = self.page_table {
            child_page_table.copy_from(pt, 0x10000, self.heap_break - 0x10000)
                .ok()?;
            // Also copy stack
            child_page_table.copy_from(
                pt,
                self.ustack_bottom,
                self.ustack_top - self.ustack_bottom,
            ).ok()?;
        }

        // Clone file descriptors
        let child_file_table = self.file_table.clone();

        // Allocate kernel stack for child
        let kstack_top = allocate_kernel_stack();
        let kstack_bottom = kstack_top - config::KERNEL_STACK_SIZE;

        // Create child's trap context and task context
        let mut child = Self {
            pid: 0,
            parent_pid: self.pid,
            name: self.name.clone(),
            state: ProcessState::Ready,
            page_table: Some(child_page_table),
            threads: Vec::new(),
            file_table: child_file_table,
            cwd: self.cwd.clone(),
            heap_break: self.heap_break,
            signal_handlers: self.signal_handlers,
            pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: self.ustack_bottom,
            ustack_top: self.ustack_top,
            exit_code: 0,
            next_tid: 2,
        };

        // Create the main thread for the child
        if let Some(ref main_thread) = self.threads.first() {
            let child_trap_ctx = main_thread.trap_ctx.map(|tc| TrapContext {
                ..tc // Copy trap context
            });

            let child_task_ctx = TaskContext::new(
                trap_return as usize,
                kstack_top,
                child.page_table.as_ref().map(|pt| pt.satp()).unwrap_or(0),
            );

            let thread = Thread {
                tid: 1,
                context: child_task_ctx,
                state: ProcessState::Ready,
                kstack_top,
                ustack: main_thread.ustack,
                trap_ctx: child_trap_ctx,
            };

            child.threads.push(thread);
        }

        Some(child)
    }

    /// Execute a new program
    pub fn exec(&mut self, path: &str) -> Result<(), ()> {
        // Read ELF binary from file system
        let elf_data = fs::read_file(path).map_err(|_| ())?;

        // Parse ELF and load into memory
        let (entry, ustack_top) = load_elf(&elf_data, self.page_table.as_ref().ok_or(())?)?;

        // Reset process state
        self.name = String::from(path);
        self.heap_break = 0x10000;
        self.pending_signals.clear();
        self.signal_handlers = [0; 32];

        // Reset file descriptors (except stdin/stdout/stderr)
        // (Keep them as they might be redirected)

        // Set up new user stack and trap context
        self.ustack_top = ustack_top;
        self.ustack_bottom = ustack_top - config::USER_STACK_SIZE;

        let kstack_top = allocate_kernel_stack();
        let trap_ctx = TrapContext::new_user(
            ustack_top,
            entry,
            kstack_top,
            self.page_table.as_ref().map(|pt| pt.satp()).unwrap_or(0),
            0,
        );

        let task_ctx = TaskContext::new(
            trap_return as usize,
            kstack_top,
            self.page_table.as_ref().map(|pt| pt.satp()).unwrap_or(0),
        );

        self.threads.clear();
        self.threads.push(Thread {
            tid: 1,
            context: task_ctx,
            state: ProcessState::Ready,
            kstack_top,
            ustack: ustack_top,
            trap_ctx: Some(trap_ctx),
        });

        Ok(())
    }

    /// Exit this process
    pub fn exit(&mut self, exit_code: i32) {
        self.exit_code = exit_code;
        self.state = ProcessState::Zombie;
    }

    /// Wait for a child process to exit
    pub fn wait_child(&mut self, pid: i32, status: *mut i32, _options: usize) -> isize {
        // Check if we have any zombie children
        if let Some((&child_pid, &exit_code)) = self.zombie_children.iter().next() {
            if pid == -1 || pid == child_pid as i32 {
                if !status.is_null() {
                    unsafe { *status = exit_code; }
                }
                self.zombie_children.remove(&child_pid);
                return child_pid as isize;
            }
        }

        if pid > 0 {
            // Check if specific child is zombie
            let pid = pid as Pid;
            if let Some(&exit_code) = self.zombie_children.get(&pid) {
                if !status.is_null() {
                    unsafe { *status = exit_code; }
                }
                self.zombie_children.remove(&pid);
                return pid as isize;
            }
        }

        // No zombie children yet - block and retry
        // (Simplified: just return -ECHILD)
        -1
    }

    /// Grow/shrink the process heap
    pub fn sbrk(&mut self, increment: i32) -> isize {
        let old_break = self.heap_break;
        let new_break = if increment >= 0 {
            self.heap_break + increment as usize
        } else {
            self.heap_break.saturating_sub((-increment) as usize)
        };

        if new_break < 0x10000 {
            return -1;
        }

        // Allocate/free pages as needed
        let page_size = config::PAGE_SIZE;
        let pt = match self.page_table.as_ref() {
            Some(pt) => pt,
            None => return -1,
        };

        if new_break > old_break {
            // Grow: map new pages
            let start = (old_break + page_size - 1) & !(page_size - 1);
            let end = new_break;
            for vaddr in (start..end).step_by(page_size) {
                if let Some(frame) = mm::frame::allocate() {
                    let _ = pt.map(vaddr, frame, mm::MemPerms::user_rw());
                } else {
                    return -1;
                }
            }
        } else {
            // Shrink: unmap pages
            let start = new_break;
            let end = (old_break + page_size - 1) & !(page_size - 1);
            for vaddr in (start..end).step_by(page_size) {
                pt.unmap(vaddr);
            }
        }

        self.heap_break = new_break;
        old_break as isize
    }

    /// Create a new thread in this process
    pub fn create_thread(&mut self, entry: usize, arg: usize) -> isize {
        let tid = self.next_tid;
        self.next_tid += 1;

        let kstack_top = allocate_kernel_stack();
        let kstack_bottom = kstack_top - config::KERNEL_STACK_SIZE;

        let trap_ctx = TrapContext::new_user(
            self.ustack_top, // share stack for now
            entry,
            kstack_top,
            self.page_table.as_ref().map(|pt| pt.satp()).unwrap_or(0),
            0,
        );

        let task_ctx = TaskContext::new(
            trap_return as usize,
            kstack_top,
            self.page_table.as_ref().map(|pt| pt.satp()).unwrap_or(0),
        );

        self.threads.push(Thread {
            tid,
            context: task_ctx,
            state: ProcessState::Ready,
            kstack_top,
            ustack: self.ustack_top,
            trap_ctx: Some(trap_ctx),
        });

        tid as isize
    }

    /// Register a signal handler
    pub fn register_signal(&mut self, signum: usize, handler: usize) {
        if signum < 32 {
            self.signal_handlers[signum] = handler;
        }
    }

    /// Send a signal to this process
    pub fn send_signal(&mut self, signum: usize) {
        if signum < 32 && !self.pending_signals.contains(&signum) {
            self.pending_signals.push(signum);
        }
    }

    /// Find a free virtual address region of given size
    pub fn find_free_vaddr(&self, size: usize) -> Option<usize> {
        // Simple: just return an address above heap
        // In a real kernel, this would search the page table for free regions
        Some((self.heap_break + config::PAGE_SIZE - 1) & !(config::PAGE_SIZE - 1))
    }

    /// Get a reference to the page table
    pub fn page_table(&self) -> &PageTable {
        self.page_table.as_ref().expect("Process has no page table!")
    }

    /// Get user stack bottom address
    pub fn ustack_bottom(&self) -> usize {
        self.ustack_bottom
    }

    /// Get user stack top address
    pub fn ustack_top(&self) -> usize {
        self.ustack_top
    }
}

/// Allocate a kernel stack for a new thread
fn allocate_kernel_stack() -> usize {
    let pages = (config::KERNEL_STACK_SIZE + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
    let frames = mm::alloc_pages(pages).expect("Failed to allocate kernel stack!");

    // Map to high kernel address space
    // In a real kernel, we'd use a proper virtual memory allocator
    // For now, return physical address (simplified)
    let stack_top = frames.last().unwrap().start_addr().as_usize() + config::PAGE_SIZE;

    // Prevent frames from being deallocated
    // (In a real kernel, they'd be tracked by the process)
    stack_top
}

/// Load an ELF binary into memory
fn load_elf(elf_data: &[u8], page_table: &PageTable) -> Result<(usize, usize), ()> {
    // Parse ELF header
    if elf_data.len() < 64 {
        return Err(());
    }

    // Check ELF magic
    if &elf_data[0..4] != b"\x7fELF" {
        return Err(());
    }

    // For RISC-V 64-bit ELF
    // e_entry is at offset 24 (8 bytes)
    let entry = u64::from_le_bytes([
        elf_data[24], elf_data[25], elf_data[26], elf_data[27],
        elf_data[28], elf_data[29], elf_data[30], elf_data[31],
    ]) as usize;

    // Parse program headers
    let phoff = u64::from_le_bytes([
        elf_data[32], elf_data[33], elf_data[34], elf_data[35],
        elf_data[36], elf_data[37], elf_data[38], elf_data[39],
    ]) as usize;

    let phnum = u16::from_le_bytes([elf_data[56], elf_data[57]]) as usize;
    let phentsize = u16::from_le_bytes([elf_data[54], elf_data[55]]) as usize;

    // Process program headers
    for i in 0..phnum {
        let ph_addr = phoff + i * phentsize;
        let p_type = u32::from_le_bytes([
            elf_data[ph_addr], elf_data[ph_addr + 1],
            elf_data[ph_addr + 2], elf_data[ph_addr + 3],
        ]);

        if p_type == 1 {
            // PT_LOAD - loadable segment
            let p_offset = u64::from_le_bytes([
                elf_data[ph_addr + 8], elf_data[ph_addr + 9],
                elf_data[ph_addr + 10], elf_data[ph_addr + 11],
                elf_data[ph_addr + 12], elf_data[ph_addr + 13],
                elf_data[ph_addr + 14], elf_data[ph_addr + 15],
            ]) as usize;

            let p_vaddr = u64::from_le_bytes([
                elf_data[ph_addr + 16], elf_data[ph_addr + 17],
                elf_data[ph_addr + 18], elf_data[ph_addr + 19],
                elf_data[ph_addr + 20], elf_data[ph_addr + 21],
                elf_data[ph_addr + 22], elf_data[ph_addr + 23],
            ]) as usize;

            let p_filesz = u64::from_le_bytes([
                elf_data[ph_addr + 32], elf_data[ph_addr + 33],
                elf_data[ph_addr + 34], elf_data[ph_addr + 35],
                elf_data[ph_addr + 36], elf_data[ph_addr + 37],
                elf_data[ph_addr + 38], elf_data[ph_addr + 39],
            ]) as usize;

            let p_memsz = u64::from_le_bytes([
                elf_data[ph_addr + 40], elf_data[ph_addr + 41],
                elf_data[ph_addr + 42], elf_data[ph_addr + 43],
                elf_data[ph_addr + 44], elf_data[ph_addr + 45],
                elf_data[ph_addr + 46], elf_data[ph_addr + 47],
            ]) as usize;

            let p_flags = u32::from_le_bytes([
                elf_data[ph_addr + 4], elf_data[ph_addr + 5],
                elf_data[ph_addr + 6], elf_data[ph_addr + 7],
            ]);

            // Map and load the segment
            let pages = (p_memsz + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
            let seg_start = p_vaddr & !(config::PAGE_SIZE - 1);

            let perms = mm::MemPerms {
                readable: p_flags & 4 != 0,
                writable: p_flags & 2 != 0,
                executable: p_flags & 1 != 0,
                user_accessible: true,
            };

            for j in 0..pages {
                let vaddr = seg_start + j * config::PAGE_SIZE;
                let frame = mm::frame::allocate().ok_or(())?;

                // Copy data from ELF
                let src_offset = p_offset + j * config::PAGE_SIZE;
                let copy_start = if j == 0 { p_vaddr - seg_start } else { 0 };
                let copy_end = if j == pages - 1 {
                    p_vaddr + p_filesz - seg_start - j * config::PAGE_SIZE
                } else {
                    config::PAGE_SIZE
                };
                let copy_len = copy_end.min(copy_start).saturating_sub(copy_start);

                if src_offset < elf_data.len() && copy_len > 0 {
                    unsafe {
                        let dst = frame.start_addr().as_mut_ptr::<u8>();
                        let src = elf_data.as_ptr().add(src_offset + copy_start);
                        core::ptr::copy_nonoverlapping(src, dst.add(copy_start), copy_len);
                    }
                }

                // Zero-fill remaining
                if p_memsz > p_filesz {
                    let bss_start = if j == pages - 1 {
                        p_vaddr + p_filesz - seg_start - j * config::PAGE_SIZE
                    } else {
                        0
                    };
                    if bss_start < config::PAGE_SIZE {
                        unsafe {
                            let dst = frame.start_addr().as_mut_ptr::<u8>();
                            core::ptr::write_bytes(
                                dst.add(bss_start),
                                0,
                                config::PAGE_SIZE - bss_start,
                            );
                        }
                    }
                }

                page_table.map(vaddr, frame, perms).map_err(|_| ())?;
            }
        }
    }

    // Set up user stack
    let ustack_top = 0x8000_0000; // High user address
    let ustack_pages = config::USER_STACK_SIZE / config::PAGE_SIZE;
    for i in 0..ustack_pages {
        let vaddr = ustack_top - config::USER_STACK_SIZE + i * config::PAGE_SIZE;
        let frame = mm::frame::allocate().ok_or(())?;
        page_table.map(vaddr, frame, mm::MemPerms::user_rw()).map_err(|_| ())?;
    }

    Ok((entry, ustack_top))
}

/// Trap return entry point - restore user context and return to user mode
#[no_mangle]
pub unsafe extern "C" fn trap_return() -> ! {
    // This is called via context switch when starting a new user task
    // The trap context should already be set up on the kernel stack
    //
    // In a real kernel, this would be an assembly routine that:
    // 1. Restores all registers from TrapContext
    // 2. Executes sret to return to user mode
    //
    // For now, just call sret through inline assembly
    core::arch::asm!(
        "sret",
        options(noreturn)
    );
}
