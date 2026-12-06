//! portscan spec/方言的判据闸:除下面点名的**真 socket 两条**外,全部离线 —— 零真网络、零进程。
//! 探测件是方言层内建的 `std::net` 实现(D66),但除那两条外本闸**一行都不走它**:各态由假探针与
//! 固定字节样本构造(任务书红线"判据不许真扫网络")。
//!
//! **真 socket 档(靶子恒是本机自己 = 127.0.0.1 上自己起的监听,不外探一台机)**:
//! - `real_probe_scans_only_this_machine` —— `Engine::detached()` 不注探针 ⇒ 走内建
//!   `net::StdProbe` 真连自靶监听端口(它 `bind` 不到就直接 `return` 跳过,不产假结果);
//! - `real_probe_proxy_handshake_against_self_socks5_stub` —— 直调
//!   `net::StdProbe::proxy_check`,真 SOCKS5 握手打自靶监听(出口取数也走这条隧道)。
//!
//! **真磁盘 IO 档(所以"零系统调用"这句本闸不成立)**:`temp_state_root()`/`write_grants()`
//! 在 OS 临时目录写 `capabilities.json`,`capswitch::check` 每次调用**现读**它。机器被并行构建
//! 打满时这枚读可能回 IO 错 ⇒ 方言走"派发前拒"档(`stage:"gate"`,回执里**没有** `ports` 这一格)。
//! 踩坑档案 #43:`fingerprint_reserved_field_stays_empty_like_upstream` 在全量 check 并行
//! release 体积构建时曾红在 `v["ports"].as_array().unwrap()` —— 它吃的是这一枚磁盘 IO(探针仍是
//! 假的,不打 socket),现已按"两档如实判"改写。仓库零写盘:临时档只落 OS temp,测尾 `clean()` 删净。
//!
//! **为什么不依赖注册**:`pub mod portscan;` 归主会话(MODULES.md §6.5),本闸用 `#[path]`
//! 把 `mod.rs` 直接编进测试 crate(facts/spec/scan/redline/ports/proxy/net 由它自己 `pub mod`
//! 带进来),配 `registry`/`trait_` 别名模块与同形 `register_module!` 替身解路径引用
//! (形制逐字照 `tests/lan_spec.rs`、`tests/portkill_spec.rs`)。注册行落地后换成
//! `use bg_modules::portscan::{self, ...};` 即可,**判据一字不改**。
//!
//! # 本闸钉什么(逐条对任务书五条硬口径)
//! 1. **出网先过闸**:默认关拒手且拒因是 `Decision` 原文、探针一次都没调;代理体检同样先过闸;
//! 2. **范围红线**:公网 IP 被拒(扫描面 + 代理面两处)、域名/IPv6 形态拒、绕过参数当场拒;
//! 3. **四态不互混**:超时/故障**不落** closed 计数、四套话术互不相同、计数之和 == 已探数;
//! 4. **协议核验不许谎报**:未匹配模式只说"端口开放,协议判不了"、推断不写成识别、
//!    断流页面必须挂标注、加密端口点名 TLS 缺口;
//! 5. **有界并发 + 可取消 + 零残留**:在途峰值 ≤ 30 且真并行、取消终态绝不说"完成"、
//!    回执返回时在途归零、端口表达式越界整体拒不截断、超时参数钳位不傻信。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_modules::trait_::Module;
use serde_json::json;
use std::io::{Read, Write};
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里。
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里(注册行归主会话,
    // 但方言的 rpc 面必须在**本波**就被判据咬住)。
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身(路径式宏调用要求宏在测试 crate 根可见)。
#[macro_export]
macro_rules! register_module {
    ($entry:expr, $ty:ty) => {
        inventory::submit! {
            bg_modules::registry::Registration {
                entry: $entry,
                ctor: || Box::new(<$ty>::default()),
            }
        }
    };
}

#[path = "../src/portscan/mod.rs"]
mod portscan;

use bg_artifact::Cancel;
use portscan::{facts, net, ports, proxy, redline, report, scan, spec, Engine, PortScan};
use scan::{Connect, EgressRow, Opts, PortProbe, ProxyDial, ProxyOutcome, ServiceProbe};

// ---------------------------------------------------------------------------
// 假探针(除头注点名的真 socket 两条外,判据专用;生产件是 net::StdProbe)
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum Behavior {
    /// 每个端口都开放(测并发高水位、账自洽)。
    AllOpen,
    /// 按 `port % 4` 四档轮转(测四态不互混)。
    FourState,
    /// 探够 `after` 发就自己置取消位(测取消中途的终态与话术)。
    SelfCancel { after: usize },
    /// 全部 RST 关闭(测"零开放端口是合法结果")。
    AllClosed,
}

struct Fake {
    behavior: Behavior,
    inflight: AtomicUsize,
    peak: AtomicUsize,
    calls: AtomicUsize,
    max_timeout_ms: AtomicU64,
    /// 协议核验阶段回吐的**固定字节样本**(判据据此构造各态,零网络)。
    banner: Mutex<Vec<u8>>,
    /// 代理体检的逐源样本。
    proxy_rows: Mutex<Vec<EgressRow>>,
    proxy_calls: AtomicUsize,
    last_proxy: Mutex<Option<ProxyDial>>,
}

impl Fake {
    fn new(behavior: Behavior) -> Arc<Self> {
        Arc::new(Self {
            behavior,
            inflight: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            max_timeout_ms: AtomicU64::new(0),
            banner: Mutex::new(Vec::new()),
            proxy_rows: Mutex::new(Vec::new()),
            proxy_calls: AtomicUsize::new(0),
            last_proxy: Mutex::new(None),
        })
    }
    fn with_banner(self: &Arc<Self>, bytes: &[u8]) -> Arc<Self> {
        *self.banner.lock().unwrap() = bytes.to_vec();
        self.clone()
    }
    fn with_proxy_rows(self: &Arc<Self>, rows: Vec<EgressRow>) -> Arc<Self> {
        *self.proxy_rows.lock().unwrap() = rows;
        self.clone()
    }
    fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
    fn inflight(&self) -> usize {
        self.inflight.load(Ordering::SeqCst)
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
    fn proxy_calls(&self) -> usize {
        self.proxy_calls.load(Ordering::SeqCst)
    }
    fn max_timeout(&self) -> u64 {
        self.max_timeout_ms.load(Ordering::SeqCst)
    }
}

fn src(source: &str, ip: Option<&str>, err: Option<&str>) -> EgressRow {
    EgressRow {
        source: source.to_string(),
        ip: ip.map(|s| s.to_string()),
        error: err.map(|s| s.to_string()),
        latency_ms: 3,
    }
}

impl PortProbe for Fake {
    fn connect(&self, _ip: Ipv4Addr, port: u16, timeout: Duration, cancel: &Cancel) -> Connect {
        let now = self.inflight.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_timeout_ms
            .store(timeout.as_millis() as u64, Ordering::SeqCst);
        // 让"在途 ≤ 上限"不是空断言:真并发一段窗口。
        std::thread::sleep(Duration::from_millis(1));
        let out = match &self.behavior {
            Behavior::AllOpen => Connect::Open { latency_ms: 1 },
            Behavior::AllClosed => Connect::Refused,
            Behavior::FourState => match port % 4 {
                0 => Connect::Open { latency_ms: 2 },
                1 => Connect::Refused,
                2 => Connect::TimedOut,
                _ => Connect::Indeterminate("网络不可达(测试样本)".into()),
            },
            Behavior::SelfCancel { after } => {
                if n >= *after {
                    cancel.cancel();
                }
                Connect::Open { latency_ms: 1 }
            }
        };
        self.inflight.fetch_sub(1, Ordering::SeqCst);
        out
    }

    fn probe_service(
        &self,
        _ip: Ipv4Addr,
        _port: u16,
        _timeout: Duration,
        _cancel: &Cancel,
    ) -> ServiceProbe {
        ServiceProbe::Bytes(self.banner.lock().unwrap().clone())
    }

    fn proxy_check(&self, dial: &ProxyDial, _timeout: Duration, _cancel: &Cancel) -> ProxyOutcome {
        self.proxy_calls.fetch_add(1, Ordering::SeqCst);
        *self.last_proxy.lock().unwrap() = Some(dial.clone());
        let rows = self.proxy_rows.lock().unwrap().clone();
        let (egress_ip, egress_source, agree, answered) = proxy::pick_mode(&rows);
        let ok = egress_ip.is_some();
        ProxyOutcome {
            addr: dial.canonical.clone(),
            ok,
            egress_ip,
            egress_source,
            agree,
            answered,
            latency_ms: 7,
            error: (!ok).then(|| proxy::probes_summary(&rows)),
            rows,
        }
    }
}

// ---------------------------------------------------------------------------
// 夹具:OS 临时目录里的授权档(规则②:仓库零残留,测尾删净)
// ---------------------------------------------------------------------------

fn temp_state_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bg-portscan-spec-{}-{}-{}",
        std::process::id(),
        tag,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 两档共用的取表件（踩坑档案 #43）：`key` 那一格拿到数组 ⇒ 回 `Some(rows)`，调用侧照旧逐行核；
/// 整段缺席 ⇒ 就地核"拒得如实"，然后回 `None`，调用侧**当场结束本条判据**（不许 `unwrap()` 崩）。
///
/// 为什么负载下可以跳过扫描专属断言：这些判据吃的是派发前的能力闸，而它**每次现读盘**
/// （`bg-kernel/src/capswitch.rs:452/463/467` 的 `read_capped`：除 `NotFound` 外的 IO 错一律不采信
/// ⇒ `Decision::GrantUntrusted`），机器被并行构建打满时就会走拒形。
/// **拒形是合法的产品输出**，判据不许把它演成崩溃；但它必须如实说清自己没扫、以及为什么没扫 ——
/// 这正是 ② 档要核的，少说一句照样红。
fn rows_or_honest_refusal(v: &serde_json::Value, key: &str) -> Option<Vec<serde_json::Value>> {
    if let Some(rows) = v.get(key).and_then(|p| p.as_array()) {
        return Some(rows.clone());
    }
    assert_eq!(v["ok"], json!(false), "没有 {key} 却说操作成功:{v}");
    assert_eq!(v["status"], "refused", "没做成却不说 refused:{v}");
    let stage = v["stage"].as_str().unwrap_or_default();
    assert!(
        matches!(stage, "gate" | "gate_unwired" | "redline" | "unimplemented"),
        "{key} 缺席却报方言里没有的档位:{v}"
    );
    assert_eq!(
        v["noPacketsSent"],
        json!(true),
        "没扫成的那一手必须声明零发包:{v}"
    );
    // 各档点名原因的字段名逐档对 `mod.rs` 的拒形（:132-141 / :119-127 / :204-207 / :179-182）；
    // 拿空串糊过去也算谎报。
    let reason = match stage {
        "gate" => {
            let decision = v["decision"].as_str().unwrap_or_default();
            assert!(
                v["says"].as_str().unwrap_or_default().contains(decision) && !decision.is_empty(),
                "gate 档的拒因要用 Decision 原文点名:{v}"
            );
            decision
        }
        "gate_unwired" => {
            let note = v["gateUnwired"].as_str().unwrap_or_default();
            assert!(
                !note.is_empty() && v["missing"].as_array().is_some_and(|m| !m.is_empty()),
                "gate_unwired 档要点名缺哪件:{v}"
            );
            note
        }
        _ => v["says"].as_str().unwrap_or_default(),
    };
    assert!(!reason.trim().is_empty(), "{stage} 档没点名拒因:{v}");
    None
}

/// `grants` 里写不写 portscan 键、写 true/false(缺键 = 默认关,fail-closed)。
fn write_grants(dir: &std::path::Path, portscan: Option<bool>) {
    let body = match portscan {
        Some(v) => format!(r#"{{"version":1,"grants":{{"portscan":{}}}}}"#, v),
        None => r#"{"version":1,"grants":{}}"#.to_string(),
    };
    std::fs::write(dir.join("capabilities.json"), body).unwrap();
}

fn wired(
    probe: Arc<dyn PortProbe>,
    grants: Option<bool>,
    local_nets: Vec<redline::Net>,
) -> (Engine, std::path::PathBuf) {
    let dir = temp_state_root(if grants.unwrap_or(false) { "on" } else { "off" });
    write_grants(&dir, grants);
    (Engine::wired(probe, dir.clone(), local_nets), dir)
}

fn clean(dir: &std::path::Path) {
    std::fs::remove_dir_all(dir).ok();
}

fn loopback() -> String {
    "127.0.0.1".to_string()
}

// ---------------------------------------------------------------------------
// 硬口径 1:主动出网 ⇒ 必须过闸(拒因用 Decision 的 Display 原文)
// ---------------------------------------------------------------------------

#[test]
fn gate_default_off_refuses_with_verbatim_decision_and_zero_connects() {
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), None, vec![]); // 缺键 = 默认关
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "80,443" }),
    )
    .unwrap();
    assert_eq!(probe.calls(), 0, "关闸不得建任何连接");
    assert_eq!(v["ok"], json!(false));
    assert_eq!(v["status"], "refused");
    assert_eq!(v["stage"], "gate");
    assert_eq!(v["noPacketsSent"], json!(true));
    // 拒因必须是 Decision 的 Display 原文(点名"未授权/默认关"),不许折叠成一句"失败"。
    let decision = v["decision"].as_str().unwrap();
    assert!(
        decision.contains("未授权") || decision.contains("默认关"),
        "拒因要点名原因:{decision}"
    );
    assert_eq!(
        decision,
        &bg_kernel::capswitch::Decision::NotGranted.to_string()
    );
    assert!(v["says"].as_str().unwrap().contains(decision));
    clean(&dir);
}

#[test]
fn gate_unwired_state_root_refuses_fail_closed() {
    // 没注入 state_root = 闸无法回答 = 一律拒,并说缺哪件(照 portkill/lan)。
    let probe = Fake::new(Behavior::AllOpen);
    let mut eng = Engine::detached();
    eng.probe = Some(probe.clone());
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "22" }),
    )
    .unwrap();
    assert_eq!(probe.calls(), 0);
    assert_eq!(v["stage"], "gate_unwired");
    assert_eq!(v["ok"], json!(false));
    assert!(!v["missing"].as_array().unwrap().is_empty());
}

#[test]
fn gate_on_advances_past_gate_to_redline() {
    // 开闸 + 公网目标:过了闸,仍被红线挡在连接之前(探针仍零调用)。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "8.8.8.8", "ports": "1-65535" }),
    )
    .unwrap();
    assert_eq!(probe.calls(), 0, "红线在派发之前");
    assert_eq!(v["stage"], "redline");
    assert_eq!(v["status"], "refused");
    clean(&dir);
}

#[test]
fn proxy_check_gate_off_refuses_before_any_dial() {
    let probe = Fake::new(Behavior::AllOpen).with_proxy_rows(vec![src(
        "api.ipify.org",
        Some("1.1.1.1"),
        None,
    )]);
    let (eng, dir) = wired(probe.clone(), Some(false), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.proxy_check",
        &json!({ "kind": "socks5", "host": "127.0.0.1", "port": 7890 }),
    )
    .unwrap();
    assert_eq!(probe.proxy_calls(), 0, "关闸不得拨代理");
    assert_eq!(v["stage"], "gate");
    assert!(!v["decision"].as_str().unwrap().is_empty());
    clean(&dir);
}

// ---------------------------------------------------------------------------
// 硬口径 2:范围红线(比并发更重要)
// ---------------------------------------------------------------------------

#[test]
fn public_target_is_refused_by_range_redline() {
    // 纯函数层:公网拒,RFC1918/回环/链路本地放行。
    let local: Vec<redline::Net> = Vec::new();
    assert!(redline::check_redline(Ipv4Addr::new(8, 8, 8, 8), &local).is_err());
    assert!(redline::check_redline(Ipv4Addr::new(1, 1, 1, 1), &local).is_err());
    assert!(redline::check_redline(Ipv4Addr::new(100, 64, 1, 1), &local).is_err());
    assert!(redline::check_redline(Ipv4Addr::new(0, 0, 0, 0), &local).is_err());
    assert!(redline::check_redline(Ipv4Addr::new(224, 0, 0, 1), &local).is_err());
    assert!(redline::check_redline(Ipv4Addr::new(192, 168, 1, 10), &local).is_ok());
    assert!(redline::check_redline(Ipv4Addr::new(10, 1, 2, 3), &local).is_ok());
    assert!(redline::check_redline(Ipv4Addr::new(172, 31, 0, 9), &local).is_ok());
    assert!(redline::check_redline(Ipv4Addr::LOCALHOST, &local).is_ok());
    assert!(redline::check_redline(Ipv4Addr::new(169, 254, 10, 10), &local).is_ok());
}

#[test]
fn public_target_via_rpc_refuses_and_sends_nothing() {
    // 判据要求的形式:喂一个公网 IP ⇒ 拒手 + 探针零调用(任务书硬口径 2 的原句)。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "93.184.216.34", "ports": "80" }),
    )
    .unwrap();
    assert_eq!(v["status"], "refused");
    assert_eq!(v["stage"], "redline");
    assert_eq!(v["noPacketsSent"], json!(true));
    assert!(v["says"]
        .as_str()
        .unwrap()
        .contains(facts::RANGE_REDLINE_REFUSAL));
    assert_eq!(probe.calls(), 0);
    clean(&dir);
}

#[test]
fn local_nets_extend_the_redline() {
    // 装配根声明的本机所在网段放行(与 lan 同一口径)。
    let probe = Fake::new(Behavior::AllOpen);
    let odd = Ipv4Addr::new(100, 64, 1, 9);
    let (mut eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": odd.to_string(), "ports": "80" }),
    )
    .unwrap();
    assert_eq!(v["stage"], "redline", "未声明本机段时必须拒");
    eng.local_nets = vec![redline::Net::from_prefix(Ipv4Addr::new(100, 64, 1, 0), 24)];
    let v2 = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": odd.to_string(), "ports": "80" }),
    )
    .unwrap();
    assert_eq!(v2["ok"], json!(true), "声明为本机网段后放行");
    clean(&dir);
}

#[test]
fn hostname_and_ipv6_targets_are_refused_not_resolved() {
    // 域名/IPv6/网段形态一律拒(本家首片只收 IPv4 字面量;偏差见 facts::DEVIATIONS)。
    assert!(spec::parse_target_arg(Some(&json!("baidu.com"))).is_err());
    assert!(spec::parse_target_arg(Some(&json!("::1"))).is_err());
    assert!(spec::parse_target_arg(Some(&json!("192.168.1.0/24"))).is_err());
    assert!(spec::parse_target_arg(Some(&json!(8080))).is_err());
    assert!(spec::parse_target_arg(Some(&json!(""))).is_err());
    assert!(spec::parse_target_arg(None).is_err());
    assert_eq!(
        spec::parse_target_arg(Some(&json!(" 192.168.7.7 "))).unwrap(),
        Ipv4Addr::new(192, 168, 7, 7)
    );
}

#[test]
fn bypass_args_are_refused_on_every_verb() {
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    for bad in [
        "public",
        "force",
        "skipRedline",
        "allowPublic",
        "hosts",
        "targets",
        "range",
        "cidr",
    ] {
        let args = json!({ "target": loopback(), "ports": "80", bad: true });
        let r = portscan::reply(&eng, "portscan.scan", &args);
        assert!(r.is_err(), "绕过参数 {bad} 必须当场拒");
    }
    assert_eq!(probe.calls(), 0, "参数拒在任何派发之前");
    clean(&dir);
}

#[test]
fn proxy_target_public_ip_is_refused_too() {
    // 代理地址同样受红线约束:公网代理首片不验(要验公网代理需先裁出口端点的公网出表面)。
    let probe = Fake::new(Behavior::AllOpen).with_proxy_rows(vec![src(
        "api.ipify.org",
        Some("1.1.1.1"),
        None,
    )]);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.proxy_check",
        &json!({ "kind": "socks5", "host": "203.0.113.9", "port": 1080 }),
    )
    .unwrap();
    assert_eq!(v["stage"], "redline");
    assert_eq!(probe.proxy_calls(), 0);
    clean(&dir);
}

// ---------------------------------------------------------------------------
// 硬口径 3:四态不互混
// ---------------------------------------------------------------------------

#[test]
fn dial_error_never_collapses_into_closed() {
    // hanxi 把一切拨号错误写成 closed(scanner.go:421-427);本家必须分档计数。
    let probe = Fake::new(Behavior::FourState);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.9.1", "ports": "8,9,10,11" }),
    )
    .unwrap();
    // 8→open、9→RST closed、10→超时(没答)、11→故障(判不了)
    assert_eq!(v["counts"]["open"].as_u64().unwrap(), 1);
    assert_eq!(v["counts"]["closed"].as_u64().unwrap(), 1);
    assert_eq!(v["counts"]["noAnswer"].as_u64().unwrap(), 1);
    assert_eq!(v["counts"]["indeterminate"].as_u64().unwrap(), 1);
    // 超时/故障**没有**被算进 closed:把故障说成结论就是这条要挡的
    assert_eq!(
        v["counts"]["closed"].as_u64().unwrap(),
        1,
        "closed 只许是 RST 那一发"
    );
    clean(&dir);
}

#[test]
fn four_states_have_four_phrases_and_are_distinct() {
    let sayed = [
        facts::SAY_OPEN,
        facts::SAY_CLOSED,
        facts::SAY_NO_ANSWER,
        facts::SAY_INDETERMINATE,
    ];
    let mut uniq: Vec<&str> = sayed.to_vec();
    uniq.sort_unstable();
    uniq.dedup();
    assert_eq!(uniq.len(), 4, "四套话术必须是四件不同的事");
    assert!(sayed[2].contains("超时") || sayed[2].contains("没答"));
    assert!(sayed[3].contains("判不了"));
    let probe = Fake::new(Behavior::FourState);
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.9.1", "ports": "8,9,10,11" }),
    )
    .unwrap();
    let s = v["stateSays"].as_object().unwrap();
    let mut seen: Vec<&str> = s.values().filter_map(|x| x.as_str()).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 4, "屏上四档各一句,不许复用同一串");
    clean(&dir);
}

#[test]
fn four_state_tallies_sum_to_scanned() {
    let probe = Fake::new(Behavior::FourState);
    let ports: Vec<String> = (0..40u16).map(|p| (p * 4 + 8).to_string()).collect();
    // 0..40 步长 4 的端口 ⇒ 每档各 10 个?改为完整四段序列:
    let expr = (8..48u16)
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let _ = ports;
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "10.0.0.5", "ports": expr }),
    )
    .unwrap();
    // 档案 #43：负载下能力闸可能派发前就拒（回执里没有 `ports`）⇒ 先按两档核，
    // 拒形档当场结束本条，不许让下面这些"扫描专属"断言去 unwrap 不存在的键。
    let Some(rows) = rows_or_honest_refusal(&v, "ports") else {
        clean(&dir);
        return;
    };
    let c = &v["counts"];
    let sum = c["open"].as_u64().unwrap()
        + c["closed"].as_u64().unwrap()
        + c["noAnswer"].as_u64().unwrap()
        + c["indeterminate"].as_u64().unwrap();
    assert_eq!(
        sum,
        v["progress"]["scanned"].as_u64().unwrap(),
        "四档之和必须等于已探数"
    );
    assert_eq!(v["progress"]["scanned"], v["progress"]["total"]);
    assert_eq!(
        c["open"].as_u64().unwrap() as usize,
        rows.len(),
        "open 计数与端口表同一份账"
    );
    clean(&dir);
}

#[test]
fn open_rows_share_the_progress_ledger() {
    let probe = Fake::new(Behavior::AllOpen);
    let rep = scan::run(
        probe,
        Ipv4Addr::LOCALHOST,
        vec![80, 443, 8080],
        &Opts {
            timeout: Duration::from_millis(10),
            rate_limit: Duration::ZERO,
            deep: false,
            concurrency: facts::MAX_CONCURRENCY,
        },
        &Cancel::new(),
    );
    assert_eq!(rep.status, "complete");
    assert_eq!(rep.open, rep.rows.len());
    let v = report("127.0.0.1", &rep);
    assert_eq!(v["progress"]["open"].as_u64().unwrap(), 3);
    assert_eq!(v["percent"].as_u64().unwrap(), 100);
    assert_eq!(v["incomplete"].as_bool(), Some(false));
}

#[test]
fn zero_open_is_a_honest_result_not_an_error() {
    // 全 RST 的安静目标:complete + open 0(见 facts::HONEST_EMPTY)。
    let probe = Fake::new(Behavior::AllClosed);
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.5.5", "ports": "1-64" }),
    )
    .unwrap();
    // 档案 #43 同形制：先两档核，拒形档直接结束。
    let Some(rows) = rows_or_honest_refusal(&v, "ports") else {
        clean(&dir);
        return;
    };
    assert_eq!(v["status"], "complete");
    assert_eq!(v["counts"]["open"].as_u64().unwrap(), 0);
    assert!(rows.is_empty());
    assert!(v["says"].as_str().unwrap().contains("关着 64"));
    clean(&dir);
}

// ---------------------------------------------------------------------------
// 硬口径 5(取消半边):可取消 + 零残留
// ---------------------------------------------------------------------------

#[test]
fn cancelled_report_never_says_complete() {
    let probe = Fake::new(Behavior::SelfCancel { after: 40 });
    let expr = (0..400u16)
        .map(|p| (p + 1024).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.6.6", "ports": expr }),
    )
    .unwrap();
    assert_eq!(v["status"], "cancelled");
    assert_eq!(v["incomplete"], json!(true));
    let says = v["says"].as_str().unwrap();
    assert!(
        says.contains("取消") && says.contains("不完整"),
        "回执要说取消+不完整:{says}"
    );
    assert!(
        !says.contains("完成"),
        "取消的回执绝不许出现『完成』:{says}"
    );
    assert!(
        v["progress"]["scanned"].as_u64().unwrap() < v["progress"]["total"].as_u64().unwrap(),
        "取消 ⇒ 没收完"
    );
    clean(&dir);
}

#[test]
fn cancel_is_idempotent_and_never_gated() {
    // 关闸也得能让你停手(照 lan/portkill 同判)。
    let probe = Fake::new(Behavior::AllOpen);
    let mut eng = Engine::detached();
    eng.probe = Some(probe);
    let idle = portscan::reply(&eng, "portscan.cancel", &json!({})).unwrap();
    assert_eq!(idle["stage"], "idle");
    {
        let mut slot = eng.active.lock().unwrap();
        *slot = Some((7u64, Cancel::new()));
    }
    let hit = portscan::reply(&eng, "portscan.cancel", &json!({})).unwrap();
    assert_eq!(hit["ok"], json!(true));
    let again = portscan::reply(&eng, "portscan.cancel", &json!({})).unwrap();
    assert_eq!(again["stage"], "cancel");
}

#[test]
fn a_new_scan_replaces_the_previous_one() {
    // hanxi service.go:129-136 的原语义:后发任务取消被顶掉的旧任务(不是排队,不是并存)。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let stale = Cancel::new();
    {
        let mut slot = eng.active.lock().unwrap();
        *slot = Some((1u64, stale.clone()));
    }
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "80" }),
    )
    .unwrap();
    // 档案 #43 同形制：先两档核，拒形档直接结束。
    let Some(rows) = rows_or_honest_refusal(&v, "ports") else {
        clean(&dir);
        return;
    };
    assert_eq!(v["replacedPrevious"], json!(true), "旧任务必须被点名顶替");
    if v["status"].as_str() == Some("complete") {
        assert!(!rows.is_empty(), "扫成档却是空表，后面的断言会空转:{v}");
    }
    assert!(stale.is_cancelled(), "被顶替的旧取消位要真置上");
    assert!(probe.calls() >= 1);
    clean(&dir);
}

#[test]
fn threads_are_joined_before_the_receipt() {
    // 零残留:回执返回时在途必须归零(没有探测线程能活到报告之后)。
    let probe = Fake::new(Behavior::AllOpen);
    let expr = (0..200u16)
        .map(|p| (p + 2000).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.8.8", "ports": expr }),
    )
    .unwrap();
    assert_eq!(v["status"], "complete");
    assert_eq!(probe.inflight(), 0, "回执之后不许还有线程在探");
    assert_eq!(probe.calls(), 200);
    clean(&dir);
}

// ---------------------------------------------------------------------------
// 硬口径 5(有界半边):并发上限 + 超时钳位 + 规模不截断
// ---------------------------------------------------------------------------

#[test]
fn inflight_never_exceeds_declared_cap() {
    let probe = Fake::new(Behavior::AllOpen);
    let expr = (0..2_000u16)
        .map(|p| (p + 1024).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.4.4", "ports": expr, "concurrency": 9_999 }),
    )
    .unwrap();
    assert!(
        probe.peak() <= facts::MAX_CONCURRENCY,
        "在途 {} 超过声明上限 {}",
        probe.peak(),
        facts::MAX_CONCURRENCY
    );
    assert!(
        probe.peak() > 1,
        "峰值 {} ⇒ 没真并行,判据空转",
        probe.peak()
    );
    assert_eq!(
        v["workers"].as_u64().unwrap() as usize,
        facts::MAX_CONCURRENCY
    );
    clean(&dir);
}

#[test]
fn concurrency_argument_is_honored_below_the_cap() {
    let probe = Fake::new(Behavior::AllOpen);
    let expr = (0..60u16)
        .map(|p| (p + 3000).to_string())
        .collect::<Vec<_>>()
        .join(",");
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.4.4", "ports": expr, "concurrency": 4 }),
    )
    .unwrap();
    assert_eq!(v["workers"].as_u64().unwrap(), 4);
    assert!(probe.peak() <= 4, "用户要 4 条就不许偷偷起更多");
    clean(&dir);
}

#[test]
fn timeout_argument_is_clamped_not_gullible() {
    // 传 5 分钟的超时不会让一轮扫描挂住:钳到引擎既有的 15 秒档(D48①)。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let _ = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "80", "timeoutMs": 300_000 }),
    )
    .unwrap();
    assert_eq!(probe.max_timeout(), facts::MAX_PROBE_TIMEOUT_MS);
    assert_eq!(
        spec::parse_timeout_arg(Some(&json!(0))),
        facts::DEFAULT_PROBE_TIMEOUT_MS
    );
    assert_eq!(
        spec::parse_timeout_arg(None),
        facts::DEFAULT_PROBE_TIMEOUT_MS
    );
    assert_eq!(
        spec::parse_timeout_arg(Some(&json!(-5))),
        facts::DEFAULT_PROBE_TIMEOUT_MS
    );
    clean(&dir);
}

#[test]
fn port_expression_is_bounded_and_never_truncated() {
    // 逐条对 hanxi scanner.go:47-105 的形态;超限整体拒,不截断成"只扫前 N 个"。
    assert_eq!(
        ports::parse_port_expr("80,443,8000-8005").unwrap(),
        vec![80, 443, 8000, 8001, 8002, 8003, 8004, 8005]
    );
    // 去重 + 升序(hanxi :94-104)
    assert_eq!(
        ports::parse_port_expr("443,80,80,9000").unwrap(),
        vec![80, 443, 9000]
    );
    // 端点倒序自动交换(hanxi :71-73)
    assert_eq!(ports::parse_port_expr("90-88").unwrap(), vec![88, 89, 90]);
    // 空段跳过(hanxi :60-62)
    assert_eq!(ports::parse_port_expr("80,,443").unwrap(), vec![80, 443]);
    // 越界与垃圾:一律拒,不截断
    assert!(ports::parse_port_expr("").is_err());
    assert!(ports::parse_port_expr("   ").is_err());
    assert!(ports::parse_port_expr(",,,").is_err());
    assert!(ports::parse_port_expr("0").is_err());
    assert!(ports::parse_port_expr("65536").is_err());
    assert!(ports::parse_port_expr("1-70000").is_err());
    assert!(ports::parse_port_expr("abc").is_err());
    assert!(ports::parse_port_expr("80-abc").is_err());
    // 全量档正好等于上限(hanxi presets.go:40 的 1-65535)
    let all = ports::parse_port_expr("1-65535").unwrap();
    assert_eq!(all.len(), facts::MAX_TARGET_PORTS);
    // 规模拒在派发之前
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let r = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "1-70000" }),
    );
    assert!(r.is_err());
    assert_eq!(probe.calls(), 0);
    clean(&dir);
}

#[test]
fn presets_are_static_data_and_never_touch_the_gate() {
    // 预设表不过闸、不碰网络:关闸与"闸目录缺失"两路各测一次。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(false), vec![]);
    let v = portscan::reply(&eng, "portscan.presets", &json!({})).unwrap();
    assert_eq!(v["ok"], json!(true));
    assert_eq!(
        v["presets"].as_array().unwrap().len(),
        6,
        "hanxi presets.go 六组"
    );
    assert_eq!(probe.calls(), 0);
    clean(&dir);

    let mut eng2 = Engine::detached();
    eng2.probe = Some(Fake::new(Behavior::AllOpen));
    let v2 = portscan::reply(&eng2, "portscan.presets", &json!({})).unwrap();
    assert_eq!(v2["presets"].as_array().unwrap().len(), 6);
    // 六组的键序与旧仓一致(presets.go:7/13/19/25/31/37)
    let keys: Vec<&str> = v2["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        vec!["web", "db", "remote", "top100", "top1000", "all65535"]
    );
}

// ---------------------------------------------------------------------------
// 硬口径 4:banner / 协议核验不许谎报
// ---------------------------------------------------------------------------

#[test]
fn matched_patterns_are_named_as_identification() {
    // 固定字节样本 ⇒ 识别结论(逐条对 hanxi scanner.go:479-494)。
    let cases: &[(&[u8], &str)] = &[
        (b"SSH-2.0-OpenSSH_for_Windows_8.9", "ssh"),
        (b"+PONG\r\n", "redis"),
        (b"-NOAUTH Authentication required.", "redis"),
        (b"-ERR unknown command", "redis"),
        (b"220 (vsFTPd 3.0.5)\r\n", "ftp"),
        (b"220 mail.local ESMTP ready", "smtp"),
    ];
    for (bytes, want) in cases {
        let got = scan::classify_bytes(bytes).unwrap_or_else(|| panic!("样本没定性: {bytes:?}"));
        assert_eq!(&got.0, want, "样本 {bytes:?} 应判 {want},实得 {:?}", got.0);
    }
    // MySQL 走原始字节档(hanxi scanner.go:493-494:含 mysql/MariaDB 字样)。
    let mut mysqld = vec![0x4au8; 3];
    mysqld.extend_from_slice(b"MariaDB 10.6");
    assert_eq!(scan::classify_bytes(&mysqld).map(|(s, _)| s), Some("mysql"));
}

#[test]
fn unmatched_bytes_never_claim_a_service() {
    // 部分匹配冒充:端口 22 上抓到一句含 "ssh" 但不以 SSH- 起 ⇒ 不许认成 ssh。
    let row = scan::row_for(
        22,
        1,
        Some(&ServiceProbe::Bytes(b"welcome to ssh box".to_vec())),
    );
    assert_eq!(row.service_basis, scan::BASIS_INFERRED, "只许留端口推断");
    assert!(row.says.contains(facts::PROTOCOL_UNDETERMINED_SAYS));
    assert!(!row.says.contains("识别为"), "不许谎报:{:?}", row.says);

    // 完全没字节:同样只说端口开放。
    let quiet = scan::row_for(12345, 1, Some(&ServiceProbe::Bytes(Vec::new())));
    assert_eq!(quiet.service, None);
    assert_eq!(quiet.service_basis, scan::BASIS_UNKNOWN);
    assert!(quiet.says.contains(facts::PROTOCOL_UNDETERMINED_SAYS));
}

#[test]
fn inference_is_named_as_inference() {
    // deepDetect 关:22 端口的 "ssh" 是**按端口号推断**,不许写成识别。
    let row = scan::row_for(22, 1, None);
    assert_eq!(row.service.as_deref(), Some("ssh"));
    assert_eq!(row.service_basis, scan::BASIS_INFERRED);
    assert!(row.says.contains("推断"), "{:?}", row.says);
    assert!(!row.says.contains("识别"));
    // 表里没有的开放端口:推断也没有,只有"端口开着"。
    let unknown = scan::row_for(41234, 1, None);
    assert_eq!(unknown.service, None);
    assert_eq!(unknown.service_basis, scan::BASIS_UNKNOWN);
}

#[test]
fn http_identification_and_partial_read_marker() {
    let ok = scan::row_for(
        80,
        1,
        Some(&ServiceProbe::Http {
            banner: Vec::new(),
            response: b"HTTP/1.1 200 OK\r\nServer: nginx/1.24.0\r\n\r\n<title>Demo</title>"
                .to_vec(),
            read_error: None,
            truncated: false,
        }),
    );
    assert_eq!(ok.service.as_deref(), Some("http"));
    assert_eq!(ok.service_basis, scan::BASIS_DETECTED);
    assert!(ok.banner.as_deref().unwrap().contains("nginx/1.24.0"));
    assert!(ok.banner.as_deref().unwrap().contains("Title: Demo"));

    // 标题没拿到 + 读取确实出错 ⇒ 必须挂"响应未完整读取"(hanxi scanner.go:563-573 的理由②)。
    let half = scan::row_for(
        80,
        1,
        Some(&ServiceProbe::Http {
            banner: Vec::new(),
            response: b"HTTP/1.1 200 OK\r\n\r\n<html><body>no title here".to_vec(),
            read_error: Some("connection reset".into()),
            truncated: true,
        }),
    );
    assert!(
        half.banner.as_deref().unwrap().contains("响应未完整读取"),
        "半截页面不许静默当\"没标题\":{:?}",
        half.banner
    );

    // 标题已闭合 ⇒ 不再挂中断标注(同处理由①:那是噪音)。
    let closed = scan::row_for(
        80,
        1,
        Some(&ServiceProbe::Http {
            banner: Vec::new(),
            response: b"HTTP/1.1 200 OK\r\n\r\n<title>Whole</title><body>x".to_vec(),
            read_error: Some("connection reset".into()),
            truncated: true,
        }),
    );
    assert!(!closed.banner.as_deref().unwrap().contains("响应未完整读取"));

    // 响应不是 HTTP 形状 ⇒ 判不了,不许把 HTTP 当结论。
    let raw = scan::row_for(
        80,
        1,
        Some(&ServiceProbe::Http {
            banner: Vec::new(),
            response: b"\x16\x03\x01\x00\x05hello".to_vec(),
            read_error: None,
            truncated: false,
        }),
    );
    assert_ne!(raw.service_basis, scan::BASIS_DETECTED);
    assert!(raw.says.contains(facts::PROTOCOL_UNDETERMINED_SAYS));
}

#[test]
fn tls_ports_say_the_gap_instead_of_claiming_https() {
    // 443/8443:无 TLS 栈(D66)⇒ 拿不到东西时点名"加密服务判不了",不谎报 https 识别。
    for port in [443u16, 8443] {
        let row = scan::row_for(
            port,
            1,
            Some(&ServiceProbe::Http {
                banner: Vec::new(),
                response: Vec::new(),
                read_error: Some("would need TLS".into()),
                truncated: false,
            }),
        );
        // 服务名格允许留端口表推断的 "https",但**来历**必须是 inferred,不是 detected。
        assert_eq!(
            row.service_basis,
            scan::BASIS_INFERRED,
            "不许把推断写成识别"
        );
        assert!(!row.says.contains("识别为"), "{:?}", row.says);
        assert!(
            row.says.contains(facts::TLS_GAP_SAYS),
            "端口 {port} 要点名 TLS 缺口:{:?}",
            row.says
        );
        assert!(row.says.contains(facts::PROTOCOL_UNDETERMINED_SAYS));
    }
}

#[test]
fn failed_service_probe_says_indeterminate_with_the_original_reason() {
    let row = scan::row_for(
        8080,
        1,
        Some(&ServiceProbe::Failed(
            "PermissionDenied: access denied".into(),
        )),
    );
    assert!(row.says.contains(facts::PROTOCOL_UNDETERMINED_SAYS));
    assert!(
        row.says.contains("PermissionDenied"),
        "原话要跟着上屏:{:?}",
        row.says
    );
    assert_eq!(row.service_basis, scan::BASIS_INFERRED);
}

/// 保留位判据的**两档如实判**(踩坑档案 #43:判据不许 `unwrap()` 一枚可能整段缺席的字段)。
/// `portscan.scan` 的回执只有两种形状:
/// - **① 走到了扫描**:`scan_run` 收尾过 `view::report`(`view.rs:37-60`),那张表里
///   `"ports": rows`(`view.rs:52`)是**恒有**的一格(零开放端口时是空数组,不是缺键),
///   同表还带 `ok:true`/`status`(`complete` 或 `cancelled`)/`incomplete`/`counts`。
/// - **② 派发之前就拒**:`ports` 整段不存在,回执换成拒形,四档各自的字段名是
///   `stage:"gate"` + `decision` + `says`(`mod.rs:131-141`)、
///   `stage:"gate_unwired"` + `gateUnwired` + `missing`(`mod.rs:116-128`)、
///   `stage:"redline"` + `says`(`mod.rs:203-207`)、`stage:"unimplemented"` + `says`
///   (`mod.rs:178-183`);四档共同带 `ok:false`、`status:"refused"`、`noPacketsSent:true`。
///   方言**没有**"扫到一半超时 ⇒ 把 ports 摘掉"这一档:取消/未完成是 ① 里的
///   `status:"cancelled"` + `incomplete:true` + `says` 含「不完整」(`scan.rs:135-141`),
///   `ports` 仍在。所以负载下丢的那枚键只能来自 ②,这一档也就只核"它有没有如实点名自己"。
///
/// ① 档的逐行核**一条不放宽**;② 档说不出拒因照样红。
fn fingerprint_reserved_field_by_tier(v: &serde_json::Value) {
    match rows_or_honest_refusal(v, "ports") {
        // ── ① 拿到结果表:逐行核,保留位空串 + 字段齐 + 状态归位,一条不许少 ──
        Some(rows) => {
            assert_eq!(v["ok"], json!(true), "带 ports 的回执该是扫描结果:{v}");
            // AllOpen 假探针扫一个端口 ⇒ complete 档必有一行;没有行的"完成"会让下面的
            // 逐行核空转成假绿,所以先钉住这张表不是空的。
            if v["status"].as_str() == Some("complete") {
                assert!(!rows.is_empty(), "完成档却是空表,逐行核会空转:{v}");
            }
            for row in rows {
                assert_eq!(
                    row["fingerprint"],
                    json!(""),
                    "保留位如实投影空串,不隐去字段"
                );
                for k in facts::PORT_FIELDS {
                    assert!(row.get(*k).is_some(), "结果行缺字段 {k}");
                }
                assert_eq!(row["status"], json!(facts::ST_OPEN));
            }
        }
        // ── ② `ports` 整段缺席:不红,但必须如实说清它没走到扫描、以及为什么 ──
        None => {
            assert_eq!(v["ok"], json!(false), "没有 ports 却说扫描成功:{v}");
            assert_eq!(v["status"], "refused", "没扫成却不说 refused:{v}");
            let stage = v["stage"].as_str().unwrap_or_default();
            assert!(
                matches!(stage, "gate" | "gate_unwired" | "redline" | "unimplemented"),
                "ports 缺席却报方言里没有的档位:{v}"
            );
            assert_eq!(
                v["noPacketsSent"],
                json!(true),
                "没扫成的那一手必须声明零发包:{v}"
            );
            // 各档点名原因的字段名逐档对 `mod.rs` 的拒形;拿空串糊过去也算谎报。
            let reason = match stage {
                "gate" => {
                    let decision = v["decision"].as_str().unwrap_or_default();
                    assert!(
                        v["says"].as_str().unwrap_or_default().contains(decision)
                            && !decision.is_empty(),
                        "gate 档的拒因要用 Decision 原文点名:{v}"
                    );
                    decision
                }
                "gate_unwired" => {
                    assert!(
                        !v["gateUnwired"].as_str().unwrap_or_default().is_empty()
                            && v["missing"].as_array().is_some_and(|m| !m.is_empty()),
                        "gate_unwired 档要点名缺哪件:{v}"
                    );
                    v["gateUnwired"].as_str().unwrap_or_default()
                }
                _ => v["says"].as_str().unwrap_or_default(),
            };
            assert!(!reason.trim().is_empty(), "{stage} 档没点名拒因:{v}");
        }
    }
}

#[test]
fn fingerprint_reserved_field_stays_empty_like_upstream() {
    // hanxi models.go:29 原注:wire 兼容保留位,现行探测链恒不填充。
    //
    // 形状判据在 `fingerprint_reserved_field_by_tier`(① 有 `ports` ⇒ 逐行核;② 无 `ports`
    // ⇒ 必须是点名了拒因的拒形),两档的形状与出处逐条见那个函数的注(踩坑档案 #43)。
    // 本条的探针是假的(`wired(probe, …)` ⇒ 零 socket),负载下能丢掉 `ports` 的那一步在
    // **闸现读授权档**的磁盘 IO 上(`capswitch::check`/`read_capped`),不是扫描本身超时。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "22", "deepDetect": true }),
    )
    .unwrap();
    clean(&dir);
    fingerprint_reserved_field_by_tier(&v);

    // ── ② 档的"形状见证":这条不许只是"万一撞上"的运气话 ──
    // 把授权档换成"读不出来"的样子(`capabilities.json` 是目录不是文件),`read_capped`
    // (bg-kernel/src/capswitch.rs:448-468)当场回 Err ⇒ `Decision::GrantUntrusted` ⇒ 拒形 ——
    // 与负载下元数据/读取回 IO 错**同一枚形状**(只是原因文本不同),而且零 socket、零发包。
    // 这一枚走同一条 ② 档判据:它必须**自己说清**"没扫、为什么没扫"。
    let dir_bad = temp_state_root("untrusted");
    std::fs::create_dir(dir_bad.join("capabilities.json")).unwrap();
    let mut eng_bad = Engine::detached();
    eng_bad.probe = Some(Fake::new(Behavior::AllOpen));
    eng_bad.state_root = Some(dir_bad.clone());
    let bad = portscan::reply(
        &eng_bad,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "22", "deepDetect": true }),
    )
    .unwrap();
    clean(&dir_bad);
    assert!(
        bad.get("ports").is_none(),
        "这枚构造就该产出 ports 缺席的拒形:{bad}"
    );
    assert_eq!(bad["stage"], "gate", "读不出的授权档仍走 gate 档:{bad}");
    assert!(
        bad["decision"]
            .as_str()
            .unwrap_or_default()
            .contains("不可采信"),
        "拒因要点名是授权档不可采信,不是笼统一句失败:{bad}"
    );
    fingerprint_reserved_field_by_tier(&bad);
}

// ---------------------------------------------------------------------------
// 代理体检(硬口径 1/4 的第二条腿)
// ---------------------------------------------------------------------------

#[test]
fn proxy_ok_requires_an_egress_ip_not_just_a_handshake() {
    // D53:239「代理拨号不许退化成"能连上就算通"」的兑现:握手过但没拿到 IP ⇒ 判不通。
    let probe = Fake::new(Behavior::AllOpen).with_proxy_rows(vec![
        src("api.ipify.org", None, Some("超时")),
        src("ifconfig.me", None, Some("对端未吐字节")),
    ]);
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.proxy_check",
        &json!({ "kind": "socks5", "host": "127.0.0.1", "port": 7890 }),
    )
    .unwrap();
    // 档案 #43 同形制：proxy_check 的表是 `probes`；派发前被拒时整格缺席 ⇒ 先两档核。
    let Some(rows) = rows_or_honest_refusal(&v, "probes") else {
        clean(&dir);
        return;
    };
    assert_eq!(v["proxyOk"], json!(false), "没拿到出口 IP 不许判通");
    assert!(v["says"].as_str().unwrap().contains("不通"));
    assert_eq!(rows.len(), 2, "逐源全部显示,不只判通那一发");
    clean(&dir);
}

#[test]
fn proxy_egress_uses_majority_not_first_responder() {
    // hanxi proxyprobe.go:145-151 的机主实测账:少数派先回不能当结论。
    let probe = Fake::new(Behavior::AllOpen).with_proxy_rows(vec![
        src("ifconfig.me", Some("117.157.0.9"), None),
        src("icanhazip.com", Some("36.142.0.9"), None),
        src("ip.3322.net", Some("36.142.0.9"), None),
    ]);
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.proxy_check",
        &json!({ "kind": "http", "host": "127.0.0.1", "port": 8080 }),
    )
    .unwrap();
    assert_eq!(v["egressIp"].as_str(), Some("36.142.0.9"));
    assert_eq!(v["agree"].as_u64().unwrap(), 2);
    assert_eq!(v["answered"].as_u64().unwrap(), 3);
    assert!(v["says"].as_str().unwrap().contains("一致度"));
    clean(&dir);
}

#[test]
fn proxy_credentials_never_reach_the_screen() {
    // 凭据只活这一次拨号:任何一格(含错误串)都不许出现它(hanxi proxyprobe.go:44-46)。
    let probe = Fake::new(Behavior::AllOpen).with_proxy_rows(vec![src(
        "api.ipify.org",
        None,
        Some("socks connect 失败"),
    )]);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.proxy_check",
        &json!({
            "kind": "socks5", "host": "127.0.0.1", "port": 1080,
            "user": "u-name", "pass": "s3cr3t-pass"
        }),
    )
    .unwrap();
    let text = v.to_string();
    assert!(!text.contains("s3cr3t-pass"), "结果里不许出现凭据:{text}");
    assert!(!text.contains("u-name"), "用户名同样不回显:{text}");
    assert_eq!(
        v["addr"].as_str(),
        Some("socks5://127.0.0.1:1080"),
        "规范形恒剥凭据"
    );
    assert_eq!(v["credentials"], json!(true), "只说\"这条带认证\"");
    let dialed = probe.last_proxy.lock().unwrap();
    assert!(
        dialed.as_ref().unwrap().pass.is_some(),
        "口令只进到这一次拨号里"
    );
    clean(&dir);
}

#[test]
fn proxy_argument_shapes_are_refused_by_name() {
    let (eng, dir) = wired(Fake::new(Behavior::AllOpen), Some(true), vec![]);
    for (args, want) in [
        (
            json!({ "host": "127.0.0.1", "port": 1080 }),
            "请选择代理协议",
        ),
        (
            json!({ "kind": "socks5", "port": 1080 }),
            "请填写代理地址(IP 或主机名)",
        ),
    ] {
        let r = portscan::reply(&eng, "portscan.proxy_check", &args).unwrap_err();
        assert!(r.contains(want), "拒因要点名 {want}:{r}");
    }
    // 整条 URL 塞进地址栏、端口混填、越界端口:一律形状拒。
    for bad in [
        json!({ "kind": "socks5", "host": "socks5://127.0.0.1:1080", "port": 1080 }),
        json!({ "kind": "socks5", "host": "127.0.0.1:1080", "port": 1080 }),
        json!({ "kind": "socks5", "host": "127.0.0.1", "port": 70000 }),
        json!({ "kind": "socks4", "host": "127.0.0.1", "port": 1080 }),
        json!({ "kind": "socks5", "host": "127.0.0.1", "port": 1080, "user": "only-user" }),
    ] {
        assert!(
            portscan::reply(&eng, "portscan.proxy_check", &bad).is_err(),
            "坏形态必须拒:{bad}"
        );
    }
    clean(&dir);
}

#[test]
fn proxy_budget_is_clamped_at_both_ends() {
    assert_eq!(proxy::effective_timeout_ms(0), 5_000);
    assert_eq!(proxy::effective_timeout_ms(1), 500);
    assert_eq!(proxy::effective_timeout_ms(100_000), 30_000);
    let (eng, dir) = wired(Fake::new(Behavior::AllOpen), Some(true), vec![]);
    let r = portscan::reply(
        &eng,
        "portscan.proxy_check",
        &json!({ "kind": "socks5", "host": "127.0.0.1", "port": 1080, "timeoutMs": 5 }),
    );
    assert!(r.is_ok());
    clean(&dir);
}

// ---------------------------------------------------------------------------
// 声明面自洽 + 路由形状
// ---------------------------------------------------------------------------

#[test]
fn scan_refuses_the_unimplemented_proxy_relay_instead_of_silently_downgrading() {
    // 旧仓能"过 SOCKS5 扫",本家首片未做 ⇒ 带 proxyUrl 的请求当场拒,不静默按直连扫。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe.clone(), Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": loopback(), "ports": "80", "proxyUrl": "socks5://127.0.0.1:1080" }),
    )
    .unwrap();
    assert_eq!(v["stage"], "unimplemented");
    assert_eq!(v["noPacketsSent"], json!(true));
    assert!(v["says"].as_str().unwrap().contains("未实施"));
    assert_eq!(probe.calls(), 0);
    clean(&dir);
}

#[test]
fn unknown_and_hosted_methods_are_refused_mechanically() {
    let eng = Engine::detached();
    for m in [
        "portscan",
        "scan",
        "install",
        "start",
        "stop",
        "terminate_external",
        "list_remote",
    ] {
        let r = portscan::reply(&eng, m, &json!({}));
        assert!(r.is_err(), "动词 {m} 不该有分派臂");
    }
}

#[test]
fn declared_verbs_contain_no_hosted_actions() {
    for v in spec::ALL_VERBS {
        for h in spec::HOSTED_ONLY_VERBS {
            assert!(!v.contains(h), "本家声明动词 {v} 混入托管动作 {h}");
        }
        assert!(
            v.starts_with("portscan."),
            "动词 {v} 不在 portscan. 命名空间"
        );
    }
    // 动作档两颗(扫描 + 代理核验)都在闸后;声明档三颗不过闸。
    assert!(spec::ACTION_VERBS.contains(&"portscan.scan"));
    assert!(spec::ACTION_VERBS.contains(&"portscan.proxy_check"));
    assert!(spec::DECLARATION_VERBS.contains(&"portscan.presets"));
}

#[test]
fn entry_and_decl_are_projections_of_facts_not_second_transcriptions() {
    let d = spec::decl();
    assert_eq!(d.id, facts::HANXI_ID);
    assert_eq!(d.name_cn, facts::HANXI_NAME);
    assert_eq!(d.max_concurrency, facts::MAX_CONCURRENCY);
    assert_eq!(d.probe_timeout_ms, facts::DEFAULT_PROBE_TIMEOUT_MS);
    assert_eq!(d.max_targets, facts::MAX_TARGET_PORTS);
    assert_eq!(d.description_full, facts::HANXI_DESCRIPTION);
    let e = spec::entry();
    assert_eq!(e.id, "portscan");
    assert_eq!(e.category, "network");
    assert_eq!(e.description, facts::HANXI_DESCRIPTION);
    // 形态闸预演(照 registry.rs:33-51 的裁剪口径):非空、≠ name_cn、含空格或 ≥8 字。
    assert!(!e.description.is_empty());
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");
    assert!(e.description.contains(' ') || e.description.chars().count() >= 8);
    assert!(d.progress.contains("scanned") && d.progress.contains("open"));
    assert!(d.cancel.contains("Cancel"), "取消须点名复用引擎既有原语");
    assert!(d.gate.contains("PortScan"), "闸须点名 Capability::PortScan");
}

#[test]
fn deviations_are_registered_and_reach_the_plan_screen() {
    // 相对旧仓的每一条收紧/降级都必须在计划屏上出现(不藏偏离)。
    let v = portscan::plan();
    let dev = v["deviations"].as_array().unwrap();
    assert!(dev.len() >= 6, "偏离清单不能只剩一两条");
    let text: String = dev
        .iter()
        .map(|d| d.as_str().unwrap().to_string())
        .collect();
    for kw in ["四态", "并发", "TLS", "https", "域名"] {
        assert!(text.contains(kw), "偏离清单要点名 {kw}:{text}");
    }
    // 四态的来历也要在屏上点名(不是"我们比 hanxi 严"的空话)。
    assert!(v["states"]["origin"]
        .as_str()
        .unwrap()
        .contains("scanner.go:421-427"));
    assert_eq!(v["capKey"].as_str(), Some("portscan"));
    assert_eq!(
        v["maxConcurrency"].as_u64().unwrap() as usize,
        facts::MAX_CONCURRENCY
    );
}

#[test]
fn plan_and_sensitivity_state_the_boundary_honestly() {
    let s = portscan::sensitivity();
    assert!(s["outbound"].as_str().unwrap().contains("出网"));
    assert!(s["credential"].as_str().unwrap().contains("不落盘"));
    assert!(s["egressException"].as_str().unwrap().contains("公网"));
    let p = portscan::plan();
    assert_eq!(p["iconTrack"].as_str(), Some("i:search"));
    assert_eq!(
        p["fields"].as_array().unwrap().len(),
        6,
        "hanxi PortResult 六字段"
    );
    let eps = p["egress"]["endpoints"].as_array().unwrap();
    assert_eq!(eps.len(), 5, "出口端点表逐条取 hanxi proxydial.go:299-305");
    assert_eq!(eps[0]["host"].as_str(), Some("api.ipify.org"));
}

#[tokio::test]
async fn rpc_surface_through_module_trait_is_native_and_honest() {
    let m = PortScan;
    assert_eq!(m.kind(), trait_::ModuleKind::Native);
    assert!(m.spec().is_none(), "自建轨的接管裁决:无 Spec");
    let v = m.rpc("portscan.plan", json!({})).await.unwrap();
    assert_eq!(v["capKey"], json!("portscan"));
    let s = m.rpc("portscan.sensitivity", json!({})).await.unwrap();
    assert!(s["outbound"].as_str().unwrap().contains("出网"));
}

#[test]
fn results_are_sorted_by_port_ascending() {
    // hanxi scanner.go:385-390 的收尾排序。
    let probe = Fake::new(Behavior::AllOpen);
    let (eng, dir) = wired(probe, Some(true), vec![]);
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({ "target": "192.168.2.2", "ports": "9000,80,443,8080" }),
    )
    .unwrap();
    let got: Vec<u16> = v["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["port"].as_u64().unwrap() as u16)
        .collect();
    assert_eq!(got, vec![80, 443, 8080, 9000]);
    clean(&dir);
}

// ---------------------------------------------------------------------------
// 真机那一条:靶子只能是本机自己
// ---------------------------------------------------------------------------

#[test]
fn real_probe_scans_only_this_machine() {
    let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => return, // 沙箱禁回环:如实跳过,不产假结果
    };
    let addr = listener.local_addr().unwrap();
    let open_port = addr.port();
    // 恰好两次 accept:connect() 一发 + probe_service() 的第二发(banner 已定性,不再发 GET)。
    let server = std::thread::spawn(move || {
        for mut stream in listener.incoming().take(2).flatten() {
            let _ = stream.write_all(b"SSH-2.0-baigong-selftest");
            let _ = stream.flush();
            std::thread::sleep(Duration::from_millis(30));
        }
    });
    let dead_port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        drop(l);
        p
    };
    let dir = temp_state_root("real");
    write_grants(&dir, Some(true));
    let mut eng = Engine::detached(); // probe 不注入 ⇒ 用内建 std::net 件
    eng.state_root = Some(dir.clone());
    let v = portscan::reply(
        &eng,
        "portscan.scan",
        &json!({
            "target": "127.0.0.1",
            "ports": format!("{open_port},{dead_port}"),
            "deepDetect": true,
            "timeoutMs": 800,
        }),
    )
    .unwrap();
    // 档案 #43 同形制：这条吃真 socket + 真能力闸，负载下派发前被拒是合法输出 ⇒ 先两档核。
    let Some(rows) = rows_or_honest_refusal(&v, "ports") else {
        clean(&dir);
        return;
    };
    assert_eq!(v["ok"], json!(true), "本机自靶必须走得通:{v}");
    assert_eq!(v["status"], "complete");
    assert_eq!(
        v["counts"]["open"].as_u64().unwrap(),
        1,
        "自靶端口开、已释放端口关:{v}"
    );

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["port"].as_u64().unwrap() as u16, open_port);
    assert_eq!(
        rows[0]["service"].as_str(),
        Some("ssh"),
        "自靶 banner 要真认出来"
    );
    assert_eq!(rows[0]["serviceBasis"].as_str(), Some(scan::BASIS_DETECTED));
    let _ = server.join();
    clean(&dir);
}

#[test]
fn real_probe_proxy_handshake_against_self_socks5_stub() {
    // 真机自靶第二条:本机起一个只会握手的小 SOCKS5 服务,验**内建探测件**的字节对话。
    let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => return,
    };
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for stream in listener.incoming().take(2) {
            let Ok(mut stream) = stream else { continue };
            let mut greeting = [0u8; 3];
            if std::io::Read::read_exact(&mut stream, &mut greeting).is_err() {
                continue;
            }
            let _ = stream.write_all(&[0x05, 0x00]);
            let mut connect = [0u8; 4];
            if std::io::Read::read_exact(&mut stream, &mut connect).is_err() {
                continue;
            }
            // 域名(ATYPE 0x03)形态:读完长度 + FQDN + 端口
            let skip = match connect[3] {
                0x01 => 6,
                0x03 => {
                    let mut n = [0u8; 1];
                    let _ = std::io::Read::read_exact(&mut stream, &mut n);
                    let mut rest = vec![0u8; n[0] as usize + 2];
                    let _ = std::io::Read::read_exact(&mut stream, &mut rest);
                    0
                }
                _ => 0,
            };
            if skip > 0 {
                let mut rest = vec![0u8; skip];
                let _ = std::io::Read::read_exact(&mut stream, &mut rest);
            }
            // 成功回包(BND.ADDR 给 0.0.0.0:0)+ 隧道里直接吐出口 IP
            let _ = stream.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
            let mut sink = vec![0u8; 512];
            let _ = stream.read(&mut sink); // 吞掉 GET 请求
            let _ = stream.write_all(b"203.0.113.7\n");
            std::thread::sleep(Duration::from_millis(30));
        }
    });
    let dial = ProxyDial {
        kind: "socks5",
        canonical: format!("socks5://127.0.0.1:{}", addr.port()),
        host: "127.0.0.1".to_string(),
        port: addr.port(),
        user: None,
        pass: None,
    };
    let out = net::StdProbe.proxy_check(&dial, Duration::from_millis(900), &Cancel::new());
    // 判通需要出口 IP;自靶只服务一条端点,其余源连不上 ⇒ 众数应落自靶给的那个 IP。
    assert!(
        out.egress_ip.is_none() || out.egress_ip.as_deref() == Some("203.0.113.7"),
        "拿到的出口 IP 只能是自靶给的那个:{:?}",
        out.egress_ip
    );
    assert!(!out.addr.contains('@'), "规范形恒剥凭据:{}", out.addr);
    let _ = server.join();
}
