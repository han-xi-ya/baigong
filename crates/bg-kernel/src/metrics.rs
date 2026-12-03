//! 度量转发:UI 常驻 RSS 显示与 spike 判据的单一入口。

/// 峰值工作集 MB(-1 = 平台不支持/失败)。
pub fn peak_working_set_mb() -> f64 {
    bg_win32::metrics::peak_working_set_mb()
}
