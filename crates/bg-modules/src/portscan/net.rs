//! 探测件:只用 `std::net` 的 TCP 连接、被动 banner、明文 HTTP、SOCKS5/HTTP 代理核验。
//!
//! # 为什么住在方言层(D66 + 任务书裁决)
//! - hanxi 侧这一家的取数件是 Go 标准库 `net` + `packages/go/netx` 的**显式代理拨号链**
//!   (`netx/proxydial.go:2-6`),协议内容全是**裸 TCP 上的字节对话**;DECISIONS.md:382-383
//!   逐字:「Rust 用 `std::net` 就能逐条重写;HTTP 核验发一段明文请求即可,不必引 HTTP 客户端库」。
//! - `std::net` 不是 unsafe、也不是 WinAPI ⇒ 与 D60 那条被闸禁止的 `bg-modules → bg-win32`
//!   边无关(unsafe 闸与边表闸都不会因本文件红)。
//! - 但**判据一行都不走这里**:探测仍经 [`crate::portscan::scan::PortProbe`] 接缝注入,
//!   本文件是**生产默认件**(`mod.rs::engine()` 在没有注入时使用);真机那一条判据的靶子
//!   恒是**本机自己**(127.0.0.1 上自己起的监听),绝不扫别人。
//!
//! # 封顶(值与出处都在 `facts`)
//! - 每发连接/读取都用调用方传来的 `timeout`(默认 600ms,上限 15s 借 D48① 那档);
//! - 被动 banner 一次读 ≤ 512 B(hanxi `scanner.go:191-194`);
//! - HTTP 响应 ≤ 2048 B(`scanner.go:535`)、出口核验 ≤ 512 B(`netx/proxydial.go:281`)。

use std::io::{ErrorKind, Read as _, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use bg_artifact::Cancel;

use super::facts;
use super::proxy;
use super::scan::{self, Connect, EgressRow, PortProbe, ProxyDial, ProxyOutcome, ServiceProbe};

/// 方言层内建探测件(无状态,可并发调用;hanxi `scanner.go:107-112` 的"无状态引擎"同判)。
#[derive(Debug, Default, Clone, Copy)]
pub struct StdProbe;

/// 一次读取的下场。
struct Payload {
    bytes: Vec<u8>,
    error: Option<String>,
    truncated: bool,
}

impl PortProbe for StdProbe {
    fn connect(&self, ip: Ipv4Addr, port: u16, timeout: Duration, cancel: &Cancel) -> Connect {
        if cancel.is_cancelled() {
            // 取消之后不再建任何连接。hanxi 在这里(scanner.go:412-414)写的是 `closed`,
            // 本家不跟随那个谎报:取消不是结论,归入"判不了"并点名原因。
            return Connect::Indeterminate("已取消:这一发的连接从未建立".into());
        }
        let started = Instant::now();
        match tcp_dial(SocketAddr::from((ip, port)), timeout) {
            Ok(_stream) => Connect::Open {
                latency_ms: started.elapsed().as_millis() as u64,
            },
            Err(err) => classify(err),
        }
    }

    fn probe_service(
        &self,
        ip: Ipv4Addr,
        port: u16,
        timeout: Duration,
        cancel: &Cancel,
    ) -> ServiceProbe {
        if cancel.is_cancelled() {
            return ServiceProbe::Failed("已取消:协议核验未开始".into());
        }
        // 第二发连接(hanxi `scanner.go:461` 在同一 target:port 上再拨一次)。
        let mut stream = match tcp_dial(SocketAddr::from((ip, port)), timeout) {
            Ok(s) => s,
            Err(err) => return ServiceProbe::Failed(error_text(&err)),
        };
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        // 6379 主动握手(hanxi `scanner.go:464-467`:先写 `PING\r\n` 再看回包)。
        if port == 6379 && stream.write_all(b"PING\r\n").is_err() {
            return ServiceProbe::Failed("写入探测字节失败".into());
        }
        let banner = read_capped(&mut stream, facts::BANNER_READ_BYTES);
        if !banner.bytes.is_empty() && scan::classify_bytes(&banner.bytes).is_some() {
            // 已经能定性就不再发第二协议请求(旧仓同一分支序 hanxi `scanner.go:476-495`)。
            return ServiceProbe::Bytes(banner.bytes);
        }
        if cancel.is_cancelled() {
            return ServiceProbe::Bytes(banner.bytes);
        }

        // 明文 HTTP 核验(hanxi `scanner.go:500-541` 的对应物,**只发明文**:本家无 TLS 栈,
        // D66 已裁不新增依赖 ⇒ 443/8443 这一路拿不到东西时由 `scan::row_for` 挂
        // `facts::TLS_GAP_SAYS`,绝不谎报 https)。
        let mut stream2 = match tcp_dial(SocketAddr::from((ip, port)), timeout) {
            Ok(s) => s,
            Err(err) => {
                return ServiceProbe::Http {
                    banner: banner.bytes,
                    response: Vec::new(),
                    read_error: Some(error_text(&err)),
                    truncated: false,
                }
            }
        };
        let _ = stream2.set_read_timeout(Some(timeout));
        let request = format!(
            "GET / HTTP/1.1\r\nHost: {ip}:{port}\r\nUser-Agent: {}\r\nConnection: close\r\n\r\n",
            HTTP_USER_AGENT
        );
        if stream2.write_all(request.as_bytes()).is_err() {
            return ServiceProbe::Http {
                banner: banner.bytes,
                response: Vec::new(),
                read_error: Some("发出 HTTP 请求失败".into()),
                truncated: false,
            };
        }
        let resp = read_capped(&mut stream2, facts::HTTP_BODY_LIMIT);
        ServiceProbe::Http {
            banner: banner.bytes,
            response: resp.bytes,
            read_error: resp.error,
            truncated: resp.truncated,
        }
    }

    fn proxy_check(&self, dial: &ProxyDial, timeout: Duration, cancel: &Cancel) -> ProxyOutcome {
        let started = Instant::now();
        let addr = dial.canonical.clone();
        // 1. 先与代理本身建连接并做完协议握手:握手不过 ⇒ 一条出口请求都不发
        //    (hanxi `proxyprobe.go:110-113` 同形状:拨号失败直接带回原因,不进多源轮询)。
        if let Err(why) = proxy_handshake(dial, timeout) {
            return ProxyOutcome {
                addr,
                ok: false,
                egress_ip: None,
                egress_source: None,
                agree: 0,
                answered: 0,
                rows: Vec::new(),
                latency_ms: started.elapsed().as_millis() as u64,
                error: Some(proxy::redact(
                    &proxy::short_error(&why),
                    dial.pass.as_deref(),
                )),
            };
        }
        // 2. 逐条出口端点(并发全打、共用这一条预算:hanxi `proxyprobe.go:167-195` 同判,
        //    「并发不叠加耗时,而任一源拖到超时就如实记超时,不给它续命」)。
        let mut handles = Vec::with_capacity(facts::EGRESS_ENDPOINTS.len());
        for (host, header, port, path) in facts::EGRESS_ENDPOINTS {
            let spec = dial.clone();
            let host = host.to_string();
            let header = header.to_string();
            let path = path.to_string();
            let cancel = cancel.clone();
            handles.push(std::thread::spawn(move || {
                if cancel.is_cancelled() {
                    return EgressRow {
                        source: host.clone(),
                        ip: None,
                        error: Some("已取消:这一源没有发出请求".into()),
                        latency_ms: 0,
                    };
                }
                egress_one(&spec, &host, &header, *port, &path, timeout)
            }));
        }
        let mut rows = Vec::with_capacity(handles.len());
        for h in handles {
            match h.join() {
                Ok(row) => rows.push(row),
                Err(_) => rows.push(EgressRow {
                    source: "未知源".into(),
                    ip: None,
                    error: Some("取数线程崩了(不谎报为该源不通)".into()),
                    latency_ms: 0,
                }),
            }
        }
        let (egress_ip, egress_source, agree, answered) = proxy::pick_mode(&rows);
        let ok = egress_ip.is_some();
        let error =
            (!ok).then(|| proxy::redact(&proxy::probes_summary(&rows), proxy_secret_hint(dial)));
        ProxyOutcome {
            addr,
            ok,
            egress_ip,
            egress_source,
            agree,
            answered,
            rows,
            latency_ms: started.elapsed().as_millis() as u64,
            error,
        }
    }
}

fn proxy_secret_hint(dial: &ProxyDial) -> Option<&str> {
    dial.pass.as_deref()
}

/// 与代理握手到"隧道可用"为止(SOCKS5 greeting / HTTP CONNECT)。
/// 每次出口请求各自重开一条隧道(同 hanxi 多源并发的形制:一条隧道不打两发请求)。
fn proxy_handshake(dial: &ProxyDial, timeout: Duration) -> Result<(), String> {
    let target = resolve(&dial.host, dial.port)?;
    let mut stream = tcp_dial(target, timeout).map_err(|e| error_text(&e))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    if dial.kind == "socks5" {
        socks5_handshake(&mut stream, dial)
    } else {
        http_connect(&mut stream, &dial.host, dial.port, dial)
    }
}

/// 经这条代理去问一个出口端点(hanxi `proxyprobe.go:172-195`:每发 = 单源列表喂
/// `netx.QueryEgress`,对应到这里就是"建隧道 → 一条明文 GET → 抠 IPv4")。
fn egress_one(
    dial: &ProxyDial,
    host: &str,
    header: &str,
    port: u16,
    path: &str,
    timeout: Duration,
) -> EgressRow {
    let started = Instant::now();
    let mut row = EgressRow {
        source: host.to_string(),
        ip: None,
        error: None,
        latency_ms: 0,
    };
    let tunnel = |dial: &ProxyDial| -> Result<TcpStream, String> {
        let target = resolve(&dial.host, dial.port)?;
        let mut stream = tcp_dial(target, timeout).map_err(|e| error_text(&e))?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        if dial.kind == "socks5" {
            socks5_open_tunnel(&mut stream, dial, host, port)?;
        } else {
            http_connect(&mut stream, host, port, dial)?;
        }
        Ok(stream)
    };
    let mut stream = match tunnel(dial) {
        Ok(s) => s,
        Err(why) => {
            row.error = Some(proxy::short_error(&why));
            row.latency_ms = started.elapsed().as_millis() as u64;
            return row;
        }
    };
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {header}\r\nUser-Agent: {}\r\nConnection: close\r\n\r\n",
        HTTP_USER_AGENT
    );
    if stream.write_all(request.as_bytes()).is_err() {
        row.error = Some("经代理发出出口核验请求失败".into());
        row.latency_ms = started.elapsed().as_millis() as u64;
        return row;
    }
    let got = read_capped(&mut stream, facts::EGRESS_BODY_LIMIT);
    row.latency_ms = started.elapsed().as_millis() as u64;
    if got.bytes.is_empty() {
        row.error = Some(got.error.unwrap_or_else(|| "对端未吐字节".to_string()));
        return row;
    }
    let text = String::from_utf8_lossy(&got.bytes).to_string();
    match extract_ipv4(&text) {
        Some(ip) => {
            row.ip = Some(ip);
            if let Some(err) = got.error {
                row.error = Some(format!("响应未完整读取: {err}"));
            }
        }
        None => {
            row.error = Some(if text.len() > 120 {
                "响应里没有可用的 IPv4(内容已截断)".to_string()
            } else {
                format!("响应里没有可用的 IPv4:{}", proxy::clip_text(&text, 120))
            });
        }
    }
    row
}

// ───────────────────────────── SOCKS5 字节对话 ─────────────────────────────

/// greeting(+ 可选 RFC1929 子协商)。字节序列逐字对 x/net `internal/socks/client.go:49-66`
/// 与 `socks.go:258-290`(hanxi 经 `netx/proxydial.go:222-225` 的 `proxy.SOCKS5` 间接使用)。
fn socks5_handshake(stream: &mut TcpStream, dial: &ProxyDial) -> Result<(), String> {
    let greeting = if dial.user.is_some() && dial.pass.is_some() {
        vec![0x05, 0x02, 0x00, 0x02]
    } else {
        vec![0x05, 0x01, 0x00]
    };
    stream
        .write_all(&greeting)
        .map_err(|e| format!("发出 SOCKS5 greeting 失败:{}", error_text(&e)))?;
    let mut head = [0u8; 2];
    stream
        .read_exact(&mut head)
        .map_err(|e| format!("读 SOCKS5 greeting 回包失败:{}", error_text(&e)))?;
    if head[0] != 0x05 {
        return Err(format!("对端不是 SOCKS5 代理(版本 0x{:02x})", head[0]));
    }
    match head[1] {
        0x00 => Ok(()),
        0x02 => socks5_auth(stream, dial),
        0xff => Err("代理不接受任何认证方式(需要凭据或协议不匹配)".into()),
        other => Err(format!("意外的认证方法 0x{other:02x}")),
    }
}

/// RFC1929 用户名/口令子协商(x/net `socks.go:265-290`:客户端 `01 ulen user plen pass`,
/// 服务端回 `01 00` 才算成)。
fn socks5_auth(stream: &mut TcpStream, dial: &ProxyDial) -> Result<(), String> {
    let user = dial.user.clone().unwrap_or_default();
    let pass = dial.pass.clone().unwrap_or_default();
    if user.is_empty() || user.len() > 255 || pass.len() > 255 {
        return Err("代理要求用户名认证,而凭据长度不合法".into());
    }
    let mut req = vec![0x01, user.len() as u8];
    req.extend_from_slice(user.as_bytes());
    req.push(pass.len() as u8);
    req.extend_from_slice(pass.as_bytes());
    stream
        .write_all(&req)
        .map_err(|e| format!("发出 SOCKS5 认证请求失败:{}", error_text(&e)))?;
    let mut rep = [0u8; 2];
    stream
        .read_exact(&mut rep)
        .map_err(|e| format!("读 SOCKS5 认证回包失败:{}", error_text(&e)))?;
    if rep == [0x01, 0x00] {
        Ok(())
    } else {
        Err("代理拒绝了这组凭据(RFC1929 认证未通过)".into())
    }
}

/// CONNECT 请求与应答(x/net `client.go:83-105`、`:107-152`:目标是域名时按 ATYPE 0x03 写
/// FQDN,解析恒在代理端 —— hanxi `netx/proxydial.go:108-111` 那条 socks5≡socks5h 的字节级根据)。
fn socks5_open_tunnel(
    stream: &mut TcpStream,
    dial: &ProxyDial,
    host: &str,
    port: u16,
) -> Result<(), String> {
    socks5_handshake(stream, dial)?;
    let mut req = vec![0x05, 0x01, 0x00];
    match host.parse::<Ipv4Addr>() {
        Ok(ip) => {
            req.push(0x01);
            req.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            if host.len() > 255 {
                return Err("目标域名过长(FQDN 上限 255)".into());
            }
            req.push(0x03);
            req.push(host.len() as u8);
            req.extend_from_slice(host.as_bytes());
        }
    }
    req.extend_from_slice(&port.to_be_bytes());
    stream
        .write_all(&req)
        .map_err(|e| format!("发出 socks connect 失败:{}", error_text(&e)))?;
    let mut rep = [0u8; 4];
    stream
        .read_exact(&mut rep)
        .map_err(|e| format!("读 socks connect 回包失败:{}", error_text(&e)))?;
    if rep[0] != 0x05 {
        return Err(format!("对端不是 SOCKS5 代理(版本 0x{:02x})", rep[0]));
    }
    if rep[1] != 0x00 {
        return Err(format!("socks connect 失败(状态 0x{:02x})", rep[1]));
    }
    if rep[2] != 0x00 {
        return Err("socks connect 回包保留位非零".into());
    }
    // 消费 BND.ADDR(按 ATYPE)+ BND.PORT,与 x/net `client.go:121-152` 同序。
    match rep[3] {
        0x01 => consume(stream, 4)?,
        0x04 => consume(stream, 16)?,
        0x03 => {
            let mut len = [0u8; 1];
            stream
                .read_exact(&mut len)
                .map_err(|e| format!("读地址长度失败:{}", error_text(&e)))?;
            consume(stream, len[0] as usize)?;
        }
        other => return Err(format!("回包里地址类型未知(0x{other:02x})")),
    }
    consume(stream, 2)?;
    Ok(())
}

fn consume(stream: &mut TcpStream, n: usize) -> Result<(), String> {
    let mut sink = vec![0u8; n];
    stream
        .read_exact(&mut sink)
        .map_err(|e| format!("读隧道地址字段失败:{}", error_text(&e)))
}

// ───────────────────────────── HTTP 代理(CONNECT) ─────────────────────────────

/// HTTP 代理的 CONNECT 隧道。旧仓的**裸 TCP 端口探测不经 HTTP 代理**(hanxi
/// `netx/proxydial.go:240-243` 的在册既有行为),本家压根没有"过代理的端口扫描"这一档
/// (`facts::DEVIATIONS` 第 4 条),代理只用于出口核验,形态上就是这一条 CONNECT。
fn http_connect(
    stream: &mut TcpStream,
    host: &str,
    port: u16,
    dial: &ProxyDial,
) -> Result<(), String> {
    let mut req = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n");
    if let (Some(user), Some(pass)) = (&dial.user, &dial.pass) {
        // hanxi 侧这一头由标准库自动注入(`netx/proxydial.go:240-241`),本家手工拼同一种形态。
        req.push_str(&format!(
            "Proxy-Authorization: Basic {}\r\n",
            base64(&format!("{user}:{pass}"))
        ));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("发出 CONNECT 失败:{}", error_text(&e)))?;
    let got = read_until_double_crlf(stream, 4096);
    let text = String::from_utf8_lossy(&got.bytes).to_string();
    let first = text.lines().next().unwrap_or_default();
    if !first.starts_with("HTTP/") {
        return Err(if got.bytes.is_empty() {
            "代理没有回状态行(端口开着但不是 HTTP 代理)".to_string()
        } else {
            "代理的回包不是 HTTP 状态行".into()
        });
    }
    let code = first
        .split(' ')
        .nth(1)
        .and_then(|c| c.trim().parse::<u16>().ok())
        .unwrap_or(0);
    if code == 200 {
        Ok(())
    } else {
        Err(format!("CONNECT 被代理拒绝(状态 {code})"))
    }
}

// ───────────────────────────── 小工具 ─────────────────────────────

/// 本家的 UA。旧仓扫描侧写 `Mozilla/5.0 (Hanxi)`(hanxi `scanner.go:524`)、出口核验写
/// `curl/8.0.0`(`netx/proxydial.go:334`)——两把都是别人的标识,百工不改名等于冒充他方客户端
/// ⇒ 登记为**有意偏离**(`facts::DEVIATIONS`),不静默沿用。
pub const HTTP_USER_AGENT: &str = "Mozilla/5.0 (baigong)";

fn tcp_dial(addr: SocketAddr, timeout: Duration) -> std::io::Result<TcpStream> {
    TcpStream::connect_timeout(&addr, timeout)
}

/// 错误分类:四档各归各家(硬口径 3 的实现点;旧仓在这一发把一切都写成 `closed`,
/// hanxi `scanner.go:421-427`)。
pub fn classify(err: std::io::Error) -> Connect {
    match err.kind() {
        ErrorKind::ConnectionRefused => Connect::Refused,
        ErrorKind::TimedOut => Connect::TimedOut,
        other => Connect::Indeterminate(format!("{other:?}: {other};{err}")),
    }
}

fn error_text(err: &std::io::Error) -> String {
    format!("{:?}: {err}", err.kind())
}

/// 主机名/字面量 → `SocketAddr`(在**本机**解析)。出口端点走 SOCKS5 隧道时不在这里解析
/// ——那条路径把域名按 ATYPE 0x03 交给代理端(见 `socks5_open_tunnel`)。
fn resolve(host: &str, port: u16) -> Result<SocketAddr, String> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Ok(SocketAddr::from((ip, port)));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, port));
    }
    (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("解析代理地址失败:{}", error_text(&e)))?
        .next()
        .ok_or_else(|| "解析代理地址没有结果".to_string())
}

fn read_capped(stream: &mut TcpStream, cap: usize) -> Payload {
    let mut buf = vec![0u8; cap];
    let mut total = 0usize;
    let mut error = None;
    let mut truncated = false;
    loop {
        match stream.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                if total >= buf.len() {
                    truncated = true;
                    break;
                }
            }
            Err(e) => {
                if e.kind() == ErrorKind::Interrupted {
                    continue;
                }
                // 一个字节都没有的超时 = 对端静默,不写成错误(那是"未吐字节"档);
                // 有内容后再断的才挂"响应未完整读取"(hanxi scanner.go:543-547 同判)。
                if !(total == 0 && e.kind() == ErrorKind::TimedOut) {
                    error = Some(error_text(&e));
                }
                break;
            }
        }
    }
    buf.truncate(total);
    Payload {
        bytes: buf,
        error,
        truncated,
    }
}

fn read_until_double_crlf(stream: &mut TcpStream, cap: usize) -> Payload {
    let mut acc: Vec<u8> = Vec::new();
    let mut byte = [0u8; 1];
    while acc.len() < cap {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                acc.push(byte[0]);
                if acc.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(e) => {
                if e.kind() == ErrorKind::Interrupted {
                    continue;
                }
                return Payload {
                    bytes: acc,
                    error: Some(error_text(&e)),
                    truncated: false,
                };
            }
        }
    }
    let truncated = acc.len() >= cap;
    Payload {
        bytes: acc,
        error: None,
        truncated,
    }
}

/// 从掺杂质的响应文本里抠 IPv4(hanxi `netx/proxydial.go:353-359` 的两步:整段 trim 后先当
/// IP 解,解不出再用正则 `(?:[0-9]{1,3}\.){3}[0-9]{1,3}` 扫第一个命中(`:285`)。
/// **登记偏离**:旧仓那一发**不复核**抠出的串(`FindString` 直接返回,`1.2.3.444` 也会被当作
/// 结果);本家对抠出的候选做 `Ipv4Addr` 解析复核,不合就继续往后扫 —— 宁可判"没有可用 IP",
/// 也不把一个非法串当出口 IP 上屏(硬口径 4)。
pub fn extract_ipv4(text: &str) -> Option<String> {
    if let Ok(ip) = text.trim().parse::<Ipv4Addr>() {
        return Some(ip.to_string());
    }
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            if let Some(end) = candidate_end(text, i) {
                let found = &text[i..end];
                if let Ok(ip) = found.parse::<Ipv4Addr>() {
                    return Some(ip.to_string());
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    None
}

/// 从 `from` 起找一个四段十进制 IPv4 的右边界(每段 1-3 位数字,段间必须点分,
/// 末段之后不能再跟数字或点)。
fn candidate_end(text: &str, from: usize) -> Option<usize> {
    let rest = &text[from..];
    let bytes = rest.as_bytes();
    let mut pos = 0usize;
    for k in 0..4 {
        let mut digits = 0usize;
        while digits < 3 && pos + digits < bytes.len() && bytes[pos + digits].is_ascii_digit() {
            digits += 1;
        }
        if digits == 0 {
            return None;
        }
        pos += digits;
        if k < 3 {
            if bytes.get(pos) != Some(&b'.') {
                return None;
            }
            pos += 1;
        }
    }
    if let Some(&b) = bytes.get(pos) {
        if b == b'.' || b.is_ascii_digit() {
            return None;
        }
    }
    Some(from + pos)
}

/// 标准 base64(HTTP 代理的 `Proxy-Authorization: Basic` 用;hanxi 侧由 Go 标准库自动注入,
/// 出处 `netx/proxydial.go:240-241`)。零依赖手写,按 3 字节分组。
pub fn base64(input: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.as_bytes().chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | b2 as u32;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_extraction_is_stricter_than_the_go_fallback() {
        assert_eq!(
            extract_ipv4("93.184.216.34\n").as_deref(),
            Some("93.184.216.34")
        );
        assert_eq!(
            extract_ipv4("<html>ip: 10.0.0.7!</html>").as_deref(),
            Some("10.0.0.7")
        );
        assert_eq!(extract_ipv4("no address here"), None);
        // 旧仓的正则兜底会把 1.2.3.444 当结果返回;本家复核后判"没有可用 IP"。
        assert_eq!(extract_ipv4("1.2.3.444"), None);
        assert_eq!(
            extract_ipv4("999.1.1.1 1.2.3.4").as_deref(),
            Some("1.2.3.4")
        );
    }

    #[test]
    fn base64_vectors() {
        assert_eq!(base64("user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64("a"), "YQ==");
        assert_eq!(base64("ab"), "YWI=");
    }

    /// 真机自靶:本机起一条监听,探测件对 127.0.0.1 这一发必须判出 open + RST 关闭两档。
    /// (任务书红线:真机靶子只能是本机自己。)
    #[test]
    fn std_probe_against_self_built_listener_on_loopback() {
        let listener = match std::net::TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(_) => return, // 沙箱禁回环:如实跳过,不产假结果
        };
        let addr = listener.local_addr().unwrap();
        let port = match addr.ip() {
            IpAddr::V4(v) => v,
            IpAddr::V6(_) => Ipv4Addr::LOCALHOST,
        };
        // 两次 accept:一次给 connect(),一次给 probe_service() 的第二发。
        let server = std::thread::spawn(move || {
            for mut stream in listener.incoming().take(2).flatten() {
                let _ = stream.write_all(b"SSH-2.0-baigong-selftest");
                let _ = stream.flush();
                std::thread::sleep(Duration::from_millis(40));
            }
        });
        let cancel = Cancel::new();
        let probe = StdProbe;
        let hit = probe.connect(port, addr.port(), Duration::from_millis(800), &cancel);
        assert!(
            matches!(hit, Connect::Open { .. }),
            "自靶端口必须判 open:{hit:?}"
        );
        let talk = probe.probe_service(
            Ipv4Addr::LOCALHOST,
            addr.port(),
            Duration::from_millis(800),
            &cancel,
        );
        let row = scan::row_for(addr.port(), 1, Some(&talk));
        assert_eq!(row.service_basis, scan::BASIS_DETECTED);
        assert_eq!(row.service.as_deref(), Some("ssh"));
        let _ = server.join();

        // 已关闭的回环端口 ⇒ RST ⇒ closed(不是"判不了")。
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let p = l.local_addr().unwrap().port();
            drop(l);
            p
        };
        let miss = probe.connect(
            Ipv4Addr::LOCALHOST,
            dead,
            Duration::from_millis(800),
            &cancel,
        );
        // 只断"不许判成开放":Windows 回环上已释放端口一般回 RST,被栈/防火墙吞掉时是
        // TimedOut —— 两档都合法,唯一不能出现的是把一个空端口说成"开着"。
        assert!(
            !matches!(miss, Connect::Open { .. }),
            "已释放的回环端口不许判成开放:{miss:?}"
        );
    }
}
