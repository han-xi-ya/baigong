//! publicip 的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs`/`diag.rs` 与
//! 判据只读这里,不在别处抄第二份(单源纪律照 `sysinfo/facts.rs` 与 `portkill/facts.rs`)。
//!
//! **实证基线(2026-12-07 逐文件读完 `../hanxi/internal/modules/publicip/`,当场重测,
//! 不引旧读数)**:
//! - `module.go` 76 行全文:身份(`:14`)、Info(`:33-41`)、Nav(`:45-54`)、PermNetwork 注(`:58`)、
//!   OnInit/OnDestroy 空(`:65-71`)、IsInitialized 恒真(`:74-76`)、SetGate(`:30`);
//! - `service.go` 514 行全文:NetworkOverview(`:24-34`)、缓存纪律(`:36-38` 原注 +
//!   `:53/:62/:64` + `:110-118` 命中支 + `:170-189` 失败不入缓存/降级留痕/写缓存)、
//!   源清单(`:68-87`)、GetNetworkOverview(`:102`)、fetchFamily(`:196-214`)、
//!   fetchIP(`:216-261`)、PingTarget(`:292`)/TraceRoute(`:405`,登记未实施见 spec);
//! - `catalog.go:415-424` 登记面(Description `:417`、Category network `:418`、
//!   DeliveryBuiltinLogical `:419`、Capabilities 空 `:420`、Entrypoints `:421`、
//!   Compatibility `:422`、Permissions 空 `:423`);
//! - 百工侧对照件:`bg-kernel/src/capswitch.rs`(`PublicIp` = Tier::Network、键 `publicip`、
//!   默认关,`:113/:131/:147` 区段)、`bg-artifact/src/fetch.rs:68-72`(15 秒空闲档)、
//!   `bg-artifact/src/cancel.rs`(D33 `Cancel` 令牌,本家取消位直接复用它,零新依赖)。

// ───────────────────────────── 旧仓身份与登记面 ─────────────────────────────

/// hanxi `module.go:14` `const ID = "publicip"`(同时是通知/事件的 moduleID)。
pub const HANXI_ID: &str = "publicip";
/// hanxi `module.go:36` 与 `catalog.go:416` Name 同值「IP 查看」;`Nav().Title`(`:47` 区段)
/// 第三处同值。
pub const HANXI_NAME: &str = "IP 查看";
/// hanxi `module.go:38` / `catalog.go:417` 原句「查看公网 IPv4/IPv6、局域网 IP、
/// 临时 IPv6、网关与 DNS」。后半(局域网/临时 IPv6/网关/DNS)属网卡详情面,
/// **不在本档**——裁剪偏离的成文处见 `spec.rs` 头注(先例:portkill 裁「，」子句)。
pub const HANXI_DESCRIPTION: &str = "查看公网 IPv4/IPv6、局域网 IP、临时 IPv6、网关与 DNS";
/// hanxi `module.go:37` 模块自身代码版本(本家没有上游,不存在"上游版本"可言)。
pub const HANXI_MODULE_VERSION: &str = "0.1.0";
/// hanxi `catalog.go:419` `DeliveryBuiltinLogical`(module.go:40 LevelBuiltin 同义)。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";
/// hanxi `catalog.go:418` Category network + `module.go:53` GroupNetwork 两证同组。
pub const CATEGORY: &str = "network";

pub const NAV_ID: &str = "publicip";
pub const NAV_TITLE: &str = "IP 查看";
pub const NAV_ROUTE: &str = "/ext/publicip";
/// hanxi `module.go:50` Icon `i:globe`。**在册缺口登记(照 portkill/NAV_ICON 形制)**:
/// globe 已在**组头**矢量名单(`registry.rs` GROUP_META network 组 icon,`host_view` 的
/// ICON_ATLAS 放行名单同含),但 `registry::icon_track()` 没有 publicip 臂 ⇒ 目录今天落
/// 兜底 `i:box`。补一臂即可出真图(进 R 条目),裁决前本常量不改值。
pub const NAV_ICON: &str = "i:globe";
pub const ICON_TRACK_GAP: &str =
    "icon_track() 无 publicip 臂：目录今天落 i:box；globe 已在组头放行名单，补一臂即真图（R 条目）";
/// hanxi `module.go:52` Order 50。
pub const NAV_ORDER: u8 = 50;

/// hanxi `module.go:58` 原注:「PermNetwork 覆盖 ipify/3322 等公网 IP 探测源；查询型工具，
/// 生命周期无副作用」——百工侧的对应物就是 capswitch 的 **Network 档**:本家每一次
/// `ip.query` 都是显式出网动作,必须先过闸(与 wifi/envcheck-detect 的只读档不同,**有闸**)。
pub const HANXI_PERM_NOTE: &str =
    "PermNetwork 覆盖 ipify/3322 等公网 IP 探测源；查询型工具，生命周期无副作用（module.go:58）";

// ───────────────────────────── 字段出处表(屏上键 → hanxi 行) ─────────────────────────────

/// 一屏字段表(判据 `report_projection_keys_match_the_declared_field_table` 消费;
/// 每键都落 hanxi 既有 JSON 字段或其明确扩展,"第二份名单"在此单源)。
pub const SCREEN_FIELDS: &[(&str, &str)] = &[
    ("publicIpv4", "hanxi service.go:26 同名键；本家只在**族内一致**时给值，不一致/不可达置 null（口径偏离见 TRUTH_DISCIPLINE ③）"),
    ("publicIpv6", "hanxi service.go:27 同名键；同上，且家宽无 v6 属常态（service.go:180 Info 档）"),
    ("v4", "service.go:28 sourceV4 的展开：百工逐源报告，sourceV4 一个字段装不下\"哪个源说了什么\""),
    ("v6", "service.go:29 sourceV6 同上"),
    ("fetchedAtMs", "service.go:122 fetchedAt 的换形：旧仓本机时区字符串 → epoch 毫秒（方言无时区真相可凭，格式化归屏侧；数值化不是漏字段）"),
    ("says", "service.go:95「可定位哪个源怎么挂的」+ :180/:182 降级话术的屏上合流"),
    ("partial", "service.go:177-183 单族失败只留痕不报错的档位词（v6 无属常态 Info / v4 无仅 v6 命中 Warn）"),
];

/// 族内每源行的键表(行对象单源)。
pub const ROW_FIELDS: &[&str] = &["order", "url", "outcome", "ip", "detail"];

/// hanxi `service.go:33` `Adapters []platform.Adapter`(网卡/网关/DNS/临时 IPv6 详情):
/// **不在本档**。这条字段在百工侧的归属是 sysinfo 家族(d 档网络段,`report.go` 八段之一)
/// 与 wifi 家(已保存 WiFi 查询),publicip 本档只查"我这台的公网出口是什么"——
/// 声明缺口而不悄悄丢字段(判据 `adapters_gap_is_declared_not_dropped`)。
pub const ADAPTERS_GAP: &str =
    "hanxi service.go:33 adapters（局域网 IP/临时 IPv6/网关/DNS）不在本档：那是本机只读面，归 sysinfo/wifi 家；本家只交出口诊断，目录 description 按此裁剪（偏离成文处见 spec.rs 头注）";

// ───────────────────────────── 源清单与默认顺序(逐源带行号) ─────────────────────────────

/// (源 URL, hanxi 行号)。清单与顺序**逐字继承** `service.go:70-76`(v4 六源)——
/// 任务书点名"源清单与默认顺序也要出处",顺序即旧仓默认序,不许重排(重排 = 第二裁决)。
pub const PROVIDERS_V4: &[(&str, &str)] = &[
    ("https://ip.3322.net", "service.go:71"),
    ("https://ddns.oray.com/checkip", "service.go:72"),
    ("https://api.ipify.org", "service.go:73"),
    ("https://myip.ipip.net", "service.go:74"),
    ("https://icanhazip.com", "service.go:75"),
    ("https://ifconfig.me/ip", "service.go:76"),
];

/// v6 四源(`service.go:81-84`)。`icanhazip.com` 与 v4 表重合是旧仓原状(`:75/:84`):
/// 同一 URL 两族各查一次,响应形态本就不同(v6 连接回 v6)⇒ 百工逐源行按"族×源"计,
/// 不去重不合并。
pub const PROVIDERS_V6: &[(&str, &str)] = &[
    ("https://speed.neu6.edu.cn/getIP.php", "service.go:81"),
    ("https://v6.ident.me", "service.go:82"),
    ("https://api6.ipify.org", "service.go:83"),
    ("https://icanhazip.com", "service.go:84"),
];

/// hanxi `service.go:87` v4 提取正则 + `:243-247` 使用支;`:248-256` v6 提取支
/// (切词、剥 `[](),:;"'`、ParseIP、拒 v4 形态)。百工侧的等价物在 `parse.rs`,
/// 两条**刻意不照抄**的偏差写在那儿头注,不在这里留二手说明。
pub const PARSE_PROVENANCE: &str =
    "v4 正则 service.go:87/:243-247；v6 切词+剥括号 service.go:248-256；baigong 侧 parse.rs 逐条款式对齐，两条已裁偏差（数字串不造假、映射/兼容 v4 形态不冒充 v6）见 parse.rs 头注";

/// hanxi `service.go:198-211` 轮询语义:顺序轮询、**首个成功即返回**(`:201`),
/// 全败才聚合逐源错误(`:199-208`),空表防御(`:210-212`「该族未配置任何查询源」)。
/// 百工裁决:**短路换全表**——任务书硬口径①"不一致必须逐源列出"在短路形状下
/// 永远测不出来(第一个成功就走,第二源的异议根本没机会出口),所以本家逐源探完
/// 再判一致/不一致;旧仓的"绝不静默吞错(:195 原注)与空表防御(:210-212)两条照抄。
pub const POLL_DIVERGENCE: &str =
    "hanxi 首个成功即返回（service.go:201）；百工逐源全探（不一致判据的直接前提）——不吞错（:195 原注）与空源表防御（:210-212）照抄";

/// 适配器契约(效果件在装配根,方言只交形状):逐项带旧仓对照行。
pub const ADAPTER_CONTRACT: &[(&str, &str)] = &[
    (
        "单源超时 15 s",
        "引擎既有档：bg-artifact/src/fetch.rs:68-72 DOWNLOAD_READ_IDLE_SECS=15（DECISIONS.md §26 D48① 机主原话「下载卡住不动时要改成 15 秒」；任务书写作 D46 是编号笔误，§24 D46 是 A4 信使取证）。hanxi 侧 3 s 客户端档（service.go:62）/2.5 s ctx 档（service.go:217）是旧仓数——不带过来，不许自定第二个数",
    ),
    ("User-Agent curl/8.0.0", "service.go:224(多个源对默认 UA 关小门,旧仓取证原样)"),
    ("正文上限 512 B", "service.go:236 io.LimitReader——超限截断不是失败"),
    ("非 200 = 该源没答上", "service.go:232-233 bad status %d 原文进 detail"),
    ("空正文 = 答了个空", "service.go:203-205「返回空结果」是源错误的一种,不与解析失败互混"),
    ("超时 ≠ 其他错", "ureq 的 io::ErrorKind::TimedOut 必须映成 ProbeFail::Timeout,不许折进 Failed —— 四态话术的地基在适配器就分家"),
    ("直连出网", "bg-artifact fetch.rs:1663-1670 Agent 无代理档 ⇒ 查到的是**本机裸出口**;hanxi 走 netx 代理链(service.go:55-57 N25 裁决,开了系统代理时探得的是**代理出口**)——两家\"出口\"语义不同,屏上话术不许互相顶(见 sensitivity 投影)"),
];

/// 缓存口径(与 hanxi 的**明示偏离**):旧仓 2 分钟 TTL(`service.go:64`)+ 命中即回
/// (`:110-118`)+ 失败/空结果不入缓存(`:170-176`「失败不配被钉死 2 分钟」)。
/// 百工本家**无缓存**:① 出网是显式动作,每次点击必须重新过闸,缓存回吐会把闸架空
/// (第二次的"结果"其实没问过机主授权没授权过这轮);② 出口 IP 是瞬变事实
/// (拨号重连/代理切换),2 分钟足够撒谎;③ 旧仓"空结果不缓存"的精神——失败不许被
/// 钉死——在无缓存档下天然成立。
pub const CACHE_DISCIPLINE: &str =
    "无缓存：每次 ip.query 都是真出网真过闸（偏离 hanxi service.go:64/:110-118 的 2 分钟 TTL——闸与瞬变事实两条理由见 facts 注释；「失败不配被钉死」（:170-176）照抄成「成功也不钉」）";

/// 取消纪律:复用 D33 `bg_artifact::Cancel`(零依赖、Arc 同位),生效点在**源边界**
/// (本方言逐源查位)+ 单源 15 秒空闲上限(适配器);命中取消 → 整份 Err,
/// 回执只在聚合完成后一次成形——结构上不存在"半行的表"。
pub const CANCEL_DISCIPLINE: &str =
    "取消位 = bg_artifact::Cancel（D33）；逐源边界查位 + 单源 15 s 上限，最坏多等一源；取消后整份作废（Err 话术），无半行表；cancel_run() 只打在途那份，新 run 换新位不吃旧毒";

// ───────────────────────────── 四态话术单源(任务书硬口径①) ─────────────────────────────

/// 族结果档位键(屏上 `verdict` 的取值域;与行档位 `ROW_OUTCOMES` 分家——
/// "源答了"与"族判定"是两个层级,判据 `verdict_keys_never_collapse`)。
pub const FAMILY_ANSWERED: &str = "answered";
pub const FAMILY_DIFFERING: &str = "differing";
pub const FAMILY_UNREACHABLE: &str = "unreachable";

/// 行档位键(单源结果五态;`empty`/`unparsed` 都归"源没给出可用 IP",
/// 但话术各是各的——旧仓 :204 与 :260 就是两条不同错误)。
pub const ROW_ANSWERED: &str = "answered";
pub const ROW_TIMEOUT: &str = "timeout";
pub const ROW_UNPARSED: &str = "unparsed";
pub const ROW_EMPTY: &str = "empty";
pub const ROW_ERROR: &str = "error";

/// 四件事四套话术(任务书点名,判据按串咬死互不混用):
/// ① 这个源答了 → [`PH_ROW_ANSWERED`];② 这个源超时 → [`PH_ROW_TIMEOUT`];
/// ③ 多源答得不一样 → [`PH_FAMILY_DIFFERING`];④ 全部源不可达 → [`PH_ALL_DEAD`]
/// (走 Err,不是屏上一档 verdict!)。行级另两态(空响应/非 IP)是②④的**成因明细**,
/// 各有独立串,不许与"超时"或"没答上"互写。
pub const PH_ROW_ANSWERED: &str = "答了";
pub const PH_ROW_TIMEOUT: &str = "超时（15 秒档到点，链路没吐回结果）";
pub const PH_ROW_UNPARSED: &str = "答了，但吐回来的不是一个可用 IP";
pub const PH_ROW_EMPTY: &str = "答了，但吐回来的是空响应";
pub const PH_ROW_ERROR: &str = "没答上";

pub const PH_FAMILY_ANSWERED: &str = "应答的源口径一致 —— 这是本族出口";
pub const PH_FAMILY_DIFFERING: &str =
    "多源不一致 —— 哪个是真相没人知道；逐源列出，不许挑一个当答案";
pub const PH_FAMILY_UNREACHABLE: &str = "本族全部源不可达 —— 判不了，不是「这个地址不存在」";

/// **全部不可达 = 整段 Err**(任务书红线:「不许演成『没有出口 IP』」)。
/// 开头即"判不了",整串里不出现"没有出口 IP"作陈述句(判据逐条钉)。
pub const PH_ALL_DEAD: &str = "判不了：IPv4 六源 + IPv6 四源全部不可达 —— 这不是「没有出口 IP」，是「查不到」；失败不入任何缓存（hanxi service.go:170-176 同判），下一次调用照常重试";

/// 取消回执(Err)。
pub const PH_CANCELLED: &str =
    "本轮诊断已取消：已探结果整份作废，屏上没有半行的表（取消位在源边界生效，见 CANCEL_DISCIPLINE）";

/// 空源表防御(hanxi `service.go:210-212`「该族未配置任何查询源」照抄:空清单是**配置事故**,
/// 回 nil+空 IP 的"假成功"在旧仓被专门防过,百工同样按"本族判不了"落,绝不进 answered 档)。
pub const PH_FAMILY_EMPTY_LIST: &str =
    "该族未配置任何查询源 —— 这是配置事故不是网络事实，同样按判不了落（hanxi service.go:210-212 同判）";

/// 未接线回执的数据源(与 sysinfo `MISSING_PRIMITIVES`/portkill `WIRING_ITEMS` 同位:
/// "缺哪件、谁来接"当场列齐,不许演成查过了)。
pub const WIRING_ITEMS: &[&str] = &[
    "装配根 RemoteProbe 适配器未注入 set_probe：效果件 = bg-artifact 的 ureq 同步 GET（15 s 空闲档/UA curl/8.0.0/512 B 上限/TimedOut→ProbeFail::Timeout 映射，逐项见 ADAPTER_CONTRACT）",
    "bg-artifact 尚无通用 GET 口（现 API 面向 release 列表）：需主会话加 pub 口（签名提案见汇报 R 条目），适配器在它之上薄包一层",
    "set_gate_state_root(Core.state_root) 未注入：capswitch 的 capabilities.json 所在目录，缺它闸无法回答 = fail-closed 拒",
    "取消钮到 publicip::cancel_run() 的泵线未接（本家已留在途令牌位与 begin_run/cancel_run 成对件）",
];

/// 闸拒语模板(拒因 = `Decision` Display **原文**拼接,零折叠——照 portkill kill.rs:483
/// gate_refusal 形状;判据拿 capswitch 源码的 Display 字面量对全等)。
pub const PH_GATE: &str = "公网出口诊断未获放行：";
pub const PH_UNWIRED_GATE: &str = "能力开关闸的 state_root 未注入，公网出口诊断一律拒";
pub const PH_UNWIRED_PROBE: &str =
    "RemoteProbe 未注入：出网的腿不在本 crate，屏上给不出一张号称查过的源表";

/// 真相纪律(任务书三条硬口径的本家成文处;判据名见括注)。
pub const TRUTH_DISCIPLINE: &[&str] = &[
    "① 四件事四套话术：源答了/源超时/源答得不一样/全部源不可达互不合并（all_unreachable_is_err_not_an_empty_answer、timeout_and_error_and_garbage_are_three_different_rows）",
    "② 全部不可达走 Err（判不了），绝不回「没有出口 IP」或空表；不一致逐源列出，绝不选代表（同上 + inconsistent_sources_are_listed_never_picked）",
    "③ publicIpv4/publicIpv6 只在**族内应答一致**时有值：differing 置 null 是「不挑一个」的投影面兑现，unreachable 置 null 配 verdict 说「判不了」——null 永远不自带任何一种话（verdict_keys_never_collapse）",
    "④ unwired 是接线态不是结果档，永不与 answered/unreachable 互换（portkill unwired_is_never_vacant 同纪律）",
    "⑤ 判据零真出网：全部四态由假探针构造；真出网那一条今天不存在于本文件（见头注与汇报）",
];

/// 源档位词表(plan 屏与判据共用)。
pub const FAMILY_VERDICTS: &[&str] = &[FAMILY_ANSWERED, FAMILY_DIFFERING, FAMILY_UNREACHABLE];
pub const ROW_OUTCOMES: &[&str] = &[
    ROW_ANSWERED,
    ROW_TIMEOUT,
    ROW_UNPARSED,
    ROW_EMPTY,
    ROW_ERROR,
];

/// 正文摘录的屏上限(方言面二次收口:适配器已限 512 B,上屏 excerpt 再压到 120 字符
/// 并压平换行——判据 unparsed_excerpt_is_truncated_and_flattened)。
pub const EXCERPT_MAX_CHARS: usize = 120;

/// 隐私/日志投影(sensitivity 屏数据源;两条通道分家,照 portkill LOG_PROJECTION 形制)。
pub const LOG_PROJECTION: &str =
    "IP 值本就是探测对象对全网公开的事实，上屏全文；日志可投档位词/源名/错误原文，正文摘录一律截断压平（适配器 512 B 上限 + 方言 120 字符，见 EXCERPT_MAX_CHARS）";
pub const SCREEN_NEEDS_OUTBOUND: &str =
    "每次查询 = 向清单里的 10 个外部服务各发一个 GET：暴露本机出口 IP、时间戳与 UA（module.go:58 PermNetwork 同档，百工侧 = capswitch publicip 键）";
