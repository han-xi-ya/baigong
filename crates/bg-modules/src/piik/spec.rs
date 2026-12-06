//! piik(Piik 屏幕分享)的声明面 —— 托管家族**第一件 headless 服务**:
//! 无窗、无托盘、无提权、界面 = 系统浏览器里的本机 HTTP 页。
//!
//! **实证基线(2026-12-06 重跑,`../hanxi/internal/modules/piik/` 逐文件读 + 上游 API/
//! 中央目录实测,数值单源在 `facts.rs`)**:
//! - **有无窗:无**。hanxi `service.go:6-8` 包注原文「piik 无自有窗口、无托盘、无 WebView2
//!   依赖,产品 UI 就是系统浏览器里的 http://127.0.0.1:<port>/ 页面」+
//!   `instance/prober.go:38-40`「无托盘、无 quit CLI——'唤窗'语义在 Piik 上不存在窗口,
//!   等价物是打开本机界面」+ `instance/instance.go:330-331` 无窗拉起(CREATE_NO_WINDOW +
//!   HideWindow,`instance/child_windows.go:10-21`)。⇒ `has_main_window: false` 与
//!   `spawn_flags` 两旗是同一事实的两侧(对照 frpc `spec.rs:43,144-148` 同形制)。
//! - **就绪靠什么:双因子**(进程名 `piik-app.exe` ∧ 分配端口回环可连),
//!   不是端口单因子、更不是"有进程即就绪":`instance/prober.go:69-72` `readyFact`
//!   `port > 0 && ProcessRunning() && PortListening(port)`;`service.go:76` 20s 上限 +
//!   `:750-758` 超时话术点名端口。百工侧 `bg-process/src/ready.rs:28-54` 已实装同合取,
//!   `ReadyProbe::dual_factor` 就是为此形而设(`bg-artifact/src/spec.rs:462-493`)。
//! - **停机:优雅通道存在,但它是 stdin 而不是窗口**。写一个 `'\n'` 触发上游官方优雅停
//!   (`instance/instance.go:433-449`),6s 宽限(`:31-34`)覆盖上游内部 5s 预算,兜底
//!   JobObject 整树终止(孙进程 cloudflared/piik-capture 只能死在这一步,stdin 管不到它们,
//!   `instance/prober.go:19-24`)。**这条与"无窗模块不许承诺优雅退出"不冲突**:那条判据管的是
//!   **外部实例强杀那颗钮**(D23 的 `terminate_external` 走窗投递,对无窗目标必落
//!   `TerminateStage::ForcedNoWindow`),本条管的是**百工自己 spawn 的那一代**(有 stdin 管道句柄)。
//!   差别就在句柄归属:自己拉起来的孩子才有管道可写,机主自己双击裸 exe 起的那个没有。
//! - **数据目录:改道型**。<百工/Hanxi 数据根>/piik/{client.json,logs}
//!   (`service.go:90-95`+`:188-190`+建目录 `:571-580`);上游默认落点 `%APPDATA%\Piik\client.json`
//!   被 CLI `--config/--log-dir` 改道(`service.go:33-41` 对旧"数据不改道"裁决的推翻性回填)。
//!   跨版本共享、删版本不删数据(`version/manager.go:346-352` Remove 只删版本目录 +
//!   `service.go:905-923` MetaHints 第 6 条)。
//!
//! **三条今晚实测出的接线拦路石(逐条 grep 原文见交付汇报;判据在 `tests/piik_spec.rs`)**:
//! 1. **通用启动链灌不进本家需要的两枚上下文**:`Guard::start` 对含 `{port}` 的 args 要求
//!    `with_port_base`、含 `{config}/{logdir}` 的要求 `with_data_dir`,否则当场 Refused
//!    (`bg-process/src/guard.rs:325-353`),而装配根借守卫只走 `Guard::new(…spec.process.clone())`
//!    (`bg-app/src/bootstrap.rs:3006-3010`),这两个 setter 与 `wait_ready`/`with_log_sink`
//!    在 `crates/bg-app/src` 全部**零消费点**(2026-12-06 grep 实测)。⇒ 点「启动」今天拿到的是
//!    一句明确拒语(不是假成功),本家**不能算已接通**;`facts::ARGS` 仍按上游定形声明,
//!    等装配根补那两枚 setter 即生效(声明侧先于实现侧,同 `detached_ok` 的既有纪律)。
//! 2. **恒裸名资产与选择核正面冲突**:`AssetRule::pick` 要求版本段出现在资产名里
//!    (`bg-artifact/src/spec.rs:150-168`),piik 的名字不含版本段(实测 51/53 release 裸名恒定)
//!    ⇒ 远程下载链今天必回「无匹配资产」;本地导入链不经过它,是今天唯一能把东西装进托管根的通路。
//! 3. **v1.1.0~v1.5.0 的 zip 带目录条目 `./`**,百工解包核把它归一成空串并判 `ZipSlip`
//!    整包拒装(`bg-artifact/src/unpack.rs:236-274`)⇒ 那 8 个版本即便越过第 2 条也装不上;
//!    这**不是**改 `min_version` 的理由(功能轴 vs 工具轴,见 `facts::ZIP_SHAPES` 注)。
//!
//! **雷达退订是产品裁决,不是欠账**:hanxi `module.go:6-13` 原文「刻意不实现
//! extapi.UpdateChecker(仓内首例:不是契约欠账,是主动不挂雷达)…后人勿把它当遗漏顺手补上
//! CheckUpdate;version 包比较链(check_update.go)保留,雷达接线拒绝」——上游 22 版/14 天的
//! 日更风暴(实测 today 累计 53 版),挂雷达等于红点每天重亮。百工侧用
//! `radar_opt_out: true` 表达,**不用 `Source::None`**(后者会连版本表一起抹掉,
//! `bg-artifact/src/spec.rs:1455-1479` 的两条轴正交性就是为这一家立的)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, DataRelocate, IdlePolicy, InstallChannel,
    InstalledProof, Layout, PortableZip, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy,
    ReadyProbe, RelocateVia, Residue, Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "piik",
    // 展示名:hanxi `app/catalog.go:380` Name 与 `module.go:42` Info().Name、`module.go:60`
    // Nav Title 三处同值「Piik 屏幕分享」⇒ 无歧义可裁(取名档同 ccswitch/termora)。
    name_cn: "Piik 屏幕分享",
    // GitHub Releases(hanxi `version/remote.go:27-28`;per_page 引擎统一 100,
    // bg-artifact/src/fetch.rs:222,hanxi 同值 :145)
    source: Source::Github {
        owner: facts::REPO_OWNER.into(),
        name: facts::REPO_NAME.into(),
    },
    // **裸名精确匹配,不带星号也不带版本段**:hanxi `version/remote.go:39-42` 常量 +
    // `:197-206`「assetName 19 连版稳定,名字不含版本段,无须做版本一致性核验」的
    // `a.Name == assetName` 全等比对。无星号的 pattern 在 `glob_match` 里就是全等
    // (`bg-artifact/src/spec.rs:174-192`),与 hanxi 同判据。
    // 同发布另挂的 `piik-<shortsha>-windows-amd64-runtime.zip`(内含 piik-server.exe,
    // server 侧运行时分发,与本机托管形态无关)**天然不被这枚 pattern 选中**
    // (hanxi `version/models.go:22-24`;实测 v2.9.0 资产矩阵里两枚同时在场)。
    // 与引擎的冲突(裸名 ⇒ pick 的版本段核验落空)已在本文件头注拦路石 2 登记。
    // 裸名恒定 ⇒ 走**两遍**形制(第一遍要版本段、落空再按纯 glob 兜第二遍;
    // 该形制的第二遍只在无通配符的精确名上走,见 `bg-artifact/src/spec.rs` 的 `PortableZipBareName`)。
    // 单遍时代远程链恒回「无匹配资产」,本地导入是唯一能把东西装上的路。
    asset: AssetRule::PortableZipBareName {
        pattern: facts::ASSET_NAME.into(),
    },
    layout: Layout {
        // 版本目录 `piik_<版本>`(hanxi `version/manager.go:44-49`);zip 根平铺 ⇒ 包装层
        // 过滤不参与定位(termora 那条"固定名包装层不许带下划线"的坑本家不成立,
        // 依据是实测中央目录:条目直接是 piik-app.exe / runtime/…,见 facts::ZIP_SHAPES)
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点即主 exe(与 `process.exe` 同名同扩展名族,两条真相不分家:
        // `tree::has_anchor` 按文件名大小写不敏感比 `bg-artifact/src/tree.rs:461-474`)
        anchor: facts::EXE_NAME.into(),
        // 没有"另一种 exe 名"可回退:hanxi 的 ResolveExe 只有 `dir/piik-app.exe` 一条
        // (`version/manager.go:354-368`,不在即报"版本 %s 安装损坏"),不存在第二锚点
        fallback: None,
        // **拒装四条 = 锚点 + 这三条**,逐字对 `version/manager.go:464-489`:主 exe 非空
        // 普通文件(锚点档,由 `tree::has_anchor` 守)、`runtime/` 是目录、
        // `runtime/{native/piik-capture,tunnel/cloudflared}.exe` 是非空普通文件。
        // 文档族 **不进本清单**(#146 事故:把上游从未存在的 `NOTICES` 钉成拒装条件 ⇒
        // 远程+导入自始没装成过一个版本,夹具照实现反推所以全绿)。实测这三条在
        // v1.1.0~v2.9.0 的每个包中央目录都在场(条目录像见 facts),但"在场"不是钉闸的理由。
        required: facts::REQUIRED_ITEMS.iter().map(|s| (*s).to_string()).collect(),
        // **锚点恒在落位根本体,不许剥包装目录**:hanxi 的自检直接
        // `os.Stat(filepath.Join(staging, exeName))`(`version/manager.go:469`)并把
        // `checkPiikLayout(staging)` 跑在**中转根**上(`:307` 的调用序:解包(`:299-305`)→自检→落位(`:326-341`);导入链同闸:`importlocal.go:33` 先对源目录跑、`:64` 再对中转目录跑),
        // 全仓没有任何"回看单层子目录"的分支;目录结构还是兄弟路径解析的前提
        // (`manager.go:20-21`「runtime/ 双 exe 按 exe 所在目录相对解析——目录结构不可拆」)。
        // ⇒ 与 flclash 同档(`bg-artifact/src/spec.rs:218-233` 的实证段),不是保守填空。
        anchor_at_root: true,
    },
    process: ProcessRule {
        exe: facts::EXE_NAME.into(),
        // 上游定形四对参数(`instance/instance.go:271-283` buildArgs,原注「阶段 0 实锤
        // 参数面的单点拼装」);三段动态值写成引擎占位符,由 `guard::expand_args`
        // 在 spawn 时刻展开(`bg-process/src/guard.rs:865-903`)。
        // **文件名 client.json 留在方言侧**:`{config}` 给的是托管目录根,引擎刻意不猜文件名
        // (expand_args 头注原话「方言在 spec args 里自拼 "{config}/client.json"」)。
        args: facts::ARGS.iter().map(|s| (*s).to_string()).collect(),
        // **只注入这一枚**(hanxi `instance/instance.go:285-291` buildEnv 返回单元素切片)。
        // 它是三件事的总开关:stdout 机读字段、stdin 收任意字节优雅停、错误进 stderr,
        // 并闸掉上游"自动拉浏览器"(`instance.go:285-287` 原注)⇒ 漏填这一条,
        // 下面的 `quit_signal: StdinLine` 就退化成"直接强杀却自称优雅",
        // `has_stdout_log: true` 也失去内容来源。追加式语义(继承现环境再叠加)的契约出处
        // 与"不许整份覆盖"的理由见 `bg-artifact/src/spec.rs:257-279`;执行面
        // `bg-win32/src/spawn.rs:386-395` env_block 已按 `std::env::vars_os()` + 追加实现。
        env: vec![(facts::ENV_GATE_KEY.into(), facts::ENV_GATE_VALUE.into())],
        // 无窗:两个类名/标题位都不填(填了就是给引擎一条不存在的寻窗路;
        // `bg-process::Guard::activate` 的直唤档在这家永远探不到窗,如实报未响应)
        window_class: None,
        window_title_like: None,
        // **互斥体:无**。hanxi `version/models.go:25-26` 原文「无单实例 mutex
        // (8787 端口绑定即事实互斥)、无托盘、无 quit CLI」、`instance/probe_windows.go:12-14`
        // 「上游无单实例 mutex——8787 端口绑定即事实互斥,进程名是唯一稳定标识」、
        // `service.go:80-84` 同口径。⇒ `Quirks::SINGLE_INSTANCE_GLOBAL` 不置位,
        // 互斥面由端口试绑承担(`ports::port_bindable` 通配 bind 即绑即放,
        // `bg-process/src/ports.rs:26-31` 逐字对 hanxi `service.go:513-529`)。
        mutex: None,
        // 无信使协议:没有管道、没有 COPYDATA、没有 second-instance 交接
        // (`version/models.go:25`;二次拉起的结果是**另占一个端口的第二个服务**,
        // 百工侧靠端口分配器化解,见 next 行的 args)。
        messenger: None,
        // **数据改道 = 服务型第一义务**,手段是上游官方 CLI 开关(不是 junction、不是 env):
        // hanxi `service.go:33-41` 原文「阶段 0 后续实锤上游有官方改道开关——CLI `--config <路径>`
        // 与 `--log-dir <目录>`(默认落 %APPDATA%\Piik\client.json)…本层托管启动**恒注入**
        // 数据根下的 <数据根>/piik/client.json 与 <数据根>/piik/logs:照 DBX 裁决口径,路径与
        // activeVersion 无关、跨版本共享,删版本不删数据」。
        // `native_dir` 填的是**改道前**的落点(给告示用,不是给用户开的门;门在 config_dir);
        // 执行面今天靠 `args` 的两个占位符(已由 bg-process 展开),本位是**领域事实 + 授权**
        // —— `bg-app`/`bg-process` 对 `data_relocate` 零消费点(termora 同口径批注)。
        data_relocate: Some(DataRelocate {
            native_dir: Some(facts::UPSTREAM_DEFAULT_CONFIG.into()),
            via: RelocateVia::CliFlag,
        }),
        // 6000ms:**覆盖上游内部 5s 停机预算 + 余量**(hanxi `instance/instance.go:31-34`
        // 原注),不是家族基准 2000。档位谱里 6000 那一档点名本家
        // (`bg-artifact/src/spec.rs:296-306`)。语义读法:等"投出优雅信令之后"的上限;
        // 本家用不到"投出 0 个窗即不耗宽限"那条(那条属 WM_CLOSE 档),
        // StdinLine 档的判据是"通道在场"(guard.rs:548-570)。
        grace_ms: Some(facts::GRACE_MS),
        // **双因子就绪**——本家是 `ReadyProbe` 这个结构存在理由的原型(hanxi
        // `instance/prober.go:69-72` readyFact 合取 + `:65-67` 150ms 轮询 +
        // `service.go:76` 20s 上限 + `instance/probe.go:14-16` 400ms 拨测)。
        // 端口因子取**引擎现场分配**的那个口(8787 起被占 +1,候选 ≤10),不在结构里重复声明;
        // "进程活着"单独一律不算就绪(任务书验收判据 3),这条的代码形态就是
        // `ReadyProbe::satisfied` 的合取,判据由 `tests/piik_spec.rs` 钉住。
        // 孙进程不作存在性判据:因子一只认 `piik-app.exe`(hanxi `instance/probe.go:8-12`
        // 原文「runtime 双 exe 孙进程为异名…绝不能作为存在性判据(它们是可选载荷)」),
        // 百工侧 `pids_by_name` 按全名比较,异名件根本进不了名单。
        // **接线现状如实**:合取核已在 `bg-process/src/ready.rs`,但装配根的启动链
        // **不调** `Guard::wait_ready`(crates/bg-app/src 零命中)⇒ 通用启动今天把
        // "spawn 成功 + 进程在场"当 running,正是本家明令不许的假就绪档;
        // 缺口登记在 `mod.rs` 的 ready.policy 投影与本文件头注拦路石 1。
        ready_probe: Some(ReadyProbe::dual_factor(facts::EXE_NAME)),
        // **优雅通道 = stdin 一行**(hanxi `instance/instance.go:433-449`:写 '\n' →
        // waitClosed(6s) → 兜底前先 `Close(stdin)` 给 EOF 机会 → JobObject 整树终止)。
        // 生效确认 = 进程真的退出,不是写入返回成功(`:439-440` 原注「写失败不致命」)。
        // **不是 `Immediate`**:Immediate 档的适用面是"根本没有窗可投、也没有 stdin 通道"
        // (`bg-artifact/src/spec.rs:519-524`),本家恰恰有上游官方 stdin 通道,填错就把
        // 兜底当主通道;也**不是 `WindowClose`**:一条窗都投不出去,WM_CLOSE 档在这里
        // 等于白等一档 grace 再强杀。
        // 执行面已接线(`bg-process/src/guard.rs:548-570` 真写 `'\n'`、`:628-634` 强杀前
        // close_stdin),管道本体在 `bg-win32/src/spawn.rs`(三管道 CreateProcessW 前建好)。
        quit_signal: QuitSignal::StdinLine,
        // 强杀后另等 10s 收口(hanxi `instance/instance.go:35-37` settleTimeout「强制终止后
        // 等待 wait 协程收口(终态回写完成)的上限」,消费点 `:395`、`:450`)。
        // 与 grace 是两件事:那位等"进程自愿退出",本位等"已终止但账未收尾"。
        // **消费点已收口**(2026-12-06 实测,不再是 spec.rs 注释里那句"当前无消费点"):
        // `bg-process/src/guard.rs:636-660` kill_tree 之后按 settle_timeout_ms 等进程真没,
        // 耗尽即如实报「已下达终止但未收口」,不谎报已停。
        settle_timeout_ms: Some(facts::SETTLE_TIMEOUT_MS),
        // 家族级"随宿主退出"开关在本家**存在且默认为关**(hanxi `store.go:27`
        // `followOnExit: false // 默认 false：服务独立运行，不随 Hanxi 退出`、
        // `service.go:740` `Detached: !s.store.GetFollowOnExit()`、`:991-1004` shutdown
        // 只在开关开启时 `engine.Stop()`):本家默认形态就是**活过宿主继续开播**。
        // 填 false 等于把这条机主可见的产品事实抹掉(MODULES.md §6.3 的 detache_ok 全表判据);
        // 注意本位是**授权位不是默认值**,且执行面今天仍不生效:装配根从不调
        // `Guard::with_detached`,bg-app 也没有"不随百工关闭"的勾选入口
        // ⇒ UI 不得因本位为 true 就出那颗勾(同 `bg-artifact/src/spec.rs:369-379` 的硬批注)。
        detached_ok: true,
        // **两枚窗口旗都设**(hanxi `instance/child_windows.go:10-21`:`createNoWindow =
        // 0x08000000` + `HideWindow: true`,原注「piik-app.exe 若不加此标志拉起会闪黑窗
        // (frpc 同款问题与同款解法)」;消费点 `instance/instance.go:330-331` + `:172-174`)。
        // 与 frpc 同值(`frpc/spec.rs:39-43`),与 has_main_window:false 是同一事实两侧。
        // 执行面现状:`bg-win32::process::SpawnOptions` 只有 hide_window 一位,
        // `guard.rs:379-385` 的判据是"两 bit 任一置位即两旗全设"(hanxi 单设一个仍闪黑框的
        // 实证结论),故填漏一侧不会把已知病形带进现场。
        spawn_flags: SpawnFlags::CREATE_NO_WINDOW.union(SpawnFlags::HIDE_WINDOW),
    },
    update: UpdateRule {
        // tag 恒 `vX.Y.Z`,实测 draft/prerelease 零命中(facts::TAG_PATTERN 注)⇒ 只认 stable。
        // 本位在 piik 上**今天不参与红点判定**:radar 侧先被 `radar_opt_out` 挡掉,
        // 见下面那条正交性说明 —— 填 StableOnly 是把上游形制记全,不是给雷达开口。
        radar: RadarPolicy::StableOnly,
        // 无噪声后缀可剔:tag 与展示版本只差一个 `v` 前缀(hanxi `version/manager.go:44-46`
        // 「目录名不带 v、展示版本号带 v」,由引擎的 v-剥离与 versioncmp 处理)
        strip_suffixes: vec![],
    },
    // ── 怪癖位:两条置、四条不置,每条给实证 ──
    // **EXTERNAL_INSTANCES 置位**:hanxi 是**五态**词表且有专职轮询
    // (`instance/instance.go:44-60` StateExternal;`service.go:234-260` activate 起 5s ticker
    // 调 RefreshExternal;`service.go:694-724` Start 遇 external 直接回"托管启动未执行"指引、
    // `:873-892` Quit 遇 external 明确"不越权终止")⇒ 这一页会真出现 external 态,
    // 而"支持强杀机主自起的副本"是百工新增的显式动作(D23),由 terminate_external 补上。
    // **DATA_RELOCATE 置位**:改道是本家的第一义务(见 process.data_relocate 注),
    // 与 termora 同一档形制(两家都改道、都不共享上游数据)。
    // **不置 ELEVATE**:上游 manifest **asInvoker**,hanxi `service.go:26-28` 原文
    // 「无提权通道:上游 manifest asInvoker,#17 三重契约(740/elevateHint/ElevateRestart)
    // 一律不接线」、`version/models.go:25` 同记。⇒ 装配根 `run_elevated`/`is_elevated`
    // 零消费点这件事**对本家任何动作都不构成降级理由**(任务书引擎事实 3 的反向核对,
    // 与 mangodisk `elevate.contract` 同判据);`install_channel.requires_elevation` 同理为 false,
    // 两条轴各管一头(装这一步 / 应用本身),不许混登。
    // **不置 SINGLE_INSTANCE_GLOBAL**:没有互斥体(见 process.mutex 注),端口即事实互斥。
    // **不置 HIDDEN_DEFAULT**:catalog.go:378-387 在册、默认可见;它说的是"主窗默认隐藏",
    // 本家没有主窗,填了就是把"无窗"当成"藏起来的窗"。
    // **不置 NO_KILL_ON_EXIT**:JobObject 的 KILL_ON_CLOSE 恒在(hanxi
    // `instance/prober.go:21-24`「Job Object 创建即 KILL_ON_CLOSE、无 breakaway 许可,
    // 整树归 Job 管辖(Hanxi 崩溃退出同样连带全树)」;百工侧唯一构造器
    // `Job::create_kill_on_close`,detached 变体只是解除退出联动,不是"进程在作业圈外"
    // —— nanazip 那一档才是,本家不成立)。
    quirks: Quirks::EXTERNAL_INSTANCES.union(Quirks::DATA_RELOCATE),
    // 动作面六条:通用启停不进声明(pump 的类型化入口,重复声明 = T-A 点名的双份入口);
    // 逐条给 hanxi 出处与 served 判据。
    actions: vec![
        // ── 打开界面(hanxi 的 OpenWindow,在无窗服务上的语义重定义)──
        // hanxi `service.go:783-826` 原文「把这个 URL 交给系统浏览器(plat.OpenURL),
        // **不**顺带起服务」+ `:799-812` external 态现场拨测候选口后开页并标注
        // 「非 Hanxi 托管实例」+ `:822-825` stopped 态直接拒绝并解释"起服务会在局域网
        // 敞开一个分享端口,这个动作只由您明示触发";`models.go:41-43` 把这条钉成契约:
        // **OpenWindow 绝不冷启动**。这颗钮在本家是**必需**的:机读模式闸掉了上游自拉浏览器
        // (`instance/instance.go:285-291`),没有它就只剩"启动了但什么都没发生"
        // (`service.go:14-20` 包注的 noBrowser 兜底链接同一条理由)。
        // **served = Unwired(2026-12-06 实测两条,缺一不成立)**:
        // ① 装配根没有 "open_window" 这条臂(`crates/bg-app/src/bootstrap.rs` 的
        //    `hosted_action` 动词表只有 open_dir/open_config_dir/open_repo/create_shortcut/
        //    set_active/uninstall/import_local/terminate_external,grep 实测 open_window 零命中);
        //    引擎通用面只有 `HostedCommand::Activate` = 按 PID 唤窗,对本家必然是"没窗可唤";
        // ② 界面地址 = `http://127.0.0.1:<本代分配端口>/`,而端口只在 `Guard::allocated_port`
        //    这一代内存账上(hanxi 同纪律:不持久化、不另存副本,`store.go:16-19` +
        //    `service.go:591-599` portOf),装配根今天连端口基准都没灌(头注拦路石 1),
        //    拿不到端口就拼不出 URL ⇒ 指不到实现面的动词不进可用档。
        // 与 bcu/ccswitch/mangodisk 的 open_window Unwired 同档形制:声明"该有这颗钮",
        // 接线那天把 served 翻回 Wired 即回显,UI 零改动(档案 #32:假入口比缺入口更坏)。
        ToolAction {
            id: "open_window".into(),
            label: "打开界面".into(),
            // 送达判据:URL 交给系统浏览器后**没有任何外部事实可对账**(没有自有窗、
            // 上游不回执),按 `ProofClass` 头注的纪律必须走 Unprovable,不许包装成"已打开"。
            proof_class: ProofClass::Unprovable,
            scope: ActionScope::Module,
            served: ActionSupport::Unwired,
            title_for: vec![
                (
                    "running".into(),
                    "在系统浏览器打开本机分享界面（http://127.0.0.1:<当前端口>/）。这一步只补开页面，不会另起服务；开播、邀请与观众入会都在那个页面里完成，百工不代做。".into(),
                ),
                (
                    "external".into(),
                    "检测到你自己启动的 piik 实例，它的监听端口不在百工的账上（上游无互斥体、无从询问），百工只能按默认 8787 起逐个拨测后才敢开页；打不开就说明它跑在别的端口或别的机器。这一步绝不向它下停止或接管指令。".into(),
                ),
                (
                    "stopped".into(),
                    "服务没在跑，界面无从打开。起服务等于在局域网敞开一个分享端口——那件事只由你点「启动」触发，百工不拿「打开界面」顺手替你把服务起了。".into(),
                ),
                (
                    "absent".into(),
                    "还没装过 piik，没有界面可开。".into(),
                ),
                (
                    "starting".into(),
                    "前一次拉起还没收口，此刻不重复动作（上游允许多实例并存，端口不重合，二次启动只会多开一个服务）。".into(),
                ),
                (
                    "failed".into(),
                    "上一次启动失败（多为端口在试绑后被抢绑，或版本目录内 runtime 兄弟件缺失）。先按「刷新」把状态读新。".into(),
                ),
            ],
            // 六字段齐备 ⇒ 不写 `..Default::default()`(clippy::needless_update 会报)
        },
        // ── 结束外部实例(平台级强杀钮,D23;与 hanxi 的 Quit 互斥,见下)──
        // 出场判据两条都成立:`Quirks::EXTERNAL_INSTANCES` 已置 + `process.exe` 有值
        // (`bg-modules/tests/terminate_action.rs::should_have_terminate_button`)⇒
        // 在册即必须声明,漏一条就红那条双向一致闸。
        // **hanxi 的 Quit 对 external 态刻意不越权强杀**(`service.go:873-892` 原文
        // 「当前是外部自行启动的实例…Hanxi 未越权终止；请在启动它的那一侧退出」),
        // 这颗钮是百工新增的**显式用户动作**(机主原话「有外部实例运行的时候,支持强杀」),
        // 不是 hanxi 那条 Quit 的映射。
        // **served = Wired**:执行面是平台级 `bg-process::terminate` + `bg-win32::terminate`
        // (bootstrap 的 `terminate_flow` 分支不看模块),与提权通路无关 ⇒ 不因提权零消费点降级。
        // **本家的话术与在册其余各家最不同的一点**:piik 是无窗服务,优雅档没有窗可投
        // (引擎只对 `wpid == pid` 的自有窗投 WM_CLOSE,投出 0 个窗即判
        // `ForceReason::NoWindow` → `TerminateStage::ForcedNoWindow`,未消耗宽限)。
        // 注意这与 `quit_signal = StdinLine` 不矛盾:stdin 管道只在**百工自己 spawn 的那一代**
        // 手里(`bg-win32::spawn::StdioChannel`),机主双击起来的那个外部副本没人持有它的管道,
        // 所以对外部实例**没有**优雅通道可承诺 —— 那句「先请它自行退出」在 piik 身上同样是假话,
        // 判据 `windowless_modules_never_promise_a_graceful_exit` 正是为此而存。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            // scope 不写 = Module:宾语是"正在跑的那个外部实例",与装了哪个版本无关
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 piik 服务进程：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID）。它是无窗口的后台服务，优雅退出信号没有窗口可投——百工也不持有它的标准输入管道（那条通道只属于百工自己拉起的实例）——所以默认档也是当场强杀、不消耗宽限，不会先请它自行退出。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个；它带起的 piik-capture 与 cloudflared 隧道件属于子进程，子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。正在观看的观众会随它当场断播，实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 piik 实例，停它请走「退出」（走上游官方 stdin 优雅停 + 宽限 + Job 整树兜底）；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的实例正在启动临界区，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 piik 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 piik 实例在场；你自己起的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "piik 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 导入本地整套(hanxi `service.go:496-520` ImportLocal(srcDir))──
        // **served = Wired、scope = Module(任务书引擎事实 2 的硬口径)**:实现面
        // `bg_app::importctl::import`(bootstrap.rs:663 的 "import_local" 臂),递归复制整树;
        // 版本是导入的**产出**不是宾语,拿不到 PE FileVersion 就落
        // `imported-<sha256 前 12 hex>`(`bg-app/src/importctl.rs` 与
        // `bg-artifact/src/tree.rs::is_imported_token`;hanxi 同形:
        // `version/manager.go:74-76` importedDirRe 收现行哈希形与历史时间戳形)。
        // 若标成 Version,`requires_version` 会先把没宾语的请求拒掉 ⇒ "指得到实现却不标 Wired"
        // 与"钮下发了也点不通"都是 MODULES.md §6.3 点名的反向谎报。
        // 与 hanxi 的一处形状差异如实记:hanxi 的导入链**不查功能下限**
        // (`version/importlocal.go:25-35` 只过布局自检),百工引擎的导入链同样不查
        // (`bg-app/src/bootstrap.rs:1801-1803` 批注「闸只拦远端选择链」)—— 两边一致,
        // 不是百工补出来的硬闸。hanxi 另有"运行中拒导入"守卫(`service.go:500-502`
        // 「piik 正在运行，请先退出再导入」),百工引擎在写盘前守 live_instance,同判据。
        ToolAction {
            id: "import_local".into(),
            label: "导入本地版本".into(),
            // SyncReceipt:导入是百工侧同步复制落账,版本目录出现新条目即可回读;
            // 回执可回读就不许写"无法确认送达"(bg-artifact/src/spec.rs:660-676 的判据)。
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                ("absent".into(), "收纳本机已有的 piik 套件目录（根平铺：piik-app.exe + runtime/native/piik-capture.exe + runtime/tunnel/cloudflared.exe，三条必含件缺任一即整包拒收，点名缺哪条）".into()),
                ("stopped".into(), "收纳本机已有的 piik 套件目录；只搬程序本体，配置与日志留在百工数据根的 piik 目录，不从导入源继承".into()),
                ("running".into(), "piik 正在运行，请先退出再导入（hanxi service.go:500-502 同判据：运行中的 exe 被系统独占，拷贝必然失败）".into()),
                ("external".into(), "检测到你自己启动的 piik 实例在场，请先在它那一侧退出再导入（百工不接管外部实例，也不与它并存写同一份落位）".into()),
            ],
            // 六字段齐备 ⇒ 不写 `..Default::default()`(同上,needless_update)
        },
        // ── 打开版本目录(hanxi `service.go:943-960` OpenDir,收口 RevealDir 的"打开"语义)──
        // 走引擎字段带槽(host_view BAND_SLOTS:open_dir → band_install),
        // served = Wired 的理由:装配根确有 "open_dir" 臂(bootstrap.rs:585)。
        // proof_class = **Unprovable**:弹出资源管理器窗口这件事没有可回读的外部事实
        // (explorer 可能复用已有窗、可能被系统策略挡住),与在册各家的 open_dir/open_repo
        // 同档(airsnip/bcu/ccswitch/termora/windterm 全为 Unprovable)。
        // 这不是保守,是判据:填 SyncReceipt 会被 `bg-app/tests/storage_backend.rs::
        // mutating_actions_cover_every_sync_receipt_action` 打回 —— 那颗钮不改任何磁盘事实,
        // 却会要求装配根在回执后重拉总览(白重拉)。
        ToolAction {
            id: "open_dir".into(),
            label: "打开安装目录".into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Wired,
            title_for: vec![
                ("absent".into(), "还没有装过 piik，没有版本目录可打开".into()),
            ],
            ..Default::default()
        },
        // ── 打开托管数据目录(hanxi `service.go:962-975` OpenDataDir)──
        // 「路径注入账上可见」是服务型的第二半义务:改道之后必须让用户能一步看到
        // client.json 与 logs 落在哪(hanxi 的 GetStatus 带 dataDir/configPath/logDir 三位,
        // `service.go:641-660`;MetaHints 第 6 条把同一个路径念给用户)。
        // 判据与下发键同源:百工侧走 `config_dir`(经 expand_config_dir),钮与显示不可能两个地方。
        // served = Wired:装配根确有 "open_config_dir" 臂(bootstrap.rs:593-604);
        // hanxi 侧"目录尚未创建时如实报错不静默"(`service.go:968-972`)由同臂的 missing 话术承接。
        ToolAction {
            id: "open_config_dir".into(),
            label: "打开数据目录".into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Wired,
            title_for: vec![
                ("absent".into(), "还没托管启动过 piik，数据目录（百工数据根下的 piik 目录）尚未创建——百工不替它建空目录充数".into()),
                ("stopped".into(), "打开百工数据根下的 piik 目录（client.json 与 logs 所在，跨版本共享）".into()),
            ],
            ..Default::default()
        },
        // ── 打开上游仓库页(hanxi `service.go:1061-1085` RepositoryURL/OpenRepository)──
        // served = Wired:装配根有 "open_repo" 臂且真调 bg_win32::shell::open_url
        // (bootstrap.rs:646-652,scheme 白名单同 pump 的 open-url)。
        ToolAction {
            id: "open_repo".into(),
            label: "打开仓库页".into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Wired,
            ..Default::default()
        },
    ],
    // **无主窗**:本文件头注「有无窗」那一段的三条实证(hanxi `service.go:6-8`、
    // `instance/prober.go:38-40`、`instance/child_windows.go:10-21`)。
    // 前置条件成立(`install_channel.hosts_process == true`:本家确实托管进程,
    // 只是那个进程没有窗)⇒ 本位为 false 说的是"唤窗无意义",不是"没托管"。
    has_main_window: false,
    // **有 stdout 面**:hanxi `instance/instance.go:179,183` 接 StdoutPipe/StderrPipe
    // (全仓只有本家与 frpc `instance/instance.go:167` 两条接了这条面),逐行进环形缓冲
    // (`:23-27` 1000 行)并经 `parseMachineLine`(`instance/machine.go:48-72`)解析出四条
    // 机读字段 + 一处命中位;出口 `Callbacks.OnLog`(`instance.go:120-127`)。
    // **安全面是类型层事实**:口令行的明文在解析处即弃,快照只有 `passwordSet` 布尔、
    // 日志行过 `maskSecretLine`(`machine.go:74-82`)置换成 `***` ——「秘密不上前端」
    // 不靠运行时自觉(`models.go:21-29`、`instance/instance.go:92-94` 两处同纪律)。
    // **接线现状如实**:百工侧 stdout 泵与脱敏钩子在 `bg-process/src/logpump.rs`,但装配根
    // 对 `with_log_sink` 零消费点(grep 实测)⇒ 本位为 true 记的是"上游确实有机读输出可看",
    // 今天屏上的日志区还没有内容来源;与 frpc 同档缺口,不是本家新增的谎报。
    has_stdout_log: true,
    // 给用户看、给用户开的那扇门 = **改道后的托管数据目录**(不是上游默认落点):
    // hanxi `service.go:188-190` `dataDir = filepath.Join(paths.DataDir(), "piik")`、
    // `:90-95` 三个名字常量、`GetStatus` 的 dataDir/configPath/logDir 三位(`:641-660`)。
    // 用 `%DATA_ROOT%` 记号(百工数据根,`bg-kernel::dataroot`:便携 `baigongdata\` 或
    // `%APPDATA%\baigongdata`),**不用 `%APPDATA%`** —— 后者会把改道说回上游默认落点,
    // 恰好是 `service.go:33-41` 那条推翻性回填要避免的假账。
    config_dir: "%DATA_ROOT%\\piik".into(),
    // hanxi `version/remote.go:60` `RepoURL()` 拼出的同一个值(不是百工另组装)
    repo_url: facts::REPO_URL.into(),
    // **留空**:hanxi piik 全包无快捷方式入口(`internal/modules/piik/` 全目录
    // grep -i shortcut 实测零命中;module.go 只给 Nav + Services 两个入口)。
    // 而且本家的"裸 exe 快捷方式"有实害:双击 `piik-app.exe` 不带 `--local`/`--config`/
    // `--log-dir` 与机读 env,等于绕开改道与优雅停通道,在 8787 上裸起一个服务 ——
    // 这正是 MODULES.md 反复防的"给无窗服务伪造 GUI 入口"。空 = 入口不渲染。
    shortcut_name: String::new(),
    // 便携解包通道:裸名 zip → 根平铺落位 `versions/piik/piik_<版本>/` → 锚点自检四条。
    // `hosts_process: true`(JobObject 托管启停是本页的核心,`instance/instance.go:361-377`);
    // `requires_elevation: false`(**装这一步**也不要管理员:解包不碰系统 + 上游 asInvoker);
    // `residue: DirOnly`:卸载只删版本目录(hanxi `version/manager.go:346-352` tree.Remove),
    // client.json/logs 在数据根下与版本目录无关 ⇒ 删版本不删数据(`service.go:905-923`
    // MetaHints 第 6 条 + `RemoveVersion` 卸设定版本即清空指针 `:458-461`)。
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // **恒不退闲 —— 理由必须按实证写,不许写成"因为它没有窗"**。
    // 真正的判据是 hanxi `service.go:22-24` 包注原文:「**空闲自动退出不接线**
    // (followOnExit 开关保留):服务在跑就有会话价值,闲置 ≠ 可杀——公网邀请链接随时可能有
    // 人正连着,空闲杀服务是无告知的断服(rustdesk/subnetdesk 同族裁决理由)」,
    // 且 `service.go:234-260` 的 activate 只起"外部实例感知"轮询,原注
    // 「本模块**无**空闲退出巡检——服务型骨架裁决」;全模块 `shouldIdleQuit` 零命中。
    // 反面教材正是 MODULES.md §5 headless 服务那一行的"不可误做":**无窗即空闲**。
    // 一个没人看的分享服务可能有活着的邀请链接;一个有窗的 GUI 反而可能真的闲。
    // 本位填 Never 与 `idle_requires_window_closed: false` 是两件事:后者在 Never 下不巡检
    // (无意义),而本家的空闲判据本来也不该是"窗关没关"——它根本没有窗。
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // **功能下限 = v1.1.0**(hanxi `version/remote.go:44-47` 常量与「宁拒不猜」原注、
    // 出局点 `:261-263`;比较必须**数值分段**,`:44-47` 点名 0.10/0.9 字典序陷阱,
    // 百工核 `Spec::below_min_version` + `versioncmp::Version::parse` 同判)。
    // 三条边界照抄:① 只在**列表层**出局(fetch.rs `gate_releases`,装配根四消费点同口径);
    // ② **导入链与 Start 链不查**(hanxi `importlocal.go:25-35`、`service.go:726-746` 实测不查,
    //    百工 bootstrap:1801-1803 的批注原样保留 —— 这是 hanxi 的如实缺口,不是百工的偷懒);
    // ③ 出局原因要说得出(`bg_app::host_view::min_floor_note`)。
    // 实测账:53 条 release 里低于下限的只有 v1.0.0/v1.0.1 两条,而它们**也没有裸名资产**
    // (v1.0.0 甚至是 .tar.gz)⇒ 两条独立轴今天恰好圈住同一批版本,但不许合并成一条。
    min_version: Some(facts::MIN_HOSTED_VERSION.into()),
    // **有版本列表但不进「可用更新」** —— 产品裁决,不是欠账,后人勿"顺手补全":
    // hanxi `module.go:6-13` 原文「刻意不实现 extapi.UpdateChecker(仓内首例:不是契约
    // 欠账,是主动不挂雷达)…后人勿把它当遗漏顺手补上 CheckUpdate;version 包比较链
    // (check_update.go)保留,雷达接线拒绝」,理由账在 `MetaHints` 第 1 条
    // (「上游是日更级发布节奏,本托管按『钉版本手动追』…绝不自动跟版、绝不弹红点轰炸」)
    // 与 `store.go:11-13`(activeVersion 就是"钉版本"的那只手)。
    // **必须与 `Source::None` 分开**:None 会把版本表一起抹掉,机主就没法在版本管理页
    // 逐条手点追更(与 hanxi「远程表只如实列版」直接冲突);正交性的可执行形态见
    // `bg-artifact/src/spec.rs:1455-1479`(`has_version_list` / `radar_eligible` 两条轴)。
    radar_opt_out: true,
    // **不与上游共享数据**:改道是本家的立身之本(hanxi `service.go:33-41`),配置与日志
    // 恒注入数据根下的 piik 目录,与用户自己双击跑起来的那个副本读的不是同一份
    // (后者落在 `%APPDATA%\Piik\client.json`,`instance/instance.go:65-66`)。
    // 填 true 就是谎报"接管会连带影响你自装副本";共享附注(SHARED_DATA_NOTE)因此不渲染。
    // 对照:`bg-artifact/src/spec.rs:1320-1345` 那句「false = 数据随托管目录走(改道型:
    // **piik 的托管 client.json/logs**…)」——本位就是为这一家写的反例档。
    data_dir_shared_with_upstream: false,
    // 卸载前置告示:取自 hanxi `service.go:905-923` MetaHints 第 6 条的事实骨架
    // (「配置与日志统一落在 Hanxi 数据根…跨版本共享,卸载任何托管版本都不删数据
    // (本模块不提供删数据通道)」),按百工口径改姓,**不新增任何承诺**。
    uninstall_advisory: "卸载只删百工托管的版本目录；配置（client.json）与日志在百工数据根的 piik 目录里，跨版本共享，卸载任何托管版本都不删这些数据，本模块也不提供删数据的通道。".into(),
    // **优雅退出的后果告示**(本家独有的第一条):hanxi `service.go:848-852` 原文
    // 「piik 与窗口托管家族最根本的差别:优雅停(写 stdin)是上游官方通道,但对正在看播的
    // 观众而言,优雅与强杀没有区别——**优雅停 = 当场断播**。这句话必须说在前面,
    // 不能等用户点完退出再让他看见画面变黑」;`spec.rs:1347-1363` 把"在跑档那条"定为
    // 本字段承载位,分态话术由方言层按 quit_signal 与 external 分档派生。
    quit_advisory: "退出托管会关闭 piik 分享服务：正在观看的观众当场断播，已分发的局域网与公网邀请链接随之失效，捕获与隧道子进程一并回收。配置与日志留在百工数据根，不受退出影响。".into(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "piik",
    name_cn: "Piik 屏幕分享",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &[
        "piik",
        "屏幕分享",
        "投屏",
        "pingmu",
        "fenxiang",
        "screen share",
    ],
    hidden: false,
    // hanxi `app/catalog.go:382` Category = "network"(与 module.go:60 Nav 的
    // GroupNetwork 同组)⇒ 落「网络与传输」栏(registry GROUP_META order 1)
    category: "network",
    // hanxi `app/catalog.go:381` 原句:「托管 headless 屏幕分享服务器 Piik：版本管理、
    // JobObject 启停与端口试绑分配，界面即系统浏览器打开的本机 HTTP 页面（服务型骨架：
    // 无窗口无托盘无提权，钉版本手动追更不挂更新红点）」
    // 按 registry.rs:29-46 的裁剪口径:取到最先出现的「：」为止,尾部括号附注整段丢弃
    // ⇒ 裁完是下面这句(含空格、≠ name_cn,过 description 的形态闸)。
    description: "托管 headless 屏幕分享服务器 Piik",
};
