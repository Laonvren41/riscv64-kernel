//! File system subsystem
//!
//! Provides:
//! - Virtual File System (VFS) abstraction layer
//! - In-memory file system (ramfs) for initial bringup
//! - FAT32 support (optional, for SD card access)
//! - File descriptor management
//! - Pipe implementation
//! - Standard I/O (stdin, stdout, stderr)

pub mod pipe;
pub mod ramfs;
pub mod vfs;

use crate::config;
use crate::mm;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use lazy_static::lazy_static;
use spin::Mutex;
use vfs::{File, FileSystem, Inode, InodeType, OpenFlags};

/// File descriptor table (per-process)
#[derive(Clone)]
pub struct FileTable {
    /// Map from FD number to file handle
    fds: BTreeMap<usize, Arc<Mutex<FileHandle>>>,
    /// Next available FD number
    next_fd: usize,
}

/// A handle to an open file
pub struct FileHandle {
    /// The underlying inode
    pub inode: Arc<dyn Inode>,
    /// Current file offset
    pub offset: usize,
    /// Open flags
    pub flags: OpenFlags,
}

/// Global file system registry
lazy_static! {
    static ref FILE_SYSTEMS: Mutex<Vec<Arc<dyn FileSystem>>> = Mutex::new(Vec::new());
    static ref ROOT_FS: Mutex<Option<Arc<dyn Inode>>> = Mutex::new(None);
}

/// Initialize the file system subsystem
pub fn init() {
    info!("[fs] Initializing file system...");

    // Mount the in-memory file system as root
    let ramfs_fs = ramfs::RamFs::new();
    let root = ramfs_fs.root_inode();

    *ROOT_FS.lock() = Some(root.clone());

    // Create standard directories
    let _ = root.mkdir("bin", 0o755);
    let _ = root.mkdir("dev", 0o755);
    let _ = root.mkdir("tmp", 0o755);
    let _ = root.mkdir("home", 0o755);

    // Create device files
    let _ = root.mknod("dev/stdin", InodeType::CharDevice, 0, 0);
    let _ = root.mknod("dev/stdout", InodeType::CharDevice, 1, 0);
    let _ = root.mknod("dev/stderr", InodeType::CharDevice, 2, 0);

    info!("[fs] File system initialized");
}

impl FileTable {
    pub fn new() -> Self {
        let mut fds = BTreeMap::new();

        // Pre-open stdin, stdout, stderr (file descriptors 0, 1, 2)
        let stdin = FileHandle {
            inode: Arc::new(StdioInode { fd: 0 }),
            offset: 0,
            flags: OpenFlags::RDONLY,
        };
        let stdout = FileHandle {
            inode: Arc::new(StdioInode { fd: 1 }),
            offset: 0,
            flags: OpenFlags::WRONLY,
        };
        let stderr = FileHandle {
            inode: Arc::new(StdioInode { fd: 2 }),
            offset: 0,
            flags: OpenFlags::WRONLY,
        };

        fds.insert(0, Arc::new(Mutex::new(stdin)));
        fds.insert(1, Arc::new(Mutex::new(stdout)));
        fds.insert(2, Arc::new(Mutex::new(stderr)));

        Self { fds, next_fd: 3 }
    }

    /// Allocate a new file descriptor
    pub fn alloc_fd(&mut self) -> usize {
        let fd = self.next_fd;
        self.next_fd += 1;
        fd
    }

    /// Insert a file handle at the given FD
    pub fn insert(&mut self, fd: usize, handle: FileHandle) {
        self.fds.insert(fd, Arc::new(Mutex::new(handle)));
    }

    /// Get a file handle by FD
    pub fn get(&self, fd: usize) -> Option<Arc<Mutex<FileHandle>>> {
        self.fds.get(&fd).cloned()
    }

    /// Remove a file descriptor
    pub fn remove(&mut self, fd: usize) -> Option<Arc<Mutex<FileHandle>>> {
        self.fds.remove(&fd)
    }

    /// Duplicate a file descriptor
    pub fn dup(&mut self, fd: usize) -> isize {
        if let Some(handle) = self.get(fd) {
            let new_fd = self.alloc_fd();
            self.fds.insert(new_fd, handle);
            new_fd as isize
        } else {
            -1
        }
    }
}

// ─── Public File System API ───

/// Read from a file descriptor
pub fn read(fd: usize, buf: *mut u8, count: usize) -> isize {
    if buf.is_null() || count == 0 {
        return 0;
    }

    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };

    let proc = proc.lock();
    let handle = match proc.file_table.get(fd) {
        Some(h) => h,
        None => return -1,
    };

    let mut handle = handle.lock();
    let read_bytes = handle.inode.read_at(handle.offset, buf, count);

    if read_bytes > 0 {
        handle.offset += read_bytes;
    }

    read_bytes as isize
}

/// Write to a file descriptor
pub fn write(fd: usize, buf: *const u8, count: usize) -> isize {
    if buf.is_null() || count == 0 {
        return 0;
    }

    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };

    let proc = proc.lock();
    let handle = match proc.file_table.get(fd) {
        Some(h) => h,
        None => return -1,
    };

    let mut handle = handle.lock();
    let written = handle.inode.write_at(handle.offset, buf, count);

    if written > 0 {
        handle.offset += written;
    }

    written as isize
}

/// Open a file
pub fn open(path: *const u8, _flags: usize) -> isize {
    let path_str = match read_user_path(path) {
        Some(s) => s,
        None => return -1,
    };

    let root = ROOT_FS.lock();
    let root = root.as_ref().unwrap();

    match root.lookup(&path_str) {
        Some(inode) => {
            let proc = match crate::task::current_process() {
                Some(p) => p,
                None => return -1,
            };
            let mut proc = proc.lock();
            let fd = proc.file_table.alloc_fd();
            let handle = FileHandle {
                inode,
                offset: 0,
                flags: OpenFlags::RDWR,
            };
            proc.file_table.insert(fd, handle);
            fd as isize
        }
        None => -1, // ENOENT
    }
}

/// Close a file descriptor
pub fn close(fd: usize) -> isize {
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let mut proc = proc.lock();
    if proc.file_table.remove(fd).is_some() {
        0
    } else {
        -1
    }
}

/// Create a pipe
pub fn pipe(pipe_fd: *mut u32) -> isize {
    if pipe_fd.is_null() {
        return -1;
    }

    let (read_end, write_end) = pipe::create_pipe();

    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let mut proc = proc.lock();

    let read_fd = proc.file_table.alloc_fd();
    let write_fd = proc.file_table.alloc_fd();

    proc.file_table.insert(read_fd, read_end);
    proc.file_table.insert(write_fd, write_end);

    unsafe {
        *pipe_fd = read_fd as u32;
        *pipe_fd.add(1) = write_fd as u32;
    }

    0
}

/// Duplicate a file descriptor
pub fn dup(fd: usize) -> isize {
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let mut proc = proc.lock();
    proc.file_table.dup(fd)
}

/// Seek within a file
pub fn lseek(fd: usize, offset: i64, whence: usize) -> isize {
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let proc = proc.lock();
    let handle = match proc.file_table.get(fd) {
        Some(h) => h,
        None => return -1,
    };
    let mut handle = handle.lock();

    let new_offset = match whence {
        0 => offset as usize,               // SEEK_SET
        1 => handle.offset.wrapping_add(offset as usize), // SEEK_CUR
        2 => {
            // SEEK_END - get file size
            let size = handle.inode.size();
            size.wrapping_add(offset as usize)
        }
        _ => return -1,
    };

    handle.offset = new_offset;
    new_offset as isize
}

/// Create a directory
pub fn mkdir(path: *const u8, mode: usize) -> isize {
    let path_str = match read_user_path(path) {
        Some(s) => s,
        None => return -1,
    };
    let root = ROOT_FS.lock();
    let root = root.as_ref().unwrap();
    match root.mkdir(&path_str, mode) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Remove a directory
pub fn rmdir(path: *const u8) -> isize {
    let path_str = match read_user_path(path) {
        Some(s) => s,
        None => return -1,
    };
    let root = ROOT_FS.lock();
    let root = root.as_ref().unwrap();
    match root.rmdir(&path_str) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Unlink (delete) a file
pub fn unlink(path: *const u8) -> isize {
    let path_str = match read_user_path(path) {
        Some(s) => s,
        None => return -1,
    };
    let root = ROOT_FS.lock();
    let root = root.as_ref().unwrap();
    match root.unlink(&path_str) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Create a hard link
pub fn link(_old_path: *const u8, _new_path: *const u8) -> isize {
    // Simplified implementation
    -1
}

/// Get file status
pub fn fstat(fd: usize, _stat: *mut u8) -> isize {
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let proc = proc.lock();
    if proc.file_table.get(fd).is_some() {
        0
    } else {
        -1
    }
}

/// Get current working directory
pub fn getcwd(buf: *mut u8, size: usize) -> isize {
    if buf.is_null() {
        return -1;
    }
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let proc = proc.lock();
    let cwd = proc.cwd.as_bytes();
    let len = cwd.len().min(size - 1);
    unsafe {
        for i in 0..len {
            *buf.add(i) = cwd[i];
        }
        *buf.add(len) = 0;
    }
    len as isize
}

/// Change current working directory
pub fn chdir(path: *const u8) -> isize {
    let path_str = match read_user_path(path) {
        Some(s) => s,
        None => return -1,
    };
    let proc = match crate::task::current_process() {
        Some(p) => p,
        None => return -1,
    };
    let mut proc = proc.lock();
    proc.cwd = path_str;
    0
}

/// Read an entire file (for exec)
pub fn read_file(path: &str) -> Result<Vec<u8>, ()> {
    let root = ROOT_FS.lock();
    let root = root.as_ref().ok_or(())?;
    let inode = root.lookup(path).ok_or(())?;
    let size = inode.size();
    let mut buf = vec![0u8; size];
    let read = inode.read_at(0, buf.as_mut_ptr(), size);
    if read != size {
        return Err(());
    }
    Ok(buf)
}

// ─── Helper functions ───

fn read_user_path(ptr: *const u8) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut bytes = Vec::new();
    for i in 0..config::MAX_PATH_LEN {
        unsafe {
            let byte = ptr.add(i).read_volatile();
            if byte == 0 {
                break;
            }
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

// ─── Stdio Inode ───

/// Inode implementation for stdin/stdout/stderr
struct StdioInode {
    fd: usize,
}

impl Inode for StdioInode {
    fn size(&self) -> usize {
        0
    }

    fn inode_type(&self) -> InodeType {
        InodeType::CharDevice
    }

    fn read_at(&self, _offset: usize, buf: *mut u8, count: usize) -> usize {
        if self.fd == 0 {
            // stdin: read from UART
            crate::driver::uart::read(buf, count)
        } else {
            0
        }
    }

    fn write_at(&self, _offset: usize, buf: *const u8, count: usize) -> usize {
        if self.fd == 1 || self.fd == 2 {
            // stdout/stderr: write to UART
            crate::driver::uart::write(buf, count)
        } else {
            0
        }
    }

    fn mkdir(&self, _name: &str, _mode: usize) -> Result<(), ()> { Err(()) }
    fn rmdir(&self, _name: &str) -> Result<(), ()> { Err(()) }
    fn unlink(&self, _name: &str) -> Result<(), ()> { Err(()) }
    fn mknod(&self, _name: &str, _typ: InodeType, _major: usize, _minor: usize) -> Result<(), ()> { Err(()) }
    fn lookup(&self, _name: &str) -> Option<Arc<dyn Inode>> { None }
    fn open(&self, _flags: OpenFlags) -> Result<Arc<dyn Inode>, ()> { Ok(Arc::new(StdioInode { fd: self.fd })) }
    fn close(&self) {}
}
