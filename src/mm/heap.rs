// 内核堆分配器

use crate::config;
use buddy_system_allocator::LockedHeap;
use lazy_static::lazy_static;

#[global_allocator]
static HEAP_ALLOCATOR: LockedHeap<32> = LockedHeap::empty();

lazy_static! {
    pub static ref KERNEL_HEAP: LockedHeap<32> = LockedHeap::empty();
}

pub fn init() {
    extern "C" { fn ekernel(); }
    let heap_start = (ekernel as usize + config::PAGE_SIZE - 1) & !(config::PAGE_SIZE - 1);
    info!("heap: 0x{:x}, {}MiB", heap_start, config::KERNEL_HEAP_SIZE / 1048576);
    unsafe { HEAP_ALLOCATOR.lock().init(heap_start, config::KERNEL_HEAP_SIZE); }
}
