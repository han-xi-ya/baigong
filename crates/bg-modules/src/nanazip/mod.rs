//! nanazip —— 方言层:只写**包渠道形态特有**的语义(三态判定链、卸载/删缓存两动作、AUMID
//! 激活与终结红线、stable 入列闸)。通用面零复刻:列表/下载 = [`bg_artifact::fetch`],可信缓存
//! + 双层核验 = [`bg_artifact::packagecache`] + [`bg_artifact::msix`],部署通道 = `bg_win32::apppackage`。
//! **零副作用**:不发 PowerShell、不装/卸/激活、不写注册表、不建快捷方式、不弹窗;网络只在
//! [`Module::update_check`] 走引擎 fetch。接线点清单、摘要硬闸与展示档的分层论证、各闸的 hanxi
//! 出处全文见 `spec.rs`(方言 ≤300 行是 xtask dialect 闸,长文只写一处)。
//! **不覆写 `rpc`**:差异全是数据(Spec 直读)或纯函数(装配根直调),无 RPC 投影的行为面;
//! `Spec::actions` 的 `packages.remove_cache` 由装配根在 `hosted_action` 截获并调 [`remove_cached`]。

pub mod spec;

use std::path::Path;

use async_trait::async_trait;
use bg_artifact::fetch::Release;
use bg_artifact::packagecache::{self, CachedPackage, InstallPlan, PackageCache};
use bg_artifact::spec::{PackageIdentity, Residue, Spec};
use bg_artifact::versioncmp::Version;
use bg_artifact::Result as ArtifactResult;
use serde::{Deserialize, Serialize};

use crate::trait_::{Module, ModuleKind, UpdateInfo};

/// Spec 公开访问器(装配根/UI/测试单源,同 airsnip/flclash 形态)。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// 包注册快照,由装配根从 `bg_win32::apppackage::query` 的 `Package` 映射(字段同名直读)。
/// **查询失败必须回 Err,不许拿 `None` 冒充"未安装"**(把"不知道"说成"没装"即谎报)。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Registration {
    pub name: String,
    pub family: String,
    pub publisher: String,
    pub version: String,
    pub package_full_name: String,
}

impl Registration {
    /// 身份三元组全等 = 同一条命;**大小写敏感**(同 `bg_win32::apppackage::Package::
    /// matches_identity` 的 `-ceq`)。framework/资源包排除留在查询侧;`version` 不是身份。
    pub fn matches(&self, id: &PackageIdentity) -> bool {
        self.name == id.package_name
            && self.family == id.package_family
            && self.publisher == id.publisher
    }
}

/// 三态。**缓存与注册是两条独立命**,没有"缓存 + 未装 = 已装"的合并:hanxi 卸载后缓存仍在
/// (`service.go:166,348`),拿目录当已装必然说谎(§5 反例、MODULES.md:60,134)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TriState {
    NotInstalled,
    /// 有缓存、无注册:包已下载并核验通过,但**没装进系统**
    CachedOnly,
    Registered,
}

/// 目标版本与在册版本的关系(§4.6 降级双闸的输入)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Gap {
    /// 无注册:这是安装,不是升降级
    NotRegistered,
    /// 全等(`Msix::version_equal_gate` 的成功态)
    Equal,
    Upgrade,
    /// 更低 ⇒ 显式 allow_downgrade + 部署前竞态复查询;Unknown = 版本串解析不了,不猜序
    Downgrade,
    Unknown,
}

/// 缓存轴 + 注册轴的合并视图 = 三态判定链的输入(两轴各来自引擎与装配根,方言不查系统)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageStatus {
    pub registered: Option<Registration>,
    /// 引擎 `list_cached` 的产物(复验不过的条目不在这里:宁缺毋假)
    pub cached: Vec<String>,
}

impl PackageStatus {
    pub fn new(registered: Option<Registration>, cached: &[CachedPackage]) -> Self {
        Self { registered, cached: cached.iter().map(|c| c.version.clone()).collect() }
    }
    /// 判定链:注册优先(唯一真相);缓存只在无注册时把"未安装"抬成"已缓存"。
    pub fn state(&self) -> TriState {
        match (&self.registered, self.cached.is_empty()) {
            (Some(_), _) => TriState::Registered,
            (None, false) => TriState::CachedOnly,
            (None, true) => TriState::NotInstalled,
        }
    }
    /// 三态文案单源(§7 判据 5):`CachedOnly` 明说"没装进系统"(台账反例的正面写法);
    /// `Registered` 恒附"运行中不可知"——无 JobObject/探活,外部实例不可见也不分档(§5、:1403)。
    pub fn phrase(&self) -> String {
        let v = self.registered.as_ref().map(|r| r.version.as_str());
        match self.state() {
            TriState::NotInstalled => "未安装(本机无包注册)".to_string(),
            TriState::CachedOnly => {
                format!("已缓存未安装:已下载并核验 {} 个安装包,但尚未部署进系统", self.cached.len())
            }
            TriState::Registered => format!(
                "已注册{};是否在运行不可知(不托管进程,外部实例不进状态表)",
                v.map(|v| format!(" v{v}")).unwrap_or_default()
            ),
        }
    }
    /// 目标版本相对在册版本的升降级(数值分段比较,不用字典序:0.10 < 0.9 的陷阱)。
    pub fn gap(&self, target: &str) -> Gap {
        let Some(reg) = &self.registered else {
            return Gap::NotRegistered;
        };
        let (got, want) = (Version::parse(&reg.version), Version::parse(target));
        let (Some(got), Some(want)) = (got, want) else {
            return Gap::Unknown;
        };
        match want.cmp(&got) {
            std::cmp::Ordering::Greater => Gap::Upgrade,
            std::cmp::Ordering::Equal => Gap::Equal,
            std::cmp::Ordering::Less => Gap::Downgrade,
        }
    }
}

/// 可信缓存视图(`versions/nanazip/packages/`,hanxi manager.go:31)。零 IO:只派生路径与槽。
pub fn cache(versions_root: &Path) -> ArtifactResult<PackageCache> {
    PackageCache::new(versions_root, spec().id)
}
/// 部署计划:复验全链(含**前置架构闸** `msix::matches_local_arch`,§3)通过后一次给全部事实。
/// 缓存轴 = `PackageCache::list_cached(&spec::identity())`;租约/复核/装后回查全在引擎四件里。
pub fn plan(c: &PackageCache, version: &str, allow_downgrade: bool) -> ArtifactResult<InstallPlan> {
    c.plan_install(version, &spec::identity(), allow_downgrade)
}
/// **删缓存**(与卸载无关的第二动作,两钮两文案,§7 判据 5):互斥与幂等全在引擎——抢写槽、
/// 任何包操作在途即拒(hanxi service.go:208-221),`Ok(false)` = 本来就没有。
pub fn remove_cached(c: &PackageCache, version: &str) -> ArtifactResult<bool> {
    c.remove_cached(version)
}
/// 卸载动作的文案(必须与删缓存不同)。残留档被改动时照实吐待复核字面,不硬凑谎话。
pub fn uninstall_copy() -> String {
    match spec().install_channel.residue() {
        Residue::PackageUnregisterKeepCache => {
            "卸载:仅回收当前用户的包注册;安装包缓存保留,重装不必重下".to_string()
        }
        other => format!("残留档已改为 {other:?},本模块话术需重新实证"),
    }
}

/// 入列被拒的原因(逐闸可分辨)。三重闸 = Draft ∥ Prerelease ∥ 非四段 tag(`remote.go:169`),
/// 再加精确名闸(`NanaZip_<tag>.msixbundle`)与摘要硬闸(`remote.go:49-58,183-187`);缺一重都
/// 不许省(取证 §9.9:同 release 并列挂着 `NanaZip_*` 与 `NanaZipPreview_*`,单挡一重会漏)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    /// 第 1 重 Draft 已由引擎 `fetch::parse_releases_body` 剔除(`Release` 无 draft 字段即证据)
    Draft,
    Prerelease,
    TagShape,
    MissingAsset,
    Digest,
}

/// 一条可安装候选(入列即代表三重闸 + 精确名 + 摘要硬闸全过)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub version: String,
    pub asset: String,
    pub browser: Option<String>,
    pub size: Option<u64>,
    /// GitHub digest 剥前缀后的小写 64 位 hex(缓存写入的信任根)
    pub sha256: String,
}

/// **摘要硬闸**:剥 `sha256:` 后过 `^[0-9a-f]{64}$`(hanxi remote.go:29,34)。与
/// `releaseinfo::digest_grade` 刻意不同(分级器容忍大写 hex 做展示档);同引擎写入层私有
/// `check_sha256_shape` 判据,分层论证见 `spec.rs` update 注释。
pub fn hard_sha256(digest: Option<&str>) -> Option<String> {
    let raw = digest.map(str::trim).filter(|s| !s.is_empty())?;
    let hex = raw.strip_prefix("sha256:").unwrap_or(raw);
    let ok = hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    ok.then(|| hex.to_string())
}

/// 单条 release 的入列判定(三重闸的第 2/3 重 + 精确名 + 摘要硬闸;Draft 重已由引擎吃掉)。
pub fn stable_candidate(r: &Release) -> Result<Candidate, Rejection> {
    if r.pre_release {
        return Err(Rejection::Prerelease);
    }
    // tag 原文优先(hanxi 用 item.TagName 构资产名);站点来源无 tag 时回落归一化值
    let tag = if r.tag.is_empty() { r.version.as_str() } else { r.tag.as_str() };
    if packagecache::check_version_shape(tag).is_err() {
        return Err(Rejection::TagShape);
    }
    let want = bg_artifact::msix::expected_asset_name(tag);
    let Some(asset) = r.assets.iter().find(|a| a.name == want) else {
        return Err(Rejection::MissingAsset);
    };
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
pub fn gate_releases(list: &[Release]) -> Vec<Candidate> {
    list.iter().filter_map(|r| stable_candidate(r).ok()).collect()
}

/// **百工新增的雷达判定**(hanxi 没接 `UpdateChecker`,PLAN_REMAINING_WORK.md:60,178,184)。
/// `registered` 必须由装配根的包注册查询给出;`None` = 未安装 ⇒ 不点亮(雷达只管"有更新",
/// 安装入口在版本表,同引擎 radar 口径)。返回 `(已装, 可追的最新版)`。
pub fn radar_hit(registered: Option<&str>, list: &[Release]) -> Option<(String, String)> {
    let raw = registered?;
    let cur = Version::parse(raw)?;
    let mut best: Option<(Version, String)> = None;
    for c in gate_releases(list) {
        let Some(v) = Version::parse(&c.version) else {
            continue; // 已过形状闸,理论不可达;真解析不了就跳过,不猜
        };
        if v > cur && best.as_ref().is_none_or(|(bv, _)| v > *bv) {
            best = Some((v, c.version));
        }
    }
    best.map(|(_, to)| (raw.to_string(), to))
}

/// 激活命令的形状(等价点开始菜单磁贴);执行由装配根经 `bg_win32::apppackage::activate` 完成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activation {
    pub exe: &'static str,
    /// `shell:AppsFolder\<family>!<app_id>`(引擎脚本 `apppackage.rs:536` 同形)
    pub arg: String,
    pub aumid: String,
}

/// AUMID 构造 + 注入面校验(镜像 `bg_win32::apppackage::{validate_identity, validate_app_id}`:
/// 三元组拒空白与 `*?` `\r\n`;AppID 拒空白与 `!` `\` `/` `\r` `\n`)。**额外一闸(百工新增)**:
/// FamilyName 含 `!` 会让 AUMID 分隔符不唯一(hanxi 因身份是包内常量没查它)。
pub fn activation(id: &PackageIdentity) -> Result<Activation, String> {
    let trio = [("包名", &id.package_name), ("包族名", &id.package_family), ("发布者", &id.publisher)];
    for (what, v) in trio {
        if v.trim().is_empty() {
            return Err(format!("{what}为空,无从激活"));
        }
        if v.contains(['*', '?', '\r', '\n']) {
            return Err(format!("{what}含非法字符(通配/换行一律拒)"));
        }
    }
    if id.package_family.contains('!') {
        return Err("包族名含 !,AUMID 分隔符不唯一".to_string());
    }
    let app = &id.main_app_id;
    if app.trim().is_empty() || app.contains(['!', '\\', '/', '\r', '\n']) {
        return Err("应用标识无效(拒 ! \\ / 换行:注入面)".to_string());
    }
    let aumid = format!("{}!{app}", id.package_family);
    Ok(Activation { exe: "explorer.exe", arg: format!("shell:AppsFolder\\{aumid}"), aumid })
}

/// **终结通道 = 无**(§5 红线):激活拉起的进程在 JobObject 与句柄体系外,百工既看不见也绝不
/// 按名强杀;读到 `None` 就要把"退出/结束进程"整块 UI 拿掉(不是灰掉)。
pub const KILL_CHANNEL: Option<&str> = None;
/// **唤窗通道 = 无**:hanxi 裁决「MSIX 安装管理型无主窗」(TROUBLESHOOTING.md:1413)。
pub const WINDOW_CHANNEL: Option<&str> = None;

#[derive(Default)]
pub struct Nanazip {
    // 三态数据由装配根提供(包注册查询要 bg-win32);方言只给纯判据,同 airsnip 零方言形态
    _priv: (),
}

#[async_trait]
impl Module for Nanazip {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(spec())
    }
    /// 雷达面(**百工新增**)。诚实边界:这里拿得到远端列表与闸,**拿不到包注册**(那在
    /// bg-win32),故 `installed` 恒 `None` = "已装真相未知",绝不拿缓存版本冒充已装;
    /// 装配根回填后交给 [`radar_hit`] 判点亮。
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
            notes: Some("入列闸:非 Draft ∧ 非 Prerelease ∧ 四段 tag ∧ 精确名 ∧ GitHub sha256 合规".into()),
        }))
    }
}

crate::register_module!(spec::ENTRY, Nanazip);
