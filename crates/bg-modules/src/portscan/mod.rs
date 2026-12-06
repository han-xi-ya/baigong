//! portscan(网络测试)—— 自建轨道第七家(D53 六项之一、D57a ⑦)的**契约装配**。
//! 判据住 `spec.rs`/`facts.rs`,四态归类与协议特征解读住 `scan.rs`,目标与范围红线住
//! `redline.rs`,端口表达式与预设住 `ports.rs`,代理体检的判定件住 `proxy.rs`,真实字节对话
//! 住 `net.rs`(只用 `std::net`,D66),JSON 投影住 `view.rs`;本文件只做注入位与动词路由,
//! 不写第二份判据(档案 #2;形状逐件照 `lan/mod.rs`)。xtask dialect 闸只数本文件行数(≤300)。
//!
//! 依赖边(D60/D66):`bg-modules ↛ bg-win32` 那条被禁止的边**本家不需要**——TCP 对话是
//! `std::net` 既有能力,零 unsafe、零新依赖;取数仍留 [`scan::PortProbe`] 接缝,[`net::StdProbe`]
//! 是内建默认件,判据经 [`set_probe`] 吃假探针(永不真扫网络)。闸在方言内即可判:
//! `bg_kernel::capswitch::check(Capability::PortScan)` 走允许边,拒因 `Decision` 原文直达屏。
//! 五条硬口径的逐条落点见 `scan.rs` 头注与 `tests/portscan_spec.rs` 头注。

pub mod facts;
pub mod net;
pub mod ports;
pub mod proxy;
pub mod redline;
pub mod scan;
pub mod spec;
pub mod view;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use bg_artifact::Cancel;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};
use scan::{Opts, PortProbe};

pub use view::{plan, report, sensitivity};

/// 注入位(OnceLock:运行时输入,重复注入回 false —— 同 lan/portkill)。
static PROBE: OnceLock<Arc<dyn PortProbe>> = OnceLock::new();
static STATE_ROOT: OnceLock<PathBuf> = OnceLock::new();
static LOCAL_NETS: OnceLock<Vec<redline::Net>> = OnceLock::new();

pub fn set_probe(p: Arc<dyn PortProbe>) -> bool {
    PROBE.set(p).is_ok()
}
pub fn set_gate_state_root(root: PathBuf) -> bool {
    STATE_ROOT.set(root).is_ok()
}
/// 装配根注入本机网段清单(红线放行"本机所在网段";未注入只认固定块,同 lan)。
pub fn set_local_nets(nets: Vec<redline::Net>) -> bool {
    LOCAL_NETS.set(nets).is_ok()
}
/// 是否用了**替换**探针(内建 `std::net` 件始终在场 ⇒ 本家没有"探针缺件"这一档)。
pub fn has_probe() -> bool {
    PROBE.get().is_some()
}
/// 闸目录是否已注入(未注入 = 闸无法回答 = fail-closed 拒)。
pub fn has_gate() -> bool {
    STATE_ROOT.get().is_some()
}

/// 显式持有接缝/闸目录/在途任务位,判据同测"已注/未注""关闸/开闸"每条路
/// (全局态会让测试互踩;`lan::Engine` 同式)。
pub struct Engine {
    pub probe: Option<Arc<dyn PortProbe>>,
    pub state_root: Option<PathBuf>,
    pub local_nets: Vec<redline::Net>,
    /// 在途任务:`Some((任务号, 取消位))`。新一轮**顶替**上一轮(hanxi `service.go:129-136`
    /// 的原语义:后发任务取消被顶掉的旧任务),收尾按任务号比对才摘除(`service.go:47-53`:
    /// 无条件清会把新任务的登记误删)。
    pub active: Mutex<Option<(u64, Cancel)>>,
    pub next_task: AtomicU64,
}

impl Engine {
    /// 默认态:用内建 `std::net` 探测件;闸目录/本机网段未注入(闸 fail-closed 拒)。
    pub fn detached() -> Self {
        Self {
            probe: None,
            state_root: None,
            local_nets: Vec::new(),
            active: Mutex::new(None),
            next_task: AtomicU64::new(1),
        }
    }
    /// 判据构造器:假探针 + 闸目录 + 本机网段配齐。
    pub fn wired(
        probe: Arc<dyn PortProbe>,
        state_root: PathBuf,
        local_nets: Vec<redline::Net>,
    ) -> Self {
        Self {
            probe: Some(probe),
            state_root: Some(state_root),
            local_nets,
            active: Mutex::new(None),
            next_task: AtomicU64::new(1),
        }
    }
    fn probe(&self) -> Arc<dyn PortProbe> {
        self.probe
            .clone()
            .unwrap_or_else(|| Arc::new(net::StdProbe) as Arc<dyn PortProbe>)
    }
}

fn engine() -> Engine {
    Engine {
        probe: PROBE.get().cloned(),
        state_root: STATE_ROOT.get().cloned(),
        local_nets: LOCAL_NETS.get().cloned().unwrap_or_default(),
        active: Mutex::new(None),
        next_task: AtomicU64::new(1),
    }
}

/// 双闸判定:`check(state_root, Capability::PortScan)`;state_root 未注入 = 闸无法回答
/// = fail-closed 拒并说缺件(照 `portkill`/`lan` 的同一形制)。
fn gate_decision(eng: &Engine) -> Result<bg_kernel::capswitch::Decision, Value> {
    use bg_kernel::capswitch::{check, Capability};
    let Some(root) = eng.state_root.as_deref() else {
        return Err(json!({
            "ok": false,
            "status": "refused",
            "stage": "gate_unwired",
            "gateUnwired": "能力开关闸的 state_root 未注入,端口扫描一律拒(不是「没授权」,是「闸无法回答」)",
            "missing": spec::decl_wiring_missing(),
            "noPacketsSent": true,
        }));
    };
    Ok(check(root, Capability::PortScan))
}

/// 关闸拒因:`Decision` 的 Display **一字不折叠**上屏(硬口径 1)。
fn gate_refusal(decision: &bg_kernel::capswitch::Decision) -> Value {
    json!({
        "ok": false,
        "status": "refused",
        "stage": "gate",
        "decision": decision.to_string(),
        "says": format!("端口扫描未获放行:{decision}"),
        "noPacketsSent": true,
    })
}

/// 一次方言调用。
pub fn reply(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    if let Some(obj) = args.as_object() {
        if let Some(k) = spec::FORBIDDEN_ARGS.iter().find(|k| obj.contains_key(**k)) {
            return Err(format!("参数 {k} 被拒绝:{}", spec::RANGE_REDLINE_REFUSAL));
        }
    }
    match method {
        "portscan.plan" => Ok(view::plan()),
        "portscan.sensitivity" => Ok(view::sensitivity()),
        "portscan.presets" => Ok(view::presets_view()),
        "portscan.cancel" => Ok(cancel_run(eng)),
        "portscan.scan" => scan_run(eng, args),
        "portscan.proxy_check" => proxy_run(eng, args),
        other => Err(format!("unknown portscan dialect method: {other}")),
    }
}

/// 作废在途扫描:置本次 `Cancel` 位(机主即时权利,**不过闸**——撤权时也该能停手)。
fn cancel_run(eng: &Engine) -> Value {
    let held = eng.active.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match held {
        Some((_, c)) if !c.is_cancelled() => {
            c.cancel();
            json!({ "ok": true, "stage": "cancel", "says": "已请求停止:当前扫描将收手,回执标『不完整』" })
        }
        Some(_) => json!({ "ok": true, "stage": "cancel", "says": "该扫描已处于取消态" }),
        None => json!({ "ok": true, "stage": "idle", "says": "当前没有在途扫描(取消是幂等的)" }),
    }
}

/// `portscan.scan` 全序:①参数 → ②能力闸 → ③范围红线 → ④顶替登记 → ⑤有界并发跑 → ⑥回执。
/// **任一拒手都不建任何连接**(`noPacketsSent`)。
fn scan_run(eng: &Engine, args: &Value) -> Result<Value, String> {
    // ① 参数。旧仓的 proxyUrl 中继未实施 ⇒ 当场拒,不静默降级成直连扫(那是把两种结论混一桶)。
    if args.get("proxyUrl").is_some() || args.get("proxy").is_some() {
        return Ok(json!({
            "ok": false, "status": "refused", "stage": "unimplemented",
            "says": spec::UNIMPLEMENTED_REFUSAL, "noPacketsSent": true,
        }));
    }
    let target = spec::parse_target_arg(args.get("target"))?;
    let ports = spec::parse_ports_arg(args.get("ports").or_else(|| args.get("portRange")))?;
    let opts = Opts {
        timeout: std::time::Duration::from_millis(spec::parse_timeout_arg(args.get("timeoutMs"))),
        rate_limit: std::time::Duration::from_millis(spec::parse_rate_limit_arg(
            args.get("rateLimitMs"),
        )),
        deep: spec::parse_bool_arg(args.get("deepDetect")),
        concurrency: spec::parse_concurrency_arg(args.get("concurrency")),
    };
    // ② 能力闸(默认关)。
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(v) => return Ok(v),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision));
    }
    // ③ 范围红线(比并发更重要)。
    if let Err(reason) = redline::check_redline(target, &eng.local_nets) {
        return Ok(json!({
            "ok": false, "status": "refused", "stage": "redline",
            "says": reason, "noPacketsSent": true,
        }));
    }
    // ④ 顶替登记。
    let id = eng.next_task.fetch_add(1, Ordering::Relaxed);
    let cancel = Cancel::new();
    let replaced = {
        let mut slot = eng.active.lock().unwrap_or_else(|e| e.into_inner());
        let replaced = match slot.clone() {
            Some((_, old)) if !old.is_cancelled() => {
                old.cancel();
                true
            }
            _ => false,
        };
        *slot = Some((id, cancel.clone()));
        replaced
    };
    // ⑤ 跑(阻塞式;装配根生产路径用 spawn_blocking 裹)。
    let rep = scan::run(eng.probe(), target, ports, &opts, &cancel);
    // ⑥ 按任务号比对才摘除(hanxi service.go:47-53 同纪律)。
    {
        let mut slot = eng.active.lock().unwrap_or_else(|e| e.into_inner());
        if slot.as_ref().map(|(cur, _)| *cur == id).unwrap_or(false) {
            *slot = None;
        }
    }
    let mut v = report(&target.to_string(), &rep);
    v["replacedPrevious"] = json!(replaced);
    Ok(v)
}

/// `portscan.proxy_check` 全序:①参数校验 → ②能力闸 → ③范围红线(代理地址同受约束)→ ④单条体检。
/// 体检**不登记任务位**:旧仓也刻意不做批量任务制(hanxi `proxyprobe.go:89` 原注:
/// 单条判定才是这个工具的用途,配一套任务生命周期只会长出没人走的路径)。
fn proxy_run(eng: &Engine, args: &Value) -> Result<Value, String> {
    let parsed = proxy::parse_dial(args)?;
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(v) => return Ok(v),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision));
    }
    let ip = redline::parse_target(&parsed.host).map_err(|e| format!("代理地址不可用:{e}"))?;
    if let Err(reason) = redline::check_redline(ip, &eng.local_nets) {
        return Ok(json!({
            "ok": false, "status": "refused", "stage": "redline",
            "says": reason, "noPacketsSent": true,
        }));
    }
    let dial = scan::ProxyDial {
        kind: parsed.kind,
        canonical: parsed.canonical(),
        host: ip.to_string(),
        port: parsed.port,
        user: parsed.user.clone(),
        pass: parsed.pass.clone(),
    };
    let outcome = eng.probe().proxy_check(
        &dial,
        std::time::Duration::from_millis(parsed.timeout_ms),
        &Cancel::new(),
    );
    let mut v = view::proxy_view(&outcome, proxy::EGRESS_DNS_NOTE);
    v["credentials"] = json!(parsed.has_credentials());
    Ok(v)
}

/// portscan 自建轨道:有界并发、可取消、四态分档的端口扫描 + 代理出口核验。
#[derive(Default)]
pub struct PortScan;

#[async_trait]
impl Module for PortScan {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` = 自建轨的接管裁决本身(形状单源 `sysinfo/mod.rs`:无落位目录/版本表/托管进程)。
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

crate::register_module!(spec::ENTRY, PortScan);
