//! guoheview —— 方言层:通用面(列表/下载校验/解包落位/账本/启停/探活)全部复用
//! bg-artifact + bg-process 引擎,本文件只做**判据表的对外投影**:每个 rpc 方法返回的都是
//! spec 字段或 `文件:行` 实证的事实,不新造行为、不自抄常数(单源纪律:判据住 [`facts`])。
//!
//! **判据住在哪里(单源,别在别处抄第二份)**
//! - `facts.rs` —— 上游协议与实测读数(两通道 JSON、六枚资产名、MD5 形状)、
//!   落位与生命周期数值、冒充词表、引擎缺口账、纯函数判据核。
//! - `spec.rs`  —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么"。
//! - 本文件   —— Module 契约与 RPC 骨架 + 装配根现状对账(谁接了、谁没接、为什么)。
//!
//! **预算口径**:xtask dialect 闸只数**本文件**的行数(`xtask/src/gate.rs::DIALECT_CAP` = 300),
//! `spec.rs`/`facts.rs` 不计;超了就再拆子文件,**绝不删判据注释凑数**。
//!
//! # 本模块的四条红线(逐条一手出处)
//! 1. **文件关联未接管,本批也不裁决** —— hanxi `internal/modules/guoheview/` 全目录
//!    零关联代码(本波亲自 grep:`assoc`/`HKCR`/`Software\Classes`/`.jpg` = 0 命中),
//!    官方接口响应里也没有关联/默认程序开关(`facts::MEASURED_FEED_KEYS` 是全部键集)。
//!    ⇒ 声明面零个关联动作、话术零句接管承诺;`assoc.contract` 只说"未接管 + 待 D64 裁"。
//!    写接管/注册表/撤销关联的实现或桩 = 越出任务边界(白做),不许。
//! 2. **argv 恒空 ⇒ 没有"带图打开"的动词面** —— hanxi 生产两处拉起全无参
//!    (`instance/instance.go:127-133`、`:341-349`)。上游是否收文件路径**未证实**
//!    (`facts::FILE_ARG_UNVERIFIED`),所以既不猜一个 `"<file>"` 占位符,也不写
//!    "能把这张图交给看图器"的话术(词表见 `facts::FORBIDDEN_FILE_ARG_CLAIMS`)。
//! 3. **窗口寻址只按 PID,绝不按类名** —— `UiCore_Window` 是果核 core-ui 的共享类名,
//!    hanxi 两处明令禁止(`instance/prober.go:15-16`、`instance/probe_windows.go:18-19`)
//!    ⇒ `process.window_class` 恒 None;`terminate`/唤窗全部收敛到"进程名 + 按 PID 过滤"。
//! 4. **远程链今天接不通,不在声明面糊过去** —— 上游是自建 JSON 发布接口:
//!    `Source::Channels` 在 fetch 层直接 return Err(`bg-artifact/src/fetch.rs:298-307`,
//!    注释点名的第一个真消费者就是本家),而 `Source::Site` 那档只会扫 HTML 链接
//!    (`fetch.rs:291-297`)⇒ 两条路今天都取不到版本列表。缺口逐条记在
//!    `facts::ENGINE_GAPS`,不拿 `Source::Github` 冒充(那会拼出不存在的仓库页)。
//!
//! **为什么没有 mod 级接缝(set_source 之类)**:本家是 Hosted 形态,取数/执行件全在装配根
//! 引擎面(D60 的自建轨道形制不适用);方言只交判据,今天没有任何 IO 需要注入。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

pub mod facts;
pub mod spec;

/// Spec 公开访问器(装配根/UI/测试单源,同 quicklook/ccswitch/bcu 形态)。
/// 注册行未落地前集成测试引不到本函数,`tests/guoheview_spec.rs` 用 `#[path]` 直编
/// `mod.rs`(连带 facts/spec 两份),判据一字不改。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[derive(Default)]
pub struct GuoheView {
    // Guard 由装配根持有;方言只给判据表(airsnip/ccswitch/quicklook 同形态)
    _priv: (),
}

#[async_trait]
impl Module for GuoheView {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC 骨架。命名对齐 hanxi 后端方法(`guoheview/service.go` 的 RPC 导出面),
    /// **只有纯判据可以直接服务**,凡是要碰进程/磁盘/网络的都归装配根的引擎面:
    /// 启停唤窗走 `HostedCommand::{Start,Stop,Activate}`、装卸走 `Install/Uninstall`、
    /// 导入走 `"import_local"` handler —— 本层刻意不再开第二套"看起来会响应"的方法
    /// (档案 #32:假入口的形状就是"有个方法名但没有实现")。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // 第一号判据:关联归上游,百工不代管也不代还原(D64 未裁)。
            "assoc.contract" => Ok(json!({
                "taken_over": false,
                "declared_unverified": "关联由该看图软件自己做;百工不注册、不改默认程序、不代撤销",
                "hanxi_evidence": "internal/modules/guoheview/ 全目录零关联代码(本波实测 grep:注册表 Classes 键、assoc 调用、扩展名登记各零命中)",
                "feed_evidence": "官方接口响应键集里没有关联/默认程序字段(facts::MEASURED_FEED_KEYS)",
                "local_evidence": "本机 .jpg 的用户级默认处理项是某个 AppX ProgId(实测读值),与果核看图无关",
                "pending_decision": "D64 待机主裁决(DECISIONS.md §38)",
                "forbidden_phrases": facts::FORBIDDEN_ASSOCIATION_CLAIMS,
            })),
            // 窗口唤起的三分支与结果词表:逐字对 hanxi,含百工侧缺的那半截。
            "open.contract" => Ok(json!({
                "argv": facts::ARGS_PRODUCTION,
                "argv_note": "生产恒无参拉起(instance/instance.go:84-87、:127-133、:341-349)",
                "file_arg": facts::FILE_ARG_UNVERIFIED,
                "hanxi_outcomes": facts::CONTROL_OUTCOME_ACTIONS,
                "outcome_keys": facts::CONTROL_OUTCOME_KEYS,
                "baigong_covered": ["running → 唤自有实例窗(HostedCommand::Activate)", "stopped → Start 后冷启动开窗"],
                "baigong_missing": ["external → 唤回用户自开的窗(FocusExternal)", "external → 另开不进 Job 的独立窗(LaunchDetachedWindow)"],
                "refusal_text_when_external": "唤起失败：实例未运行或没有可唤起的窗口(bg-app/src/bootstrap.rs:3091-3093)",
                "states": facts::STATE_VOCABULARY,
                "no_messenger": "module.go:11-13 原注「无信使转发路径」;二次拉起得独立新窗口(prober.go:9-11)",
                "never_by_class_name": facts::FORBIDDEN_WINDOW_CLASS,
                "proof": "hanxi service.go:387-443、instance/instance.go:142-176、probe_windows.go:91-113;guoheview.ts:92-107",
            })),
            // 退出参数:优雅通道为什么是真的,以及 external 档的越权边界。
            "quit.params" => Ok(json!({
                "signal": "WindowClose(按自有 PID 投 WM_CLOSE)",
                "wm_close": facts::WM_CLOSE,
                "grace_ms": facts::CLOSE_GRACE_MS,
                "grace_equals_engine_default": true,
                "observed": "关窗即退:投 WM_CLOSE 后实例数 3 秒内归零(hanxi prober.go:17-19 真机实测 3.2.7)",
                "job_fallback": "JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE(prober.go:7-9)",
                "external_policy": facts::QUIT_EXTERNAL_MESSAGE,
                "follow_on_exit_default": facts::FOLLOW_ON_EXIT_DEFAULT,
                "idle_policy": "Never —— 进程活着=窗口开着=用户在看图(module.go:14-15)",
                "proof": "hanxi instance/instance.go:31、:104-108、:165-187;close_windows.go:9-41;service.go:446-475",
            })),
            // 上游协议形制:两通道、至多两条、无历史、无 tag、无镜像。
            "feed.contract" => Ok(json!({
                "kind": "自建 JSON 发布接口(非 GitHub、无仓库页)",
                "stable_url": facts::PRODUCT_BASE,
                "beta_url": facts::BETA_URL,
                "rows_max": 2,
                "history": "无历史版本 ⇒ 回滚只靠导入本地(module.go:9-10)",
                "measured_rows": facts::MEASURED_FEED_ROWS,
                "response_keys": facts::MEASURED_FEED_KEYS,
                "code_field_unreliable": facts::CODE_FIELD_IS_UNRELIABLE,
                "version_shape": "v + version + '.' + version_code(四段,remote.go:120、:137)",
                "beta_entry_rule": facts::BETA_ENTRY_RULE,
                "cache_ttl_ms": facts::FEED_CACHE_TTL_MS,
                "engine_gaps": facts::ENGINE_GAPS,
                "proof": "hanxi version/remote.go:26-39、:82-149、:200-241;version/models.go:14-38",
            })),
            // 交付形制与完整性链:便携 zip 三选一的依据 + 四层校验 + 弱摘要这一档。
            "asset.contract" => Ok(json!({
                "pattern": facts::PORTABLE_PATTERN,
                "measured_names": facts::MEASURED_ASSET_NAMES,
                "portable_zips": facts::MEASURED_PORTABLE_ZIPS,
                "rejected": facts::MEASURED_REJECTED_ASSETS,
                "why_zip_only": "安装器 exe 写系统;.7z 需外部解压依赖(version/models.go:16-18)",
                "hanxi_fallback_extra_hits": facts::HANXI_FALLBACK_EXTRA_HITS,
                "integrity_layers": facts::INTEGRITY_LAYERS,
                "official_digest": "MD5(hanxi downloader.go:21 形状闸 + manager.go:198-202 拒无摘要安装)",
                "digest_grade_in_baigong": "Weak(bg-artifact/src/releaseinfo.rs:399)⇒ require_official_digest 必须 false,否则列表恒空",
                "url_shape": "GET .../release-files/<id>/download → 302 → /uploads/releases/<rid>/rf_<rand>.zip(实测:名与版本只在接口 JSON 里,URL 无信息)",
                "proof": "hanxi version/remote.go:44-61、:127-130、:181-196;manager.go:198-243",
            })),
            // 包内布局:包装层与便携标记两条,以及它们各自的接线现状。
            "layout.contract" => Ok(json!({
                "tree_prefix_hanxi": facts::HANXI_DIR_PREFIX,
                "tree_prefix_baigong": facts::TREE_PREFIX_NO_UNDERSCORE,
                "why_no_underscore": "引擎包装层收割只认 starts_with(tree_prefix)(tree.rs:427-431),固定名 GuoheViewPortable 不以 guoheview_ 开头 ⇒ 带下划线会每次远程安装都拒装",
                "wrapper_dir": facts::WRAPPER_DIR_NAME,
                "wrapper_dir_verified": "hanxi 实测 3.2.7(manager.go:335);3.5.0.132 未复测(未下包、本机未装)",
                "portable_mark": facts::PORTABLE_MARK,
                "portable_mark_note": facts::PORTABLE_MARK_IS_NOT_A_LAYOUT_GATE,
                "imported_tokens": facts::IMPORTED_TOKEN_SHAPES,
                "proof": "hanxi version/manager.go:25-41、:335-407、:420-429;本仓 tree.rs:156-165、:373-398、:404-460",
            })),
            // 导入契约:整套搬 + 与 hanxi 的一处有意差异(补写件不存在)。
            "import.contract" => Ok(json!({
                "scope": "整目录递归(exe + 解码内核 DLL + resources/ + plugins/ + config.ini)",
                "requires_running_absent": facts::IMPORT_REFUSES_WHEN_RUNNING,
                "version_token": "PE FileVersion → 失败落 imported-<sha256 前 12 hex>(hanxi manager.go:465-475)",
                "rollback_is_the_only_path": "远程列表无历史版本 ⇒ 旧版只能靠导入(module.go:9-10)",
                "baigong_differs": "缺 portable.ini 的目录:hanxi 补写(manager.go:483),百工不补也不闸(facts::ENGINE_GAPS 第 4 条)",
                "proof": "hanxi version/manager.go:452-500;service.go:337-355;前端 guoheview.ts:65-73",
            })),
            // 生命周期节奏:数值单源在 facts,本处只做对外投影 + 两处装配根缺口。
            "lifecycle.timings" => Ok(json!({
                "ready_timeout_ms": facts::READY_TIMEOUT_MS,
                "ready_poll_ms": facts::READY_POLL_MS,
                "ready_factor": "可见 ∧ 标题非空的顶层窗(按 PID 集合过滤);现形状 ReadyProbe 装不下窗口因子 ⇒ ready_probe = None",
                "external_watch_ms": facts::EXTERNAL_WATCH_INTERVAL_MS,
                "close_grace_ms": facts::CLOSE_GRACE_MS,
                "download_budget_ms": facts::DOWNLOAD_BUDGET_MS,
                "download_retries": facts::DOWNLOAD_RETRIES,
                "journal_steps": facts::INSTALL_JOURNAL_STEPS,
                "progress_stages": facts::PROGRESS_STAGES,
                "store": { "file": facts::STORE_FILE, "keys": facts::STORE_KEYS },
                "version_normalize": facts::VERSION_NORMALIZE_RULE,
                "detached_authorization": "spec.process.detached_ok=true(store.go:18 默认 false ⇒ Detached=!followOnExit);装配根今天不调 with_detached ⇒ 「不随百工关闭」做不到,已列接线请求",
                "updater_note": "内置 GuoheView-Updater.exe 只在应用内点击后拉起,子进程由 JobObject 继承兜底;config.ini 的 [update] 仅有 min_check_interval,官方无关闭自动更新开关(hanxi prober.go:22-24)",
                "proof": "hanxi service.go:27-28、:90-110、:139、:375、:426-439;instance/probe_windows.go:64-89;store.go:15-22",
            })),
            // 许可与托管边界(机主看得见的合规说明,同 airsnip/bcu/quicklook 口径)。
            "license.note" => Ok(json!({
                "upstream": "闭源 freeware(module.go:8 原文),未开源 ⇒ repo_url 指官网而非仓库页",
                "hosted_mode": "只下载并启动上游官方发布物,不链接、不分发其代码",
                "not_touched": "config.ini 内容不由百工读写;hanxi 侧也只补写 portable.ini 一个开关键,不改上游配置语义(module.go:16-18)",
                "not_repackaged": "上游包不进取决于 D31 红线名单口径,本家只代管官方直链",
                "proof": "hanxi module.go:5-21;version/manager.go:420-429;instance/prober.go:22-24",
            })),
            other => Err(format!("unknown guoheview dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, GuoheView);
