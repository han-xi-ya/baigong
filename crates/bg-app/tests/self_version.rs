//! C14 回归闸(离线,零网络):百工自身版本可见面 + 自检有无新版。
//!
//! 钉的失败模式(档案 #17/#18:收下不校验、把"无从判定"说成"已是最新"):
//! - 版本单源漂移(界面常量 / HTTP UA / build.rs 生成的 .rc、.res 必须同一个号);
//! - VERSION_INFO 里塞伪造字段(公司/版权/商标机主没声明过就不许出现);
//! - 判新的段数与 `v` 前缀噪声(`versioncmp` 补零语义:1.2 == 1.2.0 == 1.2.0.0);
//! - **不可达 / 空列表 / 比不了** 三档被折算成"已是最新"。
//!
//! exe 里真有没有版本号(`①` 的最终证据)是链接器与 PE 的事,离线测不了,靠
//! `powershell (Get-Item target/release/baigong.exe).VersionInfo` 人证;本闸退而解
//! `build.rs` 产出的 .res 字节,证明"喂给链接器的那份资源"里字段与数字都对。

use bg_app::selfupdate::{self, Status};
use bg_artifact::fetch::{Asset, Release};

// ============================================================ 版本单源

/// 版本只有一个家:`bg_kernel::VERSION`(投影自 workspace `CARGO_PKG_VERSION`)。
/// 自检面取到的必须是同一个串。
#[test]
fn version_has_a_single_source() {
    assert_eq!(
        bg_kernel::VERSION,
        env!("CARGO_PKG_VERSION"),
        "bg_kernel::VERSION 不再是 CARGO_PKG_VERSION 的投影 = 抄了第二份数字"
    );
    assert_eq!(
        selfupdate::current_version(),
        bg_kernel::VERSION,
        "自检面必须走 bg_kernel::VERSION,不许各读各的"
    );
    // UA / 资产名模板 / tag 形制这三处"脸"是否也还是同一个号,见
    // `all_five_version_faces_carry_the_same_number`(读源码文本判,别在这里再抄一份)。
}

/// build.rs 生成的 .rc:品牌串必须逐字来自 `bg_kernel::PRODUCT`,版本串来自单源,
/// 且**不出现**未经机主声明的伪造字段。
#[test]
fn generated_rc_matches_product_identity_and_version() {
    // windows-msvc 构建**必须**给出 .rc 路径(build.rs 在探 rc.exe 之前就先落盘 .rc,
    // 所以只有非 msvc 目标才会没有);别的平台才允许跳过。
    #[cfg(all(windows, target_env = "msvc"))]
    let rc_path: Option<&str> = Some(env!("BAIGONG_RC"));
    #[cfg(not(all(windows, target_env = "msvc")))]
    let rc_path: Option<&str> = option_env!("BAIGONG_RC");
    let Some(rc_path) = rc_path else {
        eprintln!("非 windows-msvc 目标:build.rs 不生成 .rc,跳过");
        return;
    };
    let rc = std::fs::read_to_string(rc_path)
        .unwrap_or_else(|e| panic!("读 build.rs 产物失败 {rc_path}: {e}"));
    let p = bg_kernel::PRODUCT;
    let v = bg_kernel::VERSION;
    let (en, exe) = (p.name_en, p.exe);

    for want in [
        format!("VALUE \"ProductName\", \"{en}\""),
        format!("VALUE \"FileDescription\", \"{en}\""),
        format!("VALUE \"OriginalFilename\", \"{exe}\""),
        format!("VALUE \"FileVersion\", \"{v}\""),
        format!("VALUE \"ProductVersion\", \"{v}\""),
    ] {
        assert!(
            rc.contains(&want),
            ".rc 缺这行(或与 PRODUCT/版本单源不符): {want}\n{rc}"
        );
    }
    // FILEVERSION 四段数字与版本串同源(1.2 → 1,2,0,0 的补零语义)
    let core = v.split(['-', '+']).next().unwrap_or(v);
    let mut parts = core.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    let quad = format!(
        "FILEVERSION {a},{b},{c},{d}",
        a = parts.next().unwrap_or(0),
        b = parts.next().unwrap_or(0),
        c = parts.next().unwrap_or(0),
        d = parts.next().unwrap_or(0),
    );
    assert!(
        rc.contains(&quad),
        ".rc 的数字段与版本串不符,期望含 `{quad}`:\n{rc}"
    );

    // 伪造面红线:没声明过的字段一律不许出现
    for forbidden in [
        "CompanyName",
        "LegalCopyright",
        "LegalTrademarks",
        "SpecialBuild",
    ] {
        assert!(
            !rc.contains(forbidden),
            "VERSION_INFO 出现了未经机主声明的字段 {forbidden}(伪造口径)"
        );
    }
    // 中文品牌不进资源(rc.exe 的代码页判定不可靠),但必须留痕说明
    assert!(
        rc.contains(&format!("name_cn = {}", p.name_cn)),
        ".rc 头注未点明 name_cn 的去向"
    );
}

/// build.rs 编出的 .res 字节里,VS_FIXEDFILEINFO 的数字与产品串必须与单源一致。
/// `BAIGONG_WINRES = embedded` 时必测;环境没有 rc.exe 才允许跳过,且跳过必须说原因。
#[test]
fn generated_res_carries_the_same_version() {
    let stamp = option_env!("BAIGONG_WINRES").unwrap_or("unknown");
    if stamp != "embedded" {
        // 非 msvc 目标 / 本机无 rc.exe:不判红,但把事实打在输出里(不许静默通过)
        eprintln!("VERSION_INFO 未注入(BAIGONG_WINRES = {stamp}),.res 复核跳过");
        return;
    }
    let Some(res_path) = option_env!("BAIGONG_RES") else {
        panic!("BAIGONG_WINRES = embedded 却没有 BAIGONG_RES:build.rs 的回传断了");
    };
    let bytes = std::fs::read(res_path).unwrap_or_else(|e| panic!("读 {res_path}: {e}"));
    assert!(
        bytes.windows(4).any(|w| w == [0xff, 0xff, 0x10, 0x00]),
        ".res 里没有 RT_VERSION(类型序号 16)条目"
    );
    let at = bytes
        .windows(4)
        .position(|w| w == [0xbd, 0x04, 0xef, 0xfe])
        .expect(".res 里没有 VS_FIXEDFILEINFO 签名 0xFEEF04BD");
    let word = |off: usize| -> u32 {
        let s = at + off;
        u32::from_le_bytes(bytes[s..s + 4].try_into().expect("VS_FIXEDFILEINFO 截断"))
    };
    assert_eq!(word(4), 0x0001_0000, "dwStrucVersion 必须是 1.0");

    let core = bg_kernel::VERSION.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    let mut q = [0u32; 4];
    for (i, v) in parts.by_ref().take(4).enumerate() {
        q[i] = v;
    }
    let packed = [(q[0] << 16) | q[1], (q[2] << 16) | q[3]];
    assert_eq!(
        [word(8), word(12)],
        packed,
        ".res 里的 FileVersion 数字与版本单源不符"
    );
    assert_eq!(
        [word(16), word(20)],
        packed,
        ".res 里的 ProductVersion 数字与版本单源不符"
    );

    // 串表按 UTF-16LE 存,故检 UTF-16 字节序列
    let utf16 = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(|c| c.to_le_bytes()).collect() };
    for (label, needle) in [
        ("ProductName", utf16(bg_kernel::PRODUCT.name_en)),
        ("OriginalFilename", utf16(bg_kernel::PRODUCT.exe)),
        ("版本串", utf16(bg_kernel::VERSION)),
        ("FileVersion 键", utf16("FileVersion")),
        ("ProductVersion 键", utf16("ProductVersion")),
    ] {
        assert!(contains_sub(&bytes, &needle), ".res 的串表里找不到 {label}");
    }
}

fn contains_sub(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

// ============================================================ 判新档位

fn asset(name: &str) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://example.invalid/{name}"),
        browser: None,
        size: Some(1),
        digest: None,
    }
}

fn rel(tag: &str, version: &str, pre: bool, assets: usize) -> Release {
    // 第 0 个资产**按形制命名**(`self_asset_name` 派生,测试里也不写第二个资产名字面量),
    // 其余是"挂了但不算数"的旁支;这样 `assets: 1` 的旧用例测的仍是"有可装包"那一档。
    let names: Vec<String> = (0..assets)
        .map(|i| {
            if i == 0 {
                selfupdate::self_asset_name(version)
            } else {
                format!("extra-{version}-{i}.zip")
            }
        })
        .collect();
    rel_named(
        tag,
        version,
        pre,
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}

/// 逐字指定资产名单的 Release 构造器(形制判据的用例用它)。
fn rel_named(tag: &str, version: &str, pre: bool, names: &[&str]) -> Release {
    Release {
        tag: tag.into(),
        version: version.into(),
        pre_release: pre,
        assets: names.iter().map(|n| asset(n)).collect(),
        ..Default::default()
    }
}

fn ok(list: Vec<Release>) -> Result<Vec<Release>, String> {
    Ok(list)
}

/// 同版(含 `v` 前缀)、两段/三段/四段的补零噪声、远端更旧 —— 一律"已是最新"。
#[test]
fn same_or_older_is_uptodate() {
    let cases: Vec<(&str, Vec<Release>)> = vec![
        ("1.2.3", vec![rel("v1.2.3", "1.2.3", false, 1)]),
        ("1.2.3", vec![rel("1.2.3", "1.2.3", false, 1)]),
        // 段数噪声:1.2 == 1.2.0 == 1.2.0.0(versioncmp 缺段补零)
        ("1.2", vec![rel("v1.2.0", "1.2.0", false, 1)]),
        ("1.2.0", vec![rel("1.2.0.0", "1.2.0.0", false, 1)]),
        ("1.2.0.0", vec![rel("v1.2", "1.2", false, 1)]),
        // 远端更旧(含次位数位:1.10 > 1.9,别按字符串比)
        ("1.10.0", vec![rel("v1.9.9", "1.9.9", false, 2)]),
        ("2.0.0", vec![rel("v1.99.9", "1.99.9", false, 1)]),
    ];
    for (cur, list) in cases {
        let rep = selfupdate::classify(cur, ok(list.clone()));
        assert_eq!(
            rep.status,
            Status::UpToDate,
            "当前 {cur} vs 远端 {:?} 该判已是最新,实得 {:?}({:?})",
            list.iter().map(|r| &r.tag).collect::<Vec<_>>(),
            rep.status,
            rep.reason
        );
        assert_eq!(rep.has_update, Some(false), "{cur} 不该点亮新版");
        assert!(rep.determinate_latest(), "UpToDate 必须有可比对的 latest");
    }
}

/// 远端更高 → 有新版;同一条 Release 没挂资产 → 换一档说"有新版但没东西可下"。
#[test]
fn newer_remote_is_update_available_asset_shape_is_its_own_tier() {
    let rep = selfupdate::classify(
        "0.0.1",
        ok(vec![
            rel("v0.9.0", "0.9.0", false, 3),
            rel("v0.5.0", "0.5.0", false, 1),
        ]),
    );
    assert_eq!(rep.status, Status::UpdateAvailable);
    assert_eq!(rep.has_update, Some(true));
    assert_eq!(rep.latest.as_deref(), Some("0.9.0"));
    assert_eq!(rep.latest_tag.as_deref(), Some("v0.9.0"));
    // 链接必须挂在派生的仓库页之下(测试里也不写第二个仓库字面量),且逐字带上原 tag
    let page = rep.release_url.expect("带 v 的 tag 该拼出 Release 页");
    assert!(
        page.starts_with(&selfupdate::repo_page()),
        "Release 页不在仓库页下: {page}"
    );
    assert!(
        page.ends_with("/releases/tag/v0.9.0"),
        "路径形态或 tag 前缀还原不对: {page}"
    );

    // 候选取最大值,不赌 fetch 的降序:乱序输入也得挑对那条
    let rep = selfupdate::classify(
        "1.0.0",
        ok(vec![
            rel("v1.5.0", "1.5.0", false, 1),
            rel("v2.0.0", "2.0.0", false, 1),
            rel("v1.9.0", "1.9.0", false, 1),
        ]),
    );
    assert_eq!(rep.latest.as_deref(), Some("2.0.0"));

    // 无资产档:真相是"有新版",但装不了,且仍给网页链接
    let rep = selfupdate::classify("0.0.1", ok(vec![rel("v9.9.9", "9.9.9", false, 0)]));
    assert_eq!(rep.status, Status::UpdateNoAsset);
    assert_eq!(rep.has_update, Some(true), "有新版这个事实仍然成立");
    assert!(rep.reason.is_some(), "无资产必须说清原因,不静默");
    assert!(
        rep.release_url.is_some(),
        "没有资产也要给能打开的 Release 页"
    );
}

/// **不可达与空列表是两种事实,且都不许冒充"已是最新"**(档案 #18 的病根)。
#[test]
fn unreachable_and_empty_are_distinct_and_never_claim_latest() {
    let down = selfupdate::classify(
        "0.0.1",
        Err("https://api.github.com/...: connection refused".into()),
    );
    let empty = selfupdate::classify("0.0.1", ok(vec![]));
    assert_eq!(down.status, Status::Unreachable);
    assert_eq!(empty.status, Status::EmptyRelease);
    assert_ne!(down.status, empty.status, "两种事实挤一档 = 谎报");
    assert_ne!(down.status, Status::UpToDate);
    assert_ne!(empty.status, Status::UpToDate);
    for rep in [&down, &empty] {
        assert_eq!(
            rep.has_update, None,
            "不可判必须 null,不许 false 冒充\"已是最新\""
        );
        assert!(!rep.determinate_latest());
        assert!(rep.reason.is_some(), "回执要带得出原因: {:?}", rep.status);
        assert!(!rep.determinate(), "{:?} 不足以断言有无新版", rep.status);
    }
    assert_eq!(down.label, "远端不可达,无法判断");
    assert_eq!(empty.label, "远端没有任何版本记录");
    assert_ne!(down.label, empty.label, "屏上话术也不许同文");
    assert!(
        down.reason
            .as_deref()
            .is_some_and(|r| r.contains("connection refused")),
        "原始错文要原样带出"
    );
}

/// 取到数据但比不了(版本串全都解析不了 / 当前版本串自己坏了)→ Indeterminate,
/// 同样不许折算成"已是最新"。
#[test]
fn unparsable_data_is_indeterminate_not_uptodate() {
    let rep = selfupdate::classify(
        "0.0.1",
        ok(vec![rel("nightly-2026", "nightly-2026", false, 1)]),
    );
    assert_eq!(rep.status, Status::Indeterminate);
    assert_eq!(rep.has_update, None);

    // 当前版本自己坏了(理论形状,现实里来自 Cargo.toml 的怪写法)
    let rep = selfupdate::classify("weird?", ok(vec![rel("v1.0.0", "1.0.0", false, 1)]));
    assert_eq!(rep.status, Status::Indeterminate);
    assert_eq!(rep.has_update, None);
    assert!(rep.reason.as_deref().is_some_and(|r| r.contains("weird?")));

    // 远端只有预发布:按 stable 口径不计新版,但必须留痕,不能静默吞掉
    let rep = selfupdate::classify(
        "0.0.1",
        ok(vec![rel("v9.0.0-beta.1", "9.0.0-beta.1", true, 1)]),
    );
    assert_eq!(rep.status, Status::UpToDate);
    assert!(
        rep.reason.is_some(),
        "预发布被摊平这件事必须写在回执里(不静默)"
    );
}

/// 下载页链接:tag 为空不拼、回验不过不拼(与 `host_view::release_page_url` 同三条判据)。
#[test]
fn release_page_link_never_guesses() {
    let rep = selfupdate::classify("0.0.1", ok(vec![rel("", "9.9.9", false, 1)]));
    assert_eq!(
        rep.status,
        Status::UpdateAvailable,
        "无 tag 仍是新版,只是没链接"
    );
    assert_eq!(rep.release_url, None, "空 tag 无从还原地址,发 None 不许赌");
    assert_eq!(rep.latest_tag, None, "空 tag 不拿 version 冒充原值");

    // 仓库页永远有,且只从 SELF_REPO 派生(不是第二个字面量)
    let rep = selfupdate::classify("0.0.1", Err("x".into()));
    assert_eq!(
        rep.repo_url,
        format!(
            "https://github.com/{}/{}",
            selfupdate::SELF_REPO.0,
            selfupdate::SELF_REPO.1
        )
    );
    assert_eq!(rep.repo_url, selfupdate::repo_page());
}

/// 回执照形:六档各发一条不同话术,且只有三档"可比对"的事实允许断言有无新版。
#[test]
fn every_status_has_its_own_wording() {
    let all = [
        Status::UpToDate,
        Status::UpdateAvailable,
        Status::UpdateNoAsset,
        Status::EmptyRelease,
        Status::Unreachable,
        Status::Indeterminate,
    ];
    let labels: Vec<&str> = all.iter().map(|s| s.label()).collect();
    let mut sorted = labels.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        all.len(),
        "两档共用一条话术 = 屏上分不出事实: {labels:?}"
    );
    assert_eq!(
        all.iter().filter(|s| s.determinate()).count(),
        3,
        "只有 UpToDate / UpdateAvailable / UpdateNoAsset 能断言有无新版"
    );
}

/// JSON 形状:泵一行 `to_json` 就能下发,字段名与本文档一致。
#[test]
fn report_serializes_with_the_promised_fields() {
    let rep = selfupdate::classify("0.0.1", ok(vec![rel("v1.2.0", "1.2.0", false, 1)]));
    let j = rep.to_json();
    for key in [
        "status",
        "label",
        "current",
        "latest",
        "latest_tag",
        "asset",
        "has_update",
        "reason",
        "release_url",
        "repo_url",
    ] {
        assert!(j.get(key).is_some(), "回执缺字段 {key}:{j}");
    }
    assert_eq!(j["status"], "update_available");
    assert_eq!(j["has_update"], true);
    assert_eq!(j["latest"], "1.2.0");

    // 不可判档的 JSON 必须是 null,不是 false(UI 据此渲染"未接线/未知")
    let unknown = selfupdate::classify("0.0.1", Err("net down".into()));
    assert_eq!(unknown.to_json()["has_update"], serde_json::Value::Null);
}

/// 界面版本面:当前版本 + exe 是否真被盖章,必须如实下发(不许假装有 VERSION_INFO)。
#[test]
fn version_card_reports_stamp_status_honestly() {
    let j = selfupdate::self_version_json();
    assert_eq!(j["version"], bg_kernel::VERSION);
    let stamp = j["exe_stamp"].as_str().expect("exe_stamp 必须是字符串档");
    assert!(
        stamp == "embedded" || stamp.starts_with("skipped:"),
        "exe_stamp 只有 embedded / skipped:<原因> 两档,实得 {stamp}"
    );
    assert_eq!(j["repo_url"], selfupdate::repo_page());
}

// ============================================================ 发布形制(资产名 / tag)

/// 形制判据表驱动:**只有逐字对上的那一个名字**算"百工自己的包"。
/// 大小写不同、裸 exe 直传、说明文件、形制不对(`.msi`)、名字里的号与 Release 不符 —— 全不命中。
#[test]
fn self_asset_shape_matches_only_the_exact_form() {
    let v = "9.9.9";
    let want = selfupdate::self_asset_name(v);
    // (资产名, 判据命中?, 形制能抠出版本(哪怕号不对)?)
    let cases: Vec<(&str, bool, bool)> = vec![
        (want.as_str(), true, true),
        ("baigong-1.0.0.zip", false, true),
        ("baigong.exe", false, false),
        ("notes.txt", false, false),
        ("Baigong-9.9.9.zip", false, false),
        ("baigong-9.9.9.msi", false, false),
        ("baigong-9.9.9.zip.asc", false, false),
        ("baigong-.zip", false, false),
        ("baigong-9.9.9", false, false),
    ];
    for (name, hit, shape) in cases {
        assert_eq!(
            selfupdate::is_self_asset(name, v),
            hit,
            "`{name}` 在形制 `{}` 下该{}命中",
            selfupdate::SELF_ASSET_TMPL,
            if hit { "" } else { "不" }
        );
        assert_eq!(
            selfupdate::self_asset_version(name).is_some(),
            shape,
            "`{name}` 是不是这个形制(能不能抠出版本)判错了"
        );
    }
    // 判据与反解是同一条形制的两面,必须自洽
    assert_eq!(selfupdate::self_asset_version(want.as_str()), Some(v));
    assert_eq!(
        selfupdate::tag_version(&selfupdate::self_tag("1.2.3")),
        Some("1.2.3")
    );
    assert_eq!(
        selfupdate::tag_version("1.2.3"),
        None,
        "不带 tag 形制的原值不猜"
    );
}

/// 判新档位:形制对不上的资产**一个都不算数**。既不猜第一个,也不许说"已是最新"。
#[test]
fn assets_that_miss_the_shape_never_unlock_update_available() {
    let v = "9.9.9";
    let want = selfupdate::self_asset_name(v);
    for name in [
        "baigong.exe",       // 直传裸 exe
        "notes.txt",         // 完全不相干
        "Baigong-9.9.9.zip", // 大小写不同
        "baigong-9.9.9.msi", // 形制不对
        "baigong-1.0.0.zip", // 形制对、号不对(挂在 v9.9.9 下的另一个包)
    ] {
        let rep = selfupdate::classify("0.0.1", ok(vec![rel_named("v9.9.9", v, false, &[name])]));
        assert_eq!(
            rep.status,
            Status::UpdateNoAsset,
            "`{name}` 不该被认成可装的自身包(更不许当成可装)"
        );
        assert_eq!(rep.has_update, Some(true), "有新版仍是事实,只是装不了");
        assert_eq!(rep.asset, None, "没命中就不许填资产名");
        assert!(rep.determinate() && rep.determinate_latest());
        assert!(rep.release_url.is_some(), "没有包也要给能打开的 Release 页");
        let reason = rep.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains(&want),
            "原因要点名期望的形制 `{want}`,机主照着改名就能修: {reason}"
        );
        assert!(reason.contains(name), "原因要点名实际挂了什么: {reason}");
    }

    // 一个资产也没挂:同一档,但原因说的是"未挂"
    let rep = selfupdate::classify("0.0.1", ok(vec![rel_named("v9.9.9", v, false, &[])]));
    assert_eq!(rep.status, Status::UpdateNoAsset);
    assert!(
        rep.reason
            .as_deref()
            .is_some_and(|r| r.contains("未挂任何")),
        "两种成因要分得开: {:?}",
        rep.reason
    );

    // 垃圾在前、正主在后:必须挑中形制对的那个(证明判据不是"取第一个资产")
    let rep = selfupdate::classify(
        "0.0.1",
        ok(vec![rel_named(
            "v9.9.9",
            v,
            false,
            &["notes.txt", &want, "baigong-9.9.9.msi"],
        )]),
    );
    assert_eq!(rep.status, Status::UpdateAvailable);
    assert_eq!(rep.asset.as_deref(), Some(want.as_str()));

    // 同版/更旧不选件:形制再对也不点亮"有新版可装"
    let rep = selfupdate::classify(v, ok(vec![rel_named("v9.9.9", v, false, &["notes.txt"])]));
    assert_eq!(rep.status, Status::UpToDate);
    assert_eq!(rep.asset, None);
}

// ============================================================ 版本五处同源
//
// 版本只有一个老家(`Cargo.toml [workspace.package] version`),但它有**五张脸**:
// ① 老家本身 ② `bg_kernel::VERSION` ③ HTTP UA ④ 自身包资产名模板 ⑤ git tag 形制。
// 漂任意一张,屏上/线上就会出现两个版本号(与档案 #17 同族:抄一份就早晚会分叉)。
// 下面每条判据都读**源码文本**对值,离线、零网络。

/// 判据认这个记号表示"这一脸的号来自 `env!("CARGO_PKG_VERSION")`",即与老家同源。
const ENV_FACE: &str = "$env";

fn repo_file(rel: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let p = root.join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("读 {} 失败: {e}", p.display()))
}

/// 取 `const NAME: &str = "…";` 的字面量(单行内)。读不到 → None,由调用方判红
/// (静默数 0 就等于把闸门拆了)。
fn const_str<'a>(src: &'a str, name: &str) -> Option<&'a str> {
    let line = src
        .lines()
        .find(|l| l.contains("const") && l.contains(name) && l.contains('"'))?;
    line.split_once(name)?.1.split('"').nth(1)
}

/// 取 TOML 里 `[header]` 那一段(到下一个段头之前);容忍文件就以它开头。
fn toml_block(text: &str, header: &str) -> Option<String> {
    let padded = format!("\n{text}");
    padded
        .split("\n[")
        .find(|b| b.starts_with(header))
        .map(str::to_string)
}

/// 版本老家:`[workspace.package] version` 的字面量。
fn workspace_version() -> String {
    let block = toml_block(&repo_file("Cargo.toml"), "workspace.package]")
        .expect("根 Cargo.toml 没有 [workspace.package] 段");
    let line = block
        .lines()
        .find(|l| l.trim_start().starts_with("version ="))
        .expect("[workspace.package] 里没有 version");
    line.split('"')
        .nth(1)
        .expect("version 的值必须是带引号的字面量")
        .to_string()
}

/// `[package]` 段里写死的 version(`version.workspace = true` 是继承 → None)。
/// 成员包自己抄一份号,就是版本漂移的起点。
fn package_literal_version(manifest: &str) -> Option<String> {
    let block = toml_block(manifest, "package]")?;
    let line = block
        .lines()
        .find(|l| l.trim_start().starts_with("version ="))?;
    if line.contains("workspace") {
        return None;
    }
    line.split('"').nth(1).map(str::to_string)
}

/// 工作区内所有成员包的 manifest 文本(根 Cargo.toml 的 members 是 `crates/*` + 两处定名)。
fn member_manifests() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["crates", "ui"] {
        let Ok(rd) = std::fs::read_dir(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(dir),
        ) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path().join("Cargo.toml");
            if p.is_file() {
                out.push((
                    format!("{dir}/{}", e.file_name().to_string_lossy()),
                    std::fs::read_to_string(&p).unwrap_or_default(),
                ));
            }
        }
    }
    out.push(("xtask".to_string(), repo_file("xtask/Cargo.toml")));
    out
}

/// UA 那张脸实际携带的号:每条 `"baigong/…"` 取一次。
/// 走 `env!("CARGO_PKG_VERSION")` → [`ENV_FACE`];写死数字 → 把那个数带出(它就是第二份真相)。
fn ua_faces(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(at) = rest.find("\"baigong/") {
        let tail = &rest[at + "\"baigong/".len()..];
        let end = tail.find(')').unwrap_or_else(|| tail.len().min(120));
        let expr = &tail[..end];
        out.push(if expr.contains("CARGO_PKG_VERSION") {
            ENV_FACE.to_string()
        } else {
            dotted_number(expr).unwrap_or_else(|| "读不出号".to_string())
        });
        rest = tail;
    }
    out
}

/// 抠出第一段 `数字.数字[.数字…]`(UA 里的写死号、模板里抄的号都是这个形状)。
fn dotted_number(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut dots = 0usize;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            if bytes[i] == b'.' {
                dots += 1;
            }
            i += 1;
        }
        let token = &s[start..i];
        if dots >= 1
            && token
                .split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        {
            return Some(token.to_string());
        }
    }
    None
}

/// 五张脸逐一对值。
#[test]
fn all_five_version_faces_carry_the_same_number() {
    let ws = workspace_version();
    let self_src = repo_file("crates/bg-app/src/selfupdate.rs");
    // ① 老家:必须是个能比对的版号,且没有成员包抄了自己的号
    assert!(
        bg_artifact::versioncmp::Version::parse(&ws).is_some(),
        "workspace version `{ws}` 连 versioncmp 都解析不了,判新会恒落 indeterminate"
    );
    let mut copied = Vec::new();
    for (who, manifest) in member_manifests() {
        if let Some(v) = package_literal_version(&manifest) {
            if v != ws {
                copied.push(format!("{who} 自带 version = \"{v}\""));
            }
        }
    }
    assert!(
        copied.is_empty(),
        "有成员包抄了自己的版本号,与老家 {ws} 分叉: {}",
        copied.join("; ")
    );
    // ② bg_kernel::VERSION:必须是老家的编译期投影,不许是抄下来的串
    assert!(
        repo_file("crates/bg-kernel/src/lib.rs")
            .contains(r#"pub const VERSION: &str = env!("CARGO_PKG_VERSION");"#),
        "bg_kernel::VERSION 不再是 CARGO_PKG_VERSION 的投影 = 抄了第二份数字"
    );
    assert_eq!(bg_kernel::VERSION, ws, "② bg_kernel::VERSION 与老家不一致");
    // ③ HTTP UA:每条都得走同一个 env 投影,且前缀就是产品 exe 名剥 .exe
    let fetch_src = repo_file("crates/bg-artifact/src/fetch.rs");
    let faces = ua_faces(&fetch_src);
    assert!(
        !faces.is_empty(),
        "读不到任何 UA 出处:字面量被挪走了,判据得跟着挪"
    );
    assert_eq!(
        faces,
        vec![ENV_FACE; faces.len()],
        "③ HTTP UA 里出现了写死的版本号(第二份真相): {faces:?}"
    );
    let stem = bg_kernel::PRODUCT
        .exe
        .strip_suffix(".exe")
        .expect("PRODUCT.exe 必须以 .exe 结尾");
    assert!(
        fetch_src.contains(&format!("\"{stem}/")),
        "③ UA 前缀不是产品名 `{stem}/` —— UA 与产品身份分叉"
    );
    // ④⑤ 两条形制模板:号只能来自占位符,且渲染后能用产品自己的反函数解回来
    for (name, rendered, parsed) in [
        (
            "SELF_ASSET_TMPL",
            selfupdate::self_asset_name(&ws),
            selfupdate::self_asset_version(&selfupdate::self_asset_name(&ws)),
        ),
        (
            "SELF_TAG_TMPL",
            selfupdate::self_tag(&ws),
            selfupdate::tag_version(&selfupdate::self_tag(&ws)),
        ),
    ] {
        let tmpl = const_str(&self_src, name)
            .unwrap_or_else(|| panic!("selfupdate.rs 里读不到 `{name}`:形制单源被挪走了"));
        assert!(
            tmpl.contains(selfupdate::VERSION_SLOT),
            "④/⑤ {name} = \"{tmpl}\" 不含 {},版本被抄进了形制里 —— 抬版号时它不会跟着走",
            selfupdate::VERSION_SLOT
        );
        assert_eq!(
            parsed,
            Some(ws.as_str()),
            "{name} 渲染成 `{rendered}` 后解不回原号:模板或反函数漂了"
        );
    }
    // 判据函数吃的是同一条模板(不是测试里另拼的串)
    assert!(selfupdate::is_self_asset(
        &selfupdate::self_asset_name(&ws),
        &ws
    ));
}

/// 上面每条同源判据都要能**抓到**"某一处抄了一份号"。产品源码不许临时改(兄弟任务在跑),
/// 所以把写错的源码文本注入同一批判据函数验红 —— 判据本身不许是永真式。
#[test]
fn every_face_check_catches_a_hardcoded_copy() {
    // ③ UA 写死号 / 出处被挪走
    assert_eq!(
        ua_faces(r#".user_agent(concat!("baigong/", env!("CARGO_PKG_VERSION")))"#),
        vec![ENV_FACE]
    );
    assert_eq!(
        ua_faces(r#".user_agent(concat!("baigong/", "0.9.9"))"#),
        vec!["0.9.9"],
        "UA 里写死号必须被原样带出来,好让上一条判红"
    );
    assert_eq!(ua_faces(r#".user_agent("baigong/1.2.3")"#), vec!["1.2.3"]);
    assert_eq!(
        ua_faces("这里没有 UA"),
        Vec::<String>::new(),
        "出处读不到要报空(判红),不许当成通过"
    );
    // ①' 成员包自带号
    assert_eq!(
        package_literal_version("[package]\nversion = \"9.9.9\"\nedition = \"2021\"\n").as_deref(),
        Some("9.9.9")
    );
    assert_eq!(
        package_literal_version("[package]\nversion.workspace = true\n"),
        None,
        "继承不算抄第二份"
    );
    // ④/⑤ 形制把号抄死了 → 槽位判据必须落空
    let drifted = "pub const SELF_ASSET_TMPL: &str = \"baigong-0.0.9.zip\";";
    let tmpl = const_str(drifted, "SELF_ASSET_TMPL").expect("读得到这行");
    assert!(
        !tmpl.contains(selfupdate::VERSION_SLOT),
        "抄号形制必须被槽位判据抓到: {tmpl}"
    );
    assert_eq!(
        const_str("这两条常量都不在这儿", "SELF_TAG_TMPL"),
        None,
        "常量读不到时报 None(调用方判红),不许猜一个"
    );
    // 数字抠取本身:别把 `1` 这种单段当版号,也别漏掉四段
    assert_eq!(dotted_number("x 1 y").as_deref(), None);
    assert_eq!(dotted_number("v1.2.0.3-rc1").as_deref(), Some("1.2.0.3"));
}

// ============================================================ 注入落点

/// build.rs 拿 `PRODUCT.exe` 剥掉 `.exe` 当 link 目标名(`rustc-link-arg-bin=<bin>`)。
/// Cargo.toml 的 `[[bin]] name` 一旦与它漂移,这条参数**静默失效** —— exe 照样编得出来,
/// 只是右键属性又没有版本号了(正是本项要堵的谎报面)。这条闸把两者钉在同一处真相上。
#[test]
fn product_exe_name_matches_the_linked_bin_target() {
    let manifest = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .expect("读得到本包 manifest");
    let exe = bg_kernel::PRODUCT.exe;
    let bin = exe
        .strip_suffix(".exe")
        .expect("PRODUCT.exe 必须以 .exe 结尾");
    assert!(
        manifest.contains(&format!("name = \"{bin}\"")),
        "Cargo.toml 里没有 name = \"{bin}\" 的 [[bin]]:资源注入会落空(exe={exe})"
    );
}
