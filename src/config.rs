//! Kernel configuration constants

/// Physical memory layout
pub const PHYSICAL_MEMORY_OFFSET: usize = 0xffff_ffff_8000_0000;
pub const KERNEL_HEAP_SIZE: usize = 64 * 1024 * 1024; // 64 MiB
pub const USER_STACK_SIZE: usize = 2 * 1024 * 1024; // 2 MiB
pub const KERNEL_STACK_SIZE: usize = 256 * 1024; // 256 KiB

/// Base address of kernel image (from linker script)
pub const KERNEL_BASE_ADDRESS: usize = 0x80200000;

/// Memory regions
pub const MEMORY_END: usize = 0x88000000; // 128 MiB for QEMU virt

/// Page size (4 KiB for Sv39)
pub const PAGE_SIZE: usize = 4096;
pub const PAGE_SIZE_BITS: usize = 12;

/// Maximum number of CPUs supported
pub const MAX_CPU_NUM: usize = 8;

/// Maximum number of processes
pub const MAX_PROCESSES: usize = 128;

/// Maximum number of file descriptors per process
pub const MAX_FD: usize = 256;

/// Maximum number of open files system-wide
pub const MAX_FILES: usize = 1024;

/// Maximum path length
pub const MAX_PATH_LEN: usize = 256;

/// Maximum filename length
pub const MAX_FILENAME_LEN: usize = 128;

/// Time slice for round-robin scheduling (in ms)
pub const TIME_SLICE_MS: usize = 10;

/// Clock frequency (QEMU virt: 10 MHz)
pub const CLOCK_FREQ: usize = 10_000_000;

/// Number of timer ticks per time slice
pub const TICKS_PER_SLICE: usize = CLOCK_FREQ / (1000 / TIME_SLICE_MS);
