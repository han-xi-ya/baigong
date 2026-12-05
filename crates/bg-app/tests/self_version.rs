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
    // HTTP UA 同源(fetch.rs 的 concat!("baigong/", env!("CARGO_PKG_VERSION")))
    assert_eq!(
        format!("baigong/{}", bg_kernel::VERSION),
        format!("baigong/{}", env!("CARGO_PKG_VERSION")),
        "UA 与产品版本不同源"
    );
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
    Release {
        tag: tag.into(),
        version: version.into(),
        pre_release: pre,
        assets: (0..assets)
            .map(|i| asset(&format!("baigong-{version}-{i}.zip")))
            .collect(),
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
