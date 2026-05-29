//! Sv39 page table management for RISC-V 64-bit
//!
//! Implements 3-level page table traversal, mapping/unmapping,
//! and address translation for Sv39 virtual memory.

use crate::config;
use crate::mm::address::*;
use crate::mm::frame::{self, PhysFrame};
use crate::mm::MemPerms;
use alloc::vec::Vec;
use core::ptr;
use lazy_static::lazy_static;

/// Page table entry flags (RISC-V Sv39)
pub const PTE_V: usize = 1 << 0;     // Valid
pub const PTE_R: usize = 1 << 1;     // Readable
pub const PTE_W: usize = 1 << 2;     // Writable
pub const PTE_X: usize = 1 << 3;     // Executable
pub const PTE_U: usize = 1 << 4;     // User accessible
pub const PTE_G: usize = 1 << 5;     // Global
pub const PTE_A: usize = 1 << 6;     // Accessed
pub const PTE_D: usize = 1 << 7;     // Dirty

/// Page table entry mask
const PTE_PPN_MASK: usize = 0x003F_FFFF_FFFF_FC00;

/// Number of entries per page table level
const PT_ENTRIES: usize = 512;

/// Page table structure
pub struct PageTable {
    /// Physical frame containing the root page table
    root_frame: PhysFrame,
}

/// Global kernel page table
lazy_static! {
    static ref KERNEL_PAGE_TABLE: spin::Mutex<Option<PageTable>> = spin::Mutex::new(None);
}

impl PageTable {
    /// Create a new empty page table
    pub fn new() -> Option<Self> {
        let frame = frame::allocate()?;
        // Clear the page table
        unsafe {
            ptr::write_bytes(frame.start_addr().as_mut_ptr::<u8>(), 0, config::PAGE_SIZE);
        }
        Some(Self { root_frame: frame })
    }

    /// Get the root frame
    pub fn root_frame(&self) -> PhysFrame {
        self.root_frame
    }

    /// Get the SATP register value for this page table
    pub fn satp(&self) -> usize {
        // Sv39 mode: 8 << 60 | PPN
        (8usize << 60) | self.root_frame.as_ppn_usize()
    }

    /// Map a virtual page to a physical frame
    pub fn map(&self, vaddr: usize, frame: PhysFrame, perms: MemPerms) -> crate::mm::Result<()> {
        let vpn = VirtAddr::new(vaddr).floor();
        let indices = vpn.indices();

        let mut cur_ppn = self.root_frame.ppn();

        for (level, &idx) in indices.iter().enumerate() {
            let entry_addr = cur_ppn.start_addr().as_mut_ptr::<usize>().add(idx);

            if level == 2 {
                // Leaf level
                if unsafe { *entry_addr } & PTE_V != 0 {
                    return Err(crate::mm::MmError::AlreadyAllocated);
                }

                let mut pte = (frame.as_ppn_usize() << 10) & PTE_PPN_MASK;
                pte |= PTE_V | PTE_A | PTE_D;
                if perms.readable { pte |= PTE_R; }
                if perms.writable { pte |= PTE_W; }
                if perms.executable { pte |= PTE_X; }
                if perms.user_accessible { pte |= PTE_U; }

                unsafe { *entry_addr = pte; }
                break;
            } else {
                // Intermediate level
                if unsafe { *entry_addr } & PTE_V == 0 {
                    // Allocate a new page table for this level
                    let new_frame = frame::allocate()
                        .ok_or(crate::mm::MmError::OutOfMemory)?;
                    unsafe {
                        ptr::write_bytes(
                            new_frame.start_addr().as_mut_ptr::<u8>(),
                            0,
                            config::PAGE_SIZE,
                        );
                        *entry_addr = (new_frame.as_ppn_usize() << 10) & PTE_PPN_MASK;
                        *entry_addr |= PTE_V;
                    }
                    cur_ppn = new_frame.ppn();
                } else {
                    // Follow existing entry
                    let ppn = PhysPageNum::new((*entry_addr & PTE_PPN_MASK) >> 10);
                    cur_ppn = ppn;
                }
            }
        }

        // Flush TLB for this address
        unsafe {
            riscv::asm::sfence_vma(0, vaddr);
        }

        Ok(())
    }

    /// Unmap a virtual page
    pub fn unmap(&self, vaddr: usize) {
        let vpn = VirtAddr::new(vaddr).floor();
        let indices = vpn.indices();

        let mut cur_ppn = self.root_frame.ppn();
        let mut pt_frames: [Option<PhysFrame>; 3] = [None, None, None];

        for (level, &idx) in indices.iter().enumerate() {
            let entry_addr = cur_ppn.start_addr().as_mut_ptr::<usize>().add(idx);

            if unsafe { *entry_addr } & PTE_V == 0 {
                // Not mapped
                return;
            }

            if level == 2 {
                // Leaf level - clear the entry
                let old_pte = unsafe { *entry_addr };
                unsafe { *entry_addr = 0; }

                // Free the physical frame that was mapped here
                let ppn = PhysPageNum::new((old_pte & PTE_PPN_MASK) >> 10);
                frame::deallocate(PhysFrame::new(ppn));

                break;
            } else {
                pt_frames[level] = Some(PhysFrame::new(cur_ppn));
                let ppn = PhysPageNum::new((unsafe { *entry_addr } & PTE_PPN_MASK) >> 10);
                cur_ppn = ppn;
            }
        }

        // Check if intermediate page tables are now empty and free them
        // (Simplified: we don't free intermediate tables to keep it simpler)

        // Flush TLB
        unsafe {
            riscv::asm::sfence_vma(0, vaddr);
        }
    }

    /// Translate a virtual address to physical address
    pub fn translate(&self, vaddr: usize) -> Option<usize> {
        let vpn = VirtAddr::new(vaddr).floor();
        let indices = vpn.indices();
        let offset = vaddr % config::PAGE_SIZE;

        let mut cur_ppn = self.root_frame.ppn();

        for (level, &idx) in indices.iter().enumerate() {
            let entry_addr = cur_ppn.start_addr().as_ptr::<usize>().add(idx);

            if unsafe { *entry_addr } & PTE_V == 0 {
                return None;
            }

            if level == 2 {
                let ppn = PhysPageNum::new((unsafe { *entry_addr } & PTE_PPN_MASK) >> 10);
                return Some(ppn.start_addr().as_usize() + offset);
            } else {
                let ppn = PhysPageNum::new((unsafe { *entry_addr } & PTE_PPN_MASK) >> 10);
                cur_ppn = ppn;
            }
        }

        None
    }

    /// Copy page table entries (used for fork)
    pub fn copy_from(&self, src: &PageTable, src_vaddr_start: usize, size: usize) -> crate::mm::Result<()> {
        for vaddr in (src_vaddr_start..src_vaddr_start + size).step_by(config::PAGE_SIZE) {
            if let Some(phys) = src.translate(vaddr) {
                let new_frame = frame::allocate()
                    .ok_or(crate::mm::MmError::OutOfMemory)?;

                // Copy page contents
                unsafe {
                    let src_ptr = phys as *const u8;
                    let dst_ptr = new_frame.start_addr().as_mut_ptr::<u8>();
                    ptr::copy_nonoverlapping(src_ptr, dst_ptr, config::PAGE_SIZE);
                }

                // Get permissions from source
                let perms = src.get_permissions(vaddr)
                    .unwrap_or(MemPerms::user_rw());
                self.map(vaddr, new_frame, perms)?;
            }
        }
        Ok(())
    }

    /// Get page permissions at a virtual address
    pub fn get_permissions(&self, vaddr: usize) -> Option<MemPerms> {
        let vpn = VirtAddr::new(vaddr).floor();
        let indices = vpn.indices();
        let mut cur_ppn = self.root_frame.ppn();

        for (level, &idx) in indices.iter().enumerate() {
            let entry_addr = cur_ppn.start_addr().as_ptr::<usize>().add(idx);
            let pte = unsafe { *entry_addr };

            if pte & PTE_V == 0 {
                return None;
            }

            if level == 2 {
                return Some(MemPerms {
                    readable: pte & PTE_R != 0,
                    writable: pte & PTE_W != 0,
                    executable: pte & PTE_X != 0,
                    user_accessible: pte & PTE_U != 0,
                });
            } else {
                let ppn = PhysPageNum::new((pte & PTE_PPN_MASK) >> 10);
                cur_ppn = ppn;
            }
        }

        None
    }

    /// Map a contiguous virtual address range to physical frames
    pub fn map_region(
        &self,
        vaddr_start: usize,
        frames: &[PhysFrame],
        perms: MemPerms,
    ) -> crate::mm::Result<()> {
        for (i, frame) in frames.iter().enumerate() {
            self.map(vaddr_start + i * config::PAGE_SIZE, *frame, perms)?;
        }
        Ok(())
    }
}

/// Get the global kernel page table (initialized during boot)
pub fn kernel_page_table() -> &'static PageTable {
    KERNEL_PAGE_TABLE.lock().as_ref().expect("Kernel page table not initialized!")
}

/// Initialize the kernel page table
pub fn init_kernel_page_table(pt: PageTable) {
    *KERNEL_PAGE_TABLE.lock() = Some(pt);
}

/// Activate a page table (set satp and flush TLB)
pub fn activate(pt: &PageTable) {
    let satp = pt.satp();
    unsafe {
        riscv::register::satp::write(satp);
        riscv::asm::sfence_vma_all();
    }
}
