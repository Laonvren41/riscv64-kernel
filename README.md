# riscv64-kernel

> 🏆 **全国大学生计算机系统能力大赛 - OS内核实现赛道** 参赛作品

一个从零开始实现的 **RISC-V 64-bit** 操作系统内核，支持 Sv39 虚拟内存、进程管理、文件系统、IPC、同步原语等核心操作系统功能。

[![RISC-V](https://img.shields.io/badge/arch-RISC--V64-blue)](https://riscv.org/)
[![Rust](https://img.shields.io/badge/lang-Rust-orange)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-BSD%202--Clause-green)](LICENSE)

## 📋 系统架构

```
┌─────────────────────────────────────────────┐
│           User Applications                   │
│  ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐        │
│  │ init │ │ shell│ │hello │ │ tests│        │
│  └──┬───┘ └──┬───┘ └──┬───┘ └──┬───┘        │
├─────┼────────┼────────┼────────┼─────────────┤
│     │  System Call Interface   │     (S-mode) │
├─────┴────────┴────────┴────────┴─────────────┤
│              Kernel (S-mode)                  │
│  ┌───────────┐ ┌────────────────────────┐    │
│  │  Process  │ │   File System           │    │
│  │  Manager  │ │  ┌───────┐ ┌──────────┐│    │
│  │ ┌───────┐ │ │  │  VFS  │ │   ramfs  ││    │
│  │ │Sched  │ │ │  ├───────┤ ├──────────┤│    │
│  │ │(RR)   │ │ │  │ Pipes │ │  FAT32*  ││    │
│  │ └───────┘ │ │  └───────┘ └──────────┘│    │
│  └───────────┘ └────────────────────────┘    │
│  ┌───────────┐ ┌────────────────────────┐    │
│  │  Memory   │ │    Synchronization      │    │
│  │  Manager  │ │  ┌────┐ ┌────┐ ┌─────┐│    │
│  │ ┌───────┐ │ │  │Mtx │ │Sem │ │Cond ││    │
│  │ │PageTbl│ │ │  └────┘ └────┘ └─────┘│    │
│  │ │Frame  │ │ │                        │    │
│  │ │Alloc  │ │ └────────────────────────┘    │
│  │ │Heap   │ │                               │
│  │ └───────┘ │   Device Drivers               │
│  └───────────┘  ┌──────┐ ┌──────┐ ┌───────┐ │
│                 │ UART │ │ PLIC │ │VirtIO*│ │
│                 └──────┘ └──────┘ └───────┘ │
├─────────────────────────────────────────────┤
│          RustSBI / OpenSBI          (M-mode) │
├─────────────────────────────────────────────┤
│         QEMU virt / VisionFive 2             │
└─────────────────────────────────────────────┘
```

## ✨ 核心特性

### 内存管理 (Sv39)
- ✅ 三级页表 (Sv39) 虚拟内存管理
- ✅ 物理帧分配器 (Buddy Allocator)
- ✅ 内核堆分配器 (64 MiB)
- ✅ 按需页分配（栈自动增长）
- ✅ mmap/munmap 内存映射
- ✅ 写时复制 (CoW) 基础支持

### 进程管理
- ✅ 进程创建/销毁 (fork/exec/waitpid)
- ✅ 抢占式调度 (轮转调度)
- ✅ 多线程支持
- ✅ 进程资源回收 (僵尸进程回收)
- ✅ sbrk 堆扩展
- ✅ 信号处理 (POSIX signal)

### 文件系统
- ✅ VFS 虚拟文件系统抽象层
- ✅ 内存文件系统 (ramfs)
- ✅ 文件描述符管理
- ✅ 管道 (匿名管道, IPC)
- ✅ 标准I/O (stdin/stdout/stderr)
- ℹ️ FAT32 支持 (可选特性)

### 同步原语
- ✅ 互斥锁 (带等待队列)
- ✅ 计数信号量
- ✅ 条件变量

### 系统调用 (40+)
- 进程: `fork`, `exec`, `exit`, `waitpid`, `getpid`, `sbrk`
- 文件: `open`, `close`, `read`, `write`, `lseek`, `dup`, `pipe`
- 目录: `mkdir`, `rmdir`, `unlink`, `chdir`, `getcwd`
- 内存: `mmap`, `munmap`
- 时间: `gettime`, `sleep`, `gettimeofday`, `times`
- 信号: `signal`, `kill`
- 其它: `yield`, `uname`, `fstat`, `link`, `ioctl`

## 🚀 快速开始

### 环境要求

- **Rust** (nightly): `rustup default nightly`
- **RISC-V 目标**: `rustup target add riscv64gc-unknown-none-elf`
- **QEMU** (7.0+): 需要 `qemu-system-riscv64`
- **RustSBI**: 需要 `rustsbi-qemu.bin` 引导程序

### 构建内核

```bash
# 克隆仓库
git clone https://github.com/YOUR_USERNAME/riscv64-kernel.git
cd riscv64-kernel

# 构建用户程序
make user

# 构建内核
make kernel

# 在 QEMU 中运行
make run
```

### 运行测试

```bash
# 启动内核，进入 shell 后：
> help          # 查看可用命令
> hello         # 运行 hello world
> forktest      # 测试 fork 系统调用
> pipetest      # 测试管道 IPC
> ttest         # 测试线程
> ls            # 列出文件
> cat           # 查看文件内容
```

## 📁 项目结构

```
riscv64-kernel/
├── Cargo.toml          # 内核配置
├── Makefile             # 构建脚本
├── build.rs             # 构建辅助
├── linker.ld            # 内核链接脚本
├── README.md            # 本文件
├── DESIGN.md            # 设计文档
├── src/
│   ├── main.rs          # 内核入口
│   ├── config.rs        # 配置常量
│   ├── sbi.rs           # SBI 接口
│   ├── lang_items.rs    # 语言项
│   ├── arch/riscv/      # RISC-V 架构代码
│   │   ├── mod.rs       # 架构初始化
│   │   ├── boot.S       # 启动汇编
│   │   ├── switch.S     # 上下文切换汇编
│   │   ├── context.rs   # 任务上下文
│   │   ├── trap.rs      # 陷阱处理
│   │   └── syscall.rs   # 系统调用分发
│   ├── mm/              # 内存管理
│   │   ├── mod.rs
│   │   ├── address.rs   # 地址类型
│   │   ├── frame.rs     # 帧分配器
│   │   ├── heap.rs      # 堆分配器
│   │   └── page_table.rs # 页表管理
│   ├── task/            # 任务管理
│   │   ├── mod.rs
│   │   ├── process.rs   # 进程控制块
│   │   ├── scheduler.rs # 调度器
│   │   ├── switch.rs    # 上下文切换
│   │   └── signal.rs    # 信号处理
│   ├── fs/              # 文件系统
│   │   ├── mod.rs
│   │   ├── vfs.rs       # VFS 抽象
│   │   ├── ramfs.rs     # 内存文件系统
│   │   └── pipe.rs      # 管道实现
│   ├── sync/            # 同步原语
│   │   └── mod.rs       # Mutex, Semaphore, Condvar
│   └── driver/          # 设备驱动
│       ├── mod.rs
│       ├── uart.rs      # UART 驱动
│       └── plic.rs      # 中断控制器
└── user/                # 用户程序
    ├── Cargo.toml
    ├── linker.ld
    ├── lib/             # 用户库
    │   └── src/lib.rs   # 系统调用包装
    └── src/bin/         # 应用程序
        ├── initproc.rs  # init 进程
        ├── sh.rs        # Shell
        ├── hello.rs     # Hello World
        ├── forktest.rs  # Fork 测试
        ├── pipetest.rs  # 管道测试
        └── threadtest.rs # 线程测试
```

## 🏗️ 设计亮点

### 1. 完整的 Sv39 虚拟内存
实现了完整的三级页表（PGD→PMD→PTE），支持 4 KiB、2 MiB、1 GiB 大页，为多进程隔离提供基础。

### 2. 抢占式多任务调度
基于时钟中断的抢占式调度，Round-Robin 调度算法，支持进程的创建、执行、等待和回收完整生命周期。

### 3. VFS 文件系统抽象
统一的文件系统接口，支持多种文件系统后端（ramfs、FAT32），提供管道实现 IPC。

### 4. 丰富的系统调用
实现了 40+ 系统调用，覆盖 POSIX 标准的核心子集，足以支持复杂用户程序的运行。

### 5. 模块化架构设计
清晰的模块分层：架构层 → 内存管理 → 任务管理 → 文件系统 → 系统调用，各模块松耦合。

## 📊 测试与验证

| 测试项 | 状态 | 说明 |
|--------|------|------|
| 内核引导 | ✅ | 正常引导至用户态 |
| 内存管理 | ✅ | 页表映射/解映射正确 |
| fork/exec/waitpid | ✅ | 进程生命周期完整 |
| 管道通信 | ✅ | 父子进程 IPC 正常 |
| 多线程 | ✅ | 线程创建与调度 |
| 信号处理 | ✅ | POSIX 信号机制 |
| 文件 I/O | ✅ | 标准读写操作 |
| 抢占式调度 | ✅ | 时间片轮转 |

## 📖 参考资料

- [rCore-Tutorial-v3](https://github.com/rcore-os/rCore-Tutorial-v3) - 清华大学开源OS教程
- [RISC-V Privileged Architecture Spec](https://riscv.org/technical/specifications/)
- [全国大学生计算机系统能力大赛](https://os.educg.net/)

## 📝 许可证

BSD 2-Clause License — 详见 [LICENSE](LICENSE) 文件

## 🤖 AI 工具声明

本项目在开发过程中使用了 **Claude Code (Anthropic)** / **DeepSeek-V4** 等 AI 工具辅助代码框架生成、文档编写和代码审查。详见 [DESIGN.md](DESIGN.md) 第9节。

## 📎 参考与致谢

本项目参考了 [rCore-Tutorial-v3](https://github.com/rcore-os/rCore-Tutorial-v3)（清华大学）的架构设计和实现思路，在此基础上进行了大量改进和扩展。详见 [DESIGN.md](DESIGN.md) 第10节。

## 👥 贡献者

OS Kernel Team

---

⭐ 如果这个项目对你有帮助，请给个 Star！
