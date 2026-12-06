//! 百工 · 装配根入口 —— 启动序列见 lib.rs/bootstrap(ARCHITECTURE §1)。
// 发布版 = GUI 子系统(无控制台窗;日志进 logs/app-YYYY-MM-DD.log,日期档 + 分片 + 保留,
// 口径与判据见 bg_kernel::logging 头注 B10)。
// 调试版保留控制台(tail 方便)。spike 判据件不关控制台(要读它的断言打印)。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use anyhow::Result;
use bg_app::{bootstrap, pump, radar, shutdown, traylink, Core};
use bg_rpc::Router;
use slint::{CloseRequestResponse, ComponentHandle, Weak};
use ui_lib::AppWindow;

fn main() -> Result<()> {
    // 崩溃兜底钩子(B9):**第一句**就装,后面任何一步(含 bootstrap 里的数据根/单实例)
    // panic 都有现场落盘。钩子在 panic 时刻才取全局宿主日志,所以早于 logging::init 的
    // panic 退回 stderr(发布版无控制台 = 看不见,但不会一行都不落 —— init 之后全进档)。
    bg_kernel::logging::install_panic_hook();

    // `baigong.exe --quit` = 命令**在场实例**走完整退出编排,自己不起界面。
    // 为什么放在 bootstrap 之前:这条不是"再开一个实例",它只是投递一个请求 ——
    // 抢单实例锁、建目录、开日志都是别人的事。发布版没有控制台也没有自动化点得到的
    // 托盘菜单,发版冒烟与脚本只有这一条干净退路(taskkill 会跳过退出编排并留幽灵图标)。
    if std::env::args().skip(1).any(|a| a == "--quit") {
        return quit_running_instance();
    }

    // 日志档名的"日"必须按机主的日历(B10):std 拿不到本地时区,而 unsafe 只准出现在
    // bg-win32 —— 所以偏置由这层取、由装配根注进去,且**必须早于 logging::init**
    // (HostLog 构造时把偏置钉进实例)。不设的实测后果:本机凌晨跑出的档名叫昨天,
    // 机主按日期 tail 就会当成"日志丢了"。环境变量 BAIGONG_LOG_TZ_OFFSET_MIN 仍是绕行口。
    //
    // 先取可失败的档再落值:`local_offset_min()` 在查询失败时也回 0,那与"机器真在 UTC"
    // 是两件事 —— 混起来就是把故障说成事实(§0 不许谎报)。失败这条**要等日志起来才报**
    // (此刻 tracing 还没 init,现在 warn 等于没写)。
    let tz = bg_win32::time::local_offset();
    bg_kernel::logging::set_local_offset_min(tz.as_ref().copied().unwrap_or(0));

    // 1-4. 启动前置:数据根/日志/单实例/journal
    let boot = bootstrap::run()?;
    if let Err(e) = &tz {
        tracing::warn!(%e, "本地时区查询失败:日志档名按 UTC,可能比机主日历慢一天");
    }

    // 5. 模块注册表(inventory 编译期收集)
    let registry = Arc::new(bg_modules::Registry::from_inventory());
    tracing::info!(
        modules = registry.len(),
        planned = bg_modules::REGISTRY_PLANNED,
        "registry collected"
    );

    // 5.5 自建轨道取数通道注入(D57a):sysinfo/portkill 没有 Spec,引擎不会替它们取数,
    // 由装配根把 bg-win32 的引擎件包成方言层的注入面。接线态进日志 —— 屏上"没接"与"接了"
    // 必须是可观测事实,不是读代码猜的。
    let native_wired = bootstrap::wire_native(&boot.root.state());
    tracing::info!(native_wired, "自建轨道取数通道注入完成");

    // 6. RPC:命令通道 + 事件总线;dispatch 循环挂到 tokio
    let (router, cmd_rx) = Router::new(256);
    // 行级脱敏装钩(B10 单源收口)。规则集住在 bg_kernel::logging(比 bg-rpc 更底层,
    // 层方向允许 bg-rpc 用它、反向被闸挡死),这里给每个在册模块装**同一份**。
    // 不装是实测过的假账:`Router::set_mask` 接缝存在但装配根从没调用过(全仓 set_mask
    // 只命中 bg-rpc 自己的定义与自测)→ 托管进程打印的 token/口令明文进环形缓冲、
    // 进事件、进 UI,正是 flow.rs:9「明文不得进事件」这条契约被绕过。
    let log_mask: bg_rpc::flow::LineMask = std::sync::Arc::new(bg_kernel::logging::redact_line);
    for entry in registry.catalog() {
        router.set_mask(entry.id, log_mask.clone());
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let core = Arc::new(Core {
        runtime,
        router: router.clone(),
        registry,
        versions_root: boot.root.versions(),
        data_root: boot.root.path.clone(),
        state_root: boot.root.state(),
        guards: Arc::new(std::sync::Mutex::new(Default::default())),
        hosted_inflight: std::sync::Mutex::new(Default::default()),
        kill_tokens: std::sync::Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    bootstrap::spawn_dispatch(&core, cmd_rx);
    // 雷达:启动一次性一轮(hanxi 同口径:`internal/updatewatch/scheduler.go:130-132`
    // 「不注册任何周期任务」,只有 startDelay 后的一次首检),20s 后跑,不与首屏取数抢带宽
    radar::spawn_startup(&core, std::time::Duration::from_secs(20));

    // 7. UI:主窗 + 事件泵
    let win = AppWindow::new()?;
    // N9 尾 `rt:`:先把运行期图标缓存刷出来,再建侧栏/卡片模型 —— 顺序反了就会出现
    // 「启动后第一帧是盒子、点一下才变真图标」那种半新半旧的屏(缓存是进程级全局,
    // 行构造时直接读它,所以不需要额外重绘一遍侧栏)。今天多半零个 rt: 模块装机,成本≈0。
    bg_app::runtimeicons::refresh_all(&core.versions_root, &core.registry);
    let pump_models = pump::seed_catalog(&win, &core);
    pump::wire_commands(&win, &core, &pump_models);
    // 常驻**实例状态**轮询(5s):外部把被托管程序退了,界面必须自己发现。
    // 间隔/去重/让开在途的判据全在 pump(照 hanxi 各模块 service 的 watchInterval 形制);
    // 这里只给收手位:退出编排先置 stop,再 kill_tree(runtime drop 是兜底)。
    let status_stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    pump::spawn_status_watch(
        &core,
        pump_models.status_ledger.clone(),
        status_stop.clone(),
    );
    // 主题先恢复再进事件循环:避免深色档启动闪浅色(hanxi 防闪三保险的最低配)
    pump::restore_theme(&win, &core.state_root);

    // 7b. 托盘(失败不致命:降级为普通关窗退出,日志记错)
    let tray = match traylink::attach(&win) {
        Ok(t) => Some(t),
        Err(e) => {
            tracing::error!(%e, "托盘启动失败 —— 降级:无托盘,关窗即退出");
            // 降级必须显式改回"关窗=退出":循环用 until_quit 不会自己结束,
            // 没有托盘就没有恢复/退出入口,否则程序会永久隐身。
            let weak = win.as_weak();
            win.window().on_close_requested(move || {
                if weak.upgrade().is_some() {
                    let _ = slint::quit_event_loop();
                }
                CloseRequestResponse::KeepWindowShown
            });
            None
        }
    };

    // 冒烟钩子(仅调试构建 + 显式环境变量):模拟点开某模块页,验证版本回填链
    #[cfg(debug_assertions)]
    if let Ok(m) = std::env::var("BG_SMOKE_OPEN") {
        pump::smoke_open(&win, &core, &m);
    }

    // 冒烟钩子(仅调试构建):把一条 UI 命令走**产品同一条** on_command 链投进去,
    // 用于给"必须人手点才有"的界面档出证据(折叠/悬停/检查更新/通知开关/下载中取消)。
    #[cfg(debug_assertions)]
    if let Ok(spec) = std::env::var("BG_SMOKE_COMMAND") {
        pump::smoke_commands(&win, &spec);
    }

    let weak: Weak<AppWindow> = win.as_weak();
    let pump_router = core.router.clone();
    let mut sub = core.router.subscribe();
    // 上一轮判定回灌首帧红点(订阅之后发,事件才有人收);回灌前已对账剔账
    let lit = radar::restore(&core);
    if lit > 0 {
        tracing::info!(lit, "radar ledger restored (首帧红点回灌)");
    }
    let (mut tray, mut tray_rx) = match tray {
        Some((t, rx)) => (Some(t), Some(rx)),
        None => (None, None),
    };
    let _event_pump = pump::OnceTimer::every(16, move || {
        pump::pump_once(&weak, &pump_router, &mut sub, &pump_models);
        if let Some(rx) = tray_rx.as_mut() {
            let weak2 = weak.clone();
            traylink::pump(&weak2, rx, &|| {
                let _ = slint::quit_event_loop();
            });
        }
    });

    // 事件循环:托盘由 bg-win32 的 Shell_NotifyIcon 挂(不是 Slint SystemTrayIcon),
    // 因此窗口隐藏后没有任何东西保活 —— 必须用 until_quit 变体,
    // 否则"关窗=藏进托盘"会变成"关窗=进程退出"(阶段 4 真机 WM_CLOSE 验出)。
    // 真退出的常规入口:托盘菜单「退出」→ quit_event_loop(冒烟钩子走同一条)。
    // 注:原 `win.run()` 自带显示;换成裸循环后必须自己 show。

    // 冒烟钩子(仅调试构建 + 显式环境变量):**定时真退出**。
    // 为什么需要:生产侧唯一的常规退出入口是托盘菜单「退出」,而通知区图标没法自动化点击
    // (阶段 4 台账里"托盘恢复/退出必须机主动手"就是这条卡着)。没有这个钩子,
    // "退出编排 + 托盘收线程(NIM_DELETE/DestroyIcon)"就只能靠机主亲手验,
    // 或者用 taskkill 强杀 —— 后者**跳过清理**,会在通知区留一个幽灵图标。
    // 这里走的是与菜单同一句 `quit_event_loop`,所以验的是真退出路径,不是另一条捷径。
    #[cfg(debug_assertions)]
    if let Ok(ms) = std::env::var("BG_SMOKE_QUIT_MS") {
        match ms.parse::<u64>() {
            Ok(ms) => {
                tracing::info!(ms, "冒烟:定时真退出(与托盘「退出」同一条 quit 路径)");
                slint::Timer::single_shot(std::time::Duration::from_millis(ms), || {
                    let _ = slint::quit_event_loop();
                });
            }
            Err(e) => tracing::warn!(%e, "BG_SMOKE_QUIT_MS 不是数字 —— 忽略,不静默当 0"),
        }
    }

    // 冒烟钩子(仅调试构建 + 显式环境变量):**定时真崩**(在 UI 线程的定时器回调里 panic)。
    // 为什么需要:B9 崩溃兜底的三条判据(现场落盘一行 / 进程真的退出 / 不硬撑着装死)
    // 在单元层只能验到"文本怎么拼"(`panic_hook_text`),**"崩了以后进程到底死没死"
    // 只有真起一个进程才验得出来**。以前这条挂在"要机主亲眼看一下"的清单里,
    // 现在它有自己的端到端闸:`tests/crash_exit.rs`(#[ignore]，真 spawn 真收)。
    // 注:release 构建 `panic = "abort"`,与这里同一条钩子;钩子本身 debug-gated,
    // 生产路径零影响,也不给攻击面留新入口。
    #[cfg(debug_assertions)]
    if let Ok(ms) = std::env::var("BG_SMOKE_PANIC_MS") {
        match ms.parse::<u64>() {
            Ok(ms) => {
                tracing::warn!(ms, "冒烟:定时 panic(UI 线程定时器回调内,验 B9 崩溃兜底)");
                slint::Timer::single_shot(std::time::Duration::from_millis(ms), || {
                    panic!("BG_SMOKE_PANIC_MS 现场标记 crash-exit-marker");
                });
            }
            Err(e) => tracing::warn!(%e, "BG_SMOKE_PANIC_MS 不是数字 —— 忽略,不静默当 0"),
        }
    }

    win.show()?;

    // 冒烟钩子(仅调试构建):延时把主窗抓成 PNG(`BG_SMOKE_SHOT=路径`)。
    // 建窗之后才拿得到 hwnd,所以放在 show 之后;抓的是 PrintWindow 的窗口内容面。
    // 冒烟钩子(仅调试构建):把真光标移到主窗客户区某点,触发 Slint 自己的 hover 沿
    // (`BG_SMOKE_HOVER="x,y@延时ms"`,停留时长 `BG_SMOKE_HOVER_KEEP_MS`,默认 4000)。
    // 与 `BG_SMOKE_SHOT_MODE=screen` 配套:悬停浮层是独立原生窗,PrintWindow 拍不到,
    // 必须抓屏幕合成面才有 N10 的视觉证据。
    #[cfg(all(debug_assertions, windows))]
    if let Ok(spec) = std::env::var("BG_SMOKE_HOVER") {
        let (pair, delay) = match spec.split_once('@') {
            Some((p, d)) => (p, d.parse::<u64>().unwrap_or(1500)),
            None => (spec.as_str(), 1500),
        };
        let keep = std::env::var("BG_SMOKE_HOVER_KEEP_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(4000);
        match pair.split_once(',') {
            Some((x, y)) => {
                let (cx, cy) = (
                    x.trim().parse::<i32>().unwrap_or(0),
                    y.trim().parse::<i32>().unwrap_or(0),
                );
                pump::smoke_hover(cx, cy, delay, keep);
            }
            None => tracing::warn!(spec, "BG_SMOKE_HOVER 格式应为 \"x,y@延时ms\" —— 不动光标"),
        }
    }

    #[cfg(all(debug_assertions, windows))]
    if let Ok(path) = std::env::var("BG_SMOKE_SHOT") {
        let ms = std::env::var("BG_SMOKE_SHOT_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(1200);
        pump::smoke_shot(path, ms);
    }

    slint::run_event_loop_until_quit()?;

    // 8. 退出编排:常驻轮询先收手(不要在杀进程的同时还发状态事件)→
    //    kill_tree 全托管 → journal 收尾(runtime 随 core drop 关停;单实例锁随 boot drop 释放)
    status_stop.store(true, std::sync::atomic::Ordering::Relaxed);
    shutdown::orchestrate(&core);
    if let Some(mut t) = tray.take() {
        bg_win32::tray::stop(&mut t);
    }
    drop(core);
    let _ = boot;
    Ok(())
}

/// `--quit` 的执行面:投递成功 = 在场实例自己会退;投递失败/没在场实例 = 非零退出码。
/// 三档必须分开报:`Ok(false)` 是"没有实例可退",`Err` 是"通道故障" —— 都回"已退出"就是谎报。
fn quit_running_instance() -> Result<()> {
    match bg_win32::tray::quit() {
        Ok(true) => {
            eprintln!("已请求在场百工实例退出(完整退出编排)");
            Ok(())
        }
        Ok(false) => anyhow::bail!("没有在场的百工实例(找不到它的托盘专属窗)"),
        Err(e) => anyhow::bail!("退出请求失败: {e}"),
    }
}
