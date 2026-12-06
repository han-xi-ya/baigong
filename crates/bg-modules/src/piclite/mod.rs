//! piclite —— 方言层:通用面(列表/下载校验/提取落位/账本/启停/唤窗)全部复用
//! bg-artifact + bg-process + bg-app 装配根引擎,本文件只做**判据表的对外投影**:
//! 每个 rpc 方法返回的都是 spec 字段或 `文件:行` 实证的事实,不新造行为、
//! 不自抄常数(单源纪律:判据住 [`facts`],数值与词表一律从那里读)。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 纯函数与冻结事实:实测资产矩阵与摘要覆盖、hanxi 两遍筛/列表闸镜像、
//!   单实例名派生、空闲三因子判据、无优雅通道的原因、上游批量面与禁词表。
//! - `spec.rs`  —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"。
//! - 本文件   —— Module 契约与 RPC 骨架 + 装配根现状对账(谁接了、谁没接、为什么)。
//!
//! **预算口径**:xtask dialect 闸只数**本文件**的行数(`xtask/src/gate.rs::DIALECT_CAP`),
//! `spec.rs`/`facts.rs` 不计;超了就再拆子文件,**绝不删判据注释凑数**。
//!
//! # 本模块的三条红线(逐条一手出处)
//! 1. **图片操作不归百工代跑** —— hanxi `piclite/module.go:6-7` 包注原文「纯托管不内嵌……
//!    **所有图片操作在 PicLite 自有窗口完成**」+ `service.go:42-43` + 前端原话
//!    `frontend/src/views/PicLiteView.vue:18`「压缩/悬浮/图床操作在 PicLite 自有界面完成」。
//!    上游**确实有**机器可驱动的批量面(`piclite.exe --mcp` 起 stdio 服务,
//!    `piclite_compress`/`piclite_convert` 的 `paths` 是绝对路径数组,
//!    一手实证 `docs/MCP.md:7、:16-17`;上游自己的默认是**另存不覆盖源图**,同文件三条)。
//!    ⇒ 声明面零个此类动词、动作文本零句此类话术、`process.args` 恒空;冒充词表见
//!    [`facts::FORBIDDEN_COMPRESSION_CLAIMS`],判据钉在 `tests/piclite_spec.rs` 三条红线闸。
//! 2. **落位走 MSI 管理提取,不碰系统** —— `msiexec /a … /qn TARGETDIR=<stage>` 免管理员、
//!    不写卸载注册表(hanxi `module.go:8-11` + `version/manager.go:461-483`),装配根通路
//!    已在(`bootstrap.rs:2441-2447` → `install_msi`,离线闸 `bg-app/tests/install_channels.rs`)
//!    ⇒ **不需要新通道**;perMachine 的 NSIS `-setup.exe` 一律不选(提权 + 写注册表双否)。
//! 3. **退出即强杀,且不给消息窗投 WM_CLOSE** —— 上游 prevent_close 把关窗拦成藏进托盘、
//!    ExitRequested 默认拦截、无 `-quit` CLI、无命令管道(hanxi `module.go:13-16`、
//!    `instance/instance.go:32-45`),而「向单实例消息窗口投 WM_CLOSE 是净损害」
//!    (`instance.go:42-45`)⇒ `quit_signal = Immediate` 且 `window_class` 留 None。
//!    判据形状与 ccswitch 的 `elevation_is_runtime_quirk…` 同族:**没有消费点的能力,
//!    声明面就不许提前挂**(唤窗钮因此 `Unwired`,`Messenger::SecondInstance` 零消费点)。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

pub mod facts;
pub mod spec;

/// Spec 公开访问器(装配根/UI/测试单源,同 bcu/ccswitch 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/piclite_spec.rs` 用 `#[path]` 直编
/// `spec.rs`/`facts.rs`,判据一字不改。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[derive(Default)]
pub struct PicLite {
    // Guard 由装配根持有;方言只给判据表(airsnip/ccswitch/rufus 同形态)
    _priv: (),
}

#[async_trait]
impl Module for PicLite {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC 骨架。命名对齐 hanxi 后端方法的**事实面**,
    /// **只有纯判据可以直接服务**,凡是要碰进程/磁盘/网络的都归装配根的引擎面;
    /// 本层刻意**不提供**任何图片操作动词(见文件头注第 1 条红线)。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // 图片操作的作用面归属:谁做、上游有什么机器面、百工的口径。
            "image.scope" => Ok(json!({
                "done_by": "PicLite 自有窗口(hanxi 与本仓都不内嵌、不代跑)",
                "upstream_machine_surface": facts::UPSTREAM_MCP_FLAG,
                "upstream_tools": ["piclite_compress", "piclite_convert", "piclite_inspect", "piclite_create_cover"],
                "upstream_output_default": "原目录另存,源文件不会被覆盖(docs/MCP.md:16-19 三条工具逐条写明)",
                "baigong_actions": [],
                "forbidden_ids": facts::FORBIDDEN_IMAGE_ACTION_IDS,
                "forbidden_words": facts::FORBIDDEN_IMAGE_WORDS,
                "forbidden_claims": facts::FORBIDDEN_COMPRESSION_CLAIMS,
                "proof": "hanxi piclite/module.go:6-7、service.go:42-43;frontend/src/views/PicLiteView.vue:18;上游 docs/MCP.md:3、:7、:16-19",
            })),
            // 交付形制:实测资产矩阵 + 为什么走 MSI 而不是便携 zip(引擎事实,不是偏好)。
            "delivery.forms" => Ok(json!({
                "hosted_asset": "PicLite_<ver>_x64_en-US.msi(83/83 条 release 在场)",
                "rejected_shapes": ["*_arm64_en-US.msi", "*.msi.sig", "*-setup.exe(NSIS perMachine)", "latest.json", "dmg/deb/AppImage/app.tar.gz"],
                "portable_zip_line": format!("{} 条 release 并发,恒定名不带版本", facts::MEASURED_PORTABLE_ZIPS),
                "why_not_zip": "AssetRule::pick 要求版本出现在资产名里(仅 MsixConstAsset 豁免)⇒ 恒定名一律回『无匹配资产』;切换属选包判据变更,待裁",
                "pending_decision": facts::PORTABLE_PENDING_DECISION,
                "digest_coverage": format!("{}/{} 带官方 sha256(实测零缺失)", facts::MEASURED_ASSETS_WITH_DIGEST, facts::MEASURED_ASSETS),
                "list_funnel": "draft=0、prerelease=0、非纯语义 tag=0 ⇒ hanxi 三道列表闸今天零淘汰,默认档与之等账",
                "proof": "GitHub API 2026-12-07 全量(per_page=100,83 条即全量);hanxi version/remote.go:114-138、:172-201",
            })),
            // 列表层两道闸:本家与在册各家同为默认档;松紧差异与"为什么零差异"说得出。
            "list.gates" => Ok(json!({
                "tag_glob": spec::SPEC.tag_glob,
                "require_official_digest": spec::SPEC.require_official_digest,
                "tier": "默认档(与在册 15 家同形;TIGHTENED 名单当前为空,crossdesk 建批预定为 tag_glob 第一家)",
                "hanxi_shape": "^v\\d+\\.\\d+\\.\\d+$ 严格三段数字(remote.go:47)+ draft(:174-176)+ 无 MSI 出局(:177)+ 无摘要出局(:190-195)",
                "measured_gap": "默认档与 hanxi 漏斗的差集 = 83 条里 draft=0、非纯语义 tag=0、无摘要=0 ⇒ 今天零差异(facts::MEASURED_*)",
                "dialect核": "hanxi_lists/plain_semver_tag/hanxi_accepts_digest 三枚镜像钉住上游漏斗,将来上游混进噪音行时本家判据先红(引擎批收紧前有对照)",
                "prerelease_effect": "默认档不剔预发布(hanxi 也保留 IsPre 入列只作展示,remote.go:199);实测 prerelease=0",
                "proof": "hanxi version/remote.go:47、:172-201、:199;bg-artifact/src/fetch.rs:190-215;tests/piclite_spec.rs ②b",
            })),
            // 落位通道:四档语义 + 装配根接线现状(能装,不是待接线)。
            "install.channel" => Ok(json!({
                "channel": "InstallChannel::Msi{ flow: AdminExtract }",
                "argv": "msiexec.exe /a <msi> /qn TARGETDIR=<stage>(定形五元组 + 注入防护,判据在 bg_win32::msiexec)",
                "layout_harvest": "递归定位含 piclite.exe 的目录后平铺收割(PFiles 层级不硬编码)",
                "wired": true,
                "assembly_root": "bootstrap.rs:2441-2447 → install_msi;离线闸 bg-app/tests/install_channels.rs",
                "requires_elevation": false,
                "two_axes": "安装期免提权(本位)与运行期管理员清单(Quirks::ELEVATE,不置)是两条轴",
                "proof": "hanxi piclite/module.go:8-11、version/manager.go:390-443、:461-483",
            })),
            // 生命周期节奏:全部一手实测,数值单源在 facts,本处只做对外投影。
            "lifecycle.timings" => Ok(json!({
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "ready_factor": "命名互斥体在场(probe_windows.go:46-70,100ms 一拍 + 末位复探)",
                "external_watch_ms": facts::EXTERNAL_WATCH_INTERVAL_MS,
                "idle_check_tick_ms": facts::IDLE_CHECK_TICK_SECS * 1_000,
                "hanxi_quit_grace_ms": facts::HANXI_QUIT_GRACE_WINDOW_MS,
                "grace_consumed": false,
                "follow_on_exit_default": false,
                "engine_status": "ReadyProbe 装不下句柄因子 ⇒ 由 bg-process 从 process.mutex 推导(与 ccswitch/openidea 同档)",
                "proof": "hanxi piclite/service.go:29-34、:100-135、:466-523;instance/instance.go:26-30;store.go:18",
            })),
            // 空闲退出的三因子与豁免(阈值档,家族仅两家)。
            "idle.policy" => Ok(json!({
                "idle_policy": match spec::SPEC.idle_policy {
                    bg_artifact::spec::IdlePolicy::Never => "never(不巡检、不因闲退出)".into(),
                    bg_artifact::spec::IdlePolicy::After(secs) => format!("threshold:{secs}s(与 hanxi idleQuitAfter 同值)"),
                },
                "requires_window_closed": spec::SPEC.idle_requires_window_closed,
                "exempt": ["有可见用户窗口(主窗/悬浮结果/拖放区任一在场)", "external 实例(不是百工托管的)"],
                "not_exempt": "关窗驻托盘(窗口全部隐藏)不豁免——无人操作 3 分钟即退是明确需求",
                "window_test": facts::USER_WINDOW_FORM,
                "proof": "hanxi piclite/service.go:33-34、:146-176;instance/probe_windows.go:86-108",
            })),
            // 单实例身份:派生方式一手实证,命名域是会话内而非全局。
            "single_instance.identity" => Ok(json!({
                "identifier": facts::UPSTREAM_IDENTIFIER,
                "mutex": facts::SINGLE_INSTANCE_MUTEX,
                "namespace": "session-local(裸名 CreateMutexW,无 Global\\ 前缀)",
                "global_singleton": false,
                "message_class_declared": false,
                "why_no_class": "消息窗是单实例协议的载体:投 WM_CLOSE 会 DestroyWindow 拆掉它,后续信使失联(instance.go:42-45);且事件窗恒 WS_VISIBLE,反映不了主窗显隐(probe_windows.go:73-76)",
                "proof": "上游 src-tauri/tauri.conf.json 的 identifier + Cargo.toml:44 的 tauri-plugin-single-instance = \"2\";hanxi instance/probe_windows.go:16-20",
            })),
            // 退出参数:为什么是 Immediate、兜底是什么、数据安全性论证在哪。
            "quit.params" => Ok(json!({
                "signal": "Immediate(不投信令、不耗宽限,直接 JobObject 整树终止)",
                "reason": facts::NO_GRACEFUL_QUIT_REASON,
                "grace_ms": null,
                "data_safety": "配置由上游前端即时写盘,进程级终止不丢设置(hanxi module.go:20-21、instance/instance.go:109)",
                "side_effect": "手里正在跑的那一轮图片处理会被中断(与上游自身崩溃等价)——已写进 quit_advisory 先说",
                "never_touches": "外部实例:只给托盘退出的指引,不越权强杀(互斥体探测拿不到 PID)",
                "proof": "hanxi piclite/module.go:13-16;instance/instance.go:26-45、:109、:152-167;service.go:524-541",
            })),
            // 运行前置:如实说"引擎今天没有这一档",不硬凑通道。
            "runtime.contract" => Ok(json!({
                "needs_webview2_runtime": true,
                "needs_node_or_npm": false,
                "webview2_source": "Win10/11 自带的系统组件;MSI 是否内置引导件未取证(不许下载包文件)",
                "channel": "InstallChannel::Msi(既有通路,今天就能装)",
                "engine_probe": "无运行前置探测位 ⇒ 就绪超时话术必须指向 WebView2,不许甩锅成下载失败",
                "proof": "hanxi piclite/service.go:503-514 的超时原话「请确认已安装 WebView2 Runtime」",
            })),
            // 上游内置更新器:一条**只登记不接线**的风险(没有可用的禁用标记)。
            "updater.risk" => Ok(json!({
                "upstream_updater": facts::UPSTREAM_BUILT_IN_UPDATER,
                "feed": "https://github.com/amiaoapp/PicLite/releases/latest/download/latest.json",
                "markers_available": false,
                "why_not_blocked": "ccswitch 有官方 portable.ini 标记可当拒装闸;本家 MSI 提取产物里没有等价标记,也没有禁用自更新的 CLI/env 实证 ⇒ 拿猜的键注入就是假配置",
                "baigong_effect": "托管副本一旦自更新,版本目录里的 exe 字节就不再等于账本记录的官方摘要(已装真相是目录锚点,摘要只记账)",
                "unverified": "真机上 updater 是否在托管目录里点亮 —— 本轮未实测(任务书禁下载包文件)",
                "proof": "上游 src-tauri/Cargo.toml:45 与 tauri.conf.json 的 plugins.updater;实测 4 条 release 带 latest.json、32 枚 *.sig(8 族×4)、6 条 SHA256SUMS",
            })),
            other => Err(format!("unknown piclite dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, PicLite);
