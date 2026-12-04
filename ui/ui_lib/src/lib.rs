//! ui_lib —— Slint 组件库(ARCHITECTURE §1:ui/ 三层)。
//! 本 Rust 侧只放 token 桥与测试钩子;.slint 才是真源。

slint::include_modules!();

pub mod tokens;

/// 品牌图标资产(PNG 字节,编译期内嵌)。
///
/// 与 Slint 侧 `@image-url("assets/logo.png")`(窗口图标)是**同一份文件**:
/// 资产路径单源在本 crate,装配根要像素时从这里取字节,不各自写相对路径
/// (两份路径迟早漂成两个图标)。
pub const LOGO_PNG: &[u8] = include_bytes!("../slint/assets/logo.png");
