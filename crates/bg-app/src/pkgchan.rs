//! 包渠道形态(MSIX)的装配根面 —— D39 的「只读半步」。
//!
//! **分工**:三态判定与全部话术单源在 `bg_modules::nanazip`;系统包查询/激活的执行面在
//! `bg_win32::apppackage`;本文件只做**装配** —— 把两轴事实取回来、拼成总览、把这一半步
//! 不该有的动作明确拒掉。这里不写第二份判据(档案 #2)。
//!
//! **本文件的分工(2026-12-06 装卸半步开工后)**:
//! - 只读面:`query`(注册快照)与 `activate`(用户主动点开软件)—— D39 那一半步;
//! - 写面:**编排**在下面的「包渠道写面」一节(装 / 卸 / 删缓存三条链的判据与回执档位),
//!   **执行**经可注入接缝 [`PackageOps`] 落到引擎:缓存事务走 `bg_artifact::packagecache`
//!   (lease→commit→plan_install→deploy),系统包操作走 `bg_win32::apppackage`
//!   (`install_with` / `uninstall_with`,脚本内已含身份精确重查与回查)。
//!
//! 本文件自己**零 PowerShell、零删除**:它只决定"哪一段成了、该说什么话"。
//!
//! 写面三条链各自的红线(逐条有闸,见 `crates/bg-app/tests/msix_orchestration.rs`):
//! 1. **装**:缓存成功 ≠ 已装。只有**装后回查包注册且版本全等**才许说"已装";
//!    部署段失败必须落在「已缓存但未部署」这一档,不许混进"失败=什么都没发生"。
//! 2. **卸**:卸的是包**注册**,缓存默认保留(hanxi `nanazip/service.go:166,348`),
//!    回执必须点名缓存路径。
//! 3. **删缓存**:与卸载是两个动作,结构上互不代做(`PackageWrite` 没有删缓存的口子,
//!    `PackageOps::remove_cached` 没有碰注册的口子)。
//! 4. **安全闸**:任何卸/覆写之前先读 `Package.signature_kind`,**Store 一律拒**,
//!    读不到渠道(空串)也拒 —— 机主机器上的 NanaZip/TranslucentTB 实测就是商店版。
//!
//! **为什么查询面要可注入**(`PackageProbe`):真查询起 PowerShell 子进程,几百毫秒且没法
//! 造故障;而这条链上最要紧的判据恰恰是**「查询失败 ≠ 未安装」**——把"不知道"说成"没装"
//! 就是谎报(档案 #32 同族)。只有注入假探针能把这条钉成闸。生产档 = [`SystemProbe`]。

use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use bg_artifact::msix;
use bg_artifact::packagecache::{self, ExpectedAsset, InstallPlan, PackageCache};
use bg_artifact::spec::{InstalledProof, MsixShape, Spec};
use bg_modules::nanazip::{self, Gap, PackageStatus, Registration};
use bg_rpc::Reply;
use bg_win32::apppackage::{self, Package, UninstallOutcome};

/// 包渠道的实例档 = **不托管进程**。
///
/// 为什么不用 `absent`:`absent` 在状态词表里是「还没安装」(navrail 的 tip、
/// hosted-console 的 status_text 都这么译),拿它给一个**已注册**的系统包 = 当面说谎。
/// 也不用 `unconfirmed`:那档的意思是「探活没探出来」,而这里是**根本没有可探的对象**
/// (零 JobObject、零句柄、`nanazip::KILL_CHANNEL = None`)。
/// 新增这一档的代价如实写下:状态词表五处(navrail 的 badge/tip、hosted-console 的
/// status_text、pump 的 status_tone、`COMMAND_STATES`、`instance_present`)都要认它,
/// 漏一处就是"界面某处说没装"。
pub const STATUS_UNMANAGED: &str = "unmanaged";

/// 包注册查询与激活的执行面(见模块头注的注入理由)。
pub trait PackageProbe: Send + Sync {
    /// `Ok(None)` = 系统里确实没注册;`Err` = 查询本身失败,**不许当"没装"**。
    fn query(&self, id: &bg_win32::apppackage::Identity) -> Result<Option<Registration>, String>;
    /// 激活(AUMID 等价点开始菜单磁贴)。调用方必须**先 query 确认在册**。
    fn activate(&self, id: &bg_win32::apppackage::Identity) -> Result<(), String>;
}

/// 生产档:`bg_win32::apppackage::AppPackageChannel`。
pub struct SystemProbe;

/// 装配根取生产探针的唯一入口(每次调用现造:通道本身无内部状态,
/// 槽位互斥与请求序列都是进程级全局,见 `apppackage::AppPackageChannel` 头注)。
pub fn system_probe() -> Arc<dyn PackageProbe> {
    Arc::new(SystemProbe)
}

impl PackageProbe for SystemProbe {
    fn query(&self, id: &bg_win32::apppackage::Identity) -> Result<Option<Registration>, String> {
        bg_win32::apppackage::AppPackageChannel::new()
            .query(id)
            .map(|pkg| pkg.map(registration_of))
            .map_err(|e| e.to_string())
    }

    fn activate(&self, id: &bg_win32::apppackage::Identity) -> Result<(), String> {
        bg_win32::apppackage::AppPackageChannel::new()
            .activate(id)
            .map_err(|e| e.to_string())
    }
}

/// `bg_win32` 的在册快照 → 方言的注册档(**唯一的映射点**)。
///
/// 只此一份:`SystemProbe::query` 与写面的快照回查都走这里。两边各抄一遍字段,
/// 加字段那天必有一处漏(档案 #2)。
fn registration_of(p: bg_win32::apppackage::Package) -> Registration {
    Registration {
        name: p.name,
        family: p.family,
        publisher: p.publisher,
        version: p.version,
        package_full_name: p.package_full_name,
    }
}

/// 本形态的判据:**已装真相来自包注册查询**。
///
/// 取 `install_channel.proof()` 而不是 id 名单 —— 与 `dispatch_hosted` 的接管判据同一条,
/// 写 id 名单迟早与 spec 漂成两个事实(档案 #2)。
pub fn is_package_channel(spec: &Spec) -> bool {
    matches!(
        spec.install_channel.proof(),
        InstalledProof::PackageRegistration
    )
}

/// spec 里的 Msix 包身份 = **两轴共用的唯一源**。
///
/// 注册轴(问 Windows)与缓存轴(读自家缓存目录)必须回答同一个身份,否则
/// "缓存说装了、注册说没装"可能只是两边查了不同的包(档案 #2 的第二份账形状)。
fn msix_identity(spec: &Spec) -> Option<&bg_artifact::spec::PackageIdentity> {
    match &spec.install_channel {
        bg_artifact::spec::InstallChannel::Msix(c) => Some(&c.identity),
        _ => None,
    }
}

/// Spec 里的包身份 → bg-win32 的执行身份。
///
/// 为什么在装配根做映射:依赖方向是 bg-artifact → bg-win32(gate 边表),反向禁止;
/// 而低层那个 `apppackage::Identity::nanazip()` 是**把同一组常量抄第二遍**,
/// 换签名即换身份这种事只能有一个出处。
pub fn exec_identity(id: &bg_artifact::spec::PackageIdentity) -> bg_win32::apppackage::Identity {
    bg_win32::apppackage::Identity {
        name: id.package_name.clone(),
        family: id.package_family.clone(),
        publisher: id.publisher.clone(),
        app_id: id.main_app_id.clone(),
    }
}

/// 便捷档:直接从 spec 取执行身份(缺 Msix 身份 → None)。
pub fn identity_of(spec: &Spec) -> Option<bg_win32::apppackage::Identity> {
    msix_identity(spec).map(exec_identity)
}

// ── 形制闸参数(通用面对第二家真的通用的那一步)────────────────────────────
//
// 包渠道的四处"按第一家形制硬编"(精确名 / 版本段数 / 回查版本口径 / 挑包要求版本在名里)
// 逐条取证见 `crates/bg-modules/src/translucenttb/spec.rs` 头注第二节。本节的职责是把
// **形制从 spec 读出来**并交给引擎与话术,而不是在装配根再写一份字面量:
// 段数与 pattern 的唯一来源是 `spec.asset.msix_shape()`(bg-artifact 侧),
// 归一算法的唯一来源是 `bg_artifact::msix`(与引擎缓存层同一份,不分叉)。

/// 本家缓存/装卸链的**形制声明**;非 MSIX 资产形制 → `None`
/// (`None` 在这里不是"没数据",是"这条链不该走包渠道",调用方一律拒而不兜底)。
pub fn pkg_shape(spec: &Spec) -> Option<MsixShape> {
    spec.asset.msix_shape()
}

/// 按 spec 形制建缓存视图(通用面唯一入口;槽标识仍是缓存根)。
///
/// **为什么没有兜底档**:包渠道却拿不到形制 = spec 写坏了(资产变体与安装通道分叉)。
/// 这时若回落到第一家的四段闸 + `NanaZip_` 精确名,机主拿到的是"版本不合形"这种
/// **指错地方**的拒语(档案 #32:把不知道说成一条确定的失败也是谎报)。
fn cache_for(spec: &Spec, versions_root: &Path) -> Result<PackageCache, String> {
    let Some(shape) = pkg_shape(spec) else {
        return Err(format!(
            "{} 是包渠道形态但资产形制不是 MSIX,派生不出缓存段名与精确名",
            spec.name_cn
        ));
    };
    PackageCache::with_shape(versions_root, spec.id, shape).map_err(|e| e.to_string())
}

/// 下载落盘名 = **本家形制派生的精确资产名**(引擎 `PackageCache::commit` 的精确名闸
/// 读的就是文件名)。第一家派生结果与 `msix::expected_asset_name` 逐字相同。
pub fn expected_asset_name(spec: &Spec, version: &str) -> Option<String> {
    pkg_shape(spec).and_then(|s| msix::expected_asset_name_from(&s.asset_pattern, version))
}

/// 装前/删前的版本形状预检(段数按 spec;拒语里的段数词也跟着形制,不写死"四段")。
fn check_shape(spec: &Spec, version: &str) -> Result<(), String> {
    let Some(shape) = pkg_shape(spec) else {
        return Err(format!(
            "{} 的资产形制不是 MSIX,无从确定版本段形状",
            spec.name_cn
        ));
    };
    packagecache::check_version_shape_with(version, shape.tag_segments).map_err(|e| e.to_string())
}

/// 账上版本 ↔ 包注册版本的**对账等号**(只在"两段发布号 vs 四段包版本"之间补零,
/// 不是前缀匹配:2026.5 与 2026.4.0.0 仍判不等)。
/// 部署链里的回查本身仍是严格全等 —— 期望值在 `PackageCache::plan_install` 处补齐形制。
pub fn version_matches(registered: &str, wanted: &str) -> bool {
    msix::same_package_version(registered, wanted)
}

/// 包渠道的**方言档**:`spec.id` → 哪一家的入列闸管这个模块。
///
/// 为什么这里必须按 id 分派(而 `is_package_channel` 那类判据坚持读 spec 不读名单):
/// 入列闸读的是**本家的上游常量**(nanazip 的 `NanaZip_<tag>.msixbundle` + 四段 tag,
/// translucenttb 的 `bundle.msixbundle` + 年份 tag + 声明尺寸闸),这些事实只有方言模块
/// 自己知道,`Spec` 里没有等价表达 —— 拿形制去猜方言,等于把三家塞进同一条闸。
/// 所以这是**唯一的 id→方言名单处**(档案 #2 要防的是同一事实两处表达,本表只有一处)。
///
/// **缺行即拒,不兜底**:没登记方言的包渠道模块一律 `None` ⇒ 装配根拒得明白,
/// 绝不"先拿第一家的闸试试"——那正是本次要拆掉的那条硬编(第三家 eartrumpet 进册时,
/// 症状会是"候选全被挡光"却没有人知道为什么)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PkgDialect {
    Nanazip,
    Translucenttb,
}

pub fn package_dialect(spec: &Spec) -> Option<PkgDialect> {
    match spec.id {
        "nanazip" => Some(PkgDialect::Nanazip),
        "translucenttb" => Some(PkgDialect::Translucenttb),
        _ => None,
    }
}

/// 入列闸分派(候选形状两家共用 `bg_modules::nanazip::Candidate`,translucenttb re-export
/// 同一份 —— 第二套 Candidate 字段 = 第二套入列语义,档案 #2)。
pub fn gate_candidates(
    spec: &Spec,
    list: &[bg_artifact::fetch::Release],
) -> Result<Vec<bg_modules::nanazip::Candidate>, String> {
    match package_dialect(spec) {
        Some(PkgDialect::Nanazip) => Ok(bg_modules::nanazip::gate_releases(list)),
        Some(PkgDialect::Translucenttb) => Ok(bg_modules::translucenttb::gate_releases(list)),
        None => Err(format!(
            "{} 没有登记的包渠道方言闸(已知:{} / {});不拿别家的入列形制筛本家的候选",
            spec.name_cn, "nanazip", "translucenttb"
        )),
    }
}

/// 本家入列闸的**口径描述**(拒语要用它点名挡了哪几重,不抄别家的字面量)。
pub fn gate_phrase(spec: &Spec) -> String {
    match package_dialect(spec) {
        Some(PkgDialect::Nanazip) => {
            "非 Draft ∧ 非 Prerelease ∧ 四段 tag ∧ 精确名 NanaZip_<tag>.msixbundle ∧ sha256 合规"
                .to_string()
        }
        Some(PkgDialect::Translucenttb) => {
            "非 Draft ∧ 非 Prerelease ∧ 年份 tag `YYYY.N`(两段)∧ 精确名 bundle.msixbundle ∧ \
             声明尺寸>0 ∧ sha256 合规"
                .to_string()
        }
        None => format!("{} 未登记包渠道方言闸", spec.id),
    }
}

/// 入列被拒的**人话**原因(闸序与判据单源在方言,这里只翻档位;档案 #2)。
/// 与 [`gate_candidates`] 同一条分派:同一个模块的拒语与候选集出自同一方言,不许错位。
pub fn rejection_note(spec: &Spec, release: &bg_artifact::fetch::Release) -> String {
    match package_dialect(spec) {
        Some(PkgDialect::Nanazip) => match bg_modules::nanazip::stable_candidate(release) {
            // 已合格 = 版本串写法不同(如 tag 带前缀),如实说
            Ok(_) => "该版本已过入列闸,但列表里没有同名条目".to_string(),
            Err(bg_modules::nanazip::Rejection::Draft) => "上游标记为草稿(Draft)".to_string(),
            Err(bg_modules::nanazip::Rejection::Prerelease) => {
                "上游标记为预发布(Prerelease),stable-only 闸出局".to_string()
            }
            Err(bg_modules::nanazip::Rejection::TagShape) => {
                "tag 不是四段版本号(`^\\d+\\.\\d+\\.\\d+\\.\\d+$`)".to_string()
            }
            Err(bg_modules::nanazip::Rejection::MissingAsset) => {
                "缺精确名 `NanaZip_<tag>.msixbundle` 资产(`.xml`/`_Binaries.zip`/`NanaZipPreview_*` 不算)".to_string()
            }
            Err(bg_modules::nanazip::Rejection::Digest) => {
                "GitHub 资产缺合规 sha256 摘要 —— 无摘要不入列(宁缺毋假)".to_string()
            }
        },
        Some(PkgDialect::Translucenttb) => {
            match bg_modules::translucenttb::candidate(release) {
                Ok(_) => "该版本已过入列闸,但列表里没有同名条目".to_string(),
                Err(bg_modules::translucenttb::Rejection::Draft) => {
                    "上游标记为草稿(Draft)".to_string()
                }
                Err(bg_modules::translucenttb::Rejection::Prerelease) => {
                    "上游标记为预发布(Prerelease),stable-only 闸出局".to_string()
                }
                Err(bg_modules::translucenttb::Rejection::TagShape) => {
                    "tag 不是年份两段号(`^\\d{4}\\.\\d+$`,上游 remote.go:49-50)".to_string()
                }
                Err(bg_modules::translucenttb::Rejection::MissingAsset) => {
                    "缺精确名 `bundle.msixbundle` 资产(便携 zip/`.appinstaller`/`winui-*.appx`/`vclibs-*.appx` 不算)".to_string()
                }
                Err(bg_modules::translucenttb::Rejection::ZeroSize) => {
                    "资产声明字节缺失或非正 —— 下载层无从设上限,宁缺毋假".to_string()
                }
                Err(bg_modules::translucenttb::Rejection::Digest) => {
                    "GitHub 资产缺合规 sha256 摘要 —— 无摘要不入列(宁缺毋假)".to_string()
                }
            }
        }
        None => gate_phrase(spec),
    }
}

/// 一次总览要用的包渠道本地事实(两轴 + 话术)。
pub struct Facts {
    /// 已注册版本(0 或 1 条)—— **只有查询成功才可能是空**
    pub installed: Vec<String>,
    /// 查询失败的原话(下发 `installed_error`,与远端通道互不拖累)
    pub installed_error: Option<String>,
    /// 「当前使用版本」:包渠道没有 active 指针,在册版本就是当前版本
    pub current: Option<String>,
    pub status: &'static str,
    /// 三态话术(或查询失败话术)—— 单源在方言,这里只搬运
    pub phrase: String,
    /// 缓存轴版本号清单(引擎复验通过的才在里面)
    pub cached: Vec<String>,
    /// 缓存轴读失败的原话(与注册轴各自失败各自报,不互相顶掉)
    pub cached_error: Option<String>,
}

/// 取两轴事实:注册轴 = 探针(阻塞,起子进程);缓存轴 = 引擎 `list_cached`(阻塞 IO)。
///
/// 两次阻塞都进 `spawn_blocking`:总览是**每次动作后自动重拉**的(见 `sizes` 头注),
/// 把它们压在 async worker 上就是把 tokio 工作线程按住几百毫秒到几秒。
/// 两轴**各自失败各自报**:缓存读不出不影响"已注册"这句话,反之亦然。
pub async fn local_facts(
    spec: &'static Spec,
    versions_root: PathBuf,
    probe: Arc<dyn PackageProbe>,
) -> Facts {
    // proof 说是包渠道却没有 Msix 身份 = spec 写坏了。两轴共用**这一份**身份:
    // 缺就一起缺,不许一轴猜"没装"、另一轴照常报清单(档案 #32:回落 = 假成功)。
    let Some(msix_id) = msix_identity(spec).cloned() else {
        return Facts {
            installed: Vec::new(),
            installed_error: Some("包渠道 spec 缺 Msix 身份,无从查询".to_string()),
            current: None,
            status: STATUS_UNMANAGED,
            phrase: "包身份缺失,无法确认安装状态".to_string(),
            cached: Vec::new(),
            cached_error: None,
        };
    };
    let id = exec_identity(&msix_id);
    let cache_job = tokio::task::spawn_blocking(move || {
        // 缓存根按**本模块 id** 派生(`versions/<id>/packages`)。这里以前写死
        // `nanazip::cache(...)`:第二家包渠道模块(translucenttb,D36)一接进来就会把包
        // 缓存与**写槽**全落进 nanazip 的根下 —— 槽标识就是缓存根(见 `system_packages` 头注),
        // 后果是两家互相挡路、删缓存删到别人家。通用面不许走某一家方言。
        cache_for(spec, &versions_root).and_then(|c| {
            c.list_cached(&msix_id)
                .map(|list| list.into_iter().map(|p| p.version).collect::<Vec<_>>())
                .map_err(|e| e.to_string())
        })
    });
    // 注册轴:同一时刻并发跑(两条 IO 互不依赖,串行就是白等一个子进程)
    let query_job = tokio::task::spawn_blocking(move || probe.query(&id));

    let (registered, cached) = tokio::join!(query_job, cache_job);
    let registered = match registered {
        Ok(r) => r,
        Err(e) => Err(format!("包注册查询任务崩溃:{e}")),
    };
    let (cached, cached_error) = match cached {
        Ok(Ok(v)) => (v, None),
        Ok(Err(e)) => (Vec::new(), Some(format!("安装包缓存读取失败:{e}"))),
        Err(e) => (Vec::new(), Some(format!("安装包缓存任务崩溃:{e}"))),
    };

    match registered {
        Ok(reg) => {
            let st = PackageStatus {
                registered: reg,
                cached: cached.clone(),
            };
            Facts {
                installed: st
                    .registered
                    .as_ref()
                    .map(|r| vec![r.version.clone()])
                    .unwrap_or_default(),
                installed_error: None,
                current: st.registered.as_ref().map(|r| r.version.clone()),
                status: STATUS_UNMANAGED,
                phrase: st.phrase(),
                cached,
                cached_error,
            }
        }
        // **查询失败这一档**:installed 保持空,但 installed_error 与 phrase 都说清是
        // "查不出来",绝不让 UI 把它读成"没装"。前缀"包注册查询失败"是**语义位**:
        // 裸的底层错误串(超时/找不到 powershell)到了界面上就分不清是哪种失败。
        Err(e) => Facts {
            installed: Vec::new(),
            installed_error: Some(format!("包注册查询失败:{e}")),
            current: None,
            status: STATUS_UNMANAGED,
            phrase: format!("无法确认安装状态(包注册查询失败):{e}"),
            cached,
            cached_error,
        },
    }
}

/// 只取"在册版本号"(雷达与唤窗前置用的轻量档)。
///
/// 与 [`local_facts`] 的区别:**不碰缓存轴**。雷达每轮都要问一次"装的是哪版",
/// 顺带做一趟缓存复验(读盘 + 双层核验)就是白烧 IO —— 成本判据与档案 #35 同一条:
/// 常驻/高频路径只读"这一拍真正需要的事实"。
pub async fn registered_version(
    spec: &'static Spec,
    probe: Arc<dyn PackageProbe>,
) -> Result<Option<String>, String> {
    let Some(id) = identity_of(spec) else {
        return Err("包渠道 spec 缺 Msix 身份,无从查询".to_string());
    };
    tokio::task::spawn_blocking(move || probe.query(&id))
        .await
        .map_err(|e| format!("包注册查询任务崩溃:{e}"))?
        .map(|reg| reg.map(|r| r.version))
}

/// 激活:先 query 确认在册,再执行(与 hanxi `nanazip/service.go:188` 同序)。
/// 未在册 → 拒并说明为什么(不"顺手"拉一个 explorer 撞运气)。
pub async fn activate(spec: &'static Spec, probe: Arc<dyn PackageProbe>) -> Reply {
    let Some(id) = identity_of(spec) else {
        return Reply::err("包渠道 spec 缺 Msix 身份,无从激活");
    };
    let precheck_id = id.clone();
    let precheck_probe = probe.clone();
    let precheck = tokio::task::spawn_blocking(move || precheck_probe.query(&precheck_id)).await;
    let registered = match precheck {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => return Reply::err(format!("激活前确认失败:{e}")),
        Err(e) => return Reply::err(format!("激活前确认任务崩溃:{e}")),
    };
    if registered.is_none() {
        return Reply::err(format!(
            "{} 尚未注册进系统,没有可激活的入口(先安装,或在系统里装好后回来刷新)",
            spec.name_cn
        ));
    }
    // AUMID 形状与注入面校验留在方言(单源),装配根只认它给的结果。
    // 校验的身份 = 上面查询用的那一份(`msix_identity`),不另取方言常量(档案 #2)。
    let Some(msix_id) = msix_identity(spec) else {
        return Reply::err("包渠道 spec 缺 Msix 身份,无从激活");
    };
    if let Err(e) = nanazip::activation(msix_id) {
        return Reply::err(format!("激活命令形状不合法:{e}"));
    }
    let activate_id = id.clone();
    let res = tokio::task::spawn_blocking(move || probe.activate(&activate_id)).await;
    match res {
        Ok(Ok(())) => Reply::ok(&serde_json::json!({
            "ok": true,
            "note": format!("已按 AUMID 请求打开 {}(百工不托管该进程,后续状态不追)", spec.name_cn),
        })),
        Ok(Err(e)) => Reply::err(format!("激活失败:{e}")),
        Err(e) => Reply::err(format!("激活任务崩溃:{e}")),
    }
}

/// 这一半步里**不该有**的动作:一律给可分辨的拒语,不返回成功。
/// 文案里点名"哪一半没接",机主才知道不是坏了而是还没做。
pub fn refuse(spec: &Spec, method: &str) -> Reply {
    // **闸**:这句拒语只属于"这条形态根本没有对象"的动词(启动/停止/唤窗)。
    // 装/卸/删缓存/激活 2026-12-06 批 A 已落装配根,走到这里就是分叉漏了一条 ——
    // 宁可当场炸,也不要给屏上一句"还没做"的假事实(档案 #28/#41 同族)。
    debug_assert!(
        !matches!(
            method,
            "安装" | "卸载" | "删除安装包缓存" | "packages.remove_cache" | "激活"
        ),
        "已接线的动词不许走 refuse:method={method:?} module={}",
        spec.id
    );
    Reply::err(format!(
        "{} 是包渠道形态(MSIX):{} 的接线还没做(包渠道零托管进程,启停/唤窗没有对象;\
         已接的是 安装 / 卸载 / 删缓存 / 激活,见 TASKS-NANAZIP.md §8)",
        spec.name_cn, method
    ))
}

// ══════════════════════════════════════════════════════════════════════════
// 包渠道**写面**:装 / 卸 / 删缓存(TASKS-NANAZIP §8.2 第 1、2、4 项;D36 开工)
// ══════════════════════════════════════════════════════════════════════════
//
// 判据全在本节的编排函数里(装后回查、渠道红线、档位话术),**执行**经 [`PackageOps`]
// 接缝落到引擎:缓存事务 = `bg_artifact::packagecache`(lease→commit→plan_install→deploy),
// 系统包操作 = `bg_win32::apppackage`(`install_with` / `uninstall_with`,脚本内含
// 身份精确重查 + 部署前竞态复查询 + 卸后回查)。
//
// 接缝为什么长在"整条写事务"这一层而不是只注入 `Deployer`:离线闸必须能喂**假在册快照**
// (商店版 / 版本不等 / 查询失败 / 恶意全名),而这些事实来自包注册查询 —— 真查询起
// PowerShell 子进程,既造不出故障也开不了玩笑(`PackageProbe` 同一条理由,见模块头注)。
// 生产档 [`SystemPackages`] 因此**只做透传**:一条 if 都不加,判据全在上面这些函数里,
// 所以"闸在离线测试里绿、真机上被绕开"这种形状在这里不成立。

/// 写事务的档位。**刻意没有「删缓存」这一档**:删缓存是独立动作
/// ([`PackageOps::remove_cached`]),接不进事务类型 ⇒ "卸载顺手删缓存"与
/// "删缓存顺手卸载"两条路在类型上都不成立(任务书红线:两个动作,不许互相代做)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteKind {
    Install,
    Uninstall,
}

/// 安全闸的意图档:同一条渠道判据,两种话术(卸 vs 覆写后果不同,不能说混)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelIntent {
    /// Remove-AppxPackage:回收注册
    Unregister,
    /// Add-AppxPackage 顶上在册的那一份
    Overwrite,
}

/// 一次包写事务(持缓存根单槽租约,贯穿 缓存提交 → 部署 / 注销;drop 即释放)。
pub trait PackageWrite: Send {
    /// 把已落盘的上游原包**原样**收进可信缓存(引擎 commit:精确名闸 + 摘要 + 双层核验 +
    /// 原子 rename;不改写、不重打包 —— NanaZip 许可红线 MIT+LGPL+unRAR)。
    fn cache_bundle(
        &mut self,
        source: &Path,
        version: &str,
        size: u64,
        sha256: &str,
    ) -> Result<(), String>;
    /// 部署缓存里那一版(引擎 `plan_install` + `apppackage::install_with`,
    /// 收敛闸 = 租约活着 + 字节未变 + 装后回查版本全等)。
    fn deploy(&mut self, version: &str, allow_downgrade: bool) -> Result<(), String>;
    /// **仅**系统注销(`Remove-AppxPackage`);缓存一字不动。
    /// `package_full_name` 必须取自最近一次快照(脚本按身份精确重查,不匹配即抛)。
    fn unregister(
        &mut self,
        package_full_name: &str,
    ) -> Result<bg_win32::apppackage::UninstallOutcome, String>;
}

/// 包渠道写面的执行接缝(见本节头注的注入理由)。生产档 = [`SystemPackages`]。
pub trait PackageOps: Send + Sync {
    /// 可信缓存根 `versions/<module>/packages/`:「打开目录」与回执说的是**同一个**路径。
    fn cache_root(&self) -> Result<PathBuf, String>;
    /// 包注册快照(含 `signature_kind`)。`Ok(None)` = 未注册;`Err` = 查询失败 ——
    /// 两者语义不同,写面**任何一档 Err 都不许当成"没装"或"可以放心动手"**。
    fn snapshot(&self) -> Result<Option<bg_win32::apppackage::Package>, String>;
    /// 可信缓存版本清单(只读,不占写事务)。
    /// **删缓存**:整目录移除、幂等(`Ok(false)` = 本来就没有那一份)。**绝不碰包注册**。
    fn remove_cached(&self, version: &str) -> Result<bool, String>;
    /// 开一趟写事务(抢缓存根的单槽租约;冲突即 Err,hanxi `service.go:223-234` 口径)。
    fn begin(&self, kind: WriteKind) -> Result<Box<dyn PackageWrite>, String>;
}

/// 包渠道写面的**生产档**:缓存事务 `bg_artifact::packagecache` + 系统包操作
/// `bg_win32::apppackage`。这里**只做透传与映射**(见本节头注),零判据 ——
/// 判据全在上面的编排函数里,所以"离线闸验的是真代码"这件事不被假档顶替。
pub struct SystemPackages {
    spec: &'static Spec,
    versions_root: PathBuf,
}

/// 装配根取生产写面的唯一入口(与 [`system_probe`] 同形:视图无内部状态;单槽租约的
/// **标识是缓存根**,同根重建的视图共用同一把槽,见 `packagecache::Slot::shared_for`)。
pub fn system_packages(spec: &'static Spec, versions_root: PathBuf) -> Arc<dyn PackageOps> {
    Arc::new(SystemPackages {
        spec,
        versions_root,
    })
}

impl SystemPackages {
    fn view(&self) -> Result<PackageCache, String> {
        // 通用面**不走某一家方言**:缓存根按本模块 spec.id 派生(见 `local_facts` 里同一条注释),
        // 形状闸段数与精确名派生按本模块 **asset 形制声明**派生(见 [`cache_for`])。
        cache_for(self.spec, &self.versions_root)
    }
    fn missing_identity() -> String {
        "包渠道 spec 缺 Msix 身份,无从操作包".to_string()
    }
}

impl PackageOps for SystemPackages {
    fn cache_root(&self) -> Result<PathBuf, String> {
        self.view().map(|c| c.root().to_path_buf())
    }

    fn snapshot(&self) -> Result<Option<Package>, String> {
        let Some(id) = identity_of(self.spec) else {
            return Err(Self::missing_identity());
        };
        apppackage::AppPackageChannel::new()
            .query(&id)
            .map_err(|e| e.to_string())
    }

    fn remove_cached(&self, version: &str) -> Result<bool, String> {
        // 引擎自抢 RemoveCache 写槽:任何装/卸在途即拒(hanxi service.go:208-221),
        // 且**只做 RemoveAll**,不会顺带走注册面 —— 红线由这一层的类型边界兜住。
        // 直调 `PackageCache::remove_cached`(原先经 `nanazip::remove_cached` 一层纯转发,
        // 那是"通用面走某一家方言"的第二个点;转发本身零语义,删掉它不改变行为)。
        self.view()?
            .remove_cached(version)
            .map_err(|e| e.to_string())
    }

    fn begin(&self, kind: WriteKind) -> Result<Box<dyn PackageWrite>, String> {
        let Some(identity) = msix_identity(self.spec).cloned() else {
            return Err(Self::missing_identity());
        };
        let cache = self.view()?;
        let op = match kind {
            WriteKind::Install => packagecache::OpKind::Install,
            WriteKind::Uninstall => packagecache::OpKind::Uninstall,
        };
        let lease = cache.lease(op).map_err(|e| e.to_string())?;
        Ok(Box::new(CacheTransaction {
            exec: exec_identity(&identity),
            cache,
            lease,
            identity,
        }))
    }
}

/// 一趟包写事务:持缓存根单槽租约(贯穿 提交→部署 / 提交→注销),drop 即释放。
struct CacheTransaction {
    exec: apppackage::Identity,
    cache: PackageCache,
    lease: packagecache::Lease,
    identity: bg_artifact::spec::PackageIdentity,
}

impl PackageWrite for CacheTransaction {
    fn cache_bundle(
        &mut self,
        source: &Path,
        version: &str,
        size: u64,
        sha256: &str,
    ) -> Result<(), String> {
        let expect = ExpectedAsset {
            size,
            sha256: sha256.to_string(),
        };
        self.cache
            .commit(version, source, &expect, &self.identity, &self.lease)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn deploy(&mut self, version: &str, allow_downgrade: bool) -> Result<(), String> {
        let plan = self
            .cache
            .plan_install(version, &self.identity, allow_downgrade)
            .map_err(|e| e.to_string())?;
        let mut sink = ChannelDeployer {
            exec: self.exec.clone(),
        };
        self.cache
            .deploy(&plan, &self.lease, &mut sink)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn unregister(&mut self, package_full_name: &str) -> Result<UninstallOutcome, String> {
        let mut sink = ChannelUnregister {
            exec: self.exec.clone(),
            full_name: package_full_name.to_string(),
            outcome: None,
        };
        // 引擎档要求活着的 Uninstall 写租约,且**零磁盘动作**(缓存保留)
        self.cache
            .unregister(&self.lease, &mut sink)
            .map_err(|e| e.to_string())?;
        sink.outcome
            .ok_or_else(|| "注销执行体没有回报档位(不应发生)".to_string())
    }
}

/// 把引擎的部署回调接成 `apppackage::install_with`:一次 PS 子进程内完成
/// 「校验 + 部署 + 回查」(冷启纪律),外层再套 `acquire` 的单槽互斥。
struct ChannelDeployer {
    exec: apppackage::Identity,
}

impl packagecache::Deployer for ChannelDeployer {
    fn deploy(&mut self, plan: &InstallPlan) -> bg_artifact::Result<packagecache::DeployReport> {
        let lease = apppackage::acquire(apppackage::Op::Install)
            .map_err(|e| bg_artifact::Error::Tx(apppackage_msg(&e)))?;
        let path = plan.bundle_path.to_string_lossy().into_owned();
        let opts = apppackage::InstallOptions {
            package_path: &path,
            expected: &self.exec,
            expected_version: &plan.expected_version,
            allow_downgrade: plan.allow_downgrade,
        };
        let pkg = apppackage::AppPackageChannel::new()
            .install_with(&lease, &opts)
            .map_err(|e| bg_artifact::Error::Tx(apppackage_msg(&e)))?;
        Ok(packagecache::DeployReport {
            installed_version: pkg.version,
            package_full_name: pkg.package_full_name,
        })
    }
}

/// 把引擎的注销回调接成 `apppackage::uninstall_with`(按快照全名精确重查 + 卸后回查)。
struct ChannelUnregister {
    exec: apppackage::Identity,
    full_name: String,
    outcome: Option<UninstallOutcome>,
}

impl packagecache::Unregister for ChannelUnregister {
    fn unregister(&mut self) -> bg_artifact::Result<()> {
        let lease = apppackage::acquire(apppackage::Op::Uninstall)
            .map_err(|e| bg_artifact::Error::Tx(apppackage_msg(&e)))?;
        let out = apppackage::AppPackageChannel::new()
            .uninstall_with(&lease, &self.exec, &self.full_name)
            .map_err(|e| bg_artifact::Error::Tx(apppackage_msg(&e)))?;
        self.outcome = Some(out);
        Ok(())
    }
}

/// 通道错误 → 人话 + 稳定机器码(`code()` 不随 PowerShell 输出语言漂移)。
/// 回执要点名"是哪一类失败"(占用 / 依赖 / 签名 / 拒绝访问 / 降级 / 身份不符…),
/// 只带 Display 会让 `0x80073D02` 这种可重试档和真失败混成一句。
fn apppackage_msg(e: &apppackage::AppPackageError) -> String {
    format!("{e}(code={})", e.code())
}

/// 身份串里**一个都不该出现**的字符(百工新增,比通道自带校验更严):
/// 引号/反引号会被拼进 PowerShell 字符串与 AUMID;空白会拆词;`\` `/` 是路径分隔,
/// `!` 是 AUMID 分隔符;`<>&;|` 是命令行元字符。通道侧只挡空白与 `*?\r\n`
/// (`validate_identity` / `validate_package_full_name`),这一道补剩下的注入面。
fn hostile(s: &str) -> Option<char> {
    s.chars()
        .find(|c| {
            matches!(
                c,
                '"' | '\'' | '`' | '$' | ';' | '|' | '&' | '<' | '>' | '!' | '\\' | '/'
            )
        })
        .or_else(|| s.chars().find(|c| c.is_whitespace()))
}

/// **包身份注入闸**:spec 里的 Msix 身份四元组必须是"能拼进 AUMID 与脚本"的形状。
/// 两道引擎校验(方言 AUMID 形状 + 通道身份校验)+ 一道装配根超集(引号/空白/路径分隔)。
pub fn guard_identity(id: &bg_artifact::spec::PackageIdentity) -> Result<(), String> {
    // 方言那份判据(AUMID 分隔符唯一性 + app_id 拒 ! \ / 换行)单源在 nanazip,不在这里重抄
    nanazip::activation(id)?;
    for (what, v) in [
        ("包名", &id.package_name),
        ("包族名", &id.package_family),
        ("发布者", &id.publisher),
        ("应用标识", &id.main_app_id),
    ] {
        if let Some(c) = hostile(v) {
            return Err(format!("{what}含非法字符 {c:?}(引号/空白/路径分隔一律拒)"));
        }
    }
    bg_win32::apppackage::validate_identity(&exec_identity(id)).map_err(|e| e.to_string())
}

/// **渠道安全闸(任务书第 5 项,最重要的一条)**:卸 / 覆写之前先看 `SignatureKind`。
///
/// 白名单**只放行 `Developer`**(2026-12-06 真机取证谱,`RealPackageGate`):
/// - `Store` → **拒**。机主机器上的 NanaZip 7.0.1882.0 与 TranslucentTB 2026.4.0.0
///   实测都是商店版,红线:绝不代卸/覆写;话术点名"走微软商店"。
/// - `Developer` → 放行(这才是百工自己 sideload 进去的形状,EarTrumpet 直装实测同值)。
/// - **其它任何值(含 `Pseudo`/`Microsoft`/空/只留空白)→ 一律拒,说"渠道未知"**。
///   不许拿"不是 Store"当放行理由:既然 §9.3/§10 实测系统侧**只有**这一条真判据
///   (`InstallLocation`/PFN/包目录结构全都同形,`winget list` 的 Source 列是假信号,D40
///   明令禁止),读不懂就等于不知道,而"不知道"推不出"不是商店版"(档案 #32 同族)。
pub fn guard_channel(
    pkg: &bg_win32::apppackage::Package,
    intent: ChannelIntent,
) -> Result<(), String> {
    if pkg.is_store_signature() {
        return Err(match intent {
            ChannelIntent::Unregister => format!(
                "这是微软商店装的商店版(SignatureKind=Store),百工不代卸商店版;\
                 要降级或卸载请走微软商店。当前在册:{} {}",
                pkg.name, pkg.version
            ),
            ChannelIntent::Overwrite => format!(
                "目标包当前由微软商店注册(SignatureKind=Store),百工不覆写商店版;\
                 要升级或降级请走微软商店,或先在商店里卸掉再回来装。当前在册:{} {}",
                pkg.name, pkg.version
            ),
        });
    }
    if !pkg.is_sideload_signature() {
        let shown = if pkg.signature_kind_unknown() {
            "读不到(空值)".to_string()
        } else {
            format!("实测值 {:?}", pkg.signature_kind)
        };
        return Err(format!(
            "渠道未知:签名种类{shown},既不是百工直装能产出的 Developer 也不是明确的商店版;\
             为避免误动商店版,本次不执行。当前在册:{} {} —— 要放行请先在微软商店或系统里确认它的来历",
            pkg.name, pkg.version
        ));
    }
    Ok(())
}

/// 「已装」这一位的取值口径(泵/UI 读它,**不是**读"动作有没有成功"):
/// 只有回查拿到与目标全等的版本才许 `installed`。
fn install_state(snap: Option<&bg_win32::apppackage::Package>, want: &str) -> &'static str {
    match snap {
        None => "not-installed",
        // 形制归一对账(两段发布号 vs 四段包注册值);**不是**前缀匹配
        Some(p) if version_matches(&p.version, want) => "installed",
        Some(_) => "registered-other",
    }
}

/// 安装链的失败回执(**档位必须可分辨**:`stage` 说停在哪一段,`install_state` 说
/// "已装"该怎么标,三者不许混成一个"失败")。
///
/// `cached` 三档,不给猜值:
/// - `None` = 这次动作**没走到缓存层**(身份/查询/渠道/租约档)——缓存里有没有那一份,
///   本次无从确证,就不写;
/// - `Some(false)` = 走过提交但**没收进去**;
/// - `Some(true)` = 已收进可信缓存(哪怕部署失败)——「已缓存但未部署」这一档的证据。
fn install_fail(
    stage: &str,
    version: &str,
    cached: Option<bool>,
    state: &str,
    cache_root: Option<PathBuf>,
    message: String,
) -> Reply {
    Reply(serde_json::json!({
        "error": message,
        "ok": false,
        "stage": stage,
        "version": version,
        "deployed": false,
        "cached": cached,
        "install_state": state,
        "cache_root": cache_root.map(|p| p.to_string_lossy().into_owned()),
        "message": message,
    }))
}

/// `cached` 三档的别名(裸 `None`/`Some(true)` 在调用点上读不出意思,见 [`install_fail`])。
const CACHE_UNKNOWN: Option<bool> = None;
const CACHE_ABSENT: Option<bool> = Some(false);
const CACHE_HELD: Option<bool> = Some(true);

/// 缓存根尽力取(回执要点名路径;取不到就留 null,不编一个假路径)。
pub fn cache_root_of(ops: &dyn PackageOps) -> Option<PathBuf> {
    ops.cache_root().ok()
}

/// 失败回执补两条**在册真值**:泵要把"已装"位指到系统真读到的那一版,
/// 而不是拿目标版本号填空(那是冒领)或干脆留空(那是"不知道"被读成"没装")。
fn with_registered(mut reply: Reply, pkg: &Option<Package>) -> Reply {
    if let Some(p) = pkg {
        reply.0["registered_version"] = serde_json::json!(p.version);
        reply.0["registered_full_name"] = serde_json::json!(p.package_full_name);
    }
    reply
}

/// 「目标版本已在册」档的回执:受理闸命中就**不必下载、不必部署**,但"已装"这句话成立
/// (它由在册快照给出,不是由"我做了什么"给出)。`cached` 给 `CACHE_UNKNOWN`:
/// 这一档本次没往缓存里写任何东西,那一份在不在盘上无从确证。
pub fn already_installed_reply(
    spec: &Spec,
    root: &Option<PathBuf>,
    version: &str,
    package_full_name: &str,
) -> Reply {
    install_success(
        spec,
        root,
        version,
        false,
        CACHE_UNKNOWN,
        Some(package_full_name),
    )
}

/// 部署**受理前**的双闸(TASKS-NANAZIP §4.6:受理时 + 部署前复查询,这里是每一道)。
///
/// `Err(Reply)` = 不许继续(已带屏上话术);`Ok(Preflight::Already)` = 目标版本已在册,
/// 不必下载也不必部署;`Ok(Preflight::Proceed)` = 可以走缓存→部署链。
///
/// 降级档:`Gap::Downgrade` 一律拒 —— 降级需要机主**显式**意志(`allow_downgrade`),
/// 而命令面 `HostedCommand::Install` 里没这一位,UI 也还没给确认框;没有意志就代猜
/// "用户想降级",正是 hanxi 那条 `-ForceUpdateFromAnyVersion` 双闸要防的事。
#[derive(Debug)]
pub enum Preflight {
    Proceed,
    /// 目标版本已在册:带着**回执要说的那两条事实**(版本 + PackageFullName),
    /// 而不是整包快照 —— 免得调用方再花一次 ~1.8s 冷启去问同一件事(`large_enum_variant`)。
    Already {
        version: String,
        package_full_name: String,
    },
}

pub fn preflight_install(
    spec: &Spec,
    ops: &dyn PackageOps,
    version: &str,
) -> Result<Preflight, Reply> {
    let root = cache_root_of(ops);
    let Some(id) = msix_identity(spec) else {
        return Err(install_fail(
            "identity",
            version,
            None,
            "unconfirmed",
            root,
            format!("{} 是包渠道形态但 spec 缺 Msix 身份,无从安装", spec.name_cn),
        ));
    };
    if let Err(e) = guard_identity(id) {
        return Err(install_fail(
            "identity",
            version,
            CACHE_UNKNOWN,
            "unconfirmed",
            root,
            format!("包身份不合法(注入面闸):{e}"),
        ));
    }
    // 版本形状:引擎 commit 也会查,装配根先查一次,拒语就能落在"版本"而不是"缓存"档。
    // 段数按 **spec 形制**取(第一家四段、第二家两段),不是写死的四段。
    if let Err(e) = check_shape(spec, version) {
        return Err(install_fail(
            "version-shape",
            version,
            CACHE_UNKNOWN,
            "unconfirmed",
            root,
            format!("目标版本不合法,拼不进缓存目录名:{e}"),
        ));
    }
    let snap = match ops.snapshot() {
        Ok(s) => s,
        Err(e) => {
            return Err(install_fail(
                "query",
                version,
                CACHE_UNKNOWN,
                "unconfirmed",
                root,
                format!("部署前无法确认包注册状态:{e};不知道在册的是哪版、是不是商店版就不动手"),
            ))
        }
    };
    if let Some(pkg) = &snap {
        if let Err(msg) = guard_channel(pkg, ChannelIntent::Overwrite) {
            return Err(with_registered(
                install_fail(
                    "channel",
                    version,
                    CACHE_UNKNOWN,
                    install_state(Some(pkg), version),
                    root,
                    msg,
                ),
                &snap,
            ));
        }
    }
    let status = PackageStatus {
        registered: snap.as_ref().map(|p| registration_of(p.clone())),
        cached: Vec::new(),
    };
    if let Some(pkg) = &snap {
        if version_matches(&pkg.version, version) {
            return Ok(Preflight::Already {
                version: pkg.version.clone(),
                package_full_name: pkg.package_full_name.clone(),
            });
        }
        if status.gap(version) == Gap::Downgrade {
            return Err(with_registered(
                install_fail(
                    "downgrade",
                    version,
                    CACHE_UNKNOWN,
                    install_state(Some(pkg), version),
                    root,
                    format!(
                        "{} 目标版本 {version} 低于在册的 {},属降级:降级要机主显式确认\
                         (-ForceUpdateFromAnyVersion),命令面没有这一位就不代猜",
                        spec.name_cn, pkg.version
                    ),
                ),
                &snap,
            ));
        }
    }
    Ok(Preflight::Proceed)
}

/// **安装编排**:缓存提交 → 部署 → 装后回查包注册。零网络(原包必须已落盘)、
/// 零 PowerShell 直调(全经 `ops`),所以离线闸能把每一条出口钉住。
///
/// `source` 是装配根下好的上游 `.msixbundle`(文件名必须是 `NanaZip_<ver>.msixbundle`,
/// 引擎的精确名闸读它),`size`/`sha256` 是 GitHub 声明值(缓存层**再核一遍**)。
///
/// 档位(逐条对应屏上话术,不合并):
/// - `cache`  包没收进缓存 → 系统未动、什么都没变;
/// - `deploy` / `cancel-after-cache` 包在缓存里但**没部署进系统** → 明说「已缓存但未部署」;
/// - `verify` 部署命令跑完了但回查不认 → **绝不报已装**(回查失败 = `unconfirmed`,
///   回查到别的版本 = `registered-other`,回查不到 = `not-installed`,三种话术各不相同)。
///
/// `gate` 由调用方在**下载之前**跑 [`preflight_install`] 得到(§4.6 双闸的受理道),
/// 本函数内部**再跑一次**作为部署前竞态复查询:下载期间商店可能已自动升级、外部可能已
/// 抢先装上,渠道红线必须在真要改系统状态那一刻重验。代价如实写下:多一次 PS 冷启
/// (~1.8s,`TROUBLESHOOTING.md:475` 的口径),这是任务书点名的闸,省不掉。
pub fn install_from_bundle(
    spec: &Spec,
    ops: &dyn PackageOps,
    version: &str,
    source: &Path,
    size: u64,
    sha256: &str,
    cancel: &bg_artifact::Cancel,
) -> Reply {
    let gate = match preflight_install(spec, ops, version) {
        Ok(g) => g,
        Err(r) => return r,
    };
    let root = cache_root_of(ops);
    if let Preflight::Already {
        version: hit,
        package_full_name,
    } = &gate
    {
        return already_installed_reply(spec, &root, hit, package_full_name);
    }
    if cancel.is_cancelled() {
        return install_fail(
            "cancel",
            version,
            CACHE_UNKNOWN,
            "unconfirmed",
            root,
            format!("{}安装 {version}:已取消,未写入缓存也未部署", spec.name_cn),
        );
    }
    let mut tx = match ops.begin(WriteKind::Install) {
        Ok(t) => t,
        Err(e) => {
            return install_fail(
                "lease",
                version,
                CACHE_UNKNOWN,
                "unconfirmed",
                root,
                format!("取包操作租约失败(同模块另有包操作在途?):{e}"),
            )
        }
    };
    if let Err(e) = tx.cache_bundle(source, version, size, sha256) {
        return install_fail(
            "cache",
            version,
            CACHE_ABSENT,
            "unconfirmed",
            root,
            format!("安装包未能收进可信缓存:{e};系统包注册未改动"),
        );
    }
    // 到这里"缓存成功"已经成立 —— 它是**独立的一档**,绝不写成"已装"。
    if cancel.is_cancelled() {
        return install_fail(
            "cancel",
            version,
            CACHE_HELD,
            "cached",
            root.clone(),
            format!(
                "{}安装 {version} 已取消:安装包已缓存但未部署{}。系统注册未改动,\
                 缓存保留,下次安装不必重下",
                spec.name_cn,
                root.map(|p| format!("(缓存在 {})", p.display()))
                    .unwrap_or_default()
            ),
        );
    }
    if let Err(e) = tx.deploy(version, false) {
        return install_fail(
            "deploy",
            version,
            CACHE_HELD,
            "cached",
            root.clone(),
            format!(
                "部署失败:安装包已缓存但未部署进系统:{e}。缓存保留{},可直接重试安装,不必重下",
                root.map(|p| format!("({})", p.display()))
                    .unwrap_or_default()
            ),
        );
    }
    // **装后回查包注册**(§4.3 唯一可靠信号;引擎在 deploy 里已经回查过一次,
    // 装配根再独立读一次注册轴 —— 回执上那句"已装"必须由这一读给出,而不是由
    // "命令返回 0"给出。档案 #32:不许把 Ok 一律当成功)
    let back = ops.snapshot();
    let snap = match back {
        Ok(s) => s,
        Err(e) => {
            return install_fail(
                "verify",
                version,
                CACHE_HELD,
                "unconfirmed",
                root,
                format!(
                    "部署命令已执行完,但装后回查包注册失败:{e};无法确认 {version} 是否装上,\
                     不按成功记账(缓存已保留)"
                ),
            )
        }
    };
    let state = install_state(snap.as_ref(), version);
    if state != "installed" {
        let got = snap.as_ref().map(|p| p.version.clone());
        return with_registered(
            install_fail(
                "verify",
                version,
                CACHE_HELD,
                state,
                root,
                match &got {
                    None => format!(
                        "部署命令已执行完,但装后回查没有发现 {} 的任何注册:不算安装成功\
                     (安装包缓存已保留)",
                        spec.name_cn
                    ),
                    Some(v) => format!(
                    "部署命令已执行完,但装后回查 {name} 在册版本是 {v},与目标 {version} 不全等:\
                     按失败收敛,不报已装(缓存已保留)",
                    name = spec.name_cn
                ),
                },
            ),
            &snap,
        );
    }
    install_success(
        spec,
        &root,
        version,
        true,
        CACHE_HELD,
        snap.as_ref().map(|p| p.package_full_name.as_str()),
    )
}

/// 安装成功回执。`deployed=false` 的那一档(目标版本本来就在册)要说清"没新部署",
/// 但 `install_state` 仍是 `installed` —— 已装是注册轴的事实,与这次有没有动手无关。
/// `cached` 用 `Option`:**没提交过就不要谎称缓存在**(只有本次真的走过 commit 才给 true)。
fn install_success(
    spec: &Spec,
    root: &Option<PathBuf>,
    version: &str,
    deployed: bool,
    cached: Option<bool>,
    full_name: Option<&str>,
) -> Reply {
    let full_name = full_name.map(str::to_string);
    let kept = match root {
        Some(p) => format!("安装包缓存保留在 {}", p.display()),
        None => "安装包缓存保留(这次没读到缓存根路径)".to_string(),
    };
    let message = if deployed {
        format!(
            "已安装 {} {version}(装后回查包注册版本全等);{kept}。百工不托管该进程",
            spec.name_cn
        )
    } else {
        let cache_tail = match cached {
            Some(true) => kept,
            // 这一档本次没往缓存写任何东西 —— 不知道就不说"保留在何处"
            _ => "本次未写入缓存(那一份在不在盘上以刷新后的缓存轴为准)".to_string(),
        };
        format!(
            "{} {version} 已在册,无需部署(装前回查就命中同一版本);{cache_tail}",
            spec.name_cn
        )
    };
    Reply(serde_json::json!({
        "ok": true,
        "installed": version,
        "version": version,
        "deployed": deployed,
        "cached": cached,
        "install_state": "installed",
        "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "package_full_name": full_name,
        "message": message,
    }))
}

/// **卸载编排**:回查快照 → 渠道红线 → 仅注销注册 → 回查确认回收。
///
/// 缓存**默认保留**(hanxi `service.go:166,348`:「卸载当前用户的 NanaZip 注册
/// (不动本地安装包缓存)」),回执必须点名缓存路径 —— 机主看到的那句话要说清
/// "还剩一份包在盘上,想清它要另按删缓存"。
///
/// `want_version` 是命令带进来的宾语:与在册版本不符就**拒**(不许"顺手"把另一个版本卸了;
/// 无宾语同样拒 —— 与泵侧 `remove_cache` 空参数不投是同一条纪律)。
pub fn uninstall(spec: &Spec, ops: &dyn PackageOps, want_version: &str) -> Reply {
    let root = cache_root_of(ops);
    let want = want_version.trim();
    if want.is_empty() {
        return uninstall_fail(
            "version",
            want_version,
            "untouched",
            root,
            format!(
                "{} 卸载必须指名版本(卸哪一版?)—— 不给宾语就不卸,更不会替你挑一版去卸",
                spec.name_cn
            ),
        );
    }
    let Some(id) = msix_identity(spec) else {
        return uninstall_fail(
            "identity",
            want,
            "untouched",
            root,
            format!("{} 是包渠道形态但 spec 缺 Msix 身份,无从卸载", spec.name_cn),
        );
    };
    if let Err(e) = guard_identity(id) {
        return uninstall_fail(
            "identity",
            want,
            "untouched",
            root,
            format!("包身份不合法(注入面闸):{e}"),
        );
    }
    let snap = match ops.snapshot() {
        Ok(s) => s,
        Err(e) => {
            return uninstall_fail(
                "query",
                want,
                "unconfirmed",
                root,
                format!(
                    "卸载前无法确认包注册状态:{e};不知道在册版本与签名种类就不动手\
                     (商店版误卸不可回滚)"
                ),
            )
        }
    };
    let Some(pkg) = &snap else {
        // 未注册:没有可回收的东西。幂等档**不是**"卸载成功",话术要说不曾动过。
        let tail = root
            .as_ref()
            .map(|p| format!(",仍在 {}", p.display()))
            .unwrap_or_default();
        return uninstall_fail(
            "not-registered",
            want,
            "already-absent",
            root,
            format!(
                "{} {want} 本来就没有注册(无需卸载);缓存未动{}",
                spec.name_cn, tail
            ),
        );
    };
    // ── 安全闸:Store / 渠道未知一律拒手 ──
    if let Err(msg) = guard_channel(pkg, ChannelIntent::Unregister) {
        return uninstall_fail("channel", want, "untouched", root, msg);
    }
    if !version_matches(&pkg.version, want) {
        return with_registered(
            uninstall_fail(
                "version",
                want,
                "untouched",
                root,
                format!(
                    "{} 要卸的是 {want},但在册的是 {} —— 不代卸别的版本(在版本表那一行上按)",
                    spec.name_cn, pkg.version
                ),
            ),
            &snap,
        );
    }
    // 全名防注入:通道侧 `uninstall_with` 也会查,装配根先查 ⇒ 假部署器也绕不过这一道
    if let Err(e) = bg_win32::apppackage::validate_package_full_name(&pkg.package_full_name) {
        return uninstall_fail(
            "identity",
            want,
            "untouched",
            root,
            format!("在册包全名不合形,拒绝据此卸载:{e}"),
        );
    }
    if let Some(c) = hostile(&pkg.package_full_name) {
        return uninstall_fail(
            "identity",
            want,
            "untouched",
            root,
            format!("在册包全名含非法字符 {c:?},拒绝据此卸载(注入面)"),
        );
    }
    let mut tx = match ops.begin(WriteKind::Uninstall) {
        Ok(t) => t,
        Err(e) => {
            return uninstall_fail(
                "lease",
                want,
                "untouched",
                root,
                format!("取包操作租约失败(另有包操作在途?):{e}"),
            )
        }
    };
    let outcome = match tx.unregister(&pkg.package_full_name) {
        Ok(o) => o,
        Err(e) => {
            return uninstall_fail(
                "unregister",
                want,
                "untouched",
                root,
                format!("卸载失败:{e};包注册未回收,缓存也未动"),
            )
        }
    };
    // 回查确认回收(引擎脚本内已含「回查仍在册即失败」,这里是装配根第二读)
    let back = match ops.snapshot() {
        Ok(s) => s,
        Err(e) => {
            return uninstall_fail(
                "verify",
                want,
                "unconfirmed",
                root,
                format!(
                    "注销命令已执行完,但回查包注册失败:{e};无法确认是否真的卸掉了,\
                     不按成功记账(缓存未动)"
                ),
            )
        }
    };
    if let Some(still) = &back {
        return uninstall_fail(
            "verify",
            want,
            "untouched",
            root,
            format!(
                "注销命令返回完成,但回查仍在册({}),不算卸载成功;缓存未动",
                still.version
            ),
        );
    }
    let already = outcome == UninstallOutcome::AlreadyUninstalled;
    let kept = match &root {
        Some(p) => format!("安装包缓存仍保留在 {}", p.display()),
        // 路径读不到也要把"缓存没动"这句说圆,不许留一个空书名号
        None => "安装包缓存仍保留(这次没读到缓存根路径)".to_string(),
    };
    Reply(serde_json::json!({
        "ok": true,
        "uninstalled": want,
        "version": want,
        "already_absent": already,
        "registration": if already { "already-absent" } else { "removed" },
        // 红线:卸载只回收注册,缓存保留(删缓存是另一个动作)
        "cache_kept": true,
        "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "install_state": "not-installed",
        "message": format!(
            "已从当前用户卸载 {} {want}(回查确认注册已回收);{kept}\
             ——「删缓存」是另一个动作,不删也不影响这次卸载",
            spec.name_cn
        ),
    }))
}

fn uninstall_fail(
    stage: &str,
    version: &str,
    registration: &str,
    cache_root: Option<PathBuf>,
    message: String,
) -> Reply {
    Reply(serde_json::json!({
        "error": message,
        "ok": false,
        "stage": stage,
        "version": version,
        "registration": registration,
        // 卸载失败同样不许顺手删缓存:缓存位与成功档同形
        "cache_kept": true,
        "cache_root": cache_root.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "message": message,
    }))
}

/// **删缓存编排**(第四个动词 `HostedCommand::RemoveCache` / 动作 `packages.remove_cache`)。
///
/// 只删 `versions/<module>/packages/<version>/` 那一份原包:整目录移除、幂等。
/// 红线两条都在这里:
/// 1. **必须指名版本** —— 空串/不合形一律拒,绝不"删全部"(猜宾语 = 假成功同族);
/// 2. **绝不碰包注册** —— 本函数不调 `unregister`,回执也明说"注册未受影响"。
pub fn remove_cache(spec: &Spec, ops: &dyn PackageOps, version: &str) -> Reply {
    let root = cache_root_of(ops);
    let want = version.trim();
    // 三条失败档与成功档都带 `error` + `message` 同文(与 install_fail/uninstall_fail 同形:
    // 泵按 `error` 判失败、按 `message` 上屏,少一处就会有一处显示空)
    if want.is_empty() {
        let msg = format!(
            "{} 删除安装包缓存必须指名版本(删哪一份?)—— 不给宾语就不删,\
             更不会替你清空整个缓存根",
            spec.name_cn
        );
        return Reply(serde_json::json!({
            "error": msg,
            "message": msg,
            "ok": false,
            "stage": "version",
            "cache_removed": false,
            "registration": "untouched",
            "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
        }));
    }
    // 版本段形状闸:引擎 remove_cached 内部同款,装配根先查 ⇒ 带路径分隔的串直接落在
    // "版本不合形"档,而不是落到目录操作上
    if let Err(e) = check_shape(spec, want) {
        let segs =
            pkg_shape(spec).map_or_else(String::new, |s| msix::segments_word(s.tag_segments));
        let msg = format!(
            "{} 版本 {want} 不合形(缓存目录段要求{segs}纯数字),拒绝删缓存:{e}",
            spec.name_cn
        );
        return Reply(serde_json::json!({
            "error": msg,
            "message": msg,
            "ok": false,
            "stage": "version-shape",
            "cache_removed": false,
            "registration": "untouched",
            "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
        }));
    }
    let removed = match ops.remove_cached(want) {
        Ok(r) => r,
        Err(e) => {
            let msg = format!(
                "{} 删除 {want} 的安装包缓存失败:{e};包注册未受任何影响",
                spec.name_cn
            );
            return Reply(serde_json::json!({
                "error": msg,
                "message": msg,
                "ok": false,
                "stage": "cache",
                "version": want,
                "cache_removed": false,
                "registration": "untouched",
                "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
            }));
        }
    };
    if !removed {
        return Reply(serde_json::json!({
            "ok": true,
            "cache_removed": false,
            "already_absent": true,
            "registration": "untouched",
            "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "version": want,
            "message": format!(
                "{} 缓存里没有 {want} 那一份安装包(本来就没有,什么都没删);\
                 包注册未受影响 —— 要卸掉系统里的那份请另按「卸载」",
                spec.name_cn
            ),
        }));
    }
    Reply(serde_json::json!({
        "ok": true,
        "cache_removed": true,
        "already_absent": false,
        "registration": "untouched",
        "cache_root": root.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "version": want,
        "message": format!(
            "已删除 {} {want} 的安装包缓存{};系统里的包注册**未受任何影响**\
             ——卸载是另一个动作(要回收注册请另按「卸载」)",
            spec.name_cn,
            root.as_ref()
                .map(|p| format!("({})", p.display()))
                .unwrap_or_default()
        ),
    }))
}

/// 「打开目录」在包渠道上指哪儿 = **缓存根**,不是落位目录(包渠道零落位目录:
/// 部署面在 `C:\Program Files\WindowsApps`,那是机主/系统的地盘,红线只读)。
///
/// 外壳调用可注入([`DirReveal`]):与 `reveal_dir` 同一条纪律 —— **不得拿不存在的目录
/// 撞 explorer**,而这条判据要能在离线测试里验到,就不能把 `open_path` 写死在里面。
pub trait DirReveal: Send + Sync {
    fn open(&self, dir: &Path) -> Result<(), String>;
}

/// 生产档:`bg_win32::shell::open_path`。
pub struct SystemReveal;

impl DirReveal for SystemReveal {
    fn open(&self, dir: &Path) -> Result<(), String> {
        bg_win32::shell::open_path(dir).map_err(|e| e.to_string())
    }
}

pub fn system_reveal() -> &'static dyn DirReveal {
    &SystemReveal
}

/// 包渠道的「打开目录」执行体(只开缓存根;目录不存在就如实说没缓存,不撞 explorer)。
pub fn open_cache_dir(ops: &dyn PackageOps, reveal: &dyn DirReveal) -> Reply {
    let Some(dir) = ops.cache_root().ok() else {
        return Reply::err("未能定位安装包缓存根(缓存视图建不起来)");
    };
    if !dir.is_dir() {
        return Reply::err(format!(
            "安装包缓存目录不存在:{}(还没下载过上游安装包)",
            dir.display()
        ));
    }
    match reveal.open(&dir) {
        Ok(()) => Reply::ok(&serde_json::json!({
            "ok": true,
            "dir": dir.to_string_lossy(),
            // 与 reveal_dir 同一条纪律:已请求 ≠ 窗口出现(百工没有证据)
            "confirmed": false,
            "message": format!("已请求打开安装包缓存目录 {dir:?}(无法确认窗口出现)"),
        })),
        Err(e) => Reply::err(format!("打开安装包缓存目录失败:{e}")),
    }
}

/// `set_active` 在包渠道上必须**拒绝**:这条形态的"当前使用版本"真相 = 包注册
/// (`InstalledProof::PackageRegistration`),不是 `active.txt` 指针。写那个文件
/// 只会让账本与系统各说各话 —— 指针换了,Windows 在册的还是原来那一版。
pub fn refuse_set_active(spec: &Spec) -> Reply {
    Reply::err(format!(
        "{} 是包渠道形态(MSIX):没有「设为使用版本」这一说 —— 当前版本由包注册决定,\
         百工不维护目录指针。要换版本请在版本表上对目标版本按「安装」(部署前会走降级确认),\
         或先「卸载」再装另一版",
        spec.name_cn
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 判据本身:Msix+PackageRegistration 为真,解包形态为假。
    #[test]
    fn channel_test_reads_spec_not_id_list() {
        assert!(is_package_channel(nanazip::spec()));
        assert!(!is_package_channel(bg_modules::airsnip::spec()));
        assert!(identity_of(nanazip::spec()).is_some());
        assert!(identity_of(bg_modules::airsnip::spec()).is_none());
    }
}
