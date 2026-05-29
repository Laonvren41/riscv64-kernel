// 简单的内存文件系统

use crate::fs::vfs::{FileSystem, Inode, InodeType, OpenFlags};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use spin::Mutex;

struct RamInode {
    typ: InodeType,
    data: Mutex<Vec<u8>>,
    children: Mutex<BTreeMap<String, Arc<RamInode>>>,
}

pub struct RamFs {
    root: Arc<RamInode>,
}

impl RamFs {
    pub fn new() -> Self {
        Self { root: Arc::new(RamInode { typ: InodeType::Directory, data: Mutex::new(Vec::new()), children: Mutex::new(BTreeMap::new()) }) }
    }
}

impl FileSystem for RamFs {
    fn root_inode(&self) -> Arc<dyn Inode> { self.root.clone() }
    fn name(&self) -> &str { "ramfs" }
}

impl Inode for RamInode {
    fn size(&self) -> usize { self.data.lock().len() }
    fn inode_type(&self) -> InodeType { self.typ }

    fn read_at(&self, offset: usize, buf: *mut u8, count: usize) -> usize {
        if self.typ != InodeType::File { return 0; }
        let data = self.data.lock();
        if offset >= data.len() { return 0; }
        let len = count.min(data.len() - offset);
        unsafe { core::ptr::copy_nonoverlapping(data.as_ptr().add(offset), buf, len); }
        len
    }

    fn write_at(&self, offset: usize, buf: *const u8, count: usize) -> usize {
        if self.typ != InodeType::File { return 0; }
        let mut data = self.data.lock();
        if offset + count > data.len() { data.resize(offset + count, 0); }
        unsafe { core::ptr::copy_nonoverlapping(buf, data.as_mut_ptr().add(offset), count); }
        count
    }

    fn mkdir(&self, name: &str, _mode: usize) -> Result<(), ()> {
        if self.typ != InodeType::Directory { return Err(()); }
        let mut c = self.children.lock();
        if c.contains_key(name) { return Err(()); }
        c.insert(name.to_string(), Arc::new(RamInode { typ: InodeType::Directory, data: Mutex::new(Vec::new()), children: Mutex::new(BTreeMap::new()) }));
        Ok(())
    }

    fn rmdir(&self, name: &str) -> Result<(), ()> {
        if self.typ != InodeType::Directory { return Err(()); }
        let mut c = self.children.lock();
        let child = c.get(name).ok_or(())?;
        if child.typ != InodeType::Directory { return Err(()); }
        if !child.children.lock().is_empty() { return Err(()); }
        c.remove(name);
        Ok(())
    }

    fn unlink(&self, name: &str) -> Result<(), ()> {
        if self.typ != InodeType::Directory { return Err(()); }
        self.children.lock().remove(name).ok_or(()).map(|_| ())
    }

    fn mknod(&self, name: &str, typ: InodeType, _major: usize, _minor: usize) -> Result<(), ()> {
        if self.typ != InodeType::Directory { return Err(()); }
        let mut c = self.children.lock();
        if c.contains_key(name) { return Err(()); }
        c.insert(name.to_string(), Arc::new(RamInode { typ, data: Mutex::new(Vec::new()), children: Mutex::new(BTreeMap::new()) }));
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<Arc<dyn Inode>> {
        if self.typ != InodeType::Directory { return None; }
        let name = name.trim_matches('/');
        if name.is_empty() { return None; }
        let parts: Vec<&str> = name.split('/').collect();
        let c = self.children.lock();
        c.get(parts[0]).map(|x| x.clone() as Arc<dyn Inode>)
        // TODO: 支持多级路径查找
    }

    fn open(&self, _flags: OpenFlags) -> Result<Arc<dyn Inode>, ()> {
        // 简单实现, 直接返回自己
        Err(())
    }

    fn close(&self) {}
}
