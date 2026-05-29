//! In-memory file system (ramfs)
//!
//! A simple RAM-based file system used as the root file system.
//! Provides basic file and directory operations entirely in memory.

use crate::fs::vfs::{DirEntry, FileSystem, Inode, InodeType, OpenFlags};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use spin::Mutex;

/// In-memory inode implementation
struct RamInode {
    /// Inode metadata
    typ: InodeType,
    /// File content (for regular files)
    data: Mutex<Vec<u8>>,
    /// Directory entries (for directories)
    children: Mutex<BTreeMap<String, Arc<RamInode>>>,
    /// File size
    size: Mutex<usize>,
    /// Permission mode
    mode: usize,
    /// Device major/minor (for device files)
    major: usize,
    minor: usize,
}

/// RAM file system
pub struct RamFs {
    root: Arc<RamInode>,
}

impl RamFs {
    pub fn new() -> Self {
        Self {
            root: Arc::new(RamInode::new_dir(0o755)),
        }
    }
}

impl FileSystem for RamFs {
    fn root_inode(&self) -> Arc<dyn Inode> {
        self.root.clone()
    }

    fn name(&self) -> &str {
        "ramfs"
    }
}

impl RamInode {
    fn new_dir(mode: usize) -> Self {
        Self {
            typ: InodeType::Directory,
            data: Mutex::new(Vec::new()),
            children: Mutex::new(BTreeMap::new()),
            size: Mutex::new(0),
            mode,
            major: 0,
            minor: 0,
        }
    }

    fn new_file(mode: usize) -> Self {
        Self {
            typ: InodeType::File,
            data: Mutex::new(Vec::new()),
            children: Mutex::new(BTreeMap::new()),
            size: Mutex::new(0),
            mode,
            major: 0,
            minor: 0,
        }
    }

    fn new_device(typ: InodeType, major: usize, minor: usize) -> Self {
        Self {
            typ,
            data: Mutex::new(Vec::new()),
            children: Mutex::new(BTreeMap::new()),
            size: Mutex::new(0),
            mode: 0o644,
            major,
            minor,
        }
    }

    /// Resolve a path relative to this inode
    fn resolve_path(&self, path: &str) -> Option<Arc<RamInode>> {
        let path = path.trim_matches('/');
        if path.is_empty() {
            return None; // Current node
        }

        let components: Vec<&str> = path.split('/').collect();
        let mut current: Arc<RamInode> = self.to_owned_arc();

        for component in components {
            if component.is_empty() || component == "." {
                continue;
            }
            if component == ".." {
                // Parent traversal not implemented in simple ramfs
                continue;
            }

            let children = current.children.lock();
            match children.get(component) {
                Some(child) => {
                    current = child.clone();
                }
                None => return None,
            }
        }

        Some(current)
    }

    // Helper to get Arc<Self> from &self (only works when self is already in an Arc)
    fn to_owned_arc(&self) -> Arc<RamInode> {
        // This is a workaround - in practice, RamInode is always behind Arc
        // and we'd use a different pattern. For now, we assume the caller handles this.
        unreachable!("RamInode::to_owned_arc called outside of Arc context")
    }
}

impl Inode for RamInode {
    fn size(&self) -> usize {
        *self.size.lock()
    }

    fn inode_type(&self) -> InodeType {
        self.typ
    }

    fn read_at(&self, offset: usize, buf: *mut u8, count: usize) -> usize {
        if self.typ != InodeType::File {
            return 0;
        }

        let data = self.data.lock();
        let file_size = data.len();
        if offset >= file_size {
            return 0;
        }

        let read_len = count.min(file_size - offset);
        unsafe {
            let src = data.as_ptr().add(offset);
            core::ptr::copy_nonoverlapping(src, buf, read_len);
        }
        read_len
    }

    fn write_at(&self, offset: usize, buf: *const u8, count: usize) -> usize {
        if self.typ != InodeType::File {
            return 0;
        }

        let mut data = self.data.lock();

        // Extend file if necessary
        let required_size = offset + count;
        if required_size > data.len() {
            data.resize(required_size, 0);
        }

        unsafe {
            let dst = data.as_mut_ptr().add(offset);
            core::ptr::copy_nonoverlapping(buf, dst, count);
        }

        *self.size.lock() = data.len();
        count
    }

    fn mkdir(&self, name: &str, mode: usize) -> Result<(), ()> {
        if self.typ != InodeType::Directory {
            return Err(());
        }

        let mut children = self.children.lock();
        if children.contains_key(name) {
            return Err(()); // Already exists
        }

        children.insert(name.to_string(), Arc::new(RamInode::new_dir(mode)));
        Ok(())
    }

    fn rmdir(&self, name: &str) -> Result<(), ()> {
        if self.typ != InodeType::Directory {
            return Err(());
        }

        let mut children = self.children.lock();
        let child = children.get(name).ok_or(())?;
        if child.typ != InodeType::Directory {
            return Err(()); // Not a directory
        }
        if !child.children.lock().is_empty() {
            return Err(()); // Directory not empty
        }

        children.remove(name);
        Ok(())
    }

    fn unlink(&self, name: &str) -> Result<(), ()> {
        if self.typ != InodeType::Directory {
            return Err(());
        }

        let mut children = self.children.lock();
        children.remove(name).ok_or(())?;
        Ok(())
    }

    fn mknod(&self, name: &str, typ: InodeType, major: usize, minor: usize) -> Result<(), ()> {
        if self.typ != InodeType::Directory {
            return Err(());
        }

        let mut children = self.children.lock();
        if children.contains_key(name) {
            return Err(());
        }

        children.insert(
            name.to_string(),
            Arc::new(RamInode::new_device(typ, major, minor)),
        );
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<Arc<dyn Inode>> {
        if self.typ != InodeType::Directory {
            return None;
        }

        // Handle root path
        let name = name.trim_matches('/');
        if name.is_empty() {
            return None; // Can't look up self without Arc to self
        }

        let components: Vec<&str> = name.split('/').filter(|c| !c.is_empty()).collect();
        let children = self.children.lock();

        if components.is_empty() {
            return None;
        }

        match children.get(components[0]) {
            Some(child) => {
                if components.len() == 1 {
                    Some(child.clone() as Arc<dyn Inode>)
                } else {
                    // Recursively look up
                    let remaining = components[1..].join("/");
                    child.lookup(&remaining)
                }
            }
            None => None,
        }
    }

    fn open(&self, _flags: OpenFlags) -> Result<Arc<dyn Inode>, ()> {
        // In ramfs, opening just returns a clone
        // We can't implement this properly without self being in an Arc
        Err(())
    }

    fn close(&self) {
        // Nothing to do for ramfs
    }
}
