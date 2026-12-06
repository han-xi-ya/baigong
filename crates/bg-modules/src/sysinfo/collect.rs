//! sysinfo 的采集面与结果表形状:**一张表 + 一次投影 + 一个可注入的采集器**。
//!
//! ## 为什么采集实现不住在本 crate
//! 取数要碰注册表与 WinAPI,而 `unsafe` 只准出现在 `crates/bg-win32`
//! (`xtask/src/gate.rs:38` `UNSAFE_ALLOWED`,gate 实测 `gate(unsafe): OK (bg-win32 收口)`),
//! 且 `bg-modules/Cargo.toml` 今天**没有** bg-win32 这条依赖(依赖边表允许,清单未声明,
//! 见 `xtask/src/gate.rs:20-23` 与 `crates/bg-app/src/bootstrap.rs:259-261` 的相反口径)。
//! ⇒ 本文件只交**判据与形状**(采什么、怎么分档、拿不到怎么说),
//! 真采集由装配根实现 [`Source`] 并注入(`mod.rs` 头注的接线点清单)。
//! 这正是自建轨道要定下来的分工:后面 8 家(港kill/wifi/lan/…)照这一份抄,
//! 不要再把 WinAPI 往 `bg-modules` 里塞。
//!
//! ## 表就是"缺口清单"
//! [`fields`] 每格带两列一手信息:`api`(hanxi 侧的取数手段,落 `文件:行`)与
//! `reuse`(百工侧现成件 / 缺什么,落 `crates/bg-win32/src/*.rs` 行号 + 本机实测)。
//! 两列都是**给主会话看的**,不是修辞:能复用就别新写,缺的要一次性列齐。

use std::sync::Arc;

use serde_json::{json, Value};

use super::facts::{self, Fact};

// ── 段与档位 ──────────────────────────────────────────────────────────────

/// 八段,与 hanxi `Report` 结构体逐段对齐(`report.go:101-108`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Machine,
    Os,
    Cpu,
    Memory,
    Gpu,
    Displays,
    Volumes,
    Network,
}

pub const SECTIONS: &[Section] = &[
    Section::Machine,
    Section::Os,
    Section::Cpu,
    Section::Memory,
    Section::Gpu,
    Section::Displays,
    Section::Volumes,
    Section::Network,
];

impl Section {
    /// 下发键 = hanxi json tag 的段名(`report.go:101-108`),与前端 banner 的段名同文
    /// (`service.go:215` 把段名拼进 errors)。
    pub fn key(self) -> &'static str {
        match self {
            Section::Machine => "machine",
            Section::Os => "os",
            Section::Cpu => "cpu",
            Section::Memory => "memory",
            Section::Gpu => "gpus",
            Section::Displays => "displays",
            Section::Volumes => "volumes",
            Section::Network => "network",
        }
    }

    /// 表题中文(呈现层单源,UI 不许自造第二套)。
    pub fn title_cn(self) -> &'static str {
        match self {
            Section::Machine => "整机与固件",
            Section::Os => "操作系统",
            Section::Cpu => "处理器",
            Section::Memory => "内存",
            Section::Gpu => "显卡",
            Section::Displays => "显示器",
            Section::Volumes => "磁盘卷",
            Section::Network => "网络接口",
        }
    }

    /// 多行段(数组);其余是单值段(对象)。
    pub fn is_list(self) -> bool {
        matches!(
            self,
            Section::Gpu | Section::Displays | Section::Volumes | Section::Network
        )
    }

    /// 空列表算不算失败。判据出自 hanxi:`collectDisplays` 零条目时
    /// `return nil, fmt.Errorf("未发现活动显示器")`(`collect_windows.go:290-292`)、
    /// `collectVolumes` 同理(`:372-374`)—— 一台跑得起来的机器不可能既没屏也没卷,
    /// 空 = 采集失败,必须进 errors。显卡与网卡可以为零(虚拟/无适配器),不报失败。
    pub fn empty_is_failure(self) -> bool {
        self.empty_failure_text().is_some()
    }

    /// 失败串**逐字照抄 hanxi**(段级告警是给用户看的,自造一句就成了第二套口径)。
    pub fn empty_failure_text(self) -> Option<&'static str> {
        match self {
            Section::Displays => Some("未发现活动显示器"), // collect_windows.go:291
            Section::Volumes => Some("未发现逻辑卷"),      // collect_windows.go:373
            _ => None,
        }
    }

    /// overview 档整行剥除的判据(hanxi `tools_sysinfo.go:66-68` 剥环回接口)。
    /// 返回 true = 这一行在摘要档不出现;与"某字段不出现"是两件事,故单独一位。
    pub fn overview_drops_row(row: &Row) -> bool {
        row.get("loopback")
            .and_then(|f| match f {
                Fact::Known(v) => v.as_bool(),
                Fact::Absent(_) => None,
            })
            .unwrap_or(false)
    }
}

/// 档位(hanxi `tools_sysinfo.go:49-56`:未知档位**报错**,不许悄悄退回默认档 ——
/// 打错 `ful1` 却拿到摘要,用户会以为这台机器没有 MAC)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Overview,
    Full,
}

impl Level {
    pub fn key(self) -> &'static str {
        match self {
            Level::Overview => "overview",
            Level::Full => "full",
        }
    }

    /// 缺省 = overview(hanxi `req.GetString("level", "overview")`,:44);
    /// 非字符串或未知值 → Err。
    pub fn parse(args: &Value) -> Result<Level, String> {
        match args.get("level") {
            None => Ok(Level::Overview),
            Some(Value::Null) => Ok(Level::Overview),
            Some(Value::String(s)) if s.is_empty() => Ok(Level::Overview),
            Some(Value::String(s)) if s == "overview" => Ok(Level::Overview),
            Some(Value::String(s)) if s == "full" => Ok(Level::Full),
            Some(other) => Err(format!(
                "未知档位 {other}：只支持 overview（默认）与 full（全量逐项）"
            )),
        }
    }
}

// ── 采集表(字段级单源) ───────────────────────────────────────────────────

/// 一格在两档里的归属。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// 摘要档与全量档都在
    Both,
    /// 只有全量档有(hanxi overviewPayload 剥掉的那些)
    FullOnly,
}

/// 一个字段:键名、表题、档位归属、hanxi 取数手段、百工现成件/缺口。
#[derive(Debug, Clone, Copy)]
pub struct FieldSpec {
    /// 下发键 = hanxi json tag(`report.go` 逐行)
    pub key: &'static str,
    /// 表题(`SysInfoView.vue` 的中文标签口径)
    pub label_cn: &'static str,
    pub tier: Tier,
    /// hanxi 侧怎么拿到这一格(一手出处)
    pub api: &'static str,
    /// 百工侧现在有什么、缺什么(装配根据此派活)
    pub reuse: &'static str,
}

impl FieldSpec {
    pub fn in_level(self, level: Level) -> bool {
        match level {
            Level::Full => true,
            Level::Overview => self.tier == Tier::Both,
        }
    }
}

// 两枚复用档常量(避免三十行里重复同一句长注释)
const SZ: &str = "现成件 bg_win32::registry::get_string（REG_SZ 档，registry.rs:147）";
const DWORD: &str = "缺 REG_DWORD 读口（get_string 只带 RRF_RT_REG_SZ，registry.rs:150）";

/// 段 → 字段表。**分档字段集、采集手段、缺口三件事的唯一成文处**。
/// 八张表各自是 `static`:`&[FieldSpec]` 字面量在这里拿不到 'static
/// (数组里的 const fn 调用不参与 rvalue promotion),写成 static 才是真静态存储。
pub fn fields(section: Section) -> &'static [FieldSpec] {
    match section {
        Section::Machine => MACHINE,
        Section::Os => OS,
        Section::Cpu => CPU,
        Section::Memory => MEMORY,
        Section::Gpu => GPU,
        Section::Displays => DISPLAYS,
        Section::Volumes => VOLUMES,
        Section::Network => NETWORK,
    }
}

static MACHINE: &[FieldSpec] = &[
            f("hostname", "计算机名", Tier::Both, "os.Hostname()（collect_windows.go:44）", "缺 GetComputerNameExW 封装（std 无本机名口）"),
            f("manufacturer", "制造商", Tier::Both, "HKLM\\HARDWARE\\DESCRIPTION\\System\\BIOS!SystemManufacturer（:45-50）", SZ),
            f("model", "型号", Tier::Both, "同键 SystemProductName，空则回落 …\\System\\BaseBoard!Product（:51-60）", "SZ；**回落键本机实测不存在**（2026-12-06 直查），建议回落链补同 BIOS 键的 BaseBoardProduct（本机在场）"),
            f("biosVendor", "BIOS 厂商", Tier::FullOnly, "BIOS!BIOSVendor（:52）", SZ),
            f("biosVersion", "BIOS 版本", Tier::FullOnly, "BIOS!BIOSVersion（:53）", SZ),
            f("productId", "产品 ID", Tier::FullOnly, "report.go:21 声明了、采集侧**零赋值点**（全包 grep 无 ProductID 赋值）", "缺 CurrentVersion!ProductID 读数；本家登记该格但必须走 Absent，不许学它留空串"),
            f("systemSku", "SKU", Tier::FullOnly, "BIOS!SystemSku（:54）", "SZ；组装机常缺 ⇒ 缺是事实，不是失败"),
    ];

static OS: &[FieldSpec] = &[
            f("productName", "系统名称", Tier::Both, "CurrentVersion!ProductName + 构建号规一（:71,87,97-103）", SZ),
            f("edition", "版本族", Tier::FullOnly, "CurrentVersion!EditionID（:79）", SZ),
            f("version", "特性更新", Tier::Both, "DisplayVersion 缺则 ReleaseId（:80-83）", SZ),
            f("build", "构建号", Tier::Both, "BuildLabEx 取两段 缺则 CurrentBuildNumber（:72-78）", SZ),
            f("installDate", "装机日期", Tier::FullOnly, "CurrentVersion!InstallDate 秒级 Unix（:84-86；本机实测 REG_DWORD）", DWORD),
            f("is64Bit", "64 位", Tier::Both, "GOARCH ∨ IsWow64Process 自测（:88,126-132）", "缺 IsWow64Process2/GetNativeSystemInfo；**口径分歧**:hanxi 那两样测的是本进程能否跑 32 位，不等于系统架构（ARM64 上跑 x64 进程即误判）"),
            f("uptime", "开机时长", Tier::Both, "GetTickCount64/1000 + 人话化（:89-91,403-417）", "缺 GetTickCount64 封装（bg_win32 现无）"),
            f("uptimeSeconds", "开机秒数", Tier::FullOnly, "同上机器可读档（report.go:35 供前端轮询/排序）", "同上，一次调用两格共用"),
    ];

static CPU: &[FieldSpec] = &[
            f("name", "型号", Tier::Both, "CentralProcessor\\0!ProcessorNameString（:137-140）", SZ),
            f("vendor", "厂商", Tier::Both, "CentralProcessor\\0!VendorIdentifier（:141）", SZ),
            f("speedMHz", "主频", Tier::Both, "CentralProcessor\\0!~MHz（:142-144；report.go:42 原注是**当前值**口径）", DWORD),
            f("cores", "物理核", Tier::Both, "GetLogicalProcessorInformation 数 Relationship==0（:152,173-193）", "缺 GetLogicalProcessorInformation(Ex) 封装"),
            f("logical", "逻辑核", Tier::Both, "runtime.NumCPU 缺则同 LPInfo 掩码计数（:136,156-159）", "std::thread::available_parallelism 可当 hanxi 的 NumCPU 档；核数真相仍缺 LPInfo"),
            f("sockets", "处理器子键数", Tier::FullOnly, "CentralProcessor 子键个数（:147-151）", "缺子键枚举口；**本机实测 16 个子键 = 逻辑处理器数**，hanxi 字段名叫 Sockets 是误名 ⇒ 百工侧改称「逻辑处理器枚举数」，不许冒充插槽数"),
    ];

static MEMORY: &[FieldSpec] = &[
    f(
        "totalBytes",
        "总容量",
        Tier::Both,
        "GlobalMemoryStatusEx!dwTotalPhys（:218-225）",
        "缺 GlobalMemoryStatusEx 封装（bg_win32::metrics 只有自身进程工作集，metrics.rs:5）",
    ),
    f(
        "availableBytes",
        "可用",
        Tier::Both,
        "同 API!dwAvailPhys（:226）",
        "同上，一次调用五格共用",
    ),
    f(
        "loadPercent",
        "占用率",
        Tier::Both,
        "同 API!dwMemoryLoad（:227）",
        "同上；**快照值**不是静态档（report.go:48-50 原注）",
    ),
    f(
        "commitTotal",
        "提交量",
        Tier::FullOnly,
        "TotalPageFile-AvailPageFile（:228）",
        "同上",
    ),
    f(
        "commitLimit",
        "提交上限",
        Tier::FullOnly,
        "同 API!TotalPageFile（:229）",
        "同上",
    ),
];

static GPU: &[FieldSpec] = &[
            f("desc", "设备名", Tier::Both, "HKLM\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-…}\\0000!DriverDesc（:296-317）", "SZ；**缺子键枚举口**（实例键 0000/0001…，且要跳过 Properties 等，:309）"),
            f("provider", "驱动提供方", Tier::FullOnly, "同键 ProviderName（:318）", "SZ"),
            f("driverVersion", "驱动版本", Tier::Both, "同键 DriverVersion（:319）", "SZ"),
            f("driverDate", "驱动日期", Tier::FullOnly, "同键按**整型** FILETIME 读（:320-322）", "DWORD 缺；且本机实测 DriverDate 是 REG_SZ「8-21-2025」、FILETIME 在 DriverDateData（REG_BINARY）⇒ 两形制都要读，换算见 facts::driver_date_from_*，**日期必须吃本地时区偏移**（可复用 bg_win32::time::local_offset_min，time.rs:137）"),
    ];

static DISPLAYS: &[FieldSpec] = &[
            f("name", "设备名", Tier::FullOnly, "EnumDisplayDevicesW!DeviceName（:259-273）", "缺 EnumDisplayDevices 封装（bg_win32::window 只有窗口面，无显示器面）"),
            f("width", "宽", Tier::Both, "EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)（:275-281）", "缺 EnumDisplaySettings 封装"),
            f("height", "高", Tier::Both, "同上（:281）", "同上"),
            f("refreshHz", "刷新率", Tier::Both, "同上 DisplayFrequency（:281）", "同上；**当前模式快照**不是面板能力（report.go:66-68 原注）"),
            f("colorBits", "色深", Tier::FullOnly, "同上 BitsPerPel（:282）", "同上"),
            f("primary", "主屏", Tier::Both, "StateFlags&DISPLAY_DEVICE_PRIMARY_DEVICE（:273）", "同上；EDID 品牌型号首版**如实缺席**（report.go:8-10 原注：要 WMI 或 DeviceIoControl，收益/复杂度不匹配）"),
    ];

static VOLUMES: &[FieldSpec] = &[
            f("letter", "盘符", Tier::Both, "GetLogicalDrives 掩码（:332-341）", "缺盘符枚举口（volume.rs 只按给定路径探测）"),
            f("label", "卷标", Tier::FullOnly, "GetVolumeInformationW 名缓冲（:364-368）", "缺 GetVolumeInformation 封装"),
            f("fileSystem", "文件系统", Tier::FullOnly, "同上 fs 缓冲（:366-369）", "同上"),
            f("type", "类型", Tier::Both, "GetDriveTypeW 六档（:346-359）", "缺 GetDriveType 封装；词表见 facts::drive_type_label（前端 'unknown→未知' 兜底同文，SysInfoView.vue:128）"),
            f("totalBytes", "容量", Tier::Both, "GetDiskFreeSpaceExW（:360-363）", "**现成件 bg_win32::volume::space（volume.rs:66，free/total/total_free 三档）**；失败口径也已定：读不到一律 Err，不折成 0（volume.rs:8-11）"),
            f("freeBytes", "可用", Tier::Both, "同上（:361-362）", "同上；物理盘型号/序列号首版如实缺席（report.go:8-10）"),
    ];

static NETWORK: &[FieldSpec] = &[
            f("name", "接口名", Tier::Both, "Go 标准库 net.Interfaces!Name（:378-386）", "缺 GetAdaptersAddresses 封装（**不许 exec ipconfig/getmac**：hanxi 走标准库而非命令行，本家同理）"),
            f("description", "描述", Tier::FullOnly, "report.go:91 声明了、采集侧**零赋值点**（全包 grep 无 .Description 赋值）", "缺 GetAdaptersAddresses 的 Description 字段；本家登记但必须走 Absent，不许学它留空串"),
            f("mac", "MAC", Tier::FullOnly, "net.Interfaces!HardwareAddr（:387）", "同上（PhysicalAddress）；机器指纹，摘要档不给（tools_sysinfo.go:17-19 口径）"),
            f("mtu", "MTU", Tier::FullOnly, "同上 MTU（:388）", "同上（Mtu）"),
            f("up", "已启用", Tier::Both, "同上 FlagUp（:389）", "同上（OperStatus/ADMIN_UP）"),
            f("loopback", "环回", Tier::FullOnly, "同上 FlagLoopback（:390）", "同上；摘要有用它整行剥除（Section::overview_drops_row）"),
            f("addresses", "地址", Tier::Both, "ifi.Addrs 去前缀长度（:392-396）", "同上；本机含虚拟适配器（实测 Todesk 虚拟显卡同族会带虚拟网卡）⇒ 只列「这台有什么」，不筛不猜"),
    ];

const fn f(
    key: &'static str,
    label_cn: &'static str,
    tier: Tier,
    api: &'static str,
    reuse: &'static str,
) -> FieldSpec {
    FieldSpec {
        key,
        label_cn,
        tier,
        api,
        reuse,
    }
}

/// 某段在某档下的键集(测试与 UI 的唯一取法)。
pub fn keys_of(section: Section, level: Level) -> Vec<&'static str> {
    fields(section)
        .iter()
        .filter(|s| s.in_level(level))
        .map(|s| s.key)
        .collect()
}

// ── 采集器注入面 ──────────────────────────────────────────────────────────

/// 一行记录:格子按 [`fields`] 的键名回。单值段给一行,多行段每条目一行。
#[derive(Debug, Clone, Default)]
pub struct Row(pub Vec<(&'static str, Fact)>);

impl Row {
    pub fn get(&self, key: &str) -> Option<&Fact> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }
}

/// 采集器。**装配根实现,本 crate 只消费**(理由见文件头注:unsafe 收口在 bg-win32)。
pub trait Source: Send + Sync {
    /// 采一段:
    /// - `Err(原因)` ⇒ 整段降级进 errors(hanxi `service.go:212-217` 的同形口径);
    /// - `Ok(rows)` 里**没列出的格子**按 `Absent(NotCollected)` 下发 —— 漏一格也要出声,
    ///   不许静默少一栏(那是档案 #17 那一族"看起来全绿其实少东西")。
    fn collect(&self, section: Section) -> Result<Vec<Row>, String>;
}

/// 结果表:`{level, collectedAtMs, sections:{…}, errors:[…]}`。
/// 两档都透传 errors(hanxi `tools_sysinfo.go:63`「段级 errors 两档都透传——
/// 降级不可见比信息不全更糟」)。
pub fn report(src: &dyn Source, level: Level) -> Value {
    let mut sections = serde_json::Map::new();
    let mut errors: Vec<String> = Vec::new();
    for section in SECTIONS {
        match src.collect(*section) {
            Err(cause) => {
                // 整段失败也要在表里留一位(absent 标记),否则前端只能靠 errors 字符串
                // 反查"哪一段没了"——键在场、值说话,才是结果表该有的形状
                errors.push(facts::section_error(section.key(), &cause));
                sections.insert(section.key().to_string(), json!({ "absent": cause }));
                continue;
            }
            Ok(rows) => {
                if rows.is_empty() {
                    if let Some(text) = section.empty_failure_text() {
                        // hanxi :290-292/:372-374 把"零条目"判成失败,不是"表为空"
                        errors.push(facts::section_error(section.key(), text));
                    } else if !section.is_list() {
                        // 单值段零行没有合法解释:整段没交 = 必须出声,不许留一张空卡
                        errors.push(facts::section_error(section.key(), "采集器没交这一段"));
                    }
                }
                let kept: Vec<Value> = rows
                    .iter()
                    .filter(|r| level != Level::Overview || !Section::overview_drops_row(r))
                    .map(|r| project(*section, level, r))
                    .collect();
                let value = if section.is_list() {
                    Value::Array(kept)
                } else {
                    kept.into_iter()
                        .next()
                        // 零行的单值段:值位也留 absent,与 errors 同一条事实两处都说得通
                        .unwrap_or_else(|| json!({ "absent": "采集器没交这一段" }))
                };
                sections.insert(section.key().to_string(), value);
            }
        }
    }
    json!({
        "level": level.key(),
        // 采集时刻由后端给:前端拿"收到回包的时刻"冒充采集时刻会少一个往返
        // (hanxi 前端就是这么记的,SysInfoView.vue:29 `new Date().toLocaleTimeString()`)
        "collectedAtMs": now_ms(),
        "sections": Value::Object(sections),
        "errors": errors,
    })
}

/// 一行按档位投影:档位外不出现,档位内缺格 → 带原因的 absent。
fn project(section: Section, level: Level, row: &Row) -> Value {
    let mut out = serde_json::Map::new();
    for spec in fields(section) {
        if !spec.in_level(level) {
            continue;
        }
        let fact = row
            .get(spec.key)
            .cloned()
            .unwrap_or_else(|| Fact::absent(facts::Reason::NotCollected));
        out.insert(spec.key.to_string(), fact.to_json());
    }
    Value::Object(out)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        // 时钟走到 1970 之前:这不是"没有时刻",是系统时钟坏了,给 0 让消费方看得见
        .unwrap_or(0)
}

/// 采集计划(纯数据):装配根与后续模块都读这一份,别在别处抄第二张表。
pub fn plan() -> Value {
    let sections: Vec<Value> = SECTIONS
        .iter()
        .map(|s| {
            json!({
                "key": s.key(),
                "title": s.title_cn(),
                "list": s.is_list(),
                "emptyIsFailure": s.empty_is_failure(),
                "fields": fields(*s)
                    .iter()
                    .map(|fd| json!({
                        "key": fd.key,
                        "label": fd.label_cn,
                        "tier": if fd.tier == Tier::Both { "overview" } else { "full" },
                        "api": fd.api,
                        "reuse": fd.reuse,
                    }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({ "sections": sections, "cache": super::spec::decl().cache })
}

/// 两档各露出什么(hanxi `tools_sysinfo.go:31-34` 工具描述原文 + `:17-19` 敏感面口径)。
pub fn sensitivity() -> Value {
    json!({
        "overview": "整机/系统/CPU/内存/显卡/显示器/磁盘/网卡的摘要视图：含计算机名与本机 IP，不含 BIOS、产品 ID、MAC、环回接口",
        "full": "逐项细节：追加 BIOS 厂商与版本、Windows 产品 ID、网卡 MAC/MTU/环回、卷标与文件系统、内存提交量",
        "note": "两档都只在本机产生，零出网；段级采集失败会进 errors，不装作全绿",
    })
}

/// 一次方言调用。`source` 未注入时**不产出假报告**:回缺件清单,
/// 让屏幕说"这条链今天没接上",而不是给一张空表(hanxi 侧对应物是模块停用被门拒,
/// `service.go:205-209` 的 `holder.Enter()` 错误通道)。
pub fn reply(engine: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    match method {
        "report.collect" => {
            let level = Level::parse(args)?;
            match &engine.source {
                None => Ok(json!({
                    "ok": false,
                    "unwired": "sysinfo 采集器未接线：bg-modules 不许出现 unsafe，取数件在 bg-win32",
                    "missing": MISSING_PRIMITIVES,
                    "plan": plan()["sections"].clone(),
                })),
                Some(src) => Ok(report(src.as_ref(), level)),
            }
        }
        "report.plan" => Ok(plan()),
        "report.sensitivity" => Ok(sensitivity()),
        // 维护动作:登记在场、执行拒手(边界见 spec::MAINTENANCE_REGISTERED 注)
        "purge.standby" | "purge.workingsets" => Ok(json!({
            "ok": false,
            "refused": super::spec::MAINTENANCE_UNIMPLEMENTED_REASON,
            "needs": ["能力开关层（D57a ⓪）", "一次性提权 helper（hanxi purge_windows.go:39,54）", "前后逐项链账（hanxi service.go:43-47）"],
        })),
        other => Err(format!("unknown sysinfo dialect method: {other}")),
    }
}

/// 显式持有采集器,好让判据能同时测"已接"与"未接"两条路(全局状态会让测试互相踩)。
pub struct Engine {
    pub source: Option<Arc<dyn Source>>,
}

impl Engine {
    /// 未接线态(今天生产环境的真状态)。
    pub fn detached() -> Self {
        Self { source: None }
    }

    pub fn with(source: Arc<dyn Source>) -> Self {
        Self {
            source: Some(source),
        }
    }
}

/// 缺的采集件(一次列齐交主会话;两列都在 [`fields`] 的 `reuse` 上逐字段挂着)。
pub const MISSING_PRIMITIVES: &[&str] = &[
    "bg_win32::registry::get_dword（~MHz、InstallDate、DriverDate 整型档）",
    "bg_win32::registry::subkeys（GPU 实例键 0000…、CentralProcessor 枚举）",
    "bg_win32::sysinfo::computer_name（GetComputerNameExW）",
    "bg_win32::sysinfo::memory_status（GlobalMemoryStatusEx）",
    "bg_win32::sysinfo::uptime_seconds（GetTickCount64）",
    "bg_win32::sysinfo::cpu_topology（GetLogicalProcessorInformationEx）",
    "bg_win32::sysinfo::native_arch（IsWow64Process2 / GetNativeSystemInfo）",
    "bg_win32::display::monitors（EnumDisplayDevices + EnumDisplaySettings）",
    "bg_win32::volume::enumerate（GetLogicalDrives + GetDriveType + GetVolumeInformation）",
    "bg_win32::netif::adapters（GetAdaptersAddresses：名称/描述/MAC/MTU/状态/地址）",
];

/// 直接可复用的现成件(核对过签名与语义,不含"看着像")。
pub const REUSED_PRIMITIVES: &[&str] = &[
    "bg_win32::registry::get_string（REG_SZ 只读，registry.rs:147；HKLM 读不受「写只允许 HKCU」红线影响，:5-9）",
    "bg_win32::volume::space（GetDiskFreeSpaceExW → free/total/total_free，volume.rs:66）",
    "bg_win32::time::local_offset_min（本地时区偏置，time.rs:137，喂驱动日期换算）",
];
