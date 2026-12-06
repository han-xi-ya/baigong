//! markeron 的声明面 —— 形状逐件照 `airsnip/spec.rs`（托管 + 信使方言）与
//! `ccswitch/spec.rs`（第二实例信使 + 未接线能力位），此处只登记本家不同的地方。
//! 事实与数值一律从 [`super::facts`] 读，本文件不抄第二份（单源纪律）。
//!
//! # 本家要钉死的四条红线（判据名逐条在 `crates/bg-modules/tests/markeron_spec.rs`）
//! 1. **推算位不许演成实测**（`drawing_report_always_self_reports_its_basis` +
//!    `parity_flips_only_for_the_own_running_instance`）:hanxi 的标注态是**我方 toggle
//!    奇偶推算**，原注直说「用户直接按快捷键会脱同步」（`models.go:3-4、:7`；
//!    `instance/instance.go:81、:146-148`）⇒ 百工侧每一帧 drawing 都必须带
//!    `measured:false` + 推算依据 + 失同步说明，且只有自有 running 档才有值。
//! 2. **信使 = 不受治理的一次性拉起**（`messenger_spec_is_second_instance_not_copydata` +
//!    `messenger_lifecycle_rows_are_the_three_hanxi_rules` +
//!    `toggle_without_seam_never_claims_completion`）:声明位
//!    [`Messenger::SecondInstance`]，**不声明** `Messenger::CopyData` ——
//!    hanxi 一行 WM_COPYDATA 都没写（`instance/messenger.go:19-27` 只拉进程），
//!    直投帧是路线裁决（仍未裁：`send_copydata` 今天还是 `NotWired`、零调用者）；
//!    本家走的二次拉起路线**已接线**（`bg_process::messenger::spawn_untracked` +
//!    `set_messenger` 注入 ⇒ `served: Wired`，2026-12-07 04:5x 主会话）；
//!    启动路径没跑到/非 Windows 时回执仍走缺件档，话术点名缺哪一枚
//!    （`facts::MESSENGER_MISSING`）——**这条档留着不是装样子，是留给真会走到的路**。
//! 3. **外部实例只甄别不接管**（`external_stop_never_kills_and_never_claims_a_kill` +
//!    `stopped_flag_is_not_a_kill_receipt`）:hanxi `service.go:400-403` 的 external 档
//!    「不越权强杀（互斥体探测拿不到 PID）：仅返回人性化指引」+
//!    `instance/instance.go:134-141` 把 `ErrExternal` 折成无操作成功。
//! 4. **停止没有优雅通道**（`quit_signal_is_immediate_because_zero_grace`）:
//!    hanxi `Stop()` 调 `sup.Stop(0)`，内核 `grace == 0` 直接跳过投递档
//!    （`supervisor/engine.go:291`）落 `job.Terminate(1)` 整树 ⇒
//!    [`QuitSignal::Immediate`] 是本家的实证档，不是兜底档。
//!
//! # 与在册两家的差异（别顺手抄）
//! - **openidea/ccswitch/bcu 的 `open_window` 在本家不存在**:hanxi markeron 的 RPC 面
//!   （`facts::HANXI_RPC_SURFACE` 十五颗，实测方法表）**没有 OpenWindow** ——
//!   本家的动作语义是"切换标注"，不是"显示主窗"（MODULES.md:55 同调）。
//! - **airsnip 的 WM_COMMAND 信使不适用**:本家的信使是上游单实例协议，
//!   百工侧等价动作 = 再拉一个实例（`facts::MESSENGER_LIFECYCLE`）。
//! - **`require_official_digest` 在这是 true**（crossdesk 之后第二家开非默认档）:
//!   实测 83/83 条便携资产带官方 SHA-256，而 hanxi 的下载链本来就是「缺失一律拒装」
//!   （`version/manager.go:175-180`）⇒ 开这道闸与上游事实同向，不是自创收紧。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, PortableZip, ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Source,
    SpawnFlags, Spec, ToolAction, UpdateRule,
};

use crate::registry::{CatalogEntry, KindTag};

use super::facts;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    // 上游一手:`version/downloader.go:21-22` repoOwner/repoName + `:32-33` RepoURL()。
    source: Source::Github {
        owner: facts::REPO_OWNER.into(),
        name: facts::REPO_NAME.into(),
    },
    // 便携 zip 单资产形制（同 Release 并挂的 msix/msi/setup.exe/dmg/tar.gz/latest.json
    // 共 16 枚必须被这道 glob 挡掉，逐条实测见 facts::MEASURED_SIBLING_ASSETS）。
    // **不用 PortableZipBareName**:实测 83/83 条便携资产名都带版本段（裸名 0 条），
    // "版本必须在名里"这重防错版硬门在本家完全成立 ⇒ 摘它没有依据（判据
    // `bare_asset_name_gate_is_measured_not_assumed`）。
    asset: AssetRule::PortableZip {
        pattern: facts::ASSET_PATTERN.into(),
    },
    layout: Layout {
        // hanxi `version/manager.go:25-26` 原注「版本树目录前缀（<root>/markeron_<version>，
        // 与历史布局 markeron_2.9.4 一致）」⇒ 带下划线（§6.7 第 6 条的包装层固定名口径）。
        tree_prefix: facts::TREE_PREFIX.into(),
        anchor: facts::EXE_NAME.into(),
        fallback: None,
        // 两件必含 = hanxi `checkPortableLayout`（`version/manager.go:298-307`）的原文判据:
        // exe 存在且非空 **∧** `markeron.portable` 在场（0 字节合法），缺一即拒装丢弃 staging。
        // 本波还额外实测了包体本身（zip 中央目录三件，见 facts 头注）—— 不是照抄注释。
        required: vec![facts::EXE_NAME.into(), facts::PORTABLE_MARK.into()],
        // **恒在根**（不是 airsnip 那种"根或单层包装目录"两档）:hanxi 直接
        // `os.Stat(filepath.Join(staging, exeName))`（`manager.go:301、:305`），
        // 且 2026-12-07 实测 v2.41.0 包体平铺无包装目录 —— 两证同向。
        anchor_at_root: true,
    },
    process: ProcessRule {
        exe: facts::EXE_NAME.into(),
        // **冷启动恒零参数**:hanxi `instance/instance.go:129` 的 `Args: e.specArgs`
        // 生产恒 nil（原注「生产恒 nil；仅真机冒烟注入」），无参即开标注 overlay。
        args: vec![],
        // **窗类留 None，标题声明**:一手证据 = 上游 `src-tauri/tauri.conf.json` 的
        // `app.windows[0]` = `{ label: "overlay", title: "MarkerOn", transparent: true,
        // skipTaskbar: true, visible: false }`（2026-12-07 raw 实测）。
        // ⇒ 「按标题找这一家的窗」是**有据的**：terminate 的优雅通道按自有 PID 枚举窗口，
        //    这一窗在场（Hidden 态也存在，`lib.rs:474` 在 setup 里就取 "overlay"）。
        //    所以本家落进 `terminate_action.rs::has_window_channel` 与
        //    `ui_navigation.rs::terminate_button_reaches_all_declaring_modules` 的
        //    **「有窗」一支**，话术必须写「默认先请它自行退出、宽限耗尽才强杀」。
        // **刻意不拿 `-sic` 填 window_class**:那是 WM_COPYDATA 收件用的隐藏消息窗
        // （`single_instance_win.rs:137-138`），不是可关的主窗 —— 拿它当目标会让
        //  引擎去撞一个没有窗口语义的消息窗（假目标）。类名只登记在 facts 供路线裁决用。
        // 如实记账:`window_title_like` 今天**没有执行面消费点**（实测 grep 只命中测试），
        // 本位的作用是"有窗台账"这件事本身；唤窗仍由 has_main_window:false 挡在门外。
        window_class: None,
        window_title_like: Some(facts::UPSTREAM_WINDOW_TITLE.into()),
        // 就绪与 external 分档的权威信号 = 命名互斥体（hanxi `instance/prober.go:5-8`
        // + `probe_windows.go:20-27` 只申请 SYNCHRONIZE）。就绪判据由 bg-process 从本位
        // 推导（openidea/bcu 同档；`ReadyProbe` 装不下"句柄在场"因子）。
        mutex: Some(facts::SINGLE_INSTANCE_MUTEX.into()),
        // 红线 2 的声明位。**不声明 CopyData**:dwData/载荷虽已一手实证
        // （`facts::SI_DW_DATA`/`COPYDATA_PAYLOAD_SHAPE`），但 hanxi 走的不是直投帧，
        // 而是让上游插件自己转发（`instance/messenger.go:9-27`）；在册 ccswitch/piclite
        // 那条"上游没公开就不声明"的理由在本家换了形状:上游公开了，但**投递路线未裁**
        // （`facts::DIRECT_FRAME_ROUTE_NOTE`），选零 fork 的同形路线。
        messenger: Some(Messenger::SecondInstance),
        // 便携模式的数据改道是**上游自己的标记文件**（包内 `markeron.portable`），
        // 百工不做 junction/env/argv 改道 ⇒ 无 data_relocate 可言。
        data_relocate: None,
        // grace 无意义（下一位是 Immediate），留 None = 家族基准 2s 也不参与。
        grace_ms: None,
        ready_probe: None,
        // **Immediate**:hanxi `instance/instance.go:136-137` 调 `sup.Stop(0)`，内核
        // `engine.go:291` 的优雅分支要求 `grace > 0` ⇒ 恒跳过，直接 `killSequence`
        // （`:300`、`:453-466` `job.Terminate(1)` 整树，含 WebView2 子进程树）。
        // 填 WindowClose 就是许诺一条上游与 hanxi 都没有的优雅通道。
        quit_signal: bg_artifact::spec::QuitSignal::Immediate,
        settle_timeout_ms: None,
        // 上游产品事实:「随 Hanxi 退出」开关默认 **false**（`store.go:17`），
        // `service.go:370` `Detached: !GetFollowOnExit()` ⇒ 默认独立运行、不随宿主死；
        // 只有开关为真时 `shutdown()` 才联动 Stop（`service.go:432-434`）。
        detached_ok: true,
        // 无注入面:`instance/instance.go:126-131` 的 `sup.Spec` 不填 Env，
        // hanxi markeron 全包 env 注入零命中 ⇒ 继承父环境。
        env: vec![],
        // **空集 = 不加无窗旗**:hanxi 两处同文刻意不设 HideWindow
        // （`messenger.go:17-18`、`instance.go:124-125`「MarkerOn 是 GUI 子系统程序，
        // 既不产生控制台窗口，且需保留其原版行为（零 fork 承诺）」）。
        // 如实登记:百工 `bg_win32::process::spawn` 恒置 CREATE_NO_WINDOW
        // （`process.rs:207-209`），对 GUI 子系统 exe 应无行为差异，但**未真机实测**
        // ——这条挂在交付汇报的未证实项，不许在这里当成已对齐。
        spawn_flags: SpawnFlags::empty(),
    },
    update: UpdateRule {
        // 实测 151/151 条 prerelease=false ⇒ StableOnly 与上游事实无冲突（不是自创收紧），
        // 且它把"未来某条滚动 tag"挡在雷达外;hanxi 实现了 `extapi.UpdateChecker`
        // （`module.go:103-107` 直调 `manager.CheckUpdate`）⇒ 进雷达（radar_opt_out false）。
        radar: RadarPolicy::StableOnly,
        // tag 逐字即版本（^vX.Y.Z$），没有 piik/openidea 那种需要剥掉的形态后缀。
        strip_suffixes: vec![],
    },
    // **只置 EXTERNAL_INSTANCES 一枚**:
    // - EXTERNAL:状态机有 external 档（`instance.go:36-42`）、5s 轮询互斥体校正
    //   （`service.go:29、:94`）、GetStatus 每次先 RefreshExternal（`:316-323`）⇒ 真会报;
    // - 不置 ELEVATE:hanxi markeron 全包 elevate/runas/740/管理员 **零命中**（实测 grep），
    //   上游是绿色便携;
    // - 不置 SINGLE_INSTANCE_GLOBAL:互斥体名 `{id}-sim` 无 `Global\` 前缀
    //   （`single_instance_win.rs:139` 裸名 CreateMutexW）⇒ 会话内单实例，跨会话不共享;
    // - 不置 DATA_RELOCATE:见 process.data_relocate 注;
    // - 不置 HIDDEN_DEFAULT / NO_KILL_ON_EXIT:托管实例默认随关（Job 位由 followOnExit 反相）
    //   且无常驻隐藏窗判据。
    quirks: Quirks::EXTERNAL_INSTANCES,
    actions: vec![
        // ── 本家特有的那颗:切换标注 ──
        // 语义出处 hanxi `module.go:52-58` 原注「语义刻意取"切换"而非"启动"」+
        // `service.go:330-387` 的三档编排；钮面文案取 `markeron.ts:72-90` 的六态矩阵。
        // **proof_class = Unprovable**（不是 WindowAppears）:百工没有可对账的外部事实 ——
        // 上游公开的只有单实例消息窗，标注 overlay 的类名**未实证**，而 hanxi 自己也是拿
        // 奇偶推算充当回执（`models.go:3-4` 明说"不对外承诺精确状态"）。
        // 拿"无法确认送达"当默认档，正是这条红线的正确形状（`ProofClass::phrase` 五条
        // 都不含"成功"二字）。
        // **served = Wired**（2026-12-07 主会话接线）：引擎件 = `bg_process::messenger::spawn_untracked`
        // （不挂起、不进 Job、句柄立即 drop），接缝由 `bootstrap::wire_native` 注入，
        // exe 由 `Command::Module` 那一支补进 args（当前版本路径只有装配根拿得到）。
        // `proof_class` **仍是 Unprovable**：拉起信使 ≠ 确知标注切换成功（上游主实例自己翻态，
        // 用户按快捷键还会让推算位脱同步，`instance.go:81` 原注）——接线只买到"发得出"，
        // 没买到"确得知"，这一位不许跟着翻（与 rufus/bcu 提权位、ccswitch 唤窗位同一纪律）。
        ToolAction {
            id: "toggle_annotate".into(),
            label: facts::TRAY_COMMAND_LABEL.into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Wired,
            // 百工的 `title_for` 只能按**实例状态**给话术，画不出 hanxi 那种
            // `state × drawing` 的六态钮（`markeron.ts:6-8` 原注正是这条形状不匹配:
            // hanxi 因此把钮走 `#primary-action` 槽）。⇒ 这里刻意**不写**
            // 「开启标注 / 退出标注」这种依赖推算位的定值文案（那会把推算演成事实，
            // 判据 `title_for_never_bakes_the_parity_into_a_label`）。
            title_for: vec![
                (
                    "running".into(),
                    "向百工自己启动的 MarkerOn 发一次标注切换。注意:标注态是奇偶推算，用户直接按 Ctrl+Shift+D 会让它脱同步，百工没有回读通道；引擎的「一次性拉起」件接线后这颗钮才出现。".into(),
                ),
                (
                    "external".into(),
                    "向你自己启动的 MarkerOn 发一次标注切换（借任一已装版本的 exe 当信使）；外部实例的标注态百工一概不知，失败时会指引你用 MarkerOn 自己的快捷键。".into(),
                ),
                (
                    "stopped".into(),
                    "启动 MarkerOn 到后台运行（hanxi 口径:冷启动只运行、不自动落笔；要开始批注，再点一次或按 Ctrl+Shift+D）。".into(),
                ),
                (
                    "failed".into(),
                    "上次启动/运行异常，重新拉起一个托管实例（就绪上限 20 秒，超时话术点名 WebView2 Runtime）。".into(),
                ),
                (
                    "starting".into(),
                    "自有实例正在启动（等互斥体出现，≤20 秒）；这颗钮要等它就绪才谈得上切换。".into(),
                ),
            ],
            // scope 不写 = Module:宾语是整个模块（与装了哪个版本无关，信使用"任一已装 exe"）。
            ..Default::default()
        },
        // ── 百工新增:结束外部实例（D23 平台件，同 airsnip/openidea/frpc/papertodo） ──
        // 出场条件判据在 bg-app（`pump::apply_overviews` 的 external ∧ pid 在场），
        // 本家**有资格**挂这颗的三条:quirks 置了 EXTERNAL_INSTANCES、`process.exe` 已声明
        // （圈外候选按进程名 `MarkerOn.exe` 枚举）、目标身份可由 terminate 的令牌复核。
        // 话术按 frpc 那条口径改写过:百工没有 MarkerOn 的窗类台账（只有上游公开的单实例
        // 消息窗类名，且它不是可关的主窗）⇒ **不许写"会先请它自行退出"**，
        // 能不能靠关窗请动它以回执为准（判据 `terminate_title_makes_no_grace_promise`）。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 MarkerOn 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。百工侧的窗台账只有上游公开的那一枚标注覆盖层窗（标题 MarkerOn，初始隐藏），所以「请它自行退出」能不能真的请动没有实测过——实际走到哪一档以回执为准。正在标注时屏幕覆盖层会随它消失。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 MarkerOn 实例，停它请走「停止」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 MarkerOn 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 MarkerOn 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 MarkerOn 实例在场；你自己启动的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "MarkerOn 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己启动的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 引擎面动词，逐条对 hanxi 的 RPC 面（`facts::HANXI_RPC_SURFACE`） ──
        // hanxi markeron **有** CreateDesktopShortcut（`service.go:504-515`，名字面量
        // "MarkerOn 标注"）与 OpenRepository（`:528` 起）、SetActiveVersion（:287）、
        // RemoveVersion（:265）⇒ 这四颗进声明面。
        // **不进声明面的三颗**（与 airsnip/bcu 不同，理由各按本家实证）:
        // - `open_config_dir`:hanxi 没有这颗 RPC，且本家没有第二数据目录（数据在版本目录内）;
        // - `import_local`:hanxi markeron 没有导入本地包的链（只有 DownloadVersion），
        //   无实证不声明;
        // - `hide/quit` 之类:通用启停由引擎托管面承担，不占动作位。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            proof_class: ProofClass::Unprovable,
            // 本家的 open_dir 不只是"看一眼":标注配置、日志与 WebView 缓存就在这个版本
            // 目录的 `data\` 里（实测包内 README 第 3 条），而卸载是整目录删除 ⇒ 这颗钮是
            // **唯一迁出通道**，uninstall_advisory 的指引指向它（papertodo 同形判据）。
            title_for: vec![(
                "stopped".into(),
                "打开这个版本的托管目录——标注配置、日志与 WebView 缓存都在里面的 data 子目录，卸载会连它一起删".into(),
            )],
            ..Default::default()
        },
        ToolAction {
            id: "open_repo".into(),
            label: "上游仓库".into(),
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        ToolAction {
            id: "set_active".into(),
            label: "设为使用版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            // hanxi `service.go:286-301` 先 `ResolveExe` 校验已安装再落账；空 activeVersion
            // = 未指定，冷启动自动回退最新已装（`store.go:10-16`、`service.go:440-459`）。
            title_for: vec![(
                "stopped".into(),
                "设定下次启动使用的版本（未设定时冷启动自动取最新已装）".into(),
            )],
            ..Default::default()
        },
        ToolAction {
            id: "uninstall".into(),
            label: "卸载此版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            ..Default::default()
        },
        ToolAction {
            id: "create_shortcut".into(),
            label: "创建快捷方式".into(),
            proof_class: ProofClass::SyncReceipt,
            ..Default::default()
        },
    ],
    // **false**:hanxi 的 RPC 面没有 OpenWindow（`facts::HANXI_RPC_SURFACE` 十五颗里没有它），
    // 唤窗语义由 toggle_annotate 承担（airsnip 同型判据）。上游主窗/overlay 的类名未实证，
    // 填 true 等于给 UI 画一颗"打开窗口"的空壳钮。
    has_main_window: false,
    // 无 stdout 面:hanxi markeron 全包 StdoutPipe/StdinPipe **零命中**（实测 grep），
    // 引擎回调只注册 OnState（`instance/instance.go:62-66`）⇒ 日志区没有内容来源。
    has_stdout_log: false,
    // 留空:数据住在托管版本目录内的 `data\`（实测包内 README 第 3 条），
    // 不存在 %APPDATA% 型第二落点（删掉 markeron.portable 才回到系统目录，那是上游行为，
    // 不是百工登记的落点）。空串 = 数据目录卡不渲染，出口由那颗 open_dir 承担
    // （papertodo `config_dir: String::new()` 同判据）。
    config_dir: String::new(),
    repo_url: facts::REPO_URL.into(),
    shortcut_name: facts::SHORTCUT_NAME.into(),
    install_channel: InstallChannel::PortableZip(PortableZip {
        // 已装真相 = 版本目录锚点 exe:hanxi `ListInstalled` 按 `<root>/markeron_<ver>` 扫目录
        // + `ResolveExe`（`manager.go:96-114、:264-270`）stat 同一件，全程不读注册表。
        proof: InstalledProof::DirAnchor,
        // 锚点 exe 就是被 JobObject 绑定的托管进程（`instance.go:16-19` 包注）。
        hosts_process: true,
        // 下载+解包落位不碰系统；上游绿色版无 manifest 提权要求（hanxi 侧 elevation 零命中）。
        // 填 true 会让装配根直接拒装（`bootstrap.rs:2279-2284`），与 Quirks 是两条轴。
        requires_elevation: false,
        // 引擎删的是整个托管版本目录 ⇒ 目录里的 data 一并没（这条的**后果**写在
        // uninstall_advisory，不是写在这里的档位名:档位没有"删程序留数据"这一档，
        // 因为本家确实接管了安装、不写注册表、也不是包渠道）。
        residue: Residue::DirOnly,
    }),
    // **不退闲**:hanxi markeron 全包 `shouldIdleQuit` **零命中**（实测 grep），
    // 状态机也没有 idle 档（`instance.go:36-42`）;屏幕标注是"开着就在工作"的环境型工具，
    // 闲退等于把用户正在用的覆盖层收走。与 ccswitch 的 180s 阈值档是两回事。
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // **不设功能下限**:hanxi markeron 无 minHostedVersion（实测零命中），
    // 更早版本是被"没有便携资产 + tag 非纯 x.y.z + 改名史 MarkOn_/ZoomIt.Annotator-"
    // 三条命名事实挡在取包闸外（实测最旧 8 条 release 的资产名逐字在册），
    // 不是"装了也起不来"的功能断层 ⇒ 拿下限挡它们会误伤整条版本线。
    min_version: None,
    // 见 `facts::TAG_GATE_GAP`:hanxi 有 `^vX.Y.Z$` 正则闸（`downloader.go:43-44、:178`），
    // 引擎的 glob 说不出段数/数字段（`bg-artifact/src/spec.rs` 的 tag_glob 字段注原话），
    // 而 2026-12-07 实测 151/151 条 tag 已合规 ⇒ 留 None，缺口进 R 条目，不私造第二套闸。
    tag_glob: None,
    // **开闸（hanxi 同口径）**:hanxi 的下载链本来就"缺官方摘要一律拒装"
    // （`version/manager.go:173-180` 原文），实测 83/83 条便携资产带 GitHub API 的
    // `sha256:<hex>`（本机对 v2.41.0 的下载件做过 `sha256sum` 全等复核）⇒
    // 填 true 不淘汰任何一条今天可装的版本，只是把"无校验安装"这条路彻底焊死。
    require_official_digest: true,
    // hanxi 实现 `extapi.UpdateChecker`（`module.go:103-107`）⇒ 进雷达。
    radar_opt_out: false,
    // **false**:托管实例读写自己版本目录里的 `data\`，机主双击跑起来的那份副本读
    // 的是**它自己**的目录 ⇒ 填 true 等于许诺"托管侧改写会传导到你自装的副本"。
    // 唯一真实共享的是单实例互斥体（同一会话只有一个主实例，不管数据在谁那儿）——
    // 这条恰好是 external 档存在的原因（`instance/prober.go:5-8`）。
    data_dir_shared_with_upstream: false,
    // **本家最要命的一句**（与 papertodo「删目录=删便签」同族）:实测包内 README 第 3 条
    // 逐字「配置、日志与 WebView 缓存写在本目录下的 data\ 文件夹」+ 第 4 条
    // 「请保留同目录下的 markeron.portable 标记文件（删除后会改回写入系统目录）」，
    // 而百工的卸载是整目录删除、hanxi 的 RemoveVersion 也只删这个版本目录
    // （`service.go:264-284`）⇒ 卸载即连标注配置一起没，这句必须说在前面。
    // 另外点名一条上游口径与百工的结构性冲突:README 第 6 条的升级姿势是"覆盖 MarkerOn.exe、
    // 保留 data\"，而百工按版本隔离落位 ⇒ 每个版本各一份 data，切换使用版本=切换配置。
    // 这条冲突不由方言层偷偷选边，已列为机主裁决项。
    uninstall_advisory:
        "该版本的托管目录会被整体删除，不可恢复。标注配置、日志与 WebView 缓存就在这个目录的 data 子目录里（上游便携模式的落点），会一并删除；正在运行的版本先停止才能卸载，外部自行启动的实例不受影响。想留下批注设置，先按「打开位置」把 data 目录复制到别处，重装后放回新版本目录即可继续。注意:百工按版本隔离落位，每个版本各有一份 data，切换使用版本等于换一份配置——与上游「覆盖 MarkerOn.exe、保留 data\\」的升级姿势不同。".into(),
    // **退出告示（在跑档必须先说的那句）**:本家的停止是零宽限整树强杀（hanxi `Stop(0)`
    // 同口径，见 process.quit_signal 注），没有"先请它自己退出"这一步;
    // 上游是否已把笔迹落盘百工无从回读 ⇒ 不许写"数据已保存"（那是档案 #32 的形状），
    // 也不许写"已优雅退出"。
    quit_advisory:
        "停止会整树终止 MarkerOn（连同它的 WebView2 子进程），这是上游与 hanxi 的既有姿势——百工侧没有优雅退出通道，宽限窗口为零。正在标注的内容是否已经落盘由 MarkerOn 自己决定，百工没有回读通道，所以这句只保证「进程已结束」，不保证批注已保存。想让改动稳落地，先按 Ctrl+Shift+D 退出标注再停。外部自行启动的实例不在这条路里：它只能由你在 MarkerOn 托盘里退出。".into(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::HANXI_ID,
    name_cn: facts::HANXI_NAME,
    kind: KindTag::Hosted,
    // 波次与在册托管各家同判（D52 批准批次，记账级 wave:1）。
    wave: 1,
    // 搜索别名是**百工自造**（hanxi 无 MODULE_ALIASES 表，实测 navigation.ts 只有
    // 分组与图标两处）;同先例 piclite `spec.rs:608`、crossdesk `spec.rs:339`。
    aliases: &[
        "markeron",
        "标注",
        "批注",
        "屏幕标注",
        "biaozhu",
        "annotate",
    ],
    hidden: false,
    category: facts::HANXI_CATEGORY,
    // 按 `registry.rs:26-45` 的「：」裁剪口径取首段（`facts::ENTRY_DESCRIPTION`）。
    description: facts::ENTRY_DESCRIPTION,
};
