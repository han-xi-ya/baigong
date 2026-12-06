//! markeron —— 方言层:通用面（列表/下载校验/解包落位/账本/启停）全部复用
//! bg-artifact + bg-process 引擎，本文件只做**判据表的对外投影**与**信使接缝**:
//! 每个 rpc 方法返回的都是 spec 字段或 `文件:行` 实证的事实，不新造行为、
//! 不自抄常数（单源纪律:判据住 [`facts`]，数值与词表一律从那里读）。
//!
//! # 本文件唯一的"活逻辑":信使接缝（红线 2）
//! 切换标注的执行件是「**不受治理的一次性拉起**」（不 Wait / 不进 Job / 立即 Release，
//! hanxi `instance/messenger.go:12-18`）。**2026-12-07 04:5x 主会话已接**：引擎件 =
//! `bg_process::messenger::spawn_untracked`（不挂起、不进 Job、句柄立即 drop），
//! 装配根 `bootstrap::MarkerMessengerView` + `wire_native` 注入，exe 由 `Command::Module`
//! 补进 args。接线之前这里是实测的零消费点（见 `facts::WIRING_MEASURED_CMD` 留档），
//! 接缝形状没改过一行 —— 本层按 wsl/portkill 的形制留接缝:
//! - [`MarkerMessenger`] = 装配根实现的注入位（[`set_messenger`] / [`has_messenger`]）;
//! - 未注入 ⇒ [`Engine::reply`] 走**缺件档**，话术点名缺哪一枚、且全文不出现任何
//!   完成断言（判据 `toggle_without_seam_never_claims_completion`）;
//! - 已注入 ⇒ 回执只说"已拉起"，`confirmed:false`、outcome 归装配根（判据
//!   `toggle_with_seam_still_claims_only_delivery`）。
//!
//! # 三条不许越过的线
//! 1. **不碰 bg-win32/bg-process**:缺的引擎件写进交付汇报 R 条目，由主会话代做;
//! 2. **不产 outcome / 不持 drawing 账**:三档 outcome 与奇偶账都在装配根
//!    （`facts::OUTCOME_OWNER`），方言只出词表与自曝形状;
//! 3. **预算口径**:xtask dialect 闸只数本文件（`xtask/src/gate.rs:48` `DIALECT_CAP = 300`），
//!    `spec.rs`/`facts.rs` 不计，超了就拆子文件，绝不删判据注释凑数。

use std::path::Path;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

pub mod facts;
pub mod spec;

/// Spec 公开访问器（装配根/UI/测试单源，同 bcu/airsnip/ccswitch 形态）。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// 信使接缝（装配根实现）。语义逐字对 hanxi `instance/messenger.go:19-27`:
/// 拉起 `exe` 同路径的第二个实例，**不 Wait、不进 Job、句柄立即放掉**，
/// WM_COPYDATA 那一跳由 MarkerOn 自己的单实例协议完成。
///
/// 契约（判据 `seam_contract_keeps_the_three_rules`）:
/// - `Ok(())` 只等于「信使进程拉起来了」，**不等于**标注已切换、也不等于主实例收到了帧
///   （上游侧 5s 自退 / 挂死场 8s 接管，`facts::UPSTREAM_*` 四枚超时）;
/// - `Err(原因)` = 拉起失败（hanxi `:22-24` 的 `cmd.Start()` 失败即回错），
///   原因原文搬运，不许折叠成"已投递";
/// - 实现方**不得** Wait/取 exit code/把进程 assign 进托管 Job（那会拖慢链路最长 8s，
///   hanxi 原注明令"请勿好心改成 Wait"）。
pub trait MarkerMessenger: Send + Sync {
    fn spawn_second_instance(&self, exe: &Path) -> Result<(), String>;
}

/// 注入位（OnceLock:重复注入不静默换件，sysinfo/portkill/wsl 同形制）。
static MESSENGER: OnceLock<Arc<dyn MarkerMessenger>> = OnceLock::new();

/// 装配根注入接缝（`true` = 本次生效）。
pub fn set_messenger(m: Arc<dyn MarkerMessenger>) -> bool {
    MESSENGER.set(m).is_ok()
}

/// 信使接缝是否已接线（UI 判灰这颗钮的实况位；启动路径注上即为 true，
/// 非 Windows 或漏注入时回执走缺件档，声明面 `served` 不跟着抖位）。
pub fn has_messenger() -> bool {
    MESSENGER.get().is_some()
}

/// 显式持有接缝，判据同测"已接/未接"两路（portkill::Engine 同式;静态位只服务生产路径）。
pub struct Engine {
    messenger: Option<Arc<dyn MarkerMessenger>>,
}

impl Engine {
    /// 生产路径:从静态注入位现取。
    pub fn from_statics() -> Self {
        Self {
            messenger: MESSENGER.get().cloned(),
        }
    }

    /// 判据/装配根用:直接给接缝（绕开静态位，测试之间不互相污染 OnceLock）。
    pub fn with_messenger(messenger: Option<Arc<dyn MarkerMessenger>>) -> Self {
        Self { messenger }
    }

    pub fn has_messenger(&self) -> bool {
        self.messenger.is_some()
    }

    /// 一次方言调用。全部方法只投影 [`facts`] 与 `spec` 的实证值;
    /// 唯一会走到接缝的是 `"messenger.toggle"`，未接线即缺件档（零副作用）。
    pub fn reply(&self, method: &str, args: &Value) -> Result<Value, String> {
        let state = args
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        match method {
            // ── 信使面 ──
            "messenger.contract" => Ok(json!({
                "declared": "SecondInstance",
                "declared_note": facts::DIRECT_FRAME_ROUTE_NOTE,
                "lifecycle": facts::MESSENGER_LIFECYCLE,
                "no_window_intervention": facts::NO_WINDOW_INTERVENTION_PROOF,
                "wired": self.has_messenger(),
                "missing": facts::MESSENGER_MISSING,
                "engine_ready": facts::ENGINE_READY,
                "measured": { "at": facts::WIRING_MEASURED_AT, "cmd": facts::WIRING_MEASURED_CMD },
                "forbidden_phrases": facts::FORBIDDEN_TOGGLE_CLAIMS,
                "proof": "hanxi instance/messenger.go:9-27；instance/instance.go:11-15、:146-148",
            })),
            "messenger.toggle" => Ok(self.toggle(state, args)),
            "messenger.identity" => Ok(json!({
                "identifier": facts::UPSTREAM_IDENTIFIER,
                "mutex": facts::SINGLE_INSTANCE_MUTEX,
                "message_class": facts::MESSAGE_WINDOW_CLASS,
                "message_window": facts::MESSAGE_WINDOW_TITLE,
                "gate_mutex": facts::UPSTREAM_GATE_MUTEX,
                "dw_data": facts::SI_DW_DATA,
                "payload_shape": facts::COPYDATA_PAYLOAD_SHAPE,
                "timeouts_ms": [
                    facts::UPSTREAM_NOTIFY_TIMEOUT_MS,
                    facts::UPSTREAM_MAIN_ACK_TIMEOUT_MS,
                    facts::UPSTREAM_GATE_TIMEOUT_MS,
                    facts::UPSTREAM_MUTEX_ACQUIRE_TIMEOUT_MS
                ],
                "namespace": "session-local（裸名 CreateMutexW，无 Global\\ 前缀）",
                "proof": "ifer47/markeron src-tauri/src/single_instance_win.rs:52、:54、:57、:59、:61、:137-143；tauri.conf.json identifier；hanxi instance/prober.go:5-8",
            })),
            // ── 版本面与取包闸（声明面的对外投影 + 实测账） ──
            "install.contract" => Ok(json!({
                "asset_pattern": s_asset_pattern(),
                "asset_suffix": facts::ASSET_SUFFIX,
                "bare_name_form": false,
                "bare_name_why": "实测 83/83 条便携资产名都带版本段（裸名 0 条）⇒ 摘掉「版本必须在名里」这道硬门没有依据",
                "digest_gate": { "required": spec::SPEC.require_official_digest, "proof": facts::DIGEST_GATE_PROOF },
                "layout_gate": { "anchor": spec::SPEC.layout.anchor, "required": spec::SPEC.layout.required, "anchor_at_root": spec::SPEC.layout.anchor_at_root, "proof": facts::LAYOUT_PROOF },
                "tree_prefix": spec::SPEC.layout.tree_prefix,
                "feed_window": { "hanxi": facts::MEASURED_HANXI_WINDOW_ROWS, "engine": facts::MEASURED_RELEASE_ROWS, "proof": facts::FEED_WINDOW_PROOF },
                "measured": {
                    "releases": facts::MEASURED_RELEASE_ROWS,
                    "prerelease": facts::MEASURED_PRERELEASE_ROWS,
                    "portable_rows": facts::MEASURED_PORTABLE_ROWS,
                    "portable_with_digest": facts::MEASURED_PORTABLE_WITH_DIGEST,
                    "zip_sha256": facts::MEASURED_ZIP_SHA256,
                    "zip_bytes": facts::MEASURED_ZIP_BYTES,
                    "license": facts::UPSTREAM_LICENSE
                },
                "tag_gate_gap": facts::TAG_GATE_GAP,
                "mirrors": { "download": facts::HANXI_DOWNLOAD_MIRRORS, "api": facts::HANXI_API_MIRRORS, "proof": facts::MIRROR_PROOF },
                "runtime_prereq": facts::RUNTIME_PREREQ,
                "proof": "hanxi version/downloader.go:21-23、:43-44、:115-136；version/manager.go:22-28；spec.rs 的 asset/layout/update 三面",
            })),
            // ── 推算位与词表 ──
            "drawing.contract" => Ok(json!({
                "report": facts::drawing_report(state, args.get("drawing").and_then(Value::as_bool)),
                "parity_rule": "仅自有 running 实例翻奇偶（hanxi instance.go:160-162）；其余档不动账",
                "initial": "新进程初始 Hidden（instance.go:118-119）",
                "reset": "stopped/external 归 false（instance.go:218-224）",
                "forbidden_phrases": facts::FORBIDDEN_MEASURED_CLAIMS,
                "proof": facts::DRAWING_PROOF,
            })),
            "state.table" => Ok(json!({
                "states": facts::STATES,
                "stopping": { "folded_into": facts::STOPPING_FOLDS_INTO, "proof": facts::STOPPING_PROOF },
                "snapshot_fields": facts::SNAPSHOT_FIELDS,
                "external_probe": "命名互斥体在场（prober.go:5-8；probe_windows.go:20-27 只申请 SYNCHRONIZE）",
                "proof": "hanxi instance/instance.go:33-55、:218-247、:249-271",
            })),
            "outcome.table" => Ok(json!({
                "outcomes": facts::OUTCOMES,
                "semantics": facts::OUTCOME_SEMANTICS,
                "owner": facts::OUTCOME_OWNER,
                "start_does_not_annotate": facts::START_DOES_NOT_ANNOTATE,
                "external_needs_installed_exe": facts::EXTERNAL_NEEDS_ANY_INSTALLED_EXE,
                "proof": "hanxi models.go:6；service.go:343-352、:354-363、:365-386",
            })),
            // ── 停止与外部实例纪律 ──
            "stop.contract" => Ok(json!({
                "outcome": facts::stop_outcome(state),
                "grace_ms": facts::STOP_GRACE_MS,
                "job": facts::JOB_SEMANTICS,
                "external": { "guidance": facts::EXTERNAL_GUIDANCE, "proof": facts::EXTERNAL_STOP_IS_NOOP },
                "forbidden_phrases": facts::FORBIDDEN_EXTERNAL_KILL_CLAIMS,
                "proof": facts::STOP_PROOF,
            })),
            "lifecycle.timings" => Ok(json!({
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "settle_delay_ms": facts::SETTLE_DELAY_MS,
                "settle_why": "互斥体就绪 → WM_COPYDATA 消息窗口注册完毕的缓冲，之后信使才可靠（service.go:28 原注）",
                "external_watch_ms": facts::WATCH_INTERVAL_MS,
                "probe_poll_ms": facts::PROBE_POLL_MS,
                "fetch_budget_ms": facts::FETCH_BUDGET_MS,
                "follow_on_exit_default": facts::FOLLOW_ON_EXIT_DEFAULT,
                "ready_message": facts::READY_TIMEOUT_MESSAGE,
                "abnormal_exit_message": facts::ABNORMAL_EXIT_MESSAGE,
                "runtime_prereq": facts::RUNTIME_PREREQ,
                "proof": "hanxi service.go:27（readyTimeout 20s）、service.go:28（settleDelay 800ms）、service.go:29（watchInterval 5s）、:355-358（running 档补缓冲）、:373-378（就绪超时话术）；probe_windows.go:29-41（100ms 一拍 + 末位复探）；version/manager.go:28（fetchBudget）",
            })),
            // ── 数据落点（卸载话术的证据面） ──
            "data.contract" => Ok(json!({
                "dir": facts::DATA_DIR_NAME,
                "relative_to": "托管版本目录（exe 同目录）",
                "portable_mark": facts::PORTABLE_MARK,
                "measured_from": facts::DATA_LAYOUT_PROOF,
                "upstream_update_advice": "覆盖 MarkerOn.exe、保留 data\\（README 第 6 条）——与百工的版本隔离落位冲突，属机主裁决项",
                "ledger_file": facts::LEDGER_FILE,
                "ledger_keys": facts::LEDGER_KEYS,
                "ledger_proof": facts::LEDGER_PROOF,
                "shared_with_upstream": spec::SPEC.data_dir_shared_with_upstream,
                "escape_hatch": "open_dir（百工新增，hanxi 侧无 open_config_dir RPC）",
            })),
            other => Err(format!("unknown markeron dialect method: {other}")),
        }
    }

    /// 信使执行的唯一路:接缝在位与否 → 三档回执（缺件 / 已拉起 / 拉起失败）。
    /// 档名取 `stage` 域 `unwired|issued|refused`（与 outcome 三档**分家**:
    /// 前者是接线态+投递事实，后者是装配根的语义账，见 `facts::OUTCOME_OWNER`）。
    fn toggle(&self, state: &str, args: &Value) -> Value {
        let Some(m) = self.messenger.as_ref() else {
            return facts::toggle_unwired();
        };
        let Some(exe) = args.get("exe").and_then(Value::as_str) else {
            // 已接线但调用方没给 exe:这是调用契约缺失，如实拒，不猜路径
            return facts::toggle_failed("调用方未提供信使 exe（托管实例路径归装配根）");
        };
        match m.spawn_second_instance(Path::new(exe)) {
            Ok(()) => facts::toggle_issued(state),
            Err(cause) => facts::toggle_failed(&cause),
        }
    }
}

/// markeron 托管模块:声明面在 `spec.rs`，方言只补判据投影与信使接缝。
#[derive(Default)]
pub struct Markeron {
    // Guard 由装配根持有;方言只给判据表与接缝（airsnip/ccswitch/rufus 同形态）
    _priv: (),
}

#[async_trait]
impl Module for Markeron {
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
        Ok(Engine::from_statics().reply(method, &args)?)
    }
}

/// 取包闸的 glob 字面量（`install.contract` 投影用；单源仍是 `spec::SPEC.asset`）。
fn s_asset_pattern() -> String {
    use bg_artifact::spec::AssetRule;
    match &spec::SPEC.asset {
        AssetRule::PortableZip { pattern } | AssetRule::PortableZipBareName { pattern } => {
            pattern.clone()
        }
        other => format!("{other:?}"),
    }
}

crate::register_module!(spec::ENTRY, Markeron);
