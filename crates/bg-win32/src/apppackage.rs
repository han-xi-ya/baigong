//! Windows 应用包（MSIX/Appx）当前用户注册管理通道 —— nanazip 包渠道的地基。
//!
//! 形态（TASKS-NANAZIP §1/§4，事实源 `history://NanaZipFacts` §2/§4/§8）：
//! 零解包落位、零进程托管。每次包操作 = 一次性 PowerShell 5.1 子进程
//! （System32 固定路径、`-EncodedCommand` UTF-16LE Base64 脚本、JSON over stdin、
//! `ProtocolVersion` + `RequestID` 双匹配），**单次子进程内完成「校验 + 执行 + 回查」**
//! —— 每次 PS 冷启 ~1.4s、完整往返 ~1.8s，能并进同一脚本分支的校验绝不拆多次调用
//! （hanxi `docs/TROUBLESHOOTING.md:475`，下称「冷启纪律」）。
//!
//! 全程当前用户，**不需要提权**（无 `-AllUsers`、无 `RunAs`——
//! hanxi `internal/platform/windows/apppackage.go:83-164`）。
//!
//! 信任根 = GitHub digest + 清单身份 + Windows 部署栈裁决；
//! **绝不自实现 MSIX 签名校验**（Azure 短时效证书 + RFC3161 时间戳会误杀合法包，
//! hanxi `docs/TROUBLESHOOTING.md:473`）。
//!
//! 真机验证纪律（TASKS-NANAZIP §0）：本模块的单元测试一律纯本地
//! （脚本字符串构造 / Base64 / 参数拒绝面 / HResult 映射 / JSON 帧 / 身份比对），
//! 不起 powershell、不动系统包；真机用例只允许 `#[ignore]` 且需机主点头。
//!
//! 2026-12-06 包渠道开工新增（**只读数据面,零行为变更**）：`Package.signature_kind`
//! 与脚本 `Convert-Package` 的 `signatureKind` 一行。为什么进得来：本任务的安全闸
//! （「商店版一律不代卸/不覆写」）必须有渠道判据，而 §9.3/§10 实测系统侧只有
//! `SignatureKind` 这一条真判据；它只是把快照里**已有**的字段多读一个,
//! 命令构造、参数校验、错误分类、超时谱、槽位互斥**一字未动**。

#[cfg(windows)]
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// 协议常量（逐项出处）
// ---------------------------------------------------------------------------

/// 协议版本；Rust 侧与脚本侧都硬校验，双匹配之一（hanxi `apppackage.go:22`、
/// `apppackage_script.go:135`）。
pub const PROTOCOL_VERSION: u32 = 1;

/// 子进程 stdout/stderr 各自的读取上限（hanxi `apppackage.go:23` appPackageOutputLimit = 1MiB）。
pub const OUTPUT_LIMIT: usize = 1 << 20;

/// 错误明细里 stderr 的截断长度（hanxi `apppackage.go` run()：`len(detail) > 800`）。
const STDERR_DETAIL_LIMIT: usize = 800;

/// CREATE_NO_WINDOW（hanxi `apppackage.go:24`）。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 请求 ID 前缀（hanxi `apppackage.go` run()：`fmt.Sprintf("hanxi-%d", ...)`；
/// 百工改名，值语义不变——仅用于响应归属复核）。
const REQUEST_ID_PREFIX: &str = "baigong-";

/// 轮询子进程退出 / 取消标志的间隔。hanxi 用 ctx 由 exec 原生 kill；
/// 百工新增：std 无带超时的 wait，用 try_wait 轮询 + child.kill() 等价实现
/// 取消通道与超时谱（子进程被杀即断整个 PS 进程内的部署调用）。
#[cfg(windows)]
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// 超时谱（hanxi `nanazip/service.go:71,195,281,332`，TASKS-NANAZIP §2/§4）：
/// 快照查询 20s / 激活 30s / 安装 15min / 卸载 10min。
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(20);
pub const ACTIVATE_TIMEOUT: Duration = Duration::from_secs(30);
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(15 * 60);
pub const UNINSTALL_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// 包操作类型；`as_str` 与脚本 switch 分支字面一致（hanxi `apppackage_script.go:132-190`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Query,
    Install,
    Uninstall,
    Activate,
}

impl Op {
    pub const fn as_str(self) -> &'static str {
        match self {
            Op::Query => "query",
            Op::Install => "install",
            Op::Uninstall => "uninstall",
            Op::Activate => "activate",
        }
    }

    pub const fn timeout(self) -> Duration {
        match self {
            Op::Query => QUERY_TIMEOUT,
            Op::Activate => ACTIVATE_TIMEOUT,
            Op::Install => INSTALL_TIMEOUT,
            Op::Uninstall => UNINSTALL_TIMEOUT,
        }
    }
}

// ---------------------------------------------------------------------------
// 数据模型（hanxi `internal/platform/apppackage/api.go:11-38` 1:1 平移）
// ---------------------------------------------------------------------------

/// 包稳定身份四元组。NanaZip 取值钉死（TASKS-NANAZIP §2，出处
/// `nanazip/models.go:5-10` + `version/bundle.go:135-177`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Identity {
    pub name: String,
    pub family: String,
    pub publisher: String,
    pub app_id: String,
}

impl Identity {
    /// NanaZip 身份常量（TASKS-NANAZIP §2 表：`40174MouriNaruto.NanaZip` /
    /// Family `..._gnj4mf6z9tkrc` / Publisher `CN=E310A153-...`（证书指纹钉死，
    /// 换签名即换身份）/ AppID `NanaZip.Modern`）。
    pub fn nanazip() -> Self {
        Self {
            name: "40174MouriNaruto.NanaZip".into(),
            family: "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc".into(),
            publisher: "CN=E310A153-74A9-4D81-800B-857A8D58408A".into(),
            app_id: "NanaZip.Modern".into(),
        }
    }
}

/// 当前用户注册快照（脚本 Convert-Package 的字段镜像，
/// hanxi `apppackage_script.go:27-42`、`api.go:18-29`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Package {
    pub name: String,
    pub family: String,
    pub publisher: String,
    pub version: String,
    pub package_full_name: String,
    pub architecture: String,
    pub install_location: String,
    pub status: String,
    /// **签名种类**(`Get-AppxPackage` 的 `SignatureKind`):渠道归属唯一可用的系统侧字段。
    ///
    /// 百工新增(2026-12-06,机主批准包渠道开工):TASKS-NANAZIP §9.3/§10 实测
    /// `InstallLocation`/`PackageFamilyName`/包目录结构/`Status|IsBundle|Architecture`
    /// **全部分不出**商店装与下包装,`winget list` 的 Source 列是**假信号**(D40 明令禁止
    /// 当渠道判据);唯一真判据就是这条 `SignatureKind`——机主机器上
    /// `40174MouriNaruto.NanaZip` 7.0.1882.0 与 TranslucentTB 实测均为 `Store`。
    ///
    /// 取值口径:字符串原文(`Store` / `Developer` / `Microsoft` / …),
    /// 枚举在 PS 侧 `[string]` 化。**空串 = 没读到**(旧脚本回包、字段缺失、
    /// 序列化丢字段),消费方**不许**把空当"不是商店版",只能当"渠道未知"。
    pub signature_kind: String,
    pub is_framework: bool,
    pub is_resource_package: bool,
}

impl Package {
    /// 微软商店签名的字面值(`PackageSignatureKind.Store`)。
    /// 大小写按 PS 原文,比较一律走下面三个谓词的忽略大小写档。
    pub const SIGNATURE_STORE: &'static str = "Store";
    /// 直装 / sideload 签名的字面值(`PackageSignatureKind.Developer`)。
    ///
    /// **2026-12-06 真机取证钉死的取值谱**(`RealPackageGate`,机主在场):
    /// | 包 | SignatureKind |
    /// |---|---|
    /// | 直装 sideload 包(EarTrumpet 2.3.0.20,自己下的 appxbundle) | `Developer` |
    /// | 商店包(NanaZip 7.0.1882.0、TranslucentTB 2026.4.0.0) | `Store` |
    ///
    /// ⇒ **只有 `Developer` 是"百工自己装得进来的形状"**,其余值(含 `Pseudo`/
    /// `Microsoft`/空)一律按"渠道未知"拒手,不许当 Developer 放行。
    pub const SIGNATURE_SIDELOAD: &'static str = "Developer";

    /// **商店版判据**:安全闸的拒卸/拒覆写条件之一(TASKS-NANAZIP §8.2 第 5 项红线)。
    pub fn is_store_signature(&self) -> bool {
        self.signature_kind
            .eq_ignore_ascii_case(Self::SIGNATURE_STORE)
    }

    /// **直装判据**(白名单唯一放行档):见 [`Package::SIGNATURE_SIDELOAD`] 的实测谱。
    pub fn is_sideload_signature(&self) -> bool {
        self.signature_kind
            .eq_ignore_ascii_case(Self::SIGNATURE_SIDELOAD)
    }

    /// 渠道是否**未知**:空串/纯空白都算未知。未知不等于"可以放心动手"——
    /// 商店版漏判的代价是卸掉机主日用的那个包,所以消费方对 `is_store_signature()`
    /// 与"非 Developer"两档都要拒手(宁拒不猜,与档案 #32 同一条)。
    pub fn signature_kind_unknown(&self) -> bool {
        self.signature_kind.trim().is_empty()
    }

    /// 身份三元组全等比对（区分大小写——脚本侧用 `-ceq`，
    /// hanxi `apppackage_script.go:46-49`）。framework/资源包已由脚本过滤，
    /// 此处是 Rust 侧第二道闸。
    pub fn matches_identity(&self, identity: &Identity) -> bool {
        self.name == identity.name
            && self.family == identity.family
            && self.publisher == identity.publisher
            && !self.is_framework
            && !self.is_resource_package
    }
}

/// 安装入参（对应 hanxi `api.go:31-39` InstallOptions）。
/// `Dependencies`（`-DependencyPath`）通道在脚本侧保留字段位但未接线
/// ——NanaZip bundle 免外置依赖直装（TASKS-NANAZIP §4.12，
/// 实证 `nanazip/service.go:302` 只传四项）。
#[derive(Debug, Clone)]
pub struct InstallOptions<'a> {
    /// 缓存里的 msixbundle 原包绝对路径（必须是 .msixbundle/.appxbundle）。
    pub package_path: &'a str,
    /// 期望身份（装后回查全等才算成功）。
    pub expected: &'a Identity,
    /// 期望版本；空串 = 不校验版本。成功判定唯一可靠信号 = 装后回查版本全等
    /// （TASKS-NANAZIP §4.3，`service.go:304-315`）。
    ///
    /// **必须是包注册形制（四段 `a.b.c.d`）**：本通道两处比较（脚本侧 `-cne`、
    /// Rust 侧 `!=`）刻意保持**区分大小写的字符串全等**，不做归一、不做前缀匹配 ——
    /// 归一是**取数**问题，不是判据问题：调用方（引擎 `PackageCache::plan_install`
    /// → `bg_artifact::msix::package_version`）负责把上游 tag 补齐成包形制再传进来
    /// （translucenttb 的 tag `2026.4` → 期望 `2026.4.0.0`，hanxi `service.go` InstallMsix
    /// 传 `version + ".0.0"` 同一条口径）。这里若改成宽松比较，"装了别的版本"
    /// 与"装成了目标版"就会在屏上混成一句话（档案 #32）。
    pub expected_version: &'a str,
    /// 降级需显式置真（映射 `-ForceUpdateFromAnyVersion`，
    /// `apppackage_script.go:148-150`），且受理闸在脚本部署前复查询里执行。
    pub allow_downgrade: bool,
}

/// 卸载结果——「真卸载」与「本来就没装」分开回报（百工新增：卸载 ≠ 删缓存、
/// 状态要诚实是 TASKS-NANAZIP §5 的产品纪律；hanxi 在 Go service 层用
/// 预查询区分 `service.go:167-186`，百工并进同一脚本分支返回标志位，省一次
/// ~1.8s 往返，见冷启纪律）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UninstallOutcome {
    Removed,
    AlreadyUninstalled,
}

// ---------------------------------------------------------------------------
// 帧编解码（JSON over stdin / JSON over stdout）
// ---------------------------------------------------------------------------

/// 请求帧。字段名与脚本读取面一致（camelCase，
/// hanxi `apppackage.go:26-37`）。仅序列化方向（借用的 `&Identity` 不可反序列化）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestFrame<'a> {
    pub protocol_version: u32,
    pub request_id: String,
    pub operation: &'a str,
    pub identity: &'a Identity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_path: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_full_name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_version: Option<&'a str>,
    pub allow_downgrade: bool,
}

impl<'a> RequestFrame<'a> {
    pub fn new(operation: &'a str, identity: &'a Identity) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            request_id: String::new(),
            operation,
            identity,
            package_path: None,
            package_full_name: None,
            expected_version: None,
            allow_downgrade: false,
        }
    }
}

/// 脚本 result 载荷（`package` + 百工新增 `alreadyUninstalled` 标志）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScriptResult {
    pub package: Option<Package>,
    pub already_uninstalled: bool,
}

/// 脚本侧结构化错误（hanxi `apppackage.go:52-60` appPackageScriptError）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScriptError {
    pub code: String,
    pub message: String,
    pub detail: String,
    pub hresult: String,
    pub category: String,
    #[serde(rename = "fullyQualifiedErrorId")]
    pub fqid: String,
    pub retryable: bool,
}

/// 响应帧。仅当 `protocolVersion` + `requestId` 双匹配才信任（hanxi
/// `apppackage.go` run()：防其他 stdout 输出混入误判成功）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Response {
    pub protocol_version: u32,
    pub request_id: String,
    pub ok: bool,
    pub result: Option<ScriptResult>,
    pub error: Option<ScriptError>,
}

/// 序列化请求帧（诊断与单测用；正常路径由 execute 内部完成）。
pub fn request_json(frame: &RequestFrame<'_>) -> Result<Vec<u8>, AppPackageError> {
    serde_json::to_vec(frame).map_err(|e| AppPackageError::protocol("生成包管理请求失败", e))
}

/// 解析并信任校验响应。hanxi `apppackage.go` run() 1:1：
/// BOM 剥离（脚本以 UTF-8 写裸流，防御 BOM）→ 解析 → 协议版本与请求 ID
/// 双匹配 → `ok=false` 走脚本错误映射；不匹配时区分取消/超时（Cancelled，
/// 可重试）与协议错乱（Protocol，带 exit/json/stderr 明细，stderr 截 800）。
pub fn decode_response(
    stdout: &[u8],
    request_id: &str,
    cancelled: bool,
    timed_out: bool,
    stderr: &[u8],
    exit: Option<i32>,
) -> Result<Response, AppPackageError> {
    let mut text = String::from_utf8_lossy(stdout).into_owned();
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    if let Ok(resp) = serde_json::from_str::<Response>(text.trim()) {
        if resp.protocol_version == PROTOCOL_VERSION && resp.request_id == request_id {
            if resp.ok {
                return Ok(resp);
            }
            return Err(from_script(resp.error));
        }
    }
    if cancelled {
        return Err(AppPackageError::Cancelled {
            detail: "包操作已取消（子进程已终止）".into(),
            timeout: false,
        });
    }
    if timed_out {
        return Err(AppPackageError::Cancelled {
            detail: "包操作超时（子进程已终止）".into(),
            timeout: true,
        });
    }
    let mut detail = String::new();
    detail.push_str(&format!("exit={exit:?}, json 解析/信任失败, stderr="));
    detail.push_str(&truncate_chars(
        String::from_utf8_lossy(stderr).trim(),
        STDERR_DETAIL_LIMIT,
    ));
    Err(AppPackageError::Protocol {
        message: "Windows 包管理协议响应无效".into(),
        detail,
    })
}

fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

// ---------------------------------------------------------------------------
// PowerShell 脚本（一次性子进程执行的固定脚本）
// ---------------------------------------------------------------------------

/// 固定脚本原文。骨架逐字对齐 hanxi `internal/platform/windows/apppackage_script.go`
/// （:6-214），差异（细节注释内嵌脚本）：
///
/// 1. **删除 `queryallusers` 分支与 `Find-ExactPackageAllUsers`**
///    （hanxi `apppackage_script.go:59-77,118-122`）—— translucenttb 孤儿数据闸的
///    可选能力，nanazip 模块不消费（取证 §2），百工包渠道任务面没有它，按
///    「删除死重」不移植；将来做残留清理另案。
/// 2. **install 分支新增部署前竞态复查询**（降级闸前置到脚本内）——hanxi 把
///    该闸放在 Go service 层、走独立 Query 往返（`service.go:285-297`），百工按
///    冷启纪律并进同一子进程（TASKS-NANAZIP §4.6+§4.10，任务书「部署前竞态复查
///    询」为硬要求）。拦截形态：目标版本 < 已注册版本且未 allowDowngrade →
///    抛 `APP_PACKAGE_DOWNGRADE_BLOCKED`；版本解析失败则交由部署栈裁决。
/// 3. **uninstall 分支新增回查**——TASKS-NANAZIP §4.4 要求「回查仍在册即失败」，
///    hanxi 脚本没有这一步（由 service 层再发一次 Query 承担，`service.go:318-348`）；
///    百工并入同一脚本分支。同时返回 `alreadyUninstalled` 标志承载「未装幂等」
///    （hanxi 在 Go 层用预查询区分，同样多花一次往返）。
/// 4. **PackageFullName 不匹配改用带 FullyQualifiedErrorId 的结构化抛出** →
///    `APP_PACKAGE_IDENTITY_MISMATCH`（hanxi errors.go:12 有该码但脚本用裸 throw，
///    落到 DEPLOYMENT_FAILED；百工让分类稳定不随文案漂移）。
///
/// 不可动的硬点（在册踩坑）：
/// - HResult 取十六进制必须 `'0x' + $exception.HResult.ToString('X8')`：
///   PS 5.1 里 `[uint32]$exception.HResult` 对负值直接溢出抛异常，错误通道自毁，
///   错误响应从未送达（hanxi `TROUBLESHOOTING.md:474`、脚本注释
///   `apppackage_script.go:79-84`）；十六进制字面量 `-band` 也不可靠。
/// - 部署成功判定唯一可靠信号 = 装后回查 + 版本 `-cne` 全等（`service.go:304-315`）。
/// - 激活走 `explorer.exe shell:AppsFolder\<Family>!<AppID>`，AppID 含
///   `!` `\` `/` `\r` `\n` 即拒（注入面，`apppackage.go:155-164`）。
pub const POWERSHELL_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$InformationPreference = 'SilentlyContinue'
$VerbosePreference = 'SilentlyContinue'
$DebugPreference = 'SilentlyContinue'
$WarningPreference = 'SilentlyContinue'

function Read-Request {
    $inputStream = [Console]::OpenStandardInput()
    $memory = New-Object System.IO.MemoryStream
    $inputStream.CopyTo($memory)
    $json = [Text.Encoding]::UTF8.GetString($memory.ToArray())
    return ($json | ConvertFrom-Json)
}

function Write-Response($response) {
    $json = $response | ConvertTo-Json -Compress -Depth 8
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    $output = [Console]::OpenStandardOutput()
    $output.Write($bytes, 0, $bytes.Length)
    $output.Flush()
}

function Convert-Package($package) {
    if ($null -eq $package) { return $null }
    return [ordered]@{
        name = [string]$package.Name
        family = [string]$package.PackageFamilyName
        publisher = [string]$package.Publisher
        version = [string]$package.Version
        packageFullName = [string]$package.PackageFullName
        architecture = [string]$package.Architecture
        installLocation = [string]$package.InstallLocation
        status = [string]$package.Status
        # 渠道判据(百工新增 2026-12-06):商店版与下包装在 InstallLocation/PFN 上同形,
        # 只有这条分得开(TASKS-NANAZIP §9.3/§10、D40);安全闸「商店版不代卸/不覆写」读它。
        signatureKind = [string]$package.SignatureKind
        isFramework = [bool]$package.IsFramework
        isResourcePackage = [bool]$package.IsResourcePackage
    }
}

# 按身份精确重查：-ceq 区分大小写、排除 framework/资源包、多匹配即抛歧义
# （hanxi apppackage_script.go:44-57）。
function Find-ExactPackage($identity) {
    $matches = @(Get-AppxPackage -Name ([string]$identity.name) | Where-Object {
        $_.Name -ceq [string]$identity.name -and
        $_.PackageFamilyName -ceq [string]$identity.family -and
        $_.Publisher -ceq [string]$identity.publisher -and
        -not $_.IsFramework -and
        -not $_.IsResourcePackage
    })
    if ($matches.Count -gt 1) {
        throw [System.InvalidOperationException]::new('发现多个匹配的当前用户应用包')
    }
    if ($matches.Count -eq 0) { return $null }
    return $matches[0]
}

function New-FqIdError($message, $fqid, $category) {
    return [System.Management.Automation.ErrorRecord]::new(
        [System.InvalidOperationException]::new($message),
        $fqid,
        $category,
        $null)
}

function New-ScriptError($record) {
    $exception = $record.Exception
    $hresult = ''
    if ($null -ne $exception) {
        # PS 5.1 硬坑：.NET HResult 是有符号 int32；按无符号 32 位强转对负值
        # 会溢出抛异常、令错误通道自毁；按位与十六进制字面量的写法也不可靠。
        # Int32.ToString('X8') 按位格式化为 8 位十六进制（0x80131509），
        # 两种 PS 版本行为一致。
        # 出处：hanxi TROUBLESHOOTING.md:474、apppackage_script.go:79-84。
        $hresult = '0x' + $exception.HResult.ToString('X8')
    }
    $fqid = [string]$record.FullyQualifiedErrorId
    $message = [string]$exception.Message
    $code = 'APP_PACKAGE_DEPLOYMENT_FAILED'
    $friendly = 'Windows 包操作失败'
    $retryable = $false

    switch -Regex ($hresult + ' ' + $fqid) {
        'APP_PACKAGE_NOT_INSTALLED' { $code = 'APP_PACKAGE_NOT_INSTALLED'; $friendly = '应用包尚未安装'; break }
        'APP_PACKAGE_IDENTITY_MISMATCH' { $code = 'APP_PACKAGE_IDENTITY_MISMATCH'; $friendly = '待卸载包与当前注册包不匹配'; break }
        'APP_PACKAGE_DOWNGRADE_BLOCKED' { $code = 'APP_PACKAGE_DOWNGRADE_BLOCKED'; $friendly = '目标版本低于已注册版本，降级需显式确认'; break }
        '80070005|AccessDenied' { $code = 'APP_PACKAGE_ACCESS_DENIED'; $friendly = 'Windows 拒绝了当前用户包操作'; break }
        '80073D02|DeploymentError.*in use' { $code = 'APP_PACKAGE_IN_USE'; $friendly = '目标应用或相关资源正在使用中'; $retryable = $true; break }
        '80073CF3' { $code = 'APP_PACKAGE_DEPENDENCY_MISSING'; $friendly = '应用包依赖或兼容性检查失败'; break }
        '800B0100|800B0101|800B0109|80096010' { $code = 'APP_PACKAGE_SIGNATURE_INVALID'; $friendly = '应用包签名验证失败（证书过期或不可信）'; break }
        '800704C7|OperationStopped' { $code = 'APP_PACKAGE_CANCELLED'; $friendly = '包操作已取消'; $retryable = $true; break }
    }

    return [ordered]@{
        code = $code
        message = $friendly
        detail = $message
        hresult = $hresult
        category = [string]$record.CategoryInfo.Category
        fullyQualifiedErrorId = $fqid
        retryable = $retryable
    }
}

$request = $null
try {
    $request = Read-Request
    if ([int]$request.protocolVersion -ne 1) { throw '不支持的协议版本' }
    if ([string]::IsNullOrWhiteSpace([string]$request.requestId)) { throw '缺少请求标识' }

    $result = $null
    switch ([string]$request.operation) {
        'query' {
            $package = Find-ExactPackage $request.identity
            $result = [ordered]@{ package = Convert-Package $package }
        }
        'install' {
            $path = [string]$request.packagePath
            $extension = [IO.Path]::GetExtension($path).ToLowerInvariant()
            if (-not [IO.Path]::IsPathRooted($path) -or @('.msixbundle', '.appxbundle') -notcontains $extension) {
                throw '安装包路径必须是绝对 MSIXBundle/AppxBundle 文件'
            }
            # 部署前竞态复查询（TASKS-NANAZIP §4.6，百工并入本分支，hanxi 为
            # service 层独立 Query：service.go:291-297）——外部可能已抢先升级；
            # 目标低于当前且未显式允许降级即拒。版本解析不动则交部署栈裁决。
            if (-not [string]::IsNullOrWhiteSpace([string]$request.expectedVersion) -and -not [bool]$request.allowDowngrade) {
                $existing = Find-ExactPackage $request.identity
                if ($null -ne $existing) {
                    $current = New-Object Version -ArgumentList 0, 0, 0, 0
                    $target = New-Object Version -ArgumentList 0, 0, 0, 0
                    $currentOk = [version]::TryParse([string]$existing.Version, [ref]$current)
                    $targetOk = [version]::TryParse([string]$request.expectedVersion, [ref]$target)
                    if ($currentOk -and $targetOk -and ($current -gt $target)) {
                        throw (New-FqIdError ('当前已注册版本 ' + [string]$existing.Version + ' 高于目标版本 ' + [string]$request.expectedVersion + '，降级需显式确认') 'APP_PACKAGE_DOWNGRADE_BLOCKED' ([System.Management.Automation.ErrorCategory]::InvalidOperation))
                    }
                }
            }
            $parameters = @{
                Path = $path
                DeferRegistrationWhenPackagesAreInUse = $true
                ErrorAction = 'Stop'
            }
            $dependencies = @($request.dependencies)
            if ($dependencies.Count -gt 0 -and -not [string]::IsNullOrWhiteSpace([string]$dependencies[0])) {
                $parameters.DependencyPath = $dependencies
            }
            if ([bool]$request.allowDowngrade) {
                $parameters.ForceUpdateFromAnyVersion = $true
            }
            Add-AppxPackage @parameters
            $package = Find-ExactPackage $request.identity
            if ($null -eq $package) { throw '部署完成后未找到目标应用包' }
            # 回查版本 = 区分大小写字符串全等（-cne，不归一、不前缀匹配）。
            # expectedVersion 由调用方按**包注册形制**（四段）传进来：上游 tag 若是
            # 两段年份号（translucenttb `2026.4`），补 `.0.0` 是引擎
            # `bg_artifact::msix::package_version` 的活（hanxi service.go 同一条口径），
            # 不是把这条闸改松的活——这条闸是"装成了哪一版"的唯一可靠信号。
            if (-not [string]::IsNullOrWhiteSpace([string]$request.expectedVersion) -and [string]$package.Version -cne [string]$request.expectedVersion) {
                throw ('部署后的版本不匹配：' + [string]$package.Version)
            }
            $result = [ordered]@{ package = Convert-Package $package }
        }
        'uninstall' {
            $package = Find-ExactPackage $request.identity
            $alreadyUninstalled = $true
            if ($null -ne $package) {
                if ([string]$package.PackageFullName -cne [string]$request.packageFullName) {
                    throw (New-FqIdError '待卸载包与当前注册包不匹配' 'APP_PACKAGE_IDENTITY_MISMATCH' ([System.Management.Automation.ErrorCategory]::InvalidOperation))
                }
                $alreadyUninstalled = $false
                Remove-AppxPackage -Package ([string]$request.packageFullName) -ErrorAction Stop
                # 卸载回查（TASKS-NANAZIP §4.4「回查仍在册即失败」；hanxi 脚本无
                # 此步、由 service 层再发 Query：service.go:318-348。冷启纪律：并进
                # 同一分支）。Remove 报成功但注册仍在 = 部署栈状态可疑，显性上抛。
                $residual = Find-ExactPackage $request.identity
                if ($null -ne $residual) {
                    throw '卸载完成后目标应用包仍在册'
                }
            }
            $result = [ordered]@{ package = $null; alreadyUninstalled = $alreadyUninstalled }
        }
        'activate' {
            $package = Find-ExactPackage $request.identity
            if ($null -eq $package) {
                $record = [System.Management.Automation.ErrorRecord]::new(
                    [System.InvalidOperationException]::new('应用包尚未安装，无法激活'),
                    'APP_PACKAGE_NOT_INSTALLED',
                    [System.Management.Automation.ErrorCategory]::ObjectNotFound,
                    $null)
                throw $record
            }
            $appId = [string]$request.identity.appId
            if ([string]::IsNullOrWhiteSpace($appId) -or $appId.Contains('!') -or $appId.Contains('\') -or $appId.Contains('/')) {
                throw '应用标识无效'
            }
            $aumid = [string]$request.identity.family + '!' + $appId
            $startInfo = New-Object System.Diagnostics.ProcessStartInfo
            $startInfo.FileName = 'explorer.exe'
            $startInfo.Arguments = 'shell:AppsFolder\' + $aumid
            $startInfo.UseShellExecute = $true
            [System.Diagnostics.Process]::Start($startInfo) | Out-Null
            $result = [ordered]@{ package = Convert-Package $package }
        }
        default { throw '不支持的包管理操作' }
    }

    Write-Response ([ordered]@{
        protocolVersion = 1
        requestId = [string]$request.requestId
        ok = $true
        result = $result
        error = $null
    })
    exit 0
}
catch {
    $requestId = ''
    if ($null -ne $request) { $requestId = [string]$request.requestId }
    Write-Response ([ordered]@{
        protocolVersion = 1
        requestId = $requestId
        ok = $false
        result = $null
        error = New-ScriptError $_
    })
    exit 0
}
"#;

/// 脚本的 `-EncodedCommand` 形态：UTF-16LE 字节 → 标准字母表 Base64（无换行）。
/// hanxi `apppackage.go` encodedAppPackageScript()（`utf16.Encode` + `base64.StdEncoding`）。
/// 非 ASCII（含中文文案与 emoji 面）由 `encode_utf16` 正确产出代理对，
/// 与 hanxi 的 rune→UTF-16 编码逐字节等价。
pub fn encoded_script() -> &'static str {
    static ENCODED: LazyLock<String> = LazyLock::new(|| base64_encode(&utf16le(POWERSHELL_SCRIPT)));
    ENCODED.as_str()
}

fn utf16le(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut bytes = Vec::with_capacity(units.len() * 2);
    for u in units {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes
}

/// 标准 Base64（含 `=` 填充），等价 hanxi 的 `base64.StdEncoding`。
/// 百工不引 base64 crate（bg-win32 依赖面最小化；算法 ~20 行且可单测）。
pub fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// 系统 Windows PowerShell 5.1 固定路径：`%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`。
/// 不用 PATH 查找、不用 pwsh（Windows 自带 5.1 必在；hanxi `apppackage.go`
/// windowsPowerShellPath()：`filepath.Join(SystemRoot(), "System32", ...)`）。
pub fn powershell_path() -> String {
    let mut root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    while root.ends_with('\\') || root.ends_with('/') {
        root.pop();
    }
    format!("{root}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")
}

// ---------------------------------------------------------------------------
// 参数硬校验（Rust 侧第一道；脚本侧第二道，双验=任务书 §4.2）
// ---------------------------------------------------------------------------

pub fn validate_identity(identity: &Identity) -> Result<(), AppPackageError> {
    // hanxi apppackage.go:213-222 validateIdentity：三元组非空白 + 拒通配/换行。
    if identity.name.trim().is_empty()
        || identity.family.trim().is_empty()
        || identity.publisher.trim().is_empty()
    {
        return Err(AppPackageError::protocol_raw("应用包身份不完整"));
    }
    for value in [&identity.name, &identity.family, &identity.publisher] {
        if value.contains(['*', '?', '\r', '\n']) {
            return Err(AppPackageError::protocol_raw("应用包身份包含非法字符"));
        }
    }
    Ok(())
}

/// `-Path` 只认 `.msixbundle`/`.appxbundle` **绝对路径**（任务书 §4.2）。
/// hanxi 对照（apppackage.go:224-238 validatePackagePath）：
/// - hanxi 用 `filepath.Abs` 把相对路径放宽为「相对 cwd 解析后再验」；百工按
///   任务书收紧为直接拒绝相对路径（机主缓存目录给的都是绝对路径，放宽无正当用例）。
/// - 普通文件存在性校验保留（防把目录/句柄路径喂给部署栈）。
/// - 不解包、更不把内层 `.msix` 喂给本通道（取证 §9.4：通道校验会直接拒死，
///   且丢 bundle 的架构择优语义）。
pub fn validate_package_path(path: &str) -> Result<String, AppPackageError> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(AppPackageError::protocol_raw(
            "安装包路径必须是绝对 MSIXBundle/AppxBundle 文件",
        ));
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if ext != "msixbundle" && ext != "appxbundle" {
        return Err(AppPackageError::protocol_raw(
            "仅允许安装 MSIXBundle/AppxBundle 包",
        ));
    }
    match std::fs::metadata(p) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => {
            return Err(AppPackageError::protocol_raw(
                "安装包文件不存在或不是普通文件",
            ))
        }
        Err(e) => {
            return Err(AppPackageError::protocol(
                "安装包文件不存在或不是普通文件",
                e,
            ));
        }
    }
    Ok(p.display().to_string())
}

/// 卸载入参防注入（hanxi apppackage.go:150-152：拒空白与 `*?\r\n`；
/// 与 identity 的一致性由脚本按身份精确重查裁决）。
pub fn validate_package_full_name(name: &str) -> Result<(), AppPackageError> {
    if name.trim().is_empty() || name.contains(['*', '?', '\r', '\n']) {
        return Err(AppPackageError::protocol_raw("无效的包完整名称"));
    }
    Ok(())
}

/// AppID 注入面（hanxi apppackage.go:158-161：拒空白与 `!\` 换行；hanxi 连 `/`
/// 一起拒——AUMID 语义里没有合法斜杠，任务书未列 `/`，照 hanxi 从严）。
pub fn validate_app_id(app_id: &str) -> Result<(), AppPackageError> {
    if app_id.trim().is_empty() || app_id.contains(['!', '\\', '/', '\r', '\n']) {
        return Err(AppPackageError::protocol_raw("无效的应用标识"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 错误模型（hanxi `internal/platform/apppackage/errors.go:5-21` 码表平移）
// ---------------------------------------------------------------------------

/// HResult 分类结果（TASKS-NANAZIP §4.9 / 任务书 §4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HrKind {
    /// 0x80073D02 —— 占用中，可重试。
    InUse,
    /// 0x80073CF3 —— 依赖或兼容性检查失败。
    Dependency,
    /// 0x800B01xx 族 + 0x80096010 —— 签名验证失败。
    Signature,
    /// 0x80070005 —— 拒绝访问。
    AccessDenied,
    /// 0x800704C7 —— 操作取消，可重试。
    Cancelled,
}

/// 把脚本回传的 HResult 字面量归一为 8 位大写十六进制（无 `0x` 前缀）。
/// 接受 `0x80073D02`、`80073d02`、负十进制 `-2147009278` 三种形态。
/// Rust 侧不碰 PS 的 `[uint32]` 坑，但按位归一逻辑对齐脚本的 `ToString('X8')`。
pub fn normalize_hresult(raw: &str) -> Option<String> {
    let t = raw.trim().to_ascii_uppercase();
    let hex = t.strip_prefix("0X").unwrap_or(&t);
    if hex.len() == 8 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(hex.to_string());
    }
    if let Ok(v) = t.parse::<i64>() {
        // 十进制形态：负 HResult（i32 域）或无符号 32 位域都按位归一。
        if let Ok(wide) = i32::try_from(v) {
            return Some(format!("{:08X}", wide as u32));
        }
        if let Ok(wide) = u32::try_from(v) {
            return Some(format!("{wide:08X}"));
        }
        return None;
    }
    None
}

/// HResult → 分类（出处 hanxi `apppackage_script.go:88-96` 的 switch 正则 +
/// `errors.go:7-20` 码表；0x800B01 前缀化是任务书 §4 的口径，hanxi 脚本只列
/// 800B0100/0101/0109 三点，百工按「0x800B01xx 签名」放宽为整族，另保留 80096010
/// 单点——同属证书时效类）。未命中返回 `None`，调用方归未知带原文。
pub fn classify_hresult(raw: &str) -> Option<HrKind> {
    let h = normalize_hresult(raw)?;
    match h.as_str() {
        "80073D02" => return Some(HrKind::InUse),
        "80073CF3" => return Some(HrKind::Dependency),
        "80070005" => return Some(HrKind::AccessDenied),
        "800704C7" => return Some(HrKind::Cancelled),
        "80096010" => return Some(HrKind::Signature),
        _ => {}
    }
    if h.starts_with("800B01") {
        return Some(HrKind::Signature);
    }
    None
}

/// 通道错误。`code()` 是稳定机器码（不随 PowerShell 输出语言漂移——
/// hanxi `errors.go:4` 的原话纪律），UI/模块层据此分支。
#[derive(Debug, Clone, thiserror::Error)]
pub enum AppPackageError {
    #[error("系统 Windows PowerShell 不可用: {detail}")]
    PowerShellAbsent { detail: String },
    #[error("包管理参数或协议错误: {message}: {detail}")]
    Protocol { message: String, detail: String },
    #[error("应用包尚未安装: {detail}")]
    NotInstalled { detail: String },
    #[error("包身份不匹配: {detail}")]
    IdentityMismatch { detail: String },
    #[error("目标版本低于已注册版本，降级需显式确认: {detail}")]
    DowngradeBlocked { detail: String },
    #[error("目标应用或相关资源正在使用中: {detail}")]
    InUse { detail: String, hresult: String },
    #[error("应用包依赖或兼容性检查失败: {detail}")]
    Dependency { detail: String, hresult: String },
    #[error("应用包签名验证失败（证书过期或不可信）: {detail}")]
    Signature { detail: String, hresult: String },
    #[error("Windows 拒绝了当前用户包操作: {detail}")]
    AccessDenied { detail: String, hresult: String },
    #[error("包操作已取消或超时: {detail}")]
    Cancelled { detail: String, timeout: bool },
    #[error("已有包操作「{op}」在途：同一时刻只允许一个包操作")]
    Busy { op: &'static str },
    #[error("Windows 包操作失败({code}): {message}: {detail}")]
    Deployment {
        code: String,
        message: String,
        detail: String,
        hresult: String,
        retryable: bool,
    },
}

impl AppPackageError {
    fn protocol_raw(message: &str) -> Self {
        Self::Protocol {
            message: message.to_string(),
            detail: String::new(),
        }
    }

    fn protocol<E: std::fmt::Display>(message: &str, cause: E) -> Self {
        Self::Protocol {
            message: message.to_string(),
            detail: cause.to_string(),
        }
    }

    /// 稳定机器码（对齐 hanxi `errors.go:6-17` 常量表）。`Deployment` 桶透传
    /// 脚本回传码原文（如 APP_PACKAGE_VERSION_MISMATCH），其余按变体归桶。
    pub fn code(&self) -> String {
        match self {
            Self::PowerShellAbsent { .. } => "APP_PACKAGE_POWERSHELL_NOT_FOUND".into(),
            Self::Protocol { .. } => "APP_PACKAGE_PROTOCOL_ERROR".into(),
            Self::NotInstalled { .. } => "APP_PACKAGE_NOT_INSTALLED".into(),
            Self::IdentityMismatch { .. } => "APP_PACKAGE_IDENTITY_MISMATCH".into(),
            Self::DowngradeBlocked { .. } => "APP_PACKAGE_DOWNGRADE_BLOCKED".into(),
            Self::InUse { .. } => "APP_PACKAGE_IN_USE".into(),
            Self::Dependency { .. } => "APP_PACKAGE_DEPENDENCY_MISSING".into(),
            Self::Signature { .. } => "APP_PACKAGE_SIGNATURE_INVALID".into(),
            Self::AccessDenied { .. } => "APP_PACKAGE_ACCESS_DENIED".into(),
            Self::Cancelled { .. } => "APP_PACKAGE_CANCELLED".into(),
            Self::Busy { .. } => "APP_PACKAGE_BUSY".into(), // hanxi 未实现（service 层同名单槽位），百工新增显式错误码
            Self::Deployment { code, .. } => code.clone(),
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::InUse { .. } | Self::Cancelled { .. } => true,
            Self::Deployment { retryable, .. } => *retryable,
            _ => false,
        }
    }
}

/// 脚本错误 → Rust 错误：优先按结构化 `code` 分支；code 是兜底值/空值时
/// 再按 HResult 分类；两者都不命中归 `Deployment` 并携带原文（detail/hresult）
/// ——任务书 §4「其余归未知带原文」。对照 hanxi `mapAppPackageError`
/// （apppackage.go:262-277，它只透传 code，不二次分类）。
fn from_script(src: Option<ScriptError>) -> AppPackageError {
    let Some(e) = src else {
        return AppPackageError::protocol_raw("包管理返回了空错误");
    };
    let detail = e.detail.clone();
    let hresult = e.hresult.clone();
    match e.code.as_str() {
        "APP_PACKAGE_NOT_INSTALLED" => return AppPackageError::NotInstalled { detail },
        "APP_PACKAGE_IDENTITY_MISMATCH" => return AppPackageError::IdentityMismatch { detail },
        "APP_PACKAGE_DOWNGRADE_BLOCKED" => return AppPackageError::DowngradeBlocked { detail },
        "APP_PACKAGE_IN_USE" => return AppPackageError::InUse { detail, hresult },
        "APP_PACKAGE_DEPENDENCY_MISSING" => return AppPackageError::Dependency { detail, hresult },
        "APP_PACKAGE_SIGNATURE_INVALID" => return AppPackageError::Signature { detail, hresult },
        "APP_PACKAGE_ACCESS_DENIED" => return AppPackageError::AccessDenied { detail, hresult },
        "APP_PACKAGE_CANCELLED" => {
            return AppPackageError::Cancelled {
                detail,
                timeout: false,
            }
        }
        _ => {}
    }
    if let Some(kind) = classify_hresult(&e.hresult) {
        return match kind {
            HrKind::InUse => AppPackageError::InUse { detail, hresult },
            HrKind::Dependency => AppPackageError::Dependency { detail, hresult },
            HrKind::Signature => AppPackageError::Signature { detail, hresult },
            HrKind::AccessDenied => AppPackageError::AccessDenied { detail, hresult },
            HrKind::Cancelled => AppPackageError::Cancelled {
                detail,
                timeout: false,
            },
        };
    }
    AppPackageError::Deployment {
        code: if e.code.is_empty() {
            "APP_PACKAGE_DEPLOYMENT_FAILED".into()
        } else {
            e.code.clone()
        },
        message: if e.message.is_empty() {
            "Windows 包操作失败".into()
        } else {
            e.message.clone()
        },
        detail,
        hresult,
        retryable: e.retryable,
    }
}

// ---------------------------------------------------------------------------
// 单槽位互斥 + 取消通道
// ---------------------------------------------------------------------------

struct SlotEntry {
    op: &'static str,
    cancel: Arc<AtomicBool>,
}

/// 进程内单槽位：同一时刻只允许一个包操作（TASKS-NANAZIP §4.7，
/// hanxi `service.go:43-49,223-234` operationMu+operation）。
static ACTIVE: Mutex<Option<SlotEntry>> = Mutex::new(None);
static SEQ: AtomicU64 = AtomicU64::new(0);

fn lock_slot() -> std::sync::MutexGuard<'static, Option<SlotEntry>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// 操作租约：持有期占用全局单槽位；Drop 即释放。后台流程（如 bg-modules 的
/// 下载→部署链）可先 `acquire` 持租约贯穿全程（hanxi `service.go:262-275`
/// EnterBackground 租约语义），租约 `cancel()` 即断子进程。
#[derive(Debug)]
pub struct Lease {
    op: Op,
    request_id: String,
    cancel: Arc<AtomicBool>,
}

impl Lease {
    pub fn op(&self) -> Op {
        self.op
    }

    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    /// 取消通道：置标志 → 看门狗 `child.kill()` 终止 PowerShell 子进程
    ///（PS 进程内的 Add-/Remove-AppxPackage 调用随之断）。取消不保证回滚已
    /// 完成的部署——调用方取消后必须重新 `query` 取事实，不许猜。
    pub fn cancel(&self) -> bool {
        let already = self.cancel.swap(true, Ordering::Relaxed);
        !already
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut active = lock_slot();
        if let Some(entry) = active.as_ref() {
            if entry.op == self.op.as_str() && Arc::ptr_eq(&entry.cancel, &self.cancel) {
                *active = None;
            }
        }
    }
}

/// 占用单槽位；冲突即 `Busy`（错误里带在途操作名）。
pub fn acquire(op: Op) -> Result<Lease, AppPackageError> {
    let mut active = lock_slot();
    if let Some(entry) = active.as_ref() {
        return Err(AppPackageError::Busy { op: entry.op });
    }
    let lease = Lease {
        op,
        request_id: format!(
            "{}{}",
            REQUEST_ID_PREFIX,
            SEQ.fetch_add(1, Ordering::Relaxed) + 1
        ),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    *active = Some(SlotEntry {
        op: lease.op.as_str(),
        cancel: lease.cancel.clone(),
    });
    Ok(lease)
}

/// 取消当前在途的包操作（若有）。返回是否真取消到了一笔。
pub fn cancel_active() -> bool {
    let active = lock_slot();
    match active.as_ref() {
        Some(entry) => {
            entry.cancel.store(true, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

// ---------------------------------------------------------------------------
// 通道
// ---------------------------------------------------------------------------

/// 包管理通道入口。无内部状态——槽位互斥与请求序列都是进程级全局
///（保证不同 `AppPackageChannel` 实例之间也互斥，与 hanxi 的 service 单例
/// 等强度）。
#[derive(Debug, Default, Clone, Copy)]
pub struct AppPackageChannel;

impl AppPackageChannel {
    pub fn new() -> Self {
        AppPackageChannel
    }

    /// 查询当前用户注册快照；未安装返回 `Ok(None)`（hanxi `apppackage.go:86-96`）。
    pub fn query(&self, identity: &Identity) -> Result<Option<Package>, AppPackageError> {
        validate_identity(identity)?;
        let lease = acquire(Op::Query)?;
        self.query_with(&lease, identity)
    }

    pub fn query_with(
        &self,
        lease: &Lease,
        identity: &Identity,
    ) -> Result<Option<Package>, AppPackageError> {
        validate_identity(identity)?;
        let mut frame = RequestFrame::new(Op::Query.as_str(), identity);
        let resp = self.execute(lease, &mut frame)?;
        Ok(resp.result.unwrap_or_default().package)
    }

    /// 安装 bundle 并回查；成功 = 身份三元组全等 + 版本全等（唯一可靠信号）。
    pub fn install(&self, opts: &InstallOptions) -> Result<Package, AppPackageError> {
        validate_identity(opts.expected)?;
        let lease = acquire(Op::Install)?;
        self.install_with(&lease, opts)
    }

    pub fn install_with(
        &self,
        lease: &Lease,
        opts: &InstallOptions,
    ) -> Result<Package, AppPackageError> {
        validate_identity(opts.expected)?;
        let path = validate_package_path(opts.package_path)?;
        let expected_version = opts.expected_version.trim();
        let mut frame = RequestFrame::new(Op::Install.as_str(), opts.expected);
        frame.package_path = Some(&path);
        if !expected_version.is_empty() {
            frame.expected_version = Some(expected_version);
        }
        frame.allow_downgrade = opts.allow_downgrade;
        let resp = self.execute(lease, &mut frame)?;
        let pkg = resp
            .result
            .unwrap_or_default()
            .package
            .ok_or_else(|| AppPackageError::protocol_raw("安装完成但未回查到目标应用包"))?;
        // Rust 侧终闸（百工新增，冷启纪律内零成本）：脚本已按身份+版本回查，
        // 这里对返回快照再核一遍全等，防响应拼接。
        if !pkg.matches_identity(opts.expected) {
            return Err(AppPackageError::IdentityMismatch {
                detail: format!("回查快照与期望身份不符: {}", pkg.package_full_name),
            });
        }
        // 严格全等（不归一）：期望值由调用方按包注册形制给出，见
        // `InstallOptions::expected_version` 的字段注。归一在 `bg_artifact::msix::package_version`
        // 一处做完，这里再洗一次就是同一事实两处表达（档案 #2）。
        if !expected_version.is_empty() && pkg.version != expected_version {
            return Err(AppPackageError::Deployment {
                code: "APP_PACKAGE_VERSION_MISMATCH".into(),
                message: "部署后的版本不匹配".into(),
                detail: format!("回查 {} ≠ 期望 {}", pkg.version, expected_version),
                hresult: String::new(),
                retryable: false,
            });
        }
        Ok(pkg)
    }

    /// 卸载。`package_full_name` 必须取自最近一次 `query` 快照；脚本按身份
    /// 精确重查，全名不匹配即抛（TOCTOU 防换包，TASKS-NANAZIP §4.4）。
    /// 未装幂等 → `AlreadyUninstalled`。
    pub fn uninstall(
        &self,
        identity: &Identity,
        package_full_name: &str,
    ) -> Result<UninstallOutcome, AppPackageError> {
        validate_identity(identity)?;
        validate_package_full_name(package_full_name)?;
        let lease = acquire(Op::Uninstall)?;
        self.uninstall_with(&lease, identity, package_full_name)
    }

    pub fn uninstall_with(
        &self,
        lease: &Lease,
        identity: &Identity,
        package_full_name: &str,
    ) -> Result<UninstallOutcome, AppPackageError> {
        validate_identity(identity)?;
        validate_package_full_name(package_full_name)?;
        let mut frame = RequestFrame::new(Op::Uninstall.as_str(), identity);
        frame.package_full_name = Some(package_full_name);
        let resp = self.execute(lease, &mut frame)?;
        let result = resp.result.unwrap_or_default();
        Ok(if result.already_uninstalled {
            UninstallOutcome::AlreadyUninstalled
        } else {
            UninstallOutcome::Removed
        })
    }

    /// 激活（等价点开始菜单磁贴）。脚本分支内已先 Query 确认在册，
    /// 未在册回 `APP_PACKAGE_NOT_INSTALLED`（hanxi service 层再加一次预查询
    /// `service.go:189-204`——冷启纪律：百工单调用内完成，不多花 ~1.8s）。
    pub fn activate(&self, identity: &Identity) -> Result<(), AppPackageError> {
        validate_identity(identity)?;
        validate_app_id(&identity.app_id)?;
        let lease = acquire(Op::Activate)?;
        self.activate_with(&lease, identity)
    }

    pub fn activate_with(&self, lease: &Lease, identity: &Identity) -> Result<(), AppPackageError> {
        validate_identity(identity)?;
        validate_app_id(&identity.app_id)?;
        let mut frame = RequestFrame::new(Op::Activate.as_str(), identity);
        self.execute(lease, &mut frame)?;
        Ok(())
    }

    /// 一次请求-响应往返（hanxi `apppackage.go` run() 1:1）：
    /// 可执行存在性 → 租约指纹 → JSON over stdin → 子进程（看门狗管超时/取消）
    /// → BOM 剥离 → ProtocolVersion+RequestID 双匹配才信任。
    fn execute(
        &self,
        lease: &Lease,
        frame: &mut RequestFrame<'_>,
    ) -> Result<Response, AppPackageError> {
        if lease.op().as_str() != frame.operation {
            return Err(AppPackageError::protocol_raw("租约操作与请求不一致"));
        }
        let exe = powershell_path();
        if !Path::new(&exe).is_file() {
            return Err(AppPackageError::PowerShellAbsent {
                detail: format!("查找 {exe} 失败"),
            });
        }
        frame.protocol_version = PROTOCOL_VERSION;
        frame.request_id.clone_from(&lease.request_id);
        let payload = request_json(frame)?;
        let args = [
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            encoded_script(),
        ];
        let raw = run_powershell(&exe, &args, &payload, lease.op.timeout(), &lease.cancel);
        if let Some(err) = raw.spawn_failed {
            return Err(AppPackageError::PowerShellAbsent { detail: err });
        }
        decode_response(
            &raw.stdout,
            &lease.request_id,
            raw.cancelled,
            raw.timed_out,
            &raw.stderr,
            raw.exit,
        )
    }
}

// ---------------------------------------------------------------------------
// 子进程执行（看门狗：轮询 try_wait + 超时/取消 kill）
// ---------------------------------------------------------------------------

struct RawRun {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    exit: Option<i32>,
    cancelled: bool,
    timed_out: bool,
    spawn_failed: Option<String>,
}

#[cfg(windows)]
fn run_powershell(
    exe: &str,
    args: &[&str],
    payload: &[u8],
    timeout: Duration,
    cancel: &AtomicBool,
) -> RawRun {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut child = match Command::new(exe)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW) // 隐藏控制台（hanxi Execute()：HideWindow + CREATE_NO_WINDOW）
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            return RawRun {
                stdout: Vec::new(),
                stderr: Vec::new(),
                exit: None,
                cancelled: false,
                timed_out: false,
                spawn_failed: Some(e.to_string()),
            }
        }
    };

    // JSON over stdin；请求帧远小于管道缓冲，写后即关（hanxi 用 stdin Reader
    // 同理）。写失败（子进程秒退）忽略，交给退出码/解析路径归因。
    if let Some(mut stdin) = child.stdin.take() {
        let _ = std::io::Write::write_all(&mut stdin, payload);
    }

    // 双管道由线程持续读到 EOF——主线程只管 try_wait，互不阻塞；
    // 超限截断（hanxi limitedBuffer 同语义：防止病态输出撑爆内存）。
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let out_join = std::thread::spawn(move || stdout.as_mut().map(read_capped).unwrap_or_default());
    let err_join = std::thread::spawn(move || stderr.as_mut().map(read_capped).unwrap_or_default());

    let deadline = Instant::now() + timeout;
    let mut cancelled = false;
    let mut timed_out = false;
    // 所有 break 路径都先赋值；不预置 None 避免死写入。
    let exit: Option<i32>;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit = status.code();
                break;
            }
            Ok(None) => {}
            // try_wait 出错（句柄异常等罕见态）：照杀处理，归因走 decode 失败路径。
            Err(_) => {
                let _ = child.kill();
                exit = child.wait().ok().and_then(|s| s.code());
                break;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            let _ = child.kill();
            exit = child.wait().ok().and_then(|s| s.code());
            break;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            let _ = child.kill();
            exit = child.wait().ok().and_then(|s| s.code());
            break;
        }
        std::thread::sleep(POLL_INTERVAL);
    }

    let stdout = out_join.join().unwrap_or_default();
    let stderr = err_join.join().unwrap_or_default();
    RawRun {
        stdout,
        stderr,
        exit,
        cancelled,
        timed_out,
        spawn_failed: None,
    }
}

#[cfg(not(windows))]
#[allow(dead_code)] // 非 Windows 下 execute 先被 is_file 闸挡住；留桩保证可编译与语义显性
fn run_powershell(
    _exe: &str,
    _args: &[&str],
    _payload: &[u8],
    _timeout: Duration,
    _cancel: &AtomicBool,
) -> RawRun {
    RawRun {
        stdout: Vec::new(),
        stderr: Vec::new(),
        exit: None,
        cancelled: false,
        timed_out: false,
        spawn_failed: Some("包管理通道仅支持 Windows".to_string()),
    }
}

#[cfg(windows)]
fn read_capped(reader: &mut impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8 * 1024];
    while buf.len() < OUTPUT_LIMIT {
        let want = chunk.len().min(OUTPUT_LIMIT - buf.len());
        match reader.read(&mut chunk[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    buf
}
