//! `bg_win32::volume::enumerate`(任务书十件之 ⑨)的判据:纯档吃固定掩码/字节,
//! 真机段只读(`GetLogicalDrives` / `GetDriveTypeW` / `GetVolumeInformationW`,
//! 容量复用现成件 [`bg_win32::volume::space`])。
//!
//! 这一族要守的口径与 `space` 同一条:**读不到一律出声**,不许折成"没卷标"或"0 字节"。

use bg_win32::volume::{
    drive_letters, trim_nul, Probe, Reason, Volume, DRIVE_CDROM, DRIVE_FIXED, DRIVE_NO_ROOT_DIR,
    DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE, DRIVE_UNKNOWN,
};

// ---------------------------------------------------------------------------
// 纯函数层
// ---------------------------------------------------------------------------

#[test]
fn drive_mask_becomes_letters_in_ascii_order() {
    assert_eq!(
        drive_letters(0),
        Vec::<char>::new(),
        "掩码 0 是读数,不是失败"
    );
    assert_eq!(drive_letters(1), vec!['A']);
    assert_eq!(drive_letters(0x1C), vec!['C', 'D', 'E'], "本机实测掩码");
    assert_eq!(
        drive_letters(0x0000_0800),
        vec!['L'],
        "bit11 = 第 12 个字母"
    );
    assert_eq!(
        drive_letters(0x0200_0000),
        vec!['Z'],
        "bit25 = Z(掩码只有 26 位有意义)"
    );
    assert_eq!(
        drive_letters(0xFC00_0000),
        Vec::<char>::new(),
        "bit26 以上的位不算盘符"
    );
    let all = drive_letters(0xFFFF_FFFF);
    assert_eq!(
        all.len(),
        26,
        "bit26 以上的位不算盘符(掩码只有 26 位有意义)"
    );
    assert_eq!(all.first(), Some(&'A'));
    assert_eq!(all.last(), Some(&'Z'));
    // 低位先出:0x5 = A + C
    assert_eq!(drive_letters(0x5), vec!['A', 'C']);
}

#[test]
fn drive_type_constants_match_winbase() {
    // 只钉**数值**(词表单源在方言层 `facts::drive_type_label`,本层不抄第二张表)
    assert_eq!(DRIVE_UNKNOWN, 0);
    assert_eq!(DRIVE_NO_ROOT_DIR, 1);
    assert_eq!(DRIVE_REMOVABLE, 2);
    assert_eq!(DRIVE_FIXED, 3);
    assert_eq!(DRIVE_REMOTE, 4);
    assert_eq!(DRIVE_CDROM, 5);
    assert_eq!(DRIVE_RAMDISK, 6);
}

#[test]
fn trim_nul_cuts_at_the_first_zero_unit() {
    let wide = "NTFS"
        .encode_utf16()
        .chain([0u16, 0x41, 0x42])
        .collect::<Vec<u16>>();
    assert_eq!(trim_nul(wide), "NTFS", "尾部零与零后的垃圾都不进文本");
    assert_eq!(trim_nul("存储".encode_utf16().collect()), "存储");
    assert_eq!(trim_nul(vec![0u16]), "");
    assert_eq!(trim_nul(Vec::new()), "");
    assert_eq!(trim_nul(vec![0x0041, 0x0042]), "AB");
}

#[test]
fn probe_keeps_value_and_failure_apart() {
    let ready: Probe<u64> = Probe::Ready(0);
    assert_eq!(ready.clone().ready(), Some(0), "0 是值,不是缺席");
    assert_eq!(ready.failure(), None);
    assert_eq!(ready.reason(), None);

    let denied: Probe<u64> = Probe::Failed {
        api: "GetVolumeInformationW",
        code: 5,
    };
    assert_eq!(denied.clone().ready(), None);
    assert_eq!(denied.failure(), Some((5, "GetVolumeInformationW")));
    assert_eq!(denied.reason(), Some(Reason::Denied));

    // 分类走 volume.rs 现成的 classify(同一张表,不另立第二份口径)
    let net: Probe<u64> = Probe::Failed {
        api: "GetVolumeInformationW",
        code: 53,
    };
    assert_eq!(net.reason(), Some(Reason::NetworkUnavailable));
    let path: Probe<u64> = Probe::Failed {
        api: "GetDiskFreeSpaceExW",
        code: 3,
    };
    assert_eq!(path.reason(), Some(Reason::PathNotFound));
    let other: Probe<u64> = Probe::Failed {
        api: "GetVolumeInformationW",
        code: 21,
    };
    assert_eq!(other.reason(), Some(Reason::Other(21)));
    // HRESULT 形制也要归到同一档(折叠规则见 lib.rs)
    let wrapped: Probe<u64> = Probe::Failed {
        api: "GetVolumeInformationW",
        code: 0x8007_0005,
    };
    assert_eq!(wrapped.reason(), Some(Reason::Denied));
}

// ---------------------------------------------------------------------------
// 真机只读实测
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_machine_volumes_report_type_label_and_capacity() {
    let mask = bg_win32::volume::logical_drives().expect("GetLogicalDrives 读本机掩码");
    let list: Vec<Volume> = bg_win32::volume::enumerate().expect("卷清单枚举不该失败");
    println!("--- 本机实测(bg_win32::volume::enumerate)---");
    println!(
        "⑨ 掩码 = {mask:#010x} → 盘符 {:?}",
        list.iter().map(|v| v.letter).collect::<String>()
    );
    for v in &list {
        let kind = v.drive_type;
        match &v.identity {
            Probe::Ready(i) => println!(
                "   {letter}: type={kind} label={:?} fs={:?} serial={:#010x} comp={} flags={:#010x}",
                i.label,
                i.file_system,
                i.serial_number,
                i.component_max,
                i.flags,
                letter = v.letter
            ),
            Probe::Failed { api, code } => println!(
                "   {letter}: type={kind} 身份读不到:{api} code={code} 分类={:?}",
                v.identity.reason(),
                letter = v.letter
            ),
        }
        match &v.space {
            Probe::Ready(s) => println!(
                "      容量 total={} free={} total_free={}",
                s.total_bytes, s.free_bytes, s.total_free_bytes
            ),
            Probe::Failed { api, code } => println!("      容量读不到:{api} code={code}"),
        }
    }

    assert!(
        !list.is_empty(),
        "一台跑着的 Windows 不可能一个逻辑卷都没有"
    );
    for v in &list {
        assert_eq!(
            v.root,
            format!("{}:\\", v.letter),
            "根路径要带尾斜杠(API 口径)"
        );
        assert!(v.letter.is_ascii_uppercase());
        // GetDriveTypeW 无失败档:交的就是原码
        assert!(
            v.drive_type <= DRIVE_RAMDISK,
            "GetDriveTypeW 只报 0..6:{}",
            v.drive_type
        );
        // 身份失败与"没卷标"必须分得开:Ready 的 label 可以为空(本机 C: 就是空卷标)
        if let Probe::Ready(i) = &v.identity {
            assert!(
                !i.file_system.is_empty() || i.label.is_empty(),
                "文件系统名为空时如实说话:{i:?}"
            );
        }
    }
    // 系统盘一定在场且是固定盘、容量读得到(与现成件 space() 同一条码路互证)
    let c = list.iter().find(|v| v.letter == 'C').expect("C: 必在场");
    assert_eq!(c.drive_type, 3, "C: 是固定盘");
    let space = c.space.clone().ready().expect("C: 的容量必须读得到");
    assert!(space.total_bytes > 0 && space.free_bytes <= space.total_bytes);
    let direct = bg_win32::volume::space(std::path::Path::new("C:\\")).expect("现成件同口径");
    assert_eq!(
        direct.total_bytes, space.total_bytes,
        "容量那一格复用 space(),两口必须同数"
    );
    // 段级"未发现逻辑卷"的判定归方言层:这里只保证掩码有盘符时清单不空
    assert_eq!(list.len(), drive_letters(mask).len());
}

#[cfg(not(windows))]
#[test]
fn non_windows_reports_not_wired() {
    assert!(bg_win32::volume::logical_drives().is_err());
    assert!(bg_win32::volume::enumerate().is_err());
    assert_eq!(bg_win32::volume::drive_type("C:\\"), 0);
}
