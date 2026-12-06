//! portkill(第②档:**查询档**)的声明面 —— 自建轨道第二家,形状逐件照 `sysinfo`
//! (`mod.rs` 头注的轨道表),此处只登记本家不同的地方与"为什么不适用"。
//!
//! # 本档的边界(DECISIONS D57a,机主已批准整个 portkill,分批交付)
//! - **在档**:给定端口 → 占用者的 PID / 进程名 / 可执行完整路径 / 启动时刻 / 协议
//!   (v4/v6 × TCP/UDP),纯只读;
//! - **不在档**:**任何**结束进程的话术与动作声明。hanxi `service.go:139-258` 的
//!   `KillProcess/KillProcessElevated`、`module.go` 包注的 `PermKillProcess`、
//!   `catalog.go` 原句「复核后安全结束」的执行子句,全部留给第④档(另派,输入件
//!   `bg_win32::terminate::KillGate/TargetInfo/DenyReason` 已就位)。
//!   `facts::HANXI_FIELDS` 里被裁掉的 `isProtected` 红线位同属执行档 ——
//!   查询面一旦带它,"能不能杀"就顺着字段爬进屏了。
//! - **描述裁剪**(偏离 registry.rs:28-50 口径的**唯一**一处,原文进汇报):hanxi 原句
//!   「按端口定位占用进程，复核后安全结束」无「。/；/：」可裁,「，」后却是执行子句 ——
//!   执行面零声明的约束高于裁剪口径,故裁到「，」为止并补查询档标注;形态闸(含空格、
//!   ≠ name_cn)同步过。
//!
//! # 取数路线(裁决全文与实测代价在交付汇报,这里只落结论)
//! 旧仓查询 = iphlpapi 扩展表(`../hanxi/internal/platform/windows/port.go:16-29`),
//! 百工引擎侧同路线已实装并有判据(`bg-win32/src/nettab.rs`,16 条离线+真机只读全绿);
//! 本 crate 侧只有声明与投影 —— bg-modules 不许 unsafe(gate 实测)且按 2026-12-07 裁决
//! **不依赖 bg-win32**,所以 `mod.rs` 挂 `PortProbe` 注入缝,取数件住装配根(缝形同 sysinfo)。

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

/// 自建模块的能力位:与 sysinfo 同式**空表** —— 本档只读零出网,不触发能力开关层
/// (D57a ⓪ 管的是杀伤/出网类;第④档的 portkill 键 + 二段确认才是它的活)。
pub const CAPABILITIES: &[&str] = &[];

/// hanxi `catalog.go:398` 的入口面逐字继承(RPC + 导航 + 搜索);
/// **刻意没有** install/version —— 那两个入口在百工侧由 `Module::spec()` 在场表达,
/// 本家返回 `None` 即整族出局(裁决同 sysinfo/spec.rs:64-67)。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:399` 零权限(执行档的 PermKillProcess 不在本档,见文件头注);
/// `:399` 平台 windows、HostRange `*`。
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族才有、自建轨道**一颗都不许出现**的动词(词表出处 sysinfo/spec.rs:79
/// `HOSTED_ONLY_VERBS`,单源仍是 `bg-app/src/host_view.rs` 的 BAND_SLOTS 名单;
/// 此处按值抄列并加注 —— 两个未注册模块目录互 import 会让先注册的一家替另一家编译,
/// 两家同批进册后建议主会话合并到 registry 侧一份)。
/// **本家比 sysinfo 多禁一颗**:`terminate`(裸动词,hanxi RPC 面 `service.go:139/237`)
/// 是执行档动词,sysinfo 的表里没有它因为那家根本没有查杀概念。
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

/// 本家查询面(自建轨道的"查询"档;命名沿在册惯例,对照 `sysinfo::spec::QUERY_VERBS`)。
/// 没有 `port.listening` —— hanxi `ListListeningPorts`(`service.go:148-189`)是"全表列举",
/// 属执行档选靶的前置视图(D57a 第④档"先扫后杀"流程的第一半),本档任务书面只有
/// "给定端口→占用者",不顺手扩面;要立它另批。
pub const QUERY_VERBS: &[&str] = &["port.query", "port.plan", "port.sensitivity"];

/// 执行档动词(D57a ④,机主已批准整个 portkill):**二段式是唯一通路** ——
/// `kill.prepare` 只读侦察 + 发一次性令牌(无杀伤力),`kill.execute` 消费令牌 +
/// 实况三指纹复核后才经 `KillExec` 接缝动手,`kill.cancel` 作废(机主即时权利,不过闸)。
/// **裸 `kill`/`terminate`/`kill_elevated` 不存在为方法**(判据:精确名必须吃
/// unknown-method 拒),单步旁路在协议形状层面就不存在。
pub const EXEC_VERBS: &[&str] = &["kill.prepare", "kill.execute", "kill.cancel"];

/// kill 侧接线状态(unwired 回执数据源;与 `facts::WIRING_ITEMS` 的查询侧互补)。
/// **2026-12-07 主会话已落地**(TerminateKiller 适配器 + wire_native 三枚注入 +
/// native_wiring 真机判据在场):本表保留为**防御档**内容(unwired 回执仍会引用它,
/// 正常装配下不再出现;条目文本与已接状态同源,不在别处抄第二份)。
pub const KILL_WIRING_ITEMS: &[&str] = &[
    "已接(装配根 bootstrap::TerminateKiller,2026-12-07):KillExec 两方法 = probe_target+KillGate 的 LiveProbe 投影 / terminate_target 单目标档的 KillReceipt 投影",
    "已接(装配根 wire_native,2026-12-07):set_killer / set_gate_state_root(= Core.state_root;capswitch 两份授权档所在)与 set_probe 三枚同注,返回值判 1 生效",
    "PortProbe(查询档接缝)已由装配根 bootstrap::NettabProbe 注入(离线三条 + 真机自靶绿):本缺件档为防御形态,正常装配下不再出现",
];

pub fn decl_wiring_missing() -> &'static [&'static str] {
    KILL_WIRING_ITEMS
}

/// 注入面端口参数白名单(照 `apppackage.rs` 的"字符白名单当场拒"口径,任务书点名档)。
/// JSON 数字:必须是无小数的整数(serde `as_u64` 天然拒浮点/负数),界 1..=65535。
/// JSON 字符串:**逐字符**必须是 ASCII 数字 —— `;`、反引号、换行、引号、空格、符号、
/// 正负号、全角数字、前后空白一律当场拒,再查界。
/// 其它形状(bool/null/array/object)一律形状拒。
/// 拒语**不回显原载荷**(错误串会上日志,回显 = 把注入串搬进日志面),只报形状/位置/长度。
pub fn parse_port_arg(value: Option<&serde_json::Value>) -> Result<u16, String> {
    let v = value.ok_or_else(|| "缺 port 参数".to_string())?;
    let candidate: Result<u64, String> = if let Some(n) = v.as_u64() {
        Ok(n)
    } else if let Some(s) = v.as_str() {
        if s.is_empty() {
            return Err("端口字符串为空".into());
        }
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            // 首个非白名单字节只报**位置**不报**内容**(同"不回显"纪律)。
            let bad = s
                .bytes()
                .position(|b| !b.is_ascii_digit())
                .map(|i| i + 1)
                .unwrap_or(0);
            return Err(format!("端口字符串含白名单外字符(第 {bad} 字节起)"));
        }
        Ok(s.parse::<u64>()
            .map_err(|_| "端口数字超出可解析范围(长度异常)".to_string())?)
    } else {
        return Err(format!("端口参数形状不合法(收到 {} 型)", json_shape(v)));
    };
    let n = candidate?;
    if n == 0 || n > u64::from(u16::MAX) {
        return Err(format!("端口号超出 1..=65535(收到 {n})"));
    }
    Ok(n as u16)
}

/// 类型名只出**形状词**,绝不出值。
fn json_shape(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number(非无符号整数档)",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

/// 自建模块的声明面(结构件与 sysinfo/spec.rs `NativeDecl` 一一对应,含它 2026-12-07
/// 补上的兼容面两枚;本家特有的一位:`execute_reserved` —— 执行档归属声明,查询档话术的总闸)。
#[derive(Debug, Clone)]
pub struct NativeDecl {
    pub id: &'static str,
    pub name_cn: &'static str,
    /// 模块自身代码版本(hanxi `module.go:38`);无上游可装,版本表不适用。
    pub module_version: &'static str,
    /// 交付形态(`catalog.go:397` `DeliveryBuiltinLogical`)。
    pub delivery: &'static str,
    /// 兼容面(`catalog.go:399` `Compatibility{HostRange:"*", Platform:["windows"]}`)。
    /// 本家取数是 iphlpapi/kernel32 ⇒ 平台档**只有 windows**:非 Windows 上 `nettab::query_port`
    /// 回 `Unsupported`,屏上走"无数据源"档如实说,而不是回一张空表。
    pub platform: &'static [&'static str],
    pub host_range: &'static str,
    /// 来源:采集的是**这台机器的连接表**,零第三方件。
    pub upstream: &'static str,
    pub proof: &'static str,
    /// 进程面:本家**不托管任何进程**;查询取数是一次 iphlpapi 表调用(引擎在 bg-win32,
    /// 零子进程 —— 这正是弃 A 路 PowerShell 的实测理由之一)。
    pub process: &'static str,
    pub residue: &'static str,
    pub cache: &'static str,
    /// 进度:单次同步表读,毫秒级(无子进程冷启,**这是路线裁决的直接受益位** ——
    /// PowerShell 档 ~1s 冷启才需要考虑在途态)。
    pub progress: &'static str,
    pub cancel: &'static str,
    /// 调用门:查询档只读零出网,今天不需要 D57a ⓪ 放行;**第④档必须接**(portkill 键
    /// + 二段确认 token),这条边界写死在 DECL 里防止执行批"顺手绕过"。
    pub gate: &'static str,
    pub license: &'static str,
    pub icon_track: &'static str,
    pub nav_id: &'static str,
    pub nav_title: &'static str,
    pub nav_route: &'static str,
    pub nav_order: u8,
    /// hanxi 原句功能说明(`catalog.go:394`,含执行档子句;裁剪口径见文件头注,
    /// 屏上生效串在 ENTRY.description —— 原句/成品两位分立,sysinfo 同构)。
    pub description_full: &'static str,
    /// hanxi `catalog.go:399` Permissions 空表(执行档的 PermKillProcess 不在本档)。
    pub permissions: &'static [&'static str],
    /// 执行档边界声明(D57a ④ 已按批准进场:协议在 kill.rs,效果仍隔双闸+令牌;
    /// 这里写的是**永不进本家**的四件事,防后批顺手扩面)。
    pub execute_reserved: &'static str,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| {
    NativeDecl {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    module_version: facts::HANXI_MODULE_VERSION,
    delivery: facts::HANXI_DELIVERY,
    platform: PLATFORMS,
    host_range: HOST_RANGE,
    upstream: "无上游安装：本家读的是这台机器自己的 iphlpapi 连接表（port.go:16-29 同件）",
    proof: "不适用：没有安装态可证（IsInitialized 恒真，module.go:59-60）",
    process: "不适用（本家零进程零子进程）：表读直调 iphlpapi，属主信息直调 kernel32——查询档连 PowerShell 都不起，这是路线裁决的直接结论",
    residue: "无：不写注册表、不落盘、不建快捷方式；hanxi 的统一历史留档（service.go:349）被百工推翻——路径不入日志，见 facts::LOG_PROJECTION",
    cache: "无缓存：每次查询现读系统表（hanxi service.go:40 原注「每次 RPC 即时快照系统表」；照抄——占用是瞬变事实，缓存即撒谎）",
    progress: "不适用：单次同步表读毫秒级，无在途态可报（子进程冷启档才需要它——路线裁决已排除）",
    cancel: "不适用：单次 API 取表无取消面可参照（对照 hanxi QueryPort 连 context 参数都没用，service.go:62）",
    gate: "查询档不适用（只读零出网）；第④档的结束进程动作**必须**过 portkill 键 + 二段确认（D57a ⓪，access.json/mcp/destructive.json 两闸齐开）",
    license: "无关再分发：不装东西、不携带厂商件；要披露的是内容敏感面（占用者的完整镜像路径与进程清单是机器信息）",
    icon_track: facts::NAV_ICON,
    nav_id: facts::NAV_ID,
    nav_title: facts::NAV_TITLE,
    nav_route: facts::NAV_ROUTE,
    nav_order: facts::NAV_ORDER,
    description_full: facts::HANXI_DESCRIPTION,
    permissions: PERMISSIONS,
    execute_reserved: "执行档（④）已按二段式落方言层：kill.prepare/execute/cancel（kill.rs）；真杀伤仍隔双闸（capswitch Portkill：grants 显式 true ∧ destructive 总闸开）+ 一次性令牌 + 实况三指纹复核 + 拒杀名单按实况再判。本家不声明：连坐子孙、跨权限通道、任何预豁免位、单步旁路动词",
}
});

pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目(单源)。分组三证:catalog.go:395 "system" + module.go:54 GroupSystem。
pub const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Native,
    // 波次:与 sysinfo 同判(已批准记账批次 D57a ②);自建轨第一家定的 wave:1 照抄。
    wave: 1,
    aliases: &[
        "portkill",
        "端口",
        "释放端口",
        "端口占用",
        "占用端口",
        "端口查询",
        "port",
    ],
    hidden: false,
    category: "system",
    // 裁剪偏离的成文处(文件头注「描述裁剪」):原句在 DECL.description_full,这里放的是
    // 成品串 —— sysinfo 先例同构(DECL 原句 / ENTRY 成品两位分立,不是抄了两遍)。
    // 登记当天 registry 的形态闸(含空格/≠ name_cn)按此串过。
    description: "按端口定位占用进程 —— 查询档只读",
};

pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}
