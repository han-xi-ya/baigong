//! papertodo(PaperTodo 桌面便签)的声明面 —— D52 批 C 第三件,机主已批准。
//!
//! **实证基线(2026-12-06 重跑,`../hanxi/internal/modules/papertodo/` 逐文件读 + 上游
//! v3.40 的 README/源码/API 一手核对;数值单源在 `facts.rs`)**:
//! - **形态**:绿色**单文件裸 EXE**(self-contained 内嵌 .NET 10 / no-runtime 需系统运行时),
//!   便签数据 `data.json`、`data.backup.json`、图片库 `note-assets.lmdb`、`plugins/`
//!   **恒在 exe 同目录**(一手:`src/StateStore.cs:25-27,35-36` 用 `AppContext.BaseDirectory`
//!   拼路径、`src/NoteImageStore.cs:43` 同根;hanxi `version/manager.go:25,59` 同记)。
//!   ⇒ 与 rufus/mangodisk 同族走**裸 EXE 通路**(`AssetRule::InstallerOnly` +
//!   `InstallChannel::InstallerLaunch`,装配根 `install_bare_exe`,
//!   `crates/bg-modules/src/rufus/spec.rs:12-18` 已把这条通道的选型理由写全);
//!   与 quicklook/piik 的解包族**不是**一条路 —— 没有 zip 可拆,`Tree::install` 的解包分支
//!   对非 zip 直接拒(`bg-artifact/src/tree.rs:241-259`)。
//! - **有无窗:有**。纸片就是窗口(`src/AppController.cs:1160-1200` 的 Show/Hide 全部作用在
//!   窗口上),托盘常驻(`README.md:192`「PaperTodo 没有主窗口。托盘是唯一的全局入口」
//!   并 `:196`「双击托盘图标 —— 显示并拉回全部纸片」;`PaperTodo.csproj:4` `OutputType=WinExe` ⇒ GUI 子系统。
//!   **但"唤窗"不靠寻窗**:hanxi 的 OpenWindow/HidePapers 走的是**二次拉起带 show/hide 参数**
//!   的官方命令信使(`instance/instance.go:133-149`),不是 WM_CLOSE/WM_COPYDATA/枚举窗口
//!   (`service.go:376-418` 的分态原文)。⇒ `has_main_window: true`(有自有窗是事实)而
//!   `window_class`/`window_title_like` 都留空(填了就是给引擎一条 hanxi 从没走过的寻窗路)。
//! - **argv 词表(本家的前置)**:上游**有**公开命令行 —— v3.40 `README.md:203-221` 的
//!   「启动参数」段列出 `--show/--hide/--toggle/--new-todo/--new-note/--exit/--language`,
//!   源码本体 `src/StartupCommand.cs:90-95` 与 `:18-20`,并明写「参数可以省略 `--`」
//!   (`:217`)与「无参数再次启动则显示并拉回全部纸片」(`:221` + `App.xaml.cs:172` 的
//!   `Parse(args, StartupCommandKind.Show)`)。逐条出处与 hanxi 实际带过的三枚词见
//!   `facts::COMMANDS` / `facts::MESSENGER_WORDS`。
//!   ⇒ 结论分两半:**冷启动零参数**(`process.args = []`,实证见 `facts::COLD_START_ARGS`
//!   三条同向),词表只属**信使通道**(二次拉起),所以它进方言投影与判据,不进 `args`。
//! - **单实例/信使**:WPF 自建协议 —— 裸命名互斥体 `PaperTodo-SingleInstance-Mutex`
//!   (一手 `App.xaml.cs:49`;hanxi 探针 `instance/probe_windows.go:12-14`)判主,
//!   第二实例把自身 argv 经命名管道 `PaperTodo-SingleInstance-Activate` 转发给主实例后自退
//!   (`SingleInstanceHelper.cs:49-70,100-115`)。⇒ `Messenger::SecondInstance`,
//!   且因**无 `Global\` 前缀**(会话 Local 命名空间)不置 `Quirks::SINGLE_INSTANCE_GLOBAL`
//!   (quicklook/termora 同判据)。二次拉起的行为 = **不新建进程、不弹框、转发命令后自退**
//!   (`App.xaml.cs:50-54`),唤窗档因此是"命令送达 + 纸片回到眼前"而不是"多开一个副本"。
//! - **提权:没有**。v3.40 的 `app.manifest` 只有 DPI 两项,**没有
//!   `requestedExecutionLevel`** ⇒ 默认 asInvoker;hanxi 全包 `elevat|runas|740` 零命中。
//!   两条轴各记各的:`install_channel.requires_elevation = false`(装这一步不碰系统)
//!   与不置 `Quirks::ELEVATE`(应用本身不要管理员)同侧成立,装配根提权零消费点
//!   对本家**任何一条动作都不构成降级理由**(任务书引擎事实 3;`MODULES.md §6.3` 第 3 行)。
//!
//! **三条本家独有的拦路石(逐条实证,判据在 `tests/papertodo_spec.rs`)**:
//! 1. **卸载语义在两个套件里不是一回事**。hanxi 的 `Remove` 按**名单**删四件程序件、
//!    刻意留下数据(`version/manager.go:344-359`,前端承诺三处同文
//!    `papertodo.ts:164-170,303,309`);百工引擎的卸载是 `remove_dir_all`
//!    (`bg-artifact/src/tree.rs:328-344`)且没有方言钩子位(`bg-modules/src/trait_.rs`
//!    只有 kind/spec/update_check/rpc/on_session_*)⇒ **在本家 `Residue::DirOnly`
//!    等于连便签一起删**。这句话只能照实说(`uninstall_advisory`),不许把 hanxi 那句
//!    "卸载保留数据"抄过来 —— 抄了就是让机主丢数据(判据
//!    `deleting_the_managed_dir_deletes_the_notes`)。
//! 2. **固定单目录装不下**:hanxi 靠 `versions/papertodo` 单目录做到"升级不迁移数据"
//!    (`version/manager.go:57-64`),百工的版本目录名恒带版本段(`tree.rs:389-394`),
//!    `single_version_dir` 只在 NSIS 通道存在(`bg-artifact/src/spec.rs:1022-1028`)
//!    ⇒ 每个托管版本各一份 `data.json`,**切换版本 = 换一叠便签**。缺口归引擎,不由模块
//!    伪造"数据跨版本共享"(`facts::DATA_SHARED_ACROSS_VERSIONS`)。
//! 3. **变体轴与 win7 变体名**:上游一次发布挂两到三枚裸 EXE(实测 v3.40 三枚),
//!    hanxi 用锚定正则同时排除 `win7BestEffort`(`version/remote.go:56-61`),百工的
//!    glob 只有"前缀 + 末段后缀"两段(`bg-artifact/src/spec.rs:174-192`)⇒ win7 件同样命中
//!    `ASSET_SELF_CONTAINED`,挑中谁取决于资产数组顺序(实测 self-contained 在前)。
//!    同一条 glob 也表达不出"按变体挑包",no-runtime 那版今天没有远程下载入口 ——
//!    与 flclash/windterm 的 `version_gate`/`anchored_version` 最小改动建议同族,列汇报。
//!
//! **引擎事实三条的对账(`MODULES.md §6.1/§6.3/§6.5`)**:① 裸 EXE 按 `process.exe` 定名落位,
//! 本家 `layout.anchor` == `process.exe` == `PaperTodo.exe`,交付名与定名扩展名同族(都是
//! `.exe`);② `import_local` 声明 ⇒ `served = Wired` + `scope = Module`,兜底版本名只用
//! `imported-<sha256 前 12 hex>`(实现面 `bg-app/src/importctl.rs`);③ `requires_elevation`
//! 本家 false,与在册其余十三家同值(§6.3 全表口径)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof,
    InstallerLaunch, Layout, Messenger, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy,
    Residue, Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "papertodo",
    // hanxi `module.go:68` Nav Title「PaperTodo 便签」同词(与 catalog.go:344 的 Name
    // "PaperTodo" 差一枚用途词,与 description 不相等 ⇒ 过 registry 的形态闸)
    name_cn: "PaperTodo 便签",
    source: Source::Github {
        owner: facts::REPO_OWNER.into(),
        name: facts::REPO_NAME.into(),
    },
    // 裸 EXE:资产名含版本段与变体后缀(hanxi `version/remote.go:56-61` 的锚定正则;
    // v3.0.1 及更早的 `-compressed`/`-uncompressed` 命名不匹配 ⇒ 被名字本身挡下,
    // 不需要 min_version —— 见 facts::ASSET_LEGACY_SUFFIXES 与下方 min_version 注)。
    // 取 self-contained:零依赖那版,hanxi `service.go:30` 默认变体同值。
    asset: AssetRule::InstallerOnly {
        pattern: facts::ASSET_SELF_CONTAINED.into(),
    },
    layout: Layout {
        // 百工落位 = versions/papertodo/papertodo_<版本>/;hanxi 是 versions/papertodo 单目录
        // (facts::TREE_PREFIX 注的两套规则,差异后果见头注拦路石 2 与 uninstall_advisory)
        tree_prefix: facts::TREE_PREFIX.into(),
        anchor: facts::EXE_NAME.into(),
        // 单文件裸 EXE 没有包装层可剥(与 rufus 同判据,`rufus/spec.rs:57-59`),
        // 留 None 不填 fallback = 不给引擎一条不存在的剥壳路
        fallback: None,
        // 必含件只有锚点 exe 本身:DATA_FILES 那四件是**运行期产物**(用户写第一张便签
        // 才生成,一手见 facts::DATA_FILES 的 StateStore/NoteImageStore 落点),
        // 拿它们做拒装条件 = 全新安装一律装不上(事故 #146 同族:文档/数据名不许当闸)
        required: Vec::new(),
        anchor_at_root: false,
    },
    process: ProcessRule {
        exe: facts::EXE_NAME.into(),
        // **冷启动零参数**,三条同向实证(facts::COLD_START_ARGS):hanxi `instance.go:126-130`
        // 的 sup.Spec 只填 Version/Exe/DetachFromJob(内核确有 Args 位,supervisor.go:102)
        // + 原注 `:111`「无后台启动 CLI,启动语义即无参拉起」+ 上游 `App.xaml.cs:42` 空参数
        // = StartupCommandKind.None(正常启动)。词表属于信使通道,不属于拉起:
        // 在这里填 "show" 不会更正确(同一件事上游默认就做),填别的任何词都是编造。
        args: facts::COLD_START_ARGS.iter().map(|s| (*s).to_string()).collect(),
        // 零注入:hanxi papertodo 全包 `cmd.Env|Setenv|Env:` 零命中(facts::ENV_INJECTION_POINTS),
        // 上游也不读环境变量定数据路径(AppDataDirectory.cs 走 BaseDirectory)
        env: Vec::new(),
        // 两枚寻窗位都留空:hanxi 唤窗/收拢一律走命令信使(`instance.go:133-149`),
        // 从不枚举本家窗口;填了就是声明一条没人走的寻窗路(对照 rufus `spec.rs:84-90`
        // 的"#32770 太通用不许当主类名"同一条纪律)
        window_class: None,
        window_title_like: None,
        // 互斥体名是存活/就绪的权威句柄(hanxi `probe_windows.go:12-14,26-33` OpenMutex
        // 只申请 SYNCHRONIZE;一手 `App.xaml.cs:49`)。非 Global\ ⇒ 单实例域是会话级,
        // quirks 位不置(见下方 quirks 注),但声明位必须在:external 分档由它推导
        mutex: Some(facts::MUTEX_NAME.into()),
        // "第二实例即信使":上游抢不到互斥体就把 argv 经管道转发后自退
        // (一手 `App.xaml.cs:50-54` + `SingleInstanceHelper.cs:49-70`;hanxi 侧
        // `instance/messenger.go:15-28` 原注「生命周期刻意脱离进程治理:不 Wait、不进 Job、
        // Start 后即 Release」)。档位选 SecondInstance 而不是 NamedPipe{PIPE_NAME}:
        // 管道的服务端与载荷格式归上游(百工没有伪造帧的资格,`spec.rs:398-409` 的 CopyData
        // 禁令同理);管道名进 facts 供话术与取证,不进声明面当协议。
        messenger: Some(Messenger::SecondInstance),
        // **不改道**:上游没有任何把数据目录指走的开关(公开词表里只有界面语言那一条选项,
        // facts::COMMANDS 逐条可查),数据恒随 exe。hanxi 也因此从不改道,靠"固定单目录"
        // 保住数据连续性(`version/manager.go:57-64`)⇒ `Quirks::DATA_RELOCATE` 不置。
        data_relocate: None,
        // 3000ms = hanxi `instance/instance.go:26-29` 的 closeGracePeriod(高于家族基准 2s,
        // 原注「便签含图片库落盘稍重」),不是漏填默认档
        grace_ms: Some(facts::GRACE_MS),
        // 就绪 = 互斥体在场(单因子,句柄型):hanxi `service.go:27` 原注「冷启动就绪上限
        // (单实例互斥体出现)」+ `probe_windows.go:26-33`。`ReadyProbe` 只有
        // 进程名 ∧ 端口两因子(`bg-artifact/src/spec.rs:459-490`),装不下"句柄在场"
        // ⇒ 留 None 并指明判据由 `process.mutex` 推导(openidea/rufus 同档同判据)
        ready_probe: None,
        // **Immediate**:本家的优雅通道既不是 WM_CLOSE 也不是 stdin,而是**携 exit 的信使**
        // (hanxi `instance.go:96-104` SetQuitHook → `launchMessenger(s.Exe, "exit")`,
        // 原注「更干净且天然覆盖'优雅退出保存数据'」)。QuitSignal 只有三档,没有
        // "argv 信使"档(quicklook 的管道档同一处境,`quicklook/spec.rs:138,162` 的
        // 判据「填别的档就是演」):
        // - 填 WindowClose 是**双重假话**:上游 `App.xaml:4` `ShutdownMode="OnExplicitShutdown"`
        //   ⇒ 关窗不退出进程,白等一档 3s 宽限还顺手把机主的纸片全关掉;
        // - 填 StdinLine 需要 stdin 通道与 env 闸,本家两者都没有(WinExe GUI 子系统);
        // ⇒ Immediate 说的是"百工今天真做的事":不投信令、不耗宽限,直接整树终止,
        //   后果由 `quit_advisory` 承担(上游"写盘前自动快照备份"把最坏损失收到上一份快照,
        //   hanxi `instance.go:95-97` 原注)。exit 通道接上的那天翻回优雅档。
        quit_signal: QuitSignal::Immediate,
        // 无"已终止但账未收尾"的收口协程需要等(settle 位是 piik 的 stdin 波预留;
        // hanxi papertodo 的 wait 分类由内核完成,`instance.go:215-240`,没有第二道超时)
        settle_timeout_ms: None,
        // 「随百工关闭」开关存在且默认关(hanxi `store.go:19,28` + `service.go:415`
        // Detached: !GetFollowOnExit())⇒ 默认形态是**活过宿主继续常驻桌面**;
        // 本位是授权位不是默认值,装配根今天仍不调 `Guard::with_detached`
        // (`MODULES.md §6.3` 第 5 行)⇒ UI 不得据此出那颗勾
        detached_ok: true,
        // 空集 = 刻意不做窗口干预:hanxi `instance.go:124-125` 与 `messenger.go:19-21` 两处
        // 同文「刻意不设置 HideWindow 等窗口干预:PaperTodo 是 GUI 子系统程序,既不产生
        // 控制台窗口,且需保留其原版行为(零 fork 承诺)」⇒ 与 frpc/piik 的两旗档正相反
        spawn_flags: SpawnFlags::empty(),
    },
    update: UpdateRule {
        // 只认 stable:hanxi `version/remote.go:180` 把 draft/prerelease 与非规范 tag 一并剔除,
        // `check_update.go:17` 原注同口径;实测 21 条里预发布 2 条(v4.0.0-beta1/beta2)
        // ⇒ 红点绝不许因它们点亮(最新 GA 停在 v3.40)
        radar: RadarPolicy::StableOnly,
        // 无噪声后缀可剔:tag 形 `vX.Y[.Z]`(remote.go:52 plainTag),资产名里的版本段与
        // tag 只差一个 v,由引擎的 trim_start_matches('v') 对齐(bg-artifact/src/spec.rs:160)
        strip_suffixes: vec![],
    },
    // ── 怪癖位:一条置、五条不置,每条给出处 ──
    // **EXTERNAL_INSTANCES 置位**:hanxi 是五态词表且有专职 5s 轮询
    // (`instance/instance.go:15-24` StateExternal + `service.go:28,95-105` watchInterval
    // → RefreshExternal + `:386-398,444-452` external 分档回执 + `:466-468` Quit 明确
    // 「不越权终止(互斥体探测拿不到 PID)」+ 前端横幅 `papertodo.ts:264`)
    // ⇒ 这一页真会出现 external 态,而"支持强杀机主自起的副本"是百工新增动作(D23),
    //   由 terminate_external 补上。
    // **不置 SINGLE_INSTANCE_GLOBAL**:互斥体是裸名、会话 Local 命名空间
    // (facts::MUTEX_NAME 的 `probe_windows.go:12-14` 原注),与 rufus/bcu 的 `Global\` 档不同
    // (quicklook `spec.rs:202` 与 termora `spec.rs:111,184` 两条同判据先例);
    // 单实例这件事由 `process.mutex` 声明,不靠这一位。
    // **不置 ELEVATE**:上游清单无 requestedExecutionLevel(头注「提权」那条一手实证)
    // ⇒ 装配根提权零消费点对本家零影响。
    // **不置 DATA_RELOCATE**:没有任何改道手段,数据恒随 exe(见 process.data_relocate 注)。
    // **不置 HIDDEN_DEFAULT**:catalog.go:343-355 在册可见,启动即把纸片放上桌面
    // (`README.md:196` + `instance.go:111`)——它说的是"主窗默认隐藏",本家默认是显示。
    // **不置 NO_KILL_ON_EXIT**:JobObject 的 KILL_ON_CLOSE 恒在(hanxi `instance/prober.go:22-26`
    // 原文「PaperTodo 由内核启动后绑定 Windows Job Object(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE),
    // Hanxi 无论以何种方式退出(托盘退出/崩溃/强杀),内核都会连带终止 PaperTodo,杜绝孤儿驻留」;
    // 开关只切 SetAllowKillOnClose,不是"进程在作业圈外")。
    quirks: Quirks::EXTERNAL_INSTANCES,
    actions: vec![
        // ── 唤回纸片(hanxi 的 OpenWindow;show 命令信使)──
        // hanxi `service.go:376-418` 的四态原文:starting 不二次拉起(「会产生两个进程
        // 竞速单实例锁」)、external/running 都派 show 信使、stopped/failed 走冷启动
        // (`instance.go:133-141` 的 launchMessenger(exe, "show") + 上游 `ShowAllPapers()`)。
        // **served = Unwired(2026-12-06 实测两条,缺一不成立)**:
        // ① 装配根动词表没有 "open_window"(`bootstrap.rs` 的 hosted_action 只有
        //    open_dir/open_config_dir/open_repo/create_shortcut/set_active/uninstall/
        //    import_local/terminate_external,grep 实测),引擎通用面只有
        //    `HostedCommand::Activate` = 按 PID 直唤窗 —— 它唤得起某张纸片,
        //    但**不等于** show 命令的"找回散落/折叠的全部纸片"(上游效果集不同);
        // ② 真能送达 show 的那条通道是 `Messenger::SecondInstance`,而它在
        //    `crates/bg-app/src` 与 `crates/bg-process/src` **零消费点**(实测只有
        //    WinCommand 有,`bootstrap.rs:1086`/`guard.rs:838`/`importctl.rs:330`)
        //    —— ccswitch `spec.rs:236-240` 逐字同判据,接线那天翻回 Wired,UI 零改动。
        // 与 mangodisk/bcu 的 open_window Unwired 同档:声明"该有这颗钮",不摆假入口(档案 #32)。
        ToolAction {
            id: "open_window".into(),
            label: "唤回纸片".into(), // hanxi papertodo.ts:201 的 label 去 emoji
            // 送达判据:上游收到命令后回 ShowAllPapers,纸片回到眼前**可回读**
            // (窗在场是唯一对账事实;信使本身不回执,hanxi `messenger.go:22-29` 刻意不 Wait)
            proof_class: ProofClass::WindowAppears,
            scope: ActionScope::Module,
            served: ActionSupport::Unwired,
            title_for: vec![
                (
                    "running".into(),
                    "唤回全部纸片(show 命令)：把散落、折叠或挪到别的屏幕的纸片都找回当前桌面。这一步只补送命令，不会新起进程——上游的二次拉起会自己退出。".into(),
                ),
                (
                    "external".into(),
                    "检测到你自己启动的 PaperTodo 实例：show 命令同样送得出去（它拿的是同一套单实例协议），这一步绝不向它下停止或接管指令。要退出请在它的纸片顶栏或托盘菜单操作。".into(),
                ),
                (
                    "stopped".into(),
                    "启动 PaperTodo 并把纸片放上桌面（零参数冷启动 = 上游默认形态）。便签数据在它自己程序所在的目录里，百工不读取便签内容。".into(),
                ),
                (
                    "starting".into(),
                    "前一次拉起还在临界区，此刻不重复动作（上游允许多实例并存的话会撞单实例锁——hanxi service.go:386-388 同判据）。".into(),
                ),
                (
                    "failed".into(),
                    "上一次启动没成功（多为 no-runtime 版缺 .NET 10 桌面运行时）。先按「刷新」把状态读新，再按版本表里的变体提示处理。".into(),
                ),
                (
                    "absent".into(),
                    "还没装过 PaperTodo，没有纸片可唤回。".into(),
                ),
            ],
        },
        // ── 收拢纸片(hanxi 的 HidePapers;hide 命令信使)──
        // 出处:`service.go:431-457`(running/external 两档派 hide,其余档直接拒
        // 「PaperTodo 未在运行，无需收拢」)+ `instance/instance.go:143-149` +
        // 前端 `papertodo.ts:18,223-231`(adapter 把它挂在 reset 槽,不是 toolbar)。
        // **这条是方言自有动词**:引擎动词表没有 hide_papers ⇒ 未接线时落 `Module::rpc`,
        // 由 `mod.rs` 给"给人看的中文"拒语(`bootstrap.rs:514-516` 的「宁拒不假」口径),
        // 所以 served 必须 Unwired —— 让引擎下发一颗它路由不到的钮 = 假入口。
        // 与"新建纸片"那三档词(toggle/new-todo/new-note)同理不进动作面:上游公开它们,
        // 但 hanxi 没做对应 RPC,百工也不代做(替用户在桌面上造一张纸片超出"托管启停"边界)。
        ToolAction {
            id: "hide_papers".into(),
            label: "收拢纸片".into(),
            // 与 open_window 同一送达判据形状:命令不回执,效果是"纸片从桌面收走"= 窗可回读
            proof_class: ProofClass::WindowAppears,
            scope: ActionScope::Module,
            served: ActionSupport::Unwired,
            title_for: vec![
                (
                    "running".into(),
                    "收拢全部纸片（hide 命令）：纸片折进胶囊/托盘，进程继续常驻，数据不受影响。".into(),
                ),
                (
                    "external".into(),
                    "向你自己启动的那个实例送收拢命令（同一套单实例协议）；不接管、不终止它。".into(),
                ),
                (
                    "stopped".into(),
                    "现在没有运行中的 PaperTodo，无需收拢（hanxi service.go:453-454 同句拒语）。".into(),
                ),
                (
                    "absent".into(),
                    "还没装过 PaperTodo，没有纸片可收拢。".into(),
                ),
            ],
        },
        // ── 结束外部实例(平台级强杀钮,D23;与 hanxi 的 Quit 互斥)──
        // 出场判据两条都成立:`Quirks::EXTERNAL_INSTANCES` 已置 + `process.exe` 非空
        // (`bg-modules/tests/terminate_action.rs::should_have_terminate_button`)⇒ 在册即必须声明。
        // **hanxi 的 Quit 对 external 刻意不越权**(`service.go:459-468` 原文「互斥体探测拿不到
        // PID……请在 PaperTodo 纸片顶栏或托盘菜单中退出」)⇒ 这颗钮是百工新增的显式动作。
        // **served = Wired**:执行面是平台级 `bg-process::terminate` + `bg-win32::terminate`
        // (`bootstrap.rs:790-860` 的 terminate_flow 分支不看模块,mode 由界面那颗钮决定),
        // 与提权通路无关 ⇒ 不因提权零消费点降级。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(), // 钮名与 airsnip 那颗同词(话术闸逐字要它)
            proof_class: ProofClass::SyncReceipt,
            // scope 不写 = Module(宾语是"场上那个实例",与装了哪个版本无关);
            // served 不写 = Wired(判据见上方两条实测)
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 PaperTodo 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀——对便签而言这条只是向它的纸片窗投关闭请求，而 PaperTodo 是显式退出型程序（关窗不等于退出），所以这一步大概率走到强杀兜底。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。便签内容早已落盘在程序目录，强杀最坏回滚到上一份快照；实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 PaperTodo 实例，停它请走「退出」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的实例正在启动临界区；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 PaperTodo 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 PaperTodo 实例在场；你自己起的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "PaperTodo 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 导入本地副本(连便签数据一起收编进托管目录)──
        // hanxi `service.go:290-300`(运行中/外部态一律拒导入)+ `version/manager.go:377-438`
        // `ImportLocal`:**与 ccswitch/piik 的"只搬 exe"不同**,本家数据恒在 exe 同目录 ⇒
        // 必须整套迁移(原注 `:377-379`「否则用户便签被留在原地成为孤儿」),
        // 并要求源目录含 `PaperTodo.exe`、拒绝覆盖已有托管安装、拒绝源目录包含托管目录的自嵌套
        // (`:386-401`)。前端入口文案 `papertodo.ts:176-178`。
        // **served = Wired、scope = Module(任务书引擎事实 2 的硬口径)**:实现面
        // `bg_app::importctl::import`(`bootstrap.rs:663` 的 "import_local" 臂)递归复制整树;
        // 版本名取 PE FileVersion,读不到就落 `imported-<sha256 前 12 hex>`
        // (`bg-artifact/src/tree.rs::is_imported_token`;hanxi 同形:`manager.go:152-166`
        // 三级策略 meta tag → PE FileVersion → `vunknown-<日期>`)。
        // 标成 Version 会让 `requires_version` 先把没宾语的请求拒掉 ⇒ 反向谎报(§6.3)。
        ToolAction {
            id: "import_local".into(),
            label: "导入本地副本".into(),
            // SyncReceipt:导入是百工侧同步复制落账,版本目录出现新条目即可回读
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    "收纳本机已有的 PaperTodo 目录（须含 PaperTodo.exe）：便签数据与 exe 同目录，所以 data.json、图片库与 plugins 一起收编进托管目录，不留在原地成为孤儿".into(),
                ),
                (
                    "stopped".into(),
                    "收纳本机已有的 PaperTodo 目录（连同其中的便签数据一起迁入百工托管目录）；托管目录已有安装时先卸载再导入，百工不覆盖现有数据".into(),
                ),
                (
                    "running".into(),
                    "PaperTodo 正在运行，请先退出再导入（hanxi service.go:297-298 同判据：运行中的 exe 被系统独占，拷贝必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到你自己启动的 PaperTodo 实例，请先在它那一侧退出再导入（百工不接管外部实例，也不与它并存写同一份落位）".into(),
                ),
            ],
        },
        // ── 打开程序目录(唯一的数据直达口)──
        // hanxi `service.go:504-524` OpenDir 的原文口径:走 `explorer.exe <目录>` 而非
        // `AppService.OpenPath`,因为后者对文件对象是"执行"不是"打开"(markeron 事故教训,
        // `:504-506` 原注)。百工侧走字段带 `open_dir`(`host_view::BAND_SLOTS` 单源),
        // served = Wired(装配根确有 "open_dir" 臂,`bootstrap.rs:585,707-719`)。
        // **本家它比别家更重要**:便签数据就在这个目录里,它是卸载前唯一的迁出通道
        // (uninstall_advisory 的出口指向这里,判据同 windterm)。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            // Unprovable:explorer 拉起不回话(与 airsnip/ccswitch/termora 同档)
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "还没有装过 PaperTodo，没有目录可打开".into(),
                ),
                (
                    "stopped".into(),
                    "打开当前使用版本的目录——**便签数据就在这里**（data.json、图片库、plugins），卸载前请先把它复制到别处".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 创建桌面快捷方式(hanxi 一等动词)──
        // 出处:`service.go:528-538` `CreateDesktopShortcut` →
        // `plat.CreateDesktopShortcut("PaperTodo", exe, filepath.Dir(exe))`,
        // 前端 `papertodo.ts:330-333` 回执「桌面快捷方式已创建（指向托管安装）」。
        // ⇒ `shortcut_name` = "PaperTodo"(字面量取 hanxi 那一行,不是百工另起的名)。
        // **本家的快捷方式与"信使"恰好是同一枚 exe**:零参数双击 = 上游正常启动,
        // 若已有主实例在场,它会转发空参数(= show)后自退(一手 `App.xaml.cs:50-54` +
        // `App.xaml.cs:172`),因此不会多开一个副本;但要如实说清:双击起来的这个不在作业对象里。
        ToolAction {
            id: "create_shortcut".into(),
            label: "创建桌面快捷方式".into(),
            proof_class: ProofClass::SyncReceipt, // .lnk 由百工写盘、可回读(与 MUTATING_ACTIONS 同口径)
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可指向的程序（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "在桌面建一枚「PaperTodo」快捷方式，指向当前使用版本；用它启动的实例不经过百工托管（算外部实例，不随百工退出）".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 打开上游仓库页 ──
        // served = Wired:装配根有 "open_repo" 臂且真调 `bg_win32::shell::open_url`
        // (`bootstrap.rs:646-652`);地址取 hanxi `version/remote.go:36` 的同一枚值。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 不提供 open_config_dir:本家没有"第二个数据目录"——数据与程序同目录,
        // 直达口就是上面那颗 open_dir(声明两扇门指同一处 = 两套判据,rufus 同口径)。
        // 不提供 set_active/uninstall 的声明:类型化入口已覆盖(pump 的 install/uninstall/
        // refresh 折叠 + tree 的 active 指针链)。
    ],
    // 有自有窗(头注「有无窗」段的三条一手实证)。注意与 `window_class/window_title_like`
    // 留空不矛盾:那两位说的是"引擎按什么寻窗",hanxi 从不寻本家的窗;
    // 这一位说的是"这个进程的窗存在",terminate_external 的先礼后兵能不能投出去靠它。
    // **上游 README.md:192「PaperTodo 没有主窗口。托盘是唯一的全局入口」不是本位的反证**:
    // 那句讲的是"没有统一的程序主窗/设置枢纽(入口在托盘与胶囊)",而本位的判据是"该 PID 有没有
    // 顶层窗可供优雅信号"——纸片/胶囊/设置都是该 PID 的顶层窗(`AppController.cs:1160-1200`
    // 的 ShowAllPapers/HideAllPapers 直接作用在窗上)⇒ true。读成 false 会把 terminate 话术
    // 写成"没有窗口可投、当场强杀",而那在有一堆纸片窗的进程上是假话(判据在
    // `tests/papertodo_spec.rs::windowed_app_without_a_window_lookup`)。
    has_main_window: true,
    // **无 stdout 面**:`instance/instance.go:92` 的 Callbacks 只注册 OnState,没有 OnLog;
    // 内核原注「未注册时引擎不获取输出管道」(`packages/go/supervisor/supervisor.go:117-120`)。
    // 对照有管道的两家(frpc/piik,`bg-artifact/src/spec.rs` 的 has_stdout_log 字段注清单),
    // 本家与它们不同族 ⇒ 填 true 就是给日志区画一张没有内容来源的空壳。
    has_stdout_log: false,
    // **留空**:便签数据住在程序目录(facts::DATA_FILES),不存在 %APPDATA% 型第二落点;
    // hanxi 自己的偏好文件 `<状态目录>/papertodo.json`(store.go:12-16)只存变体与
    // followOnExit 两个开关,**不是**用户数据,不值得为它开一扇门。
    // 空串 = 数据目录卡不渲染(字段注纪律「不得拿空串去 explorer 撞运气」)。
    config_dir: String::new(),
    repo_url: facts::REPO_URL.into(),
    // 字面量取 hanxi `service.go:538` 的第一参数("PaperTodo"),不是百工另造
    shortcut_name: "PaperTodo".into(),
    // ── 落位/卸载通道 ──
    // 与 rufus 同族(裸 EXE 交付形态只有这条通路挂着 `install_bare_exe`,
    // `rufus/spec.rs:12-18` 的理由原样适用),但四条语义各按本家实情填,不照抄 douzy 档。
    install_channel: InstallChannel::InstallerLaunch(InstallerLaunch {
        // 已装真相 = 版本目录里的锚点 exe:hanxi `version/manager.go:116-148` ListInstalled
        // 按目录扫描 + `:363-372` ResolveExe 同款 stat,全程不读注册表(百工侧
        // `install_bare_exe` 写的正是这本账,`bootstrap.rs:2500-2518` 注)。
        proof: InstalledProof::DirAnchor,
        // 有进程托管面:JobObject 绑定的自有实例启停(`instance/prober.go:22-26`)
        hosts_process: true,
        // **装这一步不要管理员**:下载 + 复制到托管目录不碰系统;上游清单 asInvoker
        // (头注「提权」段)。填 true 会让装配根直接拒装(`bootstrap.rs:2279-2284`),
        // 与 Quirks::ELEVATE 是两条轴(§6.1/§6.3 口径,十三家现值全 false,本家同值)
        requires_elevation: false,
        // **DirOnly,但含义比别家重**:引擎删的是整个版本目录(tree.rs:328-344),
        // 而本家的便签数据就在这个目录里 ⇒ "删目录即净"在这里等于"连数据一起没"。
        // 这句必须落在 uninstall_advisory 里(头注拦路石 1),档位本身没有"删程序留数据"
        // 可选:DirKeepsRegistry/PackageUnregisterKeepCache/CacheOnly 三条说的都不是本家
        // 的事实(不写注册表、非包渠道、百工确实接管了安装)。
        residue: Residue::DirOnly,
        // 交还/落位前的最低断言 = PE MZ 魔数:hanxi `version/downloader.go:140-153`(消费点 `manager.go:296` 的 `checkMZMagic`) 同款链条
        // (包注 `version/manager.go:66-76` 的四层兜底:URL 精确拼接 → 官方 digest 或字节数
        // → MZ 魔数 → PE FileVersion 核对)。2026-12-06 实测 56 枚资产全带 digest,
        // 摘要这一路本家不需要降级。
        require_pe_magic: true,
        // 空 = 原样落位运行:本家不是"拉向导让用户手点"的形态,它是被 JobObject 托管的 GUI
        launch_args: String::new(),
    }),
    // **不退闲**:桌面便签是常驻环境型工具(hanxi `instance/prober.go:36-38` 原文
    // 「无空闲自动退出——桌面便签是常驻环境型工具，纸片不该因'无人点'被收走」;
    // 全模块 shouldIdleQuit 零命中)。与"有窗所以不闲退"无关,取值理由写在方言 idle.policy。
    idle_policy: IdlePolicy::Never,
    // Never 档不巡检,本位无意义;false = 不自创"窗关即闲退"的判据(与 quicklook/piik 同口径)
    idle_requires_window_closed: false,
    // **不设功能下限**,三条实证:
    // ① 语义不对:min_version 说的是"装了也起不来"(piik remote.go 的「宁拒不猜」),
    //    本家更早版本(v3.0.1 及以前)是**资产命名不同**被 hanxi 的列表闸剔除
    //    (`version/remote.go:199-202`「变体不齐不入列表」),不是功能断层;
    // ② 百工 glob 已复现同一淘汰集(facts::ASSET_LEGACY_SUFFIXES 那条注释的实测),
    //    拿时间快照冒充下限会把后来被补上规范命名的版本误伤(quicklook `spec.rs:412-424` 同判据);
    // ③ draft/prerelease/非规范 tag 已由 radar=StableOnly 与列表闸处理
    //    (hanxi `remote.go:180`)。
    min_version: None,
    // **进雷达**:hanxi 实现了 `extapi.UpdateChecker`(`module.go:100-107` 直调
    // `manager.CheckUpdate`,`version/check_update.go:27-48` 的"廉价承诺"契约:不写盘、
    // 不懒激活、只比版本号)⇒ 与 piik 的"产品裁决退订"正相反,本家没有退订理由
    // (上游发布节奏是月级:实测 v3.2 2026-08-04 → v3.31 2026-08-30 → v3.40 2026-10-20)
    radar_opt_out: false,
    // **不与上游共享数据**:托管实例的数据在它自己的版本目录里(facts::DATA_FILES 的
    // BaseDirectory 实证),机主自己双击跑起来的那个副本读的是**它自己**那份目录。
    // 填 true 等于许诺"托管侧改写会传导到你自装的副本"——恰是 hanxi 明令不碰的方向
    // (`service.go:459-468` 对外部实例不越权)。唯一真实的共享态是单实例互斥体与
    // 那份管道:同一会话里只能有一个主实例,不管数据在谁那儿。
    data_dir_shared_with_upstream: false,
    // **卸载确认框附注 —— 本家最要命的一句**。hanxi 侧的承诺是「只删程序、便签数据原地保留」
    // (`version/manager.go:344-347` 名单式删除 + `papertodo.ts:164-170,303,309` 三处同文),
    // 但百工引擎的卸载是整目录删除(`tree.rs:328-344`),而数据就在这个目录里
    // ⇒ **照抄 hanxi 那句就是让机主丢便签**(任务书点名的"这句话必须说准")。
    // 因此这句按百工实况写,并给出唯一在场的迁出通道(那颗 open_dir 钮,判据同 windterm):
    // 点名删掉哪些文件 + 不可恢复 + 先迁出。
    uninstall_advisory:
        "该版本托管目录将被整体删除，不可恢复。便签数据就在这个目录里——data.json（纸片与待办正文）、data.backup.json（它的快照备份）、note-assets.lmdb（图片库）、plugins/ 会一并删除，与 hanxi 侧「卸载只删程序、数据原地保留」的做法不同。请先按「打开位置」把这几件复制到别处，再卸载；重装或导入本地副本后把它们放回程序目录即可继续。".into(),
    // **退出告示(在跑档必须先说的那句)**:上游的优雅退出是 **exit 命令信使**(保存 + 快照),
    // 百工今天没接那条通道(QuitSignal 三档里没有 argv 信使档,见 process.quit_signal 注)
    // ⇒ 点「退出」实为整树终止。要说清两件事:① 最坏损失是"上一次快照之后的编辑",
    // 不是"全部便签"(hanxi `instance/instance.go:95-97` 的原注 + 上游
    // `StateStore.cs:35-36` 的 data.backup.json);② 与 hanxi 的回执口径差异
    // (`service.go:470` 「PaperTodo 已退出（便签数据已自动保存）」那句在本家不成立)。
    quit_advisory:
        "退出会结束 PaperTodo：桌面上的纸片全部消失，便签内容此前已自动落盘在程序目录，但最近一次快照之后的编辑可能随强杀丢失（百工今天走整树终止，上游官方的 exit 优雅命令尚未接线）。要恢复，重新按「启动」或「唤回纸片」拉起即可，数据原地不动。".into(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "papertodo",
    // hanxi `module.go:68` Nav Title
    name_cn: "PaperTodo 便签",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:英文原名/中文名/用途词(airsnip/rufus 同族口径;首词恒为 id 本身)
    aliases: &[
        "papertodo",
        "便签",
        "桌面便签",
        "bieqian",
        "note",
        "todo",
        "sticky",
    ],
    hidden: false,
    // hanxi `internal/app/catalog.go:346` **Category: "efficiency"**(实测值;
    // 与 `module.go:68` Nav 的 `Group: extapi.GroupEfficiency` 两处同组)
    // ⇒ 落「效率办公」栏(registry GROUP_META order 4)
    category: "efficiency",
    // hanxi `internal/app/catalog.go:345` 原句:「托管桌面便签 PaperTodo：双变体版本管理与
    // JobObject 启停，唤窗/收拢/退出走官方命令信使」
    // 按 registry.rs:29-46 的裁剪口径:取到最先出现的「：」为止,「：」后是子功能列举 ⇒
    // 裁完是下面这句(含空格、≠ name_cn,过 description 的形态闸)
    description: "托管桌面便签 PaperTodo",
};
