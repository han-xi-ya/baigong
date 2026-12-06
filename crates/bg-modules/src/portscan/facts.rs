//! portscan(网络测试)的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs`/`scan.rs`
//! 与各判据只读这里,不在别处抄第二份(单源纪律同 `lan/facts.rs`、`portkill/facts.rs`)。
//!
//! **一手基线(2026-12-07 当场重测,路径相对 `../hanxi`)**:
//! - 引擎:`internal/modules/portscan/scanner.go`(常数/端口表达式/服务表/探测链全在此);
//! - 数据形状:`internal/modules/portscan/models.go`(请求、单端口结果、进度、汇总四张表);
//! - 预设:`internal/modules/portscan/presets.go`(六组,逐字继承);
//! - 服务面:`internal/modules/portscan/service.go`(任务登记、顶替式取消、代理体检外壳);
//! - 代理核验:`internal/modules/portscan/proxyprobe.go` + `packages/go/netx/proxydial.go`
//!   (拨号内核与出口端点表;`internal/modules/portscan/scanner.go:148` 只是调用点);
//! - 目录行:`internal/app/catalog.go:402-413`(portscan 那条注册)。
//!
//! **依赖口径(D66 原文,DECISIONS.md:382-383)**:「`portscan`(⑦)**不需要新依赖**:hanxi 侧走
//! `packages/go/netx`(banner / HTTP / 代理核验都是**裸 TCP** 上的协议对话),Rust 用 `std::net`
//! 就能逐条重写;HTTP 核验发一段明文请求即可,不必引 HTTP 客户端库。」⇒ 探测件住**方言层本身**
//! (`net.rs`,只用 `std::net`,零 unsafe、零新依赖、不碰 `bg-win32`,与 D60 那条被闸禁止的边无关)。
//! 取数仍走 [`crate::portscan::scan::PortProbe`] 注入缝:判据吃假探针与固定字节样本,
//! **永不真扫网络**(任务书红线);装配根要换实现随时 `set_probe` 覆盖内建件。

// ───────────────────────────── 旧仓身份与话术出处 ─────────────────────────────

/// hanxi `internal/modules/portscan/module.go:21` `const ID = "portscan"`
/// (MCP 授权粒度与 capswitch 键同值,`bg_kernel::capswitch::Capability::PortScan.key()`)。
pub const HANXI_ID: &str = "portscan";
/// hanxi `internal/modules/portscan/module.go:53` Name「网络测试」(catalog.go:404 同值)。
pub const HANXI_NAME: &str = "网络测试";
/// hanxi `internal/app/catalog.go:405` portscan 条目 Description 原句。
/// 按 registry.rs:33-51 的裁剪口径逐条对过:全句**无**「。/；/：」分隔符 ⇒ 整句照录,无偏离;
/// 句中括号「（不含 Nmap）」后面还有正文,不是**尾部**附注 ⇒ 保留(它是诚实边界,删了就等于
/// 把 D53:239「不承诺 Nmap」这条口径从对外文案里抹掉);带 ASCII 空格 ⇒ 形态闸天然满足。
pub const HANXI_DESCRIPTION: &str =
    "高并发多端口扫描与自研轻量 Banner / HTTP 服务指纹（不含 Nmap），另含代理连通性测试";
/// hanxi `internal/modules/portscan/module.go:54` `Version: "0.1.0"`(模块代码版本,无上游二进制)。
pub const HANXI_MODULE_VERSION: &str = "0.1.0";
/// hanxi `module.go:57` `Level: extapi.LevelBuiltin` / `catalog.go:407` `DeliveryBuiltinLogical`。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";
/// hanxi `module.go:65-70` Nav 条目:ID/route/order 逐字继承。
pub const NAV_ID: &str = "portscan";
pub const NAV_ROUTE: &str = "/ext/portscan";
/// hanxi `module.go:67` `Icon: "i:search"`。**无字形缺口**(2026-12-07 实测:`search` 既在
/// `ui/ui_lib/slint/components/button.slint:129` 的 `n == "search"` 矢量在册表里,也在装配根
/// 放行名单 `bg-app/src/host_view.rs:2187` 内)⇒ 与 lan 的 radar、portkill 的 x-octagon 两笔
/// 缺口不同,本家只需 registry.rs `icon_track()` 加一臂 `"portscan" => "i:search"`(交主会话),
/// 不新增字形、不改 UI。
pub const NAV_ICON: &str = "i:search";
/// hanxi `catalog.go:406` Category `network`(与 lan/publicip/portkill/wifi 同组)。
pub const CATEGORY: &str = "network";
/// hanxi `catalog.go:408` Capabilities 空表;`:409` Entrypoints = RPC+Navigation+Search;
/// `:410` 平台 windows、HostRange `*`;`:411` Permissions 空表。
pub const CAPABILITIES: &[&str] = &[];
pub const ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search"];
pub const PERMISSIONS: &[&str] = &[];
pub const PLATFORMS: &[&str] = &["windows"];
pub const HOST_RANGE: &str = "*";

// ───────────────────────────── 三个上限数(逐条带出处,判据各钉各的) ─────────────────────────────

/// **并发上限 = 30**(hanxi `scanner.go:22` `DefaultScanConcurrency = 30`;`scanner.go:212-217`
/// 的钳位是「≤0 取 30、>2000 钳 2000」)。
///
/// **登记偏离(有意收紧,不是照搬)**:hanxi 的钳位上限 2000(`scanner.go:23`
/// `MaxScanConcurrency = 2000`)是 goroutine 语义;百工这层是 **OS 线程**(`std::thread`,
/// 零 tokio 依赖面,同 `lan/scan.rs` 的形制),2000 线程不是"高并发"是"把宿主拖死"。
/// ⇒ 本家把**默认档当硬上限**:worker 池 = `min(30, 端口数)`,用户传的并发再大也只起 30 条。
/// 判据 `inflight_never_exceeds_declared_cap` 用高水位假探针坐实在途 ≤ 本值且真并行(>1)。
pub const MAX_CONCURRENCY: usize = 30;
/// 并发缺省档(hanxi `scanner.go:212-214`:传 ≤0 时取此值;与上限同数,见上注)。
pub const DEFAULT_CONCURRENCY: usize = MAX_CONCURRENCY;

/// **单端口超时 = 600ms**(hanxi `scanner.go:24` `DefaultScanTimeout = 600ms`,`:218-220`
/// 「≤0 取默认」)。Rust 侧落点:`std::net::TcpStream::connect_timeout` 的 `Duration`,
/// banner 读同一值设 `set_read_timeout`(不另立第二个数,同 hanxi `scanner.go:459` 一发到位)。
pub const DEFAULT_PROBE_TIMEOUT_MS: u64 = 600;
/// **单端口超时上限 = 15000ms**:复用引擎既有档,不自造第二个数 ——
/// `bg-artifact/src/fetch.rs:70` `DOWNLOAD_READ_IDLE_SECS = 15`(机主 2026-12-05 裁决 D48①:
/// 「下载卡住不动时要改成 15 秒」)。语义照搬要说准:那是**单次读的空闲上限**不是总时长;
/// 本家把它借来当"一个端口最多占一条线程多久"的封顶,超过就钳到 15s(用户传 5 分钟也不会
/// 让一轮扫描挂住二十分钟)。判据 `timeout_argument_is_clamped_not_gullible`。
pub const MAX_PROBE_TIMEOUT_MS: u64 = 15_000;

/// **单轮端口数上限 = 65535**(hanxi `scanner.go:26` `MaxPortNumber = 65535`;`presets.go:40`
/// 的"全量 1-65535"档就是它的上界;`scanner.go:75/89` 对越界端口逐个拒,不做截断)。
/// 规模收口的另一半是**单目标**:hanxi `models.go:14` 一次请求只有一个 `target`,本家照搬
/// —— 一轮 = 一台主机 × ≤65535 端口 ⇒ 派发总数天然有界,不需要第二个数。
/// 判据 `port_expression_is_bounded_and_never_truncated`。
pub const MAX_TARGET_PORTS: usize = 65_535;
/// hanxi `scanner.go:27` `MinPortNumber = 1`(0 号端口不是合法目标)。
pub const MIN_PORT: u16 = 1;
/// hanxi `scanner.go:26` `MaxPortNumber = 65535`。
pub const MAX_PORT: u16 = 65_535;

/// **代理体检单条预算 = 5000ms,夹 [500, 30000]**(hanxi `proxyprobe.go:28-33` 三个常数 +
/// `:274-283` `effectiveTimeoutMs` 的双向钳位;原注「预算太短会把好代理测成不通,太长则一次
/// 卡住要等很久,两头都拦一下而不是静默按原值跑」)。
pub const PROXY_CHECK_DEFAULT_TIMEOUT_MS: u64 = 5_000;
pub const PROXY_CHECK_MIN_TIMEOUT_MS: u64 = 500;
pub const PROXY_CHECK_MAX_TIMEOUT_MS: u64 = 30_000;

/// 出口核验响应体上限 = 512 B(hanxi `netx/proxydial.go:281` `egressBodyLimit = 512`;
/// 原注 :277-280「对**来路不明的候选代理**必须封顶,否则它可以拿一个无限流体喂给我们的读取缓冲」)。
pub const EGRESS_BODY_LIMIT: usize = 512;
/// banner/HTTP 正文读取上限 = 2048 B(hanxi `scanner.go:535` `bodyBuf.Len() > 2048` 才停)。
pub const HTTP_BODY_LIMIT: usize = 2_048;
/// 被动 banner 的首轮字节数 = 512(hanxi `scanner.go:191-194` `bufPool` 的块大小,
/// `:471-474` 一次 `Read(buf)` 就判)。
pub const BANNER_READ_BYTES: usize = 512;
/// 发包节流推荐档 = 5~15ms(hanxi `models.go:19` 注释「温和防封模式推荐 5~15ms」;
/// 实现点 `scanner.go:341-343` 每端口 sleep)。本家**保留该参数并做可打断的 sleep**
/// (走 `Cancel::pause`,取消中途不会睡满),见 `scan::run`。
pub const RATE_LIMIT_RECOMMENDED_MS: &str = "5~15";

// ───────────────────────────── 四态(不互混;本家与旧仓的头号分歧) ─────────────────────────────

/// **端口开着**:TCP 连接建立成功(hanxi `scanner.go:433-437` 同判)。
pub const ST_OPEN: &str = "open";
/// **端口关着**:对端回了 RST,即 `ConnectionRefused`(hanxi 的 `closed` 档,`models.go:8`)。
/// 这是一条**事实结论**,不是"没测出来"。
pub const ST_CLOSED: &str = "closed";
/// **没答(超时)**:连接在超时窗口内没建立也没被拒(hanxi `scanner.go:24` 600ms 到点这一路)。
pub const ST_NO_ANSWER: &str = "no_answer";
/// **判不了**:其余一切失败 —— 网络不可达、路由不通、套接字/权限问题、目标解析坏了。
/// 带原话上屏,**绝不**折进 `closed`/`no_answer`(§0 头号禁句:把故障说成结论)。
pub const ST_INDETERMINATE: &str = "indeterminate";

/// 四套话术(屏上每档各一句,判据 `four_states_have_four_phrases` 钉"不许互折成同一句")。
pub const SAY_OPEN: &str = "端口开着(连接建立成功)";
pub const SAY_CLOSED: &str = "端口关着(对端回了 RST,这是结论不是没测出来)";
pub const SAY_NO_ANSWER: &str = "没答(在超时窗口内既没建立也没被拒)";
pub const SAY_INDETERMINATE: &str = "判不了(权限或网络故障,原因见原文)";

/// **一手事实(把偏差写明,不装照搬)**:hanxi 只有三档 `open/closed/filtered`
/// (`models.go:7-9`),而 `probePort` 把**一切拨号错误统统写成 `closed`**
/// (`scanner.go:421-427`,含超时、含不可达),`filtered` 那一档在整条探测链里**从不被赋值**
/// (全目录 grep `PortFiltered` 仅 `models.go:9` 定义处一处命中)——也就是"超时/坏了"被演成了
/// "端口关着"这条结论。百工按任务书硬口径 3 + D61「状态档永不互混」拆成四档,
/// `filtered` 不搬(它在旧仓是死档)。判据:`dial_error_never_collapses_into_closed`。
pub const FOUR_STATES_ORIGIN: &str =
    "hanxi 三档且把一切拨号错误折成 closed(scanner.go:421-427),filtered 从不赋值(models.go:9)——四态是百工按任务书硬口径3+D61 的收紧,不是照搬";

/// 协议核验识别不出来时的**唯一**合法话术(硬口径 4:识别到什么说什么)。
pub const PROTOCOL_UNDETERMINED_SAYS: &str = "只确认端口开放,协议判不了";
/// TLS 端口的能力缺口声明(443/8443 一类加密服务):hanxi 走 `net/http` + `TLSInsecureSkipVerify`
/// (`scanner.go:515`、`scanner.go:148`),百工侧 `std::net` **没有 TLS 栈**,而 D66 已裁本家
/// 不新增依赖 ⇒ 这类端口只做连接探测 + 明文尝试,拿不到就照上句话说"协议判不了",
/// 绝不拿"端口开放"冒充"HTTPS 服务在场"。
pub const TLS_GAP_SAYS: &str =
    "443/8443 一类加密端口需 TLS 栈才能核验协议;本轮不新增依赖(D66),只确认端口开放,不谎报 https";

/// 识别表(端口 → 默认服务名)与旧仓同表同值:`scanner.go:152-186`(33 条)。
/// 它是**推断**不是结论 ⇒ 话术里始终标"按端口号推断",只有抓到字节并匹配上模式才改口"识别"。
pub const SERVICE_TABLE_ORIGIN: &str =
    "hanxi scanner.go:152-186 KnownPortServices(33 条,端口号推断,非探测结论)";
/// 指纹模式的逐条出处(hanxi `scanner.go:479-494`):`SSH-` 前缀 :482;Redis `+PONG`/`NOAUTH`/`-ERR`
/// :485-486;FTP/SMTP 的 `220` 开头再按含不含 "ftp" 分流 :488-492;MySQL/MariaDB 原始字节 :493-494;
/// 6379 端口主动写 `PING\r\n` :464-467;HTTP 侧认 `Server` 头 + `<title>`(正则 :189,UA :524,
/// 正文封顶 :535,"响应未完整读取"标注 :569)。
pub const FINGERPRINT_ORIGINS: &[&str] = &[
    "SSH-: hanxi scanner.go:482",
    "Redis +PONG/NOAUTH/-ERR: hanxi scanner.go:485-486",
    "220 开头按含不含 ftp 分 FTP/SMTP: hanxi scanner.go:488-492",
    "mysql/MariaDB 原始字节: hanxi scanner.go:493-494",
    "6379 主动写 PING\\r\\n: hanxi scanner.go:464-467",
    "HTTP UA 与 Server/Title 抓取: hanxi scanner.go:524-541",
    "读断流标注: hanxi scanner.go:569",
];

// ───────────────────────────── 范围红线(百工自立;比并发更重要) ─────────────────────────────

/// **hanxi 侧无范围红线**:`models.go:14` 的 target 注释直接写着「目标 IP 或 域名(如 127.0.0.1,
/// 192.168.1.1, baidu.com)」——公网主机名与公网地址都在它的合法输入里,收口只靠并发与超时。
/// ⇒ 本条是**百工自立的收紧**(任务书硬口径 2),同 lan 的红线一个路子:
/// **扫描目标只许是私有网段 / 本机所在网段 / 回环 / 链路本地**;公网地址一律拒并说清为什么。
pub const RANGE_REDLINE_ORIGIN: &str =
    "hanxi 侧无范围红线(models.go:14 连 baidu.com 都写进合法示例)——本条是百工自立收紧,任务书硬口径 2";
/// 范围红线拒语(判据喂一个公网 IP 断言拒手 + 探针零调用)。
pub const RANGE_REDLINE_REFUSAL: &str =
    "范围红线:端口扫描只许打私有网段 / 本机所在网段 / 回环 / 链路本地;公网地址一律拒——对陌生主机开 TCP 连接不是本模块的边界";
/// 受许段的判据落点:`std::net::Ipv4Addr` 自带的 `is_private()`(RFC1918)、`is_loopback()`、
/// `is_link_local()` 三枚谓词 + 装配根注入的本机网段清单(同 `lan::subnet::check_redline` 的口径)。
pub const RANGE_ALLOWED_NOTE: &str =
    "10/8、172.16/12、192.168/16(RFC1918)、127/8 回环、169.254/16 链路本地,外加装配根声明的本机网段";
/// **唯一的公网例外**:代理体检要判断"经这条代理能不能出网",必须问一次外部出口服务。
/// 端点表是**写死的常量**(见 `EGRESS_ENDPOINTS`),不接受任何用户输入,且逐条在敏感面里披露。
pub const EGRESS_EXCEPTION_NOTE: &str =
    "唯一公网例外=出口核验端点常量表(判代理通不通必须问外部服务);表写死在代码里,不接受用户输入,逐条披露";

/// 出口核验端点表(并发全打,取众数定性)。
/// **出处**:hanxi `netx/proxydial.go:299-305` `EgressProvidersV4` 五条,顺序即降级序。
/// **登记偏离**:旧仓那五条是 `https://`(`:299-305`),百工侧无 TLS 栈(D66 不新增依赖)⇒
/// 主机与路径**逐条照搬**、协议降为**明文 HTTP:80**,并在回执里如实标"明文核验"。
/// 域名解析:表里的域名要在**本机**解析(std::net 无远端解析档)——这与 hanxi 的 socks5h
/// 「恒由代理端解析」(`proxydial.go:108-111`)不同,偏差如实登记,见 `proxy::EGRESS_DNS_NOTE`。
pub const EGRESS_ENDPOINTS: &[(&str, &str, u16, &str)] = &[
    ("api.ipify.org", "api.ipify.org", 80, "/"),
    ("ifconfig.me", "ifconfig.me", 80, "/ip"),
    ("icanhazip.com", "icanhazip.com", 80, "/"),
    ("ip.3322.net", "ip.3322.net", 80, "/"),
    ("ddns.oray.com", "ddns.oray.com", 80, "/checkip"),
];

// ───────────────────────────── 结果字段与进度(单账,不双记) ─────────────────────────────

/// 单端口结果对外字段表,顺序即屏上列序(hanxi `models.go:24-31` `PortResult`)。
pub const PORT_FIELDS: &[&str] = &[
    "port",
    "status",
    "service",
    "banner",
    "fingerprint",
    "latencyMs",
];
/// `port` —— 端口号(hanxi `models.go:25`)。
pub const FIELD_PORT: &str = "port";
/// `status` —— 四态之一(本家拆出的四档,见上)。
pub const FIELD_STATUS: &str = "status";
/// `service` —— 服务名:抓到字节并匹配上模式 = 识别结论;没抓到 = 端口号推断
/// (hanxi `scanner.go:438-442` 填 `KnownPortServices[port]`,空则 "unknown")。
pub const FIELD_SERVICE: &str = "service";
/// `banner` —— 抓到的响应特征(hanxi `models.go:28`;HTTP 侧是 `Server | Title: xxx` 的拼接,
/// `scanner.go:556-565`)。
pub const FIELD_BANNER: &str = "banner";
/// `fingerprint` —— **wire 兼容保留位,现行探测链恒不填充**(hanxi `models.go:29` 原注逐字
/// 「wire 兼容保留位:现行探测链不填充(恒空)」)。本家照旧投影空串并声明保留位,不隐去字段。
pub const FIELD_FINGERPRINT: &str = "fingerprint";
/// `latencyMs` —— 连接建立耗时(hanxi `models.go:30`;`scanner.go:418` 的 `time.Since` 起于拨号前)。
pub const FIELD_LATENCY: &str = "latencyMs";

/// 进度三计数(hanxi `models.go:35-43` `ScanProgress{Scanned; Total; FoundOpen}`)。
/// 分母 = 解析去重后的端口数(hanxi `scanner.go:225` `total := len(ports)`);
/// 分子 = **已返回探测结果的端口数**(`scanner.go:347` 的 `atomic.AddInt64`)。
/// 同一份账:`foundOpen` 恒等于结果表里 `open` 行数;四态计数之和恒等于 `scanned`。
pub const PROGRESS_KEYS: &[&str] = &["scanned", "total", "open"];
/// 节流口径(hanxi `scanner.go:31` `progressEmitInterval = 100ms` 纯进度心跳、`:38`
/// `openMergeWindow = 50ms` 开放事件合并窗)。百工方言层**一次成形**回终态(同 `lan`),
/// 事件流上屏归装配根泵线;这两个数在此只作出处登记,不在方言层实现第二套节流。
pub const PROGRESS_THROTTLE_ORIGIN: &str =
    "hanxi scanner.go:31/38(心跳 100ms、开放事件合并窗 50ms);百工方言层回终态一份账,节流归装配根";

/// 一次扫描的终态档位键(互斥)。
/// - `complete`:全部端口都有了下场(四态各自归位),含"零开放端口"这种安静结果;
/// - `cancelled`:命中取消位 ⇒ 回执说"取消了,扫到 N 条(不完整)",**绝不**出现"完成";
/// - `refused`:闸未放行 / 范围红线越界 / 参数不合法 ⇒ 拒手,一个包都没发;
/// - `gate_unwired`:能力闸的 state_root 没注入 = 闸无法回答 = fail-closed 拒(同 portkill/lan)。
///
/// **没有 `timeout` 档**:每端口超时封顶(600ms 默认,≤15s)× 规模上界(≤65535)÷ 并发 30
/// 已让整轮天然有界,旧仓也没有整轮墙钟(`scanner.go:200-410` 只有 ctx 取消),不自造第四个数。
pub const STATUS_KEYS: &[&str] = &["complete", "cancelled", "refused", "gate_unwired"];

/// "扫完一个开放端口都没有"是否合法:**合法**——目标机防火墙全拒/全静默是真结果。
/// 被禁的是**账自相矛盾**(说扫完了却有端口没归位、或说取消了却报"完成")与**把超时演成关闭**。
pub const HONEST_EMPTY: &str =
    "零开放端口是合法事实(目标全关/全静默);被禁的是把超时/故障折成『关闭』,以及账不自洽";

/// 结果表排序:端口号升序(hanxi `scanner.go:385-390` 收尾 `sort.Slice` 按 `Port` 升序)。
pub const SORT_NOTE: &str = "结果按端口号升序(hanxi scanner.go:385-390)";

// ───────────────────────────── 授权(capswitch)口径 ─────────────────────────────

/// 百工能力键:`bg_kernel::capswitch::Capability::PortScan`(`capswitch.rs:85`),
/// Tier::Network(`:125`),落盘键 `"portscan"`(`:136`),屏上题「端口扫描(主动出网)」(`:166`)。
/// **默认关**(fail-closed);Network 档**无 destructive 总闸**(不同于 Portkill 的 Kill 档),
/// 单闸即可 —— 当场读 `capswitch.rs:125` 的四元组,不脑补第二道门。
pub const CAP_KEY: &str = "portscan";
/// 拒因单源:`Decision` 的 `Display` 原文**一字不折叠**上屏(照 `portkill::kill::gate_refusal`、
/// `lan::gate_refusal`)。Network 档被拒只有两族:`NotGranted`(默认关)与 `GrantUntrusted`(坏档)。
pub const GATE_REFUSAL_ORIGIN: &str =
    "capswitch::Decision 的 Display 原文直达机主(照 portkill/lan);Network 档无总闸,拒因只有未授权/坏档两族";
/// D58 落地现状的引用点(DECISIONS.md:326):「④⑤⑥⑦⑧⑨⑩⑪ 各自落地时第一行必须
/// `capswitch::check(...)`,**接不上这道闸就不许把该档翻成 Wired**」——本家即 ⑦。
pub const GATE_MANDATE: &str =
    "DECISIONS.md:326(D58)——⑦ 落地第一行必须 capswitch::check,接不上闸不许翻 Wired";

// ───────────────────────────── 隐私与日志 ─────────────────────────────

/// 主动出网声明(本家与只读档的关键差异):扫描是**对目标主机的端口开 TCP 连接**,
/// 不是只读快照;代理体检另加一条到用户明示的 `host:port` 的连接 + 对固定端点表的出网。
pub const OUTBOUND_DECLARATION: &str =
    "端口扫描是主动出网动作(对目标的每个端口开一条 TCP 连接并可能发协议字节),非只读快照:执行面前置 Capability::PortScan 闸";
/// 凭据口径:代理的用户名/口令**只用于这一次拨号**,不落盘、不回显、不进结果、不进错误
/// (hanxi `proxyprobe.go:44-46` 原注「只用于这一次拨号,不落盘、不回显、不进结果」+
/// `:288-304` `redactSecret` 对三种编码形态 `ReplaceAll → "***"`;`netx/proxydial.go:46-51`
/// 的结构性防泄露——展示形恒剥 userinfo)。百工侧同一纪律,并且**D48③/D55 明文便携**这条
/// 在本家用不上:这里根本没有可存的凭据。
pub const CREDENTIAL_NOTE: &str =
    "代理凭据只进这一次拨号:不落盘、不回显、不进结果、不进错误(错误串按 hanxi proxyprobe.go:288-304 就地抹净);本模块无可存凭据,与 D48③/D55 明文口径无冲突";
/// 日志投影:方言层不记日志(`bg-modules` 无 log 依赖面)。装配根落档时要披露的是
/// 目标地址与开放端口(机器信息),代理地址必须是**剥凭据规范形**(同 hanxi
/// `netx/proxydial.go:62-64` Canonical 口径)。
pub const LOG_PROJECTION: &str =
    "方言层不记日志;装配根落档时目标 IP/开放端口属机器信息,代理地址只许写剥凭据规范形(同 netx Canonical 口径)";

// ───────────────────────────── 与旧仓的在册偏离(逐条点名,不藏) ─────────────────────────────

/// 本家相对 hanxi 的偏离清单(判据 `deviations_are_registered_not_silent` 钉每一条都在屏上出现)。
pub const DEVIATIONS: &[&str] = &[
    "四态拆分:hanxi 把一切拨号错误折成 closed(scanner.go:421-427),百工拆 open/closed/no_answer/indeterminate(任务书硬口径 3 + D61)",
    "并发上限:hanxi 钳位 2000(scanner.go:23)是 goroutine 语义;百工 OS 线程,取默认档 30 为硬上限",
    "目标形态:hanxi 收域名与 IPv6(models.go:14),百工首片只收 IPv4 字面量 —— 域名要先发 DNS、判不了公私,公网红线就形同虚设",
    "扫描经代理中继:hanxi 支持 SOCKS5 隧道扫描(proxydial.go:236-237),百工首片未实施,只直连扫;代理面另有 portscan.proxy_check 一颗钮",
    "TLS 端口协议核验:hanxi 用 net/http + SkipVerify(scanner.go:515),百工 std 无 TLS 栈(D66 不新增依赖)⇒ 只做明文档并如实说『协议判不了』",
    "出口核验端点:hanxi 五条是 https(proxydial.go:299-305),百工同主机同路径降为明文 HTTP:80",
    "socks5h 归一:hanxi 把 socks5/socks5h 归一且由代理端解析域名(proxydial.go:108-111),百工的出口端点在本机解析(std::net 无远端解析档)",
];

// ───────────────────────────── 接线状态(交主会话的 R 条目引用) ─────────────────────────────

/// 引擎侧现成件(核对过语义,不是"看着像"):
pub const ENGINE_READY: &[&str] = &[
    "bg_artifact::Cancel(D33/B8)—— 取消位,逐 worker 派发前查,代理腿的节流 sleep 走 Cancel::pause",
    "bg_kernel::capswitch::check(Capability::PortScan)—— Tier::Network、键 portscan、默认关(capswitch.rs:85/125/136/166)",
    "bg_artifact::fetch.rs:70 DOWNLOAD_READ_IDLE_SECS = 15 —— 借作单端口超时上限,不自造第二个数(D48①)",
    "std::net —— 探测件的全部需要(D66 原文:Rust 用 std::net 就能逐条重写)",
];
/// 本家还欠的接线面(都在装配根/主会话侧,方言层零缺件):
pub const WIRING_ITEMS: &[&str] = &[
    "lib.rs 注册行 `pub mod portscan;`(主会话代改)",
    "registry.rs 两处计数 23→24 + id 名单加 \"portscan\" + icon_track 加臂 \"portscan\" => \"i:search\"(主会话代改)",
    "bg-app/src/host_view.rs native_page() 加一条 portscan(主会话代改)",
    "bg-app dispatch_offline / ui_navigation 计数新值(主会话代改)",
    "泵线把取消钮接到 portscan.cancel(与 lan 同一取消泵,接线即通)",
];
/// 未证实项(交付时点如实登记,不装完成)。
pub const UNPROVEN: &[&str] = &[
    "真网扫公网:范围红线在百工侧一律拒,故旧仓『扫公网主机』这条路径在屏上不存在,无需也未做对账",
    "TLS 端口的协议核验:无 TLS 栈,只做连接探测 + 明文尝试;https 靶的 Server/Title 档拿不到",
    "出口核验端点的真实响应形态(明文 HTTP 是否被各源 301 到 https):本机判据不碰网络,真机段待机主在场",
    "屏上渲染:本家在飞,判据全为离线;NativeReport 页对 portscan 的投影由主会话接线后才有第一帧",
];
