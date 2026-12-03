//! SPIKE 载体:S2 轮盘分层窗(圆形命中/置顶/透明)+ S1 IME 探针。
//! 运行:
//!   cargo run -p bg-app --bin spike -- s2   → 轮盘判据窗(自动化断言打印)
//!   cargo run -p bg-app --bin spike -- s1   → IME 探针窗(交机主勾选)
//!
//! S2 判据(ARCHITECTURE §8):圆形命中 + 置顶 + 无边框无残影。
//! - 置顶:ex-style 位断言(TOPMOST|TOOLWINDOW)
//! - 无边框:矩形高 == 宽(逻辑 240×240,无标题栏高差)
//! - 圆形命中:SetWindowRgn 后 WindowFromPoint 圆心命中、角点不命中
//! - 无残影:抓屏判色 —— 盘心=盘色,角点=桌面(区域外无 Slint 像素残留)

use slint::{ComponentHandle, Weak};

fn main() {
    let mode = std::env::args().nth(2).unwrap_or_else(|| "s2".into());
    match mode.as_str() {
        "s2" => s2_wheel(),
        "s1" => s1_ime_probe(),
        other => {
            eprintln!("usage: spike [s2|s1] (got {other})");
            std::process::exit(2);
        }
    }
}

// ─────────────────────────── S2 轮盘 ───────────────────────────

fn s2_wheel() {
    let win = ui_lib::WheelWindow::new().expect("WheelWindow::new");

    let weak: Weak<ui_lib::WheelWindow> = win.as_weak();
    win.on_item_picked(move |name| {
        println!("PICK {name}");
        if name.as_str() == "关闭" {
            let _ = slint::quit_event_loop();
            return;
        }
        // 判色复核:点击生效即 last-pick 写通(自动断言行)
        if let Some(w) = weak.upgrade() {
            println!("MODEL last-pick={}", w.get_last_pick());
        }
    });

    win.show().expect("show");
    let win_weak = win.as_weak();

    // 事件循环内定时做断言(HWND 要等后端建窗)
    let mut timer = slint::Timer::default();
    let mut tick = 0u32;
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(120),
        move || {
            tick += 1;
            let Some(w) = win_weak.upgrade() else { return };
            let hwnd = match hwnd_of(&w) {
                Some(h) => h,
                None => {
                    if tick > 20 {
                        println!("NOHWND after 20 ticks");
                        let _ = slint::quit_event_loop();
                    }
                    return;
                }
            };
            if tick < 3 {
                return; // 首帧画完再测
            }

            // 1) 样式:置顶/工具窗(LAYERED 由 winit 决定,先探测;Slint 软件渲染器需真透明)
            let _ = bg_win32::window::make_quickmenu_style(hwnd);
            let ex = bg_win32::window::ex_style_bits(hwnd);
            const WS_EX_TOPMOST: u32 = 0x8;
            const WS_EX_TOOLWINDOW: u32 = 0x80;
            const WS_EX_LAYERED: u32 = 0x8_0000;
            println!(
                "STYLE topmost={} toolwindow={} layered_native={}",
                ex & WS_EX_TOPMOST != 0,
                ex & WS_EX_TOOLWINDOW != 0,
                ex & WS_EX_LAYERED != 0
            );
            // LAYERED 兜底:winit 默认没给(Software 渲染路径),手动强开后再测可见性
            let layered_ok = bg_win32::window::enable_layered(hwnd)
                .map(|b| b as i32)
                .unwrap_or(-1);
            let ex2 = bg_win32::window::ex_style_bits(hwnd);
            println!(
                "LAYERED set={layered_ok} now={} (alpha255 全显,region 定形)",
                ex2 & WS_EX_LAYERED != 0
            );

            if let Ok((l, t, r, b)) = bg_win32::window::window_rect(hwnd) {
                let (w_, h_) = (r - l, b - t);
                println!("RECT {w_}x{h_} pos {l},{t} (want ~240*scale, borderless square)");

                // 2) 圆形命中域
                let _ = bg_win32::window::set_client_circle(hwnd, w_.min(h_));
                let center_hit =
                    bg_win32::window::window_at_point(l + w_ / 2, t + h_ / 2) == Some(hwnd);
                let corner_hit = bg_win32::window::window_at_point(l + 2, t + 2) == Some(hwnd);
                println!("HIT center={center_hit} corner={corner_hit} (want true/false)");

                // 3a) 内容面(PrintWindow):盘心=hub(teal #0f9d8f),窗外角点=黑(未渲染区)
                match bg_win32::window::print_window_rgba(hwnd) {
                    Ok((cw, ch, rgba)) => {
                        let px = |x: usize, y: usize| -> [u8; 3] {
                            let i = (y * cw as usize + x) * 4;
                            [rgba[i + 2], rgba[i + 1], rgba[i]]
                        };
                        println!(
                            "PRINT {}x{} center={:?} corner={:?}",
                            cw,
                            ch,
                            px((cw / 2) as usize, (ch / 2) as usize),
                            px(2, 2)
                        );
                        // 内容面回证 BMP(屏面 BitBlt 本机环境不可用,见 S2.md)
                        let out = std::env::temp_dir().join("baigong_s2_print.bmp");
                        let _ = bg_win32::window::write_bmp(&out, cw, ch, &rgba);
                        println!("BMP {}", out.display());
                    }
                    Err(e) => println!("PRINT err={e}"),
                }

                // 3b) 屏面(BitBlt 桌面合成结果):region 外角点不得是盘面白/teal = 无残影
                match bg_win32::window::capture_rect_rgba(l, t, w_, h_) {
                    Ok((cw, ch, rgba)) => {
                        let px = |x: usize, y: usize| -> [u8; 3] {
                            let i = (y * cw as usize + x) * 4;
                            [rgba[i + 2], rgba[i + 1], rgba[i]]
                        };
                        let center = px((cw / 2) as usize, (ch / 2) as usize);
                        let corner = px(2, 2);
                        // 盘面色:白 surface / teal hub;两者都近 = 区域未裁住 = 残影
                        let near = |a: [u8; 3], b: [u8; 3]| {
                            a.iter()
                                .zip(b.iter())
                                .all(|(x, y)| (*x as i16 - *y as i16).abs() <= 10)
                        };
                        let on_disc = near(center, [255, 255, 255]) || near(center, [15, 157, 143]);
                        let corner_on_disc =
                            near(corner, [255, 255, 255]) || near(corner, [15, 157, 143]);
                        println!("SCREEN {}x{} center={center:?} on_disc={on_disc}", cw, ch);
                        println!(
                            "GHOST corner={corner:?} corner_on_disc={corner_on_disc} (want false)"
                        );
                        let out = std::env::temp_dir().join("baigong_s2.bmp");
                        let _ = bg_win32::window::write_bmp(&out, cw, ch, &rgba);
                        println!("BMP {}", out.display());
                    }
                    Err(e) => println!("SCREEN err={e}"),
                }
            }

            println!("S2-DONE");
            let _ = slint::quit_event_loop();
        },
    );
    let _ = &mut timer;

    if slint::run_event_loop().is_err() {
        eprintln!("event loop error");
    }
}

/// 取 HWND(Slint WindowHandle → raw-window-handle-06;仅 UI 线程有效)。
fn hwnd_of(win: &ui_lib::WheelWindow) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let h = win.window().window_handle();
    let guarded = h.window_handle().ok()?;
    match guarded.as_raw() {
        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
        _ => None,
    }
}

// ─────────────────────────── S1 IME 探针 ───────────────────────────

fn s1_ime_probe() {
    let win = ui_lib::ImeProbe::new().expect("ImeProbe::new");
    win.show().expect("show");
    println!("S1-PROBE-SHOWN");
    println!(
        "请在两框用微软拼音验证:候选窗跟随光标?上屏正确?退格删除残字?连续输入无拖影?中英切换干净?"
    );
    println!("关闭窗口即完成判定。");
    if slint::run_event_loop().is_err() {
        eprintln!("event loop error");
    }
}
