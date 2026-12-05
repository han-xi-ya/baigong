//! 「导入本机已装副本」的引擎件(D52 批 B:flclash 与 airsnip 共用这一条链)。
//!
//! # 这条链要成立什么事实
//! 机主磁盘上已经有一份跑着/躺着的上游便携目录,百工把它**复制**进自己的版本树并落账,
//! 原目录一个字节都不动。判据档 = [`ProofClass::SyncReceipt`](bg_artifact::spec::ProofClass):
//! 复制与记账由百工自己同步做完,不经消息队列、不受 UIPI 影响,**成功即版本目录出现新条目**
//! —— 所以本模块的每条回执都必须是"盘上真发生了什么",不许写"无法确认送达"
//! (那是对已成功的事实撒谎),也不许在没落账时说"已导入"。
//!
//! # 上游出处(hanxi,逐条对齐)
//! - 运行中守卫:`flclash/service.go:336-344` `ImportLocal` 同步返回 `(Info, error)`,
//!   `StateRunning | StateExternal` 直接以「FlClash 正在运行，请先退出再导入」回绝;
//!   `airsnip/service.go:342-346` 同形(理由原文「Windows 下运行中的 exe 文件被独占，拷贝必然失败」)。
//! - 源侧判据:`airsnip/version/manager.go:499-514` `resolveImportRoot`(根命中优先,
//!   其次**唯一**单层子目录)+ `:426-429` 主程序"存在 + 普通文件 + 非空"。
//! - 版本号:`flclash/version/manager.go:347-357` 取 PE FileVersion,**探测失败退
//!   `imported-<sha256 前 12 hex>` 内容哈希**(同内容必同版本,与_clock_无关);
//!   airsnip 多一档名字嗅探(`manager.go:431-443`、`:487-499` 官方包名自带 x.y.z)。
//!   百工按同一顺序:PE 版本资源 → 源目录名嗅探 → 内容哈希,**绝不编版本号**。
//! - 已存在即拒:`flclash/version/manager.go:359-361`「版本 %s 已安装，请先卸载再导入」;
//!   不覆盖、不合并,与 `bg_artifact::tree::Tree::install` 的「版本已存在」同一条纪律。
//! - 黑名单整搬:`flclash/version/manager.go:363-401` + `:413-427` `isTempLike`
//!   (`.tmp` 尾、`~` 头、`-wal`/`-shm`、`desktop.ini`、`thumbs.db`,以及我们自己的 `meta.json`)。
//!   **airsnip 侧的口径更窄**(`copyImportedFiles` 只收主程序 + LICENSE/README/THIRD-PARTY,
//!   `manager.go:525+`),百工本轮取"整搬减垃圾"这一条并让两家共用(差异属声明面数据,
//!   `Spec` 里没有收纳清单可放;补位建议见交付汇报)。
//! - 首版即使用版本(N24):`flclash/service.go:346-349`、`airsnip/service.go:353-357`
//!   「没有任何版本时,第一个到手的版本默认=使用版本」→ [`bg_artifact::tree::Tree::set_active`]。
//!
//! # 与 `Tree::install` / 装配根通道链的同口径清单
//! | 判据 | 单源出处 | 本模块 |
//! |---|---|---|
//! | 账本结构 | [`bg_artifact::tree::Meta`]（`imported: true`） | [`write_ledger`] |
//! | 版本目录命名 | [`bg_artifact::tree::installed_dir_name`] | [`stage`] 第 9 步(不抄第二份规则) |
//! | 落位根/必含件 | [`bg_artifact::tree::locate_anchor`] + [`bg_artifact::tree::check_required`] | 源侧与中转侧各跑一次(同函数) |
//! | 磁盘余量预检 | [`bg_artifact::fetch::DiskBudget::check`] + `Stage::Unpack` | 任何写盘之前 |
//! | 取消纪律 | [`crate::installctl::Ticket`]（按模块互斥，Drop 摘牌） | [`import_spec`] 开单 |
//! | 事务账本 | [`bg_artifact::journal::Journal`] `Op::Unpacking` | begin → finish / 取消 abort |
//! | 落点边界 | `bootstrap::require_within` 的尺 = [`bg_win32::nsis::is_under_dir`] | [`require_within`] |
//! | 中转区位置 | `bootstrap::channel_scratch` 的约定(`versions/.channels/<id>-<ver>-<形态>`) | [`scratch_dir`] 形态段 = `import` |
//!
//! 中转区为什么必须住在 `module_dir` **外面**:airsnip 的 `layout.tree_prefix` 是空串,
//! `installed_dirs()` 的"去前缀 + 取末段 + 能 parse 成版本"三关对 `.staging_0.7.0` 这种名字
//! **全部通过**,整个事务期间会被当成一版已装(档案 #31 同族的"半个版本上屏")。`.channels/`
//! 与模块目录同级、不在任何枚举面里,同卷、随 journal 回收。
//!
//! # 重解析点纪律(为什么是"拒"而不是"跳过")
//! `bg_kernel::dirstats` 的口径是"链接恒不计数、恒不进入"(数体积时少算一项无害);导入不同,
//! 少搬一项 = 落进去的副本**跑不起来**却记成"已导入",那是假账。故本模块对源树里(套件根
//! 以下)的符号链接/junction/任何 `FILE_ATTRIBUTE_REPARSE_POINT` **整笔出局**,并且在**写盘之前**
//! 扫出来 —— 机主挑的目录里有一条链,说明他挑的不是"一个自洽的便携目录",话术要点名是哪条。
//! 源根本身按用户所选放行(那是他指的那扇门,跟随它不构成"跳出",真正的边界在落点一侧)。

use std::path::{Path, PathBuf};

use bg_artifact::fetch::{self, DiskBudget, Stage};
use bg_artifact::journal::{Journal, Op};
use bg_artifact::spec::{Messenger, Spec};
use bg_artifact::tree::{check_required, installed_dir_name, locate_anchor, Meta, Tree};
use bg_artifact::Cancel;
use bg_kernel::dirstats::Fact;

use crate::Core;

/// 账本文件名(与 `tree::Tree::install` 与 `bootstrap::LEDGER_FILE` 同值;两处都是私有常量,
/// 本模块按边界不能改它们,故留第三份字面量并在汇报里登记收口建议)。
const LEDGER_FILE: &str = "meta.json";
/// 递归上限:源树深度超过它就不复制了(链接已在扫描段出局,这一档防的是畸形深树爆栈)。
const MAX_DEPTH: u32 = 64;
/// 中转区形态段:`versions/.channels/<id>-<版本>-import`。
const SCRATCH_KIND: &str = "import";
/// PE 资源块读取上限(版本资源实际 <4KB;给足冗余同时挡一个坏 PE 让我们分配巨块)。
const MAX_VERSION_BLOCK: usize = 1 << 20;

/// 一次导入请求:`module_id` = 注册表键(兼作 `versions/<id>/` 目录名),
/// `source` = 机主挑的本机目录(含主程序;可带一层解压目录)。
#[derive(Debug, Clone)]
pub struct ImportRequest {
    pub module_id: &'static str,
    pub source: PathBuf,
}

/// 源侧拒绝的档位。**每一档都是一句给人看的话**(见 [`SourceRefusal::message`]),
/// 且都发生在**第一个字节写盘之前** —— 源侧的问题不该让托管根留下任何东西。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceRefusal {
    /// 路径不存在(打错、已删、盘没插)。
    NotFound(PathBuf),
    /// 指到了文件上:导入的宾语是**目录**,不是 exe。
    NotDirectory(PathBuf),
    /// 空目录:没有任何可收纳的条目。
    Empty(PathBuf),
    /// 根与唯一单层子目录里都没有可用主程序(`layout.anchor` 档)。
    NoAnchor { source: PathBuf, anchor: String },
    /// 主程序在场但 `layout.required` 的必含件缺失(piik 型多锚模块专用档,
    /// 现有五份 spec 的 required 全为空 → 这一档今天不会被生产路径命中)。
    MissingRequired { source: PathBuf, reason: String },
    /// 源树里有符号链接/重解析点(头注「为什么是拒」)。
    Reparse(PathBuf),
    /// 目录读不开(权限/共享冲突/元数据取不到)。
    Unreadable { path: PathBuf, reason: String },
    /// 源树层级超过 [`MAX_DEPTH`]（成环的另一种形态：不跟随也可能是被构造出来的深树）。
    TooDeep(PathBuf),
    /// 源就在百工托管根之内:那是导入**之后**的落位,不是本机原件,拒绝自我导入。
    InsideManaged(PathBuf),
}

impl SourceRefusal {
    /// 上屏话术原文(全角逗号/句号与仓库既有回执同形制;路径一律 `display()`)。
    pub fn message(&self) -> String {
        match self {
            SourceRefusal::NotFound(p) => format!("源目录不存在：{}", p.display()),
            SourceRefusal::NotDirectory(p) => format!(
                "{} 不是目录：导入要选的是**放着主程序的那个文件夹**，不是 exe 本身",
                p.display()
            ),
            SourceRefusal::Empty(p) => format!("源目录是空的，没有可导入的文件：{}", p.display()),
            SourceRefusal::NoAnchor { source, anchor } => format!(
                "源目录（及其单层子目录）未找到可用的 {anchor}：{}（若上游主程序另有名字，请先在 spec 里把 layout.anchor 填对）",
                source.display()
            ),
            SourceRefusal::MissingRequired { source, reason } => format!(
                "源目录 {} 缺必含件：{reason}",
                source.display()
            ),
            SourceRefusal::Reparse(p) => format!(
                "源目录里有符号链接或重解析点，百工不跟随：{}（请把该条目换成真实目录/文件后再导入）",
                p.display()
            ),
            SourceRefusal::Unreadable { path, reason } => format!(
                "源目录不可访问：{}（{reason}）",
                path.display()
            ),
            SourceRefusal::TooDeep(p) => format!(
                "源目录层级超过 {} 层，疑似环状结构，取消导入：{}",
                MAX_DEPTH,
                p.display()
            ),
            SourceRefusal::InsideManaged(p) => format!(
                "源目录在百工托管根之内（{}）：那是导入后的落位，不是本机原件",
                p.display()
            ),
        }
    }
}

/// 导入结果。四档与 dispatch 臂一一对应:
/// - [`Imported`](ImportOutcome::Imported) = 盘上真有新版本目录 + 账本行(同步回执即事实);
/// - [`RefusedRunning`](ImportOutcome::RefusedRunning) = 实例在场,**什么都没复制**;
/// - [`RefusedSource`](ImportOutcome::RefusedSource) = 源侧不合格,**什么都没写**;
/// - [`Failed`](ImportOutcome::Failed) = 落位段失败(已零残留回滚)或前置冲突(版本已存在/盘不够/取消)。
#[derive(Debug, Clone)]
pub enum ImportOutcome {
    Imported {
        /// 记账用的版本原文(真版本或 `imported-<sha256 前 12 hex>`)
        version: String,
        /// 落位目录(`versions/<id>/<tree_prefix><version>`)
        dir: PathBuf,
        /// 实际复制的字节数(垃圾件不计,与账本同源)
        bytes: u64,
    },
    RefusedRunning,
    RefusedSource(SourceRefusal),
    Failed(String),
}

impl ImportOutcome {
    /// 给人看的一句话(**dispatch 臂照抄原文,不要在它外面再拼前缀**)。
    /// 产品名取 `spec.name_cn`(百工单源),不硬编码上游商标名 ——
    /// hanxi 那句「FlClash 正在运行，请先退出再导入」里的产品名在它自己代码里也是常量拼接。
    pub fn message(&self, spec: &Spec) -> String {
        match self {
            ImportOutcome::Imported {
                version,
                dir,
                bytes,
            } => format!(
                "已导入 {version}（{} 字节 → {}），原件未改动",
                fmt_bytes(*bytes),
                dir.display()
            ),
            ImportOutcome::RefusedRunning => {
                format!("{} 正在运行，请先退出再导入", spec.name_cn)
            }
            ImportOutcome::RefusedSource(s) => s.message(),
            ImportOutcome::Failed(m) => m.clone(),
        }
    }

    /// dispatch 臂可直接下发的回执载荷(SyncReceipt 档:成功就说成功,拒与败都带原因)。
    ///
    /// 键位与既有动作同源:`ok`/`message`/`error` 沿用 `hosted_action` 的形状,
    /// `imported` + `refused` 是本动作的两位事实(**成功即版本目录出现新条目**,
    /// 与 `MUTATING_ACTIONS` 的"回执后重拉总览"配合)。`refused` 的稳定取值清单见
    /// [`ImportOutcome::tag`];取消档的 `error` 以 [`bg_artifact::Error::CANCELLED_PREFIX`]
    /// 开头,泵按前缀判"这是取消不是故障"(`pump::is_cancel_note` 同判据)。
    pub fn payload(&self, spec: &Spec) -> serde_json::Value {
        let message = self.message(spec);
        match self {
            ImportOutcome::Imported {
                version,
                dir,
                bytes,
            } => serde_json::json!({
                "ok": true,
                "imported": true,
                "refused": serde_json::Value::Null,
                "version": version,
                "dir": dir.to_string_lossy(),
                "bytes": bytes,
                "message": message,
            }),
            other => serde_json::json!({
                "ok": false,
                "imported": false,
                "refused": other.tag(),
                "error": message,
                "message": message,
            }),
        }
    }

    /// 拒绝档的稳定标记(给日志与后续消费点用,不进话术)。
    pub fn tag(&self) -> &'static str {
        match self {
            ImportOutcome::Imported { .. } => "none",
            ImportOutcome::RefusedRunning => "running",
            ImportOutcome::RefusedSource(SourceRefusal::NotFound(_)) => "source_missing",
            ImportOutcome::RefusedSource(SourceRefusal::NotDirectory(_)) => "source_not_dir",
            ImportOutcome::RefusedSource(SourceRefusal::Empty(_)) => "source_empty",
            ImportOutcome::RefusedSource(SourceRefusal::NoAnchor { .. }) => "source_no_anchor",
            ImportOutcome::RefusedSource(SourceRefusal::MissingRequired { .. }) => {
                "source_missing_required"
            }
            ImportOutcome::RefusedSource(SourceRefusal::Reparse(_)) => "source_reparse",
            ImportOutcome::RefusedSource(SourceRefusal::Unreadable { .. }) => "source_unreadable",
            ImportOutcome::RefusedSource(SourceRefusal::TooDeep(_)) => "source_too_deep",
            ImportOutcome::RefusedSource(SourceRefusal::InsideManaged(_)) => "source_self",
            ImportOutcome::Failed(_) => "failed",
        }
    }

    /// 成功档的版本号(其余档为 None)。泵/日志用它标"这一版刚上屏"。
    pub fn version(&self) -> Option<&str> {
        match self {
            ImportOutcome::Imported { version, .. } => Some(version),
            _ => None,
        }
    }

    /// 是否已落位(判据 = 版本目录出现新条目,与 `SyncReceipt` 档同一件事)。
    pub fn is_imported(&self) -> bool {
        matches!(self, ImportOutcome::Imported { .. })
    }
}

/// 生产入口:按 `module_id` 查注册表拿托管 spec,再走 [`import_spec`]。
///
/// 归 `import_spec` 管的是"这一单在跑登记 + 运行中守卫";本函数只多两件事:
/// 未登记模块与"不是托管模块"(无 spec)的拒语 —— 宁拒不猜,不替不存在的 spec 编一条落位规则。
pub fn import(core: &Core, req: &ImportRequest) -> ImportOutcome {
    let Some(module) = core.registry.get(req.module_id) else {
        return ImportOutcome::Failed(format!(
            "未登记模块 {:?}，无从导入（注册表里没有这个名字）",
            req.module_id
        ));
    };
    let Some(spec) = module.spec() else {
        return ImportOutcome::Failed(format!(
            "{} 不是托管模块（没有 spec），导入链不适用",
            req.module_id
        ));
    };
    import_spec(core, spec, &req.source)
}

/// 带守卫的完整链:按模块互斥开单 → 运行中守卫 → 落位段 [`import_tree`]。
///
/// 两条顺序判据,都是"不许复制一半再报错"的组成部分:
/// 1. **先开单再守卫**:`installctl::begin` 的 Drop 负责摘牌,守卫拒与落位失败走同一条出口;
///    登记表里已有本模块的单(下载/卸载/上一笔导入还在跑)就直接拒手 —— 不去 `begin` 覆盖它,
///    否则会把别人那单的取消位置亮(见 `installctl::begin` 的 warn 分支),那是替用户打断一个
///    正在跑的装卸,不是导入该有的礼貌。
/// 2. **守卫在任何一个字节写盘之前**:[`live_instance`] 命中即回,托管根里不会多出半棵目录树。
pub fn import_spec(core: &Core, spec: &Spec, source: &Path) -> ImportOutcome {
    if crate::installctl::has(spec.id) {
        return ImportOutcome::Failed(format!("{} 正在处理其他操作，请稍后重试", spec.name_cn));
    }
    let ticket = crate::installctl::begin(spec.id);
    if let Some(pid) = live_instance(core, spec) {
        tracing::info!(module = spec.id, pid, "导入被运行中守卫拒绝:未复制任何文件");
        return ImportOutcome::RefusedRunning;
    }
    let tree = Tree::open(core.versions_root.clone(), spec);
    import_tree(&tree, source, &ticket.cancel)
}

/// 实例在场判据(同步版):`Some(pid)` = 现在不能导入。
///
/// 三条通道,与 `bg_process::Guard::external_pids`(guard.rs:826-845)**同一判据**:
/// 1. 自有实例:装配根 Guard 表里的 pid 还活着(`bootstrap::hosted_uninstall` 同一条);
/// 2. 圈外同名进程:`bg_win32::process::pids_by_name`(已逐个复核存活的名单;名字源
///    `exe.file_name()` 小写,与 Guard 一致);
/// 3. `Messenger::WinCommand` 档的消息窗属主:上游改名/换路径运行时按名枚举会漏,
///    窗口类名是第二条在场通道(hanxi flclash `instance.go:16-26` 的 external 态同族判据)。
///
/// 为什么不用 `Guard::probe().await`:它带 3s TTL 缓存(guard.rs:699-703),导入要的是
/// **此刻**的在场真相;自造一个临时 Guard 只为读缓存外的现值,不如直接走同一批底层原语
/// —— 底层原语本来就是 probe 的组成件,判据没有第二份。
pub fn live_instance(core: &Core, spec: &Spec) -> Option<u32> {
    let own = core
        .guards
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(spec.id)
        .and_then(|guard| guard.pid())
        .filter(|pid| bg_win32::process::is_alive(*pid));
    if own.is_some() {
        return own;
    }
    let name = Path::new(spec.process.exe.trim())
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .filter(|n| !n.is_empty());
    if let Some(name) = name {
        if let Some(pid) = bg_win32::process::pids_by_name(&name).into_iter().next() {
            return Some(pid);
        }
    }
    if matches!(spec.process.messenger, Some(Messenger::WinCommand)) {
        if let Some(class) = spec.process.window_class.as_deref() {
            if let Some(pid) = bg_win32::window::windows_by_class(class, None)
                .into_iter()
                .map(bg_win32::window::window_pid)
                .find(|pid| *pid != 0)
            {
                return Some(pid);
            }
        }
    }
    None
}

/// 落位段(守卫与互斥单之外的一切):复制 → 自检 → 提升 → 写账本 → N24 设使用版本 → 体积缓存失效。
///
/// 公开成独立入口有两个理由:①测试可以喂合成 spec 与现成 `Cancel`,不必先造出一个真在跑的
/// 实例才能驱动它;②将来若有别的装配点(迁移向导"认领本机已装")要复用同一落位事务,
/// 不必共享 [`import_spec`] 的守卫策略。本函数**不看进程、不开取消单**,只保证盘上事务干净。
pub fn import_tree(tree: &Tree<'_>, source: &Path, cancel: &Cancel) -> ImportOutcome {
    match stage(tree, source, cancel) {
        Err(Step::Src(s)) => ImportOutcome::RefusedSource(s),
        Err(Step::Cancelled) => ImportOutcome::Failed(format!(
            "{}导入（未落位，源目录与托管根都没有留下文件）",
            bg_artifact::Error::CANCELLED_PREFIX
        )),
        Err(Step::Failed(m)) => ImportOutcome::Failed(m),
        Ok(done) => {
            // N24 契约(hanxi flclash service.go:346-349 / airsnip :353-357):
            // 之前一个版本都没有 → 这一版就是使用版本。已有 active 指针或已有别的版本时
            // **不动它**(导入不该把用户"正在用 0.7.0"的选择不声不响换掉)。
            if !done.had_versions {
                if let Err(e) = tree.set_active(&done.version) {
                    // 落位已经成功,指针没写成不改这件事:如实留痕、不把成功说成失败,
                    // 也不回滚盘上事实(读侧 `tree::is_imported_token` 已认兜底令牌,
                    // 这条 Err 今天只剩"锚点被人为删掉"一类的真异常)。
                    tracing::warn!(
                        module = tree.spec.id,
                        version = %done.version,
                        %e,
                        "导入落位成功但「使用版本」指针没写成:回落最新已装档"
                    );
                }
            }
            // 体积缓存:新版本目录进场 + 整棵子树的观测作废(与 bootstrap 安装链同两处失效点)
            crate::sizes::invalidate(&done.dir);
            crate::sizes::invalidate(&tree.module_dir());
            tracing::info!(
                module = tree.spec.id,
                version = %done.version,
                bytes = done.bytes,
                dir = %done.dir.display(),
                "本机副本导入完成(原件未改动)"
            );
            ImportOutcome::Imported {
                version: done.version,
                dir: done.dir,
                bytes: done.bytes,
            }
        }
    }
}

/// 落位段成功后的事实(把"要不要补 active 指针"这个判据需要的**事前**状态带出来)。
struct Done {
    version: String,
    dir: PathBuf,
    bytes: u64,
    /// 本次之前该模块是否已有已装版本
    had_versions: bool,
}

/// 内部流转的错误档:`stage` 的每一条出口都折进 [`ImportOutcome`] 的一档。
enum Step {
    Src(SourceRefusal),
    Cancelled,
    Failed(String),
}

impl From<bg_artifact::Error> for Step {
    fn from(e: bg_artifact::Error) -> Self {
        match e {
            bg_artifact::Error::Cancelled => Step::Cancelled,
            other => Step::Failed(other.to_string()),
        }
    }
}

type R<T> = std::result::Result<T, Step>;

/// 落位事务主体。顺序即判据:**所有能白跑的活儿都排在第一次写盘之前**。
fn stage(tree: &Tree<'_>, source: &Path, cancel: &Cancel) -> R<Done> {
    let spec = tree.spec;
    // 源路径两侧空白(机主手敲/粘贴路径):hanxi `strings.TrimSpace(srcDir)` 同位
    // (flclash service.go:345),带空格的目录名在 Explorer 里复制出来很常见。
    let src = trim_path(source);

    // ── 0. 形态闸(先于一切读写)──
    // 包渠道(MSIX)**没有便携版本目录**:已装真相是包注册查询,落位走 packagecache +
    // apppackage 部署,`DECISIONS.md:24 D5` 明令「绝不把 msixbundle 解进 versions/<module>/<ver>
    // 当便携跑」。这条链对包渠道必须**按形态拒**,不能靠"anchor 是空串所以找不到主程序"
    // 的巧合挡路(2026-12-06 与装配根并行核对时点名:巧合不是判据)。
    if crate::pkgchan::is_package_channel(spec) {
        return Err(Step::Failed(format!(
            "{} 是包渠道形态（MSIX），没有可导入的便携版本目录：请走「安装」经包缓存通道部署",
            spec.name_cn
        )));
    }
    // 便携形态靠 `layout.anchor` 认主程序;spec 没填就是**声明面缺件**,不能拿"源目录里找不到"
    // 去骗机主(那样话术里连文件名都是空的),也不能退化成"整目录都搬"。
    if spec.layout.anchor.trim().is_empty() {
        return Err(Step::Failed(format!(
            "{} 的 spec 未声明 layout.anchor，导入链无从认定主程序 —— 宁拒不猜",
            spec.id
        )));
    }
    cancel.check()?;

    // ── 1. 源侧存在性三档 ──
    let md = std::fs::symlink_metadata(&src).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Step::Src(SourceRefusal::NotFound(src.clone())),
        _ => Step::Src(SourceRefusal::Unreadable {
            path: src.clone(),
            reason: e.to_string(),
        }),
    })?;
    // 源根本身允许是链接/junction(那是机主指的那扇门);套件根**以下**的条目才一律不跟随。
    if !md.is_dir() {
        return Err(Step::Src(SourceRefusal::NotDirectory(src.clone())));
    }
    let mut rd = std::fs::read_dir(&src).map_err(|e| {
        Step::Src(SourceRefusal::Unreadable {
            path: src.clone(),
            reason: e.to_string(),
        })
    })?;
    if rd.next().is_none() {
        return Err(Step::Src(SourceRefusal::Empty(src.clone())));
    }
    // ── 2. 套件根定位 + 必含件:源侧先过一遍,白抄一趟树才发现问题是不可接受的 ──
    // 与 Tree::install 的**同一个函数**:airsnip 的"可带一层解压目录"与 flclash 的
    // `anchor_at_root` 硬档因此天然同判据(不在这里重写第二份剥壳规则)。
    let root = match locate_anchor(&src, &spec.layout) {
        Ok(r) => r,
        Err(bg_artifact::Error::AnchorMissing { anchor, .. }) => {
            return Err(Step::Src(SourceRefusal::NoAnchor {
                source: src.clone(),
                anchor,
            }))
        }
        Err(e) => return Err(Step::from(e)),
    };
    // 套件根本身是重解析点(含主程序的那一层包装是个 junction/符号链接)时同样出局:
    // 机主挑的是 `src`,跟随包装层就等于替他把另一棵树抄进托管根。
    if root != src && is_reparse(&root) {
        return Err(Step::Src(SourceRefusal::Reparse(root)));
    }
    check_required(&root, &spec.layout).map_err(|e| {
        Step::Src(SourceRefusal::MissingRequired {
            source: root.clone(),
            reason: e.to_string(),
        })
    })?;
    // 自我导入闸:源已经在托管根里(机主挑了上一次导入的落位目录)→ 拒。
    if bg_win32::nsis::is_under_dir(&root, &tree.root) {
        return Err(Step::Src(SourceRefusal::InsideManaged(root)));
    }
    // ── 3. 预扫描:字节数(磁盘预检)与重解析点(出局)一次走完,零写盘 ──
    let scan = scan_tree(&root)?;
    if let Some(link) = scan.links.first() {
        return Err(Step::Src(SourceRefusal::Reparse(link.clone())));
    }
    if let Some(broken) = scan.broken.first() {
        return Err(Step::Src(SourceRefusal::Unreadable {
            path: broken.clone(),
            reason: "条目元数据取不到或类型异形".into(),
        }));
    }
    // ── 4. 版本令牌:PE 版本资源 → 源目录名嗅探 → 内容哈希 ──
    let anchor = disk_path(&root, &spec.layout.anchor).ok_or_else(|| {
        Step::Src(SourceRefusal::NoAnchor {
            source: src.clone(),
            anchor: spec.layout.anchor.clone(),
        })
    })?;
    let digest = sha256_file(&anchor).map_err(|e| {
        Step::Src(SourceRefusal::Unreadable {
            path: anchor.clone(),
            reason: format!("算内容摘要失败: {e}"),
        })
    })?;
    let version = pe_file_version(&anchor)
        .as_deref()
        .and_then(clean_version)
        .or_else(|| {
            // 名字嗅探(hanxi airsnip manager.go:487-499:官方包名/解压目录名自带 x.y.z)
            [root.file_name(), src.file_name()]
                .into_iter()
                .flatten()
                .find_map(|n| version_from_name(&n.to_string_lossy()))
        })
        .unwrap_or_else(|| format!("imported-{}", &digest[..12.min(digest.len())]));
    cancel.check()?;

    // ── 5. 落点名:命名规则单源 + 边界 + 不覆盖 ──
    let module_dir = tree.module_dir();
    let dest = module_dir.join(installed_dir_name(spec, &version));
    require_within(&tree.root, &dest)?;
    if dest.exists() {
        // hanxi flclash manager.go:360 同句;不覆盖、不合并(账本不许两份真相)
        return Err(Step::Failed(format!(
            "版本 {version} 已安装，请先卸载再导入"
        )));
    }
    let had_versions = !tree.installed_dirs()?.is_empty();
    // 磁盘预检在任何创建动作**之前**:与安装链同一条闸(`DiskBudget::check` + `Stage::Unpack`)。
    // 探针喂**已存在的目录**(`probe_dir` 会从没落盘的 module_dir 退到父级),喂未落盘的路径
    // = Err = None = 预检静默不跑,那是 fetch.rs:565-578 记过的实测坑。
    let probe = fetch::probe_dir(&module_dir).unwrap_or_else(|| tree.root.clone());
    let disk = DiskBudget {
        free_bytes: bg_win32::volume::free_bytes(&probe).ok(),
        package_bytes: 0,
        // 本地导入没有"包"这一档:展开体积 = 源树实测字节和(预扫描顺手算好的,零额外遍历)
        expanded_bytes: scan.bytes,
    };
    disk.check(&probe, Stage::Unpack)?;
    // 模块目录可能压根还没建(首次导入 = 首次落位):`rename` 到不存在的父目录里必失败,
    // 所以与 `Tree::install` 同位补一次 create_dir_all,并**记住是不是我们建的** ——
    // 失败收摊时只有"本单新建且空"的目录才该摘掉(别人那棵版本树碰不得)。
    let fresh_module_dir = !module_dir.exists();
    std::fs::create_dir_all(&module_dir).map_err(|e| bg_artifact::Error::Io {
        path: module_dir.clone(),
        source: e,
    })?;

    // ── 7. 中转区 + journal ──
    let scratch = scratch_dir(tree, &version)?;
    let staging = scratch.join("payload");
    std::fs::create_dir_all(&staging).map_err(|e| bg_artifact::Error::Io {
        path: staging.clone(),
        source: e,
    })?;
    let op = Op::Unpacking {
        module: spec.id.into(),
        version: version.clone(),
        staging: scratch.clone(),
    };
    let mut journal = Journal::open(&tree.root)?;
    journal.begin(&tree.root, op.clone())?;

    let built = (|| -> R<Done> {
        // 复制段:黑名单减垃圾、重解析点当场出局、逐条目查取消位
        let mut written: u64 = 0;
        copy_tree(&root, &staging, 0, cancel, &mut written)?;
        cancel.check()?;
        // 与 Tree::install 同序:剥壳定位 → 必含件自检 → 不可逆段前最后一次位
        let placed = locate_anchor(&staging, &spec.layout)?;
        check_required(&placed, &spec.layout)?;
        cancel.check()?;
        std::fs::rename(&placed, &dest).map_err(|e| bg_artifact::Error::Io {
            path: dest.clone(),
            source: e,
        })?;
        let exe = ledger_exe(&dest, spec)?;
        write_ledger(&dest, spec, &version, &digest, &exe)?;
        Ok(Done {
            version: version.clone(),
            dir: dest.clone(),
            bytes: written,
            had_versions,
        })
    })();

    // ── 8. 收摊:无论成败本单的中转树回收;失败连同半途 dest 一起回滚 ──
    let _ = std::fs::remove_dir_all(&scratch);
    if let Some(parent) = scratch.parent() {
        let _ = std::fs::remove_dir(parent); // 非空即失败:别的模块还在装就留着
    }
    match &built {
        Err(_) => {
            let _ = std::fs::remove_dir_all(&dest);
            // 本单新建且空的模块目录一并摘掉(失败零残留:托管根里不许留下一次白跑的空壳;
            // 已存在的版本树永不触碰)
            if fresh_module_dir {
                let _ = std::fs::remove_dir(&module_dir);
            }
            // 取消按 `Tree::install` 同一收口销账(不该留一笔等 recover 的未提交事务);
            // 其余失败**故意留在账上**:崩溃恢复由下次启动 `Journal::recover` 兜底,
            // 这里销账反而让"盘上有半件"这件事没人认领。
            if let Err(Step::Cancelled) = built {
                if let Err(je) = journal.abort(&tree.root, &op) {
                    tracing::warn!(%je, "取消销账失败:账本留待下次启动 recover");
                }
            }
        }
        Ok(_) => {
            if let Err(e) = journal.finish(&tree.root, &op) {
                tracing::warn!(%e, "落位完成但 journal 销账失败:下次启动 recover 兜底");
            }
        }
    }
    built
}

/// 落位根里主程序的**盘上真名**(大小写以文件系统为准),记进账本的 `exe` 字段。
/// 判据同 `bootstrap::ledger_exe_name`:账本记的路径要能在盘上原样打开。
fn ledger_exe(dest: &Path, spec: &Spec) -> R<PathBuf> {
    disk_path(dest, &spec.layout.anchor)
        .or_else(|| disk_path(dest, &spec.process.exe))
        .map(|p| p.strip_prefix(dest).unwrap_or(p.as_path()).to_path_buf())
        .ok_or_else(|| {
            Step::Failed(format!(
                "落位根 {} 里找不到账本要记的可执行体（锚点 {:?}）—— 拒按不存在的 exe 记已装",
                dest.display(),
                spec.layout.anchor
            ))
        })
}

/// 写账本:同一个 [`Meta`] 形状,`imported: true`(非下载链标记),
/// `origin` = 主程序内容摘要 hex(与 `Tree::install` 的"origin 存摘要"口径一致,
/// 见 `host_view::local_row` 头注;源目录路径不进账本 —— `Meta` 没有那个字段,
/// 记在回执话术与 tracing 里)。`digest` 留 `None`:那是"下载时核过上游声明的摘要"位,
/// 本地导入没有上游声明可核,填了就是假账。
fn write_ledger(dest: &Path, spec: &Spec, version: &str, digest: &str, exe: &Path) -> R<()> {
    let meta = Meta {
        module: spec.id.into(),
        version: version.into(),
        origin: digest.to_string(),
        installed_at: stamp_utc(),
        exe: exe.to_path_buf(),
        digest: None,
        imported: true,
    };
    bg_kernel::jsonstore::save_json(&dest.join(LEDGER_FILE), &meta)
        .map_err(|e| Step::Failed(format!("写账本失败: {e}")))
}

/// 本单独占的中转根:`versions/.channels/<id>-<版本>-import`(约定同 `bootstrap::channel_scratch`)。
fn scratch_dir(tree: &Tree<'_>, version: &str) -> R<PathBuf> {
    let dir = tree
        .root
        .join(".channels")
        .join(format!("{}-{version}-{SCRATCH_KIND}", tree.spec.id));
    require_within(&tree.root, &dir)?;
    std::fs::create_dir_all(&dir).map_err(|e| bg_artifact::Error::Io {
        path: dir.clone(),
        source: e,
    })?;
    Ok(dir)
}

/// 落点必须在托管根**之内**:版本串与 `layout.tree_prefix` 都可能带路径碎片
/// (PE 资源里的版本串是上游写的),拼出的路径一旦折出 `versions/`,那就是往系统目录写。
/// 尺与装配根同一把:[`bg_win32::nsis::is_under_dir`]（词法归一 + 折叠 `..` + 大小写不敏感），
/// 不重写第二份路径数学。
fn require_within(root: &Path, target: &Path) -> R<()> {
    if bg_win32::nsis::is_under_dir(target, root) {
        Ok(())
    } else {
        Err(Step::Failed(format!(
            "落位路径不在托管根 {} 之内,拒写: {}",
            root.display(),
            target.display()
        )))
    }
}

// ─────────────────────────── 源树扫描与复制 ───────────────────────────

/// 一次预扫描的产出:可复制字节和(磁盘预检要它),以及两类出局条目(重解析点/异形条目)
/// 的路径(话术要点名哪一条)。锚点闸排在扫描之前,所以"扫完发现一个文件都没有"不可能出现。
#[derive(Default)]
struct Scan {
    bytes: u64,
    links: Vec<PathBuf>,
    broken: Vec<PathBuf>,
}

/// 显式栈遍历(不用递归:深度由目录形状决定时,一个畸形树就能烧穿栈)。
/// 只读,不写一个字节;链接不进(既不计数也不下探),但要**留下路径**给话术点名。
fn scan_tree(root: &Path) -> R<Scan> {
    let mut st = Scan::default();
    let mut stack: Vec<(PathBuf, u32)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err(Step::Src(SourceRefusal::TooDeep(dir)));
        }
        let rd = std::fs::read_dir(&dir).map_err(|e| {
            Step::Src(SourceRefusal::Unreadable {
                path: dir.clone(),
                reason: e.to_string(),
            })
        })?;
        for entry in rd {
            let Ok(entry) = entry else {
                st.broken.push(dir.clone());
                continue;
            };
            let name = entry.file_name();
            let path = dir.join(&name);
            match fact_of(&entry) {
                Fact::File(bytes) => {
                    if !is_junk(&name.to_string_lossy()) {
                        st.bytes = st.bytes.saturating_add(bytes);
                    }
                }
                Fact::Dir(_) => stack.push((path, depth + 1)),
                Fact::Link => st.links.push(path),
                Fact::Broken => st.broken.push(path),
            }
        }
    }
    Ok(st)
}

/// 单条目复制:常规目录递归、常规文件复制,**重解析点当场出局**(头注「为什么是拒」)。
/// 复制段与预扫描段用的是同一个 [`fact_of`] 分类器,所以"扫出来干净"与"抄进去干净"
/// 不会分叉成两套真相;TOCTOU 窗口(扫描后有人把文件换成链接)由这里兜住。
fn copy_tree(src: &Path, dst: &Path, depth: u32, cancel: &Cancel, written: &mut u64) -> R<()> {
    if depth > MAX_DEPTH {
        return Err(Step::Src(SourceRefusal::TooDeep(src.to_path_buf())));
    }
    std::fs::create_dir_all(dst).map_err(|e| bg_artifact::Error::Io {
        path: dst.to_path_buf(),
        source: e,
    })?;
    let rd = std::fs::read_dir(src).map_err(|e| bg_artifact::Error::Io {
        path: src.to_path_buf(),
        source: e,
    })?;
    for entry in rd.flatten() {
        cancel.check()?;
        let name = entry.file_name();
        let from = src.join(&name);
        let to = dst.join(&name);
        match fact_of(&entry) {
            Fact::File(bytes) => {
                let lossy = name.to_string_lossy();
                if is_junk(&lossy) {
                    continue; // 黑名单整搬:临时/锁/系统垃圾不进托管根
                }
                std::fs::copy(&from, &to).map_err(|e| bg_artifact::Error::Io {
                    path: to.clone(),
                    source: e,
                })?;
                *written = written.saturating_add(bytes);
            }
            Fact::Dir(_) => copy_tree(&from, &to, depth + 1, cancel, written)?,
            Fact::Link => return Err(Step::Src(SourceRefusal::Reparse(from))),
            Fact::Broken => {
                return Err(Step::Src(SourceRefusal::Unreadable {
                    path: from,
                    reason: "条目元数据取不到或类型异形".into(),
                }))
            }
        }
    }
    Ok(())
}

/// 路径本身是不是重解析点(符号链接/junction)。走 `symlink_metadata` = 不跟随,
/// 读的是链接自己的属性;读不出来按"不是重解析点"处理(后面的复制段自有 IO 档说话)。
fn is_reparse(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        std::fs::symlink_metadata(path)
            .is_ok_and(|md| md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
    }
    #[cfg(not(windows))]
    {
        std::fs::symlink_metadata(path).is_ok_and(|md| md.file_type().is_symlink())
    }
}

/// 条目分类。**判据与 `bg_kernel::dirstats::classify`(私有,引不到)同口径**:
/// 先认链接/重解析点再判目录 —— 顺序本身防环。Windows 侧 `DirEntry::metadata()` 吃的是
/// `FindFirstFileW` 回填的缓存,零额外系统调用(所以这里绝不用 `fs::metadata(path)`,
/// 那会为每个条目重开一次句柄;见 dirstats.rs:212-217 同一条实测结论)。
fn fact_of(entry: &std::fs::DirEntry) -> Fact {
    let Ok(ft) = entry.file_type() else {
        return Fact::Broken;
    };
    if ft.is_symlink() {
        return Fact::Link;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        // std 的 is_symlink 只认"名字替身"类 tag;压缩/去重一类的重解析点同样不该被当成
        // "进去再抄一遍",所以对所有 REPARSE_POINT 属性一律按链接处理。
        if entry
            .metadata()
            .is_ok_and(|md| md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        {
            return Fact::Link;
        }
    }
    if ft.is_dir() {
        return Fact::Dir(entry.file_name());
    }
    if ft.is_file() {
        return match entry.metadata() {
            Ok(md) => Fact::File(md.len()),
            Err(_) => Fact::Broken,
        };
    }
    Fact::Broken
}

/// 导入黑名单(hanxi `flclash/version/manager.go:413-427` `isTempLike` 逐条平移 +
/// 我们自己的账本文件:源目录若带上一轮的 meta.json,导入必须重写而不是照抄)。
fn is_junk(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == LEDGER_FILE
        || lower.ends_with(".tmp")
        || lower.starts_with('~')
        || lower.contains("-wal")
        || lower.contains("-shm")
        || lower == "desktop.ini"
        || lower == "thumbs.db"
}

/// 在目录里按名字(大小写不敏感)取**盘上真路径**。找不到 → None。
fn disk_path(dir: &Path, want: &str) -> Option<PathBuf> {
    let want = want.trim().to_lowercase();
    if want.is_empty() {
        return None;
    }
    let rd = std::fs::read_dir(dir).ok()?;
    rd.flatten()
        .find(|e| e.file_name().to_string_lossy().to_lowercase() == want)
        .map(|e| e.path())
}

/// 路径两侧空白(等价 hanxi `strings.TrimSpace(srcDir)`;只trim OS 串两侧,不动内部)。
fn trim_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    let t = s.trim();
    if t.is_empty() {
        p.to_path_buf()
    } else {
        PathBuf::from(t)
    }
}

/// 时刻戳:UTC 秒级 RFC3339,串形制与 `tree.rs::now_rfc3339`(私有)一致,
/// 换算同样复用 `bg_kernel::logging::local_datetime(secs, 0)`(不另抄一份日历数学)。
fn stamp_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, mo, d, hh, mm, ss) = bg_kernel::logging::local_datetime(secs, 0);
    format!("{y:04}-{mo:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

fn fmt_bytes(bytes: u64) -> String {
    // 千分位(与 sizes.rs 展示档无关,这里只把"实际复制了多少"说清楚)
    let s = bytes.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.char_indices() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// ─────────────────────────── 版本令牌 ───────────────────────────

/// PE 版本资源档的清洗:剥 `v`/`V` 前缀(目录树与下载链同形制,读侧
/// `Version::parse` 也剥),形状不合格的**直接丢掉**(宁退哈希档,不拿外来串当版本号)。
fn clean_version(raw: &str) -> Option<String> {
    let t = raw.trim().trim_start_matches(['v', 'V']);
    is_plain_version(t).then(|| t.to_string())
}

/// 2~4 段纯数字(hanxi `flclash/version/remote.go:51-52` 的 `^\d+(\.\d+){1,3}$`)。
fn is_plain_version(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let mut segs = 0usize;
    for part in s.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    (2..=4).contains(&segs)
}

/// 从导入源的名字里嗅探版本(hanxi `airsnip/version/manager.go:47` 的 `v?(\d+\.\d+\.\d+)`,
/// 命中形如 `airsnip-v0.7.0-win-x64` / `FlClash-0.8.96-windows-amd64`)。
/// 段数取 3~4(≥3 是 hanxi 原判据:两段的名字太常见,`Downloads/1.2` 这种会把用户带偏)。
fn version_from_name(raw: &str) -> Option<String> {
    let s = raw.to_ascii_lowercase();
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut ends: Vec<usize> = Vec::new();
        let mut j = i;
        loop {
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            ends.push(j);
            if j < b.len() && b[j] == b'.' && j + 1 < b.len() && b[j + 1].is_ascii_digit() {
                j += 1;
                continue;
            }
            break;
        }
        if ends.len() >= 3 {
            let take = ends.len().min(4);
            let v = &s[start..ends[take - 1]];
            if is_plain_version(v) {
                return Some(v.to_string());
            }
        }
        i = j.max(i + 1);
    }
    None
}

// ─────────────────────────── PE 版本资源读取(零依赖) ───────────────────────────

/// 读 PE 文件的 `FileVersion`(判据同 hanxi `internal/platform/versioninfo`:
/// 优先 `StringFileInfo\<lang>\FileVersion` 字符串,回落 `VS_FIXEDFILEINFO` 的
/// dwFileVersionMS/LS)。
///
/// 为什么不用 `version.dll`:bg-app 的依赖表里没有 `windows` crate,而本任务的边界不许动
/// `Cargo.toml` 与 `bg-win32`。这里只**读**文件字节(MZ/节表/`.rsrc` 目录树/版本块),
/// 不执行任何被导入的映像,也不注入任何系统调用 —— 任何一步读不出来或形状不对就 `None`
/// (调用方退内容哈希档,绝不为"读不到"编一个版本号)。
fn pe_file_version(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len() as usize;
    if len < 128 {
        return None;
    }
    let head = read_at(&mut f, 0, len.min(4096))?;
    if head.len() < 64 || &head[0..2] != b"MZ" {
        return None;
    }
    let pe = u32le(&head, 0x3C)? as usize;
    let coff = pe.checked_add(4)?;
    if coff + 20 > head.len() || head.get(pe..pe + 4) != Some(b"PE\0\0") {
        return None;
    }
    let num_sections = usize::from(u16le(&head, coff + 2)?);
    let opt_size = usize::from(u16le(&head, coff + 16)?);
    let sec_off = coff.checked_add(20)?.checked_add(opt_size)?;
    if num_sections == 0 || num_sections > 96 || sec_off + num_sections * 40 > head.len() {
        return None;
    }
    // 节表:找 .rsrc,同时留着整张表做 RVA→文件偏移 的换算
    #[derive(Clone, Copy)]
    struct Sec {
        va: u32,
        vsz: u32,
        raw: u32,
        rsz: u32,
    }
    let mut secs = Vec::with_capacity(num_sections);
    let mut rsrc: Option<usize> = None;
    for i in 0..num_sections {
        let o = sec_off + i * 40;
        let name = head.get(o..o + 8)?;
        let s = Sec {
            va: u32le(&head, o + 12)?,
            vsz: u32le(&head, o + 8)?,
            rsz: u32le(&head, o + 16)?,
            raw: u32le(&head, o + 20)?,
        };
        if name.starts_with(b".rsrc") {
            rsrc = Some(secs.len());
        }
        secs.push(s);
    }
    let s = *secs.get(rsrc?)?;
    if s.rsz < 16 || s.raw == 0 {
        return None;
    }
    let base = s.raw as usize;
    if base.checked_add(s.rsz as usize)? > len {
        return None;
    }
    let r = read_at(&mut f, base as u64, (s.rsz as usize).min(MAX_VERSION_BLOCK))?;
    if r.len() < 16 {
        return None;
    }
    let (rva, size) = version_data_entry(&r)?;
    let off = secs.iter().find_map(|sec| {
        let end = sec.va.checked_add(sec.vsz.max(sec.rsz))?;
        (rva >= sec.va && rva < end).then_some(sec.raw.checked_add(rva - sec.va)?)
    })? as usize;
    if off >= len {
        return None;
    }
    let blk = read_at(&mut f, off as u64, (size as usize).min(MAX_VERSION_BLOCK))?;
    version_from_block(&blk)
}

/// 定长窗口读取:seek 到 `off` 后最多取 `len` 字节。取不到任何字节 = 读不出来(`None`)。
/// 只做读,不执行被导入的映像、不碰任何系统装载器。
fn read_at(f: &mut std::fs::File, off: u64, len: usize) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    if len == 0 {
        return None;
    }
    f.seek(SeekFrom::Start(off)).ok()?;
    let mut buf = Vec::with_capacity(len.min(64 * 1024));
    f.by_ref().take(len as u64).read_to_end(&mut buf).ok()?;
    (!buf.is_empty()).then_some(buf)
}

/// `.rsrc` 目录树三层:类型(RT_VERSION=16) → 名字 → 语言 → 数据条目。
/// 取第一个命中的数据条目(hanxi/Win32 惯例:一个版本资源只有一份;多语言时取首项,
/// 与 `VerQueryValueW` 不带具体 lang 时的行为一致)。
fn version_data_entry(r: &[u8]) -> Option<(u32 /*rva*/, u32 /*size*/)> {
    const RT_VERSION: u32 = 16;
    let types = dir_entries(r, 0)?;
    let l2 = types
        .iter()
        .find(|e| !e.named && e.id == RT_VERSION && e.is_dir)
        .map(|e| e.target)?;
    let names = dir_entries(r, l2)?;
    let l3 = names.iter().find(|e| e.is_dir).map(|e| e.target)?;
    let langs = dir_entries(r, l3)?;
    let data = langs.iter().find(|e| !e.is_dir).map(|e| e.target)?;
    let rva = u32le(r, data)?;
    let size = u32le(r, data + 4)?;
    (size > 0).then_some((rva, size))
}

struct REntry {
    /// 名字条目(高位置位)—— 我们不认具名资源类型
    named: bool,
    id: u32,
    is_dir: bool,
    target: usize,
}

/// 解析一个资源目录节点的条目表。所有下标访问都走带边界的 `u16le`/`u32le`,
/// 所以截断/畸形资源只会 `None`,不会 panic、不会越界读。
fn dir_entries(r: &[u8], at: usize) -> Option<Vec<REntry>> {
    let named = usize::from(u16le(r, at + 12)?);
    let ids = usize::from(u16le(r, at + 14)?);
    let total = named.checked_add(ids)?;
    let mut out = Vec::with_capacity(total.min(256));
    for i in 0..total {
        let e = at.checked_add(16)?.checked_add(i.checked_mul(8)?)?;
        let key = u32le(r, e)?;
        let raw = u32le(r, e + 4)?;
        out.push(REntry {
            named: key & 0x8000_0000 != 0,
            id: key & 0x7fff_ffff,
            is_dir: raw & 0x8000_0000 != 0,
            target: (raw & 0x7fff_ffff) as usize,
        });
    }
    Some(out)
}

/// VS_VERSIONINFO 块 → FileVersion 字符串。
///
/// 块布局:`wLength/wValueLength/wType` + UTF-16 键 + 4 字节对齐填充 + 值 + 子块。
/// 顶层值是 `VS_FIXEDFILEINFO`(52 字节),子块里有 `StringFileInfo`(→ 语言块 → `FileVersion`
/// 文本块)与 `VarFileInfo`。先取字符串(它能表达 "3.20.1" 这类三段真值,hanxi 同口径),
/// 没有就按固定信息拼四段数字。
fn version_from_block(b: &[u8]) -> Option<String> {
    let top = block_at(b, 0)?;
    if !top.key.eq_ignore_ascii_case("VS_VERSION_INFO") {
        return None;
    }
    for child in blocks(b, top.children.clone()) {
        if !child.key.eq_ignore_ascii_case("StringFileInfo") {
            continue;
        }
        for lang in blocks(b, child.children.clone()) {
            for item in blocks(b, lang.children.clone()) {
                if item.key.eq_ignore_ascii_case("FileVersion") {
                    if let Some(v) = item.text() {
                        return Some(v);
                    }
                }
            }
        }
    }
    fixed_file_version(top.value)
}

struct Block<'a> {
    key: String,
    value: &'a [u8],
    /// 子块区(整块 buffer 内的下标区间;叶子块的区间为空)
    children: std::ops::Range<usize>,
}

impl Block<'_> {
    /// 文本值(wType=1):UTF-16 单元,首个 NUL 截断(hanxi 在 `VerQueryValueW` 那里
    /// 踩过同一条坑:长度单位是**字符**,裸解码会把下一个条目的头吞进字符串)。
    fn text(&self) -> Option<String> {
        let mut units = Vec::new();
        let mut i = 0;
        while i + 1 < self.value.len() {
            let u = u16le(self.value, i)?;
            if u == 0 {
                break;
            }
            units.push(u);
            i += 2;
        }
        if units.is_empty() {
            return None;
        }
        let s = String::from_utf16_lossy(&units);
        let t = s.trim().to_string();
        (!t.is_empty()).then_some(t)
    }
}

fn blocks(b: &[u8], range: std::ops::Range<usize>) -> impl Iterator<Item = Block<'_>> {
    let starts: Vec<usize> = range.clone().step_by(4).collect();
    starts.into_iter().filter_map(move |at| {
        // 只接受"块头自洽"的起点:len 与区间对得上才算一个块,其余跳过
        let blk = block_at(b, at)?;
        (at < range.end).then_some(blk)
    })
}

fn block_at(b: &[u8], at: usize) -> Option<Block<'_>> {
    let len = usize::from(u16le(b, at)?);
    let vlen = usize::from(u16le(b, at + 2)?);
    let vtype = u16le(b, at + 4)?;
    let (key, key_end) = utf16z(b, at + 6)?;
    if key.is_empty() {
        return None;
    }
    let value_at = align4(key_end);
    // 文本值的长度单位是 UTF-16 单元(含终止 NUL);二进制值是字节
    let vbytes = if vtype == 1 {
        vlen.saturating_mul(2)
    } else {
        vlen
    };
    let hi = value_at.checked_add(vbytes)?.min(b.len());
    let value = b.get(value_at..hi)?;
    let children_at = align4(hi);
    let end = if len > 0 {
        (at + len).min(b.len())
    } else {
        b.len()
    };
    let children = children_at..end.max(children_at);
    Some(Block {
        key,
        value,
        children,
    })
}

/// `VS_FIXEDFILEINFO`:签名 0xFEEF04BD,dwFileVersionMS @8 / LS @12。
fn fixed_file_version(v: &[u8]) -> Option<String> {
    if v.len() < 52 || u32le(v, 0)? != 0xFEEF_04BD {
        return None;
    }
    let ms = u32le(v, 8)?;
    let ls = u32le(v, 12)?;
    Some(format!(
        "{}.{}.{}.{}",
        ms >> 16,
        ms & 0xffff,
        ls >> 16,
        ls & 0xffff
    ))
}

fn utf16z(b: &[u8], at: usize) -> Option<(String, usize)> {
    let mut units = Vec::new();
    let mut i = at;
    loop {
        let u = u16le(b, i)?;
        i += 2;
        if u == 0 {
            break;
        }
        units.push(u);
        if units.len() > 256 {
            return None; // 键名不会这么长:畸形数据出局,不跟着读整块
        }
    }
    Some((String::from_utf16_lossy(&units), i))
}

const fn align4(x: usize) -> usize {
    x.div_ceil(4) * 4
}

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    let s = b.get(at..at + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

// ─────────────────────────── 内容哈希兜底档 ───────────────────────────

/// 流式 sha256(64KB 窗口,不把整只 exe 读进内存)。
///
/// 为什么自带一份:`bg-app` 的依赖表里没有 `sha2`(`bg-artifact` 有,但它的
/// `verify_file_digest` 只做"与期望值比",不吐摘要),而本任务的边界不许动 `Cargo.toml`。
/// 下面 [`digest`] 的三条 NIST 向量钉住了它与标准实现逐字节一致;哪天装配根愿意
/// 给 bg-app 补一行 `sha2 = { workspace = true }`,这一节可以整块删掉换成 `sha2::Sha256`。
fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = digest::Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.hex())
}

/// 定长 SHA-256(FIPS 180-4;仅用于内容指纹,不是签名验证面)。
mod digest {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    pub struct Sha256 {
        state: [u32; 8],
        buf: [u8; 64],
        buffered: usize,
        total: u64,
    }

    impl Default for Sha256 {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Sha256 {
        pub fn new() -> Self {
            Self {
                state: [
                    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                    0x1f83d9ab, 0x5be0cd19,
                ],
                buf: [0u8; 64],
                buffered: 0,
                total: 0,
            }
        }

        pub fn update(&mut self, mut data: &[u8]) {
            self.total = self.total.wrapping_add(data.len() as u64);
            if self.buffered > 0 {
                let need = 64 - self.buffered;
                let take = need.min(data.len());
                self.buf[self.buffered..self.buffered + take].copy_from_slice(&data[..take]);
                self.buffered += take;
                data = &data[take..];
                if self.buffered == 64 {
                    let block = self.buf;
                    self.compress(&block);
                    self.buffered = 0;
                }
            }
            while data.len() >= 64 {
                let (head, tail) = data.split_at(64);
                let mut block = [0u8; 64];
                block.copy_from_slice(head);
                self.compress(&block);
                data = tail;
            }
            if !data.is_empty() {
                self.buf[..data.len()].copy_from_slice(data);
                self.buffered = data.len();
            }
        }

        pub fn finish(mut self) -> [u8; 32] {
            let bits = self.total.wrapping_mul(8);
            self.write_byte(0x80);
            while self.buffered != 56 {
                self.write_byte(0x00);
            }
            for b in bits.to_be_bytes() {
                self.write_byte(b);
            }
            let mut out = [0u8; 32];
            for (i, w) in self.state.iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
            }
            out
        }

        pub fn hex(self) -> String {
            self.finish().iter().map(|b| format!("{b:02x}")).collect()
        }

        fn write_byte(&mut self, b: u8) {
            self.buf[self.buffered] = b;
            self.buffered += 1;
            if self.buffered == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buffered = 0;
            }
        }

        fn compress(&mut self, block: &[u8; 64]) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    block[i * 4],
                    block[i * 4 + 1],
                    block[i * 4 + 2],
                    block[i * 4 + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let mut v = self.state;
            for i in 0..64 {
                let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
                let ch = (v[4] & v[5]) ^ ((!v[4]) & v[6]);
                let t1 = v[7]
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
                let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
                let t2 = s0.wrapping_add(maj);
                v[7] = v[6];
                v[6] = v[5];
                v[5] = v[4];
                v[4] = v[3].wrapping_add(t1);
                v[3] = v[2];
                v[2] = v[1];
                v[1] = v[0];
                v[0] = t1.wrapping_add(t2);
            }
            for i in 0..8 {
                self.state[i] = self.state[i].wrapping_add(v[i]);
            }
        }
    }
}

// ─────────────────────────── 测试 ───────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// SHA-256 与 FIPS 180-4 标准向量逐字节一致(自带实现的唯一存在理由就是这三条;
    /// 抄错一个轮常数都会在这里红,而不是在用户的版本目录名里)。
    #[test]
    fn sha256_vectors() {
        let hex = |b: &[u8]| {
            let mut h = digest::Sha256::new();
            h.update(b);
            h.hex()
        };
        assert_eq!(
            hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // 56 字节:正好踩在"填充要另起一块"的边界(填充档的回归位)。
        // 期望值不是抄来的:本机用两把独立尺子核过 —— PowerShell
        // `(Get-FileHash -Algorithm SHA256).Hash`(CNG)与 python hashlib 同值。
        assert_eq!(
            hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // 分块喂与一次喂必须同结果(64KB 窗口那条流式路径)
        let mut a = digest::Sha256::new();
        let mut b = digest::Sha256::new();
        let blob = vec![b'a'; 200_000];
        a.update(&blob);
        for chunk in blob.chunks(1000) {
            b.update(chunk);
        }
        assert_eq!(a.hex(), b.hex());
    }

    /// 兜底档的版本串 = `imported-<sha256 前 12 hex>`;`b"abc"` 的摘要在上面已钉住,
    /// 所以这里同时钉住了哈希长度与拼写。
    #[test]
    fn fallback_version_token_shape() {
        let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let v = format!("imported-{}", &digest[..12]);
        assert_eq!(v, "imported-ba7816bf8f01");
        // 兜底档**不是**版本号形状:它走的是 installed_dirs 的令牌白名单,不是版本比较
        assert!(!is_plain_version(&v), "imported-* 不该被当成可比较的版本号");
    }

    #[test]
    fn clean_and_name_versions() {
        assert_eq!(clean_version("v3.10.0").as_deref(), Some("3.10.0"));
        assert_eq!(clean_version(" 1.2.3.4 ").as_deref(), Some("1.2.3.4"));
        // 形状不合格一律丢(宁退哈希档,不拿外来串当版本号)
        assert_eq!(clean_version("3.10.0-beta"), None);
        assert_eq!(clean_version("nightly"), None);
        assert_eq!(clean_version(""), None);
        assert_eq!(
            version_from_name("airsnip-v0.7.0-win-x64").as_deref(),
            Some("0.7.0")
        );
        assert_eq!(
            version_from_name("FlClash-0.8.96-windows-amd64").as_deref(),
            Some("0.8.96")
        );
        assert_eq!(
            version_from_name("10.0.22621.4317").as_deref(),
            Some("10.0.22621.4317")
        );
        // 两段不算:「Downloads/1.2」这种名字里到处都是,当版本号就是把用户带偏
        assert_eq!(version_from_name("jietu-0.7"), None);
        assert_eq!(version_from_name("FlClash"), None);
    }

    /// 黑名单逐条(hanxi isTempLike + 我们自己的账本文件):这些条目不进托管根。
    #[test]
    fn junk_blacklist() {
        for name in [
            "meta.json",
            "META.JSON",
            "part.tmp",
            "~lockfile",
            "db.sqlite-wal",
            "db-shm",
            "desktop.ini",
            "Thumbs.db",
        ] {
            assert!(is_junk(name), "{name} 应当进黑名单");
        }
        for name in [
            "FlClash.exe",
            "flutter_windows.dll",
            "data",
            "LICENSE",
            "app.dat",
        ] {
            assert!(!is_junk(name), "{name} 不该被当成垃圾");
        }
    }

    #[test]
    fn require_within_gates_escapes() {
        // 这把尺对**相对路径**直接判"无法确定包含关系"(nsis::folded_components 返回 None),
        // 生产的 versions_root 恒为绝对路径(datapath 解析),夹具同形制。
        let root = std::env::temp_dir().join("bgimproots");
        let root = root.as_path();
        // 正常落位放行
        assert!(require_within(root, &root.join("flclash").join("flclash_1.2.3")).is_ok());
        // 折出根的写法一律拒(PE 版本串是上游数据,带 `..` 就得挡住)
        assert!(require_within(root, &root.join("..")).is_err());
        // 版本串来自上游 PE 资源:带 `..` 或绝对路径就折不出托管根
        // 折两层才是真越界:`<根>/flclash/../evil` 折叠后仍在根内(尺按折叠结果判,不按字面判)
        assert!(require_within(root, &root.join("flclash").join("..").join("evil")).is_ok());
        assert!(require_within(root, &root.join("..").join("evil")).is_err());
        assert!(require_within(root, Path::new("C:\\Windows\\evil")).is_err());
        // 根本体自身不算"之内"(与 is_under_dir 的严格小于同判据)
        assert!(require_within(root, root).is_err());
    }

    #[test]
    fn trim_path_strips_whitespace_only() {
        assert_eq!(
            trim_path(Path::new("  D:\\FlClash  ")),
            PathBuf::from("D:\\FlClash")
        );
        assert_eq!(trim_path(Path::new("")), PathBuf::from(""));
    }

    /// 合成一个真会写 `FileVersion` 的最小 PE(MZ + 节表 + `.rsrc` 三层目录 + 版本块)。
    /// 写侧与读侧各一份代码 = 一条能被"两边一起错"骗过的断言,所以下面还有一条真机对照
    /// ([`pe_file_version_matches_real_system_dll`])拿系统 DLL 复核。
    fn synthetic_pe(file_version: Option<&str>) -> Vec<u8> {
        // 顶层值 = VS_FIXEDFILEINFO(52 字节:签名 + dwFileVersionMS/LS 等 13 个 DWORD)
        let g = |i: usize| -> u32 {
            file_version
                .unwrap_or("9.8.7.6")
                .split('.')
                .nth(i)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0)
        };
        let mut fixed = Vec::new();
        fixed.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes());
        fixed.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        for pair in [(g(0), g(1)), (g(2), g(3)), (g(0), g(1)), (g(2), g(3))] {
            fixed.extend_from_slice(&((pair.0 << 16) | pair.1).to_le_bytes());
        }
        for _ in 0..7 {
            fixed.extend_from_slice(&0u32.to_le_bytes());
        }
        assert_eq!(fixed.len(), 52);
        let children = match file_version {
            Some(v) => container(
                "StringFileInfo",
                &container("040904B0", &text_block("FileVersion", v)),
            ),
            None => Vec::new(),
        };
        let vs = top_block(&fixed, &children);

        // ---- .rsrc:类型层(RT_VERSION=16) → 名字层 → 语言层 → 数据条目 ----
        let sec_off = 0x40 + 24 + 240; // 节表起点(PE 头 @0x40,可选头 240 字节)
        let rsrc_off = 0x400usize;
        let block_off = rsrc_off + 0x80;
        let mut r = vec![0u8; 0x100];
        write_dir(&mut r, 0x00, &[(16, 0x20 | 0x8000_0000)]);
        write_dir(&mut r, 0x20, &[(1, 0x40 | 0x8000_0000)]);
        write_dir(&mut r, 0x40, &[(0x0409, 0x60)]); // 数据条目(高位 0 = 不是子目录)
        r[0x60..0x64].copy_from_slice(&((0x2000 + 0x80) as u32).to_le_bytes()); // RVA
        r[0x64..0x68].copy_from_slice(&(vs.len() as u32).to_le_bytes()); // Size

        // 文件要同时盖住目录页(0x400..0x500)与版本块尾部
        let mut f = vec![0u8; (block_off + vs.len()).max(rsrc_off + r.len())];
        f[0..2].copy_from_slice(b"MZ");
        f[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes()); // e_lfanew
        f[0x40..0x44].copy_from_slice(b"PE\0\0");
        f[0x44..0x46].copy_from_slice(&0x8664u16.to_le_bytes()); // Machine = AMD64
        f[0x46..0x48].copy_from_slice(&1u16.to_le_bytes()); // NumberOfSections
        f[0x54..0x56].copy_from_slice(&240u16.to_le_bytes()); // SizeOfOptionalHeader = pe+20
        f[sec_off..sec_off + 5].copy_from_slice(b".rsrc");
        f[sec_off + 8..sec_off + 12].copy_from_slice(&(r.len() as u32).to_le_bytes());
        f[sec_off + 12..sec_off + 16].copy_from_slice(&0x2000u32.to_le_bytes()); // VA
        f[sec_off + 16..sec_off + 20].copy_from_slice(&(r.len() as u32).to_le_bytes());
        f[sec_off + 20..sec_off + 24].copy_from_slice(&(rsrc_off as u32).to_le_bytes());
        f[rsrc_off..rsrc_off + r.len()].copy_from_slice(&r);
        f[block_off..block_off + vs.len()].copy_from_slice(&vs);
        f
    }

    /// 顶层 `VS_VERSION_INFO`:值 = 固定信息,值之后紧跟子块。
    fn top_block(value: &[u8], children: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        push_utf16z(&mut body, "VS_VERSION_INFO");
        pad_after_header(&mut body);
        body.extend_from_slice(value);
        pad_after_header(&mut body);
        body.extend_from_slice(children);
        assemble(value.len() as u16, 0, &body)
    }

    /// 容器块(`wValueLength = 0`,子块紧跟键名之后):StringFileInfo 与语言块同一形制。
    fn container(key: &str, children: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        push_utf16z(&mut body, key);
        pad_after_header(&mut body);
        body.extend_from_slice(children);
        assemble(0, 0, &body)
    }

    /// 文本键值块(`wType = 1`,长度单位是 UTF-16 单元含终止 NUL —— hanxi 在同一段
    /// `VerQueryValueW` 注释里钉过的坑:按"字节/2"切会把 "1.5.0.1422b" 截成 "1.5.0.")。
    fn text_block(key: &str, value: &str) -> Vec<u8> {
        let units = value.encode_utf16().count() + 1;
        let mut body = Vec::new();
        push_utf16z(&mut body, key);
        pad_after_header(&mut body);
        for u in value.encode_utf16().chain(std::iter::once(0)) {
            body.extend_from_slice(&u.to_le_bytes());
        }
        assemble(units as u16, 1, &body)
    }

    /// 块头 6 字节(wLength/wValueLength/wType)+ 体,整块补到 4 的倍数。
    fn assemble(w_value_len: u16, w_type: u16, body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&((6 + body.len()) as u16).to_le_bytes());
        out.extend_from_slice(&w_value_len.to_le_bytes());
        out.extend_from_slice(&w_type.to_le_bytes());
        out.extend_from_slice(body);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out
    }

    fn push_utf16z(out: &mut Vec<u8>, s: &str) {
        for u in s.encode_utf16().chain(std::iter::once(0)) {
            out.extend_from_slice(&u.to_le_bytes());
        }
    }

    /// 把 body 补到"块头 6 字节之后"的 4 字节对齐位置(对齐是相对块首算的)。
    fn pad_after_header(body: &mut Vec<u8>) {
        while !(6 + body.len()).is_multiple_of(4) {
            body.push(0);
        }
    }

    /// 写一个资源目录节点(具名条目数恒 0,只用 id 条目;`entries` 的 target 高位自行给出,
    /// 所以同一个函数既能写子目录指针也能写数据条目指针)。
    fn write_dir(r: &mut [u8], at: usize, entries: &[(u32, u32)]) {
        for (i, (id, target)) in entries.iter().enumerate() {
            let e = at + 16 + i * 8;
            r[e..e + 4].copy_from_slice(&id.to_le_bytes());
            r[e + 4..e + 8].copy_from_slice(&target.to_le_bytes());
        }
        r[at + 12..at + 14].copy_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries
        r[at + 14..at + 16].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    }

    #[test]
    fn pe_parser_reads_string_file_version() {
        let blob = synthetic_pe(Some("7.5.3.1"));
        let dir = sandbox("pe_str");
        let path = dir.join("Fake.exe");
        std::fs::write(&path, &blob).unwrap();
        assert_eq!(pe_file_version(&path).as_deref(), Some("7.5.3.1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 上游没嵌字符串表时回落 `VS_FIXEDFILEINFO`(hanxi 的 `versioninfo` 走 `version.dll`,
    /// 同样只在这两处取值 —— 读不到就是 None,调用方退哈希档,绝不编版本号)。
    #[test]
    fn pe_parser_falls_back_to_fixed_file_info() {
        let blob = synthetic_pe(None);
        let dir = sandbox("pe_fixed");
        let path = dir.join("Fake.exe");
        std::fs::write(&path, &blob).unwrap();
        assert_eq!(pe_file_version(&path).as_deref(), Some("9.8.7.6"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 非 PE / 截断 / 无资源节 / 资源被截断的文件一律 None(哈希档的前提)。
    #[test]
    fn pe_parser_rejects_junk() {
        let dir = sandbox("pe_junk");
        let nores = {
            let mut v = synthetic_pe(Some("1.2.3.4"));
            // 抹掉节名:没有 .rsrc 就没有版本资源可读
            v[0x40 + 24 + 240..0x40 + 24 + 245].copy_from_slice(b".data");
            v
        };
        let truncated = synthetic_pe(Some("1.2.3.4"))
            .into_iter()
            .take(0x460)
            .collect();
        for (name, bytes) in [
            (
                "text.exe",
                b"not a pe file at all, but long enough to pass the size gate".to_vec(),
            ),
            ("tiny.exe", vec![b'M', b'Z']),
            ("nores.exe", nores),
            ("cut.exe", truncated),
        ] {
            let p = dir.join(name);
            std::fs::write(&p, &bytes).unwrap();
            assert_eq!(pe_file_version(&p), None, "{name} 不该被读出版本");
        }
        assert_eq!(pe_file_version(&dir.join("missing.exe")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// 真机对照:合成夹具能骗过"写侧与读侧一起错",系统 DLL 骗不过。
    #[cfg(windows)]
    #[test]
    fn pe_file_version_matches_real_system_dll() {
        let dll = std::env::var("SystemRoot")
            .map(|r| Path::new(&r).join("System32").join("user32.dll"))
            .unwrap_or_else(|_| PathBuf::from("C:\\Windows\\System32\\user32.dll"));
        if !dll.exists() {
            eprintln!("跳过:{dll:?} 不在场");
            return;
        }
        let v = pe_file_version(&dll).expect("系统 DLL 必带版本资源");
        // 能读出一条以数字开头的版本串 = 节表/RVA/目录树/字符串表四段都对上了
        assert!(
            v.chars().next().is_some_and(|c| c.is_ascii_digit()),
            "从真 PE 读出的 {v:?} 连数字都不开头 ⇒ 解析器与真实资源布局对不上"
        );
        // 上游爱在 FileVersion 里塞构建注脚(实测 user32.dll 就是 "…(WinBuild.160101.0800)");
        // hanxi 的 plainVersionRe 同款闸把这种值退回哈希档,百工照抄 —— 这里把它钉住,
        // 免得下一轮有人"顺手放宽"把带括号的脏版本写进目录名。
        if !is_plain_version(&v) {
            assert!(
                clean_version(&v).is_none(),
                "非纯数字形状必须被闸掉:实得 {v:?}"
            );
            assert!(
                v.contains(&format!("{}.{}.{}", 10, 0, 22621).replace(" ", ""))
                    || v.split('.').next().is_some_and(|s| s == "10"),
                "闸掉的是形状,不是整条读错:{v:?}"
            );
        }
    }

    fn sandbox(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("bgimpc_{}_{}_{}", std::process::id(), tag, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
