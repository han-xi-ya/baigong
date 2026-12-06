//! lan(局域网扫描)—— 自建轨道的**契约装配**;判据住 `spec.rs`/`facts.rs`,并发/取消/进度编排
//! 住 `scan.rs`,目标解析与范围红线住 `subnet.rs`,本文件只做 rpc 投影,不写第二份判据
//! (档案 #2;形状逐件照 `portkill/mod.rs`)。xtask dialect 闸只数本文件行数(≤300;其它子文件不计)。
//!
//! 依赖边(D60,机器可验):`bg-modules ↛ bg-win32`,真探测件(ICMP/ARP)住装配根,经注入的
//! [`scan::LanProbe`] 接缝进来(形制照 `portkill::PortProbe`);未注入时 `lan.scan` 回**缺件清单**,
//! 绝不回一张空设备表(空表会把"没接线"演成"网段里一台都没有",正中任务书红线)。
//! 闸在方言内即可判:`bg_kernel::capswitch::check(Capability::Lan)` 走允许边,拒因 `Decision` 原文直达屏。
//!
//! 四条硬口径落点:① 有界并发 = `min(64, total)` 池,假探针高水位坐实在途 ≤ 上限;② 取消真生效
//! = `bg_artifact::Cancel` 挂 `Engine.active`,`lan.cancel` 置位,终态 `cancelled` 说"不完整";
//! ③ 进度同账 = `scanned/total/found` 全取一次 `ScanReport`;④ 双闸 + 范围红线 = 先过 `Capability::Lan`
//! (默认关、拒因原文上屏)再判 `subnet::check_redline`(公网拒,判据喂 `8.8.8.0/24`),`FORBIDDEN_ARGS` 挡绕过。

pub mod facts;
pub mod scan;
pub mod spec;
pub mod subnet;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use bg_artifact::Cancel;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};
use scan::{Budget, LanProbe, ScanReport};
use subnet::Range;

/// 注入位(OnceLock:重复注入 false,同 portkill/sysinfo)。
static PROBE: OnceLock<Arc<dyn LanProbe>> = OnceLock::new();
static STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();
static LOCAL_NETS: OnceLock<Vec<Range>> = OnceLock::new();

pub fn set_probe(p: Arc<dyn LanProbe>) -> bool {
    PROBE.set(p).is_ok()
}
pub fn set_gate_state_root(root: PathBuf) -> bool {
    STATE_ROOT.set(root).is_ok()
}
/// 装配根注入本机网段清单(红线放行"本机所在网段";未注入只认固定块)。
pub fn set_local_nets(nets: Vec<Range>) -> bool {
    LOCAL_NETS.set(nets).is_ok()
}
pub fn has_probe() -> bool {
    PROBE.get().is_some()
}

/// 显式持有接缝/闸目录/在途令牌,判据同测"已接/未接""关闸/开闸"两路(全局态会让测试互踩;portkill::Engine 同式)。
pub struct Engine {
    pub probe: Option<Arc<dyn LanProbe>>,
    pub state_root: Option<PathBuf>,
    pub local_nets: Vec<Range>,
    /// 单飞:同时只跑一轮(hanxi `scanning` 原子闸 + `ErrScanInProgress` 同判,不排队不顶替)。Some = 在途扫描及其取消位。
    pub active: Mutex<Option<Cancel>>,
}

impl Engine {
    pub fn detached() -> Self {
        Self {
            probe: None,
            state_root: None,
            local_nets: Vec::new(),
            active: Mutex::new(None),
        }
    }
    /// 判据构造器:接缝 + 闸目录 + 本机网段配齐。
    pub fn wired(probe: Arc<dyn LanProbe>, state_root: PathBuf, local_nets: Vec<Range>) -> Self {
        Self {
            probe: Some(probe),
            state_root: Some(state_root),
            local_nets,
            active: Mutex::new(None),
        }
    }
    fn clear_active(&self) {
        *self.active.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

fn engine() -> Engine {
    Engine {
        probe: PROBE.get().cloned(),
        state_root: STATE_ROOT.get().cloned(),
        local_nets: LOCAL_NETS.get().cloned().unwrap_or_default(),
        active: Mutex::new(None),
    }
}

/// 双闸判定:`check(state_root, Capability::Lan)`;state_root 未注入 = 闸无法回答 = fail-closed 拒并说缺件(照 portkill)。
fn gate_decision(eng: &Engine) -> Result<bg_kernel::capswitch::Decision, Value> {
    use bg_kernel::capswitch::{check, Capability};
    let Some(root) = eng.state_root.as_deref() else {
        return Err(json!({
            "ok": false,
            "stage": "unwired",
            "unwired": "能力开关闸的 state_root 未注入,局域网扫描一律拒",
            "missing": spec::decl_wiring_missing(),
        }));
    };
    Ok(check(root, Capability::Lan))
}

/// 关闸拒因:`Decision` 的 Display **一字不折叠**上屏(硬口径 4;照 `portkill::gate_refusal`)。
fn gate_refusal(decision: &bg_kernel::capswitch::Decision) -> Value {
    json!({
        "ok": false,
        "status": "refused",
        "stage": "gate",
        "decision": decision.to_string(),
        "says": format!("局域网扫描未获放行:{decision}"),
        "noPacketsSent": true,
    })
}

/// 结果视图 → 下发 JSON(进度三数 + 结果表全取自同一份 `ScanReport`,不另立真值)。
pub fn report(target: &str, r: &ScanReport) -> Value {
    let devices: Vec<Value> = r
        .devices
        .iter()
        .map(|d| {
            json!({
                "ip": d.ip.to_string(),
                "mac": d.mac,
                "rttMs": d.rtt_ms,
                "isSelf": d.is_self,
                // 保留位:当前引擎链路不产出(facts::FIELD_IS_GATEWAY / FIELD_HOSTNAME),如实投影
                "isGateway": false,
                "hostname": null,
                "remark": null,
            })
        })
        .collect();
    let percent = if r.total == 0 {
        0
    } else {
        (r.scanned as u64 * 100) / r.total as u64
    };
    let incomplete = !matches!(r.status, "complete");
    json!({
        "ok": true,
        "target": target,
        "status": r.status,
        "incomplete": incomplete,
        "progress": { "scanned": r.scanned, "total": r.total, "found": r.found },
        "percent": percent,
        "found": r.found,
        "devices": devices,
        "says": r.says(),
    })
}

/// 计划屏(字段表 + 三个数 + 档位 + 范围红线 + 接线态;全是 facts/spec 的对外投影)。
pub fn plan() -> Value {
    json!({
        "fields": facts::DEVICE_FIELDS,
        "status": facts::STATUS_KEYS,
        "progressKeys": facts::PROGRESS_KEYS,
        "verdictNote": facts::HONEST_EMPTY,
        "maxConcurrency": facts::MAX_CONCURRENCY,
        "probeTimeoutMs": facts::PROBE_TIMEOUT_MS,
        "maxTargets": facts::MAX_TARGETS,
        "scanBudgetMs": { "le512": facts::SCAN_BUDGET_LE_512_MS, "gt512": facts::SCAN_BUDGET_GT_512_MS, "step": facts::SCAN_BUDGET_STEP_TARGETS },
        "range": { "rfc1918": facts::RFC1918_NOTE, "self": facts::SELF_TARGET_NOTE, "origin": facts::RANGE_REDLINE_ORIGIN },
        "capKey": spec::CAP_SWITCH_KEY,
        "verbs": spec::ALL_VERBS,
        "wired": has_probe(),
        "engine": facts::ENGINE_READY,
        "iconGap": facts::ICON_TRACK_GAP,
    })
}

/// 敏感面声明(本家轴:主动出网 + 发现的设备 IP/MAC)。
pub fn sensitivity() -> Value {
    json!({
        "outbound": facts::OUTBOUND_DECLARATION,
        "log": facts::LOG_PROJECTION,
        "redline": spec::RANGE_REDLINE_REFUSAL,
    })
}

/// 一次方言调用(未接线**不产假结果**:回缺件清单)。
pub fn reply(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    // 绕过参数:任何动词带 FORBIDDEN_ARGS 一律当场拒(不进入后续任何一步)。
    if let Some(obj) = args.as_object() {
        if let Some(k) = spec::FORBIDDEN_ARGS.iter().find(|k| obj.contains_key(**k)) {
            return Err(format!("参数 {k} 被拒绝:{}", spec::RANGE_REDLINE_REFUSAL));
        }
    }
    match method {
        "lan.plan" => Ok(plan()),
        "lan.sensitivity" => Ok(sensitivity()),
        "lan.cancel" => Ok(cancel_run(eng)),
        "lan.scan" => scan_run(eng, args),
        // 裸 "lan"/"scan"、托管动词一类落不进任何臂 —— unknown-method 机械拒。
        other => Err(format!("unknown lan dialect method: {other}")),
    }
}

/// 作废在途扫描:置本次 `Cancel` 位(机主即时权利,**不过闸**——撤权时也该能停手)。
fn cancel_run(eng: &Engine) -> Value {
    let held = eng.active.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match held {
        Some(c) if !c.is_cancelled() => {
            c.cancel();
            json!({ "ok": true, "stage": "cancel", "says": "已请求停止:当前扫描将收手,回执标『不完整』" })
        }
        Some(_) => json!({ "ok": true, "stage": "cancel", "says": "该扫描已处于取消态" }),
        None => json!({ "ok": true, "stage": "idle", "says": "当前没有在途扫描(取消是幂等的)" }),
    }
}

/// `lan.scan` 全序(硬口径 4):①解析/语法/规模 → ②能力闸 → ③范围红线 → ④接线态 → ⑤单飞 → ⑥有界并发跑 → ⑦回执。**任一拒手都不发探测包**(`noPacketsSent`)。
fn scan_run(eng: &Engine, args: &Value) -> Result<Value, String> {
    // ① 目标:解析 + 规模(超 /20 / 4096 在 subnet 层拒,不截断)
    let target = spec::parse_target_arg(args.get("target"))?;
    // ② 能力闸(默认关):关闸连探测都不派发,拒因原文上屏
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(v) => return Ok(v),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision));
    }
    // ③ 范围红线(公网段一律拒,比并发更重要)
    let parsed = subnet::parse_target(&target).map_err(|e| format!("扫描目标不可用:{e}"))?;
    if let Err(reason) = subnet::check_redline(parsed, &eng.local_nets) {
        return Ok(json!({
            "ok": false,
            "status": "refused",
            "stage": "redline",
            "says": reason,
            "noPacketsSent": true,
        }));
    }
    // ④ 接线态:没有取数件就没有探测,回缺件清单(不给空表)
    let Some(probe) = &eng.probe else {
        return Ok(json!({
            "ok": false,
            "status": "unwired",
            "target": target,
            "unwired": "lan 扫描引擎未接线:取数件在装配根(ICMP/ARP),尚未 set_probe 注入",
            "missing": facts::WIRING_ITEMS,
            "plan": plan()["fields"].clone(),
            "noPacketsSent": true,
        }));
    };
    // ⑤ 单飞:同时只跑一轮(hanxi ErrScanInProgress 同判)
    let cancel = Cancel::new();
    {
        let mut slot = eng.active.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = slot.clone() {
            if !existing.is_cancelled() {
                return Ok(json!({
                    "ok": false,
                    "status": "refused",
                    "stage": "busy",
                    "says": "已有一轮扫描在途:请先停止当前扫描(hanxi ErrScanInProgress 同口径)",
                    "noPacketsSent": true,
                }));
            }
        }
        *slot = Some(cancel.clone());
    }
    // ⑥ 有界并发跑(整轮墙钟按 hanxi 动态档)
    let targets = subnet::hosts(parsed);
    let budget = Budget::from_target_count(targets.len());
    let rep = scan::run(Arc::clone(probe), targets, &cancel, budget);
    // ⑦ 清飞位 + 回执投影(进度/结果同一份账)
    eng.clear_active();
    Ok(report(&target, &rep))
}

/// lan 自建轨道:有界并发、可取消、有进度的局域网设备发现。
#[derive(Default)]
pub struct Lan;

#[async_trait]
impl Module for Lan {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` = 自建轨的接管裁决本身(形状单源 sysinfo/mod.rs;无落位目录/版本表/托管进程)。
    fn spec(&self) -> Option<&'static bg_artifact::spec::Spec> {
        None
    }

    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        // 阻塞式扫描在装配根应经 spawn_blocking 裹(见交付 R 条目);本方言层不引 tokio 运行时。
        reply(&engine(), method, &args).map_err(Into::into)
    }
}

crate::register_module!(spec::ENTRY, Lan);
