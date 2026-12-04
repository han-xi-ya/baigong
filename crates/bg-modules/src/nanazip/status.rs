//! 三态判定链(2026-12-04 从 `mod.rs` 拆出,收方言预算 ≤300 行)。
//!
//! **拆的是文件,不是判据**:类型、话术、闸序一字未改;`mod.rs` 继续 re-export,
//! 装配根与测试的引用面(`crate::nanazip::PackageStatus` 等)不变。PLAN 的方言超预算
//! 处置顺序就是「先拆子文件,再拆 spec 能吃掉的差异,最后才谈破例」。

use bg_artifact::packagecache::CachedPackage;
use bg_artifact::spec::PackageIdentity;
use bg_artifact::versioncmp::Version;
use serde::{Deserialize, Serialize};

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
        Self {
            registered,
            cached: cached.iter().map(|c| c.version.clone()).collect(),
        }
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
                format!(
                    "已缓存未安装:已下载并核验 {} 个安装包,但尚未部署进系统",
                    self.cached.len()
                )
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
