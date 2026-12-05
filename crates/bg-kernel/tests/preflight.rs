//! C15 只读预检半条(发现/盘点/预检)的验收闸。全离线:临时目录 + 注入假根 +
//! 假外部事实(`Surfaces`),不碰机主真 APPDATA / 真注册表 / 真进程表。
//!
//! 判据 ↔ 测试对照(任务书验收清单):
//! - 只读必须可证 → `read_only_preflight_leaves_source_untouched`
//!   (跑满三步前后,源根逐文件哈希 + 长度 + mtime 逐项相等)
//! - 发现只探约定位置、约定位置不存在不扫盘 →
//!   `discover_with_absent_convention_roots_reports_none_found_without_scanning` /
//!   `full_run_only_opens_paths_under_injected_roots` /
//!   `convention_specs_ignores_relative_env_source_and_scans_nothing`
//! - 目标与源同根 → 拒 → `precheck_blocks_target_same_as_or_inside_source`
//! - 磁盘余量探不到 → 「未知」不是「够」 → `precheck_disk_unknown_is_never_enough`
//! - 源应用在场 → 「有人在写」 → `precheck_running_writer_is_someone_writing_not_green`
//! - 「没探到」≠「没人在写」 → `precheck_writer_probe_unknown_never_claims_clean`
//! - 全绿路径真实可达(防「永远悲观」的反向谎报) → `precheck_all_clear_reaches_green`
//! - 报告不含敏感正文(同一把脱敏闸) → `report_never_contains_secret_values_from_source_files`
//! - 盘点逐类:格式/条数/字节/外部引用/无法转换项 → `inventory_reports_shapes_counts_and_unconvertible_items`
//! - 两件产出:机器可读清单 + 人读摘要一行一条 →
//!   `machine_readable_json_roundtrips_and_human_lines_are_single_line`
//! - 形态判定落到标志文件(名不副实不误判) → `discover_classifies_form_by_marker_files_not_look`

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use bg_kernel::preflight::{
    self, CandidateSpec, DiskReading, InventoryLimits, MigrationPlan, Origin, Policy,
    PrecheckReport, PreflightReport, PreflightRequest, Probe, RootForm, Surfaces, WriterScan,
};
use bg_kernel::PRODUCT;
use bg_win32::volume::Space;

// ── 脚手架 ───────────────────────────────────────────────────────

static SEQ: AtomicUsize = AtomicUsize::new(0);

/// 独立临时基座(每个测试一个,互不踩踏;测试结束尽力删除)。
fn temp_base(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("bg-preflight-{tag}-{nanos}-{n}"));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("建临时基座");
    p
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("建父目录");
    }
    std::fs::write(path, content).expect("写文件");
}

/// 假外部事实:环境/注册表/盘余量/在场进程全部注入,零真机查询。
struct Fake {
    env_map: BTreeMap<String, String>,
    disk: DiskReading,
    writers: WriterScan,
}

impl Fake {
    fn new() -> Self {
        Self {
            env_map: BTreeMap::new(),
            disk: DiskReading::Known(Space {
                free_bytes: 1 << 40,
                total_bytes: 1 << 42,
                total_free_bytes: 1 << 42,
            }),
            writers: WriterScan::Known(Vec::new()),
        }
    }
    fn env(mut self, k: &str, v: &str) -> Self {
        self.env_map.insert(k.into(), v.into());
        self
    }
    fn disk(mut self, d: DiskReading) -> Self {
        self.disk = d;
        self
    }
    fn writers(mut self, w: WriterScan) -> Self {
        self.writers = w;
        self
    }
}

impl Surfaces for Fake {
    fn env(&self, key: &str) -> Option<String> {
        self.env_map.get(key).cloned()
    }
    fn registry_run_target(&self, _value_name: &str) -> Option<String> {
        None
    }
    fn disk(&self, _dir: &Path) -> DiskReading {
        self.disk.clone()
    }
    fn writers(&self, _exe_names: &[String]) -> WriterScan {
        self.writers.clone()
    }
}

/// 造一个形状齐的 hanxi 源根(config/state/memo/clipboard + 一个不认识的条目)。
fn make_source_root(base: &Path, tag: &str) -> PathBuf {
    let src = base.join(tag);
    write_file(
        &src.join("config.json"),
        r#"{"appearance":"dark","autostart":true}"#,
    );
    write_file(&src.join("state/a.json"), r#"{"x":1}"#);
    write_file(&src.join("state/b.json"), r#"{"y":2,"z":3}"#);
    write_file(&src.join("state/memo.json"), r#"[{"id":"m1"},{"id":"m2"}]"#);
    write_file(&src.join("state/c.txt"), "not json");
    write_file(
        &src.join("memo/m1.md"),
        "---\nid: m1\ntitle: 甲\ntags: [\"#a\"]\n---\r\n正文甲\r\n第二行\r\n",
    );
    write_file(&src.join("memo/m2.md"), "---\nid: m2\n---\n正文乙\n");
    write_file(&src.join("memo/bad.md"), "没有 frontmatter 头部\n");
    write_file(
        &src.join("clipboard/index.json"),
        &format!(
            r#"{{"items":[{{"blob":"{}"}}]}}"#,
            base.join("outside-tree/blob.png")
                .to_string_lossy()
                .replace('\\', "/")
        ),
    );
    write_file(&base.join("outside-tree/blob.png"), "external blob");
    write_file(&src.join("clipboard/blobs/blob1.bin"), "blob");
    write_file(&src.join("weird.bin"), "root-level strays");
    src
}

/// 源根逐文件快照:内容哈希(经模块同源 `fingerprint`)+ mtime。
fn snapshot(root: &Path) -> BTreeMap<PathBuf, ((u64, u64), SystemTime)> {
    let probe = Probe::new(); // 快照自己的探针,和审计探针分开
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(md) = probe.metadata(&p) else { continue };
            if md.is_dir() {
                stack.push(p.clone());
            } else if md.is_file() {
                let fp = preflight::fingerprint(&p, &probe).expect("快照可读");
                let mt = md.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                out.insert(p, (fp, mt));
            }
        }
    }
    out
}

fn class<'a>(rep: &'a PrecheckReport, id: &str) -> &'a preflight::CheckItem {
    rep.items.iter().find(|i| i.id == id).expect("判项存在")
}

fn run_preflight(base: &Path, src: &Path, plan: Option<MigrationPlan>) -> (PreflightReport, Probe) {
    let probe = Probe::new();
    let fake = Fake::new().env(preflight::SOURCE_ENV, &src.to_string_lossy());
    let req = PreflightRequest {
        product: &PRODUCT,
        exe_dir: base.join("exe-dir-nonexistent"),
        plan,
        limits: InventoryLimits::default(),
    };
    (preflight::run(&req, &fake, &probe), probe)
}

// ── 判据 1:只读可证 ──────────────────────────────────────────────

#[test]
fn read_only_preflight_leaves_source_untouched() {
    let base = temp_base("readonly");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("baigongdata");
    std::fs::create_dir_all(&dst).unwrap();

    let before = snapshot(&src);
    assert!(!before.is_empty(), "源根必须真的放了文件");

    let plan = MigrationPlan {
        source: src.clone(),
        target: dst.clone(),
        reserve_bytes: 1024,
    };
    let (rep, _probe) = run_preflight(&base, &src, Some(plan));

    // 三步都真的跑过了(不然「没动盘」是空转出来的假绿)。
    assert!(rep.discovery.found >= 1, "发现步必须找到注入的源根");
    assert_eq!(rep.inventories.len(), 1, "盘点步必须对源根出了账");
    assert!(rep.precheck.is_some(), "预检步必须出了报告");

    let after = snapshot(&src);
    assert_eq!(before, after, "预检全程源根逐字节 + mtime 不许有任何变化");

    std::fs::remove_dir_all(&base).ok();
}

// ── 判据 2:发现面 —— 只探约定位置,不存在就说「没找到」 ──────────

#[test]
fn discover_with_absent_convention_roots_reports_none_found_without_scanning() {
    let base = temp_base("absent");
    let probe = Probe::new();
    // 注入假根列表:全部不存在 —— 这是「约定位置不存在」的形态。
    let specs = [
        CandidateSpec {
            origin: Origin::AppData,
            path: base.join("nope-a").to_string_lossy().into_owned(),
        },
        CandidateSpec {
            origin: Origin::ExeSibling,
            path: base.join("nope-b").to_string_lossy().into_owned(),
        },
    ];
    let rep = preflight::discover(&specs, &PRODUCT, &probe);
    assert_eq!(rep.probed, 2);
    assert_eq!(rep.found, 0, "约定位置不存在 → 一个候选都不许认");
    assert!(rep
        .candidates
        .iter()
        .all(|c| !c.exists && c.form == RootForm::Missing));

    // 「没扫全盘」的可证形态:探测只发生在注入路径本身(每路一次 metadata),
    // 没有任何其它路径、没有任何目录遍历。
    let acc = probe.accessed();
    assert_eq!(acc.len(), 2, "只准碰注入的约定路径,不许多走一步");
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn full_run_only_opens_paths_under_injected_roots() {
    let base = temp_base("audit");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("fresh-dst"); // 不存在 → 也必须在基座内
    let probe = Probe::new();
    let fake = Fake::new()
        .env(preflight::SOURCE_ENV, &src.to_string_lossy())
        .env("APPDATA", &base.join("appdata").to_string_lossy());
    let req = PreflightRequest {
        product: &PRODUCT,
        exe_dir: base.join("exe-dir-nonexistent"),
        plan: Some(MigrationPlan {
            source: src.clone(),
            target: dst,
            reserve_bytes: 0,
        }),
        limits: InventoryLimits::default(),
    };
    let rep = preflight::run(&req, &fake, &probe);
    assert!(
        rep.discovery.found >= 1,
        "审计必须建立在「真的盘了一遍源根」之上"
    );

    // 引用路径来自 JSON 字面量,分隔符是源文件里的写法 —— 比较前统一口径
    // (Windows 路径大小写/斜杠等价),审计语义不变:只许碰注入基座之内的路径。
    let norm = |s: &str| s.replace('/', "\\").to_ascii_lowercase();
    let base_n = norm(&base.to_string_lossy());
    let all_outside: Vec<String> = probe
        .accessed()
        .into_iter()
        .filter(|p| !norm(p).starts_with(base_n.as_str()))
        .collect();
    assert!(
        all_outside.is_empty(),
        "发现面打开了约定基座之外的路径: {all_outside:?}"
    );
    // 探的个数本身就是证据:约定位置是常数级,不是盘扫级。
    assert!(
        probe.accessed().len() < 64,
        "访问条数 {} 远超约定位置的量级",
        probe.accessed().len()
    );
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn convention_specs_ignores_relative_env_source_and_scans_nothing() {
    let base = temp_base("specs");
    let probe = Probe::new();
    // 环境变量给了相对路径 → 声明无效,不猜;不查注册表、不设 APPDATA。
    let fake = Fake::new().env(preflight::SOURCE_ENV, "relative/weird");
    let specs = preflight::convention_specs(&PRODUCT, &fake, &base.join("exe"), &probe);
    assert!(
        specs.iter().all(|s| s.origin != Origin::EnvVar),
        "相对路径声明不许进候选"
    );
    // 只剩 exe 同级约定目录名两条(hanxi / hanxidata),量级即「没扫盘」的结构保证。
    assert_eq!(specs.len(), 2, "约定候选只该来自写明出处的位置: {specs:?}");
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn discover_classifies_form_by_marker_files_not_look() {
    let base = temp_base("forms");
    let probe = Probe::new();

    // 名字叫「stuff」但装着 hanxi 标志目录 → 按内容判 hanxi。
    let fake_hanxi = base.join("stuff");
    std::fs::create_dir_all(fake_hanxi.join("memo")).unwrap();
    std::fs::create_dir_all(fake_hanxi.join("clipboard")).unwrap();
    // 名字叫「hanxi」但装着百工骨架标志(history/) → 按内容判百工。
    let fake_baigong = base.join("hanxi");
    std::fs::create_dir_all(fake_baigong.join("history")).unwrap();
    std::fs::write(fake_baigong.join("history/h.json"), "{}").unwrap();
    // 有内容但没有标志,名字也不按约定 → 「不认识」。
    let unknown = base.join("random-dir");
    std::fs::create_dir_all(&unknown).unwrap();
    std::fs::write(unknown.join("thing.dat"), "x").unwrap();
    // 空目录 / 文件而非目录。
    let empty = base.join("empty-dir");
    std::fs::create_dir_all(&empty).unwrap();
    let fileish = base.join("afile.txt");
    std::fs::write(&fileish, "not a root").unwrap();

    let specs: Vec<CandidateSpec> = [
        (fake_hanxi.clone(), Origin::EnvVar),
        (fake_baigong.clone(), Origin::AppData),
        (unknown.clone(), Origin::ExeSibling),
        (empty.clone(), Origin::ExeSibling),
        (fileish.clone(), Origin::ExeSibling),
    ]
    .into_iter()
    .map(|(p, origin)| CandidateSpec {
        origin,
        path: p.to_string_lossy().into_owned(),
    })
    .collect();
    let rep = preflight::discover(&specs, &PRODUCT, &probe);

    let by = |p: &Path| {
        rep.candidates
            .iter()
            .find(|c| Path::new(&c.path) == p)
            .unwrap()
    };
    let h = by(&fake_hanxi);
    assert_eq!(h.form, RootForm::Hanxi, "标志目录定形态,与目录名无关");
    assert!(!h.evidence.is_empty(), "判定必须带证据(命中的标志名)");
    let g = by(&fake_baigong);
    assert_eq!(g.form, RootForm::Baigong, "同名不同物不许蒙混");
    let u = by(&unknown);
    assert!(
        u.exists && u.is_dir && u.form == RootForm::Unknown,
        "不认识就说不认识"
    );
    let e = by(&empty);
    assert!(e.exists && e.empty, "空目录如实报空");
    assert_eq!(
        rep.found, 3,
        "非空目录都算有效候选(形态另报):hanxi/百工/不认识 3 个"
    );
    let f = by(&fileish);
    assert!(f.exists && !f.is_dir && f.form == RootForm::Unknown);
    std::fs::remove_dir_all(&base).ok();
}

// ── 判据 3:预检四项 ──────────────────────────────────────────────

fn precheck_only(src: &Path, dst: PathBuf, fake: Fake) -> PrecheckReport {
    let probe = Probe::new();
    let plan = MigrationPlan {
        source: src.to_path_buf(),
        target: dst,
        reserve_bytes: 2048,
    };
    let inv = preflight::inventory(src, &PRODUCT, &probe, &InventoryLimits::default());
    preflight::precheck(&plan, std::slice::from_ref(&inv), &PRODUCT, &fake, &probe)
}

#[test]
fn precheck_blocks_target_same_as_or_inside_source() {
    let base = temp_base("same-tree");
    let src = make_source_root(&base, "hanxi");

    // 目标 == 源(大小写不同也同根,Windows 口径)。
    let mut upper = src.to_string_lossy().into_owned();
    upper.make_ascii_uppercase();
    let rep = precheck_only(&src, PathBuf::from(upper), Fake::new());
    let it = class(&rep, "target_independence");
    assert_eq!(it.status, preflight::CheckStatus::Blocked, "同根必须阻断");
    assert_eq!(rep.verdict, preflight::Verdict::Blocked);

    // 目标嵌在源树之内 → 同样拒(反向嵌套在路径关系里同判,只是文案不同)。
    let rep2 = precheck_only(&src, src.join("target-inside"), Fake::new());
    assert_eq!(
        class(&rep2, "target_independence").status,
        preflight::CheckStatus::Blocked
    );
    assert_eq!(rep2.verdict, preflight::Verdict::Blocked);
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn precheck_disk_unknown_is_never_enough() {
    let base = temp_base("disk-unknown");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("dst");
    std::fs::create_dir_all(&dst).unwrap();
    let rep = precheck_only(
        &src,
        dst,
        Fake::new().disk(DiskReading::Unknown("卷信息查询失败(测试注入)".into())),
    );
    let it = class(&rep, "disk_room");
    assert_eq!(
        it.status,
        preflight::CheckStatus::Unknown,
        "探不到必须落 Unknown 档"
    );
    assert!(it.detail.contains("未知"), "文案要明说未知: {}", it.detail);
    assert_ne!(
        rep.verdict,
        preflight::Verdict::Green,
        "有余量未知就不许全绿放行"
    );
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn precheck_running_writer_is_someone_writing_not_green() {
    let base = temp_base("writer-present");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("dst");
    std::fs::create_dir_all(&dst).unwrap();
    let rep = precheck_only(
        &src,
        dst,
        Fake::new().writers(WriterScan::Known(vec!["hanxi.exe (pid 4242)".into()])),
    );
    let it = class(&rep, "running_writers");
    assert_eq!(it.status, preflight::CheckStatus::Caution);
    assert!(
        it.detail.contains("有人在写"),
        "源应用在场必须说「有人在写」: {}",
        it.detail
    );
    assert_ne!(
        rep.verdict,
        preflight::Verdict::Green,
        "有人在写就不许报「可以迁」(绿档)"
    );
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn precheck_writer_probe_unknown_never_claims_clean() {
    let base = temp_base("writer-unknown");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("dst");
    std::fs::create_dir_all(&dst).unwrap();
    let rep = precheck_only(
        &src,
        dst,
        Fake::new().writers(WriterScan::Unknown("进程枚举不可用(测试注入)".into())),
    );
    let it = class(&rep, "running_writers");
    assert_eq!(
        it.status,
        preflight::CheckStatus::Unknown,
        "探针不可用 ≠ 没人在写"
    );
    assert!(it.detail.contains("未知"), "{}", it.detail);
    assert_ne!(rep.verdict, preflight::Verdict::Green);
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn precheck_all_clear_reaches_green() {
    let base = temp_base("green");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("dst");
    std::fs::create_dir_all(&dst).unwrap();
    let rep = precheck_only(&src, dst, Fake::new());
    assert_eq!(
        rep.verdict,
        preflight::Verdict::Green,
        "四项全过才配绿: {:?}",
        rep.items
    );
    assert!(rep.blockers.is_empty() && rep.cautions.is_empty());
    std::fs::remove_dir_all(&base).ok();
}

// ── 判据 4:脱敏(同一把闸,报告全文不含密钥明文)────────────────

#[test]
fn report_never_contains_secret_values_from_source_files() {
    let base = temp_base("redact");
    let src = base.join("hanxi");
    // config.json:一个密钥值(非路径,值本身不进报告)+ 一个「路径里夹 token 串」
    // 的外部引用(这条是唯一真的会进报告文本的通道,必须过闸)。
    write_file(
        &src.join("config.json"),
        r#"{"account":{"token":"ghp_LEAKEDCFGVALUE01"},"home_doc":"E:/bg-test-nonexistent/dir token=ghp_LEAKEDREFVALUE02","password":"hunter2plainref"}"#,
    );
    write_file(
        &src.join("memo/m1.md"),
        "---\nid: m1\n---\n正文里埋一行 token: ghp_LEAKEDMEMOBODY03\n",
    );
    let (rep, _probe) = run_preflight(&base, &src, None);
    let json = rep.to_json().expect("机器可读清单可序列化");
    let human = rep.human_lines().join("\n");
    let text = format!("{json}\n{human}\n{}", rep.headline());
    for secret in [
        "ghp_LEAKEDCFGVALUE01",
        "ghp_LEAKEDREFVALUE02",
        "ghp_LEAKEDMEMOBODY03",
        "hunter2plainref",
    ] {
        assert!(!text.contains(secret), "报告泄密: {secret}");
    }
    // 非空转证据:夹带 token 的引用路径确实进过报告、且是被打码形态进的。
    assert!(
        text.contains("token=***"),
        "脱敏闸没开火,报告里没有打码痕迹:\n{text}"
    );
    std::fs::remove_dir_all(&base).ok();
}

// ── 盘点:格式/条数/字节/外部引用/无法转换项 ────────────────────

#[test]
fn inventory_reports_shapes_counts_and_unconvertible_items() {
    let base = temp_base("inv");
    let src = make_source_root(&base, "hanxi");
    let probe = Probe::new();
    let inv = preflight::inventory(&src, &PRODUCT, &probe, &InventoryLimits::default());
    let cls = |k: &str| inv.classes.iter().find(|c| c.class == k).unwrap();

    let cfg = cls("config");
    assert!(cfg.present && cfg.items == 2 && cfg.format == preflight::Format::JsonObject);

    let st = cls("state");
    assert!(st.present);
    assert_eq!(
        st.items, 2,
        "state 平铺只数 a.json/b.json,memo.json 归旧库单列"
    );
    assert!(
        st.notes.iter().any(|n| n.contains("非 json")),
        "c.txt 要如实注记: {:?}",
        st.notes
    );

    let legacy = cls("memo_legacy");
    assert!(legacy.present && legacy.items == 2 && legacy.format == preflight::Format::JsonArray);

    let memo = cls("memo");
    assert!(memo.present && memo.format == preflight::Format::MdSet);
    assert!(memo.bytes > 0);
    assert!(
        memo.notes
            .iter()
            .any(|n| n.contains("bad.md") && n.contains("无法转换")),
        "缺 frontmatter 的必须点名为无法转换项: {:?}",
        memo.notes
    );

    let clip = cls("clipboard");
    assert!(clip.present && clip.policy == Policy::Pending);
    assert!(
        clip.external_refs
            .iter()
            .any(|r| r.contains("outside-tree")),
        "index.json 里的根外引用要被扫出来: {:?} / missing {}",
        clip.external_refs,
        clip.external_refs_missing
    );

    let unlisted = cls("unlisted");
    assert!(
        unlisted.present && unlisted.items == 1 && unlisted.policy == Policy::NotMigrated,
        "不认识的一级条目也要列出来、按设计保留: {:?}",
        unlisted
    );
    assert!(inv.total_bytes > 0 && inv.pending_bytes > 0);
    std::fs::remove_dir_all(&base).ok();
}

// ── 两件产出:清单 serde + 人读摘要行制 ─────────────────────────

#[test]
fn machine_readable_json_roundtrips_and_human_lines_are_single_line() {
    let base = temp_base("output");
    let src = make_source_root(&base, "hanxi");
    let dst = base.join("dst");
    std::fs::create_dir_all(&dst).unwrap();
    let plan = MigrationPlan {
        source: src.clone(),
        target: dst,
        reserve_bytes: 4096,
    };
    let (rep, _probe) = run_preflight(&base, &src, Some(plan));

    // 机器可读:序列化 → 反序列化,语义等值(schema 字段在,消费方按号解释)。
    let json = rep.to_json().unwrap();
    let back: PreflightReport = serde_json::from_str(&json).unwrap();
    assert_eq!(back, rep);
    assert_eq!(rep.schema, preflight::SCHEMA_VERSION);

    // 人读:一行一条、零换行嵌塞,能直接铺设置页列表。
    let lines = rep.human_lines();
    assert!(lines.len() > 5, "摘要至少要有发现/盘点/预检各段: {lines:?}");
    for l in &lines {
        assert!(
            !l.contains('\n') && !l.contains('\r'),
            "摘要行里不许再有换行: {l:?}"
        );
    }
    assert!(!rep.headline().contains('\n'));
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("预检 ") || l.contains("预检 ")),
        "{lines:?}"
    );
    std::fs::remove_dir_all(&base).ok();
}
