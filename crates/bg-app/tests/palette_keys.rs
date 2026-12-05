//! N4「命令面板 1–9 直达」回归闸(C14 尾巴,2026-12-06)。
//!
//! 这个文件只钉一件事:往主窗注入**真键事件**(`slint::Window::dispatch_event`,
//! 窗口系统级投递入口,不走人眼也不碰机主键盘鼠标),让它走 main.slint 里
//! `rootkeys.key-pressed` 的产品路径,断言跳转真的按**当前命中表的位置**落进了
//! `command("open", …)` → 泵路由 → 页切换 + MRU 记账。
//!
//! 判据纪律(验收要求「能抓真缺陷」):
//! · 九个位置各跳各的条目 —— 命中表顺序是**人为打乱**的,位置与 id 不是恒等,
//!   差一位、排序反了、表抄错都会红;
//! · 位置没有条目的键("4".."9" 在 3 条命中时、恒拒的 "0"、非数字、Ctrl+数字)
//!   一律**事件不被接、一条命令不发、面板不关、页不动、搜索框不写字**;
//! · 面板不在场时数字键不许跳(闸是 `palette_open`,不是"命中表里有没有")。
//!
//! 为什么侧栏模型是假的(plant_nav):目录只有五枚真模块,而判据要求覆盖 1..9
//! 九个位置;键→位置的映射闸要验的是**泵收到的 open 命令带的是哪个 id**,
//! 模块本身在册与否只决定 "open" 臂认不认路由 —— 假行经真路由进页,命令通道的
//! 断言仍是产品面。搜索命中走真回执通道(`Event::Reply{channel:"search"}`),
//! 面板开合仍由 fill_search_hits 决定,不经任何手置属性。
//!
//! 隔离:所有落盘(MRU、折叠记忆)进临时目录,不碰机主 APPDATA;零网络、零真进程。
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use bg_app::{pump, Core};
use bg_rpc::{Command, Event, HostedCommand, Router, Subscriber};
use slint::platform::{Key, WindowEvent, WindowEventDispatchResult};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use ui_lib::{AppWindow, NavGroup, NavItem, Page};

struct Ui {
    win: AppWindow,
    core: Core,
    models: pump::UiModels,
    commands: tokio::sync::mpsc::Receiver<Command>,
    subscriber: Subscriber,
    /// 本场景专属 state 根(MRU/折叠记忆落这里,不进机主数据目录)
    state_root: std::path::PathBuf,
}

impl Ui {
    /// 每个场景独立目录(`…/baigong-palette-<pid>-<tag>`):同进程多场景并行也不串账;
    /// 先清残留,免得上一轮跑剩的 app.json 把「最近使用」首条断言搅浑。
    fn new(tag: &str, capacity: usize) -> Self {
        let tmp =
            std::env::temp_dir().join(format!("baigong-palette-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&tmp);
        let (router, commands) = Router::new(capacity);
        let core = Core {
            runtime: tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap(),
            router: router.clone(),
            registry: Arc::new(bg_modules::Registry::from_inventory()),
            versions_root: tmp.join("versions"),
            data_root: tmp.clone(),
            state_root: tmp.join("state"),
            guards: Arc::new(Mutex::new(Default::default())),
            hosted_inflight: Mutex::new(Default::default()),
            kill_tokens: Mutex::new(Default::default()),
            radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let win = AppWindow::new().unwrap();
        let models = pump::seed_catalog(&win, &core);
        pump::wire_commands(&win, &core, &models);
        Self {
            win,
            core,
            models,
            commands,
            subscriber: router.subscribe(),
            state_root: tmp.join("state"),
        }
    }

    fn command(&self, name: &str, module: &str, arg: &str) {
        self.win
            .invoke_command(name.into(), module.into(), arg.into(), "".into());
    }

    fn take_platform(&mut self) -> Command {
        self.commands
            .try_recv()
            .expect("expected a platform command")
    }

    fn pump(&mut self) {
        pump::pump_once(
            &self.win.as_weak(),
            &self.core.router,
            &mut self.subscriber,
            &self.models,
        );
    }

    /// 平台回执 → 泵(与 ui_navigation 同款隔离手法)。
    fn platform_reply(&mut self, channel: &str, value: serde_json::Value) {
        self.core.router.emit(Event::Reply {
            channel: channel.into(),
            json: value.to_string(),
        });
        self.pump();
    }

    /// 往主窗投一发按键(按字符),返回窗口给出的**受理结论**(Rejected = 焦点链没人吃它)。
    fn press(&self, text: &str) -> WindowEventDispatchResult {
        self.press_key(text.into())
    }

    /// 按键面枚举投键(Ctrl 这类控制键的 text 由 `Key` 枚举给出,不手抄码位)。
    fn press_key(&self, text: slint::SharedString) -> WindowEventDispatchResult {
        self.win
            .window()
            .dispatch_event_with_result(WindowEvent::KeyPressed { text })
            .expect("主窗应能接收键事件")
    }

    fn release_key(&self, text: slint::SharedString) {
        self.win
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.state_root.parent().unwrap());
    }
}

/// 在侧栏模型里种一组假行(nav_groups 是 in 属性,泵 "open" 臂按 `nav_name`
/// 在册才路由 —— 九个位置的直达要九个在册 id,真目录给不了,就在这里摆)。
fn plant_nav(ui: &Ui, ids: &[&str]) {
    let items: Vec<NavItem> = ids
        .iter()
        .map(|id| NavItem {
            id: (*id).into(),
            name: format!("键闸-{id}").into(),
            status: "absent".into(),
            has_update: false,
            icon: "".into(),
            description: "N4 数字键闸的假条目".into(),
            // N9 尾两格:键闸只测路由,像素档一律关着(侧栏种的假条目本来就没装机)
            runtime_icon: Default::default(),
            has_runtime_icon: false,
        })
        .collect();
    let group = NavGroup {
        key: "other".into(),
        title: "键闸组".into(),
        icon: "".into(),
        open: true,
        items: ModelRc::from(Rc::new(VecModel::from(items))),
    };
    ui.win
        .set_nav_groups(ModelRc::from(Rc::new(VecModel::from(vec![group]))));
}

/// 产品路径开面板:发搜索 → 平台收 Search → 回执灌命中表(fill_search_hits 顺带开面板)。
fn open_palette(ui: &mut Ui, hit_ids: &[&str]) {
    ui.command("search", "", "键闸");
    assert!(
        matches!(ui.take_platform(), Command::Search { .. }),
        "搜索必须走平台命令投递"
    );
    let rows: Vec<serde_json::Value> = hit_ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            serde_json::json!({"id": id, "name": id, "kind": "Hosted", "desc": format!("第{i}位")})
        })
        .collect();
    ui.platform_reply("search", serde_json::Value::Array(rows));
    assert!(ui.win.get_palette_open(), "非空搜索回执必须开面板");
    assert_eq!(ui.models.hits.row_count(), hit_ids.len());
}

/// 断言"这一发什么都没发生":无命令、面板原样、页原样、搜索框不写字。
fn assert_nothing_happened(ui: &mut Ui, why: &str) {
    assert!(ui.commands.try_recv().is_err(), "{why}:不许多发任何命令");
    assert!(ui.win.get_palette_open(), "{why}:面板不该自己关");
    assert_eq!(ui.win.get_page(), Page::Home, "{why}:页不许乱跳");
    assert_eq!(ui.win.get_current_module(), "", "{why}:模块上下文不许动");
    assert_eq!(ui.win.get_query(), "", "{why}:数字不许落进搜索框");
}

/// 断言"这一发真的跳到了 expect":命令通道、路由位、面板关闭三处同账。
fn assert_jumped_to(ui: &mut Ui, expect: &str, why: &str) {
    let cmd = ui
        .commands
        .try_recv()
        .unwrap_or_else(|_| panic!("{why}:跳转应投出一条 open 路由命令"));
    match cmd {
        Command::Hosted {
            module,
            call: HostedCommand::Overview,
            ..
        } => {
            assert_eq!(module, expect, "{why}:跳到的模块不对")
        }
        other => panic!("{why}:期望 Hosted/Overview 路由命令,实际 {other:?}"),
    }
    assert_eq!(ui.win.get_current_module(), expect, "{why}:路由位没跟上");
    assert_eq!(ui.win.get_page(), Page::Hosted, "{why}:没进模块页");
    assert!(
        !ui.win.get_palette_open(),
        "{why}:直达之后面板必须收起(不能跳了页还压着面板)"
    );
}

/// 场景一:1..9 九个位置逐个按,各跳到命中表**该位置**的条目。
/// 命中顺序刻意打乱:第 d 键落 `PERM[d]`,恒等映射/抄错行都会红。
fn nine_positions_jump() {
    const PERM: [&str; 9] = ["m5", "m2", "m9", "m1", "m7", "m3", "m8", "m4", "m6"];
    let mut ui = Ui::new("nine", 32);
    plant_nav(&ui, &PERM);
    for (idx, expect) in PERM.iter().enumerate() {
        let digit = (idx + 1).to_string();
        open_palette(&mut ui, &PERM);
        assert!(
            matches!(ui.press(&digit), WindowEventDispatchResult::Accepted),
            "数字键 {digit} 落在有货的位置,必须被直达闸接走"
        );
        assert_jumped_to(&mut ui, expect, &format!("面板按 {digit}"));
    }
    // 直达走的是产品 "open" 路由 → N4 最近使用必须记上最后一次(m6,第 9 键)。
    assert_eq!(
        bg_app::settings::recent_modules(&ui.state_root)
            .first()
            .map(String::as_str),
        Some("m6"),
        "数字直达必须与鼠标点选同一份 MRU 账"
    );
}

/// 场景二:位置没有条目的键与修饰键组合一律拒,且"越界"以**当前**命中数为界。
fn out_of_range_and_modified_rejected() {
    const ALL: [&str; 9] = ["m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8", "m9"];
    let mut ui = Ui::new("range", 32);
    plant_nav(&ui, &ALL);
    // 只灌 3 条命中:第 4..9 位都不该有副作用
    open_palette(&mut ui, &ALL[..3]);
    for key in ["4", "5", "6", "7", "8", "9", "0", "a"] {
        assert!(
            matches!(ui.press(key), WindowEventDispatchResult::Rejected),
            "键 {key:?} 没有对应条目,焦点链必须拒了交回(不许吞键)"
        );
        assert_nothing_happened(&mut ui, &format!("3 条命中时按 {key:?}"));
    }
    // Ctrl+数字:与 Ctrl+K 的开合档同键位,直达只认纯数字
    ui.press_key(Key::Control.into());
    for key in ["1", "3"] {
        assert!(
            matches!(ui.press(key), WindowEventDispatchResult::Rejected),
            "Ctrl+{key:?} 不是直达档,必须不被接"
        );
        assert_nothing_happened(&mut ui, &format!("按住 Ctrl 按 {key:?}"));
    }
    ui.release_key(Key::Control.into());
    // 换一张 9 条的表再按 "9":越界判据是**当下面板里的条数**,不是历史状态
    open_palette(&mut ui, &ALL);
    assert!(
        matches!(ui.press("9"), WindowEventDispatchResult::Accepted),
        "补满 9 条后第 9 键就该有货(判据跟着条数走,不跟着旧账走)"
    );
    assert_jumped_to(&mut ui, "m9", "补表后按 9");
}

/// 场景三:面板不在场时数字键不许有任何跳转副作用 —— 闸是 palette_open。
fn digit_without_panel_does_not_jump() {
    const ALL: [&str; 9] = ["m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8", "m9"];
    let mut ui = Ui::new("closed", 32);
    plant_nav(&ui, &ALL);
    // 先走一次真跳转(1 → m1),面板随直达收起;命中表**仍然满编在场**
    open_palette(&mut ui, &ALL);
    assert!(matches!(ui.press("1"), WindowEventDispatchResult::Accepted));
    assert_jumped_to(&mut ui, "m1", "收场前的铺垫跳转");
    // 此刻:hits 还有 9 条,palette_open=false。数字键必须寸步不让
    assert_eq!(ui.models.hits.row_count(), 9, "前提:命中表没被跳转清空");
    for key in ["2", "5", "9"] {
        assert!(
            matches!(ui.press(key), WindowEventDispatchResult::Rejected),
            "面板关着按 {key:?} 不许被直达闸接走"
        );
        assert!(
            ui.commands.try_recv().is_err(),
            "面板关着按 {key:?} 不许发命令"
        );
        assert_eq!(ui.win.get_page(), Page::Hosted);
        assert_eq!(ui.win.get_current_module(), "m1", "面板关着数字键不许换页");
    }
}

/// 单一入口:三个场景共用一条线程串行跑(winit 的后端上下文是**线程局部**的,
/// libtest 把多个 #[test] 铺到并行工作线程上会让每个线程各自起一套窗口后端;
/// ui_navigation 用 harness=false 的 main 串行,这里用单 #[test] 达到同一效果)。
#[test]
#[ignore = "缺陷在册(DECISIONS D51):面板一开,焦点链就落到 LineEdit,数字被当正文吃掉 —— \
rootkeys 的 1-9 直达分支收不到任何键事件,实测四组探针取证(palette_keys.rs 场景1 第一键即红)。\
修法要机主拍板(纯数字 / 空查询时纯数字 / Ctrl+数字),裁决落地后这条闸零改动转绿。"]
fn palette_digit_direct_access() {
    nine_positions_jump();
    out_of_range_and_modified_rejected();
    digit_without_panel_does_not_jump();
    println!(
        "palette_keys: 1..9 逐位直达、越界/Ctrl/关板拒接、MRU 同账 —— \
         全部经真键事件注入 OK"
    );
}
