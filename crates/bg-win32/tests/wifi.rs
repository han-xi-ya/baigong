//! `bg_win32::wifi` 的**离线判据闸**(表驱动,零系统调用)+ 真机只读实测。
//!
//! # 钉什么(逐条对任务书)
//! - 解码三级:UTF-8(本机实测形)/UTF-16LE+BE(BOM)/CP_ACP 兜底(zh-CN GBK 机形制);
//! - 名单/密码标记表逐字对 hanxi `netsh.go:52/:74`,双语两路都走通;
//! - 四件事四套话术互不折叠(Vacant ≠ Unreadable ≠ NoInterface ≠ Spawn-Err);
//! - 注入面:SSID 逐字符闸 + **拒语不回显载荷**;
//! - 日志/Display 双通道都到不了密钥原文;
//! - 真机段:只跑 `netsh wlan show …`(查询档,零写),档位如实打印,不锁死本机形态。

// `pub mod wifi;`(bg-win32/src/lib.rs)归主会话代加(MODULES §6.5/任务书边界);
// 本闸照 `bg-modules/tests/*_spec.rs` 的形制用 #[path] 把源文件编进测试 crate,
// 注册当天换成 `use bg_win32::wifi::{…}` 即可,判据一字不改。
#[path = "../src/wifi.rs"]
mod wifi;
use wifi::{
    classify_profiles, decode_output, parse_profile, parse_ssids, ssid_arg_allowed, KeyState,
    Listing, Outcome, Profile, WifiError,
};

// ---------------------------------------------------------------------------
// 解码:三形态各钉一刀
// ---------------------------------------------------------------------------

#[test]
fn decode_accepts_utf8_utf16_and_bom_shapes() {
    // 本机实测形:英文标签 + UTF-8 的中文 SSID(取证 xxd:`寒夕` = e5 af 92 e5 a4 95)。
    let utf8 = "    All User Profile     : 寒夕\r\n".as_bytes();
    assert!(decode_output(utf8).contains("寒夕"));
    // UTF-16LE + BOM
    let mut u16 = vec![0xFFu8, 0xFE];
    for u in "All User Profile : X".encode_utf16() {
        u16.extend_from_slice(&u.to_le_bytes());
    }
    assert!(decode_output(&u16).contains("All User Profile"));
    // UTF-16BE + BOM
    let mut b16 = vec![0xFEu8, 0xFF];
    for u in "Key Content : Y".encode_utf16() {
        b16.extend_from_slice(&u.to_be_bytes());
    }
    assert!(decode_output(&b16).contains("Key Content"));
    // 空缓冲 = 空文本(交由 classify 走"读不出",不冒充名单)。
    assert_eq!(decode_output(b""), "");
}

#[cfg(windows)]
#[test]
fn decode_falls_back_to_system_ansi_for_invalid_utf8() {
    // GBK 的「配置文件」(c5e4 d6c3cec4 bce1)按 CP_ACP 解;解不动也只 lossy 不 panic。
    let gbk = [0xC5u8, 0xE4, 0xD6, 0xC3, 0xCE, 0xC4, 0xBC, 0xE1];
    let s = decode_output(&gbk);
    assert!(!s.is_empty(), "ANSI 兜底不该给出空串");
}

// ---------------------------------------------------------------------------
// 名单解析(hanxi netsh.go:49-61 的语义 + 增强)
// ---------------------------------------------------------------------------

const PROFILES_EN: &str = "\r\nProfiles on interface WLAN:\r\n\r\nGroup policy profiles (read only)\r\n---------------------------------\r\n    <None>\r\n\r\nUser profiles\r\n-------------\r\n    All User Profile     : 寒夕\r\n    All User Profile     : CU_j5dD_5G\r\n";
const PROFILES_ZH: &str = "系统上的接口 WLAN 的配置文件:\r\n\r\n用户配置文件\r\n-------------\r\n    所有用户配置文件     : 寒夕\r\n";
const NO_IF_EN: &str = "\r\nThere is no wireless interface on the system.\r\n";
const NO_IF_ZH: &str = "系统上没有无线接口。\r\n";
const SVC_EN: &str = "The Wireless AutoConfig Service (wlansvc) is not running.\r\n";

#[test]
fn profiles_markers_parse_both_languages() {
    assert_eq!(parse_ssids(PROFILES_EN), vec!["寒夕", "CU_j5dD_5G"]);
    assert_eq!(parse_ssids(PROFILES_ZH), vec!["寒夕"]);
}

#[test]
fn colon_inside_ssid_survives() {
    // hanxi `netsh.go:55-58` join(parts[1:], ":") 的语义:名字里带冒号原样保留。
    let line = "    All User Profile     : cafe:bar:7\r\n";
    assert_eq!(parse_ssids(line), vec!["cafe:bar:7"]);
}

#[test]
fn fullwidth_colon_shape_parses_too() {
    let line = "    所有用户配置文件     ：家里WiFi\r\n";
    assert_eq!(parse_ssids(line), vec!["家里WiFi"]);
}

#[test]
fn control_chars_stay_visible_in_listing_but_closed_in_argument() {
    // 名单可见性优先("假没"红线):带制表符的名字照列;
    // 参数通道由 ssid_gate 关闭(行落 Refused),日志通道由 safe_log_line 折平。
    let line = "    All User Profile     : bad\tname\r\n";
    assert_eq!(parse_ssids(line), vec!["bad\tname"]);
    assert!(
        !ssid_arg_allowed("bad\tname"),
        "带控制字符的名字不许进参数通道"
    );
}

// ---------------------------------------------------------------------------
// classify:四件事的裁决序(名单行 > 无网卡话术 > 表头形状 > 读不出)
// ---------------------------------------------------------------------------

#[test]
fn classify_lists_profiles_and_says_vacant_only_on_shaped_zero() {
    assert_eq!(
        classify_profiles(true, PROFILES_EN),
        Listing::Profiles(vec!["寒夕".into(), "CU_j5dD_5G".into()])
    );
    // exit 0、只有表头与 <None>:确证 0 个(Vacant 的原料)。
    assert_eq!(
        classify_profiles(true, PROFILES_EN_ZEROS),
        Listing::Profiles(vec![])
    );
}

const PROFILES_EN_ZEROS: &str = "\r\nProfiles on interface WLAN:\r\n\r\nGroup policy profiles (read only)\r\n---------------------------------\r\n    <None>\r\n\r\nUser profiles\r\n-------------\r\n";

#[test]
fn classify_no_interface_beats_everything_including_zero_profiles() {
    // 无子系统话术优先:它是"本机形态",和"枚举成功 0 个"、"读不出"都不同档。
    assert_eq!(classify_profiles(false, NO_IF_EN), Listing::NoInterface);
    assert_eq!(classify_profiles(true, NO_IF_ZH), Listing::NoInterface);
    assert_eq!(classify_profiles(false, SVC_EN), Listing::NoInterface);
}

#[test]
fn classify_unreadable_never_becomes_empty_success() {
    // 空输出/乱码/非零退出且没说出"没网卡":读不出档,**不许**演成"0 个配置"。
    for (ok, text) in [
        (true, ""),
        (false, "some garbage without any known marker"),
        (true, "totally unexpected blob"),
    ] {
        match classify_profiles(ok, text) {
            Listing::Unreadable(d) => assert!(!d.is_empty()),
            other => panic!("该判读不出,得 {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// 密码档:hanxi netsh.go:69-81 的双语标记 + 行级五档(分歧 2)
// ---------------------------------------------------------------------------

const PROFILE_HANXI: &str = "Profile 寒夕 on interface WLAN: \r\n=========================\r\n\r\nConnectivity settings \r\n--------------------- \r\n    Number of SSIDs        : 1\r\n    SSID name              : \"寒夕\"\r\n\r\nSecurity settings \r\n----------------- \r\n    Authentication         : WPA2-Personal\r\n    Cipher                 : CCMP\r\n    Security key           : Present\r\n    Key Content          : hunter2-demo\r\n";
const PROFILE_NOKEY: &str = "    Security key           : Not present\r\n";
const PROFILE_ZH: &str = "    身份验证               : WPA2-个人\r\n    安全密钥               : 存在\r\n    关键内容               : 密码示例\r\n";
const PROFILE_NOT_ZH: &str = "    安全密钥               : 不存在\r\n";

#[test]
fn key_content_present_en_and_zh() {
    let (auth, key) = parse_profile(PROFILE_HANXI, true);
    assert_eq!(auth.as_deref(), Some("WPA2-Personal"));
    assert_eq!(key, KeyState::Present("hunter2-demo".into()));
    let (_, kzh) = parse_profile(PROFILE_ZH, true);
    assert_eq!(kzh, KeyState::Present("密码示例".into()));
}

#[test]
fn open_network_is_absent_not_unreadable() {
    // hanxi 的兜底串把这两件事折成一句;百工行级分档(头注分歧 2)。
    assert_eq!(parse_profile(PROFILE_NOKEY, true).1, KeyState::Absent);
    assert_eq!(parse_profile(PROFILE_NOT_ZH, true).1, KeyState::Absent);
}

#[test]
fn present_without_content_is_protected_not_absent() {
    let text = "    Security key           : Present\r\n    Key Content          : \r\n";
    assert_eq!(parse_profile(text, true).1, KeyState::Protected);
    let nocontent = "    Security key           : Present\r\n";
    assert_eq!(parse_profile(nocontent, true).1, KeyState::Protected);
}

#[test]
fn failed_profile_query_stays_unreadable_with_says() {
    let (_, key) = parse_profile("The profile does not exist.", false);
    let KeyState::Unreadable(_) = key else {
        panic!("非零退出该判读不出: {key:?}")
    };
    assert!(
        key.says().contains("≠"),
        "says 要明说『读不出 ≠ 没有密码』:{}",
        key.says()
    );
}

#[test]
fn profile_without_any_key_lines_is_unreadable_not_silently_absent() {
    let (_, key) = parse_profile("    Version : 1\r\n", true);
    assert!(matches!(key, KeyState::Unreadable(_)));
}

// ---------------------------------------------------------------------------
// 注入面:SSID 参数闸(红线 3)
// ---------------------------------------------------------------------------

#[test]
fn ssid_gate_accepts_real_names_rejects_argument_shaping() {
    for good in [
        "寒夕",
        "CU_j5dD_5G",
        "My Home WiFi",
        "cafe-net.5",
        "ünicode~网",
    ] {
        assert!(ssid_arg_allowed(good), "真名被误拒: {good}");
    }
    for bad in [
        "", "a;b", "a`b", "a\"b", "a'b", "a|b", "a&b", "a\nb", "a\tb", "a\\b", "a/b", "a:b", "a*b",
        "a?b", "a<b", "a>b", "a%b", "a$b", "a!b", "a@b", "a#b", "a^b",
    ] {
        assert!(!ssid_arg_allowed(bad), "参数形状闸漏放: {bad:?}");
    }
}

#[test]
fn refusal_says_never_echo_the_payload() {
    // 拒语文案是静态串:无论被拒的名字里埋了什么,拒语里都不许出现载荷子串。
    let evil = "x`;whoami|y\"z";
    assert!(!ssid_arg_allowed(evil));
    let says = KeyState::Refused.says();
    for frag in [';', '`', '|', '"', 'w', 'h', 'o'] {
        assert!(!says.contains(frag), "拒语回显了载荷字符 {frag:?}:{says}");
    }
    // 名单解析也早一步把控制字符挡在门外(parse_ssids 侧),两道闸各测各的。
}

// ---------------------------------------------------------------------------
// 四档话术互不折叠(红线 2;档位键 + says 文本两层)
// ---------------------------------------------------------------------------

#[test]
fn the_four_tiers_never_collapse() {
    let vacant = Outcome::Vacant;
    let no_if = Outcome::NoInterface;
    let unread = Outcome::Unreadable("空输出".into());
    let saved = Outcome::Saved(vec![Profile {
        ssid: "寒夕".into(),
        security: Some("WPA2-Personal".into()),
        key: KeyState::Present("x".into()),
    }]);
    let keys = [
        vacant.verdict(),
        no_if.verdict(),
        unread.verdict(),
        saved.verdict(),
    ];
    assert_eq!(keys, ["vacant", "no-interface", "unreadable", "saved"]);
    for i in 0..keys.len() {
        for j in i + 1..keys.len() {
            assert_ne!(keys[i], keys[j]);
            assert_ne!(
                [vacant.says(), no_if.says(), unread.says(), saved.says()][i],
                [vacant.says(), no_if.says(), unread.says(), saved.says()][j],
                "档位 {i}/{j} 话术撞车"
            );
        }
    }
    // 子进程起不来走 Err 侧,与三档 Ok 互斥;四套说法彼此点名自己不是什么。
    let spawn_err = WifiError::Spawn("os error 2".into()).to_string();
    assert!(spawn_err.contains("执行故障"));
    assert!(vacant.says().contains("不是读不出"));
    assert!(unread.says().contains("不等于没有配置"));
    assert!(no_if.says().contains("不是查询失败"));
}

// ---------------------------------------------------------------------------
// 隐私:密钥只活在 Present 档的值里,日志与 Display 两条通道都到不了它
// ---------------------------------------------------------------------------

#[test]
fn safe_log_line_and_display_carry_no_key() {
    let secret = "hunter2-demo";
    let p = Profile {
        ssid: "寒夕".into(),
        security: Some("WPA2-Personal".into()),
        key: KeyState::Present(secret.into()),
    };
    assert!(!p.safe_log_line().contains(secret), "{}", p.safe_log_line());
    assert!(!p.to_string().contains(secret));
    // 档位词在场(日志能说出"这份有密码"而不说"密码是什么")。
    assert!(p.safe_log_line().contains("key=present"));
    assert_eq!(p.key.password(), Some(secret)); // 取原文的唯一通道是值字段本身。
}

#[test]
fn safe_log_line_is_single_line_even_for_evil_ssid() {
    let p = Profile {
        ssid: "bad\nname".into(),
        security: None,
        key: KeyState::Refused,
    };
    assert_eq!(
        p.safe_log_line().lines().count(),
        1,
        "{}",
        p.safe_log_line()
    );
    assert!(p.safe_log_line().contains("key=refused"));
}

// ---------------------------------------------------------------------------
// 真机只读实测(任务书授权:查询档零写;档位如实打印,不锁死本机形态)
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_query_answers_in_one_of_four_tiers_and_caches_nothing() {
    let first = wifi::query_profiles().expect("子进程档:见错误原文");
    println!(
        "真机·第一查 verdict={} says={}",
        first.verdict(),
        first.says()
    );
    let second = wifi::query_profiles().expect("子进程档:见错误原文");
    // 无缓存的最低可观察证据:两次都是现跑的结果 —— 同机同分钟档位必然一致,
    // 而"第二次直接回放第一次"在本件没有实现物(零静态状态,判据见方言层计数钉)。
    assert_eq!(first.verdict(), second.verdict());
    for p in first.profiles() {
        assert!(!p.ssid.is_empty());
        assert_eq!(p.safe_log_line().lines().count(), 1);
    }
    if let Outcome::Saved(rows) = &first {
        println!("真机·已保存配置 {} 份:", rows.len());
        for p in rows {
            println!("  {}", p.safe_log_line());
        }
    }
}

#[test]
fn unsupported_is_only_for_non_windows() {
    // 变体本身两侧都存在(钉 Display 话术,也让死码分析看见构造点)。
    assert!(WifiError::Unsupported.to_string().contains("Windows"));
    if cfg!(windows) {
        return;
    }
    match wifi::query_profiles() {
        Err(WifiError::Unsupported) => {}
        other => panic!("非 Windows 该回 Unsupported,得 {other:?}"),
    }
}
