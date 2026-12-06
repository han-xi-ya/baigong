//! sysinfo(系统档案)的**声明面** —— 自建模块轨道的第一份,所以本文件同时是"轨道形状"的定义。
//!
//! # 一手实证基线(2026-12-06 逐文件读完 `../hanxi/internal/modules/sysinfo/`,非草案)
//! - `module.go:12` `const ID = "sysinfo"`;`:31-40` `Info()`(Name「系统信息」/Version 0.1.0/
//!   Level `LevelBuiltin`);`:42-53` `Nav()` 一枚入口(route `/ext/sysinfo`、`i:cpu`、
//!   `SectionExt`、`Order 64`、`GroupSystem`);`:56-58` `Services()` 只挂一个 service;
//!   `:61-65` `OnInit`/`OnDestroy` 空、`IsInitialized` 恒真 ⇒ **本家没有安装态可言**。
//! - `service.go:16-19` 原文:「档案采集全部为注册表/WinAPI 只读调用(毫秒级),
//!   **无缓存、无常驻资源、不产生 journal 事务**——与托管家族的写事务通道正交,
//!   仅经统一调用门(停用/阻止态拒调用)」;RPC 面三件:`GetReport`(`:204`)、
//!   `PurgeStandby`(`:70`)、`EmptyWorkingSets`(`:107`)。
//! - `report.go:13-103` 八段结构体(machine/os/cpu/memory/gpus/displays/volumes/network)+
//!   `Errors []string`(`:102`「段级采集告警(空=全量成功;有告警如实透出前端)」)。
//! - `../hanxi/internal/app/catalog.go:547-557` 自建家族的登记形制(与托管家族逐字对照):
//!   `DeliveryKind: extapi.DeliveryBuiltinLogical`(`internal/extapi/catalog.go:35-37` 原注
//!   「内建代码 + 逻辑安装凭据:代码始终随宿主发布」)、`Capabilities: []string{}`(**空**)、
//!   `Entrypoints: [EntryRPC, EntryNavigation, EntrySearch]`(**没有 EntryInstall/EntryVersion**)、
//!   `Permissions: []`(零权限)、`Compatibility{HostRange:"*", Platform:["windows"]}`。
//!   同表 `Category: "system"`(`:550`),前端两证同词
//!   (`navigation.ts:235 sysinfo:'system'`、`:310 icon:'i:cpu'`)。
//! - 分档字段集单源:`../hanxi/internal/mcp/tools_sysinfo.go:64-112`(`overviewPayload`)
//!   + `:49-56` 未知档位**报错不回退默认**。
//!
//! # 轨道裁决:**B 路**(自建不复用 `bg_artifact::spec::Spec`,只走 `kind` + `rpc`)
//! 两条路的论证都写在下面,结论由三处**代码事实**决定,不是偏好:
//!
//! 1. **`spec()` 在场 = 声明"我归引擎接管",没有第三种读法。**
//!    `crates/bg-app/src/pump.rs:166-172` 原文:「要观测的模块 = 挂了落位 spec 的那些。
//!    **判据是数据([`Module::spec`] 是否在场)**,与 `bootstrap::dispatch_hosted` 的接管判据
//!    同一条,**不立 id 名单**」。于是 A 路(挂一份 Spec、装/卸字段留"不适用")会让 sysinfo
//!    立刻被状态轮询认领(`pump::hosted_targets` → `observe_round` → `Tree::current_exe_dir()`
//!    去判读一个**根本不存在**的落位目录),并被 `bootstrap.rs:262-266` 的
//!    「引擎面动作优先」截走同名 rpc 方法。这不是"字段没填好",是**接管判据被谎报**。
//! 2. **`Spec` 里没有"无通道"这一档。** `bg-artifact/src/spec.rs:1148-1160` 的
//!    `InstallChannel` 五个变体(`PortableZip`/`Msix`/`Msi`/`Nsis`/`InstallerLaunch`)全是安装语义,
//!    `Default` 是 `PortableZip{proof:DirAnchor, hosts_process:true, residue:DirOnly}`
//!    (`spec.rs:1187-1202`)——A 路的"留空"实际会渲染成「已装真相=目录锚点、我托管它的进程、
//!    删目录即净」三句假话;`AssetRule`(`spec.rs:98-160`)同样没有 `None` 档,空 pattern
//!    读起来就是漏填。要修得诚实,得给 `InstallChannel`/`AssetRule` 各开一个空档,
//!    那是**改引擎**,与"A 路零改动"的前提相反。
//! 3. **B 路的代价比任务书预估的小得多:共享契约一件都不用动。**
//!    `registry.rs:214-222` 的 `KindTag::Native` 已在、`Registration.entry` 本就是 `CatalogEntry`
//!    (`registry.rs:224-228`)、`trait_.rs:31-33` 的 `spec()` 默认实现注释已写明
//!    「**自建返回 None(无版本面)**」、`rpc` 默认实现就在等方言覆写(`trait_.rs:44-50`)。
//!    目录/搜索/导航读的是 `CatalogEntry`(`registry.rs:16-51`),与 Spec 无关 —— 所以 A 路宣称的
//!    "注册表/目录/搜索/导航零改动"在 B 路同样成立。真正需要主会话代改的只有**计数与呈现**,
//!    清单见本任务汇报(以及 `mod.rs` 头注的接线点清单)。
//!
//! **B 路的形状(后面 8 家照抄这一份)**:
//! `CatalogEntry{kind:Native}` 进目录 + `Module::spec() == None` 拒引擎接管 +
//! `Module::rpc` 承载"查询/进度/取消/结果表"四件(本家只有查询,另三件的"不适用"理由在
//! [`NativeDecl`] 字段注释里逐条写明) + 采集面是一张**数据表**(`collect::fields`,
//! 每格带取数手段与百工现成件/缺口)+ 三态事实(`facts::Fact`)。
//! 声明面不许出现 `install`/`uninstall`/`start`/`stop` 一颗钮,判据见 [`HOSTED_ONLY_VERBS`]。

use crate::registry::{CatalogEntry, KindTag};

/// 自建模块的"能力位"取法:与 hanxi `catalog.go:552 Capabilities: []string{}` 同位。
/// 本家登记**空表** —— 空不是漏填:hanxi 自建家族没有能力位可声明(能力开关层 D57a ⓪
/// 是"杀伤/出网"类的闸门,sysinfo 零出网零改机器,不需要它;这条边界见 [`NativeDecl::gate`])。
pub const CAPABILITIES: &[&str] = &[];

/// hanxi `catalog.go:553` 的入口面逐字继承:RPC + 导航 + 搜索。
/// **刻意没有** `install`/`version`:那两个入口在百工侧由 `Module::spec()` 在场表达
/// (见文件头注裁决 1),本家返回 `None` 即整族出局。
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];

/// hanxi `catalog.go:555` 零权限;`:554` 平台 windows、HostRange `*`。
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

/// 托管家族才有、本家**一颗都不许出现**的动词(单源:装配根的动作面
/// `bg-app/src/host_view.rs:231-235` `BAND_SLOTS` 四枚 + `:1610-1620` 逐条实证的已接线名单 +
/// `:593` `SLOT_TERMINATE`;通用三件套 install/uninstall/start/stop 走 `HostedCommand`,
/// 出处 `bg-app/src/bootstrap.rs:353-362`)。
/// 用途:`tests/sysinfo_spec.rs` 拿它扫本家声明的每一颗钮(双向:本家不许有,
/// 托管名单也不许被本家顺手认领)。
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

/// 本家查询面(自建轨道的"查询"档)。命名沿在册惯例(点分小写,
/// 对照 `bg-modules/src/frpc/mod.rs:33` `"projects.list"`、
/// `quicklook/mod.rs` `"license.note"`、`papertodo/mod.rs` `"data.locus"`)。
pub const QUERY_VERBS: &[&str] = &["report.collect", "report.plan", "report.sensitivity"];

/// **只登记、不实施**的维护动作:`hanxi/internal/modules/sysinfo/service.go:70`(PurgeStandby)、
/// `:107`(EmptyWorkingSets)+ `purge_windows.go:39/:54`(一次性提权 helper)。
/// 核到的边界(本任务要求逐条实证,结论写在 `mod.rs` 头注):这两个动作**改机器状态**——
/// 清系统待机页列表、把**所有进程**的工作集压回待机(需要 `SeProfileSingleProcessPrivilege`
/// 级提权,未提权时经 UAC helper 拉起 `hanxi.exe --elevated=true` 子进程并把结果写回
/// `runtimeDir` 下的结果文件),且 `service.go:69`/`:104-106` 原话承认"随后几秒普遍变卡属预期"。
/// 机主批准的是 **sysinfo 只读报告**(D54:`docs/refactor/DECISIONS.md:251` 行理由栏
/// 「sysinfo 只读报告先行;内存清理等写动作**不捆绑**」;`docs/refactor/MODULES.md:101`
/// 「其他维护动作需**单列**」)⇒ 本表只做登记,`rpc` 一律拒执行。
pub const MAINTENANCE_REGISTERED: &[(&str, &str, bool)] = &[
    (
        "purge.standby",
        "清理系统待机页(不改文件、不关程序,但要提权)",
        false,
    ),
    (
        "purge.workingsets",
        "清空全部进程工作集(页被压回待机而非释放,随后普遍变卡属预期)",
        false,
    ),
];

/// 维护动作一律未实施的判据串(第三元素 `false` = 未接线;翻 `true` 必须先有
/// 能力开关层 + 提权 helper + 前后账目三件,见 [`MAINTENANCE_REGISTERED`] 注与汇报)。
pub const MAINTENANCE_UNIMPLEMENTED_REASON: &str =
    "维护动作需单列批准（D54/D57a）：本家只交只读报告，清理类动作改机器状态，今天只登记不实施";

/// 自建模块的声明面。**刻意不是 `Spec`**(理由见文件头注裁决 1/2):
/// 每个在托管家族里有对应物的字段,这里都带一句"为什么不适用"。
#[derive(Debug, Clone)]
pub struct NativeDecl {
    pub id: &'static str,
    pub name_cn: &'static str,
    /// 模块自身代码版本(`module.go:34 Version: "0.1.0"`)。
    /// **不是上游工具版本** —— 不适用:本家没有上游二进制可装,无版本表可言
    /// (`Source::None` 都嫌多:那位的语义是"服务型仅钉版本安装",`spec.rs:31-32`)。
    pub module_version: &'static str,
    /// 交付形态(`catalog.go:551` `DeliveryBuiltinLogical`)。
    pub delivery: &'static str,
    /// 兼容面(`catalog.go:554` `Compatibility{HostRange:"*", Platform:["windows"]}`)。
    /// 本家采集件全是 WinAPI/注册表 ⇒ 平台档**只有 windows**:非 Windows 上
    /// 装配根不该注入采集器,结果表走"未接线"档如实说缺件,而不是回一张空表。
    pub platform: &'static [&'static str],
    pub host_range: &'static str,
    /// 来源。**不适用安装通道**:`InstallChannel` 无"无通道"档(头注裁决 2),
    /// 本字段是"上游在哪"的一句话说明,不进任何装卸链。
    pub upstream: &'static str,
    /// 已装真相。**不适用**:托管家族的三档(`InstalledProof::DirAnchor`/
    /// `PackageRegistration`/`ProductCode`,`spec.rs:915-948`)都在问"装在哪",
    /// 而本家代码随百工宿主一起发布,没有"装了没有"这个问题
    /// (`module.go:65 IsInitialized()` 恒真同义)。
    pub proof: &'static str,
    /// 进程面。**不适用**:零进程 —— hanxi 全模块无 `instance/` 子包、无 `exec.Command`
    /// (采集只用注册表/WinAPI/标准库,`collect_windows.go:3` 原注「全部只读」),
    /// 所以启停/探活/唤窗/优雅退出整族都没有宾语
    /// (`spec.rs` 的 `ProcessRule`/`IdlePolicy`/`QuitSignal` 在本家一律无对应位)。
    pub process: &'static str,
    /// 残留。**无**:本家既不写注册表也不落盘,可删的东西数为零
    /// (对照 `Residue` 四档 `spec.rs:952-970`:每一档都在说"删什么留什么",本家无可删)。
    pub residue: &'static str,
    /// 缓存语义。**无缓存**,照 hanxi 原文(`service.go:18`「无缓存、无常驻资源」;
    /// 前端每次点刷新都重新 `GetReport()`,`SysInfoView.vue:26-40`)。
    /// ⇒ 本家**不许写缓存**:MODULES.md:101 的能力列里有"缓存"二字,那是登记时的
    /// 设想,一手代码里没有(逐条核对见汇报的"未证实项")。
    pub cache: &'static str,
    /// 进度。**不适用**:单次同步采集,毫秒级(同 `service.go:18`),
    /// 没有在途态可报。后面几家(局域网扫描/端口扫描)必须在这一位上给出真档,
    /// 照抄本结构而不是另开一套。
    pub progress: &'static str,
    /// 取消。**不适用**:同上,`GetReport` 连 `context.Context` 参数都没有
    /// (`service.go:204`),hanxi 侧也没有取消面可参照。
    pub cancel: &'static str,
    /// 调用门。**不适用(本家)**:统一门管的是"停用/阻止态拒调用"与出网/杀伤闸门
    /// (D57a ⓪),本家只读零出网 ⇒ 百工侧今天不需要它放行;
    /// 若将来把维护动作接上,那一档必须接闸门(见 [`MAINTENANCE_REGISTERED`])。
    pub gate: &'static str,
    /// 许可证与再分发。**与 D31 图标红线无关**:本家不装任何东西、不携带任何厂商二进制或
    /// 厂商图标,代码恒随宿主发布(`extapi/catalog.go:35-37` `builtin-logical` 原注)。
    /// 真正需要说清的是**内容敏感面**(`tools_sysinfo.go:17-19` 原注:report 含计算机名/
    /// 产品 ID/IP/MAC/盘符与卷标),分档话术单源在 `collect::SENSITIVITY_*`。
    pub license: &'static str,
    /// 图标轨(`module.go:48 Icon: "i:cpu"`、`navigation.ts:310` 同值):矢量在册轨,
    /// **不许走 `app:` 入库轨** —— 本家没有厂商图标可入库。
    pub icon_track: &'static str,
    /// 导航入口(`module.go:42-53` 逐字:`ID "sysinfo-main"` / 题「系统信息」 /
    /// route `/ext/sysinfo` / `SectionExt` / `Order 64` / `GroupSystem`)。
    pub nav_id: &'static str,
    pub nav_route: &'static str,
    pub nav_order: u8,
    /// 一句话功能说明:hanxi `catalog.go:549` 与 `module.go:34` 同值的原句。
    pub description_full: &'static str,
}

pub static DECL: std::sync::LazyLock<NativeDecl> = std::sync::LazyLock::new(|| NativeDecl {
    id: "sysinfo",
    // catalog.go:548 与 module.go:32 Name 同值(两证)
    name_cn: "系统信息",
    module_version: "0.1.0", // module.go:34
    delivery: "内建逻辑件（代码随百工宿主发布，无上游二进制）", // catalog.go:551
    platform: PLATFORMS,     // catalog.go:554 Platform:["windows"]
    host_range: HOST_RANGE,  // catalog.go:554 HostRange:"*"
    upstream: "无上游安装：本家不收纳任何第三方工具，采集的是这台机器本身",
    proof: "不适用：没有安装态可证（IsInitialized 恒真，module.go:65）",
    process: "不适用：零进程（无 instance 子包、无 exec 调用，collect_windows.go:3）",
    residue: "无：不写注册表、不落盘、不建快捷方式，可删东西数为零",
    cache: "无缓存：每次查询重新采集（service.go:18 原文「无缓存、无常驻资源」）",
    progress: "不适用：单次同步采集毫秒级，无在途态可报",
    cancel: "不适用：GetReport 无取消面可参照（service.go:204）",
    gate: "不适用（只读档）：出网/杀伤类才需要能力开关层（D57a ⓪）",
    license: "无关再分发：不装东西、不携带厂商图标；要披露的是内容敏感面（计算机名/IP/MAC/盘符）",
    icon_track: "i:cpu", // module.go:48 + navigation.ts:310 两证
    nav_id: "sysinfo-main",
    nav_route: "/ext/sysinfo",
    nav_order: 64,
    description_full:
        "本机软硬件静态档案一览：CPU/内存/主板/显卡/显示器/磁盘/网络/OS（纯只读采集）", // catalog.go:549
});

/// 声明面访问器(装配根/UI/测试单源,同 `bcu::spec()` 形态)。
/// 走函数而不是直接读常量:`DECL` 是 `LazyLock`,消费方不该关心它怎么初始化。
pub fn decl() -> &'static NativeDecl {
    &DECL
}

/// 目录条目访问器(同上)。
pub fn entry() -> &'static CatalogEntry {
    &ENTRY
}

/// 目录条目(单源)。`kind: Native` 是**百工第一家**自建模块:此前 15 家全是 `Hosted`
/// (实测 `crates/bg-modules/src/*/spec.rs` 内 15 处 `KindTag::Hosted`,
/// `KindTag::Native` 此前只出现在 `bg-app/src/host_view.rs:2826` 的假目录条目 `toymod`)。
///
/// **登记这条会让三处计数判红,全部由主会话代改**(原文见汇报):
/// ① `registry.rs:374` 与 `:496` 的 15;② `registry.rs:477-493` 的 id 名单;
/// ③ `registry.rs:446-452` 那条"说明必须含空格"的形态闸会挡死纯中文裁句
/// (本家裁完是「本机软硬件静态档案一览」,零空格 —— 这是口径与闸的真冲突,不许靠
/// 编一句带空格的话来绕,详见汇报)。
pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "sysinfo",
    // catalog.go:548 / module.go:32 两证同值
    name_cn: "系统信息",
    kind: KindTag::Native,
    // 波次:托管家族清一色 wave 1(specs 实测),本家同样属"已批准记账"批次(D54/D57a ①)
    wave: 1,
    // hanxi catalog 没有别名字段 ⇒ 本表是百工新增(搜索面),不含厂商名(本家无厂商)
    aliases: &[
        "sysinfo",
        "系统信息",
        "系统档案",
        "软硬件",
        "硬件",
        "cpu",
        "内存",
        "显卡",
        "显示器",
        "磁盘",
        "网卡",
    ],
    hidden: false,
    // 分组三证:catalog.go:550 "system" + navigation.ts:235 + module.go:49 GroupSystem
    category: "system",
    // D32/D41' 裁剪口径(registry.rs:28-50 唯一成文处):catalog.go:549 取到第一个「：」为止,
    // 尾部括号附注「（纯只读采集）」整段丢弃 ⇒ 成品即本串。
    description: "本机软硬件静态档案一览",
};
