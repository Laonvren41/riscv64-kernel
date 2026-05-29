//! Kernel heap allocator
//!
//! Provides dynamic memory allocation for the kernel using a buddy allocator.

use crate::config;
use buddy_system_allocator::LockedHeap;
use lazy_static::lazy_static;

/// Global kernel heap allocator (locked)
///
/// Uses a buddy system allocator for efficient allocation/deallocation.
lazy_static! {
    pub static ref KERNEL_HEAP: LockedHeap<32> = LockedHeap::new();
}

/// Initialize the kernel heap
pub fn init() {
    extern "C" {
        fn ekernel();
    }

    let heap_start = ekernel as usize;
    let heap_size = config::KERNEL_HEAP_SIZE;

    // Ensure heap region is page-aligned
    let heap_start = (heap_start + config::PAGE_SIZE - 1) & !(config::PAGE_SIZE - 1);

    info!(
        "[heap] Initializing kernel heap: 0x{:x} - 0x{:x} ({} MiB)",
        heap_start,
        heap_start + heap_size,
        heap_size / (1024 * 1024)
    );

    unsafe {
        KERNEL_HEAP.lock().init(heap_start as *mut u8, heap_size);
    }
}

/// Allocate memory from the kernel heap (for use with alloc crate)
#[alloc_error_handler]
fn alloc_error_handler(layout: alloc::alloc::Layout) -> ! {
    panic!("kernel heap allocation error: {:?}", layout);
}
