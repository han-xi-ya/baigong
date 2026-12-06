//! wsl(发行版列表 + 启停,D57a ⑪ 首片)—— 自建轨道的**契约装配**:判据住
//! `spec.rs`/`facts.rs`,本文件只做 rpc 投影,不写第二份判据(档案 #2;形状逐件照
//! `wifi/mod.rs` + `portkill/mod.rs` 执行档双闸)。dialect 闸只数本文件(≤300)。
//!
//! # 依赖边(D60,机器可验)
//! `bg-modules ↛ bg-win32`:取数件 `bg_win32::wsl::{list_distros, start_distro, stop_distro}`
//! 住装配根,经 [`WslSource`](只读,形制照 `wifi::WifiProbe`)与 [`WslActions`](执行,照
//! `portkill::kill::KillExec`)注入。未接两路各回**缺件清单**(Err / `stage:"unwired"`),
//! 绝不产假结果——"没接线"不演成 `vacant`/`unreadable`(§0 禁句方言变体;`unwired` 不在
//! verdict 域,判据 `unwired_is_never_a_verdict`)。
//!
//! # 四条红线的本文件落点(判据名逐条在 `spec.rs` 头注)
//! 1. **只认自己的账本**:方法面恒四颗,表外机械拒;命令表五式钉在 `bg_win32::wsl::WSL_COMMANDS`;
//! 2. **子能力独立批准**:`wsl.start`/`wsl.stop` **各现调** [`gate_decision`] 一次,各用自己那枚键
//!    (`Capability::WslStart` / `Capability::WslStop`;2026-12-07 bg-kernel 已拆,伞键 `Wsl`
//!    降为墓碑 = 盘名保留防存量档连坐、**零消费点**),无共享无缓存,方言层**不私造键表**;
//! 3. **不可取消段不伪报**:`issued/confirmed` 两位分立**原样透传**,says 单源引擎,方言不重写;
//! 4. **四态不互折**:`verdict` 键单源 `bg_win32::wsl::ListOutcome::verdict`。

pub mod facts;
pub mod spec;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use bg_kernel::capswitch::{check, Capability, Decision};
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// 只读取数缝(装配根实现):`Err(原因)` = `WslError` 原文搬运,**不许**折成任何
/// Ok 档(红线 4 的接缝侧);`list` = 三路取数归一后的档位视图。
pub trait WslSource: Send + Sync {
    fn list(&self) -> Result<ListView, String>;
}

/// 执行缝(装配根实现;闸在方言层,接缝不判授权):`Err` = 执行故障原文;Ok 内
/// `name_rejected/not_in_list/roster_unreadable` = **拒发起**三档(issued=false)。
/// 先例:启=echo 探针(distro.go:384/:436)、停=`--terminate` 无损幂等(:467)。
pub trait WslActions: Send + Sync {
    fn start(&self, name: &str) -> Result<ReceiptView, String>;
    fn stop(&self, name: &str) -> Result<ReceiptView, String>;
}

/// 发行版行视图(键序 = `facts::ROW_FIELDS`;话术单源引擎)。
#[derive(Debug, Clone)]
pub struct DistroView {
    pub name: String,
    /// 状态列**原文**(本地化,呈现用;运行态判据是名单)。
    pub state_text: String,
    pub version: String,
    pub running: bool,
    pub is_default: bool,
}

/// 列表档位视图(`running_from_list` = 启发降级自曝位;verdict 域 = `facts::VERDICT_KEYS`)。
#[derive(Debug, Clone)]
pub struct ListView {
    pub verdict: &'static str,
    pub rows: Vec<DistroView>,
    pub running_from_list: bool,
    pub says: String,
}

/// 启停回执视图(字段序 = `facts::RECEIPT_FIELDS`;两位分立 = 红线 3;stage 域 = `facts::STAGE_KEYS`)。
#[derive(Debug, Clone)]
pub struct ReceiptView {
    pub stage: &'static str,
    pub issued: bool,
    pub confirmed: bool,
    pub detail: String,
    pub says: String,
}

/// 注入位(OnceLock:运行时注入,重复注入不静默换引擎;sysinfo/portkill 同形制)。
static SOURCE: OnceLock<Arc<dyn WslSource>> = OnceLock::new();
static ACTIONS: OnceLock<Arc<dyn WslActions>> = OnceLock::new();
static STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// 装配根三枚注入(`true` = 本次生效;portkill 的 set_killer/set_gate_state_root 同式)。
pub fn set_source(src: Arc<dyn WslSource>) -> bool {
    SOURCE.set(src).is_ok()
}
pub fn set_actions(src: Arc<dyn WslActions>) -> bool {
    ACTIONS.set(src).is_ok()
}
/// 能力开关 state 目录(capswitch 授权档所在)。
pub fn set_gate_state_root(root: PathBuf) -> bool {
    STATE_ROOT.set(root).is_ok()
}
/// 列表取数件已接线?(UI 决定给不给内容);执行件同理(UI 判灰钮)。
pub fn has_source() -> bool {
    SOURCE.get().is_some()
}

pub fn has_actions() -> bool {
    ACTIONS.get().is_some()
}

/// 显式持有接缝与闸目录,判据同测"已接/未接"两路(portkill::Engine 同式)。
pub struct Engine {
    pub source: Option<Arc<dyn WslSource>>,
    pub actions: Option<Arc<dyn WslActions>>,
    pub state_root: Option<PathBuf>,
}

impl Engine {
    pub fn detached() -> Self {
        Self {
            source: None,
            actions: None,
            state_root: None,
        }
    }
    pub fn with(source: Arc<dyn WslSource>, actions: Arc<dyn WslActions>) -> Self {
        Self {
            source: Some(source),
            actions: Some(actions),
            state_root: None,
        }
    }
}

/// 从静态注入位现取一台引擎(生产路径;判据不走这里,直接构造 Engine)。
fn engine() -> Engine {
    Engine {
        source: SOURCE.get().cloned(),
        actions: ACTIONS.get().cloned(),
        state_root: STATE_ROOT.get().cloned(),
    }
}

/// 双闸第一行(portkill `gate_decision` 同形):state_root 缺 = fail-closed 拒并说缺件;
/// 在位则**每次现读盘**(无缓存,撤权即时生效)。
fn gate_decision(eng: &Engine, cap: Capability) -> Result<Decision, Value> {
    let Some(root) = eng.state_root.as_deref() else {
        return Err(json!({
            "ok": false, "stage": "unwired",
            "unwired": "能力开关闸的 state_root 未注入,WSL 启停一律拒",
            "missing": facts::WIRING_ITEMS,
        }));
    };
    // 2026-12-07 键表拆分落地(bg-kernel):启动吃 `WslStart`、停止吃 `WslStop`,
    // 两动词各批各闸(DATA_MIGRATION.md:104「子能力独立批准」);`Capability::Wsl`
    // 降为墓碑(盘名保留防存量档连坐,零消费点)。
    Ok(check(root, cap))
}

/// 闸不过:Decision Display **一字不动**进 decision 与话术(红线 2,不折叠成"失败")。
fn gate_refusal(decision: &Decision, verb: &str) -> Value {
    json!({
        "ok": false, "issued": false, "confirmed": false,
        "stage": "gate",
        "decision": decision.to_string(),
        "says": format!("WSL {verb}未获放行:{decision}"),
    })
}

/// 执行件缺位拒语(与 gate 档分家:"没接线"≠"没放行";stage 词表同 portkill)。
fn actions_unwired() -> Value {
    json!({
        "ok": false, "issued": false, "confirmed": false,
        "stage": "unwired",
        "unwired": "启停执行件未接线(取数件在 bg_win32::wsl,装配根代接)",
        "missing": facts::WIRING_ITEMS,
    })
}

/// 列表视图 → 下发 JSON(键表 = `facts::ROW_FIELDS`;自曝位独立键,不折进 says)。
/// 一行的两颗动作钮(D69 的方言侧,2026-12-07):屏上结果表的每一行由此长出
/// 「启动」/「停止」两颗钮 —— 之前这两颗钮在屏上**根本没有出口**(方言层声明了
/// `wsl.start`/`wsl.stop`,结果表页却没有行内动作机制,账记 DECISIONS D69)。
///
/// 三条口径:
/// · 方法名与参数键**都取本家常量**(`spec::ACTION_VERBS` 的两颗 + `spec::ARG_NAME_KEY`),
///   不在这里再打一遍字面量 —— 键名漂了方言层的 `parse_distro_arg` 就收到"缺参数",
///   那正是 D69 要修的形状;
/// · 两行钮**都长**,不按 `running` 摘掉一颗:运行中的发行版点"启动"会拿到
///   `already_running` 回执(issued=false,不谎报发起),这比"屏上少一颗钮、机主以为
///   这功能没做"诚实;
/// · `argValue` 用**行原文的发行版名**,不重新拼、不 trim(执行侧还有一道字符闸)。
fn row_actions(r: &DistroView) -> Value {
    json!([
        {
            "label": "启动",
            "method": spec::ACTION_VERBS[0],
            "argKey": spec::ARG_NAME_KEY,
            "argValue": r.name,
        },
        {
            "label": "停止",
            "method": spec::ACTION_VERBS[1],
            "argKey": spec::ARG_NAME_KEY,
            "argValue": r.name,
        },
    ])
}

pub fn report_list(v: &ListView) -> Value {
    let rows: Vec<Value> = v
        .rows
        .iter()
        .map(|r| {
            json!({
                "name": r.name,
                "stateText": r.state_text,
                "version": r.version,
                "running": r.running,
                "default": r.is_default,
                "actions": row_actions(r),
            })
        })
        .collect();
    json!({
        "verdict": v.verdict,
        "runningFromList": v.running_from_list,
        "says": v.says,
        "rows": rows,
    })
}

/// 回执 → JSON(`ok` 只认 issued&&confirmed——already_* ok=false,portkill already_gone 同纪律)。
pub fn report_receipt(name: &str, v: &ReceiptView) -> Value {
    json!({
        "ok": v.issued && v.confirmed,
        "name": name,
        "stage": v.stage,
        "issued": v.issued,
        "confirmed": v.confirmed,
        "detail": v.detail,
        "says": v.says,
    })
}

/// 计划屏(词表 + 闸口径 + 接线态 + 红线声明;全是既有事实的投影)。
pub fn plan() -> Value {
    json!({
        "verbs": [
            {"method": "wsl.list", "tier": "只读", "note": "三路取数归一(-l -v / -l -q / -l -q --running),零授权零写"},
            {"method": "wsl.start", "tier": "执行(改本机)", "note": "echo 探针拉起;每动词现调 capswitch 闸,无缓存"},
            {"method": "wsl.stop", "tier": "执行(改本机)", "note": "--terminate 数据无损幂等;与 start 各自独立过闸"},
            {"method": "wsl.plan", "tier": "只读", "note": "本计划屏"},
        ],
        "verdicts": facts::VERDICT_KEYS,
        "stages": facts::STAGE_KEYS,
        "commands": facts::WSL_COMMANDS,
        "discipline": facts::TRUTH_DISCIPLINE,
        "ledger": facts::OWN_LEDGER,
        "gate": spec::DECL.gate,
        "irreversible": spec::DECL.irreversible,
        "wired": {
            "source": has_source(),
            "actions": has_actions(),
            "gate_root": STATE_ROOT.get().is_some(),
        },
        "out_of_slice": "导出/导入/注销/删除/设默认/移虚拟硬盘/整机 shutdown:本片没有这些入口",
    })
}

/// 一次方言调用。列表未接 = Err 缺件清单;启停未接 = `stage:"unwired"` 结构化回执。
pub fn reply(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    match method {
        "wsl.list" => match &eng.source {
            None => Err(format!(
                "wsl 列表取数件未接线:缺件清单 {}",
                facts::WIRING_ITEMS.join(" ｜ ")
            )),
            // 子进程故障原文透传 Err,不折成任何 Ok 档(红线 4)。
            Some(s) => s.list().map(|v| report_list(&v)),
        },
        "wsl.start" => gate_and_act(eng, args, "启动", true),
        "wsl.stop" => gate_and_act(eng, args, "停止", false),
        "wsl.plan" => Ok(plan()),
        other => Err(format!("unknown wsl dialect method: {other}")),
    }
}

/// 执行面统一路:参数闸 → **本动词独立的闸调用**(R 条目落地后只换变体名,结构不动)
/// → 执行件在位性 → 接缝现跑。
fn gate_and_act(eng: &Engine, args: &Value, verb: &str, start: bool) -> Result<Value, String> {
    let raw = args.get(spec::ARG_NAME_KEY);
    let name = match spec::parse_distro_arg(raw) {
        Ok(n) => n,
        Err(e) => return Err(format!("WSL {verb} 参数被拒:{e}")),
    };
    // 2) 能力闸:每动词各自现调一次、各用自己的键,结果不跨动词复用(红线 2)。
    let decision = match gate_decision(
        eng,
        if start {
            Capability::WslStart
        } else {
            Capability::WslStop
        },
    ) {
        Ok(d) => d,
        Err(unwired) => return Ok(unwired),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision, verb));
    }
    // 3) 执行件在位性(与闸分家:"没放行"与"没接线"是两句话)。
    let Some(actions) = &eng.actions else {
        return Ok(actions_unwired());
    };
    // 4) 现跑:两位分立原样透传。
    let out = if start {
        actions.start(&name)
    } else {
        actions.stop(&name)
    };
    out.map(|v| report_receipt(&name, &v))
}

/// wsl 首片:列表只读现跑;启停过 ⓪ 档闸;无后台零常驻。
#[derive(Default)]
pub struct Wsl;

#[async_trait]
impl Module for Wsl {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` = 自建轨裁决:无落位目录/版本表/托管进程可声明(单源 sysinfo/mod.rs)。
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

crate::register_module!(spec::ENTRY, Wsl);
