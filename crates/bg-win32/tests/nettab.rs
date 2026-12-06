//! `bg_win32::nettab` 的**离线判据闸**(表驱动,零系统调用)+ 三条真机只读实测
//! (查端口不杀进程,任务书授权;判据一律围绕**本测试进程自己**,不钉任何本机具体
//! PID/进程名 —— 档案 #41/#42 的"现状当场重测"落在真机段,离线段与本机无关)。
//!
//! 档位对照表(A 路任务书列的判据档 → B 路等价件):
//! - 正常多条目 → `parses_*`;
//! - **空结果 ≠ 查不到** → `vacant_and_unreadable_are_two_facts`(类型分家);
//! - 非管理员部分字段缺失档 → `owner_tiers_*`(档位×话术表;Denied 档真机观察登记为缺口);
//! - 脚本失败档(A 路)→ 表源读取失败档:`verdict` 的全灭路 → `NettabError::Unreadable`;
//! - 输出截断/畸形 JSON 档(A 路)→ 缓冲截断/畸形档:`short_header_*` / `truncated_*`。

use bg_win32::nettab::{
    decode_port, format_ipv4, format_ipv6, parse_tcp_v4, parse_tcp_v6, parse_udp_v4, parse_udp_v6,
    verdict, Family, NettabError, Occupant, Outcome, Owner, OwnerTier, ParseError, Proto, Route,
    RouteFailure, TcpState,
};
use std::time::SystemTime;

// ---------------------------------------------------------------------------
// 夹具:按 MIB 行式手搓字节(小端)
// ---------------------------------------------------------------------------

fn le(buf: &mut Vec<u8>, n: u32) {
    buf.extend_from_slice(&n.to_le_bytes());
}

/// 端口编码(decode_port 的逆):低 16 位按网络字节序塞进 u32 的低两字节。
fn enc_port(port: u16) -> u32 {
    let hi = (port >> 8) as u8;
    let lo = port as u8;
    u32::from_le_bytes([hi, lo, 0, 0])
}

fn tcp_v4_row(
    state: u32,
    local: [u8; 4],
    port: u16,
    remote: [u8; 4],
    rport: u16,
    pid: u32,
) -> Vec<u8> {
    let mut v = Vec::new();
    le(&mut v, state);
    le(&mut v, u32::from_le_bytes(local));
    le(&mut v, enc_port(port));
    le(&mut v, u32::from_le_bytes(remote));
    le(&mut v, enc_port(rport));
    le(&mut v, pid);
    v
}

fn tcp_v6_row(
    local: [u8; 16],
    port: u16,
    remote: [u8; 16],
    rport: u16,
    state: u32,
    pid: u32,
) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&local);
    le(&mut v, 0); // scope id
    le(&mut v, enc_port(port));
    v.extend_from_slice(&remote);
    le(&mut v, 0);
    le(&mut v, enc_port(rport));
    le(&mut v, state);
    le(&mut v, pid);
    v
}

fn udp_v4_row(local: [u8; 4], port: u16, pid: u32) -> Vec<u8> {
    let mut v = Vec::new();
    le(&mut v, u32::from_le_bytes(local));
    le(&mut v, enc_port(port));
    le(&mut v, pid);
    v
}

fn udp_v6_row(local: [u8; 16], port: u16, pid: u32) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&local);
    le(&mut v, 0);
    le(&mut v, enc_port(port));
    le(&mut v, pid);
    v
}

fn table(rows: &[Vec<u8>]) -> Vec<u8> {
    let mut v = Vec::new();
    le(&mut v, rows.len() as u32);
    for r in rows {
        v.extend_from_slice(r);
    }
    v
}

const V6_LOOPBACK: [u8; 16] = {
    let mut a = [0u8; 16];
    a[15] = 1;
    a
};
const V6_UNSPEC: [u8; 16] = [0u8; 16];

// ---------------------------------------------------------------------------
// 纯解码件
// ---------------------------------------------------------------------------

#[test]
fn decode_port_matches_hanxi_network_order() {
    // 8080 = 0x1F90 → raw 低字节 0x1F(高位)、次字节 0x90(低位)(hanxi port.go:282-284)
    assert_eq!(decode_port(0x901F), 8080);
    assert_eq!(decode_port(0xBB01), 443);
    assert_eq!(decode_port(0x5000), 80);
    assert_eq!(decode_port(0), 0);
}

#[test]
fn ipv4_format_is_little_endian_octets() {
    assert_eq!(format_ipv4(0x0100_007F), "127.0.0.1");
    assert_eq!(format_ipv4(0), "0.0.0.0");
    assert_eq!(
        format_ipv4(u32::from_le_bytes([203, 0, 113, 46])),
        "203.0.113.46"
    );
}

#[test]
fn ipv6_format_is_compressed() {
    assert_eq!(format_ipv6(&V6_LOOPBACK), "::1");
    assert_eq!(format_ipv6(&V6_UNSPEC), "::");
    // ::ffff:127.0.0.1(v4 映射形,RFC 5952 混合记法与 Go net.IP.String 同口径)
    let mut mapped = [0u8; 16];
    mapped[10..12].copy_from_slice(&[0xff, 0xff]);
    mapped[12..].copy_from_slice(&[127, 0, 0, 1]);
    assert_eq!(format_ipv6(&mapped), "::ffff:127.0.0.1");
    // 非 16 字节的防御档:空串占位,不 panic
    assert_eq!(format_ipv6(&[1, 2, 3]), "");
}

#[test]
fn parses_tcp_v4_multi_rows() {
    let buf = table(&[
        tcp_v4_row(2, [0, 0, 0, 0], 443, [0, 0, 0, 0], 0, 4),
        tcp_v4_row(5, [127, 0, 0, 1], 8080, [203, 0, 113, 46], 443, 4321),
    ]);
    let rows = parse_tcp_v4(&buf).expect("正常两行");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].state, TcpState::Listen);
    assert_eq!(rows[0].local_ip, "0.0.0.0");
    assert_eq!(rows[0].local_port, 443);
    assert_eq!(rows[0].pid, 4);
    assert_eq!(rows[1].state, TcpState::Established);
    assert_eq!(rows[1].local_ip, "127.0.0.1");
    assert_eq!(rows[1].local_port, 8080);
    assert_eq!(rows[1].remote_ip, "203.0.113.46");
    assert_eq!(rows[1].remote_port, 443);
    assert_eq!(rows[1].pid, 4321);
}

#[test]
fn parses_tcp_v6_and_udp_rows() {
    let t6 = table(&[tcp_v6_row(V6_LOOPBACK, 3000, V6_UNSPEC, 0, 2, 4242)]);
    let rows = parse_tcp_v6(&t6).expect("v6 tcp 一行");
    assert_eq!(rows[0].local_ip, "::1");
    assert_eq!(rows[0].remote_ip, "::");
    assert_eq!(rows[0].local_port, 3000);
    assert_eq!(rows[0].state, TcpState::Listen);
    assert_eq!(rows[0].pid, 4242);

    let u4 = table(&[udp_v4_row([127, 0, 0, 1], 5353, 777)]);
    let rows = parse_udp_v4(&u4).expect("v4 udp 一行");
    assert_eq!(
        (rows[0].local_ip.as_str(), rows[0].local_port, rows[0].pid),
        ("127.0.0.1", 5353, 777)
    );

    let u6 = table(&[udp_v6_row(V6_UNSPEC, 53, 99)]);
    let rows = parse_udp_v6(&u6).expect("v6 udp 一行");
    assert_eq!(
        (rows[0].local_ip.as_str(), rows[0].local_port, rows[0].pid),
        ("::", 53, 99)
    );
}

#[test]
fn empty_table_is_a_fact_not_an_error() {
    // 表头在场、声明 0 条:解析成功、零行 —— 这是"该表没有命中"的数据源事实。
    let mut only_header = Vec::new();
    le(&mut only_header, 0);
    assert_eq!(parse_tcp_v4(&only_header).unwrap(), vec![]);
    assert_eq!(parse_udp_v6(&only_header).unwrap(), vec![]);
}

#[test]
fn short_header_is_malformed_not_empty() {
    // 畸形/截断档:读不出表头 ≠ 没有行。hanxi 把这一档吞成 nil,nil,百工报错(分歧 1)。
    assert_eq!(
        parse_tcp_v4(b"\x01\x02\x03"),
        Err(ParseError::ShortHeader(3))
    );
    assert_eq!(parse_udp_v4(b""), Err(ParseError::ShortHeader(0)));
}

#[test]
fn truncated_rows_are_an_error_not_silently_dropped() {
    // 表头声明 3 条、缓冲只装 2 条:hanxi 会 break 掉第三行少报占用;百工必须报错。
    let mut buf = table(&[
        tcp_v4_row(2, [0, 0, 0, 0], 80, [0, 0, 0, 0], 0, 10),
        tcp_v4_row(5, [127, 0, 0, 1], 81, [1, 1, 1, 1], 82, 11),
    ]);
    // 手动改表头说谎:声明 3 行
    buf[..4].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(
        parse_tcp_v4(&buf),
        Err(ParseError::Truncated {
            declared: 3,
            fit: 2,
            row_bytes: 24,
        })
    );
    // 巨数表头(伪造/位翻转)同样落到 Truncated,不炸分配(u32::MAX × 56 ≫ 缓冲)。
    let mut lie = Vec::new();
    le(&mut lie, u32::MAX);
    lie.extend_from_slice(&udp_v6_row(V6_UNSPEC, 444, 5));
    assert!(matches!(
        parse_udp_v6(&lie),
        Err(ParseError::Truncated { row_bytes: 28, .. })
    ));
}

#[test]
fn unknown_state_code_is_unknown_not_panic() {
    let buf = table(&[tcp_v4_row(99, [10, 0, 0, 1], 22, [0, 0, 0, 0], 0, 5)]);
    let rows = parse_tcp_v4(&buf).unwrap();
    assert_eq!(rows[0].state, TcpState::Unknown);
    assert_eq!(rows[0].state.label(), "UNKNOWN");
    // 码表边界:1..=12 全覆盖(hanxi port.go:286-311 十二档),0 与 13 落 Unknown。
    assert_eq!(TcpState::from_code(1), TcpState::Closed);
    assert_eq!(TcpState::from_code(12), TcpState::DeleteTcb);
    assert_eq!(TcpState::from_code(0), TcpState::Unknown);
    assert_eq!(TcpState::from_code(13), TcpState::Unknown);
    assert_eq!(TcpState::SynReceived.label(), "SYN_RCVD");
}

// ---------------------------------------------------------------------------
// 三态裁决:「没人占用」与「查不到」是两种事实(任务书点名判据)
// ---------------------------------------------------------------------------

fn failure(route: Route) -> RouteFailure {
    RouteFailure {
        route,
        detail: format!("code 63 on {route:?}"),
    }
}

#[test]
fn vacant_and_unreadable_are_two_facts() {
    // 档一:四路全成功 + 零命中 = Vacant(确证没人占用)。
    assert_eq!(verdict(12345, vec![], vec![]).unwrap(), Outcome::Vacant);
    // 档二:四路全灭 = **查询失败**。断言它不是 Ok(Vacant)——合并即假话。
    let all: Vec<RouteFailure> = Route::ALL.iter().copied().map(failure).collect();
    let unreadable = verdict(12345, vec![], all).unwrap_err();
    assert!(
        matches!(unreadable, NettabError::Unreadable { port: 12345, .. }),
        "四路全灭必须落到 Unreadable: {unreadable:?}"
    );
    assert!(
        unreadable.to_string().contains("无法回答"),
        "明细要明说无法回答:{unreadable}"
    );
    // 档三:三路成功零命中 + 一路失败 = Partial —— 空清单也**不许**升格成 Vacant。
    let partial = verdict(12345, vec![], vec![failure(Route::TcpV6)]).unwrap();
    match &partial {
        Outcome::Partial { occupants, failed } => {
            assert!(occupants.is_empty());
            assert_eq!(failed.len(), 1);
        }
        other => panic!("部分路失败的零命中落成了 {other:?}(Vacant 是假话)"),
    }
    // Partial 的屏上话术自带"空清单也不代表没人占用",不靠调用方自觉。
    assert!(partial.says().contains("不代表没人占用"));
    // 档四:成功路有命中 + 一路失败 = Partial(尽力清单随附);全成功有命中 = Occupied。
    let occ = synthetic_occupant(12345, Proto::Tcp, 4321, Some(SystemTime::now()));
    assert_eq!(
        verdict(12345, vec![occ.clone()], vec![]).unwrap(),
        Outcome::Occupied(vec![occ.clone()])
    );
    assert!(matches!(
        verdict(12345, vec![occ], vec![failure(Route::UdpV4)]).unwrap(),
        Outcome::Partial { .. }
    ));
}

// ---------------------------------------------------------------------------
// 属主档位与话术(非管理员部分字段缺失档)
// ---------------------------------------------------------------------------

fn synthetic_occupant(port: u16, proto: Proto, pid: u32, started: Option<SystemTime>) -> Occupant {
    let path = "C:\\Users\\someone\\tools\\synthetic-app.exe";
    Occupant {
        port,
        proto,
        family: Family::V4,
        local_ip: "127.0.0.1".into(),
        state: match proto {
            Proto::Tcp => Some(TcpState::Listen),
            Proto::Udp => None,
        },
        remote_ip: None,
        remote_port: None,
        owner: Owner {
            pid,
            tier: OwnerTier::Full,
            name: Some("synthetic-app.exe".into()),
            image_path: Some(path.into()),
            started_at: started,
        },
    }
}

#[test]
fn owner_tiers_say_what_is_missing_without_collapsing_to_vacant() {
    // 表驱动:每一档的措辞**在场/缺什么**要说清,且都不许混进"没有占用"或执行话术。
    let forbidden = [
        "没人占用",
        "没有占用",
        "空闲",
        "已结束",
        "已杀",
        "可以杀",
        "查杀",
        "强杀",
        "成功",
    ];
    let tiers = [
        OwnerTier::Full,
        OwnerTier::Denied,
        OwnerTier::Gone,
        OwnerTier::Reserved,
    ];
    for t in tiers {
        let says = t.says();
        for w in forbidden {
            assert!(!says.contains(w), "{t:?} 档话术命中违禁词「{w}」: {says}");
        }
    }
    // Denied 档:必须明说"进程在场、是权限读不到",这是"部分档拿不到"的屏上交代。
    assert!(OwnerTier::Denied.says().contains("在场"));
    assert!(OwnerTier::Denied.says().contains("提权"));
    assert!(!OwnerTier::Denied.says().is_empty());
    // 四档话术两两可辨(Full 是唯一空串档)。
    let texts: Vec<&str> = [OwnerTier::Reserved, OwnerTier::Denied, OwnerTier::Gone]
        .iter()
        .map(|t| t.says())
        .collect();
    for i in 0..texts.len() {
        for j in i + 1..texts.len() {
            assert_ne!(texts[i], texts[j], "档位话术塌成一句:{}", texts[i]);
        }
    }
    // 保留 pid 常量档(hanxi process.go:58-66):名字有、路径无、时刻无。
    let o4 = Owner::reserved(4);
    assert_eq!(
        (o4.name.as_deref(), o4.image_path.as_deref(), o4.started_at),
        (Some("System"), None, None)
    );
    let o0 = Owner::reserved(0);
    assert_eq!(o0.name.as_deref(), Some("System Idle Process"));
    assert_eq!(o0.tier, OwnerTier::Reserved);
}

#[test]
fn udp_rows_have_no_state_and_screen_says_dash() {
    let occ = synthetic_occupant(5060, Proto::Udp, 1234, None);
    assert_eq!(occ.state_label(), "—"); // hanxi service.go:128 同值
    let tcp = synthetic_occupant(5060, Proto::Tcp, 1234, None);
    assert_eq!(tcp.state_label(), "LISTEN");
}

// ---------------------------------------------------------------------------
// 隐私:日志面不出现完整路径(任务书点名判据)
// ---------------------------------------------------------------------------

#[test]
fn safe_log_line_carries_no_image_path() {
    let occ = synthetic_occupant(8443, Proto::Tcp, 4242, Some(SystemTime::now()));
    let line = occ.safe_log_line();
    // 投影自带路径,行里出现路径即为泄漏(夹具故意把路径与基名做成不同字符串链)。
    assert!(
        !line.contains("C:\\Users"),
        "safe_log_line 漏出目录链: {line}"
    );
    assert!(
        !line.contains("someone"),
        "safe_log_line 漏出用户目录: {line}"
    );
    assert!(
        !line.contains("tools"),
        "safe_log_line 漏出安装目录: {line}"
    );
    // 回看需要的身份件要在:端口/协议/pid/基名。
    assert!(line.contains(":8443") && line.contains("TCP") && line.contains("pid=4242"));
    assert!(line.contains("synthetic-app.exe"));
    // Display 与 safe_log_line 同源(不存在带路径的投影)。
    assert_eq!(occ.to_string(), line);
    // 本 crate 的判据面天然不记日志:引擎模块零日志 API(取数与投影都是纯返回值)。
    // 若将来接线装配根,日志面必须只喂 safe_log_line —— 这条判据钉住投影本身够用。
}

// ---------------------------------------------------------------------------
// 真机只读实测(任务书授权:查端口不杀进程;全部围绕本测试进程,零钉本机他物)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod real {
    use super::*;
    use bg_win32::nettab::query_port;

    /// 自己听的端口必须查得到自己:取数、解析、属主三层的端到端只读实证。
    #[test]
    fn self_hosted_tcp_listener_is_reported_with_full_owner() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().unwrap().port();
        let outcome = query_port(port).expect("四路表源应可读取");
        let occ = match &outcome {
            Outcome::Occupied(v) | Outcome::Partial { occupants: v, .. } => v
                .iter()
                .find(|o| o.owner.pid == std::process::id() && o.proto == Proto::Tcp),
            Outcome::Vacant => None,
        }
        .unwrap_or_else(|| panic!("自己刚绑上的 TCP 监听没查到,实测输出:{}", outcome.says()));
        println!("真机实测·在听端口 :{port} → {}", outcome.says());
        println!("真机实测·TCP 占用行 → {}", occ.safe_log_line());
        // 屏上通道的完整件(仅测试 stdout,不是生产日志):路径与时刻都拿得到。
        println!(
            "真机实测·屏上字段 → imagePath={:?} startedAt={:?}",
            occ.owner.image_path, occ.owner.started_at
        );
        assert_eq!(occ.port, port);
        assert_eq!(
            occ.state,
            Some(TcpState::Listen),
            "行话术: {}",
            occ.safe_log_line()
        );
        assert_eq!(occ.family.as_str(), "IPv4");
        // 本进程属主必须走 Full 档(同用户同完整性,路径与启动时刻都拿得到)。
        assert_eq!(occ.owner.tier, OwnerTier::Full);
        let exe = std::env::current_exe().unwrap();
        assert_eq!(
            occ.owner.image_path.as_deref(),
            Some(exe.to_string_lossy().as_ref())
        );
        assert_eq!(
            occ.owner.name.as_deref(),
            exe.file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .as_deref()
        );
        assert!(occ.owner.started_at.is_some(), "本进程启动时刻必须可取");
    }

    /// UDP 同形:自己绑的回环 UDP 端口要出现 UDP 行(状态列 = "—")。
    #[test]
    fn self_hosted_udp_socket_is_reported_without_state() {
        let s = std::net::UdpSocket::bind("127.0.0.1:0").expect("bind udp");
        let port = s.local_addr().unwrap().port();
        let outcome = query_port(port).expect("四路表源应可读取");
        let occ = match &outcome {
            Outcome::Occupied(v) | Outcome::Partial { occupants: v, .. } => v
                .iter()
                .find(|o| o.owner.pid == std::process::id() && o.proto == Proto::Udp),
            Outcome::Vacant => None,
        }
        .unwrap_or_else(|| panic!("自己刚绑上的 UDP 端口没查到,实测输出:{}", outcome.says()));
        println!("真机实测·UDP 占用行 → {}", occ.safe_log_line());
        assert_eq!(occ.state_label(), "—");
        assert_eq!(occ.remote_ip, None);
    }

    /// 空端口实证:反复"绑上→立刻释放→查询",总有一轮得到**确证的 Vacant**
    /// (查得到、且没人占)——它同时钉住"Vacant 与 Unreadable 是真机上分得开的两档"。
    #[test]
    fn freed_port_reads_as_vacant_not_unreadable() {
        let mut last: Option<Outcome> = None;
        for _ in 0..8 {
            let port = {
                let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                l.local_addr().unwrap().port()
            }; // 出作用域即关闭
            match query_port(port) {
                // 确证的"没人占用"(四路全绿的查询成功态);打印实测原文供汇报引用。
                Ok(v @ Outcome::Vacant) => {
                    println!("真机实测·空闲端口 :{port} → {}", v.says());
                    return;
                }
                Ok(other) => last = Some(other), // 端口被别的进程抢走,换一枚重试
                Err(e) => panic!("真机四路表源不可读: {e}"),
            }
        }
        panic!(
            "8 轮都没拿到 Vacant 档,最后实测: {:?}",
            last.map(|o| o.says())
        );
    }
}
