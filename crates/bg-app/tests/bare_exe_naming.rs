//! 裸 EXE 交付形态的**落盘名**判据(批 B rufus 型:上游资产逐版改名)。
//!
//! 钉住三件事,一件都不能松:
//! 1. **逐版改名的资产能装上**:`rufus-4.16p.exe` 按定名落成 `rufus.exe`,于是
//!    `layout.anchor`(已装真相)、`meta.exe`(账本)、`Tree::current_exe()`(启动面)
//!    三处指向同一个盘上文件 —— 改造前这条在装配根就被那句拒语挡死,任何多版本都装不上;
//! 2. **最低防线一字不松**:缺 PE 魔数的载荷(HTML 错误页 / zip 冒充)照拒、零账本、零残留;
//! 3. **anchor 全等形制行为不变**:上游每版同名(douzy 型 `Setup-2.7.0.exe`)以及**没声明
//!    定名**(`process.exe` 为空)的 spec,落盘名仍是资产原名 —— 这条通路没有被改出新语义。
//!
//! 另加两条反纵容闸:定名与锚点不符仍拒(不是"什么名字都收")、定名带路径仍拒(托管根仍是边界)。
//!
//! 离线纪律:全程零真进程、零注册表(`InstallerExec` 假档一旦被打招呼就红),夹具在临时目录
//! 自造自清,绝不碰机主的 `versions/`。

#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use bg_app::bootstrap::{install_by_channel, InstallerExec};
use bg_artifact::fetch;
use bg_artifact::spec::{
    AssetRule, InstallChannel, InstalledProof, InstallerLaunch, Layout, ProcessRule, Quirks,
    RadarPolicy, Residue, Source, Spec, UpdateRule,
};
use bg_artifact::tree::Tree;
use bg_artifact::Cancel;
use bg_win32::{msiexec, nsis};

/// 有 MZ 魔数的假载荷(裸 EXE 通路的最低断言只看头两字节,内容不必是真 PE)。
const EXE_BYTES: &[u8] = b"MZ\x90\x00 rufus portable payload bytes";
/// 真 zip 的魔数载荷(PK\x03\x04 = 本地文件头):改名成 `*.exe` 也不许被记成已装。
const ZIP_BYTES: &[u8] = b"PK\x03\x04\x14\x00\x00\x00 zip disguised as exe";
const HTML_BYTES: &[u8] = b"<html>404 not found</html>";

// ── 夹具 ──────────────────────────────────────────────────────────────────

/// rufus 型:资产逐版改名,锚点/定名是与版本无关的 `rufus.exe`,已装真相 = DirAnchor。
fn renamed_spec() -> Spec {
    bare_exe_spec("naming-renamed", "rufus.exe", "rufus.exe")
}

/// 裸 EXE 交付形态的通用骨架:锚点与定名各给一份(两条款就是要分开钉)。
fn bare_exe_spec(id: &'static str, anchor: &str, process_exe: &str) -> Spec {
    Spec {
        id,
        name_cn: "落盘名夹具",
        source: Source::None,
        asset: AssetRule::InstallerOnly {
            pattern: "*.exe".into(),
        },
        layout: Layout {
            anchor: anchor.into(),
            ..Default::default()
        },
        process: ProcessRule {
            exe: process_exe.into(),
            ..Default::default()
        },
        update: UpdateRule {
            radar: RadarPolicy::StableOnly,
            strip_suffixes: vec![],
        },
        quirks: Quirks::default(),
        install_channel: InstallChannel::InstallerLaunch(InstallerLaunch {
            proof: InstalledProof::DirAnchor,
            hosts_process: true,
            requires_elevation: false,
            residue: Residue::DirOnly,
            launch_args: String::new(),
            require_pe_magic: true,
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
            std::env::temp_dir().join(format!("bgbarename_{tag}_{}_{nanos}", std::process::id()));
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
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn ample_disk() -> fetch::DiskBudget {
    fetch::DiskBudget::for_download(Some(u64::MAX / 4), 4_096)
}

/// 裸 EXE 通路的执行面替身:它**一次都不该**起子进程或读注册表,招呼一次就记一笔。
#[derive(Default)]
struct NoExec {
    calls: AtomicUsize,
}

impl NoExec {
    fn hit(&self) {
        self.calls.fetch_add(1, Ordering::SeqCst);
    }
    fn total(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl InstallerExec for NoExec {
    fn msi_extract(
        &self,
        msi: &Path,
        _stage: &Path,
        _exe: &str,
    ) -> std::result::Result<PathBuf, msiexec::MsiError> {
        self.hit();
        Err(msiexec::MsiError::NotFound {
            label: msiexec::LABEL_MSI,
            path: msi.to_path_buf(),
        })
    }
    fn nsis_install(&self, installer: &Path, _target: &Path) -> Result<(), nsis::NsisError> {
        self.hit();
        Err(nsis::NsisError::NotFound {
            label: "nsis",
            path: installer.to_path_buf(),
        })
    }
    fn uninstall_entries(&self) -> Result<Vec<nsis::UninstallEntry>, nsis::NsisError> {
        self.hit();
        Ok(vec![])
    }
}

/// 装一版(裸 EXE 通路唯一需要的调用形状)。
fn install(
    tree: &Tree<'_>,
    spec: &Spec,
    package: &Path,
    version: &str,
    asset: &str,
    exec: &NoExec,
) -> bg_artifact::Result<bg_app::bootstrap::Placed> {
    install_by_channel(
        tree,
        spec,
        package,
        version,
        None,
        asset,
        &Cancel::new(),
        ample_disk(),
        exec,
    )
}

// ── 判据 1:逐版改名的资产按定名落位,锚点认得出「已装」──────────────────────

/// `rufus-4.16p.exe` ⇒ 落位成 `rufus.exe`,且 `DirAnchor` 三处真相同源。
#[test]
fn a_version_renamed_asset_lands_under_the_stable_name_the_anchor_recognizes() {
    let sbx = Sandbox::new("rename");
    let spec = renamed_spec();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", EXE_BYTES);
    let exec = NoExec::default();

    let placed = install(&tree, &spec, &package, "4.16", "rufus-4.16p.exe", &exec)
        .expect("逐版改名的便携单 EXE 必须能落位(批 B 全家的前置)");

    assert_eq!(
        placed.exe,
        PathBuf::from("rufus.exe"),
        "账本 exe 取定名,不取逐版改名的资产原名"
    );
    let landed = placed.dir.join("rufus.exe");
    assert!(landed.is_file(), "定名件必须在版本目录根上");
    assert!(
        !placed.dir.join("rufus-4.16p.exe").exists(),
        "不该再按交付原名落第二份(一个版本目录里一枚 exe)"
    );
    assert_eq!(std::fs::read(&landed).unwrap(), EXE_BYTES, "字节一字不改");
    // 已装真相 = DirAnchor:installed_dirs / current_version / set_active 都只认锚点
    assert_eq!(tree.installed_dirs().unwrap().len(), 1, "锚点在场才算已装");
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("4.16"));
    tree.set_active("4.16")
        .expect("锚点认得出的版本才配被设为使用版本");
    assert_eq!(meta_of(&tree).exe, PathBuf::from("rufus.exe"), "账本行同源");
    // 启动面:current_exe() = 版本目录 + process.exe,这条在改造前指向不存在的文件
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(landed.as_path())
    );
    assert!(tree.current_exe().unwrap().unwrap().is_file());
    assert_eq!(exec.total(), 0, "裸 EXE 通路不起进程、不读注册表");
    assert!(!sbx.scratch_exists(), "落位完中转区必须清空");
}

/// 多版本并列(改造前**任何**一版都装不上):两版各自目录里都是 `rufus.exe`,指针可切换。
#[test]
fn two_renamed_versions_coexist_and_the_active_pointer_switches_between_them() {
    let sbx = Sandbox::new("multi");
    let spec = renamed_spec();
    let tree = sbx.tree(&spec);
    let exec = NoExec::default();
    let p15 = sbx.package("downloads/rufus-4.15p.exe", EXE_BYTES);
    let p16 = sbx.package("downloads/rufus-4.16p.exe", b"MZ\x90\x00 newer bytes");

    let d15 = install(&tree, &spec, &p15, "4.15", "rufus-4.15p.exe", &exec)
        .expect("4.15 装得上")
        .dir;
    let d16 = install(&tree, &spec, &p16, "4.16", "rufus-4.16p.exe", &exec)
        .expect("4.16 也装得上(同锚点不同版本目录,不撞名)")
        .dir;
    assert_ne!(d15, d16);

    let rows = tree.list().unwrap();
    assert_eq!(
        rows.iter().map(|m| m.version.as_str()).collect::<Vec<_>>(),
        vec!["4.16", "4.15"],
        "两版并列且降序 = 最新在首"
    );
    assert!(
        rows.iter()
            .all(|m| m.exe.as_path() == Path::new("rufus.exe")),
        "两条账本行的 exe 都是定名: {rows:?}"
    );
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("4.16"));
    tree.set_active("4.15")
        .expect("旧版锚点在场,应当能被设为使用版本");
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("4.15"));
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(d15.join("rufus.exe").as_path()),
        "切了使用版本,启动路径必须跟着换目录(不能还指着 4.16)"
    );
}

/// 在册真 spec 走一遍:批 B 首家 rufus 的资产名逐版变,这条通路要真能把 rufus 装上。
#[test]
fn the_registered_rufus_spec_installs_a_real_portable_asset_name() {
    let sbx = Sandbox::new("real-rufus");
    let spec = bg_modules::rufus::spec();
    let tree = sbx.tree(spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", EXE_BYTES);
    let exec = NoExec::default();

    let placed = install(&tree, spec, &package, "4.16", "rufus-4.16p.exe", &exec)
        .unwrap_or_else(|e| panic!("rufus 落位应当成功,得 {e:?}"));

    assert_eq!(spec.layout.anchor, spec.process.exe, "夹具前提:锚点即定名");
    assert_eq!(placed.exe, PathBuf::from(spec.process.exe.as_str()));
    assert!(placed.dir.join(&spec.process.exe).is_file());
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("4.16"));
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(placed.dir.join(&spec.process.exe).as_path()),
        "「启动」解析出的路径必须真在盘上(Guard::new 的 install_dir 用它)"
    );
    assert_eq!(exec.total(), 0);
    assert!(!sbx.scratch_exists());
}

// ── 判据 2:最低防线仍生效 ────────────────────────────────────────────────

/// 缺 PE 魔数(上游错误页/截断残片)⇒ 拒:不记账、不残留,定名文件一个都不落。
#[test]
fn a_non_pe_payload_is_still_refused_even_under_a_stable_name() {
    let sbx = Sandbox::new("nomz");
    let spec = renamed_spec();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", HTML_BYTES);
    let exec = NoExec::default();

    let err = install(&tree, &spec, &package, "4.16", "rufus-4.16p.exe", &exec)
        .expect_err("HTML 错误页不该因为名字对得上就被记成已装");
    assert!(err.to_string().contains("PE 魔数"), "话术点名原因: {err}");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0, "拒装不留账本行");
    // 模块目录本身是事务开账前就建的(三条通路同形,改造前后一致),要点是**里面没东西**
    assert!(
        !tree.module_dir().join("4.16").exists(),
        "拒装不该留下版本目录"
    );
    assert!(!tree.module_dir().join("rufus.exe").exists());
    assert!(!sbx.scratch_exists());
    assert_eq!(exec.total(), 0);
}

/// zip 冒充 `.exe`(改名不改字节)⇒ 同一道 MZ 闸拒;定名复制不许把它洗成可执行体。
#[test]
fn a_zip_renamed_to_exe_is_still_refused() {
    let sbx = Sandbox::new("zipfake");
    let spec = renamed_spec();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", ZIP_BYTES);
    let exec = NoExec::default();

    let err = install(&tree, &spec, &package, "4.16", "rufus-4.16p.exe", &exec)
        .expect_err("zip 改名成 exe 仍不是可执行体");
    assert!(err.to_string().contains("PE 魔数"), "得是同一条防线: {err}");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!tree.module_dir().join("rufus.exe").exists());
    assert!(!sbx.scratch_exists());
}

/// 容器**资产名**冒充 exe 载荷:即便字节有 MZ(名字层闸门自证),`*.zip` 资产也不许被
/// 改名成 `rufus.exe` 落位 —— 改造前"资产名 == 锚点"顺带钉住的扩展名同族判据必须还在。
#[test]
fn a_container_asset_name_is_refused_by_name_even_with_pe_bytes_inside() {
    let sbx = Sandbox::new("containername");
    let spec = renamed_spec();
    let tree = sbx.tree(&spec);
    // 故意喂带 MZ 的字节:红在这条就只能是因为**名字**不同族,不是魔数那道闸替它背书
    let package = sbx.package("downloads/rufus-4.16.zip", EXE_BYTES);
    let exec = NoExec::default();

    let err = install(&tree, &spec, &package, "4.16", "rufus-4.16.zip", &exec)
        .expect_err("zip 资产名不该被定名复制洗成 exe");
    assert!(
        err.to_string().contains("扩展名"),
        "话术点名名字层闸: {err}"
    );
    assert_eq!(tree.installed_dirs().unwrap().len(), 0, "拒装不留账本行");
    assert!(!sbx.scratch_exists());
    assert_eq!(exec.total(), 0);
}

// ── 判据 3:anchor 全等形制行为不变(不做出新语义)─────────────────────────

/// 上游每版同名(douzy 型 `Setup-2.7.0.exe`):落盘名仍是资产原名,与改造前逐字相同。
#[test]
fn an_anchor_equal_asset_still_lands_under_its_original_name() {
    let sbx = Sandbox::new("equal");
    // 锚点 == 定名 == 资产名:这条形制的落盘名两种算法算出来是同一个串
    let spec = bare_exe_spec("naming-equal", "Setup-2.7.0.exe", "Setup-2.7.0.exe");
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/Setup-2.7.0.exe", EXE_BYTES);
    let exec = NoExec::default();

    let placed = install(&tree, &spec, &package, "2.7.0", "Setup-2.7.0.exe", &exec)
        .expect("全等形制本来就能装");
    assert_eq!(placed.exe, PathBuf::from("Setup-2.7.0.exe"), "必须原名落位");
    assert!(placed.dir.join("Setup-2.7.0.exe").is_file());
    assert_eq!(meta_of(&tree).exe, PathBuf::from("Setup-2.7.0.exe"));
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("2.7.0"));
    assert_eq!(
        tree.current_exe().unwrap().as_deref(),
        Some(placed.dir.join("Setup-2.7.0.exe").as_path())
    );
    // 大小写以盘上真名为准这条也照旧(资产名大小写与 spec 不同也只记一份)
    assert_eq!(exec.total(), 0);
    assert!(!sbx.scratch_exists());
}

/// 没声明定名(`process.exe` 为空)⇒ 仍按资产原名落位:本条通路没有被改成"必须有定名"。
#[test]
fn a_spec_without_a_stable_name_still_uses_the_asset_name() {
    let sbx = Sandbox::new("nostable");
    let spec = bare_exe_spec("naming-blank", "Setup-2.7.0.exe", "");
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/Setup-2.7.0.exe", EXE_BYTES);
    let exec = NoExec::default();

    let placed = install(&tree, &spec, &package, "2.7.0", "Setup-2.7.0.exe", &exec)
        .unwrap_or_else(|e| panic!("空定名要退回资产原名,得 {e:?}"));
    assert_eq!(placed.exe, PathBuf::from("Setup-2.7.0.exe"));
    assert_eq!(meta_of(&tree).exe, PathBuf::from("Setup-2.7.0.exe"));
    assert_eq!(tree.installed_dirs().unwrap().len(), 1);
}

/// 资产名带目录穿越:末段闸照旧生效,定名复制不改变这条边界(东西仍留在托管根内)。
#[test]
fn a_traversal_asset_name_is_still_flattened_back_into_the_managed_root() {
    let sbx = Sandbox::new("traversal");
    let spec = renamed_spec();
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", EXE_BYTES);
    let exec = NoExec::default();

    // 定名与锚点同为 rufus.exe ⇒ 落位按定名,穿越段既取不到也不被采纳
    let placed = install(
        &tree,
        &spec,
        &package,
        "4.16",
        r"..\..\..\Windows\Temp\rufus-4.16p.exe",
        &exec,
    )
    .unwrap_or_else(|e| panic!("末段合法就该落位,得 {e:?}"));
    assert_eq!(placed.exe, PathBuf::from("rufus.exe"));
    assert!(bg_win32::nsis::is_under_dir(&placed.dir, &sbx.versions()));
    assert!(!sbx.root.join("Windows").exists());
}

// ── 反纵容闸:定名不是"随便什么名字都收"──────────────────────────────────

/// 定名与锚点不符 ⇒ 仍拒(落位名必须被锚点判据认得出,这条没被放宽)。
#[test]
fn a_stable_name_that_disagrees_with_the_anchor_is_still_refused() {
    let sbx = Sandbox::new("mismatch");
    let spec = bare_exe_spec("naming-mismatch", "rufus.exe", "tool.exe");
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", EXE_BYTES);
    let exec = NoExec::default();

    let err = install(&tree, &spec, &package, "4.16", "rufus-4.16p.exe", &exec)
        .expect_err("定名与锚点分家就该拒,不许装出一版「指针认不出」的账");
    let text = err.to_string();
    assert!(text.contains("布局锚点"), "话术点名原因: {text}");
    assert!(text.contains("tool.exe"), "要说清是哪个名字不合: {text}");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
    assert_eq!(exec.total(), 0);
}

/// 定名带目录 ⇒ 拒(托管根仍是边界,不替 spec 把路径擦平)。
#[test]
fn a_stable_name_carrying_a_path_is_refused() {
    let sbx = Sandbox::new("dirname");
    let spec = bare_exe_spec("naming-dir", "tool.exe", r"sub\tool.exe");
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/tool-1.0.exe", EXE_BYTES);
    let exec = NoExec::default();

    let err = install(&tree, &spec, &package, "1.0", "tool-1.0.exe", &exec)
        .expect_err("带目录的定名不该被静默取末段后照装");
    assert!(
        err.to_string().contains("裸文件名"),
        "得点名是哪道闸拦的: {err}"
    );
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

/// 锚点为空 ⇒ 那条"宁拒不记"的拒语原封不动(本改动没有顺手放宽它)。
#[test]
fn an_empty_anchor_is_still_refused_in_words() {
    let sbx = Sandbox::new("noanchor");
    let spec = bare_exe_spec("naming-noanchor", "", "rufus.exe");
    let tree = sbx.tree(&spec);
    let package = sbx.package("downloads/rufus-4.16p.exe", EXE_BYTES);
    let exec = NoExec::default();

    let err = install(&tree, &spec, &package, "4.16", "rufus-4.16p.exe", &exec)
        .expect_err("锚点为空 = 已装真相无处可认,必须拒");
    assert!(err.to_string().contains("宁拒不记"), "话术照旧: {err}");
    assert_eq!(tree.installed_dirs().unwrap().len(), 0);
    assert!(!sbx.scratch_exists());
}

fn meta_of(tree: &Tree<'_>) -> bg_artifact::tree::Meta {
    let rows = tree.list().unwrap();
    assert_eq!(rows.len(), 1, "版本表应当只有一条账本行,得 {rows:?}");
    rows.into_iter().next().unwrap()
}
