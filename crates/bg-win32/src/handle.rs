//! 句柄边界:`windows` 的 HANDLE 系类型不得出 crate,统一折算为 isize。
//! 0 / -1 视为无效(与 Win32 语义一致)。

/// 进程/线程/作业/管道等内核对象的裸句柄包装。
/// 约定:拥有权在类型上表达(命名 `OwnedHandle`),借用处直接传 `isize`。
#[derive(Debug)]
pub struct OwnedHandle {
    raw: isize,
}

// 内核句柄天然可跨线程传递;真正约束在用法(JobObject 限额等)。
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl OwnedHandle {
    pub(crate) fn from_raw(raw: isize) -> Self {
        Self { raw }
    }

    pub fn raw(&self) -> isize {
        self.raw
    }

    pub fn is_invalid(&self) -> bool {
        self.raw == 0 || self.raw == -1
    }
}

#[cfg(windows)]
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.is_invalid() {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(
                    windows::Win32::Foundation::HANDLE(self.raw as *mut core::ffi::c_void),
                );
            }
        }
    }
}
