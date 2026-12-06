//! wsl(D57a ⑪ 首片)的声明面 —— 形状逐件照 `wifi/spec.rs` 与 `portkill/spec.rs`,
//! 此处只登记本家不同的地方。
//!
//! # 本家边界(机主已批 D57a ⑪「系统信息要 wsl」;范围 = 任务书首片三件事)
//! - **在档**:发行版列表(名称/状态原文/版本/运行态/默认位)+ 单发行版启动 + 单发行版
//!   停止(terminate,数据无损幂等,hanxi distro.go:467 先例);
//! - **不在档(连声明位都不许出现)**:导出/导入/注销/删除/设默认版本/移动虚拟硬盘/
//!   整机 shutdown/挂载/安装/克隆/瘦身/wsl.conf 读写/就绪体检/端口转发/USB —— 全部是
//!   后续片或根本不做;三层机械钉:词表闸(方法名禁表)+ 分派面闸(一切其它方法名机械拒)+
//!   下发全文扫(谎报表,形制照 wifi 三层)。
//!
//! # 四条红线 → 判据名(交付汇报逐条点名)
//! 1. 只认自己的账本 → `only_five_commands_no_foreign_ledger`(命令表五式逐字钉 +
//!    禁表扫 `--set-*/--export/--import/--unregister/--manage/--mount/--shutdown`);
//! 2. 子能力独立批准 → `gate_is_per_action_and_uncached`(start/stop **各现调**一次
//!    `capswitch::check`,不共享结果、不缓存、撤权即时生效;键拆两枚属 bg-kernel
//!    R 条目,方言层**不私造第二套键表**,见 `facts::CAP_GATE_SPLIT_NOTE`);
//! 3. 不可取消段不伪报 → `unconfirmed_receipt_never_claims_closure`(引擎侧词表闸)+
//!    `dialect_relay_keeps_the_honest_wording`(方言侧:issued&&!confirmed 档的
//!    says/JSON 全文不得出现完成断言;`facts::IRREVERSIBLE_STAGE` 点名);
//! 4. 四态不互折 → `the_four_states_never_collapse_into_each_other`(四档 verdict/says
//!    互不相同、各点名自己不是什么;`unwired` 是接线态不是档位,永不入 verdict 域)。
//!
//! # 能力开关(D57a ⓪/D63,红线 2 的数据面)
//! `Capability::Wsl` 是 Mutate 档单键(capswitch.rs:126/:140/:170 实测):缺 state_root
//! ⇒ `stage:"unwired"` fail-closed;闸不过 ⇒ `Decision` Display **原文**进 `decision`
//! 与 `says`(portkill `gate_refusal` 双闸形状,折叠不了);默认全关 ⇒ 首片落地当天
//! 启停都是拒的,这是正确出厂态,不是缺陷。

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

/// 自建模块的能力位:与 sysinfo/portkill/wifi 同式**空表** —— 能力闸走
/// `capswitch::check` 运行时判定(DECL.gate 成文),声明面空表是登记惯例而非"无闸"
/// (portkill ④ 执行档在册期间 CAPABILITIES 同样为空,先例同式)。
pub const CAPABILITIES: &[&str] = &[];

/// hanxi `catalog.go:649` 有 RPC+Navigation+Search+Background 四入口;百工首片
/// **刻意去掉 Background**(就绪流推送属旧仓 readiness 家族,不在批内 ⇒ 登记裁剪偏离,
/// 先例:wifi 同款"入口面逐字继承"注)。EntryBackground 不进,`Module::spec()` 返回
/// None 令版本族整件出局(裁决全文在 `sysinfo/spec.rs` 头注,照抄不重复)。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:651` Permissions 空表;`:650` 平台 windows、HostRange `*`。
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族才有、自建轨道**一颗都不许出现**的动词(词表单源 sysinfo/spec.rs,
/// 按值抄列理由同 wifi/spec.rs:47)。
pub const HOSTED_ONLY_VERBS: &[&str] = &[
    "install",
    "uninstall",
    "set_active",
    "open_dir",
    "open_config_dir",
    "create_shortcut",
    "open_repo",
    "import_local",
    "terminate_external",
    "list_remote",
];

/// **首片范围禁表**:后续片/永不做面的动词,今天连声明位都不许出现(任务书原文)。
/// 命名覆盖方法名形状(`wsl.<verb>`)与 wsl.exe 旗标(禁表进命令扫)。
pub const WSL_OUT_OF_SLICE_VERBS: &[&str] = &[
    "wsl.export",
    "wsl.import",
    "wsl.import-in-place",
    "wsl.unregister",
    "wsl.delete",
    "wsl.remove",
    "wsl.set-default",
    "wsl.set-default-version",
    "wsl.set-version",
    "wsl.set-default-user",
    "wsl.move",
    "wsl.shutdown",
    "wsl.mount",
    "wsl.unmount",
    "wsl.manage",
    "wsl.install",
    "wsl.update",
    "wsl.clone",
    "wsl.compact",
    "wsl.conf",
    "wsl.wslconf",
    "wsl.list-online",
    "wsl.list-versions",
    "wsl.status",
    "wsl.help",
    "--export",
    "--import",
    "--import-in-place",
    "--unregister",
    "--set-default",
    "--set-default-version",
    "--set-default-user",
    "--manage",
    "--mount",
    "--unmount",
    "--shutdown",
    "--install",
    "--update",
    "wsl.conf",
    "/etc/wsl.conf",
    ".wslconfig",
];

/// 两层禁表的拼接(判据第一/二层的词源;第三层的谎报话术表在测试侧,照 wifi/portkill 形制)。
pub const FORBIDDEN_DECLARATIONS: &[&str] = &[
    "install",
    "uninstall",
    "set_active",
    "open_dir",
    "open_config_dir",
    "create_shortcut",
    "open_repo",
    "import_local",
    "terminate_external",
    "list_remote",
    "wsl.export",
    "wsl.import",
    "wsl.import-in-place",
    "wsl.unregister",
    "wsl.delete",
    "wsl.remove",
    "wsl.set-default",
    "wsl.set-default-version",
    "wsl.set-version",
    "wsl.set-default-user",
    "wsl.move",
    "wsl.shutdown",
    "wsl.mount",
    "wsl.unmount",
    "wsl.manage",
    "wsl.install",
    "wsl.update",
    "wsl.clone",
    "wsl.compact",
    "wsl.conf",
    "wsl.wslconf",
    "wsl.list-online",
    "wsl.list-versions",
    "wsl.status",
    "wsl.help",
    "--export",
    "--import",
    "--import-in-place",
    "--unregister",
    "--set-default",
    "--set-default-version",
    "--set-default-user",
    "--manage",
    "--mount",
    "--unmount",
    "--shutdown",
    "--install",
    "--update",
    "wsl.conf",
    "/etc/wsl.conf",
    ".wslconfig",
];

/// 本家查询面(只读,不经授权闸):`wsl.list` 一次全量列表、`wsl.plan` 计划屏。
pub const QUERY_VERBS: &[&str] = &["wsl.list", "wsl.plan"];

/// 本家执行面(每个动词**独立过闸**,红线 2):`wsl.start` 启动、`wsl.stop` 停止。
pub const ACTION_VERBS: &[&str] = &["wsl.start", "wsl.stop"];

/// 参数名:启停只吃 `name`(字符串);其它键一律忽略且**不回显载荷**。
pub const ARG_NAME_KEY: &str = "name";

/// 发行版名参数白名单闸(照 `portkill::parse_port_arg` 的形制:当场拒、
/// **拒语不回显原载荷**——错误串会进日志面;形状判定与引擎 `distro_arg_allowed`
/// 同一语义,名单复核仍在引擎侧(第二道),这里只挡明显注入形状)。
pub fn parse_distro_arg(value: Option<&serde_json::Value>) -> Result<String, String> {
    let Some(v) = value else {
        return Err(format!("缺 {ARG_NAME_KEY} 参数"));
    };
    let Some(s) = v.as_str() else {
        return Err(format!("{ARG_NAME_KEY} 参数形状不合法(收到非字符串)"));
    };
    let t = s.trim();
    if t.is_empty() {
        return Err(format!("{ARG_NAME_KEY} 为空"));
    }
    if t.chars().count() > 256 {
        return Err(format!("{ARG_NAME_KEY} 超长(>256)"));
    }
    if let Some(bad) = t.chars().position(char::is_control) {
        return Err(format!("{ARG_NAME_KEY} 含控制字符(第 {} 字符起)", bad + 1));
    }
    Ok(t.to_string())
}

/// 本家声明面(结构件与 `portkill/spec.rs::NativeDecl` 一一对应;本家特有的一位是
/// `irreversible` —— 不可取消段的成文处,红线 3)。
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
    /// 不可取消段声明(红线 3 单源)。
    pub irreversible: &'static str,
    pub gate: &'static str,
    pub license: &'static str,
    pub icon_track: &'static str,
    pub icon_gap: &'static str,
    pub nav_id: &'static str,
    pub nav_title: &'static str,
    pub nav_route: &'static str,
    pub nav_order: u8,
    /// hanxi 原句功能说明(catalog.go:645;裁剪口径见文件头注,成品串在 ENTRY.description)。
    pub description_full: &'static str,
    pub description_deviation: &'static str,
    pub permissions: &'static [&'static str],
    /// 后续片边界声明(防"顺手扩面")。
    pub execute_reserved: &'static str,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| NativeDecl {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    module_version: facts::HANXI_MODULE_VERSION,
    delivery: facts::HANXI_DELIVERY,
    platform: PLATFORMS,
    host_range: HOST_RANGE,
    upstream: "无上游安装:驱动的是这台机器自己的 wsl.exe(hanxi readiness/wslcli.go:17 同件)",
    proof: "不适用(本家零安装态:IsInitialized 恒真,hanxi module.go:73)",
    process: "启停/列表全部经 wsl.exe 子进程:五式固定 argv、CREATE_NO_WINDOW 静默\
              (hanxi wslcli.go:18-19 HideConsole 同口径);无常驻、无自建服务",
    residue: "零外部状态:不写 wsl 任何配置(不碰 /etc/wsl.conf、.wslconfig、注册表),\
              不碰 --set-* 类外部档位(DATA_MIGRATION.md:104「只认自己账本」)",
    cache: "无缓存:每次列表/确认现跑子进程(hanxi distro.go 同纪律;运行态是瞬变事实)",
    progress: "单次同步调用;启停发起后状态确认轮询预算 10s/500ms(hanxi distro.go:31/:33 同值)",
    cancel:
        "启停一经发起就无回退段:terminate/exec 发出不撤回;本家不提供任何\u{201c}撤销发起\u{201d}\
             动词(--shutdown 整机档也不在命令面)",
    irreversible: "回执两位分立:issued(请求已发出)/confirmed(状态变化已被 --running 名单确认);\
                   issued_unconfirmed 档永不含\u{201c}已启动/已关闭/已停止/已终止/已到位\u{201d}\
                   完成断言(红线 3;词表闸在 bg-win32/tests/wsl.rs,方言转递闸在 tests/wsl_spec.rs)",
    gate: "wsl.start 与 wsl.stop **各现调** capswitch::check 一次(启动吃 WslStart、停止吃 WslStop,\
           两枚独立批准;伞键 Wsl 已降墓碑 = 零消费点):\
           不共享结果、不缓存(撤权即时生效);缺 state_root ⇒ stage=unwired fail-closed;\
           闸不过 ⇒ Decision Display 原文进 decision/says 两键,不折叠。键拆 wsl_start/\
           wsl_stop 两枚属 bg-kernel(交付汇报 R 条目),方言层不私造键表",
    license: "无关再分发:不装东西、不携带厂商件;要披露的是动作面(启停改本机 WSL 实例状态)",
    icon_track: facts::NAV_ICON,
    icon_gap: facts::ICON_TRACK_GAP,
    nav_id: facts::NAV_ID,
    nav_title: facts::NAV_TITLE,
    nav_route: facts::NAV_ROUTE,
    nav_order: facts::NAV_ORDER,
    description_full: facts::HANXI_DESCRIPTION,
    description_deviation: "整句含旧仓全功能面(就绪/版本管理/控制台/端口转发/USB),百工首片\
                            只做列表+启停 ⇒ 按\u{201c}:\u{201d}裁前段+范围注进 ENTRY,偏离在此\
                            成文(先例:portkill 执行子句裁剪、MODULES §6.5 登记流程)",
    permissions: PERMISSIONS,
    execute_reserved: "后续片(导出/导入/注销/删除/设默认版本/移虚拟硬盘)连声明位都不许出现\
                       今晚;本片方法面恒四颗(wsl.list/wsl.plan/wsl.start/wsl.stop),扩面\
                       必须改判据再批(照 wifi 恒三颗形制)",
});

pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目(单源)。分组两证:catalog.go:647 "developer" + module.go:46 GroupDeveloper
/// (navigation.ts:198 wsl→developer 第三证)。
/// **登记这条会让三处计数判红,全部由主会话代改**(原文见交付汇报,sysinfo/portkill/wifi 同流程;
/// 数字为 2026-12-07 深夜本批实测重钉——任务书 02:30 基线已漂,envcheck/lan/publicip 都已入册):
/// ① `registry.rs:380` 与 `:550` 的 23→24;② `registry.rs:523-546` id 名单 + "wsl";
/// ③ `dispatch_offline.rs:49` 的 23→24;`ui_navigation` 的 declaring+silent=17 **不变**
/// (只数托管模块,wsl 是 Native)。`host_view.rs` 三处:假目录加 WSL 一条(照 :3112 WIFI
/// 形制)、`native_page()` 加一条(照 :2668 wifi 形制:`plan_method:"wsl.plan"`、
/// `query_method:"wsl.list"`、`input_label:""`、`auto_query:true`、`refresh_label:
/// "重新枚举"`)、分组断言 developer 组名单加 "wsl"。图标轨:`i:terminal` 原本不在百工矢量池
/// ⇒ 缺口登记在 `facts::ICON_TRACK_GAP`;**2026-12-07 03:3x 主会话已补字形并落地**(四处同步),
/// 屏上走真图。`input_label` 以本 DECL 为准(空 = 无输入区)：交付汇报 R3 里那句"照 portkill
/// 形制给输入区"与本文不一致,**不采纳**;代价如实:`wsl.start`/`wsl.stop` 两颗钮今天在屏上
/// **没有出口**(结果表页没有行内动作机制,通用输入路还把参数键硬编成 `port`),账记 D67。
pub const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Native,
    // 波次:与 sysinfo/portkill/wifi 同判(D57a ⑪,自建批)。
    wave: 1,
    aliases: &[
        "wsl",
        "wsl2",
        "子系统",
        "linux",
        "发行版",
        "WSL 发行版",
        "虚拟机平台",
        "debian",
        "ubuntu",
    ],
    hidden: false,
    category: facts::NAV_CATEGORY,
    description: facts::ENTRY_DESCRIPTION,
};

pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}
