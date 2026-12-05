//! 解包器族:Zip(ZipSlip 闸)· Rar5(S3 结论:rar-rs 0.17,接线待波 3)· Msi/MSIX/NSIS(方言)。
//! 一切解包必经本模块,tree.rs 只拿结果(纪律 2)。

use std::io::{Read, Seek, Write};
use std::path::{Component, Path};

use crate::fetch::{DiskBudget, Stage};
use crate::packagecache;
use crate::spec::PackageIdentity;
use crate::{Cancel, Error, Result};

/// 解包条数上限(半路炸弹防护;heukms 5 条、openidea 数百条,顶到 2 万即异常)。
const MAX_ENTRIES: usize = 20_000;

/// 解包期复用的拷贝块大小。与 fetch 的 `CHUNK` 同值但**各自独立**:这里的粒度是
/// "单个条目的取消响应上界",那里是"整包传输的取消响应上界",改一个不该牵动另一个。
const COPY_CHUNK: usize = 64 * 1024;

/// 条目循环的检查点接缝(D33)。
///
/// 为什么不是把 `&Cancel` 直接写死在循环里:回归闸需要一个「第 N 个条目才翻脸」的
/// **确定性**机关,才能钉住"循环中段取消 → 回滚干净"这条路径 —— 让两个线程抢时序的
/// 测法会时灵时不灵,钉不住任何东西(本仓 #17/#18 的教训:红点只加不灭 = 假绿灯)。
/// 生产一律走 [`Cancel`](crate::Cancel),它就是本 trait 的唯一实现。
pub(crate) trait Gate: Sync {
    /// 开跑前(碰任何文件系统之前)。
    fn start(&self) -> Result<()>;
    /// 第 `index` 个条目**动手之前**;`Err` 即整段中止并回滚。
    fn entry(&self, index: usize) -> Result<()>;
}

impl Gate for Cancel {
    fn start(&self) -> Result<()> {
        self.check()
    }
    fn entry(&self, _index: usize) -> Result<()> {
        self.check()
    }
}

/// zip → dest_dir:逐条路径闸(绝对/盘符/`..` 越界即整包拒),deflate 解压,
/// **条目级 + 大块拷贝级取消**(D33)。
///
/// 取消/越界/IO 失败一律**回滚本次新造的条目**:目标目录不许留半解产物,
/// 已存在的旧文件永不触碰(回滚只删"我们才造出来"的东西 —— 否则取消反而在毁数据)。
/// 检查点分布对齐 hanxi `artifact/unpack.go:85,155,236,245,293`(开跑前 / 每条前 /
/// 大条目拷贝中段),失败语义同"取消返回 context.Canceled" → 本仓 [`Error::Cancelled`]。
///
/// `disk` = 磁盘预检接缝(B8):`free_bytes` 由装配根注入(探针在 bg-win32),
/// `None` 即跳过。**展开体积在这里能拿到精确值**(中央目录声明),比下载段的倍率估计硬。
/// 返回解出的相对路径清单(锚点定位用)。fixture 测试平移判据。
pub fn unpack_zip(
    zip: &Path,
    dest: &Path,
    cancel: &Cancel,
    disk: DiskBudget,
) -> Result<Vec<String>> {
    let file = std::fs::File::open(zip).map_err(|e| Error::Io {
        path: zip.to_path_buf(),
        source: e,
    })?;
    unpack_gated(file, dest, cancel, disk)
}

/// 泛型内核(接缝):回归闸用它挂"读到第 N 次就翻脸的假源"/"第 N 条才停的假闸",
/// 于是取消落在**循环中段**是可指定的事实,而不是线程抢出来的运气。
fn unpack_gated<R: Read + Seek>(
    src: R,
    dest: &Path,
    gate: &dyn Gate,
    disk: DiskBudget,
) -> Result<Vec<String>> {
    // 开跑前第一道位(hanxi unpack.go:85 同位):已取消就一个字节都不碰
    gate.start()?;
    let mut archive =
        zip::ZipArchive::new(src).map_err(|e| Error::Tx(format!("zip 打开失败: {e}")))?;
    if archive.len() > MAX_ENTRIES {
        return Err(Error::Tx(format!("zip 条目异常多: {}", archive.len())));
    }
    // 预检闸:放在 create_dir_all **之前** —— 不足时目录连一个空壳都不许多(验收 ③)
    let disk = match archive.decompressed_size() {
        // 中央目录有声明 → 用它,并清掉包体积档:解包段只需"展开"一份,而空包(声明 0)
        // 若还留着 package_bytes,会被 `expanded()` 的倍率兜底误算成"还要 4×包体积"。
        // 红线:声明值是**不可信输入**,只用来做预检与话术,绝不当成"解压后必是这个数"
        // (真撞盘满由逐条写盘报错 + 回滚兜底)。
        // `None` = 该包用 data descriptor 流式写入,体积未声明 → 退回调用方给的估计/倍率。
        Some(claim) => DiskBudget {
            free_bytes: disk.free_bytes,
            package_bytes: 0,
            expanded_bytes: u64::try_from(claim).unwrap_or(u64::MAX),
        },
        None => disk,
    };
    disk.check(dest, Stage::Unpack)?;

    // 回滚账本:dest 是不是我们建的、本次新造了哪些顶格条目
    let dest_existed = dest.exists();
    let dest_canon = std::fs::create_dir_all(dest)
        .and_then(|()| dest.canonicalize())
        .map_err(|e| Error::Io {
            path: dest.to_path_buf(),
            source: e,
        })?;
    let mut rb = Rollback {
        dest_created: !dest_existed,
        fresh: Vec::new(),
        seen: Vec::new(),
    };

    let built = (|| -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut buf = vec![0u8; COPY_CHUNK];
        for i in 0..archive.len() {
            // 每条一个检查点(hanxi :155/:236 同位):取消不该等整包解完才生效
            gate.entry(i)?;
            let mut entry = archive
                .by_index(i)
                .map_err(|e| Error::Tx(format!("zip 条目 {i} 损坏: {e}")))?;
            // ZipSlip 闸:对**规范化前的相对路径**做词法审计,再验证拼接结果
            let rel = sanitize_rel(entry.name())?;
            let target = dest_canon.join(&rel);
            if !target.starts_with(&dest_canon) {
                return Err(Error::ZipSlip {
                    entry: entry.name().to_string(),
                    target: target.display().to_string(),
                });
            }
            rb.track(&dest_canon, &rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&target).map_err(|e| Error::Io {
                    path: target.clone(),
                    source: e,
                })?;
            } else {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| Error::Io {
                        path: parent.to_path_buf(),
                        source: e,
                    })?;
                }
                // **流式**落盘(改造前是 read_to_end 全量进内存再 fs::write):
                // ①取消能在条目中段生效(大条目不再要等整条解完);
                // ②摘掉 `Vec::with_capacity(entry.size())` 这枚炸弹 —— 声明 4 GiB 的
                //   假头会把内存要死,而 MAX_ENTRIES 只数条数、不管体积。
                let mut file = std::fs::File::create(&target).map_err(|e| Error::Io {
                    path: target.clone(),
                    source: e,
                })?;
                loop {
                    // 大条目拷贝段的检查点(hanxi :245/:293 同位)
                    gate.entry(i)?;
                    let n = entry.read(&mut buf).map_err(|e| Error::Io {
                        path: target.clone(),
                        source: e,
                    })?;
                    if n == 0 {
                        break;
                    }
                    file.write_all(&buf[..n]).map_err(|e| Error::Io {
                        path: target.clone(),
                        source: e,
                    })?;
                }
            }
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
        Ok(out)
    })();

    match built {
        Ok(list) => Ok(list),
        Err(e) => {
            // 取消、越界、半路 IO 错共用一条收摊路径:半解产物当场抹掉(D33 验收 ④)
            rb.undo(&dest_canon);
            Err(e)
        }
    }
}

/// 回滚账本:只记**本次新造**的东西,进来之前就存在的一律不碰。
struct Rollback {
    dest_created: bool,
    /// 本次新造的顶格条目(dest 下的第一层)
    fresh: Vec<std::path::PathBuf>,
    /// 已经问过一次 `exists()` 的顶格名(同目录多条只判一次)
    seen: Vec<std::ffi::OsString>,
}

impl Rollback {
    /// 记一条落点:取相对路径的**顶格名**(第一层),首次出现且此刻还不存在 → 登记为待撤。
    /// 记顶格而不是记全路径,是为了把"顺手 create_dir_all 出来的中间目录"一并撤掉 ——
    /// 只删最里层文件会留下一串空目录,那同样是"半解产物"。
    fn track(&mut self, root: &Path, rel: &Path) {
        // sanitize_rel 已保证分量只剩 Normal,这里直接取顶格名(&OsStr)
        let head = match rel.components().next() {
            Some(Component::Normal(name)) => name,
            _ => return,
        };
        if self.seen.iter().any(|s| s == head) {
            return;
        }
        self.seen.push(head.to_os_string());
        let top = root.join(head);
        if !top.exists() {
            self.fresh.push(top);
        }
    }

    fn undo(self, dest: &Path) {
        for p in &self.fresh {
            // 顶格条目是目录时整棵撤(里面的东西也都是本次写的)
            let _ = if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };
        }
        if self.dest_created {
            let _ = std::fs::remove_dir_all(dest);
        }
    }
}

/// zip 中央目录声明的**展开总体积**(只读头,不解压;`None` = 该包用 data descriptor
/// 流式写入,体积未声明)。
///
/// 用途:装配根给下载段填 [`DiskBudget::expanded_bytes`],让"包 + 展开"那一档从倍率
/// 估计升级为声明值。红线:这是**不可信输入**,只做预检与话术,不当成解压承诺
/// (伪造头报 0 的包由逐条写盘 + `MAX_ENTRIES` 那侧兜)。
pub fn expanded_bytes(zip: &Path) -> Option<u64> {
    let file = std::fs::File::open(zip).ok()?;
    u64::try_from(zip::ZipArchive::new(file).ok()?.decompressed_size()?).ok()
}

/// 路径词法审计:`..`/绝对/盘符一律拒(Windows 反斜杠也按分隔符拆)。
fn sanitize_rel(name: &str) -> Result<std::path::PathBuf> {
    if name.is_empty() {
        return Err(Error::ZipSlip {
            entry: name.into(),
            target: "<空名>".into(),
        });
    }
    let p = Path::new(name);
    if p.is_absolute() || name.contains(':') || name.starts_with('/') || name.starts_with('\\') {
        return Err(Error::ZipSlip {
            entry: name.into(),
            target: "<绝对路径>".into(),
        });
    }
    let mut out = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(seg) => out.push(seg),
            Component::ParentDir => {
                return Err(Error::ZipSlip {
                    entry: name.into(),
                    target: "<.. 越界>".into(),
                });
            }
            // CurDir/RootlessDrive 等杂态:丢弃(如 "./x" 归一为 "x")
            Component::CurDir => {}
            _ => {
                return Err(Error::ZipSlip {
                    entry: name.into(),
                    target: "<异常分量>".into(),
                });
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(Error::ZipSlip {
            entry: name.into(),
            target: "<归零>".into(),
        });
    }
    Ok(out)
}

/// RAR5(S3 全绿:rar-rs 0.17 verify+extract)。接线在波 3 批(依赖重,先不进主链路)。
pub fn unpack_rar5(_rar: &Path, _dest: &Path) -> Result<Vec<String>> {
    Err(Error::Tx(
        "rar-rs 接线待波3(判据已过:docs/refactor/spike/S3.md)".into(),
    ))
}

/// msiexec /i 静默(keyviz/piclite 形态;提权参数由 elev 侧拼)。
pub fn install_msi(_msi: &Path, _args: &[String]) -> Result<u32> {
    Err(Error::Tx("msiexec 链待波3批".into()))
}

pub fn silent_nsis(_exe: &Path, _args: &[String]) -> Result<u32> {
    Err(Error::Tx("NSIS 链待波3批(recordly)".into()))
}

/// MSIX(nanazip,D5):**路由到 packagecache 缓存通道**,不解包落位。
///
/// 本函数刻意**不**走 `unpack_zip` / tree.rs 锚点通道——msixbundle 是「原包整体缓存 +
/// 系统部署」形态,`layout.tree_prefix`/`anchor`/`process.exe` 全空(TASKS-NANAZIP §1、
/// DECISIONS.md:24 D5:绝不把 msixbundle 解到 versions 当便携跑;tree.rs:141 非 zip
/// 拒绝分支正是给它准备的)。这里只做「下载落盘的原包 → 全链核验 → 原子提交缓存」一段;
/// 后续 `Add-AppxPackage` 部署归 bg-app 装配根经 [`packagecache::PackageCache::deploy`]
/// 的回调接缝执行(本 crate 零系统调用)。失败返回带原因的 Err,绝不返回假 u32 成功码。
///
/// 参数直接透传给 [`packagecache::PackageCache::commit`];调用方(bg-app 安装链)须先
/// `PackageCache::lease(Install)` 取租约贯穿下载→提交→部署(hanxi service.go:262-275)。
///
/// 本函数按 `versions_dir/module` **重建**一个缓存视图,这与调用方手里的实例不冲突:
/// 单槽的标识是**缓存根**而非实例(`packagecache::Slot::shared_for`),同根重建的视图
/// 与调用方的 Clone 共用一把槽,既认账调用方的租约,也照样对在途操作互斥;
/// 换根(别的模块/别的 versions 树)则互不相认,租约防伪仍然有效。
pub fn install_msix(
    versions_dir: &Path,
    module: &str,
    version: &str,
    bundle: &Path,
    expect: &packagecache::ExpectedAsset,
    identity: &PackageIdentity,
    lease: &packagecache::Lease,
) -> Result<packagecache::CachedPackage> {
    let cache = packagecache::PackageCache::new(versions_dir, module)?;
    cache.commit(version, bundle, expect, identity, lease)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slips_are_rejected() {
        assert!(sanitize_rel("../evil").is_err());
        assert!(sanitize_rel("a/../../evil").is_err());
        assert!(sanitize_rel("/etc/passwd").is_err());
        assert!(sanitize_rel("C:/windows/x").is_err());
        assert!(sanitize_rel("\\share\\x").is_err());
        assert_eq!(sanitize_rel("./ok.txt").unwrap(), Path::new("ok.txt"));
        assert_eq!(
            sanitize_rel("sub\\dir/a.exe").unwrap(),
            Path::new("sub").join("dir").join("a.exe")
        );
    }

    #[test]
    fn unpacks_and_gates_real_zip() {
        // 现造一个含好条目+越界条目的 zip:越界包必须整包拒、零落盘
        fn zip_bytes(names: &[&str]) -> Vec<u8> {
            let mut buf = std::io::Cursor::new(Vec::new());
            {
                let mut w = zip::ZipWriter::new(&mut buf);
                let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated);
                for n in names {
                    w.start_file(*n, opts).unwrap();
                    use std::io::Write;
                    w.write_all(b"payload").unwrap();
                }
                w.finish().unwrap();
            }
            buf.into_inner()
        }
        let dir = std::env::temp_dir().join(format!("bgzip_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // 好包
        let good = dir.join("good.zip");
        std::fs::write(&good, zip_bytes(&["a.txt", "sub/b.exe"])).unwrap();
        let list = unpack_zip(
            &good,
            &dir.join("out"),
            &Cancel::new(),
            DiskBudget::default(),
        )
        .unwrap();
        assert!(list.contains(&"a.txt".to_string()));
        assert!(dir.join("out/sub/b.exe").exists());

        // 毒包:.. 越界 → 拒
        let evil = dir.join("evil.zip");
        std::fs::write(&evil, zip_bytes(&["ok.txt", "../escape.txt"])).unwrap();
        let out2 = dir.join("out2");
        let e = unpack_zip(&evil, &out2, &Cancel::new(), DiskBudget::default()).unwrap_err();
        assert!(matches!(e, Error::ZipSlip { .. }), "未触发 ZipSlip: {e}");
        assert!(!dir.join("escape.txt").exists(), "越界条目不得落盘");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// D33 / B8 回归闸:解包段的取消(条目级 + 条目中段)、失败回滚、解包档预检。
/// 全部离线:假源 = 内存字节,机关 = 计数/阈值,不靠线程抢时序。
#[cfg(test)]
mod d33_gates {
    use super::*;
    use std::io::Cursor;

    /// 每次调用唯一沙盒(同进程多测试并行,不能共用 pid 名)。
    fn sandbox(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bg_{}_{}_{}", std::process::id(), tag, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 造 zip:`Stored`(不压缩)让"源字节数 ≈ 条目体积",于是"读到第几兆翻脸"
    /// 落在哪个条目是可算的;`(name, len)` 逐条填可辨识内容。
    /// 条目脚本(String 拥有名字,避免调用方为借位再做一次 vec 转换)。
    fn zip_stored<I: IntoIterator<Item = (String, usize)>>(items: I) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, len) in items {
                w.start_file(name.as_str(), opts).unwrap();
                for chunk in 0..(len / 4096).max(1) {
                    let byte = (chunk % 251) as u8;
                    w.write_all(&vec![byte; 4096.min(len)]).unwrap();
                }
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    /// 假源:累计读到 `at` 字节就把取消位按下 —— 于是"取消落在条目中段"是测试
    /// 指定的事实。位按下后源照常供数据:被测实现必须**自己**在检查点停住。
    struct TripCursor {
        inner: Cursor<Vec<u8>>,
        seen: u64,
        at: u64,
        cancel: Cancel,
    }

    impl Read for TripCursor {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.seen += n as u64;
            if self.seen >= self.at {
                self.cancel.cancel();
            }
            Ok(n)
        }
    }

    impl Seek for TripCursor {
        fn stream_position(&mut self) -> std::io::Result<u64> {
            self.inner.stream_position()
        }
        fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    /// 确定性机关:第 `n` 个条目起返回取消(生产不走这条,只给回归闸钉"循环中段")。
    struct After(usize);

    impl Gate for After {
        fn start(&self) -> Result<()> {
            Ok(())
        }
        fn entry(&self, index: usize) -> Result<()> {
            if index >= self.0 {
                Err(Error::Cancelled)
            } else {
                Ok(())
            }
        }
    }

    /// 账本路径(与 journal.rs 私有 `Journal::path` 同式;那边不外泄私有 fn)。
    fn ledger(root: &Path) -> std::path::PathBuf {
        root.join("journal.json")
    }

    /// 目录里剩了什么(零残留断言用)。
    fn names(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 取消位开跑前就亮 → 一个字节都不许碰(dest 连空壳都不该出现)。
    #[test]
    fn cancel_before_start_touches_nothing() {
        let dir = sandbox("un_pre");
        let zip = dir.join("a.zip");
        std::fs::write(&zip, zip_stored([("one.bin".to_string(), 64 * 1024)])).unwrap();
        let dest = dir.join("out");
        let cancel = Cancel::new();
        cancel.cancel();
        let e = unpack_zip(&zip, &dest, &cancel, DiskBudget::default()).unwrap_err();
        assert!(
            matches!(e, Error::Cancelled),
            "取消必须落在 Cancelled 档: {e}"
        );
        assert!(!dest.exists(), "已取消还建目录 = 半路残留");
        assert_eq!(names(&dir), vec!["a.zip".to_string()], "沙盒里只剩输入包");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **条目中段**取消(真 Cancel + 假源阈值):已写出的条目必须整条撤走,
    /// 而调用方目录里原有的东西一根汗毛都不许动。
    #[test]
    fn cancel_mid_entry_rolls_back_and_spares_foreign_files() {
        let dir = sandbox("un_mid");
        // 6 × 2 MiB Stored:总量 12 MiB,阈值 4 MiB → 必然落在第 2~3 个条目之间
        let bytes = zip_stored(
            (0..6)
                .map(|i| (format!("big{i}.bin"), 2 * 1024 * 1024))
                .collect::<Vec<_>>(),
        );
        let zip = dir.join("big.zip");
        std::fs::write(&zip, &bytes).unwrap();

        let dest = dir.join("stage");
        std::fs::create_dir_all(&dest).unwrap();
        // dest 已存在 + 里面有个旧文件:回滚只准删本次新造的,旧文件必须活下来
        std::fs::write(dest.join("keep.txt"), b"pre-existing").unwrap();

        let cancel = Cancel::new();
        let src = TripCursor {
            inner: Cursor::new(bytes.clone()),
            seen: 0,
            at: 4 * 1024 * 1024,
            cancel: cancel.clone(),
        };
        let e = unpack_gated(src, &dest, &cancel, DiskBudget::default()).unwrap_err();
        assert!(
            matches!(e, Error::Cancelled),
            "条目中段取消必须报 Cancelled: {e}"
        );
        assert!(dest.exists(), "dest 是调用方建的,回滚不许连锅端");
        for i in 0..6 {
            assert!(
                !dest.join(format!("big{i}.bin")).exists(),
                "第 {i} 条半解产物没被撤走"
            );
        }
        assert_eq!(
            names(&dest),
            vec!["keep.txt".to_string()],
            "回滚吃掉了调用方原有的文件"
        );
        assert_eq!(
            std::fs::read(dest.join("keep.txt")).unwrap(),
            b"pre-existing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 条目检查点(确定性机关):第 2 条起停手 → 第 0、1 条已落盘也一并撤走。
    /// dest 由本函数创建 → 连目录都不许多(验收 ④:目标目录不留半解产物)。
    #[test]
    fn gate_stops_at_entry_and_undoes_written_entries() {
        let dir = sandbox("un_gate");
        let items = [
            ("a.txt".to_string(), 8 * 1024),
            ("b.txt".to_string(), 8 * 1024),
            ("sub/c.txt".to_string(), 8 * 1024),
            ("d.txt".to_string(), 8 * 1024),
        ];
        let bytes = zip_stored(items);
        let dest = dir.join("out");
        let e =
            unpack_gated(Cursor::new(bytes), &dest, &After(2), DiskBudget::default()).unwrap_err();
        assert!(matches!(e, Error::Cancelled), "机关取消应报 Cancelled: {e}");
        assert!(!dest.exists(), "本次新建的 dest 与半解条目必须一起撤走");
        assert_eq!(names(&dir), Vec::<String>::new(), "沙盒里不许有解包残留");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 越界包同理:**整包拒 = 零落盘**,先前解出的条目也要跟着撤。
    #[test]
    fn zip_slip_rejects_and_rolls_back() {
        let dir = sandbox("un_slip");
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
            w.start_file("ok.txt", opts).unwrap();
            w.write_all(b"payload").unwrap();
            w.start_file("sub/nested.txt", opts).unwrap();
            w.write_all(b"payload").unwrap();
            w.start_file("../escape.txt", opts).unwrap();
            w.write_all(b"evil").unwrap();
            w.finish().unwrap();
        }
        let dest = dir.join("out");
        let e = unpack_gated(
            Cursor::new(buf.into_inner()),
            &dest,
            &Cancel::new(),
            DiskBudget::default(),
        )
        .unwrap_err();
        assert!(matches!(e, Error::ZipSlip { .. }), "未触发 ZipSlip: {e}");
        assert!(!dir.join("escape.txt").exists(), "越界条目不得落盘");
        assert!(
            !dest.exists(),
            "越界整包拒 = 先前条目也不留(旧实现会留下 ok.txt)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 解包档预检:不足即在 `create_dir_all` **之前**报错,目录零变化。
    /// 需求用的是 zip 中央目录的**声明值**(比下载段的倍率估计精确)。
    #[test]
    fn disk_precheck_blocks_unpack_before_mkdir() {
        let dir = sandbox("un_disk");
        let bytes = zip_stored([("big.bin".to_string(), 3 * 1024 * 1024)]);
        let zip = dir.join("b.zip");
        std::fs::write(&zip, &bytes).unwrap();
        let declared = expanded_bytes(&zip).expect("Stored 包必有中央目录声明");
        assert!(
            declared >= 3 * 1024 * 1024,
            "声明值 {declared} 低于条目体积"
        );

        let dest = dir.join("out");
        let cancel = Cancel::new();
        // 只给"够放包、不够放展开"的余量:下载档勉强,解包档必须拒
        let tight = DiskBudget {
            free_bytes: Some(declared - 1),
            package_bytes: 0,
            expanded_bytes: 0,
        };
        let e = unpack_zip(&zip, &dest, &cancel, tight).unwrap_err();
        match e {
            Error::NoDiskSpace {
                stage, need, have, ..
            } => {
                assert_eq!(stage, Stage::Unpack);
                assert_eq!(need, declared, "解包档需求 = 展开声明值");
                assert_eq!(have, declared - 1);
            }
            other => panic!("解包预检必须报 NoDiskSpace,实际 {other:?}"),
        }
        assert!(!dest.exists(), "预检不足时连目录壳都不许多");
        assert_eq!(names(&dir), vec!["b.zip".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 探针缺席 = 跳过预检(与下载段同一口径,别一处严一处松)。
    #[test]
    fn no_probe_skips_unpack_precheck() {
        let dir = sandbox("un_noprobe");
        let zip = dir.join("a.zip");
        std::fs::write(&zip, zip_stored([("a.txt".to_string(), 1024)])).unwrap();
        let dest = dir.join("out");
        let out = unpack_zip(&zip, &dest, &Cancel::new(), DiskBudget::default()).unwrap();
        assert_eq!(out, vec!["a.txt".to_string()]);
        assert!(dest.join("a.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **取消后的账本形状**(D33 验收 ④):半解产物已回滚,账本要么被 `abort` 当场销掉,
    /// 要么至少能被下次启动的 `recover` 销账 —— 两种都不许留下"看起来还有一单在跑"。
    #[test]
    fn cancelled_unpack_leaves_no_uncommitted_transaction() {
        let root = sandbox("un_journal");
        let items: Vec<(String, usize)> = (0..4).map(|i| (format!("f{i}.txt"), 8 * 1024)).collect();
        let bytes = zip_stored(items);
        let zip = root.join("pkg.zip");
        std::fs::write(&zip, &bytes).unwrap();
        let staging = root.join(".staging_1.0.0");

        let op = crate::journal::Op::Unpacking {
            module: "m".into(),
            version: "1.0.0".into(),
            staging: staging.clone(),
        };
        let mut j = crate::journal::Journal::open(&root).unwrap();
        j.begin(&root, op.clone()).unwrap();
        assert!(ledger(&root).exists());

        // 第 2 条起取消:半解产物当场回滚(本测试钉的是解包段自己的承诺)
        let e = unpack_gated(
            Cursor::new(bytes),
            &staging,
            &After(2),
            DiskBudget::default(),
        )
        .unwrap_err();
        assert!(matches!(e, Error::Cancelled), "实际 {e}");
        assert!(!staging.exists(), "取消后 staging 不许存在");

        // 销账(装配根在 Cancelled 分支该调这个)→ 账本文件消失,退出编排看见"干净"
        j.abort(&root, &op).unwrap();
        assert!(
            !ledger(&root).exists(),
            "无未提交事务则应无账本(shutdown.rs:14 口径)"
        );
        assert_eq!(crate::journal::Journal::recover(&root).unwrap(), 0);
        assert_eq!(names(&root), vec!["pkg.zip".to_string()], "取消后零残留");
        let _ = std::fs::remove_dir_all(&root);
    }
}
