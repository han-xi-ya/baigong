//! 单个受管实例的守卫:起、探、唤、停。
//! 外部实例分档(hanxi external 概念)保留:检测到用户自己开的进程 → 只唤不杀。
//! 停止链两档优雅通道(类名通道 / 按自有 PID 全窗投 WM_CLOSE),宽限耗尽才 JobObject
//! 强杀兜底 —— 档位与出处见 [`GRACEFUL_QUIT_MS`]、[`Guard::stop`]。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bg_artifact::spec::{Messenger, ProcessRule, QuitSignal};
use bg_win32::{Job, SpawnOptions};

use crate::status::{InstanceState, Lifecycle};
use crate::Result;

/// 消息窗在场等待(冷启动 spawn≠窗已注册;hanxi windowReadyWait=3s 同值)。
const MSG_WINDOW_READY_MS: u32 = 3000;
/// 优雅退出宽限默认值:**2s**。出处 hanxi flclash
/// `internal/modules/flclash/instance/instance.go:26-29`(`closeGracePeriod = 2 * time.Second`,
/// 原注:"覆盖驻留托盘设置场(WM_CLOSE 只藏窗不退进程)");同档的有 airsnip/bcu/
/// ccswitch/dbx/guoheview/heukms/litemonitor/mangodisk/openidea/rammap/rufus/
/// translucenttb(各包 instance/instance.go)。改造前本仓写死 3s 且无出处,现收口到家族基准。
pub const GRACEFUL_QUIT_MS: u64 = 2000;
/// 常驻/重收敛型宽限:**8s**。出处 hanxi paseo
/// `internal/modules/paseo/instance/instance.go:30`(daemon + PTY 会话收敛比单纯关窗重,
/// 事实登记见本仓 `docs/refactor/spec-draft-c.md:32`)。同族中间档参考:
/// snipaste 2.5s(hanxi `internal/modules/snipaste/instance/instance.go:52`,
/// **任务书曾把它记成 8s 档,实证是 2.5s**)、termora/windterm 5s、
/// bili23/quicklook/recordly/papertodo 3s、piik 6s。
/// 档位谱已收进 spec 数值位 `ProcessRule::grace_ms`(hanxi 把 grace 写死在 55 个方言包,
/// 百工一个数值位承接):[`Guard::new`] 直接吃它,`None` 即落本默认档;
/// 本常量存在的意义是让 8s 档在各方言/spec 里**具名可引**,免得裸字面量散落各处
/// 又把 snipaste 那类 2.5s 场写成 8s。[`Guard::with_grace_ms`] 留给测试与临时覆盖。
pub const GRACEFUL_QUIT_RESIDENT_MS: u64 = 8000;
/// grace 轮询步长(改造前后同值)。
const GRACE_POLL_MS: u64 = 100;
/// 探活缓存节流:同一 Guard 3s 内的 probe 复用上次结果(UI 16ms 泵高频调)。
const PROBE_TTL_MS: u64 = 3000;
/// external 态指引文案。出处 hanxi:内核 `Stop` 见外部实例即校正状态并返回
/// `ErrExternal`,**不强杀**(`packages/go/supervisor/engine.go:251-256`);模块层
/// `Quit` 把它映射成"无操作成功",指引话术由 service 层给出
/// (`internal/modules/flclash/instance/instance.go:163-179`)。
pub const EXTERNAL_GUIDANCE: &str = "检测到你自己启动的实例(非百工托管):百工不代关窗、不代结束进程;请在该程序自己的界面里退出,或先让它退出后由百工接管。";

/// grace 窗口的单 tick 决策(纯函数:超时路径靠假数据钉住,不在测试里真 sleep)。
#[derive(Debug, PartialEq, Eq)]
enum QuitStep {
    /// 进程已在宽限内自然退干净:优雅成,强杀不必
    Exited,
    /// 宽限耗尽仍未退:放行 JobObject 强杀兜底
    Timeout,
    /// 继续等
    Waiting,
}

/// 决策核 = hanxi `waitClosed(done, grace)`(supervisor/engine.go:288-293)。
/// `grace_ms == 0` 即 hanxi 的 `Stop(0)` 立即强杀档(instance.go:174-179:
/// "不投 WM_CLOSE、不耗宽限"),存活则直接 Timeout。
fn quit_step(alive: bool, waited_ms: u64, grace_ms: u64) -> QuitStep {
    if !alive {
        QuitStep::Exited
    } else if waited_ms >= grace_ms {
        QuitStep::Timeout
    } else {
        QuitStep::Waiting
    }
}

/// 一个进程守卫(每托管模块一个;frpc 多实例则按项目分)。
pub struct Guard {
    pub key: String,
    pub exe: PathBuf,
    pub rule: ProcessRule,
    state: InstanceState,
    /// 自有实例的作业圈(S4:drop=kill-on-close 全树终结)
    job: Option<Job>,
    own_pid: Option<u32>,
    /// 自有实例的启动时刻(§2.1 `uptime_secs` 数据源之一;口径见 [`Guard::launched_at`])。
    launched_at: Option<SystemTime>,
    /// WM_CLOSE 后的宽限窗口(档位见 [`GRACEFUL_QUIT_MS`] / [`Guard::with_grace_ms`])
    grace_ms: u64,
}

impl Guard {
    /// 从落位版本根 + 规则构造(不产生任何系统副作用)。
    pub fn new(key: String, install_dir: PathBuf, rule: ProcessRule) -> Self {
        let exe = install_dir.join(&rule.exe);
        // spec 数值位优先:`ProcessRule::grace_ms` 有值即吃它,None 落家族基准档
        let grace_ms = rule.grace_ms.unwrap_or(GRACEFUL_QUIT_MS);
        Self {
            key,
            exe,
            rule,
            state: InstanceState::default(),
            job: None,
            own_pid: None,
            launched_at: None,
            grace_ms,
        }
    }

    /// 覆盖优雅宽限档位(常规取值应写进 spec 的 `ProcessRule::grace_ms`,由
    /// [`Guard::new`] 自动采纳;本口留给方言层的临时决定与测试):默认
    /// [`GRACEFUL_QUIT_MS`] 2s、daemon/PTY 常驻型 [`GRACEFUL_QUIT_RESIDENT_MS`] 8s、
    /// 0 = 只强杀(等价 hanxi `Stop(0)` 的应用退出通道 instance.go:174-179)。
    pub fn with_grace_ms(mut self, grace_ms: u64) -> Self {
        self.grace_ms = grace_ms;
        self
    }

    /// 当前宽限档位(ms)。
    pub fn grace_ms(&self) -> u64 {
        self.grace_ms
    }

    pub fn state(&self) -> &InstanceState {
        &self.state
    }

    pub fn pid(&self) -> Option<u32> {
        self.own_pid
    }

    /// 自有实例的启动时刻(§2.1 `uptime_secs` 数据源之一,**hanxi 未实现,百工新增**:
    /// hanxi 只在杀进程指纹校验里读 GetProcessTimes,`cmd/hanxi/main.go:145-152`)。
    /// 只在 `own_pid` 在位时给出:未起/已停/外部实例一律 None,上一次实例的时刻
    /// 不许串到下一个 pid 上。外部实例的运行时长走 `bg_win32::process::start_time(pid)`
    /// (择路在 bg-app `host_view::uptime_secs`:**pid 侧优先**,这条只兜底)。
    pub fn launched_at(&self) -> Option<SystemTime> {
        self.own_pid.and(self.launched_at)
    }

    /// 启动:CREATE_SUSPENDED → assign Job → resume(无逃逸窗口,S4 流程)。
    /// 已在跑则幂等返回现 pid。
    pub async fn start(&mut self) -> Result<u32> {
        if let Some(pid) = self.own_pid.filter(|p| bg_win32::process::is_alive(*p)) {
            return Ok(pid);
        }
        // 先探外部实例:用户自己开的 → 不重复起,分档 External
        if let Some(pid) = self.find_external() {
            self.set(Lifecycle::External, Some(pid));
            return Ok(pid);
        }

        let job = Job::create_kill_on_close()?;
        let opts = SpawnOptions {
            working_dir: self.exe.parent().map(PathBuf::from),
            args: self.rule.args.clone(),
            suspend_for_job: true,
            new_group: false,
        };
        let spawned = bg_win32::process::spawn(&self.exe, &opts)
            .map_err(|e| map_spawn_error(&self.rule, e))?;
        job.assign(spawned.process.raw())?;
        bg_win32::process::resume(&spawned.thread)?;

        let pid = spawned.pid;
        self.job = Some(job);
        self.own_pid = Some(pid);
        // 启动时刻(§2.1 uptime 的自有实例通道):优先系统口径 GetProcessTimes,与外部
        // 实例走同一判据(hanxi `internal/platform/windows/process.go:68-77`);取不到
        // 记 spawn 返回的这一刻 —— 进程不可能早于我们拉起它的一刻存在,是真实值的上界,
        // 而运行时长按分钟粒度呈现(bg-app pump::human_uptime),差值不可见,不算造账。
        self.launched_at = Some(bg_win32::process::start_time(pid).unwrap_or_else(|e| {
            tracing::debug!(pid, %e, "启动时刻取不到:按 spawn 返回时刻记录");
            SystemTime::now()
        }));
        self.set(Lifecycle::Running, Some(pid));
        Ok(pid)
    }

    /// 停止:自有实例先优雅,宽限内不退才 JobObject 强杀兜底;外部实例一律不投
    /// 退出消息、不关作业句柄(只摘分档)。
    ///
    /// 优雅通道先按 spec 的 `ProcessRule::quit_signal` 定档(`Immediate` 直落强杀、
    /// `StdinLine` 管道面未接线故如实强杀、`WindowClose` = 家族基准档),
    /// **WM_CLOSE 的两条投递口都只投自有 pid**:
    /// - 类名已知(airsnip/snipaste 系隐藏消息窗):等窗在场投 WM_CLOSE;
    /// - 类名缺失(Flutter/Tauri/Electron 的类名不可预测 —— hanxi
    ///   `flclash/instance/close_windows.go:21-22`、`docs/refactor/spec-draft-c.md:28`
    ///   对 Electron 通用类 `Chrome_WidgetWin_1` 的同一结论):
    ///   按 PID 全窗投 WM_CLOSE(`bg_win32::window::graceful_close_by_pid`,逐字对齐
    ///   hanxi `postCloseByPID` 的 `wpid == pid` 归属判断)。
    ///   **改造前**:此分支没有通道可走 → 跳过宽限直接 `kill_tree`(硬杀);
    ///   flclash/openidea/frpc 这类 `window_class: None` 的模块因此从未优雅退出过。
    ///   宽限时长取 `ProcessRule::grace_ms`(未声明即 [`GRACEFUL_QUIT_MS`])。
    pub async fn stop(&mut self) -> Result<()> {
        let Some(pid) = self.own_pid else {
            // 非自有实例(External 分档):绝不投 WM_CLOSE、绝不 kill_tree ——
            // 外部实例不是百工的孩子,强杀只走自己 Job 里的 pid(hanxi
            // supervisor/engine.go:251-256 见外部即 ErrExternal 不强杀;
            // instance.go:163-179 Quit 映射为"无操作成功"+ service 层指引)。
            // 分档如实保留:机主的进程还在跑,谎报 Stopped 会误导 UI 与后续接管。
            if self.state.lifecycle == Lifecycle::External {
                tracing::info!(
                    key = %self.key,
                    external = ?self.state.pid,
                    guidance = EXTERNAL_GUIDANCE,
                    "外部实例不在管辖范围:不投 WM_CLOSE、不强杀"
                );
                return Ok(());
            }
            self.set(Lifecycle::Stopped, None);
            return Ok(());
        };
        // 优雅通道由 spec 的 `ProcessRule::quit_signal` 定档(声明侧 bg-artifact::spec,
        // 本处是唯一消费点),兜底恒为 JobObject 整树强杀(不在QuitSignal枚举里,
        // 与 hanxi 内核同形制:grace 耗尽即 killSequence,engine.go:294)。
        // 是否消耗宽限的判据 = hanxi"钩子成功投递才等 grace,否则立即强制"
        // (supervisor/engine.go:286-293)。
        let wait_grace = match self.rule.quit_signal {
            // 无优雅通道:不投信令、不耗宽限,直接整树终止(spec 明令"只该用于
            // 根本没有窗可投也没有 stdin 通道的模块",填错也不会等出个假优雅)
            QuitSignal::Immediate => false,
            // stdin 一行触发上游优雅停:执行面要匿名管道 + bInheritHandle 句柄,
            // bg-win32::process 的 SpawnOptions 尚无该面(TASKS-PIIK.md §2 #3)。
            // **不假装优雅**:如实 warn 后落强杀兜底,与 hanxi piik
            // `instance/instance.go:433-449`「写失败不致命:落入强制终止兜底」同判据
            // —— 差别只在百工这边通道根本没接。
            QuitSignal::StdinLine => {
                tracing::warn!(
                    pid,
                    "stdin 优雅停通道未接线(bg-win32 无管道面,TASKS-PIIK §2 #3):本轮直接 JobObject 强杀"
                );
                false
            }
            // 家族基准档(WM_CLOSE)。两条投递口都只投自有 pid:
            QuitSignal::WindowClose => match self.msg_window_class() {
                // ① 类名已知(airsnip/snipaste 系隐藏消息窗):等窗在场再投。
                //    投没投成都等宽限 = 改造前既有口径,原样保留不动。
                Some(class) => {
                    bg_win32::window::graceful_close_by_class(class, pid, MSG_WINDOW_READY_MS);
                    true
                }
                // ② 类名缺失(Flutter/Tauri/Electron 的类名不可预测 —— hanxi
                //    `flclash/instance/close_windows.go:21-22`、
                //    `docs/refactor/spec-draft-c.md:28` 对 Electron 通用类
                //    `Chrome_WidgetWin_1` 的同一结论):按自有 PID 全窗投 WM_CLOSE,
                //    逐字对齐 hanxi `postCloseByPID` 的 `wpid == pid` 归属判断。
                //    **改造前**此分支没有通道可走 → 跳过宽限直接 kill_tree,
                //    flclash/openidea/frpc 这类 `window_class: None` 的模块因此
                //    从未优雅退出过。本档按投递结果把关:无窗可投不白等
                //    —— 否则 frpc 这类无 GUI 常驻进程的停止链要凭空多扛一档 grace。
                None => bg_win32::window::graceful_close_by_pid(pid) > 0,
            },
        };
        if wait_grace {
            let started = std::time::Instant::now();
            loop {
                let waited = started.elapsed().as_millis() as u64;
                match quit_step(bg_win32::process::is_alive(pid), waited, self.grace_ms) {
                    QuitStep::Exited => break,
                    QuitStep::Timeout => {
                        tracing::warn!(
                            pid,
                            grace_ms = self.grace_ms,
                            "WM_CLOSE 宽限内未退出:JobObject 强杀兜底"
                        );
                        break;
                    }
                    QuitStep::Waiting => {
                        tokio::time::sleep(std::time::Duration::from_millis(GRACE_POLL_MS)).await
                    }
                }
            }
        }
        self.kill_tree()?; // 未退成 → drop(Job) 全树兜底
        self.own_pid = None;
        self.set(Lifecycle::Stopped, None);
        Ok(())
    }

    /// 探活:pid 存活 + 进程名快照分档(External = 圈外同名进程在场)。
    /// 3s TTL 节流(UI 高频泵)。
    pub async fn probe(&mut self) -> Result<InstanceState> {
        if self.state.checked_at_ms != 0
            && now_ms().saturating_sub(self.state.checked_at_ms) < PROBE_TTL_MS
        {
            return Ok(self.state.clone());
        }
        let own_alive = self
            .own_pid
            .map(bg_win32::process::is_alive)
            .unwrap_or(false);
        if own_alive {
            self.set(Lifecycle::Running, self.own_pid);
        } else if self.own_pid.is_some() {
            // 圈主没了:收作业句柄对,再看外部
            self.job = None;
            self.own_pid = None;
            match self.find_external() {
                Some(pid) => self.set(Lifecycle::External, Some(pid)),
                None => self.set(Lifecycle::Stopped, None),
            }
        } else {
            match self.find_external() {
                Some(pid) => self.set(Lifecycle::External, Some(pid)),
                // 从未装(无 exe)= Absent;装了没跑 = Stopped
                None if !self.exe.exists() => self.set(Lifecycle::Absent, None),
                None => self.set(Lifecycle::Stopped, None),
            }
        }
        Ok(self.state.clone())
    }

    /// 唤窗:按 pid 直唤通道 [`bg_win32::window::focus_for_pid`](可见+标题非空含最小化
    /// → IsIconic 才 SW_RESTORE → AttachThreadInput 借权置前,失败 SwitchToThisWindow
    /// 兜底;hanxi winfocus_windows.go:79-120 + foreground.go:29-53)。类名缺失也唤得动
    /// —— Flutter/Tauri/Electron 全靠这条(hanxi flclash instance.go:99-113;
    /// 外部实例同样只唤不杀)。
    /// 候选序:自有实例优先,再逐个试圈外同名进程(hanxi 用 pid 集一把唤
    /// `FocusTopWindowForPIDs`,本仓原语单 pid → 逐个试首个命中即停:同名 Electron/
    /// Chromium 应用多进程,快照首个可能是无窗的渲染进程,只认第一个会唤不动)。
    /// overlay 类语义(airsnip"再截一张"不是"唤起")由方言层映射到 send_command。
    pub async fn activate(&mut self) -> Result<bool> {
        let own = self.own_pid.filter(|p| bg_win32::process::is_alive(*p));
        Ok(own
            .into_iter()
            .chain(self.external_pids())
            .any(bg_win32::window::focus_for_pid))
    }

    /// 向消息窗投上游菜单命令(airsnip 40001/40002/40003;送达判据在方言层复探)。
    pub fn send_command(&self, id: u32) -> bool {
        match self.msg_window_class() {
            Some(class) => {
                let pid = self.own_pid.or(self.find_external()).unwrap_or(0);
                bg_win32::window::post_command(class, pid, id, MSG_WINDOW_READY_MS)
            }
            None => false,
        }
    }

    /// 退出编排:关作业句柄 = kill-on-close 全树终结(S4 判据:孤儿=0)。幂等。
    /// **不变式(外部实例纪律的结构性保证)**:强杀只可能命中本 `Job` 里的进程,而
    /// `job` 仅在 `start()` 成功 spawn 后才存在 —— 外部实例从未进本 Job,因此无从被
    /// 本通道触及(hanxi 同形制:external 态 Stop 直接 ErrExternal,engine.go:251-256)。
    pub fn kill_tree(&mut self) -> Result<()> {
        self.job = None; // drop(Job) → CloseHandle → 树灭
        if let Some(pid) = self.own_pid.take() {
            if bg_win32::process::is_alive(pid) {
                tracing::warn!(pid, "job 已关而进程仍活:不应发生");
            }
        }
        Ok(())
    }

    /// 外部实例探测(非自有 pid):进程名快照;WinCommand 信使再加一条
    /// 消息窗属主通道 —— 全局单实例交接下,在场实例可能异名(改名导入/别路径)。
    fn find_external(&self) -> Option<u32> {
        self.external_pids().into_iter().next()
    }

    /// 圈外同名进程 pid 全集(探测面按名快照 = hanxi flclash
    /// `instance/probe_windows.go:22-24` FindPIDs 的 CreateToolhelp32Snapshot;
    /// 对外部实例的口径见 [`Guard::stop`] 与 [`EXTERNAL_GUIDANCE`]:只感知、只唤,
    /// **绝不拿这份名单去强杀** —— 同名不等于自家孩子 #148)。
    /// **2026-12-04 修正对这里的影响**:`pids_by_name` 现已逐个复核存活,只吐在场进程
    /// (bg-win32/src/process.rs 的 `Liveness`)。修正前它会把**刚被我们停掉的自有 pid 的
    /// 快照残影**列进来,而 `mine` 在 [`Guard::probe`] 里已被清成 0(probe 先 `own_pid = None`
    /// 再 `find_external`),`*p != mine` 的自筛因此失效 → 自有实例刚退出
    /// 那一拍会分档成 **External(带一个已死的 pid)**,连带假状态外溢:
    /// - [`Guard::start`] 的"先探外部"分支会**直接接管那个死 pid 并跳过 spawn**:
    ///   用户点启动 → 返回成功、状态 External、场上什么都没跑;
    /// - UI 徽标吃 external(bg-app `pump::apply_overview`:external/unconfirmed 走琥珀档,
    ///   且 running|external|starting 一律算"在跑")→ 报"检测到你自己启动的实例";
    /// - 卸载卫兵把 External 当实例在场(bg-app `bootstrap::hosted_uninstall` 的前置探测)→ 回
    ///   "检测到运行中的外部实例，请先手动停止后再卸载",而场上根本没有进程可停;
    /// - `EXTERNAL_GUIDANCE` 指引用户去退一个已经不存在的程序;
    /// - [`Guard::activate`] 会把唤窗逐个试到那个死 pid 上(白跑一趟 `focus_for_pid`)。
    ///   现在这些都只在"真有圈外同名进程在场"时才成立。外部实例**真在场**的探测不受影响:
    ///   判不了的进程(无权限打不开查询句柄)按保守档留在名单里,不会漏报。
    fn external_pids(&self) -> Vec<u32> {
        let mine = self.own_pid.unwrap_or(0);
        let mut out = match self.exe.file_name() {
            Some(file_name) => {
                let name = file_name.to_string_lossy().to_lowercase();
                bg_win32::process::pids_by_name(&name)
                    .into_iter()
                    .filter(|p| *p != mine)
                    .collect::<Vec<u32>>()
            }
            None => Vec::new(),
        };
        if matches!(self.rule.messenger, Some(Messenger::WinCommand)) {
            if let Some(class) = &self.rule.window_class {
                for &hwnd in &bg_win32::window::windows_by_class(class, None) {
                    let pid = bg_win32::window::window_pid(hwnd);
                    if pid != 0 && pid != mine && !out.contains(&pid) {
                        out.push(pid);
                    }
                }
            }
        }
        out
    }

    /// 消息窗类名(airsnip: airsnip.hidden);无则不走命令通道。
    fn msg_window_class(&self) -> Option<&str> {
        self.rule.window_class.as_deref()
    }

    fn set(&mut self, lc: Lifecycle, pid: Option<u32>) {
        self.state = InstanceState {
            lifecycle: lc,
            pid,
            checked_at_ms: now_ms(),
            hwnd: None,
        };
    }
}

/// 740(ERROR_ELEVATION_REQUIRED)特判:requireAdministrator 清单项被未提权父
/// 拉起的直译不友好,换成指引话术(hanxi elevateHint 语义)。
fn map_spawn_error(rule: &ProcessRule, e: bg_win32::Error) -> crate::Error {
    if let bg_win32::Error::Win32 {
        api: "CreateProcessW",
        code,
    } = &e
    {
        if *code == 740 {
            return crate::Error::Refused(format!(
                "{} 需要管理员权限(清单 requireAdministrator),百工未提权 —— 请以管理员运行百工,或手动完成 UAC",
                rule.exe
            ));
        }
    }
    crate::Error::Win32(e)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 必不存在的 pid:Windows 进程 ID 恒为 4 的倍数,这个奇数永不落地
    /// —— 停链用例拿它当"自有实例",任何投递/探活面都只会得到空集,零真进程被碰。
    const NO_SUCH_PID: u32 = 999_999_999;

    /// 无副作用规则:exe 指向不存在的名字,任何路径都不会碰到真进程。
    /// 其余字段(含 `grace_ms`/`quit_signal`/`env`/`spawn_flags` 等 spec 位)一律取
    /// `ProcessRule::default()` —— 语义即"未声明":grace_ms None 吃引擎默认档、
    /// quit_signal 落 WindowClose、env/spawn_flags 空,与本文件的停链判据一致。
    fn rule_named(exe: &str, window_class: Option<&str>) -> ProcessRule {
        ProcessRule {
            exe: exe.into(),
            window_class: window_class.map(str::to_string),
            ..Default::default()
        }
    }

    fn rule(window_class: Option<&str>) -> ProcessRule {
        rule_named("baigong-__no_such_exe__.exe", window_class)
    }

    fn guard(window_class: Option<&str>) -> Guard {
        Guard::new("t".into(), PathBuf::from("."), rule(window_class))
    }

    /// grace 决策:宽限内退出即收,不放行强杀。
    #[test]
    fn quit_step_exited_wins_before_grace() {
        assert_eq!(quit_step(false, 0, 2000), QuitStep::Exited);
        assert_eq!(quit_step(false, 1999, 2000), QuitStep::Exited);
        // 已退的进程即使宽限耗尽也判 Exited(不误报"强杀兜底")
        assert_eq!(quit_step(false, 2000, 2000), QuitStep::Exited);
    }

    /// grace 决策:超时路径用假时钟钉住(零真 sleep)—— 仍活着的进程在宽限耗尽那
    /// 一 tick 必须放行 JobObject 兜底,否则停止链会无限等(驻托盘只藏窗的现场)。
    #[test]
    fn quit_step_timeout_releases_hard_kill() {
        assert_eq!(quit_step(true, 0, 2000), QuitStep::Waiting);
        assert_eq!(quit_step(true, 1999, 2000), QuitStep::Waiting);
        assert_eq!(quit_step(true, 2000, 2000), QuitStep::Timeout);
        assert_eq!(quit_step(true, 8000, 2000), QuitStep::Timeout);
        // grace=0 = hanxi Stop(0) 立即强杀档(instance.go:174-179)
        assert_eq!(quit_step(true, 0, 0), QuitStep::Timeout);
        assert_eq!(quit_step(false, 0, 0), QuitStep::Exited);
        // 常驻档 8s(spec-draft-c.md:32)在 2s 处仍等
        assert_eq!(
            quit_step(true, 2000, GRACEFUL_QUIT_RESIDENT_MS),
            QuitStep::Waiting
        );
    }

    /// 外部实例纪律:分档 External 且 own_pid=None 时 stop 必须**什么都不做** ——
    /// 不投 WM_CLOSE、不关作业句柄、不谎报 Stopped(机主进程仍在跑)。
    /// pid 取 4(System Idle,本用例只读它、绝不碰它)。
    #[tokio::test]
    async fn stop_in_external_state_does_nothing() {
        let mut g = guard(Some("airsnip.hidden"));
        g.state = InstanceState {
            lifecycle: Lifecycle::External,
            pid: Some(4),
            checked_at_ms: now_ms(),
            hwnd: None,
        };
        g.stop().await.unwrap();
        assert_eq!(
            g.state().lifecycle,
            Lifecycle::External,
            "外部分档被抹成 Stopped"
        );
        assert_eq!(g.state().pid, Some(4), "外部 pid 账目被清");
        assert!(
            g.job.is_none() && g.own_pid.is_none(),
            "本不该有任何可强杀对象"
        );
    }

    /// 无类名通道的新行为:own_pid 是个必不存在的奇数 pid(Windows pid 恒为 4 的倍数)
    /// → 枚举按 `wpid == pid` 收敛,零窗可投 → **不消耗宽限**,立即收口。
    /// 这条同时钉住"绝不按名广播":宽限档故意设得极长,若投递面漏了归属判断把
    /// 别家窗也算进来,本用例只会超时不会失败 —— 故另断言 elapsed 远小于 grace。
    #[tokio::test]
    async fn stop_without_class_posts_only_own_pid() {
        let mut g = guard(None).with_grace_ms(600_000);
        g.own_pid = Some(NO_SUCH_PID);
        let t = std::time::Instant::now();
        g.stop().await.unwrap();
        assert!(
            t.elapsed() < std::time::Duration::from_secs(5),
            "无窗可投却白等宽限:grace 门控(graceful_close_by_pid 返回值)失效"
        );
        assert_eq!(g.state().lifecycle, Lifecycle::Stopped);
        assert!(g.pid().is_none(), "own_pid 未清");
    }

    /// 外部名单边界(只读快照,不碰任何进程):拿本测试进程自己当"同名进程在场",
    /// 名单必须把自有 pid 滤掉 —— 只唤不杀的归属边界全靠这一条(hanxi
    /// flclash/instance/probe_windows.go:22-24 按名快照 + external 态不越权)。
    #[test]
    fn external_pids_exclude_own_pid() {
        let exe = std::env::current_exe().expect("current_exe");
        let dir = exe.parent().expect("exe 目录").to_path_buf();
        let name = exe
            .file_name()
            .expect("exe 名")
            .to_string_lossy()
            .into_owned();
        let mut g = Guard::new("self".into(), dir, rule_named(&name, None));
        let mine = std::process::id();
        g.own_pid = Some(mine);
        assert!(
            !g.external_pids().contains(&mine),
            "外部名单混进自有 pid:外部/自有分档串台"
        );
    }

    /// 默认档 = hanxi flclash 家族基准 2s(不是改造前无出处的 3s)。
    #[test]
    fn default_grace_is_family_baseline() {
        assert_eq!(guard(None).grace_ms(), GRACEFUL_QUIT_MS);
        assert_eq!(GRACEFUL_QUIT_MS, 2000);
        assert_eq!(GRACEFUL_QUIT_RESIDENT_MS, 8000);
    }

    /// spec 数值位是正源:`ProcessRule::grace_ms` 有值即被 [`Guard::new`] 采纳
    /// (paseo/ddnsgo 的 8s 档从此有落点),`None` 才落默认档;`with_grace_ms` 仍可覆盖。
    #[test]
    fn grace_ms_prefers_spec_field() {
        let mut r = rule(None);
        r.grace_ms = Some(GRACEFUL_QUIT_RESIDENT_MS);
        let g = Guard::new("t".into(), PathBuf::from("."), r);
        assert_eq!(
            g.grace_ms(),
            GRACEFUL_QUIT_RESIDENT_MS,
            "spec 的 grace_ms 被忽略"
        );
        assert_eq!(g.with_grace_ms(1234).grace_ms(), 1234);
        // 未声明 = 默认档(现有四份 spec 全在此档,行为不变)
        assert_eq!(guard(Some("airsnip.hidden")).grace_ms(), GRACEFUL_QUIT_MS);
    }

    /// `quit_signal::Immediate`:不投信令、不耗宽限,直接整树终止。假 own_pid 取
    /// 必不存在的奇数 pid,宽限故意设成 600s —— 走到投递/等待任何一步都会把这条打红。
    #[tokio::test]
    async fn quit_signal_immediate_skips_post_and_grace() {
        let mut r = rule_named("baigong-__no_such_exe__.exe", None);
        r.quit_signal = QuitSignal::Immediate;
        r.grace_ms = Some(600_000);
        let mut g = Guard::new("imm".into(), PathBuf::from("."), r);
        g.own_pid = Some(NO_SUCH_PID);
        let t = std::time::Instant::now();
        g.stop().await.unwrap();
        assert!(
            t.elapsed() < std::time::Duration::from_secs(2),
            "Immediate 却等了宽限"
        );
        assert_eq!(g.state().lifecycle, Lifecycle::Stopped);
        assert!(g.job.is_none());
    }

    /// `quit_signal::StdinLine`:管道执行面未接线(bg-win32::process::SpawnOptions 无
    /// stdin 面,TASKS-PIIK.md §2 #3)→ 必须**如实落强杀**而不是假装等 grace。
    #[tokio::test]
    async fn quit_signal_stdin_line_does_not_fake_grace() {
        let mut r = rule(None);
        r.quit_signal = QuitSignal::StdinLine;
        r.grace_ms = Some(600_000);
        let mut g = Guard::new("stdin".into(), PathBuf::from("."), r);
        g.own_pid = Some(NO_SUCH_PID);
        let t = std::time::Instant::now();
        g.stop().await.unwrap();
        assert!(
            t.elapsed() < std::time::Duration::from_secs(2),
            "stdin 通道未接线却等满宽限 = 假优雅"
        );
        assert_eq!(g.state().lifecycle, Lifecycle::Stopped);
    }
}
