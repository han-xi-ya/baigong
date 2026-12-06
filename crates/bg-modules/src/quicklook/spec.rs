//! quicklook(QuickLook 空格预览)的 Spec 声明面 —— 全部差异进数据,
//! 每个非常规取值就地配"为什么 + 出处"。
//!
//! **实证基线(2026-12-06 05:21-05:25 现场重取,不采信 `docs/refactor/spec-draft-a.md:46-68`)**:
//! - 一手代码:`../hanxi/internal/modules/quicklook/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/`6 件 + `instance/`6 件);
//! - 远程形制:GitHub Releases API 57 条全量 + **逐版 HTTP Range 只读 zip 中央目录**(15 版),
//!   数值全部冻结在 [`facts`],本文件只引用不复述;
//! - 引擎侧消费点实测:`bg_win32::pipes` 五条原语已实装但**产品侧零消费点**
//!   (原文命令与命中数见 `facts::MISSING_PIPE_CONSUMER`)。
//!
//! **与草案/在册读数的五处差异(实况优先,逐条已回写进下方字段注)**:
//! 1. **上游已到 v4.6.0(2026-11-30 发布)**,草案与 hanxi 包注的"实测 v4.5.0"是化石
//!    (`facts::MEASURED_LATEST_STABLE`);v4.6.0 还多挂了两枚 `.nupkg/.snupkg`,glob 不吞;
//! 2. **草案把 `no_kill_on_exit` 当本家怪癖是错的**:`instance/prober.go:3` 明写 Job 带
//!    `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`,`instance/instance.go:155-163` 的"独立常驻"是靠
//!    `SetAllowKillOnClose(false)` 换变体实现的 ⇒ 正确的位是 `detached_ok`(见 process 注),
//!    `Quirks::NO_KILL_ON_EXIT` 说的是"进程压根在作业圈外"(nanazip 那一档,本家不成立);
//! 3. **草案断言"这一家走不了通用解包链"实测不成立**(反斜杠目录条目与长路径两条在 Rust 侧
//!    各自有解,逐字依据见 `facts::PACKAGES_UNPACKABLE`)⇒ 本家走既有 `PortableZip` 通道,
//!    **不新增通道、也不硬凑 bespoke 解包**;
//! 4. **摘要闸在本家的淘汰量是量级差异**:实测 57 条里只有 9 条带官方 sha256
//!    (`facts::GATE_PASSING_VERSIONS`)。hanxi 在列表层就剔掉其余 48 条
//!    (`version/remote.go:172-207`),百工的列表层**没有"无摘要即出局"这一档**
//!    (`fetch::parse_releases_body` 只过 draft,`fetch.rs:270-277`;下载链
//!    `bootstrap.rs:1870` 把 `digest: None` 原样交给 `download_blocking`,
//!    `bootstrap.rs:2383-2385` 的核算是 `if let Some(want) = digest` ⇒ 无摘要 = 不校验照装)。
//!    **不拿 `min_version` 冒充这条闸**(那是"装了也起不来"的功能断层语义,rufus/bcu/flclash
//!    同判据已定口径),缺口如实登记在 `Spec::min_version` 注与交付汇报;
//! 5. **本家的信使面与"预览由谁发起"是两件事**:草案把 messenger 写成"NamedPipe:
//!    `Quit`/`Reload`"没错,但模块页因此容易让人以为还能投预览词 —— 实测 hanxi 只投这两个词,
//!    且 `module.go:11-13` 原文明确拒绝为此造按钮。⇒ 声明面零个预览/设置动词,
//!    管道相关的唯一待接线钮是 `reload`(见动作表注)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, Layout, Messenger,
    ProcessRule, ProofClass, Quirks, RadarPolicy, Source, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "quicklook",
    // 展示名照 hanxi 两处同值:catalog.go:428 `Name: "QuickLook"`、module.go:53 `Info().Name`。
    // 三层拼法各家不同(仓库 `QuickLook` / 模块 id `quicklook` / exe `QuickLook.exe`),
    // 但与 ccswitch 的连字符漂移不同族:这里只有大小写差,别名表仍逐形制收录。
    name_cn: "QuickLook",
    // ── 来源 ──
    // hanxi `version/remote.go:24-25` repoOwner="QL-Win"/repoName="QuickLook";
    // 2026-12-06 实测 releases API 200 且 `full_name` 同拼写。镜像回退链(`remote.go:38-44`
    // api.github.com → ghfast.top → gh-proxy.com → ghproxy.net)属引擎通用面,模块不重复声明。
    source: Source::Github {
        owner: "QL-Win".into(),
        name: "QuickLook".into(),
    },
    // ── 资产形制 ──
    // 上游每个正式版并列发 `.7z/.appx/.exe/.msi/.zip`(实测 v4.6.0 六枚资产含 nupkg/snupkg),
    // **唯有 .zip 是免安装便携包**(hanxi `version/models.go:5-8` 决策原文 + `module.go:8-10`);
    // `.exe/.msi/.appx` 写系统,`.7z` 标准库无原生解 ⇒ hanxi 只收 zip,百工同档。
    // glob 取 `quicklook-*.zip`(大小写不敏感,`spec.rs::glob_match`):
    // ① 前缀锚定 `quicklook-` 排除 `QuickLook.Common.4.6.0.nupkg` 与 latest.json 类旁挂件;
    // ② 尾段锚定 `.zip` 排除 `.7z/.appx/.exe/.msi`;
    // ③ 引擎 pick 的"版本号必须在名字里"(`spec.rs:150-168`)另挡掉 `latest` 滚动档的
    //    `QuickLook-4.6.0-2-g688478dc.zip`(版本 "latest" 不在名里)与零资产的 `0.2.3`。
    // 与 hanxi 两遍筛(全等 → 宽松)的等价性实测成立:55 条全等命中、**兜底档单独命中 0 条**,
    // 判据在 `tests/quicklook_spec.rs::hanxi_two_pass_pick_and_engine_glob_agree`。
    asset: AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    },
    // ── 布局锚点 ──
    layout: Layout {
        // 版本目录 `quicklook_<X.Y.Z>`:hanxi `version/manager.go:28-31`
        // (`treeEntryName = "quicklook"` + `dirPrefix = treeEntryName + "_"`),
        // 导入兜底档 `quicklook_imported-<sha256 前 12 hex>`(`manager.go:39-41`;
        // 百工侧 `tree::is_imported_token` 已认这两档,`tree.rs:363-387`)。
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = 落位根的 `QuickLook.exe`(hanxi `manager.go:23`),与 `process.exe` 同名。
        anchor: facts::EXE_NAME.into(),
        // **无剥壳回退**:实测 55 个 zip 的中央目录根上直接就是 QuickLook.exe / portable.lock /
        // QuickLook.Plugin\…,上游打包不带包装目录;hanxi 也从不回看子目录
        // (`manager.go:518-528` 的 checkLayout 直接 stat 根)。填 fallback = 给"壳里那一份"开后门。
        fallback: None,
        // 必含件三件套逐条一手实证(百工侧"事故 #146"纪律:每一项只信真实包中央目录实测):
        // ① `QuickLook.exe`:hanxi `manager.go:518-522` 判"存在 + 非空"(主程序);
        // ② `portable.lock`:`manager.go:24` + `prober.go:16-17`「官方便携 zip 根含 portable.lock
        //    (SettingHelper.IsPortableVersion),解压跑 QuickLook.exe 即生效,配置随 exe 走」;
        // ③ `QuickLook.Native64.dll`:`manager.go:25` 的"布局自检哨兵"。
        // 实测九条过闸 zip(4.1.0…4.6.0)**三件全在根目录**;老 release(0.x)缺 ②/③
        // (`facts::MEASURED_LEGACY_SHAPES`)—— 它们先被摘要闸挡在列表外,这条闸是第二层。
        required: vec![
            facts::EXE_NAME.into(),
            facts::PORTABLE_MARK.into(),
            facts::NATIVE_MARK.into(),
        ],
        // 锚点必须在根:实测中央目录无包装层(见上 fallback 注),允许剥壳就是与打包事实相反。
        anchor_at_root: true,
    },
    // ── 进程规则 ──
    process: ProcessRule {
        exe: facts::EXE_NAME.into(),
        // 生产恒无参:hanxi `instance/instance.go:104-107`「QuickLook 唯一启动语义即**无参拉起**
        // → 驻托盘 + 全局键盘钩子生效」+ `:125` `exec.Command(opts.Exe)` 无 argv;
        // 上游没有"命令行预览/命令行设置"的契约(prober.go:13-15 实证二次拉起只弹"已在运行"框)。
        args: vec![],
        // env 零注入:hanxi quicklook 全包 `cmd.Env`/`Setenv` 零命中(实测 grep),
        // 便携语义靠 portable.lock 而不是环境变量(见 data_relocate 注)。
        env: Vec::new(),
        // 无窗口类名:纯托盘应用。hanxi 从不按类名寻窗(`instance/prober.go:13-15` 原注
        // 「本引擎刻意不做 OpenWindow 信使路径」),预览窗常态不可见 ⇒ 没有可对账的窗类。
        window_class: None,
        // 无标题可对账(同上):预览窗按按下空格才创建,且 Upstream 的窗标题不是寻窗依据。
        window_title_like: None,
        // 单实例互斥体 = external 分档与就绪判据的**唯一**信号
        // (hanxi `instance/probe_windows.go:11-14` + `:23-31` 的 `OpenMutex(SYNCHRONIZE)`;
        // 就绪 `WaitReady` 轮的就是它,`prober.go:29-35`)。命名域是**会话级**(非 `Global\`),
        // 所以 `Quirks::SINGLE_INSTANCE_GLOBAL` 不置位(见 quirks 注)。
        mutex: Some(facts::SINGLE_INSTANCE_MUTEX.into()),
        // 信使 = **真命名管道**(与 openidea/ccswitch/papertodo 的"第二实例信使"不同族,
        // 与 airsnip 的 WM_COMMAND 也不同族):百工是客户端,上游 QuickLook 是服务端
        // (`instance/pipes_windows.go:13-15`,载荷一行 `Quit` / `Reload`,`instance.go:28-34`)。
        // **`name` 填的是形制模板不是可用名** —— 真名 = 前缀 + 当前用户令牌 SID,必须运行时组装
        // (`facts::PIPE_NAME_TEMPLATE` 注;组装函数 `bg_win32::pipes::quicklook_pipe_name()`
        // 已实装)。谁接线谁负责:引擎要么认这枚记号,要么直接调那个函数,
        // **不许拿本字段字面量去 connect**(必然 `Fail::NoServer`,那是假接线)。
        messenger: Some(Messenger::NamedPipe {
            name: facts::PIPE_NAME_TEMPLATE.into(),
        }),
        // 数据**不改道**,也不需要改道:配置随 `portable.lock` 落在版本目录本体
        // (hanxi `store.go:14-15` 原注「QuickLook 自身的用户配置(便携目录内的 *.config,
        // 随 portable.lock 走)…不属 Hanxi 读写范围」+ `prober.go:16-17`)。
        // 版本隔离目录天然就是"每版本一份配置",没有任何要重定向的东西 ⇒ 无物可表。
        data_relocate: None,
        // 3000ms 取自 hanxi `instance/instance.go:24-26` `closeGracePeriod = 3 * time.Second`
        // (原注「OnExit 需释放互斥体/管道/键盘钩子/托盘,给足几秒」)——**引擎默认 2000 不等值**,
        // 所以本家显式填数而不是吃默认。注意它的消耗前提:这是"管道 Quit 已投出去"之后等的宽度,
        // 信令道未接线时 `quit_signal = Immediate` 一档不消耗宽限(见该字段注与 `facts::WIRING_FLIP_LINES`)。
        grace_ms: Some(facts::CLOSE_GRACE_MS),
        // 就绪判据留 None = **现形状装不下,不是没有就绪面**:hanxi 冷启动后
        // `service.go:434` `WaitReady(readyTimeout=20s)` 轮的是**命名互斥体在场**
        // (`instance/probe_windows.go:33-45`,100ms 一拍 + 末位复探),而 `ReadyProbe` 只有
        // 进程名/端口两种因子 ⇒ 与 openidea/ccswitch/bcu/rufus/termora 同档:
        // 句柄名进 `process.mutex`,时长与节奏记在 `facts::READY_TIMEOUT_MS`/`READY_POLL_MS`。
        ready_probe: None,
        // **`Immediate` 是"百工今天确实没有已接线的优雅信令道"的如实读数,不是产品裁决**:
        // · 上游的优雅通道**存在**且只有一条 —— 命名管道投 `Quit`
        //   (hanxi `instance/instance.go:177-205`,原注「与 keyviz(无优雅通道、直接强杀)的
        //   关键差异——QuickLook 有命名管道 Quit 优雅通道」);
        // · 而百工侧 `QuitSignal` 枚举**没有管道档**(`bg-artifact/src/spec.rs:497-528` 三档:
        //   WindowClose / StdinLine / Immediate),`bg_win32::pipes` 的投递函数产品侧零消费点
        //   (`facts::MISSING_PIPE_CONSUMER`)⇒ 填 StdinLine 是假通道(本家无 stdin 面),
        //   填 WindowClose 更糟:QuickLook 是托盘程序,WM_CLOSE 打到隐藏预览窗/托盘消息窗的
        //   后果**未经任何实证**(hanxi 明确不走这条路),引擎会白等 3s 宽限再强杀,
        //   把"没有优雅通道"演成"有通道但没退成"——正是档案 #32 的反面。
        // · 强杀兜底的安全性有一手依据:低级键盘钩子是**进程内**钩子(非注入),
        //   `SetWindowsHookEx(WH_KEYBOARD_LL)` 随进程终止由系统自动摘除,
        //   「强杀同样零残渣」(hanxi `instance/prober.go:8-12` + `module.go:14-16` +
        //   `instance/instance.go:178-182`)。最坏后果只是"设置窗口里未落盘的改动丢了"。
        // **接上管道那天翻这一行**:`Immediate` → 管道档(需 bg-artifact 加枚举位 +
        // bg-process::Guard::stop 分派臂),`grace_ms` 随之真正生效;判据见 `facts::WIRING_FLIP_LINES`。
        quit_signal: bg_artifact::spec::QuitSignal::Immediate,
        // 无终态回写协程需要收口(settle 位为 piik 的 stdin 信令波预留,本家用不到)。
        settle_timeout_ms: None,
        // 「随宿主退出」开关实证齐备:hanxi `service.go:441` `Detached: !GetFollowOnExit()` +
        // `instance/instance.go:155-163`「解除退出联动:Hanxi 退出/崩溃不再连带杀本实例」+
        // `store.go:20、:29` **默认 false = 独立常驻**(原注「贴合 QuickLook"开机常驻"本性」)。
        // ⇒ 本位必须 true,否则 `Guard::with_detached` 会按"未授权"拒收(`guard.rs:362-367`),
        // 把 MODULES.md:56 那条「默认驻留政策不能被统一 kill 覆盖」直接抹掉。
        // **接线缺口(如实,2026-12-06 实测)**:`bg-process::Guard::with_detached` 在产品侧
        // **零调用点**(`grep -rn "with_detached" --include=*.rs crates` 只命中定义处),
        // 而装配根退出时无条件 `graceful_stop_all`(`bootstrap.rs:146` → `:3081-3097`)
        // ⇒ 百工今天**做不到**"宿主退了、QuickLook 继续常驻":这一档要的是设置位 +
        // 启动时把 detached 传进 Guard,不是本模块 spec 能表达的。已列交付汇报的接线请求。
        detached_ok: true,
        // 空集 = 刻意不做窗口干预:hanxi `instance/instance.go:124` 原文
        // 「QuickLook 是 GUI 子系统程序,无需隐藏控制台窗口」,`exec.Command` 不带任何
        // CREATE_NO_WINDOW/HideWindow(与 frpc/piik 的 child_windows 相反,那是 CLI 才需要的);
        // 且上游拉起即驻托盘,百工若加 HideWindow 反而是在替用户藏东西。
        spawn_flags: bg_artifact::spec::SpawnFlags::empty(),
    },
    // ── 更新规则 ──
    update: UpdateRule {
        // stable_only:hanxi `version/check_update.go:33-38` 取**首个非 IsPre** 条目比更新
        // (原注「预发布通道(IsPre)不参与更新判定:beta 追新不该给用户普遍点亮信号」)。
        // **这条闸今天有真实淘汰对象**:实测列表 9 条里 `4.1.0` 的 `prerelease=true`
        // (它是摘要链的下边界),而 `latest` 滚动预发布档早已被 tag 形状闸挡在列表外
        // ⇒ "取表头"与"取首个稳定档"在"本机只有 4.1.0 一条可比"时会给出不同结论,
        // 判据必须留在 `facts::stable_head`。
        radar: RadarPolicy::StableOnly,
        // 版本串无后缀噪声:上游 tag 原文就是裸三段号(`4.6.0`),资产名的版本段与 tag 逐字相等
        // (`facts::asset_exact` 实测 55/57 全等命中),hanxi 的展示口径「保持上游裸号 4.5.0,
        // 不加 v 前缀」(`remote.go:196`)⇒ strip_suffixes 留空。
        // 注意 `v0.1.x` 那批带 v 的旧标签靠的是**形状闸出局**,不是靠这里裁后缀。
        strip_suffixes: vec![],
    },
    // ── 怪癖位 ──
    // EXTERNAL_INSTANCES:hanxi 明确分档 —— `instance/instance.go:21` StateExternal 定义 +
    // `:271-300` RefreshExternal(只校正 stopped/failed/external 三态)+
    // `service.go:420-423` 外部实例「本控制台不接管」、`:462-476` Quit 对 external 只给指引
    // 不强杀(原注「互斥体探测拿不到 PID」);前端 `quicklook.ts:107-111` banner 同三档。
    // **不置 SINGLE_INSTANCE_GLOBAL**:互斥体是裸名 `QuickLook.App.Mutex`,
    // hanxi `instance/probe_windows.go:11-14` 原文「非 `Global\` 前缀 = 会话级;托管与用户同为
    // 交互式登录会话,命名空间一致」⇒ 跨会话副本探不到,置位就是写进声明面一条没有依据的判据
    // (与 ccswitch 同结论、不同派生路径:那边是 tauri 插件裸名,这边是上游 App.xaml.cs)。
    // **不置 ELEVATE**:hanxi quicklook 全包 `elevat|管理员|runas|740` 零命中(实测 grep),
    // 上游写盘只在版本目录本体(portable.lock 语义)⇒ 运行期不需要管理员;
    // **不置 DATA_RELOCATE**(配置天然随便携目录,见 data_relocate 注)、
    // **不置 HIDDEN_DEFAULT**(catalog.go:426-437 在册 + navigation.ts:217 归 desktop 组,默认可见)、
    // **不置 NO_KILL_ON_EXIT**(本家进程恒在作业圈内,差异只在 AllowKillOnClose 开关,
    // 见 `facts` 头注第 2 条与 `process.detached_ok`;草案 :64 那位映射错了)。
    quirks: Quirks::EXTERNAL_INSTANCES,
    // ── 动作面:逐条对 hanxi 后端方法,不按"看着像"补钮 ──
    actions: vec![
        // ── 重载配置 = hanxi 的第三个钮(`service.go:478-491` Reload → `engine.Reload()`
        // → 管道投 `Reload`;前端把它挂在扩展槽 `quicklook.ts:97-104`「↻ 重载配置」去 emoji)。
        // **served = Unwired,而且是本家唯一的信使闸门**:这颗钮的**唯一**实现通道就是命名管道
        // 投递,而投递原语在产品侧零消费点(`facts::MISSING_PIPE_CONSUMER`)⇒
        // 现在标 Wired 就是摆一颗点了必败的钮(档案 #32「不许把没做成说成做成」的镜像形态)。
        // 接线完成后翻 `ActionSupport::Wired`,UI 零改动(判据单源 = `ToolAction::served`,
        // 消费点 `host_view::capabilities` 的 `is_wired` 过滤 + `bootstrap::hosted_action`)。
        // proof_class = **Unprovable**:上游收 `Reload` 后重载插件/样式配置,**没有任何可对账的
        // 外部事实**(无窗出现、无 stdout 机读行、状态快照不翻转 —— hanxi `quicklook.ts:97-98`
        // 原注「best-effort 命名管道,**成功不改快照**」)。填 SyncReceipt/StateFlip 都是假判据。
        ToolAction {
            id: "reload".into(),
            label: "重载配置".into(),
            proof_class: ProofClass::Unprovable,
            // 全局动作:重载的是"正在跑的那个实例的配置",与装了哪个版本无关 ⇒ Module。
            scope: ActionScope::Module,
            served: ActionSupport::Unwired,
            title_for: vec![
                (
                    "running".into(),
                    // 只说机制与边界,不承诺结果:百工从不回读上游"配置真重载了没有"。
                    "让正在运行的 QuickLook 重新读取其便携目录里的样式与插件配置(上游按命名管道 Reload 词收;送达与否无法回读)".into(),
                ),
                (
                    "starting".into(),
                    "QuickLook 还在启动,重载配置要等它就绪(管道服务端尚未建立)".into(),
                ),
                (
                    "stopped".into(),
                    // hanxi `instance/instance.go:206-214` 的硬前置:非 running 直接回绝
                    // 「QuickLook 未在运行，无法重载配置」。话术指得到实现面,不假装有目标。
                    "QuickLook 没在运行,没有可重载配置的对象——先按「启动」拉起它".into(),
                ),
                (
                    // external 档必须点名"百工不认识那个 pid":hanxi 探的是互斥体
                    // (`probe_windows.go:23-31`),拿不到外部实例句柄;而管道名只含**当前用户 SID**,
                    // 投递对象其实"是哪一个 QuickLook"取决于谁占着服务端 —— 这句话不能省。
                    "external".into(),
                    "检测到你自己启动的 QuickLook 实例。重载配置会投向当前占着命名管道服务端的那个实例,百工不认识它的进程身份;需要精确生效请用它自己托盘菜单里的对应项".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装,没有可重载配置的对象".into(),
                ),
                (
                    "failed".into(),
                    "百工启动的实例已异常退出,先按「刷新」把状态读新再决定".into(),
                ),
            ],
        },
        // ── 结束外部实例(D23 声明位;三条资格判据逐条核对,判据表在 tests/terminate_action.rs)──
        // 1. `Quirks::EXTERNAL_INSTANCES` 已置位 ⇒ 泵真会报 external(hanxi 5s 轮询 + GetStatus
        //    复探,`service.go:24`/`:107-126`/`:400-412` 同族口径),出钮条件成立;
        // 2. `process.exe = "QuickLook.exe"` ⇒ 圈外候选 pid 有坐标(`guard::external_pids` 按名枚举);
        // 3. **本家无窗可投** ⇒ 话术走"无窗口可投、当场强杀"那一档(判据同 frpc,
        //    见 `terminate_action.rs::windowless_modules_never_promise_a_graceful_exit`)。
        // **served = Wired**:动词路由不看模块(`bootstrap.rs:582-584`),引擎面完整
        // (单目标、身份回显确认框、永久拒杀名单、审计、survivors 如实分述)——
        // 它与 reload 的分档差别**不是笔误**:强杀走的是按 pid 的进程终止,不经命名管道,
        // 所以信使没接线也照样能服务(反过来把这条标 Unwired 就是反向谎报,bcu 刚为这个返工)。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            // 成败靠回执 + 再探:TerminateReport{stage,ended,forced,survivors} 可回读,
            // `Ok` 不等于成功(AlreadyGone = 它本来就已退)⇒ SyncReceipt,不填 Unprovable。
            proof_class: ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    // 骨架取 frpc 同词(无窗模块的必含件都在),本家两处实情:
                    // ① 这是"你自己启动的那一份",百工不认识它的进程身份(hanxi 侧连 PID 都拿不到,
                    //    `service.go:462-466` 只回指引);
                    // ② 它一死,空格预览当场停用 —— 这是用户能直接感知的后果,必须先说。
                    "结束你自己启动的 QuickLook 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID)。它是托盘常驻程序,没有可投的窗口,优雅退出信号没有窗口可投——所以默认档也是当场强杀、不消耗宽限,不会先请它自行退出(结束它本身对系统无损:抓空格的是进程内低级键盘钩子,随进程终止由系统自动摘除)。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。空格预览会随它停用,实际走到哪一档以回执为准。".into(),
                ),
                ("running".into(), "这是百工自己启动的 QuickLook 实例,停它请走「退出」;这颗钮只针对你自己启动的外部实例".into()),
                ("starting".into(), "百工自己的 QuickLook 实例正在启动;这颗钮只针对你自己启动的外部实例".into()),
                ("quitting".into(), "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into()),
                ("stopped".into(), "现在没检测到 QuickLook 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into()),
                ("absent".into(), "这一页报的是未安装,没探测到 QuickLook 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into()),
                ("unconfirmed".into(), "QuickLook 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into()),
                ("failed".into(), "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into()),
            ],
            ..Default::default()
        },
        // 导入本机副本:hanxi 一等动词(`service.go:357-386` ImportLocal +
        // `version/manager.go:361-419` 整套迁移;前端 `quicklook.ts:58-67` prompt
        // 「请输入本机 QuickLook 便携目录完整路径(含 QuickLook.exe 与 portable.lock…)」)。
        // **served = Wired(2026-12-06 实况)**:引擎件 `bg_app::importctl` 已落地并有装配根
        // handler(`bootstrap.rs:663` 的 `"import_local"` 臂),递归复制树在
        // `importctl.rs:749-790`(`MAX_DEPTH = 64`,深度 1507 条插件树绰绰有余)⇒
        // 判据 = "有真 handler 才许标",与信使无关的动词不许被管道那条误伤。
        // **scope = Module**:版本是导入的**产出**不是宾语(宾语是源目录),挂 Version 时
        // "本机装了、百工什么都没装"这一档根本没有行可点(airsnip/flclash/rufus 同批口径)。
        ToolAction {
            id: "import_local".into(),
            label: "导入本地副本".into(), // quicklook.ts:133 「⇥ 导入本地便携目录」去 emoji/后缀
            // SyncReceipt:整树复制 + 落账由百工同步做完,版本目录出现新条目即可回读;
            // 拿不到真 PE 版本时落 `imported-<sha256 前 12 hex>`(hanxi `manager.go:376-384`,
            // 百工侧 `tree::is_imported_token` 认)⇒ 不许写"无法确认送达"。
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    // 本家独有的一句:收的是**整套目录**(exe + 原生 DLL + QuickLook.Plugin 插件树),
                    // 依据 = hanxi `manager.go:361-366` 原注「只搬 exe 无法运行,故递归迁移整个目录
                    // (连用户已有的 .config 设置一并保留)」—— 与 ccswitch 的单 exe 导入不同族。
                    "收纳本机已有的 QuickLook 便携目录整套(含 QuickLook.exe、portable.lock、原生 DLL 与 QuickLook.Plugin 插件树);配置随便携标记存于该目录内,一并搬入".into(),
                ),
                (
                    "stopped".into(),
                    // 与 hanxi 的有意差异必须说出口:百工**不补写** portable.lock,缺即拒收
                    // (`facts::IMPORT_REFUSES_MARKERLESS`,判据 `importctl.rs:492-498`)。
                    "收纳本机已有的 QuickLook 便携目录整套;缺 portable.lock 或 QuickLook.Native64.dll 的残缺目录百工不收(与 hanxi 替残缺包补写标记的路线不同,这里只闸不补)".into(),
                ),
                (
                    // 运行中拒导入是硬前置:hanxi `service.go:367-369`「QuickLook 正在运行,
                    // 请先退出再导入」,理由原文「运行中的 exe/DLL 被 Windows 独占,拷贝必然失败」。
                    "running".into(),
                    "QuickLook 正在运行,请先退出再导入(运行中的 exe 与插件 DLL 被系统独占,拷贝必然失败)".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 QuickLook 实例在运行,请先退出再导入(运行中的 exe 与插件 DLL 被系统独占,拷贝会当场失败)".into(),
                ),
            ],
        },
        // 「打开位置」:hanxi `service.go:388-398` OpenDir(dir) → `windows.RevealDir`
        // (原注「刻意不走 explorer.exe <file> 的"执行"语义」,前端 `quicklook.ts:69-72` 行内钮)。
        // 引擎 handler 在(`bootstrap.rs:585-589`),默认 Wired;摆位由 `host_view::BAND_SLOTS` 单源决定。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            // Unprovable:explorer 拉起不回话(与 airsnip/rufus/ccswitch 同钮同档)。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 上游仓库页:hanxi `service.go:571-592`(RepositoryURL/OpenRepository → `remote.go:36`);
        // 引擎 handler 在(`bootstrap.rs:646-653`),默认 Wired。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // **不提供 open_window / 打开设置**:上游无唤窗契约 —— hanxi
        // `instance/prober.go:13-15` 原文「二次无参拉起只弹"已在运行"框后自退,不会 show+focus
        // 任何窗口——故本引擎刻意不做 OpenWindow 信使路径,托管侧"打开设置"只能引导用户点托盘图标」
        // + `module.go:11-13`「前端以提示条如实指引,不造假按钮(同 keyviz 先例)」。
        // 连标 `Unwired` 都不行:那等于宣称"接上管道/信使后百工能唤窗或代发预览",而这条通道
        // 在上游根本不存在(与"切换供应商"在 ccswitch 里的处理同判据)。
        // **不提供 create_shortcut**:hanxi quicklook 无该 RPC(全包 grep CreateDesktopShortcut
        // 零命中,同 family 只有 airsnip/openidea/flclash/bcu/ccswitch 有)⇒ 声明它=假入口。
        // **不提供任何"预览/发空格/Toggle/Invoke"动词**:见本文件头注与 `facts` 头注的性质结论。
        // **不提供 set_active/uninstall 的声明**:类型化入口已覆盖(`pump::typed_hosted_call`),
        // 在册各家无一例外,不再叠第二份名单。
    ],
    // **false**:上游没有可唤的主窗 —— 托盘程序,预览窗只在按空格那一刻存在,设置窗口只能由
    // 用户左键托盘图标打开(hanxi `module.go:11-13`、`prober.go:13-15`)。本位 false 的连带效果
    // 正是想要的:「打开窗口」钮不下发(`host_view::capabilities` 按本位出位),
    // 而 terminate 那条判据里本家因此属"无窗档"(见动作表注 3)。
    has_main_window: false,
    // 无 stdout 面:hanxi 全仓 StdoutPipe 只有 frpc/piik 两家(`Spec::has_stdout_log` 字段注),
    // quicklook 全包零命中(实测 grep);GUI 子系统程序,日志区渲染即空壳。
    has_stdout_log: false,
    // **空串 = 该工具没有独立配置目录**(字段注的合法取值):QuickLook 的配置随 `portable.lock`
    // 落在版本目录本体(hanxi `store.go:14-15` 原注「与 QuickLook 自身的用户配置(便携目录内的
    // *.config,随 portable.lock 走)无关——托管侧只存"用哪个版本、是否随 Hanxi 退出"两件事」)。
    // 所以"打开数据目录"与"打开位置"是同一个落点 ⇒ 不另造第二颗钮,也不填一个假记号。
    config_dir: String::new(),
    // `remote.go:36` RepoURL() = https://github.com/QL-Win/QuickLook(2026-12-06 实测 200)。
    repo_url: facts::REPO_URL.into(),
    // hanxi 无建快捷方式 RPC(见动作表尾注)⇒ 空串 = 不提供该入口。
    shortcut_name: String::new(),
    // ── 落位/卸载通道 ──
    // 便携解包:官方 zip 解进 `versions/quicklook/quicklook_<X.Y.Z>/`,进程由 JobObject 托管
    // (hanxi `instance/prober.go:1-5` 包注)。四档语义取 `InstallChannel::portable_zip()` 默认值,
    // 逐条有出处:
    // · 真相 = DirAnchor:`manager.go:105-160` ListInstalled 按目录扫描 + 三锚点 stat;
    // · hosts_process = true:`instance/instance.go:125-166` 起进程并绑 Job(变体含 detached);
    // · requires_elevation = false:下载 + 解包不碰系统,且百工装配根对 true 直接拒装
    //   (`bootstrap.rs:2279-2284`「百工不代跑提权安装——未接线」),运行期也不需要(见 quirks 注,
    //   **与 `Quirks::ELEVATE` 是两条轴**,`MODULES.md §6.1` 第 3 条);
    // · residue = DirOnly:删版本目录即净(插件树与配置都在目录内),不写注册表、不留服务。
    install_channel: InstallChannel::portable_zip(),
    // **不退** —— 而且是本家的产品事实而非缺省:QuickLook 的本性是"开机常驻等按空格",
    // 没有任何空闲语义可言(hanxi quicklook 全包 `idle|空闲` 零命中,实测 grep;
    // 全仓唯一带阈值闲退的是 ccswitch)。默认 Never 在这里恰好就是正确答案。
    idle_policy: IdlePolicy::Never,
    // Never 档本位无意义(不巡检),按"漏填不改变行为"留 false,不自造第二份判据。
    idle_requires_window_closed: false,
    // **不设功能下限闸**,三条理由:
    // ① 语义不对:`min_version` 说的是"装了也起不来"(piik 的 `minHostedVersion` 原注),
    //    而 QuickLook 4.0.2 及更早的出局理由是**上游没提供官方摘要**,老版本装得上也跑得动
    //    (与 rufus `spec.rs:346` / flclash `:294` / windterm `:432` 同判据同口径);
    // ② 列表闸替不了:百工的列表层没有"无摘要即出局"这一位
    //    (`fetch::parse_releases_body` 只过 draft;`bootstrap.rs:2383-2385` 无摘要即不核摘要)
    //    ⇒ 拿 min_version 填 4.1.0 只能**碰巧**对上今天这一刀的淘汰集,把时间快照当摘要闸用,
    //    真缺口照旧没修(已列交付汇报的引擎接线请求);
    // ③ 落位闸兜得住下半边:实测 0.x 老包缺 `portable.lock`/`Native64.dll`(`MEASURED_LEGACY_SHAPES`),
    //    `layout.required` 会在落位时如实拒装,不会出现"装了个跑不起来的版本"的假已装。
    min_version: None,
    // 进雷达:hanxi 实现了 `extapi.UpdateChecker`(`module.go:103-108` 直调
    // `version.Manager.CheckUpdate`,`check_update.go:16-21` 的"廉价承诺"契约:不写盘、不懒激活)。
    radar_opt_out: false,
    // **false**:配置随便携目录走,每个托管版本一份,外部自启的副本读的是**它自己**那份目录
    // (hanxi `store.go:14-15` + `prober.go:16-17` 的 portable.lock 语义)。
    // 与 ccswitch/openidea/airsnip 那批"上游把数据做成全局单份"的模块**相反**,这里没有连带效果
    // 要免责。唯一真实的共享态是**单实例互斥体**:外部副本在场时托管实例起不来
    // (上游 EnsureFirstInstance 弹"已在运行"框后自退,`prober.go:13-15`)——
    // 那是启动失败话术(见 `quit_advisory` 与 `facts` 头注),不是数据目录共享。
    data_dir_shared_with_upstream: false,
    // 卸载确认框附注:逐字取 hanxi 前端实证文案(`quicklook.ts:49-51` 的确认框 description
    // 「该版本托管目录将被删除,不可恢复。(便携目录内的设置一并删除,不影响其它版本)」),
    // 按本仓口径去掉换行与括号套叠,保留"设置一并删除/不影响其它版本"两个事实 ——
    // 与 `residue = DirOnly` 配套:删的是版本目录,而配置**就住在**那里面(这句必须说,
    // 否则用户以为样式设置在他自己的用户目录里)。
    uninstall_advisory:
        "该版本隔离目录将被删除,不可恢复;便携目录内的样式与插件设置一并删除,不影响其它托管版本"
            .into(),
    // **退出告示(必须先说的那句)**:本家的"后果"不是数据损坏,而是**功能当场停用** ——
    // QuickLook 的价值就是"选中文件按空格出预览",进程一停预览即失效
    // (hanxi `service.go:445-447` 回执「已启动:在资源管理器选中文件按空格即可预览」、
    // `quicklook.ts:157`「已开启:Hanxi 退出时一并关闭 QuickLook(空格预览随即停用)」)。
    // 第二句是"怎么把它装回来"的指引:上游没有唤窗/唤设置的契约,重启只能靠百工的「启动」
    // 或它自己的托盘(机主手册口径,`module.go:11-13`)。
    // **不许写"优先管道优雅退出、宽限后强杀"**(hanxi `quicklook.ts:93` 原话):百工今天
    // 没有那条通道(`quit_signal` 注),说了就是拿没接线的机制给用户做承诺。
    quit_advisory:
        "退出后空格预览当场停用:在资源管理器或文件对话框里选中文件按空格不再有反应,样式与插件设置的入口只剩该系统托盘图标(上游没有程序化唤窗/唤设置契约)。要恢复预览,重新按「启动」拉起它即可。".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "quicklook",
    name_cn: "QuickLook", // hanxi catalog.go:428 与 module.go:53 `Info().Name` 同值
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:模块 id / 上游仓库名 / 产品名 / 用途词(frpc「内网穿透」同族口径;
    // 首词恒为 id 本身)。大小写与分词两种拼法都得能搜到,再加机主的中文叫法。
    aliases: &[
        "quicklook",
        "quick look",
        "空格",
        "空格预览",
        "预览",
        "yulan",
    ],
    hidden: false,
    // 组归属三证:hanxi catalog.go:430 `Category: "desktop"` +
    // frontend/src/constants/navigation.ts:217 `quicklook: 'desktop'`
    // + module.go:64 Nav `Group: GroupDesktop`(三处同词)。
    category: "desktop",
    // D32/D41' 裁剪口径(registry.rs:26-38 的唯一成文处):catalog.go:429 的长 Description
    // 「开源空格秒预览工具 QuickLook：便携 zip 托管安装、JobObject 启停、命名管道优雅退出与运行状态探测」
    // 取到首个「：」为止,尾部无括号附注 ⇒ 成品。「：」后是子功能列举,按口径整段丢弃
    // (与 rufus/bcu/ccswitch/mangodisk 同判据:那条枚举里恰好含"命名管道优雅退出",
    //  而它正是百工今天**没接线**的那件事 —— 裁剪口径顺手避免了悬停文案替未接线的机制背书)。
    description: "开源空格秒预览工具 QuickLook",
};
