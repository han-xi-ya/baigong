//! lan 取数件(装配根 `LanProbe` 接缝的 Windows 实体)—— ARP 邻居表 + ICMP echo + 本机 IP 集合。
//!
//! # 一手出处(hanxi,路径相对 `../hanxi`)
//! - **ARP 邻居表**:`internal/platform/windows/net.go:205-258` `NeighborTable()` 走
//!   `GetIpNetTable2(AF_UNSPEC)` + `FreeMibTable`(任务书正文写的是"GetIpNetTable",
//!   一手取证推翻:旧仓实体是 **Table2** 族,百工照旧仓)。拉取时机两处:扫描前预拉
//!   (`internal/modules/lan/service.go:283`)、扫完再拉一次补 MAC(`:388`)——预拉/回填的
//!   编排在方言层之上(装配根/引擎),本件只交"拉一次"的原子动作。
//! - **ICMP 超时 = 1200ms**:hanxi `service.go:331-332` 原注「针对跨子网或 VPN,ICMP 超时
//!   设为 1200ms」,值经 [`PROBE_TIMEOUT_MS`] 单源;旧仓实现 `net.go:277-323` 走
//!   `IcmpCreateFile`/`IcmpSendEcho`(内核 ICMP,免 raw socket 管理员权限),百工按任务书用
//!   同族的 **`IcmpSendEcho2`**(`Event=NULL` 即同步等待,`IcmpAPI.h:289` 原型实测)。
//! - **rtt 0 钳 1**:`net.go:318-320`(局域网内极低延迟)与 `service.go:355-357` 双重钳位,
//!   本件在 [`echo_verdict`] 里钳一次,口径 [`Alive.rtt_ms ≥ 1`]。
//!
//! # 两层分离(照 [`crate::nettab`] 的硬形制)
//! - **解析/裁决层(纯函数,跨平台可测)**:[`parse_ipnet_table2`] / [`NlState::from_code`] /
//!   [`mac_supply`] / [`reachable_ips`] / [`parse_echo_reply`] / [`echo_verdict`] ——
//!   判据(`tests/lanprobe.rs`)全吃固定字节样本,零系统调用;
//! - **取数层(仅 Windows 有实体)**:[`neighbors`] / [`ping`] / [`self_ips`]。
//!
//! # 行布局(本机 SDK 实测,非记忆)
//! `MIB_IPNET_ROW2`(`netioapi.h:1920-1949`,IF_MAX_PHYS_ADDRESS_LENGTH=32 见 `ifdef.h:284`):
//! Address(SOCKADDR_INET,28)@0、InterfaceIndex@28、InterfaceLuid(对齐 8)@32、
//! PhysicalAddress@40、PhysicalAddressLength@72、State@76、Flags(UCHAR 位域)@80、
//! ReachabilityTime@84 ⇒ 行宽 **88**、8 字节对齐;表头 NumEntries@0、Table 首行 @**8**。
//! 与 hanxi Go struct `mibIpNetRow2`(`net.go:186-197`)逐字段一致(Go 同一 padding 规则)。
//! `SOCKADDR_INET` 内:family(u16)@0;AF_INET 地址体 @4..8;AF_INET6 @8..24。
//! `ICMP_ECHO_REPLY`(`IPExport.h:79-88`,x64):Address@0、Status@4、RoundTripTime@8、
//! DataSize@12、Reserved@14、Data(指针)@16、Options@24..40 ⇒ 记录宽 **40**;
//! Address 的内存字节 = 点分四段的字节序(与发送侧 `u32::from_le_bytes(octets)` 同一约定,
//! hanxi `net.go:291` 的 `LittleEndian.Uint32(ip)` 同形)。
//!
//! # 失败必须出声(三种事实不合并)
//! - "这台没有邻居条目":`GetIpNetTable2` 成功且 NumEntries=0 → 空表(`Ok(vec![])`)是事实;
//! - "读不到":API 回码非 0 → [`LanError::Api`] 带原始码上抛(hanxi `net.go:212-214` 曾把
//!   失败与空表混在一个 nil 里,百工不继承这一口);
//! - "读到的不是它声称的形状":行数装不下 / phys_len>32 / 族不认 → [`ParseError`] 各档点名。
//!
//! # 四态分家(`bg_modules::lan::scan::ProbeOutcome` 的实体侧)
//! [`EchoVerdict`] 把旧仓 `net.go:311` 折成一档的"超时或不可达"拆回四件事:
//! - [`EchoVerdict::Alive`]——收到 echo 回包(Status=IP_SUCCESS),rtt 钳 ≥1;
//! - [`EchoVerdict::Timeout`]——**等满超时**仍无回包(IP_REQ_TIMED_OUT 11010);
//! - [`EchoVerdict::NoResponse`]——探测已发出,拿到了**确凿的"没人应"**:目的地/网络不可达
//!   回码(11002..11005)或 IP_GENERAL_FAILURE(11050,同段 ARP 解析不出即此档,还没到点);
//! - [`EchoVerdict::Refused`]——**探测发不出去**:IcmpCreateFile 句柄失败、媒体断开/设备不存在
//!   (11025/11028)、资源/参数/坏目的地址族(11001/11006/11011/11012/11015/11018)、
//!   非 IP 码(如 ERROR_ACCESS_DENIED 5)与一切**没学过的回码**(原码带出,不冒充"没人应")。
//!
//! 屏上话术单源在 [`EchoVerdict::says`] 与 [`NlState::says`],适配层一个字都不重写
//! (档案 #2 纪律,照 `nettab::Outcome::says` / `wifi::Outcome::says`)。
//!
//! # 边界与依赖
//! 手写 `extern "system"` + `#[link(name = "iphlpapi")]`:**Cargo.toml 零改动、`windows`
//! crate 零新增 feature**。五枚符号(`GetIpNetTable2`/`FreeMibTable`/`IcmpCreateFile`/
//! `IcmpSendEcho2`/`IcmpCloseHandle`)先经本机 `iphlpapi.lib` 导出表实测存在(2026-12-07,
//! SDK 10.0.26100 `strings` 命中 `__imp_` 五项),`tests/lanprobe.rs` 走链接防 LNK2019
//! (netif.rs:651-657 那口 `FreeMappedMemory` 的坑不重踏:那枚**才是不存在**的名字,
//! 本件用的是它旁边的 `FreeMibTable`,存在)。`bg-win32` 零依赖外部 crate,取消令牌
//! (`bg_artifact::Cancel`)进不了本层——撤单的粒度(在途至多一个 ≤1200ms 探测)由装配根
//! 适配层按方言层契约执行。

use std::collections::BTreeMap;
use std::net::Ipv4Addr;

use crate::netif::{self, format_mac, NetifError};

// ---------------------------------------------------------------------------
// 常量与出处(逐条一手,判据只读这里)
// ---------------------------------------------------------------------------

/// **单地址探测超时 = 1200ms**(hanxi `service.go:331-332` 原注「针对跨子网或 VPN,ICMP
/// 超时设为 1200ms」;值与 `bg_modules::lan::facts::PROBE_TIMEOUT_MS` 同源——两处各自带出处,
/// 不建 crate 间依赖,改数必须两边同改,判据各钉各的)。
pub const PROBE_TIMEOUT_MS: u32 = 1_200;

/// `AF_UNSPEC`(采全族邻居;hanxi `net.go:208` 同值)。
pub const AF_UNSPEC: u16 = 0;
/// `AF_INET`(nettab.rs:46 同值,这里按 `ADDRESS_FAMILY` 的 u16 宽度)。
pub const AF_INET: u16 = 2;
/// `AF_INET6`。
pub const AF_INET6: u16 = 23;

/// `MIB_IPNET_TABLE2` 表头宽(NumEntries u32@0 + 首行 8 字节对齐补白,netioapi.h:1952-1956)。
pub const IPNET_TABLE2_HEADER: usize = 8;
/// `MIB_IPNET_ROW2` 行宽(见模块头布局,= SDK sizeof 实测)。
pub const IPNET_ROW2: usize = 88;
/// `IF_MAX_PHYS_ADDRESS_LENGTH`(ifdef.h:284)。行内 `PhysicalAddressLength` 超过它 = 回包畸形。
pub const IF_MAX_PHYS_ADDRESS_LENGTH: usize = 32;
/// `ICMP_ECHO_REPLY` x64 记录宽(IPExport.h:79-88 逐字段折出)。
pub const ICMP_ECHO_REPLY: usize = 40;

/// echo 请求载荷内容无所谓(hanxi `net.go:292` 用 `"hanxi-ping"`),长度参与回包缓冲 sizing。
pub const PING_PAYLOAD: &[u8] = b"baigong-ping";

// ---- IP_STATUS 码表(逐字取本机 SDK `um/IPExport.h:169-237`) --------------------

/// `IP_SUCCESS`(IPExport.h:171)。
pub const IP_SUCCESS: u32 = 0;
/// `IP_BUF_TOO_SMALL`(IPExport.h:172)。
pub const IP_BUF_TOO_SMALL: u32 = 11001;
/// `IP_DEST_NET_UNREACHABLE`(IPExport.h:173)。
pub const IP_DEST_NET_UNREACHABLE: u32 = 11002;
/// `IP_DEST_HOST_UNREACHABLE`(IPExport.h:174)。
pub const IP_DEST_HOST_UNREACHABLE: u32 = 11003;
/// `IP_DEST_PROT_UNREACHABLE`(IPExport.h:175)。
pub const IP_DEST_PROT_UNREACHABLE: u32 = 11004;
/// `IP_DEST_PORT_UNREACHABLE`(IPExport.h:176)。
pub const IP_DEST_PORT_UNREACHABLE: u32 = 11005;
/// `IP_NO_RESOURCES`(IPExport.h:177)。
pub const IP_NO_RESOURCES: u32 = 11006;
/// `IP_REQ_TIMED_OUT`(IPExport.h:181;**注意**:旧仓/常见笔记里写作 "IP_TIMEOUT",
/// 本机 SDK 实名 `IP_REQ_TIMED_OUT = 11010`,取一手不取记忆)。
pub const IP_REQ_TIMED_OUT: u32 = 11010;
/// `IP_BAD_REQ`(IPExport.h:182)。
pub const IP_BAD_REQ: u32 = 11011;
/// `IP_BAD_ROUTE`(IPExport.h:183)。
pub const IP_BAD_ROUTE: u32 = 11012;
/// `IP_PARAM_PROBLEM`(IPExport.h:186)。
pub const IP_PARAM_PROBLEM: u32 = 11015;
/// `IP_BAD_DESTINATION`(IPExport.h:189)。
pub const IP_BAD_DESTINATION: u32 = 11018;
/// `IP_MEDIA_DISCONNECT`(IPExport.h:224)——网卡断开,"发不出去"是事实。
pub const IP_MEDIA_DISCONNECT: u32 = 11025;
/// `IP_DEVICE_DOES_NOT_EXIST`(IPExport.h:227)。
pub const IP_DEVICE_DOES_NOT_EXIST: u32 = 11028;
/// `IP_GENERAL_FAILURE`(IPExport.h:235)——同段无 ARP 应答的常见回码。
pub const IP_GENERAL_FAILURE: u32 = 11050;
/// `IP_DEST_UNREACHABLE`(IPExport.h:207,IPv6 术语族的"不可达"总称,= 11000+40)。
pub const IP_DEST_UNREACHABLE: u32 = 11040;

// ---------------------------------------------------------------------------
// 解析层(纯函数):MIB_IPNET_TABLE2 → 邻居行
// ---------------------------------------------------------------------------

/// `NL_NEIGHBOR_STATE`(`shared/nldef.h:195-202` 逐个点名;表外原码不冒充)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NlState {
    /// 0 `NlnsUnreachable`——确知不可达(**invalid 一档,不许当在线**)。
    Unreachable,
    /// 1 `NlnsIncomplete`——地址解析未完成(ARP 请求已发未回)。
    Incomplete,
    /// 2 `NlnsProbe`——正在探测确认。
    Probe,
    /// 3 `NlnsDelay`——延迟确认(发了包等上层回执)。
    Delay,
    /// 4 `NlnsStale`——陈旧(上次可达,超时未再确认;MAC 仍可复用)。
    Stale,
    /// 5 `NlnsReachable`——可达(新鲜证据)。
    Reachable,
    /// 6 `NlnsPermanent`——永久条目(手动/静态,即旧口径的 static 一档)。
    Permanent,
    /// 没学过的状态码,原样带出,**不**并入任何在线档。
    Other(u32),
}

impl NlState {
    /// 码 → 档(nldef.h:195-202 顺序 = 0..=6;其余 → [`NlState::Other`])。纯函数。
    pub const fn from_code(code: u32) -> Self {
        match code {
            0 => NlState::Unreachable,
            1 => NlState::Incomplete,
            2 => NlState::Probe,
            3 => NlState::Delay,
            4 => NlState::Stale,
            5 => NlState::Reachable,
            6 => NlState::Permanent,
            other => NlState::Other(other),
        }
    }

    /// 档 → 原码(hanxi 屏上透传十进制数的口径,`net.go:244-249`)。
    pub const fn code(self) -> u32 {
        match self {
            NlState::Unreachable => 0,
            NlState::Incomplete => 1,
            NlState::Probe => 2,
            NlState::Delay => 3,
            NlState::Stale => 4,
            NlState::Reachable => 5,
            NlState::Permanent => 6,
            NlState::Other(other) => other,
        }
    }

    /// **在线/可给 MAC 的判定档**:Stale/Reachable/Permanent。
    /// Unreachable/Incomplete = invalid 族,**false(不许当在线)**;Probe/Delay 是过渡档,
    /// 证据未定也 false;没学过的 `Other` 一律 false(宁缺毋滥)。
    pub const fn is_resolved(self) -> bool {
        matches!(
            self,
            NlState::Stale | NlState::Reachable | NlState::Permanent
        )
    }

    /// 屏上话术(单源;表外档带原码说"我没学过这一格",不冒充 `unknown`)。
    pub fn says(self) -> String {
        match self {
            NlState::Unreachable => "不可达".to_string(),
            NlState::Incomplete => "解析中(ARP 无应答)".to_string(),
            NlState::Probe => "探测中".to_string(),
            NlState::Delay => "延迟确认".to_string(),
            NlState::Stale => "陈旧(MAC 仍可用)".to_string(),
            NlState::Reachable => "可达".to_string(),
            NlState::Permanent => "永久(静态)".to_string(),
            NlState::Other(code) => format!("状态{code}(未收录)"),
        }
    }
}

/// 一条邻居(IPv4)。MAC 没有就是 `None`——"这条没解析出物理地址"是事实,不是失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbor {
    /// `Address` 内 IPv4 地址体。
    pub ip: Ipv4Addr,
    /// `PhysicalAddress[0..len]` → 小写冒号串(复用 [`format_mac`],与网卡表/旧仓同形)。
    pub mac: Option<String>,
    /// `InterfaceIndex`。
    pub interface_index: u32,
    /// `State` 档位。
    pub state: NlState,
    /// `Flags` 原码(位 0 `IsRouter`、位 1 `IsUnreachable`,netioapi.h:1942-1946)。
    pub flags: u8,
}

impl Neighbor {
    /// `IsRouter` 位(邻居是路由器;网关候选的线索,不冒充结论——网关判定归调用方)。
    /// **本机实测(2026-12-07)**:自家网关 192.168.1.1 行 state=5(可达)却 router=false
    /// ——该位只对 RA 学到的邻居可靠,IPv4 网关候选别拿它当硬闸(判据 `router_flag_tier_is_verbatim`)。
    pub const fn is_router(&self) -> bool {
        self.flags & 0x1 != 0
    }
    /// `IsUnreachable` 位(netioapi.h:1944):与 state 档互为佐证,原码带出不合并。
    pub const fn is_unreachable_bit(&self) -> bool {
        self.flags & 0x2 != 0
    }
    /// 本条在线证据 = 判定档命中 **且** 有 MAC **且** 不是多播组档
    /// (dialect 的 `Alive{mac}` 只认这种行)。多播排除的实证:本机表里 224.0.0.22/
    /// 239.255.255.250 一类 `Permanent` 行挂着 `01:00:5e:*` 组播 MAC(IGMP 订阅态),
    /// 那是**本机加了哪个组**,不是"那台设备活着"。
    pub fn is_online_evidence(&self) -> bool {
        self.state.is_resolved() && self.mac.is_some() && !self.ip.is_multicast()
    }
}

/// 邻居表解析失败档(都是"回包形状不对",与"API 失败" [`LanError::Api`] 分家)。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// 表头声明 N 行、缓冲装不下(`nettab` 分歧 1 同纪律:截断**报错**,不静默丢行)。
    #[error("邻居表截断:表头 {rows} 行需 {need} 字节,缓冲只有 {got} 字节")]
    Truncated { rows: u32, need: usize, got: usize },
    /// `PhysicalAddressLength` 超过 `IF_MAX_PHYS_ADDRESS_LENGTH`(32):形状不认。
    #[error("第 {row} 行物理地址长度 {len} 超上限 {IF_MAX_PHYS_ADDRESS_LENGTH}")]
    BadPhysLen { row: u32, len: u32 },
    /// `Address` 族既非 AF_INET 也非 AF_INET6:偏移折错的信号,必须红,不能"读到哪算哪"。
    #[error("第 {row} 行地址族 {family} 不认(只收 AF_INET/AF_INET6)")]
    BadFamily { row: u32, family: u16 },
}

/// `MIB_IPNET_TABLE2` 原始字节 → IPv4 邻居行(纯函数,判据靶子)。
///
/// - AF_INET6 行**跳过**:`lan.scan` 目标恒 IPv4(`subnet.rs` 收口),旧仓 macMap 里的
///   v6 条目对消费方无用(有意收窄,汇报里有名目);族合法但没解析出 v4 的行不出。
/// - 行序 = 表内序(API 不保证有序;排序归引擎,hanxi `service.go:418-426` 也在上层按
///   IPv4 数值排)。
pub fn parse_ipnet_table2(bytes: &[u8]) -> Result<Vec<Neighbor>, ParseError> {
    if bytes.len() < IPNET_TABLE2_HEADER {
        return Err(ParseError::Truncated {
            rows: 0,
            need: IPNET_TABLE2_HEADER,
            got: bytes.len(),
        });
    }
    let rows = u32_at(bytes, 0).ok_or(ParseError::Truncated {
        rows: 0,
        need: IPNET_TABLE2_HEADER,
        got: bytes.len(),
    })?;
    let need = IPNET_TABLE2_HEADER
        + (rows as usize)
            .checked_mul(IPNET_ROW2)
            .ok_or(ParseError::Truncated {
                rows,
                need: usize::MAX,
                got: bytes.len(),
            })?;
    if bytes.len() < need {
        return Err(ParseError::Truncated {
            rows,
            need,
            got: bytes.len(),
        });
    }
    let mut out = Vec::new();
    for i in 0..rows {
        let row = &bytes[IPNET_TABLE2_HEADER + (i as usize) * IPNET_ROW2..];
        let family = u16_at(row, 0).unwrap_or(0);
        match family {
            AF_INET => {}
            AF_INET6 => continue,
            other => {
                return Err(ParseError::BadFamily {
                    row: i,
                    family: other,
                })
            }
        }
        let octets = [row[4], row[5], row[6], row[7]];
        let interface_index = u32_at(row, 28).unwrap_or(0);
        let phys_len = u32_at(row, 72).unwrap_or(0);
        if phys_len as usize > IF_MAX_PHYS_ADDRESS_LENGTH {
            return Err(ParseError::BadPhysLen {
                row: i,
                len: phys_len,
            });
        }
        let mac = if phys_len == 0 {
            None
        } else {
            format_mac(&row[40..40 + phys_len as usize])
        };
        let state = NlState::from_code(u32_at(row, 76).unwrap_or(0));
        let flags = row[80];
        out.push(Neighbor {
            ip: Ipv4Addr::from(octets),
            mac,
            interface_index,
            state,
            flags,
        });
    }
    Ok(out)
}

/// ARP → MAC 供给表(预拉取与扫后回填都用它;hanxi `service.go:280-282` 的 macMap 语义)。
/// **invalid 不当在线**:`is_resolved` 不命中的行、没 MAC 的行、以及多播组档一律不进表
/// (与 hanxi 的一处**有意分歧**:旧仓 macMap 收全部有 MAC 行、含 `01:00:5e:*` 多播档——
/// 本机实测 v4 表确有这批 Permanent 多播行;它们对 IPv4 单播目标查询恒 miss,收进来只是噪声,
/// 百工收口。后到行覆盖先到行,表内序无语义,与 hanxi map 覆写同形)。
pub fn mac_supply(rows: &[Neighbor]) -> BTreeMap<Ipv4Addr, String> {
    rows.iter()
        .filter(|n| n.state.is_resolved() && n.mac.is_some() && !n.ip.is_multicast())
        .filter_map(|n| n.mac.clone().map(|m| (n.ip, m)))
        .collect()
}

/// ARP 在线证据集合(dialect `Alive{rtt_ms:0 免,mac:Some}` 的 ARP 侧来源)。
/// 与 [`mac_supply`] 同一过滤口径——两处判据同钉"invalid 不在此列"。
pub fn reachable_ips(rows: &[Neighbor]) -> Vec<Ipv4Addr> {
    rows.iter()
        .filter(|n| n.is_online_evidence())
        .map(|n| n.ip)
        .collect()
}

// ---------------------------------------------------------------------------
// 裁决层(纯函数):IcmpSendEcho2 回码 → 四态
// ---------------------------------------------------------------------------

/// 一条 `ICMP_ECHO_REPLY` 记录的头段(数据体不进裁决,不拷)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchoReply {
    /// 回包地址(内存字节即点分序,与发送侧同约定)。
    pub address: Ipv4Addr,
    /// `Status`(IP_STATUS 码)。
    pub status: u32,
    /// `RoundTripTime` 原码(ms;钳位发生在 [`echo_verdict`])。
    pub rtt_ms: u32,
    /// `DataSize`(回显数据字节数)。
    pub data_size: u16,
}

/// 回包缓冲前 16 字节 → 记录头段(纯函数)。不足 16 字节 = 形状不认。
pub fn parse_echo_reply(bytes: &[u8]) -> Option<EchoReply> {
    if bytes.len() < 16 {
        return None;
    }
    Some(EchoReply {
        address: Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]),
        status: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        rtt_ms: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        data_size: u16::from_le_bytes([bytes[12], bytes[13]]),
    })
}

/// 单地址探测的终态(四态分家;`Err` 族不折进空档——发不出去 ≠ 没人应,同 portkill
/// "查不到 ≠ 没人占"纪律)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EchoVerdict {
    /// 收到 echo 回包。rtt 已按旧仓口径钳 ≥1(hanxi `net.go:318-320`)。
    Alive { rtt_ms: u64 },
    /// 探测已发出、确知没有 echo 回包:`status` 带出依据
    /// (11002..11005 = 沿途明确回了"不可达";11050 = 常规失败/同段 ARP 解析不出)。
    NoResponse { status: u32 },
    /// 等满超时仍无回包(IP_REQ_TIMED_OUT)——与 `NoResponse` 是两档,不许折叠。
    Timeout,
    /// 探测**发不出去**:`api` 点名死在哪一步、`code` 带原始回码(0 = 无码)。
    Refused { api: &'static str, code: u32 },
}

impl EchoVerdict {
    /// 屏上话术单源(适配层不重写)。
    pub fn says(&self) -> String {
        match self {
            EchoVerdict::Alive { rtt_ms } => format!("存活(往返 {rtt_ms} ms)"),
            EchoVerdict::NoResponse { status } => match *status {
                IP_DEST_NET_UNREACHABLE => "无回音(网络不可达)".to_string(),
                IP_DEST_HOST_UNREACHABLE => "无回音(主机不可达)".to_string(),
                IP_DEST_PROT_UNREACHABLE => "无回音(协议不可达)".to_string(),
                IP_DEST_PORT_UNREACHABLE => "无回音(端口不可达)".to_string(),
                IP_GENERAL_FAILURE => "无回音(常规失败,同段多半没人)".to_string(),
                other => format!("无回音(回码 {other})"),
            },
            EchoVerdict::Timeout => "超时(等满探测超时仍无回包)".to_string(),
            EchoVerdict::Refused { api, code } => {
                format!("探测发不出去({api},code={code})—— 不冒充\"没人在线\"")
            }
        }
    }
}

/// ret / GetLastError / 首条回包记录 → 四态(纯函数,表驱动判据靶子)。
///
/// - `ret > 0`:回包缓冲有记录,按 `Status` 分档;记录解析不出(`reply=None`)是形状问题,
///   走 [`EchoVerdict::Refused`] 带条数说话,不猜;
/// - `ret == 0`:按 `last_error` 分档——11010 → Timeout;不可达族/11050 → NoResponse;
///   其余(含非 IP 码与没学过的码)→ Refused,原码带出。
pub fn echo_verdict(ret: u32, last_error: u32, reply: Option<&EchoReply>) -> EchoVerdict {
    if ret > 0 {
        let Some(r) = reply else {
            return EchoVerdict::Refused {
                api: "IcmpSendEcho2(回包记录读不成形)",
                code: ret,
            };
        };
        return match r.status {
            IP_SUCCESS => EchoVerdict::Alive {
                rtt_ms: (r.rtt_ms.max(1)) as u64,
            },
            IP_REQ_TIMED_OUT => EchoVerdict::Timeout,
            // 收到回包但不是 echo reply(不可达族、11050、以及没学过的码):
            // 都算"探测已发出、确知没有 echo 回音",码原样带出供屏说话。
            s => EchoVerdict::NoResponse { status: s },
        };
    }
    match last_error {
        IP_REQ_TIMED_OUT => EchoVerdict::Timeout,
        s if is_no_response(s) => EchoVerdict::NoResponse { status: s },
        _ => EchoVerdict::Refused {
            api: "IcmpSendEcho2",
            code: last_error,
        },
    }
}

/// "确知没人应"的回码族:不可达四连(11002..11005)、IPv6 术语的总称档
/// [`IP_DEST_UNREACHABLE`]、常规失败 [`IP_GENERAL_FAILURE`]。
/// **没学过的码不在这里**——ret==0 时未知码一律落 [`EchoVerdict::Refused`] 带码说话,
/// 不替回包猜一档(判据 `ret0_unknown_code_is_refused_not_no_response` 单独钉这条界)。
fn is_no_response(status: u32) -> bool {
    matches!(
        status,
        IP_DEST_NET_UNREACHABLE
            | IP_DEST_HOST_UNREACHABLE
            | IP_DEST_PROT_UNREACHABLE
            | IP_DEST_PORT_UNREACHABLE
            | IP_DEST_UNREACHABLE
            | IP_GENERAL_FAILURE
    )
}

// ---------------------------------------------------------------------------
// 失败档与取数层(仅 Windows)
// ---------------------------------------------------------------------------

/// 取数失败档(三件事分家,照 [`NetifError`] 的形状)。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LanError {
    /// 系统调用失败,带**原始回码**(读不到 ≠ 这台没有,不许 `Ok(默认值)`)。
    #[error("win32 {api} 失败: code={code}")]
    Api { api: &'static str, code: u32 },
    /// 调用成功但回包不是它声称的形状。
    #[error("回包畸形:{0}")]
    Malformed(String),
    /// 非 Windows 没有 iphlpapi 数据源(签名不变,不许当"表里没有"用)。
    #[error("bg_win32::lanprobe 仅 Windows 有数据源")]
    Unsupported,
}

impl From<ParseError> for LanError {
    fn from(e: ParseError) -> Self {
        LanError::Malformed(e.to_string())
    }
}

pub type Result<T, E = LanError> = std::result::Result<T, E>;

#[cfg(windows)]
#[link(name = "iphlpapi")]
unsafe extern "system" {
    /// 与 `GetIpNetTable`(任务书初稿点名)同族的 Table2:旧仓实体(`net.go:208`)与本机
    /// SDK 都证实走这一路;**返回指针**(`PMIB_IPNET_TABLE2*`),块由系统分配,必须
    /// [`FreeMibTable`] 回收——不是 netif.rs 里那枚不存在的 `FreeMappedMemory`。
    fn GetIpNetTable2(family: u16, table: *mut *mut u8) -> u32;
    fn FreeMibTable(memory: *mut std::ffi::c_void);
    /// 内核 ICMP 通道句柄(旧仓 `net.go:277` 同族;`INVALID_HANDLE_VALUE`/NULL 都是失败,
    /// 明细走 `GetLastError`)。
    fn IcmpCreateFile() -> *mut std::ffi::c_void;
    fn IcmpCloseHandle(handle: *mut std::ffi::c_void) -> i32;
    /// `IcmpSendEcho` 的实际本体(`IPHLPAPI.DLL` 导出名;旧仓 `net.go:21` 的
    /// `IcmpSendEcho` 与头文件别名同物,任务书点名用 **2** 版)。
    /// `Event=NULL` ⇒ 同步:等回包或到 Timeout 才返回(IcmpAPI.h:216-219 注释实测)。
    fn IcmpSendEcho2(
        handle: *mut std::ffi::c_void,
        event: *mut std::ffi::c_void,
        apc: *mut std::ffi::c_void,
        apc_context: *mut std::ffi::c_void,
        destination: u32,
        request_data: *const std::ffi::c_void,
        request_size: u16,
        options: *const std::ffi::c_void,
        reply_buffer: *mut std::ffi::c_void,
        reply_size: u32,
        timeout_ms: u32,
    ) -> u32;
}

/// 拉一次系统 ARP/邻居表(纯取数;两次预拉/回填的编排归装配根,出处见模块头)。
#[cfg(windows)]
pub fn neighbors() -> Result<Vec<Neighbor>> {
    use std::ffi::c_void;

    let mut table: *mut u8 = std::ptr::null_mut();
    let ret = unsafe { GetIpNetTable2(AF_UNSPEC, std::ptr::addr_of_mut!(table)) };
    if ret != 0 {
        return Err(LanError::Api {
            api: "GetIpNetTable2",
            code: ret,
        });
    }
    if table.is_null() {
        // 回值 0 却给空指针:旧仓 `net.go:212` 把这种也报 "failed",百工按形状问题单列。
        return Err(LanError::Malformed(
            "GetIpNetTable2 成功回值却交回空表指针".to_string(),
        ));
    }
    // 块内自取(表头 NumEntries 决定整块要读的字节数;越界一格都不许读)。
    let rows = u32_at(
        unsafe { std::slice::from_raw_parts(table, IPNET_TABLE2_HEADER) },
        0,
    )
    .unwrap_or(0);
    let need = IPNET_TABLE2_HEADER + (rows as usize).saturating_mul(IPNET_ROW2);
    let bytes = unsafe { std::slice::from_raw_parts(table, need).to_vec() };
    unsafe { FreeMibTable(table as *mut c_void) };
    if rows == 0 {
        // 成功且 0 条 = 这台邻居缓存是空的,事实,交空表说话。
        return Ok(Vec::new());
    }
    Ok(parse_ipnet_table2(&bytes)?)
}

#[cfg(not(windows))]
pub fn neighbors() -> Result<Vec<Neighbor>> {
    Err(LanError::Unsupported)
}

/// 单地址 ICMP echo(同步,≤`timeout_ms`)。四态经 [`echo_verdict`] 出声;
/// 本函数**不返回 Err**——"这台没 ICMP 通道"也是探测事实的一种(Refused 档),
/// 只有非 Windows 没有数据源才 [`Result::Err`]。
#[cfg(windows)]
pub fn ping(ip: Ipv4Addr, timeout_ms: u32) -> Result<EchoVerdict> {
    use std::ffi::c_void;

    let handle = unsafe { IcmpCreateFile() };
    const INVALID: usize = -1isize as usize;
    if handle.is_null() || (handle as usize) == INVALID {
        return Ok(EchoVerdict::Refused {
            api: "IcmpCreateFile",
            code: crate::last_error(),
        });
    }
    let reply_len = ICMP_ECHO_REPLY + PING_PAYLOAD.len() + 8; // IcmpAPI.h:272-273 下限口径
    let mut reply = vec![0u8; reply_len];
    let dest = u32::from_le_bytes(ip.octets()); // 与 hanxi `net.go:291` 同约定(模块头有账)
    let ret = unsafe {
        IcmpSendEcho2(
            handle,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dest,
            PING_PAYLOAD.as_ptr() as *const c_void,
            PING_PAYLOAD.len() as u16,
            std::ptr::null(),
            reply.as_mut_ptr() as *mut c_void,
            reply_len as u32,
            timeout_ms,
        )
    };
    // GetLastError 紧跟发送调用取(关句柄、返回之前);ret>0 时无意义,置 0。
    let last_error = if ret == 0 { crate::last_error() } else { 0 };
    // 句柄必收口,两条出路都关(nettab::full_image_path 同纪律)。
    unsafe {
        IcmpCloseHandle(handle);
    }
    let parsed = if ret > 0 {
        parse_echo_reply(&reply)
    } else {
        None
    };
    Ok(echo_verdict(ret, last_error, parsed.as_ref()))
}

#[cfg(not(windows))]
pub fn ping(_ip: Ipv4Addr, _timeout_ms: u32) -> Result<EchoVerdict> {
    Err(LanError::Unsupported)
}

/// 本机全部 IPv4(`isSelf` 判定,hanxi `service.go:284-291` 的 selfIPs 集合)。
/// **复用 [`crate::netif::adapters`]**(网卡枚举不重写第二遍);环回口一并入集
/// (旧仓同样全收:`127.0.0.1` 出现在扫描目标里就该标 self)。
/// 网卡表读失败**出声**(`NetifError` 原样上抛)——"读不到"不许演成"这台没有 IP"。
/// 出集去重并升序(多卡同址/重复回包不产第二条证据)。
pub fn self_ips() -> std::result::Result<Vec<Ipv4Addr>, NetifError> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    for a in netif::adapters()? {
        for u in &a.addresses {
            if !u.address.is_v4() {
                continue;
            }
            let Some(text) = u.address.text.as_deref() else {
                continue; // sockaddr_text 已按"族不认/字节不够"给过 None——那条路上 family 也非 v4
            };
            match text.parse::<Ipv4Addr>() {
                Ok(ip) => out.push(ip),
                Err(_) => {
                    return Err(NetifError::Malformed(format!(
                        "网卡表单播地址族报 v4 却解析不成点分四段:{text:?}"
                    )));
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

// ---------------------------------------------------------------------------
// 小工具(纯函数层自用;字节序与 netif/nettab 同口径)
// ---------------------------------------------------------------------------

fn u16_at(bytes: &[u8], off: usize) -> Option<u16> {
    let raw = bytes.get(off..off + 2)?;
    Some(u16::from_le_bytes([raw[0], raw[1]]))
}

fn u32_at(bytes: &[u8], off: usize) -> Option<u32> {
    let raw = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}
