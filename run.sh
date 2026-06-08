#!/bin/bash
# 编译并运行内核

set -e
echo "=== 编译内核 ==="
cargo build --target riscv64gc-unknown-none-elf --release

echo "=== 启动 QEMU ==="
"/c/Program Files/qemu/qemu-system-riscv64" \
    -machine virt -nographic \
    -kernel target/riscv64gc-unknown-none-elf/release/riscv64-kernel
