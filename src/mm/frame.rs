// 物理帧分配器

use crate::config;
use crate::mm::address::*;
use alloc::vec::Vec;
use buddy_system_allocator::LockedFrameAllocator;
use lazy_static::lazy_static;

lazy_static! {
    static ref FRAME_ALLOCATOR: LockedFrameAllocator = LockedFrameAllocator::new();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysFrame(pub PhysPageNum);

impl PhysFrame {
    pub const fn new(ppn: PhysPageNum) -> Self { Self(ppn) }
    pub fn ppn(&self) -> PhysPageNum { self.0 }
    pub fn start_addr(&self) -> PhysAddr { self.0.start_addr() }
    pub fn as_ppn_usize(&self) -> usize { self.0.as_usize() }
    pub fn from_addr(addr: PhysAddr) -> Self { Self(PhysPageNum::from_addr(addr)) }
}

pub fn init() {
    extern "C" { fn ekernel(); }
    let kernel_end = ekernel as usize;
    let memory_end = config::MEMORY_END;
    let start = PhysAddr::new(kernel_end).ceil().start_addr().as_usize();
    let end = PhysAddr::new(memory_end).floor().start_addr().as_usize();
    info!("frame: 0x{:x} - 0x{:x}", start, end);
    FRAME_ALLOCATOR.lock().add_frame(start, end);
}

pub fn allocate() -> Option<PhysFrame> {
    FRAME_ALLOCATOR.lock().alloc(1).map(|addr| {
        PhysFrame::from_addr(PhysAddr::new(addr))
    })
}

pub fn deallocate(frame: PhysFrame) {
    FRAME_ALLOCATOR.lock().dealloc(frame.start_addr().as_usize(), 1);
}

pub fn allocate_contiguous(count: usize) -> Option<Vec<PhysFrame>> {
    let addr = FRAME_ALLOCATOR.lock().alloc(count)?;
    let start = PhysAddr::new(addr);
    let frames: Vec<_> = (0..count)
        .map(|i| PhysFrame::from_addr(PhysAddr::new(start.as_usize() + i * config::PAGE_SIZE)))
        .collect();
    Some(frames)
}

pub fn free_pages() -> usize {
    0 // stats API changed in 0.9
}
