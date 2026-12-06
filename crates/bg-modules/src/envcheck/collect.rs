//! envcheck 的采集面与结果表形状:**探测表 + 三枚注入缝 + 一次投影**。
//!
//! ## 为什么采集实现不住在本 crate
//! 取数要碰 PATH、跑子进程、读文件系统、拉官网 —— 而
//! - `unsafe`/WinAPI 收口在 `crates/bg-win32`(`xtask/src/gate.rs`,sysinfo/portkill 同纪律);
//! - 子进程执行住在 `crates/bg-process`;
//! - **HTTP 绝不能进 bg-modules**(任务书红线③:`bg-modules/Cargo.toml` 无 ureq,
//!   上游官网版本走 `bg-artifact::fetch::HttpTransport` 那条既有通道,由**装配根**实现
//!   [`UpstreamProbe`] 注入)。
//!   ⇒ 本文件只交**判据与形状**(采什么、四态怎么分、拿不到怎么说、未注入怎么缺件);
//!   真取数由装配根实现三枚 trait 并注入(`mod.rs` 头注的接线点清单)。
//!   分工逐件照 `bg-modules/src/sysinfo/collect.rs` 与 `portkill/mod.rs`。
//!
//! ## 三枚接缝各挡什么 IO
//! - [`DetectProbe`] —— 本地:LookPath + 跑版本命令 + git 配置读取 + 商店存根判定;
//! - [`UpstreamProbe`] —— 出网:某工具官网近期正式版(未注入 ⇒ 官网那一格走**缺件档**,
//!   绝不当成"没有新版";注入后失败也走独立话术,与本地探测失败分家 —— ACCEPTANCE A-SYSTEM);
//! - [`DiskProbe`] —— 落盘:各工具"本体 + 依赖/缓存"目录度量(旧仓 diskusage 家底)。

use std::sync::Arc;

use serde_json::{json, Value};

use super::facts::{self, ConfigState, DotNetInfo, Outcome, ProbeFail, Relation};

// ── 探测器表(旧仓 detect/*.go 的 init 注册,判据单源) ────────────────────────

/// 一个开发工具探测器。`parse` 是纯函数(判据住 facts),`run_version`/`which` 才碰 IO。
pub struct Detector {
    /// 可执行文件名 + 注册键(旧仓 `Detector.Name()`)。
    pub name: &'static str,
    /// 前端展示名(旧仓 `Display()`)。
    pub display: &'static str,
    /// 版本命令参数(旧仓 `VersionArgs()`)。
    pub version_args: &'static [&'static str],
    /// 从输出解析版本号(判据;None = 认不出,流程落 Unreadable)。
    pub parse: fn(&str) -> Option<String>,
    /// 是否有结构化详情(java/dotnet)。
    pub detail: DetailKind,
    /// 是否识别 Microsoft Store 存根(python)。
    pub stub_aware: bool,
    /// 未安装时的安装提示(旧仓 `MissingHint`;None 走通用文案)。
    pub missing_hint: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailKind {
    None,
    Java,
    DotNet,
}

/// 探测器表 —— 与旧仓 `detect/` 九文件 + omp 的 init 注册逐一对齐(10 家)。
/// **顺序 = 展示基序**(同 StatusRank 前保持 Name 字典序的旧仓纪律在这里由装配根排序)。
pub const DETECTORS: &[Detector] = &[
    Detector {
        name: "dotnet",
        display: ".NET",
        version_args: &["--info"],
        parse: facts::parse_dotnet,
        detail: DetailKind::DotNet,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "git",
        display: "Git",
        version_args: &["--version"],
        parse: facts::parse_git,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "go",
        display: "Go",
        version_args: &["version"],
        parse: facts::parse_go,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "java",
        display: "Java (JRE/JDK)",
        version_args: &["-XshowSettings:properties", "-version"],
        parse: facts::parse_java,
        detail: DetailKind::Java,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "node",
        display: "Node.js",
        version_args: &["--version"],
        parse: facts::parse_node,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "npm",
        display: "npm",
        version_args: &["--version"],
        parse: facts::parse_npm,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "omp",
        display: "Oh My Pi",
        version_args: &["--version"],
        parse: facts::parse_omp,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: Some(
            "未在 PATH 中找到 Oh My Pi。Windows 推荐官方脚本:在 PowerShell 执行 \
             irm https://omp.sh/install.ps1 | iex;或经 bun/npm 全局安装 \
             @oh-my-pi/pi-coding-agent(裸名 oh-my-pi、omp 均为无关占名包,勿装)",
        ),
    },
    Detector {
        name: "pnpm",
        display: "pnpm",
        version_args: &["--version"],
        parse: facts::parse_npm,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: None,
    },
    Detector {
        name: "protoc-gen-go-grpc",
        display: "gRPC for Go（代码生成插件）",
        version_args: &["--version"],
        parse: facts::parse_protoc,
        detail: DetailKind::None,
        stub_aware: false,
        missing_hint: Some(
            "未在 PATH 中找到 protoc-gen-go-grpc。它是 Go gRPC 的 protobuf 服务代码生成插件,\
             可执行 go install google.golang.org/grpc/cmd/protoc-gen-go-grpc@latest 安装;\
             项目运行时使用的 gRPC 库版本由各项目 go.mod 管理",
        ),
    },
    Detector {
        name: "python",
        display: "Python",
        version_args: &["--version"],
        parse: facts::parse_python,
        detail: DetailKind::None,
        stub_aware: true,
        missing_hint: None,
    },
];

pub fn detector(name: &str) -> Option<&'static Detector> {
    DETECTORS.iter().find(|d| d.name == name)
}

// ── 探测结果视图 ──────────────────────────────────────────────────────────────

/// 单工具探测结论(四态之一;Installed 才带 version,Missing 不带 path)。
pub struct ToolView {
    pub name: &'static str,
    pub display: &'static str,
    pub path: Option<String>,
    pub version: Option<String>,
    pub outcome: Outcome,
    /// 状态话术(installed 时为空 —— 与旧仓 `ToolInfo.Hint` 同纪律)。
    pub hint: String,
    pub details: Option<Value>,
}

impl ToolView {
    fn missing(d: &'static Detector) -> Self {
        let hint = d
            .missing_hint
            .unwrap_or("未在 PATH 中找到该工具,请安装后将可执行文件所在目录加入系统 PATH");
        Self {
            name: d.name,
            display: d.display,
            path: None,
            version: None,
            outcome: Outcome::Missing,
            hint: hint.to_string(),
            details: None,
        }
    }

    fn to_json(&self) -> Value {
        let mut v = json!({
            "name": self.name,
            "display": self.display,
            "path": self.path.clone().map(Value::from).unwrap_or(Value::Null),
            "version": self.version.clone().map(Value::from).unwrap_or(Value::Null),
            "status": self.outcome.key(),
            "statusLabel": self.outcome.label_cn(),
            "hint": self.hint,
        });
        if let Some(d) = &self.details {
            v["details"] = d.clone();
        }
        v
    }
}

/// DetectOne 流程(旧仓 `detect/detect.go:29-64` 逐支移植,四态拆开)。
fn detect_one(d: &'static Detector, probe: &dyn DetectProbe) -> ToolView {
    let Some(exe) = probe.which(d.name) else {
        return ToolView::missing(d);
    };
    match probe.run_version(&exe, d.version_args) {
        Err(reason) => {
            // 命令本身跑不成:存根优先(旧仓 `detect.go:46-50` 在 runErr/空输出两支都问 StubAware)
            if d.stub_aware && probe.is_store_stub(&exe) {
                ToolView {
                    name: d.name,
                    display: d.display,
                    path: Some(exe),
                    version: None,
                    outcome: Outcome::ProbeFailed,
                    hint: ProbeFail::StoreStub.phrase(d.display),
                    details: None,
                }
            } else {
                ToolView {
                    name: d.name,
                    display: d.display,
                    path: Some(exe),
                    version: None,
                    outcome: Outcome::ProbeFailed,
                    hint: ProbeFail::Exec(reason).phrase(d.display),
                    details: None,
                }
            }
        }
        Ok(raw) => {
            if raw.trim().is_empty() {
                let fail = if d.stub_aware && probe.is_store_stub(&exe) {
                    ProbeFail::StoreStub
                } else {
                    ProbeFail::NoOutput
                };
                return ToolView {
                    name: d.name,
                    display: d.display,
                    path: Some(exe),
                    version: None,
                    outcome: Outcome::ProbeFailed,
                    hint: fail.phrase(d.display),
                    details: None,
                };
            }
            match (d.parse)(&raw) {
                Some(version) => ToolView {
                    name: d.name,
                    display: d.display,
                    path: Some(exe),
                    version: Some(version),
                    outcome: Outcome::Installed,
                    hint: String::new(),
                    details: build_details(d, &raw),
                },
                None => ToolView {
                    name: d.name,
                    display: d.display,
                    path: Some(exe),
                    version: None,
                    outcome: Outcome::Unreadable,
                    hint: format!(
                        "已装但版本读不出:版本输出无法识别（{}）",
                        facts::first_line(&raw)
                    ),
                    details: None,
                },
            }
        }
    }
}

fn build_details(d: &Detector, raw: &str) -> Option<Value> {
    match d.detail {
        DetailKind::None => None,
        DetailKind::Java => {
            let runtime = java_runtime(raw);
            let vm = java_vm(raw);
            let vendor = java_vendor(&runtime, &vm, raw);
            if runtime.is_empty() && vm.is_empty() && vendor == "Unknown" {
                return None;
            }
            Some(json!({ "java": { "vendor": vendor, "runtime": runtime, "vm": vm } }))
        }
        DetailKind::DotNet => {
            let info = facts::parse_dotnet_info(raw);
            if info.is_empty() {
                None
            } else {
                Some(json!({ "dotnet": info.to_json() }))
            }
        }
    }
}

// java 结构化详情(旧仓 `java.go` ParseDetails 的手写近似:只取 vendor/runtime/vm 三项)。
fn java_runtime(out: &str) -> String {
    for line in out.lines() {
        let t = line.trim();
        if t.contains("Runtime Environment") {
            if let Some(i) = t.find("(build") {
                return t[..i].trim().to_string();
            }
        }
    }
    String::new()
}
fn java_vm(out: &str) -> String {
    for line in out.lines() {
        let t = line.trim();
        if t.ends_with("VM") || t.contains(" VM") || (t.contains("VM") && t.contains("(build")) {
            if let Some(i) = t.find("(build") {
                let head = t[..i].trim();
                if head.ends_with("VM") {
                    return head.to_string();
                }
            }
        }
    }
    String::new()
}
fn java_vendor(runtime: &str, vm: &str, raw: &str) -> &'static str {
    let text = format!("{runtime}\n{vm}\n{raw}").to_lowercase();
    let vendors: &[(&str, &str)] = &[
        ("temurin", "Eclipse Temurin"),
        ("adoptium", "Eclipse Temurin"),
        ("corretto", "Amazon Corretto"),
        ("zulu", "Azul Zulu"),
        ("graalvm", "GraalVM"),
        ("microsoft", "Microsoft"),
        ("liberica", "BellSoft Liberica"),
        ("sapmachine", "SAP SapMachine"),
        ("semeru", "IBM Semeru"),
        ("java(tm) se", "Oracle"),
        ("java hotspot(tm)", "Oracle"),
        ("oracle", "Oracle"),
    ];
    // 返回首个命中(借用:命中项的名字来自静态表)
    for (marker, name) in vendors {
        if text.contains(marker) {
            return match *name {
                "Eclipse Temurin" => "Eclipse Temurin",
                "Amazon Corretto" => "Amazon Corretto",
                "Azul Zulu" => "Azul Zulu",
                "GraalVM" => "GraalVM",
                "Microsoft" => "Microsoft",
                "BellSoft Liberica" => "BellSoft Liberica",
                "SAP SapMachine" => "SAP SapMachine",
                "IBM Semeru" => "IBM Semeru",
                "Oracle" => "Oracle",
                _ => "Unknown",
            };
        }
    }
    "Unknown"
}

// ── 注入缝①:本地探测(PATH / 子进程) ────────────────────────────────────────

/// 本地探测接缝(装配根实现:LookPath 走 bg-win32,子进程走 bg-process,
/// 藏黑框 CREATE_NO_WINDOW、.cmd/.bat 经 `cmd /C` 包装 —— 旧仓 `detect/runner.go` 同款)。
pub trait DetectProbe: Send + Sync {
    /// LookPath:命中回绝对路径,PATH 里没有回 None。
    fn which(&self, name: &str) -> Option<String>;
    /// 跑版本命令:Ok(合并 stdout+stderr 输出) / Err(原因文本,由采集件给"执行失败/超时"逐字)。
    /// **契约**:超时/非零退出/找不到都走 Err,不许返回 Ok("") 假装跑成。
    fn run_version(&self, exe: &str, args: &[&str]) -> Result<String, String>;
    /// 商店存根判定(默认按路径含 `windowsapps`,旧仓 `python.go:IsStoreStub`)。
    fn is_store_stub(&self, exe: &str) -> bool {
        exe.to_lowercase().contains("windowsapps")
    }
    /// 读 `git config --global --list` 的原始回包(交 [`GitConfigProbe`] 结构由本 crate 分类)。
    fn git_config(&self) -> GitConfigProbe;
}

/// git 配置读取的**原始**信号(分类判据住 [`classify_config`,四态在这里不折叠])。
pub enum GitConfigProbe {
    /// PATH 里没有 git。
    NotFound,
    /// 命令退出 0,带原始输出。
    Ok(String),
    /// 命令非零退出或超时:`output` 原始回包、`timed_out` 是否超时、`detail` 错误摘要。
    Failed {
        output: String,
        timed_out: bool,
        detail: String,
    },
}

/// git 配置四态分类(旧仓 `config.go:GlobalOverview` 逐支,未装/未配/成功/失败分开)。
pub struct ConfigView {
    pub state: ConfigState,
    /// 已脱敏条目(仅 Configured 非空)。
    pub items: Vec<(String, String)>,
    pub detail: String,
}

pub fn classify_config(raw: GitConfigProbe) -> ConfigView {
    match raw {
        GitConfigProbe::NotFound => ConfigView {
            state: ConfigState::NotInstalled,
            items: vec![],
            detail: "未在 PATH 中找到 git,无法读取全局配置;请先安装 Git 并将安装目录加入系统 PATH"
                .to_string(),
        },
        GitConfigProbe::Ok(out) => {
            let items = facts::parse_config_entries(&out);
            if items.is_empty() {
                ConfigView {
                    state: ConfigState::Unconfigured,
                    items: vec![],
                    detail: String::new(),
                }
            } else {
                ConfigView {
                    state: ConfigState::Configured,
                    items,
                    detail: String::new(),
                }
            }
        }
        GitConfigProbe::Failed {
            output,
            timed_out,
            detail,
        } => {
            // 非超时且实为"尚无全局配置"(近版 git 缺配置文件以 exit 1 + 空输出返回)→ Unconfigured
            let looks_unconfigured =
                !timed_out && (output.trim().is_empty() || missing_config_file(&output));
            if looks_unconfigured {
                ConfigView {
                    state: ConfigState::Unconfigured,
                    items: vec![],
                    detail: String::new(),
                }
            } else {
                ConfigView {
                    state: ConfigState::Error,
                    items: vec![],
                    detail: format!(
                        "读取 git 全局配置失败: {detail}{}",
                        facts::output_tail(&output)
                    ),
                }
            }
        }
    }
}

/// 旧仓 `config.go:missingConfigFileRe` 的手写近似:fatal 措辞含
/// "unable to read [global ]config file" 且尾部有缺失语义(no such file / cannot access / does not exist)。
fn missing_config_file(out: &str) -> bool {
    let lower = out.to_lowercase();
    let head = lower.contains("unable to read")
        && (lower.contains("config file")
            || lower.contains("global config file")
            || lower.contains("configuration file"));
    head && (lower.contains("no such file")
        || lower.contains("cannot access")
        || lower.contains("does not exist"))
}

// ── 注入缝②:官网版本(出网,走 bg-artifact::fetch,未注入走缺件档) ──────────────

/// 官网近期正式版一条。
#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub published: String,
    /// 陈旧标记(stale-if-error 回吐旧数据时置真,前端须标注)。
    pub stale: bool,
}

/// 某工具官网通道的一次读数。
#[derive(Debug, Clone)]
pub struct UpstreamView {
    pub releases: Vec<Release>,
    /// 采集时刻(ms);None = 从未成功过。
    pub fetched_at_ms: Option<u64>,
}

/// 官网版本接缝(装配根实现:HTTP 经 `bg_artifact::fetch::HttpTransport`,
/// 白名单主机 + HTTPS 复验 + Content-Length 预检 —— 旧仓 `remoteversion/http.go` 的约束)。
pub trait UpstreamProbe: Send + Sync {
    /// 查询某工具的官网近期正式版。
    /// **契约**:网络/解析失败一律 Err(原因) —— 不许 Ok(空) 演成"没有新版"(红线③);
    /// 空列表由本 crate 归 Unknown 而非 Latest。
    fn releases(&self, tool: &str) -> Result<UpstreamView, String>;
}

/// 官网查询的对外结论(relation 只在本地已装且能比较时才给;失败与未接分家)。
pub struct UpstreamOutcome {
    /// 关系键(Installed/… 由本地探测决定;remote 失败时 Relation=Unknown 且带 error)。
    pub relation: Relation,
    pub relation_detail: String,
    pub latest: String,
    pub is_stale: bool,
    pub fetched_at: String,
    /// Some(原因) = 官网查询失败(与 relation 的"没新版"是两件事,分屏呈现)。
    pub remote_error: Option<String>,
}

// ── 注入缝③:空间家底(落盘目录度量) ───────────────────────────────────────────

/// 一个目录的家底行(装配根跑完推导与度量回给本 crate 投影;verdict 词表单源在 facts)。
#[derive(Debug, Clone)]
pub struct DirView {
    pub kind: &'static str,
    pub label: &'static str,
    pub path: String,
    pub exists: bool,
    pub bytes: u64,
    pub files: u64,
    /// 预算截断:true 时 bytes 是下限(旧仓 `diskusage.go:Partial`)。
    pub partial: bool,
    pub error_count: u64,
    pub note: Option<String>,
    pub verdict: &'static str,
}

#[derive(Debug, Clone)]
pub struct ToolUsageView {
    pub tool: &'static str,
    pub display: &'static str,
    pub dirs: Vec<DirView>,
}

/// 空间家底接缝(装配根实现:env 读取 + 工具自述命令 + `bg_win32::dirstats` 式度量,
/// 每目录 8s / 整场 30s 预算 —— 旧仓 `diskusage.go:44, diskusage_service.go:17`)。
pub trait DiskProbe: Send + Sync {
    /// 对已装工具逐个推导并度量目录;`installed` 是 (name, exe) 清单。
    /// **契约**:无家底可统计时回空 Vec(不携假零行);Exists=false 的行照实回(灰列语义)。
    fn usage(&self, installed: &[(&str, &str)]) -> Vec<ToolUsageView>;
}

// ── Engine + 结果表 ───────────────────────────────────────────────────────────

/// 显式持有三枚接缝,判据同时测"已接/未接"(全局状态会让测试互踩;sysinfo/portkill 同式)。
pub struct Engine {
    pub detect: Option<Arc<dyn DetectProbe>>,
    pub upstream: Option<Arc<dyn UpstreamProbe>>,
    pub disk: Option<Arc<dyn DiskProbe>>,
}

impl Engine {
    pub fn detached() -> Self {
        Self {
            detect: None,
            upstream: None,
            disk: None,
        }
    }
    pub fn with_detect(d: Arc<dyn DetectProbe>) -> Self {
        Self {
            detect: Some(d),
            upstream: None,
            disk: None,
        }
    }
    pub fn with_all(
        d: Arc<dyn DetectProbe>,
        u: Arc<dyn UpstreamProbe>,
        k: Arc<dyn DiskProbe>,
    ) -> Self {
        Self {
            detect: Some(d),
            upstream: Some(u),
            disk: Some(k),
        }
    }
}

/// 本地探测结果表:四态齐发,失败落工具级 status 不整体报错(旧仓 `RunAll`)。
/// 排序 Installed < Unreadable < ProbeFailed < Missing,同序内按 name 字典序。
pub fn detect_report(probe: &dyn DetectProbe) -> Value {
    let mut views: Vec<ToolView> = DETECTORS.iter().map(|d| detect_one(d, probe)).collect();
    views.sort_by(|a, b| {
        a.outcome
            .rank()
            .cmp(&b.outcome.rank())
            .then_with(|| a.name.cmp(b.name))
    });
    let rows: Vec<Value> = views.iter().map(|v| v.to_json()).collect();
    json!({ "ok": true, "tools": rows, "collectedAtMs": now_ms() })
}

fn detect_one_view(name: &str, probe: &dyn DetectProbe) -> Option<ToolView> {
    detector(name).map(|d| detect_one(d, probe))
}

/// 空间家底表:对已装工具度量目录(未接 DiskProbe 走缺件档,不在这里处理)。
pub fn disk_report(probe: &dyn DetectProbe, disk: &dyn DiskProbe) -> Value {
    let installed: Vec<(&str, String)> = DETECTORS
        .iter()
        .filter_map(|d| probe.which(d.name).map(|exe| (d.name, exe)))
        .collect();
    let installed_ref: Vec<(&str, &str)> =
        installed.iter().map(|(n, e)| (*n, e.as_str())).collect();
    let tools = disk.usage(&installed_ref);
    let rows: Vec<Value> = tools
        .iter()
        .map(|t| {
            let dirs: Vec<Value> = t
                .dirs
                .iter()
                .map(|d| {
                    facts::dir_usage_row(
                        d.kind,
                        d.label,
                        &facts::normalize_path(&d.path),
                        d.exists,
                        d.bytes,
                        d.files,
                        d.partial,
                        d.error_count,
                        d.note.as_deref(),
                        d.verdict,
                    )
                })
                .collect();
            json!({ "tool": t.tool, "display": t.display, "dirs": dirs })
        })
        .collect();
    json!({ "ok": true, "usage": rows, "measuredAtMs": now_ms() })
}

/// 官网查询投影(本地探测 + 官网读数;local 与 remote 失败分开)。
pub fn upstream_query(
    detect: &dyn DetectProbe,
    up: &dyn UpstreamProbe,
    tool: &str,
) -> Result<Value, String> {
    let d = detector(tool).ok_or_else(|| format!("未知工具: {tool}"))?;
    let local = detect_one(d, detect);
    let installed = local.outcome == Outcome::Installed;
    match up.releases(tool) {
        Err(detail) => {
            // 官网失败 ≠ 没有新版:relation 一律 Unknown,并把失败原文透传到 remoteError。
            Ok(json!({
                "ok": true,
                "tool": tool,
                "local": local.to_json(),
                "relation": Relation::Unknown.key(),
                "relationLabel": Relation::Unknown.label_cn(),
                "remoteError": detail,
                "releases": [],
            }))
        }
        Ok(view) => {
            let latest = view
                .releases
                .first()
                .map(|r| r.version.clone())
                .unwrap_or_default();
            let is_stale = view.releases.first().map(|r| r.stale).unwrap_or(false);
            let outcome = facts::relation_for(
                installed,
                local.version.as_deref().unwrap_or(""),
                &latest,
                facts::compare_versions,
            );
            let detail = match outcome {
                Relation::Unknown if installed => {
                    "无法与官网版本比较（本机版本形态不可比或官网无正式版）".to_string()
                }
                Relation::NotInstalled => "这台没装,未做版本比较".to_string(),
                r => r.label_cn().to_string(),
            };
            let releases: Vec<Value> = view
                .releases
                .iter()
                .map(
                    |r| json!({ "version": r.version, "published": r.published, "stale": r.stale }),
                )
                .collect();
            Ok(json!({
                "ok": true,
                "tool": tool,
                "local": local.to_json(),
                "relation": outcome.key(),
                "relationLabel": outcome.label_cn(),
                "relationDetail": detail,
                "isStale": is_stale,
                "fetchedAt": format_fetched_at(view.fetched_at_ms),
                "releases": releases,
            }))
        }
    }
}

/// 一次方言调用。任一对应接缝**未注入时不产假结果**:回缺件清单,
/// 让屏幕说"这条链今天没接上",而不是给一张空表 / 一句"没有新版"(红线③)。
pub fn reply(engine: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    match method {
        "tools.detect" => {
            let Some(probe) = &engine.detect else {
                return Ok(detached_missing(&missing_detect()));
            };
            match args.get("name").and_then(Value::as_str) {
                Some(name) if !name.is_empty() => match detect_one_view(name, probe.as_ref()) {
                    Some(v) => Ok(json!({ "ok": true, "tool": v.to_json() })),
                    None => Err(format!("未知工具: {name}")),
                },
                _ => Ok(detect_report(probe.as_ref())),
            }
        }
        "git.config" => {
            let Some(probe) = &engine.detect else {
                return Ok(detached_missing(&missing_detect()));
            };
            let view = classify_config(probe.git_config());
            Ok(json!({
                "ok": true,
                "state": view.state.key(),
                "stateLabel": view.state.label_cn(),
                "items": view.items.iter().map(|(k, v)| json!({"key": k, "value": v})).collect::<Vec<_>>(),
                "detail": view.detail,
                "redacted": true,
                "redactNote": "条目键值均已按脱敏词表就地打码,原值不出本模块",
            }))
        }
        "upstream.query" => {
            let tool = args.get("tool").and_then(Value::as_str).unwrap_or("");
            let Some(up) = &engine.upstream else {
                return Ok(detached_missing(&missing_upstream()));
            };
            let Some(detect) = &engine.detect else {
                return Ok(detached_missing(&missing_detect()));
            };
            if tool.is_empty() {
                return Err("upstream.query 需要 {tool} 参数".to_string());
            }
            upstream_query(detect.as_ref(), up.as_ref(), tool)
        }
        "disk.usage" => {
            let Some(disk) = &engine.disk else {
                return Ok(detached_missing(&missing_disk()));
            };
            let Some(probe) = &engine.detect else {
                return Ok(detached_missing(&missing_detect()));
            };
            Ok(disk_report(probe.as_ref(), disk.as_ref()))
        }
        "env.plan" => Ok(plan()),
        "env.sensitivity" => Ok(sensitivity()),
        other => Err(format!("unknown envcheck dialect method: {other}")),
    }
}

/// 未接线统一回执(三枚接缝各缺各的;plan 在场,装配根据此派活)。
fn detached_missing(missing: &[&str]) -> Value {
    json!({
        "ok": false,
        "unwired": "envcheck 对应采集件未接线:bg-modules 不许出 unsafe/子进程/HTTP,取数件在装配根",
        "missing": missing,
        "plan": plan()["detectors"].clone(),
    })
}

fn missing_detect() -> Vec<&'static str> {
    vec![
        "bg_win32::path::look_path（exec.LookPath 对应物,PATH 搜索）",
        "bg_process 一次性子进程 + CREATE_NO_WINDOW + .cmd/.bat 经 cmd /C（旧仓 detect/runner.go）",
    ]
}
fn missing_upstream() -> Vec<&'static str> {
    vec![
        "bg_artifact::fetch::HttpTransport 的 GET-with-limit 封装（旧仓 remoteversion/http.go Fetch）",
        "各工具官网解析器（git-for-windows API / go.dev 下载页 / nodejs.org index.json …）",
        "remoteversion 式 TTL + stale-if-error 缓存（旧仓 remoteversion/cache.go）",
    ]
}
fn missing_disk() -> Vec<&'static str> {
    vec![
        "dirstats 式预算限流目录度量(每目录 8s/整场 30s,旧仓 diskusage.go:47 + diskusage_service.go:16;预算常量单源 facts::DISK_*_BUDGET_MS)",
        "目录推导:按 facts::DISK_RULES 单源三档取数(env 读取 → 工具自述命令[5s 子超时,cmd /C 藏窗] → fallback 配方)",
    ]
}

/// 采集计划(纯数据施工单):探测器表 + 三枚只读缝 + 执行档词表 + 目录表,装配根与后续波都读这一份。
pub fn plan() -> Value {
    json!({
        "detectors": DETECTORS.iter().map(|d| json!({
            "name": d.name,
            "display": d.display,
            "versionArgs": d.version_args,
            "detail": format!("{:?}", d.detail),
            "stubAware": d.stub_aware,
            "hasMissingHint": d.missing_hint.is_some(),
        })).collect::<Vec<_>>(),
        "outcomes": ["installed", "unreadable", "missing", "probe-failed"],
        "configStates": ["configured", "unconfigured", "not-installed", "error"],
        "relations": ["unknown", "not-installed", "latest", "update-available", "ahead"],
        "verdicts": [facts::VERDICT_KEEP, facts::VERDICT_RECOMMENDED, facts::VERDICT_REDOWNLOAD, facts::VERDICT_CAUTION],
        "seams": { "detect": missing_detect(), "upstream": missing_upstream(), "disk": missing_disk() },
        "diskRules": facts::DISK_RULES.iter().map(|r| json!({
            "tool": r.tool,
            "kind": r.kind,
            "label": r.label,
            "verdict": r.verdict,
            "envKeys": r.env_keys,
            "cmd": r.cmd,
        })).collect::<Vec<_>>(),
        // 执行档(D57b ⑩)施工单:两颗动词 + 白名单目录 + 闸与单槽口径。
        "exec": {
            "verbs": crate::envcheck::spec::EXEC_VERBS,
            "catalog": facts::NPM_CATALOG.iter().map(|t| json!({
                "id": t.id, "display": t.display, "package": t.package,
            })).collect::<Vec<_>>(),
            "argv": ["install", "-g", "<catalog-package>@latest"],
            "stages": super::exec::STAGES,
            "gate": "每动词现调 bg_kernel::capswitch::check(state_root, Capability::Envcheck)(Tier::Mutate,键 envcheck),无缓存",
            "slot": "npm 全局树同一时刻仅支持一个操作(hanxi manager.go:100-113 同式)",
            "irreversible": super::exec::CANCELLATION_NOTE,
            "wired": {
                "npm_exec": super::has_npm_exec(),
                "gate_root": super::EXEC_GATE_ROOT.get().is_some(),
            },
        },
    })
}

/// 敏感面声明:探测零出网;官网查询出网(注入件负责);git 配置含凭据 ⇒ 必脱敏;
/// 执行档改本机(npm 全局树),过 envcheck 闸才动。
pub fn sensitivity() -> Value {
    json!({
        "detect": "本地探测只读:LookPath + 一次性版本命令(隐藏窗口、不提权,不改本机任何东西)",
        "gitConfig": "全局配置逐条脱敏(token/内嵌凭据 URL/Authorization 头/proxy/秘密后缀键名 → [已脱敏]),原值不出模块",
        "upstream": "官网版本查询需出网,取数件住装配根;未注入时那一格走缺件档,不当成『没有新版』",
        "disk": "空间家底只度量目录占用(字节数/文件数/是否截断),不读文件内容、不做任何删除或清理",
        "exec": "npm.install/npm.upgrade 改本机:白名单内经 npm 全局装/升(隐藏窗口、不提权、无取消通道);包名/版本/路径不进参数,registry 与凭据走机主 npm 自身配置",
        "note": "本模块=检测半边(D57a ⑨)+ 装/升执行半边(D57b ⑩):写动词只有 EXEC_VERBS 两颗;未批准的动作族在声明面零登记、零出入口",
    })
}

fn format_fetched_at(ms: Option<u64>) -> String {
    match ms {
        None => String::new(),
        Some(v) => v.to_string(),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// 让 DotNetInfo 的 to_json 在本模块可见(仅类型标注用,避免未使用告警)。
#[allow(dead_code)]
fn _detail_type_anchor(x: &DotNetInfo) -> Value {
    x.to_json()
}
