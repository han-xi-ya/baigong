//! 启动前置(数据根/日志/单实例/journal)+ 命令派发(Hosted 三件套走真引擎)。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use bg_artifact::fetch;
use bg_artifact::spec::{InstallChannel, MsiFlow};
use bg_artifact::tree::Tree;
use bg_rpc::{Command, Event, HostedCommand, Reply, ThemeMode};

use crate::Core;

pub struct Boot {
    pub root: bg_kernel::dataroot::DataRoot,
    /// 持有即单实例锁生效;进程退出 OS 兜底
    _single: Option<bg_win32::single_instance::SingleInstance>,
}

pub fn run() -> anyhow::Result<Boot> {
    let product = &bg_kernel::PRODUCT;
    // 数据根:解析失败 = 面板级报错的源头(绝不静默降级)
    let root = bg_kernel::dataroot::resolve(product)?;
    // 先建目录再开日志(否则 logs/ 不存在 → 文件开不了 → release 版日志静默丢)
    root.ensure_layout()?;
    bg_kernel::logging::init(&root.logs());
    tracing::info!(
        root = %root.path.display(),
        kind = ?root.kind,
        legacy = ?root.legacy,
        "data root"
    );
    // ⓪ 能力开关层(D57a)的**开机授权态**:一行说清"哪些能力已显式放行、总闸什么状态、
    // 授权档是不是坏到不可采信"。为什么必须在这儿、且必须在 `logging::init` 之后:
    // 授权态是"程序今天有没有权力动机器/出网"的事实,静默缺失就等于机主看不见自己授过的权
    // (旧仓把 portkill 键整个藏出面板,机主看不见已授权 —— 百工选"键位/值/总闸/坏档原因四类全可见")。
    // 缺档 = 合法默认关(审计行自己会说"授权档缺失(默认全关)"),不许在这里兜底写成"全开"或"全关"。
    tracing::info!("{}", bg_kernel::capswitch::audit_line(&root.state()));

    // 单实例:已有实例在跑 → **唤回它**再退出(hanxi 同语义)。
    // 唤窗通道 = 在场实例的托盘专属消息窗(`BaigongTrayWnd`,类名全机唯一)收一条 wake;
    // 找不到那个窗就如实说"唤不了",绝不假装唤醒成功(档案 #32 同一口径)。
    //
    // 调试构建的一次性旁路:`BG_DEBUG_INSTANCE_SUFFIX=<尾巴>` 把互斥体名加后缀。
    // 用途只有一个 —— 机主的日用实例在场时,让夜间冒烟(截图/取证)能起自己的窗。
    // **发布构建里这段代码不存在**(`cfg(debug_assertions)`),所以生产语义一字不变;
    // 用了它的后果(两个实例共写同一棵 versions/)由操作者自己承担,日志会打出尾巴。
    #[cfg(debug_assertions)]
    let suffix: String = std::env::var("BG_DEBUG_INSTANCE_SUFFIX")
        .map(|s| format!(".{s}"))
        .unwrap_or_default();
    #[cfg(not(debug_assertions))]
    let suffix = String::new();
    #[cfg(debug_assertions)]
    if !suffix.is_empty() {
        tracing::warn!(
            suffix,
            "单实例互斥体已加后缀:这是调试旁路,与日用实例并行运行"
        );
    }
    let single = bg_win32::single_instance::acquire(&format!("{}.main{}", product.app_id, suffix))?;
    if single.is_none() {
        match bg_win32::tray::wake() {
            Ok(true) => tracing::info!("另一实例在运行 —— 已唤回它的主界面,本实例退出"),
            Ok(false) => tracing::warn!("另一实例在运行,但没找到它的托盘专属窗 —— 无法唤窗"),
            Err(e) => tracing::warn!(%e, "唤窗通道不可用 —— 仅提示,不假装唤醒成功"),
        }
        anyhow::bail!("已有百工实例在运行");
    }

    // journal 崩溃恢复:清半包(强杀安全,M4 演练)
    let recovered = bg_artifact::journal::Journal::recover(&root.versions()).unwrap_or_else(|e| {
        tracing::error!(%e, "journal recover 失败 —— 不阻断启动,面板提示");
        0
    });
    if recovered > 0 {
        tracing::info!(cleaned = recovered, "journal 半包清理");
    }

    Ok(Boot {
        root,
        _single: single,
    })
}

/// dispatch 循环:命令 → 处理 → Event::Reply 回流(结果经事件面,不阻塞 UI)。
pub fn spawn_dispatch(core: &Arc<Core>, mut rx: tokio::sync::mpsc::Receiver<Command>) {
    let outer_handle = core.runtime.handle().clone();
    let inner_handle = core.runtime.handle().clone();
    let outer = Arc::clone(core);
    outer_handle.spawn(async move {
        while let Some(cmd) = rx.recv().await {
            let inner = Arc::clone(&outer);
            let h = inner_handle.clone();
            h.spawn(async move { dispatch(&inner, cmd).await });
        }
    });
}

/// 命令派发:bg-rpc 不认识模块,路由表在这里(装配根特权)。
pub async fn dispatch(core: &Arc<Core>, cmd: Command) {
    let cmd = match cmd {
        Command::Hosted {
            request_id,
            module,
            call,
        } => {
            let reply = match HostedPermit::acquire(core, &module) {
                Some(_permit) => dispatch_hosted(core, request_id, &module, &call).await,
                None => busy_note(module.as_str()),
            };
            // permit 已在 match 结束时释放；UI 收到回执即可立即刷新 Overview。
            core.router.emit(Event::HostedReply {
                request_id,
                module,
                call,
                reply,
            });
            return;
        }
        cmd => cmd,
    };
    let channel = channel_of(&cmd);
    let reply: Reply = match cmd {
        Command::Catalog => match serde_json::to_value(core.registry.catalog()) {
            Ok(v) => Reply(v),
            Err(e) => Reply::err(e),
        },
        Command::Search { query, limit } => Reply::ok(&search(&core.registry, &query, limit)),
        // 更新雷达:真查每个有版本面的托管模块;单项失败如实进 errors,不混报"无新版"
        Command::CheckAllUpdates => Reply::ok(&crate::radar::check_all(core).await),
        // 主题:先落盘再回执解析结果;UI 侧已乐观应用,落盘失败只如实报错不回滚(hanxi 同口径)
        Command::SetTheme { mode } => {
            // 读最新档再改一位:`terminate_no_ask` 那份名单不能被一次改主题抹掉
            // (写盘的合并口收在 `settings::set_terminate_no_ask`,这里同理)
            let settings = crate::settings::AppSettings {
                theme: mode,
                ..crate::settings::load(&core.state_root)
            };
            match crate::settings::save(&core.state_root, &settings) {
                Ok(()) => Reply::ok(&serde_json::json!({
                    "theme": theme_key(mode),
                    "is_dark": crate::settings::is_dark(mode),
                })),
                Err(e) => Reply::err(format!("主题保存失败: {e}")),
            }
        }
        Command::Quit { force } => {
            // force=false 先逐个优雅停(WM_CLOSE → 宽限 → 作业圈兜底,档位单源在 Guard::stop);
            // force=true 跳过这一步,直接收循环,由退出编排的 kill_tree 带走。
            // 停失败不阻断后面的实例:取出的守卫 drop 时关作业句柄 = kill-on-close 兜底。
            if !force {
                graceful_stop_all(core).await;
            }
            core.router.emit(Event::Quit { force });
            Reply::ok(&serde_json::json!({ "quitting": true, "force": force }))
        }
        // 打开数据目录:只传目录、先确保存在(hanxi open_service.go 范式;
        // explorer/ShellExecute 对"文件"是执行语义,绝不能传文件路径)
        Command::OpenDataDir => {
            let dir = core.data_root.clone();
            match std::fs::create_dir_all(&dir)
                .map_err(|e| format!("建目录失败 {e}"))
                .and_then(|()| bg_win32::shell::open_path(&dir).map_err(|e| e.to_string()))
            {
                Ok(()) => Reply::ok(&serde_json::json!({ "opened": dir.to_string_lossy() })),
                Err(e) => Reply::err(format!("打开数据目录失败: {e}")),
            }
        }
        // 取消在跑的安装(D33):翻位即回,真正停手在引擎的检查点。
        // 没在跑 = 如实失败 —— 这一档若报成功,用户会以为"按了有用",而事实是按钮打空。
        Command::CancelInstall { module } => {
            if crate::installctl::cancel(&module) {
                tracing::info!(module, "取消位已置(等引擎在下一个检查点收手)");
                Reply::ok(&serde_json::json!({ "cancelling": module }))
            } else {
                Reply::err(format!("{module} 当前没有在跑的下载/安装"))
            }
        }
        // 检查百工自身有没有新版(C14)。六档判定与话术单源在 `selfupdate`,这里只投递。
        Command::CheckSelfUpdate => Reply::ok(&crate::selfupdate::check().await.to_json()),
        // C15 只读预检（`bg_kernel::preflight` 落地件）。三步全只读，但**盘点要遍历目录树**，
        // 不能占 dispatch 线程 → `spawn_blocking`（与 observe_sizes / terminate_flow 同形制）。
        // 产出两件：一行话 + 明细行进回执（屏上用），机器可读清单落
        // `state/migration-preflight.json`（搬家那半条要机主批准，这里不猜、不写别处）。
        Command::MigrationPreflight => {
            let state = core.state_root.clone();
            let ran = tokio::task::spawn_blocking(move || {
                use bg_kernel::preflight as pf;
                let req = match pf::PreflightRequest::new(&bg_kernel::PRODUCT) {
                    Ok(r) => r,
                    Err(e) => return Err(format!("预检请求建不起来: {e}")),
                };
                let report = pf::run(&req, &pf::Live, &pf::Probe::new());
                let headline = report.headline();
                let lines = report.human_lines();
                let body = match report.to_json() {
                    Ok(j) => j,
                    Err(e) => return Err(format!("机器可读清单编不出来: {e}")),
                };
                let value: serde_json::Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(e) => return Err(format!("清单回读失败: {e}")),
                };
                let path = state.join("migration-preflight.json");
                if let Err(e) = bg_kernel::jsonstore::save_json(
                    &path,
                    &serde_json::json!({ "headline": headline, "lines": lines, "report": value }),
                ) {
                    return Err(format!("报告落盘失败: {e}"));
                }
                Ok((headline, lines, path))
            })
            .await;
            match ran {
                Err(e) => Reply::err(format!("预检任务没跑成: {e}")),
                Ok(Err(msg)) => Reply::err(msg),
                Ok(Ok((headline, lines, path))) => Reply::ok(&serde_json::json!({
                    "headline": headline,
                    "lines": lines,
                    // 屏上给机主一个"去哪儿看全的"的出口；路径是装配根自己的 state 根，
                    // 不是外部世界字符串，不需要再过脱敏闸（同一口径见 data-dir）
                    "saved": path.to_string_lossy(),
                })),
            }
        }
        // 长任务通知开关(B12):落盘失败**如实报**,界面那档不回滚(与主题同一口径)
        Command::SetNotifyTerminal { on } => {
            match crate::settings::set_notify_terminal(&core.state_root, on) {
                Ok(()) => Reply::ok(&serde_json::json!({ "notify_terminal": on })),
                Err(e) => Reply::err(format!("通知设置保存失败: {e}")),
            }
        }
        // 开机自启(A7 的消费方)。值名单源 = 产品名;调试构建可用
        // `BG_AUTOSTART_VALUE_NAME` 换成探针名 —— 冒烟不该把机主的自启项改掉,
        // 也不该在测试里留下指向 target/debug 的 Run 项。
        Command::SetAutostart { on } => {
            let name = autostart_value_name();
            match std::env::current_exe() {
                Ok(exe) => match bg_win32::registry::set_autostart(on, &name, &exe) {
                    Ok(()) => {
                        let back = bg_win32::registry::get_autostart(&name)
                            .ok()
                            .flatten()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        // 回读**写盘后的真值**:写成功但读不到指向,就不能只报"已开启"
                        Reply::ok(&serde_json::json!({
                            "enabled": on,
                            "value_name": name,
                            "target": back,
                        }))
                    }
                    Err(e) => Reply::err(format!("开机自启设置失败: {e}")),
                },
                Err(e) => Reply::err(format!("取自身路径失败: {e}")),
            }
        }
        Command::Hosted { .. } => unreachable!("hosted requests handled above"),
        Command::Module {
            module,
            method,
            mut args,
        } => match core.registry.get(&module) {
            Some(m) => {
                // 引擎面动作优先(TASKS-STORAGE §2 C/D):「装在哪、数据在哪、快捷方式怎么建」
                // 这些事实只有装配根拿得到 —— bg-modules 不依赖 bg-win32(依赖方向纪律),
                // 方言层天生做不了目录揭示与 .lnk 落盘。None = 不归引擎管,原样落方言。
                let mut served = None;
                if let Some(spec) = m.spec() {
                    let tree = Tree::open(core.versions_root.clone(), spec);
                    served = hosted_action(core, &tree, spec, &method, &args).await;
                    // 引擎面没接管 ⇒ 落方言层。落之前把**只有装配根拿得到的那份事实**
                    // 补进 args：当前版本的可执行文件路径(`exe`)。
                    // · 为什么放 args 而不是新开一条通道：方言层的接缝契约就是
                    //   `spawn_second_instance(exe)`（markeron `mod.rs:52-54`），它要的只是路径;
                    // · 为什么安全：实测在册方言**没有一家**按"未知参数键"整体拒
                    //   （只有 lan/portscan 两家扫 args 的键，且都是自建轨、不走这一支）;
                    // · 为什么不硬编模块名：这是"装配根有、方言层没有"的通用一件事实,
                    //   按 id 点名就是 §6.7 那一族要防的写法。
                    // 调用方已经给了 `exe`(例如脚本面自己指了路径)⇒ **不覆盖它**:
                    // 装配根的默认值不该赢过显式值
                    if served.is_none()
                        && !matches!(args.get("exe"), Some(serde_json::Value::String(_)))
                    {
                        if let Some(mut obj) = args.as_object().cloned() {
                            if let Ok(Some(p)) = tree.current_exe() {
                                obj.insert("exe".into(), serde_json::json!(p.to_string_lossy()));
                                args = serde_json::Value::Object(obj);
                            }
                        }
                    }
                }
                match served {
                    Some(r) => r,
                    None => match m.rpc(&method, args).await {
                        Ok(v) => Reply::ok(&v),
                        Err(e) => Reply::err(e),
                    },
                }
            }
            None => Reply::err(format!(
                "未知模块 “{module}”：注册表里没有这个名字，命令没有投递给任何模块"
            )),
        },
    };
    core.router.emit(Event::Reply {
        channel,
        json: reply.0.to_string(),
    });
}

/// 只持有互斥资格，不持 MutexGuard；取消或错误返回也会释放。
struct HostedPermit<'a> {
    core: &'a Core,
    module: &'a str,
}

impl<'a> HostedPermit<'a> {
    fn acquire(core: &'a Core, module: &'a str) -> Option<Self> {
        if core
            .hosted_inflight
            .lock()
            .unwrap()
            .insert(module.to_owned())
        {
            Some(Self { core, module })
        } else {
            None
        }
    }
}

impl Drop for HostedPermit<'_> {
    fn drop(&mut self) {
        self.core
            .hosted_inflight
            .lock()
            .unwrap()
            .remove(self.module);
    }
}

/// 同模块互斥闸拒手的通用句(**单源**:此前 dispatch / set_active / uninstall 三处各抄
/// 一遍同一句话,命令钮接上后是第四处 —— 收成一个函数,不再分叉)。
/// 拒语必须说"稍后重试"而不是"失败":什么都没发生,重试就对了。
fn busy_note(name: &str) -> Reply {
    Reply::err(format!("{name} 正在处理其他操作，请稍后重试"))
}

/// 托管三件套:真引擎(bg-artifact Tree + fetch;进程走 Guard)。
async fn dispatch_hosted(
    core: &Arc<Core>,
    request_id: u64,
    module: &str,
    call: &HostedCommand,
) -> Reply {
    let Some(m) = core.registry.get(module) else {
        return Reply::err(format!(
            "未知模块 “{module}”：注册表里没有这个名字，托管命令无处投递"
        ));
    };
    let Some(spec) = m.spec() else {
        // 自建模块(Native)天生没有版本面 ⇒ 安装/卸载/启停/总览这类托管命令对它不适用。
        // 话术必须点名"为什么不适用"并指回它自己的方言动词,否则机主只看到一句英文(档案 #25 同族:
        // 工具的显示文本不等于系统事实,反过来"看不懂的拒语"也不等于诚实)。
        return Reply::err(format!(
            "“{module}” 不是托管模块（没有版本面），安装/卸载/启停/总览这类命令对它不适用；自建模块请走它自己的方言动词"
        ));
    };
    let tree = Tree::open(core.versions_root.clone(), spec);
    // 包渠道形态(MSIX)的本地轴不来自目录树 —— 已装真相是**包注册查询**(D39 只读半步)。
    // 判据取 `install_channel.proof()`,不取 id 名单:名单与 spec 迟早漂成两个事实(档案 #2)。
    let package = crate::pkgchan::is_package_channel(spec);

    match call {
        // 总览:已装(meta)+ 远端(尽力;断网只回已装)+ 实例状态(页一次拉齐)
        HostedCommand::Overview if package => {
            let facts = crate::pkgchan::local_facts(
                spec,
                core.versions_root.clone(),
                crate::pkgchan::system_probe(),
            )
            .await;
            hosted_overview(core, &tree, spec, Some(facts)).await
        }
        HostedCommand::Overview => hosted_overview(core, &tree, spec, None).await,
        HostedCommand::ListRemote => match fetch::releases(&spec.source).await {
            // 下限闸在列表层出局(hanxi piik `version/remote.go:44-47,261-263`「宁拒不猜」,
            // 出局点在 parseReleasesBody = 列表构造时,不在消费侧)。导入链/Start 链
            // 不受闸 —— hanxi 的如实缺口,不是百工偷懒(spec.rs::min_version 批注②)。
            Ok(list) => {
                let list = fetch::gate_releases(spec, list);
                Reply::ok(&serde_json::json!({
                    "releases": list.iter().map(|r| serde_json::json!({
                        "version": r.version, "pre": r.pre_release,
                        "assets": r.assets.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                }))
            }
            Err(e) => Reply::err(e),
        },
        // 激活 = AUMID 打开(只读半步里**已接**的一档:先 query 确认在册再激活)
        HostedCommand::Activate if package => {
            crate::pkgchan::activate(spec, crate::pkgchan::system_probe()).await
        }
        // 包渠道的四个动词分档(2026-12-06 装卸半步开工):
        // 安装 / 卸载 / 删缓存:包渠道走**包注册 + 原包缓存**那条链(编排单源在 `pkgchan`,
        // 引擎侧 packagecache::lease→commit→plan_install→deploy + apppackage::install_with)。
        // 启动 / 停止仍然拒:包渠道零托管进程,没有可启停的对象(档案 #32:不拿空 exe
        // 目录去 Guard 上做无意义动作;拒语点名"哪一半没有")。
        HostedCommand::Install { version } if package => {
            hosted_install_package(core, request_id, &tree, spec, version.clone()).await
        }
        HostedCommand::Uninstall { version } if package => {
            hosted_uninstall_package(core, &tree, spec, version).await
        }
        // 第四个动词:**删缓存**。宾语必填(空串在 `pkgchan::remove_cache` 里拒),
        // 且与卸载互不代做 —— 这里只调删缓存那条链,不碰注册。
        HostedCommand::RemoveCache { version } if package => {
            hosted_remove_cache_package(core, &tree, spec, version).await
        }
        HostedCommand::Start | HostedCommand::Stop if package => {
            crate::pkgchan::refuse(spec, hosted_call_name(call))
        }
        HostedCommand::RemoveCache { .. } => Reply::err(
            "删除安装包缓存只对包渠道形态(MSIX)有意义:解包形态的缓存就是落位目录,请用「卸载」"
                .to_string(),
        ),
        HostedCommand::Install { version } => {
            hosted_install(core, request_id, &tree, spec, version.clone()).await
        }
        HostedCommand::Uninstall { version } => hosted_uninstall(core, &tree, spec, version).await,
        HostedCommand::Start => with_guard(core, &tree, spec, GuardOp::Start).await,
        HostedCommand::Stop => with_guard(core, &tree, spec, GuardOp::Stop).await,
        HostedCommand::Activate => with_guard(core, &tree, spec, GuardOp::Activate).await,
    }
}

/// 托管动词的**人话名字**,只用于拒语/日志(命令面本身是类型化的,这里不另立路由表)。
fn hosted_call_name(call: &HostedCommand) -> &'static str {
    match call {
        HostedCommand::Overview => "总览",
        HostedCommand::ListRemote => "远端版本列表",
        HostedCommand::Install { .. } => "安装",
        HostedCommand::Uninstall { .. } => "卸载",
        // 与泵侧 `action_name` 同一句话(「删除安装包缓存」),两处字面不许各写一遍
        HostedCommand::RemoveCache { .. } => "删除安装包缓存",
        HostedCommand::Start => "启动",
        HostedCommand::Stop => "停止",
        HostedCommand::Activate => "激活",
    }
}

/// 会改变磁盘事实的引擎动作名单(回执后 pump 必须重拉总览,见 `pump` 的 `module:` 分支)。
/// **单源在此**:路由表(`hosted_action` 的 match)与"要不要重拉"的判据共用一份名单,
/// 分叉写两次一定漂移(新增会改事实的动作而不列这里 = 界面停在旧值)。
///
/// # TODO(与 `ToolAction::scope` 同一条债,落点已定,本轮只欠搬)
/// 这根轴(会不会改事实)属于**声明面**,该长成 `bg_artifact::spec::ToolAction` 上的一位:
/// 建议 `pub mutates_facts: FactChange`(枚举 `Nothing | Ledger | Instance`,默认 `Nothing`,
/// 带 `#[serde(default)]`,与 [`bg_artifact::spec::ToolAction::scope`] /
/// [`bg_artifact::spec::ToolAction::served`] 同构 —— 那两位已经是"UI 与装配根共读一个键"的先例)。
/// 搬运时要一起改的五个落点(逐个点名,免得下一轮重新找):
/// 1. 本常量整体删除(它是第二份名单,不是判据源);
/// 2. `bg-app::host_view::capabilities` 的 `actions[]` 加下发键 `mutates_facts`
///    (与 `scope`/`slot`/`proof_class` 并列,判据仍单源在 spec);
/// 3. `bg-app::pump::apply_event` 的 `module:` 分支:重拉判据改成
///    "下发位为真 **或** 回执自带 `state_changed`"(`Ledger` 走静态位,
///    `Instance` 那一档要看动态位:命令钮只有**真的冷启动了实例**才需要重拉,
///    见 [`win_command_flow`] 的 `state_changed`;静态位与动态位是"可能改"与"这次改了"的
///    关系,不是两份名单 —— 这也是本轮不给命令钮另立名单的理由);
/// 4. 五份模块 spec 的动作表逐条补标(airsnip / flclash / frpc / openidea / nanazip,
///    每条都要注 hanxi 出处,同 `scope` 那轮的规矩);
/// 5. `crates/bg-app/tests/` 的接线测试把"声明面 ⇄ 重拉行为"钉成一条断言,防再分叉。
///
/// 本轮**没有**搬(改动面牵动 5 个模块 + UI 下发键),但**没有留下第三份名单**:
/// 新增的三颗命令钮不进本常量,重拉由回执的 `state_changed` 承载。
/// 新增**会改磁盘账本**的动作时仍**必须**在这里登记(在它搬进声明面之前,这是唯一入口)。
pub const MUTATING_ACTIONS: &[&str] = &[
    "create_shortcut",
    "set_active",
    "uninstall",
    "import_local",
    // 包渠道的第四个动词(2026-12-04 nanazip 进编译):删缓存改的是磁盘事实,
    // 回执落屏后必须重拉总览,否则界面继续挂着"缓存里还有那一份"的旧账。
    // 它当前是 `ActionSupport::Unwired`(装卸链未接线,UI 不下发也执行不到),
    // 但**名单是引擎面的**:先登记,接线那天不会漏(`storage_backend` 的 SyncReceipt 闸
    // 就是钉这个方向的 —— 漏登记的表现是回执后界面停在旧值,不是报错)。
    "packages.remove_cache",
    // 包渠道第五个动词(translucenttb,D36):改名隔离上次安装的残留数据,改的是磁盘事实。
    // 这颗钮今天 `Unwired`(通用面四处仍按第一家形制硬编,见 `translucenttb/spec.rs` 前置批表),
    // 但**名单是引擎面的**:先登记,接线那天不会漏 —— 漏登记的表现是回执后界面停在旧值,
    // 不是报错(判据 `storage_backend::mutating_actions_cover_every_sync_receipt_action`)。
    "msix.clean_orphan",
    // 强杀改的是「场上有没有这个实例」这条事实:回执落屏后必须重拉总览,
    // 否则界面继续挂着刚被结束掉的那个 pid(任务书 §4-4 的验收点就是它)
    crate::host_view::TERMINATE_ACTION,
];

/// 该动作是否**必须指名版本** —— 判据单源 = `ToolAction::scope`(spec 声明面),
/// 不是 id 名单:动作没在 spec 动作表里声明过就按默认档 [`ActionScope::Module`] 处理
/// (引擎不接管,原样落方言层),声明成 `Version` 就必须拿到 `args["version"]`。
///
/// 出处(2026-12-04,机主实测「设为使用版本不太好用」的定因):旧实现是
/// `arg_version(args).or_else(|| tree.current_version())`,拿不到参数就回落到
/// 当前使用版本 → 在 v1.0.0 行点钮却把 v1.1.1 又设一遍,回执还说真话。
/// 回落 = 假成功(档案 #32),所以这一档改成拒绝。
fn requires_version(spec: &bg_artifact::spec::Spec, method: &str) -> bool {
    spec.actions
        .iter()
        .any(|a| a.id == method && a.scope == bg_artifact::spec::ActionScope::Version)
}

/// 行级动作的版本参数:在场就给出,**缺参数就直接给出可上屏的拒语**(不回落、不猜)。
/// 拒语要指名可选版本:未装时仍说「请先下载」(hanxi service_test.go:409 的断言口径),
/// 已装时把能指的版本念出来 —— 用户下一步该点什么,必须由回执说得清。
fn version_or_refuse(
    spec: &bg_artifact::spec::Spec,
    method: &str,
    args: &serde_json::Value,
    tree: &Tree<'_>,
) -> Result<String, Reply> {
    if let Some(v) = arg_version(args) {
        return Ok(v);
    }
    // 没有宾语就不执行(宁拒不猜)。**是否"必须指名版本"这句话术仍读 scope**:
    // 声明成 Version 的动作直接把判据写在拒语里,让人能从屏幕追溯到 spec。
    let label = spec
        .actions
        .iter()
        .find(|a| a.id == method)
        .map(|a| a.label.as_str())
        .unwrap_or(method);
    let installed: Vec<String> = tree
        .installed_dirs()
        .unwrap_or_default()
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    Err(Reply::err(if installed.is_empty() {
        // 未装档必须含「下载」(hanxi service_test.go:409 的断言口径)
        format!("{label} 必须指名版本（尚未安装任何版本，请先下载或导入）")
    } else if requires_version(spec, method) {
        format!(
            "{label} 必须指名版本（spec 声明 scope=Version：在版本表对应行上操作；已装：{}）",
            installed.join("、")
        )
    } else {
        format!("{label} 必须指名版本（已装：{}）", installed.join("、"))
    }))
}

/// 托管模块的**引擎面动作**(§2 C/D):动作表里"引擎自己能做完"的那批 id。
/// 返回 `None` = 本层不接管,原样落方言 `Module::rpc`(没人接就如实报未知方法 —— 宁拒不假;
/// `import_local` 今天就走这条:引擎侧导入链要文件选择器 + PE 版本探测,尚未落地)。
///
/// 三条送达纪律(逐条出处见 `crates/bg-modules/src/airsnip/spec.rs` 的 actions 注释):
/// - **打开目录/打开网页 = 无法确认**:[`bg_win32::shell::open_path`] 的 Ok 只证明
///   "请求交给了外壳",不证明窗口出现(任务书 §2 C 原文「explorer 拉起不返回成功语义」),
///   故回执话术一律「已请求…（无法确认…）」,并带 `confirmed: false` 给后续消费点。
/// - **未装/未定位就指名要先下载**,不许静默成功(hanxi airsnip `service.go:600-616`,
///   断言口径 `service_test.go:409`「必含『下载』」)。
/// - **只读动作不写账**:揭示目录不产生任何状态;会改磁盘的(set_active/uninstall)
///   才碰体积缓存失效,并按模块上互斥闸(与 Hosted 三件套同一把 [`HostedPermit`])。
async fn hosted_action(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    method: &str,
    args: &serde_json::Value,
) -> Option<Reply> {
    // ── 能力位闸门(2026-12-04,与渲染面同一个判据 [`host_view::serviceable`])──
    // 下面的 match 是"引擎会做哪些动词",spec 的动作表是"这个模块答应了哪些动词":
    // 两者必须**同时**成立才执行。旧写法只看 method 字面,于是"UI 把钮藏了"与
    // "动词还能被调用"是两套判据(档案 #2 同族:同一事实两处表达必然漂移),
    // 任何调用方(脚本、旧页仓、别的 UI)都能绕开界面去跑一个模块没答应的动作。
    // 不接管 = 原样落 `Module::rpc`,由方言层给"给人看的中文"拒语,不假成功。
    if !crate::host_view::serviceable(spec, method) {
        return None;
    }
    // ── 包渠道形态(MSIX)的动作分叉:**算 exe_dir 之前**就要走 ──
    // 这条形态的本地轴不在目录树里。不先分叉会怎样:
    // - `open_dir` 拿"落位目录读不出来"当原因报错(它本来就没有落位目录),而真相是缓存根;
    // - `set_active` 去写一个没人读的 active.txt 指针(在册版本一字未变);
    // - `uninstall` 去删一个不存在的版本目录,还回执"已卸载"。
    // 三条都是假动作,所以判据必须在源头分叉,不在下游打补丁(档案 #32)。
    if crate::pkgchan::is_package_channel(spec) {
        return hosted_action_package(core, tree, spec, method, args).await;
    }
    // 落位根:未装 = Ok(None);树判读失败 = Err(两种事实不许共用一句"请先下载")
    let exe_dir: Option<std::path::PathBuf> = match tree.current_exe_dir() {
        Ok(d) => d,
        Err(e) => {
            return match method {
                "open_dir" | "create_shortcut" | "set_active" | "uninstall" => {
                    Some(Reply::err(format!("落位目录不可判读：{e}")))
                }
                // 导入要往托管根里**写**,读不出落位根就不知道往哪写、也判不了"源目录
                // 在不在托管根之内"(那条闸依赖根路径)——一律不动手,零创建。
                "import_local" => Some(Reply::err(format!(
                    "落位目录不可判读，导入不落笔：{e}（导入要写托管根，读不出根路径就没有安全落点）"
                ))),
                // 强杀:目录判读不出来就无从知道"外部实例跑在哪",一律拒手不猜
                m if m == crate::host_view::TERMINATE_ACTION => {
                    Some(Reply::ok(&serde_json::json!({
                        "ok": false, "stage": "probe", "tone": 1,
                        "message": format!("落位目录不可判读，无法确认要结束的是哪个外部实例：{e}"),
                    })))
                }
                // 命令钮(截图/贴图/打开设置面板):落位根读不出来就不知道命令该投给谁,
                // 话术与上面同源(点名"目录不可判读"),**不许**落回方言层拿"还没接上实现"
                // 那一句 —— 那是"没接线"的事实,不是"目录读不出"的事实(档案 #2:两种事实
                // 不许共用一句拒语,反过来也不许一句假原因盖住真原因)。
                _ => command_read_refuse(core, spec, method, &e.to_string()).await,
            };
        }
    };
    match method {
        // 「结束外部实例」(任务书 §1-2):两步协议 + 身份令牌都在 `terminate_flow`
        m if m == crate::host_view::TERMINATE_ACTION => {
            Some(terminate_flow(core, spec, exe_dir, args).await)
        }
        "open_dir" => Some(reveal_dir(
            "安装目录",
            exe_dir.clone(),
            &crate::shortcut::not_installed_note(spec),
        )),
        // 数据目录的路径判据与下发键 config_dir 同一个来源(expand_config_dir),
        // 钮与显示不可能指向两个地方;记号展不开 → 定位失败话术(hanxi service.go:379-383
        // 「未能定位 AirSnip 配置目录（当前环境缺少 APPDATA）」的同形句,名字走 spec)。
        "open_config_dir" => {
            let expanded = crate::host_view::expand_config_dir(
                Some(spec.config_dir.as_str()),
                &core.data_root,
            );
            let dir = expanded.as_str().map(std::path::PathBuf::from);
            let missing = format!(
                "未能定位 {} 的数据目录（配置目录记号展不开，或当前环境缺少 APPDATA）",
                spec.name_cn
            );
            Some(reveal_dir("数据目录", dir, &missing))
        }
        "create_shortcut" => Some({
            match crate::shortcut::create(&core.state_root, spec, exe_dir.as_deref()) {
                Ok((lnk, recorded)) => {
                    // UAC 那半句只在模块真声明了 ELEVATE 时说(quirks 是数据,不是印象)
                    let uac = if spec.quirks.contains(bg_artifact::spec::Quirks::ELEVATE) {
                        "；该上游 exe 要求管理员权限，双击仍会弹 UAC"
                    } else {
                        ""
                    };
                    let lost = if recorded {
                        String::new()
                    } else {
                        "；本次未能记下它指向哪个版本，后续判不了它是否过期".to_string()
                    };
                    let mut message = format!(
                        "已创建桌面快捷方式「{}」（指向当前使用版本{}）",
                        spec.shortcut_name.trim(),
                        uac
                    );
                    message.push_str(&lost);
                    Reply::ok(&serde_json::json!({
                        "ok": true,
                        "lnk": lnk.to_string_lossy(),
                        "recorded": recorded,
                        "message": message,
                    }))
                }
                // 三档失败分类(桌面取不到 / 目标不在 / 写被拒)由 shortcut::classify 成文。
                // 失败同时回填存储字段条那一位的三键(判据 = 刚发生的这次尝试本身):
                // 只有 error 串的话,泵与 UI 都无从把「快捷」位翻成 failed 档,机主看到的
                // 就只是回执闪一下、字段条永远写「未创建」(requirement 5 的断链处)。
                Err(f) => {
                    let reason = f.reason();
                    Reply(serde_json::json!({
                        "error": reason,
                        "shortcut_state": "failed",
                        "shortcut_reason": reason,
                    }))
                }
            }
        }),
        "open_repo" => Some(match crate::host_view::repo_url_of(spec) {
            None => Reply::err(format!("{} 未声明上游仓库地址，无从打开", spec.id)),
            Some(url) => match bg_win32::shell::open_url(&url) {
                Ok(()) => Reply::ok(&serde_json::json!({
                    "ok": true,
                    "url": url,
                    "confirmed": false,
                    "message": "已请求用默认浏览器打开仓库页面（无法确认页面出现）",
                })),
                Err(e) => Reply::err(format!("打开仓库页面失败：{e}")),
            },
        }),
        // ── 导入本机已装副本(D52 批 B;引擎件在 [`crate::importctl`])──
        // 宾语是**源目录**不是版本号:版本是导入的**产出**,所以这条不走
        // `version_or_refuse`(那会把"选哪一版"的语义塞给一个还没有版本的动作)。
        // 顺序判据都在 importctl 里(先开单再守卫、运行中零创建、重解析点拒、自我导入拒);
        // 这里只补装配根该说的两句:没有宾语、以及读不出落位根时不许动手。
        "import_local" => {
            let Some(src) = args
                .get("path")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            else {
                return Some(Reply::err(format!(
                    "{} 导入必须指名本机原件目录(args.path)——不给宾语就不导入,更不会替你猜一个目录",
                    spec.name_cn
                )));
            };
            let out = crate::importctl::import(
                core,
                &crate::importctl::ImportRequest {
                    module_id: spec.id,
                    source: std::path::PathBuf::from(src),
                },
            );
            // 拒/败档由 payload 自带 `ok:false` + `refused` 标签(话术单源 importctl),
            // 这里不再另起一份 Reply::err —— 两条出口写同一事实就是档案 #2 那一族。
            Some(Reply::ok(&out.payload(spec)))
        }
        "set_active" => {
            let Some(_permit) = HostedPermit::acquire(core, spec.id) else {
                return Some(busy_note(spec.name_cn));
            };
            // **不回落当前版本**(判据 = `ToolAction::scope`,见 `requires_version`)。
            Some(match version_or_refuse(spec, "set_active", args, tree) {
                Err(r) => r,
                Ok(v) => match tree.set_active(&v) {
                    Ok(()) => {
                        // 生效版本换了 = install_dir 换人 = 整棵版本子树的观测作废
                        crate::sizes::invalidate(&tree.module_dir());
                        // 话术逐字照 hanxi `frontend/src/adapters/managedCommon.ts:63`
                        Reply::ok(&serde_json::json!({
                            "ok": true,
                            "active": v,
                            "message": format!("已将 {v} 设为使用版本"),
                        }))
                    }
                    Err(e) => Reply::err(format!("设定使用版本失败：{e}")),
                },
            })
        }
        "uninstall" => {
            let Some(_permit) = HostedPermit::acquire(core, spec.id) else {
                return Some(busy_note(spec.name_cn));
            };
            // 同上:删目录是破坏性动作,没指名版本就没有执行资格。
            // UI 侧的卸载入口是版本行那颗钮(走 `HostedCommand::Uninstall{version}` +
            // 二段确认,见 pump 的 typed_hosted_call),这条动作通道只补"调用方自己带了
            // 版本"的情形,不再替调用方猜一个版本去删。
            Some(match version_or_refuse(spec, "uninstall", args, tree) {
                Err(r) => r,
                Ok(v) => {
                    // 失效点在 hosted_uninstall 内部(两条入口共用一处,不分叉)
                    hosted_uninstall(core, tree, spec, &v).await
                }
            })
        }
        // ── 消息窗命令钮(截图 / 贴图 / 打开设置面板;D25)──
        // 上面的分支都是"引擎自己就能做完"的动词;走到这里的,去问方言层
        // 「这条动词是不是你的 WM_COMMAND 命令」([`win_command_of`],判据 = messenger 档
        // + 方言 `commands.table`,装配根零 id 名单)。认得 → [`win_command_flow`] 真投递;
        // 不认得 → None,原样落方言层拒语。
        // 为什么排在最后:同一动词两边都有实现时,引擎面优先(目录/账本类动作的判据
        // 在装配根,不在方言),这条顺序与上面的能力位闸门合起来才是"点了会走到实现"。
        _ => {
            // `?` 而不是 `let...else { return None }`:两种写法都是"这条动词不归引擎管"
            let cmd = win_command_of(core, spec, method).await?;
            // 动词能走到这里 ⟹ `serviceable` 已过 ⟹ 它一定在动作表里;
            // 取不到也只当"不归我管"拒手(动作表被并发改短是不可能路径),不 panic。
            let action = spec.actions.iter().find(|a| a.id == method)?;
            Some(win_command_flow(core, exe_dir, spec, action, cmd).await)
        }
    }
}

/// 包渠道形态的**动作通道**分叉(`Command::Module` 这条路,与 `dispatch_hosted` 的
/// 类型化命令共用同一批编排函数,判据不分叉)。
///
/// 只有四个动词有实现;其余一律 `None` = 不归引擎管,原样落方言层拒语(宁拒不假)。
async fn hosted_action_package(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    method: &str,
    args: &serde_json::Value,
) -> Option<Reply> {
    match method {
        // 「打开目录」在这条形态指**安装包缓存根**:部署面在
        // `C:\Program Files\WindowsApps`(系统地盘,红线只读,也压根不该给用户当"安装目录"开),
        // 而 `versions/nanazip/<ver>/` 这种落位目录**不存在**。指缓存根才是用户能自己去查的那一处。
        "open_dir" => {
            // `spawn_blocking` 要 'static:克隆 Arc 进闭包(缓存视图在 blocking 线程现造,
            // 与 `local_facts` 同一形制 —— 不在 async worker 上做磁盘/外壳调用)
            let core = core.clone();
            Some(
                tokio::task::spawn_blocking(move || {
                    crate::pkgchan::open_cache_dir(
                        &*crate::pkgchan::system_packages(spec, core.versions_root.clone()),
                        crate::pkgchan::system_reveal(),
                    )
                })
                .await
                .unwrap_or_else(|e| Reply::err(format!("打开缓存目录任务崩溃:{e}"))),
            )
        }
        // 包渠道没有"当前使用版本"指针:真相是包注册。拒,并说清为什么(见 pkgchan 文档)。
        "set_active" => Some(crate::pkgchan::refuse_set_active(spec)),
        "uninstall" => {
            let Some(_permit) = HostedPermit::acquire(core, spec.id) else {
                return Some(busy_note(spec.name_cn));
            };
            // 无宾语不猜:空版本直接进 `pkgchan::uninstall`,它按"必须指名版本"拒
            let version = arg_version(args).unwrap_or_default();
            Some(hosted_uninstall_package(core, tree, spec, &version).await)
        }
        "packages.remove_cache" => {
            let Some(_permit) = HostedPermit::acquire(core, spec.id) else {
                return Some(busy_note(spec.name_cn));
            };
            let version = arg_version(args).unwrap_or_default();
            Some(hosted_remove_cache_package(core, tree, spec, &version).await)
        }
        _ => None,
    }
}

/// 动作参数里的版本号(版本表行钮带 `{"version": "0.14.0"}`)。
/// **只认 version 一个键**:别把目录路径当版本号使 —— 未识别的形态一律 None。
/// 拿不到版本**不再回落到当前使用版本**(2026-12-04 定因修复):行级动作
/// (`ToolAction::scope == Version`)缺参数走 `version_or_refuse` 明确拒绝 ——
/// 回落会把"点了没变化"说成"已完成",属假成功(见 `ActionScope` 头注)。
fn arg_version(args: &serde_json::Value) -> Option<String> {
    args.get("version")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// 目录揭示动作的回执话术(纯函数,给单测钉字面用 —— 执行侧一旦调 `open_path`
/// 就会真开资源管理器窗口,任务书 §0 明令不许在验证里发生)。
fn reveal_message(what: &str) -> String {
    format!("已请求打开{what}（无法确认窗口出现）")
}

/// 「打开目录」两兄弟的共用体。
///
/// 判据顺序即纪律:路径拿不到 → 指名缺什么;路径在场但目录不存在 → 拒
/// (**不得拿不存在的目录撞 explorer**,同 `host_view::expand_config_dir` 的
/// 「不得拿半截路径撞 explorer」与 bootstrap `Command::OpenDataDir` 的
/// 「只传存在的目录」两条既有裁决;hanxi 侧同口径:`windows.RevealDir`
/// 「非空与目录存在性校验及中文报错内置」,`airsnip/service.go:364-367`);
/// 都过了才交给外壳,且回执只说"已请求"。
fn reveal_dir(what: &str, dir: Option<std::path::PathBuf>, missing: &str) -> Reply {
    let Some(dir) = dir else {
        return Reply::err(missing);
    };
    if !dir.is_dir() {
        return Reply::err(format!("{what}目录不存在：{}", dir.display()));
    }
    match bg_win32::shell::open_path(&dir) {
        Ok(()) => Reply::ok(&serde_json::json!({
            "ok": true,
            "dir": dir.to_string_lossy(),
            // confirmed=false 是给 UI/后续消费点的机器可读位:百工没有"窗口真出现了"的证据
            "confirmed": false,
            "message": reveal_message(what),
        })),
        Err(e) => Reply::err(format!("打开{what}失败：{e}")),
    }
}

/// 「这个模块的实例现在算什么」:`(status 档, pid)`。
///
/// 判据顺序(总览与强杀**共用**,不许两处各抄一遍):
/// 1. 先看共享 Guard 表 —— 百工自起的实例必须报 `running`(临时新造 Guard 会把自有
///    进程误判 external,那是 §23 那条"不代关机主自己开的程序"的反面);
/// 2. 表里没有才现造探测器探外部实例(避开 Guard 的 TTL 缓存,与 `hosted_uninstall`
///    的前置探测同一形制);
/// 3. `Lifecycle::Unknown` 与探活失败都折进 §2.1 的 `unconfirmed` —— **"无法确认"不是
///    "没在跑"**,误报 absent 会诱导用户在进程活着时卸载(§3-T-B)。
///
/// 没有落位目录(`exe_dir = None`)= 未安装 → `("absent", None)`:这是事实,不是探活失败。
///
/// `pub(crate)` 是**判据单源**的要求:常驻状态轮询([`crate::pump::observe_round`])必须
/// 与总览/强杀读同一个"这个模块的实例现在算什么",另写一份探活 = 徽标与动作对象能漂到
/// 两个人身上(档案 #2/#29 同族)。
pub(crate) async fn instance_probe(
    core: &Arc<Core>,
    spec: &'static bg_artifact::spec::Spec,
    exe_dir: Option<std::path::PathBuf>,
) -> (String, Option<u32>) {
    // 包渠道形态(MSIX)**零托管进程**(`nanazip::KILL_CHANNEL = None`),没有可探的对象,
    // 所以在这里就分叉给 `unmanaged`。绝不能落到下面那档 `exe_dir=None → absent`:
    // 状态词表里 `absent` = 「还没安装」,对一个已注册的系统包就是说谎;而总览与常驻轮询
    // 共用这一条判据(单源要求见本函数头注),漏一处就是"徽标每 5 秒自己说没装"。
    if crate::pkgchan::is_package_channel(spec) {
        return (crate::pkgchan::STATUS_UNMANAGED.to_string(), None);
    }
    let Some(dir) = exe_dir else {
        return ("absent".to_string(), None);
    };
    let existing = core
        .guards
        .lock()
        .unwrap()
        .get(spec.id)
        .and_then(|g| g.pid())
        .filter(|p| bg_win32::process::is_alive(*p));
    if let Some(p) = existing {
        return ("running".to_string(), Some(p));
    }
    let mut g = bg_process::Guard::new(spec.id.into(), dir, spec.process.clone());
    match g.probe().await {
        Ok(st) => (
            match st.lifecycle {
                bg_process::Lifecycle::Unknown => "unconfirmed".to_string(),
                other => format!("{other:?}").to_lowercase(),
            },
            st.pid,
        ),
        Err(e) => {
            tracing::warn!(%e, "实例探活失败:按 unconfirmed 下发");
            ("unconfirmed".to_string(), None)
        }
    }
}

/// 「**结束外部实例**」的两步协议(任务书 §1-2:没探测过就没法调用)。
///
/// 引擎的 `terminate_external` 收的是 `probe()` 出来的 `TargetInfo`,而它**没有
/// `Deserialize`** —— 身份令牌天生不能过 serde 边界。所以两步都在装配根做,令牌
/// 暂存在 `Core::kill_tokens`(见 lib.rs 那段注释):
/// - `{"stage":"probe"}`:只读探测 → 确认框载荷 + 令牌入库(覆盖旧的);
/// - `{"stage":"confirm","mode":"graceful"|"immediate","remember":bool}`:
///   **取走**令牌(一次性)→ 交引擎执行 → 完整回执。没有令牌就拒手,不猜 pid。
///
/// 目标 pid **只从 [`instance_probe`] 现算**,绝不采纳 UI 传上来的 pid:界面可以陈旧,
/// 也可以被别的调用方伪造,而"机主点名要结束的是这个模块的外部实例"才是这件事的
/// 宾语。状态不是 `external`(百工自有实例 / 没在跑 / 判不了)就一句话说明并收手 ——
/// 自有实例的出口是「停止」,那是另一条通道(`Guard::stop`,§23 立场原样保留)。
async fn terminate_flow(
    core: &Arc<Core>,
    spec: &'static bg_artifact::spec::Spec,
    exe_dir: Option<std::path::PathBuf>,
    args: &serde_json::Value,
) -> Reply {
    use bg_win32::terminate::TerminateMode;
    let stage = args.get("stage").and_then(|v| v.as_str()).unwrap_or("");
    // 机主取消:身份票作废。留着 = 下一次可以跳过确认框直接动手(任务书 §2 的红线)
    if stage == "cancel" {
        core.kill_tokens.lock().unwrap().remove(spec.id);
        return Reply::ok(&serde_json::json!({ "ok": true, "stage": "cancel" }));
    }
    let (status, pid) = instance_probe(core, spec, exe_dir).await;
    if stage == "probe" {
        return match pid.filter(|_| status == "external") {
            Some(pid) => match bg_process::terminate::probe(pid) {
                Ok(info) => {
                    // 令牌入库:确认那一步要用它(同一模块重复探测 = 覆盖,不留旧身份)
                    core.kill_tokens
                        .lock()
                        .unwrap()
                        .insert(spec.id.to_string(), info.clone());
                    let mut v = crate::host_view::terminate_probe(&info);
                    v["ok"] = serde_json::json!(true);
                    Reply(v)
                }
                // Err = 根本没探测到身份(不弹框、也不可能有令牌),话术按五档各说
                Err(e) => Reply::ok(&serde_json::json!({
                    "ok": false,
                    "stage": "probe",
                    "tone": 1,
                    "message": crate::host_view::terminate_error_text(&e),
                })),
            },
            // 外部实例不在场:没什么可结束的(按钮本不该在场,这里是执行侧的第二道闸)
            None => Reply::ok(&serde_json::json!({
                "ok": false,
                "stage": "probe",
                "tone": 0,
                "message": format!(
                    "现在没有可结束的 {} 外部实例(状态:{})。百工什么都没做 —— 按「刷新」把状态读新。",
                    spec.name_cn, status
                ),
            })),
        };
    }
    if stage != "confirm" {
        return Reply::ok(&serde_json::json!({
            "ok": false, "stage": "terminate", "tone": 1,
            "message": format!("结束外部实例只认 probe / confirm 两个阶段,收到的是「{stage}」——已中止,什么都没动。"),
        }));
    }
    // 宽限档由界面那颗钮决定:**Immediate 必须是显式选择**,默认档先礼后兵(§2 红线)
    let mode = match args.get("mode").and_then(|v| v.as_str()) {
        Some("immediate") => TerminateMode::Immediate,
        other => {
            if other != Some("graceful") {
                tracing::warn!(?other, "terminate confirm 档收到未知 mode:回落先礼后兵");
            }
            TerminateMode::GracefulThenForce {
                grace_ms: bg_win32::terminate::DEFAULT_GRACE_MS,
            }
        }
    };
    let Some(token) = core.kill_tokens.lock().unwrap().remove(spec.id) else {
        return Reply::ok(&serde_json::json!({
            "ok": false, "stage": "terminate", "tone": 1,
            "message": "没有先探测身份就没有动手的资格（确认流程已失效或从未开始）。按「刷新」重新扫描后再试。",
        }));
    };
    // 引擎这一步会真等宽限(最多 DEFAULT_GRACE_MS)再决定是否 TerminateProcess:
    // **绝不能在 dispatch 线程上干等**,照 observe_sizes 的 spawn_blocking 形制交出去。
    let actor = crate::host_view::TERMINATE_ACTOR;
    let outcome = tokio::task::spawn_blocking(move || {
        let report = bg_process::terminate::terminate_external(&token, mode, actor);
        // 令牌要随回执一起回来(话术里的路径/进程名只有它有)
        (token, report)
    })
    .await;
    let (info, result) = match outcome {
        Ok(pair) => pair,
        Err(e) => {
            tracing::warn!(%e, "强杀任务未落地");
            return Reply::ok(&serde_json::json!({
                "ok": false, "stage": "terminate", "tone": 1,
                "message": format!("结束动作没落地（执行线程被打断：{e}）。这台机器上百工没有完成它，请按「刷新」看现在的事实。"),
            }));
        }
    };
    let (mut text, mut tone, skipped_grace) = match result {
        Ok(report) => {
            let (t, tone) = crate::host_view::terminate_receipt(&info, &report);
            // 是否走了强杀分支、宽限有没有被跳过,与上屏的句子**同一次判定**
            // (判据 = 回执的 mode/stage/posted_windows,不取 `info.top_windows`,
            //  理由见 `host_view::terminate_policy`)
            let (policy, skipped_grace) = crate::host_view::terminate_policy(&info, &report);
            (format!("{t}\n{policy}。"), tone, skipped_grace)
        }
        // Err = 根本没动手(名单拒 / 身份不足 / 无权限 / PID 复用)——没动手就谈不上跳过宽限
        Err(e) => (crate::host_view::terminate_error_text(&e), 1, false),
    };
    // 「以后这个模块不再问」:只在机主**勾了并且真的动手了**之后落盘(§2 表格第三行)
    if args.get("remember").and_then(|v| v.as_bool()) == Some(true) {
        match crate::settings::set_terminate_no_ask(&core.state_root, Some(spec.id), true) {
            Ok(()) => text.push_str(&format!(
                "\n已记住：以后 {} 不再弹这个确认框（设置页「外部实例强杀」一组可恢复）。",
                spec.name_cn
            )),
            Err(e) => {
                tone = tone.max(1);
                text.push_str(&format!("\n但「不再问」没写进设置，下次仍会问：{e}"));
            }
        }
    }
    Reply::ok(&serde_json::json!({
        "ok": tone != 1,
        "stage": "terminate",
        "tone": tone,
        "message": text,
        "skipped_grace": skipped_grace,
    }))
}

/// 命令钮回执会按实例状态取 `ToolAction::title_for` 的话术;这一位是**流程能产出的状态集**
/// (状态词表,不是动作 id 名单 —— 名单是本轮明令不许再立第三份的东西)。
/// 词形与总览下发的 `status` 同源:判据 = [`instance_probe`] 的返回域 +
/// `host_view::capabilities` 消费的状态键(`pump::apply_overview` 也读同一份词)。
/// **`starting` 不在内**:`bg_process::Lifecycle` 没有"启动中"这一档(只有
/// absent/stopped/running/external/unknown),在途拒绝走 [`busy_note`] 的通用句 ——
/// 拿"启动中"去描述一次并发的卸载,是把话术表当成真的状态源(档案 #32 的镜像)。
pub const COMMAND_STATES: &[&str] = &["absent", "stopped", "running", "external", "unconfirmed"];

/// 「这一档算不算有实例在场」—— 判据单源:总览的 `is_running` 与泵的版本行圆点重算
/// 必须用同一个谓词(此前这两处各写一遍匹配串就是档案 #2 的漂移形状)。
/// `unconfirmed` 刻意不在内:判不了不等于在场,拿它点亮"在跑"就是假成功。
pub fn instance_present(status: &str) -> bool {
    matches!(status, "running" | "external" | "starting")
}

/// 投递之后等"可对账窗"出现的上限。**`airsnip.overlay`(截图)与 `airsnip.settings`(设置)
/// 共用这一位**——同一趟复探逻辑、同一个等待时长,不给某个动词单开一档(口径分裂的源头)。
/// 取 3s 的出处:`docs/refactor/UI-AIRSNIP.md:87`「投递 → `wait_for_class(proof, 3s)`;无判据动作如实标注」
/// 与 `:102`(T6 验收点)「3s 未出现报未响应」;hanxi 侧同类等待是 2s
/// (`airsnip/instance/instance.go:32-38` 的 `settingsFocusWait`/`overlayWait`,包级变量,
/// 生产值 2s,那边注释给了实证依据:热键到画面 124ms)。取文档档 3s:冷启动后消息循环刚起、
/// 面板首帧更慢,宁可多等一秒再对用户说"没出现"——**两家的差别只在容忍度,不在判据形状**。
const COMMAND_PROOF_WAIT_MS: u32 = 3000;

/// 一条已接线的消息窗命令。**数据全在方言层,装配根零命令 id**:
/// - `id` = WM_COMMAND 的 wparam(airsnip 40001/40002/40003,
///   出处 hanxi `airsnip/commands_windows.go` + 上游 `src/app/mod.rs` 的 IDM_*);
/// - `proof_window` = 方言给出的复探类名。**拿不拿去复探不由这里决定**,
///   判据是 spec 的 `ToolAction::proof_class`(见 [`win_command_flow`]):
///   方言层只知道"有没有这么个窗",能不能算送达是声明面的事;
/// - `focus_window` = 确认后该唤到前台的窗类名(方言层的窗口事实,airsnip 只有 settings
///   有:hanxi `airsnip/service.go:509`「focused 仅对 settings 有意义:截图/贴图本就没有
///   "可聚焦主窗"概念」)。`None` = 这一颗**不做置前**,回执也不提"任务栏"。
struct WinCommand {
    id: u32,
    proof_window: Option<String>,
    focus_window: Option<String>,
}

/// 这条动词是不是本模块的"消息窗命令钮"?两条判据都是数据,没有 id 名单:
/// 1. `spec.process.messenger == WinCommand` —— [`bg_artifact::spec::Messenger::WinCommand`]
///    的头注就把这条轴指给方言:「airsnip/snipaste 类"模拟托盘菜单点击"协议,命令 ID 表在模块方言」;
/// 2. 方言层的 `commands.table` 认得这个动词(键 = spec 动作 id,同一个词形两边共用,
///    漂移由 `crates/bg-modules/src/airsnip/mod.rs` 的 `command_table_agrees_with_spec_actions` 钉住)。
///
/// 任一不过 → `None`:原样落 [`hosted_action`] 的路由表其余分支或方言层拒语
/// (frpc/openidea/nanazip 三家没有 WinCommand 信使,一次 RPC 都不会多问)。
async fn win_command_of(
    core: &Arc<Core>,
    spec: &'static bg_artifact::spec::Spec,
    method: &str,
) -> Option<WinCommand> {
    if !matches!(
        spec.process.messenger,
        Some(bg_artifact::spec::Messenger::WinCommand)
    ) {
        return None;
    }
    let module = core.registry.get(spec.id)?;
    let table = module
        .rpc("commands.table", serde_json::Value::Null)
        .await
        .ok()?;
    // 命令 ID 为 0 = 不是有效的 wparam(投 0 等于点了一个不存在的菜单项),宁可不接
    let id = table
        .get("ids")?
        .get(method)?
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v != 0)?;
    let proof_window = table
        .get("proof_classes")
        .and_then(|p| p.get(method))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.is_empty());
    // 置前目标是**方言层的窗口事实**,与送达判据分轴(spec 的 proof_class 管"能不能算送达",
    // 这一位管"送达之后该不该把窗唤到眼前")。读法与 proof_classes 同形:缺位/null/空串一律 None。
    let focus_window = table
        .get("focus_windows")
        .and_then(|p| p.get(method))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.is_empty());
    Some(WinCommand {
        id,
        proof_window,
        focus_window,
    })
}

/// 落位目录**判读失败**时命令钮的拒语(其余动词返回 None = 不归引擎管)。
/// 判据仍是 [`win_command_of`] 那两条数据(messenger 档 + 方言表),这里不挂 id 名单。
async fn command_read_refuse(
    core: &Arc<Core>,
    spec: &'static bg_artifact::spec::Spec,
    method: &str,
    err: &str,
) -> Option<Reply> {
    win_command_of(core, spec, method).await.map(|_| {
        Reply::err(format!(
            "落位目录不可判读，无法确定命令要投给哪个实例：{err}"
        ))
    })
}

/// 取该状态在 spec 声明面的话术(**缺键不许回落到 `ToolAction::phrase_for`**):
/// 那条回落会落到 `ProofClass::phrase()` 的「已投递(…)」—— 在"根本没投递"的分支上说
/// 已投递,是把假话写进回执(档案 #32)。缺键就点名缺键:话是假不了,错也查得出来。
pub fn command_state_line(action: &bg_artifact::spec::ToolAction, state: &str) -> String {
    action
        .title_for
        .iter()
        .find(|(k, _)| k == state)
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| {
            tracing::warn!(
                action = action.id.as_str(),
                state,
                "spec 未声明该档分态话术"
            );
            format!(
                "百工没有执行「{}」：spec 未声明 {state} 状态下的话术",
                action.label
            )
        })
}

/// [`command_receipt`] 的入参:投递这一步取到的**事实**,不带任何状态话术。
struct DeliverFacts<'a> {
    /// 方言给出且判据档认可要复探的窗类名;`None` = 这一档无外部事实(`Unprovable`)
    proof: Option<&'a str>,
    wait_ms: u32,
    /// `Guard::send_command` 的返回:只证明消息**入队**,不证明上游做了
    posted: bool,
    /// 投递前该窗就已在场 → 它的在场不能归因于本次点击(归因闸)
    present_before: bool,
    confirmed: bool,
    /// 确认送达后有没有真的把它置前(hanxi `instance.go:218-232` 的 posted/focused 两态)。
    /// **三态**:`None` = 这一颗没有"可聚焦主窗"的概念,压根没试着置前 —— 判据是方言表的
    /// `focus_windows`(hanxi `service.go:509`「focused 仅对 settings 有意义:截图/贴图本就
    /// 没有"可聚焦主窗"概念」),对 overlay 谈"置前/任务栏"是编出来的第二件事;
    /// `Some(true/false)` = 真试过,成了与否。
    brought: Option<bool>,
}

/// 投递结果 → 回执事实句 + 是否算"这一趟有了结论"(**纯函数**:不开窗、不碰进程,
/// 五档字面由 `bootstrap` 的单测逐条钉住)。
///
/// 话术红线(`ProofClass` 头注 + `docs/refactor/UI-AIRSNIP.md:76`):
/// - 无判据的动作只能落在「已投递(无法确认送达)」这一档,句子取自
///   [`bg_artifact::spec::ProofClass::phrase`] 本身,不在这里另抄一份;
/// - 判据未回读之前不许出现"已截图 / 已贴图 / 成功"这类完成时;
/// - 回读到了也只说**看到的事实**(窗在场),不替上游宣布"截图已生成"。
fn command_receipt(name: &str, f: &DeliverFacts<'_>) -> (String, bool) {
    if !f.posted {
        // 出处 hanxi `airsnip/service.go:426-430` 的 uipiAdvice(本仓改说百工自己的主语)
        return (
            format!(
                "命令没有投出去:{name} 的消息窗不在场(实例已退出?),或百工与它的权限等级不同被系统拦截(UIPI 静默丢弃)。百工这边什么都没做。"
            ),
            false,
        );
    }
    let Some(class) = f.proof else {
        // Unprovable 档:话术逐字取判据档本身,不掺任何"上游照办了"的暗示
        return (
            format!(
                "{}，百工没有可回读的外部事实来确认它真的做了(上游没反应时请用它自己的热键或托盘)",
                bg_artifact::spec::ProofClass::Unprovable.phrase()
            ),
            true,
        );
    };
    if f.confirmed {
        let focus = match f.brought {
            // settings 这一支保留 hanxi 的原建议,逐字对 `service.go:521`
            // 「已请求打开 AirSnip 设置面板（未能置前，请在任务栏查看）」——
            // 它真有可聚焦主窗,这句是可执行的下一步(原注 `instance.go:218-232`:
            // 「posted 为真而 focused 为假是合法现状……如实分说,不包装成成功」)。
            Some(false) => "；未能把它置前，请在任务栏查看".to_string(),
            // 置前成功、或这一颗压根没有可聚焦主窗(overlay/pin:hanxi `service.go:509`)——
            // 都不该出现"任务栏"这类指引:对刚冻结全屏的覆盖层说"去任务栏找它的窗",
            // 是替上游编出第二件事(档案 #32 的话术形态)。
            _ => String::new(),
        };
        return (
            format!(
                "已确认送达：{name} 的 {class} 窗口已出现（判据取外部事实，不是消息入队的返回值{focus}）"
            ),
            true,
        );
    }
    if f.present_before {
        return (
            format!(
                "{}（{class} 窗口在投递之前就在场，百工不拿它算作本次点击的证据）",
                bg_artifact::spec::ProofClass::Unprovable.phrase()
            ),
            true,
        );
    }
    (
        format!(
            "命令已入队，但 {}ms 内没有出现 {class} 窗口——无法确认送达（常见原因：实例以管理员运行而百工未提权、上游改版改掉了命令 ID，或窗口被立刻关掉）",
            f.wait_ms
        ),
        false,
    )
}

/// 这条动作**该不该复探窗、复探哪个类名**。判据单源 = spec 的 `proof_class`,
/// **不是方言表里有没有类名**:airsnip 的 `commands.table` 同时给出 overlay/pin/settings
/// 三个类名(hanxi `commands_windows.go:59-61` 的实证事实),但只有 `WindowAppears` 的那两位
/// (shot → `airsnip.overlay`、settings → `airsnip.settings`,判据出处 hanxi
/// `airsnip/instance/prober.go:24-27`)真去复探;`pin` 声明为 `Unprovable`
/// (同文件 `:26-27`「贴图无独立窗可对账」)→ 这里返回 None,执行侧一次 EnumWindows
/// 都不做。反向也成立:声明 WindowAppears 而方言没给类名 → 没有事实可看,同样 None
/// (回执退回"无法确认送达"档,而不是拿一个不存在的窗当证据)。
fn proof_window_for(action: &bg_artifact::spec::ToolAction, cmd: &WinCommand) -> Option<String> {
    (action.proof_class == bg_artifact::spec::ProofClass::WindowAppears)
        .then(|| cmd.proof_window.clone())
        .flatten()
}

/// 命令钮回执的**装配**(纯函数:状态话术 + 投递事实 → 上屏载荷)。
/// 抽出来只为一件事:让"未运行 / 外部在场 / 已停止 / 判不了"这几档的字面**可以在不开窗、
/// 不起进程的前提下被逐档钉住**(离线测试跑不到真投递,见
/// `crates/bg-app/tests/airsnip_commands.rs` 头注的副作用红线)。
/// - `facts = None` → 这一档**根本没投递**(未装 / 状态判不了):只发状态话术,
///   `ok:false`(红档:点了没做事),且绝口不提"已投递";
/// - `facts = Some(f)` → 投过了:状态话术 + [`command_receipt`] 的事实句,
///   红绿由事实句自己说;
/// - `state_changed` = 这一次真的冷启动过实例 → 泵按它重拉总览(判据见
///   [`MUTATING_ACTIONS`] 的 TODO 第 3 条,它不进那份名单);
/// - 载荷里的 `state` 是**这次点击看到的实例档(处置前)**,不是处置后:
///   冷启动成功后它仍写 `stopped`,因为这句话回答的是"我在什么现场做的决定";
///   处置后的事实归总览(由 `state_changed` 触发重拉),不让回执兼职当状态源(档案 #2)。
fn command_payload(
    name: &str,
    action: &bg_artifact::spec::ToolAction,
    state: &str,
    started_now: bool,
    facts: Option<&DeliverFacts<'_>>,
) -> serde_json::Value {
    let line = command_state_line(action, if started_now { "stopped" } else { state });
    let Some(f) = facts else {
        return serde_json::json!({
            "ok": false,
            "state": state,
            "posted": false,
            "confirmed": false,
            "state_changed": false,
            "reason": line,
        });
    };
    let (fact, ok) = command_receipt(name, f);
    let mut v = serde_json::json!({
        "ok": ok,
        "state": state,
        "posted": f.posted,
        "confirmed": f.confirmed,
        "state_changed": started_now,
    });
    // 红档泵读 `reason`、绿档读 `message`(判据在 `pump::apply_event` 的 `module:` 分支),
    // 同一个句子按自己的颜色走对应的键,不让泵去猜。
    v[if ok { "message" } else { "reason" }] = serde_json::json!(format!("{line}\n{fact}"));
    v
}

/// 「截图 / 贴图 / 打开设置面板」这类**消息窗命令钮**的执行面(D25 接线)。
///
/// 接线前的事实:装配根从没调用过 [`bg_process::Guard::send_command`],三颗钮只能拿到
/// 方言层的边界回执 —— 而能力位写的是 Wired,于是"声明有钮、点了必败"。真机侧这条通道
/// 早就验过(`crates/bg-process/tests/airsnip_real.rs` 的 `airsnip_owned_lifecycle`:
/// spawn → hidden 消息窗 → 投 40003 → settings 窗出现 → 优雅停 → 零残留)。
///
/// 五种实例状态各有自己的回应,句子取自 spec 的 `ToolAction::title_for`([`COMMAND_STATES`]
/// 是这里能产出的状态集,装配根不另写状态话术):
/// - `absent` 未装 → 不投递,指名先下载(hanxi 断言口径 `airsnip/service_test.go:409`「必含『下载』」);
/// - `stopped` 装了没跑 → **先冷启动再投递**,一次点击走完(hanxi `service.go:455-466`
///   dispatch 的 stopped/failed 分支 → `ensureRunning` → command;钮面 stopped 档写的就是这句承诺);
/// - `running` 自有实例 → 直投;
/// - `external` 机主自己开的实例在场 → 同样投给"在场那个"(hanxi `instance/instance.go:186-198`
///   `commandTarget()`:自有优先、否则取外部首个;`Messenger` 的头注同口径),但上下游主
///   权限等级不同时消息会被 UIPI 静默丢,所以话术单列一档(hanxi 前端 banner 同形,
///   `frontend/src/adapters/airsnip.ts:187-189`「可继续投去截图/贴图命令」+ 只唤不杀);
/// - `unconfirmed` 判不了 → **什么都不投**。hanxi 在这一档会走"未运行"分支拉起实例,
///   百工不拿拉起赌现场:状态说不清时先让机主刷新(与 `instance_probe` 把 Unknown 折进
///   unconfirmed、不许谎报 absent 的同一条纪律)。
///
/// 送达判据在这里才真正生效:`proof_class == WindowAppears` 才复探窗(shot 等 overlay、
/// settings 等 settings 窗,复探与置前**同一段代码**,类名由方言表给),且加两道归因闸
/// (投递前已在场就不算证据、置前失败另说一档);`Unprovable`(pin)连窗都不去看,
/// 回执停在「已投递(无法确认送达)」档。截图确认的也只是"overlay 窗在场"这个外部事实:
/// 无论哪一档,回执都永远不会出现"已截图 / 已贴图"这类完成时。
async fn win_command_flow(
    core: &Arc<Core>,
    exe_dir: Option<std::path::PathBuf>,
    spec: &'static bg_artifact::spec::Spec,
    action: &bg_artifact::spec::ToolAction,
    cmd: WinCommand,
) -> Reply {
    let undelivered =
        |state: &str| Reply::ok(&command_payload(spec.name_cn, action, state, false, None));
    let Some(dir) = exe_dir else {
        return undelivered("absent");
    };
    // 状态判据与总览/强杀**同一条链**(见 `instance_probe` 头注):界面徽标看到的档位
    // 与这颗钮实际走的分支必须是同一个,否则"徽标说在跑、点击说没在跑"。
    let (state, mut pid) = instance_probe(core, spec, Some(dir.clone())).await;
    if state == "absent" || state == "unconfirmed" {
        // 两档都不投递:未装没有目标,判不了不许拿拉起赌现场(逐条理由见本函数头注)
        return undelivered(&state);
    }
    let mut started_now = false;
    // 共享 Guard 表:自有实例的 pid 只在表里,投给"哪个实例"必须以它为准。
    // 冷启动(stopped 档)要拉的是**当次使用版本**的 exe,所以这里同样走 [`take_guard`]
    // —— 缓存实例的目录不能被上一次操作烧死(缺陷形状见那里的头注)。
    let mut guard = take_guard(&core.guards, spec, &dir);
    if state == "stopped" {
        // 冷启动要独占(hanxi `s.holder.Enter()` 同形,`airsnip/service.go:437-441`):
        // 并发点击在"全局单实例交接"下会多起一个自灭的进程,把表里的 own_pid 指到死 pid 上。
        // 闸只罩**拉起**这一步(出块即释放):投递那一段最长要等 3s 消息窗 + 3s 复探窗,
        // 把它也罩进去等于让一次点击冻结整个模块页(总览/刷新都会被挡)。
        // running/external 两档本来就没什么可独占(纯投递幂等),不占闸 —— 否则页面
        // 自动刷新就能把三颗钮挡在"正在处理其他操作"上。
        let Some(_permit) = HostedPermit::acquire(core, spec.id) else {
            core.guards.lock().unwrap().insert(spec.id.into(), guard);
            return busy_note(spec.name_cn);
        };
        match guard.start().await {
            Ok(p) => {
                started_now = true;
                pid = Some(p);
            }
            // 740(未提权拉起 requireAdministrator)的指引话术引擎已改写(`guard::map_spawn_error`)
            Err(e) => {
                core.guards.lock().unwrap().insert(spec.id.into(), guard);
                return Reply::err(format!("{} 启动失败：{e}", spec.name_cn));
            }
        }
    }
    // 判据档分流(判据单源 = spec 的 `proof_class`,见 `proof_window_for` 头注):
    // shot → `airsnip.overlay`、settings → `airsnip.settings` 走下面同一段复探;
    // pin 落 Unprovable → `proof` 恒 None,连一次 EnumWindows 都不会做
    // (不为拿不准的窗白跑一趟,更不给自己造"看到了别人的窗"的借口)。
    let proof = proof_window_for(action, &cmd);
    // 置前目标 = 方言层的窗口事实(airsnip:只有 settings 有)。它与 `proof` 是**两条轴**:
    // shot 有复探判据(overlay)却不该置前,pin 两样都没有,settings 两样都有。
    // 只在确认到场之后才用得上 —— 从没看见窗就去抢 foreground 权,是拿猜测动手。
    let focus = cmd.focus_window;
    let target = pid.unwrap_or(0); // 0 = 不限属主(bg_win32::window 的 pid=0 即"任一")
    let cmd_id = cmd.id;
    // 投递 + 复探都是 Win32 轮询(`send_command` 内部还要等消息窗在场,最多 3s),
    // **不能占 dispatch 线程**:照 `observe_sizes` / `terminate_flow` 的 spawn_blocking 形制交出去。
    // `proof` 与 `guard` 一起进去、一起回来:回执句子要念出复探的类名,不能在这一趟丢掉。
    let delivered = tokio::task::spawn_blocking(move || {
        let present_before = proof
            .as_deref()
            .is_some_and(|c| !bg_win32::window::windows_by_class(c, Some(target)).is_empty());
        let posted = guard.send_command(cmd_id);
        let mut confirmed = false;
        // None = 这一颗没有可聚焦主窗(方言表没给目标),连一次 foreground 权都不去借
        let mut brought: Option<bool> = None;
        if posted && !present_before {
            let found = proof
                .as_deref()
                .and_then(|c| bg_win32::window::wait_for_class(c, target, COMMAND_PROOF_WAIT_MS));
            if found.is_some() {
                confirmed = true;
                // 置前只对"面板类"窗有意义(hanxi `service.go:509`「focused 仅对 settings
                // 有意义」→ 目标类名走方言表 `focus_windows`);pid 判不了(0)时不去唤,
                // 免得白跑一趟 foreground 权
                if focus.is_some() {
                    brought = Some(target != 0 && bg_win32::window::focus_for_pid(target));
                }
            }
        }
        (guard, proof, posted, present_before, confirmed, brought)
    })
    .await;
    let (guard, proof, posted, present_before, confirmed, brought) = match delivered {
        Ok(v) => v,
        Err(e) => {
            // JoinError 只有两种来路:闭包 panic,或运行时收工(退出编排正在 kill_all_guards)。
            // 这一趟 Guard 随任务一起散场、回不到借用表 —— 与 `with_guard` 把 Guard 跨 await
            // 持在栈上被取消时是同一种暴露,不在这里另造一套回收通道(引擎层 `Guard` 的所有权
            // 在装配根的表里,租约形状见 `HostedPermit` 的注)。回执因此**只说不知道**,
            // 不假装"投递成功",也不假装"实例已死"。
            tracing::warn!(%e, "命令投递任务崩散");
            return Reply::err(format!(
                "投递没有落地（执行线程被打断：{e}）。百工这边不知道它做没做成，请按「刷新」看现在的事实。"
            ));
        }
    };
    core.guards.lock().unwrap().insert(spec.id.into(), guard);
    Reply::ok(&command_payload(
        spec.name_cn,
        action,
        &state,
        started_now,
        Some(&DeliverFacts {
            proof: proof.as_deref(),
            wait_ms: COMMAND_PROOF_WAIT_MS,
            posted,
            present_before,
            confirmed,
            brought,
        }),
    ))
}

/// 总览的**本地轴**采集结果:两种形态(解包 / 包渠道)共用同一个形状,
/// 下游代码因此不需要再分叉一次(分叉只发生在 `dispatch_hosted` 那一处)。
///
/// 为什么是结构体而不是六元组:元组注解会被 clippy `type_complexity` 拒,
/// 而更重要的是这六个位各有语义(`installed` 与 `current` 是两个概念 —— 前者是账本,
/// 后者是"正在使用的那一个"),结构体字段名就是这层区分本身。
struct LocalAxis {
    installed: Vec<String>,
    installed_error: Option<String>,
    current: Option<String>,
    status: String,
    pid: Option<u32>,
    exe_dir: Option<std::path::PathBuf>,
}

async fn hosted_overview(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    package: Option<crate::pkgchan::Facts>,
) -> Reply {
    // ── 本地轴两档(分叉点唯一在 `dispatch_hosted`,判据 = install_channel.proof())──
    //  · 解包形态:已装 = versions/ 账本 meta;当前版本 = active 指针(失效回落最新已装);
    //    实例档 = [`instance_probe`] 现探。
    //  · 包渠道形态(MSIX):已装 = **包注册查询**;当前版本 = 在册版本(没有 active 指针);
    //    实例档 = `unmanaged`(零托管进程);缓存轴另有一列 —— 缓存与注册是**两条独立命**
    //    (§9 三态;拿缓存当已装必然说谎)。
    // 话术与缓存清单在 move 进本地轴之前先抄出来(下发 JSON 要用,不重读第二遍系统)。
    let package_view: Option<(String, Vec<String>, Option<String>)> = package
        .as_ref()
        .map(|f| (f.phrase.clone(), f.cached.clone(), f.cached_error.clone()));
    // 通道分离(§1-6:hanxi 只有 Snipaste 方言视图有,百工通用化):本地账本读败
    // 不再整页失败,installed/installed_error 各走各的,远端与实例状态照常下发。
    let axis = match package {
        Some(f) => LocalAxis {
            installed: f.installed.clone(),
            // 两轴各自失败各自报:注册查询失败与缓存读失败不能互相顶掉
            installed_error: f.installed_error.clone().or_else(|| {
                f.cached_error
                    .clone()
                    .map(|e| format!("注册轴正常,缓存轴:{e}"))
            }),
            current: f.current.clone(),
            status: f.status.to_string(),
            pid: None,
            exe_dir: None,
        },
        None => {
            // 一次读、一次报:错误档与空账本是两种事实(空 = 没装过,不是读不出)
            let (metas, installed_error): (Vec<bg_artifact::tree::Meta>, Option<String>) =
                match tree.list() {
                    Ok(v) => (v, None),
                    Err(e) => {
                        tracing::warn!(%e, "本地账本读取失败(不拖累远端通道)");
                        (Vec::new(), Some(e.to_string()))
                    }
                };
            // 当前**使用**版本:active 指针优先、失效回落最新已装(tree.rs::resolve_current,
            // 判据照 hanxi airsnip service.go:600-616)。红点判据仍按"已装里最好的版本"算,
            // 那是另一个概念(radar.rs:105「切 active 不重判是上游设计」),两处不许互相串。
            let current = tree
                .current_version()
                .ok()
                .flatten()
                .or_else(|| metas.first().map(|m| m.version.clone()));
            // 实例状态:有落位才探(零副作用)。判据链单源在 [`instance_probe`] —— 总览与
            // 「结束外部实例」共用它(两处各写一遍 = 「界面看到的 pid」与「后端动的 pid」
            // 能漂到两个人身上,档案 #2/#29 同族)。
            // 落位根在总览里要用三次(探活目标 / install_dir 下发 / 安装目录体积),先绑出来
            let mut exe_dir: Option<std::path::PathBuf> = None;
            let (status, pid) = match tree.current_exe_dir() {
                Ok(dir) => {
                    exe_dir = dir.clone();
                    instance_probe(core, spec, dir).await
                }
                // 连目录枚举都失败(账本通道之外的 IO 故障):同样不许谎报 absent。
                Err(e) => {
                    tracing::warn!(%e, "落位目录不可判读:按 unconfirmed 下发");
                    ("unconfirmed".to_string(), None)
                }
            };
            LocalAxis {
                installed: metas.into_iter().map(|m| m.version).collect(),
                installed_error,
                current,
                status,
                pid,
                exe_dir,
            }
        }
    };
    let LocalAxis {
        installed,
        installed_error,
        current: current_version,
        status,
        pid,
        exe_dir,
    } = axis;
    let running = instance_present(&status);
    let (mut remote, remote_error, update): (
        Vec<serde_json::Value>,
        Option<String>,
        Option<serde_json::Value>,
    ) = if matches!(spec.source, bg_artifact::spec::Source::None) {
        // 无版本面模块(piik/douzy 型):远端本来就无从可取,不报"不可达"假错
        (Vec::new(), None, None)
    } else {
        match fetch::releases(&spec.source).await {
            Ok(list) => {
                // 下限闸先过列表层:低于下限的行不进版本表、也不参与红点
                // (hanxi piik remote.go:44-47,261-263「宁拒不猜」——装了也起不来的
                // 版本说成"可用更新"= 谎报;红点判据与表同源,一处收口不分叉)。
                let list = fetch::gate_releases(spec, list);
                // 红点判据随总览一起出:每次刷新都重算,装完不会残留(hanxi #149 同类坑)
                let installed_raw: Vec<String> = installed.clone();
                let verdict = crate::radar::pick_update(
                    spec,
                    crate::radar::best_installed(spec, &installed_raw).as_deref(),
                    &list,
                )
                .map(|h| serde_json::json!({ "from": h.from, "to": h.to, "pre": h.pre }));
                // **「已装」这一位的对账口径**(缺口 3 的第二个现场):
                // 包渠道的已装真相来自包注册(`Get-AppxPackage` 回四段版本),
                // 而版本表的行版本是上游 tag(translucenttb 是两段 `2026.4`)⇒
                // 两侧必须过形制归一对账,否则**已装了也永远不打勾**。
                // 解包形态照旧字符串全等(目录版本 = 账本版本,同域,零变化)。
                let pkg_channel = crate::pkgchan::is_package_channel(spec);
                let same = |a: &str, b: &str| {
                    if pkg_channel {
                        crate::pkgchan::version_matches(a, b)
                    } else {
                        a == b
                    }
                };
                (
                    list.iter()
                        .take(15)
                        .map(|r| {
                            crate::host_view::release_row(
                                spec,
                                r,
                                installed_raw.iter().any(|v| same(v, &r.version)),
                                current_version
                                    .as_deref()
                                    .is_some_and(|c| same(c, r.version.as_str())),
                                running,
                            )
                        })
                        .collect(),
                    None,
                    verdict,
                )
            }
            // 远端故障单独报告,本地已装列表仍然可用。
            Err(e) => {
                tracing::warn!(%e, "remote list unreachable");
                (Vec::new(), Some(e.to_string()), None)
            }
        }
    };
    // 本机装了但远端列表没有的那一版要补一行(包渠道同理:注册回四段、
    // 远端行是 tag 两段 ⇒ 不补归一就会给同一版开出两行,已装那行反倒不打勾)。
    let pkg_form = crate::pkgchan::is_package_channel(spec);
    for local in &installed {
        let covered = remote.iter().any(|r| {
            r["version"].as_str().is_some_and(|v| {
                if pkg_form {
                    crate::pkgchan::version_matches(local, v)
                } else {
                    local == v
                }
            })
        });
        if !covered {
            remote.push(crate::host_view::local_row(
                spec,
                local,
                current_version.as_deref() == Some(local.as_str()),
                running,
            ));
        }
    }
    let caps = crate::host_view::capabilities(spec, &core.data_root);
    // ── 存储可观测性(TASKS-STORAGE §2 A/B/D)─────────────────────────────
    // 数据目录路径 = 已下发的 config_dir(同一真相源,不另发展开逻辑、不新发 data_dir 键)
    let data_dir = caps["config_dir"].as_str().map(std::path::PathBuf::from);
    let (install_stat, data_stat) = observe_sizes(exe_dir.clone(), data_dir).await;
    // ── 「快捷」这一组的观测也走能力位(2026-12-04,与渲染/执行面同一判据)──
    // 模块没声明 `create_shortcut`(airsnip 已撤下)就不去碰机主桌面:每次总览一趟
    // SHGetFolderPathW + `.lnk` 存在性 + COM 回读,是为一组根本不会渲染的字段白做的 IO,
    // 而且"读到 airsnip 用户手工建的 .lnk 就报『已创建』"本身也不是百工建的东西。
    // 不适用 ≠ 未创建:三个键一起 null,由 host_view::storage 保证成组缺席。
    let shortcut = if crate::host_view::serviceable(spec, "create_shortcut") {
        Some(crate::shortcut::overview(
            &core.state_root,
            spec,
            exe_dir.as_deref(),
        ))
    } else {
        None
    };
    let shortcut_view = shortcut.as_ref().map(|s| s.view());
    let storage = crate::host_view::storage(&crate::host_view::StorageObs {
        install_dir: exe_dir.as_deref(),
        install: install_stat.as_ref(),
        data: data_stat.as_ref(),
        shortcut: shortcut_view
            .as_ref()
            .map(|(state, reason, target)| (*state, reason.as_deref(), target.as_deref())),
    });
    Reply::ok(&serde_json::json!({
        "module": spec.id,
        "releases": remote,
        "installed": installed.iter().map(|i| i.as_str()).collect::<Vec<_>>(),
        // ── 包渠道专属三键(解包形态整组 null/缺位,UI 按"空不渲染"隐去)──
        // `manages_process` 是启停/唤窗钮的总闸:包渠道零托管进程 → 启停**整块拿掉**,
        // 不是灰掉(灰掉=还能点,点了只能拿拒语,那是把未接线摆成可用)。
        "manages_process": spec.install_channel.hosts_process(),
        "package_channel": package_view.is_some(),
        // 三态话术单源在方言(`nanazip::PackageStatus::phrase`),这里只搬运不改字
        "package_phrase": package_view.as_ref().map(|p| p.0.as_str()).unwrap_or(""),
        "package_cached": package_view.as_ref().map(|p| p.1.clone()).unwrap_or_default(),
        "package_cached_error": package_view.as_ref().and_then(|p| p.2.clone()),
        // 装卸链接没接线 → 版本行那颗钮整件缺席(判据单源 host_view::install_chain_wired)
        "install_wired": crate::host_view::install_chain_wired(spec),
        // 分通道错误(§2.1):本地/远端互不拖累
        "installed_error": installed_error,
        "remote_error": remote_error,
        // 有新版则 {"from","to","pre"};无新版/未装/远端故障 = null(不谎报)
        "update": update,
        "status": status,
        "pid": pid,
        // uptime:GetProcessTimes(pid) 起先,Guard 自记时刻仅在句柄打不开/无 pid 时兜底,
        // 都拿不到发 null。顺序不能反:自有实例刚退出、探针改报 external pid 的那一拍,
        // pid 与 Guard 自记时刻属于两个不同进程,自记优先会算出别人的运行时长。
        "uptime_secs": crate::host_view::uptime_secs(
            pid.map(u64::from),
            core.guards
                .lock()
                .unwrap()
                .get(spec.id)
                .and_then(|guard| guard.launched_at()),
        ),
        // Spec 能力面(T-C 落地即流入;记号展开在装配根,见 host_view)
        "config_dir": caps["config_dir"],
        "repo_url": caps["repo_url"],
        // 仓库地址的显示分段(同一值派生,复制/打开仍用 repo_url;判据见 host_view::repo_display)
        "repo_host": caps["repo_host"],
        "repo_slug": caps["repo_slug"],
        "has_main_window": caps["has_main_window"],
        "has_stdout_log": caps["has_stdout_log"],
        // 共享数据目录的附注(§3.6):判据在 spec,句子单源在 host_view::SHARED_DATA_NOTE
        "data_dir_shared": caps["data_dir_shared"],
        "data_dir_note": caps["data_dir_note"],
        "actions": caps["actions"],
        // 存储可观测性:install_dir/install_*/data_*/shortcut_*(键清单与 null 口径见
        // crate::host_view::storage 的头注;拿不到一律 null,不许编)
        "install_dir": storage["install_dir"],
        "install_bytes": storage["install_bytes"],
        "install_files": storage["install_files"],
        "install_partial": storage["install_partial"],
        "install_size_text": storage["install_size_text"],
        "data_bytes": storage["data_bytes"],
        "data_files": storage["data_files"],
        "data_partial": storage["data_partial"],
        "data_size_text": storage["data_size_text"],
        "shortcut_state": storage["shortcut_state"],
        "shortcut_reason": storage["shortcut_reason"],
        "shortcut_target": storage["shortcut_target"],
    }))
}

/// 体积采集:新鲜值命中缓存直接回,否则**在 blocking 线程上扫**。
///
/// - 为什么不每次总览都扫:见 [`crate::sizes`] 头注(百工的总览是"每个动作后自动重拉",
///   不是低频定时器;照 hanxi 每次 list 都扫 = 每次点击一趟全盘 walk)。
/// - 为什么一次 blocking 扫两个目录:少一次调度,且保证同一次总览的两个数出自同一时刻
///   (否则"安装目录 1.2 GB / 数据目录 3 MB"可能跨在两次不同状态上)。
/// - blocking 任务 join 失败(panic/取消)→ 两个都 null:宁缺勿假。
async fn observe_sizes(
    install: Option<std::path::PathBuf>,
    data: Option<std::path::PathBuf>,
) -> (
    Option<bg_kernel::dirstats::DirStat>,
    Option<bg_kernel::dirstats::DirStat>,
) {
    if install.is_none() && data.is_none() {
        return (None, None);
    }
    match tokio::task::spawn_blocking(move || {
        (
            crate::sizes::observe(install.as_deref()),
            crate::sizes::observe(data.as_deref()),
        )
    })
    .await
    {
        Ok(pair) => pair,
        Err(e) => {
            tracing::warn!(%e, "体积扫描未落地:按 null 下发");
            (None, None)
        }
    }
}

async fn hosted_uninstall(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    version: &str,
) -> Reply {
    let own_running = core
        .guards
        .lock()
        .unwrap()
        .get(spec.id)
        .and_then(|guard| guard.pid())
        .is_some_and(bg_win32::process::is_alive);
    if own_running {
        return Reply::err("实例正在运行，请先停止后再卸载");
    }
    let dir = match tree.current_exe_dir() {
        Ok(dir) => dir,
        Err(e) => return Reply::err(e),
    };
    if let Some(dir) = dir {
        // 新建探测器避开 Guard 的 TTL 缓存，同名/消息窗外部实例也必须先停。
        let mut probe = bg_process::Guard::new(spec.id.into(), dir, spec.process.clone());
        match probe.probe().await {
            Ok(state)
                if matches!(
                    state.lifecycle,
                    bg_process::Lifecycle::Running | bg_process::Lifecycle::External
                ) =>
            {
                return Reply::err("检测到运行中的外部实例，请先手动停止后再卸载");
            }
            Ok(_) => {}
            Err(e) => return Reply::err(format!("无法确认实例已停止，取消卸载：{e}")),
        }
    }
    match tree.uninstall(version) {
        Ok(()) => {
            // 目录已消失:不清就会在重装同版本时端出卸载前那个旧数(失效点唯一,
            // 覆盖 Hosted::Uninstall 与动作表 uninstall 两条入口)
            crate::sizes::invalidate(&tree.module_dir());
            Reply::ok(&serde_json::json!({ "uninstalled": version }))
        }
        Err(e) => Reply::err(e),
    }
}

async fn hosted_install(
    core: &Arc<Core>,
    request_id: u64,
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    version: Option<String>,
) -> Reply {
    // D33:取消位**在函数入口就登记**,不是等到下载前才登记。差别是实打实的:
    // `fetch::releases` 一次往返就要几百毫秒~几秒,晚登记期间用户点「取消」会打到
    // 一张空表上(命令面回"没有在跑的安装",而界面上明明正在转圈)—— 那正是这条
    // 判据要禁的假回执。`Ticket` 的 Drop 负责摘牌,所以后面每一条出口都不必各自清理。
    let ticket = crate::installctl::begin(spec.id);
    let cancel_dl = ticket.cancel.clone();
    let cancel = ticket.cancel.clone();
    // 远端列表拿之前先查一次位:被取消就不白白跑一次 API 往返
    if cancel.is_cancelled() {
        return Reply::err(format!(
            "{}安装 {want_placeholder}(未开始下载)",
            bg_artifact::Error::CANCELLED_PREFIX,
            want_placeholder = version.as_deref().unwrap_or("最新")
        ));
    }
    let list = match fetch::releases(&spec.source).await {
        // 下限闸在列表层出局(hanxi piik remote.go:44-47,261-263),选择链与
        // ListRemote/Overview/radar 四处同走 fetch::gate_releases,判据单源。
        Ok(l) => fetch::gate_releases(spec, l),
        Err(e) => return Reply::err(e),
    };
    // 在闸版本给明确错话,而不是让它落到"无匹配资产"被误读成 pattern 问题
    // (出局原因要说得出,spec.rs::min_version 批注③)。
    // **如实边界**:闸只拦"远端选择链"——已装版本的 Start 链、导入本地链不查下限,
    // 照 hanxi 缺口原样保留(importlocal.go:26-35、service.go:726-746,别顺手补硬闸)。
    if let Some(v) = version.as_deref().filter(|v| spec.below_min_version(v)) {
        return Reply::err(format!(
            "版本 {v} 低于托管下限 {},已出局于可装列表(宁拒不猜,hanxi piik remote.go:44-47)",
            spec.min_version.as_deref().unwrap_or_default()
        ));
    }
    let want_ver = match version.or_else(|| list.first().map(|r| r.version.clone())) {
        Some(v) => v,
        None => return Reply::err("远端无可用版本"),
    };
    // D45:引擎定出来的版本号回灌给界面。「装最新」档提交时界面手里没有版本号,版本行就标不出
    // 「下载中」,那颗取消钮(只在标了「下载中」的行上画)也就没地方按 —— 取消本身按模块走
    // `Command::CancelInstall`,缺的从来只是"哪一行在动"。这条离散事实**只发一次、发在下载之前**:
    // 泵按 request_id 认单,迟到的旧事件不改新单的标行。
    core.router.emit(Event::InstallTarget {
        request_id,
        module: spec.id.to_string(),
        version: want_ver.clone(),
    });
    let asset = list
        .iter()
        .find(|r| r.version == want_ver)
        .and_then(|r| spec.asset.pick(&r.assets, &want_ver))
        .cloned();
    let asset = match asset {
        Some(a) => a,
        None => {
            return Reply::err(format!(
                "无匹配资产: pattern={:?} version={want_ver}",
                spec.asset.pattern()
            ))
        }
    };

    // 下载 → 临时文件(进度事件走 buffered 环形通道;blocking 内不跨 await)
    let tmp_dir = core.versions_root.join(".downloads");
    if let Err(e) = std::fs::create_dir_all(&tmp_dir) {
        return Reply::err(format!("下载目录: {e}"));
    }
    // 半件名**按目标定形**(`模块__版本__资产名`),不带 request_id(B8 重启续传的判据):
    // 引擎侧的指纹账 `.resume.json` 是跟着 dest 走的,名字每次请求都换 = 重启后再也认领
    // 不上自己的半件,续传就只剩"同一单内重试"这一半。
    // 撞名风险为什么不存在:`Core::hosted_inflight` 保证同模块同时只有一单,
    // `installctl::begin` 又会在覆盖前把残位置成取消(见 installctl.rs 头注),
    // 跨模块则有 `spec.id` 前缀 —— 三条都成立,稳定名字才是安全的。
    // 分隔符用 `__`:semver 里不会出现连续下划线,资产名也不会,前缀判定才不会被
    // "1.0.0-beta" 这种带连字符的版本号骗到。
    let target_prefix = format!("{}__{}__", spec.id, want_ver);
    let tmp = tmp_dir.join(format!("{target_prefix}{}", asset.name));
    // 换版本 = 旧账作废:本模块**别的版本**留下的半件与指纹当场清掉,
    // `.downloads/` 不许无限长(引擎只管自己那一份,跨版本的账只有装配根认得)。
    sweep_other_versions(&tmp_dir, spec.id, &target_prefix);
    // B8 磁盘预检:探针归 bg-win32(层方向),数值由装配根注进引擎;探不到 → `None` →
    // 跳过预检(引擎刻意不猜"够"也不猜"不够")。下载段需求 = 包 + 展开:事务链上包与
    // 解出件同时在盘,只按包体积放行就会白下一趟。
    let free = bg_win32::volume::free_bytes(&tmp_dir).ok();
    let disk = fetch::DiskBudget::for_download(free, asset.size.unwrap_or(0));
    let opts = fetch::DownloadOpts {
        disk,
        ..Default::default()
    };
    let router = core.router.clone();
    let module = spec.id.to_string();
    let url = asset.browser.clone().unwrap_or_else(|| asset.url.clone());
    let sha = asset.digest.clone();
    let name = asset.name.clone();
    let tmp2 = tmp.clone();
    let dl = tokio::task::spawn_blocking(move || {
        fetch::download_blocking(
            &url,
            sha.as_deref(),
            &tmp2,
            &cancel_dl,
            &opts,
            |done, total| {
                router.emit_buffered(Event::Progress {
                    request_id,
                    task: format!("{module}:install"),
                    module: module.clone(),
                    done,
                    total,
                    desc: format!("下载 {name}"),
                });
            },
        )
    })
    .await;
    let dl = match dl {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e),
        Err(e) => Err(bg_artifact::Error::Tx(format!("blocking join: {e}"))),
    };
    if let Err(e) = dl {
        // 取消与磁盘预检拒不是故障(D33 验收:界面回到可操作、且不误报故障)。档位单源在
        // `bg_artifact::Error` 定义处,这里只做话术映射。引擎已在每个失败出口删掉 `.part`/
        // 半成品,所以这里不再补 remove_file —— 补了就等于承认内核会留残留(它不会)。
        return Reply::err(match &e {
            bg_artifact::Error::Cancelled => {
                format!("{}安装 {want_ver}", bg_artifact::Error::CANCELLED_PREFIX)
            }
            other => format!("下载失败: {other}"),
        });
    }

    // 事务落位:按 `InstallChannel` 分形态,四条通路同一套账本口径。
    // 解包形态直接交给引擎 `Tree::install`(staging→锚点→rename);MSI / NSIS / 裸 EXE
    // 三条形态经装配根的 `install_by_channel` 走 bg-win32 通道,落位与记账复用同一段
    // 事务(见本节头注),所以「已装」与「当前版本」在四个形态上是同一份事实。
    let placed = match &spec.install_channel {
        InstallChannel::PortableZip(_) => tree
            .install(&tmp, &want_ver, asset.digest.as_deref(), &cancel, disk)
            .map(|dir| Placed {
                dir,
                exe: PathBuf::from(&spec.process.exe),
            }),
        _ => install_by_channel(
            tree,
            spec,
            &tmp,
            &want_ver,
            asset.digest.as_deref(),
            &asset.name,
            &cancel,
            disk,
            win32_installer(),
        ),
    };
    let dest = match placed {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Reply::err(match &e {
                bg_artifact::Error::Cancelled => format!(
                    "{}安装 {want_ver}(解包/落位段)",
                    bg_artifact::Error::CANCELLED_PREFIX
                ),
                other => format!("落位失败: {other}"),
            });
        }
    };
    let _ = std::fs::remove_file(&tmp);
    // 体积缓存失效(§2 A.2):新落位目录出现了,"装在哪/多大"的下一次读数必须是新的。
    // 精确到 dest 再带整棵模块子树:切版本后 current_exe_dir 可能指回旧目录,
    // 旧目录的观测也可能因这次安装的元数据变化而失真(active.txt 落盘动了 module_dir)。
    crate::sizes::invalidate(&dest.dir);
    crate::sizes::invalidate(&tree.module_dir());
    tracing::info!(
        module = spec.id,
        version = %want_ver,
        channel = spec.install_channel.label(),
        exe = %dest.dir.join(&dest.exe).display(),
        "installed"
    );
    Reply::ok(&serde_json::json!({
        "installed": want_ver,
        "dir": dest.dir.to_string_lossy(),
        // 账本里那条 exe 的盘上真名(与 meta.json 同源,UI 与诊断照这一份说)
        "exe": dest.exe.to_string_lossy(),
    }))
}

// ══ 包渠道(MSIX)的装卸半步:装配段(网络 + 下载)+ 编排段(pkgchan)══════════
//
// 分工(与 `install_by_channel` 那一节的形态分叉同构,但**账本不同**):包渠道零落位目录、
// 零 `meta.json` 版本账,已装真相是包注册,所以这里**不进 Tree 的事务**,只借它的目录名
// 做体积失效。判据(装后回查、渠道红线、档位话术)全部在 `crate::pkgchan`,本节的三条
// 装配段负责网络那半:候选闸 → 受理闸(先闸后花钱)→ 下原包 → 交编排段。

/// 包渠道安装链。顺序刻意是 **候选闸 → 渠道红线 → 下载**:
/// 机主机器上的 NanaZip 就是商店版(D36 实测 `SignatureKind=Store`),`Add-AppxPackage`
/// 顶上去会动到他日用的那份 —— 先拒掉才谈得上"一分钱流量都不消耗"
/// (顺序判据同 B8 磁盘预检:不足时开链前就拒)。
async fn hosted_install_package(
    core: &Arc<Core>,
    request_id: u64,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    version: Option<String>,
) -> Reply {
    // D33:取消位在入口就登记(远端一次往返要几百毫秒~几秒,晚登记期间点「取消」
    // 会打到一张空表上,那正是这条判据要禁的假回执)
    let ticket = crate::installctl::begin(spec.id);
    let cancel = ticket.cancel.clone();
    let ops = crate::pkgchan::system_packages(spec, core.versions_root.clone());
    let want_label = version.as_deref().unwrap_or("最新").to_string();
    if cancel.is_cancelled() {
        return Reply::err(format!(
            "{}安装 {want_label}(未开始下载)",
            bg_artifact::Error::CANCELLED_PREFIX
        ));
    }
    let list = match fetch::releases(&spec.source).await {
        Ok(l) => l,
        Err(e) => return Reply::err(e),
    };
    // 入列闸按**方言分派**(`pkgchan::package_dialect`):非 Draft ∧ 非 Prerelease ∧
    // 本家 tag 形状 ∧ 本家精确名 ∧ GitHub sha256 合规(第一家的四段/`NanaZip_` 与
    // 第二家的年份两段/`bundle.msixbundle` 各按本家闸,不再一律拿第一家那把尺去量)。
    let candidates = match crate::pkgchan::gate_candidates(spec, &list) {
        Ok(c) => c,
        Err(e) => return Reply::err(e),
    };
    let cand = match version.as_deref() {
        Some(v) => match candidates.iter().find(|c| c.version == v).cloned() {
            Some(c) => Some(c),
            None => {
                // 指名那一版被闸掉 ⇒ 说清是哪一重挡的。**不许"退而装最新"**:那是换宾语
                let why = list
                    .iter()
                    .find(|r| r.version == v || r.tag == v)
                    .map(|r| crate::pkgchan::rejection_note(spec, r))
                    .unwrap_or_else(|| "远端列表里没有这一版".to_string());
                return Reply::err(format!("{} 版本 {v} 不可装:{why}", spec.name_cn));
            }
        },
        None => candidates.first().cloned(),
    };
    let Some(cand) = cand else {
        return Reply::err(format!(
            "{} 远端没有可装的 stable 版本(候选全被本家入列闸挡下:{})",
            spec.name_cn,
            crate::pkgchan::gate_phrase(spec)
        ));
    };
    let url = list
        .iter()
        .find(|r| r.version == cand.version || r.tag == cand.version)
        .and_then(|r| r.assets.iter().find(|a| a.name == cand.asset))
        .and_then(|a| {
            a.browser
                .clone()
                .filter(|b| !b.trim().is_empty())
                .or_else(|| Some(a.url.clone()))
        })
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    // D45:引擎定出来的版本号回灌给界面(「装最新」档提交时界面手里没有版本号,
    // 版本行标不出「下载中」也就没有那颗取消钮)
    core.router.emit(Event::InstallTarget {
        request_id,
        module: spec.id.to_string(),
        version: cand.version.clone(),
    });
    // 受理闸(§4.6 双闸的第一道;编排段里还有部署前竞态复查询那一读)
    match crate::pkgchan::preflight_install(spec, &*ops, &cand.version) {
        Err(r) => return r,
        Ok(crate::pkgchan::Preflight::Already {
            version,
            package_full_name,
        }) => {
            return crate::pkgchan::already_installed_reply(
                spec,
                &crate::pkgchan::cache_root_of(&*ops),
                &version,
                &package_full_name,
            )
        }
        Ok(crate::pkgchan::Preflight::Proceed) => {}
    }
    let Some(url) = url else {
        return Reply::err(format!(
            "{} {} 的可下载直链取不到(候选有资产名却没有 url,不拿猜出来的地址去下载)",
            spec.name_cn, cand.version
        ));
    };
    let dir = core.versions_root.join(".downloads").join(spec.id);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return Reply::err(format!("下载目录: {e}"));
    }
    // 落盘名必须是资产原名:引擎 `PackageCache::commit` 的精确名闸读的就是文件名。
    // 精确名按**本家 spec 形制**派生(第一家 `NanaZip_<tag>.msixbundle`、第二家恒定
    // `bundle.msixbundle`;hanxi remote.go:172-178 / msix.go:36-40)。派生不出名 =
    // spec 的资产形制写坏了 ⇒ 当场拒,不许拿别家的文件名去撞自己的名闸。
    // 便携通道那套 `模块__版本__资产名` 前缀对包渠道无意义 —— 它不进 versions/<module>/<ver> 落位。
    let name = match crate::pkgchan::expected_asset_name(spec, &cand.version) {
        Some(n) => n,
        None => {
            return Reply::err(format!(
                "{} 的资产形制派生不出精确名(pattern {:?}),不下载",
                spec.name_cn,
                spec.asset.pattern()
            ))
        }
    };
    let dest = dir.join(&name);
    sweep_package_scratch(&dir, &name);
    // 磁盘预检(同 B8):包渠道只缓存原包、不解包落位,但预算仍按"包 + 落位"算,
    // 宁可保守 —— 部署栈自己还要在 WindowsApps 里放一份展开件(装配根看不到那本账)
    let free = bg_win32::volume::free_bytes(&dir).ok();
    let disk = fetch::DiskBudget::for_download(free, cand.size.unwrap_or(0));
    let opts = fetch::DownloadOpts {
        disk,
        ..Default::default()
    };
    let router = core.router.clone();
    let module = spec.id.to_string();
    let cancel_dl = cancel.clone();
    let sha = cand.sha256.clone();
    let tmp = dest.clone();
    let size_hint = cand.size;
    let dl = tokio::task::spawn_blocking(move || {
        fetch::download_blocking(
            &url,
            Some(sha.as_str()),
            &tmp,
            &cancel_dl,
            &opts,
            |done, total| {
                router.emit_buffered(Event::Progress {
                    request_id,
                    task: format!("{module}:install"),
                    module: module.clone(),
                    done,
                    total,
                    desc: format!("下载 {name}"),
                });
            },
        )
    })
    .await;
    let dl = match dl {
        Ok(r) => r,
        Err(e) => Err(bg_artifact::Error::Tx(format!("blocking join: {e}"))),
    };
    let expect_size = match size_hint {
        // 上游声明值优先(信任根的第一半);没声明就按落盘实测 —— 引擎的 size 闸
        // 退化成"与下载器一致",而 sha256 仍是硬闸。**不许拿 0 去比**:那会把"上游
        // 没填 size 字段"说成"下载坏了",是档案 #32 那一族假账。
        Some(0) | None => std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
        Some(n) => n,
    };
    if let Err(e) = dl {
        let _ = std::fs::remove_file(&dest);
        return Reply::err(match &e {
            bg_artifact::Error::Cancelled => format!(
                "{}安装 {}(未写入缓存)",
                bg_artifact::Error::CANCELLED_PREFIX,
                cand.version
            ),
            other => format!("下载失败: {other}"),
        });
    }
    // 编排段:缓存提交(原样,不改写不重打包)→ 部署 → **装后回查包注册**
    let ops2 = ops.clone();
    let cancel2 = cancel.clone();
    let ver = cand.version.clone();
    let sha2 = cand.sha256.clone();
    let dest2 = dest.clone();
    let ran = tokio::task::spawn_blocking(move || {
        crate::pkgchan::install_from_bundle(
            spec,
            &*ops2,
            &ver,
            &dest2,
            expect_size,
            &sha2,
            &cancel2,
        )
    })
    .await;
    // 缓存层已经把原包**复制**进可信缓存(原子提交),下载位到此无用;失败路径同样删,
    // 免得每装失败一次就在 `.downloads` 里留一份几百 MB 的裸包
    let _ = std::fs::remove_file(&dest);
    let reply = match ran {
        Ok(r) => r,
        Err(e) => Reply::err(format!("安装任务崩溃:{e}")),
    };
    if !reply.is_err() {
        crate::sizes::invalidate(&tree.module_dir());
    }
    reply
}

/// 包渠道卸载:**仅回收当前用户的包注册**,缓存保留(hanxi `service.go:166,348`)。
/// 回执必须点名缓存路径 —— 判据与话术单源在 `pkgchan::uninstall`,这里只跑线程形状。
async fn hosted_uninstall_package(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    version: &str,
) -> Reply {
    let ops = crate::pkgchan::system_packages(spec, core.versions_root.clone());
    let want = version.to_string();
    let ran =
        tokio::task::spawn_blocking(move || crate::pkgchan::uninstall(spec, &*ops, &want)).await;
    let reply = match ran {
        Ok(r) => r,
        Err(e) => Reply::err(format!("卸载任务崩溃:{e}")),
    };
    // 注册轴变了(缓存没变),总览与徽标都要重读;体积账只在缓存真被删过时才作废,
    // 这里统一失效一次:卸载后 WindowsApps 那份展开件消失,是机主看得见的磁盘事实
    crate::sizes::invalidate(&tree.module_dir());
    reply
}

/// 包渠道**删缓存**:第四个动词,与卸载互不代做(红线)。
/// 只删 `versions/<module>/packages/<ver>/`,**不碰包注册** —— 这条链上没有查询/注销调用。
async fn hosted_remove_cache_package(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    version: &str,
) -> Reply {
    let ops = crate::pkgchan::system_packages(spec, core.versions_root.clone());
    let want = version.to_string();
    let ran =
        tokio::task::spawn_blocking(move || crate::pkgchan::remove_cache(spec, &*ops, &want)).await;
    let reply = match ran {
        Ok(r) => r,
        Err(e) => Reply::err(format!("删缓存任务崩溃:{e}")),
    };
    // 改了磁盘事实(MUTATING_ACTIONS 已登记 `packages.remove_cache`):缓存目录变小,
    // 失效点唯一在这里,两条入口(类型化命令 / 动作通道)共用
    if !reply.is_err() {
        crate::sizes::invalidate(&tree.module_dir());
    }
    reply
}

// 入列被拒的人话原因**不在这里**了:闸的分派与档位翻面收在 `pkgchan::rejection_note`
// (同一条 `package_dialect` 分派出来的候选集与拒语才可能同源;留在装配根这一侧
// 就等于把"哪一家的闸"抄第二遍 —— 档案 #2)。

/// 包渠道下载位的**同版本外**残件清理:`.downloads/<module>/` 下只留本次目标那一个文件名。
/// 与 [`sweep_other_versions`] 同一判据(引擎只管自己那一份,跨版本的账只有装配根认得),
/// 但包渠道的落盘名是资产原名(B8 续传按 dest 记账,名字稳定才可认领)。
fn sweep_package_scratch(dir: &std::path::Path, keep: &str) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy() == keep {
            continue;
        }
        let p = e.path();
        // `.part` / `.resume.json` 半件账同样清:它们跟着 dest 走,版本换了就是废账
        let _ = if p.is_dir() {
            std::fs::remove_dir_all(&p)
        } else {
            std::fs::remove_file(&p)
        };
    }
}

// ══ 非解包形态的安装通路(MSI 管理提取 / NSIS 静默 / 裸 EXE 交付)═════════════
//
// 判据本体在 `bg_win32::{msiexec, nsis}`(定形 argv、原始命令行 `/S /D=`、退出码分族、
// HKCU 外部安装卫兵),本节只做**装配**:选通道 → 过闸 → 让通道把件写进中转目录 →
// 复用同一段事务(锚点剥壳 + 必含件自检 + 提升为正式版本目录 + 写 `meta.json`)落账。
//
// 账本口径与解包通路**同一份**是这里的硬要求:同一个 `bg_artifact::tree::Meta` 类型、
// 同一条目录命名规则、同一个 journal 事务、同一条「取消即零残留」纪律,所以版本表
// (`installed_dirs`)、「当前版本」(`current_version`)与磁盘事实在四个形态上不会各说各话。
// `Tree::install` 的形态分支按 `AssetRule` 写死在引擎里(非 zip 直接拒),而 bg-artifact
// 不在本任务边界内 —— 需要主会话收口的三处私有件在 [`LEDGER_FILE`]、[`version_dir_name`]、
// [`meta_now_utc`] 的注里各点名一次。

/// 一次落位的结果:正式版本目录 + 账本里那条 exe 的**相对路径**(盘上真名,大小写以磁盘为准)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub dir: PathBuf,
    pub exe: PathBuf,
}

/// 账本档名。与 `bg_artifact::tree::Tree::install` 写的、`dir_meta` 读的是**同一个文件**;
/// 那份是引擎里的私有字面量(树.rs:193/:297),引不到,故在本节单源一次给三条通路共用。
const LEDGER_FILE: &str = "meta.json";

/// PE 魔数(交付件「是可执行体,不是 HTML 错误页/截断残片」的最低断言)。
/// 判据:hanxi `douzy/version/downloader.go:159-167` `verifyPEMagic`。
const PE_MAGIC: [u8; 2] = *b"MZ";

/// 非解包通道的**外部动作接缝**。
///
/// 为什么只有这三件事可注入:真跑一次 msiexec / 真跑一次 NSIS 安装器 / 真读一次 HKCU,
/// 都在本机留下测试清不掉的痕迹(红线:不许真机装卸任何在册软件)。与
/// `pkgchan::PackageProbe`、`msiexec::Runner` 同一条纪律 —— **参数构造口留在真代码里跑**
/// (argv 与命令行的形状是判据本体),只掐掉「起进程 / 读注册表」那一下。
pub trait InstallerExec: Send + Sync {
    /// MSI `/a` 管理提取:定形 argv → 等客户端返回 → 轮询等载荷落位 → 布局自检;
    /// 返回**含目标 exe 的 payload 目录**(平铺复制归装配根,见 `msiexec` 模块头注的边界)。
    fn msi_extract(
        &self,
        msi: &Path,
        stage: &Path,
        exe: &str,
    ) -> std::result::Result<PathBuf, bg_win32::msiexec::MsiError>;
    /// NSIS 静默安装:`"<installer>" /S /D=<target>` 原始命令行;非零退出/超时 → Err
    /// (`NsisError::Exit` 的 Display 自带 [`bg_win32::nsis::decode_exit`] 的分族话术)。
    fn nsis_install(
        &self,
        installer: &Path,
        target: &Path,
    ) -> std::result::Result<(), bg_win32::nsis::NsisError>;
    /// 读 HKCU 卸载表条目(**只读**,外部安装卫兵的唯一取数口)。
    ///
    /// 注入的是「表内容」而不是「卫兵结论」:判定与折报告仍走
    /// `bg_win32::nsis::guard_report`(其内核是 `guard_scan_entries`),所以
    /// 「同名装在托管根之外 ⇒ 拒装」这条判据在离线测试里验的是真判定代码,
    /// 而不是假档直接吐一个结论来自证。
    fn uninstall_entries(
        &self,
    ) -> std::result::Result<Vec<bg_win32::nsis::UninstallEntry>, bg_win32::nsis::NsisError>;
}

/// 生产档:直连 bg-win32 的真通道。
pub struct Win32Installer;

impl InstallerExec for Win32Installer {
    fn msi_extract(
        &self,
        msi: &Path,
        stage: &Path,
        exe: &str,
    ) -> std::result::Result<PathBuf, bg_win32::msiexec::MsiError> {
        let runner: bg_win32::msiexec::Runner = &bg_win32::msiexec::run_msiexec;
        bg_win32::msiexec::extract_with(
            msi,
            stage,
            exe,
            bg_win32::msiexec::PayloadWait::default(),
            runner,
        )
    }

    fn nsis_install(
        &self,
        installer: &Path,
        target: &Path,
    ) -> std::result::Result<(), bg_win32::nsis::NsisError> {
        bg_win32::nsis::run_silent(installer, target)
    }

    fn uninstall_entries(
        &self,
    ) -> std::result::Result<Vec<bg_win32::nsis::UninstallEntry>, bg_win32::nsis::NsisError> {
        bg_win32::nsis::uninstall_entries()
    }
}

/// 生产档的唯一取用口(与 `pkgchan::system_probe` 同形:通道无内部状态,不必常驻)。
pub fn win32_installer() -> &'static dyn InstallerExec {
    &Win32Installer
}

/// 执行段跑完之后再次遇到取消位时的处置(机主裁决:**不可取消段不得伪报取消**)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AfterExec {
    /// 这一段的副作用全在中转目录里(`msiexec /a` 免提权、不写注册表;复制只动托管根):
    /// 收手 = 真取消、零残留,提升前那个 `cancel.check()` 照停。
    Abandon,
    /// 安装器已经写过 HKCU 卸载表、建过程序目录与快捷方式:回退不了。此时说「已取消」
    /// 就是把"半套外部副作用已经落下"报成"什么都没发生"(档案 #17/#18 那一类假账),
    /// 所以落位照做完、账照记,回执按**实际结果**给,只留一条 warn 说明取消位落在哪一段。
    CommitAnyway,
}

/// **已下载并校验过的安装包 → 按 `InstallChannel` 落位 + 写账本**(解包形态不进这里)。
///
/// 返回的 `Placed.dir` 与 `Tree::install` 的返回值同义(版本目录本体),`Placed.exe` 与
/// `meta.json` 里那条同源,所以装配根后面的体积失效、日志与回执都只认这一份事实。
#[allow(clippy::too_many_arguments)]
pub fn install_by_channel(
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    package: &Path,
    version: &str,
    digest: Option<&str>,
    asset_name: &str,
    cancel: &bg_artifact::Cancel,
    disk: fetch::DiskBudget,
    exec: &dyn InstallerExec,
) -> bg_artifact::Result<Placed> {
    // 摘要闸先于一切落盘动作(与 `Tree::install` 同位):下载链已经核过,这一道兜住旁路进来的
    // 包(本地/将来别的来源),坏包不配进事务,也不配被记账成"已装"。
    if let Some(want) = digest {
        fetch::verify_file_digest(package, want)?;
    }
    // 提权档一律先出局:`requires_elevation` 说的是**安装期**要不要 UAC,百工不代跑提权安装
    // (MSI `/i` 的 perMachine 与 perMachine 型 NSIS 都属此档),先把"做不了"说清,
    // 而不是放一个子进程去撞弹窗、再把结果当成装好了。
    if spec.install_channel.requires_elevation() {
        return Err(bg_artifact::Error::Tx(format!(
            "{}通道安装期需要提权(UAC),百工不代跑提权安装 —— 未接线",
            spec.install_channel.label()
        )));
    }
    match &spec.install_channel {
        // AdminExtract 与 recordly 型 NSIS 的已装真相都必须是目录锚点:本通路写的就是
        // 「托管目录里有锚点」这份账,声明成别的真相(注册表/ProductCode)说明账本口径
        // 与 spec 不符,按猜的口径落账就是谎报。
        InstallChannel::Msi(ch) if ch.flow == MsiFlow::AdminExtract => {
            require_dir_anchor(spec)?;
            install_msi(tree, spec, package, version, digest, cancel, disk, exec)
        }
        InstallChannel::Msi(ch) => Err(bg_artifact::Error::Tx(format!(
            "MSI 静默安装(flow={:?})未接线:要提权通路、ProductCode 记账与 `/x` 卸载面(M-C 实证后再开)",
            ch.flow
        ))),
        InstallChannel::Nsis(ch) => {
            require_dir_anchor(spec)?;
            install_nsis(tree, spec, ch, package, version, digest, cancel, disk, exec)
        }
        InstallChannel::InstallerLaunch(ch) => {
            install_bare_exe(tree, spec, ch, package, version, digest, asset_name, cancel, disk)
        }
        // MSIX 的已装真相是包注册,与本节的目录账本无对应物;装卸链待 D35 批准,
        // 这里绝不"顺手"按解包形态把它记成已装(红线:NanaZip 不能被碰)。
        InstallChannel::Msix(_) => Err(bg_artifact::Error::Tx(
            "MSIX 包渠道不走目录落位:经 packagecache 缓存通道 + apppackage 系统部署(装卸待批准)"
                .into(),
        )),
        InstallChannel::PortableZip(_) => Err(bg_artifact::Error::Tx(
            "解包便携形态请走 Tree::install,不经本通路".into(),
        )),
    }
}

/// 已装真相必须是目录锚点(见 [`install_by_channel`] 的分支注)。
fn require_dir_anchor(spec: &bg_artifact::spec::Spec) -> bg_artifact::Result<()> {
    if spec.install_channel.proof() == bg_artifact::spec::InstalledProof::DirAnchor {
        Ok(())
    } else {
        Err(bg_artifact::Error::Tx(format!(
            "{}通道声明的已装真相是「非目录锚点」,本通路只会写目录锚点账本 —— 宁拒不猜",
            spec.install_channel.label()
        )))
    }
}

#[allow(clippy::too_many_arguments)]
fn install_msi(
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    package: &Path,
    version: &str,
    digest: Option<&str>,
    cancel: &bg_artifact::Cancel,
    disk: fetch::DiskBudget,
    exec: &dyn InstallerExec,
) -> bg_artifact::Result<Placed> {
    cancel.check()?;
    // B8 磁盘预检复用引擎实现(同一把尺子,不重造):提取段要的是「展开后」那份体积。
    disk.check(&tree.module_dir(), fetch::Stage::Unpack)?;
    let exe = spec.process.exe.as_str();
    if exe.trim().is_empty() {
        return Err(bg_artifact::Error::Tx(
            "MSI 管理提取要按 spec.process.exe 定位载荷,当前为空 —— 宁拒不猜".into(),
        ));
    }
    let scratch = channel_scratch(tree, spec, version, "msi")?;
    // msiexec 的 TARGETDIR:hanxi 用系统临时目录,百工把中转留在托管根内
    // (同一块盘 = 预检读数与写入同卷;退出时整体回收,不往系统 temp 扔垃圾)。
    let image = bg_win32::msiexec::create_stage_dir(&scratch, "img_")
        .map_err(|e| bg_artifact::Error::Tx(format!("建 MSI 映像中转目录失败: {e}")))?;
    require_within(&tree.root, &image)?;
    let staging = scratch.join("payload");
    place_via_channel(
        tree,
        spec,
        version,
        digest,
        cancel,
        &scratch,
        &staging,
        AfterExec::Abandon,
        &[exe],
        |staging| {
            // 起进程前的最后一道位:此刻只多了两个空目录,收手就是零残留真取消。
            cancel.check()?;
            let payload = exec
                .msi_extract(package, &image, exe)
                .map_err(|e| bg_artifact::Error::Tx(format!("MSI 管理提取失败: {e}")))?;
            // 平铺复制(hanxi `copyTree` 的归属位在装配根:payload 目录内容直接成为落位根)
            copy_tree_children(&payload, staging)?;
            let _ = std::fs::remove_dir_all(&image);
            Ok(())
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn install_nsis(
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    ch: &bg_artifact::spec::Nsis,
    package: &Path,
    version: &str,
    digest: Option<&str>,
    cancel: &bg_artifact::Cancel,
    disk: fetch::DiskBudget,
    exec: &dyn InstallerExec,
) -> bg_artifact::Result<Placed> {
    cancel.check()?;
    disk.check(&tree.module_dir(), fetch::Stage::Unpack)?;
    // 静默参数形状的单源在 bg-win32(两个常量拼出来的那一种),spec 声明成别的就拒装:
    // 按声明去拼一条没实证的命令行 = 拿机主的机器试错。
    let shape = format!(
        "{} {}",
        bg_win32::nsis::SILENT_FLAG,
        bg_win32::nsis::DIR_PREFIX
    );
    let declared = ch.silent_args.trim();
    if !declared.is_empty() && declared != shape {
        return Err(bg_artifact::Error::Tx(format!(
            "NSIS 静默参数声明为 {declared:?},与引擎实证的 {shape:?} 形状不符 —— 拒绝按没实证的命令行装机"
        )));
    }
    // 外部安装卫兵:命中同名**非托管**安装就拒。判据在 bg-win32(只读 HKCU、只信确定证据),
    // 这里只决定"拦不拦":electron-builder oneClick 会按 InstallLocation 静默卸掉上一个
    // 同名安装,连带抹掉用户自装那份是红线。
    if !ch.guard_display_name.is_empty() {
        let report = bg_win32::nsis::guard_report(
            exec.uninstall_entries(),
            &ch.guard_display_name,
            &tree.module_dir(),
        );
        if let Some(foreign) = &report.foreign {
            return Err(bg_artifact::Error::Tx(format!(
                "检测到同名外部安装:{} 装在 {}(卸载表键 {});静默安装会连带卸掉它 —— 请先自行卸载那一份再装托管版",
                ch.guard_display_name,
                foreign.location.display(),
                foreign.subkey
            )));
        }
        if !report.readable {
            tracing::warn!(
                module = spec.id,
                "HKCU 卸载表读不到:卫兵按 hanxi 口径放行(只拦确定证据,不把环境问题说成外部安装)"
            );
        }
    }
    let exe_hints: Vec<&str> = [&spec.process.exe[..], &spec.layout.anchor[..]]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if exe_hints.is_empty() {
        return Err(bg_artifact::Error::Tx(
            "NSIS 通路要靠 spec.process.exe 或 layout.anchor 认定账本 exe,两者皆空 —— 宁拒不猜"
                .into(),
        ));
    }
    let scratch = channel_scratch(tree, spec, version, "nsis")?;
    let staging = scratch.join("payload");
    let placed = place_via_channel(
        tree,
        spec,
        version,
        digest,
        cancel,
        &scratch,
        &staging,
        AfterExec::CommitAnyway,
        &exe_hints,
        |staging| {
            // 起进程前的最后一道位:此刻安装器还没碰过本机,取消 = 零外部副作用。
            cancel.check()?;
            // `/D=` 指向中转目录(路径由 `install_command_line` 那道闸拼出,末位、不加引号);
            // 安装器落完之后由同一段事务把锚点根提升成正式版本目录,与解包通路一字不差。
            exec.nsis_install(package, staging)
                .map_err(|e| bg_artifact::Error::Tx(format!("NSIS 静默安装失败: {e}")))?;
            Ok(())
        },
    )?;
    // `single_version_dir`(recordly 型固定单目录)在本装配根**不覆盖重装**:重装 =
    // 先卸载再装。`hosted_uninstall` 带着运行中禁删与外部实例探测两道保护,安装路径
    // 自己删旧目录就是绕过它们(红线),所以同版本目录在场时按解包通路同一条拒语出局。
    if ch.single_version_dir {
        tracing::debug!(
            module = spec.id,
            version,
            "NSIS 单版本目录形态:重装需先走卸载链(带运行中保护)"
        );
    }
    Ok(placed)
}

// 参数直白成列,不藏进上下文(与 `bg_artifact::fetch::download_with` 同口径;
// 落位事务的每一项都是判据,打包成结构体只会让"谁没传"变得看不出来)。
#[allow(clippy::too_many_arguments)]
fn install_bare_exe(
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    ch: &bg_artifact::spec::InstallerLaunch,
    package: &Path,
    version: &str,
    digest: Option<&str>,
    asset_name: &str,
    cancel: &bg_artifact::Cancel,
    disk: fetch::DiskBudget,
) -> bg_artifact::Result<Placed> {
    cancel.check()?;
    disk.check(&tree.module_dir(), fetch::Stage::Unpack)?;
    // 资产名来自**远端 release 列表**:只取末段文件名,目录穿越当场出局。落盘名一旦能被
    // 上游左右,托管根就不再是边界(与解包通路的 ZipSlip 闸同一个方向)。
    let file = Path::new(asset_name)
        .file_name()
        .filter(|n| !n.is_empty())
        .ok_or_else(|| bg_artifact::Error::Tx(format!("资产名不能用作落盘文件名: {asset_name:?}")))?
        .to_string_lossy()
        .into_owned();
    // 布局锚点必须认得**落盘名**:`installed_dirs()` 按目录名认「已装」,而
    // `current_version()`/`set_active` 判「这一版可用」用的是 `layout.anchor`
    // (判据内核 `tree::has_anchor` 精确比文件名,没有 glob 回退 ⇒ 认不出就是没装)。
    if spec.layout.anchor.trim().is_empty() {
        return Err(bg_artifact::Error::Tx(
            "裸 EXE 形态要靠 layout.anchor 认「这一版可用」,锚点为空 ⇒ 落位后当前版本指针永远不认它 —— 宁拒不记".into(),
        ));
    }
    // 落盘名 = `spec.process.exe`(与版本无关的**定名**);没声明定名才退回资产原名。
    // 实证 hanxi `internal/modules/rufus/version/manager.go:21`「落盘定名(与版本无关)」与
    // :231/:381:逐版改名的上游资产(rufus-<X.Y>p.exe)无论是下载还是导入本地,都直接落成
    // `staging/rufus.exe`,账本 Entry(:275/:396)与寻径(:109/:304)三处都只认这个定名。
    // 本仓 PortableZip 通路的账本 exe 同样取 `spec.process.exe`(见 `install_by_channel` 分支)。
    // 为什么不能按"资产原名"落位:上游交付名逐版变(4.9→4.16 每版一枚),原名落位会让
    // layout.anchor(已装真相)、meta.exe(账本)、`Tree::current_exe()`(= 版本目录 +
    // process.exe,启动面)三处判据当场分家 ⇒ 任何"逐版改名的裸 EXE"家在这个引擎上都装不上。
    // 那是引擎缺口,不是定名洁癖;补法是**按定名落位**,而不是放宽锚点判据。
    let stable = spec.process.exe.trim();
    let landed = if stable.is_empty() {
        file.clone()
    } else {
        // 定名也只许是一枚裸文件名:spec 写成 `sub\tool.exe` 或 `C:x.exe` 就是把落位写出
        // 托管根,与上面那道资产名取末段的闸同一条边界纪律(宁拒不猜,不替 spec 擦屁股)。
        match Path::new(stable).file_name().filter(|n| !n.is_empty() && *n == stable) {
            Some(name) => name.to_string_lossy().into_owned(),
            None => {
                return Err(bg_artifact::Error::Tx(format!(
                    "spec.process.exe {stable:?} 不是一枚裸文件名(带路径或为空):裸 EXE 通路按定名落位,不接受带目录的定名 —— 宁拒不猜"
                )))
            }
        }
    };
    if !landed.eq_ignore_ascii_case(&spec.layout.anchor) {
        return Err(bg_artifact::Error::Tx(format!(
            "裸 EXE 落盘名 {landed:?}(本次交付资产名 {file:?})与布局锚点 {:?} 不符:落位后「已装真相 / 账本 exe / 启动路径」三处会各说一套 —— 请把 spec.process.exe 与 layout.anchor 填成同一枚与版本无关的落盘定名(上游逐版改名时,别拿交付名当定名)",
            spec.layout.anchor
        )));
    }
    // 交付名仍要**同族**:改造前"资产名 == 锚点"顺带钉住了扩展名(.exe),按定名落位不能再
    // 把它丢了 —— 否则 `rufus-4.16.zip` 也会被改名成 `rufus.exe` 装上(MZ 魔数那道闸是字节层
    // 兜底,名字层这道是同一件事的名义档:容器冒充可执行体,当场出局,不等落盘)。
    if !landed.eq_ignore_ascii_case(&file) {
        let ext = |name: &str| {
            Path::new(name)
                .extension()
                .map(|e| e.to_string_lossy().into_owned())
        };
        let same_family = match (ext(&file), ext(&landed)) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(&b),
            (None, None) => true,
            _ => false,
        };
        if !same_family {
            return Err(bg_artifact::Error::Tx(format!(
            "交付资产名 {file:?} 与落盘定名 {landed:?} 扩展名不同族:裸 EXE 通路只改名、不把容器(zip/安装包)洗成可执行体 —— 宁拒不猜"
        )));
        }
    }
    let scratch = channel_scratch(tree, spec, version, "exe")?;
    let staging = scratch.join("payload");
    place_via_channel(
        tree,
        spec,
        version,
        digest,
        cancel,
        &scratch,
        &staging,
        AfterExec::Abandon,
        &[landed.as_str()],
        |staging| {
            cancel.check()?;
            if ch.require_pe_magic && !has_pe_magic(package)? {
                return Err(bg_artifact::Error::Tx(format!(
                    "交付包缺 PE 魔数(MZ):{} —— 不是可执行体,拒按已装记账",
                    package.display()
                )));
            }
            let target = staging.join(&landed);
            require_within(&scratch, &target)?;
            // 按**定名**落位,字节一字不改:这一形态交付的就是那枚可执行体本身(向导由用户
            // 手点的形态 launch_args 属启动面,与账本无关)。上游每版同名时定名 == 资产原名,
            // 与改造前逐字等价;只有逐版改名的家(实证 hanxi manager.go:231)才靠这条走得通。
            std::fs::copy(package, &target).map_err(|e| bg_artifact::Error::Io {
                path: target.clone(),
                source: e,
            })?;
            Ok(())
        },
    )
}

/// 三条通路共用的**落位事务**:journal 记账 → 通道把件填进 `staging` → 锚点定位剥壳 →
/// 必含件自检 → 提升为正式版本目录 → 写 [`LEDGER_FILE`] → 销账;失败零残留。
///
/// 逐条对齐 `bg_artifact::tree::Tree::install`(同一 `Meta`、同目录命名、同取消纪律),
/// 差别只有两处、且都是本形态的实情:
/// - 记账对象是**整棵中转树**(`scratch`,含 msiexec 的映像目录),崩溃时
///   `Journal::recover` 连映像一起清,不会在托管根里留一个没人认领的提取产物;
/// - 取消位在执行段之后的处置按 [`AfterExec`] 分档(NSIS 段回退不了,伪报取消即假账)。
#[allow(clippy::too_many_arguments)]
fn place_via_channel(
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    version: &str,
    digest: Option<&str>,
    cancel: &bg_artifact::Cancel,
    scratch: &Path,
    staging: &Path,
    after_exec: AfterExec,
    exe_hints: &[&str],
    build: impl FnOnce(&Path) -> bg_artifact::Result<()>,
) -> bg_artifact::Result<Placed> {
    let module_dir = tree.module_dir();
    let dest = module_dir.join(version_dir_name(spec, version));
    let prepared: bg_artifact::Result<()> = (|| {
        require_within(&tree.root, &dest)?;
        std::fs::create_dir_all(&module_dir).map_err(|e| bg_artifact::Error::Io {
            path: module_dir.clone(),
            source: e,
        })?;
        if dest.exists() {
            // 与解包通路同一条拒语:同一版本目录不覆盖、不合并(账本不许出现两份真相)。
            return Err(bg_artifact::Error::Tx(format!(
                "版本已存在: {}",
                dest.display()
            )));
        }
        std::fs::create_dir_all(staging).map_err(|e| bg_artifact::Error::Io {
            path: staging.to_path_buf(),
            source: e,
        })
    })();
    if let Err(e) = prepared {
        // 预检未过也先把本单的中转树回收:托管根里不许留下没人认领的目录
        // (journal 还没起账,所以这里不需要销账)。
        sweep_scratch(scratch);
        return Err(e);
    }
    let op = bg_artifact::journal::Op::Unpacking {
        module: spec.id.into(),
        version: version.into(),
        staging: scratch.to_path_buf(),
    };
    let mut journal = bg_artifact::journal::Journal::open(&tree.root)?;
    journal.begin(&tree.root, op.clone())?;
    let built = (|| -> bg_artifact::Result<Placed> {
        build(staging)?;
        // 锚点定位剥壳与必含件自检:与解包通路**同一个函数、同一份 Layout 判据**,
        // 所以落位根里没有锚点的包不会在这里被记成"已装"。
        let root = bg_artifact::tree::locate_anchor(staging, &spec.layout)?;
        bg_artifact::tree::check_required(&root, &spec.layout)?;
        match after_exec {
            // 提升前收手:staging/scratch 整体回收,旧版本目录全程不动 = 真取消、零残留。
            AfterExec::Abandon => cancel.check()?,
            AfterExec::CommitAnyway if cancel.is_cancelled() => tracing::warn!(
                module = spec.id,
                version,
                "取消位落在安装器执行段:HKCU/程序目录已经写下且回退不了,按实际结果回执(不伪报取消)"
            ),
            AfterExec::CommitAnyway => {}
        }
        std::fs::rename(&root, &dest).map_err(|e| bg_artifact::Error::Io {
            path: dest.clone(),
            source: e,
        })?;
        // 账本 exe 取**盘上真名**(大小写以文件系统为准),候选按调用方给的顺序命中
        let exe = PathBuf::from(ledger_exe_name(&dest, exe_hints).ok_or_else(|| {
            bg_artifact::Error::Tx(format!(
                "落位根 {} 里找不到账本要记的可执行体(候选 {exe_hints:?})—— 拒按不存在的 exe 记已装",
                dest.display()
            ))
        })?);
        let meta = bg_artifact::tree::Meta {
            module: spec.id.into(),
            version: version.into(),
            origin: digest.unwrap_or_default().to_string(),
            installed_at: meta_now_utc(),
            exe: exe.clone(),
            digest: digest.map(str::to_string),
            imported: false,
        };
        bg_kernel::jsonstore::save_json(&dest.join(LEDGER_FILE), &meta)
            .map_err(|e| bg_artifact::Error::Tx(format!("写账本失败: {e}")))?;
        Ok(Placed {
            dir: dest.clone(),
            exe,
        })
    })();
    // 无论成败:整棵中转树回收(含 msiexec 的映像目录);失败连同半途 dest 一起回滚。
    sweep_scratch(scratch);
    if let Err(e) = &built {
        let _ = std::fs::remove_dir_all(&dest);
        if matches!(e, bg_artifact::Error::Cancelled) {
            // 取消不该留一笔等 recover 的未提交事务(与 `Tree::install` 同一收口)。
            if let Err(je) = journal.abort(&tree.root, &op) {
                tracing::warn!(%je, "取消销账失败:账本留待下次启动 recover");
            }
        }
    } else if let Err(e) = journal.finish(&tree.root, &op) {
        // 账本已经写好、目录已经提升,这一步失败只让下次启动多跑一次 recover
        // (它删的是已经不存在的中转目录),不值得把成功的安装说成落位失败。
        tracing::warn!(%e, "落位完成但 journal 销账失败:下次启动 recover 兜底");
    }
    built
}

/// 回收本单的中转树,并在空了的时候顺手摘掉中转区父目录。
///
/// 摘父目录用的是 `remove_dir`(非空即失败、失败即忽略):别的模块若正在装,
/// 它那棵树还在里面,摘不掉也无所谓 —— 判据只是"本单结束时不许留残骸"。
fn sweep_scratch(scratch: &Path) {
    let _ = std::fs::remove_dir_all(scratch);
    if let Some(parent) = scratch.parent() {
        let _ = std::fs::remove_dir(parent);
    }
}

/// 本单独占的中转根:`versions/.channels/<id>-<版本>-<形态>`。
///
/// 为什么住在 `module_dir` **外面**:`installed_dirs()` 只看 `versions/<id>/` 下"去前缀后
/// 尾段能解析成版本"的目录,中转目录若住在里面,整个事务期间都会被版本表当成一版已装
/// (`Tree::install` 的 `.staging_*` 正有这个小窗口)。放在同级 `.channels/` 既留在托管根内
/// (同卷、随 journal 回收),又不进任何枚举面。
fn channel_scratch(
    tree: &Tree<'_>,
    spec: &bg_artifact::spec::Spec,
    version: &str,
    kind: &str,
) -> bg_artifact::Result<PathBuf> {
    let dir = tree
        .root
        .join(".channels")
        .join(format!("{}-{version}-{kind}", spec.id));
    require_within(&tree.root, &dir)?;
    std::fs::create_dir_all(&dir).map_err(|e| bg_artifact::Error::Io {
        path: dir.clone(),
        source: e,
    })?;
    Ok(dir)
}

/// 写落点必须在托管根**之内**:版本串、资产名与 `layout.tree_prefix` 都可能来自数据面
/// (远端 release 列表 / spec 文件),拼出的路径一旦折出 `versions/`,那就是往系统目录写。
/// 判据复用 [`bg_win32::nsis::is_under_dir`](词法归一 + 折叠 `..` + 大小写不敏感,与外部
/// 安装卫兵同一把尺),不在装配根重写第二份路径数学。
fn require_within(root: &Path, target: &Path) -> bg_artifact::Result<()> {
    if bg_win32::nsis::is_under_dir(target, root) {
        Ok(())
    } else {
        Err(bg_artifact::Error::Tx(format!(
            "落位路径不在托管根 {} 之内,拒写: {}",
            root.display(),
            target.display()
        )))
    }
}

/// 把 `from` 的**内容**平铺复制进 `to`(判据:hanxi piclite 把管理映像里的 payload 目录
/// 平铺进 `versions/piclite_<ver>/`;归属位在装配根,`msiexec` 模块只管到"返回 payload 目录")。
fn copy_tree_children(from: &Path, to: &Path) -> bg_artifact::Result<()> {
    std::fs::create_dir_all(to).map_err(|e| bg_artifact::Error::Io {
        path: to.to_path_buf(),
        source: e,
    })?;
    let rd = std::fs::read_dir(from).map_err(|e| bg_artifact::Error::Io {
        path: from.to_path_buf(),
        source: e,
    })?;
    for entry in rd.flatten() {
        copy_entry(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

/// 单条目复制:常规目录递归、常规文件复制,**重解析点(符号链接/junction)不跟随** ——
/// 管理映像里出现环就是把盘抄爆,抄一半的环还会让回滚删不干净。
fn copy_entry(from: &Path, to: &Path) -> bg_artifact::Result<()> {
    let ft = std::fs::symlink_metadata(from).map_err(|e| bg_artifact::Error::Io {
        path: from.to_path_buf(),
        source: e,
    })?;
    if ft.is_dir() {
        return copy_tree_children(from, to);
    }
    if !ft.is_file() {
        return Err(bg_artifact::Error::Tx(format!(
            "载荷里有非常规文件,拒绝复制: {}",
            from.display()
        )));
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| bg_artifact::Error::Io {
            path: parent.to_path_buf(),
            source: e,
        })?;
    }
    std::fs::copy(from, to).map_err(|e| bg_artifact::Error::Io {
        path: to.to_path_buf(),
        source: e,
    })?;
    Ok(())
}

/// 在落位根里按候选名找 exe 的**盘上真名**(大小写不敏感,顺序取第一个命中)。
fn ledger_exe_name(dir: &Path, hints: &[&str]) -> Option<String> {
    let rd = std::fs::read_dir(dir).ok()?;
    let names: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    hints.iter().find_map(|want| {
        names
            .iter()
            .find(|n| n.eq_ignore_ascii_case(want.trim()))
            .cloned()
    })
}

/// 交付件是不是可执行体(最低断言,见 [`PE_MAGIC`])。短于两字节的文件直接判否,不报错。
fn has_pe_magic(path: &Path) -> bg_artifact::Result<bool> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| bg_artifact::Error::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let mut head = [0u8; PE_MAGIC.len()];
    match f.read_exact(&mut head) {
        Ok(()) => Ok(head == PE_MAGIC),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(bg_artifact::Error::Io {
            path: path.to_path_buf(),
            source: e,
        }),
    }
}

/// 版本目录名 = `layout.tree_prefix` + 版本原文。
///
/// **不在这里抄第二份**：命名规则单源在 `bg_artifact::tree::installed_dir_name`
/// （2026-12-06 收口，装配根只是别名）。读侧 `installed_dirs()` 按同一规则去前缀反推
/// 版本，两边必须同一个函数，否则「写进去的目录」与「读出来的账」会分家。
fn version_dir_name(spec: &bg_artifact::spec::Spec, version: &str) -> String {
    bg_artifact::tree::installed_dir_name(spec, version)
}

/// 账本时刻戳:UTC 秒级 RFC3339,串形制与 `tree.rs::now_rfc3339` 一致(那份私有,引不到)。
/// **不另抄一份日历数学**:换算走 `bg_kernel::logging::local_datetime(secs, 0)` ——
/// 同一个 Hinnant 实现的公开口,偏置 0 = UTC,这里只拼串。
fn meta_now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, mo, d, hh, mm, ss) = bg_kernel::logging::local_datetime(secs, 0);
    format!("{y:04}-{mo:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Guard 动作枚举(闭包签名跨借用活不过 await,枚举最干净)。
enum GuardOp {
    Start,
    Stop,
    Activate,
}

/// 借出该模块的守卫(装配根**唯一入口**):缓存实例复用保状态连续,但落位目录
/// 一律对齐到**当次解析出的「使用版本」**。
///
/// 缺陷形状(2026-12-04 机主实测「把 1.1.0 设为使用版本后,再想把 1.1.1 设置使用,
/// 打开还是旧版本」):取出的实例是**上一次操作**建的,而 [`bg_process::Guard::new`]
/// 在那一刻就把当时的 `install_dir` 折成 `exe` 烧进实例;缓存复用之后没人再问
/// "现在的使用版本是谁"。于是 active 指针换了、守卫还指着旧目录,「启动」拉起的
/// 仍是旧版本 —— 指针本身没错([`Tree::current_exe_dir`] 早已是"active 优先、
/// 失效回落最新已装"),错在**目录被缓存二次固化**。
///
/// 形状选择:**借出时对齐,而不是换 active 时作废缓存**。
/// ① 作废/重建 Guard 会把 `own_proc`/`job`/`stdio` 这些**在世实例的句柄**一起丢掉,
///    等于把"切版本"变成"造孤儿"(S4 红线:托管进程不得在百工退出后残留);
///    重建后那个实例也没人再能停它。
/// ② 另一种形状是让 Guard 持有"解析函数"而非固定 `PathBuf`,但那要把版本树判读
///    灌进 bg-process —— 目录怎么算属于落位面([`bg_artifact::Tree`])的事实,
///    守卫层只该知道"我从哪个 exe 起的"。装配根是两者唯一的交汇处,对齐就在这儿做。
/// ③ 运行中的实例怎么办:判据收在 [`bg_process::Guard::relocate_to`] —— 自有进程在世
///    时拒不改口(句柄与 exe 归属都是旧版本的事实),所以切版本既不丢句柄、也不会把
///    探活判据串到别的目录上;等它退出,下一次借出自然对齐到新的使用版本。
///
/// grace 档位:spec.process.grace_ms 随 ProcessRule 一并入 Guard —— bg-process 已把
/// 数值位收成单源(`guard.rs::new` 直接吃 rule.grace_ms,None 落引擎默认 2000),
/// 装配根无需再调 with_grace_ms;档位映射由 tests/spec_wiring.rs 钉死。
/// TODO(接线,bg-process 所有权,本轮禁改):`guard.rs` 的 `args: self.rule.args.clone()`
/// 原样透传,占位符(%VER% 之类)未展开——piik/frpc 的动态 args 模板波由
/// bg-process 负责人落地,已随本轮结果上报 Main。
pub(crate) fn take_guard(
    guards: &Mutex<std::collections::HashMap<String, bg_process::Guard>>,
    spec: &'static bg_artifact::spec::Spec,
    exe_dir: &std::path::Path,
) -> bg_process::Guard {
    let mut guard = guards.lock().unwrap().remove(spec.id).unwrap_or_else(|| {
        bg_process::Guard::new(spec.id.into(), exe_dir.to_path_buf(), spec.process.clone())
    });
    // 缓存实例的目录必须是**这一次**的使用版本目录(拒绝改口 = 有在世实例,原样保留)
    if guard.relocate_to(exe_dir) {
        tracing::debug!(
            module = spec.id,
            exe = %guard.exe_path().display(),
            "守卫落位目录已对齐当前使用版本"
        );
    }
    guard
}

/// 总览与启停共用的 Guard 借用(取表 → 对齐目录 → 交动作)。
async fn with_guard(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
    op: GuardOp,
) -> Reply {
    let exe_dir = match tree.current_exe_dir() {
        Ok(Some(d)) => d,
        Ok(None) => return Reply::err(format!("{} 未安装,先下载", spec.id)),
        Err(e) => return Reply::err(e),
    };
    // 目录一律现算现对齐(缺陷根因与形状见 [`take_guard`] 头注):`exe_dir` 这一位
    // 早就跟着 active 走了,烧住旧目录的是**缓存下来的守卫实例本身**。
    let mut guard = take_guard(&core.guards, spec, &exe_dir);
    let out = match op {
        GuardOp::Start => guard
            .start()
            .await
            .map(|pid| serde_json::json!({ "pid": pid })),
        GuardOp::Stop => guard
            .stop()
            .await
            .map(|()| serde_json::json!({ "stopped": true })),
        GuardOp::Activate => guard.activate().await.and_then(|activated| {
            if activated {
                Ok(serde_json::json!({ "activated": true }))
            } else {
                Err(bg_process::Error::Refused(
                    "唤起失败：实例未运行或没有可唤起的窗口".into(),
                ))
            }
        }),
    };
    core.guards.lock().unwrap().insert(spec.id.into(), guard);
    match out {
        Ok(v) => Reply::ok(&v),
        Err(e) => Reply::err(e),
    }
}

/// 退出编排调用:全部 Guard 终结(进程树死绝后才收工)。
pub fn kill_all_guards(guards: &Mutex<std::collections::HashMap<String, bg_process::Guard>>) {
    let mut map = guards.lock().unwrap();
    for (id, g) in map.iter_mut() {
        if let Err(e) = g.kill_tree() {
            tracing::error!(%id, %e, "guard kill_tree 失败");
        }
    }
    map.clear();
}

/// `Command::Quit { force: false }` 的优雅面:逐个 `Guard::stop`(消息窗 WM_CLOSE →
/// 宽限 → 作业圈兜底,档位单源在 bg-process),再收事件循环。
///
/// 为什么在 dispatch 侧(tokio)做:`Guard::stop` 是 async,而 UI 线程的
/// `shutdown::orchestrate` 只有同步句柄;两者是**同一条退出链的前后两段**
/// (这里优雅,后面 kill_tree 兜底没停干净的)。
/// 为什么"取出再停"而不是在锁内 await:锁跨 await 会把并发托管请求全冻住;
/// 取出的守卫即便 stop 失败,drop 时作业句柄关闭 = kill-on-close,不会漏杀。
async fn graceful_stop_all(core: &Arc<Core>) {
    let keys: Vec<String> = core
        .guards
        .lock()
        .expect("guards 锁")
        .keys()
        .cloned()
        .collect();
    for key in keys {
        let taken = core.guards.lock().expect("guards 锁").remove(&key);
        let Some(mut guard) = taken else { continue };
        if let Err(e) = guard.stop().await {
            tracing::warn!(module = %key, %e, "优雅退出失败 —— 交给作业圈/退出编排兜底");
        }
    }
}

/// 自启值名:发布构建 = 产品英文名(单源 `bg_kernel::PRODUCT`);
/// 调试构建允许 `BG_AUTOSTART_VALUE_NAME` 换成探针名(冒烟不动机主真实自启项)。
pub fn autostart_value_name() -> String {
    #[cfg(debug_assertions)]
    if let Ok(v) = std::env::var("BG_AUTOSTART_VALUE_NAME") {
        return v;
    }
    bg_kernel::PRODUCT.name_en.to_string()
}

fn channel_of(cmd: &Command) -> String {
    match cmd {
        Command::Catalog => "catalog".into(),
        Command::Search { .. } => "search".into(),
        Command::CheckAllUpdates => "radar".into(),
        Command::SetTheme { .. } => "theme".into(),
        Command::Quit { .. } => "quit".into(),
        Command::OpenDataDir => "data-dir".into(),
        Command::CancelInstall { module } => format!("cancel:{module}"),
        Command::CheckSelfUpdate => "selfupdate".into(),
        Command::MigrationPreflight => "migration-preflight".into(),
        Command::SetNotifyTerminal { .. } => "notify".into(),
        Command::SetAutostart { .. } => "autostart".into(),
        Command::Hosted { .. } => unreachable!("hosted requests have typed replies"),
        Command::Module { module, .. } => format!("module:{module}"),
    }
}

/// 软搜索:navigator+历史合并(§2)。骨架 = 目录条目线性匹配(别名/中文面)。
fn search(registry: &bg_modules::Registry, query: &str, limit: u32) -> Vec<serde_json::Value> {
    let q = query.to_lowercase();
    registry
        .catalog()
        .into_iter()
        .filter(|e| {
            q.is_empty()
                || e.id.contains(&q)
                || e.name_cn.contains(query)
                || e.aliases.iter().any(|a| a.to_lowercase().contains(&q))
        })
        .take(limit.max(1) as usize)
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "name": e.name_cn,
                "kind": format!("{:?}", e.kind),
                // 搜索面板第二列:分类直给(前端不再猜 kind)
                "desc": e.category,
            })
        })
        .collect()
}

/// 档位 → UI/线上键(与 settings::parse_mode 互逆)。
fn theme_key(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => "system",
    }
}

/// 清掉本模块**别的版本**留下的半件与指纹账(B8 换版本不留旧账)。
///
/// 判据 = 文件名以 `<module>__` 开头、但不以本次的 `<module>__<version>__` 开头,
/// 且后缀是半件的三种形之一(`.part` / `.part.resume.json` / `.part.json.tmp`,
/// 命名规则单源在 `bg_artifact::fetch::half_paths` 与 `jsonstore` 的原子写中间名)。
/// 别的文件一律不碰:下载目录里不该有别人的东西,但删除规则不由这里发明。
/// 清失败**不阻断本次安装** —— 旧账只是占地方,不影响这一单的正确性(出声即可)。
fn sweep_other_versions(dir: &std::path::Path, module: &str, keep_prefix: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let owned = format!("{module}__");
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&owned) || name.starts_with(keep_prefix) {
            continue;
        }
        let is_half = name.ends_with(".part")
            || name.ends_with(".part.resume.json")
            || name.ends_with(".part.json.tmp");
        if !is_half {
            continue;
        }
        if let Err(err) = std::fs::remove_file(e.path()) {
            tracing::warn!(%err, file = %name, "旧版本半件清理失败(不阻断本次安装)");
        } else {
            tracing::info!(file = %name, "换版本:清掉旧半件与指纹账");
        }
    }
}

// ── 自建轨道取数通道注入(D57a/D59;装配根特权)────────────────────────────
//
// 为什么在这里而不是方言层:`xtask/src/gate.rs` 的层表**不允许** `bg-modules → bg-win32`
// (裁决:方言层只交判据与形状,取数件住装配根,经注入的接缝进来)。所以
// `bg_win32::nettab` 只能被装配根包一层再递给 `portkill::set_probe`。
// 未注入时 `port.query` 回的是**缺件清单**(不是空结果),屏上看得见"没接"这件事 ——
// 接上之后这条诚实路径仍然保留,判据 `unwired_is_never_vacant` 钉着两者不许互折。

/// `bg_win32::nettab::query_port` → `portkill::ReportView` 的投影件。
///
/// **这一层只做搬运,不做判断**:三态(verdict)、尽力清单明细、话术串全部来自
/// `bg-win32` 的单源(`Outcome::says` / `OwnerTier::says` / `Route::label`),
/// 适配层一个字都不重写 —— 重写就是第二套话术(档案 #2 那一族)。
pub struct NettabProbe;

impl bg_modules::portkill::PortProbe for NettabProbe {
    fn query(&self, port: u16) -> Result<bg_modules::portkill::ReportView, String> {
        let outcome = bg_win32::nettab::query_port(port).map_err(|e| e.to_string())?;
        Ok(project_view(&outcome))
    }
}

/// 投影本体(**纯函数**:syscall 进不来,判据就能离线吃构造样本)。
/// `NettabProbe::query` 只剩"取数 → 调它",所以屏上看到的东西与判据验的是同一段代码。
pub fn project_view(outcome: &bg_win32::nettab::Outcome) -> bg_modules::portkill::ReportView {
    use bg_win32::nettab::{Outcome, OwnerTier};
    {
        let (verdict, failed) = match outcome {
            Outcome::Vacant => ("vacant", Vec::new()),
            Outcome::Occupied(_) => ("occupied", Vec::new()),
            Outcome::Partial { failed, .. } => (
                "partial",
                failed
                    .iter()
                    .map(|f| (f.route.label(), f.detail.clone()))
                    .collect::<Vec<_>>(),
            ),
        };
        let occupants = outcome
            .occupants()
            .iter()
            .map(|o| bg_modules::portkill::OccupantView {
                proto: o.proto.as_str(),
                family: o.family.as_str(),
                local_ip: o.local_ip.clone(),
                state: o.state_label(),
                remote_ip: o.remote_ip.clone(),
                remote_port: o.remote_port,
                owner: bg_modules::portkill::OwnerView {
                    pid: o.owner.pid,
                    // 档位键单源在 `portkill::facts::OWNER_TIER_KEYS`,这里只投影不改写话术;
                    // `says()` 原样带出(`OwnerTier::says` 的整句),方言不重写。
                    tier: match o.owner.tier {
                        OwnerTier::Full => "full",
                        OwnerTier::Reserved => "reserved",
                        OwnerTier::Denied => "denied",
                        OwnerTier::Gone => "gone",
                    },
                    name: o.owner.name.clone(),
                    // 镜像路径只上屏、不进日志:日志面走 `Occupant::safe_log_line`(无路径)。
                    image_path: o.owner.image_path.clone(),
                    // 换算单源在引擎侧(`nettab::unix_ms`):适配层自己再写一次
                    // `duration_since` 就是第二套时刻口径(档案 #2)。
                    started_at_ms: o.owner.started_at.and_then(bg_win32::nettab::unix_ms),
                    tier_says: o.owner.tier.says(),
                },
            })
            .collect();
        bg_modules::portkill::ReportView {
            verdict,
            occupants,
            failed_routes: failed,
            says: outcome.says(),
        }
    }
}

use bg_modules::sysinfo::collect::{Row, Section, Source};
use bg_modules::sysinfo::facts::{Fact, Reason};
use bg_win32::registry::Found;

// ── sysinfo 取数件适配（D57a ① 的装配根半边）────────────────────────────
//
// 方言层（`bg_modules::sysinfo`）只交判据与形状，unsafe 与系统调用全在这一层（D60 的依赖边裁决）。
// 三条硬口径在这一处统一实现，段实现里不各自分叉：
//   ① 段失败 ⇒ `Err(原因)`（整段进 errors），**绝不**回 `Ok(空表)`；
//   ② 单格拿不到 ⇒ `Fact::Absent(原因档)` —— "键没 / 值没 / 类型不合 / 采集件坏了"是四件事；
//   ③ 上游声明了但没有采集点的格子 ⇒ `NotCollected`（"采集器没交"≠"机器上没有"）。

/// 一格的采集结果。`Has` 的空串在投影时按 `ValueAbsent` 交出去：
/// 注册表里存着一根空字符串与"这一格没读到"对机主是同一件事，没必要演成两种说法。
#[derive(Clone)]
enum Cell {
    Has(String),
    KeyAbsent,
    ValueAbsent,
    TypeMismatch,
    Broken(String),
    NotCollected,
}

impl Cell {
    fn fact(self) -> Fact {
        match self {
            Cell::Has(s) if s.is_empty() => Fact::Absent(Reason::ValueAbsent),
            Cell::Has(s) => Fact::Known(serde_json::Value::String(s)),
            Cell::KeyAbsent => Fact::Absent(Reason::KeyAbsent),
            Cell::ValueAbsent => Fact::Absent(Reason::ValueAbsent),
            Cell::TypeMismatch => Fact::Absent(Reason::TypeMismatch),
            Cell::Broken(e) => Fact::Absent(Reason::ApiFailure(e)),
            Cell::NotCollected => Fact::Absent(Reason::NotCollected),
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Cell::Has(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn found_cell<T: std::fmt::Display>(res: bg_win32::error::Result<Found<T>>) -> Cell {
    match res {
        Ok(Found::Value(v)) => Cell::Has(v.to_string()),
        Ok(Found::KeyMissing) => Cell::KeyAbsent,
        Ok(Found::ValueMissing) => Cell::ValueAbsent,
        Ok(Found::WrongType(_)) => Cell::TypeMismatch,
        Err(e) => Cell::Broken(e.to_string()),
    }
}

const BIOS: &str = "HARDWARE\\DESCRIPTION\\System\\BIOS";
const BASEBOARD: &str = "HARDWARE\\DESCRIPTION\\System\\BaseBoard";
const CURRENT_VERSION: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
const CPU_ROOT: &str = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor";
const GPU_CLASS: &str =
    "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-ccc3-42fe-99a2-7de612063b65}";

fn reg_str(subkey: &str, value: &str) -> Cell {
    found_cell(bg_win32::registry::get_string_found(
        bg_win32::registry::Hive::Hklm,
        subkey,
        value,
    ))
}

fn reg_dword(subkey: &str, value: &str) -> Cell {
    found_cell(bg_win32::registry::get_dword(
        bg_win32::registry::Hive::Hklm,
        subkey,
        value,
    ))
}

fn reg_filetime(subkey: &str, value: &str) -> Cell {
    found_cell(bg_win32::registry::get_filetime(
        bg_win32::registry::Hive::Hklm,
        subkey,
        value,
    ))
}

/// FILETIME（1601-01-01 起的 100ns 计数）→ `YYYY-MM-DD`。口径照 hanxi `collect_windows.go:320-322`。
fn filetime_day(ft: i64) -> String {
    const EPOCH_DIFF_100NS: i64 = 116_444_736_000_000_000;
    epoch_day(((ft - EPOCH_DIFF_100NS) / 10_000_000).max(0) as u64)
}

/// unix 秒 → `YYYY-MM-DD`（纯 std，不引 chrono；闰年与每月天数都按日历算，不用 365 天近似）。
fn epoch_day(secs: u64) -> String {
    let leap = |yy: i64| (yy % 4 == 0 && yy % 100 != 0) || yy % 400 == 0;
    let mut y = 1970i64;
    let mut rem = secs as i64 / 86_400;
    loop {
        let len = if leap(y) { 366 } else { 365 };
        if rem < len {
            break;
        }
        rem -= len;
        y += 1;
    }
    let mut month = 12u32;
    for m in 1..=12u32 {
        let dim: i64 = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            _ => {
                if leap(y) {
                    29
                } else {
                    28
                }
            }
        };
        if rem < dim {
            month = m;
            break;
        }
        rem -= dim;
    }
    format!("{y:04}-{month:02}-{:02}", rem + 1)
}

/// hanxi `normalizeProductName`（:97-116）的逐字对应：注册表写着 "Windows 10" 而构建号已到 22000+，
/// 屏上就该说 Windows 11。这是**改名规则**不是采集事实，所以留在装配根，方言层不重写第二遍。
fn normalize_product_name(name: &str, build: &str) -> String {
    let base = build.trim().split('.').next().unwrap_or("");
    let mut num: i64 = 0;
    for c in base.chars() {
        match c.to_digit(10) {
            Some(d) => num = num * 10 + d as i64,
            None => {
                num = 0;
                break;
            }
        }
    }
    if name.contains("Windows 10") && num >= 22000 {
        return name.replacen("Windows 10", "Windows 11", 1);
    }
    name.to_string()
}

/// hanxi `firstTwoSegments`（:118-124）：`BuildLabEx` 去掉 `.amd64fre` 尾巴后取前两段。
fn first_two_segments(s: &str) -> String {
    s.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// 机器架构词表。`bg_win32::sysinfo::Arch` 是 `IMAGE_ARCH_*` 码族（本机 `0x8664`），
/// 与 `GetNativeSystemInfo` 的 `PROCESSOR_ARCHITECTURE_*` 码族（同机给 `9`）是**两套码两个函数**
/// —— hanxi 的 `is64Bit` 用 `GOARCH ∨ IsWow64Process(自身)` 说的是**进程**，本家这一格说的是**机器**。
fn arch_word(a: bg_win32::sysinfo::Arch) -> &'static str {
    match a {
        bg_win32::sysinfo::Arch::X86 => "x86（32 位）",
        bg_win32::sysinfo::Arch::X64 => "x64",
        bg_win32::sysinfo::Arch::Ia64 => "IA-64",
        bg_win32::sysinfo::Arch::Arm => "ARM（32 位）",
        bg_win32::sysinfo::Arch::Arm64 => "ARM64",
        bg_win32::sysinfo::Arch::Arm64Ec => "ARM64EC",
        _ => "未知架构",
    }
}

/// 盘符类型六档（`GetDriveTypeW`），词表与 hanxi `collect_windows.go:346-359` 同档。
fn drive_type_word(t: u32) -> &'static str {
    match t {
        1 => "无根目录",
        2 => "可移动",
        3 => "本地磁盘",
        4 => "网络",
        5 => "光盘",
        6 => "RAM 磁盘",
        _ => "未知",
    }
}

/// 系统档案的取数件：把 `bg-win32` 的原语投影成方言层的 `Row`。
pub struct Win32Source;

impl Source for Win32Source {
    fn collect(&self, section: Section) -> Result<Vec<Row>, String> {
        match section {
            Section::Machine => machine(),
            Section::Os => os(),
            Section::Cpu => cpu(),
            Section::Memory => memory(),
            Section::Gpu => gpu(),
            Section::Displays => displays(),
            Section::Volumes => volumes(),
            Section::Network => network(),
        }
    }
}

fn machine() -> Result<Vec<Row>, String> {
    let hostname = bg_win32::sysinfo::computer_name()
        .map(Cell::Has)
        .unwrap_or_else(|e| Cell::Broken(e.to_string()));
    let mut model = reg_str(BIOS, "SystemProductName");
    // 组装机常缺型号 ⇒ 回落主板键（hanxi :56-60 同一条回落）。本机实测 BaseBoard 子键**不存在**，
    // 所以回落也可能落空 —— 那一格就如实留在 absent 档，不许拿 BIOS 的型号冒充主板型号。
    if model.text().unwrap_or("").is_empty() {
        let base = reg_str(BASEBOARD, "Product");
        if base.text().map(|s| !s.is_empty()).unwrap_or(false) {
            model = base;
        }
    }
    Ok(vec![Row(vec![
        ("hostname", hostname.fact()),
        ("manufacturer", reg_str(BIOS, "SystemManufacturer").fact()),
        ("model", model.fact()),
        // 值名照 hanxi `collect_windows.go:52-53` 的字面（`BIOSVendor`/`BIOSVersion`，
        // 不是 Windows 常见的 `SystemBiosVendor`）—— 逐字跟一手证据，不"顺手改对"。
        ("biosVendor", reg_str(BIOS, "BIOSVendor").fact()),
        ("biosVersion", reg_str(BIOS, "BIOSVersion").fact()),
        // hanxi 全包零赋值点（`report.go:21` 声明了但没人填）⇒ 百工侧也不凭空造一个来源
        ("productId", Cell::NotCollected.fact()),
        ("systemSku", reg_str(BIOS, "SystemSku").fact()),
    ])])
}

fn os() -> Result<Vec<Row>, String> {
    let name = reg_str(CURRENT_VERSION, "ProductName");
    let lab = reg_str(CURRENT_VERSION, "BuildLabEx");
    let build_num = reg_str(CURRENT_VERSION, "CurrentBuildNumber");
    let build: Cell = match lab.text() {
        Some(l) if !l.is_empty() => {
            Cell::Has(first_two_segments(l.strip_suffix(".amd64fre").unwrap_or(l)))
        }
        _ => build_num.clone(),
    };
    let product = match name.text() {
        Some(n) if !n.is_empty() => {
            Cell::Has(normalize_product_name(n, build.text().unwrap_or("")))
        }
        _ => name.clone(),
    };
    let version = match reg_str(CURRENT_VERSION, "DisplayVersion").text() {
        Some(v) if !v.is_empty() => Cell::Has(v.to_string()),
        _ => reg_str(CURRENT_VERSION, "ReleaseId"),
    };
    let install = match reg_dword(CURRENT_VERSION, "InstallDate") {
        Cell::Has(s) => s
            .parse::<u64>()
            .map(|secs| Cell::Has(epoch_day(secs)))
            .unwrap_or(Cell::TypeMismatch),
        other => other,
    };
    let arch = bg_win32::sysinfo::native_arch()
        .map(|n| Cell::Has(arch_word(n.system).to_string()))
        .unwrap_or_else(|e| Cell::Broken(e.to_string()));
    let ticks_ms = bg_win32::sysinfo::uptime_ms();
    Ok(vec![Row(vec![
        ("productName", product.fact()),
        ("edition", reg_str(CURRENT_VERSION, "EditionID").fact()),
        ("version", version.fact()),
        ("build", build.fact()),
        ("installDate", install.fact()),
        ("is64Bit", arch.fact()),
        (
            "uptime",
            Cell::Has(crate::host_view::human_uptime(ticks_ms / 1000).to_string()).fact(),
        ),
        (
            "uptimeSeconds",
            Cell::Has((ticks_ms / 1000).to_string()).fact(),
        ),
    ])])
}

fn cpu() -> Result<Vec<Row>, String> {
    let subs = bg_win32::registry::subkeys(bg_win32::registry::Hive::Hklm, CPU_ROOT)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{CPU_ROOT} 键在本机不存在"))?;
    if subs.is_empty() {
        // 零子键不是"这台没 CPU"，是读不出：必须走 Err，让整段进 errors（§0）
        return Err(format!("{CPU_ROOT} 枚举到 0 个子键（这不是\"没有 CPU\"）"));
    }
    let first = if subs.iter().any(|s| s == "0") {
        format!("{CPU_ROOT}\\0")
    } else {
        format!("{CPU_ROOT}\\{}", subs[0])
    };
    let topo = bg_win32::sysinfo::cpu_topology().map_err(|e| e.to_string())?;
    Ok(vec![Row(vec![
        ("name", reg_str(&first, "ProcessorNameString").fact()),
        ("vendor", reg_str(&first, "VendorIdentifier").fact()),
        ("speedMHz", reg_dword(&first, "~MHz").fact()),
        ("cores", Cell::Has(topo.cores.to_string()).fact()),
        // 逻辑核取拓扑真值。`std::thread::available_parallelism` 是**进程可见**档，
        // 亲和性一改就变小 —— 那是"这个进程能用几核"，不是"这台机器几核"。
        ("logical", Cell::Has(topo.logical.to_string()).fact()),
        // 这一格在 hanxi 叫"处理器子键数"：CentralProcessor 的子键数是**逻辑处理器数**
        // （本机 16），不是插槽数 —— 字段名照实说，不冒充插槽（sysinfo 交付时已记档）。
        ("sockets", Cell::Has(subs.len().to_string()).fact()),
    ])])
}

fn memory() -> Result<Vec<Row>, String> {
    let m = bg_win32::sysinfo::memory_status().map_err(|e| e.to_string())?;
    Ok(vec![Row(vec![
        ("totalBytes", Cell::Has(m.total_phys.to_string()).fact()),
        ("availableBytes", Cell::Has(m.avail_phys.to_string()).fact()),
        // 快照值不是静态档（hanxi `report.go:48-50` 原注）：每次查询都重新读
        ("loadPercent", Cell::Has(m.load_percent.to_string()).fact()),
        (
            "commitTotal",
            Cell::Has(
                m.total_page_file
                    .saturating_sub(m.avail_page_file)
                    .to_string(),
            )
            .fact(),
        ),
        (
            "commitLimit",
            Cell::Has(m.total_page_file.to_string()).fact(),
        ),
    ])])
}

fn gpu() -> Result<Vec<Row>, String> {
    let subs = bg_win32::registry::subkeys(bg_win32::registry::Hive::Hklm, GPU_CLASS)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "显示设备类键在本机不存在".to_string())?;
    // 实例键恒四位、以 0 开头（`0000`/`0001`…）；`Properties` 之类必须跳过（hanxi :308-310 同判）
    let mut out: Vec<Row> = Vec::new();
    for sub in subs
        .iter()
        .filter(|s| s.len() == 4 && s.starts_with('0') && s.chars().all(|c| c.is_ascii_digit()))
    {
        let key = format!("{GPU_CLASS}\\{sub}");
        let desc = reg_str(&key, "DriverDesc");
        if desc.text().map(|s| s.is_empty()).unwrap_or(true) {
            continue;
        }
        // 本机实测：`DriverDate` 是 REG_SZ「8-21-2025」⇒ 整型档读不到（hanxi 那一格恒空的原因）。
        // 百工侧：字符串档在场就用它；类型不合时退回 `DriverDateData`（FILETIME）换算。
        let date = match reg_str(&key, "DriverDate") {
            Cell::Has(s) if !s.is_empty() => Cell::Has(s),
            Cell::TypeMismatch | Cell::ValueAbsent => match reg_filetime(&key, "DriverDateData") {
                Cell::Has(ft) => ft
                    .parse::<i64>()
                    .map(|v| Cell::Has(filetime_day(v)))
                    .unwrap_or(Cell::TypeMismatch),
                other => other,
            },
            other => other,
        };
        out.push(Row(vec![
            ("desc", desc.fact()),
            ("provider", reg_str(&key, "ProviderName").fact()),
            ("driverVersion", reg_str(&key, "DriverVersion").fact()),
            ("driverDate", date.fact()),
        ]));
    }
    if out.is_empty() {
        return Err("枚举到实例键但没有一格带驱动描述（这不是\"这台机器没显卡\"）".to_string());
    }
    Ok(out)
}

fn displays() -> Result<Vec<Row>, String> {
    let list = bg_win32::display::enumerate(true).map_err(|e| e.to_string())?;
    if list.is_empty() {
        return Err("活动显示器枚举到 0 台（这不是\"没有屏\"，是采集没读到）".to_string());
    }
    Ok(list
        .iter()
        .map(|m| {
            let cur = match &m.mode {
                bg_win32::display::Mode::Current(cm) => Some(cm),
                _ => None,
            };
            let num = |v: Option<u32>| match v {
                Some(x) if x != 0 => Cell::Has(x.to_string()),
                // Virtual/Unreadable 档：这一格没读到就是没读到，不填 0 假装量过
                _ => Cell::NotCollected,
            };
            Row(vec![
                ("name", Cell::Has(m.device.device_name.clone()).fact()),
                ("width", num(cur.map(|c| c.width)).fact()),
                ("height", num(cur.map(|c| c.height)).fact()),
                ("refreshHz", num(cur.map(|c| c.refresh_hz)).fact()),
                ("colorBits", num(cur.map(|c| c.color_bits)).fact()),
                // `DISPLAY_DEVICE_PRIMARY_DEVICE` = 0x4（**不是** 0x2；hanxi 用错那一枚
                // 导致它主屏格恒假，本家实测 flags=0x5 时主屏判真）
                (
                    "primary",
                    Cell::Has(
                        if m.device.state_flags & 0x4 != 0 {
                            "是"
                        } else {
                            "否"
                        }
                        .to_string(),
                    )
                    .fact(),
                ),
            ])
        })
        .collect())
}

fn volumes() -> Result<Vec<Row>, String> {
    let list = bg_win32::volume::enumerate().map_err(|e| e.to_string())?;
    if list.is_empty() {
        return Err("GetLogicalDrives 掩码为空（这台机器不可能一个盘都没有）".to_string());
    }
    Ok(list
        .iter()
        .map(|v| {
            let (label, fs) = match &v.identity {
                bg_win32::volume::Probe::Ready(i) => {
                    (Cell::Has(i.label.clone()), Cell::Has(i.file_system.clone()))
                }
                bg_win32::volume::Probe::Failed { api, code } => {
                    let e = Cell::Broken(format!("{api} 失败 code={code:#010X}"));
                    (e, Cell::Broken(format!("{api} 失败 code={code:#010X}")))
                }
            };
            let (total, free) = match &v.space {
                bg_win32::volume::Probe::Ready(s) => (
                    Cell::Has(s.total_bytes.to_string()),
                    Cell::Has(s.free_bytes.to_string()),
                ),
                bg_win32::volume::Probe::Failed { api, code } => (
                    Cell::Broken(format!("{api} 失败 code={code:#010X}")),
                    Cell::Broken(format!("{api} 失败 code={code:#010X}")),
                ),
            };
            Row(vec![
                ("letter", Cell::Has(format!("{}:", v.letter)).fact()),
                // 卷标为空是合法事实（没起名的盘），但 `Probe::Ready` 里空串仍走 ValueAbsent 档：
                // 那与"读这个盘失败"仍然不同一档（后者带 api 与错误码）
                ("label", label.fact()),
                ("fileSystem", fs.fact()),
                (
                    "type",
                    Cell::Has(drive_type_word(v.drive_type).to_string()).fact(),
                ),
                ("totalBytes", total.fact()),
                ("freeBytes", free.fact()),
            ])
        })
        .collect())
}

fn network() -> Result<Vec<Row>, String> {
    let list = bg_win32::netif::adapters().map_err(|e| e.to_string())?;
    if list.is_empty() {
        return Err(
            "GetAdaptersAddresses 成功但返回 0 个适配器（这台机器不可能一个网卡都没有）"
                .to_string(),
        );
    }
    Ok(list
        .iter()
        .map(|a| {
            let mac = if a.mac.is_empty() {
                Cell::ValueAbsent
            } else {
                Cell::Has(
                    a.mac
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join("-"),
                )
            };
            Row(vec![
                ("name", Cell::Has(a.name.clone()).fact()),
                // hanxi 的 `description` 格全包零赋值（`report.go:91` 声明了没人填）⇒ 本家有真来源，
                // 这一格不再是 NotCollected。**这是百工侧比一手多出来的一格**，在此点名。
                ("description", Cell::Has(a.description.clone()).fact()),
                ("mac", mac.fact()),
                ("mtu", Cell::Has(a.mtu.to_string()).fact()),
                // `IfOperStatusUp` = 2
                (
                    "up",
                    Cell::Has(if a.oper_status == 2 { "是" } else { "否" }.to_string()).fact(),
                ),
                // `IF_TYPE_SOFTWARE_LOOPBACK` = 24；`IF_TYPE_ETHERNET_CSMACD` = 6 之类不算环回
                (
                    "loopback",
                    Cell::Has(if a.if_type == 24 { "是" } else { "否" }.to_string()).fact(),
                ),
                (
                    "addresses",
                    Cell::Has(
                        a.addresses
                            .iter()
                            .filter_map(|u| u.address.text.clone())
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                    .fact(),
                ),
            ])
        })
        .collect())
}

/// `bg_win32::wifi::query_profiles` → `wifi::ReportView` 的投影件（D57a ③）。
///
/// **只做搬运**：四态（`saved`/`vacant`/`no-interface`/`unreadable`）与五档密钥状态
/// （present/absent/protected/unreadable/refused）的话术全部来自 `bg-win32` 单源
/// （`Outcome::says` / `KeyState::says`），适配层一个字都不重写 —— 重写就是第二套话术（档案 #2）。
/// 明文密码只在 `KeyState::Present` 那一档带出，且**只上屏不入日志**（日志走
/// `Profile::safe_log_line`，那条只含 ssid/security/档位，判据在 `bg-win32/tests/wifi.rs`）。
pub struct WifiProbeView;

impl bg_modules::wifi::WifiProbe for WifiProbeView {
    fn query(&self) -> Result<bg_modules::wifi::ReportView, String> {
        use bg_win32::wifi::{KeyState, Outcome};
        let outcome = bg_win32::wifi::query_profiles().map_err(|e| e.to_string())?;
        let rows = outcome
            .profiles()
            .iter()
            .map(|pr| bg_modules::wifi::ProfileView {
                ssid: pr.ssid.clone(),
                security: pr.security.clone(),
                key_tier: pr.key.tier(),
                password: match &pr.key {
                    KeyState::Present(p) => Some(p.clone()),
                    _ => None,
                },
                key_says: pr.key.says(),
            })
            .collect();
        Ok(bg_modules::wifi::ReportView {
            verdict: match outcome {
                Outcome::Saved(_) => "saved",
                Outcome::Vacant => "vacant",
                Outcome::NoInterface => "no-interface",
                Outcome::Unreadable(_) => "unreadable",
            },
            rows,
            says: outcome.says(),
        })
    }
}

// ── wsl 取数/执行件适配（D57a ⑪ 首片的装配根半边）────────────────
//
// **只做搬运**：四档 verdict、六档 stage 与全部话术都取 `bg_win32::wsl` 单源
// （`ListOutcome::verdict/says`、`ActionReceipt::says`），适配层一个字都不重写 ——
// 重写就是第二套话术（档案 #17 的谎报形状）。`running_from_list` 是启发降级的**自曝位**，
// 必须原样带下去，不许悄悄演成名单实证（红线 4 的接缝侧）；`issued`/`confirmed` 两位分立
// 同理（红线 3）。`Err` 侧只允许"子进程起不来/非 Windows"这一种执行故障原文，绝不把
// "没装""读不出"折成错误（那是 ListOutcome 的档位，不是错误）。

/// `bg_win32::wsl::list_distros` → `wsl::ListView`。
pub struct WslListView;

impl bg_modules::wsl::WslSource for WslListView {
    fn list(&self) -> Result<bg_modules::wsl::ListView, String> {
        use bg_win32::wsl::ListOutcome;
        let outcome = bg_win32::wsl::list_distros().map_err(|e| e.to_string())?;
        let rows = outcome
            .distros()
            .iter()
            .map(|d| bg_modules::wsl::DistroView {
                name: d.name.clone(),
                state_text: d.state_text.clone(),
                version: d.version.clone(),
                running: d.running,
                is_default: d.is_default,
            })
            .collect();
        // 自曝位只有 Installed 档有意义；其余档位一律 false（没有"名单实证"可宣称）
        let running_from_list = matches!(outcome, ListOutcome::Installed(_, true));
        Ok(bg_modules::wsl::ListView {
            verdict: outcome.verdict(),
            rows,
            running_from_list,
            says: outcome.says(),
        })
    }
}

/// `bg_win32::wsl::{start_distro, stop_distro}` → `wsl::ReceiptView`。
pub struct WslActionView;

impl bg_modules::wsl::WslActions for WslActionView {
    fn start(&self, name: &str) -> Result<bg_modules::wsl::ReceiptView, String> {
        Ok(receipt_view(
            bg_win32::wsl::start_distro(name).map_err(|e| e.to_string())?,
        ))
    }
    fn stop(&self, name: &str) -> Result<bg_modules::wsl::ReceiptView, String> {
        Ok(receipt_view(
            bg_win32::wsl::stop_distro(name).map_err(|e| e.to_string())?,
        ))
    }
}

fn receipt_view(r: bg_win32::wsl::ActionReceipt) -> bg_modules::wsl::ReceiptView {
    // 话术先取（`says()` 借 `&self`，`detail` 随后被搬走，顺序反了就是一处部分移动错误）
    let says = r.says();
    bg_modules::wsl::ReceiptView {
        stage: r.stage,
        issued: r.issued,
        confirmed: r.confirmed,
        detail: r.detail,
        says,
    }
}

// ── markeron 信使件适配（批 G-1c 的装配根半边）────────────────
//
// 方言层只声明"要再拉起一次"，路径由 `Command::Module` 那一支补进 args（见该处注释）；
// 真正的"不受治理的一次性拉起"住在 `bg_process::messenger::spawn_untracked`。
// 这一层**只做搬运**：把 `bg_artifact`/`bg_win32` 的错误原文转成 `String`，
// 不加话术、不吞态、不重试（hanxi `messenger.go:22-26` 也是"起不来就报错，别的什么都不做"）。

/// 官网对照的出网件（接缝签名 `releases(tool)` 里没有 `Cancel` ⇒ 每颗新造一颗永不置位的，
/// 见 `get_one` 里那条偏差注）。`Default` 手写而不用 `#[derive]`：derive 出来的构造函数
/// 会被"取数件都长什么样"这类全表扫判据当成同形制成员数进去（2026-12-07 就红过一次：
/// `self_version` 的 UA 扫描把我测试里的 `"baigong/test"` 当成第二份版本真相）。
impl Default for EnvUpstream {
    fn default() -> Self {
        Self {
            cache: std::sync::Mutex::new(std::collections::BTreeMap::new()),
        }
    }
}

pub struct MarkerMessengerView;

impl bg_modules::markeron::MarkerMessenger for MarkerMessengerView {
    fn spawn_second_instance(&self, exe: &std::path::Path) -> Result<(), String> {
        bg_process::messenger::spawn_untracked(exe)
            .map(|_pid| ())
            .map_err(|e| e.to_string())
    }
}

// ── lan 取数件适配（D57a ⑥ 的装配根半边）────────────────
//
// 方言层**永不直接发包**（D60 的边表裁决：`bg-modules ↛ bg-win32`），四态映射在这层做完整搬运：
// `Alive`/`NoResponse`/`Timeout`/`Refused` 与 `lan::scan::ProbeOutcome` 一一对应、**不互折** ——
// "探测发不出去"绝不演成"这台没人在线"（同 portkill"查不到 ≠ 没人占"的纪律）。
//
// MAC 的一手在邻居表（`GetIpNetTable2`）。hanxi 的口径是"扫前拉一次、扫完再拉一次补 MAC"
// （`lan/service.go:282`/`:387`），而本家的接缝只有一颗 `probe(ip)`、**没有整趟扫描的起止钩子**
// ⇒ 改成带时限的 ARP 缓存（同一份表 ≤1s 复用；`Alive` 而缓存里没有 MAC 时立刻强拉一次）。
// 这是有意的形制偏离、不是漏做：效果同"补 MAC"，代价是每趟可能多读几次表。
// 读表失败返回**空表且不写缓存** —— 写进去会把一次 IO 抖动放大成"整趟都没 MAC"的假象。
#[derive(Default)]
pub struct LanProbeEngine {
    arp: std::sync::Mutex<
        Option<(
            std::time::Instant,
            std::collections::BTreeMap<std::net::Ipv4Addr, String>,
        )>,
    >,
}

impl LanProbeEngine {
    /// 邻居表 MAC 供给（`Neighbor::is_online_evidence()` 已把"判定档命中 + 有 MAC + 非多播组档"
    /// 三条收在取数件里，这里不重复判一遍，也不许放宽）。
    fn mac_supply(&self, force: bool) -> std::collections::BTreeMap<std::net::Ipv4Addr, String> {
        use std::collections::BTreeMap;
        use std::time::{Duration, Instant};
        const ARP_TTL: Duration = Duration::from_secs(1);
        {
            let guard = self.arp.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((at, map)) = guard.as_ref() {
                if !force && at.elapsed() <= ARP_TTL {
                    return map.clone();
                }
            }
        }
        match bg_win32::lanprobe::neighbors() {
            Ok(rows) => {
                let map = bg_win32::lanprobe::mac_supply(&rows);
                *self.arp.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((Instant::now(), map.clone()));
                map
            }
            Err(_) => BTreeMap::new(),
        }
    }
}

impl bg_modules::lan::scan::LanProbe for LanProbeEngine {
    fn probe(
        &self,
        ip: std::net::Ipv4Addr,
        cancel: &bg_artifact::Cancel,
    ) -> bg_modules::lan::scan::ProbeOutcome {
        use bg_modules::lan::scan::ProbeOutcome as O;
        use bg_win32::lanprobe::EchoVerdict as V;
        // 派发前方言层的 worker 已经查过取消位（`lan/scan.rs::worker` 领活之前先查，
        // 命中就**不再派发**）。这里这一眼只管"探测在飞时用户按了取消"的尾巴：
        // 宁可不发这一枪，也不把没发出去的探测计成"发了但无反应"。
        if cancel.is_cancelled() {
            return O::Refused;
        }
        match bg_win32::lanprobe::ping(ip, bg_win32::lanprobe::PROBE_TIMEOUT_MS) {
            Ok(V::Alive { rtt_ms }) => {
                let mut mac = self.mac_supply(false).get(&ip).cloned();
                if mac.is_none() {
                    // hanxi `:387` 的"扫完再拉一次补 MAC"在本家落到这一格里
                    mac = self.mac_supply(true).get(&ip).cloned();
                }
                O::Alive { rtt_ms, mac }
            }
            Ok(V::NoResponse { .. }) => O::NoResponse,
            Ok(V::Timeout) => O::Timeout,
            // `Err` = 取数件本身报错（句柄/参数问题），与"回包说发不出去"同一档：
            // 都是**探测没成行**，不许折进 NoResponse（那会被读成"这台机器没人"）。
            Ok(V::Refused { .. }) | Err(_) => O::Refused,
        }
    }

    /// 本机 IP 集合（在线行的 `isSelf` 标记用）。取数失败回空表 = **不产出 isSelf**，
    /// 这是方言层 trait 默认档的语义（`scan.rs:58-61`），不是把失败演成"这台没有本机地址"。
    fn self_ips(&self) -> Vec<std::net::Ipv4Addr> {
        bg_win32::lanprobe::self_ips().unwrap_or_default()
    }
}

/// 本机网段清单 = 范围红线的**放行依据**（`lan/subnet.rs:183 ip_allowed` 在 RFC1918 ∪ 回环 ∪
/// 链路本地之外，只放行这里列出的段）。形制：网卡表每枚 IPv4 单播地址按 `prefix_len` 折一段 CIDR。
///
/// 三条如实：① 读表失败 ⇒ 空清单，红线只按公共那几条放行（**fail-closed**，不因为取数失败
/// 就放行公网段）；② `OnceLock` 注入 ⇒ 本清单是**启动时刻的快照**，中途换网/插拔网卡不自动更新，
/// 重启才重取（这条是接缝形状决定的，不是偷懒）；③ 前导长度 >32 的行直接跳过（形状不认就不折成段）。
fn lan_local_nets() -> Vec<bg_modules::lan::subnet::Range> {
    use bg_modules::lan::subnet::Range;
    local_v4_ranges()
        .into_iter()
        .map(|(first, last)| Range { first, last })
        .collect()
}

/// 同一份算法的**唯一**落点:网卡表每枚 IPv4 单播地址按 `prefix_len` 折一段 CIDR,返回
/// `(首, 尾)`。lan 的范围红线与 portscan 的范围红线共用这一枚(`redline::Net` 与
/// `subnet::Range` 是同一形状的两个方言侧别名)—— 分成两份写就是 §6.7"同一规则写两遍"
/// 的现行案例:改一处、漏一处,屏上就是一家放行另一家拦。
fn local_v4_ranges() -> Vec<(u32, u32)> {
    let adapters = match bg_win32::netif::adapters() {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for ad in adapters {
        for uc in ad.addresses {
            if !uc.address.is_v4() {
                continue;
            }
            let Some(text) = uc.address.text.as_deref() else {
                continue;
            };
            let Ok(ip) = text.parse::<std::net::Ipv4Addr>() else {
                continue;
            };
            if uc.prefix_len > 32 {
                // 形状不认就不折成段 —— 绝不拿 0 凑一段"整段都放行"的假范围
                continue;
            }
            let v = u32::from(ip);
            let mask = if uc.prefix_len == 0 {
                0
            } else {
                u32::MAX << (32 - uc.prefix_len)
            };
            out.push((v & mask, v | !mask));
        }
    }
    out.sort_by_key(|r| r.0);
    out
}

/// portscan 的本机网段清单(范围红线放行依据,形状 = `portscan::redline::Net`)。
fn portscan_local_nets() -> Vec<bg_modules::portscan::redline::Net> {
    use bg_modules::portscan::redline::Net;
    local_v4_ranges()
        .into_iter()
        .map(|(first, last)| Net { first, last })
        .collect()
}

// ── envcheck 取数件适配（D57a ⑨ 的装配根半边）──────────────────────────
//
// 方言层（`bg_modules::envcheck`）声明三枚只读接缝，取数件全在这一层（D60 的依赖边裁决）。
// 本批**只接 `DetectProbe` 一枚**：
//   · `DiskProbe` 要那张"每个工具的已知目录"表，一手在 hanxi `internal/modules/envcheck/diskusage/`，
//     照抄那张表是一件独立的活（十几个目录 + 各自的 verdict 口径），**没抄完之前不注入** ——
//     注入一个凭印象的目录表，屏上就会把"这台没这个目录"说成事实（§0）。
//   · `UpstreamProbe` 要"工具 → 上游仓库/发布页"的对照表，一手在 hanxi `.../remoteversion/`，
//     同理**未接**；方言层对未注入那一格的设计就是**缺件档**（`detached_missing`），
//     不会演成"没有新版"。
// ⇒ 所以 `tools.detect` / `git.config` 今天给真数据，`disk.usage` / `upstream.query` 给缺件回执。

/// 单次版本探测的空闲上限：**复用 D48 那个 15 秒档**，不在方言层之外造第二个数。
const ENV_PROBE_IDLE_MS: u64 = 15_000;

/// 在**给定的 PATH 串**里找一个工具的可执行形制（纯函数：判据吃临时目录造 fixture，
/// 不去改进程环境变量 —— 改 PATH 会和同进程里其它测试互踩）。
///
/// **§6.7 第 12 条办结**：扩展名顺序原来是 `"" → .exe → .cmd → .bat`，也就是**先试无扩展名**。
/// Node 在 Windows 同目录放出 `npm`（给 sh 用的脚本）、`npm.cmd`、`npm.ps1`，拿到那个裸名脚本去
/// `CreateProcessW` 就是 `os error 193`「%1 不是有效的 Win32 应用程序」——2026-12-07 接线 npm
/// 执行件时当场撞到。hanxi 侧不会踩，是因为 Go 的 `LookPath` 按 PATHEXT 只回可执行形制
/// （`npmtool/npmcmd.go:27`）。⇒ 顺序改成**可执行优先**：`.exe → .cmd → .bat → ""`；
/// 裸名留在最后当兜底（POSIX 风格 PATH 里真有可直接执行的裸名时仍然找得到，不许堵死）。
fn which_shape_in(path: &str, name: &str) -> Option<(std::path::PathBuf, bool)> {
    if name.is_empty() || name.contains(['/', '\\']) {
        // 名称里带路径分隔符就不是"PATH 上的工具名",直接不认(不拿它当相对路径去撞)
        return None;
    }
    for dir in std::env::split_paths(path) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        // 位 = 找回来了要不要经 `cmd /C` 包一层:`.cmd/.bat` 要,`.exe` 与裸名不要
        for (ext, wrap) in [(".exe", false), (".cmd", true), (".bat", true), ("", false)] {
            let cand = dir.join(format!("{name}{ext}"));
            if cand.is_file() {
                return Some((cand, wrap));
            }
        }
    }
    None
}

/// 只要路径文本的一层薄封装（`which_shape_in` 的顺序位是**唯一真相**，这里不再排第二遍）。
fn which_on_path_in(path: &str, name: &str) -> Option<String> {
    which_shape_in(path, name).map(|(p, _)| p.to_string_lossy().into_owned())
}

/// 进程 PATH 上的薄封装（判据不吃这层，吃上面的纯函数）。
fn which_on_path(name: &str) -> Option<String> {
    std::env::var_os("PATH").and_then(|p| which_on_path_in(&p.to_string_lossy(), name))
}

/// 跑一次性命令并取回 stdout+stderr 合并文本，带空闲上限。
///
/// 两条通道都用**读线程**收：`Stdout` 管道写满时子进程会阻塞，
/// 主线程若只 `try_wait` 就会把"输出很多"的合法情况误判成超时（实测过的坑）。
/// 跑一个只读探测子进程：15 秒**空闲预算**（`ENV_PROBE_IDLE_MS`），回 `(成功位, 合并输出, 超时位)`。
///
/// 超时位是本轮补上的（§6.7 第 11 条）：旧实现注释写着"timed_out 这一位必须带出去"，代码却
/// `return Ok((true, ""))` —— 调用方把"15 秒没回"读成"跑成了、没话说"，屏上表现是版本格空白，
/// 而不是"探测超时"。那是把故障说成没有，正是 §0 禁句那一族。
fn run_capped(exe: &str, args: &[&str], budget_ms: u64) -> Result<(bool, String, bool), String> {
    use std::io::Read;
    let mut child = std::process::Command::new(exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("起不了 {exe}: {e}"))?;
    let mut out = child
        .stdout
        .take()
        .ok_or_else(|| "stdout 管道没接上".to_string())?;
    let mut err = child
        .stderr
        .take()
        .ok_or_else(|| "stderr 管道没接上".to_string())?;
    let th = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let te = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(budget_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    // kill 之后两个读线程的管道必关,join 拿得到已经读到的部分;
                    // 超时位必须带出去:`git_config` 的失败档要分"跑挂了"与"15 秒没回"
                    let so = th.join().unwrap_or_default();
                    let se = te.join().unwrap_or_default();
                    let partial = if se.trim().is_empty() {
                        so
                    } else if so.trim().is_empty() {
                        se
                    } else {
                        format!("{so}{se}")
                    };
                    return Ok((false, partial, true));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => return Err(format!("等不了 {exe}: {e}")),
        }
    };
    let stdout = th.join().unwrap_or_default();
    let stderr = te.join().unwrap_or_default();
    let merged = if stderr.trim().is_empty() {
        stdout
    } else if stdout.trim().is_empty() {
        stderr
    } else {
        format!("{stdout}{stderr}")
    };
    Ok((status.success(), merged, false))
}

/// npm 装/升执行件（D57b ⑩ 的装配根半边）。契约逐字照 hanxi `envcheck/npmtool/npmcmd.go`：
/// · **预算 10 分钟**（`:18`/`:39`）—— 与只读探测那枚 15 秒空闲档（`ENV_PROBE_IDLE_MS`）**故意不同**：
///   这里是一次全局安装的总预算，不是"链路还在动就继续"的空闲判定；
/// · env 追加 `npm_config_progress=false`、`npm_config_fund=false`（`:46-47`）——
///   进度条那些 `\r` 混进输出就没法读；
/// · stdout+stderr 合并、只留**尾 1200B**（`:50-64`/`:93-120`）；
/// · 四条失败话术**原文**照抄：`未在 PATH 中找到 npm，请先安装 Node.js`（`:44`）、
///   `启动 npm 失败: {err}`（`:60`）、`npm {argv} 超时（最长 10m0s，共 {n} 行输出）`（`:70`）、
///   `npm {argv} 执行失败: {err}`（`:73`）。
///
/// **超时不许演成"跑完了"**：本文件既有的 `run_capped` 在超时那一支返回
/// `Ok((true, ""))`（注释说要带 timed_out 位、代码没带 —— 那是**检测半边**的现行缺陷，
/// 已记台账待办，本件不跟着抄）：这里超时一律走 `Err` 带 hanxi 那句原文。
pub struct EnvNpmRunner;

/// 一次 npm 调用的总预算（hanxi `npmcmd.go:18`/`:39`：10 分钟）。
const NPM_BUDGET_MS: u64 = 10 * 60 * 1000;
/// 合并输出只留尾部这么多字节（hanxi `npmcmd.go:50-64`）。
const NPM_TAIL_BYTES: usize = 1200;

/// npm 在本机的**可执行形制**（路径 + 要不要经 `cmd /C` 包一层）。
///
/// 为什么不能直接 `CreateProcessW` 那个裸名 `npm`：Node 在 Windows 同目录放三件
/// —— `npm`(给 sh 用的脚本)、`npm.cmd`、`npm.ps1`，拿裸名去起进程就是
/// `os error 193`「%1 不是有效的 Win32 应用程序」（2026-12-07 接线 npm 执行件时当场撞到）。
/// hanxi 侧不会踩是因为 Go 的 `LookPath` 按 PATHEXT 只回可执行形制（`npmcmd.go:27`）。
///
/// ⇒ 顺序与"要不要 `cmd /C`"两件事**共用 `which_shape_in` 那一枚**（§6.7 第 12 条办结后，
/// 共享的 `which_on_path` 已经是可执行优先）。这里不再排第二遍顺序 —— 排两遍就是
/// "同一规则写两遍"，改一处漏一处就是 §6.7 那一族的现行形状。
/// `.cmd/.bat` 经 `cmd /C` 的口径同 hanxi `npmcmd.go:79-90`。
fn npm_executable() -> Option<(std::path::PathBuf, bool)> {
    std::env::var_os("PATH").and_then(|p| which_shape_in(&p.to_string_lossy(), "npm"))
}

// ── envcheck 官网对照适配器（D57a ⑨ 上半的装配根半边）──────────────────
//
// 解析层住在 `bg_modules::envcheck::upstream`（零 IO、零网络；六家的"什么算正式版"
// 逐字对旧仓 `*version/remote.go`，判据在 `envcheck_upstream.rs`）。这一层只做旧仓里
// 也归取数侧的三件事：**出网、TTL 缓存、失败降级**。规则一个字都不在这里重写。
//
// 缓存口径逐字对旧仓 `remoteversion/cache.go:10-11`（新鲜期 10 分钟，期内零网络）与
// `:44-52`（过期后重取失败 ⇒ 回吐旧数据并把每行 `stale` 置真）；**从未成功过**才 Err。
// 两档失败（Timeout / Failed 原文）都不许折成 `Ok(空)` —— 空列表在方言层会演成
// "官网没有更新版"，那是红线③（`collect.rs:492-497` 的契约原文）。

/// 官网 host 白名单：逐家一手对旧仓端点常量（本机 grep 出来的，不是记忆）——
/// git=`api.github.com`(`gitversion/remote.go:16`)、go=`go.dev`(`goversion/remote.go:16`)、
/// node=`nodejs.org` + `raw.githubusercontent.com`(`nodeversion/remote.go:18-19`)、
/// python=`www.python.org` + `devguide.python.org`(`pythonversion/remote.go:18-19`)、
/// dotnet=`builds.dotnet.microsoft.com`(`dotnetversion/remote.go:20`)、
/// java=`api.adoptium.net` + `adoptium.net`(`javaversion/remote.go:17`)。
/// 旧仓另外还出现过 `git-scm.com` / `dotnet.microsoft.com` 两枚**下载页** host
/// （`gitversion/remote.go:17` 等）⇒ 一并列入，但 `upstream::plan` 今天不向它们发请求
/// （下载页只作为常量下发给屏上"去哪下"那一格）。
const UPSTREAM_ALLOWED_HOSTS: &[&str] = &[
    "api.github.com",
    "go.dev",
    "nodejs.org",
    "raw.githubusercontent.com",
    "www.python.org",
    "devguide.python.org",
    "builds.dotnet.microsoft.com",
    "api.adoptium.net",
    "adoptium.net",
    "git-scm.com",
    "dotnet.microsoft.com",
];

/// 新鲜期：旧仓 `remoteversion/cache.go:11` `CacheTTL = 10 * time.Minute` 逐字等价。
const UPSTREAM_TTL: std::time::Duration = std::time::Duration::from_secs(600);

/// 官网对照的出网件。缓存按工具分桶（旧仓 `Cache` 也是每家一枚），
/// 同一颗 `Mutex` 兼当并发合并（旧仓全程持锁 ⇒ 同刻两个请求只发一趟网络）。
pub struct EnvUpstream {
    cache: std::sync::Mutex<
        std::collections::BTreeMap<
            String,
            (
                std::time::Instant,
                bg_modules::envcheck::collect::UpstreamView,
            ),
        >,
    >,
}

impl EnvUpstream {
    /// 新鲜期内的旧读数（期内**零网络**，与旧仓 `cache.go:36` 同判据）。
    fn fresh(&self, tool: &str) -> Option<bg_modules::envcheck::collect::UpstreamView> {
        let guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let (at, view) = guard.get(tool)?;
        if at.elapsed() < UPSTREAM_TTL {
            Some(view.clone())
        } else {
            None
        }
    }

    /// 过期重取失败时的旧数据（`cache.go:44-52`：回吐旧数据，但每行必须标 stale）。
    fn stale_copy(&self, tool: &str) -> Option<bg_modules::envcheck::collect::UpstreamView> {
        let guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let (_, view) = guard.get(tool)?;
        let mut v = view.clone();
        for r in v.releases.iter_mut() {
            r.stale = true;
        }
        Some(v)
    }

    fn remember(&self, tool: &str, view: &bg_modules::envcheck::collect::UpstreamView) {
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(tool.to_string(), (std::time::Instant::now(), view.clone()));
    }

    /// 一次出网：逐跳复验（scheme=https ∧ host 在白名单），失败原文透传。
    fn get_one(&self, req: &bg_modules::envcheck::upstream::Request) -> Result<String, String> {
        use bg_artifact::fetch::{http_get_text_pinned, GetFail};
        // 接缝签名里没有 Cancel（`collect.rs:492-497` 的 `releases(tool)` 只有工具名）
        // ⇒ 这一路今天**不可取消**，每颗新造一颗永不置位的 Cancel。这是有意的偏差，
        // 已记在 §7.3：官网查询最长 12 秒×跳数，屏上"取消"对它暂不生效（不谎称生效）。
        let cancel = bg_artifact::Cancel::default();
        // UA 与 publicip 那族同源（`bootstrap.rs:4700` 用的就是这一枚）：分两枚就会
        // 出现"诊断类源答得上、官网类源答不上"这种查不出原因的账。
        match http_get_text_pinned(
            &req.url,
            &cancel,
            req.max_bytes,
            "curl/8.0.0",
            UPSTREAM_ALLOWED_HOSTS,
        ) {
            Ok(text) => Ok(text),
            Err(GetFail::Timeout) => Err(format!("官网查询超时：{}", req.url)),
            Err(GetFail::Failed(detail)) => Err(format!("{detail}（源 {}）", req.url)),
        }
    }

    /// 真取一趟：第一批端点 → 解析 → （java 的第二批）→ 本机线置顶 → 压平成接缝形状。
    fn fetch(&self, tool: &str) -> Result<bg_modules::envcheck::collect::UpstreamView, String> {
        use bg_modules::envcheck::collect::{Release, UpstreamView};
        use bg_modules::envcheck::upstream as up;
        let reqs = up::plan(tool);
        if reqs.is_empty() {
            // 未取证的家：宁可 Err，也不许顺手接上（判据 dispatch_refuses_sources_that_were_not_transcribed）
            return Err(format!("{tool} 没有取证的官网端点表"));
        }
        let mut bodies = Vec::with_capacity(reqs.len());
        for r in &reqs {
            bodies.push(self.get_one(r)?);
        }
        let today = utc_today();
        // 本机版本今天拿不到：接缝 `releases(tool)` 不带你装的是什么，而置顶需要它。
        // ⇒ 传空串，`ordering::prioritize_local_line` 对解不出的本机线**不动顺序**
        //（判据 `local_line_prioritization_moves_only_the_matching_channel` 钉着），
        // 代价是"你装 1.25 线时把 1.26 排前面"这一条旧仓行为今天不复现 —— 记 §7.3，不装成已做。
        let mut reading = up::parse(tool, &today, "", &bodies)?;
        if let Some(features) = reading.pending.take() {
            // java 的第二批：feature 线是第一批读出来的，端点按线派生。
            let mut pages: Vec<(u64, String)> = Vec::with_capacity(features.len());
            for f in &features {
                let req = up::Request {
                    url: up::java::feature_endpoint(*f),
                    headers: up::java::HEADERS,
                    max_bytes: up::java::PAGE_MAX_BYTES,
                };
                pages.push((*f, self.get_one(&req)?));
            }
            let borrowed: Vec<(u64, &str)> = pages.iter().map(|(f, b)| (*f, b.as_str())).collect();
            reading.channels = up::java::channels(&borrowed)?;
        }
        up::ordering::prioritize_local_line(&mut reading.channels, "", tool);
        Ok(UpstreamView {
            releases: reading
                .channels
                .iter()
                .flat_map(|c| c.releases.iter())
                .map(|r| Release {
                    version: r.version.clone(),
                    published: r.published.clone(),
                    stale: false,
                })
                .collect(),
            fetched_at_ms: Some(epoch_ms()),
        })
    }
}

impl bg_modules::envcheck::collect::UpstreamProbe for EnvUpstream {
    fn releases(&self, tool: &str) -> Result<bg_modules::envcheck::collect::UpstreamView, String> {
        if let Some(view) = self.fresh(tool) {
            return Ok(view);
        }
        match self.fetch(tool) {
            Ok(view) => {
                self.remember(tool, &view);
                Ok(view)
            }
            Err(why) => match self.stale_copy(tool) {
                // 过期 + 重取失败 = 旧数据带 stale 标记（旧仓 stale-if-error），
                // 这不是"查询成功"，屏上必须能看出它是旧的
                Some(stale) => Ok(stale),
                None => Err(why),
            },
        }
    }
}

/// UTC 今日 `YYYY-MM-DD`（旧仓各家按 `time.Now().UTC()` 判开线/收线与 eol 过期）。
/// 手写 civil 算法（Howard Hinnant 的 days_from_civil 逆运算）而不引 chrono：
/// 本仓零日期库依赖，为一枚日期串新引一整族是不成比例的代价。
fn utc_today() -> String {
    civil_from_days((epoch_ms() / 1000) / 86_400)
}

/// 纯函数：UTC epoch 天数 -> `YYYY-MM-DD`（判据直接钉已知日期，含闰日与世纪年）。
fn civil_from_days(days: u64) -> String {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// ── envcheck 空间家底适配器（D57a ⑨ 第三枚接缝，D57b 收口）────────────────
//
// 目录表**单源在 `bg_modules::envcheck::facts::DISK_RULES`**（十五条 × 七字段逐字对
// hanxi `diskusage/diskusage.go:76-85`/`:139-263`，判据在 `envcheck_spec`）。这里只做
// "三档取数 + 度量"，一个字都不再抄规则 —— 抄第二遍就是 §6.7"同一规则写两遍"那一族。
//
// 三档纪律照 hanxi `collectWith`/`measureDir`（`diskusage.go:94-117`）：
// env → 工具自述命令 → 回退配方；每档拿不到就**降下一档**；最终路径不存在 ⇒
// `exists:false` 的行照实回（灰列语义），**绝不臆造一个 0 字节的"家底"**。
// 预算三个数也照旧仓且**引用 facts 常量**：单目录 8s（`diskusage.go:47`）、
// 推导命令 5s 子超时（`defaultRun:331-333`）、整场 30s（`diskusage_service.go:16`）。

/// 三档取数的**纯函数版**：env 与命令两档都从外面喂进来，于是判据能离线钉住
/// 档位顺序、失败话术拦截与回退配方，不需要真跑任何工具。
/// `None` = 三档都拿不到 ⇒ 这一行**不列**（hanxi 也是跳过，不写假路径）。
///
/// `cmd` 那一档只负责"给定参数、回**原始合并输出**"（`None` = 跑不成/超时）；
/// 读法与失败话术拦截都在本函数内部做 —— 为的是这两件事能被离线判据钉住，
/// 而不是藏在适配器里混过去。
fn disk_resolve(
    rule: &bg_modules::envcheck::facts::DirRule,
    exe: &str,
    env: &dyn Fn(&str) -> Option<String>,
    cmd: &dyn Fn(&[&str]) -> Option<String>,
) -> Option<String> {
    use bg_modules::envcheck::facts::{CmdRead, Fallback};
    // 工具自述命令的输出读法（hanxi `diskusage.go` 两种）：
    // · `FirstLineGuarded`：取首行，命中 "not found" / "Usage:" / 前缀 "Unknown" ⇒ 该档作废
    //   （`diskusage.go:281-294`）—— **拿失败话术当路径就是臆造家底**；
    // · `CutAfterColon`：按首个冒号切尾 + trim（`resolveDotnet:231-234` 的 NuGet 回包形状）。
    fn read_cmd(raw: &str, read: CmdRead) -> Option<String> {
        match read {
            CmdRead::FirstLineGuarded => {
                let line = raw.trim().lines().next()?.trim();
                if line.is_empty()
                    || line.contains("not found")
                    || line.contains("Usage:")
                    || line.starts_with("Unknown")
                {
                    return None;
                }
                Some(line.to_string())
            }
            CmdRead::CutAfterColon => {
                let (_, rest) = raw.split_once(':')?;
                let v = rest.trim();
                (!v.is_empty()).then(|| v.to_string())
            }
        }
    }
    // ① env 档:按序取首个非空
    for k in rule.env_keys {
        if let Some(v) = env(k)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
        {
            return Some(v);
        }
    }
    // ② 工具自述命令档(空表 = 该档跳过;exe 未知也跳过)
    if !rule.cmd.is_empty() && !exe.is_empty() {
        if let Some(v) = cmd(rule.cmd).and_then(|raw| read_cmd(&raw, rule.read)) {
            return Some(v);
        }
    }
    // ③ 回退配方档
    let home = || env("HOME").or_else(|| env("USERPROFILE"));
    let local_app_data = || {
        env("LocalAppData")
            .or_else(|| env("LOCALAPPDATA"))
            .or_else(|| {
                home().map(|h| {
                    format!(
                        "{h}{}AppData{}Local",
                        std::path::MAIN_SEPARATOR,
                        std::path::MAIN_SEPARATOR
                    )
                })
            })
    };
    let join_all = |base: &str, parts: &[&'static str]| -> String {
        let mut p = base.to_string();
        for part in parts {
            p = format!("{p}{}{part}", std::path::MAIN_SEPARATOR);
        }
        p
    };
    let two_up = |e: &str| -> String {
        bg_modules::envcheck::facts::parent_of(&bg_modules::envcheck::facts::parent_of(e))
    };
    match &rule.fallback {
        Fallback::ExeDir => (!exe.is_empty()).then(|| bg_modules::envcheck::facts::parent_of(exe)),
        Fallback::ExeDirJoin(parts) => {
            (!exe.is_empty()).then(|| join_all(&bg_modules::envcheck::facts::parent_of(exe), parts))
        }
        Fallback::LocalAppDataJoin(parts) => {
            local_app_data().map(|b| join_all(b.trim_end_matches(std::path::MAIN_SEPARATOR), parts))
        }
        Fallback::HomeJoin(parts) => {
            // hanxi `resolveJava:222` 口径:家目录拿不到 ⇒ 该行**不列**(不拿空串拼个假路径)
            home()
                .filter(|h| !h.trim().is_empty())
                .map(|h| join_all(h.trim_end_matches(std::path::MAIN_SEPARATOR), parts))
        }
        Fallback::GopathJoin(parts) => {
            // hanxi `resolveGo:156`:GOPATH env(按平台路径分隔符切**首段**) → 否则 `HOME/go`
            let base = env("GOPATH")
                .and_then(|g| {
                    g.split(std::path::MAIN_SEPARATOR)
                        .chain(g.split(';'))
                        .find(|seg| !seg.trim().is_empty())
                        .map(|s| s.to_string())
                })
                .or_else(|| home().map(|h| join_all(&h, &["go"])));
            base.map(|b| join_all(b.trim_end_matches(std::path::MAIN_SEPARATOR), parts))
        }
        Fallback::TwoUpIf(cond) => {
            use bg_modules::envcheck::facts::TwoUpCond;
            if exe.is_empty() {
                return None;
            }
            let exe_dir = bg_modules::envcheck::facts::parent_of(exe);
            match cond {
                // hanxi `resolveJava:216-220`:exe 基名(大小写不敏感)在名单里才取上两级,
                // 否则(如 shim 形态)退回 exe 同级
                TwoUpCond::ExeNamed(names) => {
                    let base = std::path::Path::new(exe)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    if names.iter().any(|n| n.to_lowercase() == base) {
                        Some(two_up(exe))
                    } else {
                        Some(exe_dir)
                    }
                }
                // hanxi `resolveGit:245-253` + `isGitRoot:255-263`:上两级命中任一 marker
                // (文件或目录 stat 成功)才算根;否则退回 exe 同级。dir 为空或 "." 恒不命中
                TwoUpCond::RootHas(markers) => {
                    let up = two_up(exe);
                    let hit = !up.is_empty()
                        && up != "."
                        && markers.iter().any(|m| {
                            let p = format!("{up}{}{m}", std::path::MAIN_SEPARATOR);
                            std::path::Path::new(&p).exists()
                        });
                    Some(if hit { up } else { exe_dir })
                }
            }
        }
    }
}

pub struct EnvDiskProbe;

impl bg_modules::envcheck::collect::DiskProbe for EnvDiskProbe {
    fn usage(
        &self,
        installed: &[(&str, &str)],
    ) -> Vec<bg_modules::envcheck::collect::ToolUsageView> {
        use bg_modules::envcheck::{
            collect::{self, DirView, ToolUsageView},
            facts,
        };
        let started = std::time::Instant::now();
        let scan_budget = std::time::Duration::from_millis(facts::DISK_SCAN_BUDGET_MS);
        let read_env = |k: &str| std::env::var(k).ok();
        let mut out = Vec::new();
        for (name, exe) in installed {
            let rules = facts::disk_rules_for(name);
            if rules.is_empty() {
                // hanxi resolvers 没这一家(如 omp/protoc) ⇒ 不列,不臆造
                continue;
            }
            // 名单与工具名都取规则表里的 `&'static str`,不取入参那把短命引用
            // (`ToolUsageView.tool: &'static str` 的契约;入参 `name` 只是查表的钥匙)
            let tool_name = rules[0].tool;
            let display = collect::DETECTORS
                .iter()
                .find(|d| d.name == *name)
                .map(|d| d.display)
                .unwrap_or(tool_name);
            let mut dirs: Vec<DirView> = Vec::new();
            for r in rules {
                // 第二档只负责"跑出原始文本";读法与话术拦截在 `disk_resolve` 内部
                let run_raw = |args: &[&str]| -> Option<String> {
                    let (ok, text, timed_out) = run_capped(
                        exe,
                        args,
                        bg_modules::envcheck::facts::DISK_CMD_SUB_BUDGET_MS,
                    )
                    .ok()?;
                    (ok && !timed_out).then_some(text)
                };
                let Some(path) = disk_resolve(r, exe, &read_env, &run_raw) else {
                    continue;
                };
                let p = std::path::Path::new(&path);
                let exists = p.is_dir();
                // 整场预算耗尽:行照列(路径是事实),但不度量 —— partial + note 说清
                if started.elapsed() >= scan_budget {
                    dirs.push(DirView {
                        kind: r.kind,
                        label: r.label,
                        path,
                        exists,
                        bytes: 0,
                        files: 0,
                        partial: true,
                        error_count: 0,
                        note: Some(format!(
                            "整场预算 {} 秒耗尽:这一行没有度量",
                            facts::DISK_SCAN_BUDGET_MS / 1000
                        )),
                        verdict: r.verdict,
                    });
                    continue;
                }
                let left = scan_budget.saturating_sub(started.elapsed());
                let budget = std::time::Duration::from_millis(facts::DISK_DIR_BUDGET_MS).min(left);
                let stat = if exists {
                    bg_kernel::dirstats::dir_size_with(
                        p,
                        bg_kernel::dirstats::Limits {
                            budget,
                            ..Default::default()
                        },
                    )
                } else {
                    bg_kernel::dirstats::DirStat::default()
                };
                let note = if !exists {
                    Some("目录不在场(这一档没有家底,不是 0 字节)".to_string())
                } else if stat.partial {
                    Some(format!("预算截断:实际不小于此数(跳过 {} 项)", stat.skipped))
                } else {
                    None
                };
                dirs.push(DirView {
                    kind: r.kind,
                    label: r.label,
                    path,
                    exists,
                    bytes: stat.bytes,
                    files: stat.files,
                    partial: stat.partial,
                    error_count: stat.skipped,
                    note,
                    verdict: r.verdict,
                });
            }
            if dirs.is_empty() {
                continue;
            }
            out.push(ToolUsageView {
                tool: tool_name,
                display,
                dirs,
            });
        }
        out
    }
}

impl bg_modules::envcheck::exec::NpmExec for EnvNpmRunner {
    fn npm_available(&self) -> bool {
        // 唯一允许先于子进程的探测（hanxi `npmcmd.go:27` 的 `exec.LookPath` 同位）
        npm_executable().is_some()
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        use std::io::Read;
        let argv = args.join(" ");
        let Some((npm, wrap)) = npm_executable() else {
            return Err("未在 PATH 中找到 npm，请先安装 Node.js".to_string());
        };
        // `.cmd/.bat` 必须经 `cmd /C`(hanxi `npmcmd.go:79-90` 同一条):
        // 直接 CreateProcessW 一个批处理就是 os error 193
        let mut cmd = if wrap {
            let mut c = std::process::Command::new("cmd");
            c.arg("/C").arg(&npm);
            c
        } else {
            std::process::Command::new(&npm)
        };
        let mut child = cmd
            .args(args)
            .env("npm_config_progress", "false")
            .env("npm_config_fund", "false")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 npm 失败: {e}"))?;
        let mut out = child
            .stdout
            .take()
            .ok_or_else(|| "启动 npm 失败: stdout 管道没接上".to_string())?;
        let mut err = child
            .stderr
            .take()
            .ok_or_else(|| "启动 npm 失败: stderr 管道没接上".to_string())?;
        let th = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = out.read_to_string(&mut s);
            s
        });
        let te = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            s
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(NPM_BUDGET_MS);
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => {
                    if std::time::Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        // 超时是**失败档**，不是"跑完了没话说"。行数取已经读到的部分：
                        // 读线程要等管道关闭才回，这里已经 kill 过，管道必关 —— 但为了
                        // 不阻塞在 join 上，hanxi 那一支的 {n} 用"已收行数"口径给 0 也合法，
                        // 本家选择等两个 join 拿真实行数（kill 之后 read_to_string 会返回）。
                        let lines = th.join().unwrap_or_default().lines().count()
                            + te.join().unwrap_or_default().lines().count();
                        return Err(format!("npm {argv} 超时（最长 10m0s，共 {lines} 行输出）"));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(e) => return Err(format!("启动 npm 失败: {e}")),
            }
        };
        let stdout = th.join().unwrap_or_default();
        let stderr = te.join().unwrap_or_default();
        let merged = if stderr.trim().is_empty() {
            stdout
        } else if stdout.trim().is_empty() {
            stderr
        } else {
            format!("{stdout}{stderr}")
        };
        if !status.success() {
            // hanxi `:73` 的 {err} 是 go 的 `cmd.Wait()` 错误串；Rust 侧同位是退出码
            let code = status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "信号退出".to_string());
            return Err(format!("npm {argv} 执行失败: exit code {code}"));
        }
        // 尾 1200 字节：按字节切，再退回 UTF-8 边界（不切出半个汉字）
        let bytes = merged.as_bytes();
        let tail = if bytes.len() <= NPM_TAIL_BYTES {
            merged
        } else {
            let mut start = bytes.len() - NPM_TAIL_BYTES;
            while start < bytes.len() && !merged.is_char_boundary(start) {
                start += 1;
            }
            merged[start..].to_string()
        };
        Ok(tail)
    }
}

pub struct EnvDetectProbe;

impl bg_modules::envcheck::collect::DetectProbe for EnvDetectProbe {
    fn which(&self, name: &str) -> Option<String> {
        which_on_path(name)
    }

    fn run_version(&self, exe: &str, args: &[&str]) -> Result<String, String> {
        let (ok, text, timed_out) = run_capped(exe, args, ENV_PROBE_IDLE_MS)?;
        if timed_out {
            // 超时是**一种事实**，不是"跑成了没话说"，也不是"这个工具没装"
            return Err(format!("{exe} 探测超时（{ENV_PROBE_IDLE_MS} 毫秒没回）"));
        }
        if !ok && text.trim().is_empty() {
            // 非零退出且一个字都没有:这是"跑成了但没话",交回 Err 让方言层走失败档,
            // 不许在这里替它编一个空 Ok(那会把"跑过"与"跑成"混成一档)
            return Err(format!("{exe} 以非零码退出且无任何输出"));
        }
        Ok(text)
    }

    fn git_config(&self) -> bg_modules::envcheck::collect::GitConfigProbe {
        use bg_modules::envcheck::collect::GitConfigProbe as G;
        let Some(git) = which_on_path("git") else {
            return G::NotFound;
        };
        match run_capped(&git, &["config", "--list", "--global"], ENV_PROBE_IDLE_MS) {
            Err(e) => G::Failed {
                output: String::new(),
                timed_out: false,
                detail: e,
            },
            Ok((true, text, false)) => G::Ok(text),
            Ok((_, text, true)) => G::Failed {
                output: text,
                timed_out: true,
                detail: format!("git config 探测超时（{ENV_PROBE_IDLE_MS} 毫秒没回）"),
            },
            Ok((false, text, false)) if text.trim().is_empty() => G::Failed {
                output: String::new(),
                timed_out: false,
                detail: "git config 非零退出且无输出".to_string(),
            },
            Ok((false, text, false)) => G::Failed {
                output: text,
                timed_out: false,
                detail: "git config 非零退出".to_string(),
            },
        }
    }
}

/// publicip 的出网件（D57a ⑤）：一次性 GET，带取消位、512 B 上限、指定 UA。
///
/// 三条契约都在这一处落地（`publicip::facts::ADAPTER_CONTRACT` 是清单，这里是实现）：
/// · 超时/取消/失败**分档**（`ProbeFail::Timeout` 与 `Failed` 不互折，屏上"超时"话术靠它）；
/// · 正文上限 512 B：超限截断**不是失败**（旧仓 `io.LimitReader` 同口径）；
/// · 非 2xx = 该源没答上，原文进 detail（不冒充空结果）。
pub struct PublicIpProbe;

impl bg_modules::publicip::diag::RemoteProbe for PublicIpProbe {
    fn get(
        &self,
        url: &str,
        cancel: &bg_artifact::Cancel,
    ) -> Result<String, bg_modules::publicip::diag::ProbeFail> {
        use bg_artifact::fetch::{http_get_text, GetFail};
        match http_get_text(url, cancel, 512, "curl/8.0.0") {
            Ok(text) => Ok(text),
            Err(GetFail::Timeout) => Err(bg_modules::publicip::diag::ProbeFail::Timeout),
            Err(GetFail::Failed(detail)) => {
                Err(bg_modules::publicip::diag::ProbeFail::Failed(detail))
            }
        }
    }
}

/// `bg_win32::terminate` → `portkill::kill::KillExec` 的适配件(第④档的杀伤半边)。
///
/// 三指纹复核、能力总闸、令牌消费、拒杀名单再判**全在方言层做完**才走到这里
/// (裁决:方言交判据与形状,装配根只提供引擎件),所以这一层只做两件事:
/// ① 把令牌快照拼成 `TargetInfo` 交 `terminate_target`;② 把 `TerminateReport` 原样投影成
/// `KillReceipt`。**这里不判定任何事、不写任何话术** —— 写了就是第二套杀伤判据。
pub struct TerminateKiller;

impl bg_modules::portkill::kill::KillExec for TerminateKiller {
    fn probe(&self, pid: u32) -> bg_modules::portkill::kill::LiveProbe {
        use bg_modules::portkill::kill::LiveProbe;
        use bg_win32::terminate::{probe_target, Presence, TerminateError};
        let info = match probe_target(pid) {
            Ok(info) => info,
            // `NotFound` 是**真 gone 档**:present/visible 双假、`probe_error` 留 None ——
            // 给它挂一个错误串就是把"没人"说成"读不到"(§0 不许谎报)。
            Err(TerminateError::NotFound { .. }) => {
                return LiveProbe {
                    present: false,
                    visible: false,
                    name: None,
                    image_path: None,
                    started_at_ms: None,
                    deny: None,
                    probe_error: None,
                };
            }
            // 其余档(AccessDenied / Win32 / Unsupported):故障就是故障。
            // **走 `probe_error` 这一位,不借 `deny` 那条道** —— `deny` 的语义是"命中永久拒杀名单",
            // 把"句柄打不开"混进去就是把故障说成名单(档案 #25/#28 那一族)。
            // 方言侧判据:`portkill_spec.rs::probe_failure_tier_never_masquerades_as_deny_list_or_gone`。
            Err(e) => {
                return LiveProbe {
                    present: false,
                    visible: false,
                    name: None,
                    image_path: None,
                    started_at_ms: None,
                    deny: None,
                    probe_error: Some(e.to_string()),
                };
            }
        };
        LiveProbe {
            present: !matches!(info.presence, Presence::Gone),
            visible: !matches!(info.presence, Presence::Gone | Presence::Denied)
                && info.image_path.is_some(),
            name: (!info.name.is_empty()).then(|| info.name.clone()),
            image_path: info.image_path.clone(),
            // 换算单源在引擎侧(`nettab::unix_ms`):适配层自己再写一次
            // `duration_since` 就是第二套时刻口径(档案 #2)。
            started_at_ms: info.started_at.and_then(bg_win32::nettab::unix_ms),
            // 五档各是各的文案,Display 原话整句带上屏(方言层不折叠,这里也不改写)。
            // **不在这里再跑一遍 `KillGate::check`**:`probe_target` 内部已经查过、
            // 把结果落在 `info.denied` 里;查第二遍就是两套判据,两边可能给出两个答案。
            deny: info.denied.as_ref().map(|d| d.to_string()),
            probe_error: None,
        }
    }

    fn kill(
        &self,
        req: &bg_modules::portkill::kill::KillRequest,
    ) -> bg_modules::portkill::kill::KillReceipt {
        use bg_modules::portkill::kill::{KillReceipt, MODES};
        use bg_win32::terminate::{terminate_target, TargetInfo, TerminateMode};
        let mode = if req.mode == MODES[1] {
            TerminateMode::Immediate
        } else {
            TerminateMode::GracefulThenForce {
                grace_ms: req.grace_ms,
            }
        };
        // 令牌快照 → 目标身份。**`denied` 填 None**:引擎闸 1 按实况重查名单,
        // 不采信入参里那份(把快照的"没拒"当今天的"没拒"就是 PID 复用那一族)。
        let token = TargetInfo {
            pid: req.pid,
            name: req.name.clone(),
            image_path: req.image_path.clone(),
            started_at: req
                .started_at_ms
                .map(|ms| std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms)),
            parent_pid: None,
            siblings_with_same_name: Vec::new(),
            descendants: Vec::new(),
            presence: bg_win32::terminate::Presence::Alive,
            top_windows: 0,
            denied: None,
            identity_notes: Vec::new(),
        };
        match terminate_target(&token, mode, req.actor) {
            Ok(r) => KillReceipt {
                acted: true,
                stage: r.stage.label().to_string(),
                posted_windows: r.posted_windows as u32,
                waited_ms: r.waited_ms,
                ended: r.ended.clone(),
                forced: r.forced.clone(),
                survivors: r.survivors.iter().map(|s| s.pid).collect(),
                failures: r
                    .failures
                    .iter()
                    .map(|(pid, why)| format!("pid {pid}: {why}"))
                    .collect(),
                why: None,
            },
            Err(e) => KillReceipt {
                acted: false,
                // 拒手档:引擎错误 Display 原话进 `why`,stage 只给短码
                // (`engine_refused` 不是五枚 stage label 之一,方言层据此知道这不是动作回执)
                stage: "engine_refused".to_string(),
                posted_windows: 0,
                waited_ms: 0,
                ended: Vec::new(),
                forced: Vec::new(),
                survivors: Vec::new(),
                failures: Vec::new(),
                why: Some(e.to_string()),
            },
        }
    }
}

/// 自建轨道的接线口:装配根在注册表起来之后、dispatch 起来之前调一次。
///
/// 返回"本次真正生效的注入数",调用方把它写进启动日志 —— 接线态是**可观测事实**,
/// 不是靠读代码猜的(重复注入 `set_probe` 会返回 `false`,那种情况必须看得见)。
pub fn wire_native(state_root: &std::path::Path) -> usize {
    let mut wired = 0usize;
    if bg_modules::portkill::set_probe(Arc::new(NettabProbe)) {
        wired += 1;
    }
    if bg_modules::portkill::set_killer(Arc::new(TerminateKiller)) {
        wired += 1;
    }
    // 杀伤总闸与能力开关都从 state/<...>.json 读(`capswitch`),路径只有装配根拿得到
    if bg_modules::portkill::set_gate_state_root(state_root.to_path_buf()) {
        wired += 1;
    }
    if bg_modules::sysinfo::set_source(Arc::new(Win32Source)) {
        wired += 1;
    }
    if bg_modules::wifi::set_probe(Arc::new(WifiProbeView)) {
        wired += 1;
    }
    // wsl 首片三枚：列表件 + 启停件 + 授权档目录（闸在方言层，两动词各现调一次）
    if bg_modules::wsl::set_source(Arc::new(WslListView)) {
        wired += 1;
    }
    if bg_modules::wsl::set_actions(Arc::new(WslActionView)) {
        wired += 1;
    }
    if bg_modules::wsl::set_gate_state_root(state_root.to_path_buf()) {
        wired += 1;
    }
    // lan 三枚：探测件（ICMP + ARP 补 MAC）/ 授权档目录 / 本机网段清单（范围红线的放行依据）
    if bg_modules::lan::set_probe(Arc::new(LanProbeEngine::default())) {
        wired += 1;
    }
    if bg_modules::lan::set_gate_state_root(state_root.to_path_buf()) {
        wired += 1;
    }
    if bg_modules::lan::set_local_nets(lan_local_nets()) {
        wired += 1;
    }
    // portscan 两枚:闸目录 + 本机网段清单。**探测件不注入** —— 它的取数就是方言层内建的
    // `std::net` 件(非 unsafe、非 WinAPI ⇒ 不触 D60 那条被闸禁止的边),缺的从来只是授权。
    if bg_modules::portscan::set_gate_state_root(state_root.to_path_buf()) {
        wired += 1;
    }
    if bg_modules::portscan::set_local_nets(portscan_local_nets()) {
        wired += 1;
    }
    if bg_modules::publicip::set_probe(Arc::new(PublicIpProbe)) {
        wired += 1;
    }
    if bg_modules::publicip::set_gate_state_root(state_root.to_path_buf()) {
        wired += 1;
    }
    // envcheck 只接 `DetectProbe` 一枚:`DiskProbe`/`UpstreamProbe` 的目录表与上游对照表
    // 还没照一手抄完(见上面那段注释),**不注入就是缺件档**,不许拿凭印象的表去填。
    if bg_modules::envcheck::set_detect(Arc::new(EnvDetectProbe)) {
        wired += 1;
    }
    // envcheck 装/升两枚（D57b ⑩）：执行件 + 执行闸目录。
    // **UpstreamProbe / DiskProbe 仍不注入**（目录表与上游对照表还没照一手抄完 ⇒ 缺件档才是诚实态）。
    if bg_modules::envcheck::set_npm_exec(Arc::new(EnvNpmRunner)) {
        wired += 1;
    }
    if bg_modules::envcheck::set_exec_gate_root(state_root.to_path_buf()) {
        wired += 1;
    }
    if bg_modules::envcheck::set_disk(Arc::new(EnvDiskProbe)) {
        wired += 1;
    }
    // envcheck 的第三枚只读缝 `UpstreamProbe`（D57a ⑨ 上半，2026-12-07 接线）：
    // 解析层六家已逐字取证并入库（`envcheck/upstream/`，判据 25 条），缓存与出网在这一层。
    // **仍未取证的家（npm/omp）不在端点表里 => `fetch` 直接 Err**，不顺手接、不演"没有新版"。
    if bg_modules::envcheck::set_upstream(Arc::new(EnvUpstream::default())) {
        wired += 1;
    }
    // markeron 的信使接缝（批 G-1c）：`bg_process::messenger::spawn_untracked` 落地后才有这一枚。
    // 注意它**不属于自建轨道**（markeron 是托管家），放这里只因为 `wire_native` 是启动路径上
    // 唯一的"装配根接线口"；计数由 `native_wiring` 的判据钉住，不许悄悄少注一枚。
    if bg_modules::markeron::set_messenger(Arc::new(MarkerMessengerView)) {
        wired += 1;
    }
    wired
}

#[cfg(test)]
mod tests {
    /// `civil_from_days` 是官网开线/收线/eol 判定的唯一日期源，必须钉得住已知日期：
    /// epoch 当天、世纪闰日 2000-02-29、闰年 2024-02-29、本批取证日 2026-12-07、
    /// 以及**非闰**世纪年 2100 的 2 月边界（格里高利历 400 年规则）。
    /// 相邻天各钉一条抓 off-by-one（只核一个点会漏"整体偏一天"）。
    /// 天数常量由 `datetime.date(...) - date(1970,1,1)` 现算，不是手抄。
    #[test]
    fn civil_from_days_hits_known_dates() {
        assert_eq!(civil_from_days(0), "1970-01-01");
        assert_eq!(civil_from_days(11016), "2000-02-29");
        assert_eq!(civil_from_days(19782), "2024-02-29");
        assert_eq!(civil_from_days(20794), "2026-12-07");
        assert_eq!(civil_from_days(47540), "2100-02-28");
        assert_eq!(civil_from_days(20793), "2026-12-06");
        assert_eq!(civil_from_days(20795), "2026-12-08");
    }
    use super::*;

    /// 空间家底三档取数的**顺序与降级**（`disk_resolve` 纯函数版，离线吃假 env/假命令，
    /// 不跑任何真工具）。钉五件事：
    /// ① env 命中就用 env，**命令档一次都不许被调用**（hanxi `collectWith` 同序：能问 env
    ///    就不要起进程）；
    /// ② env 全空 ⇒ 降到命令档；`FirstLineGuarded` 的三条失败话术（not found / Usage: /
    ///    前缀 Unknown）必须作废降第三档 —— 拿失败话术当路径就是臆造家底；
    /// ③ `CutAfterColon` 取首个冒号后并 trim（NuGet 那种回包）；
    /// ④ 回退配方的两支门不许合并：`TwoUpIf(ExeNamed)` 看 exe 基名、`TwoUpIf(RootHas)` 看
    ///    marker 在场，两者不命中时都退回 exe 同级；
    /// ⑤ 三档全空 ⇒ `None`（这一行**不列**，不写假路径、不写空串）。
    #[test]
    fn disk_resolve_follows_env_then_cmd_then_fallback() {
        use bg_modules::envcheck::facts::{CmdRead, DirRule, Fallback, TwoUpCond};
        let mk_rule = |env_keys: &'static [&'static str],
                       cmd: &'static [&'static str],
                       read: CmdRead,
                       fallback: Fallback|
         -> DirRule {
            DirRule {
                tool: "go",
                kind: "cache",
                label: "L",
                verdict: "keep",
                env_keys,
                cmd,
                read,
                fallback,
            }
        };
        let no_cmd = |_: &[&str]| -> Option<String> {
            unreachable!("env 命中或命令档跳过时，不该起进程")
        };
        let empty_env = |_: &str| -> Option<String> { None };
        let win = |parts: &[&str]| -> String { parts.join(std::path::MAIN_SEPARATOR_STR) };

        // ① env 优先（命令档被调用即 panic）
        let r1 = mk_rule(
            &["GOCACHE"],
            &["env", "GOCACHE"],
            CmdRead::FirstLineGuarded,
            Fallback::ExeDir,
        );
        let e = |k: &str| (k == "GOCACHE").then(|| win(&["C:", "gocache"]));
        assert_eq!(
            disk_resolve(&r1, &win(&["C:", "go", "bin", "go.exe"]), &e, &no_cmd).as_deref(),
            Some(win(&["C:", "gocache"]).as_str())
        );

        // ② env 空 ⇒ 命令档命中
        let r2 = mk_rule(
            &["GOCACHE"],
            &["env", "GOCACHE"],
            CmdRead::FirstLineGuarded,
            Fallback::ExeDir,
        );
        let got = disk_resolve(
            &r2,
            &win(&["C:", "go", "bin", "go.exe"]),
            &empty_env,
            &|_a: &[&str]| Some(win(&["C:", "from", "cmd"])),
        );
        assert_eq!(got.as_deref(), Some(win(&["C:", "from", "cmd"]).as_str()));

        // ②' 三条失败话术都必须作废降第三档（exe 同级）
        for bad in ["go: not found", "Usage: go env", "Unknown environment"] {
            let got = disk_resolve(
                &r2,
                &win(&["C:", "go", "bin", "go.exe"]),
                &empty_env,
                &|_a: &[&str]| Some(bad.to_string()),
            );
            assert_eq!(
                got.as_deref(),
                Some(win(&["C:", "go", "bin"]).as_str()),
                "失败话术 {bad:?} 被当成路径用了（必须降第三档）"
            );
        }

        // ③ CutAfterColon：冒号后 + trim
        let r3 = mk_rule(
            &["X"],
            &["nuget", "locals", "global-packages"],
            CmdRead::CutAfterColon,
            Fallback::ExeDir,
        );
        let nuget = format!(
            "global-packages: {}",
            win(&["C:", "Users", "me", ".nuget", "packages"])
        );
        let got = disk_resolve(
            &r3,
            &win(&["C:", "dotnet", "dotnet.exe"]),
            &empty_env,
            &|_a: &[&str]| Some(nuget.clone()),
        );
        assert_eq!(
            got.as_deref(),
            Some(win(&["C:", "Users", "me", ".nuget", "packages"]).as_str())
        );

        // ④ TwoUpIf(ExeNamed)：基名在名单里取上两级，否则退回 exe 同级
        let r4 = mk_rule(
            &["X"],
            &[],
            CmdRead::FirstLineGuarded,
            Fallback::TwoUpIf(TwoUpCond::ExeNamed(&["java.exe"])),
        );
        assert_eq!(
            disk_resolve(
                &r4,
                &win(&["C:", "jdk", "bin", "java.exe"]),
                &empty_env,
                &no_cmd
            )
            .as_deref(),
            Some(win(&["C:", "jdk"]).as_str()),
            "名单内该取上两级"
        );
        assert_eq!(
            disk_resolve(&r4, &win(&["C:", "shim", "where.exe"]), &empty_env, &no_cmd).as_deref(),
            Some(win(&["C:", "shim"]).as_str()),
            "名单外（shim 形态）该退回 exe 同级"
        );

        // ⑤ 三档全空 ⇒ None（这一行不列）
        let r5 = mk_rule(
            &["NOT_SET_AT_ALL"],
            &[],
            CmdRead::FirstLineGuarded,
            Fallback::ExeDir,
        );
        assert_eq!(
            disk_resolve(&r5, "", &empty_env, &no_cmd),
            None,
            "exe 也没有 ⇒ 这一行不列，不许写空串或假路径"
        );
    }

    /// §6.7 第 12 条的修法判据：**可执行形制优先**。fixture 造一个目录，里面同时放
    /// `npm`（模拟 Node 那个 sh 脚本）与 `npm.cmd`，断言找回来的是 `.cmd` 那一枚 ——
    /// 旧顺序会先命中裸名，拿它去 `CreateProcessW` 就是 os error 193。
    /// 另钉两件事：① 只有裸名时仍然找得到（不许把 POSIX 风格的那一档堵死）；
    /// ② 名称里带路径分隔符一律不认（不许把 "a/b" 当相对路径试）。
    #[test]
    fn which_prefers_the_executable_shape_over_a_bare_script() {
        let dir = std::env::temp_dir().join(format!("baigong-which-shape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("临时目录要能建");
        std::fs::write(dir.join("npm"), "#!/bin/sh\necho script").expect("裸名要能写");
        std::fs::write(dir.join("npm.cmd"), "@echo off").expect(".cmd 要能写");
        let path = dir.to_string_lossy().to_string();

        let got = which_on_path_in(&path, "npm").expect("PATH 上有 npm 就该找得到");
        assert!(
            got.ends_with("npm.cmd"),
            "找回裸名脚本了（旧顺序的现行缺陷）:{got}"
        );

        // ① 只有裸名时仍找得到
        std::fs::remove_file(dir.join("npm.cmd")).expect("删掉 .cmd");
        let bare = which_on_path_in(&path, "npm").expect("裸名那一档不许被堵死");
        assert!(bare.ends_with("npm"), "裸名兜底漂了:{bare}");

        // ② 带分隔符的名字一律不认
        assert!(
            which_on_path_in(&path, "a/npm").is_none(),
            "带路径分隔符的名字必须拒（不许当相对路径试）"
        );
        assert!(
            which_on_path_in(&path, "").is_none(),
            "空名字不许命中任何东西"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// §6.7 第 11 条的修法判据：**超时位必须带出去**。旧实现注释说要带、代码 `return
    /// Ok((true, ""))` —— 于是"15 秒没回"在屏上变成"跑成了、没话说"(版本格空白)。
    /// 这里用一个一定超时的子进程(5 秒 ping)配 200 毫秒预算,钉三件事:
    /// ① 超时那一支回 `Ok((false, _, true))` —— 成功位必须为假;
    /// ② 不许把超时演成 `Err` 里的"起不了"(那是 spawn 失败,另一件事实);
    /// ③ 已经读到的部分要留下(超时不等于一个字都没收到)。
    #[test]
    fn run_capped_reports_the_timeout_bit_instead_of_fake_success() {
        let started = std::time::Instant::now();
        let got = run_capped("cmd", &["/C", "ping", "-n", "5", "127.0.0.1"], 200)
            .expect("cmd 起得来,这一条不该走 Err 支");
        assert!(!got.0, "超时却回了成功位 = 把故障说成没有:{got:?}");
        assert!(got.2, "超时位没带出去:{got:?}");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "预算没生效,等满了子进程自己的 5 秒"
        );
    }

    /// 目录揭示动作的回执字面(任务书 §2 C 硬要求):必须说"已请求打开"+"无法确认窗口出现",
    /// 不许说"已打开"、更不许出现"成功"(判据未回读之前没有资格宣布成功)。
    #[test]
    fn reveal_message_admits_it_cannot_confirm() {
        let m = reveal_message("安装目录");
        assert_eq!(m, "已请求打开安装目录（无法确认窗口出现）");
        assert!(!m.contains("已打开"));
        assert!(!m.contains("成功"));
        assert!(reveal_message("数据目录").starts_with("已请求打开数据目录"));
    }

    /// 未装 / 目录不在场:一律拒,且**绝不走到 open_path**(那是真开资源管理器窗口的调用,
    /// 测试里发生就是违反任务书 §0)。拒绝话术必须含「下载」(hanxi service_test.go:409 口径)。
    #[test]
    fn reveal_dir_refuses_before_explorer() {
        let e = reveal_dir(
            "安装目录",
            None,
            "尚未安装任何 AirSnip 版本，请先在版本管理下载或导入",
        );
        assert!(e.is_err());
        let msg = e.0["error"].as_str().unwrap_or_default();
        assert!(msg.contains("下载"), "{msg}");

        // 路径给了但目录不存在(被手删/半包):拒,不拿它撞 explorer
        let ghost = std::env::temp_dir()
            .join(format!("bgreveal_{}", std::process::id()))
            .join("never_created_sub");
        let e2 = reveal_dir("安装目录", Some(ghost.clone()), "不该用到");
        assert!(e2.0["error"]
            .as_str()
            .is_some_and(|s| s.contains("目录不存在")));

        // 给的是文件不是目录:同样拒
        let f = std::env::temp_dir().join(format!("bgreveal_file_{}.bin", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        assert!(reveal_dir("数据目录", Some(f.clone()), "不该用到").is_err());
        let _ = std::fs::remove_file(&f);
        let _ = std::fs::remove_dir_all(&ghost);
    }

    /// 版本参数只认 `version` 一个键:异形值(数字/空白/目录路径)一律 None,
    /// 绝不让"猜出来的版本"进入 set_active/uninstall。
    #[test]
    fn arg_version_is_strict() {
        assert_eq!(
            arg_version(&serde_json::json!({"version": "1.2.3"})).as_deref(),
            Some("1.2.3")
        );
        assert_eq!(
            arg_version(&serde_json::json!({"version": " 1.2.3 "})).as_deref(),
            Some("1.2.3")
        );
        assert!(arg_version(&serde_json::json!({})).is_none());
        assert!(arg_version(&serde_json::json!({"version": "   "})).is_none());
        assert!(arg_version(&serde_json::json!({"version": 123})).is_none());
        assert!(arg_version(&serde_json::json!({"dir": "D:\\v\\0.14.0"})).is_none());
        assert!(arg_version(&serde_json::Value::Null).is_none());
    }

    /// **不可对账档的正面钉桩**(任务书 D25 第 2 条):贴图走 `Unprovable`,
    /// 回执只能是「已投递(无法确认送达)」那一档,永远不许出现完成时。
    /// (截图不再是这一档:判据出处 hanxi `airsnip/instance/prober.go:24-27` 以
    /// `airsnip.overlay` 在场为送达事实,2026-12-04 回正,见 `shot_overlay_*` 两条。)
    /// 测试名即判据名:`unprovable_receipt_never_claims_completion`。
    #[test]
    fn unprovable_receipt_never_claims_completion() {
        let f = DeliverFacts {
            proof: None, // Unprovable 档:装配根压根不去复探(pin 在方言表里有类名也不看)
            wait_ms: COMMAND_PROOF_WAIT_MS,
            posted: true,
            present_before: false,
            confirmed: false,
            brought: None, // 无判据档:压根没复探,也就压根没置前
        };
        let (text, ok) = command_receipt("AirSnip 贴图", &f);
        assert!(ok, "「已投递」就是这一档能说的全部事实,不必报红");
        assert!(
            text.starts_with(bg_artifact::spec::ProofClass::Unprovable.phrase()),
            "句子必须取自判据档本身,不在这里另抄一份:{text}"
        );
        // 完成时一律不许出现(机主看到的回执条不能说"已截图/已贴图")
        for banned in ["已截图", "已贴图", "已打开", "已确认", "成功"] {
            assert!(!text.contains(banned), "无判据档不许说「{banned}」:{text}");
        }
    }

    /// **可对账 / 不可对账的四种结局各说各的话**(判据 = spec 的 `proof_class`;
    /// 这里取 settings 的形状:它既有复探类名又有置前目标):
    /// ① 窗出现 → 可确认;② 出现但没置前 → 仍算送达、另说一态(hanxi posted/focused 两态);
    /// ③ 投递前窗就在场 → **不算本次点击的证据**;④ 等不到窗 → 红档说"无法确认"。
    #[test]
    fn window_proof_separates_confirmed_from_unattributable() {
        let base = DeliverFacts {
            proof: Some("airsnip.settings"),
            wait_ms: COMMAND_PROOF_WAIT_MS,
            posted: true,
            present_before: false,
            confirmed: true,
            brought: Some(true),
        };
        let (text, ok) = command_receipt("AirSnip 设置面板", &base);
        assert!(
            ok && text.contains("已确认送达") && text.contains("airsnip.settings"),
            "{text}"
        );
        assert!(
            !text.contains("已成功") && !text.contains("已截图"),
            "确认的是**窗在场**这个外部事实,不是替上游宣布动作完成:{text}"
        );
        assert!(
            !text.contains("任务栏"),
            "置前成功不许带上置前失败的附注:{text}"
        );

        // ② focused 为假是合法现状(hanxi instance.go:218-232 原注),要如实分说;
        // settings 真有可聚焦主窗,所以它的指引(hanxi `service.go:521`「请在任务栏查看」)要留下
        let (t2, ok2) = command_receipt(
            "AirSnip 设置面板",
            &DeliverFacts {
                brought: Some(false),
                ..base
            },
        );
        assert!(ok2, "送达已确认,置前失败不是失败");
        assert!(
            t2.contains("未能把它置前") && t2.contains("任务栏"),
            "settings 的置前失败必须带上可执行的下一步:{t2}"
        );

        // ③ 归因闸:窗本来就在 → 退回"无法确认",不许说已确认送达
        let (t3, ok3) = command_receipt(
            "AirSnip 设置面板",
            &DeliverFacts {
                present_before: true,
                confirmed: false,
                brought: None,
                ..base
            },
        );
        assert!(ok3, "已投递是真的,不必报红");
        assert!(
            t3.contains("无法确认送达") && t3.contains("投递之前"),
            "窗在投递前就在场时必须说明不可归因:{t3}"
        );
        assert!(!t3.contains("已确认送达"), "{t3}");

        // ④ 等不到窗:红档 + 点名判据窗,不许说"已打开"
        let (t4, ok4) = command_receipt(
            "AirSnip 设置面板",
            &DeliverFacts {
                confirmed: false,
                brought: None,
                ..base
            },
        );
        assert!(!ok4, "可对账档等不到外部事实就不能算有结论");
        assert!(
            t4.contains("无法确认送达") && t4.contains("airsnip.settings"),
            "{t4}"
        );
        assert!(!t4.contains("已打开") && !t4.contains("成功"), "{t4}");
    }

    /// **截图的正向档(判据回正 2026-12-04)**:hanxi `airsnip/instance/prober.go:24-27` 以
    /// `airsnip.overlay` 顶层窗在场为截图的送达事实,`instance.go:205-211` 的 `Shot()` 就是这么
    /// 判的 —— 投递后 overlay **新出现** = 已确认送达。类名取自方言表(`proof_classes.shot`),
    /// 与 settings 共用 `command_receipt` 同一条分支,没有第二份复探逻辑。
    /// 两条红线:①确认的只是"overlay 窗在场",绝不是"已截图";②overlay 没有可聚焦主窗
    /// 的概念(hanxi `service.go:509`),方言表不给它置前目标 → 回执**不提任务栏**。
    #[test]
    fn shot_overlay_proof_confirms_when_window_appears_after_delivery() {
        let spec = bg_modules::airsnip::spec();
        let shot = spec.actions.iter().find(|x| x.id == "shot").unwrap();
        let cmd = WinCommand {
            id: bg_modules::airsnip::CMD_SHOT,
            proof_window: Some(bg_modules::airsnip::CLASS_OVERLAY.to_string()),
            focus_window: None,
        };
        let proof = proof_window_for(shot, &cmd);
        assert_eq!(
            proof.as_deref(),
            Some(bg_modules::airsnip::CLASS_OVERLAY),
            "shot 的复探类名必须来自方言表,且判据档现在是 WindowAppears"
        );
        let (text, ok) = command_receipt(
            spec.name_cn,
            &DeliverFacts {
                proof: proof.as_deref(),
                wait_ms: COMMAND_PROOF_WAIT_MS,
                posted: true,
                present_before: false,
                confirmed: true,
                brought: None, // 方言表没给 shot 置前目标 → 压根没试
            },
        );
        assert!(
            ok && text.contains("已确认送达") && text.contains("airsnip.overlay"),
            "overlay 投递后新出现就是送达事实:{text}"
        );
        assert!(
            !text.contains("已截图") && !text.contains("成功"),
            "确认的是窗在场,不是替上游宣布截图完成:{text}"
        );
        assert!(
            !text.contains("任务栏") && !text.contains("置前"),
            "覆盖层没有可聚焦主窗,回执不许编一条置前叙事:{text}"
        );
    }

    /// **截图的反向档(归因闸)**:overlay 在投递**前**就在场(用户自己按了 F1、或上游托盘
    /// 刚点出来)→ 它的在场不能算本次点击的证据。回执退回「已投递(无法确认送达)」档,
    /// 既不说"已确认送达",也不说"没送达"(窗确实在,只是不归因)。与 settings 走同一个
    /// `present_before` 闸,不是为 shot 另写的一套。
    #[test]
    fn shot_overlay_already_present_before_delivery_is_not_evidence() {
        let spec = bg_modules::airsnip::spec();
        let shot = spec.actions.iter().find(|x| x.id == "shot").unwrap();
        let cmd = WinCommand {
            id: bg_modules::airsnip::CMD_SHOT,
            proof_window: Some(bg_modules::airsnip::CLASS_OVERLAY.to_string()),
            focus_window: None,
        };
        let proof = proof_window_for(shot, &cmd);
        let (text, ok) = command_receipt(
            spec.name_cn,
            &DeliverFacts {
                proof: proof.as_deref(),
                wait_ms: COMMAND_PROOF_WAIT_MS,
                posted: true,
                present_before: true,
                confirmed: false,
                brought: None,
            },
        );
        assert!(ok, "消息确实入队了,这一档不是失败");
        assert!(
            text.contains("无法确认送达") && text.contains("投递之前"),
            "投递前已在场必须说明不可归因:{text}"
        );
        assert!(!text.contains("已确认送达"), "{text}");
        assert!(!text.contains("已截图") && !text.contains("成功"), "{text}");
    }

    /// 没投出去就说"没投出去":无判据档也不许出现「已投递」(hanxi uipiAdvice 同口径,
    /// `airsnip/service.go:426-430`)。这一档最容易谎报 —— PostMessage 的返回值不可信。
    #[test]
    fn unposted_receipt_admits_nothing_was_sent() {
        for proof in [None, Some("airsnip.settings")] {
            let (text, ok) = command_receipt(
                "AirSnip 截图",
                &DeliverFacts {
                    proof,
                    wait_ms: COMMAND_PROOF_WAIT_MS,
                    posted: false,
                    present_before: false,
                    confirmed: false,
                    brought: None,
                },
            );
            assert!(!ok, "消息没入队就是没做成");
            assert!(!text.contains("已投递"), "没投出去不许说已投递:{text}");
            assert!(
                text.contains("UIPI") && text.contains("百工这边什么都没做"),
                "{text}"
            );
        }
    }

    /// 状态话术缺档时的兜底**不许借用「已投递」**:未投递的分支说已投递是假话(档案 #32)。
    /// 对照断言给出 `ToolAction::phrase_for` 的回落句,证明这条兜底不是多余的包装。
    #[test]
    fn missing_state_line_never_borrows_the_delivery_phrase() {
        let a = bg_artifact::spec::ToolAction {
            id: "probe-only".into(),
            label: "探针动作".into(),
            proof_class: bg_artifact::spec::ProofClass::Unprovable,
            title_for: Vec::new(),
            ..Default::default()
        };
        let line = command_state_line(&a, "absent");
        assert!(!line.contains("已投递"), "{line}");
        assert!(
            line.contains("spec 未声明") && line.contains("探针动作"),
            "{line}"
        );
        assert_eq!(a.phrase_for("absent"), "已投递(无法确认送达)");
    }

    /// 取 airsnip 声明面里的命令动作。**`pin` 已按机主要求移除**(2026-12-04「不要贴图按钮」),
    /// 但 `Unprovable` 那一档的分流判据必须继续被证到 —— 所以这里回退到合成条目,
    /// 让测试**不依赖 airsnip 是否声明贴图**;若哪天又声明了 pin,走的是真条目,同样有效。
    fn command_action(spec: &bg_artifact::spec::Spec, verb: &str) -> bg_artifact::spec::ToolAction {
        spec.actions
            .iter()
            .find(|x| x.id == verb)
            .cloned()
            .unwrap_or_else(|| match verb {
                "pin" => bg_artifact::spec::ToolAction {
                    id: "pin".into(),
                    label: "贴图".into(),
                    proof_class: bg_artifact::spec::ProofClass::Unprovable,
                    ..Default::default()
                },
                other => panic!("{other} 既不在 airsnip 声明面,也没有合成替身"),
            })
    }

    /// **复探与置前的分流判据**:复探看不看 = spec 的 `proof_class`;置前做不做 = 方言表的
    /// `focus_windows`。两条轴各自单源,谁也不从谁推出来:
    /// - airsnip 的 `commands.table` 列出 overlay/pin/settings 三个窗类(hanxi
    ///   `commands_windows.go:59-61` 的事实台账),但只有标 `WindowAppears` 的 shot/settings
    ///   真去复探,pin 标 Unprovable → 执行侧**一个窗都不去看**;
    /// - 置前目标只有 settings 有(hanxi `service.go:509`「focused 仅对 settings 有意义」),
    ///   shot 即便确认了 overlay 也不去抢 foreground 权。
    ///
    /// 测试名即判据名:`proof_gate_follows_spec_not_dialect_table`。
    #[test]
    fn proof_gate_follows_spec_not_dialect_table() {
        let cmd = |window: Option<&str>, focus: Option<&str>| WinCommand {
            id: 40003,
            proof_window: window.map(str::to_string),
            focus_window: focus.map(str::to_string),
        };
        let win = bg_artifact::spec::ToolAction {
            id: "w".into(),
            label: "可对账".into(),
            proof_class: bg_artifact::spec::ProofClass::WindowAppears,
            ..Default::default()
        };
        let no = bg_artifact::spec::ToolAction {
            proof_class: bg_artifact::spec::ProofClass::Unprovable,
            ..win.clone()
        };
        // 声明可对账 + 方言有类名 → 复探
        assert_eq!(
            proof_window_for(&win, &cmd(Some("airsnip.settings"), None)).as_deref(),
            Some("airsnip.settings")
        );
        // 声明不可对账 + 方言**有**类名 → 仍不复探(判据在声明面,不在事实表)
        assert_eq!(
            proof_window_for(&no, &cmd(Some("airsnip.overlay"), None)),
            None
        );
        // 声明可对账 + 方言没给类名 → 没有事实可看,退回无判据档(不拿不存在的窗当证据)
        assert_eq!(proof_window_for(&win, &cmd(None, None)), None);
        // 真实声明面的读数:airsnip 三颗钮的复探分流
        let spec = bg_modules::airsnip::spec();
        let read = |verb: &str, class: &str, focus: Option<&str>| {
            let a = command_action(spec, verb);
            (
                proof_window_for(&a, &cmd(Some(class), focus)),
                cmd(Some(class), focus).focus_window,
            )
        };
        assert_eq!(
            read("shot", bg_modules::airsnip::CLASS_OVERLAY, None)
                .0
                .as_deref(),
            Some("airsnip.overlay"),
            "shot 现在按 hanxi prober.go:24-27 复探 overlay(判据回正 2026-12-04)"
        );
        assert_eq!(
            read(
                "settings",
                bg_modules::airsnip::CLASS_SETTINGS,
                Some("airsnip.settings")
            )
            .0
            .as_deref(),
            Some("airsnip.settings"),
            "settings 的复探判据未变"
        );
        assert_eq!(
            read("pin", bg_modules::airsnip::CLASS_PIN, None).0,
            None,
            "pin 不许复探:上游无独立窗可对账(prober.go:26-27)"
        );
        // 置前目标只有 settings 一颗(方言表事实,不按动词名分叉)
        assert_eq!(
            read(
                "settings",
                bg_modules::airsnip::CLASS_SETTINGS,
                Some("airsnip.settings")
            )
            .1,
            Some("airsnip.settings".to_string())
        );
        assert_eq!(
            read("shot", bg_modules::airsnip::CLASS_OVERLAY, None).1,
            None,
            "shot 有送达判据但没有可聚焦主窗,两条轴不许互相推出"
        );
    }

    /// **三态回执逐档钉死**(任务书验收点):未运行(absent)/ 已停止(stopped)/
    /// 外部在场(external)/ 判不了(unconfirmed)各有自己的句子,且
    /// - 没投递的两档只能报红、绝口不提"已投递";
    /// - 投过的档把状态话术与事实句拼在一起,`state_changed` 只在真冷启动过的那一趟为真;
    /// - 任何一档都不许出现"已截图 / 已贴图 / 成功"。
    #[test]
    fn every_command_state_has_its_own_honest_receipt() {
        let spec = bg_modules::airsnip::spec();
        // **只遍历真能被点到的动作**。`pin` 已按机主要求从 airsnip 声明面移除
        // (2026-12-04「不要贴图按钮」),界面上不存在这颗钮,给它编一套"未装档下一步"
        // 话术是**为不存在的交互造判据** —— 那正是本仓一路在防的反模式。
        // Unprovable 那一档的分流与回执形状仍由两条测试覆盖,且都不依赖 airsnip 声明 pin:
        //   - `proof_gate_follows_spec_not_dialect_table`(合成替身,只判"复探/置前"两轴)
        //   - `unprovable_receipt_never_claims_completion`(通用话术不许宣布做成)
        for verb in ["shot", "settings"] {
            let a = command_action(spec, verb);
            // 复探类名一律按方言表给的样子构造(pin 也有类名,但判据档不许用它):
            // 走的是执行面同一个 `proof_window_for` 闸,不在测试里重抄一遍分流规则
            let class = match verb {
                "shot" => bg_modules::airsnip::CLASS_OVERLAY,
                "pin" => bg_modules::airsnip::CLASS_PIN,
                _ => bg_modules::airsnip::CLASS_SETTINGS,
            };
            let proof = proof_window_for(
                &a,
                &WinCommand {
                    id: bg_modules::airsnip::CMD_SHOT,
                    proof_window: Some(class.to_string()),
                    focus_window: None,
                },
            );
            let facts = DeliverFacts {
                proof: proof.as_deref(),
                wait_ms: COMMAND_PROOF_WAIT_MS,
                posted: true,
                present_before: false,
                confirmed: false,
                brought: None,
            };
            for state in COMMAND_STATES {
                let line = command_state_line(&a, state);
                assert!(
                    !line.contains("已截图") && !line.contains("已贴图"),
                    "{line}"
                );
                // 每档的状态话术都得是一句话,不能空着上屏
                assert!(!line.trim().is_empty(), "{verb}/{state} 空话术");
                // 未投递档的通用形状:红档、只发 reason、不改场上事实
                let v = command_payload(spec.name_cn, &a, state, false, None);
                assert_eq!(
                    v["ok"],
                    serde_json::json!(false),
                    "{verb}/{state} 没投递就不是成功"
                );
                assert_eq!(
                    v["reason"],
                    serde_json::json!(line),
                    "{verb}/{state} 话术单源在 spec"
                );
                assert_eq!(
                    v["state_changed"],
                    serde_json::json!(false),
                    "{verb}/{state}"
                );
                assert!(v.get("message").is_none(), "红档只发 reason,泵不必猜键");
            }
            // **投递只能发生在这三档**(absent/unconfirmed 两档流程根本走不到这里,
            // 见 `win_command_flow` 的两处早退):回执 = 状态话术 + 事实句
            for state in ["stopped", "running", "external"] {
                let line = command_state_line(&a, state);
                let started = state == "stopped";
                let d = command_payload(spec.name_cn, &a, state, started, Some(&facts));
                // 红档泵读 `reason`、绿档读 `message`(判据在 `pump::apply_event`),
                // 这里按 `ok` 取自己那一键,不许两边都摸
                let ok = d["ok"] == serde_json::json!(true);
                let text = d[if ok { "message" } else { "reason" }]
                    .as_str()
                    .unwrap_or_else(|| {
                        panic!(
                            "{verb}/{state} 缺 {} 键: {d}",
                            if ok { "message" } else { "reason" }
                        )
                    });
                assert!(text.contains(&line), "分态话术必须出现在回执里:{text}");
                assert!(
                    text.contains("无法确认送达"),
                    "Unprovable 档的话术位:{text}"
                );
                assert!(!text.contains("已确认送达"), "{text}");
                // 可对账档没等到外部事实 = **没结论**,只能报红;无判据档「已投递」是全部事实,报绿
                if proof.is_some() {
                    assert!(!ok, "{verb}/{state} 等不到 {class} 窗必须报红: {d}");
                } else {
                    assert!(ok, "{verb}/{state} 无判据档不必报红: {d}");
                }
                // 复探档:事实句必须念出自己看的是哪个窗;不复探档:不许冒出窗类名
                // (pin 的方言类名 airsnip.pin 一旦进句子,就是"假装看过")
                if proof.is_some() {
                    assert!(text.contains(class), "{verb} 的事实句必须点名复探窗:{text}");
                } else {
                    assert!(
                        !text.contains(class),
                        "{verb} 不复探,回执不许提 {class}:{text}"
                    );
                }
                assert_eq!(
                    d["state_changed"],
                    serde_json::json!(started),
                    "{verb}/{state}:只有真冷启动过实例才要重拉总览"
                );
            }
            // 未装 / 判不了两档的正面要求:说不出"已投递",但要说清下一步
            let absent = command_payload(spec.name_cn, &a, "absent", false, None);
            let msg = absent["reason"].as_str().unwrap();
            assert!(
                msg.contains("下载"),
                "未装档必须指名下一步(hanxi service_test.go:409 口径):{msg}"
            );
            assert!(!msg.contains("已投递"), "没投递不许说已投递:{msg}");
            let unc = command_payload(spec.name_cn, &a, "unconfirmed", false, None);
            let unc = unc["reason"].as_str().unwrap();
            assert!(
                unc.contains("没有投递") || unc.contains("无法确认"),
                "判不了档要说什么都没做:{unc}"
            );
        }
    }

    // ── 缺陷闸(2026-12-04 机主实测「切了使用版本,启动还是旧版本」)───────────────
    // 判据:每次借出守卫都以**当次 active 解析出的目录**对齐([`take_guard`]);
    // "运行中的实例不改口、不丢句柄"那条在 bg-process `Guard::relocate_to` 的
    // `relocate_never_repoints_a_live_instance` 里钉(本层拿不到 `own_pid`,也不该拿)。
    // 零真进程、零网络、只在临时目录里自造自清(档案 #32)。

    /// 合成 spec:落位面只需要"版本目录 + 根上锚点",其余全默认。
    fn reloc_spec() -> &'static bg_artifact::spec::Spec {
        static SPEC: std::sync::LazyLock<bg_artifact::spec::Spec> =
            std::sync::LazyLock::new(|| bg_artifact::spec::Spec {
                id: "guard-reloc",
                name_cn: "守卫对账",
                source: bg_artifact::spec::Source::None,
                asset: bg_artifact::spec::AssetRule::PortableZip {
                    pattern: "x".into(),
                },
                layout: bg_artifact::spec::Layout {
                    tree_prefix: "guard-reloc_".into(),
                    anchor: "tool.exe".into(),
                    fallback: None,
                    ..Default::default()
                },
                process: bg_artifact::spec::ProcessRule {
                    exe: "tool.exe".into(),
                    ..Default::default()
                },
                update: bg_artifact::spec::UpdateRule {
                    radar: bg_artifact::spec::RadarPolicy::StableOnly,
                    strip_suffixes: Vec::new(),
                },
                quirks: bg_artifact::spec::Quirks::default(),
                ..Default::default()
            });
        &SPEC
    }

    /// 造一棵装了 1.1.0 / 1.1.1 的假落位树(各自根上有非空锚点),返回临时根与树视图。
    fn reloc_tree(tag: &str) -> (std::path::PathBuf, Tree<'static>) {
        let root = std::env::temp_dir().join(format!("bgreloc_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let spec = reloc_spec();
        for v in ["1.1.0", "1.1.1"] {
            let d = root
                .join(spec.id)
                .join(format!("{}{}", spec.layout.tree_prefix, v));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("tool.exe"), b"MZ fake anchor").unwrap();
        }
        (root.clone(), Tree::open(root, spec))
    }

    type GuardTable = std::sync::Mutex<std::collections::HashMap<String, bg_process::Guard>>;

    /// **缺陷 1 的正闸**:设 active=A → 借出的守卫解析到 A;设 active=B → 借出的守卫
    /// 必须解析到 B(**不许还是 A**)。中间那一步"用完放回缓存"照 `with_guard` 的形状,
    /// 于是这条闸真的经过"缓存复用"那条路径 —— 把 `take_guard` 里的对齐删掉它就红。
    #[test]
    fn cached_guard_follows_the_active_version_on_borrow() {
        let (root, tree) = reloc_tree("follow");
        let spec = reloc_spec();
        let guards: GuardTable = Default::default();

        tree.set_active("1.1.0")
            .expect("已装且有锚点的版本必须能被设为使用版本");
        let a = tree.current_exe_dir().unwrap().expect("1.1.0 已落位");
        // 模拟"以 1.1.0 启动过一次":借出 → 用完放回缓存(同 id 复用保状态连续)
        let g = take_guard(&guards, spec, &a);
        assert_eq!(
            g.exe_path(),
            a.join("tool.exe"),
            "设 active=1.1.0 → 「启动」必须解析到 1.1.0 的 exe"
        );
        guards.lock().unwrap().insert(spec.id.into(), g);

        tree.set_active("1.1.1").expect("切到 1.1.1");
        let b = tree.current_exe_dir().unwrap().expect("1.1.1 已落位");
        assert_ne!(a, b, "两档不在同一目录,否则这条闸没有意义");
        let g = take_guard(&guards, spec, &b);
        assert_eq!(
            g.exe_path(),
            b.join("tool.exe"),
            "缺陷形状:切了使用版本后借出的守卫仍指着旧目录 → 「启动」打开旧版本"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 对齐动作不得伪造实例身份:没起过进程,pid 就必须是 None
    /// (拿陈旧缓存冒充"在跑"是假成功,档案 #32)。
    #[test]
    fn take_guard_alignment_invents_no_instance() {
        let (root, tree) = reloc_tree("identity");
        let spec = reloc_spec();
        let guards: GuardTable = Default::default();
        tree.set_active("1.1.1").unwrap();
        let dir = tree.current_exe_dir().unwrap().unwrap();
        let g = take_guard(&guards, spec, &dir);
        assert_eq!(g.key, spec.id, "守卫键仍是模块 id(缓存按它复用)");
        assert_eq!(g.exe_path(), dir.join("tool.exe"));
        assert_eq!(g.pid(), None, "借出与对齐都不起进程,不得凭空有 pid");
        assert!(
            guards.lock().unwrap().is_empty(),
            "借出即取出:表里没有第二份实例(用完由调用方放回)"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// active 指针失效(版本目录被手删)时的回落档也必须穿过同一道对齐:
    /// 守卫跟着 `current_exe_dir()` 走,而不是停在"上一次能跑通的那个目录"。
    #[test]
    fn cached_guard_follows_the_fallback_after_active_dies() {
        let (root, tree) = reloc_tree("fallback");
        let spec = reloc_spec();
        let guards: GuardTable = Default::default();
        tree.set_active("1.1.0").unwrap();
        let a = tree.current_exe_dir().unwrap().unwrap();
        let g = take_guard(&guards, spec, &a);
        guards.lock().unwrap().insert(spec.id.into(), g);

        // 1.1.0 被手删(卸载没走账本):指针失效 → 解析回落到最新已装 1.1.1
        std::fs::remove_dir_all(&a).unwrap();
        let dir = tree.current_exe_dir().unwrap().expect("回落档判读成功");
        assert_eq!(
            dir.file_name().map(|n| n.to_string_lossy().into_owned()),
            Some("guard-reloc_1.1.1".into()),
            "active 失效必须回落到最新已装(判据见 Tree::resolve_current)"
        );
        let g = take_guard(&guards, spec, &dir);
        assert_eq!(
            g.exe_path(),
            dir.join("tool.exe"),
            "回落档也必须对齐,否则「启动」撞一个已经不存在的目录"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// B8 装配根侧的半件命名与换版本清理。引擎只管自己那一份账(`half_paths` 由 dest 推导),
    /// 跨版本的旧账只有装配根认得 —— 这里钉三件事:
    /// ① 名字按目标定形(重启后同一目标算得出同一个名字,续传才认领得上);
    /// ② 换版本时旧半件与指纹一起清;
    /// ③ 本次的账、别的模块、非半件文件一律不碰。
    #[test]
    fn half_file_names_are_stable_per_target_and_old_versions_get_swept() {
        let root = std::env::temp_dir().join(format!("bghalf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        // ① 同一目标两次算名必须一字不差(带 request_id 的旧写法在这里就会红)
        let name_of = |ver: &str| format!("{}__{}__{}", "airsnip", ver, "tool-x86.zip");
        assert_eq!(name_of("1.0.0"), name_of("1.0.0"));
        let dest = root.join(name_of("1.1.0"));
        let (part, ledger) = bg_artifact::fetch::half_paths(&dest);
        assert!(
            part.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("airsnip__1.1.0__"),
            "半件名必须带本次前缀,实测 {}",
            part.display()
        );
        assert!(
            ledger.to_string_lossy().ends_with(".part.resume.json"),
            "指纹账必须挂在半件旁边,实测 {}",
            ledger.display()
        );

        // ② 旧版本(1.0.0)留下的三种形 + 干扰项
        let stale = [
            "airsnip__1.0.0__tool-x86.part",
            "airsnip__1.0.0__tool-x86.part.resume.json",
            "airsnip__1.0.0__tool-x86.part.json.tmp",
        ];
        for n in stale {
            std::fs::write(root.join(n), b"old").unwrap();
        }
        // ③ 不许被碰的三类:本次自己的账 / 别的模块 / 非半件文件
        let keep = [
            "airsnip__1.1.0__tool-x86.part",
            "airsnip__1.1.0__tool-x86.part.resume.json",
            "frpc__1.0.0__tunnel.part",
            "notes.txt",
        ];
        for n in keep {
            std::fs::write(root.join(n), b"keep").unwrap();
        }

        sweep_other_versions(&root, "airsnip", "airsnip__1.1.0__");

        for n in stale {
            assert!(!root.join(n).exists(), "旧版本的 {n} 必须清掉");
        }
        for n in keep {
            assert!(root.join(n).exists(), "{n} 不许被清");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    // ── 自建轨道投影件(装配根 → 方言层)────────────────────────────────
    // 这三条不吃 syscall,吃的是构造样本:`project_view` 是纯函数,屏上那条路判据也走得动。

    fn occ(
        pid: u32,
        tier: bg_win32::nettab::OwnerTier,
        started: Option<std::time::SystemTime>,
    ) -> bg_win32::nettab::Occupant {
        bg_win32::nettab::Occupant {
            port: 443,
            proto: bg_win32::nettab::Proto::Tcp,
            family: bg_win32::nettab::Family::V4,
            local_ip: "0.0.0.0".to_string(),
            state: Some(bg_win32::nettab::TcpState::Listen),
            remote_ip: None,
            remote_port: None,
            owner: bg_win32::nettab::Owner {
                pid,
                tier,
                name: Some("svc.exe".to_string()),
                image_path: Some("C:\\Windows\\System32\\svc.exe".to_string()),
                started_at: started,
            },
        }
    }

    #[test]
    fn project_view_carries_single_source_verdict_and_says() {
        use bg_win32::nettab::Outcome;
        let v = project_view(&Outcome::Vacant);
        assert_eq!(v.verdict, "vacant");
        assert!(v.occupants.is_empty() && v.failed_routes.is_empty());
        // 话术逐字来自 bg-win32 单源,适配层一个字没重写(重写就是第二套话术)
        assert_eq!(
            v.says,
            "四条表源(TCP/UDP × IPv4/IPv6)全部读取成功,没有任何行占用该端口"
        );

        let v = project_view(&Outcome::Occupied(vec![occ(
            4,
            bg_win32::nettab::OwnerTier::Full,
            None,
        )]));
        assert_eq!(v.verdict, "occupied");
        assert_eq!(v.says, "1 条占用记录");
        assert_eq!(v.occupants.len(), 1);
        let o = &v.occupants[0];
        assert_eq!((o.proto, o.family, o.state), ("TCP", "IPv4", "LISTEN"));
        assert_eq!(o.owner.tier, "full");
        assert_eq!(o.owner.tier_says, bg_win32::nettab::OwnerTier::Full.says());
        // 取不到启动时刻就留 None,不许折成 0(0 是"1970 年"这句话,不是"不知道")
        assert_eq!(o.owner.started_at_ms, None);
    }

    #[test]
    fn project_view_keeps_partial_routes_and_all_owner_tiers() {
        use bg_win32::nettab::{Outcome, OwnerTier, Route, RouteFailure};
        let v = project_view(&Outcome::Partial {
            occupants: vec![occ(7, OwnerTier::Denied, None)],
            failed: vec![RouteFailure {
                route: Route::UdpV6,
                detail: "拒绝访问(5)".to_string(),
            }],
        });
        assert_eq!(v.verdict, "partial");
        assert_eq!(v.occupants.len(), 1, "尽力清单不许因为一路失败就被丢掉");
        assert_eq!(
            v.failed_routes,
            vec![("UDP/IPv6", "拒绝访问(5)".to_string())],
            "路名逐字用 Route::label,不另立一套"
        );
        assert!(v.says.contains("尽力清单 1 条") && v.says.contains("空清单也不代表没人占用"));

        for (tier, key) in [
            (OwnerTier::Full, "full"),
            (OwnerTier::Reserved, "reserved"),
            (OwnerTier::Denied, "denied"),
            (OwnerTier::Gone, "gone"),
        ] {
            let v = project_view(&Outcome::Occupied(vec![occ(1, tier, None)]));
            assert_eq!(v.occupants[0].owner.tier, key);
            assert_eq!(v.occupants[0].owner.tier_says, tier.says());
            assert!(
                bg_modules::portkill::facts::OWNER_TIER_KEYS.contains(&key),
                "{key} 必须在方言层的档位键表里"
            );
        }
    }

    #[test]
    fn project_view_converts_started_at_to_epoch_ms() {
        use bg_win32::nettab::{Outcome, OwnerTier};
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_700_000_000_123);
        let v = project_view(&Outcome::Occupied(vec![occ(9, OwnerTier::Full, Some(at))]));
        assert_eq!(v.occupants[0].owner.started_at_ms, Some(1_700_000_000_123));
    }
}
