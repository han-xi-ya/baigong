//! papertodo 的 spec/方言**离线判据闸** —— 零网络、零下载、零进程、零弹框、
//! 零读写机主文件(唯一的文件系统动作是 `None`:本家连合成夹具都不需要)。
//!
//! 取证来源:hanxi `internal/modules/papertodo/` 逐文件读 + 上游 v3.40 的
//! README/源码/GitHub API **读取**(全程未下载任何包文件),结果单源落在
//! `src/papertodo/facts.rs`;本文件只吃那份表,不再碰网络。
//!
//! **本家要钉住的三件真问题(任务书口径)**
//! 1. **argv 词表是取证结果**:上游**确有**公开命令行(v3.40 README.md:203-221 +
//!    `src/StartupCommand.cs:90-95`),但**冷启动恒零参数**(hanxi `instance.go:126-130`
//!    的 `sup.Spec` 不填 Args + `:111` 原注「无后台启动 CLI」)⇒ 词表只属信使通道。
//!    逐条词形/别名/出处/「hanxi 到底带不带」都在 `facts::COMMANDS`,本闸逐条核出处形状,
//!    并钉死 `spec.process.args` 为空:任何出现在 args 里的词都是编造。
//! 2. **数据随套件 ⇒ 卸载话术必须点名会删掉什么**:便签数据就在 exe 同目录
//!    (一手 `StateStore.cs:25-27,35-36` + `NoteImageStore.cs:43`),而百工引擎的卸载是
//!    `remove_dir_all`(`bg-artifact/src/tree.rs:328-344`)⇒ **删托管目录 = 连便签一起删**。
//!    hanxi 那句「卸载只删程序、数据原地保留」在本家不许照抄(照抄就是让机主丢数据)。
//! 3. **提权两条轴都为 false 且不降级任何动作**:上游清单无 requestedExecutionLevel。
//!
//! **为什么不依赖注册表**:`pub mod papertodo;` 由主会话代加(lib.rs 归他人),本闸用
//! `#[path]` 把 mod.rs(连带 facts.rs/spec.rs)编进测试 crate,并配 registry/trait_ 两个
//! 别名模块与一枚同形 `register_module!`。注册行落地后可换成
//! `use bg_modules::papertodo::{self, facts, spec};`,**判据一字不改**(quicklook/piik 同法)。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::spec::{
    ActionSupport, AssetRule, IdlePolicy, InstalledProof, Messenger, ProofClass, Quirks,
    QuitSignal, Residue, SpawnFlags, ToolAction,
};
use bg_modules::trait_::Module;
use registry::{group_title, CatalogEntry, KindTag};
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{group_title, CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里:注册行归主会话,
    // 但方言的 rpc 面必须在**本波**就被判据咬住(词表与能力位一致性全靠它)。
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身(路径式宏调用要求宏在 crate 根可见)。
#[macro_export]
macro_rules! register_module {
    ($entry:expr, $ty:ty) => {
        inventory::submit! {
            bg_modules::registry::Registration {
                entry: $entry,
                ctor: || Box::new(<$ty>::default()),
            }
        }
    };
}

#[path = "../src/papertodo/mod.rs"]
mod papertodo;

use papertodo::facts;

fn s() -> &'static bg_artifact::spec::Spec {
    &papertodo::spec::SPEC
}

fn action(id: &str) -> ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("papertodo 的声明面缺动作 {id}"))
        .clone()
}

/// 方言 rpc 调用器(零 IO:每个方法只投影判据字面量,不碰进程/磁盘/网络)。
async fn dialect(method: &str) -> Value {
    papertodo::Papertodo::default()
        .rpc(method, json!({}))
        .await
        .unwrap_or_else(|e| panic!("方言方法 {method:?} 不该报错: {e}"))
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 用 API 原样串)。
fn asset(name: &str, size: u64, digest: &str) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/snownico0722/PaperTodo/releases/assets/{name}"),
        browser: Some(format!(
            "https://github.com/snownico0722/PaperTodo/releases/download/v3.40/{name}"
        )),
        size: Some(size),
        digest: Some(format!("sha256:{digest}")),
    }
}

/// v3.40 的**真实资产矩阵**(2026-12-06 `releases/latest` 逐条读取,三枚,不增不减;
/// 数组顺序即 API 返回顺序:no-runtime → self-contained → win7BestEffort)。
fn v340_assets() -> Vec<Asset> {
    vec![
        asset(
            facts::LATEST_GA_ASSET_NR,
            facts::VARIANT_NO_RUNTIME_BYTES,
            "a5b699702e45f51f10a44df2a102150c083de34fb7b9e02f979dcdbed5f81731",
        ),
        asset(
            facts::LATEST_GA_ASSET_SC,
            facts::LATEST_GA_SC_BYTES,
            facts::LATEST_GA_SC_SHA256,
        ),
        asset(
            facts::LATEST_GA_ASSET_WIN7,
            71_346_111,
            "b0b7c21c1b696c43521f889f3322391b5280cf9454d3655d339e1a1ceafdabf9",
        ),
    ]
}

/// v3.0.1 的真实资产(更早的命名形制:双后缀 + 一枚 SHA256SUMS.txt 清单)。
fn v301_assets() -> Vec<Asset> {
    vec![
        asset(
            "PaperTodo-v3.0.1-win-x64-no-runtime-uncompressed.exe",
            2_305_492,
            "0000000000000000000000000000000000000000000000000000000000000000",
        ),
        asset(
            "PaperTodo-v3.0.1-win-x64-self-contained-compressed.exe",
            71_292_896,
            "1111111111111111111111111111111111111111111111111111111111111111",
        ),
    ]
}

// ───────────────────────── 1. 形制:裸 EXE 的三处同名 ─────────────────────────

#[test]
fn bare_exe_shape_names_one_file_in_one_dir() {
    let sp = s();
    assert!(
        matches!(sp.asset, AssetRule::InstallerOnly { .. }),
        "单文件裸 EXE 没有容器可拆 ⇒ 资产档只能是 InstallerOnly(rufus 同族先例)"
    );
    assert_eq!(sp.layout.anchor, facts::EXE_NAME);
    assert_eq!(
        sp.process.exe, sp.layout.anchor,
        "§6.1 第 1 条:裸 EXE 通路的已装真相 / 账本 exe / 启动路径必须是同一枚定名"
    );
    // 交付名与定名同族(都是 .exe):install_bare_exe 的名义档,扩展名不同族当场拒
    let rows = v340_assets();
    let picked = sp
        .asset
        .pick(&rows, facts::LATEST_GA_TAG)
        .expect("v3.40 的真实资产里该挑出一枚");
    assert_eq!(
        std::path::Path::new(&picked.name)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        std::path::Path::new(&sp.process.exe)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        "交付资产名与落盘定名扩展名不同族 ⇒ 装配根会把容器洗成可执行体那条路上拒装"
    );
    let ch = &sp.install_channel;
    assert_eq!(ch.proof(), InstalledProof::DirAnchor);
    assert!(
        ch.hosts_process(),
        "JobObject 托管启停是本页的核心(hanxi instance/prober.go:22-26)"
    );
    assert_eq!(ch.residue(), Residue::DirOnly);
    assert!(
        !sp.layout.tree_prefix.is_empty(),
        "目录名 = tree_prefix + 版本(tree.rs:389-394):本家的便签数据随目录走,前缀为空就是把不同版本叠进同一目录互相覆盖"
    );
    assert!(
        sp.layout.required.is_empty(),
        "必含件只有锚点 exe:data.json/图片库/plugins 都是运行期产物(facts::DATA_FILES 的一手落点),钉成拒装条件 = 全新安装一律装不上(#146 同族)"
    );
}

// ─────────────────── 2. argv 词表:取证结论 + 零参数冷启动 ───────────────────

#[tokio::test]
async fn cold_start_is_zero_arg_and_every_word_has_a_source() {
    let sp = s();
    // 结论之一:**拉起不带任何参数**(三条同向实证见 facts::COLD_START_ARGS)
    assert!(
        sp.process.args.is_empty(),
        "papertodo 的冷启动 args 必须为空(hanxi instance.go:126-130 的 sup.Spec 没有 Args + \
         :111 原注『无后台启动 CLI』);实际是 {:?} —— args 里出现任何词形都是编造",
        sp.process.args
    );
    assert!(
        sp.process.env.is_empty() && facts::ENV_INJECTION_POINTS == 0,
        "全模块无 env 注入点(grep 实测),填了就是给上游造一条它不读的配置路"
    );
    // 结论之二:**上游确有公开命令行**,词表逐条带出处(不许"看起来合理"的参数)
    assert!(
        !facts::COMMANDS.is_empty(),
        "词表为空 = 取证没做(任务书点名的本家前置项)"
    );
    for c in facts::COMMANDS {
        assert!(!c.word.is_empty(), "词形不许为空");
        assert!(!c.aliases.is_empty(), "「{}」没有别名清单", c.word);
        assert!(
            c.aliases
                .iter()
                .any(|a| *a == c.word.trim_start_matches('-')),
            "「{}」的规范词形必须出现在自己的等价词形里(别名表与词形不许两套账):{:?}",
            c.word,
            c.aliases
        );
        // 出处形状:必须落到 `文件:行号`(一手核对或 hanxi 落点),不接受"上游支持"这种空话
        let has_file_line =
            c.proof.contains('.') && c.proof.chars().find(|ch| ch.is_ascii_digit()).is_some();
        assert!(
            has_file_line,
            "「{}」的出处没有 `文件:行` 形状:{}",
            c.word, c.proof
        );
        assert!(
            c.effect.contains(".cs"),
            "「{}」的上游效果没指到源码落点:{}",
            c.word,
            c.effect
        );
    }
    // hanxi 真正带在 exe 上的词 = show / hide / exit(三条 instance.go 落点),一条不多一条不少
    let sent: Vec<&str> = facts::COMMANDS
        .iter()
        .filter(|c| c.hanxi_sends)
        .map(|c| c.word)
        .collect();
    assert_eq!(
        sent,
        facts::MESSENGER_WORDS.to_vec(),
        "hanxi 实际带的词表漂了"
    );
    assert!(
        facts::COMMANDS
            .iter()
            .all(|c| !c.word.contains("--mcp") && !c.aliases.contains(&"mcp")),
        "--mcp 只在上游 main(v4.0.0-beta2)出现,v3.40 的公开词表与 hanxi 的处置(module.go:24『不碰』)都不要它"
    );
    // 词表与 args 的关系必须说清:属于信使通道,不属于拉起
    let cli = dialect("cli.contract").await;
    assert_eq!(cli["has_public_cli"], json!(true), "本家不是『零 CLI 家』");
    assert_eq!(
        cli["cold_start_args"],
        json!([]),
        "方言说的零参数要与 spec.args 同值"
    );
    assert_eq!(cli["messenger_wired_in_baigong"], json!(false));
    assert_eq!(
        cli["words"].as_array().map(Vec::len),
        Some(facts::COMMANDS.len()),
        "方言投影的词表条数必须与 facts 同值(两处两张表 = 档案 #2)"
    );
}

// ─────────────── 3. 资产挑选:实测形制 + win7 盲点(引擎缺口) ───────────────

#[test]
fn asset_rule_picks_the_measured_self_contained_exe() {
    let sp = s();
    let rows = v340_assets();
    let picked = sp
        .asset
        .pick(&rows, facts::LATEST_GA_TAG)
        .expect("v3.40 该挑出资产");
    assert_eq!(
        picked.name,
        facts::LATEST_GA_ASSET_SC,
        "托管主资产 = self-contained 那版(零依赖,hanxi service.go:30 默认变体同值)"
    );
    assert_eq!(picked.size, Some(facts::VARIANT_SELF_CONTAINED_BYTES));
    assert_eq!(sp.id, "papertodo");
}

#[test]
fn legacy_and_variant_assets_are_excluded_by_their_names() {
    let sp = s();
    assert!(
        sp.asset.pick(&v301_assets(), "v3.0.1").is_none(),
        "v3.0.1 及更早的 -compressed/-uncompressed 命名必须被资产名本身挡掉 \
         (hanxi remote.go:199-202『变体不齐不入列表』的同一刀);挡不住就是 min_version 在替命名闸撒谎"
    );
    let names: Vec<String> = v340_assets().into_iter().map(|a| a.name).collect();
    assert!(
        names.iter().any(|n| n.contains(facts::WIN7_NAME_MARK)),
        "夹具必须来自真实 release 资产(API 实测 v3.40 三枚,含 win7BestEffort)"
    );
    // no-runtime 不在 pick 的命中面里(它不匹配 self-contained 后缀)⇒ 变体轴没有声明位
    assert!(
        matches!(&sp.asset, AssetRule::InstallerOnly { pattern } if !pattern.contains("no-runtime"))
    );
}

/// **本家第一拦路石的可执行形态**:百工 glob 只有"前缀 + 末段后缀"两段,锚不住版本号
/// 之后的 `win7BestEffort` 段 ⇒ 同一条 pattern 对 win7 件也成立,挑中谁取决于 API 的
/// 数组顺序。hanxi 用锚定正则避开这一刀(`version/remote.go:56-61` 原注逐字点名)。
/// 这条判据的存在理由:顺序变了会**静默换包**(装上的是 win7 专用构建),
/// 所以它必须被钉成"已知缺口"而不是没人知道的运气。
#[tokio::test]
async fn win7_variant_is_the_asset_rule_blind_spot() {
    let sp = s();
    let mut reordered = v340_assets();
    reordered.rotate_left(2); // win7BestEffort 排到最前
    let picked = sp
        .asset
        .pick(&reordered, facts::LATEST_GA_TAG)
        .expect("重排后仍应挑出一枚(否则本判据的形状变了)");
    assert!(
        picked.name.contains(facts::WIN7_NAME_MARK),
        "glob 若哪天能锚住中间那段,这条就该改成『win7 件永不命中』并同步销掉引擎缺口登记:\
         现在它命中了 ⇒ 数组顺序是唯一在挡着错包的事实:{picked:?}"
    );
    let vc = dialect("version.contract").await;
    assert!(
        vc["win7_blind_spot"]
            .as_str()
            .unwrap_or_default()
            .contains("资产数组顺序"),
        "缺口必须同时活在方言投影里,不许只写在 spec 注释里(档案 #2/#32):{vc}"
    );
}

// ───────────────────── 4. 摘要档与发布账(实测数值单源) ─────────────────────

#[test]
fn measured_release_ledger_is_consistent() {
    assert_eq!(facts::PRERELEASE_COUNT, facts::PRERELEASE_TAGS.len());
    assert_eq!(
        facts::ASSETS_WITHOUT_DIGEST,
        0,
        "2026-12-06 实测 56 枚资产全带 digest"
    );
    assert_eq!(
        facts::LATEST_GA_SC_SHA256.len(),
        64,
        "官方摘要必须是 64 位十六进制(hanxi normalizeDigest 的长度闸:remote.go:212-217)"
    );
    for a in v340_assets() {
        let d = a.digest.unwrap_or_default();
        assert!(
            d.starts_with("sha256:") && d.len() == 71,
            "API 的 digest 原样形制漂了:{}",
            a.name
        );
    }
    let sp = s();
    assert_eq!(
        sp.update.radar,
        bg_artifact::spec::RadarPolicy::StableOnly,
        "实测 21 条里 2 条预发布(v4.0.0-beta1/beta2),最新 GA 停在 v3.40 ⇒ 红点只认 stable"
    );
    assert!(
        !sp.radar_opt_out,
        "hanxi module.go:100-107 实现了 UpdateChecker ⇒ 本家进雷达(与 piik 的产品裁决退订相反)"
    );
    assert_eq!(
        sp.min_version, None,
        "更早版本的出局理由是资产命名形制,不是功能断层(facts::ASSET_LEGACY_SUFFIXES)"
    );
    assert!(sp.update.strip_suffixes.is_empty());
    assert_eq!(
        facts::TAG_PATTERN,
        r"^v\d+(\.\d+){1,2}$",
        "tag 形制闸单源 = hanxi remote.go:52 的 plainTag,改这里要同时改 hanxi 侧出处"
    );
}

// ─────────────── 5. 单实例 / 信使 / 状态词表(external 是真的) ───────────────

#[tokio::test]
async fn single_instance_is_a_local_mutex_and_the_button_is_earned() {
    let sp = s();
    assert_eq!(sp.process.mutex.as_deref(), Some(facts::MUTEX_NAME));
    assert!(
        !sp.process.mutex.as_deref().unwrap().contains("Global\\"),
        "上游用的是裸名(会话 Local 命名空间,hanxi probe_windows.go:12-14 源码实证),\
         写成 Global\\ 就是把单实例域夸大成整机"
    );
    assert!(
        !sp.quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "quicklook/termora 同判据:非 Global\\ ⇒ 这一位不置;单实例这件事由 process.mutex 表达"
    );
    assert!(
        sp.quirks.contains(Quirks::EXTERNAL_INSTANCES),
        "hanxi 是五态词表且有专职 5s 轮询(instance.go:15-24 + service.go:28,95-105)⇒ external 态真会出现"
    );
    assert!(matches!(
        sp.process.messenger,
        Some(Messenger::SecondInstance)
    ));
    assert!(
        !sp.process
            .messenger
            .as_ref()
            .is_some_and(|m| matches!(m, Messenger::NamedPipe { .. })),
        "管道服务端与载荷格式归上游(App.xaml.cs:49 + SingleInstanceHelper.cs:49-70),\
         百工不声明一条自己实现不了的协议"
    );
    // 管道名只作为取证出现在方言里,不进声明面当协议
    assert!(
        dialect("instance.form").await["single_instance"]["pipe"] == json!(facts::PIPE_NAME),
        "管道名要在判据投影里可见(它是信使通道的另一半),但不是 Messenger 的参数"
    );
    assert!(
        !sp.quirks.contains(Quirks::NO_KILL_ON_EXIT) && !sp.quirks.contains(Quirks::DATA_RELOCATE),
        "KILL_ON_CLOSE 恒在(instance/prober.go:22-26)+ 没有任何改道手段 ⇒ 两位都不置"
    );
}

#[tokio::test]
async fn windowed_app_without_a_window_lookup() {
    let sp = s();
    assert!(
        sp.has_main_window,
        "纸片就是窗口 + 托盘常驻(App.xaml.cs / README.md:192,196)⇒ 有自有窗是事实"
    );
    assert!(
        sp.has_main_window && !facts::HAS_UPSTREAM_MAIN_WINDOW_HUB,
        "上游 README.md:192『PaperTodo 没有主窗口』说的是**没有统一主窗/设置枢纽**(入口在托盘与主胶囊),\
         不是『该进程没有窗』:把 has_main_window 读成 false 会让 terminate 话术变成『没有窗口可投、\
         当场强杀』那句假话,而引擎确实能向该 PID 的纸片窗投优雅信号"
    );
    let form = dialect("instance.form").await;
    assert!(
        form["no_global_hub_window"]
            .as_str()
            .unwrap_or_default()
            .contains("没有主窗口"),
        "那句 README 必须在判据投影里留痕,不许被悄悄抹平,也不许被当成 has_main_window 的反证:{form}"
    );
    assert!(
        sp.process.window_class.is_none() && sp.process.window_title_like.is_none(),
        "hanxi 唤窗一律走 show 命令信使(instance.go:133-141),从不寻窗 ⇒ 填了就是声明一条没人走的路"
    );
    assert_eq!(
        sp.process.spawn_flags,
        SpawnFlags::empty(),
        "GUI 子系统程序刻意不做窗口干预(instance.go:124-125 原注,零 fork 承诺)"
    );
    assert_eq!(
        sp.process.quit_signal,
        QuitSignal::Immediate,
        "见 spec 的三重论证:优雅通道是 exit 信使,QuitSignal 没有那一档"
    );
    assert_eq!(
        sp.process.grace_ms,
        Some(facts::GRACE_MS),
        "3000ms 高于家族基准 2s,必须显式声明(hanxi instance.go:26-29)"
    );
    assert_eq!(sp.process.settle_timeout_ms, None);
    assert!(
        sp.process.detached_ok,
        "followOnExit 开关存在且默认关(store.go:19,28 + service.go:415)⇒ 默认活过宿主"
    );
    assert!(
        !sp.has_stdout_log,
        "Callbacks 只注册 OnState(instance.go:92),内核未注册即不取管道(supervisor.go:117-120)"
    );
    assert_eq!(sp.idle_policy, IdlePolicy::Never);
    assert!(!sp.idle_requires_window_closed);
    assert!(
        sp.config_dir.is_empty(),
        "数据与程序同目录 ⇒ 没有第二扇门;hanxi 自己的 papertodo.json 只存两个开关,不是用户数据"
    );
}

// ─────────────────── 6. 提权:两条轴都 false 且不降级任何钮 ───────────────────

#[tokio::test]
async fn elevation_is_absent_on_both_axes_and_demotes_nothing() {
    let sp = s();
    assert!(
        !sp.quirks.contains(Quirks::ELEVATE),
        "上游清单无 requestedExecutionLevel ⇒ asInvoker"
    );
    assert!(
        !sp.install_channel.requires_elevation(),
        "装这一步也不要管理员(填 true 会让装配根直接拒装:bootstrap.rs:2279-2284)"
    );
    assert!(
        facts::ELEVATION_EVIDENCE.contains("asInvoker"),
        "取证文本要把这一句留住"
    );
    // 因提权而 Unwired 的动作:一个都不许有(§6.3 第 3 行 + 任务书引擎事实 3)
    let unwired: Vec<&str> = sp
        .actions
        .iter()
        .filter(|a| a.served == ActionSupport::Unwired)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        unwired,
        vec!["open_window", "hide_papers"],
        "本家唯一的 Unwired 理由是信使通道零消费点(SecondInstance),不是提权通路;名单漂了就是有人拿缺口当挡箭牌"
    );
    for a in &sp.actions {
        for (state, text) in &a.title_for {
            for forbidden in ["需要管理员权限", "已为你提权", "提权后重试"] {
                assert!(
                    !text.contains(forbidden),
                    "{} 的「{state}」档许诺了提权:{text}",
                    a.id
                );
            }
        }
    }
    let ec = dialect("elevate.contract").await;
    assert_eq!(ec["required"], json!(false));
    assert_eq!(ec["not_blocked_by_unwired_elevation"], json!(true));
    assert_eq!(
        ec["install_step_elevation"],
        json!(sp.install_channel.requires_elevation())
    );
}

// ─────────── 7. 数据红线:删托管目录会连便签一起删(话术必须说准) ───────────

#[tokio::test]
async fn deleting_the_managed_dir_deletes_the_notes() {
    let sp = s();
    assert_eq!(
        sp.install_channel.residue(),
        Residue::DirOnly,
        "百工引擎只有『删落位目录』这一档;本家的目录里就装着数据(tree.rs:328-344)"
    );
    let note = &sp.uninstall_advisory;
    assert!(
        note.contains("整体删除") && note.contains("不可恢复"),
        "必须说清是整目录删除且不可逆(不许沿用 hanxi 的名单式删除口径):{note}"
    );
    for f in facts::DATA_FILES {
        assert!(
            note.contains(f),
            "卸载话术没点名会被删掉的数据文件「{f}」:{note}"
        );
    }
    assert!(
        note.contains("打开位置") && action("open_dir").label == "打开位置",
        "告知必须指向在场的迁出出口(那颗钮就是本 spec 声明的 open_dir):{note}"
    );
    assert_eq!(
        action("open_dir").served,
        ActionSupport::Wired,
        "出口钮不接线就等于只吓人不给路(装配根确有 open_dir 臂:bootstrap.rs:585,707-719)"
    );
    assert!(
        note.contains("hanxi") && note.contains("不同"),
        "两套卸载语义的差异必须当面说清,不许让用户拿 hanxi 的印象来点这颗钮:{note}"
    );
    // 数据落点的两套件账必须一致(方言与 spec 不许各说一套)
    let dl = dialect("data.locus").await;
    assert_eq!(dl["baigong_uninstall"]["keeps_data"], json!(false));
    assert_eq!(dl["hanxi_uninstall"]["keeps_data"], json!(true));
    assert_eq!(
        dl["shared_across_versions"],
        json!(facts::DATA_SHARED_ACROSS_VERSIONS)
    );
    assert_eq!(
        dl["shared_with_upstream_copy"],
        json!(sp.data_dir_shared_with_upstream)
    );
    assert!(
        !sp.data_dir_shared_with_upstream,
        "每个副本读自己那份目录(AppContext.BaseDirectory)⇒ 共享说法是谎报"
    );
    let files: Vec<String> = dl["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(files, facts::DATA_FILES.to_vec());
    // 退出的数据后果也必须先说(不能等点完再让他看见纸片消失)
    assert!(
        sp.quit_advisory.contains("快照"),
        "退出告示要点名最坏损失是『上一次快照之后的编辑』:{quit}",
        quit = sp.quit_advisory
    );
}

// ─────────────── 8. terminate 那颗钮:两份词表的必含件都齐 ───────────────

#[test]
fn terminate_phrases_pass_both_word_lists() {
    let a = action("terminate_external");
    assert_eq!(a.label, "结束外部实例");
    assert_eq!(a.scope, bg_artifact::spec::ActionScope::Module);
    assert_eq!(a.served, ActionSupport::Wired);
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    let ext = a
        .title_for
        .iter()
        .find(|(k, _)| k == "external")
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| panic!("缺 external 档话术"));
    // bg-app/tests/ui_navigation.rs:1618 那份更严的八条披露,逐字先在本闸里跑一遍
    for must in [
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "先弹确认框",
        "完整路径",
        "以回执为准",
    ] {
        assert!(ext.contains(must), "external 档缺披露「{must}」:{ext}");
    }
    // 有窗档的真伪按 spec 数据判(与两处判据同源):本家有自有窗 ⇒ 不许写无窗那两句
    assert!(s().has_main_window);
    assert!(
        ext.contains("默认先请它自行退出") && ext.contains("宽限耗尽才强杀"),
        "有窗模块必须说清先礼后兵的顺序:{ext}"
    );
    for forbidden in ["没有窗口可投", "当场强杀"] {
        assert!(
            !ext.contains(forbidden),
            "有窗模块不许用无窗话术「{forbidden}」:{ext}"
        );
    }
    assert!(
        ext.contains("显式退出型") || ext.contains("关窗不等于退出"),
        "上游 App.xaml:4 的 ShutdownMode=OnExplicitShutdown 必须在这句里可见,否则用户会以为关窗就退净:{ext}"
    );
    // 其余七档不许许诺只有在场才成立的确认流程,且要说清宾语或指向刷新
    for state in [
        "running",
        "starting",
        "quitting",
        "stopped",
        "absent",
        "unconfirmed",
        "failed",
    ] {
        let t = a
            .title_for
            .iter()
            .find(|(k, _)| k == state)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("terminate_external 缺「{state}」档"));
        assert!(
            !t.contains("先弹确认框"),
            "「{state}」档许诺了不在场的确认流程:{t}"
        );
        assert!(
            ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| t.contains(m)),
            "「{state}」档既没说清宾语也没指向刷新:{t}"
        );
    }
}

// ─────────────── 9. 导入:整套迁移(与"只搬 exe"那两家相反) ───────────────

#[test]
fn import_local_moves_the_whole_suite_and_is_wired() {
    let a = action("import_local");
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "实现面在 bg_app::importctl::import(引擎事实 2)"
    );
    assert_eq!(
        a.scope,
        bg_artifact::spec::ActionScope::Module,
        "版本是导入的产出不是宾语:标 Version 会让 requires_version 先把没宾语的请求拒掉"
    );
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    let joined = a
        .title_for
        .iter()
        .map(|(_, v)| v.as_str())
        .collect::<Vec<_>>()
        .join("|");
    assert!(
        joined.contains("数据") && joined.contains("托管目录"),
        "导入话术必须点名『连便签数据一起收编』(hanxi manager.go:377-379 原注):{joined}"
    );
    for state in ["absent", "stopped", "running", "external"] {
        assert!(
            a.title_for.iter().any(|(k, _)| k == state),
            "import_local 缺「{state}」档"
        );
    }
    assert!(
        joined.contains("运行"),
        "运行中拒导入的硬前置必须说得出(service.go:297-298)"
    );
}

// ────────────────────── 10. 身份与下发面(在册条目) ──────────────────────

#[test]
fn identity_and_catalog_entry_match_hanxi() {
    let sp = s();
    let e: &CatalogEntry = &papertodo::spec::ENTRY;
    assert_eq!(e.id, sp.id);
    assert_eq!(e.name_cn, sp.name_cn);
    assert_eq!(e.id, "papertodo");
    assert_eq!(e.kind, KindTag::Hosted);
    assert!(!e.hidden);
    // 分组归属 = hanxi catalog.go:346 的 Category 实测值(不是 Nav Group 的转述)
    assert_eq!(e.category, "efficiency");
    assert_eq!(group_title("efficiency"), "效率办公");
    // description 按 registry.rs:29-46 的「：」裁剪口径预裁,取 catalog.go:345 原句首段
    assert_eq!(e.description, "托管桌面便签 PaperTodo");
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");
    assert!(
        e.description.contains(' '),
        "形态闸:说明至少是一行含空格的话"
    );
    assert_eq!(e.aliases[0], "papertodo", "别名首词恒为 id");
    assert_eq!(sp.repo_url, facts::REPO_URL);
    assert_eq!(
        sp.shortcut_name, "PaperTodo",
        "字面量取 hanxi service.go:538 的第一参数"
    );
    assert!(
        action("create_shortcut").served == ActionSupport::Wired,
        "上游确有 CreateDesktopShortcut RPC(service.go:528-538)+ 引擎有 create_shortcut 臂 ⇒ 不是假入口"
    );
    assert_eq!(
        action("open_repo").proof_class,
        ProofClass::Unprovable,
        "浏览器拉起不回话(与在册各家同档)"
    );
}

// ───────────────── 11. 方言纯度:每条方法可投影,未知方法明确拒 ─────────────────

#[tokio::test]
async fn dialect_methods_are_pure_and_unknown_ones_refuse() {
    for m in [
        "cli.contract",
        "data.locus",
        "instance.form",
        "quit.params",
        "variant.contract",
        "version.contract",
        "elevate.contract",
    ] {
        let v = papertodo::Papertodo::default()
            .rpc(m, json!({}))
            .await
            .unwrap_or_else(|e| panic!("方言方法 {m:?} 必须可投影: {e}"));
        assert!(v.is_object(), "{m} 必须返回对象");
        assert!(
            v["proof"].is_string() || v["proof_all"].is_string() || v.get("proof").is_some(),
            "{m} 没有回指出处"
        );
    }
    let e = papertodo::Papertodo::default()
        .rpc("nonexistent.verb", json!({}))
        .await
        .expect_err("未知方言方法必须报错,不许静默成功");
    assert!(
        e.to_string().contains("unknown papertodo dialect method"),
        "拒语口径:{e}"
    );
    // 两颗未接线的钮落到方言只能拿到"未知方法"这一句(引擎不下发,方言不演)
    for verb in ["open_window", "hide_papers"] {
        let err = papertodo::Papertodo::default()
            .rpc(verb, json!({}))
            .await
            .expect_err("方言没有这两条动词的实现面,不得给出成功回执");
        assert!(
            err.to_string().contains("unknown papertodo dialect method"),
            "{verb} 的拒语必须点名未知方法:{err}"
        );
    }
    let q = dialect("quit.params").await;
    assert_eq!(
        q["baigong_today"],
        json!("Immediate"),
        "未接线时不许演优雅通道"
    );
    assert_eq!(q["grace_consumed_today"], json!(false));
    assert_eq!(q["grace_ms"], json!(Some(facts::GRACE_MS)));
    let cli = dialect("cli.contract").await;
    assert_eq!(
        cli["messenger_words_used_by_hanxi"],
        json!(facts::MESSENGER_WORDS),
        "信使词表与 spec 注释必须同值"
    );
    let vc = dialect("variant.contract").await;
    assert_eq!(vc["default"], json!(facts::VARIANT_SELF_CONTAINED));
    assert_eq!(
        vc["runtime_dependency"],
        json!(facts::REQUIRES_DESKTOP_MAJOR)
    );
}
