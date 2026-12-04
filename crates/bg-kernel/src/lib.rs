//! bg-kernel —— 产品身份 / 数据根 / jsonstore / 日志。
//! 依赖方向:只允许 bg-win32(ARCHITECTURE §1)。

pub mod dataroot;
pub mod dirstats;
pub mod error;
pub mod jsonstore;
pub mod logging;
pub mod metrics;
pub mod product;

pub use error::{Error, Result};
pub use product::Product;

/// 当前产品身份单源(ADR-0005:百工品牌与数据根)。
pub const PRODUCT: Product = Product {
    name_cn: "百工",
    name_en: "Baigong",
    exe: "baigong.exe",
    app_id: "io.baigong.desktop",
    data_dir: "baigongdata",
    legacy_data_dir: "hanxi",
};
