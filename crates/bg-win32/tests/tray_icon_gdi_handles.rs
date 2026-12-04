//! 图标句柄的账:造一个就得还一个,反复造/还不许让 GDI 对象数漂移。
//!
//! 为什么单独一个测试二进制、而且**只有一个 `#[test]`**:
//! `GetGuiResources` 读的是**整进程**的 GDI 对象数,同进程里任何并行的测试(包括
//! `tray_icon.rs` 里 GetIconInfo 出来的位图)都在动这本账。libtest 默认每个 `#[test]`
//! 一条线程,所以这里把三个阶段串成一个测试顺序跑,判据才只属于自己的动作。
//!
//! 红线:不碰真托盘(`tray::start` 会往机主通知区挂图标),像素全部自造。

#![cfg(windows)]

use bg_win32::tray;
use windows::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};

fn gdi_objects() -> i64 {
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) as i64 }
}

fn swatch(w: u32, h: u32) -> tray::IconRgba {
    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    for (i, byte) in rgba.iter_mut().enumerate() {
        *byte = (i * 7 + 3) as u8;
    }
    rgba[3] = 0; // 留一个透明像素:蒙版与 alpha 的分工正是被测的那条线
    tray::IconRgba::new(w, h, rgba).expect("自造像素必须长度合规")
}

/// 三个阶段:①造一个 → 还;②同时持有一批 → 分批还完;③小额反复造/还。
/// 每段结束都必须回到基线 —— 这就是"托盘不会每次刷新漏一个 GDI 对象"的证据。
///
/// 真机测得(本测试跑出来的账):一个 `CreateIcon` 的 32bpp 图标占 **2** 个 GDI 对象
/// (颜色位图 + 蒙版位图,HICON 本身不另计);纯控制台进程的基线**本来就是 0**,
/// 所以判据只能用"造完必须涨、还完必须回到基线",不能用"基线非 0"。
#[test]
fn gdi_debts_are_paid_back_on_every_drop() {
    let base = gdi_objects();

    // ① 单个:真资产同尺寸(128×128)
    let held = tray::create_icon(&swatch(128, 128)).expect("CreateIcon 必须成功");
    let during = gdi_objects();
    assert!(
        during > base,
        "造了图标却没多占 GDI 对象({base}→{during}):计数读不到图标,判据失效"
    );
    drop(held);
    let back = gdi_objects();
    assert_eq!(back, base, "DestroyIcon 没把账还掉:{base} → {back}");

    // ② 批量持有 → 分批归还:每一步都该看见账往下走
    let mut held: Vec<tray::TrayIcon> = Vec::new();
    for _ in 0..8 {
        held.push(tray::create_icon(&swatch(32, 32)).expect("CreateIcon 必须成功"));
    }
    let peak = gdi_objects();
    assert!(
        peak - base >= 8,
        "同时持有 8 个图标只涨了 {}/8 个对象:每个图标至少该占 1 个(实测 2 个)?",
        peak - base
    );
    for _ in 0..4 {
        held.pop().expect("持有列表该有东西");
    }
    let mid = gdi_objects();
    assert!(
        mid < peak && mid > base,
        "还掉 4 个之后账没收:{peak} → {mid}(应落在 {base} 与 {peak} 之间)"
    );
    held.clear();
    let back = gdi_objects();
    assert_eq!(back, base, "全部归还后没回到基线(多占 {} 个)", back - base);

    // ③ 小额 churn:64 轮造/还之后总量不得抬高
    for _ in 0..64 {
        let i = tray::create_icon(&swatch(16, 16)).expect("CreateIcon 必须成功");
        drop(i);
    }
    let after = gdi_objects();
    assert_eq!(after, base, "64 轮造/还之后仍占着 {} 个", after - base);
}
