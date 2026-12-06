//! 列表层两道闸的**取值账**（`bg-modules` 侧；引擎侧的构造路径对照在 `bg-artifact/tests/list_gates.rs`）。
//!
//! ## 为什么这条测试归这个 crate，而不是引擎侧
//! 字段**存在性**由编译器管：`Spec` 顶层有 `tag_glob` / `require_official_digest`，
//! 构造点不填就编不过（2026-12-07 01:00 就红过一次：引擎加了字段、15 家构造点没补，
//! 整棵树停了 20 分钟）。但编译器**不管取值**：谁把某家的闸悄悄收紧（或该收紧的没记原因），
//! 编译照样绿。所以这里钉的是**值**，引擎侧钉的是**逻辑**，两边不重复也不互相顶掉。
//!
//! ## 判据方向（DECISIONS §6.3 的"翻向要按全表扫，不许按名单点名"）
//! 名单从 `Registry::from_inventory()` 派生，加一家自动进表；
//! 例外必须写进 `TIGHTENED` 并附**为什么**，否则这条测试红。
//!
//! ## 拒因与档位序的出处
//! `bg_artifact::fetch::GateVerdict`（下限 → 预发布 → 形状 → 摘要，一条只拿第一个拒因），
//! 表驱动在 `bg-artifact/tests/list_gates.rs`。

use bg_artifact::spec::Spec;
use bg_modules::Registry;

/// 已声明收紧的模块 → 收紧的是哪一枚 + 为什么（**当前为空**：在册各家全走默认档）。
/// 已新增第一行 = crossdesk(2026-12-07)。要再新增就往这里加一行,并在对应 `spec.rs` 里写清出处(crossdesk 建批时第一个用 `tag_glob`）。
const TIGHTENED: &[(&str, &str)] = &[
    (
        "bili23",
        "tag_glob + require_official_digest:hanxi `version/remote.go:49`/`:182-195` 的三段正则 +\
         「无摘要不入列表」两闸;百工侧 glob 近似 `v*.*.*`(19 条两段旧 tag 实测出局、2 条 `-rc`\
         靠 flag 出局,与 hanxi 集合今天一致),实测 22/22 过闸行带 digest ⇒ 摘要闸零代价。\
         **差额账**:13 条 v1.63~v1.70.4 的旧资产形制行引擎**列表层拦不住**(spec 头注拦路石 1),\
         判据 5 按现状钉死,补闸那天该判据变红逼销账",
    ),
    (
        "markeron",
        "require_official_digest:hanxi `version/manager.go:173-180` 本就「缺失一律拒装,不做无校验安装」,\
         且 2026-12-07 实测 83/83 条便携资产带 sha256(本机对 v2.41.0 下载件 sha256sum 逐字全等)\
         ⇒ 开闸今天零代价;tag_glob **必须留 None**——实测 151/151 条 tag 已是 ^vX.Y.Z$,\
         引擎 glob 说不出段数,填它只是假动作",
    ),
    (
        "recordly",
        "require_official_digest:hanxi 列表闸「无官方摘要不入列表」口径(recordly/version/remote.go:221-224),\
         且实测 49/49 枚同名 exe 全带 sha256(2026-12-07 API)⇒ 开闸今天零代价;\
         tag_glob **必须留 None**——填了会杀光 beta 通道,目录册「双通道版本管理」当场作废",
    ),
    (
        "heukms",
        "require_official_digest:hanxi 入列闸④「无官方摘要不入列表」的逐字对应\
         （一手在 `heukms/version/remote.go:194-196`：`findHostedAsset` 挑中资产后\
         `sha := TrimPrefix(ToLower(chosen.Digest), digestPrefix)`，`len(sha) != 64` 就 `continue` 出局）。\
         实测 55 条 release 只有 **10 条**带官方摘要（facts::MEASURED_DIGESTED_RELEASES、资产 20 枚 / \
         facts::MEASURED_DIGESTED_ASSETS）⇒ 开闸就是把其余 45 条挡在列表外，与 hanxi 同结果，不是百工自创门槛。\
         tag_glob **必须留 None**：引擎 glob 说不出「纯三段数字」，而上游坏形状行\
         （`24.4.1RP`/`24.4.1Beta`）**同时**也没有摘要 ⇒ 两本账今天重合，靠摘要闸出局；\
         填 glob 只是把拒因从「无摘要」改写成「形状不符」，机主看到的拒绝理由就与事实不符。"
    ),
    (
    "crossdesk",
    "tag_glob + require_official_digest:上游有一条挂 528 枚资产的滚动 `latest`(必须出局、拒因点名),\
     且实测 891/891 资产带官方摘要 ⇒ 开摘要闸今天零代价(D59 / MODULES §6.7 第 8、9 条)",
    ),
];

fn gates_of(spec: &Spec) -> (bool, bool) {
    (spec.tag_glob.is_some(), spec.require_official_digest)
}

#[test]
fn every_registered_spec_keeps_the_two_list_gates_at_default() {
    let reg = Registry::from_inventory();
    let mut checked = 0usize;
    for e in reg.catalog() {
        let Some(spec) = reg.get(e.id).and_then(|m| m.spec()) else {
            // 自建模块（B 路：sysinfo 等）天生不构造 Spec，本闸不适用 —— 但必须**数得出来**，
            // 否则"全表扫"会退化成"扫到几个算几个"。
            continue;
        };
        let (has_glob, needs_digest) = gates_of(spec);
        let listed = TIGHTENED.iter().any(|(id, _)| *id == e.id);
        if listed {
            // 登记在 TIGHTENED 里就必须真的收紧（另一条测试专门管这件事）
            assert!(
                has_glob || needs_digest,
                "{} 登记在 TIGHTENED 里却没填任何一枚闸",
                e.id
            );
        } else {
            assert_eq!(
                (has_glob, needs_digest),
                (false, false),
                "{} 的列表层闸偏离默认档却没登记原因（要在 TIGHTENED 里写清是哪一枚、为什么）：tag_glob={} require_official_digest={}",
                e.id,
                has_glob,
                needs_digest
            );
        }
        checked += 1;
    }
    // 防退化：一条都没扫到（比如全表都变成自建模块）就是这条闸失效，而不是通过。
    assert!(
        checked >= 15,
        "托管模块少于 15 家 ⇒ 这条全表扫退化成空转（在册名单变了要同步核对）：实得 {checked}"
    );
}

#[test]
fn tightened_list_is_the_only_place_a_gate_may_be_non_default() {
    let reg = Registry::from_inventory();
    for (id, what) in TIGHTENED {
        let spec = reg
            .get(id)
            .and_then(|m| m.spec())
            .unwrap_or_else(|| panic!("TIGHTENED 里的 {id} 必须仍在册（撤模块要同步撤这条）"));
        let (has_glob, needs_digest) = gates_of(spec);
        assert!(
            has_glob || needs_digest,
            "{id} 登记在 TIGHTENED({what}) 里，但两枚闸都是默认档 —— 要么真收紧，要么把登记撤掉"
        );
    }
}
