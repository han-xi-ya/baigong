//! airsnip 的 Spec:GitHub bd-dxg/airsnip,三资产 Release 只认 -win-x64.zip,
//! 落位锚点 airsnip.exe,命令信使 = 隐藏消息窗 WM_COMMAND。requireAdministrator
//! 清单(hanxi 实证 740)→ ELEVATE 怪癖位;External 分档(用户常自启,只唤不杀)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, PortableZip, ProcessRule, ProofClass, Quirks, RadarPolicy, ReadyProbe, Residue,
    Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    id: "airsnip",
    name_cn: "AirSnip 截图",
    source: Source::Github {
        owner: "bd-dxg".into(),
        name: "airsnip".into(),
    },
    // 同 Release 并挂 zip/裸exe/latest.json:后缀闸只认 zip(裸 exe 会把"待解压包"当产物)
    asset: AssetRule::PortableZip {
        pattern: "airsnip-*-win-x64.zip".into(),
    },
    layout: Layout {
        // 真包(0.14.0)平铺无目录包装;改名史 jietu-→airsnip-(ADR 0014)靠兜底后缀召回
        tree_prefix: String::new(),
        anchor: "airsnip.exe".into(),
        fallback: None,
        // hanxi airsnip 无多必含件判据(version/manager 只按锚点定位,不拒装),
        // 留空 = 只认 anchor;真要多件自检须先按上游真实包中央目录实测(事故 #146)
        required: Vec::new(),
        // 允许"根目录或单层包装目录"两档定位:hanxi airsnip/version/manager.go:382 原文
        // 「%s 必须位于根目录或单层包装目录」⇒ 不是 flclash 那种恒在根的硬判据
        anchor_at_root: false,
    },
    process: ProcessRule {
        exe: "airsnip.exe".into(),
        args: vec![],
        // 常驻隐藏消息窗(标题 "AirSnip",dwStyle=0 不可见)= 命令投递唯一目标类名
        window_class: Some("airsnip.hidden".into()),
        window_title_like: None,
        // 单实例靠进程名快照;OpenMutex 放行与否无实证(hanxi 弃用,同口径)
        mutex: None,
        messenger: Some(Messenger::WinCommand),
        data_relocate: None,
        // 监督面逐位按 hanxi 实证表态:env/grace_ms/quit_signal 三条**取默认档**(依据在后),
        // ready_probe/spawn_flags/detached_ok 三条**显式写值**(源码里有正面证据):
        // env 空 = airsnip 包内 `Env` 零命中(grep 实测),继承父环境
        //   ——注意:**不是**"全仓只 piik 注入",recordly/ddnsgo/dbx 三家有例,
        //   清单与内核 append 契约见 bg-artifact/src/spec.rs::ProcessRule::env;
        // grace_ms None = 家族基准 2s(airsnip/instance/instance.go:30,同 flclash:29、
        //   openidea:30 一档,留 None 即吃 bg_process::guard::GRACEFUL_QUIT_MS 默认);
        // quit_signal WindowClose = 家族基准(内核按自有 PID 投 WM_CLOSE,百工执行面
        //   `bg-process::Guard::stop` 同语义;airsnip 的**信使退出通道**另由上面的 messenger 表达,
        //   接线时由 bg-process 决定优先级,不在这里替引擎改序);
        // **就绪面有,单因子=进程在场**(纠正早期稿"GUI 模块无就绪面"的说法):
        // `airsnip/service.go:29` `readyTimeout = 15 * time.Second`「冷启动就绪上限(进程出现;
        // 未提权时 spawn 直得 740,不占满本窗口)」→ `:537` `engine.WaitReady(readyTimeout)`
        // → `instance/instance.go:282-284`「WaitReady 阻塞等待 AirSnip 实例就绪(进程出现)」;
        // 超时话术 service.go:541「等待 AirSnip 就绪超时…请确认该版本安装完整后重试」。
        // 端口因子不存在(截图工具无监听口)⇒ require_port:false;轮询取内核基准 150ms
        // (packages/go/supervisor/engine.go:19-20、:423)。
        ready_probe: Some(ReadyProbe {
            process_name: "airsnip.exe".into(),
            require_port: false,
            poll_ms: 150,
            timeout_ms: 15_000,
            dial_ms: 400,
        }),
        spawn_flags: SpawnFlags::empty(),
        // **detached_ok = true**(纠正:本文件旧注释与 T-C 早期稿都写作 false,称
        // "JobObject 恒兜底、无同款开关",与 hanxi 源码不符):airsnip 有完整的
        // "随 Hanxi 退出"开关链 —— `airsnip/service.go:531`
        // `Start(... Detached: !s.store.GetFollowOnExit())`、`:593` 仅当开关为真才联动关、
        // `:650-651 GetFollowOnExit`「返回"随 Hanxi 退出一起关闭"开关值(默认 false)」
        // 并有 SetFollowOnExit 写口。即**该机主的工具默认就不随宿主死**,
        // 填 false 会把这条产品事实抹掉,百工侧的 Job 变体(TASKS-PIIK.md §2 #11)
        // 也就永远等不到该模块的授权。openidea/flclash 同形(各自 spec 内注),
        // frpc 是唯一无此道的一家(全模块 Detached/FollowOnExit 零命中,
        // 停止走 instance/instance.go:233-239 的 job.Terminate(1) 立即终止)。
        detached_ok: true,
        ..Default::default()
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec![],
    },
    // requireAdministrator → 未提权父拉起直得 740(Guard::start 特判话术)
    // SINGLE_INSTANCE_GLOBAL:实测第二实例(含改名副本)≤500ms 向第一实例交接后自灭
    // ——任何 airsnip 动作都要经"当前在场那个",不管它是谁起的
    quirks: Quirks::ELEVATE
        .union(Quirks::EXTERNAL_INSTANCES)
        .union(Quirks::SINGLE_INSTANCE_GLOBAL),
    // ---- 以下为本轮能力声明(T-C)+ 存储可观测性动作(TASKS-STORAGE §2 C),逐条注 hanxi 出处 ----
    // 前三个是命令钮 = hanxi `engineCommand` 的 kind 表 shot|pin|settings
    // (airsnip/service.go:411-421),RPC 面是 Shot(:444)/Pin(:454)/OpenWindow(:433)。
    // **这三颗的 served 位(默认 Wired)今天是真的**:执行面 =
    // `bg-app::bootstrap::hosted_action` 的命令钮分支 → `win_command_flow` → `Guard::send_command`,
    // 动词→命令 ID 的账在方言层(`airsnip/mod.rs` 的 `commands.table`),齐档判据由
    // `bootstrap::COMMAND_STATES` + `crates/bg-app/tests/airsnip_commands.rs` 钉住(D25,2026-12-04)。
    // 文案取前端钮面:airsnip.ts:44「✂ 截图」、:57「📌 贴图」、:132「🛈 打开设置面板」,
    // emoji 属表现层不带进来。钮序同 hanxi(AirSnipView.vue:8「设置面板 → 截图 → 贴图 → 退出」)
    // 但百工侧把截图/贴图排前(主用动作),次序差异已在此留痕。
    // 后六个是 hanxi 服务面早就有、百工此前漏声明的存储/生命周期入口:
    // OpenDir、OpenConfigDir、OpenRepository、ImportLocal、SetActiveVersion、RemoveVersion
    // (逐条出处见各自条目注释)。
    // **CreateDesktopShortcut 已从本模块撤下**(2026-12-04 机主原话「airsnip 截图工具不需要
    // 创建桌面快捷图标」)。撤的是**本模块的声明**,不是引擎能力:`bg_win32::shortcut`
    // 与 `bg-app::shortcut`(含 create_shortcut_in / read_shortcut 的 CLSID 与 stale 回读修复)
    // 原样保留,别的模块声明 `create_shortcut` 就能用 —— 字段带的「快捷」组按能力位渲染,
    // 没有该动作的模块整组不出现(判据见 bg-app::host_view::BAND_SLOTS)。
    actions: vec![
        // 截图:**判据档 = WindowAppears**,复探类名 `airsnip.overlay`。
        // 判据出处(hanxi 源码实证):`airsnip/instance/prober.go:24-27` 原文「送达判据一律取外部
        // 事实而非返回值:**截图等 `airsnip.overlay` 顶层窗在场**、设置面板等 `airsnip.settings`
        // 在场(两者类名均为上游源码实证),窗不在场就报失败并由 service 给出提权/复探指引——
        // 不自证成功」;执行形制 `airsnip/instance/instance.go:205-211` `Shot()` 投递后
        // `waitWin(WindowClassOverlay, pid, overlayWait) != 0`,包注释 :200-204 明写
        // 「PostMessage 返 true 只证明消息入队……不自证成功」。
        // **本条曾被写错(2026-12-04 D25 接线轮)**:任务书把「覆盖层是瞬态窗、可能是别人唤起的」
        // 读成"两头都漏",据此判 Unprovable;实为 hanxi 与仓内文档(`UI-AIRSNIP.md:76`、`:102(T6)`、
        // `ACCEPTANCE.md:160`「复探 overlay/pin/settings」)相反的说法。现以 hanxi `prober.go:24-27`
        // 为准回正,两条顾虑由执行面的既有闸口分别接住,不为此另造判据:
        // ① 不可归因(用户自己的热键 F1 / 托盘点出来的同一 pid 同一类名)→ **投递前该窗已在场就不算
        //    本次点击的证据**(`bg-app::bootstrap::win_command_flow` 的 `present_before`,与 settings
        //    共用同一段代码,回执退回「已投递(无法确认送达)」档);
        // ② 瞬态窗"出现过又消失"→ 缺席那一头**从不宣布失败**,只说"3s 内没有出现 airsnip.overlay
        //    窗口——无法确认送达",并把"窗口被立刻关掉"列为常见原因之一(见 `command_receipt` 的④档)。
        // 回执确认的永远只是**窗在场**这个外部事实,不是"已截图":完成时("已截图")在任何档都不许出现。
        // 话术逐字取前端 `airsnip.ts:49-56` 的 titleFor 三档 + 百工侧补 absent/external/unconfirmed
        // 三档(D25:装配根按实例状态取话术,`starting` 档仍是钮面 tooltip,见下方注释)。
        ToolAction {
            id: "shot".into(),
            label: "截图".into(),
            proof_class: ProofClass::WindowAppears,
            title_for: vec![
                ("starting".into(), "启动中，请稍候…".into()),
                (
                    "running".into(),
                    "冻结屏幕并框选（等价上游热键 F1 / 托盘「截图」）".into(),
                ),
                (
                    "stopped".into(),
                    "启动 AirSnip 并立即截图（上游要求管理员权限，未提权时会给出提权指引）".into(),
                ),
                (
                    "absent".into(),
                    "AirSnip 尚未安装，没有可截图的实例（请先在版本管理下载或导入；上游自己的热键是 F1）".into(),
                ),
                (
                    "external".into(),
                    "检测到你自己启动的 AirSnip（非百工托管）：命令投给在场那个实例；它若以管理员运行而百工未提权，消息会被系统静默拦截".into(),
                ),
                (
                    "unconfirmed".into(),
                    "现在无法确认 AirSnip 实例的状态，百工没有投递任何命令——按「刷新」把状态读新再点".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module:截图作用于模块,不指名版本
        },
        // 贴图:**无判据**(三颗命令钮里唯一连"外部事实"都没有的一颗)—— 判据出处 hanxi
        // `prober.go:26-27` 原话「贴图（40002）无独立窗可对账（剪贴板无位图时上游本就不建
        // 贴图窗，属正常语义），维持"尽力投递"口径」;执行形制 `instance.go:213-216` 的
        // `Pin()` 只 postCmd **不回看**(与上面 Shot 的 `waitWin(WindowClassOverlay,…)`、
        // 下面 ShowSettings 的 `waitWin(WindowClassSettings,…)` 正好对照);hanxi 因此刻意
        // 不给它托盘入口(module.go:99-113 只供 launch/shot)。方言表里那个 `airsnip.pin`
        // 类名只是事实台账,执行面**不会去复探**(闸在 `bg-app::bootstrap::proof_window_for`)。
        // **话术升级(2026-12-04)**:不满足于通用的「已投递(无法确认送达)」,按 hanxi 的
        // 回执口径把"**为什么**确认不了、以及没反应为什么可能是正常的"写进分态位 ——
        // `service.go:515` 原文「已请求把剪贴板内容贴到屏幕（剪贴板无位图时上游不会创建贴图）」,
        // `prober.go:27` 补一句「属正常语义」。百工侧这句拆成两半走既有的 `{line}\n{fact}` 装配
        // (`bg-app::bootstrap::command_payload`:状态话术 + 事实句):"已请求、不宣布做成"由
        // 事实句里逐字取的 `ProofClass::Unprovable.phrase()` 承担,**为什么确认不了**由分态位
        // 承载(状态行同时是钮面 tooltip,写成"已请求…"会在点之前就说完成时,故取描述语气)。
        // 不为此开第三个话术源:判据单源仍是 `proof_class`,引擎永远不替上游宣布"已贴图"
        // (完成时禁例钉在 `crates/bg-app/tests/airsnip_commands.rs` 与 bootstrap 的三态回执测试)。
        ToolAction {
            id: "pin".into(),
            label: "贴图".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                ("starting".into(), "启动中，请稍候…".into()),
                (
                    "running".into(),
                    "把剪贴板内容钉在屏幕上（等价上游热键 F3 / 托盘「从剪贴板贴图」；剪贴板无位图时上游不会创建贴图，没反应可能只是剪贴板里没图）".into(),
                ),
                (
                    "stopped".into(),
                    "启动 AirSnip 并把剪贴板内容贴到屏幕（剪贴板无位图时上游不会创建贴图，没反应可能只是剪贴板里没图）".into(),
                ),
                (
                    "absent".into(),
                    "AirSnip 尚未安装，没有可贴图的实例（请先在版本管理下载或导入；上游自己的热键是 F3）".into(),
                ),
                (
                    "external".into(),
                    "检测到你自己启动的 AirSnip（非百工托管）：命令投给在场那个实例；它若以管理员运行而百工未提权，消息会被系统静默拦截，而剪贴板无位图时上游本就不建贴图窗（属正常语义）".into(),
                ),
                (
                    "unconfirmed".into(),
                    "现在无法确认 AirSnip 实例的状态，百工没有投递任何命令——按「刷新」把状态读新再点".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module
        },
        // 设置面板:等 `airsnip.settings` 在场(`instance/instance.go:218-232`
        // `ShowSettings()` 的 waitWin),且 hanxi 把 posted/focused 分成两态返回
        // (原注「posted 为真而 focused 为假是合法现状……调用方如实分说,不把它包装成成功」)
        // —— 这正是分态话术要承载的东西。话术照 airsnip.ts:135-140。
        // **这颗钮与截图同档(`WindowAppears`)但窗的脾性不同**:设置面板是**常驻窗**——出现即说明
        // 命令被处理了,3s 内不出现说"没送达"站得住;overlay 是**瞬态窗**,缺席那一头只说"无法确认"
        // 不说失败(逐条见上面 shot 条目的①②)。两者的复探与归因走**同一段代码**:投递**前**该窗
        // 就在场(用户自己开过面板/自己按过 F1)时,百工不把它的在场算作本次点击的证据,
        // 回执退回"已投递(无法确认送达)"档(`bg-app::bootstrap::win_command_flow` 的 `present_before`)。
        ToolAction {
            id: "settings".into(),
            label: "打开设置面板".into(),
            proof_class: ProofClass::WindowAppears,
            title_for: vec![
                ("starting".into(), "启动中…".into()),
                (
                    "running".into(),
                    "打开 AirSnip 设置面板（改键、主题、贴图位置都在其中）".into(),
                ),
                (
                    "stopped".into(),
                    "启动 AirSnip 并打开设置面板（上游无主窗口，设置面板就是它的界面入口）".into(),
                ),
                (
                    "absent".into(),
                    "AirSnip 尚未安装，没有可打开的设置面板（请先在版本管理下载或导入）".into(),
                ),
                (
                    "external".into(),
                    "检测到你自己启动的 AirSnip（非百工托管）：设置命令投给在场那个实例；它若以管理员运行而百工未提权，消息会被系统静默拦截".into(),
                ),
                (
                    "unconfirmed".into(),
                    "现在无法确认 AirSnip 实例的状态，百工没有投递任何命令——按「刷新」把状态读新再点".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module
        },
        // ── 存储可观测性动作(TASKS-STORAGE §2 C;机主点名「装了不知道在哪、多大、建快捷图标」)──
        // 钮面文案不带 emoji(hanxi 的 📂/🗂 属表现层,同上面三钮的既有裁决);
        // 话术一律不含"成功/已打开":hanxi 前端对这些钮本来就不回话
        // (`airsnip.ts:115-118` 的 openDir 拿到后端返回后 `return {}` = 空回执,不宣布任何东西)。
        // 打开安装目录:hanxi 服务面 `OpenDir(dir)`(service.go:364-374,前端入口
        // ManagedVersionPanel.vue:237「📂 打开位置」,传的是**版本行自己的目录**)。
        // 百工侧这个钮在能力栏上,开的是**当前使用版本**的落位根(Tree::current_exe_dir,
        // active 指针优先)——与 install_dir 下发的是同一个值,钮与显示不会指两个地方。
        // 判据档 = Unprovable:explorer 拉起不返回"窗口出现"的语义,送达无法回读;
        // 引擎回执话术因此是「已请求打开安装目录（无法确认窗口出现）」(见 bg-app::bootstrap::reveal_dir)。
        ToolAction {
            id: "open_dir".into(),
            label: "打开安装目录".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可打开的安装目录（请先下载）".into(),
                ),
                (
                    "stopped".into(),
                    "在资源管理器中打开当前使用版本的目录（只发请求，无法确认窗口出现）".into(),
                ),
                (
                    "running".into(),
                    "在资源管理器中打开当前使用版本的目录（只发请求，无法确认窗口出现）".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module：开的是当前使用版本的目录，不指名版本
        },
        // 打开数据目录:hanxi `OpenConfigDir()`(service.go:376-386,前端 airsnip.ts:209-211
        // 「📂 打开配置目录」,title 原文「打开 %APPDATA%\airsnip（config.toml 所在处；
        // 快捷键改键、主题、贴图位置都在里面）」)。目标目录**不随安装状态变**(config.go:19-20
        // 「不随 exe 目录走」),所以未装也能开——但目录可能压根没生成,引擎会如实报"不存在"。
        ToolAction {
            id: "open_config_dir".into(),
            label: "打开数据目录".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "打开 %APPDATA%\\airsnip（config.toml 所在处；目录未安装过可能尚不存在）".into(),
                ),
                (
                    "stopped".into(),
                    "打开 %APPDATA%\\airsnip（改键、主题、贴图位置都在其中；只发请求，无法确认窗口出现）".into(),
                ),
                (
                    "running".into(),
                    "打开 %APPDATA%\\airsnip（上游设置面板改的就是这份配置；只发请求，无法确认窗口出现）".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module：数据目录与版本无关
        },
        // 打开上游仓库:hanxi `OpenRepository()`(service.go:695-700,地址唯一事实源
        // RepositoryURL()=https://github.com/bd-dxg/airsnip;前端 AirSnipView.vue:61 同目标)。
        // 判据档 = Unprovable:默认浏览器拉起同样不回话。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "用默认浏览器打开 bd-dxg/airsnip 仓库页（只发请求，无法确认页面出现）".into(),
                ),
                (
                    "stopped".into(),
                    "用默认浏览器打开 bd-dxg/airsnip 仓库页（只发请求，无法确认页面出现）".into(),
                ),
                (
                    "running".into(),
                    "用默认浏览器打开 bd-dxg/airsnip 仓库页（只发请求，无法确认页面出现）".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module
        },
        // ── 结束外部实例(强杀)──
        // 出处:`docs/refactor/TASKS-TERMINATE.md` §0/§2,机主原话「有外部实例运行的时候,
        // 支持强杀」+ 追问确认强度时答「改」(默认必问、可记住)。动作**引擎是平台级的**
        // (`bg-process::terminate` 编排 + `bg-win32::terminate` 引擎:单目标、身份令牌、
        // 永久拒杀名单、审计),本条声明的是"airsnip 允许百工在界面上挂这颗钮"。
        // 与 `Guard::stop` 无干系:自有实例走「停止」,外部实例走这一颗,两条入口互斥
        // (出场条件 = 总览报 `external` 且拿到 pid,判据在 `pump::apply_overview`)。
        // 判据档 = SyncReceipt:动作用的是本进程的 `TerminateProcess`,回执
        // `TerminateReport{stage,ended,forced,survivors,failures}` 是可回读事实,
        // 不是"投递了就算成"—— 话术因此按 stage 分五档写(见 `host_view::terminate_receipt`)。
        // **摆位不在 toolbar**:见 `bg-app::host_view::SLOT_TERMINATE`;也不带版本
        // (scope 默认 Module —— 结束的是"正在跑的那个实例",与装的是哪个版本无关)。
        //
        // **2026-12-04 追加(本轮收尾,机主点名)**:external 档补齐另外三家都有的三条披露,
        // 状态键补到八档 —— **同一功能不许三种说法**。措辞逐字取
        // `openidea/spec.rs` 的 `terminate_external`(模板),只在两处按 airsnip 的事实改写:
        // ① airsnip 的 `process.window_class = "airsnip.hidden"` ⇒ `top_windows` 数得到它
        //    (`bg-win32::terminate` 只对 `wpid == pid` 的窗投 WM_CLOSE),
        //    "默认先请它自行退出、宽限耗尽才强杀"在这家是**真话**,不许像 frpc 那样改写;
        // ② 后果附注按上游实证:hanxi `airsnip/service.go:549-550` 原文「贴图/覆盖层随同进程
        //    一并收口」⇒ 强杀同样会带走屏幕上在场的贴图与 F1/F3 热键。
        //    (这与 `quit_advisory=""` 不冲突:那一位说的是**对第三方软件**的可见后果,
        //    见本文件上方 quit_advisory 的注;机主自己屏幕上的贴图不是第三方。)
        // 状态键不许少档:漏档会回落到 `ProofClass::phrase()` 的「已执行(后端同步回执)」,
        // 那是"什么都没做却像做了"(档案 #32),判据同 `bg-modules/tests/terminate_action.rs`
        // 的 `other_states_never_promise_a_target`(它把 airsnip 算在 ALL_COMPILED 里)。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 AirSnip 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。它一停，屏幕上在场的贴图会随它一起消失、上游热键 F1/F3 也随之失效，实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 AirSnip 实例，请用「停止」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 AirSnip 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 AirSnip 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 AirSnip 实例在场；你自己启动的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "AirSnip 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            // served 不写 = Wired:`bootstrap::hosted_action` 有 terminate_flow 这条 handler
            ..Default::default()
        },
        // 导入本机已有版本:hanxi `ImportLocal(srcDir)`(service.go:337-361;前端入口
        // airsnip.ts:107-113,prompt 原文「请输入 AirSnip 所在目录完整路径（含 airsnip.exe；
        // 可带一层解压目录）」+ 描述「只收纳 airsnip.exe 与随包文档。设置与快捷键在
        // %APPDATA%\airsnip\config.toml，属上游全局配置，不随导入搬迁」)。
        // 判据档 = SyncReceipt:复制落账由百工侧同步做完,版本目录出现新条目即可回读。
        // **运行中拒导入**是 hanxi 的硬前置(service.go:342-346「AirSnip 正在运行，请先退出再导入」,
        // 理由原文「Windows 下运行中的 exe 文件被独占，拷贝必然失败」)→ 分态话术承载它。
        // **能力位 = Unwired**:BG 侧导入链要文件选择器 + PE FileVersion 探测 + 版本令牌 +
        // 账本落位,整块未落地(本轮不做,工作量独立),`bg-app::bootstrap::hosted_action` 里
        // grep 不到这条动词的 handler,方言层 `AirSnip::rpc` 也没有 → 点了必败。
        // 声明面留着它(这是 hanxi 早就有的服务面,是"该有什么"的台账),渲染与执行由
        // 能力位一起出局:`host_view::capabilities` 不下发 → 工具条与版本行都拿不到这颗钮;
        // `bootstrap::hosted_action` 不接管 → 任何直接调用都落到方言层的中文拒语。
        // 接线完成后把本条改成 `ActionSupport::Wired` 即回显,UI 零改动。
        ToolAction {
            id: "import_local".into(),
            label: "导入本机已有版本".into(),
            proof_class: ProofClass::SyncReceipt,
            // **scope = Version**:导入的宾语是"某一个版本目录"(hanxi `ImportLocal(srcDir)`
            // 收进来的就是某个版本的落位);声明成行级动作后,UI 只会在拿得到版本号的行上出钮,
            // 引擎也拒绝无版本的导入请求 —— 作用面现在就写对,接线时不必靠回落猜。
            scope: ActionScope::Version,
            served: ActionSupport::Unwired,
            title_for: vec![
                (
                    "absent".into(),
                    "收纳本机已有的 airsnip.exe 目录（设置与快捷键在 %APPDATA%\\airsnip，不随导入搬迁）".into(),
                ),
                (
                    "stopped".into(),
                    "收纳本机已有的 airsnip.exe 目录（只收主程序与随包文档；上游配置不搬迁）".into(),
                ),
                (
                    "running".into(),
                    "AirSnip 正在运行，请先退出再导入（运行中的 exe 被系统独占，拷贝必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部实例在运行，请先退出再导入（运行中的 exe 被系统独占）".into(),
                ),
            ],
        },
        // 设为使用版本:hanxi `SetActiveVersion(v)`(service.go:310-322,先 ResolveExe 校验
        // 已装再持久化;回执词面 managedCommon.ts:63「已将 ${version} 设为使用版本」;
        // GetActiveVersion 空串 = 未指定,冷启动自动用最新已装,见 service.go:600-616 的回落档)。
        // 判据档 = SyncReceipt:写指针 + 回读,事实可核。
        // **scope = Version(2026-12-04 定因修复)**:hanxi 那一侧钮长在版本行上,
        // `SetActiveVersion(version)` 自带版本(managedCommon.ts:63);百工此前只把 id
        // 送到装配根,引擎回落到"当前使用版本"→ 点错行也说成功。声明成行级动作后,
        // 缺 version 一律拒(判据与消费点单源 bg_artifact::spec::ActionScope 头注)。
        ToolAction {
            id: "set_active".into(),
            label: "设为使用版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，无从设为使用版本（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "把该版本设为使用版本（启停与体积都以它为准）".into(),
                ),
                (
                    "running".into(),
                    "把该版本设为使用版本（正在跑的实例不受影响，下次启动才换人）".into(),
                ),
            ],
            // served 不写 = Wired:装配根 `hosted_action` 有这条 handler(set_active 分支)
            ..Default::default()
        },
        // 卸载:hanxi `RemoveVersion(v)`(service.go:286-305,运行中直接以 error 回绝
        // 「版本 %s 正在运行，请先退出」;确认框词面 airsnip.ts:100-101;回执 managedCommon.ts:79
        // 「已卸载 ${version}」)。判据档 = SyncReceipt:目录消失是可回读事实。
        // 附注与 spec.uninstall_advisory 同源:**配置留在 %APPDATA%\airsnip 不动**。
        // **scope = Version**:删的是"某一个版本"的目录,不指名版本就没有执行资格 ——
        // 百工行内卸载钮(版本表 → `uninstall(version)` → 二段确认)本来就带版本;
        // 工具条那颗「卸载当前版本」由作用面出局(Version → 只可能进行内;判据单源
        // `ToolAction::scope`,摆位由 `host_view::action_slot` 定),而它连行内也不出钮 ——
        // 版本表自带的「卸载」是类型化入口(`HostedCommand::Uninstall{version}` + 二段确认),
        // 同一动词不重复出两颗(`pump::has_typed_hosted_call`)。
        // 理由:"当前版本"是引擎猜出来的宾语,不是用户指名的宾语。
        ToolAction {
            id: "uninstall".into(),
            label: "卸载当前版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可卸载的东西".into(),
                ),
                (
                    "stopped".into(),
                    "删除该版本的隔离目录（含 airsnip.exe 与随包文档，不可恢复；配置不受影响）".into(),
                ),
                (
                    "running".into(),
                    "版本正在运行，请先退出再卸载（上游要求管理员权限，外部实例同样要先停）".into(),
                ),
                (
                    "external".into(),
                    "检测到运行中的外部实例，请先手动停止再卸载".into(),
                ),
            ],
            // served 不写 = Wired:装配根 `hosted_action` 有这条 handler(uninstall 分支)
            ..Default::default()
        },
    ],
    // 无主窗口:hanxi service.go:430 原文「OpenWindow 打开上游设置面板(AirSnip 无主窗口,
    // 托盘左键=设置面板;上游"第二实例唤起已有实例"路径是其自身未实现的死代码,不能当信使用)」,
    // 前端同口径 AirSnipView.vue:6-8。唤窗钮因此不出,改由 actions 里的 settings 承担。
    has_main_window: false,
    // 无 stdout 面:hanxi 全仓只有 frpc(instance/instance.go:167)与 piik(:179)接了
    // StdoutPipe,airsnip/instance 里没有任何输出管道 —— 日志区对它直接不渲染(UI-AIRSNIP G8)。
    has_stdout_log: false,
    // %APPDATA%\airsnip:instance/config.go:34-35 `configDirName = "airsnip"`、
    // :44「configDir 上游配置目录(%APPDATA%\airsnip),不可用时返回空串」、
    // service.go:376「OpenConfigDir 打开上游配置目录 %APPDATA%\airsnip(config.toml 所在处)」;
    // 前端 airsnip.ts:209-211 的「📂 打开配置目录」同目标。**不随 exe 目录走**(config.go:19-20)
    config_dir: "%APPDATA%\\airsnip".into(),
    // version/remote.go:24-25 repoOwner="bd-dxg"/repoName="airsnip" + :36 RepoURL()
    // 拼成 https://github.com/bd-dxg/airsnip;前端 AirSnipView.vue:61 展示的仓库链接同值
    repo_url: "https://github.com/bd-dxg/airsnip".into(),
    // service.go:682 `CreateDesktopShortcut("AirSnip 轻截", exe, filepath.Dir(exe))` ——
    // 桌面文件名就是这个中文串(与 name_cn 同值但独立声明:改显示名不该顺手改掉用户桌面的钮)。
    // **本模块已撤 `create_shortcut` 动作(见上面 actions 段的裁决),这一位因此成为纯事实记录:
    // 没有任何渲染或执行路径读它** —— 字段带的「快捷」组按能力位(`can_shortcut`)整组缺席,
    // 装配根的快捷方式观测也跟着跳过(见 bootstrap::hosted_overview)。
    // **刻意不清空**:①它是 hanxi 侧的实证字面量,留在原处才有可追溯性(清空后想再接线就得重查);
    // ②"有没有快捷方式"由动作表回答,不由名字字段回答 —— 让 shortcut_name 兼任能力位会造出
    // 第二个判据源(frpc 那种"有名无动作/无名字都有"的组合就无法表达);
    // ③`bg-app::shortcut::plan` 对空名另有拒绝档,那是防越权调用的第二道闸,不是本模块的开关。
    shortcut_name: "AirSnip 轻截".into(),
    // 便携解包通道:下载 zip → 解包 → 锚点 airsnip.exe 落位 versions/airsnip/<ver>/,
    // 卸载 = 删该目录(service.go:287 RemoveVersion),配置留 %APPDATA% 不动。
    // requires_elevation=false 说的是**装这一步**:解包不碰系统;运行期要管理员是
    // quirks 里的 ELEVATE(exe 清单),两条轴不合并。
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 不退闲:hanxi airsnip 全文无 `shouldIdleQuit`/`idleQuitAfter`(实测零命中),
    // 且它是热键常驻工具 —— 闲退等于把用户的 F1 入口关掉(同 piik/flclash 的常驻前提,
    // flclash/service.go:116-119 同族裁决)。idle_requires_window_closed 随之无意义
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // 无下限闸:hanxi airsnip 的 remote.go 无 minHostedVersion(全仓唯一实证是 piik 1.1.0,
    // piik/version/remote.go:44-48),各版资产形态一致,没有"装了也起不来"的历史坑
    min_version: None,
    // **进雷达**:airsnip 实现了可选契约 `extapi.UpdateChecker`
    // (module.go:115-119「CheckUpdate 实现 extapi.UpdateChecker 可选契约:宿主更新感知
    // 调度器直调」),与 piik「刻意不挂」正相反,故不退订
    radar_opt_out: false,
    // **共享数据目录=true**:hanxi airsnip/instance/config.go:24-27「两条如实的边界」原文
    // 「配置文件是上游的**全局单文件**,改写同样作用于用户自己独立安装/外部启动的
    // AirSnip(它们读同一份 config.toml)——这不是 Hanxi 越界,是上游把配置做成了全局态;
    // 决策已确认接受该连带效果」。谎报成 false 等于让用户以为百工只动自己那份
    data_dir_shared_with_upstream: true,
    // 卸载确认框的常驻附注,逐字取自 hanxi 串(airsnip.ts:101 description 后半句):
    // 「该版本隔离目录（含 airsnip.exe 与随包文档）将被删除，不可恢复。
    //  截图保存目录与设置不受影响（配置在 %APPDATA%\airsnip）。」
    // 前半句属引擎通用文案(与 residue=DirOnly 配套),这里只留工具侧安抚句
    uninstall_advisory: "截图保存目录与设置不受影响（配置在 %APPDATA%\\airsnip）".into(),
    // 退出无外部可见后果:hanxi 全仓只有 piik 实现 QuitAdvisory(airsnip service.go 无此道),
    // 截图工具退出不影响任何第三方 → 空串 = 确认框不渲染附注
    quit_advisory: String::new(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "airsnip",
    name_cn: "AirSnip 截图",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["airsnip", "jietu", "截图", "jieping"],
    hidden: false,
    category: "desktop",
};
