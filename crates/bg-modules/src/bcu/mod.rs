//! bcu —— 方言层:只有 **形态判定**(双变体 / 双层锚点 / 摘要硬闸 / 空闲负裁决)是方言,
//! 其余全部进声明面 `spec.rs`;通用面零复刻:列表与下载校验 = [`bg_artifact::fetch`],
//! 解包/落位/账本 = [`bg_artifact::tree`],启停托管 = [`bg_process::Guard`]。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 纯函数与常量:资产形态判定、版本形状、tag 按段前缀一致性、官方摘要闸、
//!   双层锚点优先级、空闲负裁决、"打开位置必须是目录"、卸载冒充词表。**逐条一手出处**(上游源码行号 + hanxi 行号)。
//! - `spec.rs` —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"。
//! - 本文件 —— Module 契约与 RPC 骨架,**不写判据**(写判据就得把 facts 复制过来)。
//!
//! **预算口径**:xtask dialect 闸只数**本文件**的行数(`xtask/src/gate.rs::DIALECT_CAP`,
//! 读 `<模块目录>/mod.rs`;`spec.rs`/`facts.rs` 不计)。超了就再拆子文件,**绝不删判据注释凑数**。
//!
//! **卸载语义红线(本模块的第一纪律,全文见 `spec.rs` 头注)**:百工侧唯一的"卸载"动词是
//! 删自己托管的版本目录;把机器上的软件卸掉这件事发生在 BCU 自有窗口内,由用户操作,
//! 百工不枚举软件、不代跑卸载器、也不拿它当托管可用性的证明
//! (hanxi `bcu/module.go:7`、`service.go:34-36`;机主裁决 `docs/refactor/MODULES.md:58`
//! 「保留；不用执行真实软件卸载来证明托管可用」)。
//!
//! **接线点清单(2026-12-06 实测,谁挡在哪)**
//! 1. `pub mod bcu;` + `register_module!` 生效:**注册行由主会话代加**(本波 lib.rs 归他人)。
//! 2. 启动/唤窗链:`spec.actions` 的 `open_window` 能力位 = **Unwired** —— BCU 清单
//!    requireAdministrator(上游 `source/app.manifest:19`(`:11-13` 属注释菜单)),未提权拉起直得 740 且系统不代弹
//!    UAC(hanxi `instance/close_windows.go:20-34`),而 `bg_win32::elevate` 在装配根**零消费点**
//!    (实测 bg-app/bg-process 里 `elevate` 只出现在注释与 740 文案函数)。提权链接上 → 翻 `Wired`,UI 零改动。
//! 3. 导入链:`import_local` 同样 Unwired(`crates/bg-app/src/importctl.rs` 在飞,
//!    airsnip/flclash 的同名动作今天也是 Unwired)。
//! 4. 版本表短:上游最新 v6.3 的便携包是 `.7z` 而引擎 `tree.rs:250` 明写「7z 链待波3」
//!    ⇒ 合格 release 实测只有 4 条(v6.2/v6.1/v6.0/v5.9),雷达因此不会为 6.3 亮;
//!    7z 解包落地那天,`spec.asset` 与 `facts::PORTABLE_PATTERN` 要一起翻(判据已在测试里钉住)。
//! 5. 双变体的**下载入口**表达:引擎 `Spec::asset` 只有一枚规则,而 bcu 是"同一行两把下载钮"
//!    (hanxi `bcu.ts:7-9` 裁决)⇒ 契约轮要新增形态位或让 `Channel::asset` 承担,
//!    本轮先用 `facts::pick_portable`/`pick_fdd` 把判定做成可测纯函数,不假装引擎已经会挑变体。

pub mod facts;
pub mod spec;

pub use facts::{
    asset_version, is_plain_version, official_sha256, pick_fdd, pick_portable, recommended_variant,
    resolve_exe, should_idle_quit, tag_matches_asset, target_framework, variant_of, EXE_INNER_REL,
    EXE_OUTER, PORTABLE_PATTERN, SETTINGS_NAME, SINGLE_INSTANCE_MUTEX, VARIANT_FDD_LABEL,
    VARIANT_PORTABLE_LABEL,
};

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// bcu:版本面与进程面走引擎,变体判定与卸载语义在本模块。
#[derive(Default)]
pub struct Bcu;

/// Spec 公开访问器(装配根/UI/测试单源,同 airsnip/flclash/nanazip 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/bcu_spec.rs` 用 `#[path]` 直编 `spec.rs`。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[async_trait]
impl Module for Bcu {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC 骨架。命名对齐 hanxi 后端方法(`bcu/service.go` 的 RPC 导出面),
    /// **只有纯判据可以直接服务**,凡是要碰进程/磁盘/网络的都如实回未接线,不装成能跑:
    /// - `variant.recommend`:输入本机 .NET 桌面运行时事实,输出该下哪个变体 —— 纯函数,真服务
    ///   (hanxi `bcu.ts:68-70` + `models.go:19-21`;按版本核框架的缺口见 `facts::recommended_variant` 注);
    /// - `dotnet.env`:探测要读磁盘(`C:\Program Files\dotnet\shared\Microsoft.WindowsDesktop.App`,
    ///   hanxi `version/dotnet_windows.go:14-21`),归装配根 → 未接线;
    /// - `window.open` / `instance.quit` / `follow_on_exit.get|set` / `status`:
    ///   提权链与托管链未接到位(`spec.actions` 的 open_window 就是 Unwired)→ 未接线;
    /// - `uninstall.run` **刻意不存在**:百工不代跑卸载器(见本文件头注的红线),
    ///   拿它当动词就是"把调起写成做成"的假入口。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        match method {
            "variant.recommend" => {
                let has_net8 = args
                    .get("hasDesktopNet8")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let v = facts::recommended_variant(has_net8);
                Ok(json!({
                    "variant": match v {
                        facts::Variant::Fdd => "fdd",
                        _ => "portable",
                    },
                    "label": match v {
                        facts::Variant::Fdd => VARIANT_FDD_LABEL,
                        _ => VARIANT_PORTABLE_LABEL,
                    },
                    // 探测事实没给(缺键)时不许冒充"已探测":这是环境未测毕的降级档
                    "probed": args.get("hasDesktopNet8").is_some(),
                }))
            }
            "dotnet.env" | "window.open" | "instance.quit" | "instance.status"
            | "follow_on_exit.get" | "follow_on_exit.set" => {
                Ok(json!({ "ok": false, "reason": "bcu 方言波 1 接线(提权/托管/运行时探测)" }))
            }
            other => Err(format!("unknown bcu dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, Bcu);
