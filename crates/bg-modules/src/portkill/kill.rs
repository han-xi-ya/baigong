//! portkill **执行档**(D57a ④)—— 二段式协议的全部判据:能力开关双闸 → 一次性令牌 →
//! 三指纹实况复核 → 拒杀名单复核 → 引擎动作 → 四件套回执。
//!
//! **本文件零杀伤**:结束进程的效果件在 `bg_win32::terminate`(经装配根实现的
//! [`KillExec`] 接缝进来,形制同查询档的 `PortProbe` —— 方言只交判据与形状,
//! gate 边表已禁止 bg-modules→bg-win32)。这里发生的一切都可离线表驱动测。
//!
//! # 五道序(逐条对任务书验收项;顺序即红线,单测钉死)
//! 1. **能力开关双闸先行**(bg_kernel::capswitch,`Tier::Kill` = grants 显式 true ∧
//!    destructive.json 总闸开):`!is_allowed()` 时**拒因原文直达屏**(`Decision` 的
//!    Display 一字不折叠),并且 **prepare 不发票、execute 不烧票** —— 撤闸是机主即时
//!    权利,不该产生"令牌被无权通道消耗"的副作用(hanxi `tools_portkill.go:182-196`
//!    「机主总闸先于 token 消费」同判);
//! 2. **prepare 发一次性令牌**:绑定 pid + 镜像路径 + 启动时刻三指纹(照 hanxi
//!    `guarded.go:167-178` `killToken`),有效期 [`TOKEN_TTL_MS`] = 120s,在途上限
//!    [`MAX_TOKENS`] = 64,超限先扫(过期未消费 + 出审计窗的已消费)后仍满才拒发
//!    (`guarded.go:158-166` 修复后的真承诺);**明文令牌只出现在 prepare 回执**,
//!    留档一律 [`Token::ref_hash`](`guarded.go:172` 原注);
//! 3. **execute 消费 = 四态**:`ok/used/expired/unknown`(`guarded.go:180-186` 同谱,
//!    审计归因各是各的);**一经尝试即置 used,此后任何失败都不返还令牌**
//!    (`guarded.go:238-240`:杜绝"失败重试"变无限重放);
//! 4. **实况复核**:目标没了 → 中止(说"已不存在/PID 被回收",票已烧);接缝报**看不见身份**
//!    (更高完整性)→ 中止,这条**不是**"没人占用"也不是"可以杀";三指纹比对
//!    (路径逐字符大小写不敏感全等 + 时刻 |Δ|≤[`FP_START_TOLERANCE_MS`] —— 容差口径
//!    与引擎 `terminate.rs:1106-1119` 同源,任何一侧缺值都如实降级/拒,不猜);
//!    命中拒杀名单按**实况**再判一遍(hanxi A4:`tools_portkill.go` 执行段——签发后清单
//!    不变,判定必须建立在当前指纹上);
//! 5. **动作与回执**:默认档先礼后兵(投窗→宽限→强杀),`immediate` 必须显式说出
//!    (装配根 `terminate_flow` 同红线);回执按引擎四件套(stage/ended/forced/
//!    survivors+failures)说话,**任何一档都不写无条件"成功"** —— `already_gone`
//!    什么都没做、survivors 非空是没杀干净,那两句谎在回执在场时必假。
//!
//! # 三条本家自立的收紧(相对 hanxi,判据各钉各的)
//! - **豁免位零复用**(任务书第④档红线 4):`terminate_no_ask`/`remember`/`skip_confirm`
//!   一类参数在 kill.* 上**当场拒**——端口查杀的对象是"任意占用该端口的进程",
//!   不是托管模块自己的实例,误豁免的代价不同量级;本文件不存在读它的任何路径;
//! - **每次 execute 至多结束一个进程**(token 绑单 pid;整树是引擎另一入口,
//!   本档不声明、不接线、不预留参数);
//! - **令牌参数走注入面白名单**(同端口的纪律):非 ASCII 十六进制形态一律拒,拒语不回显。

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::spec;
use super::Engine;

// ---------------------------------------------------------------------------
// 常量(逐项带出处;与引擎/gate 侧同值的写"不许漂")
// ---------------------------------------------------------------------------

/// 一次性确认 token 的存活窗口 = 120s(hanxi `guarded.go:153-156` 原文理由:覆盖一次
/// "读完占用清单→决策→回发 execute" 的真实往返,又短到泄出的 token 在下一轮对话前必失效)。
pub const TOKEN_TTL_MS: u64 = 120_000;
/// 在途 token 硬上限(hanxi `guarded.go:162-166`:防备好却不 execute 的会话堆积;
/// 先扫后判,清扫后仍满才拒发 —— 拒语里"等过期再来"此刻是真承诺)。
pub const MAX_TOKENS: usize = 64;
/// 已消费条目的审计保留窗 = 2×TTL(hanxi `guarded.go:266-269`:窗内对同一枚的再次
/// 消费仍可归因"已被使用",而不是退化成"不存在")。
pub const AUDIT_WINDOW_MS: u64 = 2 * TOKEN_TTL_MS;
/// 启动时刻比对容差 = 1000ms(**与引擎 `bg_win32::terminate::terminate_inner` 的
/// `identity_matches` 同源**(terminate.rs:1106-1115),两侧不许漂):超过即"原进程已退、
/// PID 被复用"档;令牌有时刻而现场读不出 = 身份弱了一档,同样拒。
pub const FP_START_TOLERANCE_MS: i64 = 1_000;
/// 默认宽限 = 2000ms(**与引擎 `DEFAULT_GRACE_MS` 同值不许漂**;投窗后目标自退则不动
/// `TerminateProcess`,超时才强杀)。
pub const GRACE_MS_DEFAULT: u64 = 2000;

/// kill.* 一律拒收的"预豁免"参数名(红线 4 的机械面):这些键出现在 args 里就是想把
/// 托管家族那套「以后这个模块不再问」搬进端口查杀 —— 当场拒手,并说出为什么。
pub const EXEMPTION_KEYS: &[&str] = &[
    "remember",
    "no_ask",
    "terminate_no_ask",
    "skip_confirm",
    "confirmed",
    "auto",
];

/// 豁免拒语(单源;判据按它扫"本家不认任何预豁免"。措辞刻意避开"查杀"族词:
/// 这条串会进 port.plan 的下发面,而查询通道按最严词表扫,红线的**内容**说死,
/// 词表闸不被自家声明误伤)。
pub const EXEMPTION_REFUSAL: &str =
    "本档的结束动作不接受任何预豁免/免确认参数(terminate_no_ask 那套豁免属于托管实例通道;此处对象是任意占用端口的进程,误豁免的代价不同量级)";

// ---------------------------------------------------------------------------
// KillExec 接缝(装配根实现;形制同 PortProbe —— 效果件住装配根)
// ---------------------------------------------------------------------------

/// 一次实况身份探测的返回值(装配根从 `bg_win32::terminate::probe_target` 投影;
/// 字段对应关系在汇报的 A 系列条目里给死)。
#[derive(Debug, Clone)]
pub struct LiveProbe {
    /// 进程对象还在不在(`probe_target` 的 `NotFound` 档 = false)。
    pub present: bool,
    /// 身份看得见吗:更高完整性/受保护导致路径与时刻取不到时 false
    /// (对应 `Presence::Denied` / `image_path=None`)。**不是**"不在场",更不是"可以杀"。
    pub visible: bool,
    pub name: Option<String>,
    pub image_path: Option<String>,
    /// 启动时刻(UNIX ms;取不到 = None,复核按降级/拒的成文档走)。
    pub started_at_ms: Option<u64>,
    /// 拒杀名单结论(装配根从 `KillGate::current().check(...)` 的 `DenyReason` Display 直译;
    /// Some = **永久拒杀档**,屏上带原话)。**只由名单产生** —— 探测故障不许借这条道
    /// (把"句柄打不开"说成"被永久拒杀"是档案 #25/#28 那一族假话)。
    pub deny: Option<String>,
    /// 实况探测本身的故障原文(2026-12-07 与主会话对齐新增):`probe_target` 返回
    /// `AccessDenied`(需管理员)/`Win32` 等非"不存在"错误时,装配根放这里,
    /// `present` 按探测失败给 false。**方言据此分档**:`gone` 与"权限档读不全"两话术
    /// 永不互混,原话直达屏。探测成功时为 None。
    pub probe_error: Option<String>,
}

/// 一次结束动作的请求(mode 只此两值;`immediate` 必须显式)。
#[derive(Debug, Clone)]
pub struct KillRequest {
    pub pid: u32,
    pub name: String,
    pub image_path: Option<String>,
    pub started_at_ms: Option<u64>,
    /// "graceful_then_force" | "immediate_force"(值集 = [`MODES`],引擎 label 同谱)。
    pub mode: &'static str,
    pub grace_ms: u64,
    /// 审计署名(装配根填固定字面,如 "baigong:portkill")。
    pub actor: &'static str,
}

/// 引擎动作的回执四件套(装配根从 `TerminateReport`/`TerminateError` 投影)。
#[derive(Debug, Clone)]
pub struct KillReceipt {
    /// false = **根本没有动手**(引擎闸前拒手:名单/身份不足/PID 复用),`why` 给原话;
    /// true = 已动手或确认无需动手,成不成功看 stage 与 survivors。
    pub acted: bool,
    /// 引擎 stage label:`already_gone`/`exited_gracefully`/`forced_immediate`/
    /// `forced_no_window`/`forced_after_grace`(拒手时 = 拒因码,见 [`KillReceipt::says`])。
    pub stage: String,
    pub posted_windows: u32,
    pub waited_ms: u64,
    pub ended: Vec<u32>,
    pub forced: Vec<u32>,
    pub survivors: Vec<u32>,
    pub failures: Vec<String>,
    pub why: Option<String>,
}

/// 屏上话术总闸:任何一支都不许出现无条件"成功"。
impl KillReceipt {
    pub fn says(&self) -> String {
        if !self.acted {
            return format!(
                "百工什么都没做 —— {}",
                self.why.clone().unwrap_or_else(|| "执行侧拒手".into())
            );
        }
        let base = match self.stage.as_str() {
            "already_gone" => "它本来就已经退了:本次没有结束任何进程".to_string(),
            "exited_gracefully" => "目标已自行退出(未动用 TerminateProcess)".to_string(),
            s if s.starts_with("forced") => format!(
                "已结束(走的是强杀通道:{s},投窗 {} 个、等了 {}ms)",
                self.posted_windows, self.waited_ms
            ),
            s => format!("回执档位 {s}"),
        };
        if !self.survivors.is_empty() || !self.failures.is_empty() {
            return format!(
                "{base};**没有杀干净**:仍在场 {:?},失败 {:?}",
                self.survivors, self.failures
            );
        }
        base
    }
}

/// 装配根实现的杀伤效果件。**方言层永不直接触碰进程**。
pub trait KillExec: Send + Sync {
    /// 只读实况探测(等价 `bg_win32::terminate::probe_target` 的投影;零副作用)。
    fn probe(&self, pid: u32) -> LiveProbe;
    /// 真动作:结束**这一个** pid(等价 `terminate_target` 单目标档;子孙只报告不动)。
    fn kill(&self, req: &KillRequest) -> KillReceipt;
}

/// 动作模式值集(审计 label 与引擎 `TerminateMode::label()` 同谱,不许漂)。
pub const MODES: [&str; 2] = ["graceful_then_force", "immediate_force"];
const ACTOR: &str = "baigong:portkill";

// ---------------------------------------------------------------------------
// 一次性令牌库(载体形制照装配根 `Core::kill_tokens`:明文身份不过 serde 边界、
// 消费即取走;这里在它之上补 hanxi MCP 的 TTL/四态/审计窗三件语义)
// ---------------------------------------------------------------------------

/// 一枚绑定完整三指纹的一次性授权。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub id: String,
    /// sha 类摘要前缀(留档/审计关联用;明文 id 不进任何日志形制,hanxi `guarded.go:172`)。
    pub ref_hash: String,
    pub port: u16,
    pub pid: u32,
    pub name: Option<String>,
    pub image_path: Option<String>,
    pub started_at_ms: Option<u64>,
    pub issued_ms: u64,
    pub used: bool,
}

/// 一次消费的裁决(四态谱,hanxi `guarded.go:180-186` 同形)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Consume {
    Unknown,
    Used,
    Expired,
    /// 消费成功;条目已置 used(此后任何失败都不返还)。
    Ok(Token),
}

impl Consume {
    /// 拒语(单源;判据扫它不含执行谎报词)。
    pub fn why(&self) -> &'static str {
        match self {
            Consume::Unknown => "令牌不存在、已随进程重启作废,或已出审计窗 —— 请先 prepare",
            Consume::Used => "令牌已被使用(一次性令牌不可复用,请重新 prepare 获取新令牌)",
            Consume::Expired => "令牌已过期,请重新 prepare 获取新令牌",
            Consume::Ok(_) => "",
        }
    }
    pub fn outcome_key(&self) -> &'static str {
        match self {
            Consume::Unknown => "unknown",
            Consume::Used => "used",
            Consume::Expired => "expired",
            Consume::Ok(_) => "consumed",
        }
    }
}

/// 发放/消费库(内存态;进程重启所有令牌自然作废,无落盘泄露面 —— hanxi
/// `guarded.go:189-191` 同取舍)。
pub struct Book {
    inner: Mutex<HashMap<String, Token>>,
    /// 时钟缝:判据注入假钟测过期;生产走系统钟。
    now_ms: fn() -> u64,
    ttl_ms: u64,
    max: usize,
    seq: AtomicU64,
}

pub fn real_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 令牌 id 熵源说明(与 hanxi 的一处形制分歧):hanxi 用 crypto/rand 16B;bg-modules
/// 依赖表里没有 rand crate(也不许加),这里用**两枚独立种子的 SipHash**(std
/// `RandomState` 每进程随机密钥)拼 128bit hex —— 对同进程的装配根不可预测性一致,
/// 跨进程的"猜 token"面等价(都要 2^128)。生成失败无路径(std hash 不返错)。
fn token_id(seq: u64) -> (String, String) {
    let h1: u64 =
        std::collections::hash_map::RandomState::new().hash_one((std::process::id(), seq, "issue"));
    let h2: u64 =
        std::collections::hash_map::RandomState::new().hash_one((std::process::id(), seq, "aux"));
    let id = format!("{h1:016x}{h2:016x}");
    let hr: u64 = std::collections::hash_map::RandomState::new().hash_one((&id, "ref"));
    (id, format!("{hr:016x}"))
}

/// 令牌参数注入面白名单:32 位十六进制(生成侧同形制),别的形状当场拒、不回显。
pub fn parse_token_arg(value: Option<&Value>) -> Result<String, String> {
    let v = value.ok_or_else(|| "缺 token 参数".to_string())?;
    let Some(s) = v.as_str() else {
        return Err("token 必须是 prepare 回执里的字符串".into());
    };
    if s.is_empty() || s.len() > 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("token 形状不合法(非十六进制令牌形态,内容不回显)".into());
    }
    Ok(s.to_string())
}

impl Book {
    /// 生产库(TTL 120s / 上限 64 / 系统钟)。
    pub fn production() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            now_ms: real_now_ms,
            ttl_ms: TOKEN_TTL_MS,
            max: MAX_TOKENS,
            seq: AtomicU64::new(0),
        }
    }
    /// 判据库:注入时钟与 TTL(过期即废/审计窗都是表驱动靶)。
    pub fn with_clock(now_ms: fn() -> u64, ttl_ms: u64) -> Self {
        Self {
            inner: Mutex::<HashMap<String, Token>>::new(HashMap::new()),
            now_ms,
            ttl_ms,
            max: MAX_TOKENS,
            seq: AtomicU64::new(0),
        }
    }

    fn now(&self) -> u64 {
        (self.now_ms)()
    }

    /// 先扫后判(hanxi `guarded.go:262-269` sweep 的两类回收:过期未消费、出审计窗的已消费)。
    fn sweep_locked(map: &mut HashMap<String, Token>, now: u64, ttl: u64) {
        map.retain(|_, t| {
            if t.used {
                t.issued_ms + 2 * ttl > now
            } else {
                t.issued_ms + ttl > now
            }
        });
    }

    /// 发放:绑定三指纹;在途超限先扫再判,仍满才拒(拒语 = 真承诺)。
    pub fn issue(
        &self,
        port: u16,
        pid: u32,
        name: Option<String>,
        image_path: Option<String>,
        started_at_ms: Option<u64>,
    ) -> Result<Token, String> {
        let mut map = self.inner.lock().unwrap();
        let now = self.now();
        Book::sweep_locked(&mut map, now, self.ttl_ms);
        if map.len() >= self.max {
            return Err(format!(
                "在途确认令牌已满({} 枚上限,过期令牌已自动清扫仍满)—— 请等旧令牌过期({} 秒)后重新 prepare",
                self.max,
                self.ttl_ms / 1000
            ));
        }
        for _ in 0..8 {
            let seq = self.seq.fetch_add(1, Ordering::Relaxed);
            let (id, ref_hash) = token_id(seq);
            if map.contains_key(&id) {
                continue; // 概率可忽略,撞到就换一枚
            }
            let t = Token {
                id: id.clone(),
                ref_hash,
                port,
                pid,
                name,
                image_path,
                started_at_ms,
                issued_ms: now,
                used: false,
            };
            map.insert(id, t.clone());
            return Ok(t);
        }
        Err("令牌生成连续撞车(不可能路径),已中止".into())
    }

    /// 机主取消:票作废(terminate_flow `stage=="cancel"` 同义:留着 = 下次可跳过确认)。
    pub fn cancel(&self, id: &str) -> bool {
        self.inner.lock().unwrap().remove(id).is_some()
    }

    /// **四态消费,先归因后清扫**(hanxi `guarded.go:240-260` 逐条):
    /// 条目在手 → used 归因"已被使用" → 过期归因"已过期"(并删) → 否则置 used 交付。
    /// 一经尝试即 used:后续引擎任何失败都不返还令牌(杜绝失败重试变无限重放)。
    pub fn consume(&self, id: &str) -> Consume {
        let mut map = self.inner.lock().unwrap();
        let claimed = map.get_mut(id);
        let outcome = match claimed {
            None => Consume::Unknown,
            Some(t) if t.used => Consume::Used,
            Some(t) if self.now() > t.issued_ms + self.ttl_ms => Consume::Expired,
            Some(t) => {
                t.used = true;
                Consume::Ok(t.clone())
            }
        };
        // 归因完成后清扫(过期条目自此真正离场;同枚再 consume 退化为 unknown)。
        let now = self.now();
        Book::sweep_locked(&mut map, now, self.ttl_ms);
        if matches!(outcome, Consume::Expired) {
            map.remove(id);
        }
        outcome
    }

    /// 在途枚数(判据与面板用)。
    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// ---------------------------------------------------------------------------
// 三指纹复核(纯函数;容差与降级口径与引擎同源,见文件头注)
// ---------------------------------------------------------------------------

/// 复核裁决:比对失败的**每一项**都点名(任务书:说清是哪一项不符)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FpVerdict {
    /// 三指纹齐且全等(时刻按容差)。
    Match,
    /// prepare 时系统给不出启动时刻 → 复核降级为"仅比对镜像路径"(hanxi `guarded.go:176`
    /// startedAt 零值同档),屏上说清降了一档。
    DegradedNoStart { says: &'static str },
    /// 有不符项:Vec<(字段, 原话)>。
    Mismatch(Vec<(&'static str, String)>),
}

pub fn fingerprint_check(tok: &Token, live: &LiveProbe) -> FpVerdict {
    let mut mismatches: Vec<(&'static str, String)> = Vec::new();
    match (tok.image_path.as_deref(), live.image_path.as_deref()) {
        (Some(t), Some(l)) if !t.eq_ignore_ascii_case(l) => {
            mismatches.push(("imagePath", format!("可执行路径已变:确认时 {t},现在 {l}")))
        }
        (Some(_), None) => mismatches.push((
            "imagePath",
            "现场已读不到镜像路径,无法确认仍是同一个进程".to_string(),
        )),
        // 全等 / 两侧都缺(后者不可能到这里:prepare 无路径不发票;防御档静默过)
        _ => {}
    }
    match (tok.started_at_ms, live.started_at_ms) {
        (Some(a), Some(b)) => {
            let drift = a as i64 - b as i64;
            if drift.abs() > FP_START_TOLERANCE_MS {
                mismatches.push((
                    "startedAtMs",
                    format!(
                        "启动时刻差 {}ms(> {FP_START_TOLERANCE_MS}ms 容差):原进程已退,PID 被复用",
                        drift.abs()
                    ),
                ));
            }
        }
        (Some(_), None) => mismatches.push((
            "startedAtMs",
            "现场已读不到启动时刻,无法确认仍是同一个进程".to_string(),
        )),
        (None, _) => {}
    }
    if !mismatches.is_empty() {
        return FpVerdict::Mismatch(mismatches);
    }
    if tok.started_at_ms.is_none() {
        return FpVerdict::DegradedNoStart {
            says: "prepare 时系统给不出启动时刻:本票的复核降级为仅比对镜像路径",
        };
    }
    FpVerdict::Match
}

// ---------------------------------------------------------------------------
// rpc 装配(kill.prepare / kill.execute / kill.cancel)
// ---------------------------------------------------------------------------

/// 双闸第一行:`bg_kernel::capswitch::check(state_root, Capability::Portkill)`。
/// 本方言可达(bg-modules→bg-kernel 是允许边),所以闸**不需要**等装配根 ——
/// 拒因把 `Decision` 的 Display 原样带上屏,调用方折叠不了它。
fn gate_decision(eng: &Engine) -> Result<bg_kernel::capswitch::Decision, Value> {
    use bg_kernel::capswitch::{check, Capability};
    let Some(root) = eng.state_root.as_deref() else {
        // 状态根未注入 = 闸无法回答 = fail-closed 拒,并说缺哪件
        return Err(json!({
            "ok": false,
            "stage": "unwired",
            "unwired": "能力开关闸的 state_root 未注入,端口查杀一律拒",
            "missing": spec::decl_wiring_missing(),
            "tokenIssued": false,
            "tokenConsumed": false,
        }));
    };
    Ok(check(root, Capability::Portkill))
}

fn gate_refusal(decision: &bg_kernel::capswitch::Decision) -> Value {
    json!({
        "ok": false,
        "stage": "gate",
        // **拒因原文直达机主**(验收红线 1):Display 一字不动地进 decision 与话术,
        // 不折叠成"失败"。
        "decision": decision.to_string(),
        "says": format!("端口查杀未获放行:{decision}"),
        "tokenIssued": false,
        "tokenConsumed": false,
    })
}

/// kill.* 三动词的统一入口(`Engine` 持有 killer 接缝/state_root/令牌库;
/// 生产路径的接线态在 mod.rs 的静态注入位)。
pub fn reply_kill(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    // 豁免参数当场拒(红线 4):任何 kill 调用带预豁免键 = 拒手,不执行后续任何一步。
    if let Some(obj) = args.as_object() {
        if let Some(k) = EXEMPTION_KEYS.iter().find(|k| obj.contains_key(**k)) {
            return Err(format!("参数 {k} 被拒绝:{EXEMPTION_REFUSAL}"));
        }
    }
    match method {
        "kill.prepare" => prepare(eng, args),
        "kill.execute" => execute(eng, args),
        "kill.cancel" => cancel(eng, args),
        other => Err(format!("unknown portkill kill method: {other}")),
    }
}

fn prepare(eng: &Engine, args: &Value) -> Result<Value, String> {
    let port = spec::parse_port_arg(args.get("port"))?;
    // 1) 双闸先行:关闸连票都不发(hanxi A2 同判)
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(v) => return Ok(v),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision));
    }
    // 2) 占用清单:走**查询档同一条 seam**(PortProbe),两档共享一个真值源
    let Some(prober) = &eng.probe else {
        return Ok(unwired_reply(
            port,
            "查询引擎(PortProbe)未注入:没有占用清单就没有目标",
        ));
    };
    let outcome = match prober.query(port) {
        Ok(o) => o,
        // 查不到 ≠ 没人占:错误原文上屏,不发任何票
        Err(detail) => {
            return Ok(json!({
                "ok": false,
                "port": port,
                "stage": "unreadable",
                "error": detail,
                "says": "连接表读不到,无法回答有没有占用 —— 这不是\"没人占用\",也没有发任何令牌",
                "tokenIssued": false,
            }))
        }
    };
    let Some(killer) = &eng.killer else {
        return Ok(unwired_reply(
            port,
            "杀伤执行件(KillExec)未注入:身份复核与动作无人执行",
        ));
    };
    // 3) 逐 pid(去重)实况探测:名单、身份完整度、票
    let mut seen: Vec<u32> = Vec::new();
    let mut rows: Vec<Value> = Vec::new();
    let mut issued = 0usize;
    for occ in &outcome.occupants {
        if seen.contains(&occ.owner.pid) {
            continue;
        }
        seen.push(occ.owner.pid);
        let live = killer.probe(occ.owner.pid);
        let killable = live.present && live.visible && live.deny.is_none();
        let token = if killable && live.image_path.is_some() {
            match eng.book.issue(
                port,
                occ.owner.pid,
                occ.owner.name.clone().or_else(|| live.name.clone()),
                live.image_path.clone(),
                live.started_at_ms.or(occ.owner.started_at_ms),
            ) {
                Ok(t) => {
                    issued += 1;
                    Some(t)
                }
                // 容量拒发也要如实进行(不是静默少一票)
                Err(why) => {
                    rows.push(json!({
                        "pid": occ.owner.pid,
                        "processName": occ.owner.name,
                        "killable": false,
                        "isProtected": false,
                        "denyReason": null,
                        "confirmToken": null,
                        "says": why,
                    }));
                    continue;
                }
            }
        } else {
            None
        };
        rows.push(json!({
            "pid": occ.owner.pid,
            "protocol": occ.proto,
            "family": occ.family,
            "localIp": occ.local_ip,
            "state": occ.state,
            "processName": occ.owner.name.clone().or_else(|| live.name.clone()),
            "imagePath": live.image_path.clone().or_else(|| occ.owner.image_path.clone()),
            "startedAtMs": live.started_at_ms.or(occ.owner.started_at_ms),
            // **执行档字段表位**(验收红线 3):isProtected 随 DenyReason 进本档,
            // 查询档(port.query)依旧没有这两位 —— 两侧判据各钉各的。
            "killable": killable && token.is_some(),
            "isProtected": live.deny.is_some(),
            "denyReason": live.deny.clone(),
            "confirmToken": token.as_ref().map(|t| t.id.clone()),
            "tokenRef": token.as_ref().map(|t| t.ref_hash.clone()),
            "says": if let Some(d) = &live.deny {
                format!("永久拒杀名单命中:{d}(不发放令牌)")
            } else if let Some(err) = &live.probe_error {
                format!("身份探测失败(权限/故障档,不是名单也不是已退出):{err}(不发放令牌)")
            } else if !live.present {
                "读表与探测之间该进程已退出:没有可结束的对象".to_string()
            } else if !live.visible {
                "身份在这台机器的当前权限下读不全:不盲杀,也不发令牌".to_string()
            } else {
                "确认令牌已发放;须经 kill.execute 二次确认才会动手".to_string()
            },
        }));
    }
    Ok(json!({
        "ok": true,
        "port": port,
        "stage": "prepared",
        "verdict": verdict_key(&outcome),
        "rows": rows,
        "tokenIssued": issued,
        "ttlSeconds": eng.book.ttl_ms / 1000,
        "says": if outcome.verdict == "vacant" {
            "四条表源全部读取成功:该端口确证没有占用,没有目标也没有发票".to_string()
        } else if rows.is_empty() {
            "该端口没有查到可发放令牌的目标(占用清单为空或读到的行都不可结束)".to_string()
        } else {
            format!("已侦察 {issued} 枚一次性确认令牌(有效期 {}s,一次性)", eng.book.ttl_ms / 1000)
        },
    }))
}

fn execute(eng: &Engine, args: &Value) -> Result<Value, String> {
    let token_id = parse_token_arg(args.get("token"))?;
    // 1) **执行前第一行 = 双闸**(验收红线 1);关闸不烧票(机主撤闸即时生效的副作用为零)
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(v) => return Ok(v),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision));
    }
    let Some(killer) = &eng.killer else {
        return Ok(unwired_reply(0, "杀伤执行件(KillExec)未注入:令牌未被消耗"));
    };
    // 2) 四态消费:此后任何中止都不返还令牌(防重放的硬保证)
    let tok = match eng.book.consume(&token_id) {
        Consume::Ok(t) => t,
        deny => {
            return Ok(json!({
                "ok": false,
                "stage": "token_denied",
                "outcome": deny.outcome_key(),
                "says": deny.why(),
                "tokenConsumed": !matches!(deny, Consume::Unknown),
            }))
        }
    };
    // 3) 实况复核:探测故障 / 没了 / 看不见 / 指纹变 / 名单命中,各档各说各的,票都已烧。
    let live = killer.probe(tok.pid);
    //    probe_error 先判:主会话装配根的成文档 —— AccessDenied/Win32 走这条,
    //    **不许**混进"已不存在"或"名单拒杀"任何一句。
    if let Some(err) = &live.probe_error {
        return Ok(json!({
            "ok": false,
            "stage": "identity_unavailable",
            "pid": tok.pid,
            "probeError": err,
            "says": format!(
                "该进程的身份探测在当前权限下失败(原话:{err})—— 这是权限/故障档,不是名单拒杀,也不是没人占用;不盲杀,本次令牌已消耗"
            ),
            "tokenConsumed": true,
        }));
    }
    if !live.present {
        return Ok(json!({
            "ok": false,
            "stage": "aborted_identity",
            "pid": tok.pid,
            "says": format!(
                "已安全中止:prepare 时的目标进程 PID {} 现已不存在(可能已退出或 PID 被回收)。本次令牌已消耗,如需继续请重新 prepare。",
                tok.pid
            ),
            "tokenConsumed": true,
        }));
    }
    if !live.visible || live.image_path.is_none() {
        return Ok(json!({
            "ok": false,
            "stage": "identity_unavailable",
            "pid": tok.pid,
            "says": "该进程的身份在当前权限下读不全(路径/时刻取不到)—— 不盲杀。本次令牌已消耗",
            "tokenConsumed": true,
        }));
    }
    if let Some(reason) = &live.deny {
        return Ok(json!({
            "ok": false,
            "stage": "denied_protected",
            "pid": tok.pid,
            "isProtected": true,
            "denyReason": reason,
            "says": format!("拒绝结束:{reason}(判定建立在你刚确认的实况指纹上;本次令牌已消耗)"),
            "tokenConsumed": true,
        }));
    }
    let (fp_key, fp_says) = match fingerprint_check(&tok, &live) {
        FpVerdict::Match => ("match", String::new()),
        FpVerdict::DegradedNoStart { says } => ("degraded", says.to_string()),
        FpVerdict::Mismatch(items) => {
            return Ok(json!({
                "ok": false,
                "stage": "aborted_identity",
                "pid": tok.pid,
                "mismatched": items.iter().map(|(f, d)| json!({"field": f, "detail": d})).collect::<Vec<_>>(),
                "says": format!(
                    "已安全中止(防杀错):{}。本次令牌已消耗,请重新 prepare 确认最新占用者。",
                    items.iter().map(|(_, d)| d.as_str()).collect::<Vec<_>>().join(";")
                ),
                "tokenConsumed": true,
            }));
        }
    };
    // 4) 模式:默认先礼后兵;immediate 必须显式(装配根 terminate_flow 同红线);
    //    未知档**回落并现形**(modeFallback 在场,不静默换档)
    let mode_arg = args.get("mode").and_then(|v| v.as_str());
    let (mode, mode_fallback) = match mode_arg {
        Some("immediate") => (MODES[1], false),
        Some("graceful") | None => (MODES[0], false),
        Some(_) => (MODES[0], true),
    };
    let req = KillRequest {
        pid: tok.pid,
        name: tok.name.clone().unwrap_or_default(),
        image_path: tok.image_path.clone(),
        started_at_ms: tok.started_at_ms,
        mode,
        grace_ms: if mode == MODES[1] {
            0
        } else {
            GRACE_MS_DEFAULT
        },
        actor: ACTOR,
    };
    // 5) 动作 + 四件套回执(谎报词表禁:一切以 stage/survivors 说话)
    let rc = killer.kill(&req);
    let mut out = json!({
        "ok": rc.acted && rc.survivors.is_empty() && rc.failures.is_empty() && rc.stage != "already_gone",
        "stage": rc.stage,
        "pid": tok.pid,
        "port": tok.port,
        "fingerprint": fp_key,
        "ended": rc.ended,
        "forced": rc.forced,
        "survivors": rc.survivors,
        "failures": rc.failures,
        "postedWindows": rc.posted_windows,
        "waitedMs": rc.waited_ms,
        "mode": mode,
        "modeFallback": mode_fallback,
        "says": rc.says(),
        "tokenConsumed": true,
    });
    if !fp_says.is_empty() {
        out["degraded"] = json!(fp_says);
    }
    Ok(out)
}

fn cancel(eng: &Engine, args: &Value) -> Result<Value, String> {
    let token_id = parse_token_arg(args.get("token"))?;
    // 取消不是执行:不过闸、不碰引擎 —— 只是作废(撤票永远是安全方向)。
    Ok(json!({
        "ok": true,
        "stage": "cancel",
        "voided": eng.book.cancel(&token_id),
        "says": "令牌已作废(在场与否不影响:作废只会更安全)",
    }))
}

fn verdict_key(o: &super::ReportView) -> &'static str {
    o.verdict
}

fn unwired_reply(port: u16, why: &str) -> Value {
    json!({
        "ok": false,
        "port": port,
        "stage": "unwired",
        "unwired": why,
        "missing": spec::decl_wiring_missing(),
        "tokenIssued": false,
        "tokenConsumed": false,
    })
}
