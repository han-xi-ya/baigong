//! recordly —— 方言层:托管家族第一件 **NSIS 在线安装器**形态(`InstallChannel::Nsis`
//! 的首家实证用户),零引擎改动;本文件只做判据表的对外投影。
//!
//! 通用面(版本列表/下载校验/落位账本/启停/唤窗)全走 bg-artifact + bg-process 引擎;
//! 每个 rpc 方法返回的都是 `facts.rs`/`spec.rs` 的既有事实(逐条带 hanxi `文件:行`
//! 或 2026-12-07 上游 API 实测出处),不写第二份判据(档案 #2)。
//!
//! **判据住在哪里(单源)**
//! - `facts.rs` —— 常量与实测表:资产形制/通道词表/argv 定形/卫兵判据/就绪与
//!   宽限数值/退出码分族/上游 51 条 release 的冻结读数;
//! - `spec.rs` —— Spec 全声明面 + CatalogEntry,含两处与 hanxi 的**如实形态差**:
//!   ① 单版本目录在百工装配根**不覆盖重装**(重装=先走卸载链,bootstrap install_nsis
//!   尾注),hanxi 是原地覆盖;② 裸名资产撞 `AssetRule::pick` 的版本段硬门,
//!   远程下载链今天不通(本地导入链是唯一装通路)——两条都写进判据,不粉饰;
//! - 本文件 —— Module 契约与 rpc 投影,不写判据;
//! - `tests/recordly_spec.rs` —— 离线判据(零网络零进程,上游读数吃 facts 的冻结表)。
//!
//! **三条本家特有的不可妥协语义**
//! 1. **外部安装卫兵先于一切落盘** —— NSIS oneClick 会按 HKCU 卸载注册表指向的
//!    InstallLocation 静默卸载上一个安装(hanxi nsis_windows.go:39-42):注册表指向
//!    用户自装副本时空着卫兵去装,就是拿托管动作抹掉机主自己的安装(红线;百工
//!    执行面 bootstrap::install_nsis + bg_win32::nsis::guard_report,读失败按
//!    "无外部安装"放行的口径也一致——卫兵只拦确定证据);
//! 2. **唤窗信使只属于唤窗,不属于治理** —— 二次拉起不进 Job、不 Wait、即放
//!    (messenger.go:15-19「请勿好心改成 Wait」),且不注入更新抑制开关
//!    (它拿不到锁即退,messenger.go:21-22);百工侧执行面是装配根(同 openidea
//!    口径,`Messenger::SecondInstance` 变体注);
//! 3. **更新抑制注入是托管成立的前提** —— 上游内置 electron-updater 会按注册表
//!    覆写托管目录,托管启动恒注入 `RECORDLY_DISABLE_AUTO_UPDATES=1`(hanxi
//!    service.go:39-41/:483,updater.ts 实证官方开关);漏注入 = 版本升级走回上游
//!    自更通道,双更打架。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// recordly:NSIS 静默装 + JobObject 启停 + 信使唤窗,声明面在 spec.rs。
#[derive(Default)]
pub struct Recordly;

/// Spec 公开访问器(装配根/UI/测试单源,同 rufus/piik 形态)。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):落位根 → 托管守卫(env 注入/宽限/Job 变体授权全部
/// 从 spec.process 读出,`bg-process/src/guard.rs:392` 是 env 的消费点)。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

#[async_trait]
impl Module for Recordly {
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
            // 双通道投影:同仓同资产名,分流只在 tag/旗层(hanxi remote.go:55-57/:138
            // /:229;stable/beta 词表 service.go:30-31,store 持久化 releaseChannel)。
            // 更新判定只认 stable(check_update.go:20-21/26-35,实测头 v1.4.0)。
            // **引擎通道层今天未接线**(list_verdict 只看 flag,双依据在 hanxi 是
            // 通道层判据)——beta 行今天照常入列、不被普遍点亮,与 hanxi 全量+过滤同集。
            "version.channels" => Ok(json!({
                "repo": facts::REPO_URL,
                "data_source": "/releases 为准,绝不拿 /tags 匹配(v1.3.4 空壳 tag 实测 404,facts::RELEASES_NOT_TAGS)",
                "channels": [facts::CHANNEL_STABLE, facts::CHANNEL_BETA],
                "default": facts::CHANNEL_STABLE,
                "asset_name_constant": facts::INSTALLER_ASSET_MEASURED,
                "tag_accept": facts::SEMVER_TAG_PATTERN,
                "is_pre_basis": facts::IS_PRE_DOUBLE_BASIS,
                "cache_ttl_s": facts::CACHE_TTL_SECS,
                "proof": "hanxi version/remote.go:24-58/138/229; check_update.go:20-35; service.go:28-31",
            })),
            // NSIS 链逐字投影(任务书:argv 词表不许用"常见写法"补)。
            "install.nsis" => Ok(json!({
                "argv": facts::HANXI_RAW_CMDLINE_FORM,
                "silent_shape_engine": facts::SILENT_ARGS_SHAPE,
                "hard_constraints": ["/D= 恒为最后一个参数", "路径整体不得带引号(引号会被算进目录名)"],
                "external_guard": format!("HKCU 卸载表 DisplayName 全等「{}」∧ InstallLocation 真实存在 ∧ 不在托管目录内 → 拒装;读失败放行(只拦确定证据)", facts::GUARD_DISPLAY_NAME),
                "single_version_dir": true,
                "baigong_divergence": "百工装配根不覆盖重装:重装=先走卸载链(带运行中/外部实例保护)再装;hanxi 是 NSIS 原地覆盖",
                "strip_shortcuts_after_install": facts::STRIP_SHORTCUT_TARGETS,
                "uninstall": "只删托管目录,不跑 Uninstall.exe(卸载表残留=hanxi 定性的无害陈旧数据);%APPDATA%\\Recordly 不动",
                "install_timeout_s": facts::NSIS_INSTALL_TIMEOUT_S,
                "exit_codes": facts::EXIT_CODE_FAMILIES,
                "cancel_boundary": facts::CANCEL_BOUNDARY,
                "proof": "hanxi version/nsis_windows.go:31-52/94-131/135-158; version/manager.go:178-180/271-273/321-347; bg-app bootstrap.rs install_nsis",
            })),
            // 完整性链投影:hanxi 三层防线 + 实测覆盖账(无摘要 release 不入列表的
            // 档位已在 spec.require_official_digest 声明;SHA256SUMS 是尽力第二只眼)。
            "install.integrity" => Ok(json!({
                "layers": facts::INTEGRITY_LAYERS,
                "digest_prefix": facts::DIGEST_PREFIX,
                "sums_asset": facts::SUMS_ASSET,
                "sums_policy": "清单缺失/网络失败降级放行;两官方源矛盾即硬失败(downloader.go:61-101)",
                "fetch_budget_s": facts::FETCH_BUDGET_SECS,
                "measured": format!("2026-12-07 实测 {} 条 release、{} 枚同名 exe 全带 sha256({}/{}),缺 exe 的两条残发布 {:?},v1.3.4 空壳 tag 复核 404",
                    facts::MEASURED_RELEASES_TOTAL, facts::MEASURED_EXE_COVERAGE,
                    facts::MEASURED_EXE_WITH_DIGEST, facts::MEASURED_EXE_COVERAGE,
                    facts::MEASURED_MISSING_EXE),
                "remote_chain_blocker": "裸名资产 pick 恒落空 ⇒ 远程下载链今天不通(引擎裸名档只开给 PortableZip/MsixConst 形制;见 spec.rs 头注与 R 条目)",
                "proof": "hanxi version/remote.go:214-224; version/manager.go:152-165/205-221; version/downloader.go:61-101",
            })),
            // 窗口唤起编排(四档全取 hanxi OpenWindow 代码实值,含注释漏记的
            // starting 档——models.go:5 只写三态,代码是四态,如实登记)。
            "window.focus.policy" => Ok(json!({
                "actions": facts::CONTROL_ACTIONS,
                "mode": "second-instance 信使(running/external 同 exe 再拉一个,上游回调 show+moveTop+focus;冷启动=无参拉起+等主窗)",
                "messenger_lifecycle": "不 Wait、不进 Job、Start 后即 Release(messenger.go:15-19 请勿好心改成 Wait);信使不注入更新抑制(:21-22)",
                "ready_signal": "主窗口在场(可见+标题非空,归属 Recordly.exe 顶层窗),不是进程在场;上限 30s、150ms 轮询+末位复探",
                "starting_guard": "StateStarting 窗口内不二次拉起(会产生两个进程竞速单实例锁)",
                "external": "外部实例只唤窗不接管;Quit 不越权(service.go:509-511 回执「请在 Recordly 窗口内退出」)",
                "no_tray_upstream": true,
                "proof": "hanxi service.go:443-497/502-511; instance/messenger.go:7-27; instance/probe_windows.go:30-55",
            })),
            // 优雅退出链:WM_CLOSE(只认自有 PID)→ 3s 宽限 → JobObject 整树强杀。
            "quit.policy" => Ok(json!({
                "channel": "WM_CLOSE → grace 3s → KILL_ON_JOB_CLOSE 兜底(上游无托盘、无 CLI 退出通道,main.ts 实证)",
                "wm_close_target": "仅自有受管 PID 的可见+带标题顶层窗;Electron 类名 Chrome_WidgetWin_1 与一切 Chromium 应用共享,绝不按类名寻窗(事故 #148 点名)",
                "grace_ms": facts::CLOSE_GRACE_MS,
                "external_settle_ms": facts::EXTERNAL_SETTLE_MS,
                "tree": "主进程 + 渲染/GPU/wgc-capture/cursor-monitor helper 同名同 Job,整树一次收口(prober.go:16-23)",
                "idle_autoquit": format!("自有实例无操作 {} 分钟且无可见窗(HUD 在场豁免)→ 自动退出;巡检 tick {}s,external 永不动",
                    facts::IDLE_QUIT_AFTER_S / 60, facts::IDLE_CHECK_TICK_S),
                "proof": "hanxi instance/instance.go:31/39/167-178; close_windows.go:22-58; service.go:152-180/533-546",
            })),
            // 更新抑制注入:托管成立的前提开关(键值单源 facts,投影不重写)。
            "update.suppress" => Ok(json!({
                "env": [facts::DISABLE_UPDATE_ENV_KEY, facts::DISABLE_UPDATE_ENV_VALUE],
                "why": "阻断 electron-updater quitAndInstall 按注册表覆写托管目录(updater.ts 实证官方开关);版本升级统一走版本管理链",
                "injected_on": "百工托管启动(冷启动分支);信使进程不注入(拿不到锁即退)",
                "proof": "hanxi service.go:39-41/479-485; instance/instance.go:151; bg-process guard.rs:392(追加式 env 已接线)",
            })),
            // 已装真相与账本形制(单目录、hanxi-meta 权威、vunknown 兜底、导入整套)。
            "installed.ledger" => Ok(json!({
                "proof": "托管目录 stat Recordly.exe 非空 + resources/app.asar 在场(ListInstalled/layoutCheck 双锚,从不读注册表)",
                "meta_file": facts::META_FILE,
                "version_authority": "hanxi-meta tag(PE FileVersion 承载不了 -beta.N,electron-builder 会抹平)",
                "unknown_token": facts::UNKNOWN_VERSION_PREFIX,
                "import": "只收整套 Electron 目录(裸 NSIS 安装器不收);配置恒在 %APPDATA%\\Recordly 与导入无关",
                "dir_shared_with_upstream": true,
                "proof_lines": "hanxi version/manager.go:95-151/388-441; nsis_windows.go:94-131(卫兵≠真相)",
            })),
            other => Err(format!("unknown recordly dialect method: {other}").into()),
        }
    }
}

pub mod facts;
pub mod spec;

crate::register_module!(spec::ENTRY, Recordly);
