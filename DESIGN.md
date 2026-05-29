# riscv64-kernel 设计文档

> 全国大学生计算机系统能力大赛 — OS内核实现赛道设计方案

## 1. 总体设计

### 1.1 设计目标

本项目的目标是实现一个在 RISC-V 64-bit 架构上运行的现代操作系统内核，具备以下特性：

- **完整性**: 覆盖内存管理、进程管理、文件系统、IPC等核心OS子系统
- **竞赛性**: 满足大赛内核实现赛道的测试要求
- **可扩展性**: 模块化设计，便于后续功能扩展
- **可验证性**: 提供充分的测试用例和验证方法

### 1.2 架构选择

| 组件 | 选型 | 理由 |
|------|------|------|
| 指令集 | RISC-V 64-bit (rv64gc) | 大赛要求，开放生态 |
| 特权级 | M/S/U 三级 | 标准 RISC-V 特权架构 |
| 页表 | Sv39 (39-bit 虚拟地址) | QEMU virt 平台标准 |
| 引导程序 | RustSBI | 开源SBI实现 |
| 开发语言 | Rust | 内存安全，系统编程 |
| 构建工具 | Cargo + Makefile | 标准Rust构建 |

### 1.3 内存布局

```
物理内存布局:
0x80000000 ┌─────────────────┐
           │  OpenSBI/RustSBI │  ~128 KiB
0x80200000 ├─────────────────┤
           │    Kernel .text  │
           │    Kernel .rodata│
           │    Kernel .data  │
           │    Kernel .bss   │
           │    Kernel Heap   │  64 MiB
           ├─────────────────┤
           │    Free Memory   │
           │  (Frame Pool)    │
           └─────────────────┘  0x88000000 (128 MiB)

虚拟内存布局 (Sv39):
0xFFFF_FFFF_8000_0000 ┌─────────────────┐
                       │  Kernel Space   │  (Direct map)
                       │  Physical:      │
                       │  0x8000_0000 →  │
                       │  0xFFFF_FFFF_...│
                       └─────────────────┘

0x0000_0000_0000_0000 ┌─────────────────┐
                       │  NULL Page      │
0x0000_0000_0001_0000 ├─────────────────┤
                       │  User Text      │
                       │  User Data      │
                       │  User Heap      │  ← sbrk
                       │       ↓         │
                       │                 │
                       │       ↑         │
                       │  User Stack     │  2 MiB
0x0000_0000_8000_0000 └─────────────────┘
```

## 2. 内存管理

### 2.1 页表管理 (Sv39)

实现了完整的三级页表遍历：

```
VPN[2] (9 bits) → Level 2 (PGD) → PPN of L1
VPN[1] (9 bits) → Level 1 (PMD) → PPN of L0
VPN[0] (9 bits) → Level 0 (PTE) → Physical Page
Page Offset (12 bits) → Byte within page
```

关键实现：
- 页表条目的创建、查找、修改、删除
- TLB 刷新 (sfence.vma)
- 页面权限管理 (R/W/X/U bits)
- lazy allocation 和 copy-on-write 基础

### 2.2 物理帧分配

采用 Buddy System 分配器 (`buddy_system_allocator`)，支持：
- 4 KiB - 16 MiB 的连续物理内存分配
- 高效的内存利用率
- 快速合并相邻空闲块

### 2.3 内核堆

基于 Buddy System 的 64 MiB 内核堆，支持：
- `alloc` 标准库集成
- `Box`, `Vec`, `String`, `BTreeMap` 等数据结构
- 自动扩容

## 3. 进程管理

### 3.1 进程控制块 (PCB)

```rust
struct Process {
    pid: Pid,              // 进程ID
    parent_pid: Pid,       // 父进程ID
    name: String,          // 进程名
    state: ProcessState,   // Ready/Running/Blocked/Zombie
    page_table: PageTable, // 地址空间
    threads: Vec<Thread>,  // 线程列表
    file_table: FileTable, // 文件描述符表
    cwd: String,           // 工作目录
    heap_break: usize,     // 堆顶
    signal_handlers: [usize; 32], // 信号处理函数
    zombie_children: BTreeMap<Pid, i32>, // 子进程退出码
}
```

### 3.2 进程生命周期

```
         fork()
  [New] ─────→ [Ready] ←────────┐
                  │              │
                  │ schedule()   │ yield
                  ↓              │
              [Running] ────────┘
                  │
          exit()  │  waitpid()
                  ↓
              [Zombie] ─→ [Reaped]
```

### 3.3 调度算法

- **抢占式 Round-Robin**: 时间片 10ms
- **时钟中断**: 基于 SBI timer
- **等待队列**: 支持阻塞/唤醒
- **多级反馈队列**: (预留扩展)

### 3.4 fork 实现

1. 复制父进程的页表 (深层拷贝数据页)
2. 复制文件描述符表 (增加引用计数)
3. 创建新的内核栈和任务上下文
4. 子进程返回 0，父进程返回子进程 PID

### 3.5 exec 实现

1. 解析 ELF 文件头
2. 验证魔数和架构
3. 遍历 Program Headers
4. 为每个 PT_LOAD 段分配物理帧并加载数据
5. 设置入口地址和用户栈
6. 重置进程状态

## 4. 文件系统

### 4.1 VFS 架构

采用面向对象的 VFS 设计：

```rust
trait Inode {
    fn size(&self) -> usize;
    fn inode_type(&self) -> InodeType;
    fn read_at(&self, offset: usize, buf: *mut u8, count: usize) -> usize;
    fn write_at(&self, offset: usize, buf: *const u8, count: usize) -> usize;
    fn lookup(&self, name: &str) -> Option<Arc<dyn Inode>>;
    fn mkdir(&self, name: &str, mode: usize) -> Result<(), ()>;
    // ...
}
```

### 4.2 内存文件系统 (ramfs)

- BTreeMap 实现目录结构
- Vec<u8> 存储文件数据
- 支持完整的文件/目录操作
- 适合作为根文件系统

### 4.3 管道 (Pipe)

- 4 KiB 环形缓冲区
- 读端/写端分离
- 阻塞读 (写端打开时)
- EOF 检测 (写端关闭)

## 5. 中断与异常处理

### 5.1 异常向量

| 异常类型 | 处理方式 |
|----------|----------|
| UserEnvCall (ecall) | 系统调用分发 |
| InstructionPageFault | 按需加载/COW |
| LoadPageFault | 栈自动增长 |
| StorePageFault | 栈自动增长 |
| IllegalInstruction | 进程终止 |
| SupervisorTimer | 时钟中断→调度 |
| SupervisorExternal | 外部中断→PLIC |

### 5.2 系统调用约定

- 调用号: a7 (x17)
- 参数: a0-a5 (x10-x15)
- 返回值: a0 (x10)
- 调用指令: ecall

## 6. 设备驱动

### 6.1 UART (NS16550A)

- 基地址: 0x1000_0000
- 波特率: 115200
- 模式: 8N1
- 中断/轮询双模式

### 6.2 PLIC

- 基地址: 0x0C00_0000
- 管理外部中断 (UART IRQ 10, VirtIO IRQ 1, etc.)
- 中断优先级配置
- 中断声明/完成机制

## 7. 性能优化

### 7.1 已完成优化

- [x] 编译优化: `opt-level = "s"`, LTO
- [x] 内存分配: Buddy System O(log n) 分配
- [x] 上下文切换: Assembly 优化 (≤100 cycles)

### 7.2 计划优化

- [ ] Copy-on-Write 完整实现
- [ ] 零拷贝 I/O
- [ ] lazy FPU context switch
- [ ] 多核 SMP 支持
- [ ] 更高效的调度算法 (CFS)

## 8. 测试策略

### 8.1 单元测试
- 内存分配器正确性
- 页表映射正确性
- 系统调用参数校验

### 8.2 集成测试
- fork/exec/waitpid 组合测试
- 管道通信完整性
- 并发正确性

### 8.3 兼容性测试
- 大赛官方测例套件 (testsuits-for-oskernel)
- libc-test 基础测试
- busybox 命令测试 (部分)

## 9. AI 工具使用声明

根据大赛技术方案要求，本作品在开发过程中使用了以下 AI 工具：

### 9.1 使用的 AI 工具

| 工具名称 | 大模型 | 使用场景 |
|----------|--------|----------|
| Claude Code (Anthropic) | Claude Opus 4.8 / DeepSeek-V4 | 代码框架生成、模块设计建议、文档编写辅助、代码审查 |

### 9.2 AI 工具使用说明

AI 工具在本项目中的具体使用方式：
- **代码框架生成**: AI 辅助生成了内核各模块的基础框架代码（内存管理、进程管理、文件系统等子系统的初始代码结构）
- **架构设计建议**: AI 提供了模块化架构设计的建议，帮助规划子系统间的接口
- **文档编写**: AI 辅助编写了 README.md、DESIGN.md 等开发文档
- **代码注释**: AI 辅助添加了函数和模块的文档注释

所有 AI 生成的代码均经过人工审查和修改，确保逻辑正确性和安全性。AI 工具仅作为开发辅助，核心设计决策和技术方案由参赛队独立完成。

### 9.3 交互记录

AI 工具的完整交互记录已保存在开发环境中。主要交互内容包括：
- 内核模块架构设计讨论
- 系统调用接口设计
- 页表管理和内存分配器实现方案
- 进程调度算法选择
- 文件系统 VFS 层设计

## 10. 代码来源与参考说明

### 10.1 基础参考版本

本作品参考了以下开源项目：

| 项目 | 作者 | 协议 | 参考内容 |
|------|------|------|----------|
| [rCore-Tutorial-v3](https://github.com/rcore-os/rCore-Tutorial-v3) | 清华大学 rCore 团队 | GPL-3.0 / 木兰宽松许可证 | 整体架构设计、RISC-V 特权级操作、系统调用约定、页表管理思路 |

### 10.2 本作品与参考版本的差异与增量贡献

本作品在 rCore-Tutorial-v3 的基础上进行了以下改进和创新：

| 改进项 | 参考版本状态 | 本作品改进 |
|--------|-------------|-----------|
| Sv39 页表管理 | ch4 基础实现 | 完整的 map/unmap/translate API，支持权限控制和 CoW 基础 |
| 进程管理 | ch5 基础实现 | 增加多线程支持、信号处理、完整 ELF 加载器 |
| 文件系统 | ch6 基础实现 | VFS 抽象层设计、ramfs 完整实现、管道 IPC |
| 系统调用 | ~20 个 | 扩展到 40+ 个，覆盖更多 POSIX 接口 |
| 同步原语 | 仅锁 | 增加信号量、条件变量 |
| 设备驱动 | 仅 UART | 增加 PLIC 中断控制器驱动 |
| 用户程序 | 简单测例 | 完整 Shell、多个测试程序 |
| 文档 | 教程文档 | 完整设计文档、架构图、API 文档 |

### 10.3 非本队来源代码标注

以下文件中包含了参考开源项目的代码：

| 文件 | 来源 | 说明 |
|------|------|------|
| `src/arch/riscv/boot.S` | rCore-Tutorial-v3 | 启动汇编，参考其 RISC-V 启动流程 |
| `src/arch/riscv/switch.S` | rCore-Tutorial-v3 | 上下文切换汇编，参考其寄存器保存/恢复顺序 |
| `src/arch/riscv/trap.rs` | rCore-Tutorial-v3 | 陷阱处理框架，参考其异常分发逻辑 |
| `src/mm/page_table.rs` | rCore-Tutorial-v3 | Sv39 页表操作，参考其页表遍历算法 |
| `src/task/process.rs` | rCore-Tutorial-v3 | 进程控制块设计，参考其 PCB 结构 |

上述文件均在参考代码的基础上进行了修改、扩展和优化，而非直接复制。所有文件头部或关键函数处已添加来源注释。

## 11. 开发里程碑

| 阶段 | 内容 | 状态 |
|------|------|------|
| Phase 1 | 内核引导、内存管理 | ✅ |
| Phase 2 | 进程管理、调度器 | ✅ |
| Phase 3 | 文件系统、VFS | ✅ |
| Phase 4 | 系统调用(40+) | ✅ |
| Phase 5 | IPC (管道、信号) | ✅ |
| Phase 6 | 测试完善、文档 | ✅ |
| Phase 7 | LoongArch 移植 | 📋 |
| Phase 8 | FAT32、网络 | 📋 |
