//! Device driver subsystem
//!
//! Provides:
//! - UART (NS16550A) serial port driver
//! - PLIC (Platform-Level Interrupt Controller) driver
//! - VirtIO block device driver (placeholder)

pub mod plic;
pub mod uart;

/// Initialize all device drivers
pub fn init() {
    uart::init();
    plic::init();
    info!("[driver] Device drivers initialized");
}
