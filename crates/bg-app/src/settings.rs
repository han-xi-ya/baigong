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
    /// **侧栏折叠记忆**(N8/D30):记住上次展开的**组键**(network|system|desktop|
    /// efficiency|media|developer|other)。缺键 = 空表 = 全折叠 = 出厂态(serde(default))。
    /// 存 key 而不是下标:组序是呈现事实(注册新模块会插组),下标一漂记忆就指错组。
    pub nav_open_groups: Vec<String>,
    /// **长任务终态要不要另发一条系统通知**(B12 的开关)。出厂开:百工是常驻工具,
    /// 下载/安装/扫描常常几十秒,人不在窗口前就该知道结果;嫌吵可关,页内回执不受影响。
    /// 关掉只影响"喊一嗓子",**不改变任何事实表达**(通知从不参与判据)。
    pub notify_terminal: bool,
    /// **最近使用**(N4/P4,≤[`RECENT_MAX`] 条,存 module id,队首 = 最近)。
    /// 对照 hanxi `frontend/src/utils/navGrouping.ts:76-98` 的 `recentRoutes`(同样截 6 条)。
    /// 只存 id 不存路由页:hanxi 明确不落盘路由(D16),重启后"最近在用什么"仍在,
    /// 但界面一律回首页 —— 恢复页面会引入幽灵页对账成本。
    pub recent_modules: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            terminate_no_ask: Vec::new(),
            nav_open_groups: Vec::new(),
            notify_terminal: true,
            recent_modules: Vec::new(),
        }
    }
}

/// 最近使用上限(hanxi `navGrouping.ts:76-98` 同值 6)。
pub const RECENT_MAX: usize = 6;

/// 记一次"用过这个模块":**移到队首**,超过 [`RECENT_MAX`] 截尾,重复记同一 id 不产生第二份。
///
/// 判据形状照 [`set_terminate_no_ask`]:读最新档 → 改一位 → 整体写回,否则主题/折叠记忆
/// 与这份名单会互相抹键。等值不写脏盘:队首已经是它就直接返回 Ok 不落盘
/// (每次进模块页都调这里,写盘会变成"每点一下都 IO 一次")。
pub fn push_recent(state_root: &Path, id: &str) -> bg_kernel::Result<()> {
    let mut settings = load(state_root);
    if settings.recent_modules.first().map(|s| s.as_str()) == Some(id) {
        return Ok(());
    }
    settings.recent_modules.retain(|m| m != id);
    settings.recent_modules.insert(0, id.to_string());
    settings.recent_modules.truncate(RECENT_MAX);
    save(state_root, &settings)
}

/// 最近使用名单(队首 = 最近)。**读侧唯一入口**。
pub fn recent_modules(state_root: &Path) -> Vec<String> {
    load(state_root).recent_modules
}

/// 设「长任务完成时发系统通知」并落盘(整档读改写的同一口径,见 [`set_terminate_no_ask`])。
pub fn set_notify_terminal(state_root: &Path, on: bool) -> bg_kernel::Result<()> {
    let mut settings = load(state_root);
    if settings.notify_terminal == on {
        return Ok(()); // 等值不写脏盘
    }
    settings.notify_terminal = on;
    save(state_root, &settings)
}

/// 当前是否允许发通知(**读侧唯一入口**;泵与 balloon 都走这里)。
pub fn notify_terminal(state_root: &Path) -> bool {
    load(state_root).notify_terminal
}

/// 改「某组是否展开」并落盘:**读最新档 → 改一位 → 整体写回**
/// (与 [`set_terminate_no_ask`] 同一条理由:两处各拼"我以为的当前设置"就会互相抹键)。
/// 幂等:重复设成同一档不写脏盘。
pub fn set_nav_group_open(state_root: &Path, key: &str, on: bool) -> bg_kernel::Result<()> {
    let mut settings = load(state_root);
    let list = &mut settings.nav_open_groups;
    let at = list.iter().position(|g| g == key);
    match (on, at) {
        (true, None) => list.push(key.to_string()),
        (false, Some(i)) => {
            list.remove(i);
        }
        _ => return Ok(()),
    }
    save(state_root, &settings)
}

/// 某组当前是否展开(**读侧唯一入口**)。
pub fn nav_group_open(state_root: &Path, key: &str) -> bool {
    load(state_root).nav_open_groups.iter().any(|g| g == key)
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

// ── 能力授权区(D57a ⓪-b):屏上形状的唯一装配口 ──────────────────────────

/// 设置页「能力授权」的一行。**字段就是屏上那一行**,泵与组件都不再加解释。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapRow {
    /// 授权键;`None` = 只读档(没有键 ⇒ 整行不给钮)。
    pub key: Option<&'static str>,
    /// 这一档放行的是什么动作(词表单源 `capswitch::Capability::label_cn`)。
    pub label: &'static str,
    /// 档位档名(取自 `Decision` 的 Display 原文,**不折叠**:
    /// "没授权"、"授权文件不可采信"、"总闸关着"是三件不同的事,折叠就把故障说成默认)。
    pub state: String,
    /// 屏上那颗钮的文案;`None` = 这一行没有钮。
    pub action: Option<&'static str>,
    /// 当前是否放行(只读档恒 `true`,它的"放行"不是授权来的,`state` 那一列会说清)。
    pub on: bool,
}

/// 总闸那一行的屏上事实(`destructive.json` 的真相,只读显示 —— 机主裁定:面板只**显示**总闸)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterGateView {
    pub state: String,
    /// 0=正常可见 1=提醒 2=不可采信/关着(红档 ⇒ 屏上必须现形,不许静默)
    pub tone: i32,
}

/// 装配口的全部输出:十三行 + 总闸一位。
///
/// 顺序 = `Capability::ALL` 的声明序(只读 → 出网 → 改本机 → 杀伤),
/// **不按字母、不按 id 名单** ⇒ 新增一档必然出现在这一族里,漏不掉。
pub fn capability_rows(state_root: &Path) -> (Vec<CapRow>, MasterGateView) {
    let rows = bg_kernel::capswitch::Capability::ALL
        .iter()
        .map(|cap| {
            let decision = bg_kernel::capswitch::check(state_root, *cap);
            // **墓碑不出钮**(D63① 的同一族:屏上每一颗钮都必须有人消费):键与词表照旧下发,
            // 机主看得见"存量档里那行 wsl 还在",但那颗钮按下去改的是一个零消费点的键 ⇒ 不给。
            let key = if cap.is_tombstone() { None } else { cap.key() };
            // 钮只给"有键且能改"的那些;`GrantUntrusted` 那一档**仍然给钮** ——
            // 机主要能从坏档里走出来(重写一份合法的),但状态列必须先把坏档说清。
            let action = match key {
                Some(_) => Some(if decision.is_allowed() {
                    "撤权"
                } else {
                    "授权"
                }),
                None => None,
            };
            CapRow {
                key,
                label: cap.label_cn(),
                state: decision.to_string(),
                action,
                on: decision.is_allowed(),
            }
        })
        .collect();
    let master = match bg_kernel::capswitch::master_gate(state_root) {
        bg_kernel::capswitch::MasterGate::On => MasterGateView {
            state: "总闸:开(杀伤类动作还要各能力键齐开才放行)".to_string(),
            tone: 0,
        },
        bg_kernel::capswitch::MasterGate::Disabled => MasterGateView {
            state: "总闸:关(机主手动置 false —— 杀伤类动作一律不放行)".to_string(),
            tone: 2,
        },
        bg_kernel::capswitch::MasterGate::Absent => MasterGateView {
            state: "总闸:文件不存在 ⇒ 默认关(缺文件是合法态,不是坏档)".to_string(),
            tone: 1,
        },
        bg_kernel::capswitch::MasterGate::Untrusted(reason) => MasterGateView {
            state: format!("总闸:不可采信 —— {reason}"),
            tone: 2,
        },
    };
    (rows, master)
}

/// 切换一个能力键。**只接受有键的那些**(只读档没有键 ⇒ 拒,而不是"改了一个不存在的东西")。
pub fn toggle_capability(state_root: &Path, key: &str) -> Result<String, String> {
    let Some(cap) = bg_kernel::capswitch::Capability::from_key(key) else {
        return Err(format!(
            "“{key}” 不是能力键:十三档里没有这个键(只读档天生无键,不可切换)"
        ));
    };
    if cap.is_tombstone() {
        return Err(format!(
            "“{key}” 是已拆分的墓碑键:键位只为兼容存量授权档保留,今天零消费点 ——              切换它不会放行任何东西。WSL 启停请分别用 wsl_start / wsl_stop"
        ));
    }
    let on = !bg_kernel::capswitch::check(state_root, cap).is_allowed();
    bg_kernel::capswitch::set(state_root, cap, on).map_err(|e| e.to_string())?;
    // 回的是**回读后的档位**,不是"我刚点了什么":屏上必须跟着文件的真相
    Ok(bg_kernel::capswitch::check(state_root, cap).to_string())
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

#[cfg(test)]
mod n4_recent {
    use super::*;

    fn tmp_root(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bg_recent_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 钉三件事:队首是最近用的、重复记不产生第二份、超过上限截尾(不是截头)。
    #[test]
    fn recent_is_mru_capped_and_deduped() {
        let root = tmp_root("mru");
        for id in ["airsnip", "frpc", "openidea"] {
            push_recent(&root, id).unwrap();
        }
        assert_eq!(
            recent_modules(&root),
            vec!["openidea", "frpc", "airsnip"],
            "队首必须是最近一次"
        );
        // 再记一次最早那个:移到队首,名单长度不变
        push_recent(&root, "airsnip").unwrap();
        assert_eq!(recent_modules(&root), vec!["airsnip", "openidea", "frpc"]);
        // 上限截尾:第 7 个进来,最旧那个(此时是 frpc 之后的…)被丢
        for id in ["a", "b", "c", "d", "e"] {
            push_recent(&root, id).unwrap();
        }
        let list = recent_modules(&root);
        assert_eq!(list.len(), RECENT_MAX);
        assert_eq!(list[0], "e");
        assert!(
            !list.iter().any(|m| m == "frpc"),
            "超出的该从尾部丢: {list:?}"
        );
        // 等值不写盘:队首已是它 → 文件 mtime 不变
        let before = std::fs::metadata(root.join("app.json"))
            .unwrap()
            .modified()
            .unwrap();
        push_recent(&root, "e").unwrap();
        let after = std::fs::metadata(root.join("app.json"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(before, after, "队首已命中还写盘 = 每次点模块都 IO 一次");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 与主题/折叠记忆互不抹键(同一 app.json 三个写口)。
    #[test]
    fn recent_survives_other_writers() {
        let root = tmp_root("coexist");
        push_recent(&root, "airsnip").unwrap();
        set_nav_group_open(&root, "desktop", true).unwrap();
        let s = load(&root);
        assert_eq!(s.recent_modules, vec!["airsnip"], "改折叠名单抹了最近使用");
        assert_eq!(s.nav_open_groups, vec!["desktop"], "记最近使用抹了折叠名单");
        assert!(s.notify_terminal, "出厂档:长任务通知默认开");
        set_notify_terminal(&root, false).unwrap();
        let s = load(&root);
        assert!(!s.notify_terminal);
        assert_eq!(s.recent_modules, vec!["airsnip"], "改通知开关抹了最近使用");
        let _ = std::fs::remove_dir_all(&root);
    }
}
