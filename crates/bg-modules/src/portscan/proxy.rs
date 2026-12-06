//! 代理体检的**判据半边**:参数校验与拼装、单条预算钳位、出口结果定档、凭据抹净。
//!
//! 逐条对 hanxi `internal/modules/portscan/proxyprobe.go`(定位注释 :3-14 的判通口径
//! **「能经这条代理拿到公网出口 IP,才算通」** 是本文件的总纲,D53:239
//! 「代理拨号不许退化成"能连上就算通"」的兑现点)。
//!
//! 真实拨号与协议字节在 [`crate::portscan::net`](SOCKS5 greeting / CONNECT / 明文 GET 全是
//! `std::net` 上的字节对话,D66),这里只留**可离线测**的判定件。

use serde_json::Value;

use super::facts;
use super::scan::EgressRow;

/// 出口端点表在旧仓是 **https** 五条(`netx/proxydial.go:299-305`),百工侧同主机同路径降为
/// 明文 HTTP:80 —— 无 TLS 栈且 D66 已裁本家不新增依赖。域名解析也在**本机**做
/// (`std::net::ToSocketAddrs`),而 hanxi 的 socks5 恒由**代理端**解析
/// (`netx/proxydial.go:108-111` 的 socks5≡socks5h 口径)——两条偏差都在屏上点名。
pub const EGRESS_DNS_NOTE: &str =
    "出口端点:旧仓 https(proxydial.go:299-305)→ 本家同主机同路径的明文 HTTP:80;域名在本机解析(hanxi 由代理端解析)";

/// 出口 IP 定档取**众数**而非首个成功源。理由逐字取 hanxi `proxyprobe.go:145-151`:
/// 机主真机实测过一次 —— 同一台 SOCKS5 下 ifconfig.me 报 117.157.x,而 icanhazip / 3322 / oray
/// 三个源一致报 36.142.x(代理端 NAT 池多出口,各源落点线路不同)。按"第一个回来的"取值会把
/// 少数派当结论对外报出去。**仍不拿"出口 IP 变没变"做通断判据**(拿到不同 IP 只说明出口变了,
/// 拿到相同 IP 也不能定性为假代理 —— `netx/proxydial.go:307-313` 的定性纪律)。
pub const PICK_MODE_NOTE: &str =
    "出口 IP 取众数(平票取首现),不取首个成功源;一致度逐条显示,详见 hanxi proxyprobe.go:145-151";

/// 支持的代理协议(hanxi `netx/proxydial.go:39-44` 四档里本家能吃下的两档)。
pub const KINDS: &[&str] = &["socks5", "http"];

/// 拒支持的协议与拒语(hanxi `proxydial.go:145-152` 的白名单同族:SOCKS4 那条理由逐字照搬,
/// https 那条是本家的 TLS 缺口而非旧仓的取舍)。
pub fn kind_refusal(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("socks4") {
        return "不支持的代理协议: {PROTOCOL}(SOCKS4 无用户名密码认证,请改用 socks5)"
            .replace("{PROTOCOL}", raw);
    }
    if lower == "https" || lower == "socks5h" || lower.starts_with("socks5h") {
        return format!(
            "不支持的代理协议: {raw}(https 需 TLS 栈、socks5h 与 socks5 在旧仓本就同义 —— 见 facts::DEVIATIONS)"
        );
    }
    format!("不支持的代理协议: {raw}(仅支持 socks5 / http)")
}

/// 分栏表单 → 校验过的拨号描述。语义逐字对 hanxi `proxyprobe.go:232-271` `canonicalAddr`:
/// - kind 空 → 「请选择代理协议」;
/// - host 空 → 「请填写代理地址(IP 或主机名)」;
/// - host 含 `://` 或 `@` → 拒(原注 :241-243「分栏表单最常见的误用:把整条 URL 塞进地址栏,
///   静默拼出坏地址比报错更糟」);
/// - 端口混入的判据**不是"含冒号"**(原注 :239-240:IPv6 全是冒号,那样会把 `::1` 一并拒掉;
///   真塞了端口的形态是带 `]`,或"含冒号又解析不成 IP")——本家只收 IPv4/主机名,
///   故 `[` 与"末尾冒号 + 数字"两种形态直接点名拒;
/// - `port` 越界 → 「端口需为 1~65535 的整数(当前 %d)」;
/// - 拼出的规范形恒**剥凭据**(hanxi `netx/proxydial.go:60-64` Canonical 口径)。
pub fn parse_dial(args: &Value) -> Result<DialSpec, String> {
    let obj = args.as_object().ok_or_else(|| "参数须为对象".to_string())?;
    let kind = match obj.get("kind") {
        None | Some(Value::Null) => return Err("请选择代理协议".into()),
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_ascii_lowercase(),
        Some(Value::String(_)) => return Err("请选择代理协议".into()),
        Some(other) => return Err(format!("代理协议参数形状不合法(收到 {} 型)", shape(other))),
    };
    if !KINDS.contains(&kind.as_str()) {
        return Err(kind_refusal(&kind));
    }
    let host = match obj.get("host") {
        None | Some(Value::Null) => return Err("请填写代理地址(IP 或主机名)".into()),
        Some(Value::String(s)) => s.trim().to_string(),
        Some(other) => return Err(format!("代理地址参数形状不合法(收到 {} 型)", shape(other))),
    };
    if host.is_empty() {
        return Err("请填写代理地址(IP 或主机名)".into());
    }
    if host.contains("://") || host.contains('@') {
        return Err("代理地址栏只填主机或 IP,不要贴整条 URL(含 :// 或 @)".into());
    }
    if host.contains('[') || host.contains(']') {
        return Err("地址栏不要带端口(当前为方括号形态)—— 端口在独立栏".into());
    }
    // 末尾 ":数字" = 把端口填进了地址栏。
    if let Some((head, tail)) = host.rsplit_once(':') {
        if !head.is_empty() && tail.parse::<u16>().is_ok() {
            return Err("地址栏不要带端口(当前为 host:port 形态)—— 端口在独立栏".into());
        }
        return Err("本家代理地址只收 IPv4 或主机名(裸 IPv6 不在范围内)".into());
    }
    let port = match obj.get("port") {
        None | Some(Value::Null) => 0,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(other) => return Err(format!("端口参数形状不合法(收到 {} 型)", shape(other))),
    };
    if !(1..=i64::from(facts::MAX_PORT)).contains(&port) {
        return Err(format!("端口需为 1~65535 的整数(当前 {port})"));
    }
    let opt_str = |key: &str| -> Result<Option<String>, String> {
        match obj.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) if !s.is_empty() => Ok(Some(s.clone())),
            Some(Value::String(_)) => Ok(None),
            Some(other) => Err(format!("{key} 参数形状不合法(收到 {} 型)", shape(other))),
        }
    };
    let user = opt_str("user")?;
    let pass = opt_str("pass")?;
    // 只有用户名没有口令、或反之:hanxi 用 url.UserPassword(user, pass) 一并拼(:263-266),
    // 本家在此要求两者同现,免得拼出 `socks5://user@host` 这种半截凭据被当成匿名放行。
    if user.is_some() != pass.is_some() {
        return Err("代理凭据要成对填写(只给用户名或只给口令都会被静默忽略)".into());
    }
    let timeout_ms = effective_timeout_ms(match obj.get("timeoutMs") {
        None | Some(Value::Null) => 0,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(other) => {
            return Err(format!(
                "timeoutMs 参数形状不合法(收到 {} 型)",
                shape(other)
            ))
        }
    });
    Ok(DialSpec {
        kind: if kind == "socks5" { "socks5" } else { "http" },
        host,
        port: port as u16,
        user,
        pass,
        timeout_ms,
    })
}

/// 校验过的代理拨号描述(凭据只活在这一个值里:不落盘、不回显、不进结果)。
#[derive(Debug, Clone)]
pub struct DialSpec {
    pub kind: &'static str,
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub timeout_ms: u64,
}

impl DialSpec {
    /// 剥凭据规范形(屏上/日志唯一可见形)。
    pub fn canonical(&self) -> String {
        format!("{}://{}:{}", self.kind, self.host, self.port)
    }
    /// 是否带认证(只用于展示"该条已带认证",不打印凭据本身;同 hanxi
    /// `netx/proxydial.go:92` `HasCredentials` 的口径)。
    pub fn has_credentials(&self) -> bool {
        self.user.is_some()
    }
}

/// 单条预算钳位(hanxi `proxyprobe.go:274-283` 逐字同判:≤0 → 5000;<500 → 500;>30000 → 30000)。
pub fn effective_timeout_ms(raw: i64) -> u64 {
    if raw <= 0 {
        facts::PROXY_CHECK_DEFAULT_TIMEOUT_MS
    } else if raw < facts::PROXY_CHECK_MIN_TIMEOUT_MS as i64 {
        facts::PROXY_CHECK_MIN_TIMEOUT_MS
    } else if raw > facts::PROXY_CHECK_MAX_TIMEOUT_MS as i64 {
        facts::PROXY_CHECK_MAX_TIMEOUT_MS
    } else {
        raw as u64
    }
}

/// 出口结果定档:返回 `(众数 IP, 众数来源端点, 与众数同值的源数, 成功取到 IP 的源数)`。
/// 平票取**首现**(hanxi `proxyprobe.go:149,153-158`:比较用严格大于,首现序由遍历顺序保证)。
pub fn pick_mode(rows: &[EgressRow]) -> (Option<String>, Option<String>, usize, usize) {
    let mut order: Vec<String> = Vec::new();
    let mut counts: Vec<usize> = Vec::new();
    let mut origin: Vec<Option<String>> = Vec::new();
    let mut answered = 0usize;
    for r in rows {
        let Some(ip) = r.ip.as_ref() else { continue };
        answered += 1;
        match order.iter().position(|x| x == ip) {
            Some(i) => counts[i] += 1,
            None => {
                order.push(ip.clone());
                counts.push(1);
                origin.push(r.source.clone().into());
            }
        }
    }
    let mut best = 0usize;
    for (i, c) in counts.iter().enumerate() {
        if *c > counts[best] {
            best = i;
        }
    }
    if order.is_empty() {
        return (None, None, 0, 0);
    }
    (
        Some(order[best].clone()),
        origin[best].clone(),
        counts[best],
        answered,
    )
}

/// 不通时的汇总串(hanxi `proxyprobe.go:211-229` `probesSummary` 同判:明细已在逐条里并排
/// 显示,这里不重抄一遍;`failed > 1` 给"几个源都没拿到 + 首个原因",恰一个失败直接给那条)。
pub fn probes_summary(rows: &[EgressRow]) -> String {
    let failed: Vec<&str> = rows
        .iter()
        .filter(|r| r.ip.is_none())
        .filter_map(|r| r.error.as_deref())
        .collect();
    match failed.len() {
        0 => "未能获取出口 IP".to_string(),
        1 => failed[0].to_string(),
        n => format!("{} 个源都没拿到出口 IP;首个原因:{}", n, failed[0]),
    }
}

/// 凭据抹净(hanxi `proxyprobe.go:294-304` 逐字同判:对**原文、query 编码、path 编码**三种形态
/// `ReplaceAll → "***"`。那里的理由照搬:错误文本可能内嵌整条原始 URL,而日志层的赋值式打码
/// **盖不住 URL userinfo 形态**,所以在此就地抹净,不指望下游兜底)。
pub fn redact(msg: &str, secret: Option<&str>) -> String {
    let Some(secret) = secret.filter(|s| !s.is_empty()) else {
        return msg.to_string();
    };
    let mut out = msg.replace(secret, "***");
    for form in [query_escape(secret), path_escape(secret)] {
        if !form.is_empty() && form != secret {
            out = out.replace(&form, "***");
        }
    }
    out
}

/// 百分号编码(Go `url.QueryEscape` 的同族:非未保留字符全编码,空格 → `+`)。
/// 只为"错误串里可能出现的编码形态"服务,不做通用 URL 编码。
fn query_escape(s: &str) -> String {
    escape(s, true)
}

/// Go `url.PathEscape` 同族:空格 → `%20`。
fn path_escape(s: &str) -> String {
    escape(s, false)
}

fn escape(s: &str, space_plus: bool) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' if space_plus => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 剥掉 Go 风格错误串的前置包装(hanxi `proxyprobe.go:196-208` `shortGoError` 的同族:
/// `探测出网IP失败: Get "https://…": ` 这类包装只是把同一件事重复一遍)。
/// 本家的错误由 `net.rs` 直接生成,不带 `Get "url":` 前缀;这里仍做**防御性剥壳**,
/// 免得装配根换实现后屏上出现三行套一行的原文。
pub fn short_error(msg: &str) -> String {
    let mut s = msg.trim_start();
    if let Some(rest) = s.strip_prefix("探测出网IP失败:") {
        s = rest.trim_start();
    }
    for verb in ["Get ", "Head ", "Post "] {
        if s.starts_with(verb) {
            if let Some(idx) = s.find("\": ") {
                s = &s[idx + 3..];
            }
            break;
        }
    }
    s.to_string()
}

/// 截断到 `n` 个字符(屏上摘录用,不进日志)。
pub fn clip_text(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…');
    }
    out
}

fn shape(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(source: &str, ip: Option<&str>) -> EgressRow {
        EgressRow {
            source: source.to_string(),
            ip: ip.map(|s| s.to_string()),
            error: ip.map_or_else(|| Some("超时".to_string()), |_| None),
            latency_ms: 1,
        }
    }

    #[test]
    fn mode_beats_first_respondent() {
        // 一源少数派先回:结论取众数,不取首个成功源。
        let rows = vec![
            row("ifconfig.me", Some("117.157.0.1")),
            row("icanhazip.com", Some("36.142.0.9")),
            row("ip.3322.net", Some("36.142.0.9")),
        ];
        let (ip, src, agree, answered) = pick_mode(&rows);
        assert_eq!(ip.as_deref(), Some("36.142.0.9"));
        assert_eq!(src.as_deref(), Some("icanhazip.com"));
        assert_eq!((agree, answered), (2, 3));
    }

    #[test]
    fn timeout_is_clamped_both_ways() {
        assert_eq!(effective_timeout_ms(0), 5_000);
        assert_eq!(effective_timeout_ms(-1), 5_000);
        assert_eq!(effective_timeout_ms(1), 500);
        assert_eq!(effective_timeout_ms(99_999), 30_000);
        assert_eq!(effective_timeout_ms(8_000), 8_000);
    }

    #[test]
    fn credentials_never_survive_into_text() {
        let leaked = r#"代理地址格式无效: socks5://user:s3cr@3t!@127.0.0.1:1080: parse "socks5://user:s3cr@3t!@h""#;
        let clean = redact(leaked, Some("s3cr@3t!"));
        assert!(!clean.contains("s3cr@3t!"), "凭据必须抹净:{clean}");
        // 编码形态同样抹(hanxi proxyprobe.go:294-304 的三形态同判:原文、query、path)。
        assert!(
            !redact("fail at s3cr%403t%21", Some("s3cr@3t!")).contains("%40"),
            "query 形态也要抹"
        );
        assert!(
            !redact("fail at s3cr%403t%21", Some("s3cr@3t!")).contains("s3cr"),
            "编码形态漏网"
        );
    }

    #[test]
    fn form_errors_are_named_by_shape() {
        let bad = serde_json::json!({ "kind": "socks5", "host": "127.0.0.1:7890", "port": 1 });
        assert!(parse_dial(&bad).is_err());
        let url_in_host =
            serde_json::json!({ "kind": "socks5", "host": "socks5://a@b", "port": 1 });
        assert!(parse_dial(&url_in_host).is_err());
        let no_proto = serde_json::json!({ "host": "127.0.0.1", "port": 7890 });
        assert_eq!(parse_dial(&no_proto).unwrap_err(), "请选择代理协议");
        let only_user =
            serde_json::json!({ "kind": "http", "host": "127.0.0.1", "port": 8080, "user": "u" });
        assert!(parse_dial(&only_user).is_err());
        let ok = serde_json::json!({ "kind": "socks5", "host": "127.0.0.1", "port": 7890 });
        assert_eq!(
            parse_dial(&ok).unwrap().canonical(),
            "socks5://127.0.0.1:7890"
        );
    }
}
