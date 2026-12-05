//! N5 TabStrip 验收闸(呈现层;独立进程,lib.rs 一个字节不碰)。
//!
//! 钉的账(主会话定形 + UI-NAV §四 N5):
//! · 空/单/多三档的渲染面(塌陷、退化环移、正常环移);
//! · ←/→ 首尾环移、Home/End、Enter/Space;
//! · **选中下标与 callback 同账**(发出的下标 == 当帧 current == shown-index);
//! · 不认识的键/带修饰键一律不吃(Rejected,交回焦点链;Esc 同族红线);
//! · Tab 停得上,focusable=false 退场;
//! · 深浅两档:Theme 切档后色值两两不等 + WCAG 对比度阈值(拿数判,不目测);
//! · 溢出:12 枚长标签装不进窄条时,选中那颗必须完整可见(几何透传判)。
//! 键/鼠标事件注入走 `slint::Window::dispatch_event`(公开 API;1.19 无 slint::testing)。
//! 注:current 被外部(Rust)写入时,选中通知沿 slint 绑定链推迟到下一个事件趟 —— 这里
//! 每步注一发 Resized 把布局/露出逼出来,等价生产路径的每帧渲染趟,不是放宽判据。
//! winit 事件循环每进程一次(同 nav_c13 的坑),全部断言合进这一个测试函数。

use slint::platform::{Key, PointerEventButton, WindowEvent, WindowEventDispatchResult};
use slint::{Color, ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

use ui_lib::{Tab, TabStripProbe, Theme};

fn set_tabs(strip: &TabStripProbe, names: &[&str]) {
    let v: Vec<Tab> = names
        .iter()
        .map(|s| Tab {
            text: (*s).into(),
            selected: false,
        })
        .collect();
    strip.set_tabs(ModelRc::from(Rc::new(VecModel::from(v))));
}

fn press(win: &slint::Window, k: Key) -> WindowEventDispatchResult {
    win.dispatch_event_with_result(WindowEvent::KeyPressed { text: k.into() })
        .unwrap()
}
fn release(win: &slint::Window, k: Key) {
    win.dispatch_event_with_result(WindowEvent::KeyReleased { text: k.into() })
        .unwrap();
}
fn press_text(win: &slint::Window, t: &str) -> WindowEventDispatchResult {
    win.dispatch_event_with_result(WindowEvent::KeyPressed { text: t.into() })
        .unwrap()
}
// 逼出一趟布局/通知冲刷(生产路径 = 每帧渲染趟);尺寸传当前窗的逻辑尺寸
fn pump(win: &slint::Window, w: f32, h: f32) {
    win.dispatch_event(WindowEvent::Resized {
        size: LogicalSize::new(w, h),
    });
}

// ── WCAG 对比度(判「可辨」用的纯算术,不引第二份色表) ──
fn rgb(c: Color) -> (u8, u8, u8) {
    let a = c.to_argb_u8();
    (a.red, a.green, a.blue)
}
fn argb(c: Color) -> (u8, u8, u8, u8) {
    let a = c.to_argb_u8();
    (a.alpha, a.red, a.green, a.blue)
}
fn lin(v: u8) -> f64 {
    let s = v as f64 / 255.0;
    if s <= 0.03928 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}
fn lum(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * lin(rgb.0) + 0.7152 * lin(rgb.1) + 0.0722 * lin(rgb.2)
}
fn ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let (l1, l2) = (lum(a), lum(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}
// 带 alpha 的前景在底色上合成(软件渲染器的 alpha 描边同式)
fn over(fg: Color, bg: Color) -> (u8, u8, u8) {
    let (fa, fr, fg8, fb) = argb(fg);
    let (_, br, bg8, bb) = argb(bg);
    let a = fa as f64 / 255.0;
    let mix = |f: u8, b: u8| (a * f as f64 + (1.0 - a) * b as f64).round() as u8;
    (mix(fr, br), mix(fg8, bg8), mix(fb, bb))
}

#[test]
fn tabstrip_renders_switches_and_reveals() {
    let strip = TabStripProbe::new().unwrap();
    let seen = Rc::new(RefCell::new(Vec::<i32>::new()));
    let rec = seen.clone();
    strip.on_selected(move |i| {
        rec.borrow_mut().push(i);
    });
    let win = strip.window();
    let take = |acc: &Rc<RefCell<Vec<i32>>>| -> Vec<i32> { acc.borrow_mut().drain(..).collect() };

    // ═══ 档一:空集 ═══ 塌陷、无选中影、所有键不吃、永不出 callback
    set_tabs(&strip, &[]);
    assert_eq!(strip.get_shown_index(), -1, "空集不得有选中行");
    assert!(
        strip.get_natural_height() <= 0.01,
        "空集整条必须塌陷(实测 {})",
        strip.get_natural_height()
    );
    for k in [
        Key::LeftArrow,
        Key::RightArrow,
        Key::Home,
        Key::End,
        Key::Return,
        Key::Space,
    ] {
        assert_eq!(
            press(win, k),
            WindowEventDispatchResult::Rejected,
            "空集按 {:?} 不许吃键",
            k
        );
    }
    assert_eq!(strip.get_current(), 0);
    assert!(take(&seen).is_empty(), "空集绝不发 selected");

    // ═══ 档二:多枚(3)+ Tab 停靠 ═══
    set_tabs(&strip, &["甲", "乙", "丙"]);
    assert!(strip.get_natural_height() > 0.0, "有标签时条子必须占高");
    assert!(!strip.get_focused(), "出厂不该自带焦点");
    press(win, Key::Tab);
    assert!(strip.get_focused(), "Tab 必须停得上(整条一个焦点域)");
    press(win, Key::Tab);
    assert!(strip.get_focused(), "Tab 绕一圈仍在这(唯一停靠点)");

    // 环移在首尾 + 同账:发出下标 == 当帧 current == shown-index
    strip.set_current(0);
    assert_eq!(
        press(win, Key::LeftArrow),
        WindowEventDispatchResult::Accepted
    );
    assert_eq!(take(&seen), vec![2], "首颗按 ← 必须环到尾");
    assert_eq!(strip.get_current(), 2);
    assert_eq!(strip.get_shown_index(), 2, "callback 与渲染选中同账");
    press(win, Key::RightArrow);
    assert_eq!(take(&seen), vec![0], "尾颗按 → 必须环回头");
    assert_eq!(strip.get_current(), 0);
    press(win, Key::End);
    assert_eq!(take(&seen), vec![2]);
    assert_eq!(strip.get_current(), 2);
    press(win, Key::Home);
    assert_eq!(take(&seen), vec![0]);
    assert_eq!(strip.get_current(), 0);
    // Enter/Space = 显式确认当前下标(同账,哪怕下标没挪)
    press(win, Key::Return);
    assert_eq!(take(&seen), vec![0], "Enter 送 current 本值");
    press(win, Key::Space);
    assert_eq!(take(&seen), vec![0], "Space 送 current 本值");

    // 不认识的键一律不动账、不吃事件
    assert_eq!(
        press_text(win, "q"),
        WindowEventDispatchResult::Rejected,
        "字母键不许被页签吃掉"
    );
    press(win, Key::Escape); // Esc 在窗口层被消费与否不归本件;红线是**本件不发号**
    assert_eq!(
        take(&seen),
        Vec::<i32>::new(),
        "乱键/修饰键/Esc 一律不许发 selected"
    );
    assert_eq!(strip.get_current(), 0, "乱键不许挪账");
    // Ctrl+← 让位(祖先快捷键);松开后本件恢复接单
    press(win, Key::Control);
    assert_eq!(
        press(win, Key::LeftArrow),
        WindowEventDispatchResult::Rejected,
        "带 Ctrl 的 ← 不许吃"
    );
    release(win, Key::Control);
    assert!(take(&seen).is_empty());
    press(win, Key::LeftArrow);
    assert_eq!(take(&seen), vec![2], "Ctrl 松开后 ← 照常环移(修饰态没卡死)");

    // 越界 current:渲染不假选;按识别键先自愈再发号
    strip.set_current(99);
    assert_eq!(strip.get_shown_index(), -1, "越界下标不许画选中");
    press(win, Key::Return);
    assert_eq!(take(&seen), vec![0], "越界态 Enter 自愈到 0");
    assert_eq!(strip.get_current(), 0);
    assert_eq!(strip.get_shown_index(), 0);

    // ═══ 档三:单枚 ═══ 环移退化 = 自指:键被吃但账本不翻面(发号仍是 0)
    set_tabs(&strip, &["唯一"]);
    press(win, Key::LeftArrow);
    press(win, Key::RightArrow);
    press(win, Key::Home);
    press(win, Key::End);
    assert_eq!(
        take(&seen),
        vec![0, 0, 0, 0],
        "单枚:四键都指向 0(环移退化,不假造他位)"
    );
    assert_eq!(strip.get_shown_index(), 0);
    assert_eq!(strip.get_current(), 0);

    // ═══ focusable=false:退出 Tab 序、不吃键、对外不谎报聚焦 ═══
    strip.set_focusable(false);
    assert!(!strip.get_focused(), "禁用焦点域对外必须脱焦");
    press(win, Key::LeftArrow);
    assert!(take(&seen).is_empty(), "focusable=false 时按键不发号");
    strip.set_focusable(true);
    press(win, Key::Tab);
    assert!(strip.get_focused(), "恢复后 Tab 又停得上");

    // ═══ 主题两档:色值不等 + 对比度阈值(浅 AA / 深 AA 都要过) ═══
    strip.global::<Theme>().set_is_dark(false);
    let snap = |s: &TabStripProbe| {
        vec![
            argb(s.get_bar_bg()),
            argb(s.get_bar_edge()),
            argb(s.get_sel_bg()),
            argb(s.get_sel_fg()),
            argb(s.get_chip_fg()),
            argb(s.get_ring_color()),
        ]
    };
    let check_palette = |s: &TabStripProbe, tag: &str| {
        let text_pair_sel = ratio(rgb(s.get_sel_fg()), rgb(s.get_sel_bg()));
        assert!(
            text_pair_sel >= 4.5,
            "{tag}: 选中胶囊字/底对比 {text_pair_sel:.2} < 4.5"
        );
        let text_pair_chip = ratio(rgb(s.get_chip_fg()), rgb(s.get_bar_bg()));
        assert!(
            text_pair_chip >= 4.5,
            "{tag}: 未选字/条底对比 {text_pair_chip:.2} < 4.5"
        );
        let ring_vs_bar = ratio(
            over(s.get_ring_color(), s.get_bar_bg()),
            rgb(s.get_bar_bg()),
        );
        assert!(
            ring_vs_bar >= 3.0,
            "{tag}: 焦点环/条底对比 {ring_vs_bar:.2} < 3(环看不见)"
        );
        let edge_vs_bar = ratio(rgb(s.get_bar_edge()), rgb(s.get_bar_bg()));
        assert!(
            edge_vs_bar >= 1.15,
            "{tag}: 条子描边与底几乎同值({edge_vs_bar:.2}),容器边界不可辨"
        );
    };
    check_palette(&strip, "浅档");
    let light = snap(&strip);
    strip.global::<Theme>().set_is_dark(true);
    let dark = snap(&strip);
    let names = ["bar-bg", "bar-edge", "sel-bg", "sel-fg", "chip-fg", "ring"];
    for (i, name) in names.iter().enumerate() {
        assert_ne!(light[i], dark[i], "{name} 浅深两档色值相等(切档没变账)");
    }
    check_palette(&strip, "深档");
    strip.global::<Theme>().set_is_dark(false);

    // ═══ 溢出:12 枚长标签塞进 320 宽,选中那颗必须完整可见 ═══
    let many: Vec<&str> = (0..12)
        .map(|i| match i {
            0 => "运行时配置与隧道列表",
            _ if i % 3 == 0 => "日志检索与滚动归档",
            _ if i % 3 == 1 => "实例健康探针详情",
            _ => "端口映射规则集",
        })
        .collect();
    set_tabs(&strip, &many);
    strip.set_current(0);
    win.set_size(LogicalSize::new(320.0, 60.0));
    strip.show().expect("窗起不来 = 溢出闸没在测");
    pump(win, 320.0, 60.0);
    let view_w = strip.get_view_width();
    let content_w = strip.get_content_width();
    assert!(
        content_w > view_w + 0.5,
        "没构成溢出(内容 {content_w} ≤ 视口 {view_w}),这条闸空转"
    );
    let assert_revealed = |s: &TabStripProbe, why: &str| {
        let x = s.get_sel_view_x();
        let w = s.get_sel_width();
        let vw = s.get_view_width();
        assert!(w > 0.0, "{why}: 选中胶囊宽度读回 0(几何透传断了)");
        assert!(x >= -0.01, "{why}: 选中胶囊左缘在视口外(x={x})——被硬裁");
        assert!(
            x + w <= vw + 0.5,
            "{why}: 选中胶囊右缘越界(x+w={:.1} > {:.1})——被硬裁",
            x + w,
            vw
        );
    };
    assert_revealed(&strip, "初始(首颗天然可见)");
    // 键盘跳尾:自动露出
    press(win, Key::End);
    assert_eq!(strip.get_current(), many.len() as i32 - 1);
    assert_eq!(take(&seen), vec![many.len() as i32 - 1], "End 发号=尾下标");
    assert_revealed(&strip, "End 跳尾");
    press(win, Key::LeftArrow);
    assert_eq!(take(&seen), vec![many.len() as i32 - 2]);
    assert_revealed(&strip, "尾前一颗");
    // 外部直接改账(消费方程序化切页):不发 callback;露出由下一事件趟兑现
    strip.set_current(4);
    pump(win, 320.0, 60.0);
    assert_eq!(
        take(&seen),
        Vec::<i32>::new(),
        "外部写 current 不算用户选中"
    );
    assert_eq!(strip.get_shown_index(), 4);
    assert_revealed(&strip, "外部置位(pump 后)");
    // 首颗回程:跳到 0 也必须看得见(左侧越界回收)
    press(win, Key::Home);
    assert_eq!(take(&seen), vec![0]);
    assert_revealed(&strip, "Home 回首");
    // 鼠标链在无滚动的干净几何态验(12 枚段的 content-x 带着跳尾时的滚动位,残留的
    // flick 动画/仿真相与读回不逐帧同步;鼠标→pick→callback 这条账与滚动无关,另摆一窗):
    set_tabs(&strip, &["甲", "乙", "丙"]);
    strip.set_current(1);
    // 布局趟只在 show() 里同步跑(实测:换模型后 Resized 不重排,读回停在旧内容账),
    // 换模型必须再 show 一帧;随后的 pump 冲刷两跳绑定的延迟通知(is-sel 翻位)。
    win.set_size(LogicalSize::new(640.0, 60.0));
    strip.show().expect("复显失败 = 干净态几何读不到");
    pump(win, 640.0, 60.0);
    pump(win, 640.0, 60.0);
    assert!(
        strip.get_content_width() <= strip.get_view_width() + 0.5,
        "三枚短签在 640 窗宽下必须不溢出(实测 {} > {})",
        strip.get_content_width(),
        strip.get_view_width()
    );
    assert!(
        strip.get_scroll_x().abs() < 0.01,
        "干净态必须零滚动(实测 content-x={})",
        strip.get_scroll_x()
    );
    let cx = strip.get_sel_view_x() + strip.get_sel_width() / 2.0;
    let cy = strip.get_natural_height() / 2.0;
    win.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(cx, cy),
        button: PointerEventButton::Left,
    });
    win.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(cx, cy),
        button: PointerEventButton::Left,
    });
    assert_eq!(take(&seen), vec![1], "点击发号必须等于被点的下标");
    assert_eq!(strip.get_shown_index(), 1);
    strip.hide().expect("hide 失败 = 窗状态机不对");
}
