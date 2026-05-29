//! Virtual File System (VFS) abstraction layer
//!
//! Defines the core VFS traits and types that all file systems must implement.

use alloc::sync::Arc;
use alloc::vec::Vec;
use bitflags::bitflags;

bitflags! {
    /// File open flags
    pub struct OpenFlags: u32 {
        /// Open for reading only
        const RDONLY = 0;
        /// Open for writing only
        const WRONLY = 1;
        /// Open for reading and writing
        const RDWR = 2;
        /// Create file if it doesn't exist
        const CREATE = 0o100;
        /// Truncate file to zero length
        const TRUNC = 0o1000;
        /// Append mode
        const APPEND = 0o2000;
        /// Non-blocking mode
        const NONBLOCK = 0o4000;
        /// Directory only
        const DIRECTORY = 0o200000;
    }
}

/// Types of inodes (files, directories, devices)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InodeType {
    /// Regular file
    File,
    /// Directory
    Directory,
    /// Character device
    CharDevice,
    /// Block device
    BlockDevice,
    /// Named pipe (FIFO)
    Fifo,
    /// Symbolic link
    Symlink,
    /// Socket
    Socket,
}

/// Inode trait - the core abstraction for files and directories
///
/// Every file, directory, and device is represented as an inode.
pub trait Inode: Send + Sync {
    /// Get the size of the file in bytes
    fn size(&self) -> usize;

    /// Get the type of this inode
    fn inode_type(&self) -> InodeType;

    /// Read data from this file at the given offset
    fn read_at(&self, offset: usize, buf: *mut u8, count: usize) -> usize;

    /// Write data to this file at the given offset
    fn write_at(&self, offset: usize, buf: *const u8, count: usize) -> usize;

    /// Create a sub-directory (only valid for directories)
    fn mkdir(&self, name: &str, mode: usize) -> Result<(), ()>;

    /// Remove a sub-directory (only valid for directories)
    fn rmdir(&self, name: &str) -> Result<(), ()>;

    /// Remove a file entry (only valid for directories)
    fn unlink(&self, name: &str) -> Result<(), ()>;

    /// Create a special file node (device, pipe, etc.)
    fn mknod(&self, name: &str, typ: InodeType, major: usize, minor: usize) -> Result<(), ()>;

    /// Look up a child by name (only valid for directories)
    fn lookup(&self, name: &str) -> Option<Arc<dyn Inode>>;

    /// Open this inode, returning a new reference
    fn open(&self, flags: OpenFlags) -> Result<Arc<dyn Inode>, ()>;

    /// Close this inode
    fn close(&self);
}

/// File system trait - factory for file systems
pub trait FileSystem: Send + Sync {
    /// Get the root inode of this file system
    fn root_inode(&self) -> Arc<dyn Inode>;

    /// Get the name of this file system
    fn name(&self) -> &str;
}

/// Directory entry (used for readdir)
#[derive(Debug, Clone)]
pub struct DirEntry {
    /// Name of the entry
    pub name: alloc::string::String,
    /// Inode type
    pub typ: InodeType,
    /// Inode number
    pub ino: usize,
}
