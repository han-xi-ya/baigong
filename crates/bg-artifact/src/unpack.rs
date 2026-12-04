//! 解包器族:Zip(ZipSlip 闸)· Rar5(S3 结论:rar-rs 0.17,接线待波 3)· Msi/MSIX/NSIS(方言)。
//! 一切解包必经本模块,tree.rs 只拿结果(纪律 2)。

use std::io::Read;
use std::path::{Component, Path};

use crate::packagecache;
use crate::spec::PackageIdentity;
use crate::{Error, Result};

/// 解包条数上限(半路炸弹防护;heukms 5 条、openidea 数百条,顶到 2 万即异常)。
const MAX_ENTRIES: usize = 20_000;

/// zip → dest_dir:逐条路径闸(绝对/盘符/`..` 越界即整包拒),deflate 解压。
/// 返回解出的相对路径清单(锚点定位用)。fixture 测试平移判据。
pub fn unpack_zip(zip: &Path, dest: &Path) -> Result<Vec<String>> {
    let file = std::fs::File::open(zip).map_err(|e| Error::Io {
        path: zip.to_path_buf(),
        source: e,
    })?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| Error::Tx(format!("zip 打开失败: {e}")))?;
    if archive.len() > MAX_ENTRIES {
        return Err(Error::Tx(format!("zip 条目异常多: {}", archive.len())));
    }
    let dest_canon = std::fs::create_dir_all(dest)
        .and_then(|()| dest.canonicalize())
        .map_err(|e| Error::Io {
            path: dest.to_path_buf(),
            source: e,
        })?;

    let mut out = Vec::new();
    for i in 0..archive.len() {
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
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut buf).map_err(|e| Error::Io {
                path: target.clone(),
                source: e,
            })?;
            std::fs::write(&target, buf).map_err(|e| Error::Io {
                path: target.clone(),
                source: e,
            })?;
        }
        out.push(rel.to_string_lossy().replace('\\', "/"));
    }
    Ok(out)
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
        let list = unpack_zip(&good, &dir.join("out")).unwrap();
        assert!(list.contains(&"a.txt".to_string()));
        assert!(dir.join("out/sub/b.exe").exists());

        // 毒包:.. 越界 → 拒
        let evil = dir.join("evil.zip");
        std::fs::write(&evil, zip_bytes(&["ok.txt", "../escape.txt"])).unwrap();
        let out2 = dir.join("out2");
        let e = unpack_zip(&evil, &out2).unwrap_err();
        assert!(matches!(e, Error::ZipSlip { .. }), "未触发 ZipSlip: {e}");
        assert!(!dir.join("escape.txt").exists(), "越界条目不得落盘");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
