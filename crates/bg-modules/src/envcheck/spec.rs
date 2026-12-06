//! envcheck(**检测半边 D57a ⑨**)的声明面 —— 自建模块轨道的又一家,形状逐件照
//! `sysinfo/spec.rs` 与 `portkill/spec.rs`,此处只登记本家不同的地方与"为什么不适用"。
//!
//! # 一手实证基线(2026-12-07 逐文件读完 `../hanxi/internal/modules/envcheck/`,非草案)
//! - `module.go:12` `const ID = "envcheck"`;`:31-42` `Info()`(Name「开发环境检测」/
//!   Version 0.7.0/Level `LevelBuiltin`);`:45-56` `Nav()`(route `/ext/envcheck`、
//!   `i:wrench`、`SectionExt`、`Order 65`、`GroupSystem`);`:59` `Services()` 一个 service;
//!   `OnInit`/`OnDestroy` 空、`IsInitialized` 恒真 ⇒ **本家没有安装态可言**。
//! - `catalog.go:127-138`:Category "system"、`DeliveryBuiltinLogical`、
//!   `Capabilities: ["mcp-tools"]`、`Entrypoints: RPC+Navigation+Search+MCP`、
//!   `Permissions: []`、`Compatibility{HostRange:"*", Platform:["windows"]}`。
//! - `service.go` 探测半边的 RPC 面(装/升/卸整族不在本档,见下红线①):
//!   `DetectAll`/`Detect`(`:83,93`)、`GetGitForWindowsOverview`(`:103`)、
//!   `GitGlobalConfig`(`:149`)、`GetGo/Node/Java/Python/DotNet/OmpOverview`(`:169..`)、
//!   `GetDiskUsage`(`diskusage_service.go:24`)。
//!
//! # 轨道裁决:**B 路**(与 sysinfo/portkill 同:不复用 `Spec`,只走 `kind` + `rpc`)
//! 论证单源在 `bg-modules/src/sysinfo/spec.rs` 头注三证,本家逐字成立:
//! `spec()` 在场 = 向引擎谎报"我有落位目录/版本表/托管进程",三件在本家都不成立
//! (envcheck 探测的是**别人的**已装工具,自己不落位、不托管任何进程);目录/搜索/导航读
//! `CatalogEntry` 与 Spec 无关,所以 B 路对共享契约零改动。
//!
//! # 红线①(D57b ⑩ 派工后的口径):装/升进执行档,卸仍一个字都不许出现
//! 旧仓 `service.go:426-544` 有 omp 官方装/更/修/卸、`:621-648` 有 npm 装升卸、
//! `catalog.go:128` 原句有"一键安装/升级/卸载"。D57b 批"装/升"并已派工(第⑩档),
//! **"卸"未批 ⇒ 不做、不预留、不出入口**(DECISIONS D57b/MODULES.md:158)。于是:
//! - 查询动词表 [`QUERY_VERBS`] 依旧零个写动词(探测半边语义一字未动,层2/层3 判据原样成立);
//! - 执行动词表 [`EXEC_VERBS`] **只有两颗**:`npm.install`/`npm.upgrade`(词源逐字对
//!   hanxi `manager.go:22-23` kindInstall/kindUpgrade;**第三条 kindUninstall(`manager.go:24`)
//!   不进表、不预留**);裸 `install`/`upgrade`/`uninstall` 一类仍吃 unknown-method(层2判据);
//! - omp 官方脚本通道(hanxi `service.go:426-460` `InstallOmpOfficial`/`UpdateOmpOfficial`/
//!   `RepairOmpOfficial`)不在本波派工单 ⇒ 零登记(`FORBIDDEN_DECLARATIONS` 继续钉死
//!   `omp_install`/`omp_update` 一类旧名);
//! - 未接线档在**接缝**层(四枚 trait),`npm.*` 缺件走 `exec.rs` 结构化 unwired 拒档,
//!   绝不谎报已装/已升;
//! - [`FORBIDDEN_DECLARATIONS`] + [`HOSTED_ONLY_VERBS`] + [`facts::FORBIDDEN_CLAIMS`]
//!   三层机械钉**原样保留**(检测半边判据不许改;完成式话术只在执行档真终态出现,
//!   双向钉法见 `tests/envcheck_spec.rs` 执行段头注)。
//!
//! # 描述裁剪(偏离 registry.rs:28-50 口径的一处,原文进汇报)
//! 旧仓原句"…查询官网版本，并对 Claude Code、Codex 等 npm 全局工具一键安装/升级/卸载；…"
//! 里第一个「；/。/：」出现在"一键安装/升级/卸载"之后 —— 严格裁剪会把装升卸留在屏上,
//! **直接违反红线①**。同 portkill 的裁决:零动词约束高于裁剪口径,故裁到第一个「，」为止
//! (那一段"检测本机开发工具链（含 git 全局配置脱敏查看）"是纯只读身份,括号非尾部附注而是
//! 五facet 之一的 Git 脱敏,保留),再补检测档标注。

use crate::registry::{CatalogEntry, KindTag};

/// 自建模块的能力位:与 sysinfo/portkill 同式**空表**。
/// hanxi `catalog.go:131` 的 `["mcp-tools"]` 是"经 MCP 暴露工具"的**装配侧**能力,
/// 属 MCP 接入面(D57a MCP 那波),不属本探测档的运行时闸门;
/// 而 D58 明写"只读档(envcheck 检测)**不设键、永不被闸**",出网的官网 GET 也按只读处理。
pub const CAPABILITIES: &[&str] = &[];

/// 入口面:RPC + 导航 + 搜索。**刻意没有** install/version(`Module::spec()` 在场才表达那两个,
/// 本家返回 `None` 即整族出局,裁决同 sysinfo);也刻意没有 hanxi 侧的 MCP —— MCP 接入另波。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:134` 零权限;`:133` 平台 windows、HostRange `*`。
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族才有、本家**一颗都不许出现**的动词(单源:装配根动作面
/// `bg-app/src/host_view.rs` BAND_SLOTS + 通用三件套 install/uninstall/start/stop)。
/// 用途:`tests/envcheck_spec.rs` 双向扫 —— 本家声明与查询面不许有,rpc 也不许服务得出来。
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

/// 本家查询面(检测半边四件 facet + 施工单 + 敏感声明;命名沿在册惯例,点分小写)。
/// - `tools.detect` —— 已装/版本/本地路径({name} 单工具、缺省全表);
/// - `git.config` —— git 全局配置脱敏查看;
/// - `upstream.query` —— 官网版本关系(出网,注入件负责;未注入走缺件档);
/// - `disk.usage` —— 空间家底(落盘目录度量,注入件负责;目录表单源 `facts::DISK_RULES`);
/// - `env.plan` / `env.sensitivity` —— 施工单 / 敏感声明。
///   **查询表内零写动词**:装/升住在 [`EXEC_VERBS`](D57b ⑩ 已派工,单独一颗都不混进只读面);
///   卸=未批 ⇒ 任何表里都没有它。
pub const QUERY_VERBS: &[&str] = &[
    "tools.detect",
    "git.config",
    "upstream.query",
    "disk.usage",
    "env.plan",
    "env.sensitivity",
];

/// 本家执行面(D57b ⑩:已批"装/升"):两颗动词、一条链
/// (形状闸→能力闸→白名单→缝→在场性→单槽→现跑,全在 `exec.rs`,序即红线)。
/// - 键名 `envcheck`(hanxi 装升卸族整族一个键;子能力拆键归 bg-kernel R 条目,同 wsl 先例);
/// - 词源:hanxi `service.go:621` `InstallNpmTool` / `:632` `UpgradeNpmTool` 两颗
///   (第三条 `UninstallNpmTool:641` **不进表**);
/// - 闸:每动词**现调** [`crate::envcheck::exec`] 的 gate_decision,无缓存,拒因原文上屏。
pub const EXEC_VERBS: &[&str] = &["npm.install", "npm.upgrade"];

/// 本家**一个都不许出现**的装/升/卸话术与动作动词(红线①;三层机械钉的词源之二)。
/// 比 sysinfo/portkill 的表更宽:装、升、卸、更、修、PATH 写回、以及它们的中文动词形态,
/// 连同旧仓 `service.go` 里真实存在的导出方法名,一并钉成"查无此人 + 不许出现在任何回执串"。
pub const FORBIDDEN_DECLARATIONS: &[&str] = &[
    "install",
    "update",
    "upgrade",
    "uninstall",
    "repair",
    "omp_install",
    "omp_update",
    "omp_uninstall",
    "install_npm",
    "upgrade_npm",
    "uninstall_npm",
    "open_url",
    "reveal",
];

/// 本家查询面**只有只读**判据的落实点:写动作**只登记在 [`EXEC_VERBS`] 的两颗**,
/// 且每颗都要过 capswitch 闸(`Capability::Envcheck`,`Tier::Mutate`,键 "envcheck")。
/// (sysinfo 有 purge.*、portkill 有 kill.* 同理:登记位只开给**已批准的**动作族;
/// 卸未批 ⇒ 连预留位都不开,免得像"顺手加一颗钮")。
pub const WRITE_SURFACE_NOTE: &str =
    "写半边(D57b ⑩ 已派工):装/升=exec.rs 两颗动词、每动词现调 envcheck 闸、白名单当场拒、缺件绝不谎报;卸=未批 ⇒ 零登记、零出入口、零话术";

/// 自建模块的声明面(逐位对齐 sysinfo/portkill,每个托管对应物都带一句为什么不适用)。
#[derive(Debug, Clone)]
pub struct NativeDecl {
    pub id: &'static str,
    pub name_cn: &'static str,
    /// 模块自身代码版本(`module.go:34 Version: "0.7.0"`)。**不是上游工具版本**
    /// ——本家探测的是别人装的 git/go/node…,自己不装任何东西。
    pub module_version: &'static str,
    /// 交付形态(`catalog.go:130` `DeliveryBuiltinLogical`)。
    pub delivery: &'static str,
    pub platform: &'static [&'static str],
    pub host_range: &'static str,
    /// 来源。官网查询出网走装配根注入件(`bg-artifact::fetch`),本 crate 不带 HTTP 依赖。
    pub upstream: &'static str,
    /// 已装真相。**不适用**:本家探测的是**这台机器上别人的**工具,自己没有安装态
    /// (`module.go` `IsInitialized()` 恒真同义)。
    pub proof: &'static str,
    /// 进程面。**不适用**:版本命令是一次性子进程(跑完即走、隐藏窗口、不提权),
    /// 本家不托管任何常驻进程,所以启停/探活/唤窗整族没有宾语。
    pub process: &'static str,
    /// 残留。**无**:只读探测,不写注册表、不落盘(空间家底只**度量**不**清理**)。
    pub residue: &'static str,
    /// 缓存语义。探测**无缓存**(每次点刷新都重跑,同 sysinfo);
    /// 官网版本由注入件自带 TTL/stale-if-error,不属本 crate。
    pub cache: &'static str,
    /// 进度。官网查询与磁盘度量是**秒级**任务(旧仓 12s/30s 预算封顶),
    /// 无细粒度在途态;真正的进度/取消属装升档(不在本家)。
    pub progress: &'static str,
    /// 取消。**不适用**:探测是一次性同步任务,旧仓 `GetReport`/`DetectAll` 都没有取消面。
    pub cancel: &'static str,
    /// 调用门。只读档永不被闸(D58);出网的官网 GET 亦按只读处理,闸门属 MCP/写动作那波。
    pub gate: &'static str,
    /// 许可证与再分发。**与 D31 图标红线无关**:本家不装东西、不携带厂商二进制/图标;
    /// 要披露的是**内容敏感面**:git 全局配置可能含凭据(必脱敏)、探测回包含本机工具路径。
    pub license: &'static str,
    /// 图标轨(`module.go`/`navigation.ts:320` 都是 `i:wrench`)。**已知缺口**:
    /// `wrench` 不在百工矢量字形池(`button.slint` 实测只有 cpu/toolbox 等 23 枚,无 wrench)
    /// ⇒ 目录记 `i:wrench` 屏上今天静默回落 `i:box`,补字形或承认回落待主会话裁。
    pub icon_track: &'static str,
    /// 图标缺口的判据用串(值与上注同源)。
    pub icon_gap: &'static str,
    pub nav_id: &'static str,
    pub nav_route: &'static str,
    pub nav_order: u8,
    /// 一句话功能说明(hanxi `catalog.go:128` 原句,裁剪口径见文件头注)。
    pub description_full: &'static str,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| {
    NativeDecl {
    id: "envcheck",
    // catalog.go:128 Name 与 module.go:32 同值(两证)
    name_cn: "开发环境检测",
    module_version: "0.7.0", // module.go:34
    delivery: "内建逻辑件（代码随百工宿主发布，无上游二进制）", // catalog.go:130
    platform: PLATFORMS,
    host_range: HOST_RANGE,
    upstream: "无上游安装：本家探测这台机器已装的开发工具链；官网版本查询经装配根注入件出网",
    proof: "不适用：没有安装态可证（探测的是别人装的软件，IsInitialized 恒真）",
    process: "不适用：版本命令是一次性子进程（跑完即走、隐藏窗口、不提权），本家不托管常驻进程",
    residue: "探测面零残留(无):只读、不写注册表、不落盘;npm 装/升的产物 = 机主 npm 自己写 %AppData%\\npm 与全局 node_modules(本档不清理、无除残留入口)",
    cache: "探测无缓存：每次查询重新跑；官网版本由注入件自带 TTL，不属本 crate",
    progress: "细粒度进度不适用:探测/查询为一次性任务(旧仓 5s/12s/30s 预算封顶);npm 装/升走同步回执(受理+事件流不在本波,10 分钟预算在执行件封顶)",
    cancel: "探测的取消不适用(DetectAll 无取消面,service.go:83);npm 装/升段**一经发起即不可取消**——本档无取消通道,回执恒带 cancellable:false,如实声明不做伪承诺",
    gate: "只读动词永不被闸(D58);npm.install/npm.upgrade 每动词现调 capswitch::check(state_root, Capability::Envcheck)(Tier::Mutate,键 envcheck),无缓存、拒因原文上屏",
    license: "图标与 D31 无关:本家不携带厂商二进制/图标;npm 装/升只代跑机主自己的 npm(目标包的许可归上游,经公共 registry.npmjs.org 通道,hanxi npmregistry/remote.go:19 同钉)",
    icon_track: "i:wrench", // module.go + navigation.ts:320 两证
    icon_gap: "wrench 不在百工矢量字形池（button.slint 实测 23 枚无 wrench）：屏上今天回落 i:box，补字形或承认回落待裁",
    nav_id: "envcheck-main",
    nav_route: "/ext/envcheck",
    nav_order: 65,
    description_full:
        "检测本机开发工具链（含 git 全局配置脱敏查看），查询官网版本", // catalog.go:128 裁剪到第一个「，」后一句
}
});

/// 声明面访问器(装配根/UI/测试单源,同 `sysinfo::decl()` 形态)。
pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目访问器。
pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}

/// 目录条目(单源)。`kind: Native` —— 自建轨道的一家。
/// **登记这条会让三处计数判红,全部由主会话代改**(原文见交付汇报):
/// ① `registry.rs` 的在册计数与 id 名单;② `dispatch_offline.rs` 的骨架模块数;
/// ③ `terminate_action.rs` 计数基座(自建模块**永远不该有**强杀钮);
/// 以及 `host_view.rs` 假目录与导航断言、`icon_track` 表新增一条(见 `mod.rs` 接线点清单)。
pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "envcheck",
    // catalog.go:128 / module.go:32 两证同值
    name_cn: "开发环境检测",
    kind: KindTag::Native,
    // 波次:自建批次第 ⑨ 档(D57a),属已批准记账
    wave: 1,
    // hanxi catalog 无别名字段 ⇒ 百工新增(搜索面)
    aliases: &[
        "envcheck",
        "开发环境检测",
        "环境检测",
        "工具链",
        "git",
        "go",
        "node",
        "java",
        "python",
        "dotnet",
        "npm",
        "omp",
    ],
    hidden: false,
    // 分组三证:catalog.go:129 "system" + navigation.ts:208 + module.go GroupSystem
    category: "system",
    // D32 裁剪口径 + 红线①:旧句裁到第一个「，」为止(装升卸子句整段丢弃,见文件头注)。
    // 成品串含 ASCII 空格(「git 全局配置」),形态闸(含空格 **或** ≥8 字)通过。
    description: "检测本机开发工具链（含 git 全局配置脱敏查看），查询官网版本",
};
