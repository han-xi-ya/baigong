//! windterm —— 方言层:只做**装不进 Spec 的判据投影**,零引擎改动、零副作用。
//!
//! 通用面(版本列表/下载校验/解包落位/账本/启停/唤窗/强杀)全部复用
//! bg-artifact + bg-process + bg-app 装配根;本文件的每个 rpc 方法返回的都是
//! `spec.rs` 字段或 hanxi `文件:行` 实证的事实,**不自带常数**(数值单源在
//! [`facts`] 与 `spec.rs`,同一事实两处写就是第二来源)。
//!
//! 三条本家特有的不可妥协语义(逐条出处在对应方法里):
//! 1. **多实例 + 无信使**:二次拉起得到的是又一个独立进程,且它与已跑实例共用同一份
//!    数据目录 —— hanxi 明令「绝不代起共享同一数据目录的第二实例」
//!    (`instance/instance.go:17-19`),唤窗只允许按 PID 直操作已有窗口;
//! 2. **凭据面:百工只搬不读**:会话/凭据索引在上游自己的 profiles 目录里
//!    (2.4.0 起为 `.wind/profiles`,位置首启由用户选),百工的账本只记路径与摘要,
//!    导入是整树复制;任何凭据内容与凭据文件路径都不许进声明面/账本
//!    (机主裁决见 `docs/refactor/DECISIONS.md` 的 D 项;判据见 `tests/windterm_spec.rs`);
//! 3. **会话类退出=有实际损失**:N3 终裁 confirm-force 档(hanxi `module.go:12`、
//!    `service.go:32-34、426-457`),强杀前必须用户明确同意,提权目标如实 blocked 降级。
//!
//! **预算口径**:xtask dialect 闸只数本文件行数(≤300,`xtask/src/gate.rs::DIALECT_CAP`);
//! 判据与常量在 `facts.rs`,声明面在 `spec.rs`,超了就再拆子文件,**绝不删判据注释凑数**。

pub mod facts;
pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// WindTerm:版本面与进程面走引擎,多实例/凭据/退出分档的判据在本模块。
#[derive(Default)]
pub struct WindTerm;

/// Spec 公开访问器(装配根/测试单源,同 airsnip/flclash/rufus/bcu 形态)。
/// 注册行(`lib.rs` 的 `pub mod windterm;`)由主会话代加,落地前
/// `tests/windterm_spec.rs` 用 `#[path]` 直编 `spec.rs`/`facts.rs`。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

#[async_trait]
impl Module for WindTerm {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言 RPC:**只投影判据,不新造行为**。凡是要碰进程/磁盘/网络的动词都在引擎
    /// 通用面上(`HostedCommand::{Start,Stop,Activate}` 与 `bootstrap::hosted_action`
    /// 的 open_dir/import_local/terminate 分支),本层一律不接管、也不假装接管。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // ── 凭据红线的能力档(本模块第一纪律)──
            // 上游事实:数据目录 = 便携包内的 profiles 目录(hanxi
            // `version/manager.go:18`「portable 数据随主程序目录自包含」、
            // `windterm.ts:148、155`;官方 2.4.0 notes「Supports specifying the path of
            // the .wind profiles folder」+ discussion #635 维护者答复),内容含主机列表、
            // 用户名/密码(上游自带保护 + 可选 master password,README:76 与 2.6.0 notes)
            // 与私钥引用(Agent Forwarding 用本地私钥,2.7.0 notes)。
            // 百工处理:**只引用目录,从不读写内容**;hanxi 侧同样没有任何读凭据的 RPC
            // (本地账本键全集 = [`facts::HANXI_LEDGER_KEYS`])。
            "data.credential.contract" => Ok(json!({
                "stored_by": "upstream",
                "location": "便携包自己的程序目录内的 profiles 数据目录(2.4.0 起为 .wind/profiles;首启路径由用户选定,百工不代选)",
                "content_classes": ["主机/会话列表", "登录用户名与密码(上游加密 + 可选主密码)", "本地私钥引用与 agent forwarding"],
                "baigong_ledger": "仅路径与摘要(versions/windterm/windterm_<ver>/meta.json 的 module/version/origin/installed_at/exe/digest/imported)",
                "reads_credentials": false,
                "copies_whole_tree_on_import": true,
                "never_asks_for": ["password", "passphrase", "private key content", "token"],
                "config_dir_declared": spec::SPEC.config_dir,
                "forbidden": ["把凭据内容或凭据文件路径写进百工账本/声明面", "把 profiles 目录当配置目录入口下发", "在回执或话术里回显任何凭据"],
                "proof": "hanxi version/manager.go:18、294-299、327、496-502; service.go:507-520; store.go:14-24; windterm.ts:82、93、148、155; 上游 README:76 + 2.4.0/2.6.0/2.7.0 release notes + discussion #635",
            })),
            // ── 唤窗判据(为什么禁类名、为什么禁信使)──
            // 类名:Qt 窗口类名随版本漂移(`Qt5XXQWindowIcon` 家族),hanxi
            // `instance/prober.go:8-9` 原文「绝不按类名 FindWindow」;
            // 信使:多实例应用二次拉起=又一个独立进程,且共用同一数据目录
            // (`instance/instance.go:17-19`「风险留给用户双击、不由 Hanxi 制造」)。
            // 引擎等价面 = `bg-process::Guard::activate` → `bg_win32::window::focus_for_pid`
            // (按 PID 过滤可见+标题非空 → IsIconic 才 SW_RESTORE → 置前),
            // 与 hanxi `probe_windows.go:79-108` 的 FocusMainWindow/FocusAnyWindow 同语义。
            "window.focus.policy" => Ok(json!({
                "mode": "pid_direct",
                "via": "EnumWindows(按PID, 可见+标题非空) -> IsIconic?SW_RESTORE -> 置前",
                "window_class": "forbidden(Qt 类名随版本漂移,prober.go:8-9)",
                "title_match": "forbidden(只做标题非空过滤,不做前缀/模糊匹配)",
                "messenger": "forbidden(多实例:二次拉起得到独立新进程并与已跑实例共用同一数据目录)",
                "external": "只唤回已有窗口,绝不代起第二个共用数据目录的实例(service.go:354-360)",
                "proof": "hanxi instance/prober.go:4-12; instance/probe_windows.go:63-108; instance/instance.go:17-19; service.go:341-387",
            })),
            // ── 退出分档(N3 终裁:会话类 = 中断有实际损失)──
            // 自有实例:身份复核 → 按自有 PID 投 WM_CLOSE → 宽限 5s → 再复核 → Job 强杀
            // (hanxi `instance/instance.go:278-320`、`close_windows.go:20-46`)。
            // 活动会话时 WM_CLOSE 会被**模态断开确认框**挡住 → 宽限耗尽才强杀,
            // 这是退出钮"一次点击=知情授权"的语义(`instance.go:13-16`)。
            // 外部实例:confirm-required 首入 → 用户确认 → 携 confirm 重入执行;
            // 探针取不到 PID 时保守拒手(`service.go:431-434`)。
            "instance.quit.policy" => Ok(json!({
                "grace_ms": spec::SPEC.process.grace_ms,
                "owned": "身份复核 → 按自有 PID 投 WM_CLOSE → 宽限 → JobObject 强杀兜底(退出钮即用户第一人称要关,不再二次弹窗)",
                "external_tier": "confirm-force(N3 终裁;强杀前必须取得用户明确同意)",
                "external_risk": facts::EXTERNAL_QUIT_RISK,
                "modal_block": "活动会话的断开确认框是模态的,WM_CLOSE 可能被挂住 → 宽限耗尽落强杀",
                "unidentified_target": "探针在场但取不到 PID 时拒绝动手,回指引(不猜身份)",
                "never": ["按进程名广播关窗(多实例会误伤用户自开会话窗)", "未经确认强杀外部实例"],
                "proof": "hanxi module.go:12; service.go:32-34、390-457; instance/instance.go:52-55、278-320; instance/close_windows.go:20-46",
            })),
            // ── 提权档的现状口径(能力位判据)──
            // 上游清单 asInvoker ⇒ **本家不需要提权通路**;而百工侧
            // `bg_win32::elevate` 的 run_elevated/is_elevated 在产品侧零消费点
            // (2026-12-06 复核,MODULES.md §6.2 同记),所以:
            // - 声明面**没有任何以提权为前置的动词**(actions 表里没有 elevate 类 id);
            // - 唯一与权限有关的事实是"外部副本以管理员运行"时的 UIPI 拦截 ⇒
            //   如实 blocked 降级,只给指引(`service.go:451-452`),
            //   任何"百工替你提权/已替你结束提权进程"的表述都不许出现在声明面。
            "elevate.contract" => Ok(json!({
                "manifest": facts::MANIFEST,
                "needs_elevation": false,
                "wired": facts::ELEVATE_WIRED,
                "install_channel_requires_elevation": spec::SPEC.install_channel.requires_elevation(),
                "elevated_external_path": "guide_only",
                "guidance": facts::EXTERNAL_ELEVATED_GUIDANCE,
                "forbidden_phrases": facts::FORBIDDEN_ELEVATE_CLAIMS,
                "proof": "hanxi instance/prober.go:10-12; version/manager.go:16; service.go:451-452; bg-app 侧 elevate 消费点 grep 零命中(2026-12-06)",
            })),
            // ── 交付完整性档(本家是"无信任根"降级链的实证出处)──
            // 上游 releases 全量无 GitHub digest(2026-12-06 实测 32 条 release 逐资产
            // `digest` 全缺,与 hanxi `remote.go:6-7、70-75` 的 2026-09-23 实测一致)⇒
            // 无官方信任根,`verifiedHash` 恒 false 供 UI 如实标注(`manager.go:10-13、493-499`);
            // 上游哪天回填 digest,hanxi 侧自动升格内核官方摘要主链(`remote.go:148-153、205-207`、
            // `manager.go:192-211`),百工侧的对应物是 `fetch::Asset.digest` 在场即核。
            // 落点差异(如实记):hanxi 把降级链做在模块 bespoke 下载里;百工引擎的
            // 短读闸/镜像回退/解包闸门/CRC 校验是通用面(`bg-artifact/src/fetch.rs:1312-1320`、
            // `unpack.rs` + zip 2.6.1 的 Crc32Reader),模块侧不重写下载器。
            "install.integrity" => Ok(json!({
                "official_digest": facts::OFFICIAL_DIGEST_PRESENT,
                "verified_hash": facts::VERIFIED_HASH,
                "layers": facts::INTEGRITY_LAYERS,
                "self_computed_digest_ledger": "降级链落自算摘要供重装比对(hanxi manager.go:236-238、493-502;同版本异摘要的防漂移由 Tree.Commit 收口)",
                "layout_self_check": "包内必须有 WindTerm.exe 且非空,否则丢弃中转目录(manager.go:256-268)",
                "ui_must_disclose": "无官方摘要 ⇒ 版本行/安装回执必须按无摘要档如实标注,不得写成官方校验",
                "proof": "hanxi version/manager.go:6-13、192-238、256-268、493-502; version/remote.go:6-7、70-75、148-153、205-207; windterm.ts:167-168",
            })),
            // ── 定名关系(裸 EXE 改名规则在本家为何不适用)──
            // 三段名字各管一件事:资产名带**资产版本**(实测 tag 2.6.0 的包是
            // WindTerm_2.6.1_*.zip)、包根目录名 = `WindTerm_<资产版本>`、主程序名恒
            // `WindTerm.exe`。百工 `Tree::install` 命中锚点即把包装目录**提升为落位根**
            // (剥壳,`bg-artifact/src/tree.rs:268-290`)⇒ anchor/process.exe/进程名三者
            // 同字面量且**与版本无关**;hanxi 刻意不解套(`manager.go:15-18`)故多一层壳。
            // 结论:任何把 `WindTerm_<ver>` 写进 process.exe 的做法都注定在某些版本上落空
            // (tag 与资产版本错位在本家是 5 条稳定版里的 3 条,不是孤例)。
            "layout.naming" => Ok(json!({
                "asset_pattern": facts::PORTABLE_PATTERN,
                "wrapper_dir_prefix": facts::WRAPPER_PREFIX,
                "wrapper_dir_source": "资产版本(非 tag):tag_matches_asset 实测稳定版 5 条中 3 条错位",
                "anchor": spec::SPEC.layout.anchor,
                "process_exe": spec::SPEC.process.exe,
                "exe_name_is_version_free": true,
                "bare_exe_rename_needed": false,
                "baigong_vs_hanxi": "百工剥壳落位 windterm_<ver>/WindTerm.exe;hanxi 保持原布局 windterm_<ver>/WindTerm_<ver>/WindTerm.exe",
                "proof": "hanxi version/manager.go:15-18、42-45、415-428; version/remote.go:8-9、128-146; bg-artifact/src/tree.rs:268-290、393-395",
            })),
            // ── 就绪判据档(为什么 ready_probe 留 None 而不是填个单因子)──
            // hanxi 的 WaitReady 等的是「可见 + 带标题的顶层窗口」×进程归属
            // (`probe_windows.go:63-77`),150ms 轮询、20s 上限(`service.go:28-30`);
            // 百工 `ReadyProbe` 只有 process/port 两因子 ⇒ 窗因子无处表达,留 None
            // 并在这里给出可回读的事实句。**填进程因子=拿"起来了"冒充"窗出来了"**,
            // 正是 `bg-artifact/src/spec.rs::ReadyProbe` 头注要防的那类谎。
            "ready.policy" => Ok(json!({
                "factor": "可见 + 标题非空的顶层窗口(按 WindTerm.exe 的 PID 集合收敛)",
                "poll_ms": facts::READY_POLL_MS,
                "timeout_ms": facts::READY_TIMEOUT_MS,
                "spec_ready_probe": spec::SPEC.process.ready_probe,
                "why_none": "ReadyProbe 现只有进程/端口两因子,窗口因子无处表达;填进程单因子等于把『进程起来了』当就绪",
                "first_window_cost": "Qt 全家桶(4900+ 文件、内嵌 vcxsrv/winpty 资源加载)首窗明显慢于极速内核家族(windterm.ts:155 口径 1~5 秒)",
                "proof": "hanxi service.go:28-30、376-380; instance/probe_windows.go:63-97; instance/prober.go:30",
            })),
            other => Err(format!("unknown windterm dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, WindTerm);
