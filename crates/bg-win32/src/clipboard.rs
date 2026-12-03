//! 系统剪贴板写入(CF_UNICODETEXT)——「复制文本」类动作的统一出口。

use crate::{Error, Result};

/// 把文本写入剪贴板(替换全部现有内容)。
/// SetClipboardData 成功后内存句柄归系统托管(此后不得 GlobalFree);
/// 任何一步失败都映射为 [`Error::Win32`],不谎报 Ok。非 Windows 返回 [`Error::NotWired`]。
#[cfg(windows)]
pub fn set_text(text: &str) -> Result<()> {
    use windows::core::Error as WinError;
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    // CF_UNICODETEXT 线格式 = UTF-16 含尾 NUL,字节数按 u16 计。
    let utf = crate::utf16(text);
    let byte_len = utf.len() * std::mem::size_of::<u16>();
    let werr = |api: &'static str, e: WinError| Error::Win32 {
        api,
        code: e.code().0 as u32,
    };

    unsafe { OpenClipboard(None) }.map_err(|e| werr("OpenClipboard", e))?;

    // 占有剪贴板之后的每一步失败路径都必须走到末尾的 CloseClipboard。
    let staged: Result<HGLOBAL> = (|| unsafe {
        EmptyClipboard().map_err(|e| werr("EmptyClipboard", e))?;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len).map_err(|e| werr("GlobalAlloc", e))?;
        let dst = GlobalLock(hmem);
        if dst.is_null() {
            // GlobalLock 只设 last error 不返码(同 lib.rs::last_error 的适用面)。
            let err = Error::Win32 {
                api: "GlobalLock",
                code: crate::last_error(),
            };
            let _ = GlobalFree(Some(hmem));
            return Err(err);
        }
        std::ptr::copy_nonoverlapping(utf.as_ptr() as *const u8, dst as *mut u8, byte_len);
        // GlobalUnlock 的返回值有歧义:对象已处于未锁状态时它也返回 FALSE,且不一定置
        // last error(实测 code=0)。Windows 剪贴板范式是"锁→写→解",真正没解开会由
        // SetClipboardData 报 ERROR_LOCK_FAILED,故此处不据返回值判失败(句柄仍归 staged 路径管)。
        let _ = GlobalUnlock(hmem);
        Ok(hmem)
    })();

    let handed = staged.and_then(|hmem| unsafe {
        SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hmem.0)))
            .map(|_| ())
            .map_err(|e| {
                // 移交失败 = 句柄还没脱手,此处释放防泄漏;成功后所有权归剪贴链。
                let _ = GlobalFree(Some(hmem));
                werr("SetClipboardData", e)
            })
    });
    let closed = unsafe { CloseClipboard() }.map_err(|e| werr("CloseClipboard", e));
    // 主错优先:移交自身的错误不被收尾的关闭错误覆盖。
    handed.and(closed)
}

#[cfg(not(windows))]
pub fn set_text(_text: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "OpenClipboard",
    })
}
