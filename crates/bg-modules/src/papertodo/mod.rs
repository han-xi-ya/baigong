//! papertodo —— 方言层:桌面便签的**判据投影**,零引擎改动、零 IO。
//!
//! 通用面(版本列表/下载校验/落位账本/启停/Job)全走 bg-artifact + bg-process;
//! 本文件只把 `facts.rs`/`spec.rs` 的既有事实投影出去(每条带 hanxi `文件:行` 或
//! 上游一手出处),不写第二份判据(档案 #2),不自带第二份常数。
//!
//! **判据住在哪里(单源)**
//! - `facts.rs` —— argv 词表(逐条出处)、数据落点与两套卸载语义的差异、互斥体/管道名、
//!   变体与运行时依赖、监督数值、实测发布账;
//! - `spec.rs` —— Spec 全声明面 + CatalogEntry,非常规取值就地配"为什么";
//! - 本文件 —— Module 契约与 rpc 投影(不写判据);
//! - `tests/papertodo_spec.rs` —— 离线判据(零网络、零进程、零弹框、零读写机主文件)。
//!
//! **接线点清单(2026-12-06 在 `crates/bg-app/src`、`crates/bg-process/src` grep 实测)**
//! 1. `pub mod papertodo;` 注册行由**主会话代改**(lib.rs/registry.rs 不归本波)。
//! 2. **信使通道零消费点**:`Messenger::SecondInstance` 在装配根与守卫里都没有分支
//!    (只有 `WinCommand` 有:`bootstrap.rs:1086`、`guard.rs:838`、`importctl.rs:330`)
//!    ⇒ 唤回纸片/收拢纸片两颗钮今天 `Unwired`;show/hide/exit 三枚词的实现面就是这一条。
//! 3. **优雅退出没有档可接**:`QuitSignal` 三档(WindowClose/StdinLine/Immediate)不含
//!    "argv 信使",故本家今天走整树终止(`spec.rs::process.quit_signal` 的三重论证);
//!    接上第 2 条那天才谈得上"先请它自行退出"。
//! 4. **卸载 = 整目录删除**:`bg-artifact/src/tree.rs:328-344` 无"按名单删程序件"的钩子,
//!    而便签数据就在版本目录里 ⇒ 后果全部落在 `uninstall_advisory`(第 1 条数据红线)。
//! 5. **固定单目录位不存在**:`single_version_dir` 只在 NSIS 通道(`spec.rs:1022-1028`),
//!    裸 EXE 通道只能用版本目录 ⇒ "切换版本 = 换一叠便签"是引擎档位的直接后果。
//! 6. **提权**:装配根 `run_elevated`/`is_elevated` 零消费点 —— 本家**与提权无关**
//!    (上游清单无 requestedExecutionLevel),所以七条动作一条都不因此降级。
//! 7. **远程下载链的资产挑选**:glob 表达不出 hanxi 那条锚定正则(排除 win7BestEffort、
//!    双变体齐备才入列)⇒ 挑中谁取决于 API 资产数组顺序;变体轴(no-runtime 2.4MB)
//!    今天没有声明位。两条都记在 `version.contract`,修法归引擎。

pub mod facts;
pub mod spec;

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

/// PaperTodo 桌面便签:版本/落位/启停走引擎,argv 词表与数据后果由本方言投影。
#[derive(Default)]
pub struct Papertodo {
    // Guard 由装配根持有;方言只给判据表(piik/mangodisk 同形态)
    _priv: (),
}

/// Spec 公开访问器(装配根/UI/测试单源)。注册行未落地前判据用 `#[path]` 直编本文件。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用,与其余各家同形)。本家 `args` 恒空,无需端口/数据目录上下文,
/// 光这一枚就能真启动(对照 piik 需要 `make_service_guard`)。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

#[async_trait]
impl Module for Papertodo {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    /// 方言面:**只投影判据,不新造行为**。
    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // ── argv 词表:本家的前置取证项(结论:上游**有**公开 CLI;拉起**零参数**)──
            "cli.contract" => Ok(json!({
                "has_public_cli": true,
                "cli_source": "上游 v3.40 README.md:203-221「启动参数」段(一手);词表本体 src/StartupCommand.cs:90-95",
                "cold_start_args": [],
                "cold_start_args_proof": "hanxi instance/instance.go:126-130 的 sup.Spec 不填 Args(内核有该位:supervisor.go:102)+ :111 原注『无后台启动 CLI』+ 上游 App.xaml.cs:42 空参数 = Kind.None(正常启动)",
                "words": facts::COMMANDS.iter().map(|c| json!({
                    "word": c.word,
                    "aliases": c.aliases,
                    "effect": c.effect,
                    "proof": c.proof,
                    "hanxi_sends": c.hanxi_sends,
                })).collect::<Vec<_>>(),
                "dash_optional": "参数可省略 --(README.md:217;实现 StartupCommand.cs:140-143 Normalize 剥 - 与 / 并小写)⇒ hanxi 带的裸词 show/hide/exit 与 README 的 --show/--hide/--exit 同一档",
                "second_instance": "已在运行时带参数启动不新建进程:抢不到互斥体 → argv 经管道转发给主实例 → 自退(App.xaml.cs:50-54 + SingleInstanceHelper.cs:49-70);无参数二次拉起 = show(README.md:221 + App.xaml.cs:172)",
                "messenger_words_used_by_hanxi": facts::MESSENGER_WORDS,
                "messenger_wired_in_baigong": false,
                "messenger_gap": "SecondInstance 在 bg-app/bg-process 零消费点(实测 grep)⇒ show/hide/exit 今天没有执行面,故 open_window/hide_papers 两颗钮标 Unwired,不摆假入口",
                "not_a_cli_flag": "--mcp 只在上游 main(v4.0.0-beta2 README:91)出现,v3.40 的启动参数段与源码词表都没有它;hanxi module.go:24 亦明令『不碰 --mcp 便签内容通道』⇒ 不进本托管的词表",
                "proof": "hanxi internal/modules/papertodo/{module.go:24,instance/instance.go:96-149,instance/messenger.go:15-28} + PaperTodo v3.40{README.md:203-221,src/StartupCommand.cs,App.xaml.cs}",
            })),
            // ── 数据落点与卸载后果(机主可见的数据红线)──
            "data.locus" => Ok(json!({
                "shape": "绿色单文件 EXE + 数据同级(便签数据随套件目录走,非改道、非全局目录)",
                "files": facts::DATA_FILES,
                "proof_upstream": "src/StateStore.cs:25-27,35-36(data.json/data.backup.json 取 AppContext.BaseDirectory)+ src/NoteImageStore.cs:43(note-assets.lmdb 同根)+ src/AppDataDirectory.cs:5-10,47(便携构建恒 BaseDirectory;LocalAppData 分支只在 PAPERTODO_STORE_BUILD 下)",
                "proof_hanxi": "hanxi version/manager.go:25(原注『与 exe 同目录,卸载必须保留』)、:59、:48(models.go Dir 字段注)、service_surface_test.go:178-198(夹具验卸载后数据仍在)",
                "hanxi_uninstall": {"victims": facts::UNINSTALL_VICTIMS, "keeps_data": true, "proof": "version/manager.go:344-359 + papertodo.ts:164-170,303,309"},
                "baigong_uninstall": {"keeps_data": false, "mechanism": "Tree::uninstall = remove_dir_all(版本目录),没有按名单删件的钩子", "proof": "bg-artifact/src/tree.rs:328-344;crates/bg-modules/src/trait_.rs 无卸载钩子"},
                "consequence": "删托管目录会连便签一起删,不可恢复 ⇒ 卸载话术必须点名 data.json/note-assets.lmdb/plugins 并给迁出出口(spec.uninstall_advisory + actions open_dir)",
                "shared_across_versions": facts::DATA_SHARED_ACROSS_VERSIONS,
                "shared_across_versions_reason": "hanxi 靠固定单目录做到升级不迁移(version/manager.go:57-64);百工的版本目录名恒带版本段(tree.rs:389-394,single_version_dir 只在 NSIS 通道)⇒ 每版各一份数据,切版本即换一叠便签",
                "shared_with_upstream_copy": spec::SPEC.data_dir_shared_with_upstream,
                "content_untouched": "便签正文百工从不读写(hanxi service.go:38-40 原文 + papertodo.ts:281「Hanxi 不读取便签内容」);不碰 --mcp 内容通道",
                "proof_all": "hanxi version/manager.go:22-25,57-64,130-132,344-359,377-438; service.go:275-300; frontend/src/adapters/papertodo.ts:160-184,295-309",
            })),
            // ── 实例形态:单实例/信使/托盘/唤醒档 ──
            "instance.form" => Ok(json!({
                "window": "有自有窗(纸片窗 + 胶囊 + 设置窗 + 托盘常驻):上游 App.xaml.cs + PaperTodo.csproj:4 WinExe;README.md:192,196 托盘是唯一全局入口、纸片是顶层窗",
                "no_global_hub_window": "上游 README.md:192「PaperTodo 没有主窗口。托盘是唯一的全局入口」讲的是**没有统一的程序主窗/设置枢纽**(全局入口在托盘与主胶囊),不是『该进程没有窗』:ShowAllPapers/HideAllPapers(AppController.cs:1179-1193)直接作用在纸片窗上 ⇒ has_main_window 取 true 的判据是『有没有可供优雅信号的自有窗』,不是『有没有设置窗』",
                "single_instance": {"mutex": facts::MUTEX_NAME, "namespace": "会话 Local(裸名,无 Global\\ 前缀)", "pipe": facts::PIPE_NAME, "proof": "上游 App.xaml.cs:49;hanxi instance/probe_windows.go:12-14,26-33(只申请 SYNCHRONIZE)"},
                "second_launch_behavior": "不新建进程、不弹框:转发 argv 后自退;空参数转发 = show(App.xaml.cs:172)",
                "wake_tier": "命令信使 show(找回全部纸片),不是 WM_CLOSE/枚举窗口 ⇒ spec 的 window_class/window_title_like 留空,has_main_window 仍为 true",
                "states": ["stopped", "starting", "running", "external", "failed"],
                "external_proof": "hanxi instance/instance.go:15-24 五态 + service.go:28,95-105 的 5s 轮询 RefreshExternal(互斥体在场即 external,拿不到 PID:service.go:459,466-468)",
                "baigong_lifecycle_gap": "bg_process::Lifecycle 没有 starting/failed 两档 ⇒ 『启动失败』与『已退出』在本家屏上不可分辨(引擎档位缺口,非声明漏填,同 piik)",
                "tray": "上游自有托盘(README.md:190-197 双击托盘 = 显示并拉回全部纸片);hanxi 侧托盘是宿主入口 module.go:95-101 的 launch 命令,复用 OpenWindow",
                "idle": "不退闲:桌面便签是常驻环境型工具(hanxi instance/prober.go:36-38 原文),与窗口在场与否无关",
                "proof": "hanxi instance/{instance.go:15-24,96-160,prober.go:22-38,probe_windows.go:12-33}; service.go:82-105,368-398,459-468",
            })),
            // ── 停机链:官方 exit 信使(未接线)与今天的整树终止 ──
            "quit.params" => Ok(json!({
                "upstream_channel": "argv 信使携 exit(AppController.cs:1201+ 保存并退出)——hanxi instance/instance.go:96-104 经 supervisor.SetQuitHook 收编为内核 grace 通道",
                "baigong_today": spec::SPEC.process.quit_signal,
                "grace_ms": spec::SPEC.process.grace_ms,
                "grace_consumed_today": false,
                "why_immediate": "QuitSignal 只有三档且没有 argv 信使档:填 WindowClose 是双重假话(上游 App.xaml:4 ShutdownMode=OnExplicitShutdown ⇒ 关窗不退出,白等宽限还关掉机主的纸片),填 StdinLine 需要 stdin 通道(WinExe 无);quicklook/spec.rs:138,162 同判据『填别的档就是演』",
                "data_risk": "最坏损失 = 上一次快照之后的编辑:上游写盘前自动快照(data.backup.json,StateStore.cs:35-36)+ hanxi instance.go:95-97 原注;不是『全部便签没掉』",
                "external_tier": "hanxi 对 external 不越权终止,只回指引『请在其纸片顶栏或托盘菜单中退出』(service.go:460-470);百工侧的显式强杀走 terminate_external(平台级链,与 quit_signal 那条轴无关)",
                "detached": "『随百工关闭』开关默认关(store.go:19,28 + service.go:415 Detached: !GetFollowOnExit)⇒ 默认活过宿主;装配根今天不调 with_detached ⇒ UI 不出那颗勾",
                "job": "JobObject KILL_ON_CLOSE 恒在,开关只切 SetAllowKillOnClose(instance/prober.go:22-26)⇒ NO_KILL_ON_EXIT 不置",
                "proof": "hanxi instance/instance.go:26-29,96-104,151-160,prober.go:22-26; service.go:415,459-470,978-1004; store.go:19-28",
            })),
            // ── 变体与运行时依赖(no-runtime 那条轴今天没有声明位)──
            "variant.contract" => Ok(json!({
                "variants": [facts::VARIANT_SELF_CONTAINED, facts::VARIANT_NO_RUNTIME],
                "default": facts::VARIANT_SELF_CONTAINED,
                "bytes": {facts::VARIANT_SELF_CONTAINED: facts::VARIANT_SELF_CONTAINED_BYTES, facts::VARIANT_NO_RUNTIME: facts::VARIANT_NO_RUNTIME_BYTES},
                "runtime_dependency": facts::REQUIRES_DESKTOP_MAJOR,
                "runtime_probe": "直读 C:\\Program Files\\dotnet\\shared\\Microsoft.WindowsDesktop.App(version/dotnet_windows.go:14-20,61-63),不依赖 dotnet CLI;探测面 = models.go RuntimeStatus",
                "single_dir_overwrite": "hanxi 升级 = 备份旧 exe → 原子改名(swapInExe,manager.go:444-466),数据原地不动;百工 = 新版本目录,数据不迁移(见 data.locus.shared_across_versions)",
                "baigong_gap": "AssetRule 只有一枚 glob ⇒ 变体选择今天无法下发(hanxi 有 SetVariant/GetVariant:service.go:306-324);no-runtime 版缺 .NET 10 桌面运行时的失败提示在装配根没有出处",
                "proof": "hanxi version/models.go:9-22; version/dotnet_windows.go:14-63; service.go:27-30,108-140,306-348; version/manager.go:37-39,57-64,449-466",
            })),
            // ── 版本面:资产形制、摘要覆盖、tag 闸、雷达 ──
            "version.contract" => Ok(json!({
                "delivery": "裸 EXE(无容器可拆)⇒ AssetRule::InstallerOnly + install_bare_exe 通路,落盘名 = spec.process.exe = layout.anchor = PaperTodo.exe(§6.1 第 1 条)",
                "asset_pattern": facts::ASSET_SELF_CONTAINED,
                "excluded_by_name": [facts::ASSET_NO_RUNTIME, facts::WIN7_NAME_MARK],
                "legacy_naming": facts::ASSET_LEGACY_SUFFIXES,
                "legacy_note": "v3.0.1 及更早的资产命名不匹配现行形制 ⇒ 被名字本身挡在列表外(hanxi remote.go:199-202『变体不齐不入列表』),这不是 min_version 的活儿(spec.rs::min_version 三条实证)",
                "win7_blind_spot": "glob 是前缀+末段后缀两段匹配(bg-artifact/src/spec.rs:174-192),锚不住版本号后面的段 ⇒ win7BestEffort 件同样命中,挑中谁看资产数组顺序(实测 v3.40/v3.31 均 self-contained 在前)。修法归引擎:hanxi 用锚定正则 remote.go:56-61",
                "digest_coverage_measured": "2026-12-06 实测 21 条 release / 56 枚资产**全部**带官方 sha256(缺摘要 = 0)⇒ 走摘要硬校验,hanxi 的无摘要降级链在本家今天用不上(version/manager.go:66-76 的链条照记)",
                "tag_gate": {"pattern": facts::TAG_PATTERN, "drops": "draft / prerelease / 非规范 tag(v2.0rc 形态)一并剔除:remote.go:52,180"},
                "latest_ga": facts::LATEST_GA_TAG,
                "prerelease": facts::PRERELEASE_TAGS,
                "radar": "opt-in:hanxi module.go:100-107 实现 extapi.UpdateChecker(check_update.go:27-48 只比版本、不写盘不激活)",
                "proof": "hanxi version/{remote.go:24-61,171-215;manager.go:22-39,66-76,152-166;models.go:9-27;check_update.go:17-48}",
            })),
            // ── 提权档现状口径(任务书引擎事实 3 的反向核对)──
            "elevate.contract" => Ok(json!({
                "required": false,
                "manifest": "v3.40 app.manifest 无 trustInfo/requestedExecutionLevel ⇒ 默认 asInvoker(dpiAware 两项之外别无他条);构建侧确认 PaperTodo.csproj:25 引用该清单",
                "hanxi_hits": "papertodo 全包 elevate/runas/requireAdministrator/740 零命中(与 bcu/rufus/airsnip 各家都有专职提权注释形成对照)",
                "install_step_elevation": spec::SPEC.install_channel.requires_elevation(),
                "wired_in_assembly_root": false,
                "not_blocked_by_unwired_elevation": true,
                "why_no_action_demoted": "七条动作没有一条以提权为实现面(§6.3 第 3 行:判据是『这条动作的实现面在不在』),故装配根 run_elevated/is_elevated 零消费点不构成本家任何降级理由",
                "side_effects": "全程不写注册表、不装服务、不代弹 UAC;开机自启由上游自己与 Windows『启动应用』同步(README/release notes v3.40),百工不代开",
                "forbidden_phrases": ["需要管理员权限", "已为你提权", "提权后重试"],
                "proof": "上游 app.manifest/PaperTodo.csproj(v3.40) + facts::ELEVATION_EVIDENCE + crates/bg-app/src grep 零命中(2026-12-06)",
            })),
            other => Err(format!("unknown papertodo dialect method: {other}").into()),
        }
    }
}

crate::register_module!(spec::ENTRY, Papertodo);
