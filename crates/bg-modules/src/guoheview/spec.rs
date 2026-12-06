//! guoheview(果核看图 / GuoheView)的 Spec 声明面 —— 全部差异进数据,
//! 每个非常规取值就地配"为什么 + 出处"。数值与词表单源在 [`facts`],本文件只引用。
//!
//! # 实证基线(2026-12-07 现场取证,不采信任何二手读数)
//! - 一手代码:`../hanxi/internal/modules/guoheview/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/`5 件 + `instance/`4 件),
//!   目录册条目 `../hanxi/internal/app/catalog.go:199-208`;
//! - 版本面:**官方发布接口的原始响应**(只读接口文本,按任务书没有下载任何包文件),
//!   stable 与 beta 两通道逐字段冻结在 `facts::MEASURED_FEED_ROWS` /
//!   `facts::MEASURED_ASSET_NAMES`;
//! - 本机:果核看图未装、全盘无 `GuoheView.exe` ⇒ 包内布局沿用 hanxi 的 3.2.7 实测,
//!   3.5.0.132 的 zip 内部形制**未证实**(逐处标注)。
//!
//! # 本家是"包渠道之外的第三种远程形态":自建 JSON 接口 + 官方仅 MD5
//! 与 GitHub Releases 家族(nanazip/translucenttb/piclite/quicklook…)的差别不是参数细节,
//! 是**协议形状**:
//! 1. **两条上游发布流,不是两条 tag**:`channel=beta` 是查询串(`remote.go:84-86`),
//!    每通道各返回"当前版本一条" ⇒ 用 [`Source::Channels`] 表达(引擎注释本身就把
//!    "guoheview 型 stable/beta 分渠道"列为这一位的第一个真消费者,
//!    `crates/bg-artifact/src/fetch.rs:298-307`);**不用** `Source::Github` +
//!    `tag_glob` 冒充(那是 recordly/openidea 的"同仓双 tag 族"形态,上游根本没有 tag),
//!    也不用 `Source::Site`(Site 档的实现是 HTML 链接扫描,`fetch.rs:291-297`);
//! 2. **不是包渠道**:上游发的是便携 zip,落位走解包 ⇒ 与 nanazip/translucenttb 的
//!    MSIX 通用面(`pkgchan`/`apppackage`)无关,本家**一个包渠道字段都不填**;
//!    引擎"包渠道通用面按 spec/proof 派生、不按 id 点名"的既有规矩(MODULES §7.1)
//!    在这里的落地方式就是:本家不新增任何按 id 硬编的分支;
//! 3. **官方摘要只有 MD5** ⇒ `require_official_digest` **必须留 false**
//!    (填 true 会把 Weak 档一并剔干净,版本表从第一天起是空的),
//!    而"官方摘要必检"这条 hanxi 纪律(`manager.go:198-202`)在百工侧**做不到**
//!    (`verify_file_digest` 不认 md5,`fetch.rs:1614-1660`)⇒ 缺口进
//!    `facts::ENGINE_GAPS` 第 3 条,不在这里假装补齐。
//!
//! # 本波的红线:文件关联不接管(D64 未裁)
//! hanxi 全目录零关联代码(本波亲自 grep:`assoc`/`HKCR`/`Software\Classes`/`.jpg` = 0 命中),
//! 官方接口响应里也没有关联/默认程序开关(`facts::MEASURED_FEED_KEYS` 是全部键集)。
//! ⇒ 本 spec **不声明**任何关联/默认应用动作、话术、参数;`mod.rs` 的 `assoc.contract`
//! 只说"未接管"这一条事实。做接管 = 越出本批边界(任务书明令),不是"顺手补齐"。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, Channel, DataRelocate, InstallChannel, Layout,
    ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, RelocateVia, Source, SpawnFlags,
    Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
        // 2026-12-06 列表层两道闸的**默认档**:本家没有 tag,`tag_glob` 无从作用;
        // `require_official_digest` 必须留 false —— 理由见本文件头注第 3 条与
        // `facts::ENGINE_GAPS` 第 3 条(填 true 的实测后果:两通道三条资产的摘要
        // 全是 md5 ⇒ 全行出局,版本表恒空,而 hanxi 侧明明能装)。
        tag_glob: None,
        require_official_digest: false,
        id: "guoheview",
        // 展示名两处同值:catalog.go:200 `Name: "果核看图"`、module.go:54 `Info().Name`。
        // 上游品牌拼写是 GuoheView(接口资产名)与 GuoheView/GuoheView 混用,
        // catalog.go:201 的中文句里写的是 "GuoheView",module.go:1 的包注写
        // "GuoheView(原 MagicView)" ⇒ 别名表把三种拼法都收进去。
        name_cn: facts::NAME_CN,
        // ── 来源:两条上游发布流(见本文件头注第 1 条)──
        // 每渠道自己的 `source` 都指向同一端点的不同查询形态:stable 用裸址
        // (`remote.go:27`),beta 用 `?channel=beta`(`remote.go:84-86` 的拼接结果)。
        // `radar` 两档都取 StableOnly:hanxi 的更新判定只认**首个非 IsPre** 条目
        // (`check_update.go:33-36` 原注「预发布通道不参与更新判定:beta 追新不该
        // 给用户普遍点亮信号」),而 IsPre 的判据就是 `channel == "beta"`
        // (`remote.go:139`)⇒ beta 那一列永远不点亮雷达,与 hanxi 实况一致。
        // `tag_glob` 两档都 None:分流靠端点本身,不靠字符串形状(上游没有 tag)。
        // `asset` 留 None:两通道挑包规则相同,差别只在名字里多一段 `(beta)`
        // —— 那一段由 [`AssetRule::PortableZip`] 的 glob 中段 `*` 吞掉(实测,判据
        // `portable_pattern_hits_both_channels_and_rejects_the_rest`)。
        source: Source::Channels {
            channels: vec![
                Channel {
                    name: "stable".into(),
                    source: Source::Site {
                        feed_url: facts::PRODUCT_BASE.into(),
                        manifest_url: None,
                    },
                    radar: RadarPolicy::StableOnly,
                    tag_glob: None,
                    asset: None,
                },
                Channel {
                    name: "beta".into(),
                    source: Source::Site {
                        feed_url: facts::BETA_URL.into(),
                        manifest_url: None,
                    },
                    radar: RadarPolicy::StableOnly,
                    tag_glob: None,
                    asset: None,
                },
            ],
        },
        // ── 资产形制:上游只发当前版本的便携 zip ──
        // 每通道并列三枚资产(安装包 exe / 便携 7z / 便携 zip,实测),hanxi 只收
        // **便携 zip**(`remote.go:181-196`):安装器 exe 写系统、`.7z` 需外部解压依赖
        // (`version/models.go:16-18` 原注)。取值理由与"为什么中段两侧都留 `*`"
        // 逐字在 `facts::PORTABLE_PATTERN` 注里(beta 的 `(beta)` 段就是这一位要吃的差异)。
        // 引擎 `pick` 的"版本段必须在名字里"(`bg-artifact/src/spec.rs:204-215`)是第三重
        // 防线:实测六枚资产名全部带四段版本段 ⇒ 与 hanxi 的第二遍兜底同结果
        // (兜底档单独命中 0 条,`facts::HANXI_FALLBACK_EXTRA_HITS`)。
        asset: AssetRule::PortableZip {
            pattern: facts::PORTABLE_PATTERN.into(),
        },
        // ── 布局锚点 ──
        layout: Layout {
            // **不带尾下划线**(与 termora 同判据,`crates/bg-modules/src/termora/spec.rs:18-21`):
            // hanxi 的目录形制是 `guoheview_3.5.0.132`(`manager.go:30-32`),但引擎的
            // 包装层收割只认 `starts_with(tree_prefix)`(`tree.rs:427-431`),而上游 zip
            // 顶层固定名是 `GuoheViewPortable/`(`manager.go:335` 实测 3.2.7)——
            // 填 `guoheview_` 会让每一次远程安装都在 `locate_anchor` 落空拒装。
            // 读侧兼容:去前缀后再剥一层 `_`(`tree.rs:156-165`)⇒ hanxi 形制目录照样认。
            tree_prefix: facts::TREE_PREFIX_NO_UNDERSCORE.into(),
            // 锚点 = 便携根上的主程序(hanxi `manager.go:25` exeName,
            // 与 `process.exe` 同名 —— 裸名/解包落位的定名纪律 MODULES §6.1 第 1 条)。
            anchor: facts::EXE_NAME.into(),
            // fallback 恒 None:包装层收割靠 tree_prefix + 锚点在场两条件,
            // 不需要也不应再开第二档锚名(termora 同判据)。
            fallback: None,
            // required 只列主程序:hanxi 落位链的硬自检是"GuoheView.exe 唯一且非空"
            // (`manager.go:144-148` + `manager.go:391-407` `locatePayloadRoot`),
            // `portable.ini` 在它那里是**已装扫描闸**(`manager.go:112-116`)+
            // 缺失即补写(`manager.go:424-429`),不是布局闸。百工侧补写件**没有消费点**
            // ⇒ 把它列进 required 只会把官方包里恰好没带标记的合法包误拒,
            // 而不列的后果(配置外溢 %APPDATA%)写在
            // `facts::PORTABLE_MARK_IS_NOT_A_LAYOUT_GATE` 与方言 `layout.contract`。
            required: vec![facts::EXE_NAME.into()],
            // **false**:上游 zip 根上没有 exe,唯一顶层条目是包装层(见上 tree_prefix 注)。
            // true 的语义是"根上没有锚点就拒装"(`tree.rs:403-416`),那是与打包事实相反的值
            // (flclash/bcu 那种平铺形制才填 true)。
            anchor_at_root: false,
        },
        // ── 进程规则 ──
        process: ProcessRule {
            exe: facts::EXE_NAME.into(),
            // 生产恒无参:`instance/instance.go:84-87` 字段注「生产果核看图恒无参拉起
            // (nil,无参即开浏览主窗口)」+ `:127-133` 的 `Args: e.specArgs`(仅真机冒烟注入)
            // + `:341-349` 独立窗口拉起同样无参。
            // ⇒ 声明面**没有任何"带图打开"的参数或动词**:上游收不收文件路径是未证实项
            // (`facts::FILE_ARG_UNVERIFIED`),既不填一个猜的占位符,也不写一句"能打开某文件"。
            args: Vec::new(),
            // 零注入:hanxi guoheview 全包 `cmd.Env`/`Setenv` 零命中(本波实测 grep),
            // 空表的原样形状记在 `facts::ENV_INJECTIONS`。
            env: Vec::new(),
            // **恒 None,而且这个 None 是判据**:`UiCore_Window` 是果核 core-ui 框架的
            // 共享类名,hanxi 两处明令禁止拿它寻窗(`instance/prober.go:15-16`、
            // `instance/probe_windows.go:18-19`「严禁用作 FindWindow 条件」——多实例
            // 与兄弟应用全撞车)。身份判据只有"进程名 + EnumWindows 按 PID 归属过滤"。
            window_class: None,
            // None:hanxi 的窗口判据是"可见 ∧ 标题非空"的**通用**形制
            // (`probe_windows.go:80-89`),不是某个标题模式;填字面量等于凭空造一条
            // 上游没保证的标题契约(设置类子面板标题形如「图片信息 - GuoheView」且恒不可见)。
            window_title_like: None,
            // **恒 None:上游没有单实例互斥体**。`instance/prober.go:10-11` 是主动探测记录
            // (候选 GuoheView / MagicView / {id}-sim 全部 OpenMutex 返 ERROR_FILE_NOT_FOUND)。
            // 填任何名字都是把上游没有的判据写进声明面(与 quicklook 的
            // `QuickLook.App.Mutex` 恰成对照:那家有,所以那位是唤窗与就绪的唯一因子)。
            mutex: None,
            // 无信使:`module.go:11-13` 原注「无信使转发路径」——多实例上游二次拉起
            // 得到的就是**独立新窗口**(两进程并存,`prober.go:9-11`),不存在"转发参数后自退"。
            // 百工侧的 `Messenger::SecondInstance` 在这里填上就是假通道(它会把"另开窗口"
            // 演成"唤回已有窗口",而 hanxi 恰恰把这条列为家族信使模式的同源教训,
            // `instance/instance.go:158-163` 原注「请勿好心改成 Wait/绑 Job」)。
            messenger: None,
            // 数据改道 = 官方便携标记:配置 `config.ini` 落在 exe 同目录的**前提**是
            // `portable.ini` 在场(hanxi `manager.go:26` 字段注;缺标记 ⇒ 配置写进
            // %APPDATA%,`manager.go:112-114` 原注)。`native_dir` 留 None:hanxi 从未
            // 写出非便携形态的确切路径(只有「%APPDATA%」这一级),编一个具体子目录就是猜。
            // **接线现状(如实)**:百工侧 `RelocateVia::PortableIni` 零消费点,补写件也不存在
            // (`facts::ENGINE_GAPS` 第 4 条)⇒ 本位今天只表达"改道手段是便携标记"这一事实。
            data_relocate: Some(DataRelocate {
                native_dir: None,
                via: RelocateVia::PortableIni,
            }),
            // 2000ms = 引擎默认档,与 hanxi 的 `closeGracePeriod = 2 * time.Second`
            // (`instance/instance.go:31`,原注「真机实测关窗即退在 3s 内完成」)等值
            // ⇒ 留 None 即等价(家族基准档清单里 guoheview:31 在册,`spec.rs:418-426`)。
            grace_ms: None,
            // **None = 现形状装不下,不是没有就绪面**:hanxi 的 `WaitReady` 轮的是
            // "可见且带标题的顶层窗口出现"(`probe_windows.go:64-89`,150ms 一拍 +
            // 超时前末位复探,上限 `service.go:27` 20s),而 `ReadyProbe` 只有进程名与
            // 端口两种因子(`bg-artifact/src/spec.rs:558-571`)。
            // 拿"进程名 GuoheView.exe 在场"冒充就绪会踩本家自己的一条事实:多实例应用,
            // 用户双击图片打开的窗口同样让进程在场(`prober.go:9-11`)。
            ready_probe: None,
            // WM_CLOSE 有**一手执行面**:`instance.go:104-108` 的 QuitHook 按自有 PID 投递
            // (`close_windows.go:21-41`,wmClose = 0x0010),hanxi 实测"关窗即退、实例数
            // 3 秒内归零"(`prober.go:17-19`)⇒ 与 piclite(关窗藏托盘、只能强杀)相反,
            // 这里的优雅通道存在且有效。投递范围**只碰自有 PID** —— 这是本家 Quit 的
            // 安全边界(误伤用户窗口是事故,`close_windows.go:15-20` 原注)。
            quit_signal: QuitSignal::WindowClose,
            // 无终态回写协程需要收口(settle 位是 piik 的 stdin 信令波预留)。
            settle_timeout_ms: None,
            // 「随宿主退出」开关默认 false ⇒ `Detached = !GetFollowOnExit()` = **默认脱管**
            // (hanxi `store.go:18` 字段注「独立运行,不随 Hanxi 退出一起关闭」+
            // `service.go:426`)。本位是授权位:不填 true,`Guard::with_detached` 会按
            // "未授权"拒收(`bg-process/src/guard.rs:362-367`),把看图器"关掉百工不该
            // 顺手杀了我正在看的图"这条产品事实抹掉。
            // **接线缺口与 quicklook/papertodo 同源**:`with_detached` 在产品侧零调用点
            // (`facts::ENGINE_GAPS` 第 5 条)⇒ 今天做不到,不许在话术里承诺。
            detached_ok: true,
            // 空集:GUI 子系统程序,`instance/instance.go:128-130` 原文
            // 「无需隐藏控制台窗口,也不做任何窗口干预(零 fork 承诺)」。
            spawn_flags: SpawnFlags::empty(),
        },
        // ── 更新规则 ──
        update: UpdateRule {
            // stable_only:hanxi `check_update.go:33-36` 取首个非 IsPre 条目比更新。
            // 与 Channel 级的 radar 同值不是重复:顶层位管"这一家能不能点亮雷达",
            // 渠道位管"这一列算不算更新源"(两轴在引擎里各有消费点)。
            radar: RadarPolicy::StableOnly,
            // 版本串无噪声后缀:归一形是 `v<version>.<version_code>`(`remote.go:120、:137`),
            // 显示口径带 v 前缀(`versionFromToken`/`normalizeVersion` 同形),
            // 没有 `-win64` 一类要剔的尾巴。
            strip_suffixes: vec![],
        },
        // ── 怪癖位 ──
        // EXTERNAL_INSTANCES:`instance/instance.go:25` 的 StateExternal +
        // `service.go:90-110` 的 5s 轮询 + `service.go:393-414` 的 external 三分支编排。
        // DATA_RELOCATE:配置随便携标记走(见 `process.data_relocate` 注)。
        // **不置 SINGLE_INSTANCE_GLOBAL**:上游压根没有互斥体(见 `process.mutex` 注),
        //   二次拉起得到独立新窗口(`prober.go:9-11`)——这一位说的正是"有全局锁可探",
        //   在这里填 true 等于声明一条被 hanxi 当场探测否定掉的事实。
        // **不置 ELEVATE**:hanxi guoheview 全包 `elevat|管理员|runas|740` 零命中
        //   (本波实测 grep),便携 zip 解包不碰系统,运行期清单也无提权要求。
        // **不置 HIDDEN_DEFAULT**:catalog 在册 + Nav GroupDesktop(module.go:65),默认可见。
        // **不置 NO_KILL_ON_EXIT**:托管进程恒在 JobObject 圈内
        //   (`prober.go:7-9` JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE),差别只在
        //   `DetachFromJob` 换的 SetAllowKillOnClose(false) 变体(`instance.go:130-133`)
        //   ⇒ 与 quicklook 同一结论、同一族误映射教训(spec-draft 曾把这一位填错)。
        quirks: Quirks::EXTERNAL_INSTANCES.union(Quirks::DATA_RELOCATE),
        // ── 动作面:逐条对 hanxi 后端方法,不按"看着像"补钮 ──
        actions: vec![
            // 打开窗口 = hanxi 的一等钮(`service.go:387-443` OpenWindow,前端
            // `guoheview.ts:92-107` primary「打开窗口」)。hanxi 的语义是**三分支**:
            // 聚焦自有实例 / 唤回外部实例 / 另开独立窗口(`module.go:11-13`)。
            // 百工侧只有前两支的一半:`HostedCommand::Activate` 走引擎面
            // (`bootstrap.rs:417` → `with_guard(GuardOp::Activate)`),running 档唤自有窗,
            // stopped 档由泵先发 Start(`bootstrap.rs:416`)冷启动;而"唤回用户自己开的
            // 那个窗口"与"另开一个不进 Job 的独立窗口"两条通道**没有执行面**
            // (external 态下 Activate 拿不到自有 guard 的窗 → 明确拒语
            // `bootstrap.rs:3091-3093`,不会静默成功)。
            ToolAction {
                id: "open_window".into(),
                label: "打开窗口".into(),
                // 成败对账 = 窗真在:hanxi 的 running 分支以 `Focus()` 返回值为据
                // (`service.go:415-419`,唤不到就退化成「窗口尚未出现,请稍候片刻」),
                // 冷启动分支以 `WaitReady` 的可见窗在场为据(`service.go:429-437`)
                // ⇒ 两条都是可回读的外部事实,不是"投递即成功"。
                proof_class: ProofClass::WindowAppears,
                // served 不写 = Wired:running/stopped 两档走引擎通用面(判据同 rufus/mangodisk);
                // external 档做不到的那半截写在它自己的话术里,不靠摘掉整颗钮来表达。
                title_for: vec![
                    (
                        "running".into(),
                        "唤起百工自己启动的果核看图窗口(按自有 PID 置前)".into(),
                    ),
                    (
                        "starting".into(),
                        // service.go:398 回执原话(启动中)
                        "果核看图正在启动中,请稍候".into(),
                    ),
                    (
                        "stopped".into(),
                        // service.go:424-439 的冷启动链:解析 active 版本 → 无参拉起 →
                        // 等可见窗口出现(上限 20s)。
                        "启动托管实例并打开浏览窗口(无参拉起;就绪判据是可见窗口出现,上限 20 秒)".into(),
                    ),
                    (
                        "external".into(),
                        // **这条不许照抄 hanxi**:那边会唤回外部窗口或另开独立新窗
                        // (`service.go:399-414`),百工侧今天两条都没有实现面。
                        // 说"已唤回"就是假成功(档案 #32)。
                        "场上是**你自己打开的**看图窗口,它不在托管范围内:百工的「打开窗口」只认自己启动的那个实例,既不唤回外部窗口也不替你另开独立窗口(hanxi 会,那是两条未接线的通道)。要托管运行,先按「启动」拉起它自己的实例".into(),
                    ),
                    (
                        "failed".into(),
                        "百工启动的实例已异常退出,先按「刷新」把状态读新再决定".into(),
                    ),
                ],
                ..Default::default()
            },
            // ── 结束外部实例(D23 声明位;三条资格判据逐条核对,判据表在
            // `crates/bg-modules/tests/terminate_action.rs`)──
            // 1. `Quirks::EXTERNAL_INSTANCES` 已置 ⇒ 泵真会报 external(5s 轮询 +
            //    GetStatus 复探,`service.go:28`/`:90-110`/`:372-377`);
            // 2. `process.exe = "GuoheView.exe"` ⇒ 圈外候选 pid 有坐标;
            // 3. 本家**有窗可投**(has_main_window = true)⇒ 话术走"先请它自行退出、
            //    宽限耗尽才强杀"那一档,**不许**写"没有窗口可投/当场强杀"(那是 frpc 档)。
            // 上游"关窗即退"(prober.go:17-19)使这句是真话。
            ToolAction {
                id: "terminate_external".into(),
                label: "结束外部实例".into(),
                // 回执 `TerminateReport{stage,ended,forced,survivors}` 可回读,
                // `Ok` ≠ 成功(AlreadyGone = 它本来就已退)⇒ SyncReceipt。
                proof_class: ProofClass::SyncReceipt,
                served: ActionSupport::Wired,
                // 作用面 Module:宾语是"场上那个外部实例",与装了哪个版本无关
                // (标成 Version 会掉进版本行,那颗钮的出场条件由泵按 external+pid 算)。
                scope: ActionScope::Module,
                title_for: vec![
                    (
                        "external".into(),
                        // 六个必含件逐条对齐 terminate_action.rs(多同名实例 / 只结束选中的 /
                        // 子孙只报告 / 拒杀名单不给强行继续 / 身份回显 / 以回执为准)。
                        "结束**你自己启动的**果核看图实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID)。果核看图是关窗即退的程序,默认先请它自行退出(投递关窗消息),宽限耗尽才强杀;上游无托盘驻留,所以优雅通道真能收口。它是多实例应用,同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                    ),
                    (
                        "running".into(),
                        "这是百工自己启动的果核看图实例,停它请走「退出」;这颗钮只针对你自己启动的外部实例".into(),
                    ),
                    (
                        "starting".into(),
                        "百工自己的实例正在启动;这颗钮只针对你自己启动的外部实例".into(),
                    ),
                    (
                        "quitting".into(),
                        "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into(),
                    ),
                    (
                        "stopped".into(),
                        "现在没检测到果核看图的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into(),
                    ),
                    (
                        "absent".into(),
                        "这一页报的是未安装,没探测到果核看图实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into(),
                    ),
                    (
                        "unconfirmed".into(),
                        "果核看图的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                    ),
                    (
                        "failed".into(),
                        "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into(),
                    ),
                ],
            },
            // 导入本机副本 = hanxi 一等动词(`service.go:337-355` ImportLocal +
            // `manager.go:458-500` 整套搬运;前端 `guoheview.ts:65-73` prompt)。
            // **回滚只靠这一条**:上游接口无历史版本(`remote.go:222-224`),
            // 旧版只能从本机已有目录收编(`module.go:9-10` 包注原文)。
            // 引擎 handler 在场(`bootstrap.rs:683` 的 `"import_local"` 臂)⇒ Wired。
            ToolAction {
                id: "import_local".into(),
                label: "导入本地目录".into(), // guoheview.ts:152 importLabel「⇥ 导入本地目录」去 emoji
                // SyncReceipt:整树复制 + 落账由百工同步做完,版本目录出现新条目可回读;
                // 拿不到 PE 版本时落 `imported-<sha256 前 12 hex>`(hanxi `manager.go:465-475`,
                // 百工侧 `tree::is_imported_token` 认两档兜底形制)⇒ 不许写"无法确认送达"。
                proof_class: ProofClass::SyncReceipt,
                // scope = Module:版本是导入的**产出**不是宾语(宾语是源目录),
                // 挂 Version 时"本机装了、百工什么都没装"这一档根本没有行可点。
                scope: ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    (
                        "absent".into(),
                        "收纳本机已有的果核看图便携目录整套(含 GuoheView.exe 与同目录的解码内核 DLL、resources/、plugins/);配置 config.ini 随目录一并搬入".into(),
                    ),
                    (
                        "stopped".into(),
                        // 与 hanxi 的**一处有意差异**必须说出口:那边缺标记会补写
                        // `portable.ini`(`manager.go:483`),百工侧补写件不存在
                        // (`facts::ENGINE_GAPS` 第 4 条)⇒ 缺标记的目录照样收,但配置
                        // 可能落进 %APPDATA% 而不是隔离目录。
                        "收纳本机已有的果核看图便携目录整套。注意:缺 portable.ini 的目录百工也收,但不会替你补写官方便携标记(hanxi 会)——那种情况下程序的设置可能写到用户目录,不在隔离目录内".into(),
                    ),
                    (
                        "running".into(),
                        // hanxi `service.go:344-349` 的硬前置与理由原文。
                        "托管实例正在运行,请先退出再导入(运行中的 exe 与 DLL 被系统独占,拷贝必然失败)".into(),
                    ),
                    (
                        "external".into(),
                        "检测到外部看图实例在运行,请先退出再导入(运行中的文件被系统独占,拷贝会当场失败)".into(),
                    ),
                ],
            },
            // 「打开位置」= hanxi `service.go:358-368` OpenDir → `windows.RevealDir`
            // (原注「刻意不走 explorer.exe <file> 的"执行"语义」)。引擎 handler 在
            // (`bootstrap.rs:605`),摆位由 `host_view::BAND_SLOTS` 单源决定。
            ToolAction {
                id: "open_dir".into(),
                label: "打开位置".into(),
                // Unprovable:explorer 拉起不回话(airsnip/rufus/quicklook 同钮同档)。
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // 「官网」= hanxi `service.go:557-575`(RepositoryURL/OpenRepository →
            // `remote.go:36` 的 siteURL)。**上游闭源,没有仓库页**(`module.go:8`),
            // 这一颗开的是官网页面 ⇒ label 不写"仓库"(钮名指错东西也是谎报)。
            // 引擎 handler 在(`bootstrap.rs:666`,取址走 `host_view::repo_url_of`)。
            ToolAction {
                id: "open_repo".into(),
                label: "打开官网".into(),
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // **不提供任何文件关联/默认应用动作**:见本文件头注的红线与 D64。
            // **不提供 create_shortcut**:hanxi guoheview 无该 RPC
            //   (全包 grep `Shortcut|快捷` 零命中,本波实测)⇒ 声明它 = 假入口。
            // **不提供带图打开 / 命令行预览类动词**:argv 恒空,上游 CLI 面未证实
            //   (`facts::FILE_ARG_UNVERIFIED`)。
            // **不提供 set_active / uninstall 的声明**:类型化入口已覆盖
            //   (`pump::typed_hosted_call`,在册各家无一例外),不叠第二份名单。
            // **不提供 follow_on_exit 的钮位**:它是设置位不是动作
            //   (hanxi 前端 `guoheview.ts:166-178` 的 extras.followOnExit),
            //   百工侧对应 `process.detached_ok` + 装配根那条未接线的 with_detached
            //   ⇒ 勾了照关是假承诺(quicklook/papertodo 同判据),今天不摆。
        ],
        // **true**:上游有自有浏览窗口,「打开窗口」的宾语确实存在
        // (`service.go:387-443` 的三分支编排 + `probe_windows.go:91-113` 的按 PID 唤窗)。
        // 连带效果:`terminate_external` 的"有窗档"话术判据按这一位分派(见该动作注 3)。
        has_main_window: true,
        // 无 stdout 面:hanxi 全仓 StdoutPipe 只有 frpc/piik 两家,guoheview 全包零命中
        // (本波实测 grep);GUI 子系统程序,日志区渲染即空壳。
        has_stdout_log: false,
        // **空串**:该工具没有独立配置目录 —— 便携模式下 `config.ini` 与 exe 同目录,
        // 即住在版本隔离目录本体里(hanxi `manager.go:26` 字段注 + `store.go` 只存
        // activeVersion/followOnExit 两个托管侧键)。所以"打开数据目录"与"打开位置"
        // 是同一个落点 ⇒ 不另造第二颗钮,也不填一个假记号(quicklook 同判据)。
        config_dir: String::new(),
        // 上游**未开源**(module.go:8「闭源 freeware」),这里给的是官网地址
        // (hanxi `remote.go:28` `siteURL = https://pic.ghxi.com`,消费点
        // `service.go:563`/`:573`)。`repo_url_of` 的判据是"显式值优先"
        // (`bg-app/src/host_view.rs:199-207`),所以非 GitHub 源照样能出这一位;
        // 但逐版 Release 链接恒 null(那条要求源是 Github,`host_view.rs:74-76`)——
        // 上游接口本来也没有历史版本页可链,与事实一致。
        repo_url: facts::SITE_URL.into(),
        // hanxi 无建快捷方式 RPC(见动作表尾注)⇒ 空串 = 不提供该入口。
        shortcut_name: String::new(),
        // ── 落位/卸载通道 ──
        // 便携解包:官方 zip 解进 `versions/guoheview/<前缀+版本>/`,进程由 JobObject 托管。
        // 四档语义逐条有出处:
        // · 真相 = DirAnchor:`manager.go:86-150` ListInstalled 按目录扫描(stat exe + portable.ini);
        // · hosts_process = true:`instance/instance.go:110-140` Start 绑 Job
        //   (变体含 DetachFromJob);
        // · requires_elevation = false:下载 + 解包不碰系统,运行期也无提权要求(见 quirks 注;
        //   **与 `Quirks::ELEVATE` 是两条轴**,MODULES §6.1 第 3 条);
        // · residue = DirOnly:删版本目录即净 —— 配置就在目录里,不写注册表、不留服务
        //   (hanxi `manager.go:308-315` Remove 委托 Tree 删除;卸载正在运行的版本先被拒,
        //   `service.go:294-299`)。
        install_channel: InstallChannel::portable_zip(),
        // **不退** —— 而且是本家的产品事实,不是缺省:`module.go:14-15` 原文
        // 「无空闲自动退出:看图器"进程活着=窗口开着=用户在看图",空闲退出只会打断浏览」,
        // `instance/prober.go:20-21` 同口径。与 piclite(关窗藏托盘 → 3 分钟巡检)本质不同。
        idle_policy: bg_artifact::spec::IdlePolicy::Never,
        // Never 档本位无意义(不巡检),按"漏填不改变行为"留 false。
        idle_requires_window_closed: false,
        // **不设功能下限闸**,三条理由:
        // ① 上游接口本来只返回**当前版本**(`remote.go:200-207`),没有"历史行要挡"的场合,
        //    min_version 在这里没有作用对象;
        // ② 语义也不对:本家真正的门槛是"官方只给 MD5"这条摘要强度问题,
        //    拿功能下限冒充摘要闸是已定判据(quicklook/piclite 同口径);
        // ③ 形状闸另有其人:`remote.go:121-124` 的四段形状校验在**解析层**当场拒
        //    (`facts::is_four_segment`),与列表下限无关。
        min_version: None,
        // 进雷达:hanxi 实现了 `extapi.UpdateChecker`(module.go:108-110 直调
        // `version.Manager.CheckUpdate`),且 `check_update.go:31-51` 的"廉价承诺"契约
        // 与百工雷达同形(不写盘、不懒激活、远程复用缓存)。
        radar_opt_out: false,
        // **false**:便携实例的配置住在自己的版本目录里(`manager.go:26` 的 portable.ini 语义),
        // 用户自装的副本读它自己那份 ⇒ 百工改托管版本不会连带改到外面那个。
        // **一条如实的例外**:缺 portable.ini 时上游会把配置写进用户目录
        // (`manager.go:112-114` 原注),那一档的连带性由补写缺口承担,不由本位谎报;
        // 本位填 false 说的始终是"百工不主动改写共享数据",这句没有反例。
        data_dir_shared_with_upstream: false,
        // 逐字取 hanxi 前端确认框文案(`guoheview.ts:56-58` description
        // 「该版本托管目录（含其 config.ini 设置）将被删除，不可恢复。」),
        // 按本仓口径把全角括号套叠改写成逗号分句,保留"含设置"这一条不可忽略的后果 ——
        // 与 `residue = DirOnly` 配套:删的是版本目录,而配置**就住在**里面。
        uninstall_advisory:
            "该版本隔离目录将被删除,不可恢复;目录内的 config.ini 设置一并删除".into(),
        // **退出告示**:两条真话,逐字对 hanxi ——
        // ① 机制:`Quit` 走"关窗消息 + 2s 宽限 + Job 兜底"(`instance.go:165-176`),
        //    且"设置随窗口落盘"(`guoheview.ts:112-117` quit.titleFor 的原文);
        // ② 边界:external 态不越权强杀(`service.go:451-455` 回执原文
        //    「当前是用户自行打开的看图窗口，请在其窗口内关闭」)。
        quit_advisory:
            "退出会向百工启动的那个窗口投递关窗消息(关窗即退,设置随窗口落盘);你自己双击图片打开的看图窗口不受影响,百工不代关。".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::ID,
    name_cn: facts::NAME_CN, // hanxi catalog.go:200 与 module.go:54 同值
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:模块 id / 上游品牌名 / 历史名 / 中文名 / 拼音 / 用途词(frpc「内网穿透」
    // 同族口径;首词恒为 id 本身)。品牌拼法的取证:catalog.go:201、
    // `version/remote.go:44` 的资产名样例、`module.go:1` 的包注**三处同写 GuoheView**,
    // 同一行包注另写「原 MagicView」⇒ MagicView 是**历史名**,机主可能按旧名搜,必须收。
    // 匹配是大小写不敏感的子串比较(`bg-app/src/bootstrap.rs:3170-3178`)⇒ 不重复登记大小写两形。
    aliases: &[
        "guoheview",
        "magicview",
        "果核看图",
        "果核",
        "看图",
        "guohe",
        "kantu",
        "图片查看器",
    ],
    hidden: false,
    // 组归属两证:hanxi catalog.go:202 `Category: "desktop"` +
    // module.go:65 Nav `Group: extapi.GroupDesktop`(两处同词)。
    category: facts::CATEGORY,
    // D32/D41' 裁剪口径(`crates/bg-modules/src/registry.rs:29-32` 的唯一成文处):
    // catalog.go:201 的长 Description「果核看图 GuoheView 极速 RAW 图片查看器：官方发布接口
    // 版本管理、JobObject 托管启停与窗口唤起」里只有**一个**分隔符 = 首个「：」,
    // 其后是子功能列举 ⇒ 按口径整段丢弃;无尾部括号附注 ⇒ 无第二段可处理。
    // 与 module.go:56 的 Info().Description 逐字相同(两处同源),所以"裁不裁"对这两处
    // 不存在分叉:成品就是 `facts::CATALOG_DESCRIPTION_CUT`(判据
    // `tests/guoheview_spec.rs::catalog_description_is_pretrimmed_per_registry_rule`)。
    // 顺带一句:被裁掉的那半句里恰好含"托管启停",而百工今天**远程列表还接不通**
    // (`facts::ENGINE_GAPS` 第 1/2 条)——裁剪口径在这里又一次避免了悬停文案替未接线的链路背书。
    description: facts::CATALOG_DESCRIPTION_CUT,
};
