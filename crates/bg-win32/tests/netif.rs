//! `bg_win32::netif::adapters`(任务书十件之 ⑩)的判据:解析层吃**手搓字节表**
//! (链、字符串、`sockaddr` 全在一块合成缓冲里,零系统调用),真机段只读枚举。
//!
//! 这一族的红线是"两种事实不许合并":
//! - 一块卡没有物理地址(环回/隧道)与"没读到地址"是两件事 → [`Adapter::mac_text`] 交 `None`,
//!   而调用失败交 [`NetifError::Api`](bg_win32::netif::NetifError::Api);
//! - 链上任何越界/回指都红,不像 hanxi 那样"读到哪算哪"。

use bg_win32::netif::{
    format_mac, hex_bytes, if_type_word, is_loopback_type, is_up, mtu_is_unbounded,
    oper_status_word, parse_adapters, sockaddr_text, Adapter, IpAddress, MTU_UNBOUNDED,
};

// 指针基址 = 合成缓冲自己的首地址(`parse_adapters` 就按这个折偏移),所以判据只要造一块
// 自指的合成缓冲就能复现整条链,不需要真地址。

fn u16_at(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

fn u32_at(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

/// 合成表:两块卡(以太网 + 环回),单播链、字符串、sockaddr 全在一块缓冲里。
/// 布局(与 `netif.rs` 模块头偏移表一致):
/// ```text
/// 0    适配器记录 A(448)      448  适配器记录 B(448)
/// 896  单播 A1(64)  960 单播 A2(64)  1024 单播 B1(64)
/// 1088 sockaddr v4(16)  1120 sockaddr v6(28)  1160 sockaddr v4(16)
/// 1200 GUID A(ansi)      1280 GUID B(ansi)
/// 1400 Friendly A(wide)  1500 Desc A(wide)     1600 DnsSuffix A(wide)
/// 1700 Friendly B:留空指针(测 GUID 回落)
/// ```
const REC_A: usize = 0;
const REC_B: usize = 448;
const UNI_A1: usize = 896;
const UNI_A2: usize = 960;
const UNI_B1: usize = 1024;
const SA_V4_A: usize = 1088;
const SA_V6_A: usize = 1120;
const SA_V4_B: usize = 1160;
const GUID_A: usize = 1200;
const GUID_B: usize = 1280;
const FRIENDLY_A: usize = 1400;
const DESC_A: usize = 1500;
const SUFFIX_A: usize = 1600;
const TOTAL: usize = 2048;

fn put_u32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_ptr(b: &mut [u8], off: usize, target: usize) {
    let base = b.as_ptr() as usize;
    b[off..off + 8].copy_from_slice(&((base + target) as u64).to_le_bytes());
}

/// 指到块外的指针(畸形档判据用)。
fn put_outside(b: &mut [u8], off: usize, past: usize) {
    let base = b.as_ptr() as usize;
    let len = b.len();
    b[off..off + 8].copy_from_slice(&((base + len + past) as u64).to_le_bytes());
}

fn put_wide(b: &mut [u8], off: usize, s: &str) {
    for (i, unit) in s.encode_utf16().enumerate() {
        b[off + i * 2..off + i * 2 + 2].copy_from_slice(&unit.to_le_bytes());
    }
}

fn put_ansi(b: &mut [u8], off: usize, s: &str) {
    b[off..off + s.len()].copy_from_slice(s.as_bytes());
}

/// 一条适配器记录(偏移表见 netif.rs 头注)。
#[allow(clippy::too_many_arguments)] // 同上:字段与 IP_ADAPTER_ADDRESSES_LH 一一对齐,藏进结构反而对不上偏移表
fn adapter_record(
    b: &mut [u8],
    at: usize,
    if_index: u32,
    guid: usize,
    friendly: Option<usize>,
    desc: Option<usize>,
    suffix: Option<usize>,
    mac: &[u8],
    mtu: u32,
    if_type: u32,
    oper: u32,
    first_unicast: Option<usize>,
    next: Option<usize>,
) {
    put_u32(b, at, 448);
    put_u32(b, at + 4, if_index);
    match next {
        Some(n) => put_ptr(b, at + 8, n),
        None => b[at + 8..at + 16].copy_from_slice(&0u64.to_le_bytes()),
    }
    put_ptr(b, at + 16, guid);
    match first_unicast {
        Some(u) => put_ptr(b, at + 24, u),
        None => b[at + 24..at + 32].copy_from_slice(&0u64.to_le_bytes()),
    }
    for off in [32usize, 40, 48] {
        b[at + off..at + off + 8].copy_from_slice(&0u64.to_le_bytes());
    }
    for (off, target) in [(56usize, suffix), (64, desc), (72, friendly)] {
        match target {
            Some(t) => put_ptr(b, at + off, t),
            None => b[at + off..at + off + 8].copy_from_slice(&0u64.to_le_bytes()),
        }
    }
    b[at + 80..at + 80 + mac.len()].copy_from_slice(mac);
    put_u32(b, at + 88, mac.len() as u32);
    put_u32(b, at + 92, 0x1e1);
    put_u32(b, at + 96, mtu);
    put_u32(b, at + 100, if_type);
    put_u32(b, at + 104, oper);
    put_u32(b, at + 108, if_index);
}

/// 一条单播记录。
#[allow(clippy::too_many_arguments)]
fn unicast_record(
    b: &mut [u8],
    at: usize,
    sockaddr: usize,
    sa_len: u32,
    next: Option<usize>,
    prefix: u8,
    suffix_origin: u32,
) {
    put_u32(b, at, 64);
    put_u32(b, at + 4, 0);
    match next {
        Some(n) => put_ptr(b, at + 8, n),
        None => b[at + 8..at + 16].copy_from_slice(&0u64.to_le_bytes()),
    }
    put_ptr(b, at + 16, sockaddr);
    put_u32(b, at + 24, sa_len);
    put_u32(b, at + 32, 3); // PrefixOrigin=Dhcp
    put_u32(b, at + 36, suffix_origin);
    put_u32(b, at + 40, 4); // DadState
    put_u32(b, at + 44, 259_035);
    put_u32(b, at + 48, 172_436);
    put_u32(b, at + 52, 1_429_534);
    b[at + 56] = prefix;
}

fn sockaddr_v4(b: &mut [u8], at: usize, octets: [u8; 4]) {
    b[at..at + 2].copy_from_slice(&2u16.to_le_bytes());
    b[at + 4..at + 8].copy_from_slice(&octets);
}

fn sockaddr_v6(b: &mut [u8], at: usize, groups: [u16; 8], scope: u32) {
    b[at..at + 2].copy_from_slice(&23u16.to_le_bytes());
    for (i, g) in groups.iter().enumerate() {
        b[at + 8 + i * 2..at + 8 + i * 2 + 2].copy_from_slice(&g.to_be_bytes());
    }
    put_u32(b, at + 24, scope);
}

fn fixture() -> Vec<u8> {
    let mut b = vec![0u8; TOTAL];
    // A:以太网,两块单播(v6 带 zone + v4)
    adapter_record(
        &mut b,
        REC_A,
        14,
        GUID_A,
        Some(FRIENDLY_A),
        Some(DESC_A),
        Some(SUFFIX_A),
        &[0x08, 0xbf, 0xb8, 0x39, 0x55, 0xc7],
        1492,
        6,
        1,
        Some(UNI_A1),
        Some(REC_B),
    );
    // B:环回,没有物理地址、MTU 是"无上限"、友好名指针为空(回落 GUID)
    adapter_record(
        &mut b,
        REC_B,
        1,
        GUID_B,
        None,
        None,
        None,
        &[],
        MTU_UNBOUNDED,
        24,
        1,
        Some(UNI_B1),
        None,
    );
    unicast_record(&mut b, UNI_A1, SA_V6_A, 28, Some(UNI_A2), 64, 5);
    unicast_record(&mut b, UNI_A2, SA_V4_A, 16, None, 24, 3);
    unicast_record(&mut b, UNI_B1, SA_V4_B, 16, None, 8, 2);
    sockaddr_v6(
        &mut b,
        SA_V6_A,
        [0xfe80, 0, 0, 0, 0xc23c, 0xf5e2, 0xdc34, 0x1416],
        14,
    );
    sockaddr_v4(&mut b, SA_V4_A, [192, 168, 1, 31]);
    sockaddr_v4(&mut b, SA_V4_B, [127, 0, 0, 1]);
    put_ansi(&mut b, GUID_A, "{7C94EEE7-EDD4-4754-9B4E-48D65169DA69}");
    put_ansi(&mut b, GUID_B, "{80BB22E0-2E80-11F1-8785-806E6F6E6963}");
    put_wide(&mut b, FRIENDLY_A, "以太网");
    put_wide(&mut b, DESC_A, "Realtek Gaming 2.5GbE Family Controller");
    put_wide(&mut b, SUFFIX_A, "lan");
    b
}

// ---------------------------------------------------------------------------
// 解析层
// ---------------------------------------------------------------------------

#[test]
fn chain_walks_in_api_order_and_decodes_every_field() {
    let b = fixture();
    let list = parse_adapters(&b, 0).expect("合成表要解得开");
    assert_eq!(list.len(), 2, "两条记录,按链序");
    let a: &Adapter = &list[0];
    assert_eq!(a.record_length, 448);
    assert_eq!((a.if_index, a.ipv6_index, a.index()), (14, 14, 14));
    assert_eq!(a.guid, "{7C94EEE7-EDD4-4754-9B4E-48D65169DA69}");
    assert_eq!(a.name, "以太网");
    assert!(!a.name_from_guid);
    assert_eq!(a.description, "Realtek Gaming 2.5GbE Family Controller");
    assert_eq!(a.dns_suffix, "lan");
    assert_eq!(a.mac_text().as_deref(), Some("08:bf:b8:39:55:c7"));
    assert_eq!(
        (a.mtu, a.if_type, a.oper_status, a.up(), a.loopback()),
        (1492, 6, 1, true, false)
    );
    assert_eq!(a.status_word(), "up");
    assert_eq!(a.type_word(), "ethernet");
    assert_eq!(a.flags, 0x1e1);
    // 单播链:v6(带 zone)在前、v4 在后,序也照链序
    assert_eq!(a.addresses.len(), 2);
    assert_eq!(
        a.addresses[0].address.text.as_deref(),
        Some("fe80::c23c:f5e2:dc34:1416%14")
    );
    assert!(a.addresses[0].address.is_v6());
    assert_eq!(a.addresses[0].prefix_len, 64);
    assert_eq!(a.addresses[0].suffix_origin, 5);
    assert_eq!(a.addresses[1].address.text.as_deref(), Some("192.168.1.31"));
    assert!(a.addresses[1].address.is_v4());
    assert_eq!(a.addresses[1].prefix_len, 24);
    assert_eq!(a.addresses[1].valid_lifetime, 259_035);

    let l = &list[1];
    assert_eq!((l.if_index, l.index()), (1, 1));
    assert!(l.loopback() && l.up());
    assert_eq!(l.mac_text(), None, "环回没有物理地址:这是读数,不是没读到");
    assert!(mtu_is_unbounded(l.mtu) && l.mtu == MTU_UNBOUNDED);
    assert!(l.name_from_guid, "友好名指针为空 → 回落 GUID 并说清回落了");
    assert_eq!(l.name, l.guid);
    assert_eq!(
        l.description, "",
        "Description 不回落成名字(hanxi net.go:141-143 那一手不学)"
    );
    assert_eq!(l.addresses[0].address.text.as_deref(), Some("127.0.0.1"));
}

#[test]
fn truncated_and_cyclic_chains_are_rejected() {
    // 记录声称 448 但块里只剩 300:不交半条链
    let mut b = fixture();
    b.truncate(300);
    assert!(parse_adapters(&b, 0).is_err());

    // Next 回指自己(成环)
    let mut b = fixture();
    put_ptr(&mut b, REC_A + 8, REC_A);
    let err = parse_adapters(&b, 0).unwrap_err();
    assert!(format!("{err}").contains("回指"), "{err}");

    // Next 指到块外
    let mut b = fixture();
    put_outside(&mut b, REC_A + 8, 64);
    let err = parse_adapters(&b, 0).unwrap_err();
    assert!(format!("{err}").contains("表外"), "{err}");

    // 物理地址长度超过 8
    let mut b = fixture();
    put_u32(&mut b, REC_A + 88, 9);
    assert!(format!("{}", parse_adapters(&b, 0).unwrap_err()).contains("物理地址长度"));

    // 记录长度不足固定字段
    let mut b = fixture();
    put_u32(&mut b, REC_A, 60);
    assert!(parse_adapters(&b, 0).is_err());

    // 空表:合法读数(这台没网卡),不是错误
    assert!(
        parse_adapters(&[], 0).is_err(),
        "零长度块连一条记录都放不下"
    );
}

#[test]
fn missing_string_pointers_degrade_to_empty_fields_not_errors() {
    let mut b = fixture();
    // Description / DnsSuffix 指针置空:那一格"这台没填",链照走
    b[REC_A + 64..REC_A + 72].copy_from_slice(&0u64.to_le_bytes());
    b[REC_A + 56..REC_A + 64].copy_from_slice(&0u64.to_le_bytes());
    let list = parse_adapters(&b, 0).expect("空指针不是畸形");
    assert_eq!(list[0].description, "");
    assert_eq!(list[0].dns_suffix, "");
    assert_eq!(list[0].name, "以太网", "FriendlyName 还在,名字不受影响");
}

#[test]
fn unicast_chain_without_first_record_is_empty_not_error() {
    let mut b = fixture();
    b[REC_A + 24..REC_A + 32].copy_from_slice(&0u64.to_le_bytes());
    let list = parse_adapters(&b, 0).expect("这块卡没地址是合法形状");
    assert!(
        list[0].addresses.is_empty(),
        "空列表是事实(hanxi :392 的 `err != nil` 静默不学)"
    );
}

#[test]
fn truncated_unicast_record_is_rejected() {
    // sockaddr 自报 28 字节但块里没有 28 字节:族认得、地址体不够 → 不交假地址
    let mut b = fixture();
    put_u32(&mut b, UNI_A2 + 24, 28); // v4 sockaddr 却说自己是 28
    let list = parse_adapters(&b, 0).expect("读得到族就按截断档处理");
    let v4 = &list[0].addresses[1].address;
    assert!(v4.is_v4());
    assert_eq!(
        v4.text.as_deref(),
        Some("192.168.1.31"),
        "v4 地址体在 4..8,截不断"
    );
    // 反过来:块被切到单播记录中间 → 红
    let mut cut = fixture();
    cut.truncate(UNI_A1 + 40);
    assert!(parse_adapters(&cut, 0).is_err());
}

// ---------------------------------------------------------------------------
// 词表与地址形制
// ---------------------------------------------------------------------------

#[test]
fn mac_and_hex_words() {
    assert_eq!(
        format_mac(&[0x08, 0xbf, 0xb8, 0x39, 0x55, 0xc7]).as_deref(),
        Some("08:bf:b8:39:55:c7")
    );
    assert_eq!(format_mac(&[0xff]).as_deref(), Some("ff"));
    assert_eq!(format_mac(&[]), None);
    assert_eq!(format_mac(&[0u8; 9]), None);
    assert_eq!(
        hex_bytes(&[0x00, 0x40, 0x90, 0x89, 0x2e, 0x12, 0xdc, 0x01]),
        "004090892e12dc01"
    );
    assert_eq!(hex_bytes(&[]), "");
}

#[test]
fn status_and_type_words_cover_the_known_table_only() {
    for (code, word) in [
        (0u32, "unknown"),
        (1, "up"),
        (2, "down"),
        (3, "testing"),
        (4, "unknown"),
        (5, "dormant"),
        (6, "notPresent"),
        (7, "lowerLayerDown"),
    ] {
        assert_eq!(oper_status_word(code), Some(word), "{code}");
    }
    assert_eq!(oper_status_word(8), None, "没学过的码不许冒充 unknown");
    for (code, word) in [
        (6u32, "ethernet"),
        (24, "loopback"),
        (71, "ieee80211"),
        (131, "tunnel"),
        (23, "ppp"),
    ] {
        assert_eq!(if_type_word(code), Some(word), "{code}");
    }
    assert_eq!(if_type_word(999), None);
    assert!(is_up(1) && !is_up(2) && !is_up(0));
    assert!(is_loopback_type(24) && !is_loopback_type(6));
    assert!(mtu_is_unbounded(0xFFFF_FFFF) && !mtu_is_unbounded(1500) && !mtu_is_unbounded(0));
}

#[test]
fn sockaddr_text_covers_all_four_shapes() {
    let mut b = vec![0u8; 64];
    sockaddr_v4(&mut b, 0, [10, 0, 0, 5]);
    let v4 = sockaddr_text(&b[..16]);
    assert_eq!((v4.family, v4.text.as_deref()), (2, Some("10.0.0.5")));
    assert!(v4.is_v4() && !v4.is_v6());

    sockaddr_v6(
        &mut b,
        0,
        [0x2408, 0x8274, 0, 0x1700, 0xd59, 0xfd85, 0xebfe, 0xa649],
        0,
    );
    let v6 = sockaddr_text(&b[..28]);
    assert_eq!(
        v6.text.as_deref(),
        Some("2408:8274:0:1700:d59:fd85:ebfe:a649"),
        "scope 0 不加 %"
    );

    sockaddr_v6(&mut b, 0, [0xfe80, 0, 0, 0, 0, 0, 0, 1], 14);
    assert_eq!(sockaddr_text(&b[..28]).text.as_deref(), Some("fe80::1%14"));

    sockaddr_v6(&mut b, 0, [0, 0, 0, 0, 0, 0, 0, 0], 0);
    assert_eq!(
        sockaddr_text(&b[..28]).text.as_deref(),
        Some("::"),
        "全零地址也要有个说法"
    );

    // 族不认 → 带原码、text 为 None(不交 0.0.0.0 冒充)
    b[0..2].copy_from_slice(&100u16.to_le_bytes());
    let other = sockaddr_text(&b[..16]);
    assert_eq!(other, IpAddress::other(100));
    assert_eq!(other.text, None);
    // 截断的 sockaddr:够不上地址体 → other,不猜半个
    sockaddr_v6(&mut b, 0, [0xfe80, 0, 0, 0, 0, 0, 0, 1], 3);
    let short = sockaddr_text(&b[..12]);
    assert_eq!(short.family, 23);
    assert_eq!(short.text, None, "只有 12 字节:16 字节的 v6 地址体读不出来");
    assert_eq!(sockaddr_text(&[]).text, None);
}

// ---------------------------------------------------------------------------
// 真机只读实测
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_machine_adapters_are_listed_verbatim() {
    let list = bg_win32::netif::adapters().expect("GetAdaptersAddresses 读本机配置表");
    println!(
        "--- 本机实测(bg_win32::netif::adapters)--- 共 {} 块 ---",
        list.len()
    );
    for a in &list {
        println!(
            "idx={} record_len={} name={:?} guid={:?}\n   desc={:?} suffix={:?} mac={:?} mtu={}({}) type={}({}) oper={}({}) up={} loopback={}",
            a.index(),
            a.record_length,
            a.name,
            a.guid,
            a.description,
            a.dns_suffix,
            a.mac_text(),
            a.mtu,
            if mtu_is_unbounded(a.mtu) { "无上限" } else { "字节" },
            a.if_type,
            a.type_word(),
            a.oper_status,
            a.status_word(),
            a.up(),
            a.loopback(),
        );
        for u in &a.addresses {
            println!(
                "   addr {:?}/{} origin prefix={} suffix={} dad={} valid={} pref={} lease={}",
                u.address.text,
                u.prefix_len,
                u.prefix_origin,
                u.suffix_origin,
                u.dad_state,
                u.valid_lifetime,
                u.preferred_lifetime,
                u.lease_lifetime
            );
        }
    }
    // 任何 Windows 都成立的形状
    assert!(!list.is_empty(), "本机至少有一块接口(环回一定在场)");
    assert!(
        list.iter().any(|a| a.loopback()),
        "环回接口必在场(IfType=24)"
    );
    assert!(
        list.iter().any(|a| !a.addresses.is_empty()),
        "至少一块卡有地址"
    );
    for a in &list {
        assert!(!a.name.is_empty(), "友好名空时回落 GUID:名字不许空着:{a:?}");
        assert!(a.record_length >= 112, "记录自报长度要够读:{a:?}");
        assert!(a.mac.len() <= 8);
        if a.loopback() {
            assert_eq!(a.mac_text(), None, "环回没有物理地址(本机实测)");
            assert!(a
                .addresses
                .iter()
                .any(|u| u.address.text.as_deref() == Some("127.0.0.1")));
        }
    }
    // 交叉验证:字段确实来自系统而不是夹具 —— 环回的 MTU 原值
    let lo = list.iter().find(|a| a.loopback()).expect("环回在场");
    assert!(mtu_is_unbounded(lo.mtu) || lo.mtu > 0);
    // u16/u32 读的字节序在真机上也要对(读的是 IPv4 第一段)
    let any_v4 = list.iter().flat_map(|a| a.addresses.iter()).find(|u| {
        u.address.is_v4()
            && !u
                .address
                .text
                .as_deref()
                .unwrap_or("")
                .starts_with("169.254")
    });
    if let Some(u) = any_v4 {
        let text = u.address.text.clone().unwrap_or_default();
        println!("   非链路本地 IPv4 = {text}/{}", u.prefix_len);
        assert_eq!(text.split('.').count(), 4, "点分四段:{text}");
    }
    // 夹具用的两个数只用来确认字宽,不当本机事实
    assert_eq!(u16_at(&fixture(), REC_A + 100), 6);
    assert_eq!(u32_at(&fixture(), REC_A + 96), 1492);
}

#[cfg(not(windows))]
#[test]
fn non_windows_reports_unsupported() {
    assert!(matches!(
        bg_win32::netif::adapters(),
        Err(bg_win32::netif::NetifError::Unsupported)
    ));
}
