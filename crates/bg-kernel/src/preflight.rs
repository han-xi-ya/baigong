//! C15 数据迁移向导 · **只读预检半条**(发现 / 盘点 / 预检三步)。
//!
//! 契约出处:`docs/refactor/DATA_MIGRATION.md` §4 第 1-3 步与 §5(自动快照 ≠ 迁移 ≠
//! 全量备份 —— 本模块只盘点事实、给清单,三者互不宣称完成;搬家/转换/暂存/提交/回退
//! **要机主批准,不在本模块**)。现状基线:`dataroot.rs` 只会 `detect_legacy` 报一个路径,
//! 本模块把"发现面、盘点面、预检面"做成可证的结构;搬家动作仍归 bg-app 装配根接线。
//!
//! # 四条硬纪律(每条都有测试钉)
//! 1. **只读可证**:触碰磁盘的唯一通道是 [`Probe`] —— 只有 metadata / read_dir /
//!    有界头部读 / canonicalize 四类**只读**口,模块里没有任何写 API;跑完一遍预检,
//!    源根逐字节 + mtime 不变(`read_only_preflight_leaves_source_untouched`)。
//! 2. **发现只探约定位置**(§4-1 原文「不能遍历全盘猜根」):候选根只来自
//!    环境变量显式指定([`SOURCE_ENV`])、exe 同级 `hanxi.bind` 绑定指针、
//!    注册表 HKCU Run 约定值名([`LEGACY_RUN_VALUE`])派生的 exe 目录、
//!    `%APPDATA%` 约定目录名、exe 同级已知目录名。约定清单为空/不存在 → 报「没找到
//!    候选」,绝不因此去扫盘;[`discover`] 直接吃注入的约定根列表,注入假根后
//!    探针审计证明零越界(`full_run_only_opens_paths_under_injected_roots`)。
//! 3. **报告不含敏感正文**(§4-2):进报告的每一条外部世界字符串(路径、文件名、原因文本)
//!    都先过一行折叠(同 `logging::sanitize_line` 的折行口径,本模块自做不截断)+
//!    同一条脱敏闸 `crate::logging::redact_line`;JSON 只取键名/条数/形状,取值一律不落报告(路径类字符串经
//!    exists 过滤成「外部引用」,其余丢弃)。便签正文文件只做头部结构校验,内容不读入。
//! 4. **不谎报**:磁盘余量探不到 → 报「未知」,不是「够」;源应用进程在场 → 只能报
//!    「有人在写」,不能报「可以迁」也不能报别的慌;盘点触顶/读不动 → `partial = true`,
//!    数字是下限;「没找到写入者」与「写入者探针不可用」是两档结论。
//!
//! # 产出两件(§4 交付)
//! - 机器可读清单:[`PreflightReport`](serde 可序列化,`to_json` 落盘走 `jsonstore::save_json`);
//! - 人读摘要:[`PreflightReport::human_lines`](一行一条,可直接上设置页;
//!   再压缩成一行用 [`PreflightReport::headline`])。

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::logging;
use crate::Product;

// ── 约定常量(单源,每条注明出处)──────────────────────────────────

/// 机主显式指定迁移源根的**环境变量约定名**(发现面的「环境变量」来源)。
/// 语义 = 向导之前的手工裁决:设了它 = 已选来源;没设 = 只走其余约定位置。
/// 本模块只读它,永远不写它。
pub const SOURCE_ENV: &str = "BAIGONG_MIGRATION_SOURCE";

/// 旧产品在注册表 HKCU `Software\Microsoft\Windows\CurrentVersion\Run` 的值名。
/// 出处:hanxi `internal/platform/windows/autostart.go:20`(`runValueName = product.Name`,
/// 即「Hanxi」)—— 注册表约定路径靠它把旧 exe 目录挖出来。
pub const LEGACY_RUN_VALUE: &str = "Hanxi";

/// 机器可读清单的 schema 版本(字段增删必须进号,消费方按号解释)。
pub const SCHEMA_VERSION: u32 = 1;

/// 绑定指针文件名按旧根名派生(`hanxi.bind`),出处:hanxi
/// `internal/settings/paths.go:26-28`(「绑定指针是 exe 同级小文件 hanxi.bind,
/// 首个非空行 = 数据目录绝对路径」)。
fn bind_file_name(product: &Product) -> String {
    format!("{}.bind", product.legacy_data_dir)
}

/// exe 同级旧根的两个已知目录名:`hanxi`(百工 `dataroot.rs` 现行探测)与
/// `hanxidata`(hanxi paths.go 的 `siblingDataDirName`),都按 `legacy_data_dir` 派生。
fn sibling_dir_names(product: &Product) -> [String; 2] {
    [
        product.legacy_data_dir.to_string(),
        format!("{}data", product.legacy_data_dir),
    ]
}

/// 约定 exe 名(核对运行中写入者用),按旧根名派生。局限如实写清:只认约定名,
/// 改名/多份异名副本不在证据面内 —— 详情里也这么说,不许把「没找到」放大成「一定没人写」。
fn legacy_exe_names(product: &Product) -> Vec<String> {
    vec![format!("{}.exe", product.legacy_data_dir)]
}

// ── 只读探针(带访问审计:「只读」与「没扫盘」都靠它变成可断言的事实)──

/// 唯一碰磁盘的通道。**只有读口,没有写口** —— 「只读」不是注释里的承诺,是类型的
/// 形状:本模块拿不到 &mut,也不存在任何创建/删除/改名/改时间戳的函数。
/// 每次访问记录路径(有损转字符串),测试据此审计「临时目录之外零新增打开行为」。
#[derive(Debug, Default)]
pub struct Probe {
    accessed: Mutex<Vec<String>>,
}

impl Probe {
    pub fn new() -> Self {
        Self::default()
    }

    /// 到目前为止访问过的路径(顺序 = 访问顺序,不去重)。
    pub fn accessed(&self) -> Vec<String> {
        self.accessed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn note(&self, path: &Path) {
        let mut g = self.accessed.lock().unwrap_or_else(|e| e.into_inner());
        g.push(path.to_string_lossy().into_owned());
    }

    /// 元数据。**symlink_metadata 语义 = 不跟随链接/重解析点**(与 dirstats 同纪律:
    /// junction 指到别处时,预检看的是链接本身,不替被指向的树背书)。
    pub fn metadata(&self, path: &Path) -> std::io::Result<fs::Metadata> {
        self.note(path);
        fs::symlink_metadata(path)
    }

    /// 读一级目录条目(不递归;递归在调用点带上界做)。读不开 → None,不炸场。
    pub fn read_dir(&self, path: &Path) -> Option<Vec<fs::DirEntry>> {
        self.note(path);
        let mut out = Vec::new();
        let mut rd = fs::read_dir(path).ok()?;
        // 迭代中断(权限/IO)按 dirstats 同口径:已读到的保留,调用方经 partial 知情。
        while let Some(Ok(e)) = rd.next() {
            out.push(e);
        }
        Some(out)
    }

    /// 读文件**头部**至多 `max` 字节(盘点只需要结构信息,永远不整读正文)。
    pub fn read_head(&self, path: &Path, max: u64) -> std::io::Result<Vec<u8>> {
        self.note(path);
        let mut f = fs::File::open(path)?;
        let mut buf = Vec::with_capacity(max.min(64 * 1024) as usize);
        (&mut f).take(max).read_to_end(&mut buf).map(|_| buf)
    }

    /// 解析真实路径(挡 junction/symlink 的独立性判定)。失败如实返回 Err,调用方回落原路径。
    pub fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.note(path);
        let p = fs::canonicalize(path)?;
        // \\?\ 前缀剥掉:展示与比较都用原生路径(同 bg-app 各处口径)。
        let s = p.to_string_lossy().into_owned();
        Ok(PathBuf::from(strip_verbatim(&s)))
    }
}

fn strip_verbatim(s: &str) -> String {
    if let Some(t) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{t}")
    } else if let Some(t) = s.strip_prefix(r"\\?\") {
        t.to_string()
    } else {
        s.to_string()
    }
}

/// 进报告前的一律过闸:折成一行 + 脱敏(与 `logging::sanitize_line` 同一把尺,
/// 差别只在**不做字节截断** —— 报告字段要完整,长度由盘点上界保证,行折叠只防「一条炸一页」)。
fn safe(s: impl AsRef<str>) -> String {
    let folded = fold_newlines(s.as_ref());
    logging::redact_line(&folded)
}

fn fold_newlines(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}

// ── 外部事实设口(Surfaces)与实机实现(Live)────────────────────

/// 盘余量读数。**「探不到」是一档,不许折成 Known(0)**(bg-win32::volume 同红线:
/// 0 是合法读数,混进去就是把「读不到」谎报成「盘满」或反过来的镜像错误)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskReading {
    Known(bg_win32::volume::Space),
    Unknown(String),
}

/// 运行中写入者扫描结果。「没查到同名进程」(Known 空)与「探针本身不可用」(Unknown)
/// 是两回事,话术不同(§4-3 核对运行中写入者的如实口径)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriterScan {
    /// 探针可用;Vec 为在场进程描述(名字+pid),空 = 未发现约定 exe 名在跑。
    Known(Vec<String>),
    /// 探针不可用(平台/权限),原因已脱敏。
    Unknown(String),
}

/// 预检要问系统的四件事,全部做成设口:实机走 [`Live`],测试注入假象
/// (假 APPDATA、假余量、假在场进程),不碰机主真环境。
pub trait Surfaces {
    /// 环境变量读取(APPDATA / SOURCE_ENV 等)。
    fn env(&self, key: &str) -> Option<String>;
    /// 注册表 HKCU Run 约定值名的目标 exe(发现面「注册表约定路径」来源)。
    fn registry_run_target(&self, value_name: &str) -> Option<String>;
    /// 目标卷余量(dir 保证是已存在目录)。
    fn disk(&self, dir: &Path) -> DiskReading;
    /// 按约定 exe 名扫在场进程。
    fn writers(&self, exe_names: &[String]) -> WriterScan;
}

/// 实机实现:只读环境/注册表/卷/进程表,零写操作。
pub struct Live;

impl Surfaces for Live {
    fn env(&self, key: &str) -> Option<String> {
        std::env::var(key).ok().filter(|v| !v.trim().is_empty())
    }

    fn registry_run_target(&self, value_name: &str) -> Option<String> {
        #[cfg(windows)]
        {
            bg_win32::registry::get_autostart(value_name)
                .ok()
                .flatten()
                .map(|p| p.to_string_lossy().into_owned())
        }
        #[cfg(not(windows))]
        {
            let _ = value_name;
            None
        }
    }

    fn disk(&self, dir: &Path) -> DiskReading {
        match bg_win32::volume::space(dir) {
            Ok(s) => DiskReading::Known(s),
            Err(e) => DiskReading::Unknown(safe(format!("{e}"))),
        }
    }

    fn writers(&self, exe_names: &[String]) -> WriterScan {
        #[cfg(windows)]
        {
            let mut found = Vec::new();
            for name in exe_names {
                for pid in bg_win32::process::pids_by_name(name) {
                    found.push(safe(format!("{name} (pid {pid})")));
                }
            }
            WriterScan::Known(found)
        }
        #[cfg(not(windows))]
        {
            let _ = exe_names;
            WriterScan::Unknown(safe("非 Windows 平台:无进程枚举口"))
        }
    }
}

// ── 第 1 步:发现 ─────────────────────────────────────────────────

/// 候选位置为什么会被探(来源链),人读摘要与「谁指的路」问责都看它。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// 环境变量 BAIGONG_MIGRATION_SOURCE 显式指定
    EnvVar,
    /// exe 同级 hanxi.bind 绑定指针首行
    BindPointer,
    /// 注册表 HKCU Run「Hanxi」值派生 exe 目录的绑定/同级
    RegistryRun,
    /// %APPDATA% 约定目录名
    AppData,
    /// exe 同级约定目录名
    ExeSibling,
}

/// 一个「约定位置」候选(路径 + 为什么探它)。[`discover`] 直接吃它 ——
/// 这就是「只读约定根列表」注入设口:喂什么探什么,零附加遍历。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateSpec {
    pub origin: Origin,
    pub path: String,
}

/// 根形态判定。Missing = 路径不存在/读不到(存在与否在 Candidate.exists 里另说,
/// 这里给「如果存在,它像谁」);Link = 它是指向别处的链接,形态不作保。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootForm {
    Hanxi,
    Baigong,
    Unknown,
    Missing,
    Link,
}

impl RootForm {
    pub fn label(self) -> &'static str {
        match self {
            RootForm::Hanxi => "hanxi 根",
            RootForm::Baigong => "百工根",
            RootForm::Unknown => "不认识",
            RootForm::Missing => "不存在",
            RootForm::Link => "链接(不跟随)",
        }
    }
}

/// 一个候选的探测结果:路径、存在与否、形态、判定证据、是否空目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub path: String,
    pub origin: Origin,
    pub exists: bool,
    pub is_dir: bool,
    pub empty: bool,
    pub form: RootForm,
    /// 形态判定证据(命中的标记名;进报告前已脱敏)。
    pub evidence: Vec<String>,
}

/// 发现一步的结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryReport {
    pub candidates: Vec<Candidate>,
    /// 存在且非空目录的候选数(= 可以进盘点步的数量)。
    pub found: usize,
    /// 探了几个约定位置(数字本身就是「只探了约定面」的证据;遍历全盘的话此数无意义)。
    pub probed: usize,
}

/// 按约定位置生成候选清单。**只生成,不遍历**:每条都来自一个写明出处的约定,
/// 数量是个位数 —— 这是「没扫盘」的结构保证(判据测试:发现面访问审计 ⊆ 约定路径集)。
pub fn convention_specs(
    product: &Product,
    surfaces: &dyn Surfaces,
    exe_dir: &Path,
    probe: &Probe,
) -> Vec<CandidateSpec> {
    let mut specs: Vec<CandidateSpec> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    // Windows 路径大小写不敏感(与 hanxi migrate_home.go 的 EqualFold 同口径);
    // 其它平台按字面比较。
    let mut push = |origin: Origin, path: PathBuf| {
        let s = path.to_string_lossy().into_owned();
        let key = if cfg!(windows) {
            s.to_ascii_lowercase()
        } else {
            s.clone()
        };
        if !seen.contains(&key) && !s.trim().is_empty() {
            seen.push(key);
            specs.push(CandidateSpec { origin, path: s });
        }
    };

    // 1. 环境变量显式指定(设了才算,不设不猜)。
    if let Some(v) = surfaces.env(SOURCE_ENV) {
        if looks_absolute(Path::new(&v)) {
            push(Origin::EnvVar, PathBuf::from(v.trim()));
        }
    }

    // 2. 两个 exe 目录来源:百工自身同级目录,加上注册表 Run 值挖出的旧 exe 目录。
    let mut exe_dirs: Vec<(PathBuf, Origin)> = vec![(exe_dir.to_path_buf(), Origin::ExeSibling)];
    if let Some(target) = surfaces.registry_run_target(LEGACY_RUN_VALUE) {
        let t = PathBuf::from(target);
        if let Some(dir) = t.parent() {
            if looks_absolute(dir) {
                exe_dirs.push((dir.to_path_buf(), Origin::RegistryRun));
            }
        }
    }
    let bind = bind_file_name(product);
    for (dir, sibling_origin) in &exe_dirs {
        // 绑定指针:首个非空行 = 绝对路径(相对路径声明无效,照 hanxi paths.go 口径丢弃)。
        if let Some(p) = read_bind_pointer(probe, dir, &bind) {
            push(Origin::BindPointer, p);
        }
        for name in sibling_dir_names(product) {
            push(*sibling_origin, dir.join(name));
        }
    }

    // 3. %APPDATA% 约定目录名(百工侧 `hanxi` 与 hanxi 侧「Hanxi」两种写法都收,
    //    Windows 上通常同一目录,由去重折叠;非 Windows 上字面不同,如实两条)。
    if let Some(appdata) = surfaces.env("APPDATA") {
        let base = PathBuf::from(appdata.trim());
        if looks_absolute(&base) {
            push(Origin::AppData, base.join(product.legacy_data_dir));
            push(Origin::AppData, base.join(LEGACY_RUN_VALUE));
        }
    }
    specs
}

/// 读绑定指针(exe 同级小文件,首行绝对路径)。只读 ≤4 KiB;不合规一律 None。
fn read_bind_pointer(probe: &Probe, dir: &Path, file_name: &str) -> Option<PathBuf> {
    let file = dir.join(file_name);
    let head = probe.read_head(&file, 4096).ok()?;
    let text = String::from_utf8_lossy(&head);
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue; // 「首个非空行」语义(hanxi paths.go:BOM/空行容忍)
        }
        let p = Path::new(line);
        return if looks_absolute(p) {
            Some(p.to_path_buf())
        } else {
            None // 相对路径 = 声明无效,不猜
        };
    }
    None
}

/// 绝对路径判定(Windows 口径为主:盘符 / UNC / 根斜杠)。
fn looks_absolute(p: &Path) -> bool {
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    // 驱动器号:`C:` / `C:\` / `C:/` 都算绝对(GetFullPathName 口径的保守版,不玩 `C:file` 相对歧义)。
    let drive =
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    drive || s.starts_with(r"\\") || s.starts_with('/')
}

/// 对约定候选逐个定型:路径、存在与否、形态判定。**只做一级 metadata + 一级 read_dir,
/// 不下潜、不遍历**。
pub fn discover(specs: &[CandidateSpec], product: &Product, probe: &Probe) -> DiscoveryReport {
    let mut candidates = Vec::with_capacity(specs.len());
    let mut found = 0usize;
    for spec in specs {
        let path = Path::new(&spec.path);
        let (exists, is_dir, empty, form, evidence) = classify_form(product, path, probe);
        if exists && is_dir && !empty {
            found += 1;
        }
        candidates.push(Candidate {
            path: safe(&spec.path),
            origin: spec.origin,
            exists,
            is_dir,
            empty,
            form,
            evidence,
        });
    }
    DiscoveryReport {
        candidates,
        found,
        probed: specs.len(),
    }
}

/// 形态判定:内容标记优先于目录名(名可乱改,内容骗不了 §2 清单);
/// 两者都不中 → 「不认识」,不猜。证据 = 命中的标记名(已脱敏)。
fn classify_form(
    product: &Product,
    path: &Path,
    probe: &Probe,
) -> (bool, bool, bool, RootForm, Vec<String>) {
    let md = match probe.metadata(path) {
        Ok(md) => md,
        Err(_) => return (false, false, false, RootForm::Missing, Vec::new()),
    };
    if md.file_type().is_symlink() {
        return (
            true,
            false,
            false,
            RootForm::Link,
            vec![safe("重解析点/链接(不跟随)")],
        );
    }
    if !md.is_dir() {
        return (
            true,
            false,
            false,
            RootForm::Unknown,
            vec![safe("路径存在但不是目录")],
        );
    }
    let Some(entries) = probe.read_dir(path) else {
        return (
            true,
            true,
            false,
            RootForm::Unknown,
            vec![safe("目录读不开(权限?)")],
        );
    };
    let empty = entries.is_empty();
    let names: Vec<String> = entries
        .iter()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let has = |n: &str| names.iter().any(|x| x == n);
    // 内容标记:hanxi 独有(§2 清单)/ 百工骨架独有(dataroot::ensure_layout 的 history/)。
    let hanxi_marks: Vec<&str> = ["memo", "clipboard", "mcp", "runtime", "modules"]
        .iter()
        .copied()
        .filter(|n| has(n))
        .collect();
    let baigong_mark = has("history");
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name_hanxi = name.eq_ignore_ascii_case(product.legacy_data_dir)
        || name.eq_ignore_ascii_case(LEGACY_RUN_VALUE)
        || name.eq_ignore_ascii_case(&format!("{}data", product.legacy_data_dir));
    let name_baigong = name.eq_ignore_ascii_case(product.data_dir);

    let (form, evidence) = if !hanxi_marks.is_empty() {
        (
            RootForm::Hanxi,
            hanxi_marks.iter().map(|m| safe(*m)).collect(),
        )
    } else if baigong_mark {
        (RootForm::Baigong, vec![safe("history/")])
    } else if name_hanxi {
        (RootForm::Hanxi, vec![safe("目录名按约定命中")])
    } else if name_baigong {
        (RootForm::Baigong, vec![safe("目录名按约定命中")])
    } else {
        (RootForm::Unknown, Vec::new())
    };
    (true, true, empty, form, evidence)
}

// ── 第 2 步:盘点 ─────────────────────────────────────────────────

/// 数据格式判定(机器可读;人读名在 `Format::label`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// JSON 对象(按顶层键数计条数)
    JsonObject,
    /// JSON 数组(按元素数计条数)
    JsonArray,
    /// 自定义 frontmatter .md 集(memo 文件库)
    MdSet,
    /// 文件树(混合内容)
    FileTree,
    /// 读到了但没吃透格式(超限/非 UTF-8/解析失败)
    Unparsed,
    /// 该类别不存在
    Absent,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::JsonObject => "JSON 对象",
            Format::JsonArray => "JSON 数组",
            Format::MdSet => "md-frontmatter 文件集",
            Format::FileTree => "文件树",
            Format::Unparsed => "未解析",
            Format::Absent => "不存在",
        }
    }
}

/// 迁移策略档位(§2「建议目标」列的只读投影;**本模块只标注,不执行任何一档**)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    /// 待转换(字段映射批准后由搬家步处理)
    Pending,
    /// 只报告(§2:logs/模块台账/快照目录等「默认报告,不强制搬」)
    ReportOnly,
    /// 按设计不迁(§2:runtime 重新生成、versions 默认不共享、unlisted 保留不删)
    NotMigrated,
}

/// 盘点上界。触顶一律 `partial = true`(数字是下限),绝不静默截半当全量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryLimits {
    /// 每类别最多枚举多少条目(文件+目录合计;200 万档是 dirstats 的量级,这里一个数据根类别远小于它)。
    pub entries_per_class: u64,
    /// 每类别最多下探几层(class 内嵌套,如 clipboard/blobs、modules/receipts)。
    pub max_depth: u32,
    /// 单文件最多解析多少字节(JSON/frontmatter 头部)。
    pub max_parse_bytes: u64,
    /// 单类别最多列多少外部引用(再多只计数)。
    pub max_refs: usize,
    /// 单类别最多记多少条明细注记(点名坏文件;再多折成「+N 条」)。
    pub max_notes: usize,
    /// md 头部校验最多做几个文件。
    pub max_md_checked: usize,
}

impl Default for InventoryLimits {
    fn default() -> Self {
        Self {
            entries_per_class: 100_000,
            max_depth: 16,
            max_parse_bytes: 8 * 1024 * 1024,
            max_refs: 64,
            max_notes: 8,
            max_md_checked: 5_000,
        }
    }
}

/// 类别规格(盘点面的单源表:「逐类」的「类」只有这一份,人读名与相对路径同处)。
#[derive(Debug, Clone, Copy)]
struct ClassSpec {
    key: &'static str,
    label: &'static str,
    rel: &'static str,
    mode: Mode,
    policy: Policy,
}

#[derive(Debug, Clone, Copy)]
enum Mode {
    /// 单个 JSON 文件
    JsonFile,
    /// 一级 .json 平铺(排除项按相对路径点名,如 state 排 memo.json)
    JsonFlatDir(&'static [&'static str]),
    /// md 文件树(frontmatter 头部校验)
    MdDir,
    /// 通用文件树(统计 + 可选 index.json 引用扫描)
    Tree,
}

/// 数据类别单源表 —— 行对齐 `docs/refactor/DATA_MIGRATION.md` §2 清单
/// (改表先改文档;这里每行都有出处)。
const CLASS_SPECS: &[ClassSpec] = &[
    ClassSpec {
        key: "config",
        label: "全局配置",
        rel: "config.json",
        mode: Mode::JsonFile,
        policy: Policy::Pending,
    },
    ClassSpec {
        key: "state",
        label: "模块状态",
        rel: "state",
        mode: Mode::JsonFlatDir(&["memo.json"]),
        policy: Policy::Pending,
    },
    ClassSpec {
        key: "memo_legacy",
        label: "旧便签库(state/memo.json)",
        rel: "state/memo.json",
        mode: Mode::JsonFile,
        policy: Policy::Pending,
    },
    ClassSpec {
        key: "memo",
        label: "便签文件库",
        rel: "memo",
        mode: Mode::MdDir,
        policy: Policy::Pending,
    },
    ClassSpec {
        key: "clipboard",
        label: "剪贴板库",
        rel: "clipboard",
        mode: Mode::Tree,
        policy: Policy::Pending,
    },
    ClassSpec {
        key: "mcp",
        label: "MCP 授权",
        rel: "mcp",
        mode: Mode::JsonFlatDir(&[]),
        policy: Policy::Pending,
    },
    ClassSpec {
        key: "modules",
        label: "模块台账",
        rel: "modules",
        mode: Mode::Tree,
        policy: Policy::ReportOnly,
    },
    ClassSpec {
        key: "runtime",
        label: "运行期生成件",
        rel: "runtime",
        mode: Mode::Tree,
        policy: Policy::NotMigrated,
    },
    ClassSpec {
        key: "versions",
        label: "第三方程序目录",
        rel: "versions",
        mode: Mode::Tree,
        policy: Policy::NotMigrated,
    },
    ClassSpec {
        key: "logs",
        label: "日志",
        rel: "logs",
        mode: Mode::Tree,
        policy: Policy::ReportOnly,
    },
    ClassSpec {
        key: "history",
        label: "历史目录(百工形态)",
        rel: "history",
        mode: Mode::JsonFlatDir(&[]),
        policy: Policy::ReportOnly,
    },
    ClassSpec {
        key: "snapshots",
        label: "自动快照目录",
        rel: "snapshots",
        mode: Mode::Tree,
        policy: Policy::ReportOnly,
    },
];

/// 一个数据类别的盘点结果。**没有任何一档会说谎**:present=false 就不报数;
/// partial=true 时数字只是下限;无法转换项逐条列原因(已脱敏)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassInventory {
    pub class: String,
    pub label: String,
    pub rel_path: String,
    pub present: bool,
    pub format: Format,
    pub policy: Policy,
    /// 条数(json 顶层键/元素、md 文件数、目录类文件数)。
    pub items: u64,
    pub bytes: u64,
    /// 有条目没数完(触顶/读不开/未校验)。
    pub partial: bool,
    /// 指向根外的引用路径(存在),已脱敏,条数封顶 [`InventoryLimits::max_refs`]。
    pub external_refs: Vec<String>,
    /// 外部引用里指向已丢失的条数(只计数,路径进 notes)。
    pub external_refs_missing: usize,
    /// 无法转换项 + 降级注记(逐条一句话,已脱敏)。
    pub notes: Vec<String>,
}

impl ClassInventory {
    fn absent(spec: &ClassSpec) -> Self {
        Self {
            class: spec.key.into(),
            label: spec.label.into(),
            rel_path: spec.rel.into(),
            present: false,
            format: Format::Absent,
            policy: spec.policy,
            items: 0,
            bytes: 0,
            partial: false,
            external_refs: Vec::new(),
            external_refs_missing: 0,
            notes: Vec::new(),
        }
    }
}

/// 一个源根的盘点结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootInventory {
    pub root: String,
    pub form: RootForm,
    pub classes: Vec<ClassInventory>,
    /// 各类合计(bytes 对 versions/runtime 等「不迁」类也计,合计语义 =「这个根有多大」;
    /// 可迁体量 = policy==Pending 类的和,见 `pending_bytes`)。
    pub total_bytes: u64,
    pub total_items: u64,
    pub pending_bytes: u64,
    pub partial: bool,
}

/// 对一个已发现的源根逐类盘点。**只读**:JSON 取形状与键数,md 只做头部校验,
/// 正文内容零进入报告。`probe` 提供访问审计。
pub fn inventory(
    root: &Path,
    product: &Product,
    probe: &Probe,
    limits: &InventoryLimits,
) -> RootInventory {
    let mut classes: Vec<ClassInventory> = Vec::new();
    for spec in CLASS_SPECS {
        let path = root.join(spec.rel);
        let inv = match spec.mode {
            Mode::JsonFile => inventory_json_file(root, &path, spec, probe, limits),
            Mode::JsonFlatDir(exclude) => {
                inventory_json_flat_dir(&path, spec, exclude, probe, limits)
            }
            Mode::MdDir => inventory_md_dir(&path, spec, probe, limits),
            Mode::Tree => inventory_tree(root, &path, spec, probe, limits),
        };
        classes.push(inv);
    }
    // catch-all:根下未认领的一级条目(§4-2「列出已选/未选数据」—— 不认识的也要报,不静默)。
    classes.push(inventory_unlisted(root, probe, limits));

    let total_bytes = classes
        .iter()
        .map(|c| c.bytes)
        .fold(0u64, u64::saturating_add);
    let total_items = classes
        .iter()
        .map(|c| c.items)
        .fold(0u64, u64::saturating_add);
    let pending_bytes = classes
        .iter()
        .filter(|c| c.policy == Policy::Pending)
        .map(|c| c.bytes)
        .fold(0u64, u64::saturating_add);
    let partial = classes.iter().any(|c| c.partial);
    RootInventory {
        root: safe(root.to_string_lossy()),
        form: classify_form(product, root, probe).3,
        classes,
        total_bytes,
        total_items,
        pending_bytes,
        partial,
    }
}

fn note_push(c: &mut ClassInventory, limits: &InventoryLimits, text: String) {
    if c.notes.len() < limits.max_notes {
        c.notes.push(safe(text));
    } else {
        // 注记溢出也计数(封顶的是展示,不是事实)。
        c.partial = true;
    }
}

fn ref_push(c: &mut ClassInventory, limits: &InventoryLimits, path: String, missing: bool) {
    if missing {
        c.external_refs_missing += 1;
    }
    if c.external_refs.len() < limits.max_refs {
        c.external_refs.push(path);
    } else {
        c.partial = true;
    }
}

/// 一次 JSON 值扫描的产物(全程不吃值进报告,只用值**判形状**)。
struct JsonAudit {
    items: u64,
    format: Format,
    dpapi: u64,
    /// 疑似路径的字符串值(根外),已按存在性分档。
    refs: Vec<String>,
    refs_missing: Vec<String>,
    overflow: bool,
}

/// 单文件 JSON:条数 = 顶层元素/键数;坏文件只标注隔离,不空覆盖(§2 验收原话);
/// `dpapi:` 前缀值计数(值不进报告,§1「按原契约判失效」)。
fn inventory_json_file(
    root: &Path,
    path: &Path,
    spec: &ClassSpec,
    probe: &Probe,
    limits: &InventoryLimits,
) -> ClassInventory {
    let mut c = ClassInventory::absent(spec);
    let Ok(md) = probe.metadata(path) else {
        return c;
    };
    c.present = true;
    c.bytes = md.len();
    if !md.is_file() {
        c.format = Format::Unparsed;
        note_push(&mut c, limits, "不是普通文件(设备/目录异形),不解析".into());
        c.partial = true;
        return c;
    }
    if md.len() > limits.max_parse_bytes {
        c.format = Format::Unparsed;
        note_push(
            &mut c,
            limits,
            format!(
                "超过解析上限 {} 字节,未解析(条数按 0 报,字节数是实数)",
                limits.max_parse_bytes
            ),
        );
        c.partial = true;
        return c;
    }
    let Ok(head) = probe.read_head(path, limits.max_parse_bytes) else {
        c.format = Format::Unparsed;
        note_push(&mut c, limits, "读不开(权限/IO)".into());
        c.partial = true;
        return c;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&head) else {
        c.format = Format::Unparsed;
        note_push(&mut c, limits, "JSON 解析失败(隔离处理,禁止空覆盖)".into());
        c.partial = true;
        return c;
    };
    let audit = audit_json(&value, root, probe, limits);
    c.format = audit.format;
    c.items = audit.items;
    if audit.dpapi > 0 {
        note_push(
            &mut c,
            limits,
            format!(
                "含历史 dpapi: 值 {} 处(按原契约判失效,需重填;值不进报告)",
                audit.dpapi
            ),
        );
    }
    for r in audit.refs {
        ref_push(&mut c, limits, r, false);
    }
    for r in audit.refs_missing {
        ref_push(&mut c, limits, r, true);
    }
    if audit.overflow {
        c.partial = true;
    }
    c
}

/// 一级 JSON 平铺(state/、mcp/、history/):条数 = .json 文件数;
/// `exclude` 里的文件名不重复计(单列类别负责);非 json 条目如实注记。
fn inventory_json_flat_dir(
    path: &Path,
    spec: &ClassSpec,
    exclude: &[&'static str],
    probe: &Probe,
    limits: &InventoryLimits,
) -> ClassInventory {
    let mut c = ClassInventory::absent(spec);
    let Some(entries) = probe.read_dir(path) else {
        return c;
    };
    c.present = true;
    c.format = Format::FileTree;
    let mut non_json = 0u64;
    let mut non_json_bytes = 0u64;
    for e in entries.iter().take(limits.entries_per_class as usize) {
        let name = e.file_name().to_string_lossy().into_owned();
        if exclude.iter().any(|x| *x == name) {
            continue; // 由 memo_legacy 单列,避免双重计数
        }
        let meta = probe.metadata(&e.path());
        match meta {
            Ok(md) if md.is_file() => {
                if name.to_ascii_lowercase().ends_with(".json") {
                    c.items += 1;
                    c.bytes = c.bytes.saturating_add(md.len());
                } else {
                    non_json += 1;
                    non_json_bytes = non_json_bytes.saturating_add(md.len());
                }
            }
            Ok(md) if md.is_dir() => {
                // state 下平铺子目录(§2「历史可能根平铺」形态):只数不猜。
                non_json += 1;
                c.bytes = c.bytes.saturating_add(md.len());
            }
            Ok(_) => {
                note_push(
                    &mut c,
                    limits,
                    format!("{name}: 异形条目(链接/设备),计数跳过"),
                );
                c.partial = true;
            }
            Err(_) => {
                note_push(&mut c, limits, format!("{name}: 元数据读不到,计数跳过"));
                c.partial = true;
            }
        }
    }
    if entries.len() as u64 > limits.entries_per_class {
        c.partial = true;
        note_push(
            &mut c,
            limits,
            format!("条目触顶(≥{}),数字是下限", limits.entries_per_class),
        );
    }
    if non_json > 0 {
        note_push(
            &mut c,
            limits,
            format!("另有非 json 条目 {non_json} 个(约 {non_json_bytes} 字节),只数不迁"),
        );
    }
    c
}

/// memo 文件库:逐 md 文件**只读头部**校验 frontmatter(正文零进入),
/// 缺头部/超限的点名(文件名过脱敏闸)。
fn inventory_md_dir(
    path: &Path,
    spec: &ClassSpec,
    probe: &Probe,
    limits: &InventoryLimits,
) -> ClassInventory {
    let mut c = ClassInventory::absent(spec);
    let walked = walk_tree(probe, path, limits);
    let Some(walked) = walked else { return c };
    c.present = true;
    c.format = Format::MdSet;
    c.items = walked.files;
    c.bytes = walked.bytes;
    c.partial = walked.partial;
    if walked.partial {
        note_push(&mut c, limits, "触顶或读不开,数字是下限".into());
    }
    let mut checked = 0usize;
    let mut broken = 0u64;
    for name in &walked.md_names {
        if checked >= limits.max_md_checked {
            c.partial = true;
            note_push(
                &mut c,
                limits,
                format!("md 头部校验触顶(≥{}),余下未校验", limits.max_md_checked),
            );
            break;
        }
        checked += 1;
        let full = path.join(name);
        let ok = match probe.read_head(&full, limits.max_parse_bytes) {
            Ok(head) => {
                let text = String::from_utf8_lossy(&head);
                let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
                text.lines()
                    .next()
                    .map(|l| l.trim_end() == "---")
                    .unwrap_or(false)
            }
            Err(_) => false,
        };
        if !ok {
            broken += 1;
            note_push(
                &mut c,
                limits,
                format!("{name}: 缺 frontmatter 头部或读不动(无法转换,留源待裁)"),
            );
        }
    }
    if broken == 0 && !walked.md_all {
        note_push(
            &mut c,
            limits,
            "目录内存在非 md 条目,已计入字节未计条数".into(),
        );
    }
    if !walked.md_all {
        c.items = u64::try_from(checked).unwrap_or(u64::MAX).min(walked.files); // 条数只报 md 数
    }
    c
}

struct Walked {
    files: u64,
    bytes: u64,
    partial: bool,
    /// 一级/二级内 .md 文件名(相对 dir,封顶 max_md_checked*2,防内存无界)。
    md_names: Vec<String>,
    /// 目录下所有文件都是 .md(有非 md 即 false)。
    md_all: bool,
}

/// 有界 DFS 枚举(不跟随链接 —— 与 dirstats 同纪律;这里还要拿名字所以自走一遍)。
fn walk_tree(probe: &Probe, dir: &Path, limits: &InventoryLimits) -> Option<Walked> {
    let root_md = probe.metadata(dir).ok()?;
    if !root_md.is_dir() {
        return None;
    }
    let mut out = Walked {
        files: 0,
        bytes: 0,
        partial: false,
        md_names: Vec::new(),
        md_all: true,
    };
    let mut stack: Vec<(PathBuf, u32)> = vec![(dir.to_path_buf(), 0)];
    let mut entries = 0u64;
    while let Some((d, depth)) = stack.pop() {
        let Some(children) = probe.read_dir(&d) else {
            out.partial = true;
            continue;
        };
        for e in children {
            entries += 1;
            if entries > limits.entries_per_class {
                out.partial = true;
                break;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let kind = match e.file_type() {
                Ok(t) => t,
                Err(_) => {
                    out.partial = true;
                    continue;
                }
            };
            if kind.is_symlink() {
                // 链接不进入不计数(dirstats 纪律 2)。
                continue;
            }
            if kind.is_dir() {
                if depth + 1 >= limits.max_depth {
                    out.partial = true;
                    continue;
                }
                stack.push((e.path(), depth + 1));
                continue;
            }
            // 非目录非链接:按元数据计字节(取不到 → partial 跳过)。
            match probe.metadata(&e.path()) {
                Ok(md) if md.is_file() => {
                    out.files += 1;
                    out.bytes = out.bytes.saturating_add(md.len());
                    if name.to_ascii_lowercase().ends_with(".md") {
                        if out.md_names.len() < limits.max_md_checked * 2 {
                            out.md_names.push(relative_name(dir, &e.path(), &name));
                        }
                    } else {
                        out.md_all = false;
                    }
                }
                Ok(_) => out.partial = true,
                Err(_) => out.partial = true,
            }
        }
        if entries > limits.entries_per_class {
            break;
        }
    }
    Some(out)
}

fn relative_name(base: &Path, full: &Path, fallback: &str) -> String {
    full.strip_prefix(base)
        .map(|r| r.to_string_lossy().into_owned())
        .unwrap_or_else(|_| fallback.to_string())
}

/// 通用树(clipboard/modules/runtime/versions/logs/snapshots):计数计字节,
/// 策略注记照 §2 原文档位给;clipboard 的 index.json 额外扫外部引用。
fn inventory_tree(
    root: &Path,
    path: &Path,
    spec: &ClassSpec,
    probe: &Probe,
    limits: &InventoryLimits,
) -> ClassInventory {
    let mut c = ClassInventory::absent(spec);
    let Some(walked) = walk_tree(probe, path, limits) else {
        return c;
    };
    c.present = true;
    c.format = Format::FileTree;
    c.items = walked.files;
    c.bytes = walked.bytes;
    c.partial = walked.partial;
    if walked.partial {
        note_push(&mut c, limits, "触顶或部分条目读不开,数字是下限".into());
    }
    match spec.policy {
        Policy::NotMigrated if spec.key == "runtime" => note_push(
            &mut c,
            limits,
            "按设计不迁:运行期生成件在新运行时重新产生(§2 frpc runtime 行)".into(),
        ),
        Policy::NotMigrated => note_push(
            &mut c,
            limits,
            "默认不直接搬迁/共享旧目录,报告留待逐模块选择(§2 第三方程序目录行)".into(),
        ),
        Policy::ReportOnly if spec.key == "snapshots" => note_push(
            &mut c,
            limits,
            "自动快照 ≠ 迁移 ≠ 全量备份(§5),此处仅盘点原快照目录".into(),
        ),
        Policy::ReportOnly => note_push(&mut c, limits, "默认只报告,不强制搬迁(§2)".into()),
        Policy::Pending => {}
    }
    if spec.key == "clipboard" {
        let index = path.join("index.json");
        let mut ic = ClassInventory::absent(spec);
        let aud = json_head_audit(&index, root, probe, limits, &mut ic);
        if let Some(aud) = aud {
            c.items = c.items.saturating_add(aud.items);
            for r in aud.refs {
                ref_push(&mut c, limits, r, false);
            }
            for r in aud.refs_missing {
                ref_push(&mut c, limits, r, true);
            }
        }
        if !ic.notes.is_empty() {
            for n in ic.notes {
                note_push(&mut c, limits, n);
            }
        }
    }
    c
}

/// 读一个 JSON 文件头并审计(解析失败 → notes;不存在 → None)。
fn json_head_audit(
    path: &Path,
    root: &Path,
    probe: &Probe,
    limits: &InventoryLimits,
    sink: &mut ClassInventory,
) -> Option<JsonAudit> {
    let Ok(md) = probe.metadata(path) else {
        return None;
    };
    if md.len() > limits.max_parse_bytes {
        note_push(
            sink,
            limits,
            format!("{}: 超解析上限,引用未扫", rel_from(root, path)),
        );
        return None;
    }
    let Ok(head) = probe.read_head(path, limits.max_parse_bytes) else {
        note_push(
            sink,
            limits,
            format!("{}: 读不开,引用未扫", rel_from(root, path)),
        );
        return None;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&head) else {
        note_push(
            sink,
            limits,
            format!(
                "{}: JSON 解析失败(隔离处理,禁止空覆盖)",
                rel_from(root, path)
            ),
        );
        sink.partial = true;
        return None;
    };
    Some(audit_json(&value, root, probe, limits))
}

fn rel_from(root: &Path, p: &Path) -> String {
    safe(relative_name(root, p, &p.to_string_lossy()))
}

/// 只读遍历 JSON 值:条数形状、`dpapi:` 计数、外部路径引用提取。
/// 深度/节点数封顶(病态文件不许把预检拖死);**值本身永不返回给调用方**。
fn audit_json(
    value: &serde_json::Value,
    root: &Path,
    probe: &Probe,
    _limits: &InventoryLimits,
) -> JsonAudit {
    let mut a = JsonAudit {
        items: 0,
        format: match value {
            serde_json::Value::Array(_) => Format::JsonArray,
            serde_json::Value::Object(_) => Format::JsonObject,
            _ => Format::Unparsed,
        },
        dpapi: 0,
        refs: Vec::new(),
        refs_missing: Vec::new(),
        overflow: false,
    };
    a.items = match value {
        serde_json::Value::Array(v) => v.len() as u64,
        serde_json::Value::Object(m) => m.len() as u64,
        _ => 1,
    };
    let mut budget: u64 = 200_000;
    let mut stack: Vec<(&serde_json::Value, u32)> = vec![(value, 0)];
    while let Some((v, depth)) = stack.pop() {
        if budget == 0 || depth > 64 {
            a.overflow = true;
            break;
        }
        budget -= 1;
        match v {
            serde_json::Value::Array(items) => stack.extend(items.iter().map(|x| (x, depth + 1))),
            serde_json::Value::Object(map) => stack.extend(map.values().map(|x| (x, depth + 1))),
            serde_json::Value::String(s) => {
                if s.starts_with("dpapi:") {
                    a.dpapi += 1; // 只计数,值不进报告(§2:历史 dpapi: 判失效)
                } else if looks_pathish(s) {
                    let p = Path::new(s);
                    // 根内自引用(blobs 的绝对形态)不算外部引用;根外才记。
                    if !under(root, p) {
                        match probe.metadata(p) {
                            Ok(_) => a.refs.push(safe(s.as_str())),
                            Err(_) => a.refs_missing.push(safe(s.as_str())),
                        }
                    }
                }
            }
            _ => {}
        }
    }
    a
}

/// `p` 是否位于 `root` 之内(含相等;Windows 口径大小写不敏感)。
fn under(root: &Path, p: &Path) -> bool {
    path_same_ci(root, p) || components_prefix_ci(p, root)
}

fn looks_pathish(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
        || s.starts_with(r"\\")
        || s.starts_with('/')
}

/// catch-all:根一级条目里未被任何类别认领的,列名报数(「未选数据也要列出」§4-2),
/// 一律 policy=NotMigrated(保留不删不猜,§2「没有批准迁入的模块,其旧数据保留并报告排除」)。
fn inventory_unlisted(root: &Path, probe: &Probe, limits: &InventoryLimits) -> ClassInventory {
    let mut c = ClassInventory {
        class: "unlisted".into(),
        label: "未列条目".into(),
        rel_path: ".".into(),
        present: false,
        format: Format::FileTree,
        policy: Policy::NotMigrated,
        items: 0,
        bytes: 0,
        partial: false,
        external_refs: Vec::new(),
        external_refs_missing: 0,
        notes: Vec::new(),
    };
    let Some(entries) = probe.read_dir(root) else {
        return c;
    };
    c.present = !entries.is_empty();
    for e in entries.iter().take(limits.entries_per_class as usize) {
        let name = e.file_name().to_string_lossy().into_owned();
        if CLASS_SPECS
            .iter()
            .any(|s| s.rel.split('/').next().unwrap_or(s.rel) == name)
        {
            continue;
        }
        c.items += 1;
        if let Ok(md) = probe.metadata(&e.path()) {
            if md.is_file() {
                c.bytes = c.bytes.saturating_add(md.len());
            }
        }
        note_push(&mut c, limits, format!("{name}: 未识别条目,保留不迁、待裁"));
    }
    if entries.len() as u64 > limits.entries_per_class {
        c.partial = true;
    }
    note_push(
        &mut c,
        limits,
        "未列条目按设计一律不删除(§2/§4-9 回退纪律)".into(),
    );
    c
}

// ── 第 3 步:预检 ─────────────────────────────────────────────────

/// 搬家一步的输入(本模块**只预检它,绝不执行它**)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub source: PathBuf,
    pub target: PathBuf,
    /// 留多少磁盘余量给临时/解压/系统(调用方定,底层不写死 —— volume::for_target 同口径)。
    pub reserve_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    /// 通过(带证据)
    Ok,
    /// 不阻断,但带着事实继续(话术必须出现,不许吞)
    Caution,
    /// 阻断(硬冲突,搬家步不许进)
    Blocked,
    /// 探不到/验不了 —— 按 Caution 归并进结论,绝不按 Ok 算
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckItem {
    /// 机器可读稳定键(target_independence / disk_room / target_path / running_writers)
    pub id: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// 全项通过
    Green,
    /// 可继续但要机主知情(注意/未知都在这一档)
    Caution,
    /// 阻断
    Blocked,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Green => "放行(全项通过)",
            Verdict::Caution => "带注意放行(需机主知情,未宣称一致快照)",
            Verdict::Blocked => "阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrecheckReport {
    pub source: String,
    pub target: String,
    /// 磁盘判定用的需求估算(盘上盘点合计 + 预留;saturating)。
    pub need_bytes: u64,
    pub reserve_bytes: u64,
    pub items: Vec<CheckItem>,
    pub blockers: Vec<String>,
    pub cautions: Vec<String>,
    pub verdict: Verdict,
}

/// 预检四项(§4-3):目标独立、磁盘余量、路径可用、运行中写入者。
/// **没有任何一项允许把「不知道」折成「可以」**。
pub fn precheck(
    plan: &MigrationPlan,
    inventories: &[RootInventory],
    product: &Product,
    surfaces: &dyn Surfaces,
    probe: &Probe,
) -> PrecheckReport {
    let mut items: Vec<CheckItem> = Vec::new();

    // 1. 目标根独立性:同根/互相嵌套 → 阻断(§4-3「目标独立」;hanxi migrate_home.go
    //    的「exe 住旧家里 → 搬家等于把母亲搬进子宫」同一族防线,双向都防)。
    let (rel, rel_detail) = path_relation(plan.source.clone(), plan.target.clone(), probe);
    let independent = matches!(rel, Relation::Disjoint);
    items.push(CheckItem {
        id: "target_independence".into(),
        status: if independent {
            CheckStatus::Ok
        } else {
            CheckStatus::Blocked
        },
        detail: safe(rel_detail),
    });

    // 2. 磁盘余量:源不存在于盘点(未选/没盘过)→ 需求按预留估并注明;
    //    探不到 → Unknown(不猜够);探到 → 饱和算术比大小。
    let est = inventories
        .iter()
        .find(|iv| path_str_eq(iv.root.as_str(), &plan.source.to_string_lossy()))
        .map(|iv| iv.pending_bytes);
    let mut need_note = String::new();
    let need = match est {
        Some(pending) => pending.saturating_add(plan.reserve_bytes),
        None => {
            need_note = "源根不在本次盘点清单内,估算退化为「仅预留量」".to_string();
            plan.reserve_bytes
        }
    };
    let ask_dir = nearest_existing_dir(plan.target.as_path(), probe);
    let disk_item = match ask_dir {
        None => CheckItem {
            id: "disk_room".into(),
            status: CheckStatus::Blocked,
            detail: safe("目标路径没有任何已存在的父目录,落不到卷上 — 无从问余量"),
        },
        Some(dir) => match surfaces.disk(&dir) {
            DiskReading::Unknown(why) => CheckItem {
                id: "disk_room".into(),
                status: CheckStatus::Unknown,
                detail: safe(format!("磁盘余量探不到:未知(≠够)。原因 {why}")),
            },
            DiskReading::Known(sp) => {
                if sp.fits(need, 0) {
                    CheckItem {
                        id: "disk_room".into(),
                        status: CheckStatus::Ok,
                        detail: safe(format!(
                            "可用 {} ≥ 需要 {}(含预留 {},{})",
                            fmt_bytes(sp.free_bytes),
                            fmt_bytes(need),
                            fmt_bytes(plan.reserve_bytes),
                            need_note
                        )),
                    }
                } else {
                    CheckItem {
                        id: "disk_room".into(),
                        status: CheckStatus::Blocked,
                        detail: safe(format!(
                            "还差 {}(可用 {},需要 {} 含预留 {},{})",
                            fmt_bytes(sp.short_by(need, 0)),
                            fmt_bytes(sp.free_bytes),
                            fmt_bytes(need),
                            fmt_bytes(plan.reserve_bytes),
                            need_note
                        )),
                    }
                }
            }
        },
    };
    items.push(disk_item);

    // 3. 路径可用:只读档能证「目录形态对不对」,**写权限证不了就不装证**
    //    (暂存步建目录时才见真章;预检只把「被文件挡路」这种硬冲突拦下来)。
    let target_state = probe.metadata(&plan.target);
    let path_item = match target_state {
        Ok(md) if md.is_dir() => CheckItem {
            id: "target_path".into(),
            status: CheckStatus::Ok,
            detail: safe("目标根已存在(目录形态可用)"),
        },
        Ok(_) => CheckItem {
            id: "target_path".into(),
            status: CheckStatus::Blocked,
            detail: safe("目标路径被同名文件/异形条目挡路"),
        },
        Err(_) => CheckItem {
            id: "target_path".into(),
            status: CheckStatus::Caution,
            detail: safe("目标根尚不存在:将在暂存步创建;写权限只读预检不可验,届时验证"),
        },
    };
    items.push(path_item);

    // 4. 运行中写入者(§4-3):在场 → 「有人在写」,不许声称一致快照;
    //    探针不可用 → Unknown;约定 exe 名不在场也只是「进程名级证据」。
    let writers = surfaces.writers(&legacy_exe_names(product));
    let writer_item = match writers {
        WriterScan::Known(list) if list.is_empty() => CheckItem {
            id: "running_writers".into(),
            status: CheckStatus::Ok,
            detail: safe(format!(
                "未发现约定旧 exe 名( {}) 在跑 — 进程名级证据,改名副本不在覆盖面",
                legacy_exe_names(product).join(", ")
            )),
        },
        WriterScan::Known(list) => CheckItem {
            id: "running_writers".into(),
            status: CheckStatus::Caution,
            detail: safe(format!(
                "有人在写:{} — 源应用在场,不能声称一致快照;请关闭源应用或改用已有一致备份(§4-3)",
                list.join(" / ")
            )),
        },
        WriterScan::Unknown(why) => CheckItem {
            id: "running_writers".into(),
            status: CheckStatus::Unknown,
            detail: safe(format!(
                "写入者探针不可用:未知 — 同样不得宣称一致快照。原因 {why}"
            )),
        },
    };
    items.push(writer_item);

    let mut blockers = Vec::new();
    let mut cautions = Vec::new();
    for it in &items {
        let line = format!("[{}] {}", it.id, it.detail);
        match it.status {
            CheckStatus::Blocked => blockers.push(line),
            CheckStatus::Caution | CheckStatus::Unknown => cautions.push(line),
            CheckStatus::Ok => {}
        }
    }
    let verdict = if !blockers.is_empty() {
        Verdict::Blocked
    } else if !cautions.is_empty() {
        Verdict::Caution
    } else {
        Verdict::Green
    };
    PrecheckReport {
        source: safe(plan.source.to_string_lossy()),
        target: safe(plan.target.to_string_lossy()),
        need_bytes: need,
        reserve_bytes: plan.reserve_bytes,
        items,
        blockers,
        cautions,
        verdict,
    }
}

enum Relation {
    Same,
    SourceInsideTarget,
    TargetInsideSource,
    Disjoint,
}

/// 目录树关系判定:存在的路径先 canonicalize(挡 junction/symlink 假独立),
/// 不存在的路径按原路径逐组件比较(Windows 大小写不敏感)。
/// 已知局限如实说:目标尚未创建且父级是链接时,canonicalize 退到存在的最近祖先,
/// 判定仍按那条真实路径走。
fn path_relation(source: PathBuf, target: PathBuf, probe: &Probe) -> (Relation, String) {
    if !looks_absolute(&source) || !looks_absolute(&target) {
        return (
            Relation::Same,
            "源或目标不是绝对路径 — 拒绝按当前目录猜根".into(),
        );
    }
    let s = resolve_existing(&source, probe);
    let t = resolve_existing(&target, probe);
    let same = path_same_ci(&s, &t);
    let rel = if same {
        Relation::Same
    } else if components_prefix_ci(&s, &t) {
        Relation::SourceInsideTarget
    } else if components_prefix_ci(&t, &s) {
        Relation::TargetInsideSource
    } else {
        Relation::Disjoint
    };
    let detail = match rel {
        Relation::Same => format!("目标与源同一目录(源 {},目标 {})", s.display(), t.display()),
        Relation::SourceInsideTarget => {
            format!(
                "源在目标目录树之内(源 {},目标 {})",
                s.display(),
                t.display()
            )
        }
        Relation::TargetInsideSource => {
            format!(
                "目标落在源目录树之内(源 {},目标 {})",
                s.display(),
                t.display()
            )
        }
        Relation::Disjoint => {
            format!(
                "源 {src} 与目标 {dst} 不在同一目录树",
                src = s.display(),
                dst = t.display()
            )
        }
    };
    (rel, detail)
}

/// 已存在的先 canonicalize;不存在退到最近存在祖先 canonicalize 再拼回残段;再不行原样。
fn resolve_existing(p: &Path, probe: &Probe) -> PathBuf {
    if let Ok(c) = probe.canonicalize(p) {
        return c;
    }
    // 找最近的已存在祖先(逐级 parent),解析它,再拼回不存在的残段。
    let mut chain: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p;
    loop {
        if let Ok(c) = probe.canonicalize(cur) {
            let mut out = c;
            for name in chain.iter().rev() {
                out.push(name);
            }
            return out;
        }
        match cur.file_name() {
            Some(name) => {
                chain.push(name.to_os_string());
                match cur.parent() {
                    Some(pp) => cur = pp,
                    None => break,
                }
            }
            None => break,
        }
    }
    p.to_path_buf()
}

fn path_str_eq(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn comp_ci(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    if cfg!(windows) {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    } else {
        a == b
    }
}

fn path_same_ci(a: &Path, b: &Path) -> bool {
    let ac: Vec<_> = a.components().collect();
    let bc: Vec<_> = b.components().collect();
    ac.len() == bc.len()
        && ac
            .iter()
            .zip(bc.iter())
            .all(|(x, y)| comp_ci(x.as_os_str(), y.as_os_str()))
}

/// `a` 是否位于 `b` 之内(不含相等)。
fn components_prefix_ci(a: &Path, b: &Path) -> bool {
    let ac: Vec<_> = a.components().collect();
    let bc: Vec<_> = b.components().collect();
    ac.len() > bc.len()
        && bc
            .iter()
            .zip(ac.iter())
            .all(|(x, y)| comp_ci(x.as_os_str(), y.as_os_str()))
}

/// 从 target 往上找最近已存在的目录(volume::space 的要求;找不到 → None)。
fn nearest_existing_dir(target: &Path, probe: &Probe) -> Option<PathBuf> {
    let mut cur = target;
    loop {
        if let Ok(md) = probe.metadata(cur) {
            if md.is_dir() {
                return Some(cur.to_path_buf());
            }
        }
        cur = cur.parent()?;
    }
}

// ── 总装配 + 两件产出 ────────────────────────────────────────────

/// 一次预检的请求(发现面的 exe 目录可换,盘点的上界可换;外部事实全走 [`Surfaces`] 设口)。
#[derive(Debug, Clone)]
pub struct PreflightRequest {
    pub product: &'static Product,
    pub exe_dir: PathBuf,
    pub plan: Option<MigrationPlan>,
    pub limits: InventoryLimits,
}

impl PreflightRequest {
    /// 实机默认:exe_dir = 当前进程所在目录;不带搬家计划(纯发现+盘点)。
    pub fn new(product: &'static Product) -> crate::Result<Self> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .ok_or_else(|| crate::Error::NoDataRoot("当前进程路径不可得,预检拒绝按 . 猜".into()))?;
        Ok(Self {
            product,
            exe_dir,
            plan: None,
            limits: InventoryLimits::default(),
        })
    }
}

/// 完整预检报告(机器可读清单本体)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreflightReport {
    pub schema: u32,
    pub generated_at: String,
    pub discovery: DiscoveryReport,
    pub inventories: Vec<RootInventory>,
    pub precheck: Option<PrecheckReport>,
}

/// 跑满三步:发现 → 对每个存在的候选盘点 → (给了计划才)预检。
/// 永不 Err:一切失败形态都折进报告(present=false / partial / Unknown 档),
/// 因为消费方是设置页 —— 「拿到事实」永远比「拿到一个 io::Error」有用(dirstats 同理由)。
pub fn run(req: &PreflightRequest, surfaces: &dyn Surfaces, probe: &Probe) -> PreflightReport {
    let specs = convention_specs(req.product, surfaces, &req.exe_dir, probe);
    let discovery = discover(&specs, req.product, probe);
    let inventories: Vec<RootInventory> = discovery
        .candidates
        .iter()
        .filter(|c| c.exists && c.is_dir && !c.empty)
        .map(|c| inventory(Path::new(&c.path), req.product, probe, &req.limits))
        .collect();
    let precheck = req
        .plan
        .as_ref()
        .map(|plan| precheck(plan, &inventories, req.product, surfaces, probe));
    PreflightReport {
        schema: SCHEMA_VERSION,
        generated_at: stamp_now(),
        discovery,
        inventories,
        precheck,
    }
}

fn stamp_now() -> String {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    logging::stamp_text(
        i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        d.subsec_millis(),
        logging::local_offset_min(),
    )
}

impl PreflightReport {
    /// 机器可读清单(serde JSON)。落盘请走 `jsonstore::save_json`,本模块不自己写文件。
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }

    /// 人读摘要:**一行一条**,直接铺设置页的列表;无换行(判据测试钉死)。
    pub fn human_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!(
            "预检 @ {} · 清单 schema v{}",
            self.generated_at, self.schema
        ));
        if self.discovery.probed == 0 {
            lines.push(safe(
                "发现:约定位置清单为空(未设 BAIGONG_MIGRATION_SOURCE,无绑定/注册表/同级线索) — 没找到候选;只探约定位置,未遍历全盘",
            ));
        } else {
            lines.push(safe(format!(
                "发现:探了 {} 个约定位置,存在有效候选 {} 个 — 只探约定位置,未遍历全盘",
                self.discovery.probed, self.discovery.found
            )));
        }
        for c in &self.discovery.candidates {
            lines.push(safe(format!(
                "候选· {path} — {origin} · {state}{form}{marks}",
                path = c.path,
                origin = origin_label(c.origin),
                state = if c.exists {
                    if c.empty {
                        "存在但空"
                    } else {
                        "存在"
                    }
                } else {
                    "不存在"
                },
                form = if c.exists {
                    format!(" · {}", c.form.label())
                } else {
                    String::new()
                },
                marks = if c.evidence.is_empty() {
                    String::new()
                } else {
                    format!("(证据: {})", c.evidence.join(", "))
                }
            )));
        }
        for iv in &self.inventories {
            let total = format!(
                "盘点 {} — 合计 {} 项 · {}{}",
                iv.root,
                iv.total_items,
                fmt_bytes(iv.total_bytes),
                if iv.partial { "(未数完,下限)" } else { "" }
            );
            lines.push(safe(total));
            for cl in &iv.classes {
                if !cl.present {
                    continue;
                }
                lines.push(safe(format!(
                    "  · {}({}):{} 条 · {} · {}{}",
                    cl.label,
                    cl.format.label(),
                    cl.items,
                    fmt_bytes(cl.bytes),
                    policy_label(cl.policy),
                    if cl.partial { " · 下限" } else { "" }
                )));
                for n in &cl.notes {
                    lines.push(safe(format!("      ⚠ {n}")));
                }
                for r in &cl.external_refs {
                    lines.push(safe(format!("      ↗ 外部引用 {r}")));
                }
                if cl.external_refs_missing > 0 {
                    lines.push(safe(format!(
                        "      ↗ 外部引用失效 {} 处(路径见上,标记为丢失)",
                        cl.external_refs_missing
                    )));
                }
            }
        }
        if let Some(pc) = &self.precheck {
            lines.push(safe(format!("预检 {} → {}", pc.target, pc.verdict.label())));
            for it in &pc.items {
                lines.push(safe(format!(
                    "  · [{}] {} — {}",
                    it.id,
                    status_label(it.status),
                    it.detail
                )));
            }
        }
        lines
    }

    /// 一行结论(设置页徽标/按钮旁的短文本)。
    pub fn headline(&self) -> String {
        let found = self.discovery.found;
        let unconv: usize = self
            .inventories
            .iter()
            .flat_map(|iv| iv.classes.iter())
            .map(|c| c.notes.len())
            .sum();
        let verdict = match &self.precheck {
            Some(pc) => format!("预检 {}", pc.verdict.label()),
            None => "未指定目标(仅发现+盘点)".into(),
        };
        safe(format!(
            "发现 {found} 个源根 · 注意 {unconv} 条 · {verdict}",
        ))
    }
}

fn origin_label(o: Origin) -> &'static str {
    match o {
        Origin::EnvVar => "环境变量指定",
        Origin::BindPointer => "绑定指针",
        Origin::RegistryRun => "注册表约定",
        Origin::AppData => "APPDATA 约定",
        Origin::ExeSibling => "exe 同级约定",
    }
}

fn policy_label(p: Policy) -> &'static str {
    match p {
        Policy::Pending => "待转换",
        Policy::ReportOnly => "只报告",
        Policy::NotMigrated => "按设计不迁",
    }
}

fn status_label(s: CheckStatus) -> &'static str {
    match s {
        CheckStatus::Ok => "通过",
        CheckStatus::Caution => "注意",
        CheckStatus::Blocked => "阻断",
        CheckStatus::Unknown => "未知",
    }
}

/// 人类可读字节数(报告专用;不做单位国际化 —— 机主读的是中文)。
pub fn fmt_bytes(n: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * KIB;
    const GIB: u64 = MIB * KIB;
    const TIB: u64 = GIB * KIB;
    if n < KIB {
        format!("{n} B")
    } else if n < MIB {
        format!("{:.1} KiB", n as f64 / KIB as f64)
    } else if n < GIB {
        format!("{:.1} MiB", n as f64 / MIB as f64)
    } else if n < TIB {
        format!("{:.1} GiB", n as f64 / GIB as f64)
    } else {
        format!("{:.1} TiB", n as f64 / TIB as f64)
    }
}

/// 文件内容指纹(只读;「逐字节不变」判据用的哈希)。
/// 暴露给集成测试当快照工具,同时给将来校验步留一个同源口。
pub fn fingerprint(path: &Path, probe: &Probe) -> std::io::Result<(u64, u64)> {
    let md = probe.metadata(path)?;
    let bytes = probe.read_head(path, u64::MAX)?;
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    Ok((h.finish(), md.len()))
}
