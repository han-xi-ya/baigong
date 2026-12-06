//! portkill(查询档)spec/方言的**离线判据闸** —— 零网络、零进程、零系统调用
//! (引擎的真机只读实测在 `bg-win32/tests/nettab.rs`,本闸只投形状与话术)。
//!
//! **为什么不依赖注册**:`pub mod portkill;` 与依赖行归主会话(MODULES.md §6.5),
//! 本闸用 `#[path]` 把 `mod.rs` 直接编进测试 crate(facts/spec 由它自己 `pub mod` 带进来),
//! 配 `registry`/`trait_` 别名模块与同形 `register_module!` 替身解路径引用
//! (形制逐字照 `tests/quicklook_spec.rs`)。注册行落地后换成
//! `use bg_modules::portkill::{self, facts, spec};` 即可,**判据一字不改**。
//!
//! # 本闸钉什么(逐条对任务书验收项)
//! 1. **注入面**:端口参数白名单表驱动 —— `;`/反引号/换行/引号一律当场拒,且拒语不回显载荷;
//! 2. **执行面零声明**:声明动词 + 方法分派 + 三份下发 JSON 的**全文**扫执行话术词表
//!    (机械证据:`terminate`/`kill` 类方法名一律吃 unknown-method 拒);
//! 3. **两种事实不合并**:`vacant` / `partial`(空清单) / `unreadable`(Err 透传) /
//!    `unwired`(缺件)四态在屏上键值层面互不相同,谁也升格不成谁;
//! 4. **非管理员部分档**:denied 档行 = 名字在场 + 路径缺 + 话术说"占用在场、权限不够",
//!    绝不塌成"没人占用";
//! 5. **隐私**:下发 JSON 的字段表只含 imagePath 一个可带路径的键,而日志投影件
//!    (`safe_log_line`)不在方言的投影面里(路径"只上屏不入日志"的两通道分家声明在场);
//! 6. **(④ 档新增)执行二段式**:双闸先行且**关闸不发票不烧票**、令牌四态
//!    (ok/used/expired/unknown + 一经尝试不复还)、三指纹复核逐项点名、名单按实况再判、
//!    豁免参数当场拒、每次 execute 至多一个 pid、回执话术无谎报 —— 全表驱动,
//!    杀伤动作只经假接缝,判据零真杀(真机自靶三条实测在 `bg-win32/tests/nettab.rs`
//!    与本文件的 1s-TTL 真钟过期)。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_modules::trait_::Module;
use serde_json::{json, Value};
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

#[path = "../src/portkill/mod.rs"]
mod portkill;

use portkill::{
    facts, report, spec, Engine, OccupantView, OwnerView, PortKill, PortProbe, ReportView,
};

// ---------------------------------------------------------------------------
// 假探针(判据专用;真探针由装配根接 bg-win32,今天未接线是事实而非欠隐藏)
// ---------------------------------------------------------------------------

struct FixedProbe {
    outcome: Result<ReportView, String>,
}

impl PortProbe for FixedProbe {
    fn query(&self, _port: u16) -> Result<ReportView, String> {
        self.outcome.clone()
    }
}

fn owner_full(pid: u32, name: &str, path: &str) -> OwnerView {
    OwnerView {
        pid,
        tier: "full",
        name: Some(name.into()),
        image_path: Some(path.into()),
        started_at_ms: Some(1_700_000_000_000),
        tier_says: "",
    }
}

fn owner_denied(pid: u32, name: &str) -> OwnerView {
    OwnerView {
        pid,
        tier: "denied",
        name: Some(name.into()),
        image_path: None,
        started_at_ms: None,
        // 话术单源是 nettab::OwnerTier::Denied.says();假探针带同语义串,判据扫关键面。
        tier_says: "占用进程在场,但普通权限读不到它的镜像路径与启动时刻(其他用户或提权进程);基名已从进程快照回填",
    }
}

fn occ(proto: &'static str, owner: OwnerView) -> OccupantView {
    OccupantView {
        proto,
        family: "IPv4",
        local_ip: "127.0.0.1".into(),
        state: if proto == "TCP" { "LISTEN" } else { "—" },
        remote_ip: None,
        remote_port: None,
        owner,
    }
}

fn view(
    verdict: &'static str,
    occupants: Vec<OccupantView>,
    failed: Vec<(&'static str, String)>,
) -> ReportView {
    ReportView {
        verdict,
        occupants,
        failed_routes: failed,
        says: format!("verdict={verdict}"),
    }
}

fn wired(report: Result<ReportView, String>) -> Engine {
    Engine::with(Arc::new(FixedProbe { outcome: report }))
}

fn query(eng: &Engine, port: Value) -> Result<Value, String> {
    portkill::reply(eng, "port.query", &json!({ "port": port }))
}

// ---------------------------------------------------------------------------
// 1. 注入面:端口参数白名单(任务书点名:; / 反引号 / 换行 / 引号 一律拒)
// ---------------------------------------------------------------------------

#[test]
fn port_arg_whitelist_accepts_only_plain_port_numbers() {
    // 放行档:无小数的 JSON 整数与纯 ASCII 数字字符串,界内 1..=65535。
    let accepted = [
        (json!(1), 1u16),
        (json!(443), 443),
        (json!(65535), 65535),
        (json!("80"), 80),
        (json!("8080"), 8080),
    ];
    for (payload, want) in accepted {
        assert_eq!(
            spec::parse_port_arg(Some(&payload)),
            Ok(want),
            "应放行 {payload}"
        );
    }
}

#[test]
fn port_arg_metacharacters_are_refused_and_never_echoed() {
    let bad: Vec<Value> = vec![
        json!("80; Get-Process | Stop-Process"), // 分号 + 管道(旧仓 A 路脚本的注入语法)
        json!("80`x"),                           // 反引号(PS 子表达式)
        json!("80\n443"),                        // 换行
        json!("80\r\n"),                         // CRLF
        json!("\"443\""),                        // 引号
        json!("'80'"),                           // 单引号
        json!("80 && calc"),                     // 连接符
        json!(" 80"),                            // 前导空格
        json!("80 "),                            // 尾随空格
        json!("+80"),                            // 正号
        json!("-1"),                             // 负号(JSON 数与字符串两形都拒)
        json!("４４３"),                         // 全角数字(非 ASCII 白名单)
        json!("0"),                              // 越下界
        json!("65536"),                          // 越上界
        json!(0),
        json!(65536),
        json!(70000u64),
        json!("99999999999999999999999"), // 全数字但长度爆表 → 解析失败档,不 panic
        json!(80.0),                      // 浮点
        json!(true),
        json!(null),
        json!([80]),
        json!({"v": 80}),
    ];
    for payload in bad {
        let err = spec::parse_port_arg(Some(&payload))
            .expect_err(&format!("白名单漏放行: {payload}")[..]);
        // **拒语不回显载荷**:注入语法的每个元字符都不许出现在错误串里(它会进日志面)。
        for ch in [';', '`', '\n', '\r', '"', '\'', '&', '|'] {
            assert!(
                !err.contains(ch),
                "拒语回显了载荷字符 {ch:?}(载荷 {payload}):{err}"
            );
        }
    }
    // 缺参也拒(不默认成任何端口)。
    assert!(spec::parse_port_arg(None).is_err());
}

// ---------------------------------------------------------------------------
// 2. 执行面零声明:动词表 + 分派面 + 下发全文,三层各钉一刀
// ---------------------------------------------------------------------------

/// 执行话术词表(谎报族;"已结束/可以杀"是任务书点名档)。
/// **④ 档注**:裸 "kill"/"terminate" 已从本表移出 —— 二段式动词(kill.prepare/execute)
/// 是获批的正式命名空间;"存在 kill.* 通路"不等于"任何一档谎报结果"。
/// 谎报判据改钉在**回执话术层**(下方 kill 段的 says 表),而**查询通道**仍按最严口径:
/// port.query/port.sensitivity 的 payload 连 "kill" 字样都不许出现(见
/// `query_channel_stays_kill_free`)。
const EXEC_PHRASES: &[&str] = &[
    "已结束",
    "都结束了",
    "已全部结束",
    "已杀",
    "杀掉了",
    "可以杀",
    "能杀",
    "已释放",
    "查杀",
    "强杀",
    "终止",
    "needElevate",
    "isProtected",
    "KillProcess",
    "success",
];

fn walk_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                out.push(k.clone());
                walk_strings(val, out);
            }
        }
        Value::Array(arr) => {
            for e in arr {
                walk_strings(e, out);
            }
        }
        Value::String(s) => out.push(s.clone()),
        _ => {}
    }
}

#[test]
fn declared_verbs_contain_no_execute_or_hosted_action() {
    // 声明面:QUERY_VERBS 逐颗扫禁表(双向:禁表动词一颗都不许在,查询三颗都在)。
    for declared in spec::QUERY_VERBS {
        for forbidden in spec::FORBIDDEN_DECLARATIONS {
            assert!(
                !declared.contains(forbidden),
                "声明动词 {declared} 命中禁表 {forbidden}"
            );
        }
    }
    for required in ["port.query", "port.plan", "port.sensitivity"] {
        assert!(
            spec::QUERY_VERBS.contains(&required),
            "缺声明动词 {required}"
        );
    }
    // ④ 执行档:kill 命名空间恰好三颗二段式动词;裸杀伤动词永远不是方法名。
    assert_eq!(
        spec::EXEC_VERBS,
        &["kill.prepare", "kill.execute", "kill.cancel"],
        "kill 命名空间只许二段式三动词(prepare 无杀伤 / execute 消费票 / cancel 作废)"
    );
    for bare in [
        "kill",
        "terminate",
        "kill_elevated",
        "kill_all",
        "port.kill",
    ] {
        assert!(
            !spec::EXEC_VERBS.contains(&bare) && !spec::QUERY_VERBS.contains(&bare),
            "{bare} 不许成为方法名(单步旁路在方法表层面就不存在)"
        );
    }
    // 字段表同样零执行键(hanxi PortOccupant 九字段,isProtected 红线位被本档裁剪,
    // facts::HANXI_FIELDS 只列裁后剩下的八位对照)。
    for forbidden in ["isProtected", "needElevate", "success", "errorMessage"] {
        assert!(
            !facts::QUERY_FIELDS.contains(&forbidden) && !facts::HANXI_FIELDS.contains(&forbidden),
            "字段表混进执行档键 {forbidden}"
        );
    }
}

#[test]
fn execute_methods_are_refused_mechanically_and_replies_stay_clean() {
    // 分派面:执行档动词与顺手编的动词一律吃 unknown-method 拒 —— 没有臂可走。
    let eng = wired(Ok(view("occupied", vec![], vec![])));
    for verb in spec::FORBIDDEN_DECLARATIONS
        .iter()
        .map(|s| s.to_string())
        .chain(
            [
                "port.kill",
                "port.terminate",
                "port.list",
                "port.scan",
                "kill_process",
            ]
            .map(str::to_string),
        )
    {
        let err = portkill::reply(&eng, &verb, &json!({"port": 443}))
            .expect_err(&format!("执行动词 {verb} 竟被受理")[..]);
        assert!(
            err.contains("unknown portkill dialect method"),
            "{verb}: {err}"
        );
    }
    // 全文面:三份下发 JSON(已接/未接两态)的每个键每个串扫执行话术词表。
    for engine in [Engine::detached(), eng] {
        for method in spec::QUERY_VERBS {
            let args = json!({ "port": 443 });
            let v = portkill::reply(&engine, method, &args).expect(method);
            let mut texts = Vec::new();
            walk_strings(&v, &mut texts);
            for text in &texts {
                // "portkill" 是家族 id(facts::HANXI_ID),剥掉后再扫,免得词表自伤。
                let hay = text.replace("portkill", "");
                for phrase in EXEC_PHRASES {
                    assert!(
                        !hay.contains(phrase),
                        "{method} 的下发内容命中执行话术「{phrase}」:{text}"
                    );
                }
            }
        }
    }
    // 目录条目与 DECL 的对外串(描述/执行档预留声明)同口径扫。
    let d = spec::decl();
    for text in [
        d.description_full,
        d.execute_reserved,
        d.process,
        d.cache,
        facts::HANXI_NAME,
    ] {
        for phrase in EXEC_PHRASES {
            assert!(!text.contains(phrase), "声明面话术命中「{phrase}」:{text}");
        }
    }
}

// ---------------------------------------------------------------------------
// 3. 两种事实不合并 + 缺件态(vacant ≠ unreadable ≠ unwired ≠ 空的 partial)
// ---------------------------------------------------------------------------

#[test]
fn the_four_states_never_collapse_into_each_other() {
    // 档一:确证空闲。
    let vacant = query(&wired(Ok(view("vacant", vec![], vec![]))), json!(443)).unwrap();
    assert_eq!(vacant["verdict"], "vacant");
    assert_eq!(vacant["occupants"].as_array().unwrap().len(), 0);
    // 档二:部分路失败的**空清单**——verdict 必须停在 partial,不升格 vacant。
    let partial = query(
        &wired(Ok(view(
            "partial",
            vec![],
            vec![("TCP/IPv6", "code 63".into())],
        ))),
        json!(443),
    )
    .unwrap();
    assert_eq!(partial["verdict"], "partial");
    assert_eq!(partial["occupants"].as_array().unwrap().len(), 0);
    assert_eq!(partial["failedRoutes"].as_array().unwrap().len(), 1);
    assert_ne!(
        partial["verdict"], vacant["verdict"],
        "空清单的 partial 与确证 vacant 合并了"
    );
    // 档三:四路全灭 = **查询失败**(Err 透传),屏上永远拿不到一张带 vacant 的结果。
    let unreadable = query(
        &wired(Err(
            "系统连接表读取失败,无法回答端口 443 的占用情况:四路全灭".into(),
        )),
        json!(443),
    );
    assert!(unreadable.is_err(), "查不到被折成了结果:{unreadable:?}");
    // 档四:引擎未接线 = 缺件清单,**不是**空闲(任务书红线:不许兜底成"没有占用")。
    let unwired = query(&Engine::detached(), json!(443)).unwrap();
    assert_eq!(unwired["verdict"], portkill::VERDICT_UNWIRED);
    assert_eq!(unwired["ok"], json!(false));
    assert_ne!(unwired["verdict"], json!("vacant"));
    assert!(
        unwired["missing"].as_array().unwrap().len() >= 2,
        "缺件清单要一次列齐"
    );
    // unwired 不在结果档位键表里(它是接线态不是查询结论)。
    assert!(!facts::VERDICT_KEYS.contains(&portkill::VERDICT_UNWIRED));
}

// ---------------------------------------------------------------------------
// 4. 非管理员部分字段缺失档:denied = 占用在场、细节看不见
// ---------------------------------------------------------------------------

#[test]
fn denied_owner_says_present_and_keeps_snapshot_name() {
    let v = query(
        &wired(Ok(view(
            "occupied",
            vec![occ("TCP", owner_denied(9999, "svchost.exe"))],
            vec![],
        ))),
        json!(443),
    )
    .unwrap();
    let row = &v["occupants"][0];
    assert_eq!(row["ownerTier"], "denied");
    assert_eq!(
        row["processName"], "svchost.exe",
        "基名要从快照回填(引擎分歧 2)"
    );
    assert!(row["imagePath"].is_null(), "无权限档路径必须缺,不许编");
    assert!(row["startedAtMs"].is_null());
    // 话术三要件:进程在场 / 权限原因 / 不塌成"没人占用"。
    let says = row["ownerSays"].as_str().unwrap();
    assert!(says.contains("在场") && says.contains("权限"));
    assert!(!says.contains("没有占用") && !says.contains("没人占用"));
    assert_eq!(v["verdict"], "occupied", "有一档字段缺失≠查无占用");
}

// ---------------------------------------------------------------------------
// 5. 隐私声明在场 + 日志投影不在方言下发面(两通道分家)
// ---------------------------------------------------------------------------

#[test]
fn privacy_split_is_declared_and_log_projection_stays_in_engine() {
    let sens = portkill::reply(&Engine::detached(), "port.sensitivity", &json!({})).unwrap();
    let note = sens.to_string();
    assert!(
        note.contains(facts::LOG_PROJECTION),
        "日志通道声明缺失:{note}"
    );
    assert!(
        note.contains(facts::SCREEN_NEEDS_PATH),
        "屏上通道声明缺失:{note}"
    );
    // 方言下发面**没有**日志投影键:safe_log_line 住在 bg-win32(引擎侧),
    // 装配根喂日志只准用它 —— 本 crate 连系统取数都不做,天然产不出可入日志的副本。
    let full = query(
        &wired(Ok(view(
            "occupied",
            vec![occ("TCP", owner_full(7, "a.exe", "C:\\x\\a.exe"))],
            vec![],
        ))),
        json!(443),
    )
    .unwrap();
    for key in full["occupants"][0].as_object().unwrap().keys() {
        assert_ne!(key, "safeLogLine", "日志投影不该进方言下发面(单源在引擎)");
    }
    // 装配根的既有命令通道只带 `module:{id}`(bootstrap.rs:3164 channel_of 的
    // `Command::Module { module, .. }` 臂),args/结果不进日志 —— 接线时只需守住
    // "日志面只喂 safe_log_line",bg-win32/tests/nettab.rs 已钉住投影本身无路径。
}

// ---------------------------------------------------------------------------
// 6. 声明面自洽:ENTRY/DECL 与 facts 单源不分叉,形态闸预演
// ---------------------------------------------------------------------------

#[test]
fn entry_and_decl_are_projections_of_facts_not_second_transcriptions() {
    let e = spec::entry();
    let d = spec::decl();
    assert_eq!(e.id, facts::HANXI_ID);
    assert_eq!(e.name_cn, facts::HANXI_NAME);
    assert_eq!(d.name_cn, facts::HANXI_NAME);
    assert_eq!(d.module_version, facts::HANXI_MODULE_VERSION);
    assert_eq!(d.nav_id, facts::NAV_ID);
    assert_eq!(d.nav_route, facts::NAV_ROUTE);
    assert_eq!(d.nav_order, facts::NAV_ORDER);
    assert_eq!(d.icon_track, facts::NAV_ICON);
    // 轨形同步件(sysinfo 2026-12-07 补的兼容面两枚,自建两家同位):
    assert_eq!(d.platform, &["windows"][..]); // catalog.go:399 Platform
    assert_eq!(d.host_range, "*"); // catalog.go:399 HostRange
    assert_eq!(e.category, "system"); // catalog.go:395 + module.go:54 GroupSystem
                                      // registry 形态闸预演(§6.5 坑 ②):含空格、≠ name_cn、非空。
    assert!(
        e.description.contains(' '),
        "说明不含一个空格 = 拿名称冒充一行"
    );
    assert_ne!(e.description, e.name_cn);
    assert!(!e.description.is_empty());
    // 自建轨的接管裁决:kind Native + Module::spec() None(引擎整族出局)。
    assert_eq!(e.kind, bg_modules::registry::KindTag::Native);
    let m = PortKill;
    assert_eq!(m.kind(), bg_modules::trait_::ModuleKind::Native);
    assert!(
        m.spec().is_none(),
        "自建模块带回 Spec = 向引擎声明装卸/版本面"
    );
}

#[tokio::test]
async fn rpc_surface_through_module_trait_is_honest_today() {
    let m = PortKill;
    // 今天(未注册未接线)的真状态:查询钮按屏上说法是"未接线",不是"无占用"。
    let v = m.rpc("port.query", json!({"port": 443})).await.unwrap();
    assert_eq!(v["verdict"], portkill::VERDICT_UNWIRED);
    // 注入面在 async 面同样生效。
    assert!(m
        .rpc("port.query", json!({"port": "443;\""}))
        .await
        .is_err());
    // 计划屏报 wired: false —— 能力位与话术一致性(quicklook 第 3 条同纪律)。
    let plan = m.rpc("port.plan", json!({})).await.unwrap();
    assert_eq!(plan["wired"], json!(false));
    assert!(m.rpc("port.terminate", json!({})).await.is_err());
}

#[test]
fn report_projection_keys_match_the_declared_field_table() {
    let v = report(
        8080,
        &view(
            "occupied",
            vec![occ("UDP", owner_full(7, "b.exe", "D:\\tools\\b.exe"))],
            vec![],
        ),
    );
    let row = v["occupants"][0].as_object().unwrap();
    for f in facts::QUERY_FIELDS {
        assert!(row.contains_key(*f), "字段表单源漏投影: {f}");
    }
    // UDP 行状态落 "—"(hanxi service.go:128 同值,经引擎透传)。
    assert_eq!(row["state"], facts::UDP_STATE_DASH);
    assert_eq!(row["port"], json!(8080));
}

// ===========================================================================
// ④ 执行档:二段式协议判据(双闸 / 令牌 / 三指纹 / 名单 / 回执话术)
// —— 杀伤只打【假接缝】,本文件零真杀;真机自靶三条在 bg-win32/tests/nettab.rs,
//    令牌过期另有一条 1s-TTL 真钟实测兜底(见 real_clock_token_expires)。
// ===========================================================================

use portkill::kill::{
    self, Book, Consume, FpVerdict, KillExec, KillReceipt, KillRequest, LiveProbe,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

thread_local! {
    static NOW_MS: AtomicU64 = const { AtomicU64::new(1000) };
}
fn fake_now() -> u64 {
    NOW_MS.with(|n| n.load(Ordering::SeqCst))
}
fn set_now(v: u64) {
    NOW_MS.with(|n| n.store(v, Ordering::SeqCst));
}

/// 假杀伤接缝:probe 一律回预设实况,kill 记账并回预设回执。
struct FakeKiller {
    live: LiveProbe,
    receipt: KillReceipt,
    kills: Mutex<Vec<KillRequest>>,
}

impl FakeKiller {
    fn new(live: LiveProbe, receipt: KillReceipt) -> Arc<Self> {
        Arc::new(Self {
            live,
            receipt,
            kills: Mutex::new(Vec::new()),
        })
    }
}

impl KillExec for FakeKiller {
    fn probe(&self, _pid: u32) -> LiveProbe {
        self.live.clone()
    }
    fn kill(&self, req: &KillRequest) -> KillReceipt {
        self.kills.lock().unwrap().push(req.clone());
        self.receipt.clone()
    }
}

fn live_child(pid: u32) -> LiveProbe {
    LiveProbe {
        present: true,
        visible: true,
        name: Some(format!("child-{pid}.exe")),
        image_path: Some(format!("C:\\apps\\child-{pid}.exe")),
        started_at_ms: Some(1_700_000_000_000),
        deny: None,
        probe_error: None,
    }
}

fn receipt_ended(pid: u32) -> KillReceipt {
    KillReceipt {
        acted: true,
        stage: "forced_no_window".into(),
        posted_windows: 0,
        waited_ms: 0,
        ended: vec![pid],
        forced: vec![pid],
        survivors: vec![],
        failures: vec![],
        why: None,
    }
}

/// 闸目录夹具:OS 临时目录里的 state_root(规则②:临时物零仓库残留,测尾删净)。
fn gate_dir(tag: &str, grants: Option<&str>, master: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("baigong-portkill-gate-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(g) = grants {
        std::fs::write(dir.join("capabilities.json"), g).unwrap();
    }
    if let Some(m) = master {
        std::fs::write(dir.join("destructive.json"), m).unwrap();
    }
    dir
}

const CAP_ON: &str = r#"{"version":1,"grants":{"portkill":true}}"#;
const MASTER_ON: &str = r#"{"version":1,"enabled":true}"#;
const MASTER_OFF: &str = r#"{"version":1,"enabled":false}"#;

/// 全开闸 + 单占用者的运行引擎(occupant pid 默认 4242)。
fn kill_engine(
    tag: &str,
    grants: Option<&str>,
    master: Option<&str>,
    live: LiveProbe,
    receipt: KillReceipt,
) -> (Engine, Arc<FakeKiller>, PathBuf) {
    let dir = gate_dir(tag, grants, master);
    let killer = FakeKiller::new(live, receipt);
    let prober = Arc::new(FixedProbe {
        outcome: Ok(view(
            "occupied",
            vec![occ(
                "TCP",
                owner_full(4242, "child-4242.exe", "C:\\apps\\child-4242.exe"),
            )],
            vec![],
        )),
    });
    let eng = Engine {
        probe: Some(prober),
        killer: Some(killer.clone()),
        state_root: Some(dir.clone()),
        book: Arc::new(Book::with_clock(fake_now, kill::TOKEN_TTL_MS)),
    };
    set_now(1000);
    (eng, killer, dir)
}

fn prepare(eng: &Engine) -> Value {
    portkill::reply(eng, "kill.prepare", &json!({ "port": 8090 })).unwrap()
}
fn execute(eng: &Engine, token: &str, extra: Option<(&str, Value)>) -> Value {
    let mut args = json!({ "token": token });
    if let Some((k, v)) = extra {
        args.as_object_mut().unwrap().insert(k.into(), v);
    }
    portkill::reply(eng, "kill.execute", &args).unwrap()
}

fn issued_token(v: &Value) -> String {
    v["rows"][0]["confirmToken"]
        .as_str()
        .expect("开闸 prepare 应发票")
        .to_string()
}

#[test]
fn dual_gate_blocks_prepare_without_issuing_and_execute_without_burning() {
    // 档一:授权档整个缺席 → prepare 拒、decision = Display 原文(验收红线 1:不折叠)。
    let (eng, _k, dir) = kill_engine("closed", None, None, live_child(4242), receipt_ended(4242));
    let p = prepare(&eng);
    assert_eq!(p["stage"], "gate");
    assert_eq!(p["tokenIssued"], json!(false));
    let expect =
        bg_kernel::capswitch::check(&dir, bg_kernel::capswitch::Capability::Portkill).to_string();
    assert_eq!(
        p["decision"].as_str().unwrap(),
        expect,
        "拒因必须逐字 = Decision Display"
    );
    assert!(!expect.is_empty());
    // execute 同闸同判:没票也一样拒,并且**闸关路径不烧任何状态**。
    let e = execute(&eng, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", None);
    assert_eq!(e["stage"], "gate");
    assert_eq!(e["tokenConsumed"], json!(false));

    // 档二:grants 开了、总闸缺 → MasterGateClosed 档(与 NotGranted 分开,坏态/关闭各说各的)。
    let (eng2, _, dir2) = kill_engine(
        "nogate",
        Some(CAP_ON),
        None,
        live_child(4242),
        receipt_ended(4242),
    );
    let p2 = prepare(&eng2);
    assert_eq!(p2["stage"], "gate");
    assert!(p2["decision"].as_str().unwrap().contains("总闸"));
    // 档三:enabled=false 的合法关闭态也要现形(不是静默 NotGranted)。
    let (eng3, _, dir3) = kill_engine(
        "gateoff",
        Some(CAP_ON),
        Some(MASTER_OFF),
        live_child(4242),
        receipt_ended(4242),
    );
    let p3 = prepare(&eng3);
    assert!(p3["decision"].as_str().unwrap().contains("enabled=false"));

    // 全开:发票;**中途撤闸的 execute 不烧票**(撤闸是机主即时权利,零副作用),
    // 复闸后同一枚票仍能正常消费(证明关闸路径真的没动令牌库)。
    let (eng4, killer4, dir4) = kill_engine(
        "revocable",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok = issued_token(&prepare(&eng4));
    std::fs::write(dir4.join("destructive.json"), MASTER_OFF).unwrap();
    let blocked = execute(&eng4, &tok, None);
    assert_eq!(blocked["stage"], "gate");
    assert_eq!(blocked["tokenConsumed"], json!(false));
    std::fs::write(dir4.join("destructive.json"), MASTER_ON).unwrap();
    let go = execute(&eng4, &tok, None);
    assert_eq!(go["ok"], json!(true), "复闸后同票应可用: {go}");
    assert_eq!(killer4.kills.lock().unwrap().len(), 1);
    for d in [dir, dir2, dir3, dir4] {
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn token_book_four_states_and_one_shot_hard_use() {
    set_now(1000);
    let book = Book::with_clock(fake_now, kill::TOKEN_TTL_MS);
    let t = book
        .issue(
            8090,
            4242,
            Some("c.exe".into()),
            Some("C:\\a.exe".into()),
            Some(777),
        )
        .expect("issue");
    // 面 1:同刻边界不算过期(`>` 严格,hanxi Consume 同口径);消费成功即置 used。
    set_now(1000 + kill::TOKEN_TTL_MS);
    assert!(
        matches!(book.consume(&t.id), Consume::Ok(_)),
        "TTL 整点不该算过期"
    );
    // 面 2:一经使用再消费 = used(不可复用,拒语点名"已被使用")。
    match book.consume(&t.id) {
        Consume::Used => {}
        other => panic!("二次消费落成了 {other:?}"),
    }
    // 面 3:过期即废 + 首次归因 expired(先归因后清扫),清扫后退化 unknown。
    let t2 = book
        .issue(8090, 99, None, Some("C:\\b.exe".into()), Some(1))
        .unwrap();
    set_now(t2.issued_ms + kill::TOKEN_TTL_MS + 1);
    assert_eq!(book.consume(&t2.id), Consume::Expired);
    assert_eq!(book.consume(&t2.id), Consume::Unknown);
    // 面 4:unknown —— 编造的十六进制串与取消后的票同档;cancel 只作废在场票。
    assert_eq!(book.consume("deadbeefdeadbeef"), Consume::Unknown);
    let t3 = book
        .issue(80, 7, None, Some("C:\\c.exe".into()), None)
        .unwrap();
    assert!(book.cancel(&t3.id));
    assert!(!book.cancel(&t3.id));
    assert_eq!(book.consume(&t3.id), Consume::Unknown);
    // 四态拒语各归各的且互不混(审计归因谱)。
    assert!(Consume::Used.why().contains("已被使用"));
    assert!(Consume::Expired.why().contains("过期"));
    assert!(Consume::Unknown.why().contains("不存在"));
    assert_eq!(Consume::Expired.outcome_key(), "expired");
    assert_eq!(Consume::Used.outcome_key(), "used");
}

#[test]
fn real_clock_token_expires() {
    // **真钟实测**:TTL 压到 1s,真等 1.15s 再消费 —— 过期即废在真实时间轴上成立
    // (交付汇报引用的"令牌过期即废"真机一行就出自这里;系统时钟是真实的,只是 TTL 短)。
    let book = Book::with_clock(kill::real_now_ms, 1_000);
    let t = book
        .issue(8090, 1, None, Some("C:\\x.exe".into()), Some(1))
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1_150));
    assert_eq!(book.consume(&t.id), Consume::Expired);
}

#[test]
fn fingerprint_check_names_every_mismatching_field() {
    set_now(1000);
    let book = Book::with_clock(fake_now, kill::TOKEN_TTL_MS);
    let tok = book
        .issue(
            8090,
            4242,
            Some("c.exe".into()),
            Some("C:\\apps\\child-4242.exe".into()),
            Some(1_700_000_000_000),
        )
        .unwrap();
    // 全等 → Match。
    assert_eq!(
        fingerprint_of(&book, &tok, &live_child(4242)),
        FpVerdict::Match
    );
    // 路径变 → 点名 imagePath(大小写不敏感全等:换大小写仍 Match)。
    let mut upper = live_child(4242);
    upper.image_path = Some("c:\\APPS\\CHILD-4242.EXE".into());
    assert_eq!(fingerprint_of(&book, &tok, &upper), FpVerdict::Match);
    let mut swapped = live_child(4242);
    swapped.image_path = Some("C:\\evil\\c.exe".into());
    match fingerprint_of(&book, &tok, &swapped) {
        FpVerdict::Mismatch(items) => {
            assert_eq!(
                items.iter().map(|(f, _)| *f).collect::<Vec<_>>(),
                vec!["imagePath"]
            );
        }
        other => panic!("路径不符落成 {other:?}"),
    }
    // 时刻超容差 → 点名 startedAtMs;两项都错 → 两项都点名(任务书:说清哪一项不符)。
    let mut drifted = live_child(4242);
    drifted.started_at_ms = Some(1_700_000_000_000 + 2_000);
    match fingerprint_of(&book, &tok, &drifted) {
        FpVerdict::Mismatch(items) => assert_eq!(items.len(), 1),
        other => panic!("时刻不符落成 {other:?}"),
    }
    let mut both = drifted.clone();
    both.image_path = Some("C:\\evil\\c.exe".into());
    match fingerprint_of(&book, &tok, &both) {
        FpVerdict::Mismatch(items) => {
            let fields: Vec<&str> = items.iter().map(|(f, _)| *f).collect();
            assert_eq!(fields, vec!["imagePath", "startedAtMs"]);
        }
        other => panic!("双项不符落成 {other:?}"),
    }
    // 容差带内(999ms)= 过(与引擎 terminate.rs:1106-1115 同源,不许漂)。
    let mut within = live_child(4242);
    within.started_at_ms = Some(1_700_000_000_000 + 999);
    assert_eq!(fingerprint_of(&book, &tok, &within), FpVerdict::Match);
    // 令牌有时刻、现场读不出 → 拒项(身份弱了一档,不杀)。
    let mut blind = live_child(4242);
    blind.started_at_ms = None;
    match fingerprint_of(&book, &tok, &blind) {
        FpVerdict::Mismatch(items) => {
            assert_eq!(items[0].0, "startedAtMs");
            assert!(items[0].1.contains("读不到"));
        }
        other => panic!("现场缺时刻落成 {other:?}"),
    }
    // prepare 就没时刻 → 降级档(仅比路径)且话术在场(hanxi guarded.go:176 同形制)。
    let weak = book
        .issue(
            8090,
            4242,
            None,
            Some("C:\\apps\\child-4242.exe".into()),
            None,
        )
        .unwrap();
    match fingerprint_of(&book, &weak, &live_child(4242)) {
        FpVerdict::DegradedNoStart { says } => assert!(says.contains("降级")),
        other => panic!("无时刻票落成 {other:?}"),
    }
}

fn fingerprint_of(_b: &Book, t: &kill::Token, live: &LiveProbe) -> FpVerdict {
    kill::fingerprint_check(t, live)
}

#[test]
fn execute_happy_path_single_pid_default_graceful_mode() {
    let (eng, killer, dir) = kill_engine(
        "happy",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok = issued_token(&prepare(&eng));
    let v = execute(&eng, &tok, None);
    assert_eq!(v["ok"], json!(true));
    assert_eq!(v["stage"], "forced_no_window");
    assert_eq!(v["pid"], json!(4242));
    assert_eq!(v["fingerprint"], "match");
    assert_eq!(v["tokenConsumed"], json!(true));
    // 每次 execute 至多一个进程:接缝恰收到一笔请求,默认档先礼后兵。
    let kills = killer.kills.lock().unwrap().clone();
    assert_eq!(kills.len(), 1);
    assert_eq!(kills[0].pid, 4242);
    assert_eq!(kills[0].mode, "graceful_then_force");
    assert_eq!(kills[0].grace_ms, kill::GRACE_MS_DEFAULT);
    assert!(!kills[0].actor.is_empty());
    // 重放即拒:同票二次执行 → used 档,引擎再没被碰过。
    let again = execute(&eng, &tok, None);
    assert_eq!(again["outcome"], "used");
    assert_eq!(killer.kills.lock().unwrap().len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn execute_abort_paths_each_say_their_own_truth_and_burn_the_token() {
    // 目标没了 / 看不见身份 / 名单命中 —— 三档都是"中止 + 票已烧",话术各是各的。
    // 时序统一为:活着时 prepare 发票 → 把实况接缝换成中止档 → execute(复核打在实况上)。
    let gone = LiveProbe {
        present: false,
        visible: false,
        name: None,
        image_path: None,
        started_at_ms: None,
        deny: None,
        probe_error: None,
    };
    let (mut eng, _k, dir1) = kill_engine(
        "gone",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok = issued_token(&prepare(&eng));
    eng.killer = Some(FakeKiller::new(gone, receipt_ended(4242)));
    let v = execute(&eng, &tok, None);
    assert_eq!(v["stage"], "aborted_identity");
    assert_eq!(v["tokenConsumed"], json!(true));
    assert!(v["says"].as_str().unwrap().contains("不存在"));
    std::fs::remove_dir_all(dir1).unwrap();

    // 看不见身份(更高完整性):既不是"没人占用",也不是"可以杀"。
    let blind = LiveProbe {
        present: true,
        visible: false,
        name: Some("x".into()),
        image_path: None,
        started_at_ms: None,
        deny: None,
        probe_error: None,
    };
    let (mut eng2, _k2, dir2) = kill_engine(
        "blind",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok2 = issued_token(&prepare(&eng2));
    eng2.killer = Some(FakeKiller::new(blind, receipt_ended(4242)));
    let v2 = execute(&eng2, &tok2, None);
    assert_eq!(v2["stage"], "identity_unavailable");
    assert_eq!(v2["tokenConsumed"], json!(true));
    std::fs::remove_dir_all(dir2).unwrap();

    // 拒杀名单按**实况**再判(prepare 后清单不变,判定建立在当前指纹上 —— hanxi A4);
    // isProtected 这枚字段位随 DenyReason 进**执行档**(任务书红线 3)。
    let denied = LiveProbe {
        deny: Some("命中永久名单:lsass.exe(本地安全机构)".into()),
        ..live_child(4242)
    };
    let (eng3, _killer3, dir3) = kill_engine(
        "deny",
        Some(CAP_ON),
        Some(MASTER_ON),
        denied.clone(),
        receipt_ended(4242),
    );
    // prepare 阶段就该看见名单:killable=false、不发票。
    let p3 = prepare(&eng3);
    assert_eq!(p3["rows"][0]["isProtected"], json!(true));
    assert_eq!(p3["rows"][0]["killable"], json!(false));
    assert!(p3["rows"][0]["confirmToken"].is_null());
    // 拿一枚旧票(名单是 prepare 后才"出现"的)→ execute 实况再判,拒且烧票。
    let (mut eng4, killer4, dir4) = kill_engine(
        "deny2",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok4 = issued_token(&prepare(&eng4));
    // 换一枚"名单命中"的实况接缝:模拟 prepare 之后名单才可见的时序(hanxi A4 同场景)。
    eng4.killer = Some(FakeKiller::new(denied, receipt_ended(4242)));
    let v4 = execute(&eng4, &tok4, None);
    assert_eq!(v4["stage"], "denied_protected");
    assert_eq!(v4["isProtected"], json!(true));
    assert_eq!(v4["tokenConsumed"], json!(true));
    assert_eq!(killer4.kills.lock().unwrap().len(), 0, "名单命中必须零动作");
    std::fs::remove_dir_all(dir3).unwrap();
    std::fs::remove_dir_all(dir4).unwrap();
}

#[test]
fn receipts_never_claim_success_and_survivors_stay_visible() {
    // 谎报词表在回执话术层重钉:partial-kill(survivors 非空)必须"没有杀干净"。
    let messy = KillReceipt {
        acted: true,
        stage: "forced_after_grace".into(),
        posted_windows: 1,
        waited_ms: 2000,
        ended: vec![4242],
        forced: vec![4242],
        survivors: vec![4243],
        failures: vec!["pid 4243:拒绝访问".into()],
        why: None,
    };
    let (eng, _k, dir) = kill_engine(
        "messy",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        messy,
    );
    let tok = issued_token(&prepare(&eng));
    let v = execute(&eng, &tok, None);
    assert_eq!(v["ok"], json!(false), "没杀干净不许报 ok");
    assert!(v["says"].as_str().unwrap().contains("没有杀干净"));
    assert_eq!(v["survivors"], json!([4243]));
    std::fs::remove_dir_all(dir).unwrap();
    // already_gone:Ok 回执但**什么都没做**,话术不许用过去式谎称结束。
    let untouched = KillReceipt {
        acted: true,
        stage: "already_gone".into(),
        posted_windows: 1,
        waited_ms: 500,
        ended: vec![],
        forced: vec![],
        survivors: vec![],
        failures: vec![],
        why: None,
    };
    let (eng2, _k2, dir2) = kill_engine(
        "gone2",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        untouched,
    );
    let tok2 = issued_token(&prepare(&eng2));
    let v2 = execute(&eng2, &tok2, None);
    assert_eq!(v2["ok"], json!(false));
    assert!(v2["says"].as_str().unwrap().contains("本来就已经退了"));
    std::fs::remove_dir_all(dir2).unwrap();
    // acted=false(引擎闸前拒手)—— 必说"什么都没做"。
    let refused = KillReceipt {
        acted: false,
        stage: "protected".into(),
        ..receipt_ended(0)
    };
    let (eng3, _k3, dir3) = kill_engine(
        "refused",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        refused,
    );
    let tok3 = issued_token(&prepare(&eng3));
    let v3 = execute(&eng3, &tok3, None);
    assert!(v3["says"].as_str().unwrap().contains("什么都没做"));
    std::fs::remove_dir_all(dir3).unwrap();
}

#[test]
fn exemption_parameters_are_refused_on_every_kill_verb() {
    // 红线 4:terminate_no_ask 那套豁免**零复用** —— 任何 kill 动词带预豁免键当场拒,
    // 且在过闸、碰票之前拒(零状态副作用)。
    let (eng, killer, dir) = kill_engine(
        "exempt",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    for key in kill::EXEMPTION_KEYS {
        let mut args = json!({ "port": 8090 });
        args.as_object_mut()
            .unwrap()
            .insert((*key).to_string(), json!(true));
        let p = portkill::reply(&eng, "kill.prepare", &args);
        let e = p.expect_err(&format!("豁免键 {key} 竟被接受")[..]);
        assert!(e.contains(kill::EXEMPTION_REFUSAL), "{key}: {e}");
    }
    let tok = issued_token(&prepare(&eng));
    let e = portkill::reply(
        &eng,
        "kill.execute",
        &json!({ "token": tok, "remember": true }),
    )
    .expect_err("execute 带 remember 必须拒");
    assert!(e.contains("预豁免"));
    // 拒收发生在票之前:那张票还在(随后不带豁免键正常消费)。
    let v = execute(&eng, &tok, None);
    assert_eq!(v["ok"], json!(true));
    assert_eq!(killer.kills.lock().unwrap().len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn multi_occupant_prepare_issues_one_token_per_pid_execute_kills_exactly_one() {
    let dir = gate_dir("multi", Some(CAP_ON), Some(MASTER_ON));
    let killer = FakeKiller::new(live_child(111), receipt_ended(111));
    let prober = Arc::new(FixedProbe {
        outcome: Ok(view(
            "occupied",
            vec![
                occ("TCP", owner_full(111, "a.exe", "C:\\a.exe")),
                occ("TCP", owner_full(222, "b.exe", "C:\\b.exe")),
                occ("UDP", owner_full(111, "a.exe", "C:\\a.exe")),
            ],
            vec![],
        )),
    });
    let eng = Engine {
        probe: Some(prober),
        killer: Some(killer.clone()),
        state_root: Some(dir.clone()),
        book: Arc::new(Book::with_clock(fake_now, kill::TOKEN_TTL_MS)),
    };
    set_now(1000);
    let p = portkill::reply(&eng, "kill.prepare", &json!({ "port": 8090 })).unwrap();
    // 同 pid 多行只发一枚票(去重);两 pid = 两票。
    assert_eq!(p["tokenIssued"], json!(2), "{p}");
    assert_eq!(p["rows"].as_array().unwrap().len(), 2);
    let tok = p["rows"][0]["confirmToken"].as_str().unwrap().to_string();
    let v = portkill::reply(&eng, "kill.execute", &json!({ "token": tok })).unwrap();
    assert_eq!(v["ok"], json!(true));
    let kills = killer.kills.lock().unwrap();
    assert_eq!(kills.len(), 1, "每次 execute 至多结束一个进程");
    assert_eq!(kills[0].pid, p["rows"][0]["pid"]);
    drop(kills);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn kill_verbs_without_seams_refuse_with_lists_not_fake_results() {
    // 全未接:state_root 缺 → fail-closed 拒 + 缺件清单(不猜任何目录)。
    let eng = Engine::detached();
    let v = portkill::reply(&eng, "kill.prepare", &json!({ "port": 8090 })).unwrap();
    assert_eq!(v["stage"], "unwired");
    assert_eq!(v["tokenIssued"], json!(false));
    assert!(v["missing"].as_array().unwrap().len() >= 3);
    // 闸开、接缝缺:killer 缺 → 同一形态(拒,不产假票)。
    let dir = gate_dir("noseam", Some(CAP_ON), Some(MASTER_ON));
    let eng2 = Engine {
        probe: Some(Arc::new(FixedProbe {
            outcome: Ok(view(
                "occupied",
                vec![occ("TCP", owner_full(5, "x.exe", "C:\\x.exe"))],
                vec![],
            )),
        })),
        killer: None,
        state_root: Some(dir.clone()),
        book: Arc::new(Book::with_clock(fake_now, kill::TOKEN_TTL_MS)),
    };
    set_now(1000);
    let v2 = portkill::reply(&eng2, "kill.prepare", &json!({ "port": 8090 })).unwrap();
    assert_eq!(v2["stage"], "unwired");
    assert!(v2["unwired"].as_str().unwrap().contains("KillExec"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn token_argument_walks_the_same_injection_gate() {
    let (eng, _k, dir) = kill_engine(
        "inject",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    // 非十六进制/超长/形状错的 token 一律拒,拒语不回显载荷(同端口参数的纪律)。
    for bad in [
        json!("80; Get-Process"),
        json!("ff`n"),
        json!("\"abc\""),
        json!(1234),
        json!("zz"),
        json!("a".repeat(65)),
        json!(null),
    ] {
        let e = portkill::reply(&eng, "kill.execute", &json!({ "token": bad }))
            .expect_err(&format!("token 白名单漏放行: {bad}")[..]);
        assert!(!e.contains(';') && !e.contains('`'), "拒语回显载荷: {e}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cancel_voids_without_gate_and_query_channel_stays_kill_free() {
    let (eng, _k, dir) = kill_engine(
        "cancel",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok = issued_token(&prepare(&eng));
    assert_eq!(
        portkill::reply(&eng, "kill.cancel", &json!({ "token": tok })).unwrap()["voided"],
        json!(true)
    );
    assert_eq!(execute(&eng, &tok, None)["outcome"], "unknown");
    std::fs::remove_dir_all(dir).unwrap();

    // 查询通道最严口径:port.query / port.sensitivity 的下发里连 "kill" 字样都不许有
    // (plan 例外:它是两档共用的说明书,kill 命名空间如实在册)。
    let (eng2, _k2, dir2) = kill_engine(
        "clean",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    for method in ["port.query", "port.sensitivity"] {
        let v = portkill::reply(&eng2, method, &json!({ "port": 8090 })).unwrap();
        let text = v.to_string().to_lowercase();
        for banned in ["kill", "查杀", "强杀", "token"] {
            assert!(
                !text.contains(banned),
                "{method} 的查询通道混入了执行字样「{banned}」"
            );
        }
    }
    std::fs::remove_dir_all(dir2).unwrap();
}

#[test]
fn prepare_on_vacant_port_says_confirmed_idle_not_generic_empty() {
    // 执行档同样不许合并两事实:确证空闲的 prepare 话术必须说"确证没有占用",
    // 而不是与"有占用但都不可结束"共用一句含糊话。
    let dir = gate_dir("vacant", Some(CAP_ON), Some(MASTER_ON));
    let killer = FakeKiller::new(live_child(1), receipt_ended(1));
    let prober = Arc::new(FixedProbe {
        outcome: Ok(view("vacant", vec![], vec![])),
    });
    let eng = Engine {
        probe: Some(prober),
        killer: Some(killer),
        state_root: Some(dir.clone()),
        book: Arc::new(Book::with_clock(fake_now, kill::TOKEN_TTL_MS)),
    };
    set_now(1000);
    let v = portkill::reply(&eng, "kill.prepare", &json!({ "port": 8090 })).unwrap();
    assert_eq!(v["verdict"], "vacant");
    assert_eq!(v["tokenIssued"], json!(0));
    assert!(v["says"].as_str().unwrap().contains("确证没有占用"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn probe_failure_tier_never_masquerades_as_deny_list_or_gone() {
    // 与主会话对齐的新增档(2026-12-07):`probe_target` 报 AccessDenied 这类**故障**
    // 走 probe_error —— 屏上话术必须同时远离"被永久拒杀"与"已不存在"两句假话,
    // 且引擎原话逐字在场(需要提权这件事要能看见,不许被折叠)。
    let denied_like = LiveProbe {
        present: false,
        visible: false,
        name: None,
        image_path: None,
        started_at_ms: None,
        deny: None,
        probe_error: Some(
            "pid 4321 权限不足,无法打开进程句柄(需要以管理员权限运行):code=0x00000005".to_string(),
        ),
    };
    // prepare:该 row 不发票,话术点名"权限/故障档,不是名单也不是已退出"。
    let dir = gate_dir("perr", Some(CAP_ON), Some(MASTER_ON));
    let killer = FakeKiller::new(denied_like.clone(), receipt_ended(4242));
    let prober = Arc::new(FixedProbe {
        outcome: Ok(view(
            "occupied",
            vec![occ("TCP", owner_denied(4321, "svc.exe"))],
            vec![],
        )),
    });
    let eng = Engine {
        probe: Some(prober),
        killer: Some(killer.clone()),
        state_root: Some(dir.clone()),
        book: Arc::new(Book::with_clock(fake_now, kill::TOKEN_TTL_MS)),
    };
    set_now(1000);
    let p = portkill::reply(&eng, "kill.prepare", &json!({ "port": 8090 })).unwrap();
    assert_eq!(p["rows"][0]["killable"], json!(false));
    assert_eq!(
        p["rows"][0]["isProtected"],
        json!(false),
        "故障不许冒充名单命中"
    );
    let says = p["rows"][0]["says"].as_str().unwrap();
    assert!(
        says.contains("权限/故障档") && says.contains("不是名单也不是已退出"),
        "{says}"
    );
    assert!(p["rows"][0]["confirmToken"].is_null());
    std::fs::remove_dir_all(dir).unwrap();

    // execute:带 probe_error 的实况把已烧票的票打回 identity_unavailable,
    // 原话在 probeError 字段逐字在场,且不与 aborted_identity/gone 话术互混。
    let (mut eng2, _k2, dir2) = kill_engine(
        "perr2",
        Some(CAP_ON),
        Some(MASTER_ON),
        live_child(4242),
        receipt_ended(4242),
    );
    let tok = issued_token(&prepare(&eng2));
    let swapped = FakeKiller::new(denied_like, receipt_ended(4242));
    eng2.killer = Some(swapped.clone());
    let v = execute(&eng2, &tok, None);
    assert_eq!(v["stage"], "identity_unavailable");
    assert_eq!(
        v["probeError"].as_str().unwrap(),
        "pid 4321 权限不足,无法打开进程句柄(需要以管理员权限运行):code=0x00000005"
    );
    let s = v["says"].as_str().unwrap();
    assert!(
        s.contains("不是名单拒杀") && s.contains("不是没人占用"),
        "{s}"
    );
    assert!(!s.contains("已不存在"), "故障档话术混进了 gone 的说法:{s}");
    assert_eq!(v["tokenConsumed"], json!(true));
    // 真断言:接缝收到过**零次** kill —— 故障档必须零动作。
    assert_eq!(swapped.kills.lock().unwrap().len(), 0);
    std::fs::remove_dir_all(dir2).unwrap();
}
