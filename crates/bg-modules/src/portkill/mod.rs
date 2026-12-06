//! portkill(查询档)—— 自建轨道第二家的**契约装配**,判据住 `spec.rs`/`facts.rs`,
//! 本文件只做 rpc 投影,不写第二份判据(档案 #2;形状逐件照 sysinfo/mod.rs)。
//!
//! **预算口径**:xtask dialect 闸只数本文件行数(`xtask/src/gate.rs:39` DIALECT_CAP=300,
//! 读 `<模块目录>/mod.rs`;`spec.rs`/`facts.rs` 不计)。
//!
//! # 与 sysinfo 轨形的一处同、一处紧
//! - **同**:bg-modules 不许 unsafe/gate 实测,取数件在 `bg_win32::nettab` —— 装配根
//!   实现 [`PortProbe`] 注入;未注入时 `port.query` 回**缺件清单**,绝不给一张空占用表
//!   (空表 = 把"没接线"演成"没人占用",正中任务书红线,sysinfo 接线点 1 同纪律);
//! - **紧**:本家话术多一道**执行面零声明**总闸 —— [`spec::FORBIDDEN_DECLARATIONS`]
//!   的扫描不只扫动词表,rpc 返回 JSON 的**每一串值**都在射程内(判据
//!   `tests/portkill_spec.rs::no_execute_phrase_anywhere`)。第④档进来时要带着
//!   批准原文改这个文件,不是绕过去。
//!
//! # 接线状态(2026-12-07,逐条原文见交付汇报)
//! 1. 注册面**已落地**(主会话代改):`pub mod portkill;`、registry 16→17 + description
//!    抽样、host_view SYSINFO/PORTKILL 假目录 + `full()`、dispatch_offline 17、
//!    `terminate_action.rs` 的 `all_compiled()` 按 `spec()` 在场过滤(T1 一条修两家,11 绿);
//! 2. **依赖边不存在,也不再会有**:主会话把 `bg-modules → bg-win32` 从 gate 边表删掉
//!    (裁决:方言层只交判据与形状,取数件住装配根经 [`PortProbe`] 接缝注入)——本文件的
//!    [`set_probe`] 就是唯一接线面,未注入时查询回**缺件清单**;
//! 3. 装配根适配器 + 日志面只喂 `safe_log_line` + 图标字形缺口裁决:原文在
//!    `facts::WIRING_ITEMS`。

pub mod facts;
pub mod kill;
pub mod spec;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock, OnceLock};

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// 结果档位键(单源 `bg_win32::nettab::Outcome` 的投影;`unwired` 不是结果档,
/// 是接线态,永远不与 `vacant` 互换 —— 判据 `unwired_is_never_vacant`)。
pub const VERDICT_UNWIRED: &str = "unwired";

/// 取数缝(装配根实现;`Err(原因)` = 查不到档,由引擎的 `NettabError::Unreadable`
/// 原文搬运,**不许**被适配层折成 `Ok(空 occupants)`)。
pub trait PortProbe: Send + Sync {
    /// 一次端口快照:三态结果投影成 [`ReportView`],档位词与 `bg-win32` 单源一致。
    fn query(&self, port: u16) -> Result<ReportView, String>;
}

/// 属主行视图(键序即 `facts::QUERY_FIELDS` 消费序;`tier_says` 由适配器从
/// `OwnerTier::says()` 原样带出,方言不重写话术)。
#[derive(Debug, Clone)]
pub struct OwnerView {
    pub pid: u32,
    pub tier: &'static str,
    pub name: Option<String>,
    /// **只上屏不入日志**(facts::LOG_PROJECTION;日志面的投影件是引擎的 safe_log_line)。
    pub image_path: Option<String>,
    pub started_at_ms: Option<u64>,
    pub tier_says: &'static str,
}

/// 单条占用行视图。
#[derive(Debug, Clone)]
pub struct OccupantView {
    pub proto: &'static str,
    pub family: &'static str,
    pub local_ip: String,
    pub state: &'static str,
    pub remote_ip: Option<String>,
    pub remote_port: Option<u16>,
    pub owner: OwnerView,
}

/// 一次查询的结果视图(verdict/partial 明细/says 全由引擎单源透传)。
#[derive(Debug, Clone)]
pub struct ReportView {
    pub verdict: &'static str,
    pub occupants: Vec<OccupantView>,
    /// 部分路失败明细(路名 + 原始错误;`verdict == "partial"` 时非空)。
    pub failed_routes: Vec<(&'static str, String)>,
    pub says: String,
}

/// 注入位(与 sysinfo `SOURCE` 同形制:OnceLock,重复注入不静默换引擎)。
static PROBE: OnceLock<Arc<dyn PortProbe>> = OnceLock::new();

/// 装配根注入查询引擎(`true` = 本次生效)。
pub fn set_probe(src: Arc<dyn PortProbe>) -> bool {
    PROBE.set(src).is_ok()
}

/// 引擎是否已接线(UI 据此把"查询"钮判灰,而不是点了才吃错误)。
pub fn has_probe() -> bool {
    PROBE.get().is_some()
}

/// 显式持有接缝/令牌库,判据同时测"已接/未接"两条路(全局状态会让测试互踩;sysinfo::Engine 同式)。
/// 执行档三枚新位(④):`killer` 杀伤接缝、`state_root` 能力开关目录、`book` 一次性令牌库。
pub struct Engine {
    pub probe: Option<Arc<dyn PortProbe>>,
    pub killer: Option<Arc<dyn kill::KillExec>>,
    pub state_root: Option<PathBuf>,
    pub book: Arc<kill::Book>,
}

impl Engine {
    /// 未接线态(今天的真状态:装配根还没注入任何接缝)。
    pub fn detached() -> Self {
        Self {
            probe: None,
            killer: None,
            state_root: None,
            book: Arc::new(kill::Book::production()),
        }
    }
    pub fn with(probe: Arc<dyn PortProbe>) -> Self {
        Self {
            probe: Some(probe),
            killer: None,
            state_root: None,
            book: Arc::new(kill::Book::production()),
        }
    }
    /// 判据构造器:查询接缝 + 杀伤接缝 + 闸目录 + 自带时钟的令牌库一次配齐。
    pub fn with_kill(
        probe: Arc<dyn PortProbe>,
        killer: Arc<dyn kill::KillExec>,
        state_root: PathBuf,
        book: kill::Book,
    ) -> Self {
        Self {
            probe: Some(probe),
            killer: Some(killer),
            state_root: Some(state_root),
            book: Arc::new(book),
        }
    }
}

/// 生产接缝的静态注入位(装配根 bootstrap 各注一次;OnceLock 语义同 PROBE/SOURCE 轨形:
/// 重复注入返回 false,悄悄换引擎是禁止的)。
static KILLER: OnceLock<Arc<dyn kill::KillExec>> = OnceLock::new();
static STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();
/// 生产令牌库(单本;进程重启全体作废,不落盘 —— kill.rs 头注)。
static BOOK: LazyLock<Arc<kill::Book>> = LazyLock::new(|| Arc::new(kill::Book::production()));

/// 装配根注入杀伤接缝(`true` = 本次生效)。
pub fn set_killer(k: Arc<dyn kill::KillExec>) -> bool {
    KILLER.set(k).is_ok()
}
/// 装配根注入能力开关的 state 目录(`bg_kernel::capswitch` 的两份授权档所在)。
pub fn set_gate_state_root(root: PathBuf) -> bool {
    STATE_ROOT.set(root).is_ok()
}
/// 杀伤接缝是否已接线(UI 据此把"结束占用"那颗钮判灰,而不是点了才吃错误)。
pub fn has_killer() -> bool {
    KILLER.get().is_some()
}

fn engine() -> Engine {
    Engine {
        probe: PROBE.get().cloned(),
        killer: KILLER.get().cloned(),
        state_root: STATE_ROOT.get().cloned(),
        book: BOOK.clone(),
    }
}

/// 结果视图 → 下发 JSON(键表在 `facts::QUERY_FIELDS`;isProtected/needElevate 这类
/// 执行档键**不在本表**,投影到不了屏)。
pub fn report(port: u16, v: &ReportView) -> Value {
    let occupants: Vec<Value> = v
        .occupants
        .iter()
        .map(|o| {
            json!({
                "port": port,
                "protocol": o.proto,
                "family": o.family,
                "localIp": o.local_ip,
                "state": o.state,
                "remoteIp": o.remote_ip,
                "remotePort": o.remote_port,
                "pid": o.owner.pid,
                "processName": o.owner.name,
                "imagePath": o.owner.image_path,
                "startedAtMs": o.owner.started_at_ms,
                "ownerTier": o.owner.tier,
                "ownerSays": o.owner.tier_says,
            })
        })
        .collect();
    json!({
        "ok": true,
        "port": port,
        "verdict": v.verdict,
        "occupants": occupants,
        "failedRoutes": v
            .failed_routes
            .iter()
            .map(|(r, d)| json!({"route": r, "detail": d}))
            .collect::<Vec<_>>(),
        "says": v.says,
    })
}

/// 查询计划屏(字段表 + 档位表 + 接线态 + 隐私声明;全是既有事实的对外投影)。
pub fn plan() -> Value {
    json!({
        "fields": facts::QUERY_FIELDS,
        "verdicts": facts::VERDICT_KEYS,
        "ownerTiers": facts::OWNER_TIER_KEYS,
        "truth": facts::TRUTH_DISCIPLINE,
        "probe": facts::PROBE_DISCIPLINE,
        "udpState": facts::UDP_STATE_DASH,
        "reservedPids": facts::RESERVED_PIDS.iter().map(|(p, n)| json!({"pid": p, "name": n})).collect::<Vec<_>>(),
        "wired": has_probe(),
        "engine": facts::ENGINE_READY,
        // 执行档投影(④):动词/双闸态/令牌参数/豁免红线 —— UI 判灰与确认框数据源同一份。
        "killVerbs": spec::EXEC_VERBS,
        "killWired": has_killer(),
        "gateRootSet": STATE_ROOT.get().is_some(),
        "token": { "ttlSeconds": kill::TOKEN_TTL_MS / 1000, "max": kill::MAX_TOKENS, "auditWindowSeconds": kill::AUDIT_WINDOW_MS / 1000 },
        "modes": kill::MODES,
        "graceDefaultMs": kill::GRACE_MS_DEFAULT,
        "exemptionRefusal": kill::EXEMPTION_REFUSAL,
        "executeReserved": spec::decl().execute_reserved,
    })
}

/// 敏感面声明(对照 sysinfo `report.sensitivity` 的两档式,本家的轴是"路径/清单")。
pub fn sensitivity() -> Value {
    json!({
        "screen": facts::SCREEN_NEEDS_PATH,
        "log": facts::LOG_PROJECTION,
        "note": "查询只读：不发任何写请求、不结束任何进程；占用者可能是别的用户的进程，\n缺字段是权限档（ownerTier=denied），不是没人占用",
    })
}

/// 一次方言调用(未接线**不产假结果**:回缺件清单,`verdict=unwired` 与 vacant 字面分家)。
pub fn reply(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    match method {
        "port.query" => {
            let port = spec::parse_port_arg(args.get("port"))?;
            match &eng.probe {
                None => Ok(json!({
                    "ok": false,
                    "port": port,
                    "verdict": VERDICT_UNWIRED,
                    "unwired": "portkill 查询引擎未接线：取数件在 bg_win32::nettab（已实装，离线与真机只读判据在案），装配根适配器尚未 set_probe 注入",
                    "missing": facts::WIRING_ITEMS,
                    "plan": plan()["fields"].clone(),
                })),
                Some(p) => match p.query(port) {
                    Ok(v) => Ok(report(port, &v)),
                    // 查不到档:错误原文透传,不折成空表(两侧都不许演"没人占用")。
                    Err(detail) => Err(detail),
                },
            }
        }
        "port.plan" => Ok(plan()),
        "port.sensitivity" => Ok(sensitivity()),
        // 执行档命名空间(kill.*):序与红线全在 kill.rs,这里只路由;
        // 裸 "kill"/"terminate" 一类落不进任何臂 —— 只有二段式动词存在。
        m if m.starts_with("kill.") => kill::reply_kill(eng, m, args),
        other => Err(format!("unknown portkill dialect method: {other}")),
    }
}

/// portkill 查询档:零进程、零子进程、零落盘的只读端口快照。
#[derive(Default)]
pub struct PortKill;

#[async_trait]
impl Module for PortKill {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` 就是自建轨的接管裁决本身(形状单源 sysinfo/mod.rs;本家同样没有
    /// 落位目录/版本表/托管进程可声明 —— 第④档的强杀钮也不从这里进,它走装配根)。
    fn spec(&self) -> Option<&'static bg_artifact::spec::Spec> {
        None
    }

    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        reply(&engine(), method, &args).map_err(Into::into)
    }
}

crate::register_module!(spec::ENTRY, PortKill);
