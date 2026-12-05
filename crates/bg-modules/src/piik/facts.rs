//! piik 的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs` 与判据只读这里,
//! 不在别处抄第二份(单源纪律同 `bg-modules/src/termora/facts.rs`)。
//!
//! **实证基线(2026-12-06 重跑,不引旧读数)**:
//! - 一手代码:`../hanxi/internal/modules/piik/` 全目录逐文件读(`module.go`/`service.go`/
//!   `store.go`/`models.go` + `instance/` 七件 + `version/` 六件,共 7192 行含测试);
//! - 上游实测:GitHub API `repos/TNTcraftHIM/Piik/releases?per_page=100` → **53 条 release**
//!   (page2 空),逐条 tag/资产名/`digest`/`size`(全程**未下载任何包文件**);
//! - 包内形制:HTTP Range 只取 zip 中央目录尾块,逐版解条目名(v2.9.0/v2.5.3/v2.2.0/v1.6.5/
//!   v1.6.0/v1.5.6/v1.5.1/v1.5.0/v1.4.0/v1.3.1/v1.3.0/v1.2.0/v1.1.2/v1.1.1/v1.1.0);
//! - 百工侧接线现状(grep 实测,同日):`bg-app` 对 `with_log_sink`/`with_port_base`/
//!   `with_data_dir`/`wait_ready` **零消费点**;`bg-process::Guard::stop` 已真接 `StdinLine`。
//!   逐条落点写在 `spec.rs` 对应字段的注释与 `tests/piik_spec.rs`,不在这里复述。

// ───────────────────────────── 上游身份与资产形制 ─────────────────────────────

/// 上游仓库(hanxi `version/remote.go:27-28` `repoOwner`/`repoName`;MIT 许可见
/// `version/models.go:5` 与 `module.go:44` 描述)。
pub const REPO_OWNER: &str = "TNTcraftHIM";
pub const REPO_NAME: &str = "Piik";
/// 仓库页(hanxi `version/remote.go:60` `RepoURL()` = "https://github.com/" + owner + "/" + name)。
pub const REPO_URL: &str = "https://github.com/TNTcraftHIM/Piik";

/// Windows x64 便携资产名 —— **恒裸名,不含版本段**(hanxi `version/remote.go:39-42` 原注
/// 「阶段 0 实证 19 连版稳定,名字不随版变」+ 比对方式 `:197-206`「裸名精确比对」;
/// 2026-12-06 实测 53 条 release 里 **51 条**带这枚裸名,缺的两条正是 v1.0.0/v1.0.1)。
pub const ASSET_NAME: &str = "piik-app-windows-amd64.zip";

/// 自 v2.2.2 起同发布另挂的 runtime 附件(v2.9.0 实测三枚:`piik-87b06f2-windows-amd64-runtime.zip`
/// 等)。内含 `piik-server.exe`,是 server 侧运行时分发,**与本托管形态无关**:
/// 裸名精确比对天然不选它(hanxi `version/models.go:22-24`、`remote.go:197-206`)。
pub const RUNTIME_ASSET_MARK: &str = "-windows-amd64-runtime.zip";

/// 主入口 exe(zip 根平铺)。三处同值,单源在此:hanxi `version/manager.go:20-22` `exeName`、
/// `instance/probe.go:9-12` `exeImageName`(进程名判据)、`version/models.go:14` 实测条目名。
pub const EXE_NAME: &str = "piik-app.exe";

/// 版本隔离目录前缀(hanxi `version/manager.go:44-49`:`treeEntryName = "piik"`,
/// `dirPrefix = treeEntryName + "_"`,目录名不带 `v`、展示版本带 `v`)。
/// 与百工 `tree::installed_dir_name = layout.tree_prefix + 版本` 同一规则
/// (`bg-artifact/src/tree.rs:389-394`),piik 的 zip **根平铺**(实测条目见下
/// `ZIP_SHAPES`),锚点直接在落位根,包装层过滤从不参与 ⇒ 带下划线是安全的
/// (termora 那条"固定名包装层不许带下划线"的坑在本家不成立,差异见 `spec.rs` layout 注)。
pub const TREE_PREFIX: &str = "piik_";

/// `runtime/` 目录条目(声明为目录:末段带 `/`,判据见 `bg-artifact/src/tree.rs:495-513`)。
/// hanxi 硬拒原文:`version/manager.go:474-476`「runtime 目录不在场(兄弟路径解析依赖整目录结构)」,
/// 判据 `derr != nil || !d.IsDir()`。
pub const RUNTIME_DIR_REL: &str = "runtime/";
/// 孙进程载荷一:屏幕采集原生件(`version/manager.go:67` `captureExeRel`;
/// 拒装判据 `:477-482` 非空普通文件)。
pub const CAPTURE_EXE_REL: &str = "runtime/native/piik-capture.exe";
/// 孙进程载荷二:Cloudflare 隧道件(`version/manager.go:68` `cloudflaredExeRel`,同判据)。
pub const CLOUDFLARED_EXE_REL: &str = "runtime/tunnel/cloudflared.exe";

/// **拒装面只有三条附加项**(加上锚点 `EXE_NAME` 共四条"能不能跑"):
/// 逐字对 hanxi `version/manager.go:464-489` `checkPiikLayout`。
/// 文档族 **只看不拒**:hanxi 曾把上游从未存在的 `NOTICES` 钉成拒装硬条件,结果是
/// **远程下载与本地导入自始没装成过一个版本**,而夹具照实现反推所以全绿
/// (`manager.go:28-41` 历史教训原注、`docs/refactor/TROUBLESHOOTING.md` #146、
/// `docs/refactor/TASKS-PIIK.md` §3 第 1 条)。降级后的观察项实现见 `observeDocEntries`
/// (`manager.go:495-505`,缺位只记 Debug 日志、绝不返错)。
pub const REQUIRED_ITEMS: &[&str] = &[RUNTIME_DIR_REL, CAPTURE_EXE_REL, CLOUDFLARED_EXE_REL];

/// 说明文档族条目名(观察项,**不进 `layout.required`**):
/// `LICENSE`(`manager.go:41`)、`THIRD-PARTY-NOTICES.txt`(`:42`)、`REVISION`(`:26`)。
/// 2026-12-06 实测:这三位在 v1.1.0~v2.9.0 的每个包中央目录里都在场(条目名逐字一致),
/// 但"实测在场"不构成把它钉成拒装条件的理由 —— #146 的教训正是"文档名会随版漂移"。
pub const DOC_ENTRIES: &[&str] = &["LICENSE", "THIRD-PARTY-NOTICES.txt", "REVISION"];

/// 功能下限(hanxi `version/remote.go:44-47` 原文「以下一律不入列表:更早版本无本机
/// 读模式…装了也起不来——**宁拒不猜**」;出局点 `:261-263`
/// `versioncmp.Compare(tag, minHostedVersion) < 0 → continue`)。
/// 百工消费点 = `bg-artifact/src/fetch.rs:151-169` `gate_releases` 在**列表层**剔除,
/// 装配根的下载选择链再补一道明确错话(`bg-app/src/bootstrap.rs:1804-1810`)。
/// **导入链与 Start 链不受闸**(如实边界,见 `spec.rs::min_version` 注)。
pub const MIN_HOSTED_VERSION: &str = "1.1.0";

// ───────────────────────────── 端口与数据改道 ─────────────────────────────

/// 上游默认监听端口(hanxi `instance/instance.go:19-21` `DefaultPort = 8787`;
/// `service.go:80-84` 取该单源,原注「单实例互斥由'8787 能否绑上'这一事实达成
/// (上游无命名互斥体、无 second-instance 协议)」)。
pub const DEFAULT_PORT: u16 = 8787;

/// 端口候选上限:`8787..=8796`(hanxi `service.go:84-88` `portScanLimit = 10`,原注
/// 「10 个候选是'够用即止'的有界红线——绝不无限扫」;消费点 `service.go:554-566` allocatePort)。
/// 百工侧同一枚红线收在 `bg-process/src/ports.rs:24` `SCAN_LIMIT = 10`,**调用方抬高无效**
/// (`allocate_with` 里 `limit.min(SCAN_LIMIT)`,:57)。
pub const PORT_SCAN_LIMIT: u16 = 10;

/// 机读模式开关(hanxi `instance/instance.go:285-291` `buildEnv()` 返回**单元素**切片,
/// 原注:「stdout 打机读字段、stdin 收任意字节优雅停机、错误进 stderr 的三件事全由它激活;
/// 同时上游'自动拉浏览器'被闸,界面打开归 service 的 OpenWindow 通道」)。
/// 它同时是 `quit_signal = StdinLine` 与 `has_stdout_log = true` 两条面的**前置开关**:
/// 漏填这一条,优雅停就退化成"直接强杀却自称优雅"。
pub const ENV_GATE_KEY: &str = "PIIK_CLIENT_GATE_NO_BROWSER";
pub const ENV_GATE_VALUE: &str = "true";

/// 启动参数定形(hanxi `instance/instance.go:271-283` `buildArgs`:
/// `--local --port <现场分配> --config <托管>/client.json --log-dir <托管>/logs`;
/// 调用侧 `service.go:735-744` 把 Port/ConfigPath/LogDir 随 Options 下传)。
/// 动态段写成百工引擎的占位符,由 `bg-process::guard::expand_args` 在 spawn 时刻展开
/// (`guard.rs:865-903`):`{port}` = 本代试绑结果、`{config}` = 托管数据目录根、
/// `{logdir}` = `{config}/logs`。
pub const ARGS: &[&str] = &[
    "--local",
    "--port",
    "{port}",
    "--config",
    "{config}/client.json",
    "--log-dir",
    "{logdir}",
];

/// 托管数据目录三件(hanxi `service.go:90-95`:`dataDirChildName = "piik"`、
/// `configFileName = "client.json"`、`logDirName = "logs"`;装配点 `service.go:188-190`
/// `dataDir = filepath.Join(paths.DataDir(), "piik")`;建目录 `ensureDataDir` :571-580)。
/// **服务型第一义务**:数据改道 + 路径注入账上可见(`service.go:33-41` 对"数据不改道"
/// 旧裁决的推翻性回填,`GetStatus` 有 dataDir/configPath/logDir 三位 `:641-660`)。
pub const DATA_DIR_CHILD: &str = "piik";
pub const CONFIG_FILE_NAME: &str = "client.json";
pub const LOG_DIR_NAME: &str = "logs";

/// 上游默认落点(**改道前**的位置,hanxi `instance/instance.go:65-66` 原注
/// 「上游默认 %APPDATA%\Piik\client.json 不改道则数据外溢用户目录,删版本不干净」、
/// `version/models.go:26-27`)。百工侧它是 `data_relocate.native_dir`,不是给用户开的门。
pub const UPSTREAM_DEFAULT_CONFIG: &str = "%APPDATA%\\Piik\\client.json";

// ───────────────────────────── 停机与就绪档位 ─────────────────────────────

/// 优雅停宽限(hanxi `instance/instance.go:31-34` `quitGrace = 6 * time.Second`,原注
/// 「上游实证 stdin 收到任意字节后内部 5s 预算优雅停机——宽限须覆盖该预算并留余量,取 6s;
/// 超期 JobObject Terminate 兜底(整树含 cloudflared/piik-capture 孙进程)」)。
pub const GRACE_MS: u64 = 6_000;

/// 强杀**之后**等收口的上限(hanxi `instance/instance.go:35-37` `settleTimeout = 10s`,
/// 消费点 `:395`(abortStart)与 `:450`(stopWithGrace),超时即如实报"等待进程退出超时")。
pub const SETTLE_TIMEOUT_MS: u64 = 10_000;

/// 优雅信令本体 = **单个换行字节**(hanxi `instance/instance.go:440`
/// `w.Write([]byte{'\n'})`;原注「写失败(进程已亡/管道半断)不致命:落入强制终止兜底」;
/// 兜底前 `:447` 先 `w.Close()` 给上游最后一个 EOF 机会)。
/// 生效确认 = 进程真的退出(`:440/:450` 的 `waitClosed`),不是写入返回成功。
pub const QUIT_SIGNAL_BYTES: &[u8] = b"\n";

/// 冷启动就绪上限(hanxi `service.go:76` `readyTimeout = 20 * time.Second`「端口监听起来 =
/// 服务就绪」;消费点 `service.go:750` `WaitReady(readyTimeout)`,超时话术 `:757` 点名端口)。
pub const READY_TIMEOUT_MS: u64 = 20_000;
/// WaitReady 轮询间隔(hanxi `instance/prober.go:65-67` `probePollInterval = 150ms`,
/// 原注「supervisor 内核 readyPollInterval 同值」)。
pub const READY_POLL_MS: u64 = 150;
/// 单次回环拨测超时(hanxi `instance/probe.go:14-16` `portDialTimeout = 400ms`,原注
/// 「正常握手毫秒级,慢只出现在半开/防火墙丢弃场景(ddnsgo/ocr 同值 400ms)」;
/// 判据 `:18-30`「TCP 握手即算 LISTEN(不发送应用数据),连接失败/超时统一视为未就绪」)。
pub const READY_DIAL_MS: u64 = 400;

/// 外部实例感知轮询间隔(hanxi `service.go:77` `watchInterval = 5 * time.Second`,
/// 启动点 `service.go:234-260` activate 的 ticker 循环调 `engine.RefreshExternal()`;
/// `RefreshExternal` 只对**静止态**生效,判据是进程名单因子 —— 外部实例端口不可知,
/// `instance/instance.go:648-...` 原注)。
pub const EXTERNAL_WATCH_INTERVAL_S: u64 = 5;

/// 内存环形日志容量(hanxi `instance/instance.go:23-27` `logCapacity = 1000`「行,frpc 同值」;
/// 写入点 `startPump` `:566-600`,出口 `Engine.Logs(n)` `:757`)。
pub const LOG_RING_CAPACITY: usize = 1000;

// ───────────────────────────── 状态词表与机读面 ─────────────────────────────

/// 上游引擎的五态词表(hanxi `instance/instance.go:44-60`,含 `StateQuitting` 那一位的批注
/// 「预留:**当前实现从不广播该值**」;`models.go:44-47` 同口径「优雅停的收口相在引擎内部
/// 折并入 running,**没有 quitting 档**」)。
/// 百工侧 `bg_process::Lifecycle` 只有 absent/stopped/running/external/unknown 五档
/// (**无 starting、无 failed**),差异的如实账在 `spec.rs` 头注与 `tests/piik_spec.rs`。
pub const UPSTREAM_STATES: &[&str] = &["stopped", "starting", "running", "failed", "external"];

/// stdout 机读打点前缀(hanxi `instance/machine.go:20-26` 常量块,原注「阶段 0 实锤的
/// 四条机读字段 + 一处命中位」;解析 `parseMachineLine` `:48-72`)。
pub const MACHINE_ACCESS_PREFIX: &str = "Local access: ";
pub const MACHINE_PASSWORD_PREFIX: &str = "Local access password: ";
pub const MACHINE_LAN_PREFIX: &str = "LAN invitation origin: ";
pub const MACHINE_PUBLIC_PREFIX: &str = "Public invitation origin: ";
pub const MACHINE_NO_BROWSER_MARK: &str = "GATE_NO_BROWSER";

/// 口令行的日志脱敏形状(hanxi `instance/machine.go:74-82` `maskSecretLine`:明文在进
/// 环形缓冲/OnLog 事件**之前**就地置换为 `***`;快照侧则结构性不带口令值 ——
/// `Snapshot` 只有 `passwordSet` 布尔,`models.go:21-29` 与 `instance.go:92-94` 两处同纪律:
/// 「'口令值绝不上前端'由此结构性成立,不靠本层自觉」)。
pub const SECRET_MASK_TAIL: &str = "***";

/// 引擎回执的 action 词表(hanxi `models.go:36-43` 原文照托管族:started / already-running /
/// opened / external-opened / starting / external;`:41-43` 补一句「两个动词严格分工:
/// **OpenWindow 绝不冷启动**——起服务等于在局域网敞开分享端口,只在机主点「启动」时发生」)。
pub const OUTCOME_ACTIONS: &[&str] = &[
    "started",
    "already-running",
    "opened",
    "external-opened",
    "starting",
    "external",
];

// ─────────────────────── 上游包形制实测(2026-12-06) ───────────────────────

/// 一枚 release 的实测形制。字段值全部来自**同一天**的 GitHub API 与 HTTP Range 中央目录
/// 读取(未下载包本体):`bare_asset` = 裸名 `piik-app-windows-amd64.zip` 是否在场,
/// `dot_root` = 中央目录是否含目录条目 `./`(首条目即它),`entries` = 中央目录条目数。
#[derive(Debug, Clone, Copy)]
pub struct ZipShape {
    pub tag: &'static str,
    pub bare_asset: bool,
    pub dot_root: bool,
    pub entries: usize,
    pub package_bytes: u64,
    pub digest: &'static str,
}

/// 逐版实测表(下界取到 v1.0.0,用来钉"下限闸"与"裸名资产闸"是**两条不同的轴**)。
/// `digest: ""` = 该版没有裸名 zip,中央目录无从探测(v1.0.x 两行)。
///
/// **两类包形制的分界在 v1.5.0 / v1.5.1 之间**:v1.1.0~v1.5.0 这 **8** 个版本的 zip 带
/// 目录条目 `./`(其余条目一律写成 `./piik-app.exe` 形,11 条),v1.5.1 起改为不带 `./` 的
/// 根平铺(10 条)。这件事在百工侧不是学术问题:`bg-artifact/src/unpack.rs:236-274` 的
/// `sanitize_rel` 把 `./x` 归一成 `x`(CurDir 分量丢弃),但**目录条目 `./` 自身归一后为空**
/// → 落 `target: "<归零>"` 那条 `ZipSlip` 分支,**整包拒装**。判据钉在
/// `tests/piik_spec.rs::dot_root_root_entry_is_the_unpack_blocker`(合成 zip,零网络零下载)。
/// 结论:**不因这条改动 hanxi 的 1.1.0 下限** —— 下限说的是"更早版本无机读模式,装了起不来"
/// (功能轴,`remote.go:44-47`),这条是解包器形制轴;两笔账各记各的,不许互相冒充,
/// 也不许拿"降到 v1.5.1"偷偷把功能裁决改成工具偏好(那会把 8 个上游确实可用的版本说成不可用)。
pub const ZIP_SHAPES: &[ZipShape] = &[
    ZipShape {
        tag: "v2.9.0",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 39_628_845,
        digest: "sha256:d07c3e71c5175b4e9d205ab6f9fbdd82cfc1bb094e71eeeea4d5dd42648d0152",
    },
    ZipShape {
        tag: "v2.5.3",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 39_338_694,
        digest: "sha256:80b6809d91529ea606fb883db89b9c78794d3d25c21cceabd9a155003d56ac4c",
    },
    ZipShape {
        tag: "v2.2.0",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 38_347_607,
        digest: "sha256:f0278fdc683ad5a2074f9d88e7387dfb5b31ffba2ee1c7f3aba67b374960efc7",
    },
    ZipShape {
        tag: "v1.6.5",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 37_924_712,
        digest: "sha256:652ad52a6fed618cbfb423fbb21d6c78bd3ce2119cee16f303663a12fff78d1b",
    },
    ZipShape {
        tag: "v1.6.0",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 37_916_767,
        digest: "sha256:9349ca927db99385f144471ef7fc26ce91427ab100781cc2f6e3622afad634ce",
    },
    ZipShape {
        tag: "v1.5.6",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 37_891_876,
        digest: "sha256:670a58886f53034b0a382477c3548d09d8f678a0ce51bde173ab7ba0c823d395",
    },
    ZipShape {
        // 干净形制的最早一版(实测):`./` 那条目录条目从这一版起不在场
        tag: "v1.5.1",
        bare_asset: true,
        dot_root: false,
        entries: 10,
        package_bytes: 37_884_103,
        digest: "sha256:7d6916fb89741dfdcd1a41b197b1e94e7f2e706c1db21a7c03eb16663cf5d55c",
    },
    ZipShape {
        // `./` 形制的最晚一版(实测)
        tag: "v1.5.0",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_884_271,
        digest: "sha256:3ef76073c33be4af8fa2dac8b9ea406d6465c7cbfe9edbc61e762e37bca04427",
    },
    ZipShape {
        tag: "v1.4.0",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_879_216,
        digest: "sha256:5314e7839f16a2245653808fc33b59a46a76d768d40fb7a084d0d354d6ce5631",
    },
    ZipShape {
        tag: "v1.3.1",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_870_148,
        digest: "sha256:8b116acde485df21becfc62db635f6f1380c083261c05c79506325f18e6baee8",
    },
    ZipShape {
        tag: "v1.3.0",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_865_480,
        digest: "sha256:4f50d63432bbb9b325ace61c9324e934662a5d5d45128a886982b256d97daefa",
    },
    ZipShape {
        tag: "v1.2.0",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_864_820,
        digest: "sha256:fe5f044a20ff6d54eedfee8347896fbeab8647f702a57455b5277da9da73af1e",
    },
    ZipShape {
        tag: "v1.1.2",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_847_317,
        digest: "sha256:81ee8c40e4c27249d1b50486142bcf6ec1e710b6ce3ba92817a9d01c43a70ca4",
    },
    ZipShape {
        tag: "v1.1.1",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_847_830,
        digest: "sha256:d9500dc1af93258ef5942f419b020bf8364328fa0fcc840912c08939d9caf222",
    },
    ZipShape {
        // 下限本身含在内(hanxi 的判据是 `< 0` 出局,`remote.go:261`)
        tag: "v1.1.0",
        bare_asset: true,
        dot_root: true,
        entries: 11,
        package_bytes: 37_847_523,
        digest: "sha256:747c04035cdb97043587b60ba8f913debc799b3a92e0a8450583ef8f2251e95b",
    },
    ZipShape {
        // 无裸名:实测名带短 sha 段 `piik-app-windows-amd64-0dde5da.zip`(37,845,162 字节)
        tag: "v1.0.1",
        bare_asset: false,
        dot_root: false,
        entries: 0,
        package_bytes: 37_845_162,
        digest: "",
    },
    ZipShape {
        // 无裸名**且不是 zip**:`piik-app-windows-amd64-f92162b.tar.gz`(37,845,831 字节)
        tag: "v1.0.0",
        bare_asset: false,
        dot_root: false,
        entries: 0,
        package_bytes: 37_845_831,
        digest: "",
    },
];

/// **实测中央目录条目名**(2026-12-06 HTTP Range 取尾块解出;v2.9.0/v2.5.3/v2.2.0/v1.6.5/
/// v1.6.0/v1.5.6/v1.5.1 七版逐字一致,共 10 条)。判据用它核对
/// `layout.anchor` + `layout.required` 的每一条**都来自真实包**,而不是照实现反推
/// (#146 的三条纪律之①③,`docs/refactor/TASKS-PIIK.md` §3)。
pub const CLEAN_ROOT_ENTRIES: &[&str] = &[
    "LICENSE",
    "REVISION",
    "THIRD-PARTY-NOTICES.txt",
    "piik-app.exe",
    "runtime/",
    "runtime/native/",
    "runtime/tunnel/",
    "runtime/tunnel/cloudflared.exe",
    "runtime/tunnel/THIRD-PARTY-NOTICES.txt",
    "runtime/native/piik-capture.exe",
];

/// `./` 形制的条目名(v1.1.0/v1.1.1/v1.1.2/v1.2.0/v1.3.0/v1.3.1/v1.4.0/v1.5.0 共 8 版,
/// 11 条,首条就是目录条目 `./`;其余条目 = 干净形制逐条加 `./` 前缀)。
pub const DOT_ROOT_ENTRIES: &[&str] = &[
    "./",
    "./LICENSE",
    "./REVISION",
    "./THIRD-PARTY-NOTICES.txt",
    "./piik-app.exe",
    "./runtime/",
    "./runtime/native/",
    "./runtime/tunnel/",
    "./runtime/tunnel/cloudflared.exe",
    "./runtime/tunnel/THIRD-PARTY-NOTICES.txt",
    "./runtime/native/piik-capture.exe",
];

/// 同日实测的三条总量(用于判据"表不是手抄的孤例"):
/// 53 = releases 总数(page1 满 100 之外 page2 为 0);51 = 带裸名资产的条数;
/// 8 = 其中 `./` 根条目的条数(v1.1.0~v1.5.0)⇒ 43 版是根平铺干净形制。
pub const RELEASE_TOTAL: usize = 53;
pub const BARE_ASSET_TOTAL: usize = 51;
pub const DOT_ROOT_TOTAL: usize = 8;

/// `.sha256` sidecar 只挂在 v1.0.0~v1.1.2(实测 15 枚,分布 5 个 tag × 3 枚);
/// **v1.2.0 起停发**(hanxi `version/models.go:9-11`、`remote.go:244-246,297`)。
/// 停发的意思是:**任何校验链不得依赖它**,唯一信任根是 GitHub API 的 `digest` 字段。
pub const SIDECAR_TAGS: &[&str] = &["v1.0.0", "v1.0.1", "v1.1.0", "v1.1.1", "v1.1.2"];

// 选择核的冲突登记在 `tests/piik_spec.rs::bare_asset_name_defeats_pick`(行为断言,
// 不立一个没人读的 bool):`AssetRule::pick` 要求"版本号出现在资产名里"
// (`bg-artifact/src/spec.rs:150-168`,原注「glob 匹配 + 版本号必须出现在名字里(防下错通道)」),
// 而 piik 的裸名不含版本段 ⇒ 远程下载链今天必回「无匹配资产」
// (`bg-app/src/bootstrap.rs:1824-1834`)。解法归引擎侧按"裸名恒定"分档,
// **不由模块私自把 pattern 改成带版本段的假名** —— 那才是 #146 式的"照实现反推夹具"。

/// hanxi 的 tag 硬闸(hanxi `version/remote.go:258-260`:`r.Draft || r.Prerelease ||
/// !plainSemverTag.MatchString(r.TagName)` 一律不入列,tag 正则 `^v\d+\.\d+\.\d+$`)。
/// 2026-12-06 实测:53 条 tag **全部**过这条正则、draft/prerelease 均为 0 ⇒ 本家今天
/// 不因这条出局任何版本(如实记"实测零命中",不编一条出局账)。
pub const TAG_PATTERN: &str = r"^v\d+\.\d+\.\d+$";
