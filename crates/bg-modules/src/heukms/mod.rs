//! heukms —— 方言层:通用面(列表/下载校验/落位账本/启停/唤窗)全部复用
//! bg-artifact + bg-process 引擎,本文件只做**判据表的对外投影**:每个 rpc 方法
//! 返回的都是 spec 字段或 `文件:行` 实证的事实,不新造行为、不自抄常数(单源纪律:判据住 [`facts`])。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— hanxi 一手行号、GitHub API 实测台账(55 条 release/10 条可安装行)、
//!   许可证取证四件套、红线词表、引擎缺口账、纯函数判据核。
//! - `spec.rs`  —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"。
//! - 本文件   —— Module 契约与 RPC 骨架 + 装配根现状对账(谁接了、谁没接、为什么)。
//!
//! **预算口径**:xtask dialect 闸只数**本文件**的行数(`xtask/src/gate.rs::DIALECT_CAP` = 300),
//! `spec.rs`/`facts.rs` 不计;超了就再拆子文件,绝不删判据注释凑数。
//!
//! # 本模块的四条红线(逐条一手出处)
//! 1. **不代跑激活** —— hanxi `module.go:4-5` 机主拍板"纯托管":激活动作全在 HEU
//!    自有窗口里完成。动作 id 零激活动词、话术零"已激活/替你激活/一键激活"式承诺,
//!    判据三层扫描(词表 `facts::FORBIDDEN_ACTIVATION_CLAIMS`)。
//! 2. **远程解包链按缺件登记** —— 发行资产是 RAR5 而引擎无解包器
//!    (`tree.rs:254-255` 直接 Err;`unpack.rs:280-284` 桩;依赖归 **D65 待裁**)。
//!    声明面写真实形状(PortableRar5 + GitHub 源),缺口逐条进 `facts::ENGINE_GAPS`
//!    并由 `feed.contract` 原样下发(照 guoheview 先例;判据
//!    `engine_gap_ledger_records_every_blocker`)。**本层不碰任何 Cargo.toml、不写解包器。**
//! 3. **许可证单独裁** —— 上游**无 LICENSE**(取证四件套见 `facts::LICENSE_EVIDENCE`),
//!    屏面只许陈述事实与待裁状态,不许抹成开源/可自由分发(词表
//!    `facts::FORBIDDEN_LICENSE_WHITWASH_CLAIMS`;裁决三问归机主)。
//! 4. **默认隐藏走 ENTRY.hidden** —— D6 + `registry.rs:24` 在册证据;
//!    `Quirks::HIDDEN_DEFAULT` 零消费点,**不置**(置了只是装饰数据,判据反而不许钉它)。
//!
//! **为什么没有 mod 级接缝(set_source 之类)**:本家是 Hosted 形态,取数/执行件全在
//! 装配根引擎面;方言只交判据,今天没有任何 IO 需要注入。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

pub mod facts;
pub mod spec;

/// Spec 公开访问器(装配根/UI/测试单源,同 quicklook/ccswitch/bcu/guoheview 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/heukms_spec.rs` 用 `#[path]` 直编
/// `mod.rs`(连带 facts/spec 两份),判据一字不改。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// 判据表引用(rpc 内部对账用;单源仍是 `spec::SPEC`,这里只是解 LazyLock)。
fn sp() -> &'static Spec {
    &spec::SPEC
}

#[derive(Default)]
pub struct HeuKms {
    // Guard 由装配根持有;方言只给判据表(airsnip/ccswitch/guoheview 同形态)
    _priv: (),
}

#[async_trait]
impl Module for HeuKms {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC 骨架。命名对齐 hanxi 后端方法(`heukms/service.go` 的 RPC 导出面),
    /// **只有纯判据可以直接服务**;凡要碰进程/磁盘/网络的都归装配根引擎面
    /// (启停唤窗 `HostedCommand::{Start,Stop,Activate}`、装卸 `Install/Uninstall`、
    /// 导入 `"import_local"` handler),本层不开第二套"看起来会响应"的方法(档案 #32)。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // 第一号红线:激活归 HEU 自己的窗口,百工不代跑也不代宣。
            "activation.note" => Ok(json!({
                "ran_by_baigong": false,
                "contract": "收纳 + 托管启停 + 唤窗 + 版本/目录;激活动作全部在 HEU KMS 自有窗口内完成",
                "hanxi_evidence": "module.go:4-5 机主拍板「纯托管:不移植任何上游能力」",
                "action_ids": sp().actions.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
                "forbidden_phrases": facts::FORBIDDEN_ACTIVATION_CLAIMS,
                "forbidden_ids": facts::FORBIDDEN_ACTIVATION_ACTION_IDS,
                "proof": "hanxi module.go:4-5;tests/heukms_spec.rs 三层扫描",
            })),
            // 上游协议形制 + **缺口账原样下发**(单源,不在方言里抄第二份)。
            "feed.contract" => Ok(json!({
                "kind": "GitHub Releases(zbezj/HEU_KMS_Activator,引擎已接线的现实通路)",
                "api": facts::RELEASE_API,
                "repo": facts::REPO_URL,
                "releases_total_measured": facts::MEASURED_RELEASE_TOTAL,
                "installable_rows_measured": facts::INSTALLABLE_TAGS.len(),
                "installable_tags": facts::INSTALLABLE_TAGS,
                "entry_gates": facts::ENTRY_GATES,
                "tag_shape": facts::TAG_SHAPE,
                "digest_prefix": facts::DIGEST_PREFIX,
                "cache_ttl_ms": facts::FEED_CACHE_TTL_MS,
                "generations": facts::RELEASE_GENERATIONS,
                "engine_gaps": facts::ENGINE_GAPS,
                "proof": "hanxi version/remote.go:23-50/:174-196;2026-12-07 API 实测",
            })),
            // 交付形制与完整性链:恒 .rar、iso 不碰、解包闸门数值。
            "asset.contract" => Ok(json!({
                "pattern": facts::RAR_PATTERN,
                "ext_rule": "hanxi findHostedAsset 只认后缀 .rar(remote.go:119-131);iso/zip 一律不收",
                "asset_name_shape": facts::ASSET_NAME_SHAPE,
                "measured_latest": {
                    "tag": facts::MEASURED_LATEST,
                    "rar": facts::MEASURED_LATEST_RAR,
                    "rar_bytes": facts::MEASURED_LATEST_RAR_BYTES,
                    "rar_sha256": facts::MEASURED_LATEST_RAR_SHA256,
                    "iso": facts::MEASURED_LATEST_ISO,
                    "iso_bytes": facts::MEASURED_LATEST_ISO_BYTES,
                    "published": facts::MEASURED_LATEST_PUBLISHED,
                },
                "iso_policy": facts::ISO_NEVER_PARSED,
                "rar_not_encrypted": facts::RAR_NOT_ENCRYPTED,
                "unpack_gates": facts::RAR_LAYOUT_MEASURED,
                "digest_grade_in_baigong": "GitHub digest 恒 sha256 ⇒ Official(releaseinfo.rs:398),\
                                            require_official_digest=true 与 hanxi 入列闸 ④ 同集(判据复算)",
                "proof": "hanxi version/models.go:7-30、remote.go:119-131/:194-196;S3.md:22-33",
            })),
            // 两条落位链的**可用性如实**(逐条对引擎消费点)。
            "install.contract" => Ok(json!({
                "remote_install_today": "不可用:列表✓ 下载✓ 官方摘要核验✓ → **解包 ✗**(tree.rs:254-255 对 PortableRar5 返回 Err,D65 待裁)",
                "local_import_today": "部分可用:handler✓(bootstrap.rs:701→importctl);引擎认锚点**全等名**,与声明名同制的当前版本目录可入,其余版本被整名闸如实拒入(缺动态锚点,非静默失败)",
                "anchor_shape": "包内主 exe 名随版本漂移 HEU_KMS_Activator_v<version>.exe(manager.go:24-27、S3.md:25);65.0.1 包内逐字未取证(未下载包)",
                "hanxi_health_gates": facts::HANXI_INSTALLED_HEALTH_GATES,
                "baigong_gate_gaps": "核账(FileVersion)与身份(FileDescription)两闸在已装扫描零消费点——见缺口账第 3 条",
                "journal_steps": facts::INSTALL_JOURNAL_STEPS,
                "progress_stages": facts::PROGRESS_STAGES,
                "refusal_when_running": facts::IMPORT_REFUSES_WHEN_RUNNING,
                "nothing_installed_note": facts::NOTHING_INSTALLED_NOTE,
                "download_miss_note": facts::DOWNLOAD_MISS_DIRECTS_IMPORT,
                "proof": "hanxi service.go:148/:155/:282/:303、manager.go:122-152/:215/:338-346;本仓 tree.rs:254、importctl.rs:440-531",
            })),
            // 启停/唤窗契约:四档回执词表 + 740 三重通道现状 + 越权边界。
            "control.contract" => Ok(json!({
                "states": facts::STATE_VOCABULARY,
                "open_window_actions": facts::CONTROL_OUTCOME_ACTIONS,
                "outcome_keys": facts::CONTROL_OUTCOME_KEYS,
                "quit_keys": facts::QUIT_OUTCOME_KEYS,
                "quit_external_policy": facts::QUIT_EXTERNAL_MESSAGE,
                "manifest": "requireAdministrator(PE 资源 MANIFEST/1/2052 实证,prober.go:21-23)⇒ 未提权拉起直得 740 且不代弹 UAC",
                "elevate_hint_contract": facts::ELEVATE_HINT_CONTAINS_ADMIN,
                "baigong_elevation_channel": "未接线:bg_win32::elevate 零消费点,无 ElevateRestart 等价物(bcu 同口径先例)⇒ open_window 整体 Unwired",
                "spawn_error_740_mapping": "bg-process/src/guard.rs:905-917(文案含「管理员」)",
                "ready_factor": facts::READY_FACTOR,
                "window_ops": facts::NO_MESSENGER_NO_MUTEX,
                "uipi_note": facts::UIPI_EXTERNAL_NOTE,
                "tray": "负裁决:Capabilities 无 tray-commands(module.go:93-101,一次性操作工具)",
                "proof": "hanxi models.go:3-15、service.go:27-28/:380-431、instance/*.go;guard.rs:905-917",
            })),
            // 生命周期节奏:数值单源在 facts,本处只做对外投影 + 接线现状。
            "lifecycle.timings" => Ok(json!({
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "external_watch_ms": facts::EXTERNAL_WATCH_INTERVAL_MS,
                "close_grace_ms": facts::CLOSE_GRACE_MS,
                "close_grace_equals_engine_default": true,
                "wm_close": facts::WM_CLOSE,
                "download_budget_ms": facts::DOWNLOAD_BUDGET_MS,
                "feed_cache_ttl_ms": facts::FEED_CACHE_TTL_MS,
                "store": { "file": facts::STORE_FILE, "keys": facts::STORE_KEYS },
                "version_normalize": facts::VERSION_NORMALIZE_RULE,
                "imported_rank_floor": "imported- 兜底目录排序恒沉底(service.go:504-522),核 = facts::imported_rank",
                "idle": "Never:一次性操作程序,空闲即退语义不成立(service.go:43-44)",
                "follow_on_exit_default": facts::FOLLOW_ON_EXIT_DEFAULT,
                "detached_authorization": "process.detached_ok=true(store.go:22 默认 false ⇒ Detached=true,service.go:403);装配根 with_detached 零调用点 ⇒「随不随百工关」今天做不到,话术不许承诺",
                "upstream_config": facts::ZERO_UPSTREAM_INTERVENTION,
                "proof": "hanxi service.go:27-28/:97-118/:403/:504-522、store.go:11-27、instance/instance.go:27-29",
            })),
            // 许可证与托管边界:取证事实 + 待裁三问(裁决不归本层)。
            "license.note" => Ok(json!({
                "upstream": "闭源(源码未公开)工具;主程序无代码签名(hanxi module.go:20-21)",
                "license_file": "无 LICENSE:license 字段 null、/license 端点 404、master 根仅两 PDF+19B README(原文只有标题)",
                "license_evidence": facts::LICENSE_EVIDENCE,
                "unverified": facts::LICENSE_PDF_UNVERIFIED,
                "not_redistributed": "百工不分发上游代码与包文件;托管 = 代下载官方发布物(若裁可)或仅收纳机主已有副本",
                "antivirus_note": facts::UPSTREAM_RISK_NOTE,
                "pending_decision": facts::LICENSE_PENDING_DECISION,
                "pending_refs": "DECISIONS.md D56:290、MODULES.md:978、D31 图标红线(registry.rs:195/362)",
                "forbidden_phrases": facts::FORBIDDEN_LICENSE_WHITWASH_CLAIMS,
                "proof": "2026-12-07 GitHub API/contents/raw README 复核 + hanxi prober.go:9/module.go:20-21",
            })),
            other => Err(format!("unknown heukms dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, HeuKms);
