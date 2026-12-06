//! 目标解析 + **范围红线**判定 —— 纯函数,零 IO、零 DNS、零网络。
//!
//! 分工:方言层决定"**准不准扫**",真正的连接在 [`crate::portscan::net`] 的探测件里
//! (只用 `std::net`,D66)。本文件是任务书硬口径 2 那条"比并发上限更重要"的红线的机器可验落点:
//! **公网地址一律拒**,拒因点名解析后的地址(不回显用户原串)。
//!
//! 口径出处:
//! - hanxi `models.go:14` 的 target 注释把 `127.0.0.1 / 192.168.1.1 / baidu.com` 并列为合法输入
//!   —— 旧仓**没有**范围红线,公网主机名照扫(`facts::RANGE_REDLINE_ORIGIN`);
//! - 百工按任务书自立收紧,受许集合与 `lan::subnet` 同一套(RFC1918 ∪ 回环 ∪ 链路本地 ∪ 本机段),
//!   谓词直接用 `std::net::Ipv4Addr` 自带的 `is_private/is_loopback/is_link_local`,
//!   **不自己重算掩码表**(那是第二份真值)。
//!
//! 偏离登记:旧仓允许域名与 IPv6。本家首片**只收 IPv4 字面量** —— 域名要先发 DNS 才知道公私,
//! 红线当场形同虚设;IPv6 的ULA/链路本地判定在 std 侧谓词不齐(`Ipv6Addr` 无 `is_private`),
//! 与其写一版没判据的掩码比较,不如拒并说清(见 `facts::DEVIATIONS`)。

use std::net::Ipv4Addr;

use super::facts;

/// 一段连续 IPv4(闭区间),装配根按网卡表注入"本机所在网段"用(同 `lan::subnet::Range` 的
/// 数据形制,但**类型各自定义**:`#[path]` 编进测试 crate 时不该连带把邻家模块拖进来)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Net {
    pub first: u32,
    pub last: u32,
}

impl Net {
    /// 一个 `/prefix` 段的闭区间(装配根注入用;本家扫描目标恒为单地址,不做段展开)。
    pub fn from_prefix(ip: Ipv4Addr, ones: u32) -> Net {
        let mask = if ones == 0 {
            0
        } else {
            u32::MAX << (32 - ones.min(32))
        };
        let v = u32::from(ip);
        let first = v & mask;
        Net {
            first,
            last: first | !mask,
        }
    }
}

/// 解析扫描目标:只收 IPv4 字面量(去空白后)。
/// 拒语点名"收到的形态",不回显任意垃圾载荷(同 `portkill::parse_port_arg` 的纪律)。
pub fn parse_target(raw: &str) -> Result<Ipv4Addr, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("扫描目标为空".into());
    }
    if s.contains('/') {
        return Err("扫描目标要写成单个 IPv4 地址(网段扫描归局域网扫描那一页)".into());
    }
    // 带冒号 = IPv6 或 host:port 混填;不含点 = 主机名(要先发 DNS 才知公私,一律拒)。
    if s.contains(':') {
        return Err("扫描目标首片只收 IPv4 字面量(IPv6 与 host:port 形态不在范围内)".into());
    }
    if !s.contains('.') {
        return Err(
            "扫描目标首片只收 IPv4 字面量:域名要先做 DNS 解析才知道公私,红线会当场形同虚设".into(),
        );
    }
    s.parse::<Ipv4Addr>()
        .map_err(|_| "扫描目标不是合法 IPv4 字面量".into())
}

/// 单地址是否落在受许段(RFC1918 ∪ 回环 ∪ 链路本地 ∪ 装配根声明的本机网段)。
/// 公网 / 未指定 / 组播 / 保留段 ⇒ false。
pub fn ip_allowed(ip: Ipv4Addr, local_nets: &[Net]) -> bool {
    if ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    if ip.is_private() || ip.is_loopback() || ip.is_link_local() {
        return true;
    }
    let v = u32::from(ip);
    local_nets.iter().any(|n| n.first <= v && v <= n.last)
}

/// **范围红线判定**:公网地址当场拒,拒因点名解析后的地址。
/// 判据 `public_target_is_refused_by_range_redline` 喂一个公网 IP 断言拒手 + 探针零调用。
pub fn check_redline(ip: Ipv4Addr, local_nets: &[Net]) -> Result<(), String> {
    if ip_allowed(ip, local_nets) {
        return Ok(());
    }
    Err(format!(
        "{}(本次目标 {ip} 属公网/保留段,不在受许集合内)",
        facts::RANGE_REDLINE_REFUSAL
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_loopback_pass_public_fails() {
        let local: Vec<Net> = Vec::new();
        assert!(check_redline(Ipv4Addr::new(192, 168, 1, 7), &local).is_ok());
        assert!(check_redline(Ipv4Addr::new(10, 0, 0, 1), &local).is_ok());
        assert!(check_redline(Ipv4Addr::new(172, 20, 5, 5), &local).is_ok());
        assert!(check_redline(Ipv4Addr::new(127, 0, 0, 1), &local).is_ok());
        assert!(check_redline(Ipv4Addr::new(169, 254, 1, 1), &local).is_ok());
        assert!(check_redline(Ipv4Addr::new(8, 8, 8, 8), &local).is_err());
        assert!(check_redline(Ipv4Addr::new(100, 64, 1, 1), &local).is_err());
    }

    #[test]
    fn declared_local_net_extends_the_redline() {
        let ip = Ipv4Addr::new(100, 64, 1, 9);
        assert!(check_redline(ip, &[]).is_err());
        let nets = vec![Net::from_prefix(Ipv4Addr::new(100, 64, 1, 0), 24)];
        assert!(check_redline(ip, &nets).is_ok());
    }

    #[test]
    fn target_forms_are_named_not_echoed() {
        assert!(parse_target("  ").is_err());
        assert!(parse_target("192.168.1.0/24").is_err());
        assert!(parse_target("baidu.com").is_err());
        assert!(parse_target("::1").is_err());
        assert_eq!(parse_target(" 127.0.0.1 ").unwrap(), Ipv4Addr::LOCALHOST);
    }
}
