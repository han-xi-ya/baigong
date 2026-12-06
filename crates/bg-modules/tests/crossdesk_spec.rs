//! crossdesk spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 57 条 release 的 fixture 来自 **2026-12-07 的 GitHub API 全量拉取**
//! (`api.github.com/repos/kunkundi/crossdesk/releases?per_page=100`;按任务书
//! **没有下载任何包文件**);逐行 in/out 一律走 `bg_artifact::fetch::list_verdict`
//! 这枚**逐条纯函数**,不测"三条代表",测全表。
//!
//! **为什么不依赖注册**:`pub mod crossdesk;` 由主会话代加(lib.rs 归他人),本闸用
//! `#[path]` 把 `mod.rs`(连带 facts/spec)编进测试 crate,配 registry/trait_ 别名
//! 模块与 `register_module!` 替身。注册行落地后换成 `use bg_modules::crossdesk` 即可,
//! **判据一字不改**(纪律照 `tests/windterm_spec.rs`)。
//!
//! 跑逐条 in/out 表:`cargo test -q -p bg-modules --test crossdesk_spec -- --nocapture`
//! (表在 `measured_57_rows_verdict_table` 里打印)。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/真机波用的,今天没消费点不等于死码

use bg_artifact::fetch::{gate_releases_detailed, list_verdict, Asset, GateVerdict, Release};
use bg_artifact::spec::{glob_match, Quirks, Source, Spec};
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里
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

#[path = "../src/crossdesk/mod.rs"]
mod crossdesk;

use bg_modules::trait_::Module;
use crossdesk::facts;
use registry::{CatalogEntry, KindTag};
use trait_::ModuleKind;

fn spec() -> &'static Spec {
    &crossdesk::spec::SPEC
}

// ---------- 实测快照(2026-12-07,57 条;fixture 生成命令见文件头注) ----------

struct Measured {
    tag: &'static str,
    pre: bool,
    assets_total: usize,
    win: &'static [&'static str],
}
/// 57 条 release 的本波实测快照(2026-12-07,GET /releases?per_page=100;draft 0)。
/// win 列只收资产名含 `win` 的条目(latest 行截前 8 枚,assets_total 记全量 528);
/// v1.6.0 行额外收了 ios `v0.0.1` 命名噪声一枚,专供 pick 排除判据。
/// 全部 891 资产实测带 digest ⇒ 本表 digest 恒 true(逐条 any-digest 已复核)。
const MEASURED: &[Measured] = &[
    Measured {
        tag: "v1.7.8-20261201",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.8-20261201.zip",
            "crossdesk-win-x64-v1.7.8-20261201.exe",
        ],
    },
    Measured {
        tag: "v1.7.8-1-20261201",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.8-1-20261201.zip",
            "crossdesk-win-x64-v1.7.8-1-20261201.exe",
        ],
    },
    Measured {
        tag: "latest",
        pre: false,
        assets_total: 528,
        win: &[
            "crossdesk-win-x64-0.0.1.exe",
            "crossdesk-win-x64-1.0.0.exe",
            "crossdesk-win-x64-1.0.1-beta-0bd27d0.exe",
            "crossdesk-win-x64-1.0.1-beta-4b48483.exe",
            "crossdesk-win-x64-1.0.1-beta-b5d03c7.exe",
            "crossdesk-win-x64-1.0.1-beta-cba644f.exe",
            "crossdesk-win-x64-1.0.1-beta-ccac4e3.exe",
            "crossdesk-win-x64-1.0.1.exe",
        ],
    },
    Measured {
        tag: "v1.7.7-20261124",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.7-20261124.zip",
            "crossdesk-win-x64-v1.7.7-20261124.exe",
        ],
    },
    Measured {
        tag: "v1.7.6-20261112",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.6-20261112.zip",
            "crossdesk-win-x64-v1.7.6-20261112.exe",
        ],
    },
    Measured {
        tag: "v1.7.5-20261104",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.5-20261104.zip",
            "crossdesk-win-x64-v1.7.5-20261104.exe",
        ],
    },
    Measured {
        tag: "v1.7.4-20261030",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.4-20261030.zip",
            "crossdesk-win-x64-v1.7.4-20261030.exe",
        ],
    },
    Measured {
        tag: "v1.7.3-20261026",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.3-20261026.zip",
            "crossdesk-win-x64-v1.7.3-20261026.exe",
        ],
    },
    Measured {
        tag: "v1.7.3-1-20261026",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.3-1-20261026.zip",
            "crossdesk-win-x64-v1.7.3-1-20261026.exe",
        ],
    },
    Measured {
        tag: "v1.7.2-20261022",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.2-20261022.zip",
            "crossdesk-win-x64-v1.7.2-20261022.exe",
        ],
    },
    Measured {
        tag: "v1.7.1-20261019",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.1-20261019.zip",
            "crossdesk-win-x64-v1.7.1-20261019.exe",
        ],
    },
    Measured {
        tag: "v1.7.0-20261014",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.7.0-20261014.zip",
            "crossdesk-win-x64-v1.7.0-20261014.exe",
        ],
    },
    Measured {
        tag: "v1.6.1-20261010",
        pre: false,
        assets_total: 10,
        win: &[
            "crossdesk-win-x64-portable-v1.6.1-20261010.zip",
            "crossdesk-win-x64-v1.6.1-20261010.exe",
        ],
    },
    Measured {
        tag: "android-v1.6.0-20261002",
        pre: false,
        assets_total: 2,
        win: &[],
    },
    Measured {
        tag: "v1.6.0-20260930",
        pre: false,
        assets_total: 7,
        win: &[
            "crossdesk-win-x64-portable-v1.6.0-20260930.zip",
            "crossdesk-win-x64-v1.6.0-20260930.exe",
            "crossdesk-ios-arm64-unsigned-v0.0.1-20260930.zip",
        ],
    },
    Measured {
        tag: "v1.5.3-20260927",
        pre: false,
        assets_total: 7,
        win: &[
            "crossdesk-win-x64-portable-v1.5.3-20260927.zip",
            "crossdesk-win-x64-v1.5.3-20260927.exe",
        ],
    },
    Measured {
        tag: "v1.5.2-20260924",
        pre: false,
        assets_total: 7,
        win: &[
            "crossdesk-win-x64-portable-v1.5.2-20260924.zip",
            "crossdesk-win-x64-v1.5.2-20260924.exe",
        ],
    },
    Measured {
        tag: "v1.5.1-1-20260917",
        pre: false,
        assets_total: 7,
        win: &[
            "crossdesk-win-x64-portable-v1.5.1-1-20260917.zip",
            "crossdesk-win-x64-v1.5.1-1-20260917.exe",
        ],
    },
    Measured {
        tag: "v1.5.1-20260917",
        pre: false,
        assets_total: 7,
        win: &[
            "crossdesk-win-x64-portable-v1.5.1-20260917.zip",
            "crossdesk-win-x64-v1.5.1-20260917.exe",
        ],
    },
    Measured {
        tag: "v1.5.0-20260907",
        pre: false,
        assets_total: 7,
        win: &[
            "crossdesk-win-x64-portable-v1.5.0-20260907.zip",
            "crossdesk-win-x64-v1.5.0-20260907.exe",
        ],
    },
    Measured {
        tag: "v1.4.3-20260827",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.4.3-20260827.zip",
            "crossdesk-win-x64-v1.4.3-20260827.exe",
        ],
    },
    Measured {
        tag: "v1.4.2-20260803",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.4.2-20260803.zip",
            "crossdesk-win-x64-v1.4.2-20260803.exe",
        ],
    },
    Measured {
        tag: "v1.4.1-20260728",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.4.1-20260728.zip",
            "crossdesk-win-x64-v1.4.1-20260728.exe",
        ],
    },
    Measured {
        tag: "v1.4.0-20260727",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.4.0-20260727.zip",
            "crossdesk-win-x64-v1.4.0-20260727.exe",
        ],
    },
    Measured {
        tag: "v1.3.7-20260719",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.7-20260719.zip",
            "crossdesk-win-x64-v1.3.7-20260719.exe",
        ],
    },
    Measured {
        tag: "v1.3.6-20260529",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.6-20260529.zip",
            "crossdesk-win-x64-v1.3.6-20260529.exe",
        ],
    },
    Measured {
        tag: "v1.3.5-20260528-8f3959e",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.5-20260528-8f3959e.zip",
            "crossdesk-win-x64-v1.3.5-20260528-8f3959e.exe",
        ],
    },
    Measured {
        tag: "v1.3.4-20260507-a3aedcb",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.4-20260507-a3aedcb.zip",
            "crossdesk-win-x64-v1.3.4-20260507-a3aedcb.exe",
        ],
    },
    Measured {
        tag: "v1.3.3-20260428-b7a031b",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.3-20260428-b7a031b.zip",
            "crossdesk-win-x64-v1.3.3-20260428-b7a031b.exe",
        ],
    },
    Measured {
        tag: "v1.3.2-20260414-ecbec4d",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.2-20260414-ecbec4d.zip",
            "crossdesk-win-x64-v1.3.2-20260414-ecbec4d.exe",
        ],
    },
    Measured {
        tag: "v1.3.1-20260320-f7f62c5",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.1-20260320-f7f62c5.zip",
            "crossdesk-win-x64-v1.3.1-20260320-f7f62c5.exe",
        ],
    },
    Measured {
        tag: "v1.3.0-20260310-b230b85",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.3.0-20260310-b230b85.zip",
            "crossdesk-win-x64-v1.3.0-20260310-b230b85.exe",
        ],
    },
    Measured {
        tag: "v1.2.4-20260213-42506b8",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.2.4-20260213-42506b8.zip",
            "crossdesk-win-x64-v1.2.4-20260213-42506b8.exe",
        ],
    },
    Measured {
        tag: "v1.2.3-20260212-103b837",
        pre: false,
        assets_total: 6,
        win: &[
            "crossdesk-win-x64-portable-v1.2.3-20260212-103b837.zip",
            "crossdesk-win-x64-v1.2.3-20260212-103b837.exe",
        ],
    },
    Measured {
        tag: "v1.2.2-20260211-957792a",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.2.2-20260211-957792a.exe"],
    },
    Measured {
        tag: "v1.2.1-20260205-2e8ce6a",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.2.1-20260205-2e8ce6a.exe"],
    },
    Measured {
        tag: "v1.2.0-20251230-78c82f7",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.2.0-20251230-78c82f7.exe"],
    },
    Measured {
        tag: "v1.1.14-20251210-b2654ea",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.14-20251210-b2654ea.exe"],
    },
    Measured {
        tag: "v1.1.13-20251209-58c24b7",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.13-20251209-58c24b7.exe"],
    },
    Measured {
        tag: "v1.1.12-20251206-1f6a218",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.12-20251206-1f6a218.exe"],
    },
    Measured {
        tag: "v1.1.11-20251128-feb9f2f",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.11-20251128-feb9f2f.exe"],
    },
    Measured {
        tag: "v1.1.10-20251128-f6eda34",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.10-20251128-f6eda34.exe"],
    },
    Measured {
        tag: "v1.1.9-20251128-5d9a0a3",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.9-20251128-5d9a0a3.exe"],
    },
    Measured {
        tag: "v1.1.8-20251128-3d8249b",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.8-20251128-3d8249b.exe"],
    },
    Measured {
        tag: "v1.1.7-20251127-a964c6b",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.7-20251127-a964c6b.exe"],
    },
    Measured {
        tag: "v1.1.6-20251127-239da37",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.6-20251127-239da37.exe"],
    },
    Measured {
        tag: "v1.1.5-20251125-7c940d6",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.5-20251125-7c940d6.exe"],
    },
    Measured {
        tag: "v1.1.4-20251124-2188adb",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.4-20251124-2188adb.exe"],
    },
    Measured {
        tag: "v1.1.3-20251123-51409e1",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.3-20251123-51409e1.exe"],
    },
    Measured {
        tag: "v1.1.2-20251121-07c7c7f",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-v1.1.2-20251121-07c7c7f.exe"],
    },
    Measured {
        tag: "v1.1.1-20251114-53a41a6",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.1.1-20251114-53a41a6.exe"],
    },
    Measured {
        tag: "v1.1.0-beta-e9ced9f",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.1.0-beta-e9ced9f.exe"],
    },
    Measured {
        tag: "v1.0.4-beta-e269a7f",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.0.4-beta-e269a7f.exe"],
    },
    Measured {
        tag: "v1.0.3-beta-b3132db",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.0.3-beta-b3132db.exe"],
    },
    Measured {
        tag: "v1.0.2-beta-495d179",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.0.2-beta-495d179.exe"],
    },
    Measured {
        tag: "v1.0.1-beta-cba644f",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.0.1-beta-cba644f.exe"],
    },
    Measured {
        tag: "v1.0.0",
        pre: false,
        assets_total: 5,
        win: &["crossdesk-win-x64-1.0.0.exe"],
    },
];

fn digest_str() -> Option<String> {
    Some(format!("sha256:{}", "ab".repeat(32)))
}

/// fixture 行 → 引擎 Release(归一化 version = tag 剥前导 v,与 fetch 同形;
/// 全部资产带官方 digest —— 891/891 实测)。
fn release(m: &Measured) -> Release {
    Release {
        version: m.tag.strip_prefix('v').unwrap_or(m.tag).to_string(),
        tag: m.tag.to_string(),
        pre_release: m.pre,
        published_at: None,
        assets: m
            .win
            .iter()
            .map(|n| Asset {
                name: n.to_string(),
                url: format!(
                    "https://github.com/{}/{}/releases",
                    facts::REPO_OWNER,
                    facts::REPO_NAME
                ),
                browser: None,
                size: None,
                digest: digest_str(),
            })
            .collect(),
        notes: None,
    }
}

fn synth(tag: &str, pre: bool, digested: bool, names: &[&str]) -> Release {
    Release {
        version: tag.strip_prefix('v').unwrap_or(tag).to_string(),
        tag: tag.to_string(),
        pre_release: pre,
        published_at: None,
        assets: names
            .iter()
            .map(|n| Asset {
                name: n.to_string(),
                url: "https://example.invalid".into(),
                browser: None,
                size: None,
                digest: if digested { digest_str() } else { None },
            })
            .collect(),
        notes: None,
    }
}

async fn rpc(method: &str) -> Value {
    crossdesk::CrossDesk
        .rpc(method, json!({}))
        .await
        .unwrap_or_else(|e| panic!("rpc {method} 必须可调用: {e}"))
}

/// 声明面(rpc 投影)的字符串值**不得**含凭据材料特征,键名不得是凭据字段。
async fn scan_all_declared_surfaces() -> Vec<String> {
    let mut hits = facts::credential_hits(&json!(spec()));
    for m in [
        "data.credential.contract",
        "version.channel",
        "process.model",
        "window.activation.policy",
        "uninstall.scope",
        "log.export",
        "install.integrity",
        "network.model",
    ] {
        let out = rpc(m).await;
        let mut h = facts::credential_hits(&out);
        h.retain(|x| hits.iter().all(|o| o != x));
        hits.extend(h);
    }
    hits
}

// ---------- 两枚"第一次"的取值与逐条账 ----------

#[test]
fn crossdesk_is_the_first_consumer_of_both_list_shape_gates() {
    assert_eq!(spec().tag_glob.as_deref(), Some(facts::TAG_GLOB));
    assert_eq!(facts::TAG_GLOB, "v*.*.*");
    assert!(spec().require_official_digest);
    assert!(spec().has_list_gate());
    // 下限轴保持独立:形状账不许挪到 min_version 上(piik 的轴分离纪律)
    assert_eq!(spec().min_version, None);
}

#[test]
fn measured_57_rows_verdict_table() {
    assert_eq!(MEASURED.len(), 57, "复跑上游若条数变了,先重取证再动判据");
    let mut in_rows = 0usize;
    let mut table = String::new();
    let mut offenders = Vec::new();
    for m in MEASURED {
        let v = list_verdict(spec(), &release(m));
        if v.is_listed() {
            in_rows += 1;
        }
        table.push_str(&format!(
            "{:<32} pre={:<5} assets={:>3} => {:?}\n",
            m.tag, m.pre, m.assets_total, v
        ));
        // 全表只许出现两种档位:Listed 与 TagShape(57 条 flag 全 false、digest 全在)
        if !matches!(v, GateVerdict::Listed | GateVerdict::TagShape) {
            offenders.push((m.tag, v));
        }
    }
    println!(
        "==== crossdesk 57 条逐条 in/out(list_verdict,glob={:?}) ====\n{table}",
        spec().tag_glob
    );
    assert!(
        offenders.is_empty(),
        "档位越界(只许 Listed/TagShape): {offenders:?}"
    );
    assert_eq!(
        in_rows, 55,
        "入列必须恰为 55(v 前缀全族),出局恰 2(latest + android)"
    );
    // 两面各点一条钉死
    let latest = MEASURED
        .iter()
        .find(|m| m.tag == facts::ROLLING_LATEST_TAG)
        .unwrap();
    assert_eq!(
        list_verdict(spec(), &release(latest)),
        GateVerdict::TagShape
    );
    assert_eq!(latest.assets_total, facts::ROLLING_LATEST_ASSETS);
    let android = MEASURED
        .iter()
        .find(|m| m.tag.starts_with("android-"))
        .unwrap();
    assert_eq!(
        list_verdict(spec(), &release(android)),
        GateVerdict::TagShape
    );
}

#[test]
fn four_legit_variant_shapes_survive_the_glob() {
    // 主形制 / -N- 重发 / -YYYYMMDD-<7hex> / beta —— 一条都不许误伤(v1.0.0 也在此钉)
    for (tag, expect_in) in [
        ("v1.7.8-20261201", true),
        ("v1.7.8-1-20261201", true),
        ("v1.3.5-20260528-8f3959e", true),
        ("v1.1.0-beta-e9ced9f", true),
        ("v1.0.0", true),
    ] {
        let m = MEASURED
            .iter()
            .find(|x| x.tag == tag)
            .unwrap_or_else(|| panic!("{tag} 不在实测表"));
        assert_eq!(
            list_verdict(spec(), &release(m)).is_listed(),
            expect_in,
            "{tag}"
        );
    }
    // 形制计数与 TAG_SHAPES 账面一致(21+3+25+5+1 = 55)
    let kept: Vec<_> = MEASURED
        .iter()
        .filter(|m| list_verdict(spec(), &release(m)).is_listed())
        .collect();
    let sum: usize = facts::TAG_SHAPES.iter().map(|(_, _, c)| c).sum();
    assert_eq!(sum, MEASURED.len());
    assert_eq!(kept.len(), 55);
    let n_rep = kept.iter().filter(|m| regex_shape(m.tag, 3)).count();
    assert_eq!(n_rep, 3, "-N- 重发变体实测 3 条,一条不能少");
}

/// 粗形制分类(只为钉计数账,不进判据链):第 4 段是纯数字重发号。
fn regex_shape(tag: &str, kind: usize) -> bool {
    // kind 3 = vX.Y.Z-<1~2位>-YYYYMMDD(重发);其余 kind 未用
    match kind {
        3 => {
            let Some(rest) = tag.strip_prefix('v') else {
                return false;
            };
            let parts: Vec<_> = rest.split('-').collect();
            parts.len() == 3 && parts[2].len() == 8 && parts[2].bytes().all(|b| b.is_ascii_digit())
        }
        _ => false,
    }
}

#[test]
fn rolling_latest_exits_with_named_reason_not_silently() {
    let list: Vec<Release> = MEASURED.iter().map(release).collect();
    let (kept, rejected) = gate_releases_detailed(spec(), list);
    assert_eq!(kept.len(), 55);
    let (row, verdict) = rejected
        .iter()
        .find(|(r, _)| r.tag == facts::ROLLING_LATEST_TAG)
        .expect("latest 必须在 rejected 侧点名,不许静默少一条");
    assert_eq!(*verdict, GateVerdict::TagShape);
    assert_eq!(verdict.phrase(), facts::GATE_VERDICT_SHAPE_PHRASE);
    assert_eq!(row.tag, facts::ROLLING_LATEST_TAG);
    assert_eq!(
        row.version,
        facts::ROLLING_LATEST_TAG,
        "无 v 前缀的 tag 原样归一"
    );
    // 出局行的话术上屏形态 = "tag latest:{phrase}"(host_view 的拼装由装配根负责,这里钉原料)
    assert!(verdict.phrase().contains("不入列表"));
    // 同族点名:android 行也在 rejected 侧,拒因同为 TagShape(草案 §8 裁决)
    assert!(rejected
        .iter()
        .any(|(r, v)| r.tag.starts_with("android-") && v == &GateVerdict::TagShape));
}

#[test]
fn prerelease_flag_is_never_the_carrier_for_crossdesk() {
    // 57 条全 flag=false ⇒ "flag-only"的列表闸在本家一条都挡不住(引擎注释的实证本体)
    assert!(MEASURED.iter().all(|m| !m.pre));
    // 档位序:flag 在形状**前**(预发布剔重先判)—— 合形行拿 Prerelease 不拿 TagShape
    assert_eq!(
        list_verdict(spec(), &synth("v9.9.9-20990101", true, true, &[])),
        GateVerdict::Prerelease
    );
}

#[test]
fn shape_gate_orders_before_digest_gate() {
    // latest 行若哪天没摘要,也只拿 TagShape(一条 release 只拿第一个拒因)
    assert_eq!(
        list_verdict(
            spec(),
            &synth("latest", false, false, &["crossdesk-win-x64-1.7.8.exe"])
        ),
        GateVerdict::TagShape
    );
}

#[test]
fn digest_hole_exits_with_named_reason() {
    // "哪天上游漏挂摘要机主看到的该是什么"的判据化:出局 + 拒因原文,不静默、不列出
    let r = synth(
        "v9.9.9-20990101",
        false,
        false,
        &["crossdesk-win-x64-portable-v9.9.9-20990101.zip"],
    );
    assert_eq!(list_verdict(spec(), &r), GateVerdict::Digest);
    // 弱摘要同剔(只能判传输无损,不是信任根)
    let mut weak = r.clone();
    weak.assets
        .iter_mut()
        .for_each(|a| a.digest = Some("sha1:".to_string() + &"0".repeat(40)));
    assert_eq!(list_verdict(spec(), &weak), GateVerdict::Digest);
    // 零资产行也走本档出拒因:摘要洞不许洗成"没有资产"
    assert!(!list_verdict(spec(), &synth("v9.9.9-20990101", false, true, &[])).is_listed());
    assert_eq!(
        GateVerdict::Digest.phrase(),
        facts::GATE_VERDICT_DIGEST_PHRASE
    );
    // 而真实 57 条对它零代价:没有任何一行拿 Digest
    assert!(MEASURED
        .iter()
        .all(|m| list_verdict(spec(), &release(m)) != GateVerdict::Digest));
}

#[test]
fn the_glob_is_the_engine_one_and_only_matcher() {
    // 判定与引擎 glob_match 同一枚(不发明第二套):逐行 verdict==Listed ⟺ glob_match(tag)
    for m in MEASURED {
        let listed = list_verdict(spec(), &release(m)).is_listed();
        assert_eq!(listed, glob_match(facts::TAG_GLOB, m.tag), "{}", m.tag);
    }
    // 大小写不敏感 + 空 tag 回落 version(nanazip::stable_candidate 同形)
    let zip = ["crossdesk-win-x64-portable-v1.7.8-20261201.zip"];
    // 大小写不敏感钉死;空 tag 回落归一化 version 的**方向性后果**也要钉:
    // 归一值不补 v,而本家形状以 v 锚定 ⇒ 无 tag 行拿 TagShape 拒因(不是静默)。
    // GitHub 源的 release 恒带 tag,此档只是形状闸的语义边界(nanazip 回落同形,见
    // `bg_artifact::fetch::list_verdict` 注);要收站点行得换 pattern 词汇,不在本家。
    assert_eq!(
        list_verdict(spec(), &synth("V1.7.8-20261201", false, true, &zip)),
        GateVerdict::Listed
    );
    let mut fallback = synth("", false, true, &zip);
    fallback.version = "1.7.8-20261201".into();
    assert_eq!(list_verdict(spec(), &fallback), GateVerdict::TagShape);
    let mut out = synth("", false, true, &zip);
    out.version = "latest".into();
    assert_eq!(list_verdict(spec(), &out), GateVerdict::TagShape);
}

// ---------- 资产闸与便携先行(D59 默认②)的如实后果 ----------

#[test]
fn portable_channel_picks_zip_and_only_zip() {
    let mut picked = 0usize;
    for m in MEASURED {
        let r = release(m);
        if !list_verdict(spec(), &r).is_listed() {
            continue;
        }
        let got = spec().asset.pick(&r.assets, &r.version);
        if let Some(a) = got {
            picked += 1;
            assert!(
                a.name.contains("win-x64-portable") && a.name.ends_with(".zip"),
                "{} 挑中了非便携 zip: {}",
                m.tag,
                a.name
            );
            assert!(
                !a.name.contains("ios"),
                "{} 的 ios v0.0.1 噪声行漏网: {}",
                m.tag,
                a.name
            );
        }
    }
    assert_eq!(
        picked, 32,
        "v1.2.3 起 32 条成对行全部配中便携 zip(latest 已出局不计)"
    );
}

#[test]
fn exe_only_rows_degrade_honestly_not_falsely() {
    // 便携先行裁决的代价面:v1.2.2 以前(含 beta 线)只发过 NSIS exe ⇒
    // 入列但"无匹配资产"(诚实降级);**绝不允许** pick 悄悄拿安装器冒充便携。
    let mut no_asset = 0usize;
    for m in MEASURED {
        let r = release(m);
        if !list_verdict(spec(), &r).is_listed() {
            continue;
        }
        if spec().asset.pick(&r.assets, &r.version).is_none() {
            no_asset += 1;
            assert!(
                m.assets_total > 0,
                "{:?} 不能是零资产行(那是另一码事)",
                m.tag
            );
        }
    }
    assert_eq!(
        no_asset, 23,
        "23 条仅 exe 合法行 = 无匹配资产,一条不多一条不少"
    );
}

#[test]
fn declares_x64_only_with_discrepancy_booked() {
    // 红线⑤:文档宣称双架构 vs 货架 x86 资产 = 0(档案 #40 族)
    let pat = bg_artifact::spec::AssetRule::pattern(&spec().asset);
    assert!(pat.contains("win-x64"), "资产形制只许声明 x64: {pat}");
    assert!(!pat.contains("x86"), "x86 不许进资产 pattern: {pat}");
    assert_eq!(facts::ARCH_MEASURED_X86_WIN_ASSETS, 0);
    assert!(
        facts::ARCH_CLAIM.contains("README.md:90"),
        "文档宣称的出处要落到行: {}",
        facts::ARCH_CLAIM
    );
    assert!(facts::ARCH_DISCREPANCY.contains("x86") && facts::ARCH_DISCREPANCY.contains("x64"));
    // 数据面自证:全 fixture 资产名里没有任何 32 位 x86 Windows 资产被 pattern 命中
    for m in MEASURED {
        for n in m.win {
            let lower = n.to_lowercase();
            let x86 = lower.contains("-win-x86-");
            assert!(
                !(x86 && glob_match(pat, n)),
                "pattern 竟能挑中 32 位资产: {n}"
            );
        }
    }
}

// ---------- 五条红线的声明面判据 ----------

#[tokio::test]
async fn credentials_are_paths_only_never_values() {
    // 红线①:整张声明面(spec + 全部 rpc 投影)过凭据扫描器,零命中
    assert_eq!(scan_all_declared_surfaces().await, Vec::<String>::new());
    let contract = rpc("data.credential.contract").await;
    assert_eq!(contract["reads_credentials"], json!(false));
    assert!(
        contract["copies_whole_tree_on_import"].as_bool().unwrap(),
        "导入=整树复制(只搬不读)"
    );
    // status.json(SYSTEM 域明文行)在"不读"名单里,路径本身允许登记
    let never = contract["never_read"].as_array().unwrap();
    assert!(never
        .iter()
        .any(|v| v.as_str().unwrap().contains("status.json")));
    // D48③ 的不适用声明在场(那是百工自家账本口径,不许替上游搬平)
    let note = contract["portability_note"].as_str().unwrap();
    assert!(note.contains("D48") && note.contains("不适用"), "{note}");
}

#[tokio::test]
async fn service_side_stays_out_of_jurisdiction() {
    // 红线②:服务/unattended 动词零声明(禁词表 = facts::SERVICE_WORDS)
    let blob = serde_json::to_string(&json!(spec())).unwrap();
    for w in facts::SERVICE_WORDS {
        assert!(
            !blob.contains(w),
            "声明面出现了服务动词 {w}(代启停服务/代改 HKLM 的形状)"
        );
    }
    assert!(
        spec().process.args.is_empty(),
        "冷启动恒零参数,服务旗不许进 args"
    );
    assert!(
        facts::is_service_side(facts::SERVICE_EXE)
            && facts::is_service_side(facts::SESSION_HELPER_EXE)
    );
    assert!(
        !facts::is_managed_process(facts::SERVICE_EXE)
            && !facts::is_managed_process(facts::EXE_NAME.trim_end_matches(".exe"))
    );
    assert!(
        facts::is_managed_process("CrossDesk.exe") && facts::is_managed_process("crossdesk.exe")
    );
    // 服务侧 exe 不在托管进程清单(结构豁免,不是话术豁免)
    assert_eq!(facts::MANAGED_PROCESSES, &[facts::EXE_NAME]);
    // HKLM 探测的执行件归属已声明(依赖边 D56②:方言只交判据)
    let pm = rpc("process.model").await;
    assert!(pm["hklm_probe"]["executor"]
        .as_str()
        .unwrap()
        .contains("装配根"));
    assert!(pm["service_side_exempt"]["policy"]
        .as_str()
        .unwrap()
        .contains("不随宿主杀"));
}

#[tokio::test]
async fn activate_never_stages_a_second_instance() {
    // 红线③:唤窗形状 = SecondInstance,其余信使协议零声明
    use bg_artifact::spec::Messenger;
    assert!(matches!(
        spec().process.messenger,
        Some(Messenger::SecondInstance)
    ));
    assert!(
        !spec().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "per-user 锁不是全局锁"
    );
    assert!(
        spec().process.mutex.is_none(),
        "锁名含动态 SID,静态声明位装不下(理由在 facts)"
    );
    let open = spec()
        .actions
        .iter()
        .find(|a| a.id == "open_window")
        .unwrap();
    for (state, phrase) in &open.title_for {
        for bad in facts::FORBIDDEN_ACTIVATE_CLAIMS {
            assert!(
                !phrase.contains(bad),
                "唤窗话术({state})含 rustdesk 反向语义 {bad:?}"
            );
        }
    }
    let wa = rpc("window.activation.policy").await;
    assert!(wa["messenger"].as_str().unwrap().contains("SecondInstance"));
    assert!(wa["lock"]["pattern"].as_str().unwrap().contains("<SID>"));
}

#[tokio::test]
async fn uninstall_is_never_executed_and_purge_is_register_only() {
    // 红线④:声明面没有"代执行卸载"的动词;purge 只登记,拒语零完成式
    for a in &spec().actions {
        assert!(
            !a.id.contains("uninstall"),
            "卸载不许做成 spec 动作(引导系统入口/typed 通用面)"
        );
    }
    assert!(
        spec().uninstall_advisory.contains("设置-应用")
            || spec().uninstall_advisory.contains("设置")
    );
    assert!(
        spec().uninstall_advisory.contains("重启"),
        "卸载可能要重启这句必须在场"
    );
    assert!(spec().uninstall_advisory.contains("绝不代跑"));
    assert!(spec().uninstall_advisory.contains("只登记不实施"));
    for (_, _, implemented) in facts::PURGE_REGISTERED {
        assert!(!*implemented, "purge 项翻 true 需要单列批准,不许顺手");
    }
    // 拒语(回执话术)不得出现完成式词
    for bad in ["已清理", "已删除", "已卸载", "完成"] {
        assert!(
            !facts::PURGE_REFUSAL.contains(bad),
            "purge 拒语含完成式 {bad:?}: {}",
            facts::PURGE_REFUSAL
        );
    }
    let us = rpc("uninstall.scope").await;
    assert!(us["system_installer"].as_str().unwrap().contains("不代跑"));
}

#[tokio::test]
async fn upstream_logs_are_never_ingested_or_exported() {
    // 红线⑥:导出 ZIP 含未脱敏日志 ⇒ 不接日志面、不代跑导出
    assert!(!spec().has_stdout_log);
    for a in &spec().actions {
        assert!(
            !a.id.contains("log") && !a.id.contains("export"),
            "日志/导出动词不许进声明面: {}",
            a.id
        );
    }
    let le = rpc("log.export").await;
    assert_eq!(le["refused"], json!(true));
    assert!(le["why"].as_str().unwrap().contains("未脱敏"));
    assert!(le["why"].as_str().unwrap().contains("USER_GUIDE_EN.md:349"));
    assert_eq!(
        le["baigong_log_surface"]["ingests_upstream_logs"],
        json!(false)
    );
}

// ---------- 草案 §8 的字段对账与 ENTRY ----------

#[test]
fn draft_field_parity() {
    assert_eq!(spec().id, "crossdesk");
    assert_eq!(spec().layout.anchor, spec().process.exe);
    assert_eq!(spec().layout.anchor, facts::EXE_NAME);
    assert_eq!(spec().layout.tree_prefix, "crossdesk_");
    assert_eq!(spec().process.exe, "CrossDesk.exe");
    match &spec().source {
        Source::Github { owner, name } => {
            assert_eq!((owner.as_str(), name.as_str()), ("kunkundi", "crossdesk"))
        }
        _ => panic!("托管标的 = Github(草案 §8)"),
    }
    assert_eq!(spec().repo_url, "https://github.com/kunkundi/crossdesk");
    assert_eq!(facts::PORT_DIRECT, 52888);
    assert!(facts::HKLM_UNINSTALL_ANCHOR.contains(r"Uninstall\CrossDesk"));
}

#[test]
fn entry_is_hosted_and_description_is_upstream_verbatim() {
    let e: &CatalogEntry = &crossdesk::spec::ENTRY;
    assert_eq!(e.id, spec().id);
    assert!(matches!(e.kind, KindTag::Hosted), "托管标的走 A 路(裁决③)");
    assert_eq!(
        e.category, "network",
        "分组取同族一手:hanxi catalog.go:490 rustdesk 同位"
    );
    // description 取材口径(本家 hanxi 零命中):仓库 API 原句,不许自造
    assert_eq!(
        e.description,
        "一款支持 Web 客户端访问的轻量级跨平台远程桌面软件"
    );
    assert_ne!(e.description, e.name_cn);
    assert!(
        e.description.contains(' '),
        "形态闸:说明不许复读名称(含空格,mangodisk 教训同族)"
    );
    let m = crossdesk::CrossDesk;
    assert!(matches!(m.kind(), ModuleKind::Hosted));
    assert!(
        m.spec().is_some(),
        "spec() 在场 = 引擎接管(pump.rs:172 判据的声明侧)"
    );
}

#[test]
fn no_second_matcher_and_no_extra_spec_fields() {
    // 形状账只结一次:tag_glob 之外不许再有 tag 过滤函数(本测试 crate 里 facts 的
    // 公开面清单就是证据 —— 判据链只引用引擎 list_verdict/glob_match)。
    // 同时钉住 TAG_SHAPES 账面与 57 条一致:55 in + 2 out。
    let kept = MEASURED
        .iter()
        .filter(|m| list_verdict(spec(), &release(m)).is_listed())
        .count();
    assert_eq!((kept, MEASURED.len() - kept), (55, 2));
}
