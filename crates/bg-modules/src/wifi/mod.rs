//! wifi(已保存 WiFi 配置只读查询)—— 自建轨道第三家的**契约装配**。
//! 判据住 `spec.rs`/`facts.rs`,本文件只做 rpc 投影,不写第二份判据(档案 #2;
//! 形状逐件照 `portkill/mod.rs`,差异只有一条:**本家没有 unwired 档位词**,
//! 未接线直接 Err 带缺件清单 —— 任务书红线 1 的理由:标 Unwired 等于宣称"接上就能代跑",
//! 而本家没有可"跑"的执行面)。
//!
//! **预算口径**:xtask dialect 闸只数本文件行数(`xtask/src/gate.rs:39` DIALECT_CAP=300)。
//!
//! # 依赖边(D60,机器可验)
//! `bg-modules ↛ bg-win32`:取数件 `bg_win32::wifi::query_profiles` 住装配根,
//! 经 [`WifiProbe`] 接缝注入(形制逐字照 `portkill::PortProbe`);未注入时
//! `wifi.query` 回 **Err + 缺件清单**,绝不给一张空表 —— 空表会把"没接线"演成
//! "这台没存过 WiFi",正中红线 2 的头号禁句。
//!
//! # 三条红线的落点
//! 1. **只读**:方法面只有 [`spec::QUERY_VERBS`] 三颗;分派面对一切其它名字机械拒
//!    (unknown-method,无臂可走);`netsh` 参数只在引擎侧拼固定 argv(红线词表三层钉
//!    在 `tests/wifi_spec.rs`);
//! 2. **四件事四套话术**:`saved/vacant/no-interface/unreadable` 四键 + Err 侧的
//!    `Spawn` 上抛,档位词全部单源 `bg_win32::wifi::Outcome::verdict`,方言不重写;
//! 3. **隐私**:本层不记日志(bg-modules 无 log 依赖面);屏侧遮罩(tone==3)与
//!    日志投影(safe_log_line)两条通道的口径在 `facts::SCREEN_MASK`/`LOG_PROJECTION`,
//!    密钥原文唯一的通路是 `rows[].password` 字段本身(显式 copy 才出境)。

pub mod facts;
pub mod spec;

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// 取数缝(装配根实现;`Err(原因)` = 子进程起不来档 [`bg_win32::wifi::WifiError`] 的
/// 原文搬运,**不许**被适配层折成 `Ok(verdict=vacant)` —— 红线 2 的接缝侧保证)。
pub trait WifiProbe: Send + Sync {
    /// 一次全量只读查询:名单 + 逐份密码档,四档结果投影成 [`ReportView`]。
    fn query(&self) -> Result<ReportView, String>;
}

/// 单份配置的行视图(键序即 `facts::ROW_FIELDS` 消费序;`key_tier`/`key_says` 由
/// 适配器从引擎的 `KeyState::tier()/says()` 原样带出,方言不重写话术)。
#[derive(Debug, Clone)]
pub struct ProfileView {
    pub ssid: String,
    /// 认证方式(如 "WPA2-Personal");没读到 = None(不拿空串冒充)。
    pub security: Option<String>,
    /// 密码档键(取值域 `facts::KEY_TIER_KEYS`,单源 `KeyState::tier`)。
    pub key_tier: &'static str,
    /// 明文密码:**仅 present 档 Some**;其余档位一律 None(屏侧按档位词呈现)。
    pub password: Option<String>,
    /// 档位话术(单源 `KeyState::says`;present 档为空串)。
    /// **类型是 `String` 而不是 `&'static str`**:`KeyState::says` 有两档要把原始错误文本拼进去
    /// (`unreadable` 那档带 detail),拼出来的串没有静态寿命。要压成静态位就得在适配层
    /// 重写一遍话术 —— 那是第二套话术(档案 #2),所以让所有权跟着单源走。
    pub key_says: String,
}

/// 一次查询的结果视图(verdict/says 全由引擎单源透传)。
#[derive(Debug, Clone)]
pub struct ReportView {
    /// 档位键(取值域 `facts::VERDICT_KEYS`;`unwired` 不在域内,红线 1)。
    pub verdict: &'static str,
    pub rows: Vec<ProfileView>,
    pub says: String,
}

/// 注入位(与 sysinfo `SOURCE`/portkill `PROBE` 同形制:OnceLock,重复注入不静默换引擎)。
static PROBE: OnceLock<Arc<dyn WifiProbe>> = OnceLock::new();

/// 装配根注入查询引擎(`true` = 本次生效)。
pub fn set_probe(src: Arc<dyn WifiProbe>) -> bool {
    PROBE.set(src).is_ok()
}

/// 引擎是否已接线(UI 据此决定这页给不给内容,而不是点了才吃错误;
/// **接线态不上 JSON**——红线 1:本家没有 `wired/unwired` 键,缺件的说法只在 Err 里)。
pub fn has_probe() -> bool {
    PROBE.get().is_some()
}

/// 显式持有接缝,判据同时测"已接/未接"两条路(全局状态会让测试互踩;portkill::Engine 同式)。
pub struct Engine {
    pub probe: Option<Arc<dyn WifiProbe>>,
}

impl Engine {
    pub fn detached() -> Self {
        Self { probe: None }
    }
    pub fn with(probe: Arc<dyn WifiProbe>) -> Self {
        Self { probe: Some(probe) }
    }
}

fn engine() -> Engine {
    Engine {
        probe: PROBE.get().cloned(),
    }
}

/// 结果视图 → 下发 JSON(键表在 `facts::ROW_FIELDS`;日志/遮罩口径不进本表)。
pub fn report(v: &ReportView) -> Value {
    let rows: Vec<Value> = v
        .rows
        .iter()
        .map(|r| {
            json!({
                "ssid": r.ssid,
                "security": r.security,
                "keyTier": r.key_tier,
                "password": r.password,
                "keySays": r.key_says,
            })
        })
        .collect();
    json!({
        "ok": true,
        "verdict": v.verdict,
        "says": v.says,
        "rows": rows,
    })
}

/// 查询计划屏(字段表 + 档位表 + 遮罩档 + 诚实性/隐私声明;全是既有事实的对外投影,
/// **没有 wired/engine 接线位以外的布尔**——接线态不伪装成查询结果)。
pub fn plan() -> Value {
    json!({
        "fields": facts::ROW_FIELDS,
        "verdicts": facts::VERDICT_KEYS,
        "keyTiers": facts::KEY_TIER_KEYS,
        "mask": { "tone": facts::MASK_TONE, "rule": facts::SCREEN_MASK },
        "truth": facts::TRUTH_DISCIPLINE,
        "noCache": facts::NO_CACHE,
        "commands": facts::NETSH_COMMANDS,
        "d48": facts::D48_DISCIPLINE,
        "iconGap": facts::ICON_TRACK_GAP,
        "engine": facts::ENGINE_READY,
        "readonlyReserved": spec::decl().readonly_reserved,
    })
}

/// 敏感面声明(三条通道各走各的:屏/日志/copy)。
pub fn sensitivity() -> Value {
    json!({
        "screen": facts::SCREEN_MASK,
        "log": facts::LOG_PROJECTION,
        "d48": facts::D48_DISCIPLINE,
        "note": "查询只读:不连接、不断开、不增删改任何无线配置;部分配置的明文受系统权限约束(档位 protected),那是档位不是失败",
    })
}

/// 一次方言调用(未接线**不产假结果**:Err 带缺件清单)。
///
/// 注入面说明:本家**没有用户参数通道** —— `wifi.query` 不读 args 里的任何键
/// (传什么都被忽略,且拒语/回执永不回显载荷,判据 `args_are_ignored_and_never_echoed`);
/// 名字进 netsh 参数前的逐字符闸在取数件 `ssid_arg_allowed`(红线 3)。
pub fn reply(eng: &Engine, method: &str, _args: &Value) -> Result<Value, String> {
    match method {
        "wifi.query" => match &eng.probe {
            None => Err(format!(
                "wifi 查询取数件未接线：缺件清单 {}",
                facts::WIRING_ITEMS.join(" ｜ ")
            )),
            Some(p) => match p.query() {
                Ok(v) => Ok(report(&v)),
                // 子进程起不来档:错误原文透传,不折成任何 Ok 档位(两侧都不许演"没有配置")。
                Err(detail) => Err(detail),
            },
        },
        "wifi.plan" => Ok(plan()),
        "wifi.sensitivity" => Ok(sensitivity()),
        other => Err(format!("unknown wifi dialect method: {other}")),
    }
}

/// wifi:零常驻、零写、零落盘的已保存 WiFi 配置只读查询(每次查询现跑 netsh)。
#[derive(Default)]
pub struct Wifi;

#[async_trait]
impl Module for Wifi {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Native
    }

    /// `None` 就是自建轨的接管裁决本身(形状单源 sysinfo/mod.rs:本家同样没有
    /// 落位目录/版本表/托管进程可声明 —— 三件都不成立,不许构造 Spec,D57a ③)。
    fn spec(&self) -> Option<&'static bg_artifact::spec::Spec> {
        None
    }

    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        reply(&engine(), method, &args).map_err(Into::into)
    }
}

crate::register_module!(spec::ENTRY, Wifi);
