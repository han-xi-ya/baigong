//! bg-kernel —— 产品身份 / 数据根 / jsonstore / 日志。
//! 依赖方向:只允许 bg-win32(ARCHITECTURE §1)。

pub mod capswitch;
pub mod dataroot;
pub mod dirstats;
pub mod error;
pub mod jsonstore;
pub mod logging;
pub mod metrics;
pub mod preflight;
pub mod product;

pub use error::{Error, Result};
pub use product::Product;

/// 百工自身版本**单源**(C14)。
///
/// 真值只有一个住处:`Cargo.toml` 的 `[workspace.package] version` —— 本常量是它的
/// 编译期投影(`CARGO_PKG_VERSION`),不是第二份数字。三个消费面一律从这里或从同一个
/// `CARGO_PKG_VERSION` 取,不许再抄字面量:
/// 1. 界面版本面(设置页"百工是什么版",经 `bg_app::selfupdate::self_version_json`);
/// 2. 自检新版比较(`bg_app::selfupdate::check`,远端 Release 与它比判新);
/// 3. 发布 exe 的 VERSION_INFO(`crates/bg-app/build.rs` 用同一个 `CARGO_PKG_VERSION` 生成)。
///
/// 外加 HTTP UA(`crates/bg-artifact/src/fetch.rs` 的 `concat!("baigong/", env!(...))`)。
///
/// 漂移守门人:`crates/bg-app/tests/self_version.rs`(离线比对本常量、UA 同源与生成的
/// .rc/.res 三处,任一不一致即红)。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 当前产品身份单源(ADR-0005:百工品牌与数据根)。
pub const PRODUCT: Product = Product {
    name_cn: "百工",
    name_en: "Baigong",
    exe: "baigong.exe",
    app_id: "io.baigong.desktop",
    data_dir: "baigongdata",
    legacy_data_dir: "hanxi",
};
