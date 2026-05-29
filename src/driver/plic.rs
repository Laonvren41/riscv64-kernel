//! PLIC (Platform-Level Interrupt Controller) driver
//!
//! Manages external interrupts for the RISC-V platform.
//! Used for UART, disk, and other device interrupts.

/// PLIC base address for QEMU virt platform
const PLIC_BASE: usize = 0x0C00_0000;
const PLIC_PRIORITY_BASE: usize = PLIC_BASE + 0x0000;
const PLIC_PENDING_BASE: usize = PLIC_BASE + 0x1000;
const PLIC_ENABLE_BASE: usize = PLIC_BASE + 0x2000;
const PLIC_THRESHOLD: usize = PLIC_BASE + 0x200000;
const PLIC_CLAIM: usize = PLIC_BASE + 0x200004;

/// Initialize the PLIC
pub fn init() {
    // Set priority for UART interrupt (IRQ 10 on QEMU virt)
    unsafe {
        core::ptr::write_volatile((PLIC_PRIORITY_BASE + 10 * 4) as *mut u32, 1);
    }

    // Enable UART interrupt for hart 0
    unsafe {
        let enable_ptr = (PLIC_ENABLE_BASE + 0 * 0x100) as *mut u32;
        let current = core::ptr::read_volatile(enable_ptr);
        core::ptr::write_volatile(enable_ptr, current | (1 << 10));
    }

    // Set threshold to 0 (accept all interrupts)
    unsafe {
        core::ptr::write_volatile(PLIC_THRESHOLD as *mut u32, 0);
    }

    info!("[plic] PLIC initialized");
}

/// Handle external interrupts (called from trap handler)
pub fn handle_external_interrupt() {
    // Claim the interrupt
    let irq = unsafe { core::ptr::read_volatile(PLIC_CLAIM as *const u32) };

    match irq {
        10 => {
            // UART interrupt
            handle_uart_interrupt();
        }
        0 => {
            // No interrupt pending
        }
        _ => {
            warn!("[plic] Unknown external interrupt: {}", irq);
        }
    }

    // Complete the interrupt
    unsafe {
        core::ptr::write_volatile(PLIC_CLAIM as *mut u32, irq);
    }
}

/// Handle UART receive interrupt
fn handle_uart_interrupt() {
    // Read available data from UART
    // This would buffer input for stdin
    while let Some(_c) = crate::driver::uart::getchar() {
        // In a real kernel, buffer for stdin and wake up waiting readers
        break;
    }
}
