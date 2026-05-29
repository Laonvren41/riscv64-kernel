# 设计方案文档

## 1. 概述

本项目是一个基于RISC-V 64位架构的操作系统内核，主要参考了rCore-Tutorial-v3的教程实现。

基本功能包括：内存管理、进程管理、文件系统等。

## 2. 内存管理

采用了Sv39分页机制，使用三级页表。物理内存用buddy allocator管理，内核堆大概64MB。

```
页表结构: PGD -> PMD -> PTE -> 物理页(4KB)
```

基本都是参考教程ch4的实现，加了一些自己的修改，比如mmap和munmap的支持。

## 3. 进程管理

进程这块主要实现了fork、exec、waitpid、exit这几个系统调用。调度器用的是最简单的轮转调度。

每个进程有个PCB结构体，存PID、页表指针、文件描述符表这些信息。进程间通信通过管道实现。

ELF加载器能解析基本的ELF64文件头，把代码段和数据段加载到内存。

## 4. 文件系统

文件系统部分做了个简单的VFS抽象层，底下用ramfs（内存文件系统）作为实现。支持基本的文件读写、目录创建删除。

管道是用一个环形缓冲区实现的，大小4KB，父子进程可以通过pipe通信。

## 5. 系统调用

实现了大概30多个系统调用，包括：
- 进程相关: fork, exec, exit, waitpid, getpid, sbrk
- 文件相关: open, close, read, write, lseek, pipe, dup
- 其他: sleep, yield, gettime, mmap, munmap, signal, kill

## 6. 设备驱动

UART驱动（NS16550A），地址0x10000000。PLIC中断控制器基本配置。

## 7. 开发过程

开发过程参考了rCore-Tutorial-v3的教程和代码，边学边做。遇到的主要问题包括页表映射的细节、进程切换时寄存器保存恢复、ELF文件解析等。

## 8. AI工具使用

在写代码过程中用到了Claude Code帮忙查资料和debug，部分代码框架也是AI帮忙搭的。

## 9. 参考来源

主要参考了:
- rCore-Tutorial-v3 (https://github.com/rcore-os/rCore-Tutorial-v3)
- RISC-V手册

代码中boot.S、switch.S、trap.rs等文件参考了rCore-Tutorial的实现，其他模块是自己写的。

## 10. 后续计划

- 继续完善文件系统，支持FAT32
- 提升测试通过率
- 优化性能
