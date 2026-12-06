//! publicip 的**声明面** —— 自建轨道第六家(D57a ⑤,落位在 wifi③/envcheck⑨ 之后),轨道形状逐件照
//! `sysinfo/spec.rs`
//! 与 `portkill/spec.rs`(目录条目 kind=Native + `Module::spec()`=None + rpc 动词),
//! 此处只登记本家不同的地方:**这一家有闸**(portkill 查询档/wifi/envcheck 是只读档无键,
//! 本家 `Capability::PublicIp` = Tier::Network、键 `publicip`、默认关 ——
//! `bg-kernel/src/capswitch.rs` 的 `Capability::PublicIp`/`key()`/`tier()` 三处实证)。
//!
//! # 本档的边界
//! - **在档**:多源出口 IP 诊断(向 hanxi 同款源清单逐源 GET,四态话术逐源报告,
//!   不一致点名,全不可达走 Err"判不了");
//! - **不在档**:① Ping/Traceroute(hanxi `service.go:292/:405` 也住 publicip 包,
//!   但那是主动探测面,D53 把它派给 portscan 一族的家;本家**登记不实施**,
//!   动词不进词表,调用吃拒手 —— 见 [`UNIMPLEMENTED`] 与 `mod.rs` 分派);
//!   ② 网卡详情/网关/DNS(hanxi `service.go:33` adapters,归 sysinfo/wifi 家,
//!   `facts::ADAPTERS_GAP` 成文);③ 缓存(偏离理由 `facts::CACHE_DISCIPLINE`)。
//!
//! # 描述裁剪(偏离 D32 口径的成文处,先例 = portkill/spec.rs 头注)
//! hanxi `catalog.go:417` 原句「查看公网 IPv4/IPv6、局域网 IP、临时 IPv6、网关与 DNS」
//! 无「。/；/：」可裁,而「、」之后三件**不是本档能力**——沿用原句 = 屏上预告三件
//! 做不到的事(档案 #17 谎报族)。故裁到「IPv4/IPv6」为止并补本档标注;形态闸
//! (含空格、≠ name_cn)同步过。

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

/// 自建模块的能力位登记:与 sysinfo/portkill 查询档不同,本家**有闸** ——
/// capswitch 侧 `Capability::PublicIp` 的键名/档位/默认值以 `bg-kernel/src/capswitch.rs`
/// 为唯一真值(`key()=="publicip"`、`tier()==Tier::Network`、默认关),此处只引用不复制判定。
pub const CAPABILITY_KEY: &str = "publicip";
pub const CAPABILITY_TIER: &str = "Network(主动出网,默认关)";

/// hanxi `catalog.go:420` 入口面逐字继承(RPC + 导航 + 搜索;`:421`);
/// 刻意没有 install/version(裁决同 sysinfo/spec.rs —— `spec()` 返回 `None` 即整族出局)。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:422-423`:平台 windows、HostRange `*`、Permissions 空表
/// (旧仓零权限声明,但 PermNetwork 注释在 module.go:58 —— 百工侧的对应物是
/// capswitch 的 Network 档,见 [`CAPABILITY_KEY`])。
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族 + 执行动词,本家**一颗都不许出现**(词表出处 sysinfo/spec.rs:79
/// `HOSTED_ONLY_VERBS` + portkill/spec.rs `FORBIDDEN_DECLARATIONS`;两家注释都建议
/// 同批进册后合并到 registry 侧一份,本波照抄值,不跨目录 import 未注册邻居)。
pub const FORBIDDEN_DECLARATIONS: &[&str] = &[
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
    "terminate",
    "kill",
    "kill_elevated",
    "list_remote",
];

/// 本家动词面(命名沿在册惯例,对照 `portkill` 的 `port.*`、`sysinfo` 的 `report.*`)。
/// `ip.query` 是**唯一出网动词**,`ip.plan`/`ip.sensitivity` 纯本机投影不过闸。
pub const QUERY_VERBS: &[&str] = &["ip.query", "ip.plan", "ip.sensitivity"];

/// **只登记、不实施**的主动探测面:hanxi `service.go:292` `PingTarget`(默认 4 发)、
/// `:405` `TraceRoute`(maxHops 限深)+ 结果结构 `:264/:278/:388/:397`。
/// 本家不做的理由(逐条对任务书"依赖与边界"):① D53 把 ping/扫描面派给 portscan 家
/// (capswitch 独立键 `portscan`),复用了 `publicip` 键就是替别人放行;
/// ② 效果件是 ICMP/子进程(hanxi 侧经 platform/`exec`),注入接缝另立另批;
/// ③ 本批动词只有三颗 —— 调用 `net.ping`/`net.trace` 一律拒手并念本表原因。
pub const UNIMPLEMENTED: &[(&str, &str, &str, bool)] = &[(
    "net.ping / net.trace",
    "hanxi service.go:292(PingTarget)/:405(TraceRoute),住同一个包",
    "主动探测面归 portscan 一族(D53;capswitch 键 portscan),本家登记不实施——要立它另批另闸",
    false,
)];

/// 拒手话术(判据 `registered_verbs_refuse_with_their_own_reason` 消费)。
pub const UNIMPLEMENTED_REFUSAL: &str =
    "已登记未实施：ping/traceroute 属主动探测面，归 portscan 一族另批批准（D53）；本家只交多源出口诊断";

/// 自建模块的声明面(结构件与 portkill/spec.rs `NativeDecl` 一一对应;本家特有的一位:
/// `outbound` —— 出网面与闸的声明,查询档两家都没有这一族)。
#[derive(Debug, Clone)]
pub struct NativeDecl {
    pub id: &'static str,
    pub name_cn: &'static str,
    /// hanxi `module.go:37` Version(模块代码版本,无上游版本可言)。
    pub module_version: &'static str,
    /// hanxi `catalog.go:419` DeliveryBuiltinLogical。
    pub delivery: &'static str,
    /// hanxi `catalog.go:422` Compatibility{HostRange:"*", Platform:["windows"]};
    /// 本家取数件(装配根的 ureq GET)平台无关性其实成立,但**平台档跟旧仓与全家形制** ——
    /// 非 Windows 上装配根不注入探针,屏走 unwired 档如实说缺件。
    pub platform: &'static [&'static str],
    pub host_range: &'static str,
    /// 来源:外部查询服务清单(`facts::PROVIDERS_V4/V6`,逐源带行号,顺序即旧仓默认序)。
    pub upstream: &'static str,
    pub proof: &'static str,
    /// 进程面:零进程零子进程(GET 在装配根适配器线程里,起不起线程是它的事)。
    pub process: &'static str,
    pub residue: &'static str,
    /// 缓存:**无**(偏离旧仓 2 分钟 TTL 的三条理由在 `facts::CACHE_DISCIPLINE`)。
    pub cache: &'static str,
    pub progress: &'static str,
    pub cancel: &'static str,
    /// 能力闸(本家的立身条):`ip.query` 动手前过 `capswitch::check(state_root, PublicIp)`,
    /// 关闸/坏档 = `Decision` Display 原文上屏零折叠;plan/sensitivity 本机投影不过闸。
    pub gate: &'static str,
    /// 出网面声明(与 portkill 的 `execute_reserved` 对位:那家留的是"执行档边界",
    /// 这家留的是"出网即披露"——每次查询向 10 个外部服务暴露本机出口与 UA)。
    pub outbound: &'static str,
    pub license: &'static str,
    pub icon_track: &'static str,
    pub nav_id: &'static str,
    pub nav_title: &'static str,
    pub nav_route: &'static str,
    pub nav_order: u8,
    /// hanxi 原句(`catalog.go:417`;裁剪见文件头注,成品串在 ENTRY.description)。
    pub description_full: &'static str,
    pub permissions: &'static [&'static str],
    /// 登记未实施面的屏上出处(`UNIMPLEMENTED` 的投影说明位)。
    pub registered_unimplemented: &'static str,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| {
    NativeDecl {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    module_version: facts::HANXI_MODULE_VERSION,
    delivery: facts::HANXI_DELIVERY,
    platform: PLATFORMS,
    host_range: HOST_RANGE,
    upstream: "外部查询服务十个源：v4 六源 hanxi service.go:70-76、v6 四源 :80-84,清单与默认顺序逐字继承(逐源行号见 facts::PROVIDERS_*)",
    proof: "不适用：没有安装态可证(IsInitialized 恒真,module.go:74-76)",
    process: "不适用(本家零进程零子进程)：方言层纯判定,出网腿是装配根注入的 RemoteProbe(ureq 同步 GET,形制同 bg-artifact fetch.rs:1663)",
    residue: "无：不写注册表、不落盘、不建快捷方式;进程内无缓存无在途态(facts::CACHE_DISCIPLINE),取消后整份作废零残留(facts::CANCEL_DISCIPLINE)",
    cache: facts::CACHE_DISCIPLINE,
    progress: "不适用：一次查询 = 至多 10 个源串行,每源最坏 15 秒档;逐源进度今天不入协议(hanxi 侧同样无,service.go:102 起全程无进度通道),要立进度另批",
    cancel: facts::CANCEL_DISCIPLINE,
    gate: "ip.query 动手前必过 capswitch::check(state_root, Capability::PublicIp)：Tier::Network、键 publicip、默认关(有文件两档同 portkill 双闸形制,但本家是 Network 档——**不叠 destructive.json 总闸**,那是 Kill 档专属,capswitch.rs check() 实证);关闸/坏档 = Decision Display 原文上屏零折叠;ip.plan/ip.sensitivity 零出网不过闸",
    outbound: facts::SCREEN_NEEDS_OUTBOUND,
    license: "无关再分发：不装东西不携带厂商件;要披露的是**出网即披露**这件事本身(查询动作把出口 IP/时间/UA 交给清单中的服务,屏上 sensitivity 投影单源同文)",
    icon_track: facts::NAV_ICON,
    nav_id: facts::NAV_ID,
    nav_title: facts::NAV_TITLE,
    nav_route: facts::NAV_ROUTE,
    nav_order: facts::NAV_ORDER,
    description_full: facts::HANXI_DESCRIPTION,
    permissions: PERMISSIONS,
    registered_unimplemented: "ping/trace 登记于 UNIMPLEMENTED(hanxi service.go:292/:405 住同包),本批不实施不复用 portscan 键",
}
});

pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目(单源)。分组两证:catalog.go:418 Category network + module.go:53 GroupNetwork。
pub const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Native,
    // 波次:与 sysinfo/portkill 同判(已批准记账批次 D57a ⑤)。
    wave: 1,
    aliases: &[
        "publicip", "公网", "公网IP", "出口IP", "外网IP", "IP查看", "ip", "egress",
    ],
    hidden: false,
    category: facts::CATEGORY,
    // 裁剪偏离的成文处在文件头注「描述裁剪」;原句在 DECL.description_full,
    // 这里放成品串 —— sysinfo/portkill 同构(两位分立,不是抄了两遍)。
    description: "查看公网 IPv4/IPv6 —— 多源出口诊断，逐源报告不合并",
};

pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}
