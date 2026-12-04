//! 体积观测的节流层:缓存 + 显式失效。
//!
//! # 为什么绝不能"每次 GetStatus 都扫"
//! - 百工的总览不是一个定时器,而是**每个动作之后都会自动重拉**:
//!   `crates/bg-app/src/pump.rs` 的 `Event::HostedReply` 分支里,凡不是 Overview 的回执
//!   成功到达就 `submit_hosted(..., HostedCommand::Overview, …)`(原文注释
//!   「动作结果不能写版本模型;明确发新请求获取动作后的事实」)。
//!   再叠加"首进页面拉一次"(pump "open" 分支)与"刷新钮"(pump "refresh" 路由),
//!   一次用户在版本表上的连点 = 五六次 Overview。
//! - 磁盘遍历是这页里**唯一昂贵**的一项:远端列表走 HTTP 缓存、探活是本地窗口/进程查询、
//!   账本读的是几个 meta.json;而 `bg_kernel::dirstats::dir_size` 的最坏档是
//!   2 秒挂钟 + 200 万条目(`dirstats.rs::Limits::default` 的推导)。
//!   照 hanxi 那样每次都扫(`airsnip/version/manager.go:131` 在 `ListInstalledVersions` 里
//!   逐版调 `dirSize`)等于把"页每刷一次"乘上"最坏 2 秒",而这两次扫描的结果
//!   在两次刷新之间**根本没有变化过**。
//! - **hanxi 未实现节流,百工新增**:hanxi 侧的缓解手段是把体积放在"版本列表"这条
//!   低频链上,而百工把体积放进总览(机主点名的就是"这一页要看得见"),
//!   因此节流必须自己造。
//!
//! # 失效条件(事件优先,TTL 只兜漂移)
//! 体积只可能被这几件事改变,全部走 [`Cache::invalidate*`] 精确清账,不等 TTL:
//! - 安装成功 / 落位失败回滚([`crate::bootstrap`] 的 Install 链)——新目录出现;
//! - 卸载(`Uninstall` 链)——目录消失,**不清就会在重装同版本时端出上一次的旧数**;
//! - 设定「使用版本」(`set_active`)——总览报的 install_dir 换人,整棵子树清掉;
//! - 快捷方式/启停**不改变体积**,故刻意不失效(白扫一次也是成本)。
//!
//! # 覆盖面清点(失效点唯一,别处再加会分叉)
//! `install_*` 侧三个失效点:`hosted_install` 成功后(`dest` + `tree.module_dir()`)、
//! `hosted_uninstall` 的 Ok 分支(`module_dir`,装/卸两条入口共用这一处)、
//! `hosted_action` 的 `set_active` Ok 分支(`module_dir`)。
//! `data_*` 侧**只有 TTL**:`%APPDATA%\...` 由上游进程写,百工没有事件源。
//! 已知未覆盖的写入方 = **frpc**:`config_dir = %DATA_ROOT%\runtime\frpc` 里的 TOML
//! 由实例启动链生成(hanxi `frpc/service.go:38,53,137`),写口在 bg-process/bg-modules,
//! 不在本轮改动面内 → 那一档 `data_bytes` 最长滞后 300 秒,正解是在它的落盘点补一句
//! `crate::sizes::invalidate(&dir)`(接缝已留,归 ServiceGuard 波次)。
//!
//! 数据目录由**上游进程**写(截图落盘、config.toml 保存),百工侧没有可靠的写入事件源
//! (hanxi 也没做:它每次都重扫),这一档漂移由 TTL 兜住 —— 数字最坏滞后 5 分钟,
//! 而它不参与任何判据(卸载/启停/红点都不读它),滞后不撒谎。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use bg_kernel::dirstats::{self, DirStat};

/// 新鲜期。推导见文件头注:**事件失效覆盖全部"体积真变了"的路径**,
/// TTL 只负责"上游自己往数据目录写"这一档无事件源的慢漂移,
/// 因此它只需要短到"用户在页面停一会儿就能追平",不需要短到"跟得上刷新"。
/// 取 5 分钟 = 一个页面会话内绝不会重复扫,又远小于用户会忽略的漂移窗口。
pub const TTL: Duration = Duration::from_secs(300);

#[derive(Debug, Clone)]
struct Slot {
    stat: DirStat,
    at: Instant,
}

/// 缓存键的**归一化**(这是失效正确性的前提,不是洁癖)。
///
/// Windows 路径大小写不敏感是 OS 语义:同一个目录可以有 `D:\Versions\AirSnip\1.0` 与
/// `d:\versions\airsnip\1.0` 两种写法(生产调用点确实会混:
/// `Tree::module_dir()` 由 `spec.id` 拼出,而版本目录路径来自 `read_dir` 的**磁盘真名**;
/// 大小写不同就留下两个槽位 → 失效只命中一个,另一个继续端旧数 = 旧账冒充现值)。
/// 故键统一按平台口径折叠:
/// - Windows → 整串 `to_lowercase()`(Unicode 折叠,不做 ASCII-only:盘符外的目录名可能含
///   非 ASCII;`\\?\` verbatim 前缀路径按 OS 语义本就大小写敏感,**不归一**,原样作键);
/// - 其他平台 → 原样(大小写敏感是平台事实,顺手折叠会把两个真不同的目录并成一个槽位)。
fn slot_key(dir: &Path) -> PathBuf {
    let raw = dir.to_string_lossy();
    #[cfg(windows)]
    {
        if raw.starts_with(r"\\?\") {
            return dir.to_path_buf();
        }
        PathBuf::from(raw.to_lowercase())
    }
    #[cfg(not(windows))]
    {
        let _ = raw;
        dir.to_path_buf()
    }
}

/// 按目录路径记账的缓存(同一个目录被多个模块共用时天然只扫一次)。
/// 键一律过 [`slot_key`],所以 `fresh`/`put`/`invalidate*` 四个入口对同一条目录必须给同一个键。
#[derive(Default)]
pub struct Cache {
    slots: HashMap<PathBuf, Slot>,
}

impl Cache {
    /// 新鲜值命中即回;过期当作没有(调用方重扫并 [`Cache::put`] 覆盖)。
    pub fn fresh(&self, dir: &Path, now: Instant) -> Option<DirStat> {
        let slot = self.slots.get(&slot_key(dir))?;
        (now.duration_since(slot.at) < TTL).then(|| slot.stat.clone())
    }

    pub fn put(&mut self, dir: &Path, stat: DirStat, now: Instant) {
        self.slots.insert(slot_key(dir), Slot { stat, at: now });
    }

    /// 精确失效一条。返回是否真删了(用于"该目录此前有没有被观测过"的断言)。
    pub fn invalidate(&mut self, dir: &Path) -> bool {
        self.slots.remove(&slot_key(dir)).is_some()
    }

    /// 子树失效:清掉 `prefix` 自身与它**所有后代目录**的观测,返回清掉的条数。
    ///
    /// 匹配口径是 [`std::path::Path::starts_with`] 的**逐组件**比较,不是字符串前缀 ——
    /// 这一点必须钉住:`versions/airsnip_1.1.1` 与 `versions/airsnip` 是**兄弟**
    /// (bg-artifact 的落位形状是 `versions/<id>/<entry>_<version>`,而模块目录名本身是
    /// `spec.id`,带下划线的兄弟目录来自"另一个 id 恰好前缀重叠"的模块),
    /// 字符串前缀会把它一起杀掉(过清 = 白扫);反过来大小写不归一会漏杀(欠清 = 显示旧值)。
    /// 两个方向都由 [`slot_key`] + 逐组件匹配同时满足,断言见测试。
    pub fn invalidate_under(&mut self, prefix: &Path) -> usize {
        let key = slot_key(prefix);
        let doomed: Vec<PathBuf> = self
            .slots
            .keys()
            .filter(|k| k.starts_with(&key))
            .cloned()
            .collect();
        let n = doomed.len();
        for k in doomed {
            self.slots.remove(&k);
        }
        n
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

/// 进程级缓存。百工是单实例应用(`bg_win32::single_instance::acquire` 在启动即闸死),
/// 一个进程一份观测账本天经地义;不放 [`crate::Core`] 是为了不给 `Core` 加字段——
/// 现有四处 `Core { … }` 构造点(main.rs + 三个集成测试)会因此集体改形,
/// 而这件事与它们的职责无关。
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));

pub fn with_cache<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    // 锁中毒 = 有 panic 发生在持锁期间(度量本身不 panic,见 dirstats 头注);
    // 缓存不是真相,中毒就重开一份,绝不让"目录多大"卡死总览。
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// 取一次观测:新鲜值直接回,否则现扫并回填。
///
/// **必须只在 `spawn_blocking` 里调**(最坏 2 秒挂钟,不能占 async worker)。
/// `dir` 为 None(路径拿不到)→ None,不许扫"猜出来的路径"。
pub fn observe(dir: Option<&Path>) -> Option<DirStat> {
    let dir = dir?;
    if let Some(hit) = with_cache(|c| c.fresh(dir, Instant::now())) {
        return Some(hit);
    }
    // 目录不存在 = "有多大"这件事无从谈起。报 0 会把"没有这个目录"说成"目录是空的",
    // 那是谎报;报 partial 的下限 0 同样误导。故 **None**(下发侧整组 null,见 host_view::storage)。
    // 存在但读不开(权限)是另一档:那是"有东西但我数不全",照扫,得 partial。
    if !dir.exists() {
        return None;
    }
    let stat = dirstats::dir_size(dir);
    with_cache(|c| c.put(dir, stat.clone(), Instant::now()));
    Some(stat)
}

/// 事件失效:清掉 `dir` 本体与它子树下的所有观测(调用点见 bootstrap 的装/卸/切版本)。
pub fn invalidate(dir: &Path) {
    with_cache(|c| {
        c.invalidate(dir);
        c.invalidate_under(dir);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(bytes: u64) -> DirStat {
        DirStat {
            bytes,
            files: 1,
            dirs: 1,
            skipped: 0,
            partial: false,
        }
    }

    #[test]
    fn fresh_hit_and_expiry() {
        let mut c = Cache::default();
        let dir = Path::new("D:\\versions\\airsnip\\0.14.0");
        let t0 = Instant::now();
        c.put(dir, stat(100), t0);
        assert_eq!(
            c.fresh(dir, t0 + Duration::from_secs(1)).unwrap().bytes,
            100
        );
        // TTL 之后当没有(调用方重扫覆盖),不许端陈账
        assert!(c.fresh(dir, t0 + TTL + Duration::from_millis(1)).is_none());
        // 过期槽位还在表里(下一次 put 覆盖),只判"新不新鲜"不做后台清理
        assert_eq!(c.len(), 1);
    }

    /// **子树失效必须整棵同灭,且两个方向都不许错**:
    /// - 欠清方向:`versions/<id>` 下所有层级(版本目录本体 + 它里面的嵌套条目)一起没 ——
    ///   残留一条就等于卸载/切版本后继续显示上一个版本的体积,且 300s 内不自纠;
    /// - 过清方向:`versions/airsnip_1.1.1` 与 `versions/airsnip` 只差一个下划线尾巴,
    ///   是**兄弟**不是儿子(bg-artifact 的落位形状是 `versions/<id>/<entry>_<version>`),
    ///   字符串前缀匹配会把它一起杀掉;别的模块目录同理不受牵连。
    #[test]
    fn invalidate_under_clears_all_descendants_and_no_sibling() {
        let now = Instant::now();
        let base = Path::new("D:\\versions\\airsnip");
        let v1 = base.join("0.14.0");
        let v2 = base.join("0.15.0");
        let nested = v2.join("assets").join("icons");
        let sibling = Path::new("D:\\versions\\airsnip_1.1.1");
        let other = Path::new("D:\\versions\\frpc\\0.60.0");
        let mine = [base, v1.as_path(), v2.as_path(), nested.as_path()];
        let not_mine = [sibling, other];

        let mut c = Cache::default();
        for d in mine.iter().chain(not_mine.iter()) {
            c.put(d, stat(1), now);
        }
        assert_eq!(c.len(), 6, "六条槽位都放进去了才有判定意义");
        assert_eq!(
            c.invalidate_under(base),
            4,
            "整棵子树同灭:prefix 自身 + 两个版本目录 + 版本目录里的嵌套条目"
        );
        for d in mine {
            assert!(
                c.fresh(d, now).is_none(),
                "{} 属于 airsnip 子树,必须已被清掉",
                d.display()
            );
        }
        assert_eq!(c.len(), 2, "只剩兄弟目录与别的模块各一条");
        for d in not_mine {
            assert!(
                c.fresh(d, now).is_some(),
                "{} 不是 prefix 的后代,不许被过清:{}",
                d.display(),
                if sibling == d {
                    "airsnip_1.1.1 是兄弟不是儿子"
                } else {
                    "跨模块"
                }
            );
        }
    }

    /// 精确失效:命中即删、二次是 no-op(不是错误)、不碰任何其它槽位。
    #[test]
    fn invalidate_exact_is_targeted_and_idempotent() {
        let now = Instant::now();
        let base = Path::new("D:\\versions\\airsnip");
        let v1 = base.join("0.14.0");
        let v2 = base.join("0.15.0");
        let mut c = Cache::default();
        for d in [base, v1.as_path(), v2.as_path()] {
            c.put(d, stat(1), now);
        }
        assert_eq!(c.len(), 3);
        assert!(c.invalidate(&v1), "刚放过必须能精确清掉");
        assert!(!c.invalidate(&v1), "清第二次是 no-op");
        assert!(c.fresh(base, now).is_some() && c.fresh(v2.as_path(), now).is_some());
        assert_eq!(c.len(), 2, "精确档一条都不许多删");
    }

    /// Windows 键归一:同一条目录的两种大小写写法必须共用一个槽位,
    /// 否则失效只命中一种写法,另一种继续端旧数(= 用户看到已删版本的体积)。
    #[cfg(windows)]
    #[test]
    fn cache_keys_fold_case_on_windows() {
        let now = Instant::now();
        let mut c = Cache::default();
        let written = Path::new("D:\\Versions\\AirSnip\\1.0");
        let queried = Path::new("d:\\versions\\airsnip\\1.0");
        c.put(written, stat(42), now);
        assert_eq!(c.len(), 1, "同一目录的两种写法只能有一个槽位");
        assert_eq!(
            c.fresh(queried, now).map(|s| s.bytes),
            Some(42),
            "按另一种写法查必须命中同一条"
        );
        assert!(
            c.invalidate(queried),
            "按另一种写法失效也必须命中(欠清 = 旧账冒充现值)"
        );
        assert!(c.is_empty());
        // verbatim(`\\?\`)路径按 OS 语义本就大小写敏感:不参与折叠
        let mut v = Cache::default();
        v.put(Path::new(r"\\?\D:\Data\AirSnip"), stat(7), now);
        assert_eq!(v.len(), 1);
        assert!(
            v.fresh(Path::new(r"\\?\D:\data\airsnip"), now).is_none(),
            "verbatim 路径折叠大小写会把两个真不同的目录并成一个槽位"
        );
    }

    /// 非 Windows:大小写敏感是平台事实,顺手折叠会把两个真不同的目录并成一个槽位。
    #[cfg(not(windows))]
    #[test]
    fn cache_keys_stay_case_sensitive_elsewhere() {
        let now = Instant::now();
        let mut c = Cache::default();
        c.put(Path::new("/data/AirSnip/1.0"), stat(42), now);
        assert_eq!(c.len(), 1);
        assert!(
            c.fresh(Path::new("/data/airsnip/1.0"), now).is_none(),
            "大小写敏感的平台上这是两条不同目录"
        );
        assert!(!c.invalidate(Path::new("/data/airsnip/1.0")));
        assert_eq!(c.len(), 1, "不许把别的槽位带下水");
    }

    /// 真树上:不存在的目录 → None(不是"0 字节"),存在的空目录 → Some(bytes=0, partial=false)。
    /// 这一档区分是"没有数据目录"与"数据目录是空的"的唯一诚实表达。
    #[test]
    fn missing_dir_is_none_while_empty_dir_is_zero() {
        let base = std::env::temp_dir().join(format!("bgsizes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let empty = base.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let ghost = base.join("never_created");
        assert!(observe(Some(&ghost)).is_none(), "不存在不许报 0");
        let st = observe(Some(&empty)).expect("空目录也是目录,必须有数");
        assert_eq!(st.bytes, 0);
        assert!(!st.partial, "空目录是完整事实,不是「至少 0」");
        // 第二次同路径 → 命中缓存(路径没变、TTL 未到)
        assert_eq!(observe(Some(&empty)).unwrap().bytes, 0);
        // 回填后精确失效可再拿到洞
        invalidate(&empty);
        assert!(with_cache(|c| c.fresh(&empty, Instant::now())).is_none());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// 事件失效优先于 TTL:装完立刻重扫,拿到的必须是新数(过期槽位不得存活)。
    #[test]
    fn event_invalidation_beats_ttl() {
        let mut c = Cache::default();
        let dir = Path::new("D:\\versions\\airsnip\\1.0.0");
        let now = Instant::now();
        c.put(dir, stat(1), now);
        c.invalidate(dir);
        assert!(
            c.fresh(dir, now).is_none(),
            "TTL 未到也必须有洞:安装刚改过这个目录"
        );
        c.put(dir, stat(2_000_000), now);
        assert_eq!(c.fresh(dir, now).unwrap().bytes, 2_000_000);
    }
}
