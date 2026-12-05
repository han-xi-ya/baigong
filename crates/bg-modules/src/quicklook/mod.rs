//! quicklook —— 方言层:通用面(列表/下载校验/解包落位/账本/启停/探活)全部复用
//! bg-artifact + bg-process 引擎,本文件只做**判据表的对外投影**:每个 rpc 方法返回的都是
//! spec 字段或 `文件:行` 实证的事实,不新造行为、不自抄常数(单源纪律:判据住 [`facts`])。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 冻结的远程实测(57 条 release / 55 个 zip 的中央目录)、管道形制与生命周期数值、
//!   信使接线现状与"接上后翻哪一行"、冒充词表、纯函数判据。
//! - `spec.rs`  —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"。
//! - 本文件   —— Module 契约与 RPC 骨架 + 装配根现状对账(谁接了、谁没接、为什么)。
//!
//! **预算口径**:xtask dialect 闸只数**本文件**的行数(`xtask/src/gate.rs::DIALECT_CAP` = 300),
//! `spec.rs`/`facts.rs` 不计;超了就再拆子文件,**绝不删判据注释凑数**。
//!
//! # 本模块的三条红线(逐条一手出处)
//! 1. **预览由机主按空格发起,不归百工代做** —— hanxi `instance/instance.go:104-107`
//!    「无参拉起 → 驻托盘 + 全局键盘钩子生效(预览窗口常态不可见,**由用户在资源管理器按空格
//!    按需触发**)」;`instance/prober.go:8-12` 实证 WH_KEYBOARD_LL 是进程内钩子、非注入;
//!    `module.go:11-13` 原文说命名管道消息 Toggle/Invoke 类全为预览视图相关,
//!    **无 show-settings 契约**,「前端以提示条如实指引,不造假按钮」。
//!    hanxi 实际投递的词只有 `Quit`/`Reload`(`instance/instance.go:31-32`、消费点 `:197`/`:215`)。
//!    ⇒ 声明面零个预览/唤窗/唤设置动词,话术不许出现 `facts::FORBIDDEN_PREVIEW_CLAIMS`;
//!    "按空格 + 托盘左键"这两句指引住在 `preview.contract` 与 `quit_advisory` 里。
//! 2. **信使面没接线 ⇒ 相关能力位必须留 `Unwired`** —— 命名管道投递原语在
//!    `crates/bg-win32/src/pipes.rs` **已实装且自环验通**,但产品侧**零消费点**
//!    (命令原文与命中数见 `facts::MISSING_PIPE_CONSUMER`;今晚同形的两次事故是
//!    `bg_win32::elevate` 与 `Messenger::SecondInstance`)。`QuitSignal` 也没有管道档。
//!    ⇒ `reload` 这颗钮今天不下发,`quit_signal` 如实写 `Immediate`;
//!    **接上后翻哪一行写在 `facts::WIRING_FLIP_LINES`,判据单源仍是 `ToolAction::served`**。
//! 3. **与信使无关的动作不许被这条误伤** —— `terminate_external` / `import_local` /
//!    `open_dir` / `open_repo` 的引擎 handler 实测在场(逐条行号在
//!    `facts::PIPE_INDEPENDENT_ACTIONS` 注)⇒ 一律 `Wired`;把能用的说成不能用是反向谎报
//!    (2026-12-06 bcu 的 `import_local` 刚为这条返工)。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

pub mod facts;
pub mod spec;

/// Spec 公开访问器(装配根/UI/测试单源,同 bcu/ccswitch 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/quicklook_spec.rs` 用 `#[path]` 直编
/// `mod.rs`(连带 facts/spec 两份),判据一字不改。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[derive(Default)]
pub struct QuickLook {
    // Guard 由装配根持有;方言只给判据表(airsnip/ccswitch/bcu 同形态)
    _priv: (),
}

#[async_trait]
impl Module for QuickLook {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC 骨架。命名对齐 hanxi 后端方法(`quicklook/service.go` 的 RPC 导出面),
    /// **只有纯判据可以直接服务**,凡是要碰进程/磁盘/网络的都归装配根的引擎面;
    /// 本层刻意**不提供** `start`/`quit`/`reload` 三个动词:前两个是引擎通用面
    /// (`hosted_action` 的启停与 terminate 分支),第三个是未接线的管道钮 —— 在方言里
    /// 再开一个"看起来会响应"的方法就是假入口(档案 #32),它的事实由 `pipe.contract` 说。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // 性质结论:预览谁发起、设置谁开、百工能做什么。这条是本家的第一判据。
            "preview.contract" => Ok(json!({
                "preview_initiated_by": "机主自己在资源管理器/文件对话框里按空格(上游进程内 WH_KEYBOARD_LL 钩子)",
                "baigong_sends_preview": false,
                "hanxi_pipe_words": facts::PIPE_MESSAGES,
                "settings_entry": "QuickLook 自己的托盘图标左键(上游无唤窗/唤设置契约)",
                "no_open_window": "hanxi instance/prober.go:13-15 原注「本引擎刻意不做 OpenWindow 信使路径」;二次无参拉起只弹「已在运行」框后自退",
                "hosted_semantics": "百工只做三件事:装到版本目录、无参拉起驻托盘、探活与收口",
                "forbidden_phrases": facts::FORBIDDEN_PREVIEW_CLAIMS,
                "proof": "hanxi instance/instance.go:104-107、:125、:31-32;instance/prober.go:8-15;module.go:11-13;service.go:414-458;前端 quicklook.ts:75-118",
            })),
            // 信使接线现状对账:原语已实装、消费点为零、接线完成后翻哪三行。
            "pipe.contract" => Ok(json!({
                "protocol": "服务端管道,行协议;全名 = 前缀 + 当前用户令牌 SID,载荷 Quit / Reload",
                "pipe_name_template": facts::PIPE_NAME_TEMPLATE,
                "pipe_prefix": facts::PIPE_PREFIX,
                "dial_timeout_ms": facts::PIPE_DIAL_TIMEOUT_MS,
                "primitives_implemented": facts::PIPE_PRIMITIVES,
                "wired": false,
                "action_support": "Unwired",
                "missing_consumer": facts::MISSING_PIPE_CONSUMER,
                "flip_lines": facts::WIRING_FLIP_LINES,
                "unprovable_by_design": "上游收 Reload 后无外部可对账事实(hanxi quicklook.ts:97-98 原注「成功不改快照」)⇒ proof_class 恒 Unprovable,接线也不升级",
                "proof": "hanxi instance/pipes_windows.go:13-19、:49-72;instance/instance.go:28-34、:197、:215;本仓 crates/bg-win32/src/pipes.rs:186-275 与 ACCEPTANCE.md:297",
            })),
            // 退出参数:今天为什么是 Immediate,以及"强杀不毁东西"的一手依据。
            "quit.params" => Ok(json!({
                "signal_today": "Immediate",
                "signal_reason": "百工侧无已接线的优雅信令道(上游有,见 pipe.contract)",
                "grace_ms_declared": facts::CLOSE_GRACE_MS,
                "grace_consumed": false,
                "grace_note": "宽限值是 hanxi 管道 Quit 成功后等的宽度;信令未接线时不消耗,不白等",
                "force_is_safe": "低级键盘钩子是进程内 WH_KEYBOARD_LL(非注入),随进程终止由系统自动摘除,强杀零残渣",
                "worst_case": "设置窗口里未落盘的改动丢失(配置写在便携目录内)",
                "never_touches": "外部实例:百工不接管;强杀只走「结束外部实例」那颗钮的确认框",
                "proof": "hanxi instance/prober.go:8-12、:18-20;instance/instance.go:24-26、:177-205、:236-247;service.go:459-476",
            })),
            // 交付完整性:三重闸的实测淘汰链 + 引擎侧的摘要缺口(不许拿 min_version 冒充)。
            "feed.integrity" => Ok(json!({
                "releases_total": facts::MEASURED_RELEASES_TOTAL,
                "tag_shape_ok": facts::MEASURED_SHAPE_OK,
                "exact_zip_hits": facts::MEASURED_EXACT_ASSET,
                "hanxi_gate_passing": facts::GATE_PASSING_VERSIONS,
                "digest_floor": "官方 sha256 自 4.1.0 起在场(hanxi remote.go:190 原注,2026-12-06 复核成立)",
                "prerelease_in_list": facts::PRERELEASE_IN_LIST,
                "min_version_declared": "None —— 下限语义是功能断层,不拿它冒充摘要闸;缺口已列接线请求",
                "engine_gap": "列表层只过 draft(fetch.rs:270-277),下载链无摘要即不核(bootstrap.rs:2383-2385)⇒ 百工今天会列出并装 48 条 hanxi 拒收的历史档",
                "second_gate": "落位闸兜住老形制:0.x 包缺 portable.lock/Native64(facts::MEASURED_LEGACY_SHAPES)",
                "proof": "hanxi version/remote.go:46-49、:117-135、:172-207;version/check_update.go:25-51;本仓 2026-12-06 API + Range 中央目录实测",
            })),
            // 包内形制:平铺根、反斜杠目录条目、最长条目名与 MAX_PATH 余量的算术。
            "layout.contract" => Ok(json!({
                "zip_root": "平铺:QuickLook.exe / portable.lock / QuickLook.Native64.dll / QuickLook.Plugin\\…(实测无包装目录)⇒ anchor_at_root=true",
                "dir_entries_use_backslash": true,
                "measured_packages": facts::MEASURED_PACKAGES,
                "max_path_limit": facts::MAX_PATH_LIMIT,
                "max_path_slack": facts::MAX_PATH_SLACK,
                "unpack_channel": "既有 InstallChannel::PortableZip(PACKAGES_UNPACKABLE=false:草案那句「走不了通用解包」在 Rust 侧不成立)",
                "why": "zip 2.6.1 的 is_dir 认反斜杠结尾(spec.rs:803-808);落位根 canonicalize 出 \\\\?\\ 形制(unpack.rs:152-157)⇒ 两条 hanxi 的 bespoke 理由在本仓各有解",
                "proof": "facts::PACKAGES_UNPACKABLE 注;hanxi version/manager.go:52-60 与 ADR-0003 的原始坑位(Go archive/zip),不是本仓结论",
            })),
            // 导入契约:整套搬 + 与 hanxi 的一处有意差异(只闸不补)。
            "import.contract" => Ok(json!({
                "scope": "整目录递归(exe + 原生 DLL + QuickLook.Plugin 插件树 + 已有 .config 设置)",
                "requires_running_absent": "运行中/外部实例在场即拒(hanxi service.go:367-369:exe 与 DLL 被系统独占,拷贝必败)",
                "version_token": "PE FileVersion → 源目录名嗅探 → imported-<sha256 前 12 hex>,绝不编版本号",
                "baigong_differs": facts::IMPORT_REFUSES_MARKERLESS,
                "engine_evidence": "bg-app/src/importctl.rs:492-498(check_required 源侧先跑)、:749-790(copy_tree 递归,MAX_DEPTH=64)",
                "proof": "hanxi version/manager.go:361-419;service.go:357-386;前端 quicklook.ts:58-67",
            })),
            // 生命周期节奏:数值单源在 facts,本处只做对外投影 + 两处装配根缺口。
            "lifecycle.timings" => Ok(json!({
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "ready_poll_ms": facts::READY_POLL_MS,
                "ready_factor": "命名互斥体在场(OpenMutex(SYNCHRONIZE),会话级裸名);现形状 ReadyProbe 装不下句柄因子 ⇒ 从 process.mutex 推导",
                "external_watch_ms": facts::EXTERNAL_WATCH_INTERVAL_MS,
                "close_grace_ms": facts::CLOSE_GRACE_MS,
                "fetch_budget_ms": facts::FETCH_BUDGET_MS,
                "follow_on_exit_default": facts::FOLLOW_ON_EXIT_DEFAULT,
                "detached_authorization": "spec.process.detached_ok=true;但 Guard::with_detached 产品侧零调用点 + 退出路径无条件 graceful_stop_all ⇒ 「不随宿主关」今天做不到,已列接线请求",
                "idle_policy": "Never(上游本性是开机常驻,hanxi quicklook 全包无 idle 面)",
                "proof": "hanxi service.go:23-24、:107-126、:434-441;instance/probe_windows.go:11-45;store.go:20、:29;version/manager.go:32-33",
            })),
            // 许可与托管边界(机主看得见的合规说明,同 airsnip/bcu 的口径)。
            "license.note" => Ok(json!({
                "upstream": facts::LICENSE_NOTE,
                "hosted_mode": "只启动上游官方二进制,不链接、不分发其代码,无传染性",
                "not_touched": "QuickLook 自有配置(便携目录内 *.config)与插件目录内容不由百工读写",
                "proof": "hanxi module.go:19-20;store.go:14-15;version/models.go:34",
            })),
            other => Err(format!("unknown quicklook dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, QuickLook);
