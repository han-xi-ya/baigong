//! airsnip 的 Spec:GitHub bd-dxg/airsnip,三资产 Release 只认 -win-x64.zip,
//! 落位锚点 airsnip.exe,命令信使 = 隐藏消息窗 WM_COMMAND。requireAdministrator
//! 清单(hanxi 实证 740)→ ELEVATE 怪癖位;External 分档(用户常自启,只唤不杀)。

use bg_artifact::spec::{
    AssetRule, Layout, Messenger, ProcessRule, Quirks, RadarPolicy, Source, Spec, UpdateRule,
};

use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "airsnip",
    name_cn: "AirSnip 截图",
    source: Source::Github {
        owner: "bd-dxg".into(),
        name: "airsnip".into(),
    },
    // 同 Release 并挂 zip/裸exe/latest.json:后缀闸只认 zip(裸 exe 会把"待解压包"当产物)
    asset: AssetRule::PortableZip {
        pattern: "(?i)^airsnip-.*-win-x64[.]zip$".into(),
    },
    layout: Layout {
        // 真包(0.14.0)平铺无目录包装;改名史 jietu-→airsnip-(ADR 0014)靠兜底后缀召回
        tree_prefix: String::new(),
        anchor: "airsnip.exe".into(),
        fallback: None,
    },
    process: ProcessRule {
        exe: "airsnip.exe".into(),
        args: vec![],
        // 常驻隐藏消息窗(标题 "AirSnip",dwStyle=0 不可见)= 命令投递唯一目标类名
        window_class: Some("airsnip.hidden".into()),
        window_title_like: None,
        // 单实例靠进程名快照;OpenMutex 放行与否无实证(hanxi 弃用,同口径)
        mutex: None,
        messenger: Some(Messenger::WinCommand),
        data_relocate: None,
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec![],
    },
    // requireAdministrator → 未提权父拉起直得 740(Guard::start 特判话术)
    // SINGLE_INSTANCE_GLOBAL:实测第二实例(含改名副本)≤500ms 向第一实例交接后自灭
    // ——任何 airsnip 动作都要经"当前在场那个",不管它是谁起的
    quirks: Quirks::ELEVATE
        .union(Quirks::EXTERNAL_INSTANCES)
        .union(Quirks::SINGLE_INSTANCE_GLOBAL),
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "airsnip",
    name_cn: "AirSnip 截图",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["airsnip", "jietu", "截图", "jieping"],
    hidden: false,
    category: "desktop",
};
