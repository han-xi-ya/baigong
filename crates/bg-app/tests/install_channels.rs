//! 非解包形态的安装通路离线判据(MSI 管理提取 / NSIS 静默 / 裸 EXE 交付)。
//!
//! **测的是装配根的接线,不是 bg-win32 的判据本体**(逐字形状另有 `msiexec.rs`/`nsis.rs`
//! 里的 `#[cfg(test)]` 单测)。这里钉的是五件事:
//! 1. 每条通路交给子进程的参数形状(argv 定形五元组 / 原始命令行 `… /S /D=<目标>` 末位不加引号);
//! 2. 失败档:退出码分族经 `decode_exit` 上屏、外部安装卫兵命中拒装、注入闸拒非法路径、
//!    托管根之外的路径拒写、磁盘预检沿用引擎那一把尺子、摘要不符拒装;
//! 3. 取消档:执行段**之前**按位 = 真取消零残留;执行段**之中**按位 = 不伪报取消
//!    (机主裁决,判据在 `bootstrap::AfterExec`);
//! 4. 账本口径:三条通路写完的 `meta.json` 与解包通路同形,且「已装」(`installed_dirs`)
//!    与「当前版本」(`current_version` / `set_active`)是两个不混的概念;
//! 5. 未接线的形态(MSI `/i`、需要提权、MSIX)一律明确拒,不许落到"假装装好了"。
//!
//! 离线纪律:**全程零真进程、零注册表访问、零真安装器**。真动作(msiexec / NSIS 安装器 /
//! HKCU 卸载表)经 `bootstrap::InstallerExec` 注入假档,而假档里跑的仍是**真参数构造口**
//! (`msiexec::extract_with`、`nsis::install_command_line`)——所以"形状"这条判据不是自证的。
//! 夹具全在临时目录,自造自清,绝不碰机主的 `versions/`,也不碰任何在册软件(红线)。

#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use bg_app::bootstrap::{install_by_channel, InstallerExec};
use bg_artifact::fetch;
use bg_artifact::spec::{
    AssetRule, InstallChannel, InstalledProof, InstallerLaunch, Layout, Msi, MsiFlow, Msix, Nsis,
    NsisUninstall, PackageIdentity, ProcessRule, Quirks, RadarPolicy, Residue, Source, Spec,
    UpdateRule,
};
use bg_artifact::tree::Tree;
use bg_artifact::{Cancel, Error};
use bg_win32::{msiexec, nsis};

/// `MSI 包字节`的 sha256(判据件要拿它验摘要闸,不能凭印象写)。
const MSI_BYTES: &[u8] = b"fake msi bytes";
const MSI_SHA256: &str = "3a03ad80fb48b7ca3d5b51e735aca8c2694c6043e3d6cefa75cfd63cb89d2da0";

// ── 夹具(三份 spec:字段与生产同形,只有 id 与通道参数是夹具值)────────────

fn msi_base() -> Spec {
    Spec {
        id: "chan-msi",
        name_cn: "MSI 通路夹具",
        source: Source::None,
        asset: AssetRule::Msi {
            pattern: "*-x64.msi".into(),
        },
        layout: Layout {
            anchor: "piclite.exe".into(),
            ..Default::default()
        },
        process: ProcessRule {
            exe: "piclite.exe".into(),
            ..Default::default()
        },
        update: UpdateRule {
            radar: RadarPolicy::StableOnly,
            strip_suffixes: vec![],
        },
        quirks: Quirks::default(),
        install_channel: InstallChannel::Msi(Msi {
            flow: MsiFlow::AdminExtract,
            product_code: None,
            proof: InstalledProof::DirAnchor,
            requires_elevation: false,
            hosts_process: true,
            residue: Residue::DirOnly,
        }),
        ..Default::default()
    }
}

/// MSI 的另一条 flow(系统静默安装 + ProductCode 记账)—— 本任务刻意**没接线**。
fn msi_silent() -> Spec {
    Spec {
        install_channel: InstallChannel::Msi(Msi {
            flow: MsiFlow::SilentInstall,
            product_code: Some("{00000000-0000-0000-0000-000000000000}".into()),
            proof: InstalledProof::ProductCode,
            requires_elevation: true,
            hosts_process: true,
            residue: Residue::DirKeepsRegistry,
        }),
        ..msi_base()
    }
}

/// 已装真相声明成注册表项的 NSIS:账本口径与 spec 不符 ⇒ 拒。
fn nsis_registry_proof() -> Spec {
    Spec {
        install_channel: InstallChannel::Nsis(Nsis {
            proof: InstalledProof::RegistryUninstall,
            ..nsis_channel_of(&nsis_base())
        }),
        ..nsis_base()
    }
}

fn nsis_base() -> Spec {
    Spec {
        id: "chan-nsis",
        name_cn: "NSIS 通路夹具",
        source: Source::None,
        asset: AssetRule::Nsis {
            pattern: "recordly-*-x64.exe".into(),
        },
        layout: Layout {
            anchor: "Recordly.exe".into(),
            ..Default::default()
        },
        process: ProcessRule {
            exe: "Recordly.exe".into(),
            ..Default::default()
        },
        update: UpdateRule {
            radar: RadarPolicy::StablePlusPre,
            strip_suffixes: vec![],
        },
        quirks: Quirks::default(),
        install_channel: InstallChannel::Nsis(Nsis {
            silent_args: "/S /D=".into(),
            proof: InstalledProof::DirAnchor,
            guard_display_name: nsis::RECORDLY_DISPLAY_NAME.into(),
            single_version_dir: true,
            uninstall: NsisUninstall::DirOnly,
            strip_shortcuts: true,
            requires_elevation: false,
            hosts_process: true,
            residue: Residue::DirKeepsRegistry,
        }),
        ..Default::default()
    }
}

/// 声明了一条引擎没实证过的静默命令行(`/S /V`)的变体。
fn nsis_wrong_args() -> Spec {
    Spec {
        install_channel: InstallChannel::Nsis(Nsis {
            silent_args: "/S /V".into(),
            ..nsis_channel_of(&nsis_base())
        }),
        ..nsis_base()
    }
}

fn nsis_channel_of(spec: &Spec) -> Nsis {
    match &spec.install_channel {
        InstallChannel::Nsis(c) => c.clone(),
        other => panic!("夹具通道不符: {other:?}"),
    }
}

/// 裸 EXE 交付形态(douzy 型):安装包原名落位,已装真相按"交付件在场"记。
fn exe_base() -> Spec {
    Spec {
        id: "chan-exe",
        name_cn: "裸 EXE 通路夹具",
        source: Source::None,
        asset: AssetRule::InstallerOnly {
            pattern: "setup-*.exe".into(),
        },
        layout: Layout {
            anchor: "Setup-2.7.0.exe".into(),
            ..Default::default()
        },
        process: ProcessRule {
            exe: "Setup-2.7.0.exe".into(),
            ..Default::default()
        },
        update: UpdateRule {
            radar: RadarPolicy::StableOnly,
            strip_suffixes: vec![],
        },
        quirks: Quirks::default(),
        install_channel: InstallChannel::InstallerLaunch(InstallerLaunch {
            proof: InstalledProof::Unknowable,
            hosts_process: false,
            requires_elevation: false,
            residue: Residue::CacheOnly,
            launch_args: String::new(),
            require_pe_magic: true,
        }),
        ..Default::default()
    }
}

/// 上游每版都用同一个交付名 ⇒ 稳定锚点成立、多版本可并列(指针判据那份夹具)。
fn exe_stable() -> Spec {
    Spec {
        id: "chan-exe2",
        layout: Layout {
            anchor: "setup.exe".into(),
            ..Default::default()
        },
        process: ProcessRule {
            exe: "setup.exe".into(),
            ..Default::default()
        },
        ..exe_base()
    }
}

fn msix_fixture() -> Spec {
    Spec {
        id: "chan-msix",
        name_cn: "MSIX 夹具",
        source: Source::None,
        asset: AssetRule::Msix {
            pattern: "*.msixbundle".into(),
        },
        layout: Layout::default(),
        process: ProcessRule::default(),
        update: UpdateRule {
            radar: RadarPolicy::StableOnly,
            strip_suffixes: vec![],
        },
        quirks: Quirks::default(),
        install_channel: InstallChannel::Msix(Msix {
            identity: PackageIdentity {
                package_name: "夹具包".into(),
                package_family: "夹具_gnj4mf6z9tkrc".into(),
                publisher: "CN=E310A153".into(),
                main_app_id: "Fixture.App".into(),
            },
            proof: InstalledProof::PackageRegistration,
            version_equal_gate: true,
            requires_elevation: false,
            hosts_process: false,
            residue: Residue::PackageUnregisterKeepCache,
        }),
        ..Default::default()
    }
}

/// 临时沙箱:`versions/` 根在里面;Drop 即整棵清掉。
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("bgchan_{tag}_{}_{nanos}", std::process::id()));
        std::fs::create_dir_all(root.join("versions")).unwrap();
        Self { root }
    }
    fn versions(&self) -> PathBuf {
        self.root.join("versions")
    }
    fn tree<'a>(&self, spec: &'a Spec) -> Tree<'a> {
        Tree::open(self.versions(), spec)
    }
    /// 写一枚"已下载并校验过的包"。
    fn package(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
    fn scratch_exists(&self) -> bool {
        self.versions().join(".channels").exists()
    }
    fn journal_clean(&self) -> bool {
        bg_artifact::journal::Journal::open(&self.versions())
            .map(|j| j.ops.is_empty())
            .unwrap_or(true)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// 版本表里唯一那一条账本(测试里多次装一版时用)。
fn meta(tree: &Tree<'_>) -> bg_artifact::tree::Meta {
    let rows = tree.list().unwrap();
    assert_eq!(rows.len(), 1, "版本表应当只有一条账本行");
    rows.into_iter().next().unwrap()
}

/// 造一条 HKCU 卸载表条目(`raw_location` 传注册表**原文**,含首尾引号 ⇒ 由真
/// `normalize_install_location` 去引号规整,判据不被测试替身替掉)。
fn registry_entry(subkey: &str, display: &str, raw_location: Option<&str>) -> nsis::UninstallEntry {
    nsis::UninstallEntry {
        subkey: subkey.into(),
        display_name: display.into(),
        install_location: raw_location.and_then(nsis::normalize_install_location),
    }
}

/// 余量充足的预算档(预检本身另有一测)。
fn ample_disk() -> fetch::DiskBudget {
    fetch::DiskBudget::for_download(Some(u64::MAX / 4), 4_096)
}

// ── 假执行档:真参数构造口 + 假子进程 ──────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NsisOutcome {
    /// 安装器返回 0
    Success,
    /// 非零退出(None = 取不到退出码)
    Exit(Option<u32>),
    /// 环境没有这条通道
    Unsupported,
}

/// 安装器在 `/D=` 目标里造出的落盘形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// electron-builder oneClick:`<target>\<产品>\<产品>.exe`(套一层)
    Nested,
    /// 直接平铺:`<target>\<产品>.exe`
    Flat,
    /// 什么都没落(崩溃 / 被安全软件拦下)
    Nothing,
}

struct Fake {
    msi_argv: Mutex<Vec<[String; 5]>>,
    nsis_cmd: Mutex<Vec<String>>,
    nsis_target: Mutex<Vec<PathBuf>>,
    guard_calls: Mutex<usize>,
    /// 假装的 HKCU 卸载表内容(`None` = 根键读不到)
    guard_entries: Mutex<Option<Vec<nsis::UninstallEntry>>>,
    nsis_outcome: Mutex<NsisOutcome>,
    shape: Mutex<Shape>,
    /// 安装器"运行中"把取消位按下(造不可取消段)
    cancel_during_run: Mutex<Option<Cancel>>,
}

impl Fake {
    fn new() -> Self {
        Self {
            msi_argv: Mutex::new(Vec::new()),
            nsis_cmd: Mutex::new(Vec::new()),
            nsis_target: Mutex::new(Vec::new()),
            guard_calls: Mutex::new(0),
            guard_entries: Mutex::new(Some(Vec::new())),
            nsis_outcome: Mutex::new(NsisOutcome::Success),
            shape: Mutex::new(Shape::Nested),
            cancel_during_run: Mutex::new(None),
        }
    }
    fn nsis(self, outcome: NsisOutcome, shape: Shape) -> Self {
        *self.nsis_outcome.lock().unwrap() = outcome;
        *self.shape.lock().unwrap() = shape;
        self
    }
    /// 往假卸载表里塞条目(判定仍由 bg-win32 的真内核做)。
    fn entries(self, items: Vec<nsis::UninstallEntry>) -> Self {
        *self.guard_entries.lock().unwrap() = Some(items);
        self
    }
    fn registry_unreadable(self) -> Self {
        *self.guard_entries.lock().unwrap() = None;
        self
    }
    fn cancel_while_running(self, cancel: &Cancel) -> Self {
        *self.cancel_during_run.lock().unwrap() = Some(cancel.clone());
        self
    }
    fn argv(&self) -> Vec<[String; 5]> {
        self.msi_argv.lock().unwrap().clone()
    }
    fn cmd_lines(&self) -> Vec<String> {
        self.nsis_cmd.lock().unwrap().clone()
    }
    fn targets(&self) -> Vec<PathBuf> {
        self.nsis_target.lock().unwrap().clone()
    }
    fn guard_calls(&self) -> usize {
        *self.guard_calls.lock().unwrap()
    }
}

impl InstallerExec for Fake {
    /// 真 `extract_with`(注入闸 → argv → 轮询定位 → 布局自检)全跑,
    /// 只把「起 msiexec」那一下换成假 runner:记 argv + 伪造管理映像树。
    fn msi_extract(
        &self,
        msi: &Path,
        stage: &Path,
        exe: &str,
    ) -> std::result::Result<PathBuf, msiexec::MsiError> {
        let cancel_probe = self.cancel_during_run.lock().unwrap();
        let runner = |argv: &[String; 5]| -> std::result::Result<(), msiexec::MsiError> {
            self.msi_argv.lock().unwrap().push(argv.clone());
            let io = |op, e: std::io::Error| msiexec::MsiError::Io {
                op,
                message: e.to_string(),
            };
            // 管理映像形状:<TARGETDIR>\<产品>\<版本>\<载荷>(载荷名故意与 hints 大小写不同)
            let payload = stage.join("PicLite").join("1.2.3");
            std::fs::create_dir_all(&payload).map_err(|e| io("test-mkdir", e))?;
            std::fs::write(payload.join("PicLite.exe"), b"MZ payload")
                .map_err(|e| io("test-write", e))?;
            // 「msiexec 跑完之后取消位才亮」的形状:假 runner 收尾时按下
            if let Some(cancel) = cancel_probe.as_ref() {
                cancel.cancel();
            }
            Ok(())
        };
        msiexec::extract_with(
            msi,
            stage,
            exe,
            msiexec::PayloadWait {
                budget: Duration::ZERO,
                interval: Duration::from_millis(1),
            },
            &runner,
        )
    }

    fn nsis_install(
        &self,
        installer: &Path,
        target: &Path,
    ) -> std::result::Result<(), nsis::NsisError> {
        // 形状判据过真构造口(注入闸 + /D= 末位 + 路径免引号都在这里)
        self.nsis_cmd
            .lock()
            .unwrap()
            .push(nsis::install_command_line(installer, target).expect("夹具路径必须过注入闸"));
        self.nsis_target.lock().unwrap().push(target.to_path_buf());
        let io = |e: std::io::Error| nsis::NsisError::Io {
            op: "test-write",
            message: e.to_string(),
        };
        match *self.nsis_outcome.lock().unwrap() {
            NsisOutcome::Unsupported => return Err(nsis::NsisError::Unsupported),
            NsisOutcome::Exit(code) => return Err(nsis::NsisError::Exit { code }),
            NsisOutcome::Success => {}
        }
        match *self.shape.lock().unwrap() {
            Shape::Nested => {
                let dir = target.join("Recordly");
                std::fs::create_dir_all(&dir).map_err(io)?;
                std::fs::write(dir.join("Recordly.exe"), b"MZ app").map_err(io)?;
                std::fs::write(dir.join("LICENSE"), b"lic").map_err(io)?;
            }
            Shape::Flat => {
                std::fs::create_dir_all(target).map_err(io)?;
                std::fs::write(target.join("Recordly.exe"), b"MZ app").map_err(io)?;
            }
            Shape::Nothing => {}
        }
        if let Some(cancel) = self.cancel_during_run.lock().unwrap().as_ref() {
            cancel.cancel();
        }
        Ok(())
    }

    /// 只假「读到哪些条目」;「算不算外部安装」仍由 `nsis::guard_report` 判。
    fn uninstall_entries(&self) -> std::result::Result<Vec<nsis::UninstallEntry>, nsis::NsisError> {
        *self.guard_calls.lock().unwrap() += 1;
        match self.guard_entries.lock().unwrap().as_ref() {
            Some(items) => Ok(items.clone()),
            None => Err(nsis::NsisError::Registry {
                api: "RegOpenKeyExW",
                code: 2,
            }),
        }
    }
}

// ── 判据:三种形态的形状与账本 ─────────────────────────────────────────────

/// MSI AdminExtract:argv 必须是定形五元组,落位与账本必须与解包通路同一口径。
#[test]
fn msi_channel_uses_the_admin_extract_argv_and_writes_one_ledger_row() {
    let sbx = Sandbox::new("msi");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-1.2.3-x64.msi", MSI_BYTES);
    let fake = Fake::new();

    let placed = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.3",
        None,
        "piclite-1.2.3-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("MSI 通路应当装成,得 {e:?}"));

    // ① argv 形状:五元组、`/a`(不是 `/i`)、TARGETDIR 恒为末位单 token
    let argvs = fake.argv();
    assert_eq!(argvs.len(), 1, "只该起一次 msiexec");
    let argv = &argvs[0];
    assert_eq!(argv[0], msiexec::MSIEXEC_EXE);
    assert_eq!(argv[1], "/a", "管理提取旗标");
    assert_eq!(argv[2], msi.to_string_lossy(), "argv[2] 是包路径原值");
    assert_eq!(argv[3], "/qn");
    let stage = argv[4]
        .strip_prefix(msiexec::TARGETDIR_PREFIX)
        .unwrap_or_else(|| panic!("argv[4] 该是 TARGETDIR=<stage>,得 {:?}", argv[4]));
    assert!(
        Path::new(stage).starts_with(sbx.versions()),
        "TARGETDIR 必须落在本次托管根的中转树里: {stage}"
    );

    // ② 账本:目录名 = 前缀+版本;exe 记**盘上真名**(大小写以文件系统为准)
    assert_eq!(placed.dir, tree.module_dir().join("1.2.3"));
    assert_eq!(placed.exe, PathBuf::from("PicLite.exe"));
    assert!(
        placed.dir.join("PicLite.exe").is_file(),
        "载荷没平铺进落位根"
    );
    assert!(placed.dir.join("meta.json").is_file(), "账本档必须真实在场");
    let metas = tree.list().unwrap();
    assert_eq!(metas.len(), 1, "版本表只该出现这一版");
    assert_eq!(metas[0].module, spec.id);
    assert_eq!(metas[0].version, "1.2.3");
    assert_eq!(metas[0].exe, placed.exe);
    assert!(!metas[0].imported, "下载链不是导入件");
    assert!(!metas[0].installed_at.is_empty(), "账本要有落账时刻");

    // ③ installed / current 同口径:没设指针时「当前」= 最新已装,且指向同一个文件
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("1.2.3"));
    assert_eq!(
        tree.current_exe_dir().unwrap().as_deref(),
        Some(placed.dir.as_path())
    );
    // `current_exe()` 按 `spec.process.exe` 拼(引擎口径),账本按盘上真名记:
    // 两者大小写可以不同,但必须指向**同一个真实文件**。
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(placed.dir.join(&spec.process.exe).as_path())
    );
    assert!(
        tree.current_exe().unwrap().unwrap().is_file(),
        "当前指针要落在真件上"
    );
    assert!(
        placed
            .exe
            .to_string_lossy()
            .eq_ignore_ascii_case(&spec.process.exe),
        "账本 exe 与托管进程名必须同物: {:?}",
        placed.exe
    );
    // ④ 零残留:中转树(含 msiexec 映像目录)整体回收,journal 不带未提交事务
    assert!(!sbx.scratch_exists(), "MSI 映像中转目录没回收");
    assert!(sbx.journal_clean(), "journal 还挂着未提交事务");
}

/// NSIS:命令行必须是 `"<包>" /S /D=<目标>`,套了一层产品目录也要剥壳提升后再记账。
#[test]
fn nsis_channel_builds_the_quiet_command_line_and_strips_the_wrapper_dir() {
    let sbx = Sandbox::new("nsis");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.5-x64.exe", b"MZ installer");
    let fake = Fake::new();

    let placed = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.5",
        None,
        "recordly-1.3.5-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("NSIS 通路应当装成,得 {e:?}"));

    let cmds = fake.cmd_lines();
    assert_eq!(cmds.len(), 1, "只该起一次安装器");
    let target = fake.targets()[0].clone();
    assert_eq!(
        cmds[0],
        format!("\"{}\" /S /D={}", installer.display(), target.display()),
        "命令行必须逐字是这个形状(installer 带引号、/D= 末位且路径不带引号)"
    );
    assert!(cmds[0].ends_with(&target.to_string_lossy().into_owned()));
    assert!(
        !target.to_string_lossy().contains('"'),
        "/D= 侧不许带引号(NSIS 会把引号算进目录名)"
    );
    assert!(
        nsis::is_under_dir(&target, &sbx.versions()),
        "安装目标必须在托管根内: {target:?}"
    );
    // 卫兵真被问过(静默安装之前)
    assert_eq!(fake.guard_calls(), 1, "静默安装前必须过一次外部安装卫兵");

    // 套了一层 ⇒ 剥壳提升,不留两层同名
    assert!(placed.dir.join("Recordly.exe").is_file());
    assert!(
        !placed.dir.join("Recordly").exists(),
        "包装目录没剥掉,版本树会多一层"
    );
    let meta = &tree.list().unwrap()[0];
    assert_eq!(meta.exe, PathBuf::from("Recordly.exe"));
    assert_eq!(meta.version, "1.3.5");
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("1.3.5"));
    assert!(!sbx.scratch_exists());
    assert!(sbx.journal_clean());
}

/// 安装器把 exe 直接平铺在 `/D=` 目标上(非 oneClick 形状)时,账本同样成立。
#[test]
fn nsis_channel_accepts_a_flat_install_target() {
    let sbx = Sandbox::new("nsis-flat");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.5-x64.exe", b"MZ installer");
    let fake = Fake::new().nsis(NsisOutcome::Success, Shape::Flat);
    let placed = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.5",
        None,
        "recordly-1.3.5-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect("平铺形状也该按同一口径落账");
    assert!(placed.dir.join("Recordly.exe").is_file());
    assert_eq!(meta(&tree).exe, PathBuf::from("Recordly.exe"));
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(placed.dir.join(&spec.process.exe).as_path())
    );
    assert!(tree.current_exe().unwrap().unwrap().is_file());
}

/// 裸 EXE:安装包**原名**落位,账本行与「当前版本」指针指向同一个盘上文件。
#[test]
fn bare_exe_channel_lands_the_package_under_its_original_asset_name() {
    let sbx = Sandbox::new("exe");
    let spec = exe_base();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/Setup-2.7.0.exe", b"MZ\x90\x00 installer bytes");
    let fake = Fake::new();

    let placed = install_by_channel(
        &tree,
        &spec,
        &package,
        "2.7.0",
        None,
        "Setup-2.7.0.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("裸 EXE 通路应当落成,得 {e:?}"));

    assert_eq!(placed.exe, PathBuf::from("Setup-2.7.0.exe"), "必须原名落位");
    let landed = placed.dir.join("Setup-2.7.0.exe");
    assert_eq!(
        std::fs::read(&landed).unwrap(),
        b"MZ\x90\x00 installer bytes"
    );
    let meta = &tree.list().unwrap()[0];
    assert_eq!(meta.version, "2.7.0");
    assert_eq!(meta.exe, PathBuf::from("Setup-2.7.0.exe"));
    // 账本行与当前版本指针一致:两件事必须同时成立,不是一句口号
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("2.7.0"));
    assert_eq!(
        tree.current_exe_dir().unwrap().as_deref(),
        Some(placed.dir.as_path())
    );
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(landed.as_path())
    );
    // 这一档不起任何子进程、不读注册表
    assert!(fake.cmd_lines().is_empty() && fake.argv().is_empty());
    assert_eq!(fake.guard_calls(), 0);
    assert!(!sbx.scratch_exists());
    assert!(sbx.journal_clean());
}

/// 「已装」与「当前」是两个概念:两版并列时当前回落最新,`set_active` 才动指针。
#[test]
fn bare_exe_ledger_keeps_installed_rows_and_current_pointer_apart() {
    let sbx = Sandbox::new("exe2");
    let spec = exe_stable();
    let tree = sbx.tree(&spec);
    let v1 = sbx.package("downloads/setup-2.7.0.exe", b"MZ old");
    let v2 = sbx.package("downloads/setup-2.8.0.exe", b"MZ new");
    let fake = Fake::new();

    let dir1 = install_by_channel(
        &tree,
        &spec,
        &v1,
        "2.7.0",
        None,
        "setup.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap()
    .dir;
    let dir2 = install_by_channel(
        &tree,
        &spec,
        &v2,
        "2.8.0",
        None,
        "setup.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap()
    .dir;

    let rows = tree.list().unwrap();
    assert_eq!(
        rows.iter().map(|m| m.version.as_str()).collect::<Vec<_>>(),
        vec!["2.8.0", "2.7.0"],
        "两版并列且降序 = 最新在首"
    );
    assert_eq!(
        tree.current_version().unwrap().as_deref(),
        Some("2.8.0"),
        "没设指针时当前 = 最新已装"
    );
    tree.set_active("2.7.0").unwrap();
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("2.7.0"));
    assert_eq!(
        tree.current_exe_dir().unwrap().as_deref(),
        Some(dir1.as_path())
    );
    assert!(dir1.join("setup.exe").is_file() && dir2.join("setup.exe").is_file());
    assert_eq!(tree.installed_dirs().unwrap().len(), 2, "切指针不减已装行");
}

// ── 判据:失败档 ──────────────────────────────────────────────────────────

/// 退出码分族(0 / 用户取消 / 拒绝访问 / 崩溃 / 取不到码)各不相同。
#[test]
fn decode_exit_families_are_distinct_and_include_the_cancel_and_zero_rungs() {
    let group = std::collections::HashSet::<String>::from([
        nsis::decode_exit(Some(0)),
        nsis::decode_exit(Some(1223)),
        nsis::decode_exit(Some(5)),
        nsis::decode_exit(Some(0xC000_0005)),
        nsis::decode_exit(Some(0xC000_00FD)),
        nsis::decode_exit(None),
    ]);
    assert_eq!(group.len(), 6, "六档话术必须互不相同(不许并成一句猜测)");
    assert!(nsis::decode_exit(Some(0)).contains('0'), "0 档要说成功");
    assert!(
        nsis::decode_exit(Some(1223)).contains("提权请求被取消"),
        "1223 档要说 UAC 被点否"
    );
    assert!(nsis::decode_exit(Some(5)).contains("拒绝访问"));
    assert!(nsis::decode_exit(None).contains("取不到退出码"));
}

/// 接线档:安装器返回 1223(UAC 被点"否")→ 失败上屏且**不进取消档**。
#[test]
fn nsis_uac_cancel_exit_code_surfaces_as_failure_not_as_our_cancel() {
    let sbx = Sandbox::new("nsis-1223");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.6-x64.exe", b"MZ installer");
    let fake = Fake::new().nsis(NsisOutcome::Exit(Some(1223)), Shape::Nothing);

    let err = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.6",
        None,
        "recordly-1.3.6-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("安装器非零退出必须当失败");
    let text = err.to_string();
    assert!(text.contains("1223"), "退出码要原样上屏: {text}");
    assert!(
        text.contains("提权请求被取消"),
        "分族处置指引必须带上: {text}"
    );
    assert!(
        !text.starts_with(Error::CANCELLED_PREFIX),
        "安装器自己退出的 1223 不是百工按的取消,不许进取消档: {text}"
    );
    assert_eq!(tree.installed_dirs().unwrap().len(), 0, "失败零落位");
    assert!(!sbx.scratch_exists(), "失败零残留");
}

/// 安装器返回 0 却什么都没落 ⇒ 锚点缺失,拒按"已装"记账。
#[test]
fn nsis_success_with_no_payload_is_refused_and_leaves_nothing() {
    let sbx = Sandbox::new("nsis-empty");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.7-x64.exe", b"MZ installer");
    let fake = Fake::new().nsis(NsisOutcome::Success, Shape::Nothing);

    let err = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.7",
        None,
        "recordly-1.3.7-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("空目标不许被记成已装");
    assert!(
        matches!(err, Error::AnchorMissing { .. }),
        "应报锚点缺失,得 {err:?}"
    );
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

/// 环境没有 NSIS 通道 ⇒ 如实上抛,不降级成"已装"。
#[test]
fn nsis_unsupported_environment_is_reported_not_swallowed() {
    let sbx = Sandbox::new("nsis-unsupported");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.7-x64.exe", b"MZ installer");
    let fake = Fake::new().nsis(NsisOutcome::Unsupported, Shape::Nothing);
    let err = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.7",
        None,
        "recordly-1.3.7-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("不支持的通道要如实报错");
    assert!(
        err.to_string().contains("仅支持 Windows"),
        "得说清原因: {err}"
    );
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
}

/// 卫兵命中同名外部安装 ⇒ 拒装,而且**在起安装器之前**就拒(一个进程都不起)。
#[test]
fn nsis_guard_hit_refuses_before_the_installer_runs() {
    let sbx = Sandbox::new("nsis-guard");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.8-x64.exe", b"MZ installer");
    // 用户自己装在别处:注册表值是**带引号**的原文(卫兵要先去引号再判)
    let foreign_dir = sbx.root.join("Users").join("me").join("Recordly");
    std::fs::create_dir_all(&foreign_dir).unwrap();
    let fake = Fake::new().entries(vec![registry_entry(
        "{GUID-FROM-ELECTRON-BUILDER}",
        "  recordly ",
        Some(&format!("\"{}\"", foreign_dir.display())),
    )]);

    let err = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.8",
        None,
        "recordly-1.3.8-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("外部安装在场时必须拒装");
    let text = err.to_string();
    assert!(text.contains("外部安装"), "话术要点名原因: {text}");
    assert!(
        text.contains(&foreign_dir.to_string_lossy().into_owned()),
        "证据(那个目录)要上屏: {text}"
    );
    assert_eq!(fake.guard_calls(), 1, "拒装之前确实扫过表");
    assert!(fake.cmd_lines().is_empty(), "卫兵命中后不得起安装器");
    assert!(fake.targets().is_empty());
    assert_eq!(tree.installed_dirs().unwrap().len(), 0, "拒装不留账本行");
    assert!(!sbx.scratch_exists(), "拒装不在中转区留目录");
}

/// 注册表读不到 ≠ 外部安装:按 hanxi 口径放行(不把环境问题说成拦阻理由)。
#[test]
fn nsis_guard_passes_when_the_registry_is_unreadable() {
    let sbx = Sandbox::new("nsis-guard-unreadable");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.3.9-x64.exe", b"MZ installer");
    let fake = Fake::new().registry_unreadable();
    let placed = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.3.9",
        None,
        "recordly-1.3.9-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect("卫兵读不到注册表应按「无外部安装」放行");
    assert!(placed.dir.join("Recordly.exe").is_file());
    assert_eq!(fake.cmd_lines().len(), 1, "仍然起了一次安装器");
    assert_eq!(fake.guard_calls(), 1, "放行之前确实扫过卫兵");
}

/// 注入防护闸:空串 / 相对路径 / 含引号或控制字符一律拒;含空格与中文的绝对路径合法。
#[test]
fn inert_path_gate_refuses_anything_that_is_not_a_clean_absolute_path() {
    for bad in ["", "   ", "piclite.msi", ".\\sub\\piclite.msi"] {
        let err = msiexec::check_inert_path_str(msiexec::LABEL_MSI, bad)
            .expect_err("空串与相对路径必须出局");
        assert!(
            matches!(err, msiexec::MsiError::InvalidPath { .. }),
            "得报参数非法档,得 {err:?}"
        );
    }
    for bad in [
        r"C:\Temp\evil".to_string() + "\".msi",
        "C:\\Temp\nfake.msi".to_string(),
        "C:\\Temp\0fake.msi".to_string(),
    ] {
        assert!(
            msiexec::check_inert_path_str(msiexec::LABEL_MSI, &bad).is_err(),
            "引号与控制字符必须出局: {bad}"
        );
    }
    assert_eq!(
        msiexec::check_inert_path_str(msiexec::LABEL_MSI, r"C:\Temp 目录\p i q.msi")
            .expect("空格与中文路径合法"),
        r"C:\Temp 目录\p i q.msi",
        "闸只判形状,不许改写调用方的路径"
    );

    // 接线档:相对包路径 → argv 组不出来 → msiexec 一次都没起、账本零行
    let sbx = Sandbox::new("msi-inert");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        Path::new("piclite-1.2.4-x64.msi"),
        "1.2.4",
        None,
        "piclite-1.2.4-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("相对路径不得进 msiexec 命令行");
    assert!(
        err.to_string().contains("必须是绝对路径"),
        "要说得出是哪道闸拦的: {err}"
    );
    assert!(fake.argv().is_empty(), "参数没过关就不该起进程");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

/// 托管根之外一律拒写:版本串里塞 `..` 也折不出 `versions/`,而且不留中转目录。
#[test]
fn no_channel_writes_outside_the_managed_root() {
    let sbx = Sandbox::new("escape");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-x64.msi", MSI_BYTES);
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        r"..\..\..\Windows\System32\config",
        None,
        "piclite-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("折出托管根的路径必须被拒");
    assert!(err.to_string().contains("托管根"), "得说是边界闸: {err}");
    assert!(!sbx.scratch_exists(), "被拒的单子不许在中转区留目录");
    assert!(!tree.module_dir().exists(), "连模块目录都不该建");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(fake.argv().is_empty(), "路径没过关就不该起进程");
}

/// 三条形态共用引擎的磁盘预检(`fetch::DiskBudget::check`),拒语同一档。
#[test]
fn all_three_channels_share_the_engine_disk_precheck() {
    let tight = fetch::DiskBudget::for_download(Some(64), 4_096_000);
    let cases: Vec<(Spec, &str, &[u8])> = vec![
        (msi_base(), "piclite-x64.msi", MSI_BYTES),
        (nsis_base(), "recordly-x64.exe", b"MZ setup"),
        (exe_base(), "Setup-2.7.0.exe", b"MZ setup"),
    ];
    for (spec, asset, bytes) in cases {
        let sbx = Sandbox::new("disk");
        let tree = sbx.tree(&spec);
        let package = sbx.package(&format!("downloads/{asset}"), bytes);
        let fake = Fake::new();
        let err = install_by_channel(
            &tree,
            &spec,
            &package,
            "9.9.9",
            None,
            asset,
            &Cancel::new(),
            tight,
            &fake,
        )
        .expect_err("余量不足必须预检出局");
        assert!(
            matches!(err, Error::NoDiskSpace { .. }),
            "{} 形态没复用引擎预检,得 {err:?}",
            spec.install_channel.label()
        );
        assert_eq!(tree.installed_dirs().unwrap().len(), 0);
        assert!(!sbx.scratch_exists());
        assert!(fake.argv().is_empty() && fake.cmd_lines().is_empty());
    }
}

/// 摘要闸先于一切落盘动作:不符即出局,包没被解、账没被记、进程没起。
#[test]
fn a_digest_mismatch_is_refused_before_anything_touches_the_disk() {
    let sbx = Sandbox::new("msi-digest");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-x64.msi", MSI_BYTES);
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.3",
        Some("sha256:deadbeef"),
        "piclite-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("摘要不符必须拒装");
    assert!(matches!(err, Error::DigestMismatch { .. }), "得 {err:?}");
    assert!(fake.argv().is_empty());
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!tree.module_dir().exists());

    // 同一枚包换成真摘要 → 装成,且摘要落进账本(与解包通路同一字段口径)
    let placed = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.6",
        Some(MSI_SHA256),
        "piclite-1.2.6-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect("摘要正确就该放行");
    let metas = tree.list().unwrap();
    assert_eq!(metas.len(), 1);
    assert_eq!(metas[0].version, "1.2.6");
    assert_eq!(metas[0].digest.as_deref(), Some(MSI_SHA256));
    assert_eq!(metas[0].origin, MSI_SHA256, "origin 与解包通路同口径");
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("1.2.6"));
    assert_eq!(placed.dir.file_name().unwrap().to_string_lossy(), "1.2.6");
}

// ── 判据:取消档与未接线档 ──────────────────────────────────────────────────

/// 执行段**之前**按取消位 = 真取消:独立错误档、零残留、journal 销账。
#[test]
fn cancel_before_the_extractor_starts_is_a_real_cancel_with_zero_residue() {
    let sbx = Sandbox::new("cancel");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-1.2.5-x64.msi", MSI_BYTES);
    let fake = Fake::new();
    let cancel = Cancel::new();
    cancel.cancel();

    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.5",
        None,
        "piclite-1.2.5-x64.msi",
        &cancel,
        ample_disk(),
        &fake,
    )
    .expect_err("已按取消钮就该停");
    assert!(
        matches!(err, Error::Cancelled),
        "取消必须是独立档位: {err:?}"
    );
    assert!(fake.argv().is_empty(), "取消之后不得再起进程");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
    assert!(sbx.journal_clean(), "取消要销账,不留未提交事务");
}

/// 机主裁决:取消位落在**不可取消段**(安装器已经跑过)时按实际结果回执,不伪报取消。
#[test]
fn cancel_during_the_nsis_run_completes_and_is_not_reported_as_cancelled() {
    let sbx = Sandbox::new("nsis-late-cancel");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.4.0-x64.exe", b"MZ installer");
    let cancel = Cancel::new();
    let fake = Fake::new().cancel_while_running(&cancel);

    let placed = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.4.0",
        None,
        "recordly-1.4.0-x64.exe",
        &cancel,
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("安装器已经写过本机、回不去的段不该报取消,得实际结果: {e:?}"));
    assert!(cancel.is_cancelled(), "位确实按下去了(测试机关有效)");
    assert!(placed.dir.join("Recordly.exe").is_file());
    let meta = &tree.list().unwrap()[0];
    assert_eq!(meta.version, "1.4.0", "账本按实际落位记");
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("1.4.0"));
    assert!(!sbx.scratch_exists());
    assert!(sbx.journal_clean());
}

/// 没接线的形态一律明确拒(MSI `/i` 需提权 + ProductCode;MSIX 走包注册),零磁盘痕迹。
#[test]
fn unwired_channels_are_refused_in_words_not_in_fake_success() {
    let sbx = Sandbox::new("unwired");
    let spec = msi_silent();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/need-elevation.msi", MSI_BYTES);
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.0.0",
        None,
        "need-elevation.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("需要提权的 MSI /i 不该被当成装好");
    let text = err.to_string();
    assert!(
        text.contains("提权") || text.contains("未接线"),
        "要说清哪一半没接: {text}"
    );
    assert!(fake.argv().is_empty());
    assert!(!tree.module_dir().exists());

    // MSIX:包注册通道不许被按目录账本记成已装(NanaZip 是红线,这里只验拒语)
    let msix = msix_fixture();
    let tree2 = sbx.tree(&msix);
    let bundle = sbx.package("downloads/fixture.msixbundle", b"bundle");
    let err = install_by_channel(
        &tree2,
        &msix,
        &bundle,
        "1.0.0",
        None,
        "fixture.msixbundle",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("MSIX 不走目录落位");
    assert!(err.to_string().contains("MSIX"), "话术点名形态: {err}");
    assert!(!tree2.module_dir().exists());
}

/// 已装真相声明成非目录锚点 ⇒ 拒(本通路只会写目录锚点账本,宁拒不猜)。
#[test]
fn a_channel_that_declares_a_non_dir_proof_is_refused() {
    let sbx = Sandbox::new("nsis-proof");
    let spec = nsis_registry_proof();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.4.1-x64.exe", b"MZ installer");
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.4.1",
        None,
        "recordly-1.4.1-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("账本口径与声明不符就该拒");
    assert!(err.to_string().contains("已装真相"), "得点名原因: {err}");
    assert!(fake.cmd_lines().is_empty());
    assert_eq!(fake.guard_calls(), 0);
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
}

/// 声明与实装不符的静默参数 ⇒ 拒(不按没实证过的命令行装机)。
#[test]
fn nsis_silent_args_that_disagree_with_the_engine_are_refused() {
    let sbx = Sandbox::new("nsis-args");
    let spec = nsis_wrong_args();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.4.2-x64.exe", b"MZ installer");
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.4.2",
        None,
        "recordly-1.4.2-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("参数形状与引擎实证不符就该拒");
    assert!(err.to_string().contains("静默参数"), "话术点名原因: {err}");
    assert!(fake.cmd_lines().is_empty());
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
}

/// 同一版本目录不覆盖、不合并:第二次装同版本出局,旧账本原封不动。
#[test]
fn installing_the_same_version_twice_refuses_and_leaves_the_first_ledger_untouched() {
    let sbx = Sandbox::new("dup");
    let spec = exe_base();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/Setup-2.7.0.exe", b"MZ bytes");
    let fake = Fake::new();
    let first = install_by_channel(
        &tree,
        &spec,
        &package,
        "2.7.0",
        None,
        "Setup-2.7.0.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap()
    .dir;
    let before = std::fs::read(first.join("meta.json")).unwrap();

    let err = install_by_channel(
        &tree,
        &spec,
        &package,
        "2.7.0",
        None,
        "Setup-2.7.0.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("同版本重装不该悄悄覆盖");
    assert!(
        err.to_string().contains("版本已存在"),
        "得是同一条拒语: {err}"
    );
    assert_eq!(std::fs::read(first.join("meta.json")).unwrap(), before);
    assert_eq!(tree.installed_dirs().unwrap().len(), 1);
    assert!(!sbx.scratch_exists());
}

/// 交付件必须是可执行体:缺 PE 魔数 = 拒,不按"已装"记账(判据 douzy `verifyPEMagic`)。
#[test]
fn bare_exe_channel_refuses_a_package_without_the_pe_magic() {
    let sbx = Sandbox::new("nomz");
    let spec = exe_base();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/Setup-2.7.0.exe", b"<html>404 not found</html>");
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &package,
        "2.7.0",
        None,
        "Setup-2.7.0.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("HTML 错误页不该被当成安装包");
    assert!(err.to_string().contains("PE 魔数"), "话术点名原因: {err}");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

/// 远端给的资产名决定不了落盘位置:只取末段,穿越部分当场丢掉,东西仍留在托管根内。
#[test]
fn bare_exe_channel_flattens_a_traversal_asset_name_back_into_the_managed_root() {
    let sbx = Sandbox::new("traversal");
    let spec = exe_base();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/Setup-2.7.0.exe", b"MZ ok");
    let fake = Fake::new();
    let placed = install_by_channel(
        &tree,
        &spec,
        &package,
        "2.7.0",
        None,
        r"..\..\..\Windows\Temp\Setup-2.7.0.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("末段合法就该落位,得 {e:?}"));
    assert_eq!(placed.exe, PathBuf::from("Setup-2.7.0.exe"));
    assert!(nsis::is_under_dir(&placed.dir, &sbx.versions()));
    assert!(placed.dir.join("Setup-2.7.0.exe").is_file());
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("2.7.0"));
}

/// 资产名连末段都没有 ⇒ 拒(不许凭空造一个落盘名)。
#[test]
fn bare_exe_channel_refuses_an_asset_name_with_no_file_component() {
    let sbx = Sandbox::new("emptyname");
    let spec = exe_base();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/whatever.exe", b"MZ ok");
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &package,
        "2.7.0",
        None,
        "..",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("没有文件名的资产名必须拒");
    assert!(err.to_string().contains("资产名"), "得点名原因: {err}");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

/// 卫兵只拦**确定证据**:自家托管位、指向已消失目录的陈旧残留、以及不相干的同名软件,
/// 三种条目都不该把托管安装挡下来(判据内核 = 真 `nsis::guard_scan_entries`)。
#[test]
fn nsis_guard_passes_on_managed_stale_and_unrelated_entries() {
    let sbx = Sandbox::new("nsis-guard-pass");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/recordly-1.4.3-x64.exe", b"MZ installer");
    // ① 自家托管目录之内的安装(覆盖升级路径):真目录,在 module_dir 之下
    let managed = tree.module_dir().join("1.4.2").join("Recordly");
    std::fs::create_dir_all(&managed).unwrap();
    // ② 卸载表残留指向已消失目录:不构成证据
    let stale = sbx.root.join("Users").join("me").join("Gone");
    // ③ 别的软件装在托管根之外:DisplayName 不匹配,与本次无关
    let unrelated = sbx.root.join("Programs").join("OtherRecordly");
    std::fs::create_dir_all(&unrelated).unwrap();
    let fake = Fake::new().entries(vec![
        registry_entry("{OWN}", "Recordly", Some(&managed.to_string_lossy())),
        registry_entry("{STALE}", "Recordly", Some(&stale.to_string_lossy())),
        registry_entry(
            "{OTHER}",
            "Recordly Pro",
            Some(&unrelated.to_string_lossy()),
        ),
    ]);

    let placed = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.4.3",
        None,
        "recordly-1.4.3-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("三条都不是确定证据,不该拦: {e:?}"));
    assert!(placed.dir.join("Recordly.exe").is_file());
    assert_eq!(fake.cmd_lines().len(), 1);
    assert_eq!(fake.guard_calls(), 1);
}

/// 取消位在执行段**之后**才亮(msiexec 已跑完):提取产物只在中转树里,
/// 所以这一档仍是真取消 —— 零落位、零残留、销账。
#[test]
fn cancel_after_the_msi_extractor_ran_is_still_a_real_cancel_with_no_ledger() {
    let sbx = Sandbox::new("msi-late-cancel");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-1.2.7-x64.msi", MSI_BYTES);
    let cancel = Cancel::new();
    let fake = Fake::new().cancel_while_running(&cancel);

    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.7",
        None,
        "piclite-1.2.7-x64.msi",
        &cancel,
        ample_disk(),
        &fake,
    )
    .expect_err("提升到正式版本目录之前收手 = 真取消");
    assert!(matches!(err, Error::Cancelled), "得是取消档,得 {err:?}");
    assert_eq!(
        fake.argv().len(),
        1,
        "msiexec 确实跑过(取消不是没装成的借口)"
    );
    assert_eq!(
        tree.installed_dirs().unwrap().len(),
        0,
        "没提升就不该有账本行"
    );
    assert!(!sbx.scratch_exists(), "提取产物要整体回收");
    assert!(sbx.journal_clean());
}

/// 提取跑完但映像里没有目标载荷 ⇒ 按通道的失败档上屏(不是拒语、也不是成功)。
#[test]
fn msi_channel_reports_a_missing_payload_as_an_extract_failure() {
    let sbx = Sandbox::new("msi-ghost");
    let mut spec = msi_base();
    spec.process.exe = "ghost.exe".into();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-1.2.8-x64.msi", MSI_BYTES);
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.8",
        None,
        "piclite-1.2.8-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("映像里没有载荷就该失败");
    let text = err.to_string();
    assert!(text.contains("ghost.exe"), "要点名找不到的文件: {text}");
    assert_eq!(fake.argv().len(), 1, "失败发生在进程跑完之后,不是没跑");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

/// 系统区直写也要被边界闸拦下:`layout.tree_prefix` 拼出一个绝对系统路径时,
/// 落位目录折不出托管根 ⇒ 拒(数据面/spec 面都不许决定写哪儿)。
#[test]
fn a_system_area_landing_path_from_the_spec_is_refused() {
    let sbx = Sandbox::new("sysarea");
    let mut spec = msi_base();
    spec.layout.tree_prefix = r"..\..\..\Windows\System32\drivers\".into();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-x64.msi", MSI_BYTES);
    let fake = Fake::new();
    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.2.9",
        None,
        "piclite-x64.msi",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .expect_err("拼到系统区的落位路径必须被拒");
    assert!(err.to_string().contains("托管根"), "得说是边界闸: {err}");
    assert!(
        !std::path::Path::new(r"C:\Windows\System32\drivers\1.2.9").exists(),
        "系统区里绝不能被写出目录"
    );
    assert!(!sbx.scratch_exists());
    assert!(fake.argv().is_empty());
}

/// 取消面与 `installctl` 的登记表对齐:开单上牌 → 按模块取消 → 位一路传到通道 →
/// 摘牌之后再点取消必须返回 false(红线:不许代答"取消成功")。
#[test]
fn the_channel_reads_the_installctl_ticket_and_never_fakes_a_cancel() {
    let sbx = Sandbox::new("ctl");
    let spec = msi_base();
    let tree = sbx.tree(&spec);
    let msi = sbx.package("downloads/piclite-1.3.1-x64.msi", MSI_BYTES);
    let fake = Fake::new();
    let ticket = bg_app::installctl::begin(spec.id);
    assert!(bg_app::installctl::has(spec.id), "开单就该在牌");
    assert!(bg_app::installctl::cancel(spec.id), "在跑的单必须取消得动");

    let err = install_by_channel(
        &tree,
        &spec,
        &msi,
        "1.3.1",
        None,
        "piclite-1.3.1-x64.msi",
        &ticket.cancel,
        ample_disk(),
        &fake,
    )
    .expect_err("取消位要一路传到通道");
    assert!(matches!(err, Error::Cancelled), "得是取消档,得 {err:?}");
    assert!(fake.argv().is_empty(), "取消之后不得起进程");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());

    drop(ticket);
    assert!(!bg_app::installctl::has(spec.id), "Ticket 的 Drop 负责摘牌");
    assert!(
        !bg_app::installctl::cancel(spec.id),
        "没在跑的单不能报「取消成功」(假回执正是这条判据要禁的)"
    );
}

/// 含空格与中文的托管路径:`/D=` 仍是末位、路径仍不带引号(NSIS 两条反直觉硬约束)。
#[test]
fn nsis_command_line_keeps_the_target_last_and_unquoted_for_paths_with_spaces() {
    let sbx = Sandbox::new("nsis 空格 中文");
    let spec = nsis_base();
    let tree = sbx.tree(&spec);
    let installer = sbx.package("downloads/我的 recordly-1.4.4-x64.exe", b"MZ installer");
    let fake = Fake::new();
    let placed = install_by_channel(
        &tree,
        &spec,
        &installer,
        "1.4.4",
        None,
        "recordly-1.4.4-x64.exe",
        &Cancel::new(),
        ample_disk(),
        &fake,
    )
    .unwrap_or_else(|e| panic!("含空格与中文的路径必须照样能装,得 {e:?}"));

    let cmd = &fake.cmd_lines()[0];
    let target = fake.targets()[0].clone();
    assert!(
        target.to_string_lossy().contains(' ') && target.to_string_lossy().contains("中文"),
        "夹具路径本身要带上空格与中文才有意义: {target:?}"
    );
    assert!(
        cmd.ends_with(&format!("/D={}", target.display())),
        "末位裸路径: {cmd}"
    );
    assert_eq!(
        *cmd,
        format!("\"{}\" /S /D={}", installer.display(), target.display()),
        "只有安装包侧带引号"
    );
    assert_eq!(
        cmd.matches('"').count(),
        2,
        "整条命令行只该有安装包那对引号"
    );
    assert!(placed.dir.join("Recordly.exe").is_file());
}
