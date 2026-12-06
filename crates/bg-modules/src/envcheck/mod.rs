//! envcheck(检测半边 D57a ⑨ + 装/升执行半边 D57b ⑩)—— 自建模块轨道的一家:
//! 本机开发工具链只读探测,加 npm 白名单的一键装/升(**卸未批:零动词零出入口**)。
//!
//! 判据住 `facts.rs`(四态探测/Git 脱敏/路径与家底归一/版本关系/逐工具解析/
//!     npm 白名单目录/空间家底目录表 ⑥⑦)、采集面与注入缝住 `collect.rs`(探测器表 +
//!     DetectProbe/UpstreamProbe/DiskProbe 三枚 trait + 结果投影 + 缺件档)、执行档住
//!     `exec.rs`(NpmExec 缝 + 双闸 + 白名单当场拒 + 单槽 + 不可取消声明)、声明面住
//!     `spec.rs`(身份/来源/能力位/话术/红线①三层机械钉)。
//! 本文件只做契约装配,**不写判据**(写了就得复制一份 —— 档案 #2 的形状)。
//!
//! **预算口径**:xtask dialect 闸只数本文件行数(`xtask/src/gate.rs` DIALECT_CAP=300,
//! 读 `<模块目录>/mod.rs`;`spec.rs`/`facts.rs`/`collect.rs` 不计)。超了就再拆子文件,
//!     **绝不删判据注释凑数**。
//!
//! # 轨道形状(逐件照 sysinfo/mod.rs + portkill/mod.rs)
//! | 件 | 本家的落点 | 说明 |
//! |---|---|---|
//! | 目录条目 | `spec::ENTRY`(`kind: KindTag::Native`) | 与托管家族同一份 `CatalogEntry`,搜索/分组零特例 |
//! | 引擎接管 | `Module::spec()` → **`None`** | 唯一接管开关(pump/bootstrap 按它分叉),不立 id 名单 |
//! | 查询 | `rpc("tools.detect", {name?})` 等六动词 + 执行两颗 | 见 `spec::QUERY_VERBS` 与 `spec::EXEC_VERBS`(装/升=D57b ⑩已批;**卸零登记**) |
//! | 取数 | 四枚 trait 由**装配根**实现并注入 | bg-modules 不许 unsafe/子进程/HTTP;未注入走缺件档(红线③);执行缝 `exec::NpmExec` 同纪律 |
//! | 结果表 | 四态 + `hint` + `errors` 语义内嵌 | Installed/Unreadable/Missing/ProbeFailed 四套话术不折叠(红线②) |
//!
//! # 接线点清单(2026-12-07,谁挡在哪;原文进交付汇报)
//! 1. **采集/执行件不在本 crate**:LookPath/子进程/磁盘度量/官网 HTTP 全在装配根
//!    (`bg-win32`/`bg-process`/`bg-artifact::fetch`);本 crate 只交判据与形状,经
//!    [`set_detect`]/[`set_upstream`]/[`set_disk`] 三枚只读缝 + [`set_npm_exec`]/
//!    [`set_exec_gate_root`] 两枚执行面接进来。
//!    未注入时 `tools.detect`/`git.config`/`upstream.query`/`disk.usage` 各回**缺件清单**,
//!    绝不给空表、绝不演"没有新版"(红线③);`npm.install`/`npm.upgrade` 缺件时回
//!    `stage:"unwired"` 结构化拒,**绝不谎报已装/已升**(exec.rs 纪律 4)。
//! 2. **注册行由主会话代加**:`pub mod envcheck;`(lib.rs 归他人)。落地时要同步改
//!    `registry.rs` 两处计数 + id 名单 + `icon_track` 表(见接线点 3)、
//!    `dispatch_offline.rs` 骨架数、`terminate_action.rs` 计数基座(自建模块永远不该有强杀钮)、
//!    `host_view.rs` 假目录与导航断言、`bg-app` bootstrap 的三枚注入。
//! 3. **图标缺口**:`i:wrench` 不在矢量字形池(`button.slint` 实测无 wrench)⇒ 屏上今天回落
//!    `i:box`;补字形或承认回落待主会话裁(见 `spec::NativeDecl::icon_gap`)。
//! 4. **UI 侧要新立一个视图**:模块页现在"打开就发 `HostedCommand::Overview`"会吃
//!    「not hosted」错误条;本家要一张"工具四态表 + git 脱敏列表 + 官网关系 + 空间家底"的
//!    结果表视图,形状写进汇报,本波零 UI 改动。

pub mod collect;
pub mod exec;
pub mod facts;
pub mod spec;
pub mod upstream;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::Value;

use crate::trait_::{Module, ModuleKind};
use collect::{DetectProbe, DiskProbe, Engine, UpstreamProbe};

pub use spec::{decl, entry};

// ── 三枚注入位(OnceLock:装配根各注一次,之后只读;重复注入返回 false) ──────────

static DETECT: OnceLock<Arc<dyn DetectProbe>> = OnceLock::new();
static UPSTREAM: OnceLock<Arc<dyn UpstreamProbe>> = OnceLock::new();
static DISK: OnceLock<Arc<dyn DiskProbe>> = OnceLock::new();

/// 装配根注入本地探测件(LookPath/子进程/git 配置)。
pub fn set_detect(p: Arc<dyn DetectProbe>) -> bool {
    DETECT.set(p).is_ok()
}
/// 装配根注入官网版本件(HTTP 经 `bg-artifact::fetch`;红线③的唯一外部通路)。
pub fn set_upstream(p: Arc<dyn UpstreamProbe>) -> bool {
    UPSTREAM.set(p).is_ok()
}
/// 装配根注入空间家底件(目录度量)。
pub fn set_disk(p: Arc<dyn DiskProbe>) -> bool {
    DISK.set(p).is_ok()
}

/// 各接缝是否已接线(UI 据此把对应钮判灰,而不是点了才吃错误)。
pub fn has_detect() -> bool {
    DETECT.get().is_some()
}
pub fn has_upstream() -> bool {
    UPSTREAM.get().is_some()
}
pub fn has_disk() -> bool {
    DISK.get().is_some()
}

// ── 执行档(D57b ⑩ 装/升)注入位:缝 + 闸目录 + 全局树单槽 ──────────────────────

static NPM_EXEC: OnceLock<Arc<dyn exec::NpmExec>> = OnceLock::new();
static EXEC_GATE_ROOT: OnceLock<PathBuf> = OnceLock::new();
/// npm 全局树单槽(生产唯一一把,hanxi `manager.go:30-31` 同式;跨装/升两动词共享)。
static EXEC_SLOT: LazyLock<Arc<Mutex<Option<exec::Busy>>>> =
    LazyLock::new(|| Arc::new(Mutex::new(None)));

/// 装配根注入 npm 执行件(子进程在 `bg-process`,PATH 搜索在 `bg-win32`)。
pub fn set_npm_exec(p: Arc<dyn exec::NpmExec>) -> bool {
    NPM_EXEC.set(p).is_ok()
}
/// 装配根注入执行档闸目录(`bg_kernel::capswitch` 授权档所在,portkill/wsl 同式)。
pub fn set_exec_gate_root(root: PathBuf) -> bool {
    EXEC_GATE_ROOT.set(root).is_ok()
}
/// 执行缝是否已接线(UI 据此判灰装/升钮;未接线时回执走缺件档,绝不谎报)。
pub fn has_npm_exec() -> bool {
    NPM_EXEC.get().is_some()
}

fn exec_engine() -> exec::Engine {
    exec::Engine {
        npm: NPM_EXEC.get().cloned(),
        state_root: EXEC_GATE_ROOT.get().cloned(),
        busy: Arc::clone(&EXEC_SLOT),
    }
}

fn engine() -> Engine {
    Engine {
        detect: DETECT.get().cloned(),
        upstream: UPSTREAM.get().cloned(),
        disk: DISK.get().cloned(),
    }
}

/// envcheck:检测半边只读;执行半边(D57b ⑩)= npm 白名单装/升,零托管进程。
#[derive(Default)]
pub struct EnvCheck;

#[async_trait]
impl Module for EnvCheck {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` 就是自建轨的接管裁决本身(论证单源 `sysinfo/spec.rs` 头注三证):
    /// 本家没有落位目录/版本表/托管进程可声明;装/升**不从 Spec 进**(走
    /// `npm.*` 方言动词,capswitch `Envcheck` 键闸),卸从未批准、连登记位都不开。
    fn spec(&self) -> Option<&'static Spec> {
        None
    }

    /// 查询面 + 执行面(`npm.install`/`npm.upgrade` 两颗路由进 `exec::reply`,序与
    /// 拒档全在 exec.rs;其余动词一律走只读投影)。**没有版本面可查** ⇒ 不覆写
    /// `update_check`(trait 默认 `Ok(None)`);也没有首启/退出钩子(`module.go`
    /// `OnInit`/`OnDestroy` 皆空)。官网版本对比是本家自己的 `upstream.query` 动词,
    /// 与引擎的 `update_check` 雷达无关。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        if method.starts_with("npm.") {
            // 装/升是一次**最长 10 分钟**的同步子进程（hanxi `npmtool/npmcmd.go:18`/`:39` 的预算）。
            // 绝不能在 async 任务上干等 —— 那会把这一家占住的 worker 整段锁死，
            // 同文件其它动作与别的模块回执都得排队（照 `bg-app` 侧 observe_sizes /
            // terminate 的 `spawn_blocking` 纪律，2026-12-07 主会话接线时定）。
            let eng = exec_engine();
            let m = method.to_string();
            let a = args.clone();
            let v = tokio::task::spawn_blocking(move || exec::reply(&eng, &m, &a))
                .await
                .map_err(|e| format!("npm 执行任务被中止: {e}"))??;
            return Ok(v);
        }
        if method == "upstream.query" {
            // 官网对照最长是 12 秒 × 跳数 × 端点数（`http_get_text_pinned` 的超时口径），
            // **绝不能占 dispatch worker** —— 与上面 npm 那支同一个纪律（2026-12-07 接线时定）。
            // 缓存新鲜期（10 分钟）内的第二次查询零网络，仍走这条支路只是为了不分叉两条投递路。
            let eng = engine();
            let m = method.to_string();
            let a = args.clone();
            let v = tokio::task::spawn_blocking(move || collect::reply(&eng, &m, &a))
                .await
                .map_err(|e| format!("官网对照任务被中止: {e}"))??;
            return Ok(v);
        }
        collect::reply(&engine(), method, &args).map_err(Into::into)
    }
}

crate::register_module!(spec::ENTRY, EnvCheck);
