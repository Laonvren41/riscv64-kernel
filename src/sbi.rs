// SBI接口封装

pub fn console_putchar(c: u8) {
    #[allow(deprecated)]
    sbi_rt::legacy::console_putchar(c as usize);
}

pub fn set_timer(stime_value: u64) {
    sbi_rt::set_timer(stime_value);
}

pub fn shutdown(_failure: bool) -> ! {
    sbi_rt::system_reset(sbi_rt::Shutdown, sbi_rt::NoReason);
    unreachable!()
}
