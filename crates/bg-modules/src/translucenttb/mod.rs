//! translucenttb —— 方言层(**第二家包渠道形态**;D36/D52)。
//!
//! 分工与 nanazip 同档:通用面零复刻 —— 列表/下载 = [`bg_artifact::fetch`],
//! 可信缓存与双层核验 = [`bg_artifact::packagecache`] + [`bg_artifact::msix`],
//! 部署通道 = `bg_win32::apppackage`,三态类型与摘要硬闸**直接复用**第一家
//! (`crate::nanazip::{PackageStatus,Gap,Registration,TriState,hard_sha256,Candidate}`)
//! —— 本家不另造第二套三态、第二套 hex 闸(档案 #2)。
//! 留在本方言里的只有本家特有的四件:**入列闸的形制**(年份 tag + 恒定资产名 + 尺寸闸,
//! 与 NanaZip 的"名含版本"完全不同)、**tag↔包注册版本的归一**、**零进程/零唤窗/零依赖安装
//! 三条通道常量**、以及**框架包与孤儿数据的判据**(`facts.rs`)。
//!
//! **接线进度、通用面三处缺口(资产名/版本形状/回查归一)与逐条出处长文只写一处:
//! 见 `spec.rs` 头注**(本文件 ≤300 行是 xtask dialect 闸,只数 mod.rs;超预算的处置顺序
//! 是「再拆子文件」,绝不是删判据注释)。
//! **零副作用**:不发 PowerShell、不装/卸/激活、不写注册表、不建快捷方式、不动孤儿目录;
//! 网络只在 [`Module::update_check`] 走引擎 fetch。

pub mod facts;
pub mod spec;

use bg_artifact::fetch::Release;
use bg_artifact::spec::Spec;

use crate::nanazip::hard_sha256;
// 候选形状与三态链同为家族共享档:本家只 re-export,不另造第二份类型
// (第二套 Candidate 字段=第二套入列语义,档案 #2)。
pub use crate::nanazip::Candidate;
use crate::trait_::{Module, ModuleKind, UpdateInfo};

/// 三态判定链与注册快照类型 = **家族共享档**,单源在 `crate::nanazip::status`
/// (2026-12-04 拆文件、2026-12-06 装卸链落地时都按"通用面挂装配根 + 单源在第一家"的
/// 现状收口)。本家只 re-export,不复制类型定义:第二家再抄一份三态,
/// 装配根就会出现"两家各说各的已装态"。
/// **欠账如实登记**:这套类型今天仍住在 nanazip 方言里,提升到
/// `bg_artifact::pkgstatus` 时本行与 `pkgchan.rs:36` 一起改,别留第二处引用。
pub use crate::nanazip::{Gap, PackageStatus, Registration, TriState};

/// Spec 公开访问器(装配根/UI/测试单源,同 nanazip/airsnip 形态)。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// 入列被拒的原因(逐闸可分辨;闸序见 [`candidate`])。
///
/// 本家的五重闸 = Draft ∥ Prerelease ∥ **非年份 tag**(`YYYY.N`,hanxi `version/remote.go:49-50`)
/// ∥ **精确名不等于 `bundle.msixbundle`**(`version/msix.go:36,65-75`:便携 zip、
/// `TranslucentTB-setup.exe`、`.appinstaller`、`winui-*.appx`/`vclibs-*.appx`、
/// 2020.2 的散装 `TranslucentTB-package.msix`/`vclibs.msix` 与 `*.appxsym` 一概不认)
/// ∥ 声明字节 ≤0(`version/msix.go:92` `arch.Size <= 0` ⇒ 不入列)
/// ∥ 官方摘要缺失/不合规(`version/remote.go:154-158、175-178` 的「无摘要不入列」同纪律)。
/// NanaZip 那份没有 `ZeroSize` 档(它的尺寸闸在引擎列表层),**这不是同一套闸的两个名字**,
/// 别拿 `nanazip::Rejection` 顶替本家的档位表。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    /// 第 1 重 Draft 已由引擎 `fetch::parse_releases_body` 剔除(`Release` 无 draft 字段即证据)
    Draft,
    Prerelease,
    /// tag 不是 `YYYY.N` 两段年份号(不是 NanaZip 那套四段号!)
    TagShape,
    /// 该 release 没有名为 `bundle.msixbundle` 的资产
    MissingAsset,
    /// 资产声明字节缺失或非正(下载层无从设上限,宁缺毋假)
    ZeroSize,
    /// GitHub `digest` 缺失/非 64 位小写 hex
    Digest,
}

/// 单条 release 的打包线入列判定(第 2~6 重;Draft 重已由引擎吃掉)。
///
/// 产物复用家族共享的 [`Candidate`] 形状(`version` 存**上游 tag 原值** `2026.4`,
/// 不是四段包版本 —— 版本表直显原 tag 的判据在 `bg_artifact::fetch::Release::tag` 文档;
/// 要喂给部署链的期望版本请过 [`registry_version`])。
pub fn candidate(r: &Release) -> Result<Candidate, Rejection> {
    if r.pre_release {
        return Err(Rejection::Prerelease);
    }
    let tag = if r.tag.is_empty() {
        r.version.as_str()
    } else {
        r.tag.as_str()
    };
    if !facts::is_year_tag(tag) {
        return Err(Rejection::TagShape);
    }
    // 精确名全等(hanxi `version/msix.go:70` `strings.EqualFold(a.Name, msixAssetName)`:
    // **大小写不敏感**,与 NanaZip 的逐字全等差一档;glob 预筛走 AssetRule::Msix 同一串)
    let Some(asset) = r
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(facts::MSIX_ASSET_NAME))
    else {
        return Err(Rejection::MissingAsset);
    };
    if !matches!(asset.size, Some(n) if n > 0) {
        return Err(Rejection::ZeroSize);
    }
    let Some(sha256) = hard_sha256(asset.digest.as_deref()) else {
        return Err(Rejection::Digest);
    };
    Ok(Candidate {
        version: tag.to_string(),
        asset: asset.name.clone(),
        browser: asset.browser.clone(),
        size: asset.size,
        sha256,
    })
}

/// 版本表入列集(只过滤不改序;降序由 `fetch::sort_releases` 负责)。
///
/// **消费点(2026-12-06 批 B 起)**:装配根按方言分派调这里 ——
/// `bg-app/src/pkgchan.rs::package_dialect` → `gate_candidates`(唯一 id→方言 名单处,
/// 未登记的包渠道 id 一律拒,不兜底走第一家那把尺)。
/// 改分派之前这里"有实现、零消费点",而 `bootstrap.rs` 对所有包渠道一律调
/// `bg_modules::nanazip::gate_releases`(四段 tag + `NanaZip_*`),会把本家**全部**候选挡光。
/// 两份闸现在各管各家、由同一条分派对账(不是档案 #2 的"同一事实两处表达":
/// 本家闸比第一家多一重"声明尺寸>0",删任何一边都是少一重判据)。
pub fn gate_releases(list: &[Release]) -> Vec<Candidate> {
    list.iter().filter_map(|r| candidate(r).ok()).collect()
}

/// 发布号 → 包注册里的四段版本(`2026.4` → `2026.4.0.0`)。
///
/// 出处三条(2026-12-06 实测,全部互证):hanxi `service.go` InstallMsix 传
/// `ExpectedVersion: version + ".0.0"`(注释点名上游 `update-version.ps1` 的
/// `tag + commits_since_tag(=0) + ".0"`);`bundle.msixbundle@2026.4` 中央目录条目名
/// `AppPackage_2026.4.0.0_x64.msix`;appinstaller `<MainBundle Version="2026.4.0.0">`。
/// **不合形的 tag 一律回 None**,不硬拼一个看着像的数。
pub fn registry_version(tag: &str) -> Option<String> {
    facts::is_year_tag(tag).then(|| format!("{}{}", tag.trim(), facts::REGISTRY_VERSION_SUFFIX))
}

/// 在册版本 ↔ 发布号的**等价判定(本方言的展示/对账口径)**。
///
/// 百工的 `apppackage` 回查是**区分大小写的字符串全等**(`bg-win32/src/apppackage.rs:550`
/// 脚本侧 `-cne`、`:1113` Rust 侧 `!=`),而本家账上存两段发布号 ⇒ 不归一就永假。
/// hanxi 侧同一条由 `normalizeMsixVersion` 双向收口(`service.go` queryMsixState /
/// InstallMsix 回查两处,`models.go:33-34` 把包版本归到发布号两段)。
///
/// **2026-12-06 批 B 的分工**(两处口径不重复、各管一件事,档案 #2 的对账由测试钉):
/// - **装链的成功判定**不用本函数:引擎在 `PackageCache::plan_install` 里用
///   `bg_artifact::msix::package_version(tag, tag_segments)` 把**期望值**补成四段,
///   再交给 `apppackage` 严格全等 —— 比本函数**更严**(见下条),因为回查问的是
///   "装上的包是不是那一版",不是"像不像那一版";
/// - 本函数答的是"系统里在册的 `2026.4.0.0` 对应版本表里哪一行 `2026.4`"
///   (= hanxi `models.go:33-34` 的列表比较口径),装配根的版本表/雷达用得上它。
/// - 两口径对**上游真实形制**(`.0.0` 补齐)给出同一个答案;唯一分叉是
///   `2026.4.1.0` 这类"前两段相同、后两段非零"的包:本函数判等(截两段),
///   引擎判不等(整四段全等)。分叉是**故意取严**,判据见
///   `crates/bg-modules/tests/translucenttb_spec.rs::registry_normalization_agrees_with_the_engine_gate`。
pub fn registered_equals_release(package_version: &str, tag: &str) -> bool {
    let tag = tag.trim();
    let got = package_version.trim();
    !got.is_empty()
        && (got == tag
            || facts::normalize_release_version(got) == tag
            || registry_version(tag).as_deref() == Some(got))
}

/// **百工新增的雷达判定**(hanxi 的 `CheckUpdate` 只走**便携线**:`version/check_update.go:51`
/// 比的是便携已装与远程列表;打包线没有雷达,已装真相在 `GetMsixState` 里)。
/// `registered` 必须是装配根的**包注册查询**结果(未安装 = `None` ⇒ 不点亮;
/// 查询失败必须回 Err,不许拿 `None` 冒充"没装")。
pub fn radar_hit(registered: Option<&str>, list: &[Release]) -> Option<(String, String)> {
    use bg_artifact::versioncmp::Version;
    let installed = registered.map(str::trim).filter(|s| !s.is_empty())?;
    let top = gate_releases(list).into_iter().next()?;
    let want = registry_version(&top.version).and_then(|v| Version::parse(&v))?;
    let got = Version::parse(installed)?;
    // 只在"远端那版按数字位确实更新"时点亮:不等但更小(降级)不算更新,归一相等也不算更新
    (want > got).then(|| (installed.to_string(), top.version))
}

/// **终结通道 = 无**(与第一家同判据):`hosts_process=false` ⇒ 零 JobObject、零句柄,
/// 激活拉起的进程在百工的句柄体系外,既看不见也绝不按名强杀。
/// 读到 `None` 要把"退出/结束进程"整块 UI 拿掉,而不是灰掉。
pub const KILL_CHANNEL: Option<&str> = None;
/// **唤窗通道 = 无**。本家的理由与第一家不同,须说准:
/// hanxi `module.go:8-9` 原话「上游全部设置 UI 就在系统托盘 XAML 飞控(**无主设置窗口**),
/// 故本模块没有"唤窗"」。`instance/close_windows.go:22-27` 的 `TrayWindow` 类窗是
/// **WM_CLOSE 目标**(优雅退出用),不是可唤的主窗 ⇒ `has_main_window=false`、
/// `process.window_class/window_title_like` 一律不填(填了就等于向 UI 许诺一颗唤窗钮)。
pub const WINDOW_CHANNEL: Option<&str> = None;
/// **"重设任务栏状态"通道 = 本轮不实施**。hanxi `service.go` `ResetState` 与
/// `instance/messenger.go:9-29`:便携版经单实例互斥体协议二次无参拉起 → 主实例收到
/// `TTB_NewInstanceStarted` 后重放配置(等价托盘菜单 "Reset dynamic state");
/// 打包线的等价物是**再激活**(`instance/adoption.go:50-55` 原注:WindowsApps 镜像受包目录
/// ACL 限制不可直接 spawn,再激活即信使等价物)。
/// ⇒ 本形态**不新增动词**:再激活就是 `HostedCommand::Activate`(通用命令),
/// 声明一颗"重设状态"钮等于许诺一条百工今天没有独立通道的能力。
pub const STATE_RESET_CHANNEL: Option<&str> = None;
/// **框架包安装通道 = 无**(只查不装,判据与话术在 `facts::framework_copy`)。
/// hanxi 侧零安装路径:`version/msix.go:65-75` 只认 `bundle.msixbundle`(winui/vclibs 的
/// `.appx` 一概不认),`platform/apppackage/api.go:37-38` 的 `-DependencyPath` 字段位在
/// 脚本侧保留但未接线(百工 `bg-win32/src/apppackage.rs:206-210` 同注)。
/// 装配根要接的是**检测**(`facts::check_framework_deps`),不是安装。
pub const DEPENDENCY_INSTALL_CHANNEL: Option<&str> = None;

#[derive(Default)]
pub struct Translucenttb {
    // 三态数据由装配根提供(包注册查询要 bg-win32);方言只给纯判据,同 nanazip 零方言形态
    _priv: (),
}

#[async_trait::async_trait]
impl Module for Translucenttb {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(spec())
    }
    /// 雷达面(**百工新增**,理由同第一家)。诚实边界:方言拿得到远端列表与闸,
    /// **拿不到包注册**(那在 bg-win32),故 `installed` 恒 `None` = "已装真相未知",
    /// 绝不拿缓存版本或商店版回查值冒充百工装的那一份;装配根回填后交给 [`radar_hit`]。
    async fn update_check(
        &self,
    ) -> Result<Option<UpdateInfo>, Box<dyn std::error::Error + Send + Sync>> {
        let list = bg_artifact::fetch::releases(&spec().source).await?;
        let Some(top) = gate_releases(&list).into_iter().next() else {
            return Ok(None); // 全被闸掉:没有可追的 stable,不谎报
        };
        Ok(Some(UpdateInfo {
            installed: None,
            latest: top.version,
            is_pre: false,
            notes: Some(
                "入列闸:非 Draft ∧ 非 Prerelease ∧ 年份 tag(YYYY.N)∧ 精确名 bundle.msixbundle \
                 ∧ 尺寸>0 ∧ GitHub sha256 合规"
                    .into(),
            ),
        }))
    }
}

crate::register_module!(spec::ENTRY, Translucenttb);
