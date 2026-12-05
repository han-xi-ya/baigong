//! packagecache —— 「原包缓存 + 双层核验 + 系统部署」的**缓存层**(nanazip,D5)。
//!
//! 形态结论(TASKS-NANAZIP §1):零解包落位、零进程托管。本层负责
//! `versions/<module>/packages/<ver>/<asset>` + `meta.json` 的可信缓存
//! (hanxi `nanazip/version/manager.go:31` cacheRoot,目录名即版本原文 :142,151),
//! 把 `msix.rs`(外层核验)与内层嵌套核验(hanxi `bundle.go:135-177`,本文件补齐)
//! 串成 verificationMode 全链,并在**架构闸前置**后产出 `InstallPlan`;
//! 系统部署(Add-AppxPackage/Remove-AppxPackage)经回调交执行方——bg-artifact
//! 刻意不依赖 bg-win32(Main 裁决 2026-12:本 crate 是全仓唯一纯跨平台零系统调用的
//! 引擎 crate,租约/PowerShell 通道留在 bg-app 装配根接线,接缝见 [`Lease`] 与 [`Deployer`])。
//!
//! 链路与 hanxi 的对应:
//! - `EnsureCachedContext`(manager.go:111-196)→ [`PackageCache::commit`]:
//!   版本号先过形状白名单杜绝路径注入(manager.go:127-129 原文),staging
//!   `.installing-<ver>-*`(manager.go:142)+ 原子 rename 提交(manager.go:188-193);
//!   下载段(fetch 层的 github-sha256+size 前段)不在本层,调用方先经
//!   `fetch::download_blocking` 拿到落盘文件再 commit。
//! - `readAndVerifyCached`(manager.go:170-198)→ [`PackageCache::read_and_verify`] 复验链;
//!   `ListCached`(manager.go:40-52)→ [`PackageCache::list_cached`]:任一不过**静默跳过该条**
//!   (宁缺毋假)。
//! - 核验通过后 `Architectures` 写入 meta.json(manager.go:180);verificationMode 字面量
//!   照抄 manager.go:19,清单外条目一律不算可信。
//! - 架构闸前置(bundle.go:121-123):本机无兼容架构直接拒,绝不把不兼容包交给
//!   部署栈去撞 `0x80073CF3` 迷惑文案(TASKS-NANAZIP §3 末条)。
//! - 卸载 ≠ 删缓存(service.go:166,348):[`PackageCache::unregister`] 只走系统注销回调、
//!   **保留缓存**;[`PackageCache::remove_cached`] 是独立动作,整目录 RemoveAll、幂等
//!   (manager.go:163-168),且**缓存层自己兜住互斥**——任何包操作在途即拒删
//!   (service.go:208-221)。
//! - 单槽位互斥(hanxi holder:`service.go:43-49,223-234`)→ [`Lease`]:
//!   同一时刻只允许一个包操作;租约取消即断后续阶段(service.go:262-275 语义)。
//! - 装后回查版本全等才算成功(service.go:304-315,`spec::Msix::version_equal_gate`)
//!   → [`PackageCache::deploy`] 的收敛闸。

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::msix::{self, BundleIdentity};
use crate::spec::PackageIdentity;
use crate::versioncmp::Version;
use crate::{Error, Result};

/// verificationMode 字面量,逐字照抄 hanxi `manager.go:19`。meta.json 里此字段
/// 不相等(含缺省)即整条缓存不可信,复验链直接拒。
pub const VERIFICATION_MODE: &str =
    "github-sha256+size+zip-crc+bundle-identity+app-manifest+architecture";

/// 内层 msix 条目读取上限(hanxi bundle.go:18 `maxBundleEntrySize = 128<<20`;
/// 外层 inspect_bundle 已过同值声明闸,这里是实读第二闸,防声明与真身不符)。
const MAX_INNER_ENTRY_SIZE: u64 = 128 << 20;
/// 清单读取上限(hanxi bundle.go:169 内层 `readZipEntry(manifestFile, 2<<20)`)。
const MAX_MANIFEST_SIZE: u64 = 2 << 20;
/// 内层 zip 条目数上限。hanxi 无此闸;沿用本仓 unpack.rs:11 / msix.rs 同值约定,
/// 防畸形内层包把中央目录解析拖爆内存(百工新增:与外层同口径)。
const MAX_INNER_ENTRIES: usize = 20_000;

/// staging 目录前缀(hanxi manager.go:142 `os.MkdirTemp(cacheRoot, ".installing-"+version+"-")`)。
const STAGING_PREFIX: &str = ".installing-";

/// 租约 stale 阈值:**hanxi 未实现,百工新增**——Go 侧进程退出后互斥靠
/// `service.go` 的 operationMu 随进程消亡;本层的槽位是 PackageCache 单例内的
/// 共享原子位(持有者 panic 走 unwind 时 Drop 仍释放,但逻辑泄漏不会),
/// 若被泄漏持有,RemoveAll 会永久被拒。
/// 取 60 分钟:大于最粗的安装超时谱(15min,service.go:281),顶到即视为泄漏。
/// stale 租约只能被 *其他* 请求抢占,持有者自身调用不因此失效。
const LEASE_STALE_AFTER: Duration = Duration::from_secs(60 * 60);

// ---------------------------------------------------------------------------
// 租约:包操作单槽位互斥(hanxi service.go:43-49,223-234)
// ---------------------------------------------------------------------------

/// 包操作类型。措辞用途:冲突报错要点名在途操作(hanxi service.go:232
/// 「NanaZip 正在执行 %s」原文口径;本层是通用引擎,文案不带模块名,
/// 模块名由装配根拼)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    /// 下载→核验→缓存提交→部署全程(hanxi runInstall 持槽)
    Install,
    /// 系统注销(hanxi runUninstall 持槽;注意:不删缓存)
    Uninstall,
    /// 删缓存(hanxi RemoveCachedPackage 同样先占 holder 槽,service.go:208-221)
    RemoveCache,
}

impl OpKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            OpKind::Install => "install",
            OpKind::Uninstall => "uninstall",
            OpKind::RemoveCache => "remove-cache",
        }
    }
}

/// 单槽(**标识 = 缓存根,不是 PackageCache 实例**:同一 `versions/<module>/packages`
/// 在全进程共用一把槽,见 [`Slot::shared_for`];Clone 当然也共用)。
/// hanxi 的 holder 挂在模块单例 service 上,service.go:43-49——Go 侧 Manager 天然是
/// 单例,Rust 侧 `PackageCache` 是可自由构造的值,若每 `new()` 一把槽,「同一模块的
/// 两个视图」会各自放行自己的租约:单槽互斥形同虚设,且按目录重建缓存视图的通道
/// (`unpack::install_msix` 正是这条路)会被自己的防伪闸永久拒掉。
/// 槽值 usize::MAX = 空闲;否则 `(gen<<2) | kind`——gen 是代次号
/// (防误释放他人槽位,hanxi finishOperation「仅当槽位仍是自己」原文语义),
/// 低 2 位是 OpKind。(gen 顶到哨兵需要 2^62 次包操作,不为它加锁。)
/// hanxi 的 holder 区分前台操作与后台下载(EnterBackground,service.go:262-275);
/// 百工缓存层不区分——一个槽,装/卸/删全都排队,更严。
#[derive(Default)]
struct Slot {
    cur: AtomicUsize,
    gen: AtomicUsize,
    /// 占槽时刻(unix 秒),stale 抢占判定用(理由见 LEASE_STALE_AFTER)
    taken_at: AtomicUsize,
}

/// 缓存根 → 共享单槽(`Weak` 挂着:最后一个视图 drop 后槽位可回收,不留僵尸互斥)。
/// 边角:若某租约活过了本根的全部视图(strong 归零),之后重建的视图拿到的是新槽,
/// 会把那把旧租约当假货拒掉——失败方向是**拒**而不是放过,与防伪闸同侧,不补强引用。
static SLOT_REGISTRY: LazyLock<Mutex<HashMap<String, Weak<Slot>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 注册表键:词法绝对化 + Windows 大小写归一(与 [`path_eq`] 同口径),
/// 让同一个根的两种写法认成同一把槽。刻意不做 canonicalize:理由见
/// [`absolute_lexical`](符号链接/`\\?\` 前缀会污染 meta.json 与部署路径)。
fn slot_key(root: &Path) -> String {
    let abs = absolute_lexical(root)
        .as_os_str()
        .to_string_lossy()
        .into_owned();
    #[cfg(windows)]
    {
        abs.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        abs
    }
}

impl Slot {
    fn new_shared() -> Arc<Self> {
        Arc::new(Self {
            cur: AtomicUsize::new(usize::MAX),
            gen: AtomicUsize::new(0),
            taken_at: AtomicUsize::new(0),
        })
    }

    /// 取该缓存根的共享槽:已有(还活着的)即复用,否则新建入册。
    fn shared_for(root: &Path) -> Arc<Self> {
        let key = slot_key(root);
        // 锁中毒(持有者 panic)不升级为死锁:表内数据仍是完好的槽映射
        let mut guard = SLOT_REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = guard.get(&key).and_then(Weak::upgrade) {
            return slot;
        }
        // 未命中:顺手清掉已无人持有的条目,防长期运行的注册表只增不减
        guard.retain(|_, w| w.strong_count() > 0);
        let slot = Self::new_shared();
        guard.insert(key, Arc::downgrade(&slot));
        slot
    }
}

const fn encode_lease(gen: usize, kind: OpKind) -> usize {
    (gen << 2) | (kind as usize)
}

fn decode_kind(v: usize) -> OpKind {
    match v & 3 {
        1 => OpKind::Uninstall,
        2 => OpKind::RemoveCache,
        _ => OpKind::Install,
    }
}

struct LeaseState {
    slot: Arc<Slot>,
    /// usize::MAX = 只读凭证,不占槽
    gen: usize,
    kind: OpKind,
    read_only: bool,
    cancelled: AtomicBool,
    taken_at: Instant,
}

/// 包操作租约。**为什么是自定义类型而不是 bg_win32::apppackage::Lease**:
/// bg-artifact 不依赖 bg-win32(Main 裁决:保住本 crate 纯跨平台零系统调用;
/// 且部署编排属装配根职责,journal 票与租约的配对在 bg-app 完成)。
/// 本租约守的是**缓存层写路径与包操作序列**的互斥;bg-app 接线时应在进入
/// 安装/卸载流程时同时取 `bg_win32::apppackage::acquire`,并把本租约的
/// cancel 与那条 lease 的 cancel 绑在同一个取消源上(租约取消即断下载与部署,
/// hanxi service.go:262-275 语义)。
#[derive(Clone)]
pub struct Lease {
    state: Arc<LeaseState>,
}

impl Lease {
    /// 取写租约。槽位被未 stale 的在途操作占有即拒
    /// (hanxi beginOperation「先到先得,冲突即报错」service.go:223-234;
    /// stale 抢占是百工新增,理由见 LEASE_STALE_AFTER)。
    fn acquire(slot: &Arc<Slot>, kind: OpKind) -> Result<Self> {
        let cur = slot.cur.load(Ordering::SeqCst);
        if cur != usize::MAX {
            let stale = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as usize)
                .unwrap_or(0)
                .saturating_sub(slot.taken_at.load(Ordering::SeqCst))
                > LEASE_STALE_AFTER.as_secs() as usize;
            if !stale {
                return Err(Error::Tx(format!(
                    "包操作在途(单槽互斥):正在执行 {}",
                    decode_kind(cur).as_str()
                )));
            }
            // stale:抢占。原持有者 drop 时 CAS 自己的值会失败,不会误放新槽。
        }
        let gen = slot.gen.fetch_add(1, Ordering::SeqCst);
        if slot
            .cur
            .compare_exchange(
                cur,
                encode_lease(gen, kind),
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .is_err()
        {
            // 有竞争者抢先:按冲突处理(hanxi 同语义)
            let now = slot.cur.load(Ordering::SeqCst);
            return Err(Error::Tx(format!(
                "包操作在途(槽位竞争):正在执行 {}",
                if now == usize::MAX {
                    "unknown(刚释放)".to_string()
                } else {
                    decode_kind(now).as_str().to_string()
                }
            )));
        }
        slot.taken_at.store(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as usize)
                .unwrap_or(0),
            Ordering::SeqCst,
        );
        Ok(Self {
            state: Arc::new(LeaseState {
                slot: Arc::clone(slot),
                gen,
                kind,
                read_only: false,
                cancelled: AtomicBool::new(false),
                taken_at: Instant::now(),
            }),
        })
    }

    /// 取只读凭证:在途写操作存在时即拒(list_cached 复验要重扫全链,与 RemoveAll
    /// 并发会读到半截目录);但自身不占写槽,多个读者可并存。
    /// **hanxi 未实现,百工新增**:hanxi 的 ListCached 无租约、靠文件系统容忍;
    /// 百工的复验链含 sha256+双层核验,读到一半被删是真实竞态,宁拒毋假。
    fn acquire_read_only(slot: &Arc<Slot>) -> Result<Self> {
        let cur = slot.cur.load(Ordering::SeqCst);
        if cur != usize::MAX {
            return Err(Error::Tx(format!(
                "包操作在途(单槽互斥):正在执行 {},只读复验也需避让",
                decode_kind(cur).as_str()
            )));
        }
        Ok(Self {
            state: Arc::new(LeaseState {
                slot: Arc::clone(slot),
                gen: usize::MAX,
                kind: OpKind::Install, // 不占槽,kind 占位
                read_only: true,
                cancelled: AtomicBool::new(false),
                taken_at: Instant::now(),
            }),
        })
    }

    pub fn kind(&self) -> OpKind {
        self.state.kind
    }

    pub fn is_read_only(&self) -> bool {
        self.state.read_only
    }

    /// 主动取消(hanxi lease.Context 取消即断下载与部署):后续
    /// commit/deploy/unregister 的每个阶段边界都会检查并中止。
    pub fn cancel(&self) {
        self.state.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.cancelled.load(Ordering::SeqCst)
    }

    /// 阶段边界检查点:取消与 stale 都在这里收敛(hanxi「租约取消即断下载与
    /// 部署」service.go:262-275 + 百工新增 stale 泄漏兜底,理由见 LEASE_STALE_AFTER)。
    fn check_live(&self) -> Result<()> {
        if self.is_cancelled() {
            return Err(Error::Tx("包操作已取消".into()));
        }
        if self.state.taken_at.elapsed() > LEASE_STALE_AFTER {
            return Err(Error::Tx(format!(
                "包操作租约超时(>{}min),视为失效:重新发起前请确认无真机操作在途",
                LEASE_STALE_AFTER.as_secs() / 60
            )));
        }
        Ok(())
    }

    /// 该租约是否出自**同一把槽**。槽的标识是缓存根(见 [`Slot::shared_for`]),
    /// 所以:同根的 Clone / 按目录重建的视图互认,不同根(不同模块、不同 versions
    /// 树)互不认——PackageCache 写路径的防伪闸(**百工新增**:防止拿 A 模块
    /// 缓存的租约去写 B 模块缓存)。
    fn belongs_to(&self, slot: &Arc<Slot>) -> bool {
        Arc::ptr_eq(&self.state.slot, slot)
    }
}

impl Drop for LeaseState {
    fn drop(&mut self) {
        // 仅当槽位仍是自己那次占用才清除(防误释放他人槽位,
        // hanxi finishOperation「仅当槽位仍是自己」service.go 原文语义)。
        if self.gen == usize::MAX {
            return; // 只读凭证从未占槽
        }
        self.slot
            .cur
            .compare_exchange(
                encode_lease(self.gen, self.kind),
                usize::MAX,
                Ordering::SeqCst,
                Ordering::SeqCst,
            )
            .ok();
    }
}

// ---------------------------------------------------------------------------
// meta.json(hanxi version/models.go:16-27 CachedPackage,json tag 逐字对齐)
// ---------------------------------------------------------------------------

/// 一条**已通过全链校验**的缓存包账本(与 meta.json 一一对应,hanxi models.go:14-15
/// 原文「本地已通过全链校验的可信包缓存条目」)。字段名照抄 hanxi json tag:
/// version/path/dir/size/sha256/cachedAt/verificationMode/architectures。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CachedPackage {
    pub version: String,
    /// bundle 绝对路径(hanxi manager.go:180 写的是 final 位置:先写 meta 再 rename)
    pub path: PathBuf,
    pub dir: PathBuf,
    pub size: u64,
    /// 64 位小写 hex(hanxi remote.go:29 `sha256Re = ^[0-9a-f]{64}$`)
    pub sha256: String,
    pub cached_at: String,
    pub verification_mode: String,
    /// 核验通过后从 bundle 解出的架构列表(hanxi manager.go:180,
    /// inspectBundle 的结果**覆盖** meta 里的旧值,manager.go:206-207)
    pub architectures: Vec<String>,
}

impl Default for CachedPackage {
    fn default() -> Self {
        Self {
            version: String::new(),
            path: PathBuf::new(),
            dir: PathBuf::new(),
            size: 0,
            sha256: String::new(),
            cached_at: String::new(),
            verification_mode: String::new(),
            architectures: Vec::new(),
        }
    }
}

/// 部署事实包:缓存层把 bg-app 调 `bg_win32::apppackage` 需要的东西**一次给全**
/// (Main 硬要求①:装配根不需要回头再解析包)。字段与
/// `apppackage::Identity`/`InstallOptions` 的对应写在注释里,由装配根负责映射
/// (本 crate 不 import bg-win32 类型)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    /// `InstallOptions.package_path`:缓存里的 bundle **绝对路径**
    /// (apppackage.go:218-235 双验只认 .msixbundle/.appxbundle 绝对路径)
    pub bundle_path: PathBuf,
    /// `Identity.name`
    pub package_name: String,
    /// `Identity.family`(PackageFamilyName,回查匹配用,models.go:7)
    pub package_family: String,
    /// `Identity.publisher`(证书指纹,models.go:8)
    pub publisher: String,
    /// `Identity.app_id`(激活 AUMID 尾段,models.go:9)
    pub app_id: String,
    /// `InstallOptions.expected_version`:装后回查**版本全等**的期望值
    /// (service.go:304-315;空串=不校验,本层恒非空)
    pub expected_version: String,
    /// `InstallOptions.allow_downgrade`(→ `-ForceUpdateFromAnyVersion`,
    /// apppackage_script.go:148-150;降级受理闸与部署前复查询归 bg-app/脚本侧,
    /// §4.6——本层只如实传递调用方意志)
    pub allow_downgrade: bool,
    /// 核验链解出的架构列表(meta.json 同源)
    pub architectures: Vec<String>,
    /// verificationMode 字面量(manager.go:19):plan 只在**全链当场通过**后产出,
    /// 装配根可据此向 UI/日志声明可信级别
    pub verification_mode: String,
    /// 缓存账本原件(size/sha256 供部署前的轻量新鲜度复核)
    pub cached: CachedPackage,
}

/// 装后回查事实(由执行方回调产出,镜像 `apppackage::Package` 的判定所需字段;
/// 版本全等是成功判定唯一可靠信号,service.go:304-315)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployReport {
    /// 系统回查到的在册版本(非 framework、非资源包、身份全等之后的值)
    pub installed_version: String,
    /// 在册 PackageFullName(供后续卸载 TOCTOU 比对,service.go:167-186 语义)
    pub package_full_name: String,
}

/// 部署面回调接缝。**为什么用回调而不是直接调 bg_win32::apppackage**:见
/// [`Lease`] 文档(Main 裁决:bg-artifact 保持零系统调用;PowerShell 子进程、
/// 单槽位真租约、journal 票配对全在装配根)。缓存层职责是把关与收敛:
/// 租约活着、bundle 还是那块字节、回查版本全等——三条都过了才算装成。
pub trait Deployer {
    /// 执行 `Add-AppxPackage`(含装后 Get-AppxPackage 回查);实现方须在同一
    /// 调用序列里持 bg_win32 侧租约。返回**回查事实**,不是命令退出码。
    fn deploy(&mut self, plan: &InstallPlan) -> Result<DeployReport>;
}

/// 注销面回调(仅系统 `Remove-AppxPackage`;**绝不碰缓存**,service.go:166,348:
/// 「卸载当前用户的 NanaZip 注册(不动本地安装包缓存)」)。
pub trait Unregister {
    /// 返回真注销结果;「本来就没装」也应成功返回(hanxi 幂等 already-uninstalled
    /// 在 Go service 层预查询,service.go:167-186;百工由 apppackage 脚本侧
    /// alreadyUninstalled 标志承接,UninstallOutcome 同义)。
    fn unregister(&mut self) -> Result<()>;
}

// ---------------------------------------------------------------------------
// 形状白名单与摘要闸
// ---------------------------------------------------------------------------

/// 版本段形状闸 `^\d+\.\d+\.\d+\.\d+$`(hanxi remote.go:33 stableVersionRe;
/// manager.go:127-129 「版本号先过 stableVersionRe 白名单,杜绝路径注入」)。
///
/// **这一条 = 第一家(nanazip)的形制**,给"没有 spec 形制在手"的调用方兜底用
/// (`PackageCache::new` 的旧构造、`bg-modules/src/nanazip/mod.rs:101`)。
/// 通用面(缓存视图按 spec 建、装配根的装前/删前预检)走
/// [`check_version_shape_with`],段数从 `spec::MsixShape::tag_segments` 派生 ——
/// translucenttb 的 tag 是 `YYYY.N` 两段(hanxi `version/remote.go:49-50`),
/// 拿四段闸去量它会把整条版本线挡光(缺口 2,见
/// `crates/bg-modules/src/translucenttb/spec.rs` 头注第二节)。
pub fn check_version_shape(version: &str) -> Result<()> {
    check_version_shape_with(version, msix::PACKAGE_VERSION_SEGMENTS)
}

/// 形状闸的**段数派生版**。判据本身一字没松:每段必须非空且全是十进制数字,
/// 段数必须**恰好**等于声明值 —— 两段家族不会因为"改成宽松"就允许 `1.2.3.4.5`,
/// 更不会允许 `..`、绝对路径、盘符、斜杠任何形态进目录名(路径注入防线原样成立)。
///
/// 不复用 `msix::cache_dir_name`:它对不合形版本是「洗字符」(sanitize),
/// 而缓存层按任务口径要「拒」(reject)。判定循环单源在
/// [`msix::is_numeric_version_shape`](本层不再自带第二份同款函数)。
pub fn check_version_shape_with(version: &str, segments: usize) -> Result<()> {
    if !msix::is_numeric_version_shape(version, segments) {
        return Err(Error::Tx(format!(
            "非法版本号(非{}纯数字): {version:?}",
            msix::segments_word(segments)
        )));
    }
    Ok(())
}

/// sha256 摘要闸(hanxi remote.go:29,34:`sha256:` 前缀已由上游剥除,这里收
/// `^[0-9a-f]{64}$`;**缺位/非法即拒**,remote.go:49-58「该版本整体不入列」的
/// 缓存侧对应物)。接受 `sha256:` 前缀输入并剥掉(fetch 层 digest 双格式同源)。
fn check_sha256_shape(digest: &str) -> Result<String> {
    let hex = digest.strip_prefix("sha256:").unwrap_or(digest);
    // 判据 `^[0-9a-f]{64}$` 全仓只有 releaseinfo 一处定义(hanxi remote.go:29
    // sha256Re 口径),本层调它,不再内联第二份 hex 形状判定
    if !crate::releaseinfo::is_sha256_hex(hex) {
        return Err(Error::Tx(format!(
            "非法 sha256(需 64 位小写 hex): {digest:?}"
        )));
    }
    Ok(hex.to_string())
}

/// 算文件 sha256(小写 hex)。流式,64KiB 缓冲,与本仓 fetch.rs try_download 同构。
fn sha256_hex(path: &Path) -> Result<String> {
    use sha2::Digest as _;
    let mut f = std::fs::File::open(path).map_err(|e| Error::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| Error::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", sha2::Digest::finalize(h)))
}

/// 路径段安全审计:单段、非空、非 `.`/`..`、不含分隔符与冒号(封盘符与 NTFS
/// 数据流)。用于 module 名(spec.id 是 &'static str,理论可信,但缓存层不赌)。
fn check_segment(name: &str, what: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." {
        return Err(Error::Tx(format!("{what} 目录段非法: {name:?}")));
    }
    if name.contains('/') || name.contains('\\') || name.contains(':') {
        return Err(Error::Tx(format!(
            "{what} 目录段含路径分隔符(防路径注入): {name:?}"
        )));
    }
    Ok(())
}

/// 词法绝对化(不 resolve 符号链接、不加 `\\?\` 前缀——canonicalize 的 UNC
/// 前缀会污染 meta.json 并让 Add-AppxPackage 的 -Path 形态偏离 hanxi)。
fn absolute_lexical(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(p)
    }
}

/// Windows 路径比较大小写不敏感(盘符与路径段都可能出现大小写两种写法);
/// 其余平台字节比较。hanxi 用 filepath 字节比较,此处比 hanxi 宽——**有意放宽**:
/// 收紧会把自家刚写的 meta 判成越界,是假阳性而非安全收益;越界判定仍由
/// parent 段全等守住,不放松方向不变。
fn path_eq(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

// ---------------------------------------------------------------------------
// 极简清单扫描器(只为补 msix.rs 未做的 FileName↔架构配对与内层核验;
// 结构合法性 msix.rs 的 tokenize 已全量审过,这里是**第二遍定向收割**,
// 拒绝面与 msix.rs 同口径:双引号值、`&`/`<` 拒、命名空间前缀拒、DOCTYPE/CDATA 拒)
// ---------------------------------------------------------------------------

/// `Packages>Package` 一行(hanxi bundle.go:34-39 bundlePackage)。
#[derive(Debug, Clone, PartialEq, Eq)]
struct PackageEntryFacts {
    filename: String,
    arch: String,
    rtype: String,
    resource_id: String,
}

#[derive(Debug, Default, Clone)]
struct ManifestFacts {
    name: String,
    publisher: String,
    version: String,
    processor_arch: String,
    apps: Vec<String>,
    packages: Vec<PackageEntryFacts>,
}

/// 扫一份 Appx(Bundle)Manifest,收割 Identity / Packages>Package /
/// Applications>Application。**只收割,不裁决**——裁决在调用方。
///
/// 与 msix.rs 的分工:msix.rs 负责第一遍全量审(ZipSlip、声明尺寸、CRC、
/// Identity 完备性、四段号、架构与 app 收集);本函数第二遍只为拿到
/// `Package@FileName/Architecture` 配对(inspect_bundle 不吐,见其文档
/// 「不做的」清单),内层核验同时用它解内层 AppxManifest.xml。
fn scan_manifest(data: &[u8], ctx: &str) -> Result<ManifestFacts> {
    let src =
        std::str::from_utf8(data).map_err(|_| Error::Tx(format!("清单 {ctx} 不是合法 UTF-8")))?;
    let mut facts = ManifestFacts::default();
    let mut stack: Vec<&str> = Vec::new();
    let mut identities = 0usize;
    let mut seen_element = false;
    let mut i = 0usize;
    let bytes = src.as_bytes();
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        // 特殊标记:`<!--` 允许且必须闭合;`<!DOCTYPE`/`<![CDATA[`/其余 `<!` 一律拒
        // (封实体注入/XXE,msix.rs 同口径);`<?xml` 只许出现在文首,其余 PI 拒。
        if src[i..].starts_with("<!--") {
            let end = src[i + 4..]
                .find("-->")
                .ok_or_else(|| Error::Tx(format!("清单 {ctx} 注释未闭合")))?;
            i += 4 + end + 3;
            continue;
        }
        if src[i..].starts_with("<?") {
            // `<?xml` 只许在首个元素之前(msix.rs 同口径:非声明 PI 拒)
            if !src[i..].starts_with("<?xml") || seen_element {
                return Err(Error::Tx(format!("清单 {ctx} 含非预期 PI")));
            }
            let end = src[i..]
                .find("?>")
                .ok_or_else(|| Error::Tx(format!("清单 {ctx} PI 未闭合")))?;
            i += end + 2;
            continue;
        }
        if src[i..].starts_with("<!") {
            return Err(Error::Tx(format!("清单 {ctx} 含 DOCTYPE/CDATA 形态,拒")));
        }
        // 标签边界:引号感知地找 '>'
        let mut j = i + 1;
        let mut in_q = false;
        while j < bytes.len() {
            match bytes[j] {
                b'"' => in_q = !in_q,
                b'>' if !in_q => break,
                _ => {}
            }
            j += 1;
        }
        if j >= bytes.len() {
            return Err(Error::Tx(format!("清单 {ctx} 标签未闭合(截断)")));
        }
        let inner = &src[i + 1..j];
        if let Some(close) = inner.strip_prefix('/') {
            let name = close.trim();
            if name.is_empty() {
                return Err(Error::Tx(format!("清单 {ctx} 空闭合标签")));
            }
            let open = stack
                .pop()
                .ok_or_else(|| Error::Tx(format!("清单 {ctx} 闭合标签失配: </{name}>")))?;
            if open != name {
                return Err(Error::Tx(format!("清单 {ctx} 闭合标签失配: {open}")));
            }
            i = j + 1;
            continue;
        }
        let self_closing = inner.ends_with('/');
        let body = if self_closing {
            &inner[..inner.len() - 1]
        } else {
            inner
        };
        // 标签名
        let mut t = body.trim_start();
        let name_end = t
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(t.len());
        let tag = &t[..name_end];
        if tag.is_empty()
            || !tag
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        {
            return Err(Error::Tx(format!("清单 {ctx} 标签名非法: {tag:?}")));
        }
        if tag.contains(':') {
            return Err(Error::Tx(format!("清单 {ctx} 元素名含命名空间前缀: {tag}")));
        }
        // 属性表
        t = &t[name_end..];
        let mut attrs: Vec<(&str, &str)> = Vec::new();
        loop {
            t = t.trim_start();
            if t.is_empty() {
                break;
            }
            let a_end = t
                .find(|c: char| c.is_whitespace() || c == '=' || c == '>')
                .unwrap_or(t.len());
            let an = &t[..a_end];
            if an.is_empty() {
                return Err(Error::Tx(format!("清单 {ctx} 属性名为空")));
            }
            if !(an == "xmlns" || an.starts_with("xmlns:")) && an.contains(':') {
                return Err(Error::Tx(format!("清单 {ctx} 属性名含命名空间前缀: {an}")));
            }
            t = &t[a_end..];
            t = t.trim_start();
            let Some(rest) = t.strip_prefix('=') else {
                return Err(Error::Tx(format!("清单 {ctx} 属性缺 '=': {an}")));
            };
            let rest = rest.trim_start();
            let Some(rv) = rest.strip_prefix('"') else {
                return Err(Error::Tx(format!("清单 {ctx} 属性值必须是双引号: {an}")));
            };
            let v_end = rv
                .find('"')
                .ok_or_else(|| Error::Tx(format!("清单 {ctx} 属性值引号未闭合: {an}")))?;
            let val = &rv[..v_end];
            if val.contains('&') || val.contains('<') {
                return Err(Error::Tx(format!(
                    "清单 {ctx} 属性值含实体/裸尖角号(不解实体就没有确定语义): {an}"
                )));
            }
            if an != "xmlns" && !an.starts_with("xmlns:") {
                attrs.push((an, val));
            }
            t = &rv[v_end + 1..];
        }
        // —— 收割 ——
        let parent: Vec<&str> = stack.clone();
        if tag == "Identity" && parent.as_slice() == ["Package"] {
            identities += 1;
            if identities > 1 {
                return Err(Error::Tx(format!("清单 {ctx} Identity 多于一个")));
            }
            facts.name = pick_attr(&attrs, "Name", ctx)?.to_string();
            facts.publisher = pick_attr(&attrs, "Publisher", ctx)?.to_string();
            facts.version = pick_attr(&attrs, "Version", ctx)?.to_string();
            facts.processor_arch = attr_or(&attrs, &["ProcessorArchitecture", "ARCH"])
                .unwrap_or_default()
                .to_lowercase();
        }
        if tag == "Package" && parent.as_slice() == ["Package", "Packages"] {
            let filename = attr_or(&attrs, &["FileName", "URI"])
                .ok_or_else(|| {
                    Error::Tx(format!(
                        "清单 {ctx}: Packages>Package 缺 FileName/URI 属性(不可猜名,bundle.go:116)"
                    ))
                })?
                .to_string();
            facts.packages.push(PackageEntryFacts {
                filename,
                arch: attr_or(&attrs, &["Architecture", "ARCH"])
                    .unwrap_or_default()
                    .to_lowercase(),
                rtype: attr_or(&attrs, &["Type"]).unwrap_or_default().to_string(),
                resource_id: attr_or(&attrs, &["ResourceId", "ResourceID"])
                    .unwrap_or_default()
                    .to_string(),
            });
        }
        if tag == "Application" && parent.as_slice() == ["Package", "Applications"] {
            if let Some(id) = attr_or(&attrs, &["Id"]) {
                facts.apps.push(id.to_string());
            }
        }
        seen_element = true;
        if !self_closing {
            stack.push(tag);
        }
        i = j + 1;
    }
    if !stack.is_empty() {
        return Err(Error::Tx(format!("清单 {ctx} 标签失配(栈非空)")));
    }
    if identities == 0 {
        return Err(Error::Tx(format!("清单 {ctx} 缺 Identity")));
    }
    Ok(facts)
}

fn attr_or<'a>(attrs: &[(&'a str, &'a str)], keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        for (an, av) in attrs {
            if an == k && !av.is_empty() {
                return Some(av);
            }
        }
    }
    None
}

fn pick_attr<'a>(attrs: &[(&'a str, &'a str)], key: &str, ctx: &str) -> Result<&'a str> {
    attrs
        .iter()
        .find(|(an, av)| *an == key && !av.is_empty())
        .map(|(_, av)| *av)
        .ok_or_else(|| Error::Tx(format!("清单 {ctx} Identity 缺属性 {key}")))
}

/// 清单条目名归一(与 msix.rs inspect_bundle 的定位口径同款:反斜杠归一、
/// 小写、剥 `./` 前缀),用于 FileName → zip 条目查找(hanxi bundle.go:113
/// `entries[strings.ToLower(filepath.ToSlash(filepath.Clean(pkg.FileName)))]`)。
fn norm_entry_key(name: &str) -> String {
    let mut s = name.replace('\\', "/").to_lowercase();
    while let Some(t) = s.strip_prefix("./") {
        s = t.to_string();
    }
    s
}

// ---------------------------------------------------------------------------
// 双层核验全链
// ---------------------------------------------------------------------------

/// verificationMode 里 `bundle-identity + app-manifest + architecture + zip-crc`
/// 的**完整**双层链(本缓存层的核心;msix.rs 只做了外层,其文档「不做的」两项
/// 在此补齐,不改 msix.rs):
///
/// 1. [`msix::inspect_bundle`] —— 外层 ZipSlip/尺寸/条目重复闸、外层清单完备性、
///    全条目 CRC 回读(manager.go:19 的 zip-crc 段);
/// 2. 外层身份钉死(hanxi bundle.go:92-95 用常量硬比;msix.rs 只吐事实,
///    钉值在本层,期望值来自 `spec::PackageIdentity`,TASKS-NANAZIP §2 表);
/// 3. `Packages>Package[Type=application ∧ ResourceId==""]` 逐条:
///    Package@FileName 条目必须存在(bundle.go:111-115,「不可猜名」bundle.go:116),
///    随后**内层嵌套核验**(bundle.go:135-177):内层必含且仅含一个根级
///    AppxManifest.xml(重名即拒)、身份三元组与外层期望**全等**、
///    ProcessorArchitecture 与外层声明一致(`neutral` 除外,bundle.go:170-173)、
///    Applications 必含 main_app_id(bundle.go:174-177);
/// 4. 架构闸前置(bundle.go:121-123):本机无兼容架构直接拒——绝不把不兼容包
///    交给部署栈去撞 `0x80073CF3` 迷惑文案(TASKS-NANAZIP §3)。
///
/// 失败全部是带中文原因的 `Error::Tx`,逐门可读;绝不返回半截身份。
pub fn verify_bundle_chain(
    bundle: &Path,
    version: &str,
    identity: &PackageIdentity,
) -> Result<BundleIdentity> {
    verify_bundle_chain_shape(
        bundle,
        version,
        version,
        identity,
        msix::PACKAGE_VERSION_SEGMENTS,
    )
}

/// 形制派生版的**双层核验全链**(判据与 [`verify_bundle_chain`] 逐条相同,只是两个
/// 版本口径按声明分开):
/// - `version`:缓存目录段名 = 上游 tag 原值(第二段家族的账上就存这个,版本表直显它);
/// - `pkg_version`:Bundle 清单 `Identity@Version` 的期望值 = `msix::package_version(version, tag_segments)`
///   (translucenttb 的 `2026.4` 在清单里写作 `2026.4.0.0`,实测三渠道互证,见
///   `bg-modules/src/translucenttb/facts.rs::REGISTRY_VERSION_SUFFIX` 注)；
/// - `tag_segments`:`version` 自己要过的形状闸段数。
///
/// 第一家两者同值、段数同为 4 ⇒ 逐字等价于旧行为(含错误文案)。
/// **身份钉死这条防线没有被放宽**:清单版本仍然必须与期望值严格全等,
/// 归一只发生在"期望值怎么算"这一步。
pub fn verify_bundle_chain_shape(
    bundle: &Path,
    version: &str,
    pkg_version: &str,
    identity: &PackageIdentity,
    tag_segments: usize,
) -> Result<BundleIdentity> {
    check_version_shape_with(version, tag_segments)?;
    let bi = msix::inspect_bundle(bundle)?;
    // —— 外层身份钉死(bundle.go:92-95)——
    if bi.name != identity.package_name
        || bi.publisher != identity.publisher
        || bi.version != pkg_version
    {
        return Err(Error::Tx(format!(
            "Bundle 身份不匹配: {} {} {}(期望 {} {} {})",
            bi.name,
            bi.publisher,
            bi.version,
            identity.package_name,
            identity.publisher,
            pkg_version
        )));
    }
    if !bi.app_ids.iter().any(|a| a == &identity.main_app_id) {
        return Err(Error::Tx(format!(
            "Bundle 清单缺应用 {}",
            identity.main_app_id
        )));
    }
    // —— 第二遍:收割 Package@FileName ↔ 架构配对,逐条内层核验 ——
    let file = std::fs::File::open(bundle).map_err(|e| Error::Io {
        path: bundle.to_path_buf(),
        source: e,
    })?;
    let mut ar = zip::ZipArchive::new(file).map_err(|e| Error::Tx(format!("zip 打开失败: {e}")))?;
    let mut key_idx: HashMap<String, usize> = HashMap::new();
    let mut manifest_key: Option<usize> = None;
    for k in 0..ar.len() {
        let name = ar
            .by_index(k)
            .map(|f| f.name().to_string())
            .map_err(|e| Error::Tx(format!("zip 条目读取失败: {e}")))?;
        let nk = norm_entry_key(&name);
        key_idx.insert(nk.clone(), k);
        if nk == "appxmetadata/appxbundlemanifest.xml" || nk == "appxbundlemanifest.xml" {
            manifest_key = Some(k);
        }
    }
    // inspect_bundle 已保证清单存在且 ≤2MiB 可读;这里重读同条目做配对收割。
    let mk = manifest_key.ok_or_else(|| Error::Tx("Bundle 缺 AppxBundleManifest.xml".into()))?;
    let manifest_bytes = read_zip_capped(&mut ar, mk, MAX_MANIFEST_SIZE, "AppxBundleManifest.xml")?;
    let facts = scan_manifest(&manifest_bytes, "AppxBundleManifest.xml")?;
    for pkg in &facts.packages {
        // hanxi bundle.go:99:只核 application 型且非资源包(ResourceId 空)
        if !pkg.rtype.eq_ignore_ascii_case("application") || !pkg.resource_id.is_empty() {
            continue;
        }
        let arch = if pkg.arch.is_empty() {
            "neutral"
        } else {
            pkg.arch.as_str()
        };
        let key = norm_entry_key(&pkg.filename);
        let idx = *key_idx
            .get(&key)
            .ok_or_else(|| Error::Tx(format!("Bundle 缺少内部包 {}", pkg.filename)))?;
        let inner_bytes = read_zip_capped(&mut ar, idx, MAX_INNER_ENTRY_SIZE, &pkg.filename)?;
        // 内层清单版本同样是**包注册形制**(外层/内层同源同值),所以比对用的是
        // `pkg_version` 而不是缓存段名 `version`(第一家两者同值 ⇒ 零变化)。
        verify_inner_package(&inner_bytes, &pkg.filename, arch, pkg_version, identity)?;
    }
    // —— 架构闸前置(bundle.go:121-123;判定口径见 msix::matches_local_arch,
    // hanxi 打印 runtime.GOARCH,此处打 std::env::consts::ARCH,同语义跨平台)——
    if !msix::matches_local_arch(&bi.architectures) {
        return Err(Error::Tx(format!(
            "Bundle 不支持当前架构 {},可用架构: {}",
            std::env::consts::ARCH,
            bi.architectures.join(", ")
        )));
    }
    Ok(bi)
}

/// 内层 msix 嵌套核验(hanxi bundle.go:135-177 的 Rust 平移,出处逐项):
/// - 根级 AppxManifest.xml:大小写不敏感、**重名即拒**(bundle.go:143-149);
///   缺失即拒(bundle.go:151-153);读取 2MiB 上限(bundle.go:169);
/// - 身份三元组与期望全等(bundle.go:161-164「内部 MSIX 身份不匹配」);
/// - ProcessorArchitecture == 外层声明架构,`neutral` 免检(bundle.go:170-173
///   「内部 MSIX 架构不匹配」);
/// - Applications 必含 main_app_id(bundle.go:174-177「内部 MSIX 缺少应用」)。
///
/// 内层字节不过内层 ZipSlip 审计(条目不解包落位,只定位清单;hanxi 同口径,
/// 且外层 CRC 已保证内层字节与可信源一致)。内层条目数上限是百工新增
/// (理由见 MAX_INNER_ENTRIES 注释)。
fn verify_inner_package(
    data: &[u8],
    entry_name: &str,
    expected_arch: &str,
    expected_version: &str,
    identity: &PackageIdentity,
) -> Result<()> {
    let mut inner = zip::ZipArchive::new(Cursor::new(data))
        .map_err(|e| Error::Tx(format!("打开内部 MSIX {entry_name}: {e}")))?;
    if inner.len() > MAX_INNER_ENTRIES {
        return Err(Error::Tx(format!(
            "内部 MSIX {entry_name} 条目异常多: {}",
            inner.len()
        )));
    }
    let mut manifest_idx: Option<usize> = None;
    for k in 0..inner.len() {
        let name = inner
            .by_index(k)
            .map(|f| f.name().to_string())
            .map_err(|e| Error::Tx(format!("内部 MSIX {entry_name} 条目读取失败: {e}")))?;
        if norm_entry_key(&name) == "appxmanifest.xml" {
            if manifest_idx.is_some() {
                return Err(Error::Tx(format!(
                    "内部 MSIX {entry_name} 包含重复 AppxManifest.xml"
                )));
            }
            manifest_idx = Some(k);
        }
    }
    let mi = manifest_idx
        .ok_or_else(|| Error::Tx(format!("内部 MSIX {entry_name} 缺少 AppxManifest.xml")))?;
    let md = read_zip_capped(&mut inner, mi, MAX_MANIFEST_SIZE, "AppxManifest.xml")?;
    let facts = scan_manifest(&md, "AppxManifest.xml")?;
    if facts.name != identity.package_name
        || facts.publisher != identity.publisher
        || facts.version != expected_version
    {
        return Err(Error::Tx(format!(
            "内部 MSIX 身份不匹配: {} {} {}",
            facts.name, facts.publisher, facts.version
        )));
    }
    if expected_arch != "neutral" && !facts.processor_arch.eq_ignore_ascii_case(expected_arch) {
        return Err(Error::Tx(format!(
            "内部 MSIX 架构不匹配: {} != {}",
            facts.processor_arch, expected_arch
        )));
    }
    if !facts.apps.iter().any(|a| a == &identity.main_app_id) {
        return Err(Error::Tx(format!(
            "内部 MSIX 缺少应用 {}",
            identity.main_app_id
        )));
    }
    Ok(())
}

/// 读 zip 条目,声明与实读双封顶(msix::read_capped 是私有函数,同款逻辑在此
/// 自带——口径 hanxi bundle.go:179-187:先查 UncompressedSize64 > limit,再限读
/// limit+1 验实读;zip crate 在 read 收尾处校验 CRC32)。
fn read_zip_capped<R: Read + std::io::Seek>(
    ar: &mut zip::ZipArchive<R>,
    idx: usize,
    limit: u64,
    what: &str,
) -> Result<Vec<u8>> {
    let mut f = ar
        .by_index(idx)
        .map_err(|e| Error::Tx(format!("zip 条目 {what} 打开失败: {e}")))?;
    // zip 2.6 的 ZipFile::size() 即 uncompressed 声明值(msix.rs:128 同款读法,
    // 注释钉着 read.rs:1713;无 uncompressed_size() 方法,别另发明声明值读取)
    if f.size() > limit {
        return Err(Error::Tx(format!(
            "zip 条目 {what} 声明超限: {} > {limit}",
            f.size()
        )));
    }
    let mut buf = Vec::new();
    std::io::Read::by_ref(&mut f)
        .take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| Error::Tx(format!("zip 条目 {what} 读取失败: {e}")))?;
    if buf.len() as u64 > limit {
        return Err(Error::Tx(format!("zip 条目 {what} 实读超限: > {limit}")));
    }
    Ok(buf)
}

// ---------------------------------------------------------------------------
// PackageCache
// ---------------------------------------------------------------------------

/// `versions/<module>/packages/` 缓存视图(hanxi manager.go:23-26 Manager 的
/// Rust 对应物;client/下载段不在本层——下载归 fetch,15min 超时谱 manager.go:32
/// 由 fetch 侧镜像)。
pub struct PackageCache {
    root: PathBuf,
    /// 本缓存根的共享单槽(同根同槽,见 [`Slot::shared_for`])
    slot: Arc<Slot>,
    /// 本缓存根的**形制闸参数**(`None` = 第一家旧构造:四段 tag + `NanaZip_*` 精确名;
    /// `Some` = 由 spec 声明派生,见 [`PackageCache::with_shape`])
    shape: Option<crate::spec::MsixShape>,
}

impl Clone for PackageCache {
    /// Clone 共享同一单槽(hanxi service 单例上的 holder 同构)。
    /// 与 [`PackageCache::new`] 一样,槽的标识是**缓存根**:同根的 `new()` 与
    /// Clone 拿到的是同一把槽,互斥与租约防伪都认得(bg-app 可以随意按目录重建
    /// 视图,不需要供一个单例);不同根互不相识。
    fn clone(&self) -> Self {
        Self {
            root: self.root.clone(),
            slot: Arc::clone(&self.slot),
            shape: self.shape.clone(),
        }
    }
}

/// commit 的期望事实(下载层已核过 sha256+size,缓存层**再核一遍**——
/// hanxi manager.go:154-166 同序:verify-size → verify-sha256 → verify-bundle)。
#[derive(Debug, Clone)]
pub struct ExpectedAsset {
    /// 远端声明的字节数(manager.go:154-158「下载大小不匹配:期望 %d,实际 %d」)
    pub size: u64,
    /// GitHub 资产 digest 剥前缀后的 sha256(remote.go:29,34)
    pub sha256: String,
}

impl PackageCache {
    /// root = versions_dir/<module>/packages(hanxi manager.go:31 以 versions 根
    /// 派生 cacheRoot;nanazip 的 module = spec.id = "nanazip")。
    ///
    /// **旧构造 = 第一家形制**(四段 tag + `NanaZip_<ver>.msixbundle` 精确名),
    /// 行为与本文件改造前逐字相同。装配根**不该**再用它:包渠道的形制由 spec 声明,
    /// 请用 [`PackageCache::with_shape`](拿 `spec.asset.msix_shape()`),否则第二家
    /// 包渠道会在自己家门口拿到"版本不合形/资产名不符"这种指错地方的拒语。
    pub fn new(versions_dir: &Path, module: &str) -> Result<Self> {
        check_segment(module, "模块目录段")?;
        let root = versions_dir.join(module).join("packages");
        let slot = Slot::shared_for(&root);
        Ok(Self {
            root,
            slot,
            shape: None,
        })
    }

    /// **按 spec 声明的形制**建缓存视图(通用面入口):同一根、同一把槽(槽标识仍是
    /// 缓存根,见 [`Slot::shared_for`]),只是形状闸段数与精确名派生换了来源。
    /// 第一家填的形制(`Msix`,四段 + 带版本位的 pattern)派生出的段名/精确名/包版本
    /// 与 [`PackageCache::new`] 逐字相同 ⇒ 零差异(判据:
    /// `bg-app/tests/msix_orchestration.rs::asset_name_follows_each_families_shape`)。
    pub fn with_shape(
        versions_dir: &Path,
        module: &str,
        shape: crate::spec::MsixShape,
    ) -> Result<Self> {
        let mut me = Self::new(versions_dir, module)?;
        me.shape = Some(shape);
        Ok(me)
    }

    /// 本缓存根的 tag 段数(未声明形制 = 现状四段)。
    fn tag_segments(&self) -> usize {
        self.shape
            .as_ref()
            .map_or(msix::PACKAGE_VERSION_SEGMENTS, |s| s.tag_segments)
    }

    /// 本缓存根的版本形状闸(路径注入防线;段数按声明)。
    fn check_shape(&self, version: &str) -> Result<()> {
        check_version_shape_with(version, self.tag_segments())
    }

    /// 期望资产名(精确名闸读的就是它)。
    /// - 未声明形制 → 旧口径 `msix::expected_asset_name`(第一家,原样);
    /// - 已声明 → 从 `spec` 的 pattern 派生;派生不出唯一名(两个以上 `*`)= **拒**,
    ///   不许拿猜出来的文件名去过闸。
    fn expected_asset(&self, version: &str) -> Result<String> {
        match &self.shape {
            None => Ok(msix::expected_asset_name(version)),
            Some(s) => msix::expected_asset_name_from(&s.asset_pattern, version).ok_or_else(|| {
                Error::Tx(format!(
                    "资产形制声明不合用:pattern {:?} 有多个 `*`,派生不出唯一精确名(拒收,不猜名)",
                    s.asset_pattern
                ))
            }),
        }
    }

    /// 账上 tag → 包注册/清单里的四段版本(第一家同值;第二段家族右侧补零)。
    fn package_version(&self, version: &str) -> String {
        msix::package_version(version, self.tag_segments())
    }

    /// 双层核验全链的形制档:缓存段名过本根的形状闸,Bundle 清单版本过**补齐后的**期望值。
    fn verify_bundle(
        &self,
        bundle: &Path,
        version: &str,
        identity: &PackageIdentity,
    ) -> Result<BundleIdentity> {
        let pkg_version = self.package_version(version);
        verify_bundle_chain_shape(bundle, version, &pkg_version, identity, self.tag_segments())
    }

    /// 缓存根(只读展示用;UI 的「删缓存」按钮旁该告诉用户包躺在哪)。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 取包操作租约(Install/Uninstall/RemoveCache 共用一把槽)。bg-app 安装链:
    /// `lease(Install)` → fetch 下载 → `commit` → `plan_install` → `deploy`;
    /// 卸载链:`lease(Uninstall)` → `unregister`。冲突文案点名在途操作
    /// (hanxi service.go:223-234,43-49)。
    pub fn lease(&self, kind: OpKind) -> Result<Lease> {
        Lease::acquire(&self.slot, kind)
    }

    /// 只读凭证(list_cached 内部用;对外暴露给装配根做「刷新版本表前先探一眼」)。
    pub fn lease_read_only(&self) -> Result<Lease> {
        Lease::acquire_read_only(&self.slot)
    }

    /// 当前在途包操作(供 UI 灰按钮与文案「正在执行 X」,hanxi service.go:214 口径)。
    pub fn active_op(&self) -> Option<OpKind> {
        let cur = self.slot.cur.load(Ordering::SeqCst);
        (cur != usize::MAX).then(|| decode_kind(cur))
    }

    fn version_dir(&self, version: &str) -> Result<PathBuf> {
        self.check_shape(version)?;
        Ok(self.root.join(version))
    }

    /// 唯一 staging 目录名:`.installing-<ver>-<纳秒>-<pid>`。
    /// hanxi 用 `os.MkdirTemp(cacheRoot, ".installing-"+version+"-")` 拿随机后缀
    /// (manager.go:142);std 无 MkdirTemp,**hanxi 未实现面,百工新增**:纳秒+pid
    /// 组合足以让并发/先后 attempt 互不撞名(缓存层并发已被单槽租约串行化,
    /// 后缀只防同进程重试残留)。
    fn staging_dir(&self, version: &str) -> Result<PathBuf> {
        self.check_shape(version)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Ok(self.root.join(format!(
            "{STAGING_PREFIX}{version}-{nanos:x}-{}",
            std::process::id()
        )))
    }

    /// **原子提交**把一份已下载的原包收进可信缓存(hanxi EnsureCachedContext
    /// manager.go:111-196 的核验+提交段;下载段归 fetch,由调用方先行完成并
    /// 把落盘路径交进来)。全程持租约(写路径),阶段边界查取消/stale:
    ///
    /// 1. 版本形状闸(路径注入防线,manager.go:127-129);
    /// 2. sha256 形状闸(remote.go:29,34;非法摘要不进缓存);
    /// 3. 资产名必须等于**本根形制派生出的精确名**([`PackageCache::expected_asset`]:
    ///    旧构造走 `msix::expected_asset_name(version)`,按 spec 建的根走
    ///    `msix::expected_asset_name_from(pattern, version)`)
    ///    (remote.go:172-178「精确名匹配」,`.xml`/`_Binaries.zip`/`NanaZipPreview_*`
    ///    等旁系资产到这一步就断;translucenttb 的恒定名 `bundle.msixbundle` 则要求
    ///    **逐字等于声明名**,同一 release 并列的便携 zip/`.appinstaller`/`*.appx` 照样断);
    /// 4. staging `.installing-<ver>-*` 落子副本(源文件**不动**,成功后也不删——
    ///    与 hanxi 直接下到 staging 的差异:我们的下载端是 fetch 的通用
    ///    `.part`→rename,不能强求它下进缓存 staging);
    /// 5. verify-size → verify-sha256 → [`verify_bundle_chain`] 全链(双层核验,
    ///    架构闸在最里层前置;manager.go:154-167);
    /// 6. `Architectures` 写入 meta.json(manager.go:180;路径字段写 **final** 位置,
    ///    与 hanxi 一致:先写 meta 再 rename);
    /// 7. `RemoveAll(final)` + `rename(staging → final)` 原子提交(manager.go:188-193);
    ///    任何失败路径:staging 删除、final 分毫未动。
    pub fn commit(
        &self,
        version: &str,
        source: &Path,
        expect: &ExpectedAsset,
        identity: &PackageIdentity,
        lease: &Lease,
    ) -> Result<CachedPackage> {
        lease.check_live()?;
        if !lease.belongs_to(&self.slot) {
            return Err(Error::Tx("租约不属于本缓存根(单槽防伪)".into()));
        }
        if lease.is_read_only() || lease.kind() != OpKind::Install {
            return Err(Error::Tx(format!(
                "缓存写入需要 Install 写租约,当前租约: {}{}",
                lease.kind().as_str(),
                if lease.is_read_only() { "(只读)" } else { "" }
            )));
        }
        self.check_shape(version)?;
        let sha = check_sha256_shape(&expect.sha256)?;
        let asset = self.expected_asset(version)?;
        let src_name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if src_name != asset {
            return Err(Error::Tx(format!(
                "资产名不符精确名闸: {src_name:?} != {asset:?}(remote.go:172-178)"
            )));
        }
        std::fs::create_dir_all(&self.root).map_err(|e| Error::Io {
            path: self.root.clone(),
            source: e,
        })?;
        let staging = self.staging_dir(version)?;
        std::fs::create_dir_all(&staging).map_err(|e| Error::Io {
            path: staging.clone(),
            source: e,
        })?;

        let built = (|| -> Result<CachedPackage> {
            let staged_bundle = staging.join(&asset);
            std::fs::copy(source, &staged_bundle).map_err(|e| Error::Io {
                path: staged_bundle.clone(),
                source: e,
            })?;
            // verify-size(manager.go:154-159)
            let info = std::fs::metadata(&staged_bundle).map_err(|e| Error::Io {
                path: staged_bundle.clone(),
                source: e,
            })?;
            if info.len() != expect.size {
                return Err(Error::Tx(format!(
                    "下载大小不匹配: 期望 {}, 实际 {}",
                    expect.size,
                    info.len()
                )));
            }
            // verify-sha256(manager.go:161-163)
            lease.check_live()?;
            let got = sha256_hex(&staged_bundle)?;
            if !got.eq_ignore_ascii_case(&sha) {
                return Err(Error::DigestMismatch {
                    expect: sha.clone(),
                    got,
                });
            }
            // verify-bundle:双层核验全链(manager.go:165-167)
            lease.check_live()?;
            let bi = self.verify_bundle(&staged_bundle, version, identity)?;
            // meta.json 进 staging,路径字段写 final(hanxi manager.go:177-183)
            let final_dir = absolute_lexical(&self.version_dir(version)?);
            let meta = CachedPackage {
                version: version.to_string(),
                path: final_dir.join(&asset),
                dir: final_dir.clone(),
                size: expect.size,
                sha256: sha.clone(),
                cached_at: now_rfc3339(),
                verification_mode: VERIFICATION_MODE.to_string(),
                architectures: bi.architectures.clone(),
            };
            bg_kernel::jsonstore::save_json(&staging.join("meta.json"), &meta)
                .map_err(|e| Error::Tx(format!("写 meta.json 失败: {e}")))?;
            // 原子提交:RemoveAll(final) + rename(staging→final)(manager.go:188-193)
            lease.check_live()?;
            let final_dir_raw = self.version_dir(version)?;
            let _ = std::fs::remove_dir_all(&final_dir_raw);
            std::fs::rename(&staging, &final_dir_raw).map_err(|e| Error::Io {
                path: final_dir_raw.clone(),
                source: e,
            })?;
            Ok(meta)
        })();
        if built.is_err() {
            // 失败:staging 整体抹掉(defer os.RemoveAll(staging) 同构,manager.go:143)
            let _ = std::fs::remove_dir_all(&staging);
        }
        built
    }

    /// 缓存清单(hanxi ListCached manager.go:40-52):逐条 read_and_verify,
    /// **任一不过静默跳过该条**(宁缺毋假,manager.go:49-51 err==nil 才入列);
    /// 非目录、目录名不合形状白名单(含 `.installing-*` 残体)一律不进枚举
    /// (manager.go:44-46)。结果按版本降序(manager.go:52 sort)。
    ///
    /// 与 hanxi 的差异:枚举前抢一眼租约——有包操作在途就整体拒
    /// (**百工新增**,理由见 `Lease::acquire_read_only`:复验链含重 IO,
    /// 与 commit 的 rename/RemoveAll 并发会读到半截目录;hanxi 的 ListCached
    /// 无租约,靠文件系统原子性容忍,百工的链更长不容忍)。
    pub fn list_cached(&self, identity: &PackageIdentity) -> Result<Vec<CachedPackage>> {
        let _ro = self.lease_read_only()?;
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return Ok(out); // 目录不存在 = 空清单(hanxi manager.go:42-45 IsNotExist → nil)
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !e.path().is_dir() || self.check_shape(&name).is_err() {
                continue;
            }
            // 静默跳过失败条目:原因留在本层不外溢(manager.go:48-51)
            if let Ok(cached) = self.read_and_verify(&name, identity) {
                out.push(cached);
            }
        }
        out.sort_by(|a, b| {
            Version::parse(&b.version)
                .cmp(&Version::parse(&a.version))
                .then_with(|| b.version.cmp(&a.version))
        });
        Ok(out)
    }

    /// 单条复验(hanxi readAndVerifyCached manager.go:170-198 同款全链;
    /// 与 list_cached 不同,这里**逐门报错**——调用方要给用户可读原因):
    ///
    /// 1. 版本形状闸(防目录名注入;hanxi 靠上游白名单,本层直接对外,自带);
    /// 2. meta.json 可读可解析;
    /// 3. version 字段 == 目录名 且 verification_mode **逐字等于** manager.go:19
    ///    字面量(清单外不算可信,manager.go:175-177;两门分开报错,hanxi 合成
    ///    「缓存元数据不匹配」一条,百工按任务口径拆细,宁细毋糊);
    /// 4. path 非空(manager.go:178-180「缓存缺少 Bundle 路径」);
    /// 5. dir 字段 == 本目录、path 的词法父目录 == dir,否则
    ///    「缓存 Bundle 路径越界」(manager.go:181-188;dir 字段比对是**比 hanxi
    ///    更严**的一道,百工新增:meta 是磁盘上的信任边界);
    /// 6. 文件存在、普通文件、size 全等(manager.go:189-192);
    /// 7. sha256 全等(manager.go:193-195);
    /// 8. verify_bundle_chain **当场重跑**(manager.go:196-198:hanxi 复验也全链
    ///    重跑 inspectBundle;百工的链含内层嵌套核验与架构闸,同款前置);
    /// 9. 返回体的 architectures/path/dir 以**当场核验结果**覆盖 meta 旧值
    ///    (manager.go:206-207 `cached.Architectures = architectures`)。
    pub fn read_and_verify(
        &self,
        version: &str,
        identity: &PackageIdentity,
    ) -> Result<CachedPackage> {
        let dir = self.version_dir(version)?;
        let meta_file = dir.join("meta.json");
        let raw = std::fs::read(&meta_file).map_err(|e| Error::Io {
            path: meta_file.clone(),
            source: e,
        })?;
        let mut cached: CachedPackage = serde_json::from_slice(&raw)
            .map_err(|e| Error::Tx(format!("缓存 meta.json 解析失败: {e}")))?;
        if cached.version != version {
            return Err(Error::Tx(format!(
                "缓存元数据版本不符: meta={} 目录={version}",
                cached.version
            )));
        }
        if cached.verification_mode != VERIFICATION_MODE {
            return Err(Error::Tx(format!(
                "缓存核验模式不符: {:?}(可信清单要求 {VERIFICATION_MODE:?})",
                cached.verification_mode
            )));
        }
        if cached.path.as_os_str().is_empty() {
            return Err(Error::Tx("缓存缺少 Bundle 路径".into()));
        }
        let clean_dir = absolute_lexical(&dir);
        let clean_path = absolute_lexical(&cached.path);
        if !path_eq(&absolute_lexical(&cached.dir), &clean_dir)
            || clean_path
                .parent()
                .map(|p| !path_eq(p, &clean_dir))
                .unwrap_or(true)
        {
            return Err(Error::Tx("缓存 Bundle 路径越界".into()));
        }
        let info =
            std::fs::metadata(&clean_path).map_err(|_| Error::Tx("缓存 Bundle 文件无效".into()))?;
        if !info.is_file() {
            return Err(Error::Tx("缓存 Bundle 文件无效(不是普通文件)".into()));
        }
        if info.len() != cached.size {
            return Err(Error::Tx(format!(
                "缓存 Bundle 大小不符: meta={} 磁盘={}",
                cached.size,
                info.len()
            )));
        }
        let got = sha256_hex(&clean_path)?;
        if !got.eq_ignore_ascii_case(&cached.sha256) {
            return Err(Error::DigestMismatch {
                expect: cached.sha256.clone(),
                got,
            });
        }
        let bi = self.verify_bundle(&clean_path, version, identity)?;
        cached.architectures = bi.architectures;
        cached.path = clean_path;
        cached.dir = clean_dir;
        Ok(cached)
    }

    /// 产出部署计划:复验链全通 + 架构闸已过(read_and_verify 内置)后,把
    /// bg-app 调 `bg_win32::apppackage::install` 所需的全部事实一次给齐
    /// (Main 硬要求①)。**本函数不做任何系统调用**;`allow_downgrade` 只是
    /// 调用方意志的载体(降级受理/竞态复查询在 bg-app 与脚本侧,§4.6)。
    pub fn plan_install(
        &self,
        version: &str,
        identity: &PackageIdentity,
        allow_downgrade: bool,
    ) -> Result<InstallPlan> {
        let cached = self.read_and_verify(version, identity)?;
        Ok(InstallPlan {
            bundle_path: cached.path.clone(),
            package_name: identity.package_name.clone(),
            package_family: identity.package_family.clone(),
            publisher: identity.publisher.clone(),
            app_id: identity.main_app_id.clone(),
            expected_version: self.package_version(version),
            allow_downgrade,
            architectures: cached.architectures.clone(),
            verification_mode: cached.verification_mode.clone(),
            cached,
        })
    }

    /// 经缓存通道部署:**租约活着 + 包还是那块字节 + 回查版本全等**,三闸都过
    /// 才回报成功;`deployer` 由 bg-app 注入(映射到 `apppackage::install_with`)。
    ///
    /// - 租约必须是在途的 Install 写租约、未取消未 stale(取消即断部署,
    ///   hanxi service.go:262-275 语义);
    /// - 部署前用 meta 的 size+sha256 复核 bundle(hanxi 复验链只读 size,
    ///   manager.go:189-195;此处加 sha 是为了把「文件还在但字节被换」的
    ///   TOCTOU 窗口压到一次哈希的量级,**百工新增**:部署是唯一改系统状态的
    ///   动作,值得多算一遍);
    /// - `Add-AppxPackage` 只认绝对路径(apppackage.go:218-235),plan 出厂即绝对,
    ///   这里再兜底校验;
    /// - 装后回查版本**全等**才算成功(service.go:304-315,spec.rs
    ///   `Msix::version_equal_gate`「回查不过按失败收敛,不认装了但版本不对」)。
    pub fn deploy(
        &self,
        plan: &InstallPlan,
        lease: &Lease,
        deployer: &mut dyn Deployer,
    ) -> Result<DeployReport> {
        lease.check_live()?;
        if !lease.belongs_to(&self.slot) || lease.is_read_only() || lease.kind() != OpKind::Install
        {
            return Err(Error::Tx(
                "部署需要 Install 写租约(与缓存提交同一把槽)".into(),
            ));
        }
        if !plan.bundle_path.is_absolute() {
            return Err(Error::Tx(format!(
                "部署路径必须绝对(Add-AppxPackage -Path 口径): {}",
                plan.bundle_path.display()
            )));
        }
        let info = std::fs::metadata(&plan.bundle_path)
            .map_err(|_| Error::Tx("缓存 Bundle 文件无效(部署前已消失)".into()))?;
        if info.len() != plan.cached.size {
            return Err(Error::Tx(format!(
                "缓存包字节变更(部署前): meta={} 磁盘={}",
                plan.cached.size,
                info.len()
            )));
        }
        let got = sha256_hex(&plan.bundle_path)?;
        if !got.eq_ignore_ascii_case(&plan.cached.sha256) {
            return Err(Error::DigestMismatch {
                expect: plan.cached.sha256.clone(),
                got,
            });
        }
        lease.check_live()?;
        let report = deployer.deploy(plan)?;
        if report.installed_version != plan.expected_version {
            return Err(Error::Tx(format!(
                "装后回查版本不符: 期望 {} 实际 {}",
                plan.expected_version, report.installed_version
            )));
        }
        if report.package_full_name.is_empty() {
            return Err(Error::Tx(
                "装后回查缺 PackageFullName(后续卸载无从精确匹配)".into(),
            ));
        }
        Ok(report)
    }

    /// **卸载**(仅系统注销):走注入的 `unregister` 回调(Remove-AppxPackage),
    /// **绝不动原包缓存**——「卸载当前用户的注册,不动本地安装包缓存」
    /// (hanxi service.go:165-166 原文;「装后回查」同款,348 行卸载成功判定)。
    /// 与 [`remove_cached`](Self::remove_cached) 是两个动作两种文案,不许混。
    /// 要求活着的 Uninstall 写租约(与部署同槽互斥;bg-app 接线:取租约 →
    /// 快照取 PackageFullName → 回调里按身份精确重查防 TOCTOU,service.go:167-186)。
    pub fn unregister(&self, lease: &Lease, un: &mut dyn Unregister) -> Result<()> {
        lease.check_live()?;
        if !lease.belongs_to(&self.slot)
            || lease.is_read_only()
            || lease.kind() != OpKind::Uninstall
        {
            return Err(Error::Tx(
                "卸载需要 Uninstall 写租约(与部署同一把槽互斥)".into(),
            ));
        }
        un.unregister()
        // 刻意零磁盘动作:缓存保留是产品纪律(「缓存态冒充安装态」在册反例,
        // MODULES.md:60,134;反向——卸载顺手删缓存——同样禁止:重装不必重下)。
    }

    /// **删缓存**(独立动作,与卸载无关):整目录 RemoveAll、幂等
    /// (hanxi RemoveCached manager.go:163-168「不做存在性预检——RemoveAll 幂等」;
    /// 返回 false = 本来就没有)。版本段先过形状白名单(同拒路径注入)。
    ///
    /// **互斥由本层自己兜住**(Main 硬要求③,hanxi service.go:208-221:
    /// RemoveCachedPackage 先 holder.Enter 再查 operation 槽,「任何包操作在途时
    /// 拒绝——缓存文件可能正被部署使用」):本函数抢写槽,抢不到即报错,
    /// 调用方自觉不算依赖。抢到即覆盖「RemoveAll 与 commit rename 并发」与
    /// 「RemoveAll 与部署读文件并发」两种竞态。
    /// 文案语义:只删本地缓存,系统里装没装不受影响;UI 必须另备「卸载」按钮
    /// 走 [`unregister`](Self::unregister),两钮两文案(TASKS-NANAZIP §7 判据 5)。
    pub fn remove_cached(&self, version: &str) -> Result<bool> {
        // 抢本缓存实例的写槽:任何在途装/卸/删都拒(冲突文案点名在途 kind)。
        // 租约在此函数结束时随 drop 释放。
        let _slot = self.lease(OpKind::RemoveCache)?;
        let dir = self.version_dir(version)?;
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(Error::Io {
                path: dir,
                source: e,
            }),
        }
    }

    /// 清 staging 崩溃残留:root 下 `.installing-*` 且 mtime 老于 `older_than`
    /// 的目录整删。hanxi 只在 EnsureCached 尾部 defer 删**自己那次** staging
    /// (manager.go:143),整机崩溃残体没人收——**hanxi 未实现,百工新增**:
    /// 残体不影响正确性(list_cached 按形状白名单跳过,manager.go:44-46),
    /// 但每个崩溃版本白占一份 bundle 体积(可达数百 MB 声明上限的 512MiB),
    /// 故给装配根一个开机清理入口。阈值由调用方定(须 > 下载超时谱 15min,
    /// manager.go:32,否则误杀在途提交;推荐 ≥ 租约 stale 阈值)。
    /// 返回删掉的目录数。只碰 `.installing-` 前缀,白名单外的其它目录不动。
    pub fn cleanup_staging(&self, older_than: Duration) -> Result<usize> {
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return Ok(0);
        };
        let now = SystemTime::now();
        let mut removed = 0usize;
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with(STAGING_PREFIX) || !e.path().is_dir() {
                continue;
            }
            let stale = e
                .path()
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| now.duration_since(t).ok())
                .is_some_and(|age| age > older_than);
            if stale && std::fs::remove_dir_all(e.path()).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }
}

/// RFC3339 UTC 秒级时间戳(meta.json cachedAt,hanxi manager.go:179
/// `time.Now().Format(time.RFC3339)`)。tree.rs 的 now_rfc3339 是私有函数,
/// 同款 Hinnant civil_from_days 在此自带(msix.rs:is_stable_version 同理——
/// 冻结件不可复用,重复是有意为之,口径以本注释为准)。
fn now_rfc3339() -> String {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = d.as_secs() as i64;
    let (y, m, day) = civil_from_days(secs / 86_400);
    let sod = secs.rem_euclid(86_400);
    // inline format args 只接受标识符,运算先落局部变量(语义不变:UTC ISO 形状,
    // hanxi manager.go:179 time.RFC3339 口径)
    let hh = sod / 3600;
    let mm = sod % 3600 / 60;
    let ss = sod % 60;
    format!("{y:04}-{m:02}-{day:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Howard Hinnant civil_from_days(与 tree.rs:1065+ 同式)。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------------------------------------------------------------------------
// 测试:假包自造自清(临时目录),零系统调用,零 PowerShell
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "40174MouriNaruto.NanaZip";
    const PUB: &str = "CN=E310153DUMMYDUMMYDUMMYDUMMYDUMMYDUM";
    const FAM: &str = "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc";
    const APP: &str = "NanaZip.Modern";
    const VER: &str = "3.1.1422.0";

    fn identity() -> PackageIdentity {
        PackageIdentity {
            package_name: NAME.into(),
            package_family: FAM.into(),
            publisher: PUB.into(),
            main_app_id: APP.into(),
        }
    }

    /// 临时目录 guard:Drop 整删,自造自清。
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Self {
            let n = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .subsec_nanos();
            let dir =
                std::env::temp_dir().join(format!("bg_pcache_{tag}_{}_{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn app_manifest(arch: &str, apps: &[&str], name: &str, pubn: &str, ver: &str) -> String {
        let mut s = String::from("<?xml version=\"1.0\"?>\n");
        s.push_str(&format!(
            "<Package xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\"><Identity Name=\"{name}\" Publisher=\"{pubn}\" Version=\"{ver}\" ProcessorArchitecture=\"{arch}\" /><Applications>"
        ));
        for a in apps {
            s.push_str(&format!("<Application Id=\"{a}\" />"));
        }
        s.push_str("</Applications></Package>");
        s
    }

    fn bundle_manifest(packages: &[(&str, &str)], ver: &str) -> String {
        let mut s = String::from("<?xml version=\"1.0\"?>\n");
        s.push_str(&format!(
            "<Package xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\"><Identity Name=\"{NAME}\" Publisher=\"{PUB}\" Version=\"{ver}\" /><Packages>"
        ));
        for (uri, arch) in packages {
            s.push_str(&format!(
                "<Package Type=\"application\" ARCH=\"{arch}\" URI=\"{uri}\" />"
            ));
        }
        s.push_str(&format!(
            "</Packages><Applications><Application Id=\"{APP}\" /></Applications></Package>"
        ));
        s
    }

    /// 夹具 zip:**存法钉死 Stored**。`SimpleFileOptions::default()` 在开了
    /// `deflate` feature 的 zip 2.6 里默认就是 Deflated(compression.rs:162),
    /// 于是外层条目里的内层 msix 是被压过位流的:marker 不在场、翻转点无法定位、
    /// 「翻一个字节」也不再是翻内层条目的字节。Stored 下 local header ↔
    /// central 记录 ↔ EOCD 与数据区逐字节对应,翻转定位才可算可核。
    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            w.start_file(name, opts).unwrap();
            std::io::Write::write_all(&mut w, data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    /// 内层 msix 的**确定字节**(zip 写入时间戳取 crate 定值,同输入必同输出):
    /// `good_bundle` 与 CRC 翻转测试共用这一份,避免两处夹具各自演化。
    fn inner_msix_bytes() -> Vec<u8> {
        zip_bytes(&[
            (
                "AppxManifest.xml",
                app_manifest("x64", &[APP], NAME, PUB, VER).as_bytes(),
            ),
            (
                "Assets/Assets.zip",
                b"PAYLOAD-MARKER-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            ),
        ])
    }

    /// 全链可通过的假 bundle(内层 = 真 zip 字节,外层条目 Stored,见 [`zip_bytes`])。
    fn good_bundle(dir: &Path) -> PathBuf {
        let inner = inner_msix_bytes();
        let outer = zip_bytes(&[
            (
                "AppxMetadata/AppxBundleManifest.xml",
                bundle_manifest(&[("NanaZip-x64.msix", "x64")], VER).as_bytes(),
            ),
            ("NanaZip-x64.msix", &inner),
        ]);
        let p = dir.join(msix::expected_asset_name(VER));
        std::fs::write(&p, outer).unwrap();
        p
    }

    fn cache(dir: &Path) -> PackageCache {
        PackageCache::new(dir, "nanazip").unwrap()
    }

    fn expect_of(p: &Path) -> ExpectedAsset {
        let bytes = std::fs::read(p).unwrap();
        use sha2::Digest as _;
        ExpectedAsset {
            size: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
        }
    }

    #[test]
    fn commit_happy_path_lands_meta_with_architectures() {
        let s = Scratch::new("commit");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        let m = c
            .commit(VER, &b, &expect_of(&b), &identity(), &lease)
            .unwrap();
        assert_eq!(m.verification_mode, VERIFICATION_MODE);
        assert!(m.architectures.contains(&"x64".to_string()));
        assert_eq!(
            m.path,
            c.root().join(VER).join(msix::expected_asset_name(VER))
        );
        assert!(m.path.is_absolute());
        assert!(m.path.exists() && c.root().join(VER).join("meta.json").exists());
        // staging 不留残体
        let leftovers: Vec<_> = std::fs::read_dir(c.root())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(STAGING_PREFIX))
            .collect();
        assert!(leftovers.is_empty(), "staging 残体必须清: {leftovers:?}");
        // 幂等复验 + 计划可出
        let again = c.read_and_verify(VER, &identity()).unwrap();
        assert_eq!(again.sha256, m.sha256);
        let plan = c.plan_install(VER, &identity(), false).unwrap();
        assert_eq!(plan.expected_version, VER);
        assert_eq!(plan.app_id, APP);
        assert_eq!(plan.package_family, FAM);
        assert!(!plan.allow_downgrade);
        drop(lease);
    }

    #[test]
    fn path_injection_rejected_everywhere() {
        let s = Scratch::new("inject");
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        for evil in [
            "..",
            "../../evil",
            "C:\\evil",
            "/etc",
            "1.2.3",
            "2.0.0-beta",
            "..\\..\\x",
            "",
        ] {
            let src = s.path().join("whatever.msixbundle");
            std::fs::write(&src, b"x").unwrap();
            let e = c.commit(
                evil,
                &src,
                &ExpectedAsset {
                    size: 1,
                    sha256: "a".repeat(64),
                },
                &identity(),
                &lease,
            );
            assert!(e.is_err(), "路径注入必须拒: {evil:?}");
            let e2 = c.remove_cached(evil);
            assert!(e2.is_err(), "remove 侧同样拒: {evil:?}");
            assert!(
                c.read_and_verify(evil, &identity()).is_err(),
                "read 侧同样拒: {evil:?}"
            );
        }
        // 缓存根里绝不该出现注入产物
        assert!(!s.path().join("evil").exists());
        drop(lease);
    }

    #[test]
    fn bad_sha_shape_rejected() {
        let s = Scratch::new("shapeshape");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        let mut exp = expect_of(&b);
        exp.sha256 = "A".repeat(64); // 大写:hanxi remote.go:29 只认小写
        assert!(c.commit(VER, &b, &exp, &identity(), &lease).is_err());
        exp.sha256 = "abc".into();
        assert!(c.commit(VER, &b, &exp, &identity(), &lease).is_err());
        drop(lease);
    }

    #[test]
    fn wrong_asset_name_rejected() {
        let s = Scratch::new("assetname");
        let b = good_bundle(s.path());
        let evil = s.path().join("NanaZipPreview_3.1.1422.0.msixbundle");
        std::fs::rename(&b, &evil).unwrap();
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        let e = c
            .commit(VER, &evil, &expect_of(&evil), &identity(), &lease)
            .unwrap_err();
        assert!(e.to_string().contains("精确名闸"), "要指名精确名: {e}");
        drop(lease);
    }

    #[test]
    fn staging_crash_residue_skipped_then_reaped() {
        let s = Scratch::new("staging");
        let c = cache(s.path());
        // 伪造崩溃残体:一个有完整 bundle 的 staging 目录
        let st = c.root().join(format!("{STAGING_PREFIX}{VER}-deadbeef"));
        std::fs::create_dir_all(&st).unwrap();
        std::fs::write(st.join(msix::expected_asset_name(VER)), b"half").unwrap();
        // list_cached:形状白名单把 .installing-* 挡在枚举外(manager.go:44-46)
        let ids = identity();
        let l = c.list_cached(&ids).unwrap();
        assert!(l.is_empty());
        // 新鲜残体在阈值内不动(防误杀在途提交)
        assert_eq!(c.cleanup_staging(Duration::from_secs(3600)).unwrap(), 0);
        assert!(st.exists());
        // 阈值归零 → 收尸
        assert_eq!(c.cleanup_staging(Duration::ZERO).unwrap(), 1);
        assert!(!st.exists());
    }

    #[test]
    fn reverify_chain_each_gate_readable() {
        let s = Scratch::new("gates");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let ids = identity();
        let lease = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b, &expect_of(&b), &ids, &lease).unwrap();
        drop(lease);

        // 门:verification_mode 篡改
        let meta_p = c.root().join(VER).join("meta.json");
        let set_mode = |m: &str| {
            let mut raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&meta_p).unwrap()).unwrap();
            raw["verificationMode"] = serde_json::json!(m);
            std::fs::write(&meta_p, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        };
        set_mode("github-sha256");
        let e = c.read_and_verify(VER, &ids).unwrap_err().to_string();
        assert!(e.contains("核验模式"), "模式门要可读: {e}");
        // 门:version 字段篡改
        {
            let mut raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&meta_p).unwrap()).unwrap();
            raw["verificationMode"] = serde_json::json!(VERIFICATION_MODE);
            raw["version"] = serde_json::json!("9.9.9.9");
            std::fs::write(&meta_p, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        }
        let e = c.read_and_verify(VER, &ids).unwrap_err().to_string();
        assert!(e.contains("版本不符"), "版本门要可读: {e}");
        // 门:path 越界
        set_mode(VERIFICATION_MODE);
        {
            let mut raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&meta_p).unwrap()).unwrap();
            raw["version"] = serde_json::json!(VER);
            raw["path"] = serde_json::json!(s.path().join(msix::expected_asset_name(VER)));
            std::fs::write(&meta_p, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        }
        let e = c.read_and_verify(VER, &ids).unwrap_err().to_string();
        assert!(e.contains("越界"), "路径门要指名越界: {e}");
        // 门:size 不符
        {
            let mut raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&meta_p).unwrap()).unwrap();
            raw["path"] =
                serde_json::json!(c.root().join(VER).join(msix::expected_asset_name(VER)));
            raw["size"] = serde_json::json!(raw["size"].as_u64().unwrap() + 1);
            std::fs::write(&meta_p, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        }
        let e = c.read_and_verify(VER, &ids).unwrap_err().to_string();
        assert!(e.contains("大小不符"), "size 门要可读: {e}");
        // 门:sha256 不符(还原 size,改 sha)
        {
            let mut raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&meta_p).unwrap()).unwrap();
            raw["size"] = serde_json::json!(std::fs::metadata(absolute_lexical(Path::new(
                raw["path"].as_str().unwrap()
            )))
            .unwrap()
            .len());
            raw["sha256"] = serde_json::json!("f".repeat(64));
            std::fs::write(&meta_p, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        }
        let e = c.read_and_verify(VER, &ids);
        match e {
            Err(Error::DigestMismatch { .. }) => {}
            other => panic!("sha 门必须报摘要不符: {other:?}"),
        }
    }

    #[test]
    fn list_cached_silently_skips_broken_entry() {
        let s = Scratch::new("silent");
        let c = cache(s.path());
        let ids = identity();
        // 一条好的 + 一条 meta 齐全的坏包(字节被换)
        let b1 = good_bundle(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b1, &expect_of(&b1), &ids, &lease).unwrap();
        drop(lease);
        std::fs::write(
            c.root().join(VER).join(msix::expected_asset_name(VER)),
            b"garbage",
        )
        .unwrap();
        assert!(
            c.list_cached(&ids).unwrap().is_empty(),
            "坏条目必须静默跳过(宁缺毋假)"
        );
    }

    /// 内层包造假用例:`(案名, [(条目名, 字节)])`。
    /// 提别名而非内联 —— clippy `type_complexity`(闸门 `-D warnings`)。
    type InnerCase<'a> = (&'a str, Vec<(&'a str, Vec<u8>)>);

    #[test]
    fn inner_chain_failures_readable() {
        // 逐案造假内层包,原因字符串必须点名
        let cases: Vec<InnerCase> = vec![
            (
                "缺少 AppxManifest.xml",
                vec![("Assets/a.txt", b"x".to_vec())],
            ),
            (
                "重复 AppxManifest.xml",
                vec![
                    (
                        "AppxManifest.xml",
                        app_manifest("x64", &[APP], NAME, PUB, VER).into_bytes(),
                    ),
                    (
                        "appxmanifest.xml",
                        app_manifest("x64", &[APP], NAME, PUB, VER).into_bytes(),
                    ),
                ],
            ),
            (
                "身份不匹配",
                vec![(
                    "AppxManifest.xml",
                    app_manifest("x64", &[APP], "Evil.Name", PUB, VER).into_bytes(),
                )],
            ),
            (
                "架构不匹配",
                vec![(
                    "AppxManifest.xml",
                    app_manifest("arm64", &[APP], NAME, PUB, VER).into_bytes(),
                )],
            ),
            (
                "缺少应用",
                vec![(
                    "AppxManifest.xml",
                    app_manifest("x64", &["Other.App"], NAME, PUB, VER).into_bytes(),
                )],
            ),
        ];
        for (tag, inner_entries) in cases {
            let s = Scratch::new("inner");
            let inner = zip_bytes(
                &inner_entries
                    .iter()
                    .map(|(n, d)| (*n, d.as_slice()))
                    .collect::<Vec<_>>(),
            );
            let outer = zip_bytes(&[
                (
                    "AppxMetadata/AppxBundleManifest.xml",
                    bundle_manifest(&[("NanaZip-x64.msix", "x64")], VER).as_bytes(),
                ),
                ("NanaZip-x64.msix", &inner),
            ]);
            let p = s.path().join(msix::expected_asset_name(VER));
            std::fs::write(&p, outer).unwrap();
            let e = verify_bundle_chain(&p, VER, &identity())
                .unwrap_err()
                .to_string();
            assert!(e.contains("内部 MSIX"), "{tag}: 必须指向内层: {e}");
        }
    }

    #[test]
    fn inner_missing_file_and_wrong_outer_identity_rejected() {
        let s = Scratch::new("inner2");
        // Package@URI 指向不存在的条目
        let outer = zip_bytes(&[(
            "AppxMetadata/AppxBundleManifest.xml",
            bundle_manifest(&[("NanaZip-GHOST.msix", "x64")], VER).as_bytes(),
        )]);
        let p = s.path().join(msix::expected_asset_name(VER));
        std::fs::write(&p, outer).unwrap();
        let e = verify_bundle_chain(&p, VER, &identity())
            .unwrap_err()
            .to_string();
        assert!(e.contains("缺少内部包"), "要指名缺哪个内部包: {e}");

        // 外层身份不符(msix.rs 只吐事实,钉值在本层)
        let s2 = Scratch::new("inner3");
        let inner = zip_bytes(&[(
            "AppxManifest.xml",
            app_manifest("x64", &[APP], NAME, PUB, VER).as_bytes(),
        )]);
        let bm =
            bundle_manifest(&[("NanaZip-x64.msix", "x64")], VER).replace(NAME, "SomeoneEls.Name");
        let outer2 = zip_bytes(&[
            ("AppxMetadata/AppxBundleManifest.xml", bm.as_bytes()),
            ("NanaZip-x64.msix", &inner),
        ]);
        let p2 = s2.path().join(msix::expected_asset_name(VER));
        std::fs::write(&p2, outer2).unwrap();
        let e = verify_bundle_chain(&p2, VER, &identity())
            .unwrap_err()
            .to_string();
        assert!(e.contains("Bundle 身份不匹配"), "外层钉身份要可读: {e}");
    }

    #[test]
    fn neutral_arch_inner_exemption_and_crc_gate() {
        let s = Scratch::new("neutral");
        // 外层声明 neutral(无 ARCH 属性形态由空串归一):内层架构免一致检查
        let inner = zip_bytes(&[(
            "AppxManifest.xml",
            app_manifest("x64", &[APP], NAME, PUB, VER).as_bytes(),
        )]);
        let bm = bundle_manifest(&[("NanaZip-neutral.msix", "")], VER);
        let outer = zip_bytes(&[
            ("AppxMetadata/AppxBundleManifest.xml", bm.as_bytes()),
            ("NanaZip-neutral.msix", &inner),
        ]);
        let p = s.path().join(msix::expected_asset_name(VER));
        std::fs::write(&p, outer).unwrap();
        // neutral ∈ LOCAL_X64_TOKENS(msix.rs),全链应通
        let bi = verify_bundle_chain(&p, VER, &identity()).unwrap();
        assert!(bi.architectures.iter().any(|a| a == "neutral"));
        drop(s);
    }

    #[test]
    fn arch_gate_blocks_arm_only_before_deploy() {
        let s = Scratch::new("arch");
        // 真机 bundle 含 x64+arm64(meta.json:10-13 实证);这里只放 arm64 → 必须被
        // 架构闸前置拒,不得放进 InstallPlan 让部署栈去撞 0x80073CF3(§3 末条)
        let inner = zip_bytes(&[(
            "AppxManifest.xml",
            app_manifest("arm64", &[APP], NAME, PUB, VER).as_bytes(),
        )]);
        let outer = zip_bytes(&[
            (
                "AppxMetadata/AppxBundleManifest.xml",
                bundle_manifest(&[("NanaZip-arm64.msix", "arm64")], VER).as_bytes(),
            ),
            ("NanaZip-arm64.msix", &inner),
        ]);
        let p = s.path().join(msix::expected_asset_name(VER));
        std::fs::write(&p, outer).unwrap();
        let e = verify_bundle_chain(&p, VER, &identity())
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("不支持当前架构") && e.contains("arm64"),
            "架构闸要列可用架构: {e}"
        );
        // commit 同样过不了(缓存层不收进不了部署的包)
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        assert!(c
            .commit(VER, &p, &expect_of(&p), &identity(), &lease)
            .is_err());
        drop(lease);
    }

    /// 部署链收敛闸:租约/新鲜度/版本全等/取消,四道逐一撞。
    struct FakeDeployer {
        reports: Vec<DeployReport>,
        calls: usize,
    }
    impl Deployer for FakeDeployer {
        fn deploy(&mut self, _plan: &InstallPlan) -> Result<DeployReport> {
            let r = self.reports[self.calls].clone();
            self.calls += 1;
            Ok(r)
        }
    }

    #[test]
    fn deploy_gates() {
        let s = Scratch::new("deploy");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let ids = identity();
        let lease = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b, &expect_of(&b), &ids, &lease).unwrap();
        let plan = c.plan_install(VER, &ids, false).unwrap();

        // 回查版本不符 → 失败收敛(service.go:304-315)
        let mut d = FakeDeployer {
            reports: vec![DeployReport {
                installed_version: "9.9.9.9".into(),
                package_full_name: "X".into(),
            }],
            calls: 0,
        };
        let e = c.deploy(&plan, &lease, &mut d).unwrap_err().to_string();
        assert!(e.contains("回查版本不符"), "版本全等闸要可读: {e}");

        // 回查全等 → 成功
        let mut d2 = FakeDeployer {
            reports: vec![DeployReport {
                installed_version: VER.into(),
                package_full_name: "40174MouriNaruto.NanaZip_3.1.1422.0_x64__gnj4mf6z9tkrc".into(),
            }],
            calls: 0,
        };
        c.deploy(&plan, &lease, &mut d2).unwrap();

        // 部署前包被换(字节变更) → sha 闸拦下,deployer 不得被调
        std::fs::write(&plan.bundle_path, vec![b'z'; plan.cached.size as usize]).unwrap();
        let mut d3 = FakeDeployer {
            reports: vec![],
            calls: 0,
        };
        let e = c.deploy(&plan, &lease, &mut d3).unwrap_err();
        assert!(
            matches!(e, Error::DigestMismatch { .. }),
            "部署前字节必须再核: {e}"
        );
        assert_eq!(d3.calls, 0);

        // 取消的租约 → 一切中止(hanxi service.go:262-275 语义)
        lease.cancel();
        assert!(c.deploy(&plan, &lease, &mut d3).is_err());
        drop(lease);
        // 只读凭证不能部署(不占槽,可另取)
        let ro = c.lease_read_only().unwrap();
        assert!(c.deploy(&plan, &ro, &mut d2).is_err());
        drop(ro);
        // 错误 kind 不能部署
        let ul = c.lease(OpKind::Uninstall).unwrap();
        assert!(c.deploy(&plan, &ul, &mut d2).is_err());
        drop(ul);
    }

    /// 删缓存与包操作互斥(MAIN 硬要求③):缓存层自己兜,不靠调用方自觉。
    #[test]
    fn remove_cached_conflicts_with_inflight_ops() {
        let s = Scratch::new("mutex");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let ids = identity();
        let lease = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b, &expect_of(&b), &ids, &lease).unwrap();
        // 装操作在途:删缓存必须被拒,且要点名在途操作(hanxi service.go:214 口径)
        let e = c.remove_cached(VER).unwrap_err().to_string();
        assert!(
            e.contains("在途") || e.contains("正在执行"),
            "互斥文案要点名: {e}"
        );
        // 只读凭证同样被在途写拒
        assert!(c.lease_read_only().is_err());
        // 在途的是 uninstall 时 list_cached 也拒
        drop(lease);
        let ul = c.lease(OpKind::Uninstall).unwrap();
        assert!(c.list_cached(&ids).is_err());
        drop(ul);
        // 空闲:删缓存成功、幂等、缓存目录消失
        assert!(c.remove_cached(VER).unwrap());
        assert!(!c.root().join(VER).exists());
        assert!(
            !c.remove_cached(VER).unwrap(),
            "不存在 = Ok(false) 幂等(manager.go:163-168)"
        );
        // 卸载 ≠ 删缓存:unregister 只走回调,零磁盘动作(service.go:166,348)
        let lease2 = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b, &expect_of(&b), &ids, &lease2).unwrap();
        drop(lease2);
        // 装租约不能拿来注销(kind 分闸)
        struct Noop;
        impl Unregister for Noop {
            fn unregister(&mut self) -> Result<()> {
                Ok(())
            }
        }
        let il = c.lease(OpKind::Install).unwrap();
        assert!(c.unregister(&il, &mut Noop).is_err());
        drop(il);
        let ul = c.lease(OpKind::Uninstall).unwrap();
        c.unregister(&ul, &mut Noop).unwrap();
        assert!(c.read_and_verify(VER, &ids).is_ok(), "注销后缓存必须还在");
        drop(ul);
    }

    #[test]
    fn commit_failure_keeps_final_dir_untouched() {
        let s = Scratch::new("rollback");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let ids = identity();
        let lease = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b, &expect_of(&b), &ids, &lease).unwrap();
        // 第二次 commit 喂坏 sha:final 目录必须还是旧的好包
        let mut exp = expect_of(&b);
        exp.sha256 = "7".repeat(64);
        assert!(c.commit(VER, &b, &exp, &ids, &lease).is_err());
        assert!(
            c.read_and_verify(VER, &ids).is_ok(),
            "失败提交不得动已提交的 final"
        );
        drop(lease);
    }

    #[test]
    fn unpack_install_msix_routes_to_cache_channel() {
        // 本测同时钉住 unpack 通道的接线形状:`install_msix` 是按
        // versions_dir/module **重建**缓存视图的(unpack.rs:154),调用方的租约
        // 必须被这个新视图认账——槽的标识是缓存根,不是实例(见
        // lease_identity_is_shared_kernel_per_cache_root)。
        let s = Scratch::new("unpack");
        let b = good_bundle(s.path());
        let ids = identity();
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        let m =
            crate::unpack::install_msix(s.path(), "nanazip", VER, &b, &expect_of(&b), &ids, &lease)
                .unwrap();
        assert_eq!(m.version, VER);
        assert!(
            m.path.starts_with(s.path()),
            "落位必须在 versions/<module>/packages 下"
        );
        assert_eq!(m.verification_mode, VERIFICATION_MODE);
        drop(lease);
    }

    /// 租约防伪的**标识 = 缓存根,不是实例**(bg-app 接线契约的地基):
    /// 装配根按契约全应用共享一个 PackageCache 的 Clone,而
    /// `unpack::install_msix` 一类的旁路会按目录重建视图。若槽是 per-instance,
    /// 重建出来的视图必然把调用方的租约当假货拒掉——每次部署都被自己拒;
    /// 反过来说,不同根(不同模块 / 不同 versions 树)必须互不相认,
    /// 否则 A 模块的租约能去写 B 模块缓存(hanxi service.go:43-49 的模块单例
    /// holder 语义在 Rust 侧就靠这条守住)。
    #[test]
    fn lease_identity_is_shared_kernel_per_cache_root() {
        let s = Scratch::new("kernel");
        let a = cache(s.path());
        let b = a.clone();
        let c2 = cache(s.path()); // 同根另起炉灶(与 Clone 同命运:必须认同一把槽)
        let ids = identity();
        let bundle = good_bundle(s.path());
        let exp = expect_of(&bundle);
        let lease = a.lease(OpKind::Install).unwrap();
        // 同根共享互斥:租约在途时,Clone 与重建视图都取不到第二把
        assert!(
            b.lease(OpKind::Install).is_err(),
            "Clone 必须与本实例共槽,否则两视图各装各的"
        );
        assert!(
            c2.lease(OpKind::Install).is_err(),
            "同根重建视图也必须看见在途操作"
        );
        // A 的租约在 B / c2 上有效(同内核互认)
        c2.commit(VER, &bundle, &exp, &ids, &lease).unwrap();
        b.read_and_verify(VER, &ids).unwrap();
        // 不同根互不认:另一个模块拿着本模块的租约来写 → 防伪闸拒
        let other = PackageCache::new(s.path(), "other-module").unwrap();
        let e = other
            .commit(VER, &bundle, &exp, &ids, &lease)
            .unwrap_err()
            .to_string();
        assert!(e.contains("不属于本缓存根"), "跨根租约要指名防伪被拒: {e}");
        // 跨根确实是两把锁(不是同一把被伪装):other 能自取租约,
        // 但它的租约反过来也写不进本模块
        let ol = other.lease(OpKind::Install).unwrap();
        assert!(
            a.commit(VER, &bundle, &exp, &ids, &ol).is_err(),
            "另一模块的租约不得写本模块缓存"
        );
        drop(ol);
        drop(lease);
        // 释放后同根三视图仍竞争同一把槽
        let again = c2.lease(OpKind::Uninstall).unwrap();
        assert!(
            a.lease(OpKind::Install).is_err() && b.lease(OpKind::RemoveCache).is_err(),
            "同一把槽:一处占位,同根全部视图都该看见"
        );
        drop(again);
    }

    #[test]
    fn crc_gate_catches_byte_flip_in_inner_entry() {
        // 全链的 zip-crc 段:翻转内层包字节(外层条目 Stored ⇒ 内层 msix 整块原始
        // 字节在场)→ inspect_bundle 的整包回读必须抓到,verify_bundle_chain 随之拒。
        let s = Scratch::new("crc");
        let b = good_bundle(s.path());
        // 夹具自证第一道:未翻转时全链必须**通**。否则下面「被拒」可能是夹具本身
        // 不可解析带来的,与 CRC 闸无关(同型事故:坏夹具让一条红、另一条假绿)。
        verify_bundle_chain(&b, VER, &identity()).expect("夹具自身必须是全链可通过的合法 bundle");
        let inner = inner_msix_bytes();
        let mut bytes = std::fs::read(&b).unwrap();
        // 夹具自证第二道:内层 msix 在外层文件里整块连续在场(= 外层条目真是 Stored);
        // 夹具若退回 Deflated,这一条会红,而不是让翻转点漂到别处去「侥幸过闸」
        let at = bytes
            .windows(inner.len())
            .position(|w| w == inner.as_slice())
            .expect("内层 msix 应整块连续在场(外层条目须为 Stored 存法)");
        let marker = b"PAYLOAD-MARKER";
        let off = inner
            .windows(marker.len())
            .position(|w| w == marker)
            .expect("marker 应在 Stored 存法的内层条目里连续在场");
        let pos = at + off + marker.len();
        assert!(
            pos < at + inner.len(),
            "翻转点必须落在内层条目数据区里(pos={pos},内层=[{at},{}))",
            at + inner.len()
        );
        bytes[pos] ^= 0xFF;
        std::fs::write(&b, &bytes).unwrap();
        let e = verify_bundle_chain(&b, VER, &identity())
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("读取失败") || e.to_lowercase().contains("crc"),
            "CRC 门要报回读失败: {e}"
        );
    }

    #[test]
    fn meta_architectures_written_after_verify() {
        // 「核验通过后 Architectures 写入 meta.json」(manager.go:180)——
        // 直接读盘上 JSON 验证字段值,而不是只信返回体
        let s = Scratch::new("metarch");
        let b = good_bundle(s.path());
        let c = cache(s.path());
        let lease = c.lease(OpKind::Install).unwrap();
        c.commit(VER, &b, &expect_of(&b), &identity(), &lease)
            .unwrap();
        let raw = std::fs::read_to_string(c.root().join(VER).join("meta.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["architectures"].as_array().unwrap().len(), 1);
        assert_eq!(v["architectures"][0].as_str().unwrap(), "x64");
        assert_eq!(v["verificationMode"].as_str().unwrap(), VERIFICATION_MODE);
        assert!(v["cachedAt"].as_str().unwrap().ends_with('Z'));
        drop(lease);
    }

    /// **第二家形制的缓存根**:恒定资产名 `bundle.msixbundle` + 两段 tag `2026.4`
    /// + 清单里的四段版本 `2026.4.0.0`。钉四件事:
    ///
    /// - ① 本家装得进、列得出、删得掉(缺口 1+2 打通的正向证据);
    /// - ② 计划里的回查期望值补齐成包注册形制(缺口 3 的引擎侧半步);
    /// - ③ 第一家旧根对同一串**仍然拒**(形状闸与精确名闸两道都在,通用面没把它们放宽);
    /// - ④ 本家根对别家文件名、对不合形的四段串、对清单版本不补齐的包**全部拒**
    ///   (归一只发生在取数,不发生在比较)。
    #[test]
    fn second_family_shape_commits_while_old_gates_stay_closed() {
        use crate::spec::MsixShape;
        const TTB_NAME: &str = "28017CharlesMilette.TranslucentTB";
        const TTB_PUB: &str = "CN=04797BBC-C7BB-462F-9B66-331C81E27C0E";
        const TTB_APP: &str = "TranslucentTB";
        const TTB_TAG: &str = "2026.4";
        const TTB_PKG: &str = "2026.4.0.0";
        fn ttb_id() -> PackageIdentity {
            PackageIdentity {
                package_name: TTB_NAME.into(),
                package_family: format!("{TTB_NAME}_v826wp6bftszj"),
                publisher: TTB_PUB.into(),
                main_app_id: TTB_APP.into(),
            }
        }
        fn shape() -> MsixShape {
            MsixShape {
                tag_segments: 2,
                asset_pattern: "bundle.msixbundle".into(),
            }
        }
        /// 造一个本家形制的真 bundle(外层清单 + 内层 msix 都写四段包版本)。
        /// `pkg_ver` 故意可传:传 tag 原值就能验"清单版本仍按全等钉死"。
        fn ttb_bundle(dir: &Path, file: &str, pkg_ver: &str) -> PathBuf {
            let inner = zip_bytes(&[
                (
                    "AppxManifest.xml",
                    app_manifest("x64", &[TTB_APP], TTB_NAME, TTB_PUB, pkg_ver).as_bytes(),
                ),
                (
                    "Assets/Assets.zip",
                    b"PAYLOAD-MARKER-TTB0000000000000000000000000",
                ),
            ]);
            let outer_manifest = format!(
                "<?xml version=\"1.0\"?>\n<Package xmlns=\"http://schemas.microsoft.com/appx/manifest/foundation/windows10\"><Identity Name=\"{TTB_NAME}\" Publisher=\"{TTB_PUB}\" Version=\"{pkg_ver}\" /><Packages><Package Type=\"application\" ARCH=\"x64\" URI=\"AppPackage-x64.msix\" /></Packages><Applications><Application Id=\"{TTB_APP}\" /></Applications></Package>"
            );
            let outer = zip_bytes(&[
                (
                    "AppxMetadata/AppxBundleManifest.xml",
                    outer_manifest.as_bytes(),
                ),
                ("AppPackage-x64.msix", &inner),
            ]);
            let p = dir.join(file);
            std::fs::write(&p, outer).unwrap();
            p
        }

        // ── ①② 本家形制的根 ──────────────────────────────────────────────
        let s = Scratch::new("ttbshape");
        let c = PackageCache::with_shape(s.path(), "translucenttb", shape()).unwrap();
        let b = ttb_bundle(s.path(), "bundle.msixbundle", TTB_PKG);
        let lease = c.lease(OpKind::Install).unwrap();
        let m = c
            .commit(TTB_TAG, &b, &expect_of(&b), &ttb_id(), &lease)
            .unwrap();
        assert_eq!(m.version, TTB_TAG, "账上存上游 tag 原值(版本表直显它)");
        assert!(
            m.path.ends_with("bundle.msixbundle"),
            "落盘名 = 本家恒定资产名:{}",
            m.path.display()
        );
        drop(lease);
        let plan = c.plan_install(TTB_TAG, &ttb_id(), false).unwrap();
        assert_eq!(
            plan.expected_version, TTB_PKG,
            "回查期望值必须是包注册形制(否则 version_equal_gate 永假)"
        );
        let listed: Vec<String> = c
            .list_cached(&ttb_id())
            .unwrap()
            .into_iter()
            .map(|x| x.version)
            .collect();
        assert_eq!(listed, vec![TTB_TAG.to_string()], "缓存轴不再静默跳过");
        assert!(c.remove_cached(TTB_TAG).unwrap(), "删缓存过同款形状闸");
        assert!(c.list_cached(&ttb_id()).unwrap().is_empty());

        // ── ③ 第一家旧根:同一串照样两道都挡 ────────────────────────────
        let o = Scratch::new("ttbonlegacy");
        let legacy = PackageCache::new(o.path(), "nanazip").unwrap();
        let bad = ttb_bundle(o.path(), "bundle.msixbundle", TTB_PKG);
        let lease = legacy.lease(OpKind::Install).unwrap();
        let e = legacy
            .commit(TTB_TAG, &bad, &expect_of(&bad), &identity(), &lease)
            .unwrap_err()
            .to_string();
        assert!(e.contains("四段"), "第一家根仍按四段拒:{e}");
        // 四段版本号 + 本家文件名 ⇒ 形状过了但精确名必须拒(精确名闸没被摘掉)
        let e = legacy
            .commit(VER, &bad, &expect_of(&bad), &identity(), &lease)
            .unwrap_err()
            .to_string();
        assert!(e.contains("精确名闸"), "第一家根仍吃精确名:{e}");
        assert!(e.contains(msix::expected_asset_name(VER).as_str()));
        drop(lease);
        assert!(legacy.list_cached(&identity()).unwrap().is_empty());

        // ── ④ 本家根的反向档:别家名 / 四段串 / 清单版本不补齐 ──────────
        let n = Scratch::new("ttbguards");
        let c2 = PackageCache::with_shape(n.path(), "translucenttb", shape()).unwrap();
        let lease = c2.lease(OpKind::Install).unwrap();
        // 别家文件名(内容是合格的 TTB 包)也必须拒
        let foreign = ttb_bundle(n.path(), "NanaZip_2026.4.msixbundle", TTB_PKG);
        let e = c2
            .commit(TTB_TAG, &foreign, &expect_of(&foreign), &ttb_id(), &lease)
            .unwrap_err()
            .to_string();
        assert!(e.contains("精确名闸"), "{e}");
        // 四段串塞进两段家族的形状闸:仍拒(段数按声明,不是"看着像就收")
        let ok = ttb_bundle(n.path(), "bundle.msixbundle", TTB_PKG);
        let e = c2
            .commit(TTB_PKG, &ok, &expect_of(&ok), &ttb_id(), &lease)
            .unwrap_err()
            .to_string();
        assert!(e.contains("两段"), "{e}");
        for evil in ["../x", "2026", "2026.4.5", "2026.4-rc", "2026.04"] {
            assert!(
                c2.commit(evil, &ok, &expect_of(&ok), &ttb_id(), &lease)
                    .is_err(),
                "{evil:?} 不该过两段形状闸"
            );
        }
        // 清单版本写成**另一个合格四段号**(`2026.4.1.0` ≠ 补齐出来的 `2026.4.0.0`)
        // ⇒ 身份钉死这条防线照样拒它:归一只改"期望值怎么算",不改"必须逐字全等"。
        // (写成两段号会更早被 `inspect_bundle` 自己的四段闸挡下,那条同样有测试覆盖。)
        // 文件名仍须是本家精确名,所以这份夹具放在另一个临时目录里(同目录会撞名)。
        let n2 = Scratch::new("ttbsloppy");
        let sloppy = ttb_bundle(n2.path(), "bundle.msixbundle", "2026.4.1.0");
        let e = c2
            .commit(TTB_TAG, &sloppy, &expect_of(&sloppy), &ttb_id(), &lease)
            .unwrap_err()
            .to_string();
        assert!(e.contains("Bundle 身份不匹配"), "{e}");
        drop(lease);
    }
}
