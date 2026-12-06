//! mangodisk:存储分析/清理及系统工具 MangoDisk 的 Spec 声明面(D52 批 B)。
//! 一手来源:`hanxi/internal/modules/mangodisk/`(module.go / service.go / store.go /
//! version/{remote,manager,downloader,check_update}.go / instance/{instance,messenger,
//! prober,probe_windows,close_windows}.go),逐字段配 `文件:行` 出处。
//! 上游 GitHub API 2026-12-06 实测取证(`api.github.com/repos/harry0703/MangoDisk/
//! releases?per_page=100` → **28 个 release 全量单页**;取证 JSON 落 OS 临时目录,
//! 仓库内零残留;按任务书**没有下载任何包文件**):
//! - **交付形态 = 裸 EXE,没有任何 .zip**(28 个 release 的全部资产扫零命中)——
//!   每个 ≥v1.0.4 的 release 各携 `MangoDisk-<X.Y.Z>-windows-portable.exe` 单文件
//!   便携版、`MangoDisk-<X.Y.Z>-windows.exe` 安装版、`MangoDisk-<X.Y.Z>-windows-cli.exe`
//!   命令行版三枚 Windows 资产(v1.2.0 起再加 linux/macos 各形;v1.0.0~v1.0.3 无便携);
//! - **installer 与 portable 是不同二进制**(v2.1.2 实测:portable 55,433,608 B /
//!   sha256 7e96…bb63,installer 16,496,832 B / c922…08ff,cli 12,141,448 B / 3adc…3fa5)
//!   ——与 rufus 的"两形态同哈希"相反,挑错包就是装错程序,glob 必须收死 `-windows-portable.exe` 尾;
//! - **摘要全覆盖**:28/28 release 的全部资产都带 `digest` 字段(`sha256:<64hex>` 形制),
//!   无一枚缺失(实测 `select(.digest==null or .digest=="")` 计数 0);
//! - tag 全部命中 `^v\d+\.\d+\.\d+$`,prerelease/draft 实测均为 0。
//!
//! 与草案 docs/refactor/spec-draft-c.md §mangodisk 的**实证差异**两条,均以一手为准:
//!
//! ① 草案 radar 写 `stable_plus_pre`,hanxi 实证是「列表保留 IsPre 标记(remote.go:165)
//!   但更新判定只看 stable」(check_update.go:36-40 首个非 pre 条目)——百工
//!   `update.radar` 的消费面正是雷达选版(bg-app/radar.rs:75 `allow_pre`),填
//!   StablePlusPre 会让预发布点亮"可用更新",与 hanxi 语义相反,故取 StableOnly;
//! ② 草案数据目录写 `%APPDATA%`,hanxi 卸载确认框原文点名的是
//!   `%LOCALAPPDATA%\app.mangodisk.desktop`(frontend/src/adapters/mangodisk.ts:63)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, InstallChannel, InstalledProof, InstallerLaunch, Layout,
    Messenger, ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Source, Spec, ToolAction,
    UpdateRule,
};

use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
        id: "mangodisk",
        // 展示名照 hanxi 模块清单:catalog.go:272 `Name` 与 module.go:40 Nav `Title`
        // 同词 "MangoDisk"(Nav Title 无中文修饰,不替他词)。
        name_cn: "MangoDisk",
        // ── 来源 ──
        // version/remote.go:23-24 repoOwner="harry0703"/repoName="MangoDisk";
        // hanxi 侧 API 取 per_page=60(remote.go:25),百工引擎 fetch 统一 per_page=100,
        // 2026-12-06 实测全量 28 个 release,单页即全,无降页差。
        source: Source::Github {
            owner: "harry0703".into(),
            name: "MangoDisk".into(),
        },
        // ── 资产形制 ──
        // 裸 EXE 交付(无 zip 可解):hanxi findPortableAsset 是 **lower 全等**匹配
        // `MangoDisk-<ver>-windows-portable.exe`(ver 剥 v,remote.go:107-115),百工侧
        // 转 glob。尾缀 `-windows-portable.exe` 天然排除实测在场的全部干扰形:
        // `-windows.exe`(安装版,不同二进制!)、`-windows-cli.exe`(命令行版)、
        // `.AppImage/.deb/.dmg/.tar.gz`(非 .exe 尾)。InstallerOnly 变体名说的是
        // "资产即裸 exe、无容器可拆",执行语义由 install_channel 定(rufus 同族)。
        asset: AssetRule::InstallerOnly {
            pattern: "MangoDisk-*-windows-portable.exe".into(),
        },
        // ── 布局锚点 ──
        layout: Layout {
            // 版本目录 `mangodisk_<X.Y.Z>`:version/manager.go:28 treeEntryName="mangodisk"
            // + :26-27 注「<root>/mangodisk_<version>,与历史布局 mangodisk_1.0.7 一致
            // ——落位令牌为剥 v 后的 x.y.z」。bg 侧 installed_dir_name = tree_prefix + 版本(去 v)。
            tree_prefix: "mangodisk_".into(),
            // 锚点 = 落盘定名(与版本无关):manager.go:24 `exeName =
            // "MangoDisk-windows-portable.exe"`「ResolveExe 确定性寻径」。上游资产名逐版
            // 改名、落盘名恒定,靠的正是 2026-12-06 落地的裸 EXE 定名通路
            // (bg-app/tests/bare_exe_naming.rs);硬约束:**anchor 与 process.exe 同名**
            // (锚点即 exe 时同值,spec.rs ProcessRule::exe 字段注),且交付资产扩展名与
            // 定名同族(pattern 尾 .exe == anchor 尾 .exe)。
            anchor: "MangoDisk-windows-portable.exe".into(),
            // 单 exe 无解包树,无兜底锚(manager.go:310 导入链同样归一定名复制)。
            fallback: None,
            // 必含件只有锚点 exe 本身,不再叠第二名单。
            required: Vec::new(),
            // 无壳可剥,锚点恒在版本目录根;判据与 true 等价,取默认不额外收紧(rufus 同律)。
            anchor_at_root: false,
        },
        // ── 进程规则 ──
        process: ProcessRule {
            // 与 layout.anchor 同名(定名通路的硬约束,见上注;不同名=装配根拒装)。
            exe: "MangoDisk-windows-portable.exe".into(),
            // 无参拉起是唯一启动语义:instance/instance.go:105-107 注「MangoDisk GUI
            // 无公开控制 CLI,唯一启动语义即"无参拉起 → 主窗口显示"」;上游虽发布
            // windows-cli.exe,hanxi 全包零消费(grep 零命中),纯托管 GUI。
            args: vec![],
            // env 零注入:hanxi mangodisk 全包无 cmd.Env/Supervisor 注入(instance/ 全文
            // grep 零命中;注入实证在 piik/recordly 等别家)。
            env: Vec::new(),
            // 主窗口不按类名寻窗:Tauri 主窗类名非公开契约;`app.mangodisk.desktop-sic`
            // 是**隐藏信号窗**的类名(probe_windows.go:15),只用于 PID 归属探测
            // (见 instance.probe.contract 方言判据),不是可唤主窗——拿它填 window_class
            // 会把探测件冒充成交互件。
            window_class: None,
            window_title_like: None,
            // 单实例权威信号 = Tauri 单实例插件的固定命名互斥体:
            // probe_windows.go:14 `mutexName = "app.mangodisk.desktop-sim"`,IsRunning 以
            // SYNCHRONIZE 只开不合(:35)。注意名称**无 `Global\` 前缀**,是会话级域
            // (与 rufus 的 Global\Rufus 不同族),跨会话不算全局权威——判据如实留在
            // quirks 注与本行。
            mutex: Some("app.mangodisk.desktop-sim".into()),
            // 唤窗信使 = "第二实例即信使":instance/messenger.go:8-12 spawnMessenger
            // (无参拉起第二实例,tauri-plugin-single-instance 捕获后回调 show+focus 主窗;
            // Start 后立即 Release、刻意不 Wait 不进 Job)。MangoDisk 主窗可被用户
            // "关闭即隐藏"驻留托盘(instance.go:27-30 宽限设计的前提),届时无可见窗可
            // 直唤,信使是 hanxi 实证的唯一可靠唤窗通道(messenger.go:10 原文「这就是
            // "打开窗口"的可靠实现」)。
            messenger: Some(Messenger::SecondInstance),
            // 不改道:Tauri 数据目录恒在 %LOCALAPPDATA%\app.mangodisk.desktop
            // (adapters/mangodisk.ts:63 实证),托管实例与外部副本读写同一份、百工不干预
            // (spec-draft-c.md 数据三谱系「用户目录共享不干预」名单点名 mangodisk)。
            data_relocate: None,
            // 宽限 None = 吃引擎默认 2s:hanxi closeGracePeriod 恰为 2s
            // (instance/instance.go:29「WM_CLOSE 只藏窗不退进程」的驻留托盘覆盖档),
            // 与家族基准档(rufus)同值,不自钉第二常数。
            grace_ms: None,
            // 就绪判据留 None = 现形状装不下,**不是没有就绪面**:hanxi 冷启动等的是
            // 「互斥体在场 ∧ 信号窗 PID 可取」双条件(probe_windows.go:52-68 WaitForReady;
            // service.go:29 readyTimeout=20s 消费点 :414)。ReadyProbe 只有进程名+端口两因子
            // (bg-artifact spec.rs ReadyProbe 结构),装不下"句柄/窗口在场"——判据由
            // bg-process 从 process.mutex 推导(airsnip/rufus 同判据)。
            ready_probe: None,
            // WM_CLOSE 是唯一优雅通道:instance/instance.go:94-100 QuitHook 经信号窗
            // PID postCloseByPID(close_windows.go:20-31 向该 PID 全部顶层窗投 WM_CLOSE),
            // 宽限耗尽 JobObject 强杀兜底;MangoDisk 无进程内 CLI(prober.go 头注)。
            quit_signal: bg_artifact::spec::QuitSignal::WindowClose,
            // 无监督协程收口需求(settle 位为 piik 的 stdin 波预留)。
            settle_timeout_ms: None,
            // 「随百工退出」开关实证齐备:service.go:411 Detached: !GetFollowOnExit()、
            // store.go:22-23 followOnExit 默认 false=独立运行(Hanxi 退出不连带)。
            // 默认脱管是机主可见的产品事实,false 等于抹掉(airsnip/flclash/rufus 同族先例)。
            detached_ok: true,
            // 空集 = 刻意不干预窗口:instance.go:110-111「刻意不设置 HideWindow 等窗口
            // 干预:MangoDisk 是 GUI 子系统程序…保留其原版行为(零 fork 承诺)」
            // (messenger.go:20-22 同文)。
            spawn_flags: bg_artifact::spec::SpawnFlags::empty(),
        },
        // ── 更新规则 ──
        update: UpdateRule {
            // StableOnly:hanxi CheckUpdate 只认 stable——check_update.go:36-40 取列表首个
            // `!r.IsPre` 条目,头注原文「预发布通道(IsPre)不参与更新判定:beta 追新不该
            // 给用户普遍点亮信号」。列表**保留** IsPre 标记供版本表展示(remote.go:165),
            // 那是数据面不是雷达轴;草案 :213 的 stable_plus_pre 系误读(头注差异①)。
            // 2026-12-06 实测现行为零 pre,draft 期该位取什么都不改行为,按语义取真值。
            radar: RadarPolicy::StableOnly,
            // 噪声为空:tag 原文带 v,显示规范 vX.Y.Z;资产名版本段不带 v,由 pick 的
            // trim 对齐(bg-artifact spec.rs:160 注),无 "-win64" 型后缀要剥。
            strip_suffixes: vec![],
        },
        // ── 怪癖位 ──
        // SINGLE_INSTANCE_GLOBAL:固定命名互斥体是单实例权威(probe_windows.go:13-14、33-40;
        // prober.go:22-27 external/自有按信号窗 PID 归属)。**如实注**:名称无 Global\
        // 前缀,是会话级域,与 rufus 的全局命名不同;取本位说的是"固定名锁、跨副本互斥"
        // 这一族语义(flclash 的文件锁域同档先例),百工消费面今天只看 spec.mutex 单源。
        // EXTERNAL_INSTANCES:外部实例是产品事实——service.go:73-95 activate 起 5s 轮询
        // (watchInterval service.go:30)RefreshExternal;OpenWindow external 分档唤窗
        // (:391-396);Quit 对 external 不越权强杀(:432-434);前端横幅「检测到安装版、
        // portable 或其他版本的外部实例」(mangodisk.ts:116-117)。
        // **无 ELEVATE**:hanxi mangodisk 全包提权面零命中(2026-12-06 实测
        // `grep -rn -i 'elevat|admin|runas|UAC|提权|管理员' internal/modules/mangodisk/`
        // 零输出)——扫描/清理在普通权限下由上游窗口完成,与 rufus 的
        // requireAdministrator manifest 不是一族。这条同时豁免了本家的"提权指引"话术:
        // 与提权无关的动作不许被装配根现状误伤(任务书引擎事实 3)。
        // 无 DATA_RELOCATE(见 data_relocate 注)、无 HIDDEN_DEFAULT(catalog.go:271-280
        // 在册页默认可见)、无 NO_KILL_ON_EXIT(JobObject KILL_ON_JOB_CLOSE 恒在,
        // instance.go:17-19 包注「杜绝孤儿驻留」,联动开关只切 DetachFromJob)。
        quirks: Quirks::SINGLE_INSTANCE_GLOBAL.union(Quirks::EXTERNAL_INSTANCES),
        // ── 动作面 ──
        // **红线:没有也不许有"扫描/清理/删除"类动作**。存储分析与清理是上游 GUI 的
        // 业务(module.go:2 包注「磁盘扫描、清理、卸载和系统设置均在上游窗口内完成」、
        // service.go:33 同文),hanxi 服务面逐方法核对(service.go:99-570 全清单)零
        // scan/clean/delete 型 RPC;百工侧更不代跑全盘枚举、不代删任何文件
        // (与 rufus 不碰用户磁盘同一条红线)。动作表只投影 hanxi 实证动词;
        // 清理后果的 ProofClass 纪律见方言 scan.cleanup.policy。
        actions: vec![
            // 打开窗口 = 模块第一动词:module.go:57-63 托盘「启动 MangoDisk」与页面主钮
            // 复用同一 OpenWindow 入口(mangodisk.ts:98 label 两态「打开窗口/启动 MangoDisk」
            // 去 emoji 口径同 rufus)。
            ToolAction {
                id: "open_window".into(),
                label: "打开窗口".into(),
                // 成败对账 = 主窗真在场:running/external 档 hanxi 投递信使后不假称成功
                // ——信使回调是"无条件 show+focus"(messenger.go:10),窗在场是可回读
                // 外部事实;cold start 档 WaitReady 双条件成立后主窗必显(service.go:374
                // 注「校验完整性后冷启动并等待就绪」)。与 openidea 同形同档。
                proof_class: ProofClass::WindowAppears,
                // served 不写 = Wired:唤窗/启动走引擎 HostedCommand 通用面(rufus 同判)。
                title_for: vec![
                    // service.go:386 原话术
                    ("starting".into(), "MangoDisk 正在启动中,请稍候".into()),
                    (
                        "running".into(),
                        // service.go:400 回执原话;唤窗通道如实点名(信使插件 show+focus,
                        // 主窗若被"关闭即隐藏"收进托盘,百工等的是它重新可见)。
                        "唤起 MangoDisk 窗口(上游单实例插件令主窗显示并置前)".into(),
                    ),
                    (
                        "external".into(),
                        // service.go:395 回执原话 + mangodisk.ts:116 外部实例形制清单
                        // (安装版/portable/原名版皆可能)。
                        "唤起外部运行中的 MangoDisk 窗口(可能是你自己启动的安装版或其他副本)".into(),
                    ),
                    (
                        "stopped".into(),
                        // service.go:416 就绪超时话术的前置事实:WebView2 依赖与程序完整性
                        // 是冷启动成败的两道闸,先说在钮上。
                        "启动 MangoDisk 并显示主窗口(就绪判据=单实例互斥体与信号窗口双在场,需系统装有 WebView2 Runtime)".into(),
                    ),
                ],
                ..Default::default()
            },
            // ── 结束外部实例(D23 声明位;三条资格判据逐条核对)──
            // 1. EXTERNAL_INSTANCES 已置 ⇒ external 态真会出现(service.go:73-95 轮询);
            // 2. process.exe = "MangoDisk-windows-portable.exe" ⇒ 候选 pid 有坐标
            //    (bg-process::guard 按 exe.file_name 枚举;hanxi 侧外部甄别走信号窗 PID,
            //    安装版外部实例进程名是 MangoDisk.exe——族匹配缺口见方言 process.family,
            //    不改变"该有这颗钮"的资格);
            // 3. has_main_window=true ⇒ 优雅通道有处可投(话术"先礼后兵"是真话;
            //    close_windows.go:20-31 按 PID 投 WM_CLOSE 是 hanxi 实证动作)。
            ToolAction {
                id: "terminate_external".into(),
                label: "结束外部实例".into(),
                proof_class: ProofClass::SyncReceipt,
                // Wired 判据同 rufus:动词路由不看模块(bootstrap::hosted_action 的
                // terminate_flow 分支),泵按 external+pid 出钮。
                served: ActionSupport::Wired,
                title_for: vec![
                    (
                        "external".into(),
                        // 骨架逐字取 rufus/openidea 同词(terminate_action.rs 闸的必含件
                        // 都在);本家实情替换只有一处:风险面是"清理/删除半途被打断"
                        // (module.go:2 的清理业务 + closeWindows 强杀兜底),不是 Rufus 的写盘。
                        "结束你自己启动的 MangoDisk 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID),默认先请它自行退出、宽限耗尽才强杀;若它正在扫描或执行清理删除,强杀会打断进行中的操作,确认框会一并提示。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                    ),
                    ("running".into(), "这是百工自己启动的 MangoDisk 实例,请用「退出」;这颗钮只针对你自己启动的外部实例".into()),
                    ("starting".into(), "百工自己的 MangoDisk 实例正在启动;这颗钮只针对你自己启动的外部实例".into()),
                    ("quitting".into(), "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into()),
                    ("stopped".into(), "现在没检测到 MangoDisk 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into()),
                    ("absent".into(), "这一页报的是未安装,没探测到 MangoDisk 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into()),
                    ("unconfirmed".into(), "MangoDisk 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into()),
                    ("failed".into(), "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into()),
                ],
                ..Default::default()
            },
            // 导入本机 EXE:hanxi 一等动词(service.go:323-341 ImportLocal;前端入口
            // mangodisk.ts:73-80,提示原文「请输入本地 MangoDisk EXE 完整路径。Hanxi
            // 只导入该 EXE,不搬运用户数据」)。
            // **served = Wired**(任务书引擎事实 2):导入本机副本链已落地
            // (`bg_app::importctl`,dispatch 臂在 bootstrap::hosted_action 的 "import_local";
            // 离线闸 bg-app/tests/import_local.rs)。
            // **scope = Module**(同事实 2):版本是导入的**产出**不是宾语,挂 Version 会被
            // requires_version 先拒、钮下发了也点不通;百工侧拿不到 PE FileVersion 时落
            // `imported-<sha256 前 12 hex>`(importctl.rs:531;tree.rs::is_imported_token 已认)。
            // **与 hanxi 的一处实证差异如实注出**:hanxi 无兜底令牌——FileVersion 不是
            // x.y.z 形直接拒(manager.go:324-326 plainVersionRe),百工引擎链则哈希兜底;
            // 声明面从引擎实情,不造第二种兜底名。
            ToolAction {
                id: "import_local".into(),
                label: "导入本地 EXE".into(), // mangodisk.ts:75 prompt title 去 emoji
                // SyncReceipt:导入是百工侧同步复制落账(版本目录出现新条目即可回读),
                // hanxi 同款同步回执(service.go:323 返回 (VersionInfo, error),运行中直接
                // 以 error 回绝 :329-331)。回执可回读就不许写"无法确认送达"。
                proof_class: ProofClass::SyncReceipt,
                scope: ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    ("absent".into(), "收纳本机已有的 MangoDisk 便携 EXE(官方形制:MangoDisk-<版本>-windows-portable.exe;只收纳程序本体,不搬运用户数据)".into()),
                    ("stopped".into(), "收纳本机已有的 MangoDisk 便携 EXE(非 x64 架构、ProductName 非 MangoDisk 与安装版形态拒收;版本号取其 PE FileVersion)".into()),
                    ("running".into(), "MangoDisk 正在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝必然失败)".into()),
                    ("external".into(), "检测到外部 MangoDisk 实例在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝会当场失败)".into()),
                ],
            },
            // 「打开位置」钮(mangodisk.ts:83-86 runOpenDir → service.go:344-360 OpenDir,
            // 只收版本目录)与上游仓库页(module.go:19 RepoURL remote.go:41;
            // service.go:556-570 OpenRepository)。引擎 handler 都在(bootstrap.rs:580
            // open_dir、:641 open_repo),默认 Wired;摆位单源 host_view::BAND_SLOTS。
            ToolAction {
                id: "open_dir".into(),
                label: "打开位置".into(),
                // Unprovable:explorer 拉起不回话(rufus/airsnip 同钮同档)。
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            ToolAction {
                id: "open_repo".into(),
                label: "打开上游仓库".into(),
                // Unprovable:默认浏览器拉起同样不回话。
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // create_shortcut **不进动作表**:hanxi 有该 RPC(service.go:534-547
            // CreateDesktopShortcut("MangoDisk",…)),由顶层字段 shortcut_name 承担入口
            // (airsnip/bcu/flclash/openidea 同律;双份入口=事故,flclash spec.rs:159 注)。
            // open_config_dir 不进表:config_dir 空串(见该字段注),能力字段不许重复表达。
            // set_active/uninstall 不另行声明:引擎通用面已覆盖(rufus 同律)。
        ],
        // 有主窗口且是唯一交互面:全部磁盘业务在上游窗内完成(module.go:2);
        // 唤窗通道=信使(process.messenger=SecondInstance,上游插件回调 show+focus)。
        has_main_window: true,
        // 无 stdout 面:GUI 子系统进程,hanxi 全仓 StdoutPipe 只有 frpc/piik 两家,
        // mangodisk/instance 零命中;日志区渲染即空壳。
        has_stdout_log: false,
        // 空串 = 不渲染配置目录卡。两个独立成立的理据:
        // ① hanxi 侧没有"打开配置目录"的 RPC(service.go:99-570 全清单只有 OpenDir 收
        //   **版本目录**,mangodisk.ts 无 config 入口);
        // ② Tauri 数据目录在 %LOCALAPPDATA%\app.mangodisk.desktop(mangodisk.ts:63),而
        //   装配根展开器只认 %APPDATA%/%DATA_ROOT% 两记号,未知记号返回 Null
        //   (host_view.rs:534-564)——拿展不开的记号冒充门牌=假入口。
        // 目录事实本身不丢:data_dir_shared_with_upstream 与 uninstall_advisory 都在说它。
        config_dir: String::new(),
        // remote.go:41 RepoURL() = "https://github.com/harry0703/MangoDisk";
        // 2026-12-06 实测 api.github.com/repos/harry0703/MangoDisk/releases → HTTP 200。
        repo_url: "https://github.com/harry0703/MangoDisk".into(),
        // service.go:544 调用点字面量 `CreateDesktopShortcut("MangoDisk", exe, …)`
        // (同名覆盖;目标=当前使用版本的落位 exe,resolveActiveVersion :469-495)。
        shortcut_name: "MangoDisk".into(),
        // ── 落位/卸载通道 ──
        install_channel: InstallChannel::InstallerLaunch(InstallerLaunch {
            // 已装真相 = 版本目录锚点在场:hanxi ListInstalled 按目录扫描 + exe 非空
            // 普通文件判定(manager.go:100-116 + inspect :366-372 stat 判空),ResolveExe
            // 同款(:300-306);百工 install_bare_exe 写的正是该账本(rufus 同族)。
            proof: InstalledProof::DirAnchor,
            // 有进程托管面:JobObject 绑定的自有实例启停,WebView2 子树归 Job
            // (instance/instance.go:17-19 包注),hosts_process 恒真。
            hosts_process: true,
            // 安装期**不**要 UAC:下载+复制到托管目录不碰系统;hanxi 全包零提权面
            // (quirks 注的 grep 实测)⇒ 运行期同样不要求管理员,这条轴上本家两头都空。
            // (装配根对 requires_elevation=true 直接拒装「百工不代跑提权安装」,
            // bootstrap.rs:2279-2284;本家不需要走这条路。)
            requires_elevation: false,
            // 删版本目录即净、工具数据一律不动:uninstall 确认框原文「仅删除 Hanxi
            // 版本目录,不会删除 %LOCALAPPDATA%\app.mangodisk.desktop 中的数据」
            // (mangodisk.ts:63);除 exe 外目录里只有账本(manager.go:31-35
            // meta.module.json + 内核 meta.json),无注册表/自启残留面。
            residue: Residue::DirOnly,
            // 交还/落位前最低断言 = PE 魔数:hanxi 实际做得更深——PE 身份三连
            // (debug/pe machine=AMD64 + ProductName=MangoDisk + FileVersion 对版本,
            // manager.go:475-497),MZ 是引擎通路的下限档,深判据留在方言 install.integrity。
            require_pe_magic: true,
            // 向导参数空:本家没有"拉向导让用户手点"的形态(它是被 JobObject 托管的 GUI)。
            launch_args: String::new(),
        }),
        // **不做空闲退出**:hanxi mangodisk 无 shouldIdleQuit/空闲巡检(service.go/instance/
        // 全文 grep 零命中,实测 2026-12-06),取值即现状;且驻留托盘(instance.go:27-30)
        // 是用户设置决定的产品形态,百工侧"闲"没有判据可算。
        idle_policy: bg_artifact::spec::IdlePolicy::Never,
        // Never 档不巡检,本位无意义;false = 不自创判据(同 rufus)。
        idle_requires_window_closed: false,
        // 无功能下限闸:hanxi 无 minHostedVersion(version/ 全文 grep 零命中);低版本
        // 出局靠的是**资产闸**——v1.0.3 及更早没有 portable 资产,findPortableAsset 落空
        // 即不入列表(remote.go:156-158),2026-12-06 实测出局集 = {v1.0.0,v1.0.1,v1.0.2,
        // v1.0.3},恰好是四条无便携资产的 release。min_version 拿时间快照冒充资产闸会
        // 误伤未来被补资产的历史版(rufus 同律)。
        min_version: None,
        // 进雷达:hanxi 实现了 extapi.UpdateChecker(module.go:69-71 直调
        // version.Manager.CheckUpdate;stable-only 见 update.radar 注)。
        radar_opt_out: false,
        // 托管实例与上游外部副本**共享**数据:两者读同一份 %LOCALAPPDATA%\
        // app.mangodisk.desktop(Tauri identifier 恒 app.mangodisk.desktop,mutex/信号窗名
        // 同源 probe_windows.go:14-16;uninstall 话术点名该目录)。报 false 等于谎报
        // "百工只动自己那份"——接管/卸载告示必须由本位派生(字段注纪律)。
        data_dir_shared_with_upstream: true,
        // 卸载确认框附注:逐字取 hanxi mangodisk.ts:63 后果说明的口径,换主语百工——
        // 与 residue=DirOnly 配套:目录里只有 exe+账本,数据目录不动,这句是残留语义出口。
        uninstall_advisory:
            "该版本隔离目录将被删除(其中只有主程序 exe 与完整性账本文件),不会删除 %LOCALAPPDATA%\\app.mangodisk.desktop 中的数据,删除不可恢复".into(),
        // 退出告示(在跑档必须先说的那句):MangoDisk 的进行中业务是**扫描与清理/删除**
        // (module.go:2),宽限耗尽的 JobObject 强杀会把它拦腰打断;驻留托盘设置下
        // WM_CLOSE 只藏窗不退进程(instance.go:27-28),强杀兜底正是为这档设计的。
        // 这句不说,就是让用户在知情前打断自己的清理动作(rufus「半成品盘」同族纪律)。
        quit_advisory:
            "若 MangoDisk 正在扫描或执行清理删除,退出会打断进行中的操作并可能留下不完整状态;请先在其窗口内完成或取消再退。驻留托盘设置下「关闭」只藏窗,宽限耗尽后由百工兜底结束进程".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "mangodisk",
    name_cn: "MangoDisk", // hanxi catalog.go:272 与 module.go:40 Nav Title 同值
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:英文原名/中文用途词(任务书「存储分析、清理及系统工具」MODULES.md:62
    // 原词 + 上游业务面);首词恒为 id 本身(rufus/bcu 同族口径)。
    aliases: &["mangodisk", "存储分析", "磁盘清理", "cunchufenxi", "qingli"],
    hidden: false,
    // 组归属三证同词:hanxi catalog.go:275 `Category: "desktop"` +
    // frontend/src/constants/navigation.ts:213 `mangodisk: 'desktop'` +
    // module.go:40 Nav `Group: extapi.GroupDesktop` → 百工「桌面增强」组。
    category: "desktop",
    // D32 裁剪口径(registry.rs:26-38):catalog.go:273 原句取到首个「：」为止,
    // 「：」后是子功能列举,按口径丢弃(同 rufus/bcu 判例)→「MangoDisk 原版 GUI」。
    description: "MangoDisk 原版 GUI",
};
