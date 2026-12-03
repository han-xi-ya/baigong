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
            Ok(list) => Reply::ok(&serde_json::json!({
                "releases": list.iter().map(|r| serde_json::json!({
                    "version": r.version, "pre": r.pre_release,
                    "assets": r.assets.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })),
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
    let installed = match tree.list() {
        Ok(v) => v,
        Err(e) => return Reply::err(e),
    };
    // 实例状态:有落位才探(零副作用)。先看共享 Guard 表——百工自起的实例
    // 必须报 running(临时新造 Guard 会把自有进程误判 external);表里没有才现造探测外部实例。
    let mut status = "absent".to_string();
    let mut pid: Option<u32> = None;
    if let Ok(Some(dir)) = tree.current_exe_dir() {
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
                if let Ok(st) = g.probe().await {
                    status = format!("{:?}", st.lifecycle).to_lowercase();
                    pid = st.pid;
                }
            }
        }
    }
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
                            let chosen = spec.asset.pick(&r.assets, &r.version);
                            serde_json::json!({
                                "version": r.version,
                                "installed": installed.iter().any(|i| i.version == r.version),
                                "is_pre": r.pre_release,
                                "has_asset": chosen.is_some(),
                            })
                        })
                        .collect(),
                    None,
                    verdict,
                )
            }
            // 远端故障单独报告，本地已装列表仍然可用。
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
            remote.push(serde_json::json!({
                "version": local.version,
                "installed": true,
                "is_pre": false,
                "has_asset": false,
            }));
        }
    }
    Reply::ok(&serde_json::json!({
        "module": spec.id,
        "installed": installed.iter().map(|i| &i.version).collect::<Vec<_>>(),
        "releases": remote,
        "remote_error": remote_error,
        // 有新版则 {"from","to","pre"};无新版/未装/远端故障 = null(不谎报)
        "update": update,
        "status": status,
        "pid": pid,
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
        Ok(l) => l,
        Err(e) => return Reply::err(e),
    };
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
