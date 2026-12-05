//! piik —— 方言层:**托管家族第一件 headless 服务**的判据投影,零引擎改动。
//!
//! 通用面(版本列表/下载校验/落位账本/启停/Job)全走 bg-artifact + bg-process 引擎;
//! 本文件只做**判据表的对外投影** —— 每个 rpc 方法返回的都是 `facts.rs`/`spec.rs` 的
//! 既有事实(逐条带 hanxi `文件:行` 或本仓实测出处),不写第二份判据(档案 #2),
//! 也不自带第二份常数(`bg_artifact::spec::ReadyProbe::dual_factor` 等取引擎单源)。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 常量与实测表:资产形制、tag 闸、必含件、端口/宽限/就绪/收口预算、
//!   数据目录三件、机读前缀与脱敏形状、逐版中央目录形制(`ZIP_SHAPES`);
//! - `spec.rs` —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"(无窗两旗、
//!   mutex=None 的端口即互斥、StdinLine 的前置 env、Never 的空闲理由、radar_opt_out
//!   与 Source::None 的正交、anchor_at_root 的实证、六条动作的 served 判据);
//! - 本文件 —— Module 契约与 rpc 投影,**不写判据**;
//! - `tests/piik_spec.rs` —— 离线判据(表驱动,零网络零进程零监听)。
//!
//! **两条不许绕过的硬纪律(既有判据,本家是最贴靶的一个)**
//! 1. **无窗模块不许承诺优雅退出** —— `bg-modules/tests/terminate_action.rs::
//!    windowless_modules_never_promise_a_graceful_exit` 与 `bg-app/tests/ui_navigation.rs`
//!    的 ⑥ 两档话术闸:外部实例的优雅档只对 `wpid == pid` 的自有窗投 WM_CLOSE,一条都没投出去
//!    时引擎判 `ForceReason::NoWindow` → `TerminateStage::ForcedNoWindow`(**未消耗宽限**)
//!    ⇒ `terminate_external` 的 external 档必须说"没有窗口可投、当场强杀",
//!    绝不写"默认先请它自行退出"。本家的 stdin 优雅通道**只属于百工自己 spawn 的那一代**
//!    (`bg-win32::spawn::StdioChannel` 的写端在父手里),机主双击起的副本没人持有它的管道。
//! 2. **"无窗即空闲"是错的空闲语义** —— 本家 `idle_policy = Never` 的理由是
//!    "服务在跑就有会话价值,公网邀请链接随时可能有人正连着"(hanxi `service.go:22-24`),
//!    与窗口在场与否无关;判据 `idle_semantics_is_not_derived_from_window_absence` 钉住这条。
//!
//! **接线点清单(2026-12-06 在 `crates/bg-app/src` 与 `crates/bg-process/src` grep 实测)**
//! 1. `pub mod piik;` 注册行由**主会话代改**(lib.rs/registry.rs 不归本波)。
//! 2. `{port}` / `{config}` / `{logdir}` 的上下文:引擎要求 `Guard::with_port_base` +
//!    `Guard::with_data_dir`(`guard.rs:325-353`),**装配根零消费点** ⇒ 通用「启动」今天
//!    必拒(明确错话,不是假成功)。本文件给了 [`make_service_guard`] 这一枚现成的灌入口,
//!    装配根接线时调它即可(`guard.rs:155-167` 的两个 setter 已实装且零副作用)。
//! 3. 就绪双因子:`bg-process/src/ready.rs` 已实装合取与轮询,但 **装配根不调
//!    `Guard::wait_ready`** ⇒ 通用启动链把"进程在场"当 running,正是 hanxi 明令不许的假就绪
//!    (`service.go:750-758` 的超时话术与 `prober.go:69-72` 的合取都要求端口因子)。
//! 4. stdout 机读行泵:`bg-process/src/logpump.rs` 已实装,但**装配根零 `with_log_sink`
//!    消费点** ⇒ `has_stdout_log: true` 记的是上游事实,屏上的日志区今天没有内容来源。
//! 5. Detached:`Job::create_detached` 与 `Guard::with_detached` 已实装,装配根从不请求
//!    ⇒ "不随百工关闭"的勾选框今天**不许出**(`bg-artifact/src/spec.rs:369-379` 同纪律)。
//! 6. 提权:`bg_win32::elevate` 的 `run_elevated`/`is_elevated` 装配根零消费点 —— 本家
//!    **与提权无关**(上游 asInvoker),所以那六条动作一条都不因此降级(任务书引擎事实 3)。
//! 7. 远程下载链:恒裸名资产与 `AssetRule::pick` 的"版本必须在名里"冲突(见 spec.rs 头注
//!    拦路石 2)+ v1.1.0~v1.5.0 的 `./` 根条目撞解包核的归零档(拦路石 3)⇒ 今天能把东西
//!    装进托管根的只有本地导入链(它不经过这两道)。

pub mod facts;
pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// piik:版本/落位/启停走引擎,服务型骨架的形态与缺口由本方言投影。
#[derive(Default)]
pub struct Piik {
    // Guard 由装配根持有;方言只给判据表(airsnip/flclash/mangodisk 同形态)
    _priv: (),
}

/// Spec 公开访问器(装配根/UI/测试单源,同 termora/mangodisk 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/piik_spec.rs` 用 `#[path]` 直编。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用,与其余各家的 `make_guard` 同形)。
/// **注意**:本家 args 带 `{port}/{config}/{logdir}`,光靠这一枚守卫会在
/// `Guard::start` 当场被拒(见头注接线点 2);要真启动请用 [`make_service_guard`]。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

/// **服务型专用守卫工厂**:把本家必需的两枚上下文灌进守卫 —— 端口基准 8787
/// (hanxi `instance/instance.go:19-21` DefaultPort)与托管数据目录
/// (hanxi `service.go:188-190` 的 `<数据根>/piik`,由调用方交出已展开的绝对路径)。
/// 两者就位后,引擎的试绑分配(`bg-process/src/ports.rs:44-52`,候选 ≤10、即绑即放、
/// **不落盘**)与占位符展开(`guard.rs:865-903`)即按上游定形产出
/// `--local --port <现场分配> --config <托管>/client.json --log-dir <托管>/logs`。
/// setter 自身零副作用(`guard.rs:155-167`),装配根接哪一处都由它自己决定。
pub fn make_service_guard(
    key: String,
    install_dir: std::path::PathBuf,
    data_dir: std::path::PathBuf,
) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
        .with_port_base(facts::DEFAULT_PORT)
        .with_data_dir(data_dir)
}

#[async_trait]
impl Module for Piik {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言面:**只投影判据,不新造行为**。每个键都指回 spec/facts 的同一份事实,
    /// 并如实带上 2026-12-06 的接线现状(缺口说成已接 = 档案 #32)。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // ── 形态定性:headless 服务的三条负裁决 ──
            // hanxi `service.go:6-32` 包注(服务型骨架负裁决清单)逐条落点:
            // 无窗/无托盘/无提权、OpenWindow 语义重定义为"用系统浏览器打开本机页"且
            // **绝不冷启动**(`models.go:41-43` 契约原文)、公网隧道由页面侧发起不代管
            // (`service.go:32-35`)、启动失败文案绝不指 WebView2(`:28-30` + `:754-758`)。
            "service.form" => Ok(json!({
                "headless": true,
                "window": "无自有窗口、无托盘、无 quit CLI(hanxi service.go:6-8;instance/prober.go:38-40)",
                "ui_owner": "系统浏览器里的 http://127.0.0.1:<port>/ 页面;开播/邀请/观众入会全在页内,百工只做版本/起停/状态/开页四件事(hanxi service.go:158-163)",
                "open_window_never_cold_starts": true,
                "tunnel_proxy": "不代管:不注入 --link 类参数,不提供一键开公网,只承担 JobObject 回收义务(hanxi service.go:32-35,905-923)",
                "failure_wording": "启动失败话术点名『进程异常退出/端口占用』,**绝不提 WebView2**(上游无此依赖,照抄 ccswitch 措辞即错:hanxi service.go:28-30,754-758)",
                "proof": "hanxi service.go:6-35,783-826; models.go:36-54; instance/prober.go:38-40",
            })),
            // ── 就绪档:双因子合取,进程活着单独不算成功 ──
            "ready.policy" => Ok(json!({
                "contract": "process_name(piik-app.exe) ∧ 分配端口回环 TCP 可连(hanxi instance/prober.go:69-72 readyFact)",
                "probe": spec::SPEC.process.ready_probe,
                "poll_ms": facts::READY_POLL_MS,
                "timeout_ms": facts::READY_TIMEOUT_MS,
                "dial_ms": facts::READY_DIAL_MS,
                "process_alive_alone_is_not_ready": true,
                "grandchildren_not_a_probe": "孙进程 piik-capture/cloudflared 是可选载荷,异名且不作存在性判据(hanxi instance/probe.go:8-12)",
                "engine_gap": "合取核在 bg-process/src/ready.rs:28-71,但装配根零 wait_ready 调用点 ⇒ 通用启动链今天把『进程在场』当 running(与本家判据相反,接线前不许说就绪已落地)",
                "proof": "hanxi instance/prober.go:65-72; service.go:76,750-758; bg-process/src/ready.rs; bg-app/src(2026-12-06 grep 零命中)",
            })),
            // ── 端口面:有界试绑 + 端口即互斥 + 不落盘 ──
            "port.policy" => Ok(json!({
                "base": facts::DEFAULT_PORT,
                "scan_limit": facts::PORT_SCAN_LIMIT,
                "unbounded_scan": "forbidden(有界红线:hanxi service.go:84-88;百工侧 bg-process/src/ports.rs:24,57 调用方抬高无效)",
                "bind_shape": "通配 bind(0.0.0.0) 即绑即放,与上游真实监听面一致;不开任何 SO_REUSEADDR 豁免(hanxi service.go:513-529;bg-process/src/ports.rs:26-31)",
                "persisted": false,
                "persist_reason": "端口是每次现场试绑的事实值,落盘反而制造『账上有值但已被他人占走』的假账(hanxi store.go:16-19;百工侧 allocated_port 只进内存 guard.rs:339)",
                "mutex_equivalent": "上游无 mutex、无 second-instance 协议,端口绑定即事实互斥(hanxi version/models.go:25-26;service.go:80-84)",
                "all_busy_wording": "10 口全占时报错点名『端口查杀』页(hanxi service.go:563-565;bg-process/src/ports.rs:75-88)",
                "toctou": "试绑到上游真 bind 之间存在被第三者抢走的窗口,**不做重试循环假装解决**;抢绑成立由上游 bind 失败→引擎落 failed→文案点名端口(hanxi service.go:543-552,557-560)",
                "proof": "hanxi instance/instance.go:19-21; service.go:80-88,513-566; store.go:9-19",
            })),
            // ── 停机链:stdin 信令(自有实例)与强杀(外部实例)是两条路 ──
            "quit.params" => Ok(json!({
                "channel": "stdin_line",
                "signal_bytes": ["0x0a"],
                "grace_ms": spec::SPEC.process.grace_ms,
                "settle_timeout_ms": spec::SPEC.process.settle_timeout_ms,
                "engine_default_grace_ms": 2000,
                "close_stdin_before_force": true,
                "success_proof": "生效确认 = 进程真的退出,不是写入返回成功(写失败不致命:hanxi instance/instance.go:433-449)",
                "stop_tier": "应用退出联动通道走立即强杀(不投信令、不耗宽限):hanxi service.go:991-1004 engine.Stop() 只在 followOnExit 开启时调用;Quit 与 Stop 二者幂等",
                "grandchildren": "cloudflared / piik-capture 只能由 JobObject 整树兜底回收,stdin 信令管不到它们(hanxi instance/prober.go:19-24;instance.go:461-480 killSequence)",
                "external_tier": "外部实例一律不越权终止,只回指引(hanxi service.go:873-892);百工侧的显式强杀走 terminate_external 那颗钮,而那颗钮对本家**没有优雅通道可承诺**(无窗无管道)⇒ 话术恒为『没有窗口可投、当场强杀』",
                "proof": "hanxi instance/instance.go:31-37,408-480,648-700 ; service.go:873-903,991-1004",
            })),
            // ── 数据账:改道三条 + 跨版本共享 + 不与上游共用 ──
            "data.ledger" => Ok(json!({
                "relocated": true,
                "via": "cli_flag(--config / --log-dir,hanxi service.go:33-41 的推翻性回填:上游有官方改道开关)",
                "managed_dir_token": spec::SPEC.config_dir,
                "config_file": facts::CONFIG_FILE_NAME,
                "log_dir_child": facts::LOG_DIR_NAME,
                "upstream_default": facts::UPSTREAM_DEFAULT_CONFIG,
                "shared_with_upstream": spec::SPEC.data_dir_shared_with_upstream,
                "version_bound": false,
                "version_bound_reason": "路径与 activeVersion 无关、跨版本共享;删版本不删数据(hanxi service.go:38-41;version/manager.go:346-352)",
                "visible_in_ledger": "服务型第一义务:改道之后路径必须账上可见(hanxi GetStatus 带 dataDir/configPath/logDir,service.go:641-660;MetaHints 第 6 条 :905-923)",
                "proof": "hanxi service.go:33-41,90-95,188-190,571-580,641-660; store.go:10-22",
            })),
            // ── 日志与安全面:机读前缀、口令脱敏、容量、消费点现状 ──
            "log.contract" => Ok(json!({
                "stdout_machine_prefixes": [
                    facts::MACHINE_ACCESS_PREFIX,
                    facts::MACHINE_PASSWORD_PREFIX,
                    facts::MACHINE_LAN_PREFIX,
                    facts::MACHINE_PUBLIC_PREFIX
                ],
                "no_browser_mark": facts::MACHINE_NO_BROWSER_MARK,
                "password_field": "只以 passwordSet 布尔出场:明文在解析处即弃,引擎类型层根本没有承载它的字段(hanxi models.go:21-29;instance/instance.go:92-94)",
                "log_line_mask": format!("{}{}", facts::MACHINE_PASSWORD_PREFIX, facts::SECRET_MASK_TAIL),
                "ring_capacity_lines": facts::LOG_RING_CAPACITY,
                "stderr": "错误全走 stderr,两路都进环形日志与事件(hanxi instance/prober.go:15-18;machine.go:11-19)",
                "engine_gap": "泵与脱敏钩子在 bg-process/src/logpump.rs,但装配根零 with_log_sink 消费点 ⇒ 今天屏上日志区无内容来源;本家不许拿『声明了 true』当『已接通』",
                "proof": "hanxi instance/machine.go:8-26,48-82; instance/instance.go:23-27,120-127,566-600",
            })),
            // ── 状态词表对照:上游五态与百工四档谱的差集(不许悄悄抹平) ──
            "instance.states" => Ok(json!({
                "upstream": facts::UPSTREAM_STATES,
                "quitting_tier": "永不到来:优雅停的收口相在引擎内部折并入 running,对外没有 quitting 档(hanxi instance/instance.go:44-60;models.go:44-47)",
                "baigong_lifecycle": ["absent", "stopped", "running", "external", "unknown"],
                "not_expressible": ["starting", "failed"],
                "gap_note": "bg_process::Lifecycle 没有 starting/failed 两档(hanxi 的 starting 是启动临界区、failed 是异常退出+退出码),百工侧 collapsed 成 running/stopped + 一条错误话术 ⇒ 『启动失败』与『已退出』在本家屏上不可分辨,是引擎档位缺口,不是声明漏填",
                "external_attribution": "外部甄别只用进程名单因子(外部实例端口不可知,无从拨测):hanxi instance/prober.go:49-54、instance.go:648-700;百工侧 external_pids 按 spec.process.exe 全名枚举(guard.rs:826-845)",
                "proof": "hanxi instance/instance.go:44-60,482-561; bg-process/src/status.rs:5-27",
            })),
            // ── 空闲语义(硬纪律 2 的投影位)──
            "idle.policy" => Ok(json!({
                "idle_policy": spec::SPEC.idle_policy,
                "idle_quit": "forbidden_by_product_ruling",
                "requires_window_closed": spec::SPEC.idle_requires_window_closed,
                "reason": "服务在跑就有会话价值:闲置 ≠ 可杀 —— 公网/局域网邀请链接随时可能有人正连着,空闲杀服务是一次无告知的断服(hanxi service.go:22-24 包注,rustdesk/subnetdesk 同族裁决)。activate 只起外部实例感知轮询,明写『本模块无空闲退出巡检』(:234-260)",
                "not_the_reason": "绝不是『因为它没有窗口』——无窗即空闲是 MODULES.md §5 headless 行点名的反面教材;有窗的 GUI 也可能正持有会话,无窗的服务也可能真的闲",
                "switch_kept": "followOnExit(随宿主退出)开关保留,默认 false=服务独立运行(hanxi store.go:27;service.go:740,991-1004)——那是生命周期联动,不是空闲巡检",
                "proof": "hanxi service.go:22-24,234-260; store.go:10-27",
            })),
            // ── 版本面三条:信任根、下限闸、雷达退订 ──
            "version.contract" => Ok(json!({
                "asset": facts::ASSET_NAME,
                "asset_shape": "恒裸名、不含版本段(hanxi remote.go:39-42,197-206;实测 53 release 里 51 条带它,缺的两条正是低于下限的 v1.0.0/v1.0.1)",
                "not_selected": format!("同发布的 piik-<shortsha>{} 附件(内含 piik-server.exe)与裸名精确比对天然不匹配(hanxi version/models.go:22-24)", facts::RUNTIME_ASSET_MARK),
                "trust_root": "GitHub API 资产 digest(剥 sha256: 前缀)是唯一信任根;上游 .sha256 sidecar 自 v1.2.0 停发,任何校验链不得依赖(hanxi remote.go:54-56,244-246,297;version/models.go:9-11)",
                "digest_coverage_measured": "2026-12-06 实测 53 条 release 的**全部**资产都带 sha256: digest(缺摘要条目数 = 0)⇒ 本家不因摘要缺席降级",
                "floor": facts::MIN_HOSTED_VERSION,
                "floor_axis": "功能轴:更早版本无机读模式,装了起不来(宁拒不猜);出局只在列表层,导入链与 Start 链不查(hanxi importlocal.go:25-35;service.go:726-746)",
                "radar": "opt_out(有版本列表但不进『可用更新』):上游日更风暴 + 钉版本手动追,红点每天重亮即轰炸(hanxi module.go:6-13 产品裁决,后人勿补接线)",
                "blocker_asset_name": "pick 要求版本段出现在资产名里(bg-artifact/src/spec.rs:150-168)⇒ 远程下载链今天必回『无匹配资产』;解法归引擎按裸名分档,不由模块改假名",
                "blocker_zip_shape": "v1.1.0~v1.5.0 的包带目录条目 ./ ,解包核归一为空串判 ZipSlip 整包拒(unpack.rs:236-274)⇒ 那 8 版即使越过上一条仍装不上;不改 min_version(功能轴 ≠ 工具轴)",
                "proof": "hanxi version/remote.go:27-60,244-271; models.go:5-27; manager.go:19-76; importlocal.go:16-35",
            })),
            // ── 提权档现状口径(任务书引擎事实 3 的反向核对)──
            // 本家是"根本不需要提权",不是"需要但没接线":manifest asInvoker,
            // hanxi 明令三重契约(740/elevateHint/ElevateRestart)一律不接线
            // (`service.go:26-28`、`version/models.go:25`)。
            // ⇒ 装配根 run_elevated/is_elevated 零消费点对本家**不构成任何动作的降级理由**
            //   (判据是"这条动作的实现面在不在",六条动作的 served 各自独立取证);
            // 与 install_channel.requires_elevation(装这一步)是两条轴,本家两条同侧为 false,
            // 各记各的,不混登(spec.rs::install_channel 注 + bg-artifact/src/spec.rs:927-940)。
            "elevate.contract" => Ok(json!({
                "required": false,
                "manifest": "asInvoker(hanxi version/models.go:25-27、service.go:26-28 原文)",
                "wired": false,
                "install_step_elevation": spec::SPEC.install_channel.requires_elevation(),
                "side_effects": "全程不碰防火墙规则、不写系统服务、不代弹 UAC(hanxi service.go:30-32;上游 0.0.0.0 监听是产品用法,披露在 MetaHints 第 2 条)",
                "forbidden_phrases": ["需要管理员权限", "已为你提权", "提权后重试"],
                "not_blocked_by_unwired_elevation": true,
                "proof": "hanxi service.go:26-32; version/models.go:25-27; crates/bg-app/src grep run_elevated|is_elevated 零命中(2026-12-06)",
            })),
            other => Err(format!("unknown piik dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, Piik);
