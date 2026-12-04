//! AppPackageChannel 纯本地单测（TASKS-NANAZIP §0 纪律：不起 powershell、
//! 不动系统包、不调 Add-/Get-/Remove-AppxPackage、不激活 AUMID）。
//! 覆盖：脚本字符串构造与硬点、UTF-16LE Base64、JSON 帧编解码与双匹配信任、
//! 参数拒绝面、HResult 分类映射表、身份全等比对、单槽位互斥与取消标志。
//! 运行：`cargo test -p bg-win32 --test apppackage`

#![cfg(windows)] // 通道本体仅 Windows 有意义；纯逻辑用例在 Linux CI 亦可跑，此处随 crate 主流平台收敛

use std::time::Duration;

use bg_win32::apppackage as ap;

// ---------------------------------------------------------------------------
// 测试用 Base64 解码器（不引外部 crate，反向验 src 侧编码器）
// ---------------------------------------------------------------------------

const ALPHA: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits: u32 = 0;
    for c in s.chars() {
        if c == '=' {
            break;
        }
        let v = ALPHA.find(c).expect("非法 base64 字符") as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn utf16le_decode(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    String::from_utf16(&units).expect("非法 UTF-16")
}

// ---------------------------------------------------------------------------
// 脚本构造与硬点
// ---------------------------------------------------------------------------

#[test]
fn base64_vectors_rfc4648() {
    assert_eq!(ap::base64_encode(b""), "");
    assert_eq!(ap::base64_encode(b"f"), "Zg==");
    assert_eq!(ap::base64_encode(b"fo"), "Zm8=");
    assert_eq!(ap::base64_encode(b"foo"), "Zm9v");
    assert_eq!(ap::base64_encode(b"foob"), "Zm9vYg==");
    assert_eq!(ap::base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn encoded_script_is_utf16le_base64_of_script() {
    // `-EncodedCommand` 硬格式：UTF-16LE → 标准 Base64。
    let decoded = b64_decode(ap::encoded_script());
    assert_eq!(decoded.len() % 2, 0, "UTF-16LE 必须双字节对齐");
    assert_eq!(utf16le_decode(&decoded), ap::POWERSHELL_SCRIPT);
    // 脚本以换行开头：LF(0A 00)+'$'(24 00)+'E'(45 00) 的前三字节 0A 00 24
    // 编出 "CgAk"——手工锚定，证明不是 UTF-8 Base64（那是 "CiRFcnJv…" 形态）。
    assert!(ap::encoded_script().starts_with("CgAk"), "UTF-16LE 锚点");
}

#[test]
fn script_hresult_channel_avoids_ps51_overflow() {
    // TROUBLESHOOTING.md:474——必须 ToString('X8')，禁止 [uint32] 转换。
    assert!(ap::POWERSHELL_SCRIPT.contains("$exception.HResult.ToString('X8')"));
    assert!(!ap::POWERSHELL_SCRIPT.contains("[uint32]"));
    assert!(!ap::POWERSHELL_SCRIPT.contains("-band"));
}

#[test]
fn script_hard_gates_present() {
    let s = ap::POWERSHELL_SCRIPT;
    // 协议双匹配信任 + 请求标识非空。
    assert!(s.contains("[int]$request.protocolVersion -ne 1"));
    assert!(s.contains("IsNullOrWhiteSpace([string]$request.requestId)"));
    // -Path 脚本侧第二道验（绝对 + 双扩展名白名单）。
    assert!(s.contains("[IO.Path]::IsPathRooted($path)"));
    assert!(s.contains("@('.msixbundle', '.appxbundle')"));
    // 部署命令与降级开关（apppackage_script.go:139-151 语义）。
    assert!(s.contains("DeferRegistrationWhenPackagesAreInUse = $true"));
    assert!(s.contains("$parameters.ForceUpdateFromAnyVersion = $true"));
    assert!(s.contains("Add-AppxPackage @parameters"));
    // 成功判定唯一可靠信号：装后回查 + 版本 -cne 全等。
    assert!(s.contains("部署完成后未找到目标应用包"));
    assert!(s.contains("$package.Version -cne [string]$request.expectedVersion"));
    // 身份精确匹配用 -ceq（区分大小写）。
    assert!(s.contains(".Name -ceq [string]$identity.name"));
    assert!(s.contains(".PackageFamilyName -ceq [string]$identity.family"));
    assert!(s.contains(".Publisher -ceq [string]$identity.publisher"));
    // 卸载 TOCTOU 闸 + 幂等标志 + 回查。
    assert!(s.contains("$package.PackageFullName -cne [string]$request.packageFullName"));
    assert!(s.contains("Remove-AppxPackage -Package"));
    assert!(s.contains("alreadyUninstalled"));
    assert!(s.contains("卸载完成后目标应用包仍在册"));
    // 降级竞态复查询在 Add-AppxPackage 之前（同一脚本分支，冷启纪律）。
    assert!(s.contains("APP_PACKAGE_DOWNGRADE_BLOCKED"));
    let gate = s.find("高于目标版本").expect("缺部署前降级闸文案");
    let deploy = s.find("Add-AppxPackage @parameters").expect("缺部署调用");
    assert!(gate < deploy, "部署前复查询必须先于部署");
    // 激活注入面与 AUMID 拼接。
    assert!(s.contains("$appId.Contains('!')"));
    assert!(s.contains("$appId.Contains('\\')"));
    assert!(s.contains("shell:AppsFolder\\' + $aumid"));
    assert!(s.contains("identity.family + '!' + $appId"));
}

#[test]
fn script_drops_unused_queryallusers_branch() {
    // 差异记录：hanxi apppackage_script.go:118-122 的 queryallusers 是
    // translucenttb 孤儿闸的可选面，nanazip 不消费（取证 §2），百工不移植。
    assert!(!ap::POWERSHELL_SCRIPT.contains("queryallusers"));
    assert!(!ap::POWERSHELL_SCRIPT.contains("Find-ExactPackageAllUsers"));
    assert!(!ap::POWERSHELL_SCRIPT.contains("-AllUsers"));
}

// ---------------------------------------------------------------------------
// JSON 帧编解码
// ---------------------------------------------------------------------------

#[test]
fn request_frame_wire_shape() {
    let id = ap::Identity::nanazip();
    let frame = ap::RequestFrame {
        protocol_version: ap::PROTOCOL_VERSION,
        request_id: "baigong-1".into(),
        operation: "install",
        identity: &id,
        package_path: Some("C:\\cache\\NanaZip_6.5.1800.0.msixbundle"),
        package_full_name: None,
        expected_version: Some("6.5.1800.0"),
        allow_downgrade: true,
    };
    let json = String::from_utf8(ap::request_json(&frame).unwrap()).unwrap();
    assert!(json.contains("\"protocolVersion\":1"));
    assert!(json.contains("\"requestId\":\"baigong-1\""));
    assert!(json.contains("\"operation\":\"install\""));
    assert!(json.contains("\"appId\":\"NanaZip.Modern\""));
    assert!(json.contains("\"packagePath\":\"C:\\\\cache\\\\NanaZip_6.5.1800.0.msixbundle\""));
    assert!(json.contains("\"expectedVersion\":\"6.5.1800.0\""));
    assert!(json.contains("\"allowDowngrade\":true"));
    assert!(!json.contains("packageFullName"), "None 字段不得上线");

    // query 帧的省略面。
    let q = ap::RequestFrame::new("query", &id);
    let qj = String::from_utf8(ap::request_json(&q).unwrap()).unwrap();
    assert!(!qj.contains("packagePath"));
    assert!(!qj.contains("expectedVersion"));
    assert!(!qj.contains("packageFullName"));
}

const SUCCESS_JSON: &str = r#"{"protocolVersion":1,"requestId":"baigong-7","ok":true,"result":{"package":{"name":"40174MouriNaruto.NanaZip","family":"40174MouriNaruto.NanaZip_gnj4mf6z9tkrc","publisher":"CN=E310A153-74A9-4D81-800B-857A8D58408A","version":"6.5.1800.0","packageFullName":"40174MouriNaruto.NanaZip_6.5.1800.0_x64__gnj4mf6z9tkrc","architecture":"X64","installLocation":"C:\\Program Files\\WindowsApps\\40174MouriNaruto.NanaZip_6.5.1800.0_x64__gnj4mf6z9tkrc","status":"Ok","isFramework":false,"isResourcePackage":false},"alreadyUninstalled":false},"error":null}"#;

#[test]
fn decode_trusts_only_protocol_and_requestid_match() {
    let bytes = SUCCESS_JSON.as_bytes();
    let resp = ap::decode_response(bytes, "baigong-7", false, false, b"", Some(0)).unwrap();
    let pkg = resp.result.unwrap().package.unwrap();
    assert_eq!(pkg.version, "6.5.1800.0");
    assert_eq!(pkg.architecture, "X64");
    assert_eq!(pkg.status, "Ok");
    assert!(!pkg.is_framework);
    assert!(pkg
        .package_full_name
        .starts_with("40174MouriNaruto.NanaZip_6.5.1800.0_x64__"));

    // RequestID 不匹配 → 不信任（防其他输出混入误判成功，hanxi run() 原话）。
    let err = ap::decode_response(bytes, "baigong-8", false, false, b"", Some(0)).unwrap_err();
    assert_eq!(err.code(), "APP_PACKAGE_PROTOCOL_ERROR");
    // 协议版本不匹配 → 同样不信任。
    let wrong_proto = SUCCESS_JSON.replace("\"protocolVersion\":1", "\"protocolVersion\":2");
    let err = ap::decode_response(
        wrong_proto.as_bytes(),
        "baigong-7",
        false,
        false,
        b"",
        Some(0),
    )
    .unwrap_err();
    assert_eq!(err.code(), "APP_PACKAGE_PROTOCOL_ERROR");

    // BOM 前缀容忍（hanxi run() TrimPrefix EF BB BF 等价）。
    let mut with_bom = vec![0xef, 0xbb, 0xbf];
    with_bom.extend_from_slice(bytes);
    assert!(ap::decode_response(&with_bom, "baigong-7", false, false, b"", Some(0)).is_ok());

    // 双匹配优先于取消标志：子进程已完整送达响应才算事实。
    assert!(ap::decode_response(bytes, "baigong-7", true, false, b"", Some(0)).is_ok());
}

#[test]
fn decode_distinguishes_cancel_timeout_and_protocol() {
    // 空 stdout + 取消 → Cancelled(非超时)。
    let err = ap::decode_response(b"", "baigong-9", true, false, b"", Some(-1)).unwrap_err();
    assert!(matches!(
        err,
        ap::AppPackageError::Cancelled { timeout: false, .. }
    ));
    assert!(err.is_retryable());
    // 空 stdout + 超时 → Cancelled(timeout)。
    let err = ap::decode_response(b"", "baigong-9", false, true, b"", Some(-1)).unwrap_err();
    assert!(matches!(
        err,
        ap::AppPackageError::Cancelled { timeout: true, .. }
    ));
    assert!(err.is_retryable());
    // 乱码输出（PS profile 污染等）→ Protocol，明细带 exit/stderr。
    let err = ap::decode_response(
        b"Invoke-Expression : boom",
        "baigong-9",
        false,
        false,
        b"stderr here",
        Some(1),
    )
    .unwrap_err();
    assert_eq!(err.code(), "APP_PACKAGE_PROTOCOL_ERROR");
    let msg = err.to_string();
    assert!(msg.contains("exit=Some(1)"), "{msg}");
    assert!(msg.contains("stderr here"));
}

#[test]
fn decode_maps_script_error_codes() {
    let in_use = r#"{"protocolVersion":1,"requestId":"baigong-3","ok":false,"result":null,"error":{"code":"APP_PACKAGE_IN_USE","message":"目标应用或相关资源正在使用中","detail":"部署失败 0x80073D02","hresult":"0x80073D02","category":"NotSpecified","fullyQualifiedErrorId":"DeploymentFailed,Microsoft.Windows.Appx.PackageManager.Commands.AddAppxPackageCommand","retryable":true}}"#;
    let err = ap::decode_response(in_use.as_bytes(), "baigong-3", false, false, b"", Some(0))
        .unwrap_err();
    match &err {
        ap::AppPackageError::InUse { hresult, .. } => assert_eq!(hresult, "0x80073D02"),
        other => panic!("期望 InUse，得 {other:?}"),
    }
    assert!(err.is_retryable());
    assert_eq!(err.code(), "APP_PACKAGE_IN_USE");

    // 未装 → NotInstalled。
    let not_installed = r#"{"protocolVersion":1,"requestId":"baigong-4","ok":false,"result":null,"error":{"code":"APP_PACKAGE_NOT_INSTALLED","message":"应用包尚未安装","detail":"应用包尚未安装，无法激活","hresult":"0x80131509","category":"ObjectNotFound","fullyQualifiedErrorId":"APP_PACKAGE_NOT_INSTALLED","retryable":false}}"#;
    let err = ap::decode_response(
        not_installed.as_bytes(),
        "baigong-4",
        false,
        false,
        b"",
        Some(0),
    )
    .unwrap_err();
    assert!(matches!(err, ap::AppPackageError::NotInstalled { .. }));
    assert!(!err.is_retryable());

    // 降级闸（百工新增码）。
    let blocked = r#"{"protocolVersion":1,"requestId":"baigong-5","ok":false,"result":null,"error":{"code":"APP_PACKAGE_DOWNGRADE_BLOCKED","message":"目标版本低于已注册版本，降级需显式确认","detail":"当前已注册版本 8.0.0.0 高于目标版本 6.5.1800.0","hresult":"0x80131509","category":"InvalidOperation","fullyQualifiedErrorId":"APP_PACKAGE_DOWNGRADE_BLOCKED","retryable":false}}"#;
    let err = ap::decode_response(blocked.as_bytes(), "baigong-5", false, false, b"", Some(0))
        .unwrap_err();
    assert!(matches!(err, ap::AppPackageError::DowngradeBlocked { .. }));

    // 身份不匹配（TOCTOU）。
    let mismatch = r#"{"protocolVersion":1,"requestId":"baigong-6","ok":false,"result":null,"error":{"code":"APP_PACKAGE_IDENTITY_MISMATCH","message":"待卸载包与当前注册包不匹配","detail":"待卸载包与当前注册包不匹配","hresult":"0x80131509","category":"InvalidOperation","fullyQualifiedErrorId":"APP_PACKAGE_IDENTITY_MISMATCH","retryable":false}}"#;
    let err = ap::decode_response(mismatch.as_bytes(), "baigong-6", false, false, b"", Some(0))
        .unwrap_err();
    assert!(matches!(err, ap::AppPackageError::IdentityMismatch { .. }));

    // 空 error → Protocol（hanxi mapAppPackageError nil 分支）。
    let nil_err =
        r#"{"protocolVersion":1,"requestId":"baigong-7","ok":false,"result":null,"error":null}"#;
    let err = ap::decode_response(nil_err.as_bytes(), "baigong-7", false, false, b"", Some(0))
        .unwrap_err();
    assert_eq!(err.code(), "APP_PACKAGE_PROTOCOL_ERROR");

    // 卸载幂等标志回读。
    let already = r#"{"protocolVersion":1,"requestId":"baigong-8","ok":true,"result":{"package":null,"alreadyUninstalled":true},"error":null}"#;
    let resp =
        ap::decode_response(already.as_bytes(), "baigong-8", false, false, b"", Some(0)).unwrap();
    let r = resp.result.unwrap();
    assert!(r.package.is_none());
    assert!(r.already_uninstalled);
}

// ---------------------------------------------------------------------------
// HResult 分类映射表
// ---------------------------------------------------------------------------

#[test]
fn hresult_normalization_forms() {
    assert_eq!(
        ap::normalize_hresult("0x80073D02").as_deref(),
        Some("80073D02")
    );
    assert_eq!(
        ap::normalize_hresult("80073d02").as_deref(),
        Some("80073D02")
    );
    // PS 侧 ToString('X8') 产物即 `0x` + 8 位大写；负十进制形态也认（防御面）。
    assert_eq!(
        ap::normalize_hresult("-2147009278").as_deref(),
        Some("80073D02")
    );
    assert_eq!(ap::normalize_hresult("0x9"), None);
    assert_eq!(ap::normalize_hresult(""), None);
    assert_eq!(ap::normalize_hresult("not a code"), None);
    assert_eq!(ap::normalize_hresult("0xFFFFFFFFFF"), None);
}

#[test]
fn hresult_classification_table() {
    // 任务书 §4 四条硬映射 + hanxi 脚本 switch 的取消码。
    assert_eq!(ap::classify_hresult("0x80073D02"), Some(ap::HrKind::InUse));
    assert_eq!(
        ap::classify_hresult("0x80073CF3"),
        Some(ap::HrKind::Dependency)
    );
    assert_eq!(
        ap::classify_hresult("0x80070005"),
        Some(ap::HrKind::AccessDenied)
    );
    assert_eq!(
        ap::classify_hresult("0x800704C7"),
        Some(ap::HrKind::Cancelled)
    );
    // 0x800B01xx 整族（任务书口径；hanxi 脚本只列 0100/0101/0109 三点，
    // 百工按前缀放宽——差异已在 HrKind::Signature 注释登记）。
    assert_eq!(
        ap::classify_hresult("0x800B0100"),
        Some(ap::HrKind::Signature)
    );
    assert_eq!(
        ap::classify_hresult("0x800B0101"),
        Some(ap::HrKind::Signature)
    );
    assert_eq!(
        ap::classify_hresult("0x800B0109"),
        Some(ap::HrKind::Signature)
    );
    assert_eq!(
        ap::classify_hresult("0x800B010A"),
        Some(ap::HrKind::Signature)
    );
    // hanxi 脚本同列的证书时效单点（不在 800B01 族内）。
    assert_eq!(
        ap::classify_hresult("0x80096010"),
        Some(ap::HrKind::Signature)
    );
    // 其余归 None（调用方落 Deployment 带原文）。
    assert_eq!(ap::classify_hresult("0x80131509"), None);
    assert_eq!(ap::classify_hresult("0xC0000001"), None);
    assert_eq!(ap::classify_hresult(""), None);
}

#[test]
fn unknown_script_code_falls_back_to_hresult_then_raw() {
    // code 未识别但 HResult 命中 → 按 HResult 归桶。
    let frame = r#"{"protocolVersion":1,"requestId":"baigong-10","ok":false,"result":null,"error":{"code":"APP_PACKAGE_DEPLOYMENT_FAILED","message":"Windows 包操作失败","detail":"依赖检查失败","hresult":"0x80073CF3","category":"NotSpecified","fullyQualifiedErrorId":"XYZ","retryable":false}}"#;
    let err = ap::decode_response(frame.as_bytes(), "baigong-10", false, false, b"", Some(0))
        .unwrap_err();
    assert!(
        matches!(err, ap::AppPackageError::Dependency { .. }),
        "{err:?}"
    );

    // 两头都不命中 → Deployment，detail/hresult 原文携带（任务书 §4「其余归未知带原文」）。
    let frame = r#"{"protocolVersion":1,"requestId":"baigong-11","ok":false,"result":null,"error":{"code":"APP_PACKAGE_DEPLOYMENT_FAILED","message":"Windows 包操作失败","detail":"裸异常原文","hresult":"0x80131509","category":"NotSpecified","fullyQualifiedErrorId":"SomeId","retryable":false}}"#;
    let err = ap::decode_response(frame.as_bytes(), "baigong-11", false, false, b"", Some(0))
        .unwrap_err();
    match &err {
        ap::AppPackageError::Deployment {
            detail, hresult, ..
        } => {
            assert_eq!(detail, "裸异常原文");
            assert_eq!(hresult, "0x80131509");
        }
        other => panic!("期望 Deployment，得 {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 参数拒绝面（Rust 第一道 / 脚本第二道之 Rust 侧）
// ---------------------------------------------------------------------------

#[test]
fn identity_validation_rejects_blanks_and_injection() {
    let ok = ap::Identity::nanazip();
    ap::validate_identity(&ok).expect("NanaZip 身份必须过闸");

    let mut blank = ok.clone();
    blank.name = "   ".into();
    assert!(ap::validate_identity(&blank).is_err());
    let mut blank = ok.clone();
    blank.family = "".into();
    assert!(ap::validate_identity(&blank).is_err());
    let mut blank = ok.clone();
    blank.publisher = " ".into();
    assert!(ap::validate_identity(&blank).is_err());

    for bad in ["*", "Nana?Zip", "line\rbreak", "line\nbreak"] {
        let mut injected = ok.clone();
        injected.name = bad.into();
        assert!(
            ap::validate_identity(&injected).is_err(),
            "通配/换行必须拒: {bad:?}"
        );
        let mut injected = ok.clone();
        injected.publisher = bad.into();
        assert!(ap::validate_identity(&injected).is_err());
    }
}

#[test]
fn package_path_gate_absolute_bundle_only() {
    // 相对路径直接拒（任务书 §4.2；hanxi Go 侧 filepath.Abs 放宽是已知差异）。
    assert!(ap::validate_package_path(r"cache\NanaZip.msixbundle").is_err());
    // 内层 .msix 不许喂通道（取证 §9.4：丢架构择优语义）。
    assert!(ap::validate_package_path(r"C:\nonexistent-baigong\x.msix").is_err());
    assert!(ap::validate_package_path(r"C:\nonexistent-baigong\x.zip").is_err());
    assert!(ap::validate_package_path("").is_err());
    // 绝对 + 合法扩展名但文件不存在 → 拒（hanxi apppackage.go:228-231 同语义）。
    assert!(
        ap::validate_package_path(r"C:\nonexistent-baigong\NanaZip_1.0.0.0.msixbundle").is_err()
    );
    // 目录冒充包 → 拒。
    let dir = std::env::temp_dir().join("baigong_apppkg_dir.msixbundle");
    std::fs::create_dir_all(&dir).unwrap();
    let dir_s = dir.to_str().unwrap();
    assert!(
        ap::validate_package_path(dir_s).is_err(),
        "目录不是普通文件: {dir_s}"
    );
    std::fs::remove_dir(&dir).ok();
    // 存在且大写扩展名 → 过闸（扩展名大小写不敏感）。
    let file = std::env::temp_dir().join("baigong_apppkg_ok.MSIXBUNDLE");
    std::fs::write(&file, b"fake bundle header").unwrap();
    let got = ap::validate_package_path(file.to_str().unwrap()).expect("合法绝对包路径应过闸");
    assert!(got.to_ascii_lowercase().ends_with(".msixbundle"));
    std::fs::remove_file(&file).ok();
}

#[test]
fn package_full_name_and_app_id_injection_rejected() {
    assert!(ap::validate_package_full_name("  ").is_err());
    assert!(ap::validate_package_full_name("").is_err());
    for bad in ["*", "A?B", "A\rB", "A\nB"] {
        assert!(
            ap::validate_package_full_name(bad).is_err(),
            "{bad:?} 必须拒"
        );
    }
    assert!(ap::validate_package_full_name(
        "40174MouriNaruto.NanaZip_6.5.1800.0_x64__gnj4mf6z9tkrc"
    )
    .is_ok());

    assert!(ap::validate_app_id("NanaZip.Modern").is_ok());
    // 任务书 §3：含 `!` `\` `\r` `\n` 即拒；hanxi 连 `/` 一起拒
    // （apppackage.go:158-161），百工从严照做。
    for bad in [
        "Nana!Zip",
        "Nana\\Zip",
        "Nana/Zip",
        "Nana\rZip",
        "Nana\nZip",
        " ",
        "",
    ] {
        assert!(
            ap::validate_app_id(bad).is_err(),
            "AppID 注入面必须拒: {bad:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 身份全等比对
// ---------------------------------------------------------------------------

#[test]
fn snapshot_identity_equality_is_case_sensitive_and_filtered() {
    let id = ap::Identity::nanazip();
    let mut pkg = ap::Package {
        name: id.name.clone(),
        family: id.family.clone(),
        publisher: id.publisher.clone(),
        version: "6.5.1800.0".into(),
        ..Default::default()
    };
    assert!(pkg.matches_identity(&id));
    // 大小写不同即不符（脚本 -ceq 口径）。
    pkg.name = id.name.to_uppercase();
    assert!(!pkg.matches_identity(&id));
    pkg.name = id.name.clone();
    // framework/资源包即便三元组相符也不算应用本体。
    pkg.is_framework = true;
    assert!(!pkg.matches_identity(&id));
    pkg.is_framework = false;
    pkg.is_resource_package = true;
    assert!(!pkg.matches_identity(&id));
    pkg.is_resource_package = false;
    assert!(pkg.matches_identity(&id));
}

#[test]
fn nanazip_constants_pinned() {
    // TASKS-NANAZIP §2 身份常量表（nanazip/models.go:5-10）。
    let id = ap::Identity::nanazip();
    assert_eq!(id.name, "40174MouriNaruto.NanaZip");
    assert_eq!(id.family, "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc");
    assert_eq!(id.publisher, "CN=E310A153-74A9-4D81-800B-857A8D58408A");
    assert_eq!(id.app_id, "NanaZip.Modern");
}

// ---------------------------------------------------------------------------
// 超时谱 / 槽位互斥 / 取消通道
// ---------------------------------------------------------------------------

#[test]
fn timeout_spectrum_matches_hanxi_ledger() {
    // service.go:71,195,281,332（TASKS-NANAZIP §2）。
    assert_eq!(ap::Op::Query.timeout(), Duration::from_secs(20));
    assert_eq!(ap::Op::Activate.timeout(), Duration::from_secs(30));
    assert_eq!(ap::Op::Install.timeout(), Duration::from_secs(15 * 60));
    assert_eq!(ap::Op::Uninstall.timeout(), Duration::from_secs(10 * 60));
}

/// 单槽位 + 取消 + 租约指纹合成一个用例：槽位是进程级全局，两个测试
/// 并行抢它必然假失败，同线程内串行才确定。
#[test]
fn single_slot_busy_release_and_lease_fingerprint() {
    let lease = ap::acquire(ap::Op::Install).expect("首个租约应成功");
    assert_eq!(lease.op(), ap::Op::Install);
    assert!(lease.request_id().starts_with("baigong-"));

    // 在途操作名要出现在冲突错误里（service.go:223-234 operationMu 语义）。
    let ch = ap::AppPackageChannel::new();
    let err = ch
        .query(&ap::Identity::nanazip())
        .expect_err("单槽位应拒第二笔");
    assert!(
        matches!(err, ap::AppPackageError::Busy { op: "install" }),
        "{err:?}"
    );
    assert_eq!(err.code(), "APP_PACKAGE_BUSY");

    // 取消标志：置位后 is_cancelled；重复 cancel 幂等回报。
    assert!(lease.cancel());
    assert!(lease.is_cancelled());
    assert!(!lease.cancel());

    // 拿 Install 租约发 uninstall 帧 → execute 前置指纹闸拒（不触子进程）。
    let err = ch
        .uninstall_with(
            &lease,
            &ap::Identity::nanazip(),
            "40174MouriNaruto.NanaZip_6.5.1800.0_x64__gnj4mf6z9tkrc",
        )
        .expect_err("租约指纹必须拦");
    assert_eq!(err.code(), "APP_PACKAGE_PROTOCOL_ERROR");

    drop(lease);
    let second = ap::acquire(ap::Op::Query).expect("释放后应可再占用");
    // 第二笔占用在途时第三笔必须 Busy。
    let err = ap::acquire(ap::Op::Uninstall).expect_err("三笔应拒");
    assert!(
        matches!(err, ap::AppPackageError::Busy { op: "query" }),
        "{err:?}"
    );
    // cancel_active 能触到在途租约。
    assert!(ap::cancel_active());
    assert!(second.is_cancelled());
    drop(second);
    assert!(!ap::cancel_active(), "无在途操作时 cancel_active 回 false");
}

// ---------------------------------------------------------------------------
// 真机用例（只许 #[ignore]，跑前需机主点头——TASKS-NANAZIP §0/§7.6）
// ---------------------------------------------------------------------------

/// 真机查询烟雾：起一次 PowerShell 读当前用户包注册快照（只读 Get-AppxPackage，
/// 不改任何系统状态）。仍属「真调用」范畴，**默认不跑**，机主点头后：
/// `cargo test -p bg-win32 --test apppackage -- --ignored --nocapture`
#[test]
#[ignore = "真机用例：起 PowerShell 子进程读包注册快照，需机主点头才跑（TASKS-NANAZIP §0）"]
fn real_machine_query_only() {
    let ch = ap::AppPackageChannel::new();
    let snapshot = ch.query(&ap::Identity::nanazip()).expect("查询应成功");
    match snapshot {
        Some(pkg) => println!(
            "已注册: {} [{}] {}",
            pkg.package_full_name, pkg.architecture, pkg.status
        ),
        None => println!("未安装（快照为空，合法结果）"),
    }
}
