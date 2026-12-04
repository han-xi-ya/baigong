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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    /// **「以后这个模块不再问」的名单**(存 `module id`,不是全局开关)。
    ///
    /// 判据与档位见 `docs/refactor/TASKS-TERMINATE.md` §2:强杀确认框默认必问,勾了这条的
    /// 模块下次直接执行但回执完整。**刻意按模块分记**:全局"所有模块都不问"本轮不做
    /// (误判一次就不可逆地关掉一个有未保存工作的程序,机主要另行点头才做)。
    /// 恢复默认 = 清空这份名单,入口在设置页那一组(见 `terminate_reset`)。
    pub terminate_no_ask: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            terminate_no_ask: Vec::new(),
        }
    }
}

/// 改「不再问」名单并落盘:**读最新档 → 改一位 → 整体写回**。
///
/// 为什么不是调用方自己 `load()` 改完 `save()`:主题落盘那条路也是整字段覆写
/// (`bootstrap::dispatch` 的 `Command::SetTheme`),两处各拼一份"我以为的当前设置"
/// 就会互相抹掉对方的键(档案 #2:同一事实两处表达)。收成一个函数后,
/// 任何一侧写盘都先读到另一侧已落的值。
///
/// `module = None` = 清空整份名单(回到默认);`Some(id)` + `on` = 记 / 取消记。
/// 幂等:重复记同一个 id 不产生第二份。
pub fn set_terminate_no_ask(
    state_root: &Path,
    module: Option<&str>,
    on: bool,
) -> bg_kernel::Result<()> {
    let mut settings = load(state_root);
    let list = &mut settings.terminate_no_ask;
    match module {
        None => list.clear(),
        Some(id) => {
            let at = list.iter().position(|m| m == id);
            match (on, at) {
                (true, None) => list.push(id.to_string()),
                (false, Some(i)) => {
                    list.remove(i);
                }
                // 记过了还要记 / 没记要取消:状态已经是想要的,不重复写脏盘
                _ => return Ok(()),
            }
        }
    }
    save(state_root, &settings)
}

/// 该模块是否已勾过「不再问」(**读侧唯一入口**,UI 与装配根共用)。
pub fn terminate_no_ask(state_root: &Path, module: &str) -> bool {
    load(state_root)
        .terminate_no_ask
        .iter()
        .any(|m| m == module)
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
                ..AppSettings::default()
            },
        )
        .unwrap();
        assert_eq!(load(&dir).theme, ThemeMode::Dark);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **「不再问」存读往返**(TASKS-TERMINATE §2 的持久化面):按 module id 记、
    /// 重启(= 再 load 一次)仍生效、清空回到默认;并且**与主题互不抹掉** ——
    /// `Command::SetTheme` 那条路以前是整字段覆写,名单会被一次改主题清空(档案 #2)。
    #[test]
    fn terminate_no_ask_roundtrips_and_survives_theme_write() {
        let dir = std::env::temp_dir().join(format!("bgnoask_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // 出厂默认 = 空名单(默认必问)
        assert_eq!(load(&dir).terminate_no_ask, Vec::<String>::new());
        assert!(!terminate_no_ask(&dir, "airsnip"));

        set_terminate_no_ask(&dir, Some("airsnip"), true).unwrap();
        assert!(terminate_no_ask(&dir, "airsnip"), "写进去就要读得回来");
        assert!(!terminate_no_ask(&dir, "frpc"), "只记点名的那个模块");
        // 幂等:重复记不产生第二份
        set_terminate_no_ask(&dir, Some("airsnip"), true).unwrap();
        assert_eq!(load(&dir).terminate_no_ask.len(), 1);

        // 另一条通道写盘(主题整字段覆写)不许抹掉名单
        save(
            &dir,
            &AppSettings {
                theme: ThemeMode::Dark,
                ..load(&dir)
            },
        )
        .unwrap();
        assert!(
            terminate_no_ask(&dir, "airsnip"),
            "改主题不能顺手清掉「不再问」"
        );
        assert_eq!(load(&dir).theme, ThemeMode::Dark);

        // 取消单条 / 清空整份(设置页「恢复询问」那一颗)
        set_terminate_no_ask(&dir, Some("frpc"), true).unwrap();
        set_terminate_no_ask(&dir, Some("airsnip"), false).unwrap();
        assert_eq!(load(&dir).terminate_no_ask, vec!["frpc".to_string()]);
        set_terminate_no_ask(&dir, None, false).unwrap();
        assert_eq!(load(&dir).terminate_no_ask, Vec::<String>::new());
        assert_eq!(load(&dir).theme, ThemeMode::Dark, "清空名单也不该动别的键");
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
