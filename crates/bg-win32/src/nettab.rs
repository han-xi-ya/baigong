//! 端口占用者查询面(DECISIONS D57a 第②档)—— iphlpapi 扩展连接表 + kernel32 进程信息,
//! **纯只读:本文件不存在任何结束进程的路径**。
//!
//! # 路线裁决(为什么不是 PowerShell)
//! 任务书把 A 路(旧仓 PowerShell)标为"可逐字对照"的首选,当场取证推翻了这个前提:
//! hanxi `internal/modules/portkill/service.go:310` 的 `exec.Command("powershell", …)`
//! 在 **KillProcessElevated** 里 —— `Start-Process -Verb RunAs` 的提权查杀通道(执行档,
//! 第④档的事);旧仓的**查询取数一行 PowerShell 都不用**,`QueryPort`(`:62-147`)走的是
//! `platform.Port().TCPTable/UDPTable` 四路表源,其 Windows 实现
//! (`internal/platform/windows/port.go:16-29`)直调 `GetExtendedTcpTable/GetExtendedUdpTable`。
//! 即:**iphlpapi 才是"照旧仓"的那条路**;复用逻辑反过来指向本路线(与旧仓同一批 API、
//! 同一份判据形状)。子进程冷启 ~1s(`apppackage.rs` 头注「冷启纪律」)在此是白付的钱。
//! 手写 `extern "system"` + `#[link(name = "iphlpapi")]` 与 [`crate::terminate`] /
//! [`crate::process`] 的裸 FFI 同形制:**Cargo.toml 零改动、`windows` crate 零新增 feature**。
//!
//! # 两层分离(任务书硬纪律)
//! - **解析层(纯函数,跨平台)**:[`parse_tcp_v4`] / [`parse_tcp_v6`] / [`parse_udp_v4`] /
//!   [`parse_udp_v6`] / [`decode_port`] / [`verdict`] / [`OwnerTier::says`] ——
//!   字节缓冲与分类进、行与三态事实出,表驱动判据全在 `tests/nettab.rs`,零系统调用;
//! - **取数层(仅 Windows 有实体)**:[`query_port`] —— 探大小→取全表→四路汇总→挂属主。
//!
//! # 两种事实不许合并(照 hanxi `service.go:75-82` 审查批次 A6 的口径)
//! 四路全成功且零命中 = [`Outcome::Vacant`](确证没人占用);部分路失败 = [`Outcome::Partial`]
//! (清单是尽力结果,**空清单也不许说"没人占用"**);四路全失败 = [`NettabError::Unreadable`]
//! (查不到 ≠ 没人占用)。hanxi 的"探测失败曾吞成空表"教训(`port.go:42-44` 审查修复 A2)
//! 同步继承:探测错误码非 0 一律上抛,绝不伪装成"系统无连接"。
//!
//! # 与旧仓的两处**有意**分歧(逐条在判据里钉死)
//! 1. **截断档不再静默丢行**:hanxi `port.go:143-146` 对"表头声明 N 条、缓冲只装得下 M<N 条"
//!    走 `break`——缺的行无声消失(少报占用=假"没人用")。百工判 [`ParseError::Truncated`] 报错。
//! 2. **名字多一档回收**:hanxi `process.go:81-92` 的 Name 只在拿到完整路径后才填
//!    (`filepath.Base(ExePath)`),路径被拒 ⇒ 名字也空。百工在 [`OwnerTier::Denied`] 档用
//!    Toolhelp 快照(`process::snapshot_rows`,`szExeFile` 对非自有进程同样可读)回填**基名**,
//!    屏上说清"名字有、路径与启动时刻要提权"——非管理员的部分字段缺失档因此可判别。
//!
//! # 隐私与日志纪律
//! [`Owner::image_path`] 是机器信息:**本模块零日志**(无 tracing/log 调用、无落盘),
//! 给回看/日志的唯一投影是 [`Occupant::safe_log_line`] —— 端口/协议/状态/pid/基名,
//! 完整路径不进(hanxi `service.go:349-356` 的 recordQuery 把 ExePath 写进统一历史,
//! 百工查询档推翻该留档形制;判据见 `tests/nettab.rs::safe_log_line_carries_no_image_path`)。

use std::fmt;
use std::time::SystemTime;

// ---------------------------------------------------------------------------
// 常量与身份(逐项对 hanxi `internal/platform/windows/port.go:12-29`)
// ---------------------------------------------------------------------------

/// TCP 表类 = `TCP_TABLE_OWNER_PID_ALL`(hanxi `port.go:23`:含全状态的属主表,
/// 与 `netstat -ano` 的 PID 列同源)。
pub const TCP_TABLE_OWNER_PID_ALL: u32 = 5;
/// UDP 表类 = `UDP_TABLE_OWNER_PID`(hanxi `port.go:24`)。
pub const UDP_TABLE_OWNER_PID: u32 = 1;
/// `AF_INET`。
pub const AF_INET: u32 = 2;
/// `AF_INET6`。
pub const AF_INET6: u32 = 23;
/// `ERROR_INSUFFICIENT_BUFFER`(winerror.h 122;hanxi `port.go:27` 同值同注:
/// 探表与取表之间连接表膨胀时 API 的唯一回码,并把所需大小写回 size)。
pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
/// `ERROR_ACCESS_DENIED`(5)。属主档位判据,hanxi `process.go:55-70` 同一区分点。
pub const ERROR_ACCESS_DENIED: u32 = 5;
/// 二次取表重试上限(hanxi `port.go:29` `extendedTableMaxFetch = 4`):
/// 高压 churn 封顶防活锁,**到顶如实报错,绝不静默降级成空表**。
pub const MAX_FETCH_RETRY: u32 = 4;
/// 表头 = `DWORD numEntries`(小端)。
const HEADER: usize = 4;
/// `MIB_TCPROW_OWNER_PID` 行宽(state/localAddr/localPort/remoteAddr/remotePort/pid 各 u32)。
pub const TCP_V4_ROW: usize = 24;
/// `MIB_TCP6ROW_OWNER_PID` 行宽(localAddr[16]/scope/localPort/remoteAddr[16]/scope/remotePort/state/pid)。
pub const TCP_V6_ROW: usize = 56;
/// `MIB_UDPROW_OWNER_PID` 行宽(localAddr/localPort/pid)。
pub const UDP_V4_ROW: usize = 12;
/// `MIB_UDP6ROW_OWNER_PID` 行宽(localAddr[16]/scope/localPort/pid)。
pub const UDP_V6_ROW: usize = 28;

/// 协议轴(hanxi `PortOccupant.Protocol` 只有 "TCP"|"UDP" 两值,`service.go:23-33`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proto {
    Tcp,
    Udp,
}

impl Proto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Proto::Tcp => "TCP",
            Proto::Udp => "UDP",
        }
    }
}

/// 地址族轴。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    pub const fn as_str(self) -> &'static str {
        match self {
            Family::V4 => "IPv4",
            Family::V6 => "IPv6",
        }
    }
    pub const fn af(self) -> u32 {
        match self {
            Family::V4 => AF_INET,
            Family::V6 => AF_INET6,
        }
    }
}

/// 四路表源之一(hanxi `service.go:78-133` 的两循环 × 两协议 = 四条独立成败的路)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    TcpV4,
    TcpV6,
    UdpV4,
    UdpV6,
}

impl Route {
    /// 固定序(hanxi 同序:TCP v4→v6,UDP v4→v6)。
    pub const ALL: [Route; 4] = [Route::TcpV4, Route::TcpV6, Route::UdpV4, Route::UdpV6];

    pub const fn proto(self) -> Proto {
        match self {
            Route::TcpV4 | Route::TcpV6 => Proto::Tcp,
            Route::UdpV4 | Route::UdpV6 => Proto::Udp,
        }
    }
    pub const fn family(self) -> Family {
        match self {
            Route::TcpV4 | Route::UdpV4 => Family::V4,
            Route::TcpV6 | Route::UdpV6 => Family::V6,
        }
    }
    /// 屏上/错误明细里的路名(hanxi `service.go:81` 错误串的 "TCP/%s" 同形)。
    pub const fn label(self) -> &'static str {
        match self {
            Route::TcpV4 => "TCP/IPv4",
            Route::TcpV6 => "TCP/IPv6",
            Route::UdpV4 => "UDP/IPv4",
            Route::UdpV6 => "UDP/IPv6",
        }
    }
    pub const fn api(self) -> &'static str {
        match self {
            Route::TcpV4 | Route::TcpV6 => "GetExtendedTcpTable",
            Route::UdpV4 | Route::UdpV6 => "GetExtendedUdpTable",
        }
    }
    pub const fn table_class(self) -> u32 {
        match self {
            Route::TcpV4 | Route::TcpV6 => TCP_TABLE_OWNER_PID_ALL,
            Route::UdpV4 | Route::UdpV6 => UDP_TABLE_OWNER_PID,
        }
    }
    pub const fn row_bytes(self) -> usize {
        match self {
            Route::TcpV4 => TCP_V4_ROW,
            Route::TcpV6 => TCP_V6_ROW,
            Route::UdpV4 => UDP_V4_ROW,
            Route::UdpV6 => UDP_V6_ROW,
        }
    }
}

// ---------------------------------------------------------------------------
// 状态与纯解码件
// ---------------------------------------------------------------------------

/// TCP 连接状态。码表与线名逐字照 hanxi `port.go:286-311`(`mapTcpState`)+
/// `platform.go:36-48`(常量字面量;注意 SYN_RECEIVED 上线名是 `SYN_RCVD`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpState {
    Closed,
    Listen,
    SynSent,
    SynReceived,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
    DeleteTcb,
    /// 表外码:hanxi default 档(`TCPStateUnknown`),不 panic 也不猜。
    Unknown,
}

impl TcpState {
    pub const fn from_code(code: u32) -> Self {
        match code {
            1 => TcpState::Closed,
            2 => TcpState::Listen,
            3 => TcpState::SynSent,
            4 => TcpState::SynReceived,
            5 => TcpState::Established,
            6 => TcpState::FinWait1,
            7 => TcpState::FinWait2,
            8 => TcpState::CloseWait,
            9 => TcpState::Closing,
            10 => TcpState::LastAck,
            11 => TcpState::TimeWait,
            12 => TcpState::DeleteTcb,
            _ => TcpState::Unknown,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            TcpState::Closed => "CLOSED",
            TcpState::Listen => "LISTEN",
            TcpState::SynSent => "SYN_SENT",
            TcpState::SynReceived => "SYN_RCVD",
            TcpState::Established => "ESTABLISHED",
            TcpState::FinWait1 => "FIN_WAIT_1",
            TcpState::FinWait2 => "FIN_WAIT_2",
            TcpState::CloseWait => "CLOSE_WAIT",
            TcpState::Closing => "CLOSING",
            TcpState::LastAck => "LAST_ACK",
            TcpState::TimeWait => "TIME_WAIT",
            TcpState::DeleteTcb => "DELETE_TCB",
            TcpState::Unknown => "UNKNOWN",
        }
    }
}

/// 端口字段:u32 的低两字节按**网络字节序**存放(hanxi `port.go:282-284` decodePort 原文口径:
/// 取 `byte(raw)`、`byte(raw>>8)` 两字节再按大端读回)。裸位移等价、零分配。
pub const fn decode_port(raw: u32) -> u16 {
    (((raw as u8) as u16) << 8) | ((raw >> 8) as u8) as u16
}

/// IPv4 地址:u32 按小端拆四个字节序拼点分十进制
/// (hanxi `port.go:148` `net.IPv4(b0,b1,b2,b3)` 同形;`0x0100007F` → `127.0.0.1`)。
pub fn format_ipv4(raw: u32) -> String {
    let b = raw.to_le_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

/// IPv6 地址:16 字节 → 标准压缩小写形(与 hanxi `port.go:229` `net.IP(..).String()`
/// 的 RFC 5952 口径一致:最长零段折叠、`::ffff:` 映射形写成点分尾)。
/// 入参非 16 字节 = 调用方越界,按防御口径返回空串占位(解析层切片保证到不了这里)。
pub fn format_ipv6(octets: &[u8]) -> String {
    let Ok(raw) = <[u8; 16]>::try_from(octets) else {
        return String::new();
    };
    std::net::Ipv6Addr::from(raw).to_string()
}

/// `SystemTime` → UNIX 毫秒(取不到的时刻档如实 None,不拿 0 冒充一个时刻)。
/// **执行档补充件**(D57a ④):装配根的适配器拿它把 `Owner::started_at` 定格成
/// 令牌指纹里的 `startedAtMs` —— 时刻跨接缝只以 u64 走,`SystemTime` 不出 bg-win32
/// (口径同 `terminate.rs:1106-1119` 的复核:两侧都有值才比,容差 1000ms)。
pub fn unix_ms(t: SystemTime) -> Option<u64> {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

fn u32_at(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

/// 表头读数。不足 4 字节 = **畸形/截断档**,如实报错——hanxi `port.go:133/168/…` 的
/// `len(buf)<4 → nil,nil` 是把"读坏了"咽成"没有行"(其防御注释自己说明这只是理论形态,
/// 真进来了也是假空表);百工按分歧 1 收紧成错误。
fn read_header(buf: &[u8]) -> Result<u64, ParseError> {
    if buf.len() < HEADER {
        return Err(ParseError::ShortHeader(buf.len()));
    }
    Ok(u32_at(buf, 0) as u64)
}

/// 行区完整性:声明条数 × 行宽必须装得进缓冲(超额 = 截断档,含表头说谎的巨数)。
fn body_of(buf: &[u8], declared: u64, row_bytes: usize) -> Result<&[u8], ParseError> {
    let body = &buf[HEADER..];
    let fit = body.len() / row_bytes;
    if declared > fit as u64 {
        return Err(ParseError::Truncated {
            declared,
            fit,
            row_bytes,
        });
    }
    Ok(body)
}

/// 一条 TCP 行(属主表;`family` 由所在表源给出,行本身不带)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpRow {
    pub local_ip: String,
    pub local_port: u16,
    pub remote_ip: String,
    pub remote_port: u16,
    pub state: TcpState,
    pub pid: u32,
}

/// 一条 UDP 行(UDP 无连接状态,屏上落 "—" —— hanxi `service.go:128` 同值)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpRow {
    pub local_ip: String,
    pub local_port: u16,
    pub pid: u32,
}

/// 解析层失败档(可离线表驱动测,见 `tests/nettab.rs`)。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// 连 4 字节表头都读不出(截断/垃圾输出档)。
    #[error("表缓冲只有 {0} 字节,不足 4 字节表头 —— 这是读坏了,不是没有行")]
    ShortHeader(usize),
    /// 表头声明 N 条,缓冲只装得下 M 条(截断档;hanxi 静默丢行,百工报错 —— 头注分歧 1)。
    #[error("表头声明 {declared} 条,缓冲只装得下 {fit} 条(行宽 {row_bytes}) —— 数据被截断")]
    Truncated {
        declared: u64,
        fit: usize,
        row_bytes: usize,
    },
}

/// 解析 `MIB_TCPTABLE_OWNER_PID`(IPv4)。行区按 [`TCP_V4_ROW`] 步进,字段序照
/// hanxi `port.go:126-165`。
pub fn parse_tcp_v4(buf: &[u8]) -> Result<Vec<TcpRow>, ParseError> {
    let declared = read_header(buf)?;
    let body = body_of(buf, declared, TCP_V4_ROW)?;
    let mut rows = Vec::with_capacity(declared as usize);
    for i in 0..declared as usize {
        let at = i * TCP_V4_ROW;
        rows.push(TcpRow {
            state: TcpState::from_code(u32_at(body, at)),
            local_ip: format_ipv4(u32_at(body, at + 4)),
            local_port: decode_port(u32_at(body, at + 8)),
            remote_ip: format_ipv4(u32_at(body, at + 12)),
            remote_port: decode_port(u32_at(body, at + 16)),
            pid: u32_at(body, at + 20),
        });
    }
    Ok(rows)
}

/// 解析 `MIB_TCP6TABLE_OWNER_PID`(IPv6)。行区字段序照 hanxi `port.go:203-245`。
pub fn parse_tcp_v6(buf: &[u8]) -> Result<Vec<TcpRow>, ParseError> {
    let declared = read_header(buf)?;
    let body = body_of(buf, declared, TCP_V6_ROW)?;
    let mut rows = Vec::with_capacity(declared as usize);
    for i in 0..declared as usize {
        let at = i * TCP_V6_ROW;
        rows.push(TcpRow {
            local_ip: format_ipv6(&body[at..at + 16]),
            local_port: decode_port(u32_at(body, at + 20)),
            remote_ip: format_ipv6(&body[at + 24..at + 40]),
            remote_port: decode_port(u32_at(body, at + 44)),
            state: TcpState::from_code(u32_at(body, at + 48)),
            pid: u32_at(body, at + 52),
        });
    }
    Ok(rows)
}

/// 解析 `MIB_UDPTABLE_OWNER_PID`(IPv4)。hanxi `port.go:167-197`。
pub fn parse_udp_v4(buf: &[u8]) -> Result<Vec<UdpRow>, ParseError> {
    let declared = read_header(buf)?;
    let body = body_of(buf, declared, UDP_V4_ROW)?;
    let mut rows = Vec::with_capacity(declared as usize);
    for i in 0..declared as usize {
        let at = i * UDP_V4_ROW;
        rows.push(UdpRow {
            local_ip: format_ipv4(u32_at(body, at)),
            local_port: decode_port(u32_at(body, at + 4)),
            pid: u32_at(body, at + 8),
        });
    }
    Ok(rows)
}

/// 解析 `MIB_UDP6TABLE_OWNER_PID`(IPv6)。hanxi `port.go:247-280`。
pub fn parse_udp_v6(buf: &[u8]) -> Result<Vec<UdpRow>, ParseError> {
    let declared = read_header(buf)?;
    let body = body_of(buf, declared, UDP_V6_ROW)?;
    let mut rows = Vec::with_capacity(declared as usize);
    for i in 0..declared as usize {
        let at = i * UDP_V6_ROW;
        rows.push(UdpRow {
            local_ip: format_ipv6(&body[at..at + 16]),
            local_port: decode_port(u32_at(body, at + 20)),
            pid: u32_at(body, at + 24),
        });
    }
    Ok(rows)
}

// ---------------------------------------------------------------------------
// 属主(查询档只**描述**缺哪档,不判定能不能杀 —— 红线在 [`crate::terminate`],另批)
// ---------------------------------------------------------------------------

/// 属主信息档位(非管理员部分字段缺失全靠它分型,不许塌成"没有属主")。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerTier {
    /// 句柄可开、路径可读:名字/路径/启动时刻齐(同用户进程在普通权限下即此档)。
    Full,
    /// pid 0/4 内核保留条目:名字按系统常量回显(hanxi `process.go:58-66` 同形制),
    /// 进程对象本就无从取得路径与启动时刻。
    Reserved,
    /// `OpenProcess`/路径查询被拒(code 5):占用的进程**在场**,只是普通权限看不见细节;
    /// 基名从 Toolhelp 快照回填(与旧仓的分歧 2)。
    Denied,
    /// 打不开且非拒绝(2/87/已回收):多半是读表与查询之间目标已退出;快照里查得到名则回填。
    Gone,
}

impl OwnerTier {
    /// 每一档的屏上说法(单源在此,方言层直接投影)。**任何一档的措辞都不与
    /// "没有占用"互换**;Denied 档明说"占用在场、细节看不见",防把权限缺口演成空结果。
    pub const fn says(self) -> &'static str {
        match self {
            OwnerTier::Full => "",
            OwnerTier::Reserved => "内核保留条目(pid ≤ 4):名字按系统常量回显,镜像路径与启动时刻无对象可取",
            OwnerTier::Denied => "占用进程在场,但普通权限读不到它的镜像路径与启动时刻(其他用户或提权进程);基名已从进程快照回填",
            OwnerTier::Gone => "读表与查询之间进程句柄已打不开(多半刚退出):启动时刻与路径无从取得",
        }
    }
}

/// 占用者(查询档的"人")。`name/image_path/started_at` 的 None 一律配 [`OwnerTier::says`]
/// 的档位说明——**字段缺失是权限/时序事实,不是"没有占用"**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub pid: u32,
    pub tier: OwnerTier,
    pub name: Option<String>,
    pub image_path: Option<String>,
    pub started_at: Option<SystemTime>,
}

impl Owner {
    /// 常量档(hanxi `process.go:58-66`:pid 0/4 直名返回,不开进程对象)。
    pub fn reserved(pid: u32) -> Self {
        let name = match pid {
            0 => "System Idle Process",
            4 => "System",
            _ => "系统核心进程",
        };
        Owner {
            pid,
            tier: OwnerTier::Reserved,
            name: Some(name.to_string()),
            image_path: None,
            started_at: None,
        }
    }

    /// 行先落 pid、属主后 attach 的占位(查询内部的形状件,不对外)。
    #[cfg(windows)]
    fn placeholder(pid: u32) -> Self {
        Owner {
            pid,
            tier: OwnerTier::Gone,
            name: None,
            image_path: None,
            started_at: None,
        }
    }
}

/// 一条命中目标端口的占用记录(hanxi `service.go:22-33` `PortOccupant` 的查询档裁剪:
/// `IsProtected` 红线位**刻意不带**——那是执行档 `terminate::DenyReason` 的输入,
/// 出现在本档就是越权声明,D57a 第②档零执行话术)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occupant {
    pub port: u16,
    pub proto: Proto,
    pub family: Family,
    pub local_ip: String,
    /// UDP 无状态(None ⇒ 屏上落 "—",hanxi `service.go:128` 同值)。
    pub state: Option<TcpState>,
    /// UDP 行没有远端端点。
    pub remote_ip: Option<String>,
    pub remote_port: Option<u16>,
    pub owner: Owner,
}

impl Occupant {
    pub fn state_label(&self) -> &'static str {
        match self.state {
            Some(s) => s.label(),
            None => "—",
        }
    }

    /// **日志安全投影(隐私纪律见模块头注)**:端口/协议/族/状态/pid/基名/档位。
    /// 完整镜像路径与启动时刻**不进这一行**——回看"当时谁占着 443"这些已够,
    /// 路径是机器拓扑信息;`image_path` 只随返回值给屏上,屏与日志两条通道各走各的。
    pub fn safe_log_line(&self) -> String {
        format!(
            ":{} {}/{} {} pid={} name={}{}",
            self.port,
            self.proto.as_str(),
            self.family.as_str(),
            self.state_label(),
            self.owner.pid,
            self.owner.name.as_deref().unwrap_or("?"),
            match self.owner.tier {
                OwnerTier::Full => String::new(),
                t => format!(" [{}]", t.says()),
            }
        )
    }
}

// ---------------------------------------------------------------------------
// 三态汇总(纯函数:「没人占用」/「有占用」/「查不到」的裁决住在这里)
// ---------------------------------------------------------------------------

/// 一条失败的路(hanxi `service.go:81` 的 `tableErrs` 收集物;明细带 API 码)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteFailure {
    pub route: Route,
    pub detail: String,
}

/// 查询结果三态。**Vacant 只在四路全部读成功时可得** —— "没人占用"与"查不到"
/// 由类型分家,调用方想合并都合并不了(hanxi `service.go:75-82` 的诚实性口径)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// 四路全成功、零命中:确证没有占用。
    Vacant,
    /// 正常占用清单(四路全成功)。
    Occupied(Vec<Occupant>),
    /// 部分路读失败:清单是**尽力结果**;occupants 为空也只说"可读路没命中",
    /// 不说"没人占用"(hanxi `service.go:136-145` 的 warn 档,百工把它抬进类型)。
    Partial {
        occupants: Vec<Occupant>,
        failed: Vec<RouteFailure>,
    },
}

impl Outcome {
    pub fn occupants(&self) -> &[Occupant] {
        match self {
            Outcome::Vacant => &[],
            Outcome::Occupied(v) | Outcome::Partial { occupants: v, .. } => v,
        }
    }
    /// 屏上口径一句话(查询档话术单源;没有一档提"结束/杀")。
    pub fn says(&self) -> String {
        match self {
            Outcome::Vacant => {
                "四条表源(TCP/UDP × IPv4/IPv6)全部读取成功,没有任何行占用该端口".to_string()
            }
            Outcome::Occupied(v) => format!("{} 条占用记录", v.len()),
            Outcome::Partial {
                occupants, failed, ..
            } => format!(
                "尽力清单 {} 条;未能读取:{} —— 空清单也不代表没人占用",
                occupants.len(),
                failed
                    .iter()
                    .map(|f| f.route.label())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

/// 汇总失败档。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NettabError {
    /// 四路全灭:这是**查询失败**,不是"端口空闲"(hanxi `service.go:136-138` 同判:
    /// 全失败必须上抛,否则用户会在正被占用的端口上直接起服务)。
    #[error("系统连接表读取失败,无法回答端口 {port} 的占用情况:{detail}")]
    Unreadable { port: u16, detail: String },
    /// 非 Windows 无 iphlpapi 数据源。
    #[error("bg-win32::nettab 仅 Windows 有数据源")]
    Unsupported,
}

/// 三态裁决(纯函数,表驱动判据靶子):命中行 + 失败路 → [`Outcome`] / [`NettabError`]。
pub fn verdict(
    port: u16,
    occupants: Vec<Occupant>,
    failed: Vec<RouteFailure>,
) -> Result<Outcome, NettabError> {
    if failed.len() >= Route::ALL.len() {
        return Err(NettabError::Unreadable {
            port,
            detail: failed
                .iter()
                .map(|f| format!("{}: {}", f.route.label(), f.detail))
                .collect::<Vec<_>>()
                .join("; "),
        });
    }
    if !failed.is_empty() {
        return Ok(Outcome::Partial { occupants, failed });
    }
    if occupants.is_empty() {
        Ok(Outcome::Vacant)
    } else {
        Ok(Outcome::Occupied(occupants))
    }
}

// ---------------------------------------------------------------------------
// 取数层(仅 Windows;协议逐条照抄 hanxi `port.go:46-75` getExtendedTable,含 A2 审查修复)
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetExtendedTcpTable(
        table: *mut std::ffi::c_void,
        size: *mut u32,
        ordered: i32,
        address_family: u32,
        table_class: u32,
        reserved: u32,
    ) -> u32;
    fn GetExtendedUdpTable(
        table: *mut std::ffi::c_void,
        size: *mut u32,
        ordered: i32,
        address_family: u32,
        table_class: u32,
        reserved: u32,
    ) -> u32;
}

/// bOrder=1:系统按本机地址+本机端口升序回报(hanxi `port.go:80` 原注,netstat 同序实证)。
#[cfg(windows)]
const ORDERED: i32 = 1;

/// 一路表源的"探大小→取全表"。返回**原始字节**(定形交给解析层)。
/// 失败明细带 API 码,原样上抛——绝不吞成空表(A2 教训,hanxi `port.go:42-44`)。
#[cfg(windows)]
fn fetch_table(route: Route) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;

    let f: unsafe extern "system" fn(*mut c_void, *mut u32, i32, u32, u32, u32) -> u32 =
        match route.proto() {
            Proto::Tcp => GetExtendedTcpTable,
            Proto::Udp => GetExtendedUdpTable,
        };
    let api = route.api();
    let af = route.family().af();
    let class = route.table_class();

    let mut size: u32 = 0;
    let probe = unsafe { f(std::ptr::null_mut(), &mut size, ORDERED, af, class, 0) };
    if size == 0 {
        if probe == 0 {
            // 成功且回报 0 字节:理论形态(hanxi `port.go:49-51` 防御保留),空缓冲交上层短路。
            return Ok(Vec::new());
        }
        return Err(format!("{api} probe failed with code {probe}"));
    }
    for _ in 0..MAX_FETCH_RETRY {
        let mut buf = vec![0u8; size as usize];
        // 每次调用都回传当前容量:成功时 API 改写为实际用量,膨胀时改写为所需大小。
        let mut capacity = size;
        let ret = unsafe {
            f(
                buf.as_mut_ptr().cast(),
                &mut capacity,
                ORDERED,
                af,
                class,
                0,
            )
        };
        if ret == 0 {
            let n = (capacity as usize).min(buf.len());
            buf.truncate(n);
            return Ok(buf);
        }
        if ret != ERROR_INSUFFICIENT_BUFFER || capacity == 0 {
            return Err(format!("{api} failed with code {ret}"));
        }
        size = capacity;
    }
    Err(format!(
        "{api} failed after {MAX_FETCH_RETRY} retries: connection table keeps growing"
    ))
}

/// 属主档:路径(含基名)与启动时刻各读各的句柄,失败码归档。
/// `full_image_path` 与 [`crate::terminate`] 的私有同名件同形制(本批禁改 terminate.rs,
/// 两处合流留给执行档批,见交付汇报)。
#[cfg(windows)]
fn full_image_path(pid: u32) -> Result<String, u32> {
    use std::ffi::c_void;
    const PROCESS_QUERY_LIMITED: u32 = 0x1000;
    const CAP: usize = 4096;
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn QueryFullProcessImageNameW(
            h: *mut c_void,
            flags: u32,
            buf: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED, 0, pid) };
    if h.is_null() {
        return Err(crate::last_error());
    }
    let mut buf = [0u16; CAP];
    let mut size = CAP as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size) };
    // 句柄必收口(process.rs::start_time 同纪律,两条出路都关)。
    unsafe {
        CloseHandle(h);
    }
    if ok == 0 {
        return Err(crate::last_error());
    }
    let n = (size as usize).min(CAP);
    Ok(String::from_utf16_lossy(&buf[..n]))
}

#[cfg(windows)]
fn path_basename(path: &str) -> &str {
    // Windows 路径分隔;UNC 与盘符都在 rsplit('\\') 下留基名。
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// 单 pid 的属主探测(结果按 pid 去重缓存,一张表里同 pid 的多行只查一次)。
#[cfg(windows)]
fn resolve_owner(pid: u32, snap: &std::collections::HashMap<u32, String>) -> Owner {
    // pid ≤ 4:常量回显,不开对象(hanxi `process.go:58-66` 同形制;
    // 表里最常见的是 4=System 的内核监听与 0=TIME_WAIT 残影行)。
    if pid <= 4 {
        return Owner::reserved(pid);
    }
    match full_image_path(pid) {
        Ok(path) => Owner {
            pid,
            tier: OwnerTier::Full,
            name: Some(path_basename(&path).to_string()),
            started_at: crate::process::start_time(pid).ok(),
            image_path: Some(path),
        },
        Err(code) => Owner {
            pid,
            tier: if code == ERROR_ACCESS_DENIED {
                OwnerTier::Denied
            } else {
                OwnerTier::Gone
            },
            // 分歧 2:快照能报到基名就回填(Toolhelp 读内核进程表,不需要进程句柄)。
            name: snap.get(&pid).cloned(),
            image_path: None,
            started_at: None,
        },
    }
}

/// 四路表源里命中 `local_port == port` 的行,附属主档位。
///
/// 与 hanxi `service.go:78-133` 同语义:**不筛状态**——LISTEN 之外,本机端口恰好撞上
/// 目标的 ESTABLISHED/TIME_WAIT 行同样列出(占用者视角这端口就是被用着)。
/// UDP 行全列(hanxi 同)。**只读**,结束进程在第④档(`crate::terminate`)。
#[cfg(windows)]
pub fn query_port(port: u16) -> Result<Outcome, NettabError> {
    use std::collections::{HashMap, HashSet};

    let mut hits: Vec<(Route, Occupant)> = Vec::new();
    let mut failed: Vec<RouteFailure> = Vec::new();
    let mut want_pids: HashSet<u32> = HashSet::new();

    for route in Route::ALL {
        let buf = match fetch_table(route) {
            Ok(b) => b,
            Err(detail) => {
                failed.push(RouteFailure { route, detail });
                continue;
            }
        };
        if buf.is_empty() {
            // 探测成功且零字节(hanxi `port.go:49-51` 理论形态):该路 0 行,不算失败。
            continue;
        }
        let rows: Vec<Occupant> = match route {
            Route::TcpV4 | Route::TcpV6 => {
                let parsed = match route {
                    Route::TcpV4 => parse_tcp_v4(&buf),
                    _ => parse_tcp_v6(&buf),
                };
                match parsed {
                    Ok(v) => v
                        .into_iter()
                        .filter(|r| r.local_port == port)
                        .map(|r| Occupant {
                            port,
                            proto: route.proto(),
                            family: route.family(),
                            local_ip: r.local_ip,
                            state: Some(r.state),
                            remote_ip: Some(r.remote_ip),
                            remote_port: Some(r.remote_port),
                            owner: Owner::placeholder(r.pid),
                        })
                        .collect(),
                    Err(e) => {
                        failed.push(RouteFailure {
                            route,
                            detail: e.to_string(),
                        });
                        Vec::new()
                    }
                }
            }
            Route::UdpV4 | Route::UdpV6 => {
                let parsed = match route {
                    Route::UdpV4 => parse_udp_v4(&buf),
                    _ => parse_udp_v6(&buf),
                };
                match parsed {
                    Ok(v) => v
                        .into_iter()
                        .filter(|r| r.local_port == port)
                        .map(|r| Occupant {
                            port,
                            proto: route.proto(),
                            family: route.family(),
                            local_ip: r.local_ip,
                            state: None,
                            remote_ip: None,
                            remote_port: None,
                            owner: Owner::placeholder(r.pid),
                        })
                        .collect(),
                    Err(e) => {
                        failed.push(RouteFailure {
                            route,
                            detail: e.to_string(),
                        });
                        Vec::new()
                    }
                }
            }
        };
        for occ in rows {
            want_pids.insert(occ.owner.pid);
            hits.push((route, occ));
        }
    }

    // 快照只在**确有命中**时取一次(零命中时白付一次全表 Toolhelp 的钱没有意义)。
    let snap: HashMap<u32, String> = if want_pids.is_empty() {
        HashMap::new()
    } else {
        crate::process::snapshot_rows()
            .into_iter()
            .map(|r| (r.pid, r.name_raw))
            .collect()
    };
    let mut owners: HashMap<u32, Owner> = HashMap::new();
    let mut occupants = Vec::with_capacity(hits.len());
    for (_route, mut occ) in hits {
        let pid = occ.owner.pid;
        let owner = match owners.get(&pid) {
            Some(o) => o.clone(),
            None => {
                let o = resolve_owner(pid, &snap);
                owners.insert(pid, o.clone());
                o
            }
        };
        occ.owner = owner;
        occupants.push(occ);
    }
    verdict(port, occupants, failed)
}

/// 非 Windows:无 iphlpapi 数据源,如实 [`NettabError::Unsupported`]。
/// (本仓发布物只跑 Windows;这条是给编译面与判据的兜底口径,不是"空闲"。)
#[cfg(not(windows))]
pub fn query_port(_port: u16) -> Result<Outcome, NettabError> {
    Err(NettabError::Unsupported)
}

impl fmt::Display for Occupant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 屏上明细行的无路径形制(safe_log_line 的数据源;带路径的投影不存在于此模块)。
        write!(f, "{}", self.safe_log_line())
    }
}
