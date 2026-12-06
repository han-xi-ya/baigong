//! wifi(已保存 WiFi 配置只读查询)的声明面 —— 自建轨道第三家,形状逐件照
//! `sysinfo/spec.rs`(B 路裁决定义)与 `portkill/spec.rs`,此处只登记本家不同的地方。
//!
//! # 本家边界(DECISIONS D53 六项之一 / D57a 第③档,机主已批)
//! - **在档**:这台机器存过的 WiFi 配置名单 + 每份的安全档与密码档位(明文仅经
//!   显式 copy 动作出境,屏上默认遮罩);
//! - **不在档**:**任何**写形状 —— 不连接、不断开、不增删改配置、不 `netsh wlan set/delete`。
//!   旧仓侧证据:`netsh.go` 全包只有两条 `show` 命令(见 `facts::NETSH_COMMANDS`);
//!   百工侧的机械保证在取数件的 argv 固定形状(`wifi.rs` 取数层注释)+ 本文件的
//!   [`FORBIDDEN_DECLARATIONS`] 三层钉(词表/分派面/下发全文,照 piclite/portkill 的形制)。
//!   **连 `Unwired` 都不标**:标了等于宣称"接上就能代跑"——本家没有可"跑"的执行面,
//!   未接线时 Err 直说缺件,JSON 里不存在接线态档位词(判据
//!   `no_wiring_label_anywhere`)。
//! - **描述零裁剪偏离**:hanxi 原句「查看本机已保存的 Wi-Fi 网络明文密码」
//!   (`catalog.go:621` + `module.go:37` 两证)无分隔符可裁,整句直录 —— 与 portkill 的
//!   执行子句裁剪不同,本家不需要登记裁剪偏离。
//!
//! # 能力开关(D58/D63,红线 5)
//! `bg_kernel::capswitch::Capability::Wifi` 是 **ReadOnly 档(无键、永不被闸)**
//! (实测 `capswitch.rs:122` 的 `Self::Wifi => Tier::ReadOnly` 一行 + `:163` label);
//! ⇒ 本家**不接闸**、不在屏上假装"需要授权",`CAPABILITIES` 空表与 sysinfo/portkill 同式。

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

/// 自建模块的能力位:与 sysinfo/portkill 同式**空表** —— Wifi 在 capswitch 里是
/// ReadOnly 档(无键不经闸,D58①/D63④),声明非空反而制造"这页要授权"的假话。
pub const CAPABILITIES: &[&str] = &[];

/// hanxi `catalog.go:625` 的入口面逐字继承(RPC + 导航 + 搜索;sysinfo `:553` 同式)。
/// **刻意没有** install/version —— 那两个入口由 `Module::spec()` 在场表达,
/// 本家返回 `None` 即整族出局(裁决全文在 `sysinfo/spec.rs` 头注,照抄不重复)。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:627` 零权限;`:626` 平台 windows、HostRange `*`。
/// 旧仓 `module.go` 包注与 catalog 里都没有权限声明(密码可读性是系统属性,
/// 由 netsh 按当前用户实况决定,`module.go:31` 原注「受系统权限约束(部分配置需管理员)」
/// —— 这句话术落在 `KeyState::Protected` 档的 says 里,不是声明面权限位)。
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族才有、自建轨道**一颗都不许出现**的动词(词表单源 sysinfo/spec.rs:79;
/// 按值抄列加注的理由同 portkill/spec.rs:47-49 —— 未注册目录互 import 会让先注册的一家
/// 替另一家编译)。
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

/// 本家特有的禁表(WiFi 家族的写动词;`netsh wlan` 的 `set/delete/add/connect/disconnect`
/// 一族在旧仓**不存在**(facts::NETSH_COMMANDS 两证),在百工声明面也**不许出现**)。
/// 与 [`HOSTED_ONLY_VERBS`] 拼成 [`FORBIDDEN_DECLARATIONS`] 供三层判据扫。
pub const WIFI_WRITE_VERBS: &[&str] = &[
    "connect",
    "disconnect",
    "forget",
    "wifi.connect",
    "wifi.disconnect",
    "wifi.forget",
    "wifi.set",
    "wifi.delete",
    "wifi.add",
    "wifi.remove",
    "wlan.connect",
    "netsh wlan set",
    "netsh wlan delete",
    "netsh wlan add",
];

/// 两层禁表的拼接(判据第一/二层的词源;第三层的谎报话术表在测试侧,照 portkill 形制)。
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
    "list_remote",
    "connect",
    "disconnect",
    "forget",
];

/// 本家查询面(自建轨道的"查询"档;命名沿在册惯例,对照 `portkill::spec::QUERY_VERBS`)。
/// 就这三颗:`wifi.query` 一次全量只读查询(无参数,见 mod.rs 注入面说明)、
/// `wifi.plan` 计划屏、`wifi.sensitivity` 敏感面声明。**没有 wifi.detail** ——
/// 逐份配置已经在一次查询里取齐(hanxi `GetAllWiFiPasswords` 同语义,`netsh.go:22-38`),
/// 再拆一层只多一个钮不少一次执行,不顺手扩面。
pub const QUERY_VERBS: &[&str] = &["wifi.query", "wifi.plan", "wifi.sensitivity"];

/// 自建模块的声明面(结构件与 `portkill::spec::NativeDecl` 一一对应;本家特有的一位
/// 是 `privacy` —— portkill 的 execute_reserved 说"执行面不进来",本家的轴是"明文出去吗")。
#[derive(Debug, Clone)]
pub struct NativeDecl {
    pub id: &'static str,
    pub name_cn: &'static str,
    pub module_version: &'static str,
    pub delivery: &'static str,
    /// 平台档只有 windows:取数是 netsh wlan(非 Windows 上 `query_profiles` 回
    /// `Unsupported`,屏上走 Err 直说"无数据源",不是回空表)。
    pub platform: &'static [&'static str],
    pub host_range: &'static str,
    pub upstream: &'static str,
    pub proof: &'static str,
    /// 进程面:零常驻;**每次查询起一次性 netsh 子进程**(名单一次 + 每配置一次,
    /// 与 hanxi `GetAllWiFiPasswords` 的执行形状逐一同构)——这正是红线 2 里
    /// 「子进程起不来」成为独立一档的原因(执行档的 portkill 走 iphlpapi 直调,无此档)。
    pub process: &'static str,
    pub residue: &'static str,
    pub cache: &'static str,
    pub progress: &'static str,
    pub cancel: &'static str,
    /// 调用门:D58① 只读档不设键不经闸,**本家不接**(接了就是屏上假装"需要授权",
    /// 红线 5;capswitch 的 Wifi 行是"只读查询档,不经授权闸"的无钮展示,D63④)。
    pub gate: &'static str,
    pub license: &'static str,
    /// 隐私档(本家特有):屏/日志/copy 三条通道的口径(红线 3 的成文投影,单源在 facts)。
    pub privacy: &'static str,
    pub icon_track: &'static str,
    pub nav_id: &'static str,
    pub nav_title: &'static str,
    pub nav_route: &'static str,
    pub nav_order: u8,
    pub description_full: &'static str,
    pub permissions: &'static [&'static str],
    /// 只读边界的正面声明(与 portkill 的 execute_reserved 对位:这里写的是
    /// **永不进本家**的动作族,防后批把"连接/忘记/二维码"顺手挂进来)。
    pub readonly_reserved: &'static str,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| {
    NativeDecl {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    module_version: facts::HANXI_MODULE_VERSION,
    delivery: facts::HANXI_DELIVERY,
    platform: PLATFORMS,
    host_range: HOST_RANGE,
    upstream: "无上游安装：本家读的是这台机器存的 WiFi 配置（netsh wlan show profiles，netsh.go:41 同命令）",
    proof: "不适用：没有安装态可证（IsInitialized 恒真，module.go:71-72）",
    process: "零常驻进程；每次查询起一次性 netsh 子进程（名单一次+每配置一次，netsh.go:22-38 同形状，CREATE_NO_WINDOW 静默）",
    residue: "无：不写注册表、不落盘、不建快捷方式、不改任何无线配置",
    cache: facts::NO_CACHE,
    progress: "不适用：单次同步查询(毫秒~亚秒级子进程)，无在途态可报",
    cancel: "不适用：一次性子进程无部分结果可留，取消面不存在",
    gate: "不接：Capability::Wifi 在 capswitch 里是 ReadOnly 档(无键、永不被闸，capswitch.rs:122 实测)，屏上也不假装需要授权(D58①/D63④，红线 5)",
    license: "无关再分发：不装东西、不携带厂商件；要披露的是内容敏感面——明文密码是凭据级数据",
    privacy: "三条通道：屏上 tone==3 默认遮罩（copy 显式动作才出境）｜日志只喂 safe_log_line｜D48③ 是存储口径不是呈现口径",
    icon_track: facts::NAV_ICON,
    nav_id: facts::NAV_ID,
    nav_title: facts::NAV_TITLE,
    nav_route: facts::NAV_ROUTE,
    nav_order: facts::NAV_ORDER,
    description_full: facts::HANXI_DESCRIPTION,
    permissions: PERMISSIONS,
    readonly_reserved: facts::SCOPE_NOTE,
}
});

pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目(单源)。分组两证:catalog.go:622 "network" + module.go:52 GroupNetwork。
/// **登记这条会让三处计数判红,全部由主会话代改**(原文见汇报,sysinfo/portkill 同流程):
/// ① `registry.rs:380/:530` 的 19→20;② `registry.rs:523-530` id 名单 + wifi;
/// ③ `dispatch_offline.rs:49` 的 19→20;`ui_navigation` 的 declaring+silent=17 **不变**
/// (那条只数托管模块,wifi 是 Native 不进那一支);`host_view.rs` 假目录 +WIFI 一条;
/// description 形态闸(含空格或 ≥8 字)按原句天然过,零偏离。
pub const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Native,
    // 波次:与 sysinfo/portkill 同判(D57a ①②③ 同一批准批次)。
    wave: 1,
    aliases: &[
        "wifi",
        "wlan",
        "无线",
        "无线网络",
        "WiFi 密码",
        "wifi密码",
        "已保存网络",
        "wlan密码",
    ],
    hidden: false,
    category: "network",
    description: facts::HANXI_DESCRIPTION,
};

pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}
