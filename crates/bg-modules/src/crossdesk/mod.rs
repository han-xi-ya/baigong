//! crossdesk —— 方言层:**只投影判据,零 IO、零副作用**(档案 #32;hanxi 零命中,
//! 一切事实来自上游一手,逐条 `文件:行` 见 [`facts`] 与 `spec.rs`)。
//!
//! 通用面(列表/下载校验/解包落位/账本/启停/唤窗/强杀/导入)全部复用
//! bg-artifact + bg-process + bg-app 装配根;`spec()` 在场 = 引擎接管
//! (判据 `bg-app/src/pump.rs:172`),本文件不接管任何引擎动词。
//!
//! 五条红线的声明面形状(逐条判据在 `tests/crossdesk_spec.rs`):
//! 1. **凭据不落内容**:密码在 Windows 凭据管理器、身份文件是密文/key 对、unattended
//!    域是 SYSTEM 私有目录 —— 百工全部**只存路径**;rpc 输出过 [`facts::credential_hits`]
//!    扫描器,命中即红;
//! 2. **服务侧不代管**:`CrossDeskService`(按需启动)与两枚服务侧 exe 不在托管树、
//!    不在动作面;`facts::SERVICE_WORDS` 是禁词表,声明面命中即红;
//! 3. **唤窗不派第二实例**:per-user 单实例锁 + 转发激活 ⇒ messenger 只许
//!    `SecondInstance`,`spec.rs` 的唤窗话术禁词见 [`facts::FORBIDDEN_ACTIVATE_CLAIMS`];
//! 4. **卸载不代执行**:安装版走系统入口、purge 勾选只登记不实施(回执零完成式);
//! 5. **只声明 x64**:官方文档宣称 x64+x86 双架构,实测 57 条 x86 Windows 资产 = 0
//!    (档案 #40 族"文档≠货架"),声明面按实测。
//!
//! 另:**日志导出 ZIP 官方自述含未脱敏日志**(USER_GUIDE_EN.md:349)⇒ 百工不代跑
//! 导出、不接日志面,`log.export` 这个 rpc 只出拒语与路径指引。
//!
//! 行数闸:`xtask/src/gate.rs::DIALECT_CAP`(≤300)。

pub mod facts;
pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// CrossDesk:版本面与进程面走引擎,凭据/服务/唤窗/卸载/形制的判据在本模块。
#[derive(Default)]
pub struct CrossDesk;

/// Spec 公开访问器(装配根/测试单源,同 windterm 形态)。
/// 注册行 `pub mod crossdesk;` 由主会话代加(lib.rs 归他人);落地前
/// `tests/crossdesk_spec.rs` 用 `#[path]` 直编本文件。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[async_trait]
impl Module for CrossDesk {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC:只投影判据字面量(数值单源在 [`facts`] 与 `spec.rs`),
    /// 凡要碰进程/磁盘/注册表/网络的动词都在引擎通用面上,本层一律不接管、不假装。
    async fn rpc(
        &self,
        method: &str,
        _args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        match method {
            // ── 红线①:凭据面契约 ──
            "data.credential.contract" => Ok(json!({
                "stored_by": "upstream",
                "credential_store": facts::CREDMAN,
                "paths_only": facts::DATA_PATHS,
                "never_read": facts::NEVER_READ,
                "baigong_ledger": facts::LEDGER_KEYS,
                "reads_credentials": false,
                "copies_whole_tree_on_import": true,
                "portability_note": "D48③「明文便携」是百工自家账本口径,不适用于本家:不许把 CredMan/ACL 密文/SYSTEM 私目录三处凭据「搬平」成明文",
                "never_asks_for": ["password", "device_id", "identity.json 内容", "password-key 内容"],
                "proof": "credential_store.cpp:15-38; unattended_config.cpp:180-182(status.json 明文=SYSTEM 域,不读); lan_identity.cpp:78-94; USER_GUIDE_EN.md:315; 草案 §4",
            })),
            // ── 版本通道(两枚第一消费者闸的对外说明)──
            "version.channel" => Ok(json!({
                "tag_glob": facts::TAG_GLOB,
                "tag_glob_semantics": "引擎唯一枚 glob_match(大小写不敏感;tag 空回落归一化 version),无第二套匹配",
                "rolling_latest": {"tag": facts::ROLLING_LATEST_TAG, "assets_measured": facts::ROLLING_LATEST_ASSETS, "prerelease_flag": false, "exit": "列表层 TagShape 出局(拒因点名,不静默)"},
                "android_rows": "android-* 前缀行出局(草案 §8 裁决),同样吃 TagShape 拒因",
                "shapes_kept": facts::TAG_SHAPES,
                "prerelease_flag_note": "57 条 flag 全 false ⇒ 「flag-only」挡不住任何东西,形状闸是本家必要条件",
                "digest_gate": {"value": true, "coverage": facts::OFFICIAL_DIGEST_COVERAGE, "hole_behavior": facts::DIGEST_GATE_ANSWER},
                "proof": "GET /releases?per_page=100 复跑 2026-12-07(57 条/891 资产/零缺摘要);草案 §2/§9",
            })),
            // ── 红线②:进程/服务管辖边界 ──
            "process.model" => Ok(json!({
                "managed": ["CrossDesk.exe(托盘 GUI;关主窗=隐藏不退程序)"],
                "children": [{"name": "CrossDesk.exe", "flag": facts::DAEMON_FLAG, "note": "崩溃恢复 daemon,1s 重启延迟;随 JobObject 整树收口"}],
                "service_side_exempt": {"processes": [facts::SERVICE_EXE, facts::SESSION_HELPER_EXE], "service": "CrossDeskService(安装版默认按需启动)", "policy": "不受管辖、不随宿主杀、启停/卸载动词零声明"},
                "forbidden_verbs": facts::SERVICE_WORDS,
                "hklm_probe": {"anchor": facts::HKLM_UNINSTALL_ANCHOR, "values": facts::HKLM_UNINSTALL_VALUES, "executor": "装配根(bg-win32 探测件经注入;方言层只交判据,依赖边 D56②)"},
                "proof": "USER_GUIDE_EN.md:461、476、506-508; nsis_script.nsi:18、182-190、355; runtime_daemon.cpp:16、180-216; 草案 §3/§6",
            })),
            // ── 红线③:唤窗形状 ──
            "window.activation.policy" => Ok(json!({
                "mode": "second_launch_forwards_activation",
                "model": facts::ACTIVATION_MODEL,
                "lock": {"pattern": facts::MUTEX_PATTERN, "roles": facts::MUTEX_ROLES, "scope": "per-user(SID 段),非全局锁"},
                "messenger": "SecondInstance(引擎再 launch 一次 exe 即等价唤窗;rustdesk 的 spawned-new 语义在本家是反向错误)",
                "forbidden_claims": facts::FORBIDDEN_ACTIVATE_CLAIMS,
                "proof": "single_instance.cpp:44-63; apps/desktop/src/platform/instance_activation.h(Receiver 注释); 草案 §3/§7",
            })),
            // ── 红线④:卸载与 purge ──
            "uninstall.scope" => Ok(json!({
                "managed_portable": "删落位目录即对系统净(data/ 随目录删除的后果在 uninstall_advisory 先说)",
                "system_installer": facts::UNINSTALL_MODEL,
                "purge_registered": facts::PURGE_REGISTERED,
                "residue_after_uninstall": facts::RESIDUE,
                "driver_note": "虚拟显示器驱动 usbmmidd_v2:HKLM UsbmmiddDriverInstalled 为凭,卸载只删自己装的那个(FAQ.md:84、135);百工零触碰",
                "proof": "nsis_script.nsi:202-288(卸载流程)、:254(purge 勾选)、:241-243($SYSDIR/重启); 草案 §6",
            })),
            // ── 红线⑥ + 日志面 ──
            "log.export" => Ok(json!({
                "refused": true,
                "why": facts::LOG_EXPORT_WARNING,
                "instead": "需要日志时开「打开位置」自行处理;导出动作交还上游界面(☰ → 反馈与建议),百工不代点",
                "baigong_log_surface": {"has_stdout_log": spec::SPEC.has_stdout_log, "ingests_upstream_logs": false},
                "proof": "USER_GUIDE_EN.md:348-350(「The archive contains unredacted logs.」); 草案 §4/§8",
            })),
            // ── 完整性/许可证(托管结论的对外口径)──
            "install.integrity" => Ok(json!({
                "official_digest": facts::OFFICIAL_DIGEST_COVERAGE,
                "gate": {"require_official_digest": true, "hole_behavior": facts::DIGEST_GATE_ANSWER},
                "signing": facts::SIGNING,
                "license": facts::LICENSE,
                "license_version_split": facts::LICENSE_VERSION_SPLIT,
                "hosted": facts::HOSTED_VERDICT,
                "arch": {"declared": "x64", "claim_conflict": facts::ARCH_DISCREPANCY},
                "proof": "assets[].digest 聚合复跑 2026-12-07; LICENSE:1-2; README.md:407、411-413; 草案 §1/§2",
            })),
            // ── 网络面(离线判据的如实账)──
            "network.model" => Ok(json!({
                "direct_port": facts::PORT_DIRECT,
                "port_policy": "第一候选 52888,占用则系统分配并保存(USER_GUIDE_EN.md:82)",
                "offline": facts::OFFLINE_GUESS,
                "egress": "ID 模式走官方信令(9099,待复核)+ TURN 回退;启动即发官方版本检查(不带设备 ID)⇒ 白名单化,不判离线失败",
                "proof": "USER_GUIDE_EN.md:73-90; config_center.h(路径已漂移,草案 §5 账); PRIVACY.md; SELF_HOSTING_EN.md:25-32",
            })),
            other => Err(format!("unknown crossdesk dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, CrossDesk);

#[cfg(test)]
mod selftest {
    use super::*;

    /// messenger 单一来源:声明面只有 SecondInstance,其余信使协议一律不得在场。
    #[test]
    fn messenger_is_second_instance_only() {
        assert!(matches!(
            spec::SPEC.process.messenger,
            Some(bg_artifact::spec::Messenger::SecondInstance)
        ));
    }
}
