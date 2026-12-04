//! 更新雷达 —— 35 托管共用一份实现(差异只读 spec,不写 35 遍)。
//!
//! 分层(可测性优先):
//! - [`pick_update`] 纯判据:已装版本 + 远端列表 + spec 策略 → 该不该点亮;
//! - [`check_one`] 取数:落位账本(tree.list) + 远端(fetch::releases);
//! - [`check_all`] 并发扫描 + 逐项结果(网络失败与"无新版"分开报,不混为一谈);
//! - [`spawn_periodic`] 调度:启动后一轮 + 周期一轮,退出用 `radar_stop` 收手。
//!
//! 策略口径(D11 机主已定):默认 `StableOnly` —— 预发布/dev/nightly 不点亮红点。
//! 未安装的模块不点亮(雷达只回答"有更新",安装入口在版本表)。
//!
//! 调度形态照 hanxi 实测语义(2026-12-03 取证,`internal/updatewatch/scheduler.go`):
//! - **无常驻周期轮询**(hanxi 刻意裁撤,非欠账):只有「启动一轮 + 手动 + 落位后重判」;
//!   落位重判在百工由「动作成功 → 显式 Overview」承担(见 pump.rs),不另设钩子;
//! - 并发上限 3(撞限流)、单模块 60s 预算(慢镜像不拖整轮);
//! - **失败 ≠ 无更新**:判定失败保持原状态不清账(hanxi #93 幽灵态同口径);
//! - 结果落 `state/updates.json`,启动时回灌首帧红点(回灌前对账剔账,防幽灵红点)。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use bg_artifact::fetch::{self, Release};
use bg_artifact::spec::{RadarPolicy, Spec};
use bg_artifact::tree::Tree;
use bg_artifact::versioncmp::Version;
use bg_rpc::Event;
use serde::{Deserialize, Serialize};

use crate::Core;

/// 并发上限(hanxi `maxConcurrency=3`:齐打上游会撞限流)。
const MAX_CONCURRENCY: usize = 3;
/// 单模块判定预算(hanxi `defaultCheckBudget`=60s:4 镜像 × 12s HTTP 余量)。
const CHECK_BUDGET_SEC: u64 = 60;
const CHECK_BUDGET: Duration = Duration::from_secs(CHECK_BUDGET_SEC);

/// 一轮扫描的结论(点亮判据)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub from: String,
    pub to: String,
    pub pre: bool,
}

/// 版本串噪声剔除(spec.update.strip_suffixes 单源,如 "-win64")。
fn clean(spec: &Spec, raw: &str) -> String {
    let mut s = raw.to_string();
    for noise in &spec.update.strip_suffixes {
        s = s.replace(noise.as_str(), "");
    }
    s
}

/// 纯判据:该模块是否有"比已装更新的可装版本"。
///
/// 返回 None 的四种情况语义不同,调用方不得混报:
/// 1. **无版本面**(`Source::None`,如 douzy 的钉版本安装)—— 没列表可查,不算错;
/// 2. **产品退订**(`Spec::radar_opt_out`,如 piik 的日更风暴、frpc 的未接线现状)——
///    版本表照列、手动追更照走,只是不点亮"可用更新";
/// 3. 未安装 —— 雷达只管"有更新",安装走版本表;
/// 4. 无更高可版本 —— 真的没新版。
///    1/2 两条由 [`Spec::radar_eligible`] 一起收口,**本函数不许自己拼条件** ——
///    两条轴各管一头(正交性论证见该函数),在这里分叉写两次就会漂移。
pub fn pick_update(spec: &Spec, installed: Option<&str>, releases: &[Release]) -> Option<Hit> {
    // 出处:piik/module.go:6-13「刻意不实现 extapi.UpdateChecker…后人勿把它当遗漏
    // 顺手补上 CheckUpdate」(比较链保留但不接,check_update.go:31)。改前这里只认
    // `Source::None`(radar.rs:64-70 的现状缺陷),于是"有列表但不追更"的模块被误点亮。
    if !spec.radar_eligible() {
        return None;
    }
    let cur = Version::parse(&clean(spec, installed?))?;
    let allow_pre = matches!(spec.update.radar, RadarPolicy::StablePlusPre);

    let mut best: Option<(Version, &Release)> = None;
    for r in releases {
        if r.pre_release && !allow_pre {
            continue; // D11:stable-only 不点亮预发布
        }
        let Some(v) = Version::parse(&clean(spec, &r.version)) else {
            continue; // 解析不了的版本串不参与比较(上游噪声,如实跳过)
        };
        if v <= cur {
            continue;
        }
        let better = match &best {
            Some((bv, _)) => v > *bv,
            None => true,
        };
        if better {
            best = Some((v, r));
        }
    }
    let (_, r) = best?;
    Some(Hit {
        from: installed.unwrap_or_default().to_string(),
        to: r.version.clone(),
        pre: r.pre_release,
    })
}

/// 已装版本取"版本树最新"(降序首个),与 hanxi `ListInstalled()[0]` 同口径
/// (不是 active 指针;切 active 不重判是上游设计,#149 有记)。
pub fn best_installed(spec: &Spec, versions: &[String]) -> Option<String> {
    let mut ordered: Vec<(Version, String)> = Vec::new();
    let mut unparsable: Vec<String> = Vec::new();
    for raw in versions {
        match Version::parse(&clean(spec, raw)) {
            Some(v) => ordered.push((v, raw.clone())),
            None => unparsable.push(raw.clone()),
        }
    }
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    // 账本全是解析不了的版本串时,取其一参与"已装"判定(不做数字比较)
    ordered
        .pop()
        .map(|(_, raw)| raw)
        .or_else(|| unparsable.pop())
}

/// 单模块查更:落位账本 + 远端列表 → 命中则广播 `Event::UpdateFound`。
pub async fn check_one(core: &Arc<Core>, id: &str) -> Result<Option<Hit>, String> {
    let Some(module) = core.registry.get(id) else {
        return Err(format!("unknown module: {id}"));
    };
    let Some(spec) = module.spec() else {
        return Ok(None); // 自建模块无版本面
    };
    // 预取闸与判定闸同一颗核:不合格就不回源。改前这里只认 `Source::None`,
    // 于是 frpc 这类"有列表但退订"的模块每轮扫描照打一次 GitHub API、取回列表
    // 再被 pick_update 丢掉——白烧网络(未认证限流 60 次/小时,一家就吃掉配额)。
    // 出处:Spec::radar_eligible 文档(spec.rs:1366-1372 点名本行是现状缺陷落点)、
    // piik `module.go:6-13` 负裁决(后人勿补 CheckUpdate 接线)、frpc 在 hanxi 全仓
    // 无 CheckUpdate 实现(frpc/service.go:99 有列表而 module.go 清单缺席)。
    if !spec.radar_eligible() {
        return Ok(None);
    }

    // 已装真相两档(判据与总览同源 = install_channel.proof(),不另立 id 名单):
    //  · 解包形态:versions/ 账本;
    //  · 包渠道形态:**包注册查询**。拿 Tree 判包渠道 = 树里恒为空 ⇒ 雷达永远哑
    //    (TASKS-NANAZIP §8 接线点 4;nanazip 的 `update_check` 之所以只能回
    //    `installed: None`,就是因为方言拿不到注册查询)。
    // 查询失败按"不知道"处理并回 Err:本轮该模块记为判定失败(雷达口径 = 失败保持原状),
    // **不许当成"未安装"去灭灯**(档案 #18/#32 同族:灭灯必须是"追平了"的事实)。
    let installed: Option<String> = if crate::pkgchan::is_package_channel(spec) {
        match crate::pkgchan::registered_version(spec, crate::pkgchan::system_probe()).await {
            Ok(v) => v,
            Err(e) => return Err(format!("包注册查询失败:{e}")),
        }
    } else {
        let tree = Tree::open(core.versions_root.clone(), spec);
        let metas = tree.list().map_err(|e| format!("读落位账本: {e}"))?;
        best_installed(
            spec,
            &metas.into_iter().map(|m| m.version).collect::<Vec<_>>(),
        )
    };

    let releases = fetch::gate_releases(
        spec,
        fetch::releases(&spec.source)
            .await
            .map_err(|e| format!("远端不可达: {e}"))?,
    );
    // 包渠道再加一道形态闸:资产名不精确(`NanaZip_<tag>.msixbundle`)或缺合规 sha256 的
    // release **不可追**,亮灯了也装不上(判据单源在方言 `nanazip::stable_candidate`,
    // 这里只按它筛列表,不复刻闸序)。
    let releases = if crate::pkgchan::is_package_channel(spec) {
        releases
            .into_iter()
            .filter(|r| bg_modules::nanazip::stable_candidate(r).is_ok())
            .collect()
    } else {
        releases
    };
    // 下限闸在雷达列表同样生效:低于托管下限的版本不该点亮"可用更新"
    // (装了也起不来却说"有更新"= 谎报;出局位置照 hanxi piik
    // `version/remote.go:44-47,261-263`「宁拒不猜」,列表层一次收口)。
    let hit = pick_update(spec, installed.as_deref(), &releases);
    if let Some(hit) = &hit {
        core.router.emit(Event::UpdateFound {
            module: id.to_string(),
            from: hit.from.clone(),
            to: hit.to.clone(),
            pre: hit.pre,
        });
    }
    Ok(hit)
}

/// 全量扫描。并发上限 4(35 个模块齐打上游会撞限流,hanxi updatewatch 同口径);
/// 单项失败只记进 errors,不拖垮整轮。
pub async fn check_all(core: &Arc<Core>) -> serde_json::Value {
    // hidden 条目(D6 heukms)不参与扫描:UI 不可见时点亮红点无处可看
    let ids: Vec<String> = core
        .registry
        .catalog()
        .into_iter()
        .filter(|e| !e.hidden)
        .map(|e| e.id.to_string())
        .collect();

    let mut hits = Vec::new();
    let mut errors = Vec::new();
    let mut skipped = 0usize;

    for chunk in ids.chunks(MAX_CONCURRENCY) {
        let mut set = tokio::task::JoinSet::new();
        for id in chunk {
            let core = core.clone();
            let id = id.clone();
            set.spawn(async move {
                let outcome = tokio::time::timeout(CHECK_BUDGET, check_one(&core, &id)).await;
                (
                    id.clone(),
                    match outcome {
                        Ok(result) => result,
                        Err(_) => Err(format!("判定超时(>{CHECK_BUDGET_SEC}s),保持原状态",)),
                    },
                )
            });
        }
        while let Some(out) = set.join_next().await {
            let Ok((id, result)) = out else { continue };
            match result {
                Ok(Some(hit)) => hits.push(serde_json::json!({
                    "module": id, "from": hit.from, "to": hit.to, "pre": hit.pre,
                })),
                Ok(None) => skipped += 1,
                Err(error) => errors.push(serde_json::json!({ "module": id, "error": error })),
            }
        }
    }

    let summary = serde_json::json!({
        "checked": ids.len(),
        "hits": hits,
        "errors": errors,
        "skipped": skipped,
    });
    // 每轮收口都落账(手动与启动同路):下次首帧红点靠它回灌
    persist(core, &summary);
    summary
}

/// 账本(`state/updates.json`):上一轮的"有新版"判定,供下次启动首帧点亮。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Available {
    pub from: String,
    pub to: String,
    pub pre: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    /// 本轮收口时间(unix 秒)
    pub checked_at: u64,
    pub available: BTreeMap<String, Available>,
}

fn ledger_path(state_root: &Path) -> std::path::PathBuf {
    state_root.join("updates.json")
}

/// 落盘本轮判定;失败只告警(红点丢一次不影响功能,下次扫描覆盖)。
pub fn persist(core: &Arc<Core>, summary: &serde_json::Value) {
    let mut ledger = Ledger {
        checked_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        available: BTreeMap::new(),
    };
    if let Some(hits) = summary["hits"].as_array() {
        for hit in hits {
            let (Some(id), Some(to)) = (
                hit.get("module").and_then(|v| v.as_str()),
                hit.get("to").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            ledger.available.insert(
                id.to_string(),
                Available {
                    from: hit
                        .get("from")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    to: to.to_string(),
                    pre: hit.get("pre").and_then(|v| v.as_bool()).unwrap_or(false),
                },
            );
        }
    }
    if let Err(e) = bg_kernel::jsonstore::save_json(&ledger_path(&core.state_root), &ledger) {
        tracing::warn!(%e, "更新账本落盘失败(红点下次扫描恢复)");
    }
}

/// 启动回灌:上一轮判定 → 首帧红点。**回灌前逐条对账剔账**(hanxi #93 幽灵态三道闸之一):
/// 已卸载、或已装版本已追平账目的,直接剔掉不点亮。
/// 返回回灌条数;账本缺失/坏档 = 0(不致命)。
pub fn restore(core: &Arc<Core>) -> usize {
    let Ok(ledger) = bg_kernel::jsonstore::load_json::<Ledger>(&ledger_path(&core.state_root))
    else {
        return 0;
    };
    let mut kept = BTreeMap::new();
    let total = ledger.available.len();
    for (id, avail) in ledger.available {
        let Some(module) = core.registry.get(&id) else {
            continue;
        };
        let Some(spec) = module.spec() else {
            continue;
        };
        let tree = Tree::open(core.versions_root.clone(), spec);
        let installed: Vec<String> = tree
            .list()
            .map(|metas| metas.into_iter().map(|m| m.version).collect())
            .unwrap_or_default();
        // 账目里的"更新目标"已被装上 = 追平 → 剔账;彻底没装 = 无红点可回灌
        if installed.is_empty() || installed.iter().any(|v| v == &avail.to) {
            continue;
        }
        core.router.emit(Event::UpdateFound {
            module: id.clone(),
            from: avail.from.clone(),
            to: avail.to.clone(),
            pre: avail.pre,
        });
        kept.insert(id, avail);
    }
    let lit = kept.len();
    if lit != total {
        let pruned = Ledger {
            checked_at: ledger.checked_at,
            available: kept,
        };
        if let Err(e) = bg_kernel::jsonstore::save_json(&ledger_path(&core.state_root), &pruned) {
            tracing::warn!(%e, "剔账回写失败");
        }
    }
    lit
}

/// 启动一轮(一次性,不循环):延迟 `delay` 让首屏取数先跑完。
/// hanxi 口径:无常驻 ticker,后续靠手动 + 落位重判。
pub fn spawn_startup(core: &Arc<Core>, delay: Duration) {
    let sweep = core.clone();
    let handle = core.runtime.handle().clone();
    handle.spawn(async move {
        tokio::time::sleep(delay).await;
        if sweep.radar_stop.load(Ordering::Relaxed) {
            return;
        }
        let summary = check_all(&sweep).await;
        tracing::info!(
            checked = summary["checked"].as_u64().unwrap_or(0),
            hits = summary["hits"].as_array().map_or(0, |v| v.len()),
            errors = summary["errors"].as_array().map_or(0, |v| v.len()),
            "radar startup sweep done"
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_artifact::spec::{AssetRule, Layout, ProcessRule, Quirks, Source, UpdateRule};

    fn spec(source: Source, radar: RadarPolicy, strip: &[&str]) -> Spec {
        Spec {
            id: "radar-test",
            name_cn: "r",
            source,
            asset: AssetRule::PortableZip {
                pattern: "x".into(),
            },
            layout: Layout {
                tree_prefix: String::new(),
                anchor: "a.exe".into(),
                fallback: None,
                // Layout.required 新增(piik 多必含件自检)后测试夹具走默认:雷达测试
                // 不关心落位判据,空清单 = 只认 anchor。
                ..Default::default()
            },
            process: ProcessRule {
                exe: "a.exe".into(),
                ..Default::default()
            },
            update: UpdateRule {
                radar,
                strip_suffixes: strip.iter().map(|s| s.to_string()).collect(),
            },
            quirks: Quirks::default(),
            // Spec 能力声明字段扩充(bg-artifact/src/spec.rs)后,测试夹具走默认值,
            // 不再逐字段字面量——雷达测试只关心 source/asset/layout/process/update/quirks。
            ..Default::default()
        }
    }

    fn github() -> Source {
        Source::Github {
            owner: "o".into(),
            name: "n".into(),
        }
    }

    fn rel(version: &str, pre: bool) -> Release {
        Release {
            version: version.into(),
            pre_release: pre,
            published_at: None,
            assets: vec![],
            notes: None,
            // tag 与雷达判定无关(雷达只比 version);缺省 = 未知原值
            ..Default::default()
        }
    }

    #[test]
    fn versionless_source_is_skipped_not_failed() {
        let spec = spec(Source::None, RadarPolicy::StableOnly, &[]);
        assert_eq!(
            pick_update(&spec, Some("1.0.0"), &[rel("9.0.0", false)]),
            None
        );
    }

    /// 退订位与 `Source::None` **正交**:有版本列表,但不进"可用更新"。
    /// 出处 piik `module.go:6-13`(产品裁决,原文要求后人勿补 CheckUpdate 接线)、
    /// frpc 的未接线现状(service.go:99 有列表、全仓无 CheckUpdate 实现)。
    #[test]
    fn optout_spec_keeps_list_but_stays_out_of_radar() {
        let opted = Spec {
            radar_opt_out: true,
            ..spec(github(), RadarPolicy::StableOnly, &[])
        };
        assert!(
            opted.has_version_list(),
            "退订绝不等于无版本面:版本表必须照列(piik 的远程表就是给手动钉版用的)"
        );
        assert!(!opted.radar_eligible());
        // 同一条"比已装更新"的 release:退订档不亮,订阅档亮 —— 差别只在这一位
        let releases = [rel("9.0.0", false)];
        assert_eq!(pick_update(&opted, Some("1.0.0"), &releases), None);
        let subscribed = Spec {
            radar_opt_out: false,
            ..opted.clone()
        };
        assert_eq!(
            pick_update(&subscribed, Some("1.0.0"), &releases),
            Some(Hit {
                from: "1.0.0".into(),
                to: "9.0.0".into(),
                pre: false
            })
        );
    }

    #[test]
    fn stable_only_policy_ignores_prerelease_even_when_newer() {
        let spec = spec(github(), RadarPolicy::StableOnly, &[]);
        assert_eq!(
            pick_update(
                &spec,
                Some("1.0.0"),
                &[rel("2.0.0", true), rel("1.5.0", false)]
            ),
            Some(Hit {
                from: "1.0.0".into(),
                to: "1.5.0".into(),
                pre: false
            })
        );
        // 只有预发布时:stable-only 什么都不点亮
        assert_eq!(
            pick_update(&spec, Some("1.0.0"), &[rel("2.0.0", true)]),
            None
        );
    }

    #[test]
    fn plus_pre_policy_lights_prerelease_and_picks_highest() {
        let spec = spec(github(), RadarPolicy::StablePlusPre, &[]);
        assert_eq!(
            pick_update(
                &spec,
                Some("1.0.0"),
                &[
                    rel("2.0.0", true),
                    rel("3.0.0-rc1", true),
                    rel("1.0.0", false)
                ]
            ),
            Some(Hit {
                from: "1.0.0".into(),
                to: "3.0.0-rc1".into(),
                pre: true
            })
        );
    }

    #[test]
    fn nothing_installed_and_equal_versions_never_light() {
        let spec = spec(github(), RadarPolicy::StableOnly, &[]);
        assert_eq!(pick_update(&spec, None, &[rel("2.0.0", false)]), None);
        assert_eq!(
            pick_update(&spec, Some("2.0.0"), &[rel("2.0.0", false)]),
            None
        );
        assert_eq!(
            pick_update(&spec, Some("2.0.0"), &[rel("1.0.0", false)]),
            None
        );
        assert_eq!(pick_update(&spec, Some("2.0.0"), &[]), None);
    }

    #[test]
    fn noise_is_stripped_and_unparsable_versions_skipped() {
        let spec = spec(github(), RadarPolicy::StableOnly, &["-win64"]);
        // 已装带噪声后缀,远端不带:相等则不点亮
        assert_eq!(
            pick_update(&spec, Some("1.2.3-win64"), &[rel("1.2.3", false)]),
            None
        );
        // 远端带噪声:剔除后比较,报原文版本
        assert_eq!(
            pick_update(&spec, Some("1.2.3"), &[rel("1.2.4-win64", false)]),
            Some(Hit {
                from: "1.2.3".into(),
                to: "1.2.4-win64".into(),
                pre: false
            })
        );
        // 脏版本串不参与,同批干净版本照常点亮
        assert_eq!(
            pick_update(
                &spec,
                Some("1.0.0"),
                &[rel("garbage", false), rel("1.1.0", false)]
            ),
            Some(Hit {
                from: "1.0.0".into(),
                to: "1.1.0".into(),
                pre: false
            })
        );
    }
}
