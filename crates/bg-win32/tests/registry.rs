//! `bg_win32::registry` 新增三件(①`get_dword` ②`subkeys` + 加件 `get_filetime`)的判据:
//! 解码层吃固定字节样本,真机段只做只读查询(HKLM 读不受"写只允许 HKCU"红线影响)。
//!
//! 真机段的**关键一条**是 `DriverDate` 的类型档:本机实测它是 `REG_SZ`「8-21-2025」,
//! hanxi `collect_windows.go:320-322` 只按整型读 ⇒ 那一格恒空。本口必须把"值在场但类型不合"
//! 与"键没有"、"读坏了"三件事分开交出来。

use bg_win32::registry::{
    decode_dword, decode_filetime, get_dword, get_filetime, subkeys, Found, Hive, Kind,
};

// ---------------------------------------------------------------------------
// 纯解码层
// ---------------------------------------------------------------------------

#[test]
fn kind_table_covers_the_registry_types_we_read() {
    for (raw, want) in [
        (0u32, Kind::None),
        (1, Kind::Sz),
        (2, Kind::ExpandSz),
        (3, Kind::Binary),
        (4, Kind::Dword),
        (7, Kind::MultiSz),
        (11, Kind::Qword),
    ] {
        assert_eq!(Kind::from_raw(raw), want, "类型码 {raw}");
    }
    assert_eq!(
        Kind::from_raw(8),
        Kind::Unknown(8),
        "REG_RESOURCE_LIST 一类要带原码说话"
    );
    assert_eq!(Kind::from_raw(23), Kind::Unknown(23));
    assert_eq!(Kind::Dword.name(), "REG_DWORD");
    assert_eq!(Kind::Sz.name(), "REG_SZ");
    assert_eq!(Kind::Binary.name(), "REG_BINARY");
    assert_eq!(Kind::Unknown(23).name(), "REG_23(未知类型)");
}

#[test]
fn dword_needs_exactly_four_bytes() {
    assert_eq!(decode_dword(&[0xa0, 0x09, 0x00, 0x00]), Some(2464)); // 本机 ~MHz=2496 的同族形制
    assert_eq!(decode_dword(&[0u8; 4]), Some(0), "0 是合法读数");
    assert_eq!(decode_dword(&[]), None, "空值不是 0");
    assert_eq!(decode_dword(&[1, 2, 3]), None, "三个字节不猜");
    assert_eq!(decode_dword(&[1, 2, 3, 4, 5]), None, "五个字节不是 DWORD");
}

#[test]
fn filetime_accepts_binary_and_qword_only() {
    // 本机 2026-12-07 实测:`DriverDateData` = `00 40 90 89 2E 12 DC 01`(小端 8 字节)
    let bytes = [0x00u8, 0x40, 0x90, 0x89, 0x2E, 0x12, 0xDC, 0x01];
    assert_eq!(
        decode_filetime(Kind::Binary, &bytes),
        Some(i64::from_le_bytes(bytes)),
        "REG_BINARY 的 FILETIME 要原样交出"
    );
    assert_eq!(
        decode_filetime(Kind::Qword, &bytes),
        decode_filetime(Kind::Binary, &bytes)
    );
    // 秒级 Unix 时间戳那一档(REG_DWORD 4 字节)**不是** FILETIME:混了就成 1970 年
    assert_eq!(decode_filetime(Kind::Dword, &bytes), None);
    assert_eq!(
        decode_filetime(Kind::Binary, &bytes[..4]),
        None,
        "半个时间不交"
    );
    assert_eq!(decode_filetime(Kind::Sz, &bytes), None);
    assert_eq!(decode_filetime(Kind::Binary, &[]), None);
    // 互证:上面那串字节的值与 hanxi 用的换算常数同阶(1601 起的 100ns 计数)
    let ticks = decode_filetime(Kind::Binary, &bytes).unwrap();
    assert!(
        ticks > 130_000_000_000_000_000,
        "2025 年的 FILETIME 量级不对:{ticks}"
    );
}

#[test]
fn found_separates_the_three_kinds_of_absence() {
    let hit: Found<u32> = Found::Value(7);
    let key_missing: Found<u32> = Found::KeyMissing;
    let value_missing: Found<u32> = Found::ValueMissing;
    let zero: Found<u32> = Found::Value(0);
    let wrong: Found<u32> = Found::WrongType(Kind::Sz);
    // 借用档先说,消耗 self 的 `value()` 放最后
    assert_eq!(hit.wrong_type(), None);
    assert!(key_missing.missing() && value_missing.missing());
    assert!(!zero.missing(), "读到 0 不是缺席");
    assert!(!wrong.missing(), "类型不合也不是缺席,是第三种事实");
    assert_eq!(wrong.wrong_type(), Some(Kind::Sz));
    assert_eq!(zero.wrong_type(), None);
    assert_eq!(hit.value(), Some(7));
    assert_eq!(key_missing.value(), None);
}

#[test]
fn empty_and_nul_paths_are_refused_before_the_api() {
    // 与 get_string/set_string 同一红线:空串与内嵌 NUL 不交给 PCWSTR(会被静默截断)
    assert!(get_dword(Hive::Hklm, "", "~MHz").is_err());
    assert!(get_dword(Hive::Hklm, "A", "").is_err());
    assert!(get_filetime(Hive::Hklm, "A\0B", "v").is_err());
    assert!(subkeys(Hive::Hkcu, "").is_err());
    assert!(subkeys(Hive::Hkcu, "\0").is_err());
}

#[test]
fn hklm_stays_read_only() {
    // 红线 1:这一族新口只开 KEY_QUERY_VALUE / KEY_ENUMERATE_SUB_KEYS,写面仍只认 HKCU。
    assert!(!Hive::Hklm.writable(), "HKLM 的写权限不许被新件放宽");
    assert!(Hive::Hkcu.writable());
}

// ---------------------------------------------------------------------------
// 真机只读实测(HKLM 查询,零写入)
// ---------------------------------------------------------------------------

const CPU0: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
const CPU: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor";
const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const DISPLAY_CLASS: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
/// 主板子键:本机 2026-12-06/07 两次直查都**不存在**(TrackAudit 也记了同一条),
/// 但别的机器上存在 ⇒ 这里只断言"三档各是什么",不钉这台的特有形状。
const BASEBOARD: &str = r"HARDWARE\DESCRIPTION\System\BaseBoard";

#[cfg(windows)]
#[test]
fn real_machine_reads_and_the_driver_date_type_fact() {
    println!("--- 本机实测(bg_win32::registry) ---");

    let mhz = get_dword(Hive::Hklm, CPU0, "~MHz").expect("~MHz 查询不该失败");
    println!("① {CPU0}\\~MHz = {mhz:?}");
    let install = get_dword(Hive::Hklm, CURRENT_VERSION, "InstallDate").expect("InstallDate 查询");
    println!("① {CURRENT_VERSION}\\InstallDate = {install:?}");

    // 主会话实测的形态:这台是 DWORD,别的机器理论上可以是别的档 ⇒ 只断言"不是 Err"
    assert!(
        !mhz.missing(),
        "~MHz 缺席意味着采集面坏了(这台跑着 x64 Windows)"
    );
    match install {
        Found::Value(ts) => assert!(ts > 1_000_000_000, "InstallDate 应当是秒级: {ts}"),
        other => println!("   InstallDate 这一档不是 DWORD:{other:?}(如实说话,不折成 0)"),
    }

    let driver_date =
        get_dword(Hive::Hklm, DISPLAY_CLASS, "DriverDate").unwrap_or(Found::KeyMissing);
    println!("① {DISPLAY_CLASS}\\DriverDate(直接问 DWORD)= {driver_date:?}");

    let subs = subkeys(Hive::Hklm, CPU).expect("CentralProcessor 枚举不该失败");
    let names = subs.expect("这台一定有 CentralProcessor 键");
    println!("② {CPU} 子键数 = {} : {names:?}", names.len());
    assert!(names.iter().any(|n| n == "0"), "至少要有实例 0");
    // 与拓扑的逻辑数对照只是**观察**,不是判据:子键数 ≠ 插槽数(hanxi 把字段名叫 Sockets 是误名)
    let top = bg_win32::sysinfo::cpu_topology().expect("同一台机器的拓扑");
    println!(
        "   对照:子键数 {} vs 逻辑处理器 {} vs 插槽数 {} ⇒ 子键数是逻辑处理器数,不是插槽数",
        names.len(),
        top.logical,
        top.packages
    );

    let class = subkeys(Hive::Hklm, DISPLAY_CLASS).expect("显示设备类键枚举不该失败");
    match class {
        Some(list) => {
            let instances: Vec<&String> = list
                .iter()
                .filter(|n| n.len() == 4 && n.starts_with('0'))
                .collect();
            println!("② {DISPLAY_CLASS} 全部子键 = {list:?}");
            println!("   实例键(4 位 0 前缀)= {instances:?}");
            if let Some(first) = instances.first() {
                let sub = format!("{DISPLAY_CLASS}\\{first}");
                let desc = bg_win32::registry::get_string(Hive::Hklm, &sub, "DriverDesc")
                    .expect("DriverDesc 查询不该失败");
                let date_dword =
                    get_dword(Hive::Hklm, &sub, "DriverDate").expect("DriverDate 查询");
                let date_binary =
                    get_filetime(Hive::Hklm, &sub, "DriverDateData").expect("DriverDateData 查询");
                println!("   实例 {first}: DriverDesc = {desc:?}");
                println!("   实例 {first}: DriverDate(整型档)= {date_dword:?}");
                println!("   实例 {first}: DriverDateData(FILETIME 档)= {date_binary:?}");
                // 本机实测:DriverDate 是 REG_SZ ⇒ 整型档必须是 WrongType(Sz),不是 missing、不是 Err。
                // 别的机器上可能是真 DWORD ⇒ 两档都合法,但不能既没读到也没说清。
                assert!(
                    matches!(date_dword, Found::WrongType(_) | Found::Value(_)),
                    "DriverDate 要么给值要么给类型,不许缺席:{date_dword:?}"
                );
                assert!(
                    !matches!(date_dword, Found::KeyMissing | Found::ValueMissing),
                    "实例键里 DriverDate 在场(整型读不到也只当类型不合):{date_dword:?}"
                );
                match date_binary {
                    Found::Value(t) => println!(
                        "   换算前的 100ns 计数 = {t}(日期换算走 facts::driver_date_from_filetime)"
                    ),
                    other => println!("   DriverDateData 不在场或形状不合:{other:?}"),
                }
            }
        }
        None => println!("   这台没有显示设备类键(如实:KeyMissing,不是实现失败)"),
    }

    let baseboard = subkeys(Hive::Hklm, BASEBOARD).expect("枚举口本身不该失败");
    println!(
        "② {BASEBOARD} = {:?}",
        match &baseboard {
            Some(list) => format!("存在,{} 个子键:{list:?}", list.len()),
            None => "本机没有这个键(KeyMissing,hanxi 的型号回落链在这台走不通)".to_string(),
        }
    );

    let missing_value =
        get_dword(Hive::Hklm, CPU0, "ThisValueDoesNotExist12345").expect("查询本身不该失败");
    println!("   不存在的值名 = {missing_value:?}");
    assert_eq!(
        missing_value,
        Found::ValueMissing,
        "值不在 ≠ 键不在 ≠ 读坏了"
    );
    let missing_key = get_dword(
        Hive::Hklm,
        r"HARDWARE\DESCRIPTION\System\NoSuchKey12345",
        "v",
    )
    .expect("查询本身不该失败");
    println!("   不存在的键 = {missing_key:?}");
    assert_eq!(missing_key, Found::KeyMissing);
    assert!(
        subkeys(Hive::Hklm, r"HARDWARE\DESCRIPTION\System\NoSuchKey12345")
            .unwrap()
            .is_none()
    );
}

#[cfg(not(windows))]
#[test]
fn non_windows_reports_not_wired() {
    assert!(get_dword(Hive::Hklm, CPU0, "~MHz").is_err());
    assert!(get_filetime(Hive::Hklm, CPU0, "~MHz").is_err());
    assert!(subkeys(Hive::Hklm, CPU).is_err());
}
