//! 提取轨的 GDI 账:`GetGuiResources` 读的是**整进程**对象数,所以本文件
//! 单独一个测试二进制、而且**只有一个 `#[test]`**(同 `tray_icon_gdi_handles.rs` 的口径):
//! libtest 每个测试一条线程,与 `tests/iconfile.rs`、`src/tray.rs` 那批并行跑就会互相扰动。
//!
//! 判据三段:
//! 1. **仪表要有读数** —— 自造托盘图标(实测每个占 2 个 GDI 对象)必须让计数涨起来,
//!    否则"没涨"只是数不到;
//! 2. **暖机的那笔账要认下来** —— 进程第一次走这条链会留下固定开销(实测 GDI 0→4、USER 0→2,
//!    而只碰一次裸画布不涨,说明是图标加载路径的**一次性**系统开销),基线取暖机之后;
//! 3. **之后连抓不许再涨** —— 同文件重复、换档、换文件、走失败档,四路都数一遍。
//!
//! 红线:不碰真托盘(不给机主通知区塞图标),提取的对象必须由函数自己还干净。

#![cfg(windows)]

use bg_win32::{iconfile, tray};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS,
};

fn gdi() -> i64 {
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) as i64 }
}

fn user() -> i64 {
    unsafe { GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS) as i64 }
}

fn sys(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("System32")
        .join(name)
}

fn swatch(side: u32) -> tray::IconRgba {
    let mut rgba = vec![0u8; (side as usize) * (side as usize) * 4];
    for (i, byte) in rgba.iter_mut().enumerate() {
        *byte = (i * 31 + 7) as u8;
    }
    rgba[3] = 0; // 留一个透明像素:蒙版与 alpha 的分工正是这条链要走的
    tray::IconRgba::new(side, side, rgba).expect("自造像素必须长度合规")
}

#[test]
fn gdi_and_user_objects_do_not_drift_across_extractions() {
    let cmd = sys("cmd.exe");
    let notepad = sys("notepad.exe");
    let shell32 = sys("shell32.dll");
    let iconless = sys("kernel32.dll");
    let ghost = std::env::temp_dir().join(format!("bg-iconfile-gdi-{}", std::process::id()));

    // ① 仪表灵敏度:同时造 8 个托盘图标(每个占颜色位 + 蒙位两个对象)必须涨。
    let cold = gdi();
    let held: Vec<_> = (0..8)
        .map(|_| tray::create_icon(&swatch(24)).expect("造图标"))
        .collect();
    let busy = gdi();
    assert!(
        busy >= cold + 8,
        "持有 8 个图标只涨了 {}/{},计数读不到位图对象 → 判据失效",
        busy - cold,
        8
    );
    drop(held);

    // ② 暖机:第一次走这条链留下的是**一次性**系统开销,基线从这之后算。
    iconfile::from_pe_file(&cmd, 32).expect("cmd.exe 必须提得出图标");
    let (base_g, base_u) = (gdi(), user());

    // ③ 四路连抓:同文件同档 ×64、换档、换文件、失败档。
    for _ in 0..64 {
        iconfile::from_pe_file(&cmd, 32).expect("重复提取必须成功");
    }
    let after_repeat = gdi();
    for side in [16u32, 24, 32, 48, 64, 128, 256] {
        iconfile::from_pe_file(&cmd, side).expect("每个档都要成");
    }
    for path in [&cmd, &notepad, &shell32] {
        for side in [32u32, 256] {
            iconfile::from_pe_file(path, side).expect("换文件也要成");
        }
    }
    for bad in [&ghost, &iconless] {
        assert!(iconfile::from_pe_file(bad, 32).is_err(), "失败档也要有账");
    }

    let (end_g, end_u) = (gdi(), user());
    assert_eq!(
        end_g, base_g,
        "GDI 对象漂移:暖机基线 {base_g} → 重复后 {after_repeat} → 全部动作后 {end_g}(一次也没还干净?)"
    );
    assert_eq!(end_u, base_u, "USER 对象漂移:{base_u} → {end_u}");
    // 兜住"先涨后还"的假象:峰值也不许留债(计数在循环中间读过一次)。
    assert_eq!(
        after_repeat,
        base_g,
        "同文件重复 64 次就涨了 {}",
        after_repeat - base_g
    );
}
