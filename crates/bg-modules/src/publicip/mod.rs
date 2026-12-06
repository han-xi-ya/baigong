//! publicip —— 自建轨道第六家(D57a ⑤;落位序在 wifi 第四家、envcheck 第五家之后)的
//! **契约装配**:四态判据与聚合住
//! [`diag`](diag 头注的五道序),取证常量与话术单源住 [`facts`],声明面住 [`spec`]。
//! 本文件只做注入位、rpc 投影与动词路由,不写第二份判据(轨道纪律 #2)。
//!
//! **预算口径**:xtask dialect 闸只数本文件行数(`xtask/src/gate.rs:39` DIALECT_CAP=300,
//! 读 `<模块目录>/mod.rs`;其余文件不计)。
//!
//! # 与 portkill 轨形的同与异(任务书硬口径②的落点)
//! - **同**:取数件住装配根 —— bg-modules 不引 ureq 直连(依赖边界),出网腿是
//!   [`diag::RemoteProbe`] 注入缝;未接线回**缺件清单**,绝不演成"查过了/没有出口";
//! - **异**:portkill 是 Kill 档双闸(grants + destructive.json),本家是 **Network 档
//!   单闸**(`Capability::PublicIp`,键 `publicip`,默认关):闸形制照 [`kill.rs 的
//!   gate_decision/gate_refusal 对`](../portkill/kill.rs)`——拒因 = `Decision` Display
//!   原文上屏零折叠 —— 但**不叠 destructive 总闸**(capswitch.rs `check()` 只对
//!   Tier::Kill 读第二文件,当场实证,不脑补)。wifi/envcheck-detect 是只读档无闸,
//!   本家与那两家的分界就在这一颗键上。
//!
//! # 接线状态(2026-12-07 交付时点)
//! 1. 注册行 `pub mod publicip;`、registry 计数、host_view `native_page()` 一条、
//!    icon_track 臂与假目录:**归主会话代改**(清单见交付汇报 R 条目);交付前
//!    `tests/publicip_spec.rs` 用 `#[path]` 替身把本目录编进测试 crate(形制照
//!    quicklook/portkill spec 闸),注册落地后替身换 `use bg_modules::publicip` 一行,
//!    **判据一字不改**;
//! 2. 出网腿效果件:bg-artifact 需一枚通用 GET 口(现 API 面向 release 列表)——
//!    本家**不改 bg-artifact**(边界),签名提案进 R 条目;装配根在它之上包
//!    `RemoteProbe` 适配器并 [`set_probe`] 注入;
//! 3. 闸目录 = 装配根的 state 根,[`set_gate_state_root`] 一注即接(与 portkill 执行档
//!    同目录不同键);取消泵线接 [`cancel_run`]。三件都缺的今天,屏上全是
//!    `stage:"unwired"` + 缺件清单([`facts::WIRING_ITEMS`]),没有一张假结果表。

pub mod diag;
pub mod facts;
pub mod parse;
pub mod spec;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use bg_artifact::Cancel;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};
use diag::{Engine, RemoteProbe};

pub use spec::decl;

/// 出网缝注入位(OnceLock 形制:装配根注一次,重复注入不静默换引擎)。
static PROBE: OnceLock<Arc<dyn RemoteProbe>> = OnceLock::new();
/// 能力开关闸的 state 目录(capswitch 授权档所在)。
static STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();
/// 在途令牌位:`ip.query` 开工时 [`begin_run`] 换上新 `Cancel`,泵线调 [`cancel_run`]
/// 只打在途那份;新 run 不吃旧毒(位是一次性的,撤了也不牵连下一轮)。
/// `Option` 起步:Cancel::new 不是 const fn,静态里造不出来。
static RUNNING: Mutex<Option<Cancel>> = Mutex::new(None);

/// 装配根注入出网探针(`true` = 本次生效)。
pub fn set_probe(p: Arc<dyn RemoteProbe>) -> bool {
    PROBE.set(p).is_ok()
}
/// 装配根注入闸目录(`true` = 本次生效)。
pub fn set_gate_state_root(root: PathBuf) -> bool {
    STATE_ROOT.set(root).is_ok()
}
/// 出网腿是否已接线(UI 据此把"查询"钮判灰,而不是点了才吃错误)。
pub fn has_probe() -> bool {
    PROBE.get().is_some()
}
/// 闸目录是否已注入(未注入 = 闸无法回答 = 一律拒,屏上说缺哪件)。
pub fn has_gate() -> bool {
    STATE_ROOT.get().is_some()
}

/// 开一轮新诊断:换发新取消位并登记为在途(`ip.query` 生产路径持有)。
pub fn begin_run() -> Cancel {
    let c = Cancel::new();
    if let Ok(mut slot) = RUNNING.lock() {
        *slot = Some(c.clone());
    }
    c
}

/// 取消当前在途诊断(装配根取消钮的落点;无在途 = 打空位,无害)。
pub fn cancel_run() {
    if let Ok(slot) = RUNNING.lock() {
        if let Some(c) = slot.as_ref() {
            c.cancel();
        }
    }
}

fn engine() -> Engine {
    Engine {
        probe: PROBE.get().cloned(),
        state_root: STATE_ROOT.get().cloned(),
        cancel: begin_run(),
        now: diag::system_now,
    }
}

/// 计划屏(源清单/档位域/纪律/接线态;全是既有事实的对外投影,零新话术)。
pub fn plan() -> Value {
    json!({
        "fields": facts::SCREEN_FIELDS,
        "rowFields": facts::ROW_FIELDS,
        "familyVerdicts": facts::FAMILY_VERDICTS,
        "rowOutcomes": facts::ROW_OUTCOMES,
        "truth": facts::TRUTH_DISCIPLINE,
        "providers": {
            "v4": facts::PROVIDERS_V4.iter().map(|(u, l)| json!({"url": u, "hanxi": l})).collect::<Vec<_>>(),
            "v6": facts::PROVIDERS_V6.iter().map(|(u, l)| json!({"url": u, "hanxi": l})).collect::<Vec<_>>(),
        },
        "poll": facts::POLL_DIVERGENCE,
        "timeout": facts::ADAPTER_CONTRACT[0].1,
        "cancel": facts::CANCEL_DISCIPLINE,
        "cache": facts::CACHE_DISCIPLINE,
        "adaptersGap": facts::ADAPTERS_GAP,
        "parse": facts::PARSE_PROVENANCE,
        "verbs": spec::QUERY_VERBS,
        "unimplemented": spec::UNIMPLEMENTED.iter().map(|(v, src, why, wired)| json!({
            "verb": v, "hanxi": src, "why": why, "wired": wired,
        })).collect::<Vec<_>>(),
        "capability": {"key": spec::CAPABILITY_KEY, "tier": spec::CAPABILITY_TIER, "default": "关"},
        "wired": has_probe(),
        "gateRootSet": has_gate(),
        "executeReserved": decl().registered_unimplemented,
    })
}

/// 敏感面声明(出网即披露;两通道投影与 hanxi 代理链语义差,单源在此)。
pub fn sensitivity() -> Value {
    json!({
        "outbound": facts::SCREEN_NEEDS_OUTBOUND,
        "screen": "IP 值全文上屏(出口本就是探测对象)",
        "log": facts::LOG_PROJECTION,
        "egressMeaning": "百工直连 = 本机裸出口；hanxi 走 netx 代理链 = 开了系统代理时探得的是**代理出口**（service.go:55-57 N25 裁决原注）——两家\"出口\"语义不同,屏上话术不许互相顶",
        "gate": decl().gate,
    })
}

/// 一次方言调用。**闸在 diag::query 第一道**,这里只路由;
/// `net.*` 是登记未实施面 —— 拒手话术单源 [`spec::UNIMPLEMENTED_REFUSAL`],
/// 与 unknown 方法的拒语分家(前者说"为什么不在这",后者说"没这颗钮")。
pub fn reply(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    match method {
        "ip.query" => diag::query(eng, args),
        "ip.plan" => Ok(plan()),
        "ip.sensitivity" => Ok(sensitivity()),
        m if m.starts_with("net.") => Err(format!("{m}：{}", spec::UNIMPLEMENTED_REFUSAL)),
        other => Err(format!("unknown publicip dialect method: {other}")),
    }
}

/// publicip:零进程、零落盘、**出网需闸**的多源出口诊断。
#[derive(Default)]
pub struct PublicIp;

#[async_trait]
impl Module for PublicIp {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` 就是自建轨的接管裁决本身(形制同 sysinfo/portkill:本家没有落位目录/
    /// 版本表/托管进程可声明,带回 Spec = 向引擎谎报接管)。
    fn spec(&self) -> Option<&'static bg_artifact::spec::Spec> {
        None
    }

    /// 无版本面可查 ⇒ 不覆写 `update_check`(trait 默认 `Ok(None)`,hanxi `module.go`
    /// 全文同样无 CheckUpdate);OnInit/OnDestroy 皆空(module.go:65-71),无钩子可挂。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        reply(&engine(), method, &args).map_err(Into::into)
    }
}

crate::register_module!(spec::ENTRY, PublicIp);
