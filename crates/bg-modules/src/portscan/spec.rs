//! portscan 的声明面(自建轨道,形状逐件照 `lan/spec.rs` + `portkill/spec.rs`)。
//! 此处只登记**本家不同的地方与"为什么不适用"**,不写第二份判据(档案 #2;事实单源在 `facts.rs`)。
//!
//! # 与 lan 轨形的三处不同( lan 是最近的一家,并发/取消/进度/红线全在那儿)
//! - **规模轴换向**:lan 收"网段"(CIDR/范围,上限 /20 = 4096 主机),本家收"单主机 + 端口集"
//!   (hanxi `models.go:14-15` 的 target/portRange 两栏 ⇒ 规模闸落在**端口数**上);
//! - **探测件住方言层**:lan 的取数件必须住装配根(ICMP/ARP 是 WinAPI,D60);本家的 TCP 是
//!   `std::net` 的既有能力(D66 原文)⇒ `net::StdProbe` 是内建默认件,`set_probe` 只是**替换**口,
//!   所以本家没有"探针未接线回缺件清单"那一路(那条红线在这里不适用:引擎**现在就**能扫,
//!   缺的只是授权)。闸目录缺失仍是 `gate_unwired`,那条照 lan/portkill;
//! - **进度/取消是真档**(照 lan,不是 sysinfo 那句"不适用"),终态 `cancelled` 说"不完整"。

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

/// hanxi `catalog.go:408` `Capabilities: []string{}`(目录侧能力标签为空表)。
/// 与下面的能力闸是两回事:目录标签是搜索/呈现元数据,授权执行面走
/// `bg_kernel::capswitch::Capability::PortScan`(Tier::Network、键 `portscan`、默认关)。
pub const CAPABILITIES: &[&str] = facts::CAPABILITIES;

/// 能力闸键(单源 `capswitch::Capability::PortScan.key()`,值 `"portscan"`,`capswitch.rs:136`)。
/// `portscan.scan` 与 `portscan.proxy_check` 执行前必过
/// `bg_kernel::capswitch::check(state_root, Capability::PortScan)`(D58 落地现状:
/// DECISIONS.md:326「④⑤⑥⑦⑧⑨⑩⑪ 各自落地时第一行必须 capswitch::check」)。
pub const CAP_SWITCH_KEY: &str = facts::CAP_KEY;

/// hanxi `catalog.go:409` Entrypoints = RPC + Navigation + Search(与 lan/sysinfo 同式)。
/// 刻意没有 install/version:那两个入口在百工侧由 `Module::spec()` 在场表达,本家回 `None`
/// 即整族出局(裁决同 `sysinfo/spec.rs`)。
pub const ENTRY_POINTS: &[&str] = facts::ENTRY_POINTS;

/// hanxi `catalog.go:410-411`:平台 windows、HostRange `*`、Permissions 空表。
pub const PERMISSIONS: &[&str] = facts::PERMISSIONS;
pub const PLATFORMS: &[&str] = facts::PLATFORMS;
pub const HOST_RANGE: &str = facts::HOST_RANGE;

/// 托管家族才有、自建轨道**一颗都不许出现**的动词(词表单源 `sysinfo/spec.rs`
/// `HOSTED_ONLY_VERBS` → 装配根 `bg-app/src/host_view.rs` BAND_SLOTS;此处按值抄列)。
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

/// **查询/声明档动词**(零出网、不过闸):计划屏 + 敏感面声明 + 预设端口表
/// (预设是 hanxi `presets.go:4-43` 的静态表,读它不碰网络,故**不过闸** ——
/// 判据 `presets_never_touch_the_gate` 用"关闸 + state_root 缺失"两路各测一次)。
pub const DECLARATION_VERBS: &[&str] =
    &["portscan.plan", "portscan.sensitivity", "portscan.presets"];

/// **动作档动词**(主动出网,必过 `Capability::PortScan` 闸):
/// - `portscan.scan`:单主机 + 端口集 → 有界并发 connect → 终态报告(四态 + 进度同账);
/// - `portscan.proxy_check`:一条代理的连通性 + 出口核验(hanxi `CheckProxy`,`proxyprobe.go:91-135`;
///   判通口径是**拿到出口 IP**,不是"握手过了就算通" —— D53:239);
/// - `portscan.cancel`:作废**当前在途**扫描(置本次 `bg_artifact::Cancel` 位)——机主即时权利,
///   与 `portkill::kill::cancel`、`lan::cancel_run` 同判:取消动作本身**不再过闸**。
///
/// **没有裸 `portscan`/`scan` 单步动词**,也没有"跳过范围红线"的参数(见 [`FORBIDDEN_ARGS`]);
/// 旧仓的 `CheckEgressIP`(不带代理的出口查询)在百工侧归 `publicip` 那一页,不在本家重复立项
/// (同 hanxi 自己也是两份列表并存:见 `netx/proxydial.go:295-298` 的未收口说明)。
pub const ACTION_VERBS: &[&str] = &["portscan.scan", "portscan.proxy_check", "portscan.cancel"];

/// 全部对外动词(声明面单源;判据据此扫谎报/扫越权)。
pub const ALL_VERBS: &[&str] = &[
    "portscan.plan",
    "portscan.sensitivity",
    "portscan.presets",
    "portscan.scan",
    "portscan.proxy_check",
    "portscan.cancel",
];

/// 一律**当场拒收**的参数名(范围红线不可绕过的机械面):塞 `public:true`/`force`/`any`
/// 一类把公网请进来,或塞 `hosts`/`targets`/`range`/`cidr` 想把单主机扫描扩成多主机横扫,
/// 一律拒并说为什么。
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
    "hosts",
    "targets",
    "range",
    "cidr",
];

/// 范围红线拒语(硬口径 2;与 `facts::RANGE_REDLINE_REFUSAL` 同源)。
pub const RANGE_REDLINE_REFUSAL: &str = facts::RANGE_REDLINE_REFUSAL;

/// 本家未实施面的拒语(登记而非假装):"扫描经代理中继"这一路在旧仓有(hanxi
/// `netx/proxydial.go:236-237` 的 SOCKS 隧道 dialer),本家首片**未做** ⇒ 带 `proxyUrl` 来
/// 请求扫描的调用**当场拒**并说清为什么,不静默按直连扫(那会把"过代理扫"演成"直连扫的结果")。
pub const UNIMPLEMENTED_REFUSAL: &str =
    "扫描经代理中继在百工侧未实施(旧仓有 SOCKS5 隧道扫描):本轮只有直连扫描 + 代理出口核验两颗钮,不做静默降级";

/// 未接线时的缺件清单数据源(与 `facts::WIRING_ITEMS` 同源;闸目录缺失时 `portscan.scan` 回它)。
pub fn decl_wiring_missing() -> &'static [&'static str] {
    facts::WIRING_ITEMS
}

/// 解析 `portscan.scan` 的 target 参数(注入面白名单,照 `lan::spec::parse_target_arg` 的
/// "形状即拒、不回显垃圾"纪律):必须是 JSON 字符串、去空白非空,再交给
/// [`super::redline::parse_target`] 做语法关;**范围红线在 `mod.rs::scan_run` 判**
/// (本机网段清单在 Engine 手里)。
pub fn parse_target_arg(value: Option<&serde_json::Value>) -> Result<std::net::Ipv4Addr, String> {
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
        return Err("扫描目标为空".into());
    }
    super::redline::parse_target(s)
}

/// 解析 `portExpression`/`ports` 参数:字符串 → 去重升序端口表(hanxi `ParsePortRange`)。
/// 数字/数组形态一律形状拒(同一份输入只许一种写法,免得两处解析口径漂移)。
pub fn parse_ports_arg(value: Option<&serde_json::Value>) -> Result<Vec<u16>, String> {
    let v = value.ok_or_else(|| "缺 ports 参数(端口表达式,如 80,443,8000-8005)".to_string())?;
    match v {
        serde_json::Value::String(s) => super::ports::parse_port_expr(s),
        other => Err(format!(
            "ports 参数形状不合法(须为端口表达式字符串,收到 {} 型)",
            json_shape(other)
        )),
    }
}

/// 单端口超时(ms):≤0 取默认档,>上限钳到 [`facts::MAX_PROBE_TIMEOUT_MS`]。
/// 钳位而不是拒:这一格在旧仓就是"传 0 走默认"(hanxi `scanner.go:218-220`),
/// 本家只多加一道上限(那上限借引擎既有的 15 秒档,D48①)。
pub fn parse_timeout_arg(value: Option<&serde_json::Value>) -> u64 {
    let raw = match value {
        Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0),
        _ => 0,
    };
    if raw <= 0 {
        facts::DEFAULT_PROBE_TIMEOUT_MS
    } else {
        (raw as u64).min(facts::MAX_PROBE_TIMEOUT_MS)
    }
}

/// 并发档:≤0 取默认,>上限钳到 [`facts::MAX_CONCURRENCY`](偏离登记见该常量注)。
pub fn parse_concurrency_arg(value: Option<&serde_json::Value>) -> usize {
    let raw = match value {
        Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0),
        _ => 0,
    };
    if raw <= 0 {
        facts::DEFAULT_CONCURRENCY
    } else {
        (raw as usize).min(facts::MAX_CONCURRENCY)
    }
}

/// 布尔档(deepDetect):缺省 = false(旧仓默认不做指纹,hanxi `models.go:20` 无默认值描述,
/// 但 `scanner.go:440` 的分支要求显式 true 才进 `lightweightProbe`)。
pub fn parse_bool_arg(value: Option<&serde_json::Value>) -> bool {
    matches!(value, Some(serde_json::Value::Bool(true)))
}

/// 节流档(rateLimitMs):非正数 = 不节流。
pub fn parse_rate_limit_arg(value: Option<&serde_json::Value>) -> u64 {
    match value {
        Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or(0).max(0) as u64,
        _ => 0,
    }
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

/// 自建模块的声明面(结构件与 `lan/spec.rs` 的 `NativeDecl` 一一对应)。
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
    pub progress: &'static str,
    pub cancel: &'static str,
    pub gate: &'static str,
    pub license: &'static str,
    pub icon_track: &'static str,
    pub nav_id: &'static str,
    pub nav_route: &'static str,
    pub description_full: &'static str,
    /// 并发/超时/规模三个数的成文处(与 `facts` 同源)。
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
    upstream: "无上游安装:不收纳 Nmap 等第三方扫描器(D53:239『不承诺 Nmap』),指纹是自有轻量实现",
    proof: "不适用:没有安装态可证(内建逻辑件,代码随宿主发布)",
    process: "不适用:零托管进程(探测件是方言层内的 std::net,D66 口径)",
    residue: "无:不落盘、不写注册表;扫描结果只在返回值/渲染里出现",
    cache: "无缓存:每次扫描重新探测(旧仓同样是每轮新建 dialer,scanner.go:222-229)",
    progress: "有:scanned/total/open 三计数 + 四态计数同一份账(见 facts::PROGRESS_KEYS)",
    cancel: "有:复用 bg_artifact::Cancel(D33/B8),逐 worker 派发前查位;取消回执说『不完整』绝不说『完成』",
    gate: "接:portscan.scan / portscan.proxy_check 前置 capswitch Capability::PortScan(Tier::Network、键 portscan、默认关);拒因取 Decision 的 Display 原文上屏",
    license: "无关再分发:不装东西、不携带厂商二进制;要披露的是主动出网(TCP 连接 + 协议字节)与代理凭据(只活一次)",
    icon_track: facts::NAV_ICON,
    nav_id: facts::NAV_ID,
    nav_route: facts::NAV_ROUTE,
    description_full: facts::HANXI_DESCRIPTION,
    max_concurrency: facts::MAX_CONCURRENCY,
    probe_timeout_ms: facts::DEFAULT_PROBE_TIMEOUT_MS,
    max_targets: facts::MAX_TARGET_PORTS,
}
});

pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目(单源)。分组取 hanxi `catalog.go:406` Category `network`;kind=Native(自建轨)。
pub const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Native,
    // 波次:与 lan/portkill 同判(已批准记账批次 D53/D57a ⑦);自建轨 wave:1 照抄。
    wave: 1,
    // hanxi catalog 无别名字段 ⇒ 百工新增(搜索面),不含厂商名。
    aliases: &[
        "portscan",
        "网络测试",
        "端口扫描",
        "扫描",
        "banner",
        "指纹",
        "代理",
        "连通性",
        "出口",
        "tcp",
    ],
    hidden: false,
    category: facts::CATEGORY,
    // 成品串逐字取 hanxi catalog.go:405:全句无「。/；/：」可裁,句中括号非尾部附注 ⇒ 整句照录,
    // 登记**无偏离**(裁剪口径与逐条取证见 registry.rs:33-51;形态闸靠句里的 ASCII 空格过)。
    description: facts::HANXI_DESCRIPTION,
};

pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}
