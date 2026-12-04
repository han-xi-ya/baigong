//! 两条安装通道（MSI 管理映像提取 / NSIS 静默安装）的**对外契约**测试。
//!
//! 全部零执行：不跑 msiexec、不跑任何安装器、不写注册表（只读 HKCU 卸载表）、
//! 不建快捷方式、不弹窗口。文件系统面只在 `temp_dir()` 下的自造目录里动，测完即删。
//!
//! 单元测试（参数形状、卫兵逻辑、防呆矩阵）在 `src/msiexec.rs` / `src/nsis.rs` 里；
//! 本文件只钉**跨模块对外形状**：与 hanxi 命令串的逐字对比、执行口的零副作用前置闸、
//! 错误分族、卫兵两口一致性。

#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bg_win32::{msiexec, nsis};

/// 自造自清的临时根目录。
struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Self {
        static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("bgwin32-channel-{}-{n}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("建临时根目录");
        Self(base)
    }
    fn file(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
        p
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---------- 与 hanxi 命令串的逐字对比（基准常量抄自 hanxi 源码字面量） ----------

/// hanxi `piclite/version/manager.go` `buildMSIExtractCmd` 末行原文：
/// `exec.Command("msiexec.exe", "/a", msiPath, "/qn", "TARGETDIR="+stage)`
/// 把它的五个字面量元素抄成基准，逐元素比对百工的构造口。
#[test]
fn msi_argv_matches_hanxi_quintuple() {
    let msi = r"C:\ProgramData\bg\piclite\piclite_1.2.3_x64_en-us.msi";
    let stage = r"C:\ProgramData\bg\tmp\hanxi-piclite-msi-123";
    let hanxi_argv: [&str; 5] = [
        "msiexec.exe",
        "/a",
        msi,
        "/qn",
        &format!("TARGETDIR={stage}"),
    ];
    let got = msiexec::extract_argv(Path::new(msi), Path::new(stage)).expect("样本必须过闸");
    assert_eq!(
        got,
        hanxi_argv.map(String::from),
        "argv 形状必须与 hanxi 逐字一致"
    );
    // 定形：既不多（无 /i、无 /L 日志位、无 PRODUCTCODE 类参数）也不少。
    let joined = got.join(" ");
    for forbidden in [
        "/i ",
        "/qb",
        "/L",
        "/norestart",
        "ACTION=",
        "REBOOT=",
        "MSIDEBUG=",
    ] {
        assert!(
            !joined.contains(forbidden),
            "hanxi 命令串里没有 {forbidden:?}：{joined}"
        );
    }
    assert!(
        joined.contains(" /a "),
        "必须是管理提取 /a，不是系统安装 /i"
    );
    assert!(
        !joined.contains("/i "),
        "MSI 通道不得出现 /i（不是系统安装）"
    );
}

/// hanxi `recordly/version/nsis_windows.go` `runInstallerSilent` 原文：
/// `CmdLine: `"` + installer + `" /S /D=` + targetDir``
#[test]
fn nsis_command_line_matches_hanxi_raw_cmdline() {
    let cases: [(&str, &str); 3] = [
        (
            r"C:\bg\cache\recordly-windows-x64.exe",
            r"C:\bg\data\versions\recordly",
        ),
        (
            r"C:\Users\Some User\Downloads\recordly windows x64.exe",
            r"D:\Program Files\Recordly",
        ),
        (
            r"E:\System\桌面\工具\百工\安装包\recordly-windows-x64.exe",
            r"E:\System\桌面\工具\百工\版本\recordly 录屏",
        ),
    ];
    for (installer, target) in cases {
        // hanxi 的 Go 拼接式原样翻成 Rust：反引号串 `"` + installer + `" /S /D=` + targetDir
        let hanxi_cmdline = format!("\"{installer}\" /S /D={target}");
        let got = nsis::install_command_line(Path::new(installer), Path::new(target))
            .expect("绝对路径必须过闸");
        assert_eq!(got, hanxi_cmdline, "NSIS 原始命令行必须与 hanxi 逐字一致");
        assert!(got.ends_with(&format!("/D={target}")));
        assert_eq!(got.matches("/S").count(), 1);
    }
}

// ---------- 执行口的零副作用前置闸（参数非法 / 路径不存在时绝不启动进程） ----------

#[test]
fn bad_arguments_never_reach_a_process() {
    // 本测试（以及本 crate 的任何测试）**从不调用** `msiexec::extract` /
    // `msiexec::run_msiexec` / `nsis::run_silent`——执行口只在真机验收里出现。
    // 这里用「会自爆的 runner」证明：参数非法或路径不存在时，执行接缝一次都不会被调。
    use std::sync::atomic::{AtomicUsize, Ordering};
    let spawn_attempts = AtomicUsize::new(0);
    let boom = |_argv: &[String; 5]| -> msiexec::Result<()> {
        spawn_attempts.fetch_add(1, Ordering::Relaxed);
        panic!("参数非法/路径不存在时不得进入执行口");
    };
    let wait = msiexec::PayloadWait {
        budget: Duration::from_millis(1),
        interval: Duration::from_millis(1),
    };
    let t = Tmp::new("noexec");
    let stage = t.0.join("stage");
    std::fs::create_dir_all(&stage).unwrap();

    // MSI：相对路径 ⇒ InvalidPath（定形五元组构造阶段就挡下）。
    let err = msiexec::extract_with(Path::new("piclite.msi"), &stage, "piclite.exe", wait, &boom)
        .expect_err("相对路径必须拒");
    assert!(
        matches!(err, msiexec::MsiError::InvalidPath { .. }),
        "实际: {err}"
    );
    // MSI：含引号的绝对路径 ⇒ QuoteOrControlChar。
    let quoted = format!(r"C:\bg{}piclite.msi", '"');
    let err = msiexec::extract_with(Path::new(&quoted), &stage, "piclite.exe", wait, &boom)
        .expect_err("含引号路径必须拒");
    assert!(
        matches!(err, msiexec::MsiError::InvalidPath { .. }),
        "实际: {err}"
    );
    // MSI：源 .msi 不存在 ⇒ NotFound（不进执行口，不投 TARGETDIR）。
    let err = msiexec::extract_with(&t.0.join("absent.msi"), &stage, "piclite.exe", wait, &boom)
        .expect_err("源缺失必须拒");
    assert!(
        matches!(err, msiexec::MsiError::NotFound { .. }),
        "实际: {err}"
    );
    assert_eq!(
        spawn_attempts.load(Ordering::Relaxed),
        0,
        "执行接缝一次都不许被调"
    );
    // NSIS 计划口（执行口的全部前置检查都在这里，零进程）：
    // 脏参数 ⇒ InvalidPath；不存在安装包 ⇒ NotFound。
    let err = nsis::install_plan(
        Path::new("recordly-windows-x64.exe"),
        Path::new(r"C:\bg\data\versions\recordly"),
    )
    .expect_err("相对安装包必须拒");
    assert!(
        matches!(err, nsis::NsisError::InvalidPath { .. }),
        "实际: {err}"
    );
    let err = nsis::install_plan(
        Path::new(r"C:\bg\definitely\absent-setup.exe"),
        Path::new(r"C:\bg\data\versions\recordly"),
    )
    .expect_err("安装包缺失必须拒");
    assert!(
        matches!(err, nsis::NsisError::NotFound { .. }),
        "实际: {err}"
    );
    // 计划口成功形状：命令行逐字 + 工作目录 = 安装包所在目录（hanxi cmd.Dir 同款）。
    let t = Tmp::new("plan");
    let setup = t.file(r"dl with space\recordly-windows-x64.exe", b"MZ");
    let plan =
        nsis::install_plan(&setup, Path::new(r"D:\Program Files\Recordly")).expect("计划应成立");
    assert_eq!(
        plan.command_line,
        format!(
            "\"{}\" /S /D=D:\\Program Files\\Recordly",
            setup.to_string_lossy()
        )
    );
    assert_eq!(plan.working_dir, setup.parent().unwrap());
}

#[test]
fn error_taxonomy_covers_the_five_declared_classes() {
    // ① 参数非法
    let invalid = msiexec::extract_argv(Path::new("x.msi"), Path::new(r"C:\s")).unwrap_err();
    assert!(matches!(invalid, msiexec::MsiError::InvalidPath { .. }));
    // ② 路径不存在
    let missing = msiexec::create_stage_dir(Path::new(r"C:\no\such\parent\at\all"), "bg-channel-")
        .unwrap_err();
    assert!(
        matches!(missing, msiexec::MsiError::Io { .. }),
        "实际: {missing}"
    );
    // ③ 子进程失败（带退出码）：用假 runner 造，零执行
    let t = Tmp::new("taxonomy");
    let msi = t.file("piclite.msi", b"x");
    let stage = t.0.join("stage");
    std::fs::create_dir_all(&stage).unwrap();
    let runner = |_argv: &[String; 5]| -> msiexec::Result<()> {
        Err(msiexec::MsiError::Exit {
            code: Some(0x8007_0652),
            output: String::new(),
        })
    };
    let exit = msiexec::extract_with(
        &msi,
        &stage,
        "piclite.exe",
        msiexec::PayloadWait {
            budget: Duration::from_millis(1),
            interval: Duration::from_millis(1),
        },
        &runner,
    )
    .unwrap_err();
    assert!(
        matches!(exit, msiexec::MsiError::Exit { code: Some(c), .. } if c == 0x8007_0652),
        "退出码必须原样上抛，实际: {exit}"
    );
    // ④ 注册表不可读族 + ⑤ 环境不支持族：本机的严格口只可能给这两种答案
    let strict = nsis::foreign_install_location_checked(nsis::RECORDLY_DISPLAY_NAME, &stage);
    match strict {
        Ok(_) => {}
        Err(e) => assert!(
            matches!(
                e,
                nsis::NsisError::Registry { .. } | nsis::NsisError::Unsupported
            ),
            "严格口的失败只允许注册表/环境族，实际: {e}"
        ),
    }
    // 常量面也须就位（执行口与构造口分离的声明形状）
    let _: fn(&Path, &Path, &str) -> msiexec::Result<PathBuf> = msiexec::extract;
    let _: fn(&[String; 5]) -> msiexec::Result<()> = msiexec::run_msiexec;
    let _: fn(&Path, &Path) -> nsis::Result<nsis::InstallPlan> = nsis::install_plan;
    let _: fn(&Path, &Path) -> nsis::Result<()> = nsis::run_silent;
    let _: fn(&Path, &Path) -> nsis::Result<String> = nsis::install_command_line;
    let _: fn(&Path) -> nsis::Result<Vec<String>> = nsis::install_args;
}

// ---------- 卫兵两口一致性（只读；读失败按「无外部安装」放行） ----------

#[test]
fn guard_swallow_port_agrees_with_strict_port() {
    let managed = Path::new(r"C:\bg\data\versions");
    let strict = nsis::foreign_install_location_checked(nsis::RECORDLY_DISPLAY_NAME, managed);
    let lenient = nsis::foreign_install_location(nsis::RECORDLY_DISPLAY_NAME, managed);
    match strict {
        // 读失败 ⇒ 严格口 Err，卫兵口必须放行成「无」（hanxi 口径，绝不误伤下载流）。
        Err(_) => assert_eq!(lenient, None, "注册表不可读时卫兵不得拦"),
        Ok(hit) => {
            assert_eq!(lenient, hit, "两口在可读时必须同结论");
            if let Some(h) = &lenient {
                assert!(
                    h.location.is_dir(),
                    "命中必须指向真实目录: {:?}",
                    h.location
                );
                assert!(
                    !nsis::is_under_dir(&h.location, managed),
                    "托管目录内的安装不算外部: {:?}",
                    h.location
                );
            }
        }
    }
    // 卫兵本体永不 Err：不存在的应用名恒「无外部安装」。
    assert_eq!(
        nsis::foreign_install_location("百工里不存在的显示名\u{1}", managed),
        None
    );
}

// ---------- 卸载防呆对外形状 ----------

#[test]
fn remove_version_guard_contract() {
    // 空 = 接受任何版本（hanxi 明示契约）；不符 = 拒删（防绕过运行中禁删保护连锅端）。
    assert!(nsis::version_matches_or_accepts_empty("", "1.2.3"));
    assert!(nsis::version_matches_or_accepts_empty("1.2.3", "1.2.3"));
    assert!(!nsis::version_matches_or_accepts_empty("9.9.9", "1.2.3"));
    // 预发布与 build 元数据一律不参与核对（hanxi CompareCore 只看数值核心）：
    // `1.2.3-beta.9+build` 与 `1.2.3` 互认——这是 hanxi 明示口径，不是百工加严位。
    assert!(nsis::version_matches_or_accepts_empty(
        "1.2.3",
        "1.2.3-beta.9+build"
    ));
    // beta 与稳定版按数值核心互认（recordly 通道切换后仍能卸对）
    assert!(nsis::version_matches_or_accepts_empty(
        "1.2.3-beta.2",
        "1.2.3"
    ));
}

// ---------- payload 递归定位对外形状（含多候选） ----------

#[test]
fn payload_lookup_contract_on_real_temp_tree() {
    let t = Tmp::new("payload-contract");
    let stage = t.0.join("stage");
    std::fs::create_dir_all(&stage).unwrap();
    t.file(r"stage\piclite_1.2.3_x64_en-us.msi", b"self-copied msi");
    t.file(r"stage\PFiles\PicLite\piclite.exe", b"MZ\x90\x00");
    t.file(r"stage\PFiles\PicLite\icons\app.ico", b"ico");

    let calls = std::sync::atomic::AtomicUsize::new(0);
    let started = Instant::now();
    let runner = |_argv: &[String; 5]| -> msiexec::Result<()> {
        calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    };
    let payload = msiexec::extract_with(
        &Path::new(&stage).join("piclite_1.2.3_x64_en-us.msi"),
        &stage,
        "piclite.exe",
        msiexec::PayloadWait {
            budget: Duration::from_millis(50),
            interval: Duration::from_millis(5),
        },
        &runner,
    )
    .expect("假提取后必须定位到 payload");
    assert_eq!(payload, stage.join(r"PFiles\PicLite"));
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "执行接缝只调一次"
    );
    // 映像根部的自复制 .msi 随 stage 丢弃，不进安装目录（hanxi 同款结论：
    // 本模块只交回 payload 目录，复制面在 bg-artifact Tree 侧）。
    assert!(!payload.join("piclite_1.2.3_x64_en-us.msi").exists());
    // 轮询命中即返回，未耗尽预算。
    assert!(
        started.elapsed() < Duration::from_millis(200),
        "{:?}",
        started.elapsed()
    );

    // 多候选：照 hanxi「只取第一个」+ 确定序。
    t.file(r"stage\A-first\piclite.exe", b"MZ");
    let all = msiexec::find_payload_candidates(&stage, "piclite.exe");
    assert_eq!(all.len(), 2, "两个候选目录都该被看见: {all:?}");
    assert_eq!(
        msiexec::find_payload_dir(&stage, "piclite.exe"),
        all.first().cloned(),
        "find_payload_dir 恒等于 candidates().first()"
    );
    assert_eq!(
        all.first().unwrap(),
        &stage.join("A-first"),
        "字典序 A 先于 PFiles"
    );
}
