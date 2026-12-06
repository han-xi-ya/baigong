//! sysinfo(系统档案)—— **百工自建模块轨道的第一家**。
//!
//! 判据住在 `facts.rs`(三态事实与归一,零 IO)、采集表住在 `collect.rs`
//! (八段字段表 + 分档投影 + 结果表 + 注入面)、声明面住在 `spec.rs`
//! (身份/来源/能力位/话术/残留,每个"不适用"配一句为什么)。
//! 本文件只做契约装配,**不写判据**(写了就得把 facts 复制一份 —— 档案 #2 的形状)。
//!
//! **预算口径**:xtask dialect 闸只数本文件的行数(`xtask/src/gate.rs:39` `DIALECT_CAP = 300`,
//! 读 `<模块目录>/mod.rs`;`spec.rs`/`facts.rs`/`collect.rs` 不计)。超了就再拆子文件,**绝不删判据注释凑数**。
//!
//! # 自建轨道的形状(后面 8 家照抄这一份)
//! | 件 | 本家的落点 | 说明 |
//! |---|---|---|
//! | 目录条目 | `spec::ENTRY`(`kind: KindTag::Native`) | 与托管家族同一份 `CatalogEntry`,搜索/分组/图标轨零特例 |
//! | 引擎接管 | `Module::spec()` → **`None`** | 这是唯一的接管开关:`pump.rs:166-172` 与 `bootstrap.rs:334` 都按它分叉,**不立 id 名单** |
//! | 查询 | `rpc("report.collect", {level})` | 结果表形状见 [`collect::report`] |
//! | 进度 / 取消 | **无**(本家不适用) | 单次同步毫秒级采集,没有在途态;理由在 `spec::NativeDecl::progress`/`cancel` |
//! | 结果表 | `sections` 对象 + `errors` 数组 | 两档都透传 errors;每格 `Known(值)` 或 `Absent(原因)` |
//! | 取数 | `collect::Source` 由**装配根**实现并注入 | bg-modules 不许出现 `unsafe`(gate 实测),见下"接线点 1" |
//!
//! # 接线点清单(2026-12-07 实测,谁挡在哪)
//! 1. **采集件不在本 crate**:`gate(unsafe)` 只放行 `crates/bg-win32`
//!    (`xtask/src/gate.rs:38`),而 `crates/bg-modules/Cargo.toml` 未声明 bg-win32 依赖
//!    (边表允许:`gate.rs:20-23`,但 `bootstrap.rs:259-261` 的注释写的是反话「bg-modules
//!    不依赖 bg-win32(依赖方向纪律)」—— 口径与代码不一致,已进汇报的待裁项)。
//!    ⇒ 装配根实现 [`collect::Source`],在 bootstrap 里调 [`set_source`] 注入;
//!    缺的采集件一次列齐在 [`collect::MISSING_PRIMITIVES`](10 项),现成件 3 项在
//!    [`collect::REUSED_PRIMITIVES`]。未注入前 `report.collect` 回**缺件清单**而不是空表。
//! 2. **注册行由主会话代加**:`pub mod sysinfo;`(lib.rs 归他人)。落地时要同步改
//!    `registry.rs` 两处计数 + id 名单、`dispatch_offline.rs:49` 的 15、
//!    `terminate_action.rs` 的计数基座(它按"在册非包渠道"数,自建模块**永远不该有**
//!    强杀钮,不改这条会在注册当天报红),以及 `host_view.rs` 假目录与导航断言。原文见汇报。
//! 3. **UI 侧要新立一个视图**:模块页现在是"打开就发 `HostedCommand::Overview`"
//!    (`pump.rs:947-955` 无条件),自建模块会直接吃到 `bootstrap.rs:334` 的
//!    「module sysinfo is not hosted」错误条 ⇒ 视图形状(结果表 + 采集时刻 + 告警 banner)
//!    写在汇报里给主会话,本波零 UI 改动。
//! 4. **维护动作只登记不实施**:`purge.standby`/`purge.workingsets` 两枚动词在
//!    `spec::MAINTENANCE_REGISTERED` 里挂着(未实施位 false),调用一律拒手并说清单列批准
//!    这道程序(D54「内存清理等写动作不捆绑」、MODULES.md:101「其他维护动作需单列」)。

pub mod collect;
pub mod facts;
pub mod spec;

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::Value;

use crate::trait_::{Module, ModuleKind};
use collect::{Engine, Source};

pub use spec::{decl, entry};

/// 采集器注入位。`OnceLock` 而不是 `Mutex<Option<…>>`:装配根在 bootstrap 里注一次,
/// 之后只读;重复注入返回 false(第二次注入必须显式 `reset`,不许悄悄换引擎)。
static SOURCE: OnceLock<Arc<dyn Source>> = OnceLock::new();

/// 装配根注入采集器(`true` = 本次生效)。
pub fn set_source(src: Arc<dyn Source>) -> bool {
    SOURCE.set(src).is_ok()
}

/// 采集器是否已接线(UI 可据此把"刷新"钮判灰,而不是点了才吃错误)。
pub fn has_source() -> bool {
    SOURCE.get().is_some()
}

fn engine() -> Engine {
    match SOURCE.get() {
        Some(src) => Engine::with(src.clone()),
        None => Engine::detached(),
    }
}

/// sysinfo:零进程、零落盘、零出网的只读档案。
#[derive(Default)]
pub struct SysInfo;

#[async_trait]
impl Module for SysInfo {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// **`None` 就是本轨道的裁决本身**(论证见 `spec.rs` 头注 B 路三证):
    /// `spec()` 在场 = 向引擎声明"我有落位目录/我有版本表/我可能托管进程",
    /// 三件在本家都不成立;而目录、搜索、导航读的是 `CatalogEntry`,与这里无关。
    fn spec(&self) -> Option<&'static Spec> {
        None
    }

    /// 查询面。**没有版本面可查** ⇒ 不覆写 `update_check`(trait 默认 `Ok(None)`),
    /// 与 hanxi 侧同形:全包无 `CheckUpdate` 实现者(`module.go` 全文无该方法)。
    /// 也没有首启/退出钩子可挂(`module.go:61-62` `OnInit`/`OnDestroy` 皆空)。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        collect::reply(&engine(), method, &args).map_err(Into::into)
    }
}

crate::register_module!(spec::ENTRY, SysInfo);
