//! ⓪ 能力开关层(D57a)的判据闸。全离线:每案一个 OS 临时 state 根,零真机依赖。
//!
//! 判据 ↔ 测试对照(任务书验收清单):
//! - 默认全关 → `default_all_gated_denied_and_readonly_open`(无文件时受闸全拒、只读全通)
//! - 只读档不受开关影响 → `readonly_open_under_every_file_shape`(坏档/超闸态下只读仍可,
//!   否则 D57a ② portkill 查询档没法做 —— 设计约束 1)
//! - 坏档三档(坏 JSON / 缺字段 / 未知键)各自处理、不许静默 →
//!   `corrupt_json_*` / `missing_*_is_*` / `unknown_key_*`(拒采信必须**可见**:
//!   Decision 变体 + reason + set 拒写;绝不压平成 NotGranted 或当作打开)
//! - 杀伤档没有显式开就不放行 → `kill_needs_explicit_grant_and_master`(总闸开了也救不了
//!   缺键/false)
//! - 无缓存第二份真值 → `state_change_visible_immediately`(同一进程内,外部改盘后
//!   下一次 check 即现新值)
//! - 两文件两契约(旧仓 A2) → `master_and_grants_fail_independently`

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use bg_kernel::capswitch::{
    self, Capability, Decision, GrantFile, MasterGate, Tier, MAX_FILE_BYTES,
};

// ── 脚手架 ───────────────────────────────────────────────────────

static SEQ: AtomicUsize = AtomicUsize::new(0);

fn temp_root(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("bg-capswitch-{tag}-{nanos}-{n}"));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("建临时 state 根");
    p
}

/// 直接写盘(模拟机主手改/半截写坏;不经 set,绕开读-改-写以保持原始形状)。
fn write_raw(root: &Path, name: &str, content: &str) {
    std::fs::write(root.join(name), content).expect("写原始档");
}

fn grants_json(pairs: &[(&str, &str)]) -> String {
    let body: Vec<String> = pairs.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
    format!("{{\"version\":1,\"grants\":{{{}}}}}", body.join(","))
}

fn all_gated() -> Vec<Capability> {
    Capability::ALL
        .iter()
        .copied()
        .filter(|c| c.tier() != Tier::ReadOnly)
        .collect()
}

fn all_readonly() -> Vec<Capability> {
    Capability::ALL
        .iter()
        .copied()
        .filter(|c| c.tier() == Tier::ReadOnly)
        .collect()
}

// ── 默认全关 + 只读档永远通 ──────────────────────────────────────

#[test]
fn default_all_gated_denied_and_readonly_open() {
    let root = temp_root("default");
    // 无文件 = 合法默认态:受闸全拒(NotGranted),且只以"未授权"面目出现。
    for cap in all_gated() {
        assert_eq!(
            capswitch::check(&root, cap),
            Decision::NotGranted,
            "无档时 {cap:?} 必须默认关"
        );
    }
    for cap in all_readonly() {
        assert!(
            capswitch::check(&root, cap).is_allowed(),
            "只读档 {cap:?} 不该受默认关影响(设计约束 1)"
        );
        assert_eq!(capswitch::check(&root, cap), Decision::ReadOnlyAllowed);
    }
    assert_eq!(capswitch::file_status(&root), GrantFile::Missing);
    assert_eq!(capswitch::master_gate(&root), MasterGate::Absent);
    // 审计行也如实说"默认全关",不含糊。
    let line = capswitch::audit_line(&root);
    assert!(
        line.contains("默认全关") && line.contains("总闸缺失"),
        "{line}"
    );
}

#[test]
fn readonly_open_under_every_file_shape() {
    // 只读档在**所有**授权态下都放行:缺档、全关档、放行档、坏档、杀伤总闸坏档。
    let shapes = [
        None,
        Some(grants_json(&[])),
        Some(grants_json(&[("portscan", "true"), ("portkill", "true")])),
        Some("{坏 json".to_string()),
        Some("{\"version\":1,\"grants\":{\"bogus\":true}}".to_string()),
    ];
    for shape in shapes {
        let root = temp_root("ro-shape");
        if let Some(text) = &shape {
            write_raw(&root, "capabilities.json", text);
        }
        for cap in all_readonly() {
            assert_eq!(
                capswitch::check(&root, cap),
                Decision::ReadOnlyAllowed,
                "授权档形态 {shape:?} 下只读档 {cap:?} 必须照旧放行"
            );
        }
    }
}

// ── 坏档一档:坏 JSON / 尾随垃圾 / 超限 / 版本 / 空文件 ──────────

#[test]
fn corrupt_json_denies_all_and_is_reported_not_swallowed() {
    let cases: Vec<(&str, String)> = vec![
        ("坏 JSON", "{not json".to_string()),
        ("空文件", String::new()),
        (
            "尾随垃圾",
            "{\"version\":1,\"grants\":{\"portscan\":true}}{}".to_string(),
        ),
        (
            "version 不符",
            "{\"version\":2,\"grants\":{\"portscan\":true}}".to_string(),
        ),
        (
            "值类型错",
            "{\"version\":1,\"grants\":{\"lan\":\"yes\"}}".to_string(),
        ),
        (
            "顶层未知字段",
            "{\"version\":1,\"grants\":{},\"extra\":1}".to_string(),
        ),
        ("是目录而非文件", String::new()),
    ];
    let oversized = format!(
        "{{\"version\":1,\"grants\":{{}},\"pad\":\"{}\"}}",
        "z".repeat(MAX_FILE_BYTES as usize)
    );
    let cases = cases
        .into_iter()
        .chain(std::iter::once(("超限", oversized)));
    for (tag, text) in cases {
        let root = temp_root("bad");
        if tag == "是目录而非文件" {
            std::fs::create_dir(root.join("capabilities.json")).unwrap();
        } else {
            write_raw(&root, "capabilities.json", &text);
        }
        // 哪怕坏档文本里写着 true,也必须整体拒采信(宁可错杀,不带病放行):
        for cap in all_gated() {
            let d = capswitch::check(&root, cap);
            match &d {
                Decision::GrantUntrusted(reason) => {
                    assert!(!reason.is_empty(), "{tag}: 拒采信必须带可见 reason")
                }
                other => panic!("{tag}: 期望 GrantUntrusted,得到 {other:?}"),
            }
        }
        // 不许静默:file_status 与 check 同源同相,面板能读出"坏"而不是"空"。
        let status = match capswitch::file_status(&root) {
            GrantFile::Untrusted(r) => r,
            other => panic!("{tag}: file_status 期望 Untrusted,得到 {other:?}"),
        };
        assert!(!status.is_empty());
        // set 拒整档回写,且不抹掉坏档现场(证据保留)。
        let before = std::fs::read(root.join("capabilities.json")).ok();
        let err = capswitch::set(&root, Capability::PortScan, true)
            .expect_err("{tag}: 坏档上 set 必须拒写,不许静默覆盖");
        assert!(matches!(err, capswitch::SetError::Untrusted(_)), "{err}");
        let after = std::fs::read(root.join("capabilities.json")).ok();
        assert_eq!(before, after, "{tag}: 拒写后坏档现场必须原样保留");
    }
}

// ── 坏档二档:缺字段 ────────────────────────────────────────────

#[test]
fn missing_grants_object_is_untrusted_but_missing_key_is_default_off() {
    // 两读两写,各钉一头:
    // ① 整个缺 "grants" 对象 = 契约缺项 = 不采信(hanxi: missing "tools" object 同判)。
    let root = temp_root("no-grants");
    write_raw(&root, "capabilities.json", "{\"version\":1}");
    for cap in all_gated() {
        assert!(
            matches!(capswitch::check(&root, cap), Decision::GrantUntrusted(_)),
            "缺 grants 对象不是合法空档,得现形: {cap:?}"
        );
    }
    // ② grants 在场但缺某能力键 = 该键默认关(合法态),**不牵连**其他键。
    let root = temp_root("miss-key");
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("portscan", "true")]),
    );
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::Allowed
    );
    for cap in all_gated() {
        if cap == Capability::PortScan {
            continue;
        }
        assert_eq!(
            capswitch::check(&root, cap),
            Decision::NotGranted,
            "缺键 {cap:?} 应默认关且不带坏档面目"
        );
    }
    // 只显式写了 true 的档,其余键连出现都不必出现。
    let status = capswitch::file_status(&root);
    let GrantFile::Ok(g) = status else {
        panic!("{status:?}")
    };
    assert_eq!(g.len(), 1);
}

// ── 坏档三档:未知键 ────────────────────────────────────────────

#[test]
fn unknown_grant_key_fails_closed_for_entire_file() {
    let root = temp_root("unknown-key");
    // 合法键写着 true + 一枚契约外键(旧仓 ocr 遗键事故的镜像:键集不许漂)。
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("portscan", "true"), ("portsken", "true")]),
    );
    for cap in all_gated() {
        assert!(
            matches!(capswitch::check(&root, cap), Decision::GrantUntrusted(_)),
            "未知键必须连坐整档拒采信: {cap:?}"
        );
    }
    let reason = match capswitch::file_status(&root) {
        GrantFile::Untrusted(r) => r,
        other => panic!("{other:?}"),
    };
    assert!(reason.contains("portsken"), "reason 得点名肇事键: {reason}");
    // 只读名混进 grants 也算未知键(只读档无键是契约的一部分)。
    let root = temp_root("readonly-name");
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("sysinfo", "true")]),
    );
    assert!(matches!(
        capswitch::check(&root, Capability::Lan),
        Decision::GrantUntrusted(_)
    ));
}

// ── 杀伤档:双闸,缺任何一闸都不放行 ────────────────────────────

#[test]
fn kill_needs_explicit_grant_and_master() {
    let master_on = || r#"{ "version": 1, "enabled": true }"#.to_string();
    let cases: Vec<(&str, Option<String>, Option<String>, Decision)> = vec![
        // 无 grants 档:总闸开了也不行 —— 杀伤必须按能力**显式**开。
        (
            "缺档+总闸开",
            None,
            Some(master_on()),
            Decision::NotGranted,
        ),
        // grants 在场但没 portkill 键:默认关。
        (
            "缺键+总闸开",
            Some(grants_json(&[("portscan", "true")])),
            Some(master_on()),
            Decision::NotGranted,
        ),
        // portkill 显式 false + 总闸开。
        (
            "显式false+总闸开",
            Some(grants_json(&[("portkill", "false")])),
            Some(master_on()),
            Decision::NotGranted,
        ),
        // portkill true 但总闸文件不存在(旧仓:默认不存在=全关)。
        (
            "键开+总闸缺失",
            Some(grants_json(&[("portkill", "true")])),
            None,
            Decision::MasterGateClosed("destructive.json 不存在 —— 杀伤类默认关,须机主手动建档开闸(旧仓 A2 同形态)".into()),
        ),
        // 总闸在场但 enabled=false。
        (
            "键开+总闸false",
            Some(grants_json(&[("portkill", "true")])),
            Some(r#"{"version":1,"enabled":false}"#.to_string()),
            Decision::MasterGateClosed("destructive.json 在场但 enabled=false".into()),
        ),
        // 总闸写坏:拒绝 + 以"总闸不可采信"现形(与"关"分档,坏闸也要看得见)。
        (
            "键开+总闸坏",
            Some(grants_json(&[("portkill", "true")])),
            Some(r#"{"version":1,"enabled":"yes"}"#.to_string()),
            Decision::MasterGateUntrusted(
                "destructive.json 不是合法单档 JSON: invalid type: string \"yes\", expected a boolean"
                    .into(),
            ),
        ),
        // 双闸齐开:放行。
        (
            "键开+总闸开",
            Some(grants_json(&[("portkill", "true")])),
            Some(master_on()),
            Decision::Allowed,
        ),
    ];
    for (tag, grants, master, want) in cases {
        let root = temp_root("kill");
        if let Some(g) = &grants {
            write_raw(&root, "capabilities.json", g);
        }
        if let Some(m) = &master {
            write_raw(&root, "destructive.json", m);
        }
        let got = capswitch::check(&root, Capability::Portkill);
        // 坏 JSON 的 serde 消息只钉前缀,不逐字锁死第三方库文案。
        let ok = match (&want, &got) {
            (Decision::MasterGateUntrusted(w), Decision::MasterGateUntrusted(g)) => {
                g.starts_with(w.split(':').next().unwrap_or(""))
            }
            _ => got == want,
        };
        assert!(ok, "[{tag}] 期望 {want:?},得到 {got:?}");
    }
}

// ── 无缓存:改盘后判定立即生效 ──────────────────────────────────

#[test]
fn state_change_visible_immediately() {
    let root = temp_root("nocache");
    // 同一路径句柄、同一进程,连查带改,每步都要求现读现判。
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::NotGranted
    );
    capswitch::set(&root, Capability::PortScan, true).unwrap();
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::Allowed
    );
    // 机主手改(不经 set)也必须下一跳即生效 —— 钉死"不许养第二份真值"。
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("portscan", "false")]),
    );
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::NotGranted
    );
    // 撤档 → 缺档态;写坏 → 不采信态;每一步都是新读盘的结果。
    std::fs::remove_file(root.join("capabilities.json")).unwrap();
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::NotGranted
    );
    write_raw(&root, "capabilities.json", "{半截");
    assert!(matches!(
        capswitch::check(&root, Capability::PortScan),
        Decision::GrantUntrusted(_)
    ));
    // 总闸同样即时:先开键再手动开闸。
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("portkill", "true")]),
    );
    assert!(matches!(
        capswitch::check(&root, Capability::Portkill),
        Decision::MasterGateClosed(_)
    ));
    write_raw(&root, "destructive.json", r#"{"version":1,"enabled":true}"#);
    assert_eq!(
        capswitch::check(&root, Capability::Portkill),
        Decision::Allowed
    );
}

// ── set 的读写往返 ──────────────────────────────────────────────

#[test]
fn set_roundtrip_is_merge_write_with_pinned_shape() {
    let root = temp_root("roundtrip");
    capswitch::set(&root, Capability::Lan, true).unwrap();
    capswitch::set(&root, Capability::PortScan, true).unwrap();
    capswitch::set(&root, Capability::Lan, false).unwrap(); // 逐键置位,只动传入键
    let text = std::fs::read_to_string(root.join("capabilities.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["version"], 1);
    assert_eq!(v["grants"]["lan"], false);
    assert_eq!(v["grants"]["portscan"], true);
    assert_eq!(
        v["grants"].as_object().map(|o| o.len()),
        Some(2),
        "没被 set 过的键不许出现"
    );
    // 读回后判定与盘一致。
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::Allowed
    );
    assert_eq!(
        capswitch::check(&root, Capability::Lan),
        Decision::NotGranted
    );
    // 原子写:不许留下 .tmp 残骸。
    assert!(!root.join("capabilities.json.tmp").exists());
}

#[test]
fn set_refuses_readonly_capability_and_touches_nothing() {
    let root = temp_root("set-ro");
    // 只读档没有开关:"给 sysinfo 开授权"本身就是概念错误。
    for cap in all_readonly() {
        let err = capswitch::set(&root, cap, true).expect_err("{cap:?} 是只读档,set 必须拒");
        assert!(matches!(err, capswitch::SetError::ReadOnly(_)), "{err}");
    }
    assert!(!root.join("capabilities.json").exists());
}

// ── 两文件两契约(旧仓 guarded.go A2 的物理分离语义) ────────────

#[test]
fn master_and_grants_fail_independently() {
    let root = temp_root("two-files");
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("portscan", "true"), ("envcheck", "true")]),
    );
    write_raw(&root, "destructive.json", "{{{坏闸");
    // 总闸坏:只闸杀伤档;出网/改机器照常(否则一次写坏 destructive.json
    // 就把整个面板连坐,旧仓"连坐封死"教训的反向应用)。
    assert_eq!(
        capswitch::check(&root, Capability::PortScan),
        Decision::Allowed
    );
    assert_eq!(
        capswitch::check(&root, Capability::Envcheck),
        Decision::Allowed
    );
    assert!(matches!(
        capswitch::check(&root, Capability::Portkill),
        Decision::NotGranted
    ));
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[("portkill", "true")]),
    );
    assert!(matches!(
        capswitch::check(&root, Capability::Portkill),
        Decision::MasterGateUntrusted(_)
    ));
    // grants 坏反过来不污染总闸读侧。
    write_raw(&root, "capabilities.json", "坏");
    assert!(matches!(
        capswitch::file_status(&root),
        GrantFile::Untrusted(_)
    ));
    assert!(matches!(
        capswitch::master_gate(&root),
        MasterGate::Untrusted(_)
    ));
}

// ── 表驱动总表:档位 × 判定形状,防"档位漂移" ──────────────────

#[test]
fn tier_table_pins_disk_keys_and_gate_shapes() {
    // 键名是面板/装配根/未来 MCP 通道的契约字面量,漂一字即"未知键"全场拒读。
    let want: Vec<(&str, Tier, Option<&str>)> = vec![
        ("Sysinfo", Tier::ReadOnly, None),
        ("PortkillQuery", Tier::ReadOnly, None),
        ("Wifi", Tier::ReadOnly, None),
        ("EnvcheckDetect", Tier::ReadOnly, None),
        ("PublicIp", Tier::Network, Some("publicip")),
        ("PortScan", Tier::Network, Some("portscan")),
        ("Lan", Tier::Network, Some("lan")),
        ("FileShare", Tier::Network, Some("fileshare")),
        ("Envcheck", Tier::Mutate, Some("envcheck")),
        ("Wsl", Tier::Mutate, Some("wsl")),
        ("WslStart", Tier::Mutate, Some("wsl_start")),
        ("WslStop", Tier::Mutate, Some("wsl_stop")),
        ("Portkill", Tier::Kill, Some("portkill")),
    ];
    assert_eq!(Capability::ALL.len(), want.len());
    let root = temp_root("tier-table");
    // 全键显式 true + 总闸开:每档各钉一种"放行形状"的来源。
    write_raw(
        &root,
        "capabilities.json",
        &grants_json(&[
            ("publicip", "true"),
            ("portscan", "true"),
            ("lan", "true"),
            ("fileshare", "true"),
            ("envcheck", "true"),
            ("wsl", "true"),
            ("wsl_start", "true"),
            ("wsl_stop", "true"),
            ("portkill", "true"),
        ]),
    );
    write_raw(&root, "destructive.json", r#"{"version":1,"enabled":true}"#);
    for (name, tier, key) in &want {
        let cap = Capability::ALL
            .iter()
            .find(|c| &format!("{c:?}") == name)
            .unwrap_or_else(|| panic!("表外能力 {name}"));
        assert_eq!(cap.tier(), *tier, "{name} 档位漂移");
        assert_eq!(cap.key(), *key, "{name} 键名漂移");
    }
    // D57a ② 的口径:portkill 的**查询**半边即便在默认全关下也必须能用。
    assert!(capswitch::check(&root, Capability::PortkillQuery).is_allowed());
    assert_eq!(
        capswitch::check(&root, Capability::Portkill),
        Decision::Allowed
    );
}

/// **墓碑纪律**(2026-12-07 wsl 键拆两枚时立):键位与盘名必须留着(否则存量档里那行
/// `"wsl"` 变成未知键 ⇒ 整份授权档不采信、**全部**受闸能力连坐封死 —— 那条后果由
/// `unknown_grant_key_fails_closed_for_entire_file` 钉着),但它**零消费点**:
/// ① 今天只有 `Wsl` 一枚墓碑(再留第二枚必须连这条一起改并说明为什么);
/// ② 盘名还认(`from_key("wsl")` 必须命中,这是"不连坐"的另一半);
/// ③ 词表必须自曝"已拆两枚、不再消费" —— 否则设置页那一行会把它演成还在用的开关。
#[test]
fn tombstone_keeps_its_disk_key_but_owns_no_button() {
    let tombs: Vec<_> = Capability::ALL
        .iter()
        .copied()
        .filter(|c| c.is_tombstone())
        .collect();
    assert_eq!(
        tombs.as_slice(),
        &[Capability::Wsl],
        "墓碑位必须点名:今天只允许 Wsl 一枚"
    );
    assert_eq!(
        Capability::from_key("wsl"),
        Some(Capability::Wsl),
        "盘名不许消失:存量档那行 \"wsl\" 必须还能解析成合法键"
    );
    assert!(
        !Capability::WslStart.is_tombstone() && !Capability::WslStop.is_tombstone(),
        "拆出来的两枚是真键,不许被标成墓碑(标了就等于自己把自己闸死)"
    );
    for c in [Capability::WslStart, Capability::WslStop] {
        assert_eq!(c.tier(), Tier::Mutate, "{c:?} 档位漂移");
        assert!(c.key().is_some(), "{c:?} 必须有盘名");
    }
    assert!(
        Capability::Wsl.label_cn().contains("已拆"),
        "墓碑的屏上词表必须自曝状态,不然机主以为它还在放行:{}",
        Capability::Wsl.label_cn()
    );
}

/// Decision 的 Display 是日志/面板话术面:每档都得有非空人话,不允许吞 reason。
#[test]
fn decision_display_covers_every_variant() {
    let cases = [
        Decision::ReadOnlyAllowed,
        Decision::Allowed,
        Decision::NotGranted,
        Decision::GrantUntrusted("x".into()),
        Decision::MasterGateClosed("y".into()),
        Decision::MasterGateUntrusted("z".into()),
    ];
    for c in &cases {
        let text = c.to_string();
        assert!(!text.is_empty(), "{c:?} 的话术为空");
        match c {
            Decision::GrantUntrusted(r)
            | Decision::MasterGateClosed(r)
            | Decision::MasterGateUntrusted(r) => {
                assert!(text.contains(r.as_str()), "{c:?}: reason 必须进话术")
            }
            _ => {}
        }
    }
}
