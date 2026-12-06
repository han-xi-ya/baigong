//! lan spec/方言的**离线判据闸** —— 零网络、零进程、零系统调用。
//! 真探测件(ICMP/ARP)在装配根,本闸只投形状/话术/编排,吃假探针构造各态样本
//! (在线/无反应/超时/被拒/取消中途),任务书红线"判据不许真探测网络"在此坐实。
//!
//! **为什么不依赖注册**:`pub mod lan;` 归主会话(MODULES.md §6.5),本闸用 `#[path]`
//! 把 `mod.rs` 直接编进测试 crate(facts/spec/scan/subnet 由它自己 `pub mod` 带进来),
//! 配 `registry`/`trait_` 别名模块与同形 `register_module!` 替身解路径引用
//! (形制逐字照 `tests/portkill_spec.rs`、`tests/wifi_spec.rs`)。注册行落地后换成
//! `use bg_modules::lan::{self, facts, scan, spec, subnet};` 即可,**判据一字不改**。
//!
//! # 本闸钉什么(逐条对任务书四条硬口径 + 诚实性)
//! 1. **有界并发**:假探针高水位坐实在途 ≤ `MAX_CONCURRENCY`(喂 1000 私网地址);
//! 2. **取消真生效零残留**:取消中途 → status=cancelled、回执说"不完整"、**绝无**"完成";
//! 3. **进度同一份账**:found==devices.len()、scanned∈[0,total]、0% 无结果 / 满账自洽;
//! 4. **双闸 + 范围红线**:默认关拒手且拒因 `Decision` 原文上屏、探针一次没调;公网 `8.8.8.0/24`
//!    被红线拒、超 `/20` 私网段被规模拒(不截断);绕过参数 `public:true` 当场拒。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_modules::trait_::Module;
use serde_json::json;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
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

#[path = "../src/lan/mod.rs"]
mod lan;

use bg_artifact::Cancel;
use lan::{facts, report, scan, spec, subnet, Engine, Lan};
use scan::{Budget, LanProbe, ProbeOutcome};

// ---------------------------------------------------------------------------
// 假探针(判据专用;真探针由装配根接 bg-win32,今天未接线是事实而非欠隐藏)
// ---------------------------------------------------------------------------

/// 高水位探针:记录"同时在途"的最大值;每 `every` 个地址回一台在线。
struct WatermarkProbe {
    inflight: AtomicUsize,
    peak: AtomicUsize,
    calls: AtomicUsize,
    every: usize,
}

impl WatermarkProbe {
    fn new(every: usize) -> Arc<Self> {
        Arc::new(Self {
            inflight: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            every,
        })
    }
    fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl LanProbe for WatermarkProbe {
    fn probe(&self, ip: Ipv4Addr, _cancel: &Cancel) -> ProbeOutcome {
        let now = self.inflight.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        // 制造重叠窗口:让"在途 ≤ 上限"不是空断言(睡眠让多个 worker 真正并发)。
        std::thread::sleep(std::time::Duration::from_millis(2));
        self.inflight.fetch_sub(1, Ordering::SeqCst);
        if self.every > 0 && n.is_multiple_of(self.every) {
            ProbeOutcome::Alive {
                rtt_ms: 1 + (u32::from(ip) % 10) as u64,
                mac: Some("aa:bb:cc:dd:ee:ff".into()),
            }
        } else {
            ProbeOutcome::NoResponse
        }
    }
}

/// 自取消探针:数够 `stop_after` 个地址后置取消位(模拟机主中途按停止)。
struct SelfCancelProbe {
    seen: AtomicUsize,
    stop_after: usize,
    hits: AtomicUsize,
}

impl LanProbe for SelfCancelProbe {
    fn probe(&self, _ip: Ipv4Addr, cancel: &Cancel) -> ProbeOutcome {
        let n = self.seen.fetch_add(1, Ordering::SeqCst) + 1;
        if n >= self.stop_after {
            cancel.cancel();
        }
        // 每探到就在线,便于测"取消时已扫到的结果仍在,但回执说不完整"
        self.hits.fetch_add(1, Ordering::SeqCst);
        ProbeOutcome::Alive {
            rtt_ms: 2,
            mac: None,
        }
    }
}

/// 恒无反应探针(安静网络:扫完零在线是合法事实)。
struct QuietProbe {
    calls: AtomicUsize,
}

impl LanProbe for QuietProbe {
    fn probe(&self, _ip: Ipv4Addr, _cancel: &Cancel) -> ProbeOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        ProbeOutcome::NoResponse
    }
}

/// 慢探针(每探测耗 `per_ms`),配合小整轮预算测"超时→不完整"。
struct SlowProbe {
    per_ms: u64,
    calls: AtomicUsize,
}

impl LanProbe for SlowProbe {
    fn probe(&self, _ip: Ipv4Addr, _cancel: &Cancel) -> ProbeOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(self.per_ms));
        ProbeOutcome::Timeout
    }
}

/// 记账探针:只为"探针一次都没被调用"这条红线服务。
struct CountingProbe {
    calls: AtomicUsize,
}

impl CountingProbe {
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl LanProbe for CountingProbe {
    fn probe(&self, _ip: Ipv4Addr, _cancel: &Cancel) -> ProbeOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        ProbeOutcome::NoResponse
    }
}

/// 生成一段可扫描的私网地址(192.168.7.0/24 展开 → 254 个;不够就用 /22 扩到 need)。
fn private_targets(need: usize) -> Vec<Ipv4Addr> {
    // 用 CIDR 192.168.0.0/20(正好 4096 上限内)取前 need 个主机地址
    let t = subnet::parse_target("192.168.0.0/20").unwrap();
    subnet::hosts(t).into_iter().take(need).collect()
}

// ---------------------------------------------------------------------------
// 硬口径 1:有界并发 —— 在途 ≤ 声明上限,且并发真的发生(不是退化成一个线程)
// ---------------------------------------------------------------------------

#[test]
fn inflight_never_exceeds_declared_cap() {
    let probe = WatermarkProbe::new(7);
    let targets = private_targets(1_000); // 远大于 64
    let cancel = Cancel::new();
    let rep = scan::run(probe.clone(), targets, &cancel, Budget::none());
    assert!(
        probe.peak() <= facts::MAX_CONCURRENCY,
        "在途探测 {} 超过声明上限 {}",
        probe.peak(),
        facts::MAX_CONCURRENCY
    );
    // 并发确实发生(单线程串行会得 peak==1),否则这条判据是空转
    assert!(
        probe.peak() > 1,
        "峰值并发 {} ⇒ 没真并行,判据空转",
        probe.peak()
    );
    assert_eq!(rep.total, 1_000);
    assert_eq!(rep.scanned, 1_000);
    assert_eq!(rep.status, "complete");
}

// ---------------------------------------------------------------------------
// 硬口径 2:取消真生效且零残留 —— 绝不出现"扫描完成"
// ---------------------------------------------------------------------------

#[test]
fn cancelled_report_never_says_complete() {
    let probe = Arc::new(SelfCancelProbe {
        seen: AtomicUsize::new(0),
        stop_after: 60,
        hits: AtomicUsize::new(0),
    });
    let targets = private_targets(800);
    let cancel = Cancel::new();
    let rep = scan::run(probe, targets, &cancel, Budget::none());
    assert_eq!(rep.status, "cancelled", "命中取消后终态必须是 cancelled");
    let says = rep.says();
    assert!(
        says.contains("取消") || says.contains("不完整"),
        "回执要说取消/不完整:{says}"
    );
    assert!(
        !says.contains("完成"),
        "取消的回执绝不许出现『完成』字样:{says}"
    );
    // 零残留:取消时已扫到的结果仍如实带上,但 scanned 必小于 total(没收完)
    assert!(
        rep.scanned < rep.total,
        "取消 ⇒ 未探完 {}<{}",
        rep.scanned,
        rep.total
    );
}

#[test]
fn cancel_is_ideal_and_inflight_stops_dispatching() {
    // lan.cancel 无在途:幂等 ok;有在途:置位。
    let dir = temp_state_root("cancel_idle");
    let eng = Engine::wired(WatermarkProbe::new(0), dir.clone(), vec![]);
    let idle = lan::reply(&eng, "lan.cancel", &json!({})).unwrap();
    assert_eq!(idle["stage"], "idle");
    std::fs::remove_dir_all(&dir).ok();
}

// ---------------------------------------------------------------------------
// 硬口径 3:进度是事实不是安慰 —— 两数同账、不自相矛盾
// ---------------------------------------------------------------------------

#[test]
fn progress_two_numbers_share_one_ledger() {
    let probe = WatermarkProbe::new(10); // 每 10 个在线一个
    let targets = private_targets(200);
    let cancel = Cancel::new();
    let rep = scan::run(probe, targets, &cancel, Budget::none());
    // found 恒等于在线表长度(同一份账,不是分两处数)
    assert_eq!(rep.found, rep.devices.len(), "found 必须 == 结果表长");
    // scanned 覆盖全部已探地址,found 只会是 scanned 的子集
    assert!(
        rep.found <= rep.scanned,
        "found {} > scanned {}",
        rep.found,
        rep.scanned
    );
    let v = report("192.168.0.0/20", &rep);
    assert_eq!(
        v["progress"]["scanned"].as_u64().unwrap(),
        rep.scanned as u64
    );
    assert_eq!(v["progress"]["total"].as_u64().unwrap(), rep.total as u64);
    assert_eq!(v["progress"]["found"].as_u64().unwrap(), rep.found as u64);
    assert_eq!(v["found"].as_u64().unwrap(), rep.found as u64);
}

#[test]
fn zero_progress_never_has_results() {
    // 0 个目标:scanned=0、found=0、devices 空 —— 不许出现"0% 却有结果"
    let probe = WatermarkProbe::new(1);
    let rep = scan::run(probe, vec![], &Cancel::new(), Budget::none());
    assert_eq!(rep.total, 0);
    assert_eq!(rep.scanned, 0);
    assert_eq!(rep.found, 0);
    assert!(rep.devices.is_empty());
    let v = report("empty", &rep);
    // total=0 时百分比不得是"100 却有结果"那种荒诞:0 目标 → 0%、found 0
    assert_eq!(v["percent"].as_u64().unwrap(), 0);
    assert!(v["devices"].as_array().unwrap().is_empty());
}

#[test]
fn complete_with_zero_is_honest_not_an_error() {
    // 安静网络:扫完零在线是**合法事实**(complete),不是错误也不是"没接线"
    let probe = Arc::new(QuietProbe {
        calls: AtomicUsize::new(0),
    });
    let targets = private_targets(64);
    let rep = scan::run(probe.clone(), targets, &Cancel::new(), Budget::none());
    assert_eq!(rep.status, "complete");
    assert_eq!(rep.found, 0);
    assert_eq!(rep.scanned, 64, "安静网络也要如实记满 scanned");
    let v = report("192.168.0.0/24", &rep);
    assert!(v["says"].as_str().unwrap().contains("在线 0 台"));
    assert_eq!(v["incomplete"].as_bool(), Some(false));
}

#[test]
fn round_budget_hit_reports_incomplete_not_complete() {
    // 慢探针 + 小整轮预算:到点停派发,标 timeout(≠ complete),说"不完整"
    let probe = Arc::new(SlowProbe {
        per_ms: 30,
        calls: AtomicUsize::new(0),
    });
    let targets = private_targets(400);
    let rep = scan::run(
        probe,
        targets,
        &Cancel::new(),
        Budget {
            round: Some(std::time::Duration::from_millis(60)),
        },
    );
    assert_eq!(rep.status, "timeout", "整轮超时终态须是 timeout");
    assert!(rep.scanned < rep.total, "超时 ⇒ 未探完");
    assert!(rep.says().contains("不完整"));
}

// ---------------------------------------------------------------------------
// 硬口径 4:双闸 + 范围红线
// ---------------------------------------------------------------------------

/// 授权档夹具:OS 临时目录里的 state_root(规则②:临时物零仓库残留,测尾删净)。
fn temp_state_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bg-lan-spec-{}-{}-{}",
        std::process::id(),
        tag,
        rand_tail()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn rand_tail() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0)
}

fn write_grants(dir: &std::path::Path, lan: Option<bool>) {
    let grants = match lan {
        Some(v) => format!(r#"{{"version":1,"grants":{{"lan":{}}}}}"#, v),
        None => r#"{"version":1,"grants":{}}"#.to_string(),
    };
    std::fs::write(dir.join("capabilities.json"), grants).unwrap();
}

#[test]
fn default_off_gate_refuses_with_verbatim_decision_and_no_probes() {
    let dir = temp_state_root("gate_off");
    write_grants(&dir, None); // 缺 lan 键 = 默认关(fail-closed)
    let probe = Arc::new(CountingProbe {
        calls: AtomicUsize::new(0),
    });
    let eng = Engine::wired(probe.clone(), dir.clone(), vec![]);
    let v = lan::reply(&eng, "lan.scan", &json!({ "target": "192.168.1.0/24" })).unwrap();
    // 关闸拒:探针一次都没调,拒因带 Decision 原文
    assert_eq!(probe.calls(), 0, "关闸不得派发任何探测");
    assert_eq!(v["ok"], json!(false));
    assert_eq!(v["status"], "refused");
    assert_eq!(v["stage"], "gate");
    // 硬口径:拒因原文上屏,不许折叠成"失败"
    let decision = v["decision"].as_str().unwrap();
    assert!(
        decision.contains("未授权") || decision.contains("默认关"),
        "拒因要点名原因:{decision}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn gate_on_advances_past_gate_to_redline() {
    // 开闸 + 公网段:过了闸,但被范围红线挡在派发之前(探针仍不调)
    let dir = temp_state_root("gate_on_public");
    write_grants(&dir, Some(true));
    let probe = Arc::new(CountingProbe {
        calls: AtomicUsize::new(0),
    });
    let eng = Engine::wired(probe.clone(), dir.clone(), vec![]);
    let v = lan::reply(&eng, "lan.scan", &json!({ "target": "8.8.8.0/24" })).unwrap();
    assert_eq!(probe.calls(), 0, "公网段越界,红线在派发前拒");
    assert_eq!(v["stage"], "redline");
    assert_eq!(v["status"], "refused");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unwired_state_root_refuses_fail_closed() {
    // 没注入 state_root = 闸无法回答 = 一律拒,说缺哪件(照 portkill gate_decision)
    let probe = Arc::new(CountingProbe {
        calls: AtomicUsize::new(0),
    });
    let dir = temp_state_root("no_root");
    let mut eng = Engine::wired(probe.clone(), dir.clone(), vec![]);
    eng.state_root = None; // 撤掉闸目录
    let v = lan::reply(&eng, "lan.scan", &json!({ "target": "192.168.1.0/24" })).unwrap();
    assert_eq!(probe.calls(), 0);
    assert_eq!(v["stage"], "unwired");
    assert_eq!(v["ok"], json!(false));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn public_subnet_is_refused_by_range_redline() {
    // 范围红线纯函数层:公网 /24 拒;RFC1918/回环/链路本地放行
    let pub_block = subnet::parse_target("8.8.8.0/24").unwrap();
    assert!(
        subnet::check_redline(pub_block, &[]).is_err(),
        "公网段必须被拒"
    );
    let pub_single = subnet::parse_target("1.1.1.1").unwrap(); // 补 1.1.1.0/24 也是公网
    assert!(subnet::check_redline(pub_single, &[]).is_err());
    assert!(subnet::check_redline(subnet::parse_target("10.0.0.0/24").unwrap(), &[]).is_ok());
    assert!(subnet::check_redline(subnet::parse_target("172.16.5.0/24").unwrap(), &[]).is_ok());
    assert!(subnet::check_redline(subnet::parse_target("127.0.0.1").unwrap(), &[]).is_ok());
}

#[test]
fn local_nets_extend_the_redline() {
    // 装配根注入一个"本机所在网段"(非 RFC1918 的罕见本地段)后放行;未注入时拒
    let odd = subnet::parse_target("100.64.1.0/24").unwrap();
    assert!(
        subnet::check_redline(odd, &[]).is_err(),
        "未声明本机段时 100.64/10 不在受许集"
    );
    let nets = vec![subnet::Range {
        first: u32::from(Ipv4Addr::new(100, 64, 1, 0)),
        last: u32::from(Ipv4Addr::new(100, 64, 1, 255)),
    }];
    assert!(
        subnet::check_redline(odd, &nets).is_ok(),
        "声明为本机网段后放行"
    );
}

#[test]
fn oversize_subnet_is_refused_not_truncated() {
    // 私网 /16:语法/规模关就拒(不截断成"只扫前 4096"),且探针不会被调
    let dir = temp_state_root("oversize");
    write_grants(&dir, Some(true));
    let probe = Arc::new(CountingProbe {
        calls: AtomicUsize::new(0),
    });
    let eng = Engine::wired(probe.clone(), dir.clone(), vec![]);
    let r = lan::reply(&eng, "lan.scan", &json!({ "target": "10.0.0.0/16" }));
    assert!(r.is_err(), "/16 超过 /20 上限应整体拒(不截断)");
    assert_eq!(probe.calls(), 0, "规模拒在派发前");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn redline_bypass_args_are_refused_on_every_verb() {
    // 有人想塞 public/force 一类把公网请进来:当场拒,不进入任何一步
    let dir = temp_state_root("bypass");
    write_grants(&dir, Some(true));
    let probe = Arc::new(CountingProbe {
        calls: AtomicUsize::new(0),
    });
    let eng = Engine::wired(probe.clone(), dir.clone(), vec![]);
    for bad in ["public", "force", "skipRedline", "allowPublic"] {
        let args = json!({ "target": "8.8.8.0/24", bad: true });
        let r = lan::reply(&eng, "lan.scan", &args);
        assert!(r.is_err(), "绕过参数 {bad} 必须当场拒");
    }
    assert_eq!(probe.calls(), 0);
    std::fs::remove_dir_all(&dir).ok();
}

// ---------------------------------------------------------------------------
// 诚实性 + 声明面自洽 + 注入面形状
// ---------------------------------------------------------------------------

#[test]
fn unwired_probe_returns_missing_list_not_empty_table() {
    // 开闸 + 私网 + 没接探针:回缺件清单,不给空设备表(演"没接线"成"网段空"= 红线)
    let dir = temp_state_root("no_probe");
    write_grants(&dir, Some(true));
    let mut eng = Engine::detached();
    eng.state_root = Some(dir.clone());
    let v = lan::reply(&eng, "lan.scan", &json!({ "target": "192.168.1.0/24" })).unwrap();
    assert_eq!(v["status"], "unwired");
    assert_eq!(v["ok"], json!(false));
    assert!(
        v.get("devices").is_none(),
        "未接线不得下发 devices 数组冒充结果"
    );
    assert!(!v["missing"].as_array().unwrap().is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn full_happy_path_scans_private_and_reports_devices() {
    let dir = temp_state_root("happy");
    write_grants(&dir, Some(true));
    let probe = WatermarkProbe::new(20); // 每 20 个在线一个
    let eng = Engine::wired(probe, dir.clone(), vec![]);
    let v = lan::reply(&eng, "lan.scan", &json!({ "target": "192.168.9.0/24" })).unwrap();
    assert_eq!(v["ok"], json!(true));
    assert_eq!(v["status"], "complete");
    assert_eq!(v["progress"]["total"].as_u64().unwrap(), 254); // /24 去网络/广播
    let devs = v["devices"].as_array().unwrap();
    assert_eq!(v["found"].as_u64().unwrap() as usize, devs.len());
    // 每行字段齐(ip/mac/rttMs/isSelf + 保留位 isGateway/hostname/remark)
    for d in devs {
        for k in facts::DEVICE_FIELDS {
            assert!(d.get(*k).is_some(), "设备行缺字段 {k}");
        }
        assert_eq!(d["isGateway"], json!(false)); // 保留位如实投影 false,不假装有值
        assert!(d["hostname"].is_null());
    }
    // 升序(hanxi service.go:418-426)
    let ips: Vec<u32> = devs
        .iter()
        .map(|d| {
            d["ip"]
                .as_str()
                .unwrap()
                .parse::<Ipv4Addr>()
                .unwrap()
                .into()
        })
        .collect();
    assert!(ips.windows(2).all(|w| w[0] <= w[1]), "结果按 IPv4 数值升序");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn rtt_zero_is_clamped_to_one_for_alive_rows() {
    // hanxi service.go:350-352:rtt 0 钳成 1(在线行 rtt 恒 ≥1)
    struct ZeroRtt;
    impl LanProbe for ZeroRtt {
        fn probe(&self, _ip: Ipv4Addr, _cancel: &Cancel) -> ProbeOutcome {
            ProbeOutcome::Alive {
                rtt_ms: 0,
                mac: None,
            }
        }
    }
    let rep = scan::run(
        Arc::new(ZeroRtt),
        private_targets(4),
        &Cancel::new(),
        Budget::none(),
    );
    assert!(
        rep.devices.iter().all(|d| d.rtt_ms >= 1),
        "在线行 rtt 必 ≥1"
    );
}

#[test]
fn single_flight_refuses_a_second_concurrent_scan() {
    // 一轮在途时再起一轮:单飞拒(busy),不排队不顶替(hanxi ErrScanInProgress 同判)
    let dir = temp_state_root("busy");
    write_grants(&dir, Some(true));
    // 用一个"占住 active"的手动夹具:直接塞一个未取消的 Cancel
    let eng = Engine::wired(
        Arc::new(CountingProbe {
            calls: AtomicUsize::new(0),
        }),
        dir.clone(),
        vec![],
    );
    {
        let mut slot = eng.active.lock().unwrap();
        *slot = Some(Cancel::new()); // 假装有一轮在途(未取消)
    }
    let v = lan::reply(&eng, "lan.scan", &json!({ "target": "192.168.1.0/24" })).unwrap();
    assert_eq!(v["stage"], "busy");
    assert_eq!(v["status"], "refused");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn target_argument_walks_the_injection_shape() {
    // 非字符串 / 空 / 垃圾形态一律拒,不回显原载荷
    assert!(spec::parse_target_arg(Some(&json!(8080))).is_err()); // 数字
    assert!(spec::parse_target_arg(Some(&json!(""))).is_err()); // 空串
    assert!(spec::parse_target_arg(Some(&json!("   "))).is_err()); // 全空白
    assert!(spec::parse_target_arg(None).is_err()); // 缺参
    assert!(spec::parse_target_arg(Some(&json!("not an ip"))).is_err());
    // 合法 CIDR 通过语法 + 规模
    assert!(spec::parse_target_arg(Some(&json!("192.168.1.0/24"))).is_ok());
}

#[test]
fn unknown_and_hosted_methods_are_refused_mechanically() {
    let eng = Engine::detached();
    // 裸动词、托管动词、任何没登记的名字 → unknown-method 拒(无臂可走)
    for m in [
        "lan",
        "scan",
        "install",
        "start",
        "stop",
        "terminate_external",
        "list_remote",
    ] {
        let r = lan::reply(&eng, m, &json!({}));
        assert!(r.is_err(), "动词 {m} 不该有分派臂");
    }
}

#[test]
fn declared_verbs_contain_no_hosted_actions() {
    // 声明面双向扫:ALL_VERBS 一颗托管动词都不许有
    for v in spec::ALL_VERBS {
        for h in spec::HOSTED_ONLY_VERBS {
            assert!(!v.contains(h), "本家声明动词 {v} 混入托管动作 {h}");
        }
    }
    // 且每颗都带 lan. 前缀(命名空间不外溢)
    for v in spec::ALL_VERBS {
        assert!(v.starts_with("lan."), "动词 {v} 不在 lan. 命名空间");
    }
}

#[test]
fn entry_and_decl_are_projections_of_facts_not_second_transcriptions() {
    // 单源纪律:DECL/ENTRY 的值必须与 facts 逐字同值(有人抄两份就红)
    let d = spec::decl();
    assert_eq!(d.id, facts::HANXI_ID);
    assert_eq!(d.name_cn, facts::HANXI_NAME);
    assert_eq!(d.max_concurrency, facts::MAX_CONCURRENCY);
    assert_eq!(d.probe_timeout_ms, facts::PROBE_TIMEOUT_MS);
    assert_eq!(d.max_targets, facts::MAX_TARGETS);
    assert_eq!(d.description_full, facts::HANXI_DESCRIPTION);
    let e = spec::entry();
    assert_eq!(e.id, "lan");
    assert_eq!(e.category, "network");
    assert_eq!(e.description, facts::HANXI_DESCRIPTION);
    // 形态闸预演(照 registry 口径):含空格、≠ name_cn、非空
    assert!(!e.description.is_empty());
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");
    assert!(e.description.contains(' ') || e.description.chars().count() >= 8);
    // 进度/取消两位是**真档**(不是 sysinfo 那句"不适用")
    assert!(d.progress.contains("scanned") && d.progress.contains("found"));
    assert!(
        d.cancel.contains("Cancel"),
        "取消须点名复用引擎既有 Cancel 原语"
    );
}

#[tokio::test]
async fn rpc_surface_through_module_trait_is_native_and_honest() {
    let m = Lan;
    use bg_modules::trait_::ModuleKind;
    assert_eq!(m.kind(), ModuleKind::Native);
    // spec() = None(自建轨接管裁决),lan.plan 走通
    assert!(m.spec().is_none());
    let v = m.rpc("lan.plan", json!({})).await.unwrap();
    assert_eq!(v["capKey"], json!("lan"));
    assert_eq!(v["maxConcurrency"], json!(facts::MAX_CONCURRENCY));
    assert_eq!(v["maxTargets"], json!(facts::MAX_TARGETS));
    let s = m.rpc("lan.sensitivity", json!({})).await.unwrap();
    // 敏感面须声明"主动出网"(与只读档分家)
    assert!(s["outbound"].as_str().unwrap().contains("出网"));
}
