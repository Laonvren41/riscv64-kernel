// 进程控制块, fork/exec等实现
// 参考了rCore-Tutorial-v3的PCB设计

use crate::arch::riscv::context::{TaskContext, TrapContext};
use crate::config;
use crate::fs::FileTable;
use crate::mm;
use crate::mm::page_table::PageTable;
use crate::task::Pid;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

// 进程状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    Ready,
    Running,
    Blocked,
    Zombie,
    Sleeping,
}

// 线程
pub struct Thread {
    pub tid: usize,
    pub context: TaskContext,
    pub state: ProcessState,
    pub kstack_top: usize,
    pub ustack: usize,
    pub trap_ctx: Option<TrapContext>,
}

// PCB
pub struct Process {
    pub pid: Pid,
    pub parent_pid: Pid,
    pub name: String,
    pub state: ProcessState,
    pub page_table: Option<PageTable>,
    pub threads: Vec<Thread>,
    pub file_table: FileTable,
    pub cwd: String,
    pub heap_break: usize,
    pub signal_handlers: [usize; 32],
    pub pending_signals: Vec<usize>,
    pub zombie_children: BTreeMap<Pid, i32>,
    pub ustack_bottom: usize,
    pub ustack_top: usize,
    pub exit_code: i32,
    next_tid: usize,
}

impl Process {
    // idle进程
    pub fn new_idle() -> Self {
        Self {
            pid: 0, parent_pid: 0, name: String::from("idle"),
            state: ProcessState::Ready, page_table: None,
            threads: Vec::new(), file_table: FileTable::new(),
            cwd: String::from("/"), heap_break: 0,
            signal_handlers: [0; 32], pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: 0, ustack_top: 0, exit_code: 0, next_tid: 0,
        }
    }

    // 内核线程
    pub fn new_kernel_thread(entry: fn(), name: String) -> Self {
        let kstack_top = alloc_kstack();
        let ctx = TaskContext::new(entry as usize, kstack_top, 0);
        Self {
            pid: 0, parent_pid: 0, name,
            state: ProcessState::Ready, page_table: None,
            threads: vec![Thread { tid: 1, context: ctx, state: ProcessState::Ready, kstack_top, ustack: 0, trap_ctx: None }],
            file_table: FileTable::new(), cwd: String::from("/"),
            heap_break: 0, signal_handlers: [0; 32], pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: 0, ustack_top: 0, exit_code: 0, next_tid: 2,
        }
    }

    // 用户进程
    pub fn new_user(name: String, entry: usize, ustack_top: usize, pt: PageTable, ft: FileTable) -> Self {
        let kstack_top = alloc_kstack();

        let trap_ctx = TrapContext::new_user(ustack_top, entry, kstack_top, pt.satp(), 0);
        let task_ctx = TaskContext::new(trap_return as usize, kstack_top, pt.satp());

        Self {
            pid: 0, parent_pid: 0, name, state: ProcessState::Ready,
            page_table: Some(pt),
            threads: vec![Thread { tid: 1, context: task_ctx, state: ProcessState::Ready, kstack_top, ustack: ustack_top, trap_ctx: Some(trap_ctx) }],
            file_table: ft, cwd: String::from("/"),
            heap_break: 0x10000, signal_handlers: [0; 32], pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: ustack_top - config::USER_STACK_SIZE, ustack_top,
            exit_code: 0, next_tid: 2,
        }
    }

    // fork - 复制当前进程
    pub fn fork(&self) -> Option<Self> {
        let child_pt = PageTable::new()?;

        // 复制内存
        if let Some(ref pt) = self.page_table {
            child_pt.copy_from(pt, 0x10000, self.heap_break - 0x10000).ok()?;
            child_pt.copy_from(pt, self.ustack_bottom, self.ustack_top - self.ustack_bottom).ok()?;
        }

        let mut child = Self {
            pid: 0, parent_pid: self.pid,
            name: self.name.clone(), state: ProcessState::Ready,
            page_table: Some(child_pt),
            threads: Vec::new(),
            file_table: self.file_table.clone(), cwd: self.cwd.clone(),
            heap_break: self.heap_break,
            signal_handlers: self.signal_handlers, pending_signals: Vec::new(),
            zombie_children: BTreeMap::new(),
            ustack_bottom: self.ustack_bottom, ustack_top: self.ustack_top,
            exit_code: 0, next_tid: 2,
        };

        // 创建子进程的主线程
        let kstack = alloc_kstack();
        let task_ctx = TaskContext::new(trap_return as usize, kstack, child.page_table.as_ref().map(|p| p.satp()).unwrap_or(0));
        child.threads.push(Thread {
            tid: 1, context: task_ctx, state: ProcessState::Ready,
            kstack_top: kstack, ustack: self.ustack_top, trap_ctx: None,
        });

        Some(child)
    }

    // exec - 加载新程序
    pub fn exec(&mut self, path: &str) -> Result<(), ()> {
        let data = crate::fs::read_file(path).map_err(|_| ())?;
        let (entry, ustack_top) = load_elf(&data, self.page_table.as_ref().ok_or(())?)?;

        self.name = String::from(path);
        self.heap_break = 0x10000;
        self.ustack_top = ustack_top;
        self.ustack_bottom = ustack_top - config::USER_STACK_SIZE;

        let kstack = alloc_kstack();
        let trap_ctx = TrapContext::new_user(ustack_top, entry, kstack,
            self.page_table.as_ref().map(|p| p.satp()).unwrap_or(0), 0);
        let task_ctx = TaskContext::new(trap_return as usize, kstack,
            self.page_table.as_ref().map(|p| p.satp()).unwrap_or(0));

        self.threads.clear();
        self.threads.push(Thread { tid: 1, context: task_ctx, state: ProcessState::Ready, kstack_top: kstack, ustack: ustack_top, trap_ctx: Some(trap_ctx) });
        Ok(())
    }

    pub fn exit(&mut self, code: i32) {
        self.exit_code = code;
        self.state = ProcessState::Zombie;
    }

    pub fn wait_child(&mut self, pid: i32, status: *mut i32, _opts: usize) -> isize {
        // 检查有没有僵尸子进程
        for (&cp, &ec) in &self.zombie_children {
            if pid == -1 || pid == cp as i32 {
                if !status.is_null() { unsafe { *status = ec; } }
                self.zombie_children.remove(&cp);
                return cp as isize;
            }
        }
        -1 // 没有子进程可回收
    }

    pub fn sbrk(&mut self, inc: i32) -> isize {
        let old = self.heap_break;
        let new = if inc >= 0 { old + inc as usize } else { old.saturating_sub((-inc) as usize) };
        if new < 0x10000 { return -1; }

        let pt = self.page_table.as_ref().unwrap();
        if new > old {
            for vaddr in (old..new).step_by(config::PAGE_SIZE) {
                if let Some(f) = mm::frame::allocate() {
                    pt.map(vaddr, f, mm::MemPerms::user_rw()).ok();
                } else { return -1; }
            }
        }
        self.heap_break = new;
        old as isize
    }

    pub fn create_thread(&mut self, entry: usize, _arg: usize) -> isize {
        let tid = self.next_tid; self.next_tid += 1;
        let kstack = alloc_kstack();
        let ctx = TaskContext::new(entry, kstack,
            self.page_table.as_ref().map(|p| p.satp()).unwrap_or(0));
        self.threads.push(Thread { tid, context: ctx, state: ProcessState::Ready, kstack_top: kstack, ustack: self.ustack_top, trap_ctx: None });
        tid as isize
    }

    pub fn register_signal(&mut self, sig: usize, handler: usize) {
        if sig < 32 { self.signal_handlers[sig] = handler; }
    }

    pub fn send_signal(&mut self, sig: usize) {
        if sig < 32 && !self.pending_signals.contains(&sig) { self.pending_signals.push(sig); }
    }

    pub fn ustack_bottom(&self) -> usize { self.ustack_bottom }
    pub fn ustack_top(&self) -> usize { self.ustack_top }
}

// 分配内核栈
fn alloc_kstack() -> usize {
    let pages = (config::KERNEL_STACK_SIZE + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
    let frames = mm::alloc_pages(pages).unwrap();
    frames.last().unwrap().start_addr().as_usize() + config::PAGE_SIZE
}

// 解析ELF64文件, 加载到内存
fn load_elf(data: &[u8], pt: &PageTable) -> Result<(usize, usize), ()> {
    if data.len() < 64 || &data[0..4] != b"\x7fELF" { return Err(()); }

    let entry = u64::from_le_bytes(data[24..32].try_into().unwrap()) as usize;
    let phoff = u64::from_le_bytes(data[32..40].try_into().unwrap()) as usize;
    let phnum = u16::from_le_bytes(data[56..58].try_into().unwrap()) as usize;
    let phentsize = u16::from_le_bytes(data[54..56].try_into().unwrap()) as usize;

    for i in 0..phnum {
        let off = phoff + i * phentsize;
        let p_type = u32::from_le_bytes(data[off..off+4].try_into().unwrap());
        if p_type != 1 { continue; } // 只处理PT_LOAD

        let p_offset = u64::from_le_bytes(data[off+8..off+16].try_into().unwrap()) as usize;
        let p_vaddr = u64::from_le_bytes(data[off+16..off+24].try_into().unwrap()) as usize;
        let p_filesz = u64::from_le_bytes(data[off+32..off+40].try_into().unwrap()) as usize;
        let p_memsz = u64::from_le_bytes(data[off+40..off+48].try_into().unwrap()) as usize;
        let p_flags = u32::from_le_bytes(data[off+4..off+8].try_into().unwrap());

        let perms = mm::MemPerms {
            readable: p_flags & 4 != 0, writable: p_flags & 2 != 0,
            executable: p_flags & 1 != 0, user_accessible: true,
        };
        let pages = (p_memsz + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
        let seg_start = p_vaddr & !(config::PAGE_SIZE - 1);

        for j in 0..pages {
            let vaddr = seg_start + j * config::PAGE_SIZE;
            let frame = mm::frame::allocate().ok_or(())?;

            // 拷贝数据
            let src_off = p_offset + j * config::PAGE_SIZE;
            if src_off < data.len() {
                let dst = frame.start_addr().as_mut_ptr::<u8>();
                let copy = (data.len() - src_off).min(config::PAGE_SIZE);
                unsafe { core::ptr::copy_nonoverlapping(data.as_ptr().add(src_off), dst, copy); }
            }
            // BSS清零
            if p_memsz > p_filesz && j == pages - 1 {
                let bss = (p_vaddr + p_filesz) & (config::PAGE_SIZE - 1);
                if bss < config::PAGE_SIZE {
                    unsafe { core::ptr::write_bytes(frame.start_addr().as_mut_ptr::<u8>().add(bss), 0, config::PAGE_SIZE - bss); }
                }
            }
            pt.map(vaddr, frame, perms).map_err(|_| ())?;
        }
    }

    // 设置用户栈
    let ustack_top = 0x8000_0000;
    let sp = config::USER_STACK_SIZE / config::PAGE_SIZE;
    for i in 0..sp {
        let vaddr = ustack_top - config::USER_STACK_SIZE + i * config::PAGE_SIZE;
        let frame = mm::frame::allocate().ok_or(())?;
        pt.map(vaddr, frame, mm::MemPerms::user_rw()).map_err(|_| ())?;
    }
    Ok((entry, ustack_top))
}

// trap返回(进入用户态)
#[no_mangle]
pub unsafe extern "C" fn trap_return() -> ! {
    core::arch::asm!("sret", options(noreturn));
}
