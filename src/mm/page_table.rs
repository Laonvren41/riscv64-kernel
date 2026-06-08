// Sv39页表管理

use crate::config;
use crate::mm::address::*;
use crate::mm::frame::{self, PhysFrame};
use crate::mm::MemPerms;
use alloc::vec::Vec;
use lazy_static::lazy_static;

pub const PTE_V: usize = 1 << 0;
pub const PTE_R: usize = 1 << 1;
pub const PTE_W: usize = 1 << 2;
pub const PTE_X: usize = 1 << 3;
pub const PTE_U: usize = 1 << 4;
pub const PTE_A: usize = 1 << 6;
pub const PTE_D: usize = 1 << 7;
const PTE_PPN_MASK: usize = 0x003F_FFFF_FFFF_FC00;

pub struct PageTable {
    root_frame: PhysFrame,
}

lazy_static! {
    static ref KERNEL_PAGE_TABLE: spin::Mutex<Option<PageTable>> = spin::Mutex::new(None);
}

#[derive(Debug)]
pub enum Error { OutOfMemory, AlreadyAllocated, MapFailed }

impl PageTable {
    pub fn new() -> Option<Self> {
        let frame = frame::allocate()?;
        unsafe { core::ptr::write_bytes(frame.start_addr().as_mut_ptr::<u8>(), 0, config::PAGE_SIZE); }
        Some(Self { root_frame: frame })
    }

    pub fn root_frame(&self) -> PhysFrame { self.root_frame }
    pub fn satp(&self) -> usize { (8usize << 60) | self.root_frame.as_ppn_usize() }

    pub fn map(&self, vaddr: usize, frame: PhysFrame, perms: MemPerms) -> Result<(), Error> {
        let vpn = VirtAddr::new(vaddr).floor();
        let idx = vpn.indices();
        let mut cur_ppn = self.root_frame.ppn();

        for level in 0..3 {
            let entry_ptr = unsafe { cur_ppn.start_addr().as_mut_ptr::<usize>().add(idx[level]) };

            if level == 2 {
                // 叶子节点
                if unsafe { *entry_ptr } & PTE_V != 0 { return Err(Error::AlreadyAllocated); }
                let mut pte = (frame.as_ppn_usize() << 10) & PTE_PPN_MASK;
                pte |= PTE_V | PTE_A | PTE_D;
                if perms.readable { pte |= PTE_R; }
                if perms.writable { pte |= PTE_W; }
                if perms.executable { pte |= PTE_X; }
                if perms.user_accessible { pte |= PTE_U; }
                unsafe { *entry_ptr = pte; }
                break;
            } else {
                // 中间节点
                if unsafe { *entry_ptr } & PTE_V == 0 {
                    let new_frame = frame::allocate().ok_or(Error::OutOfMemory)?;
                    unsafe {
                        core::ptr::write_bytes(new_frame.start_addr().as_mut_ptr::<u8>(), 0, config::PAGE_SIZE);
                        *entry_ptr = (new_frame.as_ppn_usize() << 10) & PTE_PPN_MASK | PTE_V;
                    }
                    cur_ppn = new_frame.ppn();
                } else {
                    cur_ppn = PhysPageNum::new((unsafe { *entry_ptr } & PTE_PPN_MASK) >> 10);
                }
            }
        }
        unsafe { riscv::asm::sfence_vma(0, vaddr); }
        Ok(())
    }

    pub fn unmap(&self, vaddr: usize) {
        let vpn = VirtAddr::new(vaddr).floor();
        let idx = vpn.indices();
        let mut cur_ppn = self.root_frame.ppn();

        for level in 0..3 {
            let entry_ptr = unsafe { cur_ppn.start_addr().as_mut_ptr::<usize>().add(idx[level]) };
            if unsafe { *entry_ptr } & PTE_V == 0 { return; }
            if level == 2 {
                let old = unsafe { *entry_ptr };
                unsafe { *entry_ptr = 0; }
                let ppn = PhysPageNum::new((old & PTE_PPN_MASK) >> 10);
                frame::deallocate(PhysFrame::new(ppn));
                break;
            }
            cur_ppn = PhysPageNum::new((unsafe { *entry_ptr } & PTE_PPN_MASK) >> 10);
        }
        unsafe { riscv::asm::sfence_vma(0, vaddr); }
    }

    pub fn translate(&self, vaddr: usize) -> Option<usize> {
        let vpn = VirtAddr::new(vaddr).floor();
        let idx = vpn.indices();
        let offset = vaddr % config::PAGE_SIZE;
        let mut cur_ppn = self.root_frame.ppn();

        for level in 0..3 {
            let entry_ptr = unsafe { cur_ppn.start_addr().as_ptr::<usize>().add(idx[level]) };
            if unsafe { *entry_ptr } & PTE_V == 0 { return None; }
            if level == 2 {
                let ppn = PhysPageNum::new((unsafe { *entry_ptr } & PTE_PPN_MASK) >> 10);
                return Some(ppn.start_addr().as_usize() + offset);
            }
            cur_ppn = PhysPageNum::new((unsafe { *entry_ptr } & PTE_PPN_MASK) >> 10);
        }
        None
    }

    pub fn copy_from(&self, src: &PageTable, start: usize, size: usize) -> Result<(), Error> {
        for vaddr in (start..start + size).step_by(config::PAGE_SIZE) {
            if let Some(phys) = src.translate(vaddr) {
                let new_frame = frame::allocate().ok_or(Error::OutOfMemory)?;
                unsafe {
                    core::ptr::copy_nonoverlapping(phys as *const u8, new_frame.start_addr().as_mut_ptr::<u8>(), config::PAGE_SIZE);
                }
                self.map(vaddr, new_frame, MemPerms::user_rw())?;
            }
        }
        Ok(())
    }
}

pub fn init_kernel_page_table(pt: PageTable) {
    *KERNEL_PAGE_TABLE.lock() = Some(pt);
}

// 检查地址是否已映射
pub fn is_mapped(pt: &PageTable, vaddr: usize) -> bool {
    pt.translate(vaddr).is_some()
}

pub fn activate(pt: &PageTable) {
    unsafe {
        riscv::register::satp::write(pt.satp());
        riscv::asm::sfence_vma_all();
    }
}
