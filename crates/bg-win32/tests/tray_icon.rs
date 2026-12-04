//! 托盘 HICON 构造(`bg_win32::tray::create_icon`)的取证。
//!
//! 纪律:
//! - **只喂自造的 RGBA 字节**,不读 `ui/ui_lib/slint/assets/logo.png`——bg-win32 不该知道
//!   UI 资产布局,测试也不该把资产文件当判据(资产换了测试就该继续绿)。
//! - **不调用 `tray::start`**:那会往机主的通知区挂一个真图标,属副作用红线(#32)。
//!   退场归还路径(`release_tray_icon`)由 `src/tray.rs` 的单元测试直接打,不借真托盘。
//! - 每个 `GetIconInfo` 拿到的位图都要 `DeleteObject`,图标句柄靠 `TrayIcon::Drop` 还。

#![cfg(windows)]

use bg_win32::tray::{self, IconRgba};
use windows::Win32::Graphics::Gdi::{DeleteObject, GetBitmapBits, GetObjectW, BITMAP, HGDIOBJ};
use windows::Win32::UI::WindowsAndMessaging::HICON;
use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

/// 自造一张 `w×h` 的 RGBA:每像素颜色按坐标可反推,alpha 由 `alpha_at` 给
/// (含"圆角处 alpha=0"的形状,正是黑角隐患要覆盖的那批像素)。
fn swatch(w: u32, h: u32) -> IconRgba {
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for y in 0..h {
        for x in 0..w {
            rgba.push((x * 37 + 11) as u8); // R
            rgba.push((y * 53 + 7) as u8); // G
            rgba.push(((x + y) * 29 + 3) as u8); // B
            rgba.push(alpha_at(x, y, w, h)); // A
        }
    }
    IconRgba::new(w, h, rgba).expect("自造像素必须长度合规")
}

/// 左上/右上两个"圆角"像素透明,其余不透明:蒙版若被写歪,这两处就是黑角。
fn alpha_at(x: u32, y: u32, w: u32, h: u32) -> u8 {
    let corner = (y == 0 && (x == 0 || x + 1 == w)) || (y + 1 == h && (x == 0 || x + 1 == w));
    if corner {
        0
    } else {
        255
    }
}

fn expect_bitmap(hb: windows::Win32::Graphics::Gdi::HBITMAP) -> (BITMAP, Vec<u8>) {
    unsafe {
        assert!(!hb.is_invalid(), "GetIconInfo 给的位图句柄无效");
        let mut bm = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(hb.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(std::ptr::addr_of_mut!(bm).cast()),
        );
        assert_eq!(
            got,
            std::mem::size_of::<BITMAP>() as i32,
            "GetObjectW 读不出 BITMAP(码 {:x})",
            windows::Win32::Foundation::GetLastError().0
        );
        let bytes = (bm.bmWidthBytes.max(0) as usize) * (bm.bmHeight.max(0) as usize);
        let mut bits = vec![0xAAu8; bytes];
        let read = GetBitmapBits(hb, bytes as i32, bits.as_mut_ptr().cast());
        assert_eq!(
            read as usize, bytes,
            "GetBitmapBits 只读了 {read}/{} 字节",
            bytes
        );
        (bm, bits)
    }
}

/// 蒙版必须是**按位打包**(每像素 1 位),不是"每像素 1 字节";并钉住
/// 交接口行宽(`mask_row_bytes`,DWORD 对齐)**不小于**系统存下来的行宽(WORD 对齐),
/// 内容还得是全 0。
///
/// 取宽度 5/16/33/128:5 与 16 上 winit 的字节数算法(`2·⌈w/16⌉`,见 src/tray.rs 的
/// [`tray::mask_row_bytes`] 头注)给 2、33 上给 6,而交接口按 DWORD 该是 4、8;
/// 更要紧的是它整串 mask 是"每像素 1 字节",被当位流读就是错位透明 → 黑角。
#[test]
fn mask_rows_are_bit_packed_and_dword_aligned() {
    for (w, h) in [(5u32, 3u32), (16, 4), (33, 2), (128, 2)] {
        let icon = swatch(w, h);
        // 期望值按字面列表钉死(不复制实现里的算式,否则这条断言只是自证)
        let expect_row_bytes = match w {
            5 => 4,    // 5 位 = 1 字节 → 补到 4
            16 => 4,   // 2 字节 → 补到 4
            33 => 8,   // 5 字节 → 补到 8
            128 => 16, // 16 字节,已对齐
            _ => unreachable!("测试只用上面四个宽度"),
        };
        assert_eq!(
            tray::mask_row_bytes(w),
            expect_row_bytes,
            "{w} 的 mask 行宽不是 DWORD 对齐的打包结果"
        );
        let held = tray::create_icon(&icon).expect("CreateIcon 必须成功");
        unsafe {
            let mut info = ICONINFO::default();
            GetIconInfo(HICON(held.raw() as *mut core::ffi::c_void), &mut info)
                .expect("GetIconInfo 失败");
            let (bm, bits) = expect_bitmap(info.hbmMask);
            let msg = format!("宽度 {w} 的蒙版位图");
            assert_eq!(bm.bmWidth as u32, w, "{msg}: 宽不对");
            assert_eq!(bm.bmHeight as u32, h, "{msg}: 高不对");
            assert_eq!(bm.bmBitsPixel, 1, "{msg}: 不是 1bpp 蒙版");
            // 真机测得:GDI **存** DDB 的行宽按 WORD 对齐(2·⌈w/16⌉),不是 DWORD。
            // 这条断言把那个事实钉住,免得以后有人拿我们的 DWORD 行宽去比 bmWidthBytes。
            assert_eq!(
                bm.bmWidthBytes as usize,
                (w as usize).div_ceil(16) * 2,
                "{msg}: 系统存储行的宽度变了(WORD 对齐的实测档)"
            );
            // 我们交进去的缓冲必须**盖得住**系统可能读的窗口:两种规矩都覆盖
            // (DWORD 交接口 ≥ WORD 存储口),这正是"全 0 + 打包"安全的原因。
            assert!(
                (bm.bmWidthBytes as usize) <= tray::mask_row_bytes(w),
                "{msg}: 供的缓冲比系统要读的还窄(winit 那类越界/错位读法)"
            );
            assert_eq!(
                bits.len(),
                (bm.bmWidthBytes as usize) * (h as usize),
                "{msg}: 读到的字节数与行宽×高不符"
            );
            assert!(
                bits.iter().all(|b| *b == 0),
                "{msg}: 蒙版非全 0 —— 透明该由 alpha 通道负责,蒙版再抠一遍就是黑角的另一头"
            );
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        }
        drop(held); // TrayIcon::Drop → DestroyIcon
    }
}

/// 颜色位:32bpp、BGRA、**自底向上**,alpha 通道原样保留。
/// 这条同时钉住两件事:① 没把 RGBA 当 BGRA 递进去(红蓝互换);
/// ② 没做行序翻转(托盘上会上下颠倒,正是 winit 那条链的第二个错)。
#[test]
fn color_bits_are_bottom_up_bgra_with_alpha_intact() {
    let (w, h) = (5u32, 3u32);
    let icon = swatch(w, h);
    let held = tray::create_icon(&icon).expect("CreateIcon 必须成功");
    unsafe {
        let mut info = ICONINFO::default();
        GetIconInfo(HICON(held.raw() as *mut core::ffi::c_void), &mut info)
            .expect("GetIconInfo 失败");
        assert!(info.fIcon.as_bool(), "CreateIcon 该给出图标(fIcon=TRUE)");
        let (bm, bits) = expect_bitmap(info.hbmColor);
        assert_eq!(bm.bmWidth as u32, w);
        assert_eq!(bm.bmHeight as u32, h);
        assert_eq!(bm.bmBitsPixel, 32, "颜色位必须是 32bpp(带 alpha)");
        assert_eq!(bm.bmWidthBytes as usize, (w as usize) * 4);
        for y in 0..h {
            for x in 0..w {
                // 自底向上:源图的第 y 行落在位图的第 (h-1-y) 行
                let dst = ((h as usize - 1 - y as usize) * w as usize + x as usize) * 4;
                let src = ((y as usize) * w as usize + x as usize) * 4;
                let (r, g, b, a) = (
                    icon.rgba[src],
                    icon.rgba[src + 1],
                    icon.rgba[src + 2],
                    icon.rgba[src + 3],
                );
                assert_eq!(
                    &bits[dst..dst + 4],
                    &[b, g, r, a][..],
                    "像素({x},{y}) 的颜色位不对:期望 BGRA=({b},{g},{r},{a}),实得 {:#?}",
                    &bits[dst..dst + 4]
                );
            }
        }
        let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
    }
    drop(held);
}

/// 长度不符 / 零尺寸必须**报错**,不是"少给像素就当没给":
/// 静默退回占位图等于把机主抱怨的那张空图重新挂回去。
#[test]
fn malformed_pixels_are_rejected_not_falled_back() {
    // new() 把关
    let e = IconRgba::new(4, 2, vec![0u8; 4 * 2 * 4 - 1]).expect_err("少一个像素必须拒");
    assert!(e.to_string().contains("宽×高×4"), "拒语要点名长度规矩: {e}");
    let e = IconRgba::new(0, 1, Vec::new()).expect_err("零宽必须拒");
    assert!(e.to_string().contains("宽×高×4"), "零宽也要拒: {e}");
    // 绕过 new() 手搓的结构,create_icon 自己还得再把关(字段是 pub,不能信)
    let bad = IconRgba {
        width: 3,
        height: 3,
        rgba: vec![7u8; 3 * 3 * 4 + 4],
    };
    let e = tray::create_icon(&bad).expect_err("长度不符不得进 CreateIcon");
    assert!(
        e.to_string().contains("宽×高×4"),
        "拒语要上抛而不是造个歪图: {e}"
    );
}
