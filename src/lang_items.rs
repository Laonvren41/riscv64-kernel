//! Language items and panic handler for no_std environment

use crate::sbi;
use core::alloc::Layout;
use core::panic::PanicInfo;

/// Panic handler - called when the kernel encounters an unrecoverable error
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    if let Some(location) = info.location() {
        error!(
            "[kernel] PANIC at {}:{}:{}",
            location.file(),
            location.line(),
            location.column()
        );
    }
    if let Some(message) = info.message() {
        error!("[kernel] PANIC message: {}", message);
    }
    sbi::shutdown(true);
}

/// Out-of-memory error handler for the alloc crate
#[alloc_error_handler]
fn handle_alloc_error(layout: Layout) -> ! {
    error!(
        "[kernel] Allocation error: size={} align={}",
        layout.size(),
        layout.align()
    );
    sbi::shutdown(true);
}
