//! 目录体积度量:只读、有界、**永不返回 Err**。
//!
//! # 为什么落在 bg-kernel(而不是 bg-artifact)
//! - bg-artifact 的 crate 头注把它的职责钉成「事务/校验逻辑只准在本 crate」,而"这个目录多大"
//!   既不是事务也不是校验,是一件**公共设施**(与 [`crate::dataroot`] / [`crate::jsonstore`] 同族);
//! - 消费方跨两个 crate:bg-app 要量数据根与上游配置目录(TASKS-STORAGE §2 B),
//!   bg-artifact 要量版本落位目录 —— bg-kernel 是两者都够得着的唯一下层
//!   (bg-artifact 已依赖 bg-kernel,见其 `Error::Kernel`);
//! - hanxi 侧同结论:它把这件事做成公共包而不是模块私有件,
//!   `packages/go/dirstats/dirstats.go:3-5` 原文「W3:N11 数据根占用可视化 + N14 envcheck
//!   本体/依赖家底共用,"新功能第一天走公共包"纪律的首个落点」。
//!
//! # 三条硬纪律(出处逐条注)
//! 1. **坏文件不炸场**:单条目取不到元数据 / 子目录读不了(权限、`ERROR_ACCESS_DENIED`)
//!    → 计入 [`DirStat::skipped`] 并置 [`DirStat::partial`],遍历继续,整体**不 Err**
//!    (hanxi `dirstats.go:11-12` 原文「坏文件不炸场:单条目 stat 失败计数跳过(errorCount),
//!    walk 继续;根不存在/不可读经 Err 如实上报」——百工侧把"根级失败"也折进 partial:
//!    调用方是展示层,拿到"至少 0 且未统计完"比拿到一个 io::Error 更有用,
//!    路径存不存在由调用方自己判(见 bg-app::host_view::storage 的"拿不到就 null")。
//! 2. **恒不跟随符号链接/重解析点**:既不双计也不成环
//!    (hanxi `dirstats.go:9-10` 原文「环路/双计防御:符号链接与 Windows 重解析点
//!    (junction 在 Go 的 ReadDir 里同报 ModeSymlink)恒不计数、恒不进入」)。
//! 3. **有界**:条目上限 + 深度上限 + 挂钟预算,任一触顶只置 partial
//!    (hanxi 只有挂钟预算:`dirstats.go:31` `TimeBudget`、airsnip
//!    `internal/modules/airsnip/version/manager.go:596` `MeasureBudgeted(dir, 2*time.Second)`;
//!    **条目/深度上限 hanxi 未实现,百工新增**:预算只挡"慢",挡不住"多"——
//!    没有条目上限时,一次扫描的内存(待下探目录栈)与 syscall 数随目录规模无界增长,
//!    而调用点是 UI 刷新路径,必须给出可证明的上界)。

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 一条目录项的**分类事实**。
///
/// 做成公开枚举是为了让"降级路径"可被单测确定驱动:真机上要造出"无权限子目录 + 符号链接"
/// 需要特权或额外进程(hanxi 也没做到,`dirstats.go:14-15` 原文「纯标准库零依赖、无平台代码,
/// Linux/容器可直接单测;Windows 真机行为差异(reparse 点覆盖度)列为验收项」),
/// 而这三类失败正是本模块最不能出错的地方。生产路径用 [`read_facts`] 产 Fact,
/// 测试路径喂合成 Fact,走的是同一条 [`walk`] 折叠逻辑。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact {
    /// 普通文件,携带元数据声明的字节数。
    /// 注:稀疏/压缩/去重文件的 `nFileSize` 是**逻辑**大小而非落盘占用,
    /// 本模块与 hanxi 同口径按逻辑大小计(hanxi `dirstats.go` 用 `fs.FileInfo.Size()` 同语义),
    /// 不做磁盘占用换算 —— 那需要 `GetCompressedFileSize`/CTL 读取,属 bg-win32 地盘。
    File(u64),
    /// 普通子目录,携带条目名(需下探)。
    Dir(OsString),
    /// 符号链接 / Windows 重解析点(含 junction):恒不计数、恒不进入。
    Link,
    /// 元数据取不到 / 迭代中断 / 既非普通文件也非目录的异形条目。
    Broken,
}

/// 一次度量的上界参数。
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// 最多统计多少个条目(文件+目录+链接+坏条目一并计)。触顶 → partial。
    ///
    /// **200 万的推导**:真工具的一个落位目录是"几千个文件"量级(airsnip 0.14.0 解包后
    /// exe + 随包文档,见 `crates/bg-modules/src/airsnip/spec.rs` 的 `required` 注释);
    /// hanxi 点名的反例是 Everything 索引 / Go module cache / 快照库「动辄百万文件」
    /// (`dirstats.go:7-8`),取 200 万 = 比百万级最大常规家底还高一档,保证"数到上限时
    /// 已经足够说明量级",同时给 syscall 数封顶(200 万条 × 每条一次 FindNextFile,
    /// 在 NTFS 上仍是**秒级**而不会分钟级),待下探目录栈的元素数被同一个上限约束,
    /// 内存有界。
    pub max_entries: u64,
    /// 最多下探多少层(根 = 0 层)。触顶 → partial,该子目录不再进入。
    ///
    /// **64 层的推导**:Windows 未启用长路径时整条路径硬上限 260 字符,最短目录段是
    /// 「1 字符 + 1 分隔符」= 2 字符 → 理论极限约 130 层;取半 = 64。
    /// 真工具目录的经验深度远小于它(tauri/Electron 解包与 `%APPDATA%` 配置树 <20 层),
    /// 而环只可能来自重解析点、那一档已被 [`Fact::Link`] 挡死,所以深度上限是**第二道**
    /// 防线:防的是"未来有人把 skip 改掉"加上病态深树。遍历本身是显式栈 DFS,
    /// 不靠递归,故深度上限不解决栈溢出(它已经不存在),只封顶工作量。
    pub max_depth: u32,
    /// 挂钟预算;`Duration::ZERO` = 不限时(照 hanxi `dirstats.go:60` 注释
    /// 「budget <= 0 等同不限时」的口径)。超时 → partial,已计的数据仍是下限。
    ///
    /// 默认 2 秒取自 hanxi airsnip 的同用途档位:`version/manager.go:596`
    /// `MeasureBudgeted(dir, 2*time.Second)`,且它的降级话术写得很清楚
    /// (`manager.go:592-594`「超限或度量失败回退旧口径…不谎报全量」)——
    /// 百工不回退成"只看 exe 大小",而是回"至少这么多"(`DirStat::partial`)。
    pub budget: Duration,
    /// 每多少个条目查一次时钟。默认 256 = hanxi `dirstats.go:30` `defaultCheckEvery = 256`
    /// 原值(「百万文件下 ctx.Err 摊销」的同一条理由:逐条查时钟在百万条目上是白给的开销)。
    pub check_every: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 2_000_000,
            max_depth: 64,
            budget: Duration::from_millis(2000),
            check_every: 256,
        }
    }
}

/// 一次度量的结果。**没有任何一档会谎报成全量**。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirStat {
    /// 普通文件的字节和(saturating,不溢出、不 panic)
    pub bytes: u64,
    /// 普通文件个数
    pub files: u64,
    /// 目录个数,**含根自身**
    /// (照 hanxi `dirstats.go:79`「Measure 度量 root 目录的占用(含 root 自身计 1 个 Dir)」;
    /// 根没读开时不计,因为那时连"它是不是目录"都没确认。
    /// 注:父目录的清册说它是目录、但自身读不开时**仍计入 dirs**——
    /// "有几个目录"是父级给的事实,同时它也被计进 [`DirStat::skipped`],
    /// 两者一起看才是"有 N 个目录、其中 M 个没进去")
    pub dirs: u64,
    /// 被跳过/没能进去的条目数:符号链接与重解析点 + 取不到元数据的条目 +
    /// 每一个读不开的目录(根读不开也算 1)
    pub skipped: u64,
    /// 数不是全量:有条目被跳过、或条目/深度/时间任一触顶、或根没读开。
    /// UI 侧必须据此把话术降成「至少 N(未统计完)」(TASKS-STORAGE §2 E)。
    pub partial: bool,
}

/// 用默认上界度量(生产调用点)。永不 Err、永不 panic、永不无界阻塞。
pub fn dir_size(root: &Path) -> DirStat {
    dir_size_with(root, Limits::default())
}

/// 自定义上界度量(测试与"共享同一预算"的编排方用)。
pub fn dir_size_with(root: &Path, limits: Limits) -> DirStat {
    walk(root, limits, |dir, _| read_facts(dir))
}

/// 折叠逻辑:把"读一个目录"这件事外置成 `read`,于是三类降级(权限、链接、触顶)
/// 可以在没有特权、不起进程、不碰机主数据的前提下逐条断言。
///
/// `read(dir, depth)` 返回 `None` = 这个目录读不开(权限/不存在/它是文件)。
pub fn walk<S>(root: &Path, limits: Limits, mut read: S) -> DirStat
where
    S: FnMut(&Path, u32) -> Option<Vec<Fact>>,
{
    let mut st = DirStat::default();
    let started = Instant::now();
    let check_every = u64::from(limits.check_every.max(1));
    // 显式栈 DFS:深度不由目录形状决定,故不存在递归爆栈这一档
    let mut stack: Vec<(PathBuf, u32)> = vec![(root.to_path_buf(), 0u32)];
    let mut seen: u64 = 0;

    while let Some((dir, depth)) = stack.pop() {
        // 每个目录开工前查一次预算:预算耗尽后**一个 syscall 都不再发**
        // (hanxi dirstats.go:20 的 MeasureChildren 同思路:「预算耗尽的后续子目录
        // 快速短路为 Partial,不排队烧 CPU」)
        if !limits.budget.is_zero() && started.elapsed() >= limits.budget {
            st.partial = true;
            return st;
        }
        let Some(facts) = read(&dir, depth) else {
            // 读不开:整棵子树无从得知。置 partial,遍历继续(兄弟目录照量)。
            // 根级失败在 hanxi 侧走 Stats.Err(dirstats.go:12「根不存在/不可读经 Err
            // 如实上报」);百工折成"零数据 + partial + skipped=1",调用方按 null 下发。
            st.partial = true;
            st.skipped += 1;
            continue;
        };
        if depth == 0 {
            st.dirs += 1; // 根读开了才算 1 个目录(见 DirStat::dirs 的注)
        }
        for fact in facts {
            seen += 1;
            if seen > limits.max_entries {
                st.partial = true;
                return st;
            }
            if seen.is_multiple_of(check_every)
                && !limits.budget.is_zero()
                && started.elapsed() >= limits.budget
            {
                st.partial = true;
                return st;
            }
            match fact {
                Fact::File(bytes) => {
                    st.files += 1;
                    st.bytes = st.bytes.saturating_add(bytes);
                }
                Fact::Dir(name) => {
                    st.dirs += 1;
                    if depth + 1 > limits.max_depth {
                        // 触深不触数:下面的东西没看,数就是下限
                        st.partial = true;
                        st.skipped += 1;
                    } else {
                        stack.push((dir.join(name), depth + 1));
                    }
                }
                // **恒不进入、恒不计数**:环与双计两条路一起堵死
                Fact::Link => {
                    st.skipped += 1;
                    st.partial = true;
                }
                Fact::Broken => {
                    st.skipped += 1;
                    st.partial = true;
                }
            }
        }
    }
    st
}

/// 真机读一个目录:一级条目的 Fact 列表;读不开返回 None。
///
/// Windows 侧 `DirEntry::file_type()` / `metadata()` 直接吃 `FindFirstFileW` 回填的
/// `WIN32_FIND_DATAW`(std `sys/fs/windows.rs`:`file_type()` 用 `dwFileAttributes` +
/// `dwReserved0` 的 reparse tag,`metadata()` 是 `self.data.into()`),
/// 即**每个条目零额外系统调用** —— 这是"扫 200 万条仍是秒级"的前提,
/// 也是这里绝不能用 `fs::metadata(path)` 的原因(那会为每条重开一次句柄)。
pub fn read_facts(dir: &Path) -> Option<Vec<Fact>> {
    let rd = fs::read_dir(dir).ok()?;
    let mut out = Vec::new();
    for e in rd {
        // unix 侧 readdir 迭代可能中途报错(EBADF/EIO);Windows 的 ReadDir 不产 Err,
        // 两种平台都折成 Broken 计数,不整树放弃。
        match e {
            Ok(e) => out.push(classify(&e)),
            Err(_) => out.push(Fact::Broken),
        }
    }
    Some(out)
}

/// 单条目分类。**先判链接/重解析点,再判目录**——顺序即防环判据。
fn classify(e: &fs::DirEntry) -> Fact {
    let Ok(ft) = e.file_type() else {
        return Fact::Broken;
    };
    if ft.is_symlink() {
        return Fact::Link;
    }
    #[cfg(windows)]
    {
        // std 的 `is_symlink` 只认"名字替身"类 reparse tag
        // (`sys/fs/windows.rs`:`is_reparse_point && reparse_tag & 0x20000000 != 0`),
        // 它已覆盖 symlink(0xA000000C)与 junction(0xA0000003)这两个能成环的族;
        // 这里对**所有** FILE_ATTRIBUTE_REPARSE_POINT 一律按链接处理(0x400),
        // 因为压缩/去重之类的 reparse 点也不该被当成"进去再数一遍"的目录 —— 宁少计不重入。
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        if e.metadata()
            .is_ok_and(|md| md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        {
            return Fact::Link;
        }
    }
    if ft.is_dir() {
        return Fact::Dir(e.file_name());
    }
    if ft.is_file() {
        return match e.metadata() {
            Ok(md) => Fact::File(md.len()),
            Err(_) => Fact::Broken,
        };
    }
    // 管道/字符设备/socket 一类的异形条目:既不该按文件计大小,也不该下探
    Fact::Broken
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn dir(name: &str) -> Fact {
        Fact::Dir(OsString::from(name))
    }

    /// 合成目录表:键是相对根的路径("" = 根),值 = 该目录的一级条目;`None` = 读不开。
    struct Script {
        root: PathBuf,
        tree: BTreeMap<String, Option<Vec<Fact>>>,
    }

    impl Script {
        fn new(root: &Path) -> Self {
            Self {
                root: root.to_path_buf(),
                tree: BTreeMap::new(),
            }
        }
        fn add(&mut self, rel: &str, facts: Option<Vec<Fact>>) -> &mut Self {
            self.tree.insert(rel.to_string(), facts);
            self
        }
        fn read(&mut self, path: &Path, depth: u32) -> Option<Vec<Fact>> {
            let rel = path.strip_prefix(&self.root).unwrap_or(Path::new(""));
            let key = if depth == 0 && rel.as_os_str().is_empty() {
                String::new()
            } else {
                rel.to_string_lossy().replace('\\', "/")
            };
            self.tree.get(&key).cloned().flatten()
        }
        fn measure(&mut self, limits: Limits) -> DirStat {
            let root = self.root.clone();
            walk(&root, limits, |p, d| self.read(p, d))
        }
    }

    /// **核心判据**:无权限子目录 + 符号链接 + 坏条目同树出现时,整体不 Err(类型上就没有
    /// Err 这一档),坏项进 `skipped`,`partial` 亮起,能数到的部分照数。
    #[test]
    fn broken_entries_degrade_to_partial_never_error() {
        let mut s = Script::new(Path::new("R"));
        s.add(
            "",
            Some(vec![
                Fact::File(100),
                dir("sub"),
                dir("locked"),
                Fact::Link,
                Fact::Broken,
            ]),
        );
        s.add("sub", Some(vec![Fact::File(50), dir("deep"), Fact::Broken]));
        s.add("sub/deep", Some(vec![Fact::File(7)]));
        s.add("locked", None); // 权限失败:read_dir 直接报错

        let st = s.measure(Limits::default());
        assert_eq!(st.bytes, 157, "只统计读得到的普通文件");
        assert_eq!(st.files, 3);
        assert_eq!(
            st.dirs, 4,
            "根 + sub + deep + 读不开的 locked(父级清册认它是目录)"
        );
        assert_eq!(st.skipped, 4, "locked(进不去)+2 个 Broken+1 个 Link");
        assert!(st.partial, "有任何跳过就必须让 UI 能说『这是部分统计』");
    }

    /// 干净树不得误报 partial(否则"至少 N"话术会把精确数说成下限)。
    #[test]
    fn clean_tree_is_exact() {
        let mut s = Script::new(Path::new("R"));
        s.add("", Some(vec![Fact::File(10), dir("a")]));
        s.add("a", Some(vec![Fact::File(20), Fact::File(30)]));
        let st = s.measure(Limits::default());
        assert_eq!(
            st,
            DirStat {
                bytes: 60,
                files: 3,
                dirs: 2,
                skipped: 0,
                partial: false,
            }
        );
    }

    /// 根读不开(不存在/无权限/它其实是文件):零数据 + partial,不 panic。
    #[test]
    fn unreadable_root_yields_zero_with_partial() {
        let mut s = Script::new(Path::new("R"));
        s.add("", None);
        let st = s.measure(Limits::default());
        assert_eq!(st.bytes, 0);
        assert_eq!(st.dirs, 0, "没确认它是目录就不计(与 hanxi 的 Err 档等价)");
        assert_eq!(st.skipped, 1);
        assert!(st.partial);
    }

    /// 条目上限:触顶即停,已计部分是下限,partial 亮起。
    #[test]
    fn entry_cap_stops_with_partial() {
        let mut s = Script::new(Path::new("R"));
        s.add("", Some((0..10u64).map(Fact::File).collect()));
        let st = s.measure(Limits {
            max_entries: 5,
            ..Default::default()
        });
        assert!(st.partial);
        assert!(st.files <= 5, "条目上限必须封顶计数: {:?}", st.files);
        assert!(st.bytes > 0, "触顶前的数据仍然有效");
    }

    /// 深度上限:无限深的合成树只走到 max_depth,不挂死、不 panic。
    #[test]
    fn depth_cap_stops_infinite_chain() {
        let mut s = Script::new(Path::new("R"));
        for d in 0..500 {
            // 键 = "x/x/…"(d 段),d=0 即根 ""
            let key = "x/".repeat(d);
            let key = key.trim_matches('/');
            s.add(key, Some(vec![Fact::File(1), dir("x")]));
        }
        let st = s.measure(Limits {
            max_depth: 6,
            ..Default::default()
        });
        assert!(st.partial);
        // 计数口径:根计 1;每一个"父级清册说是目录"的条目都计 dirs,
        // 即便它因触深**只计不进入**(那一档同时进 skipped)→ 根 + 7 层 = 8
        assert_eq!(st.dirs, 8, "触深那一档只计不进入,但目录本身是父级给的事实");
        assert_eq!(st.files, 7, "每层一个文件,触深即停,没进去的层没有文件");
        assert_eq!(st.skipped, 1, "被深闸挡下的那个目录计入 skipped");
    }

    /// 挂钟预算:耗尽即截断成下限,绝不"再扫完这点就好"。
    #[test]
    fn budget_exhaustion_truncates_to_lower_bound() {
        let mut s = Script::new(Path::new("R"));
        let mut top = Vec::new();
        for i in 0..2000 {
            s.add(&format!("d{i}"), Some(vec![Fact::File(1); 10]));
            top.push(dir(&format!("d{i}")));
        }
        s.add("", Some(top));
        let st = s.measure(Limits {
            budget: Duration::from_nanos(1),
            ..Default::default()
        });
        assert!(st.partial);
        assert_eq!(st.files, 0, "预算已耗尽则一个字节都不该再要");
    }

    /// `budget = 0` 的口径照 hanxi:不限时(`dirstats.go:60`)。
    #[test]
    fn zero_budget_means_unlimited() {
        let mut s = Script::new(Path::new("R"));
        s.add("", Some(vec![Fact::File(3), dir("a")]));
        s.add("a", Some(vec![Fact::File(4)]));
        let st = s.measure(Limits {
            budget: Duration::ZERO,
            ..Default::default()
        });
        assert!(!st.partial);
        assert_eq!(st.bytes, 7);
    }

    // ---------- 真文件系统 ----------

    fn tmp_tree(tag: &str) -> PathBuf {
        // 仓内既有约定:env::temp_dir() + pid 命名(bg-app/src/settings.rs、
        // bg-artifact/src/packagecache.rs 同形),不引 tempfile 新依赖。
        let p = std::env::temp_dir().join(format!("bgdirstats_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).expect("建临时树");
        p
    }

    /// 真树:大量小文件 + 嵌套目录 + 一个 0 字节文件,钉住精确计数。
    #[test]
    fn real_tree_with_many_small_files_counts_exactly() {
        let root = tmp_tree("many");
        let mut want_bytes = 0u64;
        let mut want_files = 0u64;
        for d in 0..10 {
            let sub = root.join(format!("d{d}"));
            fs::create_dir_all(&sub).unwrap();
            for f in 0..200 {
                let n = 1 + (f % 7) as u64; // 1..7 字节
                fs::write(sub.join(format!("f{f}.bin")), vec![b'x'; n as usize]).unwrap();
                want_bytes += n;
                want_files += 1;
            }
        }
        fs::write(root.join("empty.bin"), []).unwrap();
        want_files += 1; // 0 字节文件也是文件(它确实存在,只是不贡献字节)

        let t = Instant::now();
        let st = dir_size(&root);
        let took = t.elapsed();
        // 量级留痕:主会话验收判据是"耗时上界有实测数",这里把实测打印进测试输出
        println!(
            "dir_size: {} 条目 / {} 字节 → {:.3} ms(partial={})",
            want_files + 11,
            st.bytes,
            took.as_secs_f64() * 1000.0,
            st.partial
        );
        assert_eq!(st.bytes, want_bytes);
        assert_eq!(st.files, want_files);
        assert_eq!(st.dirs, 11, "根 + 10 个子目录");
        assert!(!st.partial, "干净临时树不该出现跳过: {st:?}");
        assert!(
            took < Duration::from_secs(20),
            "2011 个条目扫了 {took:?},预算档位明显失配"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn real_missing_root_is_partial_zero() {
        let base = tmp_tree("ghost");
        let ghost = base.join("never_created");
        let st = dir_size(&ghost);
        assert!(st.partial && st.bytes == 0 && st.dirs == 0);
        // 自造自清:tmp_tree 建的基座必须一起删掉(测试不许在机主临时目录留垃圾)
        let _ = fs::remove_dir_all(&base);
    }

    /// "它是文件不是目录"同样不许 Err:read_dir 报错 → partial。
    #[test]
    fn real_file_as_root_is_partial_zero() {
        let root = tmp_tree("asfile");
        let f = root.join("x.bin");
        fs::write(&f, b"12345").unwrap();
        let st = dir_size(&f);
        assert!(st.partial && st.files == 0);
        fs::remove_dir_all(&root).unwrap();
    }

    /// 真树上套一层小上界:证明"上限"在真实读法下也生效。
    #[test]
    fn real_tree_respects_entry_cap() {
        let root = tmp_tree("cap");
        for i in 0..50 {
            fs::write(root.join(format!("f{i}")), b"x").unwrap();
        }
        let st = dir_size_with(
            &root,
            Limits {
                max_entries: 10,
                ..Default::default()
            },
        );
        assert!(st.partial);
        assert!(st.files <= 10);
        fs::remove_dir_all(&root).unwrap();
    }

    /// unix:符号链接指向父目录(成环 bait)+ 无权限目录(chmod 000)必须只降级不报错。
    #[cfg(unix)]
    #[test]
    fn real_symlink_and_denied_dir_never_error() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tmp_tree("unix");
        let sub = root.join("sub");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("a.txt"), b"abc").unwrap();
        symlink(&root, root.join("loop")).unwrap(); // 环 bait
        let locked = root.join("locked");
        fs::create_dir_all(&locked).unwrap();
        fs::write(locked.join("hidden.txt"), b"nope").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

        let st = dir_size(&root);
        assert!(st.partial, "有链接/读不开的子目录时必须亮 partial");
        assert!(st.files >= 1, "可读部分照数: {st:?}");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    /// Windows 真机 opportunistic 用例:**只提权环境才会遇到**读不开的根
    /// (`C:\System Volume Information` 对普通用户是 ERROR_ACCESS_DENIED)。
    /// 提权时该用例自动空转 —— 绝不用"必须失败"去钉机器状态,那会造成假红/假绿。
    /// 它钉的是 hanxi 台账点名的那一类:权限拒绝不许把遍历拖死。
    #[cfg(windows)]
    #[test]
    fn real_denied_root_does_not_hang_or_panic() {
        let denied = Path::new(r"C:\System Volume Information");
        if fs::read_dir(denied).is_ok() {
            eprintln!("该目录可读(提权环境):跳过降级断言");
            return;
        }
        let t = Instant::now();
        let st = dir_size(denied);
        assert!(st.partial && st.files == 0 && st.dirs == 0);
        assert!(
            t.elapsed() < Duration::from_secs(2),
            "被拒即回,不重试: {t:?}"
        );
    }

    /// 真机大目录 + 紧预算:证明挂钟预算能兜住"扫不完"的目录(读只读、不写任何系统目录)。
    #[cfg(windows)]
    #[test]
    fn real_busy_directory_is_capped_by_budget() {
        let root = std::env::temp_dir();
        let t = Instant::now();
        let st = dir_size_with(
            &root,
            Limits {
                budget: Duration::from_millis(50),
                ..Default::default()
            },
        );
        let took = t.elapsed();
        println!("temp_dir 度量:{st:?} 耗时 {took:?}");
        // 只要求"不炸场 + 有界";partial 与否取决于该机器上临时目录的真实规模,不钉死
        assert!(took < Duration::from_secs(30), "预算外的白等: {took:?}");
    }
}
