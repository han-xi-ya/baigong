//! lan 的声明面(自建轨道,形状逐件照 `sysinfo/spec.rs` + `portkill/spec.rs`)。
//! 此处只登记**本家不同的地方与"为什么不适用"**,不写第二份判据(档案 #2;事实单源在 `facts.rs`)。
//!
//! # 与 sysinfo 轨形的两处不同
//! - **进度 / 取消是真档**(sysinfo 那两位写"不适用",本家**必须给出真档**——任务书硬口径
//!   2、3:有界并发 + 可取消 + 有进度,这正是 sysinfo 头注点名"后面几家照这一份抄"的活);
//! - **接能力闸**:sysinfo/portkill 查询档是 Tier::ReadOnly(无键、永不闸);本家是
//!   Tier::Network(`capswitch.rs:138`,落盘键 `lan` 默认关)⇒ **执行面前置 [`CAP_SWITCH_KEY`] 闸**,
//!   拒因用 `Decision` 的 Display 原文上屏(照 `portkill::kill::gate_refusal`),不折叠成"失败"。

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

/// hanxi `catalog.go:254` `Capabilities: []string{}`(目录侧"能力标签"为空表)。
/// **注意**:这与下面的能力闸是两回事——目录标签是搜索/呈现元数据,真正的**授权执行面**
/// 走 `bg_kernel::capswitch::Capability::Lan`(Tier::Network、键 `lan`、默认关)。
/// 本家刻意照旧仓留空表,不往目录标签里塞"lan-scan"(那是 hanxi `extapi/module.go:104` 的
/// **权限声明**,百工用 capswitch 键表达,不在 catalog Capabilities 面重复)。
pub const CAPABILITIES: &[&str] = &[];

/// 能力闸键(单源 `capswitch::Capability::Lan.key()`,值 `"lan"`,`capswitch.rs:148`)。
/// `lan.scan` 执行前必过 `bg_kernel::capswitch::check(state_root, Capability::Lan)`。
pub const CAP_SWITCH_KEY: &str = facts::CAP_KEY;

/// hanxi `catalog.go:253` Entrypoints = RPC + Navigation + Search(与 sysinfo 同式)。
/// **刻意没有** install/version —— 那两个入口在百工侧由 `Module::spec()` 在场表达,
/// 本家返回 `None` 即整族出局(裁决同 sysinfo/spec.rs)。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:257` Permissions 空表;`:256` 平台 windows、HostRange `*`。
/// (hanxi `extapi/module.go:104` 的 `PermLANScan = "lan-scan"` 是执行档权限,百工以
/// capswitch `Capability::Lan` 表达,不在 catalog 权限面重复声明。)
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族才有、自建轨道**一颗都不许出现**的动词(词表单源 sysinfo/spec.rs
/// `HOSTED_ONLY_VERBS` → 装配根 `bg-app/src/host_view.rs` BAND_SLOTS;此处按值抄列)。
/// 用途:判据 `declared_verbs_contain_no_hosted_actions` 双向扫本家每一颗钮(不许有,
/// 也不许顺手认领托管名单)。
pub const HOSTED_ONLY_VERBS: &[&str] = &[
    "install",
    "uninstall",
    "start",
    "stop",
    "set_active",
    "open_dir",
    "open_config_dir",
    "create_shortcut",
    "open_repo",
    "import_local",
    "terminate_external",
    "list_remote",
];

/// **查询/声明档动词**(无出网、不过闸):计划屏 + 敏感面声明。命名沿在册惯例,
/// 对照 `sysinfo::spec::QUERY_VERBS` / `portkill::spec::QUERY_VERBS`。
pub const DECLARATION_VERBS: &[&str] = &["lan.plan", "lan.sensitivity"];

/// **动作档动词**(主动出网,必过 `Capability::Lan` 闸):
/// - `lan.scan`:给一个目标(CIDR/范围/单 IP)→ 有界并发扫描 → 终态报告(进度同账);
/// - `lan.cancel`:作废**当前在途**扫描(置本次 `bg_artifact::Cancel` 位)——这是机主即时
///   权利,与 `portkill::kill::cancel` 同判:取消动作本身**不再过闸**(关闸也得能让你停手)。
///
/// **没有裸 `lan`/`scan` 单步动词**,也没有"跳过范围红线"的参数(见 [`FORBIDDEN_ARGS`])。
pub const ACTION_VERBS: &[&str] = &["lan.scan", "lan.cancel"];

/// 全部对外动词(声明面单源;判据据此扫谎报/扫越权)。
pub const ALL_VERBS: &[&str] = &["lan.plan", "lan.sensitivity", "lan.scan", "lan.cancel"];

/// 一律**当场拒收**的参数名(范围红线不可绕过的机械面):有人想塞 `public:true`/
/// `force`/`skip_check`/`allow_public` 一类把公网段请进来,或塞预豁免位,一律拒并说为什么。
pub const FORBIDDEN_ARGS: &[&str] = &[
    "public",
    "allowPublic",
    "allow_public",
    "force",
    "skipRedline",
    "skip_redline",
    "noCheck",
    "no_check",
    "any",
    "internet",
];

/// 范围红线拒语(硬口径 4;值与 `facts::RANGE_REDLINE_ORIGIN` 同源,措辞点名"只许本机局域网")。
pub const RANGE_REDLINE_REFUSAL: &str =
    "范围红线:只许扫描你自己的局域网(RFC1918 / 回环 / 链路本地 / 本机所在网段);公网地址段一律拒——对陌生人网络发探测包不是本模块的边界";

/// 未接线时的缺件清单数据源(与 `facts::WIRING_ITEMS` 同源;`lan.scan` 回它而非空结果)。
pub fn decl_wiring_missing() -> &'static [&'static str] {
    facts::WIRING_ITEMS
}

/// 解析 `lan.scan` 的 target 参数(注入面白名单,照 `portkill::parse_port_arg` 的"形状即拒、
/// 不回显垃圾"纪律):
/// - 必须是 **JSON 字符串**(数字/对象/数组一律形状拒);
/// - 去空白后非空;
/// - 交给 [`super::subnet::parse_target`] 做语法 + 规模(/20、4096)关;
/// - **范围红线在 `mod.rs::reply` 里判**(需本机网段清单,那一份在 Engine 手里,不在这里)。
///
/// 拒语只报形态/位置,不回显原始载荷。
pub fn parse_target_arg(value: Option<&serde_json::Value>) -> Result<String, String> {
    let v = value.ok_or_else(|| "缺 target 参数".to_string())?;
    let s = match v {
        serde_json::Value::String(s) => s,
        other => {
            return Err(format!(
                "target 参数形状不合法(须为字符串,收到 {} 型)",
                json_shape(other)
            ))
        }
    };
    if s.trim().is_empty() {
        return Err("target 为空".into());
    }
    // 语法 + 规模闸在此;越界的字符不回显,交给 parse_target 的中文拒因(它只报解析后地址)。
    let _ = super::subnet::parse_target(s)?;
    Ok(s.trim().to_string())
}

/// 类型名只出**形状词**,绝不出值(错误串会上日志,回显 = 把载荷搬进日志面)。
fn json_shape(v: &serde_json::Value) -> &'static str {
    use serde_json::Value;
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// 自建模块的声明面(结构件与 sysinfo/spec.rs `NativeDecl` 一一对应;本家进度/取消两位
/// 是**真档**,不再是"不适用")。
#[derive(Debug, Clone)]
pub struct NativeDecl {
    pub id: &'static str,
    pub name_cn: &'static str,
    pub module_version: &'static str,
    pub delivery: &'static str,
    pub platform: &'static [&'static str],
    pub host_range: &'static str,
    pub upstream: &'static str,
    pub proof: &'static str,
    pub process: &'static str,
    pub residue: &'static str,
    pub cache: &'static str,
    /// 进度:**真档**——三计数 `scanned/total/found` 同一份账(见 `facts::PROGRESS_KEYS`)。
    pub progress: &'static str,
    /// 取消:**真档**——复用引擎既有 `bg_artifact::Cancel`(D33/B8),逐 worker 派发前查位。
    pub cancel: &'static str,
    pub gate: &'static str,
    pub license: &'static str,
    pub icon_track: &'static str,
    pub nav_id: &'static str,
    pub nav_route: &'static str,
    pub description_full: &'static str,
    /// 并发/超时/规模三个数的成文处(与 `facts` 同源,声明面投影用)。
    pub max_concurrency: usize,
    pub probe_timeout_ms: u64,
    pub max_targets: usize,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| {
    NativeDecl {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    module_version: facts::HANXI_MODULE_VERSION,
    delivery: facts::HANXI_DELIVERY,
    platform: PLATFORMS,
    host_range: HOST_RANGE,
    upstream: "无上游安装:扫描的是这台机器所在的局域网,不收纳任何第三方工具",
    proof: "不适用:没有安装态可证(内建逻辑件,代码随宿主发布)",
    process: "不适用:零托管进程(探测件住装配根,经 LanProbe 接缝注入,不在本 crate 起子进程)",
    residue: "无:不落盘、不写注册表;扫描结果只在返回值/渲染里出现",
    cache: "无缓存:每次扫描重新探测(对照 hanxi service.go 单飞闸——同一时刻只跑一轮,不是缓存)",
    progress: "有:scanned/total/found 三计数同一份账(见 facts::PROGRESS_KEYS;分母=解析后主机数)",
    cancel: "有:复用 bg_artifact::Cancel(D33/B8),逐 worker 派发前查位;取消回执说『不完整』绝不说『完成』",
    gate: "接:执行面 lan.scan 前置 capswitch Capability::Lan(Tier::Network、键 lan、默认关);拒因取 Decision 的 Display 原文上屏",
    license: "无关再分发:不装东西、不携带厂商二进制;要披露的是主动出网(对网段发 ICMP/ARP)与发现的设备 IP/MAC",
    icon_track: facts::NAV_ICON,
    nav_id: facts::NAV_ID,
    nav_route: facts::NAV_ROUTE,
    description_full: facts::HANXI_DESCRIPTION,
    max_concurrency: facts::MAX_CONCURRENCY,
    probe_timeout_ms: facts::PROBE_TIMEOUT_MS,
    max_targets: facts::MAX_TARGETS,
}
});

pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目(单源)。分组取 hanxi `catalog.go:252` Category `network`;kind=Native(自建轨)。
pub const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Native,
    // 波次:与 sysinfo/portkill 同判(已批准记账批次 D53/D57a ⑥);自建轨 wave:1 照抄。
    wave: 1,
    // hanxi catalog 无别名字段 ⇒ 百工新增(搜索面),不含厂商名。
    aliases: &[
        "lan",
        "局域网",
        "扫描",
        "网段",
        "subnet",
        "设备发现",
        "在线设备",
        "arp",
        "ping",
        "lan-scan",
    ],
    hidden: false,
    category: facts::CATEGORY,
    // 成品串逐字取 hanxi catalog.go:249(无「。/；/：」可裁,整句照录,登记**无偏离**)。
    // 形态闸(含空格、≠ name_cn)按此串过:原句带 ASCII 空格、与「局域网扫描」不等,天然满足。
    description: facts::HANXI_DESCRIPTION,
};

pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}
