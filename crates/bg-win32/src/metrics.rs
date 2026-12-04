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

/// 小图标(托盘/任务栏)边长,物理像素 = `GetSystemMetrics(SM_CXSMICON)`。
///
/// 为什么要问系统而不是写死 16:托盘按当前 DPI 取 SM_CXSMICON(100% → 16、150% → 24、
/// 200% → 32),给**等尺寸**的 HICON 时 shell 不必再缩放,边缘才不糊;拿 128×128 直接挂
/// 上去,shell 自己做的 8:1 缩小会把描边与圆角糊掉。
/// 返回 0 = 指标读不到(极少见),调用方按"无数据"自选档位,**不拿 0 去建图标**
/// (`IconRgba::new` 会拒零尺寸,那是正确行为,不是要绕的坑)。
#[cfg(windows)]
pub fn small_icon_size() -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
    let v = unsafe { GetSystemMetrics(SM_CXSMICON) };
    if v > 0 {
        v as u32
    } else {
        0
    }
}

#[cfg(not(windows))]
pub fn small_icon_size() -> u32 {
    0
}
