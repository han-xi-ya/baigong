//! bili23 的 spec/方言**离线判据闸** —— 零网络、零下载、零进程(档案 #32)。
//! 上游 70 条 release 的读数是 2026-12-07 GitHub API 的**冻结表**(`facts.rs`),
//! 本文件只吃那份表;资产 fixture 里除便携 zip 行的 sha256 为 API 原样值,
//! 其余行取同形制的合成摘要(只在**存在性**上取真,与 recordly_spec 同法)。
//!
//! **为什么不依赖注册表**:`pub mod bili23;` 由主会话代加(lib.rs 归他人),本闸用
//! `#[path]` 把 `mod.rs`(连带 facts/spec)编进测试 crate,配 registry/trait_ 别名
//! 与同形 `register_module!` 替身(crossdesk/envcheck 先例)。注册行落地后换成
//! `use bg_modules::bili23`,**判据一字不改**。
//!
//! **红线自查(任务书第 4 条)**:每条判据钉一个可观察事实且能抓反例——
//! 改坏 asset pattern、tag_glob、served 位、话术必含件、grace/mutex 数值任一条,
//! 对应测试当场变红;引擎缺口(列表层无资产形制闸、停机面无"绝不强杀"档)按
//! **今天的引擎行为**钉死,引擎补上那天这些判据会变红,逼 spec 与汇报同步更新。
#![allow(dead_code)] // facts 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::{list_verdict, Asset, GateVerdict, Release};
use bg_artifact::spec::{
    glob_match, ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof,
    Messenger, ProofClass, Quirks, QuitSignal, RadarPolicy, Residue, Source, ToolAction,
};
use serde_json::Value;

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{group_key, group_title, CatalogEntry, KindTag};
}
mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身(路径式宏调用要求宏在 crate 根可见)。
#[macro_export]
macro_rules! register_module {
    ($entry:expr, $ty:ty) => {
        inventory::submit! {
            bg_modules::registry::Registration {
                entry: $entry,
                ctor: || Box::new(<$ty>::default()),
            }
        }
    };
}

#[path = "../src/bili23/mod.rs"]
mod bili23;

use bili23::facts;
use registry::{group_key, group_title, KindTag};
use trait_::Module;

fn s() -> &'static bg_artifact::spec::Spec {
    &bili23::spec::SPEC
}

fn action(id: &str) -> &'static ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("bili23 的声明面缺动作 {id}"))
}

/// 资产行构造器(digest 传 API 原样串或 None)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!(
            "https://api.github.com/repos/ScottSloan/Bili23-Downloader/releases/assets/{name}"
        ),
        browser: Some(format!(
            "https://github.com/ScottSloan/Bili23-Downloader/releases/download/v2.22.1/{name}"
        )),
        size: Some(facts::ZIP_BYTES_LATEST),
        digest: digest.map(str::to_string),
    }
}

/// digest 串拼装(前缀自带 `:`,**不许再补冒号**——补了分级器判无摘要,
/// 列表闸的 v2.00.7 行会莫名出局;本文件踩过一次,判据当场抓住)。
fn sha(body: &str) -> String {
    format!("{}{body}", facts::DIGEST_PREFIX)
}

/// v2.22.1 的**真实资产矩阵**(facts 冻结的 13 枚名字;便携 zip 行挂 API 原样
/// sha256,其余行挂同形制合成摘要 —— 2026-12-07 实测 13/13 全带 digest)。
fn v2221_assets() -> Vec<Asset> {
    let syn = sha(&"f".repeat(64));
    facts::MEASURED_ASSET_MATRIX_V2221
        .iter()
        .map(|n| {
            let d = if *n == portable_name("2.22.1") {
                sha(facts::MEASURED_SHA256_V2221)
            } else {
                syn.clone()
            };
            asset(n, Some(&d))
        })
        .collect()
}

/// pattern 的版本位实填一枚版本号后的资产名。
fn portable_name(ver: &str) -> String {
    facts::ASSET_PATTERN.replace('*', ver)
}

fn release_row(tag: &str, pre: bool, assets: Vec<Asset>) -> Release {
    Release {
        version: tag.trim_start_matches('v').to_string(),
        tag: tag.to_string(),
        pre_release: pre,
        published_at: Some("2026-12-05T03:37:51Z".into()),
        assets,
        notes: None,
    }
}

/// 旧形制行(v1.70.4 实测:3 枚 `Bili23_Downloader-…` 资产,全带 digest)。
fn legacy_assets_1704() -> Vec<Asset> {
    let syn = sha(&"e".repeat(64));
    facts::LEGACY_ASSET_SAMPLES
        .iter()
        .take_while(|n| n.starts_with("Bili23_Downloader-1.70.4"))
        .map(|n| asset(n, Some(&syn)))
        .collect()
}

/// 递归收集一份 JSON 里的**全部字符串**(声明面扫描的取样核)。
fn collect_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(x) => out.push(x.clone()),
        Value::Array(xs) => xs.iter().for_each(|x| collect_strings(x, out)),
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                collect_strings(x, out);
            }
        }
        _ => {}
    }
}

fn spec_strings() -> Vec<String> {
    let v = serde_json::to_value(s()).expect("spec 可序列化");
    let mut out = Vec::new();
    collect_strings(&v, &mut out);
    out
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 目录册身份:逐字对照 catalog.go:43-52,「：」裁剪口径可复算
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn catalog_identity_follows_registry_trim_rule() {
    let e = &bili23::spec::ENTRY;
    assert_eq!(e.id, "bili23"); // catalog.go:43
                                // 展示名两证同值:catalog.go:44 Name / module.go:48 Info().Name;
                                // Nav Title「Bili23 下载」(module.go:59)是导航面另一档,不参与裁决。
    assert_eq!(e.name_cn, "Bili23 Downloader");
    assert_eq!(e.category, "media"); // catalog.go:46(module.go:59 GroupMedia 同词)
    assert!(!e.hidden); // catalog.go:43-52 无 D6 隐藏裁决
    assert_eq!(e.kind, KindTag::Hosted);
    // **裁**:registry.rs:29-46 唯一成文口径 —— 取到最先出现的「：」为止,
    // 其后「版本管理、JobObject 托管启停与窗口唤起」是机制列举,整段丢弃
    // (与 rufus/piik/recordly 同口径;句内无括号,无「尾部括号附注」第二问)。
    let cut = facts::CATALOG_DESCRIPTION_RAW
        .find(['。', '；', '：'])
        .expect("原句含裁剪位");
    assert_eq!(&facts::CATALOG_DESCRIPTION_RAW[..cut], e.description);
    assert_eq!(e.description, facts::CATALOG_DESCRIPTION_TRIMMED);
    assert_eq!(group_key("media"), "media");
    assert_eq!(group_title("media"), "媒体影音");
    // catalog.go:48 三条 Capabilities 逐字在册(hanxi 侧声明,百工按 Hosted 形态消费)。
    assert_eq!(
        facts::CATALOG_CAPABILITIES,
        ["hosted-versions", "managed-process", "tray-commands"]
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 渠道 × 资产形制配对:带版本段的 zip ⇒ 默认单遍档 + 便携解包通道
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn asset_rule_pairs_with_portable_channel_and_never_bare_name() {
    // **配对纪律(2026-12-07 入库)**:裸名两档(`PortableZipBareName`/`NsisBareName`)
    // 只许给「资产名没有版本段」的上游;本家实测 22/22 行名字**都含版本段**
    // (facts::MEASURED_ASSET_NAME_HAS_VERSION)⇒ 必须是单遍默认档 `PortableZip`。
    assert!(
        matches!(s().asset, AssetRule::PortableZip { .. }),
        "bili23 资产名带版本段(22/22 实测),走裸名档就是无据放宽挑包硬门"
    );
    assert_eq!(s().asset.pattern(), facts::ASSET_PATTERN);
    // pattern 本身:含 `*`(版本位)且收敛在 `_windows_x64_portable.zip` 后缀上
    // —— hanxi `remote.go:118-120` 原注「后缀兜底天然排除其余全部形态」。
    assert!(s().asset.pattern().contains('*'));
    assert!(s().asset.pattern().ends_with("_windows_x64_portable.zip"));
    // 通道配对:zip 挑包档 ↔ 解包落位档(`bg-artifact/src/spec.rs:117-121` 字段注
    // 「`Nsis` 资产配 `InstallChannel::Nsis`」同一句里的正交关系,本家取 zip 一侧)。
    let ch = match &s().install_channel {
        InstallChannel::PortableZip(c) => c,
        other => panic!("bili23 的通道必须是便携解包,得 {other:?}"),
    };
    assert_eq!(ch.proof, InstalledProof::DirAnchor);
    assert!(ch.hosts_process); // JobObject 启停是本页核心(hanxi module.go:2)
    assert!(!ch.requires_elevation); // 解包不碰系统 + 上游 asInvoker
    assert_eq!(ch.residue, Residue::DirOnly); // 删版本目录即净,%APPDATA% 不动
                                              // **两遍档的第二遍纪律复核**(今天入库的口径):pattern 带 `*` 就不许走兜底。
                                              // 本家若被改成裸名档 + 带星 pattern,`pick` 在错版行上必须仍然空手 —— 见下条判据。
    let loose = AssetRule::PortableZipBareName {
        pattern: facts::ASSET_PATTERN.into(),
    };
    let stale = vec![asset(
        facts::ASSET_NAME_EXAMPLE,
        Some(&sha(&"a".repeat(64))),
    )];
    assert!(
        loose.pick(&stale, "v9.9.9").is_none(),
        "带通配符的裸名 pattern 走了兜底第二遍:与 2026-12-07 入库纪律相悖"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 挑包判据:真实矩阵只命中便携 zip;错版与旧形制恒拒
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn pick_chooses_portable_zip_over_measured_matrix() {
    let assets = v2221_assets();
    let hit = s()
        .asset
        .pick(&assets, "v2.22.1")
        .expect("真实矩阵里该挑出便携 zip");
    assert_eq!(hit.name, portable_name("2.22.1"));
    // 其余 12 枚逐名核对:glob 一层就选不中(installer/win7/dmg/AppImage/rpm/
    // deb/tar.gz 全形态,hanxi remote.go:117 同账)。
    for n in facts::MEASURED_ASSET_MATRIX_V2221 {
        let hit_by_glob = glob_match(s().asset.pattern(), n);
        assert_eq!(
            hit_by_glob,
            n.ends_with("_windows_x64_portable.zip"),
            "glob 选错 {n}"
        );
    }
}

#[test]
fn pick_refuses_version_mismatch_and_legacy_asset_shapes() {
    // ① 防下错通道(tag↔资产错位):同一行只挂 2.15.0 的 zip,要 2.16.0 时必须空手。
    //    这条硬门正是**不许**给本家开裸名档的原因——裸名第二遍会把 2.15.0 选成 2.16.0。
    let stale = vec![asset(
        facts::ASSET_NAME_EXAMPLE,
        Some(&sha(&"a".repeat(64))),
    )];
    assert!(
        s().asset.pick(&stale, "v2.16.0").is_none(),
        "版本段硬门被放宽:错版资产被选成了正主"
    );
    // ② 旧形制资产名(v1.63~v1.70 线的 `Bili23_Downloader-<ver>-windows-x64.zip` 等)
    //    一枚都挑不中 ⇒ 13 条「列表放行但下载拒配」差额账成立(拦路石 1)。
    let legacy = legacy_assets_1704();
    assert!(
        s().asset.pick(&legacy, "v1.70.4").is_none(),
        "旧形制资产被 ASSET_PATTERN 挑中 = 把 win7/installer 族也放进挑包面"
    );
    // ③ 前导零段(v2.00.7,hanxi remote.go:47-48 点名):剥 v 后 "2.00.7" 出现在名里,
    //    单遍硬门天然命中 —— 这一枚同时钉住「版本段核验对前导零不误杀」。
    let lz = vec![asset(
        portable_name("2.00.7").as_str(),
        Some(&sha(facts::MEASURED_SHA256_V2221)),
    )];
    assert_eq!(
        s().asset.pick(&lz, "v2.00.7").map(|a| a.name.as_str()),
        Some(portable_name("2.00.7").as_str())
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 4. 列表闸:与 hanxi 三闸的集合差 = 恰好那 13 条(如实登记,不掩盖)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn list_gates_mirror_hanxi_verdicts_with_the_registered_gap() {
    // 两枚声明位:hanxi 三段正则的 glob 近似 + 「无官方摘要不入列表」档。
    assert_eq!(s().tag_glob.as_deref(), Some("v*.*.*"));
    assert!(s().require_official_digest, "hanxi remote.go:186-190 口径");
    // 逐条判据(行集 = 2026-12-07 API 冻结表里的代表行,拒因必须点名):
    assert_eq!(
        list_verdict(s(), &release_row("v2.22.1", false, v2221_assets())),
        GateVerdict::Listed
    );
    assert_eq!(
        list_verdict(s(), &release_row("v2.00.7", false, legacy_assets_1704())),
        GateVerdict::Listed,
        "前导零段过形状闸(hanxi plainSemverTag 同判)"
    );
    // -rc:hanxi 靠形状剔,百工靠预发布旗剔(固定序 flag 在前)—— 结果同集,判据两样。
    assert_eq!(
        list_verdict(
            s(),
            &release_row("v2.00.0-rc.2", true, legacy_assets_1704())
        ),
        GateVerdict::Prerelease
    );
    // 两段旧版 v1.50:形状出局(hanxi 正则同剔)。
    let old_zip = vec![asset("Bili23-Downloader-1.50-win-amd64.zip", None)];
    assert_eq!(
        list_verdict(s(), &release_row("v1.50", false, old_zip)),
        GateVerdict::TagShape
    );
    // 零资产 v1.13.1:拒因点名「无官方摘要」,不许洗成「没有资产」(§6.7 第 8 条)。
    assert_eq!(
        list_verdict(s(), &release_row("v1.13.1", false, vec![])),
        GateVerdict::Digest
    );
    // **差额账(拦路石 1 的可执行形态)**:v1.70.4 三枚旧形制资产都带 digest 且 tag
    // 合规 ⇒ 引擎入列,而 hanxi 在列表层剔之(无便携 zip 资产)。这条判据按今天的
    // 引擎行为钉死:哪天列表层补上「资产形制」闸,它会变红,逼着同步更新 spec 与账。
    assert_eq!(
        list_verdict(s(), &release_row("v1.70.4", false, legacy_assets_1704())),
        GateVerdict::Listed,
        "若此条变红 = 引擎补上了列表层资产形制闸,把 spec.rs 头注拦路石 1 销账"
    );
    // 无摘要的三段旧行(v1.62.0 实测零 digest)与 hanxi 同判出局。
    let nodig = vec![asset("Bili23_Downloader_v1.62.0_win_release.zip", None)];
    assert_eq!(
        list_verdict(s(), &release_row("v1.62.0", false, nodig)),
        GateVerdict::Digest
    );
}

#[test]
fn measured_upstream_rows_are_arithmetically_closed() {
    // 70 条全量 = 21 条形状出局(2 条 -rc + 19 条两段旧版)+ 49 条过形状;
    // 49 = hanxi 实入列 22 + 无便携 zip 27;27 = 带摘要 13(引擎差额账)+ 无摘要 14。
    assert_eq!(facts::MEASURED_DRAFT, 0);
    assert_eq!(
        facts::MEASURED_HANXI_KEPT + facts::MEASURED_ZIPLESS_SHAPED,
        facts::MEASURED_RELEASES_TOTAL - facts::MEASURED_TAG_SHAPE_FAIL
    );
    assert_eq!(
        facts::MEASURED_ZIPLESS_WITH_DIGEST + facts::MEASURED_ZIPLESS_NO_DIGEST,
        facts::MEASURED_ZIPLESS_SHAPED
    );
    assert_eq!(
        facts::MEASURED_OLD_SHAPE_TAGS + facts::MEASURED_PRERELEASE,
        facts::MEASURED_TAG_SHAPE_FAIL
    );
    assert_eq!(facts::MEASURED_ZIPLESS_WITH_DIGEST_TAGS.len(), 13);
    assert_eq!(facts::MEASURED_ZIPLESS_NO_DIGEST_TAGS.len(), 14);
    // 过闸行的三个"全量"断言(22/22):名字含版本段、带官方摘要、tag 在册。
    assert_eq!(
        facts::MEASURED_ASSET_NAME_HAS_VERSION,
        facts::MEASURED_HANXI_KEPT
    );
    assert_eq!(facts::MEASURED_DIGEST_COVERAGE, facts::MEASURED_HANXI_KEPT);
    assert_eq!(facts::MEASURED_KEPT_TAGS.len(), facts::MEASURED_HANXI_KEPT);
    assert_eq!(facts::MEASURED_LATEST_TAG, "v2.22.1");
    // v2.22.1 矩阵 13 枚、其中便携 zip 恰好一枚;样本名与 pattern 对齐。
    assert_eq!(facts::MEASURED_ASSET_MATRIX_V2221.len(), 13);
    assert_eq!(
        facts::MEASURED_ASSET_MATRIX_V2221
            .iter()
            .filter(|n| n.ends_with("_windows_x64_portable.zip"))
            .count(),
        1
    );
    assert!(facts::MEASURED_ASSET_MATRIX_V2221.contains(&portable_name("2.22.1").as_str()));
    // 摘要样本 = API 原样剥前缀形(64 位小写 hex)。
    assert_eq!(facts::MEASURED_SHA256_V2221.len(), 64);
    assert!(facts::MEASURED_SHA256_V2221
        .bytes()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    // 上游许可证实读进表(GPL-3.0;裁决点单列,不由本模块私自处置)。
    assert_eq!(facts::UPSTREAM_LICENSE, "GPL-3.0");
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 机主口径:「不承诺永远能下」在话术里,正向承诺一处都没有
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn availability_disclaimer_declared_and_no_positive_promise() {
    let strings = spec_strings();
    let joined = strings.join("\n");
    // 声明面必须出现机主口径原话。
    assert!(
        joined.contains(facts::AVAILABILITY_DISCLAIMER),
        "「不承诺永远能下」没落进声明面(唤窗话术是主落点)"
    );
    // 每一处「永远能下」都必须被「不承诺」领起 —— 剥掉否定前缀的正向承诺即红。
    for hay in &strings {
        let mut at = 0usize;
        while let Some(i) = hay[at..].find("永远能下") {
            let start = at + i;
            assert!(
                hay[..start].ends_with("不承诺"),
                "出现正向承诺「永远能下」(前缀不是「不承诺」):{hay}"
            );
            at = start + "永远能下".len();
        }
    }
    // 禁词表逐串扫描(承诺式表述一处都不许出现)。
    for bad in facts::FORBIDDEN_AVAILABILITY_CLAIMS {
        assert!(!joined.contains(bad), "声明面出现承诺禁词「{bad}」");
    }
    // 「不内嵌」的事实也要在:下载/登录归 Bili23 自有窗口,三档话术都带否定承诺。
    let ow = action("open_window");
    for st in ["running", "external", "stopped"] {
        let phrase = ow
            .title_for
            .iter()
            .find(|(k, _)| k == st)
            .map(|(_, v)| v.as_str())
            .unwrap_or_default();
        assert!(
            phrase.contains("窗口") && phrase.contains("不承诺永远能下"),
            "open_window {st} 档没把「操作在其窗口内 + 不承诺永远能下」说出口:{phrase}"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 凭据三处扫:载荷、日志/事件、回执/话术 —— 一处都不许出现凭据原文
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn credentials_never_in_payload_logs_or_receipts() {
    // 上游受保护字段名(facts 单源;upstream config.py:475-481 实读)。
    let secret_names = facts::UPSTREAM_SECRET_FIELDS;
    // ── ① 载荷面:启动 args/env 与动作 id ──
    assert!(
        s().process.args.is_empty() && s().process.env.is_empty(),
        "bili23 无参无 env 拉起(hanxi instance.go:133-136);一旦添了位就要重过凭据审"
    );
    for a in &s().actions {
        for tok in [
            "cookie", "token", "password", "login", "凭据", "密码", "sessdata",
        ] {
            assert!(
                !a.id.to_lowercase().contains(tok),
                "动作 id「{}」是凭据动词——本家登录态归上游窗口,百工不开这个面",
                a.id
            );
        }
    }
    // ── ② 日志/事件面:无 stdout 通道 + 状态模型逐字段无凭据位 ──
    assert!(
        !s().has_stdout_log,
        "hanxi bili23 StdoutPipe 零命中,日志区不该有内容来源"
    );
    for f in facts::STATUS_FIELDS
        .iter()
        .chain(facts::QUIT_OUTCOME_FIELDS.iter())
    {
        let low = f.to_lowercase();
        assert!(
            !secret_names.iter().any(|x| low.contains(&x.to_lowercase()))
                && !low.contains("cookie")
                && !low.contains("token"),
            "事件/回执模型的字段「{f}」像凭据位(hanxi models.go:29-42 实测十字段无此位)"
        );
    }
    // ── ③ 回执/话术面:序列化 spec 的每一个字符串 ──
    let strings = spec_strings();
    for hay in &strings {
        for name in secret_names {
            assert!(
                !hay.contains(*name),
                "声明面/话术出现凭据字段名「{name}」:{hay}"
            );
            // 值形(字段=值)更不许。
            assert!(!hay.contains(&format!("{name}=")), "凭据值形回显:{hay}");
        }
    }
    // 白名单对照:hanxi 侧持久化只存两枚偏好键(store.go:22-24),无一枚是凭据。
    assert_eq!(facts::BAIGONG_PREF_KEYS, ["activeVersion", "followOnExit"]);
    // 机主裁决本体要留在 facts 供告示消费(明文存 ≠ 回显)。
    assert!(facts::CREDENTIAL_DISCIPLINE.contains("回显"));
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 动作面七条与 served 位:按引擎真实能力写,没有的执行位不许 Wired
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn seven_action_family_with_engine_honest_served_bits() {
    let mut ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "create_shortcut",
            "import_local",
            "open_config_dir",
            "open_dir",
            "open_repo",
            "open_window",
            "terminate_external",
        ],
        "动作面增删必须同步汇报:每一条都有 hanxi RPC 出处与装配根臂(见 spec 注)"
    );
    // open_window 唯一 Unwired:①托盘态按 PID 寻窗必落空(hanxi service.go:445-448
    // hidden 档实证)②SecondInstance 信使在引擎零消费点(guard.rs:838 只认 WinCommand)。
    // **其余六条不许跟着翻 Unwired**(装配根臂都在 bootstrap hosted_action 表),
    // 也不许把 open_window 偷偷翻成 Wired —— 那是假入口(档案 #32)。
    for a in &s().actions {
        let want = if a.id == "open_window" {
            ActionSupport::Unwired
        } else {
            ActionSupport::Wired
        };
        assert_eq!(a.served, want, "{} 的 served 位与引擎现状对不上", a.id);
        assert_eq!(a.scope, ActionScope::Module, "{} 的宾语不是版本", a.id);
    }
    assert_eq!(action("open_window").proof_class, ProofClass::WindowAppears);
    for id in ["terminate_external", "import_local", "create_shortcut"] {
        assert_eq!(
            action(id).proof_class,
            ProofClass::SyncReceipt,
            "{id} 有可回读事实,不许降 Unprovable"
        );
    }
    for id in ["open_dir", "open_config_dir", "open_repo"] {
        assert_eq!(
            action(id).proof_class,
            ProofClass::Unprovable,
            "{id} 无外部事实可对账"
        );
    }
    // 未接线动作的话术也不许把机制说丢:open_window running 档必须点明信使形态。
    assert!(action("open_window")
        .title_for
        .iter()
        .any(|(k, v)| k == "running" && v.contains("信使")));
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 窗口/单实例/启动面:互斥体与信使的取值逐字对 hanxi
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn window_surface_mutex_messenger_match_upstream() {
    assert_eq!(
        s().process.mutex.as_deref(),
        Some("B096F0C1-D105-4EF9-86E1-5E87DA884EA4"),
        "GUID 单源 hanxi probe_windows.go:11-17(实证自上游 src/main.py + Inno AppMutex)"
    );
    // 裸名会话内互斥体:不带 Global\ 前缀 ⇒ SINGLE_INSTANCE_GLOBAL 永不置位。
    assert!(!s()
        .process
        .mutex
        .as_deref()
        .unwrap()
        .starts_with("Global\\"));
    assert!(!s().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL));
    assert!(matches!(
        s().process.messenger,
        Some(Messenger::SecondInstance)
    ));
    // Qt 动态类名:两个寻窗位都是 None(hanxi probe_windows.go:15-17 原注)。
    assert!(s().process.window_class.is_none() && s().process.window_title_like.is_none());
    // GUI 子系统:两枚窗口旗都不设(对照 piik/frpc 的 CLI 双旗)。
    assert!(
        s().process.spawn_flags.is_empty(),
        "bili23 用不上窗口旗:hanxi instance.go:133 原注「无需隐藏控制台窗口」"
    );
    assert!(
        s().process.ready_probe.is_none(),
        "就绪 = 互斥体在场,ReadyProbe 装不下(同 openidea 缺口档)"
    );
    assert!(s().has_main_window);
    assert!(!s().has_stdout_log);
    assert_eq!(
        s().process.grace_ms,
        Some(3_000),
        "hanxi instance.go:42 closeGracePeriod 3s,不是家族默认 2000"
    );
    assert_eq!(s().process.quit_signal, QuitSignal::WindowClose);
    // 上游产品事实数值(投影/告示消费,翻一条即红):两相宽限与就绪上限。
    assert_eq!(facts::CLOSE_GRACE_MS, 3_000);
    assert_eq!(facts::CLEANUP_GRACE_MS, 25_000);
    assert_eq!(facts::READY_TIMEOUT_MS, 30_000);
    assert_eq!(facts::MESSENGER_NAME, "bili23_downloader_single_instance");
    assert_eq!(facts::MUTEX_NAME, s().process.mutex.as_deref().unwrap());
    assert_eq!(
        facts::STATES,
        ["stopped", "starting", "running", "failed", "external"]
    );
    assert_eq!(facts::QUIT_RESULTS, ["exited", "hidden", "windowUp"]);
    assert_eq!(
        facts::CONTROL_ACTIONS,
        ["started", "opened", "external-opened"]
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 9. 数据账:不改道、与上游共享、目录就是 %APPDATA% 那扇门
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn data_stays_upstream_and_shared_flag_is_true() {
    assert_eq!(s().config_dir, "%APPDATA%\\Bili23 Downloader");
    assert!(
        s().process.data_relocate.is_none(),
        "纯托管:没有改道手段可声明"
    );
    assert!(!s().quirks.contains(Quirks::DATA_RELOCATE));
    assert!(!s().quirks.contains(Quirks::ELEVATE));
    assert!(
        s().quirks.contains(Quirks::EXTERNAL_INSTANCES),
        "hanxi 五态 + 5s 轮询 + external 分叉话术(service.go:88-107)"
    );
    assert_eq!(
        s().quirks,
        Quirks::EXTERNAL_INSTANCES,
        "怪癖位多置一条都要先补实证(逐条账见 spec.rs quirks 注)"
    );
    assert!(
        s().data_dir_shared_with_upstream,
        "配置/任务库/登录态与自跑副本同一份(hanxi store.go:15-16 + bili23.ts:206-211)"
    );
    // 常驻两判据:不退闲、默认活过宿主(detached_ok = 授权位,执行面今天不生效)。
    assert_eq!(s().idle_policy, IdlePolicy::Never);
    assert!(!s().idle_requires_window_closed);
    assert!(s().process.detached_ok);
    // 雷达照挂(hanxi 实现了 UpdateChecker;对照 piik 的 radar_opt_out=true)。
    assert!(!s().radar_opt_out);
    assert_eq!(s().update.radar, RadarPolicy::StableOnly);
    assert_eq!(
        s().min_version,
        None,
        "hanxi 没有 minHostedVersion(全目录零命中),别替它发明"
    );
    assert!(s().uninstall_advisory.contains("%APPDATA%"));
    // 退出告示必须与引擎真实行为对账:宽限耗尽的兜底必须说破(拦路石 2)。
    assert!(
        s().quit_advisory.contains("整树终止") && s().quit_advisory.contains("断点续传"),
        "quit_advisory 掩盖了『宽限耗尽会强杀』的引擎事实"
    );
    match &s().source {
        Source::Github { owner, name } => {
            assert_eq!(
                (owner.as_str(), name.as_str()),
                ("ScottSloan", "Bili23-Downloader")
            );
        }
        other => panic!("bili23 的版本源必须是 GitHub 单仓,得 {other:?}"),
    }
    assert_eq!(s().repo_url, facts::REPO_URL);
    assert_eq!(s().shortcut_name, facts::SHORTCUT_NAME);
}

// ─────────────────────────────────────────────────────────────────────────
// 10. 布局三锚点 + 包装层收割账
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn layout_declares_three_anchors_with_wrapper_harvest() {
    let l = &s().layout;
    assert_eq!(l.tree_prefix, "bili23_"); // hanxi manager.go:26-28
    assert_eq!(l.anchor, "Bili23.exe"); // manager.go:19
    assert!(
        l.fallback.is_none(),
        "ResolveExe 只有 dir/Bili23.exe 一条(manager.go:300-303)"
    );
    // 拒装必含件 = 锚点之外两条(逐字对 manager.go:20-21/263-264/439-446 三锚点)。
    assert_eq!(
        l.required,
        vec![
            "_pystand_static.int".to_string(),
            "script/main.py".to_string()
        ]
    );
    // 锚点**不在**落位根:官方 zip 顶层是 Bili23-Downloader/(manager.go:22),
    // 引擎的单层剥壳定位 = hanxi harvestPayloadRoot 的等价物;
    // 翻成 true 会把远程链从第一天起整包拒装(判据防的就是这个手滑)。
    assert!(!l.anchor_at_root);
    assert_eq!(facts::TOP_WRAPPER_DIR, "Bili23-Downloader");
}

// ─────────────────────────────────────────────────────────────────────────
// 11. terminate_external 话术过「有窗档」闸(镜像 bg-app ui_navigation 的判据)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn terminate_external_phrases_pass_the_has_window_gates() {
    // 本家有窗(Qt 主窗/询问框)⇒ 话术必须走"先礼后兵"档:
    // 「默认先请它自行退出、宽限耗尽才强杀」两个必含件都得在场,
    // 而「没有窗口可投」「当场强杀」是无窗档的话,一处都不许出现。
    let ext = action("terminate_external")
        .title_for
        .iter()
        .find(|(k, _)| k == "external")
        .map(|(_, v)| v.as_str())
        .expect("external 档话术必须在场");
    assert!(
        ext.contains("默认先请它自行退出") && ext.contains("宽限耗尽才强杀"),
        "有窗模块没把先礼后兵说清:{ext}"
    );
    assert!(
        !ext.contains("没有窗口可投") && !ext.contains("当场强杀"),
        "有窗模块把自己说成了无窗:{ext}"
    );
    // 多同名实例与"不谎报"纪律(terminate_action.rs 第 3 条):
    assert!(ext.contains("本次只结束你选中的那一个"));
    for (_, v) in &action("terminate_external").title_for {
        assert!(
            !v.contains("已杀掉") && !v.contains("结束成功"),
            "回执话术抢宣布成功:{v}"
        );
    }
    // 下载器特有后果必须点名:在途下载中断 + 可续传(hanxi service.go:481-499)。
    assert!(ext.contains("在途下载") && ext.contains("断点续传"));
}

// ─────────────────────────────────────────────────────────────────────────
// 12. 方言 rpc 投影 = facts 的复读;未知动词的诚实拒绝
// ─────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn dialect_rpc_projections_are_facts_only() {
    use serde_json::json;
    let m = bili23::Bili23;
    let mut strings = Vec::new();

    let av = m.rpc("availability.policy", json!({})).await.unwrap();
    collect_strings(&av, &mut strings);
    assert_eq!(av["disclaimer"], json!(facts::AVAILABILITY_DISCLAIMER));

    let cred = m.rpc("credentials.boundary", json!({})).await.unwrap();
    collect_strings(&cred, &mut strings);
    // 字段名是领域事实(投影的目的就是说清"上游拿哪些字段做了保护");值形不许有。
    assert_eq!(
        cred["secret_fields"]
            .as_array()
            .map(|x| x.len())
            .unwrap_or(0),
        facts::UPSTREAM_SECRET_FIELDS.len()
    );
    assert_eq!(cred["baigong_stores"], json!(false));
    assert!(
        cred["stored_by"].as_str().unwrap().contains("DPAPI"),
        "上游受保护存储的机制必须说对"
    );
    let cjoin = strings.join("\n");
    for name in facts::UPSTREAM_SECRET_FIELDS {
        assert!(
            !cjoin.contains(&format!("{name}=")),
            "投影里出现凭据值形:{name}="
        );
    }

    let q = m.rpc("quit.policy", json!({})).await.unwrap();
    collect_strings(&q, &mut strings);
    assert_eq!(q["upstream_results"].as_array().map(|x| x.len()), Some(3));
    // 与引擎真实行为的差必须在投影里说破(不许拿 hanxi 话术冒充百工现状)。
    assert!(q["baigong_divergence"].as_str().unwrap().contains("兜底"));

    let wf = m.rpc("window.focus.policy", json!({})).await.unwrap();
    collect_strings(&wf, &mut strings);
    assert!(wf["engine_gap"].as_str().unwrap().contains("Unwired"));

    let rp = m.rpc("runtime.policy", json!({})).await.unwrap();
    collect_strings(&rp, &mut strings);
    let il = m.rpc("installed.ledger", json!({})).await.unwrap();
    collect_strings(&il, &mut strings);

    // 承诺禁词在投影话术里同样一处不许出现。
    for bad in facts::FORBIDDEN_AVAILABILITY_CLAIMS {
        assert!(
            !strings.iter().any(|x| x.contains(bad)),
            "投影话术出现承诺禁词「{bad}」"
        );
    }
    // 未知动词:诚实拒绝,不兜假成功(下载/解析动词**不存在**——不内嵌的声明面化身)。
    let err = m
        .rpc("download_video", json!({}))
        .await
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("unknown bili23 dialect method"),
        "动词表越界必须拒:{err}"
    );
    assert_eq!(m.kind(), bg_modules::trait_::ModuleKind::Hosted);
}

// ── 编译期恒言:上游/hanxi 产品事实位翻字即编译不过(突变检测比运行判更早) ──
const _: () = assert!(
    !facts::BAIGONG_STORES_CREDENTIALS,
    "百工不代存凭据(hanxi store.go:11-24 只有两枚偏好键)"
);
const _: () = assert!(
    facts::NO_IDLE_QUIT,
    "hanxi service.go:41-43 明文『没有空闲自动退出』"
);
const _: () = assert!(
    !facts::FOLLOW_ON_EXIT_DEFAULT,
    "store.go:17-18 默认不随宿主退出"
);
const _: () = assert!(
    facts::IMPORT_REFUSED_WHEN_RUNNING && facts::REMOVE_REFUSES_RUNNING,
    "运行中拒导入/拒卸(service.go:271-281/317-331)"
);
