//! bili23(Bili23 Downloader,B 站视频下载器)的声明面 —— 托管家族的**纯 GUI 下载器**档:
//! 有窗、有托盘、无 stdout 面、无提权,解析/下载/登录全部在上游自有窗口内完成。
//!
//! **实证基线(2026-12-07 重跑,`../hanxi/internal/modules/bili23/` 逐文件读 +
//! 上游 GitHub API 实测;数值单源在 `facts.rs`)**:
//! - **装法**:上游 GitHub Releases 便携 zip(官方 sha256)→ 解包 → 剥顶层
//!   `Bili23-Downloader/` 包装目录 → 整目录隔离落位 `versions/bili23/bili23_<tag>/`
//!   (hanxi `module.go:6-8` 决策原文 + `version/manager.go:22/256-264/351-403/492`);
//!   **不移植上游代码、不内嵌任何解析/下载功能**(同 ccswitch「切换供应商不内嵌」
//!   与 piclite「声明面零个图片操作动词」的先例口径);
//! - **资产形制与挑包纪律配对**:实测 22/22 条过闸行的资产名**都含版本段**
//!   (`facts::MEASURED_ASSET_NAME_HAS_VERSION`)⇒ 走 `AssetRule::PortableZip` 默认档
//!   (glob ∧ 版本必须在名里,单遍硬门**一位不松**);**裸名两档
//!   (`PortableZipBareName`/`NsisBareName`)对百家一律禁选** —— 那是给 piik/recordly
//!   那种"名字里根本没有版本段"的上游开的口子,拿过来用就是把防错版硬门拆给一个
//!   并不需要它的模块(2026-12-07 入库的两遍档纪律:第二遍只在**无通配符精确名**上走,
//!   带 `*` 的 pattern 不许兜底 —— 本家 pattern 带 `*`,连裸名档的允许面都不占);
//! - **不承诺永远能下**(机主口径,落进 `open_window` 话术与判据):下载能力归上游
//!   与 B 站风控,百工只装对版本、起停受控、状态如实。
//!
//! **拦路石(如实登记,不粉饰)**:
//! 1. **列表层的「资产形制」闸引擎没有**:hanxi 在列表层就用 `findPortableAsset`
//!    剔掉「tag 合规但没有便携 zip」的行(`version/remote.go:180-184`;实测 27 条,
//!    其中 13 条带 digest,`facts::MEASURED_ZIPLESS_WITH_DIGEST`)。百工引擎
//!    [`Spec::tag_glob`] + [`Spec::require_official_digest`] 两闸拦得住两段式旧 tag
//!    (`v*.*.*`)与无摘要行(v1.62.0 及更早、零资产的 v1.13.1),**拦不住那 13 条
//!    v1.63.0~v1.70.4**:它们会进版本表,点下载时 pick 按 ASSET_PATTERN 恒回
//!    「无匹配资产」(`bg-app/src/bootstrap.rs:1824-1834`)——拒语明确、不是假成功,
//!    但列表比 hanxi 多 13 行是今天的事实。修法归引擎(列表层加「spec.asset 形制
//!    必须命中」闸),登记在交付 R 条目,不由模块私自把 pattern 改成能匹配旧名行
//!    的松形制——那会把 win7 变体/installer 也放进挑包面。
//! 2. **优雅停「绝不强杀」表达不了**:hanxi 的 Quit 是三态如实上报
//!    (exited/hidden/windowUp,`instance/instance.go:207-260`),**任何阶段不做强杀
//!    兜底**(`module.go:14-18` 决策原文);百工通用停机 = WM_CLOSE 投递 + grace 3s +
//!    **Job 强杀兜底**(`bg-process::Guard::stop`),`QuitSignal` 没有"不兜底"档
//!    (`bg-artifact/src/spec.rs:486-525`)。填 WindowClose + grace 3000 是对
//!    hanxi 第一相([`facts::CLOSE_GRACE_MS`])的最大忠实表达,第二相
//!    (25s 收尾观察,`facts::CLEANUP_GRACE_MS`)与"强杀只由用户按「强制结束」触发"
//!    属未来波次的停机编排 —— **今天点通用「退出」拿到的可能是"宽限耗尽被强杀"**,
//!    回执话术不许掩盖这一条(写进 quit_advisory 与 terminate_external 话术)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, PortableZip, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, Residue,
    Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
        // ── 列表闸(§6.7 第 8/9 条)──
        // `v*.*.*`:近似 hanxi 的三段数字 tag 闸(`version/remote.go:49` plainSemverTag,
        // 允许 v2.00.7 前导零形)。glob 说不出"数字段",今天实测等价:21 条出局行里
        // 19 条两段旧版被本 glob 拦、2 条 -rc 被预发布旗拦(`fetch::list_verdict` 固定序
        // flag 在前),与 hanxi 集合一致;glob 表达不了的账(如未来的 `vx.y.z` 非数字段)
        // 登记在引擎注释「glob 表达不了的账如实登记」一侧,方言层要比它紧只能更紧不许更松。
        tag_glob: Some("v*.*.*".into()),
        // hanxi「无官方摘要不入列表」档(`version/remote.go:186-190`,2026-12-07 实测
        // 过闸 22/22 带 digest ⇒ 与现状零差,但档位必须按 hanxi 口径声明,同 recordly)。
        require_official_digest: true,
        id: facts::CATALOG_ID,
        // 展示名两证同值:catalog.go:44 `Name` / module.go:48 `Info().Name`
        // (Nav Title「Bili23 下载」module.go:59 是导航面另一档,不参与裁决)。
        name_cn: facts::CATALOG_NAME,
        source: Source::Github {
            owner: facts::REPO_OWNER.into(),
            name: facts::REPO_NAME.into(),
        },
        // **带版本段的便携 zip → 默认档单遍**(见头注配对纪律;裸名两档禁选)。
        asset: AssetRule::PortableZip {
            pattern: facts::ASSET_PATTERN.into(),
        },
        layout: Layout {
            // 版本目录 `bili23_<版本>`(hanxi `version/manager.go:26-28/492`;
            // 与 `bg-artifact::tree::installed_dir_name` 同一规则)。
            tree_prefix: facts::TREE_PREFIX.into(),
            // 锚点即主 exe(hanxi `version/manager.go:19`;ResolveExe 只有
            // `dir/Bili23.exe` 一条 `:300-303`,不存在第二锚点 ⇒ fallback None)。
            anchor: facts::EXE_NAME.into(),
            fallback: None,
            // **拒装必含件 = 锚点之外这两条**:引导脚本 + 主模块
            // (hanxi `version/manager.go:20-21` 常量 + `:263-264/:439-446` 三锚点
            // 自检原文「zip 布局无效:缺少 … 三锚点」;导入链同闸)。
            // 事故 #146 纪律:每一项都来自 hanxi 拒装代码实测,没有一项是从
            // "看着合理"反推的(script/ 与 runtime/ 整树在场由解包事务保证,不逐条钉)。
            required: vec![facts::BOOTSTRAP_NAME.into(), facts::SCRIPT_MAIN_REL.into()],
            // **锚点不在落位根,在单层包装目录内**:官方 zip 顶层是
            // `Bili23-Downloader/`(hanxi `version/manager.go:22` topDirName,
            // 收割实现 `:351-400`)。本位取 false = 允许"根或单层包装目录"两档定位,
            // 引擎的单层剥壳收割即 hanxi harvestPayloadRoot 的等价物;
            // **若错填 true,远程链从第一天起整包拒装**(flclash 那种"根上就平铺"
            // 的实证不适用本家)。
            anchor_at_root: false,
        },
        process: ProcessRule {
            exe: facts::EXE_NAME.into(),
            // **无参拉起是唯一启动语义**(hanxi `instance/instance.go:133-136`
            // `exec.Command(opts.Exe)`,`service.go:393-396` 同口径;工作目录锁 exe
            // 目录是上游引导脚本的相对路径前提,引擎 spawn 恒以落位根为 cwd)。
            args: facts::LAUNCH_ARGS.iter().map(|s| (*s).to_string()).collect(),
            // **零 env 注入**:hanxi 全包对 bili23 的启动 env 零增量(`instance/` 全
            // 目录 grep `Env` 唯一命中是结构体字段本身);**尤其没有凭据/cookie 相关
            // 变量**——登录在 Bili23 窗口内扫码完成,凭据面红线见 facts「凭据面」节。
            env: facts::LAUNCH_ENV
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            // 类名/标题**都不填**:Qt 动态注册窗口类(hanxi `instance/probe_windows.go:15-17`
            // 原注「窗口无固定类名」),填了就是给引擎一条不存在的寻窗路。
            window_class: facts::WINDOW_CLASS.map(str::to_string),
            window_title_like: None,
            // **互斥体在场**(hanxi `instance/probe_windows.go:11-17` GUID,实证自上游
            // src/main.py + Inno AppMutex 同源):external 分档与冷启动就绪都以它为事实
            // (`service.go:30` readyTimeout 30s = 等互斥体出现)。
            // 名字**不带 `Global\` 前缀**(上游 CreateMutexW 裸名,跨会话副本探不到)
            // ⇒ `Quirks::SINGLE_INSTANCE_GLOBAL` **不置位**(ccswitch 同判据先例)。
            mutex: Some(facts::MUTEX_NAME.into()),
            // **唤窗 = 上游 QLocalServer 单实例协议的"第二实例即信使"**(hanxi
            // `instance/prober.go:14-17`;`instance/instance.go:186-205`:二次无参拉起,
            // 上游回调唤醒主窗后自退,信使不 Wait、不进 Job)⇒ 声明 SecondInstance 档,
            // **执行面今天零消费点**(`bg-process/src/guard.rs:838` 只认 WinCommand)
            // ⇒ open_window served=Unwired(见动作表注)。
            messenger: Some(Messenger::SecondInstance),
            // **数据不改道**:纯托管立身之本 —— 配置/任务库恒在
            // `%APPDATA%\Bili23 Downloader\`,hanxi/百工都不碰
            // (hanxi `store.go:15-16` 原文「由上游管理,Hanxi 不碰」;对照 piik 的
            // RelocateVia::CliFlag 一家:本家**没有**官方改道开关,也没有可注入的 env)。
            data_relocate: None,
            // 3000ms = hanxi Quit 第一相宽限(`instance/instance.go:42` closeGracePeriod,
            // 档位谱点名 bili23 的那一行,`bg-artifact/src/spec.rs:296-306`)。
            // 第二相 25s 收尾观察与"绝不强杀"的差距登记在本文件头注拦路石 2。
            grace_ms: Some(facts::CLOSE_GRACE_MS),
            // **就绪判据本形状装不下**:hanxi 等的是**互斥体在场**(句柄因子,
            // `probe_windows.go:33-46` WaitForReady 100ms 轮询 + 末位复探),
            // `ReadyProbe` 只有"进程 ∧ 端口"两因子(字段注点名 openidea 同缺口)。
            // 留 None,判据由 `bg-process` 从 [`ProcessRule::mutex`] 推导;
            // 上限 30s(READY_TIMEOUT_MS)在方言 rpc 投影 `window.focus.policy` 里记账。
            ready_probe: None,
            // 家族基准档:WM_CLOSE 按自有 PID 投递(hanxi `instance/close_windows.go:24-42`
            // 逐字同形:可见+带标题+属主 pid 三条件,多窗全投)。**注意与 hanxi 的语义差**:
            // hanxi 投完只如实报三态、绝不兜底强杀;引擎投完等 grace 会强杀
            // (头注拦路石 2)。三态话术在 terminate/open_window 的 title_for 里说全。
            quit_signal: QuitSignal::WindowClose,
            // 无等待收口的独立账(引擎 kill_tree 同步收口,同 airsnip/openidea 档)。
            settle_timeout_ms: None,
            // **"不随百工关闭"是本家的默认形态**:hanxi followOnExit 默认 false
            // (`store.go:17-18`),关着时启动链 SetAllowKillOnClose(false)
            // (`instance/instance.go:165-172`)——在途下载活过宿主是本家产品语义
            // (对照 frpc 唯一 false 的档:那是没有开关的 CLI 家族)。
            // 执行面今天不生效(装配根从不请求 detached 变体),本位是**授权位不是承诺**
            // (`bg-artifact/src/spec.rs:369-379` 同纪律:UI 今天不得因它出勾选框)。
            detached_ok: true,
            // **空集**:上游是 pythonw 改壳的 GUI 子系统程序(hanxi
            // `instance/instance.go:133` 原注「无需隐藏控制台窗口」),
            // CREATE_NO_WINDOW/HIDE_WINDOW 两旗都是 piik/frpc 那种 CLI 的坑位,
            // 本家用它们反而会压住首帧主窗。
            spawn_flags: SpawnFlags::empty(),
        },
        update: UpdateRule {
            // hanxi `version/check_update.go:31-35`:「预发布通道(IsPre)不参与更新
            // 判定」⇒ 雷达只认 stable。列表本身不剔 pre(见 tag_glob 注的行为差账)。
            radar: RadarPolicy::StableOnly,
            // 无噪声后缀可剔:tag `vX.Y.Z`(含 v2.00.7 前导零形)与资产名只差 v 前缀,
            // 引擎的 v-剥离 + versioncmp 数值分段已覆盖(`service.go:565-567` 同判)。
            strip_suffixes: vec![],
        },
        // ── 怪癖位:一条置、五条不置,每条给实证 ──
        // **EXTERNAL_INSTANCES 置位**:hanxi 五态词表有专职 external 档
        // (`instance/instance.go:14-22`)、5s 轮询校正(`service.go:31/88-107`)、
        // OpenWindow/Quit/ForceStop 对 external 各有分叉话术(`service.go:390-441/
        // 451-479/481-499`)⇒ 这一页会真出现 external 态,terminate_external 出场资格成立。
        // **SINGLE_INSTANCE_GLOBAL 不置**:互斥体是会话内裸名(见 process.mutex 注)。
        // **DATA_RELOCATE 不置**:本家不改道,也没有改道手段可声明(见 data_relocate 注)。
        // **ELEVATE 不置**:上游 asInvoker 桌面程序,hanxi 全包 `elevat|管理员|runas|740`
        // 零命中(2026-12-07 grep 实测);`catalog.go:51` Permissions 空同证。
        // **HIDDEN_DEFAULT 不置**:「关闭窗口=询问」是上游默认(`close_windows.go:22-26`
        // ALWAYS_ASK 实证)——"默认隐藏"说的是启动即藏,本家启动即开窗
        // (`service.go:393-396`「Bili23 唯一启动语义即开窗」),收入托盘是**用户操作后**
        // 的常态而不是默认隐藏。
        // **NO_KILL_ON_EXIT 不置**:JobObject KILL_ON_JOB_CLOSE 恒在
        // (hanxi `instance/prober.go:5-9`),followOnExit 只切 AllowKillOnClose 联动位,
        // 进程仍在作业圈内(nanazip 那一档"激活体在圈外"才是本位的使用场景)。
        quirks: Quirks::EXTERNAL_INSTANCES,
        // 动作面七条 = 家族 GUI 档(ccswitch/recordly 同名单);通用启停是泵的类型化
        // 入口,不进声明面。逐条给 hanxi 出处与 served 判据。
        actions: vec![
            // ── 打开窗口(hanxi 一等动词 `service.go:390-441`:external 信使唤外部窗/
            // running 信使唤自有窗(含从托盘唤回)/stopped、failed 无参冷启动+等互斥体)──
            // **served = Unwired(两条叠加,缺一不成立)**:
            // ① 常态是"进程在、窗不可见"(上游"关闭窗口=最小化/询问"可配,hanxi
            //    `service.go:445-448` hidden 档、前端 `bili23.ts:193-197`「运行中·已
            //    收入托盘」),引擎唤窗只有"按 PID 找可见窗"一条(`guard.rs:728-745`),
            //    对收进托盘的实例必然落空 —— 与 recordly(无托盘,进程在窗必在)相反,
            //    与 ccswitch(同样驻托盘)同档;
            // ② 真能唤的那条通道是 SecondInstance 信使,装配根/引擎今天零消费点
            //    (`bg-process/src/guard.rs:838` 只认 WinCommand)。
            // 接线那天(信使执行面落地)翻回 Wired 即回显,UI 零改动(档案 #32)。
            ToolAction {
                id: "open_window".into(),
                label: "打开窗口".into(),
                // 送达对账 = 窗真在:hanxi running 档唤窗的目标也是窗,窗在场
                // (`HasFocusableTopWindowForPIDs`)是唯一诚实判据 ⇒ WindowAppears
                // (与 ccswitch/recordly 同类)。
                proof_class: ProofClass::WindowAppears,
                scope: ActionScope::Module,
                served: ActionSupport::Unwired,
                title_for: vec![
                    // 机主口径「不承诺永远能下」的落点:这一档是本家第一入口,
                    // 解析/下载/登录都在唤出来的窗口里发生,百工只负责把窗口带回前台。
                    (
                        "running".into(),
                        "唤起 Bili23 窗口(含从它自己的托盘唤回;信使=同 exe 二次拉起,上游单实例回调转交后自退,不会多开)。解析、下载与扫码登录都在那个窗口内完成,百工不代做、也不承诺永远能下——这一步只把窗口带回你眼前。".into(),
                    ),
                    (
                        "external".into(),
                        "唤起你自己启动的 Bili23 窗口(百工不接管、不终止外部实例)。解析与下载都在那个窗口内完成,百工不代做、也不承诺永远能下。".into(),
                    ),
                    (
                        "stopped".into(),
                        "启动 Bili23 并打开窗口(无参拉起是唯一启动语义,Qt 首帧较慢,就绪上限 30 秒)。解析与下载任务之后都在它自己的窗口内完成——百工只负责起停与状态如实,不承诺永远能下。".into(),
                    ),
                    (
                        "starting".into(),
                        "启动中,请稍候(此刻再拉一个实例会与上游抢单实例互斥体,产生竞速;hanxi service.go:395-399 同款分档)".into(),
                    ),
                    (
                        "absent".into(),
                        "还没装过 Bili23,没有窗口可开。先在版本管理在线下载或用「导入本地」收纳一份。".into(),
                    ),
                    (
                        "failed".into(),
                        "上一次启动没成(互斥体 30 秒内没出现,常见因系统低于 Windows 10 1809 或版本目录被手动改坏)。先按「刷新」把状态读新,再试唤窗。".into(),
                    ),
                ],
                // 六字段齐备 ⇒ 不写 `..Default::default()`(needless_update)
            },
            // ── 结束外部实例(平台级强杀钮,D23;出场资格两条判据见 terminate_action.rs:
            // EXTERNAL_INSTANCES 已置 + process.exe 有值)──
            // **served = Wired**:执行面是平台级 terminate 链(bootstrap 的
            // TERMINATE_ACTION 臂不看模块),与 hanxi「Quit 对 external 不越权」不冲突
            // ——那颗钮是百工新增的**显式用户动作**,hanxi 的 Quit 只管自有实例。
            ToolAction {
                id: "terminate_external".into(),
                label: "结束外部实例".into(),
                proof_class: ProofClass::SyncReceipt,
                served: ActionSupport::Wired,
                // scope 不写 = Module:宾语是"场上那个外部实例",与装了哪个版本无关
                title_for: vec![
                    (
                        "external".into(),
                        "结束你自己启动的 Bili23 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID),默认先请它自行退出、宽限耗尽才强杀;它的「关闭窗口」设置若是询问或托盘,优雅档可能只换来弹窗或藏窗,回执按实际走到的档位说。若它有在途下载,终止会中断现场(下次启动可断点续传)。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个;它带起的 FFmpeg 转码子进程属于子进程树,子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                    ),
                    ("running".into(), "这是百工自己启动的 Bili23 实例,停它请走「退出」或「强制结束」;这颗钮只针对你自己启动的外部实例".into()),
                    ("starting".into(), "百工自己的实例正在启动临界区;这颗钮只针对你自己启动的外部实例".into()),
                    ("quitting".into(), "百工自己的实例正在收口;这颗钮只针对你自己启动的外部实例".into()),
                    ("stopped".into(), "现在没检测到 Bili23 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into()),
                    ("absent".into(), "这一页报的是未安装,没探测到 Bili23 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into()),
                    ("unconfirmed".into(), "Bili23 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into()),
                    ("failed".into(), "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into()),
                ],
                ..Default::default()
            },
            // ── 导入本地(hanxi `service.go:317-331` ImportLocal:安装版/便携目录均可,
            // 整目录复制 ~108MB,运行中拒导入)──
            // **served = Wired、scope = Module**:实现面 `bg-app::importctl::import`,
            // 版本是导入的产出不是宾语(同 piik/recordly 判据);三锚点自检与 hanxi 同闸
            // (layout.required)。
            ToolAction {
                id: "import_local".into(),
                label: "导入本地版本".into(),
                proof_class: ProofClass::SyncReceipt,
                scope: ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    ("absent".into(), "收纳本机已有的 Bili23 Downloader 目录(Inno 安装版或手动解压的便携版均可;必须含 Bili23.exe + _pystand_static.int + script/main.py 三锚点,缺任一即整包拒收,点名缺哪条)".into()),
                    ("stopped".into(), "收纳本机已有的 Bili23 Downloader 目录,整目录复制约 108MB;你的配置与任务库恒在 %APPDATA%\\Bili23 Downloader,与导入无关".into()),
                    ("running".into(), "Bili23 正在运行,请先退出再导入(hanxi service.go:329 同判据:运行中的 exe 被系统独占,拷贝必然失败)".into()),
                    ("external".into(), "检测到你自己启动的 Bili23 实例在场,请先在它那一侧退出再导入(百工不与运行中的副本争抢文件锁)".into()),
                ],
                // 六字段齐备 ⇒ 不写 ..Default::default()
            },
            // ── 打开版本目录(hanxi `service.go:374-386` OpenDir 收口 RevealDir 的
            // "打开"语义,刻意不走 explorer 的"执行"语义)──
            ToolAction {
                id: "open_dir".into(),
                label: "打开安装目录".into(),
                proof_class: ProofClass::Unprovable,
                served: ActionSupport::Wired,
                title_for: vec![
                    ("absent".into(), "还没有装过 Bili23,没有版本目录可打开".into()),
                ],
                ..Default::default()
            },
            // ── 打开配置目录(hanxi `service.go:358-372` OpenConfigDir:
            // `%APPDATA%\Bili23 Downloader` 只读导航,未运行过时如实报错)──
            // 本家这扇门后面就是上游的数据目录(配置/任务库/日志,登录凭据也在其中,
            // 且为 DPAPI 密文段)——百工只开目录,不读内容、不回显任何字段
            // (凭据红线,判据见 tests 三处扫描)。
            ToolAction {
                id: "open_config_dir".into(),
                label: "打开配置目录".into(),
                proof_class: ProofClass::Unprovable,
                served: ActionSupport::Wired,
                title_for: vec![
                    ("absent".into(), "Bili23 还没运行过,它的配置目录(%APPDATA%\\Bili23 Downloader)尚未创建——百工不替它建空目录充数".into()),
                    ("stopped".into(), "打开 Bili23 的用户数据目录(配置/任务库/日志所在,跨版本共享,由上游管理;百工只导航,不读改其中任何内容)".into()),
                ],
                ..Default::default()
            },
            // ── 打开上游仓库页(hanxi `service.go:608-621` RepositoryURL/OpenRepository)──
            ToolAction {
                id: "open_repo".into(),
                label: "打开仓库页".into(),
                proof_class: ProofClass::Unprovable,
                served: ActionSupport::Wired,
                ..Default::default()
            },
            // ── 桌面快捷方式(hanxi `service.go:594-606` CreateDesktopShortcut
            // ("Bili23 Downloader",…),同名覆盖;**与 piik 的留空不同,本家建链是安全动作**:
            // 双击拉起的就是带完整运行时的 GUI 程序本体,行为与从百工启动一致
            // (对照 piik 头注"给无窗服务伪造 GUI 入口"的反面教材)──
            ToolAction {
                id: "create_shortcut".into(),
                label: "创建桌面快捷方式".into(),
                // 同名覆盖 + 落账可回读(bootstrap create_shortcut 臂回执带路径)。
                proof_class: ProofClass::SyncReceipt,
                served: ActionSupport::Wired,
                ..Default::default()
            },
        ],
        // 有主窗:Qt 主窗(hanxi `service.go:393-396`「Bili23 唯一启动语义即开窗」+
        // `probe_windows.go:48-61` HasVisibleWindow:主窗/询问框均计入)。
        // 前置条件成立(install_channel 托管进程)⇒ true 说的是"唤窗有意义"。
        has_main_window: true,
        // **无 stdout 面**:hanxi bili23 全目录 `StdoutPipe/StderrPipe` 零命中
        // (2026-12-07 grep 实测;全仓接了这条面的只有 frpc 与 piik 两家,
        // `bg-artifact/src/spec.rs` has_stdout_log 字段注同账)。日志区不渲染,
        // 上游自己的运行日志在 `%APPDATA%\Bili23 Downloader\`(hanxi 只导航不代读)。
        has_stdout_log: false,
        // 给用户看、给用户开的那扇门 = 上游数据目录(非改道目录):
        // hanxi `service.go:33-35` dataDirName 实证 + `:358-372` OpenConfigDir 同路径。
        config_dir: "%APPDATA%\\Bili23 Downloader".into(),
        repo_url: facts::REPO_URL.into(),
        // hanxi `service.go:605` 快捷方式名逐字。
        shortcut_name: facts::SHORTCUT_NAME.into(),
        // 便携解包通道(hanxi `module.go:6-8`:「从上游 GitHub Releases 下载 Windows
        // 便携 zip(官方 sha256 四层校验)、剥离顶层目录后整目录隔离安装」):
        // 已装真相 = 版本目录锚点(`version/manager.go:300-303` ResolveExe 同判);
        // 托管进程 = JobObject 启停是本页核心;装这一步不要 UAC(解包不碰系统);
        // 残留 = 删版本目录即净,`%APPDATA%\Bili23 Downloader` 一律不动
        // (hanxi `version/models.go:28` + 前端卸载确认 `bili23.ts:126-128`)。
        install_channel: InstallChannel::PortableZip(PortableZip {
            proof: InstalledProof::DirAnchor,
            hosts_process: true,
            requires_elevation: false,
            residue: Residue::DirOnly,
        }),
        // **恒不退闲**——判据不是"有没有窗",是 hanxi `service.go:41-43` 包注原文:
        // 「没有空闲自动退出——下载器无法从外部感知任务活跃度(无 CLI 状态通道),
        // 静默退出打断在途下载的代价远大于省内存的收益」;`instance/prober.go:22-23`
        // 同文。对照 ccswitch 的 3 分钟阈值档:那是"切完即闲"的工具形态,本家是下载器。
        idle_policy: IdlePolicy::Never,
        idle_requires_window_closed: false,
        // **无功能下限闸**:hanxi bili23 没有 `minHostedVersion`(全目录零命中,
        // 对照 piik `remote.go:44-47`);能过「形状 ∧ zip ∧ 摘要」三闸的版本
        // hanxi 一律入列。今天列表层的真闸是 tag_glob + 摘要两枚(见 Spec 头部)。
        min_version: None,
        // **不退订雷达**:hanxi `module.go:97-103` 实现 extapi.UpdateChecker,
        // 比较链 stable-only(`version/check_update.go:31-46`)⇒ 百工侧照常进
        // 「可用更新」(对照 piik 的刻意不挂,本家没有那条产品裁决)。
        radar_opt_out: false,
        // **与上游共享数据目录**:配置/任务库/登录态恒在 `%APPDATA%\Bili23 Downloader`
        // (hanxi `store.go:15-16`「由上游管理,Hanxi 不碰」+ `bili23.ts:206-211` 横幅
        // 「配置与任务库…跨版本共享」)——托管实例与机主自跑副本读同一份,
        // 卸载托管版本不碰它,反过来机主在窗口里的改动也会进托管副本的眼。
        // 填 false 就是谎报"百工只管自己那份"(airsnip 第二条边界同判据)。
        data_dir_shared_with_upstream: true,
        // 卸载前置告示(素材:hanxi `version/models.go:28` + 前端卸载确认
        // `bili23.ts:126-128` + `service.go:271-281` 运行中拒卸):
        uninstall_advisory: "卸载只删百工托管的版本目录(含内置 Python 运行时);你的下载任务与配置在 %APPDATA%\\Bili23 Downloader,跨版本共享,不受卸载影响——正在运行的版本会先被拒绝卸载。".into(),
        // **优雅退出的后果告示**(本家的第一条,必须与引擎真实行为对账,不抄 hanxi 话术):
        // hanxi 的 Quit 三态如实、绝不强杀(`module.go:14-18`);**百工通用「退出」今天
        // 是 WM_CLOSE + 3s 宽限 + Job 强杀兜底**(拦路石 2)——在途下载会被打断,
        // 续传靠上游断点续传兜底(`service.go:481-499` ForceStop 注同账)。
        // 这句必须说在前面,不能等用户点完才知道。
        quit_advisory: "「退出」只负责把关闭请求递进 Bili23:结果取决于它的「关闭窗口」设置(退出/收入托盘/弹窗询问),百工不代你做决定。若设置不是「退出」,请求可能只换来藏窗;按「刷新」如实复核。百工今天的通用退出链在宽限(3 秒)耗尽后会整树终止兜底——在途下载会中断,下次启动可断点续传;不想被打断就先到 Bili23 窗口或其托盘里正常退出,或用它的任务页暂停后再走。".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::CATALOG_ID,
    name_cn: facts::CATALOG_NAME,
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:英文原名/用途词/口语词(首词恒为 id;与 rufus/piik/recordly 同族口径)
    aliases: &[
        "bili23",
        "Bili23 Downloader",
        "B站",
        "bilibili",
        "视频下载",
        "下视频",
        "弹幕",
    ],
    hidden: false,
    // hanxi `app/catalog.go:46` Category = "media"(与 module.go:59 Nav GroupMedia、
    // navigation.ts:230 三处同词)⇒ 落「媒体影音」栏(在册第三家:piclite/recordly 之后)。
    category: facts::CATALOG_CATEGORY,
    // hanxi `app/catalog.go:45` 原句按 registry.rs:29-46 口径**裁**:取到最先出现的
    // 「：」为止,其后「版本管理、JobObject 托管启停与窗口唤起」是机制列举,
    // 整段丢弃(与 rufus/piik/recordly 同口径;句内无括号,无第二问)。
    // **裁的理由**:这条描述与 ccswitch/bcu 等家逐字同构(「收纳…:版本管理、
    // JobObject…」),裁剪后剩下的正是"这是什么工具"那半句;冒号后是托管机制列举,
    // 属实现面不是身份面。
    description: facts::CATALOG_DESCRIPTION_TRIMMED,
};
