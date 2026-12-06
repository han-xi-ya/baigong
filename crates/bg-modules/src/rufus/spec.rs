//! rufus:USB 启动盘制作工具(D52 批 B 第 2 家)的 Spec 声明面。
//! 一手来源:`hanxi/internal/modules/rufus/`(module.go/service.go/store.go/
//! version//instance/),逐字段配 `文件:行` 出处;上游 GitHub API 于
//! 2026-12-06 实测取证(`api.github.com/repos/pbatard/rufus/releases?per_page=100`,
//! 91 个 release 全量单页),冻结事实见 `crates/bg-modules/tests/rufus_spec.rs` 的表。
//! 与草案 docs/refactor/spec-draft-b.md §rufus 的**实测差异**:上游最新已到
//! v4.16(草案取证止于 v4.15);且该 release 页**从未出现 .zip 资产**(91 个
//! release 全扫零命中)——任务书"release 里既有 .exe 也有 .zip"的历史坑在现行
//! 发布形制下已不存在,资产闸仍按 `rufus-*p.exe` 便携单 EXE 收形。

use bg_artifact::spec::{
    ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, InstallerLaunch, Layout,
    ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Spec, ToolAction, UpdateRule,
};

/// rufus 是**裸 EXE 交付 + 目录落位托管**形态:资产即单文件 exe(无 zip 可解),
/// `Tree::install` 的解包分支对非 zip 直接拒(bg-artifact/tree.rs:241-259),
/// 装配根对应通路是 `bootstrap::install_by_channel → install_bare_exe`
/// (crates/bg-app/src/bootstrap.rs:2299-2303、:2478+)——该通路只挂在
/// `InstallChannel::InstallerLaunch` 分支上,所以通道档选它,但**取的是与本家
/// 实情相符的四条语义**(DirAnchor 真相 / 托管进程 / 免安装期提权 / 删目录即净),
/// 不照抄 douzy 的 Unknowable/CacheOnly 档。逐条注见下方。
pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
        id: "rufus",
        name_cn: "Rufus 启动盘", // hanxi module.go:59 Nav Title「Rufus 启动盘」同词
        // ── 来源 ──
        // version/remote.go:24-25 repoOwner="pbatard"/repoName="rufus";
        // hanxi 侧 API 取 per_page=60(remote.go:26),百工引擎 fetch 统一 per_page=100
        // (bg-artifact/fetch.rs),91 个 release 单页即全量,无降页差。
        source: bg_artifact::spec::Source::Github {
            owner: "pbatard".into(),
            name: "rufus".into(),
        },
        // ── 资产形制 ──
        // 便携单 EXE:资产名 `rufus-<X.Y>p.exe`(hanxi version/remote.go:122-138
        // findPortableAsset 精确命中 `rufus-X.Yp.exe`,退一步收 `rufus-X.Y.exe`——
        // 实证两形态**字节级同哈希**,同一二进制:2026-12-06 API 实测 v4.8~v4.16
        // 连续 9 版 installer 与 p.exe 的 digest 全等,见 tests/rufus_spec.rs 冻结表)。
        // glob `rufus-*p.exe` 天然排除:_x86/_arm64(尾缀 "_x86.exe"/"_arm64.exe"
        // 不以 "p.exe" 结尾)、.exe.sig(尾缀 ".sig")。hanxi 的"退收安装版"第二档
        // 在实证上恒不触发(59 个两段式 tag 全部自带 p.exe,installer_only=[]),
        // 百工 glob 挑包无二档形态(bg-artifact/spec.rs AssetRule::pick 单遍),
        // 不为此补位 = 与现状零差。InstallerOnly 变体名说的是"资产即裸 exe、
        // 无容器可拆"(spec.rs:121-127 注),执行语义由 install_channel 定。
        asset: AssetRule::InstallerOnly {
            pattern: "rufus-*p.exe".into(),
        },
        // ── 布局锚点 ──
        layout: Layout {
            // 版本目录 `rufus_<X.Y>`:hanxi version/manager.go:24 treeEntryName="rufus"
            // + :22 注「<root>/rufus_<version>,与历史布局 rufus_4.15 同构」;
            // bg 侧 installed_dir_name = tree_prefix + version(去 v 形),逐字同形。
            tree_prefix: "rufus_".into(),
            // 锚点 = 落盘定名 `rufus.exe`:manager.go:21「落盘定名(与版本无关):
            // ResolveExe 确定性寻径、进程名探测稳定」。单文件无解包树,锚点恒在根,
            // 无包装目录可言 → fallback None、anchor_at_root false(无壳可剥,
            // 判据与 true 等价,取默认不额外收紧)。
            anchor: "rufus.exe".into(),
            fallback: None,
            // 必含件只有一枚 exe(rufus.ini 是**播种件**不是拒装件:安装期播种
            // manager.go:270-272,启动期兜底再播 instance/config.go:35-49;
            // 用户删掉 ini 属明确意图,hanxi「文件已存在绝不改写/删除不管」,
            // 拿它做 required 就是把可选项钉成拒装条件——事故 #146 同族,留空)。
            required: Vec::new(),
            anchor_at_root: false,
        },
        // ── 进程规则 ──
        process: ProcessRule {
            exe: "rufus.exe".into(),
            // 无参拉起是唯一启动语义:instance/instance.go:106「Rufus 无后台启动
            // CLI,唯一启动语义即"无参拉起 → 主对话框显示"」、:130 Args 生产恒 nil。
            args: vec![],
            // env 零注入:hanxi rufus 全包无 cmd.Env(instance/ 全文 grep 零命中;
            // 全仓注入实证在 piik/recordly/ddnsgo/dbx,不在本家)。
            env: Vec::new(),
            // 类名/标题都不按它们寻窗:主界面确是 #32770 系统对话框类
            // (instance/probe_windows.go:72-73「Rufus 主界面是模态对话框(类 #32770),
            // 顶层枚举天然覆盖」)——那句讲的是**无需类名过滤**而非"按类名过滤":
            // #32770 全系统通用,拿它当主类名会把别的进程对话框算进来;
            // 唤窗/探窗判据恒为「按 PID 的可见+标题非空顶层窗」
            // (instance/close_windows.go:36-40、winfocus_windows.go:93-103)。
            window_class: None,
            window_title_like: None,
            // 单实例权威信号 = 固定命名互斥体 Global\Rufus:
            // probe_windows.go:16-19(src/rufus.c CreateMutexA "Global/Rufus" 实证,
            // "/" 与 "\" 命名空间等价)+ prober.go:19-21「名称稳定可预测,存在性探测
            // 以互斥体为权威」。本位同时是就绪判据的推导源(见 ready_probe 注)。
            mutex: Some("Global\\Rufus".into()),
            // **信使禁用,三条歧路全封死**:openidea 型第二实例信使在这里是**有害**的
            // ——上游二次启动抢锁失败弹 MB_SYSTEMMODAL"已在运行"错误框再退出
            // (instance/instance.go:148-153 rufus.c 实证原文「二次拉起不但唤不了窗
            // 还要用户多点一次对话框——"打开窗口"绝不能走信使,只能直操作窗口。
            // 此决策理由请勿在后续维护中"好心"改回二次拉起」)。
            // 引擎侧唤窗走 Guard::activate → focus_for_pid 直唤(bg-process/guard.rs:731-745,
            // 可见+标题非空+按 PID),逐字等价 hanxi restoreWindowByPID。
            messenger: None,
            // 数据不改道而是**便携自锚**:exe 同目录 rufus.ini 在场即全设置走 ini、
            // app_data_dir 锚定 exe 目录(instance/config.go:8-11,src/rufus.c/settings.h
            // 实证)——不存在"默认目录在别处、需要重定向"的形态,DataRelocate 无物可表。
            data_relocate: None,
            // 宽限 None = 吃引擎默认 2s:hanxi closeGracePeriod 恰为 2s
            // (instance/instance.go:30),bg-artifact spec.rs grace_ms 档位谱的
            // 「家族基准档」清单点名 rufus:30,漏填即同值,不自钉第二常数。
            grace_ms: None,
            // 就绪判据留 None = 现形状装不下,**不是没有就绪面**:
            // service.go:26 readyTimeout=15s「冷启动就绪上限(进程出现;Rufus 单文件
            // exe 拉起即弹主对话框)」→ service.go:417 WaitReady(readyTimeout);
            // 权威因子是互斥体在场(probe_windows.go:26-33 IsRunning 先 OpenMutex 再退
            // 进程枚举),ReadyProbe 装不下"句柄在场"因子(openidea 同判据,出处
            // bg-artifact spec.rs ReadyProbe 注),判据由 bg-process 从 process.mutex 推导。
            ready_probe: None,
            // WM_CLOSE 是唯一优雅通道:对话框应用无托盘、无 CLI 退出信使,
            // 关主对话框即退进程(prober.go:26-29「无 CLI 退出信使(-g/-i/-l/-f/-w/-x
            // 全为启动参数)…Quit 走 WM_CLOSE + 宽限 + JobObject 强杀兜底」;
            // close_windows.go:26-35 postCloseByPID 按自有 PID 投)。
            quit_signal: bg_artifact::spec::QuitSignal::WindowClose,
            // 无监督协程收口需求(settle 位为 piik 的 stdin 波预留,rufus 无此面)。
            settle_timeout_ms: None,
            // 「随百工退出」开关实证齐备:service.go:411 Detached: !GetFollowOnExit()、
            // :474「联动开启才杀;关闭则完全不影响工具(Job 已解除 kill-on-close)」、
            // store.go:19-20 followOnExit 默认 false=独立运行。默认脱管是机主可见的
            // 产品事实,false 等于抹掉(airsnip/openidea/flclash 同族先例)。
            detached_ok: true,
            // 空集 = 刻意不干预窗口:instance.go:125-126「刻意不设置 HideWindow 等
            // 窗口干预:Rufus 是 GUI 子系统对话框应用…需保留其原版行为(零 fork 承诺)」。
            spawn_flags: bg_artifact::spec::SpawnFlags::empty(),
        },
        // ── 更新规则 ──
        update: UpdateRule {
            // tag 恒两段式 `^v\d+\.\d+$`(version/remote.go:46-49 plainSemverTag:
            // 「beta 预发布 tag(v4.5b1 形态)与非规范 tag 一律丢弃,托管只收稳定版」;
            // 2026-12-06 实测:59 个纯两段式 tag,prerelease/draft 全 0,beta 形 0 枚)。
            radar: RadarPolicy::StableOnly,
            // 噪声为空:tag 原文带 v,显示/目录规范成 vX.Y(remote.go:199 注),
            // 资产名里的版本段不带 v 由 pick 的 trim 对齐(bg-artifact spec.rs:160)。
            strip_suffixes: vec![],
        },
        // ── 怪癖位 ──
        // ELEVATE:manifest requireAdministrator,未提权父进程 CreateProcess 直接
        // 失败 740 且**系统不代弹 UAC**(close_windows.go:52-58、prober.go:30-32)。
        // SINGLE_INSTANCE_GLOBAL:Global\Rufus 固定名互斥体(见 process.mutex 注)。
        // EXTERNAL_INSTANCES:外部实例是产品事实——service.go:27 watchInterval=5s
        // 轮询校正 external(service.go:96-110 activate)、OpenWindow 的 external 分档
        // 直唤窗(service.go:399-404)、Quit 对 external 不越权强杀(service.go:439-443)、
        // 前端横幅「检测到外部 Rufus 实例」(rufus.ts:95-98)。
        // 无 DATA_RELOCATE(便携自锚,见 data_relocate 注)、无 HIDDEN_DEFAULT
        // (catalog.go:474-487 在册页默认可见)、无 NO_KILL_ON_EXIT(JobObject
        // KILL_ON_JOB_CLOSE 恒在,联动开关只切 AllowKillOnClose,prober.go:14-16)。
        quirks: Quirks::ELEVATE
            .union(Quirks::SINGLE_INSTANCE_GLOBAL)
            .union(Quirks::EXTERNAL_INSTANCES),
        // ── 动作面 ──
        actions: vec![
            // 打开窗口 = 模块第一动词:module.go:66-71 托盘「启动 Rufus」与页面
            // 主钮复用同一 OpenWindow 入口(rufus.ts:68-75 label「打开窗口」去 emoji,
            // titleFor 三态分叉 :76 逐字取)。
            ToolAction {
                id: "open_window".into(),
                label: "打开窗口".into(),
                // 成败对账 = 窗真在:external/running 两分支都以窗口为对象直操作
                // (service.go:399-411);cold start 判据链 WaitReady(进程)→ 主对话框
                // 必显(service.go:26「单文件 exe 拉起即弹主对话框」),窗在场可回读,
                // 不是 airsnip 贴图那种 Unprovable。
                proof_class: ProofClass::WindowAppears,
                // served 不写 = Wired:引擎面 `HostedCommand::{Start,Activate}` 的
                // 类型化入口在泵(pump.rs:1143-1145),与 openidea 同形同判。
                title_for: vec![
                    ("starting".into(), "启动中…".into()), // rufus.ts:76
                    ("running".into(), "唤起 Rufus 窗口".into()), // rufus.ts:76
                    (
                        // rufus.ts:76 其余档「启动 Rufus 并显示主窗口」+ :110-112 hint
                        // 的管理员前置事实合并(stopped 档原文点名「需 Hanxi 本身以管理员
                        // 身份运行(否则启动会直接报"要求提升")」)——提权在百工侧
                        // **今天没有消费点**(见方言 elevate.contract),话术只能给指引,
                        // 不许许诺"百工替你提权"。
                        "stopped".into(),
                        "启动 Rufus 并显示主窗口(上游清单强制管理员:需百工本身以管理员运行)".into(),
                    ),
                    (
                        "external".into(),
                        // service.go:403 回执原话术「已唤起外部运行中的 Rufus 窗口」的
                        // 钮面档;外部实例常是浏览器下载的原名版(rufus.ts:95-97)。
                        "唤起外部运行中的 Rufus 窗口(可能是你自己启动的原名版)".into(),
                    ),
                ],
                ..Default::default()
            },
            // ── 结束外部实例(D23 声明位;三条资格判据逐条核对)──
            // 1. EXTERNAL_INSTANCES 已置 ⇒ external 态真会出现(service.go:96-110 轮询);
            // 2. process.exe = "rufus.exe" ⇒ 候选 pid 有坐标(bg-process::guard 按
            //    exe.file_name 枚举;注:hanxi 的进程名**族匹配**覆盖外部原名版
            //    rufus-<X.Y>p.exe(probe_windows.go:41-46、85-92),百工引擎现按单名,
            //    族匹配缺口已列汇报,不改变"该有这颗钮"的资格);
            // 3. has_main_window=true ⇒ 优雅通道有处可投(窗在自有 PID 上,话术
            //    的"先礼后兵"顺序是真话)。
            ToolAction {
                id: "terminate_external".into(),
                label: "结束外部实例".into(),
                proof_class: ProofClass::SyncReceipt,
                // Wired 判据同 openidea:动词路由不看模块(bootstrap::hosted_action 的
                // terminate_flow 分支,bootstrap.rs:576-578),泵按 external+pid 出钮。
                served: ActionSupport::Wired,
                title_for: vec![
                    (
                        "external".into(),
                        // 骨架取 openidea 同词(话术闸的必含件都在),两处 rufus 实情:
                        // ①「写入中」风险是真实回执语义(instance.go:172-174「若此刻正在
                        // 写盘,强杀会产出半成品盘」);②外部实例多为浏览器原名版
                        // (probe_windows.go:41-44 注)。拒杀名单/单目标/以回执为准等
                        // 硬件逐字保留——它们由 terminate_action.rs 的闸钉着。
                        "结束你自己启动的 Rufus 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID),默认先请它自行退出、宽限耗尽才强杀;若它正在写 U 盘,强杀会产出半成品启动盘,确认框会一并提示。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                    ),
                    ("running".into(), "这是百工自己启动的 Rufus 实例,请用「退出」;这颗钮只针对你自己启动的外部实例".into()),
                    ("starting".into(), "百工自己的 Rufus 实例正在启动;这颗钮只针对你自己启动的外部实例".into()),
                    ("quitting".into(), "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into()),
                    ("stopped".into(), "现在没检测到 Rufus 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into()),
                    ("absent".into(), "这一页报的是未安装,没探测到 Rufus 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into()),
                    ("unconfirmed".into(), "Rufus 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into()),
                    ("failed".into(), "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into()),
                ],
                ..Default::default()
            },
            // 导入本地便携 exe:hanxi 一等动词(module.go:74-90 Services 面的
            // ImportLocal;service.go:322-341「文件路径或所在目录均可;源旁随行
            // rufus.ini 一并搬运保住便携配置」;前端入口 rufus.ts:59-67 提示原文
            // 「请输入 Rufus 便携 exe 完整路径或所在目录(如 rufus.exe /
            // rufus-4.15p.exe)」)。
            // **served = Unwired(实测 2026-12-06)**:装配根无 import_local handler
            // (bootstrap.rs:517 注「import_local 今天就走这条:引擎侧导入链要文件
            // 选择器 + PE 版本探测,尚未落地」),点下去只能落方言拒语——airsnip
            // (spec.rs:367-382)、flclash(:174-181)同档同判。接线落地后翻 Wired,
            // UI 零改动。
            ToolAction {
                id: "import_local".into(),
                label: "导入本地 exe".into(), // rufus.ts:120 importLabel 去 emoji
                // SyncReceipt:导入是百工侧同步复制落账(源文件 sha256 前 12 hex
                // 兜底令牌 manager.go:368-376,版本目录出现新条目即可回读),
                // 不是投递消息——不许退化到默认档 Unprovable 反过来说"无法确认"。
                proof_class: ProofClass::SyncReceipt,
                // scope=Module(2026-12-06 与 airsnip 同批改口,理由同档:版本是导入的**产出**
                // 不是宾语,挂 Version 时"百工什么都没装"这一档没有行可点,而那正是导入的唯一用处)。
                // 运行中拒绝仍是硬前置(hanxi service.go:328-331「Rufus 正在运行,请先退出再导入」,
                // external 态同拒)——那条在 importctl 的守卫里,不靠作用面表达。
                scope: bg_artifact::spec::ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    ("absent".into(), "收纳本机已有的 Rufus 便携 exe 或所在目录(源旁 rufus.ini 若在场,便携配置一并迁入)".into()),
                    ("stopped".into(), "收纳本机已有的 Rufus 便携 exe(官方形制:rufus.exe / rufus-版本p.exe;非 x64 架构变体与 .sig 拒收)".into()),
                    ("running".into(), "Rufus 正在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝必然失败)".into()),
                    ("external".into(), "检测到外部 Rufus 实例在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝会当场失败)".into()),
                ],
            },
            // 「打开位置」钮(rufus.ts:10-12 注「「打开位置」钮依赖已装版本清单」+
            // :69-72 runOpenDir;service.go:361-380 OpenDir 只收目录)与
            // 上游仓库页(rufus.ts:148-152 extras.repo;service.go:505-529;
            // remote.go:36 RepoURL)。引擎 handler 都在(bootstrap.rs:580 open_dir、
            // :641 open_repo),默认 Wired;字段带摆位由 host_view::BAND_SLOTS 单源决定。
            ToolAction {
                id: "open_dir".into(),
                label: "打开位置".into(),
                // Unprovable:explorer 拉起不回话(字段注纪律「打开目录/打开网页=无法
                // 确认」;引擎话术逐字「已请求打开…(无法确认窗口出现)」;airsnip 同钮同档)。
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            ToolAction {
                id: "open_repo".into(),
                label: "打开上游仓库".into(), // airsnip 同词(hanxi rufus.ts 无钮面字面量)
                // Unprovable:默认浏览器拉起同样不回话(airsnip spec.rs:272-276 同律)。
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // 不提供 create_shortcut:hanxi rufus **没有** CreateDesktopShortcut RPC
            // (service.go 全文 grep 零命中;rufus.ts:7 注「桌面快捷方式等缺项由
            // ManagedExtrasCard 自动缺席」)——声明它=假入口。
            // 不提供 set_active/uninstall 的行级声明:类型化入口已覆盖
            // (pump.rs:1131-1141 install/uninstall/refresh 折叠 + tree 的
            // active 指针链),airsnip 之外不再第二份名单。
        ],
        // 有主窗口且是唯一交互面:module.go:6-9「启动盘制作的全部操作在上游 Rufus
        // 自有界面完成(纯托管决策)」;窗在 = 进程在(对话框应用关窗即退,
        // prober.go:26-29)。唤窗走 PID 直唤(process.messenger=None)。
        has_main_window: true,
        // 无 stdout 面:hanxi 全仓 StdoutPipe 只有 frpc/piik 两家(bg-artifact
        // spec.rs has_stdout_log 字段注实证清单),rufus/instance 零命中;
        // GUI 子系统进程,日志区渲染即空壳。
        has_stdout_log: false,
        // 无独立配置目录:便携模式设置恒落 exe 同目录 rufus.ini(instance/config.go:8-11),
        // 它随版本目录走、由「打开位置」直达,不存在 %APPDATA% 型第二入口——
        // 空串=配置目录卡不渲染(字段注纪律:「不得拿空串去 explorer 撞运气」)。
        config_dir: String::new(),
        // remote.go:36 RepoURL() = "https://github.com/pbatard/rufus";
        // 2026-12-06 实测 api.github.com/repos/pbatard/rufus → HTTP 200。
        repo_url: "https://github.com/pbatard/rufus".into(),
        // 空 = 无快捷方式入口(动作注已证 hanxi 无该 RPC)。
        shortcut_name: String::new(),
        // ── 落位/卸载通道 ──
        install_channel: InstallChannel::InstallerLaunch(InstallerLaunch {
            // 已装真相 = 版本目录锚点:hanxi ListInstalled 按目录扫描 + exe 非空
            // 普通文件判定(version/manager.go:97-116),ResolveExe 同款 stat
            // (:301-311);bg 侧 install_bare_exe 写的正是目录账本
            // (bootstrap.rs:2500-2518 注「裸 EXE 形态要靠 layout.anchor 认
            // "这一版可用"」)。douzy 的 Unknowable 是"从没接管安装"的实情,
            // rufus 不适用——百工从下载落位起全程接管。
            proof: InstalledProof::DirAnchor,
            // 有进程托管面:JobObject 绑定的自有实例启停(instance/prober.go:14-16
            // 「KILL_ON_JOB_CLOSE…杜绝孤儿驻留」),hosts_process 恒真。
            hosts_process: true,
            // 安装期**不**要 UAC:下载+复制到托管目录不碰系统(instance 的提权
            // 要求是运行期 exe 清单,prober.go:30-32;hanxi 托管安装链无 runas/UAC 面)。
            // 这条必须 false,两个方向都有实据:① 装配根对 requires_elevation=true 的
            // 通道直接拒装「百工不代跑提权安装——未接线」(bootstrap.rs:2279-2284);
            // ② 运行期提权与安装期提权是两条轴,前者归 Quirks::ELEVATE
            // (bg-artifact spec.rs PortableZip 字段注同口径),不许混登。
            requires_elevation: false,
            // 删版本目录即净:设置走 ini 随目录整体卸载(instance/config.go:19
            // 「设置零注册表污染,随版本目录整体卸载」),无注册表/快捷方式/自启项
            // 残留(播种 ini 在场时上游不写注册表;外部实例的注册表设置百工从不碰,
            // config.go:34「只对托管实例的版本隔离目录生效」)。
            residue: Residue::DirOnly,
            // 交还/落位前最低断言 = PE MZ 魔数:version/downloader.go:44-52
            // verifyPEMagic「单文件 exe 无 zip 布局可自检,PE 魔数是"落地文件确实是
            // 可执行体而非 HTML 错误页/截断残片"的最低防线」;下载链的官方摘要+
            // 字节数双核在 bg-artifact/fetch 层已强制,此处不重复声明。
            require_pe_magic: true,
            // 向导参数空:本家没有"拉向导让用户手点"的形态(它是被 JobObject
            // 托管的 GUI 进程);留空 = 原样。
            launch_args: String::new(),
        }),
        // **不做空闲退出**:service.go:39-40「Rufus 是"用完即关窗"的对话框应用,
        // 无驻留形态,进程生命周期与窗口天然同生共死,空闲退出语义不成立」。
        // 与"常驻工具不退闲"(flclash/piik)理由不同但取值同档:这里不是
        // "别误杀在线状态",是"根本没有'闲'这个可观测态"。
        idle_policy: IdlePolicy::Never,
        // Never 档不巡检,本位无意义;false = 不自创"窗关即闲退"的判据
        // (hanxi 的 IsMainWindowOpen 只做"进程在但窗不见"的边缘提示,
        // instance.go:240-247,不是空闲豁免输入)。
        idle_requires_window_closed: false,
        // 无功能下限闸:hanxi 无 minHostedVersion(版本筛选全靠 tag 形制闸
        // remote.go:46-49 与资产/摘要闸 :185-196)。上游**摘要覆盖缺口**
        // (2026-12-06 实测:digest 只覆盖 v4.8~v4.16 共 9 版,更早 tag 无
        // digest 字段)在 hanxi 侧是"不入列表"硬闸,百工引擎侧的既有裁决是
        // "降级展示不剔除"(bg_artifact::releaseinfo::DigestGrade;先例判据
        // crates/bg-modules/tests/flclash_spec.rs::digest_missing_downgrades_not_drops)
        // ——不在这里拿 min_version 冒充摘要闸:那是功能断层语义,时间快照当
        // 下限会误伤后续被补摘要的历史版。缺口本身列入汇报待引擎定夺。
        min_version: None,
        // 进雷达:hanxi rufus 实现了 extapi.UpdateChecker(module.go:101-106 直调
        // version.Manager.CheckUpdate;check_update.go:23-26 预发布不参与判定)。
        radar_opt_out: false,
        // 托管实例与上游外部副本**不共享数据**:便携 ini 让托管实例设置锚定自己
        // 的版本目录(instance/config.go:8-11、:34「外部实例的配置从不触碰」);
        // 无 ini 的外部实例读写注册表,百工从不读写它。报 true 等于许诺
        // "托管侧改写会传导到外面那个副本"——恰是 hanxi 明令禁止的越界。
        data_dir_shared_with_upstream: false,
        // 卸载确认框附注:逐字取 hanxi rufus.ts:48-49 实证的后果说明——
        // 「该版本隔离目录将被删除(其中的 rufus.ini 便携设置一并移除),不可恢复」。
        // 与 residue=DirOnly 配套:ini 随目录走,这句是它唯一的残留语义出口。
        uninstall_advisory:
            "该版本隔离目录将被删除(其中的 rufus.ini 便携设置一并移除),不可恢复".into(),
        // 退出告示(在跑档必须先说的那句):instance.go:172-174「⚠ 若此刻正在写盘,
        // 强杀会产出半成品盘」+ 前端常态警示条 rufus.ts:100-101「正在写入 U 盘时
        // 切勿点「退出」…中途终止会产出半成品启动盘」。WM_CLOSE 的正常路径是用户在
        // 上游窗内自确认(写盘中会弹确认框挂住消息循环),宽限耗尽才落强杀——
        // 这句不说,就是让用户在知情前毁一张盘。
        quit_advisory:
            "若 Rufus 正在写入 U 盘,退出会中断写入并产出半成品启动盘;请先到其窗口内完成或取消写入任务再退".into(),
    }
});

pub(crate) const ENTRY: crate::registry::CatalogEntry = crate::registry::CatalogEntry {
    id: "rufus",
    name_cn: "Rufus 启动盘", // hanxi module.go:59 Nav Title
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:英文原名/拼音/用途词(frpc「内网穿透」同族口径;首词恒为 id 本身)
    aliases: &["rufus", "usb", "qdongpan", "启动盘", "u盘"],
    hidden: false,
    // 组归属双证:hanxi catalog.go:478 Category:"system" +
    // frontend/src/constants/navigation.ts:207 rufus: 'system' + module.go:59 Nav
    // Group: GroupSystem,三处同词。
    category: "system",
    // D32 裁剪口径(registry.rs:26-38):catalog.go:477 原句取到首个「：」为止,
    // 尾部括号附注丢弃 → 「托管 USB 启动盘制作工具 Rufus」。
    description: "托管 USB 启动盘制作工具 Rufus",
};
