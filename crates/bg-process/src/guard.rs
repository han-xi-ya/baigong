//! 单个受管实例的守卫:起、探、唤、停。
//! 外部实例分档(hanxi external 概念)保留:检测到用户自己开的进程 → 只唤不杀。

use std::path::PathBuf;

use bg_artifact::spec::ProcessRule;

use crate::status::InstanceState;
use crate::Result;

/// 一个进程守卫(每托管模块一个;frpc 多实例则按项目分)。
pub struct Guard {
    pub key: String,
    pub exe: PathBuf,
    pub rule: ProcessRule,
    state: InstanceState,
}

impl Guard {
    /// 从落位版本根 + 规则构造。
    pub fn new(_key: String, _install_dir: PathBuf, _rule: ProcessRule) -> Self {
        todo!("波0")
    }

    pub fn state(&self) -> &InstanceState {
        &self.state
    }

    /// 启动:CREATE_SUSPENDED → assign Job → resume。已在跑则幂等返回。
    pub async fn start(&mut self) -> Result<u32> {
        todo!("波0:bg-win32::process::spawn + jobobject::assign")
    }

    /// 优雅停止优先(信使 quit / WM_CLOSE 超时后 Terminate)。
    pub async fn stop(&mut self) -> Result<()> {
        todo!("波0")
    }

    /// 探活:pid 存活 + mutex/窗口探测兜底;external 分档判定。
    pub async fn probe(&mut self) -> Result<InstanceState> {
        todo!("波0")
    }

    /// 唤窗:window_class 主路径,标题模糊次路径,都失败则起新实例。
    pub async fn activate(&mut self) -> Result<bool> {
        todo!("波0:bg-win32::window")
    }

    /// 退出编排调用:KILL_ON_JOB_CLOSE 关闭句柄即全树终结(S4 判据:孤儿=0)。
    pub fn kill_tree(&mut self) -> Result<()> {
        todo!("波0")
    }
}
