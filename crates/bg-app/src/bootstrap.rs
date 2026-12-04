//! 启动前置(数据根/日志/单实例/journal)+ 命令派发(Hosted 三件套走真引擎)。

use std::sync::{Arc, Mutex};

use bg_artifact::fetch;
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

    // 单实例:已有实例 → 唤窗后退出(唤窗在 bg-win32::window,波 0 接线)
    let single = bg_win32::single_instance::acquire(&format!("{}.main", product.app_id))?;
    if single.is_none() {
        tracing::warn!("另一实例在运行(唤窗接线前仅提示)");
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
                None => Reply::err(format!("{module} 正在处理其他操作，请稍后重试")),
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
            let settings = crate::settings::AppSettings { theme: mode };
            match crate::settings::save(&core.state_root, &settings) {
                Ok(()) => Reply::ok(&serde_json::json!({
                    "theme": theme_key(mode),
                    "is_dark": crate::settings::is_dark(mode),
                })),
                Err(e) => Reply::err(format!("主题保存失败: {e}")),
            }
        }
        Command::Quit { force } => {
            core.router.emit(Event::Notice {
                level: 0,
                text: format!("quit force={force}"),
            });
            Reply::ok(&true)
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
        Command::Hosted { .. } => unreachable!("hosted requests handled above"),
        Command::Module {
            module,
            method,
            args,
        } => match core.registry.get(&module) {
            Some(m) => match m.rpc(&method, args).await {
                Ok(v) => Reply::ok(&v),
                Err(e) => Reply::err(e),
            },
            None => Reply::err(format!("unknown module: {module}")),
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

/// 托管三件套:真引擎(bg-artifact Tree + fetch;进程走 Guard)。
async fn dispatch_hosted(
    core: &Arc<Core>,
    request_id: u64,
    module: &str,
    call: &HostedCommand,
) -> Reply {
    let Some(m) = core.registry.get(module) else {
        return Reply::err(format!("unknown module: {module}"));
    };
    let Some(spec) = m.spec() else {
        return Reply::err(format!("module {module} is not hosted"));
    };
    let tree = Tree::open(core.versions_root.clone(), spec);

    match call {
        // 总览:已装(meta)+ 远端(尽力;断网只回已装)+ 实例状态(页一次拉齐)
        HostedCommand::Overview => hosted_overview(core, &tree, spec).await,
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
        HostedCommand::Install { version } => {
            hosted_install(core, request_id, &tree, spec, version.clone()).await
        }
        HostedCommand::Uninstall { version } => hosted_uninstall(core, &tree, spec, version).await,
        HostedCommand::Start => with_guard(core, &tree, spec, GuardOp::Start).await,
        HostedCommand::Stop => with_guard(core, &tree, spec, GuardOp::Stop).await,
        HostedCommand::Activate => with_guard(core, &tree, spec, GuardOp::Activate).await,
    }
}

async fn hosted_overview(
    core: &Arc<Core>,
    tree: &Tree<'_>,
    spec: &'static bg_artifact::spec::Spec,
) -> Reply {
    // 通道分离(§1-6:hanxi 只有 Snipaste 方言视图有,百工通用化):本地账本读败
    // 不再整页失败,installed/installed_error 各走各的,远端与实例状态照常下发。
    let (installed, installed_error): (Vec<bg_artifact::tree::Meta>, Option<String>) =
        match tree.list() {
            Ok(v) => (v, None),
            Err(e) => {
                tracing::warn!(%e, "本地账本读取失败(不拖累远端通道)");
                (Vec::new(), Some(e.to_string()))
            }
        };
    // 账本降序(list() 契约),首位 = 当前落位版本(start/探活的目标,tree.rs:80-95)。
    let current_version = installed.first().map(|m| m.version.clone());
    // 实例状态:有落位才探(零副作用)。先看共享 Guard 表——百工自起的实例
    // 必须报 running(临时新造 Guard 会把自有进程误判 external);表里没有才现造探测外部实例。
    let mut status = "absent".to_string();
    let mut pid: Option<u32> = None;
    match tree.current_exe_dir() {
        Ok(Some(dir)) => {
            let existing = core
                .guards
                .lock()
                .unwrap()
                .get(spec.id)
                .and_then(|g| g.pid())
                .filter(|p| bg_win32::process::is_alive(*p));
            match existing {
                Some(p) => {
                    status = "running".into();
                    pid = Some(p);
                }
                _ => {
                    let mut g = bg_process::Guard::new(spec.id.into(), dir, spec.process.clone());
                    match g.probe().await {
                        // Lifecycle::Unknown = "探活中/状态未知"(status.rs:15-16):
                        // 与探活失败同义,折进 §2.1 的 unconfirmed,不混进 absent。
                        Ok(st) => {
                            pid = st.pid;
                            status = match st.lifecycle {
                                bg_process::Lifecycle::Unknown => "unconfirmed".into(),
                                other => format!("{other:?}").to_lowercase(),
                            };
                        }
                        // 探活失败 = "无法确认"而非"没在跑":绝不回落 absent(§3-T-B;
                        // hanxi 未实现,百工新增:误报 absent 会诱导用户在进程活着时卸载)。
                        Err(e) => {
                            tracing::warn!(%e, "实例探活失败:按 unconfirmed 下发");
                            status = "unconfirmed".into();
                        }
                    }
                }
            }
        }
        // 未安装(目录不存在):absent 是事实,不属"探活失败"。
        Ok(None) => {}
        // 连目录枚举都失败(账本通道之外的 IO 故障):同样不许谎报 absent。
        Err(e) => {
            tracing::warn!(%e, "落位目录不可判读:按 unconfirmed 下发");
            status = "unconfirmed".into();
        }
    }
    let running = matches!(status.as_str(), "running" | "external" | "starting");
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
                let installed_raw: Vec<String> =
                    installed.iter().map(|m| m.version.clone()).collect();
                let verdict = crate::radar::pick_update(
                    spec,
                    crate::radar::best_installed(spec, &installed_raw).as_deref(),
                    &list,
                )
                .map(|h| serde_json::json!({ "from": h.from, "to": h.to, "pre": h.pre }));
                (
                    list.iter()
                        .take(15)
                        .map(|r| {
                            crate::host_view::release_row(
                                spec,
                                r,
                                installed_raw.iter().any(|v| v == &r.version),
                                current_version.as_deref() == Some(r.version.as_str()),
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
    for local in &installed {
        if !remote
            .iter()
            .any(|r| r["version"].as_str() == Some(local.version.as_str()))
        {
            remote.push(crate::host_view::local_row(
                spec,
                &local.version,
                current_version.as_deref() == Some(local.version.as_str()),
                running,
            ));
        }
    }
    let caps = crate::host_view::capabilities(spec, &core.data_root);
    Reply::ok(&serde_json::json!({
        "module": spec.id,
        "releases": remote,
        "installed": installed.iter().map(|i| &i.version).collect::<Vec<_>>(),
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
        "has_main_window": caps["has_main_window"],
        "has_stdout_log": caps["has_stdout_log"],
        "actions": caps["actions"],
    }))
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
        Ok(()) => Reply::ok(&serde_json::json!({ "uninstalled": version })),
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
    let tmp = tmp_dir.join(&asset.name);
    let router = core.router.clone();
    let module = spec.id.to_string();
    let url = asset.browser.clone().unwrap_or_else(|| asset.url.clone());
    let sha = asset.digest.clone();
    let name = asset.name.clone();
    let tmp2 = tmp.clone();
    let dl = tokio::task::spawn_blocking(move || {
        fetch::download_blocking(&url, sha.as_deref(), &tmp2, |done, total| {
            router.emit_buffered(Event::Progress {
                request_id,
                task: format!("{module}:install"),
                module: module.clone(),
                done,
                total,
                desc: format!("下载 {name}"),
            });
        })
    })
    .await;
    let dl = match dl {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e),
        Err(e) => Err(bg_artifact::Error::Tx(format!("blocking join: {e}"))),
    };
    if let Err(e) = dl {
        let _ = std::fs::remove_file(&tmp);
        return Reply::err(format!("下载失败: {e}"));
    }

    // 事务落位(staging→锚点→rename;失败零残留)
    let dest = match tree.install(&tmp, &want_ver, asset.digest.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Reply::err(format!("落位失败: {e}"));
        }
    };
    let _ = std::fs::remove_file(&tmp);
    tracing::info!(
        module = spec.id,
        version = %want_ver,
        exe = %dest.join(&spec.process.exe).display(),
        "installed"
    );
    Reply::ok(&serde_json::json!({ "installed": want_ver, "dir": dest.to_string_lossy() }))
}

/// Guard 动作枚举(闭包签名跨借用活不过 await,枚举最干净)。
enum GuardOp {
    Start,
    Stop,
    Activate,
}

/// Guard 借用表(装过才可能有):按 spec 现造;同 id 复用保状态连续。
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
    let mut guard = core
        .guards
        .lock()
        .unwrap()
        .remove(spec.id)
        .unwrap_or_else(|| {
            // grace 档位:spec.process.grace_ms 随 ProcessRule 一并入 Guard ——
            // bg-process 已把数值位收成单源(guard.rs:88 `new` 直接吃 rule.grace_ms,
            // None 落引擎默认 2000),装配根无需再调 with_grace_ms;档位映射由
            // tests/spec_wiring.rs 钉死。
            // TODO(接线,bg-process 所有权,本轮禁改):guard.rs:147 `args: self.rule.args.clone()`
            // 原样透传,占位符(%VER% 之类)未展开——piik/frpc 的动态 args 模板波由
            // bg-process 负责人落地,已随本轮结果上报 Main。
            bg_process::Guard::new(spec.id.into(), exe_dir.clone(), spec.process.clone())
        });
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

fn channel_of(cmd: &Command) -> String {
    match cmd {
        Command::Catalog => "catalog".into(),
        Command::Search { .. } => "search".into(),
        Command::CheckAllUpdates => "radar".into(),
        Command::SetTheme { .. } => "theme".into(),
        Command::Quit { .. } => "quit".into(),
        Command::OpenDataDir => "data-dir".into(),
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
