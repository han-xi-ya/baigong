//! 启动前置(数据根/日志/单实例/journal)+ 命令派发(Hosted 三件套走真引擎)。

use std::sync::{Arc, Mutex};

use bg_artifact::fetch;
use bg_artifact::tree::Tree;
use bg_rpc::{Command, Event, HostedCommand, Reply};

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
    let channel = channel_of(&cmd);
    let reply: Reply = match cmd {
        Command::Catalog => match serde_json::to_value(core.registry.catalog()) {
            Ok(v) => Reply(v),
            Err(e) => Reply::err(e),
        },
        Command::Search { query, limit } => Reply::ok(&search(&core.registry, &query, limit)),
        Command::CheckAllUpdates => {
            tracing::info!(queued = core.registry.len(), "update radar tick");
            Reply::ok(&serde_json::json!({ "queued": core.registry.len() }))
        }
        Command::SetTheme { mode } => {
            tracing::info!(?mode, "theme persisted(波1:进 state/app.json)");
            Reply::ok(&true)
        }
        Command::Quit { force } => {
            core.router.emit(Event::Notice {
                level: 0,
                text: format!("quit force={force}"),
            });
            Reply::ok(&true)
        }
        Command::OpenDataDir => Reply::err("bg-win32::shell-open 未接线(波0)"),
        Command::Hosted { module, call } => dispatch_hosted(core, &module, call).await,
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
        channel: channel.into(),
        json: reply.0.to_string(),
    });
}

/// 托管三件套:真引擎(bg-artifact Tree + fetch;进程走 Guard)。
async fn dispatch_hosted(core: &Arc<Core>, module: &str, call: HostedCommand) -> Reply {
    let Some(m) = core.registry.get(module) else {
        return Reply::err(format!("unknown module: {module}"));
    };
    let Some(spec) = m.spec() else {
        return Reply::err(format!("module {module} is not hosted"));
    };
    let tree = Tree::open(core.versions_root.clone(), spec);

    match call {
        // 总览:已装(meta)+ 远端(尽力;断网只回已装)
        HostedCommand::Overview => hosted_overview(&tree, spec).await,
        HostedCommand::ListRemote => match fetch::releases(&spec.source).await {
            Ok(list) => Reply::ok(&serde_json::json!({
                "releases": list.iter().map(|r| serde_json::json!({
                    "version": r.version, "pre": r.pre_release,
                    "assets": r.assets.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })),
            Err(e) => Reply::err(e),
        },
        HostedCommand::Install { version } => hosted_install(core, &tree, spec, version).await,
        HostedCommand::Uninstall { version } => match tree.uninstall(&version) {
            Ok(()) => Reply::ok(&serde_json::json!({ "uninstalled": version })),
            Err(e) => Reply::err(e),
        },
        HostedCommand::Start => with_guard(core, &tree, spec, GuardOp::Start).await,
        HostedCommand::Stop => with_guard(core, &tree, spec, GuardOp::Stop).await,
        HostedCommand::Activate => with_guard(core, &tree, spec, GuardOp::Activate).await,
    }
}

async fn hosted_overview(tree: &Tree<'_>, spec: &bg_artifact::spec::Spec) -> Reply {
    let installed = match tree.list() {
        Ok(v) => v,
        Err(e) => return Reply::err(e),
    };
    let remote: Vec<serde_json::Value> = match fetch::releases(&spec.source).await {
        Ok(list) => list
            .iter()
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
        // 断网不是错:Overview 仍给已装面(UI 显示"远端不可达")
        Err(e) => {
            tracing::warn!(%e, "remote list unreachable");
            Vec::new()
        }
    };
    Reply::ok(&serde_json::json!({
        "installed": installed.iter().map(|i| &i.version).collect::<Vec<_>>(),
        "releases": remote,
    }))
}

async fn hosted_install(
    core: &Arc<Core>,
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
        GuardOp::Activate => guard
            .activate()
            .await
            .map(|ok| serde_json::json!({ "activated": ok })),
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

fn channel_of(cmd: &Command) -> &'static str {
    match cmd {
        Command::Catalog => "catalog",
        Command::Search { .. } => "search",
        Command::CheckAllUpdates => "radar",
        Command::SetTheme { .. } => "theme",
        Command::Quit { .. } => "quit",
        Command::OpenDataDir => "open",
        Command::Hosted { .. } => "hosted",
        Command::Module { .. } => "module",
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
        .map(|e| serde_json::json!({ "id": e.id, "name": e.name_cn, "kind": format!("{:?}", e.kind) }))
        .collect()
}
