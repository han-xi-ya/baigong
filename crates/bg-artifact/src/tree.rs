//! Tree:versions/<module>/<entry>_<ver>/ 事务目录。
//! 安装 = journal.begin → 解包到 staging → 锚点定位剥壳 → rename 落位 → 写 meta.json → journal.finish。
//! 任何一步失败:staging 删除、旧版本原封不动(崩溃由 journal.recover 兜底)。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fetch::DiskBudget;
use crate::journal::{Journal, Op};
use crate::spec::{AssetRule, Layout, Spec};
use crate::unpack;
use crate::{Cancel, Error, Result};

/// 单条已安装版本的账本(meta.json,形状继承 hanxi artifact.Meta)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub module: String,
    pub version: String,
    /// 上游标识(摘要 hex / 资产名;雷达与完整性判据)
    pub origin: String,
    pub installed_at: String,
    /// 相对模块根的 exe 路径(落位完成后的实际值)
    pub exe: PathBuf,
    /// 下载时核过的那个("algo:hex" 的 hex 段或全串,原样存)
    pub digest: Option<String>,
    /// 导入兜底安装(非下载链)标记
    pub imported: bool,
}

/// 一个模块的版本树视图(root = versions/ 目录)。
/// spec 借用任意生命周期('static 的 LazyLock 自然流入;测试可借局部)。
pub struct Tree<'a> {
    pub root: PathBuf,
    pub spec: &'a Spec,
}

impl<'a> Tree<'a> {
    pub fn open(root: PathBuf, spec: &'a Spec) -> Self {
        Self { root, spec }
    }

    /// 该模块的版本树根(百工新增:体积缓存失效要按子树清,见 bg-app::sizes)。
    pub fn module_dir(&self) -> PathBuf {
        self.root.join(self.spec.id)
    }

    /// 「使用版本」指针文件(与版本目录同级,故 `installed_dirs()` 的"只看目录"过滤天然跳过它)。
    ///
    /// **hanxi 未实现成文件,百工新增**:hanxi 把这个状态放在它的 settings 库里
    /// (`airsnip/service.go:311-322 SetActiveVersion` → `s.store.SetActive`),
    /// 百工侧没有为单个模块状态开一张全局表,指针随版本树走有三条硬好处:
    /// ① 卸载整棵 `versions/<id>/` 时指针同灭,不会留下指向空气的孤儿态;
    /// ② bg-app 不需要新的落盘位置与迁移代码;
    /// ③ 一个文件的损坏只影响一个模块(读不出来即回落"最新已装",见 [`Tree::current_exe_dir`])。
    fn active_marker(&self) -> PathBuf {
        self.module_dir().join("active.txt")
    }

    /// 指针原文(不做有效性判断;有效性校验在 [`Tree::resolve_current`] 里,
    /// 因为"有效"取决于当次枚举到的已装集合,不能脱离它单判)。
    fn read_active_raw(&self) -> Option<String> {
        let raw = std::fs::read_to_string(self.active_marker()).ok()?;
        let v = raw.trim().to_string();
        (!v.is_empty()).then_some(v)
    }

    /// 设定「使用版本」:先校验该版本真已落位且锚点在场,再写指针。
    ///
    /// 判据照 hanxi `airsnip/service.go:310-322`(先 `manager.ResolveExe(targetVersion)`
    /// 失败即回错、成功才 `store.SetActive`)+ `version/manager.go:126-131`
    /// (锚点必须"存在、非目录、普通文件、非零字节")。**未装/锚点没了的版本一律拒**,
    /// 不许写一个下次启动会自愈掉的指针来假装成功。
    pub fn set_active(&self, version: &str) -> Result<()> {
        let hit = self
            .installed_dirs()?
            .into_iter()
            .find(|(v, _)| v == version)
            .ok_or_else(|| Error::Tx(format!("未装版本 {version},不能设为使用版本")))?;
        if !has_anchor(&hit.1, &self.spec.layout.anchor) {
            return Err(Error::Tx(format!(
                "版本 {version} 目录里没有 {},拒绝设为使用版本",
                self.spec.layout.anchor
            )));
        }
        let marker = self.active_marker();
        std::fs::write(&marker, version.as_bytes()).map_err(|e| Error::Io {
            path: marker,
            source: e,
        })
    }

    /// 清指针(未装/切回"自动最新"时用)。文件不存在 = 已是干净态,返回 Ok。
    pub fn clear_active(&self) -> Result<()> {
        let marker = self.active_marker();
        match std::fs::remove_file(&marker) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Error::Io {
                path: marker,
                source: e,
            }),
        }
    }

    /// 当前生效版本号的**唯一判据**:active 指针有效则用它,否则取最新已装。
    /// 落位根为 None 时这里也必须是 None(不许报一个没落位的版本号)。
    pub fn current_version(&self) -> Result<Option<String>> {
        Ok(self.resolve_current()?.map(|(v, _)| v.to_string()))
    }

    /// active 优先解析:`Ok(None)` = 一个都没装(不是"读不到")。
    ///
    /// 顺序照 hanxi `airsnip/service.go:600-616 resolveActiveVersion` 的三档:
    /// ① active 已设定且 `ResolveExe` 成功 → 用它;
    /// ② active 已设定但版本被卸载/损坏 → **清空指针自愈**,回落到 ③
    ///    (原文「已设定的版本被卸载/损坏:清空自愈,回退最新已装」);
    /// ③ 无 active → 版本列表降序首位(= 本仓 [`Tree::installed_dirs`] 的首项)。
    /// ④ 一个都没装 → None(hanxi 那一档是错误串「尚未安装任何 AirSnip 版本,
    ///    请先在版本管理下载或导入」,引擎侧返 None,话术归调用方 —— 产品名不许进引擎)。
    fn resolve_current(&self) -> Result<Option<(String, PathBuf)>> {
        let dirs = self.installed_dirs()?;
        let fallback = || dirs.first().map(|(v, p)| (v.clone(), p.clone()));
        let Some(active) = self.read_active_raw() else {
            return Ok(fallback());
        };
        let hit = dirs
            .iter()
            .find(|(v, _)| v == &active)
            .filter(|(_, p)| has_anchor(p, &self.spec.layout.anchor));
        match hit {
            Some((v, p)) => Ok(Some((v.clone(), p.clone()))),
            None => {
                // ② 的自愈:指针指向的版本被卸载/锚点丢失,就地清掉,不留悬空状态
                let _ = self.clear_active();
                Ok(fallback())
            }
        }
    }

    /// 已安装版本目录(<id>/ 下条目;entry 前缀过滤进来了,如 openidea_)。
    pub fn installed_dirs(&self) -> Result<Vec<(String, PathBuf)>> {
        let dir = self.module_dir();
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return Ok(out);
        };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            if !name.starts_with(self.spec.layout.tree_prefix.as_str()) {
                continue;
            }
            // 尾段 = 版本(目录名 = tree_prefix + 版本;去前缀后再剥 '_' 防 "airsnip_0.14.0" 形)
            let rest = name
                .strip_prefix(self.spec.layout.tree_prefix.as_str())
                .unwrap_or(&name);
            let tail = rest.rsplit('_').next().unwrap_or(rest);
            // 真版本 **或** 导入兜底令牌(见 `is_imported_token`)都算"已装"。
            // 只认前者会造出谎报:导入在盘上成功、账本写了,版本表却看不见 ⇒
            // 界面无声 + `set_active` 回"未装版本"(ImportLocalChain 2026-12-06 实测到这条)。
            if crate::versioncmp::Version::parse(tail).is_some() || is_imported_token(tail) {
                out.push((tail.to_string(), p));
            }
        }
        out.sort_by(|a, b| {
            crate::versioncmp::Version::parse(&b.0).cmp(&crate::versioncmp::Version::parse(&a.0))
        });
        Ok(out)
    }

    /// 已安装版本账本,降序。
    pub fn list(&self) -> Result<Vec<Meta>> {
        let mut out = Vec::new();
        for (version, dir) in self.installed_dirs()? {
            let meta = self.dir_meta(&dir).unwrap_or_else(|_| Meta {
                module: self.spec.id.into(),
                version,
                origin: String::new(),
                installed_at: String::new(),
                exe: PathBuf::from(&self.spec.process.exe),
                digest: None,
                imported: false,
            });
            out.push(meta);
        }
        Ok(out)
    }

    fn dir_meta(&self, dir: &Path) -> Result<Meta> {
        bg_kernel::jsonstore::load_json(&dir.join("meta.json"))
            .map_err(|e| Error::Tx(e.to_string()))
    }

    /// 事务安装:archive(zip 文件路径)→ versions/<id>/<entry>_<ver>/。
    /// 返回落位根目录(内含 exe 的路径 = install_root.join(spec.process.exe))。
    ///
    /// `cancel`(D33):解包段全程 + 摘要后/提升前各一个检查点。命中即 [`Error::Cancelled`],
    /// 走**取消专用收摊**出口:staging 与半途 dest 双清、journal 销账 —— 主动取消不该像
    /// 崩溃那样留一笔未提交事务等下次启动 recover(那会污染 `shutdown.rs:14` 的
    /// 「无未提交事务则应无账本」判据),旧版本目录全程不动。
    /// `disk`(B8):解包段预检接缝,原样透传给 `unpack_zip`(展开体积在那里按
    /// zip 中央目录的声明值精确化,比下载段的倍率估计硬)。
    pub fn install(
        &self,
        archive: &Path,
        version: &str,
        digest: Option<&str>,
        cancel: &Cancel,
        disk: DiskBudget,
    ) -> Result<PathBuf> {
        // 开跑前查位:取消不该先白跑一遍摘要哈希(几 MB 的遍历,白等一趟)
        cancel.check()?;
        // 摘要闸先于一切落盘动作:坏包不配进事务(下载链已查过,这里兜住本地导入等旁路)
        if let Some(want) = digest {
            crate::fetch::verify_file_digest(archive, want)?;
        }
        let dest = self
            .module_dir()
            .join(installed_dir_name(self.spec, version));
        if dest.exists() {
            return Err(Error::Tx(format!("版本已存在: {}", dest.display())));
        }
        std::fs::create_dir_all(self.module_dir()).map_err(|e| Error::Io {
            path: self.module_dir(),
            source: e,
        })?;

        let staging = self.module_dir().join(format!(".staging_{version}"));
        let _ = std::fs::remove_dir_all(&staging);

        let op = Op::Unpacking {
            module: self.spec.id.into(),
            version: version.into(),
            staging: staging.clone(),
        };
        let mut journal = Journal::open(&self.root)?;
        journal.begin(&self.root, op.clone())?;

        let built = (|| -> Result<()> {
            match &self.spec.asset {
                // 两种 zip 形制走同一条解包路:差别只在**资产选择**那一环
                // (`AssetRule::pick` 的单遍/两遍),落位与解套完全同构 ⇒ 这里必须并档,
                // 漏一支就会出现"选得到、解不了"的第三种谎话。
                AssetRule::PortableZip { .. } | AssetRule::PortableZipBareName { .. } => {
                    unpack::unpack_zip(archive, &staging, cancel, disk)?;
                }
                AssetRule::Portable7z { .. } => return Err(Error::Tx("7z 链待波3".into())),
                AssetRule::PortableRar5 { .. } => {
                    return Err(Error::Tx("rar5 链待波3(S3 已过)".into()))
                }
                // MSIX 包渠道形态分叉(TASKS-NANAZIP §1):本 tree 的解包/锚点/落位
                // 对它全部无对应物——原包缓存 + 双层核验走 packagecache::PackageCache
                // (lease→commit→plan_install→deploy),系统部署走 bg-win32::apppackage,
                // 编排点在 bg-app 装配根。**绝不把 msixbundle 解进 versions/<module>/<ver>
                // 当便携跑**(DECISIONS.md:24 D5;本拒绝分支正是它的归属位)。
                AssetRule::Msix { .. } | AssetRule::MsixConstAsset { .. } => {
                    return Err(Error::Tx(
                        "MSIX 包渠道不走解包落位:请经 packagecache 缓存通道 + apppackage 部署"
                            .into(),
                    ))
                }
                _ => return Err(Error::Tx("非 zip 形态走方言安装器路径".into())),
            }
            // 锚点定位:可能有一层包装目录(解包出 dir/anchor 而非 anchor 直落)
            let root = locate_anchor(&staging, &self.spec.layout)?;
            // 多必含件自检(Layout.required)在**提升为正式落位名之前**跑:
            // 拒装即 staging 删除、dest 不出现,与 hanxi 的调用位置同序 ——
            // openidea/version/manager.go:257 在收割后、入账前 checkLayout,
            // flclash/version/manager.go:306「不符即判定安装无效,调用方丢弃 staging」。
            // 空清单(现有五份 spec 全为此档)在此零成本通过,行为不变。
            check_required(&root, &self.spec.layout)?;
            // 不可逆段前的最后一道位(hanxi unpack.go:293 同位):rename 之后中途撒手
            // 就不是"零残留"而是"半个正式版本"了,所以位亮必须在这里之前停住。
            cancel.check()?;
            // 根 = staging 本体或剥壳后的子目录,提升到正式落位名
            if root != staging {
                std::fs::rename(&root, &dest).map_err(|e| Error::Io {
                    path: dest.clone(),
                    source: e,
                })?;
                // staging 里剩余的外壳(空目录)不管,commit 后统一清
            } else {
                std::fs::rename(&staging, &dest).map_err(|e| Error::Io {
                    path: dest.clone(),
                    source: e,
                })?;
            }
            let meta = Meta {
                module: self.spec.id.into(),
                version: version.into(),
                origin: digest.unwrap_or_default().to_string(),
                installed_at: now_rfc3339(),
                exe: PathBuf::from(&self.spec.process.exe),
                digest: digest.map(str::to_string),
                imported: false,
            };
            bg_kernel::jsonstore::save_json(&dest.join("meta.json"), &meta)
                .map_err(|e| Error::Tx(e.to_string()))?;
            Ok(())
        })();

        // 无论成败:清 staging 残体;失败连同半途 dest 一起回滚
        let _ = std::fs::remove_dir_all(&staging);
        if let Err(e) = &built {
            let _ = std::fs::remove_dir_all(&dest);
            if matches!(e, Error::Cancelled) {
                // 销账失败不去顶掉取消本身的话术,只留痕:账本交给下次启动 recover
                if let Err(je) = journal.abort(&self.root, &op) {
                    tracing::warn!(%je, "取消销账失败:账本留待下次启动 recover");
                }
            }
        } else {
            journal.finish(&self.root, &op)?;
        }
        built?;
        Ok(dest)
    }

    /// 卸载:整目录删除 + 账记销(残留清理由方言钩子另论)。
    ///
    /// 若被删的正是「使用版本」,顺带清指针 —— hanxi 侧这里有个**不抄的坑**:
    /// `airsnip/service.go:287-305` 写成「`manager.Remove` **失败**才 SetActive("")
    /// 且无论如何 `return nil`」(删除失败被吞成成功)。百工按相反且正确的形状:
    /// 删除成功 + 指针指向它 → 清指针;删除失败 → 原样上抛 Err。
    pub fn uninstall(&self, version: &str) -> Result<()> {
        let (_v, dir) = self
            .installed_dirs()?
            .into_iter()
            .find(|(v, _)| v == version)
            .ok_or_else(|| Error::Tx(format!("未装版本 {version}")))?;
        std::fs::remove_dir_all(&dir).map_err(|e| Error::Io {
            path: dir,
            source: e,
        })?;
        if self.read_active_raw().as_deref() == Some(version) {
            let _ = self.clear_active();
        }
        Ok(())
    }

    /// 当前落位 exe 路径(「使用版本」的那个,判据见 [`Tree::resolve_current`])。
    pub fn current_exe(&self) -> Result<Option<PathBuf>> {
        Ok(self
            .current_exe_dir()?
            .map(|d| d.join(&self.spec.process.exe)))
    }

    /// 当前落位根(Guard::new 的 install_dir、体积统计与「打开安装目录」的目标)。
    ///
    /// 本轮起从"最新已装"改成"**active 优先、失效回落最新已装**"(TASKS-STORAGE §2 C 的
    /// `set_active` 要有消费点;判据形状照 hanxi `airsnip/service.go:600-616`
    /// resolveActiveVersion 的三档)。
    /// **行为对既有调用方零变化**:active 指针只由 [`Tree::set_active`] 写,
    /// 在此之前磁盘上不可能出现该文件,回落档与改造前逐字相同。
    pub fn current_exe_dir(&self) -> Result<Option<PathBuf>> {
        Ok(self.resolve_current()?.map(|(_, p)| p))
    }
}

/// 导入兜底令牌档:`imported-<sha256 前 12 hex>` 或 `imported-<YYYYMMDD-HHMMSS>`
/// (形制单源 = hanxi `importedDirRe = ^imported-(?:[0-9a-f]{12}|\d{8}-\d{6})$`)。
///
/// 它**不是**可比较的版本号(`Version::parse` 必返 `None`),但它是**已装事实**:
/// 导入链拿不到上游版本时用它落目录名与账本,若 `installed_dirs` 不认,
/// 就会出现"盘上有、账本有、界面没有"的静默谎报(与档案 #28"写了 ≠ 能用"同族)。
/// 手写匹配而非拉正则:全仓无 regex 依赖,这里不值得为 20 行加一个。
fn is_imported_token(tail: &str) -> bool {
    let Some(rest) = tail.strip_prefix("imported-") else {
        return false;
    };
    let b = rest.as_bytes();
    // 档一:12 位小写十六进制
    if b.len() == 12
        && b.iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
    {
        return true;
    }
    // 档二:8 位数字 + '-' + 6 位数字
    b.len() == 15
        && b[..8].iter().all(|c| c.is_ascii_digit())
        && b[8] == b'-'
        && b[9..].iter().all(|c| c.is_ascii_digit())
}

/// 版本目录名 = `layout.tree_prefix` + 版本原文。**这条命名规则的唯一出处就是这里**：
/// 读侧 [`Tree::installed_dirs`] 按同一规则去前缀反推版本，装配根的三条安装通路
/// (MSI / NSIS / 裸 EXE)也必须用它 —— 曾经抄过一份在 `bg-app::bootstrap`，那意味着
/// 改一处命名规则就会让「写进去的目录」和「读出来的账」两套真相并存(档案 #2 同族)。
pub fn installed_dir_name(spec: &Spec, version: &str) -> String {
    format!("{}{}", spec.layout.tree_prefix, version)
}

/// 锚点定位:staging 里找 layout.anchor(大小写不敏感);直落失败则进单层子目录找;
/// 再不行试 fallback。找到 → 返回"应提升为根"的目录。
///
/// **`layout.anchor_at_root` 为真时只认第一次命中**:包装目录收割与 fallback 全部失效,
/// 根上没有锚点就拒装(出处 hanxi flclash/version/manager.go:304-313 的 checkLayout:
/// 直接 stat `staging/FlClash.exe`,原文「不符即判定安装无效,调用方丢弃 staging」,
/// 从不回看子目录;判据形状"存在 + 非目录 + 普通文件 + 非空"由 [`check_required`] 承接)。
pub fn locate_anchor(staging: &Path, layout: &Layout) -> Result<PathBuf> {
    if has_anchor(staging, &layout.anchor) {
        return Ok(staging.to_path_buf());
    }
    if layout.anchor_at_root {
        // 硬约束档:exe 必须躺在落位根本体,不做任何剥壳尝试
        return Err(Error::AnchorMissing {
            anchor: layout.anchor.clone(),
            found: vec![],
        });
    }
    // 单层包装目录(如 Snipaste/ 或 airsnip_v1/):前缀过滤
    let rd = std::fs::read_dir(staging).map_err(|e| Error::Io {
        path: staging.to_path_buf(),
        source: e,
    })?;
    let mut candidates = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !layout.tree_prefix.is_empty()
            && !name
                .to_lowercase()
                .starts_with(&layout.tree_prefix.to_lowercase())
        {
            continue;
        }
        if has_anchor(&p, &layout.anchor) {
            candidates.push(p);
        }
    }
    if candidates.len() == 1 {
        return Ok(candidates.pop().unwrap());
    }
    if candidates.len() > 1 {
        return Err(Error::AnchorMissing {
            anchor: layout.anchor.clone(),
            found: candidates.iter().map(|c| c.display().to_string()).collect(),
        });
    }
    if let Some(fb) = &layout.fallback {
        if has_anchor(staging, fb) {
            return Ok(staging.to_path_buf());
        }
    }
    Err(Error::AnchorMissing {
        anchor: layout.anchor.clone(),
        found: vec![],
    })
}

fn has_anchor(dir: &Path, anchor: &str) -> bool {
    let want = anchor.to_lowercase();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.flatten()
        .any(|e| e.path().is_file() && e.file_name().to_string_lossy().to_lowercase() == want)
}

/// 多必含件自检:落位前逐项校验 [`Layout::required`](TASKS-PIIK.md §2 #8)。
/// 任一项不符即返错,调用方([`Tree::install`])按既有事务语义丢弃 staging、零落位。
///
/// **判据形状照抄 hanxi 的实证口径,不自创**:
/// - 声明为目录的条目(末段带 `/` 或 `\`,与 zip 中央目录的目录条目写法一致)必须
///   "存在且是目录" —— piik 的 `runtime/`(`piik/version/manager.go:474-476`
///   「runtime 目录不在场(兄弟路径解析依赖整目录结构)」,判据 `derr != nil || !d.IsDir()`);
/// - 其余条目必须"存在 + 非目录 + 普通文件 + **非空**" —— piik 的主 exe
///   (`manager.go:469-472`:`err != nil || fi.IsDir() || !fi.Mode().IsRegular() || fi.Size() == 0`)
///   与 `runtime/native/piik-capture.exe`、`runtime/tunnel/cloudflared.exe` 双 exe
///   (`manager.go:477-482` 同判据逐条;两条相对路径常量在 manager.go:67-68),
///   flclash 的单锚点同形(`flclash/version/manager.go:307-312`)。
///   零字节文件在 hanxi 侧就是"损坏的包",不是"可用的 exe"。
/// - 报错必须**点名缺哪条**:hanxi 三条拒装文案各自指名(`piik/version/manager.go:471、475、480`),
///   含糊的"布局无效"会让人对着完整目录猜半天。
///
/// **拒装面只四条硬条件,文档族只看不拒**(事故 #146,docs/refactor/TROUBLESHOOTING.md:1889-1905):
/// hanxi 曾把上游从未存在的 `NOTICES` 钉成拒装条件 → 远程下载与本地导入自始没装成过一个版本,
/// 而测试夹具照实现反推所以全绿。piik 后来把它降级成观察项
/// (`piik/version/manager.go:486-500` `observeDocEntries`:LICENSE(:41)/
/// THIRD-PARTY-NOTICES.txt(:42)/REVISION(:26)缺位**只记 Debug 日志、绝不返错**,
/// 原注「把它写成拒装条件已经造成过一次全版本装不上的事故(#146)」)。
/// 故本清单每一项**只信上游真实包中央目录实测**(docs/refactor/TASKS-PIIK.md §3 第 1 条:
/// HTTP Range 取中央目录、逐版核对,不许照实现反推夹具);
/// 空清单 = 只认 [`Layout::anchor`],与本函数引入前行为完全一致(现有五份 spec 全为空)。
pub fn check_required(root: &Path, layout: &Layout) -> Result<()> {
    for rel in &layout.required {
        let path = root.join(rel);
        // 目录条目判据(末段分隔符声明):存在即是目录,不判空
        let declared_dir = rel.ends_with('/') || rel.ends_with('\\');
        let meta = std::fs::metadata(&path).map_err(|_| {
            Error::Tx(format!(
                "布局自检失败:必含件缺位 {rel}(落位根 {})",
                root.display()
            ))
        })?;
        if declared_dir {
            if !meta.is_dir() {
                return Err(Error::Tx(format!(
                    "布局自检失败:{rel} 应为目录,实际不是(兄弟路径解析依赖整目录结构)"
                )));
            }
            continue;
        }
        if meta.is_dir() {
            return Err(Error::Tx(format!(
                "布局自检失败:{rel} 应为文件,实际是目录(要声明目录请写成 {rel}/)"
            )));
        }
        if meta.len() == 0 {
            // hanxi 同判据:size==0 即"缺少可用的 <exe>",零字节不是可用的载荷
            return Err(Error::Tx(format!(
                "布局自检失败:{rel} 是零字节文件(包已损坏)"
            )));
        }
    }
    Ok(())
}

fn now_rfc3339() -> String {
    // 零 chrono 依赖:UNIX ms → "2026-12-03T..Z"(民用算法;仅展示/排序用,非严格校时)
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let secs = (ms / 1000) as i64;
    let (y, mo, d) = civil_from_days(secs / 86400);
    let sod = secs.rem_euclid(86400);
    let (hh, mm, ss) = (sod / 3600, sod % 3600 / 60, sod % 60);
    format!("{y:04}-{mo:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Howard Hinnant civil_from_days(z → 年月日)。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{AssetRule, Layout, ProcessRule, Quirks, RadarPolicy, Source, UpdateRule};

    // 生产侧同款:LazyLock<Spec>(模块各自持有 static SPEC;这里两例)
    fn flat_spec() -> &'static Spec {
        static S: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
            id: "treetest",
            name_cn: "t",
            source: Source::None,
            asset: AssetRule::PortableZip {
                pattern: ".*".into(),
            },
            layout: Layout {
                anchor: "Snip.exe".into(),
                ..Default::default()
            },
            process: ProcessRule {
                exe: "Snip.exe".into(),
                ..Default::default()
            },
            update: UpdateRule {
                radar: RadarPolicy::StableOnly,
                strip_suffixes: vec![],
            },
            quirks: Quirks::default(),
            // 能力声明字段(actions/has_main_window/…/install_channel)与本测试无关,
            // 一律取默认值:默认 = 便携解包通道,与 tree.rs 测的解包落位语义同档
            ..Default::default()
        });
        &S
    }

    fn wrapped_spec() -> &'static Spec {
        static S: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
            id: "treetest2",
            name_cn: "t2",
            source: Source::None,
            asset: AssetRule::PortableZip {
                pattern: ".*".into(),
            },
            layout: Layout {
                tree_prefix: "Snipaste_".into(),
                anchor: "Snip.exe".into(),
                fallback: None,
                // 多必含件自检与剥壳测试无关(本测只验包装目录收割),取默认空清单
                required: Vec::new(),
                // 本测正是"根上没有、单层包装目录里有"的收割场景 ⇒ 必须允许剥壳;
                // anchor_at_root:true 会让 locate_anchor 只认根上那一次(本测就会失败)
                anchor_at_root: false,
            },
            process: ProcessRule {
                exe: "Snip.exe".into(),
                ..Default::default()
            },
            update: UpdateRule {
                radar: RadarPolicy::StableOnly,
                strip_suffixes: vec![],
            },
            quirks: Quirks::default(),
            // 同 flat_spec:能力声明字段取默认值(便携解包通道),与本测试的剥壳断言无关
            ..Default::default()
        });
        &S
    }

    fn zip_of(names: &[&str], out: &Path) {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            for n in names {
                w.start_file(*n, opts).unwrap();
                use std::io::Write;
                w.write_all(b"MZpayload").unwrap();
            }
            w.finish().unwrap();
        }
        std::fs::write(out, buf.into_inner()).unwrap();
    }

    #[test]
    fn install_flat_and_wrapped_both_land() {
        let root = std::env::temp_dir().join(format!("bgtree_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        // 平铺(airsnip 形):Snip.exe 直接在包根
        let flat = root.join("flat.zip");
        zip_of(&["Snip.exe", "README"], &flat);
        let t = Tree::open(root.join("v1"), flat_spec());
        let dest = t
            .install(&flat, "0.1.0", None, &Cancel::new(), DiskBudget::default())
            .unwrap();
        assert!(dest.join("Snip.exe").exists());
        assert!(dest.join("meta.json").exists());
        let metas = t.list().unwrap();
        assert_eq!(metas[0].version, "0.1.0");

        // 包装一层(Snipaste 形,目录前缀与 tree_prefix 匹配):Snipaste_1.2/Snip.exe
        let wrapped = root.join("wrapped.zip");
        zip_of(
            &["Snipaste_1.2/Snip.exe", "Snipaste_1.2/icon.png"],
            &wrapped,
        );
        let t2 = Tree::open(root.join("v2"), wrapped_spec());
        let dest2 = t2
            .install(
                &wrapped,
                "1.2.0",
                None,
                &Cancel::new(),
                DiskBudget::default(),
            )
            .unwrap();
        assert!(dest2.join("Snip.exe").exists(), "剥壳后锚点应直落根");

        // 重复安装拒绝(事务冲突)
        assert!(matches!(
            t.install(&flat, "0.1.0", None, &Cancel::new(), DiskBudget::default()),
            Err(Error::Tx(_))
        ));
        // 卸载
        t.uninstall("0.1.0").unwrap();
        assert!(t.list().unwrap().is_empty());

        // 锚点缺失:整包拒,零落位
        let junk = root.join("junk.zip");
        zip_of(&["nothing.bin"], &junk);
        assert!(t2
            .install(&junk, "9.9.9", None, &Cancel::new(), DiskBudget::default())
            .is_err());
        assert_eq!(t2.installed_dirs().unwrap().len(), 1, "失败安装不得留目录");
        assert_eq!(t2.list().unwrap()[0].version, "1.2.0", "旧版原封不动");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 钉死:**缓存通道目录 `packages/` 不得被当成已装版本**。
    /// packagecache 的真实布局是 `versions/<module>/packages/<ver>/`(+ meta.json,
    /// 见 `PackageCache::new` 的 root 拼法),比便携解包多一层;而
    /// [`Tree::installed_dirs`] 只枚举 `versions/<module>/` 的直接子项,两道闸叠着挡:
    /// 1. **前缀过滤** `name.starts_with(layout.tree_prefix)` —— 有前缀的模块
    ///    (Snipaste_ 形)连 `packages` 这个段都进不来;
    /// 2. **尾段 `Version::parse`** —— 前缀为空的模块(本测 flat_spec)靠这道挡掉
    ///    `packages`:`Version::parse("packages")` 是 None。
    ///
    /// ⚠ **缓存布局不得拍平到 `versions/<module>/<ver>`**:缓存版本号(真机 nanazip
    /// 是 `6.5.1800.0` 这类)本身就是合法版本形状,拍平后两闸全过,便携列表会凭空
    /// 多出一个「已装版本」——指向原包缓存目录,锚点/进程规则全无对应物。
    /// 末段的哨兵分支把这个风险钉成**事实断言**(拍平即串),所以布局不许改;
    /// 哪天真要拍平,必须同时给 installed_dirs 加显式排除,本测试随之改写。
    #[test]
    fn installed_dirs_skips_packagecache_channel() {
        let root = std::env::temp_dir().join(format!("bgtree_pc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let versions = root.join("v");
        let m = versions.join(flat_spec().id);
        // 缓存通道原样两层 + 一个真已装版本目录
        let cached = m.join("packages").join("6.5.1800.0");
        std::fs::create_dir_all(&cached).unwrap();
        std::fs::write(cached.join("meta.json"), b"{}").unwrap();
        std::fs::create_dir_all(m.join("3.1.1422.0")).unwrap();
        let t = Tree::open(versions.clone(), flat_spec());
        let got: Vec<String> = t
            .installed_dirs()
            .unwrap()
            .into_iter()
            .map(|(v, _)| v)
            .collect();
        assert_eq!(
            got,
            vec!["3.1.1422.0".to_string()],
            "缓存通道不得混进已装列表"
        );
        assert!(
            !got.iter().any(|v| v == "packages"),
            "缓存根段 packages 不是版本"
        );
        assert!(
            !got.iter().any(|v| v == "6.5.1800.0"),
            "缓存内层版本目录不是已装版本"
        );
        assert_eq!(
            t.list().unwrap().len(),
            1,
            "缓存目录不得产出 Meta(账本与目录枚举同口径)"
        );
        // 双闸之一(尾段 Version::parse)的反向证据:packages 过不了版本形状
        assert!(crate::versioncmp::Version::parse("packages").is_none());

        // 双闸之二(前缀过滤)的反向证据:有 tree_prefix 的模块在第一道就挡下
        let m2 = versions.join(wrapped_spec().id);
        std::fs::create_dir_all(m2.join("packages").join("6.5.1800.0")).unwrap();
        std::fs::create_dir_all(m2.join("Snipaste_2.10.0")).unwrap();
        let t2 = Tree::open(versions.clone(), wrapped_spec());
        let got2: Vec<String> = t2
            .installed_dirs()
            .unwrap()
            .into_iter()
            .map(|(v, _)| v)
            .collect();
        assert_eq!(
            got2,
            vec!["2.10.0".to_string()],
            "前缀闸必须先把 packages 挡在枚举外"
        );

        // 哨兵(为什么不许拍平):同一根上把缓存版本目录摆到一层,两闸全过,
        // 它就被当成已装版本——这条断言失效即说明另有显式排除闸,注释须同步改
        std::fs::create_dir_all(m.join("6.5.1800.1")).unwrap();
        let leaked: Vec<String> = t
            .installed_dirs()
            .unwrap()
            .into_iter()
            .map(|(v, _)| v)
            .collect();
        assert!(
            leaked.iter().any(|v| v == "6.5.1800.1"),
            "拍平一层仍不泄漏 ⇒ installed_dirs 已另有排除闸,本测试的前提需重写"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// **导入兜底令牌必须是"已装"**(2026-12-06,ImportLocalChain 撞出的静默谎报):
    /// 导入链拿不到上游版本时落 `imported-<sha256 前 12 hex>`;若 `installed_dirs` 只认
    /// `Version::parse`,就会造出"盘上有、账本有、版本表里没有"——界面无声、
    /// `set_active` 回"未装版本"。这条钉死三件事:令牌档进得了枚举、真版本仍排在它前面
    /// (回落档不会把哈希档冒充成"最新已装")、`list()` 与枚举同口径(账本读得到)。
    #[test]
    fn installed_dirs_admits_imported_token() {
        // 形状档:两档合法,其余一律不算令牌(不许放宽成"imported- 开头就收")
        assert!(is_imported_token("imported-ba7816bf8f01"));
        assert!(is_imported_token("imported-20261206-041500"));
        for bad in [
            "imported-BA7816BF8F01",   // 大写十六进制:hanxi 正则只要小写
            "imported-ba7816bf8f0",    // 少一位
            "imported-ba7816bf8f012",  // 多一位
            "imported-20261206041500", // 少了中间那个 '-'
            "imported-",               // 空尾
            "imported",                // 连前缀都不完整
            "1.2.3",                   // 真版本不是令牌
            "imported-zzzzzzzzzzzz",   // 非十六进制
        ] {
            assert!(!is_imported_token(bad), "{bad:?} 不该被认成导入令牌");
        }

        let root = std::env::temp_dir().join(format!("bgtree_imp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let versions = root.join("v");
        let m = versions.join(flat_spec().id);
        std::fs::create_dir_all(m.join("1.2.3")).unwrap();
        std::fs::create_dir_all(m.join("imported-ba7816bf8f01")).unwrap();
        std::fs::write(
            m.join("imported-ba7816bf8f01").join("meta.json"),
            br#"{"module":"treetest","version":"imported-ba7816bf8f01","origin":"imported","installed_at":"2026-12-06T04:15:00Z","exe":"app.exe","digest":null,"imported":true}"#,
        )
        .unwrap();
        // 噪声:非令牌形状的目录不许混进来(否则"imported-"闸变成"什么都收")
        std::fs::create_dir_all(m.join("imported-not-a-token")).unwrap();

        let t = Tree::open(versions.clone(), flat_spec());
        let got: Vec<String> = t
            .installed_dirs()
            .unwrap()
            .into_iter()
            .map(|(v, _)| v)
            .collect();
        assert!(
            got.contains(&"imported-ba7816bf8f01".to_string()),
            "导入令牌档必须算已装(实得 {got:?})"
        );
        assert!(
            !got.iter().any(|v| v == "imported-not-a-token"),
            "坏形状不许借这档混进枚举"
        );
        assert_eq!(
            got.first().map(|s| s.as_str()),
            Some("1.2.3"),
            "真版本排在令牌前:回落档不许把哈希令牌冒充最新已装"
        );
        assert_eq!(
            t.list().unwrap().len(),
            2,
            "账本读侧与目录枚举同口径(令牌档也要能出 Meta)"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn journal_cleared_after_commit() {
        let root = std::env::temp_dir().join(format!("bgtree_j_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let flat = root.join("f.zip");
        zip_of(&["Snip.exe"], &flat);
        let t = Tree::open(root.join("v"), flat_spec());
        t.install(&flat, "0.0.1", None, &Cancel::new(), DiskBudget::default())
            .unwrap();
        // 事务闭环:journal 应为空(文件可无,若有则 ops 必须清账)
        let j = Journal::open(&root.join("v")).unwrap();
        assert!(j.ops.is_empty(), "未消账: {:?}", j.ops);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn sha256_hex(path: &Path) -> String {
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut std::fs::File::open(path).unwrap(), &mut buf).unwrap();
        let mut h = <sha2::Sha256 as sha2::Digest>::new();
        sha2::Digest::update(&mut h, &buf);
        format!("{:x}", sha2::Digest::finalize(h))
    }

    /// 摘要闸:坏包(或被篡改的包)必须在动手前拒掉 —— 零落位、零残留、旧版不动。
    #[test]
    fn digest_gate_rejects_tampered_package_without_residue() {
        let root = std::env::temp_dir().join(format!("bgtree_d_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let good = root.join("good.zip");
        zip_of(&["Snip.exe"], &good);
        let t = Tree::open(root.join("v"), flat_spec());
        let want = sha256_hex(&good);
        let dest = t
            .install(
                &good,
                "1.0.0",
                Some(&want),
                &Cancel::new(),
                DiskBudget::default(),
            )
            .unwrap();
        assert_eq!(
            t.list().unwrap()[0].digest.as_deref(),
            Some(want.as_str()),
            "meta 必须记真查过的那个摘要"
        );

        // 同名不同物(篡改包):摘要不符 → 拒装
        let bad = root.join("bad.zip");
        zip_of(&["Snip.exe", "malware.dll"], &bad);
        let out = t.install(
            &bad,
            "2.0.0",
            Some(&want),
            &Cancel::new(),
            DiskBudget::default(),
        );
        assert!(
            matches!(out, Err(Error::DigestMismatch { .. })),
            "摘要闸失守: {out:?}"
        );
        assert!(dest.exists(), "旧版落位目录必须原封不动");
        assert_eq!(t.installed_dirs().unwrap().len(), 1, "拒装不得留目录");
        assert_eq!(t.list().unwrap()[0].version, "1.0.0");
        // 摘要闸在 begin 之前,故 journal 不该留账、staging 不该存在
        assert!(Journal::open(&root.join("v")).unwrap().ops.is_empty());
        assert!(!root
            .join("v")
            .join("treetest")
            .join(".staging_2.0.0")
            .exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 半包恢复:强杀留下的未消账 = 清 staging + 销账,已装版本不受影响。
    #[test]
    fn interrupted_transaction_is_recovered_at_boot() {
        let root = std::env::temp_dir().join(format!("bgtree_r_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let vroot = root.join("v");
        std::fs::create_dir_all(&vroot).unwrap();

        let good = root.join("g.zip");
        zip_of(&["Snip.exe"], &good);
        let t = Tree::open(vroot.clone(), flat_spec());
        t.install(&good, "1.0.0", None, &Cancel::new(), DiskBudget::default())
            .unwrap();

        // 伪造"解包到一半被强杀":staging 有残体 + journal 挂着未消账
        let staging = vroot.join("treetest").join(".staging_9.9.9");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("half.dll"), b"partial").unwrap();
        let mut j = Journal::open(&vroot).unwrap();
        j.begin(
            &vroot,
            Op::Unpacking {
                module: "treetest".into(),
                version: "9.9.9".into(),
                staging: staging.clone(),
            },
        )
        .unwrap();

        assert_eq!(Journal::recover(&vroot).unwrap(), 1, "应清掉一条半包");
        assert!(!staging.exists(), "半包残体必须删除");
        assert!(
            !vroot.join("journal.json").exists(),
            "recover 必须销账(账本文件清掉)"
        );
        assert_eq!(t.installed_dirs().unwrap().len(), 1, "恢复不得碰已装版本");
        assert_eq!(t.list().unwrap()[0].version, "1.0.0");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn civil_dates_sanity() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        // 锚点:1970..2025 = 56*365+14 = 20454 天 → 2026-01-01;12-03 = +336
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
        assert_eq!(civil_from_days(20_790), (2026, 12, 3));
    }

    /// `Layout.required` 的判据形状(缺位 / 零字节 / 目录当文件声明 三放不过,
    /// 齐全才通过)。**条目名取自 hanxi 实证常量**,不照实现反推(事故 #146):
    /// `piik-app.exe` = piik/version/manager.go:22,`runtime/native/piik-capture.exe`
    /// 与 `runtime/tunnel/cloudflared.exe` = manager.go:67-68,四条外一律不拒。
    #[test]
    fn check_required_pins_four_hard_conditions() {
        let dir = std::env::temp_dir().join(format!("bgtree_req_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("runtime/native")).unwrap();
        std::fs::create_dir_all(dir.join("runtime/tunnel")).unwrap();
        let four = Layout {
            anchor: "piik-app.exe".into(),
            required: vec![
                "piik-app.exe".into(),
                // 末段 `/` = 声明为目录(piik 的 runtime/ 判据是 IsDir,不判空)
                "runtime/".into(),
                "runtime/native/piik-capture.exe".into(),
                "runtime/tunnel/cloudflared.exe".into(),
            ],
            ..Default::default()
        };
        // ① 缺主 exe:必须点名缺哪条(hanxi 三条拒装文案各自指名,manager.go:471/475/480)
        let e = check_required(&dir, &four).unwrap_err();
        assert!(matches!(e, Error::Tx(_)), "拒装必须走事务错误档: {e:?}");
        assert!(e.to_string().contains("piik-app.exe"), "未点名缺哪条: {e}");

        std::fs::write(dir.join("piik-app.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("runtime/native/piik-capture.exe"), b"MZ").unwrap();
        std::fs::write(dir.join("runtime/tunnel/cloudflared.exe"), b"MZ").unwrap();
        // ② 四条齐 ⇒ 通过,**且全程没有 LICENSE/NOTICES/REVISION**
        //    ——文档族只看不拒的正面断言(hanxi 把文档名钉进拒装条件才造的 #146)
        assert!(!dir.join("LICENSE").exists() && !dir.join("REVISION").exists());
        check_required(&dir, &four).expect("文档族缺位不得拒装");

        // ③ 零字节 = 包损坏(hanxi 的 `Size()==0` 判据,piik manager.go:470、
        //    flclash manager.go:309),同样必须点名到条目
        std::fs::write(dir.join("runtime/tunnel/cloudflared.exe"), b"").unwrap();
        let e = check_required(&dir, &four).unwrap_err();
        assert!(
            e.to_string().contains("cloudflared.exe"),
            "未点名缺哪条: {e}"
        );
        std::fs::write(dir.join("runtime/tunnel/cloudflared.exe"), b"MZ").unwrap();
        check_required(&dir, &four).unwrap();

        // ④ 声明形态判据:文件写成目录条目(带尾斜杠)要拒,反之亦然
        let as_dir = Layout {
            required: vec!["piik-app.exe/".into()],
            ..four.clone()
        };
        assert!(
            check_required(&dir, &as_dir).is_err(),
            "exe 是文件,不该通过『必须是目录』的判据"
        );
        // 空清单(现有五份 spec 全为此档)= 零成本通过,与本函数引入前行为一致
        check_required(
            &dir,
            &Layout {
                required: Vec::new(),
                ..four.clone()
            },
        )
        .unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `anchor_at_root` 的硬约束:根上没有锚点时**不剥包装目录、也不走 fallback**。
    /// 实证 flclash `version/manager.go:304-313`:`checkLayout` 只 stat `staging/FlClash.exe`,
    /// 原文「不符即判定安装无效,调用方丢弃 staging」—— 从不回看子目录。
    /// 对照组是 airsnip/openidea 的"根或单层包装"两档(`airsnip/version/manager.go:382`)。
    #[test]
    fn anchor_at_root_refuses_wrapper_dir_and_fallback() {
        let base = std::env::temp_dir().join(format!("bgtree_anch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // 只有一层包装目录、根上没有 exe 的包(Snipaste 形)
        let wrapped = base.join("only_wrap");
        std::fs::create_dir_all(wrapped.join("Snipaste_1.2")).unwrap();
        std::fs::write(wrapped.join("Snipaste_1.2/Snip.exe"), b"MZ").unwrap();

        let soft = Layout {
            tree_prefix: "Snipaste_".into(),
            anchor: "Snip.exe".into(),
            fallback: None,
            anchor_at_root: false,
            required: Vec::new(),
        };
        assert_eq!(
            locate_anchor(&wrapped, &soft).unwrap(),
            wrapped.join("Snipaste_1.2"),
            "false 档:单层剥壳照旧(airsnip/openidea 的实证行为不得被本轮改动)"
        );
        // 同一条目只翻这一位 ⇒ 必须拒装 —— 两档的差别只在这里
        let hard = Layout {
            anchor_at_root: true,
            ..soft.clone()
        };
        assert!(
            matches!(
                locate_anchor(&wrapped, &hard),
                Err(Error::AnchorMissing { .. })
            ),
            "flclash 型硬约束:包装目录里有 exe 也不算命中"
        );
        // fallback 也不许当后门:根上没有、fallback 指向包装里那个文件时仍须拒
        let backdoor = Layout {
            fallback: Some("Snip.exe".into()),
            ..hard.clone()
        };
        assert!(
            locate_anchor(&wrapped, &backdoor).is_err(),
            "anchor_at_root 优先于 fallback,否则约束形同虚设"
        );
        // 根上命中 → 通过(fallback/required 都不参与)
        std::fs::write(wrapped.join("Snip.exe"), b"MZ").unwrap();
        assert_eq!(locate_anchor(&wrapped, &hard).unwrap(), wrapped);

        let _ = std::fs::remove_dir_all(&base);
    }

    /// 「使用版本」指针五档:默认回落 / 设定生效 / 未装拒设 / 失效自愈 / 卸载清账。
    /// 判据形状照 hanxi `airsnip/service.go:600-616`(active 优先 → 校验 → 清空自愈 → 最新已装)。
    #[test]
    fn active_pointer_lands_refuses_self_heals_and_clears() {
        let root = std::env::temp_dir().join(format!("bgtree_act_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let zip = root.join("flat.zip");
        zip_of(&["Snip.exe", "README"], &zip);
        let t = Tree::open(root.join("v"), flat_spec());
        let d1 = t
            .install(&zip, "0.1.0", None, &Cancel::new(), DiskBudget::default())
            .unwrap();
        let d2 = t
            .install(&zip, "0.2.0", None, &Cancel::new(), DiskBudget::default())
            .unwrap();

        // ① 没有指针 = 最新已装(与改造前逐字同行为,既有调用方零变化)
        assert_eq!(t.current_exe_dir().unwrap().as_deref(), Some(d2.as_path()));
        assert_eq!(t.current_version().unwrap().as_deref(), Some("0.2.0"));

        // ② 设定旧版为使用版本 → current 立刻改口(start/探活/体积统计的目标随之换)
        t.set_active("0.1.0").unwrap();
        assert_eq!(t.current_exe_dir().unwrap().as_deref(), Some(d1.as_path()));
        assert_eq!(t.current_version().unwrap().as_deref(), Some("0.1.0"));
        assert_eq!(
            t.current_exe().unwrap().as_deref(),
            Some(d1.join("Snip.exe").as_path())
        );

        // ③ 未装的版本拒设:不许写一个"下次启动自愈掉"的假指针(hanxi ResolveExe 同闸)
        assert!(matches!(t.set_active("9.9.9"), Err(Error::Tx(_))));

        // ④ 锚点被手删 → 指针失效:回落到最新已装,**就地清账**不留悬空态
        std::fs::remove_file(d1.join("Snip.exe")).unwrap();
        assert_eq!(t.current_exe_dir().unwrap().as_deref(), Some(d2.as_path()));
        assert!(
            t.read_active_raw().is_none(),
            "指向空气的指针必须被清掉,否则每次读都在重演同一个故障"
        );

        // ⑤ 卸载「使用版本」→ 指针同灭,不靠下一次读来擦
        t.set_active("0.2.0").unwrap();
        t.uninstall("0.2.0").unwrap();
        assert!(t.read_active_raw().is_none());
        assert_eq!(t.current_version().unwrap().as_deref(), Some("0.1.0"));

        // 一个都没装 → None(不许报版本号)
        t.uninstall("0.1.0").unwrap();
        assert!(t.current_exe_dir().unwrap().is_none());
        assert!(t.current_version().unwrap().is_none());

        let _ = std::fs::remove_dir_all(&root);
    }
}
