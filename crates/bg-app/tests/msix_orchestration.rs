//! 包渠道(MSIX)**写面编排**的离线闸(TASKS-NANAZIP §8.2 第 4 项;D36 装卸半步)。
//!
//! **零 PowerShell、零网络、零真装卸**:整条写事务经注入的假 `PackageOps`
//! (`bg_app::pkgchan::PackageOps`)。为什么接缝长在"整条写事务"而不是只假一个 `Deployer`:
//! 这一串判据里最贵的几条都是**"这次到底改成了什么"**——
//! - 装失败要说「已缓存但未部署」,不许说成已装,也不许说成什么都没发生;
//! - 引擎回报成功,但注册轴没有 = 仍然不是已装(**缓存 ≠ 已装**);
//! - 卸只回收注册,**缓存一位不动**,回执点名缓存路径;
//! - 删缓存与卸载是两个动作,**谁也不许代做**;
//! - `SignatureKind` 是渠道唯一真判据(2026-12-06 真机取证:直装=Developer、商店=Store),
//!   **非 Developer 一律拒动**。
//!
//! 这些事实只能来自"系统说了什么",真机装卸是红线,所以必须能喂假数据(档案 #32)。
//!
//! 断言优先打**调用账**(`ops.calls()`):红线的主形是"某条命令一次都不许发出去"。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bg_artifact::spec::{PackageIdentity, Spec};
use bg_artifact::Cancel;
use bg_rpc::Reply;
use bg_win32::apppackage::{Package, UninstallOutcome};

use bg_app::pkgchan::{
    self, ChannelIntent, DirReveal, PackageOps, PackageWrite, Preflight, WriteKind,
};

const NAME: &str = "40174MouriNaruto.NanaZip";
const FAMILY: &str = "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc";
const PUBLISHER: &str = "CN=E310A153-74A9-4D81-800B-857A8D58408A";
const VER: &str = "6.5.1800.0";
const SHA: &str = "0c2648eb000000000000000000000000000000000000000000000000000593012";

fn nanazip() -> &'static Spec {
    bg_modules::nanazip::spec()
}

/// 一条在册快照(渠道档由 `signature_kind` 决定,2026-12-06 实测取值谱)。
fn registered(version: &str, signature_kind: &str) -> Package {
    Package {
        name: NAME.into(),
        family: FAMILY.into(),
        publisher: PUBLISHER.into(),
        version: version.into(),
        package_full_name: format!("{NAME}_{version}_x64__gnj4mf6z9tkrc"),
        architecture: "X64".into(),
        status: "Ok".into(),
        signature_kind: signature_kind.into(),
        ..Default::default()
    }
}

/// 用例剧本:每一步的成功/失败,以及在册快照的**逐次**答案。
struct Script {
    /// 依次返回;用尽后重复最后一条;空表 = 恒 `Ok(None)`(系统里没注册)
    snapshots: Vec<Result<Option<Package>, String>>,
    cache: Result<(), String>,
    deploy: Result<(), String>,
    unregister: Result<UninstallOutcome, String>,
    remove: Result<bool, String>,
    begin: Result<(), String>,
    root: PathBuf,
    /// 在 `cache_bundle` 返回后置位:模拟"包已收进缓存,机主才按下取消"
    cancel_after_cache: Option<Cancel>,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            snapshots: Vec::new(),
            cache: Ok(()),
            deploy: Ok(()),
            unregister: Ok(UninstallOutcome::Removed),
            remove: Ok(true),
            begin: Ok(()),
            root: PathBuf::from(r"C:\testroot\versions\nanazip\packages"),
            cancel_after_cache: None,
        }
    }
}

struct Inner {
    script: Mutex<Script>,
    calls: Mutex<Vec<String>>,
    seq: AtomicUsize,
}

/// 假写面:每次调用记一笔账,便于断言"没发生的事"。
struct FakeOps {
    inner: Arc<Inner>,
}

impl FakeOps {
    fn new(script: Script) -> Arc<Self> {
        Arc::new(Self {
            inner: Arc::new(Inner {
                script: Mutex::new(script),
                calls: Mutex::new(Vec::new()),
                seq: AtomicUsize::new(0),
            }),
        })
    }
    fn calls(&self) -> Vec<String> {
        self.inner.calls.lock().unwrap().clone()
    }
    fn note(&self, call: &str) {
        self.inner.calls.lock().unwrap().push(call.to_string());
    }
}

/// 断言"这条命令一次都没发出去"(红线的机械形)。
fn assert_never(ops: &FakeOps, needle: &str) {
    let calls = ops.calls();
    assert!(
        !calls.iter().any(|c| c.starts_with(needle)),
        "不该发生的调用出现了:{needle} —— 全账 {calls:?}"
    );
}

fn assert_called(ops: &FakeOps, needle: &str) {
    let calls = ops.calls();
    assert!(
        calls.iter().any(|c| c.starts_with(needle)),
        "缺少应有的调用:{needle} —— 全账 {calls:?}"
    );
}

impl PackageOps for FakeOps {
    fn cache_root(&self) -> Result<PathBuf, String> {
        Ok(self.inner.script.lock().unwrap().root.clone())
    }

    fn snapshot(&self) -> Result<Option<Package>, String> {
        self.note("snapshot");
        let script = self.inner.script.lock().unwrap();
        if script.snapshots.is_empty() {
            return Ok(None);
        }
        let i = self
            .inner
            .seq
            .fetch_add(1, Ordering::SeqCst)
            .min(script.snapshots.len().saturating_sub(1));
        script.snapshots[i].clone()
    }

    fn remove_cached(&self, version: &str) -> Result<bool, String> {
        self.note(&format!("remove_cached:{version}"));
        self.inner.script.lock().unwrap().remove.clone()
    }

    fn begin(&self, kind: WriteKind) -> Result<Box<dyn PackageWrite>, String> {
        self.note(match kind {
            WriteKind::Install => "begin:install",
            WriteKind::Uninstall => "begin:uninstall",
        });
        self.inner.script.lock().unwrap().begin.clone()?;
        Ok(Box::new(FakeWrite {
            inner: self.inner.clone(),
        }))
    }
}

struct FakeWrite {
    inner: Arc<Inner>,
}

impl FakeWrite {
    fn note(&self, call: &str) {
        self.inner.calls.lock().unwrap().push(call.to_string());
    }
}

impl PackageWrite for FakeWrite {
    fn cache_bundle(
        &mut self,
        source: &Path,
        version: &str,
        size: u64,
        sha256: &str,
    ) -> Result<(), String> {
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.note(&format!(
            "cache_bundle:{version}:name={name}:size={size}:sha={sha256}"
        ));
        let out = self.inner.script.lock().unwrap().cache.clone();
        if out.is_ok() {
            if let Some(cancel) = &self.inner.script.lock().unwrap().cancel_after_cache {
                cancel.cancel();
            }
        }
        out
    }

    fn deploy(&mut self, version: &str, allow_downgrade: bool) -> Result<(), String> {
        self.note(&format!("deploy:{version}:allow={allow_downgrade}"));
        self.inner.script.lock().unwrap().deploy.clone()
    }

    fn unregister(&mut self, package_full_name: &str) -> Result<UninstallOutcome, String> {
        self.note(&format!("unregister:{package_full_name}"));
        self.inner.script.lock().unwrap().unregister.clone()
    }
}

/// 编排段的统一入口:落盘名必须就是上游精确资产名(引擎的精确名闸读它)。
fn install(ops: &dyn PackageOps, version: &str, cancel: &Cancel) -> Reply {
    let source = PathBuf::from(format!(
        "C:\\testroot\\.downloads\\nanazip\\NanaZip_{version}.msixbundle"
    ));
    pkgchan::install_from_bundle(nanazip(), ops, version, &source, 11_904_122, SHA, cancel)
}

fn fresh_cancel() -> Cancel {
    Cancel::new()
}

// ── 1. 装:三条"不许报已装"的档 ────────────────────────────────────────────

/// **部署失败要说「已缓存但未部署」**:包已经收进可信缓存,注册轴什么都没改。
/// 既不许报成"已装"(没装),也不许报成"失败=什么都没动"(缓存里确有一块字节)。
#[test]
fn deploy_failure_reports_cached_but_not_installed() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(None)],
        deploy: Err("Add-AppxPackage 失败:依赖或兼容性检查失败(0x80073CF3)".into()),
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(reply.is_err(), "{:?}", reply.0);
    let v = &reply.0;
    assert_eq!(v["stage"], "deploy", "{:?}", v);
    assert_eq!(v["deployed"], false);
    assert_eq!(v["cached"], true, "包在缓存里,这一档要说真话");
    assert_eq!(v["install_state"], "cached");
    let msg = v["error"].as_str().unwrap();
    assert!(msg.contains("已缓存但未部署"), "{msg}");
    assert!(msg.contains("缓存保留"), "{msg}");
    assert!(
        v.get("installed").is_none(),
        "失败档不许带 installed 键:{v:?}"
    );
    assert_never(&ops, "unregister");
    // 提交进缓存的是**原样**的上游包:精确资产名 + 声明字节 + 声明摘要(引擎再核)
    assert_called(
        &ops,
        &format!("cache_bundle:{VER}:name=NanaZip_{VER}.msixbundle"),
    );
    assert!(
        ops.calls()
            .iter()
            .any(|c| c.contains(&format!("size=11904122:sha={SHA}"))),
        "{:?}",
        ops.calls()
    );
}

/// **引擎回报成功 ≠ 已装**:部署调用跑完了,装后回查注册轴却说没这个包 ⇒
/// 只能按失败收敛。这是「缓存态冒充安装态」那条在册反例的正面闸。
#[test]
fn engine_success_without_registration_is_not_installed() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(None)],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(reply.is_err(), "没人注册就不算装上:{:?}", reply.0);
    assert_eq!(reply.0["stage"], "verify");
    assert_eq!(reply.0["install_state"], "not-installed");
    assert_eq!(reply.0["cached"], true, "缓存里那份是事实,不许抹掉");
    assert_eq!(reply.0["deployed"], false);
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("不算安装成功"), "{msg}");
    assert!(msg.contains("缓存"), "{msg}");
}

/// **装后回查版本不等 ⇒ 报失败,不报成功**。期望 6.5.1800.0,回查却是商店升上来的
/// 7.0.1882.0:已装位要如实指到那一版(`registered-other` + `registered_version`),
/// 既不冒领"我装上了",也不谎报"没装上任何东西"。
#[test]
fn readback_version_mismatch_reports_failure_not_success() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(Some(registered("7.0.1882.0", "Developer")))],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["stage"], "verify");
    assert_eq!(reply.0["install_state"], "registered-other");
    assert_eq!(reply.0["registered_version"], "7.0.1882.0");
    assert_eq!(reply.0["deployed"], false);
    assert_eq!(reply.0["cached"], true);
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("不报已装"), "{msg}");
    assert!(msg.contains(VER) && msg.contains("7.0.1882.0"), "{msg}");
}

/// **回查失败 = 未知,不是没装**:部署跑完但查询本身报错时,已装位必须是
/// `unconfirmed`(泵据此不能把 `installed` 写 false)。
#[test]
fn readback_query_failure_is_unconfirmed_not_absent() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Err("包注册查询超时(20s)".into())],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "verify");
    assert_eq!(reply.0["install_state"], "unconfirmed");
    assert_eq!(reply.0["cached"], true);
    assert!(
        reply.0["error"].as_str().unwrap().contains("无法确认"),
        "不知道就要说不确定:{}",
        reply.0["error"]
    );
}

/// 取消位落在**缓存提交之后、部署之前**:这一档必须承认包已经进了缓存,
/// 而不是"取消 = 什么都没发生"(那种话术会让下一次重装白等一趟下载)。
#[test]
fn cancel_after_cache_still_says_the_bundle_is_cached() {
    let cancel = fresh_cancel();
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None)],
        cancel_after_cache: Some(cancel.clone()),
        ..Default::default()
    });
    let reply = install(&*ops, VER, &cancel);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "cancel");
    assert_eq!(reply.0["cached"], true);
    assert_eq!(reply.0["install_state"], "cached");
    assert_never(&ops, &format!("deploy:{VER}"));
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("已缓存但未部署"), "{msg}");
}

/// 降级要显式意志:命令面没有 `allow_downgrade` 这一位,所以在受理闸就拒,
/// **一次系统调用都不发**(不许"先下来再说")。
#[test]
fn downgrade_target_is_refused_before_any_write() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered("7.0.1882.0", "Developer")))],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "downgrade");
    assert_never(&ops, "cache_bundle");
    assert_never(&ops, "deploy");
    assert_never(&ops, "begin");
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("降级") && msg.contains("7.0.1882.0"), "{msg}");
}

/// 目标版本已在册:**不必下载也不必部署**,但"已装"这句要成立(注册轴的事实),
/// 且 `deployed=false` 说清这次没动系统。缓存位给 null —— 这次没提交过,不猜。
#[test]
fn already_registered_version_short_circuits_without_deploy() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered(VER, "Developer")))],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["deployed"], false);
    assert_eq!(reply.0["install_state"], "installed");
    assert_eq!(
        reply.0["cached"],
        serde_json::Value::Null,
        "没提交就别报缓存位"
    );
    assert_eq!(
        reply.0["package_full_name"],
        format!("{NAME}_{VER}_x64__gnj4mf6z9tkrc")
    );
    assert_never(&ops, "cache_bundle");
    assert_never(&ops, "deploy");
}

/// 受理闸单独钉一次:已在册 → `Preflight::Already`(装配根据此跳过下载)。
#[test]
fn preflight_hands_back_the_registered_package() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered(VER, "Developer")))],
        ..Default::default()
    });
    let gate = pkgchan::preflight_install(nanazip(), &*ops, VER).expect("已在册不该是拒");
    match gate {
        Preflight::Already {
            version,
            package_full_name,
        } => {
            assert_eq!(version, VER);
            assert_eq!(
                package_full_name,
                format!("{NAME}_{VER}_x64__gnj4mf6z9tkrc")
            );
        }
        Preflight::Proceed => panic!("同版本在册不该 Proceed(会白下一趟包)"),
    }
}

// ── 2. 安全闸:SignatureKind(最重要的一条) ───────────────────────────────

/// **商店版一律不代卸**:`SignatureKind=Store` 即拒,话术点名"商店版 / 走微软商店",
/// 并且 `Remove-AppxPackage` 一次都不许发出去(机主日用的那份就是这一档)。
#[test]
fn store_signed_package_is_never_uninstalled() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered("7.0.1882.0", "Store")))],
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*ops, "7.0.1882.0");
    assert!(reply.is_err(), "商店版必须拒手:{:?}", reply.0);
    assert_eq!(reply.0["stage"], "channel");
    assert_eq!(reply.0["registration"], "untouched");
    assert_eq!(reply.0["cache_kept"], true, "拒手时缓存一位未动");
    assert_never(&ops, "unregister");
    assert_never(&ops, "begin");
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("商店版"), "{msg}");
    assert!(msg.contains("不代卸商店版"), "{msg}");
    assert!(msg.contains("微软商店"), "{msg}");
    assert!(
        msg.contains("SignatureKind=Store"),
        "要给出可核对的判据:{msg}"
    );
}

/// **商店版也不许被覆写**:装的动作会顶上在册那一份,同一条红线。
#[test]
fn store_signed_package_is_never_overwritten() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered("7.0.1882.0", "Store")))],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "channel");
    assert_never(&ops, "cache_bundle");
    assert_never(&ops, "deploy");
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("商店版") && msg.contains("微软商店"), "{msg}");
    assert!(msg.contains("不覆写"), "{msg}");
}

/// 渠道判据是**白名单**:除 `Developer` 外一律拒(含 `Pseudo`/`Microsoft`/空/纯空白)。
/// 空值不许当"不是商店版"放行 —— 拿不到判据就是不知道。
#[test]
fn only_developer_signature_is_allowed_to_uninstall() {
    for kind in ["", "   ", "Pseudo", "Microsoft", "store", "STORE-lite"] {
        let ops = FakeOps::new(Script {
            snapshots: vec![Ok(Some(registered(VER, kind)))],
            ..Default::default()
        });
        let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
        assert!(reply.is_err(), "{kind:?} 不该放行:{:?}", reply.0);
        assert_eq!(reply.0["stage"], "channel", "{kind:?}");
        assert_never(&ops, "unregister");
        let msg = reply.0["error"].as_str().unwrap();
        // "store" / "STORE-lite" 撞的是商店版那一句,其余撞"渠道未知"
        assert!(
            msg.contains("商店版") || msg.contains("渠道未知"),
            "{kind:?} → {msg}"
        );
    }
    // 大小写不敏感:实机回报 `Developer`,别家写法 `developer` 同义
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered(VER, "Developer"))), Ok(None)],
        ..Default::default()
    });
    assert!(
        pkgchan::guard_channel(&registered(VER, "developer"), ChannelIntent::Unregister).is_ok()
    );
    assert!(!pkgchan::uninstall(nanazip(), &*ops, VER).is_err());
}

/// **查询失败不是"没装"**:读不到在册状态时,既不能报"已卸",也不能报"没装",
/// 只能报 `unconfirmed` 并拒手(商店版误卸不可回滚)。
#[test]
fn snapshot_query_failure_refuses_uninstall() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Err("包注册查询失败:powershell 未回报".into())],
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "query");
    assert_eq!(reply.0["registration"], "unconfirmed");
    assert_never(&ops, "unregister");
    assert_never(&ops, "begin");
}

// ── 3. 卸:只回收注册,缓存保留 ────────────────────────────────────────────

/// **卸载不动缓存,且回执点名缓存路径**(hanxi `service.go:348` 同口径)。
/// `remove_cached` 一次都不许发 —— 两个动作,不许互相代做。
#[test]
fn uninstall_removes_registration_and_keeps_cache_at_named_path() {
    let ops = FakeOps::new(Script {
        snapshots: vec![
            Ok(Some(registered(VER, "Developer"))),
            Ok(None), // 卸后回查:注册已回收
        ],
        root: PathBuf::from(r"C:\machine\versions\nanazip\packages"),
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["uninstalled"], VER);
    assert_eq!(reply.0["registration"], "removed");
    assert_eq!(reply.0["cache_kept"], true);
    assert_eq!(
        reply.0["cache_root"], r"C:\machine\versions\nanazip\packages",
        "回执要点名缓存根"
    );
    assert_never(&ops, "remove_cached");
    assert_called(&ops, &format!("unregister:{NAME}_{VER}_x64__gnj4mf6z9tkrc"));
    let msg = reply.0["message"].as_str().unwrap();
    assert!(msg.contains("安装包缓存仍保留在"), "{msg}");
    assert!(
        msg.contains(r"C:\machine\versions\nanazip\packages"),
        "{msg}"
    );
    assert!(msg.contains("删缓存"), "要点名那是另一个动作:{msg}");
    // 幂等档(本来就没装)也照实说,并仍带缓存路径
    let idle = FakeOps::new(Script {
        snapshots: vec![Ok(None)],
        root: PathBuf::from(r"C:\machine\versions\nanazip\packages"),
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*idle, VER);
    assert!(reply.is_err(), "什么都没卸就不许报成功:{:?}", reply.0);
    assert_eq!(reply.0["stage"], "not-registered");
    assert_eq!(reply.0["registration"], "already-absent");
    assert_never(&idle, "unregister");
    let msg = reply.0["error"].as_str().unwrap();
    assert!(
        msg.contains("本来就没有注册") && msg.contains("缓存未动"),
        "{msg}"
    );
}

/// **回查仍在册 = 卸载没成**:命令返回 Removed 但注册轴读得到包 ⇒ 按失败收敛,
/// 且仍要说清缓存未动(不许"反正缓存删了"式糊过去)。
#[test]
fn uninstall_that_leaves_package_registered_is_failure() {
    let pkg = registered(VER, "Developer");
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(pkg.clone())), Ok(Some(pkg))],
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
    assert!(reply.is_err(), "包还在册就不算卸掉:{:?}", reply.0);
    assert_eq!(reply.0["stage"], "verify");
    assert_eq!(reply.0["registration"], "untouched");
    assert_eq!(reply.0["cache_kept"], true);
    assert!(reply.0["error"].as_str().unwrap().contains("仍在册"));
}

/// 指定版本与在册不符 → 拒(不代卸"另一个版本"),注销命令一次不发。
#[test]
fn uninstall_refuses_a_version_that_is_not_the_registered_one() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered("7.0.1882.0", "Developer")))],
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "version");
    assert_never(&ops, "unregister");
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains(VER) && msg.contains("7.0.1882.0"), "{msg}");
}

/// 租约冲突(另有包操作在途)是**独立一档**,不许与"注销失败"共用一句。
#[test]
fn busy_lease_is_its_own_stage() {
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(registered(VER, "Developer")))],
        begin: Err("包操作在途(单槽互斥):正在执行 install".into()),
        ..Default::default()
    });
    let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "lease");
    assert_never(&ops, "unregister");
    assert!(reply.0["error"].as_str().unwrap().contains("在途"));
}

// ── 4. 删缓存:第四个动词,与卸载互不代做 ──────────────────────────────────

/// **删缓存只删盘**:整目录移除,`Remove-AppxPackage` 一次都不发,
/// 回执明说"包注册未受任何影响"。
#[test]
fn remove_cache_never_touches_registration() {
    let ops = FakeOps::new(Script {
        root: PathBuf::from(r"C:\machine\versions\nanazip\packages"),
        ..Default::default()
    });
    let reply = pkgchan::remove_cache(nanazip(), &*ops, VER);
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["cache_removed"], true);
    assert_eq!(reply.0["already_absent"], false);
    assert_eq!(reply.0["registration"], "untouched");
    assert_eq!(
        reply.0["cache_root"],
        r"C:\machine\versions\nanazip\packages"
    );
    assert_called(&ops, &format!("remove_cached:{VER}"));
    assert_never(&ops, "unregister");
    assert_never(&ops, "begin");
    let msg = reply.0["message"].as_str().unwrap();
    assert!(msg.contains("未受任何影响"), "{msg}");
    assert!(msg.contains("卸载是另一个动作"), "{msg}");
}

/// **没有宾语就不删**:空串与不合形版本一律拒,且不发出任何删除调用。
/// (与泵侧「空 `arg` 不投 `RemoveCache`」同一条纪律 —— 删全部 = 猜宾语)
#[test]
fn remove_cache_requires_a_well_shaped_version() {
    for bad in ["", "   ", "1.2.3", "6.5.1800.0/../evil", "..\\..\\x"] {
        let ops = FakeOps::new(Script {
            remove: Ok(true),
            ..Default::default()
        });
        let reply = pkgchan::remove_cache(nanazip(), &*ops, bad);
        assert!(reply.is_err(), "{bad:?} 不该被接受");
        assert_never(&ops, "remove_cached");
        assert_never(&ops, "unregister");
        let stage = reply.0["stage"].as_str().unwrap();
        assert!(
            stage == "version" || stage == "version-shape",
            "{bad:?} → {stage}"
        );
    }
}

/// 缓存里本来就没有那一份 ⇒ 幂等档:算成功,但**明说什么都没删**。
#[test]
fn remove_cache_of_absent_version_admits_nothing_was_deleted() {
    let ops = FakeOps::new(Script {
        remove: Ok(false),
        ..Default::default()
    });
    let reply = pkgchan::remove_cache(nanazip(), &*ops, VER);
    assert!(!reply.is_err());
    assert_eq!(reply.0["cache_removed"], false);
    assert_eq!(reply.0["already_absent"], true);
    assert!(reply.0["message"].as_str().unwrap().contains("本来就没有"));
}

/// 删缓存失败(占用/权限)也要照实报,并仍说"注册未受影响"。
#[test]
fn remove_cache_failure_keeps_its_own_stage() {
    let ops = FakeOps::new(Script {
        remove: Err("io 拒绝访问".into()),
        ..Default::default()
    });
    let reply = pkgchan::remove_cache(nanazip(), &*ops, VER);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "cache");
    assert_eq!(reply.0["cache_removed"], false);
    assert_eq!(reply.0["registration"], "untouched");
}

// ── 5. 注入面:身份串 / AUMID / 在册全名 ───────────────────────────────────

fn ident(name: &str, family: &str, publisher: &str, app_id: &str) -> PackageIdentity {
    PackageIdentity {
        package_name: name.into(),
        package_family: family.into(),
        publisher: publisher.into(),
        main_app_id: app_id.into(),
    }
}

/// **AUMID / 包名注入面**:带引号、空白、路径分隔、AUMID 分隔符的身份串必须在
/// 装配根就被拒 —— 它们会被拼进 PowerShell 参数与 `shell:AppsFolder\...`。
/// 生产 spec 常量必须过闸(否则这条链今天就该整条哑掉)。
#[test]
fn hostile_identity_strings_are_refused() {
    assert!(
        pkgchan::guard_identity(&ident(NAME, FAMILY, PUBLISHER, "NanaZip.Modern")).is_ok(),
        "spec 常量本身必须过闸"
    );
    for bad in [
        ident(
            &format!("{NAME}\"; Get-AppxPackage"),
            FAMILY,
            PUBLISHER,
            "NanaZip.Modern",
        ),
        ident(
            NAME,
            "40174MouriNaruto.NanaZip _gnj4mf6z9tkrc",
            PUBLISHER,
            "NanaZip.Modern",
        ),
        ident(
            NAME,
            FAMILY,
            "CN=E310A153-74A9\\..\\Windows",
            "NanaZip.Modern",
        ),
        ident(NAME, FAMILY, PUBLISHER, "NanaZip/Modern"),
        ident(NAME, FAMILY, PUBLISHER, "NanaZip\\Modern"),
        ident(
            NAME,
            &format!("{FAMILY}!second"),
            PUBLISHER,
            "NanaZip.Modern",
        ),
        ident("", FAMILY, PUBLISHER, "NanaZip.Modern"),
        ident(NAME, FAMILY, "CN=x`whoami`", "NanaZip.Modern"),
        ident(NAME, FAMILY, PUBLISHER, "NanaZip Modern"),
    ] {
        let got = pkgchan::guard_identity(&bad);
        assert!(got.is_err(), "恶意身份串必须拒:{bad:?} → {got:?}");
    }
}

/// **在册包全名的注入面**:快照里的 `PackageFullName` 带引号 / 空格 / `*?` 时,
/// 注销命令一次都不许发出去(通道侧也会查,但这道闸在装配根)。
#[test]
fn hostile_package_full_name_is_not_forwarded() {
    for bad in [
        format!("{NAME}_{VER}_x64__gnj4mf6z9tkrc\" ; Remove-AppxPackage"),
        format!("{NAME}_{VER}_x64__gnj4mf6z9tkrc*"),
        format!("{NAME} {VER}"),
        "..\\..\\Windows\\evil".into(),
    ] {
        let mut pkg = registered(VER, "Developer");
        pkg.package_full_name = bad.clone();
        let ops = FakeOps::new(Script {
            snapshots: vec![Ok(Some(pkg))],
            ..Default::default()
        });
        let reply = pkgchan::uninstall(nanazip(), &*ops, VER);
        assert!(reply.is_err(), "不合形全名必须拒:{bad:?}");
        assert_eq!(reply.0["stage"], "identity", "{bad:?}");
        assert_never(&ops, "unregister");
        assert_never(&ops, "begin");
    }
}

// ── 6. open_dir 指缓存根 / set_active 缺席 ────────────────────────────────

/// 外壳揭示的假档:记下发出去的路径,永不开真 explorer。
#[derive(Default)]
struct FakeReveal {
    opened: Mutex<Vec<PathBuf>>,
}

impl DirReveal for FakeReveal {
    fn open(&self, dir: &Path) -> Result<(), String> {
        self.opened.lock().unwrap().push(dir.to_path_buf());
        Ok(())
    }
}

/// 包渠道的「打开目录」= **安装包缓存根**(这条形态没有落位目录,WindowsApps 不归我们开)。
/// 缓存根还不存在时**不得撞 explorer** —— 外壳调用一次都不发。
#[test]
fn open_dir_targets_the_cache_root_and_never_bluffs() {
    let dir = std::env::temp_dir().join(format!(
        "bg_msix_cache_{}_{}",
        std::process::id(),
        NAME.len()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let ops = FakeOps::new(Script {
        root: dir.clone(),
        ..Default::default()
    });
    let reveal = FakeReveal::default();
    let reply = pkgchan::open_cache_dir(&*ops, &reveal);
    assert!(reply.is_err(), "目录不存在就该说没有:{:?}", reply.0);
    assert!(reveal.opened.lock().unwrap().is_empty(), "不许撞 explorer");

    std::fs::create_dir_all(&dir).unwrap();
    let reply = pkgchan::open_cache_dir(&*ops, &reveal);
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["dir"], dir.to_string_lossy().as_ref());
    assert_eq!(
        reply.0["confirmed"], false,
        "已请求 ≠ 窗口出现,这一位不许乐观"
    );
    assert_eq!(
        reveal.opened.lock().unwrap().as_slice(),
        [dir.as_path()],
        "打开的必须是缓存根本身"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **包渠道没有"设为使用版本"**:当前版本由包注册决定,写目录指针只会造第二份账。
/// 拒语要说清"为什么没有",而不是"失败"。
#[test]
fn set_active_is_refused_because_registration_owns_current_version() {
    let reply = pkgchan::refuse_set_active(nanazip());
    assert!(reply.is_err(), "包渠道上 set_active 必须拒:{:?}", reply.0);
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("MSIX"), "{msg}");
    assert!(msg.contains("包注册"), "{msg}");
    assert!(msg.contains("指针"), "{msg}");
    assert!(!msg.contains("已设为"), "不许把拒语写成成功:{msg}");
}

/// **命令面契约**:`RemoveCache` 的线形(泵侧折叠与任何脚本调用方都按这一份对齐)。
/// 钉在这里是为了:改字段名/加字段时必须同时改这条闸,别让泵与装配根各认一种形状。
#[test]
fn remove_cache_command_wire_shape_is_typed() {
    let call = bg_rpc::HostedCommand::RemoveCache {
        version: VER.into(),
    };
    let json = serde_json::to_string(&call).unwrap();
    assert_eq!(
        json, r#"{"RemoveCache":{"version":"6.5.1800.0"}}"#,
        "{json}"
    );
    let back: bg_rpc::HostedCommand = serde_json::from_str(&json).unwrap();
    assert_eq!(back, call, "回合不等 = 泵侧折叠会丢宾语");
    // 宾语是**类型化字段**,不是 stringly `arg`(与 Uninstall 同形)
    assert!(!json.contains("arg"), "不许退回 stringly 参数面:{json}");
}

// ── 7. 第二家(translucenttb)形制:四处硬编打通后的编排闸 ──────────────────
//
// 本批的目标不是"多一家能装",而是**检验通用面是不是真的通用**:
// 精确资产名 / 版本段数 / 回查版本口径 / 挑包要求版本在名里 / 方言闸分派,
// 五处原来一律按第一家形制硬编(逐条取证 `crates/bg-modules/src/translucenttb/spec.rs`
// 头注第二节)。**全程零 PowerShell、零网络、零真装卸**:机主机器上那份 TranslucentTB
// 是商店版(红线),所有在册事实都来自假 `PackageOps`;`Developer` 签名是**假档**,
// 不代表本机现状(本机实测 `SignatureKind=Store`,只登记在
// `bg-modules/src/translucenttb/facts.rs::LOCAL_INSTALLED_SIGNATURE`)。

const TTB_NAME: &str = "28017CharlesMilette.TranslucentTB";
const TTB_FAMILY: &str = "28017CharlesMilette.TranslucentTB_v826wp6bftszj";
const TTB_PUB: &str = "CN=04797BBC-C7BB-462F-9B66-331C81E27C0E";
/// 上游 tag(两段年份号)与包注册回查值(四段)—— 缺口 3 的两端
const TTB_TAG: &str = "2026.4";
const TTB_REG: &str = "2026.4.0.0";

fn ttb() -> &'static Spec {
    bg_modules::translucenttb::spec()
}

fn ttb_pkg(version: &str, signature_kind: &str) -> Package {
    Package {
        name: TTB_NAME.into(),
        family: TTB_FAMILY.into(),
        publisher: TTB_PUB.into(),
        version: version.into(),
        package_full_name: format!("{TTB_NAME}_{version}_x64__v826wp6bftszj"),
        architecture: "X64".into(),
        status: "Ok".into(),
        signature_kind: signature_kind.into(),
        ..Default::default()
    }
}

/// 本家的假装卸入口:落盘名必须用**本家形制派生**的精确名(`bundle.msixbundle`)。
fn ttb_install(ops: &dyn PackageOps, version: &str, cancel: &Cancel) -> Reply {
    let name = pkgchan::expected_asset_name(ttb(), version).expect("本家形制必须派生得出精确名");
    let source = PathBuf::from(format!("C:\\testroot\\.downloads\\translucenttb\\{name}"));
    pkgchan::install_from_bundle(ttb(), ops, version, &source, 4_271_517, SHA, cancel)
}

/// ① **第二家资产名走自己的形制,第一家仍走精确名**(缺口 1)。
/// 通用面从 `spec.asset` 的 pattern 派生:第一家派生结果与旧字面量**逐字相同**,
/// 所以它既没被放宽也没被改口;第二家拿到恒定名,不再被别家的名字顶死。
#[test]
fn asset_name_follows_each_families_shape() {
    for v in ["3.1.1422.0", VER, "7.0.1882.0"] {
        assert_eq!(
            pkgchan::expected_asset_name(nanazip(), v).as_deref(),
            Some(bg_artifact::msix::expected_asset_name(v).as_str()),
            "第一家:按 spec 派生必须与旧字面量逐字相同"
        );
        assert_eq!(
            pkgchan::expected_asset_name(nanazip(), v).as_deref(),
            Some(format!("NanaZip_{v}.msixbundle").as_str()),
            "第一家仍是 `NanaZip_<ver>.msixbundle`"
        );
    }
    // 第二家:恒定名,**不吃版本号**(hanxi version/msix.go:36-40 实测形制)
    for v in [TTB_TAG, "2026.2", "2021.4"] {
        assert_eq!(
            pkgchan::expected_asset_name(ttb(), v).as_deref(),
            Some(bg_modules::translucenttb::facts::MSIX_ASSET_NAME),
            "第二家:精确名与版本无关"
        );
    }
    // 非包渠道形制 → None(派生不出名就拒,不许回落第一家的名字)
    assert_eq!(
        pkgchan::expected_asset_name(bg_modules::airsnip::spec(), "3.8.3"),
        None,
        "解包形态没有包渠道精确名可派生,必须回 None"
    );
    // 编排段真的用这个名字下盘(缓存层读的是文件名)
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(None)],
        root: PathBuf::from(r"C:\testroot\versions\translucenttb\packages"),
        ..Default::default()
    });
    let reply = ttb_install(&*ops, TTB_TAG, &fresh_cancel());
    assert_called(
        &ops,
        &format!(
            "cache_bundle:{TTB_TAG}:name={}:size=4271517",
            bg_modules::translucenttb::facts::MSIX_ASSET_NAME
        ),
    );
    // 回查没注册 ⇒ 仍然不是"已装"(形制打通不等于谎报成功)
    assert!(reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["stage"], "verify");
}

/// ② **版本段数按 spec 派生**:四段与两段各一组表驱动,坏形状仍拒(缺口 2)。
/// 派生的是"量几段",不是"放宽成什么都像":`..`/盘符/斜杠/段数不对一律落
/// `version-shape` 档,一条都进不了缓存或目录操作。
#[test]
fn version_shape_segments_follow_the_spec() {
    // 第一家:四段(改前改后同一张表 ⇒ 零回归)
    let legacy: &[(&str, bool)] = &[
        (VER, true),
        ("3.1.1422.0", true),
        ("2026.4", false), // 本家的两段号塞进四段闸:仍拒(不是"差不多就行")
        ("3.1.1422", false),
        ("6.5.1800.0/../x", false),
        ("..\\..\\x", false),
        ("", false),
    ];
    for (v, ok) in legacy {
        let ops = FakeOps::new(Script::default());
        let reply = pkgchan::remove_cache(nanazip(), &*ops, v);
        assert_eq!(
            !reply.is_err(),
            *ok,
            "nanazip 删缓存 {v:?} 应 {}",
            if *ok { "过" } else { "拒" }
        );
        if !ok {
            assert_never(&ops, "remove_cached");
        }
    }
    // 第一家对"两段年份号"的拒语逐字不变(这条是本批最容易改坏的地方)
    let ops = FakeOps::new(Script::default());
    let reply = pkgchan::remove_cache(nanazip(), &*ops, TTB_TAG);
    assert_eq!(reply.0["stage"], "version-shape");
    assert!(
        reply.0["error"].as_str().unwrap().contains("四段纯数字"),
        "{}",
        reply.0["error"]
    );
    // 第二家:两段年份号
    let ours: &[(&str, bool)] = &[
        (TTB_TAG, true),
        ("2022.10", true),
        ("2026.4.0.0", false), // 四段串不是本家的段数 ⇒ 拒(段数是**恰好**而非"至多")
        ("2026", false),
        ("2026.4.5", false),
        ("2026.4-rc", false),
        ("../bundle", false),
        ("", false),
    ];
    for (v, ok) in ours {
        let ops = FakeOps::new(Script::default());
        let reply = pkgchan::remove_cache(ttb(), &*ops, v);
        assert_eq!(
            !reply.is_err(),
            *ok,
            "translucenttb 删缓存 {v:?} 应 {}",
            if *ok { "过" } else { "拒" }
        );
        if !ok {
            assert_never(&ops, "remove_cached");
            // 空宾语是"没有宾语"档(version),其余不合形才是"形状"档(version-shape)
            let stage = reply.0["stage"].as_str().unwrap();
            assert!(
                stage == "version-shape" || (v.is_empty() && stage == "version"),
                "{v:?} → {stage}"
            );
        }
    }
    // 拒语要说**本家的段数**,不能继续念"四段"(那是别家的尺)
    let ops = FakeOps::new(Script::default());
    let reply = pkgchan::remove_cache(ttb(), &*ops, "2026.4.0.0");
    let msg = reply.0["error"].as_str().unwrap();
    assert!(msg.contains("两段") && !msg.contains("四段"), "{msg}");
    let reply = pkgchan::remove_cache(nanazip(), &*ops, "2026.4");
    assert!(
        reply.0["error"].as_str().unwrap().contains("四段纯数字"),
        "第一家话术零变化:{}",
        reply.0["error"]
    );
    // 装前预检同款:本家两段 tag 过,第一家四段闸挡两段
    let pre = pkgchan::preflight_install(
        ttb(),
        &*FakeOps::new(Script {
            snapshots: vec![Ok(None)],
            ..Default::default()
        }),
        TTB_TAG,
    );
    assert!(matches!(pre, Ok(Preflight::Proceed)), "{pre:?}");
    let pre = pkgchan::preflight_install(nanazip(), &*FakeOps::new(Script::default()), TTB_TAG);
    let r = pre.unwrap_err();
    assert_eq!(r.0["stage"], "version-shape", "{:?}", r.0);
}

/// ③ **回查版本比较的归一规则**:只允许"补零成包注册形制",
/// 不许做成前缀/包含匹配(缺口 3)。表驱动 + 端到端各一组。
#[test]
fn readback_version_normalization_is_padding_not_prefix() {
    let table: &[(&str, &str, bool)] = &[
        // 本家:账上两段 vs 系统四段 ⇒ 判等(这就是原来"永假"的那一档)
        ("2026.4", "2026.4.0.0", true),
        ("2026.4.0.0", "2026.4", true),
        // 相邻版本必须仍判不等:归一 ≠ 看着像就算等
        ("2026.5", "2026.4.0.0", false),
        ("2026.4", "2026.5.0.0", false),
        ("2026.4", "2026.4.1.0", false),
        ("2026.4", "2026.40.0.0", false),
        ("2026", "2026.4.0.0", false),
        // 第一家同域四段:全等照旧,差一段即不等
        ("7.0.1882.0", VER, false),
        (VER, VER, true),
        // 非数字串一律不等(不退化成字典序前缀)
        ("2026.4", "2026.4-beta", false),
        ("", "2026.4.0.0", false),
    ];
    for (a, b, want) in table {
        assert_eq!(
            pkgchan::version_matches(a, b),
            *want,
            "version_matches({a:?}, {b:?}) 应为 {want}"
        );
        assert_eq!(
            pkgchan::version_matches(b, a),
            *want,
            "对账必须对称:({a:?}, {b:?})"
        );
    }
    // 装配根与引擎同一份规则(不许两处各写一遍归一)
    assert_eq!(
        pkgchan::version_matches(TTB_TAG, TTB_REG),
        bg_artifact::msix::same_package_version(TTB_TAG, TTB_REG)
    );

    // 端到端 A:目标已在册(系统回四段)⇒ **受理闸短路成"已装"**,不发部署
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(ttb_pkg(TTB_REG, "Developer")))],
        root: PathBuf::from(r"C:\testroot\versions\translucenttb\packages"),
        ..Default::default()
    });
    let gate = pkgchan::preflight_install(ttb(), &*ops, TTB_TAG).expect("在册短路不该报错");
    assert!(
        matches!(gate, Preflight::Already { .. }),
        "两段 tag 对上四段在册值必须判已在册:{gate:?}"
    );
    assert_never(&ops, "begin");
    assert_never(&ops, "deploy");

    // 端到端 B:装完回查到**相邻版本** ⇒ 仍判失败(归一没有把回查闸洗掉)
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(Some(ttb_pkg("2026.5.0.0", "Developer")))],
        ..Default::default()
    });
    let reply = ttb_install(&*ops, TTB_TAG, &fresh_cancel());
    assert!(reply.is_err(), "回查不等就不许报已装:{:?}", reply.0);
    assert_eq!(reply.0["stage"], "verify");
    assert_eq!(reply.0["install_state"], "registered-other");
    assert_eq!(reply.0["registered_version"], "2026.5.0.0");

    // 端到端 C:回查 `2026.4.0.0` vs 目标 `2026.4` ⇒ 装成(这条在打通前必假)
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(Some(ttb_pkg(TTB_REG, "Developer")))],
        ..Default::default()
    });
    let reply = ttb_install(&*ops, TTB_TAG, &fresh_cancel());
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["install_state"], "installed");
    assert_eq!(reply.0["deployed"], true);

    // 端到端 D:第一家同一条链逐字不变(四段 vs 四段,不补零)
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(None), Ok(Some(registered(VER, "Developer")))],
        ..Default::default()
    });
    let reply = install(&*ops, VER, &fresh_cancel());
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_eq!(reply.0["install_state"], "installed");
    assert!(
        reply.0["message"]
            .as_str()
            .unwrap()
            .contains("装后回查包注册版本全等"),
        "第一家成功话术零变化:{}",
        reply.0["message"]
    );
}

/// ④ **`pick` 对"名不含版本"形制的放行条件**:本家恒定裸名挑得中(版本表不再
/// 整表谎报「无匹配资产」),但旁系形制一条都不许命中;第一家仍要求版本在名里。
#[test]
fn const_asset_picks_but_not_the_foreign_forms() {
    use bg_artifact::fetch::Asset;
    let a = |n: &str| Asset {
        name: n.into(),
        url: format!("https://api.example/assets/{n}"),
        browser: None,
        size: Some(4_271_517),
        digest: None,
    };
    let row = vec![
        a("bundle.msixbundle"),
        a("TranslucentTB-portable-x64.zip"),
        a("TranslucentTB.appinstaller"),
        a("winui-x64.appx"),
        a("vclibs.msix"),
        a("bundle.appxsym"),
    ];
    assert_eq!(
        ttb().asset.pick(&row, TTB_TAG).map(|x| x.name.as_str()),
        Some("bundle.msixbundle"),
        "恒定名形制:名不含版本也必须挑得中"
    );
    // 防线换形制而不是摘掉:同 release 的旁系件单独摆出来一律挑不中
    for foreign in [
        "TranslucentTB-portable-x64.zip",
        "TranslucentTB.appinstaller",
        "winui-x64.appx",
        "vclibs.msix",
        "bundle.appxsym",
        "bundle.msix",
    ] {
        assert!(
            ttb().asset.pick(&[a(foreign)], TTB_TAG).is_none(),
            "旁系形制 {foreign:?} 不得命中"
        );
    }
    // 第一家:pattern 命中但名里没有目标版本 ⇒ 照旧挑不中(防线原样)
    assert!(
        nanazip()
            .asset
            .pick(&[a("NanaZip_9.9.9.9.msixbundle")], VER)
            .is_none(),
        "第一家仍要求版本在名里"
    );
    assert_eq!(
        nanazip()
            .asset
            .pick(&[a(&format!("NanaZip_{VER}.msixbundle"))], VER)
            .map(|x| x.name.clone()),
        Some(format!("NanaZip_{VER}.msixbundle"))
    );
    // 展示层的直接对账:本家这一行不该再标「无匹配资产」
    let r = bg_artifact::fetch::Release {
        version: TTB_TAG.into(),
        tag: TTB_TAG.into(),
        pre_release: false,
        published_at: Some("2026-11-25T22:28:37Z".into()),
        assets: row,
        notes: None,
    };
    let row_json = bg_app::host_view::release_row(ttb(), &r, false, false, false);
    assert_eq!(row_json["has_asset"], true, "{row_json:?}");
    assert_eq!(
        row_json["note"].as_str(),
        None,
        "本家可装行不该再带「无匹配资产」:{row_json:?}"
    );
    assert_eq!(
        row_json["size_bytes"].as_u64(),
        Some(4_271_517),
        "大小取被选中的那个资产: {row_json:?}"
    );
}

/// ⑤ **方言闸分派后,第一家的候选集与改前逐字相同**;本家分支挑自己的形制;
/// 没登记方言的包渠道 id **一律拒**,不兜底走第一家的闸(档案 #2 的防线)。
#[test]
fn dialect_dispatch_keeps_nanazip_candidates_byte_identical() {
    use bg_artifact::fetch::{Asset, Release};
    let a = |n: &str, digest: Option<&str>, size: Option<u64>| Asset {
        name: n.into(),
        url: format!("https://api.example/assets/{n}"),
        browser: Some(format!("https://github.com/o/r/releases/download/x/{n}")),
        size,
        digest: digest.map(|d| format!("sha256:{d}")),
    };
    // 摘要必须是**合规 64 位小写 hex**才入列(本文件那个 `SHA` 常量只有 65 位,
    // 是编排段 sha256 形参的占位串,不能拿来当上游 digest)
    const DIGEST: &str = "3d89c83636f5d8ac127b7dd754686957bf86dbf3dbd5d12cb3021d7d7d768d41";
    let sha = || Some(DIGEST);
    // 一份混合上游列表:第一家形制(名含版本 + 四段 tag)、本家形制(恒定名 + 两段 tag)、
    // 以及两边都不该收的旁系与预发布
    let list: Vec<Release> = vec![
        Release {
            version: VER.into(),
            tag: VER.into(),
            pre_release: false,
            published_at: None,
            assets: vec![
                a(
                    &format!("NanaZip_{VER}.msixbundle"),
                    sha(),
                    Some(11_904_122),
                ),
                a(&format!("NanaZip_{VER}.msixbundle.sha256"), None, Some(65)),
                a("NanaZipPreview_9.9.9.9.msixbundle", sha(), Some(9)),
            ],
            notes: None,
        },
        Release {
            version: "7.0.1882.0".into(),
            tag: "7.0.1882.0".into(),
            pre_release: false,
            published_at: None,
            assets: vec![a("NanaZip_7.0.1882.0.msixbundle", None, Some(12_000_000))],
            notes: None,
        },
        Release {
            version: "2026.4".into(),
            tag: "2026.4".into(),
            pre_release: false,
            published_at: None,
            assets: vec![
                a("bundle.msixbundle", sha(), Some(4_271_517)),
                a("TranslucentTB-portable-x64.zip", sha(), Some(1_814_061)),
                a("TranslucentTB.appinstaller", sha(), Some(2_000)),
            ],
            notes: None,
        },
        Release {
            version: "2025.1".into(),
            tag: "2025.1".into(),
            pre_release: false,
            published_at: None,
            assets: vec![a("bundle.msixbundle", sha(), Some(0))],
            notes: None,
        },
        Release {
            version: "2027.1".into(),
            tag: "2027.1".into(),
            pre_release: true,
            published_at: None,
            assets: vec![a("bundle.msixbundle", sha(), Some(4_000_000))],
            notes: None,
        },
    ];

    // (a) 分派后的第一家候选集 = 方言原函数,**逐字**(含顺序、含 Candidate 全字段)
    let via_dispatch = pkgchan::gate_candidates(nanazip(), &list).expect("第一家必有方言闸");
    assert_eq!(
        via_dispatch,
        bg_modules::nanazip::gate_releases(&list),
        "分派不许改动第一家的候选集"
    );
    // (b) 候选集内容与改前表一致:只有四段 + 精确名 + 有摘要的入列
    assert_eq!(
        via_dispatch
            .iter()
            .map(|c| (c.version.clone(), c.asset.clone(), c.sha256.clone()))
            .collect::<Vec<_>>(),
        vec![(
            VER.to_string(),
            format!("NanaZip_{VER}.msixbundle"),
            DIGEST.to_string()
        )],
        "第一家候选漂移(缺摘要、preview、两段号都不该进)"
    );
    // (c) 本家分支:年份两段 + 恒定名 + 尺寸>0 + 摘要齐 ⇒ 只有 2026.4
    let ours = pkgchan::gate_candidates(ttb(), &list).expect("本家必有方言闸");
    assert_eq!(
        ours.iter()
            .map(|c| (c.version.clone(), c.asset.clone()))
            .collect::<Vec<_>>(),
        vec![(TTB_TAG.to_string(), "bundle.msixbundle".to_string())],
        "本家候选:2025.1 尺寸 0 出局、2027.1 预发布出局、第一家形制一条都不该进"
    );
    // (d) 拒语跟着方言走(不许本家拿到"缺 NanaZip_<tag>.msixbundle"这种指错地方的话)
    let ours_note = pkgchan::rejection_note(ttb(), &list[1]);
    assert!(
        ours_note.contains("bundle.msixbundle") || ours_note.contains("两段"),
        "{ours_note}"
    );
    assert!(
        !ours_note.contains("NanaZip_"),
        "本家拒语混进第一家字面量:{ours_note}"
    );
    let nn_note = pkgchan::rejection_note(nanazip(), &list[2]);
    assert!(nn_note.contains("四段"), "第一家拒语零变化:{nn_note}");
    assert!(pkgchan::gate_phrase(nanazip()).contains("NanaZip_<tag>.msixbundle"));
    assert!(pkgchan::gate_phrase(ttb()).contains("两段"));

    // (e) **没有方言的包渠道 id 一律拒**,不兜底拿第一家的闸量别人家
    let orphan = Spec {
        id: "eartrumpet",
        name_cn: "EarTrumpet",
        ..nanazip().clone()
    };
    assert_eq!(pkgchan::package_dialect(&orphan), None);
    let e = pkgchan::gate_candidates(&orphan, &list).unwrap_err();
    assert!(e.contains("方言闸"), "{e}");
    assert_eq!(
        pkgchan::package_dialect(ttb()),
        Some(pkgchan::PkgDialect::Translucenttb)
    );
    assert_eq!(
        pkgchan::package_dialect(nanazip()),
        Some(pkgchan::PkgDialect::Nanazip)
    );
}

/// ⑥ 装卸链的另外两条腿对本家成立:**卸**要能把四段在册值对上两段指名版本,
/// **删缓存**要真发出删除调用(打通前这两条都挡在版本闸上)。
#[test]
fn second_family_uninstall_and_remove_cache_run_the_real_chain() {
    // 卸:指名 `2026.4`,在册 `2026.4.0.0` ⇒ 同一版,放行(渠道档是**假** Developer)
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(ttb_pkg(TTB_REG, "Developer"))), Ok(None)],
        root: PathBuf::from(r"C:\testroot\versions\translucenttb\packages"),
        ..Default::default()
    });
    let reply = pkgchan::uninstall(ttb(), &*ops, TTB_TAG);
    assert!(
        !reply.is_err(),
        "两段指名对上四段在册必须放行:{:?}",
        reply.0
    );
    assert_called(
        &ops,
        &format!("unregister:{TTB_NAME}_{TTB_REG}_x64__v826wp6bftszj"),
    );
    assert_eq!(reply.0["registration"], "removed");
    assert_eq!(reply.0["cache_kept"], true);

    // 卸相邻版本仍判不等 ⇒ 拒,一条注销都不发
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(ttb_pkg("2026.5.0.0", "Developer")))],
        ..Default::default()
    });
    let reply = pkgchan::uninstall(ttb(), &*ops, TTB_TAG);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "version");
    assert_never(&ops, "unregister");

    // 红线不因此松动:**商店签名的本家照旧拒卸**(机主那份就是 Store)
    let ops = FakeOps::new(Script {
        snapshots: vec![Ok(Some(ttb_pkg(TTB_REG, "Store")))],
        ..Default::default()
    });
    let reply = pkgchan::uninstall(ttb(), &*ops, TTB_TAG);
    assert!(reply.is_err());
    assert_eq!(reply.0["stage"], "channel");
    assert_never(&ops, "unregister");
    assert!(
        reply.0["error"].as_str().unwrap().contains("商店"),
        "{:?}",
        reply.0
    );

    // 删缓存:本家两段 tag 真发删除调用,回执点名本家缓存根
    let ops = FakeOps::new(Script {
        root: PathBuf::from(r"C:\machine\versions\translucenttb\packages"),
        ..Default::default()
    });
    let reply = pkgchan::remove_cache(ttb(), &*ops, TTB_TAG);
    assert!(!reply.is_err(), "{:?}", reply.0);
    assert_called(&ops, &format!("remove_cached:{TTB_TAG}"));
    assert_never(&ops, "unregister");
    assert_eq!(
        reply.0["cache_root"],
        r"C:\machine\versions\translucenttb\packages"
    );
    assert!(reply.0["message"]
        .as_str()
        .unwrap()
        .contains("未受任何影响"));
}

/// 启停这一档**仍然没有**:包渠道零托管进程,不是"忘了接"。
/// `refuse` 的措辞必须仍点得出形态(界面上那颗钮因此不实例化)。
#[test]
fn process_verbs_stay_refused_for_this_form() {
    for verb in ["启动", "停止"] {
        let reply = pkgchan::refuse(nanazip(), verb);
        let msg = reply.0["error"].as_str().unwrap();
        assert!(reply.is_err());
        assert!(msg.contains(verb) && msg.contains("MSIX"), "{msg}");
        assert!(msg.contains("零托管进程"), "{msg}");
    }
}

/// 回执的**档位字面**是屏上话术的验收口径(主会话要在泵侧折叠它们):
/// 这里把每条出口的 `stage` 钉住,改字面就必须改这条闸。
#[test]
fn failure_stage_table() {
    let cases: Vec<(&str, Reply)> = vec![
        (
            "channel",
            pkgchan::uninstall(
                nanazip(),
                &*FakeOps::new(Script {
                    snapshots: vec![Ok(Some(registered(VER, "Store")))],
                    ..Default::default()
                }),
                VER,
            ),
        ),
        (
            "not-registered",
            pkgchan::uninstall(nanazip(), &*FakeOps::new(Script::default()), VER),
        ),
        (
            "query",
            pkgchan::uninstall(
                nanazip(),
                &*FakeOps::new(Script {
                    snapshots: vec![Err("x".into())],
                    ..Default::default()
                }),
                VER,
            ),
        ),
        (
            "version",
            pkgchan::uninstall(nanazip(), &*FakeOps::new(Script::default()), "  "),
        ),
        (
            "cache",
            pkgchan::remove_cache(
                nanazip(),
                &*FakeOps::new(Script {
                    remove: Err("拒绝访问".into()),
                    ..Default::default()
                }),
                VER,
            ),
        ),
        (
            "version-shape",
            pkgchan::remove_cache(nanazip(), &*FakeOps::new(Script::default()), "../x"),
        ),
    ];
    for (want, reply) in cases {
        assert!(reply.is_err(), "{want} 必须是失败档:{reply:?}");
        assert_eq!(
            reply.0["stage"].as_str().unwrap(),
            want,
            "档位漂移(泵侧折叠要跟着改):{reply:?}"
        );
        // 每条失败档都同时带 `error` 与 `message` 同文:泵按 error 判失败、按 message 上屏
        assert_eq!(
            reply.0["error"].as_str(),
            reply.0["message"].as_str(),
            "{want} 的两处字面不许分叉"
        );
    }
}
