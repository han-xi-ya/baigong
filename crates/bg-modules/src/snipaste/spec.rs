//! 托管标准样例:一份 const Spec + 一个空 impl + 注册。方言为零,即引擎红利证明。

use async_trait::async_trait;
use bg_artifact::spec::{
    AssetRule, Layout, ProcessRule, Quirks, RadarPolicy, Source, Spec, UpdateRule,
};

use crate::registry::CatalogEntry;
use crate::trait_::{Module, ModuleKind};

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "snipaste",
    name_cn: "Snipaste 截图",
    source: Source::Site {
        feed_url: "https://www.snipaste.com/download.html".into(),
        manifest_url: Some("https://dl.snipaste.com/sha-1.txt".into()),
    },
    asset: AssetRule::PortableZip {
        pattern: "snipaste*x64*.zip".into(),
    },
    layout: Layout {
        tree_prefix: "Snipaste".into(),
        anchor: "Snipaste.exe".into(),
        fallback: None,
    },
    process: ProcessRule {
        exe: "Snipaste.exe".into(),
        args: vec![],
        window_class: None,
        window_title_like: Some("Snipaste".into()),
        mutex: None,
        messenger: None,
        data_relocate: None,
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec![],
    },
    quirks: Quirks::SINGLE_INSTANCE_GLOBAL,
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "snipaste",
    name_cn: "Snipaste 截图",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["snipaste", "jieitu", "截图"],
    hidden: false,
    category: "desktop",
};

#[derive(Default)]
pub struct Snipaste;

#[async_trait]
impl Module for Snipaste {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&SPEC)
    }
}

crate::register_module!(ENTRY, Snipaste);
