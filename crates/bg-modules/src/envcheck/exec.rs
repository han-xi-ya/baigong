//! envcheck **执行档**(装/升,D57b 已批 · 第⑩档)—— npm 白名单全局装/升的全部流程判据。
//!
//! ## 一手基线(2026-12-07 逐文件读 `../hanxi/internal/modules/envcheck/npmtool/`)
//! - **固定 argv 只有两条**(实际同形):装与升都是 `npm install -g <pkg>@latest`
//!   (`manager.go:42-52`,@latest 覆盖式天然幂等);白名单外的第三条模板**不存在**
//!   —— `manager.go:56-59` 的 `npm uninstall -g` 未批 ⇒ 本文件零登记、零拼串、零话术。
//! - **白名单唯一词源**:`manager.go:81-84` 先 `Spec(TrimSpace(id))` 查目录
//!   (`catalog.go:25-28` 两条:claude/codex),查无 ⇒ `未知 npm 工具: %s` **当场拒、
//!   零子进程**;包名一律取自 `catalog.go` 常量,前端传什么都进不了 argv
//!   (`service.go:614-619` 红线注)。
//! - **什么算成功**:`runNpm` 以退出码为准(`npmcmd.go:66-74`):非零/超时/起不来都 Err;
//!   装完**不复检** —— 本档回执只说"命令跑成了",版本卡片属探测面。
//! - **失败话术**:`manager.go:136` `{display} {动作}失败：{err}`、`manager.go:144`
//!   `{display} {动作}完成`、`manager.go:86` 缺 npm ⇒ `未检测到可用的 npm，请先安装 Node.js 后再…`
//!   (汉字符号照抄;「一键」前缀按本家词表规避,判据 `unwired_seam_never_claims_completion`)、
//!   `manager.go:104` 单槽占用 ⇒ `{display} 正在执行{动作}，npm 全局树同一时刻仅支持一个操作`。
//! - **凭据/私有 registry**:查询侧钉死公共 `https://registry.npmjs.org/`
//!   (`npmregistry/remote.go:19,36-37,93-95` HTTPS+host 复验);执行侧 **npm 不传
//!   --registry、不注入任何凭据**(`npmcmd.go:47` 只加 `npm_config_progress/fund=false`)
//!   —— 若机主 .npmrc 配了私有源,由 npm 自己按其配置走,百工不掺手(裁决归机主,见汇报)。
//!
//! ## 本家的四条纪律(判据逐条对名,全在 `tests/envcheck_spec.rs`)
//! 1. **能力闸先行**:`bg_kernel::capswitch::check(state_root, Capability::Envcheck)`
//!    (`Tier::Mutate`,键 "envcheck";D57b「装/升」)每动词**现调**,无缓存,拒因
//!    `Decision` Display 原文上屏(wsl/portkill 双闸同形制);
//! 2. **白名单当场拒**:名单外 id ⇒ `stage:"refused"` + `spawned:false`,接缝计数为零;
//!    `version`/`path`/`registry` 一类额外参数**形状闸直接拒手**(比 hanxi 更严一档的
//!    本家自立,portkill `EXEMPTION_KEYS` 先例);
//! 3. **不可取消段如实声明**:子进程一经发起不可撤销(片内无取消通道,10 分钟预算由
//!    执行件封顶),每一枚回执都带 `cancellable:false`;发起前的每一档拒手都带
//!    `spawned:false`,屏上能分辨"没跑"与"跑砸了";
//! 4. **缺件绝不谎报**:执行缝(`bg-process` 子进程件)或闸目录未注入 ⇒ `stage:"unwired"`
//!    结构化拒,零子进程、零完成式话术(`FORBIDDEN_CLAIMS` 整表扫非终态回执)。
//!
//! ## 与 hanxi 的两处形状差(都是本家轨道逼的,逐条成文)
//! - hanxi 是「受理即返 + 事件流(`manager.go:124-150` `envcheck:npm-tool-*`)」;百工
//!   rpc 一问一答,本档取**同步终态**形制(调用在途 = 屏幕等回执),事件流不在本波
//!   (R 条目给装配根:件内 10 分钟预算封顶,勿把超时挪给方言层);
//! - hanxi 单槽靠 goroutine defer 释放;本档用 **Drop 守卫**释放(panic 也不留占位)。
//!
//! ## 红线①延续
//! 本文件的每一枚**非终态**回执都不许出现"已安装/安装完成/升级完成…"完成式
//! (`facts::FORBIDDEN_CLAIMS` 整表扫);完成式只许在接缝回报成功的终态出现。
//! **卸载相关的一个字都不许出现**——不是"登记后拒绝",是**没有登记位**
//! (`EXEC_VERBS` 只有两颗;`npm.uninstall` 一类名字在路由处就吃 unknown-method)。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use bg_kernel::capswitch::{check, Capability, Decision};
use serde_json::{json, Value};

use super::facts;

/// 执行缝(装配根实现;闸在方言层,接缝不判授权 —— wsl::WslActions 同式)。
/// 效果件住装配根:LookPath 走 `bg_win32`,子进程走 `bg-process`(D60 禁边,同
/// `collect::DetectProbe` 的分工;缺件逐字签名见交付汇报 R 条目)。
pub trait NpmExec: Send + Sync {
    /// PATH 里找 npm(hanxi `npmcmd.go:27` `lookNpm = exec.LookPath`)。
    /// 这是**唯一允许的先于子进程探测**;false ⇒ 走 `precheck` 拒档,零 spawn。
    fn npm_available(&self) -> bool;
    /// 跑一次 `npm <args>`(hanxi `defaultRunNpm:38-75`):
    /// Ok(合并输出尾部 ≤1200B)/ Err(原因**原文**,含超时/非零退出的旧仓话术)。
    /// **契约**:10 分钟预算、`.cmd/.bat` 经 `cmd /C`、CREATE_NO_WINDOW、
    /// `npm_config_progress=false npm_config_fund=false`(`npmcmd.go:46-47,79-90`)
    /// 全在件内;**不支持中途取消**,由本档如实声明。
    fn run(&self, args: &[&str]) -> Result<String, String>;
}

/// 已批准的写动词(词表单源 `spec::EXEC_VERBS`;**没有第三颗** —— 卸未批)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Install,
    Upgrade,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Upgrade => "upgrade",
        }
    }
    /// 话术用词(hanxi `manager.go:152-160` `kindText` 的两条;第三条不存在)。
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Install => "安装",
            Self::Upgrade => "升级",
        }
    }
    pub fn from_method(method: &str) -> Option<Self> {
        match method {
            "npm.install" => Some(Self::Install),
            "npm.upgrade" => Some(Self::Upgrade),
            _ => None,
        }
    }
}

/// 回执档位键(单源;`gate`/`unwired` 是授权/接线态,`refused`/`precheck`/`busy` 是
/// 同步拒手,`done`/`failed` 是仅有的两个终态 —— 判据扫全表防造第五种拒档)。
pub const STAGES: &[&str] = &[
    "gate", "unwired", "refused", "precheck", "busy", "done", "failed",
];

/// 不可取消段的成文声明(每一枚回执原样携带 `cancellable:false`,此句进 plan 屏)。
pub const CANCELLATION_NOTE: &str =
    "npm 子进程一经发起即不可取消:本档无取消通道,10 分钟预算由执行件封顶(hanxi npmcmd.go:18,39);发起前各档拒手均保证零子进程";

/// 执行档缺件清单(结构化 unwired 回执引用;点名到采集件,同 collect 三缝口径)。
pub const WIRING_ITEMS: &[&str] = &[
    "bg_process 长任务子进程(10min 预算 + cmd /C 包装 + CREATE_NO_WINDOW + 逐行读管道,旧仓 npmcmd.go:38-99)",
    "bg_win32::path::look_path(npm_available 一侧,PATH 搜索,旧仓 npmcmd.go:27)",
    "bg_kernel::capswitch 闸目录 state_root(envcheck 键的授权档所在)",
];

/// 单槽占位(hanxi `manager.go:32-38` operationState:在途者给 busy 话术用)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Busy {
    /// 操作号(释放时按号核对,绝不误放别人的槽)。
    pub op: u64,
    /// 在途工具展示名(取自目录常量,非用户输入)。
    pub display: &'static str,
    pub kind: Kind,
}

/// 执行引擎(显式持缝与槽,判据自造实例互不踩;wsl/portkill Engine 同式)。
pub struct Engine {
    pub npm: Option<Arc<dyn NpmExec>>,
    pub state_root: Option<PathBuf>,
    /// npm 全局树单槽(hanxi `manager.go:30-31` operationMu/currentOp):
    /// 生产路径由 mod.rs 静态位共享一把;跨目录条目也共抢这一把(旧仓注:
    /// %AppData%\npm 与全局 node_modules 同树,并行写会互踩)。
    pub busy: Arc<Mutex<Option<Busy>>>,
}

impl Engine {
    pub fn detached() -> Self {
        Self {
            npm: None,
            state_root: None,
            busy: Arc::new(Mutex::new(None)),
        }
    }
}

/// 操作号种子(nanotime 起点 + 进程内自增;hanxi `manager.go:107-111` 用 UnixNano,
/// 同族形制 —— 只进回执与日志,不做判据输入)。
static OP_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_op_id() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = OP_SEQ.fetch_add(1, Ordering::SeqCst);
    nanos ^ seq
}

/// 占槽守卫(Drop 释放 = 比 goroutine defer 更要紧的形态:panic 也不留占位)。
struct Slot {
    book: Arc<Mutex<Option<Busy>>>,
    op: u64,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut guard = self
            .book
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.as_ref().is_some_and(|b| b.op == self.op) {
            *guard = None;
        }
    }
}

/// 双闸第一行(wsl `gate_decision` 同形):state_root 缺 = fail-closed 结构化拒,
/// 在位则**每次现读盘**,无缓存 —— 撤权即时生效。
fn gate_decision(eng: &Engine) -> Result<Decision, Value> {
    let Some(root) = eng.state_root.as_deref() else {
        return Err(json!({
            "ok": false,
            "stage": "unwired",
            "unwired": "能力开关闸的 state_root 未注入,envcheck 装/升一律拒",
            "missing": WIRING_ITEMS,
            "cancellable": false,
            "spawned": false,
        }));
    };
    Ok(check(root, Capability::Envcheck))
}

/// 闸不过:`Decision` Display **一字不动**进 decision 与话术(wsl/portkill 红线 2,
/// 不折叠成"失败")。
fn gate_refusal(decision: &Decision, kind: Kind) -> Value {
    json!({
        "ok": false,
        "stage": "gate",
        "decision": decision.to_string(),
        "says": format!("npm {}未获放行:{decision}", kind.label_cn()),
        "cancellable": false,
        "spawned": false,
    })
}

/// 参数形状闸:只认 `{id: 字符串}` 一键,其余当场拒手(hanxi `service.go:614-619`
/// "绝不接受前端传入包名/版本/路径字符串"的机械面;多一个键都不收,比 hanxi
/// 静默忽略更严 —— portkill `EXEMPTION_KEYS` 先例)。
fn parse_id_arg(args: &Value) -> Result<String, String> {
    match args.as_object() {
        None if args.is_null() => Err("npm 装升需要 {id} 参数(白名单目录键)".to_string()),
        None => Err("npm 装升的参数必须是对象".to_string()),
        Some(obj) => {
            if let Some(k) = obj.keys().find(|k| k.as_str() != "id") {
                return Err(format!(
                    "参数 {k} 被拒绝:npm 装升只认 {{id}},包名/版本/registry/路径一律不作为参数(执行参数只取自白名单常量)"
                ));
            }
            match obj.get("id").map(Value::as_str) {
                Some(Some(s)) => Ok(s.to_string()),
                _ => Err("npm 装升需要 {id} 参数(白名单目录键)".to_string()),
            }
        }
    }
}

/// 白名单外回执(hanxi `manager.go:83` `未知 npm 工具: %s` 同谱):
/// 结构化拒 + `spawned:false` + 名单键回显(帮机主看盘);**不回显整段原输入**
/// (超 60 字符截断,拒语防投毒)。
fn refused(id: &str) -> Value {
    json!({
        "ok": false,
        "stage": "refused",
        "says": format!("未知 npm 工具: {}", facts::output_tail(id)),
        "catalog": facts::NPM_CATALOG.iter().map(|t| t.id).collect::<Vec<_>>(),
        "cancellable": false,
        "spawned": false,
    })
}

/// 一次 npm 装/升。序(每步都可被判据抓反例):
/// ⓪参数形状 → ①能力闸 → ②白名单 → ③执行缝 → ④npm 在场性 → ⑤单槽 → ⑥现跑。
pub fn reply(eng: &Engine, method: &str, args: &Value) -> Result<Value, String> {
    let Some(kind) = Kind::from_method(method) else {
        return Err(format!("unknown envcheck npm exec method: {method}"));
    };
    // ⓪ 形状闸(拒手 = Err,与结构化拒分家:这是"请求本身不成形")。
    let raw_id = parse_id_arg(args)?;
    // ① 能力闸。
    let decision = match gate_decision(eng) {
        Ok(d) => d,
        Err(unwired) => return Ok(unwired),
    };
    if !decision.is_allowed() {
        return Ok(gate_refusal(&decision, kind));
    }
    // ② 白名单(hanxi 先查目录再碰任何 IO,`manager.go:81-84`;trim 同 :81)。
    let Some(tool) = facts::npm_spec(raw_id.trim()) else {
        return Ok(refused(&raw_id));
    };
    // ③ 执行缝(缺件档:绝不谎报,红线④)。
    let Some(npm) = &eng.npm else {
        return Ok(json!({
            "ok": false,
            "stage": "unwired",
            "unwired": "npm 执行件未接线:子进程件住 bg-process(缺件清单点名),本 crate 不碰子进程",
            "missing": WIRING_ITEMS,
            "cancellable": false,
            "spawned": false,
        }));
    };
    // ④ npm 在场性(hanxi `manager.go:85-87` 同步预检,LookPath 不是 spawn)。
    if !npm.npm_available() {
        return Ok(json!({
            "ok": false,
            "stage": "precheck",
            "says": format!(
                "未检测到可用的 npm，请先安装 Node.js 后再执行{}",
                kind.label_cn()
            ),
            "cancellable": false,
            "spawned": false,
        }));
    }
    // ⑤ 单槽(hanxi `beginOperation:100-113`:占用中的第二次请求同步拒,不排队)。
    let op = next_op_id();
    {
        let mut guard = eng
            .busy
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(cur) = guard.as_ref() {
            return Ok(json!({
                "ok": false,
                "stage": "busy",
                "says": format!(
                    "{} 正在执行{}，npm 全局树同一时刻仅支持一个操作",
                    cur.display,
                    cur.kind.label_cn()
                ),
                "cancellable": false,
                "spawned": false,
            }));
        }
        *guard = Some(Busy {
            op,
            display: tool.display,
            kind,
        });
    }
    let _slot = Slot {
        book: Arc::clone(&eng.busy),
        op,
    };
    // ⑥ 现跑:argv 只从目录常量拼(`facts::npm_install_argv`,装/升同形)。
    let argv = facts::npm_install_argv(tool);
    let argv_ref: Vec<&str> = argv.iter().map(String::as_str).collect();
    let head = json!({
        "id": tool.id,
        "display": tool.display,
        "package": tool.package,
        "kind": kind.key(),
        "operationId": op.to_string(),
        "argv": argv,
        "cancellable": false,
        "spawned": true,
    });
    let out = match npm.run(&argv_ref) {
        Ok(tail) => {
            let mut v = head;
            v["ok"] = json!(true);
            v["stage"] = json!("done");
            v["says"] = json!(format!("{} {}完成", tool.display, kind.label_cn()));
            v["logTail"] = json!(tail);
            v
        }
        Err(reason) => {
            let mut v = head;
            v["ok"] = json!(false);
            v["stage"] = json!("failed");
            // hanxi `manager.go:136` 话术:失败原因**原文**进屏,不折叠。
            v["says"] = json!(format!(
                "{} {}失败：{}",
                tool.display,
                kind.label_cn(),
                reason
            ));
            v
        }
    };
    // 释放经 `Slot::Drop`(panic 安全);判据 `single_slot_serializes_the_npm_global_tree`
    // 跑完后断言槽位已空,再发一颗必须能占上。
    Ok(out)
}
