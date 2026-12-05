//! 运行期提取轨(`bg_win32::iconfile::from_pe_file`)的取证。
//!
//! 纪律:
//! - **只用本机已有的真 PE** 与临时造的文本文件;不装软件、不提权、不碰机主在跑的实例(红线 #32);
//! - 造出来的临时件带 pid 命名、测完即删;
//! - 断言只看**形状与出声**(尺寸/像素数/alpha 有非零、失败落对档),不钉具体像素值:
//!   厂商什么时候换图标不是我们能管的,换了也还是"有图",判据该继续绿。
//!
//! 蒙版读法与 alpha 保真那两条要碰私有环节,放在 `src/iconfile.rs` 的 `imp::calibration`;
//! GDI 对象不漂移的账单独一个测试二进制(`tests/iconfile_gdi_handles.rs`),因为
//! `GetGuiResources` 读的是整进程计数,与这里的并行测试同跑会互相扰动。

#![cfg(windows)]

use bg_win32::iconfile::{self, ExtractError};
use bg_win32::tray::{self, IconRgba};
use std::path::{Path, PathBuf};

fn sys(name: &str) -> PathBuf {
    PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("System32")
        .join(name)
}

/// 一次提取的形状闸:尺寸等于请求、像素数等于 `w*h*4`、alpha 有非零像素、
/// 且不是"整张一个颜色"(那与空白图同样没用)。
fn check_shape(path: &Path, side: u32) -> IconRgba {
    let icon = iconfile::from_pe_file(path, side)
        .unwrap_or_else(|e| panic!("{}@{side} 必须提得出图标: {e}", path.display()));
    assert_eq!(
        (icon.width, icon.height),
        (side, side),
        "返回尺寸必须等于请求值"
    );
    assert_eq!(
        icon.rgba.len(),
        (side as usize) * (side as usize) * 4,
        "像素数必须等于 w×h×4"
    );
    let px = icon.rgba.as_chunks::<4>().0;
    let opaque = px.iter().filter(|p| p[3] != 0).count();
    assert!(
        opaque > px.len() / 100,
        "{}@{side}:alpha 几乎全零({opaque}/{})",
        path.display(),
        px.len()
    );
    // 透明像素不许留颜色(按预乘读这份缓冲的消费方会把它们画成实心块)。
    assert!(
        px.iter().all(|p| p[3] != 0 || p[..3] == [0, 0, 0]),
        "{}@{side}:透明像素的 RGB 没清干净",
        path.display()
    );
    assert!(
        !px.iter().all(|p| p == &px[0]),
        "{}@{side}:整张一个颜色,等于没取到图",
        path.display()
    );
    icon
}

/// 本机真 PE:多个文件、多个档位都要形状合格(含 256 的 PNG 档与 16 的老档)。
#[test]
fn real_pes_land_on_the_requested_size() {
    for (name, side) in [
        ("cmd.exe", 16u32),
        ("cmd.exe", 32),
        ("cmd.exe", 256),
        ("notepad.exe", 32),
        ("shell32.dll", 48),
        ("shell32.dll", 256),
    ] {
        check_shape(&sys(name), side);
    }
}

/// 只读承诺:提取不许动目标文件的长度、创建时间与修改时间。
/// (atime 会动 —— 那是"读了一个文件"的账,`std::fs::read` 同样会动,不是写入。)
#[test]
fn extracting_leaves_the_target_untouched() {
    for name in ["cmd.exe", "shell32.dll"] {
        let path = sys(name);
        let before = std::fs::metadata(&path).unwrap();
        check_shape(&path, 48);
        let after = std::fs::metadata(&path).unwrap();
        assert_eq!(before.len(), after.len(), "{name} 长度被改了");
        assert_eq!(
            before.modified().ok(),
            after.modified().ok(),
            "{name} 的修改时间被改了"
        );
        assert_eq!(
            before.created().ok(),
            after.created().ok(),
            "{name} 的创建时间被改了"
        );
    }
}

/// 失败档 1:不存在的路径(不建任何文件,只用一个必然不存在的名字)。
#[test]
fn missing_file_has_its_own_bucket() {
    let ghost = std::env::temp_dir().join(format!("bg-iconfile-ghost-{}", std::process::id()));
    let err = iconfile::from_pe_file(&ghost, 32).expect_err("不存在的路径必须报错");
    assert!(matches!(err, ExtractError::FileNotFound { .. }), "{err}");
    assert!(err.to_string().contains("不存在"), "报错要说人话: {err}");
}

/// 失败档 2:在场的文件但不是 PE(系统 ini、hosts、临时造的文本文件、以及一个假 .exe)。
#[test]
fn non_pe_targets_are_reported_as_not_pe() {
    let root = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()));
    let tag = std::process::id();
    let dir = std::env::temp_dir().join(format!("bg-iconfile-{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let text = dir.join("plain.txt");
    std::fs::write(&text, b"this is a text file, not an image\n").unwrap();
    let fake_exe = dir.join("fake.exe");
    std::fs::write(&fake_exe, [0u8; 64]).unwrap();

    let mut judged = 0;
    for path in [
        root.join("system.ini"),
        root.join("System32\\drivers\\etc\\hosts"),
        text.clone(),
        fake_exe.clone(),
    ] {
        if !path.exists() {
            continue;
        }
        let err = match iconfile::from_pe_file(&path, 32) {
            Ok(_) => panic!("{} 不是 PE,却提出了图标", path.display()),
            Err(e) => e,
        };
        match err {
            ExtractError::NotPe { code, .. } => {
                // 193 = ERROR_BAD_EXE_FORMAT:加载器认不下这个头。
                assert_eq!(code, 193, "{} 报的码应是 193,实际 {code}", path.display());
                judged += 1;
            }
            other => panic!("{} 应报 NotPe,实际 {other}", path.display()),
        }
    }
    assert!(
        judged >= 2,
        "至少要有两个非 PE 样本落到这一档,实际 {judged}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 失败档 2 的另一半:目录不是文件,也不许当"没图标"糊过去(`code: 0` = 加载器没参与)。
#[test]
fn directory_target_is_not_an_icon_source() {
    let err = iconfile::from_pe_file(&std::env::temp_dir(), 32).expect_err("目录必须报错");
    assert!(matches!(err, ExtractError::NotPe { code: 0, .. }), "{err}");
}

/// 失败档 3:真 PE 但没有图标资源 —— 系统里现成的不带图标 dll。
#[test]
fn iconless_pe_has_its_own_bucket() {
    let mut judged = 0;
    for name in ["kernel32.dll", "msvcrt.dll", "win32u.dll"] {
        let path = sys(name);
        if !path.exists() {
            continue;
        }
        match iconfile::from_pe_file(&path, 32) {
            Err(e @ ExtractError::NoIconResource { .. }) => {
                assert!(e.to_string().contains("没有可用的图标资源"), "{e}");
                judged += 1;
            }
            Err(other) => panic!("{} 应报 NoIconResource,实际 {other}", path.display()),
            Ok(_) => panic!(
                "{} 居然带图标(样本假设变了,这条判据要换素材)",
                path.display()
            ),
        }
    }
    assert!(judged > 0, "一个不带图标的系统 dll 都没找到,判据空转");
}

/// 失败档 4:尺寸不在图标语义内(0 与 >256),而且要在**碰文件之前**就拒。
#[test]
fn out_of_grid_sizes_are_refused_before_touching_the_file() {
    for size in [0u32, 257, 4096] {
        // 路径故意用一个不存在的:先拒尺寸就说明没去探文件。
        let ghost = std::env::temp_dir().join(format!("bg-iconfile-size-{size}"));
        let err = iconfile::from_pe_file(&ghost, size).expect_err("{size}px 必须拒");
        match err {
            ExtractError::UnsupportedSize {
                requested,
                available,
                code,
            } => {
                assert_eq!(requested, size);
                assert!(
                    available.is_empty() && code == 0,
                    "越界档不该探文件: {available:?}/{code}"
                );
            }
            other => panic!("{size}px 应报 UnsupportedSize,实际 {other}"),
        }
    }
    // 在场文件也一样:越界请求不产出像素。
    let err = iconfile::from_pe_file(&sys("cmd.exe"), 0).expect_err("0px 必须拒");
    assert!(matches!(err, ExtractError::UnsupportedSize { .. }), "{err}");
}

/// 取到的像素必须能直接喂托盘那条轨(同一个 `IconRgba` 约定,不是两种形状)。
/// 只造 HICON 不挂托盘:挂上去会往机主通知区塞图标(红线 #32);`TrayIcon::Drop` 自己还句柄。
#[test]
fn extracted_pixels_feed_the_tray_icon_path() {
    let icon = check_shape(&sys("cmd.exe"), 32);
    let handle = tray::create_icon(&icon).expect("提取轨的像素必须能造出 HICON");
    assert_ne!(handle.raw(), 0, "HICON 不该是空句柄");
    drop(handle);
}

/// 工程自己的 PE(测试二进制必然在场;宿主 `baigong.exe` 构建过就一并验):
/// 只要求"给形状合格的图,或给对得上的失败档",不许崩、不许交空白。
/// rustc 直接链出来的 exe 没有图标资源 → 今天走 `NoIconResource`,哪天嵌了图标就走出图,
/// 两种都是正确答案,所以这里判的是**档位合法性**而不是具体档(免得把构建方式焊成判据)。
#[test]
fn own_artifacts_classify_honestly() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut candidates = vec![std::env::current_exe().expect("测试二进制自己")];
    for profile in ["debug", "release"] {
        let exe = workspace.join("target").join(profile).join("baigong.exe");
        if exe.exists() {
            candidates.push(exe);
        }
    }
    let mut judged = 0;
    for exe in &candidates {
        match iconfile::from_pe_file(exe, 32) {
            Ok(icon) => {
                assert_eq!((icon.width, icon.height), (32, 32));
                assert_eq!(icon.rgba.len(), 32 * 32 * 4);
                assert!(
                    icon.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                    "{}:出图就必须有可见像素",
                    exe.display()
                );
            }
            Err(ExtractError::NoIconResource { .. })
            | Err(ExtractError::UnsupportedSize { .. }) => {}
            Err(other) => panic!("{} 只该出图或出那两档,实际 {other}", exe.display()),
        }
        judged += 1;
    }
    assert!(
        judged >= 1,
        "至少要判一个自己的 PE(测试二进制),实际 {judged}"
    );
}

/// 同一个 (文件, 尺寸) 连取两次必须逐字节相同:装配根的"模块→像素"缓存就靠这条免重取。
/// 不同档必须给不同像素,否则 `size` 参数是假的。
#[test]
fn same_target_yields_identical_pixels() {
    let path = sys("notepad.exe");
    let a = iconfile::from_pe_file(&path, 48).expect("首次提取");
    let b = iconfile::from_pe_file(&path, 48).expect("二次提取");
    assert_eq!(a, b, "同档两次提取结果不同(缓存判据失效)");
    let c = iconfile::from_pe_file(&path, 32).expect("另一档提取");
    assert_ne!(a.rgba, c.rgba, "不同档该给不同像素(否则尺寸参数是假的)");
}
