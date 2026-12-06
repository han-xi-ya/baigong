//! publicip 的**离线判据闸** —— 零真网络、零进程:四态全由假探针构造各态样本
//! (任务书红线③;真出网一条今天不存在于本文件,汇报里说明"没跑过真网")。
//!
//! **为什么不依赖注册**:`pub mod publicip;` 归主会话(R 条目),本闸用 `#[path]` 把
//! `mod.rs` 直接编进测试 crate,配 `registry`/`trait_` 别名模块与同形 `register_module!`
//! 替身解路径引用(形制逐字照 `tests/quicklook_spec.rs`/`tests/portkill_spec.rs`)。
//! 注册行落地后替身三件换成 `use bg_modules::publicip;` 一行即可,**判据一字不改**。
//!
//! # 本闸钉什么(逐条对任务书三条硬口径)
//! 1. **四态不互混**:源答了/超时/答得不一样(族级 differing)/全部不可达(整段 Err)
//!    各套话术各归各位;Err 串开头即"判不了"、逐源明细齐、永不出现把"查不到"演成
//!    "没有出口 IP"的形态;空表在协议上不存在;
//! 2. **双闸形状(Network 档一键)**:关闸/坏档/缺目录三条路**零 GET**(fake 计数钉死),
//!    拒因 = `Decision` Display 原文全等(拿 capswitch 的 `to_string()` 对,不抄第二份字面量);
//!    开闸才探;plan/sensitivity 本机投影不吃闸;
//! 3. **取消零残留**:取消在源边界掐断,已探计数如实、整份作废回 Err、无半行表;
//!    在途位换 run 换发,旧毒不沾新轮;
//! 4. **顺序与出处**:逐源全探不短路(hanxi 短路被本家刻意改掉,裁决在 facts)、
//!    源清单与默认顺序逐字对 hanxi `service.go:70-76/:81-84`;
//! 5. **解析不造假**:v4 数字串不折假地址、v6 映射/兼容形态不冒充、规范化让同址异写
//!    合并为一致(不一致判据的地基)。
#![allow(dead_code)] // facts 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bg_artifact::Cancel;
use bg_kernel::capswitch::{check as cap_check, Capability, Decision};
use bg_modules::trait_::Module;
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里(注册行归主会话,
    // 但方言的 rpc 面必须在**本波**就被判据咬住)。
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身(quicklook_spec.rs:50-61 原文)。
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

#[path = "../src/publicip/mod.rs"]
mod publicip;

use publicip::diag::{Engine, ProbeFail, RemoteProbe};
use publicip::facts;

// ---------------------------------------------------------------------------
// 假探针
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum Scripted {
    Body(&'static str),
    Timeout,
    Fail(&'static str),
}

/// 计划表驱动:**按调用序号**给档(v4 六源先、v6 四源后 —— 与引擎逐源顺序同构)。
/// 序号化而不是 URL 化,是因为 `https://icanhazip.com` 在两族清单**各出现一次**
/// (hanxi service.go:75/:84 原状):真实世界同一 URL 两族各答各的,URL 键表会把
/// 第二次查询覆盖成第一次的剧本 —— 序号表天然不犯这个错。
/// `cancel_after = Some(k)` = 第 k 次调用返回后掐取消位。
struct Fake {
    plan: Vec<Scripted>,
    cancel: Cancel,
    cancel_after: Option<usize>,
    calls: Mutex<Vec<String>>,
}

impl Fake {
    fn new(plan: Vec<Scripted>, cancel: Cancel) -> Self {
        Self {
            plan,
            cancel,
            cancel_after: None,
            calls: Mutex::new(Vec::new()),
        }
    }
    fn call_count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl RemoteProbe for Fake {
    fn get(&self, url: &str, _cancel: &Cancel) -> Result<String, ProbeFail> {
        let n = {
            self.calls.lock().unwrap().push(url.to_string());
            self.calls.lock().unwrap().len()
        };
        if self.cancel_after == Some(n) {
            self.cancel.cancel();
        }
        let scripted = self
            .plan
            .get(n - 1)
            .cloned()
            .unwrap_or(Scripted::Fail("剧本长度不够(测试自身漏配)"));
        match scripted {
            Scripted::Body(b) => Ok(b.to_string()),
            Scripted::Timeout => Err(ProbeFail::Timeout),
            Scripted::Fail(m) => Err(ProbeFail::Failed(m.to_string())),
        }
    }
}

/// 两族全灭的剧本(超时/没答上混排,10 源全不同话)。
fn plan_all_dead() -> Vec<Scripted> {
    let total = facts::PROVIDERS_V4.len() + facts::PROVIDERS_V6.len();
    (0..total)
        .map(|i| {
            if i % 2 == 0 {
                Scripted::Timeout
            } else {
                Scripted::Fail("bad status 503")
            }
        })
        .collect()
}

fn plan_all_alive(v4: &'static str, v6: &'static str) -> Vec<Scripted> {
    let mut p: Vec<Scripted> = facts::PROVIDERS_V4
        .iter()
        .map(|_| Scripted::Body(v4))
        .collect();
    p.extend(facts::PROVIDERS_V6.iter().map(|_| Scripted::Body(v6)));
    p
}

/// 全 Timeout 底 + 按序号覆写(序号 < 6 落 v4 族,≥6 落 v6 族)。
fn script(pairs: &[(usize, Scripted)]) -> Vec<Scripted> {
    let total = facts::PROVIDERS_V4.len() + facts::PROVIDERS_V6.len();
    let mut p: Vec<Scripted> = vec![Scripted::Timeout; total];
    for (i, s) in pairs {
        p[*i] = s.clone();
    }
    p
}

// ---------------------------------------------------------------------------
// 夹具(闸目录:OS 临时目录,测尾删净 —— 硬规矩②)
// ---------------------------------------------------------------------------

const CAPS_ON: &str = r#"{"version":1,"grants":{"publicip":true}}"#;
const CAPS_OFF: &str = r#"{"version":1,"grants":{"publicip":false}}"#;

fn gate_dir(tag: &str, grants: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("baigong-publicip-gate-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(g) = grants {
        std::fs::write(dir.join("capabilities.json"), g).unwrap();
    }
    dir
}

fn fake_now() -> u64 {
    1_700_000_000_000
}

/// 已接闸 + 已接腿的运行引擎;返回 (引擎, 探针句柄, 临时目录[供清场])。
fn wired(tag: &str, grants: Option<&str>, plan: Vec<Scripted>) -> (Engine, Arc<Fake>, PathBuf) {
    let dir = gate_dir(tag, grants);
    let cancel = Cancel::new();
    let fake = Arc::new(Fake::new(plan, cancel.clone()));
    let eng = Engine {
        probe: Some(fake.clone()),
        state_root: Some(dir.clone()),
        cancel,
        now: fake_now,
    };
    (eng, fake, dir)
}

fn query(eng: &Engine) -> Result<Value, String> {
    publicip::reply(eng, "ip.query", &json!({}))
}

// ===========================================================================
// ① 四态话术互不混 + 全不可达走 Err
// ===========================================================================

#[test]
fn all_unreachable_is_err_judging_impossible_never_an_empty_answer() {
    let (eng, fake, dir) = wired("aldead", Some(CAPS_ON), plan_all_dead());
    let r = query(&eng);
    let err = match r {
        Err(e) => e,
        Ok(v) => panic!("两族全灭必须整段 Err,拿到 Ok: {v}"),
    };
    // 开头即"判不了";任务书红线:不许演成"没有出口 IP"——串里只允许那句否定式。
    assert!(err.starts_with("判不了"), "Err 必须以『判不了』开头: {err}");
    assert!(err.contains("这不是「没有出口 IP」"));
    // 逐源明细:10 个源全在场,超时/没答上两种成因各归各词(照抄 hanxi errors.Join 精神)。
    for (url, _) in facts::PROVIDERS_V4.iter().chain(facts::PROVIDERS_V6) {
        assert!(err.contains(url), "逐源明细漏了 {url}");
    }
    assert!(err.contains("=timeout") && err.contains("=error"));
    assert_eq!(fake.call_count(), 10, "全灭剧本应当逐源全探");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn timeout_error_garbage_empty_are_four_different_row_phrases() {
    // v4 族五档全上(0 超时/1 没答上/2 乱答/3 空答/4 答了/5 超时),v6 族全超时。
    let p = script(&[
        (1, Scripted::Fail("bad status 503")),
        (2, Scripted::Body("<html>rate limited</html>")),
        (3, Scripted::Body("   ")),
        (4, Scripted::Body("9.9.9.9")),
    ]);
    let (eng, fake, dir) = wired("fourrows", Some(CAPS_ON), p);
    let v = query(&eng).expect("v4 有一答即非全灭");
    let rows = v["v4"]["sources"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    let words: Vec<&str> = rows
        .iter()
        .map(|r| r["outcome"].as_str().unwrap())
        .collect();
    assert_eq!(
        words,
        vec!["timeout", "error", "unparsed", "empty", "answered", "timeout"]
    );
    // 四套话术各咬各的串,互不顶替。
    assert_eq!(rows[0]["detail"], facts::PH_ROW_TIMEOUT);
    let d1 = rows[1]["detail"].as_str().unwrap();
    assert!(
        d1.starts_with("没答上") && d1.contains("bad status 503"),
        "{d1}"
    );
    let d2 = rows[2]["detail"].as_str().unwrap();
    assert!(
        d2.starts_with(facts::PH_ROW_UNPARSED) && d2.contains("rate limited"),
        "{d2}"
    );
    assert_eq!(rows[3]["detail"], facts::PH_ROW_EMPTY);
    assert_eq!(rows[4]["ip"], "9.9.9.9");
    // v6 全灭(无剧本 = 探针计划外拒…不,该族未配 → Fail):族档 unreachable,整段仍 Ok。
    assert_eq!(v["v6"]["verdict"], facts::FAMILY_UNREACHABLE);
    assert_eq!(v["partial"], json!(true));
    assert!(v["publicIpv6"].is_null());
    assert!(
        v["says"].as_str().unwrap().contains("Info 档同判"),
        "单族失败 = 只留痕不报错(hanxi :180)"
    );
    // "unreachable" 与"unwired"字面分家(portkill unwired_is_never_vacant 同纪律)。
    assert_ne!(facts::FAMILY_UNREACHABLE, "unwired");
    assert!(v["v6"]["says"]
        .as_str()
        .unwrap()
        .contains(facts::PH_FAMILY_UNREACHABLE));
    assert_eq!(fake.call_count(), 10);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn inconsistent_sources_are_listed_never_picked() {
    let mut plan = plan_all_alive("1.1.1.1", "2001:db8::1");
    plan[2] = Scripted::Body("9.9.9.9"); // 第三个 v4 源投反对票
    let (eng, _fake, dir) = wired("differ", Some(CAPS_ON), plan);
    let v = query(&eng).expect("有解可屏");
    assert_eq!(v["v4"]["verdict"], facts::FAMILY_DIFFERING);
    // 硬口径①"不许挑一个当答案":族答案与兼容位单源**双双为 null**。
    assert!(
        v["publicIpv4"].is_null(),
        "differing 时 publicIpv4 必须 null,不许选代表"
    );
    assert!(v["sourceV4"].is_null());
    let rows = v["v4"]["sources"].as_array().unwrap();
    let listed: Vec<&str> = rows.iter().filter_map(|r| r["ip"].as_str()).collect();
    assert!(
        listed.contains(&"1.1.1.1") && listed.contains(&"9.9.9.9"),
        "两个异议都得原样在场: {listed:?}"
    );
    // 六源全应答(5 票 1.1.1.1 + 1 票 9.9.9.9):应答源**逐源列**,不是只列多数派。
    assert_eq!(
        v["v4"]["answerSources"].as_array().unwrap().len(),
        6,
        "应答源逐源列"
    );
    let says = v["says"].as_str().unwrap();
    assert!(
        says.contains("IPv4多源不一致") && says.contains("不选代表"),
        "{says}"
    );
    // v6 一致,不受牵连。
    assert_eq!(v["publicIpv6"], "2001:db8::1");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn same_address_spelled_differently_is_consistency_not_conflict() {
    // 规范化地基:前导零/大小写/压缩形态的异写同值 → answered,不是 differing
    // (否则每个源拼写差异都会把正常网络判成"多源不一致",判据③就失灵了)。
    let plan = script(&[
        (0, Scripted::Body(" 1.02.3.004 ")),
        (1, Scripted::Body("1.2.3.4")),
        (2, Scripted::Body("answer: 1.2.3.4\n")),
        (6, Scripted::Body("2001:0DB8::0001\n")),
        (7, Scripted::Body("[2001:db8:0:0:0:0:0:1],")),
    ]);
    let (eng, _f, dir) = wired("canon", Some(CAPS_ON), plan);
    let v = query(&eng).expect("ok");
    assert_eq!(v["v4"]["verdict"], facts::FAMILY_ANSWERED);
    assert_eq!(v["publicIpv4"], "1.2.3.4", "规范化让前导零异写合并");
    assert_eq!(v["v6"]["verdict"], facts::FAMILY_ANSWERED);
    assert_eq!(v["publicIpv6"], "2001:db8::1", "大小写/补零/剥括号三写同址");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_source_is_probed_never_short_circuited() {
    // 首个源就答了,其余九个也必须被探(不一致判据的前提;对 hanxi :201 短路的已裁偏离)。
    let mut plan = plan_all_alive("5.5.5.5", "2001:db8::5");
    plan[3] = Scripted::Body("6.6.6.6");
    let (eng, fake, dir) = wired("noshort", Some(CAPS_ON), plan);
    let v = query(&eng).unwrap();
    assert_eq!(fake.call_count(), 10);
    let calls = fake.calls();
    let expect: Vec<String> = facts::PROVIDERS_V4
        .iter()
        .chain(facts::PROVIDERS_V6)
        .map(|(u, _)| u.to_string())
        .collect();
    assert_eq!(
        calls, expect,
        "逐源顺序 = 登记清单默认序(hanxi service.go:70-76/:81-84)"
    );
    // 第 4 源的异议把 v4 打成 differing——短路形状下这条永远测不出来。
    assert_eq!(v["v4"]["verdict"], facts::FAMILY_DIFFERING);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn empty_provider_list_is_configuration_accident_never_fake_success() {
    // hanxi service.go:210-212 空表防御的百工等价:空清单 → unreachable,不产假答案。
    // (公共 API 走 const 清单到不了这一支,故判据直喂 `run_family` —— pub 的唯一理由。)
    let cancel = Cancel::new();
    let fake = Fake::new(Vec::new(), cancel.clone());
    let run =
        publicip::diag::run_family(&fake, &cancel, &[] as &[(&'static str, &'static str)], 4, 0)
            .expect("空清单不是 Err 是判不了档");
    assert_eq!(run.family, "v4");
    assert_eq!(run.verdict, facts::FAMILY_UNREACHABLE);
    assert!(run.answer.is_none());
    assert!(run.says().contains("配置事故"), "{}", run.says());
}

/// >120 字符且带换行的正文(截断与压平的被试:压平后仍远超上限)。
const SPAM_PAGE: &str = "限流页第一行\n第二行 一二三四五六七八九十二一二三四五六七八九十三一二三四五六七八九十四一二三四五六七八九十五一二三四五六七八九十六一二三四五六七八九十七一二三四五六七八九十八一二三四五六七八九十九一二三四五六七八百一十一一二三四五六七八百一十二一二三四五六七八百一十三\n尾巴";

#[test]
fn unparsed_excerpt_is_truncated_and_flattened() {
    let mut plan = plan_all_alive("8.8.8.8", "2001:db8::8");
    plan[2] = Scripted::Body(SPAM_PAGE);
    let (eng, _f, dir) = wired("excerpt", Some(CAPS_ON), plan);
    let v = query(&eng).unwrap();
    let d = v["v4"]["sources"][2]["detail"].as_str().unwrap();
    assert!(!d.contains('\n'), "摘录必须压平换行");
    assert!(
        d.chars().count() <= facts::EXCERPT_MAX_CHARS + facts::PH_ROW_UNPARSED.chars().count() + 2,
        "摘录必须截断: {} 字符",
        d.chars().count()
    );
    assert!(d.ends_with('…'), "超长正文以省略号收口: {d}");
    assert!(
        SPAM_PAGE.chars().count() > facts::EXCERPT_MAX_CHARS,
        "被试必须真的超长"
    );
    let _ = std::fs::remove_dir_all(dir);
}

// ===========================================================================
// ② 双闸形状(Network 档:闸先于腿,拒因原文零折叠)
// ===========================================================================

#[test]
fn gate_not_granted_refuses_with_verbatim_decision_and_zero_gets() {
    let (eng, fake, dir) = wired("nocaps", None, plan_all_alive("1.1.1.1", "::2"));
    let v = query(&eng).expect("闸拒不演 Err,是屏上拒语");
    assert_eq!(v["stage"], "gate");
    assert_eq!(v["ok"], json!(false));
    // 拒因 = Decision Display **原文**全等(拿 capswitch 现算的串对,不抄第二份字面量)。
    let want = cap_check(&dir, Capability::PublicIp).to_string();
    assert_eq!(v["decision"], want);
    assert_eq!(want, Decision::NotGranted.to_string());
    assert_eq!(v["says"], format!("{}{want}", facts::PH_GATE));
    assert_eq!(v["probeCalls"], json!(0));
    assert!(fake.calls().is_empty(), "关闸连一个 GET 都不许发");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn gate_key_false_is_refused_before_any_get() {
    let (eng, fake, dir) = wired("capsoff", Some(CAPS_OFF), plan_all_alive("1.1.1.1", "::2"));
    let v = query(&eng).unwrap();
    assert_eq!(v["stage"], "gate");
    assert_eq!(v["decision"], Decision::NotGranted.to_string());
    assert!(fake.calls().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn gate_bad_file_refuses_untrusted_verbatim_never_silently() {
    let (eng, fake, dir) = wired(
        "badcaps",
        Some("{ 不是 json"),
        plan_all_alive("1.1.1.1", "::2"),
    );
    let v = query(&eng).unwrap();
    assert_eq!(v["stage"], "gate");
    let d = cap_check(&dir, Capability::PublicIp);
    assert!(
        matches!(d, Decision::GrantUntrusted(_)),
        "夹具应产出不可采信档,得 {d:?}"
    );
    assert_eq!(v["decision"], d.to_string());
    assert!(v["decision"]
        .as_str()
        .unwrap()
        .starts_with("授权档不可采信"));
    assert!(fake.calls().is_empty(), "坏档 = 全拒,不是放行");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn gate_state_root_missing_is_fail_closed_unwired() {
    // 已接腿、没接闸目录:闸无法回答 = 拒,且说缺哪件(与"关闸"两档话术分家)。
    let cancel = Cancel::new();
    let fake = Arc::new(Fake::new(plan_all_alive("1.1.1.1", "::2"), cancel.clone()));
    let eng = Engine {
        probe: Some(fake.clone()),
        state_root: None,
        cancel,
        now: fake_now,
    };
    let v = query(&eng).unwrap();
    assert_eq!(v["stage"], "unwired");
    assert_eq!(v["unwired"], facts::PH_UNWIRED_GATE);
    assert!(v["missing"].as_array().unwrap().len() >= 3);
    assert!(fake.calls().is_empty());
}

#[test]
fn gate_open_true_is_the_only_path_that_egresses() {
    let (eng, fake, dir) = wired(
        "capson",
        Some(CAPS_ON),
        plan_all_alive("1.1.1.1", "2001:db8::a"),
    );
    let v = query(&eng).expect("开闸 + 全答 = 正常屏");
    assert_eq!(v["ok"], json!(true));
    assert_eq!(fake.call_count(), 10);
    assert_eq!(v["publicIpv4"], "1.1.1.1");
    assert_eq!(v["publicIpv6"], "2001:db8::a");
    assert_eq!(v["fetchedAtMs"], json!(fake_now()));
    // 兼容位:一致时 sourceV4 = 应答源之一,answerSources 全列。
    assert_eq!(v["sourceV4"], facts::PROVIDERS_V4[0].0);
    assert_eq!(v["v4"]["answerSources"].as_array().unwrap().len(), 6);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn probe_missing_after_gate_pass_is_unwired_leg_not_a_blank_table() {
    // 开闸但没注入探针:缺件清单上屏,绝不给一张"查过了"的空表。
    let dir = gate_dir("noleg", Some(CAPS_ON));
    let eng = Engine {
        probe: None,
        state_root: Some(dir.clone()),
        cancel: Cancel::new(),
        now: fake_now,
    };
    let v = query(&eng).unwrap();
    assert_eq!(v["stage"], "unwired");
    assert_eq!(v["unwired"], facts::PH_UNWIRED_PROBE);
    assert!(v["gate"].as_str().unwrap().contains("已过闸"));
    assert!(v["missing"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m.as_str().unwrap().contains("RemoteProbe")));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn plan_and_sensitivity_are_local_projections_never_egress_never_gated() {
    // 闸目录都没有的两台引擎,plan/sensitivity 照样出屏(它们零出网,不吃闸);
    // 且 ip.query 的闸拒与缺件拒**互不相同**。
    let eng = Engine::detached();
    let p = publicip::reply(&eng, "ip.plan", &json!({})).unwrap();
    assert_eq!(p["wired"], json!(publicip::has_probe()));
    assert_eq!(p["gateRootSet"], json!(publicip::has_gate()));
    assert_eq!(p["providers"]["v4"].as_array().unwrap().len(), 6);
    assert_eq!(p["providers"]["v6"].as_array().unwrap().len(), 4);
    let s = publicip::reply(&eng, "ip.sensitivity", &json!({})).unwrap();
    assert!(s["outbound"].as_str().unwrap().contains("GET"));
    let q = publicip::reply(&eng, "ip.query", &json!({})).unwrap();
    assert_eq!(q["stage"], "unwired");
    // 单族失败的降级话术两条各自在场(v6 无 = Info 常态 / v4 无 = Warn 警惕)。
    assert!(facts::ADAPTER_CONTRACT
        .iter()
        .any(|(k, _)| *k == "单源超时 15 s"));
}

// ===========================================================================
// ③ 取消:源边界生效、整份作废、旧毒不沾新轮
// ===========================================================================

#[test]
fn cancel_midway_discards_everything_and_stops_at_the_boundary() {
    let dir = gate_dir("cancel", Some(CAPS_ON));
    let cancel = Cancel::new();
    let mut plan = plan_all_alive("1.1.1.1", "2001:db8::c");
    plan[2] = Scripted::Timeout;
    let mut fake = Fake::new(plan, cancel.clone());
    fake.cancel_after = Some(4); // 第 4 源吐完就掐取消位
    let eng = Engine {
        probe: Some(Arc::new(fake)),
        state_root: Some(dir.clone()),
        cancel,
        now: fake_now,
    };
    let err = query(&eng).expect_err("取消必须是整份 Err,不许带半行的表");
    assert!(err.contains(facts::PH_CANCELLED), "{err}");
    assert!(err.contains("已探 4/10 源"), "{err}");
    assert!(
        !err.contains("publicIpv4") && !err.contains("sources"),
        "Err 串里不得夹带任何表结构: {err}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stale_cancel_never_poisons_the_next_run() {
    // 槽位是进程全局,并行测试随时可能 begin_run 换页,所以这里只钉**可确定断言的半边**:
    // cancel_run 打空不 panic,且打空之后换发的新位必须干净(旧毒不沾新轮)。
    // "cancel_run 精确打在途那份"由 CANCEL_DISCIPLINE 承诺 + 泵线接线批(R 条目)当真机判据。
    publicip::cancel_run();
    let b = publicip::begin_run();
    assert!(!b.is_cancelled(), "新 run 换发新位,不吃旧毒");
}

// ===========================================================================
// ④ 形状/词表/参数面纪律
// ===========================================================================

#[test]
fn unknown_and_registered_unimplemented_methods_refuse_with_different_words() {
    let eng = Engine::detached();
    let e1 = publicip::reply(&eng, "ip.run", &json!({})).unwrap_err();
    assert!(e1.contains("unknown publicip dialect method"), "{e1}");
    let e2 = publicip::reply(&eng, "net.ping", &json!({"target": "x"})).unwrap_err();
    assert!(
        e2.contains("已登记未实施") && e2.contains("portscan"),
        "{e2}"
    );
    for m in [
        "kill.process",
        "install.now",
        "terminate",
        "start",
        "stop",
        "ip.query.force",
    ] {
        let e = publicip::reply(&eng, m, &json!({})).unwrap_err();
        assert!(e.contains("unknown"), "{m} 不该有分派支: {e}");
    }
}

#[test]
fn query_args_reject_bad_shapes_and_never_echo_payloads() {
    for bad in [
        json!("1.1.1.1\";inject"),
        json!(42),
        json!([1]),
        json!(null),
    ] {
        let e = publicip::reply(&Engine::detached(), "ip.query", &bad).unwrap_err();
        assert!(e.contains("必须是对象"), "{e}");
        assert!(
            !e.contains("inject") && !e.contains("\"1.1.1.1"),
            "拒语不回显载荷: {e}"
        );
    }
}

#[test]
fn declared_verbs_and_every_reply_surface_carry_no_hosted_or_execute_phrase() {
    // 扫形制照 portkill no_execute_phrase_anywhere:动词表 + 三张下发 JSON 的每串值。
    let mut hay: Vec<String> = publicip::spec::QUERY_VERBS
        .iter()
        .map(|s| s.to_string())
        .collect();
    let eng = Engine::detached();
    for m in publicip::spec::QUERY_VERBS {
        let v = publicip::reply(&eng, m, &json!({})).unwrap();
        collect(&v, &mut hay);
    }
    // 邻家模块名 "portkill" 含 "kill" 子串(纪律④正是引用它),先剥名再扫——
    // 扫的是**动词声明**,不是对邻家的提及。
    let hay: Vec<String> = hay.iter().map(|h| h.replace("portkill", "")).collect();
    for f in publicip::spec::FORBIDDEN_DECLARATIONS {
        for h in &hay {
            assert!(!h.contains(f), "下发面/词表出现禁用动词 {f}: {h}");
        }
    }
}

fn collect(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
        Value::Object(o) => o.values().for_each(|x| collect(x, out)),
        _ => {}
    }
}

// ===========================================================================
// ⑤ 解析件(不造假 + 异写合并)
// ===========================================================================

#[test]
fn ipv4_extraction_accepts_valid_and_refuses_fabricated_shapes() {
    assert_eq!(
        publicip::parse::extract_ipv4("1.2.3.4").as_deref(),
        Some("1.2.3.4")
    );
    assert_eq!(
        publicip::parse::extract_ipv4("当前 IP：114.114.114.114 来自于：北京市").as_deref(),
        Some("114.114.114.114"),
        "myip.ipip.net 文本形态(hanxi service.go:74 源)的正解"
    );
    assert_eq!(
        publicip::parse::extract_ipv4(" 1.02.3.004 ").as_deref(),
        Some("1.2.3.4")
    );
    assert_eq!(publicip::parse::extract_ipv4("256.1.1.1"), None);
    assert_eq!(publicip::parse::extract_ipv4("999.999.999.999"), None);
    // 偏差①:hanxi 回溯会把 1234.5.6.7 抠成 234.5.6.7 —— 百工两侧都不接数字/点。
    assert_eq!(publicip::parse::extract_ipv4("1234.5.6.7"), None);
    assert_eq!(publicip::parse::extract_ipv4("1.2.3.4.5"), None);
    assert_eq!(
        publicip::parse::extract_ipv4("version 4.32.1.999 done").as_deref(),
        None
    );
    assert_eq!(publicip::parse::extract_ipv4("no digits here"), None);
}

#[test]
fn ipv6_extraction_canonicalizes_and_refuses_v4_in_disguise() {
    assert_eq!(
        publicip::parse::extract_ipv6("2001:0DB8::1").as_deref(),
        Some("2001:db8::1")
    );
    assert_eq!(
        publicip::parse::extract_ipv6("[2001:db8:0:0:0:0:0:1],").as_deref(),
        Some("2001:db8::1")
    );
    assert_eq!(
        publicip::parse::extract_ipv6("查询结果 240e:3b7:abcd::1 用时 3ms").as_deref(),
        Some("240e:3b7:abcd::1"),
        "空格切词后独立成词即取(hanxi service.go:249 strings.Fields 同形)"
    );
    // 全角冒号把地址粘进前缀词:旧仓 Go 的 ParseIP 同样解析不了那串 —— 不比旧仓装强,
    // 等劣如实拒(真 v6 源 api6/ident/icanhazip 全是裸文本,不存在这种形态)。
    assert_eq!(
        publicip::parse::extract_ipv6("当前 IP：240e:3b7:abcd::1 来自于"),
        None
    );
    // 零压缩形态:尾零段压 ::。
    assert_eq!(
        publicip::parse::extract_ipv6("2001:db8:0:0:0:0:0:0").as_deref(),
        Some("2001:db8::")
    );
    // 裸 "::" 会被切词剥标点(旧仓 strings.Trim 同款)剥成空串而拒——等劣于旧仓,
    // 且真源不会回全零地址;两侧行为一致才是这里的判据。
    assert_eq!(publicip::parse::extract_ipv6("::"), None);
    assert_eq!(
        publicip::parse::extract_ipv6("1:2:3:4:5:6:1.2.3.4").as_deref(),
        Some("1:2:3:4:5:6:102:304")
    );
    // 偏差②:IPv4 映射/兼容形态换衣服不算 v6(旧仓 To4 双判同款)。
    assert_eq!(publicip::parse::extract_ipv6("::ffff:1.2.3.4"), None);
    assert_eq!(publicip::parse::extract_ipv6("::1.2.3.4"), None);
    assert_eq!(publicip::parse::extract_ipv6("1.2.3.4"), None);
    assert_eq!(
        publicip::parse::extract_ipv6("fe80::1%eth0"),
        None,
        "zone id 拒(hanxi ParseIP 同判)"
    );
    assert_eq!(
        publicip::parse::extract_ipv6("2001:db8::1 和 2001:db8::2").as_deref(),
        Some("2001:db8::1"),
        "取首个"
    );
    assert_eq!(publicip::parse::extract_ipv6("12345::1"), None);
    assert_eq!(publicip::parse::extract_ipv6("1:2:3:4:5:6:7:8:9"), None);
    assert_eq!(publicip::parse::extract_ipv6("no colon here"), None);
}

// ===========================================================================
// ⑥ 登记面与投影(单源不抄二份)
// ===========================================================================

#[test]
fn providers_table_is_a_verbatim_inheritance_of_hanxi_default_order() {
    let v4: Vec<&str> = facts::PROVIDERS_V4.iter().map(|(u, _)| *u).collect();
    assert_eq!(
        v4,
        vec![
            "https://ip.3322.net",
            "https://ddns.oray.com/checkip",
            "https://api.ipify.org",
            "https://myip.ipip.net",
            "https://icanhazip.com",
            "https://ifconfig.me/ip",
        ],
        "v4 六源与默认顺序逐字对 hanxi service.go:71-76"
    );
    let v6: Vec<&str> = facts::PROVIDERS_V6.iter().map(|(u, _)| *u).collect();
    assert_eq!(
        v6,
        vec![
            "https://speed.neu6.edu.cn/getIP.php",
            "https://v6.ident.me",
            "https://api6.ipify.org",
            "https://icanhazip.com",
        ],
        "v6 四源逐字对 hanxi service.go:81-84"
    );
    for (url, line) in facts::PROVIDERS_V4.iter().chain(facts::PROVIDERS_V6) {
        assert!(url.starts_with("https://"), "旧仓全表 https: {url}");
        assert!(line.starts_with("service.go:"), "出处行号: {line}");
    }
    assert_eq!(facts::PROVIDERS_V4[4].1, "service.go:75");
    assert_eq!(facts::PROVIDERS_V6[3].1, "service.go:84");
}

#[test]
fn entry_and_decl_are_projections_of_facts_not_second_transcriptions() {
    let e = publicip::spec::ENTRY;
    let d = publicip::spec::decl();
    assert_eq!(e.id, facts::HANXI_ID);
    assert_eq!(e.name_cn, facts::HANXI_NAME);
    assert_eq!(d.id, e.id);
    assert_eq!(d.name_cn, e.name_cn);
    assert_eq!(d.module_version, facts::HANXI_MODULE_VERSION);
    assert_eq!(e.category, facts::CATEGORY);
    assert_eq!(e.kind, bg_modules::KindTag::Native);
    // 裁剪成品串:原句前缀在场,尾件(局域网/网关/DNS)不在场(ADAPTERS_GAP 成文处)。
    assert!(!e.description.is_empty() && e.description != d.description_full);
    assert!(
        e.description.starts_with("查看公网 IPv4/IPv6"),
        "{}",
        e.description
    );
    assert!(!e.description.contains("网关"), "不在档的能力不许预告");
    // 形态闸(registry.rs:470 族)预过:含空格 且 ≠ name_cn。
    assert!(e.description.contains(' ') || e.description.chars().count() >= 8);
    assert_ne!(e.description, e.name_cn);
    assert!(facts::ICON_TRACK_GAP.contains("icon_track"));
}

#[test]
fn verdict_and_outcome_domains_are_disjoint_within_their_levels() {
    let fam = facts::FAMILY_VERDICTS;
    assert_eq!(fam.len(), 3);
    for i in 0..fam.len() {
        for j in i + 1..fam.len() {
            assert_ne!(fam[i], fam[j]);
        }
    }
    let row = facts::ROW_OUTCOMES;
    assert_eq!(row.len(), 5);
    for i in 0..row.len() {
        for j in i + 1..row.len() {
            assert_ne!(row[i], row[j]);
        }
    }
    // 接线态不是结果档;"判不了"走 Err 不进档位域。
    assert!(!fam.contains(&"unwired") && !row.contains(&"unwired"));
    assert!(!fam.contains(&"cancelled") && !row.contains(&"cancelled"));
}

#[test]
fn report_projection_keys_match_the_declared_field_table() {
    let (eng, _f, dir) = wired(
        "keys",
        Some(CAPS_ON),
        plan_all_alive("7.7.7.7", "2001:db8::7"),
    );
    let v = query(&eng).unwrap();
    for (key, _why) in facts::SCREEN_FIELDS {
        assert!(v.get(*key).is_some(), "字段表单源漏投影: {key}");
    }
    let row = v["v4"]["sources"][0].as_object().unwrap();
    for f in facts::ROW_FIELDS {
        assert!(row.contains_key(*f), "行字段漏: {f}");
    }
    assert_eq!(v["publicIpv4"], "7.7.7.7");
    assert_eq!(v["v4"]["sources"][0]["order"], json!(1));
    assert_eq!(v["v4"]["sources"][0]["hanxi"], "service.go:71");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn adapters_gap_is_declared_not_dropped() {
    // hanxi service.go:33 adapters 字段:本档不做,但缺口必须成文(plan 屏在场、汇报在场),
    // 不许静默丢字段演成"publicip 本来就没这块"。
    let p = publicip::plan();
    assert!(p["adaptersGap"].as_str().unwrap().contains("service.go:33"));
    assert!(p["adaptersGap"].as_str().unwrap().contains("sysinfo"));
    assert!(facts::ADAPTERS_GAP.contains("不在本档"));
}

#[tokio::test]
async fn rpc_surface_through_module_trait_is_honest_today() {
    let m = publicip::PublicIp;
    assert_eq!(m.kind(), bg_modules::trait_::ModuleKind::Native);
    assert!(
        m.spec().is_none(),
        "自建模块带回 Spec = 向引擎声明装卸/版本面"
    );
    assert!(m.update_check().await.unwrap().is_none(), "无版本面可言");
    // 今天(未注册未接线)的真状态:query 回缺件档,不是"没有出口"。
    let v = m.rpc("ip.query", json!({})).await.unwrap();
    assert_eq!(v["stage"], "unwired");
    assert!(m.rpc("net.trace", json!({})).await.is_err());
    assert!(m.rpc("ip.query", json!("sneaky")).await.is_err());
    let p = m.rpc("ip.plan", json!({})).await.unwrap();
    assert_eq!(p["wired"], json!(false));
    assert_eq!(p["capability"]["key"], "publicip");
    assert_eq!(p["capability"]["tier"], publicip::spec::CAPABILITY_TIER);
}
