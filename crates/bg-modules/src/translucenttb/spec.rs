//! translucenttb 的 Spec —— **包渠道形态(MSIX)的第二家实证**:D36/D52。
//! 本家一半的价值不在"又多一家",而在**检验通用面是不是真的通用**——
//! 结论:**验了四条,四处不通用**(逐条带 `文件:行` 与屏上后果)——这四条 + 一条没分派的
//! 方言闸在**同一天稍后的批 B 里打通**,改法、仍成立的防线与钉住它的判据逐条记在第二节表格;
//! 取值一律 2026-12-06 现场取证,不引任何人的中途快照(踩坑档案 #41)。
//!
//! ## 一、形态取舍(D36 欠机主的那道选择题,本轮实测取证)
//!
//! 上游 GitHub Releases **两种形态同时在场**,一手实测(`api.github.com` 全量 21 条,
//! 见 `facts.rs` 的 [`facts::MEASURED_RELEASES`]):
//!
//! | 形制 | 便携 `TranslucentTB-portable-x64.zip` | 打包 `bundle.msixbundle` |
//! |---|---|---|
//! | 上游在场条数 | **9 条**(2022.1~2026.4 中除 2024.3;2021.5/2021.4 及更早无便携件) | **11 条**(2021.4~2026.4 中除 2024.4;**2024.3 有包无便携**) |
//! | 带官方 `digest` 的条数 | **3 条**(2026.1/2026.2/2026.4;2025.1 及更早无) | 同 3 条 |
//! | **今天可校验安装的条数** | 3 | **3**(与便携等集) |
//! | 落位 | 解包到 `versions/translucenttb_<tag>/`(hanxi `version/manager.go:26-29`) | 原包整体缓存 `versions/translucenttb/packages/<tag>/`(hanxi `version/msix.go:11-13,144-148`) |
//! | 已装真相 | 目录锚点自检(`manager.go:338-357`) | **包注册查询**(`Get-AppxPackage`,hanxi `service.go` GetMsixState) |
//! | 进程 | JobObject 托管启停 + 三段退出(hanxi `instance/instance.go`、`adoption.go`) | **零托管**,AUMID 激活(`service.go` LaunchMsix) |
//! | 系统前提 | **Win11 + 系统已装 WinUI 2.8/VCLibs**(hanxi `module.go:10-11`,上游 README + `dynamicdependency.cpp` 双重实证) | 部署栈自理依赖(上游 appinstaller 自带解析) |
//! | 额外判据面 | 单实例互斥体信使重设(`instance/messenger.go:9-29`) | 框架包依赖检测 + **孤儿数据四形态**(hanxi `msix_orphan.go` 全文,2026-09-27 机主事故改判件) |
//! | 与机主现有实例的关系 | 便携双击自启 = 真外部实例(hanxi 保留 external + 强制结束通道) | **同一包族**:机主那份是商店版,同名同族同发布者 ⇒ 装卸直接动到他日用的包 |
//!
//! **取舍结论(本文件按此实施)**:选 **MSIX**。三条理由:
//! ①与在册的第一家包渠道同形态,三态链/缓存根/装卸编排/渠道安全闸**已经有落地装配根**
//! (`bg-app::pkgchan` + `bootstrap::hosted_action_package`,闸在 `bg-app/tests/msix_orchestration.rs`),
//! 便携档要新起的解包落位、JobObject 生命周期、信使重设面今天**一条接线都没有**;
//! ②打包线把"已装真相"钉在包注册上,天然避开台账点名的反例「缓存态冒充安装态」
//! (`docs/refactor/MODULES.md:60,134`);
//! ③便携版的框架包依赖是**系统级前置**(hanxi 只陈述、从不代装),真机验收要额外装 VCLibs/WinUI,
//! 在本机(商店版在册)上做实验风险更高。
//! **代价如实写下**:选 MSIX 就放弃了本模块唯一有"进程托管/信使重设/外部实例分档"的形态,
//! 启停面在本家只剩"激活"一个动作;便携档在 `facts.rs` 里逐件登记(主 exe、伴生件、互斥体、
//! 托盘窗类名、tag 形状、资产后缀),**只登记不实施**(MODULES.md 批 A 行「先选一种形态,
//! 第二形态另批」的原文处置)。不许两边各写一半:本文件的 `layout`/`process` 全空即此裁决。
//!
//! ## 二、通用面五条前置批(缺口 → **2026-12-06 本批打通记录**)
//!
//! 原状:包渠道的"通用面"有四处按**第一家的形制**硬编 + 一条方言闸没分派,本家一条都过不去
//! (`docs/refactor/MODULES.md` §6.7 第 1 行同一件事)。本批逐条打通,每行给出
//! **原硬编位置 / 本家形制 / 当时为什么装不上 / 改法 / 仍成立的防线与钉住它的判据**;
//! 行号是 2026-12-06 开工实测值(改后代码在 `git log` 里逐条可对账)。
//!
//! | # | 原硬编(文件:行) | 本家形制 | 当时屏上后果 | 本批改法 | 仍成立的防线 → 判据 |
//! |---|---|---|---|---|---|
//! | 1 精确资产名 | `bg-artifact/src/msix.rs:626-631` `expected_asset_name(v)="NanaZip_{v}.msixbundle"`,消费点 `packagecache.rs:1128`(commit 名闸) | 恒定名 `bundle.msixbundle`,名不含版本(hanxi `version/msix.go:36-40`) | 缓存提交必拒「资产名不符精确名闸」 | 精确名改由 `msix::expected_asset_name_from(pattern, v)` 从 spec pattern 派生(`*` = 版本位;无 `*` = 恒定名;两 `*` → None 即拒);`PackageCache::with_shape` 带形制建根 | **逐字精确名闸原样存在**,别家文件名/`.xml`/`_Binaries.zip` 一律断 → `bg-artifact` `second_family_shape_commits_while_old_gates_stay_closed` ③④、`bg-app/tests/msix_orchestration.rs::asset_name_follows_each_families_shape` |
//! | 2 版本段数 | `packagecache.rs:461-477` `check_version_shape` 写死四段;消费点 `:1067/:1077/:1126/:1226/:1445` + `pkgchan.rs:762-773/:1271-1284` | 上游 tag `YYYY.N` 两段(hanxi `version/remote.go:49-50`),账上存 tag 原值 | 装前"版本不合形"、删缓存同拒、`list_cached` 静默跳过(缓存轴永哑) | 新增 `check_version_shape_with(v, segments)`,段数取 `AssetRule::MsixConstAsset { tag_segments = facts::TAG_SEGMENTS }`;装配根 `pkgchan::check_shape(spec,..)` 同款派生 | 形状闸**照旧是白名单**(每段非空全数字 + 段数**恰好**等于声明值):`..`/盘符/斜杠/五段/三段一律拒,第一家仍四段 → `version_shape_segments_follow_the_spec`(表驱动)+ msix.rs `shape_derivation_tables` |
//! | 3 回查版本口径 | `bg-win32/src/apppackage.rs:550`(脚本 `-cne`)与 `:1113`(Rust `!=`)**字符串严格全等**;装配根把 tag 直接当 `expected_version`(`bootstrap.rs` 装链)+ 版本表用 `installed_raw.iter().any(|v| v == &r.version)`(`bootstrap.rs:1560-1578`) | 包注册/清单值 = `<tag>.0.0` 四段(`facts::REGISTRY_VERSION_SUFFIX`,三渠道互证) | 每次真装都被判"回查版本不符"(`version_equal_gate` 永假);已装了版本表也不打勾 | **不改比较,改取数**:`msix::package_version(tag, segments)` 在引擎 `plan_install` 一处把期望值补齐成包形制;对账处(在册短路 / 卸前指名 / 版本表已装行)走 `msix::same_package_version`(逐段数值 + 右侧补零) | 部署回查**仍是区分大小写全等**(`bg-win32/tests/apppackage.rs:96` 钉着那行 `-cne`);归一只补零不做前缀匹配:`2026.5` vs `2026.4.0.0` 判不等 → `readback_version_normalization_is_padding_not_prefix`(表驱动)+ msix.rs 同一张表 |
//! | 4 挑包要求版本在名里 | `bg-artifact/src/spec.rs:159-163` `AssetRule::pick` 要 `pattern 命中 ∧ 版本串在名里`;消费点 `bg-app/src/host_view.rs:31-44` | 恒定裸名 ⇒ 名里没有版本位可核对 | 版本表**每一行**标「无匹配资产」(纯展示层谎报;装载链不吃它) | 新开 `AssetRule::MsixConstAsset` 变体声明这一形制,`pick` 仅在该变体下把防线换成"名与 pattern 全等"(无星号 = 全等档);`Msix`/`PortableZip` 等一律不改 | 精确名全等就是新防线:同 release 的便携 zip / `.appinstaller` / `winui-*.appx` / `*.appxsym` 一条都挑不中;第一家仍要求版本在名里 → `bg-artifact/src/spec.rs` `const_asset_name_form_picks_without_version_in_name`、`second_family_asset_row_is_installable`。**piik 同案**:机制已就位,但它的 `PortableZip` 声明与 `tests/piik_spec.rs::bare_asset_name_defeats_pick_but_not_the_glob` 归 piik 那批自己翻(本批边界禁改 piik) |
//! | 5 方言闸没分派 | `bootstrap.rs:2002、:2212-2223` 对所有包渠道一律调 `nanazip::gate_releases/stable_candidate`(四段 tag + `NanaZip_*`),本家 `gate_releases` 有实现**零消费点** | 本家五重闸 = 年份 tag ∧ 恒定精确名 ∧ 声明尺寸>0 ∧ 摘要合规 ∧ 非预发布 | 本家候选被**全挡光**,拒语还会说"缺 NanaZip_<tag>.msixbundle"(指错地方) | **裁决 = 按方言分派**(理由见下节「方言闸裁决」):`pkgchan::package_dialect` 是唯一 id→方言 名单处,`gate_candidates`/`rejection_note`/`gate_phrase` 三处同出一条分派;没登记的包渠道 id 一律拒,**不兜底走第一家的闸** | 第一家的闸一字未动(候选集逐字相同 → `dialect_dispatch_keeps_nanazip_candidates_byte_identical`);本家那份不再是零消费点死码;闸序档位仍是方言单源(`translucenttb::candidate` 未改判据) |
//!
//! ⇒ 打通后本家装卸链**能跑**(离线判据齐);仍缺的两截见本节末「接上之后还缺什么」。
//! 反过来,已经真的通用的那两处也如实记账,不夸大:缓存根按 `spec.id` 派生
//! (`PackageCache::with_shape(&root, spec.id, shape)`,`pkgchan::cache_for`)与包身份/注入闸
//! (`pkgchan.rs:579-605` 经 `nanazip::activation`,只吃 `PackageIdentity` 不吃 id 名单)。
//!
//! ### 方言闸裁决(2026-12-06,不许默默并存的那一条)
//!
//! 选**分派**而不是删掉本家那份,三条理由:
//! ①本家闸比第一家**多一重**(声明尺寸 >0,hanxi `version/msix.go:92`)且 tag/资产名不同域,
//! 删掉就等于把本家候选交给一把量不出这些的尺 —— 那不是"少一份代码",是少一重判据;
//! ②入列闸读的是**本家上游常量**(`facts::MSIX_ASSET_NAME`/`is_year_tag`/摘要档),
//! `Spec` 里没有等价表达,通用面拿形制猜方言 = 第三家进来时症状是"候选全空但没人知道为什么";
//! ③分派点只有一处(`pkgchan::package_dialect`),且**缺行即拒**不兜底 —— 并存的两份闸
//! 各管各家、由同一条分派对账,不构成档案 #2 说的"同一事实两处表达";
//! 真两处表达的是"拒语在装配根重抄一遍档位",所以 `bootstrap::rejection_note` 整段搬进
//! `pkgchan::rejection_note` 并删掉原函数,装配根只留一次调用。
//!
//! ### 接上之后本家装卸链还缺什么(2026-12-06 收工实测)
//!
//! 1. **真机段未证实**(红线):本机在册的是商店版 `28017CharlesMilette.TranslucentTB 2026.4.0.0`
//!    (`facts::LOCAL_INSTALLED_*`),渠道闸对 Store 一律拒卸拒覆写 ⇒ 装→回查全等→卸、
//!    孤儿隔离**都没有真靶**,须换新靶(EarTrumpet 那种直装件)且机主在场;
//! 2. **第六出口没接线**:`msix.clean_orphan` 的执行面(全用户在册探测、整目录指纹清点、
//!    rename 隔离)在 bg-app/bg-win32 仍零消费点 ⇒ 该钮继续 `Unwired`(见接线点 7);
//! 3. **框架包依赖检测没有调用点**:`facts::check_framework_deps`/`framework_copy` 是纯函数,
//!    装前那一屏(`pkgchan::preflight_install`)今天不问它 ⇒ 失败归因话术上不了屏(接线点 8);
//! 4. **三态类型仍住在第一家方言**(`pkgchan.rs:36` import `bg_modules::nanazip::PackageStatus`)
//!    ⇒ 结构债,提升到 `bg_artifact::pkgstatus` 是独立一批(接线点 9)。
//!
//! ## 三、本机红线(2026-12-06 只读实测,不是动作靶)
//!
//! `Get-AppxPackage` 回查:本机在册 **`28017CharlesMilette.TranslucentTB 2026.4.0.0`、
//! `SignatureKind=Store`、包族 `…_v826wp6bftszj`**(见 [`facts::LOCAL_INSTALLED_VERSION`])。
//! 而 GitHub bundle 与它是**同名同族同发布者**(两渠道互证:appinstaller 的 MainBundle 与
//! 本机商店版 Publisher 逐字相同)。⇒ 任何真机装卸用例**一律不许拿它当靶**;本轮判据全部离线,
//! 真机段(装→回查全等→卸、孤儿隔离)**未证实**,须换新靶(EarTrumpet 那种直装件)。
//! 渠道安全闸(`bg-app/src/pkgchan.rs:601-655`)对本家同样成立且更吃紧:
//! **Store ⇒ 拒卸、拒覆写;非 Developer ⇒ "渠道未知"一律拒**。这条在
//! `crates/bg-modules/tests/translucenttb_spec.rs` 钉成表(含"本机现值命中拒手档"的断言),
//! 因为 `preflight_install` 的渠道闸排在"目标版本已在册"短路**之前**
//! (`pkgchan.rs:782-800`),否则机主点"装 2026.4"会拿到"已装"回执 —— 而那是商店装的那份。
//!
//! ## 需要 bg-app 配合的接线点清单(逐条带日期,不凭印象)
//!
//! **进度口径(2026-12-06 两次实测)**:上午逐条查装配根消费点得出"通用面按包渠道分叉的
//! 那几条已在地基里(1/2/3/5),但本家受第二节四条缺口阻挡";本批把缺口 1~4 打通、
//! 第 5 条(方言闸)改为按方言分派,于是 1/2/3/5/6 五条**改口成"本家可用"**,
//! 改口的证据是判据不是形容词(逐条点名测试文件)。仍标未接的只有 7/8/9。
//!
//! 1. 【**本家可用 2026-12-06 批 B**】`bootstrap::hosted_action_package` 的
//!    `HostedCommand::Install` → `pkgchan::preflight_install` + `pkgchan::install_from_bundle`:
//!    形状闸按 `spec.asset` 段数派生(缺口 2 已修),回查期望值过 `msix::package_version`
//!    补齐成包形制(缺口 3 已修)⇒ 装链跑得通;真机段未证实见上节第 1 条。
//! 2. 【**本家可用 2026-12-06 批 B**】同链的缓存提交 `PackageCache::commit` 精确名闸:
//!    名由 `msix::expected_asset_name_from(spec pattern, v)` 派生 ⇒ 本家恒定名
//!    `bundle.msixbundle` 过闸,别家文件名照旧拒(防线没摘,只是换了来源)。
//! 3. 【**本家可用 2026-12-06 批 B**】`HostedCommand::Uninstall` → `pkgchan::uninstall`:
//!    按 `spec.id` 派生缓存根 + 包注册查询取 PackageFullName,渠道闸在前;
//!    缺口 3 的牵连已收口 —— 卸前"要卸的那版 vs 在册那一版"走 `pkgchan::version_matches`
//!    (`msix::same_package_version`,两段 vs 四段判等、`2026.5` vs `2026.4.0.0` 判不等)。
//! 4. 【已接通用面 2026-12-06 / 本家可直接用】`pkgchan::activate` + `pkgchan::guard_identity`
//!    → AUMID `28017CharlesMilette.TranslucentTB_v826wp6bftszj!TranslucentTB`,
//!    形状与注入面单源在 `crate::nanazip::activation`(装配根对所有包渠道都调它,本家不再抄一份)。
//! 5. 【**本家可用 2026-12-06 批 B / 已翻 Wired**】动词 `packages.remove_cache` →
//!    `pkgchan::remove_cache`:段数按 spec 派生 ⇒ 本家两段 tag 真删得掉,
//!    [`SPEC`] 的该动作已翻 `ActionSupport::Wired`(翻位前的实测与理由见 git 历史;
//!    接线契约单源同步改口 `facts::ACTION_WIRING`,两处在
//!    `tests/translucenttb_spec.rs::action_served_matches_wiring_contract` 对账)。
//! 6. 【**已分派 2026-12-06 批 B**】`bootstrap::hosted_install_package`/`rejection_note`:
//!    装配根改走 `pkgchan::gate_candidates(spec, ..)` / `rejection_note(spec, ..)` /
//!    `gate_phrase(spec)`,三者同出一条 `pkgchan::package_dialect` 分派,本家这份
//!    [`gate_releases`](crate::translucenttb::gate_releases) **有了消费点**;
//!    裁决与理由见第二节末「方言闸裁决」(选分派、不删本家那份,且未登记的 id 一律拒)。
//! 7. 【**未接** 2026-12-06】孤儿数据隔离(`pkgchan` 无此臂、`HostedCommand` 无此命令):
//!    hanxi 的第六出口 `CleanMsixOrphan`(`msix_orphan.go:275-293`,改名隔离 + 三道闸)
//!    在百工只有判据(`facts::isolate_gate`/`facts::orphan_verdict`),执行面(fs 清点/rename)
//!    一行都没有 ⇒ 本家的 `msix.clean_orphan` 标 `Unwired`,**不许**因"判据写好了"就标 Wired。
//! 8. 【**未接** 2026-12-06】框架包依赖检测:`facts::check_framework_deps` +
//!    `facts::framework_copy` 是纯函数,装配根今天**没有调用点**(缺口在 `pkgchan::preflight_install`
//!    装前那一屏);本家**不声明**这颗钮(hanxi 也没有这个契约,只有失败后的归因话术
//!    `service.go:1118`),只登记判据,免得凭空开一条 hanxi 没有的动词面。
//! 9. 【文案单源待提升 2026-12-06】三态话术与 `PackageStatus` 类型今天仍住在
//!    `bg_modules::nanazip::status`(`pkgchan.rs:36` 直接 import),本家 re-export 同一份
//!    而不是另造 —— 通用面挂在一家的方言上是**结构债**,登记在册:`MODULES.md` 批 A 行。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Msix, PackageIdentity, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, Residue,
    Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use crate::registry::CatalogEntry;
use crate::translucenttb::facts;

/// 包身份四元组的单源装配点(`InstallChannel::Msix::identity` 与测试共用)。
/// 值逐字取自 hanxi `models.go:23-26`,并由 appinstaller + 本机商店版两渠道互证
/// (取证过程见 `facts.rs` 各常数的注释;换签名即换身份,核验链当场拒,不做静默兜底)。
pub fn identity() -> PackageIdentity {
    PackageIdentity {
        package_name: facts::PACKAGE_NAME.to_string(),
        package_family: facts::PACKAGE_FAMILY.to_string(),
        publisher: facts::PUBLISHER.to_string(),
        main_app_id: facts::MAIN_APP_ID.to_string(),
    }
}

/// 资产形状预筛 glob = 恒定资产名原文(无 `*`,`bg_artifact::spec::glob_match` 的
/// "无星号 = 全等"档;大小写不敏感,与 hanxi `version/msix.go:70` 的 `EqualFold` 同向)。
/// **只是预筛**:真正的入列资格在方言闸 [`crate::translucenttb::candidate`]
/// (年份 tag ∧ 精确名 ∧ 尺寸 ∧ 摘要四重)。本家形制声明走
/// `AssetRule::MsixConstAsset`(2026-12-06 批 B):引擎 `pick` 在该形制下把
/// "版本必须在名里"换成"名与 pattern 逐字全等",原缺口 4 的展示层谎报已收口
/// (改法与仍成立的防线见文件头第二节表格第 4 行)。
fn asset_pattern() -> String {
    facts::MSIX_ASSET_NAME.to_string()
}

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "translucenttb",
    // 中文名逐字取 hanxi 侧边栏入口标题(`module.go:75` Title:「TranslucentTB 透明栏」);
    // 台账行名「translucenttb / 任务栏透明」(docs/refactor/MODULES.md:54)是同义不同形,
    // 取 UI 已定形的这一支,不再造第三种说法。
    name_cn: "TranslucentTB 透明栏",
    // §上游仓库:GitHub `TranslucentTB/TranslucentTB`(hanxi `version/remote.go:24-25`)。
    // API 镜像链与摘要口径与第一家同族:引擎 `bg_artifact::fetch::API_BASES`
    // (api.github.com → ghfast.top → gh-proxy.com → ghproxy.net,与 hanxi remote.go:42-47 同序);
    // 下载镜像是另一套名单(hanxi `version/downloader.go`,引擎 fetch.rs 的 ASSET_MIRRORS 注释
    // 已钉死"两套名单不可混用"),本家不重复登记。
    source: Source::Github {
        owner: facts::REPO_OWNER.into(),
        name: facts::REPO_NAME.into(),
    },
    // 形态 = MSIX(取舍裁决见文件头第一节);挑选规则的完整口径见 [`asset_pattern`] 与方言闸。
    // **恒定资产名 + 两段年份 tag** 这两件形制声明在这里(不是引擎字面量):
    // `MsixConstAsset` = 第二家实证形制(pattern 无 `*` ⇒ pick 的防线换成"名与声明逐字全等";
    // `tag_segments = 2` ⇒ 缓存段名形状闸、装前/删前预检、回查用的四段包版本全由它派生)。
    asset: AssetRule::MsixConstAsset {
        pattern: asset_pattern(),
        tag_segments: facts::TAG_SEGMENTS,
    },
    // ================= 落位面:整栏留空,这是裁决不是遗漏 =================
    // 包渠道形态**没有便携落位**(原包整体缓存、从不解包到 versions/ 当便携跑):
    // hanxi 打包线 `version/msix.go:14-17` 原话「msixbundle 只作整体容器缓存供系统注册,
    // 本包不解压,ZipSlip 类闸门不适用」;已装真相 = 包注册查询(见 install_channel.proof)。
    // 布局锚点属**便携档**(`facts::PORTABLE_EXE` + `facts::PORTABLE_COMPANIONS`,
    // 2026.4/2026.2 中央目录逐件实测在场),本轮不实施 ⇒ 不许在这里填半套。
    layout: Layout {
        tree_prefix: String::new(),
        anchor: String::new(),
        fallback: None,
        required: Vec::new(),
        anchor_at_root: false,
    },
    // **零进程托管**:打包形态由 `Add-AppxPackage` 注册、经 AUMID 激活,
    // 百工既不 spawn 也不绑 JobObject(hanxi `service.go` LaunchMsix 原注:
    // 「进程归系统生命周期,不入 JobObject」;`instance/adoption.go:1-22` 说的正是
    // hanxi 自己为收编打包实例额外接的进程面 —— 百工第一家已裁掉这条:
    // 零托管 ⇒ 无启停、无强杀、无唤窗,见 `mod.rs` 的三个 `*_CHANNEL = None`)。
    // 便携档的进程面(exe/互斥体/托盘窗/信使)全部只登记在 `facts.rs`,不进本栏。
    process: ProcessRule {
        exe: String::new(),
        args: vec![],
        env: vec![],
        // 无主窗裁决:hanxi `module.go:8-9`「上游全部设置 UI 就在系统托盘 XAML 飞控
        // (无主设置窗口),故本模块没有"唤窗"」。`facts::TRAY_WINDOW_CLASS` 是 WM_CLOSE
        // 目标窗,不是可唤主窗 ⇒ 填了等于许诺一颗唤窗钮。
        window_class: None,
        window_title_like: None,
        // 互斥体属便携档(两形态共用上游单实例协议,hanxi `module.go:27-31`);
        // 打包形态的百工侧不需要它 —— 零托管就没有"外部实例分档"的判据输入。
        mutex: None,
        // 信使(状态重设)同理只登记不实施,见 `mod.rs` 的 STATE_RESET_CHANNEL。
        messenger: None,
        // 打包形态无 data_relocate:设置存包容器 Settings 域(本机实测 `Settings\settings.dat`
        // 8192B 的注册表 hive 形制,2026-12-06 只读),随包注销消失,百工零改写。
        data_relocate: None,
        spawn_flags: SpawnFlags::empty(),
        grace_ms: None,
        // 同第一家:**不选 `QuitSignal::Immediate`** —— 本形态没有可投信令也没有可托管进程,
        // hosts_process=false 使本位零消费点,取家族默认即"没有这条通道"的如实表达。
        quit_signal: QuitSignal::WindowClose,
        ready_probe: None,
        settle_timeout_ms: None,
        // 无 spawn 即无"可否活过宿主"可谈(对照 nanazip spec 同一论证)。
        detached_ok: false,
    },
    update: UpdateRule {
        // stable-only。本位只把"上游 prerelease 标志"交给引擎(`bg_app::radar::pick_update` 读
        // `r.pre_release`);本家的入列资格是**五重闸**且第 3 重与第一家不同域:
        // Draft(引擎列表层已剔)∧ 非 Prerelease ∧ **年份 tag `^\d+\.\d+$`**(hanxi
        // `version/remote.go:49-50、168` 与 `version/msix.go:88`)∧ 精确名
        // `bundle.msixbundle`(同文件 `:91`、`:65-75`)∧ 声明尺寸>0(`:92`)
        // ∧ **摘要硬闸**(hanxi `version/remote.go:154-158`「sha256 缺失剔除是硬口径」
        // + `version/msix.go:7-9、95-98` 打包线同纪律)。
        // 全部收在方言 [`crate::translucenttb::candidate`];装配根按方言分派调它
        // (`pkgchan::package_dialect` → `gate_candidates`,接线点 6 已于 2026-12-06 批 B 接上)。
        radar: RadarPolicy::StableOnly,
        // tag 即版本号(两段年份号);**无 strip 位** —— 上游 tag 不带 `v` 前缀,
        // 包注册值的 `.0.0` 尾段是**另一回事**(归一在 mod.rs 的 registry_version/
        // registered_equals_release,不在列表层剥,剥了版本表就显不出上游原 tag)。
        strip_suffixes: vec![],
    },
    // **只置 NO_KILL_ON_EXIT**(零托管 ⇒ 宿主收口时对它没有任何可收口的东西)。逐条不置位的理由:
    // - `EXTERNAL_INSTANCES`:该位的语义是"外部实例要分档呈现"。本形态的**运行时**确实有实例
    //   (hanxi `instance/adoption.go:60-75` 按 `WindowsApps\<包名前缀>` 前缀收编打包实例),
    //   但百工只看包注册快照、`process.exe` 为空 ⇒ 没有可枚举的候选坐标,置位等于声明一条
    //   百工没有的判据,还会牵出 terminate 钮(零托管形态的死钮,`terminate_action.rs` 的判据)
    //   与"商店版实例被当成百工外部实例"的错框;
    // - `ELEVATION`/`ELEVATE`:装卸全程当前用户(见 install_channel.requires_elevation),
    //   运行期亦无提权面 ⇒ 不置;**注**:本位与 `Msix::requires_elevation` 是两条轴
    //   (`MODULES.md §6.5`),这里两条通道都是"不需要提权",不是"提权没接所以不敢声明";
    // - `SINGLE_INSTANCE_GLOBAL`:互斥体属便携档且是 **Local** 命名空间裸名
    //   (`facts::SINGLE_INSTANCE_MUTEX`,hanxi `instance/probe_windows.go:17-20`),
    //   打包形态零托管 ⇒ 不置(置了=声明全局单实例判据);
    // - `DATA_RELOCATE`:见 process.data_relocate;
    // - `HIDDEN_DEFAULT`:P1 在册模块(MODULES.md:54),不该藏。
    // 取证建议的新位(如 `PACKAGED_RUNTIME_VISIBLE`)一律不落:想要的语义已由
    // `hosts_process=false` + `residue` + `proof` 三位表达,再造位就是双重来源。
    quirks: Quirks::NO_KILL_ON_EXIT,
    // 动词面。hanxi 打包线的五个出口是 `GetMsixState / InstallMsix / LaunchMsix /
    // UninstallMsix / RemoveMsixCache`(`module.go:15-16`),其中"取状态"是总览本身、
    // 装/卸/激活是通用 `HostedCommand::{Install,Uninstall,Activate}`(装配根按
    // `install_channel.proof` 分叉),**只有"删缓存"与第六出口"孤儿隔离"是包渠道独有的动词**,
    // 故本表只列这两条。两条今天都**没有可执行的装配根落点**,逐条理由见下。
    actions: vec![
        ToolAction {
            id: "packages.remove_cache".into(),
            label: "删除安装包缓存".into(),
            // 执行体是引擎 `PackageCache::remove_cached`,回执可回读(成功/失败/未受影响)
            // ⇒ SyncReceipt。**不许填 Unprovable**:那是"投递了但看不见",这里看不见的是
            // 接线状态,不是送达证据(填法与第一家同档,`nanazip/spec.rs` 同位)。
            proof_class: ProofClass::SyncReceipt,
            // open_dir 之类的分态文案位对零托管进程形态无一行适用 ⇒ 留空,回落 ProofClass 话术
            title_for: vec![],
            // 作用面 = Version:删的是"某一个版本"的原包缓存,不指名就等于让装配根猜
            // (`pkgchan::remove_cache:1251-1269` 空宾语直接拒,与第一家同判据)。
            scope: ActionScope::Version,
            // **Wired(2026-12-06 本批翻位,原判据实测记录见 git 历史与本文件头注)**:
            // 动词臂与编排链在装配根在场(`bootstrap.rs` 的 `hosted_remove_cache_package`
            // + `pkgchan::remove_cache`),挡路的第四段形状闸已按 spec 派生
            // (`pkgchan::check_shape` → `packagecache::check_version_shape_with`
            // 取 `AssetRule::MsixConstAsset.tag_segments = 2`),本家两段年份 tag 今天
            // **真删得掉缓存目录**,不再是一句"版本不合形"的假入口。
            // 未证实项照实登记:**真机段**(拿真包落一份缓存再删)按红线未跑,
            // 离线判据 = `bg-app/tests/msix_orchestration.rs::second_family_*` 三条 +
            // `bg-artifact` 的 `second_family_shape_commits_while_old_gates_stay_closed`。
            served: ActionSupport::Wired,
        },
        ToolAction {
            // 宾语逐字取 hanxi 的 RPC 方法名 `CleanMsixOrphan`(`msix_orphan.go:275-280`),
            // 命名沿用任务书冻结的动词语面;**实际策略是改名隔离,不是删除**(见 label 与 advisory)。
            id: "msix.clean_orphan".into(),
            label: "隔离上次安装残留".into(),
            // 同步返回隔离落点(hanxi `msix_orphan.go:215-254` 回 `target` 字符串),
            // 判据取 SyncReceipt;成功档话术必须点名"改名隔离为 .orphan-日期 备份,
            // 不是删除、可手动删"(见 `facts::orphan_copy`)。
            proof_class: ProofClass::SyncReceipt,
            title_for: vec![],
            // 作用面 = Module:宾语是"当前用户 LOCALAPPDATA 下那一份包族数据目录",
            // 与装了哪个版本无关(hanxi `msix_orphan.go:102-110` 路径**零入参**,
            // 全链无调用方可影响成分 ⇒ 不许做成 Version 级动作骗出一个版本参数)。
            scope: ActionScope::Module,
            // **Unwired(2026-12-06)**:百工侧只有判据(`facts::isolate_gate` 三道闸 +
            // `facts::package_data_dir` 路径组装),执行面(全用户在册探测、整目录指纹清点、
            // rename 隔离与撞名退让)在 bg-app/bg-win32 **零消费点**(接线点 7)。
            // 这颗钮真接之前不许上屏 —— hanxi 侧它也只由视图「🧹 清理后重试」在失败回执上
            // 出现(`models.go:40-42`),不是常驻动作。
            served: ActionSupport::Unwired,
        },
    ],
    // **false**:无主设置窗(hanxi `module.go:8-9` 逐字),设置 UI 全在托盘 XAML 飞控。
    // 且 `hosts_process=false` 是本位的前置条件(spec 字段注释明令)。
    has_main_window: false,
    // false:没有托管进程就没有 stdout 面(对照全仓只有 frpc/piik 接了 StdoutPipe)。
    // 便携档的 `ProgramLog.dll` 写自己的日志文件(hanxi `version/manager.go:38` 伴生件实测),
    // 那不是百工的 stdout 通道 ⇒ 不许拿它当 has_stdout_log 的依据。
    has_stdout_log: false,
    // **空串 = 不拿推导路径凑数**。打包形态的数据根是
    // `%LOCALAPPDATA%\Packages\<包族>`(本机实测在场,含 AC/AppData/LocalCache/LocalState/
    // RoamingState/Settings/SystemAppData/TempState 八个标准子目录),
    // 但它有两重身份:①它是**孤儿判据的宾语**(`facts::package_data_dir`),
    // ②它是包容器,不是用户能读懂的"配置目录"(配置在 `Settings\settings.dat` 的 hive 里,
    // 便携版才是 exe 同目录的 `settings.json`)。hanxi 打包线没有任何目录揭示入口
    // (`module.go:15-16` 五出口里没有它)⇒ 本位留空,装配根要给用户看的是**缓存根**
    // (`pkgchan::cache_root_of`,包渠道落点,不由本字段承载),同第一家。
    config_dir: String::new(),
    repo_url: facts::REPO_URL.into(),
    // **空串 = 不建快捷方式**:打包形态的用户入口是包注册自带的开始菜单磁贴(AUMID 激活
    // 等价点磁贴,hanxi `service.go` LaunchMsix 原注),再往桌面写 .lnk 指向 WindowsApps
    // (ACL 受限)是造第二条入口;hanxi 侧本模块亦无 CreateDesktopShortcut。
    shortcut_name: String::new(),
    // ================= 落位/卸载通道:MSIX(第二家) =================
    install_channel: InstallChannel::Msix(Msix {
        identity: identity(),
        // **已装真相 = 包注册查询**(hanxi `service.go` queryMsixState:每次经
        // `Get-AppxPackage` 实查,原注「注册态无服务端缓存」)。绝不取 DirAnchor:
        // 本模块**缓存目录在卸载后仍保留**(`version/msix.go:335-343` RemovePackageCache 是
        // 另一个动作),拿目录当已装必说谎(台账点名反例 MODULES.md:60,134)。
        proof: InstalledProof::PackageRegistration,
        // **装后回查版本全等才算成功**(hanxi `service.go` InstallMsix 末段:回查
        // `normalizeMsixVersion(pkg.Version) != version` 即判失败)。本位 true 同时意味着
        // 降级不是"装上了另一版"的借口(装配根 `pkgchan.rs:812-830` 无显式意志即拒降级)。
        // **本家附加条件(2026-12-06 批 B 已接)**:回查的**期望值**必须是包注册形制
        // —— 引擎 `PackageCache::plan_install` 经 `msix::package_version(tag, tag_segments)`
        // 把两段 tag 补成 `2026.4.0.0`(`facts::REGISTRY_VERSION_SUFFIX` 同值互证)再传给
        // `apppackage`;比较本身**仍是严格全等**(缺口 3 的改法与判据见第二节表格第 3 行)。
        // 不做这一步就是"每次真装都被判回查不符"的永假档,所以本位 true 的前提是那条补齐。
        version_equal_gate: true,
        // **免提权**:当前用户级 `Add-AppxPackage`(hanxi `service.go` InstallMsix 原注
        // 「子进程非提权态:正常路径不可能出现 UAC,若系统仍回报需要提升的错误码,
        // Detail/HResult 原样上抛不吞」)。真被系统拒了走 `APP_PACKAGE_ACCESS_DENIED`
        // 如实报错,**不许回头去提权**;依赖提权的那条(本家没有)才该留 Unwired。
        requires_elevation: false,
        // **零进程托管**(见 process 栏整栏理由)。
        hosts_process: false,
        // **卸载 ≠ 删缓存**(hanxi `service.go` UninstallMsix 原注「不碰任何缓存文件——
        // 容器缓存清理是 RemoveMsixCache 的独立语义」;`RemoveMsixCache` 反向也不注销注册,
        // 且目标版本正在册时先拒:`RemoveMsixCache` 的 `state.Installed && state.Version == version`
        // 分支)。残留语义 = 注册回收、原包缓存保留。
        residue: Residue::PackageUnregisterKeepCache,
    }),
    // **Never**:零托管进程 ⇒ 空闲退出这条轴整体不适用(与 frpc"隧道常驻故不退"是两种理由);
    // 本形态的"运行与否"由机主与系统生命周期决定,百工没有可巡检的对象。
    idle_policy: IdlePolicy::Never,
    // Never 档下本位无意义(spec 字段注释:「填什么都不会改变行为」)⇒ 不声明。
    idle_requires_window_closed: false,
    // **None = 不设功能下限闸**:hanxi 打包线无 `minHostedVersion`(`version/remote.go:44-47`
    // 是 piik 的东西,别串台)。今天可达集只有 2026.1/2026.2/2026.4 三条,但那是**摘要硬闸 +
    // 资产在场**的合力(`facts::MEASURED_RELEASES` 实测),不是版本下限 ——
    // 别把形状闸/摘要闸误当下限闸,两回事(同第一家 spec 的同一提醒)。
    min_version: None,
    // **false = 百工接雷达**,**这是百工新增,非移植**:hanxi 的 `CheckUpdate` 只覆盖便携线
    // (`module.go:114-119` 转发 `manager.CheckUpdate`;`version/check_update.go:51` 比的是
    // 便携已装 vs 远程列表),打包线没有雷达。接的边界:已装真相必须由装配根的**包注册查询**
    // 给出并经 `registered_equals_release` 归一,否则"已装 2026.4.0.0"永远追不平 tag 2026.4
    // (缺口 3 的第二个现场)。
    radar_opt_out: false,
    // **false**:包渠道不存在"百工托管副本 vs 用户自装副本"两份数据 —— 同一 PackageFamilyName
    // 每用户只有一份注册(本机实测仅此一条应用档),百工管的就是那一份。
    // **但本家比第一家多一层**:机主那份是**商店装的同一包族**,所以确认框必须把"这也可能就是你
    // 每天在用的那个"说在最前面(uninstall_advisory 第 2 句)。百工侧对它零数据改写
    // (不写注册表、不改包容器、不动 Settings hive),故不存在 airsnip 式"改写连带外面那份"的边界。
    data_dir_shared_with_upstream: false,
    // 卸载确认框的常驻附注。四句话全部有出处,不掺编造:
    // 1. 只回收当前用户注册、缓存保留(hanxi `service.go` UninstallMsix + `version/msix.go:335-343`);
    // 2. 本机这份极可能就是商店装的(`Get-AppxPackage` 实测 SignatureKind=Store,同名同族);
    // 3. 设置存包容器 Settings 域,随注册注销消失(本机实测 `Settings\settings.dat` 形制);
    // 4. 两形态共用上游单实例协议 ⇒ 卸载不等于"任务栏变回来了",重设/生效归系统与托盘
    //    (hanxi `module.go:27-31` 共存语义;便携档若另有实例在跑,包注销不动它)。
    uninstall_advisory:
        "卸载只回收当前用户的 TranslucentTB 包注册,安装包缓存仍保留(重装不必重下);删缓存是另一个动作。\
         这个包族与微软商店里那份同名同发布者 —— 若它就是你日常在用的商店版,百工不会代卸(渠道闸直接拒),\
         要降级或卸载请走微软商店。设置存在包容器 Settings 域,随注册注销一并消失;\
         任务栏外观由系统生命周期与托盘控制决定,卸载不等于外观已恢复。"
            .into(),
    // **空串,这是如实**:零托管进程就没有"退出"这个动作,也就没有退出的外部可见后果可预告
    // (对照 hanxi 侧退出话术全在便携线 `instance/instance.go:400-430` 的异常退出归因,
    // 打包线只有"点『退出』可结束收编实例"这一句 `service.go:490-495`,百工不收编就没有这句)。
    // 激活体外进程"不要杀它"的红线由 mod.rs 的 `KILL_CHANNEL` 承载,不占本位。
    quit_advisory: String::new(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "translucenttb",
    name_cn: "TranslucentTB 透明栏",
    kind: crate::registry::KindTag::Hosted,
    // 台账 P1 / XL(MODULES.md:54);wave 取 1 与在册各家同档(台账未给独立波次表)
    wave: 1,
    // 别名按 hanxi 的检索面与本模块中文叫法(「透明栏」= hanxi `module.go:75` Nav 标题词,
    // 「任务栏透明」= MODULES.md:54 行名词形;ttb = 上游与社区通用缩写;
    // msix = 与第一家同档的形态词,机主按形态找)
    aliases: &["translucenttb", "ttb", "透明", "任务栏", "透明栏", "msix"],
    hidden: false,
    // 分组归属三证同词:hanxi `internal/app/catalog.go:587` `Category:"desktop"` +
    // `frontend/src/constants/navigation.ts:214` `translucenttb:'desktop'` +
    // `module.go:75` `Group: extapi.GroupDesktop`。
    // (注意**不是** system:第一家 nanazip 在百工登记成 system 是台账口径的归类分歧,
    //  本家三证齐全,不动。)
    category: "desktop",
    // 单源 = hanxi `internal/app/catalog.go:585` 按 registry 的「：」裁剪口径预裁
    // (「：」后是子功能列举,丢弃;见 `crates/bg-modules/src/registry.rs:31-47` 的逐条取证表)
    description: "收纳任务栏透明工具 TranslucentTB",
};
