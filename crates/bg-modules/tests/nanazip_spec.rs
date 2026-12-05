//! nanazip 方言判据链的闸(2026-12-04,D39 只读半步随注册一并补)。
//!
//! **为什么现在才有这份文件**:nanazip 目录此前**从未进过编译**(`lib.rs` 没注册它),
//! 方言 305 行 + spec 310 行一行没跑过 —— 少写一个 `scope` 字段这件事本身就是证据
//! (见 spec.rs 动作表注释)。只读半步把它的判据接到界面上,判据就必须有闸。
//!
//! 零 IO、零网络、零 PowerShell:这里钉的全是**纯函数**,系统查询侧的闸在
//! `crates/bg-app/tests/pkgchan_readonly.rs`(注入假探针)。
#![allow(clippy::type_complexity)]

use bg_artifact::fetch::{Asset, Release};
use bg_artifact::spec::{ActionSupport, InstalledProof, ProofClass};
use bg_modules::nanazip::{
    self, Activation, Candidate, Gap, PackageStatus, Registration, Rejection, TriState,
};

fn reg(version: &str) -> Registration {
    Registration {
        name: "40174MouriNaruto.NanaZip".into(),
        family: "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc".into(),
        publisher: "CN=E310A153-74A9-4D81-800B-857A8D58408A".into(),
        version: version.into(),
        package_full_name: format!("40174MouriNaruto.NanaZip_{version}_x64__gnj4mf6z9tkrc"),
    }
}

fn status(registered: Option<Registration>, cached: &[&str]) -> PackageStatus {
    PackageStatus {
        registered,
        cached: cached.iter().map(|s| s.to_string()).collect(),
    }
}

fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.example/assets/{name}"),
        browser: Some(format!(
            "https://github.com/M2Team/NanaZip/releases/download/x/{name}"
        )),
        size: Some(11_904_122),
        digest: digest.map(|d| d.to_string()),
    }
}

fn release(tag: &str, pre: bool, assets: Vec<Asset>) -> Release {
    Release {
        version: tag.to_string(),
        tag: tag.to_string(),
        pre_release: pre,
        published_at: Some("2026-01-01T00:00:00Z".into()),
        assets,
        notes: None,
    }
}

/// 精确名 + 合规摘要的一条正常 release。
fn good(tag: &str) -> Release {
    release(
        tag,
        false,
        vec![asset(
            &format!("NanaZip_{tag}.msixbundle"),
            Some(&format!(
                "sha256:{}",
                "0c2648eb0f52a52697fd9c3efa8fd292226c76817e0ce7f87444b91ed9593012"
            )),
        )],
    )
}

// ── 三态判定链(缓存与注册是两条独立命)────────────────────────────────────────

#[test]
fn registration_is_the_only_installed_truth() {
    // 有注册 ⇒ Registered,哪怕缓存清单为空(系统里装了但百工没下过包 = 机主现状)
    let s = status(Some(reg("7.0.1882.0")), &[]);
    assert_eq!(s.state(), TriState::Registered);
    assert!(s.phrase().contains("已注册"), "{}", s.phrase());
    assert!(s.phrase().contains("7.0.1882.0"), "{}", s.phrase());

    // 无注册 + 有缓存 ⇒ CachedOnly,话术必须明说"没装进系统"
    let s = status(None, &["6.5.1800.0"]);
    assert_eq!(s.state(), TriState::CachedOnly);
    assert!(
        s.phrase().contains("尚未部署进系统"),
        "缓存态冒充安装态就是在说谎:{}",
        s.phrase()
    );

    // 两轴都空 ⇒ 未安装
    let s = status(None, &[]);
    assert_eq!(s.state(), TriState::NotInstalled);
    assert!(s.phrase().contains("未安装"), "{}", s.phrase());
}

#[test]
fn registered_phrase_admits_process_is_unknowable() {
    // 零托管进程:话术必须承认"是否在运行不可知",不许顺势说"没在运行"
    let p = status(Some(reg("7.0.1882.0")), &[]).phrase();
    assert!(p.contains("不可知"), "{p}");
    assert!(!p.contains("运行中"), "{p}");
}

#[test]
fn gap_uses_numeric_compare_not_lexical() {
    // 0.10 vs 0.9 的字典序陷阱:四段版本必须按数值分段比
    let s = status(Some(reg("7.0.9.0")), &[]);
    assert_eq!(s.gap("7.0.10.0"), Gap::Upgrade);
    assert_eq!(s.gap("7.0.9.0"), Gap::Equal);
    assert_eq!(s.gap("7.0.8.0"), Gap::Downgrade);
    // 解析不了 → Unknown(不猜序),没注册 → NotRegistered(那是安装不是升降级)
    assert_eq!(s.gap("不是版本"), Gap::Unknown);
    assert_eq!(status(None, &[]).gap("7.0.0.0"), Gap::NotRegistered);
}

// ── 入列闸(三重闸 + 精确名 + 摘要硬闸)────────────────────────────────────────

#[test]
fn hard_sha256_shape_gate_is_strict() {
    let hex = "0".repeat(64);
    assert_eq!(
        nanazip::hard_sha256(Some(&format!("sha256:{hex}"))).as_deref(),
        Some(hex.as_str())
    );
    assert_eq!(
        nanazip::hard_sha256(Some(&hex)).as_deref(),
        Some(hex.as_str())
    );
    // 缺摘要 / 空串 / 长度不对 / 大写 hex 一律拒(大写拒是**刻意的**,与展示档分级器不同:
    // 见 hard_sha256 头注 —— 缓存的信任根不接受两种写法)
    assert!(nanazip::hard_sha256(None).is_none());
    assert!(nanazip::hard_sha256(Some("")).is_none());
    assert!(nanazip::hard_sha256(Some(&"0".repeat(63))).is_none());
    assert!(nanazip::hard_sha256(Some(&"A".repeat(64))).is_none());
}

#[test]
fn candidate_gate_rejects_each_axis_separately() {
    // 1) prerelease 出局
    let r = release(
        "7.0.0.0",
        true,
        vec![asset("NanaZip_7.0.0.0.msixbundle", Some("sha256:0"))],
    );
    assert_eq!(nanazip::stable_candidate(&r), Err(Rejection::Prerelease));

    // 2) tag 形状(非四段数字)出局
    let r = release(
        "v7.0",
        false,
        vec![asset("NanaZip_v7.0.msixbundle", Some("sha256:0"))],
    );
    assert_eq!(nanazip::stable_candidate(&r), Err(Rejection::TagShape));

    // 3) 资产名不精确出局:同 release 并列挂着 Preview 与 zip 时,单挡一重会漏(取证 §9.9)
    let r = release(
        "7.0.0.0",
        false,
        vec![
            asset("NanaZipPreview_7.0.0.0.msixbundle", Some("sha256:0")),
            asset("NanaZip_7.0.0.0_x64.zip", Some("sha256:0")),
        ],
    );
    assert_eq!(nanazip::stable_candidate(&r), Err(Rejection::MissingAsset));

    // 4) 摘要缺失/不合规出局
    let r = release(
        "7.0.0.0",
        false,
        vec![asset("NanaZip_7.0.0.0.msixbundle", None)],
    );
    assert_eq!(nanazip::stable_candidate(&r), Err(Rejection::Digest));

    // 5) 全过 → 候选带精确名与 sha256
    let c = nanazip::stable_candidate(&good("7.0.1882.0")).expect("合规 release 必须入列");
    assert_eq!(c.version, "7.0.1882.0");
    assert_eq!(c.asset, "NanaZip_7.0.1882.0.msixbundle");
    assert_eq!(c.sha256.len(), 64);
}

#[test]
fn gate_releases_only_filters_never_reorders() {
    let list = vec![
        good("7.0.1882.0"),
        release("7.0.0.0", true, vec![]),
        good("6.5.1800.0"),
    ];
    let got: Vec<String> = nanazip::gate_releases(&list)
        .into_iter()
        .map(|c: Candidate| c.version)
        .collect();
    assert_eq!(
        got,
        vec!["7.0.1882.0", "6.5.1800.0"],
        "出局的是不合格项,顺序不动"
    );
}

// ── 雷达判定(百工新增:hanxi 没接 UpdateChecker)──────────────────────────────

#[test]
fn radar_only_lit_when_something_can_be_caught_up() {
    let list = vec![good("7.0.1882.0"), good("6.5.1800.0")];
    // 未安装 → 不点亮(雷达只管"有更新",安装入口在版本表)
    assert_eq!(nanazip::radar_hit(None, &list), None);
    // 装了旧版 → 点亮到最新
    assert_eq!(
        nanazip::radar_hit(Some("6.5.1800.0"), &list),
        Some(("6.5.1800.0".into(), "7.0.1882.0".into()))
    );
    // 已追平 → 灭灯
    assert_eq!(nanazip::radar_hit(Some("7.0.1882.0"), &list), None);
    // 列表全被闸掉 → 无灯可亮(不谎报"有更新")
    let only_bad = vec![release("7.1.0.0", true, vec![asset("别的名字.zip", None)])];
    assert_eq!(nanazip::radar_hit(Some("6.5.1800.0"), &only_bad), None);
}

// ── AUMID 形状与注入面 ────────────────────────────────────────────────────────

#[test]
fn activation_shape_is_apps_folder_aumid() {
    let a = nanazip::activation(&nanazip::spec::identity()).expect("spec 身份必须能出形状");
    assert_eq!(a.exe, "explorer.exe");
    assert_eq!(
        a.aumid,
        "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc!NanaZip.Modern"
    );
    assert_eq!(a.arg, format!("shell:AppsFolder\\{}", a.aumid));
    assert_eq!(
        a,
        Activation {
            exe: "explorer.exe",
            arg: format!("shell:AppsFolder\\{}", a.aumid),
            aumid: a.aumid.clone(),
        }
    );
}

#[test]
fn activation_rejects_injection_surface() {
    let base = nanazip::spec::identity();
    let mut id = base.clone();
    id.package_name = "  ".into();
    assert!(nanazip::activation(&id).is_err(), "空白包名必须拒");

    let mut id = base.clone();
    id.package_family = "A*B".into();
    assert!(nanazip::activation(&id).is_err(), "通配符必须拒");

    let mut id = base.clone();
    id.package_family = "family\nwith newline".into();
    assert!(nanazip::activation(&id).is_err(), "换行必须拒");

    // FamilyName 含 `!` → AUMID 分隔符不唯一(hanxi 因身份是常量没查这一条,百工新增)
    let mut id = base.clone();
    id.package_family = "bad!family".into();
    assert!(nanazip::activation(&id).is_err(), "! 会让 AUMID 分段歧义");

    // AppID 侧:`!` `\` `/` 换行一律拒
    for bad in ["!", "a\\b", "a/b", "a\nb", " "] {
        let mut id = base.clone();
        id.main_app_id = bad.into();
        assert!(nanazip::activation(&id).is_err(), "AppID {bad:?} 必须拒");
    }
}

// ── 声明面事实(只读半步的边界就在这几张位上)────────────────────────────────

#[test]
fn spec_declares_package_channel_facts() {
    let s = nanazip::spec();
    // 已装真相 = 包注册查询;零进程托管;无主窗;无 stdout;不建快捷方式;无配置目录
    assert_eq!(
        s.install_channel.proof(),
        InstalledProof::PackageRegistration,
        "只读半步的分叉判据就是这一位"
    );
    assert!(!s.install_channel.hosts_process(), "包渠道零托管进程");
    assert!(!s.has_main_window);
    assert!(!s.has_stdout_log);
    assert!(
        s.shortcut_name.is_empty(),
        "MSIX 用户入口是开始菜单磁贴,不写 .lnk"
    );
    assert!(
        s.config_dir.is_empty(),
        "包内 LocalSettings,hanxi 侧零实现,不推导路径凑数"
    );
    // 落位面如实留空(该形态没有这些事实,不是漏填)
    assert!(s.layout.anchor.is_empty() && s.layout.tree_prefix.is_empty());
    // 唯一声明的第四个动词:**2026-12-06 批 A 已接线** → 下发、可执行
    // (装配根 `bootstrap::hosted_action_package` 的 `"packages.remove_cache"` 臂 →
    //  `pkgchan::remove_cache`;类型化命令 `HostedCommand::RemoveCache{version}`;
    //  离线闸 `bg-app/tests/msix_orchestration.rs`)。这条断言在只读半步时期钉的是
    //  "未接线不许标可用",接线落地后必须跟着翻向 —— 否则它就成了"把能用的钉成不能用"。
    let a = s
        .actions
        .iter()
        .find(|a| a.id == "packages.remove_cache")
        .expect("remove_cache 必须在动作表里");
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "装卸链已落地,能力位必须跟着进场"
    );
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
}

#[test]
fn no_kill_and_no_window_channel() {
    // 读到 None = UI 把"退出/结束进程"整块拿掉(不是灰掉);唤窗同理
    assert!(nanazip::KILL_CHANNEL.is_none());
    assert!(nanazip::WINDOW_CHANNEL.is_none());
}

#[test]
fn uninstall_copy_differs_from_cache_removal() {
    // §7 判据 5:卸载与删缓存是两个动作两种文案,句子撞车就是误导
    let u = nanazip::uninstall_copy();
    assert!(u.contains("注册"), "{u}");
    assert!(u.contains("缓存保留"), "{u}");
    assert!(!u.contains("删除安装包缓存"), "两动作话术不许同字:{u}");
}
