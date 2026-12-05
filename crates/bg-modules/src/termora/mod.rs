//! termora —— 方言层:启停/装卸/落位/雷达全走 bg-artifact + bg-process 引擎通用面,
//! 本文件只做**判据表的对外投影**:每个 rpc 方法返回的都是 `facts.rs`/`spec.rs` 的
//! 既有事实(带出处),不写第二份判据(档案 #2)。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 常量与纯判据:资产形制、tag 形状闸、包装层/锚点关系、互斥体、
//!   宽限与就绪预算、数据模式路径形制、凭据红线词表。逐条一手出处(hanxi 行号+上游实测)。
//! - `spec.rs` —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"
//!   (tree_prefix 不带下划线、anchor_at_root=false 的解套档、无 open_window 钮、
//!   config_dir 留空四大件都在那里)。
//! - 本文件 —— Module 契约与 rpc 投影,**不写判据**。
//!
//! **预算口径**:xtask dialect 闸只数本文件行数(≤300,`xtask/src/gate.rs:39`);
//! 超了拆子文件,**绝不删判据注释凑数**。
//!
//! **凭据红线(机主裁决,本模块第一纪律)**:密码/token/私钥不许明文进百工的账本或
//! 下发 JSON。实证(facts::CREDENTIAL_DB_NOTE):它们全部住在 Termora 自有数据根的
//! `config/termora.db`(SQLite,本机只读取证:tb_data 的 Host/KeyPair 行、
//! tb_unsafe_setting 的 __DB_PASSWORD/__DB_SALT 列)与 `known_hosts` 里——**百工碰的
//! 只有路径,永不读文件内容**;判据钉在 `tests/termora_spec.rs::no_credential_fields_anywhere`
//! 与账本 `Meta` 字段谱。后人若给本模块加 rpc,**不许回显该库的任何字节**。
//!
//! **接线点清单(2026-12-06 实测,谁挡在哪)**
//! 1. `pub mod termora;` 注册行由**主会话代改**(lib.rs/registry.rs 不归本波)。
//! 2. 唤窗首选通道 = 信使 tick(`Messenger::SecondInstance`):**装配根零消费点**
//!    (bootstrap/importctl/guard 只认 WinCommand 档,grep 实测)⇒ 今天唤窗走通用
//!    「唤窗」钮(类型化 Activate → focus_for_pid,hanxi 同族降级档);tick 接线
//!    需要 spawn+release 通道(勿 Wait、勿进 Job,hanxi instance.go:286-299 纪律)。
//! 3. 数据模式开关(Get/SetPortableData 的等价钮):引擎 `data_relocate` 位**零消费点**
//!    ⇒ 本轮**不出钮**,判据只在下方 rpc 投影;接线方落地时按 spec 声明补钮+话术。
//! 4. 就绪互斥体因子:ReadyProbe 装不下(spec 留 None),bg-win32 的 OpenMutex 面
//!    今天未提供(process.rs:314 注「OpenMutex 放行与否无实证,弃」)⇒ 引擎 None 档
//!    按"本代 spawn 过即账",差异如实记在 spec.rs::process.ready_probe 注。
//! 5. `config_dir` 记号词汇表没有 `%USERPROFILE%`(host_view.rs:544-558)⇒
//!    「打开数据目录」钮缺席是**记号缺口**不是产品裁决,契约项已报主会话。

pub mod facts;
pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// termora:版本面与进程面走引擎,数据模式/凭据红线/信使现状由本方言注出。
#[derive(Default)]
pub struct Termora {
    // 引擎接线后 Guard 由装配根持有;方言只给判据表(同 airsnip/flclash 形态)
    _priv: (),
}

/// Spec 公开访问器(装配根/UI/测试单源,同 airsnip/flclash/bcu 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/termora_spec.rs` 用 `#[path]` 直编。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):落位根 → 托管守卫(唤窗/探活/Job 兜底全走引擎通用面;
/// grace 档位单源 spec.process.grace_ms = Some(5000),方言不自带第二个常数)。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

#[async_trait]
impl Module for Termora {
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
            // 唤窗判据表:running/external 首选=信使 tick(上游单实例激活通道,
            // 自有/外部通用,hanxi service.go:340-374);降级=PID 直唤(引擎今天已有,
            // Guard::activate → focus_for_pid「可见+标题非空 → SW_RESTORE → 置前」,
            // hanxi prober.go:11-12 + winfocus 同判)。
            // **绝不按 SunAwtFrame 类名广播**(误伤其他 Java 窗,close_windows.go:21-22);
            // 信使生命周期纪律:Start+Release 不 Wait 不进 Job(instance.go:286-299)。
            "window.focus.policy" => Ok(json!({
                "preferred": "messenger_tick",
                "messenger": "second_instance(无参二次拉起 → 持锁实例激活主窗 → 信使自退)",
                "messenger_wired": false,
                "fallback": "EnumWindows(按PID, 可见+标题非空) -> IsIconic?SW_RESTORE -> 置前",
                "class_broadcast": "forbidden",
                "class_note": "SunAwtFrame 恒在但多窗/隐藏工具窗并存,只可作 PID 内候选过滤,绝不全局寻窗",
                "proof": "hanxi termora/instance/prober.go:8-12; instance.go:286-299; service.go:340-374; close_windows.go:21-22",
            })),
            // 数据模式判据表(全仓唯一实装者的形状;引擎消费点=零,钮今天不出):
            // 共享=默认,不建 data\ 激活器,用 ~/.termora(与自装副本同一份);
            // 独立=补建 exe 同级 data\;共享模式下遗留 data\ 改名停用留档,内容零改动。
            "data_mode.info" => Ok(json!({
                "shared_root": facts::SHARED_DATA_ROOT,
                "portable_activator": facts::DATA_DIR_NAME,
                "disabled_prefix": facts::DATA_DISABLED_PREFIX,
                "decide_when": "start-before(applyDataMode 于冷启动前兑现,落位链不建激活器)",
                "rename_fail_behavior": "abort_launch(半隔离半共享比不启动更坏)",
                "import_behavior": "导入件自带 data\\ 在共享模式首启同样被改名停用留档",
                "wired": false,
                "forbidden_phrases": ["已迁移您的会话数据", "删除版本会清理 ~/.termora", "数据已复制"],
                "proof": "hanxi termora/service.go:34-35,379-381,500-539,558-572; version/manager.go:257-258,271-278; MODULES.md:38",
            })),
            // 凭据红线投影(UI/装配根取话术的单源):位置只报路径,永不读内容;
            // 词表与判据本体在 facts + tests,这里只对外复读。
            "credentials.policy" => Ok(json!({
                "storage": facts::CREDENTIAL_DB_NOTE,
                "ledger_fields": ["module", "version", "origin", "installed_at", "exe", "digest", "imported"],
                "forbidden_keys": facts::FORBIDDEN_CREDENTIAL_KEYS,
                "pem_markers": facts::PEM_MARKERS,
                "rule": "path-only;baigong 账本与下发 JSON 零凭据,卸载/接管话术必须区分 ~/.termora 与版本 data\\",
                "proof": "机主裁决(D52 批B任务书);hanxi store.go:33-37 与 version/manager.go meta.module.json 字段谱;bg-artifact/src/tree.rs::Meta",
            })),
            // 就绪与退出的时间预算(档位单源在 spec/facts,这里复读给 UI 拼话术):
            "timing.contract" => Ok(json!({
                "ready_factor": "mutex_in_place(锁不会说谎,JVM 首窗判据易抖)",
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "ready_probe_wired": "engine None 档(spawn 过即账)——互斥体因子待接线",
                "grace_ms": spec::SPEC.process.grace_ms,
                "external_policy": "confirm-force(会话类,N3 终裁点名;强杀断 SSH 会话)",
                "proof": "hanxi termora/service.go:28-29; instance/instance.go:12-16,54-57; instance/prober.go:33-34; module.go:13-14",
            })),
            other => Err(format!("unknow termora dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, Termora);
