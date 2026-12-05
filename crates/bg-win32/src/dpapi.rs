//! DPAPI(当前用户域)原语。**2026-12-05 机主定案(DECISIONS D48):凭据一律明文便携,
//! 不引入机器绑定** —— 沿用旧仓 ADR-0004(已接受明文便携、删除 DPAPI 读写)的口径。
//!
//! 本模块**刻意保留但没有任何消费方**:它是历史件,不是"待接的能力"。
//! 谁哪天为了"看起来更安全"把 token 接上 DPAPI,等于同时造出三件坏事:
//! ① 换机/重装系统后凭据自己失效(便携根的意义就没了);② 旧仓已经明确撤销过这条路,
//! 翻案得机主点头;③ 遮罩(masked/sensitive)是**显示与外发策略**,不是加密 —— 一旦存成密文,
//! 界面就会一边说"明文便携"一边偷偷绑机器,账实不符(档案 #28 同族:把口径当事实)。
//! 真要加密,先改 ADR 与本文,再谈接线。

/// 加密。`entropy` 给模块级附加域,防同用户跨模块读取。
#[cfg(windows)]
pub fn protect(data: &[u8], entropy: Option<&[u8]>, desc: &str) -> crate::Result<Vec<u8>> {
    crypt(data, entropy, desc, true)
}

#[cfg(windows)]
pub fn unprotect(blob: &[u8], entropy: Option<&[u8]>, desc: &str) -> crate::Result<Vec<u8>> {
    crypt(blob, entropy, desc, false)
}

#[cfg(not(windows))]
pub fn protect(_: &[u8], _: Option<&[u8]>, _: &str) -> crate::Result<Vec<u8>> {
    Err(crate::Error::NotWired {
        api: "CryptProtectData",
    })
}

#[cfg(not(windows))]
pub fn unprotect(_: &[u8], _: Option<&[u8]>, _: &str) -> crate::Result<Vec<u8>> {
    Err(crate::Error::NotWired {
        api: "CryptUnprotectData",
    })
}

#[cfg(windows)]
fn crypt(
    input: &[u8],
    entropy: Option<&[u8]>,
    desc: &str,
    protect: bool,
) -> crate::Result<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let desc_w = crate::utf16(desc);
    let ent_blob = entropy.map(|e| CRYPT_INTEGER_BLOB {
        cbData: e.len() as u32,
        pbData: e.as_ptr() as *mut u8,
    });
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let p_ent = ent_blob.as_ref().map(|b| b as *const CRYPT_INTEGER_BLOB);
    let api = if protect {
        "CryptProtectData"
    } else {
        "CryptUnprotectData"
    };

    let res = unsafe {
        if protect {
            CryptProtectData(
                &in_blob,
                PCWSTR(desc_w.as_ptr()),
                p_ent,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        } else {
            CryptUnprotectData(
                &in_blob,
                None,
                p_ent,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        }
    };
    res.map_err(|e| crate::Error::Win32 {
        api,
        code: e.code().0 as u32,
    })?;
    let out =
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out_blob.pbData as *mut core::ffi::c_void)));
    }
    Ok(out)
}
