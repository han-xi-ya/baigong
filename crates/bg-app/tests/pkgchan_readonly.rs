//! 包渠道形态(MSIX)**只读半步**的装配根闸(D39)。
//!
//! **零 PowerShell、零网络、零真系统状态**:注册轴走注入的假探针
//! (`bg_app::pkgchan::PackageProbe`)。为什么必须注入 —— 这条链上最要紧的判据是
//! **「查询失败 ≠ 未安装」**,而真查询起子进程、没法造故障;只有假探针能把这一档钉住
//! (档案 #32:副作用不增加判据强度,只增加对机主的伤害)。
//! 缓存轴用临时目录(不存在 = 空清单,是事实不是失败)。

use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use bg_artifact::spec::Spec;
use bg_modules::nanazip::Registration;
use bg_win32::apppackage::Identity;

/// 假探针:三档结果 + 记录激活是否被执行。
struct FakeProbe {
    /// `Ok(Some)` = 在册;`Ok(None)` = 系统里没注册;`Err` = 查询本身失败
    query_result: Mutex<Result<Option<Registration>, String>>,
    activated: AtomicBool,
    activate_result: Mutex<Result<(), String>>,
}

impl FakeProbe {
    fn new(r: Result<Option<Registration>, String>) -> Arc<Self> {
        Arc::new(Self {
            query_result: Mutex::new(r),
            activated: AtomicBool::new(false),
            activate_result: Mutex::new(Ok(())),
        })
    }
    /// 假探针必须拿到与生产同一份身份,否则"两轴同源"这件事没被验到。
    fn expect_id(id: &Identity) {
        assert_eq!(
            (
                id.name.as_str(),
                id.family.as_str(),
                id.publisher.as_str(),
                id.app_id.as_str()
            ),
            (
                "40174MouriNaruto.NanaZip",
                "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc",
                "CN=E310A153-74A9-4D81-800B-857A8D58408A",
                "NanaZip.Modern",
            ),
            "探针收到的身份与 spec 常量不符(映射写错了)"
        );
    }
}

impl bg_app::pkgchan::PackageProbe for FakeProbe {
    fn query(&self, id: &Identity) -> Result<Option<Registration>, String> {
        Self::expect_id(id);
        // 每次调用都取同一份结果(总览会调一次;激活前置再调一次)
        let guard = self.query_result.lock().unwrap();
        match &*guard {
            Ok(Some(r)) => Ok(Some(r.clone())),
            Ok(None) => Ok(None),
            Err(e) => Err(e.clone()),
        }
    }
    fn activate(&self, id: &Identity) -> Result<(), String> {
        Self::expect_id(id);
        self.activated.store(true, Ordering::SeqCst);
        let guard = self.activate_result.lock().unwrap();
        match &*guard {
            Ok(()) => Ok(()),
            Err(e) => Err(e.clone()),
        }
    }
}

fn registered(version: &str) -> Option<Registration> {
    Some(Registration {
        name: "40174MouriNaruto.NanaZip".into(),
        family: "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc".into(),
        publisher: "CN=E310A153-74A9-4D81-800B-857A8D58408A".into(),
        version: version.into(),
        package_full_name: format!("40174MouriNaruto.NanaZip_{version}_x64__gnj4mf6z9tkrc"),
    })
}

/// 每个用例一套独立临时根(并发用例不共享,也不碰机主的 `%APPDATA%`)。
fn temp_root(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("bgpkg_{}_{}", tag, std::process::id()))
}

fn nanazip() -> &'static Spec {
    bg_modules::nanazip::spec()
}

/// **在册就报在册**:机主现状(7.0.1882.0 由商店/hanxi 装,百工缓存里没有它的包)。
/// 已装档必须来自查询而不是缓存目录 —— 拿目录当已装必然说谎。
#[test]
fn registered_version_comes_from_query_not_from_cache_dir() {
    let root = temp_root("registered");
    std::fs::create_dir_all(&root).unwrap();
    let probe = FakeProbe::new(Ok(registered("7.0.1882.0")));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let facts = rt.block_on(bg_app::pkgchan::local_facts(nanazip(), root.clone(), probe));
    assert_eq!(
        facts.installed,
        vec!["7.0.1882.0".to_string()],
        "已装档取查询结果"
    );
    assert_eq!(facts.current.as_deref(), Some("7.0.1882.0"));
    assert!(
        facts.installed_error.is_none(),
        "{:?}",
        facts.installed_error
    );
    assert!(facts.phrase.contains("已注册"), "{}", facts.phrase);
    // 缓存轴是另一条命:这个根里没有包清单,话术不能因此改口
    assert!(facts.cached.is_empty(), "{:?}", facts.cached);
    // 实例档 = 不托管进程(既不是 absent 也不是 unconfirmed)
    assert_eq!(facts.status, bg_app::pkgchan::STATUS_UNMANAGED);
    let _ = std::fs::remove_dir_all(&root);
}

/// **查询失败这一档**:不许落到"未安装"。这是整条链最容易被写错的地方 ——
/// `Ok(None)` 与 `Err` 都拿不到版本号,但只有前者是事实、后者是无知。
#[test]
fn query_failure_is_never_reported_as_uninstalled() {
    let root = temp_root("queryfail");
    let probe = FakeProbe::new(Err("PowerShell 通道超时".into()));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let facts = rt.block_on(bg_app::pkgchan::local_facts(nanazip(), root.clone(), probe));
    assert!(facts.installed.is_empty());
    let err = facts.installed_error.expect("查询失败必须有分通道报错");
    assert!(err.contains("查询失败"), "{err}");
    assert!(facts.phrase.contains("无法确认"), "{}", facts.phrase);
    assert!(
        !facts.phrase.contains("未安装"),
        "把「不知道」说成「没装」就是谎报:{}",
        facts.phrase
    );
    // 状态档仍然是"不托管进程":查询失败不改变"这个形态没有可探进程"的事实
    assert_eq!(facts.status, bg_app::pkgchan::STATUS_UNMANAGED);
    let _ = std::fs::remove_dir_all(&root);
}

/// `Ok(None)` = 系统里确实没注册 → 这才是"未安装"这句话的合法场合。
#[test]
fn absent_registration_is_the_only_not_installed_case() {
    let root = temp_root("absent");
    let probe = FakeProbe::new(Ok(None));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let facts = rt.block_on(bg_app::pkgchan::local_facts(nanazip(), root.clone(), probe));
    assert!(facts.installed.is_empty());
    assert!(
        facts.installed_error.is_none(),
        "{:?}",
        facts.installed_error
    );
    assert!(facts.phrase.contains("未安装"), "{}", facts.phrase);
    let _ = std::fs::remove_dir_all(&root);
}

/// 激活:先确认在册再执行(hanxi `nanazip/service.go:188` 同序)。
#[test]
fn activate_requires_registration_first() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    // 未注册 → 拒,且**一次激活都不发**(不拿 explorer 撞运气)
    let probe = FakeProbe::new(Ok(None));
    let reply = rt.block_on(bg_app::pkgchan::activate(nanazip(), probe.clone()));
    assert!(reply.0.get("error").is_some(), "{:?}", reply.0);
    assert!(
        reply.0["error"].as_str().unwrap().contains("尚未注册"),
        "{:?}",
        reply.0
    );
    assert!(!probe.activated.load(Ordering::SeqCst), "未在册却发了激活");

    // 查询失败 → 也拒(不知道在不在册,就不该动手)
    let probe = FakeProbe::new(Err("通道炸了".into()));
    let reply = rt.block_on(bg_app::pkgchan::activate(nanazip(), probe.clone()));
    assert!(
        reply.0["error"]
            .as_str()
            .unwrap()
            .contains("激活前确认失败"),
        "{:?}",
        reply.0
    );
    assert!(!probe.activated.load(Ordering::SeqCst));

    // 在册 → 执行,回执说清"后续状态不追"(零托管进程,不冒领"已打开")
    let probe = FakeProbe::new(Ok(registered("7.0.1882.0")));
    let reply = rt.block_on(bg_app::pkgchan::activate(nanazip(), probe.clone()));
    assert!(probe.activated.load(Ordering::SeqCst), "在册却没激活");
    assert_eq!(reply.0["ok"], true, "{:?}", reply.0);
    let note = reply.0["note"].as_str().unwrap();
    assert!(note.contains("不托管"), "{note}");

    // 激活本身失败 → 如实报错,不改口成成功
    let probe = FakeProbe::new(Ok(registered("7.0.1882.0")));
    *probe.activate_result.lock().unwrap() = Err("系统拒了".into());
    let reply = rt.block_on(bg_app::pkgchan::activate(nanazip(), probe));
    assert!(
        reply.0["error"].as_str().unwrap().contains("激活失败"),
        "{:?}",
        reply.0
    );
}

/// 装卸链未接线的动词:**拒绝而不是假成功**,且话术点名"哪一半没接"。
#[test]
fn unwired_verbs_refuse_with_the_missing_half_named() {
    // **2026-12-06 批 A 后收窄**:名单里只剩 启动/停止。安装与卸载已经接上真链
    // (`bootstrap::hosted_action_package` + `pkgchan::install_from_bundle/uninstall`),
    // 原来这条把"安装/卸载"也圈进来是**侥幸绿**:refuse 的措辞里带着"已接的是 安装 / 卸载 /
    // 删缓存 / 激活",`err.contains("安装")` 因此恒真 —— 一条恒真的断言不钉任何事实,
    // 与档案 #39(数错符号就造假案)同族。名单按现状收窄,判据跟着变严。
    for verb in ["启动", "停止"] {
        let reply = bg_app::pkgchan::refuse(nanazip(), verb);
        let err = reply.0["error"].as_str().unwrap_or_default();
        assert!(err.contains(verb), "{verb} 的拒语要认得出是哪颗钮:{err}");
        assert!(err.contains("还没做"), "不许把未接线说成失败:{err}");
        assert!(err.contains("MSIX"), "要说清形态:{err}");
    }
    // 反向闸:已接的四条**不该**再落到这句拒语上 —— 判据落在 `refuse` 里的
    // `debug_assert`(见 pkgchan.rs),另有 `#[should_panic]` 用例钉住。
    // 这里刻意不写"拒语文本里不许出现'安装'"那种断言:那句话在拒语的括号里恒在场,
    // 断言会绿得没有意义(上一条注释说的就是这个坑)。
}

/// **已接线的动词不许走 `refuse`**:包渠道的装/卸/删缓存/激活四条 2026-12-06 已落装配根,
/// 再落进这句"接线还没做"就是拿旧读数给屏上撒谎。`refuse` 里的 `debug_assert` 当场炸,
/// 这条用例钉住"炸"这个行为(debug 构建是测试构建,所以闸吃得到)。
#[test]
#[should_panic(expected = "已接线的动词不许走 refuse")]
fn wired_verbs_never_reach_the_unwired_refusal() {
    let _ = bg_app::pkgchan::refuse(nanazip(), "安装");
}

/// 缺席判据的源头:包渠道 = 装卸未接线;解包形态 = 照旧可用。
/// 这一位直接决定 UI 摆不摆「安装」钮与启停整块(漏一处就是假钮或凭空少钮)。
#[test]
fn channel_wired_bit_matches_form() {
    // **2026-12-06 批 A 翻向**:包渠道装卸链已落装配根(`pkgchan::{preflight_install,
    // install_from_bundle, uninstall, remove_cache}` + `bootstrap::hosted_action_package`,
    // 闸在 `msix_orchestration.rs` 27 条)。这条断言原来钉的是"没接就不许标可用",
    // 现在钉的是反面:**接了就不许继续标不可用**(反向谎报同样是把界面与实现分家)。
    assert!(
        bg_app::host_view::install_chain_wired(nanazip()),
        "包渠道装卸链已接线,继续报 false 就是把能用的说成不能用"
    );
    assert!(
        bg_app::host_view::install_chain_wired(bg_modules::airsnip::spec()),
        "解包形态不能被新判据误伤(启停钮会凭空消失)"
    );
    assert!(bg_app::pkgchan::is_package_channel(nanazip()));
    assert!(!bg_app::pkgchan::is_package_channel(
        bg_modules::airsnip::spec()
    ));
}

/// 探活与命令面都要认这个形态:
/// ① `instance_probe` 不许落到 `absent`(状态词表里那档 = 还没安装),而常驻轮询与
///    总览共用这一条判据 —— 漏一处就是"徽标每 5 秒自己说没装"(档案 #35 同一族);
/// ② `Start` 走**真实 dispatch 路径**必须被拒,且不落到 Guard 去 spawn 一个不存在的 exe。
#[test]
fn probe_and_commands_go_through_the_real_paths() {
    let root = temp_root("probe");
    std::fs::create_dir_all(root.join("versions")).unwrap();
    let core = Arc::new(bg_app::Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: bg_rpc::Router::new(64).0,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: root.join("versions"),
        data_root: root.clone(),
        state_root: root.clone(),
        guards: Arc::new(std::sync::Mutex::new(Default::default())),
        hosted_inflight: std::sync::Mutex::new(Default::default()),
        kill_tokens: std::sync::Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });

    // ① 观测侧
    let targets = bg_app::pump::hosted_targets(&core);
    assert!(
        targets.iter().any(|s| s.id == "nanazip"),
        "包渠道模块没进观测面 = 徽标永远不动"
    );
    let round = core
        .runtime
        .block_on(bg_app::pump::observe_round(&core, &targets));
    let row = round
        .iter()
        .find(|(id, _)| id == "nanazip")
        .expect("一轮观测必须给出 nanazip(不是跳过)");
    assert_eq!(
        row.1.status,
        bg_app::pkgchan::STATUS_UNMANAGED,
        "{:?}",
        row.1
    );
    assert_eq!(row.1.pid, None, "零托管进程不该有 pid");
    assert!(
        !bg_app::bootstrap::instance_present(&row.1.status),
        "unmanaged 不许被当成「有实例在场」"
    );

    // ② 命令侧:Start 走真实 dispatch,拿拒语而不是假成功
    let mut sub = core.router.subscribe();
    core.runtime.block_on(bg_app::bootstrap::dispatch(
        &core,
        bg_rpc::Command::Hosted {
            request_id: 71,
            module: "nanazip".into(),
            call: bg_rpc::HostedCommand::Start,
        },
    ));
    let reply = loop {
        if let Some(bg_rpc::Event::HostedReply { reply, .. }) = sub.try_recv() {
            break reply;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let err = reply.0["error"].as_str().unwrap_or_default();
    assert!(err.contains("还没做"), "未接线必须如实说没接线:{err}");
    assert!(err.contains("启动"), "拒语要认得出是哪颗钮:{err}");
    // 一条进程都没起:守卫表必须还是空的
    assert!(
        core.guards.lock().unwrap().is_empty(),
        "包渠道的 Start 落到了 Guard = 会去 spawn 不存在的 exe"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 能力面下发档:包渠道必须报"无主窗、不托管进程、装卸未接线"。
/// 这三颗位直接决定界面上有哪几颗钮 —— 真机截图里出现过一颗孤零零的「唤窗」,
/// 先把下发面钉死,再判断是渲染层的问题还是数据层的问题。
#[test]
fn capabilities_report_the_package_channel_shape() {
    let caps = bg_app::host_view::capabilities(nanazip(), &temp_root("caps"));
    assert_eq!(
        caps["has_main_window"], false,
        "包渠道无主窗:这一位为 true 就是界面上那颗「唤窗」的来源"
    );
    assert!(
        caps["actions"]
            .as_array()
            .map(|a| a.len() == 1 && a[0]["id"] == "packages.remove_cache")
            .unwrap_or(false),
        "remove_cache 已接线(2026-12-06 批 A)⇒ 只许下发这一颗,别的动词一条都不许出现:{caps:?}"
    );
    // 对照:解包形态也不能被"顺手"改成 true —— frpc 是无窗 CLI,它的主窗位同样是 false。
    // (这条不是走过场:它钉的是"这一位来自 spec,不来自形态判据";若哪天有人拿
    // `install_channel` 去推 `has_main_window`,frpc/airsnip 这两家会当场翻红。)
    let registry = bg_modules::Registry::from_inventory();
    let other = registry
        .get("frpc")
        .and_then(|m| m.spec())
        .expect("frpc 应在册且有 spec");
    let other_caps = bg_app::host_view::capabilities(other, &temp_root("caps2"));
    assert_eq!(
        other_caps["has_main_window"], false,
        "frpc 是无窗 CLI:主窗位必须照 spec 声明,不能由形态判据推"
    );
    assert!(
        bg_app::host_view::install_chain_wired(other),
        "解包形态的装卸链是已接线的(不能被包渠道判据带偏)"
    );
}
