//! 「导入本机已装副本」链的验收闸(D52 批 B)。
//!
//! 钉住的每一条都对应 `crates/bg-app/src/importctl.rs` 头注里的判据:
//! ①运行中拒(且什么都没复制)②源侧三档各自成形且零写盘 ③同名已存在拒、**不覆盖**
//! ④成功路径的账本行与 `current_version` 同源 ⑤拿不到版本时落 `imported-<sha256 前 12>`
//! ⑥复制段中途失败零残留 ⑦源树里的重解析点不跟随、不越界 ⑧源侧只读(原件一根手指都不碰)。
//!
//! 夹具纪律(档案 #146):需要"有版本资源的真 PE"时**用系统 DLL 本体**,不照实现反推
//! 合成字节;合成形状的回归位在 `importctl.rs` 的单元测试里(那里有真机对照同一条)。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use bg_app::importctl::{self, ImportOutcome, ImportRequest, SourceRefusal};
use bg_app::Core;
use bg_artifact::journal::{Journal, Op};
use bg_artifact::spec::{Layout, ProcessRule, Spec};
use bg_artifact::tree::Tree;
use bg_artifact::Cancel;

const ANCHOR: &str = "FlClash.exe";
/// 源目录里"上一轮的旧账本":导入必须重写它,不跟着搬进托管根。
const STALE_LEDGER: &[u8] = br#"{"version":"stale-forged"}"#;

/// 合成 spec(只为钉引擎形状:前缀 / 锚点 / 进程名 / 必含件)。
/// `Tree<'a>` 借任意生命周期,所以夹具留在调用方的栈上就够,不需要 'static。
fn spec(id: &'static str, prefix: &str, proc_name: &str, required: Vec<String>) -> Spec {
    Spec {
        id,
        name_cn: id,
        layout: Layout {
            tree_prefix: prefix.to_string(),
            anchor: ANCHOR.to_string(),
            fallback: None,
            required,
            anchor_at_root: false,
        },
        process: ProcessRule {
            exe: proc_name.to_string(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn core_for(root: &Path) -> Arc<Core> {
    let (router, _rx) = bg_rpc::Router::new(16);
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: root.join("versions"),
        data_root: root.join("data"),
        state_root: root.join("state"),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(AtomicBool::new(false)),
    })
}

fn sandbox(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bgimp_{}_{}", tag, nanos));
    fs::create_dir_all(dir.join("versions")).unwrap();
    dir
}

/// 一份**真**带版本资源的 PE(系统 DLL 原样改名当"机主已装的主程序")。
/// 拿不到就跳过 —— 这一档要的是真实资源布局,不是我自己画的形状。
fn real_pe_bytes() -> Option<Vec<u8>> {
    let root = std::env::var("SystemRoot").ok()?;
    let dll = Path::new(&root).join("System32").join("user32.dll");
    fs::read(&dll).ok()
}

fn is_plain_version(s: &str) -> bool {
    let mut segs = 0usize;
    !s.is_empty()
        && s.split('.').all(|p| {
            let ok = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            if ok {
                segs += 1
            }
            ok
        })
        && (2..=4).contains(&segs)
}

fn names_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// ④:成功路径(上游自带真版本号的一档)—— 版本令牌、目录命名、账本行、
/// `current_version` 四条必须是同一件事;首版自动成为使用版本(N24 契约)。
#[test]
fn imported_plain_version_lands_in_ledger_and_current_pointer() {
    let root = sandbox("plain");
    // 官方包名形态(hanxi airsnip manager.go:487-499 的名字嗅探档):PE 里没有版本资源,
    // 但目录名自带 0.7.0 ⇒ 用真版本,不退哈希档、更不编一个版本
    let src = root.join("airsnip-v0.7.0-win-x64");
    fs::create_dir_all(src.join("docs")).unwrap();
    fs::write(
        src.join(ANCHOR),
        "这不是 PE,所以版本只能从名字来".as_bytes(),
    )
    .unwrap();
    fs::write(src.join("docs").join("LICENSE"), b"GPL").unwrap();

    let s = spec("bgplain", "bgplain_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    let (version, dir) = match &out {
        ImportOutcome::Imported { version, dir, .. } => (version.clone(), dir.clone()),
        other => panic!("应当导入成功,实得 {other:?}"),
    };
    assert_eq!(version, "0.7.0", "上游拿得到真版本就该用它");
    assert_eq!(
        dir.file_name().map(|n| n.to_string_lossy().into_owned()),
        Some("bgplain_0.7.0".to_string()),
        "目录名 = tree::installed_dir_name(前缀 + 版本原文),没有第二份规则"
    );
    // 账本行 ⇄ 版本表 ⇄ current_version 同源
    let metas = tree.list().expect("读账本");
    assert_eq!(metas.len(), 1, "只该多出一条账:{}", metas.len());
    assert_eq!(metas[0].version, version);
    assert_eq!(tree.current_version().unwrap().as_deref(), Some("0.7.0"));
    assert_eq!(
        tree.installed_dirs().unwrap()[0]
            .1
            .file_name()
            .unwrap()
            .to_string_lossy(),
        "bgplain_0.7.0"
    );
    assert!(
        metas[0].imported,
        "导入档必须置 imported=true(非下载链标记)"
    );
    assert_eq!(
        metas[0].exe.to_string_lossy(),
        ANCHOR,
        "账本 exe 取盘上真名"
    );
    assert_eq!(
        metas[0].digest, None,
        "本地导入没有上游声明可核,digest 必须留空"
    );
    assert_eq!(
        metas[0].origin.len(),
        64,
        "origin = 主程序 sha256 摘要(与安装链同口径)"
    );
    assert_eq!(
        fs::read_to_string(tree.module_dir().join("active.txt"))
            .ok()
            .as_deref(),
        Some("0.7.0"),
        "没有任何版本时,第一个到手的版本默认=使用版本"
    );
    // 设过使用版本之后再导一版:active 指针不许被导入悄悄换掉
    let src2 = root.join("second-9.9.9");
    fs::create_dir_all(&src2).unwrap();
    fs::write(src2.join(ANCHOR), b"second copy, different bytes").unwrap();
    let out2 = importctl::import_tree(&tree, &src2, &Cancel::new());
    assert_eq!(
        out2.version(),
        Some("9.9.9"),
        "第二笔也该拿到真版本:{out2:?}"
    );
    assert_eq!(
        tree.current_version().unwrap().as_deref(),
        Some("0.7.0"),
        "导入不改用户已经选定的使用版本"
    );
    let _ = fs::remove_dir_all(&root);
}

/// ⑥⑧:成功路径的**盘上事实**(拿一份真 PE 当主程序,顺带钉住"原件未改动"
/// 与"黑名单件不进托管根")。系统 DLL 的 FileVersion 实测带构建注脚
/// ("10.0.22621.2215 (WinBuild.160101.0800)"),形状闸会把它退回哈希档 ——
/// 这一档钉的是整条落位形状,不钉具体版本串。
#[test]
fn imported_copy_lands_clean_and_leaves_original_untouched() {
    let Some(exe_bytes) = real_pe_bytes() else {
        eprintln!("跳过:拿不到带版本资源的真 PE 夹具");
        return;
    };
    let root = sandbox("ok");
    let src = root.join("src");
    fs::create_dir_all(src.join("data")).unwrap();
    fs::write(src.join(ANCHOR), &exe_bytes).unwrap();
    fs::write(src.join("data").join("geo.dat"), b"geo").unwrap();
    // 上一轮的旧账本 + 黑名单件(临时/锁/系统垃圾):都不该跟着搬进托管根
    fs::write(src.join("meta.json"), STALE_LEDGER).unwrap();
    fs::write(src.join("db.sqlite-wal"), b"wal").unwrap();
    fs::write(src.join("desktop.ini"), b"ini").unwrap();

    let s = spec("bgsucc", "bgsucc_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    let (version, dir, bytes) = match &out {
        ImportOutcome::Imported {
            version,
            dir,
            bytes,
        } => (version.clone(), dir.clone(), *bytes),
        other => panic!("应当导入成功,实得 {other:?}"),
    };
    assert!(
        is_plain_version(&version) || version.starts_with("imported-"),
        "版本令牌只有两档,实得 {version:?}"
    );
    assert_eq!(
        dir.file_name().map(|n| n.to_string_lossy().into_owned()),
        Some(format!("bgsucc_{version}"))
    );
    assert!(dir.join(ANCHOR).exists(), "主程序必须落在版本目录根部");
    assert_eq!(
        dir.join(ANCHOR).metadata().unwrap().len(),
        exe_bytes.len() as u64
    );
    assert!(
        dir.join("data").join("geo.dat").exists(),
        "子目录要整体搬进来"
    );
    assert!(!dir.join("db.sqlite-wal").exists(), "wal 是上游运行期垃圾");
    assert!(
        !dir.join("desktop.ini").exists(),
        "desktop.ini 是 shell 垃圾"
    );
    assert!(bytes >= exe_bytes.len() as u64, "回执字节数至少含主程序");
    // 账本是本单重写的,不是从源目录抄来的
    let meta: bg_artifact::tree::Meta =
        bg_kernel::jsonstore::load_json(&dir.join("meta.json")).unwrap();
    assert_eq!(meta.version, version);
    assert!(meta.imported);
    assert_eq!(meta.origin.len(), 64);
    // 兜底令牌也在版本表里(读侧 `is_imported_token` 认它),账本行与 current_version 同源
    assert_eq!(
        tree.list()
            .unwrap()
            .iter()
            .map(|m| m.version.as_str())
            .collect::<Vec<_>>(),
        vec![version.as_str()],
        "盘上落位了,版本表就必须看得见"
    );
    assert_eq!(
        tree.current_version().unwrap().as_deref(),
        Some(version.as_str())
    );
    // 源侧只读:导入是复制,原件目录一个字节都不能少
    assert!(src.join(ANCHOR).exists() && src.join("meta.json").exists());
    assert_eq!(fs::read(src.join("meta.json")).unwrap(), STALE_LEDGER);
    assert!(src.join("data").join("geo.dat").exists());
    // 事务收摊:中转区与 journal 都不该留着本单的痕迹
    let ch = root.join("versions").join(".channels");
    assert!(
        !ch.exists() || fs::read_dir(&ch).map(|d| d.count()).unwrap_or(0) == 0,
        "落位成功后 .channels 里不该有本单的中转树"
    );
    let j = Journal::open(&root.join("versions")).unwrap();
    assert!(j.ops.is_empty(), "成功落位后 journal 不该留未提交事务");
    let _ = fs::remove_dir_all(&root);
}
/// ⑤:PE 里没有版本资源 → 退 `imported-<sha256 前 12 hex>`,同内容必同版本;
/// 账本的 `origin` 仍存完整摘要(短令牌丢了信息,账本不丢)。
#[test]
fn version_falls_back_to_content_hash_token() {
    let root = sandbox("hash");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    // b"abc" 不是 PE,而它的 sha256 是标准向量:ba7816bf8f01cfea...
    fs::write(src.join(ANCHOR), b"abc").unwrap();
    let s = spec("bghash", "bghash_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    let version = match &out {
        ImportOutcome::Imported { version, dir, .. } => {
            assert_eq!(
                dir.file_name().map(|n| n.to_string_lossy().into_owned()),
                Some(format!("bghash_{version}"))
            );
            version.clone()
        }
        other => panic!("哈希兜底档也该落位成功,实得 {other:?}"),
    };
    assert_eq!(
        version, "imported-ba7816bf8f01",
        "兜底档 = imported-<sha256 前 12>"
    );
    let meta: bg_artifact::tree::Meta =
        bg_kernel::jsonstore::load_json(&root.join("versions").join(&version).join("meta.json"))
            .or_else(|_| {
                bg_kernel::jsonstore::load_json(
                    &tree
                        .module_dir()
                        .join(format!("bghash_{version}"))
                        .join("meta.json"),
                )
            })
            .unwrap();
    assert_eq!(
        meta.origin,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert!(meta.imported);
    let _ = fs::remove_dir_all(&root);
}

/// ②:源侧四档各自成形,且每一档之后托管根里都没多出任何东西。
#[test]
fn source_refusals_are_distinct_and_write_nothing() {
    let root = sandbox("src");
    let s = spec("bgsrc", "bgsrc_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let cancel = Cancel::new();

    // 不存在
    let out = importctl::import_tree(&tree, &root.join("nope"), &cancel);
    assert!(
        matches!(
            out,
            ImportOutcome::RefusedSource(SourceRefusal::NotFound(_))
        ),
        "路径不存在该走 NotFound,实得 {out:?}"
    );
    assert!(
        out.message(&s).contains("源目录不存在"),
        "{}",
        out.message(&s)
    );

    // 指到了文件上
    let file = root.join("afile.txt");
    fs::write(&file, b"x").unwrap();
    let out = importctl::import_tree(&tree, &file, &cancel);
    assert!(
        matches!(
            out,
            ImportOutcome::RefusedSource(SourceRefusal::NotDirectory(_))
        ),
        "指到文件该走 NotDirectory,实得 {out:?}"
    );
    assert!(out.message(&s).contains("不是目录"));

    // 空目录
    let empty = root.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let out = importctl::import_tree(&tree, &empty, &cancel);
    assert!(
        matches!(out, ImportOutcome::RefusedSource(SourceRefusal::Empty(_))),
        "空目录该走 Empty,实得 {out:?}"
    );
    assert!(out.message(&s).contains("空"));

    // 有内容但没有锚点(主程序)
    let noexe = root.join("noexe");
    fs::create_dir_all(&noexe).unwrap();
    fs::write(noexe.join("readme.txt"), b"hi").unwrap();
    let out = importctl::import_tree(&tree, &noexe, &cancel);
    match &out {
        ImportOutcome::RefusedSource(SourceRefusal::NoAnchor { anchor, .. }) => {
            assert_eq!(anchor, ANCHOR);
        }
        other => panic!("缺主程序该走 NoAnchor,实得 {other:?}"),
    }
    assert!(out.message(&s).contains(ANCHOR), "话术要点名缺哪个文件");

    for _ in 0..1 {
        assert!(
            !tree.module_dir().exists(),
            "源侧拒绝不许在托管根里留下任何目录:{}",
            tree.module_dir().display()
        );
    }
    let _ = fs::remove_dir_all(&root);
}

/// ③:同名版本已存在 → 拒,且**不覆盖**已有目录里的任何东西。
#[test]
fn existing_version_is_refused_and_never_overwritten() {
    let root = sandbox("dup");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join(ANCHOR), b"abc").unwrap(); // 哈希兜底档:版本串确定
    let s = spec("bgdup", "bgdup_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let cancel = Cancel::new();
    let first = match importctl::import_tree(&tree, &src, &cancel) {
        ImportOutcome::Imported { dir, version, .. } => (dir, version),
        other => panic!("第一笔导入该成功,实得 {other:?}"),
    };
    // 机主/上一轮在落位目录里放了东西:拒装时必须原地不动
    fs::write(first.0.join("USER-MARKER.txt"), b"keep me").unwrap();
    let before = names_in(&first.0);

    let again = importctl::import_tree(&tree, &src, &cancel);
    match &again {
        ImportOutcome::Failed(msg) => {
            assert!(msg.contains("已安装"), "要说清是撞了同名版本:{msg}");
            assert!(msg.contains("请先卸载再导入"), "话术要给下一步:{msg}");
        }
        other => panic!("同版本再导入必须拒,实得 {other:?}"),
    }
    assert_eq!(
        names_in(&first.0),
        before,
        "已存在的版本目录一个条目都不许多/少"
    );
    assert_eq!(
        fs::read(first.0.join("USER-MARKER.txt")).unwrap(),
        b"keep me",
        "不覆盖 = 已落位的目录保持原样"
    );
    // 落位目录只能有一份同名(盘上数一次、版本表数一次:哈希兜底令牌自
    // `tree::is_imported_token` 起在版本表里也看得见,两侧必须同数)
    let placed: Vec<String> = names_in(&tree.module_dir())
        .into_iter()
        .filter(|n| n.starts_with("bgdup_"))
        .collect();
    assert_eq!(placed.len(), 1, "不该出现第二份同名落位:{placed:?}");
    assert_eq!(
        tree.installed_dirs().unwrap().len(),
        1,
        "版本表也只该有一条同名账"
    );
    let _ = fs::remove_dir_all(&root);
}

/// ①:实例在场(自有或 external)→ RefusedRunning,且**一个字节都没复制**。
#[test]
fn running_module_is_refused_before_any_copy() {
    let root = sandbox("run");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let exe_bytes = real_pe_bytes().unwrap_or_else(|| b"abc".to_vec());
    fs::write(src.join(ANCHOR), &exe_bytes).unwrap();

    // 在场判据用"本测试进程自己的映像名":它一定活着,于是不必真去拉起一个上游进程
    // 就能钉住这一档(判据源与 Guard::external_pids 同一个:按名快照 + 逐个复核存活)。
    let me = std::env::current_exe().unwrap();
    let name = Path::new(&me)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap();
    let s = spec("bgrun", "bgrun_", &name, vec![]);
    let core = core_for(&root);
    assert!(
        importctl::live_instance(&core, &s).is_some(),
        "同名进程判据必须认得出本测试进程在跑"
    );
    let out = importctl::import_spec(&core, &s, &src);
    assert!(matches!(out, ImportOutcome::RefusedRunning), "实得 {out:?}");
    assert!(
        out.message(&s).contains("请先退出再导入"),
        "{}",
        out.message(&s)
    );
    let tree = Tree::open(core.versions_root.clone(), &s);
    assert!(
        !tree.module_dir().exists(),
        "运行中拒绝必须发生在任何写盘之前:{}",
        tree.module_dir().display()
    );
    assert!(src.join(ANCHOR).exists(), "原件不许被动");
    // 登记表同样不能挂着这一单(Ticket 的 Drop 负责摘牌)
    assert!(
        !importctl_inflight("bgrun"),
        "import_spec 返回后取消位登记表该摘牌"
    );
    let _ = fs::remove_dir_all(&root);
}

fn importctl_inflight(module: &str) -> bool {
    bg_app::installctl::has(module)
}

/// 形态闸:包渠道(MSIX)模块不走导入链 —— 判据是**形态**,不是"anchor 空所以碰巧找不到"。
#[test]
fn package_channel_modules_are_refused_by_form() {
    use bg_artifact::spec::{InstallChannel, InstalledProof, Msix, PackageIdentity, Residue};
    let root = sandbox("msix");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    // 源目录摆成"看着能导"的样子:锚点文件在场,照样必须按形态拒
    fs::write(src.join(ANCHOR), b"abc").unwrap();
    let mut s = spec("bgpack", "bgpack_", ANCHOR, vec![]);
    s.install_channel = InstallChannel::Msix(Msix {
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
    });
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    match &out {
        ImportOutcome::Failed(msg) => {
            assert!(msg.contains("包渠道"), "话术要说是形态不对:{msg}");
            assert!(msg.contains("安装"), "话术要给该走哪条路:{msg}");
        }
        other => panic!("包渠道模块必须按形态拒手,实得 {other:?}"),
    }
    assert!(!tree.module_dir().exists(), "形态拒必须发生在任何写盘之前");
    let _ = fs::remove_dir_all(&root);
}

/// 声明面缺件(spec 没填 anchor)要说成配置问题,不许伪装成"源目录里找不到"。
#[test]
fn spec_without_anchor_is_refused_as_declaration_gap() {
    let root = sandbox("noanchor");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join(ANCHOR), b"abc").unwrap();
    let mut s = spec("bgnanchor", "bgnanchor_", ANCHOR, vec![]);
    s.layout.anchor = String::new(); // 声明面缺件:锚点没填
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    match &out {
        ImportOutcome::Failed(msg) => assert!(msg.contains("layout.anchor"), "{msg}"),
        other => panic!("锚点未声明该如实拒手,实得 {other:?}"),
    }
    assert!(!tree.module_dir().exists());
    let _ = fs::remove_dir_all(&root);
}

/// ⑥:复制段中途失败(源里有个被别的句柄独占的文件)→ 整笔回滚:
/// 落位目录、中转树、版本账、journal 都不留痕迹,原件仍在。
#[cfg(windows)]
#[test]
fn failure_midway_leaves_no_residue() {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    let Some(exe_bytes) = real_pe_bytes() else {
        eprintln!("跳过:拿不到真 PE 夹具");
        return;
    };
    let root = sandbox("fail");
    let src = root.join("src");
    fs::create_dir_all(src.join("libs")).unwrap();
    fs::write(src.join(ANCHOR), &exe_bytes).unwrap();
    let locked_path = src.join("libs").join("big.dll");
    fs::write(&locked_path, vec![7u8; 4096]).unwrap();
    // share_mode(0):除这个句柄外谁都别想再打开它 ⇒ 复制必败(真实场景 = 上游正在跑)
    let locked = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&locked_path)
        .expect("独占打开夹具文件");

    let s = spec("bgfail", "bgfail_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    drop(locked);
    assert!(
        matches!(out, ImportOutcome::Failed(_)),
        "复制必败并如实回执,实得 {out:?}"
    );
    assert!(
        !tree.module_dir().exists(),
        "失败零残留:本单新建的模块目录该一并摘掉"
    );
    let scratch = root
        .join("versions")
        .join(".channels")
        .join(format!("bgfail-{}-import", out.version().unwrap_or("")));
    assert!(!scratch.exists(), "中转树必须回收:{}", scratch.display());
    let leftovers = names_in(&root.join("versions").join(".channels"));
    assert!(
        leftovers.is_empty(),
        "失败后 .channels 不该留下条目:{leftovers:?}"
    );
    assert!(
        tree.installed_dirs().unwrap().is_empty(),
        "失败的导入不许上账"
    );
    let j = Journal::open(&root.join("versions")).unwrap();
    for op in &j.ops {
        // 非取消的失败**故意留账**给下次启动 recover(与 Tree::install 同纪律);
        // 但账上那条路径必须已经不存在,否则 recover 之外还有半件躺在盘上。
        let staging = match op {
            Op::Unpacking { staging, .. } | Op::Committing { staging, .. } => staging.clone(),
        };
        assert!(
            !staging.exists(),
            "journal 记的 {} 已被回收才允许留账",
            staging.display()
        );
    }
    assert!(src.join(ANCHOR).exists() && src.join("libs").join("big.dll").exists());
    let _ = fs::remove_dir_all(&root);
}

/// ⑦:源树里的符号链接/junction 一律不跟随,并且**落点永远在托管根内**。
#[cfg(windows)]
#[test]
fn reparse_point_in_source_is_refused_and_escapes_nothing() {
    let root = sandbox("link");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join(ANCHOR), b"abc").unwrap();
    // 链出去的那个目录在托管根之外,且导完必须还是空的
    let outside = root.join("outside-secret");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("private.dat"), "机主的隐私".as_bytes()).unwrap();
    let link = src.join("logs");
    make_dir_link(&link, &outside).expect("本机造不出链接/junction");

    let s = spec("bglink", "bglink_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let out = importctl::import_tree(&tree, &src, &Cancel::new());
    match &out {
        ImportOutcome::RefusedSource(SourceRefusal::Reparse(p)) => {
            assert!(p.ends_with("logs"), "话术要点名是哪一条:{}", p.display())
        }
        other => panic!("源树里有重解析点必须整笔拒,实得 {other:?}"),
    }
    let msg = out.message(&s);
    assert!(msg.contains("符号链接") || msg.contains("重解析"), "{msg}");
    assert!(!tree.module_dir().exists(), "拒绝必须发生在写盘之前");
    // 越界面两头都钉:链出去的目录内容没被动,托管根里也没多出对应物
    assert_eq!(names_in(&outside), vec!["private.dat".to_string()]);
    let outside_clone = tree.module_dir().join("bglink_0.0.0").join("logs");
    assert!(!outside_clone.exists());

    // 另一档:含主程序的那层**包装目录本身**是个链出去的门 —— 跟随它就是替机主抄另一棵树。
    // 前缀取空串(airsnip 的真形制):`locate_anchor` 的单层收割不看名字,才轮得到这扇门。
    let real = root.join("pkg-real");
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join(ANCHOR), b"abc").unwrap();
    let wrapped = root.join("wrapped");
    fs::create_dir_all(&wrapped).unwrap();
    make_dir_link(&wrapped.join("pkg"), &real).expect("本机造不出链接/junction");
    let swrap = spec("bgwrap", "", ANCHOR, vec![]);
    let treewrap = Tree::open(root.join("versions"), &swrap);
    let out = importctl::import_tree(&treewrap, &wrapped, &Cancel::new());
    assert!(
        matches!(out, ImportOutcome::RefusedSource(SourceRefusal::Reparse(_))),
        "包装层是重解析点必须整笔拒,实得 {out:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// Windows 下造一个"目录指向别处"的条目:真符号链接要特权(开发者模式),
/// junction 不要 —— 两条通道都试一遍,都失败就明确报出来(而不是静默跳过判据)。
#[cfg(windows)]
fn make_dir_link(link: &Path, target: &Path) -> Result<(), String> {
    if std::os::windows::fs::symlink_dir(target, link).is_ok() {
        return Ok(());
    }
    let out = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .map_err(|e| format!("mklink 起不来: {e}"))?;
    if link.exists() {
        return Ok(());
    }
    Err(format!(
        "本机既建不出符号链接也建不出 junction:{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

/// 自我导入闸:机主把上一次导入的落位目录当成"本机原件"再导一次 → 拒(那已经是托管根里的账)。
#[test]
fn refuses_importing_from_inside_managed_root() {
    let root = sandbox("self");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join(ANCHOR), b"abc").unwrap();
    let s = spec("bgself", "bgself_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let cancel = Cancel::new();
    let placed = match importctl::import_tree(&tree, &src, &cancel) {
        ImportOutcome::Imported { dir, .. } => dir,
        other => panic!("第一笔该成功,实得 {other:?}"),
    };
    let out = importctl::import_tree(&tree, &placed, &cancel);
    assert!(
        matches!(
            out,
            ImportOutcome::RefusedSource(SourceRefusal::InsideManaged(_))
        ),
        "托管根之内的源必须拒,实得 {out:?}"
    );
    assert!(out.message(&s).contains("托管根"), "{}", out.message(&s));
    let _ = fs::remove_dir_all(&root);
}

/// 取消档:位亮 = 什么都不落,回执以「已取消」开头(泵按这个前缀分"取消"与"故障")。
#[test]
fn cancelled_ticket_reports_cancel_not_failure() {
    let root = sandbox("cancel");
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join(ANCHOR), b"abc").unwrap();
    let s = spec("bgcancel", "bgcancel_", ANCHOR, vec![]);
    let tree = Tree::open(root.join("versions"), &s);
    let cancel = Cancel::new();
    cancel.cancel();
    let out = importctl::import_tree(&tree, &src, &cancel);
    let msg = match &out {
        ImportOutcome::Failed(m) => m.clone(),
        other => panic!("取消该折进 Failed 档并以「已取消」开头,实得 {other:?}"),
    };
    assert!(
        msg.starts_with(bg_artifact::Error::CANCELLED_PREFIX),
        "泵的前缀判据依赖这一句:{msg}"
    );
    assert!(!tree.module_dir().exists());
    let _ = fs::remove_dir_all(&root);
}

/// 注册表面:未登记模块与"不是托管模块"都如实拒手(宁拒不假)。
#[test]
fn import_resolves_spec_through_registry() {
    let root = sandbox("reg");
    let core = core_for(&root);
    let out = importctl::import(
        &core,
        &ImportRequest {
            module_id: "no-such-module",
            source: root.join("src"),
        },
    );
    match &out {
        ImportOutcome::Failed(m) => assert!(m.contains("未登记模块"), "{m}"),
        other => panic!("未登记模块必须拒,实得 {other:?}"),
    }
    let _ = fs::remove_dir_all(&root);
}
