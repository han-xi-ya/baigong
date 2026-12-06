//! nanazip 的 Spec —— **包渠道形态(MSIX)的首家实证**:与便携解包落位**平行的独立形态**,
//! 不是"锚点缺失"(docs/refactor/TASKS-NANAZIP.md §1)。
//!
//! 形态链(hanxi 实证,逐条出处见各字段注释):
//! `GitHub Releases(stable-only) → 精确名 NanaZip_<tag>.msixbundle → GitHub 资产 digest
//! 的 sha256 → 原包整体缓存 versions/nanazip/packages/<ver>/ → 双层 bundle 离线核验(不解包)
//! → Add-AppxPackage 当前用户部署(免提权) → 装后回查版本全等才算成功 → AUMID 激活
//! → Remove-AppxPackage 卸载(缓存独立保留)`。
//!
//! ## 需要 bg-app 配合的接线点(逐函数;bg-modules 不链接 bg-win32,执行归装配根)
//!
//! **进度口径(2026-12-06 逐条查装配根消费点得出,不凭印象。D35/D36 已批准开工,本清单
//! 不是"待批准"的自述)**:**已接 = 1/2/3/4/5/6 全六条** —— 1 的装卸链落在
//! `bootstrap::hosted_action_package` + `pkgchan::{preflight_install, install_from_bundle, uninstall}`,
//! 2 的删缓存落在 `pkgchan::remove_cache`(类型化命令 `HostedCommand::RemoveCache` 同步在场)。
//! 上一版这段写的是"已接 3/4/5/6,未接 1/2",那是 2026-12-06 早间的读数,当天批 A 落地后作废
//! (改口要带日期与证据 —— 踩坑档案 #41)。
//! 每接完一条就把对应标记改口;反向也一样:没接上不许先写已接。
//!
//! 1. **【已接·2026-12-06 批 A】** `bg_app::bootstrap::hosted_call` —— `HostedCommand::Install` 按
//!    `spec.install_channel.proof() == InstalledProof::PackageRegistration` 分叉到包渠道链:
//!    `PackageCache::lease(Install) → fetch 下载 → commit(expect=size+sha256)→ plan_install
//!    → PackageCache::deploy`,其中 `packagecache::Deployer` 适配器映射
//!    `bg_win32::apppackage::install_with`(装后回查在引擎里已硬闸);
//!    `HostedCommand::Uninstall` 分叉到 `lease(Uninstall) → PackageCache::unregister`,
//!    `Unregister` 适配器映射 `apppackage::uninstall`(**绝不在这里删缓存**)。
//! 2. **【已接·2026-12-06 批 A】** `bg_app::bootstrap::hosted_action` —— `open_dir` 对包渠道要揭示
//!    **按本模块 id 派生**的缓存根 `versions/<spec.id>/packages`(`pkgchan::cache_root_of`;
//!    落位目录根本不存在);`set_active` 不适用
//!    (无 active 指针,真相在系统注册);`create_shortcut` 必须缺席(`shortcut_name` 空串);
//!    新动词 `packages.remove_cache`(`Spec::actions` 已声明)→ 引擎
//!    `PackageCache::remove_cached`(**2026-12-06 起不再经 `nanazip::cache`/`remove_cached` 转发**,
//!    理由见 `mod.rs` 那段注:通用面挂在某一家方言上会让第二家包渠道模块把缓存与写槽落错根)。
//! 3. **【已接 2026-12-04】** `bg_app::bootstrap::hosted_call` 的 `Start`/`Stop`/`Activate` 分支 —— `hosts_process=false`
//!    时 Start/Stop 一律拒(现分支 `with_guard` 会拿空 exe 去 spawn);`Activate` 改调
//!    `bg_win32::apppackage::activate`(`bg_modules::nanazip::activation` 给同一命令形状,
//!    并给出注入面校验),先 query 确认在册再激活。
//! 4. **【已接 2026-12-06,落点与本条略有差异】** `bg_app::radar::check_one` —— 已装版本必须取包注册查询而不是 `Tree::list()`
//!    (包渠道在树里恒为空 ⇒ 雷达永哑),候选过滤接 `nanazip::gate_releases`、
//!    点亮判定接 `nanazip::radar_hit`(通用 `pick_update` 只挡 prerelease 标志,挡不住
//!    非四段 tag 与缺摘要)。
//!    **实测落点**:`radar::check_one` 拿 `pkgchan::registered_version` 当已装(查询失败按
//!    "不知道"回 Err,不灭灯),候选 = 引擎 `fetch::gate_releases` + 方言 `stable_candidate`
//!    逐条筛,点亮仍走通用 `pick_update`;方言的 `radar_hit` 与 `gate_releases` 目前**零装配根
//!    消费点**——真接的时候要么用它们、要么删掉,不许留成第二份口径(档案 #2 同族)。
//! 5. **【已接 2026-12-06】** `crates/bg-app/tests/dispatch_offline.rs` —— 骨架模块数断言 4 → 5
//!    (本模块进 `lib.rs` 注册表后;那个数的**单源就是 `bg-modules/src/lib.rs` 的注册行**,
//!    测试里只钉总数、不抄第二份名单 —— 注册表增减时这个数必须跟着动,漏改当场红)。
//! 6. **【文案单源已接 2026-12-04】** UI(ui-lib / bg-app host_view)—— 三态与两动作的文案单源在
//!    `nanazip::{TriState::phrase, PackageStatus::phrase, uninstall_copy, KILL_CHANNEL}`,
//!    "已缓存未注册"必须显式说"没装进系统",卸载与删缓存是两个钮两种文案(§7 判据 5)。
//!
//! **许可与再分发约束(TASKS-NANAZIP §2 末行,hanxi `docs/THIRD_PARTY_NOTICES.md:32-40`)**:
//! NanaZip 非单一 MIT —— MIT + 7-Zip/LGPL + unRAR + CC BY-ND 图标。工程后果是**只能原样缓存
//! 上游 bundle,不得再分发、不得修改、不得重打包**。`Spec` 现无许可/再分发声明位可承载这条
//! (26 个能力位里没有),故它是**注释级约束**:缓存层 [`bg_artifact::packagecache`] 只做
//! 「copy + rename」从不改包字节,本文件也不得引入任何"解出内容再落位"的字段。
//!
//! **已装真相 = 包注册查询,不是目录存在**:hanxi 的包缓存在卸载后仍保留
//! (`nanazip/service.go:166,348`),"缓存目录在 = 已装"必然说谎 —— 该反例已在册
//! (`docs/refactor/MODULES.md:60,134`「缓存态冒充安装态」)。判据链的可执行形态在
//! 本目录 `mod.rs`(`InstalledProof::PackageRegistration` 是本声明的执行侧契约)。

use bg_artifact::spec::{
    ActionScope, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout, Msix,
    PackageIdentity, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, Residue, Source,
    SpawnFlags, Spec, ToolAction, UpdateRule,
};

use crate::registry::CatalogEntry;

// ---- 包身份常量(TASKS-NANAZIP §2 表;换签名即换身份)----

/// `Identity@Name`(hanxi `nanazip/models.go:6`)。
pub const PACKAGE_NAME: &str = "40174MouriNaruto.NanaZip";
/// `PackageFamilyName`(hanxi `models.go:7`)= Name + 发布者哈希后缀,**不可由 Name 推导**。
pub const PACKAGE_FAMILY: &str = "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc";
/// `Identity@Publisher` = 证书 Subject CN(hanxi `models.go:8` + `version/bundle.go:15-17`)。
/// 钉死的是**签名指纹**而非显示名:上游换签名密钥 = 换身份,核验链必须当场拒,
/// 而不是"名字对得上就放行"。
/// **现值复核(2026-12-06)**:本机在册的 `40174MouriNaruto.NanaZip 7.0.1882.0`
/// (= 当日上游最新 stable tag,`Get-AppxPackage` 只读回查)Publisher 逐字为此值;
/// 上游 GitHub 侧 2021-2023 的历史资产名 `40174MouriNaruto.NanaZip_<ver>_gnj4mf6z9tkrc.msixbundle`
/// 带同一发布者哈希后缀,两侧互证。**注意档别**:这是 Store 签名包的清单身份,
/// GitHub bundle 内的清单 Publisher 因不许落包**未逐字取证**(同一条哈希后缀即旁证)。
pub const PUBLISHER: &str = "CN=E310A153-74A9-4D81-800B-857A8D58408A";
/// 主程序 AppID(`models.go:9`)= AUMID 尾段;双层核验的内层闸也钉它
/// (`bundle.go:174-177`:Applications 必含 `NanaZip.Modern`)。
/// **现值复核(2026-12-06)**:当前包 `Get-AppxPackageManifest` 的 Applications 清单为
/// `NanaZip.Modern` / `NanaZip.Console` / `NanaZip.Windows` 三项,主项仍是 `.Modern`;
/// 故主 AUMID = `40174MouriNaruto.NanaZip_gnj4mf6z9tkrc!NanaZip.Modern`(与 [`identity`] 派生一致)。
pub const MAIN_APP_ID: &str = "NanaZip.Modern";

/// 资产名前缀(hanxi `version/remote.go:172` `wanted := "NanaZip_" + item.TagName +
/// ".msixbundle"` 的字面头)。**唯一来源**:glob 预筛模式与下面的 [`identity`] 都从它派生,
/// 精确名的执行判据仍是引擎 `bg_artifact::msix::expected_asset_name`(不在此复刻拼接)。
///
/// **上游复核(2026-12-06,`GET https://api.github.com/repos/M2Team/NanaZip/releases?per_page=100`
/// —— 该仓库 release 总数 57 条,即全部发布史)**:20 个「四段数字 tag 且非 prerelease」的
/// release 都有逐字为 `NanaZip_<tag>.msixbundle` 的资产(3.0.1000.0 → 7.0.1882.0 无一例外),
/// **没有**单架构 `.msix` 件(全历史 0 条);形制变体只有 `NanaZipPreview_*`(19 条 msixbundle,
/// preview 通道,自 7.0.1832.0 起与 stable 资产**并列挂在同一 stable release 上**)、
/// `40174MouriNaruto.NanaZip_<ver>_gnj4mf6z9tkrc.msixbundle`(2021-10~2023-09 的历史形制,
/// 含其 preview 变体共 19 条资产,所在 tag 一律非四段,形状闸已挡)、
/// `NanaZipPackage_<ver>_x86_x64_arm64.msixbundle*`(Win10 预安装包)与 `MouriNaruto.cer`。
/// ⇒ 本前缀不需扩成两形制;判据表 `tests/nanazip_upstream.rs`。
pub const ASSET_PREFIX: &str = "NanaZip_";
/// 包渠道资产后缀(引擎 `bg_win32::apppackage::validate_package_path` 同档:
/// 只认 `.msixbundle`/`.appxbundle`,本模块按 hanxi 实证只用前者)。
pub const ASSET_SUFFIX: &str = ".msixbundle";
/// tag 段数硬闸(`remote.go:33` `^\d+\.\d+\.\d+\.\d+$`):四段纯数字。
/// 形状判定本身由引擎 [`bg_artifact::packagecache::check_version_shape`] 执行,
/// 本常数只供注释/测试叙述,不作为第二份判据。
pub const TAG_SEGMENTS: usize = 4;

/// 包身份四元组的单源装配点(`InstallChannel::Msix::identity` 与本 crate 方言、
/// 测试共用;值逐字取 §2 表)。
pub fn identity() -> PackageIdentity {
    PackageIdentity {
        package_name: PACKAGE_NAME.to_string(),
        package_family: PACKAGE_FAMILY.to_string(),
        publisher: PUBLISHER.to_string(),
        main_app_id: MAIN_APP_ID.to_string(),
    }
}

/// 资产名形状预筛 `NanaZip_*.msixbundle`。
///
/// **glob 只是形状预筛,不是选择判据**:hanxi 的口径是**精确名全等**
/// (`remote.go:172-179`,同 release 并列的 `.xml`/`_Binaries.zip`/`_DebugSymbols.zip`
/// 与整套 `NanaZipPreview_*` 全部不取)。精确名闸由引擎两处在链路上钉死:
/// 列表层 [`crate::nanazip::stable_candidate`] 调 `msix::expected_asset_name(version)` 全等比对,
/// 写入层 `PackageCache::commit` 再比一次(manager.go:172-178 的缓存侧对应物)。
/// 本 pattern 与 [`ASSET_PREFIX`]/[`ASSET_SUFFIX`] 同源派生,不写第二份字面。
fn asset_pattern() -> String {
    format!("{ASSET_PREFIX}*{ASSET_SUFFIX}")
}

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "nanazip",
    // 中文名取台账条目「nanazip / 系统压缩工具」(docs/refactor/MODULES.md:60)
    name_cn: "NanaZip 压缩",
    // §2 仓库:GitHub `M2Team/NanaZip`(hanxi `version/remote.go:26-27,44`)。
    // API 侧镜像链在引擎 `bg_artifact::fetch::API_BASES`
    // (api.github.com → ghfast.top → gh-proxy.com → ghproxy.net,与 hanxi remote.go:35-40,129 同序);
    // **下载镜像是另一套名单**(hanxi `version/downloader.go:15-18` 含 mirror.ghproxy),
    // 两者不可混用(引擎 fetch.rs 的 ASSET_MIRRORS 注释已钉死这条踩坑)。
    source: Source::Github {
        owner: "M2Team".into(),
        name: "NanaZip".into(),
    },
    // 资产形态 = MSIX(§2);挑选规则的完整口径见 [`asset_pattern`] 注释
    asset: AssetRule::Msix {
        pattern: asset_pattern(),
    },
    // ================= 落位面:全部如实留空 =================
    // **包渠道形态,无便携落位**(TASKS-NANAZIP §1):msixbundle 原样整体缓存,
    // 从不解包到 versions/ 当便携跑(hanxi 全程"就地只读核验",bundle.go:50-133;
    // 百工 `tree.rs:141` 的非 zip 拒绝分支正是为它准备的)。
    // 已装真相是包注册查询(见 install_channel.proof),布局锚点被 bundle 身份核验**取代**
    // (外层 AppxBundleManifest.xml + 内层 AppxManifest.xml + AppID,§3),
    // **双层形状的上游侧证据只到"扩展名 = bundle"这一层**(2026-12-06 复核:资产一律
    // `.msixbundle`,无单架构 `.msix` 件;2021-2023 的 `NanaZipPackage_<ver>_x86_x64_arm64.msixbundle`
    // 名里自报三架构)。**内层清单的架构集合未取证**——取证纪律不许落包,所以这里不声明
    // "必含哪几个架构",架构闸只做可用性判定(`msix::matches_local_arch`:含 x64/amd64/
    // x86_64/neutral 即放行;x64 与 arm64 并列时**不选档**,整包交给部署栈挑内层包)。
    // 所以这里的空不是"没填",而是"该形态下不存在这些事实"。
    layout: Layout {
        tree_prefix: String::new(),
        anchor: String::new(),
        fallback: None,
        required: Vec::new(),
        anchor_at_root: false,
    },
    // **零进程托管**(§5;hanxi 侧 nanazip 只有 version/ 子包、无 instance/,
    // `docs/WAVE5_MIGRATION_INVENTORY.md:40`、`docs/ARCHITECTURE.md:147`「MSIX/Appx 型不绑 JobObject」)。
    // 启动 = AUMID 激活(explorer.exe shell:AppsFolder\… 等价点开始菜单磁贴),
    // 既不知道也不需要 exe 相对路径。取证 §3 原话:主程序 exe 相对路径「未找到——hanxi 不关心」。
    process: ProcessRule {
        exe: String::new(),
        args: vec![],
        // 无环境变量注入面(没有可注入的进程)
        env: vec![],
        // **无主窗裁决**:hanxi 明确不接唤窗/托盘候选(TROUBLESHOOTING.md:1413、SKILL.md:121)
        window_class: None,
        window_title_like: None,
        // 无单实例 mutex:全模块 grep 零命中(取证 §4)
        mutex: None,
        messenger: None,
        // 无 data_relocate:NanaZip 设置存 MSIX 包 LocalSettings,随包注销消失
        // (取证 §5:hanxi 一行未做,百工也不发明)
        data_relocate: None,
        // 无 spawn 即无窗口旗可谈
        spawn_flags: SpawnFlags::empty(),
        grace_ms: None,
        // **不选 `QuitSignal::Immediate`**:那一档宣称"不投信令、直接整树终止",
        // 而 §5 红线是百工**永远不终结**激活拉起的进程(它们在 JobObject 与句柄体系外,
        // TROUBLESHOOTING.md:1403-1404;照搬"托管身份=进程句柄"会误杀外部实例)。
        // hosts_process=false 使本位无任何消费点,取家族默认即"没有这条通道"的如实表达。
        quit_signal: QuitSignal::WindowClose,
        ready_probe: None,
        settle_timeout_ms: None,
        // `detached_ok` 说的是「百工 spawn 的进程可否活过宿主」;nanazip 从不 spawn 受管进程,
        // 本位无行为面。激活体外进程"天生独立存活"不是本位能表达的,那是
        // `hosts_process=false` + `Quirks::NO_KILL_ON_EXIT` 的合取(见 mod.rs `KILL_CHANNEL`)。
        detached_ok: false,
    },
    update: UpdateRule {
        // stable-only。注意本位只把「上游 prerelease 标志」这一重交给引擎
        // (`bg_app::radar::pick_update` 读 `RadarPolicy` 的 `r.pre_release` 分支);
        // nanazip 的入列资格是**三重闸** `Draft ∥ Prerelease ∥ 非四段 tag` 缺一不可
        // (§2,hanxi `remote.go:169` —— 同一 release 并列挂着 `NanaZip_*` 与
        // `NanaZipPreview_*` 两套资产,只挡其中一重会漏,取证 §9.9),再加**精确名闸**与
        // **摘要硬闸**,全部收在方言 `crate::nanazip::stable_candidate`:
        // - 第 1 闸 Draft 在引擎 `bg_artifact::fetch::parse_releases_body` 就剔
        //   (`Release` 结构没有 draft 字段即证据,方言拿不到也不需要);
        // - 第 2/3 闸在方言(prerelease 标志 + `packagecache::check_version_shape` 四段形状);
        // - **摘要硬闸**:候选资产的 GitHub `digest` 剥 `sha256:` 后必须过 `^[0-9a-f]{64}$`,
        //   缺失/非法 ⇒ **整版不入列**(hanxi remote.go:49-58,183-187 的「无摘要不入列」口径)。
        //   **上游复核(2026-12-06)**:现役 stable 线的 GitHub `digest` 全在场,且与该 release
        //   **正文**里成对出现的 `MSIX Package: NanaZip_<tag>.msixbundle` / `SHA-256: <hex>` 逐字
        //   同值(两个互不为来源的通道给同一个数)⇒ 这条走的是**官方摘要**档,不是"网页随手一个数"。
        //   该字段逐 release 齐有齐无(57 条里 23 有 / 34 无,自 2025-09 起铺开;stable 线上
        //   3.0.1000.0 / 3.1.1080.0 / 5.0.1250.0~5.0.1263.0 共 5 条四段版本没有)⇒ 按本闸口径
        //   整版不入列,**绝不拿别处读到的数补位放行**。
        //   它与 `releaseinfo::DigestGrade` 的「无摘要」降级展示档**不矛盾,而是分层**:
        //   硬闸管**入列资格**(能不能装),分级器管**逐资产展示**(旁系件 `.xml`/
        //   `_Binaries.zip`/`NanaZipPreview_*` 本就无强摘要,标「无摘要」是事实陈述而非放行)。
        //   于是可达态恰好互补:**能装的那一行必然 Official**,「无摘要」徽章只可能挂在
        //   不可装的明细行上;若上游整体停发 digest,后果是版本表变空(宁缺毋假),
        //   绝不是"降级成无校验可装"——信任根只有这一条(§3:不自实现 MSIX 签名校验,
        //   TROUBLESHOOTING.md:473)。
        radar: RadarPolicy::StableOnly,
        // tag 即版本号,无噪声后缀(§2:tag == 资产版本由构造保证,remote.go:166-179)
        strip_suffixes: vec![],
    },
    // **只置 NO_KILL_ON_EXIT**(取证映射表「quirks.no_kill_on_exit = 是」):
    // 不绑 JobObject、不托管进程,宿主收口时对它没有任何可收口的东西。
    // 逐条不置位的理由:
    // - `ELEVATE`:运行期不要求管理员(§4.11 全程当前用户,无 RunAs/-AllUsers);
    // - `EXTERNAL_INSTANCES`:该位的语义是"外部实例要**分档**呈现"(frpc 填 true 正因为
    //   它分档只唤不杀)。nanazip 的外部实例**不可见、不分档**——百工只看包注册快照
    //   (models.go:12-30、service.go:351-370),置 true 等于声明一条 hanxi 没有的判据;
    // - `SINGLE_INSTANCE_GLOBAL`:无 mutex、无 instance 面,无从谈单实例;
    // - `DATA_RELOCATE`:见 process.data_relocate;
    // - `HIDDEN_DEFAULT`:P1 在册模块(MODULES.md:60),不该藏。
    // 取证报告建议的新位 `MSIX_MANAGED` **不落**:它想要的语义(缓存/注册/运行三态分离 +
    // 卸载≠删缓存)已由 `InstallChannel::Msix` 的 proof+residue 两字段完整表达,
    // 再造一个位就是双重来源。
    quirks: Quirks::NO_KILL_ON_EXIT,
    // hanxi nanazip 的动词面(MODULES.md:60):「stable 包、可信缓存、部署/更新/降级确认、
    // 卸载、取消、包状态」。其中 安装/卸载/激活 是通用 HostedCommand
    // (`bg_rpc::HostedCommand::{Install,Uninstall,Activate}`,bg-app 侧按 proof 分叉到
    // packagecache + apppackage 通道,见方言头注的接线点清单),
    // **只有「删除安装包缓存」是包渠道独有的第四个动词**——hanxi `service.go:207`
    // 的 `RemoveCachedPackage` 在通用命令枚举里没有对应物,故在此声明。
    // 执行体是引擎 `PackageCache::remove_cached`(缓存根按本模块 id 派生;
    // 2026-12-06 起不再经方言层 `nanazip::remove_cached` 转发 —— 那层是零语义纯转发),
    // 同步返回 bool ⇒ 判据取 SyncReceipt
    // (回执可回读就不许写"无法确认送达",见 `ProofClass::SyncReceipt` 文档)。
    // **注**:本目录直到 2026-12-04「只读半步」才进编译(`lib.rs` 注册),此前少写字段
    // 没人发现 —— 那条"未注册目录超预算"的黄线背后就是这个:没进编译的代码不是代码。
    actions: vec![ToolAction {
        id: "packages.remove_cache".into(),
        label: "删除安装包缓存".into(),
        proof_class: ProofClass::SyncReceipt,
        // **Wired(2026-12-06 批 A 落地,改口带实测)**:装配根那半条链已进 HEAD ——
        // `bootstrap::hosted_action_package` 的 `"packages.remove_cache"` 臂 →
        // `pkgchan::remove_cache`(缓存根推导 + 版本形制闸 + 零注册改动回执),
        // 类型化命令面 `HostedCommand::RemoveCache{version}` 与泵侧两处同批落地
        // (`pump.rs:1137-1141`、`:1441-1443`)。离线闸:`bg-app/tests/msix_orchestration.rs`
        // (`remove_cache_never_touches_registration` 等四条)。
        // 此前那句"`remove_cached` 在 bg-app 零调用点"是 2026-12-06 早间的实况,现已作废;
        // 留这条注释的改口记录,不按旧读数派工(踩坑档案 #41)。
        served: bg_artifact::spec::ActionSupport::Wired,
        // title_for 留空:实例状态词表(stopped/starting/running/external…)对零托管进程
        // 形态无一行适用,回落 ProofClass 话术即可,不编造分态文案
        title_for: vec![],
        // **作用面 = Version**:删的是"某一个版本"的安装包缓存,不指名版本就等于
        // 让装配根猜要删哪一份(回落当前值 = 假成功,档案 #32 同族)。
        scope: ActionScope::Version,
    }],
    // **false**:无主窗裁决(§5;TROUBLESHOOTING.md:1413「MSIX 安装管理型无主窗」)。
    // 且 `InstallChannel::hosts_process=false` 是本位的前置条件(spec 字段注释明令)。
    has_main_window: false,
    // false:没有任何被托管进程,就没有 stdout 面(对照全仓只有 frpc/piik 接了 StdoutPipe)
    has_stdout_log: false,
    // **空串 = 无从给出那扇门**:NanaZip 自身设置存 MSIX 包 LocalSettings(取证 §5),
    // hanxi 侧零实现(全模块无注册表读写、无目录揭示入口)。不拿
    // `%LOCALAPPDATA%\Packages\40174MouriNaruto.NanaZip_*` 这种**未经实证**的推导路径凑数,
    // 也不替用户撞 explorer(同 frpc spec 的「不得拿空串去 explorer 撞运气」纪律)。
    // 装配根要给用户看的目录是**缓存根** `PackageCache::root()`(引擎已提供),
    // 它属"包渠道的落点"而非"工具自己的配置目录",不由本字段承载。
    config_dir: String::new(),
    // §2 仓库主页(hanxi `remote.go:44` 的 RepositoryURL 常量拼接;百工从 owner/name 组装)
    repo_url: "https://github.com/M2Team/NanaZip".into(),
    // **空串 = 不建快捷方式**:副作用红线 + 语义不通——MSIX 的用户入口是包注册自带的
    // 开始菜单磁贴(激活即 AUMID,等价点磁贴),再往桌面写 .lnk 指向 WindowsApps
    // (ACL 受限)是造第二条入口。hanxi 侧 nanazip 也没有 CreateDesktopShortcut(取证 §4/§5)
    shortcut_name: String::new(),
    // ================= 落位/卸载通道:MSIX =================
    install_channel: InstallChannel::Msix(Msix {
        identity: identity(),
        // **已装真相 = 包注册查询**(§1/§4.3;hanxi `platform/apppackage/api.go:43`
        // `Query(identity)`,未装返回 (nil,nil))。绝不取 `DirAnchor`:缓存目录卸载后仍在,
        // 拿它当"已装"必说谎(§5 在册反例)。
        proof: InstalledProof::PackageRegistration,
        // **装后回查版本全等才算成功**(§4.3;hanxi `service.go:304-315` 唯一可靠信号,
        // `service.go:244-246`「部署后回查版本号一致才算成功」)。引擎执行面
        // `PackageCache::deploy` 已把这条钉成硬闸(回查版本不符 / PackageFullName 缺失
        // 一律 Err)。本位 true 同时意味着**降级不是"装上了另一版"的借口**:
        // 降级要 `allow_downgrade` 显式意志 + 双闸(受理时 + 部署前竞态复查询,§4.6)。
        version_equal_gate: true,
        // **免提权**(§4.11;`Add-AppxPackage` 走当前用户,无 -AllUsers、无 RunAs)。
        // 真被系统拒了走 `APP_PACKAGE_ACCESS_DENIED` 如实报错,**不许回头去提权**(§2 字段注释)。
        requires_elevation: false,
        // **零进程托管**(§5)
        hosts_process: false,
        // **卸载 ≠ 删缓存**:两个动作两套文案(§1;hanxi `service.go:166`
        // 「异步卸载当前用户的 NanaZip 注册(不动本地安装包缓存)」、
        // `:207` RemoveCachedPackage 是另一个入口、`:348` 成功话术)。
        // 残留语义 = 注册回收、原包缓存保留。
        residue: Residue::PackageUnregisterKeepCache,
    }),
    // **Never**:不是"忘了配",而是**没有可巡检的对象**——零托管进程,
    // 空闲退出这条轴对本形态整体不适用(与 frpc 的"隧道常驻故不退"是两种理由)。
    idle_policy: IdlePolicy::Never,
    // Never 档下本位无意义(spec 字段注释:「填什么都不会改变行为」);置 false 即不声明
    idle_requires_window_closed: false,
    // **None = 不设功能下限闸**:hanxi nanazip 全模块无 `minHostedVersion`(取证 §1/§6 未记任何
    // 版本下限;对照 piik `version/remote.go:44-47` 才有那条)。
    // 别把 §2 的**四段 tag 形状闸**误当下限:形状闸管"这串像不像版本号"(并挡路径注入),
    // 下限闸管"这版能不能用",两回事。
    min_version: None,
    // **false = 百工接雷达**。**这是百工新增,非移植**:hanxi nanazip 没接 `UpdateChecker`
    // (全目录 grep 零命中,自记为欠账:`PLAN_REMAINING_WORK.md:60,178,184`)。
    // 接的语义边界见 mod.rs 头注与 `radar_hit`(三重闸 + digest 硬闸在方言收口,
    // 已装真相必须由装配根的包注册查询给出——**这条已接**:实测 2026-12-06 `bg_app::radar::check_one`
    // 对包渠道走 `pkgchan::registered_version` 而不是 `Tree::list()`(树里恒为空 ⇒ 雷达永哑),
    // 查询失败按"不知道"回 Err,不拿灭灯冒充追平)。
    radar_opt_out: false,
    // **false 且理由要说准**:包渠道不存在"百工托管副本 vs 用户自装副本"两份数据——
    // 同一 PackageFamilyName 每用户只有一份注册,百工管的就是那一份(所以确认框必须讲清
    // "这也可能你自己装的那个",见 uninstall_advisory)。百工侧对它**零数据改写**
    // (不写注册表、不改配置、不动 LocalSettings),故不存在"改写连带作用于外面那份"
    // 的 airsnip 式边界。
    data_dir_shared_with_upstream: false,
    // 卸载确认框的常驻附注。三句话全部有出处,不掺编造:
    // 1. 只回收当前用户注册、缓存保留(hanxi `service.go:166,348` 原话口径);
    // 2. 同一注册可能就是用户自己从开始菜单用的那份(§5 外部实例不可见 ⇒ 更要说清);
    // 3. NanaZip 自身设置存包 LocalSettings,随注销消失(取证 §5)。
    uninstall_advisory:
        "卸载只回收当前用户的 NanaZip 包注册,安装包缓存仍保留(重装不必重下);删缓存是另一个动作。同一包族每用户只有一份注册,若这版是你自己装的,卸载同样会停用你日常用的那个。NanaZip 自身设置存在包内 LocalSettings,随注册回收一并消失。"
            .into(),
    // **空串,这是如实**:没有托管进程就没有"退出"这个动作,也就没有退出的外部可见后果可预告
    // (对照 hanxi 只有 piik/dbx/gonavi 三家实现 QuitAdvisory,nanazip 无 instance 面)。
    // 激活体外进程的"不要杀它"红线由 mod.rs 的 `KILL_CHANNEL`/`ACTIVATION` 承载,不占本位。
    quit_advisory: String::new(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "nanazip",
    name_cn: "NanaZip 压缩",
    kind: crate::registry::KindTag::Hosted,
    // 与现有四家同位(台账 P1,MODULES.md:60;wave 语义在 docs 中无独立表,照四家先例取 1)
    wave: 1,
    aliases: &["nanazip", "nana", "压缩", "解压", "归档", "msix"],
    hidden: false,
    // **2026-12-07 勘正:这里原先写 "system" 是错的**,而且注释自称"MODULES.md 未给分类列,
    // 此系百工侧归类" —— 但一手证据有两处都明写 desktop:
    //   · hanxi `internal/app/catalog.go:322` `Category: "desktop"`
    //   · hanxi `frontend/src/constants/navigation.ts:211` `nanazip: 'desktop'`
    // 拿"同族分类判据"盖过两处同词的一手读数,就是档案 #28 那一族(把推断当事实)。
    // 这条是 `host_view::fake_catalog_mirrors_the_real_registry_word_for_word` 那条新闸抓出来的。
    category: "desktop",
    description: "安装、升级和卸载 NanaZip 官方 stable MSIX 完整版", // hanxi catalog.go:321 全句直录
};
