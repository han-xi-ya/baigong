//! 进程内存度量:S5 判据(峰值工作集)与更新雷达面板的常驻显示。

/// 当前进程峰值工作集(MB);失败 -1(调用方按"无数据"处理)。
#[cfg(windows)]
pub fn peak_working_set_mb() -> f64 {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Pmc {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_nonpaged_pool_usage: usize,
        quota_nonpaged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }
    unsafe extern "system" {
        fn K32GetProcessMemoryInfo(process: *mut core::ffi::c_void, pps: *mut Pmc, cb: u32) -> i32;
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
    }
    let mut pmc = Pmc {
        cb: std::mem::size_of::<Pmc>() as u32,
        ..Default::default()
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 {
        pmc.peak_working_set_size as f64 / 1048576.0
    } else {
        -1.0
    }
}

#[cfg(not(windows))]
pub fn peak_working_set_mb() -> f64 {
    -1.0
}
