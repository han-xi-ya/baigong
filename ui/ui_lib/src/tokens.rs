//! theme.slint ↔ ThemeMode 的持久化桥(ARCHITECTURE §1 tokens.rs)。

use slint::ComponentHandle;

use crate::{AppWindow, Theme};

/// 深浅色档位(与 bg_rpc::ThemeMode 同构;ui 零核心依赖,装配根负责映射)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTheme {
    Light,
    Dark,
}

/// 系统跟随探测:注册表 Themes 键(bg-win32 registry::get_string,波 1 接线)。
pub fn apply(win: &AppWindow, theme: UiTheme) {
    win.global::<Theme>()
        .set_is_dark(matches!(theme, UiTheme::Dark));
}
