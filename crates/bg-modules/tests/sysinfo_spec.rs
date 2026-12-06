//! sysinfo(自建模块轨道第一家)的**离线判据闸** —— 零网络、零注册表、零进程、零磁盘。
//!
//! ## 这里钉五件事
//! 1. **轨道形状**:目录条目 `kind=Native` ∧ `Module::spec()==None`(引擎接管判据),
//!    于是"装/卸/启/停"一颗钮都出不来 —— 本家不装东西,列出来就是假入口;
//! 2. **分档字段集**:八段在 overview/full 两档的键集**逐段钉死**,
//!    与一手出处 `../hanxi/internal/mcp/tools_sysinfo.go:64-112`(overviewPayload)
//!    和 `../hanxi/internal/modules/sysinfo/report.go:16-96`(全量结构体)对表;
//!    未知档位必须**报错**,不许悄悄退回默认档(`tools_sysinfo.go:54-56`);
//! 3. **采集失败要出声**:段级失败与"采集器少给一格"都必须在结果里看得见,
//!    结果表里**一个字段都不许以空串/null 的形态出现**(hanxi 全包有两格就是这样静默空的:
//!    `report.go:21 ProductID`、`report.go:91 Description` —— 采集侧零赋值点,grep 实证);
//! 4. **0 是结论不是缺项**(`SysInfoView.vue:83-85` 原注):数值 0 必须原样下发;
//! 5. **缓存语义**:hanxi 侧**无缓存**(`service.go:18` 原文),所以两次查询必须
//!    两次重采 —— 写了缓存才是抄错。许可证/再分发整族不适用(本家不装东西)。
//!
//! ## 为什么不依赖注册
//! `pub mod sysinfo;` 由主会话代加(lib.rs 归他人),本闸照 `quicklook_spec.rs`/`papertodo_spec.rs`
//! 的写法用 `#[path]` 把方言 `mod.rs` 编进测试 crate(facts/spec/collect 由它自己 `pub mod` 带进来,
//! 同一份声明不编两遍),并配 `registry`/`trait_` 两个别名模块与一枚同形 `register_module!` 宏
//! 解路径引用。注册行落地后可以把这几行换成 `use bg_modules::sysinfo::{self, collect, facts, spec};`,
//! **判据一字不改**。
//!
//! ## 为什么全部判据与机型无关
//! 采集项的**值**一个都不钉(换台机器就红是假判据);钉的是形状(键集、三态、档位、话术),
//! 外加换算规则的**定值对表**(驱动日期的 FILETIME↔文本两形制取 2026-12-06 本机实测的两个
//! 常数,那是对表数据,不是本机硬件身份 —— 在任何机器上跑同一组输入同一组期望)。
#![allow(dead_code)] // 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use bg_modules::trait_::Module;
use registry::KindTag;
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里:
    // 自建轨道的四件(能力位/分档/话术/三态)全靠 rpc 面被咬住,而 rpc 面住在 mod.rs。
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

#[path = "../src/sysinfo/mod.rs"]
mod sysinfo;

use sysinfo::collect::{
    self, fields, Engine, FieldSpec, Level, Row, Section, Source, Tier, MISSING_PRIMITIVES,
    REUSED_PRIMITIVES, SECTIONS,
};
use sysinfo::facts::{self, Fact};
use sysinfo::spec::{
    CAPABILITIES, ENTRY_POINTS, HOSTED_ONLY_VERBS, MAINTENANCE_REGISTERED, PERMISSIONS, QUERY_VERBS,
};

// ── 替身采集器 ────────────────────────────────────────────────────────────

/// 可控采集器:能制造"整段失败""少给一格""零条目列表""数值 0""环回行"五种降级,
/// 并记录每段被采了几次(缓存判据吃它)。
#[derive(Default)]
struct Fake {
    fail: Vec<Section>,
    omit: Vec<&'static str>,
    zero_bytes: bool,
    calls: Mutex<BTreeMap<&'static str, usize>>,
}

impl Fake {
    fn count(&self, section: Section) -> usize {
        *self.calls.lock().unwrap().get(&section.key()).unwrap_or(&0)
    }
}

impl Source for Fake {
    fn collect(&self, section: Section) -> Result<Vec<Row>, String> {
        *self.calls.lock().unwrap().entry(section.key()).or_default() += 1;
        if self.fail.contains(&section) {
            return Err(format!("打开{}键: 拒绝访问", section.title_cn()));
        }
        let rows = if section.is_list() { 2 } else { 1 };
        Ok((0..rows)
            .map(|i| {
                Row(fields(section)
                    .iter()
                    .filter(|s| !(s.key == "loopback" && i == 1) && !self.omit.contains(&s.key))
                    .map(|s| (s.key, sample(s.key, self.zero_bytes)))
                    .collect())
            })
            .collect())
    }
}

/// 一格的样例事实:布尔按键名给,数值按"字节尾缀"给 0 或 4096,其余给非空文本。
fn sample(key: &str, zero_bytes: bool) -> Fact {
    match key {
        "loopback" | "up" | "is64Bit" | "primary" => Fact::flag(true),
        k if k.ends_with("Bytes") => Fact::number(if zero_bytes { 0 } else { 4096 }),
        "loadPercent" => Fact::number(if zero_bytes { 0 } else { 42 }),
        "speedMHz" | "cores" | "logical" | "sockets" | "width" | "height" | "refreshHz"
        | "colorBits" | "mtu" | "uptimeSeconds" => Fact::number(1),
        "addresses" => Fact::list(vec![json!("192.0.2.7")]),
        _ => Fact::text("样例值"),
    }
}

fn reply(engine: &Engine, method: &str, args: Value) -> Result<Value, String> {
    collect::reply(engine, method, &args)
}

// ── ① 轨道形状:Native + 无 Spec ⇒ 安装类动作表里查无此人 ──────────────────

/// 目录条目是自建档,且引擎侧"接管判据"(spec() 在场)必须为假。
/// 钉住的失败模式:有人为了"让目录少改点东西"给本家挂一份 Spec
/// ⇒ `pump::hosted_targets` 立刻把它当落位模块轮询、`bootstrap.rs:262` 的引擎面
/// 抢走同名 rpc、详情页渲染一张永远为空的版本表。
#[test]
fn entry_is_native_and_engine_does_not_take_it_over() {
    let e = sysinfo::entry();
    assert_eq!(e.kind, KindTag::Native, "本家是自建轨道第一家");
    assert_eq!(e.id, "sysinfo");
    assert!(!e.hidden, "只读档案没有隐藏的理据");
    // 分组三证:hanxi catalog.go:550 + navigation.ts:235 + module.go:49 GroupSystem
    assert_eq!(e.category, "system");
    // D32 裁剪口径:取 hanxi 原句到第一个「：」为止(唯一成文处 registry.rs:28-50)
    let full = sysinfo::decl().description_full;
    assert!(
        full.starts_with(e.description),
        "description 必须是原句首段,不许另编"
    );
    assert_eq!(
        &full[e.description.len()..],
        "：CPU/内存/主板/显卡/显示器/磁盘/网络/OS（纯只读采集）",
        "裁剪点必须在第一个「：」,尾部括号附注整段丢弃"
    );
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");

    let m = sysinfo::SysInfo;
    assert_eq!(m.kind(), bg_modules::ModuleKind::Native);
    assert!(
        m.spec().is_none(),
        "spec() 在场 = 向引擎声明托管,本家三件都不成立"
    );

    // 与 hanxi 登记形制逐位对表(catalog.go:552-555)
    assert!(
        CAPABILITIES.is_empty(),
        "hanxi 侧 Capabilities 是空数组,登记位不是漏填"
    );
    assert_eq!(ENTRY_POINTS, ["rpc", "navigation", "search"].as_slice());
    assert!(PERMISSIONS.is_empty());
    assert_eq!(
        sysinfo::decl().icon_track,
        "i:cpu",
        "自建件不许走 app: 入库图标轨"
    );
    // 兼容面(catalog.go:554 同值):采集件全是 WinAPI ⇒ windows-only
    assert_eq!(sysinfo::decl().platform, ["windows"].as_slice());
    assert_eq!(sysinfo::decl().host_range, "*");
}

/// **自建轨道的"不适用"必须写成话,不许留空**:八位托管对应物各自带一句为什么,
/// 后面 8 家照抄这张表时,漏写一句就是屏幕上少一块却没有处可查(档案 #17 的形状)。
#[test]
fn every_inapplicability_is_spoken_not_blank() {
    let d = sysinfo::decl();
    let spoken = [
        ("upstream", &d.upstream),
        ("proof", &d.proof),
        ("process", &d.process),
        ("residue", &d.residue),
        ("cache", &d.cache),
        ("progress", &d.progress),
        ("cancel", &d.cancel),
        ("gate", &d.gate),
        ("license", &d.license),
        ("delivery", &d.delivery),
    ];
    for (slot, text) in spoken {
        assert!(
            text.chars().count() >= 8,
            "{slot} 位的说明短到不像一句判据: {text:?}"
        );
    }
    // 四位的措辞必须明说"不适用",不能只写个"无"(读者会当成漏填)
    for slot in [&d.proof, &d.process, &d.progress, &d.cancel] {
        assert!(
            slot.contains("不适用"),
            "托管对应物要写成「不适用 + 理由」: {slot}"
        );
    }
    // 残留与许可证两档各有其主:残留=无、再分发=无关
    assert!(d.residue.contains("零") || d.residue.contains("无"));
    assert!(d.license.contains("再分发"));
}

/// 安装类动词在本家**既不存在也服务不了**:rpc 一律拒,查询面里也没有它们。
/// 钉住的失败模式:通用面把托管模块的钮照搬到自建模块上,
/// 或者有人"顺手"给自建模块加一颗 start —— 那是一颗永远点不亮的死钮。
#[test]
fn install_class_verbs_are_absent_and_unserviceable() {
    let engine = Engine::detached();
    for verb in HOSTED_ONLY_VERBS {
        assert!(
            !QUERY_VERBS.contains(verb),
            "{verb} 是托管动词,不许进自建查询面"
        );
        let got = reply(&engine, verb, json!({}));
        assert!(
            got.is_err(),
            "{verb} 在本家必须查无此人,实得 {got:?}(有钮就是假入口)"
        );
        let msg = got.err().unwrap_or_default();
        assert!(
            msg.contains("unknown sysinfo dialect method"),
            "{verb} 的拒语必须说明命令没有投递给任何方法,实得 {msg}"
        );
    }
    // 三枚查询动词必须全部服务得出(否则"查询"这一档是空的)
    for verb in QUERY_VERBS {
        assert!(reply(&engine, verb, json!({})).is_ok(), "{verb} 必须可服务");
    }
    // 两枚维护动词不算安装类(它们是改机器状态的维护档,另表登记、一律拒手)
    for &(verb, _, wired) in MAINTENANCE_REGISTERED {
        assert!(
            !HOSTED_ONLY_VERBS.contains(&verb) && !QUERY_VERBS.contains(&verb),
            "{verb} 既不许进安装表也不许进查询表"
        );
        assert!(!wired, "{verb} 今天必须是未实施(只登记)");
    }
}

/// 未接线态必须**说出缺件**,而不是给一张空表(档案 #17 那一族:静默少东西)。
#[test]
fn detached_engine_names_the_missing_primitives() {
    let v = reply(&Engine::detached(), "report.collect", json!({})).expect("拒手也是回执");
    assert_eq!(v["ok"], json!(false));
    assert!(v["unwired"].is_string(), "要说清这条链为什么没接上");
    let missing = v["missing"].as_array().expect("缺件清单必须是数组");
    assert_eq!(missing.len(), MISSING_PRIMITIVES.len());
    for m in missing {
        let s = m.as_str().unwrap_or_default();
        assert!(s.contains("bg_win32::"), "缺件必须点到具体采集件,实得 {s}");
    }
    // 已核对可复用件同样要点到文件行号(否则"有现成件"是修辞)
    assert!(
        REUSED_PRIMITIVES.iter().all(|r| r.contains(".rs:")),
        "复用件清单必须逐条可查"
    );
    // 未接线时 plan 仍然给得出(它是装配根的施工单,与采集器在场无关)
    assert!(v["plan"].is_array());
}

// ── ② 分档字段集:两档差异逐段对表 ───────────────────────────────────────

/// 每段在 overview 档留下的键,逐字对齐 hanxi `tools_sysinfo.go` 的 `overviewPayload`。
/// 有人改表(多加/少加一栏)当场红 —— 档位差异是**产品口径**,不是实现细节。
///
/// **按集合比,不按序列比**:本家表序取 hanxi 结构体序(`report.go:16-96`,单源),
/// 而 `overviewPayload` 自己的字面量序与结构体序不一致(`tools_sysinfo.go:94-97` 把
/// `uptime` 排在 `is64Bit` 前,而 `report.go:33-34` 是 is64Bit 在前)。
/// 判据吃的是"哪几格进摘要档",不是键的打印顺序。
#[test]
fn overview_field_sets_pin_hanxi_payload_projection() {
    let want: &[(&str, &[&str])] = &[
        ("machine", &["hostname", "manufacturer", "model"]), // tools_sysinfo.go:91-93
        (
            "os",
            &["productName", "version", "build", "uptime", "is64Bit"],
        ), // :94-97
        ("cpu", &["name", "vendor", "speedMHz", "cores", "logical"]), // :98-101
        ("memory", &["totalBytes", "availableBytes", "loadPercent"]), // :102-105
        ("gpus", &["desc", "driverVersion"]),                // :80-83
        ("displays", &["width", "height", "refreshHz", "primary"]), // :76-78
        ("volumes", &["letter", "type", "totalBytes", "freeBytes"]), // :86-88
        ("network", &["name", "up", "addresses"]),           // :70-72
    ];
    assert_eq!(want.len(), SECTIONS.len(), "八段,与 report.go:101-108 同数");
    for &(key, keys) in want {
        let section = section_of(key);
        let got = sorted(collect::keys_of(section, Level::Overview));
        assert_eq!(got, sorted(keys.to_vec()), "{key} 段摘要档字段集漂了");
        // 摘要档必须是全量档的子集,且差集只能标 FullOnly
        let all = collect::keys_of(section, Level::Full);
        for k in &got {
            assert!(all.contains(k), "{key}.{k} 在全量档消失了,档位关系反了");
        }
        let only_full: Vec<&str> = all.iter().copied().filter(|k| !got.contains(k)).collect();
        assert_eq!(
            got.len() + only_full.len(),
            all.len(),
            "{key} 段两档划分不闭合:有格子既不在摘要也不在全量"
        );
        for k in &only_full {
            let spec = field_of(section, k);
            assert_eq!(spec.tier, Tier::FullOnly, "{key}.{k} 档位标注与集合不符");
        }
    }
}

/// 全量档的键集 = hanxi 结构体的 json tag 全集(`report.go:16-96`),一段都不许多造字段。
#[test]
fn full_field_sets_match_hanxi_struct_tags() {
    let want: &[(&str, &[&str])] = &[
        // machine 七格:report.go:16-22
        (
            "machine",
            &[
                "hostname",
                "manufacturer",
                "model",
                "biosVendor",
                "biosVersion",
                "productId",
                "systemSku",
            ],
        ),
        // os 八格::28-35
        (
            "os",
            &[
                "productName",
                "edition",
                "version",
                "build",
                "installDate",
                "is64Bit",
                "uptime",
                "uptimeSeconds",
            ],
        ),
        // cpu 六格::40-45
        (
            "cpu",
            &["name", "vendor", "speedMHz", "cores", "logical", "sockets"],
        ),
        // memory 五格::51-55
        (
            "memory",
            &[
                "totalBytes",
                "availableBytes",
                "loadPercent",
                "commitTotal",
                "commitLimit",
            ],
        ),
        // gpus 四格::60-63
        ("gpus", &["desc", "provider", "driverVersion", "driverDate"]),
        // displays 六格::69-74
        (
            "displays",
            &[
                "name",
                "width",
                "height",
                "refreshHz",
                "colorBits",
                "primary",
            ],
        ),
        // volumes 六格::79-84
        (
            "volumes",
            &[
                "letter",
                "label",
                "fileSystem",
                "type",
                "totalBytes",
                "freeBytes",
            ],
        ),
        // network 七格::90-96
        (
            "network",
            &[
                "name",
                "description",
                "mac",
                "mtu",
                "up",
                "loopback",
                "addresses",
            ],
        ),
    ];
    let total: usize = want.iter().map(|(_, k)| k.len()).sum();
    let declared: usize = SECTIONS.iter().map(|s| fields(*s).len()).sum();
    assert_eq!(total, declared, "全量表总格数与 hanxi 结构体不符");
    for &(key, keys) in want {
        let section = section_of(key);
        let got = collect::keys_of(section, Level::Full);
        assert_eq!(got, keys, "{key} 段全量档字段集漂了");
    }
}

/// 段的**形状**判据:哪些是数组、哪些空表算失败(串逐字照抄 hanxi)、每格都带两列出处。
#[test]
fn section_shape_pins_list_and_empty_semantics() {
    let lists: Vec<&str> = SECTIONS
        .iter()
        .filter(|s| s.is_list())
        .map(|s| s.key())
        .collect();
    assert_eq!(lists, vec!["gpus", "displays", "volumes", "network"]);
    let failing: Vec<(&str, &str)> = SECTIONS
        .iter()
        .filter(|s| s.empty_is_failure())
        .map(|s| (s.key(), s.empty_failure_text().unwrap_or_default()))
        .collect();
    // collect_windows.go:291 与 :373 原文串,逐字钉(自造一句 = 第二套口径)
    assert_eq!(
        failing,
        vec![
            ("displays", "未发现活动显示器"),
            ("volumes", "未发现逻辑卷")
        ]
    );
    // 每段都有采集手段与现成件/缺口两列(表就是施工单,空列 = 无从下手)
    for section in SECTIONS {
        for spec in fields(*section) {
            assert!(
                !spec.api.is_empty(),
                "{}.{} 没写取数手段",
                section.key(),
                spec.key
            );
            assert!(
                !spec.reuse.is_empty(),
                "{}.{} 没写百工现成件/缺口",
                section.key(),
                spec.key
            );
        }
    }
}

/// 档位解析:缺省 = overview;**未知档位必须报错**(不许悄悄退回默认档骗人)。
#[test]
fn level_defaults_but_refuses_unknown() {
    let cases: &[(&str, Value)] = &[
        ("overview", json!({})),
        ("overview", json!({"level": Value::Null})),
        ("overview", json!({"level": ""})),
        ("overview", json!({"level": "overview"})),
        ("full", json!({"level": "full"})),
    ];
    for &(want, ref args) in cases {
        let got = Level::parse(args).unwrap_or_else(|e| panic!("{args:?} 解析失败: {e}"));
        assert_eq!(got.key(), want);
    }
    for bad in ["ful1", "FULL", "brief", "机器档案"] {
        let err = Level::parse(&json!({ "level": bad }))
            .err()
            .unwrap_or_default();
        assert!(err.contains("未知档位"), "{bad} 必须被拒,实得 {err}");
    }
    // 非字符串档位同样拒(前端拼错类型不能当"没传")
    assert!(Level::parse(&json!({ "level": 1 })).is_err());
}

// ── ③ 采集失败必须出声 ───────────────────────────────────────────────────

/// 段级失败 + 少给一格 + 空表三种降级,全部要在结果里看得见。
/// 钉住的失败模式:采集器报错被吞、字段被静默省略、把"没采到"渲染成"这台机器没有"。
#[test]
fn failures_are_spoken_not_faked_as_absent() {
    let fake = Fake {
        fail: vec![Section::Cpu],
        omit: vec!["manufacturer"],
        ..Default::default()
    };
    let v = collect::report(&fake, Level::Full);
    let errors = v["errors"].as_array().expect("errors 必须是数组");
    let joined = errors
        .iter()
        .map(|e| e.as_str().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("|");
    assert!(
        joined.contains("cpu:"),
        "段级失败必须进 errors,实得 {joined}"
    );
    assert!(
        joined.contains("拒绝访问"),
        "失败原因必须逐字上抛,不许折成通用串"
    );

    // 少给一格 ⇒ absent(采集器未提供这一格),**不是**少一栏、也不是空串
    let machine = &v["sections"]["machine"];
    assert_eq!(
        machine["manufacturer"],
        json!({ "absent": "采集器未提供这一格" }),
        "漏一格必须出声"
    );
    assert!(
        machine.get("model").is_some(),
        "同一行里采到的格子不许因为邻居漏了就一起消失"
    );

    // 整段失败 ⇒ 键仍在场、值是 `absent` 对象(前端不必反查 errors 字符串才知道哪段没了),
    // 且绝不是"装着样例值的表"
    let cpu = &v["sections"]["cpu"];
    let absent = cpu["absent"].as_str().unwrap_or_default();
    assert!(
        cpu.is_object() && absent.contains("拒绝访问"),
        "失败段必须留一位带原因的 absent,实得 {cpu}"
    );

    // 全表扫描:任何一格都不许是空串或 null
    let bad = empty_leaves(&v);
    assert!(bad.is_empty(), "结果表里出现空值假象: {bad:?}");
}

/// 递归找 `""` / `null` 叶子(它们在三态模型里没有合法位置)。
fn empty_leaves(v: &Value) -> Vec<String> {
    fn walk(v: &Value, path: &str, out: &mut Vec<String>) {
        match v {
            Value::Null => out.push(format!("{path} = null")),
            Value::String(s) if s.is_empty() => out.push(format!("{path} = \"\"")),
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    walk(item, &format!("{path}[{i}]"), out);
                }
            }
            Value::Object(map) => {
                for (k, val) in map {
                    walk(val, &format!("{path}.{k}"), out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(v, "$", &mut out);
    out
}

/// 零条目列表 = 失败(不是"这台机器没有显示器"),失败串逐字对 hanxi。
#[test]
fn empty_list_sections_degrade_to_errors() {
    struct Empty;
    impl Source for Empty {
        fn collect(&self, section: Section) -> Result<Vec<Row>, String> {
            let rows = if section.is_list() { 0 } else { 1 };
            Ok(vec![Row(vec![]); rows])
        }
    }
    let v = collect::report(&Empty, Level::Full);
    let errors: Vec<&str> = v["errors"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    assert!(
        errors.contains(&"displays: 未发现活动显示器"),
        "显示器零条目必须出声,实得 {errors:?}"
    );
    assert!(
        errors.contains(&"volumes: 未发现逻辑卷"),
        "卷零条目必须出声,实得 {errors:?}"
    );
    // 显卡/网卡可以为零(无独显/无适配器),不许误判成失败
    assert!(
        !errors
            .iter()
            .any(|e| e.starts_with("gpus:") || e.starts_with("network:")),
        "零条目的显卡/网卡被误判成失败: {errors:?}"
    );
}

/// 摘要档剥环回接口整行(hanxi `tools_sysinfo.go:66-68`),全量档留。
#[test]
fn overview_drops_loopback_rows_only() {
    let fake = Fake::default();
    let overview = collect::report(&fake, Level::Overview);
    let full = collect::report(&fake, Level::Full);
    let count = |v: &Value| {
        v["sections"]["network"]
            .as_array()
            .map(Vec::len)
            .unwrap_or_default()
    };
    assert_eq!(count(&full), 2, "全量档两行都在(替身造一行环回)");
    assert_eq!(count(&overview), 1, "摘要档必须剥掉环回那一行");
    // 摘要档的网格里根本不该出现 mac/mtu/loopback/description
    let rows = overview["sections"]["network"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for row in &rows {
        for key in ["mac", "mtu", "loopback", "description"] {
            assert!(row.get(key).is_none(), "摘要档漏出 full 档字段 {key}");
        }
    }
}

// ── ④ 0 是结论、缓存语义、话术 ───────────────────────────────────────────

/// 数值 0 必须原样下发(hanxi 前端为此另开一档 `fmtBytes`,原注「实测 0 是结论不是缺项」)。
#[test]
fn zero_is_a_fact_not_a_gap() {
    let fake = Fake {
        zero_bytes: true,
        ..Default::default()
    };
    let v = collect::report(&fake, Level::Full);
    assert_eq!(v["sections"]["memory"]["loadPercent"], json!(0));
    assert_eq!(v["sections"]["volumes"][0]["freeBytes"], json!(0));
    assert!(v["sections"]["network"][0]["addresses"].is_array());
    // 文本格的空是"没读到",必须换成带原因的 absent
    assert_eq!(
        Fact::text("  "),
        Fact::absent(facts::Reason::ValueAbsent),
        "空串当值下发 = 谎报"
    );
    assert!(Fact::number(0).is_known());
    assert!(Fact::flag(false).is_known(), "false 也是事实");
}

/// 空列表是**事实**,少给一格是**缺项**:两者必须长得不一样。
/// 反例出处一手实证:hanxi `collect_windows.go:392` 只在 `aerr == nil` 时填地址,
/// 取地址失败既不记 errors 也不置字段 ⇒ 地址栏的 `[]` 在旧仓里两种意思都可能是。
#[test]
fn empty_rows_are_facts_but_missing_cells_are_not() {
    struct OneNet;
    impl Source for OneNet {
        fn collect(&self, section: Section) -> Result<Vec<Row>, String> {
            if section == Section::Network {
                return Ok(vec![Row(vec![
                    ("name", Fact::text("以太网")),
                    ("up", Fact::flag(false)),
                    ("addresses", Fact::list(vec![])),
                ])]);
            }
            Ok(vec![Row(vec![])])
        }
    }
    let v = collect::report(&OneNet, Level::Full);
    // 采到了"这块网卡没有地址" ⇒ 原样 []
    assert_eq!(v["sections"]["network"][0]["addresses"], json!([]));
    // 没给的格子 ⇒ absent(带原因),既不是 ""、也不是 0、也不是 []
    assert_eq!(
        v["sections"]["network"][0]["mac"],
        json!({ "absent": "采集器未提供这一格" })
    );
    assert_eq!(
        v["sections"]["machine"]["hostname"],
        json!({ "absent": "采集器未提供这一格" })
    );
    // 行在场、格子缺 = 一格一答,不许冒充成整段失败(errors 保持空)
    assert_eq!(v["errors"], json!([]));
    // 而"整段没交"(零行)必须同时进 errors 与值位
    struct None;
    impl Source for None {
        fn collect(&self, _section: Section) -> Result<Vec<Row>, String> {
            Ok(vec![])
        }
    }
    let v = collect::report(&None, Level::Full);
    let errors: Vec<String> = v["errors"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    // 四个单值段各出一条"没交",加 displays/volumes 的 hanxi 原串 = 六条
    assert_eq!(errors.len(), 6, "零行段的出声条数不符: {errors:?}");
    for key in ["machine", "os", "cpu", "memory"] {
        let prefix = format!("{key}: 采集器没交这一段");
        assert!(errors.contains(&prefix), "{key} 零行没出声: {errors:?}");
    }
    assert!(errors.contains(&"displays: 未发现活动显示器".to_string()));
    assert!(errors.contains(&"volumes: 未发现逻辑卷".to_string()));
    // 零条目的 gpus/network 是合法事实(无独显/无适配器),不许冒充失败
    assert!(
        !errors
            .iter()
            .any(|e| e.starts_with("gpus:") || e.starts_with("network:")),
        "空数组段被误判成失败: {errors:?}"
    );
    // 零行的单值段:整段的值位就是 absent(不是逐格 absent —— 一格都没采到,
    // 与"行在场但某格缺"是两种形状,后者见上面 network/machine 的断言)
    assert_eq!(v["sections"]["os"], json!({ "absent": "采集器没交这一段" }));
    // 零行的列表段:数组在场(空表是事实),段级不报错
    assert_eq!(v["sections"]["gpus"], json!([]));
}

/// **无缓存**:hanxi 原文如此(`service.go:18`「无缓存、无常驻资源」),
/// 所以两次查询必须两次重采;声明面与投影两侧必须同文。
#[test]
fn no_cache_means_every_call_recollects() {
    let fake = Arc::new(Fake::default());
    let engine = Engine::with(fake.clone());
    for _ in 0..2 {
        reply(&engine, "report.collect", json!({ "level": "overview" })).expect("查询应成功");
    }
    for section in SECTIONS {
        assert_eq!(
            fake.count(*section),
            2,
            "{} 段被缓存了(hanxi 侧无缓存档)",
            section.key()
        );
    }
    let declared = sysinfo::decl().cache;
    assert!(declared.contains("无缓存"), "声明面缓存档漂了: {declared}");
    assert_eq!(collect::plan()["cache"], json!(declared));
}

/// 维护动作:动词登记在场、执行一律拒手,回执不许出现任何"已完成"式话术。
#[test]
fn maintenance_verbs_refuse_without_claiming_work() {
    let engine = Engine::detached();
    for &(verb, note, wired) in MAINTENANCE_REGISTERED {
        assert!(!note.is_empty(), "{verb} 要说得出这是干什么的");
        let v = reply(&engine, verb, json!({})).unwrap_or_else(|e| panic!("{verb}: {e}"));
        assert_eq!(v["ok"], json!(false), "{verb} 未接线,不许回 ok");
        let refused = v["refused"].as_str().unwrap_or_default();
        assert!(
            refused.contains("单列"),
            "{verb} 的拒语要指到批准程序,实得 {refused}"
        );
        assert!(v["needs"].is_array(), "{verb} 要说出接线缺哪几件");
        assert!(!wired, "{verb} 必须是未实施");
    }
    // D57b/D54 口径:本家不许出现"卸"的入口(envcheck 的"卸未批即不做"同一条纪律)
    assert!(reply(&engine, "uninstall", json!({})).is_err());
}

/// 话术扫描:本家发出的任何回执里都不许出现"已清理/已安装/已启动"这类完成式。
#[test]
fn no_completion_claim_leaves_this_module() {
    let wired = Engine::with(Arc::new(Fake::default()));
    let probes: &[(&str, Value)] = &[
        ("report.collect", json!({ "level": "full" })),
        ("report.collect", json!({ "level": "overview" })),
        ("report.plan", json!({})),
        ("report.sensitivity", json!({})),
        ("purge.standby", json!({})),
        ("purge.workingsets", json!({})),
    ];
    for (method, args) in probes {
        let text = reply(&wired, method, args.clone())
            .unwrap_or_else(|e| panic!("{method}: {e}"))
            .to_string();
        for claim in facts::FORBIDDEN_CLAIMS {
            assert!(
                !text.contains(claim),
                "{method} 的回执里有谎报话术「{claim}」"
            );
        }
    }
}

/// 未采到的字段必须长成"采集不到 + 原因",且原因措辞不许说成"机器上没有"。
#[test]
fn absent_facts_carry_a_spoken_reason() {
    let v = Fact::absent(facts::Reason::KeyAbsent).to_json();
    let text = v["absent"].as_str().unwrap_or_default();
    assert!(
        text.starts_with(facts::UNAVAILABLE_PREFIX) || text.contains("注册表"),
        "不可得要说得出为什么不可得: {text}"
    );
    for reason in [
        facts::Reason::KeyAbsent,
        facts::Reason::ValueAbsent,
        facts::Reason::TypeMismatch,
        facts::Reason::ApiFailure("RegGetValueW=5".into()),
        facts::Reason::NotCollected,
    ] {
        let phrase = reason.phrase();
        assert!(!phrase.is_empty(), "{reason:?} 要有成品句子");
        assert!(
            !phrase.contains("没有该硬件") && !phrase.contains("不存在该设备"),
            "不可得不能说成机器上没有: {phrase}"
        );
    }
    assert!(
        facts::Reason::ApiFailure("拒绝访问".into())
            .phrase()
            .contains("拒绝访问"),
        "原始错误文本必须逐字上抛"
    );
}

// ── ⑤ 归一与换算:对 hanxi 行号 + 本机实测金标准 ─────────────────────────

#[test]
fn product_name_normalization_follows_build_number() {
    // 一手事实:本机 ProductName = "Windows 10 Pro"、BuildLabEx 主段 22621 ⇒ 显示 11
    let cases: &[(&str, &str, &str)] = &[
        ("Windows 10 Pro", "22621.1", "Windows 11 Pro"),
        ("Windows 10 Pro", "22000", "Windows 11 Pro"),
        ("Windows 10 Pro", "19045.5011", "Windows 10 Pro"),
        ("Windows 10 Enterprise", "", "Windows 10 Enterprise"),
        ("Windows 8.1 Pro", "9600", "Windows 8.1 Pro"),
        ("Windows 11 Pro", "26100", "Windows 11 Pro"),
    ];
    for &(raw, build, want) in cases {
        assert_eq!(
            facts::normalize_product_name(raw, build),
            want,
            "产品名规一漂了({raw}/{build})"
        );
    }
    // 构建号取主段:非数字 → 0(字典序不参与)
    assert_eq!(facts::major_build("22631.4317"), 22631);
    assert_eq!(facts::major_build("bad"), 0);
    assert_eq!(facts::major_build(""), 0);
    assert_eq!(facts::major_build(" 22621.x"), 22621);
}

#[test]
fn build_lab_and_uptime_formatting() {
    // 本机实测 BuildLabEx:`.amd64fre` 不在末尾 ⇒ TrimSuffix 是空操作,靠取两段生效
    assert_eq!(
        facts::build_from_lab("22621.1.amd64fre.ni_release.220506-1250"),
        "22621.1"
    );
    assert_eq!(facts::build_from_lab("22631.4317.amd64fre"), "22631.4317");
    assert_eq!(facts::build_from_lab("22621"), "22621");
    assert_eq!(facts::first_two_segments("a.b.c"), "a.b");

    let cases: &[(i64, &str)] = &[
        (90_066, "1天1小时1分钟"),
        (3_660, "1小时1分钟"),
        (120, "2分钟"),
        (45, "45秒"),
        (0, "0秒"),
        (86_400, "1天0小时0分钟"),
    ];
    for &(sec, want) in cases {
        assert_eq!(facts::format_uptime(sec).as_deref(), Some(want), "{sec} 秒");
    }
    // 负数 = 拿不到 tick,不是"开机 0 秒"
    assert_eq!(facts::format_uptime(-1), None);
}

/// 驱动日期两形制 + **本地时区偏移**(2026-12-06 本机实测两枚金标准,互证于同一注册表键)。
#[test]
fn driver_date_two_forms_and_local_offset_matters() {
    assert_eq!(
        facts::driver_date_from_text("8-21-2025").as_deref(),
        Some("2025-08-21")
    );
    for bad in [
        "2025-08-21",
        "8-21",
        "b-21-2025",
        "13-01-2025",
        "8-32-2025",
        "0-0-0",
    ] {
        assert!(
            facts::driver_date_from_text(bad).is_none(),
            "{bad} 不是本机那个形制,不许硬解析"
        );
    }
    // 同键 DriverDateData(REG_BINARY FILETIME)↔ DriverDate(REG_SZ)逐枚对齐
    assert_eq!(
        facts::driver_date_from_filetime(0x01DC_122E_8990_4000, 480).as_deref(),
        Some("2025-08-21")
    );
    assert_eq!(
        facts::driver_date_from_filetime(0x01D9_763F_B070_C000, 480).as_deref(),
        Some("2023-04-24"),
        "这枚 FILETIME 的 UTC 日期是 04-23,本地(+08:00)才是注册表里那句 4-24-2023"
    );
    assert_eq!(
        facts::driver_date_from_filetime(0x01D9_763F_B070_C000, 0).as_deref(),
        Some("2023-04-23"),
        "偏移为 0 时必须少一天:证明偏移真的参与换算,不是摆设"
    );
    assert_eq!(facts::driver_date_from_filetime(0, 480), None);
    assert_eq!(facts::driver_date_from_filetime(-1, 480), None);
}

#[test]
fn drive_type_labels_stay_inside_hanxi_vocabulary() {
    // collect_windows.go:346-359 的六档词表(前端 SysInfoView.vue:128 按这套词兜底)
    let cases: &[(u32, &str)] = &[
        (3, "fixed"),
        (2, "removable"),
        (4, "network"),
        (5, "cdrom"),
        (6, "ramdisk"),
        (0, "unknown"),
        (1, "unknown"),
        (99, "unknown"),
    ];
    for &(code, want) in cases {
        assert_eq!(facts::drive_type_label(code), want, "卷类型码 {code}");
    }
    assert_eq!(
        facts::section_error("gpus", "打开显示设备类键: x"),
        "gpus: 打开显示设备类键: x"
    );
}

/// 敏感面话术必须与两档实际字段集一致:摘要档不该说漏 MAC。
#[test]
fn sensitivity_wording_matches_what_each_level_emits() {
    let v = collect::sensitivity();
    let overview = v["overview"].as_str().unwrap_or_default();
    let full = v["full"].as_str().unwrap_or_default();
    assert!(overview.contains("计算机名") && overview.contains("不含"));
    assert!(full.contains("MAC") && full.contains("产品 ID"));
    // 话术说的东西必须真在字段表里(说一套发一套 = 档案 #17)
    let net_full = collect::keys_of(Section::Network, Level::Full);
    assert!(
        net_full.contains(&"mac"),
        "话术承诺 full 档有 MAC,表里却没有"
    );
    let net_overview = collect::keys_of(Section::Network, Level::Overview);
    assert!(!net_overview.contains(&"mac"), "摘要档漏出 MAC,与话术不符");
}

/// 采集计划是纯数据、零 IO:任何机器上都要给得出同一张施工单。
#[test]
fn plan_is_a_construction_sheet_not_a_snapshot() {
    let v = collect::plan();
    let sections = v["sections"].as_array().expect("八段施工单");
    assert_eq!(sections.len(), SECTIONS.len());
    for s in sections {
        let skey = s["key"].as_str().unwrap_or_default();
        let declared = s["fields"].as_array().expect("每段都要有字段表");
        assert_eq!(
            declared.len(),
            fields(section_of(skey)).len(),
            "{skey} 段施工单与字段表不符"
        );
        for fd in declared {
            let tier = fd["tier"].as_str().unwrap_or_default();
            let fkey = fd["key"].as_str().unwrap_or_default();
            let spec = field_of(section_of(skey), fkey);
            let want = if spec.tier == Tier::Both {
                "overview"
            } else {
                "full"
            };
            assert_eq!(tier, want, "{skey}.{fkey} 在施工单里标错档位(与字段表不符)");
            assert!(!fd["label"].as_str().unwrap_or_default().is_empty());
        }
    }
    // 施工单里没有"已采到的值"这一说(它不含 sections 数据键)
    assert!(v.get("machine").is_none());
}

// ── 工具函数 ──────────────────────────────────────────────────────────────

/// 集合化(档位判据吃成员,不吃打印顺序;见 `overview_field_sets…` 的注释)。
fn sorted(mut v: Vec<&'static str>) -> Vec<&'static str> {
    v.sort_unstable();
    v
}

fn section_of(key: &str) -> Section {
    *SECTIONS
        .iter()
        .find(|s| s.key() == key)
        .unwrap_or_else(|| panic!("表里没有段 {key}(hanxi report.go 八段之一)"))
}

fn field_of(section: Section, key: &str) -> FieldSpec {
    *fields(section)
        .iter()
        .find(|s| s.key == key)
        .unwrap_or_else(|| panic!("{}.{} 不在字段表", section.key(), key))
}
