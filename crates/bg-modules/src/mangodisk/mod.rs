//! mangodisk —— 方言层:裸 EXE 托管 + Tauri 单实例家族里**扫描/清理业务全在上游
//! 窗口内完成**这一家的判据投影,零引擎改动。
//!
//! 通用面(版本列表/下载校验/落位账本/启停/唤窗)全部复用 bg-artifact + bg-process
//! 引擎;本方言只做**判据表的对外投影**——每个 rpc 方法返回的都是 spec 字段或
//! hanxi `文件:行` 实证的事实,不新造行为、不自带常数(单源纪律同 rufus)。
//!
//! 本家特有的三条不可妥协语义(逐条出处注在对应方法里):
//! 1. **百工永不代跑扫描/清理/删除** —— module.go:2 包注把范围钉死为纯托管
//!    (「磁盘扫描、清理、卸载和系统设置均在上游窗口内完成」),hanxi 服务面逐方法
//!    核对零 scan/clean/delete 型 RPC;全盘枚举与删文件的**后果面**归上游窗口,
//!    验收判据也不许拿机主真实磁盘做扫描(任务书红线,与 rufus 不碰用户磁盘同一条);
//! 2. **唤窗权威通道是单实例信使,直唤只是兜底形状** —— 主窗可被"关闭即隐藏"
//!    驻留托盘(instance.go:27-30),届时无可见窗;hanxi 实证链 = spawnMessenger →
//!    tauri-plugin-single-instance 回调无条件 show+focus(messenger.go:8-12)。
//!    百工引擎 activate 现为按 PID 直唤(guard.rs:742-746,只认可见+标题非空):
//!    窗被藏时直唤探不到窗,**如实报未响应即不谎报**——"已唤起"这句只在信使链
//!    接线后可说(缺口列 process.family/window.focus.policy);
//! 3. **零提权面** —— hanxi mangodisk 全包 grep(elevat|admin|runas|UAC|提权|管理员)
//!    2026-12-06 实测零命中:运行与安装都不要求管理员,与 rufus 的
//!    requireAdministrator 相反。这条**不是**「提权通路未接线」的连带项——
//!    本家动作与提权无关,能力位照常 Wired(任务书引擎事实 3 的反向核对)。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

#[derive(Default)]
pub struct Mangodisk {
    // Guard 由装配根持有;方言只给判据表(airsnip/flclash/rufus 同形态)
    _priv: (),
}

#[async_trait]
impl Module for Mangodisk {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&spec::SPEC)
    }

    async fn rpc(
        &self,
        method: &str,
        args: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let _ = args;
        match method {
            // ── 红线投影:扫描/清理的归属与回执纪律(任务书扫描类红线 ①②③)──
            // ① 扫描谁跑:**上游 GUI 自己跑**——百工托管的是进程与窗,不是它的功能;
            //    hanxi 服务面(service.go:99-570 全方法清单)没有一条扫描/清理 RPC,
            //    前端的「正在运行」横幅原文「磁盘扫描、清理与系统设置均在原版窗口内
            //    完成」(mangodisk.ts:121)。
            // ② 一键化清理:**hanxi 侧不存在**,自然不许百工侧凭空多出;清理动作的
            //    可见后果(删了什么文件)由上游窗口自己的回显承担,百工侧任何话术
            //    没有回读就**不许说"已清理"**——ProofClass 纪律的删除类延伸:
            //    对不存在的动作连"投递"都不声明。
            // ③ 代删:**forbidden**——百工引擎与装配根没有、也不许有模块侧删用户
            //    文件的通路(uninstall 只删托管版本目录,residue=DirOnly);
            //    离线验收判据一律用假夹具,绝不拿机主真实磁盘做扫描靶(红线)。
            "scan.cleanup.policy" => Ok(json!({
                "scan_owner": "upstream_gui_window_only",
                "baigong_proxy_scan": "forbidden",
                "baigong_proxy_delete": "forbidden",
                "declared_actions": [],
                "proof_discipline": "百工侧无扫描/清理动作声明=无回执可谈;任何\"已清理/扫描完成\"话术在百工侧禁止出现(无回读不自证成功,airsnip prober.go:22-27 同律)",
                "acceptance_boundary": "离线判据零真实磁盘扫描(与 rufus 不碰用户磁盘同一条红线)",
                "proof": "hanxi module.go:2; service.go:33; frontend/src/adapters/mangodisk.ts:121; bg-modules/tests/mangodisk_spec.rs 动作表闸",
            })),
            // ── 唤窗/就绪判据(Tauri 单实例家族形态)──
            // 冷启动:spawn → WaitForReady(**互斥体 ∧ 信号窗 PID 双在场**,无事件可等
            // 故自旋轮询,probe_windows.go:50-68)→ 主窗显示;上限 readyTimeout=20s
            // (service.go:29),超时话术点名 WebView2(service.go:416)。
            // running/external 唤窗:hanxi 权威通道 = 第二实例信使(messenger.go:8-12,
            // 生命周期刻意脱离进程治理:不 Wait、不进 Job、Start 后立即 Release);
            // **引擎现状差**:bg-process::activate 为 focus_for_pid 直唤,信使链未接线
            // (SecondInstance 在 guard.rs 零消费点,openidea 同缺口)⇒ 直唤只认
            // 可见窗,托盘隐藏态探不到窗即报未响应——诚实失败,冒充"已唤起"才是红线。
            "window.focus.policy" => Ok(json!({
                "mode": "messenger_preferred_pid_direct_fallback",
                "ready_contract": "OpenMutex(SYNCHRONIZE, app.mangodisk.desktop-sim) ∧ FindWindowW(类+名双条件)取信号窗 PID",
                "ready_timeout_s": 20,
                "external_attribution": "信号窗属主 PID == 自有 pid ⇒ running;否则 external(内核按 PID 区分是原生语义,prober.go 头注)",
                "engine_gap": "SecondInstance 信使未接线,托盘隐藏态直唤必报未响应(不谎报为成功)",
                "quit_external": "外部实例只唤不杀;Quit 对外部回指引「请在 MangoDisk 窗口内退出」(service.go:432-434)",
                "proof": "hanxi probe_windows.go:33-48、50-68; messenger.go:8-27; service.go:29、376-438",
            })),
            // ── 单实例探针三字面量(上游固定值,升级若变需同步——probe_windows.go:25
            //    原注)。互斥体是百工侧 spec.mutex 的同一真相源;信号窗类/名**不是**
            //    主窗口判据,window_class 留 None 的实证依据就在这三条命名分工里。──
            "instance.probe.contract" => Ok(json!({
                "mutex": spec::SPEC.process.mutex,
                "mutex_scope": "session(无 Global\\ 前缀,与 rufus 全局命名不同族)",
                "signal_window_class": "app.mangodisk.desktop-sic",
                "signal_window_name": "app.mangodisk.desktop-siw",
                "signal_window_role": "隐藏信号窗:仅 PID 归属与就绪第二因子,不作可唤主窗",
                "external_watch_interval_s": 5,
                "proof": "hanxi instance/probe_windows.go:14-16、24-27、33-48; service.go:30、73-95",
            })),
            // ── 交付完整性判据(表驱动冻结事实见 tests/mangodisk_spec.rs)──
            // hanxi 列表层是**硬闸**:draft 剔、tag 必须 ^v\\d+\\.\\d+\\.\\d+$、便携资产
            // 必须命中且 size>0、digest 必须过 sha256Re(剥 "sha256:" 前缀后)才入列
            // (remote.go:153-162);下载链再守一道无摘要拒装(manager.go:198-203)。
            // 百工引擎侧摘要缺失的现状档位是降级展示(rufus 同款待引擎定夺,2026-12-06
            // 实测本家**无缺口**:28/28 release 全资产带 digest)。
            // PE 身份三连 + 装机字节数对齐是模块侧领域校验(rufus 同款收方言)。
            "install.integrity" => Ok(json!({
                "asset": "MangoDisk-<X.Y.Z>-windows-portable.exe(便携单 EXE,无 zip;2026-12-06 实测 28 release 零 zip)",
                "installer_is_different_binary": "-windows.exe(安装版)/-windows-cli.exe(命令行版)与 portable 摘要、体积全不同(v2.1.2 实测三枚三哈希),挑错即装错",
                "digest_policy": "hanxi 列表层硬闸(无/坏 digest 不入列)+ 下载层再守;百工引擎现状=降级展示,rufus 同缺口一并待引擎定夺",
                "pe_identity": ["machine=IMAGE_FILE_MACHINE_AMD64(仅 x64)", "ProductName 全等 MangoDisk", "FileVersion 对版本(normalizeFileVersion 剥尾 .0 四段归一)"],
                "size_alignment": "装机字节数 == release 声明 size(manager.go:252-254);MaxBytes=声明大小对齐下载闸",
                "portable_floor_fact": "v1.0.3 及更早无便携资产(实测出局集 v1.0.0~v1.0.3),由资产闸自然出局,min_version 不冒充",
                "pe_magic_gate": true,
                "proof": "hanxi version/remote.go:153-162; manager.go:198-203、252-260、475-507; downloader.go:15-22(镜像 4 源)",
            })),
            // ── 提权档现状口径(能力位判据,任务书引擎事实 3)──
            // 本家与 rufus 的**镜像面**:hanxi mangodisk 零提权证据(grep 实测),
            // 所以 required=false——这不是"未接线所以留空",是"根本没有这条需求"。
            // 装配根 run_elevated/is_elevated 零消费点的现状对本家**不构成任何动作
            // 的降级理由**(判据是"这条动作的实现面在不在",不在提权轴上);
            // requires_elevation=false(安装期)与 ELEVATE 未置(运行期)是两条轴,
            // 本家两条轴同侧为空,不混登(spec.rs 通道注)。
            "elevate.contract" => Ok(json!({
                "required": false,
                "manifest": "无 requireAdministrator 证据(hanxi 全包与上游安装文档均无;区别于 rufus)",
                "wired": false,
                "user_path": "not_applicable",
                "forbidden_phrases": ["需要管理员权限", "已为你提权"],
                "proof": "hanxi internal/modules/mangodisk/ 全目录 grep -i 'elevat|admin|runas|UAC|提权|管理员' 零命中(2026-12-06 实测)",
            })),
            // 空闲退出:投影 spec 契约位。驻留托盘是用户设置的产品形态,百工侧没有
            // "闲"的判据可算(hanxi 无 shouldIdleQuit,grep 实测)⇒ Never,不巡检。
            "idle.policy" => Ok(json!({
                "idle_policy": spec::SPEC.idle_policy,
                "idle_quit": match spec::SPEC.idle_policy {
                    bg_artifact::spec::IdlePolicy::Never => "semantics_not_applicable",
                    bg_artifact::spec::IdlePolicy::After(_) => "threshold",
                },
                "requires_window_closed": spec::SPEC.idle_requires_window_closed,
                "reason": "无 shouldIdleQuit 巡检面;驻留托盘是用户设置,不是空闲态(service.go/instance 全文 grep 实测)",
                "proof": "hanxi instance/instance.go:27-30; service.go 全文",
            })),
            // 进程身份族:托管定名 MangoDisk-windows-portable.exe;官方资产形制族
            // MangoDisk-<ver>-windows-portable.exe(逐版改名);外部副本常见形制是
            // **安装版 MangoDisk.exe**(mangodisk.ts:116 横幅「安装版、portable 或其他
            // 版本」实证)与浏览器原名下载版。
            // **引擎现状差**两条(只如实注出,不改判据):
            // ① bg-process::guard 的 external_pids 按 spec.process.exe 单名枚举,
            //    安装版外部实例(MangoDisk.exe)探不到(hanxi 靠信号窗 PID 甄别不受此限)
            //    ⇒ terminate_external 的候选面比 hanxi 窄,接线归后续波;
            // ② SecondInstance 信使未接线(见 window.focus.policy)。
            "process.family" => Ok(json!({
                "managed_name": spec::SPEC.process.exe,
                "external_names": "MangoDisk.exe(安装版)/MangoDisk-<ver>-windows-portable.exe(浏览器原名版)",
                "attribution": "hanxi 侧归属权威=信号窗 PID(probe_windows.go:43-48),不靠进程名;百工侧现靠进程名单名",
                "engine_gap": "external_pids 单名匹配,安装版外部副本探不到;信使唤窗未接线",
                "proof": "hanxi instance/probe_windows.go:43-48; frontend/src/adapters/mangodisk.ts:116-117",
            })),
            other => Err(format!("unknown mangodisk dialect method: {other}").into()),
        }
    }
}

/// Spec 公开访问器(装配根/测试:`Tree::open` 需要 &'static Spec;同 rufus::spec())。
pub fn spec() -> &'static Spec {
    &spec::SPEC
}

/// Guard 工厂(装配根用):落位根 → 托管守卫(唤窗/探活/Job 兜底走引擎通用面;
/// 互斥体权威探测的"句柄在场"因子由 bg-process 从 spec.process.mutex 推导,
/// 见 spec.rs ready_probe 注)。
pub fn make_guard(key: String, install_dir: std::path::PathBuf) -> Guard {
    Guard::new(key, install_dir, spec::SPEC.process.clone())
}

pub mod spec;

crate::register_module!(spec::ENTRY, Mangodisk);
