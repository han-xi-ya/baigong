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
//!    (`safe_log_line`)不在方言的投影面里(路径"只上屏不入日志"的两通道分家声明在场)。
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

/// 执行话术词表(谎报族 + 执行档动词族;"已结束/可以杀"是任务书点名档)。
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
    "terminate",
    "Terminate",
    "kill",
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
