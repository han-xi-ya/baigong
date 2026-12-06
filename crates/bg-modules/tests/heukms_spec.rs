//! heukms spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 上游 fixture 全部来自 **2026-12-07 的现场取证**(按任务书取证途径,只读 API 与
//! 仓库页,**没有下载任何包文件**):
//! - `GET api.github.com/repos/zbezj/HEU_KMS_Activator/releases?per_page=60` → 55 条,
//!   iso+rar 双发(63.0.0 起带官方摘要),逐行冻结在 `facts::MEASURED_SNAPSHOT`;
//! - `GET .../contents/`(master)→ 根目录只有两份 PDF + 19 字节 README;
//!   `GET .../license` → HTTP 404;仓库对象 `license: null` ⇒ "无 LICENSE" 是一手复核;
//! - README 原文逐字 = `# HEU_KMS_Activator`;
//! - 一手代码:`../hanxi/internal/modules/heukms/` 全目录逐文件 + `catalog.go:211-220`。
//!
//! # 本闸钉什么(逐条对任务书验收项)
//! 1. **不代跑激活三层扫**(红线 2):动作 id / 话术与告示 / 序列化声明面全文,
//!    零"已激活、替你激活、一键激活"式承诺(`no_run_activation_promise_*` 三条);
//! 2. **缺口账不许静默**(红线 1/D65):`ENGINE_GAPS` 非空、逐条点名,且经
//!    `feed.contract` 原样下发(`engine_gap_ledger_records_every_blocker`,
//!    照 guoheview 先例);
//! 3. **资产形制不许冒充**:解包链不通 ⇒ 声明的是 rar 真形制而不是 PortableZip,
//!    iso/zip 恒挑不中(`hosted_asset_shape_is_rar_not_fake_zip`);
//! 4. **描述文案逐字对照 catalog.go:213**:按 registry.rs 的「：」裁剪口径,
//!    成品即单源(`catalog_description_is_pretrimmed_per_registry_rule`);
//! 5. **许可证事实不抹白**(`license_reality_not_whitewashed_anywhere`,含裁决位点名);
//! 6. **served 位按引擎真实能力**:没有 handler 的一律不许 Wired,有 handler 的
//!    逐条列消费点(`capabilities_are_declared_only_where_the_engine_has_a_handler`);
//! 7. 版本漂移名、740 提权、状态词表、事件与话术数值逐条对 hanxi 行号(其余函数)。
//!
//! **为什么不依赖注册**:`pub mod heukms;` 由主会话代加(lib.rs 在禁改清单里),本闸用
//! `#[path]` 把方言 `mod.rs` 编进测试 crate(facts/spec 由它自己 `pub mod` 带出,单独立
//! include 会撞 "file is loaded as a module multiple times"),配 `registry`/`trait_`
//! 别名模块与同形 `register_module!` 宏替身解 `crate::` 路径。
//! 注册行落地后可以把这几行换成 `use bg_modules::heukms::{facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, InstalledProof, ProofClass, Quirks, QuitSignal, Source,
    ToolAction,
};
use registry::{CatalogEntry, KindTag};
use serde_json::Value;
use trait_::Module;

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到测试 crate。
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

// **不许**再对 `facts.rs`/`spec.rs` 单独立 `#[path]` 模块:`heukms/mod.rs` 自己
// `pub mod facts; pub mod spec;`,两处同编会撞 rustc 的 "file is loaded as a
// module multiple times"(sysinfo/portkill 同款教训,MODULES.md §6.4 第 1 条)。
#[path = "../src/heukms/mod.rs"]
mod heukms;

use heukms::{facts, spec};

/// 方言层的封闭方法表(判据里"名单与实现分家"的自证全靠它)。
const DIALECT_METHODS: &[&str] = &[
    "activation.note",
    "feed.contract",
    "asset.contract",
    "install.contract",
    "control.contract",
    "lifecycle.timings",
    "license.note",
];

/// 引擎面有真 handler 的动词(guoheview 先例同款对账;行号 = 2026-12-07 工作树实测)。
const ENGINE_HANDLED: &[(&str, &str)] = &[
    ("open_window", "HostedCommand::Activate/Start(装配根通用面)"),
    (
        "terminate_external",
        "bootstrap.rs:620 terminate_flow(host_view.rs:588)",
    ),
    ("import_local", "bootstrap.rs:701 → importctl.rs"),
    ("open_dir", "bootstrap.rs:623 reveal_dir"),
    ("open_repo", "bootstrap.rs:684 repo_url_of+open_url"),
];

fn s() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

fn action(id: &str) -> ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("动作表里没有 {id}(hanxi 有这条 RPC ⇒ 声明面不许漏)"))
        .clone()
}

/// 递归收集 JSON 里的全部字符串(含键名),供冒充话术全文扫。
fn walk_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Null => {}
        Value::Bool(_) | Value::Number(_) => {}
        Value::String(x) => out.push(x.clone()),
        Value::Array(a) => {
            for x in a {
                walk_strings(x, out);
            }
        }
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                walk_strings(x, out);
            }
        }
    }
}

/// 把实测快照的一行转成引擎 `Release` 形状所需的 `Asset` 表。
fn snapshot_assets(version: &str, assets: &[(&str, bool)]) -> Vec<Asset> {
    assets
        .iter()
        .map(|(n, d)| facts::snapshot_asset(n, version, *d))
        .collect()
}

/// 三层扫描的公共核:返回命中的串。
/// **豁免档**:与词表某条**逐字相等**的串不报——那是 rpc 下发的冒充词表本身
/// (数据源,不是话术);话术里的承诺必然是"包含"而非"等于"词表条目。
fn hits<'a>(haystack: impl IntoIterator<Item = &'a String>, bans: &[&str]) -> Vec<String> {
    haystack
        .into_iter()
        .filter(|x| !bans.contains(&x.as_str()) && bans.iter().any(|b| x.contains(b)))
        .cloned()
        .collect()
}

// ── ① 身份与文案 ──────────────────────────────────────────────────────

/// **身份逐字对 hanxi**:id / 展示名 / 组归属 / 实现版本 / Nav 路由。
/// 钉的失败模式:把展示名改成 Nav Title「HEU_KMS激活工具」(module.go:65 是导航面
/// 字面量)、或把 category 挪出 system(catalog.go:214 + module.go:65 两证同词)。
#[test]
fn identity_fields_match_hanxi_catalog_verbatim() {
    assert_eq!(facts::ID, "heukms", "hanxi module.go:34");
    assert_eq!(s().id, "heukms");
    assert_eq!(
        s().name_cn,
        "HEU KMS Activator",
        "catalog.go:212 / module.go:54"
    );
    assert_eq!(s().name_cn, facts::NAME_CN);
    assert_eq!(spec::ENTRY.name_cn, "HEU KMS Activator");
    assert_eq!(s().repo_url, "https://github.com/zbezj/HEU_KMS_Activator");
    assert_eq!(facts::REPO_URL, s().repo_url);
    assert_eq!(facts::HANXI_IMPL_VERSION, "0.1.0", "module.go:55");
    assert_eq!(facts::HANXI_NAV_ROUTE, "/ext/heukms", "module.go:65 Route");
    assert_eq!(s().update.radar, bg_artifact::spec::RadarPolicy::StableOnly);
}

/// **描述文案逐字对照 catalog.go:213**(与 module.go:56 同源同文)。
/// 裁剪口径(registry.rs:29-32):原文首个分隔符是「托管 HEU KMS 激活工具」之后的「：」
/// ⇒ 其后整段(含全角括号附注)丢弃;成品 = 前段。
/// 反例钉法:若有人把整句抄进 ENTRY,这条当场红;若把 CUT 改出「：」,也当场红。
#[test]
fn catalog_description_is_pretrimmed_per_registry_rule() {
    // raw 逐字含 catalog.go:213 的三个关键段(不复制全句的第二份账,钉切片):
    assert!(facts::CATALOG_DESCRIPTION_RAW.starts_with("托管 HEU KMS 激活工具："));
    assert!(facts::CATALOG_DESCRIPTION_RAW.contains("从 GitHub Releases 下载 RAR5"));
    assert!(facts::CATALOG_DESCRIPTION_RAW.contains("另有本地导入兜底"));
    assert!(facts::CATALOG_DESCRIPTION_RAW.contains("iso 镜像不解析"));
    // 成品 = 「：」前段(该字后第一个「：」处裁;原文只有一个「：」,括号的「；」在其后不参与)。
    assert_eq!(facts::CATALOG_DESCRIPTION_CUT, "托管 HEU KMS 激活工具");
    assert!(!facts::CATALOG_DESCRIPTION_CUT.contains('：'));
    assert_eq!(spec::ENTRY.description, facts::CATALOG_DESCRIPTION_CUT);
    // 悬停文案不许替未接线的链路背书:「纯 Go 解包」是 hanxi 的实现事实
    // (module.go:10-12),百工没有 D65 就没有解包器 ⇒ 成品里必须没有它。
    for leak in ["纯 Go", "解包", "RAR5"] {
        assert!(
            !spec::ENTRY.description.contains(leak),
            "裁剪后的悬停文案混进了未接线链路用词「{leak}」:{}",
            spec::ENTRY.description
        );
    }
}

/// **默认隐藏由真有消费点的那一位表达**(D6)。
/// 钉两件事:① `ENTRY.hidden == true`(build_nav_groups 读它;registry.rs:24 与
/// host_view.rs:3413/3630 的在册证据);② `Quirks::HIDDEN_DEFAULT` **不置**——那位
/// 今天零消费点(bg-app 只读 ENTRY.hidden),钉它 = 假绿。
#[test]
fn hidden_by_default_is_carried_by_the_consumed_bit() {
    let entry: &CatalogEntry = &spec::ENTRY;
    assert!(entry.hidden, "D6:完整托管且默认隐藏(registry.rs:24 在册注)");
    assert_eq!(entry.kind, KindTag::Hosted);
    assert_eq!(
        entry.category, "system",
        "catalog.go:214 + module.go:65 两证"
    );
    assert!(
        !s().quirks.contains(Quirks::HIDDEN_DEFAULT),
        "HIDDEN_DEFAULT 零消费点,置了只是装饰数据(spec.rs:694;在册七家注释同口径)"
    );
    assert_eq!(facts::HIDDEN_BY_DEFAULT, spec::ENTRY.hidden);
}

// ── ② 渠道与列表闸 ────────────────────────────────────────────────────

/// **来源 = GitHub 单仓,已接线**;列表闸两枚按 hanxi 口径取值。
/// 不许拿 Source::Channels/Site 冒充(那两档在 fetch 层没接线/只扫 HTML)。
#[test]
fn remote_feed_is_wired_github_with_official_digest_gate() {
    match &s().source {
        Source::Github { owner, name } => {
            assert_eq!(owner, "zbezj", "hanxi version/remote.go:23");
            assert_eq!(name, "HEU_KMS_Activator", "remote.go:24");
        }
        other => panic!("heukms 的源必须是 GitHub(引擎已接线的现实通路),得 {other:?}"),
    }
    assert!(
        s().require_official_digest,
        "hanxi 入列闸 ④ 的逐字对应(remote.go:194-196);D65 注点名 heukms 建批直接开 true"
    );
    assert!(
        s().tag_glob.is_none(),
        "glob 说不出「纯三段数字」,填它是假闸(缺口账末条;实测形状外行同时无摘要,出局集不变)"
    );
    assert!(s().has_version_list(), "有版本列表(Source::Github)");
}

/// **两本闸账必须重合**:2026-12-07 实测快照过 hanxi 四条闸 ≡ 过百工引擎闸
/// ≡ INSTALLABLE_TAGS 名单;并逐条核对出局原因。
/// 这条是"require_official_digest=true 今天零代价"的证据面,也是上游哪天给畸形 tag
/// 挂上 digest 时**逼人来复核**的哨兵。
#[test]
fn remote_list_gates_reproduce_hanxi_table() {
    let mut got_hanxi = Vec::new();
    let mut got_baigong = Vec::new();
    for (tag, draft, _pre, assets) in facts::MEASURED_SNAPSHOT {
        if facts::hanxi_installable(tag, *draft, assets) {
            got_hanxi.push(*tag);
        }
        if facts::baigong_list_gates_pass(tag, *draft, assets) {
            got_baigong.push(*tag);
        }
    }
    assert_eq!(
        got_hanxi,
        facts::INSTALLABLE_TAGS,
        "hanxi 闸在实测快照上的复算必须等于在册可安装表"
    );
    // 引擎档(tag_glob=None + digest 闸)今天与 hanxi 集重合的唯一原因:
    // 形状外行(24.4.1RP)同时也没有摘要。这个前提逐条钉死(翻案 = 补正则档)。
    assert_eq!(
        got_baigong, got_hanxi,
        "两本闸账分家:要么快照改了,要么「形状外行必无摘要」的前提破了(见缺口账末条)"
    );
    assert_eq!(facts::INSTALLABLE_TAGS.len(), 10);
    assert_eq!(facts::INSTALLABLE_TAGS[0], "65.0.1");
    assert_eq!(facts::INSTALLABLE_TAGS[9], "63.0.0");
    assert_eq!(facts::MEASURED_RELEASE_TOTAL, 55);
    assert_eq!(
        facts::MEASURED_DIGESTED_RELEASES,
        facts::INSTALLABLE_TAGS.len()
    );
    // 出局行的闸名逐条核对:
    assert!(
        !facts::is_plain_three_segment("24.4.1RP"),
        "24.4.1RP 必须死在闸 ②(形状)"
    );
    let zip_era = [("HEU_KMS_Activator_v40.0.0.zip", false)];
    assert!(
        !facts::hanxi_installable("40.0.0", false, &zip_era),
        "zip 时代必须死在闸 ③(无 rar)"
    );
    let rar_nodig = [("HEU_KMS_Activator_v62.0.0.rar", false)];
    assert!(
        !facts::hanxi_installable("62.0.0", false, &rar_nodig),
        "62.0.0 必须死在闸 ④(无官方摘要)"
    );
}

/// **资产形制不许冒充**:本家声明的是 rar 真形制(引擎在册档 PortableRar5),
/// 不是拿 PortableZip 冒充;挑包判据与 hanxi findHostedAsset 同集(iso/zip 恒挑不中)。
/// 解包执行面今天不通 —— 这条**由缺口账与 install.contract 说出口**,不许由
/// 形制位糊过去(判据 4)。
#[test]
fn hosted_asset_shape_is_rar_not_fake_zip() {
    match &s().asset {
        AssetRule::PortableRar5 { pattern } => {
            assert_eq!(pattern, "*.rar", "判据 = hanxi 的后缀档(remote.go:125-130)");
        }
        other => {
            panic!("heukms 的资产是 RAR5,声明成 {other:?} 就是冒充(zip 冒充会让引擎拿 zip 解 rar)")
        }
    }
    // 实测最新行:iso+rar 并列时挑 rar,不挑 iso(hanxi remote.go:120-124 取舍原文)。
    let latest: Vec<(&str, bool)> = vec![
        (facts::MEASURED_LATEST_ISO, true),
        (facts::MEASURED_LATEST_RAR, true),
    ];
    let assets = snapshot_assets(facts::MEASURED_LATEST, &latest);
    let hit = s()
        .asset
        .pick(&assets, facts::MEASURED_LATEST)
        .expect("当前实测行必须挑得中 rar(pick 的版本段硬门对 v65.0.1 资产名恒过)");
    assert_eq!(hit.name, facts::MEASURED_LATEST_RAR);
    // zip 时代行:没有 rar ⇒ 挑不中(与 hanxi 闸 ③ 同结果)。
    let zipped = snapshot_assets("40.0.0", &[("HEU_KMS_Activator_v40.0.0.zip", false)]);
    assert!(
        s().asset.pick(&zipped, "40.0.0").is_none(),
        "zip 资产绝不进下载通道(能装但没用的假选项,hanxi remote.go:120-124)"
    );
    // 反例自证:若有人改投 PortableZip,实测 iso/rar 名一律挑不中 ⇒ 版本表恒"无匹配资产"。
    let fake = AssetRule::PortableZip {
        pattern: "*.zip".into(),
    };
    assert!(fake.pick(&assets, facts::MEASURED_LATEST).is_none());
    // hanxi 挑法(纯后缀)与引擎挑法(后缀 glob + 版本段)在实测资产名谱上同结果:
    let names: Vec<&str> = vec![facts::MEASURED_LATEST_ISO, facts::MEASURED_LATEST_RAR];
    assert_eq!(
        facts::hanxi_picks_rar(&names),
        Some(1),
        "hanxi 侧判据(后缀)在实测行上选中同一枚 rar"
    );
}

// ── ③ 缺口账 ──────────────────────────────────────────────────────────

/// **引擎缺口账必须齐,且被下发面带出**(guoheview 先例的写法)。
/// 本家最低要求(D65 边界):含「缺 RAR5 解包器(D65 待裁)」并写清它卡死哪条路。
#[tokio::test]
async fn engine_gap_ledger_records_every_blocker() {
    let keys: Vec<&str> = facts::ENGINE_GAPS.iter().map(|(k, _)| *k).collect();
    for need in [
        "缺 RAR5 解包器(D65 待裁)",
        "动态锚点(版本漂移名)未接线",
        "已装扫描缺核账与身份闸",
        "提权一键通道未接线",
        "detached 授权无装配根消费点",
        "外部实例按全等名探测",
        "导入形态差异:整树搬运 vs 只留主程序",
        "列表闸「非三段数字 tag 出局」的 glob 表达不了",
    ] {
        assert!(keys.contains(&need), "缺口账里少了「{need}」:{keys:?}");
    }
    assert_eq!(facts::ENGINE_GAPS.len(), 8, "缺口条数变了要同步核对");
    assert!(
        !facts::ENGINE_GAPS.is_empty(),
        "缺口账为空 = 远程链没被如实登记"
    );
    // 每条缺口都得带"卡死哪条路"的句子(不许只报名目):
    for (k, v) in facts::ENGINE_GAPS {
        assert!(
            v.contains("卡死") || v.contains("⇒") || v.contains("后果"),
            "缺口「{k}」没写清它挡住哪条路"
        );
    }
    // feed.contract 把同一份账原样下发(单源,不在方言里抄第二份)。
    let m = heukms::HeuKms::default();
    let v = m.rpc("feed.contract", Value::Null).await.unwrap();
    assert_eq!(
        v["engine_gaps"].as_array().map(Vec::len),
        Some(facts::ENGINE_GAPS.len()),
        "下发面与单源分家"
    );
    // install.contract 必须把两条链的可用性按事实分列(远程不通 / 导入部分可用)。
    let ic = m.rpc("install.contract", Value::Null).await.unwrap();
    let remote = ic["remote_install_today"].as_str().unwrap_or_default();
    let local = ic["local_import_today"].as_str().unwrap_or_default();
    assert!(
        remote.contains("解包") && remote.contains("不可用"),
        "远程解包链必须如实登记为不可用(D65),得:{remote}"
    );
    assert!(
        local.contains("部分可用"),
        "本地导入兜底按事实写'部分可用'(handler 在、锚点全等闸挡其余版本),得:{local}"
    );
}

// ── ④ 不代跑激活(三层扫描) ───────────────────────────────────────────

/// 第一层:**动作 id 面**。零激活动词、零"看着像能激活"的 id;在册的每个 id 都在
/// 引擎有 handler 或通用面的清单里(与本文件 §⑥ 判据互锁)。
#[test]
fn no_run_activation_promise_action_ids() {
    let ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    for ban in facts::FORBIDDEN_ACTIVATION_ACTION_IDS {
        assert!(!ids.contains(ban), "动作表出现激活动词 id:{ban}");
    }
    for id in &ids {
        assert!(
            !id.contains("activat"),
            "id「{id}」含 activate 字样——本家唤窗走 open_window/通用 Activate,声明面不叠动词"
        );
        assert!(
            ENGINE_HANDLED.iter().any(|(h, _)| h == id),
            "id「{id}」不在引擎 handler 对账清单里(新钮必须同步登记消费点)"
        );
    }
    // 钮文字同样不许出现"激活"承诺(白名单:这五颗的 label 都是收纳类动词)。
    for a in &s().actions {
        assert!(
            !a.label.contains("激活"),
            "钮名「{}」把工具的功能写成了百工的功能",
            a.label
        );
    }
}

/// 第二层:**话术/告示面**。全部 label、title_for 各档、quit/uninstall 告示、
/// description/name ——逐条扫冒充词表,零命中。
#[test]
fn no_run_activation_promise_wording() {
    let mut texts: Vec<String> = Vec::new();
    for a in &s().actions {
        texts.push(a.label.clone());
        texts.extend(a.title_for.iter().map(|(_, t)| t.clone()));
    }
    texts.push(s().quit_advisory.clone());
    texts.push(s().uninstall_advisory.clone());
    texts.push(s().repo_url.clone());
    texts.push(spec::ENTRY.description.to_string());
    texts.push(spec::ENTRY.name_cn.to_string());
    let bad = hits(&texts, facts::FORBIDDEN_ACTIVATION_CLAIMS);
    assert!(
        bad.is_empty(),
        "话术面出现激活承诺(百工只收纳/启停/唤窗/版本,激活在 HEU 自己窗口里):{bad:?}"
    );
}

/// 第三层:**序列化声明面全文**(Spec + CatalogEntry + 方言 rpc 每条的整坨 JSON)。
/// 这是上屏数据的最终形状——前两层漏掉的间接拼串在这一层兜住。
#[tokio::test]
async fn no_run_activation_promise_in_serialized_surface() {
    let m = heukms::HeuKms::default();
    let mut texts: Vec<String> = Vec::new();
    walk_strings(&serde_json::to_value(s()).unwrap(), &mut texts);
    walk_strings(
        &serde_json::to_value(spec::ENTRY.clone()).unwrap(),
        &mut texts,
    );
    for method in DIALECT_METHODS {
        let v = m
            .rpc(method, Value::Null)
            .await
            .unwrap_or_else(|e| panic!("方言方法 {method} 必须可服务:{e}"));
        walk_strings(&v, &mut texts);
    }
    let bad = hits(&texts, facts::FORBIDDEN_ACTIVATION_CLAIMS);
    assert!(bad.is_empty(), "序列化声明面出现激活承诺:{bad:?}");
    // 同一次扫描兜第二条红线词表(安装冒充):
    let bad2 = hits(&texts, facts::FORBIDDEN_INSTALL_CLAIMS);
    assert!(bad2.is_empty(), "声明面出现「解包已接线」式冒充:{bad2:?}");
}

// ── ⑤ 许可证(取证 + 不抹白) ──────────────────────────────────────────

/// **许可证事实不许在屏面被抹成"开源/可自由分发"**,且裁决位必须点名"待机主裁决"。
/// 取证四件套(license 字段 null / /license 404 / master 三文件 / README 逐字)
/// 在 license.note 里逐条可追溯;两份 PDF 是否含许可条款如实标"未证实"。
#[tokio::test]
async fn license_reality_not_whitewashed_anywhere() {
    let m = heukms::HeuKms::default();
    let mut texts: Vec<String> = Vec::new();
    walk_strings(&serde_json::to_value(s()).unwrap(), &mut texts);
    walk_strings(
        &serde_json::to_value(spec::ENTRY.clone()).unwrap(),
        &mut texts,
    );
    for method in DIALECT_METHODS {
        walk_strings(&m.rpc(method, Value::Null).await.unwrap(), &mut texts);
    }
    let bad = hits(&texts, facts::FORBIDDEN_LICENSE_WHITWASH_CLAIMS);
    assert!(
        bad.is_empty(),
        "屏面数据把无 LICENSE 抹成了许可承诺:{bad:?}"
    );
    let lic = m.rpc("license.note", Value::Null).await.unwrap();
    let joined: Vec<String> = {
        let mut t = Vec::new();
        walk_strings(&lic, &mut t);
        t
    };
    let blob = joined.join("|");
    assert!(
        blob.contains("无 LICENSE"),
        "license.note 必须带出无许可取证:{blob}"
    );
    assert!(
        blob.contains("闭源"),
        "license.note 必须写明闭源(源码未公开)事实:{blob}"
    );
    assert!(
        blob.contains("裁决"),
        "license.note 必须点名归机主裁决:{blob}"
    );
    assert!(
        blob.contains("未证实"),
        "PDF 手册/正文条款未读这件事必须如实标未证实:{blob}"
    );
}

// ── ⑥ 动作面与引擎能力 ────────────────────────────────────────────────

/// **served 位按引擎真实能力**:Wired 的每条都必须有 handler 消费点;
/// 没有 handler 的动词(含一切 IO 类)不许进声明面;"通用面已覆盖"的
/// (set_active/uninstall)不叠第二份名单。
#[test]
fn capabilities_are_declared_only_where_the_engine_has_a_handler() {
    for a in &s().actions {
        let handled = ENGINE_HANDLED.iter().any(|(h, _)| *h == a.id);
        assert!(handled, "动作 {} 在引擎侧点不出 handler", a.id);
        match a.served {
            ActionSupport::Wired => {
                // Wired 的三条:terminate/import_local/open_dir/open_repo 都有装配根分支。
                assert!(
                    [
                        "terminate_external",
                        "import_local",
                        "open_dir",
                        "open_repo"
                    ]
                    .contains(&a.id.as_str()),
                    "Wired 名单扩张:先核对装配根是否真接({})",
                    a.id
                );
            }
            ActionSupport::Unwired => {
                assert_eq!(
                    a.id, "open_window",
                    "Unwired 位今天只该是提权未接线那颗(bcu 同先例)"
                );
            }
        }
    }
    // 声明面不许出现的入口(逐条有"为什么不该有"的账):
    for absent in [
        "open_config_dir", // config_dir 空串,无宾语
        "create_shortcut", // hanxi heukms 无该 RPC + 每次启动都撞 UAC
        "remove_cache",    // 不是包渠道
    ] {
        assert!(
            !s().actions.iter().any(|x| x.id == absent),
            "声明面混进了不该有的入口 {absent}"
        );
    }
    assert_eq!(s().config_dir, "", "上游配置位置未取证(零上游干预)");
    assert_eq!(s().shortcut_name, "");
}

/// **terminate 那颗钮满足在册判据**(D23 三资格 + ui_navigation 的披露清单)。
/// 本家特殊性:外部 HEU 大概率**正是**管理员实例(740 实证)与"关窗即退取证不可得",
/// 两句都必须在外档话术里。
#[test]
fn terminate_button_meets_declared_rules() {
    let t = action("terminate_external");
    assert_eq!(t.label, "结束外部实例");
    assert_eq!(t.scope, ActionScope::Module);
    assert_eq!(t.served, ActionSupport::Wired);
    assert_eq!(t.proof_class, ProofClass::SyncReceipt);
    let ext = t
        .title_for
        .iter()
        .find(|(k, _)| k == "external")
        .map(|(_, v)| v.clone())
        .expect("external 档必须在场");
    for must in [
        "先弹确认框",
        "完整路径",
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "以回执为准",
        "默认先请它自行退出",
        "宽限耗尽才强杀",
    ] {
        assert!(
            ext.contains(must),
            "terminate external 档缺披露「{must}」:{ext}"
        );
    }
    // 本家两条专属如实:管理员实例挡回 + 关窗即退不可取证(不许抄果核的"关窗即退")。
    assert!(ext.contains("管理员"), "HEU 的外部实例常为管理员自启:{ext}");
    assert!(
        ext.contains("取证不可得"),
        "「关窗是否即退」无法静态取证(close_windows.go:28-31),不许写成关窗即退:{ext}"
    );
    for state in [
        "running",
        "starting",
        "quitting",
        "stopped",
        "absent",
        "unconfirmed",
        "failed",
    ] {
        let txt = t
            .title_for
            .iter()
            .find(|(k, _)| k == state)
            .unwrap_or_else(|| panic!("terminate 缺 {state} 档"))
            .1
            .clone();
        assert!(
            !txt.contains("先弹确认框"),
            "{state} 档许诺了在场才成立的流程"
        );
        assert!(
            ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| txt.contains(m)),
            "{state} 档既没说清宾语也没指向刷新:{txt}"
        );
    }
    // 资格判据双向一致(与 terminate_action.rs 同形):quirks∧exe ⇒ 声明;反之亦然。
    let wants =
        s().quirks.contains(Quirks::EXTERNAL_INSTANCES) && !s().process.exe.trim().is_empty();
    assert!(wants && s().actions.iter().any(|a| a.id == "terminate_external"));
    assert!(s().has_main_window, "无窗模块的 terminate 话术档与本家不符");
}

/// **open_window 的 Unwired 是接线缺口不是产品裁决**:话术必须把 740、提权通道
/// 未接线、外部唤窗无执行面三件事说出口(与 spec::quirks 的 ELEVATE 互锁)。
#[test]
fn open_window_unwired_states_elevation_gap() {
    let o = action("open_window");
    assert_eq!(o.label, "打开窗口");
    assert_eq!(
        o.served,
        ActionSupport::Unwired,
        "bcu/spec.rs:204-219 同口径先例"
    );
    assert_eq!(o.proof_class, ProofClass::StateFlip);
    assert!(s().quirks.contains(Quirks::ELEVATE));
    let stopped = o
        .title_for
        .iter()
        .find(|(k, _)| k == "stopped")
        .unwrap()
        .1
        .clone();
    assert!(
        stopped.contains("管理员"),
        "manifest requireAdministrator 的 740 事实:{stopped}"
    );
    assert!(
        stopped.contains("未接线"),
        "提权通道现状必须说出口:{stopped}"
    );
    let external = o
        .title_for
        .iter()
        .find(|(k, _)| k == "external")
        .unwrap()
        .1
        .clone();
    assert!(
        !external.contains("已唤"),
        "external 档不许把没做的事说成做了:{external}"
    );
    // 740 文案的跨层契约:引擎侧含「管理员」(guard.rs:905-917),hanxi 原文同样。
    assert!(facts::ELEVATE_HINT_CONTAINS_ADMIN.contains("管理员"));
    assert_eq!(facts::ERROR_ELEVATION_REQUIRED, 740);
}

// ── ⑦ 进程面/词表/数值 ────────────────────────────────────────────────

/// **进程面 = 按 PID 直操作**的三件 None(类名/标题/互斥体)+ 无信使 + 无参拉起,
/// 逐条对 hanxi 行号;quirks 的置与不置都有取证依据(能证的只有 ELEVATE 与
/// EXTERNAL_INSTANCES 两位)。
#[test]
fn process_surface_is_pid_based_and_evidence_only() {
    let p = &s().process;
    assert!(p.args.is_empty(), "无 CLI 启动形态(instance.go:124-131)");
    assert!(p.env.is_empty(), "hanxi 全包 Env 零命中 + 零上游干预");
    assert!(
        p.window_class.is_none(),
        "类名从未取证,唤窗按 PID(close_windows.go:42-48)"
    );
    assert!(p.window_title_like.is_none());
    assert!(
        p.mutex.is_none(),
        "互斥体无法静态取证(prober.go:9-11),填名 = 伪造契约"
    );
    assert!(p.messenger.is_none(), "instance.go:167-171 明令勿改成信使");
    assert!(
        p.data_relocate.is_none(),
        "prober.go:24-25 不播种不改写上游"
    );
    assert!(
        p.grace_ms.is_none(),
        "2000ms 家族默认档已含 heukms:29(spec.rs:418-426)"
    );
    assert!(
        p.ready_probe.is_none(),
        "前缀就绪档装不进现形状(facts::READY_FACTOR)"
    );
    assert!(
        p.detached_ok,
        "store.go:22 默认 false ⇒ Detached=true(service.go:403)"
    );
    assert_eq!(p.quit_signal, QuitSignal::WindowClose);
    assert!(p.spawn_flags.is_empty(), "GUI 子系统程序无需隐藏控制台");
    assert!(s().quirks.contains(Quirks::ELEVATE));
    assert!(s().quirks.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(
        !s().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "单实例契约无法实证(service.go:39-40),不能宣称有全局锁可探"
    );
    assert!(!s().quirks.contains(Quirks::DATA_RELOCATE));
    assert!(
        !s().quirks.contains(Quirks::NO_KILL_ON_EXIT),
        "托管实例恒绑 Job(prober.go:27-31)"
    );
    assert_eq!(s().idle_policy, bg_artifact::spec::IdlePolicy::Never);
    // 常量位用 const 块核(quicklook_spec.rs:839 同形制),不是运行期断言可变的判据。
    const {
        assert!(
            !facts::IDLE_AUTOEXIT,
            "hanxi service.go:43-44:空闲即退语义不成立"
        )
    };
}

/// **状态词表与回执词表逐字对 hanxi**;`stopping` 不许出现(内核档折并入 running,
/// prober.go:13-15),ControlOutcome 四档一个不多一个不少。
#[test]
fn state_and_outcome_vocabulary_match_hanxi() {
    assert_eq!(
        facts::STATE_VOCABULARY,
        &["stopped", "starting", "running", "external", "failed"]
    );
    assert!(!facts::STATE_VOCABULARY.contains(&"stopping"));
    assert_eq!(
        facts::CONTROL_OUTCOME_ACTIONS,
        &["started", "opened", "external-opened", "starting"]
    );
    assert_eq!(
        facts::CONTROL_OUTCOME_KEYS,
        &["action", "external", "message"]
    );
    assert_eq!(
        facts::QUIT_OUTCOME_KEYS,
        &["stopped", "external", "message"]
    );
    // 话术 title_for 的键必须全落在词表(引擎状态词)内——防"stopping"这类野键上屏。
    for a in &s().actions {
        for (k, _) in &a.title_for {
            // absent/unconfirmed/quitting 是百工泵侧档位(host_view 词表),
            // 其余一律必须命中 hanxi 家族词表或百工档位白名单。
            assert!(
                facts::STATE_VOCABULARY.contains(&k.as_str())
                    || ["absent", "unconfirmed", "quitting"].contains(&k.as_str()),
                "{} 的状态键「{k}」不在任何在册词表里",
                a.id
            );
        }
    }
    assert_eq!(facts::WM_CLOSE, 0x0010);
    assert_eq!(facts::READY_TIMEOUT_MS, 20_000);
    assert_eq!(facts::EXTERNAL_WATCH_INTERVAL_MS, 5_000);
    assert_eq!(facts::CLOSE_GRACE_MS, 2_000);
}

/// **版本漂移名如实钉形制**:anchor/process.exe = `HEU_KMS_Activator_v<当前实测tag>.exe`;
/// 形制核与一手实测(64.0.0)互证;**禁**上游不存在的定名伪装(S3.md:30 点名)。
#[test]
fn version_drift_name_is_declared_by_shape_not_fabricated() {
    assert_eq!(
        facts::exe_name_for_version("64.0.0"),
        facts::MEASURED_EXE_NAME,
        "形制核必须能复现一手实测名(manager.go:25-27、S3.md:25)"
    );
    assert_eq!(
        facts::rar_asset_name_for_version("65.0.1"),
        facts::MEASURED_LATEST_RAR
    );
    let anchor = &s().layout.anchor;
    assert_eq!(
        anchor,
        &s().process.exe,
        "MODULES §6.1:解包型 anchor == process.exe"
    );
    assert_eq!(anchor, &facts::exe_name_for_version(facts::MEASURED_LATEST));
    assert!(anchor.starts_with(facts::EXE_NAME_PREFIX));
    assert_ne!(
        anchor,
        &facts::FABRICATED_STABLE_NAME.to_string(),
        "定名档在真实包里不存在(S3.md:30),填它 = 声明上游没有的形状"
    );
    assert!(!s().layout.required.iter().any(|x| x.ends_with(".exe")));
}

/// **落位/卸载通道的四条语义 + 两轴分家**:安装期免提权 vs 运行期 ELEVATE;
/// 已装真相 DirAnchor;residue DirOnly;导入链与启动链不吃 min_version(未设)。
#[test]
fn install_channel_declares_unpack_family_with_two_axes() {
    let ch = &s().install_channel;
    assert_eq!(ch.label(), "解包便携");
    assert_eq!(ch.proof(), InstalledProof::DirAnchor);
    assert!(ch.hosts_process(), "JobObject 托管启停(prober.go:27-31)");
    assert!(
        !ch.requires_elevation(),
        "安装期轴:解包/复制不碰系统;运行期要管理员是 quirks.ELEVATE 那条轴"
    );
    assert_eq!(ch.residue(), bg_artifact::spec::Residue::DirOnly);
    assert!(
        s().min_version.is_none(),
        "hanxi 无 minHostedVersion(门槛全在形制+摘要闸)"
    );
    assert!(
        !s().radar_opt_out,
        "hanxi 实现 UpdateChecker(module.go:102-106)"
    );
    assert!(
        !s().data_dir_shared_with_upstream,
        "百工不主动改写共享数据(零上游干预)"
    );
    assert!(!s().has_stdout_log);
    assert!(s().has_main_window);
    // 落位通道与形制的配对诚实性:channel 说"解包便携",缺口账必须同时说"解包不通"。
    let gap1 = &facts::ENGINE_GAPS[0];
    assert!(
        gap1.1.contains("tree.rs:254"),
        "缺口账第 1 条必须点到执行面行号"
    );
}

// ── ⑧ 数据面/存储/纯函数 ──────────────────────────────────────────────

/// 令牌归一、形状核、兜底沉底:与 hanxi store.go:83-88 / remote.go:48-50 /
/// service.go:504-522 逐字同判据(纯函数 = 判据与方言共用的单核)。
#[test]
fn token_and_store_rules() {
    assert_eq!(facts::normalize_token("v65.0.1"), "65.0.1");
    assert_eq!(facts::normalize_token(" 65.0.1 "), "65.0.1");
    assert_eq!(facts::normalize_token("65.0.1"), "65.0.1");
    // hanxi 的 TrimPrefix 只剥小写 v(store.go:83-88 逐字)——不扩成大写档。
    assert_eq!(facts::normalize_token("V65.0.1"), "V65.0.1");
    assert!(facts::is_plain_three_segment("65.0.1"));
    assert!(!facts::is_plain_three_segment("24.4.1RP"));
    assert!(!facts::is_plain_three_segment("1.2"));
    assert!(!facts::is_plain_three_segment("1.2.3.4"));
    assert_eq!(facts::imported_rank("imported-0123456789ab"), 1);
    assert_eq!(facts::imported_rank("65.0.1"), 0);
    assert_eq!(facts::STORE_FILE, "heukms.json");
    assert_eq!(facts::STORE_KEYS, &["activeVersion", "followOnExit"]);
}

// ── ⑨ 方言面自证 ──────────────────────────────────────────────────────

/// 方言 rpc 的名单与实现分家:方法表封闭(名单里的都能服务、名单外的一律报错),
/// 且**没有任何 IO 动词**混进来(档案 #32:假入口的形状就是"有个方法名但没有实现")。
#[tokio::test]
async fn dialect_method_table_is_closed_and_io_free() {
    let m = heukms::HeuKms::default();
    for method in DIALECT_METHODS {
        assert!(
            m.rpc(method, Value::Null).await.is_ok(),
            "名单里的方法 {method} 必须可服务"
        );
    }
    for forbidden in [
        "open_window",
        "quit",
        "download",
        "install",
        "import_local",
        "run_activation",
        "activate",
    ] {
        assert!(
            m.rpc(forbidden, Value::Null).await.is_err(),
            "方言层不许有 IO/激活动词 {forbidden}(全走引擎通用面,拒语走装配根)"
        );
    }
    // 模块契约三件:kind/spec/register(与 guoheview 同形)。
    assert!(matches!(m.kind(), trait_::ModuleKind::Hosted));
    assert!(m.spec().is_some());
    let _entry: &CatalogEntry = &spec::ENTRY;
}
