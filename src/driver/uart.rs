//! NS16550A UART driver for QEMU virt platform
//!
//! Provides serial console input/output via memory-mapped UART registers.

use core::fmt::{self, Write};
use core::ptr;

/// UART base address for QEMU virt platform
const UART_BASE: usize = 0x1000_0000;

/// UART register offsets (NS16550A)
const UART_RBR: usize = 0; // Receiver Buffer Register (read)
const UART_THR: usize = 0; // Transmitter Holding Register (write)
const UART_DLL: usize = 0; // Divisor Latch LSB
const UART_IER: usize = 1; // Interrupt Enable Register
const UART_DLM: usize = 1; // Divisor Latch MSB
const UART_FCR: usize = 2; // FIFO Control Register
const UART_LCR: usize = 3; // Line Control Register
const UART_LSR: usize = 5; // Line Status Register

/// Line Status Register bits
const LSR_RX_READY: u8 = 1 << 0;
const LSR_TX_EMPTY: u8 = 1 << 5;

/// Initialize the UART
pub fn init() {
    // Disable interrupts (we use polling)
    write_reg(UART_IER, 0);
    // Enable FIFO
    write_reg(UART_FCR, 1);
    // Set 8N1 (8 data bits, no parity, 1 stop bit)
    write_reg(UART_LCR, 0x03);
    unsafe {
        // Set baud rate divisor (38.4k with 11.0592MHz clock)
        write_reg(UART_LCR, read_reg(UART_LCR) | 0x80); // Enable DLAB
        write_reg(UART_DLL, 0x12); // LSB divisor
        write_reg(UART_DLM, 0x00); // MSB divisor
        write_reg(UART_LCR, read_reg(UART_LCR) & !0x80); // Disable DLAB
    }
}

/// Write a single byte to UART
pub fn putchar(c: u8) {
    // Wait for transmitter to be ready
    while (read_reg(UART_LSR) & LSR_TX_EMPTY) == 0 {
        core::hint::spin_loop();
    }
    write_reg(UART_THR, c);
}

/// Read a single byte from UART (non-blocking)
pub fn getchar() -> Option<u8> {
    if (read_reg(UART_LSR) & LSR_RX_READY) != 0 {
        Some(read_reg(UART_RBR))
    } else {
        None
    }
}

/// Write a buffer to UART
pub fn write(buf: *const u8, count: usize) -> usize {
    for i in 0..count {
        unsafe {
            putchar(*buf.add(i));
        }
    }
    count
}

/// Read into a buffer from UART
pub fn read(buf: *mut u8, count: usize) -> usize {
    let mut read = 0;
    for i in 0..count {
        if let Some(c) = getchar() {
            unsafe { *buf.add(i) = c; }
            read += 1;
        } else {
            break;
        }
    }
    read
}

/// Helper: read UART register
fn read_reg(offset: usize) -> u8 {
    unsafe { ptr::read_volatile((UART_BASE + offset) as *const u8) }
}

/// Helper: write UART register
fn write_reg(offset: usize, value: u8) {
    unsafe { ptr::write_volatile((UART_BASE + offset) as *mut u8, value) }
}

/// Stdout writer for kernel printf-style logging
pub struct UartWriter;

impl Write for UartWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            if byte == b'\n' {
                putchar(b'\r');
            }
            putchar(byte);
        }
        Ok(())
    }
}

/// Print a formatted string to UART (for early boot logging)
pub fn early_print(args: fmt::Arguments) {
    let mut writer = UartWriter;
    let _ = writer.write_fmt(args);
}

// Log macros for kernel logging
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ({
        $crate::driver::uart::early_print(format_args!($($arg)*));
    });
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

// Log level macros
#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => ({
        $crate::println!("[INFO] {}", format_args!($($arg)*));
    });
}

#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => ({
        $crate::println!("[WARN] {}", format_args!($($arg)*));
    });
}

#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => ({
        $crate::println!("[ERROR] {}", format_args!($($arg)*));
    });
}

#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => ({
        $crate::println!("[DEBUG] {}", format_args!($($arg)*));
    });
}

#[macro_export]
macro_rules! trace {
    ($($arg:tt)*) => ({
        // Trace is disabled by default
        // $crate::println!("[TRACE] {}", format_args!($($arg)*));
    });
}
