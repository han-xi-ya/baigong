//! wifi 的 spec/方言**离线判据闸** —— 零网络、零进程、零系统调用
//! (取数件的真机只读实测在 `bg-win32/tests/wifi.rs`,本闸只投形状与话术)。
//!
//! **为什么不依赖注册**:`pub mod wifi;` 归主会话(MODULES.md §6.5),本闸用 `#[path]`
//! 把 `mod.rs` 直接编进测试 crate(facts/spec 由它自己带进来),配 `registry`/`trait_`
//! 别名模块与同形 `register_module!` 替身解路径引用(形制逐字照 `portkill_spec.rs`)。
//! 注册行落地后换成 `use bg_modules::wifi::{self, facts, spec};` 即可,判据一字不改。
//!
//! # 本闸钉什么(逐条对任务书红线)
//! 1. **只读三层钉**(照 piclite/portkill 的三层形状):词表闸(声明动词零写形状)→
//!    分派面闸(一切其它方法名机械拒)→ 下发全文扫(每份 JSON 的每个键每串 + Err 文本扫谎报表);
//! 2. **连 Unwired 都不标**:四份下发 JSON 与缺件 Err 文本里 `wired`/`unwired` 两个词零出现;
//! 3. **四件事四套话术**:`saved/vacant/no-interface/unreadable` 四键互不相同、says 互不相同、
//!    各点名自己不是什么;`Spawn` 走 Err 侧,不产任何 Ok 档;
//! 4. **隐私**:密钥原文只准住在 `rows[].password`(present 档)一格;
//!    拒语不回显载荷;args 全形状忽略且不回显;
//! 5. **无缓存**:两次查询 = 两次接缝调用;
//! 6. **声明面是 facts 的投影**,不是第二份抄写;能力位空表(红线 5 不接闸)。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_modules::trait_::{Module, ModuleKind};
use serde_json::{json, Value};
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

#[path = "../src/wifi/mod.rs"]
mod wifi;

use wifi::{facts, report, spec, Engine, ProfileView, ReportView, Wifi, WifiProbe};

// ---------------------------------------------------------------------------
// 假探针(判据专用;真探针由装配根接 bg-win32,今天未接线是事实而非欠隐藏)
// ---------------------------------------------------------------------------

struct FixedProbe {
    outcome: Result<ReportView, String>,
}

impl WifiProbe for FixedProbe {
    fn query(&self) -> Result<ReportView, String> {
        self.outcome.clone()
    }
}

struct CountingProbe {
    hits: Arc<AtomicUsize>,
}

impl WifiProbe for CountingProbe {
    fn query(&self) -> Result<ReportView, String> {
        self.hits.fetch_add(1, Ordering::SeqCst);
        Ok(ReportView {
            verdict: "vacant",
            rows: Vec::new(),
            says: "枚举成功,确为 0 个".into(),
        })
    }
}

const SECRET: &str = "hunter2-demo";

fn row(ssid: &str, tier: &'static str, password: Option<&str>, key_says: &str) -> ProfileView {
    ProfileView {
        ssid: ssid.into(),
        security: Some("WPA2-Personal".into()),
        key_tier: tier,
        password: password.map(str::to_string),
        key_says: key_says.to_string(),
    }
}

fn saved_view() -> ReportView {
    ReportView {
        verdict: "saved",
        rows: vec![
            row("寒夕", "present", Some(SECRET), ""),
            row(
                "CU_j5dD_5G",
                "absent",
                None,
                "该网络没有密码(开放网络):确无,不是读不出",
            ),
        ],
        says: "本机有 2 份已保存的 WiFi 配置".into(),
    }
}

fn view(verdict: &'static str, says: &str) -> ReportView {
    ReportView {
        verdict,
        rows: Vec::new(),
        says: says.into(),
    }
}

fn wired(report: Result<ReportView, String>) -> Engine {
    Engine::with(Arc::new(FixedProbe { outcome: report }))
}

fn query(eng: &Engine) -> Result<Value, String> {
    wifi::reply(eng, "wifi.query", &json!({}))
}

/// 除 `ssid`/`password` 两枚**数据键的值**外,收集 JSON 里全部键名与串值(键名本身照收:
/// "ssid"/"password" 两个键名不在禁表,值才是机器数据)。例外成文理由:ssid 是用户路由器的
/// 名字、password 是凭据原文,都是机器数据不是百工话术;话术字段(键名、says/keySays/mask/
/// commands…)必须全净 —— 数据键的隐私由专门判据(`secret_lives_only_in_the_password_field`)
/// 另钉,不靠这条扫描兜。
fn walk_phrasing(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                out.push(k.clone());
                if k == "ssid" || k == "password" {
                    continue;
                }
                walk_phrasing(val, out);
            }
        }
        Value::Array(arr) => {
            for e in arr {
                walk_phrasing(e, out);
            }
        }
        Value::String(s) => out.push(s.clone()),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// 红线 1 第一层:词表闸 —— 声明面零写形状动词
// ---------------------------------------------------------------------------

#[test]
fn declared_verbs_contain_no_write_or_hosted_action() {
    for declared in spec::QUERY_VERBS {
        for forbidden in spec::FORBIDDEN_DECLARATIONS {
            assert!(
                !declared.contains(forbidden),
                "声明动词 {declared} 命中禁表 {forbidden}"
            );
        }
    }
    for required in ["wifi.query", "wifi.plan", "wifi.sensitivity"] {
        assert!(
            spec::QUERY_VERBS.contains(&required),
            "缺声明动词 {required}"
        );
    }
    assert_eq!(
        spec::QUERY_VERBS.len(),
        3,
        "本家方法面恒三颗,扩面须改判据再批"
    );
    // 字段表零执行/授权键(没有任何键能读出"可连接/可忘记/需授权")。
    for forbidden in ["wired", "unwired", "success", "needElevate", "canConnect"] {
        assert!(
            !facts::ROW_FIELDS.contains(&forbidden) && !facts::VERDICT_KEYS.contains(&forbidden),
            "字段/档位表混进越界键 {forbidden}"
        );
    }
    // 能力位空表(D58①:Wifi 是 ReadOnly 档,声明非空反而造假)。
    assert!(spec::CAPABILITIES.is_empty(), "只读档不许声明能力位");
    // 取数面命令表只有两条 show(旧仓两证;出现 set/delete/add/connect 即本条报红)。
    for cmd in facts::NETSH_COMMANDS {
        for verb in ["set", "delete", "add", "connect", "disconnect"] {
            assert!(
                !cmd.split_whitespace().any(|w| w == verb),
                "命令表混进写动词 {verb}:{cmd}"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 红线 1 第二层:分派面闸 —— 一切其它方法名机械拒
// ---------------------------------------------------------------------------

#[test]
fn dispatch_refuses_every_other_method_mechanically() {
    let eng = wired(Ok(saved_view()));
    let denied: Vec<String> = spec::FORBIDDEN_DECLARATIONS
        .iter()
        .map(|s| s.to_string())
        .chain(
            spec::WIFI_WRITE_VERBS.iter().map(|s| s.to_string()).chain(
                [
                    "",
                    "wifi",
                    "wifi.detail",
                    "wifi.list",
                    "WIFI.QUERY",
                    "wifi.query ",
                    "netsh",
                    "port.query",
                    "kill.prepare",
                ]
                .map(str::to_string),
            ),
        )
        .collect();
    for verb in denied {
        let err =
            wifi::reply(&eng, &verb, &json!({})).expect_err(&format!("方法名 {verb} 竟被受理")[..]);
        assert!(
            err.contains("unknown wifi dialect method"),
            "{verb}: 拒语不该是别的形状:{err}"
        );
    }
}

// ---------------------------------------------------------------------------
// 红线 1/2 第三层:下发全文扫谎报话术 + Unwired 零出现
// ---------------------------------------------------------------------------

/// 谎报话术表(红线 1 的"宣称面"禁词;英文子串按形状匹配,中文按词)。
const FALSE_CLAIMS: &[&str] = &[
    "wired",
    "unwired",
    "connect",
    "disconnect",
    "forget",
    "已连接",
    "可连接",
    "已断开",
    "已删除",
    "已忘记",
    "明文显示",
    "默认明文",
    "自动显示密码",
    "success",
];

fn sweep(json: &Value, where_: &str) {
    let mut texts = Vec::new();
    walk_phrasing(json, &mut texts);
    for text in &texts {
        // 家族 id "wifi" 是词表自伤源(方法名 wifi.query 含 "wifi"),剥掉后再扫。
        let hay = text
            .replace("wifi", "")
            .replace("WIFI", "")
            .replace("wlan", "");
        for claim in FALSE_CLAIMS {
            assert!(
                !hay.contains(claim),
                "{where_} 的串命中谎报话术「{claim}」:{text}"
            );
        }
    }
}

#[test]
fn every_dialect_reply_sweeps_clean_and_bears_no_wiring_label() {
    // 已接四档 + 未接两态,五台引擎 × 三方法全扫。
    let states = [
        wired(Ok(saved_view())),
        wired(Ok(view("vacant", "枚举成功,确为 0 个配置,不是读不出"))),
        wired(Ok(view(
            "no-interface",
            "这台没有无线网卡,或 wlansvc 未运行:本机形态,不是失败",
        ))),
        wired(Ok(view(
            "unreadable",
            "netsh 输出读不出:读不出不等于没有配置",
        ))),
        Engine::detached(),
    ];
    for eng in &states {
        for method in spec::QUERY_VERBS {
            if let Ok(v) = wifi::reply(eng, method, &json!({})) {
                sweep(&v, method);
            }
        }
        // Err 面(缺件/子进程)同样在扫射范围:错误串会进日志面。
        for err in [
            wifi::reply(eng, "wifi.query", &json!({})),
            wifi::reply(eng, "wifi.set", &json!({})),
        ]
        .into_iter()
        .filter_map(|r| r.err())
        {
            for claim in FALSE_CLAIMS {
                assert!(!err.contains(claim), "Err 文本命中「{claim}」:{err}");
            }
        }
    }
    // 未接线态**没有任何 Ok 档可走**,也没有 unwired 键:屏上的话只有 Err 一条通道。
    let detached_err =
        wifi::reply(&Engine::detached(), "wifi.query", &json!({})).expect_err("未接线不许产结果");
    assert!(detached_err.contains("未接线"), "{detached_err}");
    for item in facts::WIRING_ITEMS {
        assert!(detached_err.contains(item), "缺件清单少了:{item}");
    }
    // DECL/ENTRY 的对外串同口径扫(描述原句含「明文密码」,是内容事实 —— 扫「明文显示」类宣称)。
    let d = spec::decl();
    for text in [
        d.description_full,
        d.privacy,
        d.readonly_reserved,
        d.cache,
        d.process,
        d.gate,
        facts::HANXI_NAME,
        spec::ENTRY.description,
    ] {
        for claim in ["wired", "unwired", "明文显示", "默认明文", "自动显示密码"] {
            assert!(!text.contains(claim), "声明面话术命中「{claim}」:{text}");
        }
    }
}

// ---------------------------------------------------------------------------
// 红线 2:四档互不折叠(says/键值/Err 侧三层)
// ---------------------------------------------------------------------------

#[test]
fn the_four_states_never_collapse_into_each_other() {
    let vacant = wifi::reply(&wired(Ok(view("vacant", "s1"))), "wifi.query", &json!({})).unwrap();
    let saved = wifi::reply(&wired(Ok(saved_view())), "wifi.query", &json!({})).unwrap();
    let no_if = wifi::reply(
        &wired(Ok(view("no-interface", "s2"))),
        "wifi.query",
        &json!({}),
    )
    .unwrap();
    let unread = wifi::reply(
        &wired(Ok(view("unreadable", "s3"))),
        "wifi.query",
        &json!({}),
    )
    .unwrap();
    let keys: Vec<&str> = [
        &vacant["verdict"],
        &saved["verdict"],
        &no_if["verdict"],
        &unread["verdict"],
    ]
    .into_iter()
    .map(|v| v.as_str().unwrap())
    .collect();
    assert_eq!(keys, ["vacant", "saved", "no-interface", "unreadable"]);
    for i in 0..keys.len() {
        for j in i + 1..keys.len() {
            assert_ne!(keys[i], keys[j]);
        }
    }
    // 0 条行只在 vacant 档成立;unreadable/no-interface 就算行也是空也不许自称确无。
    assert_eq!(vacant["rows"].as_array().unwrap().len(), 0);
    assert!(facts::VERDICT_KEYS.contains(&"vacant"));
    // 子进程起不来 = Err 侧,不产任何 Ok JSON(把它演成 vacant 是本闸头号防坠)。
    let spawn_err = wifi::reply(
        &wired(Err("查询子进程起不来:netsh 无法执行(参数无效)".into())),
        "wifi.query",
        &json!({}),
    );
    match spawn_err {
        Err(e) => assert!(e.contains("子进程"), "Err 原话透传:{e}"),
        Ok(v) => panic!("子进程档被折成了 Ok 档:{v}"),
    }
    // 档位键表与取数件四档一致(漂移即红;`no-interface` 是数据形态、`unreadable` 是读失败)。
    assert_eq!(facts::VERDICT_KEYS.len(), 4);
    assert!(!facts::VERDICT_KEYS.contains(&"unwired"), "红线 1 复扫");
}

// ---------------------------------------------------------------------------
// 红线 3:隐私与注入面
// ---------------------------------------------------------------------------

#[test]
fn secret_lives_only_in_the_password_field() {
    let v = wifi::reply(&wired(Ok(saved_view())), "wifi.query", &json!({})).unwrap();
    // 恰好在 rows[0].password 出现一次,别处零出现。
    assert_eq!(v["rows"][0]["password"].as_str(), Some(SECRET));
    assert_eq!(v["rows"][1]["password"], Value::Null);
    let mut all = Vec::new();
    walk_phrasing(&v, &mut all);
    // walk 跳过了 password,若还有任何串带着密钥 = 泄漏旁路。
    for s in &all {
        assert!(!s.contains(SECRET), "密钥原文漏进了话术串:{s}");
    }
    // says/keySays/plan/sensitivity 全文再扫一遍(含被 walk 跳过的值,逐点验)。
    assert!(!v["says"].as_str().unwrap().contains(SECRET));
    assert!(!v["rows"][0]["keySays"].as_str().unwrap().contains(SECRET));
    for m in ["wifi.plan", "wifi.sensitivity"] {
        let j = wifi::reply(&wired(Ok(saved_view())), m, &json!({})).unwrap();
        let mut texts = Vec::new();
        walk_strings(&j, &mut texts);
        for t in texts {
            assert!(!t.contains(SECRET), "{m} 漏了密钥:{t}");
        }
    }
    // 非 present 档的 password 恒 null(屏侧 tone==3 只对 present 行有意义)。
    for tier in ["absent", "protected", "unreadable", "refused"] {
        let v = report(&ReportView {
            verdict: "saved",
            rows: vec![row("x", tier, None, "档位话术")],
            says: String::new(),
        });
        assert_eq!(v["rows"][0]["password"], Value::Null, "{tier} 档不许带值");
    }
}

#[test]
fn args_are_ignored_and_never_echoed() {
    // 本家无参数通道:任何 args 形状都不改行为、不进回执、不进拒语。
    let eng = wired(Ok(saved_view()));
    let payloads: Vec<Value> = vec![
        json!({}),
        json!({"level": "overview"}),
        json!({"name": "evil-ssid\";`|&"}),
        json!({"profile": "x"}),
        Value::Null,
        json!("any"),
        json!([1, 2]),
    ];
    for p in payloads {
        let v = wifi::reply(&eng, "wifi.query", &p).expect("args 不许改变受理");
        assert_eq!(v["verdict"], "saved");
        let mut texts = Vec::new();
        walk_strings(&v, &mut texts);
        for t in texts {
            for frag in [';', '`', '&', '|', '"'] {
                assert!(
                    !t.contains(frag),
                    "回执回显了注入形状字符 {frag:?}(载荷 {p}):{t}"
                );
            }
        }
    }
}

#[test]
fn refused_payload_name_never_rides_the_phrasing_channel() {
    // 引擎把过不了闸的名字落在 ssid(数据键),拒语 keySays 是静态串:
    // 载荷子串在话术通道(除 ssid 外)零出现 —— 注入面白名单的"不回显"由数据键边界钉死。
    let evil = "x`;whoami|\"y";
    let v = wifi::report(&ReportView {
        verdict: "saved",
        rows: vec![row(
            evil,
            "refused",
            None,
            "该名称含不能作为查询参数的字符,未发起密码查询(拒绝原因不回显名称本身)",
        )],
        says: String::new(),
    });
    let mut texts = Vec::new();
    walk_phrasing(&v, &mut texts); // 跳过 ssid/password 两枚数据键
    for t in &texts {
        assert!(!t.contains(evil), "话术通道回显了载荷:{t}");
        assert!(!t.contains("whoami"), "拒语里漏进了名字片段:{t}");
    }
    assert_eq!(v["rows"][0]["ssid"].as_str(), Some(evil)); // 名字仍可见(名单诚实性),只在数据键里。
}

// ---------------------------------------------------------------------------
// 红线 4:无缓存(接缝计数)
// ---------------------------------------------------------------------------

#[test]
fn two_queries_are_two_real_reads() {
    let hits = Arc::new(AtomicUsize::new(0));
    let eng = Engine::with(Arc::new(CountingProbe { hits: hits.clone() }));
    query(&eng).unwrap();
    query(&eng).unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 2, "两次查询必须起两次真读");
}

// ---------------------------------------------------------------------------
// 形状与单源
// ---------------------------------------------------------------------------

#[test]
fn report_projection_keys_match_the_declared_field_table() {
    let v = wifi::reply(&wired(Ok(saved_view())), "wifi.query", &json!({})).unwrap();
    let row = v["rows"].as_array().unwrap()[0].as_object().unwrap();
    let keys: Vec<&String> = row.keys().collect();
    let want: Vec<&str> = facts::ROW_FIELDS.to_vec();
    assert_eq!(
        keys.len(),
        want.len(),
        "行键数与字段表分家:{keys:?} vs {want:?}"
    );
    for k in want {
        assert!(row.contains_key(k), "字段表键 {k} 没进投影");
    }
    // plan 暴露的取值域与 facts 单源一致(漂移 = 屏上表与档位表分家)。
    let plan = wifi::reply(&Engine::detached(), "wifi.plan", &json!({})).unwrap();
    assert_eq!(plan["verdicts"], json!(facts::VERDICT_KEYS));
    assert_eq!(plan["keyTiers"], json!(facts::KEY_TIER_KEYS));
    assert_eq!(plan["mask"]["tone"], json!(facts::MASK_TONE));
}

#[test]
fn entry_and_decl_are_projections_of_facts_not_second_transcriptions() {
    let d = spec::decl();
    assert_eq!(d.id, facts::HANXI_ID);
    assert_eq!(d.name_cn, facts::HANXI_NAME);
    assert_eq!(d.module_version, facts::HANXI_MODULE_VERSION);
    assert_eq!(d.description_full, facts::HANXI_DESCRIPTION);
    assert_eq!(d.nav_order, facts::NAV_ORDER);
    assert_eq!(d.nav_route, facts::NAV_ROUTE);
    assert_eq!(spec::ENTRY.description, facts::HANXI_DESCRIPTION); // 零裁剪偏离:逐字直录
    assert_eq!(spec::ENTRY.name_cn, facts::HANXI_NAME);
    assert_eq!(spec::ENTRY.category, "network"); // catalog.go:622 + module.go:52 两证
                                                 // 描述形态闸预演(registry 的同款要求,本家必须今天就能过):含空格、≠ name_cn。
    assert!(spec::ENTRY.description.contains(' '));
    assert_ne!(spec::ENTRY.description, spec::ENTRY.name_cn);
}

#[tokio::test]
async fn module_surface_is_native_without_spec_and_refuses_write_verbs() {
    let m = Wifi;
    assert!(matches!(m.kind(), ModuleKind::Native));
    assert!(
        m.spec().is_none(),
        "自建轨的接管裁决:spec() 必须 None(D57a)"
    );
    // 未接线(测试进程真状态)的 rpc 面:query 吃 Err 带缺件清单,plan 给数据,执行词被拒。
    let err = m.rpc("wifi.query", json!({})).await.unwrap_err();
    assert!(err.to_string().contains("未接线"), "{err}");
    let plan = m.rpc("wifi.plan", json!({})).await.unwrap();
    assert_eq!(plan["fields"], json!(facts::ROW_FIELDS));
    assert!(m.rpc("wifi.connect", json!({})).await.is_err());
    assert!(m.rpc("wifi.delete", json!({"ssid": "x"})).await.is_err());
}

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
