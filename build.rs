use std::fs;
use std::path::Path;

fn main() {
    // Ensure we're building for the correct target
    let target = std::env::var("TARGET").unwrap_or_default();
    if target != "riscv64gc-unknown-none-elf" {
        println!("cargo:warning=Building for {}, expected riscv64gc-unknown-none-elf", target);
    }

    // Add linker script from project root
    let linker_script = Path::new("linker.ld");
    if linker_script.exists() {
        println!("cargo:rustc-link-arg=-T{}", linker_script.display());
    }

    // Re-run build.rs if linker script changes
    println!("cargo:rerun-if-changed=linker.ld");
    println!("cargo:rerun-if-changed=build.rs");

    // Include user programs in kernel binary
    embed_user_apps();
}

fn embed_user_apps() {
    let user_bin_dir = Path::new("user/target/riscv64gc-unknown-none-elf/release");
    let apps_dir = Path::new("src/apps");

    if !user_bin_dir.exists() {
        println!("cargo:warning=User binary directory not found. Run 'make user' first.");
        return;
    }

    // Create apps directory if it doesn't exist
    if !apps_dir.exists() {
        fs::create_dir_all(apps_dir).ok();
    }

    println!("cargo:rerun-if-changed=user/");
    println!("cargo:rustc-link-arg=-Tsrc/linker.ld");
}
