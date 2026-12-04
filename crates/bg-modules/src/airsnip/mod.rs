//! airsnip —— 截图工具(首个真集成)。
//! 方言:上游无 CLI/无管道,命令走隐藏消息窗 WM_COMMAND(40001 截图/40002 贴图/
//! 40003 设置)—— **三个命令号是上游台账,永远记全**;**送达判据 = 上游窗口的外部事实**:
//! 截图复探 `airsnip.overlay`、设置面板复探 `airsnip.settings`,**只有贴图无判据**
//! (剪贴板无位图时上游本就不建贴图窗,属正常语义)→ 落 `ProofClass::Unprovable`,
//! 话术停在「已投递(无法确认送达)」。
//! **2026-12-04 撤钮不撤能力**(机主原话「不要贴图按钮」):撤的是 `spec.actions` 里的 `pin`
//! 那条**声明**,本文件的 40002 / `airsnip.pin` / `focus_windows.pin = null` 台账原样留着
//! (钉子:`pin_is_dialect_ledger_only_not_a_declared_button`)。于是 `pin` 现在是**纯台账档**:
//! 界面上没那颗钮,直接调 `airsnip.pin` 也过不了装配根的能力位闸门
//! (`bg-app::bootstrap::hosted_action` 第一步就是 `host_view::serviceable(spec, method)`,
//! 没声明 = 不接管),原样落回本层那句"没有接上实现"的中文拒语。上游侧的入口不受影响:
//! 它自己的热键 F3 与自己的托盘照旧能贴图。
//! 判据逐字出处 hanxi `airsnip/instance/prober.go:24-27`「送达判据一律取外部事实而非返回值:
//! 截图等 airsnip.overlay 顶层窗在场、设置面板等 airsnip.settings 在场……贴图(40002)无独立窗
//! 可对账……维持"尽力投递"口径」;逐条裁决见 `spec.rs` 的 actions 注释。
//! 两条纪律照旧:不信 PostMessage 返回值(UIPI 会静默丢),也不把别人唤起的窗记在自己账上
//! (归因闸 `bg-app::bootstrap::win_command_flow` 的 `present_before`)。
//! 投递执行面在装配根:`bg-app::bootstrap::win_command_flow`(D25,2026-12-04 接线)。
//! 退出 = 对消息窗投 WM_CLOSE(逐字等价上游托盘「退出」),Guard::stop 的优雅通道。
//! 事实源:hanxi internal/modules/airsnip(commands_windows.go,2026-12-03 真机复核)。

pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// 上游托盘菜单命令 ID(src/app/mod.rs IDM_*;IDM_EXIT=40004 不定义——WM_CLOSE 承担)。
pub const CMD_SHOT: u32 = 40001;
pub const CMD_PIN: u32 = 40002;
pub const CMD_SETTINGS: u32 = 40003;

/// 外部判据类名(commands_windows.go WindowClass*)。
pub const CLASS_OVERLAY: &str = "airsnip.overlay";
pub const CLASS_PIN: &str = "airsnip.pin";
pub const CLASS_SETTINGS: &str = "airsnip.settings";

#[derive(Default)]
pub struct AirSnip {
    // 引擎接线后 Guard 由 bg-app 装配根持有;方言只给命令面/判据表
    _priv: (),
}

#[async_trait]
impl Module for AirSnip {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言面只剩**台账**:命令 ID 表、复探类名、置前目标。
    ///
    /// `commands.table` 自 D25(2026-12-04)起是**执行面的数据源**,不再是纯诊断键:
    /// 装配根 `bg-app::bootstrap::win_command_of` 按 `ids[动词]` 取 WM_COMMAND 的 wparam,
    /// 经 [`Guard::send_command`] 投给在场实例(`bg-artifact::spec::Messenger::WinCommand`
    /// 的头注就把这条轴指给方言:「命令 ID 表在模块方言」)。
    /// **这里只给事实,不给判据**:能否确认送达由 `spec.actions[].proof_class` 决定
    /// (`proof_classes` 列出的是"若可回读该复探哪个类名";`pin` 落 Unprovable,
    /// 执行面因此压根不去复探它 —— 判据单源见 `bg-artifact::spec::ProofClass`)。
    /// `focus_windows` 是**逐动词的窗口事实**,不是送达判据的一轴:确认到窗在场之后,
    /// 该不该把那个窗唤到前台、以及回执能不能提"任务栏",取决于上游这一颗有没有
    /// "可聚焦主窗"的概念。判据出处 hanxi `airsnip/service.go:509` 原话
    /// 「focused 仅对 settings 有意义:截图/贴图本就没有"可聚焦主窗"概念」——
    /// hanxi 把它放在**动词分派**里(不在共享内核),百工跟着它的形状走:
    /// settings 给类名,shot/pin 给 null(装配根据此跳过 `focus_for_pid`,
    /// 见 `bg-app::bootstrap::win_command_flow` 的 `brought`)。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            "commands.table" => Ok(json!({
                "ids": {"shot": CMD_SHOT, "pin": CMD_PIN, "settings": CMD_SETTINGS},
                "proof_classes": {"shot": CLASS_OVERLAY, "pin": CLASS_PIN, "settings": CLASS_SETTINGS},
                "focus_windows": {"shot": null, "pin": null, "settings": CLASS_SETTINGS},
            })),
            // 截图 / 打开设置面板**不在这里回话**:它们是装配根接的实投递
            // (`bg-app::bootstrap::hosted_action` 的 `win_command_flow` 分支 → Guard 命令口),
            // 引擎接不住才会落到本层 —— 那时拿到的就是下面这条"没有实现"的拒语,
            // 与旧写法(钮在方言层回"通道还没接上"的边界回执)是两种事实,不许混。
            // **贴图(pin)自 2026-12-04 撤下声明面后走的正是这一路**:装配根的能力位闸门
            // (`host_view::serviceable`)先拦下"模块没声明的动词",所以 `airsnip.pin` 拿到
            // 这条拒语 = 实话(百工确实没有这颗钮的投递入口),不是"通道断了";
            // 40002 这个上游事实仍在上面的台账里,别的模块/以后要还给界面都拿得回去。
            // 没有任何实现的服务面(如 spec 声明了但引擎未接线的 import_local):
            // 回执必须**给人看的中文** + 可诊断的技术信息(方法名放括号里,便于查日志/报障)。
            // 旧文案是 `unknow airsnip dialect method: {other}`(半英文 + 拼写错误),
            // 机主 2026-12-04 的截图里就是这一句直接上了回执条。
            other => Err(format!(
                "这个操作百工还没有接上实现，暂时点不动（airsnip 方言层未实现的方法：{other}）"
            )
            .into()),
        }
    }
}

/// Spec 公开访问器(装配根/测试:Tree::open 需要 &'static Spec)。
pub fn spec() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):落位根 → 带消息窗类的守卫。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

crate::register_module!(spec::ENTRY, AirSnip);

#[cfg(test)]
mod tests {
    use super::*;
    use bg_artifact::spec::{ActionSupport, ProofClass};

    /// 方言命令表(能力台账)与 spec 动作表(声明面)**不许无迹可查地分叉**。
    /// D25 起这张表是执行面的数据源:装配根按 `ids[动词]` 取 WM_COMMAND 的 wparam,
    /// 漂了就投错命令。判据全部取自两张表本身与符号常量,测试里不另立 id 名单(档案 #27)。
    ///
    /// **方向(2026-12-04 改写)**:判据是 **表 ⊇ 声明**,**不是等集**。理由:
    /// - `commands.table` 记的是**上游事实**——40001/40002/40003 都是 airsnip 真有的命令号
    ///   (hanxi `commands_windows.go`,出处见本文件头注),台账不因百工给不给钮而变;
    /// - `spec.actions` 记的是**百工决定在界面上给哪颗钮**;
    /// - 于是"表里有、声明面没有"是**合法的台账档**:pin(贴图)按机主原话「不要贴图按钮」
    ///   于 2026-12-04 从声明面撤下,能力面原样保留(与今天更早撤 `create_shortcut` 同形制,
    ///   见 `spec.rs` 的 actions 段注释)。等集断言会把"撤声明"误判成"表多了一键",
    ///   逼人顺手删台账 —— 那才是真丢能力,所以这里按实际语义改成单向包含 + 台账档的自洽要求。
    /// 反向仍不许分叉:**声明面有的命令动词必须能在表里取到命令号**(下面的 `Some(a)` 分支
    /// 要求表里有这个动词,否则 shot/settings 的回执就投不出去)。
    #[tokio::test]
    async fn command_table_agrees_with_spec_actions() {
        let v = AirSnip::default()
            .rpc("commands.table", Value::Null)
            .await
            .expect("commands.table 必须有实现");
        let ids = v["ids"]
            .as_object()
            .expect("ids 必须是 动词 → 命令 ID 的映射");
        let proofs = v["proof_classes"]
            .as_object()
            .expect("proof_classes 必须是 动词 → 复探类名 的映射");
        let focus = v["focus_windows"]
            .as_object()
            .expect("focus_windows 必须是 动词 → 置前目标 的映射");
        assert_eq!(
            ids.values().collect::<std::collections::HashSet<_>>().len(),
            ids.len(),
            "命令 ID 不许两个动词共用一个 wparam(投错动作比投不到更糟)"
        );
        // 侧表的键集必须是命令表的子集:判据挂在动词上,动词都不在表里就无处落地
        for key in proofs.keys().chain(focus.keys()) {
            assert!(
                ids.contains_key(key),
                "{key} 出现在侧表里没有 ids 位:命令表与侧表各说各话"
            );
        }
        for (verb, id) in ids {
            assert_ne!(id.as_u64(), Some(0), "{verb} 的命令 ID 为 0");
            // **置前目标只能是"确认到场的那一类"**:装配根只在复探确认之后才去唤窗
            // (`win_command_flow` 的 `brought`),给一个没有复探类名的动词就等于让回执
            // 承诺去唤一个百工从没看见的窗。每个动词都得有位(缺位 = 行为随 serde 兜底漂移)。
            assert!(
                focus.contains_key(verb.as_str()),
                "{verb} 在 focus_windows 里没有位(缺位 = 装配根读不到,行为随 serde 兜底漂移)"
            );
            let focus_target = &focus[verb.as_str()];
            if focus_target.is_string() {
                assert!(
                    proofs.get(verb).and_then(|c| c.as_str()) == focus_target.as_str(),
                    "{verb} 的置前目标与复探类名不一致:唤的将是另一个窗"
                );
            }
            match spec::SPEC.actions.iter().find(|a| a.id == *verb) {
                // 声明面在场 = 界面上真有这颗钮,两侧的账必须齐
                Some(a) => {
                    assert_eq!(
                        a.served,
                        ActionSupport::Wired,
                        "{verb} 在命令表里 = 装配根接得住,能力位必须同步 Wired"
                    );
                    // 声明"可对账"(WindowAppears)的动作必须给出复探类名,否则判据无从落地;
                    // 反向不要求:Unprovable 的动作即便在表里有类名,执行面也不去复探它。
                    if a.proof_class == ProofClass::WindowAppears {
                        assert!(
                            proofs
                                .get(verb)
                                .and_then(|c| c.as_str())
                                .is_some_and(|s| !s.is_empty()),
                            "{verb} 声明 WindowAppears 却没有复探类名:判据是空头支票"
                        );
                    }
                }
                // 台账档:上游有这个命令号,百工不在界面上给钮(2026-12-04 的 pin)
                None => assert!(
                    focus_target.is_null(),
                    "{verb} 没在声明面上却给了置前目标:装配根会去唤一个界面从没承诺过的窗"
                ),
            }
        }
        // 三颗命令号逐字对上游实证(出处见本文件头注与 spec.rs)—— **台账不因撤声明而缩**
        assert_eq!(ids["shot"], serde_json::json!(CMD_SHOT));
        assert_eq!(ids["pin"], serde_json::json!(CMD_PIN));
        assert_eq!(ids["settings"], serde_json::json!(CMD_SETTINGS));
        assert_eq!(proofs["settings"], serde_json::json!(CLASS_SETTINGS));
        assert_eq!(proofs["shot"], serde_json::json!(CLASS_OVERLAY));
        // hanxi `service.go:509`「focused 仅对 settings 有意义」——shot/pin 明确不给目标,
        // 不是"忘了填":写成 null 与写成字符串,在装配根上是两条不同的回执句子
        assert_eq!(focus["settings"], serde_json::json!(CLASS_SETTINGS));
        assert!(focus["shot"].is_null() && focus["pin"].is_null());
    }

    /// **声明面收、能力面留**(2026-12-04 机主原话「不要贴图按钮」)这条裁决本身的钉子:
    /// pin 必须**仍在**方言台账(命令号 40002 + 复探类名 `airsnip.pin` + 置前 null 三档齐),
    /// 同时**不得**出现在 spec 动作表里。两个方向都是错:删表 = 丢上游能力,
    /// 加回声明 = 界面上又长出那颗钮。
    #[tokio::test]
    async fn pin_is_dialect_ledger_only_not_a_declared_button() {
        let v = AirSnip::default()
            .rpc("commands.table", Value::Null)
            .await
            .expect("commands.table 必须有实现");
        assert_eq!(
            v["ids"]["pin"],
            serde_json::json!(CMD_PIN),
            "贴图钮撤了,但 40002 这个上游事实不许跟着删"
        );
        assert_eq!(
            v["proof_classes"]["pin"],
            serde_json::json!(CLASS_PIN),
            "类名台账不许删(它是 prober.go 实证过的事实,不是判据开关)"
        );
        assert!(
            v["focus_windows"]["pin"].is_null(),
            "撤下的钮更不许带置前目标:装配根会去唤一个界面上没有的窗"
        );
        assert!(
            !spec::SPEC
                .actions
                .iter()
                .any(|a| a.id == "pin" || a.label == "贴图"),
            "声明面不许再有贴图钮(机主原话「不要贴图按钮」),实得 {:?}",
            spec::SPEC
                .actions
                .iter()
                .map(|a| (a.id.as_str(), a.label.as_str()))
                .collect::<Vec<_>>()
        );
        // 留下的两颗命令钮仍在声明面上(撤错了对象就是这条红)
        for verb in ["shot", "settings"] {
            assert!(
                spec::SPEC.actions.iter().any(|a| a.id == verb),
                "{verb} 不该被顺手撤下,实得 {:?}",
                spec::SPEC
                    .actions
                    .iter()
                    .map(|a| a.id.as_str())
                    .collect::<Vec<_>>()
            );
        }
    }

    /// **边界回执已撤下**:shot/settings 不再由方言层回一句"通道还没接上"。
    /// 它们落到本层意味着装配根没接住(能力位被改回 Unwired / 方言表被删),
    /// 那才是"还没接上实现"该出现的场合之一。
    /// **另一个场合是声明面上根本没有的动词**:pin(贴图)2026-12-04 起就是这一档
    /// (机主原话「不要贴图按钮」⇒ 声明撤下、台账保留),它**总是**落回本层拒语;
    /// 本测试直接问方言层(不经装配根),三个动词的账因此都写在"没接住"这一档。
    #[tokio::test]
    async fn command_verbs_no_longer_answer_from_the_dialect() {
        for verb in ["shot", "pin", "settings"] {
            let err = AirSnip::default()
                .rpc(verb, Value::Null)
                .await
                .err()
                .unwrap_or_else(|| panic!("{verb} 仍由方言层回执:D25 后投递归装配根"));
            assert!(
                err.to_string().contains("还没有接上实现"),
                "{verb} 的拒语必须是可诊断的中文: {err}"
            );
        }
    }
}
