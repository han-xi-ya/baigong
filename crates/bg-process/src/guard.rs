//! 单个受管实例的守卫:起、探、唤、停。
//! 外部实例分档(hanxi external 概念)保留:检测到用户自己开的进程 → 只唤不杀。
//! 停止链两档优雅通道(类名通道 / 按自有 PID 全窗投 WM_CLOSE),宽限耗尽才 JobObject
//! 强杀兜底 —— 档位与出处见 [`GRACEFUL_QUIT_MS`]、[`Guard::stop`]。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bg_artifact::spec::{Messenger, ProcessRule, QuitSignal, SpawnFlags};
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
    /// 自有实例的作业圈(S4:drop=kill-on-close 全树终结;
    /// Detached 变体下不随关 —— 判据见字段 `detached_active`)
    job: Option<Job>,
    own_pid: Option<u32>,
    /// 自有实例的启动时刻(§2.1 `uptime_secs` 数据源之一;口径见 [`Guard::launched_at`])。
    launched_at: Option<SystemTime>,
    /// WM_CLOSE 后的宽限窗口(档位见 [`GRACEFUL_QUIT_MS`] / [`Guard::with_grace_ms`])
    grace_ms: u64,
    // ── 服务型执行面(TASKS-PIIK.md §2 #1/#2/#5/#9/#11/#13)──────────────
    /// 托管数据目录:`{config}`/`{logdir}` 占位符的根(数据改道执行面,§2 #13;
    /// 出处 hanxi `piik/service.go:38-47` 的托管目录改道,文件名由方言自拼)。
    data_dir: Option<PathBuf>,
    /// 端口试绑基准口(§2 #1;hanxi `piik/instance/instance.go:19-22` DefaultPort=8787
    /// 是**模块常量**,引擎不猜 —— 由方言层经 [`Guard::with_port_base`] 注入)。
    port_base: Option<u16>,
    /// 本代现场分配的端口:**只活在内存里**(`piik/store.go:9-16` 原话「落盘反而
    /// 制造假账」;代际事实,换代即废,永不写盘、永不进 [`InstanceState`])。
    allocated_port: Option<u16>,
    /// 父用 stdio 通道(跨代持有:spawn 建、Quit/Stop/换代收口时关;
    /// 新代**不得续用旧管道** —— [`Guard::start`] 开头先收旧代)。
    stdio: Option<bg_win32::StdioChannel>,
    /// 自有进程句柄(hanxi killSequence 的 `h.Kill()` 兜底位 `instance.go:461-479`;
    /// 代内持有,收口即关)。
    own_proc: Option<bg_win32::OwnedHandle>,
    /// 代际计数(每次成功 spawn +1;与 bg-rpc LogFlow 的 gen 等式契约见
    /// [`Guard::generation`])。
    generation: u64,
    /// 代际原子镜像(泵线程的行前判据,hanxi `instance.go:574-577` `e.run == run`
    /// 的整数等价)。
    cur_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// 行泵出口(装配层注入;None = 泵照跑但只 drain,不发布)。
    log_sink: Option<std::sync::Arc<dyn crate::logpump::LogSink>>,
    /// Detached 请求位(「不随宿主关」的用户级意愿,由装配层灌)。
    detach_request: bool,
    /// 本代**实际**以 Detached 作业启动(kill_tree 分叉判据:该变体没有 close 引爆,
    /// 强杀必须走 [`Job::terminate`])。
    detached_active: bool,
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
            data_dir: None,
            port_base: None,
            allocated_port: None,
            stdio: None,
            own_proc: None,
            generation: 0,
            cur_gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            log_sink: None,
            detach_request: false,
            detached_active: false,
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

    /// 托管数据目录(`{config}`/`{logdir}` 占位符的根;**hanxi 未实现成引擎位,
    /// 百工新增**:hanxi 把 dataDir 焊在方言 service 里(`piik/service.go:90-95`),
    /// 百工由装配层灌给引擎,路径注入才账上可见(服务型第一义务,任务书 §1 数据改道行)。
    pub fn with_data_dir(mut self, dir: PathBuf) -> Self {
        self.data_dir = Some(dir);
        self
    }

    /// 端口基准口(args 含 `{port}` 时必填;piik = 8787,hanxi
    /// `instance/instance.go:19-22` DefaultPort)。
    pub fn with_port_base(mut self, base: u16) -> Self {
        self.port_base = Some(base);
        self
    }

    /// 行泵出口(sink 在场 = spawn 必带 stdout/stderr 管道;None = 泵仍 drain
    /// 防堵,只是不发布 —— 见 [`crate::logpump::pump_one`] 的「百工新增」注)。
    pub fn with_log_sink(mut self, sink: std::sync::Arc<dyn crate::logpump::LogSink>) -> Self {
        self.log_sink = Some(sink);
        self
    }

    /// Detached 请求(「不随宿主关」;**授权闸在 [`Guard::start`]**:
    /// `ProcessRule::detached_ok` 不为 true 就一律不采纳,填了也白填 ——
    /// spec 侧注释同款「TASKS-PIIK.md §2 #11 落地前 UI 不得先给勾选框」的对偶纪律:
    /// **执行面也不得绕过声明面授权**)。
    pub fn with_detached(mut self, on: bool) -> Self {
        self.detach_request = on;
        self
    }

    /// 本代是否以 Detached 作业在跑(kill_tree 分叉的实况位,非请求位)。
    pub fn detached_active(&self) -> bool {
        self.detached_active
    }

    /// 本代现场分配的端口(未起/无端口需求 = None;OpenWindow 候选与就绪因子的
    /// 数据源,**不落盘**,[`crate::ports`] 模块头注)。
    pub fn allocated_port(&self) -> Option<u16> {
        self.allocated_port
    }

    /// 本代代际号(初值 0;**第一次成功 spawn = 代 1**,与 bg-rpc `LogFlow`
    /// 默认代 1(`flow.rs:162`)同起点)。装配层接线契约(`bg-rpc` 侧,本轮不代写):
    /// 每次 `Guard::start` 成功后调 `Router::next_generation(module)`,两侧计数
    /// 同起点同节奏,`emit_log` 的 gen 等式(`flow.rs:228-231` 判 Stale)才成立。
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// stdin 写端通道是否还在(信令可用性的实况位;测试与方言判据用)。
    pub fn stdin_open(&self) -> bool {
        self.stdio.as_ref().is_some_and(|c| c.stdin_open())
    }

    /// 方言直投一行(`'\n'`,同步无缓冲)到子进程 stdin —— 停机链的 `'\n'` 信令
    /// 由 [`Guard::stop`] 自己投,本口给「stdin 命令协议」类方言(形状:hanxi
    /// frpc JSON-over-stdin 一族)与测试靶子用。**hanxi 未实现成引擎位,百工新增**:
    /// hanxi 把 stdin 写面焊在 piik 方言 instance 里(`instance.go:440`),
    /// 百工收进 Guard(通道本来就归它跨代持有)。通道不在场 = 如实 Err。
    pub fn write_stdin_line(&self) -> bg_win32::Result<()> {
        self.write_stdin(b"\n")
    }

    /// 任意字节块同步写 stdin(信令面只有 `'\n'` 一档,本口留给方言命令协议与取证;
    /// 失败如实返回 —— 断裂/无通道都是 Err,不吞)。
    pub fn write_stdin(&self, bytes: &[u8]) -> bg_win32::Result<()> {
        match &self.stdio {
            Some(ch) if ch.stdin_open() => ch.write_stdin(bytes),
            _ => Err(bg_win32::Error::Win32 {
                api: "WriteFile(stdin)",
                code: 6, // ERROR_INVALID_HANDLE:本代没有可用的 stdin 通道
            }),
        }
    }

    /// 主动关 stdin 写端(给靠 EOF 收口的上游发「最后一封」;幂等,
    /// 重复调用/无通道一律无事发生)。不影响 Job/进程生命周期,收账仍归 stop 链。
    pub fn close_stdin(&mut self) {
        if let Some(ch) = self.stdio.as_mut() {
            ch.close_stdin();
        }
    }

    /// stdin 写端裸句柄(诊断/取证:`bg_win32::spawn::handle_inheritable` 的入参;
    /// 判据语义见 [`crate::logpump`] 与 bg-win32/src/spawn.rs)。
    pub fn stdin_raw(&self) -> Option<isize> {
        self.stdio.as_ref().and_then(|c| c.stdin_raw())
    }

    /// 测试专用:作业句柄是否在位(钉「拒绝路径不留半开 Job」的断言口)。
    #[cfg(test)]
    pub(crate) fn job_ref_is_none_for_test(&self) -> bool {
        self.job.is_none()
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

    /// 当前落位 exe(读侧:装配根对账与回归断言用,零副作用)。
    pub fn exe_path(&self) -> &Path {
        &self.exe
    }

    /// 把落位目录对齐到**当次「使用版本」**的目录:返回是否真的改了口。
    ///
    /// 为什么要这个方法(2026-12-04 机主实测「把 1.1.0 设为使用版本后,再想把 1.1.1
    /// 设置使用,打开还是旧版本」):[`Guard::new`] 在建实例那一刻就把 `install_dir`
    /// 折成 `exe` 烧进去,而装配根按模块缓存 Guard(同 id 复用保状态连续)。
    /// `set_active` 只改磁盘上的指针,缓存里的守卫不知道 → 「启动」仍拉旧版本。
    /// 消费点在 bg-app `bootstrap::take_guard`(每次借出守卫时现算对齐)。
    ///
    /// **在世自有实例一律不改口**(返回 false)—— 这不是保守,是事实:`exe` 除了
    /// "下一次从哪儿拉",同时是探活的 absent/stopped 判据([`Guard::probe`] 读
    /// `exe.exists()`)、外部同名匹配的名字源([`Guard::external_pids`] 读
    /// `exe.file_name()`)与 spawn 的工作目录。进程已经在跑,把它的路径挪到另一个
    /// 版本目录上,句柄(`own_proc`/`job`)虽然照旧,但状态判据会串到别的目录 ——
    /// 运行中的实例属于旧版本,等它退出后由下一次借出自然对齐。这条判据同时就是
    /// "切版本不会造孤儿"的保证:改口只发生在**没有人在跑**的时候。
    ///
    /// 改口成功顺带清探活缓存时间戳:`exe` 变了,基于旧目录得出的 absent/stopped
    /// 读数不再是当前事实([`PROBE_TTL_MS`] 窗口里的陈旧值必须作废)。
    pub fn relocate_to(&mut self, install_dir: &Path) -> bool {
        if self.own_pid.is_some_and(bg_win32::process::is_alive) {
            return false;
        }
        let next = install_dir.join(&self.rule.exe);
        if next == self.exe {
            return false;
        }
        self.exe = next;
        self.state.checked_at_ms = 0;
        true
    }

    /// 启动:先收旧代残留(**新代不得续用旧管道**,hanxi 靠「上一代 Wait 收口才许
    /// 新代」`instance.go:307-309` 保证,百工同款纪律在换代入口执行)→ 外部实例分档 →
    /// 现场分配端口(§2 #1,**不落盘**)→ 占位符展开 + 数据改道(§2 #5/#13)→
    /// Job 变体选择(§2 #11 授权闸:只有 `rule.detached_ok` 才允许 Detached)→
    /// CREATE_SUSPENDED → assign Job → resume(S4 流程)→ 代际抬号 + 拉行泵(§2 #9)。
    /// **stdio 三管道在 `bg_win32::process::spawn` 内部、CreateProcessW 之前**建好
    /// 接完(时序结论见 bg-win32/src/spawn.rs 头注),这里只管消费返回的父用端。
    /// 已在跑则幂等返回现 pid。
    pub async fn start(&mut self) -> Result<u32> {
        if let Some(pid) = self.own_pid.filter(|p| bg_win32::process::is_alive(*p)) {
            return Ok(pid);
        }
        // 换代收口:上一代的 stdio/Job/进程句柄一律先放掉(即使上一代是自然退出,
        // 这些 Option 也可能残留 —— 幂等清理,不留跨代句柄)
        self.release_generation_handles();
        // 先探外部实例:用户自己开的 → 不重复起,分档 External
        if let Some(pid) = self.find_external() {
            self.set(Lifecycle::External, Some(pid));
            return Ok(pid);
        }

        // ── 端口试绑(§2 #1):args 含 {port} 才分配;基准口由方言灌 ──
        let uses_port = self.rule.args.iter().any(|a| a.contains("{port}"));
        let allocated = if uses_port {
            let base = self.port_base.ok_or_else(|| {
                crate::Error::Refused(format!(
                    "{}:args 声明了 {{port}} 但未设端口基准(Guard::with_port_base,方言层责任)",
                    self.key
                ))
            })?;
            Some(crate::ports::allocate(base).map_err(|e| crate::Error::Refused(e.to_string()))?)
        } else {
            None
        };
        // 分配结果只进内存字段;落盘是假账(`piik/store.go:9-16`)
        self.allocated_port = allocated;

        // ── 占位符展开 + 数据改道目录(§2 #5/#13)──
        let uses_data = self
            .rule
            .args
            .iter()
            .any(|a| a.contains("{config}") || a.contains("{logdir}"));
        if uses_data {
            let dir = self.data_dir.clone().ok_or_else(|| {
                crate::Error::Refused(format!(
                    "{}:args 声明了 {{config}}/{{logdir}} 但未设托管数据目录(Guard::with_data_dir)",
                    self.key
                ))
            })?;
            // 服务型第一义务:托管目录真实存在,路径注入才账上可见
            // (hanxi `piik/service.go:90-95` 的 ensure 同款;失败如实报 io 错)
            std::fs::create_dir_all(&dir)?;
            std::fs::create_dir_all(dir.join("logs"))?;
        }
        let args = expand_args(&self.rule.args, allocated, self.data_dir.as_deref())?;

        // ── Job 变体(§2 #11):Detached 只在 spec 授权位为 true 时可选 ──
        let want_detached = self.detach_request && self.rule.detached_ok;
        if self.detach_request && !self.rule.detached_ok {
            tracing::warn!(
                key = %self.key,
                "detached_ok=false:该模块未授权「不随宿主关」,请求被拒,维持 kill-on-close 变体"
            );
        }
        let job = if want_detached {
            Job::create_detached()?
        } else {
            Job::create_kill_on_close()?
        };

        // ── stdio 需求位:StdinLine 信令要写端;log_sink 要读端。任一到场就建三管道 ──
        let with_stdio =
            matches!(self.rule.quit_signal, QuitSignal::StdinLine) || self.log_sink.is_some();

        // ── spawn 旗(§2 #12):CREATE_NO_WINDOW(bg-win32 恒定)与 SW_HIDE **双设** ──
        // hanxi 实锤单设一个仍闪黑框(child_windows.go:17-21 + TROUBLESHOOTING #131):
        // spec 两 bit 任一置位即两旗全设,填漏一侧不配把已知病形带进现场;
        // 空集 = 维持现状(隐藏旗不设,NO_WINDOW 恒定不变)。
        let f = self.rule.spawn_flags;
        let hide_window =
            f.contains(SpawnFlags::CREATE_NO_WINDOW) || f.contains(SpawnFlags::HIDE_WINDOW);

        let opts = SpawnOptions {
            working_dir: self.exe.parent().map(PathBuf::from),
            args,
            suspend_for_job: true,
            new_group: false,
            env: self.rule.env.clone(), // 追加式(§2 #4;bg_win32::spawn::env_block 组装)
            hide_window,
            with_stdio,
        };
        let spawned = bg_win32::process::spawn(&self.exe, &opts)
            .map_err(|e| map_spawn_error(&self.rule, e))?;
        job.assign(spawned.process.raw())?;
        if let Err(e) = bg_win32::process::resume(&spawned.thread) {
            // 百工新增:hanxi 无 suspend 窗,不存在这条失败道;这边 resume 失败必须
            // 当场钉死 —— Detached 作业不随句柄关收树,挂起进程会永驻
            let _ = bg_win32::process::terminate(&spawned.process, 1);
            return Err(e.into());
        }

        let pid = spawned.pid;
        self.generation += 1;
        self.cur_gen
            .store(self.generation, std::sync::atomic::Ordering::Release);
        self.job = Some(job);
        self.detached_active = want_detached;
        self.own_proc = Some(spawned.process);
        self.own_pid = Some(pid);
        // 启动时刻(§2.1 uptime 的自有实例通道):优先系统口径 GetProcessTimes,与外部
        // 实例走同一判据(hanxi `internal/platform/windows/process.go:68-77`);取不到
        // 记 spawn 返回的这一刻 —— 进程不可能早于我们拉起它的一刻存在,是真实值的上界,
        // 而运行时长按分钟粒度呈现(bg-app pump::human_uptime),差值不可见,不算造账。
        self.launched_at = Some(bg_win32::process::start_time(pid).unwrap_or_else(|e| {
            tracing::debug!(pid, %e, "启动时刻取不到:按 spawn 返回时刻记录");
            SystemTime::now()
        }));
        // ── 行泵(§2 #9):stdin 写端留在 self.stdio 跨代持有,读端各交一条线程 ──
        if let Some(mut ch) = spawned.stdio {
            #[cfg(windows)]
            {
                let cur = self.cur_gen.clone();
                let gen = self.generation;
                let sink = self.log_sink.clone();
                if let Some(out) = ch.take_stdout() {
                    let key = self.key.clone();
                    if let Err(e) = std::thread::Builder::new()
                        .name(format!("bg-pump-{key}-stdout"))
                        .spawn(move || {
                            crate::logpump::pump_one(
                                bg_win32::spawn::into_file(out),
                                crate::logpump::LEVEL_STDOUT,
                                gen,
                                &cur,
                                sink.as_ref(),
                            )
                        })
                    {
                        tracing::warn!(key = %self.key, %e, "stdout 泵线程拉不起来:该路输出丢失");
                    }
                }
                let cur = self.cur_gen.clone();
                let sink = self.log_sink.clone();
                if let Some(err) = ch.take_stderr() {
                    if let Err(e) = std::thread::Builder::new()
                        .name(format!("bg-pump-{}-stderr", self.key))
                        .spawn(move || {
                            crate::logpump::pump_one(
                                bg_win32::spawn::into_file(err),
                                crate::logpump::LEVEL_STDERR,
                                gen,
                                &cur,
                                sink.as_ref(),
                            )
                        })
                    {
                        tracing::warn!(key = %self.key, %e, "stderr 泵线程拉不起来:该路输出丢失");
                    }
                }
            }
            #[cfg(not(windows))]
            {
                let _ = &mut ch; // 非 Windows 无匿名管道面(spawn 根本不会返回 stdio)
            }
            // stdin 写端(若方言还要它)此刻在 ch 内;stdout/stderr 读端已被泵接管,
            // take 掉后 ch 只剩写端 —— 跨代持有直到 Quit/Stop/换代收口
            self.stdio = Some(ch);
        }
        self.set(Lifecycle::Running, Some(pid));
        Ok(pid)
    }

    /// 换代/收口的静默清理:关 stdin 写端、放 Job 与进程句柄、清 Detached 实况位。
    /// **不动 own_pid/state** —— 分档语义由各调用点自己写死(避免这里替 stop/probe
    /// 决定「报 Stopped 还是保 External」)。kill-on-close 变体下 drop(job) 即引爆,
    /// 本函数只在**进程已终或从未起**的路径上被调(优雅收口/失败兜底/probe 清账);
    /// 强杀通道一律走 [`Guard::kill_tree`](它自己带引爆语义)。
    fn release_generation_handles(&mut self) {
        if let Some(mut ch) = self.stdio.take() {
            ch.close_stdin();
        }
        self.job = None;
        self.own_proc = None;
        self.detached_active = false;
    }

    /// 停止:自有实例先优雅,宽限内不退才 JobObject 强杀兜底;外部实例一律不投
    /// 退出消息、不关作业句柄(只摘分档)。
    ///
    /// 优雅通道先按 spec 的 `ProcessRule::quit_signal` 定档(`Immediate` 直落强杀、
    /// `StdinLine` 走 stdin 信令道 —— 执行面见下、`WindowClose` = 家族基准档),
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
    ///
    /// **StdinLine 停机链**(TASKS-PIIK §2 #2 的真执行面,逐字对 hanxi
    /// `piik/instance/instance.go:408-479` stopWithGrace):
    /// 写单个 `'\n'`(1 字节无缓冲同步,`:440`)→ 等 `grace_ms`(piik 6s,覆盖上游
    /// 5s 预算 + 余量,`:31-34`)→ **生效确认 = 进程真的退出,不是写入成功**
    /// (`:439` 写失败不致命)→ 宽限耗尽则**强杀前先 Close(stdin) 给上游最后一个
    /// EOF 机会**(`:446-447` 原注)再 Job 整树终止 → `settle_timeout_ms`(piik 10s,
    /// `:35-37`)是**杀后收口上限**(等"已终止但终态未落账"的部分收干净,不是终止上限)。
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
            // 无自有进程也可能残留跨代 stdio(上一代自然退出后没走收口):幂等清掉
            self.release_generation_handles();
            self.set(Lifecycle::Stopped, None);
            return Ok(());
        };
        // 优雅通道由 spec 的 `ProcessRule::quit_signal` 定档(声明侧 bg-artifact::spec,
        // 本处是唯一消费点),兜底恒为 JobObject 整树强杀(不在QuitSignal枚举里,
        // 与 hanxi 内核同形制:grace 耗尽即 killSequence,engine.go:294)。
        // 是否消耗宽限的判据 = hanxi"钩子成功投递才等 grace,否则立即强制"
        // (supervisor/engine.go:286-293)。
        let mut stdin_signaled = false;
        let wait_grace = match self.rule.quit_signal {
            // 无优雅通道:不投信令、不耗宽限,直接整树终止(spec 明令"只该用于
            // 根本没有窗可投也没有 stdin 通道的模块",填错也不会等出个假优雅)
            QuitSignal::Immediate => false,
            // stdin 一行触发上游优雅停(执行面已接线:bg-win32::spawn::StdioChannel,
            // TASKS-PIIK §2 #1/#2 —— 原「管道面未接线故如实强杀」的降级注释随本轮
            // 实现作废;通道不在场的场 = 不是百工 spawn 的代,依旧不假装优雅)
            QuitSignal::StdinLine => match self.stdio.as_mut() {
                Some(ch) if ch.stdin_open() => {
                    // hanxi instance.go:440 的形状:一次 WriteFile(h, "\n", 1);
                    // **写失败不致命**(进程已亡/管道半断,instance.go:439 原注),
                    // 照样进宽限轮询 —— 判据是进程退出,不是写入返回成功
                    if let Err(e) = ch.write_newline() {
                        tracing::warn!(
                            pid,
                            %e,
                            "stdin 信令写入失败(不致命):仍按「进程退出」核账,宽限耗尽落强杀"
                        );
                    }
                    stdin_signaled = true;
                    true
                }
                _ => {
                    tracing::warn!(
                        pid,
                        "StdinLine 但本代无 stdin 通道(非百工 spawn 或已收口):不假装优雅,直接强杀"
                    );
                    false
                }
            },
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
        let mut exited_graceful = false;
        if wait_grace {
            let started = std::time::Instant::now();
            loop {
                let waited = started.elapsed().as_millis() as u64;
                match quit_step(bg_win32::process::is_alive(pid), waited, self.grace_ms) {
                    QuitStep::Exited => {
                        exited_graceful = true;
                        break;
                    }
                    QuitStep::Timeout => {
                        tracing::warn!(
                            pid,
                            grace_ms = self.grace_ms,
                            signal = ?self.rule.quit_signal,
                            stdin_signaled,
                            "优雅信令宽限内未退出:JobObject 强杀兜底"
                        );
                        break;
                    }
                    QuitStep::Waiting => {
                        tokio::time::sleep(std::time::Duration::from_millis(GRACE_POLL_MS)).await
                    }
                }
            }
        }
        if exited_graceful {
            // hanxi instance.go:441:进程已在宽限内自然收口 → 写端只需「收尾记账」关闭,
            // Job 句柄随代释放(kill-on-close 变体此刻引爆的对象已不存在,无副作用);
            // **生效确认 = 进程退出**,上面 is_alive 翻否就是这条确认
            self.release_generation_handles();
            self.own_pid = None;
            self.set(Lifecycle::Stopped, None);
            return Ok(());
        }
        // 强杀道(hanxi instance.go:445-459)的两步固定顺序:
        // ① **先 Close(stdin)** —— 给靠 EOF 收口的上游最后一个自然退出机会
        //    (instance.go:446-447 原注「先关 stdin 给上游最后一个 EOF 机会」);
        // ② 再 kill_tree(TerminateJobObject/关作业句柄整树兜底,孙进程 cloudflared/
        //    piik-capture 类只可能死在这一步,stdin 信令管不到它们 —— 任务书 §1
        //    「Quit vs Stop」行)。
        if let Some(mut ch) = self.stdio.take() {
            ch.close_stdin();
        }
        self.kill_tree()?;
        // settle(§2 #2 的收口上限):杀后等「已终止但尚未收干净」的部分,上限
        // `ProcessRule::settle_timeout_ms`(piik 10s,instance.go:35-37;None=不额外等,
        // spec 侧既有语义)。百工无 wait 监督协程,这里消费为「等进程真没」的同步上限
        // —— 探活是拉取式,账面上没有别处会等它。
        let settle_ms = self.rule.settle_timeout_ms.unwrap_or(0);
        if settle_ms > 0 {
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(settle_ms);
            while bg_win32::process::is_alive(pid) && std::time::Instant::now() < deadline {
                tokio::time::sleep(std::time::Duration::from_millis(GRACE_POLL_MS)).await;
            }
            if bg_win32::process::is_alive(pid) {
                tracing::warn!(
                    pid,
                    settle_ms,
                    "settle 耗尽进程仍在场:如实报收口失败(hanxi instance.go:452-458 同款不装死)"
                );
                return Err(crate::Error::Refused(format!(
                    "pid {pid} 已下达终止但 {settle_ms}ms 内未收口(如实报,不谎报已停)"
                )));
            }
        }
        self.set(Lifecycle::Stopped, None);
        Ok(())
    }

    /// 就绪双因子等待(TASKS-PIIK §2 #2;判据核 = [`crate::ready`])。
    /// 返回:
    /// - `Ok(true)` = ready_probe 未声明(无就绪面,起完即账,frpc 型)或双因子达成;
    /// - `Ok(false)` = 到 `timeout_ms` 仍缺任一角 —— **「进程活着」单独永不判成功**
    ///   (hanxi `piik/service.go:76,750-758`;调用侧据此落 failed,话术点名端口);
    /// - `Err(Refused)` = spec 配置自相矛盾(require_port 但本代没分配端口等)。
    ///   轮询在 blocking 线程跑(拨测是 std 阻塞 socket,≤dial_ms/次,hanxi
    ///   `probe.go:16-30` 无取消面,400ms 硬顶),不吃 tokio worker。
    pub async fn wait_ready(&self) -> Result<bool> {
        let Some(probe) = self.rule.ready_probe.clone() else {
            // spec None = 「现形状表达不了就绪判据」(如 openidea mutex 型,spec.rs 注),
            // 引擎按最保守可用档处理:本代 spawn 过即账;方言要更强判据自己加层。
            return Ok(self.own_pid.is_some());
        };
        let port = if probe.require_port {
            self.allocated_port.ok_or_else(|| {
                crate::Error::Refused(
                    "ready_probe 要求端口因子,但本代未分配端口(args 无 {port} 或未设端口基准)"
                        .to_string(),
                )
            })?
        } else {
            0
        };
        let pb = probe;
        let handle = tokio::task::spawn_blocking(move || crate::ready::wait_ready_real(&pb, port));
        let ok = match handle.await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(key = %self.key, %e, "就绪轮询任务崩散:按未就绪处理");
                false
            }
        };
        Ok(ok)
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
            // 圈主没了:收作业句柄对(含跨代 stdio:旧代写端不留在手上,泵随 EOF
            // 自然消亡 —— hanxi wait 协程收口序 instance.go:521-524 的拉取式等价),再看外部
            self.release_generation_handles();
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

    /// 退出编排:Detached 作业 → [`Job::terminate`](整树强杀,exit_code=1 同 hanxi
    /// `instance.go:469`;该变体没有 close 引爆,不显式杀就杀不掉);
    /// kill-on-close 作业 → drop(Job)=CloseHandle 全树终结(S4 判据:孤儿=0)。
    /// 兜底杀序逐字对 hanxi `instance.go:461-479` killSequence:`job.Terminate` 优先,
    /// 失败/无 Job 才按**自有句柄** `h.Kill()`;绝不按端口/名字杀。幂等。
    /// **不变式(外部实例纪律的结构性保证)**:强杀只可能命中本 `Job` 里的进程,而
    /// `job` 仅在 `start()` 成功 spawn 后才存在 —— 外部实例从未进本 Job,因此无从被
    /// 本通道触及(hanxi 同形制:external 态 Stop 直接 ErrExternal,engine.go:251-256)。
    pub fn kill_tree(&mut self) -> Result<()> {
        // stdin 写端先关(强杀道同款顺序,hanxi instance.go:446-447):直接调
        // kill_tree 的路径(bg-app shutdown)也吃到「EOF 机会」语义
        if let Some(mut ch) = self.stdio.take() {
            ch.close_stdin();
        }
        let detached = self.detached_active;
        if let Some(job) = self.job.take() {
            if detached {
                // Detached:显式整树终止;失败落句柄杀兜底(hanxi killSequence 序)
                if let Err(e) = job.terminate(1) {
                    tracing::warn!(key = %self.key, %e, "TerminateJobObject 失败:落自有句柄杀兜底");
                    if let Some(p) = &self.own_proc {
                        let _ = bg_win32::process::terminate(p, 1);
                    }
                }
            } // kill-on-close:drop(job) 即引爆(主路径,S4 语义)
        }
        if let Some(pid) = self.own_pid.take() {
            // 无 Job 场(不应发生)或引爆后仍在场的兜底:按自有句柄杀
            if bg_win32::process::is_alive(pid) {
                if let Some(p) = &self.own_proc {
                    let _ = bg_win32::process::terminate(p, 1);
                }
                if bg_win32::process::is_alive(pid) {
                    tracing::warn!(pid, "job 已关而进程仍活:不应发生");
                }
            }
        }
        self.own_proc = None;
        self.detached_active = false;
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

/// args 占位符展开(TASKS-PIIK.md §2 #5;**接缝就在 [`Guard::start`] 组装
/// `SpawnOptions` 之前**,这是 args 进 bg-win32 的唯一透传处)。三个记号:
/// - `{port}` = 本代现场分配的端口(hanxi `piik/instance/instance.go:271-283`
///   buildArgs 的 `--port <现场分配>`;分配在 [`crate::ports`],不落盘);
/// - `{config}` = 托管数据目录根 —— **百工新增的占位符契约**:hanxi 的
///   `--config <托管>/client.json`(`instance.go:277-279`)里 <托管> 是目录,
///   文件名 client.json 是方言事实,所以引擎只给目录根、**不猜文件名**,
///   方言在 spec args 里自拼 `"{config}/client.json"`(路径分隔符由 OS 处理);
/// - `{logdir}` = `{config}/logs`(hanxi 同布局 `--log-dir <托管>/logs`,
///   `instance.go:280-283`;目录由 start() 的 create_dir_all 保证存在)。
///   上下文缺失而占位符在场 = 配置自相矛盾,**当场 Refused 拒绝启动**,
///   绝不把没展开的花括号透传给上游当路径(上游拿到 "{port}" 会开一个假端口参数)。
fn expand_args(
    args: &[String],
    port: Option<u16>,
    data_dir: Option<&std::path::Path>,
) -> Result<Vec<String>> {
    let mut out = Vec::with_capacity(args.len());
    for a in args {
        let mut s = a.clone();
        if s.contains("{port}") {
            let p = port.ok_or_else(|| {
                crate::Error::Refused("args 含 {port} 但本代未分配端口".to_string())
            })?;
            s = s.replace("{port}", &p.to_string());
        }
        if s.contains("{config}") || s.contains("{logdir}") {
            let d = data_dir.ok_or_else(|| {
                crate::Error::Refused("args 含 {config}/{logdir} 但未设托管数据目录".to_string())
            })?;
            let ds = d.to_string_lossy().into_owned();
            let logs = d.join("logs").to_string_lossy().into_owned();
            s = s.replace("{config}", &ds).replace("{logdir}", &logs);
        }
        out.push(s);
    }
    Ok(out)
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

pub(crate) fn now_ms() -> u64 {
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

    /// `quit_signal::StdinLine` 且本代**没有** stdin 通道(非百工 spawn / 已收口):
    /// 必须**如实落强杀**而不是假装等 grace —— 执行面已接线(TASKS-PIIK §2 #1/#2),
    /// 本用例钉住的是「通道缺席仍不装优雅」这半边判据(另一半:有通道时空闲进程
    /// 真能靠 `'\n'`/EOF 收口,见 `tests/quit_stdin.rs` 的 cmd 靶子 e2e)。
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
            "stdin 通道缺席却等满宽限 = 假优雅"
        );
        assert_eq!(g.state().lifecycle, Lifecycle::Stopped);
    }

    /// `{port}/{config}/{logdir}` 三段替换(接缝唯一在 Guard::start 之前,
    /// 本函数是其纯核;记号语义见 [`expand_args`] 文档的 hanxi 出处)。
    #[test]
    fn expand_args_replaces_all_three_tokens() {
        let args = vec![
            "--local".to_string(),
            "--port".to_string(),
            "{port}".to_string(),
            "--config".to_string(),
            "{config}/client.json".to_string(),
            "--log-dir".to_string(),
            "{logdir}".to_string(),
        ];
        let out = expand_args(
            &args,
            Some(8788),
            Some(std::path::Path::new("D:\\bg\\piik")),
        )
        .expect("展开应成功");
        assert_eq!(out[2], "8788");
        assert!(out[4].starts_with("D:\\bg\\piik"), "got {}", out[4]);
        assert!(out[4].ends_with("client.json"));
        assert!(out[6].ends_with("logs"), "got {}", out[6]);
        assert!(out.iter().all(|a| !a.contains('{')), "残花括号: {out:?}");
    }

    /// 上下文缺失 + 占位符在场 = 配置自相矛盾,必须报错而不是把 "{port}" 透传给上游。
    #[test]
    fn expand_args_refuses_unresolvable_placeholders() {
        let port_only = vec!["--port".into(), "{port}".into()];
        assert!(expand_args(&port_only, None, None).is_err());
        let data_only = vec!["--config".into(), "{config}/c.json".into()];
        assert!(expand_args(&data_only, Some(1), None).is_err());
        // 无占位符:原样透传(现状行为不变)
        let plain = vec!["--local".into(), "--port".into(), "8787".into()];
        assert_eq!(expand_args(&plain, None, None).unwrap(), plain);
    }

    /// args 声明 {port} 但没灌基准口 → start 必须**在任何系统副作用之前** Refused
    /// (exe 不存在的场连 spawn 都到不了,但基准口检查更早;钉这条序防「先建 Job
    /// 再报错」的句柄泄漏形)。
    #[tokio::test]
    async fn start_refuses_port_placeholder_without_base() {
        let mut r = rule_named("baigong-__no_such_exe__.exe", None);
        r.args = vec!["--port".into(), "{port}".into()];
        let mut g = Guard::new("nobase".into(), PathBuf::from("."), r);
        let e = g.start().await.expect_err("缺基准口必须拒启");
        assert!(
            matches!(&e, crate::Error::Refused(m) if m.contains("端口基准")),
            "拒绝文案不对: {e}"
        );
        assert!(g.pid().is_none() && g.job_ref_is_none_for_test());
    }

    /// require_port 的双因子探针 + 本代没分配端口 = 判据自相矛盾,如实 Err(不降级成
    /// 「只看进程」的假就绪,hanxi readyFact 的 `port > 0` 前件同一立场)。
    #[tokio::test]
    async fn wait_ready_requires_port_when_required() {
        let mut r = rule(None);
        r.ready_probe = Some(bg_artifact::spec::ReadyProbe::dual_factor("x.exe"));
        let g = Guard::new("ready".into(), PathBuf::from("."), r);
        let e = g.wait_ready().await.expect_err("无端口必须拒判");
        assert!(matches!(&e, crate::Error::Refused(_)), "{e:?}");
    }

    /// ready_probe 未声明的降级档:spawn 过即账(frpc 型,spec.rs 注),没 spawn 即 false。
    #[tokio::test]
    async fn wait_ready_without_probe_follows_generation() {
        let g = Guard::new("frpc-like".into(), PathBuf::from("."), rule(None));
        assert!(!g.wait_ready().await.unwrap(), "未起却报就绪");
    }

    /// **缺陷闸(2026-12-04 机主实测)**:切「使用版本」后「启动」仍打开旧版本。
    /// 根因在这里 —— `Guard::new` 把 `install_dir` 烧成 `exe`,缓存实例不认新指针。
    /// 本闸钉住 `relocate_to` 的三档事实:改口、无需改口、拒不改口。
    #[test]
    fn relocate_follows_the_active_version_dir() {
        let tmp = std::env::temp_dir().join(format!("bgproc_relocate_{}", std::process::id()));
        let a = tmp.join("tool_1.1.0");
        let b = tmp.join("tool_1.1.1");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut g = Guard::new("reloc".into(), a.clone(), rule_named("tool.exe", None));
        assert_eq!(g.exe_path(), a.join("tool.exe"), "建实例即烧进当时的目录");

        assert!(
            g.relocate_to(&b),
            "没人在跑就必须改口到当前使用版本(否则「启动」拉旧 exe)"
        );
        assert_eq!(g.exe_path(), b.join("tool.exe"));
        assert_eq!(
            g.state().checked_at_ms,
            0,
            "exe 变了,基于旧目录的探活读数必须作废(PROBE_TTL 陈旧值不得续用)"
        );
        // 同一个目录再对齐一次 = 无事发生(不谎报"改了口")
        assert!(!g.relocate_to(&b), "目录没变就不算改口");
        assert_eq!(g.pid(), None, "对齐动作本身不得动实例身份");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// **S4 红线**:自有实例在世时,切版本**不得**把它的路径挪走,也不得丢身份。
    /// "在世"用本测试进程自己的 pid 表示(它当然活着,且本用例只读它、绝不碰它) ——
    /// 合成规则指向不存在的 exe,所以任何路径都不会真启动/真结束任何东西。
    #[test]
    fn relocate_never_repoints_a_live_instance() {
        let tmp = std::env::temp_dir().join(format!("bgproc_relocate_live_{}", std::process::id()));
        let a = tmp.join("tool_1.1.0");
        let b = tmp.join("tool_1.1.1");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut g = Guard::new("reloc-live".into(), a.clone(), rule_named("tool.exe", None));
        let alive = std::process::id();
        g.own_pid = Some(alive);
        // 先让探活读数"新鲜"一次:拒不改口时,这份缓存也不该被动过
        g.state.checked_at_ms = now_ms();
        assert!(
            !g.relocate_to(&b),
            "运行中的实例属于旧版本目录:改口会把状态判据串到别的目录上(孤儿形状)"
        );
        assert_eq!(
            g.exe_path(),
            a.join("tool.exe"),
            "在世实例的 exe 必须原封不动"
        );
        assert_eq!(g.pid(), Some(alive), "切版本不得丢掉自有 pid");
        assert_ne!(g.state().checked_at_ms, 0, "没改口就不该作废探活缓存");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 自有实例**已经退出**(pid 不在世)时,缓存守卫必须能被改口 —— 这条是
    /// "外部退出后再切版本,下一次启动仍走当前使用版本"的前提。
    #[test]
    fn relocate_repoints_after_the_instance_is_gone() {
        let tmp = std::env::temp_dir().join(format!("bgproc_relocate_dead_{}", std::process::id()));
        let a = tmp.join("tool_1.1.0");
        let b = tmp.join("tool_1.1.1");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut g = Guard::new("reloc-dead".into(), a.clone(), rule_named("tool.exe", None));
        g.own_pid = Some(NO_SUCH_PID);
        assert!(
            g.relocate_to(&b),
            "必不存在的 pid 不构成在世实例,必须放行改口"
        );
        assert_eq!(g.exe_path(), b.join("tool.exe"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
