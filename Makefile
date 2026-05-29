# RISC-V 64-bit OS Kernel Makefile
# For National University Computer System Capability Contest

# Toolchain configuration
TARGET         := riscv64gc-unknown-none-elf
MODE           := release
KERNEL_NAME    := kernel
KERNEL_ELF     := target/$(TARGET)/$(MODE)/$(KERNEL_NAME)
KERNEL_BIN     := $(KERNEL_ELF).bin
DISASM         ?= -x

# User program configuration
USER_DIR       := user
USER_TARGET    := riscv64gc-unknown-none-elf
USER_BUILD     := $(USER_DIR)/target/$(USER_TARGET)/release

# QEMU configuration
QEMU           := qemu-system-riscv64
QEMU_FLAGS     := -machine virt \
                  -nographic \
                  -bios ../bootloader/rustsbi-qemu.bin \
                  -kernel $(KERNEL_BIN)

# Board configuration
BOARD          ?:= qemu
SBI            ?:= rustsbi

# Build targets
.PHONY: all build run debug clean user apps

all: kernel

kernel: $(KERNEL_BIN)

$(KERNEL_BIN): $(KERNEL_ELF)
	@rust-objcopy --strip-all -O binary $< $@

$(KERNEL_ELF): src/main.rs
	@echo "Building kernel for $(TARGET)..."
	cargo build --target $(TARGET) --$(MODE)

build:
	@echo "Building kernel..."
	cargo build --target $(TARGET) --$(MODE)

user:
	@echo "Building user programs..."
	cd $(USER_DIR) && cargo build --target $(USER_TARGET) --release

run: $(KERNEL_BIN)
	@echo "Running kernel in QEMU..."
	$(QEMU) $(QEMU_FLAGS)

debug: $(KERNEL_BIN)
	@echo "Running kernel in QEMU with debug..."
	$(QEMU) $(QEMU_FLAGS) -s -S

clean:
	@cargo clean
	@cd $(USER_DIR) && cargo clean

test:
	@echo "Running kernel tests..."
	cargo test --target $(TARGET) --$(MODE)

fmt:
	@cargo fmt

check:
	@cargo check --target $(TARGET)

clippy:
	@cargo clippy --target $(TARGET) -- -D warnings

.PHONY: all build run debug clean test fmt check clippy kernel user
