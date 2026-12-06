//! 已保存 WiFi 配置的只读查询面(DECISIONS D53 网络六项 / D57a 第③档)——
//! **纯只读:本文件不存在任何写入路径**,起 netsh 的参数恒为 `wlan show profiles`
//! 与 `wlan show profile name=<SSID> key=clear` 两种固定形状。
//!
//! # 路线裁决(为什么是 netsh 子进程,不是 wlanapi)
//! 一手证据是旧仓本体:hanxi `internal/modules/wifi/netsh.go` 全文只有 `exec.Command("netsh", …)`
//! 两条命令(`:41` 名单、`:63-64` 密码),**没有任何 wlanapi 调用**;双语标记表
//! (名单行 `:48`、密码行 `:70`)都是按 netsh 实况输出长出来的。照旧仓 = 照这条路;
//! 换 wlanapi(`WlanEnumInterfaces/WlanGetProfiles/WlanGetProfile`)要新 link 一个 DLL、
//! 且"UTF-8/UTF-16/ANSI 三形态解码 + 本地化标记"这套判据反而没有旧仓样本可对——收益不抵代价。
//! 子进程冷启纪律(`apppackage.rs` 头注)在此成立:本页是按需查询(自动进页查一次 +
//! 刷新钮),与旧仓同频,不做常驻。
//!
//! # 两层分离(照 [`crate::nettab`] 的硬纪律)
//! - **解析层(纯函数,跨平台)**:[`decode_output`] / [`classify_profiles`] / [`parse_ssids`] /
//!   [`parse_profile`] / [`ssid_arg_allowed`] / `Outcome::says` / `KeyState::says` ——
//!   字符串进、档位出,表驱动判据全在 `tests/wifi.rs`,零系统调用;
//! - **取数层(仅 Windows 有实体)**:[`query_profiles`] —— 名单一次、每配置密码一次,
//!   非 Windows 如实 [`WifiError::Unsupported`](口径同 `nettab::query_port` 的兜底,不是"没有")。
//!
//! # 四件事四套话术,谁也不许折进谁(任务书红线 2)
//! 1. **成功且 0 个** → [`Outcome::Vacant`]:枚举读通了,这台机器确实没存过 WiFi;
//! 2. **子进程起不来** → [`WifiError::Spawn`](Err 侧,屏上是错误条):netsh 本身跑不起来,
//!    这是执行故障,**不是**"没有 WiFi"(旧仓把它咽成空表的教训,`service.go:34-35`);
//! 3. **解析读不出** → [`Outcome::Unreadable`]:进程跑了、输出解不开/退出码非 0 且说不出"没网卡",
//!    "读不到"与"没有"是两个事实;
//! 4. **这台没无线网卡** → [`Outcome::NoInterface`]:netsh 明说没有无线接口/服务未运行,
//!    这是**本机形态**,不是失败,也不是空配置。
//!
//! 四档的 says 文本互不相同且各自点名自己不是什么(判据 `the_four_tiers_never_collapse`)。
//!
//! # 对旧仓的两处**有意**分歧(逐条钉在判据里)
//! 1. **枚举失败不再演成空表**:hanxi `service.go:34-35` 把 netsh 枚举失败落日志后回
//!    `[]Profile{}`(注释自己承认"前端将看到空列表(并非无配置)");百工把它抬进类型 ——
//!    `Unreadable`/`Spawn` 与 `Vacant` 由档位词分家,§0 头号禁句("把读不到演成没有")在这里堵死。
//! 2. **行级密码档不合并**:hanxi `netsh.go:30-32` 的兜底串「未设置密码或无法读取」把
//!    "开放网络(确无密码)"与"读不出"折成一句;百工按 [`KeyState`] 五行分档
//!    (present/absent/protected/unreadable/refused),开放网络说"无密码",提权缺口说"读不出",
//!    两者永远不互换。
//!
//! # 隐私与日志纪律(红线 3)
//! - SSID 是**用户可控串**(路由器名可任意起):进 netsh 参数前过 [`ssid_arg_allowed`]
//!   逐字符白名单闸,拒了就不发起密码查询(行落 `Refused` 档),**拒语不回显载荷**
//!   (错误串会进日志面;照 `portkill::parse_port_arg` 的同族纪律);
//! - 日志投影只有一条路:[`Profile::safe_log_line`] = SSID + 安全档 + **密码档位词**,
//!   密钥原文永不进(判据 `safe_log_line_carries_no_key`;屏侧遮罩是方言层与泵的事,
//!   本件只保证"日志这条通道里没有密钥"——两条通道各走各的,照 nettab 的口径);
//! - 本模块**零日志**:无 tracing/log 调用、无落盘,投影件只是纯函数,由消费方决定去留。
//!
//! # 无缓存(红线 4)
//! `query_profiles` 没有任何跨调用状态(静态变量零枚):两次查询 = 两次真跑 netsh。
//! hanxi `service.go:33` 的原注(「每次调用即时执行 netsh,不缓存明文密码」)在百工同样成立,
//! 判据落在方言层的计数接缝(`bg-modules/tests/wifi_spec.rs::two_queries_are_two_real_reads`)。

use std::fmt;

// ---------------------------------------------------------------------------
// 常量与标记表(双语;行号证据 = hanxi internal/modules/wifi/netsh.go)
// ---------------------------------------------------------------------------

/// CREATE_NO_WINDOW(hanxi `netsh.go:10` 同值 `0x0800_0000`,避免弹 cmd 黑框)。
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 名单行的标记(hanxi `netsh.go:48` 原表:「所有用户配置文件」/「User Profile」/
/// 「All User Profile」——第三个是第一个的英文形,第二个兜住 "User profiles" 段的单数行)。
const PROFILE_MARKERS: &[&str] = &["所有用户配置文件", "All User Profile", "User Profile"];

/// "这台没有无线子系统"的标记:无网卡或自动配置服务(wlansvc)未运行。
/// 英文形 "no wireless interface" 与 "Wireless AutoConfig" 是 netsh 的固定话术;
/// 中文形登记为**未证实项**(本机实测走英文输出,中文串按 hanxi 双语表形制预置)。
const NO_INTERFACE_MARKERS: &[&str] = &[
    "没有无线接口",
    "no wireless interface",
    "Wireless AutoConfig",
    "无线自动配置",
];

/// 结构在场标记:exit 0 且**只有表头没有条目**时,靠它裁决"枚举成功但 0 个"——
/// 有这个形状才是确证的空名单;什么都没有 = 读不出(不冒充 0 个)。
const LISTING_SHAPE_MARKERS: &[&str] = &[
    "Profiles on interface",
    "User profiles",
    "用户配置文件",
    "配置文件",
    "<None>",
];

/// 密码内容行的标记(hanxi `netsh.go:70` 原表:「关键内容」/「Key Content」)。
const KEY_CONTENT_MARKERS: &[&str] = &["关键内容", "Key Content"];

/// "Security key" 行(存在性轴)。中文形按本地化规律预置,未本机证实(见头注未证实项)。
const SECURITY_KEY_MARKERS: &[&str] = &["Security key", "安全密钥", "安全键"];

/// 无密码形状(先于 Present 判:「不存在」含「存在」、"Not present" 含 "Present")。
const NOT_PRESENT_MARKERS: &[&str] = &["Not present", "不存在", "未设置"];
/// 有密码但本行没抓到 Key Content(提权缺口档;同样先被 NOT 轴过滤)。
const PRESENT_MARKERS: &[&str] = &["Present", "存在"];

/// 认证方式行(屏上"安全档")。中文形同上,预置待证。
const AUTH_MARKERS: &[&str] = &["Authentication", "身份验证"];

// ---------------------------------------------------------------------------
// 行视图与档位(取数层的对外形状;方言层逐字段透传,不重写话术)
// ---------------------------------------------------------------------------

/// 一个已保存的 WiFi 配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// SSID(netsh 名单行原文,可能是任意用户命名)。
    pub ssid: String,
    /// 认证方式(如 "WPA2-Personal");该行没读到 = None(不拿空串冒充)。
    pub security: Option<String>,
    /// 密码档。
    pub key: KeyState,
}

impl Profile {
    /// 日志安全投影:**SSID + 安全档 + 密码档位词,密钥原文永不进**
    /// (头注隐私纪律;形制照 `nettab::Occupant::safe_log_line`)。
    /// SSID 里的控制字符在这一条通道就地折成 '?'(名单来自机器,日志面不许被
    /// 一个带换行的 SSID 撑成两行 —— nettab 的进程名没有这个问题,WiFi 名有)。
    pub fn safe_log_line(&self) -> String {
        format!(
            "wifi: ssid={} security={} key={}",
            log_sanitize(&self.ssid),
            self.security.as_deref().unwrap_or("?"),
            self.key.tier(),
        )
    }
}

/// 单行的密码档。五档各说各的事,`Absent` 与 `Unreadable` 永不互换(头注分歧 2)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyState {
    /// 读到了密钥原文(屏上默认遮罩由呈现层负责,见方言层 sensitivity;日志永不进)。
    Present(String),
    /// Security key 行明说"没有":开放网络,确无密码。
    Absent,
    /// 有密钥但本机权限读不出内容(普通权限查机器级配置等,需管理员)。
    Protected,
    /// 这一份配置的查询没读通(退出码非 0 / 输出解不开)——**不等于没有密码**。
    Unreadable(String),
    /// SSID 没过注入面闸([`ssid_arg_allowed`]),没有发起密码查询。
    Refused,
}

impl KeyState {
    /// 档位键(方言层 `keyTier` 字段单源)。
    pub const fn tier(&self) -> &'static str {
        match self {
            KeyState::Present(_) => "present",
            KeyState::Absent => "absent",
            KeyState::Protected => "protected",
            KeyState::Unreadable(_) => "unreadable",
            KeyState::Refused => "refused",
        }
    }

    /// 每一档的屏上说法(单源在此,方言层直接投影;present 档没有要补的话)。
    pub fn says(&self) -> String {
        match self {
            KeyState::Present(_) => String::new(),
            KeyState::Absent => "该网络没有密码(开放网络):确无,不是读不出".to_string(),
            KeyState::Protected => "存在密钥,但本机权限读不出明文(部分配置需管理员)".to_string(),
            KeyState::Unreadable(detail) => {
                format!("这一份的密码查询没有读通({detail}):读不出 ≠ 没有密码")
            }
            KeyState::Refused => {
                "该名称含不能作为查询参数的字符,未发起密码查询(拒绝原因不回显名称本身)".to_string()
            }
        }
    }

    /// 密钥原文只在 present 档存在;其余档位一律 None(屏侧按档位词呈现)。
    pub fn password(&self) -> Option<&str> {
        match self {
            KeyState::Present(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// 名单解析的中间档(纯函数 [`classify_profiles`] 的返回值)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    /// 名单读通了(可能为空 = 确证 0 个)。
    Profiles(Vec<String>),
    /// 这台没有无线子系统(网卡缺失/服务未运行)。
    NoInterface,
    /// 跑了但读不出:明细是脱敏后的一行摘录(≤120 字符,无控制字符)。
    Unreadable(String),
}

/// 一次查询的总结果。四档互斥(头注红线 2)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// 名单与逐份密码都走完了(行数 ≥ 1)。
    Saved(Vec<Profile>),
    /// 枚举成功且确为 0 份。
    Vacant,
    /// 这台没有无线网卡/服务未运行。
    NoInterface,
    /// 进程跑了、输出读不出 —— **不是**"没有配置"。
    Unreadable(String),
}

impl Outcome {
    pub fn profiles(&self) -> &[Profile] {
        match self {
            Outcome::Saved(v) => v,
            _ => &[],
        }
    }

    /// 档位键(方言层 `verdict` 字段单源)。
    pub const fn verdict(&self) -> &'static str {
        match self {
            Outcome::Saved(_) => "saved",
            Outcome::Vacant => "vacant",
            Outcome::NoInterface => "no-interface",
            Outcome::Unreadable(_) => "unreadable",
        }
    }

    /// 屏上口径一句话(话术单源;每档都点名自己"不是什么",判据扫互不折叠)。
    pub fn says(&self) -> String {
        match self {
            Outcome::Saved(v) => format!("本机有 {} 份已保存的 WiFi 配置", v.len()),
            Outcome::Vacant => {
                "无线配置枚举成功:这台机器确实没有保存过任何 WiFi 配置(0 个,不是读不出)".to_string()
            }
            Outcome::NoInterface => {
                "这台没有无线网卡,或无线自动配置服务(wlansvc)未运行:无从枚举 WiFi 配置 —— 这是本机形态,不是查询失败,也不是\u{201c}没有配置\u{201d}".to_string()
            }
            Outcome::Unreadable(detail) => {
                format!("netsh 的输出读不出({detail}):读不出不等于没有配置")
            }
        }
    }
}

/// 取数层失败档(只有"子进程本身起不来"与非 Windows 两种;跑了但读不出 = [`Outcome::Unreadable`])。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WifiError {
    #[error(
        "查询子进程起不来:netsh 无法执行({0}) —— 这是执行故障,不是\u{201c}没有 WiFi 配置\u{201d}"
    )]
    Spawn(String),
    #[error("bg-win32::wifi 仅 Windows 有数据源")]
    Unsupported,
}

// ---------------------------------------------------------------------------
// 解析层:解码(纯函数 + 一枚 kernel32 兜底)
// ---------------------------------------------------------------------------

/// netsh 输出解码:UTF-16LE/BE(BOM 识别)→ UTF-8 → 系统 ANSI(CP_ACP)三级。
/// 本机实测是英文标签 + UTF-8 的 SSID 字节(`show profiles` 重定向取证:
/// `寒夕` 落 `e5 af 92 e5 a4 95`);zh-CN 的 GBK 机器走第三级(旧仓把中文标记按
/// UTF-8 源码串硬比,GBK 字节永远不中 —— 这是百工侧修掉的第 3 处旧仓缺陷)。
#[must_use]
pub fn decode_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Some(s) = decode_utf16(bytes) {
        return s;
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.strip_prefix('\u{FEFF}').unwrap_or(s).to_string(),
        Err(_) => decode_ansi(bytes),
    }
}

/// UTF-16 形态识别:带 BOM 才按 UTF-16 解(无 BOM 的偶长缓冲不足以判定,宁可走 ANSI 兜底)。
fn decode_utf16(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|b| u16::from_le_bytes(*b)).collect();
        Some(String::from_utf16_lossy(&units))
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|b| u16::from_be_bytes(*b)).collect();
        Some(String::from_utf16_lossy(&units))
    } else {
        None
    }
}

#[cfg(windows)]
fn decode_ansi(bytes: &[u8]) -> String {
    const CP_ACP: u32 = 0;
    let need = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        )
    };
    if need <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut wide = vec![0u16; need as usize];
    let got = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            wide.as_mut_ptr(),
            need,
        )
    };
    if got <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&wide[..got as usize])
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MultiByteToWideChar(
        code_page: u32,
        flags: u32,
        src: *const u8,
        src_len: i32,
        dst: *mut u16,
        dst_len: i32,
    ) -> i32;
}

#[cfg(not(windows))]
fn decode_ansi(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

// ---------------------------------------------------------------------------
// 解析层:名单与密码(纯函数,表驱动判据靶子)
// ---------------------------------------------------------------------------

/// 取一行里第一个冒号(半角 `:` 或全角 `：`)之后的值,两侧裁空白。
/// SSID 里的冒号保留(hanxi `netsh.go:53-56` join(parts[1:], ":") 同语义)。
fn value_after_colon(line: &str) -> Option<&str> {
    // 半角 ':' 占 1 字节、全角 '：' 占 3 字节:切点必须按实际命中的宽度走,否则劈开多字节序列。
    let (at, w) = match (line.find(':'), line.find('：')) {
        (Some(a), Some(b)) if b < a => (b, '：'.len_utf8()),
        (Some(a), _) => (a, ':'.len_utf8()),
        (None, Some(b)) => (b, '：'.len_utf8()),
        (None, None) => return None,
    };
    let v = line[at + w..].trim();
    // 空值是形状行(如 "Control options:" 的下一行)而非取不到;名单侧按"非空才收"处理。
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn hits_any(line: &str, table: &[&str]) -> bool {
    table.iter().any(|m| line.contains(m))
}

/// 控制字符就地折成 '?'(日志面恒单行;`Profile::safe_log_line` 消费)。
fn log_sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_control() { '?' } else { c })
        .collect()
}

/// 从 `show profiles` 输出提取 SSID 名单(hanxi `netsh.go:40-57` 同语义)。
/// 行内值**不因控制字符被无声丢弃**(名单可见性优先,"假没"红线):带制表符的名字
/// 照列,它的参数通道由 [`ssid_arg_allowed`] 关(行落 `Refused` 档,仍看得见)。
/// 换行本身在按行切分时天然到不了值里 —— 名字里真有换行的配置是 netsh 输出形状之外,未证实项。
#[must_use]
pub fn parse_ssids(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        if !hits_any(line, PROFILE_MARKERS) {
            continue;
        }
        let Some(v) = value_after_colon(line) else {
            continue;
        };
        out.push(v.to_string());
    }
    out
}

/// 名单档裁决(纯函数):退出码 + 已解码文本 → [`Listing`] 三档。
/// 判序即判据:**没有无线子系统的话术优先**(那是本机形态);其次认名单行;
/// exit 0 且只有表头 = 确证 0 个;其余 = 读不出(空缓冲也算读不出,不演成"没有")。
#[must_use]
pub fn classify_profiles(exit_ok: bool, text: &str) -> Listing {
    if hits_any(text, NO_INTERFACE_MARKERS) {
        return Listing::NoInterface;
    }
    let ssids = parse_ssids(text);
    if !ssids.is_empty() {
        return Listing::Profiles(ssids);
    }
    if exit_ok && hits_any(text, LISTING_SHAPE_MARKERS) {
        return Listing::Profiles(Vec::new());
    }
    Listing::Unreadable(summarize(text, exit_ok).into_owned())
}

/// 失败摘要:首个非空行,剥控制字符,≤120 字节截断。不回显任何密码内容
/// (netsh 的失败话术里本来也不含;这条是纵深防御 + 判据扫描对象)。
fn summarize(text: &str, exit_ok: bool) -> std::borrow::Cow<'_, str> {
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or(if exit_ok {
            "(空输出)"
        } else {
            "(无输出)"
        });
    let cleaned: String = first.chars().filter(|c| !c.is_control()).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        return std::borrow::Cow::Borrowed(if exit_ok {
            "(空输出)"
        } else {
            "(非零退出,无文本)"
        });
    }
    match cleaned.char_indices().nth(120) {
        Some((at, _)) => std::borrow::Cow::Owned(cleaned[..at].to_string()),
        None => std::borrow::Cow::Owned(cleaned),
    }
}

/// SSID 参数闸(红线 3 的注入面):逐字符白名单 —— 控制字符、空白以外的一切
/// 引号/反引号/分号/管道/与/斜杠族一律拒。**拒语不回显载荷**(返回 bool,
/// 原因文案住 [`KeyState::Refused`] 的静态 says,永不拼入名字)。
/// 放行档:字母数字(含 CJK)、空白、`-_.~()` 与常见网络命名字符。
/// 依据:参数走 `CreateProcessW` 的 argv(不经 cmd 壳),shell 元字符本身惰性;
/// 拒它们是**形状纪律**(netsh 自己的 tokenizer 会把引号/反斜杠拆歪,拒比修稳),
/// 不是注入恐慌 —— 见头注隐私条。
#[must_use]
pub fn ssid_arg_allowed(ssid: &str) -> bool {
    !ssid.is_empty()
        && ssid.chars().all(|c| {
            !c.is_control()
                && !matches!(
                    c,
                    '"' | '\''
                        | '`'
                        | ';'
                        | '|'
                        | '&'
                        | '<'
                        | '>'
                        | '^'
                        | '!'
                        | '%'
                        | '$'
                        | '\\'
                        | '/'
                        | ':'
                        | '*'
                        | '?'
                        | '@'
                        | '#'
                )
        })
}

/// 单份配置的密码档(纯函数):`show profile name=… key=clear` 的输出 → (认证方式, 密码档)。
/// 判序:非零退出先拒;然后**先 NOT 后 PRESENT**(`Absent` 表在 `Present` 表前,
/// 中文「不存在」含「存在」子串,反过来就折档)。
#[must_use]
pub fn parse_profile(text: &str, exit_ok: bool) -> (Option<String>, KeyState) {
    if !exit_ok {
        return (
            None,
            KeyState::Unreadable(format!("netsh 非零退出,摘录 {}", summarize(text, exit_ok))),
        );
    }
    let mut security: Option<String> = None;
    let mut key_content: Option<Option<&str>> = None; // 外层=行在场, 内层=值非空
    let mut sec_line: Option<&str> = None;
    for line in text.lines() {
        if security.is_none() && hits_any(line, AUTH_MARKERS) {
            security = value_after_colon(line).map(str::to_string);
        }
        if key_content.is_none() && hits_any(line, KEY_CONTENT_MARKERS) {
            key_content = Some(value_after_colon(line));
        }
        if sec_line.is_none() && hits_any(line, SECURITY_KEY_MARKERS) {
            sec_line = Some(line);
        }
    }
    let key = match key_content {
        Some(Some(v)) => KeyState::Present(v.to_string()),
        Some(None) | None if sec_line.is_some_and(|l| hits_any(l, NOT_PRESENT_MARKERS)) => {
            KeyState::Absent
        }
        None if sec_line.is_some_and(|l| hits_any(l, PRESENT_MARKERS)) => KeyState::Protected,
        // 内容行在场但值为空、Security key 行又说 Present → 也是提权/机器密钥缺口
        Some(None) => KeyState::Protected,
        _ => KeyState::Unreadable("输出里没有密码行".to_string()),
    };
    (security, key)
}

// ---------------------------------------------------------------------------
// 取数层(仅 Windows)
// ---------------------------------------------------------------------------

/// 跑一次 netsh(stdout+stderr 并读——本机取证显示名单/错误文案都在 stdout,
/// 服务类报错在两路都出现过(未逐版证实),并读后 classify 的判序保证不错折档)。
#[cfg(windows)]
fn run_netsh(args: &[&str]) -> Result<(bool, String), WifiError> {
    let mut cmd = Command::new("netsh");
    cmd.args(args);
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        // 错误文本只含 OS 对"执行 netsh 这件事"的说明,不含参数载荷(argv 不经过它)。
        .map_err(|e| WifiError::Spawn(summarize(&e.to_string(), false).into_owned()))?;
    let mut bytes = out.stdout;
    bytes.extend_from_slice(&out.stderr);
    Ok((out.status.success(), decode_output(&bytes)))
}

#[cfg(windows)]
use std::process::Command;

/// 一次全量只读查询:名单 → 逐份密码。**每次都真跑子进程**(红线 4,零状态)。
///
/// 名字过不了 [`ssid_arg_allowed`] 的配置:SSID 照列(屏上的名字是已读通的事实),
/// 密码不发起查询,行落 `Refused` 档(注入面纪律,拒语不回显载荷)。
#[cfg(windows)]
pub fn query_profiles() -> Result<Outcome, WifiError> {
    let (ok, text) = run_netsh(&["wlan", "show", "profiles"])?;
    match classify_profiles(ok, &text) {
        Listing::Profiles(ssids) => {
            if ssids.is_empty() {
                return Ok(Outcome::Vacant);
            }
            let mut rows = Vec::with_capacity(ssids.len());
            for ssid in ssids {
                if !ssid_arg_allowed(&ssid) {
                    rows.push(Profile {
                        ssid,
                        security: None,
                        key: KeyState::Refused,
                    });
                    continue;
                }
                // 参数恒为固定形状:只有 "show"/"profile"/"name=…"/"key=clear" 四段,
                // 不存在把 SSID 拼成动词的通路(红线 1 的机械保证在 argv 形状,不靠自觉)。
                let arg = format!("name={ssid}");
                let (pok, ptext) = run_netsh(&["wlan", "show", "profile", &arg, "key=clear"])?;
                let (security, key) = parse_profile(&ptext, pok);
                rows.push(Profile {
                    ssid,
                    security,
                    key,
                });
            }
            Ok(Outcome::Saved(rows))
        }
        Listing::NoInterface => Ok(Outcome::NoInterface),
        Listing::Unreadable(detail) => Ok(Outcome::Unreadable(detail)),
    }
}

/// 非 Windows:无 netsh 数据源,如实 [`WifiError::Unsupported`] ——
/// 这条**不是**"这台没无线网卡"(那是 NoInterface 的事),口径同 `nettab`。
#[cfg(not(windows))]
pub fn query_profiles() -> Result<Outcome, WifiError> {
    Err(WifiError::Unsupported)
}

impl fmt::Display for Profile {
    /// Display 走 safe_log_line 同一形状:**任何 Display 都到不了密钥原文**
    /// (判据 `display_never_carries_the_key` 同时扫两通道,不留"看着无害其实泄漏"的缝)。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.safe_log_line())
    }
}
