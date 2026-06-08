# riscv64-kernel — RISC-V 64位操作系统内核

全国大学生计算机系统能力大赛 · OS内核实现赛道 参赛作品

## 功能特性

- Sv39虚拟内存管理（三级页表 + buddy帧分配）
- 进程管理：fork/exec/waitpid，Round-Robin调度
- 文件系统：VFS + ramfs + 管道IPC
- 30+系统调用
- UART串口驱动
- 5个用户态测试程序

## 快速开始

### 环境
- Rust nightly, riscv64gc-unknown-none-elf target
- QEMU 7.0+ (qemu-system-riscv64)

### 编译运行
```bash
cargo build --target riscv64gc-unknown-none-elf --release
qemu-system-riscv64 -machine virt -nographic \
  -kernel target/riscv64gc-unknown-none-elf/release/riscv64-kernel
```

## 项目结构
```
src/
├── main.rs              # 内核入口
├── arch/riscv/          # 架构相关(启动/陷阱/上下文切换)
├── mm/                  # 内存管理(页表/帧分配/堆)
├── task/                # 进程管理(PCB/调度/信号)
├── fs/                  # 文件系统(VFS/ramfs/管道)
└── driver/              # 设备驱动(UART)
user/src/bin/            # 用户程序
```

## 参考

本项目参考了 [rCore-Tutorial-v3](https://github.com/rcore-os/rCore-Tutorial-v3) 的教程和设计思路。

## 协议

BSD 2-Clause License
