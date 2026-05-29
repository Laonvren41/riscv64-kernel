//! Synchronization primitives
//!
//! Provides kernel-level synchronization primitives:
//! - Mutex (spinlock-based)
//! - Semaphore
//! - Condition variable

use alloc::collections::VecDeque;
use spin::Mutex as SpinMutex;

/// Blocking mutex with wait queue
pub struct Mutex<T: ?Sized> {
    /// The inner data protected by this mutex
    inner: SpinMutex<T>,
    /// Whether the mutex is locked
    locked: SpinMutex<bool>,
    /// Wait queue of blocked threads (PIDs)
    wait_queue: SpinMutex<VecDeque<usize>>,
}

impl<T> Mutex<T> {
    /// Create a new mutex
    pub fn new(data: T) -> Self {
        Self {
            inner: SpinMutex::new(data),
            locked: SpinMutex::new(false),
            wait_queue: SpinMutex::new(VecDeque::new()),
        }
    }

    /// Lock the mutex - blocks current thread until available
    pub fn lock(&self) -> MutexGuard<'_, T> {
        loop {
            let mut locked = self.locked.lock();
            if !*locked {
                *locked = true;
                drop(locked);
                return MutexGuard { mutex: self };
            }
            drop(locked);

            // Add current PID to wait queue
            let pid = crate::task::current_pid();
            self.wait_queue.lock().push_back(pid);

            // Yield CPU (simplified blocking)
            crate::task::yield_curr();
        }
    }

    /// Try to lock without blocking
    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        let mut locked = self.locked.lock();
        if !*locked {
            *locked = true;
            drop(locked);
            Some(MutexGuard { mutex: self })
        } else {
            None
        }
    }

    fn unlock(&self) {
        *self.locked.lock() = false;

        // Wake up one waiter
        if let Some(pid) = self.wait_queue.lock().pop_front() {
            // In a real kernel, we'd set the task as runnable
        }
    }
}

/// RAII guard for Mutex
pub struct MutexGuard<'a, T: ?Sized> {
    mutex: &'a Mutex<T>,
}

impl<T: ?Sized> core::ops::Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        unsafe { &*self.mutex.inner.data_ptr() }
    }
}

impl<T: ?Sized> core::ops::DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.mutex.inner.data_ptr() }
    }
}

impl<T: ?Sized> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        self.mutex.unlock();
    }
}

/// Counting semaphore
pub struct Semaphore {
    /// Current count
    count: SpinMutex<isize>,
    /// Wait queue
    wait_queue: SpinMutex<VecDeque<usize>>,
}

impl Semaphore {
    /// Create a new semaphore with the given initial count
    pub const fn new(count: isize) -> Self {
        Self {
            count: SpinMutex::new(count),
            wait_queue: SpinMutex::new(VecDeque::new()),
        }
    }

    /// Wait (P/V) operation - decrement the semaphore
    pub fn wait(&self) {
        loop {
            let mut count = self.count.lock();
            if *count > 0 {
                *count -= 1;
                return;
            }
            drop(count);

            // Block until signaled
            let pid = crate::task::current_pid();
            self.wait_queue.lock().push_back(pid);
            crate::task::yield_curr();
        }
    }

    /// Signal (V) operation - increment the semaphore
    pub fn signal(&self) {
        *self.count.lock() += 1;

        // Wake up one waiter
        if let Some(_pid) = self.wait_queue.lock().pop_front() {
            // In a real kernel, we'd set the task as runnable
        }
    }

    /// Try to wait without blocking
    pub fn try_wait(&self) -> bool {
        let mut count = self.count.lock();
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }
}

/// Condition variable
pub struct Condvar {
    /// Wait queue
    wait_queue: SpinMutex<VecDeque<usize>>,
}

impl Condvar {
    /// Create a new condition variable
    pub const fn new() -> Self {
        Self {
            wait_queue: SpinMutex::new(VecDeque::new()),
        }
    }

    /// Wait on the condition variable
    pub fn wait(&self) {
        let pid = crate::task::current_pid();
        self.wait_queue.lock().push_back(pid);
        crate::task::yield_curr();
    }

    /// Notify one waiting thread
    pub fn notify_one(&self) {
        if let Some(_pid) = self.wait_queue.lock().pop_front() {
            // Wake up the thread
        }
    }

    /// Notify all waiting threads
    pub fn notify_all(&self) {
        self.wait_queue.lock().clear();
        // Wake up all waiters
    }
}
