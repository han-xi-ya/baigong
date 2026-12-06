//! publicip 的判定引擎 —— 四态聚合、双闸先行、取消零残留。**零真 IO**:出网腿是
//! [`RemoteProbe`] 注入缝(装配根实现,形制照 `portkill::PortProbe`/`sysinfo::Source` ——
//! 方言交判据与形状,取数件住装配根),这里发生的一切都可离线表驱动测。
//!
//! # 顺序即红线(逐条对任务书硬口径)
//! 1. **闸先于腿**:`ip.query` 第一步过 `bg_kernel::capswitch::check(state_root,
//!    PublicIp)`,未放行时 **一个 GET 都不发**(判据 gate_* 四条 + fake 计数为零钉死);
//!    拒因 = `Decision` Display 原文进 `decision` 与 `says`,调用方折叠不了(照
//!    `portkill::kill::gate_refusal` 形制);state_root 未注入 = 闸无法回答 = fail-closed 拒;
//! 2. **逐源全探**(不为):不做首个成功即短路 —— 不一致判据的前提(裁决与出处
//!    `facts::POLL_DIVERGENCE`);每源五档位(`facts::ROW_OUTCOMES`)各归各的话术;
//! 3. **族判**:应答集空 → `unreachable`;恰一个不同值 → `answered`;≥2 值 → `differing`
//!    且族答案置 null(硬口径①"不许挑一个"的投影面兑现);
//! 4. **总判**:两族皆 unreachable → 整段 **Err**(`facts::PH_ALL_DEAD` 开头"判不了",
//!    串内含逐源档位明细 —— 这不是"没有出口 IP",更不是空表);任一族有解 → Ok,
//!    单族失败 `partial=true` 只留痕不报错(hanxi service.go:177-183 同判);
//! 5. **取消**:每次取数前查位(D33 `Cancel`),命中 → Err(`facts::PH_CANCELLED`),
//!    已探结果整份丢弃 —— 报告只在聚合完成后一次成形,结构上不存在半行的表。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bg_artifact::Cancel;
use serde_json::{json, Value};

use super::facts;
use super::parse;

// ---------------------------------------------------------------------------
// 注入缝
// ---------------------------------------------------------------------------

/// 单源取数的失败档位。**Timeout 与其他错必须分家** —— 四态话术里"超时"与"没答上"
/// 是两个串,映射在适配器完成(ureq `io::ErrorKind::TimedOut` → `Timeout`),
/// 折成一个变体 = 屏上"超时"档从此失真。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeFail {
    Timeout,
    Failed(String),
}

/// 出网缝(装配根实现)。返回**正文原文**(已按 512 B 上限截断,`facts::ADAPTER_CONTRACT`),
/// 解析与档位判定全在本文件(判据吃假探针构造各态样本,零真出网)。
/// `cancel` 传到位:适配器在连接/读循环里同样要查它(源边界查位在 [`run`] 侧,双保险)。
pub trait RemoteProbe: Send + Sync {
    fn get(&self, url: &str, cancel: &Cancel) -> Result<String, ProbeFail>;
}

/// 显式持有接缝/闸目录/取消位,判据同时测"已接/未接、开闸/关闸"每条路
/// (全局状态互踩的预防,形制照 portkill::Engine)。
pub struct Engine {
    pub probe: Option<Arc<dyn RemoteProbe>>,
    pub state_root: Option<PathBuf>,
    pub cancel: Cancel,
    /// 采集时刻(屏上 fetchedAtMs):生产走系统钟,判据注入假钟(portkill Book::with_clock 同式)。
    pub now: fn() -> u64,
}

pub fn system_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Engine {
    /// 未接线态(今天的真状态:装配根还没注入接缝)。
    pub fn detached() -> Self {
        Self {
            probe: None,
            state_root: None,
            cancel: Cancel::new(),
            now: system_now,
        }
    }
    pub fn with(probe: Arc<dyn RemoteProbe>) -> Self {
        Self {
            probe: Some(probe),
            state_root: None,
            cancel: Cancel::new(),
            now: system_now,
        }
    }
    /// 判据构造器:出网缝 + 闸目录一次配齐(开闸与否由 state_root 里的文件说话,
    /// 本构造器**不预设放行** —— 缺目录照样 fail-closed)。
    pub fn wired(probe: Arc<dyn RemoteProbe>, state_root: PathBuf) -> Self {
        Self {
            probe: Some(probe),
            state_root: Some(state_root),
            cancel: Cancel::new(),
            now: system_now,
        }
    }
}

// ---------------------------------------------------------------------------
// 行/族两级结果
// ---------------------------------------------------------------------------

/// 单源结果五态(档位词表单源 `facts::ROW_OUTCOMES`)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// 答了,且解析出合法 IP(规范化串)。
    Answered(String),
    Timeout,
    /// 有正文但不是一个可用 IP(屏上带截断摘录)。
    Unparsed(String),
    Empty,
    /// 连上了没答上/协议级失败(错误原文,截断)。
    Error(String),
}

impl Row {
    pub fn outcome(&self) -> &'static str {
        match self {
            Row::Answered(_) => facts::ROW_ANSWERED,
            Row::Timeout => facts::ROW_TIMEOUT,
            Row::Unparsed(_) => facts::ROW_UNPARSED,
            Row::Empty => facts::ROW_EMPTY,
            Row::Error(_) => facts::ROW_ERROR,
        }
    }
    pub fn ip(&self) -> Option<&str> {
        match self {
            Row::Answered(ip) => Some(ip),
            _ => None,
        }
    }
    pub fn detail(&self) -> Option<String> {
        match self {
            Row::Unparsed(e) => Some(format!("{}：{}", facts::PH_ROW_UNPARSED, e)),
            Row::Empty => Some(facts::PH_ROW_EMPTY.to_string()),
            Row::Error(d) => Some(format!("{}：{}", facts::PH_ROW_ERROR, clip(d, 80))),
            Row::Timeout => Some(facts::PH_ROW_TIMEOUT.to_string()),
            Row::Answered(_) => Some(facts::PH_ROW_ANSWERED.to_string()),
        }
    }
}

/// 一源一行(键表 `facts::ROW_FIELDS` + 出处 `hanxi` 附位)。
#[derive(Debug, Clone)]
pub struct SourceRow {
    pub order: usize,
    pub url: &'static str,
    pub hanxi: &'static str,
    pub row: Row,
}

/// 族级判定。
#[derive(Debug, Clone)]
pub struct FamilyRun {
    pub family: &'static str,
    pub verdict: &'static str,
    pub answer: Option<String>,
    pub rows: Vec<SourceRow>,
}

impl FamilyRun {
    fn answered(&self) -> Vec<(&'static str, &str)> {
        self.rows
            .iter()
            .filter_map(|r| r.row.ip().map(|ip| (r.url, ip)))
            .collect()
    }
    pub fn says(&self) -> String {
        let n_ans = self.answered().len();
        let total = self.rows.len();
        match self.verdict {
            facts::FAMILY_ANSWERED => {
                format!(
                    "{}（应答 {} 源 / 共 {} 源）",
                    facts::PH_FAMILY_ANSWERED,
                    n_ans,
                    total
                )
            }
            facts::FAMILY_DIFFERING => {
                format!(
                    "{}（应答 {} 源 / 共 {} 源）",
                    facts::PH_FAMILY_DIFFERING,
                    n_ans,
                    total
                )
            }
            _ if self.rows.is_empty() => facts::PH_FAMILY_EMPTY_LIST.to_string(),
            _ => format!("{}（共 {} 源）", facts::PH_FAMILY_UNREACHABLE, total),
        }
    }
}

/// 取消在途的返回(绝对已探计数进话术,零残留的"探到哪了"如实报)。
#[derive(Debug)]
pub struct Cancelled {
    pub probed: usize,
}

/// 逐源全探一族(源清单与顺序 = `facts::PROVIDERS_*`,单源零重试 —— hanxi 同档)。
/// `pub` 只为判据直喂空清单构造配置事故档(公共 API 走 const 清单,天然到不了这一支)。
pub fn run_family(
    probe: &dyn RemoteProbe,
    cancel: &Cancel,
    sources: &[(&'static str, &'static str)],
    family: u8,
    done_before: usize,
) -> Result<FamilyRun, Cancelled> {
    let name = if family == 4 { "v4" } else { "v6" };
    if sources.is_empty() {
        // 空源表防御(hanxi service.go:210-212):配置事故按 unreachable 落,绝不假成功。
        return Ok(FamilyRun {
            family: name,
            verdict: facts::FAMILY_UNREACHABLE,
            answer: None,
            rows: Vec::new(),
        });
    }
    let mut rows = Vec::with_capacity(sources.len());
    for (i, (url, hanxi)) in sources.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(Cancelled {
                probed: done_before + i,
            });
        }
        let row = match probe.get(url, cancel) {
            Ok(body) => {
                let trimmed = body.trim();
                if trimmed.is_empty() {
                    Row::Empty
                } else {
                    match family {
                        4 => parse::extract_ipv4(trimmed)
                            .map(Row::Answered)
                            .unwrap_or_else(|| Row::Unparsed(excerpt(trimmed))),
                        _ => parse::extract_ipv6(trimmed)
                            .map(Row::Answered)
                            .unwrap_or_else(|| Row::Unparsed(excerpt(trimmed))),
                    }
                }
            }
            Err(ProbeFail::Timeout) => Row::Timeout,
            Err(ProbeFail::Failed(detail)) => Row::Error(detail),
        };
        rows.push(SourceRow {
            order: i + 1,
            url,
            hanxi,
            row,
        });
    }
    let answers = rows
        .iter()
        .filter_map(|r| r.row.ip().map(|ip| ip.to_string()))
        .collect::<Vec<String>>();
    let mut distinct: Vec<String> = Vec::new();
    for a in &answers {
        if !distinct.iter().any(|d| d == a) {
            distinct.push(a.clone());
        }
    }
    let (verdict, answer) = match distinct.len() {
        0 => (facts::FAMILY_UNREACHABLE, None),
        1 => (facts::FAMILY_ANSWERED, Some(distinct.remove(0))),
        // 硬口径①:differing **没有**族答案 —— 挑一个当答案的通路在类型层就不存在。
        _ => (facts::FAMILY_DIFFERING, None),
    };
    Ok(FamilyRun {
        family: name,
        verdict,
        answer,
        rows,
    })
}

// ---------------------------------------------------------------------------
// ip.query 主程(闸 → v4 → v6 → 聚合)
// ---------------------------------------------------------------------------

pub fn query(eng: &Engine, args: &Value) -> Result<Value, String> {
    if !args.is_object() {
        return Err(format!(
            "ip.query 无参数,参数必须是对象(收到 {} 型)",
            shape(args)
        ));
    }
    // 红线序①:闸先于腿。
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(v) => return Ok(v),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision));
    }
    let probe = match &eng.probe {
        Some(p) => p.clone(),
        None => {
            return Ok(json!({
                "ok": false,
                "stage": "unwired",
                "unwired": facts::PH_UNWIRED_PROBE,
                "missing": facts::WIRING_ITEMS,
                "gate": "已过闸：本轮一个 GET 都没发,缺的是出网腿不是许可",
            }))
        }
    };
    let total = facts::PROVIDERS_V4.len() + facts::PROVIDERS_V6.len();
    let v4 = match run_family(probe.as_ref(), &eng.cancel, facts::PROVIDERS_V4, 4, 0) {
        Ok(r) => r,
        Err(c) => return Err(cancelled_msg(&c, total)),
    };
    let v6 = match run_family(
        probe.as_ref(),
        &eng.cancel,
        facts::PROVIDERS_V6,
        6,
        facts::PROVIDERS_V4.len(),
    ) {
        Ok(r) => r,
        Err(c) => return Err(cancelled_msg(&c, total)),
    };

    // 红线序④:两族全不可达 = "判不了" = Err,绝不演成空表/空答案。
    if v4.verdict == facts::FAMILY_UNREACHABLE && v6.verdict == facts::FAMILY_UNREACHABLE {
        return Err(aggregate_err(&v4, &v6));
    }

    let partial =
        v4.verdict == facts::FAMILY_UNREACHABLE || v6.verdict == facts::FAMILY_UNREACHABLE;
    let says = overall_says(&v4, &v6);
    Ok(json!({
        "ok": true,
        "fetchedAtMs": (eng.now)(),
        "publicIpv4": v4.answer,
        "sourceV4": answer_source(&v4),
        "publicIpv6": v6.answer,
        "sourceV6": answer_source(&v6),
        "v4": section(&v4),
        "v6": section(&v6),
        "partial": partial,
        "says": says,
        "discipline": facts::TRUTH_DISCIPLINE,
    }))
}

fn cancelled_msg(c: &Cancelled, total: usize) -> String {
    format!("{}（已探 {}/{} 源）", facts::PH_CANCELLED, c.probed, total)
}

/// 全部不可达的 Err 串:头 = "判不了"话术,尾 = 逐源档位明细
/// (hanxi errors.Join 聚合"哪个源怎么挂的" service.go:95/:195 的屏上等价物)。
fn aggregate_err(v4: &FamilyRun, v6: &FamilyRun) -> String {
    let mut reasons = Vec::new();
    for fam in [v4, v6] {
        for r in &fam.rows {
            reasons.push(format!("{}={}", r.url, r.row.outcome()));
        }
    }
    if reasons.is_empty() {
        reasons.push("两族源清单均为空(配置事故)".to_string());
    }
    format!("{}（逐源：{}）", facts::PH_ALL_DEAD, reasons.join("；"))
}

fn answer_source(fam: &FamilyRun) -> Option<&'static str> {
    if fam.verdict != facts::FAMILY_ANSWERED {
        return None;
    }
    // 一致时"来源"仍逐源列(可能多个源同值),JSON 里给全列,单源字段取首个仅作兼容位。
    fam.answered().first().map(|(url, _)| *url)
}

fn section(fam: &FamilyRun) -> Value {
    json!({
        "family": fam.family,
        "verdict": fam.verdict,
        "answer": fam.answer,
        "answerSources": fam.answered().iter().map(|(u, _)| *u).collect::<Vec<&str>>(),
        "says": fam.says(),
        "sources": fam.rows.iter().map(|r| json!({
            "order": r.order,
            "url": r.url,
            "hanxi": r.hanxi,
            "outcome": r.row.outcome(),
            "ip": r.row.ip(),
            "detail": r.row.detail(),
        })).collect::<Vec<Value>>(),
    })
}

/// 总结论(单族失败降级话术两条逐字对 hanxi :180/:182;"不选代表"在 differing 支上屏)。
fn overall_says(v4: &FamilyRun, v6: &FamilyRun) -> String {
    let clause = |fam: &FamilyRun, label: &str| -> String {
        match fam.verdict {
            facts::FAMILY_ANSWERED => format!("{label}={}", fam.answer.clone().unwrap_or_default()),
            facts::FAMILY_DIFFERING => format!("{label}多源不一致（逐源列出，不选代表）"),
            _ => format!("{label}本族判不了（全部源不可达，非「没有这个地址」）"),
        }
    };
    let mut s = format!("出口判定：{}；{}", clause(v4, "IPv4"), clause(v6, "IPv6"));
    if v4.verdict != facts::FAMILY_UNREACHABLE && v6.verdict == facts::FAMILY_UNREACHABLE {
        s.push_str(" —— IPv6 未开通/被拦截属常态，非故障（hanxi service.go:180 Info 档同判）");
    } else if v4.verdict == facts::FAMILY_UNREACHABLE {
        s.push_str(" —— IPv4 全灭仅剩 IPv6，值得警惕，降级成功不是全绿（hanxi service.go:182 Warn 档同判）");
    }
    s
}

// ---------------------------------------------------------------------------
// 闸(portkill kill.rs:464-494 双闸形制的 Network 档简化:一键,无 destructive 总闸)
// ---------------------------------------------------------------------------

fn gate_decision(eng: &Engine) -> Result<bg_kernel::capswitch::Decision, Value> {
    use bg_kernel::capswitch::{check, Capability};
    let Some(root) = eng.state_root.as_deref() else {
        return Err(json!({
            "ok": false,
            "stage": "unwired",
            "unwired": facts::PH_UNWIRED_GATE,
            "missing": facts::WIRING_ITEMS,
            "probeCalls": 0,
        }));
    };
    Ok(check(root, Capability::PublicIp))
}

fn gate_refusal(decision: &bg_kernel::capswitch::Decision) -> Value {
    json!({
        "ok": false,
        "stage": "gate",
        // 任务书红线②:拒因原文直达机主,Display 一字不动进 decision 与话术。
        "decision": decision.to_string(),
        "says": format!("{}{decision}", facts::PH_GATE),
        "probeCalls": 0,
    })
}

// ---------------------------------------------------------------------------
// 小件
// ---------------------------------------------------------------------------

/// 正文摘录:压平换行 + 截断(屏与日志同一件,不再有第二形态)。
fn excerpt(s: &str) -> String {
    let flat = s.split_whitespace().collect::<Vec<&str>>().join(" ");
    clip(&flat, facts::EXCERPT_MAX_CHARS)
}

/// 按**字符**数截断(不按字节:UTF-8 中间切开会炸出非法串)。
fn clip(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut: String = s.chars().take(max_chars).collect();
    format!("{cut}…")
}

/// 类型名只出形状词,绝不出值(拒语进日志不回显载荷,portkill json_shape 同纪律)。
fn shape(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
