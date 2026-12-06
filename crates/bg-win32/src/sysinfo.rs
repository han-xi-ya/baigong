//! 系统档案的 kernel32 取数件(主会话任务书十件之 ③`computer_name` ④`memory_status`
//! ⑤`uptime_seconds` ⑥`cpu_topology` ⑦`native_arch`)——**全部只读,不改任何系统状态**。
//!
//! # 为什么住本 crate
//! `xtask/src/gate.rs` 的 `layers()` 禁 `bg-modules → bg-win32` 这条边,而 `unsafe` 只准出现在
//! 本 crate(`gate(unsafe)` 实测 `bg-win32 收口`)。sysinfo 方言层(`bg-modules/src/sysinfo/collect.rs`)
//! 只交判据与形状;取数件在这里,装配根再包成 `sysinfo::collect::Source` 注进去。
//!
//! # 形制(照 [`crate::nettab`] / [`crate::terminate`] 的现成写法,三条硬规矩)
//! - **手写 `extern "system"` + `#[link(name = "kernel32")]`**:`Cargo.toml` 零改动、
//!   `windows` crate 零新增 feature(D18「零新 DLL、零新 crate」口径)。
//! - **纯函数层与 syscall 层分开**:[`parse_memory_status`] / [`parse_topology`] /
//!   [`ticks_to_seconds`] / [`arch_from_processor_code`] / [`arch_from_image_machine`] /
//!   [`popcount64`] 只吃固定字节样本,判据在 `tests/sysinfo_prims.rs`,零系统调用;
//!   syscall 层只做「问大小 → 取全 → 把原始字节交给纯函数」,解码只有一处。
//! - **失败必须出声**:[`SysinfoError`] 分「API 坏了(带原始码)」「回包畸形」「这台不是 Windows」
//!   三档,没有一条 `Ok(默认值)` 的退路(档案 #17 族:静默少一栏最坏)。
//!
//! # 两处与旧仓的**有意**分歧(逐条有实测依据)
//! 1. **拓扑走 v2**(`GetLogicalProcessorInformationEx`)而不是 hanxi 的 v1
//!    (`collect_windows.go:152,173-193`)。除了 v2 才有的 `EfficiencyClass`(混合架构大小核)与
//!    `RelationProcessorModule`,**v1 那条路在 x64 上是错位读的**:
//!    `SYSTEM_LOGICAL_PROCESSOR_INFORMATION` 在 x64 是 **32 字节**
//!    (`ProcessorMask: usize@0 Relationship@8 GroupMask@16`),hanxi 的 `lpiRecord` 按 24 字节切、
//!    并把 `Relationship` 放在 @0(那里其实是 `ProcessorMask` 的低 4 字节)。
//!    本机 2026-12-07 一手对照:`got=1280` 按 32 切 = **40 条**,关系计数
//!    `{核:10, NUMA:1, 缓存:28, 封装:1}` —— 与 v2 回包**逐档相同**;
//!    按 hanxi 的 24 切 = 53 条,读出的"Relationship"是 `{0:11, 1:5, 2:13, 3:2, 12:1, 48:1,
//!    192:2, 3072:1, 4196353:5, …}` —— 全是掩码被当成枚举值的垃圾数。
//!    ⇒ 百工侧走 v2 并按 `@32/@40` 读掩码:本机 `cores=10 logical=16 packages=1`,
//!    与正确切分的 v1 互证(v1 十条核记录的掩码 `3,c,30,c0,300,c00,1000,2000,4000,8000`
//!    置位和正好 16)。
//! 2. **`native_arch` 说系统架构,不说"本进程能否跑 32 位"**:hanxi
//!    `collect_windows.go:88,126-132` 用 `GOARCH ∨ IsWow64Process(自身)`,那两个量测的是
//!    "我这个进程是不是 32 位被模拟的",在 ARM64 上跑 x64 进程就会把系统说成 x64。
//!    本口取 `GetNativeSystemInfo.wProcessorArchitecture`(全版本可用)与
//!    `IsWow64Process2`(**Win10 1703+ 才有,故动态取**——静态导入会让宿主在老系统上启动即失败)。
//!    ⚠ 实测坑:`IsWow64Process2` 的两个出参是 **`IMAGE_FILE_MACHINE_*`** 而不是
//!    `PROCESSOR_ARCHITECTURE_*`——本机实测 `NativeMachine = 0x8664`(AMD64)、
//!    `ProcessMachine = 0`(`IMAGE_FILE_MACHINE_UNKNOWN` = 本进程原生运行),而同机
//!    `GetNativeSystemInfo` 给 `9`。两套码族混用就会把 `9` 当 IMAGE 族去解释,
//!    所以 [`arch_from_processor_code`] 与 [`arch_from_image_machine`] 是**两个函数**,判据各钉各的。

use std::ffi::c_void;

/// 失败档:`Err` 与「这台机器没有这个对象」是两件事,后者由返回值说话
/// (如 [`Topology::records`] == 0 之外的一切空值都在返回值里,不在错误里)。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SysinfoError {
    /// 系统调用失败,带**原始 win32 错误码**(不折 HRESULT,口径同 [`crate::win32_code`])。
    #[error("win32 {api} 失败: code={code}")]
    Api { api: &'static str, code: u32 },
    /// 调用成功但回包不是它声称的形状:长度不符/记录越过缓冲/字段自相矛盾。
    /// 这一档**不许降级成"读不到"**——那是采集件自己坏了,机主要看得见。
    #[error("回包畸形:{0}")]
    Malformed(String),
    /// 非 Windows 没有这些取数源(签名不变;调用方按失败处理,不许当 0 用)。
    #[error("bg_win32::sysinfo 仅 Windows 有数据源")]
    Unsupported,
}

/// 本模块的返回型(与 [`crate::Result`] 不同:这里要区分 API 码与回包畸形)。
pub type Result<T, E = SysinfoError> = std::result::Result<T, E>;

// ---------------------------------------------------------------------------
// 纯函数层(跨平台,判据靶子)
// ---------------------------------------------------------------------------

/// `MEMORYSTATUSEX` 的官方长度(x64/x86 同为 64:`DWORD×2 + ULONGLONG×7`)。
/// hanxi `collect_windows.go:203-213` 同形,且原注「dwLength 必须先行置位,否则 API 拒收」。
pub const MEMORYSTATUSEX_BYTES: usize = 64;

/// `GlobalMemoryStatusEx` 的读数(字节)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryStatus {
    /// `dwMemoryLoad`:**快照值**不是静态档(hanxi `report.go:48-50` 原注同口径)。
    pub load_percent: u32,
    /// `ullTotalPhys`:物理内存总量。
    pub total_phys: u64,
    /// `ullAvailPhys`:当前可用物理内存(0 是合法读数,与"读不到"分家)。
    pub avail_phys: u64,
    /// `ullTotalPageFile`:提交上限(含分页文件)。
    pub total_page_file: u64,
    /// `ullAvailPageFile`:提交余量。
    pub avail_page_file: u64,
    /// `ullTotalVirtual`:进程地址空间总量(档案面不展示,取到就带着,不丢信息)。
    pub total_virtual: u64,
    /// `ullAvailVirtual`:进程地址空间余量。
    pub avail_virtual: u64,
}

impl MemoryStatus {
    /// 已提交量 = `TotalPageFile - AvailPageFile`(hanxi `collect_windows.go:228` 同式)。
    /// saturating 而不是 `-`:`avail > total` 的回包(理论形态)绕回成天文数字是**谎报**,
    /// 饱和到 0 才是"没提交"这一档(算术纪律同 [`crate::volume::Space::fits`])。
    pub const fn committed(&self) -> u64 {
        self.total_page_file.saturating_sub(self.avail_page_file)
    }

    /// 已用物理内存 = 总量减可用(不为负)。
    pub const fn used_phys(&self) -> u64 {
        self.total_phys.saturating_sub(self.avail_phys)
    }
}

fn u16_at(bytes: &[u8], off: usize) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(raw))
}

fn u32_at(bytes: &[u8], off: usize) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

fn u64_at(bytes: &[u8], off: usize) -> Option<u64> {
    let raw: [u8; 8] = bytes.get(off..off + 8)?.try_into().ok()?;
    Some(u64::from_le_bytes(raw))
}

/// 原始字节 → [`MemoryStatus`]。偏移逐项对 `winbase.h` 的 `MEMORYSTATUSEX`:
/// `dwLength@0 dwMemoryLoad@4 ullTotalPhys@8 ullAvailPhys@16 ullTotalPageFile@24
/// ullAvailPageFile@32 ullTotalVirtual@40 ullAvailVirtual@48 ullAvailExtendedVirtual@56`。
/// 缓冲不足 64 字节或 `dwLength` 回包不是 64 → [`SysinfoError::Malformed`],不猜半个结构。
pub fn parse_memory_status(bytes: &[u8]) -> Result<MemoryStatus> {
    if bytes.len() < MEMORYSTATUSEX_BYTES {
        return Err(SysinfoError::Malformed(format!(
            "MEMORYSTATUSEX 缓冲 {} 字节,不足结构的 {MEMORYSTATUSEX_BYTES} 字节",
            bytes.len()
        )));
    }
    let declared = u32_at(bytes, 0).unwrap_or(0);
    if declared as usize != MEMORYSTATUSEX_BYTES {
        return Err(SysinfoError::Malformed(format!(
            "MEMORYSTATUSEX.dwLength = {declared},应为 {MEMORYSTATUSEX_BYTES}"
        )));
    }
    Ok(MemoryStatus {
        load_percent: u32_at(bytes, 4).unwrap_or_default(),
        total_phys: u64_at(bytes, 8).unwrap_or_default(),
        avail_phys: u64_at(bytes, 16).unwrap_or_default(),
        total_page_file: u64_at(bytes, 24).unwrap_or_default(),
        avail_page_file: u64_at(bytes, 32).unwrap_or_default(),
        total_virtual: u64_at(bytes, 40).unwrap_or_default(),
        avail_virtual: u64_at(bytes, 48).unwrap_or_default(),
    })
}

/// `GetTickCount64` 毫秒 → 秒(hanxi `collect_windows.go:90` 的 `int64(tick)/1000` 同式)。
/// 整除向下:开机 1999 毫秒说 1 秒不说 2 秒,宁少不吹。
pub const fn ticks_to_seconds(ticks_ms: u64) -> u64 {
    ticks_ms / 1000
}

/// `LOGICAL_PROCESSOR_RELATIONSHIP`(`SetInformation.h`)。未知值带原码留在
/// [`Topology::counts`] 里说话,新系统加了关系档也不会被当成"没有"。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relation {
    ProcessorCore,
    NumaNode,
    Cache,
    ProcessorPackage,
    Group,
    Idle,
    LogicalGroup,
    ProcessorModule,
    Unknown(u32),
}

impl Relation {
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Relation::ProcessorCore,
            1 => Relation::NumaNode,
            2 => Relation::Cache,
            3 => Relation::ProcessorPackage,
            4 => Relation::Group,
            5 => Relation::Idle,
            6 => Relation::LogicalGroup,
            7 => Relation::ProcessorModule,
            other => Relation::Unknown(other),
        }
    }

    /// 原码(屏上"未知关系(8)"这类话术要用,不让人只看到一个词)。
    pub const fn raw(self) -> u32 {
        match self {
            Relation::ProcessorCore => 0,
            Relation::NumaNode => 1,
            Relation::Cache => 2,
            Relation::ProcessorPackage => 3,
            Relation::Group => 4,
            Relation::Idle => 5,
            Relation::LogicalGroup => 6,
            Relation::ProcessorModule => 7,
            Relation::Unknown(other) => other,
        }
    }

    /// 中文档名(呈现层单源;装配根不许自造第二套叫法)。
    pub const fn label_cn(self) -> &'static str {
        match self {
            Relation::ProcessorCore => "处理器核",
            Relation::NumaNode => "NUMA 节点",
            Relation::Cache => "缓存",
            Relation::ProcessorPackage => "处理器封装(插槽)",
            Relation::Group => "处理器组",
            Relation::Idle => "空闲",
            Relation::LogicalGroup => "逻辑组",
            Relation::ProcessorModule => "处理器模块",
            Relation::Unknown(_) => "未知关系",
        }
    }
}

/// `CACHE_TYPE` 话术:0=Unified 1=Instruction 2=Data 3=Reserved 4=Content,其余带原码。
pub fn cache_type_word(raw: u32) -> String {
    match raw {
        0 => "Unified".to_string(),
        1 => "Instruction".to_string(),
        2 => "Data".to_string(),
        3 => "Reserved".to_string(),
        4 => "Content".to_string(),
        other => format!("CacheType{other}"),
    }
}

/// 一条缓存记录(`CACHE_RELATIONSHIP`,本机实测记录长 56)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheInfo {
    /// 层级(本机实测 1/2/3)
    pub level: u8,
    /// 组相联度数(本机实测 P核 L1d = 12、L1i = 8、L2 = 10)
    pub associativity: u8,
    /// 缓存行字节数(本机实测恒 64)
    pub line_size: u16,
    /// 容量字节(本机实测 49152 / 32768 / 1310720 / 20971520)
    pub size: u32,
    /// `CACHE_TYPE` 原码(话术见 [`cache_type_word`])
    pub kind: u32,
    /// 共享这一级缓存的逻辑处理器掩码(本机实测 P核 L1d 掩码 = 0x3,即一对超线程)
    pub mask: u64,
}

/// 一条核记录(`PROCESSOR_RELATIONSHIP`,本机实测记录长 48)。
/// `EfficiencyClass` 是 v2 独有的那一档(v1 没有):本机实测 P 核 = 1、E 核 = 0,
/// 屏上要说清"6 个性能核 + 4 个能效核"就靠它,只交核数与掩码是说不出这句话的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreInfo {
    /// `Flags@8`(0/1,原码交出,不解读)
    pub flags: u8,
    /// `EfficiencyClass@9`:同一台机器上小的数=更高性能档(实测 P=1、E=0;两档谁高谁低
    /// 由系统定,本层只交原码)
    pub efficiency_class: u8,
    /// `GroupCount@30`:这条核跨了几个处理器组(本机实测 1)
    pub group_count: u16,
    /// `GroupMask.Mask@32`:这条核占的逻辑处理器掩码(P 核两位、E 核一位)
    pub mask: u64,
    /// `GroupMask.Group@40`:掩码所属的组号(>64 逻辑处理器的机器才非 0)
    pub group: u16,
}

/// v2 拓扑的汇总。每个数都能指回一条记录;指不到档的记录留在 [`counts`](Topology::counts)
/// 里原样说话,不当"没有"。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topology {
    /// 记录总条数(本机实测 48)
    pub records: usize,
    /// `RelationProcessorCore` 条数 = **物理核**(本机实测 10 = 6P + 4E)
    pub cores: usize,
    /// Σ `popcount(core 掩码)` = **逻辑处理器**(本机实测 16;与 `CentralProcessor`
    /// 子键数在本机相等,但那只是巧合——插槽数那一格走 [`packages`](Self::packages))
    pub logical: usize,
    /// `RelationProcessorPackage` 条数 = **插槽数**(本机实测 1)
    pub packages: usize,
    pub numa_nodes: usize,
    pub groups: usize,
    pub modules: usize,
    /// 缓存明细(本机实测 28 条)
    pub caches: Vec<CacheInfo>,
    /// 核明细(本机实测 10 条,带 `EfficiencyClass` 与掩码)
    pub core_records: Vec<CoreInfo>,
    /// 各关系的条数,按首次出现序(未知关系也在表里)
    pub counts: Vec<(Relation, usize)>,
    /// 交回并走完的缓冲字节数(本机实测 2560)
    pub bytes: usize,
    /// 走完记录后**剩在尾部**的字节数。本机实测 0;不为零说明 API 垫了字节或我们少读了一条,
    /// 如实带着交给屏上/日志,而不是折成"读不到"。
    pub trailing: usize,
}

impl Topology {
    /// 某关系的条数(不在表里 = 这台没报过这一类,返回 0)。
    pub fn count(&self, relation: Relation) -> usize {
        self.counts
            .iter()
            .find(|(r, _)| *r == relation)
            .map(|(_, n)| *n)
            .unwrap_or_default()
    }

    /// 按 `EfficiencyClass` 分档汇总:`(效率级原码, 物理核数, 逻辑处理器数)`,效率级升序。
    /// 本机实测 `[(0, 4, 4), (1, 6, 12)]` = 4 个能效核 + 6 个性能核(超线程在性能核那档)。
    /// **只交原码不翻译**:Windows 说哪一档是"性能核"由系统与 CPU 厂商定,本层不替它下结论。
    pub fn classes(&self) -> Vec<(u8, usize, usize)> {
        let mut out: Vec<(u8, usize, usize)> = Vec::new();
        for c in &self.core_records {
            match out.iter_mut().find(|(ec, _, _)| *ec == c.efficiency_class) {
                Some((_, n, logical)) => {
                    *n += 1;
                    *logical += popcount64(c.mask);
                }
                None => out.push((c.efficiency_class, 1, popcount64(c.mask))),
            }
        }
        out.sort_by_key(|(ec, _, _)| *ec);
        out
    }
}

/// `u64` 置位数(hanxi `collect_windows.go:196-203` 的 `popcountU64` 同一件事,用 std 现成件)。
pub const fn popcount64(value: u64) -> usize {
    value.count_ones() as usize
}

/// 记录头(`SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX`)的公共前缀:
/// `Relationship DWORD@0`、`Size DWORD@4`,联合体负载从 @8 起(负载里 8 字节对齐的字段实测在 @32/@40)。
const RECORD_HEADER: usize = 8;

/// 各关系的**首掩码偏移**(相对记录起点)。逐项对 SDK 元数据 + 本机 2026-12-07 的原始字节 dump:
/// - `PROCESSOR_RELATIONSHIP`(core / package / module 同形):`Flags@8 EfficiencyClass@9
///   Reserved[20]@10 GroupCount@30 GroupMask{Mask@32 Group@40}` → 记录长 48;
/// - `NUMA_NODE_RELATIONSHIP`:`NodeNumber@8 Reserved@12 GroupCount@30 Mask@32` → 48;
/// - `CACHE_RELATIONSHIP`:`Level@8 Associativity@9 LineSize@10 CacheSize@12 Type@16
///   Reserved@20 GroupCount@38 Mask@40` → 56;
/// - `GROUP_RELATIONSHIP`:只数条数(它的有效信息是 `ActiveGroupCount`,与掩码不是一回事)⇒ `None`。
const fn mask_offset(relation: Relation) -> Option<usize> {
    match relation {
        Relation::ProcessorCore
        | Relation::NumaNode
        | Relation::ProcessorPackage
        | Relation::ProcessorModule => Some(32),
        Relation::Cache => Some(40),
        Relation::Group | Relation::Idle | Relation::LogicalGroup | Relation::Unknown(_) => None,
    }
}

/// 一条记录至少要有多少字节才读得完要取的字段。
const fn min_record(relation: Relation) -> usize {
    match mask_offset(relation) {
        Some(off) => off + 8,
        None => RECORD_HEADER,
    }
}

/// 原始缓冲 → [`Topology`]。记录序按 API 交回的原样走,一条都不跳:
/// - `Size == 0` → `Malformed`(会原地打转,绝不能当"到头"静默截断);
/// - 记录越过缓冲末尾 → `Malformed`(hanxi v1 侧对"表头声明 N 条、缓冲装不下"是 `break`
///   丢行,那是 [`crate::nettab`] 头注里点名不学的第 1 条分歧);
/// - 尾部剩余字节 → 记进 [`Topology::trailing`] 说话,既不报错也不静默;
/// - 一条记录都没有 → `Malformed`(一台跑得起来的机器不可能没有核)。
pub fn parse_topology(bytes: &[u8]) -> Result<Topology> {
    let mut out = Topology {
        records: 0,
        cores: 0,
        logical: 0,
        packages: 0,
        numa_nodes: 0,
        groups: 0,
        modules: 0,
        caches: Vec::new(),
        core_records: Vec::new(),
        counts: Vec::new(),
        bytes: bytes.len(),
        trailing: 0,
    };
    let mut cur = 0usize;
    let mut index = 0usize;
    while cur + RECORD_HEADER <= bytes.len() {
        let raw_rel = u32_at(bytes, cur).unwrap_or(u32::MAX);
        let relation = Relation::from_raw(raw_rel);
        let size = u32_at(bytes, cur + 4).unwrap_or_default() as usize;
        if size == 0 {
            return Err(SysinfoError::Malformed(format!(
                "第 {index} 条关系记录(原码 {raw_rel})声称长度 0,无法前进"
            )));
        }
        if size < min_record(relation) {
            return Err(SysinfoError::Malformed(format!(
                "第 {index} 条关系记录(原码 {raw_rel})长 {size},读不完它的字段(至少 {})",
                min_record(relation)
            )));
        }
        if cur + size > bytes.len() {
            return Err(SysinfoError::Malformed(format!(
                "第 {index} 条关系记录(原码 {raw_rel})声称 {size} 字节,缓冲只剩 {}",
                bytes.len() - cur
            )));
        }
        match out.counts.iter_mut().find(|(r, _)| *r == relation) {
            Some((_, n)) => *n += 1,
            None => out.counts.push((relation, 1)),
        }
        out.records += 1;
        match relation {
            Relation::ProcessorCore => {
                out.cores += 1;
                let mask = u64_at(bytes, cur + 32).unwrap_or_default();
                out.logical += popcount64(mask);
                out.core_records.push(CoreInfo {
                    flags: bytes[cur + 8],
                    efficiency_class: bytes[cur + 9],
                    group_count: u16_at(bytes, cur + 30).unwrap_or_default(),
                    mask,
                    // 记录只要 40 字节时就没有组号那一档:交 0 并把"没读到"留给记录长本身说话
                    // (`min_record` 已保证 @32..40 在场,@40..42 不在时按组 0 处理)。
                    group: u16_at(bytes, cur + 40).unwrap_or_default(),
                });
            }
            Relation::ProcessorPackage => out.packages += 1,
            Relation::NumaNode => out.numa_nodes += 1,
            Relation::Group => out.groups += 1,
            Relation::ProcessorModule => out.modules += 1,
            Relation::Cache => out.caches.push(CacheInfo {
                level: bytes[cur + 8],
                associativity: bytes[cur + 9],
                line_size: u16::from_le_bytes([bytes[cur + 10], bytes[cur + 11]]),
                size: u32_at(bytes, cur + 12).unwrap_or_default(),
                kind: u32_at(bytes, cur + 16).unwrap_or_default(),
                mask: u64_at(bytes, cur + 40).unwrap_or_default(),
            }),
            Relation::Idle | Relation::LogicalGroup | Relation::Unknown(_) => {}
        }
        cur += size;
        index += 1;
    }
    out.trailing = bytes.len() - cur;
    if out.records == 0 {
        return Err(SysinfoError::Malformed(
            "拓扑缓冲里一条关系记录都没有".to_string(),
        ));
    }
    Ok(out)
}

/// CPU/系统架构。**两套 win32 码族**(`PROCESSOR_ARCHITECTURE_*` 与 `IMAGE_FILE_MACHINE_*`)
/// 折到同一型,折的时候各用各的函数(见模块头那条 ⚠)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    /// 32 位 x86
    X86,
    /// x86-64
    X64,
    /// IA-64(历史件,常量仍在头文件里)
    Ia64,
    /// 32 位 ARM
    Arm,
    /// 64 位 ARM
    Arm64,
    /// ARM64EC(在 ARM64 上跑的原生 x64 ABI 变体)
    Arm64Ec,
    /// 其余带原码,不冒充已知档
    Unknown(u16),
}

impl Arch {
    /// 屏上档位(单源;装配根不许自己拼字符串)。
    pub fn label(self) -> String {
        match self {
            Arch::X86 => "x86(32 位)".to_string(),
            Arch::X64 => "x64".to_string(),
            Arch::Ia64 => "IA-64".to_string(),
            Arch::Arm => "ARM(32 位)".to_string(),
            Arch::Arm64 => "ARM64".to_string(),
            Arch::Arm64Ec => "ARM64EC".to_string(),
            Arch::Unknown(raw) => format!("未知架构({raw:#06X})"),
        }
    }

    /// 是不是 64 位指令集(`is64Bit` 那一格的真值来源)。
    pub const fn is_64bit(self) -> bool {
        matches!(self, Arch::X64 | Arch::Ia64 | Arch::Arm64 | Arch::Arm64Ec)
    }
}

/// `SYSTEM_INFO.wProcessorArchitecture`(`PROCESSOR_ARCHITECTURE_*`)→ [`Arch`]。
pub const fn arch_from_processor_code(raw: u16) -> Arch {
    match raw {
        0 => Arch::X86,
        5 => Arch::Arm,
        6 => Arch::Ia64,
        9 => Arch::X64,
        12 => Arch::Arm64,
        other => Arch::Unknown(other),
    }
}

/// `IsWow64Process2` 出参(`IMAGE_FILE_MACHINE_*`)→ [`Arch`]。
/// 本机实测 `NativeMachine = 0x8664`;`0` 是 `IMAGE_FILE_MACHINE_UNKNOWN`,
/// 语义是"本进程没被模拟"而**不是**"未知架构"——那一档由 [`Native::emulated`] 说,
/// 所以 [`is_wow64_process2`] 的调用方先判 0 再折档。
pub const fn arch_from_image_machine(raw: u16) -> Arch {
    match raw {
        0x014C => Arch::X86,
        0x01C0 => Arch::Arm,
        0x8664 => Arch::X64,
        0xAA64 => Arch::Arm64,
        0xA641 => Arch::Arm64Ec,
        other => Arch::Unknown(other),
    }
}

/// 系统与本进程的架构关系(⑦`native_arch` 的返回值)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Native {
    /// 系统真实架构
    pub system: Arch,
    /// 本进程架构;`None` = 这台没有 `IsWow64Process2`(Win10 1703 之前),该格不可知
    pub process: Option<Arch>,
    /// 本进程是否跑在模拟层下(x86-on-x64、x64-on-ARM64 都算)
    pub emulated: bool,
    /// 读数走了哪条通道,供屏上/日志说清依据
    pub via: &'static str,
}

impl Native {
    /// 系统是不是 64 位(hanxi `is64Bit` 那一格的**正确**口径)。
    pub const fn system_is_64bit(&self) -> bool {
        self.system.is_64bit()
    }
}

/// `PROCESSOR_ARCHITECTURE_UNKNOWN`(0xFFFF):`GetNativeSystemInfo` 说不出架构时的回值。
const PROCESSOR_ARCHITECTURE_UNKNOWN: u16 = 0xFFFF;
/// `IMAGE_FILE_MACHINE_UNKNOWN`(0):`IsWow64Process2` 用它说"本进程原生运行"。
const IMAGE_FILE_MACHINE_UNKNOWN: u16 = 0;
/// `ERROR_PROC_NOT_FOUND`(127):`GetProcAddress` 对不存在导出的回码(动态取符号时按"不在场"处理)。
const ERROR_PROC_NOT_FOUND: u32 = 127;

// ---------------------------------------------------------------------------
// syscall 层(仅 Windows 有实体)
// ---------------------------------------------------------------------------

/// `COMPUTER_NAME_FORMAT` 里本口用的那一档:`ComputerNamePhysicalDnsHostname`(5)。
/// 选它的依据:Go 的 `os.Hostname()`(`GOROOT/src/os/sys_windows.go:14`)用的就是这一档,
/// 而 hanxi `collect_windows.go:44` 取的是 `os.Hostname()` ⇒ 同形对照。
/// 本机实测(2026-12-07):5 → `xiao-zhang`;NetBIOS(0/4) → `XIAO-ZHANG`(全大写);
/// DNS 域名(2/6)本机是空串 ⇒ 域名那一格本家不采(采了就是空串冒充事实)。
pub const COMPUTER_NAME_PHYSICAL_DNS_HOSTNAME: u32 = 5;
/// `ERROR_MORE_DATA`(234):`GetComputerNameExW` 探长度的正常回值(带所需字符数,含 NUL)。
const ERROR_MORE_DATA: u32 = 234;
/// `RelationAll`(0xFFFF):一次要回全部关系记录(hanxi v1 只有一个形状,无此档)。
const RELATION_ALL: u32 = 0xFFFF;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetComputerNameExW(kind: u32, buffer: *mut u16, length: *mut u32) -> i32;
    fn GlobalMemoryStatusEx(status: *mut u8) -> i32;
    fn GetTickCount64() -> u64;
    fn GetLogicalProcessorInformationEx(relation: u32, buffer: *mut u8, length: *mut u32) -> i32;
    fn GetNativeSystemInfo(info: *mut u8);
    fn IsWow64Process(process: *mut c_void, wow64: *mut i32) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn GetLastError() -> u32;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const i8) -> *mut c_void;
}

/// `SYSTEM_INFO.wProcessorArchitecture` 在 x64 与 x86 两个 ABI 上都在偏移 0(结构首字段是
/// `union { DWORD dwOemId; struct { WORD wProcessorArchitecture; WORD wReserved; }; }`)
/// ⇒ 本口只读首两个字节,不声明整个结构,也不赌后续字段的对齐。
const SYSTEM_INFO_BYTES: usize = 64;

/// `IsWow64Process2(process, *processMachine, *nativeMachine)`(Win10 1703+)。
type IsWow64Process2Fn = unsafe extern "system" fn(*mut c_void, *mut u16, *mut u16) -> i32;

/// 动态取 `IsWow64Process2`;取不到返回 `None`。
/// 为什么不静态 link:老系统上它**不是** `kernel32` 的导出,写进导入表会让宿主 exe
/// 在那些机器上**启动即失败**(D18 的"零新 DLL"不等于"可以赌系统导出")。
#[cfg(windows)]
fn is_wow64_process2() -> Option<IsWow64Process2Fn> {
    let name = crate::utf16("kernel32.dll");
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    // 符号名走 `c"…"` 字面量(clippy 的口径);edition 2021 的 rustc 1.100 支持,
    // 但不能写成 `std::ffi::c"…"`——字面量不能带路径前缀,那才是上一条报错的原因。
    let raw = unsafe { GetProcAddress(module, c"IsWow64Process2".as_ptr().cast::<i8>()) };
    if raw.is_null() {
        return None;
    }
    // 指针宽度相同:把裸地址当函数指针用(与本 crate 裸 FFI 同一手法)。
    Some(unsafe { std::mem::transmute::<*mut c_void, IsWow64Process2Fn>(raw) })
}

/// 计算机名(`GetComputerNameExW(ComputerNamePhysicalDnsHostname)`)。
/// 空串一律 `Err(Malformed)`:屏上的空值会被读成"这台机器没名字",那是谎报。
#[cfg(windows)]
pub fn computer_name() -> Result<String> {
    let api = "GetComputerNameExW";
    let mut length: u32 = 0;
    let probe = unsafe {
        GetComputerNameExW(
            COMPUTER_NAME_PHYSICAL_DNS_HOSTNAME,
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(length),
        )
    };
    if probe == 0 {
        let code = unsafe { GetLastError() };
        // FALSE + ERROR_MORE_DATA 是探长度的**正常**路径;其它回码是故障。
        if code != ERROR_MORE_DATA {
            return Err(SysinfoError::Api {
                api: "GetComputerNameExW(探长度)",
                code,
            });
        }
    }
    if length == 0 {
        return Err(SysinfoError::Malformed(
            "GetComputerNameExW 探长度回报 0 字符,缓冲无从分配".to_string(),
        ));
    }
    let mut buf = vec![0u16; length as usize];
    let mut got = length;
    if unsafe {
        GetComputerNameExW(
            COMPUTER_NAME_PHYSICAL_DNS_HOSTNAME,
            buf.as_mut_ptr(),
            std::ptr::addr_of_mut!(got),
        )
    } == 0
    {
        return Err(SysinfoError::Api {
            api,
            code: unsafe { GetLastError() },
        });
    }
    let n = (got as usize).min(buf.len());
    let name = String::from_utf16_lossy(&buf[..n]);
    if name.is_empty() {
        return Err(SysinfoError::Malformed(
            "GetComputerNameExW 调用成功却交出空串".to_string(),
        ));
    }
    Ok(name)
}

#[cfg(not(windows))]
pub fn computer_name() -> Result<String> {
    Err(SysinfoError::Unsupported)
}

/// 内存快照(`GlobalMemoryStatusEx`)。`dwLength` 先置 64,回包**按原始字节**交
/// [`parse_memory_status`]——解码只有一处,判据与真机走同一条码路。
#[cfg(windows)]
pub fn memory_status() -> Result<MemoryStatus> {
    let mut buf = [0u8; MEMORYSTATUSEX_BYTES];
    buf[0..4].copy_from_slice(&(MEMORYSTATUSEX_BYTES as u32).to_le_bytes());
    if unsafe { GlobalMemoryStatusEx(buf.as_mut_ptr()) } == 0 {
        return Err(SysinfoError::Api {
            api: "GlobalMemoryStatusEx",
            code: unsafe { GetLastError() },
        });
    }
    parse_memory_status(&buf)
}

#[cfg(not(windows))]
pub fn memory_status() -> Result<MemoryStatus> {
    Err(SysinfoError::Unsupported)
}

/// 开机秒数(`GetTickCount64/1000`)。这个调用**没有失败档**(返回 `ULONGLONG`,不设 last error),
/// 所以 `Err` 只可能来自非 Windows 平台——不为它编一个"读不到"的假状态。
#[cfg(windows)]
pub fn uptime_seconds() -> Result<u64> {
    Ok(ticks_to_seconds(uptime_ms()))
}

#[cfg(not(windows))]
pub fn uptime_seconds() -> Result<u64> {
    Err(SysinfoError::Unsupported)
}

/// 同一次调用的毫秒档(要精度的调用方直接拿,免得两次问系统之间机器状态又变了)。
#[cfg(windows)]
pub fn uptime_ms() -> u64 {
    unsafe { GetTickCount64() }
}

#[cfg(not(windows))]
pub fn uptime_ms() -> u64 {
    0
}

/// 逻辑处理器拓扑(`GetLogicalProcessorInformationEx(RelationAll)`):
/// 探大小(`ERROR_INSUFFICIENT_BUFFER` 122 是预期路径,同 [`crate::nettab`] 的探表口径)
/// → 取全 → 原始字节交 [`parse_topology`]。
#[cfg(windows)]
pub fn cpu_topology() -> Result<Topology> {
    let mut length: u32 = 0;
    let probe = unsafe {
        GetLogicalProcessorInformationEx(
            RELATION_ALL,
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(length),
        )
    };
    if length == 0 {
        let code = unsafe { GetLastError() };
        if probe == 0 {
            // 成功却报 0 字节:一台跑着的机器不可能没有拓扑,当畸形出声,不折成空拓扑。
            return Err(SysinfoError::Malformed(
                "GetLogicalProcessorInformationEx 回报 0 字节拓扑".to_string(),
            ));
        }
        return Err(SysinfoError::Api {
            api: "GetLogicalProcessorInformationEx(探长度)",
            code,
        });
    }
    let mut buf = vec![0u8; length as usize];
    let mut got = length;
    if unsafe {
        GetLogicalProcessorInformationEx(
            RELATION_ALL,
            buf.as_mut_ptr(),
            std::ptr::addr_of_mut!(got),
        )
    } == 0
    {
        return Err(SysinfoError::Api {
            api: "GetLogicalProcessorInformationEx",
            code: unsafe { GetLastError() },
        });
    }
    let n = (got as usize).min(buf.len());
    buf.truncate(n);
    parse_topology(&buf)
}

#[cfg(not(windows))]
pub fn cpu_topology() -> Result<Topology> {
    Err(SysinfoError::Unsupported)
}

/// 系统/进程架构。两条通道各取各的,谁在场用谁,缺哪条如实记进 [`Native::via`]。
#[cfg(windows)]
pub fn native_arch() -> Result<Native> {
    let mut si = [0u8; SYSTEM_INFO_BYTES];
    unsafe { GetNativeSystemInfo(si.as_mut_ptr()) };
    let raw_system = u16::from_le_bytes([si[0], si[1]]);
    let mut system = arch_from_processor_code(raw_system);
    let mut via = "GetNativeSystemInfo(IsWow64Process2 不在场)";
    let mut process: Option<Arch> = None;
    let mut emulated = false;

    if let Some(f) = is_wow64_process2() {
        let mut process_raw: u16 = IMAGE_FILE_MACHINE_UNKNOWN;
        let mut native_raw: u16 = PROCESSOR_ARCHITECTURE_UNKNOWN;
        if unsafe { f(GetCurrentProcess(), &mut process_raw, &mut native_raw) } != 0 {
            via = "IsWow64Process2 + GetNativeSystemInfo";
            // ProcessMachine == 0 说的是"本进程原生运行",此时它的架构就是系统架构。
            emulated = process_raw != IMAGE_FILE_MACHINE_UNKNOWN;
            process = Some(arch_from_image_machine(if emulated {
                process_raw
            } else {
                native_raw
            }));
            if system == Arch::Unknown(PROCESSOR_ARCHITECTURE_UNKNOWN) {
                system = arch_from_image_machine(native_raw);
            }
        } else {
            let code = unsafe { GetLastError() };
            if code != 0 && code != ERROR_PROC_NOT_FOUND {
                return Err(SysinfoError::Api {
                    api: "IsWow64Process2",
                    code,
                });
            }
        }
    } else {
        // 老系统只有 IsWow64Process(BOOL):它能说"被模拟",但说不出被模拟的是哪套指令集。
        let mut wow: i32 = 0;
        if unsafe { IsWow64Process(GetCurrentProcess(), &mut wow) } != 0 {
            via = "GetNativeSystemInfo + IsWow64Process(无 IsWow64Process2)";
            emulated = wow != 0;
        }
    }
    Ok(Native {
        system,
        process,
        emulated,
        via,
    })
}

#[cfg(not(windows))]
pub fn native_arch() -> Result<Native> {
    Err(SysinfoError::Unsupported)
}
