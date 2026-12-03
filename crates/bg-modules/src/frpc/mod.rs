//! frpc —— 混合形态:版本面走引擎(spec.rs),项目/实例/配置生成是方言(rpc 路由)。
//! 方言预算 ≤300 行;超出部分的"配置生成"独立进本目录子模块(仍计预算,xtask 只看 mod.rs——
//! 若方言长大,先拆子文件再拆 spec 能吃掉的差异,最后才谈破例)。

pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// frpc:版本面走引擎,项目/实例/配置生成走本方言。
#[derive(Default)]
pub struct Frpc;

#[async_trait]
impl Module for Frpc {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言面骨架:方法名进枚举化字符串,实现随波 1 接线。
    async fn rpc(
        &self,
        method: &str,
        _args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        match method {
            "projects.list" => Ok(json!({ "projects": [], "wired": false })),
            "instances.start" | "instances.stop" | "log.subscribe" => {
                Ok(json!({ "ok": false, "reason": "frpc 方言波 1 接线" }))
            }
            // 状态形状单源:bg-process::status(守卫接线前先给保守 unknown)
            "instances.status" => serde_json::to_value(bg_process::InstanceState::default())
                .map_err(|e| e.to_string().into()),
            other => Err(format!("unknown frpc dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, Frpc);
