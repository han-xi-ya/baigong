//! 列表层两道新闸(§6.7 第 8/9 条,`ListShapeGates` 波)的判据:
//! - **默认值逐字不变**:nanazip/windterm/piik 三份真实 tag 集,改前(min_version-only)
//!   与改后(三道闸全默认)的候选集必须逐字相同(表驱动,原文进测试输出);
//! - **填闸后可解释**:旧形制/预发布/滚动 `latest`/`android-*`/无摘要 各自出局且
//!   **拒因点名闸名**(Listed/BelowMin/Prerelease/TagShape/Digest 逐档可分辨,
//!   形状照 `bg_modules::nanazip::Rejection`);
//! - **档位序固定**:下限 → 预发布 → 形状 → 摘要,一条 release 只拿第一个拒因,
//!   且判定不依赖列表迭代顺序。
//!
//! fixture 冻结:**2026-12-07 GitHub API**(`/releases?per_page=100`,已剔 draft;
//! 列 = tag 原文、上游 prerelease flag、任一资产是否带 `sha256:<64小写hex>` 官方摘要)。
//! 复跑命令(引这些数字前先重测,踩坑档案 #41):
//! `curl -sS "https://api.github.com/repos/kingToolbox/WindTerm/releases?per_page=100"`
//! 以及 TNTcraftHIM/Piik、M2Team/NanaZip、kunkundi/crossdesk 同款。

use bg_artifact::fetch::{
    gate_releases, gate_releases_detailed, list_verdict, Asset, GateVerdict, Release,
};
use bg_artifact::spec::Spec;

/// 规范形官方摘要(GitHub `digest` 字段原样;64 位小写 hex)。
const OFFICIAL: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
/// 弱摘要(40 位 hex SHA-1):`releaseinfo::digest_grade` 定档 Weak,
/// 填了 `require_official_digest` 时同样出局(只判传输无损,不是信任根)。
const WEAK: &str = "sha1:0123456789abcdef0123456789abcdef0123456789";

/// fixture 行 = (tag 原文, 上游 prerelease flag, 任一资产带官方 sha256 摘要)。
type Row = (&'static str, bool, bool);

fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.to_string(),
        url: format!("https://example.invalid/{name}"),
        browser: None,
        size: Some(1024),
        digest: digest.map(str::to_string),
    }
}

/// 按 `parse_releases_body` 的同款归一构造(version = tag 剥小写 v)。
/// `official` 真 = 带一枚官方摘要资产;假 = 有资产但无摘要(与 windterm 的实测形态同档:
/// **行存在、资产存在、摘要缺失** —— 出局必须点名"无官方摘要",不许说成"没有资产")。
fn release(tag: &str, pre: bool, official: bool) -> Release {
    Release {
        version: tag.trim_start_matches('v').to_string(),
        tag: tag.to_string(),
        pre_release: pre,
        published_at: None,
        assets: vec![asset(
            "pkg.bin",
            if official { Some(OFFICIAL) } else { None },
        )],
        notes: None,
    }
}

fn fixture(rows: &[Row]) -> Vec<Release> {
    rows.iter().map(|(t, p, o)| release(t, *p, *o)).collect()
}

/// 逐字段快照(Debug 全量,含 tag/version/flag/assets):"逐字相同"的比较核。
fn snap(list: &[Release]) -> Vec<String> {
    list.iter().map(|r| format!("{r:?}")).collect()
}

/// **改前参照**:今天的引擎列表层 = 只过 `min_version`
/// (draft 早在 `parse_releases_body` 被剔,不在列表闸的账里)。
fn gate_before_change(spec: &Spec, list: &[Release]) -> Vec<Release> {
    list.iter()
        .filter(|r| !spec.below_min_version(&r.version))
        .cloned()
        .collect()
}

/// 逐 tag 收判定表(同一 tag 断言唯一)。
fn verdicts_by_tag(spec: &Spec, list: &[Release]) -> Vec<(String, GateVerdict)> {
    list.iter()
        .map(|r| (r.tag.clone(), list_verdict(spec, r)))
        .collect()
}

// ── fixture:nazip→见下,windterm/piik/nanazip/crossdesk 真实 tag 集(2026-12-07 API 冻结) ──

/// kingToolbox/WindTerm:32 条非 draft;9 条 prerelease=true;
/// **全部 32 条无任何官方摘要**(§6.7 第 8 条受害名单实测复核)。
const WINDTERM: &[Row] = &[
    ("2.7.0", false, false),
    ("2.7-prerelease-3", true, false),
    ("2.6.0", false, false),
    ("2.7-prerelease-2", true, false),
    ("2.7-prerelease", true, false),
    ("2.6-prerelease", true, false),
    ("2.5.0", false, false),
    ("2.5-prerelease", true, false),
    ("2.4.0", false, false),
    ("2.4-prerelease", true, false),
    ("2.3.0", false, false),
    ("2.3-prerelease", true, false),
    ("2.2", false, false),
    ("2.2-prerelease", true, false),
    ("2.1", false, false),
    ("2.1-prerelease", true, false),
    ("2.0", false, false),
    ("1.9", false, false),
    ("1.8", false, false),
    ("1.7", false, false),
    ("1.6", false, false),
    ("1.5", false, false),
    ("1.4", false, false),
    ("1.3", false, false),
    ("1.2", false, false),
    ("1.1", false, false),
    ("1.0", false, false),
    ("0.93", false, false),
    ("0.92", false, false),
    ("0.91", false, false),
    ("v0.9", false, false),
    ("v0.8", false, false),
];

/// TNTcraftHIM/Piik:53 条,全部 `vX.Y.Z` 形、全部带官方摘要、无预发布;
/// 在册 spec 的 min_version = 1.1.0 ⇒ v1.0.0/v1.0.1 两条走 BelowMin(既有闸)。
const PIK: &[Row] = &[
    ("v2.9.0", false, true),
    ("v2.8.2", false, true),
    ("v2.8.1", false, true),
    ("v2.8.0", false, true),
    ("v2.7.0", false, true),
    ("v2.6.3", false, true),
    ("v2.6.2", false, true),
    ("v2.6.1", false, true),
    ("v2.6.0", false, true),
    ("v2.5.3", false, true),
    ("v2.5.2", false, true),
    ("v2.5.1", false, true),
    ("v2.5.0", false, true),
    ("v2.4.1", false, true),
    ("v2.4.0", false, true),
    ("v2.3.0", false, true),
    ("v2.2.2", false, true),
    ("v2.2.1", false, true),
    ("v2.2.0", false, true),
    ("v2.1.0", false, true),
    ("v2.0.1", false, true),
    ("v2.0.0", false, true),
    ("v1.9.2", false, true),
    ("v1.9.1", false, true),
    ("v1.9.0", false, true),
    ("v1.8.0", false, true),
    ("v1.7.0", false, true),
    ("v1.6.9", false, true),
    ("v1.6.8", false, true),
    ("v1.6.7", false, true),
    ("v1.6.6", false, true),
    ("v1.6.5", false, true),
    ("v1.6.4", false, true),
    ("v1.6.3", false, true),
    ("v1.6.2", false, true),
    ("v1.6.1", false, true),
    ("v1.6.0", false, true),
    ("v1.5.6", false, true),
    ("v1.5.5", false, true),
    ("v1.5.4", false, true),
    ("v1.5.3", false, true),
    ("v1.5.2", false, true),
    ("v1.5.1", false, true),
    ("v1.5.0", false, true),
    ("v1.4.0", false, true),
    ("v1.3.1", false, true),
    ("v1.3.0", false, true),
    ("v1.2.0", false, true),
    ("v1.1.2", false, true),
    ("v1.1.1", false, true),
    ("v1.1.0", false, true),
    ("v1.0.1", false, true),
    ("v1.0.0", false, true),
];

/// M2Team/NanaZip:57 条;前 23 条(6.x/7.x 线)带官方摘要,34 条历史行摘要恒缺;
/// 预发布行里有**四段合规却 flag=true** 的(7.0.1800.0),也有**形状摘要双缺**的
/// (3.5.996)—— 档位序的活教材。
const NANAZIP: &[Row] = &[
    ("7.0.1882.0", false, true),
    ("7.0.1873.0", false, true),
    ("7.0.1843.0", false, true),
    ("7.0.1832.0", false, true),
    ("7.0.1800.0", true, true),
    ("6.5.1800.0", false, true),
    ("7.0.1767.0", true, true),
    ("6.5.1767.0", false, true),
    ("6.5.1750.0", false, true),
    ("6.5.1749.0", true, true),
    ("6.5.1742.0", true, true),
    ("6.0.1742.0", false, true),
    ("6.0.1711.0", false, true),
    ("6.0.1701.0", false, true),
    ("6.0.1698.0", false, true),
    ("6.0.1691.0", false, true),
    ("6.0.1650.0", false, true),
    ("6.5.1638.0", true, true),
    ("6.0.1638.0", false, true),
    ("6.0.1632.0", false, true),
    ("6.0.1630.0", true, true),
    ("6.0.1621.0", true, true),
    ("6.0.1461.0", true, true),
    ("5.1.1263.0", true, false),
    ("5.0.1263.0", false, false),
    ("5.1.1252.0", true, false),
    ("5.0.1252.0", false, false),
    ("5.0.1250.0", false, false),
    ("5.0.1243.0", true, false),
    ("5.0.1215.0", true, false),
    ("5.0.1188.0", true, false),
    ("3.1.1080.0", false, false),
    ("3.5.1000.0", true, false),
    ("3.0.1000.0", false, false),
    ("3.5.996", true, false),
    ("3.0.996", false, false),
    ("3.0.756", true, false),
    ("2.1.451", true, false),
    ("2.0.450", false, false),
    ("2.0.396", false, false),
    ("2.0.376", true, false),
    ("2.0.313", true, false),
    ("1.2.253", true, false),
    ("1.2", false, false),
    ("1.2-Preview4", true, false),
    ("1.1+ServicingUpdate1-Preview3", true, false),
    ("1.1+ServicingUpdate1-Preview2", true, false),
    ("1.1+ServicingUpdate1-Preview1", true, false),
    ("1.1", false, false),
    ("1.1-Preview2-Update1", true, false),
    ("1.1-Preview2", true, false),
    ("1.1-Preview1", true, false),
    ("1.0", false, false),
    ("1.0-Preview4", true, false),
    ("1.0-Preview3", true, false),
    ("1.0-Preview2", true, false),
    ("1.0-Preview1", true, false),
];

/// kunkundi/crossdesk:57 条,全部带官方摘要、GitHub 预发布 flag 恒 false ——
/// 滚动 `latest`(实测挂 **528 个资产**)与 `android-*` **只能被形状闸挡住**,
/// flag 路径对它们无效(这就是第 9 条要形状闸的实证)。
const CROSSDESK: &[Row] = &[
    ("v1.7.8-20261201", false, true),
    ("v1.7.8-1-20261201", false, true),
    ("latest", false, true),
    ("v1.7.7-20261124", false, true),
    ("v1.7.6-20261112", false, true),
    ("v1.7.5-20261104", false, true),
    ("v1.7.4-20261030", false, true),
    ("v1.7.3-20261026", false, true),
    ("v1.7.3-1-20261026", false, true),
    ("v1.7.2-20261022", false, true),
    ("v1.7.1-20261019", false, true),
    ("v1.7.0-20261014", false, true),
    ("v1.6.1-20261010", false, true),
    ("android-v1.6.0-20261002", false, true),
    ("v1.6.0-20260930", false, true),
    ("v1.5.3-20260927", false, true),
    ("v1.5.2-20260924", false, true),
    ("v1.5.1-1-20260917", false, true),
    ("v1.5.1-20260917", false, true),
    ("v1.5.0-20260907", false, true),
    ("v1.4.3-20260827", false, true),
    ("v1.4.2-20260803", false, true),
    ("v1.4.1-20260728", false, true),
    ("v1.4.0-20260727", false, true),
    ("v1.3.7-20260719", false, true),
    ("v1.3.6-20260529", false, true),
    ("v1.3.5-20260528-8f3959e", false, true),
    ("v1.3.4-20260507-a3aedcb", false, true),
    ("v1.3.3-20260428-b7a031b", false, true),
    ("v1.3.2-20260414-ecbec4d", false, true),
    ("v1.3.1-20260320-f7f62c5", false, true),
    ("v1.3.0-20260310-b230b85", false, true),
    ("v1.2.4-20260213-42506b8", false, true),
    ("v1.2.3-20260212-103b837", false, true),
    ("v1.2.2-20260211-957792a", false, true),
    ("v1.2.1-20260205-2e8ce6a", false, true),
    ("v1.2.0-20251230-78c82f7", false, true),
    ("v1.1.14-20251210-b2654ea", false, true),
    ("v1.1.13-20251209-58c24b7", false, true),
    ("v1.1.12-20251206-1f6a218", false, true),
    ("v1.1.11-20251128-feb9f2f", false, true),
    ("v1.1.10-20251128-f6eda34", false, true),
    ("v1.1.9-20251128-5d9a0a3", false, true),
    ("v1.1.8-20251128-3d8249b", false, true),
    ("v1.1.7-20251127-a964c6b", false, true),
    ("v1.1.6-20251127-239da37", false, true),
    ("v1.1.5-20251125-7c940d6", false, true),
    ("v1.1.4-20251124-2188adb", false, true),
    ("v1.1.3-20251123-51409e1", false, true),
    ("v1.1.2-20251121-07c7c7f", false, true),
    ("v1.1.1-20251114-53a41a6", false, true),
    ("v1.1.0-beta-e9ced9f", false, true),
    ("v1.0.4-beta-e269a7f", false, true),
    ("v1.0.3-beta-b3132db", false, true),
    ("v1.0.2-beta-495d179", false, true),
    ("v1.0.1-beta-cba644f", false, true),
    ("v1.0.0", false, true),
];

// ── 1. 默认值 = 现状:三份真实 tag 集改前改后**逐字相同**(表驱动) ──

#[test]
fn default_flags_keep_real_tag_sets_verbatim() {
    // 参照系"改前" = 今天的引擎列表层行为(min_version-only)。
    // 两道新闸的默认值必须让"改后"与它**逐字节**相等 —— 在册 15 家零行为变化的表驱动判据。
    // "字段本身存在"也钉住:同一组真实数据各跑两遍 ——
    // ① 走 `..Default::default()` 的默认出口(默认值等于现状);
    // ② 像在册 15 家 spec 字面量那样**显式**填 tag_glob: None / require_official_digest: false
    //    (构造点被迫表态后的默认档)。两条路径都必须与"改前"逐字相同,
    //    否则"默认 = 现状"只是注释谎话(2026-12-07 加字段弄红整棵树的那课)。
    let cases: &[(&str, &[Row], Option<&str>)] = &[
        ("windterm", WINDTERM, None),
        ("piik", PIK, Some("1.1.0")),
        ("nanazip", NANAZIP, None),
    ];
    let mut report = String::new();
    for (name, rows, min) in cases {
        // 改前参照(与字段是否存在无关:那是"没有这两枚字段时"的引擎)
        let proto = Spec {
            id: name,
            min_version: min.map(str::to_string),
            ..Default::default()
        };
        let list = fixture(rows);
        let before = snap(&gate_before_change(&proto, &list));
        // 路径 ①:默认出口
        let after_default = snap(&gate_releases(&proto, list.clone()));
        assert_eq!(
            before, after_default,
            "{name}: 默认值下改前改后候选集必须逐字相同"
        );
        // 路径 ②:显式默认值(在册 15 家 spec 字面量今天的形状)
        let explicit = Spec {
            id: proto.id,
            min_version: proto.min_version.clone(),
            tag_glob: None,
            require_official_digest: false,
            ..Default::default()
        };
        let after_explicit = snap(&gate_releases(&explicit, list.clone()));
        assert_eq!(
            before, after_explicit,
            "{name}: 显式填默认值的构造点也必须逐字不变(字段存在≠行为变化)"
        );
        let (kept, rejected) = gate_releases_detailed(&proto, list);
        assert_eq!(
            snap(&kept),
            before,
            "{name}: detailed 的入列侧必须=改前候选集"
        );
        for r in &rejected {
            assert_eq!(
                r.1,
                GateVerdict::BelowMin,
                "{name}: 默认闸下只许既有下限档出拒因,出现 {:?}",
                r.1
            );
        }
        report.push_str(&format!(
            "{name}: in {} -> out {}(逐字一致;rejected={})\n",
            rows.len(),
            kept.len(),
            rejected.len()
        ));
    }
    // piik 的既有下限账(v1.0.0/v1.0.1 两条)不因新闸改写档位
    let (kept, rejected) = gate_releases_detailed(
        &Spec {
            id: "piik",
            min_version: Some("1.1.0".into()),
            ..Default::default()
        },
        fixture(PIK),
    );
    assert_eq!(kept.len(), 51);
    let rejected: Vec<(&str, GateVerdict)> =
        rejected.iter().map(|(r, v)| (r.tag.as_str(), *v)).collect();
    assert_eq!(
        rejected,
        vec![
            ("v1.0.1", GateVerdict::BelowMin),
            ("v1.0.0", GateVerdict::BelowMin),
        ],
        "下限档的出局行必须原样可数,档位必须是 BelowMin"
    );
    eprint!("{report}");
}

// ── 2. 形状闸:旧形制/预发布/滚动 latest/android-* 各自被挡且拒因可分辨 ──

#[test]
fn shape_gate_blocks_old_forms_and_prereleases_windterm_real() {
    let spec = Spec {
        id: "windterm",
        // hanxi remote.go:58-60 `^\d+\.\d+\.\d+$` 的 glob 可表达档(实测 tag 集上逐条同判)
        tag_glob: Some("*.*.*".into()),
        ..Default::default()
    };
    let list = fixture(WINDTERM);
    let v = verdicts_by_tag(&spec, &list);
    let count = |want: GateVerdict| v.iter().filter(|(_, x)| *x == want).count();
    assert_eq!(
        count(GateVerdict::Listed),
        5,
        "只留 2.7.0/2.6.0/2.5.0/2.4.0/2.3.0"
    );
    assert_eq!(
        count(GateVerdict::Prerelease),
        9,
        "9 条预发布行必须点名预发布"
    );
    assert_eq!(count(GateVerdict::TagShape), 18, "18 条旧形制必须点名形状");
    assert_eq!(count(GateVerdict::Digest), 0, "没填摘要闸就不许出摘要档");
    for (tag, want) in [
        ("2.7.0", GateVerdict::Listed),
        ("2.7-prerelease-3", GateVerdict::Prerelease), // flag=true:预发布档先于形状(形状也中不了)
        ("2.2", GateVerdict::TagShape),                // 两段旧形
        ("0.93", GateVerdict::TagShape),
        ("v0.8", GateVerdict::TagShape), // 带 v 早期形(min_version 会误伤,形状档才点名得对)
    ] {
        let got = v
            .iter()
            .find(|(t, _)| t == tag)
            .unwrap_or_else(|| panic!("{tag} 在集内"));
        assert_eq!(got.1, want, "{tag} 的拒因档位不符");
    }
}

#[test]
fn shape_gate_blocks_rolling_latest_and_android_crossdesk_real() {
    let spec = Spec {
        id: "crossdesk",
        tag_glob: Some("v*.*.*".into()),
        ..Default::default()
    };
    let list = fixture(CROSSDESK);
    let v = verdicts_by_tag(&spec, &list);
    let count = |want: GateVerdict| v.iter().filter(|(_, x)| *x == want).count();
    // 实测 528 资产的滚动 latest:GitHub flag=false,预发布路数对它无效 ——
    // 只有形状闸能出局,且拒因必须是形状
    assert_eq!(
        v.iter().find(|(t, _)| t == "latest").unwrap().1,
        GateVerdict::TagShape,
        "滚动 latest 必须被形状闸挡下(528 资产行不许当版本列)"
    );
    assert_eq!(
        v.iter()
            .find(|(t, _)| t == "android-v1.6.0-20261002")
            .unwrap()
            .1,
        GateVerdict::TagShape,
        "android-* 平台前缀必须被形状闸挡下"
    );
    assert_eq!(count(GateVerdict::TagShape), 2);
    assert_eq!(
        count(GateVerdict::Prerelease),
        0,
        "本家 flag 恒 false,预发布档零对象"
    );
    assert_eq!(count(GateVerdict::Listed), 55);
    // glob 表达力的账如实钉死:`v1.1.0-beta-*` flag=false 且形似规范版,
    // 单枚 v*.*.* 挡不住(方言层/更紧的声明位才谈得上);今天登记限制,不许悄悄算漏网。
    for (tag, want) in [
        ("v1.7.8-20261201", GateVerdict::Listed),
        ("v1.0.0", GateVerdict::Listed),
        ("v1.1.0-beta-e9ced9f", GateVerdict::Listed),
    ] {
        let got = v
            .iter()
            .find(|(t, _)| t == tag)
            .unwrap_or_else(|| panic!("{tag} 在集内"));
        assert_eq!(got.1, want, "{tag}: {want:?} 预期落空(形状表达力账)");
    }
}

#[test]
fn shape_gate_falls_back_to_version_for_tagless_site_rows() {
    // 站点来源 tag 空(无 tag 概念):形状判据回落归一化值,与 nanazip::stable_candidate 同形
    let spec = Spec {
        id: "site",
        tag_glob: Some("*.*.*".into()),
        ..Default::default()
    };
    let mut ok = release("4.2.0", false, true);
    ok.tag.clear();
    let mut bad = release("4.2", false, true);
    bad.tag.clear();
    assert_eq!(list_verdict(&spec, &ok), GateVerdict::Listed);
    assert_eq!(list_verdict(&spec, &bad), GateVerdict::TagShape);
}

// ── 3. 摘要必需档:无官方摘要出局且拒因点名"无官方摘要",不许伪装成"没有资产" ──

#[test]
fn digest_gate_names_no_official_digest_not_missing_asset() {
    let spec = Spec {
        id: "windterm",
        require_official_digest: true,
        ..Default::default()
    };
    let list = fixture(WINDTERM);
    let (kept, rejected) = gate_releases_detailed(&spec, list.clone());
    assert!(
        kept.is_empty(),
        "windterm 实测全缺官方摘要 ⇒ 填档位即整体出局"
    );
    assert_eq!(rejected.len(), 32);
    for (r, v) in &rejected {
        assert_eq!(*v, GateVerdict::Digest, "{r:?} 必须出摘要档");
        let p = v.phrase();
        assert!(p.contains("摘要"), "拒因必须点名摘要洞: {p:?}");
        assert!(!p.contains("资产"), "拒因不许洗成资产洞: {p:?}");
    }
    // 零资产行:摘要洞就是摘要洞,不许说成"没有资产"(静默少几条的同族伪装)
    let mut empty_assets = release("9.9.9", false, true);
    empty_assets.assets.clear();
    assert_eq!(list_verdict(&spec, &empty_assets), GateVerdict::Digest);
    assert_eq!(GateVerdict::Digest.phrase(), "无官方摘要,不入列表");
    // 弱摘要(SHA-1)同样出局:只判传输无损,不是信任根
    let mut weak = release("8.0.0", false, false);
    weak.assets = vec![asset("pkg.bin", Some(WEAK))];
    assert_eq!(list_verdict(&spec, &weak), GateVerdict::Digest);
    // 官方摘要行过闸;默认位下弱/缺摘要行**仍可安装**(现状,降级展示)
    let good = release("7.0.0", false, true);
    assert_eq!(list_verdict(&spec, &good), GateVerdict::Listed);
    let off = Spec {
        id: "windterm",
        ..Default::default()
    };
    assert_eq!(list_verdict(&off, &weak), GateVerdict::Listed);
    assert_eq!(list_verdict(&off, &empty_assets), GateVerdict::Listed);
}

// ── 4. 两道闸同时填:档位序固定(下限→预发布→形状→摘要),判定与迭代顺序无关 ──

#[test]
fn combined_gates_partition_nanazip_real_with_fixed_precedence() {
    // nanazip 实测集上四档齐活:预发布行里有形状/摘要双缺的(3.5.996),
    // 形状坏行里有缺摘要的(3.0.996)—— 拒因取谁必须由档位序定死。
    let spec = Spec {
        id: "nanazip",
        tag_glob: Some("*.*.*.*".into()),
        require_official_digest: true,
        ..Default::default()
    };
    let list = fixture(NANAZIP);
    let v = verdicts_by_tag(&spec, &list);
    let count = |want: GateVerdict| v.iter().filter(|(_, x)| *x == want).count();
    assert_eq!(count(GateVerdict::Listed), 15);
    assert_eq!(count(GateVerdict::Prerelease), 31);
    assert_eq!(count(GateVerdict::TagShape), 6);
    assert_eq!(count(GateVerdict::Digest), 5);
    for (tag, want) in [
        // 预发布先于形状与摘要:四段+有摘要但 flag=true 的行仍是 Prerelease
        ("7.0.1800.0", GateVerdict::Prerelease),
        ("3.5.996", GateVerdict::Prerelease),
        // 形状先于摘要:段数不够又缺摘要的行报形状,不报摘要
        ("3.0.996", GateVerdict::TagShape),
        ("2.0.450", GateVerdict::TagShape),
        // 四段合规但历史行无摘要:点名摘要
        ("5.0.1263.0", GateVerdict::Digest),
        ("3.1.1080.0", GateVerdict::Digest),
        ("7.0.1882.0", GateVerdict::Listed),
    ] {
        let got = v
            .iter()
            .find(|(t, _)| t == tag)
            .unwrap_or_else(|| panic!("{tag} 在集内"));
        assert_eq!(got.1, want, "{tag}: 档位序判据不符");
    }
    // 判定不依赖迭代顺序:原序、反序各判一次,同一 tag 同一档位
    let mut rev = fixture(NANAZIP);
    rev.reverse();
    let vr = verdicts_by_tag(&spec, &rev);
    let mut a: Vec<(String, GateVerdict)> = v;
    let mut b: Vec<(String, GateVerdict)> = vr;
    a.sort();
    b.sort();
    assert_eq!(a, b, "逐条判定必须与列表顺序无关");
    // gate_releases 仍 = detailed 的入列侧投影
    let (kept, _) = gate_releases_detailed(&spec, fixture(NANAZIP));
    assert_eq!(snap(&gate_releases(&spec, fixture(NANAZIP))), snap(&kept));
}

#[test]
fn verdict_order_matrix_belowmin_prerelease_tagshape_digest() {
    // 一行同时踩多道闸:拒因取档位序第一档(下限 → 预发布 → 形状 → 摘要)。
    let all = Spec {
        id: "matrix",
        min_version: Some("1.1.0".into()),
        tag_glob: Some("v*.*.*".into()),
        require_official_digest: true,
        ..Default::default()
    };
    let rows: Vec<(Release, GateVerdict)> = vec![
        // 下限∧预发布同时中 → BelowMin
        (release("v1.0.0-beta", true, false), GateVerdict::BelowMin),
        // 预发布∧形状∧摘要三中 → Prerelease(nanazip 三重闸同序)
        (release("v2.0.0-beta", true, false), GateVerdict::Prerelease),
        // 形状∧摘要双中 → TagShape
        (release("v2.0-beta", false, false), GateVerdict::TagShape),
        // 只剩摘要洞 → Digest
        (release("v2.0.0", false, false), GateVerdict::Digest),
        // 全过 → Listed
        (release("v3.0.0", false, true), GateVerdict::Listed),
    ];
    for (r, want) in &rows {
        assert_eq!(list_verdict(&all, r), *want, "{:?} 档位序判据不符", r.tag);
    }
    // 反序输入逐条档位不变(判定不依赖迭代顺序;行序不同,档位归属相同)
    let list: Vec<Release> = rows.iter().map(|(r, _)| r.clone()).collect();
    let mut rev = list.clone();
    rev.reverse();
    for (r, want) in &rows {
        let got_rev = list_verdict(
            &all,
            rev.iter().find(|x| x.tag == r.tag).expect("反序集内同 tag"),
        );
        assert_eq!(got_rev, *want, "{} 反序档位必须与正序同判", r.tag);
    }
    // detailed 的入列侧与 gate_releases 投影一致(两函数不分家)
    let (kept, rejected) = gate_releases_detailed(&all, list.clone());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].tag, "v3.0.0");
    assert_eq!(rejected.len(), 4);
    assert_eq!(snap(&gate_releases(&all, list)), snap(&kept));
}

// ── 5. 拒因表本身可分辨(逐档一短语,拒因不空、不重) ──

#[test]
fn rejection_phrases_are_distinguishable() {
    let all = [
        GateVerdict::BelowMin,
        GateVerdict::Prerelease,
        GateVerdict::TagShape,
        GateVerdict::Digest,
    ];
    assert_eq!(GateVerdict::Listed.phrase(), "");
    assert!(all.iter().all(|v| !v.phrase().is_empty()));
    let mut phrases: Vec<&str> = all.iter().map(|v| v.phrase()).collect();
    phrases.sort();
    phrases.dedup();
    assert_eq!(phrases.len(), all.len(), "每道闸的拒因必须两两可分辨");
}
