//! Module trait:托管模块有默认实现(引擎代跑),方言只覆写钩子。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    /// 35 托管:走 bg-artifact/bg-process 引擎
    Hosted,
    /// 自建:clipboard/memo/frpc…逻辑全在方言
    Native,
    /// 服务型骨架:piik/douzy(端口试绑/钉版本)
    Service,
}

/// 雷达契约不变(ARCHITECTURE §2:ghost 状态坑 #93 进引擎默认行为)。
#[derive(Debug, Clone, Default)]
pub struct UpdateInfo {
    pub installed: Option<String>,
    pub latest: String,
    pub is_pre: bool,
    pub notes: Option<String>,
}

#[async_trait]
pub trait Module: Send + Sync {
    fn kind(&self) -> ModuleKind;

    /// 托管/服务型必须挂 Spec;自建返回 None(无版本面)。
    fn spec(&self) -> Option<&'static Spec> {
        None
    }

    /// 统一更新雷达的入口(纪律 3:每模块必须暴露)。
    /// Hosted 默认实现 = fetch::releases + versioncmp;方言可覆写。
    async fn update_check(
        &self,
    ) -> Result<Option<UpdateInfo>, Box<dyn std::error::Error + Send + Sync>> {
        Ok(None)
    }

    /// 方言 RPC:Command::Module 路由到这里。托管模块默认拒绝(全走 Hosted)。
    async fn rpc(
        &self,
        _method: &str,
        _args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Err("module has no dialect rpc".into())
    }

    /// 首启/退出编排钩子(KeepAlive 对应物的模块侧;默认无操作)。
    fn on_session_start(&self) {}
    fn on_session_stop(&self) {}
}
