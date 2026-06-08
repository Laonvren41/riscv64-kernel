// Round-Robin调度器

use crate::task::{Pid, PROCESS_MANAGER};
use alloc::collections::VecDeque;

pub struct Scheduler {
    ready_queue: VecDeque<Pid>,
}

impl Scheduler {
    pub fn new() -> Self { Self { ready_queue: VecDeque::new() } }

    pub fn enqueue(&mut self, pid: Pid) {
        self.ready_queue.push_back(pid);
    }

    pub fn dequeue(&mut self, pid: Pid) {
        self.ready_queue.retain(|&p| p != pid);
    }

    pub fn next_task(&mut self) -> Option<Pid> {
        loop {
            let pid = self.ready_queue.pop_front()?;
            let ok = PROCESS_MANAGER.lock()
                .get_process(pid)
                .map(|p| {
                    let s = p.lock().state;
                    matches!(s, crate::task::process::ProcessState::Ready | crate::task::process::ProcessState::Running)
                })
                .unwrap_or(false);
            if ok {
                self.ready_queue.push_back(pid);
                return Some(pid);
            }
        }
    }

    pub fn is_empty(&self) -> bool { self.ready_queue.is_empty() }
}
