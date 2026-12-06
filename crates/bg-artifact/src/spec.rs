//! Spec —— 一个托管模块的全部差异面(ARCHITECTURE §3)。
//! 35 份复制粘贴塌缩成 35 份数据:能进 spec 的绝不进代码。

use serde::{Deserialize, Serialize};

/// 版本列表来源。
///
/// **多版本源的表达位就是这个 `Channels` 变体**:一个模块有两个上游渠道时,
/// 每渠道自带 `source`(可各自指向不同 owner/name 或站点)与 `radar`,
/// 于是"两个渠道在版本表里可分辨、不混成一个列表"(TASKS-MEDIA §4 判据 5)
/// 与"雷达只认其中一条"(D11)同时成立,不必再往 [`Spec`] 顶层加字段。
/// 实证:hanxi recordly「双通道版本管理」(recordly/module.go:45 描述原文),
/// stable 与 beta 同仓两个 tag 族(remote.go:24-25 单仓 repoOwner/repoName,
/// remote.go:55「Recordly 的 beta 通道(v1.3.5-beta.2)是真实可用的发布资产」、
/// remote.go:138「缓存恒存全量(stable+beta)」),而更新雷达只认 stable
/// (check_update.go:20-21「预发布通道(IsPre)不参与更新判定……beta 追新不该给用户普遍点亮信号」)。
/// openidea 的 stable/nightly 同形(hanxi openidea/version/remote.go:233-238)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Source {
    /// GitHub Releases(owner/name + asset 正则)
    Github { owner: String, name: String },
    /// 官网列表页(HTML 链接扫描;snipaste 型)+ 可选校验清单(sha1.txt 类)
    Site {
        feed_url: String,
        manifest_url: Option<String>,
    },
    /// 多通道(stable/nightly,如 openidea;双通道形态直接受益)
    Channels { channels: Vec<Channel> },
    /// 服务型无版本面(仅钉版本安装,如 piik/douzy)
    None,
}

/// 一个上游发布渠道(多源模块的成员,见 [`Source::Channels`])。
///
/// **同仓双通道才算 recordly 的真实形态**(MediaFacts 复核结论,非双仓库):
/// 两个渠道共用一个 GitHub 仓库与**同一枚恒定资产名**
/// `installerAssetName = "recordly-windows-x64.exe"`(recordly/version/remote.go:36),
/// 区分点只在 **tag 后缀** —— `semverTag` 同时收 `vX.Y.Z` 与 `vX.Y.Z-pre.N`
/// (remote.go:55-59「Recordly 的 beta 通道(v1.3.5-beta.2)是真实可用的发布资产…
/// 通道过滤在 IsPre 标记层面完成,而非在 tag 格式层面一刀切」),
/// 预发布判定双依据取或 `r.Prerelease || tag 含 "-"`(remote.go:227-229)。
/// 因此 `source` 两渠道填同一个 Github 目标,**靠 [`Channel::tag_glob`] 分流**;
/// "用户可切换并持久化"属运行期状态(store/账本),不进 Spec —— 这里只声明有哪些渠道。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    /// 渠道名。实证取值:"stable" / "nightly"(hanxi openidea)、"stable" / "beta"
    /// (hanxi recordly,tag 形如 `v1.3.5-beta.2`,remote.go:55-56)。
    /// **版本表要按它分列可辨**,不许把两渠道摊平成一张列表(TASKS-MEDIA §4 判据 5)
    pub name: String,
    /// 该渠道自己的来源:同仓不同 tag 族(recordly/openidea)两渠道填同一个目标,
    /// 真两个上游时各填各的 —— 两种形态本字段都能表达,不必再加结构
    pub source: Source,
    /// D11:stable_only | stable_plus_pre。逐渠道独立,
    /// recordly 的 beta 入列但不普遍点亮雷达(check_update.go:20-21)
    pub radar: RadarPolicy,
    /// 渠道归属判据:对 **tag 原文**(不剥 `v`)做大小写不敏感 glob(复用 [`glob_match`])。
    /// `None` = 不做二次过滤(单渠道模块、或该渠道就是"其余全部");
    /// recordly 的实证填法:stable = 不含 `-beta` 的规范 tag,beta = `*-beta*`。
    /// 与 `radar` 正交:本字段决定**哪些版本进这一列**,`radar` 决定这一列能不能触发更新提示
    #[serde(default)]
    pub tag_glob: Option<String>,
    /// **渠道级资产形态覆盖**。`None` = 沿用 [`Spec::asset`],即"两渠道挑包规则相同"。
    ///
    /// hanxi 未实现成渠道字段,百工新增(TASKS-PIIK.md §2 缺口:两渠道若资产形态不同,
    /// 现结构表达不了)。先说清**不需要**它的两家:recordly 两渠道共用同一枚恒定资产名
    /// `installerAssetName = "recordly-windows-x64.exe"`(recordly/version/remote.go:36),
    /// openidea 同仓同形态(openidea/version/remote.go:233-238)—— 两者都靠 `tag_glob` 分流,
    /// 本字段恒为 `None`。真正要它的是**形态本身分叉**的家族:translucenttb 的便携线是
    /// GitHub zip(`translucenttb/version/manager.go:250-254` 锚点自检收口),
    /// 第二形态线却是 `bundle.msixbundle` —— 交给 `Add-AppxPackage` 的容器,
    /// "layout/process 两栏整体失效"(取证见 docs/refactor/spec-draft-a.md:135-138、:332-333,
    /// nanazip/eartrumpet 同族)。**不许**因为两渠道形态不同就把模块拆成两个 spec id:
    /// 那样版本表、雷达、卸载面全要翻倍,而它们说的其实是同一个工具。
    #[serde(default)]
    pub asset: Option<AssetRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RadarPolicy {
    #[default]
    StableOnly,
    StablePlusPre,
}

/// 资产形态与匹配规则。pattern = 大小写不敏感 glob(`*` 通配,其余字面;零 regex 依赖)。
/// 引擎 [`AssetRule::pick`] 是唯一执行面(纪律 2:差异只进数据)。
///
/// **只说"挑哪个包",不说"怎么装"**:落位方式、已装真相、卸载残留归 [`InstallChannel`]。
/// 两者正交但相关:`InstallChannel::Msi{flow: AdminExtract}` 的取包档就是本枚举的 `Msi`
/// (piclite:资产是 MSI,装法是免提权管理提取,见 piclite/version/manager.go:461-483),
/// `Nsis` 资产配 `InstallChannel::Nsis`(recordly),`Msix` 资产配 `InstallChannel::Msix`(nanazip),
/// `InstallerOnly` 资产配 `InstallChannel::InstallerLaunch`(douzy)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AssetRule {
    /// zip 便携(airsnip: "airsnip-*-win-x64.zip")
    PortableZip {
        pattern: String,
    },
    /// **裸名恒定**的 zip 便携资产（名字里根本没有版本段）：`pick` 走两遍 ——
    /// 先按「glob ∧ 名字含版本段」，落空再按纯 glob 兜第二遍。
    ///
    /// 为什么单开一个形制而不是改 `PortableZip` 的语义：绝大多数上游**恰恰靠"版本必须在名里"
    /// 这条硬门避开「tag 与资产错位」**那一族（修订重传、多架构同名、beta 混在正式版里），
    /// 放宽默认档 = 把所有人都暴露到错版风险；而加字段又要动全部在册 spec 的字面量
    /// （今晚真踩过一次：整棵树红约 20 分钟、四家停摆）。
    /// · piik：51/53 条 release 的资产名**恒定不含版本段** ⇒ 单遍恒回「无匹配资产」，
    ///   远程下载链今天全哑，本地导入链是唯一能把东西装上的路。
    ///
    /// **第二遍只在"无通配符的精确名"上走**（`pick` 里当场判 `*`/`?`）。为什么：
    /// 带 `*` 的 pattern 兜底会把 `WindTerm_2.6.0_Prerelease_11_…` 这类预发布资产选成稳定版
    /// —— hanxi 侧靠 regex 的 `[\d.]+` 段天然挡掉，引擎只有 glob，挡不住。
    /// ⇒ windterm 那三条 tag↔资产错位的账**不由这一档解决**：它需要引擎侧新增一枚
    ///   资产名收紧位（等价的 regex/版本相等闸），而不是把硬门拆了。
    PortableZipBareName {
        pattern: String,
    },
    Portable7z {
        pattern: String,
    },
    /// RAR5(heukms,SPIKE S3)
    PortableRar5 {
        pattern: String,
    },
    /// MSI 包(keyviz / piclite)。
    /// 原注"msiexec 静默装/卸,无 version/ 目录语义"与源码不符,已纠正:
    /// hanxi piclite 走的是 `msiexec /a … /qn TARGETDIR=<stage>` **管理提取**,
    /// 免管理员、不写卸载注册表、产物仍落 `versions/` 托管目录
    /// (piclite/module.go:9-11 决策原文、piclite/version/manager.go:461-483 命令定形);
    /// keyviz 同形态(baigong docs/refactor/MODULES.md:51:「MSI **管理提取 `/a`**,
    /// 不是系统静默安装 `/i`;无远程设置协议」)。真正的 `/i /qn` 静默装是 M-C 的新通道,
    /// 归 [`InstallChannel::Msi`] 的 `SilentInstall` 档
    Msi {
        pattern: String,
    },
    /// NSIS 安装器(recordly):`/S /D=<托管目录>` 静默装(nsis_windows.go:31-33、:52),
    /// HKCU 卸载表在 hanxi 侧只当"外部安装卫兵"用(nsis_windows.go:94-131),
    /// 卸载仍是删自家目录(recordly/version/manager.go:321-325) —— 细则见 [`InstallChannel::Nsis`]
    Nsis {
        pattern: String,
    },
    /// **裸名恒定的 NSIS 安装器**（recordly 实测形制）：与 [`AssetRule::PortableZipBareName`]
    /// 同一族、同一纪律 —— 第一遍仍是"glob ∧ 名字含版本段"的**硬门一位不松**，落空才走
    /// 纯 glob 第二遍，且第二遍**只在无通配符的精确名上走**。
    ///
    /// 为什么单开一档而不是改 `Nsis` 的语义：同 `PortableZipBareName` 那条理由（默认档的
    /// "版本必须在名里"是防错版硬门；加字段又会红整棵树）。
    /// 一手实证（recordly `version/remote.go:202-236` + 2026-12-07 API 实测）：上游 49/49 个
    /// release 的安装器**同名** `Recordly-windows-x64.exe`，名字里**没有版本段** ⇒ 单遍时代
    /// 远程下载链恒回「无匹配资产」，只有本地导入链能把东西装上。
    NsisBareName {
        pattern: String,
    },
    /// MSIX:nanazip(D5)。**第一家的实证形制**:tag 四段数字 + 资产名里**带版本号**
    /// (`NanaZip_<tag>.msixbundle`,hanxi `remote.go:172`)。
    Msix {
        pattern: String,
    },
    /// MSIX 第二形制:translucenttb(D36/D52)。两件被第一家写进引擎字面量的事,
    /// 在这里**说成声明**:
    /// - **恒定资产名**:`pattern` 不含 `*`(本家 `bundle.msixbundle`,hanxi
    ///   `version/msix.go:36-40` 精确匹配),名字里没有版本位可核对 ⇒
    ///   [`AssetRule::pick`] 的"版本必须出现在名里"这一重防线**换形制**为
    ///   "资产名必须与 pattern 全等"(无星号 = 全等档,见 [`glob_match`]):
    ///   精确名本身就是防线,不是把闸摘掉;
    /// - **tag 段数**:`tag_segments` 声明上游 tag 的十进制段数(本家 2 = `YYYY.N`,
    ///   hanxi `version/remote.go:49-50`)。缓存目录段名、装前/删前的形状预检、
    ///   以及回查用的四段包版本(`msix::package_version`)全部由它派生。
    ///
    /// **为什么不往 [`AssetRule::Msix`] 上加字段**:那是第一家 spec 逐字构造的变体
    /// (`crates/bg-modules/src/nanazip/spec.rs:154`),加字段等于逼第一家去填一个它不需要的
    /// 新位;任务口径要求"新增声明位的**默认值 = 现状**、第一家不填就零差异",
    /// 新开变体才是"不填"的机械形。第二家的两处缺口后果与取证见
    /// `crates/bg-modules/src/translucenttb/spec.rs` 头注第二节。
    MsixConstAsset {
        pattern: String,
        tag_segments: usize,
    },
    /// 只有安装器:装完即走(eartrumpet 直装渠道 ~400 行方言的入口)。
    /// 同族实证:douzy 只有 NSIS 安装版无便携 zip,百工侧止步于"下载+校验+拉起向导"
    /// (douzy/module.go:9-13、service.go:145-148),执行语义见 [`InstallChannel::InstallerLaunch`]
    InstallerOnly {
        pattern: String,
    },
}

impl AssetRule {
    /// glob 模式(各变体统一取法;InstallerOnly 无资产面时为提示串)。
    pub fn pattern(&self) -> &str {
        match self {
            AssetRule::PortableZip { pattern }
            | AssetRule::PortableZipBareName { pattern }
            | AssetRule::Portable7z { pattern }
            | AssetRule::PortableRar5 { pattern }
            | AssetRule::Msi { pattern }
            | AssetRule::Nsis { pattern }
            | AssetRule::NsisBareName { pattern }
            | AssetRule::Msix { pattern }
            | AssetRule::MsixConstAsset { pattern, .. }
            | AssetRule::InstallerOnly { pattern } => pattern,
        }
    }

    /// 从 release 资产挑下载目标:glob 匹配 + 版本号必须出现在名字里(防下错通道)。
    ///
    /// **唯一的形制例外**:[`AssetRule::MsixConstAsset`] 的上游资产名恒定不含版本号
    /// (translucenttb 的 `bundle.msixbundle`),名字里没有版本位可核对,这一重防线
    /// 在该形制下换成"**资产名必须与 pattern 全等**"(无星号 glob = 全等档):
    /// 同一 release 里并列的便携 zip、`.appinstaller`、`winui-*.appx`、`*.appxsym`
    /// 依旧一条都挑不中(`crates/bg-modules/tests/translucenttb_spec.rs` 逐条钉),
    /// 所以这不是把闸摘掉,而是把闸挪到"名必须逐字等于声明名"这一条上。
    /// 第一家(`Msix`)与所有解包形态**一个字都没改**:版本串不在名里照样挑不中
    /// (`bg-artifact/src/spec.rs` 的 `pick_requires_version_in_name` +
    /// `bg-modules/tests/piik_spec.rs::bare_asset_name_defeats_pick_but_not_the_glob`
    /// 仍是红的对偶——piik 的裸名要它自己那批去声明位上翻)。
    pub fn pick<'a>(
        &self,
        assets: &'a [super::fetch::Asset],
        version: &str,
    ) -> Option<&'a super::fetch::Asset> {
        let pat = self.pattern();
        let const_asset = matches!(self, AssetRule::MsixConstAsset { .. });
        // 裸名那一档:版本段从硬门降成优先(理由与**边界**见 `PortableZipBareName` 的注释)。
        let bare_name = matches!(
            self,
            AssetRule::PortableZipBareName { .. } | AssetRule::NsisBareName { .. }
        );
        let ver = version.trim_start_matches('v').to_lowercase();
        // 第一遍的判据**一位都不许松**:它就是把"版本必须在名里"当防错版硬门的那一遍。
        // `bare_name` 只允许打开第二遍(下面),绝不允许在第一遍里短路掉版本段——
        // 短路过的写法实测会把 `piik-9.9.9-…` 选成 `2.9.0` 的资产(判据 ③ 当场抓住)。
        match assets.iter().find(|a| {
            glob_match(pat, &a.name)
                && (const_asset || ver.is_empty() || a.name.to_lowercase().contains(&ver))
        }) {
            Some(hit) => Some(hit),
            // 第二遍只在**精确裸名**上走:pattern 里只要有 `*`/`?`,兜底就会把预发布/异架构
            // 资产选成稳定版(引擎只有 glob,挡不住 hanxi 那条 regex 挡得住的东西)。
            // 其它家落空就是"没有匹配资产",给它们兜底就是把错版说成正确(§0)。
            None if bare_name && !pat.contains('*') && !pat.contains('?') => {
                assets.iter().find(|a| glob_match(pat, &a.name))
            }
            None => None,
        }
    }

    /// **包渠道形制的唯一取法**(缓存段名形状 + 精确名派生 + 回查版本补齐三件套的输入)。
    /// 非 MSIX 资产形制 → `None`:通用面**不许拿第一家的四段/`NanaZip_` 去兜底** ——
    /// 拿别人的形制装自己的包,拒语会说成"版本不合形"这种指错地方的谎话。
    ///
    /// 第一家(`Msix`)不填任何新位 ⇒ `tag_segments = 4` = 现状;第二家填 2。
    pub fn msix_shape(&self) -> Option<MsixShape> {
        match self {
            AssetRule::Msix { pattern } => Some(MsixShape {
                tag_segments: crate::msix::PACKAGE_VERSION_SEGMENTS,
                asset_pattern: pattern.clone(),
            }),
            AssetRule::MsixConstAsset {
                pattern,
                tag_segments,
            } => (1..=crate::msix::PACKAGE_VERSION_SEGMENTS)
                .contains(tag_segments)
                .then(|| MsixShape {
                    tag_segments: *tag_segments,
                    asset_pattern: pattern.clone(),
                }),
            _ => None,
        }
    }
}

/// 包渠道(MSIX)的**形制闸参数**:缓存目录段名的形状、精确资产名的派生、
/// 部署回查用的包版本段数,三处全部从这一份取,不再在引擎里写某一家的字面量。
///
/// 来源唯一:[`AssetRule::msix_shape`]。装配根把它交给 `PackageCache::with_shape`,
/// 缓存层与编排段共用同一份形制(两处各推一次 = 档案 #2 的第二份账形状)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsixShape {
    /// 上游 tag 的十进制段数(第一家 = 4;第二家 = 2)。
    /// 取值范围 `1..=msix::PACKAGE_VERSION_SEGMENTS`,越界的声明位派生不出包版本。
    pub tag_segments: usize,
    /// 资产名 glob pattern(`*` = 版本位;无 `*` = 恒定名,见
    /// [`crate::msix::expected_asset_name_from`]）。
    pub asset_pattern: String,
}

/// 大小写不敏感 glob:`*` 任意串,其余字面。星号切段:首段前缀锚定、
/// 中段顺序 find、末段后缀锚定(无星号 = 全等)。
/// 语义限制:中段不回溯——对资产名挑选足够(真选择另有版本闸+摘要校验双保险)。
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p = pattern.to_lowercase();
    let n = name.to_lowercase();
    if !p.contains('*') {
        return p == n;
    }
    let segs: Vec<&str> = p.split('*').collect();
    let mut rest = match n.strip_prefix(segs[0]) {
        Some(r) => r,
        None => return false,
    };
    for s in &segs[1..segs.len() - 1] {
        match rest.find(s) {
            Some(i) => rest = &rest[i + s.len()..],
            None => return false,
        }
    }
    rest.ends_with(segs[segs.len() - 1])
}

/// 解包后布局定位:前缀过滤 + 锚点文件 + **多必含件自检**。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Layout {
    /// 目录名前缀过滤("openidea_"),空 = 不过滤
    pub tree_prefix: String,
    /// 锚点:解包树里必须存在的文件(相对),用于剥壳定位根目录。"Snipaste.exe" | "portable.ini"
    pub anchor: String,
    /// 锚点找不到的回退(单层包装剥离后重试)
    pub fallback: Option<String>,
    /// 必含件清单(相对落位根):每一项都在场才算落位成功,任一项缺失即**拒装**并如实报缺哪条。
    /// hanxi 未实现成字段(散在各模块 checkLayout),百工新增(TASKS-PIIK.md §2 #8)。
    /// 实证边界 —— piik 的拒装面**只有四条**(`piik/version/manager.go:464-489、:495-505`:
    /// 主 exe 非空 + `runtime/` 目录 + `runtime/native/piik-capture.exe` +
    /// `runtime/tunnel/cloudflared.exe`),**文档族只看不拒**;
    /// recordly 的对应判据是 exe + `resources/app.asar` 双锚
    /// (recordly/version/manager.go:23-24、:315-316)。
    ///
    /// **事故 #146 钉死的纪律**(docs/refactor/TROUBLESHOOTING.md:1889-1905):hanxi 曾把
    /// 上游从未存在的 `NOTICES` 钉成拒装条件 → 远程下载与本地导入自始没装成过一个版本,
    /// 而夹具照实现反推所以全绿。故本清单的每一项**只信上游真实包中央目录实测**
    /// (HTTP Range 取中央目录,逐版核对),夹具必须来自真实包,不许照实现反推。
    /// 空清单 = 只认 [`Layout::anchor`],与本字段引入前行为一致(现有 spec 全部为空)。
    #[serde(default)]
    pub required: Vec<String>,
    /// **锚点必须在落位根本体,不许剥包装目录**:true 时 [`crate::tree::locate_anchor`]
    /// 只在根上找一次,命中即用,不命中直接拒装 —— 单层包装收割与 [`Layout::fallback`]
    /// 一并失效(本位优先,`fallback` 填了也不生效,免得出现"既禁剥壳又留后门"的自相矛盾)。
    ///
    /// flclash 实证:hanxi `flclash/version/manager.go:304-313` 的 `checkLayout(staging)`
    /// 直接 `os.Stat(filepath.Join(staging, exeName))`(`exeName = "FlClash.exe"`,:23),
    /// 判据是"存在 + 非目录 + 普通文件 + 非空",原文注释
    /// 「不符即判定安装无效,调用方丢弃 staging」(:306)—— 它**从不回看子目录**,
    /// 所以包装目录里的合法 exe 也会被丢掉。这条以前只能靠 `fallback: None` 隐式表达
    /// (不填 fallback ≠ 禁止剥壳:locate_anchor 的单层扫描是无条件先跑的),不够硬,故独立成位。
    ///
    /// `false` = 允许"根目录或单层包装目录"两档定位,这是另两家的实证:
    /// airsnip `airsnip/version/manager.go:382`「%s 必须位于根目录或单层包装目录」、
    /// openidea 的包装目录靠 `tree_prefix="openidea_"` 收割。**默认 false = 现行为不变**。
    #[serde(default)]
    pub anchor_at_root: bool,
}

/// 进程托管规则(与 bg-process 共享的纯数据,不依赖 windows)。
///
/// **本结构只声明"怎么起、怎么认、怎么停",一个字节的行为都不实现**:
/// 占位符展开、端口试绑、就绪轮询、stdin 信令投递、JobObject 变体、窗口旗落地
/// 全在 bg-process / bg-win32(TASKS-PIIK.md §2 #1/#2/#3/#11/#12/#13 的归属列),
/// 本轮的接线缺口见各处 `TODO(接线)`。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessRule {
    /// 相对落位根的 exe(锚点即 exe 时同值)
    pub exe: String,
    /// 启动参数。**类型恒 `Vec<String>`**(不引模板类型):动态段就地写占位符,
    /// 由 bg-process 在 spawn 时刻展开 —— 约定三个记号 `{port}`(试绑分配到的监听口)、
    /// `{config}`(托管配置路径)、`{logdir}`(托管日志目录)。
    /// 实证 hanxi piik 的定形四对参数 `--local --port <现场分配> --config <托管>/client.json
    /// --log-dir <托管>/logs`(`piik/instance/instance.go:271-283` 的 buildArgs)。
    /// TODO(接线,`bg-process::Guard::start` 组装 `SpawnOptions` 处,现
    /// `bg-process/src/guard.rs:147` 的 `args: self.rule.args.clone()`):那是**唯一** spawn
    /// 接缝(任务书原写 guard.rs:68,随优雅停分派改动下移),展开=一次三段替换;
    /// **展开逻辑不进 Spec** —— spec 携带行为就破了"差异只进数据"(本文件头注),
    /// 且 bg-process 归 PidWindowOps 所有。
    pub args: Vec<String>,
    /// **追加式**环境变量:`(键, 值)` 逐项叠加在继承的父环境之上,不替换、不清空。
    /// 实证 hanxi piik 只注入一条 —— `piik/instance/instance.go:285-291` 的 `buildEnv()`
    /// 返回单元素切片 `["PIIK_CLIENT_GATE_NO_BROWSER=true"]`,原文注释
    /// 「机读模式开关:stdout 打机读字段、stdin 收任意字节优雅停机、错误进 stderr
    /// 的三件事全由它激活;同时上游"自动拉浏览器"被闸,界面打开归 service 的
    /// OpenWindow 通道」。它同时是 [`QuitSignal::StdinLine`] 与 [`Spec::has_stdout_log`]
    /// 两条面的前置开关:机读 stdout、stdin 优雅停、错误进 stderr 三件事全由这一个键激活,
    /// 三者必须一起声明,漏填就是"优雅停通道根本不生效"的假象。
    /// **追加式的契约出处是 hanxi 内核**:`packages/go/supervisor/proc.go:45` 与
    /// `piik/instance/instance.go:170` 同为 `cmd.Env = append(os.Environ(), spec.Env...)`
    /// —— spec 带的变量**接在继承来的现环境之后**,不是替换整份环境(替换会剥掉
    /// SystemRoot/PATH,上游一律会翻)。注入**不止 piik 一例**,实测清单:
    /// `piik/instance/instance.go:285-291`(机读闸门,即 [`Spec::has_stdout_log`] 那条)、
    /// `recordly/service.go:483`(禁上游自更新的 disableAutoUpdateEnv)、
    /// `ddnsgo/instance/instance.go:201`(daemonEnvKey)、
    /// `dbx/instance/messenger.go:29`(数据改道就走 env:`EnvDataDirKey+"="+dataDir`)、
    /// 旁证 `envcheck/npmtool/npmcmd.go:47`(同一 append 惯用法)。
    /// 空 = 本模块不追加(hanxi 四份百工现管模块 airsnip/openidea/flclash/frpc 的
    /// Go 代码里 `Env` 零命中,实测确认;piik 落地时按上表填一条)。
    /// TODO(接线,bg-win32::process):SpawnOptions 现无 env 字段(只有 working_dir/
    /// args/suspend_for_job/new_group),落法应逐字对齐内核 `proc.go:45` 的
    /// `append(os.Environ(), spec.Env...)`,而不是自创"整份覆盖"语义。
    #[serde(default)]
    pub env: Vec<(String, String)>,
    /// 唤窗:窗口类名(主),标题模糊(次)
    pub window_class: Option<String>,
    pub window_title_like: Option<String>,
    /// 全局单实例 mutex 名(有则 external 分档判定用)
    pub mutex: Option<String>,
    /// 信使协议(quicklook 管道 / papertodo COPYDATA)
    pub messenger: Option<Messenger>,
    /// 数据重定位(data_relocate quirk 的执行参数)
    pub data_relocate: Option<DataRelocate>,
    /// **优雅退出宽限(毫秒)**。`None` = 用引擎默认档 2000ms
    /// (`bg_process::guard::GRACEFUL_QUIT_MS`,其出处正是 hanxi flclash
    /// `instance/instance.go:26-29`「覆盖"驻留托盘"设置场(WM_CLOSE 只藏窗不退进程)」)。
    ///
    /// hanxi 把 grace 写死在 55 个方言包里,百工收成一个数值位(**不是 Quirks 位**:
    /// 它是时长不是开关,做成位就把阈值型挤回方言代码,与 [`IdlePolicy`] 同一理由)。实测档位谱(全部逐条复验):
    /// - **2000**:`flclash/instance/instance.go:29` 同族 airsnip:30、bcu:28、ccswitch:29、
    ///   dbx:31、gonavi:31、guoheview:31、heukms:29、litemonitor:31、mangodisk:29、
    ///   openidea:30、rammap:58、rufus:30、translucenttb:30 —— 即"家族基准档",留 `None` 即可;
    /// - **2500**:`snipaste/instance/instance.go:52`(2500 * time.Millisecond。
    ///   **注意:任务书曾把它记成 8s 档,实证是 2.5s,已纠正**);
    /// - **3000**:`bili23:42`、`papertodo:29`、`quicklook:26`、`recordly:31`、
    ///   `rustdesk:32`(quitGrace)、`subnetdesk:32`;
    /// - **5000**:`termora/instance/instance.go:57`、`windterm/instance/instance.go:52-55`
    ///   (原注「比看图/截图家族(2~2.5s)」重);
    /// - **6000**:`piik/instance/instance.go:31-34` quitGrace(覆盖上游 stdin 停机内部 5s 预算 + 余量);
    /// - **8000**:`paseo/instance/instance.go:30`(daemon + PTY 会话收敛重)、`ddnsgo:48`。
    ///
    /// **语义与 PidWindowOps 的现实现相容,不得读成"至少等这么久"**:grace 是
    /// "投出窗之后"的等待上限 —— 枚举到 0 个可投窗口时**不消耗宽限、立即收口强杀**
    /// (判据 = `bg_win32::window::graceful_close_by_pid` 的返回值,消费点 =
    /// `bg-process::Guard::stop` 的投递计数门控,行为钉在同文件 `quit_step` 单测)。
    /// 故无 GUI 的模块(frpc 这类 CLI)填多大都不变慢,填 `None` 也不会让 CLI 白等。
    /// **接线已完成**:`bg-process::Guard::new` 直接读 `rule.grace_ms.unwrap_or(GRACEFUL_QUIT_MS)`,
    /// 装配根无需再调 `with_grace_ms`(该位原为 TODO,现按实现收回,别再按"恒 2s"理解)。
    #[serde(default)]
    pub grace_ms: Option<u64>,
    /// 就绪判据。`None` = 该模块的就绪判据**现形状表达不了**(不是"没有就绪面")。
    ///
    /// hanxi 的 `WaitReady` 覆盖面比"服务型线"宽得多,四家有、判据三型(逐条实证):
    /// - **进程 ∧ 端口双因子**:piik(`piik/instance/prober.go:70-73` 的 readyFact 合取,
    ///   超时 `service.go:76` 20s)—— [`ReadyProbe::dual_factor`] 即为此形;
    /// - **进程单因子**:airsnip(`service.go:29` 15s + `instance/instance.go:282-284`
    ///   「就绪(进程出现)」)、flclash(`service.go:30` 20s + `instance/instance.go:206-208`
    ///   同形)⇒ 填 [`ReadyProbe`] 且 `require_port: false`;
    /// - **互斥体单因子**:openidea(`service.go:29`「冷启动就绪上限(单实例互斥体出现)」+
    ///   `instance/instance.go:198-200`)⇒ **本结构装不下**,只能留 `None`,
    ///   判据由 bg-process 从 [`ProcessRule::mutex`] 推导(该位就是句柄名的声明处)。
    /// - 完全没有就绪面:frpc(`frpc/instance` 全模块 WaitReady 零命中,起完即入账)。
    ///   内核轮询基准 150ms(`packages/go/supervisor/engine.go:19-20`「蓝本 ddnsgo/ocr 同值
    ///   150ms」、:423 消费),各家同值,故不需要逐模块声明间隔。
    ///   TODO(契约轮):若要把 openidea 型纳进来,`ReadyProbe` 需增"句柄在场"因子;
    ///   本轮不加(无消费点),现有四处 spec 的填法与理由已就地标注。
    #[serde(default)]
    pub ready_probe: Option<ReadyProbe>,
    /// 优雅停通道,见 [`QuitSignal`]。默认 [`QuitSignal::WindowClose`] = 家族基准档
    /// (hanxi 内核 Stop 在 grace 窗口内按自有 PID 投 WM_CLOSE,
    /// `flclash/instance/instance.go:95、160-179`),故漏填不改变行为。
    /// **接线已完成**:`bg-process::Guard::stop` 按本位三档分派 ——
    /// WindowClose 走类名通道或 `graceful_close_by_pid`(投出 0 窗即不耗宽限)、
    /// Immediate 不投不等直接 Job 强杀、**StdinLine 当前因 bg-win32 无管道面而
    /// 如实 warn 后强杀,不假装优雅**(钉在 `quit_signal_stdin_line_does_not_fake_grace`
    /// 用例;信令投递本体归 TASKS-PIIK.md §2 #3 的 bg-win32/bg-process 波)。
    #[serde(default)]
    pub quit_signal: QuitSignal,
    /// 强杀**之后**等待收口的上限(毫秒)。与 [`ProcessRule::grace_ms`] 是两件事:
    /// 那位等"进程自愿退出",本位等"已终止但监督协程/状态回写尚未收尾"。
    /// `None` = 不额外等。实证 piik `piik/instance/instance.go:35-37`
    /// `settleTimeout = 10 * time.Second`「强制终止后等待 wait 协程收口(终态回写完成)的上限」,
    /// 消费点 :452 与 :445-452 的 `waitClosed(run.done, settleTimeout)`(超时即如实报错)。
    /// **当前无消费点(如实记账,2026-12-04 与 bg-process 负责人对齐)**:百工的
    /// `Guard` 没有 wait 监督协程,`kill_tree` 关掉 Job 句柄即同步收口、探活是拉取式,
    /// 所以本位是**为 stdin 信令波预先声明的账** —— 谁开始回写终态(§2 #3/#9 落地时),
    /// 谁负责消费它;在那之前填了也不生效,不许拿它当"已经在等"的证据。
    #[serde(default)]
    pub settle_timeout_ms: Option<u64>,
    /// 允许"不随宿主关":true = 方言可置 Detached 解除 JobObject 的退出联动。
    ///
    /// **这不是 piik 独有的位**:hanxi 的"随 Hanxi 退出"开关是**家族级**设置
    /// (`GetFollowOnExit`/`SetFollowOnExit` 成对出现在 airsnip/openidea/flclash/piik 四家,
    /// 默认 false=不联动,即机主的工具默认就活过宿主):
    /// - piik `service.go:740` + `instance/instance.go:71、369`;
    /// - airsnip `service.go:531、593、650-651`;
    /// - openidea `service.go:449、507、569-570`;
    /// - flclash `service.go:431、489、521-538` + `instance/instance.go:50-51、128`
    ///   (原注「"不随 Hanxi 关闭"开关 → SetAllowKillOnClose(false)」)。
    ///   故百工侧 airsnip/openidea/flclash 三份现有 spec 全填 **true**;填 false 等于把这条
    ///   机主可见的产品事实抹掉,并让 bg-win32 的 Job 变体(TASKS-PIIK.md §2 #11)无授权。
    ///   唯一填 false 的是 **frpc**:全模块 Detached/FollowOnExit 零命中,停止直接
    ///   `job.Terminate(1)`(`frpc/instance/instance.go:233-239`),无"独立运行"可言。
    ///   执行面(Job 变体)归 bg-win32/bg-process,本轮不写。
    ///   **当前该位不生效(与 bg-process 负责人对齐后如实钉死)**:bg-win32 侧只有
    ///   `Job::create_kill_on_close()` 一个构造器,`JOB_OBJECT_LIMIT_KILL_ON_CLOSE` 恒置,
    ///   `Guard` 没有"允许脱管"变体,百工退出走 `bg_app::bootstrap` 的
    ///   `kill_all_guards → kill_tree → drop(Job)` 连树带走。所以 **TASKS-PIIK.md §2 #11
    ///   落地前,UI 不得因本位为 true 就给出"不随百工关闭"的勾选框** —— 那是
    ///   "勾了照关"的假承诺(声明侧跑到实现侧前面,与事故 #146 的"夹具照实现反推"同族)。
    ///   本位填 true 表达的是**上游产品事实与授权**,不是"已实现"。
    #[serde(default)]
    pub detached_ok: bool,
    /// 创建进程时的窗口旗。空集 = 现状(`bg-win32::process::SpawnOptions` 只有
    /// suspend_for_job/new_group 两档,无窗启动写死在各方言包里)。
    /// 实证 hanxi 两份逐字同文的 child_windows:`piik/instance/child_windows.go:10-20`
    /// 与 `frpc/instance/child_windows.go:11-19`「CREATE_NO_WINDOW 不为子进程分配
    /// 新控制台窗口;HideWindow 让窗口保持隐藏」(常量 `0x08000000` + `HideWindow: true`),
    /// 目的即任务书 §1 的"防闪黑框"。**执行面现状(已核)**:
    /// `bg-win32::process::SpawnOptions`(`crates/bg-win32/src/process.rs:16-23`)只有
    /// working_dir/args/suspend_for_job/new_group 四档,**没有** env 与窗口旗;
    /// `bg-win32::pipes::run_hidden`(`crates/bg-win32/src/pipes.rs:26-31`)是个占位实现,
    /// 直接返回 `NotWired { api: "CreateProcessW(CREATE_NO_WINDOW)" }`。
    /// TODO(接线):本字段就是那两处缺口的声明侧 —— 落点应是 `SpawnOptions` 增
    /// `create_no_window`/`hide_window`(或一个 flags 位集)+ `spawn` 内拼 dwFlags,
    /// 归 bg-win32,不在本轮写。
    #[serde(default)]
    pub spawn_flags: SpawnFlags,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Messenger {
    /// WM_COPYDATA:dwData 判别 + UTF-16 载荷(bg-process::msghost 编解码)。
    /// **只有拿到上游 dwData/载荷实证的模块才准声明它**(目前没有)。
    CopyData { message_base: u32 },
    /// "第二实例即信使":同路径再拉一个实例,让上游的**单实例插件**自己把首次参数
    /// 转发给主实例并在回调里 show+focus 主窗。百工**不伪造 WM_COPYDATA 帧**——
    /// 上游没公开的 dwData/载荷结构猜一套就是埋雷。
    /// 实证:hanxi `internal/modules/openidea/instance/messenger.go:10-30`
    /// `spawnMessenger`(`exec.Command(exe)` + `Start` 后立即 `Process.Release()`,
    /// 刻意不 Wait、不进 Job;原注「请勿好心改成 Wait,否则唤窗链路将被拖慢」)。
    /// 生命周期落点=装配根(不经 `Guard`,不属于托管实例),接线随 openidea 批准单。
    SecondInstance,
    /// 命名管道服务端(baigong 起 server 等工具连,或反向)
    NamedPipe { name: String },
    /// 向 window_class 指定的隐藏消息窗投 WM_COMMAND(wparam=命令 ID);
    /// airsnip/snipaste 类"模拟托盘菜单点击"协议,命令 ID 表在模块方言。
    WinCommand,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataRelocate {
    /// 工具的默认数据目录(重定向前的落点)
    pub native_dir: Option<String>,
    /// 重定向手段:portable_ini | junction | env | cli_flag
    pub via: RelocateVia,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum RelocateVia {
    PortableIni,
    Junction,
    EnvVar,
    CliFlag,
}

/// 就绪判据 —— **双因子合取**,"进程活着"本身不作成功信号。
///
/// 实证 hanxi piik,三条数值 + 一条合取全是取证过的硬事实:
/// - 合取式 `piik/instance/prober.go:70-73` `readyFact`:
///   `port > 0 && probe.ProcessRunning() && probe.PortListening(port)`,
///   包注释称它「就绪双因子合取(纯函数,供引擎轮询与单测钉死判据语义)」;
/// - 轮询间隔 150ms:同文件 `:65-68` `probePollInterval = 150 * time.Millisecond`
///   (原注「supervisor 内核 readyPollInterval 同值」);
/// - 总超时 20s:`piik/service.go:76` `readyTimeout = 20 * time.Second`
///   「冷启动就绪上限(端口监听起来 = 服务就绪)」,消费点 `:750`、超时话术 `:757`;
/// - 单次拨测 400ms:`piik/instance/probe.go:13-15` `portDialTimeout = 400 * time.Millisecond`,
///   原注「正常握手毫秒级,慢仅出现在半开/防火墙丢弃场景(ddnsgo/ocr 同值 400ms)」;
///   `PortListening` 即 127.0.0.1 TCP 握手:
///   「TCP 握手即算 LISTEN(不发送应用数据),连接失败/超时统一视为未就绪」(:16-30)。
///
/// **"进程名在场"为什么不够**:`piik/instance/probe.go:8-12` 原文「runtime 双 exe
/// 孙进程为异名(piik-capture.exe/cloudflared.exe),不污染进程名计数,也**绝不能作为
/// 存在性判据**(它们是可选载荷:仅 LAN 邀请/公网隧道开启时在场)」;
/// 同族的通用纪律在 `airsnip/instance/prober.go:22-27`:「送达判据一律取**外部事实**
/// 而非返回值……不自证成功」。**端口因子取引擎现场分配的那个口**
/// (piik 8787 起、被占 +1、候选上限 10:`instance/instance.go:19-21` DefaultPort、
/// `service.go:84-86` portScanLimit、:543-544 allocatePort;试绑分配器属 bg-process,
/// 故端口常量不在本结构重复声明)。
/// TODO(接线):轮询循环与拨测属 bg-process/bg-win32(TASKS-PIIK.md §2 #1/#2),本轮不写;
/// 本结构只带判据参数,[`ReadyProbe::satisfied`] 是它的纯判据核。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyProbe {
    /// 因子一:主进程镜像名(大小写不敏感比较)。piik = `"piik-app.exe"`
    /// (`piik/version/manager.go:22` exeName 与 `piik/instance/probe.go:10` 同值)
    pub process_name: String,
    /// 是否有端口因子。false = 只探进程名(服务型无监听口时的降级档,
    /// **填 false 就等于放弃双因子**,必须在模块注释里给出理由)
    pub require_port: bool,
    /// 轮询间隔(ms),piik 实证 150
    pub poll_ms: u64,
    /// 总超时(ms),piik 实证 20_000
    pub timeout_ms: u64,
    /// 单次回环拨测超时(ms),piik 实证 400
    pub dial_ms: u64,
}

impl ReadyProbe {
    /// hanxi 服务型实证节奏的构造器:双因子 + 150ms 轮询 + 20s 上限 + 400ms 拨测
    /// (出处见 [`ReadyProbe`] 结构注释)。端口因子恒开 —— 关掉它就不是双因子了。
    pub fn dual_factor(process_name: impl Into<String>) -> Self {
        Self {
            process_name: process_name.into(),
            require_port: true,
            poll_ms: 150,
            timeout_ms: 20_000,
            dial_ms: 400,
        }
    }

    /// 纯判据(合取):进程在场 **∧**(要端口时)端口已可连。
    /// 单侧成立一律返回 false:这正是"进程活着不算就绪"的代码形态。
    pub fn satisfied(&self, process_running: bool, port_listening: bool) -> bool {
        process_running && (!self.require_port || port_listening)
    }
}

/// 优雅停通道 —— 停机链"先试什么"。兜底恒为 JobObject 整树强杀,不在本枚举里;
/// 等多久读 [`ProcessRule::grace_ms`],杀完收口读 [`ProcessRule::settle_timeout_ms`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum QuitSignal {
    /// 家族基准档:在 grace 窗口内按自有 PID 向全部顶层窗投 WM_CLOSE,等自然收口。
    /// 实证 hanxi `flclash/instance/instance.go:95、160-179`(Quit 委托内核 Stop 的
    /// grace 语义,QuitHook 按 PID 投递);百工执行面 `bg-process::Guard::stop`
    /// 同语义(类名已知走类名通道,否则 `graceful_close_by_pid` 全窗投)。
    /// 注意"投出 0 个窗"不消耗宽限,直接落强杀(`bg-process::Guard::stop` 的返回值门控)。
    #[default]
    WindowClose,
    /// 向子进程 stdin 写**一个 `'\n'`** 触发上游优雅停;宽限耗尽走强杀兜底前
    /// **先 `Close(stdin)` 给 EOF 机会**。生效确认 = 进程真的退出,不是写入返回成功。
    /// 实证 hanxi piik `instance/instance.go:433-449`:原文「写失败(进程已亡/管道半断)
    /// 不致命:落入强制终止兜底」+「强制兜底路径:先关 stdin 给上游最后一个 EOF 机会,
    /// 再整树终止」;上游收任意字节、内部 5s 预算,故百工侧 grace 取 6s(:31-34),
    /// 强杀后另有 settleTimeout 10s 等收口(:35-37)。
    /// **前置条件**:必须有 stdin 机读通道 —— piik 靠 `PIIK_CLIENT_GATE_NO_BROWSER=true`
    /// 激活(`instance.go:285-291`),即 [`ProcessRule::env`] 必须同时声明,
    /// 否则本档等于直接落强杀却自称优雅。孙进程(cloudflared/piik-capture)只能由
    /// JobObject 整树兜底回收,stdin 信令管不到它们(任务书 §1「Quit vs Stop」行)。
    /// TODO(接线):匿名管道 + `bInheritHandle` 句柄取舍归 bg-win32/bg-process
    /// (TASKS-PIIK.md §2 #3,复杂度「大」,现被 AppPackageChannel/PidWindowOps 占)。
    StdinLine,
    /// 无优雅通道可用:不投信令、不耗宽限,直接整树终止。
    /// 实证 hanxi 内核 `Stop(0)` 档(`flclash/instance/instance.go:173-179`,
    /// 百工侧同判据见 `bg-process::guard::quit_step`:grace_ms==0 且
    /// 进程存活 → 直接 Timeout)。**只该用于"根本没有窗可投、也没有 stdin 通道"的模块**,
    /// 填在这里就等于把兜底当主通道。
    Immediate,
}

/// 无窗启动旗集合(与 [`Quirks`] 同构的位集;执行面归 `bg-win32::process`)。
///
/// hanxi 未实现成字段,百工新增:两份 child_windows 逐字同文 ——
/// `piik/instance/child_windows.go:10-20` 与 `frpc/instance/child_windows.go:11-19`
/// 「CREATE_NO_WINDOW 不为子进程分配新控制台窗口;HideWindow 让窗口保持隐藏」,
/// 常量 `createNoWindow = 0x08000000` + `STARTUPINFO{HideWindow: true}`(:13、:17-20),
/// 动机即任务书 §1 工作目录行「无窗拉起…防闪黑框」。
/// 空集 = 现状不变(`bg-win32::process::SpawnOptions` 尚无这两档,接线由该 crate 负责人做)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SpawnFlags(u32);

impl SpawnFlags {
    /// `CREATE_NO_WINDOW`(0x08000000):不为子进程分配控制台窗口
    pub const CREATE_NO_WINDOW: SpawnFlags = Self::bit(0);
    /// `STARTUPINFO.wShowWindow = SW_HIDE`:窗口保持隐藏
    pub const HIDE_WINDOW: SpawnFlags = Self::bit(1);

    const fn bit(n: u32) -> Self {
        Self(1 << n)
    }
    /// 空集(显式写"不设任何旗",比 `default()` 在 spec 字面量里更好读:
    /// 漏填与刻意不填在数据上同形,得靠注释替它说话)
    pub const fn empty() -> Self {
        Self(0)
    }
    pub const fn contains(self, other: SpawnFlags) -> bool {
        self.0 & other.0 == other.0
    }
    pub const fn union(self, other: SpawnFlags) -> SpawnFlags {
        Self(self.0 | other.0)
    }
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// 更新检查规则。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRule {
    pub radar: RadarPolicy,
    /// 版本串里要剔除的噪声("-win64" 之类)
    pub strip_suffixes: Vec<String>,
}

/// 模块怪癖位集合(hanxi 各模块 if 分支的数据化)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Quirks(u32);

impl Quirks {
    pub const ELEVATE: Quirks = Self::bit(0);
    pub const SINGLE_INSTANCE_GLOBAL: Quirks = Self::bit(1);
    pub const DATA_RELOCATE: Quirks = Self::bit(2);
    pub const EXTERNAL_INSTANCES: Quirks = Self::bit(3);
    pub const HIDDEN_DEFAULT: Quirks = Self::bit(4);
    pub const NO_KILL_ON_EXIT: Quirks = Self::bit(5);

    const fn bit(n: u32) -> Self {
        Self(1 << n)
    }
    pub const fn contains(self, other: Quirks) -> bool {
        self.0 & other.0 == other.0
    }
    pub const fn union(self, other: Quirks) -> Quirks {
        Self(self.0 | other.0)
    }
}

/// 空闲退出策略 —— **默认 `Never`：不启动空闲巡检,永不因"闲"自动退**。
///
/// 这是一条**负裁决**,不是欠账,别"顺手补全"(TASKS-MEDIA §5 已知坑第 4 条点名)。
/// hanxi 侧的三值实证：
/// - **恒不退**：产品约束固化成返回 false 的纯函数 —— flclash
///   `internal/modules/flclash/service.go:116-119`「shouldIdleQuit 固化代理不因空闲自动
///   退出的产品约束；生产代码不启动空闲巡检」、bcu `service.go:112-113` 同文同构;
///   piik 是服务型常驻,连更新雷达都刻意不挂(module.go:6-13),rustdesk 同理
///   (spec-draft-b.md:108 监督语义);
/// - **阈值退**：ccswitch `service.go:32`(`idleQuitAfter = 3 * time.Minute`)+ 判据
///   `:165-172`(无 Hanxi 发起操作 **且主窗口未开**),everything `service.go:36、:175` 同形;
/// - **根本不巡检**：多数模块连 `shouldIdleQuit` 都没有(airsnip/frpc/openidea 的
///   service/instance 全文零命中,本仓已实测)。
///
/// 故塞一个 Quirks 位不足以表达(阈值型会被挤回方言代码),建三值枚举。
/// 与动态 args 模板 / env 注入同族(TASKS-PIIK.md §2 #1/#4/#5/#13),
/// 由后续 ServiceGuard 波的监督循环一并消费：巡检读 [`Spec::idle_policy`]
/// 与 [`Spec::idle_requires_window_closed`],停实例走 [`ProcessRule`] 的 exe/信使通道。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IdlePolicy {
    /// 不巡检、不因空闲退出(**默认**;代理/会话/下载类工具的常驻前提)
    #[default]
    Never,
    /// 空闲满 `secs` 秒后可自动退出。hanxi 实证值 180 = 3 分钟
    /// (ccswitch service.go:32、everything service.go:36)
    After(u64),
}

/// 动作**送达判据**的分类 —— 钮按下去之后,凭什么说"成了"。
///
/// hanxi 未实现成字段,百工新增(判据纪律见 docs/refactor/UI-AIRSNIP.md:76、:87、:102 的 T6)。
/// 红线出处是 airsnip 的实证:`airsnip/instance/prober.go:22-27` 原文「**送达判据一律取
/// 外部事实而非返回值**:截图等 airsnip.overlay 顶层窗在场、设置面板等 airsnip.settings
/// 在场(两者类名均为上游源码实证),窗不在场就报失败并由 service 给出提权/复探指引
/// ——**不自证成功**;贴图(40002)无独立窗可对账(剪贴板无位图时上游本就不建贴图窗,
/// 属正常语义),维持"尽力投递"口径」。为什么返回值不可信,`instance/instance.go:200-204`
/// 说得更硬:「PostMessage 返 true 只证明消息入队,UIPI 丢弃、上游改版把菜单 ID 改掉时
/// 返回值依旧"成功",用户只会看到"点了没反应"」。
/// **无外部事实的动作必须走 [`ProofClass::Unprovable`]**:话术如实写
/// 「已投递(无法确认送达)」(UI-AIRSNIP.md:76 原文),不得包装成成功;hanxi 甚至因
/// "贴图无判据"刻意不给它托盘入口(module.go:99-113 只供 launch/shot、
/// UI-AIRSNIP.md D21)—— 无判据不是小事,是入口资格的判据之一。
///
/// **本档位今天具体管谁(2026-12-04 定案,免得被误读成"截图类动作都归这里")**:
/// - `WindowAppears` → airsnip 的 **shot**(`airsnip.overlay`)与 **settings**(`airsnip.settings`),
///   两者类名均为上游源码实证(`prober.go:24-27`);投递前已在场不算证据。
/// - `Unprovable` → airsnip 的 **pin**(贴图:剪贴板无位图时上游本就不建贴图窗,无外部事实可对账)。
///   曾有一版把 shot 也写成 Unprovable —— 那是主会话下任务书时**未查 `prober.go` 的误判**,
///   同日已回正。判据只认 hanxi 源码行号,不认任何人的口头结论(含本文件作者)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProofClass {
    /// 等目标窗在场 = 成。实证 `airsnip/instance/instance.go:205-211` `Shot()` 投递后
    /// `waitWin(WindowClassOverlay, pid, overlayWait) != 0`、`:218-232` `ShowSettings()`
    /// 以"面板真出现"为判据(`waitWin(WindowClassSettings, …)`)。
    /// 百工侧的执行形态是「投递 → `wait_for_class(proof, 3s)`」(UI-AIRSNIP.md:87),
    /// 3s 未出现即报未响应,不静默。
    WindowAppears,
    /// 等实例状态字段翻转 = 成(引擎 Snapshot 的可回读事实,如 running→stopped)。
    /// 实证 `airsnip/instance/instance.go:226-231` 把 `posted` 与 `focused` 分两态返回,
    /// 原文「posted 为真而 focused 为假是合法现状……调用方如实分说,不把它包装成成功」;
    /// hanxi 的状态词表(stopped/starting/running/external/failed/stopping)见
    /// `airsnip/instance/prober.go:31-32`。
    StateFlip,
    /// 等 stdout 机读回执行 = 成。前提是模块真有 stdout 面
    /// (见 [`Spec::has_stdout_log`]:hanxi 全仓只有 frpc `instance/instance.go:167`
    /// 与 piik `instance/instance.go:179` 两条;piik 的机读 stdout 正是
    /// `PIIK_CLIENT_GATE_NO_BROWSER=true` 激活的三件事之一,`piik/instance/instance.go:285-291`)。
    EchoLine,
    /// **同步回执即事实**:动作由百工侧自己执行(文件复制/注册/删除),不经过消息队列,
    /// 后端返回的 error 就是"没成",返回的对象就是"成了什么"。
    /// 与上面三档的区别要说清 —— [`ProofClass`] 头注那句"返回值不可信"针对的是
    /// **跨完整性投递消息**的场景(UIPI 静默丢弃),同步文件系统调用不在其列。
    /// 实证 flclash 导入:`flclash/service.go:336-344` `ImportLocal` 同步返回
    /// `(FlClashVersionInfo, error)`,前置守卫"FlClash 正在运行,请先退出再导入"直接以
    /// error 回绝;落账判据是版本目录出现新条目(`version/manager.go:369-427`:
    /// 版本取 PE FileVersion,探测失败退 `imported-<sha256 前 12 hex>` 内容哈希)——
    /// **回执可回读,就不许写"无法确认送达"**(那是对用户隐瞒已成功的事实)。
    SyncReceipt,
    /// **无判据**:只能证明"消息已投递",不能证明"上游真做了"。
    /// 回执话术必须取 [`ProofClass::phrase`] 的「已投递(无法确认送达)」,
    /// 不许显示成成功、也不许失败(它可能真的成功了)。
    /// 取默认值:漏填只会把话说轻,不会把没送达说成送达 —— 与 [`Spec`] 全部默认值同向。
    #[default]
    Unprovable,
}

impl ProofClass {
    /// 全部档位(供 UI 单测穷举话术,与 [`Quirks`] 的位集同构用途)
    pub const ALL: [ProofClass; 5] = [
        ProofClass::WindowAppears,
        ProofClass::StateFlip,
        ProofClass::EchoLine,
        ProofClass::SyncReceipt,
        ProofClass::Unprovable,
    ];

    /// 无状态上下文时的通用回执话术(UI 兜底文案)。
    /// **五条都不含"成功"二字**:判据未回读之前,百工没有资格宣布成功。
    pub const fn phrase(self) -> &'static str {
        match self {
            ProofClass::WindowAppears => "已投递(等待目标窗出现确认)",
            ProofClass::StateFlip => "已投递(等待状态回读确认)",
            ProofClass::EchoLine => "已投递(等待机读回执确认)",
            ProofClass::SyncReceipt => "已执行(后端同步回执)",
            ProofClass::Unprovable => "已投递(无法确认送达)",
        }
    }
}

/// 动作的**作用面对象**:整个模块,还是版本表里的某一个版本。
///
/// 百工新增(2026-12-04,机主实测「设为使用版本不太好用」的定因修复)。判据形状照
/// hanxi 的调用面:hanxi 的行钮自己带版本(`frontend/src/adapters/managedCommon.ts:63`
/// 把 `version` 一路传给 `SetActiveVersion(version)`),而百工的 `run-action(id)` 只传 id,
/// 装配根拿不到参数就回落到"当前使用版本"(见 `bg-app/src/bootstrap.rs` 的
/// `hosted_action`)—— 结果是"在 v1.0.0 行点设为使用版本,却把当前版本又设一遍",
/// 界面毫无变化还说了一句真话。**回落 = 假成功**,与本项目反复防的同一条红线
/// (docs/FACTS.md #32 的"不许把没做成说成做成")。
///
/// 所以"这个动作要不要版本参数"必须是 **spec 声明面的一条显式标记**,不能由 UI 或
/// 装配根各自抄一份 id 名单(名单会与新模块声明漂移;`ui/ui_lib/slint/components/
/// hosted-console.slint` 的 `BandActions.claimed()` 已经是一份,不再叠第二份):
/// - [`ActionScope::Module`] —— 全局动作,只认模块(`open_dir`/`open_config_dir`/
///   `create_shortcut`/`open_repo`/截图/贴图/打开设置)。调用方**不许**塞空 version;
/// - [`ActionScope::Version`] —— 行级动作,必须指名版本(`set_active`/`uninstall`/`import_local`)。
///   缺 version 一律明确拒绝,不回落、不猜测。
///
/// 消费点(同一份判据,三处共用,单源在此):
/// 1. `bg-app::host_view::capabilities` → 每条动作下发 `scope` 键,UI 按它决定钮画在
///    工具条还是版本行,并按它决定是否带 version;
/// 2. `bg-app::pump` 的 `action` 分支 → 按 scope 校验 ctx,缺上下文即上屏拒语(不静默);
/// 3. `bg-app::bootstrap::hosted_action` → 执行前按 scope 复核 args 里的 version,
///    拿不到就回错(引擎侧第二道闸,防任何调用方偷偷回落)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ActionScope {
    /// 作用于整个模块:不需要(也不许传)版本参数。
    #[default]
    Module,
    /// 作用于某一个版本:`args["version"]` 是必填参数。
    Version,
}

impl ActionScope {
    /// 全部档位(供 UI/装配根单测穷举,与 [`ProofClass::ALL`] 同构用途)。
    pub const ALL: [ActionScope; 2] = [ActionScope::Module, ActionScope::Version];

    /// 下发给 UI 的键值(`capabilities.actions[].scope`)。
    /// 走 serde 变体名的小写形,与 §2.1 其它下发键(`proof_class` 用变体名)同一口径:
    /// UI 只比字面量,不再自造映射表。
    pub fn key(self) -> &'static str {
        match self {
            ActionScope::Module => "module",
            ActionScope::Version => "version",
        }
    }
}

/// 动作的**服务能力位**:装配根/方言层今天是否真能服务这一条。
///
/// 百工新增(2026-12-04,机主实测截图里「导入本机已有版本」那颗必败的钮)。定因:
/// spec 的动作表是「这个模块**应该有**哪些钮」的声明面,而"引擎今天有没有接线"是另一件事;
/// 此前后者没有位置,于是被 UI 侧的硬编码名单代管(`hosted-console.slint` 的
/// `BandActions.claimed()`)—— 那份名单只作用于工具条,上一轮把 `ActionScope::Version`
/// 的动作从工具条搬进版本行后,`import_local` 就从名单的缝里逃逸回界面,点下去拿到
/// `unknow airsnip dialect method: import_local`。声明与摆位/接线状态混在 UI 名单里 = 必然漏。
///
/// 所以这一位进 spec 声明面,和 [`ToolAction::scope`] 同构(见 [`ActionScope`] 头注:
/// "必须是 spec 声明面的一条显式标记,不能由 UI 或装配根各自抄一份 id 名单"):
/// - 消费点 1 `bg-app::host_view::capabilities` → 只有 [`ActionSupport::Wired`] 的动作
///   才**下发**给 UI;未接线的 id 从来不出现在 `actions[]` 里,工具条与版本行因此
///   **共用同一个判据**(旧 `BandActions.claimed()` 只挡工具条,挡不住行内);
/// - 消费点 2 `bg-app::bootstrap::hosted_action` → 引擎面的动作不在能力位里就不执行
///   (落方言层拿明确拒语),堵住"UI 藏了钮但动词还能被调用"这条越权路径。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ActionSupport {
    /// 有真 handler:点了会走到实现,成功或**如实拒绝**都在话术里。
    #[default]
    Wired,
    /// spec 已声明、引擎链**未落地**:不许渲染成钮(点了只能拿到"未接线"的拒语,
    /// 那是假入口,档案 #32「不许把没做成说成做成」的镜像形态)。
    /// 接线完成后改回 [`ActionSupport::Wired`] 即回显,UI 侧零改动。
    Unwired,
}

/// 模块级快捷动作(控制台/版本表上「除通用启停外」的命令钮)。
///
/// hanxi 未实现,百工新增:差异只进数据 —— hanxi 的钮硬编码在视图里
/// (airsnip.ts:44「✂ 截图」、:57「📌 贴图」由视图 `#primary-action` 槽自绘,
/// airsnip.ts:132、openidea.ts:79 是各自 adapter 的 primary),第 35 个模块就要再抄一份;
/// 声明成列表后 UI 只有一条渲染路径(空列表不渲染,T-A 验收项)。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolAction {
    /// RPC 动词键(§2.1 `actions[].id`),取 hanxi 后端方法/命令 kind 名:
    /// airsnip 的是 `engineCommand` 的 kind 表 shot|pin|settings(service.go:411-419)。
    pub id: String,
    /// 钮文字。**不带 emoji**:hanxi 文案里的 ✂/📌/🗔 是表现层装饰(airsnip.ts:44 同位),
    /// Slint 侧要自己选符号,进 spec 就成了双重来源。
    pub label: String,
    /// 送达判据,见 [`ProofClass`]。默认 [`ProofClass::Unprovable`] —— 即"如实承认无法确认",
    /// 而不是"默认成功"。airsnip 三钮的实证填法:shot = `WindowAppears`(overlay 窗)、
    /// settings = `WindowAppears`(airsnip.settings 窗)、**pin = `Unprovable`**(无独立窗可对账)。
    #[serde(default)]
    pub proof_class: ProofClass,
    /// **分态话术位**:`(实例状态, 话术)` 有序表,键取家族状态词表
    /// stopped|starting|running|stopping|external|failed(`airsnip/instance/prober.go:31-32`)。
    /// hanxi 的等价物是前端适配器里的闭包 `titleFor(state)`:声明
    /// `frontend/src/adapters/airsnip.ts:29`,三态分叉实例 `:49-56`(截图:
    /// starting→「启动中,请稍候…」/running→「冻结屏幕并框选(等价上游热键 F1…)」/
    /// 其余→「启动 AirSnip 并立即截图(上游要求管理员权限,未提权时会给出提权指引)」)、
    /// `:60-66`(贴图含「剪贴板无位图时上游不会创建贴图」)、`:149`(退出键 external 分叉),
    /// bili23:132、ccswitch:128-132、dbx:230-232 同族。数据化成表之后,
    /// 第 35 个模块不必再抄一份 `titleFor` 闭包,UI 也只有一条查表路径。
    /// **命中不了不报错**:回落 [`ToolAction::phrase_for`] 的默认档,严禁空字符串上屏。
    #[serde(default)]
    pub title_for: Vec<(String, String)>,
    /// **作用面对象**:全局动作还是行级动作(必须指名版本)。判据与三处消费点见
    /// [`ActionScope`] 头注 —— 这一位是"要不要带 version 参数"的**唯一来源**,
    /// UI 与装配根都不许再挂自己的 id 名单。
    /// 默认 [`ActionScope::Module`] 的取向与 [`ToolAction::proof_class`] 同向:
    /// 漏标只会把行级动作退化成"引擎要求指定版本"的明确拒绝(说得出口),
    /// 而不是把错版本静默设成使用版本(说不出口)。
    #[serde(default)]
    pub scope: ActionScope,
    /// **服务能力位**:这条动作今天有没有真 handler。判据与两个消费点(下发过滤、
    /// 执行拒绝)见 [`ActionSupport`] 头注 —— UI 与装配根都不许再挂自己的 id 名单。
    /// 默认 [`ActionSupport::Wired`] 与 [`ToolAction::proof_class`] 的"默认最保守"取向
    /// **相反**,这是刻意的:动作表本身就是"这个模块该有这颗钮"的声明,漏标只会让一颗
    /// 本来就该工作的钮出现在界面上(与今天的行为一致),而"明知未接线还标成 Wired"
    /// 才是假入口 —— 后者由新增动作时的注释要求(hanxi 出处 + 接线状态)兜住。
    #[serde(default)]
    pub served: ActionSupport,
}

impl ToolAction {
    /// 查分态话术:先按 `state` 精确命中 [`ToolAction::title_for`](取首个命中,
    /// 允许同义状态并列),落空则回落到 [`ProofClass::phrase`] —— 保证任何状态都有话可说,
    /// 且回落那条**不会谎报送达**。
    pub fn phrase_for(&self, state: &str) -> &str {
        self.title_for
            .iter()
            .find(|(k, _)| k == state)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| self.proof_class.phrase())
    }
}

// ---------- 安装通道(TASKS-MEDIA §2:一个枚举 + 各形态参数结构) ----------

/// 「已装」的真相来源 —— 每个安装通道必须显式声明自己信哪一条。
///
/// hanxi 未实现成字段,百工新增(TASKS-MEDIA §2 缺口表第 2 行)。台账在册的反例是
/// **「缓存目录存在 = 已装」**:hanxi douzy 的 `ListInstalledVersions` 实际数的是
/// 「本地已下载安装包」(douzy/service.go:62 原文),照抄成"已装"就是谎报;
/// nanazip 的包缓存与包注册更是两条独立命(nanazip/service.go:166 卸载不动缓存、
/// :207 RemoveCachedPackage 是另一个动作)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum InstalledProof {
    /// 落位目录里的锚点文件在场 = 已装;锚点取 [`Spec::layout`] 的 `anchor`,实装版本
    /// 从锚点 exe 反查(recordly/version/manager.go:137 `resolveInstalledVersion` 同语义)。
    /// 实证覆盖面最广的一档:airsnip/frpc/openidea/bili23 解包型,
    /// **piclite 与 recordly 也落在这一档** —— piclite 是 MSI 管理提取后的落位 exe
    /// (piclite/version/manager.go:25 `exeName = "piclite.exe"`、manager.go:326 Remove 删目录),
    /// recordly 卸载前 stat `Recordly.exe`(recordly/version/manager.go:327-328),两者都不读注册表。
    #[default]
    DirAnchor,
    /// 系统包注册查询:按包族查**当前用户**在册记录,查到才算装。
    /// 出处:hanxi `platform/apppackage/api.go:43` `Query(identity)`,
    /// `windows/apppackage.go:83`「查询指定包族是否已为当前用户注册;未安装时返回 (nil, nil)」,
    /// 激活前同样先 Query 确认存在(nanazip/service.go:188)。
    PackageRegistration,
    /// MSI 产品码:注册表 Uninstall 视图里的 ProductCode 才是真相,目录存在不算。
    /// **hanxi 未实现** —— piclite 刻意避开这条路线(`piclite/module.go:9-11` 原文:
    /// perMachine 安装器「需提权、写卸载注册表,否决」)。本档为 TASKS-MEDIA §2
    /// 要求的 `msiexec /i /qn` 通道预留,M-C 落地后补实证。
    ProductCode,
    /// 注册表卸载项:`Software\Microsoft\Windows\CurrentVersion\Uninstall` 子键按
    /// DisplayName + InstallLocation 命中(recordly/version/nsis_windows.go:98-99 键位、
    /// :114-115 读的正是这两值)。
    /// **如实批注**:hanxi 里它只是"外部安装卫兵"(nsis_windows.go:94 函数注释),
    /// recordly 自己的已装/卸载口径仍是托管目录(manager.go:321-328)。要拿它当已装真相,
    /// 必须由通道方自己实证,别把本条注释当结论。
    RegistryUninstall,
    /// 不可知:百工从没接管安装,只知道"包已下载并校验过"。
    /// 出处:douzy/service.go:145-147「与托管引擎无关:不 Wait、不绑 JobObject、
    /// 不探测生命周期——UAC 授权与向导全程由用户操作……安装结果本模块无从得知(壳闭源)」。
    /// UI 必须独立成第三态(已下载 / 未安装 / 结果不可知),严禁进"已装"档
    /// (TASKS-MEDIA §4 验收判据 4)。
    Unknowable,
}

/// 卸载后残留语义 —— "卸载"在本通道到底删什么、留下什么。
/// 版本表与卸载确认框的文案必须由它派生,不能一律写"将删除安装目录"。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Residue {
    /// 删落位目录即净,工具自有数据一律不动 —— hanxi 三份现成 spec 同口径
    /// (airsnip/service.go:287、frpc/service.go:254、openidea/service.go:295 的 RemoveVersion);
    /// recordly 也明写「%APPDATA%\Recordly(配置与录像)不动」(version/manager.go:325)
    #[default]
    DirOnly,
    /// 删落位目录,但系统里**留陈旧卸载表条目与失效快捷方式**:hanxi recordly 刻意不调
    /// Uninstall.exe(manager.go:322-324 原文:GUID 键「在多次静默安装后指向哪套安装不可靠,
    /// 跑卸载器存在误伤用户自装副本的风险」),代价就是卸载表残留,它判定为"无害陈旧数据"(:324)
    DirKeepsRegistry,
    /// 两条命各自独立:卸装 = 当前用户包注册回收,原包缓存**保留**——
    /// nanazip/service.go:166「异步卸载当前用户的 NanaZip 注册(不动本地安装包缓存)」、
    /// :348 成功话术「NanaZip 已从当前用户卸载;安装包缓存仍保留」、:207 删缓存另设入口
    /// 且包操作在途时拒绝
    PackageUnregisterKeepCache,
    /// 没有"卸载"可言:百工从没写过系统,可删的只有已下载安装包目录
    /// (douzy/service.go:167-168「RemoveVersion 删除指定版本的已下载安装包目录」)
    CacheOnly,
}

/// MSIX 包身份四元组 —— **nanazip 预留**,只作为 [`Msix`] 的参数存在,
/// 不在 [`Spec`] 顶层堆可选字段。
///
/// 出处:hanxi `internal/modules/nanazip/models.go:5-10` 常量块,装配点在
/// `nanazip/service.go:25`(`apppackage.Identity{Name, Family, Publisher, AppID}`);
/// `Publisher` 是证书指纹(Subject CN),换签名即换身份,升级校验依赖其不变(models.go:2-3)。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageIdentity {
    /// "40174MouriNaruto.NanaZip"(models.go:6)
    pub package_name: String,
    /// "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc"(models.go:7)
    pub package_family: String,
    /// "CN=E310A153-74A9-4D81-800B-857A8D58408A"(models.go:8)
    pub publisher: String,
    /// "NanaZip.Modern" —— 激活 AUMID 尾段(models.go:9)
    pub main_app_id: String,
}

/// 便携解包通道:下载 → 解包 → 按锚点剥壳落位 `versions/<id>/<ver>/` → JobObject 托管进程。
/// 现有 airsnip/frpc/openidea 三份 spec 全走此道,也是 [`InstallChannel`] 的默认值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableZip {
    /// 已装真相:恒 [`InstalledProof::DirAnchor`]
    pub proof: InstalledProof,
    /// 有进程托管面:锚点 exe 就是被 JobObject 管的进程(hanxi 三份模块都有 Start/Quit 编排)
    pub hosts_process: bool,
    /// 装这一步要不要 UAC:解包不碰系统,恒 false。
    /// 与 [`Quirks::ELEVATE`] 是两条轴,别混:那位是**运行期**清单要求管理员
    /// (airsnip exe 的 requireAdministrator,hanxi airsnip/module.go 注释 740 事故),
    /// 这里只说**安装期**要不要提权。
    pub requires_elevation: bool,
    /// 残留语义:恒 [`Residue::DirOnly`]
    pub residue: Residue,
}

impl Default for PortableZip {
    fn default() -> Self {
        Self {
            proof: InstalledProof::DirAnchor,
            hosts_process: true,
            requires_elevation: false,
            residue: Residue::DirOnly,
        }
    }
}

/// MSI 的两种玩法 —— 差别不是参数细节,是"东西归谁管"。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MsiFlow {
    /// `msiexec /a <msi> /qn TARGETDIR=<staging>` 管理提取:免管理员、不写卸载注册表,
    /// 产物落百工托管目录 ⇒ 与解包同族(真相 [`InstalledProof::DirAnchor`]、残留 [`Residue::DirOnly`])。
    /// 实证:hanxi `piclite/version/manager.go:461-483` `buildMSIExtractCmd`
    /// (「argv 恒为定形五元组 [msiexec.exe, /a, <msiPath>, /qn, TARGETDIR=<stage>]」+ 注入防护)、
    /// manager.go:387 `extractMSI` 收割进独占中转目录、manager.go:448「/qn 全程静默,
    /// msiexec 客户端在装完前不返回」;**piclite/module.go:9-11** 决策原文
    /// 「msiexec /a 管理提取免管理员、免注册表副作用拆出单 exe」。
    /// 由此得出一条与 TASKS-MEDIA §1 不同的事实:**piclite 的已装真相是目录锚点,不是 ProductCode**。
    AdminExtract,
    /// `msiexec /i <msi> /qn` 静默安装:装进系统、写卸载注册表,已装真相走
    /// [`InstalledProof::ProductCode`],卸载 = `/x {ProductCode} /qn`,需提权。
    /// **hanxi 未实现**(piclite 正是为了避开这条路线才选 /a,piclite/module.go:10),
    /// 此为 TASKS-MEDIA §2 要求的通道预留档;参数构造与提权判定待 M-C `InstallerChannel` 实证。
    SilentInstall,
}

/// MSI 通道(形态归属 piclite 一类"上游只发 MSI"的模块)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Msi {
    /// 走管理提取还是静默安装,见 [`MsiFlow`]
    pub flow: MsiFlow,
    /// 产品码([`InstalledProof::ProductCode`] 的查询键)。
    /// `None` = 不在 spec 里钉死:ProductCode 烧在 MSI 内、逐版可变,只能装前读包
    /// (`MsiGetProductInfo`)或装后枚举 Uninstall 视图反查。**hanxi 未实现该路线**,
    /// 故本轮没有实证值可填 —— 宁缺不编。
    pub product_code: Option<String>,
    /// 已装真相。AdminExtract 侧必须填 [`InstalledProof::DirAnchor`]
    /// (产物就是落在托管目录里的那枚 exe,piclite/version/manager.go:25、:326);
    /// SilentInstall 侧填 [`InstalledProof::ProductCode`]
    pub proof: InstalledProof,
    /// 要不要 UAC:AdminExtract 免管理员(piclite/module.go:9),SilentInstall 的
    /// perMachine 需提权(同处注释判定 perMachine「需提权」)——由通道方按 flow 填
    pub requires_elevation: bool,
    /// 有无进程托管面:piclite 提取出的单 exe 由 JobObject 管住
    /// (piclite/module.go:2「JobObject 托管启停 + 窗口唤起」)= true
    pub hosts_process: bool,
    /// 残留语义:AdminExtract 侧删目录即净;SilentInstall 侧卸得不干净时填 DirKeepsRegistry
    pub residue: Residue,
}

/// NSIS 的卸载口径:删目录,还是让系统按注册表里的静默卸载串自己收尾。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NsisUninstall {
    /// 只删自家托管目录,**不跑 Uninstall.exe**:hanxi recordly 实证
    /// (version/manager.go:321-325,含"卸载表残留与失效快捷方式是无害陈旧数据"的定性)
    /// ⇒ 残留语义配 [`Residue::DirKeepsRegistry`]
    DirOnly,
    /// 读 `HKCU\...\Uninstall\<键>\QuietUninstallString` 执行静默卸载,让系统自己收尾。
    /// **hanxi 未实现该值**:recordly 侧注册表只读 DisplayName/InstallLocation
    /// (version/nsis_windows.go:114-115),QuietUninstallString 全仓无消费点。
    /// 此为 TASKS-MEDIA §2 要求的能力预留,键位与值名待 M-C 实证。
    QuietUninstallString,
}

/// NSIS 通道(recordly 一类"上游只发在线安装器"的模块)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nsis {
    /// 静默安装参数:hanxi recordly 实证 `/S /D=<targetDir>`
    /// (version/nsis_windows.go:31-33 语义、:52 拼命令行)。
    /// 两条反直觉硬约束必须照抄(nsis_windows.go:35-37):`/D=` **恒为最后一个参数**、
    /// 且**整体不加引号**(引号会被 NSIS 算进目录名,带空格路径同理翻车)。
    pub silent_args: String,
    /// 已装真相:recordly 实证 [`InstalledProof::DirAnchor`](manager.go:327-328 stat exe);
    /// 机主期望的 [`InstalledProof::RegistryUninstall`] 见该档的如实批注
    pub proof: InstalledProof,
    /// 外部安装卫兵:扫 HKCU 卸载视图找同名**非托管**安装,命中就拒装——
    /// electron-builder oneClick 会按 InstallLocation 静默卸掉上一个安装,
    /// 连带抹掉用户自装副本是红线(recordly/version/manager.go:32-33、:163、:219-221;
    /// 键位与判据 nsis_windows.go:94-131)。空串 = 不做卫兵。
    pub guard_display_name: String,
    /// oneClick 语义 ⇒ 固定单版本目录、多版本共存形同虚设
    /// (recordly/version/manager.go:23-33:`installDirName = "recordly"` + 单目录设计说明)。
    /// true 时版本表只允许一份已装记录,"切换版本"= 覆盖重装,不得并列多版本。
    pub single_version_dir: bool,
    /// 卸载口径,见 [`NsisUninstall`]
    pub uninstall: NsisUninstall,
    /// 装完清理安装器顺手建的桌面/开始菜单快捷方式(它们指向托管目录、可绕过百工启停):
    /// recordly/version/nsis_windows.go:135-138 `cleanupShortcuts`「静默安装会顺手创建桌面/
    /// 开始菜单快捷方式……托管模式装完后删掉」,best-effort(:137:OneDrive 重定向桌面等
    /// 拿不到的路径静默跳过)
    pub strip_shortcuts: bool,
    /// 要不要 UAC:recordly 是 HKCU per-user 安装(卫兵开的是 `registry.CURRENT_USER`,
    /// nsis_windows.go:98)⇒ false。perMachine 型 NSIS 需提权,由通道方填 true
    pub requires_elevation: bool,
    /// 有无进程托管面:recordly 有 JobObject 启停与窗口唤起
    /// (recordly/module.go:1 原文「版本管理 + JobObject 托管启停 + 窗口唤起」)⇒ true
    pub hosts_process: bool,
    /// 残留语义:recordly 实证 [`Residue::DirKeepsRegistry`]
    pub residue: Residue,
}

/// 「只交付安装包」通道(douzy 型):下载 + 校验 + 拉起上游向导让用户手点,
/// 百工完全不接管安装结果与进程。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallerLaunch {
    /// 已装真相:恒 [`InstalledProof::Unknowable`]
    pub proof: InstalledProof,
    /// 无进程托管面:douzy/service.go:146-147「不 Wait、不绑 JobObject、不探测生命周期」
    pub hosts_process: bool,
    /// 不提权:UAC 授权与向导全程由用户操作(douzy/service.go:147),百工不代跑
    pub requires_elevation: bool,
    /// 残留语义:恒 [`Residue::CacheOnly`]
    pub residue: Residue,
    /// 拉起向导时附带的参数,空串 = 原样交互式启动。
    /// 实证:douzy/service.go:159 `cmd := exec.Command(exe)` 无参、:160 工作目录置于
    /// 安装包所在隔离目录。**刻意不设静默参数**:本通道的前提就是"用户在向导里手点"
    /// (douzy/module.go:7「交还用户,并可一键拉起上游 NSIS 安装向导」、:9-11「为何止步于此:
    /// 上游尚处内测期、壳源码未公开……停在『版本+下载』边界……不背内测黑盒产品的运行期风险」)
    pub launch_args: String,
    /// 交还用户前对落地包加一道最低断言:PE `MZ` 魔数。
    /// 实证:douzy/version/downloader.go:159-167 `verifyPEMagic`「安装包 exe 无 zip 布局可自检,
    /// PE 魔数是『落地文件确实是可执行体而非 HTML 错误页/截断残片』的最低断言」。
    /// 另两道闸(官方 sha256、字节数)在 [`super::fetch`] 层已强制,不在这里重复声明
    /// (douzy/module.go:6-7「官方 sha256 + 字节数 + PE 魔数三重校验」;sha256 比对见
    /// downloader.go:147-155、字节数 :124-130)
    pub require_pe_magic: bool,
}

/// 落位与卸载的执行语义 —— 与 [`AssetRule`] 正交:`AssetRule` 说"挑哪个包",
/// 这里说"装完之后东西归谁管"。
///
/// hanxi 未实现成字段,百工新增(TASKS-MEDIA §2 缺口表第 1 行):hanxi 的分支散在各模块
/// service 层(解包 / `msiexec /a` / `NSIS /S` / `Add-AppxPackage` / 发射后不管五套写法),
/// 版本表要按通道讲清"已装凭什么、卸载删什么、要不要提权",必须先数据化。
/// 形态专属参数进变体结构,跨形态共用的四条语义(真相/进程面/提权/残留)每个变体都带一份,
/// 由 [`InstallChannel`] 的访问器统一读出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallChannel {
    /// 解包落位:默认形态,bili23/flclash/airsnip/frpc/openidea 与 piclite 的管理提取都属此族
    PortableZip(PortableZip),
    /// MSIX:原包缓存 + 当前用户部署 + AUMID 激活,无解包无锚点无进程托管免提权
    /// —— **nanazip 预留**(hanxi internal/modules/nanazip/models.go:5-10)
    Msix(Msix),
    /// MSI:`/a` 管理提取或 `/i /qn` 静默安装,见 [`MsiFlow`]
    Msi(Msi),
    /// NSIS:`/S /D=<dir>` 静默安装 + 外部安装卫兵 + 单版本目录
    Nsis(Nsis),
    /// 仅拉起安装向导:包已下载、未安装、安装结果不可知
    InstallerLaunch(InstallerLaunch),
}

/// MSIX 通道参数:装/卸/激活全部以包身份为准
/// (hanxi nanazip/models.go:1-3 原文「查询/安装/卸载/激活全部以此为准」)。
/// **刻意不实现 Default**:默认的 `proof: DirAnchor` / `residue: DirOnly` 对本通道全是错的,
/// 必须显式填,免得 nanazip 落地时抄默认值抄出谎报。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Msix {
    /// 包身份四元组,见 [`PackageIdentity`]
    pub identity: PackageIdentity,
    /// 已装真相:恒 [`InstalledProof::PackageRegistration`]
    pub proof: InstalledProof,
    /// 装后必须回查版本号全等才算成功:nanazip/service.go:244-246
    /// 「部署后回查版本号一致才算成功」,期望值即 `apppackage.InstallOptions.ExpectedVersion`
    /// (platform/apppackage/api.go:34);回查不过按失败收敛,不认"装了但版本不对"
    pub version_equal_gate: bool,
    /// 恒 false:部署面是"当前用户"注册(platform/windows/apppackage.go:95),无 UAC 前置;
    /// 真被系统拒了走 `APP_PACKAGE_ACCESS_DENIED` 错误码如实报错
    /// (windows/apppackage_script.go:95),不是回头去提权
    pub requires_elevation: bool,
    /// 恒 false:激活的进程在 JobObject 与句柄体系外(TASKS-MEDIA §5 已知坑末条),
    /// hanxi 侧只 `Query` 确认存在后 `Activate`(nanazip/service.go:188),无启停监督面
    pub hosts_process: bool,
    /// 残留语义:恒 [`Residue::PackageUnregisterKeepCache`]
    pub residue: Residue,
}

impl Default for InstallChannel {
    fn default() -> Self {
        InstallChannel::PortableZip(PortableZip::default())
    }
}

impl InstallChannel {
    /// 便携解包通道的简写构造(默认四档:锚点真相 / 托管进程 / 免提权 / 删目录即净)。
    pub const fn portable_zip() -> Self {
        InstallChannel::PortableZip(PortableZip {
            proof: InstalledProof::DirAnchor,
            hosts_process: true,
            requires_elevation: false,
            residue: Residue::DirOnly,
        })
    }

    /// 「已装」凭什么(§2 通用字段 1)。
    pub fn proof(&self) -> InstalledProof {
        match self {
            InstallChannel::PortableZip(c) => c.proof,
            InstallChannel::Msix(c) => c.proof,
            InstallChannel::Msi(c) => c.proof,
            InstallChannel::Nsis(c) => c.proof,
            InstallChannel::InstallerLaunch(c) => c.proof,
        }
    }

    /// 百工管不管得住这个模块的进程(§2 通用字段 4)。
    /// false → 启停/唤窗/探活整块 UI 都不该出现,不是灰掉。
    pub fn hosts_process(&self) -> bool {
        match self {
            InstallChannel::PortableZip(c) => c.hosts_process,
            InstallChannel::Msix(c) => c.hosts_process,
            InstallChannel::Msi(c) => c.hosts_process,
            InstallChannel::Nsis(c) => c.hosts_process,
            InstallChannel::InstallerLaunch(c) => c.hosts_process,
        }
    }

    /// **安装期**要不要 UAC(§2 通用字段 2);运行期提权另由 [`Quirks::ELEVATE`] 表达。
    pub fn requires_elevation(&self) -> bool {
        match self {
            InstallChannel::PortableZip(c) => c.requires_elevation,
            InstallChannel::Msix(c) => c.requires_elevation,
            InstallChannel::Msi(c) => c.requires_elevation,
            InstallChannel::Nsis(c) => c.requires_elevation,
            InstallChannel::InstallerLaunch(c) => c.requires_elevation,
        }
    }

    /// 卸载删什么、留什么(§2 通用字段 3)。
    pub fn residue(&self) -> Residue {
        match self {
            InstallChannel::PortableZip(c) => c.residue,
            InstallChannel::Msix(c) => c.residue,
            InstallChannel::Msi(c) => c.residue,
            InstallChannel::Nsis(c) => c.residue,
            InstallChannel::InstallerLaunch(c) => c.residue,
        }
    }

    /// MSIX 包身份;非包注册通道返回 None(piclite/recordly 的 MSI/NSIS 也不返回)。
    pub fn package_identity(&self) -> Option<&PackageIdentity> {
        match self {
            InstallChannel::Msix(c) => Some(&c.identity),
            _ => None,
        }
    }

    /// 通道人话名,供卸载确认框与版本表注脚(§2 判据「不得显示成已装」的文案底座)。
    pub fn label(&self) -> &'static str {
        match self {
            InstallChannel::PortableZip(_) => "解包便携",
            InstallChannel::Msix(_) => "MSIX 包",
            InstallChannel::Msi(_) => "MSI",
            InstallChannel::Nsis(_) => "NSIS 安装器",
            InstallChannel::InstallerLaunch(_) => "仅交付安装包",
        }
    }
}

/// 单模块完整描述 —— bg-modules 的 spec.rs 只实例化这个结构。
///
/// T-C 两轮新增的能力声明位共 27 个(含 2026-12-04 的 [`ActionSupport`] 一位):**顶层 14**(`actions`/`has_main_window`/
/// `has_stdout_log`/`config_dir`/`repo_url`/`shortcut_name`/`install_channel`/
/// `idle_policy`/`idle_requires_window_closed`/`min_version`/`radar_opt_out`/
/// `data_dir_shared_with_upstream`/`uninstall_advisory`/`quit_advisory`)、
/// 2026-12-07 列表闸(`ListShapeGates`,DECISIONS §6.7 第 8/9 条)再补 **2 枚顶层位**
/// (`tag_glob`/`require_official_digest`),顶层 14→16、总数 27→29。
/// **[`Layout`] 2**(`required`/`anchor_at_root`)、**[`ProcessRule`] 7**
/// (`env`/`grace_ms`/`ready_probe`/`quit_signal`/`settle_timeout_ms`/`detached_ok`/
/// `spawn_flags`)、**[`ToolAction`] 3**(`proof_class`/`title_for`/`served`)、**[`Channel`] 1**(`asset`)。
/// 全部带默认值:字段级 `#[serde(default)]`(旧序列化数据缺键可解)+ [`Spec::default`],
/// 故任何构造点都能以 `..Default::default()` 续写,不必读遍全字段。
/// 归属纪律:形态专属数据(MSIX 身份四元组、NSIS 参数、MSI flow)收进
/// [`InstallChannel`] 变体;进程面数据收进 [`ProcessRule`];布局自检收进 [`Layout`] ——
/// `anchor_at_root` **必须**在 Layout 而不是顶层:`tree::locate_anchor` 只借到 `&Layout`,
/// 放顶层它就看不见,判据就会在两个地方各写一遍。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spec {
    /// "snipaste" —— 兼作 versions/<id>/ 目录名与 RPC 路由键
    pub id: &'static str,
    pub name_cn: &'static str,
    pub source: Source,
    pub asset: AssetRule,
    pub layout: Layout,
    pub process: ProcessRule,
    pub update: UpdateRule,
    pub quirks: Quirks,
    /// 模块自有快捷动作(§2.1 `actions`)。空 = 该模块除通用启停外没有命令面,
    /// UI 不得渲染动作槽(hanxi 的等价物是视图里的 `v-for="action in adapter.actions"`,
    /// AirSnipView.vue:36-43 —— 没声明的模块就没有这个槽)。
    #[serde(default)]
    pub actions: Vec<ToolAction>,
    /// 有无主窗口可唤(§2.1 `has_main_window`)。false → 「打开窗口」钮不出现,
    /// 唤窗语义由 [`Spec::actions`] 里的等价命令(如 airsnip 的 settings)承担。
    /// 前置条件是 [`InstallChannel::hosts_process`] 为真:通道本身不托管进程时
    /// (MSIX 激活体外、douzy 发射后不管),窗口面根本无从谈起,本字段必须为 false。
    #[serde(default)]
    pub has_main_window: bool,
    /// 有无 stdout 日志面(§2.1 `has_stdout_log`)。hanxi 全仓只有 frpc 与 piik 两个模块
    /// 接了 `cmd.StdoutPipe()`(frpc/instance/instance.go:167、piik/instance/instance.go:179),
    /// 其余 GUI 工具的日志区是空壳 —— 故日志区必须按能力渲染而非默认铺满。
    #[serde(default)]
    pub has_stdout_log: bool,
    /// 被托管工具**自己的**配置目录(§2.1 `config_dir`)。
    /// 记号约定:允许 `%APPDATA%`(airsnip/openidea 这类上游自带用户数据目录)与
    /// `%DATA_ROOT%`(百工数据根,`bg-kernel::dataroot` 解析:便携 `baigongdata\`
    /// 或 `%APPDATA%\baigongdata`)两种记号,由装配根展开;
    /// 空串 = 该工具无独立配置目录。展不开就整卡不渲染,**不得拿半截路径去撞 explorer**
    /// (hanxi airsnip/instance/config.go:53-54 原文:空串时"不得拿空串去 explorer 撞运气")。
    /// 与 [`DataRelocate::native_dir`] 的分工:native_dir 是"重定向前的落点"(引擎用,可空),
    /// 这里是"给用户看、给用户开的那扇门"(UI 用,hanxi 三份模块全部实证非空)。
    #[serde(default)]
    pub config_dir: String,
    /// 上游仓库页(§2.1 `repo_url`)。hanxi 每模块各自 `RepositoryURL() → version.RepoURL()`
    /// 拼字符串(airsnip/service.go:686、openidea/service.go:604),百工收进 spec 一处,
    /// 版本表逐行 Release 链接(超越点 3)由它 + 版本号派生。空 = 无公开仓库。
    #[serde(default)]
    pub repo_url: String,
    /// 桌面快捷方式名(`""` = 不提供该入口)。hanxi 建快捷方式时名字是**调用点字面量**
    /// (airsnip/service.go:682 `"AirSnip 轻截"`、openidea/service.go:600 `"OpenIDEA"`),
    /// 与 name_cn 同值但语义不同:这是落在桌面的文件名,改名史必须留在数据里。
    #[serde(default)]
    pub shortcut_name: String,
    /// 落位/卸载通道:已装真相、进程面、提权、残留四条语义都挂在选中的变体上,
    /// 读出走 [`InstallChannel::proof`] 等访问器。默认 = 便携解包,现有三份 spec 不受影响。
    #[serde(default)]
    pub install_channel: InstallChannel,
    /// 空闲退出策略,**默认 [`IdlePolicy::Never`] = 不巡检不自动退**。
    /// 默认取 Never 是刻意的:piik/flclash/rustdesk 这类常驻工具的"不因闲退出"
    /// 是产品裁决(flclash/service.go:116-119、piik/module.go:6-13),
    /// 漏填若落在"会退"一侧,就等于把别人的红线当成自己的默认值修掉了。
    /// 与 [`ProcessRule`] 的 args/env 模板同族消费(TASKS-PIIK.md §2 #1/#4/#5/#13)。
    #[serde(default)]
    pub idle_policy: IdlePolicy,
    /// 阈值档的附加判据:主窗口开着就不算空闲。hanxi 实证
    /// ccswitch/service.go:153、:165-172 与 everything/service.go:164、:175 都读
    /// `IsMainWindowOpen()`/`IsSearchWindowOpen()` 再比时长。
    /// `idle_policy = Never` 时本位无意义(不巡检),填什么都不会改变行为。
    #[serde(default)]
    pub idle_requires_window_closed: bool,
    /// **功能下限闸**:低于该版本的上游 release **在列表层整体出局**(不进版本表)。
    /// hanxi 实证 piik:`version/remote.go:44-48` `minHostedVersion = "1.1.0"`
    /// 原文「以下一律不入列表:更早版本无本机读模式…装了也起不来——**宁拒不猜**」,
    /// 出局点在 `parseReleasesBody`(`version/check_update.go:29-30` 印证
    /// 「预发布通道已在 parseReleasesBody 过滤(连同低于托管下限 v1.1.0 的历史版本)」)。
    /// 三条边界必须照抄:① 比较是**数值分段**比较,不是字典序
    /// (0.10 < 0.9 的陷阱,remote.go:44-47 点名);② **导入本地链与 Start 链不受闸**
    /// (`importlocal.go:25-35`、`service.go:726-746` 实证不查下限 —— 这是它的如实缺口,
    /// 不是百工的偷懒,别顺手补成全链硬闸);③ 展示层若把出局原因说给用户,
    /// 走 §2.1 的 `note` 字段,不要静默吞掉。`None` = 不设下限(现有五份 spec 全为 None)。
    ///
    /// TODO(接线,主会话;fetch.rs 不归本子任务):闸的落点是**列表层**,而
    /// `bg_artifact::fetch::releases` 与 `fetch::releases_blocking` 只收
    /// `&Source` 不收 `&Spec`,拿不到下限 —— 过滤必须写在拿得到 spec 的调用侧:
    /// `bg_app::bootstrap` 的三处 `fetch::releases` 消费点(`HostedCommand::ListRemote` 分支、
    /// overview 组装、雷达前的预取)与 `bg_app::radar::check_one` 四处
    /// `fetch::releases(&spec.source)` 之后各补一句
    /// `list.retain(|r| !spec.below_min_version(&r.version));`,
    /// 或用 [`Spec::below_min_version`] 在 `trait_::Module` 的列表默认实现里收口。
    /// **只在列表消费点加,不许挪到 download/start 链上** —— 那会替 hanxi 补出它没有的
    /// 全链硬闸,破坏上面第②条的如实性。
    #[serde(default)]
    pub min_version: Option<String>,
    /// **tag 形状闸(含预发布剔重)**:填了它,列表层只留"非预发布 ∧ tag 过本 glob"的行。
    ///
    /// 语法**逐字沿用 [`Channel::tag_glob`]**:同一枚 [`glob_match`](大小写不敏感、
    /// `*` 通配、其余字面),对 **tag 原文**匹配(不剥 `v`;tag 空 = 站点来源,
    /// 回落归一化值,与 `nanazip::stable_candidate` 的回落同形)。**不许发明第二套
    /// glob 语义**(档案 #2:同一判据两处各写一遍必然分家)。
    ///
    /// 实证动机(DECISIONS §6.7 第 9 条;hanxi 早有这一位,百工引擎今天只剔 draft):
    /// - windterm 实测 32 条 release 里 13 条旧形制(`2.2`/`v0.8`/`0.93` 这类)
    ///   与 9 条 `prerelease=true` 行混进版本表(hanxi `version/remote.go:58-60`
    ///   的 `^\d+\.\d+\.\d+$` 本就挡掉,`crates/bg-modules/src/windterm/facts.rs`
    ///   `is_stable_tag_shape` 注释点名"百工引擎侧今天没有这一位");
    /// - crossdesk 更极端:滚动 `latest` 一条挂 **528 个资产**(历年全部二进制,
    ///   spec-draft-crossdesk.md §2,2026-12-07 实测复核),不排除就把一堆历年二进制
    ///   当"版本"列出来;同一行 GitHub 预发布旗为 **false** ⇒ 光靠 flag 挡不住,必须有形状闸。
    ///
    /// **为什么不复用 [`Spec::min_version`]**:min_version 是**功能下限**(数值分段比较,
    /// "低于这条线装了也起不来");本位是**字符串形状**(旧形制/滚动条目/平台前缀
    /// 不是"太旧",是"根本不是版本")。拿下限挡形状会**误伤整条版本线** ——
    /// piik 的 spec 注释已把这条写死("两条独立轴今天恰好圈住同一批版本,但不许合并
    /// 成一条",`crates/bg-modules/src/piik/spec.rs` 的 min_version 注),
    /// ccswitch 的实测账同族(拿下限挡 `v3.9.0-N` 会连 3.9.0 整线一起误伤,
    /// `crates/bg-modules/src/ccswitch/facts.rs` MEASURED_MALFORMED_TAG_ROWS 注)。
    ///
    /// `Some` 时两子档**固定序**:① `pre_release`(只看 GitHub flag)→ 拒因
    /// [`crate::fetch::GateVerdict::Prerelease`];② tag 不过 glob → 拒因 TagShape。
    /// 预发布在前与 hanxi 三重闸同序(`Draft ∥ Prerelease ∥ 非四段 tag`,
    /// `bg-modules/src/nanazip/mod.rs::stable_candidate`)。**flag-only 刻意不扩成
    /// "tag 含 - 即预发布"**:crossdesk 的稳定线全带 `-YYYYMMDD` 日期段,tag 含 `-`
    /// 不等于预发布(recordly 的双依据在 hanxi 是**通道层**判据,通道层今天未接线)。
    ///
    /// **默认 `None` = 现状**:预发布行照常入列(termora 的账本明写"beta 恒全量在册",
    /// `crates/bg-modules/src/termora/spec.rs`)。在册 15 家今天全为此档,零行为变化;
    /// 谁要收紧谁显式填,并改自己的判据。
    /// 消费点 = [`crate::fetch::gate_releases`](列表层,四消费点同口径);
    /// 下载/启动链不闸 —— 与 [`Spec::min_version`] 的第②条如实边界同形。
    /// glob 表达不了的账如实登记:`*` 说不出"段数/数字段",crossdesk 的
    /// `v1.1.0-beta-*`(flag=false)与四段旧形一类挡不干净;方言层可在本位之上
    /// 更紧(如 `windterm::is_stable_tag_shape`),**不许更松**。
    #[serde(default)]
    pub tag_glob: Option<String>,
    /// **摘要必需档**:true = 没有任何资产带官方 SHA-256 摘要的 release,
    /// **在列表层整体出局**,拒因点名"无官方摘要"。
    ///
    /// 现状(默认 false = 今天的行为):`releaseinfo::digest_grade` 只做**展示分级** —
    /// 无摘要行挂"无摘要"徽章但仍入列、仍可被**不校验地安装**(§6.7 第 8 条受害名单:
    /// windterm 32 条实测全无任何官方摘要,稳定线照列;piik/quicklook 同卡)。
    /// hanxi 对同一批标的的口径相反:「无摘要不入列表」硬闸
    /// (`ccswitch/version/remote.go:243-248`、windterm 同形,见
    /// `crates/bg-modules/src/ccswitch/facts.rs` 的 MEASURED 账注)。
    /// 本位把"诚实降级"从口头变成机制:填 true 的模块走 hanxi 档。
    ///
    /// 判据核**复用** [`crate::releaseinfo::release_digest_grade`] == Official
    /// ("任一资产带官方强摘要即算有",与其取最高档的判据同向;hex 判定全仓只此一份,
    /// 不再起第二份)。弱摘要(SHA-1/MD5)在填了本位时同样出局 —— 只能判传输无损,
    /// 不是防篡改信任根,"宁缺毋假"档不容它。**零资产行也走本档出拒因**:
    /// 拒因只许说"无官方摘要",不许洗成"没有资产/没有匹配资产" ——
    /// 摘要洞报成资产洞 = 另一种"静默少几条"。
    ///
    /// 次序:在 [`Spec::tag_glob`] **之后**判(hanxi 三重闸同序:形状在前、摘要在后;
    /// 一条 release 只拿第一个拒因,见 [`crate::fetch::list_verdict`])。
    /// 默认 false 的理由与 tag_glob 同文:在册 15 家今天全不收紧,零行为变化;
    /// windterm 填它会清空稳定线列表,那是上游没摘要的事实,不是引擎 bug。
    #[serde(default)]
    pub require_official_digest: bool,
    /// **雷达退订位**:有版本列表,但**不进「可用更新」**。
    /// 与 [`Source::None`] 正交,必须分开:`Source::None` 说的是"没有版本面可查"
    /// (服务型仅钉版本安装,如 douzy/piik 的旧口径),本字段说的是"有列表、可手动追更、
    /// 但产品裁决不自动提醒"。hanxi 首例即 piik:`module.go:6-13`「刻意不实现
    /// extapi.UpdateChecker(仓内首例:不是契约欠账,是主动不挂雷达)…
    /// 后人勿把它当遗漏顺手补上 CheckUpdate」,而比较链**保留不接**(`check_update.go:31`)。
    /// 现状缺陷出处:`bg-app/src/radar.rs` 的 `pick_update` 只在 `Source::None` 早退
    /// (`bg_app::radar::pick_update` 现在只在这条早退分支上判"有没有版本面"),
    /// 因此"有列表但不追更"的模块会被误点亮 —— 本字段就是给它用的。
    /// 另注 frpc:全仓 `func (m *Module) CheckUpdate` 实现者清单里没有 frpc
    /// (airsnip module.go:115-119、openidea module.go:103-106 都有),
    /// 而它有远程列表(frpc/service.go:99)—— **是缺席还是裁决,hanxi 未置一词**,
    /// 百工侧先按现状置 true,注释里留痕,翻不翻由机主定。
    #[serde(default)]
    pub radar_opt_out: bool,
    /// **数据目录是否与上游共享**:true = 百工托管实例与用户自装/外部启动的副本
    /// 读**同一份**数据,托管侧的改写同样作用于外面那个。
    ///
    /// hanxi 只有包注释、没有声明位,百工新增(TASKS-PIIK.md §2 #13 的"如实边界"一侧)。
    /// 原文正是机主要求保留的**两条如实边界**,出处 `airsnip/instance/config.go:24-27`:
    /// 「两条如实的边界,请勿在后续维护中当成 bug 修掉:——配置文件是上游的**全局单文件**,
    /// 改写同样作用于用户自己独立安装/外部启动的 AirSnip(它们读同一份 config.toml)
    /// ——这不是 Hanxi 越界,是上游把配置做成了全局态;决策已确认接受该连带效果」。
    /// openidea 同口径(`openidea/instance/config.go:22-25`「托管实例与机主日常实例共用
    /// %APPDATA%\ai.l0ng.openidea,接管同样作用于外部实例读取的同一份 settings.toml」);
    /// flclash 更硬 —— 数据与文件锁同源共享(`flclash/service.go:33-35`
    /// `dataDirName = "com.follow/clash"`、`:39-40`「配置数据在 %APPDATA% 用户目录,各版本共享」)。
    /// false = 数据随托管目录走(改道型:piik 的托管 client.json/logs、frpc 的
    /// `%DATA_ROOT%\runtime\frpc`),接管不会碰用户自装副本。
    /// **用途**:接管/卸载/改写配置前的免责告示必须由它派生 —— 把 true 谎报成 false,
    /// 等于让用户以为百工只动自己那份(airsnip 第二条边界讲的就是这种连带)。
    #[serde(default)]
    pub data_dir_shared_with_upstream: bool,
    /// 卸载前置告示(空串 = 无告示可说,确认框不渲染附注)。
    /// 实证 recordly 的自装副本话术(`recordly/version/manager.go:219-221` 原文):
    /// 「检测到独立安装的 Recordly(%s)。在线安装会覆盖其安装位置,**请先在系统
    /// 「设置-应用」中卸载该版本**(配置与录像不受影响),或用「导入本地」将其收编」——
    /// hanxi 把它烧在卫兵报错串里(只在命中时出现);百工侧它是卸载确认框的常驻附注,
    /// 与 [`InstallChannel::residue`] 配套读(recordly 的残留档正是
    /// [`Residue::DirKeepsRegistry`]:卸载表条目与快捷方式确实会留下)。
    #[serde(default)]
    pub uninstall_advisory: String,
    /// **优雅退出的后果告示**:必须在确认框里先说,不能等用户点完再让他看见画面变黑。
    ///
    /// 实证 hanxi piik 把它做成了一等 RPC 面 —— `piik/service.go:848-850` 原文:
    /// 「但对正在看播的观众而言,优雅与强杀没有区别——**优雅停 = 当场断播**。
    /// 这句话必须说在前面,不能等用户点完退出再让浏览器里的画面变黑」;
    /// `:857-859` external 档另说「当前是外部自行启动的 piik 实例,Hanxi 不会终止它;
    /// 如需退出请在启动它的那个窗口里按 Ctrl+C 或直接结束该进程」、
    /// `:861-865` 在跑档给全文「正在观看的观众当场断播,已分发的局域网/公网邀请链接
    /// 随之失效,捕获子进程与隧道进程一并回收。配置与日志留在 Hanxi 数据根,不受退出影响」、
    /// `:867-868` 停止态只说机制(stdin 优雅通道 + 宽限 + JobObject 兜底)。
    /// 本字段承载"必须先说的那句"(在跑档那条);**分态话术**仍由方言层按
    /// [`ProcessRule::quit_signal`] 与 external 分档派生,不许把它塞回 UI 硬编码。
    /// 空串 = 该模块退出无外部可见后果,或 hanxi 未实现该面。
    /// 实现者清单只有三家(**flclash/airsnip/frpc/openidea 都没有**):
    /// piik(本字段出处)、`dbx/service.go:531-536`、`gonavi/service.go:517-521`,
    /// 三家注释同口径「托管退出预告文案(前端"退出"按钮确认框在执行 Quit 前展示)」,
    /// 且都强调**话术收口在后端,前端不得自造第二套口径**(`dbx/service.go:581`)。
    #[serde(default)]
    pub quit_advisory: String,
}

/// 能力字段的默认值:无动作、无主窗、无日志、路径串全空、便携解包通道、
/// **空闲不退**(`IdlePolicy::Never`)、**无下限闸**、**无形状闸**(`tag_glob` = None,
/// 预发布行照常入列)、**摘要降级展示不剔**(`require_official_digest` = false)、
/// **不退订雷达**、
/// **不共享数据目录**、**两条告示为空**、进程面新增位全空
/// (`env`/`grace_ms`/`ready_probe`/`settle_timeout_ms` 皆空、`quit_signal` = WindowClose、
/// `detached_ok` = false、`spawn_flags` = 空集)。
/// 取这份默认即"该模块只声明版本面,辅助区一律不渲染,常驻不被闲退",与 T-A 的
/// 「空/false 不渲染」判据同向 —— 漏填只会让 UI 少一块,不会让 UI 说谎、
/// 也不会把 piik/flclash 的"不因空闲退出"红线当欠账补掉。
/// 特别说明三个"漏填即安全"的默认:`ready_probe = None`(宁可不做就绪判定,也不拿
/// "进程活着"冒充就绪)、`grace_ms = None`(引擎默认档,不放慢也不提前杀)、
/// `detached_ok = false`(默认随宿主 JobObject 收口,不会留孤儿进程)。
impl Default for Spec {
    fn default() -> Self {
        Self {
            id: "",
            name_cn: "",
            source: Source::None,
            asset: AssetRule::PortableZip {
                pattern: String::new(),
            },
            layout: Layout::default(),
            process: ProcessRule::default(),
            update: UpdateRule {
                radar: RadarPolicy::default(),
                strip_suffixes: Vec::new(),
            },
            quirks: Quirks::default(),
            actions: Vec::new(),
            has_main_window: false,
            has_stdout_log: false,
            config_dir: String::new(),
            repo_url: String::new(),
            shortcut_name: String::new(),
            install_channel: InstallChannel::default(),
            idle_policy: IdlePolicy::default(),
            idle_requires_window_closed: false,
            min_version: None,
            tag_glob: None,
            require_official_digest: false,
            radar_opt_out: false,
            data_dir_shared_with_upstream: false,
            uninstall_advisory: String::new(),
            quit_advisory: String::new(),
        }
    }
}

impl Spec {
    /// **功能下限闸的纯判据**:该版本是否低于 [`Spec::min_version`],因而在列表层出局。
    ///
    /// 比较走 [`crate::versioncmp::Version`] 的**数值分段**,绝不用字符串序 ——
    /// hanxi 点名过同一个陷阱(`piik/service.go:1028-1030` 原文
    /// 「目录名的字典序对 0.10.0/0.9.0 这类多位数段有误,必须数值分段比较」;
    /// 出局点 `piik/version/remote.go:261-263` 即
    /// `versioncmp.Compare(tag, minHostedVersion) < 0 → continue`,常量与理由 :44-47)。
    ///
    /// 三条边界(与 [`Spec::min_version`] 的注释同文,这里是可执行形态):
    /// - `min_version = None` → 恒 `false`:不设闸,现有五份 spec 全为此档;
    /// - 候选版本解析不了 → **`true`(出局)**:hanxi 在同一个循环里先要求 tag 过
    ///   `^v\d+\.\d+\.\d+$`(`remote.go:258-260`),解析不了的本就进不了列表 —— 宁拒不猜;
    /// - 下限自己写错(解析不了)→ `false` 并 debug_assert:作者的笔记不该屠掉整张版本表,
    ///   但测试里必须炸出来(`debug_assert` 即为此设)。
    ///
    /// **只在列表层消费**(接线上线见 [`Spec::min_version`] 的 TODO);
    /// **导入链与 Start 链不得调用它** —— hanxi 那两条链就不查下限
    /// (`piik/version/importlocal.go:26-35` 只过布局自检、`piik/service.go:726-746`
    /// startOwned 只 resolveActiveVersion),那是它的如实缺口,百工不假装全链硬闸。
    pub fn below_min_version(&self, version: &str) -> bool {
        let Some(floor) = self.min_version.as_deref() else {
            return false;
        };
        let Some(got) = crate::versioncmp::Version::parse(version) else {
            return true;
        };
        match crate::versioncmp::Version::parse(floor) {
            Some(min) => got < min,
            None => {
                // 下限自己写错:不拿作者的笔误屠掉整张版本表(返回 false = 不闸),
                // 但除"刻意留空串"外的解析失败都是 spec 作者缺陷,debug 构建里当场叫。
                debug_assert!(
                    floor.is_empty(),
                    "spec {} 的 min_version {floor:?} 解析不了,下限闸按不生效处理",
                    self.id
                );
                false
            }
        }
    }

    /// 列表层今天是否声明了**任何一道闸**(下限/形状/摘要)。
    /// 唯一用途是 [`crate::fetch::gate_releases_detailed`] 的快路径:三道全空 = 原样直通,
    /// 不逐行调判据(在册 15 家里只有 piik 填了下限,其余全走这条快路径)。
    /// **闸的语义不看这里** —— 逐行判据一律走 [`crate::fetch::list_verdict`]。
    pub fn has_list_gate(&self) -> bool {
        self.min_version.is_some() || self.tag_glob.is_some() || self.require_official_digest
    }

    /// 本模块**有没有版本列表可列**(`Source::None` = 没有)。
    /// 只说取数面,与"要不要提醒"完全无关 —— 后者是 [`Spec::radar_opt_out`]。
    pub fn has_version_list(&self) -> bool {
        !matches!(self.source, Source::None)
    }

    /// 本模块是否允许参与"可用更新"判定:没列表(`Source::None`)或产品退订
    /// ([`Spec::radar_opt_out`])任一成立即 false。
    ///
    /// **正交性由本函数唯一收口**:radar 侧只许读它,不许自己拼 `matches!(source, …)`
    /// 的条件(现状缺陷正是 `bg-app/src/radar.rs` 只认 `Source::None`,见 min_version
    /// 同处 `bg_app::radar::pick_update` 早退分支的批注)。两条轴各管一头:
    /// - `radar_opt_out` **从不**剥夺版本表:版本面走 `fetch::releases`
    ///   (`bg_app::bootstrap` 的三处 `fetch::releases` 消费点一律不看本位);
    /// - `Source::None` **从不**意味着退订:它说的是无版本面可查,填了 opt_out 也不改变它。
    ///
    /// TODO(接线,主会话;radar.rs 只许本子在 `pick_update` 加早退):
    /// `bg_app::radar::check_one` 里仍有一处独立的 `matches!(spec.source, Source::None)`
    /// 预取闸(现约 radar.rs:131-133),它**不看退订位** —— 于是 frpc 这类
    /// "有列表但 opt_out=true"的模块每轮扫描照样打一次 GitHub API(未认证 60 次/小时限流),
    /// 取回列表再被 `pick_update` 丢掉。正确接法:那处条件同样换成 `!spec.radar_eligible()`,
    /// 一次改对两处轴,网络面与判定面同口径。
    pub fn radar_eligible(&self) -> bool {
        self.has_version_list() && !self.radar_opt_out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset_a(name: &str) -> crate::fetch::Asset {
        crate::fetch::Asset {
            name: name.to_string(),
            url: format!("https://x/{name}"),
            browser: Some(format!("https://x/{name}")),
            size: Some(1),
            digest: None,
        }
    }

    /// 裸名形制的两遍:**第一遍一位都不松**(版本段仍是硬门),只有落空才走第二遍;
    /// 第二遍**只在无通配符的精确名上走**。这条判据是当场抓住实现错误的产物——
    /// 第一版把 `bare_name` 短路进了第一遍,于是 `app-9.9.9.zip` 被选成 `2.9.0` 的资产。
    #[test]
    fn bare_name_variant_falls_back_only_after_a_strict_first_pass() {
        let bare = AssetRule::PortableZipBareName {
            pattern: "app.zip".to_string(),
        };
        // 顺序只能在"同一枚 glob 匹配多枚资产"时验 ⇒ 用带通配符的 pattern
        let loose = AssetRule::PortableZipBareName {
            pattern: "app-*.zip".to_string(),
        };
        let matrix = vec![asset_a("app-9.9.9.zip"), asset_a("app-2.9.0.zip")];
        assert_eq!(
            loose.pick(&matrix, "2.9.0").map(|x| x.name.clone()),
            Some("app-2.9.0.zip".to_string()),
            "第一遍必须优先精确命中版本段,不能被兜底抢先"
        );
        // 通配符 pattern ⇒ 第二遍关闭:落空就是落空,不兜
        assert!(
            loose.pick(&matrix, "3.0.0").is_none(),
            "带 `*` 的 pattern 不许走兜底(兜了就会把预发布/异架构名选成稳定版)"
        );
        // 精确裸名 ⇒ 第二遍开:名字里没有版本段也能兜中
        let only_bare = vec![asset_a("app.zip")];
        assert_eq!(
            bare.pick(&only_bare, "2.9.0").map(|x| x.name.clone()),
            Some("app.zip".to_string()),
            "裸名恒定资产的正路就是第二遍"
        );
        // 默认档(PortableZip)零差:同样的裸名仍然挑不中(放宽默认档会把所有家暴露到错版风险)
        let strict = AssetRule::PortableZip {
            pattern: "app.zip".to_string(),
        };
        assert!(
            strict.pick(&only_bare, "2.9.0").is_none(),
            "默认档不许被放宽"
        );
        // NSIS 同族一档（recordly 的实测形制）：纪律与上面**逐条相同**，不许只给 zip 开兜底
        let nsis_bare = AssetRule::NsisBareName {
            pattern: "Setup.exe".to_string(),
        };
        assert_eq!(
            nsis_bare
                .pick(&[asset_a("Setup.exe")], "2.0.0")
                .map(|x| x.name.clone()),
            Some("Setup.exe".to_string()),
            "裸名安装器的正路就是第二遍（单遍时代远程链恒回「无匹配资产」）"
        );
        let nsis_loose = AssetRule::NsisBareName {
            pattern: "Setup-*.exe".to_string(),
        };
        assert!(
            nsis_loose
                .pick(&[asset_a("Setup-2.0.0-beta.exe")], "3.0.0")
                .is_none(),
            "带通配符的 NSIS pattern 不许走兜底（同 zip 那一档的边界）"
        );
        let nsis_strict = AssetRule::Nsis {
            pattern: "Setup.exe".to_string(),
        };
        assert!(
            nsis_strict.pick(&[asset_a("Setup.exe")], "2.0.0").is_none(),
            "Nsis 默认档零差：不许被新档连带放宽"
        );
    }

    #[test]
    fn glob_matches_real_asset_shapes() {
        assert!(glob_match(
            "airsnip-*-win-x64.zip",
            "AirSnip-v1.1.1-win-x64.ZIP"
        ));
        assert!(!glob_match(
            "airsnip-*-win-x64.zip",
            "airsnip-v1.1.1-win-x64.exe"
        ));
        assert!(!glob_match("airsnip-*-win-x64.zip", "latest.json"));
        assert!(glob_match(
            "frp_*windows_amd64*.zip",
            "frp_0.61.1_windows_amd64.zip"
        ));
        assert!(glob_match("snipaste*x64*.zip", "Snipaste-210-x64.zip"));
        assert!(glob_match("latest.zip", "Latest.zip")); // 无星号全等
        assert!(!glob_match("latest.zip", "latest.zip.bak"));
    }

    #[test]
    fn pick_requires_version_in_name() {
        let mk = |n: &str| super::super::fetch::Asset {
            name: n.into(),
            url: String::new(),
            browser: None,
            size: None,
            digest: None,
        };
        let assets = vec![
            mk("airsnip-v1.1.1-win-x64.exe"),
            mk("airsnip-v1.1.1-win-x64.zip"),
            mk("latest.json"),
        ];
        let rule = AssetRule::PortableZip {
            pattern: "airsnip-*-win-x64.zip".into(),
        };
        let got = rule.pick(&assets, "v1.1.1").unwrap();
        assert_eq!(got.name, "airsnip-v1.1.1-win-x64.zip");
        assert!(
            rule.pick(&assets, "9.9.9").is_none(),
            "版本号不在名字 = 不选"
        );
    }

    /// 恒定资产名形制(translucenttb):glob 全等就是防线,pick 不再要求版本在名里;
    /// 而带版本位的形制(第一家)仍要求 —— 两条一起钉,免得"为第二家开的口子"漏到第一家。
    #[test]
    fn const_asset_name_form_picks_without_version_in_name() {
        let mk = |n: &str| super::super::fetch::Asset {
            name: n.into(),
            url: String::new(),
            browser: None,
            size: None,
            digest: None,
        };
        let assets = vec![
            mk("bundle.msixbundle"),
            mk("TranslucentTB-portable-x64.zip"),
            mk("TranslucentTB.appinstaller"),
            mk("winui-x64.appx"),
        ];
        let const_rule = AssetRule::MsixConstAsset {
            pattern: "bundle.msixbundle".into(),
            tag_segments: 2,
        };
        assert_eq!(
            const_rule.pick(&assets, "2026.4").map(|a| a.name.as_str()),
            Some("bundle.msixbundle"),
            "恒定名形制:名不含版本也要挑得中(否则版本表整表谎报「无匹配资产」)"
        );
        // 精确名这条防线仍然成立:同 release 的旁系件一条都不许命中
        for foreign in [
            "TranslucentTB-portable-x64.zip",
            "TranslucentTB.appinstaller",
            "winui-x64.appx",
        ] {
            let only = vec![mk(foreign)];
            assert!(
                const_rule.pick(&only, "2026.4").is_none(),
                "{foreign} 不该命中",
            );
        }
        // 版本位形制(第一家)一个字没动:名字不含版本就是挑不中
        let ver_rule = AssetRule::Msix {
            pattern: "NanaZip_*.msixbundle".into(),
        };
        assert!(
            ver_rule.pick(&assets, "3.1.1422.0").is_none(),
            "第一家的形制:恒定名 bundle.msixbundle 不许被 Msix 变体挑中"
        );
        assert_eq!(
            ver_rule
                .pick(&[mk("NanaZip_3.1.1422.0.msixbundle")], "3.1.1422.0")
                .map(|a| a.name.as_str()),
            Some("NanaZip_3.1.1422.0.msixbundle")
        );
        assert!(
            ver_rule
                .pick(&[mk("NanaZip_9.9.9.9.msixbundle")], "3.1.1422.0")
                .is_none(),
            "带版本位的形制仍要核对版本在名里(防下错通道)"
        );
    }

    /// 形制取数:第一家不填新位 = 四段 + 原 pattern;第二家按声明;非 MSIX 一律 None。
    #[test]
    fn msix_shape_derives_from_asset_rule() {
        assert_eq!(
            AssetRule::Msix {
                pattern: "NanaZip_*.msixbundle".into()
            }
            .msix_shape(),
            Some(MsixShape {
                tag_segments: 4,
                asset_pattern: "NanaZip_*.msixbundle".into()
            })
        );
        assert_eq!(
            AssetRule::MsixConstAsset {
                pattern: "bundle.msixbundle".into(),
                tag_segments: 2
            }
            .msix_shape(),
            Some(MsixShape {
                tag_segments: 2,
                asset_pattern: "bundle.msixbundle".into()
            })
        );
        // 段数声明到四段之外 = 派生不出包版本 ⇒ 没有形制(装配根据此拒,不猜)
        assert_eq!(
            AssetRule::MsixConstAsset {
                pattern: "bundle.msixbundle".into(),
                tag_segments: 5
            }
            .msix_shape(),
            None
        );
        assert_eq!(
            AssetRule::MsixConstAsset {
                pattern: "bundle.msixbundle".into(),
                tag_segments: 0
            }
            .msix_shape(),
            None
        );
        assert_eq!(
            AssetRule::PortableZip {
                pattern: "*.zip".into()
            }
            .msix_shape(),
            None
        );
    }

    #[test]
    fn quirks_bitops() {
        let q = Quirks::ELEVATE.union(Quirks::DATA_RELOCATE);
        assert!(q.contains(Quirks::ELEVATE));
        assert!(!q.contains(Quirks::SINGLE_INSTANCE_GLOBAL));
    }

    /// 本轮新增字段必须能靠功能更新法空着不填(现有/后续构造子的收口方式),
    /// 且默认值一律是"辅助区不渲染"方向 —— 漏填只会少一块 UI,不会谎报能力。
    #[test]
    fn capability_fields_have_defaults() {
        let base = Spec::default();
        let s = Spec {
            id: "t-c",
            name_cn: "能力声明",
            source: Source::Github {
                owner: "o".into(),
                name: "r".into(),
            },
            asset: AssetRule::PortableZip {
                pattern: "r-*-x64.zip".into(),
            },
            layout: Layout {
                anchor: "r.exe".into(),
                ..Default::default()
            },
            process: ProcessRule {
                exe: "r.exe".into(),
                ..Default::default()
            },
            update: UpdateRule {
                radar: RadarPolicy::StableOnly,
                strip_suffixes: vec![],
            },
            quirks: Quirks::default(),
            ..base
        };
        assert!(s.actions.is_empty());
        assert!(!s.has_main_window);
        assert!(!s.has_stdout_log);
        assert_eq!(s.config_dir, "");
        assert_eq!(s.repo_url, "");
        assert_eq!(s.shortcut_name, "");
        assert_eq!(s.install_channel, InstallChannel::default());
        // 默认通道 = 便携解包:锚点真相 + 托管进程 + 免提权 + 删目录即净
        assert_eq!(s.install_channel.proof(), InstalledProof::DirAnchor);
        assert!(s.install_channel.hosts_process());
        assert!(!s.install_channel.requires_elevation());
        assert_eq!(s.install_channel.residue(), Residue::DirOnly);
        assert!(s.install_channel.package_identity().is_none());
        // 负裁决三项:默认不退闲、不设下限、不退订雷达
        assert_eq!(
            s.idle_policy,
            IdlePolicy::Never,
            "默认必须不退闲:flclash service.go:116-119 是产品裁决"
        );
        assert!(!s.idle_requires_window_closed);
        assert_eq!(s.min_version, None);
        assert!(!s.radar_opt_out);
        // 布局自检默认只认锚点
        assert!(s.layout.required.is_empty());
        // 阈值档必须显式声明才存在
        assert_eq!(IdlePolicy::default(), IdlePolicy::Never);
        assert_eq!(IdlePolicy::After(180), IdlePolicy::After(180));
        assert_ne!(IdlePolicy::After(180), IdlePolicy::Never);
    }

    /// 五种形态各自的"已装真相 / 进程面 / 提权 / 残留"必须互不相同且可读出 ——
    /// 这是版本表与卸载确认框唯一的事实来源(TASKS-MEDIA §2)。
    #[test]
    fn install_channels_carry_distinct_truths() {
        let msix = InstallChannel::Msix(Msix {
            identity: PackageIdentity {
                package_name: "40174MouriNaruto.NanaZip".into(),
                package_family: "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc".into(),
                publisher: "CN=E310A153-74A9-4D81-800B-857A8D58408A".into(),
                main_app_id: "NanaZip.Modern".into(),
            },
            proof: InstalledProof::PackageRegistration,
            version_equal_gate: true,
            requires_elevation: false,
            hosts_process: false,
            residue: Residue::PackageUnregisterKeepCache,
        });
        assert_eq!(msix.proof(), InstalledProof::PackageRegistration);
        assert!(
            !msix.hosts_process(),
            "MSIX 激活进程在 JobObject 外,不得声明托管面"
        );
        assert_eq!(msix.residue(), Residue::PackageUnregisterKeepCache);
        assert_eq!(
            msix.package_identity().map(|i| i.main_app_id.as_str()),
            Some("NanaZip.Modern")
        );

        let msi = InstallChannel::Msi(Msi {
            flow: MsiFlow::AdminExtract,
            product_code: None,
            proof: InstalledProof::DirAnchor,
            requires_elevation: false,
            hosts_process: true,
            residue: Residue::DirOnly,
        });
        assert_eq!(msi.proof(), InstalledProof::DirAnchor);
        assert!(msi.package_identity().is_none());

        let nsis = InstallChannel::Nsis(Nsis {
            silent_args: "/S /D=".into(),
            proof: InstalledProof::DirAnchor,
            guard_display_name: "Recordly".into(),
            single_version_dir: true,
            uninstall: NsisUninstall::DirOnly,
            strip_shortcuts: true,
            requires_elevation: false,
            hosts_process: true,
            residue: Residue::DirKeepsRegistry,
        });
        assert_eq!(nsis.residue(), Residue::DirKeepsRegistry);

        let launch = InstallChannel::InstallerLaunch(InstallerLaunch {
            proof: InstalledProof::Unknowable,
            hosts_process: false,
            requires_elevation: false,
            residue: Residue::CacheOnly,
            launch_args: String::new(),
            require_pe_magic: true,
        });
        // douzy 型通道最容易被谎报成"已装":真相与残留两档都必须独立可读
        assert_eq!(launch.proof(), InstalledProof::Unknowable);
        assert_eq!(launch.residue(), Residue::CacheOnly);
        assert!(!launch.hosts_process());
    }

    /// 不含本轮新键的 spec JSON 必须照解(旧数据/旧配置不因能力声明扩面而失效)。
    #[test]
    fn spec_json_without_capability_keys_parses() {
        let json = r#"{
            "id": "legacy",
            "name_cn": "旧数据",
            "source": "None",
            "asset": {"PortableZip": {"pattern": "x*.zip"}},
            "layout": {"tree_prefix": "", "anchor": "x.exe", "fallback": null},
            "process": {"exe": "x.exe", "args": [], "window_class": null,
                        "window_title_like": null, "mutex": null,
                        "messenger": null, "data_relocate": null},
            "update": {"radar": "StableOnly", "strip_suffixes": []},
            "quirks": 0
        }"#;
        let s: Spec = serde_json::from_str(json).unwrap();
        assert_eq!(s.id, "legacy");
        assert!(s.actions.is_empty());
        assert!(!s.has_stdout_log);
        assert_eq!(s.install_channel, InstallChannel::portable_zip());
        // 本轮追加的四项同样可缺省
        assert_eq!(s.idle_policy, IdlePolicy::Never);
        assert_eq!(s.min_version, None);
        assert!(!s.radar_opt_out);
        assert!(s.layout.required.is_empty());
        // 第二轮新增位同样可缺省:进程面 7 项 + 布局 1 项 + 顶层 3 项
        assert!(s.process.env.is_empty());
        assert_eq!(s.process.grace_ms, None);
        assert_eq!(s.process.quit_signal, QuitSignal::WindowClose);
        assert_eq!(s.process.settle_timeout_ms, None);
        assert!(s.process.ready_probe.is_none());
        assert!(!s.process.detached_ok);
        assert!(s.process.spawn_flags.is_empty());
        assert!(!s.layout.anchor_at_root);
        assert!(!s.data_dir_shared_with_upstream);
        assert!(s.uninstall_advisory.is_empty());
        assert!(s.quit_advisory.is_empty());
        // 2026-12-07 列表闸两枚(§6.7 第 8/9 条)同样可缺省,且默认 = 现状:
        // 无形状闸、摘要降级展示不剔
        assert_eq!(s.tag_glob, None);
        assert!(!s.require_official_digest);
        // 动作面缺 proof_class 时必须是"无判据",不能是"已送达"
        assert_eq!(ProofClass::default(), ProofClass::Unprovable);
    }

    /// 两道新闸的**默认值必须逐字等于今天的行为**:默认 Spec 不声明任何列表闸
    /// (`has_list_gate` 只随下限位翻向),在册 15 家的候选集因此零变化。
    #[test]
    fn list_gate_declarations_default_off() {
        let s = Spec::default();
        assert!(!s.has_list_gate());
        assert_eq!(s.tag_glob, None);
        assert!(!s.require_official_digest);
        assert!(s.min_version.is_none());
        // 逐位填上才亮:三道闸任意一枚非默认即"有闸"
        let mut g = Spec {
            tag_glob: Some("*.*.*".into()),
            ..Default::default()
        };
        assert!(g.has_list_gate());
        g = Spec {
            require_official_digest: true,
            ..Default::default()
        };
        assert!(g.has_list_gate());
        g = Spec {
            min_version: Some("1.1.0".into()),
            ..Default::default()
        };
        assert!(g.has_list_gate());
    }

    /// 同仓双通道的分流判据必须只用现成 `glob_match` 就能表达(recordly 实证形态:
    /// 同 repo、同恒定资产名 `recordly-windows-x64.exe`,只在 tag 后缀上区分)。
    #[test]
    fn channel_tag_glob_splits_same_repo_streams() {
        assert!(glob_match("*-beta*", "v1.3.5-beta.2"));
        assert!(!glob_match("*-beta*", "v1.3.5"));
        // stable 侧的写法:规范 tag 不含连字符(hanxi remote.go:227-229 取或判 IsPre 的同款依据)
        assert!(!glob_match("*-*", "v1.3.5"));
        let beta = Channel {
            name: "beta".into(),
            source: Source::Github {
                owner: "webadderallorg".into(),
                name: "Recordly".into(),
            },
            radar: RadarPolicy::StableOnly,
            tag_glob: Some("*-beta*".into()),
            // 两渠道同形态(同一枚恒定资产名)⇒ 覆盖位留空,沿用 Spec::asset
            asset: None,
        };
        assert_eq!(beta.tag_glob.as_deref(), Some("*-beta*"));
        assert!(beta.asset.is_none());
    }

    /// 下限闸必须是**数值分段**比较:字典序在 0.10 / 0.9 这类多位数段上是反的
    /// (hanxi piik/service.go:1028-1030 点名;出局点 remote.go:261-263)。
    #[test]
    fn below_min_version_compares_numeric_segments() {
        let gated = |min: Option<&str>| Spec {
            id: "gate",
            min_version: min.map(str::to_string),
            ..Default::default()
        };
        let s = gated(Some("1.1.0"));
        assert!(s.below_min_version("1.0.9"), "1.0.9 < 1.1.0 必须出局");
        assert!(s.below_min_version("0.9.9"), "跨大版本段同样按数值比");
        assert!(
            !s.below_min_version("1.1.0"),
            "下限本身含在内(hanxi 的判据是 < 0)"
        );
        assert!(!s.below_min_version("1.1.1"));
        // 字典序陷阱的正体:0.10 段是 10,不是 1
        assert!(
            !s.below_min_version("1.10.0"),
            "1.10.0 > 1.1.0,字典序会误判"
        );
        assert!(!gated(Some("0.9")).below_min_version("0.10"), "0.10 ≥ 0.9");
        // 'v' 前缀与预发布由 Version::parse 一并处理(同 fetch 的序)
        assert!(!s.below_min_version("v2.0.0"));
        assert!(
            s.below_min_version("1.1.0-beta"),
            "数值相等时 pre 低于 stable(versioncmp 序),下限闸照序出局"
        );
        // 三条边界:不设闸 / 候选解析不了 / 下限写错
        assert!(!gated(None).below_min_version("0.0.1"), "None = 恒不出局");
        assert!(
            s.below_min_version("nightly"),
            "候选解析不了 → 出局(宁拒不猜,hanxi remote.go:258-260 的 tag 正则同判)"
        );
    }

    /// 雷达退订位必须与 `Source::None` **正交**:退订不夺列表,无列表不等于退订。
    #[test]
    fn radar_optout_is_orthogonal_to_source_none() {
        let github = || Source::Github {
            owner: "TNTcraftHIM".into(),
            name: "Piik".into(),
        };
        // piik 型:有版本列表(版本表照列、可手动钉版追更),但不进「可用更新」
        let opted = Spec {
            id: "piik",
            source: github(),
            radar_opt_out: true,
            ..Default::default()
        };
        assert!(
            opted.has_version_list(),
            "退订绝不等于没有版本面:列表仍在(recordly/piik 的远程表都要能列出来)"
        );
        assert!(
            !opted.radar_eligible(),
            "退订者不得点亮红点(piik/module.go:6-13 产品裁决,后人勿补接线)"
        );
        // 对照一:订阅且有列表 → 可判
        let subscribed = Spec {
            radar_opt_out: false,
            ..opted.clone()
        };
        assert!(subscribed.has_version_list() && subscribed.radar_eligible());
        // 对照二:Source::None(douzy 型)= 无列表 → 不可判,但它**不是**"退订"
        let none = Spec {
            id: "douzy",
            source: Source::None,
            radar_opt_out: false,
            ..Default::default()
        };
        assert!(!none.has_version_list());
        assert!(!none.radar_eligible());
        // 正交性的可检形式:同一份列表事实下,两条轴的开关互不蕴含
        let mut flip = none.clone();
        flip.radar_opt_out = true;
        assert_eq!(
            flip.radar_eligible(),
            none.radar_eligible(),
            "无列表时翻退订位不改变结论(它管的是另一条轴)"
        );
        assert_ne!(
            opted.radar_opt_out, none.radar_opt_out,
            "有列表退订 与 无列表 必须在数据上可分辨 —— 这正是不能用 Source::None 兼职的原因"
        );
    }

    /// 进程面新增位必须"漏填即现行为":不注入环境、不做就绪判定、
    /// 走家族基准的 WM_CLOSE + 引擎默认宽限、随宿主收口、不加窗口旗。
    #[test]
    fn process_service_fields_default_to_current_behavior() {
        let p = ProcessRule::default();
        assert!(p.env.is_empty(), "默认不注入任何环境变量");
        assert!(
            p.ready_probe.is_none(),
            "默认无就绪面:宁可不做判定,也不拿『进程活着』冒充就绪"
        );
        assert_eq!(
            p.quit_signal,
            QuitSignal::WindowClose,
            "默认档 = hanxi 家族基准(按 PID 投 WM_CLOSE)"
        );
        assert_eq!(
            p.grace_ms, None,
            "None = 引擎默认 2000ms,不是 0(0 = 立即强杀)"
        );
        assert_eq!(p.settle_timeout_ms, None);
        assert!(
            !p.detached_ok,
            "默认随宿主 JobObject 收口:漏填不得留下孤儿进程"
        );
        assert!(p.spawn_flags.is_empty());
        // 布局新增位同理:不强制根部、不追加必含件
        let l = Layout::default();
        assert!(!l.anchor_at_root);
        assert!(l.required.is_empty());
    }

    /// 就绪双因子是**合取**:单侧成立一律未就绪。
    #[test]
    fn ready_probe_requires_both_factors() {
        let probe = ReadyProbe::dual_factor("piik-app.exe");
        assert_eq!(
            (probe.poll_ms, probe.timeout_ms, probe.dial_ms),
            (150, 20_000, 400)
        );
        assert!(probe.require_port);
        assert!(
            !probe.satisfied(true, false),
            "进程在场而端口不通 = 未就绪(『进程活着』不作成功信号)"
        );
        assert!(
            !probe.satisfied(false, true),
            "端口通而进程不在场 = 未就绪(别人的口不算我们的)"
        );
        assert!(probe.satisfied(true, true));
        // 显式降级档(无端口面)才允许单因子
        let single = ReadyProbe {
            require_port: false,
            ..probe.clone()
        };
        assert!(single.satisfied(true, false));
    }

    /// 无判据的动作必须能如实说"已投递(无法确认送达)",且默认值就站在这条线上。
    #[test]
    fn tool_action_proof_class_is_honest() {
        let pin = ToolAction {
            id: "pin".into(),
            label: "贴图".into(),
            ..Default::default()
        };
        assert_eq!(
            pin.proof_class,
            ProofClass::Unprovable,
            "默认必须是『无判据』,不能默认成功"
        );
        assert_eq!(pin.phrase_for("running"), "已投递(无法确认送达)");
        // 分态话术命中时用命中值(airsnip.ts:49-56 的 titleFor 数据化形态)
        let shot = ToolAction {
            id: "shot".into(),
            label: "截图".into(),
            proof_class: ProofClass::WindowAppears,
            title_for: vec![
                ("starting".into(), "启动中,请稍候…".into()),
                ("running".into(), "冻结屏幕并框选".into()),
            ],
            ..Default::default()
        };
        assert_eq!(shot.phrase_for("starting"), "启动中,请稍候…");
        assert_eq!(shot.phrase_for("running"), "冻结屏幕并框选");
        // 未声明的状态回落判据话术,**绝不回落到空串或"成功"**
        assert_eq!(shot.phrase_for("external"), "已投递(等待目标窗出现确认)");
        assert!(ProofClass::ALL.iter().all(|p| !p.phrase().contains("成功")));
    }

    /// 旧数据里 Channel 缺 asset/tag_glob 两键也必须能解(渠道面扩不破历史账)。
    #[test]
    fn legacy_channel_json_parses_without_new_keys() {
        let json = r#"{
            "Channels": {"channels": [
                {"name": "stable", "source": {"Github": {"owner": "o", "name": "n"}},
                 "radar": "StableOnly"}
            ]}
        }"#;
        let src: Source = serde_json::from_str(json).unwrap();
        let Source::Channels { channels } = src else {
            panic!("应为多通道源");
        };
        assert_eq!(channels.len(), 1);
        assert!(channels[0].tag_glob.is_none());
        assert!(channels[0].asset.is_none());
    }
}
