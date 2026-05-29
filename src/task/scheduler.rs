// 简单的Round-Robin调度器

use crate::task::{Pid, ProcessState, PROCESS_MANAGER};
use alloc::collections::VecDeque;

pub struct Scheduler {
    ready_queue: VecDeque<Pid>,
}

impl Scheduler {
    pub fn new() -> Self {
        Self {
            ready_queue: VecDeque::new(),
        }
    }

    // 把进程加入就绪队列
    pub fn enqueue(&mut self, pid: Pid) {
        self.ready_queue.push_back(pid);
    }

    // 从队列里移除
    pub fn dequeue(&mut self, pid: Pid) {
        self.ready_queue.retain(|&p| p != pid);
    }

    // 挑下一个要运行的进程
    pub fn next_task(&mut self) -> Option<Pid> {
        loop {
            if let Some(pid) = self.ready_queue.pop_front() {
                // 检查进程是不是还能跑
                let ok = PROCESS_MANAGER.lock()
                    .get_process(pid)
                    .map(|p| {
                        let state = p.lock().state;
                        matches!(state, ProcessState::Ready | ProcessState::Running)
                    })
                    .unwrap_or(false);

                if ok {
                    self.ready_queue.push_back(pid);
                    return Some(pid);
                }
            } else {
                return None;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.ready_queue.is_empty()
    }
}
