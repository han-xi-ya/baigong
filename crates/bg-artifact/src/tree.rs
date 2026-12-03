//! Tree:versions/<module>/<entry>_<ver>/ 事务目录。
//! 安装 = journal.begin → 解包到 staging → 锚点定位剥壳 → rename 落位 → 写 meta.json → journal.finish。
//! 任何一步失败:staging 删除、旧版本原封不动(崩溃由 journal.recover 兜底)。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::journal::{Journal, Op};
use crate::spec::{AssetRule, Layout, Spec};
use crate::unpack;
use crate::{Error, Result};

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

    fn module_dir(&self) -> PathBuf {
        self.root.join(self.spec.id)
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
            if crate::versioncmp::Version::parse(tail).is_some() {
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
    pub fn install(&self, archive: &Path, version: &str, digest: Option<&str>) -> Result<PathBuf> {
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

        let mut journal = Journal::open(&self.root)?;
        journal.begin(
            &self.root,
            Op::Unpacking {
                module: self.spec.id.into(),
                version: version.into(),
                staging: staging.clone(),
            },
        )?;

        let built = (|| -> Result<()> {
            match &self.spec.asset {
                AssetRule::PortableZip { .. } => {
                    unpack::unpack_zip(archive, &staging)?;
                }
                AssetRule::Portable7z { .. } => return Err(Error::Tx("7z 链待波3".into())),
                AssetRule::PortableRar5 { .. } => {
                    return Err(Error::Tx("rar5 链待波3(S3 已过)".into()))
                }
                _ => return Err(Error::Tx("非 zip 形态走方言安装器路径".into())),
            }
            // 锚点定位:可能有一层包装目录(解包出 dir/anchor 而非 anchor 直落)
            let root = locate_anchor(&staging, &self.spec.layout)?;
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
        if built.is_err() {
            let _ = std::fs::remove_dir_all(&dest);
        } else {
            journal.finish(
                &self.root,
                &Op::Unpacking {
                    module: self.spec.id.into(),
                    version: version.into(),
                    staging: staging.clone(),
                },
            )?;
        }
        built?;
        Ok(dest)
    }

    /// 卸载:整目录删除 + 账记销(残留清理由方言钩子另论)。
    pub fn uninstall(&self, version: &str) -> Result<()> {
        let (_v, dir) = self
            .installed_dirs()?
            .into_iter()
            .find(|(v, _)| v == version)
            .ok_or_else(|| Error::Tx(format!("未装版本 {version}")))?;
        std::fs::remove_dir_all(&dir).map_err(|e| Error::Io {
            path: dir,
            source: e,
        })
    }

    /// 当前落位 exe 路径(最新已装版本)。
    pub fn current_exe(&self) -> Result<Option<PathBuf>> {
        Ok(self
            .current_exe_dir()?
            .map(|d| d.join(&self.spec.process.exe)))
    }

    /// 最新已装版本的落位根(Guard::new 的 install_dir)。
    pub fn current_exe_dir(&self) -> Result<Option<PathBuf>> {
        Ok(self.installed_dirs()?.first().map(|(_, p)| p.clone()))
    }
}

fn installed_dir_name(spec: &Spec, version: &str) -> String {
    format!("{}{}", spec.layout.tree_prefix, version)
}

/// 锚点定位:staging 里找 layout.anchor(大小写不敏感);直落失败则进单层子目录找;
/// 再不行试 fallback。找到 → 返回"应提升为根"的目录。
pub fn locate_anchor(staging: &Path, layout: &Layout) -> Result<PathBuf> {
    if has_anchor(staging, &layout.anchor) {
        return Ok(staging.to_path_buf());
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
                tree_prefix: String::new(),
                anchor: "Snip.exe".into(),
                fallback: None,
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
        let dest = t.install(&flat, "0.1.0", None).unwrap();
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
        let dest2 = t2.install(&wrapped, "1.2.0", None).unwrap();
        assert!(dest2.join("Snip.exe").exists(), "剥壳后锚点应直落根");

        // 重复安装拒绝(事务冲突)
        assert!(matches!(t.install(&flat, "0.1.0", None), Err(Error::Tx(_))));
        // 卸载
        t.uninstall("0.1.0").unwrap();
        assert!(t.list().unwrap().is_empty());

        // 锚点缺失:整包拒,零落位
        let junk = root.join("junk.zip");
        zip_of(&["nothing.bin"], &junk);
        assert!(t2.install(&junk, "9.9.9", None).is_err());
        assert_eq!(t2.installed_dirs().unwrap().len(), 1, "失败安装不得留目录");
        assert_eq!(t2.list().unwrap()[0].version, "1.2.0", "旧版原封不动");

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
        t.install(&flat, "0.0.1", None).unwrap();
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
        let dest = t.install(&good, "1.0.0", Some(&want)).unwrap();
        assert_eq!(
            t.list().unwrap()[0].digest.as_deref(),
            Some(want.as_str()),
            "meta 必须记真查过的那个摘要"
        );

        // 同名不同物(篡改包):摘要不符 → 拒装
        let bad = root.join("bad.zip");
        zip_of(&["Snip.exe", "malware.dll"], &bad);
        let out = t.install(&bad, "2.0.0", Some(&want));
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
        t.install(&good, "1.0.0", None).unwrap();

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
}
