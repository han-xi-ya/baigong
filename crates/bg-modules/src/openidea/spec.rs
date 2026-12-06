//! openidea:GitHub 单仓库,stable 与 nightly 同仓(nightly = prerelease 标签
//! `v0.1.57-nightly.20261202.2` 形态)。仓库身份 2026-12-03 实证:
//! `api.github.com/repos/l0ng-ai/openidea` → HTTP 200;
//! 曾写的 `openidea-ide/openidea(-nightly)` 双双 404,已纠正。
//! 通道口径照 hanxi `version/remote.go:233-238`:下载列表 stable 与 nightly 同列,
//! **更新雷达只认 stable**,nightly 不普遍点亮(D11)。

use async_trait::async_trait;
use bg_artifact::spec::{
    ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout, Messenger,
    PortableZip, ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Source, Spec, ToolAction,
    UpdateRule,
};

use crate::registry::CatalogEntry;
use crate::trait_::{Module, ModuleKind};

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "openidea",
    name_cn: "OpenIDEA",
    source: Source::Github {
        owner: "l0ng-ai".into(),
        name: "openidea".into(),
    },
    asset: AssetRule::PortableZip {
        pattern: "openidea*windows*x64*.zip".into(),
    },
    layout: Layout {
        tree_prefix: "openidea_".into(),
        anchor: "openidea.exe".into(),
        fallback: None,
        // hanxi openidea 只按锚点定位(EXE 双锚是 paseo 那条,不适用),留空;
        // IDE 包体量大,真要自检须按上游真实 zip 中央目录实测后再加(事故 #146)
        required: Vec::new(),
        // 包装目录靠 tree_prefix="openidea_" 收割 ⇒ 两档定位,无"恒在根"硬判据(airsnip
        // manager.go:382 同族语义),flclash 那条 anchor_at_root:true 不适用
        anchor_at_root: false,
    },
    process: ProcessRule {
        exe: "openidea.exe".into(),
        args: vec![],
        window_class: None,
        window_title_like: Some("OpenIDEA".into()),
        mutex: None,
        // **信使面取证(2026-12-05 读 hanxi 源码定案,DECISIONS D41)**:唤窗**不是** WM_COPYDATA。
        // hanxi `openidea/instance/messenger.go:10-30` 的做法是**同路径再拉一个实例**当信使:
        // tauri-plugin-single-instance 捕获第二实例后,由**上游自己**经 WM_COPYDATA 把首次参数
        // 转发给主实例,回调无条件 show+focus —— dwData/载荷是上游私有,百工没有伪造它的资格。
        // `probe_windows.go:52-53` 也只有 FindWindowW + IsWindowVisible,全模块**无端口探活**
        // (旧稿注记「端口探活」与旧声明 `CopyData{0x8000}` 同属未取证的字面量,一并作废)。
        // 生命周期红线:信使**不经 Guard、不进 Job、Start 后即 Release**(见 spec 变体注)。
        messenger: Some(Messenger::SecondInstance),
        data_relocate: None,
        // 监督面取默认:grace_ms None = 家族基准 2s(openidea/instance/instance.go:30,
        // 与 airsnip/flclash 同档);quit_signal WindowClose = 家族基准(自有主窗在场,
        // 投 WM_CLOSE 是真通道而非空转,与 has_main_window:true 自洽);
        // env 空(hanxi 无注入面)、spawn_flags 空集(有窗 IDE 不需要无窗旗)
        // **ready_probe 留 None = 现形状表达不了它的就绪判据,不是"GUI 无就绪面"**
        // (纠正早期稿的说法):`openidea/service.go:29` `readyTimeout = 20 * time.Second`
        // 「冷启动就绪上限(**单实例互斥体出现**)」→ `:452` `engine.WaitReady(readyTimeout)`
        // → `instance/instance.go:198-200`「WaitReady 阻塞等待 OpenIDEA 主实例就绪
        // (单实例互斥体出现)」;超时话术 service.go:457 还点名"请确认已安装 WebView2 Runtime"。
        // 即第三类因子:**句柄/互斥体在场**,既不是进程名也不是端口 LISTEN
        // (airsnip/flclash 是进程单因子,piik 才是进程 ∧ 端口双因子)。
        // TODO(契约轮):ReadyProbe 若要覆盖 openidea 这类模块,需增"mutex 在场"因子;
        // 本轮不加位(引擎侧尚无消费点),而 `ProcessRule::mutex` 已是该句柄的声明位——
        // 就绪判据可由 bg-process 从 mutex 直接推导,别在 ReadyProbe 里抄第二份名字。
        ready_probe: None,
        // **detached_ok = true**(纠正早期稿的 false:与源码不符)——
        // `openidea/service.go:449` `Start(... Detached: !s.store.GetFollowOnExit())`、
        // `:507` 仅开关为真才联动关、`:569-570 GetFollowOnExit`
        // 「返回"随 Hanxi 退出一起关闭"开关值(默认 false)」+ SetFollowOnExit(:576 一带)。
        // 即上游产品事实是"可以不随宿主关",spec 必须授权这条 Job 变体
        // (执行面 TASKS-PIIK.md §2 #11);airsnip/flclash 同形,frpc 是唯一无此道的一家。
        detached_ok: true,
        ..Default::default()
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec!["-windows-x64".into()],
    },
    quirks: Quirks::EXTERNAL_INSTANCES,
    // ---- 以下为本轮能力声明(T-C),逐条注 hanxi 出处 ----
    // hanxi 侧唯一模块级动词 = 唤窗:RPC `OpenWindow`(openidea/service.go:413),
    // 前端钮面 openidea.ts:79「🗔 打开窗口」(emoji 不带入)。
    // hanxi 侧它就是 control.primary(openidea.ts:6 注释「动词面:OpenWindow→control.primary」),
    // 本模块没有 airsnip 那种模块自有第二动作 —— 列表里的**第二项不是 hanxi 动词**,
    // 而是百工新增的引擎级「结束外部实例」声明(见下面那条的判据注,D23)。
    // proof_class = `WindowAppears`:唤窗的成败判据就是"主窗可见/置前"——
    // service.go:424-442 的 external 与 running 两分支都以窗口为对象(信使 show+focus 回调),
    // 可对账,故不是 airsnip 贴图那种 `Unprovable`。
    // title_for 逐字取 openidea.ts:83 的三态分叉:
    //   running→「唤起窗口」/ starting→「启动中…」/ 其余→「启动 OpenIDEA 并打开窗口」
    actions: vec![
        ToolAction {
            id: "open_window".into(),
            label: "打开窗口".into(),
            proof_class: ProofClass::WindowAppears,
            title_for: vec![
                ("starting".into(), "启动中…".into()),
                ("running".into(), "唤起窗口".into()),
                ("stopped".into(), "启动 OpenIDEA 并打开窗口".into()),
            ],
            // scope 不写 = Module:唤窗作用于模块,不存在"某个版本的唤窗"
            ..Default::default()
        },
        // ── 结束外部实例(强杀,D23)──
        // 声明面新增,**引擎与泵零改动**:这颗钮是平台级能力(`bg-process::terminate` 编排 +
        // `bg-win32::terminate` 引擎:单目标、身份令牌、永久拒杀名单、审计),三个单源位都在
        // bg-app —— id 判据 `host_view::TERMINATE_ACTION`、摆位判据 `host_view::action_slot`
        // (命中该 id → `SLOT_TERMINATE`,刻意不进通用工具条,免得变成"没外部实例也能点"的假钮)、
        // 出场条件判据 `pump::apply_overview`(`status == "external"` ∧ pid 在场)。
        // 出处:`docs/refactor/DECISIONS.md` §6 D23、`docs/refactor/TASKS-TERMINATE.md`。
        // **openidea 该有这颗钮的三条判据**(逐条核对,不是"全都加";判据表与反例见
        // `crates/bg-modules/tests/terminate_action.rs`):
        // 1. `Quirks::EXTERNAL_INSTANCES` 已置位 ⇒ 这一页真会报 external 态,钮才有出场机会。
        //    没置位却加声明 = 永远点不到的死钮(nanazip 正是反例:它刻意不置该位,理由写在
        //    `crates/bg-modules/src/nanazip/spec.rs` 的 quirks 注里「置 true 等于声明一条
        //    hanxi 没有的判据」)。
        // 2. `process.exe = "openidea.exe"` ⇒ 圈外候选 pid 靠进程名枚举拿到
        //    (`bg-process::guard::external_pids` 取 `exe.file_name()` 过 `pids_by_name`);
        //    没声明 exe 就没有目标坐标。
        // 3. `has_main_window: true` + `process.window_title_like = Some("OpenIDEA")` ⇒
        //    优雅通道**有处可投**(引擎只对 `wpid == pid` 的自有窗投 WM_CLOSE),所以"先请它
        //    自行退出、宽限耗尽才强杀"在 openidea 上是有据的承诺;同一条话术用在无窗的 frpc
        //    上就成了假话(见 `crates/bg-modules/src/frpc/spec.rs` 那条的改写理由)。
        // 判据档 = `SyncReceipt`(与 airsnip 同档,因为共用同一引擎):回执
        // `TerminateReport{stage,ended,forced,skipped,survivors,failures}` 是可回读事实,
        // 但 **`Ok` 不等于成功** —— `stage == AlreadyGone` 说的是"它本来就已经退了、百工没动它",
        // `survivors` 非空说的是"没杀干净",两档各由 `host_view::terminate_receipt` 分述(中性档/
        // 危险档),而"它现在还在不在"靠回执后重拉总览**再探一次**(本 id 已在
        // `bootstrap::MUTATING_ACTIONS`,那条闸由 bg-app 的
        // `mutating_actions_cover_every_sync_receipt_action` 扫全模块钉住)。
        // 故下面任何一档都**不写"已杀掉/成功结束"**:那种措辞在 AlreadyGone 与 survivors
        // 非空两种回执下都会变成谎话(档案 #32)。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            // 真能服务才标 Wired:动词路由不看模块(`bootstrap::hosted_action` 有
            // `terminate_flow` 分支),`capabilities` 会下发它,泵按 external+pid 出钮 ⇒ Wired。
            // scope 不写 = Module:宾语是"正在跑的那个外部实例",与装了哪个版本无关。
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 OpenIDEA 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 OpenIDEA 实例，请用「停止」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 OpenIDEA 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 OpenIDEA 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 OpenIDEA 实例在场；你自己启动的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "OpenIDEA 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
    ],
    // **有**主窗口:service.go:409-412「OpenWindow 窗口唤起编排中枢:…external…插件回调
    // show+focus 外部主窗口;running 自有实例直接信使唤窗;stopped/failed…
    // (OpenIDEA 唯一启动语义即开窗)」;唤窗靠**第二实例信使**(process.messenger=
    // SecondInstance,见上方取证)+ 标题窗
    // (process.window_title_like="OpenIDEA",无固定类名)。与 airsnip 的"无主窗口"正相反
    has_main_window: true,
    // 无 stdout 面:hanxi 全仓 StdoutPipe 只出现在 frpc(instance.go:167,172)与
    // piik(instance.go:179,183),openidea/instance 没有任何输出管道 —— 日志区不渲染
    has_stdout_log: false,
    // %APPDATA%\ai.l0ng.openidea:instance/config.go:30「appDirName 上游数据/配置目录名
    // (%APPDATA%\ai.l0ng.openidea = tauri identifier)」、:31 `appDirName = "ai.l0ng.openidea"`、
    // :43「ConfigDir … %APPDATA%\ai.l0ng.openidea；空串 = 环境无 APPDATA」;
    // service.go:382 OpenConfigDir 消费;前端 openidea.ts:148-149「🗂 数据目录」同目标,
    // :104 运行话术也点名"配置与扩展数据存于 %APPDATA%\ai.l0ng.openidea,跨版本共享"
    // —— 与安装位置无关,升级/卸载都不动它
    config_dir: "%APPDATA%\\ai.l0ng.openidea".into(),
    // version/remote.go:28-29 repoOwner="l0ng-ai"/repoName="openidea" + :56 RepoURL();
    // 仓库身份 2026-12-03 已实证(见本文件头注),曾写的 openidea-ide/* 双双 404 已纠正
    repo_url: "https://github.com/l0ng-ai/openidea".into(),
    // service.go:600 `CreateDesktopShortcut("OpenIDEA", exe, filepath.Dir(exe))`
    // (函数体起于 :590,前端入口 openidea.ts:141-145 shortcut.create)
    shortcut_name: "OpenIDEA".into(),
    // 便携解包通道:openidea*windows*x64*.zip(上游 OpenIDEA_.._windows_x64_portable.zip,
    // 见 openidea.ts:120-121 metaHints)→ 剥 `openidea_` 前缀 → 锚点 openidea.exe 落位
    // versions/openidea/<ver>/,卸载 = 删该目录(service.go:295 RemoveVersion),
    // 数据恒留 %APPDATA%(config.go:23「shared 数据模式(机主拍板)…共用 %APPDATA%\ai.l0ng.openidea」)
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 不退闲:docs/refactor/MODULES.md:34 对 openidea 的能力面原文就写着「无空闲结束」,
    // hanxi 侧 openidea 全文无 `shouldIdleQuit`(实测零命中)—— IDE 会话中有编辑未落盘,
    // 闲退是事故源。判据位随之留 false
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // 无下限闸:hanxi openidea 无 minHostedVersion;stable/nightly 两族 tag 全收,
    // 没有 piik 那种"早期版本没有机读通道所以装了也起不来"的功能断层
    min_version: None,
    // **进雷达**:openidea 实现 `extapi.UpdateChecker`(module.go:103-106),
    // 且雷达口径是 stable-only —— nightly 入列但不普遍点亮(task 书头注 + remote.go:233-238)
    radar_opt_out: false,
    // **共享数据目录=true**:instance/config.go:22-25「shared 数据模式(机主拍板)…
    // 托管实例与机主日常实例共用 %APPDATA%\ai.l0ng.openidea,接管同样作用于外部实例
    // 读取的同一份 settings.toml」;前端运行话术同调(openidea.ts:104「配置与扩展数据
    // 存于 %APPDATA%\ai.l0ng.openidea,跨版本共享」)
    data_dir_shared_with_upstream: true,
    // 卸载确认框附注,取自 hanxi 串(openidea.ts:47 description 后半句):
    // 「该版本隔离目录将被删除,不可恢复。（你的 OpenIDEA 配置在
    //  %APPDATA%\ai.l0ng.openidea,与安装位置无关,不受影响）」——
    // 与 residue=DirOnly 配套:删的是托管目录,数据与安装位置无关
    uninstall_advisory: "你的 OpenIDEA 配置在 %APPDATA%\\ai.l0ng.openidea,与安装位置无关,不受影响"
        .into(),
    // 空串:IDE 退出只影响自己,hanxi 无 QuitAdvisory(全仓唯一实现者是 piik,
    // piik/service.go:848-850)。external 档那句「外部实例请在 OpenIDEA 内自行退出」
    // (openidea.ts:88-92)属**分态话术**,由方言层按 external 分档派生,不占本字段
    quit_advisory: String::new(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "openidea",
    name_cn: "OpenIDEA",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["idea", "openidea", "编特"],
    hidden: false,
    category: "developer",
    description: "收纳 OpenIDEA（Rust 内核、IntelliJ 风格 IDE）", // hanxi catalog.go:333;括号是身份非附注,留
};

#[derive(Default)]
pub struct OpenIdea;

#[async_trait]
impl Module for OpenIdea {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&SPEC)
    }
}

crate::register_module!(ENTRY, OpenIdea);
