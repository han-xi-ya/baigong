//! bili23 —— 方言层:**纯托管 B 站下载器**的判据投影,零引擎改动。
//!
//! 通用面(版本列表/下载校验/解包落位/启停/Job)全走 bg-artifact + bg-process 引擎;
//! 本文件只做**判据表的对外投影** —— 每个 rpc 方法返回的都是 `facts.rs`/`spec.rs`
//! 的既有事实(逐条带 hanxi `文件:行` 或 2026-12-07 上游 API 实测出处),
//! 不写第二份判据(档案 #2)。
//!
//! **判据住在哪里(单源)**
//! - `facts.rs` —— 常量与实测表:目录册逐字、资产形制与版本段实测、列表闸三账、
//!   互斥体/信使/就绪与两相宽限、凭据面专节、可用性口径;
//! - `spec.rs` —— Spec 全声明面 + CatalogEntry,含两条**如实形态差**(头注拦路石):
//!   ① 列表层无「资产形制」闸(13 条 v1.6x 旧形制行入表、下载恒回「无匹配资产」);
//!   ② 停机面无「绝不强杀」档(通用退出 = WM_CLOSE + 3s + Job 兜底,与 hanxi
//!   Quit 三态不兜底相反);
//! - 本文件 —— Module 契约与 rpc 投影,**不写判据**;
//! - `tests/bili23_spec.rs` —— 离线判据(零网络零进程,上游读数吃 facts 冻结表)。
//!
//! **凭据纪律(机主已裁「密码/token 允许明文存」,但明文存 ≠ 回显)**:
//! 登录凭据由**上游**收编(`SESSDATA` 等四枚 SecretConfigItem,Windows 侧 DPAPI
//! 加密落盘,upstream config.py:311-314/475-481);百工侧零凭据读写点、零凭据动词、
//! 零 env 注入 —— 载荷/日志/回执三处扫描的判据在 tests,单源账在
//! `facts.rs` 凭据面一节与下面的 `credentials.boundary` 投影。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// bili23:便携 zip 解包落位 + JobObject 托管启停 + QLocalServer 信使唤窗,
/// 声明面在 spec.rs。
#[derive(Default)]
pub struct Bili23;

/// Spec 公开访问器(装配根/UI/测试单源,同 piik/recordly 形态)。
/// 注册行(`pub mod bili23;`)未落地前集成测试引不到本函数,
/// `tests/bili23_spec.rs` 用 `#[path]` 直编(同 piik/recordly 先例)。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):本家 args 无占位符、env 零增量,通用 `Guard::new`
/// 即可起(monitor 服务型的 `with_port_base`/`with_data_dir` 两枚 setter 本家用不到)。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

#[async_trait]
impl Module for Bili23 {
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
            // 可用性口径投影(机主原话的对外记账位):下载能力归上游与 B 站风控。
            "availability.policy" => Ok(json!({
                "disclaimer": facts::AVAILABILITY_DISCLAIMER,
                "why": "解析与下载全部在 Bili23 自有窗口内完成,百工只做装对版本/起停受控/状态如实(hanxi module.go:8-10、service.go:37-38)",
                "promise_policy": "对下载能力一律不给肯定式承诺,禁词表单源在方言 facts(判据 tests 逐串扫描,禁词不进投影以免自捕)",
                "fail_phrases": facts::DOWNLOAD_FAIL_PHRASES,
                "proof": "hanxi module.go:6-11; service.go:37-43; frontend/src/adapters/bili23.ts:206-211",
            })),
            // 凭据边界投影:上游怎么存、百工碰不碰、三处不回显。
            // **字段名是领域事实,不是凭据原文** —— 值/样例形(`X=` 之后)一律不出现。
            "credentials.boundary" => Ok(json!({
                "stored_by": "上游 Bili23 自身(账号四枚 SecretConfigItem:Windows DPAPI 加密、Linux/macOS 系统密钥库;非账号字段明文)",
                "secret_fields": facts::UPSTREAM_SECRET_FIELDS,
                "home": facts::CREDENTIAL_HOME,
                "baigong_stores": facts::BAIGONG_STORES_CREDENTIALS,
                "baigong_pref_keys": facts::BAIGONG_PREF_KEYS,
                "discipline": facts::CREDENTIAL_DISCIPLINE,
                "mcp": "上游可选 MCP 服务器默认关闭(端口 23330),本期不接(hanxi module.go:10-11)",
                "proof": "upstream src/util/common/config.py:311-314/455-484(main@2026-12-07 镜像通道实读);hanxi store.go:11-24;service.go:356-372",
            })),
            // 停机三态语义 + 与百工通用链的如实差(hanxi Quit 不兜底强杀,引擎兜底)。
            "quit.policy" => Ok(json!({
                "upstream_results": facts::QUIT_RESULTS,
                "phase1_grace_ms": facts::CLOSE_GRACE_MS,
                "phase2_cleanup_grace_ms": facts::CLEANUP_GRACE_MS,
                "upstream_never_force_kills": true,
                "baigong_divergence": "通用退出链 = WM_CLOSE + 3s 宽限 + Job 整树兜底;QuitSignal 没有『不兜底』档(QuitSignal 字段注),第二相 25s 观察今天表达不了 —— 登记在 spec.rs 头注拦路石 2",
                "force_entry": "强杀唯一入口 = 用户显式「强制结束」;在途下载中断靠断点续传 + SQLite WAL 兜底(hanxi service.go:481-499)",
                "external": "外部实例:hanxi Quit/ForceStop 都不越权;百工侧显式 terminate_external 钮负责强杀(D23)",
                "proof": "hanxi module.go:14-18; service.go:451-499; instance/instance.go:25-51/207-260; close_windows.go:22-42",
            })),
            // 窗口唤起编排(单实例协议三档全取 hanxi 代码实值)。
            "window.focus.policy" => Ok(json!({
                "actions": facts::CONTROL_ACTIONS,
                "mode": "second-instance 信使:running/external 同 exe 无参二次拉起,上游 QLocalServer 回调唤醒主窗后自退(实证自 src/main.py,hanxi prober.go:14-17)",
                "liveness": "命名互斥体 B096F0C1-…(OpenMutex 只取 SYNCHRONIZE,probe_windows.go:11-31);窗探测走 EnumWindows+PID 归属,Qt 无固定类名",
                "ready_signal": "互斥体在场 = 就绪,上限 30s、100ms 轮询 + 末位复探(超时话术点名 Win10 1809)",
                "engine_gap": "引擎唤窗只有『按 PID 找可见窗』,托盘态必然落空 ⇒ open_window served=Unwired(与 recordly 无托盘档相反,与 ccswitch 同档)",
                "proof": "hanxi service.go:30/390-441; instance/instance.go:186-205; instance/probe_windows.go:11-61",
            })),
            // 运行常驻与 Job 联动(无空闲巡检 + 默认活过宿主)。
            "runtime.policy" => Ok(json!({
                "idle_autoquit": "无 —— 外部感知不到任务活跃度,静默杀打断在途下载代价大于收益(hanxi service.go:41-43 原文)",
                "job": "JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE 恒在,整树含 FFmpeg 转码子进程;followOnExit=false(默认)时 SetAllowKillOnClose(false) 解除退出联动",
                "external_watch_s": facts::EXTERNAL_WATCH_INTERVAL_S,
                "stdout": "无日志面:hanxi 全模块 StdoutPipe 零命中(对照 frpc/piik 两家)",
                "proof": "hanxi instance/prober.go:5-9; instance/instance.go:141-183; service.go:41-43/497-506; store.go:17-18",
            })),
            // 已装真相与版本账(三锚点 + 目录形制 + 导入/卸载边界)。
            "installed.ledger" => Ok(json!({
                "proof": "版本目录锚点 Bili23.exe 非空(ResolveExe/三锚点自检,version/manager.go:300-303/439-446),从不读注册表",
                "dir_form": facts::VERSION_DIR_FORM,
                "wrapper_harvest": "官方 zip 顶层 Bili23-Downloader/ 单层收割展平(manager.go:22/351-403)⇒ 百工 layout.anchor_at_root=false 的依据",
                "import": "整目录复制 ~108MB,运行中拒导入;Inno 安装版/便携版均可(service.go:317-331)",
                "remove": "运行中拒卸;删版本目录不动 %APPDATA%\\Bili23 Downloader(service.go:271-281;version/models.go:28)",
                "version_compare": "数值分段(前导零段 v2.00.7 实测在场,字典序会把 2.9.0/2.15.0 排错)",
                "proof_lines": "hanxi version/manager.go:19-28/256-264/439-446/492; service.go:565-567",
            })),
            other => Err(format!("unknown bili23 dialect method: {other}").into()),
        }
    }
}

pub mod facts;
pub mod spec;

crate::register_module!(spec::ENTRY, Bili23);
