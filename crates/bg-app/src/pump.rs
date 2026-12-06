//! Slint ↔ core 泵:命令发出、事件取回、OnceTimer(RAII 定时器,drop 即停)。
//!
//! 状态归属(U1 偿债):路由与共享目录数据在根;托管页状态写 `HostedState` global,
//! 设置页状态写 `SettingsState` global。新增页面只加自己的 global,不再堆根属性。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bg_rpc::{Command, Event, HostedCommand, Router, Subscriber, ThemeMode};
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};
use ui_lib::{
    AppWindow, HostedState, ModuleCard as UiModuleCard, NavTip, Page, SearchHit, SettingsState,
    Theme, ThemeChoice,
};

use crate::host_view;
use crate::Core;

/// KeepAlive/composables 教训的封装:**drop 即停**(ARCHITECTURE §2 OnceTimer)。
pub struct OnceTimer(slint::Timer);

impl OnceTimer {
    pub fn every(interval_ms: u32, handler: impl FnMut() + 'static) -> Self {
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(interval_ms as u64),
            handler,
        );
        Self(t)
    }
    /// 单发版:`delay_ms` 后跑一次 handler,Drop 即撤销(与 [`every`] 同一条 RAII 纪律)。
    /// 存在的理由 = N10 悬停浮层的"到点才亮"必须可被 hover-off / 切页 / 点击掐掉:
    /// 拿裸 `slint::Timer` 到处起步,迟到的点亮就会挂在一个已经离开的行上。
    pub fn after(delay_ms: u32, handler: impl FnMut() + 'static) -> Self {
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(delay_ms as u64),
            handler,
        );
        Self(t)
    }
}

impl Drop for OnceTimer {
    fn drop(&mut self) {
        self.0.stop();
    }
}

// ── 常驻实例状态轮询 ──────────────────────────────────────────────────────────
//
// 缺陷形状(2026-12-04 机主实测「我启动后,直接在外部退出截图功能,百工还是运行」):
// 泵此前**没有任何常驻 ticker** —— `wire_commands` 的"手动查更"注释自陈「启动一轮 +
// 手动,无常驻 ticker」,`main.rs` 只在启动后 20s 跑一轮雷达。于是"实例在外部被人关了"
// 这件事没有任何东西会去发现:界面停在「运行」,强杀入口的判据也是陈的。
//
// **对照 hanxi 的实证(它是有的,不是百工该有的口径)**:
// - 间隔与起法:`internal/modules/airsnip/service.go:28-31` `watchInterval = 5 *
//   time.Second  // 外部实例感知轮询间隔`;`service.go:103-126` 的 `activate()` 里
//   `time.NewTicker(watchInterval)`,每拍只做一件事:`s.engine.RefreshExternal()`。
//   bcu/bili23/ccswitch/dbx/ddnsgo/everything/flclash/gonavi/guoheview/heukms/keyviz/
//   litemonitor/openidea/papertodo/paseo/piclite/piik/quicklook/recordly/rufus/
//   rustdesk/subnetdesk/translucenttb 同一常量同一起法(逐包 grep 实证)。
// - 它轮询**什么**:`packages/go/supervisor/engine.go:324-345` 的 `RefreshExternal`
//   —— 只跑进程探针(classify → probe.Inspect)校正 external/stopped,**不碰磁盘、
//   不重拉列表**;"自有实例的存活由引擎 hold 的进程句柄感知,不需要轮询"
//   (`airsnip/service.go:101-102` 原注)。
// - 怎么不抢用户的屏:① 在途不刷(`engine.go:330-332`,原文「仅对静止态生效:
//   running/starting/stopping 时探测到的正是自己,会误导状态机」);② 探针瞬时失败
//   就不改变状态(`engine.go:334-337`「间隙补偿下一轮再来」);③ 广播去重在状态机里
//   (`engine.go:570-616`:`changed` 为假就不 `emit`,原话「无变化不广播」);
//   ④ 另外在每次 `GetStatus`/`dispatch` 前**即时校正一次**(`service.go:393-404`、
//   `:468-472`),轮询只是那三条的兜底,不是唯一入口 —— 百工的对偶是总览/命令钮本来
//   就现算 `instance_probe`,所以这里只补"常驻"这一漏。

/// 轮询间隔 = hanxi `airsnip/service.go:30` 的 `watchInterval`(5s),取实证值不另立档。
pub const STATUS_POLL_INTERVAL: Duration = Duration::from_secs(5);

/// 睡眠切片。轮询用**小步睡眠 + 累计判据**而不是"一次睡满 5s":
/// ① 退出编排不必等完整一拍(每片之间检查 stop 位);
/// ② 周期判据收在 [`PollClock::due`]，可由假时钟钉住,不依赖定时器精度。
const STATUS_POLL_SLICE: Duration = Duration::from_millis(500);

/// 一轮观测到的实例事实。词表与总览下发的 `status` 同源(判据 =
/// [`crate::bootstrap::instance_probe`] 的返回域,即 [`crate::bootstrap::COMMAND_STATES`])。
/// `pid` 进比较是有意的:同一档换个 pid 也是新事实 —— 徽标话术没变,但运行时长与
/// 「结束外部实例」的目标变了,不重画就是把旧身份留在屏上。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    pub status: String,
    pub pid: Option<u32>,
}

/// 界面上**此刻显示的**实例档(轮询去重账)。一张表两个写侧:
/// 总览落地([`UiModels::record_status`])与轮询广播([`status_events`])。
/// 为什么比的是"屏上写着什么"而不是"我上一轮读到什么":用户手动刷新拿到的可能比
/// 轮询更新,与自己的历史比会把这条更新当成"没变"永久漏掉(档案 #2 的陈旧副本形状)。
pub type StatusLedger = Arc<Mutex<HashMap<String, Observed>>>;

/// 纯函数:本轮可信读数 → 需要广播的事件,并就地更新账。
/// **只产出真变了的那些**(hanxi `supervisor/engine.go:570-616` 的 `changed` 闸,
/// 原话「无变化不广播」)。表里没有这个模块 = 屏上从没取过数(导航徽标的出厂值
/// "absent" 是占位符,不是观测),这一轮的读数就是新事实 → 照发。
pub fn status_events(
    ledger: &mut HashMap<String, Observed>,
    round: &[(String, Observed)],
) -> Vec<Event> {
    let mut out = Vec::new();
    for (module, obs) in round {
        if ledger.get(module).is_some_and(|had| had == obs) {
            continue;
        }
        out.push(Event::Instance {
            module: module.clone(),
            // 载荷只带实例档本身:体积/账本/远端列表一律不在这里(见 [`observe_round`])
            state: serde_json::json!({ "status": obs.status, "pid": obs.pid }),
        });
        ledger.insert(module.clone(), obs.clone());
    }
    out
}

/// 假时钟可钉的周期判据:第一轮在 `interval` 之后(不与首屏取数抢,同
/// [`crate::radar::spawn_startup`] 的"延迟一轮"口径),此后每满一个间隔扫一轮。
pub struct PollClock {
    interval_ms: u64,
    next_due_ms: u64,
}

impl PollClock {
    pub fn new(interval: Duration) -> Self {
        let interval_ms = interval.as_millis() as u64;
        Self {
            interval_ms,
            next_due_ms: interval_ms,
        }
    }

    /// `now_ms` = 单调毫秒(测试由假时钟喂,生产由 `Instant::elapsed` 喂)。
    pub fn due(&mut self, now_ms: u64) -> bool {
        if now_ms < self.next_due_ms {
            return false;
        }
        // 基准按**实际到点时刻**推进,不是 `+= interval_ms`:一次卡顿(系统休眠、
        // 探针慢)之后 `+=` 会连续补扫,把"每 5s 一轮"变成突发。这里的代价只是
        // 周期偶尔长半拍,而补扫的代价是多烧几轮进程枚举。
        self.next_due_ms = now_ms + self.interval_ms;
        true
    }

    /// 下一拍的应然时刻(假时钟断言用)。
    pub fn next_due_ms(&self) -> u64 {
        self.next_due_ms
    }
}

/// 要观测的模块 = 挂了落位 spec 的那些。判据是数据([`bg_modules::Module::spec`]
/// 是否在场),与 `bootstrap::dispatch_hosted` 的接管判据同一条,不立 id 名单。
/// `hidden` 条目不进(同 [`crate::radar::check_all`] 的理由:目录侧没有它的徽标行,
/// 扫了也无处可看,还白烧一轮进程枚举)。
pub fn hosted_targets(core: &Core) -> Vec<&'static bg_artifact::spec::Spec> {
    core.registry
        .catalog()
        .into_iter()
        .filter(|e| !e.hidden)
        .filter_map(|e| core.registry.get(e.id).and_then(|m| m.spec()))
        .collect()
}

/// 一轮真观测:逐模块现算「使用版本」落位目录 → [`crate::bootstrap::instance_probe`]。
///
/// **刻意不碰体积统计**:那是 [`crate::sizes`] 的目录 walk(一次几十 ms 起),只在总览
/// 里做;轮询只要"进程在不在场"这一件事 —— hanxi 同形(`RefreshExternal` 走
/// `probe.Inspect` 的进程枚举,`supervisor/engine.go:349-367`,零磁盘 IO)。
/// 两档不进这一轮(旧档保留、因此不广播):
/// ① 该模块有在途托管请求(`Core::hosted_inflight`)= 用户正在操作它。这是 hanxi
///    "running/starting/stopping 不刷"(`engine.go:330-332`)在百工的等价物:
///    百工的这三档都由在途请求罩着,拿轮询读数去盖动作结果就是抢用户的屏;
/// ② 目录判读失败 / `unconfirmed` —— hanxi `engine.go:334-337`「探针瞬时失败:
///    不改变状态(间隙补偿下一轮再来)」。读不准就翻徽标,比不翻更坏。
pub async fn observe_round(
    core: &Arc<Core>,
    targets: &[&'static bg_artifact::spec::Spec],
) -> Vec<(String, Observed)> {
    let mut round = Vec::new();
    for spec in targets {
        if core.hosted_inflight.lock().unwrap().contains(spec.id) {
            continue;
        }
        let tree = bg_artifact::Tree::open(core.versions_root.clone(), spec);
        let dir = match tree.current_exe_dir() {
            Ok(dir) => dir,
            Err(e) => {
                tracing::debug!(%e, module = spec.id, "状态轮询:落位目录判读失败,本轮不改状态");
                continue;
            }
        };
        let (status, pid) = crate::bootstrap::instance_probe(core, spec, dir).await;
        if status == "unconfirmed" {
            continue;
        }
        round.push((spec.id.to_string(), Observed { status, pid }));
    }
    round
}

/// 起常驻轮询:`main` 在建好事件泵之后调一次,`stop` 位由退出编排/关窗路径置起。
/// 广播走 [`Event::Instance`](bg-rpc 早已有的档位),绘制侧见 [`apply_instance_status`]。
pub fn spawn_status_watch(core: &Arc<Core>, ledger: StatusLedger, stop: Arc<AtomicBool>) {
    let targets = hosted_targets(core);
    let router = core.router.clone();
    let watch = Arc::clone(core);
    core.runtime.handle().spawn(async move {
        let mut clock = PollClock::new(STATUS_POLL_INTERVAL);
        let started = std::time::Instant::now();
        loop {
            tokio::time::sleep(STATUS_POLL_SLICE).await;
            if stop.load(Ordering::Relaxed) {
                return;
            }
            if !clock.due(started.elapsed().as_millis() as u64) {
                continue;
            }
            let round = observe_round(&watch, &targets).await;
            let events = status_events(&mut ledger.lock().unwrap(), &round);
            if !events.is_empty() {
                tracing::debug!(n = events.len(), "状态轮询:实例档有变,广播");
            }
            for ev in events {
                router.emit(ev);
            }
        }
    });
}

/// 轮询档的运行时长文案:事件载荷只有 `status`/`pid`,没有后端的 `uptime_secs`,
/// 所以按 pid 现取启动时刻 —— 与总览缺该键时的回落档同一条链
/// ([`crate::host_view::uptime_secs`] → `bg_win32::process::start_time`);
/// 拿不到就是空串,由 T-A 按"空不渲染"隐藏(不补 0、不编"刚刚")。
fn polled_uptime_text(status: &str, pid: Option<u64>) -> slint::SharedString {
    if !matches!(status, "running" | "external" | "starting" | "quitting") {
        return "".into();
    }
    crate::host_view::uptime_secs(pid, None)
        .as_u64()
        .map(|secs| crate::host_view::human_uptime(secs).into())
        .unwrap_or_default()
}

/// 托管页的按模块分仓(N2):切页不丢数据,后台事件写进各页自己的仓,
/// 只有当前页才回绑 HostedState;"失活 ≠ 停止托管" —— 进行中操作照常在后台推进。
struct HostedPage {
    versions: Rc<VecModel<ui_lib::VersionRow>>,
    logs: Rc<VecModel<ui_lib::LogLine>>,
    status: slint::SharedString,
    installed: slint::SharedString,
    busy: bool,
    progress: f32,
    progress_desc: slint::SharedString,
    operation_message: slint::SharedString,
    operation_failed: bool,
    // 回执条色档(-1 = 按 operation_failed 回落两档;0..3 = 装配根指定,见 HostedState)
    operation_tone: i32,
    // ── §2.2 HostedState 追加面(总览下发的实例/能力信息,页仓持久化供回绑)──
    status_tone: i32,
    pid_text: slint::SharedString,
    uptime_text: slint::SharedString,
    installed_error: slint::SharedString,
    remote_error: slint::SharedString,
    config_dir: slint::SharedString,
    repo_url: slint::SharedString,
    /// 仓库地址的显示分段(后端从同一个 `repo_url` 切出来;复制/打开永远用 `repo_url`)。
    /// 为什么要分段:Slint 没有 substring/indexOf,中段省略只能在 Rust 侧切好再下发。
    repo_host: slint::SharedString,
    repo_slug: slint::SharedString,
    /// 字段带四组的**能力位** = 该槽位那条动作的 id(判据 = 下发的 `actions[].slot`,
    /// 单源 `crate::host_view::BAND_SLOTS`)。空串 = 这个模块没有这个入口(未声明,或
    /// 声明了但能力位 Unwired)→ 原位那组/那颗钮整件不实例化,而不是摆一颗点了只能拿
    /// 拒语的假钮(档案 #32)。UI 侧因此一个动作 id 字面量都没有。
    band_install: slint::SharedString,
    band_data: slint::SharedString,
    band_shortcut: slint::SharedString,
    band_repo: slint::SharedString,
    /// 「结束外部实例」那颗钮的**声明位**(= `slot == host_view::SLOT_TERMINATE` 那条
    /// 动作的 id,与总览同一份下发)。为什么单独存:`terminate` 是"声明位 ∧ 运行时闸"的
    /// 合成结果,而状态轮询只带来运行时档 —— 没有这一位就只能重拉总览才能把钮放回去
    /// (那正是缺陷 2 要消掉的白烧)。空串 = 这个模块没有这个入口。
    terminate_slot: slint::SharedString,
    /// 「结束外部实例」那颗钮的**可见位**(声明位 ∧ 这一页真的看见外部实例在场;
    /// 判据与理由见 `state.slint` 的 `terminate` 注释)。不满足 = 空串 = 钮整件缺席。
    terminate: slint::SharedString,
    has_main_window: bool,
    has_stdout_log: bool,
    // ── 包渠道形态(MSIX)四键,2026-12-04 D39 只读半步;默认值逐字照 state.slint 的
    //    HostedState 出厂值(解包形态就是这三键的默认档,不需要额外下发也能保持现状)──
    manages_process: bool,
    package_channel: bool,
    package_phrase: slint::SharedString,
    install_wired: bool,
    actions: Rc<VecModel<ui_lib::ActionItem>>,
    /// spec 声明 `scope = Version` 的动作(渲染在版本表**行内**,钮的回调带该行版本号)。
    /// 与 `actions` 的分流判据只有一处:下发的 `actions[].slot`
    /// (由 `host_view::action_slot` 从 `ToolAction::scope` 与 `BAND_SLOTS` 算出);
    /// UI 不再自挂动作 id 名单;已有类型化入口的动词(uninstall)不重复出钮。
    row_actions: Rc<VecModel<ui_lib::ActionItem>>,
    /// spec 下发的动作作用面账本(id → "version"|"module")。判据单源仍是
    /// `ToolAction::scope`;这里只是缓存,供 "action" 分支决定 args 里有没有 version。
    action_scopes: Vec<(String, String)>,
    // ── 存储可观测性(TASKS-STORAGE §2 B;字段名与默认值逐字照 state.slint 的 HostedState,
    //    不造第二个同值键:数据目录路径单源仍是上面的 config_dir)──
    // 数值缺档 = -1.0(`install_files`),文本缺档 = 空串,布尔缺档 = false:
    // UI 用「size_text != ""」判"扫到过",所以"没扫出来"必须是空串而不是「—」
    // (「—」是 human_size 对 0 字节的既呈现档 = 真扫到空目录,两者必须分得开)。
    install_dir: slint::SharedString,
    install_files: f32,
    install_partial: bool,
    install_size_text: slint::SharedString,
    data_partial: bool,
    data_size_text: slint::SharedString,
    // 四态恒有值(缺字段回落 HostedState 的出厂值 "absent");reason 仅 failed、
    // target 仅 stale,其余档一律空串(不填猜测值)
    shortcut_state: slint::SharedString,
    shortcut_reason: slint::SharedString,
    shortcut_target: slint::SharedString,
    data_dir_shared: bool,
    data_dir_note: slint::SharedString,
    /// spec 声明动作的送达判据话术(id → phrase;§2.1 `actions[].phrase`,单源
    /// bg-artifact spec.rs::ProofClass::phrase——「判据未回读之前,百工没有资格宣布
    /// 成功」,hanxi airsnip/instance/prober.go:22-27「不自证成功」)。回执上屏用它。
    action_phrases: Vec<(String, String)>,
    /// 本页最近一次代发的动作 id:`module:` 回执只带通道不带方法名,不记就无从把
    /// 回执对到动作的判据话术(装填点见 "action" 分支,消费即清账)。
    pending_action: Option<String>,
    /// 最近一次安装失败的版本(§2.2 state=3 红行;成功/追平后清账)。
    /// **hanxi 未实现,百工新增**:失败只有页级 toast(`ManagedVersionPanel`),
    /// 红点四档里"失败"没有落到行——机主点名要分通道与逐行状态(§1-6)。
    failed_version: Option<String>,
    /// 是否已拉过 Overview:再进页面不自动重拉(hanxi onActivated 双刷去重教训)
    seen: bool,
    /// 自建轨道页仓(D57a)。为什么单独立一件而不是往上面那堆字段里塞:
    /// 那些键全是**托管形状**(版本表/进度/仓库/字段带/快捷方式),自建一家都不成立 ——
    /// 塞进去就等于用假值填真字段(档案 #17 那一族"看起来全绿其实填的是编的")。
    native: NativePage,
}

/// 自建轨道的一页(分段 + 两列结果表 + 一条告警条)。
///
/// `plan`/`report` 存的是**回执原文**:分段切换要重排行,重算只能从原文再来一次 ——
/// 在泵里折成中间结构再反推回去就是第二套事实(档案 #2)。
#[derive(Default)]
struct NativePage {
    /// 这一页是不是自建轨(判据 = 注册表 `kind()`,不是 id 名单)。
    is_native: bool,
    /// 是自建轨但装配根没有页面形状 = **缺口**,必须上屏说清,不许演成"这页没东西"。
    shape_missing: bool,
    title: slint::SharedString,
    subtitle: slint::SharedString,
    banner: slint::SharedString,
    /// 0=info 1=warn 2=error(与 `native-report.slint` 的 `banner_tone` 同档)
    banner_tone: i32,
    sections: Rc<VecModel<ui_lib::NativeSection>>,
    section_index: usize,
    rows: Rc<VecModel<ui_lib::NativeRow>>,
    empty_text: slint::SharedString,
    input_label: slint::SharedString,
    input_text: slint::SharedString,
    busy: bool,
    can_query: bool,
    /// 无输入区那一族的显式出口钮文案;空串 = 不渲染(单源 `host_view::NativePageDesc::refresh_label`)
    refresh_label: slint::SharedString,
    plan: Option<serde_json::Value>,
    report: Option<serde_json::Value>,
}

/// 行内动作(D69,2026-12-07):三段原文 —— 屏上文案、点下去发哪个方法、带哪个参数键值。
/// 全部来自**下发数据**,泵与组件都不发明:方法名是方言层声明过的那颗,参数值是上游/机主给的名字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowAction {
    pub label: String,
    pub method: String,
    pub arg_key: String,
    pub arg_value: String,
    /// 这颗钮要不要**先弹确认框**(D67 续)。默认 false —— 只有方言层显式写
    /// `"confirm": true` 的动作才拦一道;拦的时候**不发**任何东西。
    pub confirm: bool,
}

/// 结果表的一行(纯数据档,便于离线判据;上屏时才折成 `ui_lib::NativeRow`)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeCell {
    pub key: String,
    pub value: String,
    pub tone: i32,
    /// 空 = 这一行没有动作钮(在册前五家的形状零变化)
    pub actions: Vec<RowAction>,
}

impl NativeCell {
    fn new(key: String, value: String, tone: i32) -> Self {
        Self {
            key,
            value,
            tone,
            actions: Vec::new(),
        }
    }
    fn with_actions(key: String, value: String, tone: i32, actions: Vec<RowAction>) -> Self {
        Self {
            key,
            value,
            tone,
            actions,
        }
    }
}

/// 下发 JSON 的一行里带的动作钮。契约 = `actions: [{label, method, argKey, argValue}]`。
/// 三段(label/method/argKey)**缺一律丢这一颗** —— 宁可不长钮,也不长一颗
/// "点了不知道发什么"的钮;`argValue` 允许空串(有的动作本来无参,如"重新列出")。
fn row_actions(row: &serde_json::Value) -> Vec<RowAction> {
    let Some(o) = row.as_object() else {
        return Vec::new();
    };
    let Some(list) = o.get("actions").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|a| {
            let o = a.as_object()?;
            let label = o.get("label").and_then(|v| v.as_str())?;
            let method = o.get("method").and_then(|v| v.as_str())?;
            let arg_key = o.get("argKey").and_then(|v| v.as_str())?;
            if label.is_empty() || method.is_empty() || arg_key.is_empty() {
                return None;
            }
            Some(RowAction {
                label: label.to_string(),
                method: method.to_string(),
                arg_key: arg_key.to_string(),
                arg_value: o
                    .get("argValue")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                confirm: o.get("confirm").and_then(|v| v.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}
/// 分段条的一项。`count = -1` 是"不知道",与 `0`(确实没有)必须分得开。
type NativeTab = (String, i64, bool);

/// sysinfo 回执 → 分段 + 某一格的行(纯函数:吃 plan/report 两份 JSON,不碰窗口)。
///
/// 表题一律取 `report.plan` 里的 `label`(hanxi `SysInfoView.vue` 的中文口径),
/// 泵**不另写一份标签表**;plan 还没到时退回原始键名,并在告警条说"字段表未到"。
fn project_sysinfo(
    plan: Option<&serde_json::Value>,
    report: &serde_json::Value,
    section_index: usize,
) -> (Vec<NativeTab>, Vec<NativeCell>, String, i32, String) {
    use serde_json::Value as V;
    let sections = report.get("sections").and_then(|v| v.as_object());
    let plan_sections: Vec<&V> = plan
        .and_then(|p| p.get("sections"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let mut tabs: Vec<NativeTab> = Vec::new();
    let label_of = |key: &str| -> String {
        plan_sections
            .iter()
            .find(|s| s.get("key").and_then(|k| k.as_str()) == Some(key))
            .and_then(|s| s.get("title").and_then(|t| t.as_str()))
            .unwrap_or(key)
            .to_string()
    };
    // 分段顺序**以 plan 为准**(计划屏是声明面;回执少一段 = 那段整段失败,也要有 tab)
    let order: Vec<String> = if plan_sections.is_empty() {
        sections
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    } else {
        plan_sections
            .iter()
            .filter_map(|s| s.get("key").and_then(|k| k.as_str()).map(String::from))
            .collect()
    };
    for key in &order {
        let Some(sec) = sections.and_then(|o| o.get(key)) else {
            // 计划里有、回执里没有 ⇒ 这一段根本没交:count=-1(不知道),failed=true
            tabs.push((label_of(key), -1, true));
            continue;
        };
        if let Some(absent) = sec.get("absent").and_then(|v| v.as_str()) {
            tabs.push((label_of(key), -1, true));
            let _ = absent;
            continue;
        }
        match sec {
            V::Array(rows) => tabs.push((label_of(key), rows.len() as i64, false)),
            V::Object(_) => tabs.push((label_of(key), 1, false)),
            other => {
                let _ = other;
                tabs.push((label_of(key), -1, true));
            }
        }
    }
    let mut cells: Vec<NativeCell> = Vec::new();
    let Some(key) = order.get(section_index) else {
        return (
            tabs,
            cells,
            String::new(),
            0,
            "（没有可显示的分段）".to_string(),
        );
    };
    // 这一段的**声明序**字段表(计划屏里的顺序就是屏上顺序)。
    // 为什么不能直接遍历回执对象:`serde_json::Map` 默认是 BTreeMap ⇒ 遍历出来是**字母序**,
    // 机主看到的字段顺序就成了实现细节(实测第一版把「主频」排到了「型号」前面)。
    let plan_fields = || -> Vec<(String, String)> {
        plan_sections
            .iter()
            .find(|sec| sec.get("key").and_then(|v| v.as_str()) == Some(key))
            .and_then(|sec| sec.get("fields"))
            .and_then(|f| f.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|fd| {
                        Some((
                            fd.get("key")?.as_str()?.to_string(),
                            fd.get("label")?.as_str()?.to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    // 一行按声明序展开。计划外多出来的格子**不丢**(采集器多交一格 = 声明面与事实不符,
    // 那种事更要看得见),排在后面并退回原始键名。值按克隆交出:闭包不想跟调用方比谁活得久。
    let ordered_cells =
        |obj: &serde_json::Map<String, serde_json::Value>| -> Vec<(String, serde_json::Value)> {
            let decl = plan_fields();
            let mut out: Vec<(String, serde_json::Value)> = Vec::with_capacity(obj.len());
            for (k, label) in &decl {
                if let Some(v) = obj.get(k.as_str()) {
                    out.push((label.clone(), v.clone()));
                }
            }
            let mut extra: Vec<&String> = obj
                .keys()
                .filter(|k| !decl.iter().any(|(d, _)| d == k.as_str()))
                .collect();
            extra.sort();
            for k in extra {
                if let Some(v) = obj.get(k.as_str()) {
                    out.push((k.clone(), v.clone()));
                }
            }
            out
        };

    let sec = sections.and_then(|o| o.get(key));
    let errors: Vec<&str> = report
        .get("errors")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    let mut tone = 0i32;
    let mut banner = String::new();
    match sec {
        None => {
            tone = 2;
            banner = format!("{key}：这一段没有回执");
        }
        Some(V::Object(o)) if o.contains_key("absent") => {
            tone = 2;
            banner = format!(
                "{key} 整段失败：{}",
                o["absent"].as_str().unwrap_or("原因未给出")
            );
        }
        Some(V::Array(rows)) => {
            if rows.is_empty() {
                cells.push(NativeCell::new(
                    "本段".to_string(),
                    "这一段交回来 0 行".to_string(),
                    1,
                ));
            }
            for (i, row) in rows.iter().enumerate() {
                let Some(obj) = row.as_object() else { continue };
                let parts: Vec<String> = ordered_cells(obj)
                    .into_iter()
                    .map(|(label, v)| format!("{label}：{}", fact_text(&v)))
                    .collect();
                let head = obj
                    .get("name")
                    .or_else(|| obj.get("deviceID"))
                    .map(fact_text)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("第 {} 条", i + 1));
                // 有一格"采集不到" ⇒ 整行转黄,不许与看清了的行同一个颜色
                let row_tone = if parts.iter().any(|p| p.contains("采集不到")) {
                    1
                } else {
                    0
                };
                cells.push(NativeCell::with_actions(
                    head,
                    parts.join(" · "),
                    row_tone,
                    row_actions(row),
                ));
            }
        }
        Some(V::Object(o)) => {
            for (label, v) in ordered_cells(o) {
                let (text, t) = fact_cell(&v);
                cells.push(NativeCell::new(label, text, t));
                if t > tone {
                    tone = t;
                }
            }
        }
        _ => {}
    }
    if tone == 0 && !errors.is_empty() {
        // 段级失败两档都透传(hanxi `tools_sysinfo.go:63`):别只把红字留在 errors 数组里
        tone = 1;
    }
    if !errors.is_empty() && banner.is_empty() {
        banner = errors.join("；");
    } else if !errors.is_empty() {
        banner = format!("{banner}；{}", errors.join("；"));
    }
    let empty = if plan.is_none() {
        "（字段表未到，下面按原始键名显示）".to_string()
    } else {
        String::new()
    };
    (tabs, cells, banner, tone, empty)
}

/// 一格事实 → 文本 + 色档。`{"absent":"…"}` 是"拿不到",与空串、0 都不同档。
fn fact_cell(v: &serde_json::Value) -> (String, i32) {
    if let Some(a) = v.get("absent").and_then(|s| s.as_str()) {
        return (a.to_string(), 1);
    }
    (fact_text(v), 0)
}

/// 值的原文呈现(泵**不加工数值、不换算单位** —— 那是方言层与 releaseinfo 的事)。
fn fact_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// portkill 回执 → 分段 + 行(占用行一段、未能读取的路一段;两段都在同一张表里,
/// 因为机主要的是"这一屏看完就知道谁占着、哪几路没读到")。
fn project_portkill(
    report: &serde_json::Value,
) -> (Vec<NativeTab>, Vec<NativeCell>, String, i32, String) {
    use serde_json::Value as V;
    let verdict = report.get("verdict").and_then(|v| v.as_str()).unwrap_or("");
    let says = report.get("says").and_then(|v| v.as_str()).unwrap_or("");
    let mut cells: Vec<NativeCell> = Vec::new();
    let mut tabs: Vec<NativeTab> = Vec::new();
    let (banner, tone) = match verdict {
        "unwired" => (
            report
                .get("unwired")
                .and_then(|v| v.as_str())
                .unwrap_or("查询引擎未接线")
                .to_string(),
            1,
        ),
        "partial" => (says.to_string(), 1),
        "occupied" => (says.to_string(), 0),
        "vacant" => (says.to_string(), 0),
        "" => ("回执没有档位词，无法判断这屏该说什么".to_string(), 2),
        other => (format!("未知档位「{other}」，按原文显示"), 2),
    };
    let rows = report.get("occupants").and_then(|v| v.as_array());
    let n = rows.map(|a| a.len()).unwrap_or(0);
    tabs.push(("占用进程".to_string(), n as i64, false));
    if let Some(arr) = rows.as_ref() {
        for o in arr.iter() {
            let pid = o.get("pid").and_then(|v| v.as_u64()).unwrap_or(0);
            let head = format!(
                "pid {pid} · {}",
                o.get("processName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("名字未取到")
            );
            let mut parts: Vec<String> = Vec::new();
            for (k, label) in [
                ("protocol", "协议"),
                ("family", "族"),
                ("state", "状态"),
                ("localIp", "本机地址"),
                ("remoteIp", "远端地址"),
                ("remotePort", "远端端口"),
                ("imagePath", "镜像路径"),
                ("startedAtMs", "启动时刻"),
            ] {
                let (text, t) = match o.get(k) {
                    None | Some(V::Null) => ("—".to_string(), 0),
                    Some(v) => fact_cell(v),
                };
                if text == "—" || text.is_empty() {
                    continue;
                }
                let _ = t;
                parts.push(format!("{label} {text}"));
            }
            if let (Some(tier), Some(says)) = (
                o.get("ownerTier").and_then(|v| v.as_str()),
                o.get("ownerSays").and_then(|v| v.as_str()),
            ) {
                if !says.is_empty() {
                    parts.push(format!("属主档位 {tier}：{says}"));
                }
            }
            cells.push(NativeCell::with_actions(
                head,
                parts.join(" · "),
                if row_is_complete(o) { 0 } else { 1 },
                row_actions(o),
            ));
        }
    }
    let failed = report.get("failedRoutes").and_then(|v| v.as_array());
    let fn_ = failed.map(|a| a.len()).unwrap_or(0);
    if fn_ > 0 {
        tabs.push(("未能读取的表源".to_string(), fn_ as i64, true));
        for f in failed.into_iter().flatten() {
            cells.push(NativeCell::new(
                format!(
                    "未能读取 {}",
                    f.get("route").and_then(|v| v.as_str()).unwrap_or("?")
                ),
                f.get("detail")
                    .and_then(|v| v.as_str())
                    .unwrap_or("未给出原因")
                    .to_string(),
                2,
            ));
        }
    }
    // 缺件清单(未接线那一档)也上屏:它是"差哪几步"的账,不是错误日志
    if let Some(V::Array(missing)) = report.get("missing") {
        if !missing.is_empty() {
            tabs.push(("缺件清单".to_string(), missing.len() as i64, true));
            for m in missing {
                cells.push(NativeCell::new("缺件".to_string(), fact_text(m), 1));
            }
        }
    }
    (tabs, cells, banner, tone, String::new())
}

/// 这一行是不是**完整事实**(档位 full 且镜像路径在场)。反过来用:凡是不完整
/// (denied / reserved / gone / 读不到路径)⇒ 行色转黄 —— "读不到别人"不许画成与"看清了"同一颜色。
fn row_is_complete(o: &serde_json::Value) -> bool {
    let tier_full = o
        .get("ownerTier")
        .and_then(|v| v.as_str())
        .is_some_and(|t| t == "full");
    tier_full && o.get("imagePath").is_some_and(|v| !v.is_null())
}

impl HostedPage {
    fn new() -> Self {
        Self {
            versions: Rc::new(VecModel::default()),
            logs: Rc::new(VecModel::default()),
            status: "unknown".into(),
            installed: "".into(),
            busy: false,
            progress: 0.0,
            progress_desc: "".into(),
            operation_message: "".into(),
            operation_failed: false,
            // 出厂 -1:没有装配根指定色档时,回执条仍是旧的"红/绿"两档行为
            operation_tone: -1,
            status_tone: 0,
            pid_text: "".into(),
            uptime_text: "".into(),
            installed_error: "".into(),
            remote_error: "".into(),
            config_dir: "".into(),
            repo_url: "".into(),
            repo_host: "".into(),
            repo_slug: "".into(),
            // 能力位默认空串:首帧还没拿到总览时,字段带按"没有这些入口"渲染,
            // 不许先摆一颗钮再等后端说话(那正是机主看到的"注定失败的按钮")
            band_install: "".into(),
            band_data: "".into(),
            band_shortcut: "".into(),
            band_repo: "".into(),
            // 同上:首帧没有总览,这颗钮不出场(不许先摆钮再等后端说话)
            terminate_slot: "".into(),
            terminate: "".into(),
            has_main_window: false,
            // 包渠道四键的出厂档 = **解包形态**的档(manages_process/install_wired 为真,
            // 包渠道由总览下发覆盖):默认值取"今天的行为",漏下发也不会改变既有形态。
            manages_process: true,
            package_channel: false,
            package_phrase: "".into(),
            install_wired: true,
            has_stdout_log: false,
            actions: Rc::new(VecModel::default()),
            row_actions: Rc::new(VecModel::default()),
            action_scopes: Vec::new(),
            // 一律取 HostedState 的出厂默认(空串 / -1.0 / false / "absent"):
            // 首帧还没拿到总览时,UI 按"整组缺席"渲染,不许看见编出来的数
            install_dir: "".into(),
            install_files: -1.0,
            install_partial: false,
            install_size_text: "".into(),
            data_partial: false,
            data_size_text: "".into(),
            shortcut_state: "absent".into(),
            shortcut_reason: "".into(),
            shortcut_target: "".into(),
            data_dir_shared: false,
            data_dir_note: "".into(),
            action_phrases: Vec::new(),
            pending_action: None,
            failed_version: None,
            seen: false,
            native: NativePage::default(),
        }
    }
}

/// 泵直写的模型与 UI 线程请求账本;切页不取消后台动作。
#[derive(Clone)]
pub struct UiModels {
    pages: Rc<RefCell<HashMap<String, Rc<RefCell<HostedPage>>>>>,
    pub hits: Rc<VecModel<SearchHit>>,
    requests: Rc<RefCell<Requests>>,
    tx: tokio::sync::mpsc::Sender<Command>,
    /// 设置落盘根(`state/app.json` 的所在)。
    /// 「以后这个模块不再问」这一份名单要在**两处**被读到:设置页那一组要显示它、
    /// 强杀入口要据此决定弹不弹框(`crate::settings::terminate_no_ask`)。
    /// 为什么不缓存进页仓:它不是页面状态,是机主的持久偏好 —— 缓存就多一处真相源,
    /// 而这份文件小(getpid 级 IO),读一次比维持一致性便宜(档案 #2)。
    state_root: std::path::PathBuf,
    /// 界面上此刻显示的实例档(常驻轮询的去重账;判据与出处见 [`status_events`])。
    /// 为什么挂在泵而不挂 `Core`:`Core` 是跨线程的装配根(它不该知道"屏上写着什么"),
    /// 而这份账的语义**就是**屏幕现状 —— 写侧只有落屏点(总览落地 / 轮询广播)。
    pub status_ledger: StatusLedger,
    /// N9 尾 `rt:` 刷新要用的两份装配根输入(版本根 + 目录)。
    /// 为什么挂泵而不挂 `Core` 传参:刷新发生在**装/卸成功那一刻的事件处理里**
    /// (`apply_event` 手里只有 models),让 `Core` 穿过整条泵链会把"装配根不该知道
    /// 屏幕细节"这条立场破掉。这两样是刷新所需的最小输入,多一样都不给。
    pub versions_root: std::path::PathBuf,
    pub registry: Arc<bg_modules::Registry>,
    /// N10 悬停浮层的**单发计时器句柄**(450ms)。为什么挂在泵:浮层的"到点才亮"这件事
    /// 必须能被下一次 hover-off / 切页 / 点击**撤销** —— 句柄不攥在谁手里,迟到的点亮
    /// 就会挂在一个已经离开的行上(与 N3「失活页四斩」同族坑)。
    pub hover_timer: Rc<RefCell<Option<OnceTimer>>>,
}

impl UiModels {
    /// 总览落地 = 屏上此刻显示的实例档 → 记进去重账。
    /// 为什么必须由落屏点记:轮询若与"自己上一轮的读数"比,一次用户手动刷新拿到的
    /// 更新档会被当成"没变"永久漏掉(档案 #2 的陈旧副本形状);比"屏上写着什么"才成立。
    pub fn record_status(&self, module: &str, status: &str, pid: Option<u64>) {
        self.status_ledger.lock().unwrap().insert(
            module.to_owned(),
            Observed {
                status: status.to_owned(),
                // >u32 的异形数不是 Windows pid,不截断(同 host_view::uptime_secs 的口径)
                pid: pid.and_then(|p| u32::try_from(p).ok()),
            },
        );
    }

    fn page(&self, module: &str) -> Rc<RefCell<HostedPage>> {
        self.pages
            .borrow_mut()
            .entry(module.to_owned())
            .or_insert_with(|| Rc::new(RefCell::new(HostedPage::new())))
            .clone()
    }

    /// 回归/外部视角:指定模块页的版本仓(同一个 Rc,泵与断言共用一份)。
    pub fn versions_of(&self, module: &str) -> Rc<VecModel<ui_lib::VersionRow>> {
        self.page(module).borrow().versions.clone()
    }
    pub fn logs_of(&self, module: &str) -> Rc<VecModel<ui_lib::LogLine>> {
        self.page(module).borrow().logs.clone()
    }
}

/// 页面仓 → HostedState 的唯一回绑通道(可见状态只从这里出)。
fn bind_page(win: &AppWindow, page: &HostedPage) {
    let h = win.global::<HostedState>();
    h.set_versions(ModelRc::from(page.versions.clone()));
    h.set_log_lines(ModelRc::from(page.logs.clone()));
    h.set_status(page.status.clone());
    h.set_installed(page.installed.clone());
    h.set_busy(page.busy);
    h.set_progress(page.progress);
    h.set_progress_desc(page.progress_desc.clone());
    h.set_operation_message(page.operation_message.clone());
    h.set_operation_failed(page.operation_failed);
    h.set_operation_tone(page.operation_tone);
    // §2.2 追加面(字段名逐字照契约)
    h.set_status_tone(page.status_tone);
    h.set_pid_text(page.pid_text.clone());
    h.set_uptime_text(page.uptime_text.clone());
    h.set_installed_error(page.installed_error.clone());
    h.set_remote_error(page.remote_error.clone());
    h.set_config_dir(page.config_dir.clone());
    h.set_repo_url(page.repo_url.clone());
    h.set_repo_host(page.repo_host.clone());
    h.set_repo_slug(page.repo_slug.clone());
    h.set_band_install(page.band_install.clone());
    h.set_band_data(page.band_data.clone());
    h.set_band_shortcut(page.band_shortcut.clone());
    h.set_band_repo(page.band_repo.clone());
    h.set_terminate(page.terminate.clone());
    h.set_has_main_window(page.has_main_window);
    h.set_has_stdout_log(page.has_stdout_log);
    // 包渠道四键(缺席判据全在后端,泵只搬运;见 `pkgchan`)
    h.set_manages_process(page.manages_process);
    h.set_package_channel(page.package_channel);
    h.set_package_phrase(page.package_phrase.clone());
    h.set_install_wired(page.install_wired);
    h.set_actions(ModelRc::from(page.actions.clone()));
    h.set_row_actions(ModelRc::from(page.row_actions.clone()));
    // 存储可观测性 11 位(名字逐字照 state.slint;缺数据就是上面的默认值,不编)
    h.set_install_dir(page.install_dir.clone());
    h.set_install_files(page.install_files);
    h.set_install_partial(page.install_partial);
    h.set_install_size_text(page.install_size_text.clone());
    h.set_data_partial(page.data_partial);
    h.set_data_size_text(page.data_size_text.clone());
    h.set_shortcut_state(page.shortcut_state.clone());
    h.set_shortcut_reason(page.shortcut_reason.clone());
    h.set_shortcut_target(page.shortcut_target.clone());
    h.set_data_dir_shared(page.data_dir_shared);
    h.set_data_dir_note(page.data_dir_note.clone());
    bind_native(win, page);
}

/// 自建轨道的页仓 → `NativeState`。与 `bind_page` 同一个调用点、同一份判据:
/// 回绑只搬运不重拉(N2 那条纪律对自建页同样成立)。
fn bind_native(win: &AppWindow, page: &HostedPage) {
    let n = win.global::<ui_lib::NativeState>();
    let p = &page.native;
    n.set_is_native(p.is_native);
    n.set_title(p.title.clone());
    n.set_subtitle(p.subtitle.clone());
    n.set_banner(p.banner.clone());
    n.set_banner_tone(p.banner_tone);
    n.set_sections(ModelRc::from(p.sections.clone()));
    n.set_section_index(p.section_index as i32);
    n.set_rows(ModelRc::from(p.rows.clone()));
    n.set_empty_text(p.empty_text.clone());
    n.set_input_label(p.input_label.clone());
    n.set_input_text(p.input_text.clone());
    n.set_busy(p.busy);
    n.set_can_query(p.can_query);
    n.set_refresh_label(p.refresh_label.clone());
}

/// 装配根有没有给这一家页面形状(`host_view::native_page` 那张表的可测出口)。
pub fn native_shape_known(id: &str) -> bool {
    host_view::native_page(id).is_some()
}

/// 分段条整表替换(自建页每次回执都是整屏重算,没有增量语义)。
fn set_sections(model: &Rc<VecModel<ui_lib::NativeSection>>, tabs: &[NativeTab]) {
    model.clear();
    for (label, count, failed) in tabs {
        model.push(ui_lib::NativeSection {
            label: label.clone().into(),
            count: *count as i32,
            failed: *failed,
        });
    }
}

fn set_rows(model: &Rc<VecModel<ui_lib::NativeRow>>, cells: &[NativeCell]) {
    model.clear();
    for c in cells {
        model.push(ui_lib::NativeRow {
            key: c.key.clone().into(),
            value: c.value.clone().into(),
            tone: c.tone,
            actions: {
                let m = std::rc::Rc::new(slint::VecModel::<ui_lib::NrRowAction>::default());
                for a in &c.actions {
                    m.push(ui_lib::NrRowAction {
                        label: a.label.clone().into(),
                        method: a.method.clone().into(),
                        arg_key: a.arg_key.clone().into(),
                        arg_value: a.arg_value.clone().into(),
                    });
                }
                slint::ModelRc::from(m)
            },
        });
    }
}

/// 打开自建模块的一页:先定形状,再按计划屏/自动查询投递命令。
///
/// 三条判据在这一处合成,不分叉成两份名单:
/// ① 是不是自建轨 = 注册表 `kind()`(模块自己声明的事实),不是 id 名单;
/// ② 有没有形状 = `host_view::native_page`;
/// ③ 自动不自动查 = 形状里的 `auto_query`(只读零副作用才自动)。
fn open_native(registry: &Arc<bg_modules::Registry>, models: &UiModels, module: &str) -> bool {
    // 判据取自**目录条目**(`kind` 与展示名、说明是同一份事实),不构造模块实例:
    // `Registry::get` 每次都 `new` 一个 Box,为读一个 kind 去实例化就是白烧
    // (托管模块的 ctor 以后带上 IO 时,那种写法会把"打开一页"变成"初始化一个模块")。
    let Some(entry) = registry.catalog().into_iter().find(|e| e.id == module) else {
        return false;
    };
    // 判据取目录条目的 `kind`(与注册表里模块的 `kind()` 同源:`KindTag::Native`)
    let is_native = matches!(entry.kind, bg_modules::KindTag::Native);
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        p.native.is_native = is_native;
        p.native.title = entry.name_cn.into();
        // 一句话说明取自同一条目录条目(D32 的文案单源),泵不另写一句
        p.native.subtitle = entry.description.into();
        p.native.shape_missing = is_native && !native_shape_known(module);
    }
    if !is_native {
        return false;
    }
    if p_shape_missing(&page) {
        // 缺口必须上屏:演成"这页没东西"就是把没做完说成没有(§0 不许谎报)
        let mut p = page.borrow_mut();
        p.native.banner =
            format!("“{module}” 已按自建轨登记，但装配根还没有它的页面形状 —— 这是缺口，不是空页")
                .into();
        p.native.banner_tone = 2;
        p.native.empty_text = "（本页没有可显示的内容）".into();
        return true;
    }
    let desc = host_view::native_page(module).expect("上面已验过形状在场");
    {
        let mut p = page.borrow_mut();
        p.native.input_label = desc.input_label.into();
        p.native.refresh_label = desc.refresh_label.into();
        p.native.can_query = true;
        p.native.busy = true;
    }
    // 计划屏(纯数据,不取数)与首查两条命令各占一个通道,回执按通道分流(见 apply_event)
    let send = |method: &str, args: serde_json::Value| {
        let cmd = Command::Module {
            module: module.to_string(),
            method: method.to_string(),
            args,
        };
        models
            .tx
            .try_send(cmd)
            .map_err(|e| format!("命令提交失败，{e}"))
    };
    if let Err(e) = send(desc.plan_method, serde_json::json!({})) {
        let mut p = page.borrow_mut();
        p.native.busy = false;
        p.native.banner = format!("计划屏投递失败：{e}").into();
        p.native.banner_tone = 2;
        return true;
    }
    if desc.auto_query {
        if let Err(e) = send(
            desc.query_method,
            serde_json::json!({ "level": "overview" }),
        ) {
            let mut p = page.borrow_mut();
            p.native.busy = false;
            p.native.banner = format!("采集投递失败：{e}").into();
            p.native.banner_tone = 2;
        }
    } else {
        let mut p = page.borrow_mut();
        p.native.busy = false;
    }
    true
}

fn p_shape_missing(page: &Rc<std::cell::RefCell<HostedPage>>) -> bool {
    page.borrow().native.shape_missing
}

/// 自建页的一次查询投递(输入区送出 / 刷新钮)。
fn native_query(win: &AppWindow, models: &UiModels, module: &str, text: &str) {
    let Some(desc) = host_view::native_page(module) else {
        return;
    };
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        p.native.input_text = text.into();
        p.native.busy = true;
    }
    bind_native(win, &page.borrow());
    let args = if desc.input_label.is_empty() {
        // 无输入区 ⇒ 刷新就是按默认档重采一次
        serde_json::json!({ "level": "overview" })
    } else {
        // 参数**原样送**给方言层,由它判合法并给拒语(判据单源在 spec::parse_port_arg);
        // 泵自己转数字就是把校验做两处,两边一旦漂了就是屏上与引擎各说一套。
        // 键名取装配根的形状位(2026-12-07 修:原先硬编 `port`,那是 portkill 的形状 ——
        // lan 的输入区键名是 `target`,按查询钮就发成缺参,屏上表现是"点了没反应"。
        // 同一份错误在 `native-refresh` 那一支还有第二处,一起修掉,不留"同一规则写两遍"。)
        serde_json::json!({ desc.arg_key: text.trim() })
    };
    let cmd = Command::Module {
        module: module.to_string(),
        method: desc.query_method.to_string(),
        args,
    };
    if let Err(e) = models.tx.try_send(cmd) {
        let mut p = page.borrow_mut();
        p.native.busy = false;
        p.native.banner = format!("查询投递失败：{e}").into();
        p.native.banner_tone = 2;
        bind_native(win, &p);
    }
}

/// 从这一页**缓存的回执**里找回那颗动作的原始 JSON(为的是读 `confirm` / `confirmBody`)。
/// 递归扫所有"对象里带 actions 数组"的节点 —— 回执形状各家不同(`rows` / `usage` / 分段数组),
/// 泵不按模块认形状,只按契约找契约,免得又写一份"每家一段 if"。
fn find_row_action(
    v: &serde_json::Value,
    method: &str,
    arg_key: &str,
    arg_value: &str,
) -> Option<serde_json::Value> {
    use serde_json::Value as V;
    match v {
        V::Array(items) => items
            .iter()
            .find_map(|it| find_row_action(it, method, arg_key, arg_value)),
        V::Object(o) => {
            if let Some(list) = o.get("actions").and_then(|a| a.as_array()) {
                let hit = list.iter().find(|a| {
                    a.get("method").and_then(V::as_str) == Some(method)
                        && a.get("argKey").and_then(V::as_str) == Some(arg_key)
                        && a.get("argValue").and_then(V::as_str) == Some(arg_value)
                });
                if hit.is_some() {
                    return hit.cloned();
                }
            }
            o.values()
                .find_map(|x| find_row_action(x, method, arg_key, arg_value))
        }
        _ => None,
    }
}

/// 行内动作的泵侧落点(D69,2026-12-07):三段原文折成 `Command::Module{method, args:{key:value}}`
/// 投出去。三条纪律:
/// ① **只搬运不判定** —— 方法在不在本家动词表内、参数形状合不合法,都是方言层 `reply` 的
///    机械拒(判据在那边);泵预演一遍就是第二套判据,两边迟早漂。
/// ② 参数值**原样带上**(不 trim、不改写):trim 与形状闸归方言层,那里有拒语词表兜着。
/// ③ 投递失败必须现形(同 `native_query`:busy 落下 + 告警条 + tone=2),不许静默丢。
fn native_row_action(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    method: &str,
    arg_key: &str,
    arg_value: &str,
) {
    // ── 确认闸(D67 续)──
    // 方言层给某颗动作写了 `"confirm": true` ⇒ 泵**不发**,先开确认框;
    // 框正文也只吃方言层给的 `confirmBody`(泵不发明"你确定吗"这种空话)。
    // 写了 confirm=true 却没给正文 ⇒ 拒到底:不开假框、不投递,告警条说清缺件。
    let page = models.page(module);
    let meta = page
        .borrow()
        .native
        .report
        .as_ref()
        .and_then(|r| find_row_action(r, method, arg_key, arg_value));
    let wants_confirm = meta
        .as_ref()
        .and_then(|m| m.get("confirm").and_then(|v| v.as_bool()))
        .unwrap_or(false);
    if wants_confirm {
        let body = meta
            .as_ref()
            .and_then(|m| m.get("confirmBody").and_then(|v| v.as_str()))
            .unwrap_or("")
            .to_string();
        if body.is_empty() {
            let mut p = page.borrow_mut();
            p.native.banner = format!(
                "这颗动作钮声明了要确认却没给确认正文（confirmBody 缺失），已拒发：{method}"
            )
            .into();
            p.native.banner_tone = 2;
            drop(p);
            bind_native(win, &page.borrow());
            return;
        }
        let mut p = page.borrow_mut();
        p.native.busy = false;
        drop(p);
        models.requests.borrow_mut().pending_row_action = Some((
            module.to_string(),
            method.to_string(),
            arg_key.to_string(),
            arg_value.to_string(),
        ));
        win.set_confirm_title(format!("确认执行：{arg_value}").into());
        win.set_confirm_body(body.into());
        win.set_confirm_kind(3);
        bind_native(win, &page.borrow());
        return;
    }
    dispatch_row_action(win, models, module, method, arg_key, arg_value)
}

/// 真投递(确认框点「好」之后也走这一枚,不分叉第二条路)。
fn dispatch_row_action(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    method: &str,
    arg_key: &str,
    arg_value: &str,
) {
    if module.is_empty() || method.is_empty() || arg_key.is_empty() {
        // 三段里任何一段为空都不许投出去:那是一颗"点了不知道发什么"的钮,
        // 组件侧已经把这种钮丢掉了(row_actions 的三段齐全闸),这里再兜一道是防御,
        // 不是第二套判据 —— 它不解释语义,只拒绝畸形投递。
        return;
    }
    let page = models.page(module);
    page.borrow_mut().native.busy = true;
    bind_native(win, &page.borrow());
    let cmd = Command::Module {
        module: module.to_string(),
        method: method.to_string(),
        args: serde_json::json!({ arg_key: arg_value }),
    };
    if let Err(e) = models.tx.try_send(cmd) {
        let mut p = page.borrow_mut();
        p.native.busy = false;
        p.native.banner = format!("动作投递失败：{e}").into();
        p.native.banner_tone = 2;
        bind_native(win, &p);
    }
}

/// 存回执:计划屏(数组形状)与结果表(对象/数组形状)分两位缓存,不互相覆写。
fn stash_native_reply(models: &UiModels, module: &str, value: &serde_json::Value) {
    let page = models.page(module);
    let mut p = page.borrow_mut();
    p.native.busy = false;
    if value.get("sections").and_then(|v| v.as_array()).is_some() {
        p.native.plan = Some(value.clone());
    } else {
        p.native.report = Some(value.clone());
    }
}

/// 自建页的重投影(回执到了要投、机主换分段也要投 —— 同一个出口,不分叉两份算法)。
fn reproject_native(win: &AppWindow, models: &UiModels, module: &str) {
    let page = models.page(module);
    if host_view::native_page(module).is_none() {
        bind_native(win, &page.borrow());
        return;
    }
    let (tabs, cells, banner, tone, empty) = match module {
        "sysinfo" => {
            // 投影只吃**缓存的回执原文**(`stash_native_reply` 那一步存下的),
            // 不吃"当前这条 JSON" —— 计划屏与结果表两条回执谁先到都可能,
            // 从缓存重算才不会因为到达顺序给出两张不同的屏(判据见下方两条测试)。
            let guard = page.borrow();
            let report = guard.native.report.clone().unwrap_or_default();
            match report.get("unwired").and_then(|v| v.as_str()) {
                // 缺件回执:分段条不建(一段都没有)、表空、告警条说差哪几步
                Some(text) => (
                    Vec::new(),
                    Vec::new(),
                    text.to_string(),
                    1,
                    "（未接线，本页没有数据）".to_string(),
                ),
                None => project_sysinfo(
                    guard.native.plan.as_ref(),
                    &report,
                    guard.native.section_index,
                ),
            }
        }
        _ => {
            let guard = page.borrow();
            let report = guard.native.report.clone().unwrap_or_default();
            project_portkill(&report)
        }
    };
    {
        let mut p = page.borrow_mut();
        set_sections(&p.native.sections, &tabs);
        set_rows(&p.native.rows, &cells);
        if !banner.is_empty() || module == "portkill" {
            p.native.banner = banner.into();
            p.native.banner_tone = tone;
        }
        p.native.empty_text = empty.into();
    }
    bind_native(win, &page.borrow());
}

#[derive(Default)]
struct Requests {
    next_id: u64,
    pending: HashMap<String, PendingRequest>,
    confirmation: Option<(String, String)>,
    /// 待确认的**自建轨行内动作**(D67 续):`(模块, 方法, 参数键, 参数值)`。
    /// 与 `confirmation`(托管卸载)分两位:两者的确认框文案来源、后续动作完全不同,
    /// 合成一位就会互相顶掉(开过卸载框再点行内钮,确认时发的是哪一个说不清)。
    pending_row_action: Option<(String, String, String, String)>,
}

struct PendingRequest {
    id: u64,
    call: HostedCommand,
    completion: Option<String>,
    progress: Option<(u64, u64, String)>,
    /// **引擎回灌的版本号**(D45)。`Install { version: None }`("装最新"档)提交时界面手里
    /// 没有版本号,行就标不出来;引擎在远端列表闸后定出 `want_ver`,经
    /// [`bg_rpc::Event::InstallTarget`] 落在这里,标行以它为先、请求里的版本号兜底。
    installing: Option<String>,
    /// **静默重拉**:成功回执不覆写回执条(动作自己的那句话必须留在屏上)。
    /// 动作后的总览重拉走这一档 —— 旧代码在这里写死「刷新成功」,把刚落的动作回执
    /// 冲掉(机主看到的"绿色刷新成功"就是这么来的);失败仍要说(那是新事实)。
    quiet: bool,
}

/// 注入目录;返回模型集合(泵直写)。模型挂进各自 global,根只留共享数据。
pub fn seed_catalog(win: &AppWindow, core: &Core) -> UiModels {
    let entries = core.registry.catalog();
    let cards: Vec<UiModuleCard> = entries
        .iter()
        .filter(|e| !e.hidden) // 隐藏条目只经搜索穿透(D6)
        .map(|e| UiModuleCard {
            id: e.id.into(),
            name: e.name_cn.into(),
            category: e.category.into(),
            status: "absent".into(),
            installed: "".into(),
            latest: "".into(),
            pre: false,
            hidden: e.hidden,
            // N10:一句话说明随目录下发(取材 hanxi catalog.go,口径见 registry 注释),
            // 首页卡片与悬停浮层共用同一份,不在 UI 侧另拼。
            description: e.description.into(),
            // N9:图标名由装配根解析(轨口径单源 `bg_modules::registry::icon_track`)。
            // 解析不出来就是 generic 盒,**空白格不存在于这套口径**。
            icon: host_view::nav_icon(e.id).into(),
            // N9 尾 `rt:` 运行期像素档(与侧栏同源同优先级:运行期 > 入库轨 > 矢量)。
            // 曾经卡片只走单级查找,和侧栏分叉过一次(档案 #39)—— 两处的数据面也同源。
            runtime_icon: crate::runtimeicons::cache()
                .image_for(e.id)
                .unwrap_or_default(),
            has_runtime_icon: crate::runtimeicons::cache().has(e.id),
        })
        .collect();

    let models = UiModels {
        pages: Rc::new(RefCell::new(HashMap::new())),
        hits: Rc::new(VecModel::<SearchHit>::default()),
        requests: Rc::new(RefCell::new(Requests::default())),
        tx: core.router.command_sender(),
        state_root: core.state_root.clone(),
        status_ledger: Arc::new(Mutex::new(HashMap::new())),
        hover_timer: Rc::new(RefCell::new(None)),
        versions_root: core.versions_root.clone(),
        registry: core.registry.clone(),
    };
    // N8 两层导航:组表/组序/组内排序/折叠态全在装配根算好(host_view::build_nav_groups),
    // UI 纯渲染 —— 与"呈现事实不在 UI 侧另算"的 §1 纪律同条。折叠记忆从 app.json 读,
    // 无记忆 = 空表 = 全折叠(出厂态)。
    let groups = host_view::build_nav_groups(
        &entries,
        &crate::settings::load(&core.state_root).nav_open_groups,
    );
    win.set_cards(ModelRc::from(Rc::new(VecModel::from(cards))));
    win.set_nav_groups(ModelRc::from(Rc::new(VecModel::from(groups))));
    // N4 侧栏「常用与最近」分区(空名单整段不实例化,判据在 host_view::recent_items)
    host_view::paint_recents(win, &entries, &core.state_root);
    // 固定页的图标(未写 = 空 = 回落 box,这里显式给以免两处口径)
    win.set_home_icon("workbench".into());
    win.set_settings_icon("settings".into());
    win.set_search_hits(ModelRc::from(models.hits.clone()));
    let hosted = win.global::<HostedState>();
    hosted.set_versions(ModelRc::from(Rc::new(
        VecModel::<ui_lib::VersionRow>::default(),
    )));
    hosted.set_log_lines(ModelRc::from(Rc::new(
        VecModel::<ui_lib::LogLine>::default(),
    )));
    models
}

/// 主题档位 → 立即应用(乐观更新:先刷 UI,落盘失败不回滚)。
pub fn apply_theme(win: &AppWindow, mode: ThemeMode) {
    let dark = crate::settings::is_dark(mode);
    win.global::<Theme>().set_is_dark(dark);
    win.global::<SettingsState>().set_theme(match mode {
        ThemeMode::Light => ThemeChoice::Light,
        ThemeMode::Dark => ThemeChoice::Dark,
        ThemeMode::System => ThemeChoice::System,
    });
}

/// 启动时恢复持久化档位(main 在建窗后调一次)。
pub fn restore_theme(win: &AppWindow, state_root: &std::path::Path) {
    apply_theme(win, crate::settings::load(state_root).theme);
}

/// UI 语义事件 → bg_rpc::Command(枚举折叠,无字符串反射出 UI)。
pub fn wire_commands(win: &AppWindow, core: &Core, models: &UiModels) {
    let weak = win.as_weak();
    // 目录条目克隆进来给「常用与最近」重建用(&'static 内容,克隆的只是引用表)。
    // 每次 open 整体重建而不是增量插一行:名单是持久偏好,≤6 行,换整表没有中间态。
    let catalog_entries = core.registry.catalog();
    // 自建轨道的分流要按注册表 `kind()` 判(判据是模块自己声明的事实,不是 id 名单),
    // 闭包是 'static 的,拿不到 `&Core` ⇒ 把注册表这一份 Arc 克隆进来。
    let registry = Arc::clone(&core.registry);
    let models = models.clone();
    // 行内动作(D69):三段原文单独一条回调,**不塞进 `command` 的 arg/ctx** ——
    // 参数值是机主/上游给的名字(发行版名、工具名),拿分隔符打包就是给注入开门。
    {
        let weak = win.as_weak();
        let models = models.clone();
        win.on_native_row_action(move |method, arg_key, arg_value| {
            let Some(win) = weak.upgrade() else { return };
            let module = win.get_current_module().to_string();
            native_row_action(
                &win,
                &models,
                &module,
                method.as_str(),
                arg_key.as_str(),
                arg_value.as_str(),
            );
        });
    }
    win.on_command(move |name, module, arg, ctx| {
        let Some(win) = weak.upgrade() else { return };
        match name.as_str() {
            // ── 弹层:确认目标只由 Rust 保存,取消零副作用 ──
            "confirm-cancel" => {
                let mut r = models.requests.borrow_mut();
                r.confirmation = None;
                // 行内动作的待确认位一起清:**取消就是什么都没发**(D67 的硬口径),
                // 留着它等于"下一次点确认会补发一个机主已经撤掉的请求"
                r.pending_row_action = None;
                drop(r);
                win.set_confirm_kind(0);
                return;
            }
            "confirm-ok" => {
                // kind=3 是自建轨行内动作的确认(D67 续):走另一条 pending 位,
                // 与卸载确认互不顶替
                if win.get_confirm_kind() == 3 {
                    let pending = models.requests.borrow_mut().pending_row_action.take();
                    win.set_confirm_kind(0);
                    if let Some((module, method, arg_key, arg_value)) = pending {
                        dispatch_row_action(
                            &win,
                            &models,
                            &module,
                            &method,
                            &arg_key,
                            &arg_value,
                        );
                    }
                    return;
                }
                let target = models.requests.borrow_mut().confirmation.take();
                win.set_confirm_kind(0);
                if let Some((module, version)) = target {
                    submit_hosted(
                        &win,
                        &models,
                        &module,
                        HostedCommand::Uninstall { version },
                        None,
                    );
                }
                return;
            }

            // ── 「结束外部实例」(TASKS-TERMINATE §2)──
            // 流程被结构定死:`probe → 界面回显身份 → 机主确认 → terminate(token, mode)`。
            // 泵手里**没有 pid 也没有令牌**:目标由装配根现算(`terminate_flow`),
            // 令牌留在 `Core::kill_tokens`(见 lib.rs 注释),这里只发意图与模式。
            "terminate" => {
                // 命令名与动作 id 同源:UI 送来的 arg 就是能力位里那条动作的 id,
                // 泵不认字面量,只比 `host_view::TERMINATE_ACTION`(判据单源)。
                if arg.as_str() != crate::host_view::TERMINATE_ACTION {
                    message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("操作未执行：{module} 未声明动作 {arg}"),
                        true,
                    );
                    return;
                }
                if win.get_current_module() != module {
                    message(
                        &win,
                        &models,
                        module.as_str(),
                        "操作未执行：目标不属于当前页面",
                        true,
                    );
                    return;
                }
                // 点击当帧就把"在核对身份"落屏:回执条不许留白(与 "action" 分支同纪律)
                message_tone(
                    &win,
                    &models,
                    module.as_str(),
                    "正在核对要结束的实例身份…",
                    false,
                    2,
                );
                send_terminate(
                    &win,
                    &models,
                    module.as_str(),
                    serde_json::json!({ "stage": "probe" }),
                );
                return;
            }
            "kill-cancel" => {
                close_kill_dialog(&win, &models);
                // 通知装配根销毁令牌:机主没点头,这张身份票就不该还留在场上
                send_terminate(
                    &win,
                    &models,
                    win.get_current_module().as_str(),
                    serde_json::json!({ "stage": "cancel" }),
                );
                return;
            }
            "kill-graceful" | "kill-immediate" => {
                let mode = if name.as_str() == "kill-immediate" {
                    "immediate"
                } else {
                    "graceful"
                };
                let module = win.get_current_module().to_string();
                // 勾了「以后不再问」才写盘;写盘本身在装配根随执行一起做(回执要报告落没落)
                let remember = win.global::<HostedState>().get_kill_remember();
                close_kill_dialog(&win, &models);
                message_tone(
                    &win,
                    &models,
                    &module,
                    if mode == "immediate" {
                        "已确认：正在立即强杀（跳过宽限）…"
                    } else {
                        "已确认：正在优雅退出，不行再强杀…"
                    },
                    false,
                    2,
                );
                send_terminate(
                    &win,
                    &models,
                    &module,
                    serde_json::json!({ "stage": "confirm", "mode": mode, "remember": remember }),
                );
                return;
            }
            // 设置页「恢复询问」:清空名单(写盘走 `settings::set_terminate_no_ask` 同一个口)
            "terminate-reset" => {
                let root = models.state_root.clone();
                let cleared = crate::settings::set_terminate_no_ask(&root, None, false);
                match cleared {
                    Ok(()) => {
                        settings_message(&win, "已恢复：所有模块结束外部实例前都会再问一次", false);
                        fill_terminate_no_ask(&win, &models);
                    }
                    Err(e) => settings_message(&win, &format!("恢复询问没写进设置：{e}"), true),
                }
                return;
            }
            _ if win.get_confirm_kind() != 0 => return,

            // ── 纯 UI 动作:剪贴板(不经后端,无命令可谎报) ──
            // ── 自建轨道页(D57a):分段切换 / 查询投递 / 重采 ──
            // 三条都只发意图,不判定任何事:档位、字段表、拒语全在方言层与回执里。
            "native-section" => {
                let Ok(idx) = arg.as_str().parse::<usize>() else {
                    return;
                };
                models
                    .page(module.as_str())
                    .borrow_mut()
                    .native
                    .section_index = idx;
                // 换分段不重取数:从缓存的回执原文重投影(两次 RPC 之间机主不该看到新数)
                reproject_native(&win, &models, module.as_str());
                return;
            }
            "native-query" => {
                native_query(&win, &models, module.as_str(), arg.as_str());
                return;
            }
            // 无输入区那一族的显式重查:送的是**方法本身**,不带任何参数形状
            "native-refresh" => {
                let Some(desc) = host_view::native_page(module.as_str()) else {
                    return;
                };
                let args = if desc.input_label.is_empty() || desc.arg_key.is_empty() {
                    serde_json::json!({})
                } else {
                    // 有输入区时刷新沿用页面上已有的那份输入(不悄悄换目标);
                    // **参数键名取装配根的形状位**,泵不再硬编 `port`(那是 portkill 的形状,
                    // lan 的输入区键名是 `target` —— 硬编时刷新发过去就是缺参,屏上表现为
                    // "按了没反应"),见 `host_view::NativePageDesc::arg_key` 字段注。
                    let text = models
                        .page(module.as_str())
                        .borrow()
                        .native
                        .input_text
                        .to_string();
                    serde_json::json!({ desc.arg_key: text.trim() })
                };
                let page = models.page(module.as_str());
                page.borrow_mut().native.busy = true;
                let cmd = Command::Module {
                    module: module.as_str().to_string(),
                    method: desc.query_method.to_string(),
                    args,
                };
                if let Err(e) = models.tx.try_send(cmd) {
                    {
                        let mut p = page.borrow_mut();
                        p.native.busy = false;
                        p.native.banner = format!("重查投递失败：{e}").into();
                        p.native.banner_tone = 2;
                    }
                    bind_native(&win, &page.borrow());
                }
            }
            "copy" => {
                let text = arg.to_string();
                let module = win.get_current_module();
                match bg_win32::clipboard::set_text(&text) {
                    Ok(()) => message(&win, &models, module.as_str(), "已复制到剪贴板", false),
                    Err(e) => message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("复制失败：{e}"),
                        true,
                    ),
                }
                return;
            }

            // ── 外链:逐版 Release 页「↗」与辅助区「仓库」钮(§2.2 release_url/repo_url)。
            // 系统 API 只在 bg-win32::shell::open_url(UI 不碰);scheme 白名单 http(s)——
            // 本地路径喂 ShellExecute 是执行语义,与 bootstrap::Command::OpenDataDir 的
            // "绝不传文件路径"同源纪律(hanxi 未实现,百工新增:hanxi 无逐版链接,超越点 3)。
            "open-url" => {
                let url = arg.to_string();
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    tracing::warn!(%url, "open-url 拒绝:仅接受 http(s) 外链");
                    return;
                }
                if let Err(e) = bg_win32::shell::open_url(&url) {
                    let module = win.get_current_module();
                    message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("打开链接失败：{e}"),
                        true,
                    );
                }
                return;
            }

            // ── spec 声明的自定义动作(如 AirSnip「截图」、版本行「设为使用版本」)。
            // arg = ActionItem.id;ctx = **行上下文**(版本号),只在 spec 声明该动作
            // `scope = Version` 时进 args —— 判据单源 `ToolAction::scope`,pump 不猜版本。
            // 只放行本模块动作集合里声明过的 id(spec 单源,挡 UI 侧任意方言注入);
            // 回执走 Event::Reply channel="module:<id>",在下面分流上屏。
            "action" => {
                let id = arg.to_string();
                if win.get_current_module() != module {
                    // 静默 return = 机主看到的"点了没反应"(档案 #32 的可见状态缺口)。
                    message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("操作未执行：{id} 不属于当前页面"),
                        true,
                    );
                    return;
                }
                let page = models.page(module.as_str());
                let declared = {
                    let p = page.borrow();
                    p.action_scopes.iter().any(|(a, _)| *a == id)
                        || p.actions.iter().any(|a| a.id == id)
                        || p.row_actions.iter().any(|a| a.id == id)
                };
                if !declared {
                    tracing::warn!(%module, %id, "action 拒绝:id 不在 spec 动作表");
                    // 拒绝必须上屏,不许静默 return(那才是机主看到的"点了没反应、屏幕还停在
                    // 上一条绿色『刷新成功』")。**这条闸现在是第二道**:字段带那颗「创建」
                    // 钮这类假入口已经由能力位(`can_shortcut` 等,判据 = 下发 `actions[].slot`)
                    // 在渲染层挡掉 —— 未声明/未接线的动作既不上屏也不被执行,两道闸同一判据
                    // (`host_view::serviceable`),不各抄一份名单(档案 #2)。
                    message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("操作未执行：{module} 未声明动作 {id}"),
                        true,
                    );
                    return;
                }
                // 带不带 version,只看 spec 下发的作用面(同一份判据)。
                let version = (!ctx.is_empty()).then(|| ctx.to_string());
                let args = match &version {
                    // 全局动作不带 version 键(spec scope=module;ctx 空也一样不给空串)
                    Some(v) => serde_json::json!({ "version": v }),
                    None => serde_json::json!({}),
                };
                let cmd = Command::Module {
                    module: module.to_string(),
                    method: id.clone(),
                    args,
                };
                match models.tx.try_send(cmd) {
                    Ok(()) => {
                        // 发送成功才记待回执动作:`module:` 回执不带方法名,判据话术
                        // 只能由这条记录反查(消费在 apply_event 的 module: 分支)。
                        models.page(module.as_str()).borrow_mut().pending_action = Some(id);
                        // 点击当帧就把"已投递"落屏:回执条不许在"我到底点动了没"上留白
                        // (requirement 4 —— 任何动作都必须有可见反馈,后续回执再覆盖它)。
                        let phrase = models
                            .page(module.as_str())
                            .borrow()
                            .action_phrases
                            .iter()
                            .find(|(a, _)| *a == arg.as_str())
                            .map(|(_, ph)| ph.clone())
                            .unwrap_or_default();
                        if !phrase.is_empty() {
                            message(&win, &models, module.as_str(), &phrase, false);
                        }
                    }
                    Err(e) => message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("操作：命令提交失败，{e}"),
                        true,
                    ),
                }
                return;
            }

            // ── 路由:页面归属由 Rust 决定,UI 只报意图 ──
            "settings" => {
                clear_hover(&models, &win);
                win.set_selected_module("".into());
                win.set_page(Page::Settings);
                fill_terminate_no_ask(&win, &models);
                fill_self_page(&win, &models);
                fill_caps(&win, &models);
                return;
            }
            "close-settings" => {
                goto_module_or_home(&win, &models);
                return;
            }
            "home" => {
                // N1:任何页面一步回工作台;模块上下文保留,重进不丢高亮依据
                clear_hover(&models, &win);
                win.set_selected_module("".into());
                win.set_page(Page::Home);
                return;
            }
            "open" => {
                // N8:选中态改成"模块 id"而不是行下标(两层导航下行下标要跨组算,
                // 而 id 是目录单源 —— 组开合、排序变化都不会让高亮跑位)。
                let Some(name) = host_view::nav_name(&win, module.as_str()) else {
                    return;
                };
                clear_hover(&models, &win);
                win.set_selected_module(module.clone());
                win.set_current_module(module.clone());
                win.set_current_module_name(name);
                win.set_page(Page::Hosted);
                // N8 收尾(2026-12-05 与 C13 对齐):选中的模块所在组必须展开,否则高亮
                // 藏在折叠组里 = 屏上没有可见高亮(机主看到的"点了没反应"那一族)。
                // 判据在装配根(`group_key_of_module` 扫模型行,不查第二份目录账),UI 仍纯渲染;
                // 落盘走与手折同一条写口(幂等)。home/settings/close-settings 不碰这里
                // = 无选中时不自动展开任何组。
                if let Some(g) = host_view::group_key_of_module(&win, module.as_str()) {
                    if !crate::settings::nav_group_open(&models.state_root, &g) {
                        if let Err(e) =
                            crate::settings::set_nav_group_open(&models.state_root, &g, true)
                        {
                            tracing::warn!(%e, group = g, "所在组展开落盘失败(本次仍展开)");
                        }
                        host_view::nav_set_open(&win, &g, true);
                    }
                }
                // N4:记一次"用过"(MRU ≤6,落 app.json)。落盘失败**不影响进页** ——
                // 最近使用是便利,不是事实;把它做进路由的失败路径就是本末倒置。
                if let Err(e) = crate::settings::push_recent(&models.state_root, module.as_str()) {
                    tracing::warn!(%e, module = module.as_str(), "最近使用落盘失败(不影响本次进入)");
                }
                // 名单变了 → 分区立刻跟上(不等下一次进首页/重启):
                // 机主刚点过的模块该马上出现在「常用与最近」里,这是这个分区的唯一用途。
                host_view::paint_recents(&win, &catalog_entries, &models.state_root);
                // 自建轨道(D57a):这一家没有版本面,`HostedCommand::Overview` 对它不成立
                // (引擎的接管判据就是 spec 在场)。走自己的计划屏 + 查询投递。
                if open_native(&registry, &models, module.as_str()) {
                    bind_page(&win, &models.page(&module).borrow());
                    return;
                }
                // N2:回绑该页仓,不清空不重拉;在途操作恢复忙态,首进才拉 Overview
                let page = models.page(&module);
                bind_page(&win, &page.borrow());
                if models
                    .requests
                    .borrow()
                    .pending
                    .contains_key(module.as_str())
                {
                    show_pending(&win, &models, module.as_str());
                } else if !page.borrow().seen {
                    page.borrow_mut().seen = true;
                    submit_hosted(
                        &win,
                        &models,
                        module.as_str(),
                        HostedCommand::Overview,
                        None,
                    );
                }
                return;
            }

            // ── 设置页:乐观应用 + 异步落盘 ──
            "theme" => {
                let mode = crate::settings::parse_mode(arg.as_str());
                apply_theme(&win, mode);
                let settings = win.global::<SettingsState>();
                settings.set_busy(true);
                settings.set_message("".into());
                settings.set_message_failed(false);
                send_platform(&win, &models, Command::SetTheme { mode }, "主题");
                return;
            }
            "open-data-dir" => {
                let settings = win.global::<SettingsState>();
                settings.set_busy(true);
                settings.set_message("".into());
                settings.set_message_failed(false);
                send_platform(&win, &models, Command::OpenDataDir, "打开数据目录");
                return;
            }
            // 手动查更:一轮扫描(启动一轮 + 手动,无常驻 ticker)
            "check-updates" => {
                let settings = win.global::<SettingsState>();
                settings.set_busy(true);
                settings.set_message("正在检查更新…".into());
                settings.set_message_failed(false);
                send_platform(&win, &models, Command::CheckAllUpdates, "检查更新");
                return;
            }
            _ => {}
        }

        let call = match name.as_str() {
            "uninstall" => {
                if win.get_current_module() != module || arg.is_empty() {
                    return;
                }
                if show_pending(&win, &models, module.as_str()) {
                    return;
                }
                models.requests.borrow_mut().confirmation =
                    Some((module.to_string(), arg.to_string()));
                win.set_confirm_title(format!("卸载 {}", win.get_current_module_name()).into());
                win.set_confirm_body(
                    format!("确认卸载版本 {arg}？将删除该版本的安装文件。").into(),
                );
                win.set_confirm_kind(1);
                return;
            }
            // 其余生命周期动词走**类型化命令**面(单源见 `typed_hosted_call`)。
            other => typed_hosted_call(other, arg.as_str()),
        };
        if let Some(call) = call {
            if win.get_current_module() == module {
                submit_hosted(&win, &models, module.as_str(), call, None);
            }
            return;
        }
        match name.as_str() {
            "search" => send_platform(
                &win,
                &models,
                Command::Search {
                    query: arg.to_string(),
                    limit: 20,
                },
                "搜索",
            ),
            // 取消在跑的安装/下载(D33):登记表命中与否由命令面说真话,这里只投递。
            "cancel-install" => send_platform(
                &win,
                &models,
                Command::CancelInstall {
                    module: module.to_string(),
                },
                "取消",
            ),
            // N8 折叠:UI 只报"要点哪一组",开合态与落盘由泵定(记忆走 app.json 的
            // `nav_open_groups`,与主题/no_ask 同一个"读最新→改一位→整体写回"口)。
            "toggle-group" => {
                clear_hover(&models, &win);
                let key = arg.to_string();
                let on = !crate::settings::nav_group_open(&models.state_root, &key);
                if let Err(e) = crate::settings::set_nav_group_open(&models.state_root, &key, on) {
                    // 落盘失败**不回滚界面**:这次展开是真的,只是下次启动回默认。
                    // 报一条 warn 就够 —— 把"没记住"说成"点坏了"是另一种谎报。
                    tracing::warn!(%e, group = key, "折叠记忆落盘失败(本次仍生效)");
                }
                host_view::nav_set_open(&win, &key, on);
            }
            // N10 悬停浮层:text/x/y 由 UI 当帧自写(呈现事实不过命令通道),
            // 泵只管"到点才亮"与撤销 —— 计时句柄攥在 UiModels 里,任何一次
            // hover-off / 切页 / 点击都能掐掉它(否则迟到点亮挂在离开的行上)。
            "nav-hover-on" => {
                *models.hover_timer.borrow_mut() = Some(OnceTimer::after(450, {
                    // 握 weak 而不是 clone:AppWindow 不可克隆,且浮层不该在窗销毁后复活
                    let tip_weak = weak.clone();
                    move || {
                        if let Some(w) = tip_weak.upgrade() {
                            w.global::<NavTip>().set_show(true)
                        }
                    }
                }));
            }
            "nav-hover-off" => {
                *models.hover_timer.borrow_mut() = None;
                win.global::<NavTip>().set_show(false);
            }
            // C14:检查自身新版。先置"检查中…"再投递 —— 一次 GitHub 往返要几秒,
            // 不给在途档就是"点了没反应",机主会连点(与安装钮同一纪律)。
            "check-self-update" => {
                let s = win.global::<SettingsState>();
                s.set_self_checking(true);
                s.set_self_check_text("正在检查百工自身的新版…".into());
                s.set_self_check_failed(false);
                send_platform(&win, &models, Command::CheckSelfUpdate, "检查更新");
            }
            "migration-preflight" => {
                let s = win.global::<SettingsState>();
                s.set_busy(true);
                s.set_message("正在只读预检（只看不写：发现候选根 → 盘点 → 预检）…".into());
                s.set_message_failed(false);
                send_platform(
                    &win,
                    &models,
                    Command::MigrationPreflight,
                    "只读预检",
                );
            }
            // B12:开关落盘(arg 只接受 on/off,别的值一律拒,不猜)
            // 能力授权(D57a ⓪-b):送的是**键名**,切换方向由装配根按回读算
            // (组件不知道也不需要知道当前是开是关 ⇒ 不会出现"屏上是开、文件里是关"两张账)。
            "cap-toggle" => {
                match crate::settings::toggle_capability(&models.state_root, arg.as_str()) {
                    Ok(state) => {
                        fill_caps(&win, &models);
                        // 回执说"现在的档位",不说"我把它打开了":写进去还要回读才算事实
                        settings_message(
                            &win,
                            &format!("“{}” 现在的档位：{state}", arg.as_str()),
                            false,
                        );
                    }
                    Err(e) => settings_message(&win, &e, true),
                }
            }
            "notify-toggle" => {
                let on = match parse_switch_arg(arg.as_str()) {
                    Some(v) => v,
                    None => {
                        settings_message(
                            &win,
                            &format!("通知开关只接受 on/off,收到:{}", arg.as_str()),
                            true,
                        );
                        return;
                    }
                };
                send_platform(&win, &models, Command::SetNotifyTerminal { on }, "通知设置");
            }
            // A7:开机自启开关(与通知开关同一参数口径:只认 on/off)
            "autostart-toggle" => {
                let on = match parse_switch_arg(arg.as_str()) {
                    Some(v) => v,
                    None => {
                        settings_message(
                            &win,
                            &format!("自启开关只接受 on/off,收到:{}", arg.as_str()),
                            true,
                        );
                        return;
                    }
                };
                send_platform(&win, &models, Command::SetAutostart { on }, "开机自启");
            }
            other => tracing::warn!(other, "未识别的 UI 命令"),
        }
    });
}

/// UI 命令名 → 类型化托管命令的**折叠表**(单源)。
///
/// 这张表同时回答两个问题,所以只此一份:
/// 1. `wire_commands` 收到命令名时折成哪个 `HostedCommand`;
/// 2. 某个 spec 动作是否**已有类型化入口**(`has_typed_hosted_call`)——
///    有 = 版本行已按能力渲染原生钮(`uninstall` 带二段确认),动作通道就不再
///    为同一个动词重复出钮,免得一颗走确认框、一颗绕过确认框。
fn typed_hosted_call(name: &str, arg: &str) -> Option<HostedCommand> {
    match name {
        "install" => Some(HostedCommand::Install {
            version: (!arg.is_empty()).then(|| arg.to_string()),
        }),
        "uninstall" if !arg.is_empty() => Some(HostedCommand::Uninstall {
            version: arg.to_string(),
        }),
        // 包渠道专用(D35):删上游安装包缓存。**必须带版本号** —— 无版本号的"删缓存"
        // 语义不明(删全部?删当前?),一律不猜、不投(arg 空 → None → 不发命令)。
        "remove_cache" if !arg.is_empty() => Some(HostedCommand::RemoveCache {
            version: arg.to_string(),
        }),
        "start" => Some(HostedCommand::Start),
        "stop" => Some(HostedCommand::Stop),
        "activate" => Some(HostedCommand::Activate),
        "refresh" => Some(HostedCommand::Overview),
        _ => None,
    }
}

/// 动作的渲染槽位(下发键 `capabilities.actions[].slot` 的取值词汇表)。
/// **字面量单源在 `crate::host_view`**(那里按 `BAND_SLOTS`/`SLOT_TERMINATE` 与
/// `ToolAction::scope` 算出);这里只做**同物别名**,泵不抄第二份字符串 ——
/// 抄了就回到"字面量漂一个字 = 那颗钮静默消失"的老病(档案 #2)。
const SLOT_TOOLBAR: &str = crate::host_view::SLOT_TOOLBAR;
const SLOT_ROW: &str = crate::host_view::SLOT_ROW;
const SLOT_BAND_INSTALL: &str = crate::host_view::SLOT_BAND_INSTALL;
const SLOT_BAND_DATA: &str = crate::host_view::SLOT_BAND_DATA;
const SLOT_BAND_SHORTCUT: &str = crate::host_view::SLOT_BAND_SHORTCUT;
const SLOT_BAND_REPO: &str = crate::host_view::SLOT_BAND_REPO;

/// 该动作 id 是否已被类型化命令面承接(判据 = 上面那张折叠表,不是新名单)。
fn has_typed_hosted_call(id: &str) -> bool {
    // arg 给一个非空占位:uninstall 的折叠要求带版本,而这正是"已有行级原生入口"的语义。
    typed_hosted_call(id, "0").is_some()
}

fn send_platform(win: &AppWindow, models: &UiModels, cmd: Command, label: &'static str) {
    if let Err(e) = models.tx.try_send(cmd) {
        settings_message(win, &format!("{label}：提交失败，{e}"), true);
    }
}

/// 发一条「结束外部实例」的装配根命令(动作 id 单源 = `host_view::TERMINATE_ACTION`,
/// 走 `Command::Module` 的方言通道;阶段与模式在 args 里)。
/// 提交失败必须上屏:静默 return = 机主看到"点了没反应"(档案 #32)。
fn send_terminate(win: &AppWindow, models: &UiModels, module: &str, args: serde_json::Value) {
    let cmd = Command::Module {
        module: module.to_owned(),
        method: crate::host_view::TERMINATE_ACTION.to_string(),
        args,
    };
    if let Err(e) = models.tx.try_send(cmd) {
        message_tone(
            win,
            models,
            module,
            &format!("结束外部实例：命令提交失败，{e}"),
            true,
            1,
        );
    }
}

/// 确认框里最多列几行子孙(框高有限:子孙再多也不该把「取消」挤出屏幕)。
/// 上限不是口径:总数照样在回执里说全(`terminate_receipt` 念 survivors/ended 全清单)。
const KILL_LIST_ROWS: usize = 8;

/// 打开身份确认框:probe 载荷逐键搬进 `HostedState.kill-*`(键名 = `TargetInfo` 字段名,
/// 泵不加工数值/时刻 —— 装配都在 `host_view::terminate_probe` 做完,见那里的分工注释)。
fn open_kill_dialog(win: &AppWindow, payload: &serde_json::Value) {
    let h = win.global::<HostedState>();
    let text = |key: &str| -> slint::SharedString {
        payload
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .into()
    };
    let int = |key: &str| -> i32 { payload.get(key).and_then(|v| v.as_u64()).unwrap_or(0) as i32 };
    h.set_kill_pid(text("pid"));
    h.set_kill_name(text("name"));
    h.set_kill_image_path(text("image_path"));
    h.set_kill_started_at(text("started_at"));
    h.set_kill_running_for(text("running_for"));
    h.set_kill_parent_pid(text("parent_pid"));
    h.set_kill_siblings(int("siblings"));
    h.set_kill_sibling_pids(text("sibling_pids"));
    h.set_kill_top_windows(int("top_windows"));
    h.set_kill_presence_text(text("presence_text"));
    h.set_kill_identity_notes(text("identity_notes"));
    h.set_kill_grace_text(text("grace_text"));
    // 拒杀位刻意清零:能开框就说明不在名单上(名单命中走不到这里,见 apply_event)
    h.set_kill_denied("".into());
    let rows: Vec<ui_lib::KillProcRow> = payload
        .get("descendants")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .take(KILL_LIST_ROWS)
                .map(|d| ui_lib::KillProcRow {
                    pid: d.get("pid").and_then(|v| v.as_str()).unwrap_or("").into(),
                    name: d.get("name").and_then(|v| v.as_str()).unwrap_or("").into(),
                    depth: d.get("depth").and_then(|v| v.as_u64()).unwrap_or(1) as i32,
                })
                .collect()
        })
        .unwrap_or_default();
    h.set_kill_descendants(ModelRc::from(Rc::new(VecModel::from(rows))));
    // 勾选位每次开框回到默认(不记住上一次勾了什么:那是机主这一次的决定)
    h.set_kill_remember(false);
    win.set_confirm_title(
        format!("结束这个外部实例？{}", h.get_kill_name()).into(), // 结束这个外部实例？
    );
    win.set_confirm_body(
        // 框上的第一句话就指名道姓 + 说清不可逆(任务书 §2「指名道姓」、§3「不许半英文」)
        "百工将结束下面这一个进程。强杀不给它保存未存盘工作的机会。".into(), // 百工将结束下面这一个进程。…
    );
    win.set_confirm_kind(2);
}

/// 收模态框并**清空身份字段**:屏上不留陈旧身份,下次开框必须是新一次 probe 的结果。
fn close_kill_dialog(win: &AppWindow, models: &UiModels) {
    let h = win.global::<HostedState>();
    for set in [
        HostedState::set_kill_pid,
        HostedState::set_kill_name,
        HostedState::set_kill_image_path,
        HostedState::set_kill_started_at,
        HostedState::set_kill_running_for,
        HostedState::set_kill_parent_pid,
        HostedState::set_kill_sibling_pids,
        HostedState::set_kill_presence_text,
        HostedState::set_kill_identity_notes,
        HostedState::set_kill_grace_text,
        HostedState::set_kill_denied,
    ] {
        set(&h, "".into());
    }
    h.set_kill_siblings(0);
    h.set_kill_top_windows(0);
    h.set_kill_remember(false);
    h.set_kill_descendants(ModelRc::from(Rc::new(
        VecModel::<ui_lib::KillProcRow>::default(),
    )));
    if win.get_confirm_kind() == 2 {
        win.set_confirm_kind(0);
    }
    // 页仓不受影响(身份字段是弹层私有的,不进页仓 = 切页回绑不会把它复活)
    let _ = models;
}

/// 「结束外部实例」的阶段回执:probe → 决定弹框/直接执行/拒;terminate → 三色回执。
///
/// 分流判据不在这里写第二份:`host_view::terminate_gate` 是**唯一**决定"弹不弹框"的函数
/// (单测直接钉它,见 host_view 的 `gate_refuses_...`),这里只把它给的四种结局落到屏。
fn apply_terminate_reply(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    value: &serde_json::Value,
) {
    use crate::host_view::TerminateGate as G;
    match value.get("stage").and_then(|v| v.as_str()).unwrap_or("") {
        "probe" => {
            // 装配根没能给出身份载荷(探测本身报错 / 外部实例不在场):一句话,不弹框
            if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                close_kill_dialog(win, models);
                let text = value
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("探测身份失败");
                let tone = tone_of(value, true);
                message_tone(win, models, module, text, tone == 1, tone);
                return;
            }
            let no_ask = crate::settings::terminate_no_ask(&models.state_root, module);
            match crate::host_view::terminate_gate(value, no_ask) {
                // 命中永久拒杀名单:红字 + 拒因原文,**不给"强行继续"的机会**(§2)
                G::Refused(text) => {
                    close_kill_dialog(win, models);
                    message_tone(win, models, module, &text, true, 1);
                }
                // 不必杀 / 没法杀(已退出、看不清身份):中性一句话,同样不弹确认框
                G::NothingToDo(text) => {
                    close_kill_dialog(win, models);
                    message_tone(win, models, module, &text, false, 0);
                }
                // 已勾「以后不再问」:直接执行默认档(先礼后兵),回执仍要完整(§2 第三行)
                G::Direct => {
                    close_kill_dialog(win, models);
                    message_tone(
                        win,
                        models,
                        module,
                        // 不再问 ≠ 不报告:这一句先说清"按记忆直接动手"
                        "该模块已设为不再询问，正在直接结束外部实例（先优雅退出，不行再强杀）…",
                        false,
                        2,
                    );
                    send_terminate(
                        win,
                        models,
                        module,
                        serde_json::json!({ "stage": "confirm", "mode": "graceful", "remember": false }),
                    );
                }
                G::Ask => open_kill_dialog(win, value),
            }
        }
        "terminate" => {
            close_kill_dialog(win, models);
            let text = value
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("结束动作已执行");
            let tone = tone_of(value, true);
            message_tone(win, models, module, text, tone == 1, tone);
            // 结束了没结束都是"场上事实变了":立刻静默重拉总览
            // (`bootstrap::MUTATING_ACTIONS` 已登记这条动作;不重拉界面会继续挂着
            // 刚被结束掉的那个 pid —— 任务书 §4-4 的验收点)
            submit_hosted_quiet(win, models, module);
        }
        // 取消的回执:机主已经看到"没动它"这句话(收框时落的),这里不再覆写回执条
        "cancel" => {
            close_kill_dialog(win, models);
        }
        other => {
            tracing::warn!(other, "未知的结束外部实例阶段回执");
        }
    }
}

/// 回执自带的色档(缺键/异形时回落:失败红 / 成功绿)。
fn tone_of(value: &serde_json::Value, failed_default: bool) -> i32 {
    match value.get("tone").and_then(|v| v.as_i64()) {
        Some(t) if (0..=3).contains(&t) => t as i32,
        _ => {
            if failed_default {
                1
            } else {
                3
            }
        }
    }
}

/// 设置页「关于与更新」那一组的静态档(C14/B12):版本号、VERSION_INFO 注入档、通知开关。
/// 全从装配根读,Slint 侧零字面量;**每次进设置页重读一次**,因为开关是本页自己改的,
/// 从别处回来必须显示最新档位(不重读就会出现"钮面写着关闭通知、实际已经关了")。
fn fill_self_page(win: &AppWindow, models: &UiModels) {
    let v = crate::selfupdate::self_version_json();
    let s = win.global::<SettingsState>();
    s.set_self_version(v["version"].as_str().unwrap_or("").into());
    s.set_self_stamp(v["exe_stamp"].as_str().unwrap_or("").into());
    s.set_notify_terminal(crate::settings::notify_terminal(&models.state_root));
    // A7:自启档位一律**回读注册表**,不读内存里的"上次点了什么" ——
    // 机主可能用别的东西(安装器、注册表编辑器)改过它,屏上说的必须是盘上的事实。
    let name = crate::bootstrap::autostart_value_name();
    match bg_win32::registry::get_autostart(&name) {
        Ok(Some(target)) => {
            s.set_autostart_on(true);
            s.set_autostart_target(slint::SharedString::from(target.to_string_lossy().as_ref()));
        }
        Ok(None) => {
            s.set_autostart_on(false);
            s.set_autostart_target("".into());
        }
        // 读不到 = 不知道。档位清空并说明,不拿 false 冒充"没配自启"
        Err(e) => {
            s.set_autostart_on(false);
            s.set_autostart_target(format!("读取失败：{e}").into());
        }
    }
}

/// 设置页那一组的显示档:名单(module id)→ 模块显示名顿号串。
/// 名字取自导航条目(单源 = 目录),条目里没有(隐藏模块)就直显 id —— 不编显示名。
fn fill_terminate_no_ask(win: &AppWindow, models: &UiModels) {
    let ids = crate::settings::load(&models.state_root).terminate_no_ask;
    // 名字只从导航条目取(单源 = 目录);条目里没有(隐藏模块)直显 id,不编显示名。
    let names: Vec<String> = ids
        .iter()
        .map(|id| {
            host_view::nav_name(win, id)
                .map(|n| n.to_string())
                .unwrap_or_else(|| id.clone())
        })
        .collect();
    win.global::<SettingsState>()
        .set_terminate_no_ask(names.join("、").into());
}

/// 回设置页之前的落点:有模块上下文回托管页(回绑仓,不重拉),否则回首页。
fn goto_module_or_home(win: &AppWindow, models: &UiModels) {
    let module = win.get_current_module();
    let found = !module.as_str().is_empty() && host_view::nav_contains(win, module.as_str());
    if found {
        win.set_selected_module(module.clone());
        win.set_page(Page::Hosted);
        bind_page(win, &models.page(module.as_str()).borrow());
    } else {
        win.set_selected_module("".into());
        win.set_page(Page::Home);
    }
}

/// 能力授权区重画(D57a ⓪-b)。词表与档位全部现读现算自 `capswitch`,泵只搬运。
///
/// 为什么每次切换都整组重画:十一行里"总闸"与"某能力"是**互相解释**的
/// (杀伤档的档位串会说"总闸未开"),留一行旧值就是两张账同屏(档案 #2)。
fn fill_caps(win: &AppWindow, models: &UiModels) {
    let (rows, master) = crate::settings::capability_rows(&models.state_root);
    let g = win.global::<ui_lib::SettingsState>();
    let items: Vec<ui_lib::CapRow> = rows
        .into_iter()
        .map(|r| ui_lib::CapRow {
            key: r.key.unwrap_or("").into(),
            label: r.label.into(),
            state: r.state.into(),
            action: r.action.unwrap_or("").into(),
            on: r.on,
        })
        .collect();
    g.set_caps(ModelRc::from(Rc::new(VecModel::from(items))));
    g.set_master_gate(master.state.into());
    g.set_master_tone(master.tone);
}

fn action_name(call: &HostedCommand) -> &'static str {
    match call {
        HostedCommand::Overview => "刷新状态",
        HostedCommand::ListRemote => "拉取版本",
        HostedCommand::Install { .. } => "安装",
        HostedCommand::Uninstall { .. } => "卸载",
        HostedCommand::Start => "启动",
        HostedCommand::Stop => "停止",
        HostedCommand::Activate => "唤窗",
        // 包渠道专用(D35):删的是**上游安装包缓存**,不是卸载 —— 两件事绝不互相代做
        // (hanxi `nanazip/service.go:166,348`:卸载后缓存仍保留,反过来删缓存也不动注册)。
        HostedCommand::RemoveCache { .. } => "删除安装包缓存",
    }
}

/// 操作反馈写进对应模块页仓;仅当前页上屏(N2:后台完成不打扰,回来仍看得见)。
fn message(win: &AppWindow, models: &UiModels, module: &str, text: &str, failed: bool) {
    message_tone(win, models, module, text, failed, -1);
}

/// 带**色档**的回执(0 中性 1 危险 2 进行中 3 成功;-1 = 沿用 `failed` 两档映射)。
/// 为什么需要第三档:`host_view::terminate_receipt` 对 `AlreadyGone` 说的是
/// 「它本来就已经退了，百工什么都没做」—— 这句既不是"办成了"(绿)也不是"没办成"(红)。
/// 只有布尔位就会被压成绿色成功,那是谎报(任务书 §2「不许把 Ok 一律当成功」)。
fn message_tone(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    text: &str,
    failed: bool,
    tone: i32,
) {
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        p.operation_message = text.into();
        p.operation_failed = failed;
        p.operation_tone = tone;
        if failed {
            p.logs.push(ui_lib::LogLine {
                line: text.into(),
                level: 2,
                ts: "".into(),
            });
            while p.logs.row_count() > 500 {
                p.logs.remove(0);
            }
        }
    }
    if win.get_current_module().as_str() == module {
        bind_page(win, &page.borrow());
    }
}

/// 把回执里的存储观测键并进页仓(**只并在场键,缺键不动** = 不编数)。
///
/// 为什么泵要做这件事:引擎侧一次 `create_shortcut` 失败本身就是「快捷方式这一位」的
/// 事实(三档分类见 `crate::shortcut::Failure`),而总览重拉只读文件系统
/// (`.lnk` 不在场 = `absent`)—— 于是失败回执上屏后,字段条永远停在「未创建」,
/// StorageUi 写好的 `failed` 档(带 `shortcut_reason`)根本没被喂到。这里让引擎把
/// `shortcut_state/shortcut_reason` 随错误一起下发,泵按**键在场与否**并入,
/// 不新增判据、不猜状态(键缺席就什么都不改)。
fn apply_shortcut_keys(page: &mut HostedPage, value: &serde_json::Value) {
    if let Some(state) = value
        .get("shortcut_state")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        page.shortcut_state = state.into();
    }
    if let Some(reason) = value.get("shortcut_reason").and_then(|v| v.as_str()) {
        page.shortcut_reason = reason.into();
    }
    if let Some(target) = value.get("shortcut_target").and_then(|v| v.as_str()) {
        page.shortcut_target = target.into();
    }
}

fn settings_message(win: &AppWindow, text: &str, failed: bool) {
    let s = win.global::<SettingsState>();
    s.set_busy(false);
    s.set_message(text.into());
    s.set_message_failed(failed);
}

/// N10:撤销在途的悬停计时并把浮层收掉。切页、点组头、hover-off 都走这里 ——
/// 浮层留在一个已经离开的行上,就是"说的是别的模块"的假信息。
fn clear_hover(models: &UiModels, win: &AppWindow) {
    *models.hover_timer.borrow_mut() = None;
    win.global::<NavTip>().set_show(false);
}

/// 这条回执是不是"用户取消"档(D33⑤:取消不是失败,不标红行、不走红条)。
/// 前缀单源 = `bg_artifact::Error::CANCELLED_PREFIX`,装配根的话术是"前缀 + 安装 <版本>"。
fn is_cancelled_receipt(error: &str) -> bool {
    error.starts_with(bg_artifact::Error::CANCELLED_PREFIX)
}

/// 把 `selfupdate::check()` 的回执折成(屏上文案, 是否失败档)。纯函数,六档可离线穷举。
///
/// 失败档只有两档:`unreachable`(拿不到远端事实)与 `indeterminate`(拿到了但读不懂)。
/// `empty_release`/`update_no_asset` 是"查到了但这次没有可用件",属如实陈述,不许转红
/// (档案 #18 同族:把"没有"和"查不到"压成一种)。文案一律用引擎的 `label`,
/// 泵只补"最新 X"与原因括注,不另造档位词。
fn self_update_receipt(value: &serde_json::Value) -> (String, bool) {
    if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
        return (format!("检查失败：{error}"), true);
    }
    let status = value["status"].as_str().unwrap_or("indeterminate");
    let label = value["label"].as_str().unwrap_or("检查结果未知");
    let latest = value["latest"].as_str().unwrap_or("");
    let reason = value["reason"].as_str().unwrap_or("");
    let mut text = label.to_string();
    if status == "update_available" && !latest.is_empty() {
        text.push_str(&format!("：最新 {latest}"));
    }
    if !reason.is_empty() {
        text.push_str(&format!("（{reason}）"));
    }
    (text, matches!(status, "unreachable" | "indeterminate"))
}

/// 开关类命令的参数档(B12 通知 / A7 自启共用):只认 on/off,别的值一律拒
/// —— 不猜、不把脏值落盘。
fn parse_switch_arg(arg: &str) -> Option<bool> {
    match arg {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// 长任务终态补一条**系统通知**(B12)。页内回执那条道始终说话,这里只是加一张
/// "人不在窗口前也看得见"的嘴,所以它**绝不影响主链**:
/// - 托盘图标不在场 → 安静跳过。这不是失败:[`bg_win32::notify::tray_attached`] 的
///   `Ok(false)` 档就是为此准备的(托盘起失败时页内回执仍然说事实);
/// - 文案过不了闸(内嵌 NUL/超 255)或投递失败 → 只记 debug,不改回执、不弹窗。
///
/// 静默档:`sound=false` + 尊重 quiet time —— 装卸/扫描的回执常常一条接一条,
/// 每次叭一声就是轰炸。
/// 这一条终态该不该发气泡(B12 两道前置里的①,单独成可测判据):
/// ① 机主的开关(关了就安静)② 托盘图标在场(见 `balloon` 内注释)。
/// 两道都必须在**投递之前**判完:投出去再失败就只剩日志,机主分不清"没开"与"没送达"。
fn notify_allowed(state_root: &std::path::Path) -> bool {
    crate::settings::notify_terminal(state_root)
}

fn balloon(models: &UiModels, title: &str, body: &str, level: bg_win32::notify::Level) {
    // ① 开关
    if !notify_allowed(&models.state_root) {
        return;
    }
    let Ok(true) = bg_win32::notify::tray_attached() else {
        return;
    };
    let clipped: String = body.chars().take(200).collect();
    match bg_win32::notify::Notification::new(title, clipped, level) {
        Ok(mut req) => {
            req.sound = false;
            req.respect_quiet_time = true;
            match bg_win32::notify::show(&req) {
                Ok(()) => tracing::info!(title, "系统通知已投递外壳(外壳是否显示由系统决定)"),
                Err(e) => {
                    tracing::debug!(%e, "系统通知未发出(页内回执已说话,不影响主链)");
                }
            }
        }
        Err(e) => tracing::debug!(%e, "系统通知文案被闸拒"),
    }
}

/// 把在途请求的忙态写进页仓;仅当前页回绑可见(N2)。
fn show_pending(win: &AppWindow, models: &UiModels, module: &str) -> bool {
    let requests = models.requests.borrow();
    let Some(pending) = requests.pending.get(module) else {
        return false;
    };
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        p.busy = true;
        // quiet(动作后重拉)不改写回执条**任何一位**(文案/红绿/色档):那三件属于刚做完的
        // 动作,重拉只是把事实读新。旧写法只护住文案却把 operation_failed 清成 false,
        // 于是"仍在场"的红回执在紧接着的重拉那一拍被洗成绿色档口径(2026-12-04 实测)。
        if !pending.quiet {
            p.operation_failed = false;
            p.operation_tone = -1;
            p.operation_message = match &pending.completion {
                Some(done) => format!("{done}，正在刷新状态…").into(),
                None => format!("{}中…", action_name(&pending.call)).into(),
            };
        }
        match &pending.progress {
            Some((done, total, desc)) => {
                p.progress = if *total > 0 {
                    *done as f32 / *total as f32
                } else {
                    0.0
                };
                p.progress_desc = desc.clone().into();
            }
            None => {
                p.progress = 0.0;
                p.progress_desc = action_name(&pending.call).into();
            }
        }
    }
    drop(requests);
    // 忙态文案与在途下载的行级状态(state=2,封顶 99%)一起上屏
    paint_install_rows(win, models, module);
    true
}

fn submit_hosted(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    call: HostedCommand,
    completion: Option<String>,
) {
    submit_hosted_with(win, models, module, call, completion, false);
}

/// 动作后重拉总览用的入口:`quiet = true` = 成功后**不覆写回执条**。
/// 为什么必须有这一档:动作回执落屏后紧接着的总览重拉,旧写法把回执写成「刷新成功」,
/// 于是机主刚点完「创建快捷方式/设为使用版本」,屏幕最终停在一条与动作无关的绿色话术上
/// —— 需求"回执必须永远上屏"被这条重拉冲掉,所以修在泵这一层(不是让 UI 记住上一条)。
fn submit_hosted_quiet(win: &AppWindow, models: &UiModels, module: &str) {
    submit_hosted_with(
        win,
        models,
        module,
        HostedCommand::Overview,
        None,
        /* quiet */ true,
    );
}

fn submit_hosted_with(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    call: HostedCommand,
    completion: Option<String>,
    quiet: bool,
) {
    let mut requests = models.requests.borrow_mut();
    if requests.pending.contains_key(module) {
        drop(requests);
        show_pending(win, models, module);
        return;
    }
    requests.next_id = requests.next_id.checked_add(1).expect("请求编号溢出");
    let request_id = requests.next_id;
    let cmd = Command::Hosted {
        request_id,
        module: module.to_owned(),
        call: call.clone(),
    };
    if let Err(e) = models.tx.try_send(cmd) {
        drop(requests);
        models.page(module).borrow_mut().busy = false;
        let prefix = completion.as_deref().unwrap_or(action_name(&call));
        message(
            win,
            models,
            module,
            &format!("{prefix}：命令提交失败，{e}"),
            true,
        );
        return;
    }
    requests.pending.insert(
        module.to_owned(),
        PendingRequest {
            id: request_id,
            call,
            completion,
            progress: None,
            installing: None,
            quiet,
        },
    );
    drop(requests);
    show_pending(win, models, module);
}

/// 16ms 泵:flush 批 → 总线 → 订阅端取干写 UI(S5 的 UI 侧)。
pub fn pump_once(weak: &Weak<AppWindow>, router: &Router, sub: &mut Subscriber, models: &UiModels) {
    let Some(win) = weak.upgrade() else { return };
    let dropped = router.pump();
    while let Some(ev) = sub.try_recv() {
        apply_event(&win, ev, models);
    }
    if dropped > 0 {
        tracing::debug!(dropped, "backpressure 折叠(LogStream 计数注记在波0接线)");
    }
}

/// 目录侧的实例徽标(导航行 + 首页卡片)唯一写入体:总览落地与实例状态轮询共用,
/// 判据不留第二份。**等值不写**:`set_row_data` 会让 Slint 重建该条目 ——
/// 5s 一轮的等值写就是白重绘(缺陷 2 的"只在真变了才重绘"落在绘制侧的闸)。
/// `installed` = 已装版本串:只有总览能给(它数过账本);轮询不带账本事实,传 `None`
/// 就是不动这一位(拿"没有"当"空的"会把已装显示抹掉)。
fn set_badge_status(win: &AppWindow, module: &str, status: &str, installed: Option<&str>) {
    // 导航侧交给唯一写入体(两层结构下"找那一行"的账只在 host_view 一处算)。
    host_view::nav_paint(win, module, Some(status), None);
    let cards = win.get_cards();
    for i in 0..cards.row_count() {
        let Some(mut item) = cards.row_data(i).filter(|c| c.id == module) else {
            continue;
        };
        let want_installed: slint::SharedString = installed
            .map(str::to_string)
            .unwrap_or_else(|| item.installed.to_string())
            .into();
        if item.status != status || item.installed != want_installed {
            item.status = status.into();
            item.installed = want_installed;
            cards.set_row_data(i, item);
        }
        break;
    }
}

/// 实例状态轮询的事件 → **只改实例相关的位**(缺陷 2 的落点:外部退出被托管程序后,
/// 界面要在一个轮询周期内从「运行」变「已停止」)。
///
/// 为什么不是"发一条刷新命令重拉总览":总览 = 版本树 + 远端列表 + 体积统计
/// (见 `bootstrap::hosted_overview`),每 5s 拉一遍就是把 CPU 与磁盘 walk 白烧,
/// 而这里要改的只有四组位:徽标档 / PID / 运行时长 / 强杀钮 + 版本行的"在跑"圆点。
///
/// 三道相容性闸:
/// ① 该模块有在途请求 → 不画。动作自己的总览重拉是**更新**的事实,轮询读数可能更旧,
///    盖上去就是"用户正在操作时状态被抢"(hanxi 的对偶是 `RefreshExternal` 在
///    running/starting/stopping 直接返回,`supervisor/engine.go:330-332`);
///    观测侧还有一道同款闸(`observe_round` 让开 `Core::hosted_inflight`)。
/// ② 强杀确认框的数据一个字都不碰:`kill-*` 是弹层私有的 `HostedState` 字段
///    (见 `open_kill_dialog`/`close_kill_dialog`),本函数与 `bind_page` 都不写它们;
///    外部实例中途没了也只影响钮的可见位,已探出来的身份仍留在框上,确认时由
///    `Core::kill_tokens` 的 pid+路径+启动时刻复核说了算(谎报不了)。
/// ③ 屏上已经是这个档 → 直接返回,一次 Slint 写都不发。
fn apply_instance_status(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    value: &serde_json::Value,
) {
    let Some(status) = value.get("status").and_then(|v| v.as_str()) else {
        // 异形载荷:没资格改屏(不猜档、不顺手重拉)
        tracing::warn!(%module, "实例状态事件缺 status,忽略");
        return;
    };
    let pid = value.get("pid").and_then(|v| v.as_u64());
    if models.requests.borrow().pending.contains_key(module) {
        return;
    }
    let page = models.page(module);
    let pid_text: slint::SharedString = match pid {
        Some(p) => format!("PID {p}").into(),
        None => "".into(),
    };
    {
        let p = page.borrow();
        if p.status.as_str() == status && p.pid_text == pid_text {
            return;
        }
    }
    let visible = win.get_current_module();
    {
        let mut p = page.borrow_mut();
        p.status = status.into();
        p.status_tone = status_tone(status);
        p.pid_text = pid_text.clone();
        p.uptime_text = polled_uptime_text(status, pid);
        // 强杀钮 = 声明位 ∧ 运行时闸,判据与总览同一条(见 `HostedPage::terminate_slot`)
        p.terminate = if status == "external" && pid.is_some() {
            p.terminate_slot.clone()
        } else {
            "".into()
        };
        // 版本行的"在跑"圆点:`is_running = is_current && 有实例在场`,
        // 与后端 `host_view::release_row` 同式(在场判据也同一份:`instance_present`)
        let running = crate::bootstrap::instance_present(status);
        let versions = p.versions.clone();
        for i in 0..versions.row_count() {
            let Some(mut row) = versions.row_data(i) else {
                continue;
            };
            let want = row.is_current && running;
            if row.is_running != want {
                row.is_running = want;
                versions.set_row_data(i, row);
            }
        }
    }
    set_badge_status(win, module, status, None);
    if visible == module {
        bind_page(win, &page.borrow());
    }
}

/// 红点与卡片"最新版"落位(导航行 + 首页卡片同一判据,不分两套)。
/// `to` 为空 = 灭灯(已追平/未装/远端故障都不该亮)。
/// N9 尾:重算一个模块的运行期图标并把**两处**显示面刷齐(侧栏行 + 首页卡片)。
///
/// 为什么两处一起:同一个模块的图标在侧栏与首页各画一次,历史上分叉过
/// (查找规则写两遍,档案 #39)。数据面同源之后,刷新面也必须一次刷两处,
/// 否则"装完看首页还是盒子、侧栏已经是真图标"又是一次两张脸。
fn refresh_runtime_icon(win: &AppWindow, models: &UiModels, module: &str) {
    crate::runtimeicons::refresh_with(&models.versions_root, &models.registry, module);
    let image = crate::runtimeicons::cache().image_for(module);
    host_view::nav_paint_runtime(win, module, image.clone());
    paint_card_runtime(win, module, image);
}

/// 首页卡片行的运行期图标格(只改这两格,状态/红点/说明一律不碰)。
fn paint_card_runtime(win: &AppWindow, module: &str, image: Option<slint::Image>) {
    let has = image.is_some();
    let cards = win.get_cards();
    for i in 0..cards.row_count() {
        if let Some(mut item) = cards.row_data(i).filter(|c| c.id == module) {
            if item.has_runtime_icon == has {
                return; // 值面相同就不重设(每次 set_row_data 都会让该行重绘)
            }
            item.has_runtime_icon = has;
            item.runtime_icon = image.unwrap_or_default();
            cards.set_row_data(i, item);
            return;
        }
    }
}

fn set_update_flag(win: &AppWindow, module: &str, to: &str, pre: bool) {
    host_view::nav_paint(win, module, None, Some(!to.is_empty()));
    let cards = win.get_cards();
    for i in 0..cards.row_count() {
        if let Some(mut item) = cards.row_data(i).filter(|c| c.id == module) {
            item.latest = to.into();
            item.pre = pre;
            cards.set_row_data(i, item);
            break;
        }
    }
}

fn apply_event(win: &AppWindow, ev: Event, models: &UiModels) {
    match ev {
        Event::HostedReply {
            request_id,
            module,
            call,
            reply,
        } => {
            let pending = {
                let mut requests = models.requests.borrow_mut();
                if !requests
                    .pending
                    .get(&module)
                    .is_some_and(|p| p.id == request_id && p.call == call)
                {
                    return;
                }
                requests
                    .pending
                    .remove(&module)
                    .expect("matching pending request")
            };
            if let Some(error) = reply.0.get("error") {
                // **取消不是失败**(D33⑤、档案 #32「不许把三种结局压成两种颜色」):
                // 用户按了停止之后把版本行标红 = 谎称"这台装坏了"。话术档位单源在
                // `bootstrap::hosted_install`(`Error::Cancelled` → "已取消安装 …")。
                let cancelled = error.as_str().is_some_and(is_cancelled_receipt);
                {
                    let page_ref = models.page(&module);
                    let mut page = page_ref.borrow_mut();
                    page.busy = false;
                    // 安装失败:该版本行标红(§2.2 state=3;红行驻留到重试成功或追平,
                    // hanxi 失败只有 toast(ManagedVersionPanel),行级红点为百工新增 §1-6)
                    if !cancelled {
                        if let HostedCommand::Install { version: Some(v) } = &call {
                            page.failed_version = Some(v.clone());
                        }
                    }
                }
                let error = error.as_str().unwrap_or("操作失败");
                if pending.quiet {
                    // 动作已经落了回执;这次失败的是**其后的状态重拉**,要说清是哪一段失败,
                    // 不许把动作那句冲掉。
                    let last = models.page(&module).borrow().operation_message.to_string();
                    let text = if last.is_empty() {
                        format!("状态刷新失败：{error}")
                    } else {
                        format!("{last}；状态刷新失败：{error}")
                    };
                    message(win, models, &module, &text, true);
                    paint_install_rows(win, models, &module);
                    return;
                }
                let prefix = pending.completion.as_deref().unwrap_or(action_name(&call));
                // 中性档给取消(true = 红条口径,只留给真故障;与上面不标红同一条判据 D33⑤)
                message(
                    win,
                    models,
                    &module,
                    &format!("{prefix}：{error}"),
                    !cancelled,
                );
                paint_install_rows(win, models, &module);
                // B12:装卸是长任务,终态失败也要在人不在窗口前时看得见。**取消不是故障**,
                // 单独走信息档(否则用户按了停止还被弹一条红色错误 = 又一份假账)。
                // 2026-12-06 批 A:删缓存同样是长任务(收包 + 部署可能几分钟),它也在名单里 ——
                // 少加一条就是"通知永远不出",人不在窗口前时那笔操作的终态无人知晓。
                if matches!(
                    call,
                    HostedCommand::Install { .. }
                        | HostedCommand::Uninstall { .. }
                        | HostedCommand::RemoveCache { .. }
                ) {
                    balloon(
                        models,
                        if cancelled {
                            bg_artifact::Error::CANCELLED_PREFIX
                        } else {
                            "操作失败"
                        },
                        &format!("{module} {prefix}：{error}"),
                        if cancelled {
                            bg_win32::notify::Level::Info
                        } else {
                            bg_win32::notify::Level::Error
                        },
                    );
                }
                return;
            }
            if call == HostedCommand::Overview {
                models.page(&module).borrow_mut().busy = false;
                if let Err(error) = apply_overview(win, models, &module, &reply.0) {
                    message(win, models, &module, error, true);
                    return;
                }
                // 动作后的静默重拉:数据已经落屏(分通道错误由 §2.1 那两个 NoteBar 自己说),
                // 回执条保留动作那句,不写「刷新成功」。
                if pending.quiet {
                    return;
                }
                let done = pending.completion.as_deref().unwrap_or("刷新成功");
                // 分通道错误(§2.1):本地/远端各自报,互不遮蔽、互不拖累
                let local = reply
                    .0
                    .get("installed_error")
                    .and_then(|v| v.as_str())
                    .map(|e| format!("；本地账本读取失败：{e}"));
                let remote = reply
                    .0
                    .get("remote_error")
                    .and_then(|v| v.as_str())
                    .map(|e| format!("；远端版本获取失败：{e}"));
                let notes = format!(
                    "{}{}",
                    local.unwrap_or_default(),
                    remote.unwrap_or_default()
                );
                if notes.is_empty() {
                    message(win, models, &module, done, false);
                } else {
                    message(win, models, &module, &format!("{done}{notes}"), true);
                }
            } else {
                // 安装成功 = 该模块红行清账(旧失败不许挂在新事实上)
                if matches!(call, HostedCommand::Install { .. }) {
                    models.page(&module).borrow_mut().failed_version = None;
                }
                // N9 尾:装/卸改了磁盘上的可执行体,**运行期图标档必须跟着重算**。
                // 后面那发静默重拉只改状态字段,不碰图标格 —— 不在这里刷,侧栏就会
                // 一直挂着卸载前的厂商图标(或反过来,装好了还画通用盒)。
                if matches!(
                    call,
                    HostedCommand::Install { .. } | HostedCommand::Uninstall { .. }
                ) {
                    refresh_runtime_icon(win, models, module.as_str());
                }
                // B12:装卸成功的这一刻就是终态事实(后面的静默重拉只是读新状态,
                // 不重复出通知)。删缓存同批进场(2026-12-06 批 A),理由同上。
                if matches!(
                    call,
                    HostedCommand::Install { .. }
                        | HostedCommand::Uninstall { .. }
                        | HostedCommand::RemoveCache { .. }
                ) {
                    balloon(
                        models,
                        "操作完成",
                        &format!("{module}：{}成功", action_name(&call)),
                        bg_win32::notify::Level::Info,
                    );
                }
                // 动作结果不能写版本模型；明确发新请求获取动作后的事实(后台照发,N2)。
                submit_hosted(
                    win,
                    models,
                    &module,
                    HostedCommand::Overview,
                    Some(format!("{}成功", action_name(&call))),
                );
            }
        }
        // ── 平台回执:按 channel 分流,绝不落进托管版本模型 ──
        Event::Reply { channel, json } => match channel.as_str() {
            "search" => fill_search_hits(win, models, &json),
            "theme" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                    // 乐观更新已生效:落盘失败只报,不回滚(hanxi 同口径)
                    settings_message(win, &format!("主题已应用，但保存失败：{error}"), true);
                } else {
                    settings_message(win, "主题已保存，重启后仍然有效", false);
                }
            }
            "data-dir" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                match value.get("error").and_then(|v| v.as_str()) {
                    Some(error) => {
                        settings_message(win, &format!("打开数据目录失败：{error}"), true)
                    }
                    None => settings_message(
                        win,
                        &format!(
                            "已在资源管理器打开：{}",
                            value.get("opened").and_then(|v| v.as_str()).unwrap_or("")
                        ),
                        false,
                    ),
                }
            }
            // C15 只读预检的回执：屏上一行话 + 明细；全量清单已在装配根落
            // `state/migration-preflight.json`，这里只把"去哪儿看全的"说出来。
            // 失败一律红字如实报（预检本身只读，失败不会留下半套副作用，但也不能说成通过）。
            "migration-preflight" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                let s = win.global::<SettingsState>();
                s.set_busy(false);
                match value.get("error").and_then(|v| v.as_str()) {
                    Some(error) => {
                        s.set_preflight_headline("".into());
                        settings_message(win, &format!("只读预检没跑成：{error}"), true);
                    }
                    None => {
                        let headline = value
                            .get("headline")
                            .and_then(|v| v.as_str())
                            .unwrap_or("预检跑完了，但报告没给出一行话");
                        s.set_preflight_headline(headline.into());
                        settings_message(
                            win,
                            &format!(
                                "只读预检完成：{}（全量清单已落 {}）",
                                headline,
                                value.get("saved").and_then(|v| v.as_str()).unwrap_or("")
                            ),
                            false,
                        );
                    }
                }
            }
            // 取消命令的回执(D33)。channel 带模块名(与 `module:<id>` 同一手法),因为
            // 回执本身不带模块,而这句话必须落在**那一页**的反馈条上 —— 用户可能已经切页,
            // 拿当前页当目标就是把 A 模块的取消说成 B 模块的。
            ch if ch.strip_prefix("cancel:").is_some() => {
                let module = ch["cancel:".len()..].to_string();
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                match value.get("error").and_then(|v| v.as_str()) {
                    // 没在跑的安装:如实报,不伪装成"已取消"
                    Some(error) => message(win, models, &module, error, true),
                    None => message(
                        win,
                        models,
                        &module,
                        "已请求取消：等当前这一段收手，已下载的部分会被清干净",
                        false,
                    ),
                }
            }
            // A7:自启设置回执。档位与指向都用**引擎回读**的值写屏,不拿请求参数冒充结果。
            "autostart" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                let s = win.global::<SettingsState>();
                match value.get("error").and_then(|v| v.as_str()) {
                    Some(error) => settings_message(win, error, true),
                    None => {
                        let on = value["enabled"].as_bool().unwrap_or(false);
                        let target = value["target"].as_str().unwrap_or("");
                        s.set_autostart_on(on);
                        s.set_autostart_target(target.into());
                        settings_message(
                            win,
                            &if on {
                                format!("开机自启已开启：{target}")
                            } else {
                                "开机自启已关闭".to_string()
                            },
                            false,
                        );
                    }
                }
            }
            // C14:自身新版检查的回执。话术单源是 `selfupdate::Status::label`,
            // 泵只拼接不另造档位;判"能不能说已是最新"必须看 determinate 档,
            // 不许把"不可达/判不了"写成"已是最新"(档案 #18 本体)。
            "selfupdate" => {
                let s = win.global::<SettingsState>();
                s.set_self_checking(false);
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                let (text, failed) = self_update_receipt(&value);
                s.set_self_check_text(text.into());
                s.set_self_check_failed(failed);
            }
            // B12:通知开关落盘结果。UI **不乐观改档** —— 只在成功后写,
            // 失败时屏上仍是真的那一档(把没落盘的偏好显示成已生效就是假账)。
            "notify" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                match value.get("error").and_then(|v| v.as_str()) {
                    Some(error) => settings_message(win, error, true),
                    None => {
                        let on = value["notify_terminal"].as_bool().unwrap_or(false);
                        win.global::<SettingsState>().set_notify_terminal(on);
                        settings_message(
                            win,
                            &format!("长任务完成时{}发系统通知", if on { "会" } else { "不再" }),
                            false,
                        );
                    }
                }
            }
            // 雷达收口:只报"判定几台/几台有新版/几台失败",不推断有无(hanxi 同口径)
            "radar" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                    settings_message(win, &format!("检查更新失败：{error}"), true);
                    return;
                }
                let checked = value["checked"].as_u64().unwrap_or(0);
                let hits = value["hits"].as_array().cloned().unwrap_or_default();
                let errors = value["errors"].as_array().map_or(0, |v| v.len());
                // 扫描结果是红点的唯一权威:命中的亮,没命中的灭(旧账不得残留)
                // ——判定失败的模块保持原状(hanxi scheduler.go:229 "失败≠无更新")
                let failed: Vec<&str> = value["errors"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter_map(|e| e.get("module").and_then(|v| v.as_str()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let ids = host_view::nav_ids(win);
                for id in ids {
                    if failed.iter().any(|f| *f == id) {
                        continue; // 失败模块不清账,下次成功扫描再定
                    }
                    let hit = hits
                        .iter()
                        .find(|h| h["module"].as_str() == Some(id.as_str()));
                    set_update_flag(
                        win,
                        &id,
                        hit.and_then(|h| h["to"].as_str()).unwrap_or(""),
                        hit.and_then(|h| h["pre"].as_bool()).unwrap_or(false),
                    );
                }
                let mut text = format!("本轮判定 {checked} 个模块，{} 个有可用更新", hits.len());
                if errors > 0 {
                    let detail = value["errors"]
                        .as_array()
                        .map(|list| {
                            list.iter()
                                .filter_map(|e| e.get("error").and_then(|v| v.as_str()))
                                .collect::<Vec<_>>()
                                .join("；")
                        })
                        .unwrap_or_default();
                    text.push_str(&format!("；{errors} 个判定失败(保持原状态):{detail}"));
                }
                settings_message(win, &text, errors > 0);
                // 扫描是后台长任务(启动 20s 后自动跑一轮 + 手动检查),人常常不在窗口前
                // ——B12 的原始场景就是这条。
                balloon(
                    models,
                    "检查更新",
                    &text,
                    if errors > 0 {
                        bg_win32::notify::Level::Warning
                    } else {
                        bg_win32::notify::Level::Info
                    },
                );
            }
            // 方言动作回执(spec action 钮的通道,PagePolish 契约):结果落该模块页
            // 的操作反馈行,不再黑洞;方言自报的 {"ok":false,"reason":…} 边界回执
            // 按失败如实上屏,不粉饰成成功(§0 不许假回执)。
            chan if chan.starts_with("module:") => {
                let module = &chan["module:".len()..];
                // 先摘记录:这条回执无论成败都终结那次动作,留着会让下一条回执错挂话术
                let acted = models.page(module).borrow_mut().pending_action.take();
                let parsed = serde_json::from_str::<serde_json::Value>(&json);
                // **读不出来的回执不许当成功**:旧写法 unwrap_or(Null) 后一路落到
                // 「操作已完成」的绿色档 = 把"不知道发什么了"说成"做完了"。
                let value = match parsed {
                    Ok(v) => v,
                    Err(e) => {
                        let head: String = json.chars().take(80).collect();
                        message(
                            win,
                            models,
                            module,
                            &format!("回执无法解析：{e}（原文 {head}…）"),
                            true,
                        );
                        return;
                    }
                };
                // ── 「结束外部实例」的阶段回执走自己的分流(任务书 §2 返回口径)──
                // 通用动作回执那条路只有"成功/失败 + 判据话术"两档,而强杀的回执要按
                // `stage` + `survivors/failures` 分三色说,且 probe 那一步的产物是
                // **确认框**而不是一句话 —— 混在通用分支里必然把 Ok 当成功。
                if matches!(
                    value.get("stage").and_then(|v| v.as_str()),
                    Some("probe") | Some("terminate") | Some("cancel")
                ) {
                    apply_terminate_reply(win, models, module, &value);
                    return;
                }
                // 自建轨道(D57a):这一页的回执是**结果表**(计划屏/报告/查询快照),
                // 不是"某动作成/未成"的一句话 —— 落到通用分支就会把一张表折成"操作已完成"。
                {
                    let page = models.page(module);
                    let native = page.borrow().native.is_native;
                    drop(page);
                    if native {
                        stash_native_reply(models, module, &value);
                        reproject_native(win, models, module);
                        return;
                    }
                }
                // **改过事实的回执落屏后立即重拉总览**(红/绿两档同一个判据出口):
                // 不重拉的后果是界面停在动作前的旧值(快捷方式仍"未创建"、体积仍是上一个
                // 版本的数、刚被冷启动的实例还写着"已停止")。两条判据**共用一个出口**,
                // 不分叉成两份名单(档案 #2/#27):
                // - 静态名单 `crate::bootstrap::MUTATING_ACTIONS`:路由表与"要不要重拉"
                //   共用的那一份(它该进 spec 声明面,五个落点写在那个字段的 TODO 里);
                // - 动态位 `state_changed`:回执自己说"这一次真的改了场上事实"。
                //   消息窗命令钮(截图/贴图/设置)走这一条 —— 只有**冷启动了实例**才需要重拉
                //   (见 `bootstrap::win_command_flow`),纯投递不改状态,所以三颗钮没有进名单,
                //   名单也没有为它们长出第三份。
                // 为什么 `error` 档不参与:那条是"引擎根本没做成"(未安装/参数不合法/落位读不出),
                // 场上事实没动;而 `ok:false` 的"已投递但无法确认"可能伴随一次成功的冷启动,必须读新。
                // **hanxi 未实现,百工新增**:hanxi 的 create_shortcut 由前端
                // `adapter.shortcut.create()` 之后自己 reload(`managedCommon.ts`),这里收成一条判据。
                let reprobe = value
                    .get("state_changed")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                    || acted
                        .as_deref()
                        .is_some_and(|a| crate::bootstrap::MUTATING_ACTIONS.contains(&a));
                if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                    // 失败回执若同时带存储观测键(引擎侧的动作失败本身就是那一位的事实,
                    // 见 bootstrap::hosted_action 的 create_shortcut 分支),就地并入页仓 ——
                    // 否则字段条继续显示「未创建」,机主看到的仍是"没发生任何事"。
                    apply_shortcut_keys(&mut models.page(module).borrow_mut(), &value);
                    message(win, models, module, &format!("操作失败：{error}"), true);
                } else if value.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                    apply_shortcut_keys(&mut models.page(module).borrow_mut(), &value);
                    let reason = value
                        .get("reason")
                        .and_then(|v| v.as_str())
                        .unwrap_or("模块未接受该操作");
                    message(win, models, module, reason, true);
                    // 红色档也可能是"做了一半"的回执(命令钮:实例已冷启动、但复探没等到窗)
                    // → 判据与绿色档同一个出口,不把界面留在动作前的旧状态上。
                    if reprobe {
                        submit_hosted_quiet(win, models, module);
                    }
                } else {
                    // **如实回执**:优先用回执自带的 `message`(引擎侧动作专属话术,如
                    // 「已请求打开安装目录（无法确认窗口出现）」、「已将 x 设为使用版本」),
                    // 因为 `ProofClass::phrase` 是按判据档给的**通用**话术,对"打开目录"
                    // 只会说「已投递(无法确认送达)」—— 投递是给消息类动作的词,目录揭示动作
                    // 没有"投递"这回事(TASKS-STORAGE §2 C「话术必须写『已请求打开
                    // （无法确认窗口出现）』」)。message 缺省(方言旧回执)仍回落判据档,
                    // 两档都不含"成功"二字:判据未回读之前百工没有资格宣布成功。
                    let direct = value
                        .get("message")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty());
                    let phrase = direct.map(str::to_string).or_else(|| {
                        acted.as_deref().and_then(|act| {
                            models
                                .page(module)
                                .borrow()
                                .action_phrases
                                .iter()
                                .find(|(a, _)| *a == act)
                                .map(|(_, ph)| ph.clone())
                        })
                    });
                    match phrase.as_deref() {
                        Some(ph) => message(win, models, module, ph, false),
                        None => message(win, models, module, "操作已完成", false),
                    }
                    if reprobe {
                        // quiet:重拉只为把事实读新,不抢回执条(见 submit_hosted_quiet 注)。
                        submit_hosted_quiet(win, models, module);
                    }
                }
            }
            other => tracing::debug!(other, "平台回执暂无页面消费"),
        },
        Event::LogLine {
            module,
            level,
            line,
        } => {
            // N2:后台日志进该模块页仓(模型是同一个 Rc,当前页实时可见,
            // 非当前页回来仍看得见);不再"非当前页即丢"。
            let page = models.page(&module);
            let p = page.borrow_mut();
            p.logs.push(ui_lib::LogLine {
                line: format!("[{module}] {line}").into(),
                level: level as i32,
                ts: "".into(),
            });
            while p.logs.row_count() > 500 {
                p.logs.remove(0);
            }
        }
        Event::Progress {
            request_id,
            module,
            done,
            total,
            desc,
            ..
        } => {
            let mut requests = models.requests.borrow_mut();
            let Some(pending) = requests.pending.get_mut(&module) else {
                return;
            };
            if pending.id != request_id || !matches!(pending.call, HostedCommand::Install { .. }) {
                return;
            }
            pending.progress = Some((done, total, desc));
            drop(requests);
            // N2:进度写页仓,当前页才回绑可见
            show_pending(win, models, &module);
        }
        // D45:引擎定出了要装哪一版 —— 记进页仓去标行(「装最新」档提交时手里没版本号)。
        // 只认当前请求号,迟到的旧事件不得给新请求标行。
        Event::InstallTarget {
            request_id,
            module,
            version,
        } => {
            let mut requests = models.requests.borrow_mut();
            let Some(pending) = requests.pending.get_mut(&module) else {
                return;
            };
            if pending.id != request_id || !matches!(pending.call, HostedCommand::Install { .. }) {
                return;
            }
            if pending.installing.as_deref() != Some(version.as_str()) {
                pending.installing = Some(version);
            }
            drop(requests);
            show_pending(win, models, &module);
        }
        Event::Notice { level, text } => {
            tracing::info!(level, %text, "notice");
        }
        Event::UpdateFound {
            module, to, pre, ..
        } => {
            // 雷达命中:点导航红点 + 卡片"有可用更新 → x.y.z"(hanxi 同口径,无版本不编造)
            set_update_flag(win, module.as_str(), to.as_str(), pre);
            tracing::info!(%module, %to, pre, "radar hit");
        }
        // 常驻轮询的实例档 → 只改实例相关的位,不重拉总览(三道闸与理由见
        // [`apply_instance_status`];广播判据在 [`status_events`])
        Event::Instance { module, state } => {
            tracing::debug!(%module, %state, "instance state");
            apply_instance_status(win, models, &module, &state);
        }
        Event::Module { .. } => {}
        // 退出命令的执行面(唯一能让主循环收手的地方:UI 线程)。
        // 收手之后 main 走 shutdown::orchestrate —— 那条才是"杀干净"的部分,
        // 这里只负责把循环停下来,不在泵里杀进程(泵跑在事件循环里,杀完没人收尾)。
        Event::Quit { force } => {
            tracing::info!(force, "收到退出事件 —— 收事件循环,退出编排接管");
            let _ = slint::quit_event_loop();
        }
    }
}

/// 搜索命中回填面板模型(原地换行,保持 ListView 稳定)。
fn fill_search_hits(win: &AppWindow, models: &UiModels, json: &str) {
    let Ok(serde_json::Value::Array(rows)) = serde_json::from_str::<serde_json::Value>(json) else {
        return;
    };
    let hits: Vec<SearchHit> = rows
        .iter()
        .map(|r| SearchHit {
            id: r.get("id").and_then(|v| v.as_str()).unwrap_or("").into(),
            name: r.get("name").and_then(|v| v.as_str()).unwrap_or("").into(),
            desc: r.get("desc").and_then(|v| v.as_str()).unwrap_or("").into(),
            kind: r.get("kind").and_then(|v| v.as_str()).unwrap_or("").into(),
        })
        .collect();
    let count = hits.len();
    models.hits.clear();
    models.hits.extend(hits);
    if count > 0 {
        win.set_palette_open(true);
    }
}

/// 总览写进"该模块"的页仓(N2):当前页回绑可见,后台页只存仓。
/// §2.1 全部字段在此落到 §2.2 的 UI 面:文本格式化一律走 `bg_artifact::releaseinfo`
/// (§2.3 锁定,禁自写格式规则);缺数据 → 对应 `—`/空串,由 T-A 按"空不渲染"处理。
fn apply_overview(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    value: &serde_json::Value,
) -> Result<(), &'static str> {
    let rows = value
        .get("releases")
        .and_then(|v| v.as_array())
        .ok_or("总览缺少版本列表")?;
    let installed = value
        .get("installed")
        .and_then(|v| v.as_array())
        .ok_or("总览缺少安装状态")?;
    let status = value
        .get("status")
        .and_then(|v| v.as_str())
        .ok_or("总览缺少实例状态")?;
    let text = |key: &str| -> slint::SharedString {
        value.get(key).and_then(|v| v.as_str()).unwrap_or("").into()
    };
    let versions: Vec<ui_lib::VersionRow> = rows
        .iter()
        .filter(|r| {
            r.get("installed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || r.get("has_asset")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
        })
        .map(|r| {
            let version: slint::SharedString = r
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into();
            let installed = r
                .get("installed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            // tag 原值:远端行有(fetch 保留 `tag_name`),本地账本行/官网行为 null →
            // 回落直显 version。hanxi 口径本就是"版本号直显原 tag"
            // (ManagedVersionPanel.vue:268-270),缺原值时不造 "v" 前缀假账。
            let tag: slint::SharedString = r
                .get("tag")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(version.as_str())
                .into();
            // 多架构以顿号成串(T-A 契约注:state.slint:31「Arch::label 顿号串」)
            let arch_text = match r.get("archs").and_then(|v| v.as_array()) {
                Some(list) if !list.is_empty() => list
                    .iter()
                    .filter_map(|a| a.as_str())
                    .collect::<Vec<_>>()
                    .join("、")
                    .into(),
                _ => bg_artifact::releaseinfo::NONE_TEXT.into(),
            };
            ui_lib::VersionRow {
                state: 0,
                state_text: "".into(),
                progress: -1,
                version,
                tag,
                installed,
                is_current: r
                    .get("is_current")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                is_running: r
                    .get("is_running")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                is_pre: r.get("is_pre").and_then(|v| v.as_bool()).unwrap_or(false),
                size_text: bg_artifact::releaseinfo::human_size(
                    r.get("size_bytes").and_then(|v| v.as_u64()),
                )
                .into(),
                date_text: bg_artifact::releaseinfo::human_date(
                    r.get("published").and_then(|v| v.as_str()),
                )
                .into(),
                arch_text,
                form_text: r
                    .get("form")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(bg_artifact::releaseinfo::NONE_TEXT)
                    .into(),
                digest_text: bg_artifact::releaseinfo::digest_label(digest_grade_of(
                    r.get("digest_kind").and_then(|v| v.as_str()),
                ))
                .into(),
                note: r.get("note").and_then(|v| v.as_str()).unwrap_or("").into(),
                release_url: r
                    .get("release_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .into(),
            }
        })
        .collect();
    let version = installed.first().and_then(|v| v.as_str()).unwrap_or("");
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        // 红行清账判据:失败版本已在账本里(重试成功/旁路导入)= 事实追平,灭红。
        if p.failed_version
            .as_deref()
            .is_some_and(|f| installed.iter().any(|v| v.as_str() == Some(f)))
        {
            p.failed_version = None;
        }
        p.versions.clear();
        p.versions.extend(versions);
        p.installed = version.into();
        p.status = status.into();
        p.status_tone = status_tone(status);
        p.pid_text = match pid_of(value) {
            Some(pid) => format!("PID {pid}").into(),
            None => "".into(),
        };
        // 运行时长:后端数优先(§2.1 `uptime_secs`,装配根 = GetProcessTimes 起先、
        // Guard 自记时刻兜底);回包**缺该键或为 null**(异形回包)时,仅在"实例在场"的
        // 状态按 pid 现取启动时刻 —— 择路与 null 口径都在 `host_view::uptime_secs`,
        // 拿不到仍是空,不补 0。
        // absent/stopped/failed/unconfirmed 没有"这个实例跑了多久"的事实 → 空串,
        // 由 T-A 按"空不渲染"隐藏(pump 不猜状态话术)。
        let secs = match value.get("uptime_secs").and_then(|v| v.as_u64()) {
            Some(secs) => Some(secs),
            None if matches!(status, "running" | "external" | "starting" | "quitting") => {
                crate::host_view::uptime_secs(pid_of(value), None).as_u64()
            }
            None => None,
        };
        p.uptime_text = secs
            .map(|s| crate::host_view::human_uptime(s).into())
            .unwrap_or_default();
        p.installed_error = text("installed_error");
        p.remote_error = text("remote_error");
        p.config_dir = text("config_dir");
        p.repo_url = text("repo_url");
        // 显示分段与 repo_url 同键组:后端没地址 → null → 空串,UI 整组不渲染
        p.repo_host = text("repo_host");
        p.repo_slug = text("repo_slug");
        p.has_main_window = value
            .get("has_main_window")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        // ── 包渠道四键(缺键回落**解包形态**的默认档,不回落 false:
        //    false 会让既有模块的启停钮凭空消失 = 把新形态的缺席判据洒到旧形态身上)──
        p.manages_process = value
            .get("manages_process")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        p.package_channel = value
            .get("package_channel")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.package_phrase = text("package_phrase");
        p.install_wired = value
            .get("install_wired")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        p.has_stdout_log = value
            .get("has_stdout_log")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        // ── 存储可观测性 11 位(TASKS-STORAGE §2 B;键名逐字照 `host_view::storage`,
        //    字段名逐字照 state.slint 的 HostedState)──
        // 后端 null → 这里的默认值(空串 / -1.0 / false),**不许填猜测值**;
        // `install_bytes`/`data_bytes`/`data_files` 后端有下发但 UI 无消费点,
        // 刻意不喂(加了就是泵白写的僵尸字段,StorageUi 的表里也没有)。
        p.install_dir = text("install_dir");
        p.install_files = value
            .get("install_files")
            .and_then(|v| v.as_f64())
            .map(|v| v as f32)
            .unwrap_or(-1.0);
        p.install_partial = value
            .get("install_partial")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.install_size_text = text("install_size_text");
        p.data_partial = value
            .get("data_partial")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.data_size_text = text("data_size_text");
        // shortcut_state 的回落档 = HostedState 的出厂值 "absent"。
        // 2026-12-04 起后端可能整组发 null(模块没有 create_shortcut 能力位 = 这一位不适用,
        // 见 host_view::StorageObs::shortcut):此时组本身按 `can_shortcut` 不渲染,回落值
        // 不会被读到;刻意保留回落是为了"旧载荷缺键"不至于把状态位翻成一档新话术。
        p.shortcut_state = value
            .get("shortcut_state")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("absent")
            .into();
        p.shortcut_reason = text("shortcut_reason");
        p.shortcut_target = text("shortcut_target");
        p.data_dir_shared = value
            .get("data_dir_shared")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.data_dir_note = text("data_dir_note");
        // §2.1 `actions[]` 判据键:id/label 上钮面(ActionItem 形状,UI 侧唯一消费面),
        // phrase 进回执账(异形/缺 phrase 的旧载荷不编造,回执回落原口径)。
        // **分流只看下发键 `slot`**(2026-12-04 改;判据单源见 host_view::action_slot):
        //  - `band_*` → 不进任何模型列表,改记四个能力布尔位,字段带那几组按位条件实例化;
        //  - `row` → 版本行内钮(回调带该行版本号);已被类型化命令面接管的动词
        //    (如 uninstall 走行内原生「卸载」+ 二段确认)不重复出钮;
        //  - `toolbar` → 工具条钮(全局,不带版本)。
        // 动作能不能进列表的**第一道闸在后端**:`capabilities.actions[]` 只下发
        // `ToolAction::served == Wired` 的条目(未接线的 import_local 从不进模型),
        // 所以工具条与版本行天然共用同一判据,UI 侧零 id 名单(档案 #27)。
        // 缺 slot 键(旧载荷/异形)按 scope 回落 toolbar/row,与引擎侧"没声明就不服务"同向。
        let mut action_phrases: Vec<(String, String)> = Vec::new();
        let rows: Vec<(ui_lib::ActionItem, String)> = value
            .get("actions")
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|a| {
                        let id = a.get("id").and_then(|v| v.as_str())?;
                        let label = a.get("label").and_then(|v| v.as_str())?;
                        // 槽位优先读 `slot`;缺键/异形(旧载荷)按 scope 回落 toolbar/row ——
                        // 与引擎侧"没声明就不服务"同向:回落只可能让钮回到工具条,不会
                        // 把它塞进字段带(那里的位由下面的 can_* 判,回落时全 false)。
                        let slot = a
                            .get("slot")
                            .and_then(|v| v.as_str())
                            .filter(|s| {
                                matches!(
                                    *s,
                                    SLOT_TOOLBAR
                                        | SLOT_ROW
                                        | SLOT_BAND_INSTALL
                                        | SLOT_BAND_DATA
                                        | SLOT_BAND_SHORTCUT
                                        | SLOT_BAND_REPO
                                ) || *s == crate::host_view::SLOT_TERMINATE
                            })
                            .map(str::to_string)
                            .unwrap_or_else(|| {
                                if a.get("scope").and_then(|v| v.as_str()) == Some("version") {
                                    SLOT_ROW.to_string()
                                } else {
                                    SLOT_TOOLBAR.to_string()
                                }
                            });
                        if let Some(ph) = a.get("phrase").and_then(|v| v.as_str()) {
                            action_phrases.push((id.to_string(), ph.to_string()));
                        }
                        Some((
                            ui_lib::ActionItem {
                                id: id.into(),
                                label: label.into(),
                            },
                            slot,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        // 字段带四位的**能力位**来自同一个 slot 键(判据单源 = host_view::BAND_SLOTS):
        // 槽位命中就把那条动作的 id 记给 UI(钮的回调用它送命令),没命中就是空串 = 整件不渲染。
        // 后端没发 = 未声明 / 能力位 Unwired(如 airsnip 的 import_local 与已撤下的
        // create_shortcut)—— UI 因此一个动作 id 都不认识,旧 `BandActions.claimed()` 退休。
        let band_id = |slot: &str| -> slint::SharedString {
            rows.iter()
                .find(|(_, s)| s == slot)
                .map(|(a, _)| a.id.clone())
                .unwrap_or_default()
        };
        p.band_install = band_id(SLOT_BAND_INSTALL);
        p.band_data = band_id(SLOT_BAND_DATA);
        p.band_shortcut = band_id(SLOT_BAND_SHORTCUT);
        p.band_repo = band_id(SLOT_BAND_REPO);
        // ── 「结束外部实例」能力位 = 槽位命中 **且** 这一页真的看见外部实例在场 ──
        // 运行时条件为什么在泵算而不在界面拼:UI 手里只有 `status` 字符串与格式化过的
        // `pid_text`(带「PID 」前缀),自己判"external + 有 pid"就是第二份判据(档案 #2),
        // 而且还得去解析字符串。装配根下发的是裸 `pid`(见 `pid_of`),这里一次算清。
        // 不满足 = 空串 = 那颗钮整件不实例化(hosted-console 的 `if root.terminate != ""`)。
        p.terminate_slot = band_id(crate::host_view::SLOT_TERMINATE);
        p.terminate = if status == "external" && pid_of(value).is_some() {
            p.terminate_slot.clone()
        } else {
            "".into()
        };
        let toolbar: Vec<ui_lib::ActionItem> = rows
            .iter()
            .filter(|(_, slot)| slot == SLOT_TOOLBAR)
            .map(|(a, _)| a.clone())
            .collect();
        let row_actions: Vec<ui_lib::ActionItem> = rows
            .iter()
            .filter(|(a, slot)| slot == SLOT_ROW && !has_typed_hosted_call(a.id.as_str()))
            .map(|(a, _)| a.clone())
            .collect();
        p.actions.clear();
        p.actions.extend(toolbar);
        p.row_actions.clear();
        p.row_actions.extend(row_actions);
        // 动作 id → 作用面的账本(供 "action" 分支判"该不该带 version";判据仍是 spec 下发的
        // scope,这里只是把它存下来,不再抄第二份名单)。
        p.action_scopes = value
            .get("actions")
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|a| {
                        let id = a.get("id").and_then(|v| v.as_str())?;
                        let scope = a.get("scope").and_then(|v| v.as_str())?;
                        Some((id.to_string(), scope.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        p.action_phrases = action_phrases;
    }
    // 目录侧状态(导航行/卡片)与可见页无关,按模块更新。写入体与实例状态轮询
    // 共用同一份(判据不分叉;等值不重绘,见 [`set_badge_status`])。
    set_badge_status(win, module, status, Some(version));
    // 屏上此刻显示的就是这一档 → 记进轮询去重账(为什么由落屏点记,见 [`status_events`])
    models.record_status(module, status, pid_of(value));
    // 红点随总览重算:有新版亮、追平灭(装完红点残留 = hanxi #149 的根因之一)
    match value.get("update") {
        Some(u) if u.is_object() => {
            let to = u.get("to").and_then(|v| v.as_str()).unwrap_or("");
            let pre = u.get("pre").and_then(|v| v.as_bool()).unwrap_or(false);
            set_update_flag(win, module, to, pre);
        }
        _ => set_update_flag(win, module, "", false),
    }
    // 行级 state(下载中/失败)在重建后统一上色,顺带回绑当前页
    paint_install_rows(win, models, module);
    Ok(())
}

/// §2.1 `pid`(数字)→ 数值;缺键/null/异形一律 None(不画 "PID 0" 假号)。
fn pid_of(value: &serde_json::Value) -> Option<u64> {
    value.get("pid").and_then(|v| v.as_u64())
}

/// `digest_kind` 线上键(§2.1 `official|weak|none`)→ releaseinfo 档位;缺键/异形
/// 按 None 档呈现"无摘要"(§0:没数据不许假装有)。
fn digest_grade_of(kind: Option<&str>) -> bg_artifact::releaseinfo::DigestGrade {
    use bg_artifact::releaseinfo::DigestGrade;
    match kind {
        Some("official") => DigestGrade::Official,
        Some("weak") => DigestGrade::Weak,
        _ => DigestGrade::None,
    }
}

/// 状态徽标档位(§2.2 status_tone:0 中性/1 绿/2 蓝/3 红/4 琥珀)。
/// 版本行四档圆点(hanxi `ManagedVersionDot.vue:28-33`)归 T-A 行渲染;
/// **实例徽标分档 hanxi 未实现,百工新增**——external/unconfirmed 给琥珀
/// (进程在场但处置权不在百工,禁绿色误导),starting/quitting 蓝=过渡态,
/// failed 红,其余(stopped/absent)中性。
fn status_tone(status: &str) -> i32 {
    match status {
        "running" => 1,
        "starting" | "quitting" => 2,
        "failed" => 3,
        "external" | "unconfirmed" => 4,
        _ => 0,
    }
}

// (uptime 文案已搬至 `host_view::human_uptime`:强杀确认框要用同一份词形,一处一份。)

/// 版本行 state 2/3 上色 + 当前页回绑(幂等;数据模型是同一个 Rc,行内改即所见)。
/// 下载中:state=2,进度封顶 99%(照 hanxi `managedProgress.ts:24-29` 锁定规则);
/// 失败:state=3,红行驻留到该版本重试成功或追平(§1-6 百工新增,hanxi 失败只进 toast)。
fn paint_install_rows(win: &AppWindow, models: &UiModels, module: &str) {
    let (installing, pct) = {
        let requests = models.requests.borrow();
        match requests.pending.get(module) {
            Some(p) => match &p.call {
                // D45:引擎回灌的版本号优先;没回灌(带版本入口或引擎还没定版)才用请求里的。
                HostedCommand::Install { version } => (
                    p.installing.clone().or_else(|| version.clone()),
                    p.progress.as_ref().map_or(0, |(done, total, _)| {
                        if *total > 0 {
                            (99.0f32).min(*done as f32 * 100.0 / *total as f32) as i32
                        } else {
                            0
                        }
                    }),
                ),
                _ => (None, 0),
            },
            None => (None, 0),
        }
    };
    let page = models.page(module);
    {
        let p = page.borrow();
        for i in 0..p.versions.row_count() {
            let Some(mut row) = p.versions.row_data(i) else {
                continue;
            };
            let downloading = installing.as_deref() == Some(row.version.as_str());
            let failed = !downloading
                && !row.installed
                && p.failed_version.as_deref() == Some(row.version.as_str());
            let (state, text) = if downloading {
                (2, "下载中")
            } else if failed {
                (3, "失败")
            } else if row.installed {
                (1, "已安装")
            } else {
                (0, "可安装")
            };
            let progress = if downloading { pct } else { -1 };
            if row.state != state || row.progress != progress || row.state_text.as_str() != text {
                row.state = state;
                row.state_text = text.into();
                row.progress = progress;
                p.versions.set_row_data(i, row);
            }
        }
    }
    if win.get_current_module().as_str() == module {
        bind_page(win, &page.borrow());
    }
}

/// 调试冒烟与实际点击共用命令入口，等订阅和事件循环就绪后才投递。
#[cfg(debug_assertions)]
pub fn smoke_open(win: &AppWindow, _core: &Core, module: &str) {
    let weak = win.as_weak();
    let module: slint::SharedString = module.into();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(win) = weak.upgrade() {
            win.invoke_command("open".into(), module, "".into(), "".into());
        }
    });
}
/// 调试冒烟:**一串**按时刻投递的 UI 命令(`BG_SMOKE_COMMAND="a|@1500 b:c"`)。
/// 每一项 = `[@毫秒] 名字[:arg]`,不带 `@` 的按序号错开 50ms。为什么要多条而不是一条:
/// "下载中途点取消"这类**时序**行为必须按顺序投好几条才能取证(open → install →
/// cancel-install → 抓图),单条钩子只能验静态档位。全部仍走 `invoke_command` 产品入口。
#[cfg(debug_assertions)]
pub fn smoke_commands(win: &AppWindow, spec: &str) {
    let weak = win.as_weak();
    for (i, item) in spec.split('|').enumerate() {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let (delay_ms, rest) = match item.strip_prefix('@') {
            Some(tail) => match tail.split_once(char::is_whitespace) {
                Some((ms, cmd)) => (ms.parse::<u64>().unwrap_or(0), cmd.trim().to_string()),
                None => (0, String::new()),
            },
            None => ((i as u64) * 50, item.to_string()),
        };
        if rest.is_empty() {
            tracing::warn!(item, "BG_SMOKE_COMMAND 里有一项 @毫秒 后面没跟命令,已跳过");
            continue;
        }
        let (name, arg) = match rest.split_once(':') {
            Some((n, a)) => (n.to_string(), a.to_string()),
            None => (rest.clone(), String::new()),
        };
        tracing::info!(delay_ms, name, arg, "冒烟:已排入一条 UI 命令");
        let module = if name == "open" {
            arg.clone()
        } else {
            String::new()
        };
        let weak = weak.clone(); // 每一项各自攥一份 weak(循环里不能移同一个)
        slint::Timer::single_shot(Duration::from_millis(delay_ms), move || {
            if let Some(win) = weak.upgrade() {
                win.invoke_command(
                    name.clone().into(),
                    if module.is_empty() {
                        win.get_current_module()
                    } else {
                        module.clone().into()
                    },
                    arg.clone().into(),
                    "".into(),
                );
            }
        });
    }
}

/// 调试冒烟:把**真光标**移到主窗客户区某点(`BG_SMOKE_HOVER="x,y@延时"`),
/// 让 Slint 走它自己的 hover 沿 —— 悬停浮层(N10)只有这条真路径能拍到,
/// 从泵侧硬置 `NavTip.show` 验的是泵,不是"悬停会亮"这件事本身。
/// 移过去之前先记下原位置,`BG_SMOKE_HOVER_KEEP_MS`(默认 4000)后还回去:
/// 取证不许把机主的鼠标停在别人按钮上。
#[cfg(all(debug_assertions, windows))]
pub fn smoke_hover(cx: i32, cy: i32, delay_ms: u64, keep_ms: u64) {
    slint::Timer::single_shot(Duration::from_millis(delay_ms), move || {
        let mine = bg_win32::window::windows_for_pid(std::process::id());
        let Some(hwnd) = mine
            .iter()
            .find(|w| w.title.contains(bg_kernel::PRODUCT.name_cn))
            .or_else(|| mine.first())
            .map(|w| w.hwnd)
        else {
            tracing::warn!("BG_SMOKE_HOVER:本进程没有窗,不动光标");
            return;
        };
        let (left, top, _w, _h) = match bg_win32::window::window_rect(hwnd) {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(%e, "BG_SMOKE_HOVER:取窗矩形失败");
                return;
            }
        };
        // **先把本窗提到前台**再移光标:光标落在哪扇窗上,悬停沿就在哪扇窗上触发。
        // 不置前时,如果机主别的应用正盖在这个点上(实测:浏览器全屏盖住侧栏),
        // 悬停沿根本不会触发,而取证的人会把"量具没对准"读成"产品没出气泡"
        // —— 2026-12-06 就这么差点误判 N10(踩坑档案 #40 同一族)。
        let raised = bg_win32::window::set_foreground_force(hwnd);
        tracing::info!(hwnd, raised, "冒烟:悬停前先把本窗置前(量具对准)");
        let back = bg_win32::window::cursor_pos().ok();
        // 客户区点 → 屏幕点:窗矩形左上角就是窗口原点(无边框客户区差由调用方给坐标时自行算)
        if let Err(e) = bg_win32::window::set_cursor_pos(left + cx, top + cy) {
            tracing::warn!(%e, "BG_SMOKE_HOVER:移光标失败");
            return;
        }
        tracing::info!(
            cx,
            cy,
            screen = left + cx,
            "冒烟:光标已移到客户区点(悬停沿应触发)"
        );
        slint::Timer::single_shot(Duration::from_millis(keep_ms), move || {
            if let Some((x, y)) = back {
                let _ = bg_win32::window::set_cursor_pos(x, y);
                tracing::info!("冒烟:光标已还回原位");
            }
        });
    });
}

/// 调试冒烟:抓屏档(`BG_SMOKE_SHOT_MODE=screen`)。
/// 为什么必须有一档抓**屏幕合成面**而不是 PrintWindow:悬停浮层是独立原生窗
/// (`PopupWindow`),不在主窗的设备上下文里,PrintWindow 只画主窗 —— 拍不到浮层。
/// 抓的是主窗矩形(浮层总在窗内),所以它同时是"主窗 + 浮层"的合成证据。
#[cfg(all(debug_assertions, windows))]
fn capture_screen_png(path: &str, hwnd: isize) {
    let (left, top, right, bottom) = match bg_win32::window::window_rect(hwnd) {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(%e, "冒烟截图:取窗矩形失败");
            return;
        }
    };
    let (w, h) = (right - left, bottom - top);
    match bg_win32::window::capture_rect_rgba(left, top, w, h) {
        Ok((_w, _h, bgra)) => {
            let mut rgba = bgra;
            for px in rgba.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
            let file = match std::fs::File::create(path) {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!(%e, path, "冒烟截图建文件失败");
                    return;
                }
            };
            let mut buf = std::io::BufWriter::new(file);
            let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let coded = enc
                .write_header()
                .and_then(|mut writer| writer.write_image_data(&rgba));
            match coded {
                Ok(()) => {
                    let _ = std::io::Write::flush(&mut buf);
                    tracing::info!(path, w, h, "冒烟截图(屏幕合成面)已落盘");
                }
                Err(e) => tracing::warn!(%e, path, "冒烟截图编码失败"),
            }
        }
        Err(e) => tracing::warn!(%e, "冒烟截图抓屏失败"),
    }
}

#[cfg(all(debug_assertions, windows))]
/// 一扇窗 → PNG（BGRA→RGBA 逐像素换序，与 [`smoke_shot`] 主路同一口径）。
/// 返回 `Some((宽, 高))`；建文件/编码失败都出声并回 `None`。
fn dump_window_png(path: &str, hwnd: isize) -> Option<(u32, u32)> {
    let (w, h, mut rgba) = match bg_win32::window::print_window_rgba(hwnd) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(%e, path, "抓窗失败(窗口没建好?)");
            return None;
        }
    };
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let Ok(file) = std::fs::File::create(path) else {
        tracing::warn!(path, "建文件失败(路径不可写?)");
        return None;
    };
    let mut buf = std::io::BufWriter::new(file);
    let mut enc = png::Encoder::new(&mut buf, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    match enc
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&rgba))
    {
        Ok(()) => {
            let _ = std::io::Write::flush(&mut buf);
            Some((w, h))
        }
        Err(e) => {
            tracing::warn!(%e, path, "PNG 编码失败");
            None
        }
    }
}

/// 调试冒烟旁路:**必须与调用点(`main.rs` 的 `BG_SMOKE_SHOT` 分支)和两个编码器
/// (`capture_screen_png`/`dump_window_png`)用同一道 cfg**。
/// 2026-12-06 收工量体积时发现 release 构建早就编不过(`E0425` 两处):这道 cfg 是 `e215651`
/// 加在两个编码器上的,调用点也加了,唯独 `smoke_shot` 本体没加 ⇒ release 下函数体引用不到
/// 已消失的编码器。**连带后果**:`gate(size)` 读的是上一次成功构建留下的旧 exe,
/// 所以今晚报过的 12.13 MiB 不是当前代码的体积(量具失效不报错,比量错更坏)。
#[cfg(all(debug_assertions, windows))]
pub fn smoke_shot(path: String, delay_ms: u64) {
    slint::Timer::single_shot(Duration::from_millis(delay_ms), move || {
        // 句柄**到点才取**:Slint 的窗口是第一轮事件循环才真建出来的,`show()` 之后
        // 立刻枚举会拿不到(实测)。只取自己 pid 的窗 —— 按标题找会在"调试旁路 + 机主
        // 日用实例并存"时抓到别人的窗,那张图就是假证据。
        let mine = bg_win32::window::windows_for_pid(std::process::id());
        let Some(hwnd) = mine
            .iter()
            .find(|w| w.title.contains(bg_kernel::PRODUCT.name_cn))
            .or_else(|| mine.first())
            .map(|w| w.hwnd)
        else {
            tracing::warn!(path, "BG_SMOKE_SHOT:本进程没有可抓的窗");
            return;
        };
        if std::env::var("BG_SMOKE_SHOT_MODE").as_deref() == Ok("screen") {
            capture_screen_png(&path, hwnd);
            return;
        }
        // 主路:只抓主窗那一张(与 all 档共用同一个编码器,免得两份像素口径漂)
        if dump_window_png(&path, hwnd).is_some() {
            tracing::info!(path = path.as_str(), "冒烟截图已落盘");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 六档自检结果 → 屏上档位。钉的是"查不到 ≠ 没有新版 ≠ 已是最新"。
    #[test]
    fn self_update_receipt_tiers_are_not_flattened() {
        let mk = |status: &str, extra: serde_json::Value| {
            let mut v = serde_json::json!({"status": status, "label": format!("L:{status}")});
            if let Some(o) = extra.as_object() {
                for (k, val) in o {
                    v[k] = val.clone();
                }
            }
            v
        };
        // 失败档只有两档
        for s in ["unreachable", "indeterminate"] {
            let (text, failed) = self_update_receipt(&mk(s, serde_json::json!({})));
            assert!(failed, "{s} 必须是失败档");
            assert_eq!(text, format!("L:{s}"));
        }
        // "查到了但没可用件"/"空列表"不许转红
        for s in ["up_to_date", "empty_release", "update_no_asset"] {
            let (_, failed) = self_update_receipt(&mk(s, serde_json::json!({})));
            assert!(!failed, "{s} 不是故障档");
        }
        // 有新版:带上版本号;原因括注只在非空时出现
        let (text, failed) = self_update_receipt(&mk(
            "update_available",
            serde_json::json!({"latest": "0.2.0", "reason": "预发布不计"}),
        ));
        assert!(!failed);
        assert_eq!(text, "L:update_available：最新 0.2.0（预发布不计）");
        // 命令面直接报错(没有 status 字段)也必须是失败档
        let (text, failed) = self_update_receipt(&serde_json::json!({"error": "网络断了"}));
        assert!(failed);
        assert_eq!(text, "检查失败：网络断了");
        // 字段缺失不许 panic,也不许当成"已是最新"
        let (text, failed) = self_update_receipt(&serde_json::Value::Null);
        assert!(failed, "读不出档 = 判不了,必须转失败");
        assert_eq!(text, "检查结果未知");
    }

    /// 通知开关只认 on/off:脏值一律拒,不落到"猜一个档"。
    /// B12 前置①:开关关掉后,任何终态都不该再走投递路径。
    /// 只测 `set_notify_terminal` 落盘是不够的 —— 落盘对了但 `notify_allowed` 没读它,
    /// 机主按了「关闭通知」还是会被打扰(那颗钮就成了装饰品)。
    #[test]
    fn notify_switch_gates_the_balloon_path() {
        let root = std::env::temp_dir().join(format!("bg_balloon_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert!(notify_allowed(&root), "出厂该是开");
        crate::settings::set_notify_terminal(&root, false).unwrap();
        assert!(!notify_allowed(&root), "关了还允许投递 = 开关是装饰品");
        crate::settings::set_notify_terminal(&root, true).unwrap();
        assert!(notify_allowed(&root), "重新开启必须立刻恢复投递档");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn switch_arg_accepts_only_on_off() {
        for good in ["on", "off"] {
            assert!(parse_switch_arg(good).is_some(), "{good} 必须被接受");
        }
        assert_eq!(parse_switch_arg("on"), Some(true));
        assert_eq!(parse_switch_arg("off"), Some(false));
        for bad in ["", "true", "ON", "0", "1", "关"] {
            assert_eq!(parse_switch_arg(bad), None, "{bad} 不该被接受");
        }
    }

    /// 取消档判据(D33⑤)必须认得装配根实际拼出来的那句话。
    /// 谁改了 `hosted_install` 的话术把前缀弄丢,这条就红 —— 红行/红条会静默回来。
    #[test]
    fn cancelled_receipt_reads_as_cancel_not_failure() {
        let assembled = format!("{}安装 1.2.3", bg_artifact::Error::CANCELLED_PREFIX);
        assert!(
            is_cancelled_receipt(&assembled),
            "装配根的取消话术必须落进取消档"
        );
        assert!(is_cancelled_receipt(&format!(
            "{}安装 1.2.3(解包/落位段)",
            bg_artifact::Error::CANCELLED_PREFIX
        )));
        // 真故障不许落进这一档
        assert!(!is_cancelled_receipt("下载失败: 连接超时"));
        assert!(!is_cancelled_receipt(
            "磁盘余量不足[下载]: 需 1 字节,可用 0 字节 (versions)"
        ));
        assert!(!is_cancelled_receipt("落位失败: 布局锚点缺失"));
    }

    fn obs(status: &str, pid: Option<u32>) -> Observed {
        Observed {
            status: status.to_string(),
            pid,
        }
    }

    fn hit(status: &str, pid: Option<u32>) -> Vec<(String, Observed)> {
        vec![("airsnip".to_string(), obs(status, pid))]
    }

    /// **缺陷 2 的广播闸**:状态真翻转才发。同一档喂 N 轮只发 1 次(第一轮是
    /// "屏上从没取过数"的新事实,后 N-1 轮等值必须沉默)。判据形状照 hanxi
    /// `packages/go/supervisor/engine.go:570-616`:`changed` 为假就不 `emit`,
    /// 那边原话就是「无变化不广播」。
    #[test]
    fn status_events_broadcast_only_on_change() {
        let mut ledger: HashMap<String, Observed> = HashMap::new();
        assert_eq!(
            status_events(&mut ledger, &hit("running", Some(4242))).len(),
            1,
            "首轮读数要落屏(导航徽标的出厂值 absent 是占位符,不是观测)"
        );
        for round in 0..4 {
            let events = status_events(&mut ledger, &hit("running", Some(4242)));
            assert!(
                events.is_empty(),
                "第 {round} 轮等值读数不得广播(5s 一次的白重绘就是这么来的)"
            );
        }
        // 外部退出被托管程序 → running 变 stopped:必须发,且就发在这一个周期里
        let events = status_events(&mut ledger, &hit("stopped", None));
        assert_eq!(events.len(), 1, "running → stopped 要广播");
        // 同档换 pid(外部实例重启了):运行时长与强杀目标都变了,不是等值
        assert_eq!(
            status_events(&mut ledger, &hit("external", Some(7))).len(),
            1
        );
        assert_eq!(
            status_events(&mut ledger, &hit("external", Some(8))).len(),
            1,
            "同 status 换 pid 不得被当成没变"
        );
        assert_eq!(
            ledger["airsnip"],
            obs("external", Some(8)),
            "账要跟着最新读数"
        );
    }

    /// 事件载荷只带实例档本身:体积、账本、远端列表一律不进这条事件
    /// (带着它们 = 变相每 5s 重拉整页,缺陷 2 明令禁止的白烧)。
    #[test]
    fn status_event_carries_only_instance_facts() {
        let mut ledger: HashMap<String, Observed> = HashMap::new();
        let events = status_events(&mut ledger, &hit("running", Some(1)));
        let Event::Instance { module, state } = events.into_iter().next().expect("一条事件")
        else {
            panic!("只应产出 Event::Instance");
        };
        assert_eq!(module, "airsnip");
        let mut keys: Vec<&str> = state
            .as_object()
            .expect("载荷是对象")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["pid", "status"],
            "载荷必须只有 status/pid:多一个键就是往轮询里塞重拉"
        );
        assert_eq!(state["status"], "running");
        assert_eq!(state["pid"], serde_json::json!(1));
    }

    /// 本轮没有可信读数(探活失败 / 模块在途)→ 旧档保留、不广播。
    /// 出处 hanxi `engine.go:334-337`「探针瞬时失败:不改变状态(间隙补偿下一轮再来)」:
    /// 读不准就翻徽标,比不翻更坏(用户眼前的状态被一次抖动改掉)。
    #[test]
    fn status_round_without_reading_keeps_the_ledger() {
        let mut ledger: HashMap<String, Observed> = HashMap::new();
        ledger.insert("airsnip".to_string(), obs("running", Some(9)));
        assert!(status_events(&mut ledger, &[]).is_empty());
        assert_eq!(
            ledger["airsnip"].status, "running",
            "没有读数的一轮不得把徽标翻成别的档"
        );
        assert_eq!(ledger["airsnip"].pid, Some(9));
    }

    /// **假时钟钉住周期**:5s 一轮(hanxi `airsnip/service.go:30` `watchInterval` 实证值),
    /// 第一拍不早于一个间隔(不与首屏取数抢),此后每满一轮才扫。
    #[test]
    fn poll_clock_period_is_hanxi_five_seconds() {
        assert_eq!(
            STATUS_POLL_INTERVAL,
            Duration::from_secs(5),
            "间隔取 hanxi 实证值,不另立档"
        );
        assert!(
            STATUS_POLL_SLICE < STATUS_POLL_INTERVAL,
            "睡眠切片必须显著短于周期,否则 stop 位形同虚设"
        );
        let mut clock = PollClock::new(STATUS_POLL_INTERVAL);
        assert!(!clock.due(0), "启动即扫 = 与首屏取数抢");
        assert!(!clock.due(4_999), "满 5s 之前不许扫");
        assert!(clock.due(5_000));
        assert!(!clock.due(9_999));
        assert!(clock.due(10_000));
        // 迟到一拍(系统休眠/探针慢):下一拍按**实际到点时刻**推进,不连续补扫
        let mut late = PollClock::new(STATUS_POLL_INTERVAL);
        assert!(late.due(20_000));
        assert_eq!(late.next_due_ms(), 25_000, "迟到不得变成突发补扫");
        assert!(!late.due(24_999));
        assert!(late.due(25_000));
    }

    // ── 自建轨道投影件(D57a):纯函数吃 JSON,不碰窗口 ────────────────────

    fn v(json: &str) -> serde_json::Value {
        serde_json::from_str(json).expect("测试里的 JSON 写坏了")
    }

    /// 计划屏一份:两段(cpu 单值、disk 列表),字段带中文表题。
    fn plan2() -> serde_json::Value {
        v(r#"{"sections":[
            {"key":"cpu","title":"CPU","list":false,"fields":[{"key":"name","label":"型号"},{"key":"mhz","label":"主频"}]},
            {"key":"disk","title":"磁盘","list":true,"fields":[{"key":"name","label":"盘符"},{"key":"fs","label":"文件系统"}]}
        ]}"#)
    }

    #[test]
    fn sysinfo_absent_section_counts_unknown_not_zero() {
        // §2 的那一挡:`-1`(不知道)与 `0`(确实没有)必须是两个值,不是两种写法同一个数
        let report = v(r#"{"level":"overview","sections":{
            "cpu":{"absent":"采集器没交这一段"},"disk":[]},"errors":["cpu 段失败"]}"#);
        let (tabs, _, banner, tone, _) = project_sysinfo(Some(&plan2()), &report, 1);
        assert_eq!(
            tabs[0],
            ("CPU".to_string(), -1, true),
            "整段失败的分段必须是「不知道 + 现形」,不许标成 0 行"
        );
        assert_eq!(tabs[1].1, 0, "空列表是真的 0 行,与上面必须分得开");
        assert!(!tabs[1].2, "空列表这一段不许现形(失败与没有是两件事)");
        // 段级失败两档都透传(hanxi `tools_sysinfo.go:63`):errors 非空 ⇒ 告警条要说、色档转黄
        assert!(banner.contains("cpu 段失败"), "段失败没进告警条:{banner}");
        assert_eq!(tone, 1);
    }

    #[test]
    fn sysinfo_rows_use_plan_labels_and_call_out_missing_cells() {
        // 单值段:一格拿到、一格拿不到 ⇒ 两行都必须在,拿不到那行是黄档 + 原因原文
        let report = v(r#"{"level":"overview","sections":{
            "cpu":{"name":"Intel X","mhz":{"absent":"采集不到"}},"disk":[]},"errors":[]}"#);
        let (tabs, cells, _, _, _) = project_sysinfo(Some(&plan2()), &report, 0);
        assert_eq!(tabs[0].1, 1, "单值段有一行就是 1");
        let by_key: Vec<&str> = cells.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(
            by_key,
            ["型号", "主频"],
            "表题必须取计划屏的 label,泵不另写一份"
        );
        assert_eq!(cells[0].value, "Intel X");
        assert_eq!(cells[0].tone, 0);
        assert_eq!(
            (cells[1].key.clone(), cells[1].value.clone(), cells[1].tone),
            ("主频".to_string(), "采集不到".to_string(), 1),
            "缺格必须出声:值位带原因、色档转黄(档案 #17)"
        );
    }

    /// 行内动作的投影(D69):下发带 `actions` 就折成 `NativeCell.actions`;
    /// **三段(label/method/argKey)缺一律丢这一颗** —— 宁可不长钮,也不长一颗
    /// "点了不知道发什么"的钮。`argValue` 允许空(有的动作本来无参)。
    #[test]
    fn row_actions_project_and_incomplete_ones_are_dropped() {
        let report = v(r#"{"level":"overview","sections":{"cpu":{},"disk":[
            {"name":"C:","fs":"NTFS","actions":[
                {"label":"启动","method":"wsl.start","argKey":"name","argValue":"Debian"},
                {"label":"缺方法","argKey":"name","argValue":"Debian"},
                {"label":"缺键","method":"wsl.stop","argValue":"Debian"},
                {"label":"","method":"wsl.stop","argKey":"name","argValue":"x"},
                {"label":"空参数也合法","method":"wsl.list","argKey":"level","argValue":""}
            ]},
            {"name":"D:","fs":"NTFS"}]},"errors":[]}"#);
        let (_, cells, _, _, _) = project_sysinfo(Some(&plan2()), &report, 1);
        assert_eq!(cells.len(), 2);
        let acts = &cells[0].actions;
        assert_eq!(
            acts.iter().map(|a| a.label.as_str()).collect::<Vec<_>>(),
            ["启动", "空参数也合法"],
            "三段不齐的三颗必须被丢掉,合法的合法两颗留下:{acts:?}"
        );
        assert_eq!(acts[0].method, "wsl.start");
        assert_eq!(acts[0].arg_key, "name");
        assert_eq!(acts[0].arg_value, "Debian");
        // 空 label 那颗被丢掉(长了也是一张没有字的脸);空 argValue 允许(无参动作)
        assert_eq!(acts[1].arg_value, "", "argValue 允许空串(无参动作)");
        assert_eq!(acts[1].method, "wsl.list");
        assert!(cells[1].actions.is_empty(), "没有 actions 键的行零钮");
    }

    #[test]
    fn sysinfo_list_section_joins_fields_with_labels() {
        let report = v(r#"{"level":"overview","sections":{"cpu":{},"disk":[
            {"name":"C:","fs":"NTFS"},{"name":"D:","fs":{"absent":"采集不到"}}]},"errors":[]}"#);
        let (_, cells, _, _, _) = project_sysinfo(Some(&plan2()), &report, 1);
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].key, "C:", "行首要拿得到对象自己的名字");
        assert_eq!(cells[0].value, "盘符：C: · 文件系统：NTFS");
        assert_eq!(cells[0].tone, 0);
        assert_eq!(cells[1].tone, 1, "行里有一格没采到 ⇒ 整行转黄,不许装绿");
        assert!(
            cells[0].actions.is_empty(),
            "sysinfo 的行不带动作钮 ⇒ 下发没有 actions 时一个都不许凭空长出来"
        );
    }

    #[test]
    fn sysinfo_without_plan_falls_back_to_raw_keys_and_says_so() {
        // 计划屏还没到(两条 RPC 并行,回执可能先到):退回原始键名 **必须同时上屏说这一条**
        let report = v(
            r#"{"level":"overview","sections":{"cpu":{"name":"Intel X"},"disk":[]},"errors":[]}"#,
        );
        let (tabs, cells, _, _, empty) = project_sysinfo(None, &report, 0);
        assert_eq!(tabs[0].0, "cpu", "没有计划屏时用原始键,不许瞎猜中文");
        assert_eq!(cells[0].key, "name");
        assert!(
            empty.contains("字段表未到"),
            "退回原始键名这件事必须让机主看见:{empty}"
        );
    }

    #[test]
    fn portkill_partial_keeps_occupants_and_lists_failed_routes() {
        // 尽力清单:一路失败不许把已拿到的行丢掉,也不许把"空"说成"没人占用"
        let r = v(
            r#"{"ok":true,"port":443,"verdict":"partial","says":"尽力清单 1 条;未能读取:UDP/IPv6 —— 空清单也不代表没人占用",
            "occupants":[{"port":443,"protocol":"TCP","family":"IPv4","localIp":"0.0.0.0","state":"LISTEN",
              "remoteIp":null,"remotePort":null,"pid":4321,"processName":"svc.exe",
              "imagePath":"C:\\x.exe","startedAtMs":1700000000123,"ownerTier":"full","ownerSays":""}],
            "failedRoutes":[{"route":"UDP/IPv6","detail":"拒绝访问(5)"}]}"#,
        );
        let (tabs, cells, banner, tone, _) = project_portkill(&r);
        assert_eq!(tabs[0], ("占用进程".to_string(), 1, false));
        assert_eq!(
            tabs[1],
            ("未能读取的表源".to_string(), 1, true),
            "失败路要单独成段并在分段条上现形"
        );
        assert_eq!(cells[0].key, "pid 4321 · svc.exe");
        assert!(
            cells[0].value.contains("镜像路径 C:\\x.exe"),
            "值原文要能复制:{:?}",
            cells[0].value
        );
        assert_eq!(cells[1].tone, 2, "失败路是红档,不是黄档");
        assert!(
            banner.contains("尽力清单"),
            "话术逐字来自回执 says:{banner}"
        );
        assert_eq!(tone, 1);
    }

    #[test]
    fn portkill_unwired_and_denied_tiers_stay_distinct() {
        // 未接线(缺件)与 denied(读不到别人)是两种事实,屏上必须两样
        let unwired = v(
            r#"{"ok":false,"port":443,"verdict":"unwired","unwired":"查询引擎未接线：缺两件",
            "missing":["装配根注入 PortProbe"],"says":"","occupants":[],"failedRoutes":[]}"#,
        );
        let (tabs, cells, banner, tone, empty) = project_portkill(&unwired);
        assert_eq!(banner, "查询引擎未接线：缺两件");
        assert_eq!(tone, 1);
        assert_eq!(tabs[0].1, 0, "未接线时占用段是真的 0 行");
        assert_eq!(tabs[1].0, "缺件清单");
        assert_eq!(
            cells[cells.len() - 1].value,
            "装配根注入 PortProbe",
            "缺什么要逐条上屏"
        );
        assert!(empty.is_empty() || !empty.contains("成功"));

        let denied = v(
            r#"{"ok":true,"port":443,"verdict":"occupied","says":"1 条占用记录",
            "occupants":[{"port":443,"protocol":"TCP","family":"IPv4","localIp":"0.0.0.0","state":"LISTEN",
              "remoteIp":null,"remotePort":null,"pid":7,"processName":"other.exe",
              "imagePath":null,"startedAtMs":null,"ownerTier":"denied","ownerSays":"普通权限读不到"}],
            "failedRoutes":[]}"#,
        );
        let (_, cells, _, _, _) = project_portkill(&denied);
        assert_eq!(cells[0].tone, 1, "档位不是 full ⇒ 行转黄,不许装成完整事实");
        assert!(
            cells[0].value.contains("普通权限读不到"),
            "档位话术整句带上屏:{:?}",
            cells[0].value
        );
        assert!(
            !cells[0].value.contains("镜像路径"),
            "读不到的格子不许被折成一句空串冒充:{:?}",
            cells[0].value
        );
    }

    #[test]
    fn native_shape_table_covers_every_registered_native_module() {
        // 形状表是 id 名单 ⇒ 必须有一条闸钉它**不与注册表漂字**:
        // 新加一家自建模块而忘了给形状,屏上就是"缺口现形"而不是静默空页。
        let reg = bg_modules::Registry::from_inventory();
        let mut natives: Vec<&str> = Vec::new();
        for e in reg.catalog() {
            let m = reg.get(e.id).expect("目录条目必能取到模块");
            if matches!(m.kind(), bg_modules::ModuleKind::Native) {
                natives.push(e.id);
            }
        }
        natives.sort();
        assert!(
            !natives.is_empty(),
            "注册表里一家自建都没有 = 这条闸空转,先判它自己"
        );
        for id in &natives {
            assert!(
                host_view::native_page(id).is_some(),
                "自建模块 {id} 没有页面形状(缺口) —— 要么补形状表,要么如实记账"
            );
            let d = host_view::native_page(id).unwrap();
            assert!(!d.plan_method.is_empty(), "{id} 没有计划屏方法");
            assert!(!d.query_method.is_empty(), "{id} 没有查询方法");
            assert!(!d.refresh_label.is_empty(), "{id} 刷新钮没有话术");
        }
    }
}
