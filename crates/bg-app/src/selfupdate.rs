//! selfupdate —— 百工**自身**的版本可见面与"有没有新版"自检(C14)。
//!
//! 与托管侧 [`crate::radar`] 的分工:radar 管**被托管模块**的红点(要账本、要落盘、
//! 要订阅);这一件只管百工自己,没有账本 —— 结论是一次查询的回执,不点亮常驻状态位。
//!
//! 四条红线(档案 #17/#18 的病:收下摘要不校验、把"无从判定"说成"已是最新"):
//! 1. **不可判 ≠ 已是最新**。[`Status`] 分六档,`Unreachable` / `EmptyRelease` /
//!    `Indeterminate` / `UpdateNoAsset` 四档都**不许**折算成"已是最新";
//!    [`Report::has_update`] 因此是 `Option<bool>`(`null` = 真不知道),不是 `bool`。
//! 2. **不另写 HTTP**。取列表走托管侧同一条链 [`bg_artifact::fetch::releases`]
//!    (镜像回退、TTL 缓存、UA、解析全复用),列表闸走 [`bg_artifact::fetch::gate_releases`],
//!    比较核走 [`bg_artifact::versioncmp::Version`],Release 页链接走
//!    [`bg_artifact::releaseinfo::release_url`]。这里只加"档位的语义"。
//! 3. **仓库地址不硬编第二份**:[`SELF_REPO`] 是 (owner, name) 的唯一出处,
//!    API 源与网页链接都从它派生(与 D26 的 `repo_url` 单源同纪律)。
//! 4. **"这是我们自己的包"只有一条形制**:[`SELF_ASSET_TMPL`] / [`SELF_TAG_TMPL`] 是资产名
//!    与 tag 名的唯一出处([`is_self_asset`] / [`self_tag`] 由它派生)。一条 Release 挂了
//!    十个资产而没有一个逐字对上形制,结论是"有新版但没有可装的自身包"
//!    ([`Status::UpdateNoAsset`]),**绝不"挑第一个下"** —— 挑错包比不下包更危险(档案 #25
//!    同族:把"看着像"当成"是")。机主要换形制只改那一行常量,判据与文案自动跟上。

use serde::Serialize;

use bg_artifact::fetch::{gate_releases, releases, Asset, Release};
use bg_artifact::releaseinfo::release_url;
use bg_artifact::spec::{Source, Spec};
use bg_artifact::versioncmp::Version;

/// 自身发布仓的**唯一**出处 `(owner, name)`。
///
/// 百工不是注册表里的模块,没有 `Spec::repo_url` 可借,这条常量就是它的那一份:
/// [`bg_artifact::fetch`] 的 `Source::Github` 与 [`repo_page`] / Release 页链接全部由它派生,
/// 别处再出现一个仓库字面量即违反单源(判据:`grep -rn "han-xi-ya/baigong" crates` 只该命中
/// 本节评论,代码里只有 [`SELF_REPO`] 的 owner/name 二元组;托管侧 airsnip 的
/// `bd-dxg/airsnip` 是另一家仓库,不在本条约束内)。
///
/// **未决(需机主核对)**:本机 `git remote -v` 为空、文档未写发布仓(实测 2026-12-05),
/// 值按同族品牌推定。要改只改这一行,链上其余各处自动跟上。
/// 发布仓 owner/name。**2026-12-05 机主给定**(DECISIONS D49):`han-xi-ya/baigong`。
/// 此前这里是推定值 `bd-dxg/baigong`,自检实测恒落 `unreachable`(仓不存在)—— 已作废。
pub const SELF_REPO: (&str, &str) = ("han-xi-ya", "baigong");

/// 当前版本(单源 = `Cargo.toml [workspace.package] version`,经 [`bg_kernel::VERSION`] 投影)。
pub fn current_version() -> &'static str {
    bg_kernel::VERSION
}

/// 仓库页 —— 由 [`SELF_REPO`] 派生,不是第二个真相源。
/// host 字面量与 `releaseinfo::release_url` 的模板(`releaseinfo.rs:540`)同形。
pub fn repo_page() -> String {
    format!("https://github.com/{}/{}", SELF_REPO.0, SELF_REPO.1)
}

// ============================================================ 发布形制单源(红线 4)

/// 形制模板里代表版本号的那个占位符。两条模板共用这一个记号,别处不许再写第二个。
pub const VERSION_SLOT: &str = "{version}";

/// 自身发布包**资产名的唯一形制**。机主要换形制**只改这一行**:判据([`is_self_asset`])、
/// 回执话术、以及 `cargo xtask release --check` 的对照表全部从它派生
/// (xtask 按 crate 依赖方向闸门不许 use 产品 crate,它逐字读本常量的字面量,
/// 见 `xtask/src/release.rs::load_faces` —— 那仍是同一处真相的读取,不是第二份抄写)。
///
/// 语义:`{version}` 处填**那条 Release 自己的版本号**(GitHub tag 剥 `v` 后的归一化形态,
/// 与 [`bg_artifact::fetch::Release::version`] 同值),逐字对撞,不做大小写宽容、
/// 不认"看着像"的别名(`baigong-1.0.0-win-x64.zip` 在当前形制下就是**不命中**)。
/// 为什么是这个形状:发布动作是机主手工 `gh release create` 或网页上传,名字里带版本号
/// 才能让"这个包是 1.2.3"由资产名自证,而不是靠"它是那条 Release 里唯一的 zip"去猜。
pub const SELF_ASSET_TMPL: &str = "baigong-{version}.zip";

/// 自身发布 **tag 名的唯一形制**(`v<版本>`)。发布侧照它打 tag,检查侧照它认 tag:
/// [`release_page`] 的回验、`cargo xtask release --check` 的"tag 名与版本一致"都由它派生。
/// 注意 [`bg_artifact::fetch::Release::tag_had_v`] 与 `releaseinfo::release_url` 认定的
/// 就是"前导 `v` 剥掉即版本号"这一形态,换形制要连着核对那两处(它们在被禁改的 bg-artifact)。
pub const SELF_TAG_TMPL: &str = "v{version}";

/// 模板实例化:把 [`VERSION_SLOT`] 换成版本串。模板不含占位符 → 原样返回
/// (那种定长形制如 `baigong-latest.zip` 意味着名字不携带版本,`self_asset_version` 恒 None)。
pub fn render_tmpl(tmpl: &str, version: &str) -> String {
    tmpl.replace(VERSION_SLOT, version)
}

/// 某个版本该用的资产名(消费方从这里派生,不许自己拼字面量)。
pub fn self_asset_name(version: &str) -> String {
    render_tmpl(SELF_ASSET_TMPL, version)
}

/// 某个版本该打的 tag(同上,单源派生)。
pub fn self_tag(version: &str) -> String {
    render_tmpl(SELF_TAG_TMPL, version)
}

/// 从 tag 原值抠出版本号([`self_tag`] 的反函数):不符合形制 → None,不猜。
pub fn tag_version(tag: &str) -> Option<&str> {
    split_slot(SELF_TAG_TMPL).and_then(|(head, tail)| slot_core(tag, head, tail))
}

/// 这个资产名**是不是**百工自己的包:逐字对形制 + 名字里的版本号必须等于该 Release 的版本。
/// 大小写不同(`Baigong-9.9.9.zip`)、直传裸 exe(`baigong.exe`)、形制不对(`.msi`)、
/// 版本对不上(`baigong-1.0.0.zip` 挂在 tag v2.0.0 下)一律 false。
pub fn is_self_asset(name: &str, version: &str) -> bool {
    match split_slot(SELF_ASSET_TMPL) {
        // 名字里带版本的形制:名字自称的版本必须逐字等于这条 Release 的版本
        Some((head, tail)) => slot_core(name, head, tail).is_some_and(|v| v == version),
        // 定长形制:逐字相等即可(版本不参与名字,由 Release 自己说话)
        None => name == SELF_ASSET_TMPL,
    }
}

/// 一条 Release 的资产里被形制认下的那一个(取第一个命中的;没有命中 → None)。
pub fn pick_self_asset<'a>(assets: &'a [Asset], version: &str) -> Option<&'a Asset> {
    assets.iter().find(|a| is_self_asset(&a.name, version))
}

/// 资产名自称的版本号(与 [`tag_version`] 对称;不符合形制 → None)。
pub fn self_asset_version(name: &str) -> Option<&str> {
    split_slot(SELF_ASSET_TMPL).and_then(|(head, tail)| slot_core(name, head, tail))
}

/// 把模板切成 (前缀, 后缀);不含占位符 → None。
fn split_slot(tmpl: &str) -> Option<(&str, &str)> {
    tmpl.split_once(VERSION_SLOT)
}

/// 前后缀逐字对撞后取中段;对不上或中段为空(`baigong-.zip`)一律 None。
fn slot_core<'a>(s: &'a str, head: &str, tail: &str) -> Option<&'a str> {
    let mid = s.strip_prefix(head)?.strip_suffix(tail)?;
    (!mid.is_empty()).then_some(mid)
}

/// 自检结论档位。**六档各自是一种事实**,不得互相折算(红线 1)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// 可比对,远端没有比当前更高的稳定版 —— **只有这一档能说"已是最新"**。
    UpToDate,
    /// 远端有更高版本,且那条 Release 带着**按 [`SELF_ASSET_TMPL`] 命名的自身包**。
    UpdateAvailable,
    /// 远端有更高版本,但那条 Release 里**没有一个资产按 [`SELF_ASSET_TMPL`] 命名**
    /// (一个也没挂 / 挂了但形制不对,都算这一档,差别写在 `reason` 里)。
    UpdateNoAsset,
    /// 取回了列表但它是空的(仓库一个 release 都没发过)—— 与"不可达"不同档。
    EmptyRelease,
    /// 远端不可达 / HTTP 失败 / 响应解析失败(`reason` 带原始错文)。
    Unreachable,
    /// 取到了数据却比不了:版本串全都解析不了之类(不等于"没有新版")。
    Indeterminate,
}

impl Status {
    /// 屏上话术单源(§1:UI 不许自己编结论文案)。
    pub fn label(self) -> &'static str {
        match self {
            Status::UpToDate => "已是最新",
            Status::UpdateAvailable => "有新版可装",
            Status::UpdateNoAsset => "有新版,但没有可装的自身包",
            Status::EmptyRelease => "远端没有任何版本记录",
            Status::Unreachable => "远端不可达,无法判断",
            Status::Indeterminate => "取到数据但无法比对",
        }
    }

    /// 这一档是否**足以**断言"有没有新版"(否 = 回执必须如实说不知道)。
    pub fn determinate(self) -> bool {
        matches!(
            self,
            Status::UpToDate | Status::UpdateAvailable | Status::UpdateNoAsset
        )
    }
}

/// 一次自检的回执(可直接下发给 UI 的 JSON 形状)。
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// 档位(判据用它,不用文案)
    pub status: Status,
    /// 档位话术,见 [`Status::label`]
    pub label: &'static str,
    /// 当前版本(编译期烤进二进制的这一份)
    pub current: String,
    /// 远端可比对的最新稳定版版本号(已剥 `v`);无可比对 → null
    pub latest: Option<String>,
    /// 同上那条 Release 的**上游 tag 原值**(版本表纪律:直显原 tag,不剥 v);空 tag → null
    pub latest_tag: Option<String>,
    /// 那条 Release 里被 [`SELF_ASSET_TMPL`] 认下的自身包资产名(逐字对上形制才有;
    /// `UpdateNoAsset` 恒 null —— 那一档说的就是"没有一个对得上")
    pub asset: Option<String>,
    /// 有无新版。`None` = 不可判(不可达/空列表/比不了),**绝不当成 false 说"已是最新"**。
    pub has_update: Option<bool>,
    /// 失败或不可判的原因(原样带出,可空)
    pub reason: Option<String>,
    /// 下载页(那一版的 Release 网页);tag 缺失或回验不过 → null,不画假可点项
    pub release_url: Option<String>,
    /// 仓库页(永远有,派生自 [`SELF_REPO`])
    pub repo_url: String,
}

impl Report {
    fn of(status: Status) -> Self {
        Self {
            status,
            label: status.label(),
            current: current_version().to_string(),
            latest: None,
            latest_tag: None,
            asset: None,
            has_update: None,
            reason: None,
            release_url: None,
            repo_url: repo_page(),
        }
    }

    /// 这一档能否断言"有无新版"(转发 [`Status::determinate`],回执消费方只看这一位)。
    pub fn determinate(&self) -> bool {
        self.status.determinate()
    }

    /// 结论背后有没有"可比对的远端最新"这一事实(不可判档恒 false)。
    pub fn determinate_latest(&self) -> bool {
        self.determinate() && self.latest.is_some()
    }

    /// 下发面(泵只要一个 `Value`)。序列化对这个结构不可能失败,真失败也只如实成串,
    /// 不 panic —— 版本回执不该把 UI 线程带下去。
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_else(|e| {
            serde_json::json!({"status": "indeterminate", "reason": format!("回执序列化失败: {e}")})
        })
    }
}

/// 自身版本的界面卡片载荷(设置页"百工是什么版"用)。
/// `exe_stamp` 如实回报 build.rs 有没有把 VERSION_INFO 打进 exe:`embedded` /
/// `skipped:<原因>`(非 msvc 目标或机器上没有 rc.exe 时),不假装成功。
pub fn self_version_json() -> serde_json::Value {
    serde_json::json!({
        "version": current_version(),
        "exe_stamp": option_env!("BAIGONG_WINRES").unwrap_or("unknown:无 build.rs 输出"),
        "repo_url": repo_page(),
    })
}

/// 取自身 Release 列表并判新。**唯一的联网入口**,零参数(判据全在 [`SELF_REPO`]、
/// [`SELF_ASSET_TMPL`] 与编译期版本里),便于装配根一行接:
/// `serde_json::to_value(selfupdate::check().await)`。
pub async fn check() -> Report {
    let spec = self_spec();
    let fetched = releases(&spec.source)
        .await
        .map(|list| gate_releases(&spec, list))
        .map_err(|e| e.to_string());
    classify(current_version(), fetched)
}

/// 纯判据:当前版本 + 取列表的结果 → 回执。零 IO、零时钟、零网络(离线回归闸钉的就是它)。
///
/// 稳定版口径照 [`bg_artifact::spec::RadarPolicy::StableOnly`] 默认(hanxi
/// `check_update.go:20-21`:预发布不参与更新判定),预发布版一律不进候选;
/// 若远端只有预发布,结论仍是"已是最新",但 `reason` 会写明被摊平的那条,不静默。
pub fn classify(current: &str, fetched: Result<Vec<Release>, String>) -> Report {
    let list = match fetched {
        Err(e) => {
            let mut rep = Report::of(Status::Unreachable);
            rep.reason = Some(e);
            return rep;
        }
        Ok(list) => list,
    };
    if list.is_empty() {
        let mut rep = Report::of(Status::EmptyRelease);
        rep.reason = Some(format!("{} 没有任何 release", repo_page()));
        return rep;
    }
    let cur = match Version::parse(current) {
        Some(v) => v,
        None => {
            let mut rep = Report::of(Status::Indeterminate);
            rep.reason = Some(format!("当前版本串解析不了: {current}"));
            return rep;
        }
    };
    // 候选 = 版本串可解析且非预发布;取数值最大者(fetch 已降序,这里不赌顺序)
    let mut best: Option<(Version, &Release)> = None;
    let mut pre_only: Option<&Release> = None;
    let mut unparsable = 0usize;
    for r in &list {
        let Some(v) = Version::parse(&r.version) else {
            unparsable += 1;
            continue;
        };
        if r.pre_release || v.is_pre() {
            pre_only = Some(r);
            continue;
        }
        if best.as_ref().is_none_or(|(bv, _)| &v > bv) {
            best = Some((v, r));
        }
    }
    let Some((bv, br)) = best else {
        // 只剩预发布可比对:按 stable 口径不算"有新版",但这个摊平必须**留痕**(静默吞 =
        // 档案 #17 的病),且不拿预发布冒充 `latest`(那是另一种事实)。
        if let Some(p) = pre_only {
            let mut rep = Report::of(Status::UpToDate);
            rep.has_update = Some(false);
            rep.reason = Some(format!(
                "远端 {} 条里只有预发布 {shown},按稳定版口径不计新版(解析不了 {unparsable} 条)",
                list.len(),
                shown = if p.tag.is_empty() { &p.version } else { &p.tag }
            ));
            return rep;
        }
        let mut rep = Report::of(Status::Indeterminate);
        rep.reason = Some(format!(
            "远端 {} 条版本全都解析不了,一条可比对的都没有",
            unparsable
        ));
        return rep;
    };
    // 判新 + 选件:更高的那一版**必须**带着按形制 [`SELF_ASSET_TMPL`] 命名的自身包,才说
    // "有新版可装";对不上就换一档说"没有可装的自身包"。绝不退让成"挑第一个资产"——
    // 装错包比不装更危险,而"这条 Release 里只有一个 zip"根本不是"那是百工"的证据。
    let hit = if bv > cur {
        pick_self_asset(&br.assets, &br.version)
    } else {
        None
    };
    let mut rep = Report::of(if bv <= cur {
        Status::UpToDate
    } else if hit.is_some() {
        Status::UpdateAvailable
    } else {
        Status::UpdateNoAsset
    });
    rep.has_update = Some(matches!(
        rep.status,
        Status::UpdateAvailable | Status::UpdateNoAsset
    ));
    rep.latest = Some(br.version.clone());
    rep.latest_tag = (!br.tag.is_empty()).then(|| br.tag.clone());
    rep.asset = hit.map(|a| a.name.clone());
    rep.release_url = release_page(br);
    if rep.status == Status::UpdateNoAsset {
        rep.reason = Some(no_asset_reason(br));
    }
    rep
}

/// `UpdateNoAsset` 的成因要说清是"一个资产都没挂"还是"挂了但没一个对得上形制",
/// 后者把**期望的名字**与**实际名单**都点名(机主照着改名就能修,不需要猜)。
fn no_asset_reason(r: &Release) -> String {
    let want = self_asset_name(&r.version);
    if r.assets.is_empty() {
        return format!("最新 {} 未挂任何可下载资产(自身包该叫 `{want}`)", r.version);
    }
    let shown: Vec<&str> = r.assets.iter().take(4).map(|a| a.name.as_str()).collect();
    let more = r.assets.len() - shown.len();
    format!(
        "最新 {} 挂了 {} 个资产,没有一个按形制该叫 `{want}`:{tail}",
        r.version,
        r.assets.len(),
        tail = if more > 0 {
            format!(" 实际:{},另 {more} 个", shown.join(", "))
        } else {
            format!(" 实际:{}", shown.join(", "))
        }
    )
}

/// 逐版 Release 网页地址。三条判据照装配根同函数(`host_view.rs::release_page_url`):
/// tag 为空不拼、`release_url` 返回空不拼、**拼完必须回验结果以原 tag 结尾**
/// (`releaseinfo.rs:525-527` 自己写着"绝不猜"),回验不过发 null 而不是赌一个。
fn release_page(r: &Release) -> Option<String> {
    if r.tag.is_empty() {
        return None;
    }
    let url = release_url(SELF_REPO.0, SELF_REPO.1, &r.version, r.tag_had_v());
    (!url.is_empty() && url.ends_with(r.tag.as_str())).then_some(url)
}

/// 喂 [`gate_releases`] 的壳子 Spec:只填 `source`,余下取安全默认
/// (`min_version = None` → 闸直通;`id`/`name_cn` 不参与列表闸)。
fn self_spec() -> Spec {
    Spec {
        source: Source::Github {
            owner: SELF_REPO.0.to_string(),
            name: SELF_REPO.1.to_string(),
        },
        ..Spec::default()
    }
}
