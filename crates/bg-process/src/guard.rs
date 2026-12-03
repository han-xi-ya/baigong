//! 单个受管实例的守卫:起、探、唤、停。
//! 外部实例分档(hanxi external 概念)保留:检测到用户自己开的进程 → 只唤不杀。

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bg_artifact::spec::ProcessRule;
use bg_win32::{Job, SpawnOptions};

use crate::status::{InstanceState, Lifecycle};
use crate::Result;

/// 消息窗在场等待(冷启动 spawn≠窗已注册;hanxi windowReadyWait=3s 同值)。
const MSG_WINDOW_READY_MS: u32 = 3000;
/// 优雅退出宽限(WM_CLOSE 后等进程真退;超时 kill 兜底)。
const GRACEFUL_QUIT_MS: u32 = 3000;
/// 探活缓存节流:同一 Guard 3s 内的 probe 复用上次结果(UI 16ms 泵高频调)。
const PROBE_TTL_MS: u64 = 3000;

/// 一个进程守卫(每托管模块一个;frpc 多实例则按项目分)。
pub struct Guard {
    pub key: String,
    pub exe: PathBuf,
    pub rule: ProcessRule,
    state: InstanceState,
    /// 自有实例的作业圈(S4:drop=kill-on-close 全树终结)
    job: Option<Job>,
    own_pid: Option<u32>,
}

impl Guard {
    /// 从落位版本根 + 规则构造(不产生任何系统副作用)。
    pub fn new(key: String, install_dir: PathBuf, rule: ProcessRule) -> Self {
        let exe = install_dir.join(&rule.exe);
        Self {
            key,
            exe,
            rule,
            state: InstanceState::default(),
            job: None,
            own_pid: None,
        }
    }

    pub fn state(&self) -> &InstanceState {
        &self.state
    }

    pub fn pid(&self) -> Option<u32> {
        self.own_pid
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
        self.set(Lifecycle::Running, Some(pid));
        Ok(pid)
    }

    /// 停止:自有实例先优雅(消息窗 WM_CLOSE,逐字等价上游托盘「退出」),
    /// 宽限内不退强杀;外部实例一律不投退出消息(只摘分档)。
    pub async fn stop(&mut self) -> Result<()> {
        let Some(pid) = self.own_pid else {
            self.set(Lifecycle::Stopped, None);
            return Ok(());
        };
        if let Some(class) = self.msg_window_class() {
            bg_win32::window::graceful_close_by_class(class, pid, MSG_WINDOW_READY_MS);
            let deadline = std::time::Instant::now()
                + std::time::Duration::from_millis(GRACEFUL_QUIT_MS as u64);
            while bg_win32::process::is_alive(pid) && std::time::Instant::now() < deadline {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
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

    /// 唤窗:通用 focus_for_pid 通道(settings 类名有则置前)。
    /// overlay 类语义(airsnip"再截一张"不是"唤起")由方言层映射到 send_command。
    pub async fn activate(&mut self) -> Result<bool> {
        let pid = self
            .own_pid
            .filter(|p| bg_win32::process::is_alive(*p))
            .or_else(|| self.find_external());
        let Some(pid) = pid else {
            return Ok(false);
        };
        Ok(bg_win32::window::focus_for_pid(pid))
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
        let mine = self.own_pid.unwrap_or(0);
        let name = self.exe.file_name()?.to_string_lossy().to_lowercase();
        if let Some(pid) = bg_win32::process::pids_by_name(&name)
            .into_iter()
            .find(|p| *p != mine)
        {
            return Some(pid);
        }
        if matches!(
            self.rule.messenger,
            Some(bg_artifact::spec::Messenger::WinCommand)
        ) {
            if let Some(class) = &self.rule.window_class {
                if let Some(&hwnd) = bg_win32::window::windows_by_class(class, None).first() {
                    let pid = bg_win32::window::window_pid(hwnd);
                    if pid != 0 && pid != mine {
                        return Some(pid);
                    }
                }
            }
        }
        None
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
