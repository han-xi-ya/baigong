//! wsl 首片的 spec/方言**离线判据闸** —— 零网络、零进程、零系统调用
//! (取数件真机只读实测在 `bg-win32/tests/wsl.rs`,本闸只投形状与话术)。
//!
//! **为什么不依赖注册**:`pub mod wsl;` 归主会话(MODULES.md §6.5),本闸用 `#[path]`
//! 把 `mod.rs` 直接编进测试 crate(facts/spec 由它自己带进来),配 `registry`/`trait_`
//! 别名模块与同形 `register_module!` 替身解路径引用(形制逐字照 `wifi_spec.rs`)。
//! 注册行落地后换成 `use bg_modules::wsl::{self, facts, spec};` 即可,判据一字不改。
//!
//! # 本闸钉什么(逐条对任务书四条红线,判据名见 spec.rs 头注)
//! 1. **只认自己的账本**三层钉:词表闸(声明动词零越界形状)→ 分派面闸(一切其它方法名
//!    机械拒)→ 下发全文扫(谎报表 + 越界动词扫每份 JSON 的每串与 Err 文本);
//! 2. **子能力独立批准**:`gate_is_per_action_and_uncached` —— start 放行后翻盘关闸,
//!    stop 立刻吃到拒(不共享、不缓存);两动词各自现读;
//! 3. **不可取消段不伪报**:`unconfirmed_receipt_never_claims_closure` 的方言转递版 ——
//!    issued&&!confirmed 的回执经 report_receipt 上屏后,JSON 全文仍无完成断言;
//!    `ok` 位只在 issued&&confirmed 时 true;
//! 4. **四态不互折**:四档 verdict/says 互不相同;`unwired` 永远进不了 verdict 域
//!    (`unwired_is_never_a_verdict`);列表未接 = Err 带缺件清单,绝不产假档。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_modules::trait_::{Module, ModuleKind};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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

#[path = "../src/wsl/mod.rs"]
mod wsl;

use registry::KindTag;
use wsl::{
    facts, report_list, report_receipt, spec, DistroView, Engine, ListView, ReceiptView, Wsl,
    WslActions, WslSource,
};

// ---------------------------------------------------------------------------
// 假接缝(判据专用;真件在 bg_win32::wsl,装配根接线归主会话)
// ---------------------------------------------------------------------------

fn row(name: &str, state: &str, running: bool, default: bool) -> DistroView {
    DistroView {
        name: name.into(),
        state_text: state.into(),
        version: "2".into(),
        running,
        is_default: default,
    }
}

fn installed_view() -> ListView {
    ListView {
        verdict: "installed",
        rows: vec![
            row("Debian", "Running", true, true),
            row("Ubuntu", "Stopped", false, false),
        ],
        running_from_list: true,
        says: "枚举成功:2 个发行版,其中 1 个在跑(在跑/已停止按 `wsl -l -q --running` 名单归一)"
            .into(),
    }
}

fn view(verdict: &'static str, says: &str) -> ListView {
    ListView {
        verdict,
        rows: Vec::new(),
        running_from_list: true,
        says: says.into(),
    }
}

/// 计数探针:钉"两次调用 = 两次现跑"(无缓存)与"闸每动词现调"(红线 2 的间接证据)。
struct CountingSource {
    calls: AtomicUsize,
    outcome: Result<ListView, String>,
}
impl WslSource for CountingSource {
    fn list(&self) -> Result<ListView, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.outcome.clone()
    }
}

#[derive(Clone)]
struct FixedActions {
    start: Result<ReceiptView, String>,
    stop: Result<ReceiptView, String>,
    calls: Arc<Mutex<Vec<(&'static str, String)>>>,
}
impl FixedActions {
    fn ok(start: ReceiptView, stop: ReceiptView) -> Self {
        Self {
            start: Ok(start),
            stop: Ok(stop),
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }
}
impl WslActions for FixedActions {
    fn start(&self, name: &str) -> Result<ReceiptView, String> {
        self.calls.lock().unwrap().push(("start", name.to_string()));
        self.start.clone()
    }
    fn stop(&self, name: &str) -> Result<ReceiptView, String> {
        self.calls.lock().unwrap().push(("stop", name.to_string()));
        self.stop.clone()
    }
}

fn receipt(stage: &'static str, issued: bool, confirmed: bool, says: &str) -> ReceiptView {
    ReceiptView {
        stage,
        issued,
        confirmed,
        detail: String::new(),
        says: says.into(),
    }
}

fn wired_with(
    source: CountingSource,
    actions: FixedActions,
    root: Option<std::path::PathBuf>,
) -> Engine {
    Engine {
        source: Some(Arc::new(source)),
        actions: Some(Arc::new(actions)),
        state_root: root,
    }
}

fn wired() -> Engine {
    wired_with(
        CountingSource {
            calls: AtomicUsize::new(0),
            outcome: Ok(installed_view()),
        },
        FixedActions::ok(
            receipt(
                "confirmed_running",
                true,
                true,
                "启动请求已发出,运行名单已确认它在场",
            ),
            receipt(
                "confirmed_stopped",
                true,
                true,
                "停止请求已发出,运行名单已确认它出局",
            ),
        ),
        None,
    )
}

// ---------------------------------------------------------------------------
// 闸目录夹具(OS 临时目录;规则②:临时物零仓库残留,测尾删净)
// ---------------------------------------------------------------------------

fn gate_dir(tag: &str, grants: Option<&str>) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("baigong-wsl-gate-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(g) = grants {
        std::fs::write(dir.join("capabilities.json"), g).unwrap();
    }
    dir
}

// 键表拆分后(2026-12-07 bg-kernel):启动吃 `wsl_start`、停止吃 `wsl_stop`,伞键 `wsl`
// 降为**墓碑**(零消费点)。三份档都按两枚真键写,不再拿伞键当放行证据。
const CAP_ON: &str = r#"{"version":1,"grants":{"wsl_start":true,"wsl_stop":true}}"#;
const CAP_OFF: &str = r#"{"version":1,"grants":{"wsl_start":false,"wsl_stop":false}}"#;
const CAP_BROKEN: &str = r#"{"version":2,"grants":{"wsl_start":true,"wsl_stop":true}}"#;
/// **只勾存量伞键**的一份档:文件合法(`wsl` 还是合法键 ⇒ 不连坐),但两枚真键都没勾 ⇒ 启停都拒。
const CAP_LEGACY_ONLY: &str = r#"{"version":1,"grants":{"wsl":true}}"#;

fn cleanup(dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------------------
// 红线 1 第一层:词表闸 —— 声明面零越界
// ---------------------------------------------------------------------------

#[test]
fn declared_verbs_contain_no_out_of_slice_or_hosted_action() {
    for declared in spec::QUERY_VERBS.iter().chain(spec::ACTION_VERBS) {
        for forbidden in spec::FORBIDDEN_DECLARATIONS {
            assert!(
                !declared.contains(forbidden),
                "声明动词 {declared} 命中禁表 {forbidden}"
            );
        }
    }
    for required in ["wsl.list", "wsl.plan", "wsl.start", "wsl.stop"] {
        assert!(
            spec::QUERY_VERBS.contains(&required) || spec::ACTION_VERBS.contains(&required),
            "缺声明动词 {required}"
        );
    }
    assert_eq!(
        spec::QUERY_VERBS.len() + spec::ACTION_VERBS.len(),
        4,
        "本片方法面恒四颗,扩面须改判据再批(任务书:连声明位都不许出现)"
    );
    // 命令表恒五式且零禁区动词(红线 1 的机械形态,与 bg-win32 侧同表逐字)。
    assert_eq!(facts::WSL_COMMANDS.len(), 5);
    for cmd in facts::WSL_COMMANDS {
        for banned in [
            "--export",
            "--import",
            "--unregister",
            "--set-default",
            "--manage",
            "--mount",
            "--shutdown",
            "--install",
            "wsl.conf",
        ] {
            assert!(!cmd.contains(banned), "命令表 {cmd} 混进禁区动词 {banned}");
        }
    }
    // 字段表零授权伪键(没有任何键能读出"可导出/需二次授权"之类越界宣称)。
    for forbidden in ["canExport", "needConfirm", "wired", "unwired"] {
        assert!(
            !facts::ROW_FIELDS.contains(&forbidden) && !facts::RECEIPT_FIELDS.contains(&forbidden),
            "字段表混进越界键 {forbidden}"
        );
    }
    // 能力位空表(声明惯例同 sysinfo/portkill/wifi;闸在 capswitch 运行时)。
    assert!(spec::CAPABILITIES.is_empty());
}

// ---------------------------------------------------------------------------
// 红线 1 第二层:分派面闸 —— 一切其它方法名机械拒
// ---------------------------------------------------------------------------

#[test]
fn dispatch_refuses_every_other_method_mechanically() {
    let eng = wired();
    let denied: Vec<String> = spec::FORBIDDEN_DECLARATIONS
        .iter()
        .map(|s| s.to_string())
        .chain(spec::HOSTED_ONLY_VERBS.iter().map(|s| s.to_string()))
        .chain(
            [
                "",
                "wsl",
                "wsl.export",
                "wsl.shutdown",
                "wsl.conf",
                "WSL.LIST",
                "wsl.list ",
                "wifi.query",
                "kill.prepare",
            ]
            .map(str::to_string),
        )
        .collect();
    for verb in denied {
        let err = wsl::reply(&eng, &verb, &json!({"name": "Debian"}))
            .expect_err(&format!("方法名 {verb} 竟被受理")[..]);
        assert!(
            err.contains("unknown wsl dialect method"),
            "{verb}: 拒语不该是别的形状:{err}"
        );
    }
}

// ---------------------------------------------------------------------------
// 红线 1 第三层:下发全文扫谎报话术(unwired 只在接线态位,永不进 verdict)
// ---------------------------------------------------------------------------

/// 谎报话术表(完成断言族 + 越界面宣称族;英文子串按形状匹配,中文按词)。
const FALSE_CLAIMS: &[&str] = &[
    "已导出",
    "已注销",
    "已删除",
    "已设默认",
    "已移动",
    "导出成功",
    "可导出",
    "已关机",
    "整机停止",
];

fn walk_texts(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                walk_texts(x, out);
            }
        }
        Value::Array(a) => {
            for x in a {
                walk_texts(x, out);
            }
        }
        Value::String(s) => out.push(s.clone()),
        _ => {}
    }
}

fn sweep(v: &Value, where_: &str) {
    let mut texts = Vec::new();
    walk_texts(v, &mut texts);
    for text in &texts {
        let hay = text.replace("wsl", "").replace("WSL", "");
        for claim in FALSE_CLAIMS {
            assert!(
                !hay.contains(claim),
                "{where_} 的串命中谎报话术「{claim}」:{text}"
            );
        }
    }
}

#[test]
fn every_dialect_reply_sweeps_clean() {
    // 已接四档列表 + plan + 两条回执,全扫。
    let states = [
        wired(),
        wired_with(
            CountingSource {
                calls: AtomicUsize::new(0),
                outcome: Ok(view(
                    "vacant",
                    "枚举成功:这台机器的 WSL 里没有任何发行版(0 个,不是没装、也不是读不出)",
                )),
            },
            FixedActions::ok(
                receipt("already_running", false, true, "它本来就在运行名单里"),
                receipt(
                    "already_stopped",
                    false,
                    true,
                    "它本来就不在运行名单里(已停止)",
                ),
            ),
            None,
        ),
        wired_with(
            CountingSource {
                calls: AtomicUsize::new(0),
                outcome: Ok(view(
                    "not-installed",
                    "这台没装 WSL(或未启用虚拟机平台/相关组件):本机形态,不是查询失败",
                )),
            },
            FixedActions::ok(
                receipt("not_in_list", false, false, "名字不在本机实时发行版名单里"),
                receipt(
                    "roster_unreadable",
                    false,
                    false,
                    "实时名单读不通,fail-closed 拒绝发起",
                ),
            ),
            None,
        ),
        wsl::Engine::detached(),
    ];
    for (i, eng) in states.iter().enumerate() {
        let list = wsl::reply(eng, "wsl.list", &json!({}));
        match list {
            Ok(v) => sweep(&v, &format!("引擎{i}/wsl.list")),
            // 未接:Err 文本只许是缺件清单形状,不得夹产假结果。
            Err(e) => assert!(e.contains("未接线"), "detached 的 Err 形状不对:{e}"),
        }
        sweep(
            &wsl::reply(eng, "wsl.plan", &json!({})).unwrap(),
            &format!("引擎{i}/wsl.plan"),
        );
        for m in ["wsl.start", "wsl.stop"] {
            if let Ok(v) = wsl::reply(eng, m, &json!({"name": "Debian"})) {
                sweep(&v, &format!("引擎{i}/{m}"));
                // unwired/gate 是**接线态/闸态**的 stage 值,不许出现在 verdict 键上。
                if let Some(verdict) = v.get("verdict").and_then(Value::as_str) {
                    assert!(
                        facts::VERDICT_KEYS.contains(&verdict),
                        "verdict 越界:{verdict}"
                    );
                }
            }
        }
    }
}

#[test]
fn unwired_is_never_a_verdict() {
    // 列表未接 = Err(无 JSON);执行未接 = stage:"unwired" 且**没有 verdict 键**;
    // 两通道都不存在 "verdict":"unwired" 的形状(接线态与结果档分家,wifi/portkill 同纪律)。
    let eng = wsl::Engine::detached();
    let v = wsl::reply(&eng, "wsl.start", &json!({"name": "x"})).unwrap();
    assert_eq!(v["stage"], "unwired");
    assert!(v.get("verdict").is_none(), "接线态不得伪装成结果档位:{v}");
    for k in facts::VERDICT_KEYS {
        assert_ne!(*k, "unwired", "unwired 永不进 verdict 取值域");
    }
}

// ---------------------------------------------------------------------------
// 红线 4:四态不互折(方言转递侧)
// ---------------------------------------------------------------------------

#[test]
fn the_four_states_never_collapse_into_each_other() {
    let outs = [
        installed_view(),
        view(
            "vacant",
            "枚举成功:这台机器的 WSL 里没有任何发行版(0 个,不是没装、也不是读不出)",
        ),
        view(
            "not-installed",
            "这台没装 WSL(或未启用虚拟机平台/相关组件):这是本机形态,不是查询失败",
        ),
        view(
            "unreadable",
            "wsl.exe 的输出读不出(x):读不出不等于没装,也不等于 0 个发行版",
        ),
    ];
    let mut says: Vec<String> = Vec::new();
    for (i, o) in outs.iter().enumerate() {
        let v = report_list(o);
        assert_eq!(v["verdict"], outs[i].verdict);
        says.push(o.says.clone());
        // 每档点名自己不是什么(§0 禁句防线,方言侧只验转递不走样)。
        match o.verdict {
            "vacant" => assert!(o.says.contains("不是没装") && o.says.contains("读不出")),
            "not-installed" => {
                assert!(o.says.contains("本机形态") && o.says.contains("不是查询失败"))
            }
            "unreadable" => assert!(o.says.contains("不等于没装")),
            _ => {}
        }
    }
    for i in 0..says.len() {
        for j in (i + 1)..says.len() {
            assert_ne!(says[i], says[j], "档位话术撞车:{i} vs {j}");
        }
    }
    // 启发降级自曝位原样转递(runningFromList 独立键,不折进 says 的有无)。
    let mut hv = installed_view();
    hv.running_from_list = false;
    hv.says = "枚举成功:2 个发行版,其中 2 个在跑 —— 注意:--running 名单通道不可得,运行态取自状态列文本启发,本地化系统下可能有偏差".into();
    let v = report_list(&hv);
    assert_eq!(v["runningFromList"], false);
}

// ---------------------------------------------------------------------------
// 红线 2:子能力独立批准 —— gate_is_per_action_and_uncached
// ---------------------------------------------------------------------------

#[test]
fn gate_is_per_action_and_uncached() {
    // 夹具:临时 state_root,grants 先开后关。start 放行(真跑到接缝),
    // 然后**同一引擎实例**翻盘关闸:stop 必须立刻吃到拒 —— 证明闸结果不共享、
    // 不缓存、每动词现读盘(撤权即时生效,capswitch 无缓存纪律的方言侧)。
    let dir = gate_dir("peraction", Some(CAP_ON));
    let acts = FixedActions::ok(
        receipt(
            "confirmed_running",
            true,
            true,
            "启动请求已发出,运行名单已确认它在场",
        ),
        receipt(
            "confirmed_stopped",
            true,
            true,
            "停止请求已发出,运行名单已确认它出局",
        ),
    );
    let calls = acts.calls.clone();
    let eng = wired_with(
        CountingSource {
            calls: AtomicUsize::new(0),
            outcome: Ok(installed_view()),
        },
        acts,
        Some(dir.clone()),
    );
    let a = wsl::reply(&eng, "wsl.start", &json!({"name": "Debian"})).unwrap();
    assert_eq!(
        a["stage"], "confirmed_running",
        "已放行档必须真跑到接缝:{a}"
    );
    std::fs::write(dir.join("capabilities.json"), CAP_OFF).unwrap();
    let b = wsl::reply(&eng, "wsl.stop", &json!({"name": "Ubuntu"})).unwrap();
    assert_eq!(b["stage"], "gate", "撤权后 stop 必须现读吃到拒:{b}");
    assert_eq!(
        b["decision"].as_str().unwrap(),
        bg_kernel::capswitch::Decision::NotGranted.to_string(),
        "Display 原文必须逐字进 decision 键"
    );
    // stop 被闸拒死:执行件只被 start 摸过一次,闸下零漏跑。
    assert_eq!(
        *calls.lock().unwrap(),
        vec![("start", "Debian".to_string())]
    );
    cleanup(&dir);
}

#[test]
fn start_and_stop_each_call_the_gate() {
    // 两动词各自过闸的证据(单键期只能这样钉):同一关闸目录,start 被拒后**开闸**,
    // stop 立刻放行 —— 若两动词共享/缓存了上一次的 Decision,这条必红。
    let dir = gate_dir("eachcall", Some(CAP_OFF));
    let acts = FixedActions::ok(
        receipt(
            "confirmed_running",
            true,
            true,
            "启动请求已发出,运行名单已确认它在场",
        ),
        receipt(
            "confirmed_stopped",
            true,
            true,
            "停止请求已发出,运行名单已确认它出局",
        ),
    );
    let calls = acts.calls.clone();
    let eng = wired_with(
        CountingSource {
            calls: AtomicUsize::new(0),
            outcome: Ok(installed_view()),
        },
        acts,
        Some(dir.clone()),
    );
    let a = wsl::reply(&eng, "wsl.start", &json!({"name": "Debian"})).unwrap();
    assert_eq!(a["stage"], "gate");
    std::fs::write(dir.join("capabilities.json"), CAP_ON).unwrap();
    let b = wsl::reply(&eng, "wsl.stop", &json!({"name": "Ubuntu"})).unwrap();
    assert_eq!(
        b["stage"], "confirmed_stopped",
        "开闸后 stop 必须现读吃到放行:{b}"
    );
    assert_eq!(*calls.lock().unwrap(), vec![("stop", "Ubuntu".to_string())]);
    cleanup(&dir);
}

// ---------------------------------------------------------------------------
// 红线 2 补:关闸/坏档 ⇒ Display 原文上屏不折叠(portkill 双闸形状)
// ---------------------------------------------------------------------------

#[test]
fn gate_and_bad_file_surfaces_carry_decision_verbatim() {
    let eng_for = |dir: &std::path::Path| {
        wired_with(
            CountingSource {
                calls: AtomicUsize::new(0),
                outcome: Ok(installed_view()),
            },
            FixedActions::ok(
                receipt("confirmed_running", true, true, "x"),
                receipt("confirmed_stopped", true, true, "x"),
            ),
            Some(dir.to_path_buf()),
        )
    };
    // 默认关(文件缺失):合法 NotGranted 档。
    let dir = gate_dir("absent", None);
    let v = wsl::reply(&eng_for(&dir), "wsl.start", &json!({"name": "Debian"})).unwrap();
    assert_eq!(v["stage"], "gate");
    let d =
        bg_kernel::capswitch::check(&dir, bg_kernel::capswitch::Capability::WslStart).to_string();
    assert_eq!(v["decision"].as_str().unwrap(), d);
    assert!(
        v["says"].as_str().unwrap().contains(&d),
        "拒因 Display 必须原文进话术"
    );
    cleanup(&dir);
    // 坏档(version≠1 整体拒采信):GrantUntrusted 的 Display + reason 一字不少。
    let dir = gate_dir("broken", Some(CAP_BROKEN));
    let v = wsl::reply(&eng_for(&dir), "wsl.stop", &json!({"name": "Ubuntu"})).unwrap();
    assert_eq!(v["stage"], "gate");
    let d =
        bg_kernel::capswitch::check(&dir, bg_kernel::capswitch::Capability::WslStop).to_string();
    assert_eq!(v["decision"].as_str().unwrap(), d);
    assert!(
        !d.contains("已启动") && !d.contains("已停止"),
        "坏档话术不许夹完成断言:{d}"
    );
    cleanup(&dir);
    // 缺 state_root:fail-closed 的 unwired 档(拒因是"闸无法回答",不是"没放行")。
    let v = wsl::reply(&wired(), "wsl.start", &json!({"name": "Debian"})).unwrap();
    assert_eq!(v["stage"], "unwired");
    assert!(v["missing"].is_array(), "unwired 必须带缺件清单");
}

// ---------------------------------------------------------------------------
// 红线 3:不可取消段 —— dialect_relay_keeps_the_honest_wording
// ---------------------------------------------------------------------------

/// 完成断言族(与引擎侧 tests/wsl.rs 同表;方言转递再扫一遍,两头都钉)。
const COMPLETION_ASSERTIONS: &[&str] = &["已启动", "已关闭", "已停止", "已终止", "已到位"];

#[test]
fn unconfirmed_receipt_never_claims_closure_dialect_side() {
    for stage in ["issued_unconfirmed", "exec_failed", "run_timeout"] {
        let r = receipt(
            stage,
            true,
            false,
            "请求已发出,但状态变化未确认——未确认不是失败,也不是完成断言:稍后重新枚举为准",
        );
        let v = report_receipt("Debian", &r);
        assert_eq!(v["ok"], false, "issued&&!confirmed 永不算成:{v}");
        assert_eq!(v["issued"], true);
        assert_eq!(v["confirmed"], false);
        for bad in COMPLETION_ASSERTIONS {
            assert!(
                !v["says"].as_str().unwrap().contains(bad),
                "{stage} 的 says 含完成断言\u{201c}{bad}\u{201d}"
            );
        }
        assert!(v["says"].as_str().unwrap().contains("已发出"));
    }
}

#[test]
fn ok_bit_only_lights_on_confirmed_action() {
    // already_* 两档没做事:confirmed=true 但 issued=false ⇒ ok 必须 false
    // (portkill already_gone 同纪律:"本来就在"不许亮成"本次做成了")。
    let a = report_receipt(
        "Debian",
        &receipt(
            "already_running",
            false,
            true,
            "它本来就在运行名单里:本次没有发起任何请求",
        ),
    );
    assert_eq!(a["ok"], false);
    // 真做到位:两位齐 true 才 ok。
    let b = report_receipt(
        "Debian",
        &receipt(
            "confirmed_stopped",
            true,
            true,
            "停止请求已发出,运行名单已确认它出局",
        ),
    );
    assert_eq!(b["ok"], true);
    // 拒发起三档:两位全 false。
    for stage in ["not_in_list", "name_rejected", "roster_unreadable"] {
        let c = report_receipt("x", &receipt(stage, false, false, "拒发起"));
        assert_eq!(c["ok"], false);
        assert_eq!(c["issued"], false);
    }
}

// ---------------------------------------------------------------------------
// 参数面:拒语不回显载荷;缺件 Err 不产假结果
// ---------------------------------------------------------------------------

#[test]
fn name_arg_is_gated_without_echo() {
    let dir = gate_dir("arg", Some(CAP_ON));
    let acts = FixedActions::ok(
        receipt("confirmed_running", true, true, "x"),
        receipt("confirmed_stopped", true, true, "x"),
    );
    let calls = acts.calls.clone();
    let eng = wired_with(
        CountingSource {
            calls: AtomicUsize::new(0),
            outcome: Ok(installed_view()),
        },
        acts,
        Some(dir.clone()),
    );
    // 注入形状:控制字符/空串/超长/非字符串 ⇒ 当场 Err,且**回执里找不到载荷原文**。
    let payload = "Del\u{a}mme";
    let err =
        wsl::reply(&eng, "wsl.start", &json!({"name": payload})).expect_err("控制字符名必须被拒");
    assert!(err.contains("参数被拒"), "拒语形状不对:{err}");
    assert!(!err.contains("mme"), "拒语回显了载荷:{err}");
    for shape in [
        json!(null),
        json!(42),
        json!({"k": 1}),
        json!("   "),
        json!("x".repeat(300)),
    ] {
        assert!(
            wsl::reply(&eng, "wsl.start", &json!({"name": shape})).is_err(),
            "形状 {shape} 必须被拒"
        );
    }
    // 缺 name 键同样 Err(不猜默认发行版——猜名字=把外部状态演进动作面)。
    assert!(wsl::reply(&eng, "wsl.start", &json!({})).is_err());
    assert!(
        calls.lock().unwrap().is_empty(),
        "参数被拒时执行件一次都不许被摸"
    );
    cleanup(&dir);
}

#[test]
fn names_trimmed_before_the_seam() {
    let dir = gate_dir("trim", Some(CAP_ON));
    let acts = FixedActions::ok(
        receipt("confirmed_running", true, true, "x"),
        receipt("confirmed_stopped", true, true, "x"),
    );
    let calls = acts.calls.clone();
    let eng = wired_with(
        CountingSource {
            calls: AtomicUsize::new(0),
            outcome: Ok(installed_view()),
        },
        acts,
        Some(dir.clone()),
    );
    wsl::reply(&eng, "wsl.start", &json!({"name": "  Debian  "})).unwrap();
    assert_eq!(
        *calls.lock().unwrap(),
        vec![("start", "Debian".to_string())]
    );
    cleanup(&dir);
}

#[test]
fn detached_list_is_err_with_missing_list_not_fake_shape() {
    // 列表未接:Err 带缺件清单,不是 `verdict:"unreadable"` 假档,更不是空表
    // ("没接线"演成"读不出/没发行版"= §0 禁句的方言层变体)。
    let eng = wsl::Engine::detached();
    let err = wsl::reply(&eng, "wsl.list", &json!({})).expect_err("未接线不许产 Ok");
    assert!(err.contains("未接线"), "{err}");
    assert!(
        facts::WIRING_ITEMS.iter().all(|w| err.contains(w)),
        "缺件清单必须逐项进 Err:{err}"
    );
}

// ---------------------------------------------------------------------------
// 接缝 Err 侧:执行故障原文透传,不折成任何 Ok 档
// ---------------------------------------------------------------------------

#[test]
fn spawn_side_errors_pass_through_verbatim() {
    let dir = gate_dir("errpass", Some(CAP_ON));
    let eng = wired_with(
        CountingSource {
            calls: AtomicUsize::new(0),
            outcome: Err("wsl.exe 不存在(系统找不到指定的文件。) —— 这是执行故障,不是\u{201c}没有发行版\u{201d}".into()),
        },
        FixedActions::ok(
            receipt("name_rejected", false, false, "名称含白名单外字符:当场拒绝,未回显载荷"),
            receipt("name_rejected", false, false, "名称含白名单外字符:当场拒绝,未回显载荷"),
        ),
        Some(dir.clone()),
    );
    let err = wsl::reply(&eng, "wsl.list", &json!({})).expect_err("Err 必须上抛");
    assert!(err.contains("执行故障"), "原文透传:{err}");
    let v = wsl::reply(&eng, "wsl.start", &json!({"name": "ok-name"})).unwrap();
    assert_eq!(v["stage"], "name_rejected");
    assert_eq!(v["issued"], false);
    cleanup(&dir);
}

// ---------------------------------------------------------------------------
// 无缓存间接钉:两次列表 = 两次接缝调用(wifi two_queries_are_two_real_reads 同式)
// ---------------------------------------------------------------------------

#[test]
fn two_lists_are_two_real_calls() {
    let src = Arc::new(CountingSource {
        calls: AtomicUsize::new(0),
        outcome: Ok(installed_view()),
    });
    let eng = Engine {
        source: Some(src.clone()),
        actions: None,
        state_root: None,
    };
    wsl::reply(&eng, "wsl.list", &json!({})).unwrap();
    wsl::reply(&eng, "wsl.list", &json!({})).unwrap();
    assert_eq!(
        src.calls.load(Ordering::SeqCst),
        2,
        "方言层不许缓存列表结果"
    );
}

// ---------------------------------------------------------------------------
// 声明面是 facts 的投影;Module 形状与注册宏在场(照 wifi 同款收尾)
// ---------------------------------------------------------------------------

#[test]
fn decl_is_a_projection_of_facts() {
    let d = spec::decl();
    assert_eq!(d.id, facts::HANXI_ID);
    assert_eq!(d.name_cn, facts::HANXI_NAME);
    assert_eq!(d.icon_track, facts::NAV_ICON);
    assert_eq!(d.icon_gap, facts::ICON_TRACK_GAP);
    assert_eq!(d.description_full, facts::HANXI_DESCRIPTION);
    assert_eq!(spec::ENTRY.id, facts::HANXI_ID);
    assert_eq!(spec::ENTRY.name_cn, facts::HANXI_NAME);
    assert_eq!(spec::ENTRY.description, facts::ENTRY_DESCRIPTION);
    assert_eq!(spec::ENTRY.category, facts::NAV_CATEGORY);
    // 成品说明 ≠ 名称、含空格(registry 形态闸同口径,登记当天不红)。
    assert!(facts::ENTRY_DESCRIPTION.contains(' '));
    assert_ne!(facts::ENTRY_DESCRIPTION, facts::HANXI_NAME);
    // 原句必须整句在册(裁剪偏离成文引用它,不许有人把原句也换了)。
    assert!(facts::HANXI_DESCRIPTION.starts_with("Windows Subsystem for Linux"));
    assert_eq!(d.nav_id, facts::NAV_ID);
    assert_eq!(d.nav_order, facts::NAV_ORDER);
}

#[test]
fn module_shape_and_registration_are_native() {
    let m = Wsl;
    assert!(matches!(m.kind(), ModuleKind::Native));
    assert!(
        m.spec().is_none(),
        "自建轨不构造 Spec(D57a 裁决,sysinfo/wifi 同式)"
    );
    let entry = spec::entry();
    assert!(!entry.hidden);
    assert_eq!(entry.kind, KindTag::Native);
}

/// **墓碑回归闸**(键拆两枚之后必须有的三条,2026-12-07 主会话):
/// ① 只勾存量伞键 `wsl` 的一份**合法**档 ⇒ 启停两动词都拒(零消费点不是放行凭据);
/// ② 这份文件**不许被拒采信** —— 未知键才连坐,`wsl` 仍是合法键,所以同文件里别的真键
///    照常生效(这条就是"留位"的唯一理由,删键会封死全部受闸能力);
/// ③ 拆出来的两枚**各管各的**:只勾 `wsl_start` ⇒ 启放行、停仍拒(子能力独立批准的正形)。
#[test]
fn legacy_umbrella_grant_authorizes_nothing_but_keeps_the_file_legal() {
    use bg_kernel::capswitch::{check, Capability, Decision};
    // 引擎构造照 gate 那一族的同款:取数件/执行件都给"能成"的形状 ⇒ 这一条只测**闸**
    let eng_for = |dir: &std::path::Path| {
        wired_with(
            CountingSource {
                calls: AtomicUsize::new(0),
                outcome: Ok(installed_view()),
            },
            FixedActions::ok(
                receipt("confirmed_running", true, true, "x"),
                receipt("confirmed_stopped", true, true, "x"),
            ),
            Some(dir.to_path_buf()),
        )
    };
    let dir = gate_dir("legacy", Some(CAP_LEGACY_ONLY));
    let eng = eng_for(&dir);
    for verb in ["wsl.start", "wsl.stop"] {
        let v = wsl::reply(&eng, verb, &json!({"name": "Debian"})).unwrap();
        assert_eq!(
            v["stage"], "gate",
            "只勾伞键时 {verb} 竟然放行 ⇒ 墓碑被当成了放行凭据:{v}"
        );
        assert_eq!(v["issued"], false, "拒手不许留下发起痕迹:{v}");
    }
    // 同文件不连坐:另一枚真键在这份档里没写 ⇒ 合法 NotGranted,而不是"整份不可采信"
    let d = check(&dir, Capability::PortScan);
    assert!(
        !matches!(d, Decision::GrantUntrusted(_)),
        "存量伞键不该让整份档不可采信:{d}"
    );
    cleanup(&dir);

    // ③ 各管各的:只勾 wsl_start
    let dir = gate_dir(
        "half",
        Some(r#"{"version":1,"grants":{"wsl_start":true,"wsl_stop":false}}"#),
    );
    let eng = eng_for(&dir);
    let on = wsl::reply(&eng, "wsl.start", &json!({"name": "Debian"})).unwrap();
    let off = wsl::reply(&eng, "wsl.stop", &json!({"name": "Debian"})).unwrap();
    assert_ne!(on["stage"], "gate", "启已放行,停那一枚不该把它带回来:{on}");
    assert_eq!(off["stage"], "gate", "只勾 start 时 stop 必须仍拒:{off}");
    cleanup(&dir);
}

// ---------------------------------------------------------------------------
// D69 续条(2026-12-07 主会话):行内动作钮的下发契约 —— 屏上那两颗钮真能发对东西
// ---------------------------------------------------------------------------

/// 结果表每一行必须带**两颗**钮(启动/停止),且三段齐全:
/// · `method` ∈ `spec::ACTION_VERBS`(不是字面量第二份)
/// · `argKey` == `spec::ARG_NAME_KEY`(键名漂了 ⇒ 方言层收到"缺参数",屏上就是"点了没反应")
/// · `argValue` == 该行原文的发行版名(不重新拼、不 trim —— 执行侧另有字符闸)
/// 非 `installed` 档没有行 ⇒ 一颗钮都不许长(未装机凭空长出"启动 Debian"就是演)。
#[test]
fn rows_carry_two_action_buttons_with_the_dialect_own_keys() {
    let v = report_list(&installed_view());
    let rows = v["rows"].as_array().expect("installed 档必须有行");
    assert_eq!(rows.len(), 2, "本判据吃 installed_view 的两行 fixture");
    for (i, row) in rows.iter().enumerate() {
        let acts = row["actions"]
            .as_array()
            .expect("每一行都必须带 actions 数组(空数组也不行:两颗钮是这一家的出口)");
        assert_eq!(acts.len(), 2, "第 {i} 行的钮数不对:{acts:?}");
        for (j, a) in acts.iter().enumerate() {
            assert_eq!(
                a["method"].as_str(),
                Some(spec::ACTION_VERBS[j]),
                "第 {i} 行第 {j} 颗钮的方法名与本家动词表漂了:{a}"
            );
            assert_eq!(
                a["argKey"].as_str(),
                Some(spec::ARG_NAME_KEY),
                "参数键名必须取 `spec::ARG_NAME_KEY` 单源:{a}"
            );
            assert_eq!(
                a["argValue"].as_str(),
                row["name"].as_str(),
                "参数值必须是该行原文的发行版名:{a}"
            );
            assert!(
                !a["label"].as_str().unwrap_or("").is_empty(),
                "钮不许长一张没有字的脸:{a}"
            );
            // D67 续(2026-12-07 主会话):**停止是不可逆动作 ⇒ 必须先确认;启动不是,不许拦**。
            // 钉的是"哪一颗该拦、哪一颗不该拦"的分工:两颗都拦会把机主烦死,
            // 两颗都不拦就是拿一次误点换掉别人未存盘的工作。
            if j == 1 {
                assert_eq!(
                    a["confirm"].as_bool(),
                    Some(true),
                    "停止这颗没声明 confirm:{a}"
                );
                let body = a["confirmBody"].as_str().unwrap_or_default();
                assert!(
                    !body.is_empty(),
                    "confirm=true 却不给正文 ⇒ 装配根会拒发:{a}"
                );
                assert!(
                    body.contains(row["name"].as_str().unwrap()),
                    "确认正文必须指名道姓(哪一行就是哪一个发行版):{body}"
                );
                assert!(
                    body.contains("未保存") && body.contains("无法撤回"),
                    "正文要说清后果与不可逆,不许只写一句确定吗:{body}"
                );
            } else {
                assert!(
                    a["confirm"].as_bool() != Some(true),
                    "启动这颗不该拦确认框(可逆动作被确认框淹掉,机主会开始无脑点确认):{a}"
                );
            }
        }
    }
    // 非 installed 的三档:零行零钮
    for verdict in ["vacant", "not-installed", "unreadable"] {
        let o = view(verdict, "x");
        let got = report_list(&o);
        assert_eq!(
            got["rows"].as_array().map(|a| a.len()).unwrap_or(0),
            0,
            "{verdict} 档不该有行,更不该有钮"
        );
    }
}
