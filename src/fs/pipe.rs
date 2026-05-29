//! Pipe implementation for inter-process communication
//!
//! Provides anonymous pipes for parent-child communication.
//! A pipe consists of a read end and a write end.

use crate::fs::vfs::{Inode, InodeType, OpenFlags};
use alloc::sync::Arc;
use alloc::vec::Vec;
use spin::Mutex;

/// A shared pipe buffer
struct PipeBuffer {
    /// Circular buffer for pipe data
    data: Vec<u8>,
    /// Read position
    read_pos: usize,
    /// Write position
    write_pos: usize,
    /// Whether the write end is still open
    write_open: bool,
    /// Whether the read end is still open
    read_open: bool,
}

/// The read end of a pipe
pub struct PipeReadEnd {
    buffer: Arc<Mutex<PipeBuffer>>,
}

/// The write end of a pipe
pub struct PipeWriteEnd {
    buffer: Arc<Mutex<PipeBuffer>>,
}

const PIPE_BUF_SIZE: usize = 4096;

impl PipeBuffer {
    fn new() -> Self {
        Self {
            data: vec![0u8; PIPE_BUF_SIZE],
            read_pos: 0,
            write_pos: 0,
            write_open: true,
            read_open: true,
        }
    }

    /// Get the amount of data available to read
    fn available(&self) -> usize {
        if self.write_pos >= self.read_pos {
            self.write_pos - self.read_pos
        } else {
            PIPE_BUF_SIZE - self.read_pos + self.write_pos
        }
    }

    /// Get the free space available for writing
    fn free_space(&self) -> usize {
        PIPE_BUF_SIZE - self.available() - 1
    }
}

/// Create a new pipe, returning (read_end, write_end)
pub fn create_pipe() -> (FileHandle, FileHandle) {
    let buffer = Arc::new(Mutex::new(PipeBuffer::new()));

    let read_end = PipeReadEnd {
        buffer: buffer.clone(),
    };
    let write_end = PipeWriteEnd {
        buffer: buffer.clone(),
    };

    let read_handle = FileHandle {
        inode: Arc::new(read_end),
        offset: 0,
        flags: OpenFlags::RDONLY,
    };

    let write_handle = FileHandle {
        inode: Arc::new(write_end),
        offset: 0,
        flags: OpenFlags::WRONLY,
    };

    (read_handle, write_handle)
}

// Re-import FileHandle for the return type
use crate::fs::FileHandle;

impl Inode for PipeReadEnd {
    fn size(&self) -> usize { 0 }
    fn inode_type(&self) -> InodeType { InodeType::Fifo }

    fn read_at(&self, _offset: usize, buf: *mut u8, count: usize) -> usize {
        let mut buffer = self.buffer.lock();
        let available = buffer.available();
        let read_len = count.min(available);

        if read_len == 0 {
            if buffer.write_open {
                return 0; // Would block (simplified: return 0 for now)
            } else {
                return 0; // EOF
            }
        }

        for i in 0..read_len {
            unsafe {
                *buf.add(i) = buffer.data[buffer.read_pos];
            }
            buffer.read_pos = (buffer.read_pos + 1) % PIPE_BUF_SIZE;
        }

        read_len
    }

    fn write_at(&self, _offset: usize, _buf: *const u8, _count: usize) -> usize { 0 }
    fn mkdir(&self, _name: &str, _mode: usize) -> Result<(), ()> { Err(()) }
    fn rmdir(&self, _name: &str) -> Result<(), ()> { Err(()) }
    fn unlink(&self, _name: &str) -> Result<(), ()> { Err(()) }
    fn mknod(&self, _name: &str, _typ: InodeType, _major: usize, _minor: usize) -> Result<(), ()> { Err(()) }
    fn lookup(&self, _name: &str) -> Option<Arc<dyn Inode>> { None }
    fn open(&self, _flags: OpenFlags) -> Result<Arc<dyn Inode>, ()> { Err(()) }
    fn close(&self) {
        self.buffer.lock().read_open = false;
    }
}

impl Inode for PipeWriteEnd {
    fn size(&self) -> usize { 0 }
    fn inode_type(&self) -> InodeType { InodeType::Fifo }

    fn write_at(&self, _offset: usize, buf: *const u8, count: usize) -> usize {
        let mut buffer = self.buffer.lock();
        let free = buffer.free_space();
        let write_len = count.min(free);

        for i in 0..write_len {
            unsafe {
                buffer.data[buffer.write_pos] = *buf.add(i);
            }
            buffer.write_pos = (buffer.write_pos + 1) % PIPE_BUF_SIZE;
        }

        write_len
    }

    fn read_at(&self, _offset: usize, _buf: *mut u8, _count: usize) -> usize { 0 }
    fn mkdir(&self, _name: &str, _mode: usize) -> Result<(), ()> { Err(()) }
    fn rmdir(&self, _name: &str) -> Result<(), ()> { Err(()) }
    fn unlink(&self, _name: &str) -> Result<(), ()> { Err(()) }
    fn mknod(&self, _name: &str, _typ: InodeType, _major: usize, _minor: usize) -> Result<(), ()> { Err(()) }
    fn lookup(&self, _name: &str) -> Option<Arc<dyn Inode>> { None }
    fn open(&self, _flags: OpenFlags) -> Result<Arc<dyn Inode>, ()> { Err(()) }
    fn close(&self) {
        self.buffer.lock().write_open = false;
    }
}
