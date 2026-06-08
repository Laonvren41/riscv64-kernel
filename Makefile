# RISC-V 64-bit OS Kernel Makefile

TARGET    := riscv64gc-unknown-none-elf
MODE      := release
KERNEL_ELF := target/$(TARGET)/$(MODE)/riscv64-kernel

QEMU      := /c/Program\ Files/qemu/qemu-system-riscv64
QEMU_FLAGS := -machine virt -nographic -kernel $(KERNEL_ELF)

.PHONY: all build run clean

all: build

build:
	cargo build --target $(TARGET) --$(MODE)

run: build
	$(QEMU) $(QEMU_FLAGS)

debug: build
	$(QEMU) $(QEMU_FLAGS) -s -S

clean:
	cargo clean
