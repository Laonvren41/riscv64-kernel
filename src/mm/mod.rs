// 内存管理相关的东西
pub mod address;
pub mod frame;
pub mod heap;
pub mod page_table;

use crate::config;
use alloc::vec::Vec;

// 初始化内存管理
pub fn init() {
    heap::init();
    frame::init();
}

// mmap, 给用户态用
pub fn mmap(start: usize, len: usize, prot: usize, _flags: usize, _fd: usize, _offset: usize) -> isize {
    let pages = (len + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
    let mut frames = Vec::new();
    for _ in 0..pages {
        if let Some(f) = frame::allocate() {
            frames.push(f);
        } else {
            // 失败了就把之前的释放掉
            for f in &frames {
                frame::deallocate(*f);
            }
            return -1;
        }
    }

    let p = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let mut p = p.lock();

    let vaddr = if start != 0 { start } else { 0x1000_0000 }; // 找一块空闲地址

    let perms = MemPerms {
        readable: prot & 1 != 0,
        writable: prot & 2 != 0,
        executable: prot & 4 != 0,
        user_accessible: true,
    };

    let pt = p.page_table.as_ref().unwrap();
    for (i, f) in frames.iter().enumerate() {
        pt.map(vaddr + i * config::PAGE_SIZE, *f, perms).ok();
    }

    vaddr as isize
}

// munmap
pub fn munmap(start: usize, len: usize) -> isize {
    let p = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let p = p.lock();
    let pages = (len + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
    let pt = p.page_table.as_ref().unwrap();
    for i in 0..pages {
        let vaddr = start + i * config::PAGE_SIZE;
        pt.unmap(vaddr);
    }
    0
}

// 栈增长
pub fn extend_stack(fault_addr: usize) -> Result<(), &'static str> {
    let new_page = fault_addr & !(config::PAGE_SIZE - 1);
    let frame = frame::allocate().ok_or("oom")?;
    let p = crate::task::current_process().ok_or("no proc")?;
    let p = p.lock();
    let pt = p.page_table.as_ref().ok_or("no pt")?;
    pt.map(new_page, frame, MemPerms::user_rw()).map_err(|_| "map failed")?;
    Ok(())
}

// 分配多个连续页面
pub fn alloc_pages(count: usize) -> Result<Vec<crate::mm::frame::PhysFrame>, &'static str> {
    let mut frames = Vec::new();
    for _ in 0..count {
        match frame::allocate() {
            Some(f) => frames.push(f),
            None => {
                for f in &frames { frame::deallocate(*f); }
                return Err("oom");
            }
        }
    }
    Ok(frames)
}

// 内存权限
#[derive(Debug, Clone, Copy)]
pub struct MemPerms {
    pub readable: bool,
    pub writable: bool,
    pub executable: bool,
    pub user_accessible: bool,
}

impl MemPerms {
    pub fn user_r() -> Self { Self { readable: true, writable: false, executable: false, user_accessible: true } }
    pub fn user_rw() -> Self { Self { readable: true, writable: true, executable: false, user_accessible: true } }
    pub fn user_rx() -> Self { Self { readable: true, writable: false, executable: true, user_accessible: true } }
    pub fn user_rwx() -> Self { Self { readable: true, writable: true, executable: true, user_accessible: true } }
    pub fn rw() -> Self { Self { readable: true, writable: true, executable: false, user_accessible: false } }
}
