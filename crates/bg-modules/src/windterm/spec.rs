//! windterm(WindTerm SSH 终端,D52 批 B)的 Spec 声明面 —— 全部差异进数据,
//! 每个非常规取值就地配"为什么 + 出处"。
//!
//! **实证基线(2026-12-06 重取,草案只当线索)**
//! - 一手代码:`../hanxi/internal/modules/windterm/` 全目录逐文件读完
//!   (`module.go:1-95`、`service.go:1-589`、`store.go:1-78`、`models.go:1-23`、
//!   `version/{models,remote,manager,check_update,downloader}.go`、
//!   `instance/{prober,instance,probe_windows,close_windows}.go`)。
//! - 上游实测(GitHub API,**未下载任何包文件**):
//!   `api.github.com/repos/kingToolbox/WindTerm/releases?per_page=100` → HTTP 200,
//!   **32 条 release**(draft 0、prerelease 9),`[.[]|.assets[]|select(.digest!=null)]|length`
//!   → **0**(逐资产无 `digest`,与 hanxi `version/remote.go:6-7` 的 2026-09-23 实测一致);
//!   `api.github.com/repos/kingToolbox/WindTerm` → HTTP 200、`license: null`;
//!   `contents/` 根清单只有 `README.md`/`benchmark`/`images`/`src` ⇒ 仓库根**无 LICENSE 文件**
//!   (README:9-10「Completely FREE for commercial and non-commercial use」+
//!   「All released source codes (except thirdparty directory) … Apache-2.0」)。
//! - 稳定通道 tag(实测三段纯数字的只有 5 条):2.3.0 / 2.4.0 / 2.5.0 / 2.6.0 / 2.7.0,
//!   对应便携资产版本 2.3.1 / 2.4.1 / 2.5.0 / 2.6.1 / 2.7.0。
//!
//! **与草案(`docs/refactor/spec-draft-a.md:214-238`)的三处过期/不完整**(以实况为准):
//! 1. 草案把"tag 与资产版本错位"当成 2.6.0 的孤例;实测**5 条稳定 tag 里 3 条错位**
//!    (2.3.0→2.3.1、2.4.0→2.4.1、2.6.0→2.6.1),⇒ 它不是边角噪声,是本家的常态。
//! 2. 草案引的 `version/manager.go:42/:44-45` 等行号已随导入链改动漂移(现值同序号但
//!    `ImportLocal` 在 `:294-359`、`findPayloadExe` 在 `:415-428`),本文件按重取后的行号写。
//! 3. 草案说"anchor 保持原布局不解套"是 **hanxi 侧**的领域事实;百工引擎的
//!    `Tree::install` 会把命中锚点的包装目录**提升为落位根**(剥壳,
//!    `crates/bg-artifact/src/tree.rs:268-290`),两家落位形状不同 —— 本 spec 按**百工侧**
//!    取值(anchor/exe 取版本无关名),差异与后果钉在 layout/process 两注。
//!
//! **凭据红线(机主裁决,DECISIONS 的 D 项「密码、token 这类东西不许明文存」)**:
//! WindTerm 的主机列表/会话凭据/私钥索引由上游自存在**它自己的 profiles 目录**
//! (2.4.0 起为 `.wind/profiles`,路径在首启时由用户选定;官方 release notes 2.4.0 段
//! 「Supports specifying the path of the `.wind` profiles folder」+ 维护者在
//! kingToolbox/WindTerm discussion #635 的答复)。hanxi 侧**没有任何读写它的 RPC**
//! (本地账本键全集见 [`facts::HANXI_LEDGER_KEYS`]:只有版本号与开关),导入只是
//! **整树复制**保数据(`version/manager.go:294-299、327`),从不打开凭据文件。
//! ⇒ 百工侧同纪律,并且把它变成可测判据:声明面/账本里**既不许出现凭据内容,
//! 连指向 profiles 内部的凭据文件路径也不许出现**(扫描器与判据见
//! [`facts::credential_hits`]、[`facts::leaks_data_path`]、`tests/windterm_spec.rs`)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    PortableZip, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, Residue, Source,
    SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "windterm",
    // 显示名逐字取 hanxi `module.go:56` 的 Nav Title「WindTerm 终端」
    // (module.go:41 的 Name 是产品名 "WindTerm",Nav Title 才是机主在侧栏看到的词,
    //  rufus 取 module.go:59 同位是先例)。
    name_cn: "WindTerm 终端",
    // ── 来源 ──
    // hanxi `version/remote.go:32-33`(repoOwner="kingToolbox"/repoName="WindTerm");
    // API 身份 2026-12-06 实测 200。hanxi 侧取 per_page=60(`remote.go:34`),
    // 百工引擎统一 per_page=100(`bg-artifact/src/fetch.rs`),实测 32 条 release 单页即全量。
    source: Source::Github {
        owner: "kingToolbox".into(),
        name: "WindTerm".into(),
    },
    // ── 资产形制 ──
    // 唯一纳管形态 = Windows x64 便携 zip(hanxi `version/models.go:6-7、17-20`:
    // 交付形态恒 `FormPortable`,「上游全平台发布物均为 zip 家族,无安装器线」)。
    // 天然排除:x86_32 变体、Linux `.tar.gz`、Mac `.dmg`、1.x 旧形 `WindTerm.1.8.zip`、
    // `WindTerm_2.2.2_Windows_Portable.zip`(无架构段,2.2 止)、预发布资产名
    // `WindTerm_2.7.0_Prerelease_3_…`(见 [`facts::matches_hanxi_portable_regex`] 的收紧档)。
    // **今天不解决,并把理由钉在这里(2026-12-07 主会话)**:hanxi 的挑包是**两遍**
    // (`version/remote.go:131-146` `findPortableAsset`:先"名字含 tag 版本"精确、再按形状兜底,
    // 原注「上游实测存在 tag 2.6.0 挂 2.6.1 资产的修订重传,精确名不可作硬门」)。
    // 百工侧原来只有**单遍**且恒要求版本串在资产名里 ⇒ 错位的三条(2.3.0/2.4.0/2.6.0)
    // 拿不到资产,只能装 2.5.0 与 2.7.0 —— 这条账**仍然挂着**。
    // 为什么不给它开"两遍"档(`PortableZipBareName` 的第二遍只在**无通配符精确名**上走,
    // 本家 pattern 带 `*` 因此走不到):本家的 pattern 是
    // `WindTerm_*_Windows_Portable_x86_64.zip`,兜底会把
    // `WindTerm_2.6.0_Prerelease_11_Windows_Portable_x86_64.zip` 这类**预发布资产选成稳定版**
    // —— hanxi 靠 regex 的 `[\d.]+` 段天然挡掉(`remote.go:128-129`),引擎只有 glob,挡不住。
    // 判据 `mixed_prerelease_asset_under_a_stable_tag_is_the_hole_to_watch` 钉的就是这个缺口。
    // ⇒ 正解是引擎侧新增一枚**资产名收紧位**(等价 regex/版本相等闸),不是把硬门拆了;
    // 也**不许拿 `min_version` 冒充该闸**(那是功能断层语义)。
    asset: AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    },
    layout: Layout {
        // 版本目录 `versions/windterm/windterm_<ver>`:hanxi `version/manager.go:44-45`
        // (`treeEntryName = "windterm"`,注释「<root>/windterm_<version>」)。
        // 本前缀还兼第二个职务:百工 `locate_anchor` 的**单层包装目录过滤**
        // (`bg-artifact/src/tree.rs:421-447` 按 `starts_with` 大小写不敏感),
        // 上游包根名是 `WindTerm_2.7.0`(hanxi `manager.go:15-18、415-428`)——
        // 大小写不同而前缀相同,所以一条 `tree_prefix` 同时管住"目录名"与"剥壳"两件事。
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = 主程序,且名字**与版本无关**(hanxi `manager.go:42` exeName 恒
        // "WindTerm.exe",实测 2.7.0 便携包;`probe_windows.go:22` 同值)
        anchor: facts::EXE_NAME.into(),
        // 无回退锚点:hanxi 的不变式只有一条(`manager.go:415-428` 平铺或
        // `WindTerm_*/` 包裹两形,取字典序首个),没有第二枚可对账的入口文件。
        fallback: None,
        // 必含件留空 = 只认锚点(hanxi 的布局自检也只有这一条:
        // `manager.go:256-268`「WindTerm.exe 按不变式在场且非空」,对包内
        // bin/、plugins/、themes/ 零拒装判据)。**本轮没有下载过包**,中央目录未实测,
        // 按事故 #146 的纪律绝不照文档猜必含件(hanxi 曾因钉死上游从未存在的 NOTICES
        // 把装卸两条链一起堵死,`docs/refactor/TROUBLESHOOTING.md:1889-1905`)。
        required: Vec::new(),
        // **false = 允许剥壳**,这是本家与 flclash 的分岔点:上游 zip 的包根**恒带一层
        // `WindTerm_<资产版本>/`**(hanxi `manager.go:15-18`「包根为 WindTerm_X.Y.Z/ 目录包裹」
        // + `:415-428` 的两形不变式),填 true 就是把官方包整个拒掉。
        // 附带后果(钉在测试):百工剥壳后落位是 `windterm_<ver>/WindTerm.exe`,
        // hanxi 保持原布局是 `windterm_<ver>/WindTerm_<ver>/WindTerm.exe`
        // (`manager.go:15-18`「托管保持原布局不解套」)——两家数据都随程序目录自包含,
        // 差异只在多一层壳,故百工侧 `process.exe` 能取版本无关名。
        anchor_at_root: false,
    },
    process: ProcessRule {
        // exe 名 = anchor = 进程名**三处同值**(hanxi `manager.go:42` +
        // `probe_windows.go:22`:便携包载荷内的主程序名不随版本变)。
        // 这条与"裸 EXE 逐版改名"通路(`docs/refactor/MODULES.md` §6.1 第一条 /
        // `bg-app/tests/bare_exe_naming.rs`)无关:那是"资产名带版本、落盘要定名"的
        // rufus 型;windterm 交付的是 zip,包内 exe 本就恒定名,百工侧**不需要**改名,
        // 也**不许**把 process.exe 写成 `WindTerm_<ver>/WindTerm.exe`——
        // 包裹层名字取自**资产版本**而 tag 2.6.0 的资产是 2.6.1,逐版字面量必然在某些版本上落空。
        exe: facts::EXE_NAME.into(),
        // 生产恒无参拉起:hanxi `instance/instance.go:217-221` 的 `sup.Spec` 只带
        // Version/Exe/DetachFromJob,没有任何 Args;上游也无 CLI 启动协议
        // (`prober.go:5-7` 二进制扫描无单实例/信使痕迹)。
        args: Vec::new(),
        // 零环境注入:hanxi windterm 全包 `Env` 零命中(实测;注入实证只在
        // piik/recordly/ddnsgo/dbx,清单见 `bg-artifact/src/spec.rs::ProcessRule::env` 注)。
        env: Vec::new(),
        // **禁用类名**:Qt 窗口类名随版本漂移(`Qt5XXQWindowIcon` 家族),hanxi
        // `instance/prober.go:8-9` 原文「绝不按类名 FindWindow」;唤窗/就绪一律
        // 「可见 + 带标题顶层窗 + PID 归属」(`probe_windows.go:63-108`)。
        window_class: None,
        // 标题只做**非空过滤**,不做匹配:hanxi 的判据是 `GetWindowTextLengthW > 0`
        // (`probe_windows.go:35、90-97`)。填 `Some("WindTerm")` 等于声明一条上游没有的
        // 标题匹配判据(会话窗标题是 "user@host: …" 形态,按前缀匹配反而会漏)。
        window_title_like: None,
        // **多实例应用 ⇒ 无互斥体**:hanxi `instance/prober.go:5-7` 原文「二进制全量扫描
        // 无 QtSingleApplication/qipsingle/单实例互斥体痕迹(QLocalSocket 符号仅 Qt 网络模块
        // 导入表),二次无参拉起得到独立新进程;探测一律走进程名 WindTerm.exe(Toolhelp32 快照)」。
        // 本位留 None 还有一层后果:`ReadyProbe` 的"句柄在场"因子无处可推(rufus 那条推导在
        // 本家不成立),就绪判据见下方 ready_probe 注。
        mutex: None,
        // **信使禁用,且理由是反向的**:openidea 型"再拉一个实例当信使"在这里是**有害**的
        // ——windterm 是多实例应用,二次拉起得到的是**又一个独立进程**,它与已跑的实例
        // 共享同一份数据目录,而上游对并发实例的数据一致性无承诺。hanxi
        // `instance/instance.go:17-19` 原文「"打开窗口"无信使语义(多实例转发不存在):
        // external 态只唤回已有窗口,**绝不代起共享同一数据目录的第二实例**……风险留给
        // 用户双击、不由 Hanxi 制造」;`service.go:337-339` 同文。⇒ 唤窗只允许 PID 直唤。
        messenger: None,
        // 不改道:数据目录是**上游在首启时让用户自己选**的(见本文件头注的凭据红线),
        // hanxi 全模块没有任何 portable.ini / junction / env / cli_flag 改道面
        // (四类手段在 windterm 目录内零命中)。百工侧同样不代改道 —— 更因为
        // 那个目录里装的是机主的会话与凭据,替它选位置就是替他搬凭据。
        data_relocate: None,
        // **显式 5000ms**,不是引擎默认 2000:hanxi `instance/instance.go:52-55`
        // (`closeGracePeriod = 5 * time.Second`,原注「比看图/截图家族(2~2.5s)宽——
        // WindTerm 关窗要落盘会话索引与会话确认交互,正常收口耗时上界更高」);
        // 档位谱里 windterm 与 termora 同档(`bg-artifact/src/spec.rs::ProcessRule::grace_ms` 注)。
        grace_ms: Some(facts::GRACE_MS),
        // 就绪判据**有,但现形状装不下** —— 留 None 不是"GUI 没有就绪面":
        // hanxi `service.go:28-30` `readyTimeout = 20s`(「Qt 全家桶…首窗明显慢」)→
        // `service.go:376 engine.WaitReady(readyTimeout)` → `instance/probe_windows.go:63-77`
        // `WaitForReady` 轮询的是「**可见 + 带标题的顶层窗口**」(150ms 一探,超时前复探一次)。
        // 即因子是**窗口在场**,既不是进程名(airsnip/flclash 那档)也不是端口(piik 那档),
        // 而 `ReadyProbe` 只有 process/port 两因子(`bg-artifact/src/spec.rs::ReadyProbe` 注,
        // openidea 的 mutex 因子同缺口)。填 `ReadyProbe{require_port:false}` 会把
        // "进程起来了"冒充"窗口起来了"——正是那条红线(宁缺不假,漏填只会少一次就绪判定)。
        // TODO(契约轮):ReadyProbe 增"窗在场"因子后,本位填
        // (process_name = WindTerm.exe ∧ 可见带标题窗,poll 150ms / timeout 20_000ms)。
        ready_probe: None,
        // WM_CLOSE 是唯一的优雅通道,且**只投自有 PID**:hanxi
        // `instance/close_windows.go:20-46` `postCloseForPID`(原注「刻意只投目标 PID
        // (区别于按进程名全量广播——多实例上游会误伤用户自开会话窗口)」+
        // 「活动会话下 WM_CLOSE 会被断开确认框(模态)挡住,调用方以宽限期收口」)。
        // 百工执行面同语义(`bg-process::Guard::stop` → `bg_win32::window::graceful_close_by_pid`)。
        quit_signal: QuitSignal::WindowClose,
        // 无"强杀后等收口"的一面:settle 位是给 stdin 信令波预留的(piik 实证),
        // windterm 无 stdin 通道,JobObject 关掉即同步收口。
        settle_timeout_ms: None,
        // **detached_ok = true**:hanxi 的"随 Hanxi 退出"开关链在本家逐段在场——
        // `service.go:373 Start(StartOptions{…, Detached: !s.store.GetFollowOnExit()})`、
        // `store.go:14-19` `followOnExit` **默认 false**(原注「独立运行,不随 Hanxi 退出
        // 一起关闭托管实例」)、`service.go:461-485 Get/SetFollowOnExit`(下次启动生效)、
        // `service.go:499-505 shutdown()`「联动开启才杀;关闭则完全不影响工具(Job 已解除
        // kill-on-close)」、`instance/instance.go:215-221` 把 Detached 传成 `DetachFromJob`。
        // 填 false 等于把这条机主可见的产品事实抹掉(airsnip/flclash/openidea/rufus 同形,
        // 唯一填 false 的是 frpc)。注意:`Quirks::NO_KILL_ON_EXIT` **不**跟着置位,
        // 理由与 rufus 同(`crates/bg-modules/src/rufus/spec.rs` 的 quirks 注:
        // JobObject 恒在,开关只切 kill-on-close 联动,不是"没有杀通道")。
        detached_ok: true,
        // 空集 = 零窗口干预:hanxi `instance/instance.go:225-226` 原注
        // 「GUI 子系统程序:不隐藏控制台、不做窗口干预(零 fork 承诺)」;
        // CREATE_NO_WINDOW/HIDE_WINDOW 是 CLI 子进程面(piik/frpc 那两家)。
        spawn_flags: SpawnFlags::empty(),
    },
    update: UpdateRule {
        // stable-only:hanxi `version/remote.go:10-11`「列表恒为稳定通道(预发布被 tag
        // 形状闸直接挡在列表外)」+ `version/check_update.go:23、32-37`(判定循环里
        // `if !r.IsPre { remote = r.Version; break }`,原注「预发布通道(IsPre)不参与更新判定」)。
        // **百工侧的差**:引擎不做 tag 形状过滤(`fetch::parse_releases_body` 只滤 draft),
        // 预发布行会进列表(带 is_pre 徽标且资产名不含 tag 版本 ⇒ 行注「无匹配资产」),
        // 雷达仍只认首条稳定版(`bg-app/src/radar.rs` 的 pick 只看 `pre_release`)。
        radar: RadarPolicy::StableOnly,
        // 无噪声要剔:tag 就是纯三段数字(hanxi `manager.go:194-195` 只是**展示**时补 `v`),
        // 百工侧归一值本就不带 v、原 tag 并存(`fetch.rs:281-282`),不需要 strip 表。
        strip_suffixes: Vec::new(),
    },
    // ── 怪癖位 ──
    // **只置 EXTERNAL_INSTANCES**:外部实例是本家的产品事实——`service.go:325-333`
    // GetStatus 读前复探(`engine.RefreshExternal()`)、`service.go:354-360` OpenWindow 的
    // external 分档只唤窗、`service.go:426-457 quitExternal` 按 N3 终裁 confirm-force 档执行,
    // 探针在 `probe_windows.go:44-61` 按 PID 排除自有(含"退出瞬间 Toolhelp 仍列自己"的竞态,
    // `instance.go:5-8`)。探测是**拉取式**(`service.go:37-38` 原注「无需后台轮询 goroutine」),
    // 与 rufus 的 5s 轮询不同档 —— 百工侧泵的刷新口径由引擎决定,不在这里另立常数。
    // **不置 ELEVATE**:上游清单是 asInvoker(hanxi `prober.go:10-12`、`manager.go:16`),
    // 未提权拉起没有 740 契约。机主运行的外部副本**若**以管理员跑,是 UIPI 拦截
    // → 如实降级 blocked(`service.go:451-452`),那是**退出**面的降级,不是"百工要提权装/跑它",
    // 拿 ELEVATE 位去表达它就是把运行期观察写成装配根待办(且 `bg_win32::elevate`
    // 在装配根零消费点,见 [`facts::ELEVATE_WIRED`])。
    // **不置 SINGLE_INSTANCE_GLOBAL**:多实例应用(见 process.mutex 注)。
    // **不置 DATA_RELOCATE / HIDDEN_DEFAULT / NO_KILL_ON_EXIT**:理由分别在
    // process.data_relocate、hanxi `module.go:54-58`(Nav 在册可见,catalog.go:630-641 在册项)
    // 与 process.detached_ok 三处注里。
    quirks: Quirks::EXTERNAL_INSTANCES,
    // 动作表 = hanxi 的 service RPC 面(`service.go:80-540` 导出清单)+ 百工新增的引擎级
    // 强杀入口。**不含** set_active/uninstall/install/start/stop:那些有类型化入口
    // (`bg-app/src/pump.rs:1129-1148` 的 `typed_hosted_call`,版本行已按能力原生渲染),
    // 再列一份就是同一动词两套摆位。
    actions: vec![
        // 唤窗 = 本模块第一动词:hanxi `module.go:64-71` 托盘「启动 WindTerm」与页面
        // 主钮复用同一个 `OpenWindow` 入口;三分支(启动托管/聚焦自有/唤回外部)由后端
        // 裁决、UI 恒一钮(`models.go:3-8` ControlOutcome 注释 + `service.go:341-387`)。
        ToolAction {
            id: "open_window".into(),
            label: "打开窗口".into(), // windterm.ts:114「🗔 打开窗口」去 emoji 装饰
            // WindowAppears:成败对账就是"窗真在"——running/external 两分支都以窗口为对象
            // (`service.go:354-366` 的 FocusExternal/Focus 返回值决定回执话术),
            // 冷启动档 WaitReady 等的是可见带标题窗(`probe_windows.go:63-77`)。可对账 ⇒ 不是
            // airsnip 贴图那种 Unprovable;也不是 hanxi 的返回值自证(PostMessage 返回 true
            // 只证明入队,`ProofClass` 头注)。
            proof_class: ProofClass::WindowAppears,
            // served 不写 = Wired:引擎面有类型化入口(`pump.rs:1142-1144` 的
            // start/activate),与 openidea/rufus 同判同形(它们已实机走过这条链)。
            // title_for 逐字取 windterm.ts:117-124 的四态分叉(emoji 与"等价热键"类
            // 表现层装饰不带进 spec)。
            title_for: vec![
                ("starting".into(), "启动中…".into()),
                ("running".into(), "唤起托管实例窗口".into()),
                (
                    "external".into(),
                    "唤回已有 WindTerm 窗口(不会另起一个共用同一数据目录的实例)".into(),
                ),
                (
                    "stopped".into(),
                    "启动托管实例并打开会话窗口(Qt 首次加载约 1~5 秒)".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 结束外部实例(强杀,D23 声明位;三条资格判据逐条核对)──
        // 1. `Quirks::EXTERNAL_INSTANCES` 已置 ⇒ 这一页真会报 external(见 quirks 注);
        // 2. `process.exe = "WindTerm.exe"` ⇒ 圈外候选 pid 有坐标
        //    (`bg-process::Guard` 的 external 候选按 exe.file_name 枚举);
        //    与 rufus 不同,上游外部副本的进程名**就是** WindTerm.exe
        //    (`probe_windows.go:19-22`「附属 exe(winpty-agent/gsudo/vendors/*)刻意不列入
        //    探测面…单一名即可锚定实例」),不存在"浏览器下载原名"的族匹配缺口。
        // 3. `has_main_window: true` ⇒ 优雅通道有处可投(引擎只对 `wpid == pid` 的窗投递,
        //    hanxi 同款纪律 `close_windows.go:20-46`),所以"先请它自行退出、宽限耗尽才强杀"
        //    在本家是真话。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(), // 与 airsnip/openidea/flclash/rufus 同词(一颗钮一个名字)
            // SyncReceipt:结果由 `TerminateReport{stage,ended,forced,survivors,failures}`
            // 回读,不是"投递了就算";`Ok` 不等于杀干净(见 terminate_action.rs 的谎报词表闸)。
            proof_class: ProofClass::SyncReceipt,
            // Wired:动词路由不看模块(`bootstrap.rs:580-584` 的 terminate_flow 分支),
            // 泵按 external+pid 出钮(`pump::apply_overview`),与其余四家同判。
            served: ActionSupport::Wired,
            // scope 不写 = Module:宾语是"正在跑的那个外部实例",与装了哪一版无关。
            title_for: vec![
                (
                    "external".into(),
                    // 骨架逐字取 openidea 同词(平台闸的必含件都在),三处 windterm 实情:
                    // ①会话类风险(hanxi `service.go:32-34`「中断有实际损失——活动 SSH 会话
                    //   断开、终端缓冲区丢失」);②模态断开确认框会让优雅段挂住
                    //   (`close_windows.go:21-25`);③目标以管理员跑时走 blocked 降级
                    //   (`service.go:451-452`)——**不许**说成"百工替你提权结束它"。
                    "结束你自己启动的 WindTerm 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀；它带着活动 SSH 会话时，强杀会立即断开这些会话并丢失终端现场（关窗时上游的断开确认框是模态的，可能因此挂住优雅段）。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会；目标以管理员运行时只能如实降级，百工不代提权。实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 WindTerm 实例，请用「退出」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 WindTerm 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 WindTerm 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 WindTerm 实例在场；你自己启动的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "WindTerm 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // 导入本机已有 WindTerm 便携目录:hanxi 一等动词(`module.go:74-76` Services 面的
        // ImportLocal;`service.go:245-261`;`version/manager.go:294-359`),入口字面量取
        // windterm.ts:90-98 的提示原文。**百工侧今天真能服务**(`crates/bg-app/src/importctl.rs`
        // 已落地 + `bootstrap::hosted_action` 的 import_local 分支,离线闸
        // `crates/bg-app/tests/import_local.rs`)⇒ Wired,与 flclash 同批翻位。
        ToolAction {
            id: "import_local".into(),
            label: "导入本机 WindTerm 目录".into(),
            // SyncReceipt:导入由百工自己整树复制并落账(同版本即拒、首版即使用版本),
            // 成功的事实 = 版本目录出现新条目,可回读 ⇒ 不许写"无法确认送达"。
            proof_class: ProofClass::SyncReceipt,
            // scope = Module:版本是导入的**产出**不是宾语;挂 Version 时"百工什么都没装"
            // 这一档没有行可点,而那正是导入的唯一用处(airsnip/rufus 同批改口)。
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    "收纳本机已有的 WindTerm 便携解压目录（含 WindTerm.exe 的那一层）：会话与凭据索引随目录整体迁入托管，百工只复制不读取".into(),
                ),
                (
                    "stopped".into(),
                    "把现有解压目录收编为托管版本（整树复制，原目录一字不动）。建议先退出该目录里正在运行的 WindTerm，避免复制到被占用的文件".into(),
                ),
                (
                    "running".into(),
                    "WindTerm 正在运行，请先退出再导入（运行中的 exe 与数据文件被占用，拷贝必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 WindTerm 实例在运行，请先退出再导入（它的目录可能正是你要导入的那一份）".into(),
                ),
            ],
        },
        // 「打开位置」:hanxi `service.go:507-520` OpenDir(收版本目录、先 stat 再交给
        // explorer;入口 windterm.ts:100-103 行钮)。本家的**数据入口与程序入口同一扇门**
        // (会话/凭据索引随版本目录自包含),所以这颗钮是机主迁出数据的唯一路径 ——
        // hanxi 的卸载预告正是让人点它(`windterm.ts:82`「如需保留会话数据，请先「打开位置」手动迁出」)。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            // Unprovable:explorer 拉起不回话(`bootstrap.rs:519-524` 的送达纪律原文),
            // 与 airsnip/rufus 同钮同档。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 上游仓库页:hanxi `service.go:522-540` RepositoryURL/OpenRepository
        // (`version/remote.go:48` RepoURL;入口 windterm.ts:189-196「上游仓库」)。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            // Unprovable:默认浏览器同样不回话(airsnip/rufus 同律)。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // **不提供 create_shortcut**:hanxi windterm 没有 CreateDesktopShortcut RPC
        // (service.go 导出面清单里就没有;windterm.ts 也没有 shortcut 入口)——声明它=假入口。
        // **不提供 open_config_dir**:`config_dir` 为空串(见下方顶层字段注),那颗钮没有目标。
    ],
    // **有主窗口**且是唯一交互面:SSH/Sftp/Shell/Telnet/Serial 全在上游自有窗口完成
    // (hanxi `module.go:3-7`「纯托管、无内嵌重做」),OpenWindow 的三条分支都以窗为对象
    // (`service.go:341-387`);就绪判据本身就是窗(见 process.ready_probe 注)。
    has_main_window: true,
    // 无 stdout 面:hanxi 全仓 `StdoutPipe` 只有 frpc/piik 两家(windterm 目录 grep 零命中),
    // GUI 子系统进程的日志区渲染即空壳(`Spec::has_stdout_log` 字段注的纪律)。
    has_stdout_log: false,
    // **空串**:上游会话与凭据索引不在 `%APPDATA%` 型的固定用户目录,而是随便携包
    // 自包含在程序目录里(hanxi `version/manager.go:18`「portable 数据随主程序目录自包含」、
    // `windterm.ts:148、155` 同口径),而且 2.4.0 起那个目录的**位置由用户在首启时选定**
    // (官方 release notes 2.4.0 段)。百工既没有一个固定路径可下发,也**不该**有:
    // 把数据目录写进配置面就等于给凭据目录再造一个入口。机主走「打开位置」直达。
    // 与 `DataRelocate::native_dir` 的分工照 `Spec::config_dir` 字段注:这里"没有那扇门"
    // 是事实,不是欠账(空串时装配根整卡不渲染,不许拿空串去 explorer 撞运气)。
    config_dir: String::new(),
    // hanxi `version/remote.go:44-48` RepoURL() = "https://github.com/kingToolbox/WindTerm";
    // 2026-12-06 实测 API 200。**许可备忘**(逐字取 README:9-10 与 `module.go:3-7`):
    // 上游自述完全免费商用/非商用,已开源部分(除 thirdparty)Apache-2.0,但仓库根
    // 无 LICENSE 文件(API `license` 字段 null)⇒ 百工与 hanxi 一样只转链官方 releases,
    // 不搬运、不打包二进制。
    repo_url: "https://github.com/kingToolbox/WindTerm".into(),
    // 空 = 无快捷方式入口(hanxi 无该 RPC,见 actions 注)。
    shortcut_name: String::new(),
    // ── 落位/卸载通道 ──
    // 标准便携解包:下载 zip → 解包 → 锚点剥壳 → `versions/windterm/windterm_<ver>/`。
    install_channel: InstallChannel::PortableZip(PortableZip {
        // 已装真相 = 版本目录里的锚点 exe 在场且非空:hanxi
        // `version/manager.go:99-138` ListInstalled(`findPayloadExe` + `os.Stat` 非空,
        // 主程序缺失/为空视为损坏安装**跳过**)、`ResolveExe`(`:370-381`)同款。
        // 与 rufus 的 InstallerLaunch 档分道:本家走的是解包通路
        // (`bg-artifact/src/tree.rs:246-249` 的 PortableZip 分支),不是裸 exe 落位。
        proof: InstalledProof::DirAnchor,
        // 有进程托管面:JobObject 绑定的自有实例启停(hanxi `instance/instance.go:198-240`,
        // 内核 supervisor 绑 Job;`service.go:373` 的 Detached 只解除退出联动不解除绑定)。
        hosts_process: true,
        // 安装期不提权:下载+解包只写自己的托管根,无注册表/无系统目录。
        // 这条与运行期是两条轴(rufus 同判):本家运行期也是 asInvoker,两侧都 false。
        requires_elevation: false,
        // 删落位目录即净:hanxi `Remove` 委托 Tree 的 rename 隔离后删除
        // (`version/manager.go:361-368`),无卸载表/无自启项/无注册表残留。
        // **但"净"说的是系统**——版本目录里可能装着机主的会话与凭据索引
        // (`windterm.ts:82、155`),后果写在 uninstall_advisory,不混进本档语义。
        residue: Residue::DirOnly,
    }),
    // **不退闲**:会话类工具的"闲退"= 替用户断 SSH 会话。hanxi 侧 windterm 全文
    // `shouldIdleQuit`/空闲巡检零命中(实测),`module.go:80-85` 的 OnDestroy 只做
    // followOnExit 联动。MODULES.md:37 对本家的能力面原文也是「启动/唤窗、会话数据保留」。
    idle_policy: IdlePolicy::Never,
    // Never 档不巡检,本位无意义;false = 不自创"窗关即闲退"的判据
    // (hanxi 的窗在场与否只用于唤窗回执,不参与任何退出决策)。
    idle_requires_window_closed: false,
    // **不设功能下限**:hanxi 的列表过滤是 **tag 形状闸**(`remote.go:58-60`,
    // 拒收 2.2 以下的两段式与 `2.7-prerelease-3`),不是"某些旧版装了也起不来"的功能断层
    // ——拿 min_version 冒充它就是拿错语义盖错缺口(同 rufus 那条的判据)。
    // 如实后果(钉在测试):百工引擎今天没有 tag 形状位,列表里会出现旧形制与预发布行,
    // 它们过不了资产闸 ⇒ 行注「无匹配资产」而非静默可装;真正下不了的是三条
    // tag/资产版本错位的稳定版,该缺口走 `spec.asset` 上方的引擎 TODO。
    min_version: None,
    // 进雷达:hanxi windterm 实现了 `extapi.UpdateChecker`(`module.go:90-95` 直调
    // `version.Manager.CheckUpdate`;`check_update.go:16-51` 的口径是"远程稳定通道首条 vs
    // 本机已装最新",未安装时按"无法判定"返回 false 而非谎报更新)。
    radar_opt_out: false,
    // **false = 不宣称共享**:托管实例的数据落在**自己那一版**的程序目录内
    // (hanxi `manager.go:18` + `windterm.ts:148`「portable 数据在版本目录内自包含」),
    // 与用户外部副本默认不同源;真正的连带只发生在"用户在首启时把 profiles 指到了
    // 同一个目录"这一种**用户选择**下(官方 release notes 2.4.0 段的可选项),
    // 百工侧无法从声明面判定,填 true 就是把不确定的连带效果说成既定事实。
    // 该风险的可执行出口是两条告知而非本位:uninstall_advisory(删目录带走数据)与
    // 方言 `data.credential.contract`(百工只复制不读取、导入保数据)。
    data_dir_shared_with_upstream: false,
    // 卸载确认框附注:取 hanxi `windterm.ts:81-82` 的原文口径(去产品名换百工侧称谓)——
    // 「该版本托管目录（内含 portable 会话与密钥索引数据）将被整体删除，不可恢复。
    //   如需保留会话数据，请先「打开位置」手动迁出。」
    // 与 residue=DirOnly 配套:本家的"目录删净"恰恰意味着**数据也在里面**,
    // 这句是残留语义唯一的告知出口(`bg-artifact/src/spec.rs::uninstall_advisory` 字段注)。
    // 另照 `service.go:263-292` 的 guard:当前使用版本通常不可卸(唯一已装时放行),
    // 那条拒语在装配根/引擎侧,不占本字段。
    uninstall_advisory:
        "该版本托管目录（内含会话与凭据索引数据）将被整体删除，不可恢复；如需保留会话数据，请先「打开位置」手动迁出".into(),
    // 退出后果告示(在跑档必须先说的那句):hanxi `service.go:414-419` 两档回执原话——
    // 优雅档「WindTerm 已在关闭请求后退出（会话数据已随其落盘）」、
    // 强杀档「WindTerm 未响应关闭请求（可能存在挂起的确认框），已强制结束本会话启动的实例；
    // 其活动 SSH 会话随之断开」,机制在 `close_windows.go:21-25`
    // (活动会话下 WM_CLOSE 被模态断开确认框挡住 → 宽限 5s 耗尽由 JobObject 兜底)。
    // 不说这句,就是让用户在知情前断掉自己的在线会话(与 piik 断播同一条红线,
    // `bg-artifact/src/spec.rs::quit_advisory` 字段注)。external 档的分态话术
    // 由方言与 [`facts::EXTERNAL_QUIT_RISK`] 承载,不占本字段。
    quit_advisory:
        "退出会结束 WindTerm 的活动 SSH/Sftp/Shell/Telnet/Serial 会话：关窗时上游可能弹出模态断开确认框，宽限 5 秒耗尽后由作业对象强制结束，终端现场随之丢失".into(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "windterm",
    // 与 spec.name_cn 同值,都取 hanxi `module.go:56` Nav Title
    name_cn: "WindTerm 终端",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 别名:英文原名 + 用途词(frpc「内网穿透」同族口径;首词恒为 id 本身)
    aliases: &["windterm", "wind", "ssh", "terminal", "zhongduan", "终端"],
    hidden: false,
    // 分组双证同词:hanxi `internal/app/catalog.go:634` `Category: "developer"` +
    // `module.go:56` `Group: extapi.GroupDeveloper`(侧栏开发者组,Order 94 接 paseo 之后)。
    category: "developer",
    // D32 裁剪口径(`crates/bg-modules/src/registry.rs:28-37` 的唯一成文处):
    // catalog.go:633 的长 Description 取到首个「：」为止 →
    // 「托管 WindTerm SSH/Sftp/Shell/Telnet/Serial 终端」(「：」后是子功能列举,丢弃)。
    description: "托管 WindTerm SSH/Sftp/Shell/Telnet/Serial 终端",
};
