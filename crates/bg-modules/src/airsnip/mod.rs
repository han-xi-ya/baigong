//! airsnip —— 截图工具(首个真集成)。
//! 方言:上游无 CLI/无管道,命令走隐藏消息窗 WM_COMMAND(40001 截图/40002 贴图/
//! 40003 设置);送达判据一律复探类名窗(overlay/settings/pin),不信 PostMessage 返回值。
//! 退出 = 对消息窗投 WM_CLOSE(逐字等价上游托盘「退出」),Guard::stop 的优雅通道。
//! 事实源:hanxi internal/modules/airsnip(commands_windows.go,2026-12-03 真机复核)。

pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// 上游托盘菜单命令 ID(src/app/mod.rs IDM_*;IDM_EXIT=40004 不定义——WM_CLOSE 承担)。
pub const CMD_SHOT: u32 = 40001;
pub const CMD_PIN: u32 = 40002;
pub const CMD_SETTINGS: u32 = 40003;

/// 外部判据类名(commands_windows.go WindowClass*)。
pub const CLASS_OVERLAY: &str = "airsnip.overlay";
pub const CLASS_PIN: &str = "airsnip.pin";
pub const CLASS_SETTINGS: &str = "airsnip.settings";

#[derive(Default)]
pub struct AirSnip {
    // 引擎接线后 Guard 由 bg-app 装配根持有;方言只给命令面/判据表
    _priv: (),
}

#[async_trait]
impl Module for AirSnip {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        match method {
            "commands.table" => Ok(json!({
                "ids": {"shot": CMD_SHOT, "pin": CMD_PIN, "settings": CMD_SETTINGS},
                "proof_classes": {"shot": CLASS_OVERLAY, "pin": CLASS_PIN, "settings": CLASS_SETTINGS},
            })),
            // Guard 注入在 bg-app 接线(引擎未就位前给边界回执,不假成功)
            "shot" | "pin" | "settings" => {
                let _ = args;
                Ok(json!({ "ok": false, "reason": "Guard 引擎接线待 bg-app(波0-3)" }))
            }
            other => Err(format!("unknown airsnip dialect method: {other}").into()),
        }
    }
}

/// Spec 公开访问器(装配根/测试:Tree::open 需要 &'static Spec)。
pub fn spec() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):落位根 → 带消息窗类的守卫。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

crate::register_module!(spec::ENTRY, AirSnip);
