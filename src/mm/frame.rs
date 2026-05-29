//! Physical memory frame allocator
//!
//! Manages physical memory pages using a buddy allocator.

use crate::config;
use crate::mm::address::*;
use alloc::vec::Vec;
use buddy_system_allocator::LockedFrameAllocator;
use lazy_static::lazy_static;

/// Global locked frame allocator
lazy_static! {
    static ref FRAME_ALLOCATOR: spin::Mutex<LockedFrameAllocator<32>> =
        spin::Mutex::new(LockedFrameAllocator::new());
}

/// A physical memory frame (4 KiB page)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysFrame(pub PhysPageNum);

impl PhysFrame {
    /// Create a new physical frame from a page number
    pub const fn new(ppn: PhysPageNum) -> Self {
        Self(ppn)
    }

    /// Get the physical page number
    pub fn ppn(&self) -> PhysPageNum {
        self.0
    }

    /// Get the starting physical address
    pub fn start_addr(&self) -> PhysAddr {
        self.0.start_addr()
    }

    /// Get the frame as a usize for page table entries
    pub fn as_ppn_usize(&self) -> usize {
        self.0.as_usize()
    }

    /// Create from a physical address
    pub fn from_addr(addr: PhysAddr) -> Self {
        Self(PhysPageNum::from_addr(addr))
    }
}

/// Initialize the frame allocator with available memory regions
pub fn init() {
    // Available physical memory: kernel_end to MEMORY_END
    extern "C" {
        fn ekernel();
    }

    let kernel_end = ekernel as usize;
    let memory_end = config::MEMORY_END;

    // Calculate page-aligned ranges
    let start_page = PhysAddr::new(kernel_end).ceil();
    let end_page = PhysAddr::new(memory_end).floor();

    info!(
        "[frame] Adding memory region: 0x{:x} - 0x{:x} ({} pages)",
        start_page.start_addr().as_usize(),
        end_page.start_addr().as_usize(),
        end_page.as_usize() - start_page.as_usize()
    );

    FRAME_ALLOCATOR
        .lock()
        .add_frame(start_page.start_addr().as_usize(), end_page.start_addr().as_usize());
}

/// Allocate a single physical frame
pub fn allocate() -> Option<PhysFrame> {
    FRAME_ALLOCATOR
        .lock()
        .alloc(1)
        .map(|addr| PhysFrame::from_addr(PhysAddr::new(addr.start)))
}

/// Deallocate a physical frame
pub fn deallocate(frame: PhysFrame) {
    FRAME_ALLOCATOR
        .lock()
        .dealloc(frame.start_addr().as_usize(), 1);
}

/// Allocate multiple contiguous frames
pub fn allocate_contiguous(count: usize) -> Option<Vec<PhysFrame>> {
    let allocator = FRAME_ALLOCATOR.lock();
    // Buddy allocator returns contiguous frames
    if let Some(region) = allocator.alloc(count) {
        let start = PhysAddr::new(region.start);
        let frames: Vec<_> = (0..count)
            .map(|i| PhysFrame::from_addr(PhysAddr::new(start.as_usize() + i * config::PAGE_SIZE)))
            .collect();
        Some(frames)
    } else {
        None
    }
}

/// Deallocate multiple contiguous frames
pub fn deallocate_contiguous(frames: &[PhysFrame]) {
    if frames.is_empty() {
        return;
    }
    let start = frames[0].start_addr().as_usize();
    FRAME_ALLOCATOR.lock().dealloc(start, frames.len());
}

/// Get the number of free physical pages
pub fn free_pages() -> usize {
    FRAME_ALLOCATOR.lock().stats().free / config::PAGE_SIZE
}

/// Get a range of frames covering a physical memory region
pub fn frame_range(phys_start: usize, size: usize) -> crate::mm::Result<Vec<PhysFrame>> {
    let start_page = PhysAddr::new(phys_start).floor();
    let end_page = PhysAddr::new(phys_start + size - 1).ceil();

    let mut frames = Vec::new();
    for ppn in start_page.as_usize()..end_page.as_usize() {
        frames.push(PhysFrame::new(PhysPageNum::new(ppn)));
    }
    Ok(frames)
}
