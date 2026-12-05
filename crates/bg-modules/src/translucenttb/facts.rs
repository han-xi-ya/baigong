//! translucenttb 方言的**实测事实与纯判据单源**(数值、词表、闸序一律住这里;
//! `spec.rs`/`mod.rs` 只引用,不复制第二份 —— 同 quicklook/bcu 的分层)。
//!
//! # 取证口径(2026-12-06 06:02-06:10 现场重取,不采信 `docs/refactor/spec-draft-a.md:130-160`
//! 的旧读数,也不采信 hanxi 注释里的历史条数)
//! - **一手代码**:`../hanxi/internal/modules/translucenttb/` 全目录逐文件读完
//!   (`models.go`/`module.go`/`service.go`/`store.go`/`msix_orphan.go` +
//!   `version/`(`remote.go`/`msix.go`/`manager.go`/`check_update.go`/`downloader.go`) +
//!   `instance/`(`instance.go`/`adoption.go`/`messenger.go`/`probe_windows.go`/
//!   `prober.go`/`close_windows.go`);
//! - **上游形制**:`GET https://api.github.com/repos/TranslucentTB/TranslucentTB/releases?per_page=100`
//!   → HTTP 200、**21 条 release**(全部发布史;逐条记 tag/prerelease/资产名/size/digest)。
//!   **按任务书没有下载任何包文件本体**;
//! - **包内布局**:对 `TranslucentTB-portable-x64.zip@2026.4`、`-x64@2026.2`、
//!   `-arm64@2026.4`、`bundle.msixbundle@2026.4` 各做一次 **HTTP Range 只读中央目录**
//!   (尾 256 KiB/1 MiB → EOCD/zip64 EOCD → 按 `cd_offset/cd_size` 取中央目录),
//!   全程零落包、零解条目内容;
//! - **交付清单**:`TranslucentTB.appinstaller@2026.4` 与 `@2024.3` 两份 XML 全文
//!   (包身份 + 框架包依赖 MinVersion 的官方声明);
//! - **本机只读回查**:`Get-AppxPackage`(TranslucentTB 在册档 + 框架包在册档)、
//!   `%LOCALAPPDATA%\Packages\28017CharlesMilette.TranslucentTB_*` 目录名单。
//!   取证中间物全部落 OS 临时目录(TEMP),仓库内零残留。
//!
//! # 本家最重要的一条性质(先判性质,再谈档位)
//! **机主这台机器上的 TranslucentTB 是商店版**(`SignatureKind=Store`、2026.4.0.0、
//! 包族 `28017CharlesMilette.TranslucentTB_v826wp6bftszj`,2026-12-06 只读实测),
//! 而百工从 GitHub 拿到的 bundle **与它是同一个包族、同一个发布者指纹**(见 [`FRAMEWORK_DEPS`]
//! 那节的两渠道互证)⇒ 本家每一次装卸动作的默认宾语,就是机主每天在用的那个包。
//! 所以渠道安全闸(`bg-app::pkgchan::guard_channel`,判据字段
//! `bg_win32::apppackage::Package::{is_store_signature,is_sideload_signature,signature_kind_unknown}`)
//! 对本家**比对第一家更硬**,不是可选项:真机段一律不许拿它当靶子。

use bg_artifact::versioncmp::Version;

// ---------------------------------------------------------------------------
// 上游仓库与包身份(三源互证)
// ---------------------------------------------------------------------------

/// 逐字对 hanxi `version/remote.go:24-25`(`repoOwner`/`repoName`)。
pub const REPO_OWNER: &str = "TranslucentTB";
pub const REPO_NAME: &str = "TranslucentTB";
/// hanxi `version/remote.go:39` `RepoURL()` 的拼装结果(前端「打开上游仓库」的宾语)。
pub const REPO_URL: &str = "https://github.com/TranslucentTB/TranslucentTB";

/// `Identity@Name`(hanxi `models.go:23`)。**与微软商店里那个包同名** —— 这不是巧合,
/// 上游 CI 就是把 Store 清单的包名/Publisher 写进 GitHub 产物
/// (`models.go:9-10` 指向上游 `.azp/scripts/update-manifest.ps1`)。
pub const PACKAGE_NAME: &str = "28017CharlesMilette.TranslucentTB";
/// `PackageFamilyName`(hanxi `models.go:24`)= Name + 发布者哈希后缀。
/// `models.go:17-21` 原话:manifest **未声明 PublisherId**,`_v826wp6bftszj` 是 Windows
/// 部署时从签名证书 subject 推导的哈希,bundle 内任何文件都不含该字面量 ⇒ 只能钉常量,
/// 不可由 Name 推导、也不可运行时解析。
/// **本机实测(2026-12-06 只读)**:商店版 `Get-AppxPackage` 回查的 PackageFamilyName
/// 逐字为此值 ⇒ 百工的宾语与机主日用的那一份是同一个包族。
pub const PACKAGE_FAMILY: &str = "28017CharlesMilette.TranslucentTB_v826wp6bftszj";
/// `Identity@Publisher` = 证书 Subject CN(hanxi `models.go:25`)。
/// **两渠道互证(2026-12-06,不经落包)**:上游 `TranslucentTB.appinstaller@2026.4` 的
/// `<MainBundle Publisher=…>` 逐字为此值;本机商店版 `Get-AppxPackage` 的 Publisher 同值。
/// 钉的是**签名指纹**而非显示名:`models.go:18-21` 原话「上游换签名主体…则整条线随
/// Add-AppxPackage 部署校验一并显性失败,不做静默兜底」。
pub const PUBLISHER: &str = "CN=04797BBC-C7BB-462F-9B66-331C81E27C0E";
/// 主程序 AppID = AUMID 尾段(hanxi `models.go:26`;上游 bundle 内 AppxManifest 的
/// Application Id,`models.go:11-12` 声称对 2026.2 真产物核过)。
/// 本家**未落包复验**(取证纪律),但 appinstaller 的 MainBundle + 包族名两路互证到同一身份。
pub const MAIN_APP_ID: &str = "TranslucentTB";

// ---------------------------------------------------------------------------
// 资产形制(hanxi 两条形态线各自的上游事实)
// ---------------------------------------------------------------------------

/// **打包形态资产名恒定 `bundle.msixbundle`**(hanxi `version/msix.go:36-40` 精确匹配 +
/// `:39-40` 落盘终名不吃上游返回的动态 name)。
/// 名字里**不含版本号** ⇒ 与 NanaZip 的 `NanaZip_<tag>.msixbundle` 是两种形制,
/// 这条差异正是"通用面必须按 spec 派生精确名"的实证(见 `spec.rs` 头注的引擎阻塞点)。
pub const MSIX_ASSET_NAME: &str = "bundle.msixbundle";
/// 便携形态资产名固定后缀(hanxi `version/remote.go:34-35` `portableSuffix`,
/// `:112-119` 后缀匹配即唯一定位,因为名字不含版本号)。
pub const PORTABLE_ASSET_SUFFIX: &str = "-portable-x64.zip";
/// arm64 便携件的后缀(实测**同名不同后缀**存在:2026.4 同时挂 x64 与 arm64 两条
/// `TranslucentTB-portable-*.zip`,且两件的**内部文件名逐字相同** ——
/// 中央目录实测见 [`MEASURED_PORTABLE_LAYOUT`])⇒ 后缀闸是"装错架构"的唯一防线。
pub const PORTABLE_ARM64_SUFFIX: &str = "-portable-arm64.zip";
/// 发布 tag → 包 `Identity@Version` 的映射:上游 tag `2026.4` 对应包版本 `2026.4.0.0`
/// (hanxi `service.go` InstallMsix 的 `ExpectedVersion: version + ".0.0"` 口径,
/// 注释点名取自上游 `.azp/scripts/update-version.ps1` 的 `tag + commits_since_tag + ".0"`)。
/// **一手实测(2026-12-06,零落包)**:`bundle.msixbundle@2026.4` 中央目录条目名
/// `AppPackage_2026.4.0.0_x64.msix` 等三件自报四段版本;appinstaller 的
/// `<MainBundle Version="2026.4.0.0">` 同值;本机商店版回查 `2026.4.0.0` 亦同值 —— 三渠道一致。
pub const REGISTRY_VERSION_SUFFIX: &str = ".0.0";

/// 上游 tag 的十进制**段数** = 2(`YYYY.N`)。**本家形制声明位**,由
/// `Spec.asset = AssetRule::MsixConstAsset { tag_segments }` 引用,通用面据此派生
/// 缓存目录段名的形状闸、装前/删前的版本预检,以及回查用的包注册版本
/// (`msix::package_version("2026.4", 2) == "2026.4.0.0"` 与本常数 +
/// [`REGISTRY_VERSION_SUFFIX`] 同值 —— 两者必须互证,判据在
/// `crates/bg-modules/tests/translucenttb_spec.rs::shape_bits_agree_with_the_dialect_gate`)。
/// 对照第一家:`bg-modules/src/nanazip/spec.rs:114 TAG_SEGMENTS = 4`。
pub const TAG_SEGMENTS: usize = 2;

/// tag 形状:年份.序号(`2022.1`/`2026.4`),hanxi `version/remote.go:49-50` `yearTag`。
/// **不是四段** —— NanaZip 的 `^\d+\.\d+\.\d+\.\d+$` 在这里会把整条版本线全挡掉
/// (打通前的后果与逐条取证见 `spec.rs` 头注第二节「通用面四条缺口」;
/// 2026-12-06 本批已按 spec 形制派生,本家常量与声明位的一致性由测试钉)。
pub fn is_year_tag(tag: &str) -> bool {
    let t = tag.trim();
    let mut it = t.split('.');
    let (Some(year), Some(seq), None) = (it.next(), it.next(), it.next()) else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|b| b.is_ascii_digit())
        && !seq.is_empty()
        && seq.bytes().all(|b| b.is_ascii_digit())
}

/// 包注册版本 → 发布号两段的归一(`2026.4.0.0` → `2026.4`)。
/// hanxi `models.go:33-34` 原注「Version 归一化为发布号两段形态…与版本线列表行同一
/// 比较口径」;实现口径取「按 `.` 切,取前两段且都必须是纯数字」,拼不出就原样回
/// (宁可不归一,不许把怪串洗成一个看着对的数)。
pub fn normalize_release_version(package_version: &str) -> String {
    let mut it = package_version.trim().split('.');
    let (Some(a), Some(b)) = (it.next(), it.next()) else {
        return package_version.trim().to_string();
    };
    let numeric = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if numeric(a) && numeric(b) {
        format!("{a}.{b}")
    } else {
        package_version.trim().to_string()
    }
}

/// 一个 release 的上游形制(实测表 [`MEASURED_RELEASES`] 的行)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseShape {
    pub tag: &'static str,
    /// GitHub `prerelease` 标志
    pub prerelease: bool,
    /// 有 `TranslucentTB-portable-x64.zip`
    pub portable_x64: bool,
    /// 有 `bundle.msixbundle`
    pub msixbundle: bool,
    /// GitHub 原生 `digest`(sha256)在场 —— 本仓库是 **2026.1 起**才齐
    pub digest: bool,
}

/// 2026-12-06 上游 API 实测的 21 条 release 形制表(逐条取自 API 响应,非推断)。
/// 用途:①钉住"两种形态各自的交付事实"(取舍依据);②钉住"打包线可用面只有三条"
/// (bundle 资产 ∧ 官方摘要 ∧ 年份 tag 三条同时成立的只有 2026.1/2026.2/2026.4)。
pub const MEASURED_RELEASES: &[ReleaseShape] = &[
    ReleaseShape {
        tag: "2026.4",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: true,
    },
    ReleaseShape {
        tag: "2026.2",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: true,
    },
    ReleaseShape {
        tag: "2026.1",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: true,
    },
    ReleaseShape {
        tag: "2025.1",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2024.4",
        prerelease: false,
        portable_x64: true,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2024.3",
        prerelease: false,
        portable_x64: false,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2024.1",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2023.2",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2023.1",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2022.1",
        prerelease: false,
        portable_x64: true,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2021.5",
        prerelease: false,
        portable_x64: false,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2021.4",
        prerelease: false,
        portable_x64: false,
        msixbundle: true,
        digest: false,
    },
    ReleaseShape {
        tag: "2020.2",
        prerelease: false,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2020.1",
        prerelease: false,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2019.2",
        prerelease: false,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2019.1",
        prerelease: false,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2018.2",
        prerelease: false,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2018.1",
        prerelease: false,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2017.3",
        prerelease: true,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2017.2",
        prerelease: true,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
    ReleaseShape {
        tag: "2017.1",
        prerelease: true,
        portable_x64: false,
        msixbundle: false,
        digest: false,
    },
];

/// 中央目录实测的便携包布局(`TranslucentTB-portable-x64.zip@2026.4`,8 条目,平铺根,
/// 条目名用反斜杠分隔)。hanxi `version/manager.go:37-43` `companionNames` 的五件
/// 伴生 DLL/资源**逐件实测在场**,并把 hanxi 注释覆盖范围(「2022.1~2026.2 实测恒定」)
/// 延长到 2026.4;2026.2 同布局复测一致。
/// **包内没有 `settings.json`** ⇒ hanxi `manager.go:24` 的注释是"运行期由上游在 exe 同目录
/// 生成",不是"包里带来",别把它当必含件(事故 #146 同族:钉上游从未存在的文件=全线拒装)。
pub const MEASURED_PORTABLE_LAYOUT: &[&str] = &[
    "Assets\\SplashScreen.jpeg",
    "Assets\\SplashScreen.scale-400.jpeg",
    "ExplorerHooks.dll",
    "ExplorerTAP.dll",
    "ProgramLog.dll",
    "resources.pri",
    "TranslucentTB.exe",
    "Xaml.dll",
];

/// 便携包主程序名(hanxi `version/manager.go:23` `exeName`;instance 侧同名常量
/// `instance/prober.go:38`、`instance/close_windows.go:24-29` 的基名复核同值)。
/// **便携档登记项**:百工若改走便携,`spec.process.exe` 必须与此同名、同扩展名族
/// (`MODULES.md §6.1` 第 1 条)。本轮按 MSIX 实施,本常量只作登记与对照,不进 Spec。
pub const PORTABLE_EXE: &str = "TranslucentTB.exe";
/// 便携档登记项:必需伴生件(hanxi `version/manager.go:37-43` `companionNames`,
/// 实测见 [`MEASURED_PORTABLE_LAYOUT`])。同理**不进本轮 Spec::layout.required**。
pub const PORTABLE_COMPANIONS: &[&str] = &[
    "ExplorerHooks.dll",
    "ExplorerTAP.dll",
    "ProgramLog.dll",
    "Xaml.dll",
    "resources.pri",
];
/// 便携档登记项:单实例互斥体(hanxi `instance/probe_windows.go:17-20`,原注
/// 「上游 `Common/constants.hpp` MUTEX_GUID,`CreateMutexW` 裸名 = Local 命名空间;
/// 2026.2 便携 exe 二进制字符串实证;跨版本恒定」)。便携线才有信使重设
/// (`instance/messenger.go:9-12`),打包线经再激活等价(`adoption.go:50-55`)。
pub const SINGLE_INSTANCE_MUTEX: &str = "344635E9-9AE4-4E60-B128-D53E25AB70A7";
/// 便携档登记项:托盘消息窗口(`instance/close_windows.go:22-27` 类名 `TrayWindow` +
/// 标题 `TranslucentTB`)。它是 **WM_CLOSE 目标**,不是"主窗" —— 上游全部设置 UI 在
/// 托盘 XAML 飞控,无主设置窗(`module.go:8-9`)⇒ 本家 `has_main_window=false`、
/// 唤窗通道不存在(见 `mod.rs` 的 `WINDOW_CHANNEL`)。
pub const TRAY_WINDOW_CLASS: &str = "TrayWindow";

// ---------------------------------------------------------------------------
// 框架包依赖:只查不装
// ---------------------------------------------------------------------------

/// 上游声明的一条框架包依赖(appinstaller 的 `<Dependencies><Package>`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameworkDep {
    /// 包名(精确匹配用,**不许前缀匹配** —— 见 [`DepStatus::Missing`] 的实证理由)。
    pub name: &'static str,
    /// 发布者(逐字 `CN=Microsoft Corporation, O=…, C=US`)。
    pub publisher: &'static str,
    /// 最低版本(MinVersion)。
    pub min_version: &'static str,
    /// 上游为哪些架构各发一份。
    pub architectures: &'static [&'static str],
}

/// 一条已在册的包(装配根从 `Get-AppxPackage` 的快照喂进来;本层零 IO)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPackage {
    pub name: String,
    pub version: String,
    /// 架构原文(`x64`/`x86`/`arm64`/`Neutral`;大小写不敏感比较)。
    pub architecture: String,
    /// `IsFramework`(框架包必须是 true 才算依赖 —— 同名应用包不在此列)。
    pub is_framework: bool,
}

impl InstalledPackage {
    /// 架构是否本机(x64 家族)可用。`neutral`/空按可用处理(与引擎
    /// `bg_artifact::msix::matches_local_arch` 同向);非 x64 家族一律不可用。
    pub fn usable_on_x64(&self) -> bool {
        let a = self.architecture.trim().to_lowercase();
        a.is_empty() || matches!(a.as_str(), "x64" | "amd64" | "x86_64" | "neutral" | "x86")
    }
}

/// **上游声明的依赖全集**(`TranslucentTB.appinstaller@2026.4` 全文实测,六条 `<Package>`
/// 按 Name+MinVersion 归并成三族;同文件 `@2024.3` 给出同一三族,仅 WinUI 资产 URL 不同)。
///
/// 这**就是"框架包依赖检测"的判据输入**:hanxi 侧从不自己装框架包,它在两处只*陈述*依赖
/// (`module.go:10-11`「便携版仅支持 Windows 11 且依赖系统已装 WinUI 2.8 / VCLibs 框架包
/// (上游 README 与 dynamicdependency.cpp 双重实证)」;`service.go:1118` 装失败归因
/// 「系统缺少框架包(VCLibs / WinUI 2.8),可改用上游 TranslucentTB.appinstaller 安装
/// (自带依赖解析)」)。百工侧同口径:**只查、只报、只指路**。
pub const FRAMEWORK_DEPS: &[FrameworkDep] = &[
    FrameworkDep {
        name: "Microsoft.VCLibs.140.00.UWPDesktop",
        publisher:
            "CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US",
        min_version: "14.0.33728.0",
        architectures: &["x64", "arm64"],
    },
    FrameworkDep {
        name: "Microsoft.VCLibs.140.00",
        publisher:
            "CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US",
        min_version: "14.0.33519.0",
        architectures: &["x64", "arm64"],
    },
    FrameworkDep {
        name: "Microsoft.UI.Xaml.2.8",
        publisher:
            "CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US",
        min_version: "8.2501.31001.0",
        architectures: &["x64", "arm64"],
    },
];

/// 一条依赖的判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DepStatus {
    /// 有同名框架包且版本 ≥ MinVersion(带**实际读到的那版**,回执要点名)。
    Satisfied { found: String },
    /// 有同名框架包但版本低于 MinVersion(带两版,话术要能说"低了多少")。
    Outdated { found: String, need: String },
    /// 查无同名框架包。
    Missing,
    /// 装配根没给查询结果 = **不知道**。不知道不等于满足,也不等于缺失:
    /// 话术只能说自己没查过,不许据此放行,更不许报"依赖齐备"(档案 #32 同族)。
    Unknown,
}

/// **依赖版本按数字位比较**:走 [`bg_artifact::versioncmp::Version`],绝不用字典序。
/// 不是洁癖,是这批号形的实测陷阱:`14.0.33728.0` 与 `14.0.9999.0` 按字符串比会把
/// 前者判成"更小"(第 7 个字符 `3` < `9`),于是明明达标的机器被报成缺依赖;
/// 本机 `Microsoft.UI.Xaml.2.8` 同时在册 `8.2501.31001.0`(x86)与 `8.2511.26001.0`(x64)
/// 两份(2026-12-12 只读实测),取"任一份达标"也必须靠数值比较。
fn version_ge(actual: &str, min: &str) -> bool {
    match (Version::parse(actual), Version::parse(min)) {
        (Some(a), Some(m)) => a >= m,
        // 任一串解析不了 ⇒ 不猜序:按"不满足"落话术(宁可让人去看,不许默默放行)
        _ => false,
    }
}

/// 单条依赖的判定(纯函数,零 IO;只查不装 —— 返回类型里没有任何"去安装"的档位)。
///
/// 匹配口径三条,逐条有实证:
/// 1. **Name 全等**,不做前缀:本机 `Microsoft.UI.Xaml.CBS 8.2305.16002.0`(SignatureKind=System、
///    IsFramework=true)与 `Microsoft.UI.Xaml.2.8` 前缀同族但不是同一包,
///    按前缀匹配会把"CBS 在场"读成"WinUI 2.8 达标";
/// 2. `IsFramework` 必须为 true(同名应用包不算框架);
/// 3. **同名多份取"任一份达标即满足"**(本机 VCLibs.UWPDesktop 在册两条 x64/x86、
///    UI.Xaml.2.8 在册两条 x86/x64 的实测形状)。
pub fn dep_status(dep: &FrameworkDep, installed: &[InstalledPackage]) -> DepStatus {
    let same: Vec<&InstalledPackage> = installed
        .iter()
        .filter(|p| p.name == dep.name && p.is_framework && p.usable_on_x64())
        .collect();
    let Some(first) = same.first() else {
        // 没有"同名 + 是框架包 + 架构可用"的任何一条 ⇒ 判缺失。
        // 同名但不合用(如只有 arm64 件 / 同名应用包)也走这一档:话术说"未安装"
        // 而不是"查到了",因为可用作依赖的数量确实是零。
        return DepStatus::Missing;
    };
    if same.iter().any(|p| version_ge(&p.version, dep.min_version)) {
        let best = same
            .iter()
            .map(|p| p.version.as_str())
            .max_by(|a, b| {
                match (Version::parse(a), Version::parse(b)) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (None, None) => std::cmp::Ordering::Equal,
                    // 非规范串恒劣后(同 hanxi versioncmp 规则 2 的档别)
                    (None, _) => std::cmp::Ordering::Less,
                    (_, None) => std::cmp::Ordering::Greater,
                }
            })
            .unwrap_or(first.version.as_str());
        DepStatus::Satisfied {
            found: best.to_string(),
        }
    } else {
        DepStatus::Outdated {
            found: first.version.clone(),
            need: dep.min_version.to_string(),
        }
    }
}

/// 全集判定(顺序恒按 [`FRAMEWORK_DEPS`] 的登记序,便于逐条对账)。
pub fn check_framework_deps(
    installed: &[InstalledPackage],
) -> Vec<(&'static FrameworkDep, DepStatus)> {
    FRAMEWORK_DEPS
        .iter()
        .map(|d| (d, dep_status(d, installed)))
        .collect()
}

/// 依赖档话术(单源;**只查不装**,任何档位都不许出现"已装好/已补依赖"的字样)。
///
/// 三条口径:
/// - 齐备 ⇒ 说的是"系统里已存在达标版本",宾语是**既有事实**,不是百工的动作;
/// - 缺失/偏低 ⇒ 指路两条,且都不由百工代做:上游 `TranslucentTB.appinstaller`
///   (自带依赖解析,hanxi `service.go:1118` 原话)或改回商店版;
/// - 没查过 ⇒ 明说没查过。把"不知道"写成"齐备"就是"把检测到依赖缺失说成已装好"。
pub fn framework_copy(status: &[(&FrameworkDep, DepStatus)]) -> String {
    if status.is_empty() {
        return "未做框架包依赖检查(没查过就说不知道,不默认齐备)".to_string();
    }
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for (dep, st) in status {
        match st {
            DepStatus::Satisfied { found } => ok.push(format!("{} {}", dep.name, found)),
            DepStatus::Outdated { found, need } => {
                bad.push(format!("{} 在册 {found} 低于要求的 {need}", dep.name))
            }
            DepStatus::Missing => bad.push(format!("{} 未安装", dep.name)),
            DepStatus::Unknown => bad.push(format!("{} 未能确认", dep.name)),
        }
    }
    if bad.is_empty() {
        return format!(
            "系统已具备所需框架包(只查不装,百工不代装):{}",
            ok.join("、")
        );
    }
    format!(
        "系统缺少必需的框架包:{};百工不代装框架包 —— 可改用上游 TranslucentTB.appinstaller \
         安装(自带依赖解析),或改用微软商店版",
        bad.join("、")
    )
}

// ---------------------------------------------------------------------------
// 孤儿应用数据:四种形态各有各的话术(2026-09-27 机主事故改判件)
// ---------------------------------------------------------------------------

/// 包数据目录的段名(hanxi `msix_orphan.go:104-110` `msixOrphanDataDir`:
/// `%LOCALAPPDATA%\Packages\<包族名常量>`,**零入参零拼接面** —— 族名是实证常量,
/// 任何调用方(前端/MCP/命令行)都影响不到成分)。
pub const PACKAGES_SUBDIR: &str = "Packages";

/// 隔离备份的中缀(hanxi `msix_orphan.go:19`、`:256-264`:落点
/// `<族名>.orphan-YYYYMMDD`,同日二次占用退到 `-HHMMSS`)。
pub const ORPHAN_BACKUP_INFIX: &str = ".orphan-";

/// 由 LOCALAPPDATA 组装孤儿数据目录(纯字符串拼接,零 IO;拿不到环境变量就回 None,
/// hanxi `msix_orphan.go:105-109` 同判据「环境变量 LOCALAPPDATA 缺失…无法定位」)。
pub fn package_data_dir(local_appdata: &str) -> Option<String> {
    let root = local_appdata.trim();
    if root.is_empty() {
        return None;
    }
    Some(format!(
        "{}\\{}\\{}",
        root.trim_end_matches('\\'),
        PACKAGES_SUBDIR,
        PACKAGE_FAMILY
    ))
}

/// 这条目录名是不是**隔离备份**(备份在场是"已处理过"的证据,不是"还有孤儿"的证据 ——
/// hanxi `msix_orphan.go:19` 原话:「`<族名>.orphan-*` 隔离备份是另一个名字,
/// 不在探测与处理的射程内」)。
pub fn is_orphan_backup(name: &str) -> bool {
    name.starts_with(PACKAGE_FAMILY) && name.contains(ORPHAN_BACKUP_INFIX)
}

/// 孤儿数据探测的四种落点(话术互不顶替是 [`orphan_copy`] 的判据)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrphanVerdict {
    /// **包仍在册**(当前用户或全用户查到任一注册):数据是活数据,与"孤儿"语义互斥
    /// (hanxi `service.go:814-816` 只在查无注册时才进探测;`msix_orphan.go:216-222` 闸①)。
    LiveRegistration,
    /// **查无注册 + 目录在场** = 孤儿成立,可提议改名隔离
    /// (hanxi `msix_orphan.go:178-199`;`models.go:40-44` 前端据此出「清理后重试」钮)。
    Orphan { path: String },
    /// **目录不在场** = 无事可做,不许弹清理钮(hanxi `msix_orphan.go:187-192` 成本序第一闸,
    /// 不在场连 PowerShell 都不起;`service.go:1113-1114` 的孤儿档另需事故指纹)。
    Absent,
    /// 只剩 `.orphan-*` 隔离备份在场 = 已经隔离过,不在射程(hanxi `msix_orphan.go:19`、
    /// `:256-273` 撞名拒覆盖,备份由机主手动处置)。
    QuarantinedOnly { path: String },
    /// **无法确证**(fs 报错 / 全用户探测能力缺席 / 查询失败):一律判"无孤儿"——
    /// 状态面宁缺毋滥,误报会弹出指向不存在之物的清理钮(hanxi `msix_orphan.go:174-177` 原话,
    /// `:161-169` 能力缺席即拒动)。
    Unproven,
}

/// 四档话术(逐条对应 hanxi 的中文原文口径;短标签供 UI 分档,长文案供确认框点名)。
impl OrphanVerdict {
    /// 稳定短标签(供 UI 分档与判据比对,不是上屏文案)。
    pub fn label(&self) -> &'static str {
        match self {
            OrphanVerdict::LiveRegistration => "live",
            OrphanVerdict::Orphan { .. } => "orphan",
            OrphanVerdict::Absent => "absent",
            OrphanVerdict::QuarantinedOnly { .. } => "quarantined",
            OrphanVerdict::Unproven => "unproven",
        }
    }
    /// 上屏文案。**四档互不顶掉**:`Orphan` 说"可清理",`LiveRegistration` 说"先卸载",
    /// `Absent` 说"没有残留",`QuarantinedOnly` 说"已隔离过、备份留你自己删",
    /// `Unproven` 说"没能确证" —— 任何一档都不许出现"已清理/已删除"(策略是改名隔离)。
    pub fn copy(&self) -> String {
        match self {
            OrphanVerdict::LiveRegistration => format!(
                "{PACKAGE_FAMILY} 仍在系统中注册:它的应用数据是活数据,不是孤儿。\
                 要清残留请先卸载(百工不代卸商店版)。"
            ),
            OrphanVerdict::Orphan { path } => format!(
                "检测到上次安装的孤儿数据阻碍注册:包族已不在册,但 {path} 残留的旧应用数据\
                 挡住了部署链的『删旧数据』步骤。清理=改名隔离为 .orphan-日期 备份\
                 (不删内容、可手动删除),不是直接删除。"
            ),
            OrphanVerdict::Absent => format!(
                "未检测到孤儿数据目录({PACKAGE_FAMILY} 不在场)——没有可隔离的残留;\
                 安装仍失败请按回执指引排查,别拿清理当万能钮。"
            ),
            OrphanVerdict::QuarantinedOnly { path } => format!(
                "只找到既有隔离备份 {path}:上次已改名隔离过,它不在探测与清理射程内,\
                 要彻底腾盘请自行删除该备份。"
            ),
            OrphanVerdict::Unproven => "无法确证是否有孤儿残留(目录状态或全用户注册查不清):\
                 宁可不说有,也不弹一颗指向不存在之物的清理钮。"
                .to_string(),
        }
    }
}

/// 探测落点的组装(纯函数,零 IO;输入由装配根的只读探测喂进来)。
///
/// 闸序与 hanxi 一致:①**在册即活数据** → `LiveRegistration`;②**不在场** → `Absent`;
/// ③只剩备份 → `QuarantinedOnly`;④无册 + 精确目录在场 → `Orphan`。
/// 查询失败/能力缺席一律 `Unproven`,不许折成"没孤儿"以外的任何结论
/// (注:`Unproven` 与 `Absent` 在 UI 上都不出钮,但**话术不同** —— 一个是事实,一个是盲区)。
pub fn orphan_verdict(
    registered_any_user: Option<bool>,
    data_dir_present: Option<bool>,
    backups_present: bool,
    path_hint: &str,
) -> OrphanVerdict {
    let Some(registered) = registered_any_user else {
        return OrphanVerdict::Unproven;
    };
    if registered {
        return OrphanVerdict::LiveRegistration;
    }
    match data_dir_present {
        None => OrphanVerdict::Unproven,
        // 目录在场但状态畸形态(同名文件等)也归"确证不了":hanxi `msix_orphan.go:114-126`
        // 「存在但不是目录…不进隔离链,如实报」
        Some(false) if backups_present => OrphanVerdict::QuarantinedOnly {
            path: path_hint.to_string(),
        },
        Some(false) => OrphanVerdict::Absent,
        Some(true) => OrphanVerdict::Orphan {
            path: path_hint.to_string(),
        },
    }
}

/// 隔离动作的三道闸(纯判据;执行面今天**零装配根消费点**,见 `spec.rs` 头注接线点 7)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IsolateGate {
    /// 可以动手(带点名落点)。
    Proceed,
    /// 闸①全用户在册 / 探测能力缺席 ⇒ 拒。
    RefusedRegistration(String),
    /// 闸②目录不在场 ⇒ 拒空转。
    RefusedAbsent(String),
    /// 闸③指纹清点失败 ⇒ 拒动(清点失败=不留指纹=不动手)。
    RefusedInventory(String),
}

/// 闸序按**授权语义** ①注册 ②在场 ③指纹(hanxi `msix_orphan.go:201-214` 原注),
/// 任何一闸不过即回中文如实话,绝不"先挪了再说"。
pub fn isolate_gate(
    registered_all_users: Option<bool>,
    query_err: Option<&str>,
    dir_present: bool,
    inventory_ok: bool,
) -> IsolateGate {
    match registered_all_users {
        None => IsolateGate::RefusedRegistration(format!(
            "孤儿数据隔离取消:无法确认打包版无注册(全用户在册探测失败{})",
            query_err.map(|e| format!(": {e}")).unwrap_or_default()
        )),
        Some(true) => IsolateGate::RefusedRegistration(
            "TranslucentTB 打包版包仍在册,请先直接卸载(孤儿隔离不动在册包的数据)".to_string(),
        ),
        Some(false) => {
            if !dir_present {
                IsolateGate::RefusedAbsent(format!(
                    "未检测到孤儿数据目录({PACKAGE_FAMILY} 不在场)——没有可隔离的残留"
                ))
            } else if !inventory_ok {
                IsolateGate::RefusedInventory(
                    "改名隔离前指纹清点失败,已拒绝隔离(目录保持原样便于排查)".to_string(),
                )
            } else {
                IsolateGate::Proceed
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 打包部署失败的四档归因(case 序即分流序,孤儿档必须先命中)
// ---------------------------------------------------------------------------

/// 部署失败的可分辨档位(hanxi `service.go:1094-1122` `describeMsixFailure` 的 case 表)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureClass {
    /// 孤儿数据阻碍(CF6/D05 **伴生**删数据现场指纹)。
    OrphanBlock,
    /// 包注册基础设施残缺(CF6/D05 无伴生指纹)。
    InfraMissing,
    /// 框架包依赖缺失(通道码 `APP_PACKAGE_DEPENDENCY_MISSING`,含 0x80073CF3)。
    FrameworkMissing,
    /// 签名不受信(多为上游换签名主体)。
    SignatureUntrusted,
    /// 其余:不许套任何预设归因。
    Other,
}

/// 基础设施族指纹:`0x80073CF6` 或 `0x80073D05`(hanxi `service.go:1058-1063`,
/// HResult 与 Detail 全文一起看,不吃话术尾部截断)。
fn infra_fingerprint(hresult: &str, detail: &str) -> bool {
    let fp = format!("{hresult} {detail}").to_uppercase();
    fp.contains("0X80073CF6") || fp.contains("0X80073D05")
}

/// 孤儿伴生指纹(hanxi `service.go:1066-1092`,三条任一即中,且必须先过基础设施闸):
/// ①`0x800703FA`(部署链"删旧应用数据"缺组件首发码);
/// ②「删除」+「应用程序数据」同文;③「stateExtension」+「注册/Register」同文。
fn orphan_fingerprint(hresult: &str, detail: &str) -> bool {
    if !infra_fingerprint(hresult, detail) {
        return false;
    }
    let fp = format!("{hresult} {detail}").to_uppercase();
    fp.contains("0X800703FA")
        || (fp.contains("删除") && fp.contains("应用程序数据"))
        || (fp.contains("WINDOWS.STATEEXTENSION")
            && (fp.contains("注册") || fp.contains("REGISTER")))
}

/// 归因(纯函数)。判据同 hanxi:仅 CF6/D05 无伴生 ⇒ 基础设施档;孤儿档优先命中。
pub fn classify_failure(code: &str, hresult: &str, detail: &str) -> FailureClass {
    if orphan_fingerprint(hresult, detail) {
        FailureClass::OrphanBlock
    } else if infra_fingerprint(hresult, detail) {
        FailureClass::InfraMissing
    } else if code.eq_ignore_ascii_case("APP_PACKAGE_DEPENDENCY_MISSING")
        || format!("{hresult} {detail}")
            .to_uppercase()
            .contains("0X80073CF3")
    {
        FailureClass::FrameworkMissing
    } else if code.eq_ignore_ascii_case("APP_PACKAGE_SIGNATURE_INVALID") {
        FailureClass::SignatureUntrusted
    } else {
        FailureClass::Other
    }
}

/// 四档指引话术(逐条对 hanxi `service.go:1044-1056、1113-1121`;
/// **档与档不许互相顶掉**:孤儿档说清理、基础设施档说便携正解、依赖档说补框架包、
/// 签名档说核对渠道,四句各指一件事)。
pub fn failure_copy(class: FailureClass) -> &'static str {
    match class {
        FailureClass::OrphanBlock => {
            "检测到上次安装的孤儿数据阻碍注册:包族已不在册,但 %LOCALAPPDATA%\\Packages 下残留的\
             旧应用数据挡住了部署链的『删旧数据』步骤;先做改名隔离(备份 .orphan-日期,不删内容)再重装"
        }
        FailureClass::InfraMissing => {
            "本系统缺少包注册基础设施(微软商店/侧载部署栈残缺),本机打包线不可用,便携版即正解"
        }
        FailureClass::FrameworkMissing => {
            "系统缺少框架包(VCLibs / WinUI 2.8):百工不代装依赖,可改用上游 TranslucentTB.appinstaller \
             安装(自带依赖解析),或改用微软商店版"
        }
        FailureClass::SignatureUntrusted => {
            "bundle 签名证书链未获系统信任,多为上游换签名主体所致,请核对官方发布渠道"
        }
        FailureClass::Other => "部署失败(无预设归因):按回执原文的 HRESULT 与明细排查,别套现成说法",
    }
}

// ---------------------------------------------------------------------------
// 接线契约单源(动作表不许与它分叉)
// ---------------------------------------------------------------------------

/// 包渠道独有动词的**接线契约**:声明面的 `served` 必须等于本表 `wired` 档。
/// 判据在 `tests/translucenttb_spec.rs::action_served_matches_wiring_contract`。
/// 为什么要有这张表(quicklook 同族做法):光写一句"今天没接线"的注释,下一个人只能重推;
/// 缺口落在哪一行、接上后翻哪一行,必须是可对账的数据。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionWiring {
    pub id: &'static str,
    /// 装配根今天能不能真服务这一条(false ⇒ spec 里必须 `Unwired`)
    pub wired: bool,
    /// 挡在哪一行(现状证据)
    pub blocker: &'static str,
    /// 接上之后要翻的行(改口清单)
    pub flip_lines: &'static [&'static str],
}

pub const ACTION_WIRING: &[ActionWiring] = &[
    ActionWiring {
        id: "packages.remove_cache",
        // **2026-12-06 本批翻 true**:缺口 2(版本段形状按 spec 派生)已打通,
        // 本家两段年份 tag 过得了引擎与本装配根两道形状闸,删缓存是真动作而非拒语。
        // 真机段(拿真包缓存后删目录)按红线未跑,离线判据:
        // `bg-app/tests/msix_orchestration.rs::second_family_*` +
        // `bg-artifact` 的 `second_family_shape_commits_while_old_gates_stay_closed`。
        wired: true,
        blocker: "已打通:bg-artifact/src/packagecache.rs `check_version_shape_with(version, \
                  shape.tag_segments)`(段数来源 `spec.asset.msix_shape()` = 本家 \
                  `AssetRule::MsixConstAsset { tag_segments: 2 }`);消费点 pkgchan.rs \
                  `check_shape`/`cache_for` 与 packagecache.rs version_dir/staging_dir/commit/\
                  list_cached/remove_cached 全部按本根形制",
        flip_lines: &[
            "bg-artifact: 版本段形状闸按 spec 派生(已完成:check_version_shape_with + PackageCache::with_shape)",
            "bg-app/src/pkgchan.rs: 装配根预检随同款改(已完成:check_shape(spec,..) 取代写死四段)",
            "translucenttb/spec.rs: actions 里 id=\"packages.remove_cache\" 的 served: Unwired -> Wired(本批已翻)",
        ],
    },
    ActionWiring {
        id: "msix.clean_orphan",
        wired: false,
        blocker: "执行面整条缺席:bg-app 无 `clean_orphan` 臂、`HostedCommand` 无该命令;百工侧只有 \
                  判据(facts::isolate_gate 三道闸 + facts::package_data_dir 路径组装), \
                  全用户在册探测 / 整目录指纹清点 / rename 隔离与撞名退让一行都没接 \
                  (hanxi 对照:msix_orphan.go:161-169、:215-254、:256-273)",
        flip_lines: &[
            "bg-win32/src/apppackage.rs: 补 -AllUsers 在册探测(对照 hanxi apppackage_script 的 queryallusers)",
            "bg-app: 新增隔离编排臂(三道闸 + 指纹留档 + .orphan-日期 落点)",
            "translucenttb/spec.rs: actions 里 id=\"msix.clean_orphan\" 的 served: Unwired -> Wired",
        ],
    },
];

/// 查表(缺行 = 契约与声明面分叉,测试直接红)。
pub fn wiring_for(id: &str) -> Option<&'static ActionWiring> {
    ACTION_WIRING.iter().find(|w| w.id == id)
}

/// **零托管形态的冒充词**:本家没有启停面,任何档位的话术都不许出现"已启动/已退出/已结束"。
/// (hanxi 侧的启动回执话术属**便携线** `service.go:518-519`;打包线只有激活 `LaunchMsix`。)
pub const FORBIDDEN_RUNTIME_CLAIMS: &[&str] = &[
    "已启动 TranslucentTB",
    "已退出",
    "已结束进程",
    "已重设任务栏",
    "已安装依赖",
    "依赖已补装",
    "已清理孤儿数据",
    "已删除残留",
];

/// **未接线的两颗钮**不许出现的结果词(假入口的镜像形态:档案 #32)。
pub const FORBIDDEN_UNWIRED_CLAIMS: &[&str] = &["已完成", "已删除", "已重装", "已恢复"];

// ---------------------------------------------------------------------------
// 渠道安全闸的**本家档位表**(话术层;执行面唯一真闸在装配根)
// ---------------------------------------------------------------------------

/// 商店签名字面值(对照 `bg_win32::apppackage::Package::SIGNATURE_STORE`)。
pub const SIGNATURE_STORE: &str = "Store";
/// 直装签名字面值(白名单**唯一**放行档,对照 `…::SIGNATURE_SIDELOAD`;
/// 2026-12-06 `RealPackageGate` 真机取证谱:EarTrumpet 直装件 = `Developer`,
/// NanaZip/TranslucentTB 商店件 = `Store`)。
pub const SIGNATURE_SIDELOAD: &str = "Developer";

/// 动机的两档(与装配根 `bg_app::pkgchan::ChannelIntent` 同形:**卸注册 / 覆写**)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelIntent {
    Unregister,
    Overwrite,
}

/// 本家侧的渠道闸档位表 —— **为什么这里要有一份可离线断言的形状**:
/// 真闸在 `bg-app/src/pkgchan.rs:601-655` 的 `guard_channel`,依赖 `bg_win32::apppackage::Package`,
/// 而 `bg-modules` 不链接 `bg-win32`(边表纪律,`xtask/src/gate.rs`),所以本家的判据只能钉
/// **取值谱与话术档**:三档语义(Store 拒 / Developer 放行 / 其余"渠道未知"拒)必须与真闸逐字同谱,
/// 真闸改谱时本表与 `tests/translucenttb_spec.rs` 一起动(不允许只改一处)。
/// 返回 `Some(拒因)` = 不许动手;`None` = 放行(仅 Developer 一档)。
pub fn channel_refusal(signature_kind: &str, intent: ChannelIntent) -> Option<String> {
    let kind = signature_kind.trim();
    if kind.eq_ignore_ascii_case(SIGNATURE_STORE) {
        return Some(match intent {
            ChannelIntent::Unregister => format!(
                "这是微软商店装的商店版(SignatureKind={SIGNATURE_STORE}),百工不代卸商店版;\
                 要降级或卸载请走微软商店"
            ),
            ChannelIntent::Overwrite => format!(
                "目标包当前由微软商店注册(SignatureKind={SIGNATURE_STORE}),百工不覆写商店版;\
                 要升级或降级请走微软商店,或先在商店里卸掉再回来装"
            ),
        });
    }
    if !kind.eq_ignore_ascii_case(SIGNATURE_SIDELOAD) {
        // **空串/纯空白 = 读不到渠道**;读不到推不出"不是商店版"(档案 #32 同族:宁拒不猜)。
        // 非 Developer 的具体值(`Pseudo`/`Microsoft`/系统件…)一律同一档"渠道未知",
        // 不许因为"它不是 Store"就当 Developer 放行。
        let shown = if kind.is_empty() {
            "读不到(空值)".to_string()
        } else {
            format!("实测值 {kind:?}")
        };
        return Some(format!(
            "渠道未知:签名种类{shown},既不是百工直装能产出的 {SIGNATURE_SIDELOAD} \
             也不是明确的商店版;为避免误动商店版,本次不执行"
        ));
    }
    None
}

/// 渠道档位的三态标签(供测试穷举,也供装配根做覆盖检查:每档都要有话)。
pub fn channel_label(signature_kind: &str) -> &'static str {
    let kind = signature_kind.trim();
    if kind.eq_ignore_ascii_case(SIGNATURE_STORE) {
        "store"
    } else if kind.eq_ignore_ascii_case(SIGNATURE_SIDELOAD) {
        "sideload"
    } else if kind.is_empty() {
        "unknown-empty"
    } else {
        "unknown-other"
    }
}

// ---------------------------------------------------------------------------
// 本机红线(只读实测,不是动作靶)
// ---------------------------------------------------------------------------

/// 2026-12-06 只读实测:本机在册 TranslucentTB 的版本与渠道。
/// **这条是"本家真机装卸用例一律不可用"的凭据**,不是可操作状态。
pub const LOCAL_INSTALLED_VERSION: &str = "2026.4.0.0";
/// 同上:`Get-AppxPackage` 回查的 `SignatureKind`(商店装)。
pub const LOCAL_INSTALLED_SIGNATURE: &str = "Store";
/// 本机在册的框架包快照(2026-12-06 只读实测,含**同名多份**与**前缀同族但不同包**的
/// `Microsoft.UI.Xaml.CBS` 陷阱档)。给 [`dep_status`] 的判据当对照样本。
pub const LOCAL_MEASURED_FRAMEWORKS: &[(&str, &str, &str)] = &[
    ("Microsoft.VCLibs.140.00.UWPDesktop", "14.0.33728.0", "x64"),
    ("Microsoft.VCLibs.140.00.UWPDesktop", "14.0.33728.0", "x86"),
    ("Microsoft.VCLibs.140.00", "14.0.33519.0", "x64"),
    ("Microsoft.VCLibs.140.00", "14.0.33519.0", "x86"),
    ("Microsoft.UI.Xaml.2.8", "8.2501.31001.0", "x86"),
    ("Microsoft.UI.Xaml.2.8", "8.2511.26001.0", "x64"),
    ("Microsoft.UI.Xaml.CBS", "8.2305.16002.0", "neutral"),
];

/// 由 [`LOCAL_MEASURED_FRAMEWORKS`] 造样本(测试与文档共用;真机上这份由装配根查询给出)。
pub fn local_measured_packages() -> Vec<InstalledPackage> {
    LOCAL_MEASURED_FRAMEWORKS
        .iter()
        .map(|(name, version, arch)| InstalledPackage {
            name: (*name).to_string(),
            version: (*version).to_string(),
            architecture: (*arch).to_string(),
            // 实测这一族全是 `IsFramework=True`(含 CBS,它是系统侧 XAML 框架包,
            // 陷阱不在"是不是框架包",而在"名字前缀同族但不是 2.8")
            is_framework: true,
        })
        .collect()
}
