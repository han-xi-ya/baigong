//! ccswitch —— 方言层:通用面(列表/下载校验/解包落位/账本/启停/唤窗)全部复用
//! bg-artifact + bg-process 引擎,本文件只做**判据表的对外投影**:每个 rpc 方法返回的
//! 都是 spec 字段或 `文件:行` 实证的事实,不新造行为、不自抄常数(单源纪律:
//! 判据住 [`facts`],数值与词表一律从那里读)。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 纯函数与冻结事实:tag 形状闸、便携资产两遍筛、官方摘要硬闸、
//!   空闲三因子判据、稳定档取头、单实例三名派生、切换动作的文件表与冒充词表。
//! - `spec.rs`  —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"。
//! - 本文件   —— Module 契约与 RPC 骨架 + 装配根现状对账(谁接了、谁没接、为什么)。
//!
//! **预算口径**:xtask dialect 闸只数**本文件**的行数(`xtask/src/gate.rs::DIALECT_CAP`),
//! `spec.rs`/`facts.rs` 不计;超了就再拆子文件,**绝不删判据注释凑数**。
//!
//! # 本模块的三条红线(逐条一手出处)
//! 1. **切换供应商不归百工做** —— hanxi `module.go:6-7` 包注原文「供应商切换操作在 CC Switch
//!    自有窗口内完成（其界面已完整，内嵌重做性价比低）」+ `service.go:40-41`;上游一手实证
//!    那件事改的是 `~/.claude/settings.json`、`~/.codex/config.toml`、`~/.gemini/.env` 等
//!    **用户机器上第三方工具的配置**(`docs/user-manual/zh/2-providers/2.2-switch.md:112-159`)。
//!    ⇒ 声明面零个"切换"动词,任何话术不许出现 `facts::FORBIDDEN_SWITCH_CLAIMS` 里的字样:
//!    百工从不回读 `~/.cc-switch`,没回读就没资格说成了(档案 #28 同族)。
//! 2. **交付形态实证 = 便携 zip,不是脚本型工具** —— `release.yml:241-272` 把
//!    `cc-switch.exe` + `portable.ini` 打成平铺根 zip;上游 `1.2-installation.md:20` 原文
//!    「CC Switch 本身不需要 Node.js 或其他运行环境」(node/npm 是它**所管理的工具**的安装途径)。
//!    ⇒ 走既有 `InstallChannel::PortableZip`,**不新增也不硬凑通道**;真正的运行前置是
//!    WebView2 Runtime(MSI 内置引导件 `per-user-main.wxs:394、:405`,便携 zip 里没有),
//!    百工侧今天没有"运行前置探测"这一档 ⇒ 只在 `runtime.contract` 里如实报缺口。
//! 3. **提权与唤窗的现状** —— 本家**不需要**管理员(hanxi ccswitch 全包 elevat/管理员/runas/740
//!    零命中,MSI 是 per-user),所以没有 elevate 类动作;而唤窗要的第二实例信使
//!    (`Messenger::SecondInstance`)在装配根零消费点 ⇒ `open_window` 能力位 `Unwired`。
//!    判据与 rufus 的 `elevation_is_runtime_quirk_and_never_promised` 同形制:
//!    没有消费点的能力,声明面就不许提前挂。

use async_trait::async_trait;
use bg_artifact::spec::{IdlePolicy, Spec};
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

pub mod facts;
pub mod spec;

/// Spec 公开访问器(装配根/UI/测试单源,同 bcu/airsnip 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/ccswitch_spec.rs` 用 `#[path]` 直编
/// `spec.rs`/`facts.rs`,判据一字不改。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[derive(Default)]
pub struct CCSwitch {
    // Guard 由装配根持有;方言只给判据表(airsnip/flclash/rufus 同形态)
    _priv: (),
}

#[async_trait]
impl Module for CCSwitch {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC 骨架。命名对齐 hanxi 后端方法(`ccswitch/service.go` 的 RPC 导出面),
    /// **只有纯判据可以直接服务**,凡是要碰进程/磁盘/网络的都归装配根的引擎面;
    /// 本层刻意**不提供**任何写配置的动词(见文件头注第 1 条红线)。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // 单实例身份三名:派生方式一手实证(插件源码),命名域是会话内而非全局,
            // 所以 quirks 里 SINGLE_INSTANCE_GLOBAL 不置位。
            "single_instance.identity" => Ok(json!({
                "identifier": facts::UPSTREAM_IDENTIFIER,
                "mutex": facts::SINGLE_INSTANCE_MUTEX,
                "message_class": facts::SINGLE_INSTANCE_CLASS,
                "message_window": facts::SINGLE_INSTANCE_WINDOW,
                "namespace": "session-local(裸名 CreateMutexW,无 Global\\ 前缀)",
                "global_singleton": false,
                "proof": "tauri-plugin-single-instance v2 windows.rs:88-93(Contents API 2026-12-06); hanxi instance/probe_windows.go:13-17",
            })),
            // 唤窗契约:两条通道的在场情况一次说清,并解释为什么动作位是 Unwired。
            "window.focus.contract" => Ok(json!({
                "upstream_channel": "无参二次拉起 → 插件回调 reveal_main_window(show+focus,并先退出轻量模式重建主窗)",
                "engine_channel_today": "Guard::activate → bg_win32::window::focus_for_pid(判据=可见+标题非空,按自有 PID)",
                "why_today_fails": "主窗 visible:false 且关窗驻托盘/v4 轻量模式下窗被销毁;主窗 title 恒为空串 ⇒ 按窗寻址两条判据都不成立",
                "wired": false,
                "action_support": "Unwired",
                "missing_consumer": "Messenger::SecondInstance 在 bg-app/bg-process 零消费点(实测 grep 只命中 WinCommand 档)",
                "proof": "hanxi instance/messenger.go:9-27; service.go:477-530; 上游 src-tauri/src/lib.rs:451-473、:515-524; tauri.conf.json:12-15",
            })),
            // 切换动作的作用面:改哪些文件、上游怎么备份、要不要重启,以及百工的口径。
            "switch.scope" => Ok(json!({
                "done_by": "CC Switch 自有界面(hanxi 与本仓都不内嵌)",
                "writes": facts::SWITCH_TARGET_FILES,
                "own_state": format!("~/{}/cc-switch.db + settings.json + live-state.json", facts::DATA_DIR_NAME),
                "backup": format!("上游在首次改写前把原文件备份进 {}(每文件仅一次);数据库按间隔自动备份(默认 24h,留 10 份)", facts::UPSTREAM_FIRST_WRITE_BACKUP),
                "revertible": "可再切走覆盖关键字段;手工改的关键字段会一直生效到下次切换(不被存回供应商)——上游文档口径",
                "restart": facts::RESTART_REQUIRED_NOTE,
                "baigong_actions": [],
                "forbidden_phrases": facts::FORBIDDEN_SWITCH_CLAIMS,
                "proof": "hanxi module.go:6-7、service.go:40-41、:436-451(OpenConfigDir 只读导航);上游 docs/user-manual/zh/2-providers/2.2-switch.md:76-114、5-faq/5.1-config-files.md:7-32、:438-442",
            })),
            // 绿色版标记:上游打进 zip,MSI 安装又刻意删它 ⇒ 百工拿它当必含件,
            // 并因此把"安装版目录"挡在导入门外(与 hanxi 口径的有意差异,已列汇报)。
            "portable.ini.contract" => Ok(json!({
                "file": facts::PORTABLE_MARK,
                "written_by": "upstream packaging(release.yml 在打包目录内 Set-Content portable=true 再压 zip)",
                "effect": "在场即禁用上游内置 Updater(app_update.rs is_portable → 不自更新);缺失则双更渠道打架",
                "msi_installer_removes_it": facts::MSI_INSTALL_DIR_HAS_NO_MARKER,
                "baigong_seeds_it": false,
                "install_gate": "layout.required 含它(缺位即拒装,话术点名缺哪条)",
                "proof": "release.yml:241-272; src-tauri/src/app_update.rs:58-62、:78; src-tauri/wix/per-user-main.wxs:218-220; hanxi version/manager.go:106-110、:318-327",
            })),
            // 空闲退出:阈值档 + 两条豁免,投影 spec 契约位(不另立常数)。
            "idle.policy" => Ok(json!({
                "idle_policy": spec::SPEC.idle_policy,
                "idle_quit": match spec::SPEC.idle_policy {
                    IdlePolicy::Never => "never(不巡检、不因闲退出)".into(),
                    IdlePolicy::After(secs) => format!("threshold:{secs}s(与 hanxi idleQuitAfter 同值)"),
                },
                "hanxi_value_secs": facts::IDLE_QUIT_AFTER_SECS,
                "requires_window_closed": spec::SPEC.idle_requires_window_closed,
                "tick_secs": facts::IDLE_CHECK_TICK_SECS,
                "exempt": ["主窗口在场(用户可能正在用)", "external 实例(不是我们托管的)"],
                "not_exempt": "关窗驻托盘(窗口隐藏)不豁免——无人操作 3 分钟即退是明确需求",
                "proof": "hanxi service.go:32-33、:123-134、:144-172; 话术 :161",
            })),
            // 生命周期节奏:全部一手实测,数值单源在 facts,本处只做对外投影。
            "lifecycle.timings" => Ok(json!({
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "external_watch_ms": facts::EXTERNAL_WATCH_INTERVAL_MS,
                "idle_check_tick_ms": facts::IDLE_CHECK_TICK_SECS * 1_000,
                "close_grace_ms": facts::CLOSE_GRACE_MS,
                "follow_on_exit_default": facts::FOLLOW_ON_EXIT_DEFAULT,
                "ready_factor": "命名互斥体在场(probe_windows.go:26-48,100ms 一拍 + 末位复探)",
                "engine_status": "ready_probe 装不下句柄因子 ⇒ 由 bg-process 从 process.mutex 推导(与 openidea/bcu/rufus 同档)",
                "proof": "hanxi service.go:29-33、:101-135、:514-523; instance/instance.go:26-29; store.go:17、:26",
            })),
            // 退出参数:投递目标、兜底与"为什么强杀不毁数据"。
            "quit.params" => Ok(json!({
                "signal": "WM_CLOSE → 单实例消息窗(类名 + 自有 PID 双判据复核归属)",
                "grace_ms": facts::CLOSE_GRACE_MS,
                "engine_default_ms": "同值,故 spec.process.grace_ms 留 None",
                "force_fallback": "宽限耗尽 JobObject 整树强杀(驻留托盘场 WM_CLOSE 只藏窗不退进程)",
                "data_safety": "上游状态是 SQLite(WAL)+ 原子写 config.json,进程级终止由 SQLite crash-safe 保障",
                "never_touches": "外部实例:Quit 只回指引不越权强杀",
                "proof": "hanxi instance/instance.go:26-29、:95-102、:142-148; instance/close_windows.go:29-58; service.go:534-548",
            })),
            // 交付完整性:官方摘要实测 + 引擎与 hanxi 的处理差 + 页面体积现状。
            "install.integrity" => Ok(json!({
                "asset_shape": "CC-Switch-v<X.Y.Z>-Windows-Portable.zip(实测全等命中 95/104 条 release)",
                "zip_entries": facts::PORTABLE_ZIP_MEMBERS,
                "zip_layout": "平铺根,无包装目录 ⇒ layout.anchor_at_root=true",
                "official_digest": format!("{}/{} 缺失", facts::MEASURED_PORTABLE_ASSETS_WITHOUT_DIGEST, facts::MEASURED_PORTABLE_ASSETS),
                "digest_policy_engine": "release_digest_grade 降级展示;hanxi 是列表层剔除(实测今天两者淘汰对象都是 0)",
                "feed_bytes_page1": facts::MEASURED_PAGE1_BYTES,
                "hanxi_feed_cap_bytes": facts::HANXI_MAX_FEED_BYTES,
                "feed_cap_gap": "引擎 get_bytes 无上限且恒 per_page=100;hanxi 用 8MiB 上限 + limit+1 截断识别 + 降页重试(实测首页余量已不足 2×)",
                "proof": "hanxi version/remote.go:28-52、:160-169、:175-190、:239-248; release.yml:241-272; bg-artifact/src/fetch.rs:222、:1577-1587",
            })),
            // 运行前置:如实说"引擎今天没有这一档",不硬凑通道。
            "runtime.contract" => Ok(json!({
                "delivery_form": facts::DELIVERY_FORM,
                "needs_node_or_npm": false,
                "needs_webview2_runtime": true,
                "webview2_source": "Win10/11 自带的系统组件;上游 MSI 内置引导件,便携 zip 不含",
                "channel": "InstallChannel::PortableZip(既有通路,今天就能装)",
                "engine_probe": "无运行前置探测位(grep WebView2 crates/ 零命中)⇒ 就绪失败话术必须指向 WebView2,不许甩锅成下载失败",
                "proof": "1.2-installation.md:20、:66-71; per-user-main.wxs:394、:405; hanxi service.go:517-523、instance/instance.go:301-305",
            })),
            other => Err(format!("unknown ccswitch dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, CCSwitch);
