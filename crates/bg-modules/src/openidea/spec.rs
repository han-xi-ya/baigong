//! openidea:GitHub 单仓库,stable 与 nightly 同仓(nightly = prerelease 标签
//! `v0.1.57-nightly.20261202.2` 形态)。仓库身份 2026-12-03 实证:
//! `api.github.com/repos/l0ng-ai/openidea` → HTTP 200;
//! 曾写的 `openidea-ide/openidea(-nightly)` 双双 404,已纠正。
//! 通道口径照 hanxi `version/remote.go:233-238`:下载列表 stable 与 nightly 同列,
//! **更新雷达只认 stable**,nightly 不普遍点亮(D11)。

use async_trait::async_trait;
use bg_artifact::spec::{
    AssetRule, Layout, Messenger, ProcessRule, Quirks, RadarPolicy, Source, Spec, UpdateRule,
};

use crate::registry::CatalogEntry;
use crate::trait_::{Module, ModuleKind};

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "openidea",
    name_cn: "OpenIDEA",
    source: Source::Github {
        owner: "l0ng-ai".into(),
        name: "openidea".into(),
    },
    asset: AssetRule::PortableZip {
        pattern: "openidea*windows*x64*.zip".into(),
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
