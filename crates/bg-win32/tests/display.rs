//! `bg_win32::display::monitors`(任务书十件之 ⑧)的判据:解码层吃固定字节样本,
//! 真机段只读枚举(`EnumDisplayDevicesW` + `EnumDisplaySettingsW` + `GetSystemMetrics`)。
//!
//! 两条**实测分歧**各钉一条判据:
//! 1. 主屏位是 `0x4`(`DISPLAY_DEVICE_PRIMARY_DEVICE`),hanxi `collect_windows.go:34-35` 用的
//!    `0x2` 其实是 `DISPLAY_DEVICE_MULTI_DRIVER` ⇒ 它的 `primary` 在本机(`StateFlags=0x5`)恒假;
//! 2. `DEVMODEW` 的显示字段真偏移在 `@168/@172/@176/@180/@184`,hanxi 那份声明把它们放在
//!    `@80/@84/@88/@92/@96`(落在 `dmInput/dmPosition` 区)⇒ 它那一屏分辨率恒 0。

use bg_win32::display::{
    decode_devmode, decode_display_device, is_active, is_primary, monitors, state_flag_words,
    utf16_field, CurrentMode, DisplayError, Mode, DEVMODE_BYTES, DISPLAY_DEVICE_ACTIVE,
    DISPLAY_DEVICE_BYTES, DISPLAY_DEVICE_MODESPRUNED, DISPLAY_DEVICE_MULTI_DRIVER,
    DISPLAY_DEVICE_PRIMARY_DEVICE, DISPLAY_DEVICE_REMOTE,
};

// ---------------------------------------------------------------------------
// 夹具:按 wingdi.h 偏移手搓记录
// ---------------------------------------------------------------------------

fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_wide(buf: &mut [u8], off: usize, text: &str) {
    for (i, unit) in text.encode_utf16().enumerate() {
        put_u16(buf, off + i * 2, unit);
    }
}

/// 一条 `DISPLAY_DEVICEW`(840 字节,本机实测形制)。
fn device_bytes(name: &str, serial: &str, flags: u32, id: &str, key: &str) -> Vec<u8> {
    let mut b = vec![0u8; DISPLAY_DEVICE_BYTES];
    put_u32(&mut b, 0, DISPLAY_DEVICE_BYTES as u32);
    put_wide(&mut b, 4, name);
    put_wide(&mut b, 68, serial);
    put_u32(&mut b, 324, flags);
    put_wide(&mut b, 328, id);
    put_wide(&mut b, 584, key);
    b
}

/// 一条 `DEVMODEW`(220 字节):本机实测 `dmSize=188`、1920×1080、32 位、59Hz、logpixels 120。
#[allow(clippy::too_many_arguments)] // 判据参数直白成列,不藏进上下文结构(fetch.rs/bootstrap.rs 同规矩)
fn devmode_bytes(
    dm_size: u16,
    extra: u16,
    log_pixels: u16,
    bits: u32,
    w: u32,
    h: u32,
    flags: u32,
    freq: u32,
) -> Vec<u8> {
    let mut b = vec![0u8; DEVMODE_BYTES];
    put_wide(&mut b, 0, "\\\\.\\DISPLAY1");
    put_u16(&mut b, 64, 1025); // dmSpecVersion(本机实测 1025)
    put_u16(&mut b, 66, 1025); // dmDriverVersion
    put_u16(&mut b, 68, dm_size);
    put_u16(&mut b, 70, extra);
    put_u32(&mut b, 72, 0x207c_00a0); // dmFields(本机实测)
    put_u16(&mut b, 166, log_pixels);
    put_u32(&mut b, 168, bits);
    put_u32(&mut b, 172, w);
    put_u32(&mut b, 176, h);
    put_u32(&mut b, 180, flags);
    put_u32(&mut b, 184, freq);
    b
}

// ---------------------------------------------------------------------------
// 设备记录解码
// ---------------------------------------------------------------------------

#[test]
fn device_record_decodes_at_wingdi_offsets() {
    let b = device_bytes(
        "\\\\.\\DISPLAY1",
        "NVIDIA Quadro P400",
        0x5,
        r"PCI\VEN_10DE&DEV_1CB3&SUBSYS_11BE103C&REV_A1",
        r"\Registry\Machine\System\CurrentControlSet\Control\Video\{80BB230C}\0000",
    );
    let d = decode_display_device(&b).expect("840 字节记录解得开");
    assert_eq!(d.device_name, "\\\\.\\DISPLAY1");
    assert_eq!(d.device_string, "NVIDIA Quadro P400");
    assert_eq!(d.state_flags, 0x5);
    assert!(d.active() && d.primary());
    assert_eq!(d.device_id, r"PCI\VEN_10DE&DEV_1CB3&SUBSYS_11BE103C&REV_A1");
    assert_eq!(
        d.device_key,
        r"\Registry\Machine\System\CurrentControlSet\Control\Video\{80BB230C}\0000"
    );
}

#[test]
fn device_record_rejects_short_buffer() {
    let b = device_bytes(
        "\\\\.\\DISPLAY9",
        "Todesk Virtual Display Adapter",
        0,
        "Root\\tdIdd",
        "k",
    );
    let err = decode_display_device(&b[..500]).unwrap_err();
    assert!(
        matches!(err, DisplayError::Malformed(_)),
        "不足 840 字节要说清:{err}"
    );
    assert!(format!("{err}").contains("DISPLAY_DEVICEW"), "{err}");
}

#[test]
fn utf16_field_stops_at_nul() {
    let b = device_bytes("\\\\.\\DISPLAY1", "NVIDIA Quadro P400", 0, "id", "key");
    // DeviceName 区是 4..68:名字后面全是零,不能被零后的垃圾污染
    assert_eq!(utf16_field(&b, 4, 68), "\\\\.\\DISPLAY1");
    assert_eq!(utf16_field(&b, 68, 324), "NVIDIA Quadro P400");
    // 全区零 → 空串(那一格"这台没填",不是失败)
    assert_eq!(utf16_field(&b, 700, 720), "");
    // to 越界不 panic,截到缓冲末尾
    assert_eq!(
        utf16_field(&b, 4, DISPLAY_DEVICE_BYTES + 100),
        "\\\\.\\DISPLAY1"
    );
    assert_eq!(utf16_field(&[], 0, 8), "");
}

// ---------------------------------------------------------------------------
// 状态位:hanxi 用错位的那一档
// ---------------------------------------------------------------------------

#[test]
fn primary_bit_is_4_not_2() {
    assert_eq!(DISPLAY_DEVICE_ACTIVE, 1);
    assert_eq!(DISPLAY_DEVICE_MULTI_DRIVER, 2);
    assert_eq!(DISPLAY_DEVICE_PRIMARY_DEVICE, 4);
    // 本机实测活动设备 StateFlags = 0x5
    assert!(is_active(0x5) && is_primary(0x5));
    // 拿 0x2 当主屏位的读法(hanxi)会说"没有主屏"——这条判据钉住我们不走那一手
    assert!(!is_primary(DISPLAY_DEVICE_MULTI_DRIVER));
    assert!(!is_active(DISPLAY_DEVICE_MULTI_DRIVER));
    assert!(!is_active(0) && !is_primary(0));
    assert_eq!(state_flag_words(0x5), vec!["已接桌面", "主屏"]);
    assert_eq!(state_flag_words(0), Vec::<&str>::new(), "零位不说任何话");
    assert_eq!(state_flag_words(0x2), vec!["多驱动"]);
    assert_eq!(state_flag_words(0x8), vec!["镜像驱动"]);
    // 本机实测 \Display2/3 的 flags:只有"模式受限"可说,不许被读成"坏屏"
    assert_eq!(state_flag_words(0x0800_0000), vec!["模式受限"]);
    assert_eq!(state_flag_words(0x0400_0000), vec!["远程会话"]);
    assert_eq!(state_flag_words(0x0800_0001), vec!["已接桌面", "模式受限"]);
    assert_eq!(DISPLAY_DEVICE_MODESPRUNED, 0x0800_0000);
    assert_eq!(DISPLAY_DEVICE_REMOTE, 0x0400_0000);
}

// ---------------------------------------------------------------------------
// 当前模式解码
// ---------------------------------------------------------------------------

#[test]
fn devmode_display_fields_are_at_the_measured_offsets() {
    let b = devmode_bytes(188, 0, 120, 32, 1920, 1080, 0, 59);
    let m = decode_devmode(&b).expect("220 字节记录解得开");
    assert_eq!(
        m,
        CurrentMode {
            dm_size: 188,
            dm_driver_extra: 0,
            fields: 0x207c_00a0,
            log_pixels: 120,
            color_bits: 32,
            width: 1920,
            height: 1080,
            display_flags: 0,
            refresh_hz: 59,
        }
    );
    // hanxi 那批偏移(@80/@84/@88/@96)在这份记录上读到的是零——它那一屏因此恒空
    assert_eq!(u32_at(&b, 84), 0);
    assert_eq!(u32_at(&b, 88), 0);
    assert_eq!(u32_at(&b, 96), 0);
}

fn u32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[test]
fn devmode_needs_through_display_frequency() {
    let b = devmode_bytes(188, 0, 120, 32, 1920, 1080, 0, 59);
    // 只给到 dmFormName 之前:交不到刷新率就是交不到,不许拿 0 当"60Hz"
    let err = decode_devmode(&b[..184]).unwrap_err();
    assert!(format!("{err}").contains("dmDisplayFrequency"), "{err}");
    assert!(decode_devmode(&[]).is_err());
    assert!(decode_devmode(&b).is_ok());
}

#[test]
fn mode_tiers_are_three_different_facts() {
    let cur = Mode::Current(CurrentMode {
        dm_size: 188,
        dm_driver_extra: 0,
        fields: 0,
        log_pixels: 0,
        color_bits: 32,
        width: 1920,
        height: 1080,
        display_flags: 0,
        refresh_hz: 59,
    });
    let virt = Mode::Virtual {
        width: 1536,
        height: 864,
    };
    let none = Mode::Unreadable { code: 6 };
    assert_eq!(cur.size(), Some((1920, 1080)));
    assert_eq!(virt.size(), Some((1536, 864)));
    assert_eq!(none.size(), None, "没读到就说没读到,不交 0×0");
    assert!(!cur.is_virtual());
    assert!(virt.is_virtual(), "逻辑像素与物理像素不是一个量,得能分开说");
    assert!(!none.is_virtual());
}

// ---------------------------------------------------------------------------
// 真机只读实测
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_machine_monitors_and_mode_tiers() {
    let all = bg_win32::display::enumerate(false).expect("枚举显示器不该失败");
    let active = monitors().expect("活动设备查询不该失败");
    println!("--- 本机实测(bg_win32::display) ---");
    println!("⑧ 全部适配器 {} 台 / 活动 {} 台", all.len(), active.len());
    for m in &all {
        println!(
            "   {} flags={:#010x} active={} primary={} 模式 = {:?} 串 = {:?}",
            m.device.device_name,
            m.device.state_flags,
            m.active(),
            m.primary(),
            m.mode,
            m.device.device_string
        );
    }
    assert!(!all.is_empty(), "一台跑得起来的机器至少有一个显示适配器");
    for m in &active {
        assert!(m.active(), "monitors() 只该交活动设备");
        if let Mode::Current(mode) = m.mode {
            assert!(
                mode.width > 0 && mode.height > 0,
                "当前模式读了就得有尺寸:{mode:?}"
            );
            assert!(mode.color_bits > 0, "色深读了就得有值:{mode:?}");
        }
    }
    // 活动设备一台都没有(服务会话/RDP 断开那一类)是**合法形状**,段级失败归方言层
    if active.is_empty() {
        println!("   这台当前没有接桌面的显示器(方言层按「未发现活动显示器」处理)");
    }
}

#[cfg(not(windows))]
#[test]
fn non_windows_says_unsupported() {
    assert!(matches!(monitors(), Err(DisplayError::Unsupported)));
    assert!(matches!(
        bg_win32::display::enumerate(true),
        Err(DisplayError::Unsupported)
    ));
}
