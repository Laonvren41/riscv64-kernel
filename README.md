# riscv64-kernel

基于RISC-V 64的操作系统内核，参加全国大学生计算机系统能力大赛OS内核实现赛道。

## 功能

- Sv39分页虚拟内存
- 进程管理(fork/exec/waitpid)
- 简单的文件系统(ramfs)
- 管道IPC
- UART串口驱动
- 30+系统调用

## 运行

需要Rust nightly和QEMU。

```bash
# 安装RISC-V目标
rustup target add riscv64gc-unknown-none-elf

# 编译
make user   # 用户程序
make kernel # 内核

# QEMU运行
make run
```

## 结构

```
src/
├── main.rs
├── arch/riscv/    # 架构相关(boot.S, trap, switch)
├── mm/            # 内存管理
├── task/          # 进程管理
├── fs/            # 文件系统
├── sync/          # 锁
└── driver/        # 驱动
user/              # 用户程序
```

## 参考

参考了rCore-Tutorial-v3的实现，在此基础上做了一些修改。

## 协议

BSD 2-Clause
