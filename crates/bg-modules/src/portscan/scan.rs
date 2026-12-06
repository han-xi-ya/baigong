//! 端口扫描的**编排核心**:有界并发 + 可取消 + 单账进度 + 四态归位。
//!
//! # 五条硬口径在本文件的落点
//! 1. **主动出网 ⇒ 过闸**:闸不在这里(在 `mod.rs::scan_run` 第一行 `capswitch::check`),
//!    本层只在"已放行、已过红线"之后跑;
//! 2. **范围红线**:同上(`redline::check_redline`),`run` 收到的 target 已是被放行的单地址;
//! 3. **四态不互混**:[`Connect`] 四个变体各归各档(`facts::ST_*`),失败分类在探测件里按
//!    `ErrorKind` 做完(`net.rs`),这里绝不写 `Err(_) => closed` 那种折叠 ——
//!    判据 `dial_error_never_collapses_into_closed`;
//! 4. **banner/协议核验不许谎报**:[`classify_bytes`]/[`parse_http`] 是纯函数,只吃字节样本;
//!    匹配上模式才升格为"识别",否则一律挂 [`facts::PROTOCOL_UNDETERMINED_SAYS`] ——
//!    判据 `unmatched_bytes_never_claim_a_service`、`half_read_page_is_marked_not_silently_empty`;
//! 5. **有界并发 + 可取消 + 零残留**:worker 池 = `min(MAX_CONCURRENCY, 端口数)`(30,
//!    出处与偏离见 `facts::MAX_CONCURRENCY`),每 worker 领活之前查 `bg_artifact::Cancel`,
//!    线程全部 join 才返回(零残留),终态 `cancelled` 的回执说"不完整"绝不说"完成"。
//!
//! 探测件本身住 [`crate::portscan::net`](只用 `std::net`,D66 口径),经 [`PortProbe`] 接缝进来:
//! 判据吃**假探针 + 固定字节样本**构造各态,`cargo test` 永不真扫网络(任务书红线)。

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bg_artifact::Cancel;

use super::facts;
use super::ports;

// ───────────────────────────── 接缝与档位 ─────────────────────────────

/// 一次 TCP 连接尝试的下场。**四态就是这四个变体**,少一个或折一个都是谎报。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connect {
    /// 连接建立成功 ⇒ [`facts::ST_OPEN`]。
    Open { latency_ms: u64 },
    /// 对端回 RST(`ConnectionRefused`)⇒ [`facts::ST_CLOSED`]:这是**结论**,不是"没测出来"。
    Refused,
    /// 超时窗口内既没建立也没被拒 ⇒ [`facts::ST_NO_ANSWER`]。
    TimedOut,
    /// 其余一切失败(不可达/路由坏/套接字坏/权限)⇒ [`facts::ST_INDETERMINATE`],带原话。
    /// 旧仓把这一路也写成 `closed`(hanxi `scanner.go:421-427`),本家刻意分家。
    Indeterminate(String),
}

impl Connect {
    pub fn status(&self) -> &'static str {
        match self {
            Connect::Open { .. } => facts::ST_OPEN,
            Connect::Refused => facts::ST_CLOSED,
            Connect::TimedOut => facts::ST_NO_ANSWER,
            Connect::Indeterminate(_) => facts::ST_INDETERMINATE,
        }
    }
}

/// 协议核验(hanxi `lightweightProbe` 的对应物)拿回来的**原始材料**。
/// 解读全在本文件的纯函数里做,好让判据吃固定字节样本(零网络)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceProbe {
    /// 连上后读到的首轮字节(被动 banner;6379 那一发由探测件先写 `PING\r\n`,
    /// 出处 hanxi `scanner.go:464-467`)。**只在探测件认为这一发已足够**时出现
    /// (即 `classify_bytes` 已能定性,或按旧仓分支不再走 HTTP 那一步)。
    Bytes(Vec<u8>),
    /// 明文档:banner 阶段没定性 ⇒ 探测件又发了一发**明文 HTTP 请求**
    /// (`GET / HTTP/1.1`,不必引 HTTP 客户端库,D66;旧仓同一分支 hanxi `scanner.go:500-541`)。
    /// `banner` = 前一阶段读到的原始字节(可能为空);`response` = GET 的响应字节;
    /// `read_error` = 读到一半断了(连接重置 / 单行过长 / 主动截断),原话;
    /// `truncated` = 撞到 [`facts::HTTP_BODY_LIMIT`] 上限(旧仓同款,hanxi `scanner.go:535`)。
    /// **定性与否一律由本文件的纯函数判**,探测件用 `classify_bytes` 只为省掉一次多余的 GET。
    Http {
        banner: Vec<u8>,
        response: Vec<u8>,
        read_error: Option<String>,
        truncated: bool,
    },
    /// 核验这一步做不成(再次连接失败、权限、目标坏了)⇒ "协议判不了",带原话。
    Failed(String),
}

/// 一次代理体检的输入(已在 `proxy.rs` 里解析校验过的形态)。
#[derive(Debug, Clone)]
pub struct ProxyDial {
    /// `socks5` / `http`(本家不承诺 https 与 tls:无 TLS 栈,D66)。
    pub kind: &'static str,
    /// 剥凭据规范形(屏上与日志唯一可见形,同 hanxi `netx/proxydial.go:62-64` Canonical)。
    pub canonical: String,
    pub host: String,
    pub port: u16,
    /// 凭据只用于这一次拨号:不落盘、不回显、不进结果(hanxi `proxyprobe.go:44-46`)。
    pub user: Option<String>,
    pub pass: Option<String>,
}

/// 探测缝:三件事 —— 连一下、看协议、经代理问出口。
/// 生产实现 = `net::StdProbe`(方言层内建,只用 `std::net`);判据注入假件。
pub trait PortProbe: Send + Sync {
    /// 单端口 TCP 连接探测(hanxi `scanner.go:411-445` 的第一发)。
    fn connect(&self, ip: Ipv4Addr, port: u16, timeout: Duration, cancel: &Cancel) -> Connect;
    /// deepDetect 的协议核验(hanxi `scanner.go:452-578`:再拨一次、必要时写探测字节)。
    fn probe_service(
        &self,
        ip: Ipv4Addr,
        port: u16,
        timeout: Duration,
        cancel: &Cancel,
    ) -> ServiceProbe;
    /// 代理连通性 + 出口核验(hanxi `proxyprobe.go:91-135` `CheckProxy`)。
    fn proxy_check(&self, dial: &ProxyDial, timeout: Duration, cancel: &Cancel) -> ProxyOutcome;
}

/// 一轮扫描的终态(进度三数 + 四态计数 + 开放端口表**同一份账**)。
#[derive(Debug, Clone)]
pub struct ScanReport {
    /// `complete` / `cancelled`(见 `facts::STATUS_KEYS`)。
    pub status: &'static str,
    pub total: usize,
    /// 实际起的 worker 数(= `min(端口数, 并发档, MAX_CONCURRENCY)`;屏上"并发"一格的单源)。
    pub workers: usize,
    pub scanned: usize,
    /// 四态计数:`open` 恒等于 `rows.len()`(同一份账,判据钉死)。
    pub open: usize,
    pub closed: usize,
    pub no_answer: usize,
    pub indeterminate: usize,
    /// 开放端口行(hanxi `models.go:51` `OpenPorts` 同形;其余三态只进计数,不占载荷)。
    pub rows: Vec<PortRow>,
    pub duration_ms: u64,
}

impl ScanReport {
    /// 回执话术总闸:取消档**结构上不可能**出现"完成"二字(判据
    /// `cancelled_report_never_says_complete`);完成档把四态一次报全。
    pub fn says(&self, target: &str) -> String {
        if self.status == "cancelled" {
            format!(
                "已取消:扫到 {} 条开放端口(不完整,已探 {}/{} 个端口)",
                self.open, self.scanned, self.total
            )
        } else {
            format!(
                "扫描完成:{target} 探测 {} 个端口,开放 {} 个(关着 {} / 没答 {} / 判不了 {})",
                self.total, self.open, self.closed, self.no_answer, self.indeterminate
            )
        }
    }
}

/// 服务名这一格的**来历**(话术用;判据 `inference_is_named_as_inference` 钉
/// "按端口号推断不许写成识别")。
pub const BASIS_DETECTED: &str = "detected";
pub const BASIS_INFERRED: &str = "inferred";
pub const BASIS_UNKNOWN: &str = "unknown";

/// 一条开放端口行(对外字段表 = `facts::PORT_FIELDS`)。
#[derive(Debug, Clone)]
pub struct PortRow {
    pub port: u16,
    /// 恒为 `facts::ST_OPEN`(其余三态只进计数,见 `ScanReport::rows` 的注)。
    pub status: &'static str,
    /// 服务名:识别结论或端口推断;`None` = 表里没有且模式没匹配上。
    pub service: Option<String>,
    /// 上面那格的来历:`detected` / `inferred` / `unknown`。
    pub service_basis: &'static str,
    /// 抓到的特征文本(Server / 标题 / banner);识别不出来时是摘录。
    pub banner: Option<String>,
    /// 每行一句人话(硬口径 4 的落点:识别到什么说什么)。
    pub says: String,
    /// `fingerprint` 保留位:现行链路恒空串(hanxi `models.go:29` 原注逐字
    /// 「wire 兼容保留位:现行探测链不填充(恒空)」)。
    pub fingerprint: String,
    pub latency_ms: u64,
}

// ───────────────────────────── 协议特征的纯函数解读 ─────────────────────────────

/// banner 摘录上限(不可打印字节一律不搬进话术面)。
const PREVIEW_LIMIT: usize = 80;

/// 被动 banner 的协议模式(hanxi `scanner.go:479-494`,逐条见 `facts::FINGERPRINT_ORIGINS`)。
/// 返回 `(服务名, 特征文本)`;匹配不上 ⇒ `None`(**不许**拿部分匹配冒充确定识别)。
pub fn classify_bytes(raw: &[u8]) -> Option<(&'static str, String)> {
    if raw.is_empty() {
        return None;
    }
    let greeting = String::from_utf8_lossy(raw).trim().to_string();
    if greeting.is_empty() {
        return None;
    }
    if greeting.starts_with("SSH-") {
        return Some(("ssh", greeting));
    }
    if greeting.starts_with("+PONG") || greeting.contains("NOAUTH") || greeting.contains("-ERR") {
        return Some(("redis", "Redis Server".into()));
    }
    if greeting.starts_with("220") {
        let name = if greeting.to_lowercase().contains("ftp") {
            "ftp"
        } else {
            "smtp"
        };
        return Some((name, greeting));
    }
    if raw.len() > 5 && (contains_ascii(raw, b"mysql") || contains_ascii(raw, b"MariaDB")) {
        return Some(("mysql", "MySQL / MariaDB".into()));
    }
    None
}

fn contains_ascii(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

/// 明文 HTTP 响应的解读结果(只认**已经完整在场**的事实,缺一格就不填)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpTalk {
    /// 状态码;首行有 `HTTP/x.y` 但状态位坏掉时记 0(话术说"无版本号",不猜)。
    pub status: u16,
    pub server: Option<String>,
    pub title: Option<String>,
}

/// 解析 HTTP 响应:首行必须以 `HTTP/` 起,否则整体判 `None`(不是 HTTP 形状 ⇒ "协议判不了")。
/// 头部逐行抠 `Server:`;`<title>` 在**整段文本**里找且要求闭合(同 hanxi `scanner.go:189`
/// 那条正则的语义:半截标题不算有标题)。
pub fn parse_http(bytes: &[u8]) -> Option<HttpTalk> {
    let text = String::from_utf8_lossy(bytes).to_string();
    let (head, _body) = split_headers(&text);
    let mut lines = head.lines();
    let first = lines.next()?.trim_end();
    if !first.starts_with("HTTP/") {
        return None;
    }
    let code = first
        .split(' ')
        .nth(1)
        .and_then(|c| c.trim().parse::<u16>().ok())
        .unwrap_or(0);
    let mut server = None;
    for line in lines {
        let line = line.trim_end();
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("server") && server.is_none() {
                let v = v.trim();
                if !v.is_empty() {
                    server = Some(v.to_string());
                }
            }
        }
    }
    let title = find_title(&text);
    Some(HttpTalk {
        status: code,
        server,
        title,
    })
}

/// 头部段与正文段的分界:第一个空行(`\r\n\r\n` 或 `\n\n`)之前是头部;
/// 整个样本没有空行(响应断在头部里)时全部按头部处理,正文段为空。
fn split_headers(text: &str) -> (&str, &str) {
    if let Some(idx) = text.find("\r\n\r\n") {
        return (&text[..idx], &text[idx + 4..]);
    }
    if let Some(idx) = text.find("\n\n") {
        return (&text[..idx], &text[idx + 2..]);
    }
    (text, "")
}

/// `<title>…</title>` 抠取:大小写不敏感、**要求闭合**(hanxi `scanner.go:189` 同语义)。
fn find_title(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let start = lower.find("<title>")? + "<title>".len();
    let end = lower[start..].find("</title>")?;
    let title = text[start..start + end].trim().to_string();
    if title.is_empty() {
        None
    } else {
        Some(title)
    }
}

/// 该端口按旧仓口径属"加密档"(hanxi `scanner.go:515` `isTLS := port==443 || port==8443`)。
/// 本家无 TLS 栈(D66)⇒ 这类端口的失败话术要点名"加密服务判不了",而不是泛泛一句。
pub fn is_tls_port(port: u16) -> bool {
    port == 443 || port == 8443
}

/// 一行开放端口的完整定档(服务名 + 来历 + 特征 + 人话)。**唯一**产出 [`PortRow`] 的地方:
/// 判据直接喂字节样本就能测完四套话术,不必起任何连接。
/// `talk = None` 表示没做协议核验(`deepDetect` 关)。
pub fn row_for(port: u16, latency_ms: u64, talk: Option<&ServiceProbe>) -> PortRow {
    let inferred = ports::known_service(port).map(|s| s.to_string());
    let basis_of = |svc: &Option<String>| match svc {
        Some(_) => BASIS_INFERRED,
        None => BASIS_UNKNOWN,
    };
    let (service, basis, banner, says) = match talk {
        None => {
            let says = match &inferred {
                Some(name) => format!("端口开放;服务名 {name} 按端口号推断(未做协议核验)"),
                None => format!(
                    "端口开放;{}(未做协议核验)",
                    facts::PROTOCOL_UNDETERMINED_SAYS
                ),
            };
            (inferred.clone(), basis_of(&inferred), None, says)
        }
        Some(ServiceProbe::Failed(why)) => {
            let tail = if is_tls_port(port) {
                format!(" —— {}", facts::TLS_GAP_SAYS)
            } else {
                String::new()
            };
            (
                inferred.clone(),
                basis_of(&inferred),
                None,
                format!(
                    "端口开放;{}:{}{}",
                    facts::PROTOCOL_UNDETERMINED_SAYS,
                    clip(why),
                    tail
                ),
            )
        }
        Some(ServiceProbe::Bytes(raw)) => match classify_bytes(raw) {
            Some((name, banner)) => (
                Some(name.to_string()),
                BASIS_DETECTED,
                Some(banner.clone()),
                format!("端口开放;识别为 {name}(特征:{banner})"),
            ),
            None => {
                let pv = preview(raw);
                let tail = if pv.is_empty() {
                    "对端未吐字节".to_string()
                } else {
                    format!("对端字节未匹配任何协议模式,摘录:{pv}")
                };
                let tls = tls_note(port);
                (
                    inferred.clone(),
                    basis_of(&inferred),
                    (!pv.is_empty()).then_some(pv),
                    format!(
                        "端口开放;{} —— {tail}{tls}",
                        facts::PROTOCOL_UNDETERMINED_SAYS
                    ),
                )
            }
        },
        Some(ServiceProbe::Http {
            banner: first,
            response,
            read_error,
            truncated,
        }) => match parse_http(response) {
            Some(talk) => {
                let mut parts: Vec<String> = Vec::new();
                if let Some(srv) = &talk.server {
                    parts.push(srv.clone());
                }
                if let Some(t) = &talk.title {
                    parts.push(format!("Title: {t}"));
                }
                let mut banner = parts.join(" | ");
                let says = if talk.status == 0 {
                    "端口开放;识别为 http(状态行无版本号)".to_string()
                } else {
                    format!("端口开放;识别为 http(状态 {})", talk.status)
                };
                // 只在"标题没拿到 + 读取确实出错"时标注(hanxi `scanner.go:563-573` 同判,
                // 那两条理由照搬:标题已闭合说明关键事实读全了,再挂"中断"只是噪音;
                // 真正要分辨的是"这站点真没标题"还是"我没读完")。
                if let Some(err) = read_error {
                    if talk.title.is_none() {
                        let marker = format!("响应未完整读取: {}", clip(err));
                        if banner.is_empty() {
                            banner = marker;
                        } else {
                            banner.push_str(" | ");
                            banner.push_str(&marker);
                        }
                    }
                }
                if *truncated && banner.is_empty() {
                    banner = format!("(正文超过 {} 字节上限已截断)", facts::HTTP_BODY_LIMIT);
                }
                (
                    Some("http".to_string()),
                    BASIS_DETECTED,
                    (!banner.is_empty()).then_some(banner),
                    says,
                )
            }
            None => {
                // GET 不成形:先回看 banner 阶段的字节(旧仓也是先 banner 后 HTTP 的分支序,
                // hanxi scanner.go:461-541);两处都没能定性才说"协议判不了"。
                match classify_bytes(first).or_else(|| classify_bytes(response)) {
                    Some((name, feat)) => (
                        Some(name.to_string()),
                        BASIS_DETECTED,
                        Some(feat.clone()),
                        format!("端口开放;识别为 {name}(特征:{feat};HTTP 请求无响应)"),
                    ),
                    None => {
                        let pv = if first.is_empty() {
                            preview(response)
                        } else {
                            preview(first)
                        };
                        let tail = if pv.is_empty() {
                            "对端未吐可判定的字节".to_string()
                        } else {
                            format!("响应不是 HTTP 形状,摘录:{pv}")
                        };
                        let tls = tls_note(port);
                        (
                            inferred.clone(),
                            basis_of(&inferred),
                            (!pv.is_empty()).then_some(pv),
                            format!(
                                "端口开放;{} —— {tail}{tls}",
                                facts::PROTOCOL_UNDETERMINED_SAYS
                            ),
                        )
                    }
                }
            }
        },
    };
    PortRow {
        port,
        status: facts::ST_OPEN,
        service,
        service_basis: basis,
        banner,
        says,
        fingerprint: String::new(),
        latency_ms,
    }
}

fn tls_note(port: u16) -> String {
    if is_tls_port(port) {
        format!("({})", facts::TLS_GAP_SAYS)
    } else {
        String::new()
    }
}

fn clip(s: &str) -> String {
    let mut out: String = s.chars().take(PREVIEW_LIMIT).collect();
    if s.chars().count() > PREVIEW_LIMIT {
        out.push('…');
    }
    out
}

/// 不可打印字节一律不进话术面(截断 + 点号替换)。
fn preview(raw: &[u8]) -> String {
    let mut out = String::new();
    for b in raw.iter().take(PREVIEW_LIMIT) {
        match b {
            0x20..=0x7e => out.push(*b as char),
            b'\n' | b'\r' | b'\t' => out.push(' '),
            _ => out.push('.'),
        }
    }
    if raw.len() > PREVIEW_LIMIT {
        out.push('…');
    }
    out
}

// ───────────────────────────── 一轮扫描 ─────────────────────────────

/// 跑一轮扫描(阻塞式;生产路径由装配根 `spawn_blocking` 裹,判据直调)。
///
/// `ports` 已由 `ports::parse_port_expr` 去重升序并过规模;`mod.rs::scan_run` 已过闸与红线。
/// 本函数只管四件事:**并发 ≤ 上限、取消即停、进度同账、四态归位**。
pub fn run(
    probe: Arc<dyn PortProbe>,
    target: Ipv4Addr,
    ports: Vec<u16>,
    opts: &Opts,
    cancel: &Cancel,
) -> ScanReport {
    let total = ports.len();
    let workers = total
        .min(opts.concurrency.max(1))
        .clamp(1, facts::MAX_CONCURRENCY);
    let started = Instant::now();
    let shared = Arc::new(Shared {
        probe,
        target,
        ports,
        opts: *opts,
        next: AtomicUsize::new(0),
        scanned: AtomicUsize::new(0),
        closed: AtomicUsize::new(0),
        no_answer: AtomicUsize::new(0),
        indeterminate: AtomicUsize::new(0),
        rows: Mutex::new(Vec::new()),
        cancel: cancel.clone(),
    });

    let mut handles = Vec::with_capacity(workers);
    for _ in 0..workers {
        let s = Arc::clone(&shared);
        handles.push(thread::spawn(move || worker(s)));
    }
    // 零残留:全部 join 才返回(没有探测线程能活到回执之后)。
    for h in handles {
        let _ = h.join();
    }

    let mut rows = shared
        .rows
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    rows.sort_unstable_by_key(|r| r.port);
    let scanned = shared.scanned.load(Ordering::Relaxed);
    // 同一份账:open 直接取结果表长度(每条开放行都是"连接成功"时才 push 的),
    // 其余三档各自计数 ⇒ 四档之和恒等于 scanned(判据 `four_state_tallies_sum_to_scanned`)。
    ScanReport {
        status: if cancel.is_cancelled() {
            "cancelled"
        } else {
            "complete"
        },
        total,
        workers,
        scanned,
        open: rows.len(),
        closed: shared.closed.load(Ordering::Relaxed),
        no_answer: shared.no_answer.load(Ordering::Relaxed),
        indeterminate: shared.indeterminate.load(Ordering::Relaxed),
        rows,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

/// 一轮扫描的调参档(全部有出处,见 `facts` 与 `spec::decl`)。
#[derive(Debug, Clone, Copy)]
pub struct Opts {
    pub timeout: Duration,
    pub rate_limit: Duration,
    pub deep: bool,
    /// 用户要的并发档(已被 `spec::parse_concurrency_arg` 钳到 ≤`facts::MAX_CONCURRENCY`)。
    pub concurrency: usize,
}

/// 一个 worker:领端口 → 探测 → 记账,直到取消 / 无活可领。
fn worker(s: Arc<Shared>) {
    loop {
        // 领活之前先查取消位:命中即停,**不再派发新连接**(硬口径 5 的"取消即收手")。
        if s.cancel.is_cancelled() {
            return;
        }
        let idx = s.next.fetch_add(1, Ordering::Relaxed);
        if idx >= s.ports.len() {
            return;
        }
        let port = s.ports[idx];
        let connect = s.probe.connect(s.target, port, s.opts.timeout, &s.cancel);
        match &connect {
            Connect::Open { latency_ms } => {
                let talk = if s.opts.deep && !s.cancel.is_cancelled() {
                    Some(
                        s.probe
                            .probe_service(s.target, port, s.opts.timeout, &s.cancel),
                    )
                } else {
                    None
                };
                let row = row_for(port, *latency_ms, talk.as_ref());
                s.rows.lock().unwrap_or_else(|e| e.into_inner()).push(row);
                s.scanned.fetch_add(1, Ordering::Relaxed);
            }
            Connect::Refused => {
                s.closed.fetch_add(1, Ordering::Relaxed);
                s.scanned.fetch_add(1, Ordering::Relaxed);
            }
            Connect::TimedOut => {
                s.no_answer.fetch_add(1, Ordering::Relaxed);
                s.scanned.fetch_add(1, Ordering::Relaxed);
            }
            Connect::Indeterminate(_) => {
                s.indeterminate.fetch_add(1, Ordering::Relaxed);
                s.scanned.fetch_add(1, Ordering::Relaxed);
            }
        }

        // 发包节流(hanxi scanner.go:341-343 的每端口微延迟):走可打断的 Cancel::pause,
        // 取消中途不会睡满。
        if !s.opts.rate_limit.is_zero() && s.cancel.pause(s.opts.rate_limit).is_err() {
            return;
        }
    }
}

struct Shared {
    probe: Arc<dyn PortProbe>,
    target: Ipv4Addr,
    ports: Vec<u16>,
    opts: Opts,
    next: AtomicUsize,
    scanned: AtomicUsize,
    closed: AtomicUsize,
    no_answer: AtomicUsize,
    indeterminate: AtomicUsize,
    rows: Mutex<Vec<PortRow>>,
    cancel: Cancel,
}

// ───────────────────────────── 代理体检的结果形状 ─────────────────────────────

/// 一个出口端点的独立结果(hanxi `proxyprobe.go:77-82` `EgressProbe{source;ip;error;latencyMs}`,
/// 逐条全部显示、不只给判通那一发:原注 :70-73「并排显示才看得出真相」)。
#[derive(Debug, Clone)]
pub struct EgressRow {
    pub source: String,
    pub ip: Option<String>,
    pub error: Option<String>,
    pub latency_ms: u64,
}

/// 一次代理体检的终态。判通口径逐字取 hanxi `proxyprobe.go:3-14`:
/// **「能经这条代理拿到公网出口 IP,才算通」** —— 握手成功但没拿到出口 IP ⇒ `ok = false`
/// (D53:239「代理拨号不许退化成"能连上就算通"」的兑现点)。
#[derive(Debug, Clone)]
pub struct ProxyOutcome {
    /// 剥凭据规范形。
    pub addr: String,
    pub ok: bool,
    /// 出口 IP:取**众数**不取首个成功源(hanxi `proxyprobe.go:143-165`,理由逐字登记在
    /// `proxy::PICK_MODE_NOTE`)。
    pub egress_ip: Option<String>,
    pub egress_source: Option<String>,
    /// 与众数同值的源数 / 成功取到 IP 的源数(3/4 与 4/4 可信度不同,分歧本身是信息,
    /// hanxi `proxyprobe.go:64-65`)。
    pub agree: usize,
    pub answered: usize,
    pub rows: Vec<EgressRow>,
    pub latency_ms: u64,
    /// 不通时的原因明细(凭据已按 hanxi `proxyprobe.go:294-304` 三种形态抹净)。
    pub error: Option<String>,
}

impl ProxyOutcome {
    /// 人话(硬口径 4:不许把"能连上"演成"代理是好的";也不许拿单一源的落点当结论)。
    pub fn says(&self) -> String {
        if self.ok {
            let ip = self.egress_ip.clone().unwrap_or_default();
            if self.answered > 1 && self.agree == self.answered {
                format!(
                    "经这条代理拿到出口 IP {ip}(全体 {} 个源一致)",
                    self.rows.len()
                )
            } else {
                format!(
                    "经这条代理拿到出口 IP {ip}(一致度 {}/{},各源落点线路可能不同,详见逐条)",
                    self.agree, self.answered
                )
            }
        } else {
            format!(
                "判为不通:没有经这条代理拿到出口 IP —— {}",
                self.error.as_deref().unwrap_or("各源都没给出可用 IP")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_patterns_match_only_whole_patterns() {
        assert_eq!(
            classify_bytes(b"SSH-2.0-OpenSSH_for_Windows_8.9").map(|(s, _)| s),
            Some("ssh")
        );
        assert_eq!(classify_bytes(b"+PONG\r\n").map(|(s, _)| s), Some("redis"));
        assert_eq!(
            classify_bytes(b"-NOAUTH Authentication required.").map(|(s, _)| s),
            Some("redis")
        );
        assert_eq!(
            classify_bytes(b"220 (vsFTPd 3.0.5)\r\n").map(|(s, _)| s),
            Some("ftp")
        );
        assert_eq!(
            classify_bytes(b"220 mail.example.com ESMTP").map(|(s, _)| s),
            Some("smtp")
        );
        // 部分匹配冒充:22 端口上抓到一句含 "ssh" 字样但不以 SSH- 起 —— 不许认成 ssh。
        assert!(classify_bytes(b"welcome to ssh box").is_none());
        assert!(classify_bytes(b"").is_none());
    }

    #[test]
    fn http_needs_status_line_and_closed_title() {
        let talk = parse_http(
            b"HTTP/1.1 200 OK\r\nServer: nginx/1.24.0\r\n\r\n<html><title>Hi</title></html>",
        )
        .expect("合法 HTTP 响应");
        assert_eq!(talk.status, 200);
        assert_eq!(talk.server.as_deref(), Some("nginx/1.24.0"));
        assert_eq!(talk.title.as_deref(), Some("Hi"));
        // 半截标题不算有标题(与 hanxi scanner.go:189 那条要求闭合的正则同语义)。
        let half = parse_http(b"HTTP/1.1 200 OK\r\n\r\n<html><title>Trunc").expect("仍可解析");
        assert_eq!(half.title, None);
        // 不是 HTTP 形状 ⇒ None,由调用方回落 banner 档并说"协议判不了"。
        assert!(parse_http(b"garbage-not-http").is_none());
    }
}
