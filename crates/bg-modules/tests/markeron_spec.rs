//! markeron 的 spec/方言**离线判据闸** —— 零网络、零下载、零进程、零弹框、零读写机主文件。
//!
//! 取证来源:hanxi `internal/modules/markeron/` 逐文件读 + 上游 `ifer47/markeron`
//! （raw 源码、GitHub API、**一枚便携包的下载与解包**）的全部结果单源落在
//! `src/markeron/facts.rs`;本文件只吃那份表与 `spec.rs` 的声明面，不再碰网络。
//!
//! # 本家要钉死的四件真问题（任务书口径 → 判据名）
//! 1. **drawing 是推算位，必须自曝来源**:`drawing_report_always_self_reports_its_basis` + `parity_flips_only_for_the_own_running_instance`（hanxi `models.go:3-4、:7` / `instance.go:81、:160-162、:218-224`）;
//! 2. **信使 = 不受治理的一次性拉起；未接线就不许演成已切换**: `messenger_spec_is_second_instance_not_copydata` + `toggle_without_seam_never_claims_completion` + `toggle_with_seam_still_claims_only_delivery` + `messenger_lifecycle_rows_are_the_three_hanxi_rules`;
//! 3. **external 在场时 stop 拒杀**:`external_stop_never_kills_and_never_claims_a_kill` + `stopped_flag_is_not_a_kill_receipt`（hanxi `service.go:400-403` 指引逐字）;
//! 4. **描述逐字对照 catalog.go:285 并按「：」裁剪**:`description_is_verbatim_catalog_and_trimmed_by_colon`（裁剪理由在 `facts::ENTRY_DESCRIPTION` 注:「：」后是子功能列举，同先例 rufus/mangodisk）。
//!
//! **为什么不依赖注册**:`pub mod markeron;` 由主会话代加（lib.rs 归他人），本闸用
//! `#[path]` 把 mod.rs（连带 facts.rs/spec.rs）编进测试 crate，并配 registry/trait_ 两个
//! 别名模块与一枚同形 `register_module!`。注册行落地后可换成
//! `use bg_modules::markeron::{self, facts, spec};`，**判据一字不改**（papertodo/quicklook 同法）。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的，今天没消费点不等于死码

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use bg_artifact::fetch::Asset;
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Messenger,
    ProofClass, Quirks, QuitSignal, RadarPolicy, Residue,
};
use bg_modules::trait_::{Module, ModuleKind};
use registry::{CatalogEntry, KindTag};
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里:注册行归主会话，
    // 但方言的 rpc 面必须在**本波**就被判据咬住（词表与能力位一致性全靠它）。
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身（路径式宏调用要求宏在 crate 根可见）。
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

#[path = "../src/markeron/mod.rs"]
mod markeron;

use markeron::facts;

fn s() -> &'static bg_artifact::spec::Spec {
    &markeron::spec::SPEC
}

fn entry() -> &'static CatalogEntry {
    &markeron::spec::ENTRY
}

fn action(id: &str) -> bg_artifact::spec::ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("markeron 的声明面缺动作 {id}"))
        .clone()
}

/// 未接信使的引擎（生产默认态:静态位空，这里显式构造以便两路同测）。
fn eng_unwired() -> markeron::Engine {
    markeron::Engine::with_messenger(None)
}

fn reply(eng: &markeron::Engine, method: &str, args: Value) -> Value {
    eng.reply(method, &args)
        .unwrap_or_else(|e| panic!("{method} 应回 Ok，得 Err {e}"))
}

fn reply_err(eng: &markeron::Engine, method: &str, args: Value) -> String {
    match eng.reply(method, &args) {
        Ok(v) => panic!("{method} 不在词表内却返回了 Ok:{v}"),
        Err(e) => e,
    }
}

/// 成功拉起且**记录调用**的信使替身。
#[derive(Default)]
struct Recording {
    calls: Mutex<Vec<PathBuf>>,
}

impl markeron::MarkerMessenger for Recording {
    fn spawn_second_instance(&self, exe: &Path) -> Result<(), String> {
        self.calls.lock().unwrap().push(exe.to_path_buf());
        Ok(())
    }
}

/// 拉起失败的信使替身（hanxi `messenger.go:22-24` 的 `cmd.Start()` 失败面）。
struct Failing(&'static str);

impl markeron::MarkerMessenger for Failing {
    fn spawn_second_instance(&self, _exe: &Path) -> Result<(), String> {
        Err(self.0.to_string())
    }
}

fn json_haystack(v: &Value) -> String {
    v.to_string()
}

/// **话术面**扫描器:递归取对象里的字符串值，**数组整块跳过**。
/// 理由:同一份 JSON 里挂着 `forbidden_phrases`/`missing` 这类禁词表与缺件清单，
/// 拿全文做禁词扫会扫到词表自身（假阳性），也会让"缺件清单里出现 `已切换`"这种
/// 真问题被混进噪音里。话术（message/proof/guidance/信号描述）全是对象里的字符串 ⇒ 扫这些。
fn speech(v: &Value) -> String {
    let mut out = String::new();
    match v {
        Value::Object(map) => {
            for val in map.values() {
                out.push_str(&speech(val));
                out.push('\n');
            }
        }
        Value::String(text) => out.push_str(text),
        _ => {}
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 文案与目录字段（逐字对 catalog.go:282-293）
// ─────────────────────────────────────────────────────────────────────────

/// 描述句 = hanxi 原句逐字;ENTRY 取「：」前段（口径成文处 `registry.rs:26-45`，
/// 先例 rufus/bcu/mangodisk「：」后是子功能列举 ⇒ 丢弃）。
/// 钉住的失败模式:有人**改写**文案（把未接线的「标注开关」说成在册能力）或
/// 有人把裁剪口径用成"整句照抄"（那会让目录句承诺今天做不到的事）。
#[test]
fn description_is_verbatim_catalog_and_trimmed_by_colon() {
    assert_eq!(
        facts::HANXI_DESCRIPTION,
        "收纳屏幕标注工具 MarkerOn：版本管理、JobObject 托管启停与标注开关",
        "hanxi catalog.go:285 与 module.go:35 的同句必须逐字"
    );
    assert_eq!(facts::HANXI_NAME, "MarkerOn 标注"); // catalog.go:284 / module.go:33
    assert_eq!(entry().name_cn, facts::HANXI_NAME);
    let head = facts::HANXI_DESCRIPTION.split('：').next().unwrap();
    assert_eq!(
        facts::ENTRY_DESCRIPTION,
        head,
        "ENTRY 串必须按「：」口径取自原句首段，不是另写一句"
    );
    assert_eq!(entry().description, facts::ENTRY_DESCRIPTION);
    assert!(!entry().description.contains('：'), "裁完不许还留着分隔符");
    assert!(
        !entry().description.contains("标注开关"),
        "未接线的子功能不许混进目录句（它的账在 actions[].served=Unwired）"
    );
}

/// 目录条目其余字段与 hanxi 同值;入口面含 tray（本家有托盘命令，与 wsl 那条不同）。
#[test]
fn entry_matches_catalog_fields() {
    let e = entry();
    assert_eq!(e.id, "markeron"); // catalog.go:283
    assert_eq!(e.id, s().id, "目录 id 与 spec id 必须同值（路由键单源）");
    assert_eq!(e.category, "desktop"); // catalog.go:286 / navigation.ts:210 两证
    assert!(matches!(e.kind, KindTag::Hosted));
    assert!(!e.hidden);
    assert_eq!(e.wave, 1);
    assert!(e.aliases.contains(&"markeron"));
    assert_eq!(
        facts::HANXI_CAPABILITIES,
        ["hosted-versions", "managed-process", "tray-commands"]
    );
    assert_eq!(
        facts::HANXI_ENTRY_POINTS,
        ["rpc", "navigation", "search", "tray"]
    );
    assert_eq!(facts::PLATFORMS, ["windows"]); // catalog.go:290
    assert_eq!(facts::HOST_RANGE, "*");
    assert!(facts::PERMISSIONS.is_empty());
    assert_eq!(facts::TRAY_COMMAND_LABEL, "开启/停止屏幕标注"); // module.go:58
    assert_eq!(facts::NAV_ROUTE, "/ext/markeron"); // module.go:48 / navigation.ts:275
    assert_eq!(facts::NAV_ICON, "app:markeron");
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 词表（状态五档 / outcome 三档 / stage 三档互不相犯）
// ─────────────────────────────────────────────────────────────────────────

/// outcome 三档逐字 `started`/`toggled`/**`external-toggled`**（hanxi `models.go:6`）。
/// 反例:把第三档写成 "external"（那说的是实例归属，不是这次做了什么）。
#[test]
fn outcome_vocabulary_is_the_three_evidenced_rows() {
    assert_eq!(facts::OUTCOMES, ["started", "toggled", "external-toggled"]);
    assert!(facts::is_outcome("started"));
    assert!(facts::is_outcome("external-toggled"));
    assert!(
        !facts::is_outcome("external"),
        "\"external\" 是状态词表的档，不在 outcome 域——混用就是把归属当结果"
    );
    assert!(
        !facts::is_outcome("toggled-external"),
        "词表外的一律不认，不给近似拼写开门"
    );
    let keys: Vec<&str> = facts::OUTCOME_SEMANTICS.iter().map(|(k, _)| *k).collect();
    assert_eq!(keys, facts::OUTCOMES, "语义表必须与词表一一对应，不漏不多");
}

/// 状态词表五档 + 内核 stopping 折并进 running（hanxi `mapState` 的原注逐字在册）。
#[test]
fn state_vocabulary_has_five_rows_and_folds_stopping() {
    assert_eq!(
        facts::STATES,
        ["stopped", "starting", "running", "failed", "external"]
    );
    assert!(facts::is_state("external"));
    assert!(
        !facts::is_state("stopping"),
        "本家词表没有 stopping——终止窗口对前端保持 running（instance.go:254-255）"
    );
    assert_eq!(facts::STOPPING_FOLDS_INTO, "running");
    assert!(facts::STOPPING_PROOF.contains("instance.go:25"));
    assert!(facts::SNAPSHOT_FIELDS.contains(&"drawing"));
    assert_eq!(
        facts::SNAPSHOT_FIELDS.len(),
        9,
        "Snapshot 九字段逐字对 instance.go:45-55"
    );
}

/// stage 域（接线态+投递事实）与 outcome 域（装配根的语义账）**永不互折**:
/// 缺件不是 outcome，started 不是接线态。
#[test]
fn stage_and_outcome_domains_never_meet() {
    let stages = ["unwired", "issued", "refused"];
    for st in stages {
        assert!(
            !facts::OUTCOMES.contains(&st),
            "stage 词 {st} 不许进 outcome 域"
        );
        assert!(
            !facts::STATES.contains(&st),
            "stage 词 {st} 也不许冒充实例状态"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 红线 1:drawing 推算位必须自曝来源
// ─────────────────────────────────────────────────────────────────────────

/// 每一帧 drawing 报告都恒 `measured:false`、basis 点名奇偶推算、desync 点名快捷键;
/// 禁词（实测/已回读/已确认一致…）一条都不许出现。
/// 钉住的失败模式:有人把推算值演成实测值（hanxi 自己明说"仅自有实例可信"）。
#[test]
fn drawing_report_always_self_reports_its_basis() {
    for state in facts::STATES
        .iter()
        .copied()
        .chain(std::iter::once("unwired"))
    {
        for inferred in [None, Some(false), Some(true)] {
            let r = facts::drawing_report(state, inferred);
            let hay = json_haystack(&r);
            assert_eq!(
                r["measured"],
                json!(false),
                "{state} 档的 drawing 不是实测: {hay}"
            );
            assert!(
                r["basis"].as_str().unwrap().contains("推算"),
                "依据必须自曝是奇偶推算: {hay}"
            );
            assert!(
                r["desync"].as_str().unwrap().contains("快捷键"),
                "失同步成因必须点名用户直按快捷键: {hay}"
            );
            for forbid in facts::FORBIDDEN_MEASURED_CLAIMS {
                assert!(
                    !hay.contains(forbid),
                    "推算位话术里出现实测口吻的禁词 {forbid:?}: {hay}"
                );
            }
        }
    }
    // 自有 running 才有值;其余档连"false"都不给（hanxi instance.go:148「无本地标注态可言」）
    assert_eq!(
        facts::drawing_report("running", Some(true))["value"],
        json!(true)
    );
    assert_eq!(
        facts::drawing_report("running", None)["value"],
        json!(false)
    );
    for other in ["external", "stopped", "failed", "starting", "unwired"] {
        let r = facts::drawing_report(other, Some(true));
        assert!(
            r["value"].is_null(),
            "{other} 档不许给出标注态（调用方递进来的推算位在这里被丢掉）"
        );
        assert!(
            r["trust"].as_str().unwrap().contains("无本地标注态可言"),
            "其余档的可信度口径要点名出处: {r}"
        );
    }
}

/// 奇偶翻转的**唯一**条件是自有 running 实例（hanxi `instance.go:160-162`）:
/// 内核态非 running 时"投了信使也不动账"。反例:给 external 也翻一次 = 谎报一致。
#[test]
fn parity_flips_only_for_the_own_running_instance() {
    assert!(
        facts::parity_next("running", false),
        "running 档 false→true 要翻"
    );
    assert!(
        !facts::parity_next("running", true),
        "running 档 true→false 要翻"
    );
    for state in ["external", "stopped", "failed", "starting", "quitting", ""] {
        assert!(
            !facts::parity_next(state, false),
            "{state} 档不许翻奇偶账（外部实例的标注态百工一概不知）"
        );
        assert!(facts::parity_next(state, true), "{state} 档同理不得翻转");
    }
}

/// 方言侧的 running 档标题不得把推算位烤进定值文案（「开启标注 / 退出标注」是 hanxi
/// 前端六态钮 `markeron.ts:72-90` 的形状，百工的 `title_for` 只按实例状态给话术）。
#[test]
fn title_for_never_bakes_the_parity_into_a_label() {
    let a = action("toggle_annotate");
    for (state, text) in &a.title_for {
        assert!(
            facts::STATES.contains(&state.as_str()) || state == "stopping",
            "title_for 的键必须在家族状态词表内，得 {state}"
        );
        for forbid in ["已切换", "开启标注", "退出标注", "标注已开启"] {
            assert!(
                !text.contains(forbid),
                "{state} 档话术把推算位演成了结果（含 {forbid:?}）:{text}"
            );
        }
        assert!(
            text.contains("推算") || text.contains("信使") || text.contains("启动"),
            "{state} 档话术要说明这次动作到底是什么:{text}"
        );
    }
    assert_eq!(
        a.label,
        facts::TRAY_COMMAND_LABEL,
        "钮名取 hanxi 托盘命令逐字"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 4. 红线 2:信使面（声明位 + 三条生命周期 + 缺件/已接两路话术）
// ─────────────────────────────────────────────────────────────────────────

/// 声明位是 `SecondInstance`，**不是** `CopyData`:hanxi 一行 WM_COPYDATA 都没写，
/// 它拉一个同路径实例让上游插件自己转发（`instance/messenger.go:19-27`）。
/// 反例:有人拿已入库的 `encode_copydata` 去声明 CopyData{1542} —— 那是替机主抢路线裁决。
#[test]
fn messenger_spec_is_second_instance_not_copydata() {
    assert!(
        matches!(s().process.messenger, Some(Messenger::SecondInstance)),
        "本家的信使必须是 SecondInstance（hanxi 同形），得 {:?}",
        s().process.messenger
    );
    // 上游证据本身要在册（裁决时拿得到，不靠记忆）
    assert_eq!(facts::SI_DW_DATA, 1542); // single_instance_win.rs:52
    assert!(facts::COPYDATA_PAYLOAD_SHAPE.contains("UTF-8"));
    assert!(
        !facts::COPYDATA_PAYLOAD_SHAPE.contains("UTF-16"),
        "载荷是 UTF-8（上游 :296-297 `format!(\"{{cwd}}|{{args}}\\0\")`）——引擎字段注里那句 UTF-16 是错账，已列 R 条目"
    );
}

/// 三条生命周期纪律逐字在册:不 Wait / 不进 Job / 立即 Release，各配一手出处与后果。
#[test]
fn messenger_lifecycle_rows_are_the_three_hanxi_rules() {
    assert_eq!(
        facts::MESSENGER_LIFECYCLE.len(),
        3,
        "hanxi messenger.go:12-18 的原注就三条，不多不少"
    );
    let joined: Vec<&str> = facts::MESSENGER_LIFECYCLE
        .iter()
        .map(|(r, _, _)| *r)
        .collect();
    assert!(joined[0].contains("不 Wait"), "{joined:?}");
    assert!(joined[1].contains("不进 Job"), "{joined:?}");
    assert!(joined[2].contains("Release"), "{joined:?}");
    for (rule, proof, consequence) in facts::MESSENGER_LIFECYCLE {
        assert!(
            !rule.is_empty() && !consequence.is_empty(),
            "三列都不得留空:{rule}"
        );
        assert!(
            proof.contains("messenger.go:") || proof.contains("instance.go:"),
            "每条纪律都要一手出处行号，得 {proof}"
        );
    }
    assert!(facts::NO_WINDOW_INTERVENTION_PROOF.contains("messenger.go:17"));
}

/// **缺件档**（本波的真实出厂态）:stage=unwired、三枚布尔全 false、outcome 为 null，
/// 全文扫一遍没有任何完成断言，且点名缺的是哪一枚引擎件。
#[test]
fn toggle_without_seam_never_claims_completion() {
    let eng = eng_unwired();
    let v = reply(&eng, "messenger.toggle", json!({ "state": "running" }));
    assert_eq!(v["stage"], json!("unwired"));
    assert_eq!(v["delivered"], json!(false), "没接线就不能说投递过");
    assert_eq!(v["confirmed"], json!(false));
    assert_eq!(v["killed"], json!(false));
    assert!(v["outcome"].is_null(), "方言层不产 outcome（账在装配根）");
    assert_eq!(v["message"], json!(facts::TOGGLE_UNWIRED_MESSAGE));
    let hay = speech(&v);
    for forbid in facts::FORBIDDEN_TOGGLE_CLAIMS {
        assert!(
            !hay.contains(forbid),
            "缺件档话术出现完成断言 {forbid:?}: {hay}"
        );
    }
    let missing = v["missing"].as_array().unwrap();
    assert!(
        !missing.is_empty(),
        "缺件档必须点名缺什么，不许只说\"不可用\""
    );
    // 缺件清单是**数组**（话术扫描刻意跳过数组，见 speech()），这里按原文全量扫
    let full = json_haystack(&v);
    assert!(
        full.contains("SecondInstance") && full.contains("零消费点"),
        "缺件要指到引擎件本身: {full}"
    );
    assert!(
        hay.contains(facts::HOTKEY_UPSTREAM),
        "缺件时要把用户引向上游自己的快捷键，别让人干等: {hay}"
    );
    // 静态位的实况:本波装配根尚未注入（注册行也没落），所以 has_messenger() 必为 false
    assert!(
        !markeron::has_messenger(),
        "方言层今天不该出现\"已接线\"的实况（判据的这条在装配根接线那天会红，届时随接线一起改）"
    );
}

/// **已接档**:接缝 Ok 只等于"信使已拉起" —— delivered=true 而 confirmed=false，
/// 仍然一条完成断言都不许有;并钉接缝收到的就是调用方给的那个 exe（不猜路径、不改写）。
#[test]
fn toggle_with_seam_still_claims_only_delivery() {
    let rec = std::sync::Arc::new(Recording::default());
    let eng = markeron::Engine::with_messenger(Some(rec.clone()));
    let v = reply(
        &eng,
        "messenger.toggle",
        json!({ "state": "running", "exe": "C:\\baigongdata\\versions\\markeron\\markeron_2.41.0\\MarkerOn.exe" }),
    );
    assert_eq!(v["stage"], json!("issued"));
    assert_eq!(v["delivered"], json!(true));
    assert_eq!(
        v["confirmed"],
        json!(false),
        "上游 5s 自退 / 挂死场 8s 接管，百工不等回执，就不能说已确认"
    );
    assert!(v["outcome"].is_null());
    assert_eq!(v["drawing"]["measured"], json!(false));
    let hay = speech(&v);
    for forbid in facts::FORBIDDEN_TOGGLE_CLAIMS {
        assert!(
            !hay.contains(forbid),
            "已接档话术出现完成断言 {forbid:?}: {hay}"
        );
    }
    let calls = rec.calls.lock().unwrap();
    assert_eq!(calls.len(), 1, "一次调用拉起一个信使，不叠第二发");
    assert_eq!(
        calls[0],
        PathBuf::from("C:\\baigongdata\\versions\\markeron\\markeron_2.41.0\\MarkerOn.exe"),
        "exe 逐字透传（hanxi messenger.go:20-21 连 cmd.Dir 都取 exe 所在目录，不做二次解析）"
    );
}

/// 接缝 Err 时:原因原文搬运，不许折叠成"已投递"（档案 #32 的镜像形状）。
#[test]
fn toggle_with_failing_seam_keeps_the_cause() {
    let eng = markeron::Engine::with_messenger(Some(std::sync::Arc::new(Failing(
        "CreateProcessW 拒绝访问(5)",
    ))));
    let v = reply(
        &eng,
        "messenger.toggle",
        json!({ "state": "running", "exe": "D:\\x\\MarkerOn.exe" }),
    );
    assert_eq!(v["stage"], json!("refused"));
    assert_eq!(v["delivered"], json!(false));
    let msg = v["message"].as_str().unwrap();
    assert!(
        msg.contains("CreateProcessW 拒绝访问(5)"),
        "原因要原文: {msg}"
    );
    assert!(msg.contains(facts::TOGGLE_FAILED_PREFIX));
    for forbid in facts::FORBIDDEN_TOGGLE_CLAIMS {
        assert!(
            !msg.contains(forbid),
            "失败话术不许混进完成断言 {forbid:?}: {msg}"
        );
    }
}

/// 已接线但调用方没给 exe ⇒ 拒，不猜路径（猜 = 拿别的版本目录的 exe 当信使）。
#[test]
fn toggle_without_exe_is_refused_not_guessed() {
    let rec = std::sync::Arc::new(Recording::default());
    let eng = markeron::Engine::with_messenger(Some(rec.clone()));
    let v = reply(&eng, "messenger.toggle", json!({ "state": "running" }));
    assert_eq!(v["stage"], json!("refused"));
    assert_eq!(v["delivered"], json!(false));
    assert!(
        rec.calls.lock().unwrap().is_empty(),
        "参数不全就不该动手拉进程"
    );
}

/// `messenger.contract` 把"声明位有、执行位没有"这件事一次说清（wsl/ccswitch 同形）:
/// wired 随实况翻转，缺件与禁词一并下发。
#[test]
fn messenger_contract_reports_the_real_wiring_state() {
    let v = reply(&eng_unwired(), "messenger.contract", json!({}));
    assert_eq!(v["wired"], json!(false));
    assert_eq!(v["declared"], json!("SecondInstance"));
    assert!(!v["missing"].as_array().unwrap().is_empty());
    assert!(v["lifecycle"].is_array());
    assert!(!v["forbidden_phrases"].as_array().unwrap().is_empty());
    assert!(
        v["measured"]["cmd"]
            .as_str()
            .unwrap()
            .contains("SecondInstance"),
        "接线态要留可复跑的取证命令"
    );
    let wired = reply(
        &markeron::Engine::with_messenger(Some(std::sync::Arc::new(Recording::default()))),
        "messenger.contract",
        json!({}),
    );
    assert_eq!(
        wired["wired"],
        json!(true),
        "接缝注入当天这份契约自动翻绿，UI 零改动"
    );
    // 身份面:五名 + 判别码 + 四枚超时逐条在册（供路线裁决与后续接线用）
    let id = reply(&eng_unwired(), "messenger.identity", json!({}));
    assert_eq!(id["mutex"], json!("com.markeron.app-sim"));
    assert_eq!(id["message_class"], json!("com.markeron.app-sic"));
    assert_eq!(id["dw_data"], json!(1542));
    assert_eq!(id["timeouts_ms"].as_array().unwrap().len(), 4);
    assert!(id["namespace"].as_str().unwrap().contains("session-local"));
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 红线 3:external 在场时 stop 的行为（拒杀，不是接管）
// ─────────────────────────────────────────────────────────────────────────

/// external 档 stop 不越权强杀:指引逐字取 hanxi `service.go:402`，
/// 且话术里不许出现任何"已终止/已杀掉"字样（先例 airsnip `external_stop_never_kills`）。
#[test]
fn external_stop_never_kills_and_never_claims_a_kill() {
    let v = facts::stop_outcome("external");
    assert_eq!(v["external"], json!(true));
    assert_eq!(
        v["stopped"],
        json!(false),
        "外部实例不在管辖范围，不能报\"停了\""
    );
    assert_eq!(v["killed"], json!(false));
    assert_eq!(v["message"], json!(facts::EXTERNAL_GUIDANCE));
    assert!(
        facts::EXTERNAL_GUIDANCE.contains("托盘"),
        "指引要给出用户真能操作的那扇门（托盘退出）"
    );
    let hay = speech(&v);
    for forbid in facts::FORBIDDEN_EXTERNAL_KILL_CLAIMS {
        assert!(
            !hay.contains(forbid),
            "external 档出现强杀口吻的禁词 {forbid:?}: {hay}"
        );
    }
    // 方言投影同一判据（别在 rpc 里另写一套话术）
    let r = reply(
        &eng_unwired(),
        "stop.contract",
        json!({ "state": "external" }),
    );
    assert_eq!(r["outcome"]["message"], json!(facts::EXTERNAL_GUIDANCE));
    let r_speech = speech(&r);
    for forbid in facts::FORBIDDEN_EXTERNAL_KILL_CLAIMS {
        assert!(
            !r_speech.contains(forbid),
            "stop.contract 的话术面出现 {forbid:?}: {r_speech}"
        );
    }
    // 声明面也站这条:外部实例的"结束"只走 terminate_external，不走 stop
    assert!(s()
        .actions
        .iter()
        .any(|a| a.id == "terminate_external" && a.served == ActionSupport::Wired));
    assert!(
        s().quirks.contains(Quirks::EXTERNAL_INSTANCES),
        "不置 EXTERNAL_INSTANCES 就等于宣称本家不会报外部态"
    );
}

/// hanxi 的 `StopOutcome.Stopped` 在静止态也为 true（只看 err，不看场上有没有进程）——
/// 百工侧另立 `killed` 位自曝"这次到底动没动进程"。这条分歧必须有闸:
/// 反例 = 有人把 killed 也写成 `!external`（静止态就谎称杀过东西）。
#[test]
fn stopped_flag_is_not_a_kill_receipt() {
    let idle = facts::stop_outcome("stopped");
    assert_eq!(idle["stopped"], json!(true), "与 hanxi 同口径:终态是停止");
    assert_eq!(
        idle["killed"],
        json!(false),
        "场上没有百工的进程，就不能说终止过"
    );
    assert!(idle["message"].as_str().unwrap().contains("没有进程被终止"));

    let mine = facts::stop_outcome("running");
    assert_eq!(mine["killed"], json!(true));
    assert_eq!(mine["grace_ms"], json!(facts::STOP_GRACE_MS));

    let never = facts::stop_outcome("whatever");
    assert_eq!(
        never["killed"],
        json!(false),
        "词表外的档位一律保守:不承诺动过手"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 启停/进程面（逐字对 hanxi 与内核）
// ─────────────────────────────────────────────────────────────────────────

/// 停止 = 零宽限整树强杀 ⇒ `QuitSignal::Immediate`。
/// 反例:填 WindowClose 就是给一条 hanxi 与内核都不存在的优雅通道签字。
#[test]
fn quit_signal_is_immediate_because_zero_grace() {
    assert_eq!(s().process.quit_signal, QuitSignal::Immediate);
    assert_eq!(s().process.grace_ms, None, "Immediate 档宽限无意义");
    assert_eq!(facts::STOP_GRACE_MS, 0);
    assert!(facts::STOP_PROOF.contains("Stop(0)"));
    assert!(
        facts::STOP_PROOF.contains(":291"),
        "内核跳过优雅通道的条件位要指到行号: {}",
        facts::STOP_PROOF
    );
    assert!(
        s().quit_advisory.contains("整树"),
        "退出告示要说清实走通道: {}",
        s().quit_advisory
    );
    assert!(
        !s().quit_advisory.contains("已保存") || s().quit_advisory.contains("不保证"),
        "不许把上游是否落盘演成事实: {}",
        s().quit_advisory
    );
}

/// 「不随百工关闭」是上游产品事实（默认独立运行），声明位必须授权;
/// 而 Job 语义仍写死 KILL_ON_JOB_CLOSE 为默认档。
#[test]
fn detached_ok_and_follow_on_exit_default() {
    assert!(
        s().process.detached_ok,
        "hanxi store.go:17 默认 false ⇒ service.go:370 拉 Detached"
    );
    // 走方言下发的实况字段判（常量上的 assert! 会被 clippy 判成空断言）
    assert_eq!(
        reply(&eng_unwired(), "lifecycle.timings", json!({}))["follow_on_exit_default"],
        json!(false),
        "hanxi store.go:17 默认 false ⇒ 本家出厂即「不随百工关闭」"
    );
    assert!(facts::JOB_SEMANTICS.contains("KILL_ON_JOB_CLOSE"));
    let InstallChannel::PortableZip(zip) = &s().install_channel else {
        panic!("本家是便携解包通道，得 {:?}", s().install_channel)
    };
    assert_eq!(zip.proof, InstalledProof::DirAnchor);
    assert!(zip.hosts_process);
    assert!(!zip.requires_elevation);
    assert_eq!(zip.residue, Residue::DirOnly);
}

/// 冷启动恒零参数、零环境注入、零窗口旗（三处 hanxi 一手实证）。
#[test]
fn cold_start_has_no_args_no_env_no_window_flags() {
    assert!(
        s().process.args.is_empty(),
        "instance.go:129 的 Args 生产恒 nil"
    );
    assert!(
        s().process.env.is_empty(),
        "markeron 全包 env 注入零命中（实测 grep）"
    );
    assert!(
        s().process.spawn_flags.is_empty(),
        "messenger.go:17-18 与 instance.go:124-125 两处同文:刻意不设 HideWindow"
    );
    assert_eq!(s().process.exe, facts::EXE_NAME);
    assert_eq!(facts::EXE_NAME, "MarkerOn.exe");
}

/// 窗台账只有**一件**且有出处:overlay 窗标题 `MarkerOn`（上游 config 字面量）⇒ 本家落进
/// 「有窗」一支;单实例消息窗类名**不进** `window_class`（它不是可关主窗），
/// `has_main_window` 仍 false（hanxi 的 RPC 面没有 OpenWindow，唤窗不是本家动作）。
/// 反例:拿 `-sic` 去填 window_class = 让引擎的优雅通道撞一个隐藏消息窗。
#[test]
fn window_ledger_has_exactly_the_evidenced_overlay_title() {
    assert!(
        s().process.window_class.is_none(),
        "消息窗类名不是可关主窗，不许进台账"
    );
    assert_eq!(
        s().process.window_title_like.as_deref(),
        Some(facts::UPSTREAM_WINDOW_TITLE),
        "有窗支的依据 = 上游 tauri.conf.json 的 overlay 窗标题（2026-12-07 raw 实测）"
    );
    assert_eq!(facts::UPSTREAM_WINDOW_TITLE, "MarkerOn");
    assert_eq!(facts::UPSTREAM_WINDOW_LABEL, "overlay");
    assert!(
        facts::OTHER_WINDOWS_NOTE.contains("未实证"),
        "settings/toolbar 两扇的动态题名不许当成台账"
    );
    assert!(!s().has_main_window);
    assert_eq!(facts::MESSAGE_WINDOW_CLASS, "com.markeron.app-sic");
    assert_eq!(facts::MESSAGE_WINDOW_TITLE, "com.markeron.app-siw");
    assert_eq!(
        s().process.mutex.as_deref(),
        Some(facts::SINGLE_INSTANCE_MUTEX),
        "就绪与 external 分档的权威信号 = 命名互斥体"
    );
    assert!(facts::SINGLE_INSTANCE_MUTEX.ends_with("-sim"));
    assert!(facts::UPSTREAM_GATE_MUTEX.ends_with("-sin"));
    // ReadyProbe 装不下句柄因子 ⇒ 留 None（openidea/bcu 同档）
    assert!(s().process.ready_probe.is_none());
}

/// 单一互斥体、单一实例语义:不置 SINGLE_INSTANCE_GLOBAL（上游裸名 CreateMutexW，
/// 无 `Global\` 前缀 ⇒ 会话内单实例，跨会话不共享）。
#[test]
fn quirks_set_only_external_instances() {
    let q = s().quirks;
    assert!(q.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(
        !q.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "互斥体是 session-local（single_instance_win.rs:139）"
    );
    assert!(
        !q.contains(Quirks::ELEVATE),
        "hanxi markeron 无提权链（实测 grep 零命中）"
    );
    assert!(
        !q.contains(Quirks::DATA_RELOCATE),
        "便携改道是上游标记文件，不是百工做的"
    );
    assert!(!q.contains(Quirks::HIDDEN_DEFAULT));
    assert!(!q.contains(Quirks::NO_KILL_ON_EXIT));
}

/// 无空闲退出、无 stdout 面、无第二数据目录（三条都是实测零命中）。
#[test]
fn no_idle_no_stdout_no_config_dir() {
    assert_eq!(
        s().idle_policy,
        IdlePolicy::Never,
        "shouldIdleQuit 全包零命中"
    );
    assert!(!s().idle_requires_window_closed);
    assert!(
        !s().has_stdout_log,
        "StdoutPipe/StdinPipe 零命中，回调只注册 OnState"
    );
    assert!(
        s().config_dir.is_empty(),
        "数据在托管版本目录内的 data\\，无 %APPDATA% 型第二落点 ⇒ 空串（判据见 spec 注）"
    );
    assert_eq!(
        s().shortcut_name,
        "MarkerOn 标注",
        "hanxi service.go:514 字面量逐字"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 版本面与取包闸（全部吃 2026-12-07 的实测表）
// ─────────────────────────────────────────────────────────────────────────

fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/.../{name}"),
        browser: Some(format!(
            "https://github.com/ifer47/markeron/releases/download/v2.41.0/{name}"
        )),
        size: Some(facts::MEASURED_ZIP_BYTES),
        digest: digest.map(str::to_string),
    }
}

/// 同 Release 并挂的 16 枚兄弟资产必须全部挑不中，只放行便携 zip 那一枚;
/// 无便携资产的老版本（实测 v0.0.9 行）必须整条挑不中。
#[test]
fn asset_gate_rejects_the_sixteen_siblings() {
    let mut rows: Vec<Asset> = facts::MEASURED_SIBLING_ASSETS
        .iter()
        .map(|n| asset(n, None))
        .collect();
    rows.push(asset(
        "MarkerOn_2.41.0_x64_portable.zip",
        Some(&format!("sha256:{}", facts::MEASURED_ZIP_SHA256)),
    ));
    let hit = s().asset.pick(&rows, "v2.41.0");
    assert_eq!(
        hit.map(|a| a.name.as_str()),
        Some("MarkerOn_2.41.0_x64_portable.zip"),
        "取包闸要恰好挑中官方便携归档"
    );
    // 改名史与安装器行:整条挑不中（不是"挑错一个"）
    let legacy: Vec<Asset> = [
        "MarkOn_0.0.5_x64-setup.exe",
        "ZoomIt.Annotator-Windows-0.0.1-Setup.exe",
        "MarkerOn_0.0.9_x64-setup.exe",
        "MarkerOn_0.0.9_x64_zh-CN.msi",
    ]
    .iter()
    .map(|n| asset(n, Some("sha256:beef")))
    .collect();
    assert!(s().asset.pick(&legacy, "v0.0.9").is_none());
    // 修订重传/错版防线:名里版本段与目标版本不符 ⇒ 挑不中（PortableZip 的硬门）
    let mismatched = vec![asset(
        "MarkerOn_9.9.9_x64_portable.zip",
        Some("sha256:beef"),
    )];
    assert!(
        s().asset.pick(&mismatched, "v2.41.0").is_none(),
        "把 9.9.9 的包当 2.41.0 装 = 错版，这道门必须焊死"
    );
}

/// **裸名形制在本家没有依据**:实测 83/83 条便携资产名都带版本段。
/// 反例:有人"图省事"改声明成 PortableZipBareName —— 那会把防错版硬门摘掉。
#[test]
fn bare_asset_name_gate_is_measured_not_assumed() {
    assert!(
        matches!(s().asset, AssetRule::PortableZip { .. }),
        "本家的形制是 PortableZip（版本段硬门成立），得 {:?}",
        s().asset
    );
    assert_eq!(
        facts::MEASURED_PORTABLE_ROWS,
        facts::MEASURED_PORTABLE_WITH_VERSION_IN_NAME,
        "「名字里带版本段」必须是实测计数，不许引用旧读数"
    );
    assert_eq!(s().asset.pattern(), facts::ASSET_PATTERN);
}

/// 摘要硬闸开着的依据是实测覆盖率 + hanxi 的"缺摘要一律拒装"原文。
#[test]
fn official_digest_gate_is_opened_on_measurement() {
    assert!(
        s().require_official_digest,
        "hanxi manager.go:175-180 本就拒无校验安装"
    );
    assert_eq!(
        facts::MEASURED_PORTABLE_WITH_DIGEST,
        facts::MEASURED_PORTABLE_ROWS,
        "开闸的前提是覆盖全量:今天 83/83"
    );
    assert_eq!(facts::MEASURED_ZIP_SHA256.len(), 64);
    assert!(facts::MEASURED_ZIP_SHA256
        .chars()
        .all(|c| c.is_ascii_hexdigit()));
    assert!(
        !facts::MEASURED_ZIP_SHA256.contains("sha256:"),
        "常量存的是纯 hex，`algo:` 前缀由 API 原样给（混进来会让下游再剥一次，两处各剥 = 档案 #2）"
    );
    assert!(
        !facts::RUNTIME_PREREQ.is_empty(),
        "就绪超时话术要指向 WebView2，不许甩锅下载失败"
    );
    assert!(facts::READY_TIMEOUT_MESSAGE.contains("WebView2"));
    assert!(facts::ABNORMAL_EXIT_MESSAGE.contains("WebView2"));
}

/// 布局:平铺根 + 两件必含（exe 非空 ∧ 0 字节便携标记），逐字对 hanxi 与实测包体。
#[test]
fn layout_is_flat_and_requires_the_portable_mark() {
    let l = &s().layout;
    assert_eq!(
        l.tree_prefix, "markeron_",
        "hanxi manager.go:25-26 原注（历史布局 markeron_2.9.4）"
    );
    assert_eq!(l.anchor, facts::EXE_NAME);
    assert!(l.anchor_at_root, "实测平铺 + hanxi 直接 stat 根目录");
    assert_eq!(l.required, vec![facts::EXE_NAME, facts::PORTABLE_MARK]);
    assert_eq!(facts::MEASURED_ZIP_ENTRIES.len(), 3);
    for need in &l.required {
        assert!(
            facts::MEASURED_ZIP_ENTRIES.contains(&need.as_str()),
            "必含件 {need} 不在实测包体清单里 = 声明与事实分家"
        );
    }
    assert_eq!(facts::MEASURED_EXE_BYTES, 9_159_168);
}

/// tag/radar 两闸取值与实测同向;hanxi 的正则闸表达不了，缺口成文在册。
#[test]
fn tag_and_radar_gates_match_measurement() {
    assert_eq!(s().update.radar, RadarPolicy::StableOnly);
    assert!(
        s().update.strip_suffixes.is_empty(),
        "tag 逐字即版本，没有后缀要剥"
    );
    assert_eq!(
        s().tag_glob,
        None,
        "实测 151/151 条 tag 已合规 ⇒ 不假装 glob 能表达正则"
    );
    assert_eq!(
        facts::MEASURED_SEMVER_TAG_ROWS,
        facts::MEASURED_RELEASE_ROWS
    );
    assert_eq!(facts::MEASURED_RELEASE_ROWS, 151);
    assert_eq!(facts::MEASURED_PRERELEASE_ROWS, 0);
    assert!(
        facts::TAG_GATE_GAP.contains("glob"),
        "缺口要说明为什么表达不了: {}",
        facts::TAG_GATE_GAP
    );
    assert!(
        s().min_version.is_none(),
        "hanxi 无 minHostedVersion（实测零命中）"
    );
    assert!(
        !s().radar_opt_out,
        "hanxi module.go:103-107 实现 UpdateChecker ⇒ 进雷达"
    );
    // 取数窗口差异（hanxi per_page=60 vs 引擎 100）登记在册
    assert!(facts::HANXI_FEED_URL.contains("per_page=60"));
    assert_eq!(facts::MEASURED_HANXI_WINDOW_ROWS, 60);
    assert_eq!(
        facts::MEASURED_HANXI_WINDOW_WITH_PORTABLE,
        60,
        "窗口内全含便携资产 ⇒ 这条差异不影响今天可装集"
    );
    assert_eq!(facts::UPSTREAM_LICENSE, "MIT");
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 动作表（只声明有出处的动词；未接线的不假绿）
// ─────────────────────────────────────────────────────────────────────────

/// 动作 id 集合逐字钉死:六颗有据（五颗 hanxi RPC + 一颗百工新增 terminate），
/// 三颗刻意不进（open_window / open_config_dir / import_local —— hanxi 没有）。
#[test]
fn actions_are_only_the_evidenced_verbs() {
    let mut ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "create_shortcut",
            "open_dir",
            "open_repo",
            "set_active",
            "terminate_external",
            "toggle_annotate",
            "uninstall"
        ]
    );
    for absent in [
        "open_window",
        "open_config_dir",
        "import_local",
        "hide",
        "shot",
    ] {
        assert!(
            !ids.contains(&absent),
            "{absent} 在 hanxi markeron 的 RPC 面不存在，不许进声明面"
        );
    }
    for id in ["set_active", "uninstall"] {
        assert_eq!(
            action(id).scope,
            ActionScope::Version,
            "{id} 必须指名版本（hanxi 的行钮自带版本参数）"
        );
    }
    assert_eq!(action("toggle_annotate").scope, ActionScope::Module);
    // open_dir 是唯一迁出通道:advisory 指到的那颗必须真在册
    assert!(s().uninstall_advisory.contains("打开位置"));
    assert!(ids.contains(&"open_dir"));
}

/// 那颗特有钮**已接线**（2026-12-07 主会话：`bg_process::messenger::spawn_untracked` +
/// `bootstrap::wire_native` 注入 + `Command::Module` 补 exe），所以 `served` 必须是 Wired；
/// 但 **`proof_class` 仍须是 Unprovable** —— 这条才是本闸的重点：
/// 接线只买到"发得出信使"，没买到"确知标注切换成功"（上游主实例自己翻态，
/// 用户按快捷键还会让推算位脱同步，`instance.go:81` 原注）。
/// 钉住的失败模式很具体：后人把 served 翻成 Wired 时**顺手**把 proof 也翻成 StateFlip，
/// 屏上就会出现"点了就说已切换"的谎 —— 那正是判据 11（缺件档不发完成断言）
/// 与判据 12（已接档只说投递）合起来拦的东西。
#[test]
fn toggle_action_is_wired_but_still_unprovable() {
    let a = action("toggle_annotate");
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "引擎件已接线 ⇒ served 必须如实翻成 Wired（翻回 Unwired 就是屏上少一颗真能用的钮）"
    );
    assert_eq!(
        a.proof_class,
        ProofClass::Unprovable,
        "百工没有回读通道，就不能标 StateFlip/WindowAppears"
    );
    // 落空档回落到 ProofClass 的话术，不许空串上屏
    assert_eq!(
        a.phrase_for("no-such-state"),
        ProofClass::Unprovable.phrase()
    );
    assert!(!a.phrase_for("no-such-state").contains("成功"));
}

/// terminate 那颗钮必须走**有窗支**说法并把平台披露逐字带齐。
/// 早期稿按"无窗台账"写过话术；2026-12-07 取到上游 `tauri.conf.json` 的 overlay 窗标题
/// （`title: "MarkerOn"`）一手证据后翻成有窗支 —— 针与两条全表扫同源:
/// `bg-modules/tests/terminate_action.rs::windowless_modules_never_promise_a_graceful_exit`
/// 与 `bg-app/tests/ui_navigation.rs::terminate_button_reaches_all_declaring_modules`
/// （注册当天它们会把 markeron 直接卷进去，本闸提前把针钉在声明面这一侧）。
#[test]
fn terminate_title_matches_the_windowed_branch() {
    let a = action("terminate_external");
    let ext = a
        .title_for
        .iter()
        .find(|(k, _)| k == "external")
        .expect("external 档话术必须在册")
        .1
        .clone();
    for must in [
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "先弹确认框",
        "完整路径",
        "以回执为准",
        "默认先请它自行退出",
        "宽限耗尽才强杀",
    ] {
        assert!(
            ext.contains(must),
            "external 档缺平台披露「{must}」（同一功能不许三种说法）:{ext}"
        );
    }
    for forbid in ["已杀掉", "成功结束", "没有窗口可投", "当场强杀"] {
        assert!(
            !ext.contains(forbid),
            "有窗支的话术不许宣布结果、也不许把优雅通道说没（命中 {forbid:?}）:{ext}"
        );
    }
    assert!(
        ext.contains("没有实测过"),
        "有窗不等于保证请得动它自己退出，实况必须交回回执:{ext}"
    );
    assert!(
        ext.contains("身份") || ext.contains("PID"),
        "确认框要回显身份（D23 平台件形状）"
    );
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
}

// ─────────────────────────────────────────────────────────────────────────
// 9. 数据落点与卸载话术（本家最要命的一句）
// ─────────────────────────────────────────────────────────────────────────

/// 卸载附注必须点名 `data` 目录、不可恢复、迁出通道，且**不许**照抄 hanxi 那句
/// 「卸载只删程序、数据原地保留」（照抄 = 让机主丢批注配置）。
#[test]
fn uninstall_advisory_names_the_data_dir_and_escape_hatch() {
    let a = &s().uninstall_advisory;
    for need in ["data", "不可恢复", "打开位置"] {
        assert!(a.contains(need), "卸载话术缺 {need:?}:{a}");
    }
    for forbid in ["数据原地保留", "卸载只删程序"] {
        assert!(
            !a.contains(forbid),
            "照抄 hanxi 那句就成了谎报（含 {forbid:?}）:{a}"
        );
    }
    assert!(
        a.contains("外部自行启动的实例"),
        "外部实例不受卸载影响这件事也要说清"
    );
    // 与上游"覆盖 exe 保留 data"的口径冲突必须点名（这是机主裁决项，不是悄悄吞掉）
    assert!(
        a.contains("每个版本各有一份 data"),
        "版本隔离与上游升级姿势的冲突要写明:{a}"
    );
    let d = reply(&eng_unwired(), "data.contract", json!({}));
    assert_eq!(d["dir"], json!("data"));
    assert!(json_haystack(&d).contains("README"));
    assert_eq!(d["shared_with_upstream"], json!(false));
    assert!(!s().data_dir_shared_with_upstream);
}

// ─────────────────────────────────────────────────────────────────────────
// 10. 方言词表与出处完备性
// ─────────────────────────────────────────────────────────────────────────

/// 表外方法名**机械拒**（拒语带方法名），表内方法名全部 Ok。
#[test]
fn dialect_word_list_is_closed() {
    let eng = eng_unwired();
    for m in [
        "messenger.contract",
        "messenger.toggle",
        "messenger.identity",
        "drawing.contract",
        "state.table",
        "outcome.table",
        "stop.contract",
        "lifecycle.timings",
        "install.contract",
        "data.contract",
    ] {
        let _ = reply(&eng, m, json!({ "state": "running" }));
    }
    for bad in [
        "markeron.launch",
        "toggle",
        "ToggleAnnotate",
        "open_window",
        "",
    ] {
        let e = reply_err(&eng, bad, json!({}));
        assert!(
            e.contains(bad) || bad.is_empty(),
            "拒语要能指到调用方写的那颗: {e}"
        );
    }
}

/// Module 契约位:托管轨 + spec() 非空（方言不藏第二份声明面）。
#[test]
fn module_contract_is_hosted_with_a_spec() {
    let m = markeron::Markeron::default();
    assert!(matches!(m.kind(), ModuleKind::Hosted));
    assert!(
        std::ptr::eq(m.spec().unwrap(), s()),
        "spec() 必须与声明面同址（不发第二份）"
    );
    assert!(markeron::spec().id == facts::HANXI_ID);
}

/// 时序数值逐条对源（800ms 这条是本家特有，别家都没有）;每条都带 `文件:行`。
#[test]
fn timings_are_row_cited() {
    let eng = eng_unwired();
    let v = reply(&eng, "lifecycle.timings", json!({}));
    assert_eq!(v["ready_timeout_ms"], json!(facts::READY_TIMEOUT_MS));
    assert_eq!(
        v["settle_delay_ms"],
        json!(800_u64),
        "service.go:28 逐字 800ms"
    );
    assert_eq!(
        v["external_watch_ms"],
        json!(5000_u64),
        "service.go:29 逐字 5s"
    );
    assert_eq!(
        v["probe_poll_ms"],
        json!(100_u64),
        "probe_windows.go:29-41 的 100ms 探针节拍"
    );
    assert!(v["settle_why"]
        .as_str()
        .unwrap()
        .contains("消息窗口注册完毕"));
    assert!(!v["follow_on_exit_default"].as_bool().unwrap());

    // 出处完备性表:每条数值都要能在 provenance 里指到 hanxi 的 `文件:行`
    let rows: &[(&str, &str)] = &[
        ("ready", "service.go:27"),
        ("settle", "service.go:28"),
        ("watch", "service.go:29"),
        ("toggle-flow", ":355"),
        ("outcome-rows", "models.go:6"),
        ("drawing-parity", "instance.go:81"),
        ("stop-zero", "instance.go:134"),
        ("mutex-name", "prober.go:5"),
        ("digest-root", "manager.go:173"),
        ("layout-gate", "manager.go:298"),
        ("feed-window", "downloader.go:23"),
        ("tag-regex", "downloader.go:43"),
        ("external-refusal", "service.go:400"),
        ("ledger", "store.go:10"),
    ];
    let corpus: String = [
        facts::DRAWING_PROOF,
        facts::STOP_PROOF,
        facts::EXTERNAL_STOP_IS_NOOP,
        facts::LEDGER_PROOF,
        facts::HANXI_TAG_REGEX_SOURCE,
        facts::DIGEST_GATE_PROOF,
        facts::LAYOUT_PROOF,
        facts::FEED_WINDOW_PROOF,
        facts::EXTERNAL_NEEDS_ANY_INSTALLED_EXE,
    ]
    .concat()
        + &json_haystack(&v)
        + &json_haystack(&reply(&eng, "install.contract", json!({})))
        + &json_haystack(&reply(&eng, "messenger.contract", json!({})))
        + &json_haystack(&reply(&eng, "outcome.table", json!({})))
        + &json_haystack(&reply(&eng, "state.table", json!({})))
        + &json_haystack(&reply(
            &eng,
            "stop.contract",
            json!({ "state": "external" }),
        ));
    for (what, needle) in rows {
        assert!(
            corpus.contains(needle),
            "数值/判据 {what} 的出处 {needle:?} 在方言下发的证据文本里找不到 —— 说明这条事实没被带出，装成有出处就是假账"
        );
    }
}

/// 缺件清单三枚各点名:引擎件（含建议签名）、消费点、账目位。反例 = 只写一句"未接线"。
#[test]
fn unwired_message_names_the_missing_engine_piece() {
    assert_eq!(facts::MESSENGER_MISSING.len(), 3);
    let joined = facts::MESSENGER_MISSING.join("|");
    assert!(
        joined.contains("spawn_untracked"),
        "要给出建议签名: {joined}"
    );
    assert!(joined.contains("bg-process"), "落点要指到 crate: {joined}");
    assert!(
        joined.contains("hosted_action"),
        "消费点要指到装配根的分支: {joined}"
    );
    assert!(
        joined.contains("不受治理的一次性拉起") && joined.contains("SecondInstance"),
        "缺件清单要指到引擎件与它的声明位: {joined}"
    );
    // 三条纪律本身另有闸（messenger_lifecycle_rows_are_the_three_hanxi_rules），
    // 这里只补一条:缺件档**同时**把纪律带出去，接线那天不会照着"随手 Wait"实现。
    let lifecycle = facts::MESSENGER_LIFECYCLE
        .iter()
        .map(|(r, _, _)| *r)
        .collect::<Vec<_>>()
        .join("|");
    assert!(
        lifecycle.contains("不 Wait")
            && lifecycle.contains("不进 Job")
            && lifecycle.contains("Release"),
        "三条纪律逐条在册: {lifecycle}"
    );
    let items = facts::WIRING_ITEMS.join("|");
    assert!(
        items.contains("set_messenger"),
        "接缝注入点要写出来: {items}"
    );
    assert!(!facts::ENGINE_READY.is_empty());
}

/// 不接管任何全局热键:声明面与方言面都不许出现"已接管/注册热键"的字样，
/// 上游快捷键只作为**指引**出现。
#[test]
fn hotkey_is_not_hijacked() {
    assert_eq!(facts::HOTKEY_UPSTREAM, "Ctrl+Shift+D");
    for a in &s().actions {
        assert!(
            !a.id.contains("hotkey") && !a.label.contains("热键"),
            "本家没有热键接管动作，得 {}",
            a.id
        );
    }
    let eng = eng_unwired();
    for m in ["messenger.contract", "outcome.table", "stop.contract"] {
        let hay = json_haystack(&reply(&eng, m, json!({ "state": "running" })));
        for forbid in ["已接管快捷键", "已注册热键", "禁用了上游快捷键"] {
            assert!(!hay.contains(forbid), "方言面不许许诺接管快捷键: {forbid}");
        }
    }
    assert!(
        facts::TOGGLE_UNWIRED_MESSAGE.contains(facts::HOTKEY_UPSTREAM),
        "缺件档要把用户引向上游快捷键这条真出口"
    );
}

/// 推算位不许出现在任何"已确认"式的回执字段里:三档 stage 的 drawing.measured 恒 false。
#[test]
fn no_reply_stage_marks_drawing_as_measured() {
    let eng_ok = markeron::Engine::with_messenger(Some(std::sync::Arc::new(Recording::default())));
    let cases = [
        reply(
            &eng_unwired(),
            "messenger.toggle",
            json!({ "state": "running" }),
        ),
        reply(
            &eng_ok,
            "messenger.toggle",
            json!({ "state": "running", "exe": "X:\\MarkerOn.exe" }),
        ),
        reply(
            &eng_unwired(),
            "drawing.contract",
            json!({ "state": "running", "drawing": true }),
        ),
        reply(
            &eng_unwired(),
            "stop.contract",
            json!({ "state": "external" }),
        ),
    ];
    for c in &cases {
        let hay = json_haystack(c);
        // drawing 报告在场时，measured 必须为 false（stop.contract 不含 drawing 报告，跳过）
        if let Some(d) = c.get("drawing").or_else(|| c.get("report")) {
            assert_eq!(d["measured"], json!(false), "{hay}");
            assert!(d["basis"].as_str().unwrap().contains("推算"), "{hay}");
        }
    }
}
