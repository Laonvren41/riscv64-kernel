//! Virtual and physical address types
//!
//! Provides strong types for virtual addresses, physical addresses,
//! and page-aligned addresses to prevent errors.

use crate::config;

/// A physical address
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysAddr(pub usize);

/// A virtual address
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VirtAddr(pub usize);

/// A page-aligned virtual address
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VirtPageNum(pub usize);

/// A page-aligned physical address (Physical Page Number)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysPageNum(pub usize);

impl PhysAddr {
    /// Create a new physical address
    pub const fn new(addr: usize) -> Self {
        Self(addr)
    }

    /// Create from a raw pointer
    pub fn from_ptr<T>(ptr: *const T) -> Self {
        Self(ptr as usize)
    }

    /// Get the raw address value
    pub fn as_usize(&self) -> usize {
        self.0
    }

    /// Get as a raw pointer
    pub fn as_ptr<T>(&self) -> *const T {
        self.0 as *const T
    }

    /// Get as a mutable raw pointer
    pub fn as_mut_ptr<T>(&self) -> *mut T {
        self.0 as *mut T
    }

    /// Align down to page boundary
    pub fn floor(&self) -> PhysPageNum {
        PhysPageNum(self.0 / config::PAGE_SIZE)
    }

    /// Align up to page boundary
    pub fn ceil(&self) -> PhysPageNum {
        PhysPageNum((self.0 + config::PAGE_SIZE - 1) / config::PAGE_SIZE)
    }

    /// Add an offset (checked)
    pub fn add(&self, offset: usize) -> Option<Self> {
        self.0.checked_add(offset).map(Self)
    }
}

impl VirtAddr {
    /// Create a new virtual address
    pub const fn new(addr: usize) -> Self {
        Self(addr)
    }

    /// Get the raw address value
    pub fn as_usize(&self) -> usize {
        self.0
    }

    /// Get the page number (floor to page boundary)
    pub fn floor(&self) -> VirtPageNum {
        VirtPageNum(self.0 / config::PAGE_SIZE)
    }

    /// Get the page number (ceil to page boundary)
    pub fn ceil(&self) -> VirtPageNum {
        VirtPageNum((self.0 + config::PAGE_SIZE - 1) / config::PAGE_SIZE)
    }

    /// Get page offset
    pub fn offset(&self) -> usize {
        self.0 % config::PAGE_SIZE
    }

    /// Check if page-aligned
    pub fn is_aligned(&self) -> bool {
        self.0 % config::PAGE_SIZE == 0
    }

    /// Add an offset (checked)
    pub fn add(&self, offset: usize) -> Option<Self> {
        self.0.checked_add(offset).map(Self)
    }
}

impl VirtPageNum {
    /// Create a new virtual page number
    pub const fn new(vpn: usize) -> Self {
        Self(vpn)
    }

    /// Get the raw page number
    pub fn as_usize(&self) -> usize {
        self.0
    }

    /// Get the starting virtual address of this page
    pub fn start_addr(&self) -> VirtAddr {
        VirtAddr(self.0 * config::PAGE_SIZE)
    }

    /// Get the VPN indices for Sv39 page table traversal
    pub fn indices(&self) -> [usize; 3] {
        [
            (self.0 >> 18) & 0x1FF, // VPN[2]
            (self.0 >> 9) & 0x1FF,  // VPN[1]
            self.0 & 0x1FF,          // VPN[0]
        ]
    }
}

impl PhysPageNum {
    /// Create a new physical page number
    pub const fn new(ppn: usize) -> Self {
        Self(ppn)
    }

    /// Get the raw page number
    pub fn as_usize(&self) -> usize {
        self.0
    }

    /// Get the starting physical address
    pub fn start_addr(&self) -> PhysAddr {
        PhysAddr(self.0 * config::PAGE_SIZE)
    }

    /// Get the PPN indices for Sv39 page table
    pub fn indices(&self) -> [usize; 3] {
        [
            (self.0 >> 18) & 0x1FF, // PPN[2]
            (self.0 >> 9) & 0x1FF,  // PPN[1]
            self.0 & 0x1FF,          // PPN[0]
        ]
    }

    /// Create from physical address (floor to page boundary)
    pub fn from_addr(addr: PhysAddr) -> Self {
        Self(addr.0 / config::PAGE_SIZE)
    }
}
