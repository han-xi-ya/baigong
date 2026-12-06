//! WSL 发行版「列表 + 启停」取数件(D57a ⑪ 首片)—— **只认百工自己的账本**:
//! 本文件对 wsl.exe 只发五式固定 argv 形状的只读/启停命令(见 `WSL_COMMANDS`),
//! **不存在任何改写 WSL 配置的通路**——无 `--set-default`/`--set-version`/`--export`/
//! `--import`/`--unregister`/`--manage`/`--mount`,无 `/etc/wsl.conf`、无 `.wslconfig`、
//! 无注册表写(DATA_MIGRATION.md:104「只认自己账本;外部配置不清空」)。
//!
//! # 路线裁决(一手证据 = 旧仓本体)
//! hanxi `internal/modules/wsl/readiness/wslcli.go:17-32` 的 `RunWsl` 就是
//! `exec.Command("wsl.exe", args…) + HideConsole + 双路并读 + 编码判别` ——百工同路线;
//! 启停命令面逐字对齐旧仓 `distro.go`:停 = `--terminate`(distro.go:483)、
//! 启 = `-d <名> --exec /bin/echo <探针>`(distro.go:384/:436 的 echo 探针先例,
//! 非交互、秒级、guest 零副作用)。**不做常驻终端**(那是 ShellExecute 的 UI 事,
//! 不属本片)。
//!
//! # 两层分离(照 [`crate::wifi`] / [`crate::nettab`] 硬纪律)
//! - **解析层(纯函数,跨平台)**:[`decode_wsl_output`] / [`parse_lv`] / [`parse_quiet`] /
//!   [`state_says_running`] / [`distro_arg_allowed`] / [`classify_listing`] / [`normalize`] /
//!   [`ListOutcome::says`] / [`ActionReceipt::says`] —— 固定文本样本进、档位出,
//!   判据全在 `tests/wsl.rs`,零系统调用;
//! - **取数层(仅 Windows 有实体)**:[`list_distros`] / [`start_distro`] / [`stop_distro`] ——
//!   非 Windows 如实 [`WslError::Unsupported`](口径同 wifi,**不是**"这台没装 WSL")。
//!
//! # wsl.exe 输出编码的实证(本机 2026-12-07 取证,别照抄 wifi 的 BOM 判据)
//! `wsl -l -v` 重定向落盘字节 = **无 BOM 的 UTF-16LE**(`20 00 20 00 4e 00 41 00 …`,
//! CRLF = `0d 00 0a 00`)。wifi 的 `decode_output` 只认 BOM 形态,**吃不下这路输出**——
//! 本件的判别按 hanxi `wslcli.go:59-67` 的字节级实证判据:「含 NUL 且偶数长度」即
//! UTF-16LE(UTF-8/GBK 文本永不含 0x00;CJK 场景 NUL 密度最低约 29%,占比阈值法已证伪)。
//!
//! # 四件事四套话术,谁也不许折进谁(任务书红线 4 = §0 头号禁句防线)
//! 1. **发行版在跑 / 已停止** → 行事实 [`Distro::running`] + [`Distro::state_text`] 原文:
//!    运行态以 `wsl -l -q --running` 名单为唯一判据(状态列本地化,不可作判据,
//!    hanxi distro.go:51-53 原注);名单通道读不通才回退文本启发并在 says 里点名;
//! 2. **这台没装 WSL 或未启用虚拟机平台** → [`ListOutcome::NotInstalled`] 或 Err 侧
//!    [`WslError::Spawn`](wsl.exe 本体不存在即 NotFound,那是**本机形态**,走 Err 原文);
//! 3. **读不出** → [`ListOutcome::Unreadable`]:跑了、输出解不开、退出码非 0 又给不出
//!    "没装"的确证 —— "读不出"与"没装"是两个事实,永不互换;
//! 4. **枚举成功但零发行版** → [`ListOutcome::Vacant`](hanxi distro.go:89-92 的
//!    "空即正常"语义,但它没给档位词——百工把"0 个"从"没装/读不出"里单拆出来)。
//!
//! # 不可取消段不许伪报(任务书红线 3)
//! 启停一经发起就没有回退段(terminate 返回 ≠ 已出名单——hanxi distro.go:431 时序坑原话)。
//! [`ActionReceipt`] 因此拆 `issued`(**请求已发出**)与 `confirmed`(**状态变化已确认**,
//! 以轮询 `wsl -l -q --running` 名单为准,预算对齐 distro.go:31/:33 的 10s/500ms)两位:
//! `issued && !confirmed` 档的 says **只说"已发出请求、未确认"**,任何"已启动/已关闭/
//! 已停止"的字面在判据里被扫死(`tests/wsl.rs::unconfirmed_receipt_never_claims_closure`)。
//!
//! # 注入面纪律(照 `wifi::ssid_arg_allowed` + portkill 白名单三层)
//! - 名字过不了 [`distro_arg_allowed`] → 当场拒、**拒语不回显载荷**(错误串会进日志面);
//! - 过闸后仍要对 `wsl -l -q` 实时名单做白名单复核(hanxi `distro.go:264-277` distroAllowed
//!   的先例:前端字符串绝不直接进命令),名单读不通 = fail-closed 拒发起;
//! - argv 形状恒定:名字永远只住在 `-d`/`--terminate` 的**单参数位**,拼不出动词
//!   (机械保证在 argv 形状,不靠自觉)。
//!
//! # 零缓存零常驻
//! 无任何跨调用状态(静态变量零枚):每次查询/操作现跑子进程。启停的"单飞"互斥不在本层
//! ——百工首片把互斥归方言层的装配(见 bg-modules/src/wsl/mod.rs 头注),引擎保持无状态,
//! 重复发起由 wsl.exe 自身的幂等语义兜底(terminate 对已停发行版是空转,distro.go:466 注)。

use std::collections::BTreeSet;
use std::fmt;
use std::time::{Duration, Instant};

/// CREATE_NO_WINDOW(照 `wifi::CREATE_NO_WINDOW`/hanxi wslcli.go:19 的 HideConsole 同义:
/// 不弹黑框)。
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 列表三路取数的单次预算(hanxi `distro.go:40` `listInstancesTimeout = 30s` 同值)。
pub const LIST_BUDGET_MS: u64 = 30_000;
/// 启停单发命令的预算(hanxi `distro.go:44` `terminateDistroTimeout = 2min` 同值,
/// 启的 echo 探针按 `distro.go:41` openTerminal 的 60s 档放宽到同 2min 上界即可——
/// 探针本身秒级,预算只是兜挂死)。
pub const ACTION_BUDGET_MS: u64 = 120_000;
/// 状态确认轮询上限(hanxi `distro.go:31` `restartStoppedWait = 10s` 同值)。
pub const CONFIRM_BUDGET_MS: u64 = 10_000;
/// 轮询节奏(hanxi `distro.go:33` `restartPollInterval = 500ms` 同值)。
pub const CONFIRM_POLL_MS: u64 = 500;

/// 本件对 wsl.exe 的**全部**命令面(五式固定形状;`<名>` 只住参数位,动词位永不拼名字)。
/// 表外动词(`--set-default/--set-version/--export/--import/--unregister/--manage/
/// --mount/--shutdown`)**一条都不存在**——红线 1 的机械形态。
pub const WSL_COMMANDS: &[&str] = &[
    "wsl -l -v",
    "wsl -l -q",
    "wsl -l -q --running",
    "wsl -d <名> --exec /bin/echo baigong-start-probe",
    "wsl --terminate <名>",
];

/// 启动探针回显 token(照 hanxi `distro.go:384` 「hanxi-start-probe」先例换本家词)。
pub const START_PROBE_TOKEN: &str = "baigong-start-probe";

// ---------------------------------------------------------------------------
// 解码层(纯函数)
// ---------------------------------------------------------------------------

/// wsl.exe 输出解码:「含 NUL 且偶数长度」= UTF-16LE(hanxi wslcli.go:54-58 字节级实证,
/// 本机取证见头注),否则 UTF-8 直进、解不动 lossy——三级都**不做占比阈值启发**
/// (CJK 场景占比法已证伪,头注)。BOM 形态一并容忍(hanxi decodeUTF16LE:69-71 同口径)。
#[must_use]
pub fn decode_wsl_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let s = if bytes.len().is_multiple_of(2) && bytes.contains(&0) {
        decode_utf16le(bytes)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.strip_prefix('\u{FEFF}').unwrap_or(s).to_string(),
            Err(_) => String::from_utf8_lossy(bytes).into_owned(),
        }
    };
    s.trim().to_string()
}

/// UTF-16LE 解码(容忍 BOM 与落单代理项半区,逐段照 hanxi wslcli.go:68-89 语义,
/// 含其索引步进的代理对写法)。
fn decode_utf16le(mut bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        bytes = &bytes[2..];
    }
    let mut out = String::new();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        let u = u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        if (0xD800..=0xDBFF).contains(&u) {
            // 高位代理:凑下一枚低位代理成对写出,凑不齐按替换符。
            if i + 3 < bytes.len() {
                let lo = u16::from_le_bytes([bytes[i + 2], bytes[i + 3]]);
                if (0xDC00..=0xDFFF).contains(&lo) {
                    let c =
                        char::from_u32(0x10000 + (u as u32 - 0xD800) * 0x400 + lo as u32 - 0xDC00);
                    out.push(c.unwrap_or(char::REPLACEMENT_CHARACTER));
                    i += 4;
                    continue;
                }
            }
            out.push(char::REPLACEMENT_CHARACTER);
        } else if (0xDC00..=0xDFFF).contains(&u) {
            out.push(char::REPLACEMENT_CHARACTER);
        } else {
            out.push(char::from_u32(u as u32).unwrap_or(char::REPLACEMENT_CHARACTER));
        }
        i += 2;
    }
    out
}

// ---------------------------------------------------------------------------
// 解析层(纯函数;样本 = 本机 2026-12-07 实测原文)
// ---------------------------------------------------------------------------

/// `wsl -l -v` 的表格行(hanxi `readiness/wslcli.go:101-143` ParseDistros 的百工形)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LvRow {
    pub name: String,
    /// 状态列**原文**(本地化文案,只作呈现,不作判据——判据走 --running 名单)。
    pub state: String,
    /// 表尾版本列 "1"/"2"(hanxi:非 1/2 的行不是表行,帮助/提示天然落空——双保险)。
    pub version: String,
    /// `-l -v` 的 `*` 前缀(非本地化标记,回退档;正源是 `-l -q` 首行)。
    pub default: bool,
}

/// 解析 `wsl -l -v` 三列表格。守卫逐条照 hanxi(`wslcli.go:104-135`):
/// 跳表头关键词行(双语)、跳帮助/错误行(`--install`/`wsl.exe`/`Copyright`/`版权所有`),
/// 列间 2+ 空格切分,表尾必须 1/2 —— 帮助文本(未装形态)在此天然析不出行。
#[must_use]
pub fn parse_lv(out: &str) -> Vec<LvRow> {
    let mut rows = Vec::new();
    for raw in out.lines() {
        let line = raw.trim().trim_end_matches('\r').trim().to_string();
        if line.is_empty() || is_headerish(&line) || is_helphish(&line) {
            continue;
        }
        let default = line.starts_with('*');
        let body = line.trim_start_matches('*').trim();
        let fields: Vec<&str> = split_columns(body);
        if fields.len() < 2 {
            continue;
        }
        let last = fields[fields.len() - 1].trim();
        if last != "1" && last != "2" {
            continue;
        }
        let name = fields[0].trim().to_string();
        if name.is_empty() {
            continue;
        }
        rows.push(LvRow {
            name,
            state: fields[fields.len() - 2].trim().to_string(),
            version: last.to_string(),
            default,
        });
    }
    rows
}

/// 表头关键词(双语;hanxi `wslcli.go:106` 原表)。
fn is_headerish(line: &str) -> bool {
    ["NAME", "STATE", "VERSION", "名称", "状态", "版本"]
        .iter()
        .any(|k| line.contains(k))
}

/// 帮助/错误行特征(hanxi `wslcli.go:111-113` 守卫:命令行样式片段绝不进表格)。
fn is_helphish(line: &str) -> bool {
    ["--install", "wsl.exe", "版权所有", "Copyright"]
        .iter()
        .any(|k| line.contains(k))
}

/// 列间 2+ 空格切分(hanxi `wslcli.go:126` `\s{2,}` Split 同语义;单空格保留在列内,
/// 发行版名如 "Ubuntu 24.04 LTS" 是 hanxi 实测在册形态,不能折列)。
fn split_columns(line: &str) -> Vec<&str> {
    let mut fields = Vec::new();
    let mut rest = line;
    while let Some(idx) = find_gap(rest, 2) {
        fields.push(&rest[..idx]);
        rest = rest[idx..].trim_start();
    }
    fields.push(rest);
    fields
}

fn find_gap(s: &str, min: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i + min <= bytes.len() {
        if bytes[i] == b' ' && bytes[i + 1] == b' ' {
            let mut run = i;
            while run < bytes.len() && bytes[run] == b' ' {
                run += 1;
            }
            if run - i >= min {
                return Some(i);
            }
            i = run;
        } else {
            i += 1;
        }
    }
    None
}

/// 解析 `wsl -l -q`:NUL 或换行分隔(hanxi `distro.go:162-171` parseQuietList 同语义——
/// 实测本机的 `-q` 只带 CRLF 不带 NUL,两分隔并切才跨版本稳)。
#[must_use]
pub fn parse_quiet(out: &str) -> Vec<String> {
    out.split(['\u{0}', '\n', '\r'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// 状态文本回退启发(仅 `--running` 名单通道不可得时用;hanxi `distro.go:209-212`
/// stateLooksRunning 同词表:英文 Running / 中文「正在」)。
#[must_use]
pub fn state_says_running(state: &str) -> bool {
    let lower = state.to_lowercase();
    lower.contains("running") || state.contains("正在")
}

/// 名字进 argv 前的字符闸(照 `wifi::ssid_arg_allowed` 的"当场拒、不回显载荷"纪律):
/// 非空、≤256 字节、无控制字符(换行/NUL/制表/ESC 一族)、无孤立代理位。
/// 发行版名允许空格/连字符/CJK(`Ubuntu 24.04 LTS` 实测在册),白名单取"可打印"而非
/// ASCII——真正兜底是下一道的实时名单复核,这一道只挡明显注入形状。
#[must_use]
pub fn distro_arg_allowed(name: &str) -> bool {
    let t = name.trim();
    !t.is_empty() && t.len() <= 256 && t.chars().all(|c| !c.is_control())
}

// ---------------------------------------------------------------------------
// 列表档位(四件事四套话术的行/机两级形态)
// ---------------------------------------------------------------------------

/// 归一后的发行版行事实。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Distro {
    pub name: String,
    /// 状态列原文(呈现用,本地化)。
    pub state_text: String,
    pub version: String,
    /// 运行态(单源 `--running` 名单;通道不可得时为文本启发值——[`ListOutcome::says`]
    /// 会点名"启发档",不假装名单证据)。
    pub running: bool,
    pub is_default: bool,
}

/// 三路取数归一的纯函数(判据可在离线样本上钉死折叠纪律):
/// - running:`--running` 名单在场 → 名单是唯一判据;缺席 → 状态列启发;
/// - default:`-l -q` 首行在场 → 首行是唯一判据(hanxi distro.go:104-106);缺席 → `*` 前缀。
#[must_use]
pub fn normalize(
    rows: &[LvRow],
    running_names: Option<&[String]>,
    quiet_names: Option<&[String]>,
) -> Vec<Distro> {
    let running_set: Option<BTreeSet<String>> =
        running_names.map(|v| v.iter().map(|n| n.to_lowercase()).collect());
    let default_name = quiet_names
        .and_then(|v| v.first())
        .map(|s| s.to_lowercase());
    rows.iter()
        .map(|r| Distro {
            name: r.name.clone(),
            state_text: r.state.clone(),
            version: r.version.clone(),
            running: match &running_set {
                Some(set) => set.contains(&r.name.to_lowercase()),
                None => state_says_running(&r.state),
            },
            is_default: match &default_name {
                Some(d) => d == &r.name.to_lowercase(),
                None => r.default,
            },
        })
        .collect()
}

/// `classify_listing` 的中间档(纯函数出口,取数层据此合三路)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    /// 析出 ≥1 行。
    Distros(Vec<LvRow>),
    /// exit 0 + "已装但零发行版"确证(hanxi "空即正常"语义的类型化,distro.go:89-92)。
    NoDistro,
    /// 本机形态:wsl.exe 在但不认账(未装/未启用虚拟机平台 → 帮助文本 + 非零码形态)。
    NotInstalled,
    /// 跑了、读不出——**不是**"没装"。
    Unreadable(String),
}

/// "已装零发行版"的提示标记(中文形按 hanxi 界面语料预置,**本机未证实**——取证口径见
/// 交付汇报「未证实项」)。pub 供判据逐条走表(测试不许再抄第二份)。
pub const NO_DISTRO_MARKERS: &[&str] = &[
    "没有已发行的分发",
    "未安装任何发行版",
    "Windows Subsystem for Linux has no installed distributions",
    "no installed distributions",
];

/// 把 `-l -v` 的「退出码 + 全文」折成 [`Listing`](纯函数,表驱动判据在场):
/// 行在场优先;零行时按证据强度分「确证没装 / 确证零发行版 / 读不出」三档,
/// **缺证据一律落 Unreadable,不冒充任何一个肯定档位**(§0 头号禁句的引擎侧防线)。
#[must_use]
pub fn classify_listing(exit_ok: bool, text: &str) -> Listing {
    let rows = parse_lv(text);
    if !rows.is_empty() {
        return Listing::Distros(rows);
    }
    let lowered = text.to_lowercase();
    let has_install_hint = text.contains("--install") || lowered.contains("--install");
    let has_help_shape = text.contains("wsl.exe")
        || text.contains("Copyright")
        || text.contains("版权所有")
        || lowered.contains("usage");
    let no_distro = NO_DISTRO_MARKERS
        .iter()
        .any(|m| text.contains(m) || lowered.contains(&m.to_lowercase()));
    if !exit_ok && has_help_shape && has_install_hint {
        return Listing::NotInstalled;
    }
    if no_distro {
        // 提示行在场即"零发行版"的确证(0 个 ≠ 没装 ≠ 读不出,hanxi "空即正常"的类型化)。
        return Listing::NoDistro;
    }
    Listing::Unreadable(summarize(text))
}

/// Unreadable 的 detail 摘录:长度封顶、单行化(原文可进日志面,不许把整页帮助搬进去)。
fn summarize(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= 160 {
        flat.to_string()
    } else {
        let cut: String = flat.chars().take(160).collect();
        format!("{cut}…")
    }
}

/// 列表对外档位(方言层 verdict 键的单源)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListOutcome {
    /// 枚举成功且 ≥1 个(行级在跑/已停止看 `Distro.running/state_text`)。
    /// 第二位 = 运行态是否来自 `--running` 名单实证(false = 状态列启发,呈现层必须自曝)。
    Installed(Vec<Distro>, bool),
    /// 枚举成功、0 个:这台 WSL 活着但没装过发行版——既不是"没装",也不是读不出。
    Vacant,
    /// 这台没装 WSL 或未启用虚拟机平台(命令面的确证形态;wsl.exe 本体不存在走
    /// Err 侧 [`WslError::Spawn`] 原文,同属"没装"家族的两条通道)。
    NotInstalled,
    /// 跑了、读不出 —— **不是**"没装"。
    Unreadable(String),
}

impl ListOutcome {
    /// 档位键(方言 `verdict` 字段单源;四键永不互折,判据扫互不折叠)。
    pub const fn verdict(&self) -> &'static str {
        match self {
            ListOutcome::Installed(..) => "installed",
            ListOutcome::Vacant => "vacant",
            ListOutcome::NotInstalled => "not-installed",
            ListOutcome::Unreadable(_) => "unreadable",
        }
    }

    /// 发行版行(仅 Installed 有)。
    #[must_use]
    pub fn distros(&self) -> &[Distro] {
        match self {
            ListOutcome::Installed(v, _) => v,
            _ => &[],
        }
    }

    /// 屏上口径一句话:每档点名自己**不是什么**(红线 4 的话术形态;
    /// 启发档必须自曝底细,不许悄悄演成名单实证)。
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            ListOutcome::Installed(v, from_list) => {
                let running = v.iter().filter(|d| d.running).count();
                let mut s = format!(
                    "枚举成功:{} 个发行版,其中 {} 个在跑",
                    v.len(),
                    running
                );
                if *from_list {
                    s.push_str("(在跑/已停止按 `wsl -l -q --running` 名单归一)");
                } else {
                    s.push_str(
                        " —— 注意:--running 名单通道不可得,运行态取自状态列文本启发,本地化系统下可能有偏差",
                    );
                }
                s
            }
            ListOutcome::Vacant => {
                "枚举成功:这台机器的 WSL 里没有任何发行版(0 个,不是没装、也不是读不出)".to_string()
            }
            ListOutcome::NotInstalled => "这台没装 WSL(或未启用虚拟机平台/相关组件):wsl.exe 给出发起安装形态的确证 —— 这是本机形态,不是查询失败".to_string(),
            ListOutcome::Unreadable(detail) => {
                format!("wsl.exe 的输出读不出({detail}):读不出不等于没装,也不等于 0 个发行版")
            }
        }
    }
}

/// 取数层失败档(只有"子进程本身起不来"与非 Windows 两种;跑了但读不出 =
/// [`ListOutcome::Unreadable`])。NotFound 档**必须**原文上屏——"这台根本没 wsl.exe"
/// 是"没装"最硬的确证,不许被折进 Unreadable,也不许被方言层演成空表。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WslError {
    #[error("WSL 子进程执行故障:{0} —— 这是执行故障,不是\u{201c}没有发行版\u{201d}")]
    Spawn(String),
    #[error("bg-win32::wsl 仅 Windows 有数据源")]
    Unsupported,
}

// ---------------------------------------------------------------------------
// 操作档位(启/停两式同构,红线 3 的数据形状)
// ---------------------------------------------------------------------------

/// 启停回执(`ActionReceipt`):**issued 与 confirmed 两位分立**——
/// 只发出请求时 confirmed 必为 false,says 必不给"已启动/已关闭"的断言。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionReceipt {
    /// 请求是否真的发给了 wsl.exe(名单复核/字符闸/已处目标态时都是 false)。
    pub issued: bool,
    /// 状态变化是否已被 `--running` 名单确认(轮询预算内命中,或"本来就在目标态"的
    /// 名单实证——后者 issued=false,两位不互相顶掉)。
    pub confirmed: bool,
    /// 档位键(单源取值域见方言层 `facts::STAGE_KEYS`;says 词表与它一一对应)。
    pub stage: &'static str,
    /// 命令原文输出摘录(拒语不进这格——载荷不回显纪律)。
    pub detail: String,
}

impl ActionReceipt {
    /// 屏上话术:六档互不相同,`issued_unconfirmed/exec_failed/run_timeout` 三档
    /// **字面不含"已启动""已关闭""已停止"的完成断言**(判据逐档扫词)。
    #[must_use]
    pub fn says(&self) -> String {
        match self.stage {
            "already_running" => "它本来就在运行名单里:本次没有发起任何请求".to_string(),
            "already_stopped" => "它本来就不在运行名单里(已停止):本次没有发起任何请求".to_string(),
            "confirmed_running" => "启动请求已发出,运行名单已确认它在场 —— 注意:没有前台会话时,\
                                    发行版空闲片刻会按平台语义自动回落为停止(hanxi distro.go:441 原注)"
                .to_string(),
            "confirmed_stopped" => "停止请求已发出,运行名单已确认它出局:现在处于停止态".to_string(),
            "issued_unconfirmed" => "请求已发出,但状态变化**未确认**——未确认不是失败,也不是完成断言:\
                                    稍后重新枚举为准".to_string() ,
            "exec_failed" => format!(
                "请求已发出,但 wsl.exe 返回非零:{}",
                if self.detail.is_empty() { "无输出" } else { &self.detail }
            ),
            "run_timeout" => "请求已发出,但命令超出预算仍未回话(已掐表):执行侧状态未知,稍后重新枚举为准"
                .to_string(),
            "not_in_list" => "名字不在本机实时发行版名单(`wsl -l -q`)里:已拒绝对外发起,什么都没跑"
                .to_string(),
            "name_rejected" => "名称含白名单外字符:当场拒绝,未回显载荷".to_string(),
            "roster_unreadable" => "实时名单读不通,白名单复核做不成:fail-closed 拒绝发起(读不出名单不等于名单为空)"
                .to_string(),
            s => format!("回执档位 {s}(未登记词表)"),
        }
    }
}

/// 名单复核(hanxi `distroAllowed` distro.go:264-277 的百工形):EqualFold 匹配原名。
fn in_roster(roster: &[String], name: &str) -> bool {
    roster.iter().any(|n| n.eq_ignore_ascii_case(name))
}

// ---------------------------------------------------------------------------
// 取数层(仅 Windows)
// ---------------------------------------------------------------------------

/// 带预算的单发子进程:隐藏窗口、stdout+stderr 并读、解码归一;
/// 超预算杀进程回 `("timeout", 原文?)`。**只在这里**摸 std::process。
#[cfg(windows)]
fn run_wsl(args: &[&str], budget: Duration) -> RunOne {
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    let mut cmd = Command::new("wsl.exe");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return RunOne::Fault(match e.kind() {
                std::io::ErrorKind::NotFound => {
                    // wsl.exe 本体不存在:最硬的"没装"确证,原文上屏(头注红线)。
                    format!("wsl.exe 不存在({e})")
                }
                _ => e.to_string(),
            });
        }
    };
    let (tx, rx) = mpsc::channel();
    // 等进程 + 收双路输出的工作线程:子进程句柄 move 进去,超时侧只 kill,
    // 不 join(避免"掐了表还被挂死的 wait 拖住")。
    std::thread::spawn(move || {
        let out = child.wait_with_output();
        let _ = tx.send(out);
    });
    match rx.recv_timeout(budget) {
        Ok(Ok(out)) => {
            let mut bytes = out.stdout;
            bytes.extend_from_slice(&out.stderr);
            RunOne::Done(out.status.success(), decode_wsl_output(&bytes))
        }
        Ok(Err(e)) => RunOne::Fault(e.to_string()),
        Err(_) => RunOne::Timeout,
    }
}

#[cfg(windows)]
enum RunOne {
    Done(bool, String),
    Fault(String),
    Timeout,
}

/// 一次 `-l -q --running` 名单读(确认轮询与运行态归一共用它)。
#[cfg(windows)]
fn running_names() -> Result<Option<Vec<String>>, WslError> {
    match run_wsl(
        &["-l", "-q", "--running"],
        Duration::from_millis(LIST_BUDGET_MS),
    ) {
        RunOne::Done(true, text) => Ok(Some(parse_quiet(&text))),
        // 名单通道读不通 = None(降级旗标,不是空名单——空名单会演"全停了")。
        RunOne::Done(false, _) => Ok(None),
        RunOne::Fault(m) => Err(WslError::Spawn(m)),
        RunOne::Timeout => Ok(None),
    }
}

/// 一次 `-l -q` 实时名单(白名单复核的权威源;hanxi quietNames 同命令)。
#[cfg(windows)]
fn roster_names() -> Result<Option<Vec<String>>, WslError> {
    match run_wsl(&["-l", "-q"], Duration::from_millis(LIST_BUDGET_MS)) {
        RunOne::Done(true, text) => Ok(Some(parse_quiet(&text))),
        RunOne::Done(false, _) => Ok(None),
        RunOne::Fault(m) => Err(WslError::Spawn(m)),
        RunOne::Timeout => Ok(None),
    }
}

/// 发行版列表:三路取数合流(主路 `-l -v`;`--running` 与 `-q` 是归一证据,
/// 任一补路缺席只降级、不谎报——hanxi ListInstances distro.go:87-133 的百工形)。
///
/// 补路读失败**不拦主路**(主路成功即有档位);主路 Fault → Err 侧原文上抛。
#[cfg(windows)]
pub fn list_distros() -> Result<ListOutcome, WslError> {
    let main = run_wsl(&["-l", "-v"], Duration::from_millis(LIST_BUDGET_MS));
    let (ok, text) = match main {
        RunOne::Done(ok, text) => (ok, text),
        RunOne::Fault(m) => {
            // NotFound 档在这里保形:方言层据此区分"没装"与"读不出"。
            return Err(WslError::Spawn(m));
        }
        RunOne::Timeout => {
            return Ok(ListOutcome::Unreadable(
                "wsl -l -v 超预算未回话".to_string(),
            ));
        }
    };
    let running = running_names().unwrap_or(None);
    let roster = roster_names().unwrap_or(None);
    match classify_listing(ok, &text) {
        Listing::Distros(rows) => {
            let from_list = running.is_some();
            let distros = normalize(&rows, running.as_deref(), roster.as_deref());
            Ok(ListOutcome::Installed(distros, from_list))
        }
        Listing::NoDistro => Ok(ListOutcome::Vacant),
        Listing::NotInstalled => Ok(ListOutcome::NotInstalled),
        Listing::Unreadable(detail) => Ok(ListOutcome::Unreadable(detail)),
    }
}

/// 启动发行版:固定 argv `-d <名> --exec /bin/echo <探针>`(hanxi echo 探针先例)。
/// 发起后轮询 `--running` 确认;issued/confirmed 两位分立(红线 3)。
#[cfg(windows)]
pub fn start_distro(name: &str) -> Result<ActionReceipt, WslError> {
    if !distro_arg_allowed(name) {
        return Ok(ActionReceipt {
            issued: false,
            confirmed: false,
            stage: "name_rejected",
            detail: String::new(),
        });
    }
    let name = name.trim().to_string();
    match roster_gate(&name)? {
        Roster::Rejected(stage) => {
            return Ok(ActionReceipt {
                issued: false,
                confirmed: false,
                stage,
                detail: String::new(),
            })
        }
        // 实证在跑才出"本来就在"确认档;运行态未知(None)照发请求,确认走轮询。
        Roster::Running(Some(true)) => {
            return Ok(ActionReceipt {
                issued: false,
                confirmed: true,
                stage: "already_running",
                detail: String::new(),
            })
        }
        Roster::Running(_) => {}
    }
    let run = run_wsl(
        &["-d", &name, "--exec", "/bin/echo", START_PROBE_TOKEN],
        Duration::from_millis(ACTION_BUDGET_MS),
    );
    let (ok, detail) = match run {
        RunOne::Done(ok, text) => (ok, summarize(&text)),
        RunOne::Fault(m) => return Err(WslError::Spawn(m)),
        RunOne::Timeout => {
            return Ok(ActionReceipt {
                issued: true,
                confirmed: false,
                stage: "run_timeout",
                detail: String::new(),
            })
        }
    };
    if !ok {
        return Ok(ActionReceipt {
            issued: true,
            confirmed: false,
            stage: "exec_failed",
            detail,
        });
    }
    Ok(confirm_loop(name, true))
}

/// 停止发行版:`wsl --terminate <名>`(hanxi distro.go:483 同命令;数据无损、幂等)。
/// terminate **返回 ≠ 已出名单**(hanxi distro.go:431 时序坑),确认后落 confirmed。
#[cfg(windows)]
pub fn stop_distro(name: &str) -> Result<ActionReceipt, WslError> {
    if !distro_arg_allowed(name) {
        return Ok(ActionReceipt {
            issued: false,
            confirmed: false,
            stage: "name_rejected",
            detail: String::new(),
        });
    }
    let name = name.trim().to_string();
    match roster_gate(&name)? {
        Roster::Rejected(stage) => {
            return Ok(ActionReceipt {
                issued: false,
                confirmed: false,
                stage,
                detail: String::new(),
            })
        }
        // 实证不在名单才出"本来就已停止"确认档;运行态未知照发 terminate(幂等),
        // 确认走轮询——"不知道"永远不冒充"已在目标态"。
        Roster::Running(Some(false)) => {
            return Ok(ActionReceipt {
                issued: false,
                confirmed: true,
                stage: "already_stopped",
                detail: String::new(),
            })
        }
        Roster::Running(_) => {}
    }
    let run = run_wsl(
        &["--terminate", &name],
        Duration::from_millis(ACTION_BUDGET_MS),
    );
    let (ok, detail) = match run {
        RunOne::Done(ok, text) => (ok, summarize(&text)),
        RunOne::Fault(m) => return Err(WslError::Spawn(m)),
        RunOne::Timeout => {
            return Ok(ActionReceipt {
                issued: true,
                confirmed: false,
                stage: "run_timeout",
                detail: String::new(),
            })
        }
    };
    if !ok {
        return Ok(ActionReceipt {
            issued: true,
            confirmed: false,
            stage: "exec_failed",
            detail,
        });
    }
    Ok(confirm_loop(name, false))
}

/// 名单复核的三出口:拒(带档)/运行态**实证** Some/运行态**未知** None。
/// None 与 Some(false) 绝不合并(红线 4 的引擎侧同构):"不知道跑没跑"不是"已停止",
/// 拿它出 `already_stopped` 的确认档就是伪报。
#[cfg(windows)]
enum Roster {
    Rejected(&'static str),
    Running(Option<bool>),
}

/// 白名单复核 + 当前运行态预检(hanxi distroAllowed 的百工形):
/// 名单读不通 → `roster_unreadable`(fail-closed,不拿"读不通"演"不在名单");
/// 名单可读但名字不在册 → `not_in_list`。
#[cfg(windows)]
fn roster_gate(name: &str) -> Result<Roster, WslError> {
    let roster = match roster_names()? {
        Some(v) if !v.is_empty() => v,
        // 空名单同样"读通即证据":这台没有任何发行版,名字必然不在册。
        Some(_) => return Ok(Roster::Rejected("not_in_list")),
        None => return Ok(Roster::Rejected("roster_unreadable")),
    };
    if !in_roster(&roster, name) {
        return Ok(Roster::Rejected("not_in_list"));
    }
    match running_names()? {
        Some(set) => Ok(Roster::Running(Some(in_roster(&set, name)))),
        // 运行态通道不通:名单在册仍允许发起(操作本身要执行),只是确认档走
        // issued_unconfirmed——降级的是**确认**,不是**拒**,也不是"本来就在目标态"。
        None => Ok(Roster::Running(None)),
    }
}

/// 发起后的确认轮询(预算/节奏 = CONFIRM_BUDGET_MS/CONFIRM_POLL_MS,
/// hanxi waitDistroStopped:449-464 同参数):名单命中目标态 → confirmed_*;
/// 通道全程不可得或预算耗尽 → issued_unconfirmed(**绝不说完成**,词表在 says 钉死)。
#[cfg(windows)]
fn confirm_loop(name: String, want_running: bool) -> ActionReceipt {
    let key = name.to_lowercase();
    let deadline = Instant::now() + Duration::from_millis(CONFIRM_BUDGET_MS);
    let mut channel_dead = false;
    loop {
        match running_names() {
            Ok(Some(set)) => {
                let hit = set.iter().any(|n| n.to_lowercase() == key);
                if hit == want_running {
                    return ActionReceipt {
                        issued: true,
                        confirmed: true,
                        stage: if want_running {
                            "confirmed_running"
                        } else {
                            "confirmed_stopped"
                        },
                        detail: String::new(),
                    };
                }
            }
            Ok(None) => channel_dead = true,
            Err(_) => channel_dead = true,
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(CONFIRM_POLL_MS));
    }
    ActionReceipt {
        issued: true,
        confirmed: false,
        stage: "issued_unconfirmed",
        detail: if channel_dead {
            "运行名单通道不可得".to_string()
        } else {
            format!("{CONFIRM_BUDGET_MS}ms 轮询预算内名单仍未进入目标态")
        },
    }
}

/// 非 Windows:无 wsl.exe 数据源,如实 [`WslError::Unsupported`] ——
/// 这条**不是**"这台没装 WSL"(那是 NotFound/NotInstalled 的事),口径同 wifi。
#[cfg(not(windows))]
pub fn list_distros() -> Result<ListOutcome, WslError> {
    Err(WslError::Unsupported)
}

#[cfg(not(windows))]
pub fn start_distro(_name: &str) -> Result<ActionReceipt, WslError> {
    Err(WslError::Unsupported)
}

#[cfg(not(windows))]
pub fn stop_distro(_name: &str) -> Result<ActionReceipt, WslError> {
    Err(WslError::Unsupported)
}

impl fmt::Display for Distro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] WSL{}{}{}",
            self.name,
            self.state_text,
            self.version,
            if self.running { " · 名单在跑" } else { "" },
            if self.is_default { " · 默认" } else { "" },
        )
    }
}
