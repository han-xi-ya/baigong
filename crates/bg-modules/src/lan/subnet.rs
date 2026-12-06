//! IPv4 目标解析 + 规模收口 + **范围红线**判定 —— 纯函数,零 IO、零网络。
//!
//! 分工:方言层决定"**准不准扫、扫多少个、算不算越界**",真正的发包在装配根的
//! [`crate::lan::scan::LanProbe`] 接缝后。本文件是任务书硬口径 4 里那条"**比并发更重要**"
//! 的红线的机器可验落点:公网段一律拒,拒因点名越界地址。
//!
//! 口径逐条对 hanxi `internal/modules/lan/service.go`:
//! - CIDR/范围/单 IP 三种输入(`parseTargets` `:134-232`);单 IP 自动补 `/24`(`:190-198`);
//! - `/20` 上限 = 4096(`:211-214`),排除网络地址与广播(`:220-223`,numHosts≥4 时);
//! - 数值升序由结果侧保证(`:418-426`),本层展开即按升序给。

use std::net::Ipv4Addr;

use super::facts;

/// 一段连续的 IPv4 目标(含首含尾)。展开后的主机列表由 [`hosts`] 给出。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub first: u32,
    pub last: u32,
}

impl Range {
    fn from_ip(ip: Ipv4Addr) -> u32 {
        u32::from(ip)
    }
    fn to_ip(v: u32) -> Ipv4Addr {
        Ipv4Addr::from(v)
    }
    /// 连续段跨度(未去网络/广播)。
    pub fn span(&self) -> usize {
        (self.last - self.first) as usize + 1
    }
}

/// 解析后的目标:`(地址段, 是否按 CIDR 排除网络/广播)`。
/// hanxi 对 numHosts≥4 的网段排除首尾;范围/单 IP 补出的段同样按此口径(与旧仓一致)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub range: Range,
    /// 是否要排除网络地址与广播地址(span≥4 时为真)。
    pub exclude_net_broadcast: bool,
}

/// 解析一个目标串。支持三种形态:`CIDR`(a.b.c.d/n)、`范围`(a.b.c.d-e.f.g.h)、`单 IP`(补 /24)。
/// 越界(公网段、规模超限、掩码过宽)在此**当场拒**,拒因点名。
///
/// 返回 `Ok(Target)` 表示通过规模 + 语法关(范围红线 [`check_redline`] 另判,需本机网段清单);
/// `Err(原因)` 携带可直接上屏的中文拒因(不回显任意垃圾载荷的原文,只报形态/位置)。
pub fn parse_target(raw: &str) -> Result<Target, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("扫描目标为空".into());
    }
    if let Some(slash) = s.find('/') {
        return parse_cidr(&s[..slash], &s[slash + 1..]);
    }
    if let Some(dash) = s.find('-') {
        return parse_range(&s[..dash], &s[dash + 1..]);
    }
    // 单 IP:补所在 /24(hanxi service.go:190-198)
    let ip = s
        .parse::<Ipv4Addr>()
        .map_err(|_| "扫描目标既不是合法 IPv4/ CIDR/ 范围(收到无法解析的形态)")?;
    let v = Range::from_ip(ip);
    let base = v & 0xFFFF_FF00;
    Ok(Target {
        range: Range {
            first: base,
            last: base + 255,
        },
        exclude_net_broadcast: true,
    })
}

fn parse_cidr(ip_part: &str, mask_part: &str) -> Result<Target, String> {
    let ip = ip_part
        .parse::<Ipv4Addr>()
        .map_err(|_| "CIDR 地址部分不是合法 IPv4")?;
    let ones: u32 = mask_part
        .parse()
        .map_err(|_| "CIDR 掩码部分不是 0..=32 的整数")?;
    if ones > 32 {
        return Err(format!("CIDR 掩码 /{ones} 超出 0..=32"));
    }
    // 规模闸:hanxi 硬限 /20(ones<20 一律拒,不截断)
    if ones < 20 {
        return Err(format!(
            "网段过大:/{ones} 超过上限 /20(约 {} 主机,本家允许最多 {})",
            1u64 << (32 - ones),
            facts::MAX_TARGETS
        ));
    }
    let num_hosts: u64 = if ones >= 32 { 1 } else { 1u64 << (32 - ones) };
    if num_hosts > facts::MAX_TARGETS as u64 {
        // /20 = 4096 正好等于上限,再大(ones<20)上面已挡;这条兜住 ones==20 等边界一致
        return Err(format!(
            "网段过大:{num_hosts} 地址超过上限 {}",
            facts::MAX_TARGETS
        ));
    }
    let mask: u32 = prefix_mask(ones);
    let base = Range::from_ip(ip) & mask;
    Ok(Target {
        range: Range {
            first: base,
            last: base + num_hosts as u32 - 1,
        },
        exclude_net_broadcast: num_hosts >= 4,
    })
}

fn parse_range(lo: &str, hi: &str) -> Result<Target, String> {
    let a = lo
        .trim()
        .parse::<Ipv4Addr>()
        .map_err(|_| "范围起点不是合法 IPv4")?;
    let b = hi
        .trim()
        .parse::<Ipv4Addr>()
        .map_err(|_| "范围终点不是合法 IPv4")?;
    let (av, bv) = (Range::from_ip(a), Range::from_ip(b));
    let (first, last) = if av <= bv { (av, bv) } else { (bv, av) };
    let count = (last - first) as u64 + 1;
    if count > facts::MAX_TARGETS as u64 {
        return Err(format!(
            "IP 范围过大:{count} 地址超过上限 {}",
            facts::MAX_TARGETS
        ));
    }
    Ok(Target {
        range: Range { first, last },
        exclude_net_broadcast: count >= 4,
    })
}

/// 展开为升序主机地址列表(已按 hanxi 口径排除网络/广播)。规模已在解析阶段封顶,
/// 这里不会撑爆内存。
pub fn hosts(t: Target) -> Vec<Ipv4Addr> {
    let total = t.range.span();
    let mut out = Vec::with_capacity(if t.exclude_net_broadcast {
        total.saturating_sub(2)
    } else {
        total
    });
    for i in 0..total {
        let v = t.range.first + i as u32;
        if t.exclude_net_broadcast && (i == 0 || i == total - 1) {
            continue;
        }
        out.push(Range::to_ip(v));
    }
    out
}

/// 一个网段在规模/语法过关后的**主机数**(进度分母;与实际派发数一致)。
pub fn host_count(t: Target) -> usize {
    hosts(t).len()
}

/// RFC1918 / 回环 / 链路本地的**受许段**(u32 base + 前缀)。"你自己的局域网"的基集。
const ALLOWED_BASE: &[(u32, u32)] = &[
    (u32::from_be_bytes([10, 0, 0, 0]), 8),
    (u32::from_be_bytes([172, 16, 0, 0]), 12),
    (u32::from_be_bytes([192, 168, 0, 0]), 16),
    (u32::from_be_bytes([127, 0, 0, 0]), 8),
    (u32::from_be_bytes([169, 254, 0, 0]), 16),
];

fn prefix_mask(ones: u32) -> u32 {
    if ones == 0 {
        0
    } else {
        u32::MAX << (32 - ones)
    }
}

fn in_net(addr: u32, base: u32, ones: u32) -> bool {
    addr & prefix_mask(ones) == base & prefix_mask(ones)
}

/// 单个地址是否落在受许段(RFC1918∪回环∪链路本地∪本机网段)。**公网 → false**。
pub fn ip_allowed(ip: Ipv4Addr, local_nets: &[Range]) -> bool {
    let v = u32::from(ip);
    if ALLOWED_BASE.iter().any(|&(b, o)| in_net(v, b, o)) {
        return true;
    }
    // 本机所在网段(装配根从网卡表注入的连续段)按"整段允许"再判
    local_nets.iter().any(|r| r.first <= v && v <= r.last)
}

/// **范围红线判定**:目标段整体必须落在**同一个**受许块内(端点同块 ⇒ 连续段全在内)。
/// 越界(公网或跨块)当场拒,拒因点名段首地址。`local_nets` 是装配根注入的本机网段清单
/// (未注入时只认 RFC1918/回环/链路本地,任务书判据 `8.8.8.0/24` 在此被拒)。
pub fn check_redline(t: Target, local_nets: &[Range]) -> Result<(), String> {
    let first = t.range.first;
    let last = t.range.last;
    let f = Ipv4Addr::from(first);
    let l = Ipv4Addr::from(last);
    // 允许块:固定块 + 本机网段,要求整段 contained 于其中一块
    let allowed_by = |base: u32, ones: u32| in_net(first, base, ones) && in_net(last, base, ones);
    let ok = ALLOWED_BASE.iter().any(|&(b, o)| allowed_by(b, o))
        || local_nets
            .iter()
            .any(|r| r.first <= first && last <= r.last);
    if ok {
        return Ok(());
    }
    // 端点单独看有一个都不在受许段 → 公网越界;给出点名拒因(不回显用户原串,只报解析后地址)
    let head_public = !ip_allowed(f, &[]);
    let reason = if head_public || !ip_allowed(l, &[]) {
        format!("范围红线:目标段 {f}–{l} 含公网地址,非本机局域网,一律拒(只许 RFC1918/回环/链路本地/本机网段)")
    } else {
        format!("范围红线:目标段 {f}–{l} 跨越受许块边界,拒绝跨块扫描")
    };
    Err(reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_ip_fills_its_slash24() {
        let t = parse_target("192.168.1.50").unwrap();
        assert_eq!(t.range.first, u32::from(Ipv4Addr::new(192, 168, 1, 0)));
        assert_eq!(t.range.last, u32::from(Ipv4Addr::new(192, 168, 1, 255)));
        // 排除网络+广播 → 254
        assert_eq!(host_count(t), 254);
    }

    #[test]
    fn cidr_over_slash20_is_refused() {
        // /16 远大于 /20:规模闸当场拒(不截断)
        assert!(parse_target("10.0.0.0/16").is_err());
        assert!(parse_target("172.16.0.0/8").is_err());
    }

    #[test]
    fn public_endpoints_fail_redline() {
        let t = parse_target("8.8.8.0/24").unwrap(); // 规模/语法过(8.8.8.0/24 是合法 /24)
        assert!(check_redline(t, &[]).is_err(), "公网段必须被范围红线拒");
    }

    #[test]
    fn private_endpoints_pass_redline() {
        let t = parse_target("192.168.0.0/24").unwrap();
        assert!(check_redline(t, &[]).is_ok());
        let loopback = parse_target("127.0.0.1").unwrap();
        assert!(
            check_redline(loopback, &[]).is_ok(),
            "真机自靶(回环)必须放行"
        );
    }
}
