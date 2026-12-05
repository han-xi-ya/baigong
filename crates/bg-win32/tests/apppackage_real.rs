//! 真部署用例（补 TASKS-NANAZIP §8.1 明写的缺口：包渠道真部署链此前一次都没跑过，
//! `tests/apppackage.rs` 十二条全是参数构造与拒错分类）。
//!
//! 本用例是**真机加法**：从上游取 EarTrumpet 直装 bundle → 走产品通道
//! `apppackage::install` 部署 → 回查版本全等 → 取证 `SignatureKind` →
//! 收尾 `uninstall` 本次新增注册 + 删临时包文件 + 回查注册消失。默认不跑：
//! `cargo test -p bg-win32 --test apppackage_real -- --ignored --nocapture`
//!
//! # 红线（违反即事故）
//! - 靶子只允许 **EarTrumpet**（`40459File-New-Project.EarTrumpet`，本机未注册）。
//!   `40174MouriNaruto.NanaZip` 与 `28017CharlesMilette.TranslucentTB` 是商店版在册
//!   包（`SignatureKind=Store`），**本用例对它们只做只读探针**（开场/收尾各一次，
//!   用来证明没被误伤），绝不作为安装、卸载、覆盖对象；常量层面也带断言兜底。
//! - 只允许卸「本次自己装的」：第 1 步先记录装前注册状态，**装前在册就直接 SKIP**
//!   （绝不卸载别人装的），装后由探针确认是本次新增，收尾才允许卸载。
//! - 依赖框架包（`Microsoft.VCLibs.140.00.UWPDesktop`）**只查不装**：缺就报
//!   「缺依赖，未部署」并停手，绝不自动去装框架包。
//! - 包文件只落 `%TEMP%\baigong-apppackage-real-<pid>\`，跑完删掉；绝不写
//!   `versions/`、`%APPDATA%\HubKit`、`hanxi/bin/hanxidata`。
//! - 任何一步真联网/真部署失败都如实报「未跑成」（测试失败），**不许折叠成 SKIP**。
//!
//! # 上游形态取证（2026-12-06 实测，常量都是观察值不是推导值）
//! - GitHub `File-New-Project/EarTrumpet` 的 releases 只有 2015–2016 的 7 条老记录，
//!   **2.x 一条资产都没有**（第 2 步会把 API 原文打出来）→ 「从 GitHub 取资产」
//!   这条路径对 EarTrumpet 不成立。
//! - 真包在直装固定清单 `https://install.eartrumpet.app/master/EarTrumpet.Package.appinstaller`
//!   （DECISIONS D36：「EarTrumpet 的真相在上游固定清单」），清单里带
//!   `MainBundle`（Name/Version/Publisher/Uri）与 `Dependencies`。
//! - 清单只发 **x86** bundle：同版本号 `_x64.appxbundle` 实测回 404（第 2 步现探）。
//! - 身份三元组：Name/Publisher 取自上游清单原文，Family
//!   `40459File-New-Project.EarTrumpet_725pr5jq8wr8a` 取自 microsoft/winget-pkgs
//!   对该直装 bundle 的 `PackageFamilyName` 登记；AppID `EarTrumpet` 取自上游
//!   `EarTrumpet.Package/Package.appxmanifest`。Family 猜错也会被第 7/9 步的
//!   只读探针抓住并如实上报（收尾按实测身份卸载，不留残留）。

#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use bg_win32::apppackage as ap;

// ---------------------------------------------------------------------------
// 靶子与红线常量
// ---------------------------------------------------------------------------

const TARGET_NAME: &str = "40459File-New-Project.EarTrumpet";
const TARGET_FAMILY: &str = "40459File-New-Project.EarTrumpet_725pr5jq8wr8a";
const TARGET_PUBLISHER: &str =
    "CN=File-New-Project, O=File-New-Project, L=Purcellville, S=Virginia, C=US";
const TARGET_APP_ID: &str = "EarTrumpet";

/// 绝不碰的两个商店版包（只读对照）。
const REDLINES: [&str; 2] = [
    "40174MouriNaruto.NanaZip",
    "28017CharlesMilette.TranslucentTB",
];

const UPSTREAM_APPINSTALLER: &str =
    "https://install.eartrumpet.app/master/EarTrumpet.Package.appinstaller";
const UPSTREAM_RELEASES_API: &str =
    "https://api.github.com/repos/File-New-Project/EarTrumpet/releases?per_page=100";
const UPSTREAM_LATEST_API: &str =
    "https://api.github.com/repos/File-New-Project/EarTrumpet/releases/latest";

/// 直装 bundle 的外置依赖（只查不装）。
const DEP_VCLIBS: &str = "Microsoft.VCLibs.140.00.UWPDesktop";

// ---------------------------------------------------------------------------
// 只读探针脚本（固定模板，注入点只有本文件里的常量，无外部输入）
// ---------------------------------------------------------------------------

/// 当前用户注册快照探针——含 `SignatureKind`（引擎的 `Package` 模型没有这一列，
/// 取证只能自己读；`Get-AppxPackage` 严格只读，不改任何系统状态）。
const PROBE_SCRIPT: &str = "$ErrorActionPreference='Stop'; \
Get-AppxPackage -Name '__NAME__' | ForEach-Object { \
'{0}|{1}|{2}|{3}|{4}|{5}|{6}|{7}' -f $_.Name,$_.PackageFullName,$_.PackageFamilyName,$_.Publisher,$_.Version,$_.Architecture,$_.SignatureKind,$_.Status }";

const HASH_SCRIPT: &str = "$ErrorActionPreference='Stop'; \
(Get-FileHash -LiteralPath '__PATH__' -Algorithm SHA256).Hash";

// ---------------------------------------------------------------------------
// 小工具
// ---------------------------------------------------------------------------

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn log(msg: &str) {
    println!("[apppackage_real t={}ms] {msg}", stamp());
}

fn step(no: &str, title: &str) {
    println!("\n========== 第 {no} 步 · {title} ==========");
}

/// 原始子进程输出三元组（一律整份打出来，主会话要拿原文记账）。
struct Raw {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Raw {
    fn dump(&self, label: &str) {
        log(&format!(
            "{label} 退出码={:?} stdout={}B stderr={}B",
            self.code,
            self.stdout.len(),
            self.stderr.len()
        ));
        if !self.stdout.trim().is_empty() {
            log(&format!("{label} stdout 原文:\n{}", self.stdout.trim_end()));
        }
        if !self.stderr.trim().is_empty() {
            log(&format!("{label} stderr 原文:\n{}", self.stderr.trim_end()));
        }
    }

    fn ok(&self) -> bool {
        self.code == Some(0)
    }
}

fn run_exe(program: &str, args: &[&str]) -> Raw {
    match Command::new(program).args(args).output() {
        Ok(out) => Raw {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        },
        Err(e) => Raw {
            code: None,
            stdout: String::new(),
            stderr: format!("无法启动 {program}: {e}"),
        },
    }
}

/// 只读 PowerShell 探针（不写注册、不改包状态）。
fn powershell(script: &str) -> Raw {
    run_exe(
        &ap::powershell_path(),
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )
}

/// 上游清单里的包名只允许出现在探针脚本里，先过字符白名单（单引号、反引号、
/// `$`、空白一律拒——hanxi 的 apppackage 通道对入参也是同一口径：拒通配与换行）。
fn safe_pkg_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn curl_path() -> String {
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let fixed = Path::new(&sys).join("System32").join("curl.exe");
    if fixed.is_file() {
        fixed.display().to_string()
    } else {
        "curl.exe".into()
    }
}

/// GET 一个文本报文（状态码自己判，绝不把 4xx 折叠成「没数据」）。
fn curl_get(url: &str, sink: &Path) -> (Raw, String) {
    let raw = run_exe(
        &curl_path(),
        &[
            "-sS",
            "-L",
            "--max-time",
            "60",
            "-o",
            &sink.display().to_string(),
            "-w",
            "HTTP=%{http_code} SIZE=%{size_download} TIME=%{time_total}s",
            url,
        ],
    );
    let body = std::fs::read(sink)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    (raw, body)
}

fn curl_download(url: &str, dest: &Path) -> Raw {
    run_exe(
        &curl_path(),
        &[
            "-sS",
            "-L",
            "--max-time",
            "300",
            "--retry",
            "2",
            "-o",
            &dest.display().to_string(),
            "-w",
            "HTTP=%{http_code} SIZE=%{size_download} TIME=%{time_total}s",
            url,
        ],
    )
}

/// `Get-AppxPackage` 探针结果（一行一条注册）。
#[derive(Debug, Clone, Default)]
struct Reg {
    name: String,
    full_name: String,
    family: String,
    publisher: String,
    version: String,
    architecture: String,
    signature_kind: String,
    status: String,
}

impl Reg {
    fn brief(&self) -> String {
        format!(
            "{} v{} arch={} sig={} status={} family={} publisher={}",
            self.full_name,
            self.version,
            self.architecture,
            self.signature_kind,
            self.status,
            self.family,
            self.publisher
        )
    }
}

/// 只读探针 + 失败记账：探针本身没跑成时**绝不允许当作「未注册」**，
/// 一律记为失败（可能意味着残留看不见了），并在日志里留原文。
fn probe_checked(name: &str, st: &mut State, where_: &str) -> Vec<Reg> {
    match probe(name) {
        Ok(rows) => rows,
        Err(e) => {
            st.failures.push(format!(
                "{where_}：{e}；注册状态无法确认，可能有看不见的残留，请人工 Get-AppxPackage -Name {name} 复核"
            ));
            Vec::new()
        }
    }
}

/// 复刻通道的一次原始往返（同一份 `encoded_script()`、同一个 `RequestFrame`），
/// 把 stdin 帧原文与 stdout/stderr **原始字节**整份打出来。通道自身出错时只回
/// 摘要（stderr 还截 800），主会话记账要的是原文，所以单独跑一次只读 query。
fn raw_roundtrip(op: &str, identity: &ap::Identity) -> (String, Raw) {
    let mut frame = ap::RequestFrame::new(op, identity);
    frame.protocol_version = ap::PROTOCOL_VERSION;
    frame.request_id = format!("baigong-real-forensics-{}", std::process::id());
    let payload = match ap::request_json(&frame) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            return (
                String::new(),
                Raw {
                    code: None,
                    stdout: String::new(),
                    stderr: format!("帧序列化失败: {e}"),
                },
            )
        }
    };
    let built = Command::new(ap::powershell_path())
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            ap::encoded_script(),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();
    let mut child = match built {
        Ok(c) => c,
        Err(e) => {
            return (
                payload,
                Raw {
                    code: None,
                    stdout: String::new(),
                    stderr: format!("起 powershell 失败: {e}"),
                },
            )
        }
    };
    if let Some(mut si) = child.stdin.take() {
        use std::io::Write;
        let _ = si.write_all(payload.as_bytes());
        drop(si); // 关 stdin，脚本侧 Read-Request 才会返回
    }
    match child.wait_with_output() {
        Ok(out) => (
            payload,
            Raw {
                code: out.status.code(),
                stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            },
        ),
        Err(e) => (
            payload,
            Raw {
                code: None,
                stdout: String::new(),
                stderr: format!("等 powershell 失败: {e}"),
            },
        ),
    }
}

/// 只读探针：某个包名在当前用户是否在册。`Err` = 探针本身没跑成（PowerShell
/// 起不来 / 脚本抛错），**调用方必须当成「状态未知」，不许当作「未注册」**。
fn probe(name: &str) -> Result<Vec<Reg>, String> {
    let script = PROBE_SCRIPT.replace("__NAME__", name);
    let raw = powershell(&script);
    if !raw.ok() {
        raw.dump("探针");
        return Err(format!("只读探针失败（包名 {name}），状态未知"));
    }
    Ok(raw
        .stdout
        .lines()
        .map(str::trim)
        .filter(|l| l.split('|').count() == 8)
        .map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            Reg {
                name: f[0].to_string(),
                full_name: f[1].to_string(),
                family: f[2].to_string(),
                publisher: f[3].to_string(),
                version: f[4].to_string(),
                architecture: f[5].to_string(),
                signature_kind: f[6].to_string(),
                status: f[7].to_string(),
            }
        })
        .collect())
}

/// 装前在册判定（红线闸的纯逻辑面，离线可测）：探针读到任何一条既有注册就必须给出
/// 跳过理由——**绝不卸载、覆盖或降级别人装的包**，也就永远进不到下载与部署。
/// 空册回 `None`（装它是加法，允许继续）。
fn skip_reason(pre: &[Reg]) -> Option<String> {
    if pre.is_empty() {
        return None;
    }
    let rows: Vec<String> = pre.iter().map(|r| r.brief()).collect();
    Some(format!(
        "靶子 {TARGET_NAME} 装前已在册（{}），按红线规则直接跳过：绝不卸载/覆盖/降级既有注册。实读：{}",
        pre.len(),
        rows.join(" ; ")
    ))
}

/// 上游清单的 `<MainBundle>` / `<Package>` 属性取值（只认 `key="value"`，
/// 值里没有 `"` 与 `>`，实测如此）。
fn attr(elem: &str, key: &str) -> Option<String> {
    let pat = format!(" {key}=\"");
    let at = elem.find(&pat)? + pat.len();
    let rest = &elem[at..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let rest = &xml[start..];
    let end = rest.find('>').map(|e| e + 1).unwrap_or(rest.len());
    Some(&rest[..end])
}

/// 成对标签的整块内容（含开标签），用于 `<Dependencies>…</Dependencies>`。
fn block<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{tag}"))?;
    let end = xml[start..].find(&format!("</{tag}>")).map(|e| start + e)?;
    Some(&xml[start..end])
}

/// 版本号点分比较（缺位补 0）。解析失败回 `None`（判不了就出声，不猜）。
fn version_ge(actual: &str, min: &str) -> Option<bool> {
    let parse = |s: &str| -> Option<Vec<u32>> {
        let parts: Vec<u32> = s
            .trim()
            .split('.')
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        (!parts.is_empty()).then_some(parts)
    };
    let (a, b) = (parse(actual)?, parse(min)?);
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return Some(x > y);
        }
    }
    Some(true)
}

// ---------------------------------------------------------------------------
// 流程
// ---------------------------------------------------------------------------

/// 流程结局：`Skipped` 只允许出现在「没动过任何东西」的前置闸上。
enum Flow {
    Skipped(String),
    Completed,
}

struct State {
    /// 装前在册的靶子注册（非空即 SKIP，绝不卸载）。
    pre_target: Vec<Reg>,
    /// 装后探针看到的注册 = 本次新增（收尾只允许卸这些）。
    ours: Vec<Reg>,
    /// 本次是否已经动过系统（装过包）。为假时收尾不许调用任何卸载。
    touched: bool,
    failures: Vec<String>,
}

struct Ctx {
    temp_dir: PathBuf,
    channel: ap::AppPackageChannel,
    redline_pre: Vec<(String, Vec<String>)>,
}

impl Ctx {
    fn setup() -> Ctx {
        let temp_dir =
            std::env::temp_dir().join(format!("baigong-apppackage-real-{}", std::process::id()));
        std::fs::create_dir_all(&temp_dir)
            .unwrap_or_else(|e| panic!("建临时目录失败 {}: {e}", temp_dir.display()));
        let mut redline_pre = Vec::new();
        for name in REDLINES {
            let regs = probe(name).unwrap_or_else(|e| panic!("红线对照探针失败：{e}"));
            redline_pre.push((name.to_string(), regs.iter().map(|r| r.brief()).collect()));
        }
        Ctx {
            temp_dir,
            channel: ap::AppPackageChannel::new(),
            redline_pre,
        }
    }
}

fn flow(ctx: &Ctx, st: &mut State) -> Flow {
    // -- 第 0 步 · 环境与红线自检 -------------------------------------------
    step("0", "环境取证 + 红线常量自检（零改动）");
    log(&format!("临时目录 = {}", ctx.temp_dir.display()));
    log(&format!("PowerShell = {}", ap::powershell_path()));
    log(&format!("curl = {}", curl_path()));
    for name in REDLINES {
        assert_ne!(name, TARGET_NAME, "靶子常量撞上红线包，测试本身写错了");
    }
    for (name, rows) in &ctx.redline_pre {
        log(&format!(
            "红线只读对照（开场）{name}: {}",
            if rows.is_empty() {
                "未在册".into()
            } else {
                rows.join(" ; ")
            }
        ));
    }
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    log(&format!(
        "进程工作目录 = {cwd}（本用例不往工作目录写任何文件）"
    ));

    // -- 第 1 步 · 靶子预注册查询（只读）-----------------------------------
    step("1", "靶子预注册查询：已注册就 SKIP，绝不卸载别人装的");
    // 探针失败 = 状态未知，禁止往下装（装完就没法证明是「本次新增」）。
    let pre = probe_checked(TARGET_NAME, st, "第 1 步");
    if !st.failures.is_empty() {
        return Flow::Completed; // 走收尾统一上报，不在此处折叠成 SKIP
    }
    st.pre_target = pre;
    if let Some(reason) = skip_reason(&st.pre_target) {
        return Flow::Skipped(reason);
    }
    log("靶子装前未在册（探针成功且空）→ 装它是加法，允许继续");

    // 引擎侧预查询同样必须为空（通道口径，与探针口径互为佐证）。
    let identity = ap::Identity {
        name: TARGET_NAME.into(),
        family: TARGET_FAMILY.into(),
        publisher: TARGET_PUBLISHER.into(),
        app_id: TARGET_APP_ID.into(),
    };
    ap::validate_identity(&identity).unwrap_or_else(|e| panic!("常量身份过不了产品校验闸: {e}"));
    match ctx.channel.query(&identity) {
        Ok(None) => log("引擎 query 预查：未安装（快照为空，合法）"),
        Ok(Some(pkg)) => {
            st.failures.push(format!(
                "第 1 步：引擎 query 已回查到在册包 {}，但只读探针说没有——口径冲突，拒绝部署",
                pkg.package_full_name
            ));
            return Flow::Completed;
        }
        Err(e) => {
            st.failures.push(format!(
                "第 1 步：引擎 query 预查失败 code={} err={e:?} → 状态未知，拒绝部署",
                e.code()
            ));
            return Flow::Completed;
        }
    }

    // -- 第 2 步 · 上游取证 --------------------------------------------------
    step(
        "2",
        "上游取证：GitHub releases API 原文 + 直装清单（GET，零改动）",
    );
    let gh = ctx.temp_dir.join("github-releases.json");
    let (raw_gh, body_gh) = curl_get(UPSTREAM_RELEASES_API, &gh);
    raw_gh.dump("GitHub /releases");
    log(&format!(
        "GitHub releases 报文 {}B；其中 .appxbundle/.msixbundle 字样出现 {} 次",
        body_gh.len(),
        body_gh.matches(".appxbundle").count() + body_gh.matches(".msixbundle").count()
    ));
    let (raw_latest, body_latest) = curl_get(
        UPSTREAM_LATEST_API,
        &ctx.temp_dir.join("github-latest.json"),
    );
    raw_latest.dump("GitHub /releases/latest");
    log(&format!(
        "latest 报文头 240B: {}",
        body_latest.chars().take(240).collect::<String>()
    ));

    let (raw_ai, body_ai) = curl_get(
        UPSTREAM_APPINSTALLER,
        &ctx.temp_dir.join("EarTrumpet.Package.appinstaller"),
    );
    raw_ai.dump("appinstaller 清单");
    let bundle = match element(&body_ai, "MainBundle") {
        Some(el) => {
            log(&format!("MainBundle 原文: {el}"));
            el
        }
        None => {
            st.failures.push(format!(
                "第 2 步：上游清单里找不到 <MainBundle>（HTTP 原文见上方，清单报文 {}B）→ 未部署",
                body_ai.len()
            ));
            return Flow::Completed;
        }
    };
    let Some(uri) = attr(bundle, "Uri") else {
        st.failures
            .push("第 2 步：MainBundle 没有 Uri 属性 → 未部署".into());
        return Flow::Completed;
    };
    let upstream_version = attr(bundle, "Version").unwrap_or_default();
    let upstream_name = attr(bundle, "Name").unwrap_or_default();
    let upstream_publisher = attr(bundle, "Publisher").unwrap_or_default();
    log(&format!(
        "清单声明 Name={upstream_name} Version={upstream_version}"
    ));
    log(&format!("清单声明 Publisher={upstream_publisher}"));
    log(&format!("包下载地址 = {uri}"));
    if upstream_name != TARGET_NAME || upstream_publisher != TARGET_PUBLISHER {
        st.failures.push(format!(
            "第 2 步：上游清单身份与本用例常量不符（清单 {upstream_name} / {upstream_publisher}；常量 {TARGET_NAME} / {TARGET_PUBLISHER}）→ 常量过期，拒绝部署"
        ));
        return Flow::Completed;
    }

    // 「选 x64」这条要求的实测答案：现探同版本 x64 资产是否存在。
    let x64 = uri.replace("_x86.appxbundle", "_x64.appxbundle");
    if x64 != uri {
        let probe_x64 = run_exe(
            &curl_path(),
            &[
                "-sS",
                "-I",
                "--max-time",
                "60",
                "-o",
                "-",
                "-w",
                "HTTP=%{http_code}",
                &x64,
            ],
        );
        log(&format!("x64 变体探测 {x64}"));
        probe_x64.dump("x64 HEAD");
    } else {
        log("清单 Uri 不含 `_x86.appxbundle`，跳过 x64 变体探测");
    }

    // -- 第 3 步 · 依赖框架包只查不装 ---------------------------------------
    step("3", "依赖框架包检查（只查不装）");
    let mut dep_missing: Vec<String> = Vec::new();
    let mut deps: Vec<(String, String, String)> = Vec::new(); // (name, minVersion, arch)
    if let Some(deps_block) = block(&body_ai, "Dependencies") {
        let mut rest = deps_block;
        while let Some(pos) = rest.find("<Package ") {
            let tail = &rest[pos..];
            let end = tail.find('>').map(|e| e + 1).unwrap_or(tail.len());
            let el = &tail[..end];
            rest = &tail[end..];
            let Some(dname) = attr(el, "Name") else {
                continue;
            };
            let dmin = attr(el, "Version").unwrap_or_default();
            let darch = attr(el, "ProcessorArchitecture").unwrap_or_default();
            log(&format!("清单声明依赖 {dname} arch={darch} min={dmin}"));
            deps.push((dname, dmin, darch));
        }
    }
    // 清单没写但已知必需的框架包，仍按常量复核（只查不装，宁可停下也不猜）。
    if !deps.iter().any(|(n, _, _)| n == DEP_VCLIBS) {
        log(&format!("清单未声明已知依赖 {DEP_VCLIBS} → 仍按常量复核"));
        deps.push((DEP_VCLIBS.into(), String::new(), String::new()));
    }
    for (dname, dmin, darch) in &deps {
        // 清单是外部输入：包名要拼进只读探针脚本，先过白名单字符闸（防注入）。
        if !safe_pkg_name(dname) {
            dep_missing.push(format!("依赖名不合白名单字符，拒绝探针：{dname:?}"));
            continue;
        }
        let rows = match probe(dname) {
            Ok(rows) => rows,
            Err(e) => {
                dep_missing.push(format!("{dname}: 探针失败 {e}"));
                continue;
            }
        };
        for r in &rows {
            log(&format!("依赖在册 {dname}: {}", r.brief()));
        }
        let satisfied = rows.iter().any(|r| {
            let arch_ok = darch.is_empty() || r.architecture.eq_ignore_ascii_case(darch);
            if !arch_ok {
                return false;
            }
            match version_ge(&r.version, dmin) {
                Some(true) => true,
                None if dmin.is_empty() => true, // 清单没给下限，只要求同架构在册
                None => {
                    log(&format!(
                        "依赖版本无法解析比较（在册 {} / 需求 {dmin}）→ 交部署栈裁决",
                        r.version
                    ));
                    true
                }
                Some(false) => false,
            }
        });
        if !satisfied {
            dep_missing.push(format!("{dname} 需要 arch={darch} 最低版本 {dmin}"));
        }
    }
    log(&format!("待核依赖 {} 条；缺失 {dep_missing:?}", deps.len()));
    if let Some(first) = dep_missing.first() {
        st.failures.push(format!(
            "第 3 步：缺依赖，未部署（按硬约束只查不装，绝不自动装框架包）：{first}"
        ));
        return Flow::Completed;
    }

    // -- 第 4 步 · 下载到临时目录 -------------------------------------------
    step(
        "4",
        "下载 bundle 到 %TEMP%\\baigong-apppackage-real-<pid>\\（绝不落机主缓存）",
    );
    let file_name = Path::new(&uri)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "target.appxbundle".into());
    let dest = ctx.temp_dir.join(&file_name);
    let raw_dl = curl_download(&uri, &dest);
    raw_dl.dump("curl 下载");
    let meta = std::fs::metadata(&dest).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    if !raw_dl.ok() || size == 0 {
        st.failures.push(format!(
            "第 4 步：下载未跑成（curl 退出码={:?}，落盘 {size}B）→ 未部署",
            raw_dl.code
        ));
        return Flow::Completed;
    }
    let raw_hash = powershell(&HASH_SCRIPT.replace("__PATH__", &dest.display().to_string()));
    raw_hash.dump("Get-FileHash");
    let sha256 = raw_hash.stdout.trim().to_string();
    log(&format!(
        "落盘 {} · {}B · SHA256={sha256}",
        dest.display(),
        size
    ));
    let path_str = dest.display().to_string();
    if let Err(e) = ap::validate_package_path(&path_str) {
        st.failures.push(format!(
            "第 4 步：通道路径闸拒了这个包文件（{path_str}）code={} 原文={e} → 未部署",
            e.code()
        ));
        return Flow::Completed;
    }
    log("通道路径闸（validate_package_path）放行该绝对 .appxbundle 路径");

    // -- 第 5 步 · 通道原始帧往返取证（只读 query）--------------------------
    step(
        "5",
        "通道帧往返取证：同一脚本同一帧，打原始 stdout/stderr 字节（只读）",
    );
    let (payload, rt) = raw_roundtrip(ap::Op::Query.as_str(), &identity);
    log(&format!("请求帧原文: {payload}"));
    rt.dump("原始往返 stdout/stderr");
    match ap::decode_response(
        rt.stdout.as_bytes(),
        &format!("baigong-real-forensics-{}", std::process::id()),
        false,
        false,
        rt.stderr.as_bytes(),
        rt.code,
    ) {
        Ok(resp) => log(&format!(
            "帧解码：ok={} 协议={} 包={:?}",
            resp.ok,
            resp.protocol_version,
            resp.result.map(|r| r.package.map(|p| p.package_full_name))
        )),
        Err(e) => st.failures.push(format!(
            "第 5 步：通道脚本的响应帧解不出来（协议面就没通）code={} 原文={e} → 拒绝部署",
            e.code()
        )),
    }
    if !st.failures.is_empty() {
        return Flow::Completed;
    }

    // -- 第 6 步 · 真部署 ---------------------------------------------------
    step(
        "6",
        "真部署：apppackage::install（Add-AppxPackage + 装后回查）",
    );
    let opts = ap::InstallOptions {
        package_path: &path_str,
        expected: &identity,
        expected_version: &upstream_version,
        allow_downgrade: false,
    };
    let installed = ctx.channel.install(&opts);
    let snapshot = match installed {
        Ok(pkg) => {
            log(&format!(
                "install 回包：{} [{}] arch={} status={} framework={} resource={}",
                pkg.package_full_name,
                pkg.version,
                pkg.architecture,
                pkg.status,
                pkg.is_framework,
                pkg.is_resource_package
            ));
            log(&format!(
                "install 回包 family={} publisher={}",
                pkg.family, pkg.publisher
            ));
            pkg
        }
        Err(e) => {
            log(&format!(
                "install 失败 code={} retryable={}",
                e.code(),
                e.is_retryable()
            ));
            log(&format!("install 失败原文：{e:?}"));
            st.failures.push(format!(
                "第 6 步：部署未跑成 code={} 原文={e} → 未部署",
                e.code()
            ));
            // 部署可能已经落注册（例如装成功但回查身份对不上），下一步探针会抓出来。
            st.touched = true;
            // 收尾要用实测身份，先跳出到收尾上报。
            let observed = probe_checked(TARGET_NAME, st, "第 6 步失败后的装后探针");
            for r in &observed {
                log(&format!("装后探针: {}", r.brief()));
            }
            st.ours = observed;
            return Flow::Completed;
        }
    };
    st.touched = true;
    assert!(
        snapshot.matches_identity(&identity),
        "通道已回包却身份不全等，说明响应拼接或有别包"
    );

    // -- 第 7 步 · 装后回查（版本全等才算成功）------------------------------
    step(
        "7",
        "装后回查：独立只读探针 + 引擎 query 双口径，版本必须全等",
    );
    let observed = probe_checked(TARGET_NAME, st, "第 7 步");
    for r in &observed {
        log(&format!("装后探针: {}", r.brief()));
    }
    st.ours = observed.clone();
    if observed.is_empty() {
        st.failures
            .push("第 7 步：install 报成功但只读探针查不到注册 → 判失败".into());
        return Flow::Completed;
    }
    let exact = observed.iter().find(|r| {
        r.family == identity.family && r.publisher == identity.publisher && r.name == identity.name
    });
    match exact {
        None => {
            let got: Vec<String> = observed
                .iter()
                .map(|r| format!("family={} publisher={}", r.family, r.publisher))
                .collect();
            st.failures.push(format!(
                "第 7 步：注册在但身份与常量不符（实测 {}）→ Family 常量是观察值，实测才是准，按实测身份收尾",
                got.join(" ; ")
            ));
        }
        Some(r) => {
            if r.version != upstream_version {
                st.failures.push(format!(
                    "第 7 步：回查版本 {} ≠ 清单期望 {upstream_version} → 判失败",
                    r.version
                ));
                return Flow::Completed;
            }
            log(&format!(
                "版本全等核验通过：{} == {upstream_version}",
                r.version
            ));
        }
    }
    match ctx.channel.query(&identity) {
        Ok(Some(pkg)) => log(&format!(
            "引擎 query 复核：{} [{}]",
            pkg.package_full_name, pkg.version
        )),
        Ok(None) => st
            .failures
            .push("第 7 步：引擎 query 复核回空（与探针口径不一致）→ 判失败".into()),
        Err(e) => st.failures.push(format!(
            "第 7 步：引擎 query 复核失败 code={} 原文={e}",
            e.code()
        )),
    }

    // -- 第 8 步 · SignatureKind 取证 ---------------------------------------
    step(
        "8",
        "SignatureKind 取证：直装 sideload 的包在这里显示什么（含红线对照）",
    );
    for r in &st.ours {
        log(&format!(
            "直装包 SignatureKind = {}（全名 {}）",
            r.signature_kind, r.full_name
        ));
    }
    for name in REDLINES {
        let rows = probe_checked(name, st, "第 8 步");
        for r in &rows {
            log(&format!(
                "红线对照（只读，未动）{name}: SignatureKind={} 版本={}",
                r.signature_kind, r.version
            ));
        }
    }
    Flow::Completed
}

/// 收尾：只允许卸「本次自己装的」，并删临时目录。任何失败都必须大声记账。
fn cleanup(ctx: &Ctx, st: &mut State) {
    step("9", "收尾：卸载本次新增注册 + 删临时包文件 + 回查消失");
    if !st.touched {
        log("系统状态未被本用例改动（没装过包）→ 不执行任何卸载");
    } else if !st.pre_target.is_empty() {
        // 双保险：装前在册的路径根本不会走到这里。
        st.failures
            .push("第 9 步：装前既有注册，禁止卸载——但流程确实动过包，请立即人工核查".into());
    } else {
        let targets = st.ours.clone();
        if targets.is_empty() {
            log("装后探针没看到任何本次注册 → 无对象可卸（可能部署根本没落地）");
        }
        for r in &targets {
            // 硬闸：卸载对象必须是靶子包名本身，绝不允许是红线包。
            assert_eq!(r.name, TARGET_NAME, "收尾卸载对象越界：{}", r.full_name);
            assert!(
                !REDLINES.contains(&r.name.as_str()),
                "收尾卸载对象撞上红线包"
            );
            let ident = ap::Identity {
                name: r.name.clone(),
                family: r.family.clone(),
                publisher: r.publisher.clone(),
                app_id: TARGET_APP_ID.into(),
            };
            match ctx.channel.uninstall(&ident, &r.full_name) {
                Ok(ap::UninstallOutcome::Removed) => {
                    log(&format!("uninstall Removed: {}", r.full_name))
                }
                Ok(ap::UninstallOutcome::AlreadyUninstalled) => {
                    log(&format!("uninstall AlreadyUninstalled: {}", r.full_name));
                    st.failures.push(format!(
                        "第 9 步：卸载调用回「本来就没装」，但装后探针见过 {} → 口径冲突，请人工核查",
                        r.full_name
                    ));
                }
                Err(e) => st.failures.push(format!(
                    "第 9 步残留风险：卸载失败 code={} 原文={e}；请人工执行 Remove-AppxPackage -Package {}",
                    e.code(),
                    r.full_name
                )),
            }
        }
        let after = probe_checked(TARGET_NAME, st, "第 9 步收尾回查");
        if after.is_empty() {
            log("收尾回查：靶子注册已消失（本次新增已清干净）");
        } else {
            for r in &after {
                log(&format!("!! 残留: {}", r.brief()));
            }
            st.failures.push(format!(
                "第 9 步残留：收尾回查仍有 {} 条注册（{}）→ 请人工 Remove-AppxPackage",
                after.len(),
                after
                    .iter()
                    .map(|r| r.full_name.clone())
                    .collect::<Vec<_>>()
                    .join(" , ")
            ));
        }
    }

    let _ = std::fs::remove_dir_all(&ctx.temp_dir);
    if ctx.temp_dir.exists() {
        st.failures.push(format!(
            "第 10 步残留：临时目录没删掉 {}",
            ctx.temp_dir.display()
        ));
    } else {
        log(&format!("临时目录已删除：{}", ctx.temp_dir.display()));
    }
}

/// 第 10 步 · 红线对照：开场/收尾两次只读快照必须一字不差。
fn redline_audit(ctx: &Ctx, st: &mut State) {
    step(
        "10",
        "红线对照：NanaZip / TranslucentTB 在册快照前后必须完全一致（只读）",
    );
    for (name, before) in &ctx.redline_pre {
        let now = match probe(name) {
            Ok(rows) => rows,
            Err(e) => {
                st.failures.push(format!(
                    "第 10 步：红线包 {name} 收尾探针失败（{e}）→ 无法证明未受影响，请人工复核"
                ));
                continue;
            }
        };
        let after: Vec<String> = now.iter().map(|r| r.brief()).collect();
        log(&format!(
            "{name} 收尾快照：{}",
            if after.is_empty() {
                "未在册".into()
            } else {
                after.join(" ; ")
            }
        ));
        if &after != before {
            st.failures.push(format!(
                "第 10 步：红线包 {name} 的在册状态被本用例改动（开场 {before:?} → 收尾 {after:?}）"
            ));
        }
    }
}

#[test]
#[ignore = "真部署用例：会真的从上游下载 bundle 并给当前用户装 EarTrumpet 再卸掉，需机主点头后单跑（TASKS-NANAZIP §8.1）"]
fn real_sideload_install_then_uninstall() {
    let ctx = Ctx::setup();
    let mut st = State {
        pre_target: Vec::new(),
        ours: Vec::new(),
        touched: false,
        failures: Vec::new(),
    };

    let result = flow(&ctx, &mut st);
    cleanup(&ctx, &mut st);
    redline_audit(&ctx, &mut st);

    println!("\n========== 总账 ==========");
    match &result {
        Flow::Skipped(reason) => {
            println!("结论：SKIP（未动系统）。原因：{reason}");
            assert!(
                st.failures.is_empty(),
                "标着 SKIP 却带着失败项，说明流程自相矛盾：{:?}",
                st.failures
            );
            return; // SKIP 是合法结局：靶子已在册，绝不卸载
        }
        Flow::Completed => println!("结论：真流程已跑完（成败见下）"),
    }
    println!("本次新增注册：{} 条", st.ours.len());
    println!("失败/残留项：{}", st.failures.len());
    for f in &st.failures {
        println!(" - {f}");
    }
    assert!(
        st.failures.is_empty(),
        "真部署未跑成或有残留：{:?}",
        st.failures
    );
}

// ---------------------------------------------------------------------------
// 离线可复跑的安全闸（不联网、不动包、不起部署）
// ---------------------------------------------------------------------------

/// 2026-12-06 实测抓到的上游清单原文（离线复跑用的固定样本）。
const FIXTURE_APPINSTALLER: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<AppInstaller Uri="https://install.eartrumpet.app/master/EarTrumpet.Package.appinstaller" Version="2.3.0.20" xmlns="http://schemas.microsoft.com/appx/appinstaller/2017/2">
  <MainBundle Name="40459File-New-Project.EarTrumpet" Version="2.3.0.20" Publisher="CN=File-New-Project, O=File-New-Project, L=Purcellville, S=Virginia, C=US" Uri="https://install.eartrumpet.app/master/EarTrumpet.Package_2.3.0.20_x86.appxbundle" />
  <Dependencies>
    <Package Name="Microsoft.VCLibs.140.00.UWPDesktop" Publisher="CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US" Version="14.0.30704.0" ProcessorArchitecture="x86" Uri="https://aka.ms/Microsoft.VCLibs.x86.14.00.Desktop.appx" />
  </Dependencies>
  <UpdateSettings>
    <OnLaunch HoursBetweenUpdateChecks="0" />
  </UpdateSettings>
</AppInstaller>"#;

/// 红线闸必须在任何下载/部署之前短路：探针读到既有注册 → 给跳过理由；空册才放行。
#[test]
fn registered_target_short_circuits_before_any_change() {
    assert!(skip_reason(&[]).is_none(), "装前空册必须放行（装它是加法）");
    let existing = Reg {
        name: TARGET_NAME.into(),
        full_name: format!("{TARGET_NAME}_9.9.9.9_x64__725pr5jq8wr8a"),
        family: TARGET_FAMILY.into(),
        publisher: TARGET_PUBLISHER.into(),
        version: "9.9.9.9".into(),
        architecture: "X64".into(),
        signature_kind: "Store".into(),
        status: "Ok".into(),
    };
    let reason = skip_reason(&[existing]).expect("装前在册必须跳过，绝不卸载既有注册");
    assert!(
        reason.contains(TARGET_NAME) && reason.contains("绝不卸载"),
        "{reason}"
    );
    assert!(reason.contains("9.9.9.9"), "跳过理由要带实读原文：{reason}");
}

/// 靶子常量撞上红线包 = 测试自己写错了，开场自检必须拦得住。
#[test]
fn target_constants_never_point_at_store_redlines() {
    for name in REDLINES {
        assert_ne!(name, TARGET_NAME, "靶子撞上红线包名");
        assert_ne!(name, TARGET_FAMILY, "靶子 Family 撞上红线包");
        assert_ne!(name, TARGET_PUBLISHER, "靶子 Publisher 撞上红线包");
    }
    assert!(
        TARGET_FAMILY.starts_with(&format!("{TARGET_NAME}_")),
        "Family 必须是靶子包名的家族名"
    );
}

/// 清单是外部输入：非白名单字符的包名绝不进 PowerShell 探针（卸载/安装入参同理）。
#[test]
fn foreign_package_names_are_refused_by_the_probe_allowlist() {
    assert!(safe_pkg_name(DEP_VCLIBS));
    assert!(safe_pkg_name(TARGET_NAME));
    for bad in [
        "A'; Remove-AppxPackage *; #",
        "a b",
        "a|b",
        "a$b",
        "a'",
        "a\"",
    ] {
        assert!(!safe_pkg_name(bad), "必须拒掉：{bad:?}");
    }
}

/// 清单解析取到的必须是 MainBundle 的身份与下载地址，不能抓到 UpdateSettings 或
/// 依赖项（抓错 = 部署错文件或回查错身份）。
#[test]
fn appinstaller_parses_to_the_main_bundle_not_a_dependency() {
    let bundle = element(FIXTURE_APPINSTALLER, "MainBundle").expect("清单里必须有 MainBundle");
    assert_eq!(attr(bundle, "Name").as_deref(), Some(TARGET_NAME));
    assert_eq!(attr(bundle, "Version").as_deref(), Some("2.3.0.20"));
    assert_eq!(
        attr(bundle, "Publisher").as_deref(),
        Some(TARGET_PUBLISHER),
        "Publisher 含逗号与空格，不能被属性切分截断"
    );
    assert_eq!(
        attr(bundle, "Uri").as_deref(),
        Some("https://install.eartrumpet.app/master/EarTrumpet.Package_2.3.0.20_x86.appxbundle")
    );

    let deps = block(FIXTURE_APPINSTALLER, "Dependencies").expect("清单里有 Dependencies 块");
    assert!(
        !deps.contains("UpdateSettings"),
        "块边界不能吃过下一个兄弟元素"
    );
    assert!(deps.contains("<Package Name=\"Microsoft.VCLibs"));
    assert_eq!(attr(deps, "ProcessorArchitecture").as_deref(), Some("x86"));
    assert!(element(FIXTURE_APPINSTALLER, "MainBundle")
        .unwrap()
        .contains("MainBundle"));
}

/// 依赖下限比较走的是数字位，不是字典序（14.0.33728 必须 ≥ 14.0.30704，
/// 而字典序里 "3" < "3"… 一旦位数不同就会误判成缺依赖）。
#[test]
fn dependency_version_floor_compares_numerically() {
    assert_eq!(version_ge("14.0.33728.0", "14.0.30704.0"), Some(true));
    assert_eq!(version_ge("14.0.30704.0", "14.0.30704.0"), Some(true));
    assert_eq!(version_ge("14.0.9000.0", "14.0.30704.0"), Some(false));
    assert_eq!(version_ge("2.3.0.20", "2.3.0"), Some(true));
    assert_eq!(version_ge("garbage", "14.0.30704.0"), None);
}
