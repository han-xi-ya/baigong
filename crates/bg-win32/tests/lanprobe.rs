//! `bg_win32::lanprobe`(lan 取数件)判据:解析/裁决层全吃**固定字节样本**(零系统调用),
//! 真机段只读(邻居表枚举 + 回环/网关 ICMP)。
//!
//! 这一族钉死三件事(任务书硬口径):
//! 1. **invalid 不当在线**:`NlnsUnreachable/NlnsIncomplete`(以及没学过的档)永远进不了
//!    [`mac_supply`] / [`reachable_ips`];
//! 2. **`NoResponse` 与 `Timeout` 是两档**:`echo_verdict` 的表驱动判据把两档各自的回码
//!    钉在原位,谁也不许折进谁;
//! 3. **失败必须出声**:API 失败([`LanError::Api`])、回包畸形([`ParseError`] 三档)、
//!    发不出去([`EchoVerdict::Refused`] 带码)各走各的路,不吞成空表/空回音。

use std::net::Ipv4Addr;

use bg_win32::lanprobe::{
    self as lp, mac_supply, parse_echo_reply, parse_ipnet_table2, reachable_ips, EchoReply,
    EchoVerdict, NlState, ParseError,
};

// ---------------------------------------------------------------------------
// 合成 MIB_IPNET_TABLE2 缓冲(布局账在 lanprobe.rs 模块头:表头 8、行宽 88)
// ---------------------------------------------------------------------------

fn put_u16(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

/// 造一块含 `n` 行的完整表缓冲(行内容随后逐格填)。
fn table_buf(rows: u32) -> Vec<u8> {
    let mut b = vec![0u8; lp::IPNET_TABLE2_HEADER + rows as usize * lp::IPNET_ROW2];
    put_u32(&mut b, 0, rows);
    b
}

/// 在表缓冲第 `i` 行填一个 v4 邻居(偏移按 netioapi.h:1920 行内账)。
fn fill_v4_row(
    b: &mut [u8],
    i: usize,
    ip: [u8; 4],
    mac: &[u8],
    if_index: u32,
    state: u32,
    flags: u8,
) {
    let row = lp::IPNET_TABLE2_HEADER + i * lp::IPNET_ROW2;
    put_u16(b, row, lp::AF_INET);
    b[row + 4..row + 8].copy_from_slice(&ip);
    put_u32(b, row + 28, if_index);
    b[row + 40..row + 40 + mac.len()].copy_from_slice(mac);
    put_u32(b, row + 72, mac.len() as u32);
    put_u32(b, row + 76, state);
    b[row + 80] = flags;
}

const MAC_A: &[u8] = &[0x00, 0x11, 0x22, 0x33, 0x44, 0x55];
const MAC_B: &[u8] = &[0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff];

// ---------------------------------------------------------------------------
// 解析层判据(零系统调用)
// ---------------------------------------------------------------------------

#[test]
fn parses_rows_with_typed_states_and_order() {
    // 4 行:可达+MAC / v6(跳过)/ 陈旧无MAC / 不可达带残影字节
    let mut b = table_buf(4);
    fill_v4_row(&mut b, 0, [192, 168, 1, 10], MAC_A, 12, 5, 0x00);
    let r1 = lp::IPNET_TABLE2_HEADER + lp::IPNET_ROW2;
    put_u16(&mut b, r1, lp::AF_INET6); // v6 行:族对上即可,其余留零
    fill_v4_row(&mut b, 2, [192, 168, 1, 20], &[], 12, 4, 0x00);
    fill_v4_row(&mut b, 3, [192, 168, 1, 30], MAC_B, 12, 0, 0x02);
    let rows = parse_ipnet_table2(&b).expect("合成表可解析");
    assert_eq!(
        rows.len(),
        3,
        "v6 行按口径跳过,其余全出(含 invalid 档——如实列出不等于当在线)"
    );
    assert_eq!(rows[0].ip, Ipv4Addr::new(192, 168, 1, 10));
    assert_eq!(rows[0].mac.as_deref(), Some("00:11:22:33:44:55"));
    assert_eq!(rows[0].interface_index, 12);
    assert_eq!(rows[0].state, NlState::Reachable);
    assert!(!rows[0].is_router());
    assert_eq!(rows[1].ip, Ipv4Addr::new(192, 168, 1, 20));
    assert_eq!(
        rows[1].mac, None,
        "phys_len=0 是'这条没解析出物理地址',不是失败"
    );
    assert_eq!(rows[1].state, NlState::Stale);
    assert_eq!(rows[2].state, NlState::Unreachable);
    assert_eq!(
        rows[2].mac.as_deref(),
        Some("aa:bb:cc:dd:ee:ff"),
        "表行如实带 MAC(残影),但下一档判据决定它不算在线证据"
    );
    assert!(rows[2].is_unreachable_bit());
}

#[test]
fn router_flag_tier_is_verbatim() {
    let mut b = table_buf(1);
    fill_v4_row(&mut b, 0, [10, 0, 0, 1], MAC_A, 4, 5, 0x01);
    let rows = parse_ipnet_table2(&b).unwrap();
    assert!(rows[0].is_router());
}

#[test]
fn empty_table_is_a_fact_not_an_error() {
    let b = table_buf(0);
    assert_eq!(parse_ipnet_table2(&b).unwrap(), Vec::new());
}

#[test]
fn truncated_table_errors_instead_of_dropping_rows() {
    // 表头说 2 行,缓冲只装得下 1 行(行宽 88)——nettab 分歧 1 同纪律:红,不静默少报。
    let mut b = table_buf(2);
    fill_v4_row(&mut b, 0, [192, 168, 1, 1], MAC_A, 12, 5, 0);
    b.truncate(lp::IPNET_TABLE2_HEADER + lp::IPNET_ROW2);
    let err = parse_ipnet_table2(&b).expect_err("截断必须报错");
    assert!(
        matches!(err, ParseError::Truncated { rows: 2, got, .. } if got == lp::IPNET_TABLE2_HEADER + lp::IPNET_ROW2),
        "截断档要点名声明行数与实际字节:{err}"
    );
}

#[test]
fn header_below_minimum_errors() {
    let err = parse_ipnet_table2(&[0u8; 5]).expect_err("连表头都不完整");
    assert!(matches!(err, ParseError::Truncated { .. }), "{err}");
}

#[test]
fn oversize_phys_len_names_the_row() {
    let mut b = table_buf(1);
    fill_v4_row(&mut b, 0, [192, 168, 1, 2], MAC_A, 12, 5, 0);
    put_u32(&mut b, lp::IPNET_TABLE2_HEADER + 72, 33); // IF_MAX_PHYS_ADDRESS_LENGTH=32 超界
    let err = parse_ipnet_table2(&b).expect_err("形状不认必须出声");
    assert!(
        matches!(err, ParseError::BadPhysLen { row: 0, len: 33 }),
        "{err}"
    );
}

#[test]
fn phys_len_within_cap_but_over_mac_text_cap_yields_none() {
    // 16 字节物理地址(在 32 上限内)不是格式层认识的 MAC 形 → mac=None,行照出,不冒充。
    let mut b = table_buf(1);
    fill_v4_row(&mut b, 0, [192, 168, 1, 3], MAC_A, 12, 5, 0);
    put_u32(&mut b, lp::IPNET_TABLE2_HEADER + 72, 16);
    let rows = parse_ipnet_table2(&b).unwrap();
    assert_eq!(rows[0].mac, None);
}

#[test]
fn unknown_family_is_malformed_not_skipped() {
    // 族既不 v4 也不 v6:偏移折错的信号(最要防的正是这一族),必须红。
    let mut b = table_buf(1);
    fill_v4_row(&mut b, 0, [192, 168, 1, 4], MAC_A, 12, 5, 0);
    put_u16(&mut b, lp::IPNET_TABLE2_HEADER, 999);
    let err = parse_ipnet_table2(&b).expect_err("族不认");
    assert!(
        matches!(
            err,
            ParseError::BadFamily {
                row: 0,
                family: 999
            }
        ),
        "{err}"
    );
}

// ---------------------------------------------------------------------------
// 档位与"invalid 不当在线"判据
// ---------------------------------------------------------------------------

#[test]
fn state_code_roundtrip_and_other_passthrough() {
    for code in 0..=6u32 {
        assert_eq!(NlState::from_code(code).code(), code);
    }
    assert_eq!(NlState::from_code(7), NlState::Other(7));
    assert_eq!(NlState::from_code(u32::MAX), NlState::Other(u32::MAX));
    assert_eq!(NlState::Other(7).code(), 7);
    assert!(
        lp::NlState::Other(9).says().contains("9"),
        "未收录档要带原码说话"
    );
}

#[test]
fn resolved_tier_table() {
    assert!(NlState::Stale.is_resolved());
    assert!(NlState::Reachable.is_resolved());
    assert!(NlState::Permanent.is_resolved());
    assert!(!NlState::Unreachable.is_resolved());
    assert!(!NlState::Incomplete.is_resolved());
    assert!(!NlState::Probe.is_resolved());
    assert!(!NlState::Delay.is_resolved());
    assert!(!NlState::Other(9).is_resolved(), "没学过的档宁缺毋滥");
}

fn neighbor(ip: [u8; 4], mac: Option<&'static str>, state: NlState) -> lp::Neighbor {
    lp::Neighbor {
        ip: Ipv4Addr::from(ip),
        mac: mac.map(String::from),
        interface_index: 12,
        state,
        flags: 0,
    }
}

#[test]
fn invalid_entries_never_count_as_online() {
    let rows = vec![
        neighbor(
            [192, 168, 1, 1],
            Some("00:00:00:00:00:01"),
            NlState::Reachable,
        ),
        neighbor([192, 168, 1, 2], Some("00:00:00:00:00:02"), NlState::Stale),
        neighbor(
            [192, 168, 1, 3],
            Some("00:00:00:00:00:03"),
            NlState::Permanent,
        ),
        neighbor(
            [192, 168, 1, 4],
            Some("00:00:00:00:00:04"),
            NlState::Unreachable,
        ),
        neighbor(
            [192, 168, 1, 5],
            Some("00:00:00:00:00:05"),
            NlState::Incomplete,
        ),
        neighbor(
            [192, 168, 1, 6],
            Some("00:00:00:00:00:06"),
            NlState::Other(9),
        ),
        neighbor([192, 168, 1, 7], None, NlState::Reachable), // 可达却没 MAC:也不当在线证据
        // 本机实测真形:224/239 段 Permanent 多播行挂 01:00:5e:* 组 MAC——不是设备,不进在线侧
        neighbor(
            [239, 255, 255, 250],
            Some("01:00:5e:7f:ff:fa"),
            NlState::Permanent,
        ),
    ];
    let supply = mac_supply(&rows);
    let mut want_keys = vec![
        Ipv4Addr::new(192, 168, 1, 1),
        Ipv4Addr::new(192, 168, 1, 2),
        Ipv4Addr::new(192, 168, 1, 3),
    ];
    want_keys.sort_unstable();
    let got_keys: Vec<Ipv4Addr> = supply.keys().copied().collect();
    assert_eq!(got_keys, want_keys, "供给表只收判定档、有 MAC 且非多播的行");
    assert_eq!(
        reachable_ips(&rows),
        want_keys,
        "在线证据集合与供给表同一过滤口径"
    );
    for ip in [4u8, 5, 6, 7] {
        assert!(
            !supply.contains_key(&Ipv4Addr::new(192, 168, 1, ip)),
            "invalid/未收录档 {ip} 不许出现在在线侧"
        );
    }
    assert!(
        !supply.contains_key(&Ipv4Addr::new(239, 255, 255, 250))
            && !reachable_ips(&rows).contains(&Ipv4Addr::new(239, 255, 255, 250)),
        "多播组档不许冒充在线设备"
    );
}

#[test]
fn mac_supply_last_row_wins_like_hanxi_map() {
    // hanxi service.go:280-282 逐条覆写 map;百工同形(表内序无语义)。
    let rows = vec![
        neighbor([192, 168, 1, 1], Some("00:00:00:00:00:0a"), NlState::Stale),
        neighbor(
            [192, 168, 1, 1],
            Some("00:00:00:00:00:0b"),
            NlState::Reachable,
        ),
    ];
    assert_eq!(
        mac_supply(&rows)[&Ipv4Addr::new(192, 168, 1, 1)],
        "00:00:00:00:00:0b"
    );
}

// ---------------------------------------------------------------------------
// 回包记录与四态裁决判据(表驱动,零系统调用)
// ---------------------------------------------------------------------------

/// 40 字节 `ICMP_ECHO_REPLY` 样本(x64 布局账在模块头)。
fn reply_bytes(address: [u8; 4], status: u32, rtt: u32, data_size: u16) -> Vec<u8> {
    let mut b = vec![0u8; lp::ICMP_ECHO_REPLY];
    b[0..4].copy_from_slice(&address);
    put_u32(&mut b, 4, status);
    put_u32(&mut b, 8, rtt);
    put_u16(&mut b, 12, data_size);
    b
}

#[test]
fn parses_echo_reply_header() {
    let b = reply_bytes([192, 168, 1, 1], 0, 7, 12);
    let r = parse_echo_reply(&b).expect("40 字节完整记录");
    assert_eq!(
        r,
        EchoReply {
            address: Ipv4Addr::new(192, 168, 1, 1),
            status: 0,
            rtt_ms: 7,
            data_size: 12
        }
    );
    // 地址字节 = 点分序(发送侧 u32::from_le_bytes(octets) 的镜像约定,hanxi net.go:291 同形)
    let alt = reply_bytes([10, 0, 0, 254], lp::IP_DEST_HOST_UNREACHABLE, 0, 0);
    let r2 = parse_echo_reply(&alt).unwrap();
    assert_eq!(r2.address, Ipv4Addr::new(10, 0, 0, 254));
    assert_eq!(r2.status, lp::IP_DEST_HOST_UNREACHABLE);
}

#[test]
fn short_echo_reply_is_none_not_zero_fill() {
    assert_eq!(
        parse_echo_reply(&reply_bytes([1, 1, 1, 1], 0, 0, 0)[..15]),
        None
    );
    assert_eq!(parse_echo_reply(&[]), None);
}

#[test]
fn alive_carries_clamped_rtt() {
    // hanxi net.go:318-320 + service.go:355-357:rtt 0 钳 1(局域网极低延迟)。
    let r = reply_bytes([192, 168, 1, 1], lp::IP_SUCCESS, 0, 12);
    let p = parse_echo_reply(&r).unwrap();
    assert_eq!(
        lp::echo_verdict(1, 0, Some(&p)),
        EchoVerdict::Alive { rtt_ms: 1 }
    );
    let r = reply_bytes([192, 168, 1, 1], lp::IP_SUCCESS, 5, 12);
    let p = parse_echo_reply(&r).unwrap();
    assert_eq!(
        lp::echo_verdict(1, 0, Some(&p)),
        EchoVerdict::Alive { rtt_ms: 5 }
    );
}

#[test]
fn timeout_and_no_response_stay_split_on_both_paths() {
    // ret==0 路(发送/等待以错误收场)与 ret>0 路(有记录但记录报超时)都要分档。
    assert_eq!(
        lp::echo_verdict(0, lp::IP_REQ_TIMED_OUT, None),
        EchoVerdict::Timeout
    );
    let r = reply_bytes([1, 1, 1, 1], lp::IP_REQ_TIMED_OUT, 0, 0);
    let p = parse_echo_reply(&r).unwrap();
    assert_eq!(lp::echo_verdict(1, 0, Some(&p)), EchoVerdict::Timeout);
    for status in [
        lp::IP_GENERAL_FAILURE,
        lp::IP_DEST_NET_UNREACHABLE,
        lp::IP_DEST_HOST_UNREACHABLE,
        lp::IP_DEST_PROT_UNREACHABLE,
        lp::IP_DEST_PORT_UNREACHABLE,
        lp::IP_DEST_UNREACHABLE,
    ] {
        assert_eq!(
            lp::echo_verdict(0, status, None),
            EchoVerdict::NoResponse { status },
            "回码 {status} 是'确知没人应',不许折进超时"
        );
        let r = reply_bytes([1, 1, 1, 1], status, 0, 0);
        let p = parse_echo_reply(&r).unwrap();
        assert_eq!(
            lp::echo_verdict(1, 0, Some(&p)),
            EchoVerdict::NoResponse { status },
            "同码走 ret>0 路也得同一档"
        );
    }
}

#[test]
fn ret0_unknown_code_is_refused_not_no_response() {
    // 没学过的码(ret==0):不替回包猜"没人在线",带原码落发不出去档。
    for code in [
        5u32, /* ERROR_ACCESS_DENIED */
        87, 11018, 11025, 11028, 99999, 0,
    ] {
        let v = lp::echo_verdict(0, code, None);
        match v {
            EchoVerdict::Refused { api, code: got } => {
                assert_eq!(api, "IcmpSendEcho2");
                assert_eq!(got, code);
            }
            other => panic!("未知码 {code} 不该落 {other:?}"),
        }
    }
}

#[test]
fn ret_positive_but_unparsable_reply_refused_with_count() {
    // ret>0 却拿不出完整记录:形状问题,带条数上屏,绝不冒充 Alive/NoResponse。
    assert_eq!(
        lp::echo_verdict(2, 0, None),
        EchoVerdict::Refused {
            api: "IcmpSendEcho2(回包记录读不成形)",
            code: 2
        }
    );
}

#[test]
fn four_says_are_pairwise_distinct() {
    // 屏上话术四档互不相同(NoResponse 与 Timeout 折档正是任务书点名的失真)。
    let says = [
        EchoVerdict::Alive { rtt_ms: 3 }.says(),
        EchoVerdict::NoResponse {
            status: lp::IP_GENERAL_FAILURE,
        }
        .says(),
        EchoVerdict::Timeout.says(),
        EchoVerdict::Refused {
            api: "IcmpSendEcho2",
            code: 5,
        }
        .says(),
    ];
    for i in 0..says.len() {
        for j in i + 1..says.len() {
            assert_ne!(says[i], says[j], "{says:?}");
        }
    }
    assert!(says[0].contains("3"));
    assert!(says[3].contains("5"));
    assert_ne!(
        EchoVerdict::NoResponse {
            status: lp::IP_GENERAL_FAILURE
        }
        .says(),
        EchoVerdict::NoResponse {
            status: lp::IP_DEST_HOST_UNREACHABLE
        }
        .says(),
        "NoResponse 内部各回码话术也分得开(单源 says 的意义)"
    );
}

#[test]
fn constants_match_sdk_ground_truth() {
    // 数字防手滑:与本机 SDK 头实测值对表(IPExport.h / netioapi.h / nldef.h)。
    assert_eq!(lp::PROBE_TIMEOUT_MS, 1_200); // hanxi service.go:332
    assert_eq!(lp::IPNET_ROW2, 88);
    assert_eq!(lp::ICMP_ECHO_REPLY, 40);
    assert_eq!(lp::IF_MAX_PHYS_ADDRESS_LENGTH, 32);
    assert_eq!(lp::IP_REQ_TIMED_OUT, 11010);
    assert_eq!(lp::IP_GENERAL_FAILURE, 11050);
    assert_eq!(lp::AF_INET, 2);
    assert_eq!(lp::AF_INET6, 23);
}

// ---------------------------------------------------------------------------
// 真机只读实测
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_machine_neighbors_are_listed_verbatim() {
    let rows = lp::neighbors().expect("GetIpNetTable2 读本机邻居缓存");
    println!(
        "--- 本机实测(bg_win32::lanprobe::neighbors)--- 共 {} 行(v4) ---",
        rows.len()
    );
    for n in rows.iter().take(12) {
        println!(
            "ip={} mac={:?} idx={} state={}({}) says={:?} router={} 在线证据={}",
            n.ip,
            n.mac,
            n.interface_index,
            n.state.code(),
            n.state.says(),
            n.state.says(),
            n.is_router(),
            n.is_online_evidence()
        );
    }
    for n in &rows {
        if let Some(mac) = &n.mac {
            let parts: Vec<&str> = mac.split(':').collect();
            assert!(
                parts.len() <= 8
                    && parts.iter().all(|p| p.len() == 2
                        && p.chars()
                            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())),
                "MAC 串必须是小写冒号形(与网卡表/旧仓同形):{mac:?}"
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn real_machine_self_ips_contain_loopback() {
    let ips = lp::self_ips().expect("netif::adapters 读本机网卡表");
    println!("--- 本机实测(self_ips)--- {ips:?}");
    assert!(
        ips.contains(&Ipv4Addr::new(127, 0, 0, 1)),
        "环回 127.0.0.1 必在 self 集合(全收口径,照 hanxi service.go:284-291)"
    );
    let mut sorted = ips.clone();
    sorted.sort_unstable();
    assert_eq!(ips, sorted, "self_ips 契约:升序去重");
}

#[cfg(windows)]
#[test]
fn real_machine_ping_loopback_is_alive() {
    // 回环是唯一无条件合法的靶(facts.rs::SELF_TARGET_NOTE)。
    let v = lp::ping(Ipv4Addr::LOCALHOST, lp::PROBE_TIMEOUT_MS).expect("本机有 ICMP 通道");
    println!("--- 本机实测(ping 127.0.0.1)--- {v:?} {}", v.says());
    match v {
        EchoVerdict::Alive { rtt_ms } => assert!(rtt_ms >= 1, "rtt 钳位口径:Alive 恒 ≥1"),
        other => panic!("回环必须可达(本地协议栈无条件应答),实得 {other:?}"),
    }
}

#[cfg(windows)]
#[test]
fn real_machine_ping_default_gateway_best_effort() {
    // 网关候选启发式(本机实测修正,2026-12-07 → 见下注):IsRouter 位在自家网关行上是
    // false(该位只对 RA 邻居可靠),不能当闸;改用「与本机某地址同 /24、ARP 判定档可达、
    // 有 MAC、非本机、state=Reachable(新鲜证据)」的首行。没有候选就如实跳过。
    // rtt 原文进测试输出(交付汇报引用)。
    let rows = lp::neighbors().expect("GetIpNetTable2");
    let selfs = lp::self_ips().expect("netif::adapters");
    let mut targets: Vec<(Ipv4Addr, String)> = Vec::new();
    for n in rows
        .iter()
        .filter(|n| n.is_online_evidence() && n.state == NlState::Reachable)
    {
        if selfs.contains(&n.ip) {
            continue;
        }
        let o = n.ip.octets();
        if selfs.iter().any(|s| s.octets()[..3] == o[..3]) {
            targets.push((n.ip, n.mac.clone().unwrap_or_default()));
        }
    }
    if targets.is_empty() {
        println!("--- 本机实测(ping 网关)--- 同段无新鲜可达候选,跳过(如实) ---");
        return;
    }
    for (ip, mac) in targets.iter().take(3) {
        let v = lp::ping(*ip, lp::PROBE_TIMEOUT_MS).expect("本机有 ICMP 通道");
        println!(
            "--- 本机实测(ping 网关候选 {ip} mac={mac},启发式同段可达首行)--- {v:?} {}",
            v.says()
        );
        assert!(
            matches!(v, EchoVerdict::Alive { .. }),
            "ARP 判 Reachable 的同段邻居应应答 ICMP(新鲜 ARP 证据 + 内核同路径);真不回请把本行输出交回主会话改判"
        );
    }
}
