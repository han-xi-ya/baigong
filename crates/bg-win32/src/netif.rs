//! 网卡面(`GetAdaptersAddresses`,主会话任务书十件之 ⑩`adapters`)——**只读系统配置表**:
//! 不建 socket、不发一个包、不改任何接口状态。
//!
//! # 形制(硬三条,同 [`crate::nettab`])
//! - 手写 `extern "system"` + `#[link(name = "iphlpapi")]`:`Win32_NetworkManagement_IpHelper`
//!   **不在** `bg-win32/Cargo.toml` 的 feature 格里,加一个 feature 就多一份编译面与体积账
//!   (D18「零新 DLL、零新 crate」);nettab 的 `GetExtendedTcpTable` 已是同一条路,这里照形制。
//!   **`Cargo.toml` 零改动。**
//! - **纯函数层与 syscall 层分开**:[`parse_adapters`] 吃固定字节样本,
//!   [`sockaddr_text`] / [`format_mac`] / [`oper_status_word`] / [`if_type_word`] /
//!   [`is_up`] / [`is_loopback_type`] 全是纯函数,判据在 `tests/netif.rs`,零系统调用;
//!   syscall 层只做「探大小 → 自己分配缓冲 → 取全表 → 把原始缓冲交解析层」
//!   (缓冲是本 crate `Vec` 出来的,出作用域就还,**不调** `FreeMappedMemory`,见 syscall 层注)。
//!   解析层**不解引用任何指针**:绝对地址一律先折成缓冲内偏移,越界/回指/非递增一律
//!   [`NetifError::Malformed`] 出声(照 [`crate::nettab`] 头注那条「截断档不许静默丢行」)。
//! - **不许 `exec ipconfig` / `getmac`**:hanxi 侧走 Go 标准库
//!   (`collect_windows.go:378-396` 的 `net.Interfaces`),而 Go 在 Windows 上的 `net.Interfaces`
//!   就是 `GetAdaptersAddresses`(`GOROOT/src/net/interface_windows.go:39-96` 实证:`Name` 取
//!   `FriendlyName`、`Up` 取 `OperStatus==1`、`Loopback` 取 `IfType==24`、`MTU` 对
//!   `0xFFFFFFFF` 折成 `-1`、`Index` 在 `IfIndex==0` 时取 `Ipv6IfIndex`)
//!   ⇒ 本口与旧仓**同一批 API、同一份语义**,只是把它的隐式折档改成显式交出原码。
//!
//! # 偏移表(x64;`iphlpapi.h` 元数据与本机 2026-12-07 原始字节 dump 两处对上)
//! `IP_ADAPTER_ADDRESSES_LH`:`Length@0 IfIndex@4 Next@8 AdapterName@16 FirstUnicast@24
//! FirstAnycast@32 FirstMulticast@40 FirstDnsServer@48 DnsSuffix@56 Description@64
//! FriendlyName@72 PhysicalAddress[8]@80 PhysicalAddressLength@88 Flags@92 Mtu@96 IfType@100
//! OperStatus@104 Ipv6IfIndex@108`;
//! `IP_ADAPTER_UNICAST_ADDRESS_LH`:`Length@0 Reserved@4 Next@8 Address{ptr@16 len@24}
//! PrefixOrigin@32 SuffixOrigin@36 DadState@40 ValidLifetime@44 PreferredLifetime@48
//! LeaseLifetime@52 OnLinkPrefixLength@56`;
//! `SOCKADDR_INET`:`Family@0` · IPv4 `Addr@4`(整档 16 字节)· IPv6 `Addr@8..24 ScopeId@24`
//! (整档 28 字节)。本机实测每条适配器记录 `Length=448`、单播记录 `Length=64`、
//! `sockaddr` 自报 16(v4)/28(v6)——三处都与本表吻合。
//!
//! # 三处与旧仓的**有意**分歧
//! 1. **`description` 不回落成名字**:hanxi `platform/windows/net.go:120-126` 在
//!    `Description` 为空时写 `desc = name`,屏上"描述"那一格于是说的是接口名;而它的 sysinfo
//!    侧(`collect_windows.go:378-390`)压根没填 `Description`(`report.go:91` 声明了、全包零赋值点)。
//!    本口交 `Description` **原文**,空就是空,由方言层落 `Absent`("看着像"不是事实)。
//! 2. **`name` 回落可判别**:友好名为空才回落 GUID(同 hanxi `net.go:122-124`),但把"回落了"
//!    这件事留在 [`Adapter::name_from_guid`] 上说话。
//! 3. **环回/零条不是错误**:`ERROR_NO_MORE_ITEMS`(259)与空链一律 `Ok(vec![])`——
//!    "这台没有网卡"是事实;而 `ERROR_BUFFER_OVERFLOW` 在重探上限内仍失败是 [`NetifError::Api`]
//!    (读不到 ≠ 没有)。

use std::ffi::c_void;

/// 失败档。三件事分家:API 坏了(带原始码)/回包畸形(链不成序、字段越界)/这台不是 Windows。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NetifError {
    /// 系统调用失败,带**原始 win32 错误码**(`ERROR_ACCESS_DENIED` 5、`ERROR_INVALID_PARAMETER` 87
    /// 各有处置,不许折成一句"读不到")。
    #[error("win32 {api} 失败: code={code}")]
    Api { api: &'static str, code: u32 },
    /// 调用成功但回包不是它声称的形状(记录越过缓冲、`Next` 回指、指针落在表外、链触保险丝)。
    #[error("回包畸形:{0}")]
    Malformed(String),
    /// 非 Windows 没有 iphlpapi 数据源(签名不变,不许当"没有网卡"用)。
    #[error("bg_win32::netif 仅 Windows 有数据源")]
    Unsupported,
}

/// 本模块返回型。
pub type Result<T, E = NetifError> = std::result::Result<T, E>;

// ---------------------------------------------------------------------------
// 常量(逐项对 `iphlpapi.h` / `ifnsize.h` / `ws2ipdef.h`,与 x/sys 的取值互证)
// ---------------------------------------------------------------------------

/// `AF_UNSPEC`(0):v4+v6 一次要回(hanxi `net.go:57` 同档)。
pub const AF_UNSPEC: u32 = 0;
/// `AF_INET`(2)。
pub const AF_INET: u16 = 2;
/// `AF_INET6`(23)。
pub const AF_INET6: u16 = 23;
/// `GAA_FLAG_SKIP_ANYCAST`(0x2):本家不消费 anycast,跳过省解析。
pub const GAA_FLAG_SKIP_ANYCAST: u32 = 0x0000_0002;
/// `GAA_FLAG_SKIP_MULTICAST`(0x4):同上。
pub const GAA_FLAG_SKIP_MULTICAST: u32 = 0x0000_0004;
/// `GAA_FLAG_SKIP_DNS_SERVER`(0x8):DNS 服务器归 `netcfg` 那一族,不是档案面这十件要的格。
pub const GAA_FLAG_SKIP_DNS_SERVER: u32 = 0x0000_0008;
/// `ERROR_BUFFER_OVERFLOW`(111):`GetAdaptersAddresses` 探长度的正常回值(带所需字节数)。
pub const ERROR_BUFFER_OVERFLOW: u32 = 111;
/// `ERROR_NO_MORE_ITEMS`(259):这台没有适配器条目 —— **是事实,不是失败**。
pub const ERROR_NO_MORE_ITEMS: u32 = 259;
/// `MAX_ADAPTER_ADDRESS_LENGTH`(8):`PhysicalAddress` 数组长度。
pub const MAX_ADAPTER_ADDRESS_LENGTH: usize = 8;
/// 缓冲区重探上限(hanxi `net.go:33` `adaptersMaxRetries = 3` 同档):到顶仍溢出就出声,
/// **绝不**把"没读全"降级成"这台网卡少"。
pub const MAX_FETCH_RETRY: u32 = 4;
/// 链上适配器条数保险丝(触顶报 [`NetifError::Malformed`],不像 hanxi 那样默默截尾)。
pub const MAX_ADAPTERS: usize = 256;
/// 一块卡的单播记录上限(本机实测最多 10 条;触顶同样出声)。
pub const MAX_UNICAST_PER_ADAPTER: usize = 256;

// 记录内字段偏移(x64,见模块头偏移表)
const REC_LENGTH: usize = 0;
const REC_IF_INDEX: usize = 4;
const REC_NEXT: usize = 8;
const REC_ADAPTER_NAME: usize = 16;
const REC_FIRST_UNICAST: usize = 24;
const REC_DNS_SUFFIX: usize = 56;
const REC_DESCRIPTION: usize = 64;
const REC_FRIENDLY_NAME: usize = 72;
const REC_PHYSICAL_ADDRESS: usize = 80;
const REC_PHYSICAL_LENGTH: usize = 88;
const REC_FLAGS: usize = 92;
const REC_MTU: usize = 96;
const REC_IF_TYPE: usize = 100;
const REC_OPER_STATUS: usize = 104;
const REC_IPV6_IF_INDEX: usize = 108;
/// 读完固定字段所需的最小记录长度(`Ipv6IfIndex` 结尾)。
const REC_MIN: usize = REC_IPV6_IF_INDEX + 4;

const UNI_LENGTH: usize = 0;
const UNI_NEXT: usize = 8;
const UNI_ADDR_PTR: usize = 16;
const UNI_ADDR_LEN: usize = 24;
const UNI_PREFIX_ORIGIN: usize = 32;
const UNI_SUFFIX_ORIGIN: usize = 36;
const UNI_DAD_STATE: usize = 40;
const UNI_VALID_LIFETIME: usize = 44;
const UNI_PREFERRED_LIFETIME: usize = 48;
const UNI_LEASE_LIFETIME: usize = 52;
const UNI_ONLINK_PREFIX: usize = 56;
const UNI_MIN: usize = UNI_ONLINK_PREFIX + 1;

const SA_FAMILY: usize = 0;
const SA_V4_ADDR: usize = 4;
const SA_V6_ADDR: usize = 8;
const SA_V6_SCOPE: usize = 24;

/// `IfOperStatusUnknown`(0)。
pub const IF_OPER_STATUS_UNKNOWN: u32 = 0;
/// `IfOperStatusUp`(1)—— hanxi `net.go:147` 的 `isUp` 判据。
pub const IF_OPER_STATUS_UP: u32 = 1;
/// `IF_TYPE_ETHERNET_CSMACD`(6)。
pub const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
/// `IF_TYPE_SOFTWARE_LOOPBACK`(24)—— Go 的 `FlagLoopback` 判据(`interface_windows.go:77`)。
pub const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
/// `IF_TYPE_IEEE80211`(71,Wi-Fi)。
pub const IF_TYPE_IEEE80211: u32 = 71;
/// 环回口的 MTU 原值:Windows 对 loopback 报 `0xFFFFFFFF`(Go 折成 `-1` 再上屏,
/// `interface_windows.go:90-94`)。本口**交出原码**,折法归方言层(见 [`mtu_is_unbounded`])。
pub const MTU_UNBOUNDED: u32 = 0xFFFF_FFFF;

/// 偏移表按 x64 的 `IP_ADAPTER_ADDRESSES_LH` 写。32 位构建会在指针宽度上错位——
/// 与其静默交出一张错位的网卡表,不如**编译期出声**。
#[cfg(windows)]
const _: () = assert!(
    std::mem::size_of::<usize>() == 8,
    "bg_win32::netif 的偏移表按 x64 写;要 32 位构建就得另立一张表"
);

// ---------------------------------------------------------------------------
// 纯函数层(跨平台,判据靶子)
// ---------------------------------------------------------------------------

fn u16_at(bytes: &[u8], off: usize) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(raw))
}

fn u32_at(bytes: &[u8], off: usize) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

/// 指针字段:按本机指针宽度读(64 位档走 `u64`,32 位档走 `u32`,不留错位空间)。
fn ptr_at(bytes: &[u8], off: usize) -> Option<usize> {
    if std::mem::size_of::<usize>() == 8 {
        u64_le(bytes, off).map(|v| v as usize)
    } else {
        u32_at(bytes, off).map(|v| v as usize)
    }
}

fn u64_le(bytes: &[u8], off: usize) -> Option<u64> {
    let raw: [u8; 8] = bytes.get(off..off + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(raw))
}

/// 宽字符串(缓冲内偏移 → 串,截到 NUL 或缓冲末尾;越界即空串,不 panic)。
pub fn utf16_at(bytes: &[u8], off: usize) -> String {
    let mut units = Vec::new();
    let mut i = off;
    while i + 1 < bytes.len() {
        match u16_at(bytes, i) {
            Some(0) | None => break,
            Some(unit) => units.push(unit),
        }
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

/// ANSI/NUL 串(`AdapterName` 的接口 GUID 那一族)。非 UTF-8 字节走 lossy,不整格作废。
pub fn ascii_at(bytes: &[u8], off: usize) -> String {
    let mut out = Vec::new();
    let mut i = off;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 {
            break;
        }
        out.push(b);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// MAC:`1..=8` 字节 → 小写冒号分隔(与 Go `net.HardwareAddr.String()` 同形,
/// 即 hanxi `collect_windows.go:387` 那一格的形制)。空/超长 → `None`,不猜。
pub fn format_mac(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_ADAPTER_ADDRESS_LENGTH {
        return None;
    }
    let mut out = String::with_capacity(bytes.len() * 3 - 1);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(':');
        }
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{b:02x}"));
    }
    Some(out)
}

/// 字节 → 连续小写十六进制(`DriverDateData` 那类固定字节档案的展示形;与 hanxi 的
/// `%016x` 十六进制 FILETIME 是同一段字节的两种写法,谁在屏上用哪一档由方言层定)。
pub fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{b:02x}"));
    }
    out
}

/// `IF_OPER_STATUS` → 词表。
/// 表内 0..7 逐个给值(逐字抄 `ifnsize.h` 的枚举名,自造词就成了第二套口径);
/// 表外原码 → `None`,调用方按"这台报了个我没学的档"处理,不冒充 `unknown`。
pub fn oper_status_word(code: u32) -> Option<&'static str> {
    Some(match code {
        0 => "unknown",
        1 => "up",
        2 => "down",
        3 => "testing",
        4 => "unknown",
        5 => "dormant",
        6 => "notPresent",
        7 => "lowerLayerDown",
        _ => return None,
    })
}

/// `IF_TYPE_*` → 词表(只列已学的;表外 `None`,由调用方带原码说话)。
pub fn if_type_word(code: u32) -> Option<&'static str> {
    Some(match code {
        6 => "ethernet",
        9 => "tokenRing",
        23 => "ppp",
        24 => "loopback",
        53 => "propVirtual",
        54 => "propMultiplexor",
        71 => "ieee80211",
        131 => "tunnel",
        166 => "mobileBroadband",
        _ => return None,
    })
}

/// `OperStatus == 1`(hanxi `net.go:147` 同判)。
pub const fn is_up(oper_status: u32) -> bool {
    oper_status == IF_OPER_STATUS_UP
}

/// `IfType == 24`(hanxi `net.go:145`、Go `interface_windows.go:77` 同判)。
pub const fn is_loopback_type(if_type: u32) -> bool {
    if_type == IF_TYPE_SOFTWARE_LOOPBACK
}

/// Windows 对环回口报的"没有上限"MTU(原值 `0xFFFFFFFF`;Go 折成 `-1` 再上屏)。
pub const fn mtu_is_unbounded(mtu: u32) -> bool {
    mtu == MTU_UNBOUNDED
}

/// 一个 IP 地址(文本按 Go 的口径:IPv6 带 `%scope`,IPv4 不带)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpAddress {
    /// 地址族原码(`AF_INET`/`AF_INET6`;其余见 [`IpAddress::other`])。
    pub family: u16,
    /// 点分四段或压缩六段(带 `%zone`);族不认或字节不够 → `None`(不拿 0 凑一个假地址)。
    pub text: Option<String>,
}

impl IpAddress {
    /// 未知族:带原码说话。
    pub fn other(family: u16) -> Self {
        Self { family, text: None }
    }

    /// 是否 IPv4。
    pub const fn is_v4(&self) -> bool {
        self.family == AF_INET
    }

    /// 是否 IPv6。
    pub const fn is_v6(&self) -> bool {
        self.family == AF_INET6
    }
}

/// `SOCKADDR` 原始字节 → 地址(纯函数;判据吃固定字节样本)。
///
/// 长度口径:整段 `sockaddr` 由调用方按 `sockaddr.iLength` 截好交进来(v4 实测 16、v6 实测 28)。
/// 该族的地址体装不下时返回 [`IpAddress::other`] —— 半个地址比没地址更坏。
pub fn sockaddr_text(bytes: &[u8]) -> IpAddress {
    let family = u16_at(bytes, SA_FAMILY).unwrap_or(0);
    match family {
        AF_INET => {
            let Some(raw) = bytes.get(SA_V4_ADDR..SA_V4_ADDR + 4) else {
                return IpAddress::other(family);
            };
            let Ok(octets) = <[u8; 4]>::try_from(raw) else {
                return IpAddress::other(family);
            };
            IpAddress {
                family,
                // 复用 nettab 那一条 IPv4 打印码路(小端整数按字节直出),不另写第二张格式化表。
                text: Some(crate::nettab::format_ipv4(u32::from_le_bytes(octets))),
            }
        }
        AF_INET6 => {
            let Some(raw) = bytes.get(SA_V6_ADDR..SA_V6_ADDR + 16) else {
                return IpAddress::other(family);
            };
            let Ok(octets) = <[u8; 16]>::try_from(raw) else {
                return IpAddress::other(family);
            };
            let scope = u32_at(bytes, SA_V6_SCOPE).unwrap_or(0);
            IpAddress {
                family,
                text: Some(with_zone(&crate::nettab::format_ipv6(&octets), scope)),
            }
        }
        other => IpAddress::other(other),
    }
}

/// zone 拼接单独一个函数:判据要钉住"scope 0 不加 `%`"与"`%` 后是接口索引"两档。
/// 索引口径:`GetAdaptersAddresses` 在 `sockaddr_in6` 里给的是**接口索引**(本机实测
/// `fe80::…%14` 对应 `IfIndex=14`);折成接口名归呈现层,这里不猜名字。
fn with_zone(text: &str, scope: u32) -> String {
    if scope == 0 {
        text.to_string()
    } else {
        format!("{text}%{scope}")
    }
}

/// 一条单播地址(生命周期与来源档全交原码,不翻译)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unicast {
    /// 地址本身。
    pub address: IpAddress,
    /// `OnLinkPrefixLength`(本机实测 v4=24、v6=64/128)。
    pub prefix_len: u8,
    /// `PrefixOrigin` 原码(0..4)。
    pub prefix_origin: u32,
    /// `SuffixOrigin` 原码(0..5):`5` = 随机临时地址(hanxi `net.go:104` 靠它分"临时")。
    pub suffix_origin: u32,
    /// `DadState` 原码(重复地址检测档,不解读)。
    pub dad_state: u32,
    /// 三个生命周期(秒;`0xFFFFFFFF` = 无限,口径同 [`mtu_is_unbounded`])。
    pub valid_lifetime: u32,
    pub preferred_lifetime: u32,
    pub lease_lifetime: u32,
}

/// 一块网卡(链上一条记录,已解码)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    /// `Length`:记录自身字节数(本机实测 448)。
    pub record_length: u32,
    /// `IfIndex`(为 0 时按 [`index()`](Self::index) 退 `Ipv6IfIndex`,同 Go 口径)。
    pub if_index: u32,
    /// `Ipv6IfIndex`。
    pub ipv6_index: u32,
    /// `AdapterName`:接口 GUID 串(`{7C94EEE7-…}`)。
    pub guid: String,
    /// `FriendlyName`(本机 `以太网`/`WLAN`/`vEthernet (WSL (Hyper-V firewall))`)。
    pub name: String,
    /// `name` 是否来自 GUID 回落(见模块头分歧 2)。
    pub name_from_guid: bool,
    /// `Description`:驱动描述。**不回落**。
    pub description: String,
    /// `DnsSuffix`(本机实测全空)。
    pub dns_suffix: String,
    /// `PhysicalAddress[0..PhysicalAddressLength]`(环回口是空 Vec = 这块卡没有物理地址)。
    pub mac: Vec<u8>,
    /// `Mtu` 原码(环回是 `0xFFFFFFFF`)。
    pub mtu: u32,
    /// `IfType` 原码(词表见 [`if_type_word`])。
    pub if_type: u32,
    /// `OperStatus` 原码(词表见 [`oper_status_word`])。
    pub oper_status: u32,
    /// `Flags` 位原码(DNS eligible / tunnel 等,不解读)。
    pub flags: u32,
    /// `FirstUnicastAddress` 链上的全部单播地址(空 Vec = 这块卡没分到地址,是事实)。
    pub addresses: Vec<Unicast>,
}

impl Adapter {
    /// 屏上接口号(`IfIndex==0` 时退 `Ipv6IfIndex`,Go `interface_windows.go:57-60` 同判)。
    pub const fn index(&self) -> u32 {
        if self.if_index == 0 {
            self.ipv6_index
        } else {
            self.if_index
        }
    }

    /// `OperStatus == 1`。
    pub const fn up(&self) -> bool {
        is_up(self.oper_status)
    }

    /// `IfType == 24`。
    pub const fn loopback(&self) -> bool {
        is_loopback_type(self.if_type)
    }

    /// MAC 文本;没有物理地址(环回/隧道)→ `None`,与"读坏了"分家。
    pub fn mac_text(&self) -> Option<String> {
        format_mac(&self.mac)
    }

    /// 状态话术;没学过该档 → `oper{原码}`。
    pub fn status_word(&self) -> String {
        oper_status_word(self.oper_status)
            .map_or_else(|| format!("oper{}", self.oper_status), String::from)
    }

    /// 介质话术;没学过该档 → `type{原码}`。
    pub fn type_word(&self) -> String {
        if_type_word(self.if_type).map_or_else(|| format!("type{}", self.if_type), String::from)
    }
}

/// 绝对地址 → 缓冲内偏移。空指针或落在表外 → `None`(不猜、不越界读)。
fn abs_to_off(bytes: &[u8], base: usize, addr: usize) -> Option<usize> {
    if addr == 0 {
        return None;
    }
    let end = base.checked_add(bytes.len())?;
    if addr < base || addr >= end {
        return None;
    }
    Some(addr - base)
}

/// 原样交出偏移处的宽字符串(空指针/越界 → 空串:那一格"这台没填",不是失败)。
fn wide_field(bytes: &[u8], base: usize, ptr_off: usize) -> String {
    match abs_to_off(bytes, base, ptr_at(bytes, ptr_off).unwrap_or(0)) {
        Some(off) => utf16_at(bytes, off),
        None => String::new(),
    }
}

/// 原始缓冲 → 适配器链(纯函数,判据靶子)。
///
/// - `bytes`:整块表(链与所有字符串、`sockaddr` 都在这一块里);
/// - `start`:首条记录在 `bytes` 内的偏移(API 交回的首记录就是块首,传 0)。
///
/// 指针基址取 `bytes` 自己的首地址(实测口径:`GetAdaptersAddresses` 把链、串、`sockaddr`
/// 全写进调用方给的那一块缓冲,块内自指)⇒ 判据只要造一块**自指**的合成缓冲就能复现整条链,
/// 不需要真地址。记录序 = API 交回序(Windows 自己按接口跃点排,本层不重排——
/// 重排会把"这台的第一块默认网卡"说成另一块)。链上任何越界/回指/触顶一律 `Malformed`,不交半张表。
pub fn parse_adapters(bytes: &[u8], start: usize) -> Result<Vec<Adapter>> {
    let base = bytes.as_ptr() as usize;
    let mut out = Vec::new();
    let mut cur = start;
    let mut walked = 0usize;
    loop {
        if walked >= MAX_ADAPTERS {
            return Err(NetifError::Malformed(format!(
                "适配器链超过 {MAX_ADAPTERS} 条保险丝(链可能成环),已读 {} 条",
                out.len()
            )));
        }
        if cur + REC_MIN > bytes.len() {
            return Err(NetifError::Malformed(format!(
                "第 {walked} 条记录起点 {cur} 越界:缓冲只有 {} 字节,连固定字段都放不下",
                bytes.len()
            )));
        }
        let rec = &bytes[cur..];
        let record_length = u32_at(rec, REC_LENGTH).unwrap_or_default() as usize;
        if record_length < REC_MIN || cur + record_length > bytes.len() {
            return Err(NetifError::Malformed(format!(
                "第 {walked} 条记录声称长 {record_length},放不下(起点 {cur},缓冲 {} 字节)",
                bytes.len()
            )));
        }
        let phys_len = u32_at(rec, REC_PHYSICAL_LENGTH).unwrap_or_default() as usize;
        if phys_len > MAX_ADAPTER_ADDRESS_LENGTH {
            return Err(NetifError::Malformed(format!(
                "第 {walked} 条记录的物理地址长度 {phys_len} 超过 {MAX_ADAPTER_ADDRESS_LENGTH}"
            )));
        }
        // 指针字段一律按**记录起点 + 偏移**取(写成 `bytes[REC_*]` 会把每条卡片都读成第一条:
        // 判据 `chain_walks_in_api_order_and_decodes_every_field` 当场抓到过一次)
        let guid = match abs_to_off(bytes, base, ptr_at(rec, REC_ADAPTER_NAME).unwrap_or(0)) {
            Some(off) => ascii_at(bytes, off),
            None => String::new(),
        };
        let friendly = wide_field(bytes, base, cur + REC_FRIENDLY_NAME);
        let name_from_guid = friendly.is_empty();
        let name = if name_from_guid {
            guid.clone()
        } else {
            friendly
        };
        let mac = rec
            .get(REC_PHYSICAL_ADDRESS..REC_PHYSICAL_ADDRESS + phys_len)
            .map(<[u8]>::to_vec)
            .unwrap_or_default();
        let addresses = parse_unicast(bytes, base, cur, rec)?;
        out.push(Adapter {
            record_length: record_length as u32,
            if_index: u32_at(rec, REC_IF_INDEX).unwrap_or_default(),
            ipv6_index: u32_at(rec, REC_IPV6_IF_INDEX).unwrap_or_default(),
            guid,
            name,
            name_from_guid,
            description: wide_field(bytes, base, cur + REC_DESCRIPTION),
            dns_suffix: wide_field(bytes, base, cur + REC_DNS_SUFFIX),
            mac,
            mtu: u32_at(rec, REC_MTU).unwrap_or_default(),
            if_type: u32_at(rec, REC_IF_TYPE).unwrap_or_default(),
            oper_status: u32_at(rec, REC_OPER_STATUS).unwrap_or_default(),
            flags: u32_at(rec, REC_FLAGS).unwrap_or_default(),
            addresses,
        });
        walked += 1;
        let next = ptr_at(rec, REC_NEXT).unwrap_or(0);
        let Some(next_off) = abs_to_off(bytes, base, next) else {
            // 空指针 / 表外指针 = 链到头。表外那一档本该被 `abs_to_off` 判成"畸形",
            // 但 `Next == NULL` 是**合法的链尾**,所以这里只在非零越界时出声。
            if next != 0 {
                return Err(NetifError::Malformed(format!(
                    "第 {} 条记录的 Next 指到表外 {next:#x}",
                    walked - 1
                )));
            }
            break;
        };
        if next_off <= cur {
            return Err(NetifError::Malformed(format!(
                "第 {} 条记录的 Next 回指 {next_off}(当前位置 {cur}):链不成序,后面不读",
                walked - 1
            )));
        }
        cur = next_off;
    }
    Ok(out)
}

/// 走一条记录的 `FirstUnicastAddress` 链(带越界/回指/触顶卫兵)。
fn parse_unicast(bytes: &[u8], base: usize, rec_off: usize, rec: &[u8]) -> Result<Vec<Unicast>> {
    let mut out = Vec::new();
    let Some(mut cur) = abs_to_off(bytes, base, ptr_at(rec, REC_FIRST_UNICAST).unwrap_or(0)) else {
        return Ok(out);
    };
    let mut walked = 0usize;
    while walked < MAX_UNICAST_PER_ADAPTER {
        if cur + UNI_MIN > bytes.len() {
            return Err(NetifError::Malformed(format!(
                "记录 {rec_off} 的第 {} 个单播项起点 {cur} 越界(缓冲 {} 字节)",
                walked + 1,
                bytes.len()
            )));
        }
        let u = &bytes[cur..];
        let length = u32_at(u, UNI_LENGTH).unwrap_or_default() as usize;
        if length < UNI_MIN || cur + length > bytes.len() {
            return Err(NetifError::Malformed(format!(
                "单播项声称长 {length},放不下(起点 {cur},缓冲 {} 字节)",
                bytes.len()
            )));
        }
        let address = match abs_to_off(bytes, base, ptr_at(u, UNI_ADDR_PTR).unwrap_or(0)) {
            Some(off) => {
                // 只信 sockaddr 自报的长度:它说 16 就按 16 算,够不上该族的地址体就走
                // `IpAddress::other`,不去读结构后面的字节冒充地址。
                let sa_len = u32_at(u, UNI_ADDR_LEN).unwrap_or(0) as usize;
                let hi = off + sa_len.max(2).min(bytes.len().saturating_sub(off));
                sockaddr_text(&bytes[off..hi])
            }
            None => IpAddress::other(0),
        };
        out.push(Unicast {
            address,
            prefix_len: u.get(UNI_ONLINK_PREFIX).copied().unwrap_or_default(),
            prefix_origin: u32_at(u, UNI_PREFIX_ORIGIN).unwrap_or_default(),
            suffix_origin: u32_at(u, UNI_SUFFIX_ORIGIN).unwrap_or_default(),
            dad_state: u32_at(u, UNI_DAD_STATE).unwrap_or_default(),
            valid_lifetime: u32_at(u, UNI_VALID_LIFETIME).unwrap_or_default(),
            preferred_lifetime: u32_at(u, UNI_PREFERRED_LIFETIME).unwrap_or_default(),
            lease_lifetime: u32_at(u, UNI_LEASE_LIFETIME).unwrap_or_default(),
        });
        walked += 1;
        let next = ptr_at(u, UNI_NEXT).unwrap_or(0);
        let Some(next_off) = abs_to_off(bytes, base, next) else {
            if next != 0 {
                return Err(NetifError::Malformed(format!(
                    "记录 {rec_off} 的第 {walked} 个单播项 Next 指到表外 {next:#x}"
                )));
            }
            break;
        };
        if next_off <= cur {
            return Err(NetifError::Malformed(format!(
                "单播链回指 {next_off}(当前 {cur}),后面不读"
            )));
        }
        cur = next_off;
    }
    if walked == MAX_UNICAST_PER_ADAPTER {
        return Err(NetifError::Malformed(format!(
            "单播链超过 {MAX_UNICAST_PER_ADAPTER} 条保险丝(记录 {rec_off})"
        )));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// syscall 层(仅 Windows 有实体)
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[link(name = "iphlpapi")]
unsafe extern "system" {
    /// 第四个参数是**调用方自己分配的缓冲**(`PIP_ADAPTER_ADDRESSES`,不是指针的指针):
    /// 系统把链与所有字符串、`sockaddr` 都写进这一块,`Next` 一系的指针全落在块内。
    ///
    /// 一手依据(2026-12-07 本机实测,OS 临时目录的一次性探针):传 `Vec` 首地址 +
    /// `size=15000` 回 `0`,从该缓冲首地址走链读出 7 条(`以太网`/`WLAN`/`本地连接* 9`/
    /// `蓝牙网络连接`/`Loopback Pseudo-Interface 1`/`vEthernet (WSL …)`,MAC、单播地址、
    /// `Next` 偏移全部指回同一块缓冲)。hanxi 的 `net.go:52-58` 与 Go 标准库
    /// (`GOROOT/src/net/interface_windows.go` 的 `adapterAddresses`)同形制。
    ///
    /// 因此**没有需要还的系统块**:缓冲是 `Vec`,出作用域就还。也**不声明**
    /// `FreeMappedMemory`——本机 SDK 的 `iphlpapi.lib` 里没有这枚符号(主会话 2026-12-07
    /// `strings -i iphlpapi.lib` 实测:`GetAdaptersAddresses` 命中 5 次、
    /// `FreeMappedMemory`/`AllocateMappedMemory` 零命中),静态导入会让每个吃 bg-win32 的
    /// 测试 exe 在 link 期炸 `LNK2019`(`cargo check` 不链接,查不出来)。
    fn GetAdaptersAddresses(
        family: u32,
        flags: u32,
        reserved: *mut c_void,
        addresses: *mut u8,
        size: *mut u32,
    ) -> u32;
}

/// 本机全部网卡(含未启用/环回/虚拟;筛选归调用方 —— 本家只列"这台有什么")。
///
/// 两趟:先传空缓冲探所需大小(`ERROR_BUFFER_OVERFLOW` 111 是预期路径,同 [`crate::nettab`]
/// 的探表口径)→ 按回报值 `Vec` 一块缓冲取全表 → 原始字节交 [`parse_adapters`]
/// (基址 = 这块缓冲自己的首地址,链上指针全在块内);溢出重探 [`MAX_FETCH_RETRY`] 次仍不成
/// → 出声,不交半张表。
#[cfg(windows)]
pub fn adapters() -> Result<Vec<Adapter>> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 0;
    let probe = unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC,
            flags,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(size),
        )
    };
    if probe != 0 && probe != ERROR_BUFFER_OVERFLOW {
        return Err(NetifError::Api {
            api: "GetAdaptersAddresses(探长度)",
            code: probe,
        });
    }
    if size == 0 {
        // 探到 0 字节且回值不是"缓冲不够":成功回值下就是"这台一张网卡都没有"(交空表说话),
        // 失败回值上面已经出声。这里不猜一个默认缓冲大小(hanxi `net.go:30` 写死 15000 那一手不学)。
        return Ok(Vec::new());
    }
    for _ in 0..MAX_FETCH_RETRY {
        let mut buf = vec![0u8; size as usize];
        let mut capacity = size;
        let ret = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC,
                flags,
                std::ptr::null_mut(),
                buf.as_mut_ptr(),
                std::ptr::addr_of_mut!(capacity),
            )
        };
        if ret == ERROR_NO_MORE_ITEMS {
            return Ok(Vec::new());
        }
        if ret == 0 {
            let n = (capacity as usize).min(buf.len());
            buf.truncate(n);
            // 链就从这块缓冲的首地址起(hanxi/Go 同一形状);`capacity` 只是实际用量。
            return parse_adapters(&buf, 0);
        }
        if ret != ERROR_BUFFER_OVERFLOW || capacity == 0 {
            return Err(NetifError::Api {
                api: "GetAdaptersAddresses",
                code: ret,
            });
        }
        size = capacity;
    }
    Err(NetifError::Api {
        api: "GetAdaptersAddresses(重探上限内仍溢出)",
        code: ERROR_BUFFER_OVERFLOW,
    })
}

#[cfg(not(windows))]
pub fn adapters() -> Result<Vec<Adapter>> {
    Err(NetifError::Unsupported)
}
