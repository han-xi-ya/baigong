//! rufus —— 方言层:裸 EXE 托管的三条 spec 装不下的判据投影,零引擎改动。
//!
//! 通用面(版本列表/下载校验/落位账本/启停/唤窗)全部复用 bg-artifact +
//! bg-process 引擎;本方言只做**判据表的对外投影**——每个 rpc 方法返回的都是
//! spec 字段或 hanxi `文件:行` 实证的事实,不新造行为、不自带常数(单源纪律:
//! 方言再抄一份数字就是第二来源,`Spec::default` 头注同款告戒)。
//!
//! 三条本家特有的不可妥协语义(逐条出处注在对应方法里):
//! 1. **第二实例弹错,不是静默让位** —— 唤窗/启动链严禁"再拉一个试试":抢锁失败
//!    弹的是 MB_SYSTEMMODAL 系统模态错误框(instance/instance.go:148-153、
//!    prober.go:22-25),把错误框当"唤窗成功"上屏即谎报(任务书钉死项);
//! 2. **受控 ini 播种是幂等且单向的** —— rufus.ini 只在**托管目录**、只在
//!    **不存在时**写种子(instance/config.go:28-49),已存在绝不改写;
//!    外部实例的配置从不触碰(同处 :34);
//! 3. **提权是运行期事实、百工装配根现状无消费点** —— exe 清单强制管理员
//!    (close_windows.go:52-58 的 740 直拒不代弹 UAC),但 `bg_win32::elevate`
//!    原语在 bg-app 零调用点(2026-12-06 复核:run_elevated/is_elevated 产品侧
//!    grep 零命中)⇒ 本方言话术只给"以管理员身份重启百工"的**指引**,
//!    任何"百工已替你提权/将替你提权"的表述都不许出现在声明面。

use async_trait::async_trait;
use bg_artifact::spec::Spec;
use bg_process::Guard;
use serde_json::{json, Value};

use crate::trait_::{Module, ModuleKind};

#[derive(Default)]
pub struct Rufus {
    // Guard 由装配根持有;方言只给判据表(airsnip/flclash 同形态)
    _priv: (),
}

#[async_trait]
impl Module for Rufus {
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
            // 唤窗判据:external/running 一律 EnumWindows 按 PID 直唤
            // (service.go:399-411;引擎等价面 bg-process::Guard::activate →
            // bg_win32::window::focus_for_pid,guard.rs:731-745「类名缺失也唤得动」,
            // 与 spec 的 window_class=None 自洽)。
            // messenger=forbidden 的根因:**第二实例弹系统模态"已在运行"错误框
            // 而非静默让位**(instance.go:150 rufus.c 实证)——二次拉起既唤不了窗,
            // 还多炸一个要用户手点的对话框;冷启动竞速同理:StateStarting 期间
            // 再拉会撞上游单实例锁(service.go:396-397 原注),分档只回「启动中」。
            "window.focus.policy" => Ok(json!({
                "mode": "pid_direct",
                "via": "EnumWindows(按PID, 可见+标题非空) -> IsIconic?SW_RESTORE -> 置前",
                "messenger": "forbidden",
                "second_instance_behavior": "抢锁失败弹 MB_SYSTEMMODAL 错误框后退出(不是静默让位,不是唤窗)",
                "starting_guard": "StateStarting 窗口内禁止二次拉起(撞上游单实例锁;上游会弹错误框退出)",
                "external": "外部实例只唤窗不强杀;Quit 对外部实例回指引不越权(hanxi service.go:439-443)",
                "proof": "hanxi instance/instance.go:146-166; service.go:381-420; close_windows.go:36-40",
            })),
            // 受控 ini(MODULES.md:60 能力面原文「受控 ini」)三条硬判据:
            // 文件在场=便携激活+零注册表污染;UpdateCheckInterval=-1 永久关上游
            // 内置更新检查(托管版本管理接管,双更渠道必打架);已存在绝不改写。
            // 种子内容逐字取 instance/config.go:17-26 iniSeed。
            "portable.ini.policy" => Ok(json!({
                "file": "rufus.ini",
                "seed_key": "UpdateCheckInterval = -1",
                "seed_content": ";; Hanxi managed-mode seed for Rufus.\n;; 1. The presence of this file enables portable mode: all settings stay\n;;    in this directory instead of the registry.\n;; 2. UpdateCheckInterval = -1 permanently disables the built-in update\n;;    check (see src/net.c); version management is taken over by Hanxi.\n;; Feel free to edit or remove this file; Hanxi never rewrites it once present.\nUpdateCheckInterval = -1\n",
                "write_when": "only_if_absent",
                "rewrite_if_exists": false,
                "scope": "managed_version_dirs_only",
                "proof": "hanxi instance/config.go:8-49(src/rufus.c、src/net.c 实证); version/manager.go:270-272(安装落位播种)",
            })),
            // 提权档的现状口径(能力位判据,任务书钉死项):
            // ELEVATE 声明的是**上游运行期事实**(740 直拒不代弹 UAC);
            // 百工侧 `bg_win32::elevate` 原语已实装但装配根零消费点
            // (2026-12-06 复核),所以:
            // - wired=false:百工今天不会替任何人提权,也没有 elevate 类动作;
            // - user_path:"guide_only":失败话术=指引用户以管理员重启百工,
            //   逐字同 hanxi elevateHint(service.go:422 超时话术、
            //   close_windows.go:58 740 话术),**不是**"百工已重启为管理员";
            // - install_channel.requires_elevation=false 说的是安装期不碰 UAC
            //   (两条轴的分离判据在 spec.rs 通道注)。
            "elevate.contract" => Ok(json!({
                "manifest": "requireAdministrator",
                "unprivileged_spawn_error": "ERROR_ELEVATION_REQUIRED(740), 系统不代弹 UAC",
                "wired": false,
                "user_path": "guide_only",
                "guidance": "Rufus 要求管理员权限运行(上游 manifest 强制):请以管理员身份重新启动百工后重试",
                "forbidden_phrases": ["已为你提权", "百工将自动重启为管理员"],
                "proof": "hanxi close_windows.go:52-58; prober.go:30-32; service.go:422; bg-app 侧消费点 grep 零命中(2026-12-06)",
            })),
            // 空闲退出:投影 spec 契约位。本家与常驻型的"不退闲"理由不同——
            // 不是"别误杀在线状态",是"用完即关窗、无驻留形态,空闲语义不成立"
            // (service.go:39-40)。Never 档不进巡检循环(消费点归后续 ServiceGuard 波)。
            "idle.policy" => Ok(json!({
                "idle_policy": spec::SPEC.idle_policy,
                "idle_quit": match spec::SPEC.idle_policy {
                    bg_artifact::spec::IdlePolicy::Never => "semantics_not_applicable",
                    bg_artifact::spec::IdlePolicy::After(_) => "threshold",
                },
                "requires_window_closed": spec::SPEC.idle_requires_window_closed,
                "reason": "对话框应用进程与窗同生共死,无驻留则无'空闲'(service.go:39-40)",
                "proof": "hanxi service.go:39-40; instance.go:240-247(IsMainWindowOpen 仅边缘提示)",
            })),
            // 交付完整性判据(表驱动冻结事实见 tests/rufus_spec.rs):
            // 官方 digest + 字节数双核收口引擎 fetch(bg-artifact/fetch.rs),
            // MZ 魔数是模块侧最低断言(装的是裸 exe,无 zip 中央目录可自检);
            // **已知差异**:hanxi 在列表层剔除无 digest 的 release
            // (remote.go:192-196),百工引擎现状是降级展示(先例 flclash
            // digest_missing_downgrades_not_drops),差额留引擎侧定夺,不在 spec
            // 拿 min_version 冒充——理由见 spec.rs min_version 注。
            // installer/p.exe 同哈希 = 两形态同一二进制(v4.8~v4.16 连续 9 版实测)。
            "install.integrity" => Ok(json!({
                "asset": "rufus-<X.Y>p.exe(便携单 EXE,无 zip)",
                "installer_asset_alias": "rufus-<X.Y>.exe 与 p.exe 字节级同哈希(2026-12-06 实测 v4.8~v4.16)",
                "digest_policy_engine": "release_digest_grade 降级展示(待引擎定夺是否补列表层硬闸)",
                "pe_magic_gate": true,
                "arch_reject": ["_x86", "_arm64", "arm(≤v4.6 旧形)"],
                "sig_excluded": "rufus-*.exe.sig(GPG 签名,不消费)",
                "proof": "hanxi version/remote.go:117-138、192-196; manager.go:210-213; downloader.go:44-52",
            })),
            // 进程身份族:托管定名 rufus.exe ∪ 官方资产族 rufus-*.exe
            // (外部实例常以浏览器下载原名运行,probe_windows.go:41-46)。
            // **引擎现状差**一条:bg-process::guard 的 external_pids 按
            // spec.process.exe 单名枚举,族匹配未接 ⇒ 外部原名版可能探不到
            // (列入汇报;不改判据,只如实注出)。rufus.com(上游"cmdline hogger"
            // 落盘名)不在 .exe 族,天然排除(probe_windows.go:85-92)。
            "process.family" => Ok(json!({
                "managed_name": "rufus.exe",
                "external_names": "rufus-*.exe(官方资产形制族,含 rufus-<X.Y>p.exe)",
                "excluded": ["rufus.com(上游 cmdline hogger,非 .exe 族)"],
                "engine_gap": "external_pids 现按单名匹配,族匹配待 bg-process 侧接线",
                "proof": "hanxi instance/probe_windows.go:41-46、83-93",
            })),
            other => Err(format!("unknown rufus dialect method: {other}").into()),
        }
    }
}

/// Spec 公开访问器(装配根/测试:`Tree::open` 需要 &'static Spec;同 flclash::spec())。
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

crate::register_module!(spec::ENTRY, Rufus);
