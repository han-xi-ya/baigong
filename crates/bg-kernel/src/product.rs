//! 产品身份常量:改名/改数据根只动这里(坑 #0 教训的结构化)。

/// 产品身份单源。更名(百工)涉及的可变面全部收在此:
/// exe 名、AppUserModelID、数据根目录名、旧根检测名。
#[derive(Debug, Clone, Copy)]
pub struct Product {
    pub name_cn: &'static str,
    pub name_en: &'static str,
    pub exe: &'static str,
    pub app_id: &'static str,
    /// 新数据根目录名(`baigongdata`)
    pub data_dir: &'static str,
    /// 首启迁移向导要探测的旧根目录名(`hanxi`)
    pub legacy_data_dir: &'static str,
}
