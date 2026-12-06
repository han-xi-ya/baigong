//! crossdesk 的 Spec 声明面 —— 全部差异进数据,每个非常规取值就地配"为什么 + 出处"。
//! 取证与字段逐条对照见 `docs/refactor/spec-draft-crossdesk.md`(下称"草案");
//! 本波(2026-12-07)对草案引用行号做了复核,漂移处已在 `facts.rs` 头注点名。
//!
//! **三条已定裁决的落点**(DECISIONS D56/D59,不许重议):
//! 1. `tag_glob` / `require_official_digest` 两枚新字段**显式填**(下方就地注释);
//!    其余 15 家保持 `None`/`false` 默认档 —— 本家是这两枚闸的**第一个消费者**;
//! 2. 依赖边写死:本文件不引用 bg-win32,gate 会数(`xtask/src/gate.rs`);
//!    HKLM 锚点探测的**执行件**住装配根,本 spec 只交判据(草案 §6 的探测锚点在
//!    [`facts::HKLM_UNINSTALL_ANCHOR`]);
//! 3. 托管标的 ⇒ `KindTag::Hosted` + Spec 三件套,`spec()` 在场即引擎接管
//!    (判据 `bg-app/src/pump.rs:172`),不跟 sysinfo/portkill 的 B 路混。
//!
//! **档位 = 便携 zip 先行**(D59 主会话默认②):安装版会注册服务、写 HKLM、把 LogonUI
//! 凭据提供程序落 `$SYSDIR` ⇒ 百工只识别/引导,不代装;安装版残留/服务状态经系统入口。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, PortableZip, ProcessRule, Quirks, QuitSignal, RadarPolicy, Residue, Source,
    SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // ── 本家两枚**第一个消费者**(DECISIONS §6.7 第 8/9 条;D59 阻塞项本体)──
    // 形状 = "v 前缀 ∧ ≥两个点段":挡掉滚动 `latest`(528 资产、flag=false ⇒ 光预发布
    // 剔重无效)与 `android-*`(草案 §8 裁决),放行主形制 + `-N-` + `-hash` + `beta` +
    // `v1.0.0` 全部 55 条合法行。**语法就是 `Channel::tag_glob` 那枚 glob_match,
    // 不另发明第二套**;57 条逐条 in/out 由 `tests/crossdesk_spec.rs` 用
    // `bg_artifact::fetch::list_verdict` 跑表钉死(latest 拒因点名 TagShape,不静默)。
    // glob 说不出数字段的账登记在 `facts::TAG_GLOB` 注里(方言不另加闸 = 单源)。
    tag_glob: Some(facts::TAG_GLOB.into()),
    // 实测 891/891 资产 100% 带官方 digest、无 sidecar ⇒ 开 true **今天零代价**;
    // "哪天上游漏挂摘要机主看到什么"的答案 = 整行出局 + 拒因「无官方摘要,不入列表」
    // (`facts::DIGEST_GATE_ANSWER`;判据 `digest_hole_exits_with_named_reason`)。
    // 开闸理由一句话:这是一个会往服务/HKLM/LogonUI 写东西的执行体的安装器,
    // 无信任根的"列出并可不校验地装"不是诚实降级,是拿机主的登录面赌上游手滑。
    require_official_digest: true,
    id: "crossdesk",
    // 本家 hanxi 零命中 ⇒ 无 Nav Title 可抄:取名 = 产品名 + 用途词(windterm「WindTerm
    // 终端」同族形状),用途词逐字取机主确认句「是那个远程桌面」(D57c)。
    name_cn: "CrossDesk 远程桌面",
    // 草案 §0/D57c 身份确认:`GET /repos/kunkundi/crossdesk` 2026-12-07 实测 200。
    source: Source::Github {
        owner: facts::REPO_OWNER.into(),
        name: facts::REPO_NAME.into(),
    },
    // ── 资产形制 ──
    // 唯一纳管形态 = Windows x64 便携 zip(实测名带 `v` 前缀段:
    // `crossdesk-win-x64-portable-v1.7.8-20261201.zip`;pick 的版本包含判据拿归一版本
    // "1.7.8-20261201" 做子串,命中无碍 —— 32 条成对行全配中,钉在测试)。
    // 天然排除:`crossdesk-win-x64-<tag>.exe`(安装版,D59 默认②不代管)、
    // android/ios/linux/macos/virtual-desktop 各平台行、以及 v1.6.0 行里那条
    // `crossdesk-ios-arm64-unsigned-v0.0.1-...zip` 的 0.0.1 命名噪声行。
    // **如实后果(钉判据)**:v1.2.3 之前的 23 条合法行只发过 exe(草案 §2),便携线
    // 对它们是"入列但无匹配资产"的诚实降级 —— 宁缺毋猜,不拿安装器冒充便携。
    asset: AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    },
    layout: Layout {
        // 版本目录 `versions/crossdesk/crossdesk_<ver>`(草案 §8 tree_prefix)。
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = 主程序,名字与版本无关(资产名里的版本段是**交付命名**,不是包内名;
        // 便携包内 exe 恒 `CrossDesk.exe` —— USER_GUIDE_EN.md:461/476/506 的 CLI 示例
        // 逐处都直呼 `.\CrossDesk.exe`)。
        anchor: facts::EXE_NAME.into(),
        // 便携 zip 内部目录结构**未实测**(草案 §10.2 诚实边界;本波未下载任何包文件)
        // ⇒ 不设第二锚点、不猜 fallback。
        fallback: None,
        // 必含件留空 = 只认锚点。事故 #146 纪律:中央目录未实测前**绝不照文档猜必含件**。
        required: Vec::new(),
        // false = 允许单层剥壳:包内布局未实测(同上),取本家族宽松侧;
        // 若真机发现 zip 恒平铺,本位维持 false 也零差异(剥壳只扫包装目录)。
        anchor_at_root: false,
    },
    process: ProcessRule {
        // exe = anchor = 进程名三处同值(草案 §8「anchor 与 process.exe 同名」)。
        exe: facts::EXE_NAME.into(),
        // 冷启动恒零参数(同族纪律;上游服务/unattended 类 CLI 词表一律**不进启动参数**,
        // 见 facts::SERVICE_WORDS 禁词闸)。
        args: Vec::new(),
        // 零环境注入:上游无机读 stdout 契约,hanxi 无本家账 ⇒ 不自创(注入实证清单
        // 只在 piik/recordly/ddnsgo/dbx,`bg-artifact/src/spec.rs::ProcessRule::env` 注)。
        env: Vec::new(),
        // 窗口类名/标题**零实证**(上游未公开窗口类,草案未载)⇒ None;
        // 唤窗走 PID 直唤 + 标题非空过滤(引擎基准面),不编匹配串。
        window_class: None,
        window_title_like: None,
        // 单实例锁名含动态 SID 段(`Global\CrossDesk.<SID>.<role>`,
        // single_instance.cpp:44-50)—— 声明位装不下字面量,留 None;
        // "它按用户隔离、不是全局锁"故 quirks 不置 SINGLE_INSTANCE_GLOBAL。
        mutex: None,
        // ── 唤窗形状(红线③;草案 §7「与 rustdesk 语义相反,不能照抄」)──
        // 上游二次启动 = 命中 per-user 锁 → **转发激活给已运行实例、自己退出**
        // (single_instance.cpp:60-62 + platform/instance_activation.h 激活接收器)
        // ⇒ 百工侧正确形状就是 SecondInstance(引擎再 launch 一次 exe),
        // **不许**声明 CopyData/NamedPipe/WinCommand 这些上游没有的信使协议,
        // 也**不许**演成"又起了一个常驻实例"(rustdesk 的 spawned-new 话术严禁抄入)。
        messenger: Some(Messenger::SecondInstance),
        // 不改道(草案 §8):安装版数据在 %LOCALAPPDATA%\CrossDesk、便携数据在 exe 旁
        // data/、无人值守在 %ProgramData% 私目录 —— 三处一律**只存路径不抄内容**,
        // 百工不代搬、不代选位置(替它选 = 替机主搬凭据,D48③ 在本家不适用的同一面)。
        data_relocate: None,
        // 宽限取引擎默认档:上游退出是优雅的(托盘 SDL_EVENT_QUIT;daemon 先 SetEvent
        // 等待、超时才 TerminateProcess,runtime_daemon.cpp:180-216),但**从外部**没有
        // 已实证的收口时长账 ⇒ 不自创档位(windterm 的 5s 是 hanxi 实证,本家无)。
        grace_ms: None,
        // 就绪判据留 None = 现形状装不下,**不是没有就绪面**:本家的真判据是
        // "主窗/托盘图标在场 + (被控时)52888 监听存活",前者 ReadyProbe 无窗因子
        // (openidea/windterm 同缺口),后者是端口因子但**只在该机开了被控时才听**
        // (端口占用还会改口,USER_GUIDE_EN.md:82)—— 填 require_port:true 会把
        // "没开被控的正常启动"判成不就绪,谎报;填 false 又拿进程冒充窗。TODO(契约轮)。
        ready_probe: None,
        // 家族基准档:引擎先投 WM_CLOSE、宽限耗尽 JobObject 兜底。诚实前提已钉在
        // [`facts::EXIT_MODEL`]:主窗 WM_CLOSE 在本家 = 藏窗(托盘型),所以"优雅段"
        // 大概率不收敛、实际以强杀收口 —— 这句实话放 quit_advisory,不放这里装优雅。
        quit_signal: QuitSignal::WindowClose,
        // 无 stdin 信令波,没有"杀完等收口"的一面可声明。
        settle_timeout_ms: None,
        // false:hanxi 无本家账,"不随宿主关"开关没有产品事实来源(§6.3 的 false 硬因
        // 家族里 nanazip 一条最接近:**无该面即不宣称**;翻向必须先有实证,不许顺手 true)。
        detached_ok: false,
        // GUI 子系统主程序,零窗口旗(CREATE_NO_WINDOW/HIDE_WINDOW 是 CLI 子进程面)。
        spawn_flags: SpawnFlags::empty(),
    },
    update: UpdateRule {
        // stable-only:本家列表行全部 flag=false(57 条实测),beta 行靠形状入列、
        // 不带预发布旗 ⇒ StableOnly 的"首条非 pre"取到的就是最新真实版本。
        radar: RadarPolicy::StableOnly,
        // 版本串无噪声要剔:归一化值 = tag 剥 v 全尾(日期段/重发段是版本身份本身,
        // 不是 "-win64" 类噪声;strip 它们会让重发行互相撞名)。
        strip_suffixes: Vec::new(),
    },
    // ── 怪癖位 ──
    // **EXTERNAL_INSTANCES 置位**:安装版(系统目录副本)+ 机主自下的便携副本都是
    // 真实的"外部在跑"形态 —— rustdesk 家族同款(external 双形态纳管,
    // spec-draft-b.md:108-130);外部实例与托管实例共用同一把 per-user 锁,
    // 引擎的 external 分档/唤回与强杀编排都吃这一位。
    // **不置 ELEVATE**:纳管的是便携版(asInvoker;提权需求只在安装版的系统写入段,
    // 而那条 D59 已裁"只探测不代管")。运行期被 UAC 拦时的如实降级归装配根。
    // **不置 SINGLE_INSTANCE_GLOBAL**:锁按 SID 隔离(facts::MUTEX_PATTERN)。
    // **不置 DATA_RELOCATE / HIDDEN_DEFAULT**:不改道(见 process.data_relocate 注);
    // 侧栏在册可见,无"默认隐藏"裁决。
    // **不置 NO_KILL_ON_EXIT**:JobObject 恒在(与 rufus/windterm 同判),
    // daemon 子进程随托管树收口;服务侧本来就不在树里 —— 见下。
    quirks: Quirks::EXTERNAL_INSTANCES,
    actions: vec![
        // 唤窗(第一动词):stopped/running/external 三档由引擎 Activate 分派,
        // "再 launch 一次 exe"即等价唤窗(上游转发激活,不产生第二常驻实例)。
        ToolAction {
            id: "open_window".into(),
            label: "打开窗口".into(),
            // WindowAppears:送达判据 = 主窗真在场(激活转发是上游自己完成的,
            // 百工对它只能对账窗口,不能信返回值 —— ProofClass 头注纪律)。
            proof_class: bg_artifact::spec::ProofClass::WindowAppears,
            // served 不写 = Wired:走引擎通用面 HostedCommand::Activate(与 openidea
            // 同形 —— 它的 SecondInstance 通道就是这么接线的,§6.7 第 3 条的"零消费点"
            // 账到 openidea 批准后已翻向;真机段未验收,归 D56 批 G-4 的真机清单)。
            title_for: vec![
                ("starting".into(), "启动中…".into()),
                ("running".into(), "唤起 CrossDesk 主窗口".into()),
                (
                    "external".into(),
                    "唤起已在运行的 CrossDesk 窗口(它的单实例锁会把这次启动转成激活请求,不会有第二个常驻实例)".into(),
                ),
                (
                    "stopped".into(),
                    "启动托管实例并打开主窗口".into(),
                ),
            ],
            ..Default::default()
        },
        // 结束外部实例(D23 声明位;三条资格判据逐条核对,同 windterm 注):
        // 1. EXTERNAL_INSTANCES 已置 ⇒ 这一页真会报 external;
        // 2. process.exe = "CrossDesk.exe" ⇒ 候选 pid 有坐标(服务侧两枚异名 exe
        //    天然不在枚举面 —— [`facts::is_service_side`] 的豁免是**结构性**的);
        // 3. has_main_window ⇒ "先请它自行退出、宽限耗尽才强杀"按引擎实况说,
        //    话术里不装优雅(见 quit_advisory 同一句实话)。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: bg_artifact::spec::ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 CrossDesk 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀；它带着活动远程会话时，强杀会立即断开这些会话。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会；目标以管理员运行时只能如实降级，百工不代提权。实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 CrossDesk 实例，请用「退出」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 CrossDesk 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 CrossDesk 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 CrossDesk 实例在场；你自己启动的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "CrossDesk 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // 导入本机已有 CrossDesk 便携目录:引擎通用面 importctl(windterm 同款申报);
        // **整树复制、只搬不读** —— 目录里可能装着 identity.json/password-key/连接记录,
        // 百工一个字节都不看(红线①,`facts::DATA_PATHS` 全表只存路径)。
        ToolAction {
            id: "import_local".into(),
            label: "导入本机 CrossDesk 目录".into(),
            proof_class: bg_artifact::spec::ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    "收纳本机已有的 CrossDesk 便携解压目录（含 CrossDesk.exe 的那一层）：数据随目录整体迁入托管，百工只复制不读取".into(),
                ),
                (
                    "stopped".into(),
                    "把现有解压目录收编为托管版本（整树复制，原目录一字不动）。建议先退出该目录里正在运行的 CrossDesk，避免复制到被占用的文件".into(),
                ),
                (
                    "running".into(),
                    "CrossDesk 正在运行，请先退出再导入（运行中的 exe 与数据文件被占用，拷贝必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 CrossDesk 实例在运行，请先退出再导入（它的目录可能正是你要导入的那一份）".into(),
                ),
            ],
        },
        // 「打开位置」:便携数据 data/ 就在落位目录内(与程序同根),这颗钮是机主迁出
        // 连接记录/身份文件的唯一路径(同 windterm 的「打开位置」定位)。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            // Unprovable:explorer 拉起不回话(airsnip/rufus/windterm 同律)。
            proof_class: bg_artifact::spec::ProofClass::Unprovable,
            ..Default::default()
        },
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            proof_class: bg_artifact::spec::ProofClass::Unprovable,
            ..Default::default()
        },
        // **不提供**:create_shortcut(无实证 RPC,装的是便携通道)、
        // open_config_dir(config_dir 为空串,见下方字段注,那颗钮没有目标)、
        // 任何服务/unattended 控制动词(facts::SERVICE_WORDS 禁词闸,红线②)、
        // 任何卸载执行/日志导出动作(红线④⑥;typed 的"卸载托管版本"走引擎通用面,
        // 不在此表 = 与全家族同形)。
    ],
    // 有主窗口(主窗 + 会话窗;驻托盘时主窗可唤回,USER_GUIDE_EN.md:166/180),
    // 且通道 hosts_process=true,唤窗面成立。
    has_main_window: true,
    // **false 是红线⑥的声明位**:上游日志面(含未脱敏导出 ZIP)一律不接进百工日志区;
    // GUI 子系统进程本也无 stdout 契约(frpc/piik 那两家的 stdout 面在本家不存在)。
    has_stdout_log: false,
    // **空串**:安装版数据在 %LOCALAPPDATA%\CrossDesk、无人值守在 %ProgramData% 私目录、
    // 便携数据在落位目录旁的 data/ —— 没有一枚"百工可代管的固定配置目录"。
    // 便携实例的数据门 = 「打开位置」(目录自包含);其余两处在 [`facts::DATA_PATHS`]
    // 只作路径登记,不进下发面(下发即入口,入口即越权 —— airsnip config.go:53-54 同律)。
    config_dir: String::new(),
    repo_url: facts::REPO_URL.into(),
    // 空 = 不提供快捷方式入口(便携通道不建;无上游/hanxi 实证)。
    shortcut_name: String::new(),
    // ── 落位/卸载通道 ──
    install_channel: InstallChannel::PortableZip(PortableZip {
        // 已装真相 = 版本目录锚点 exe(引擎通用面;不读注册表 —— HKLM 锚点只用于
        // **探测系统安装态**并披露,执行件在装配根)。
        proof: InstalledProof::DirAnchor,
        // 有进程托管面(便携解包直接跑 CrossDesk.exe,JobObject 管住 GUI+daemon 子树;
        // **服务侧两枚异名 exe 天然在树外**,不随宿主杀 —— 草案 §8 同句)。
        hosts_process: true,
        // 安装期不提权:解包只写托管根。与运行期两条轴(spec.rs 字段注原话)。
        requires_elevation: false,
        // 删落位目录即**净对系统而言** —— 但目录里装着便携 data/(连接记录与身份文件),
        // 后果写在 uninstall_advisory;CredMan 条目在系统里,本通道碰不到(官方自述
        // 可能残留,草案 §6),故本档不冒充"凭据也清了"。
        residue: Residue::DirOnly,
    }),
    // 常驻远程桌面不因闲退(会话类工具,rustdesk/flclash 同判;闲退 = 替机主断会话)。
    idle_policy: IdlePolicy::Never,
    // Never 档不巡检,本位无意义;false = 不自创判据。
    idle_requires_window_closed: false,
    // **不设功能下限**:草案没有"某版以下装了起不来"的功能断层实证;
    // v1.2.3 以前"仅 exe 无便携"是**通道适配**问题不是版本断层 —— 拿下限挡它
    // 就是把形状账记到数值轴上(piik/crossdesk 同判的轴分离纪律)。实际后果由资产闸
    // 如实降级为"无匹配资产"(钉在测试),整条 1.0/1.1 线仍诚实入列。
    min_version: None,
    // 进雷达:有版本面、无退订裁决(对比 piik 的刻意退订;草案未裁"不提醒",按现状 true)。
    // 如实账:beta 行 flag=false ⇒ 若机主停在 beta 线,雷达把最新稳定行当"可更新"是**正确**
    // 行为;若哪天列表顶端只剩 flag=false 的 beta 行,雷达会向 beta 提醒 —— 现行数据无此形。
    radar_opt_out: false,
    // **false**:托管实例(便携)数据随自己的版本目录走,与机主自装的安装版/另一份便携
    // 副本**不同源**(windterm 同口径);连带只发生在"同一把 per-user 锁"的运行态
    // (external 分档已如实分说),不在数据面。
    data_dir_shared_with_upstream: false,
    // 卸载确认框附注(红线①④的告知出口):删的是**含数据的托管目录**;
    // 系统安装版不在本通道手里,引导系统入口且点名"可能要求重启"(nsis:241-243);
    // purge 勾选**只登记不实施**;CredMan 条目可能残留 = 上游自述,不装"全清"。
    uninstall_advisory:
        "卸载只删除该版本的百工托管目录——目录内含便携数据 data/（连接记录与 LAN 身份文件随目录一并删除，不可恢复；如需保留，请先「打开位置」迁出）。凭据管理器中的 CrossDesk 条目不受影响，按官方自述可能残留，百工不读不删。系统「设置-应用」里的安装版不在本通道管辖：它会注销服务与登录解锁组件、可能要求重启，百工绝不代跑；「清理本地数据」选项只登记不实施。".into(),
    // 退出后果告示(在跑档必须先说的那句,`Spec::quit_advisory` 字段注的 piik 同律):
    // WM_CLOSE 在本家 = 藏窗(`facts::EXIT_MODEL`),所以实话是"大概率以强杀收口"。
    quit_advisory:
        "退出会断开 CrossDesk 的活动远程会话：主窗口收到关闭请求只会藏进托盘、不会退程序，百工因此默认先请它自行退出、宽限耗尽后以作业对象强制结束（含崩溃恢复 daemon 子进程）。已注册的系统服务与 crossdesk_service/crossdesk_session_helper 不在托管树内，不受影响、不会被顺带杀掉。".into(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "crossdesk",
    // hanxi 零命中 ⇒ 无 Nav Title:description 取材口径单独报主会话(任务书裁决)——
    // 逐字取仓库 API description 中文原句(去掉句尾「。」,D32 裁剪式;取证见
    // [`facts::REPO_DESCRIPTION_ZH`] 注),不引 hanxi、不自造。
    name_cn: "CrossDesk 远程桌面",
    kind: crate::registry::KindTag::Hosted,
    // 波次与 sysinfo/portkill 同判(D56 批准批次,记账级 wave:1)。
    wave: 1,
    aliases: &["crossdesk", "远程桌面", "yuancheng", "remote", "desktop"],
    hidden: false,
    // 分组取同族一手证据:hanxi catalog.go:490 rustdesk `Category: "network"`
    // (远程桌面属网络类;**不是 description 口径**,分组只是归类)。
    category: "network",
    description: facts::REPO_DESCRIPTION_ZH,
};
