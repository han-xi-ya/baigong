//! WM_COPYDATA 单实例信使帧的字节级判据。
//! 取证一手来源:`github.com/ifer47/markeron@master src-tauri/src/single_instance_win.rs`
//! (dwData :52,载荷编码 :296-297,cbData :298-302,接收解析 :438-443);
//! 行号逐条见 `bg-process/src/msghost.rs` 文件头。
//! **期望字节串全部手抄上游编码式,不是从实现里回抄的。**

use bg_process::msghost::{decode_copydata, encode_copydata, Command};

fn encode_si(cwd: &str, argv: &[&str]) -> (usize, String) {
    encode_copydata(&Command::SingleInstance {
        cwd: cwd.to_string(),
        argv: argv.iter().map(|s| s.to_string()).collect(),
    })
    .expect("markeron 单实例帧已按实证接线,不得拒绝")
}

/// 判据①(字节级·ASCII + NUL 结尾):dwData=1542,载荷 = `cwd|argv0…` UTF-8 + 末位 NUL,
/// 逐字对上游 :296-297 `format!("{cwd}|{args}\0")`。
/// 同时钉住 cbData 契约:`payload.as_bytes().len()`(含 NUL)就是上线字节数,无长度前缀。
#[test]
fn si_frame_matches_upstream_bytes() {
    let (dw, payload) = encode_si(
        "C:\\Programs\\MarkerOn",
        &["C:\\Programs\\MarkerOn\\MarkerOn.exe"],
    );
    assert_eq!(dw, 1542, "dwData 判别码 = 上游 :52 的 1542");
    assert_eq!(
        payload.as_bytes(),
        b"C:\\Programs\\MarkerOn|C:\\Programs\\MarkerOn\\MarkerOn.exe\0",
        "帧字节必须逐字等于上游编码式产物('|' 分隔 + 末位 NUL)"
    );
    // cbData = bytes.len(),NUL 计入、无额外前缀:ASCII 场逐字节断言之外,再钉「NUL 只在末位」
    assert_eq!(payload.as_bytes().last(), Some(&0u8));
    assert_eq!(payload.chars().filter(|&c| c == '\0').count(), 1);
}

/// 判据②(字节级·中文 = UTF-8 三字节,不是 UTF-16):
/// 上游 :296-297 走 Rust `String::as_bytes()`(UTF-8),旧注记「UTF-16 载荷」作废。
/// 判据是双向的:手抄的期望字节串钉死 UTF-8 码元;**唯一的 NUL 在末位**
/// 钉死「不是 UTF-16LE」(UTF-16LE 的 ASCII 段每字符后必带 0x00 间隔字节)。
#[test]
fn si_frame_payload_is_utf8_not_utf16() {
    let (dw, payload) = encode_si("C:\\标注", &["C:\\标注\\MarkerOn.exe"]);
    assert_eq!(dw, 1542);
    assert_eq!(
        payload.as_bytes(),
        &[
            0x43, 0x3A, 0x5C, // C:\
            0xE6, 0xA0, 0x87, 0xE6, 0xB3, 0xA8, // 标注(UTF-8 各 3 字节)
            0x7C, // |
            0x43, 0x3A, 0x5C, // C:\
            0xE6, 0xA0, 0x87, 0xE6, 0xB3, 0xA8, // 标注
            0x5C, 0x4D, 0x61, 0x72, 0x6B, 0x65, 0x72, 0x4F, 0x6E, 0x2E, 0x65, 0x78,
            0x65, // \MarkerOn.exe
            0x00, // 末位 NUL(:297 的 `\0`)
        ][..],
        "中文载荷必须是手抄的 UTF-8 字节串"
    );
    let body = &payload.as_bytes()[..payload.len() - 1];
    assert!(
        body.iter().all(|&b| b != 0),
        "体内不得出现 0x00 —— 出现即 UTF-16 载荷,与上游实证相悖"
    );
    assert_eq!(payload.as_bytes().last(), Some(&0u8), "必须含 NUL 结尾");
}

/// 判据③(字节级·emoji/代理对):U+1F58A「🖊」在 UTF-8 是单段 4 字节 F0 9F 96 8A,
/// 在 UTF-16 是代理对 3A DD 8A DE —— 手抄 UTF-8 段钉死编码。
#[test]
fn si_frame_keeps_surrogate_pair_as_four_byte_utf8() {
    let (dw, payload) = encode_si("C:\\🖊", &[]);
    assert_eq!(dw, 1542);
    assert_eq!(
        payload.as_bytes(),
        &[0x43, 0x3A, 0x5C, 0xF0, 0x9F, 0x96, 0x8A, 0x7C, 0x00],
        "🖊 必须编成 F0 9F 96 8A(UTF-8),不是代理对码元"
    );
    assert_eq!(payload.chars().count(), 6); // C、:、\、🖊、|、末位 NUL
}

/// 判据④(空 argv 仍留分隔位):上游 :296 空 join = 空串,载荷恒为 `cwd|` + NUL;
/// 且回环不对称与上游同形 —— `cwd|` 解出 `argv=[""]`(:441-442 的 split 尾段),
/// 真实信使场 argv 恒 ≥1(argv[0] 必在),空表只在测试里出现,不为其改编码式。
#[test]
fn si_frame_keeps_separator_for_empty_argv() {
    let (dw, payload) = encode_si("C:\\x", &[]);
    assert_eq!(dw, 1542);
    assert_eq!(payload.as_bytes(), b"C:\\x|\0");
    assert_eq!(
        decode_copydata(dw, payload.as_bytes()).unwrap(),
        Command::SingleInstance {
            cwd: "C:\\x".into(),
            argv: vec!["".into()],
        },
        "解码须与上游 split('|') 同形(尾段空串保留)"
    );
}

/// 判据⑤(编码-解码回环同值):含 ASCII、中文、emoji 各一。
/// 空 argv **不在**回环表里 —— 上游 `split('|')` 把 `cwd|` 解成 `argv=[""]`(:441-442),
/// 真实信使恒有 argv[0],`argv=[]` 不是线上形状;该不对称已并入判据④钉死。
#[test]
fn si_frame_roundtrip_is_lossless() {
    let cases: Vec<(&str, Vec<&str>)> = vec![
        (
            "C:\\Programs\\MarkerOn",
            vec!["C:\\Programs\\MarkerOn\\MarkerOn.exe"],
        ),
        ("C:\\标注", vec!["C:\\标注\\MarkerOn.exe", "--flag"]),
        ("C:\\🖊", vec!["C:\\🖊\\MarkerOn.exe"]),
        ("", vec!["MarkerOn.exe"]),
    ];
    for (cwd, argv) in cases {
        let cmd = Command::SingleInstance {
            cwd: cwd.to_string(),
            argv: argv.iter().map(|s| s.to_string()).collect(),
        };
        let (dw, payload) = encode_copydata(&cmd).unwrap();
        let back = decode_copydata(dw, payload.as_bytes())
            .unwrap_or_else(|e| panic!("回环解码失败 {cwd:?}: {e}"));
        assert_eq!(back, cmd, "encode→decode 必须还原原命令");
    }
}

/// 判据⑥(非 1542 判别码不认账):镜像上游 :438 的 dwData 全等闸。
#[test]
fn decode_rejects_foreign_dwdata() {
    let err = decode_copydata(1543, b"C:\\x|MarkerOn.exe\0").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("dwData=1543"), "报错要点名实际值:{msg}");
    assert!(msg.contains("1542"), "报错要给出认账的码:{msg}");
}

/// 判据⑦(NUL 与否之「否」档):缺末位 NUL 的帧拒收。
/// 上游 `CStr::from_ptr`(:440)在这种帧上会越过 cbData 找终止符(上游自己的隐患),
/// 百工侧不跟着赌 —— 这条是刻意与上游**不同**的防御位,理由钉在这里。
#[test]
fn decode_requires_nul_terminated_payload() {
    let err = decode_copydata(1542, b"C:\\x|MarkerOn.exe").unwrap_err();
    assert!(err.to_string().contains("NUL"), "报错要说明缺什么:{}", err);
}

/// 判据⑧(镜像上游两处有损语义):
/// - 首个 NUL 之后的一切丢弃(:440 `CStr::from_ptr` 截断);
/// - 坏 UTF-8 字节 → U+FFFD(:440 `to_string_lossy`)。
#[test]
fn decode_mirrors_upstream_lossy_semantics() {
    let cmd = decode_copydata(1542, b"C:\\a|b\xFFc\0tail").unwrap();
    assert_eq!(
        cmd,
        Command::SingleInstance {
            cwd: "C:\\a".into(),
            argv: vec!["b\u{FFFD}c".into()], // NUL 后的 tail 丢弃 + 坏字节 lossy
        }
    );
}

/// 判据⑨(上游同款分隔符缺陷,不偷偷修):argv/cwd 含 `|` 时解码按 `|` 再切分。
/// 编码侧字节与上游逐字一致(不转义),这是上游 :441 `split('|')` 的真实行为;
/// markeron 的回调忽略 argv 内容,故无功能影响 —— 判据只钉「我们与上游同形」。
#[test]
fn pipe_in_fields_splits_like_upstream() {
    let (dw, payload) = encode_si("C:\\a|b", &["x"]);
    assert_eq!(payload.as_bytes(), b"C:\\a|b|x\0");
    let cmd = decode_copydata(dw, payload.as_bytes()).unwrap();
    assert_eq!(
        cmd,
        Command::SingleInstance {
            cwd: "C:\\a".into(),
            argv: vec!["b".into(), "x".into()],
        }
    );
}

/// 判据⑩(扩面红线):除 markeron 实证帧外,任何命令的 WM_COPYDATA 编码仍显式拒绝。
#[test]
fn non_evidenced_commands_still_refuse_encoding() {
    for cmd in [
        Command::Quit,
        Command::Show,
        Command::Raw {
            kind: 1542,
            payload: "sneaky".into(),
        },
    ] {
        let err = encode_copydata(&cmd)
            .err()
            .unwrap_or_else(|| panic!("{cmd:?} 不该有 WM_COPYDATA 实证"));
        assert!(err.to_string().contains("未取证"), "话术要说明缺实证:{err}");
    }
}
