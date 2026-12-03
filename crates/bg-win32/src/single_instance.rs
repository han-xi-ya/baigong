//! 全局命名 Mutex 单实例锁(hanxi 单实例语义对应物)。

/// 持有即独占;Drop 释放(句柄关闭即 OS 兜底)。
pub struct SingleInstance {
    _handle: crate::OwnedHandle,
}

/// 抢全局互斥。返回 `Ok(None)` = 已有实例在跑(调用方应唤窗后退出)。
#[cfg(windows)]
pub fn acquire(name: &str) -> crate::Result<Option<SingleInstance>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    let utf = utf16(name);
    unsafe {
        let h =
            CreateMutexW(None, false, PCWSTR(utf.as_ptr())).map_err(|e| crate::Error::Win32 {
                api: "CreateMutexW",
                code: e.code().0 as u32,
            })?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(h);
            return Ok(None);
        }
        Ok(Some(SingleInstance {
            _handle: crate::OwnedHandle::from_raw(h.0 as isize),
        }))
    }
}

#[cfg(not(windows))]
pub fn acquire(_name: &str) -> crate::Result<Option<SingleInstance>> {
    Ok(Some(SingleInstance {
        _handle: crate::OwnedHandle::from_raw(0),
    }))
}

pub(crate) fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
