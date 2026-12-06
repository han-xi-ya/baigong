//! lan(局域网扫描)的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs`/`scan.rs`
//! 与判据只读这里,不在别处抄第二份(单源纪律同 `portkill/facts.rs`、`sysinfo/facts.rs`)。
//!
//! **一手基线(2026-12-07 当场 grep 重测,路径相对 `../hanxi`,行号取真值)**:
//! - 引擎:`internal/modules/lan/service.go`(并发/超时/规模收口/进度/取消/结果字段全在此);
//! - MCP 出机面:`internal/mcp/tools_scan.go`(无头层的更严规模与行数上限);
//! - 授权:`internal/mcp/server.go` + `internal/mcp/access.go`(键名 `lan`、默认 false);
//! - 平台件:`internal/platform/platform.go` / `internal/platform/windows/net.go`
//!   (Adapters/NeighborTable/Ping 三件套,Windows 经 GetIpNetTable2 + IcmpSendEcho)。
//!
//! **百工侧轨道形制(2026-12-07 裁决,机器可验)**:`bg-modules ↛ bg-win32`
//! (`xtask/src/gate.rs` LAYERS 已删该边),取数件(真 ICMP/ARP)住装配根,经注入的
//! [`crate::lan::scan::LanProbe`] 接缝进来(形制照 `portkill::PortProbe`、`wifi::WifiProbe`)。
//! **方言层永不碰网络**:本 crate 零 `unsafe`、零 socket、零子进程,只交判据与形状。

// ───────────────────────────── 旧仓身份与话术出处 ─────────────────────────────

/// hanxi `internal/modules/lan/module.go:15` `const ID = "lan"`(MCP 授权粒度同值,
/// `server.go:147` 工具 `hanxi_lan_scan` 的 `ModuleID: "lan"`)。
pub const HANXI_ID: &str = "lan";
/// hanxi `internal/app/catalog.go:248` Name「局域网扫描」(逐字对齐旧仓家族名,本波不改)。
pub const HANXI_NAME: &str = "局域网扫描";
/// hanxi `internal/app/catalog.go:249` lan 条目 Description 原句。**无「。/；/：」可裁**
/// (「、」是并列、不是裁剪分隔符,见 registry.rs:28-50 口径)⇒ 整句逐字取,无偏离。
pub const HANXI_DESCRIPTION: &str = "扫描局域网在线设备、备注设备信息并快速复制 IP";
/// hanxi `module.go` `Version: "0.1.0"`(模块自身代码版本,非上游:本家无上游二进制)。
pub const HANXI_MODULE_VERSION: &str = "0.1.0";
/// hanxi `module.go:47` `Level: extapi.LevelBuiltin`(代码随宿主发布,无第三方件)。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";
/// hanxi `module.go:70-75` Services() 挂 Wails 服务;导航 ID/route 逐字继承。
pub const NAV_ID: &str = "lan";
pub const NAV_ROUTE: &str = "/ext/lan";
/// hanxi `internal/app/catalog.go:249` Category=`network`(与 publicip/portscan 同组)。
pub const CATEGORY: &str = "network";
/// hanxi `frontend/src/constants/navigation.ts:266` `lan: { icon: 'i:radar', route: '/ext/lan' }`。
/// **已知图标缺口登记(2026-12-07 实测)**:百工矢量字形池
/// (`ui/ui_lib/slint/components/button.slint` 的 `n == "…"` 名单:about/alert/box/…/globe/cpu/
/// …,**无 `radar`**)⇒ 目录即便登记 `i:radar`,屏上今天仍**静默回落 `i:box`**——"写了 ≠ 能用"。
/// 本波不改值、不硬加字形(照 portkill `x-octagon` 缺口先例;裁决两案交主会话:①补 radar 字形,
/// ②承认回落或改用池内已有名如 `i:globe`)。
pub const NAV_ICON: &str = "i:radar";
/// 图标缺口的判据用串(装配根/真机验收引用;值与上注同源)。
pub const ICON_TRACK_GAP: &str =
    "radar 不在百工矢量字形池（button.slint 实测 24 名无 radar）：屏上今天回落 i:box —— 补字形/改用 globe/承认回落,三选一待主会话裁";

// ───────────────────────────── 四个数(逐条带出处,判据各钉各的) ─────────────────────────────

/// **并发上限 = 64**(hanxi `internal/modules/lan/service.go:309` `concurrency := 64`,
/// 原注「根据数量提升至 64 并发」)。worker 池大小,`min(64, total)`(`:310-312`)。
/// 这是"声明出来的数字",不是 `for` 出去几千个 goroutine:判据
/// `tests/lan_spec.rs::inflight_never_exceeds_declared_cap` 喂一批私网地址断言峰值在途 ≤ 本值。
pub const MAX_CONCURRENCY: usize = 64;

/// **单地址探测超时 = 1200ms**(hanxi `service.go:332` `Network().Ping(ctx, target,
/// 1200*time.Millisecond)`,每地址 ICMP 超时)。取数件在装配根(`bg_win32` ICMP
/// `IcmpSendEcho`,形制同 `net.go:277`),**方言层不自己掐表**——接缝 [`crate::lan::scan::LanProbe`]
/// 收到 `&Cancel` 与目标,超时/取消由实现侧落地,这里只声明口径值。
pub const PROBE_TIMEOUT_MS: u64 = 1_200;

/// **整轮墙钟预算:≤512 地址 → 10s;>512 → 25s**(hanxi `service.go:263-267`
/// `timeout := 10 * time.Second; if len(targets) > 512 { timeout = 25 * time.Second }`,
/// 再 `context.WithTimeout`,`:269`)。原注「254 个 IP 10 秒,上限 30 秒但实钳 25s」。
/// 方言层的扫描循环到点**停止派发新探测**并如实标"不完整(超时)",绝不说"完成"。
pub const SCAN_BUDGET_LE_512_MS: u64 = 10_000;
/// >512 地址档的整轮预算(hanxi `service.go:266` 同处)。
pub const SCAN_BUDGET_GT_512_MS: u64 = 25_000;
/// 触发 25s 档的地址数阈值(hanxi `service.go:265`)。
pub const SCAN_BUDGET_STEP_TARGETS: usize = 512;

/// **网段最大长度 = /20 即 4096 地址**(hanxi `service.go:211-214` parseTargets CIDR 硬限
/// `if ones < 20 { return ... "CIDR mask /%d is too large (max /20 = 4096 hosts)" }`;
/// IP 范围模式同限 `:176-178` `count > 4096`)。超限**整体拒**,不截断成"只扫前 4096 个"——
/// 截断会把"你要扫 6 万个"演成"扫完了"(谎报进度,正中任务书红线)。
/// 判据 `tests/lan_spec.rs::oversize_subnet_is_refused_not_truncated` 喂一个私网 /16 断言拒手。
pub const MAX_TARGETS: usize = 4_096;

// ───────────────────────────── 范围红线(百工自立,hanxi 侧无此项) ─────────────────────────────

/// **hanxi 侧无范围红线**:已 grep `rfc1918`/`IsPrivate`/`whitelist`/`192.168`/`10.`/`172.`
/// —— `parseTargets`(`service.go:134-232`)对任意 IPv4 CIDR/范围一视同仁,公网段照样放行,
/// 收口只靠规模(§ MAX_TARGETS)。
/// ⇒ 本条是**百工自立的收紧**(任务书硬口径 4:「比并发上限更重要」),不是照搬旧仓:
/// **只许探测"你自己的局域网"**——RFC1918 私有段 + 回环(真机自靶)+ 链路本地;
/// 任何公网地址段一律拒,拒因点名"公网段越界"。判据喂 `8.8.8.0/24` 断言拒手
/// (`tests/lan_spec.rs::public_subnet_is_refused_by_range_redline`)。
pub const RANGE_REDLINE_ORIGIN: &str =
    "hanxi 侧无 RFC1918/白名单红线(parseTargets 对公网段一视同仁,仅靠规模收口)——本条是百工自立收紧,任务书硬口径 4";
/// RFC1918 三段(10/8、172.16/12、192.168/16)——"你自己的局域网"的主集。
pub const RFC1918_NOTE: &str = "10.0.0.0/8、172.16.0.0/12、192.168.0.0/16（RFC1918 私有段）";
/// 允许探测的辅助段:回环(真机验收唯一合法靶)与链路本地(APIPA)。
pub const SELF_TARGET_NOTE: &str =
    "回环 127.0.0.0/8（真机验收只打本机）、链路本地 169.254.0.0/16 视为本机网段";

// ───────────────────────────── 结果字段(DeviceInfo 逐位出处) ─────────────────────────────

/// 旧仓实体模型(hanxi `service.go:27-35` `DeviceInfo`)。**对外字段表,顺序即屏上列序**:
/// `ip`/`mac`/`rttMs`/`isSelf`/`isGateway`/`hostname`/`remark`。
pub const DEVICE_FIELDS: &[&str] = &[
    "ip",
    "mac",
    "rttMs",
    "isSelf",
    "isGateway",
    "hostname",
    "remark",
];

/// `ip`——探测目标 IP(hanxi `service.go:28`,Scan 循环 `:347` 赋值)。
pub const FIELD_IP: &str = "ip";
/// `mac`——两轮 ARP 补全(hanxi `service.go:29`;预拉取 `:276-281` NeighborTable→macMap,
/// 扫后再拉回填 `:398-416`,自机 MAC 从网卡表覆盖 `:284-291`)。取数件在装配根,接缝给 `Option`。
pub const FIELD_MAC: &str = "mac";
/// `rttMs`——往返毫秒(`service.go:32` `rtt.Milliseconds()`,`:350-352` 0 时钳成 1)。
pub const FIELD_RTT: &str = "rttMs";
/// `isSelf`——命中本机 IP 集合(`service.go:33`;集合构造 `:284-291`)。
pub const FIELD_IS_SELF: &str = "isSelf";
/// `isGateway`——`service.go:34` **引擎从不赋值**(全库 grep 仅结构定义 + MCP 透传),
/// 与 `hostname` 同为**保留位**;方言如实标"当前引擎链路不产出",不假装有值。
pub const FIELD_IS_GATEWAY: &str = "isGateway";
/// `hostname`——`service.go:30` **现行引擎链路恒空**(module.go:1-8 包注:无 mDNS/主机名识别,
/// 「wire 兼容保留位」,Scan 内从不赋值)。方言投影为 `null`,声明"保留位恒空"而非隐去。
pub const FIELD_HOSTNAME: &str = "hostname";
/// `remark`——用户备注(`service.go:31`,按 IP 键查、miss 且已知 MAC 再按 MAC 键,`:283/344-348/407-413`;
/// 持久化 `internal/settings/store.go:111 lanRemarks`)。备注库在装配根,接缝给 `Option`。
pub const FIELD_REMARK: &str = "remark";

// ───────────────────────────── 进度与状态口径(单账,不双记) ─────────────────────────────

/// hanxi `service.go:46-50` `LanProgress{ Scanned; Total; Found }` —— 三计数,无百分比。
/// 百工照抄三键,分母 = 解析后地址数(`:305 total := len(targets)`),
/// 分子 `scanned` = atomic 自增(`:334`),`found` = 命中在线数。**同一份账**:
/// `scanned` 只对"已返回探测结果的地址"自增,`found` 只统计"已计入 scanned 的行",
/// 判据 `progress_two_numbers_share_one_ledger` / `zero_progress_never_has_results` 钉住。
pub const PROGRESS_KEYS: &[&str] = &["scanned", "total", "found"];
/// 节流口径(hanxi `service.go:369-378`:未命中分支每 10 个或最后一个才 emit;命中即 emit
/// `:360-365`)。方言保留节流常数给装配根事件通道用,屏上"事实"以终态 total/scanned 为准。
pub const PROGRESS_EMIT_EVERY: u64 = 10;

/// 一次扫描的终态档位键(互斥,判据 `cancelled_report_never_says_complete` 钉"取消≠完成")。
/// - `complete`:跑完且未被取消(含"扫完但零在线"——安静网络是合法事实,见下 HONEST_EMPTY);
/// - `cancelled`:命中取消令牌 ⇒ 回执必说"取消了,扫到 N 条(不完整)",**绝不**说"完成";
/// - `timeout`:整轮墙钟到点停止派发 ⇒ 说"不完整(超时)",同样不说"完成";
/// - `unwired`:取数件未接线 ⇒ 缺件清单,不是结果档(与 `vacant`/空表分家,红线同 portkill);
/// - `refused`:范围红线/规模超限/闸未放行 ⇒ 拒手,压根没派发任何探测。
pub const STATUS_KEYS: &[&str] = &["complete", "cancelled", "timeout", "unwired", "refused"];

/// "扫完但一条都没有"是否合法:**合法**——安静网络(全关机/防火墙吞 ICMP)是真结果,
/// 与"没接线回空表"是两回事。红线禁的是**自相矛盾的账**(probed 说满却说零命中,或 probed=0
/// 却报了在线行),不是"结果为空"本身。判据据本条钉死:`complete_with_zero_is_honest_but_0pct_with_hits_is_not`。
pub const HONEST_EMPTY: &str =
    "扫完零在线是合法事实（安静网络）；被禁的是账自相矛盾：100% 却报了未计入的行 / 0% 却有结果";

// ───────────────────────────── 授权(capswitch)口径 ─────────────────────────────

/// 百工能力键:`bg_kernel::capswitch::Capability::Lan`(`capswitch.rs:113`,
/// Tier::Network(`:138`),落盘键 `"lan"`(`:148`),屏上题「局域网扫描(主动出网)」(`:167`)。
/// **默认关**(fail-closed,hanxi `access.go:15,36,64` + `server.go:25` 注释同口径);
/// Network 档**无 destructive 总闸**(不同于 Portkill 的 Kill 档),单闸即可。
pub const CAP_KEY: &str = "lan";
/// 拒因单源:`Decision` 的 `Display` 原文**一字不折叠**上屏(照 `portkill::kill::gate_refusal`)。
/// Network 档被拒时 `check` 返回 `NotGranted`(默认关)/`GrantUntrusted`(坏档),
/// 两者 Display 各自点名原因,方言不重述、不改写。
pub const GATE_REFUSAL_ORIGIN: &str =
    "capswitch::Decision 的 Display 原文直达机主（照 portkill gate_refusal）；Network 档无总闸，拒因只有未授权/坏档两族";

// ───────────────────────────── 隐私与日志 ─────────────────────────────

/// hanxi MCP 出机面 `tools_scan.go:302-320`:`hostname`/`remark` 属自由文本,经
/// `logging.RedactPII` 打码后**非空才带**;`isSelf`/`isGateway` 仅 true 时出现;
/// 行序按 IPv4 数值升序(`service.go:418-426 sort.Slice`)。百工方言层不记日志
/// (`bg-modules` 无 log 依赖面),隐私口径只作声明交装配根落地。
pub const LOG_PROJECTION: &str =
    "方言层不记日志；装配根出机/落档时 IP/MAC 属机器信息,hostname/remark 属自由文本须打码后非空才带";
/// 主动出网声明(本家与 portkill 查询档的**关键差异**):扫描是**对外发探测包**的动作,
/// 不是只读快照,故必过 `Capability::Lan` 闸——这是任务书硬口径 4 的授权面。
pub const OUTBOUND_DECLARATION: &str =
    "局域网扫描是主动出网动作（对网段内每个地址发 ICMP/ARP 探测），非只读快照：执行面前置 Capability::Lan 闸";

// ───────────────────────────── 接线状态(交主会话的 R 条目引用) ─────────────────────────────

/// 本家还缺的接线件(未接线时 `lan.scan` 如实回缺件清单,不产假结果):
pub const WIRING_ITEMS: &[&str] = &[
    "取数件:bg_win32 的 ICMP/ARP 探测件(形制 hanxi platform.go Adapters/NeighborTable/Ping)——装配根实现 LanProbe::probe 并 set_probe 注入",
    "本机网段清单:装配根从网卡表列本机所在 CIDR(供范围红线放行『本机所在网段』)——经 set_local_nets 注入,未注入时只放行 RFC1918∪回环∪链路本地",
    "能力闸 state 目录:装配根注 set_gate_state_root(= Core.state_root;capswitch 授权档所在)",
    "取消通道:装配根把 UI『停止』钮接到本次扫描的 bg_artifact::Cancel(引擎侧既有取消原语,不自造)",
];
/// 引擎侧现成件(核对过语义,不含"看着像"):
pub const ENGINE_READY: &[&str] = &[
    "bg_kernel::capswitch::check(root, Capability::Lan)——bg-modules→bg-kernel 是允许边,闸在方言内即可判,不必等装配根",
    "bg_artifact::Cancel——唯一取消原语(D33/B8),Clone 共享同位、is_cancelled 纯谓词;扫描循环逐块读到它",
];
