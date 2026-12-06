//! `wsl` 的行内动作钮投影(D69,2026-12-07 从 `mod.rs` 拆出:`mod.rs` 有 ≤300 行的
//! 方言预算闸,加完这颗钮的注释会顶破,所以按 portscan `view.rs` 的先例单开一文件)。
//!
//! 三条口径原样搬来:
//! · 方法名与参数键**都取本家常量**(`spec::ACTION_VERBS` 的两颗 + `spec::ARG_NAME_KEY`),
//!   不在这里再打一遍字面量 —— 键名漂了方言层的 `parse_distro_arg` 就收到"缺参数",
//!   屏上表现就是"点了没反应";
//! · 两行钮**都长**,不按 `running` 摘掉一颗:运行中的发行版点"启动"会拿到
//!   `already_running` 回执(issued=false,不谎报发起),这比"屏上少一颗钮、机主以为
//!   这功能没做"诚实;
//! · `argValue` 用**行原文的发行版名**,不重新拼、不 trim(执行侧还有一道字符闸)。

use serde_json::{json, Value};

use super::{facts, spec, DistroView, ListView, ReceiptView};

/// 一行的两颗动作钮(启动/停止)——下发契约的字段名见 `bg-app/src/pump.rs::row_actions`。
pub(super) fn row_actions(r: &DistroView) -> serde_json::Value {
    json!([
        {
            "label": "启动",
            "method": spec::ACTION_VERBS[0],
            "argKey": spec::ARG_NAME_KEY,
            "argValue": r.name,
        },
        {
            "label": "停止",
            "method": spec::ACTION_VERBS[1],
            "argKey": spec::ARG_NAME_KEY,
            "argValue": r.name,
            // **停止要先确认**(D67 续:不可逆动作一律确认)。`wsl --terminate` 对发行版本身
            // 无损(再启动即回),但**里面没存盘的工作会丢、连着它的终端/容器会断**——
            // 这一句必须在按下去之前说,而不是写在回执里事后解释。
            // 正文单源 `facts::STOP_CONFIRM_BODY`(百工新增文案:hanxi 那页的确认框在 Vue 模板里,
            // 不是后端事实 ⇒ 不冒充旧仓措辞,但内容逐条对 `--terminate` 的实际后果)。
            "confirm": true,
            "confirmBody": facts::STOP_CONFIRM_BODY
                .replace('\u{0}', r.name.as_str())
                .as_str(),
        },
    ])
}

/// 列表视图 → 下发 JSON(键表 = `facts::ROW_FIELDS`;自曝位独立键,不折进 says)。
pub fn report_list(v: &ListView) -> Value {
    let rows: Vec<Value> = v
        .rows
        .iter()
        .map(|r| {
            json!({
                "name": r.name,
                "stateText": r.state_text,
                "version": r.version,
                "running": r.running,
                "default": r.is_default,
                "actions": row_actions(r),
            })
        })
        .collect();
    json!({
        "verdict": v.verdict,
        "runningFromList": v.running_from_list,
        "says": v.says,
        "rows": rows,
    })
}

/// 回执 → JSON(`ok` 只认 issued&&confirmed——already_* ok=false,portkill already_gone 同纪律)。
pub fn report_receipt(name: &str, v: &ReceiptView) -> Value {
    json!({
        "ok": v.issued && v.confirmed,
        "name": name,
        "stage": v.stage,
        "issued": v.issued,
        "confirmed": v.confirmed,
        "detail": v.detail,
        "says": v.says,
    })
}

/// 计划屏(词表 + 闸口径 + 接线态 + 红线声明;全是既有事实的投影)。
pub fn plan() -> Value {
    json!({
        "verbs": [
            {"method": "wsl.list", "tier": "只读", "note": "三路取数归一(-l -v / -l -q / -l -q --running),零授权零写"},
            {"method": "wsl.start", "tier": "执行(改本机)", "note": "echo 探针拉起;每动词现调 capswitch 闸,无缓存"},
            {"method": "wsl.stop", "tier": "执行(改本机)", "note": "--terminate 数据无损幂等;与 start 各自独立过闸"},
            {"method": "wsl.plan", "tier": "只读", "note": "本计划屏"},
        ],
        "verdicts": facts::VERDICT_KEYS,
        "stages": facts::STAGE_KEYS,
        "commands": facts::WSL_COMMANDS,
        "discipline": facts::TRUTH_DISCIPLINE,
        "ledger": facts::OWN_LEDGER,
        "gate": spec::DECL.gate,
        "irreversible": spec::DECL.irreversible,
        "wired": {
            "source": super::has_source(),
            "actions": super::has_actions(),
            "gate_root": super::STATE_ROOT.get().is_some(),
        },
        "out_of_slice": "导出/导入/注销/删除/设默认/移虚拟硬盘/整机 shutdown:本片没有这些入口",
    })
}
