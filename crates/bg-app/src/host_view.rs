//! 总览下发装配(§2.1 纯映射):fetch::Release / 本地账本行 / Spec 能力面 → JSON。
//! 零网络、零格式化重复:信息列判据一律走 [`bg_artifact::releaseinfo`],
//! 本文件只决定"发不发、发哪个键"(§0 纪律:格式化只调 releaseinfo)。
//! 唯一的系统调用例外:[`uptime_secs`] 读进程启动时刻(GetProcessTimes,本地、只读、
//! 无 IPC);其余函数仍是纯映射,可在无进程环境下逐条断言。

use bg_artifact::fetch::Release;
use bg_artifact::releaseinfo::{
    architectures, form_of, release_digest_grade, release_url, DigestGrade,
};
use bg_artifact::spec::{Source, Spec};
use serde_json::{json, Value};

/// 远端 release 行(§2.1 `releases[]`)。
///
/// `tag` = [`bg_artifact::fetch::Release::tag`] 原值透传(fetch 层已保留 `tag_name`,
/// 改造前在此恒 null)。空 tag(官网页解析行、无 tag 概念的上游)→ 发 null,
/// UI 按 §2.2 回落直显 version,不造 `v` 前缀假账。
/// `release_url` = [`release_url`] 拼接结果,判据见 [`release_page_url`]。
///
/// `is_pre` 照 hanxi:徽标只认 GitHub `prerelease` 字段,不解析版本后缀
/// (`ManagedVersionPanel.vue:268-270`、`openidea/version/remote.go:264-265`)。
pub fn release_row(
    spec: &Spec,
    r: &Release,
    installed: bool,
    is_current: bool,
    running: bool,
) -> Value {
    let chosen = spec.asset.pick(&r.assets, &r.version);
    let archs: Vec<&str> = architectures(&r.assets)
        .into_iter()
        .map(|a| a.label())
        .collect();
    // note = 不可装原因(§2.1):已装/可装都不标注;"仅 ARM 包"只在全部资产都是
    // ARM 档时给,混发 x64 却没匹配上的是 pattern 问题,归"无匹配资产"。
    let arm_only = !archs.is_empty() && archs.iter().all(|a| *a == "arm64" || *a == "arm");
    let note = match (installed, chosen) {
        (false, None) if arm_only => Some("仅 ARM 包"),
        (false, None) => Some("无匹配资产"),
        _ => None,
    };
    json!({
        "version": r.version,
        "tag": text_or_null(r.tag.as_str()),
        "installed": installed,
        "is_current": is_current,
        "is_running": is_current && running,
        "is_pre": r.pre_release,
        "has_asset": chosen.is_some(),
        // 大小取"将被安装的那个资产"(chosen),不取全 release 合计
        "size_bytes": chosen.and_then(|a| a.size),
        "published": r.published_at,
        "archs": archs,
        "form": form_of(&r.assets),
        "digest_kind": digest_kind(r),
        "release_url": release_page_url(spec, r),
        "note": note,
    })
}

/// 空串/未知 → null(§2.1 的"拿不到就 null"口径;Slint 侧按"空不渲染")。
fn text_or_null(s: &str) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        json!(s)
    }
}

/// 逐版 Release 网页地址(§1 超越点 3:`releaseinfo::release_url`,hanxi 只有整模块
/// 「打开仓库」)。判据三条,任一不过即 null:
/// 1. **源必须是 GitHub**:`Source::Github{owner,name}` 之外(官网页 `Source::Site`、
///    无版本面 `Source::None`)拼出来的是假地址;`Source::Channels` 的多通道在 fetch 层
///    尚未接线(`fetch.rs` releases_blocking 显式 Err),行内也没有"属于哪个通道"的标记,
///    替它挑一个 owner/name 就是猜。
///    注:`spec.repo_url` 不参与 —— 它可以是任意 forge 地址,而 `release_url` 只会拼
///    `https://github.com/...`(它自己的注释点名 owner/name 来自 Spec 字面量)。
/// 2. **原 tag 必须在**:空 tag 时无从还原前缀形态。
/// 3. **拼完必须回验**结果以原 tag 结尾:`release_url` 只认「带不带 v」两档,且内部
///    会再剥一次 `v`/`V`(`releaseinfo.rs:543`),`vv1.2.3` / `V1.2.3` 这类还原不回去的
///    形态会拼出另一个地址 —— 它自己写着"绝不猜"(`releaseinfo.rs:525-527`),
///    所以这里对不上号就发 null,而不是赌一个。
fn release_page_url(spec: &Spec, r: &Release) -> Value {
    let (owner, name) = match &spec.source {
        Source::Github { owner, name } => (owner.as_str(), name.as_str()),
        _ => return Value::Null,
    };
    if r.tag.is_empty() {
        return Value::Null;
    }
    let url = release_url(owner, name, &r.version, r.tag_had_v());
    if url.is_empty() || !url.ends_with(r.tag.as_str()) {
        return Value::Null;
    }
    json!(url)
}

/// §2.1 `note` 的下限闸出局原因(spec.rs::min_version 注释边界③:
/// 「展示层若把出局原因说给用户,走 note 字段,不要静默吞掉」)。
///
/// 远端侧低于下限的行已在**列表层**被 [`bg_artifact::fetch::gate_releases`] 整体出局
/// (hanxi piik `version/remote.go:44-47,261-263`「宁拒不猜」同位),行都不存在、无从标注;
/// 这条注释落在**本地账本兜底行**上:导入链与 Start 链不受闸(hanxi 的如实缺口,
/// `spec.rs::min_version` 批注第②条),低于下限的已装/导入旧版本仍会经 `local_row` 进表 ——
/// 不静默吞的最低要求是**给行注因**,而不是替 hanxi 把行也藏掉。
/// 返回 None = 未设下限或该版本不在闸下。短话术对齐 note 列既有条目("无匹配资产")。
pub fn min_floor_note(spec: &Spec, version: &str) -> Option<String> {
    let floor = spec.min_version.as_deref()?;
    if spec.below_min_version(version) {
        Some(format!("低于托管下限 {floor}"))
    } else {
        None
    }
}

/// 仅本地账本有的行(远端没有该版本:导入兜底 / 断网时已装)。
///
/// 信息列全 null 的依据(不编造):`is_pre` 徽标来自上游 prerelease 字段
/// (§1 锁定规则),本地无上游证据 → 恒 false(承原实现口径);`Meta.origin`
/// 存的是摘要而非资产名(`tree.rs:162` install 写 `origin=digest`),
/// 无法回推 arch/form;`published` 是上游发布时间,拿 `installed_at` 冒充是假账。
/// `tag`/`release_url` 同样 null:[`bg_artifact::tree::Meta`] 里**没有 tag 字段**
/// (只有 version + origin + digest),导入兜底行的 version 本身可能是
/// `imported-<hash>` 这类内容哈希形态 —— 它不是 git tag,拼出的 Release 地址必是假账。
/// **note 是唯一非 null 例外**:模块设了下限且本版本在闸下时注出出局原因
/// (见 [`min_floor_note`];hanxi piik remote.go:44-47「宁拒不猜」的展示面)。
pub fn local_row(spec: &Spec, version: &str, is_current: bool, running: bool) -> Value {
    json!({
        "version": version,
        "tag": Value::Null,
        "installed": true,
        "is_current": is_current,
        "is_running": is_current && running,
        "is_pre": false,
        "has_asset": false,
        "size_bytes": Value::Null,
        "published": Value::Null,
        "archs": [],
        "form": Value::Null,
        "digest_kind": "none",
        "release_url": Value::Null,
        "note": min_floor_note(spec, version),
    })
}

/// 摘要信任档 → §2.1 线上键(`official | weak | none`),判据在 releaseinfo。
pub fn digest_kind(r: &Release) -> &'static str {
    match release_digest_grade(&r.assets) {
        DigestGrade::Official => "official",
        DigestGrade::Weak => "weak",
        DigestGrade::None => "none",
    }
}

/// 实例运行时长(§2.1 `uptime_secs`)。**两路数据源,pid 侧优先:**
/// 1. `bg_win32::process::start_time(pid)` —— GetProcessTimes(hanxi
///    `internal/platform/windows/process.go:68-77` 同款口径)。它是**这个 pid** 的时刻,
///    与回包里的 `pid` 天然一致;外部实例(机主自己开的,Guard 没有记录)也只能走这条。
/// 2. `launched_at` —— [`bg_process::Guard::launched_at`] 自记的 spawn 时刻,**只在**
///    pid 侧取不到时兜底(受保护进程开不到查询句柄、pid 缺省但自有实例仍有记录)。
///    把它排在前面会串号:自有实例刚退出、探针改报外部实例 pid 的那一拍,
///    `pid` 与 Guard 自记时刻属于两个不同进程,算出来的是别人的运行时长。
///
/// 必须为 null 的情形(不许编):两路都没有、`start_time` 报错(不存在/无权限/已退/API
/// 失败)、算出的时刻在未来(系统时钟回拨,`SystemTime::elapsed()` 返回 Err)。
/// **hanxi 未实现,百工新增**:§2.1 `uptime_secs` 是百工新增字段,hanxi 面板没有运行
/// 时长(hanxi 只在杀进程指纹校验里读启动时刻,`cmd/hanxi/main.go:145-152`)。
pub fn uptime_secs(pid: Option<u64>, launched_at: Option<std::time::SystemTime>) -> Value {
    let from_pid = match pid.and_then(|p| u32::try_from(p).ok()) {
        Some(p) => match bg_win32::process::start_time(p) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::debug!(pid = p, %e, "启动时刻取不到:回落 Guard 自记时刻");
                None
            }
        },
        // 没有 pid(未运行/未探到)就没有可问的对象;>u32 的异形数不是 Windows pid,不截断
        None => None,
    };
    let Some(started) = from_pid.or(launched_at) else {
        return Value::Null;
    };
    match started.elapsed() {
        Ok(d) => json!(d.as_secs()),
        // 未来时刻 = 时钟异常,不报负数、不报 0
        Err(_) => Value::Null,
    }
}

/// Spec 能力面(§2.1 顶层 `config_dir/repo_url/has_main_window/has_stdout_log/actions`)。
///
/// T-C(§3)在 bg-artifact::spec 上增字段(T-C 已确认五字段原名 +
/// `#[serde(default)]`),文本/布尔位仍走 serde 缝:按契约字段名从序列化结果取值——
/// 未落地/形状不符出 null(能力区按 §2.2"空/false 不渲染")。repo_url 缺省时从
/// Source::Github 的 owner/name 直拼(与 releaseinfo::release_url 同源的仓库地址,
/// 非猜测)。
///
/// `actions[]` 本轮起**改读类型化 `spec.actions`**(ToolAction 字段已在
/// bg-artifact/src/spec.rs 定稿,不再经 serde 缝),每行新增三键:
/// - `proof_class`:送达判据档(serde 变体名,如 `"SyncReceipt"`);
/// - `phrase`:[`bg_artifact::spec::ProofClass::phrase`] 通用回执话术——
///   「判据未回读之前,百工没有资格宣布成功」(spec.rs:687-693 头注,五条都不含"成功");
/// - `title_for`:`[状态, 话术]` 有序对数组,分态钮面话术(hanxi 适配器 `titleFor(state)`
///   闭包的数据化,airsnip.ts:29,49-66 实证)。
/// UI 现有消费面(ActionItem)只读 id/label,新键对 pump 的旧解析零破坏;
/// 回执话术的消费点在 `crate::pump`(module: 回执分支按 phrase 落屏),
/// title_for 的钮面消费需要 .slint 加字段(本轮禁改,已汇报)。
pub fn capabilities(spec: &Spec, data_root: &std::path::Path) -> Value {
    let sv = serde_json::to_value(spec).unwrap_or_else(|e| {
        tracing::warn!(%e, "spec 序列化失败:能力区按 null 下发");
        Value::Null
    });
    let text = |key: &str| -> Value {
        sv.get(key)
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| json!(s))
            .unwrap_or(Value::Null)
    };
    let flag = |key: &str| -> Value {
        match sv.get(key).and_then(|v| v.as_bool()) {
            Some(b) => json!(b),
            None => Value::Null,
        }
    };
    let repo_url = match text("repo_url") {
        Value::Null => match &spec.source {
            Source::Github { owner, name } => {
                json!(format!("https://github.com/{owner}/{name}"))
            }
            _ => Value::Null,
        },
        v => v,
    };
    let actions: Vec<Value> = spec
        .actions
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "label": a.label,
                // 判据档三键(出处见函数头注;宁缺勿假 = proof_class 序列化的
                // 兜底档取 Unprovable,它正是"如实承认无法确认"的安全默认)
                "proof_class": serde_json::to_value(&a.proof_class)
                    .unwrap_or_else(|_| json!("Unprovable")),
                "phrase": a.proof_class.phrase(),
                "title_for": a
                    .title_for
                    .iter()
                    .map(|(state, text)| json!([state, text]))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "config_dir": expand_config_dir(sv.get("config_dir").and_then(|v| v.as_str()), data_root),
        "repo_url": repo_url,
        "has_main_window": flag("has_main_window"),
        "has_stdout_log": flag("has_stdout_log"),
        "actions": actions,
    })
}

/// config_dir 记号展开(T-C↔T-B 契约:spec 存记号,**装配根负责展开**)。
/// `%APPDATA%` → 环境变量的漫游配置根(airsnip/openidea 型,工具自己的配置目录);
/// `%DATA_ROOT%` → 百工数据根(bg-kernel::dataroot 解析,T-C 注 frpc 出处
/// `hanxi/internal/modules/frpc/service.go:53` + `settings/paths.go:264`)。
/// 任一记号展不开(如 APPDATA 未设)、展开后仍残留 `%…%`、或原文为空 →
/// 整键 null:「打开配置目录」钮按 §2.2"空不渲染"隐藏,
/// **不得拿半截路径撞 explorer**(T-C 引 `hanxi airsnip/instance/config.go:39-41` 同纪律;
/// 本仓 `OpenDataDir` 也只传存在的目录,见 bootstrap.rs Command::OpenDataDir 注释)。
fn expand_config_dir(raw: Option<&str>, data_root: &std::path::Path) -> Value {
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Value::Null;
    };
    let appdata = std::env::var("APPDATA").ok();
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        match rest[i + 1..].find('%') {
            Some(j) => {
                let token = &rest[i + 1..i + 1 + j];
                let filled = match token {
                    "APPDATA" => appdata.as_deref(),
                    "DATA_ROOT" => Some(data_root.to_str().unwrap_or_default()),
                    _ => None,
                }
                .filter(|v| !v.is_empty());
                match filled {
                    Some(v) => out.push_str(v),
                    // 未知记号/环境缺失:宁可不渲染,不半截下发
                    None => return Value::Null,
                }
                rest = &rest[i + 1 + j + 1..];
            }
            None => return Value::Null,
        }
    }
    out.push_str(rest);
    json!(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_artifact::fetch::Asset;
    use bg_artifact::spec::Source;

    fn asset(name: &str, size: Option<u64>, digest: Option<&str>) -> Asset {
        Asset {
            name: name.into(),
            url: format!("https://example.invalid/{name}"),
            browser: None,
            size,
            digest: digest.map(str::to_string),
        }
    }

    // 用真 airsnip spec(经 bg-modules 公开口),不手抄 Spec 字面量:
    // T-C 给 Spec 增字段后本测试照常编译。
    fn gh_spec() -> &'static Spec {
        bg_modules::airsnip::spec()
    }

    fn release(version: &str, assets: Vec<Asset>) -> Release {
        // GitHub 常态:tag 带 v(fetch 层保留原值,version 是剥 v 后的比较用值)
        release_tagged(version, &format!("v{version}"), assets)
    }

    fn release_tagged(version: &str, tag: &str, assets: Vec<Asset>) -> Release {
        Release {
            version: version.into(),
            tag: tag.into(),
            pre_release: false,
            published_at: Some("2026-11-20T09:13:00Z".into()),
            notes: None,
            assets,
        }
    }

    #[test]
    fn remote_row_matches_contract_shape() {
        let spec = gh_spec();
        let r = release(
            "1.1.1",
            vec![asset(
                "airsnip-v1.1.1-win-x64.zip",
                Some(734003),
                Some("sha256:aa"),
            )],
        );
        let row = release_row(spec, &r, true, true, true);
        assert_eq!(row["version"], "1.1.1");
        assert_eq!(row["tag"], "v1.1.1", "原 tag 透传(fetch 已保留)");
        assert_eq!(
            row["release_url"],
            "https://github.com/bd-dxg/airsnip/releases/tag/v1.1.1"
        );
        assert_eq!(row["size_bytes"], 734003);
        assert_eq!(row["published"], "2026-11-20T09:13:00Z");
        assert_eq!(row["archs"], json!(["x64"]));
        assert_eq!(row["form"], "zip");
        assert_eq!(row["digest_kind"], "official");
        assert_eq!(row["is_running"], true);
        assert!(row["note"].is_null());
    }

    #[test]
    fn remote_row_uninstallable_notes() {
        let spec = gh_spec();
        // 全 ARM 资产 → 仅 ARM 包
        let arm = release(
            "1.2.0",
            vec![asset("airsnip-v1.2.0-linux-arm64.zip", None, None)],
        );
        assert_eq!(
            release_row(spec, &arm, false, false, false)["note"],
            "仅 ARM 包"
        );
        // 有 x64 资产但 pattern 不中 → 无匹配资产
        let miss = release(
            "1.3.0",
            vec![asset("airsnip-v1.3.0-win-x64.exe", None, None)],
        );
        assert_eq!(
            release_row(spec, &miss, false, false, false)["note"],
            "无匹配资产"
        );
        // 已装 → 不标注
        assert!(release_row(spec, &miss, true, false, false)["note"].is_null());
        // 不运行 → is_running 恒 false(即便 current)
        assert_eq!(
            release_row(spec, &miss, true, true, false)["is_running"],
            false
        );
    }

    #[test]
    fn local_row_has_no_invented_info() {
        let row = local_row(gh_spec(), "0.14.0", true, false);
        assert_eq!(row["installed"], true);
        assert_eq!(row["is_current"], true);
        assert_eq!(row["is_running"], false);
        assert!(row["tag"].is_null(), "本地账本无 tag 字段 → null");
        assert!(
            row["release_url"].is_null(),
            "tag 未知 → 两种拼法都是猜,不拼"
        );
        assert!(row["size_bytes"].is_null());
        assert!(row["published"].is_null());
        assert_eq!(row["archs"], json!([]));
        assert!(row["form"].is_null());
        assert_eq!(row["digest_kind"], "none");
    }

    /// 导入兜底行(`imported-<hash>` 版本形态):账本里没有 tag,连 version 都不是
    /// git tag —— 两列一律 null,UI 回落直显 version。
    #[test]
    fn imported_shaped_local_row_stays_null() {
        let row = local_row(gh_spec(), "imported-3f2a1b9c8d7e", true, true);
        assert_eq!(row["version"], "imported-3f2a1b9c8d7e");
        assert!(row["tag"].is_null());
        assert!(row["release_url"].is_null());
    }

    /// 下限闸的 note 面(spec.rs::min_version 边界③「出局原因走 note,不许静默吞」):
    /// 低于下限的本地兜底行注因;达标行/未设闸行仍 null。比较语义走
    /// [`bg_artifact::spec::Spec::below_min_version`](数值分段、解析不了即出局)。
    #[test]
    fn local_row_notes_below_floor() {
        let gated = Spec {
            min_version: Some("1.1.0".into()),
            ..gh_spec().clone()
        };
        assert_eq!(
            local_row(&gated, "1.0.9", false, false)["note"],
            json!("低于托管下限 1.1.0")
        );
        assert!(
            local_row(&gated, "1.1.0", false, false)["note"].is_null(),
            "下限本身是闭下界,不出局"
        );
        assert!(local_row(&gated, "1.2.0", false, false)["note"].is_null());
        assert!(
            !local_row(&gated, "imported-3f2a1b9c8d7e", false, false)["note"].is_null(),
            "解析不了的版本串按宁拒不猜同样出局(出处 piik remote.go:258-260)"
        );
        assert!(
            local_row(gh_spec(), "0.0.1", false, false)["note"].is_null(),
            "不设下限 = 恒不注"
        );
    }

    /// tag → release_url 全形态:带 v / 不带 v / 导入兜底形状 / 还原不回去的异形 /
    /// 空 tag / 非 GitHub 源。判据在 [`release_page_url`](拼完回验是否以原 tag 结尾)。
    #[test]
    fn tag_shapes_drive_release_url() {
        let spec = gh_spec();
        let cases = [
            // (version, tag, 期望 URL 尾段;None = 期望 null)
            ("1.1.1", "v1.1.1", Some("v1.1.1")),
            ("1.2.3", "1.2.3", Some("1.2.3")),
            // 上游 tag 字面就是 imported-<hash>:原值即真值,链接按它拼(不猜前缀)
            (
                "imported-3f2a1b9c8d7e",
                "imported-3f2a1b9c8d7e",
                Some("imported-3f2a1b9c8d7e"),
            ),
            ("1.2.0-beta.1", "v1.2.0-beta.1", Some("v1.2.0-beta.1")),
            // 剥不出"v + version"的异形 tag:宁可不给链接
            ("3.0.0", "vv3.0.0", None),
            ("V2.0.0", "V2.0.0", None),
            // 原值丢失(旧缓存/异形源):空 tag
            ("1.0.0", "", None),
        ];
        for (version, tag, want) in cases {
            let row = release_row(
                spec,
                &release_tagged(version, tag, vec![]),
                false,
                false,
                false,
            );
            assert_eq!(
                row["tag"],
                if tag.is_empty() {
                    Value::Null
                } else {
                    json!(tag)
                },
                "tag 列必须原值透传({version}/{tag})"
            );
            match want {
                Some(tail) => {
                    let url = row["release_url"].as_str().unwrap_or_default();
                    assert!(
                        url.ends_with(tail)
                            && url.starts_with("https://github.com/bd-dxg/airsnip/releases/tag/"),
                        "{version}/{tag} → 链接形态不符:{url:?}"
                    );
                }
                // 空串也算拼出来了(§2.3 release_url 空输入回空串)→ 同样不许下发
                None => assert!(
                    row["release_url"].is_null(),
                    "{version}/{tag} 不该有 Release 链接,实得 {:?}",
                    row["release_url"]
                ),
            }
        }
    }

    /// 非 GitHub 源(Site/None):官网页 URL 不是 Release 页,逐版链接恒 null。
    #[test]
    fn non_github_source_has_no_release_url() {
        for source in [
            Source::Site {
                feed_url: "https://www.snipaste.com/download.html".into(),
                manifest_url: None,
            },
            Source::None,
        ] {
            let spec = Spec {
                source,
                ..gh_spec().clone()
            };
            let r = release_tagged("2.11.3", "v2.11.3", vec![]);
            let row = release_row(&spec, &r, false, false, false);
            assert_eq!(row["tag"], "v2.11.3", "tag 原值与源型无关,照样透传");
            assert!(
                row["release_url"].is_null(),
                "{:?} 不该拼出 GitHub 链接",
                row["release_url"]
            );
        }
    }

    /// uptime:两路数据源任一命中即出数;都没命中/时钟异常 → null(不编 0)。
    #[test]
    fn uptime_null_unless_a_real_start_moment_exists() {
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        // launched_at 命中(过去的时刻)→ 直接出数,不问 pid
        let past = UNIX_EPOCH + Duration::from_secs(192);
        assert!(
            uptime_secs(None, Some(past)).is_number(),
            "有时刻就必须有数"
        );
        // 没有任何数据源 → null
        assert!(uptime_secs(None, None).is_null(), "无 pid 无时刻 → null");
        // pid 0 必打不开(Windows)/非 Windows 无数据源 → null,不许当 0 秒
        assert!(uptime_secs(Some(0), None).is_null());
        // 未来时刻:时钟回拨/改表,不报负数也不报 0
        let future = SystemTime::now() + Duration::from_secs(3600);
        assert!(uptime_secs(Some(0), Some(future)).is_null());
    }

    /// 串号防线:`pid` 侧的启动时刻**优先于** Guard 自记时刻。自有实例刚退出、探针
    /// 改报外部实例 pid 的那一拍,两者属于不同进程 —— 数必须来自 pid,不来自旧记录。
    #[cfg(windows)]
    #[test]
    fn pid_start_time_wins_over_stale_launched_at() {
        use std::time::{Duration, UNIX_EPOCH};
        let stale = UNIX_EPOCH + Duration::from_secs(192);
        let v = uptime_secs(Some(u64::from(std::process::id())), Some(stale));
        let secs = v
            .as_u64()
            .unwrap_or_else(|| panic!("活 pid 必须有数,实得 {v}"));
        // 旧记录(UNIX_EPOCH+192s)算出来是 57 年量级;测试进程不可能跑了一年
        assert!(
            secs < 60 * 60 * 24 * 366,
            "取到的是旧实例的时刻({secs} 秒)→ pid 侧没优先"
        );
    }

    /// 活实例的 pid 走系统口径:自身进程必有启动时刻(零真 GUI、不起托管程序)。
    #[cfg(windows)]
    #[test]
    fn uptime_from_live_pid_uses_start_time() {
        let v = uptime_secs(Some(u64::from(std::process::id())), None);
        assert!(v.is_number(), "自身 pid 的 uptime 必须是数,实得 {v}");
        assert!(v.as_u64().unwrap() < 60 * 60 * 24 * 366);
    }

    #[test]
    fn capabilities_flow_or_null() {
        let root = std::path::Path::new("D:\\bg-data");
        // T-C 字段未落地:文本/布尔走 null,repo_url 从 Github 源回退,actions 空数组
        let cap = capabilities(gh_spec(), root);
        assert_eq!(cap["repo_url"], "https://github.com/bd-dxg/airsnip");
        assert!(cap["has_main_window"].is_null() || cap["has_main_window"].is_boolean());
        assert!(cap["has_stdout_log"].is_null() || cap["has_stdout_log"].is_boolean());
        assert!(cap["actions"].is_array());
        // 无版本面模块没有 GitHub 仓库可言 → repo_url null(除非 spec 自带)
        let none_spec = Spec {
            source: Source::None,
            ..gh_spec().clone()
        };
        let cap = capabilities(&none_spec, root);
        assert!(
            cap["repo_url"].is_null() || cap["repo_url"].as_str().is_some_and(|s| !s.is_empty()),
            "Source::None 只允许 spec 显式 repo_url,不编造"
        );
    }

    /// §2.1 `actions[]` 的判据三键(AppWiring 接线轮):proof_class/phrase/title_for
    /// 从类型化 ToolAction 原样下发。话术单源在 spec.rs::ProofClass::phrase ——
    /// 「五条都不含"成功"二字」(判据未回读不宣布成功),UI 不许自造第二套口径。
    #[test]
    fn capabilities_actions_carry_proof_fields() {
        let root = std::path::Path::new("D:\\bg-data");
        // flclash:import_local = SyncReceipt(hanxi service.go:336-344 同步回执),
        // title_for 刻意留空(前端无实证 = 不编,flclash/spec.rs:174-176 注)
        let cap = capabilities(bg_modules::flclash::spec(), root);
        let import = &cap["actions"][0];
        assert_eq!(import["id"], "import_local");
        assert_eq!(import["proof_class"], "SyncReceipt");
        assert_eq!(import["phrase"], "已执行(后端同步回执)");
        assert_eq!(import["title_for"], json!([]));
        // airsnip:shot = WindowAppears 且带分态话术(airsnip.ts:49-56 数据化)
        let cap = capabilities(gh_spec(), root);
        let shot = cap["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "shot")
            .expect("airsnip 应有 shot 动作");
        assert_eq!(shot["proof_class"], "WindowAppears");
        assert_eq!(shot["phrase"], "已投递(等待目标窗出现确认)");
        assert!(
            shot["title_for"].as_array().is_some_and(|v| !v.is_empty()),
            "airsnip shot 的分态话术不该在装配根被丢掉"
        );
        let pair = &shot["title_for"][0];
        assert!(
            pair[0].is_string() && pair[1].is_string(),
            "title_for 必须是 [状态, 话术] 对: {pair}"
        );
    }

    #[test]
    fn config_dir_expansion_is_all_or_nothing() {
        let root = std::path::Path::new("D:\\bg-data");
        // 百工数据根记号:确定性展开
        assert_eq!(
            expand_config_dir(Some("%DATA_ROOT%\\runtime\\frpc"), root),
            json!("D:\\bg-data\\runtime\\frpc")
        );
        // 未知记号/断链 % 一律整键 null(不半截下发)
        assert!(expand_config_dir(Some("%FOO%\\x"), root).is_null());
        assert!(expand_config_dir(Some("no-close-%TOKEN"), root).is_null());
        assert!(expand_config_dir(Some(""), root).is_null());
        assert!(expand_config_dir(None, root).is_null());
        // %APPDATA% 与环境一致:设了就能展,没设整键 null
        let expanded = expand_config_dir(Some("%APPDATA%\\airsnip"), root);
        match std::env::var("APPDATA") {
            Ok(v) if !v.is_empty() => assert_eq!(expanded, json!(format!("{v}\\airsnip"))),
            _ => assert!(expanded.is_null()),
        }
        // 无记号的字面路径原样通过
        assert_eq!(
            expand_config_dir(Some("D:\\tools\\cfg"), root),
            json!("D:\\tools\\cfg")
        );
    }
}
