// panic处理和语言项

use crate::sbi;
use core::panic::PanicInfo;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    if let Some(loc) = info.location() {
        error!("PANIC at {}:{}", loc.file(), loc.line());
    }
    let msg = info.message();
    error!("  message: {}", msg);
    sbi::shutdown(true);
}
