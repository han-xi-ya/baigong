//! `bg_win32::sysinfo` 的**离线判据闸**(表驱动,零系统调用)+ 五件真机只读实测原文。
//!
//! 判据分两层各自的靶子(形制同 `tests/nettab.rs`:纯函数吃固定字节样本,真机段只读):
//! - 解析层:`parse_memory_status`(金标准 64 字节回包 + 三种畸形)、
//!   `parse_topology`(手搓 v2 记录:core/cache/package/numa/group/未知关系 + 四种越界档)、
//!   `ticks_to_seconds`、`arch_from_processor_code`/`arch_from_image_machine`(**两套码族各钉各的**)、
//!   `Relation::from_raw`/`raw`、`popcount64`、`cache_type_word`、`Arch::label`/`is_64bit`;
//! - 真机层:本机 2026-12-07 的一手读数(内存/开机/拓扑/计算机名/架构),
//!   断言的是**任何 Windows 机器都成立**的形状(核数>0、总内存>0…),机器特有的值只打印不钉死。

use bg_win32::sysinfo::{
    arch_from_image_machine, arch_from_processor_code, cache_type_word, computer_name,
    memory_status, parse_memory_status, parse_topology, popcount64, ticks_to_seconds, uptime_ms,
    uptime_seconds, Arch, MemoryStatus, Relation, MEMORYSTATUSEX_BYTES,
};

// ---------------------------------------------------------------------------
// 夹具:按 MEMORYSTATUSEX / v2 拓扑记录的手搓字节(小端)
// ---------------------------------------------------------------------------

fn le32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn le64(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

/// 一条 `MEMORYSTATUSEX` 的 64 字节(本机实测值:总量 47.76 GiB、占用 52%)。
fn memory_status_bytes() -> Vec<u8> {
    let mut v = Vec::new();
    le32(&mut v, 64); // dwLength
    le32(&mut v, 52); // dwMemoryLoad
    le64(&mut v, 51_284_197_376); // ullTotalPhys
    le64(&mut v, 24_576_110_592); // ullAvailPhys
    le64(&mut v, 59_935_997_952); // ullTotalPageFile
    le64(&mut v, 21_320_130_560); // ullAvailPageFile
    le64(&mut v, 140_737_488_224_768); // ullTotalVirtual(x64 用户地址空间)
    le64(&mut v, 140_737_387_784_192); // ullAvailVirtual
    le64(&mut v, 0); // ullAvailExtendedVirtual
    v
}

/// 一条 v2 关系记录:`Relationship@0 Size@4`,负载由 `fill` 在偏移 8 起写。
fn record(relation: u32, size: usize, fill: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut body = Vec::new();
    fill(&mut body);
    assert!(body.len() + 8 <= size, "夹具负载超出记录长");
    let mut v = Vec::with_capacity(size);
    le32(&mut v, relation);
    le32(&mut v, size as u32);
    v.extend_from_slice(&body);
    v.resize(size, 0);
    v
}

/// `PROCESSOR_CORE_RELATIONSHIP`(记录长 48):`Flags@8 EfficiencyClass@9 …
/// GroupCount@30 Mask@32`(偏移表见 `sysinfo.rs` 模块头,本机原始字节 dump 对过)。
fn core_record(efficiency_class: u8, mask: u64) -> Vec<u8> {
    record(0, 48, |b| {
        b.push(1); // Flags = L2_ONLY? 本机实测 1(P 核那批)
        b.push(efficiency_class);
        b.resize(30 - 8, 0); // 填到记录内偏移 30
        b.extend_from_slice(&1u16.to_le_bytes()); // GroupCount
        b.extend_from_slice(&mask.to_le_bytes()); // GroupMask.Mask
    })
}

fn package_record(mask: u64) -> Vec<u8> {
    record(3, 48, |b| {
        b.resize(30 - 8, 0);
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&mask.to_le_bytes());
    })
}

fn numa_record(mask: u64) -> Vec<u8> {
    record(1, 48, |b| {
        le32(b, 0); // NodeNumber@8
        b.resize(30 - 8, 0); // 填到记录内偏移 30
        b.extend_from_slice(&1u16.to_le_bytes()); // GroupCount
        b.extend_from_slice(&mask.to_le_bytes()); // GroupMask.Mask
    })
}

fn cache_record(
    level: u8,
    associativity: u8,
    line_size: u16,
    size: u32,
    kind: u32,
    mask: u64,
) -> Vec<u8> {
    record(2, 56, |b| {
        b.push(level);
        b.push(associativity);
        b.extend_from_slice(&line_size.to_le_bytes());
        le32(b, size);
        le32(b, kind);
        b.resize(38 - 8, 0);
        b.extend_from_slice(&1u16.to_le_bytes()); // GroupCount
        b.extend_from_slice(&mask.to_le_bytes()); // GroupMask.Mask
    })
}

fn group_record() -> Vec<u8> {
    record(4, 80, |_b| {})
}

// ---------------------------------------------------------------------------
// 内存(④`memory_status` 的解析层)
// ---------------------------------------------------------------------------

#[test]
fn memory_status_parses_the_real_reply() {
    let m = parse_memory_status(&memory_status_bytes()).expect("金标准回包必须解得开");
    assert_eq!(
        m,
        MemoryStatus {
            load_percent: 52,
            total_phys: 51_284_197_376,
            avail_phys: 24_576_110_592,
            total_page_file: 59_935_997_952,
            avail_page_file: 21_320_130_560,
            total_virtual: 140_737_488_224_768,
            avail_virtual: 140_737_387_784_192,
        }
    );
    // 已提交 = TotalPageFile - AvailPageFile(hanxi collect_windows.go:228 同式)
    assert_eq!(m.committed(), 38_615_867_392);
    assert_eq!(m.used_phys(), 51_284_197_376 - 24_576_110_592);
}

#[test]
fn memory_status_zero_is_a_reading_not_an_absence() {
    // 全零但 dwLength 合法:可用 0 / 占用 100 那一类**结论**必须解得出来。
    let mut bytes = vec![0u8; MEMORYSTATUSEX_BYTES];
    bytes[0..4].copy_from_slice(&64u32.to_le_bytes());
    bytes[4..8].copy_from_slice(&100u32.to_le_bytes());
    let m = parse_memory_status(&bytes).expect("零读数不是错误");
    assert_eq!((m.load_percent, m.avail_phys, m.total_phys), (100, 0, 0));
    assert_eq!(m.committed(), 0);
    assert_eq!(m.used_phys(), 0);
}

#[test]
fn memory_status_rejects_short_and_wrong_length_replies() {
    // 短一档:不猜半个结构。
    let err = parse_memory_status(&memory_status_bytes()[..40]).unwrap_err();
    assert!(
        format!("{err}").contains("不足结构"),
        "要说清缓冲不够:{err}"
    );
    // dwLength 不是 64:API 没按约定回填,是采集件坏了。
    let mut bytes = memory_status_bytes();
    bytes[0..4].copy_from_slice(&44u32.to_le_bytes());
    let err = parse_memory_status(&bytes).unwrap_err();
    assert!(format!("{err}").contains("dwLength = 44"), "要带原值:{err}");
    // 空缓冲同样出声(不是"内存为 0")。
    assert!(parse_memory_status(&[]).is_err());
}

#[test]
fn committed_saturates_instead_of_wrapping() {
    // 回包自相矛盾(avail > total)时差值饱和到 0,绝不绕回成天文数字(谎报那一族)。
    let m = MemoryStatus {
        load_percent: 0,
        total_phys: 1,
        avail_phys: 1,
        total_page_file: 10,
        avail_page_file: 42,
        total_virtual: 0,
        avail_virtual: 0,
    };
    assert_eq!(m.committed(), 0);
}

// ---------------------------------------------------------------------------
// 开机时长(⑤`uptime_seconds` 的纯档)
// ---------------------------------------------------------------------------

#[test]
fn tick_conversion_floors_not_rounds() {
    assert_eq!(ticks_to_seconds(0), 0);
    assert_eq!(ticks_to_seconds(999), 0);
    assert_eq!(ticks_to_seconds(1_000), 1);
    assert_eq!(ticks_to_seconds(1_999), 1);
    // 本机实测 1_171_148_343 ms → 1_171_148 s = 13天13小时19分钟(hanxi formatUptime 同档)
    assert_eq!(ticks_to_seconds(1_171_148_343), 1_171_148);
    assert_eq!(ticks_to_seconds(u64::MAX), u64::MAX / 1000);
}

// ---------------------------------------------------------------------------
// 拓扑(⑥`cpu_topology` 的解析层)
// ---------------------------------------------------------------------------

/// 本机拓扑的手搓等价件:10 核(6 个 P 掩码两位 + 4 个 E 掩码一位)= 逻辑 16、插槽 1、
/// NUMA 1、组 1、缓存 3 条、外加一条未知关系(8)——`cores/logical` 必须与本机 v2 回包同值。
#[test]
fn topology_counts_cores_logical_and_known_relations() {
    let mut buf = Vec::new();
    buf.extend_from_slice(&package_record(0xFFFF));
    for i in 0..6u32 {
        buf.extend_from_slice(&core_record(1, 3 << (i * 2))); // P 核:每核两位
    }
    for i in 0..4u32 {
        buf.extend_from_slice(&core_record(2, 1 << (12 + i))); // E 核:每核一位
    }
    buf.extend_from_slice(&numa_record(0xFFFF));
    buf.extend_from_slice(&cache_record(1, 12, 64, 49_152, 2, 0x3));
    buf.extend_from_slice(&cache_record(1, 8, 64, 32_768, 1, 0x3));
    buf.extend_from_slice(&cache_record(3, 10, 64, 20_971_520, 0, 0xFFFF));
    buf.extend_from_slice(&group_record());
    buf.extend_from_slice(&record(8, 24, |_b| {})); // 未知关系:只进计数表

    let t = parse_topology(&buf).expect("这套夹具就是本机回包的形状");
    assert_eq!(
        t.records, 17,
        "1 封装 + 10 核 + 1 NUMA + 3 缓存 + 1 组 + 1 未知关系"
    );
    assert_eq!(t.cores, 10, "物理核 = RelationProcessorCore 条数");
    assert_eq!(t.logical, 16, "逻辑 = Σ popcount(核掩码)");
    assert_eq!(
        t.packages, 1,
        "插槽数走 RelationProcessorPackage,不是子键数"
    );
    assert_eq!(t.numa_nodes, 1);
    assert_eq!(t.groups, 1);
    assert_eq!(t.modules, 0);
    assert_eq!(t.trailing, 0);
    assert_eq!(t.count(Relation::ProcessorCore), 10);
    assert_eq!(t.count(Relation::Cache), 3);
    assert_eq!(t.count(Relation::Unknown(8)), 1, "未知关系也要在场");
    assert_eq!(t.count(Relation::Idle), 0, "没报过的档说 0,不谎报");
    assert_eq!(t.core_records.len(), 10, "核记录逐条留着");
    assert_eq!(t.classes(), vec![(1, 6, 12), (2, 4, 4)]);
    // 条数表按首次出现序,原样交出(供"这台报了哪些关系"那一格)
    let seen: Vec<u32> = t.counts.iter().map(|(r, _)| r.raw()).collect();
    assert_eq!(seen, vec![3, 0, 1, 2, 4, 8]);
    // 缓存明细逐字段对齐(偏移不同记录不同形:缓存的掩码在 @40)
    assert_eq!(t.caches.len(), 3);
    assert_eq!(
        t.caches[0],
        bg_win32::sysinfo::CacheInfo {
            level: 1,
            associativity: 12,
            line_size: 64,
            size: 49_152,
            kind: 2,
            mask: 0x3
        }
    );
    assert_eq!(cache_type_word(t.caches[0].kind), "Data");
    assert_eq!(cache_type_word(t.caches[2].kind), "Unified");
    assert_eq!(cache_type_word(9), "CacheType9", "没学过的码带原码说话");
}

#[test]
fn topology_hybrid_classes_are_kept_separate() {
    // 混合架构:E 核掩码一位、P 核两位,同一个 16 逻辑处理器在两种核上分布不同——
    // 只按条数算"逻辑"会得 10(把 E 核当 2 线程),popcount 才是 16。
    let mut buf = Vec::new();
    for i in 0..6u32 {
        buf.extend_from_slice(&core_record(1, 3 << (i * 2)));
    }
    for i in 0..4u32 {
        buf.extend_from_slice(&core_record(2, 1 << (12 + i)));
    }
    let t = parse_topology(&buf).expect("只有核记录的缓冲也算合法");
    assert_eq!((t.cores, t.logical), (10, 16));
    assert_eq!(
        t.core_records.len(),
        10,
        "每条核记录都要留着(屏上要说'几个什么核')"
    );
    assert_eq!(
        t.classes(),
        vec![(1, 6, 12), (2, 4, 4)],
        "效率级分档:6 核 12 线程 + 4 核 4 线程"
    );
    assert_eq!(t.core_records[0].group_count, 1);
    assert_eq!(t.core_records[0].group, 0);
    assert_eq!(t.core_records[0].mask, 3);
    assert_eq!(popcount64(0), 0);
    assert_eq!(popcount64(0xFFFF), 16);
    assert_eq!(popcount64(u64::MAX), 64);
}

#[test]
fn topology_rejects_self_contradictory_records() {
    // 声称长度 0:会原地打转,必须报错而不是当"到头"。
    let zero = record(0, 48, |b| b.resize(40 - 8, 0));
    let mut bad = zero.clone();
    bad[4..8].copy_from_slice(&0u32.to_le_bytes());
    let err = parse_topology(&bad).unwrap_err();
    assert!(format!("{err}").contains("声称长度 0"), "{err}");

    // 记录越过缓冲末尾:hanxi v1 侧在这里 `break` 丢行,百工侧必须红。
    let mut cut = core_record(1, 3);
    cut.truncate(30);
    let err = parse_topology(&cut).unwrap_err();
    assert!(
        format!("{err}").contains("缓冲只剩"),
        "越界要说清剩多少:{err}"
    );

    // 声称长度不够读完要取的字段(核记录至少 40)
    let err = parse_topology(&record(0, 24, |_b| {})).unwrap_err();
    assert!(format!("{err}").contains("读不完它的字段"), "{err}");

    // 一条记录都没有:不是"这台没核",是采集件坏了
    let err = parse_topology(&[]).unwrap_err();
    assert!(format!("{err}").contains("一条关系记录都没有"), "{err}");
}

#[test]
fn topology_keeps_trailing_bytes_visible() {
    // 尾部垫 6 字节:不报错也不静默,交 `trailing` 说话。
    let mut buf = core_record(1, 3);
    buf.extend_from_slice(&[0u8; 6]);
    let t = parse_topology(&buf).expect("垫尾不影响记录本身");
    assert_eq!((t.records, t.trailing, t.bytes), (1, 6, 54));
}

#[test]
fn relation_codes_round_trip() {
    for raw in 0..=7u32 {
        let r = Relation::from_raw(raw);
        assert_eq!(r.raw(), raw, "已知码族必须原样回得去");
        assert_ne!(r.label_cn(), "", "每档都要有话术");
    }
    let unknown = Relation::from_raw(99);
    assert_eq!(unknown, Relation::Unknown(99));
    assert_eq!(unknown.raw(), 99);
    assert_eq!(unknown.label_cn(), "未知关系");
}

// ---------------------------------------------------------------------------
// 架构(⑦`native_arch` 的两套码族)
// ---------------------------------------------------------------------------

#[test]
fn processor_architecture_family_maps() {
    assert_eq!(arch_from_processor_code(9), Arch::X64); // 本机 GetNativeSystemInfo 实测值
    assert_eq!(arch_from_processor_code(0), Arch::X86);
    assert_eq!(arch_from_processor_code(12), Arch::Arm64);
    assert_eq!(arch_from_processor_code(5), Arch::Arm);
    assert_eq!(arch_from_processor_code(6), Arch::Ia64);
    assert_eq!(arch_from_processor_code(0xFFFF), Arch::Unknown(0xFFFF));
}

#[test]
fn image_machine_family_maps_and_is_not_the_other_one() {
    // ⚠ 这两套码族**不同**:9 在 IMAGE 族里是 R3000,不是 x64。混用就会把系统说错。
    assert_eq!(arch_from_image_machine(0x8664), Arch::X64); // 本机 IsWow64Process2 实测值
    assert_eq!(arch_from_image_machine(0x014C), Arch::X86);
    assert_eq!(arch_from_image_machine(0xAA64), Arch::Arm64);
    assert_eq!(arch_from_image_machine(0x01C0), Arch::Arm);
    assert_eq!(arch_from_image_machine(0xA641), Arch::Arm64Ec);
    assert_eq!(
        arch_from_image_machine(9),
        Arch::Unknown(9),
        "别把 PROCESSOR 族的 9 当 IMAGE 族读"
    );
    assert_eq!(arch_from_processor_code(0x8664), Arch::Unknown(0x8664));
}

#[test]
fn arch_words_say_what_the_screen_needs() {
    assert_eq!(Arch::X64.label(), "x64");
    assert_eq!(Arch::X86.label(), "x86(32 位)");
    assert_eq!(Arch::Arm64.label(), "ARM64");
    assert_eq!(Arch::Unknown(7).label(), "未知架构(0x0007)");
    assert!(Arch::X64.is_64bit() && Arch::Arm64.is_64bit() && Arch::Ia64.is_64bit());
    assert!(!Arch::X86.is_64bit() && !Arch::Arm.is_64bit());
    assert!(!Arch::Unknown(1).is_64bit(), "没学过的码不许冒充 64 位");
}

// ---------------------------------------------------------------------------
// 真机只读实测(原文进 --nocapture 输出,汇报直接抄)
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_machine_readings() {
    let name = computer_name().expect("计算机名读不到就是采集件坏了");
    let mem = memory_status().expect("GlobalMemoryStatusEx 不可能失败到读不出");
    let secs = uptime_seconds().expect("同上");
    let top = bg_win32::sysinfo::cpu_topology().expect("拓扑读不出要红");
    let native = bg_win32::sysinfo::native_arch().expect("架构读不出要红");

    println!("--- 本机实测(bg_win32::sysinfo) ---");
    println!("③ computer_name(GetComputerNameExW/5) = {name:?}");
    println!(
        "④ memory_status = 总 {:>13} B / 可用 {:>13} B / 占用 {}% / 提交 {:>13} B / 上限 {:>13} B",
        mem.total_phys,
        mem.avail_phys,
        mem.load_percent,
        mem.committed(),
        mem.total_page_file
    );
    println!("⑤ uptime: ticks_ms = {} → {secs} s", uptime_ms());
    println!(
        "⑥ cpu_topology: records={} cores={} logical={} packages={} numa={} groups={} modules={} caches={} bytes={} trailing={}",
        top.records,
        top.cores,
        top.logical,
        top.packages,
        top.numa_nodes,
        top.groups,
        top.modules,
        top.caches.len(),
        top.bytes,
        top.trailing
    );
    println!(
        "   关系计数表 = {:?}",
        top.counts
            .iter()
            .map(|(r, n)| (r.raw(), r.label_cn(), *n))
            .collect::<Vec<_>>()
    );
    println!(
        "   核分档(EfficiencyClass→核数/线程数) = {:?}",
        top.classes()
    );
    println!("   首条核记录 = {:?}", top.core_records.first());
    println!(
        "⑦ native_arch = {native:?}(system = {}, via = {})",
        native.system.label(),
        native.via
    );

    // 任何 Windows 机器都成立的形状(机器特有的值只打印,不钉死)
    assert!(!name.is_empty());
    assert!(mem.total_phys > 0, "总内存 0 = 结构没填上");
    assert!(mem.avail_phys <= mem.total_phys, "可用超过总量是假账");
    assert!(mem.load_percent <= 100, "dwMemoryLoad 是百分比");
    assert!(secs > 0, "开机秒数为 0 意味着没跑起来过");
    assert!(top.cores > 0 && top.logical > 0);
    assert!(top.logical >= top.cores, "逻辑处理器不可能少于物理核");
    assert!(top.packages >= 1, "至少一个封装");
    assert_eq!(top.trailing, 0, "本机 v2 缓冲不该有尾巴");
    assert_classes_sum_matches(&top);
    assert!(
        native.system.is_64bit() || native.system == Arch::X86,
        "架构档要认得"
    );
}

/// 真机不变量(任何 Windows 机器都成立):分档求和必须等于汇总。
#[cfg(windows)]
fn assert_classes_sum_matches(top: &bg_win32::sysinfo::Topology) {
    let parts: Vec<(usize, usize)> = top.classes().iter().map(|(_, c, l)| (*c, *l)).collect();
    let cores: usize = parts.iter().map(|(c, _)| c).sum();
    let logical: usize = parts.iter().map(|(_, l)| l).sum();
    assert_eq!(cores, top.cores, "分档核数求和 = cores");
    assert_eq!(logical, top.logical, "分档线程数求和 = logical");
}

#[cfg(not(windows))]
#[test]
fn non_windows_stays_honest() {
    assert!(computer_name().is_err());
    assert!(memory_status().is_err());
    assert!(uptime_seconds().is_err());
    assert_eq!(uptime_ms(), 0, "非 Windows 没有 tick,交 0 是常数不是读数");
}
