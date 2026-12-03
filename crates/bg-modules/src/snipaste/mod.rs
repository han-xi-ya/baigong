//! snipaste —— 波 0 小白鼠:三件套全走引擎,本目录零方言(验证 Spec 覆盖度)。
//! 目录结构即纪律:spec.rs 必有;mod.rs 只在超限才写,≤300 行(xtask dialect)。

pub mod spec;

pub use spec::Snipaste;

/// Spec 公开访问器(装配根/测试:Tree::open 需要 &'static Spec)。
pub fn spec() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}
