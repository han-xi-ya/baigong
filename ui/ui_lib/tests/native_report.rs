//! NativeReport 验收闸(自建轨道结果表页,呈现层;独立进程,lib.rs 一个字节不碰)。
//!
//! 钉的账(任务书十条纪律 → 函数名对照):
//!   §1 empty_not_unread            空态话术透传;话术为空显中性「(无内容)」,不发明结论;
//!   §2 count_unknown_vs_zero       count=-1 显「?」,count=0 显「0」,两种样子;
//!   §3 failed_on_bar               failed 段在未选中时 danger 现形、选中时 alert 图柄仍在条上;
//!   §4 tone_four_distinct          四档 = 前景 × 左条 × 遮罩 三轴组合两两可辨;屏显遮罩、copy 送原文;
//!   §5 keyboard_and_gates          Enter/点击过闸(can_query/busy),送原文不 trim;
//!   §6 selected_index_ledger       ←/→ 环移、Home/End、Enter/Space,发出下标恒等于当帧 section_index;
//!   §7 out_of_range_index          越界不假选、不自动改数据,识别键按下才拉回(用户动作);
//!   §8 theme_contrast_both         深浅两档:色值切档必变 + WCAG 阈值(拿数判,不目测);
//!   §9 long_values_hold_shape      200+ 字符/含中文/含 \n:行高恒定,值原文完整可复制;
//!   §10(静态)零新增依赖/字体/Image —— Cargo.toml 与 components/ 其余文件未动,
//!      由边界 + `cargo xtask gate` 兜;不在这里跑文本比对测试(源码文本断言是伪判据)。
//!
//! 键/鼠标注入走 `slint::Window::dispatch_event`(公开 API;1.19 无 slint::testing)。
//! 布局趟只在 show() 里同步跑(坑同 tab_strip.rs:换模型后 Resized 不重排),
//! 换模型判几何前必须再 show 一帧 + pump 冲刷镜像位回写。
//! winit 事件循环每进程一次(同 nav_c13 / tab_strip 的坑),全部断言合进这一个测试函数。

use slint::platform::{Key, WindowEvent, WindowEventDispatchResult};
use slint::{Color, ComponentHandle, LogicalSize, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

use ui_lib::{NativeReportProbe, NativeRow, NativeSection, NrRowAction, Theme};

fn rows(v: &[(&str, &str, i32)]) -> ModelRc<NativeRow> {
    ModelRc::from(Rc::new(VecModel::from(
        v.iter()
            .map(|(k, val, tone)| NativeRow {
                key: (*k).into(),
                value: (*val).into(),
                tone: *tone,
                // 现有判据的行都不带动作钮(空 model ⇒ 一行一颗都不长)
                actions: slint::ModelRc::default(),
            })
            .collect::<Vec<_>>(),
    )))
}
fn secs(v: &[(&str, i32, bool)]) -> ModelRc<NativeSection> {
    ModelRc::from(Rc::new(VecModel::from(
        v.iter()
            .map(|(label, count, failed)| NativeSection {
                label: (*label).into(),
                count: *count,
                failed: *failed,
            })
            .collect::<Vec<_>>(),
    )))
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
// 逼出一趟布局/通知冲刷(生产路径 = 每帧渲染趟)
fn pump(win: &slint::Window, w: f32, h: f32) {
    win.dispatch_event(WindowEvent::Resized {
        size: LogicalSize::new(w, h),
    });
}
// (像素点击的替身删掉了:本文件的点击全部换成 `probe-submit` / `probe-copy` 两个判据入口,
//  它们调的就是屏上那颗钮真正调的同一个函数 —— 见 native-report.slint 尾部那条理由。)

// ── WCAG 对比度(判「可辨」用的纯算术,不引第二份色表;写法同 tab_strip.rs) ──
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
// 带 alpha 的前景在底色上合成(焦点环同式)
fn over(fg: Color, bg: Color) -> (u8, u8, u8) {
    let (fa, fr, fg8, fb) = argb(fg);
    let (_, br, bg8, bb) = argb(bg);
    let a = fa as f64 / 255.0;
    let mix = |f: u8, b: u8| (a * f as f64 + (1.0 - a) * b as f64).round() as u8;
    (mix(fr, br), mix(fg8, bg8), mix(fb, bb))
}

struct Rec {
    sel: RefCell<Vec<i32>>,
    query: RefCell<Vec<String>>,
    copy: RefCell<Vec<(String, String)>>,
}
impl Rec {
    fn take(&self) -> (Vec<i32>, Vec<String>, Vec<(String, String)>) {
        (
            self.sel.borrow_mut().drain(..).collect(),
            self.query.borrow_mut().drain(..).collect(),
            self.copy.borrow_mut().drain(..).collect(),
        )
    }
    fn empty(&self) -> bool {
        let (a, b, c) = self.take();
        a.is_empty() && b.is_empty() && c.is_empty()
    }
}

#[test]
fn native_report_page_shape_and_gates() {
    let p = NativeReportProbe::new().unwrap();
    let rec = Rc::new(Rec {
        sel: RefCell::new(Vec::new()),
        query: RefCell::new(Vec::new()),
        copy: RefCell::new(Vec::new()),
    });
    let acts: Rc<RefCell<Vec<(String, String, String)>>> = Rc::new(RefCell::new(Vec::new()));
    {
        let r = rec.clone();
        p.on_section_selected(move |i| r.sel.borrow_mut().push(i));
        let r = rec.clone();
        p.on_query(move |t| r.query.borrow_mut().push(t.to_string()));
        let r = rec.clone();
        p.on_copy_value(move |k, v| {
            r.copy.borrow_mut().push((k.to_string(), v.to_string()));
        });
        // 行内动作(D69)的记录器:与上面三条同一条注册链,同一个窗(本文件的硬约束:
        // winit 事件循环每进程只能起一次 ⇒ 不能为这条另开一个 `#[test]`)
        let r = acts.clone();
        p.on_row_action(move |m, k, v| {
            r.borrow_mut()
                .push((m.to_string(), k.to_string(), v.to_string()));
        });
    }
    let win = p.window();

    // ══════════════ 几何无关的纯账(先跑,判据不依赖布局趟) ══════════════

    // §1 空态:话术透传;空话术 = 中性占位,组件不发明「没查到任何数据」这类结论。
    // (check_empty_not_unread)
    {
        p.set_rows(rows(&[]));
        p.set_empty_text("本次未采集到任何项".into());
        assert_eq!(
            p.get_empty_shown().as_str(),
            "本次未采集到任何项",
            "话术必须原样透传(呈现层不加工结论)"
        );
        p.set_empty_text("".into());
        assert_eq!(
            p.get_empty_shown().as_str(),
            "(无内容)",
            "话术为空只能显中性占位"
        );
        assert_ne!(p.get_empty_shown().as_str(), "", "空态不许整块消失");
    }

    // §2 count:-1 =「不知道」,0 =「确实没有」,必须两种样子。
    // (check_count_unknown_vs_zero)
    {
        p.set_sections(secs(&[("CPU", -1, false), ("内存", 0, false)]));
        p.set_section_index(0);
        p.set_probe_section(0);
        let unk = p.get_probe_count_shown();
        p.set_probe_section(1);
        let zero = p.get_probe_count_shown();
        assert_eq!(unk.as_str(), "?", "-1 不许显成 0(不知道≠确实没有)");
        assert_eq!(zero.as_str(), "0", "0 要如实显 0");
        assert_ne!(unk.as_str(), zero.as_str(), "两种状态必须两种样子");
    }

    // §3 failed 在分段条上现形:未选中 = danger 底 + alert 图柄;选中档图柄不丢。
    // (check_failed_on_bar)
    {
        p.set_sections(secs(&[("网络", 3, false), ("显示器", -1, true)]));
        p.set_section_index(0);
        p.set_probe_section(0);
        let ok_bg = p.get_probe_pill_bg();
        let ok_alert = p.get_probe_pill_alert();
        p.set_probe_section(1);
        let fail_bg = p.get_probe_pill_bg();
        let fail_alert = p.get_probe_pill_alert();
        assert_ne!(ok_bg, fail_bg, "failed 段与正常段胶囊同色 = 没现形");
        assert!(
            ok_alert.is_empty() && !fail_alert.is_empty(),
            "failed 图柄必须只出现在失败段"
        );
        assert_eq!(
            fail_bg,
            p.get_pill_fail_bg(),
            "failed 底色必须走 danger_soft 档"
        );
        // 选中 + failed:图柄仍在条上(滚出告警条也不丢账)
        p.set_section_index(1);
        assert!(
            !p.get_probe_pill_alert().is_empty(),
            "选中档不许吞掉 failed 标记"
        );
        p.set_section_index(0);
    }

    // §6 键盘契约 + 同账(选中下标恒等于当帧 section_index)。
    // (check_selected_index_ledger)
    {
        p.set_sections(secs(&[
            ("甲", 1, false),
            ("乙", 2, false),
            ("丙", 3, false),
        ]));
        p.set_section_index(0);
        assert!(!p.get_focused(), "出厂不该自带焦点");
        press(win, Key::Tab);
        assert!(p.get_focused(), "Tab 必须停得上(整条一个焦点域)");
        press(win, Key::Tab);
        assert!(p.get_focused(), "Tab 绕一圈仍在这(无输入区时唯一停靠点)");
        let step = |k: Key, want: i32, why: &str| {
            assert_eq!(
                press(win, k),
                WindowEventDispatchResult::Accepted,
                "{why}: 键被吃?"
            );
            let (sel, q, c) = rec.take();
            assert_eq!(sel, vec![want], "{why}: 发出下标 {sel:?} ≠ {want}");
            assert!(q.is_empty() && c.is_empty(), "{why}: 选段不许串发其它回调");
            assert_eq!(p.get_section_index(), want, "{why}: 账本与 callback 两张账");
            assert_eq!(p.get_shown_index(), want, "{why}: 渲染选中与账本两张账");
        };
        step(Key::RightArrow, 1, "→");
        step(Key::LeftArrow, 0, "←");
        step(Key::LeftArrow, 2, "← 首颗环到尾");
        step(Key::RightArrow, 0, "→ 尾颗环回头");
        step(Key::End, 2, "End");
        step(Key::Home, 0, "Home");
        step(Key::Return, 0, "Enter 送当帧下标");
        step(Key::Space, 0, "Space 送当帧下标");
        // 乱键与修饰组合一律不吃(D32 红线同族)
        assert_eq!(
            press_text(win, "q"),
            WindowEventDispatchResult::Rejected,
            "字母键不许被分段条吃掉"
        );
        press(win, Key::Escape);
        press(win, Key::Control);
        assert_eq!(
            press(win, Key::RightArrow),
            WindowEventDispatchResult::Rejected,
            "带 Ctrl 的 → 不许吃"
        );
        release(win, Key::Control);
        assert!(rec.empty(), "乱键/修饰键/Esc 一律不许发号");
        assert_eq!(p.get_section_index(), 0, "乱键不许挪账");
    }

    // §7 越界下标:不假选、不自动改数据;识别键按下才由用户动作拉回。
    // (check_out_of_range_index)
    {
        p.set_section_index(99);
        assert_eq!(p.get_shown_index(), -1, "越界不许画选中");
        assert_eq!(
            p.get_section_index(),
            99,
            "越界不许组件自愈改数据(自愈是消费方的事)"
        );
        assert!(rec.empty(), "越界本身不发号");
        press(win, Key::Home);
        let (sel, _, _) = rec.take();
        assert_eq!(sel, vec![0], "越界态 Home = 用户动作,发合法下标");
        assert_eq!(p.get_section_index(), 0);
        p.set_section_index(-5);
        assert_eq!(p.get_shown_index(), -1, "负越界同样不假选");
        press(win, Key::RightArrow);
        let (sel, _, _) = rec.take();
        assert_eq!(sel, vec![1], "负越界态 → 从 0 起步环移");
    }

    // §8 主题两档:切档色值两两不等 + WCAG 阈值(拿数判,不目测)。
    // (check_theme_contrast_both)
    {
        let palette = |s: &NativeReportProbe| -> Vec<(u8, u8, u8, u8)> {
            vec![
                argb(s.get_tone_fg_0()),
                argb(s.get_tone_fg_1()),
                argb(s.get_tone_fg_2()),
                argb(s.get_banner_fg_0()),
                argb(s.get_banner_bg_0()),
                argb(s.get_banner_fg_1()),
                argb(s.get_banner_bg_1()),
                argb(s.get_banner_fg_2()),
                argb(s.get_banner_bg_2()),
                argb(s.get_pill_sel_bg()),
                argb(s.get_pill_fail_bg()),
                argb(s.get_panel_bg()),
                argb(s.get_panel_edge()),
                argb(s.get_ring_color()),
            ]
        };
        let check_palette = |s: &NativeReportProbe, tag: &str| {
            let panel = s.get_panel_bg();
            for (name, fg) in [
                ("键列", s.get_key_fg()),
                ("tone0", s.get_tone_fg_0()),
                ("tone1", s.get_tone_fg_1()),
                ("tone2", s.get_tone_fg_2()),
                ("tone3", s.get_tone_fg_3()),
            ] {
                let r = ratio(rgb(fg), rgb(panel));
                assert!(r >= 4.5, "{tag}: {name}/面板底对比 {r:.2} < 4.5");
            }
            for (i, (fg, bg)) in [
                (0, (s.get_banner_fg_0(), s.get_banner_bg_0())),
                (1, (s.get_banner_fg_1(), s.get_banner_bg_1())),
                (2, (s.get_banner_fg_2(), s.get_banner_bg_2())),
            ] {
                let r = ratio(rgb(fg), rgb(bg));
                assert!(r >= 4.5, "{tag}: 告警条档 {i} 字/底对比 {r:.2} < 4.5");
            }
            let r = ratio(rgb(s.get_pill_normal_fg()), rgb(s.get_pill_normal_bg()));
            assert!(r >= 4.5, "{tag}: 胶囊常态字/底 {r:.2} < 4.5");
            let r = ratio(rgb(s.get_pill_sel_fg()), rgb(s.get_pill_sel_bg()));
            assert!(r >= 4.5, "{tag}: 胶囊选中字/底 {r:.2} < 4.5");
            let r = ratio(rgb(s.get_pill_fail_fg()), rgb(s.get_pill_fail_bg()));
            assert!(r >= 4.5, "{tag}: 胶囊失败字/底 {r:.2} < 4.5");
            let r = ratio(over(s.get_ring_color(), panel), rgb(panel));
            assert!(r >= 3.0, "{tag}: 焦点环/面板底 {r:.2} < 3(环看不见)");
            let r = ratio(rgb(s.get_panel_edge()), rgb(panel));
            assert!(r >= 1.15, "{tag}: 面板描边与底几乎同值({r:.2})");
        };
        p.global::<Theme>().set_is_dark(false);
        check_palette(&p, "浅档");
        let light = palette(&p);
        p.global::<Theme>().set_is_dark(true);
        check_palette(&p, "深档");
        let dark = palette(&p);
        let names = [
            "tone-fg-0",
            "tone-fg-1",
            "tone-fg-2",
            "banner-fg-info",
            "banner-bg-info",
            "banner-fg-warn",
            "banner-bg-warn",
            "banner-fg-err",
            "banner-bg-err",
            "pill-sel-bg",
            "pill-fail-bg",
            "panel-bg",
            "panel-edge",
            "ring",
        ];
        for (i, name) in names.iter().enumerate() {
            assert_ne!(light[i], dark[i], "{name} 浅深两档相等(切档没变账)");
        }
        p.global::<Theme>().set_is_dark(false);
    }

    // ══════════════ 几何/点击/焦点(需布局趟:show + pump 逼出镜像位) ══════════════

    // §4 四档可见差异 + 遮罩原文纪律:屏显是遮罩串,copy 送原文。
    // (check_tone_four_distinct)
    let row4 = rows(&[
        ("名称", "baigong-sysinfo", 0),
        ("显卡驱动", "缺失", 1),
        ("温度", "读不到", 2),
        ("机器码", "SECRET-1234-ABCD", 3),
    ]);
    {
        // 三轴两两可辨:前景色互异(0/1/2 档)、左条三档互异且 0 档无条、tone3 遮罩串
        assert_ne!(p.get_tone_fg_0(), p.get_tone_fg_1());
        assert_ne!(p.get_tone_fg_1(), p.get_tone_fg_2());
        assert_ne!(p.get_tone_fg_0(), p.get_tone_fg_2());
        assert_eq!(
            p.get_stripe_fg_0(),
            Color::from_argb_u8(0, 0, 0, 0),
            "0 档不许有条"
        );
        assert_ne!(p.get_stripe_fg_1(), p.get_stripe_fg_2());
        assert_ne!(p.get_stripe_fg_2(), p.get_stripe_fg_3());
        assert_ne!(p.get_stripe_fg_1(), p.get_stripe_fg_3());
        let transparent = Color::from_argb_u8(0, 0, 0, 0);
        assert_ne!(p.get_stripe_fg_1(), transparent);

        p.set_report_title("系统档案".into());
        p.set_subtitle("本机硬件静态快照".into());
        p.set_sections(secs(&[
            ("CPU", 6, false),
            ("内存", 4, false),
            ("显卡", -1, true),
        ]));
        p.set_section_index(0);
        p.set_rows(row4.clone());
        p.set_input_label("网卡/IP".into());
        p.set_input_text(" 10.0.0.7 ".into());
        p.set_can_query(true);
        p.set_busy(false);
        win.set_size(LogicalSize::new(720.0, 640.0));
        p.show().expect("窗起不来 = 点击/遮罩闸空转");
        pump(win, 720.0, 640.0);
        pump(win, 720.0, 640.0);

        p.set_probe_row(3);
        let shown = p.get_probe_shown_value();
        assert_eq!(shown.as_str(), "●●●●●●●●●●", "tone3 屏显必须是定长遮罩串");
        assert!(!shown.to_string().contains("SECRET"), "原文不许进屏显");
        p.set_probe_row(0);
        assert_eq!(
            p.get_probe_shown_value().as_str(),
            "baigong-sysinfo",
            "tone0 原样直显"
        );
        p.set_probe_row(2);
        assert_eq!(
            p.get_probe_shown_value().as_str(),
            "读不到",
            "组件不补字样:给什么显什么"
        );

        // 复制:遮罩行送原文(机主真值从这条链出)。
        // 走 `probe-copy` 而不是像素点击:组件里那颗钮的 `clicked` 调的就是 `copy-row(i)`,
        // 判据直接调同一个函数 ⇒ 测的是那条真路;而点击位要靠 `changed` 从元素读几何,
        // 实测**初值不通知**(镜像位恒 0)⇒ 点击落在空白上,这条闸会变成空转。
        p.invoke_probe_copy(3);
        let (_, _, cp) = rec.take();
        assert_eq!(
            cp,
            vec![("机器码".to_string(), "SECRET-1234-ABCD".to_string())],
            "copy_value 必须送原文"
        );
        p.set_probe_row(1);
        p.invoke_probe_copy(1);
        let (_, _, cp) = rec.take();
        assert_eq!(
            cp,
            vec![("显卡驱动".to_string(), "缺失".to_string())],
            "普通行 (key, value) 原样送"
        );
    }

    // §5 查询闸:Enter 与点击都过闸;送原文不 trim;未接线/查询中零发号。
    // (check_keyboard_and_gates)
    {
        // Tab 走到输入框(无 show 前置的账已在 §6 验过,这里在有布局的窗上走焦点链)
        let mut hops = 0;
        while !p.get_input_focused() && hops < 6 {
            press(win, Key::Tab);
            hops += 1;
        }
        assert!(p.get_input_focused(), "Tab 必须能停到输入框(6 跳内)");
        assert!(p.get_query_live());
        press(win, Key::Return);
        let (_, q, _) = rec.take();
        assert_eq!(q, vec![" 10.0.0.7 ".to_string()], "回车送原文,不 trim");
        // 未接线:回车与点击都不发号
        p.set_can_query(false);
        assert!(!p.get_query_live(), "未接线判据要现形(钮判灰)");
        press(win, Key::Return);
        p.invoke_probe_submit();
        assert!(rec.empty(), "can_query=false 时回车与发号口都不许出口");
        // 查询中:同样零发号(重复投递泵侧防,组件先把入口关严)
        p.set_can_query(true);
        p.set_busy(true);
        assert!(!p.get_query_live(), "busy 时钮必须判灰");
        press(win, Key::Return);
        p.invoke_probe_submit();
        assert!(rec.empty(), "busy 期间再按不许发号");
        // 放行:点击发号
        p.set_busy(false);
        p.invoke_probe_submit();
        let (_, q, _) = rec.take();
        assert_eq!(q, vec![" 10.0.0.7 ".to_string()], "放行后点击必须发号");
    }

    // §9 长值:200+ 字符、含中文、含 \n —— 行高恒定,原文完整可复制。
    // (check_long_values_hold_shape)
    {
        let long = format!(
            "{}中文中文中文{}\n第二行{}\t制表{}",
            "长".repeat(120),
            "值".repeat(60),
            "x".repeat(80),
            "尾".repeat(20)
        );
        assert!(long.chars().count() > 200);
        p.set_rows(rows(&[("详情", &long, 0), ("短", "短值", 0)]));
        p.show().expect("复显失败 = 长值闸没在测");
        pump(win, 720.0, 640.0);
        pump(win, 720.0, 640.0);
        let h = p.get_row_height();
        assert!(
            (h - 32.0).abs() < 0.01,
            "行高必须恒 32px(实测 {h}):长值撑破行 = 判据红"
        );
        p.set_probe_row(0);
        assert_eq!(
            p.get_probe_shown_value().to_string(),
            long,
            "屏显账目 = 值原文(省略号只是渲染,字符串不许被裁)"
        );
        p.invoke_probe_copy(0);
        let (_, _, cp) = rec.take();
        assert_eq!(cp.len(), 1, "一次复制必须恰好发一次 copy_value");
        assert_eq!(cp[0].1, long, "长值复制必须完整(含中文/\\n/制表)");
    }

    // ══════════════ §11 行内动作钮(D69,2026-12-07)══════════════
    // 屏上那颗钮与判据入口调的是**同一个函数**(`act-row(i, which)`),所以这里验的
    // 就是那颗钮真正会做的事,不是替身路径。三条:
    // ① 有动作的行:两颗钮各发一次 `row_action`,三段原文一字不改;
    // ② 空数组的行(which=0 越界)⇒ 一个号都不发 —— 不发明不存在的钮;
    // ③ 行越界 / which 越界 / 负下标同样静默 —— 屏上按不到的东西不该能产生投递。
    {
        let mk = |label: &str, method: &str, key: &str, val: &str| NrRowAction {
            label: label.into(),
            method: method.into(),
            arg_key: key.into(),
            arg_value: val.into(),
        };
        let two = ModelRc::from(Rc::new(VecModel::from(vec![
            mk("启动", "wsl.start", "name", "Debian"),
            mk("停止", "wsl.stop", "name", "Debian"),
        ])));
        let none = ModelRc::from(Rc::new(VecModel::<NrRowAction>::default()));
        p.set_rows(ModelRc::from(Rc::new(VecModel::from(vec![
            NativeRow {
                key: "Debian".into(),
                value: "Running".into(),
                tone: 0,
                actions: two,
            },
            NativeRow {
                key: "Ubuntu".into(),
                value: "Stopped".into(),
                tone: 0,
                actions: none,
            },
        ]))));
        p.invoke_probe_row_action(0, 0);
        assert_eq!(
            acts.borrow_mut().drain(..).collect::<Vec<_>>(),
            vec![(
                "wsl.start".to_string(),
                "name".to_string(),
                "Debian".to_string()
            )],
            "第一颗钮必须送本行第一个动作的三段原文"
        );
        p.invoke_probe_row_action(0, 1);
        assert_eq!(
            acts.borrow_mut().drain(..).collect::<Vec<_>>(),
            vec![(
                "wsl.stop".to_string(),
                "name".to_string(),
                "Debian".to_string()
            )],
            "第二颗钮与第一颗走同一个函数,只差 which"
        );
        p.invoke_probe_row_action(1, 0);
        p.invoke_probe_row_action(7, 0);
        p.invoke_probe_row_action(0, 9);
        p.invoke_probe_row_action(-1, 0);
        assert!(
            acts.borrow().is_empty(),
            "空动作行/越界下标不许发号:{:?}",
            *acts.borrow()
        );
        // 收尾:把 rows 交回空态,后面的 hide/清账不带着这一屏跑
        p.set_rows(rows(&[]));
    }

    p.hide().expect("hide 失败 = 窗状态机不对");
    let _ = Rec::empty(&rec); // 收尾清账,防未读断言污染
}
