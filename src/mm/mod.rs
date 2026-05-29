//! Memory management subsystem
//!
//! Provides:
//! - Physical memory (frame) allocation
//! - Virtual memory (page table) management
//! - Kernel heap allocation
//! - Memory mapping for user processes

pub mod address;
pub mod frame;
pub mod heap;
pub mod page_table;

use crate::config;
use alloc::vec::Vec;
use lazy_static::lazy_static;

/// Result type for memory operations
pub type Result<T> = core::result::Result<T, MmError>;

/// Memory management errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmError {
    OutOfMemory,
    AlreadyAllocated,
    InvalidAddress,
    NotAllocated,
    PermissionDenied,
    PageFault,
    InvalidAlignment,
    Overflow,
}

/// Memory permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemPerms {
    pub readable: bool,
    pub writable: bool,
    pub executable: bool,
    pub user_accessible: bool,
}

impl MemPerms {
    pub const fn r() -> Self {
        Self { readable: true, writable: false, executable: false, user_accessible: false }
    }

    pub const fn rw() -> Self {
        Self { readable: true, writable: true, executable: false, user_accessible: false }
    }

    pub const fn rx() -> Self {
        Self { readable: true, writable: false, executable: true, user_accessible: false }
    }

    pub const fn rwx() -> Self {
        Self { readable: true, writable: true, executable: true, user_accessible: false }
    }

    pub const fn user_r() -> Self {
        Self { readable: true, writable: false, executable: false, user_accessible: true }
    }

    pub const fn user_rw() -> Self {
        Self { readable: true, writable: true, executable: false, user_accessible: true }
    }

    pub const fn user_rx() -> Self {
        Self { readable: true, writable: false, executable: true, user_accessible: true }
    }

    pub const fn user_rwx() -> Self {
        Self { readable: true, writable: true, executable: true, user_accessible: true }
    }
}

/// Initialize the memory management subsystem
pub fn init() {
    heap::init();
    frame::init();
    info!("[mm] Frame allocator initialized: {} free pages", frame::free_pages());
    info!("[mm] Kernel heap initialized");
}

/// Map a physical memory range into kernel virtual address space
pub fn kernel_map_region(
    phys_start: usize,
    virt_start: usize,
    size: usize,
    perms: MemPerms,
) -> Result<()> {
    let pt = page_table::kernel_page_table();
    let frames = frame::frame_range(phys_start, size)?;

    for (vaddr, frame) in (virt_start..virt_start + size)
        .step_by(config::PAGE_SIZE)
        .zip(frames.iter())
    {
        pt.map(vaddr, *frame, perms)?;
    }

    Ok(())
}

/// Map a single physical page to a virtual address
pub fn kernel_map_page(
    vaddr: usize,
    frame: frame::PhysFrame,
    perms: MemPerms,
) -> Result<()> {
    let pt = page_table::kernel_page_table();
    pt.map(vaddr, frame, perms)
}

/// Unmap a virtual memory range
pub fn kernel_unmap_region(virt_start: usize, size: usize) -> Result<()> {
    let pt = page_table::kernel_page_table();
    for vaddr in (virt_start..virt_start + size).step_by(config::PAGE_SIZE) {
        pt.unmap(vaddr);
    }
    Ok(())
}

/// Translate a virtual address to physical address (kernel space only)
pub fn virt_to_phys(vaddr: usize) -> Option<usize> {
    let pt = page_table::kernel_page_table();
    pt.translate(vaddr)
}

/// Allocate physical pages for a given size
pub fn alloc_pages(count: usize) -> Result<Vec<frame::PhysFrame>> {
    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        match frame::allocate() {
            Some(f) => frames.push(f),
            None => {
                // Rollback on failure
                for f in &frames {
                    frame::deallocate(*f);
                }
                return Err(MmError::OutOfMemory);
            }
        }
    }
    Ok(frames)
}

/// Extend user stack downward
pub fn extend_stack(fault_addr: usize) -> Result<()> {
    // Align to page boundary
    let new_page = fault_addr & !(config::PAGE_SIZE - 1);

    let frame = frame::allocate().ok_or(MmError::OutOfMemory)?;

    let proc = crate::task::current_process().ok_or(MmError::InvalidAddress)?;
    let pt = proc.page_table();
    pt.map(new_page, frame, MemPerms::user_rw())?;

    Ok(())
}

/// mmap implementation
pub fn mmap(start: usize, len: usize, prot: usize, flags: usize, _fd: usize, _offset: usize) -> isize {
    let perms = MemPerms {
        readable: prot & 1 != 0,
        writable: prot & 2 != 0,
        executable: prot & 4 != 0,
        user_accessible: true,
    };

    let pages = (len + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
    let frames = match alloc_pages(pages) {
        Ok(f) => f,
        Err(_) => return -1,
    };

    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };

    let vaddr = if start != 0 { start } else {
        // Find a free virtual address region
        proc.find_free_vaddr(pages * config::PAGE_SIZE)
            .unwrap_or(0x1000_0000)
    };

    let pt = proc.page_table();
    for (i, frame) in frames.iter().enumerate() {
        if pt.map(vaddr + i * config::PAGE_SIZE, *frame, perms).is_err() {
            return -1;
        }
    }

    vaddr as isize
}

/// munmap implementation
pub fn munmap(start: usize, len: usize) -> isize {
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };

    let pages = (len + config::PAGE_SIZE - 1) / config::PAGE_SIZE;
    let pt = proc.page_table();

    for i in 0..pages {
        let vaddr = start + i * config::PAGE_SIZE;
        if let Some(frame) = pt.translate(vaddr) {
            frame::deallocate(frame::PhysFrame::new(frame));
        }
        pt.unmap(vaddr);
    }

    0
}
