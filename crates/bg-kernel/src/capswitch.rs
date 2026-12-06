//! 按能力单独开关(D57a 第 ⓪ 档)—— **动作执行面**的授权层:默认全关、fail-closed、无缓存。
//!
//! 出处与对齐:
//! - 旧仓语义参照 hanxi `internal/mcp/access.go`(九键默认全关 + 每次调用重读 +
//!   坏档/超限/version≠1/未知键一律整体拒读)与 `internal/mcp/guarded.go`
//!   A1/A2(杀伤类另需**物理分离**的 destructive.json 机主总闸,防面板逐键开关
//!   误操作顺带放行写工具)。
//! - 落盘口径走本仓 `jsonstore::save_json`(tmp + rename 原子写,坑 #159 族)与
//!   `bg-app/settings.rs` 的 `path/load/save` 形状(state 根下一个文件一个契约)。
//! - 批准范围出处:DECISIONS D53(网络六项)、D54(系统三项)、D57b(envcheck 只批装/升,
//!   "卸"不做)、D57a 顺序表(portkill 执行档"杀伤动作接 ⓪ 的开关")。
//!
//! # 默认关关的是什么
//! **动作执行面,不是查询/只读面。**只读档(`Tier::ReadOnly`:sysinfo、portkill 查询、
//! wifi、envcheck 检测半边)在本层**没有键、永不被闸**——否则 D57a ① 的 sysinfo 打样和
//! ② 的 portkill 查询档在"默认全关"下第一档就没法做(任务书设计约束 1)。
//! 出网 / 改机器 / 杀伤三档的**执行**动作才走本文件判定。
//!
//! # 坏档处理(不许静默)
//! 与 `settings.rs` 的"坏 app.json → 出厂默认 + debug 留痕"**刻意不同口径**:
//! 那是偏好档,丢了好歹是出厂态;这是授权档,坏档 ≠ "全关"这么轻描淡写——
//! 坏档必须让消费方**看得见**(Decision 变体 + reason + `tracing::warn`),
//! 否则"把文件写坏"就成了一条静默重置授权的攻击面/事故面。三档分别是:
//! - **坏 JSON / 超限 / 目录 / version≠1 / 尾随垃圾 / 缺 `grants` 对象 / 值类型错**:
//!   整体拒采信 → 所有受闸能力 `GrantUntrusted`(宁可错杀,绝不带病放行);
//!   `set` 同时拒整档回写,不静默抹掉坏档证据。
//! - **缺字段(grants 里没有某键)**:该键按默认关闭(合法态,hanxi 同口径),**不**牵连其他键。
//! - **未知键(grants 出现契约外键)**:整档拒采信(hanxi `DisallowUnknownFields` 同裁决)——
//!   键集是读写双方的契约,静默容忍 = 授权语义漂移的入口。
//!
//! # 无第二份真值
//! `check` 每次调用都重读两个文件,构造无状态、进程内不缓存:撤权/写坏立即生效
//! (hanxi access.go"GUI 撤权即时生效,MCP 会话内不养缓存"同纪律)。唯一真值 = 盘上文件。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::jsonstore;

/// 授权档文件名(state 根下;与 `settings.rs` 的 `app.json` 并列而**刻意分离**,
/// 理由见模块头与 `docs` 汇报:偏好档与授权档的坏档语义相反,不可同文件)。
pub const GRANTS_FILE_NAME: &str = "capabilities.json";
/// 杀伤类机主总闸文件名(面板**不写**此文件,机主手动开——照旧仓 A2"两文件两契约")。
pub const MASTER_FILE_NAME: &str = "destructive.json";
/// 当前唯一合法 schema 版本(升级必须双读过渡;读到不认识的版本 = 整体不采信)。
pub const SCHEMA_VERSION: u32 = 1;
/// 体积上限:授权档本应只有一小段 JSON,超限视为异常(hanxi 16 KiB 同值)。
pub const MAX_FILE_BYTES: u64 = 16 * 1024;

/// 风险档位。档位决定本层的判定形状:`ReadOnly` 永不被闸,其余必须显式放行,
/// `Kill` 还要叠加机主总闸。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// 只读查询面:无键、不授权、不受闸(默认全关停的是执行面,不是这一档)。
    ReadOnly,
    /// 主动出网 / 被动监听暴露面(D53 批 E:portscan/lan/fileshare/publicip)。
    Network,
    /// 改机器状态(D54 批 F + D57b:envcheck 装升、wsl)。
    Mutate,
    /// 杀伤动作(不可回滚):grants 显式 true **且** destructive.json 总闸开,才放行。
    Kill,
}

/// 受闸能力键。枚举**只增不改**(hanxi 遗键 `ocr` 的教训:删键会让存量合法档
/// 变"未知键"连坐封死全场;真要退役,保留键位做墓碑)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    // ── Tier::ReadOnly:查询面,无键,永不闸(D57a ①②③⑨ 的前半) ──
    /// 系统档案只读报告(D54 sysinfo 采集半边)。
    Sysinfo,
    /// portkill 的**查询档**:端口→PID/路径/指纹(D57a ②;④ 执行档才是 `Portkill`)。
    PortkillQuery,
    /// 已保存 WiFi 只读查询(D53 wifi,旧仓语义就是严格只读)。
    Wifi,
    /// envcheck 的**检测半边**:本地路径/版本/官方版本/Git 脱敏/空间(D57b 批准;
    /// 装/升是 `Envcheck`)。
    EnvcheckDetect,

    // ── Tier::Network:主动出网(键 = D53 六项之四项) ──
    /// 公网出口诊断(D57a ⑤;查询外部服务即出网,与纯本机只读分键,hanxi 同哲学)。
    PublicIp,
    /// 端口探测(TCP/HTTP/代理核验,D57a ⑦)。
    PortScan,
    /// 局域网扫描/ARP 可达性(D57a ⑥)。
    Lan,
    /// 局域网快传:常驻监听,被动暴露面(D57a ⑧)。
    FileShare,

    // ── Tier::Mutate:改机器状态 ──
    /// envcheck 装/升半边(D57b 批准"装/升";"卸"未批 → 本层**没有**卸键,也不许后人
    /// 顺手加一个复用此键)。
    Envcheck,
    /// WSL 发行版启停(D54/D57a ⑪)——**墓碑**:已拆为 `WslStart`/`WslStop` 两枚独立键
    /// (DATA_MIGRATION.md:104「子能力独立批准」)。留位不删的唯一理由:存量授权档写过
    /// `"wsl"` 键,删键 = 「未知键 ⇒ 整份文件不采信」连坐封死**全部**受闸能力
    /// (判据 `unknown_grant_key_fails_closed_for_entire_file`;hanxi 遗键教训,文件头注
    /// 「枚举只增不改」)。本键**零消费点**:方言层不再 check 它,设置页不给它出钮。
    Wsl,
    /// WSL 发行版启动(echo 探针拉起,改本机;与停止各批各闸,D57a ⑪)。
    WslStart,
    /// WSL 发行版停止(`wsl --terminate`,数据无损幂等;与启动各批各闸,D57a ⑪)。
    WslStop,

    // ── Tier::Kill ──
    /// portkill 执行档:结束进程(D57a ④"杀伤动作接 ⓪ 的开关";
    /// 二段式令牌/指纹复核归 bg-modules/portkill 本家,与旧仓 A3/A4 分层不冲突)。
    Portkill,
}

impl Capability {
    /// 全量键表(判据测试、面板与审计的枚举源;顺序 = 风险升序)。
    pub const ALL: &'static [Capability] = &[
        Capability::Sysinfo,
        Capability::PortkillQuery,
        Capability::Wifi,
        Capability::EnvcheckDetect,
        Capability::PublicIp,
        Capability::PortScan,
        Capability::Lan,
        Capability::FileShare,
        Capability::Envcheck,
        Capability::Wsl,
        Capability::WslStart,
        Capability::WslStop,
        Capability::Portkill,
    ];

    pub fn tier(self) -> Tier {
        match self {
            Self::Sysinfo | Self::PortkillQuery | Self::Wifi | Self::EnvcheckDetect => {
                Tier::ReadOnly
            }
            Self::PublicIp | Self::PortScan | Self::Lan | Self::FileShare => Tier::Network,
            Self::Envcheck | Self::Wsl | Self::WslStart | Self::WslStop => Tier::Mutate,
            Self::Portkill => Tier::Kill,
        }
    }

    /// 落盘键名;只读档**无键**(它的"开关"永远是开,不该出现在授权档里——
    /// 出现在档里反而按"未知键"拒采信,防止有人误以为只读也要授权)。
    pub fn key(self) -> Option<&'static str> {
        match self {
            Self::PublicIp => Some("publicip"),
            Self::PortScan => Some("portscan"),
            Self::Lan => Some("lan"),
            Self::FileShare => Some("fileshare"),
            Self::Envcheck => Some("envcheck"),
            // 墓碑的盘名**保留**:存量档里那行 `"wsl"` 必须还能被解析成合法键,
            // 否则整份授权档不采信(连坐)。它不再被任何动作 check,也不再出钮。
            Self::Wsl => Some("wsl"),
            Self::WslStart => Some("wsl_start"),
            Self::WslStop => Some("wsl_stop"),
            Self::Portkill => Some("portkill"),
            _ => None,
        }
    }

    /// **墓碑位**:键还在、盘名还认(存量档不许连坐),但**零消费点** —— 没有动词 check 它、
    /// 设置页不许为它出钮(`bg-app::settings::capability_rows` 据此把 `key` 置 None)、
    /// `toggle_capability` 据此拒切换。今天只有 `Wsl`(已拆 `wsl_start`/`wsl_stop`)一枚。
    pub const fn is_tombstone(self) -> bool {
        matches!(self, Self::Wsl)
    }

    /// 盘上键名 → 能力(含只读名一律判 None:只读名不是合法键,见 `key` 注)。
    pub fn from_key(key: &str) -> Option<Capability> {
        // `key()` 为 `None` 的那些(只读档)天生不可寻:它们没有键、不落盘、永不闸。
        // 空串必须先挡掉,否则 `Some("")` 与任何键都不等,但调用方会以为"找到了一个键"。
        if key.is_empty() {
            return None;
        }
        Self::ALL.iter().copied().find(|c| c.key() == Some(key))
    }

    /// 屏上一行说什么(设置页「能力授权」区的**唯一词表**,`bg-app::settings` 只搬运不改写)。
    /// 词表口径逐条对 `docs/refactor/DECISIONS.md` 的 D53/D54/D57a —— 这里写的是"这一档放行的是
    /// 什么动作",不是模块介绍(介绍在目录 description,两处各写就漂)。
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Sysinfo => "系统档案只读采集",
            Self::PortkillQuery => "端口占用查询(只读)",
            Self::Wifi => "已保存 WiFi 信息查询(只读)",
            Self::EnvcheckDetect => "开发环境检测(只读)",
            Self::PublicIp => "公网出口诊断(主动出网)",
            Self::PortScan => "端口扫描(主动出网)",
            Self::Lan => "局域网扫描(主动出网)",
            Self::FileShare => "局域网快传(监听端口并出网)",
            Self::Envcheck => "开发环境安装与升级(改本机)",
            Self::Wsl => "WSL 启停伞键(已拆两枚,仅存量兼容,不再消费)",
            Self::WslStart => "WSL 发行版启动(改本机)",
            Self::WslStop => "WSL 发行版停止(改本机)",
            Self::Portkill => "结束进程(杀伤动作)",
        }
    }

    /// 只读档的**屏上说明**(为什么这一行没有钮):话术单源在此,设置页不另写一句。
    pub const READ_ONLY_NOTE: &'static str =
        "只读能力:无键、不落盘、永不闸 —— 不需要授权,也没有可关的东西";
}

/// 一次放行判定的完整形状。**判定入口只有 [`check`]**;各变体互斥且必居其一,
/// 消费方拿到 `GrantUntrusted`/`MasterGate*` 时既是不放行、也是"坏档必须现形"的载体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// 只读档:不经授权,永不闸(设计约束 1 的直接体现)。
    ReadOnlyAllowed,
    /// 受闸档且已显式放行(杀伤档此变体意味着总闸也齐开)。
    Allowed,
    /// 合法默认态:文件缺失,或文件里没这个键/键为 false —— 默认关。
    NotGranted,
    /// capabilities.json 不可采信(坏 JSON/超限/version≠1/未知键/缺 grants/类型错):
    /// 受闸能力**全部**拒绝,reason 只作诊断与面板呈现。
    GrantUntrusted(String),
    /// 杀伤档 grants 已 true,但 destructive.json 总闸未开(不存在 / enabled=false)。
    MasterGateClosed(String),
    /// 杀伤档:destructive.json 存在但不可采信 —— 与"关"分开报,坏闸也要现形。
    MasterGateUntrusted(String),
}

impl Decision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::ReadOnlyAllowed | Self::Allowed)
    }
}

impl std::fmt::Display for Decision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadOnlyAllowed => f.write_str("只读查询档,不经授权闸"),
            Self::Allowed => f.write_str("已放行"),
            Self::NotGranted => f.write_str("未授权(默认关:文件缺失或键缺省/为 false)"),
            Self::GrantUntrusted(r) => write!(f, "授权档不可采信,全部受闸能力拒绝 —— {r}"),
            Self::MasterGateClosed(r) => write!(f, "杀伤总闸未开 —— {r}"),
            Self::MasterGateUntrusted(r) => write!(f, "杀伤总闸档不可采信 —— {r}"),
        }
    }
}

/// 授权档文件的读取状态(面板呈现"机主可见"用;与 `check` 同源,不另立真值)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrantFile {
    Missing,
    Ok(BTreeMap<String, bool>),
    Untrusted(String),
}

/// 机主总闸文件的状态。`Absent`/`Disabled` 都是合法关闭态;`Untrusted` 必须现形。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterGate {
    Absent,
    Disabled,
    On,
    Untrusted(String),
}

// ── 落盘结构 ─────────────────────────────────────────────────────

/// `state/capabilities.json`:
/// `{"version":1,"grants":{"portscan":true,"portkill":false}}`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapDoc {
    version: u32,
    grants: BTreeMap<String, bool>,
}

/// `state/destructive.json`: `{"version":1,"enabled":true}`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MasterDoc {
    version: u32,
    enabled: bool,
}

// ── 公共入口 ─────────────────────────────────────────────────────

/// 授权档路径(形状照 `settings::path`,装配根只传 state 根)。
pub fn path(state_root: &Path) -> PathBuf {
    state_root.join(GRANTS_FILE_NAME)
}

/// 机主总闸路径(面板不写它;写路径只存在于本文件的 `master_gate` 读取与机主手动)。
pub fn master_path(state_root: &Path) -> PathBuf {
    state_root.join(MASTER_FILE_NAME)
}

/// **判定入口**:某能力的*动作执行面*此刻是否放行。
///
/// 无状态:每次调用重读盘,进程内不养第二份真值 —— 撤权、写坏、机主手动开闸都
/// 在下一次调用立即生效。任何异常一律收敛为不放行(fail-closed),但异常形态
/// 如实进 [`Decision`] 变体与 reason,不压平成 `NotGranted`。
pub fn check(state_root: &Path, cap: Capability) -> Decision {
    let Some(key) = cap.key() else {
        return Decision::ReadOnlyAllowed;
    };
    match file_status(state_root) {
        GrantFile::Missing => Decision::NotGranted,
        GrantFile::Untrusted(reason) => {
            tracing::warn!(reason = %reason, capability = key, "capswitch: 授权档不可采信 —— 受闸能力全拒(fail-closed)");
            Decision::GrantUntrusted(reason)
        }
        GrantFile::Ok(grants) => {
            if !grants.get(key).copied().unwrap_or(false) {
                return Decision::NotGranted; // 缺键 = 默认关(hanxi 同口径),合法态
            }
            if cap.tier() == Tier::Kill {
                match master_gate(state_root) {
                    MasterGate::On => Decision::Allowed,
                    MasterGate::Absent => Decision::MasterGateClosed(format!(
                        "{} 不存在 —— 杀伤类默认关,须机主手动建档开闸(旧仓 A2 同形态)",
                        MASTER_FILE_NAME
                    )),
                    MasterGate::Disabled => Decision::MasterGateClosed(format!(
                        "{} 在场但 enabled=false",
                        MASTER_FILE_NAME
                    )),
                    MasterGate::Untrusted(reason) => {
                        tracing::warn!(reason = %reason, capability = key, "capswitch: 总闸档不可采信 —— 杀伤拒绝");
                        Decision::MasterGateUntrusted(reason)
                    }
                }
            } else {
                Decision::Allowed
            }
        }
    }
}

/// 授权档当前状态(面板"逐键开关 + 机主可见"的读侧;每次现读,无缓存)。
pub fn file_status(state_root: &Path) -> GrantFile {
    let file = path(state_root);
    let bytes = match read_capped(&file) {
        Ok(None) => return GrantFile::Missing,
        Ok(Some(b)) => b,
        Err(reason) => return GrantFile::Untrusted(reason),
    };
    let doc = match serde_json::from_slice::<CapDoc>(&bytes) {
        Ok(d) => d,
        Err(e) => {
            return GrantFile::Untrusted(format!(
                "{GRANTS_FILE_NAME} 不是合法单档 JSON(坏 JSON/尾随垃圾/类型不符): {e}"
            ))
        }
    };
    if doc.version != SCHEMA_VERSION {
        return GrantFile::Untrusted(format!(
            "{GRANTS_FILE_NAME} version={} 与本实现期望 {SCHEMA_VERSION} 不符(不认识的版本全拒)",
            doc.version
        ));
    }
    for key in doc.grants.keys() {
        if Capability::from_key(key).is_none() {
            return GrantFile::Untrusted(format!(
                "{GRANTS_FILE_NAME} 出现契约外键 \"{key}\"(未知键整体拒读,防授权语义漂移)"
            ));
        }
    }
    GrantFile::Ok(doc.grants)
}

/// 机主总闸当前状态(面板只读呈现;写侧只有"机主手动"一条路,见汇报 UI 建议)。
pub fn master_gate(state_root: &Path) -> MasterGate {
    let file = master_path(state_root);
    let bytes = match read_capped(&file) {
        Ok(None) => return MasterGate::Absent,
        Ok(Some(b)) => b,
        Err(reason) => return MasterGate::Untrusted(reason),
    };
    let doc = match serde_json::from_slice::<MasterDoc>(&bytes) {
        Ok(d) => d,
        Err(e) => {
            return MasterGate::Untrusted(format!("{MASTER_FILE_NAME} 不是合法单档 JSON: {e}"))
        }
    };
    if doc.version != SCHEMA_VERSION {
        return MasterGate::Untrusted(format!(
            "{MASTER_FILE_NAME} version={} 与本实现期望 {SCHEMA_VERSION} 不符",
            doc.version
        ));
    }
    if doc.enabled {
        MasterGate::On
    } else {
        MasterGate::Disabled
    }
}

/// `set` 的失败面(独立于 `crate::Error`,因为"只读档没有开关"与"坏档拒回写"
/// 都不是 IO/serde 原生语义,塞进公共 Error 反而稀释)。
#[derive(Debug, thiserror::Error)]
pub enum SetError {
    #[error("只读查询档没有开关:{0:?} 不受闸,授权面只关动作执行")]
    ReadOnly(Capability),
    #[error("授权档当前不可采信,拒绝整档回写(不静默抹掉坏档证据,先让人看见再修): {0}")]
    Untrusted(String),
    #[error(transparent)]
    Failed(crate::Error),
}

/// 逐键置位(面板/装配根的写侧入口)。读-改-写:只动传入的键,其余原样保留;
/// 缺档从空表起步;不可采信的档**拒写**(见 `SetError::Untrusted`),不覆盖现场。
pub fn set(state_root: &Path, cap: Capability, on: bool) -> Result<(), SetError> {
    let key = cap.key().ok_or(SetError::ReadOnly(cap))?;
    let mut grants = match file_status(state_root) {
        GrantFile::Missing => BTreeMap::new(),
        GrantFile::Ok(g) => g,
        GrantFile::Untrusted(r) => return Err(SetError::Untrusted(r)),
    };
    grants.insert(key.to_string(), on);
    let doc = CapDoc {
        version: SCHEMA_VERSION,
        grants,
    };
    jsonstore::save_json(&path(state_root), &doc).map_err(SetError::Failed)
}

/// 启动审计一行(装配根示例接缝:开机把授权态打进日志,坏档当场可见,
/// 不改变任何既有行为)。每次现读,与 `check` 同一真值来源。
pub fn audit_line(state_root: &Path) -> String {
    let grants = match file_status(state_root) {
        GrantFile::Missing => "授权档缺失(默认全关)".to_string(),
        GrantFile::Untrusted(r) => format!("授权档不可采信:{r}"),
        GrantFile::Ok(g) => {
            let on: Vec<&str> = g
                .iter()
                .filter(|(_, v)| **v)
                .map(|(k, _)| k.as_str())
                .collect();
            if on.is_empty() {
                "授权档在场,放行 0 键".to_string()
            } else {
                format!("授权档放行 {} 键: {}", on.len(), on.join(","))
            }
        }
    };
    let master = match master_gate(state_root) {
        MasterGate::Absent => "总闸缺失(杀伤关)".to_string(),
        MasterGate::Disabled => "总闸 enabled=false(杀伤关)".to_string(),
        MasterGate::On => "总闸已开".to_string(),
        MasterGate::Untrusted(r) => format!("总闸不可采信:{r}(杀伤关)"),
    };
    format!("capswitch —— {grants};{master}")
}

/// 读档通用前置:缺失=Ok(None)(合法默认态);目录/超限/其他 IO 错误=不采信 reason。
fn read_capped(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::metadata(file) {
        Ok(md) => {
            if md.is_dir() {
                return Err(format!("{} 是目录不是文件,不可采信", file.display()));
            }
            if md.len() > MAX_FILE_BYTES {
                return Err(format!(
                    "{} 体积 {} 字节超上限 {MAX_FILE_BYTES} —— 授权档本应只有一小段 JSON,超限视为异常",
                    file.display(),
                    md.len()
                ));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{} 元数据读取失败: {e}", file.display())),
    }
    std::fs::read(file)
        .map(Some)
        .map_err(|e| format!("{} 读取失败: {e}", file.display()))
}

// ── 单测(公开 API 的形状纪律,判据主战场在 tests/capswitch.rs) ──

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readonly_tier_has_no_disk_key() {
        // 设计约束 1:默认关关的是执行面;只读档无键 → 不可能被文件形状闸住。
        for cap in Capability::ALL {
            let readonly = cap.tier() == Tier::ReadOnly;
            assert_eq!(
                cap.key().is_none(),
                readonly,
                "{cap:?} 的档位与键位必须一致"
            );
        }
    }

    #[test]
    fn disk_keys_roundtrip_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for cap in Capability::ALL {
            let Some(key) = cap.key() else { continue };
            assert!(seen.insert(key), "落盘键 {key} 撞车");
            assert_eq!(
                Capability::from_key(key),
                Some(*cap),
                "键 {key} 必须映射回自身"
            );
        }
        assert_eq!(
            seen.len(),
            9,
            "受闸键必须恰为 D53/D54/D57b/D57a ⑪ 批准的那九枚:\
             publicip/portscan/lan/fileshare/envcheck/wsl(墓碑)/wsl_start/wsl_stop/portkill"
        );
        // 墓碑也占一个盘名(它必须占,否则存量档连坐)⇒ "九枚键"与"九枚在用的档"不是一回事:
        // 真正被动词 check 的只有八枚,这一位由 `tombstone_keeps_its_disk_key_but_owns_no_button`
        // 在测试面点名,不许被这里的人数悄悄抹平。
        assert!(
            Capability::Wsl.is_tombstone(),
            "wsl 已拆两枚,伞键必须标成墓碑,否则设置页会给出一个没人消费的钮"
        );
        assert!(
            Capability::from_key("sysinfo").is_none(),
            "只读名不是合法键"
        );
    }

    #[test]
    fn kill_tier_is_exactly_portkill() {
        // 杀伤档只此一枚;将来加杀伤键必须显式改这张表(不许把 Mutate 顺手升 Kill)。
        let kill: Vec<_> = Capability::ALL
            .iter()
            .filter(|c| c.tier() == Tier::Kill)
            .copied()
            .collect();
        assert_eq!(kill, vec![Capability::Portkill]);
    }

    #[test]
    fn cap_doc_shape_is_version_plus_grants_and_rejects_strays() {
        // 落盘形状与旧仓 access.json {"version":1,"tools":{...}} 同构(键名换 grants)。
        let text = serde_json::to_string(&CapDoc {
            version: SCHEMA_VERSION,
            grants: BTreeMap::from([("portscan".to_string(), true)]),
        })
        .unwrap();
        assert_eq!(text, r#"{"version":1,"grants":{"portscan":true}}"#);
        assert!(serde_json::from_str::<CapDoc>(r#"{"version":1,"tools":{}}"#).is_err());
        assert!(serde_json::from_str::<CapDoc>(r#"{"version":1,"grants":{}}"#).is_ok());
    }

    #[test]
    fn master_doc_rejects_unknown_fields_and_bad_types() {
        assert!(serde_json::from_str::<MasterDoc>(r#"{"version":1,"enabled":true}"#).is_ok());
        assert!(serde_json::from_str::<MasterDoc>(r#"{"version":1,"enabled":"yes"}"#).is_err());
        assert!(
            serde_json::from_str::<MasterDoc>(r#"{"version":1,"enabled":true,"extra":1}"#).is_err()
        );
    }
}
