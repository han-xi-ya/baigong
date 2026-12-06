//! envcheck(**检测半边 D57a ⑨ + 装/升执行半边 D57b ⑩**)的**离线判据闸** ——
//! 检测段零网络、零 PATH 搜索、零子进程、零磁盘;执行段一切"跑 npm"都由替身接缝记账。
//!
//! ## 这里钉三件最容易出事的东西(逐条对任务书红线)
//! 1. **红线①(声明面零写动词)**:三层机械钉 —— ① 动词表(`QUERY_VERBS`/`ENTRY_POINTS`/
//!    description)零 install/update/uninstall;② 分派面:这些方法名(连同 omp/npm 真名)一律
//!    吃 unknown-method 拒,已接/未接两态都一样;③ 每一串下发文本扫"完成式装升卸"话术。
//!    **连 Unwired 都不许标** —— 本家没有 install-unwired 这种"禁用钮"。
//!    **D57b ⑩ 口径**:装/升已派工 ⇒ 执行档判据在文件尾"执行档"段(EXEC_VERBS 两颗、
//!    白名单当场拒零子进程、闸四态、单槽、终态话术、卸族词全表扫);只读三层原样。
//! 2. **红线②(四态不折叠)**:已装且判得清 / 已装但版本读不出 / 这台没装 / 探测失败,
//!    四套 status 键 + 四套 label + 非空 hint(除 installed),互不折叠;
//!    旧仓把后两态塞进 `error` 的口径在这里**拆开**。
//! 3. **红线③(官网出网走注入缝,未注入走缺件档)**:`upstream.query` 未注入 ⇒ ok=false +
//!    unwired + missing,**绝不回 relation=latest / "没有新版"**;注入后查询失败 ⇒
//!    remoteError 透传 + relation=unknown(与"已是最新"分家,ACCEPTANCE A-SYSTEM)。
//!
//! ## 其余钉的死法
//! Git 脱敏(token/凭据 URL/Authorization 头/proxy/秘密后缀 → [已脱敏],user.email 豁免,
//! credential.helper 保留)、空间家底部分结果可见(Partial)、逐工具版本解析对旧仓样本、
//! 关系推导、路径归一、目录条目自洽。
//!
//! ## 为什么不依赖注册
//! `pub mod envcheck;` 由主会话代加(lib.rs 归他人),本闸照 `sysinfo_spec.rs`/`portkill_spec.rs`
//! 用 `#[path]` 把方言 `mod.rs` 编进测试 crate,配 `registry`/`trait_` 别名与同形 `register_module!`
//! 解路径引用。注册行落地后这几行可换成 `use bg_modules::envcheck::{self, collect, facts, spec};`,
//! **判据一字不改**。
//!
//! ## 为什么全部与机型无关
//! 采集项的**值**一个都不钉(换台机器就红是假判据);钉的是形状(状态、键、词表、档位、话术)
//! 与版本解析/换算规则的**定值对表**(对旧仓样本串,任何机器同一组输入同一组期望)。
#![allow(dead_code)]

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bg_modules::trait_::Module;
use registry::KindTag;
use serde_json::{json, Value};

mod registry {
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}
mod trait_ {
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身(路径式宏调用要求宏在 crate 根可见)。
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

#[path = "../src/envcheck/mod.rs"]
mod envcheck;

use envcheck::collect::{
    self, classify_config, detector, DetectProbe, DirView, DiskProbe, Engine, GitConfigProbe,
    Release, ToolUsageView, UpstreamProbe, UpstreamView, DETECTORS,
};
use envcheck::exec::{self, NpmExec};
use envcheck::facts::{self, compare_versions, ConfigState, Relation, MASKED_VALUE};
use envcheck::spec::{
    CAPABILITIES, DECL, ENTRY_POINTS, EXEC_VERBS, FORBIDDEN_DECLARATIONS, HOSTED_ONLY_VERBS,
    PERMISSIONS, QUERY_VERBS,
};

// ── 替身三缝 ──────────────────────────────────────────────────────────────

/// 可控本地探测件:每工具配 which/run_version;stub 集;git 配置原始回包。
#[derive(Default)]
struct FakeDetect {
    paths: BTreeMap<&'static str, Option<String>>,
    outputs: BTreeMap<&'static str, Result<String, String>>,
    stubs: BTreeSet<&'static str>,
    git_config: Option<GitConfigProbe>,
}

impl FakeDetect {
    fn new() -> Self {
        Self::default()
    }
    fn installed(mut self, name: &'static str, path: &str, out: &str) -> Self {
        self.paths.insert(name, Some(path.to_string()));
        self.outputs.insert(name, Ok(out.to_string()));
        self
    }
    fn unreadable(self, name: &'static str, path: &str, out: &str) -> Self {
        self.installed(name, path, out)
    }
    fn missing(mut self, name: &'static str) -> Self {
        self.paths.insert(name, None);
        self
    }
    fn exec_fail(mut self, name: &'static str, path: &str, err: &str) -> Self {
        self.paths.insert(name, Some(path.to_string()));
        self.outputs.insert(name, Err(err.to_string()));
        self
    }
    fn store_stub(mut self, name: &'static str, path: &str) -> Self {
        self.paths.insert(name, Some(path.to_string()));
        self.outputs.insert(name, Ok(String::new()));
        self.stubs.insert(name);
        self
    }
    fn with_git_config(mut self, cfg: GitConfigProbe) -> Self {
        self.git_config = Some(cfg);
        self
    }
}

impl DetectProbe for FakeDetect {
    fn which(&self, name: &str) -> Option<String> {
        // 未配置的工具:默认"已装在 /usr/bin/<name>",让全表探测不炸(单态测才用显式项)
        match self.paths.get(name) {
            Some(p) => p.clone(),
            None => Some(format!("/usr/bin/{name}")),
        }
    }
    fn run_version(&self, exe: &str, _args: &[&str]) -> Result<String, String> {
        // 反查 name(我们只按工具名建表)
        for name in DETECTORS.iter().map(|d| d.name) {
            if self.outputs.contains_key(name)
                && self.paths.get(name).and_then(|p| p.as_deref()) == Some(exe)
            {
                return self.outputs.get(name).unwrap().clone();
            }
        }
        // 找不到匹配路径时按 exe 尾名匹配(便于全表测)
        let tail = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
        for (name, r) in &self.outputs {
            if name == &tail {
                return r.clone();
            }
        }
        Ok(format!("{exe} version 1.0.0"))
    }
    fn is_store_stub(&self, _exe: &str) -> bool {
        // 由调用侧按 name 判定:这里无 exe→name 映射,故 FakeDetect 用 stubs + 空输出触发 ProbeFailed;
        // 单测显式测 stub 时通过 outputs=Ok("") + stubs 命中(见 detect_one 先判 outputs Err/空)
        false
    }
    fn git_config(&self) -> GitConfigProbe {
        match &self.git_config {
            Some(cfg) => clone_git_config(cfg),
            None => GitConfigProbe::Ok("user.name=Tester\n".to_string()),
        }
    }
}

fn clone_git_config(cfg: &GitConfigProbe) -> GitConfigProbe {
    match cfg {
        GitConfigProbe::NotFound => GitConfigProbe::NotFound,
        GitConfigProbe::Ok(s) => GitConfigProbe::Ok(s.clone()),
        GitConfigProbe::Failed {
            output,
            timed_out,
            detail,
        } => GitConfigProbe::Failed {
            output: output.clone(),
            timed_out: *timed_out,
            detail: detail.clone(),
        },
    }
}

/// is_store_stub 真实按路径特征实现(单测里 python 的 WindowsApps 路径命中)。
/// 上面 FakeDetect::is_store_stub 返回 false 是占位;store-stub 测用 `StubPython` 专用件。
struct StubPython {
    exe: String,
}
impl DetectProbe for StubPython {
    fn which(&self, name: &str) -> Option<String> {
        if name == "python" {
            Some(self.exe.clone())
        } else {
            None
        }
    }
    fn run_version(&self, _exe: &str, _args: &[&str]) -> Result<String, String> {
        Ok(String::new()) // 存根:无输出
    }
    fn is_store_stub(&self, exe: &str) -> bool {
        exe.to_lowercase().contains("windowsapps")
    }
    fn git_config(&self) -> GitConfigProbe {
        GitConfigProbe::NotFound
    }
}

#[derive(Default)]
struct FakeUpstream {
    results: BTreeMap<&'static str, Result<UpstreamView, String>>,
}
impl FakeUpstream {
    fn with(mut self, tool: &'static str, view: UpstreamView) -> Self {
        self.results.insert(tool, Ok(view));
        self
    }
    fn failing(mut self, tool: &'static str, err: &str) -> Self {
        self.results.insert(tool, Err(err.to_string()));
        self
    }
}
impl UpstreamProbe for FakeUpstream {
    fn releases(&self, tool: &str) -> Result<UpstreamView, String> {
        self.results
            .get(tool)
            .cloned()
            .unwrap_or_else(|| Err("未配置官网源".into()))
    }
}

#[derive(Default)]
struct FakeDisk {
    rows: Vec<ToolUsageView>,
}
impl DiskProbe for FakeDisk {
    fn usage(&self, _installed: &[(&str, &str)]) -> Vec<ToolUsageView> {
        self.rows.clone()
    }
}

fn view(releases: Vec<Release>, fetched: Option<u64>) -> UpstreamView {
    UpstreamView {
        releases,
        fetched_at_ms: fetched,
    }
}

fn reply(engine: &Engine, method: &str, args: Value) -> Result<Value, String> {
    collect::reply(engine, method, &args)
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

// ===========================================================================
// 红线① —— 声明面 / 分派面 / 全文面,三层机械钉死装/升/卸
// ===========================================================================

/// 层1:动词表与入口面零个装/升/卸/更/修/跳。
#[test]
fn declared_surface_has_zero_write_or_jump_verbs() {
    for declared in QUERY_VERBS {
        for forbidden in FORBIDDEN_DECLARATIONS
            .iter()
            .chain(HOSTED_ONLY_VERBS.iter())
        {
            assert!(
                !declared.eq_ignore_ascii_case(forbidden)
                    && !declared.to_lowercase().contains(forbidden)
                    && !format!("{declared}.").contains(forbidden)
                    && !declared.contains(&format!("_{forbidden}")),
                "声明动词 {declared} 命中禁表 {forbidden}"
            );
        }
    }
    // 六枚只读动词都在场
    for required in [
        "tools.detect",
        "git.config",
        "upstream.query",
        "disk.usage",
        "env.plan",
        "env.sensitivity",
    ] {
        assert!(QUERY_VERBS.contains(&required), "缺声明动词 {required}");
    }
    // 入口面零 install/version(那两个由 spec() 在场表达,本家 spec()=None)
    assert_eq!(ENTRY_POINTS, ["rpc", "navigation", "search"].as_slice());
    for forbidden in ["install", "uninstall", "start", "stop", "version"] {
        assert!(!ENTRY_POINTS.contains(&forbidden), "入口面混进 {forbidden}");
    }
    assert!(CAPABILITIES.is_empty());
    assert!(PERMISSIONS.is_empty());
}

/// 层2:装/升/卸/修/omp/npm/裸动词一类,已接与未接两态一律吃 unknown-method 拒。
#[test]
fn write_and_hosted_methods_are_refused_in_both_states() {
    let wired = Engine {
        detect: Some(Arc::new(FakeDetect::new().installed(
            "git",
            "/usr/bin/git",
            "git version 2.46.0.windows.1",
        ))),
        upstream: Some(Arc::new(FakeUpstream::default())),
        disk: Some(Arc::new(FakeDisk::default())),
    };
    let detached = Engine::detached();
    let attempts = [
        "install",
        "update",
        "upgrade",
        "uninstall",
        "repair",
        "omp_install",
        "omp_update",
        "omp_uninstall",
        "install_npm",
        "upgrade_npm",
        "uninstall_npm",
        "open_url",
        "reveal",
        "start",
        "stop",
        "set_active",
        "open_dir",
        "terminate",
        "detect_install",
        "tools.install",
        "git.install",
    ];
    for verb in attempts {
        for (tag, eng) in [("wired", &wired), ("detached", &detached)] {
            let err = reply(eng, verb, json!({}))
                .expect_err(&format!("{tag} 态下写动词 {verb} 竟被受理")[..]);
            assert!(
                err.contains("unknown envcheck dialect method"),
                "{tag}/{verb}: {err}"
            );
        }
    }
}

/// 层3:三份只读回执(已接/未接)的每一串,都不许出现"完成式装升卸"话术。
#[test]
fn replies_never_carry_write_completion_phrase() {
    let wired = Engine {
        detect: Some(Arc::new(FakeDetect::new().with_git_config(
            GitConfigProbe::Ok("user.email=a@b.c\nuser.name=T\n".to_string()),
        ))),
        upstream: Some(Arc::new(FakeUpstream::default().with(
            "git",
            view(
                vec![Release {
                    version: "2.46.1.windows.1".into(),
                    published: "2025-01-01".into(),
                    stale: false,
                }],
                Some(1),
            ),
        ))),
        disk: Some(Arc::new(FakeDisk {
            rows: vec![ToolUsageView {
                tool: "git",
                display: "Git",
                dirs: vec![DirView {
                    kind: facts::KIND_INSTALL,
                    label: "Git 安装目录",
                    path: "C:\\Program Files\\Git".into(),
                    exists: true,
                    bytes: 1024,
                    files: 10,
                    partial: false,
                    error_count: 0,
                    note: None,
                    verdict: facts::VERDICT_KEEP,
                }],
            }],
        })),
    };
    let probes: &[(&str, Value)] = &[
        ("tools.detect", json!({})),
        ("git.config", json!({})),
        ("upstream.query", json!({"tool": "git"})),
        ("disk.usage", json!({})),
        ("env.plan", json!({})),
        ("env.sensitivity", json!({})),
    ];
    for engine in [Engine::detached(), wired] {
        for (method, args) in probes {
            let v =
                reply(&engine, method, args.clone()).unwrap_or_else(|e| panic!("{method}: {e}"));
            let mut texts = Vec::new();
            walk_strings(&v, &mut texts);
            for text in &texts {
                for claim in facts::FORBIDDEN_CLAIMS {
                    assert!(
                        !text.contains(claim),
                        "{method} 的下发内容命中装升卸完成式「{claim}」:{text}"
                    );
                }
            }
        }
    }
}

/// 红线①补充:**没有 install-unwired 这种入口** —— 缺件档只说只读接缝,绝不提装/升/卸。
#[test]
fn detached_missing_names_only_read_seams() {
    let v = reply(&Engine::detached(), "tools.detect", json!({})).unwrap();
    assert_eq!(v["ok"], json!(false));
    assert!(v["unwired"].is_string());
    let mut texts = Vec::new();
    walk_strings(&v, &mut texts);
    let joined = texts.join("\n").to_lowercase();
    for verb in [
        "install",
        "uninstall",
        "upgrade",
        "omp_install",
        "install_npm",
    ] {
        assert!(
            !joined.contains(verb),
            "缺件档冒出写动词入口 {verb}:{joined}"
        );
    }
    // 未接线态必须一次列齐三枚接缝的缺件
    assert!(v["missing"].as_array().unwrap().len() >= 2, "缺件要列齐");
    for m in v["missing"].as_array().unwrap() {
        let s = m.as_str().unwrap_or_default();
        assert!(
            s.contains("bg_win32::") || s.contains("bg_process") || s.contains("bg_artifact::"),
            "缺件必须点到具体采集件/通道,实得 {s}"
        );
    }
}

// ===========================================================================
// 红线② —— 四态不折叠
// ===========================================================================

/// Installed / Unreadable / Missing / ProbeFailed 四态各自 key、各自 label、hint 非空(除 installed)。
#[test]
fn the_four_states_never_collapse() {
    let eng = Engine {
        detect: Some(Arc::new(
            FakeDetect::new()
                .installed("git", "/usr/bin/git", "git version 2.46.0.windows.1") // installed
                .unreadable("go", "/usr/bin/go", "go version ???") // unreadable(输出在场解析落空)
                .missing("python") // missing
                .exec_fail("node", "/usr/bin/node", "boom"), // probe-failed
        )),
        upstream: None,
        disk: None,
    };
    let v = reply(&eng, "tools.detect", json!({})).unwrap();
    let find = |name: &str| -> Value {
        v["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == json!(name))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let git = find("git");
    let go = find("go");
    let py = find("python");
    let node = find("node");

    let keys: Vec<&str> = [&git, &go, &py, &node]
        .iter()
        .map(|t| t["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        vec!["installed", "unreadable", "missing", "probe-failed"]
    );
    // 四个 status 互不相同
    for i in 0..keys.len() {
        for j in i + 1..keys.len() {
            assert_ne!(keys[i], keys[j], "两态折叠了:{keys:?}");
        }
    }
    // 四套话术互不相同
    let labels: Vec<&str> = [&git, &go, &py, &node]
        .iter()
        .map(|t| t["statusLabel"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        vec!["已装且判得清", "已装但版本读不出", "这台没装", "探测失败"]
    );
    for i in 0..labels.len() {
        for j in i + 1..labels.len() {
            assert_ne!(labels[i], labels[j]);
        }
    }
    // installed 无 hint;其余三态必须说得出为什么
    assert_eq!(git["hint"].as_str().unwrap(), "");
    assert_eq!(git["version"], json!("2.46.0.windows.1"));
    assert!(go["hint"].as_str().unwrap().contains("已装但版本读不出"));
    assert!(py["hint"].as_str().unwrap().contains("PATH"));
    assert!(node["hint"].as_str().unwrap().contains("boom"));
    // unreadable 与 probe-failed 是两件事:一个"跑出来但认不出",一个"根本没跑成"
    assert_ne!(go["hint"], node["hint"]);
    // missing 不带 path;installed 带 path
    assert!(py["path"].is_null(), "没装的不该编路径");
    assert!(git["path"].is_string());
}

/// store 存根 = ProbeFailed 的一档(信息保留在 hint,不另立第五态)。
#[test]
fn store_stub_is_a_probe_failure_not_a_fifth_state() {
    let eng = Engine {
        detect: Some(Arc::new(StubPython {
            exe: "C:\\Users\\x\\AppData\\Local\\Microsoft\\WindowsApps\\python.exe".into(),
        })),
        upstream: None,
        disk: None,
    };
    let v = reply(&eng, "tools.detect", json!({"name": "python"})).unwrap();
    let py = &v["tool"];
    assert_eq!(py["status"], "probe-failed", "存根归探测失败");
    assert!(py["hint"].as_str().unwrap().contains("存根"));
    assert_eq!(py["statusLabel"], "探测失败");
    // 四态键集合仍是四,没有 store-stub 混进来
    let plan = collect::plan();
    let outcomes = plan["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 4);
    assert!(!outcomes.iter().any(|o| o == "store-stub"));
}

// ===========================================================================
// 红线③ —— 官网出网走注入缝;未注入≠没新版;失败≠latest
// ===========================================================================

/// 官网缝未注入:那一格走缺件档,绝不回 relation=latest / "已是最新" / "没有新版"。
#[test]
fn upstream_not_injected_is_missing_not_no_new_version() {
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new().installed(
            "git",
            "/usr/bin/git",
            "git version 2.46.0.windows.1",
        ))),
        upstream: None,
        disk: None,
    };
    let v = reply(&eng, "upstream.query", json!({"tool": "git"})).unwrap();
    assert_eq!(v["ok"], json!(false), "未接线不许回 ok=true 的结果表");
    assert!(v["unwired"].is_string());
    assert!(v["missing"].is_array());
    // 关键:不得出现任何"已最新/没有新版"式结论
    let mut texts = Vec::new();
    walk_strings(&v, &mut texts);
    let joined = texts.join("");
    for fake in ["已是最新", "没有新版", "最新版本", "latest"] {
        assert!(!joined.contains(fake), "未接线演成了『{fake}』:{joined}");
    }
    // 且缺件档必须点到出网通道(红线③:走 bg-artifact::fetch,不自己带 HTTP)
    assert!(
        v["missing"].to_string().contains("bg_artifact::fetch"),
        "官网缺件要指到出网通道:{v}"
    );
}

/// 注入后查询失败:remoteError 透传 + relation=unknown,与"已是最新"分家。
#[test]
fn upstream_failure_is_not_latest() {
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new().installed(
            "git",
            "/usr/bin/git",
            "git version 2.46.0.windows.1",
        ))),
        upstream: Some(Arc::new(
            FakeUpstream::default().failing("git", "TLS 握手失败"),
        )),
        disk: None,
    };
    let v = reply(&eng, "upstream.query", json!({"tool": "git"})).unwrap();
    assert_eq!(v["relation"], "unknown", "官网失败不许演成 latest/ahead");
    assert_eq!(v["remoteError"], "TLS 握手失败", "失败原文要透传");
    assert!(v["releases"].as_array().unwrap().is_empty());
    // 本地那一半仍如实送达(失败分开)
    assert_eq!(v["local"]["status"], "installed");
}

/// 注入成功:本机旧 ⇒ update-available;本机同版 ⇒ latest;本机更新(devel 不可比)⇒ unknown。
#[test]
fn upstream_relation_three_paths() {
    let mk = |ver: &'static str, out: &'static str| Engine {
        detect: Some(Arc::new(FakeDetect::new().installed(
            "git",
            "/usr/bin/git",
            out,
        ))),
        upstream: Some(Arc::new(FakeUpstream::default().with(
            "git",
            view(
                vec![Release {
                    version: ver.into(),
                    published: "".into(),
                    stale: false,
                }],
                Some(1),
            ),
        ))),
        disk: None,
    };
    // 本机 2.46.0 < 官网 2.46.1 ⇒ 有新版可升
    let v = reply(
        &mk("2.46.1.windows.1", "git version 2.46.0.windows.1"),
        "upstream.query",
        json!({"tool": "git"}),
    )
    .unwrap();
    assert_eq!(v["relation"], "update-available");
    // 相等 ⇒ 已是最新
    let v = reply(
        &mk("2.46.0.windows.1", "git version 2.46.0.windows.1"),
        "upstream.query",
        json!({"tool": "git"}),
    )
    .unwrap();
    assert_eq!(v["relation"], "latest");
    // 官网返回空列表 ⇒ unknown(不猜 latest)
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new().installed(
            "git",
            "/usr/bin/git",
            "git version 2.46.0.windows.1",
        ))),
        upstream: Some(Arc::new(
            FakeUpstream::default().with("git", view(vec![], None)),
        )),
        disk: None,
    };
    let v = reply(&eng, "upstream.query", json!({"tool": "git"})).unwrap();
    assert_eq!(v["relation"], "unknown", "官网空读数不许演成 latest");
}

/// 没装的工具查官网:relation=not-installed(不拿空 local 硬比)。
#[test]
fn upstream_for_missing_tool_says_not_installed() {
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new().missing("go"))),
        upstream: Some(Arc::new(FakeUpstream::default().with(
            "go",
            view(
                vec![Release {
                    version: "1.23.0".into(),
                    published: "".into(),
                    stale: false,
                }],
                Some(1),
            ),
        ))),
        disk: None,
    };
    let v = reply(&eng, "upstream.query", json!({"tool": "go"})).unwrap();
    assert_eq!(v["relation"], "not-installed");
    assert_eq!(v["local"]["status"], "missing");
}

// ===========================================================================
// Git 脱敏(五 facet 之一)
// ===========================================================================

#[test]
fn git_config_redacts_every_secret_shape() {
    let cases: &[(&str, &str, &str, &str)] = &[
        // 值内嵌凭据 URL → 值打码
        (
            "url.https://x.test/repo.insteadof",
            "https://user:pass@host/repo",
            "url.https://x.test/repo.insteadof",
            MASKED_VALUE,
        ),
        // GitHub token 值 → 打码
        (
            "http.https://github.com.extraheader",
            "ghp_ABCDEFGHIJKLMNOPQRSTUVWX",
            "http.https://github.com.extraheader",
            MASKED_VALUE,
        ),
        // Authorization 头值 → 打码
        (
            "http.extraheader",
            "Authorization: Bearer xyz",
            "http.extraheader",
            MASKED_VALUE,
        ),
        // 键名 secret 后缀 → 值打码
        ("github.token", "whatever", "github.token", MASKED_VALUE),
        ("a.password", "p@ss", "a.password", MASKED_VALUE),
        // 键名含 proxy → 值打码
        (
            "http.proxy",
            "http://10.0.0.1:8080",
            "http.proxy",
            MASKED_VALUE,
        ),
        // 键名自身内嵌凭据 URL → 键也打码
        (
            "url.https://u:p@h/.insteadof",
            "x",
            MASKED_VALUE,
            MASKED_VALUE,
        ),
        // user.email 豁免:值原样
        (
            "user.email",
            "me@example.com",
            "user.email",
            "me@example.com",
        ),
        // credential.helper 不命中:原样
        (
            "credential.helper",
            "manager",
            "credential.helper",
            "manager",
        ),
        // 普通远程地址(scp 式,无密码段)保留
        (
            "remote.origin.url",
            "git@github.com:user/repo.git",
            "remote.origin.url",
            "git@github.com:user/repo.git",
        ),
    ];
    for (key, value, want_key, want_val) in cases {
        let (k, v) = facts::redact(key, value);
        assert_eq!(
            (k.as_str(), v.as_str()),
            (*want_key, *want_val),
            "脱敏漂了:{key}={value}"
        );
    }
}

#[test]
fn token_and_url_shape_detection_is_precise() {
    // 短于 16 位的 ghp_ 串不算 token(避免误伤)
    assert!(!facts::has_git_token("ghp_short123"));
    assert!(facts::has_git_token("ghp_ABCDEFGHIJKLMNOPQRSTUVWX"));
    assert!(facts::has_git_token(
        "github_pat_ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    ));
    assert!(facts::has_git_token("glpat-ABCDEFGHIJKLMNOPQRSTUV"));
    // 无密码段的 scp 地址不是凭据 URL
    assert!(!facts::has_credential_url("git@github.com:user/repo.git"));
    assert!(facts::has_credential_url("https://u:p@github.com"));
    // authorization 词边界
    assert!(facts::has_authorization_header("Authorization: Bearer t"));
    assert!(!facts::has_authorization_header("xauthorization:y"));
}

/// git 配置四态(configured/unconfigured/not-installed/error)不折叠。
#[test]
fn git_config_four_states_dont_collapse() {
    // configured
    let ok = classify_config(GitConfigProbe::Ok("user.name=T\nuser.email=a@b.c\n".into()));
    assert_eq!(ok.state, ConfigState::Configured);
    assert_eq!(ok.items.len(), 2);
    // unconfigured(退出 0 但零条目)
    let empty = classify_config(GitConfigProbe::Ok("   \n".into()));
    assert_eq!(empty.state, ConfigState::Unconfigured);
    // not-installed
    let nf = classify_config(GitConfigProbe::NotFound);
    assert_eq!(nf.state, ConfigState::NotInstalled);
    assert!(nf.detail.contains("PATH"));
    // error(真超时:detail 说明死因)
    let er = classify_config(GitConfigProbe::Failed {
        output: "boom".into(),
        timed_out: true,
        detail: "读取超时".into(),
    });
    assert_eq!(er.state, ConfigState::Error);
    assert!(er.detail.contains("读取超时"));
    // 非超时 + 空输出 = 未配置(近版 git 缺配置文件以 exit1+空返回),不是 error
    let unconf = classify_config(GitConfigProbe::Failed {
        output: "".into(),
        timed_out: false,
        detail: "exit 1".into(),
    });
    assert_eq!(unconf.state, ConfigState::Unconfigured);
    // 四态键互不相同
    let keys = [
        ConfigState::Configured.key(),
        ConfigState::Unconfigured.key(),
        ConfigState::NotInstalled.key(),
        ConfigState::Error.key(),
    ];
    let uniq: BTreeSet<&str> = keys.iter().copied().collect();
    assert_eq!(uniq.len(), 4, "git 配置四态折叠了:{keys:?}");
}

/// 经 rpc 走的 git.config 回执,条目出界前必已脱敏(原值不在 JSON 里)。
#[test]
fn git_config_reply_items_are_already_masked() {
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new().with_git_config(
            GitConfigProbe::Ok(
                "github.token=ghp_ABCDEFGHIJKLMNOPQRSTUVWX\nuser.email=me@example.com\n".into(),
            ),
        ))),
        upstream: None,
        disk: None,
    };
    let v = reply(&eng, "git.config", json!({})).unwrap();
    assert_eq!(v["state"], "configured");
    assert_eq!(v["redacted"], json!(true));
    let s = v.to_string();
    assert!(
        !s.contains("ghp_ABCDEFGHIJKLMNOPQRSTUVWX"),
        "原 token 泄进了回执:{s}"
    );
    assert!(s.contains(MASKED_VALUE));
    // user.email 豁免保留原值(标识非秘密)
    assert!(s.contains("me@example.com"));
}

// ===========================================================================
// 空间家底:部分结果可见 + 词表 + 归一
// ===========================================================================

#[test]
fn disk_partial_and_exists_are_visible() {
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new().installed(
            "go",
            "/usr/bin/go",
            "go version go1.22.5 windows/amd64",
        ))),
        upstream: None,
        disk: Some(Arc::new(FakeDisk {
            rows: vec![ToolUsageView {
                tool: "go",
                display: "Go",
                dirs: vec![
                    DirView {
                        kind: facts::KIND_CACHE,
                        label: "模块缓存",
                        path: "c:\\users\\x\\go\\pkg\\mod".into(),
                        exists: true,
                        bytes: 999, // 预算截断的下限
                        files: 5,
                        partial: true,
                        error_count: 3,
                        note: Some("扫描超时".into()),
                        verdict: facts::VERDICT_REDOWNLOAD,
                    },
                    DirView {
                        kind: facts::KIND_CACHE,
                        label: "构建缓存",
                        path: "C:\\missing".into(),
                        exists: false,
                        bytes: 0,
                        files: 0,
                        partial: false,
                        error_count: 0,
                        note: None,
                        verdict: facts::VERDICT_RECOMMENDED,
                    },
                ],
            }],
        })),
    };
    let v = reply(&eng, "disk.usage", json!({})).unwrap();
    let dirs = v["usage"][0]["dirs"].as_array().unwrap();
    assert_eq!(dirs[0]["partial"], json!(true), "部分结果必须可见");
    assert_eq!(dirs[0]["errorCount"], json!(3));
    assert_eq!(dirs[0]["note"], "扫描超时");
    assert_eq!(dirs[0]["verdictLabel"], "可删·会重下");
    // 路径归一:盘符大写 + 去尾分隔
    assert_eq!(dirs[0]["path"], "C:\\users\\x\\go\\pkg\\mod");
    // Exists=false 行照实在(灰列语义),不是被丢弃也不是伪造成已统计
    assert_eq!(dirs[1]["exists"], json!(false));
    assert_eq!(dirs[1]["verdictLabel"], "推荐删");
}

/// 空间家底未注入 ⇒ 缺件档(不给空家底冒充"没有可统计")。
#[test]
fn disk_not_injected_is_missing_not_empty() {
    let eng = Engine {
        detect: Some(Arc::new(FakeDetect::new())),
        upstream: None,
        disk: None,
    };
    let v = reply(&eng, "disk.usage", json!({})).unwrap();
    assert_eq!(v["ok"], json!(false));
    assert!(v["unwired"].is_string());
}

#[test]
fn verdict_vocabulary_is_closed() {
    let labels = [
        facts::verdict_label(facts::VERDICT_KEEP),
        facts::verdict_label(facts::VERDICT_RECOMMENDED),
        facts::verdict_label(facts::VERDICT_REDOWNLOAD),
        facts::verdict_label(facts::VERDICT_CAUTION),
        facts::verdict_label("bogus"),
    ];
    assert_eq!(labels, ["保留", "推荐删", "可删·会重下", "慎删", "未判定"]);
}

#[test]
fn path_helpers() {
    assert_eq!(facts::normalize_path("c:\\x\\y\\"), "C:\\x\\y");
    assert_eq!(facts::normalize_path("/a/b/"), "/a/b");
    assert_eq!(facts::parent_of("C:\\Go\\bin\\go.exe"), "C:\\Go\\bin");
    assert_eq!(facts::parent_of("go"), "");
}

// ===========================================================================
// 逐工具版本解析(对旧仓样本串)+ 关系 + 归一
// ===========================================================================

#[test]
fn version_parsers_match_hanxi_samples() {
    assert_eq!(
        facts::parse_git("git version 2.46.0.windows.1").as_deref(),
        Some("2.46.0.windows.1")
    );
    assert_eq!(
        facts::parse_git("git version 2.39.3 (Apple Git-145)").as_deref(),
        Some("2.39.3")
    );
    assert_eq!(facts::parse_git("nope").as_deref(), None);

    assert_eq!(
        facts::parse_node("v20.15.1\r\n").as_deref(),
        Some("20.15.1")
    );
    assert_eq!(facts::parse_node("\n   v18.0.0").as_deref(), Some("18.0.0"));
    assert_eq!(
        facts::parse_node("node: command not found").as_deref(),
        None
    );

    assert_eq!(
        facts::parse_python("Python 3.12.4").as_deref(),
        Some("3.12.4")
    );
    assert_eq!(facts::parse_python("Python 3.12").as_deref(), Some("3.12"));
    assert_eq!(facts::parse_python("not python").as_deref(), None);

    assert_eq!(
        facts::parse_go("go version go1.22.5 windows/amd64").as_deref(),
        Some("1.22.5")
    );
    assert_eq!(
        facts::parse_go("go version devel go1.24-8a0e33a linux/amd64").as_deref(),
        Some("1.24-devel")
    );

    assert_eq!(
        facts::parse_java("openjdk version \"21.0.2\" 2024-01-16").as_deref(),
        Some("21.0.2")
    );
    assert_eq!(
        facts::parse_java("java version \"1.8.0_392\"").as_deref(),
        Some("1.8.0_392")
    );
    assert_eq!(facts::parse_java("garbage").as_deref(), None);

    assert_eq!(facts::parse_npm("10.8.3").as_deref(), Some("10.8.3"));
    assert_eq!(
        facts::parse_npm("9.0.0-beta.1\n").as_deref(),
        Some("9.0.0-beta.1")
    );

    assert_eq!(facts::parse_omp("omp/18.16.0").as_deref(), Some("18.16.0"));
    assert_eq!(facts::parse_omp("v18.16.0").as_deref(), None); // omp 锚定斜杠前缀

    assert_eq!(
        facts::parse_protoc("protoc-gen-go-grpc 1.5.1").as_deref(),
        Some("1.5.1")
    );
    assert_eq!(
        facts::parse_protoc("protoc-gen-go-grpc v1.4").as_deref(),
        Some("1.4")
    );

    // dotnet:SDK 优先,纯运行时回退最高 runtime
    let dn = "Host:
  Version:      9.0.0

.NET SDKs installed:
  9.0.100 [C:\\Program Files\\dotnet\\sdk]
  8.0.401 [C:\\Program Files\\dotnet\\sdk]

.NET runtimes installed:
  Microsoft.NETCore.App 9.0.0 [C:\\Program Files\\dotnet\\shared\\Microsoft.NETCore.App]
  Microsoft.NETCore.App 8.0.13 [C:\\Program Files\\dotnet\\shared\\Microsoft.NETCore.App]
";
    assert_eq!(facts::parse_dotnet(dn).as_deref(), Some("9.0.100"));
    let rt_only = ".NET runtimes installed:
  Microsoft.NETCore.App 8.0.13 [x]
  Microsoft.NETCore.App 6.0.30 [x]
";
    assert_eq!(facts::parse_dotnet(rt_only).as_deref(), Some("8.0.13"));
}

#[test]
fn dotnet_details_collect_all_side_by_side() {
    let dn = ".NET runtimes installed:
  Microsoft.NETCore.App 9.0.0 [x]
  Microsoft.NETCore.App 8.0.13 [x]
  Microsoft.AspNetCore.App 9.0.0 [x]
  Microsoft.WindowsDesktop.App 8.0.13 [x]
.NET SDKs installed:
  9.0.100 [C:\\Program Files\\dotnet\\sdk]
";
    let info = facts::parse_dotnet_info(dn);
    assert_eq!(info.runtimes, vec!["8.0.13", "9.0.0"]); // 升序,末位最高
    assert_eq!(info.aspnet, vec!["9.0.0"]);
    assert_eq!(info.desktops, vec!["8.0.13"]);
    assert_eq!(info.sdks, vec!["9.0.100"]);
}

#[test]
fn relation_for_follows_hanxi() {
    // 未装 ⇒ not-installed(不比较)
    assert_eq!(
        facts::relation_for(false, "1.0", "2.0", compare_versions),
        Relation::NotInstalled
    );
    // 官网 latest 空 ⇒ unknown(不猜)
    assert_eq!(
        facts::relation_for(true, "1.0", "", compare_versions),
        Relation::Unknown
    );
    assert_eq!(
        facts::relation_for(true, "1.0", "2.0", compare_versions),
        Relation::UpdateAvailable
    );
    assert_eq!(
        facts::relation_for(true, "2.0", "2.0", compare_versions),
        Relation::Latest
    );
    assert_eq!(
        facts::relation_for(true, "2.0", "1.0", compare_versions),
        Relation::Ahead
    );
    // 不可比 ⇒ unknown(用总返 None 的 compare)
    assert_eq!(
        facts::relation_for(true, "devel", "2.0", |_, _| Option::<Ordering>::None),
        Relation::Unknown
    );
}

#[test]
fn compare_versions_semantics() {
    assert_eq!(compare_versions("1.10.0", "1.2.0"), Some(Ordering::Greater));
    assert_eq!(compare_versions("1.2", "1.2.0"), Some(Ordering::Equal));
    assert_eq!(
        compare_versions("1.2.0", "1.2.0-nightly"),
        Some(Ordering::Greater)
    );
    assert_eq!(compare_versions("bad", "1.0"), None);
}

#[test]
fn version_line_projection() {
    assert_eq!(facts::version_line("go", "1.22.5"), "1.22");
    assert_eq!(facts::version_line("node", "20.15.1"), "20");
    assert_eq!(facts::version_line("python", "3.12.4"), "3.12");
    assert_eq!(facts::version_line("java", "21.0.2"), "21");
    assert_eq!(facts::version_line("unknown-tool", "1.2.3"), "");
}

// ===========================================================================
// 目录条目自洽 + 形态闸预演 + Module 契约(真路 async)
// ===========================================================================

#[test]
fn entry_is_native_and_engine_does_not_take_it_over() {
    let e = envcheck::entry();
    let d = envcheck::decl();
    assert_eq!(e.kind, KindTag::Native);
    assert_eq!(e.id, "envcheck");
    assert_eq!(e.category, "system");
    assert!(!e.hidden);
    // decl/entry 同源不分叉(两处都从 spec 取,不许出现第二份转录)
    assert_eq!(d.id, e.id);
    assert_eq!(d.name_cn, e.name_cn);
    assert_eq!(d.module_version, "0.7.0"); // module.go:34
    assert_eq!(d.platform, ["windows"].as_slice());
    assert_eq!(d.host_range, "*");
    assert_eq!(d.nav_order, 65);
    assert_eq!(d.nav_route, "/ext/envcheck");
    assert_eq!(d.icon_track, "i:wrench"); // module.go + navigation.ts:320 两证
    assert!(
        d.icon_gap.contains("wrench") && d.icon_gap.contains("i:box"),
        "图标缺口要成文"
    );
    let m = envcheck::EnvCheck;
    assert_eq!(m.kind(), bg_modules::ModuleKind::Native);
    assert!(
        m.spec().is_none(),
        "spec() 在场 = 向引擎谎报托管;本家三件都不成立"
    );
}

/// 托管对应物的"不适用"必须写成话(sysinfo 同纪律:漏写 = 屏上少一块却无处可查)。
#[test]
fn every_inapplicability_is_spoken_not_blank() {
    let d = envcheck::decl();
    for (slot, text) in [
        ("upstream", &d.upstream),
        ("proof", &d.proof),
        ("process", &d.process),
        ("residue", &d.residue),
        ("cache", &d.cache),
        ("progress", &d.progress),
        ("cancel", &d.cancel),
        ("gate", &d.gate),
        ("license", &d.license),
        ("delivery", &d.delivery),
    ] {
        assert!(
            text.chars().count() >= 8,
            "{slot} 位说明短到不像判据:{text:?}"
        );
    }
    for slot in [&d.proof, &d.process, &d.progress, &d.cancel] {
        assert!(
            slot.contains("不适用"),
            "托管对应物要写成『不适用+理由』:{slot}"
        );
    }
    assert!(d.residue.contains("无") || d.residue.contains("零"));
}

/// description 必须是旧句首段裁剪件,且**不含任何装升卸子句**;形态闸(含空格 / ≥8 字 / ≠name)过。
#[test]
fn description_is_cropped_and_verb_free() {
    let e = envcheck::entry();
    assert_ne!(e.description, e.name_cn);
    assert!(e.description.chars().count() >= 8);
    // 装升卸子句整段被裁掉
    for verb in [
        "安装",
        "升级",
        "卸载",
        "一键",
        "install",
        "update",
        "uninstall",
    ] {
        assert!(
            !e.description.contains(verb),
            "description 混进写动词 {verb}:{}",
            e.description
        );
    }
    // 不含第二个分隔符之后的装升卸内容
    let full = DECL.description_full;
    assert!(full.starts_with(e.description));
}

#[tokio::test]
async fn rpc_through_module_trait_is_honest_today() {
    // 未接线:探测回缺件档、写动词被拒、无装升卸入口 —— 全走真 Module::rpc 路。
    let m = envcheck::EnvCheck;
    let v = m.rpc("tools.detect", json!({})).await.unwrap();
    assert_eq!(v["ok"], json!(false));
    assert!(v["missing"].is_array());
    let err = m.rpc("install", json!({})).await.unwrap_err().to_string();
    assert!(err.contains("unknown envcheck dialect method"), "{err}");
    // env.plan 始终给得出施工单(与注入无关)
    let p = m.rpc("env.plan", json!({})).await.unwrap();
    assert_eq!(p["detectors"].as_array().unwrap().len(), DETECTORS.len());
}

#[test]
fn detector_table_has_ten_tools_with_evidence_columns() {
    assert_eq!(DETECTORS.len(), 10);
    for name in [
        "git",
        "go",
        "node",
        "python",
        "java",
        "dotnet",
        "npm",
        "pnpm",
        "omp",
        "protoc-gen-go-grpc",
    ] {
        assert!(detector(name).is_some(), "缺探测器 {name}");
    }
    for d in DETECTORS {
        assert!(!d.display.is_empty(), "{} 无展示名", d.name);
        assert!(!d.version_args.is_empty(), "{} 无版本命令", d.name);
    }
    // python 是唯一的 stub 家(旧仓只有 python 实现 StubAware)
    assert!(detector("python").unwrap().stub_aware);
    assert!(!detector("git").unwrap().stub_aware);
}

// ===========================================================================
// 执行档(D57b ⑩ 装/升)—— npm 白名单流程判据
// ===========================================================================

/// 记账替身:每次 `run` 都把 argv 记进 calls,供"零子进程"反例抓取。
struct FakeNpm {
    available: bool,
    fail: Option<String>,
    tail: String,
    calls: std::sync::Mutex<Vec<Vec<String>>>,
}

impl FakeNpm {
    fn ready() -> Arc<Self> {
        Arc::new(Self {
            available: true,
            fail: None,
            tail: "added 2 packages in 3s".into(),
            calls: std::sync::Mutex::new(Vec::new()),
        })
    }
    fn absent() -> Arc<Self> {
        Arc::new(Self {
            available: false,
            fail: None,
            tail: String::new(),
            calls: std::sync::Mutex::new(Vec::new()),
        })
    }
    fn failing(reason: &str) -> Arc<Self> {
        Arc::new(Self {
            available: true,
            fail: Some(reason.into()),
            tail: String::new(),
            calls: std::sync::Mutex::new(Vec::new()),
        })
    }
    fn call_count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl NpmExec for FakeNpm {
    fn npm_available(&self) -> bool {
        self.available
    }
    fn run(&self, args: &[&str]) -> Result<String, String> {
        self.calls
            .lock()
            .unwrap()
            .push(args.iter().map(|s| s.to_string()).collect());
        match &self.fail {
            Some(reason) => Err(reason.clone()),
            None => Ok(self.tail.clone()),
        }
    }
}

/// 授权档夹具:临时目录里写 capabilities.json;测尾删净(照 portkill_spec 纪律)。
fn envcheck_grant_dir(tag: &str, grants: Option<&str>) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("baigong-envcheck-exec-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(content) = grants {
        std::fs::write(dir.join("capabilities.json"), content).unwrap();
    }
    dir
}

/// 扫一份执行回执的**所有字符串**,返回命中的卸族词(空 = 干净)。
fn uninstall_family_hits(v: &Value) -> Vec<String> {
    let mut texts = Vec::new();
    walk_strings(v, &mut texts);
    let banned = [
        "uninstall",
        "remove",
        "卸载",
        "卸",
        "omp_uninstall",
        "uninstall_npm",
    ];
    texts
        .iter()
        .flat_map(|t| {
            let lower = t.to_lowercase();
            banned
                .into_iter()
                .filter(move |b| lower.contains(*b))
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .collect()
}

// ── 白名单目录本身对源 ──────────────────────────────────────────────────────

/// 目录两条逐字对 hanxi `npmtool/catalog.go:25-28`;增删改任一字段当场红。
#[test]
fn npm_catalog_pins_hanxi_specs() {
    assert_eq!(facts::NPM_CATALOG.len(), 2);
    let by_id = |id: &str| facts::npm_spec(id).copied();
    assert_eq!(
        by_id("claude"),
        Some(facts::NpmTool {
            id: "claude",
            display: "Claude Code",
            package: "@anthropic-ai/claude-code",
        }),
        "claude 目录项对源漂移"
    );
    assert_eq!(
        by_id("codex"),
        Some(facts::NpmTool {
            id: "codex",
            display: "Codex CLI",
            package: "@openai/codex",
        }),
        "codex 目录项对源漂移"
    );
    // trim 归调用侧(hanxi `manager.go:81` TrimSpace 后才查表;exec.rs 同位执行):
    assert!(
        facts::npm_spec("  claude  ").is_none(),
        "查表必须精确匹配,trim 不混进词源"
    );
    assert!(facts::npm_spec("claude-code").is_none());
}

/// 目录自洽(hanxi `catalog.go:61-79` init 校验的百工版):ID 唯一、包名合法、
/// 裸名/展示名不得当 ID 之外的第二词源。
#[test]
fn npm_catalog_is_self_consistent() {
    for t in facts::NPM_CATALOG {
        assert!(
            !t.id.is_empty() && !t.display.is_empty(),
            "目录项空字段: {t:?}"
        );
        assert!(
            facts::is_valid_npm_package(t.package),
            "非法 npm 包名(旧仓 packageNamePattern 会 panic): {}",
            t.package
        );
        assert_ne!(t.id, t.package, "ID 应短名、包名全名,不得同字");
    }
    let seen: std::collections::BTreeSet<&str> = facts::NPM_CATALOG.iter().map(|t| t.id).collect();
    assert_eq!(seen.len(), facts::NPM_CATALOG.len(), "目录 ID 重复");
    // 包名判据反例(逐字对 hanxi `catalog.go:35` 字符集:首字符 [A-Za-z0-9-~]):
    assert!(!facts::is_valid_npm_package(""));
    assert!(!facts::is_valid_npm_package("pkg name"));
    assert!(!facts::is_valid_npm_package("$pkg"));
    assert!(!facts::is_valid_npm_package("@scope")); // scoped 必须带 /name
    assert!(!facts::is_valid_npm_package("@a/b/c")); // 多段路径拒
    assert!(!facts::is_valid_npm_package(".hidden")); // 首点拒
}

/// omp 不在 npm 白名单(hanxi `catalog.go:21-24` 裁决:官方脚本形态,塞进受管区会让
/// 按钮对主流装法无效)。
#[test]
fn omp_is_not_in_the_npm_catalog() {
    assert!(facts::npm_spec("omp").is_none());
    assert!(facts::npm_spec("pi-coding-agent").is_none());
    assert!(facts::NPM_CATALOG
        .iter()
        .all(|t| !t.package.contains("oh-my-pi")));
}

/// 装/升同一 argv(hanxi `manager.go:42-52`:两个 kind 都以
/// `install -g <pkg>@latest` 起跑,@latest 覆盖式天然幂等);
/// 且**没有任何 argv 含卸族词** —— 第三条模板(`manager.go:56-59`)在百工不存在。
#[test]
fn install_and_upgrade_share_the_single_argv_shape() {
    let claude = facts::npm_spec("claude").unwrap();
    let argv = facts::npm_install_argv(claude);
    assert_eq!(
        argv,
        vec![
            "install".to_string(),
            "-g".to_string(),
            "@anthropic-ai/claude-code@latest".to_string(),
        ],
        "argv 对 hanxi manager.go:44 逐字不符"
    );
    let codex = facts::npm_install_argv(facts::npm_spec("codex").unwrap());
    assert_eq!(codex[0], "install");
    assert_eq!(codex[1], "-g");
    assert_eq!(codex[2], "@openai/codex@latest");
    for t in facts::NPM_CATALOG {
        for arg in facts::npm_install_argv(t) {
            for ban in ["uninstall", "remove", "卸载", "卸"] {
                assert!(!arg.to_lowercase().contains(ban), "argv 混进卸族词: {arg}");
            }
        }
    }
}

/// 执行动词表恰好两颗(装/升);卸族一个字符都不许进表;
/// 与只读表、托管表互不占用(同名分家,dispatch 层不可能撞车)。
#[test]
fn exec_verbs_are_exactly_two_and_uninstall_free() {
    assert_eq!(EXEC_VERBS, ["npm.install", "npm.upgrade"].as_slice());
    for v in EXEC_VERBS {
        for ban in ["uninstall", "卸", "remove"] {
            assert!(
                !v.to_lowercase().contains(ban),
                "EXEC_VERBS 混进卸族词: {v}"
            );
        }
        assert!(
            !QUERY_VERBS.contains(v) && !HOSTED_ONLY_VERBS.contains(v),
            "动词跨表撞名: {v}"
        );
    }
    // 裸动词仍不在任何表(hanxi 的 `npm install` 语义只活在点分名里)
    for bare in ["install", "upgrade", "uninstall", "npm"] {
        assert!(!EXEC_VERBS.contains(&bare) && !QUERY_VERBS.contains(&bare));
    }
}

// ── 流程:白名单当场拒 ⇒ 零子进程 ───────────────────────────────────────────

/// 名单外的 id(工具名/包名/注入串各种形态)一律 `stage:"refused"` + `spawned:false`,
/// 替身接缝**一次都没被调用**(hanxi manager.go:81-84 白名单先行,零执行面)。
#[test]
fn non_catalog_id_refuses_with_zero_subprocess() {
    let dir = envcheck_grant_dir(
        "whitelist",
        Some(r#"{"version":1,"grants":{"envcheck":true}}"#),
    );
    let fake = FakeNpm::ready();
    let eng = exec::Engine {
        npm: Some(fake.clone()),
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
    };
    for id in [
        "@anthropic-ai/claude-code", // 拿包名当 id:拒(id 必须是目录键)
        "@openai/codex",
        "opencode",
        "node",
        "npm",
        "claude-code",
        "CLAUDE", // 精确匹配,大小写不豁免
        "claude; calc",
        "$(&ls)",
        "very-long-id-very-long-id-very-long-id-very-long-id-very-long-id-60+",
    ] {
        let v = exec::reply(&eng, "npm.install", &json!({"id": id}))
            .unwrap_or_else(|e| panic!("refuse 不该成 Err: {id}: {e}"));
        assert_eq!(v["stage"], "refused", "名单外竟被放行: {id} => {v}");
        assert_eq!(v["ok"], json!(false));
        assert_eq!(v["spawned"], json!(false), "{id}: spawned 必须 false");
        assert!(v["says"].as_str().unwrap().starts_with("未知 npm 工具: "));
        // 拒语回显名单键,不投毒回显超长输入
        assert!(v["catalog"].as_array().unwrap().contains(&json!("claude")));
    }
    assert_eq!(fake.call_count(), 0, "白名单外任何一跳都该零子进程");
    // 空串 trim 后同样查无 ⇒ refused(不是形状错)
    let v = exec::reply(&eng, "npm.upgrade", &json!({"id": "   "})).unwrap();
    assert_eq!(v["stage"], "refused");
    // trim 语义:名单内带空格必须认(hanxi manager.go:81 TrimSpace 同位)
    let v = exec::reply(&eng, "npm.install", &json!({"id": "  claude "})).unwrap();
    assert_eq!(v["stage"], "done", "trim 后的名单内 id 被误杀: {v}");
    assert_eq!(fake.call_count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 参数形状闸(hanxi `service.go:614-619` "绝不接受前端传入包名/版本/路径"的机械面):
/// `id` 之外的任何键、非字符串 id、缺参,全部拒手且零子进程。
#[test]
fn exec_argument_shape_gate_blocks_version_path_and_registry() {
    let dir = envcheck_grant_dir("shape", Some(r#"{"version":1,"grants":{"envcheck":true}}"#));
    let fake = FakeNpm::ready();
    let eng = exec::Engine {
        npm: Some(fake.clone()),
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
    };
    for args in [
        json!({"id": "claude", "version": "2.1.260"}),
        json!({"id": "claude", "pkg": "@anthropic-ai/claude-code"}),
        json!({"id": "claude", "package": "evil"}),
        json!({"id": "claude", "registry": "http://evil.example"}),
        json!({"id": "claude", "prefix": "D:\\tmp"}),
        json!({"id": "claude", "args": ["--force"]}),
        json!({"id": 42}),
        json!({"name": "claude"}),
        json!({"id": ["claude"]}),
        json!(null),
        json!([]),
    ] {
        let err = exec::reply(&eng, "npm.install", &args)
            .expect_err(&format!("形状闸漏网: {args}")[..])
            .to_string();
        assert!(err.contains("参数"), "{args}: {err}");
        // 白名单内的 id 也救不了坏形状
        assert_eq!(fake.call_count(), 0, "形状闸必须先于任何 IO: {args}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 能力闸四态(portkill/wsl 双闸同形制):无根/无档/键 false/坏 JSON 都拒且**零子进程**;
/// 仅显式 true 放行。Mutate 档**不需要** destructive.json 总闸(那是 Kill 档的)。
#[test]
fn mutate_gate_blocks_before_any_spawn() {
    let cases: [(&str, Option<&str>, &str, Option<&str>); 4] = [
        ("noroot", None, "unwired", None),
        (
            "nofile",
            Some(r#"{"version":1,"grants":{"portkill":true}}"#), // 没 envcheck 键 = 默认关
            "gate",
            Some("未授权"),
        ),
        (
            "off",
            Some(r#"{"version":1,"grants":{"envcheck":false}}"#),
            "gate",
            Some("未授权"),
        ),
        (
            "broken",
            Some(r#"{"version":1,"grants":{"envcheck":true,,,"#),
            "gate",
            Some("不可采信"),
        ),
    ];
    for (tag, grants, want_stage, want_reason) in cases {
        let dir = envcheck_grant_dir(tag, grants);
        let fake = FakeNpm::ready();
        let eng = exec::Engine {
            npm: Some(fake.clone()),
            state_root: (tag != "noroot").then_some(dir.clone()),
            busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
        };
        for verb in ["npm.install", "npm.upgrade"] {
            let v = exec::reply(&eng, verb, &json!({"id": "claude"})).unwrap();
            assert_eq!(v["stage"], want_stage, "{tag}/{verb}: {v}");
            assert_eq!(v["ok"], json!(false));
            assert_eq!(v["spawned"], json!(false), "{tag}: 闸下不许有子进程");
            assert_eq!(v["cancellable"], json!(false));
            if let Some(reason) = want_reason {
                // Decision Display 原文上屏(拒因不许折叠成"失败")
                assert!(
                    v["says"].as_str().unwrap().contains(reason),
                    "{tag}/{verb} 拒因缺档: {v}"
                );
                assert!(v["decision"].is_string(), "{tag}: decision 位要在场");
            }
            assert_eq!(fake.call_count(), 0);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// 执行缝未注入:结构化 unwired + 缺件清单点名到采集件,**零完成式话术**
/// (FORBIDDEN_CLAIMS 整表扫;缺件时谎报"已装/已升"是任务书点名的死法)。
#[test]
fn unwired_seam_never_claims_completion() {
    let dir = envcheck_grant_dir(
        "noseam",
        Some(r#"{"version":1,"grants":{"envcheck":true}}"#),
    );
    let eng = exec::Engine {
        npm: None,
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
    };
    for verb in ["npm.install", "npm.upgrade"] {
        let v = exec::reply(&eng, verb, &json!({"id": "claude"})).unwrap();
        assert_eq!(v["stage"], "unwired", "{verb}: {v}");
        assert_eq!(v["ok"], json!(false));
        assert_eq!(v["spawned"], json!(false));
        let mut texts = Vec::new();
        walk_strings(&v, &mut texts);
        for text in &texts {
            for claim in facts::FORBIDDEN_CLAIMS {
                assert!(
                    !text.contains(claim),
                    "{verb} 缺件档谎报「{claim}」: {text}"
                );
            }
        }
        // 缺件必须点名到具体采集件(同只读链口径,屏上能说清差哪一步)
        assert!(v["missing"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m.as_str().unwrap_or_default().contains("bg_process")));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// npm 不在场 ⇒ `precheck` 拒档(hanxi `manager.go:85-87` 话术族,LookPath 不是 spawn)。
#[test]
fn npm_absent_precheck_says_so_and_never_spawns() {
    let dir = envcheck_grant_dir(
        "precheck",
        Some(r#"{"version":1,"grants":{"envcheck":true}}"#),
    );
    let fake = FakeNpm::absent();
    let eng = exec::Engine {
        npm: Some(fake.clone()),
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
    };
    let v = exec::reply(&eng, "npm.install", &json!({"id": "claude"})).unwrap();
    assert_eq!(v["stage"], "precheck");
    assert!(v["says"]
        .as_str()
        .unwrap()
        .contains("未检测到可用的 npm，请先安装 Node.js 后再执行安装"));
    assert_eq!(fake.call_count(), 0, "在场性预检失败不许 run");
    assert_eq!(v["spawned"], json!(false));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 单槽:在途时第二次请求同步拒(hanxi `beginOperation:100-104`,不排队不并跑);
/// 跑完(成败都算)槽位释放,可再发。
#[test]
fn single_slot_serializes_the_npm_global_tree() {
    let dir = envcheck_grant_dir("slot", Some(r#"{"version":1,"grants":{"envcheck":true}}"#));
    let busy_book = std::sync::Arc::new(std::sync::Mutex::new(Some(exec::Busy {
        op: 1,
        display: "Codex CLI",
        kind: exec::Kind::Upgrade,
    })));
    let fake = FakeNpm::ready();
    let eng = exec::Engine {
        npm: Some(fake.clone()),
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::clone(&busy_book),
    };
    let v = exec::reply(&eng, "npm.install", &json!({"id": "claude"})).unwrap();
    assert_eq!(v["stage"], "busy");
    assert!(v["says"]
        .as_str()
        .unwrap()
        .contains("Codex CLI 正在执行升级，npm 全局树同一时刻仅支持一个操作"));
    assert_eq!(fake.call_count(), 0, "占槽中不许起第二跳");
    // 清槽后可再发;成功后槽必须自动释放(再来一次仍通)
    *busy_book.lock().unwrap() = None;
    let v = exec::reply(&eng, "npm.install", &json!({"id": "claude"})).unwrap();
    assert_eq!(v["stage"], "done", "{v}");
    assert!(busy_book.lock().unwrap().is_none(), "跑完没释放槽 = 死锁屏");
    let v = exec::reply(&eng, "npm.upgrade", &json!({"id": "claude"})).unwrap();
    assert_eq!(v["stage"], "done");
    assert_eq!(fake.call_count(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 终态两档话术逐字对 hanxi(`manager.go:136,144`):
/// done = `{display} {动作}完成`、failed = `{display} {动作}失败：{原因原文}`;
/// 任何终态都不含卸族词;argv 回显 = 目录常量拼出的那一条。
#[test]
fn terminal_receipts_carry_hanxi_wording_and_no_uninstall() {
    let dir = envcheck_grant_dir(
        "terminal",
        Some(r#"{"version":1,"grants":{"envcheck":true}}"#),
    );
    let ok_fake = FakeNpm::ready();
    let eng = exec::Engine {
        npm: Some(ok_fake.clone()),
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
    };
    let v = exec::reply(&eng, "npm.upgrade", &json!({"id": "codex"})).unwrap();
    assert_eq!(v["ok"], json!(true));
    assert_eq!(v["stage"], "done");
    assert_eq!(v["says"], "Codex CLI 升级完成");
    assert_eq!(
        v["argv"].as_array().unwrap(),
        &vec![json!("install"), json!("-g"), json!("@openai/codex@latest")]
    );
    assert_eq!(v["spawned"], json!(true));
    assert_eq!(v["cancellable"], json!(false), "不可取消段必须成文");
    assert!(v["operationId"].as_str().unwrap().chars().next().is_some());
    assert!(uninstall_family_hits(&v).is_empty(), "终态混进卸族: {v}");
    assert_eq!(
        ok_fake.calls.lock().unwrap()[0],
        ["install", "-g", "@openai/codex@latest"]
            .map(String::from)
            .to_vec()
    );
    let fail_reason =
        "npm install -g @anthropic-ai/claude-code@latest 超时（最长 10m0s，共 42 行输出）";
    let bad_fake = FakeNpm::failing(fail_reason);
    let fail_book = std::sync::Arc::new(std::sync::Mutex::new(None));
    let eng = exec::Engine {
        npm: Some(bad_fake.clone()),
        state_root: Some(dir.clone()),
        busy: std::sync::Arc::clone(&fail_book),
    };
    let v = exec::reply(&eng, "npm.install", &json!({"id": "claude"})).unwrap();
    assert_eq!(v["ok"], json!(false));
    assert_eq!(v["stage"], "failed");
    assert_eq!(
        v["says"],
        format!("Claude Code 安装失败：{fail_reason}"),
        "失败原因必须原文上屏"
    );
    assert!(uninstall_family_hits(&v).is_empty(), "失败档混进卸族: {v}");
    // 失败同样释放槽(hanxi finishOperation:116-121 不分成败):再来一颗仍进终态。
    assert!(fail_book.lock().unwrap().is_none(), "失败后占槽 = 死锁屏");
    let v = exec::reply(&eng, "npm.install", &json!({"id": "claude"})).unwrap();
    assert_eq!(v["stage"], "failed", "失败释放槽后必须可再发: {v}");
    assert_eq!(bad_fake.call_count(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// 卸族词在任何一档**结构化**回执里都不许出现(动词表、拒语、成功、失败全扫)。
#[test]
fn exec_replies_never_bare_the_uninstall_family() {
    let on = envcheck_grant_dir("noban", Some(r#"{"version":1,"grants":{"envcheck":true}}"#));
    let fake = FakeNpm::ready();
    let eng = exec::Engine {
        npm: Some(fake.clone()),
        state_root: Some(on.clone()),
        busy: std::sync::Arc::new(std::sync::Mutex::new(None)),
    };
    let samples = [
        exec::reply(&eng, "npm.install", &json!({"id": "claude"})).unwrap(),
        exec::reply(&eng, "npm.upgrade", &json!({"id": "opencode"})).unwrap(),
        exec::reply(&eng, "npm.install", &json!({"id": "codex"})).unwrap(),
        collect::reply(&Engine::detached(), "tools.detect", &json!({})).unwrap(),
    ];
    for v in &samples {
        assert!(uninstall_family_hits(v).is_empty(), "回执裸出卸族词: {v}");
    }
    // 表内每一颗动词与目录每一行字段也不含卸族
    for t in facts::NPM_CATALOG {
        assert!(uninstall_family_hits(&json!([t.id, t.display, t.package])).is_empty());
    }
    std::fs::remove_dir_all(&on).unwrap();
}

// ── DiskProbe 目录表(单源对源,hanxi `diskusage/diskusage.go`) ────────────────

/// Fallback → 可读形态(判据比对用;字段级等值比对,防"改个后缀悄悄过")。
fn fallback_says(f: &facts::Fallback) -> String {
    use facts::{Fallback, TwoUpCond};
    match f {
        Fallback::ExeDir => "ExeDir".to_string(),
        Fallback::ExeDirJoin(s) => format!("ExeDirJoin({})", s.join("/")),
        Fallback::LocalAppDataJoin(s) => format!("LocalAppData({})", s.join("/")),
        Fallback::HomeJoin(s) => format!("Home({})", s.join("/")),
        Fallback::GopathJoin(s) => format!("Gopath({})", s.join("/")),
        Fallback::TwoUpIf(TwoUpCond::ExeNamed(names)) => {
            format!("TwoUpIf(exe∈{{{}}})", names.join("|"))
        }
        Fallback::TwoUpIf(TwoUpCond::RootHas(markers)) => {
            format!("TwoUpIf(rootHas{{{}}})", markers.join("|"))
        }
    }
}

/// 十五条目录规则逐条对源(hanxi diskusage.go:229-263 各家 + :139-211)。
/// **改坏任何一条 label/env 键/命令 argv/verdict/fallback 都当场红**;
/// 猜测的"常见路径"进不了表(测试里的期望串 = 一手文件里的原文)。
#[test]
fn disk_rules_reproduce_hanxi_directory_table_exactly() {
    // (tool, label, kind, verdict, env_keys, cmd, fallback)——逐行抄自 hanxi
    // 一条目录规则的对源期望形(tool,label,kind,verdict,env,cmd,fallback 描述)。
    type DiskRow = (
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        Vec<&'static str>,
        Vec<&'static str>,
        String,
    );
    let expected: Vec<DiskRow> = vec![
        // dotnet: resolveDotnet(:229-243)
        (
            "dotnet",
            ".NET 安装目录",
            "install",
            "keep",
            vec![],
            vec![],
            "ExeDir".into(),
        ),
        (
            "dotnet",
            "NuGet 全局包",
            "cache",
            "redownload",
            vec!["NUGET_PACKAGES"],
            vec!["nuget", "locals", "global-packages", "--list"],
            "Home(.nuget/packages)".into(),
        ),
        // git: resolveGit(:245-253) + isGitRoot(:255-263)
        (
            "git",
            "Git 安装目录",
            "install",
            "keep",
            vec![],
            vec![],
            "TwoUpIf(rootHas{LICENSE.txt|LICENSE.md|git-bash.exe|mingw64})".into(),
        ),
        // go: resolveGo(:139-169)
        (
            "go",
            "Go SDK (GOROOT)",
            "install",
            "keep",
            vec!["GOROOT"],
            vec!["env", "GOROOT"],
            "ExeDir".into(),
        ),
        (
            "go",
            "模块缓存 (GOMODCACHE)",
            "cache",
            "redownload",
            vec!["GOMODCACHE"],
            vec!["env", "GOMODCACHE"],
            "Gopath(pkg/mod)".into(),
        ),
        (
            "go",
            "构建缓存 (GOCACHE)",
            "cache",
            "recommended",
            vec!["GOCACHE"],
            vec!["env", "GOCACHE"],
            "LocalAppData(go-build)".into(),
        ),
        // java: resolveJava(:214-227)
        (
            "java",
            "JDK/JRE 安装目录",
            "install",
            "keep",
            vec![],
            vec![],
            "TwoUpIf(exe∈{java.exe|java})".into(),
        ),
        (
            "java",
            "Maven 仓库",
            "cache",
            "redownload",
            vec![],
            vec![],
            "Home(.m2/repository)".into(),
        ),
        (
            "java",
            "Gradle 缓存",
            "cache",
            "redownload",
            vec![],
            vec![],
            "Home(.gradle/caches)".into(),
        ),
        // node: resolveNode(:172-175)
        (
            "node",
            "Node.js 安装目录",
            "install",
            "keep",
            vec![],
            vec![],
            "ExeDir".into(),
        ),
        // npm: resolveNpm(:177-193)
        (
            "npm",
            "npm 缓存",
            "cache",
            "redownload",
            vec!["npm_config_cache"],
            vec!["config", "get", "cache"],
            "LocalAppData(npm-cache)".into(),
        ),
        (
            "npm",
            "全局包目录",
            "cache",
            "caution",
            vec![],
            vec!["root", "-g"],
            "ExeDirJoin(node_modules)".into(),
        ),
        // pnpm: resolvePnpm(:195-202)
        (
            "pnpm",
            "pnpm 内容库",
            "cache",
            "caution",
            vec![],
            vec!["store", "path"],
            "LocalAppData(pnpm/store)".into(),
        ),
        // python: resolvePython(:204-211)
        (
            "python",
            "Python 安装目录",
            "install",
            "keep",
            vec![],
            vec![],
            "ExeDir".into(),
        ),
        (
            "python",
            "pip 缓存",
            "cache",
            "redownload",
            vec![],
            vec!["-m", "pip", "cache", "dir"],
            "LocalAppData(pip/Cache)".into(),
        ),
    ];
    assert_eq!(
        facts::DISK_RULES.len(),
        expected.len(),
        "目录表条数与 hanxi resolvers 不符(旧仓八家十五条)"
    );
    for (row, want) in expected.iter().enumerate() {
        let got = &facts::DISK_RULES[row];
        let as_tuple = (
            got.tool,
            got.label,
            got.kind,
            got.verdict,
            got.env_keys.to_vec(),
            got.cmd.to_vec(),
            fallback_says(&got.fallback),
        );
        assert_eq!(&as_tuple, want, "第 {row} 行目录规则对源漂移");
        // NuGet 是唯一"按冒号切尾"的读法(hanxi :232 strings.Cut)
        let want_colon = want.0 == "dotnet" && want.1 == "NuGet 全局包";
        assert_eq!(
            matches!(got.read, facts::CmdRead::CutAfterColon),
            want_colon,
            "读法档位漂移: {}",
            want.1
        );
    }
}

/// 表的家集 = hanxi resolvers 八家(:76-85);omp/protoc 在旧仓 map 里没有 ⇒ 零规则;
/// 每条规则的工具必须在探测器表(表外之工具无人可探测,行会成孤儿)。预算常量对源不许漂。
#[test]
fn disk_rules_tools_subset_and_budget_constants() {
    let mut tools: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for r in facts::DISK_RULES {
        tools.insert(r.tool);
        assert!(detector(r.tool).is_some(), "孤儿规则: {}", r.tool);
        assert!(
            [facts::KIND_INSTALL, facts::KIND_CACHE].contains(&r.kind),
            "类别词表外的 kind: {}",
            r.kind
        );
        assert!(
            [
                facts::VERDICT_KEEP,
                facts::VERDICT_RECOMMENDED,
                facts::VERDICT_REDOWNLOAD,
                facts::VERDICT_CAUTION,
            ]
            .contains(&r.verdict),
            "删留词表外的 verdict: {}",
            r.verdict
        );
    }
    assert_eq!(
        tools.into_iter().collect::<Vec<_>>(),
        facts::DISK_RULE_TOOLS.to_vec(),
        "resolvers 家集对源漂移(hanxi diskusage.go:76-85)"
    );
    assert!(facts::npm_spec("omp").is_none() && detector("omp").is_some());
    assert!(facts::disk_rules_for("omp").is_empty());
    assert!(facts::disk_rules_for("protoc-gen-go-grpc").is_empty());
    // 每家有本体的行在前(hanxi ToolUsage 注:Dirs 首项恒为本体)
    for tool in facts::DISK_RULE_TOOLS {
        let rows = facts::disk_rules_for(tool);
        let installs = rows
            .iter()
            .filter(|r| r.kind == facts::KIND_INSTALL)
            .count();
        assert!(installs <= 1, "{tool} 本体行多于一条");
        if installs == 1 {
            assert_eq!(rows[0].kind, facts::KIND_INSTALL, "{tool} 本体不在首位");
        }
    }
    // 预算口径(diskusage.go:47 / diskusage_service.go:16 / defaultRun:331-333)
    assert_eq!(facts::DISK_DIR_BUDGET_MS, 8_000);
    assert_eq!(facts::DISK_SCAN_BUDGET_MS, 30_000);
    assert_eq!(facts::DISK_CMD_SUB_BUDGET_MS, 5_000);
}

// ── 施工单与敏感面的执行段投影 ───────────────────────────────────────────────

/// env.plan 的 exec 段在场且同源(动词=表、目录=facts、stages=词表单源);
/// sensitivity 声明改本机面。两段的中文都不许踩 FORBIDDEN_CLAIMS(层3 判据已扫,
/// 这里钉的是**内容在场**:装配根据此派活,漏一段 = 接线时无据)。
#[test]
fn plan_and_sensitivity_expose_exec_surface() {
    let p = collect::plan();
    let e = &p["exec"];
    assert_eq!(
        e["verbs"].as_array().unwrap(),
        &EXEC_VERBS.iter().map(|v| json!(*v)).collect::<Vec<_>>()
    );
    let cat = e["catalog"].as_array().unwrap();
    assert_eq!(cat.len(), facts::NPM_CATALOG.len());
    assert_eq!(cat[0]["id"], json!("claude"));
    assert_eq!(cat[1]["package"], json!("@openai/codex"));
    assert_eq!(
        e["argv"].as_array().unwrap(),
        &vec![
            json!("install"),
            json!("-g"),
            json!("<catalog-package>@latest")
        ]
    );
    assert_eq!(
        e["stages"].as_array().unwrap(),
        &exec::STAGES.iter().map(|s| json!(*s)).collect::<Vec<_>>()
    );
    assert_eq!(e["irreversible"], json!(exec::CANCELLATION_NOTE));
    assert!(e["gate"].as_str().unwrap().contains("envcheck"));
    // 目录表投影在场(装配根 DiskProbe 适配器的单源)
    assert_eq!(
        p["diskRules"].as_array().unwrap().len(),
        facts::DISK_RULES.len()
    );
    let s = collect::sensitivity();
    assert!(s["exec"].as_str().unwrap().contains("npm.install"));
    assert!(s["note"].as_str().unwrap().contains("EXEC_VERBS"));
    // 两段整串扫完成式(它们走的是只读回执通道,层3 同一纪律的在场版)
    for v in [&p, &s] {
        let mut texts = Vec::new();
        walk_strings(v, &mut texts);
        for text in &texts {
            for claim in facts::FORBIDDEN_CLAIMS {
                assert!(
                    !text.contains(claim),
                    "施工单/敏感面谎报「{claim}」: {text}"
                );
            }
        }
    }
}

/// 真 Module::rpc 路:未接线时 npm 动词回**结构化缺件档**(不是 Err,不是完成式);
/// `npm.uninstall` 一类表外名在分派层就吃 unknown-method;只读六动词分派不受影响。
#[tokio::test]
async fn rpc_routes_exec_verbs_honestly() {
    let m = envcheck::EnvCheck;
    let v = m
        .rpc("npm.install", json!({"id": "claude"}))
        .await
        .expect("exec 动词必须给出结构化回执而非报错(缺件档也是回执)");
    assert_eq!(v["stage"], "unwired", "静态缝未接,屏上必须说没接: {v}");
    assert_eq!(v["ok"], json!(false));
    assert_eq!(v["spawned"], json!(false));
    let mut texts = Vec::new();
    walk_strings(&v, &mut texts);
    for text in &texts {
        for claim in facts::FORBIDDEN_CLAIMS {
            assert!(!text.contains(claim), "rpc 缺件档谎报「{claim}」: {text}");
        }
    }
    for ghost in ["npm.uninstall", "npm.remove", "npm.upgrade_all"] {
        let err = m
            .rpc(ghost, json!({"id": "claude"}))
            .await
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("unknown envcheck npm exec method"),
            "{ghost}: {err}"
        );
    }
    // npmtool.* 一类旧仓导出名连前缀都不配:走只读分派吃 dialect unknown(层2 同谱)
    let err = m
        .rpc("npmtool.uninstall", json!({"id": "claude"}))
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("unknown envcheck dialect method"), "{err}");
    // 只读通道原样(rpc 的 collect 分派没被路由改动碰坏)
    let v = m.rpc("tools.detect", json!({})).await.unwrap();
    assert_eq!(v["ok"], json!(false));
    let err = m.rpc("install", json!({})).await.unwrap_err().to_string();
    assert!(err.contains("unknown envcheck dialect method"), "{err}");
}
