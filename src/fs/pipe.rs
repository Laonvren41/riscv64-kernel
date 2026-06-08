// 管道

use crate::fs::vfs::{Inode, InodeType, OpenFlags};
use crate::fs::FileHandle;
use alloc::sync::Arc;
use alloc::vec::Vec;
use alloc::vec;
use spin::Mutex;

const BUF_SIZE: usize = 4096;

struct PipeBuf {
    data: Vec<u8>,
    rpos: usize,
    wpos: usize,
    write_open: bool,
    read_open: bool,
}

impl PipeBuf {
    fn new() -> Self { Self { data: vec![0; BUF_SIZE], rpos: 0, wpos: 0, write_open: true, read_open: true } }
    fn available(&self) -> usize {
        if self.wpos >= self.rpos { self.wpos - self.rpos } else { BUF_SIZE - self.rpos + self.wpos }
    }
    fn free(&self) -> usize { BUF_SIZE - self.available() - 1 }
}

pub struct PipeReadEnd { buf: Arc<Mutex<PipeBuf>> }
pub struct PipeWriteEnd { buf: Arc<Mutex<PipeBuf>> }

pub fn create_pipe() -> (FileHandle, FileHandle) {
    let buf = Arc::new(Mutex::new(PipeBuf::new()));
    let r = FileHandle { inode: Arc::new(PipeReadEnd { buf: buf.clone() }), offset: 0, flags: OpenFlags::RDONLY };
    let w = FileHandle { inode: Arc::new(PipeWriteEnd { buf }), offset: 0, flags: OpenFlags::WRONLY };
    (r, w)
}

impl Inode for PipeReadEnd {
    fn size(&self) -> usize { 0 }
    fn inode_type(&self) -> InodeType { InodeType::Fifo }
    fn read_at(&self, _o: usize, buf: *mut u8, count: usize) -> usize {
        let mut b = self.buf.lock();
        let n = count.min(b.available());
        let mut rpos = b.rpos;
        for i in 0..n {
            unsafe { *buf.add(i) = b.data[rpos]; }
            rpos = (rpos + 1) % BUF_SIZE;
        }
        b.rpos = rpos;
        n
    }
    fn write_at(&self, _o: usize, _b: *const u8, _c: usize) -> usize { 0 }
    fn mkdir(&self, _: &str, _: usize) -> Result<(), ()> { Err(()) }
    fn rmdir(&self, _: &str) -> Result<(), ()> { Err(()) }
    fn unlink(&self, _: &str) -> Result<(), ()> { Err(()) }
    fn mknod(&self, _: &str, _: InodeType, _: usize, _: usize) -> Result<(), ()> { Err(()) }
    fn lookup(&self, _: &str) -> Option<Arc<dyn Inode>> { None }
    fn open(&self, _: OpenFlags) -> Result<Arc<dyn Inode>, ()> { Err(()) }
    fn close(&self) { self.buf.lock().read_open = false; }
}

impl Inode for PipeWriteEnd {
    fn size(&self) -> usize { 0 }
    fn inode_type(&self) -> InodeType { InodeType::Fifo }
    fn write_at(&self, _o: usize, buf: *const u8, count: usize) -> usize {
        let mut b = self.buf.lock();
        let n = count.min(b.free());
        let mut wpos = b.wpos;
        for i in 0..n {
            unsafe { b.data[wpos] = *buf.add(i); }
            wpos = (wpos + 1) % BUF_SIZE;
        }
        b.wpos = wpos;
        n
    }
    fn read_at(&self, _o: usize, _b: *mut u8, _c: usize) -> usize { 0 }
    fn mkdir(&self, _: &str, _: usize) -> Result<(), ()> { Err(()) }
    fn rmdir(&self, _: &str) -> Result<(), ()> { Err(()) }
    fn unlink(&self, _: &str) -> Result<(), ()> { Err(()) }
    fn mknod(&self, _: &str, _: InodeType, _: usize, _: usize) -> Result<(), ()> { Err(()) }
    fn lookup(&self, _: &str) -> Option<Arc<dyn Inode>> { None }
    fn open(&self, _: OpenFlags) -> Result<Arc<dyn Inode>, ()> { Err(()) }
    fn close(&self) { self.buf.lock().write_open = false; }
}
