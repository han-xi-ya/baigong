//! 端口表达式解析 + 预设组 —— 纯函数,零 IO、零网络。
//!
//! 逐条对 hanxi `internal/modules/portscan/scanner.go:47-105`(`ParsePortRange`)与
//! `presets.go:4-43`(六组预设):逗号分段、`a-b` 区间(端点倒序自动交换)、去重、升序、
//! 越界**整体拒**(不截断成"只扫前 N 个")、空分段跳过、"未解析出有效端口"这一路。
//! 这里多出的一道是**规模闸**:解析结果超过 [`facts::MAX_TARGET_PORTS`] 直接拒 ——
//! 旧仓靠端口号上下界(`scanner.go:26-27`)天然封顶,本家把封顶写成显式判据,免得日后
//! 有人给 target 加"多主机列表"时把规模闸一起带走。

use super::facts;

/// 一个预设组(hanxi `models.go:56-61` `PresetGroup{Key;Name;Description;Ports}`)。
#[derive(Debug, Clone, Copy)]
pub struct PresetGroup {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub ports: &'static str,
}

/// 六组预设,逐字取 hanxi `presets.go:7-40`(Key/Name/Description/Ports 四栏一个都不改;
/// `all65535` 那组的 🔥 与"建议将并发调至 300~500"也照录 —— 后者是**旧仓话术**,与本家
/// 硬上限 30 冲突,故屏上并发档位以 [`facts::MAX_CONCURRENCY`] 为准,预设描述只在
/// `portscan.presets` 原样透传旧仓文案,不参与本家判据)。
pub const PRESETS: &[PresetGroup] = &[
    PresetGroup {
        key: "web",
        name: "常用 Web 开发",
        description: "包含标准 HTTP/HTTPS 与常用前后端开发测试端口 (Vite, React, Spring, Gin, Flask 等)",
        ports: "80,443,3000,5000,5173,8000,8080,8081,8443,8888,9000",
    },
    PresetGroup {
        key: "db",
        name: "常用数据库与缓存",
        description: "MySQL, PostgreSQL, Redis, MongoDB, SQL Server, Oracle, ES 等",
        ports: "1433,1521,3306,5432,6379,9200,27017",
    },
    PresetGroup {
        key: "remote",
        name: "远程与系统服务",
        description: "SSH, Telnet, FTP, RDP (远程桌面), VNC, DNS, SMB",
        ports: "21,22,23,53,445,3389,5900",
    },
    PresetGroup {
        key: "top100",
        name: "TOP 100 常见端口",
        description: "覆盖互联网与局域网中最常见的 100 个服务端口",
        ports: "20,21,22,23,25,53,67,68,69,80,110,119,123,135,137,138,139,143,161,162,179,389,443,445,465,514,515,587,636,873,990,993,995,1080,1194,1433,1521,1723,2049,2082,2083,2181,3000,3128,3306,3389,3690,4369,5000,5173,5432,5672,5900,5984,6000,6379,6666,7000,7001,8000,8008,8080,8081,8088,8090,8443,8888,9000,9042,9090,9092,9200,9300,9418,9999,10000,11211,15672,27017,27018,28017,50000,50070,61616",
    },
    PresetGroup {
        key: "top1000",
        name: "常用 1-1024 系统端口",
        description: "快速扫描操作系统保留的标准协议端口 (1-1024)",
        ports: "1-1024",
    },
    PresetGroup {
        key: "all65535",
        name: "🔥 全量 1-65535 端口",
        description: "扫描目标主机全部 65535 个 TCP 端口（建议将并发调至 300~500 并确保网络稳定）",
        ports: "1-65535",
    },
];

/// 端口号上下界越界的拒语(hanxi `scanner.go:76/90` 同款措辞:「端口超出合法范围 (1-65535)」)。
fn range_error(token: &str) -> String {
    format!(
        "端口超出合法范围 ({}-{}): {}",
        facts::MIN_PORT,
        facts::MAX_PORT,
        token
    )
}

/// 解析端口表达式,返回**去重升序**的端口表。
///
/// 形态逐字对齐 hanxi `scanner.go:47-105`:
/// - 空串 → 「端口范围不能为空」(`:50-52`);
/// - 逗号分段,段内去空白,空段跳过(`:57-63`);
/// - 段含 `-` → 起止两端各按整数解,解不出分别报「无效的起始端口 / 无效的结束端口」(`:66-74`);
///   `start > end` 自动交换(`:71-73`),越界拒整段(`:75-77`);
/// - 单端口解不出 → 「无效的端口: x」(`:87-89`),越界同拒;
/// - 一条都没解出 → 「未解析出有效端口」(`:99-101`);
/// - 最后升序(`:103`)。
///
/// **百工新增的一道**:结果规模超过 [`facts::MAX_TARGET_PORTS`] ⇒ 拒(不截断)。旧仓里这条
/// 不可能触发(端口号天然 ≤65535),写成判据是为了给未来的"多目标"形态留一道明闸。
pub fn parse_port_expr(raw: &str) -> Result<Vec<u16>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("端口范围不能为空".into());
    }
    let mut seen = vec![false; usize::from(facts::MAX_PORT) + 1];
    let mut ports: Vec<u16> = Vec::new();
    let push = |p: u16, seen: &mut Vec<bool>, ports: &mut Vec<u16>| {
        if !seen[usize::from(p)] {
            seen[usize::from(p)] = true;
            ports.push(p);
        }
    };

    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((lo, hi)) = part.split_once('-') {
            let start = lo
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("无效的起始端口: {}", lo.trim()))?;
            let end = hi
                .trim()
                .parse::<i64>()
                .map_err(|_| format!("无效的结束端口: {}", hi.trim()))?;
            let (mut s, mut e) = (start, end);
            if s > e {
                std::mem::swap(&mut s, &mut e);
            }
            if s < i64::from(facts::MIN_PORT) || e > i64::from(facts::MAX_PORT) {
                return Err(range_error(&format!("{s}-{e}")));
            }
            for p in s..=e {
                push(p as u16, &mut seen, &mut ports);
            }
        } else {
            let p = part
                .parse::<i64>()
                .map_err(|_| format!("无效的端口: {part}"))?;
            if p < i64::from(facts::MIN_PORT) || p > i64::from(facts::MAX_PORT) {
                return Err(range_error(part));
            }
            push(p as u16, &mut seen, &mut ports);
        }
    }

    if ports.is_empty() {
        return Err("未解析出有效端口".into());
    }
    if ports.len() > facts::MAX_TARGET_PORTS {
        // 端口号上界已让它不可能为真;这条是给未来形态留的明闸(见函数头注)。
        return Err(format!(
            "端口数 {} 超过单轮上限 {}",
            ports.len(),
            facts::MAX_TARGET_PORTS
        ));
    }
    ports.sort_unstable();
    Ok(ports)
}

/// 端口号 → 默认服务名(推断,不是探测结论)。
///
/// 表逐字取 hanxi `scanner.go:152-186` 的 33 条;命中与否的**话术差别**由 `scan.rs` 处理:
/// 只有抓到协议字节并匹配上模式才改口"识别",否则一律带"按端口号推断"。
pub fn known_service(port: u16) -> Option<&'static str> {
    let name = match port {
        21 => "ftp",
        22 => "ssh",
        23 => "telnet",
        25 => "smtp",
        53 => "dns",
        80 => "http",
        110 => "pop3",
        135 => "msrpc",
        139 => "netbios-ssn",
        143 => "imap",
        443 => "https",
        445 => "microsoft-ds",
        1080 => "socks5",
        1433 => "ms-sql-s",
        1521 => "oracle",
        3000 => "http(dev)",
        3306 => "mysql",
        3389 => "ms-wbt-server(rdp)",
        5000 => "http(dev)",
        5173 => "vite(http)",
        5432 => "postgresql",
        5900 => "vnc",
        6379 => "redis",
        7000 => "frps",
        7001 => "frps-dashboard",
        8000 => "http-alt",
        8080 => "http-proxy",
        8081 => "http-alt",
        8443 => "https-alt",
        8888 => "http-alt",
        9000 => "http-alt",
        9200 => "elasticsearch",
        27017 => "mongodb",
        _ => return None,
    };
    Some(name)
}

/// 旧仓把"表里没有"写成 `"unknown"`(hanxi `scanner.go:439-442`)。本家保留同一取值,
/// 但话术上"unknown"属**推断未命中**,不属"识别失败"(判据 `inference_is_named_as_inference`)。
pub const SERVICE_UNKNOWN: &str = "unknown";
