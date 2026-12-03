//! 应用级设置持久化(state/app.json)。
//!
//! 语义对齐 hanxi(2026-12-03 实测其源码):
//! - 主题三态单字段 `light|dark|system`;读侧非法值/缺键一律回退出厂值
//!   (hanxi `settings_persist.go:90-100` 的"非法→light"同构,百工出厂 = system)。
//! - 落盘失败不回滚内存态:切换先应用 UI(即时),持久化失败只告警
//!   (hanxi `useTheme.ts:172-179` 乐观更新)。
//! - 缺键回落靠"反序列化进出厂默认副本"实现(serde(default)),零迁移代码。

use std::path::{Path, PathBuf};

use bg_rpc::ThemeMode;
use serde::{Deserialize, Serialize};

/// 出厂默认:跟随系统。
fn default_theme() -> ThemeMode {
    ThemeMode::System
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
        }
    }
}

pub fn path(state_root: &Path) -> PathBuf {
    state_root.join("app.json")
}

/// 读档:文件缺失或坏档 → 出厂默认(不致命,只留痕)。
pub fn load(state_root: &Path) -> AppSettings {
    match bg_kernel::jsonstore::load_json::<AppSettings>(&path(state_root)) {
        Ok(s) => s,
        Err(e) => {
            tracing::debug!(%e, "app.json 不可读 —— 用出厂默认");
            AppSettings::default()
        }
    }
}

pub fn save(state_root: &Path, settings: &AppSettings) -> bg_kernel::Result<()> {
    bg_kernel::jsonstore::save_json(&path(state_root), settings)
}

/// 档位 → 是否深色。`System` 查注册表;查不到降级浅色(hanxi 同口径)。
pub fn is_dark(mode: ThemeMode) -> bool {
    match mode {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => bg_win32::registry::system_uses_light_theme()
            .inspect_err(|e| tracing::warn!(%e, "系统主题探测失败 —— 降级浅色"))
            .ok()
            .flatten()
            .map(|uses_light| !uses_light)
            .unwrap_or(false),
    }
}

/// UI/线上字符串 → 档位(未知值回退出厂,不给错话:与 hanxi 读侧一致)。
pub fn parse_mode(raw: &str) -> ThemeMode {
    match raw {
        "light" => ThemeMode::Light,
        "dark" => ThemeMode::Dark,
        _ => ThemeMode::System,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_corrupt_files_fall_back_to_factory() {
        let dir = std::env::temp_dir().join(format!("bgsettings_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load(&dir), AppSettings::default());

        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(path(&dir), "{ not json").unwrap();
        assert_eq!(load(&dir), AppSettings::default());

        save(
            &dir,
            &AppSettings {
                theme: ThemeMode::Dark,
            },
        )
        .unwrap();
        assert_eq!(load(&dir).theme, ThemeMode::Dark);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_mode_strings_degrade_instead_of_erroring() {
        assert_eq!(parse_mode("light"), ThemeMode::Light);
        assert_eq!(parse_mode("dark"), ThemeMode::Dark);
        assert_eq!(parse_mode("nope"), ThemeMode::System);
        assert_eq!(parse_mode(""), ThemeMode::System);
    }
}
