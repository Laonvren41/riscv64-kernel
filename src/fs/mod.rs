// 文件系统模块

pub mod pipe;
pub mod ramfs;
pub mod vfs;

use crate::config;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use lazy_static::lazy_static;
use spin::Mutex;
use vfs::{Inode, InodeType, OpenFlags};

// 打开文件的句柄
#[derive(Clone)]
pub struct FileTable {
    fds: BTreeMap<usize, Arc<Mutex<FileHandle>>>,
    next_fd: usize,
}

pub struct FileHandle {
    pub inode: Arc<dyn Inode>,
    pub offset: usize,
    pub flags: OpenFlags,
}

lazy_static! {
    static ref ROOT_FS: Mutex<Option<Arc<dyn Inode>>> = Mutex::new(None);
}

pub fn init() {
    info!("fs init...");
    let ram = ramfs::RamFs::new();
    let root = ram.root_inode();
    let _ = root.mkdir("bin", 0o755);
    let _ = root.mkdir("dev", 0o755);
    let _ = root.mkdir("tmp", 0o755);
    let _ = root.mknod("dev/stdin", InodeType::CharDevice, 0, 0);
    let _ = root.mknod("dev/stdout", InodeType::CharDevice, 1, 0);
    *ROOT_FS.lock() = Some(root);
    info!("fs init done");
}

impl FileTable {
    pub fn new() -> Self {
        let mut fds = BTreeMap::new();
        // stdin/stdout/stderr
        fds.insert(0, Arc::new(Mutex::new(FileHandle {
            inode: Arc::new(StdioInode { fd: 0 }), offset: 0, flags: OpenFlags::RDONLY })));
        fds.insert(1, Arc::new(Mutex::new(FileHandle {
            inode: Arc::new(StdioInode { fd: 1 }), offset: 0, flags: OpenFlags::WRONLY })));
        fds.insert(2, Arc::new(Mutex::new(FileHandle {
            inode: Arc::new(StdioInode { fd: 2 }), offset: 0, flags: OpenFlags::WRONLY })));
        Self { fds, next_fd: 3 }
    }

    pub fn alloc_fd(&mut self) -> usize {
        let fd = self.next_fd; self.next_fd += 1; fd
    }

    pub fn insert(&mut self, fd: usize, h: FileHandle) {
        self.fds.insert(fd, Arc::new(Mutex::new(h)));
    }

    pub fn get(&self, fd: usize) -> Option<Arc<Mutex<FileHandle>>> {
        self.fds.get(&fd).cloned()
    }

    pub fn remove(&mut self, fd: usize) -> Option<Arc<Mutex<FileHandle>>> {
        self.fds.remove(&fd)
    }

    pub fn dup(&mut self, fd: usize) -> isize {
        if let Some(h) = self.get(fd) {
            let new = self.alloc_fd();
            self.fds.insert(new, h);
            new as isize
        } else { -1 }
    }
}

// --- 文件系统API ---

pub fn read(fd: usize, buf: *mut u8, count: usize) -> isize {
    if buf.is_null() { return 0; }
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let p = p.lock();
    let h = match p.file_table.get(fd) { Some(h) => h, None => return -1 };
    let mut h = h.lock();
    let n = h.inode.read_at(h.offset, buf, count);
    h.offset += n;
    n as isize
}

pub fn write(fd: usize, buf: *const u8, count: usize) -> isize {
    if buf.is_null() { return 0; }
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let p = p.lock();
    let h = match p.file_table.get(fd) { Some(h) => h, None => return -1 };
    let mut h = h.lock();
    let n = h.inode.write_at(h.offset, buf, count);
    h.offset += n;
    n as isize
}

pub fn open(path: *const u8, _flags: usize) -> isize {
    let s = match read_user_path(path) { Some(s) => s, None => return -1 };
    let root = ROOT_FS.lock();
    let root = root.as_ref().unwrap();
    match root.lookup(&s) {
        Some(inode) => {
            let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
            let mut p = p.lock();
            let fd = p.file_table.alloc_fd();
            p.file_table.insert(fd, FileHandle { inode, offset: 0, flags: OpenFlags::RDWR });
            fd as isize
        }
        None => -1,
    }
}

pub fn close(fd: usize) -> isize {
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let mut p = p.lock();
    if p.file_table.remove(fd).is_some() { 0 } else { -1 }
}

pub fn pipe(pipe_fd: *mut u32) -> isize {
    if pipe_fd.is_null() { return -1; }
    let (r, w) = pipe::create_pipe();
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let mut p = p.lock();
    let rf = p.file_table.alloc_fd();
    let wf = p.file_table.alloc_fd();
    p.file_table.insert(rf, r);
    p.file_table.insert(wf, w);
    unsafe { *pipe_fd = rf as u32; *pipe_fd.add(1) = wf as u32; }
    0
}

pub fn dup(fd: usize) -> isize {
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let mut p = p.lock();
    p.file_table.dup(fd)
}

pub fn lseek(fd: usize, offset: i64, whence: usize) -> isize {
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let p = p.lock();
    let h = match p.file_table.get(fd) { Some(h) => h, None => return -1 };
    let mut h = h.lock();
    h.offset = match whence {
        0 => offset as usize,
        1 => h.offset.wrapping_add(offset as usize),
        2 => h.inode.size().wrapping_add(offset as usize),
        _ => return -1,
    };
    h.offset as isize
}

pub fn mkdir(path: *const u8, _mode: usize) -> isize {
    let s = match read_user_path(path) { Some(s) => s, None => return -1 };
    let root = ROOT_FS.lock();
    root.as_ref().unwrap().mkdir(&s, 0o755).map(|_| 0).unwrap_or(-1)
}

pub fn rmdir(path: *const u8) -> isize {
    let s = match read_user_path(path) { Some(s) => s, None => return -1 };
    let root = ROOT_FS.lock();
    root.as_ref().unwrap().rmdir(&s).map(|_| 0).unwrap_or(-1)
}

pub fn unlink(path: *const u8) -> isize {
    let s = match read_user_path(path) { Some(s) => s, None => return -1 };
    let root = ROOT_FS.lock();
    root.as_ref().unwrap().unlink(&s).map(|_| 0).unwrap_or(-1)
}

pub fn fstat(fd: usize, _stat: *mut u8) -> isize {
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let p = p.lock();
    if p.file_table.get(fd).is_some() { 0 } else { -1 }
}

pub fn getcwd(buf: *mut u8, size: usize) -> isize {
    if buf.is_null() { return -1; }
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    let p = p.lock();
    let b = p.cwd.as_bytes();
    let len = b.len().min(size - 1);
    unsafe { for i in 0..len { *buf.add(i) = b[i]; } *buf.add(len) = 0; }
    len as isize
}

pub fn chdir(path: *const u8) -> isize {
    let s = match read_user_path(path) { Some(s) => s, None => return -1 };
    let p = match crate::task::current_process() { Some(p) => p, None => return -1 };
    p.lock().cwd = s;
    0
}

pub fn read_file(path: &str) -> Result<Vec<u8>, ()> {
    let root = ROOT_FS.lock();
    let root = root.as_ref().ok_or(())?;
    let inode = root.lookup(path).ok_or(())?;
    let size = inode.size();
    let mut buf = vec![0u8; size];
    inode.read_at(0, buf.as_mut_ptr(), size);
    Ok(buf)
}

fn read_user_path(ptr: *const u8) -> Option<String> {
    if ptr.is_null() { return None; }
    let mut v = Vec::new();
    for i in 0..config::MAX_PATH_LEN {
        unsafe { let b = ptr.add(i).read_volatile(); if b == 0 { break; } v.push(b); }
    }
    String::from_utf8(v).ok()
}

// stdin/stdout用的inode
struct StdioInode { fd: usize }
impl Inode for StdioInode {
    fn size(&self) -> usize { 0 }
    fn inode_type(&self) -> InodeType { InodeType::CharDevice }
    fn read_at(&self, _o: usize, buf: *mut u8, count: usize) -> usize {
        if self.fd == 0 { crate::driver::uart::read(buf, count) } else { 0 }
    }
    fn write_at(&self, _o: usize, buf: *const u8, count: usize) -> usize {
        if self.fd == 1 || self.fd == 2 { crate::driver::uart::write(buf, count) } else { 0 }
    }
    fn mkdir(&self, _n: &str, _m: usize) -> Result<(), ()> { Err(()) }
    fn rmdir(&self, _n: &str) -> Result<(), ()> { Err(()) }
    fn unlink(&self, _n: &str) -> Result<(), ()> { Err(()) }
    fn mknod(&self, _n: &str, _t: InodeType, _ma: usize, _mi: usize) -> Result<(), ()> { Err(()) }
    fn lookup(&self, _n: &str) -> Option<Arc<dyn Inode>> { None }
    fn open(&self, _f: OpenFlags) -> Result<Arc<dyn Inode>, ()> { Err(()) }
    fn close(&self) {}
}
