//! frpc 的版本面:GitHub 通道 fatedier/frp;多实例 + 外部实例分档。

use bg_artifact::spec::{
    AssetRule, Layout, ProcessRule, Quirks, RadarPolicy, Source, Spec, UpdateRule,
};

use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "frpc",
    name_cn: "frp 联调",
    source: Source::Github {
        owner: "fatedier".into(),
        name: "frp".into(),
    },
    asset: AssetRule::PortableZip {
        pattern: "(?i)frp_.*windows_amd64.*[.]zip".into(),
    },
    layout: Layout {
        tree_prefix: "frp_".into(),
        anchor: "frpc.exe".into(),
        fallback: None,
    },
    process: ProcessRule {
        exe: "frpc.exe".into(),
        args: vec!["-c".into(), "frpc.toml".into()],
        window_class: None,
        window_title_like: None,
        mutex: None,
        messenger: None,
        data_relocate: None,
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec![],
    },
    // EXTERNAL_INSTANCES:frpc 常由用户自起,只唤不杀
    quirks: Quirks::EXTERNAL_INSTANCES,
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "frpc",
    name_cn: "frp 联调",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["frp", "frpc", "内网穿透"],
    hidden: false,
    category: "network",
};
