//! 启动前置(1-4)+ 命令派发(7 之后的核心回路)。

use std::sync::Arc;

use bg_rpc::{Command, Event, HostedCommand, Reply, Router};

/// 便携判定:exe 同目录存在 `baigongdata/` 即便携根。
/// (dataroot::resolve 已优先探测;此处留显式入口给打包脚本/迁移向导自检。)
pub fn ensure_portable() {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
    if let Some(dir) = exe_dir {
        if dir.join(bg_kernel::PRODUCT.data_dir).is_dir() {
            tracing::info!(root = %dir.join(bg_kernel::PRODUCT.data_dir).display(), "portable root");
        }
    }
}

pub struct Boot {
    pub root: bg_kernel::dataroot::DataRoot,
    /// 持有即单实例锁生效;进程退出 OS 兜底
    _single: Option<bg_win32::single_instance::SingleInstance>,
}

pub fn run() -> anyhow::Result<Boot> {
    let product = &bg_kernel::PRODUCT;
    // 数据根:解析失败 = 面板级报错的源头(绝不静默降级)
    let root = bg_kernel::dataroot::resolve(product)?;
    bg_kernel::logging::init(Some(&root.logs()));
    tracing::info!(
        root = %root.path.display(),
        kind = ?root.kind,
        legacy = ?root.legacy,
        "data root"
    );
    root.ensure_layout()?;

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
pub fn spawn_dispatch(
    rt: &tokio::runtime::Runtime,
    router: Arc<Router>,
    registry: Arc<bg_modules::Registry>,
    mut rx: tokio::sync::mpsc::Receiver<Command>,
) {
    rt.spawn(async move {
        while let Some(cmd) = rx.recv().await {
            let router = router.clone();
            let registry = registry.clone();
            tokio::spawn(async move { dispatch(&router, &registry, cmd).await });
        }
    });
}

/// 命令派发:bg-rpc 不认识模块,路由表在这里(装配根特权)。
pub async fn dispatch(router: &Router, registry: &bg_modules::Registry, cmd: Command) {
    let channel = channel_of(&cmd);
    let reply: Reply = match cmd {
        Command::Catalog => match serde_json::to_value(registry.catalog()) {
            Ok(v) => Reply(v),
            Err(e) => Reply::err(e),
        },
        Command::Search { query, limit } => Reply::ok(&search(registry, &query, limit)),
        Command::CheckAllUpdates => {
            tracing::info!(queued = registry.len(), "update radar tick(波0接线)");
            Reply::ok(&serde_json::json!({ "queued": registry.len() }))
        }
        Command::SetTheme { mode } => {
            tracing::info!(?mode, "theme persisted(波1:进 state/app.json)");
            Reply::ok(&true)
        }
        Command::Quit { force } => {
            router.emit(Event::Notice {
                level: 0,
                text: format!("quit force={force}"),
            });
            Reply::ok(&true)
        }
        Command::OpenDataDir => Reply::err("bg-win32::shell-open 未接线(波0)"),
        Command::Hosted { module, call } => dispatch_hosted(registry, &module, call).await,
        Command::Module {
            module,
            method,
            args,
        } => match registry.get(&module) {
            Some(m) => match m.rpc(&method, args).await {
                Ok(v) => Reply::ok(&v),
                Err(e) => Reply::err(e),
            },
            None => Reply::err(format!("unknown module: {module}")),
        },
    };
    router.emit(Event::Reply {
        channel: channel.into(),
        json: reply.0.to_string(),
    });
}

/// 托管三件套:引擎边界(bg-artifact/bg-process 接线后替换 not-wired 回执)。
async fn dispatch_hosted(
    registry: &bg_modules::Registry,
    module: &str,
    call: HostedCommand,
) -> Reply {
    let Some(m) = registry.get(module) else {
        return Reply::err(format!("unknown module: {module}"));
    };
    match m.spec() {
        Some(spec) => {
            tracing::debug!(module, ?call, "hosted call → 引擎(波0)");
            Reply::err(format!(
                "托管引擎未接线(波0): {module} / spec.id={}",
                spec.id
            ))
        }
        None => Reply::err(format!("module {module} is not hosted")),
    }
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
        .map(|e| {
            serde_json::json!({ "id": e.id, "name": e.name_cn, "kind": format!("{:?}", e.kind) })
        })
        .collect()
}
