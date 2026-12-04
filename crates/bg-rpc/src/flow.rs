//! 日志流控(SPIKE S5 落点):每路日志一条 [`LogFlow`] —— 环形缓冲 + 双触发批量
//! flush + 行级脱敏/截断 + 代际守卫。
//!
//! 纪律来源(hanxi 教训,只读参照):
//! - 量大必须批量 flush,逐行推事件会打爆 RPC:hanxi frpc/piik 的 OnLog 是逐行回调
//!   (`piik/instance/instance.go:588-590`),百工收敛为"入环形缓冲 → 按窗口/阈值成批下发";
//! - 消费端跟不上时丢旧行并计数,生产者绝不等待 —— 堵日志读线程 = 子进程 stdout 管道满
//!   = 被托管进程卡死,比 UI 掉帧严重一个量级;
//! - 脱敏必须在**入环形缓冲前**生效,明文不得进事件(hanxi `piik/instance/machine.go:77-84`,
//!   调用点在 `instance.go:585-587`,先 `maskSecretLine` 后 `logs.Write`);
//! - 旧泵不得写新账:hanxi 用指针等式 `e.run == run`(`instance.go:576`),百工改为整数
//!   generation —— 传输面不认识 processRun,只需要"代"的等式判据。

use std::collections::VecDeque;
use std::sync::Arc;

use crate::Event;

// ── 常量(推导注释即判据,改动须同步 S5 测试) ──────────────────────

/// 环形缓冲默认容量(行/路)。推导:
/// ① hanxi 同值 —— `piik/instance/instance.go:23-24` `logCapacity = 1000`("frpc 同值");
/// ② UI 页模型只留 500 行(bg-app `pump.rs` apply_event LogLine 分支 `row_count() > 500`),
///   1000 = 重挂页面还能多滚一段历史的余量;
/// ③ 必须 **小于** broadcast 总线容量 1024(router.rs)→ 单批 flush 永不灌爆总线,
///   UI 侧不会因为一次批量而 Lagged 丢行;
/// ④ 内存硬顶 = capacity × (MAX_LINE_BYTES + 截断标记) ≈ 1000 × 64KB ≈ 64MB/路(病态全
///   满行长线),常规行 ~200B → ~200KB/路。封顶来源是"行数上限 × 行长上限"双闸,
///   突发不可能让驻留内存无界增长。
pub const DEFAULT_CAPACITY: usize = 1_000;

/// 单行截断上限(字节)。hanxi 同口径:`piik/instance/instance.go:572`
/// `sc.Buffer(make([]byte, 0, 64<<10), 64<<10)` —— 单行 64KB 上限(内核同口径)。
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// 截断行的行内可见标记。丢的内容必须**在行上就看得出来**,不许静默吞尾巴。
pub const TRUNCATED_MARK: &str = "…[截断]";

/// flush 时间窗口(毫秒)。= 一帧预算 60fps ≈ 16.7ms 取整:Slint 泵每 16ms tick
/// (bg-app `pump.rs` "16ms 泵"),一行日志入缓冲后最迟 1 帧上屏,S5 判据"不掉帧"
/// 即单帧批处理成本 < 16ms —— 见 FLUSH_THRESHOLD 的拆分推导。
pub const FLUSH_WINDOW_MS: u64 = 16;

/// flush 条数阈值(双触发的第二闸)。推导 = capacity / 4 = 256:
/// 10 万行/秒风暴 × 16ms 窗口 = 1600 行/窗 > 容量 1000 → 只按窗口触发时,一次 flush
/// 就要投 ~1000 行(模型插 1000 行 + 500 行头修剪,帧尖贴近 16ms 预算线)。按 256 拆批,
/// 每窗 ~4 批,单批成本 ≈ 256 × (clone + broadcast send) ~数十 µs,留足余量;
/// 阈值同时封顶"低速率但突然成串"场景的批大小(如 256 行瞬时到达,不用等满 16ms)。
pub const FLUSH_THRESHOLD: usize = DEFAULT_CAPACITY / 4;

/// 行级脱敏/变换接缝。默认恒等。**生效位置 = 入环形缓冲之前**(见 [`LogFlow::push_line`]
/// 的"脱敏先于截断"),明文不进 ring、不进 Event —— hanxi machine.go:77-84 同纪律。
pub type LineMask = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// 每路 [`LogFlow`] 的闸值;[`FlowConfig::normalize`] 保证自洽。
#[derive(Debug, Clone)]
pub struct FlowConfig {
    pub capacity: usize,
    pub max_line_bytes: usize,
    pub flush_window_ms: u64,
    pub flush_threshold: usize,
}

impl Default for FlowConfig {
    fn default() -> Self {
        Self {
            capacity: DEFAULT_CAPACITY,
            max_line_bytes: MAX_LINE_BYTES,
            flush_window_ms: FLUSH_WINDOW_MS,
            flush_threshold: FLUSH_THRESHOLD,
        }
    }
}

impl FlowConfig {
    /// 收敛非法值:capacity ≥ 1,threshold ∈ [1, capacity](阈值大于容量则窗口先触发,
    /// 拆批意义消失,故钳进容量内)。
    pub fn normalize(&mut self) {
        self.capacity = self.capacity.max(1);
        self.flush_threshold = self.flush_threshold.clamp(1, self.capacity);
    }
}

/// [`LogFlow::push_line`] 的结果(生产侧据此自检,不影响是否返回 —— push 恒立即返回)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pushed {
    /// 已入环形缓冲(必要时先折叠了最旧行)。
    Accepted,
    /// 剥尾后为空的空行:丢弃,不占位、不计折叠 —— hanxi 同行为
    /// (`internal/ringbuf/ringbuf.go:34-37`:TrimRight "\r\n" 后空行 return)。
    Ignored,
    /// 代际守卫拒收:旧泵(上一代进程/重连前)的残留输出,不入新账。
    Stale,
}

/// 累计账本(单调递增,不随 drain 清零;UI 折叠注记用 `drain` 返回的增量)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FlowStats {
    pub generation: u64,
    /// 当前驻留行数。
    pub hold: usize,
    /// 当前驻留行文本字节数(LogLine 口径,内存上界的可观测探针)。
    pub hold_bytes: usize,
    /// 背压折叠(丢旧行)累计。
    pub dropped: u64,
    /// 超行长被截断累计(hanxi 未实现截断续读,百工新增,见 push_line 注释)。
    pub truncated: u64,
    /// 代际守卫拒写累计。
    pub stale: u64,
    /// 空行丢弃累计(hanxi ringbuf.go:36 同行为,但不叫"丢行")。
    pub ignored: u64,
}

/// 环内一格:事件 + 入队时刻(单调毫秒,由调用方注入 —— 假时钟测试零真 sleep)。
struct Slot {
    at_ms: u64,
    ev: Event,
}

/// 单路日志流:固定容量环形 + 计数折叠 + 双触发批量 + 行级闸(脱敏→截断)+ 代际守卫。
///
/// 数据结构选型(为什么是 Mutex<VecDeque> 而不是另两种):
/// - **非 hanxi 式 `lines[cap]+head+count` 裸数组环**(ringbuf.go:12-64):Go 里省每行
///   分配,Rust 里槽位是 `Event`(含 String)需就地 drop+replace,手写取模索引只有
///   出错面没有收益;VecDeque `with_capacity` 后先弹旧再压新,后备数组永不重分配,
///   摊销性质相同。
/// - **非无锁 SPSC 环 / tokio mpsc try_send**:生产者是"每管道一线程 × 多实例"的
///   MPMC 形态,SPSC 不适用;mpsc 有界队列满时只能丢**新行**(最旧的反而留着)或异步
///   await,两者都错 —— 控制台语义要"保最新",读线程语义要"同步立即返回"。Mutex 临界区
///   只有一次 String 移动(亚微秒),与每 16ms 一次的批量 drain 竞争可忽略,换来零 unsafe。
/// - **淘汰策略 = 丢旧留新**(与 hanxi 覆盖式淘汰同向,ringbuf.go Last(n) 取最近 n 行):
///   被挤掉的行计入 `dropped`,随批次返回给 UI 注记,不静默吞。
pub struct LogFlow {
    cfg: FlowConfig,
    generation: u64,
    ring: VecDeque<Slot>,
    hold_bytes: usize,
    mask: Option<LineMask>,
    dropped: u64,
    truncated: u64,
    stale: u64,
    ignored: u64,
    /// 上次取批以来新增的折叠数(pump/flush 返回给 UI 的"N 行已折叠")。
    pending_dropped: u64,
}

impl Default for LogFlow {
    fn default() -> Self {
        Self::new(FlowConfig::default())
    }
}

impl LogFlow {
    pub fn new(cfg: FlowConfig) -> Self {
        let mut cfg = cfg;
        cfg.normalize();
        let mut ring = VecDeque::with_capacity(cfg.capacity);
        // 一次性预留到位:此后 push/pop 交替不会触发重分配。
        ring.reserve_exact(cfg.capacity);
        Self {
            cfg,
            generation: 1,
            ring,
            hold_bytes: 0,
            mask: None,
            dropped: 0,
            truncated: 0,
            stale: 0,
            ignored: 0,
            pending_dropped: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self::new(FlowConfig {
            capacity,
            ..Default::default()
        })
    }

    pub fn config(&self) -> &FlowConfig {
        &self.cfg
    }

    /// 当前代。bg-process 起泵时取走,随每行 push 交回;对不上 = 旧泵,拒写。
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// 进程重启/重连:抬一代,返回新代。环内容**保留** —— hanxi 同语义
    /// (`logs` 挂在 Engine 而非 processRun 上,`instance.go:253,265`,重启不清历史,
    /// 只挡旧泵续写)。
    pub fn restart(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    /// 注册行级脱敏(替换旧钩子)。默认恒等。
    pub fn set_mask(&mut self, mask: LineMask) {
        self.mask = Some(mask);
    }

    /// 生产侧唯一热路径:同步、立即返回,永不等待消费者。
    ///
    /// 管线顺序(每一步都有出处):
    /// 1. 代际守卫(旧泵直接 Stale,不碰后续任何闸);
    /// 2. 剥尾 `\r\n` + 空行丢弃(hanxi ringbuf.go:34-37);
    /// 3. **脱敏**(hanxi machine.go:77-84;先脱敏后截断 —— 若先截断,行内密钥的匹配锚
    ///    可能被切掉,残段明文反而漏进环;hanxi 未实现截断,顺序为其新增约束,百工新增:
    ///    理由=截断续读是百工新增行为,脱敏优先序必须显式钉死);
    /// 4. **行长上限**:超 `max_line_bytes` 截为前缀 + 可见标记,计入 `truncated`。
    ///    hanxi 的真行为是超限**整泵终止**:`sc.Buffer(64<<10)`(instance.go:572)使
    ///    `bufio.ErrTooLong` → Scan 循环退出 → 写一条"…托管进程输出读取中断…"(596-601)
    ///    → goroutine 返回,此后该进程所有输出永久失明。**hanxi 未实现截断续读,百工新增**:
    ///    理由=piik 的 stdout 是自家机读协议,超 64KB = 协议破损,fail-fast 合理;百工托管
    ///    的是第三方二进制(frpc/各工具),栈 dump、压缩 JSON、无换行进度条都是合法巨型行,
    ///    终止整泵会让控制台在一棵正常运行的进程上永久瞎掉。截断的代价 = 该行尾巴丢失,
    ///    以行内标记 + truncated 计数换为可见,不作静默。
    /// 5. 入环:满则弹最旧并 `dropped += 1`(丢旧不阻新,管道永不回压)。
    pub fn push_line(
        &mut self,
        gen: u64,
        now_ms: u64,
        module: &str,
        level: u8,
        raw: impl Into<String>,
    ) -> Pushed {
        if gen != self.generation {
            self.stale += 1;
            return Pushed::Stale;
        }
        let mut line = raw.into();
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        if line.is_empty() {
            self.ignored += 1;
            return Pushed::Ignored;
        }
        if let Some(mask) = &self.mask {
            line = mask(&line);
        }
        if line.len() > self.cfg.max_line_bytes {
            let mut cut = self.cfg.max_line_bytes;
            while !line.is_char_boundary(cut) {
                cut -= 1;
            }
            line.truncate(cut);
            line.push_str(TRUNCATED_MARK);
            self.truncated += 1;
        }
        self.evict_if_full();
        let bytes = line.len();
        self.ring.push_back(Slot {
            at_ms: now_ms,
            ev: Event::LogLine {
                module: module.to_string(),
                level,
                line,
            },
        });
        self.hold_bytes += bytes;
        Pushed::Accepted
    }

    /// 非日志的批量事件(Progress 等)走同一道环,吃同一容量折叠 —— 保持既有
    /// `Router::emit_buffered` 语义;不套行级闸(脱敏/截断契约的对象是托管进程输出行)。
    pub fn push_event(&mut self, now_ms: u64, ev: Event) {
        self.evict_if_full();
        self.hold_bytes += event_line_bytes(&ev);
        self.ring.push_back(Slot { at_ms: now_ms, ev });
    }

    fn evict_if_full(&mut self) {
        // while 而非 if:capacity 运行期不可变,但保留对"一次入多"演化的防御。
        while self.ring.len() >= self.cfg.capacity {
            if let Some(old) = self.ring.pop_front() {
                self.hold_bytes -= event_line_bytes(&old.ev);
                self.dropped += 1;
                self.pending_dropped += 1;
            }
        }
    }

    /// 双触发判据:条数到阈值(拆批防帧尖)或最旧行已等满时间窗(低速率兜底)。
    pub fn due(&self, now_ms: u64) -> bool {
        if self.ring.is_empty() {
            return false;
        }
        self.ring.len() >= self.cfg.flush_threshold
            || now_ms.saturating_sub(self.ring.front().unwrap().at_ms) >= self.cfg.flush_window_ms
    }

    /// 当前应不应取批(不判空只给数,装配根可 `if router 侧 due 再 pump`)。
    pub fn hold(&self) -> usize {
        self.ring.len()
    }

    pub fn hold_bytes(&self) -> usize {
        self.hold_bytes
    }

    pub fn stats(&self) -> FlowStats {
        FlowStats {
            generation: self.generation,
            hold: self.ring.len(),
            hold_bytes: self.hold_bytes,
            dropped: self.dropped,
            truncated: self.truncated,
            stale: self.stale,
            ignored: self.ignored,
        }
    }

    /// 无条件取整批(兼容 bg-app 16ms 泵:`pump()` 每帧必清)。
    /// 返回 (批, 自上次取批以来新增的折叠数)。
    pub fn drain(&mut self) -> (Vec<Event>, u64) {
        let dropped = std::mem::take(&mut self.pending_dropped);
        let batch = std::mem::take(&mut self.ring)
            .into_iter()
            .map(|s| s.ev)
            .collect();
        self.hold_bytes = 0;
        (batch, dropped)
    }

    /// 双触发取批:不到点返回 None(调用方保留缓冲,零拷贝零打扰)。
    pub fn drain_if_due(&mut self, now_ms: u64) -> Option<(Vec<Event>, u64)> {
        self.due(now_ms).then(|| self.drain())
    }
}

/// 驻留字节的统计口径:只认 LogLine 的正文(其余变体低频且体积有界,计 0;
/// 容量闸按行数封顶兜底,内存上界论证见 DEFAULT_CAPACITY ④)。
fn event_line_bytes(ev: &Event) -> usize {
    match ev {
        Event::LogLine { line, .. } => line.len(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(cap: usize) -> LogFlow {
        LogFlow::new(FlowConfig {
            capacity: cap,
            flush_threshold: cap, // 单测默认只演窗口触发,阈值设成容量避免误触
            ..Default::default()
        })
    }

    #[test]
    fn ring_keeps_latest_and_counts_drops() {
        let mut f = flow(2);
        for i in 0..3 {
            assert_eq!(f.push_line(1, i, "m", 0, format!("L{i}")), Pushed::Accepted);
        }
        let (batch, dropped) = f.drain();
        assert_eq!(batch.len(), 2);
        assert_eq!(dropped, 1);
        assert_eq!(f.stats().dropped, 1);
    }

    #[test]
    fn empty_and_crlf_lines_dropped_not_counted() {
        // hanxi ringbuf.go:34-37 同口径
        let mut f = flow(4);
        assert_eq!(f.push_line(1, 0, "m", 0, ""), Pushed::Ignored);
        assert_eq!(f.push_line(1, 0, "m", 0, "\r\n"), Pushed::Ignored);
        assert_eq!(f.push_line(1, 0, "m", 0, "tail\r\n"), Pushed::Accepted);
        let (batch, dropped) = f.drain();
        assert_eq!(dropped, 0);
        match &batch[0] {
            Event::LogLine { line, .. } => assert_eq!(line, "tail"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn generation_guard_rejects_old_pump() {
        let mut f = flow(4);
        assert_eq!(f.push_line(1, 0, "m", 0, "old"), Pushed::Accepted);
        let g2 = f.restart();
        assert_eq!(f.push_line(1, 1, "m", 0, "ghost"), Pushed::Stale);
        assert_eq!(f.push_line(g2, 1, "m", 0, "fresh"), Pushed::Accepted);
        let (batch, dropped) = f.drain();
        assert_eq!(batch.len(), 2); // 旧行保留(hanxi:环挂 Engine 跨重启),ghost 未入
        assert_eq!(dropped, 0);
        assert_eq!(f.stats().stale, 1);
    }

    #[test]
    fn mask_applied_before_ring_and_truncation() {
        let mut f = flow(4);
        let mask: LineMask = Arc::new(|l| l.replace("SECRET", "***"));
        f.set_mask(mask);
        f.push_line(1, 0, "m", 0, "token=SECRET");
        let (batch, _) = f.drain();
        match &batch[0] {
            Event::LogLine { line, .. } => assert_eq!(line, "token=***"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn truncate_keeps_prefix_and_marks_loss() {
        let mut f = LogFlow::new(FlowConfig {
            capacity: 4,
            max_line_bytes: 16,
            flush_threshold: 4,
            ..Default::default()
        });
        f.push_line(1, 0, "m", 0, "0123456789abcdefTAIL-TAIL");
        let (batch, _) = f.drain();
        match &batch[0] {
            Event::LogLine { line, .. } => {
                assert_eq!(&line[..16], "0123456789abcdef");
                assert_eq!(line, &format!("0123456789abcdef{TRUNCATED_MARK}"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(f.stats().truncated, 1);
    }

    #[test]
    fn dual_trigger_window_and_threshold() {
        // 窗口触发:不足阈值,等满 16ms 才 due。
        let mut f = LogFlow::default();
        f.push_line(1, 100, "m", 0, "single");
        assert!(!f.due(115));
        assert!(f.drain_if_due(115).is_none());
        assert!(f.due(116));
        assert!(f.drain_if_due(116).is_some());
        // 阈值触发:第 256 行立即成批,不等窗。
        for i in 0..super::FLUSH_THRESHOLD as u64 {
            f.push_line(1, 200, "m", 0, format!("L{i}"));
        }
        assert!(f.due(200));
        let (batch, dropped) = f.drain_if_due(200).unwrap();
        assert_eq!(batch.len(), super::FLUSH_THRESHOLD);
        assert_eq!(dropped, 0);
    }

    #[test]
    fn utf8_boundary_cut() {
        let mut f = LogFlow::new(FlowConfig {
            capacity: 4,
            max_line_bytes: 7, // "汉" 占 3 字节:7 不是边界,须回退到 6
            flush_threshold: 4,
            ..Default::default()
        });
        f.push_line(1, 0, "m", 0, "汉汉汉汉汉");
        let (batch, _) = f.drain();
        match &batch[0] {
            Event::LogLine { line, .. } => assert_eq!(line, &format!("汉汉{TRUNCATED_MARK}")),
            other => panic!("{other:?}"),
        }
    }
}
