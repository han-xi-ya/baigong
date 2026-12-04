//! flclash —— 方言层:只写 FlClash 特有的产品决策判据,通用三件套(版本列表/下载/
//! 校验/落位/启停)全部复用 bg-artifact + bg-process 引擎,零引擎改动。
//!
//! 三条不可妥协语义(出处均指 hanxi 实证):
//! 1. **唤窗走 PID 直唤,信使禁用** —— 上游单实例是文件锁、竞败方 exit(0) 零动作,
//!    "二次拉起=唤窗"在 flclash 上是无声响假按钮(hanxi instance/messenger.go:5-12,13-16;
//!    生产唤窗三分叉全走 EnumWindows 按 PID,service.go:395-448)。引擎侧
//!    `Guard::activate → bg_win32::window::focus_for_pid` 已逐字等价该判据
//!    (可见+标题非空 → IsIconic 则 SW_RESTORE → 置前;hanxi close_windows.go:33-43、
//!    winfocus_windows.go:79-120),spec 的 `messenger: None` + `window_class: None`
//!    即封死信使/类名两条歧路 —— 本方言不再重复实现,只对外注出判据表。
//! 2. **空闲退出恒禁止** —— 代理客户端承载用户在线状态,"没人点就退"=断网,
//!    `shouldIdleQuit` 恒 false 是产品决策不是遗漏(hanxi service.go:116-119;
//!    对照 docs/TROUBLESHOOTING.md:527 PaperTodo 同款决策)。该裁决已在 spec 侧有契约位
//!    (`Spec::idle_policy = IdlePolicy::Never`,bg-artifact/src/spec.rs 契约轮
//!    2026-12-04 落地,IdlePolicy 文档逐字引本模块为"恒不退"先例;阈值型模块用
//!    `After(secs)`,hanxi 实证 ccswitch/everything 3 分钟)——方言不再固化语义,
//!    rpc `idle.policy` 只投影 spec 字段;巡检消费点在后续 ServiceGuard 波
//!    (TASKS-PIIK §2 #13 族),接线前引擎行为本就是"不巡检",两端同向。
//! 3. **卸载只删版本目录,绝不清用户数据** —— 订阅配置/数据库全在
//!    %APPDATA%\com.follow\clash,托管版与用户自装共享同一份(hanxi service.go:33-42,
//!    300-303 RemoveVersion 只走 Tree.Remove;version/models.go:21)。引擎 Portable 通道
//!    的卸载语义本就"删 versions/flclash_<ver>/",本方言注出边界供 UI/装配根引用。

pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// WM_CLOSE 投递范围判据:按自有 PID 全窗投递且带 `wpid == pid` 归属判断
/// (hanxi close_windows.go:23-30;docs/TROUBLESHOOTING.md:1932 #127 认定的正确写法)。
/// **引擎已就位**:`bg_win32::window::graceful_close_by_pid`(window.rs:785,与
/// graceful_close_by_class 同族命名)+ `Guard::stop` 无类名档按投递结果把关宽限
/// (投出 ≥1 窗才等 grace、0 窗不白等直接强杀),逐字对应 hanxi flclash QuitHook 语义。
/// 档位单源:spec 侧 `ProcessRule.grace_ms = None` 声明"吃引擎默认 2s"
/// (bg_process::guard::GRACEFUL_QUIT_MS,其出处正是 flclash instance/instance.go:27-29),
/// 方言不再自带第二个常数;驻托盘设置场 WM_CLOSE 可能只藏窗(service.go:431,482-490),
/// 宽限耗尽后的 JobObject KILL_ON_JOB_CLOSE 兜底 + 宿主 Shutdown 接线(#10 教训)不变。
pub const QUIT_CHANNEL: &str = "wm_close_by_pid";

#[derive(Default)]
pub struct FlClash {
    // 引擎接线后 Guard 由 bg-app 装配根持有;方言只给判据表(同 airsnip 形态)
    _priv: (),
}

#[async_trait]
impl Module for FlClash {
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
        let _ = args;
        match method {
            // 唤窗判据表:装配根/UI 据此选通道。pid_direct = focus_for_pid 三件套;
            // 信使路径刻意不接入(messenger.go:13-16「二次拉起在 FlClash 上不是操作通道」)。
            "window.focus.policy" => Ok(json!({
                "mode": "pid_direct",
                "via": "EnumWindows(按PID, 可见+标题非空) -> IsIconic?SW_RESTORE -> 置前",
                "messenger": "forbidden",
                "external": "按外部 PID 列表直唤(guard.activate 的 find_external 分档已覆盖)",
                "proof": "hanxi instance/close_windows.go:33-43; winfocus_windows.go:79-120; service.go:395-448",
            })),
            // 单实例语义:文件锁、无互斥体、竞败方 exit(0) 不交接 —— 启动链必须
            // 先 external 甄别再 spawn,否则秒退被误判启动失败(引擎 Guard::start
            // 的 find_external 前置分档即是该判据的执行面,bg-process/guard.rs:59-63)。
            "single_instance.info" => Ok(json!({
                "kind": "file_lock",
                "lock_file": "%APPDATA%\\com.follow\\clash\\FlClash.lock",
                "mutex": null,
                "loser_behavior": "exit(0), 不唤窗不转发",
                "proof": "hanxi instance/messenger.go:5-12; version/models.go:21",
            })),
            // 空闲退出:投影 spec::SPEC.idle_policy(契约位,hanxi service.go:116-119 的
            // Never 裁决)。方言零固化:引擎 ServiceGuard 波接线巡检时必须读同一字段,
            // Never 档不进巡检循环;After(secs) 才谈阈值(idle_requires_window_closed 附加判据)。
            "idle.policy" => Ok(json!({
                "idle_policy": spec::SPEC.idle_policy,
                "idle_quit": match spec::SPEC.idle_policy {
                    bg_artifact::spec::IdlePolicy::Never => "forbidden",
                    bg_artifact::spec::IdlePolicy::After(_) => "threshold",
                },
                "requires_window_closed": spec::SPEC.idle_requires_window_closed,
                "reason": "代理客户端承载在线状态,idle=断网(产品决策)",
                "proof": "hanxi service.go:116-119(shouldIdleQuit 恒 false)",
            })),
            // 卸载边界:投影 spec 通道语义 —— residue=DirOnly 即「只删落位目录、
            // 数据目录不动」的契约表达(hanxi service.go:286-306,300-303:RemoveVersion
            // 只走 Tree.Remove;注册表/快捷方式/自启项本来就没写,无可清之物,报告 §4/§6)。
            "uninstall.policy" => Ok(json!({
                // residue 原样投影(Serialize);DirOnly 单列成人话 purge_scope,
                // 其它档位出现即说明 spec 被改动——照实吐出待复核,不硬凑文案
                "residue": spec::SPEC.install_channel.residue(),
                "purge_scope": match spec::SPEC.install_channel.residue() {
                    bg_artifact::spec::Residue::DirOnly => "version_dir_only".into(),
                    other => format!("{other:?}").to_lowercase(),
                },
                "channel_label": spec::SPEC.install_channel.label(),
                "keep_config_dir": true,
                "config_dir": spec::SPEC.config_dir,
                "proof": "hanxi service.go:286-306; manager.go:264-270",
            })),
            // 优雅退出参数:全部投影 spec/引擎单源(方言零自带常数;托盘驻留场
            // WM_CLOSE 可能只藏窗,hanxi instance.go:93-105)。
            "quit.params" => Ok(json!({
                // spec.grace_ms=None → 引擎默认档;有值即装配根 with_grace_ms 注入后的实际宽限
                "grace_ms": spec::SPEC.process.grace_ms,
                "engine_default_grace_ms": bg_process::guard::GRACEFUL_QUIT_MS,
                "quit_signal": spec::SPEC.process.quit_signal,
                "channel": QUIT_CHANNEL,
                "fallback": "JobObject KILL_ON_JOB_CLOSE(宿主退出路径须接线 Shutdown,教训见 hanxi TROUBLESHOOTING.md:456-462 #10)",
            })),
            other => Err(format!("unknown flclash dialect method: {other}").into()),
        }
    }
}

/// Spec 公开访问器(装配根/测试:Tree::open 需要 &'static Spec;同 airsnip::spec())。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):落位根 → 托管守卫(唤窗/探活/Job 兜底全走引擎通用面)。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

crate::register_module!(spec::ENTRY, FlClash);
