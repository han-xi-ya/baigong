//! openidea:GitHub stable+nightly 双通道(2026-12-03 形态,D11 受益者)。

use async_trait::async_trait;
use bg_artifact::spec::{
    AssetRule, Channel, Layout, Messenger, ProcessRule, Quirks, RadarPolicy, Source, Spec,
    UpdateRule,
};

use crate::registry::CatalogEntry;
use crate::trait_::{Module, ModuleKind};

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "openidea",
    name_cn: "OpenIDEA",
    source: Source::Channels {
        channels: vec![
            Channel {
                name: "stable".into(),
                source: Source::Github {
                    owner: "openidea-ide".into(),
                    name: "openidea".into(),
                },
                radar: RadarPolicy::StableOnly,
            },
            Channel {
                name: "nightly".into(),
                source: Source::Github {
                    owner: "openidea-ide".into(),
                    name: "openidea-nightly".into(),
                },
                radar: RadarPolicy::StablePlusPre,
            },
        ],
    },
    asset: AssetRule::PortableZip {
        pattern: "(?i)openidea.*windows.*x64.*[.]zip".into(),
    },
    layout: Layout {
        tree_prefix: "openidea_".into(),
        anchor: "openidea.exe".into(),
        fallback: None,
    },
    process: ProcessRule {
        exe: "openidea.exe".into(),
        args: vec![],
        window_class: None,
        window_title_like: Some("OpenIDEA".into()),
        mutex: None,
        messenger: Some(Messenger::CopyData {
            message_base: 0x8000,
        }),
        data_relocate: None,
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec!["-windows-x64".into()],
    },
    quirks: Quirks::EXTERNAL_INSTANCES,
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "openidea",
    name_cn: "OpenIDEA",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["idea", "openidea", "编特"],
    hidden: false,
    category: "developer",
};

#[derive(Default)]
pub struct OpenIdea;

#[async_trait]
impl Module for OpenIdea {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&SPEC)
    }
}

crate::register_module!(ENTRY, OpenIdea);
