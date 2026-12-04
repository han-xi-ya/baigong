//! stdout/stderr 行泵(TASKS-PIIK.md §2 #9)。
//!
//! 形状逐字对齐 hanxi `piik/instance/instance.go:566-606` startPump:
//! - **每路独立线程**(hanxi 两个 goroutine,stdout/stderr 路间不保证行序,
//!   `instance.go:120-124` Callbacks 注释);
//! - **64KiB 行限**(同 `instance.go:572` `sc.Buffer(…, 64<<10)`,bg-rpc 同值
//!   `flow::MAX_LINE_BYTES`);**超限行为 = 不截断续读,而是整泵终止 + 一条可见
//!   中断行**(hanxi 的 `bufio.Scanner` ErrTooLong 落 `instance.go:593-605` 错误支,
//!   该代后续输出全丢 —— 宁可显式断流,不把畸形长流当普通行喂给环形);
//! - **代际守卫**:每行处理前查 `current == gen`(hanxi `instance.go:574-577` 的
//!   `e.run == run` 指针等式,百工用原子整数),旧代行直接丢弃并收泵;
//! - 读错误支(非 EOF)同样出一条可见中断行,且写前复查代际
//!   (hanxi `instance.go:593-597` EOF 排除同款);
//! - **出口只有一条接缝**:[`LogSink`]。本 crate **不 import bg-rpc**(依赖方向闸门
//!   xtask/src/gate.rs:bg-rpc 在 bg-process 之上);装配层(bg-app)把 sink 绑到
//!   `bg_rpc::Router::emit_log(module, gen, level, line, now_ms)` —— 脱敏先于截断、
//!   入环形、满则丢旧都是 `LogFlow` 的地界,泵侧**不重复脱敏/截断**,行序与代际
//!   语义与其判据对齐(gen 等式 = 它的 `Pushed::Stale` 判据源)。
//!
//! **不得阻塞被托管进程**:sink 契约 = **立即返回**(任何等待都会把回压传回子进程
//! 的管道,管道满 = 被托管进程卡死 —— hanxi 包注释 `prober.go:26-30` 与 bg-rpc
//! `router.rs:124-127` 同纪律)。[`ChannelSink`] 是同契约的通用壳:满则丢、绝不 backpressure。

use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// 单行字节上限(hanxi `instance.go:572` 与 bg-rpc `flow.rs` MAX_LINE_BYTES 同值)。
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// 超限收口的可见中断行(hanxi `instance.go:593-605` 文案
/// 「托管进程输出读取中断: %v」的百工形制:必须**在行上看得出断过**,不许静默吞尾巴)。
pub const PUMP_INTERRUPTED: &str =
    "托管进程输出读取中断:单行超过 64KiB 上限,该路读取已终止(本代后续输出丢弃)";

/// stdout 路级别(0=常规输出;hanxi stdout 机读路,`instance.go:580-585`)。
pub const LEVEL_STDOUT: u8 = 0;
/// stderr 路级别(1=错误输出;hanxi `instance.go:586-588` 错误全走 stderr 采集面)。
pub const LEVEL_STDERR: u8 = 1;

/// 行流出口接缝(bg-process 自有类型,不借 bg-rpc 的汇）,
/// 由装配层桥到 `Router::emit_log(module, gen, level, line, now_ms)`。
/// **契约:实现必须立即返回**(任何等待都会把回压传回子进程管道,管道满 =
/// 被托管进程卡死;bg-rpc `router.rs:124-127` 同纪律)。满则丢的责任在实现侧
/// (bg-rpc LogFlow 丢旧计数;本 crate 的参考壳是 [`ChannelSink`])。
pub trait LogSink: Send + Sync + 'static {
    fn emit(&self, gen: u64, level: u8, line: &str);
}

/// 闭包壳:装配层一行接到 router。
impl<F: Fn(u64, u8, &str) + Send + Sync + 'static> LogSink for F {
    fn emit(&self, gen: u64, level: u8, line: &str) {
        self(gen, level, line)
    }
}

/// 泵行载荷(单路通道:module 由通道归属方持有,不随行重复携带)。
#[derive(Debug, Clone)]
pub struct PumpLine {
    pub gen: u64,
    pub level: u8,
    pub line: String,
}

/// 有界通道出口:满则丢(计数可查),绝不堵泵线程。
#[derive(Debug)]
pub struct ChannelSink {
    tx: std::sync::mpsc::SyncSender<PumpLine>,
    dropped: AtomicU64,
}

impl ChannelSink {
    pub fn new(cap: usize) -> (Arc<Self>, std::sync::mpsc::Receiver<PumpLine>) {
        let (tx, rx) = std::sync::mpsc::sync_channel(cap.max(1));
        (
            Arc::new(Self {
                tx,
                dropped: AtomicU64::new(0),
            }),
            rx,
        )
    }

    /// 因通道满而被丢的行数(泵自检;bg-rpc 侧对应 `FlowStats.dropped`)。
    pub fn dropped_count(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl LogSink for ChannelSink {
    fn emit(&self, gen: u64, level: u8, line: &str) {
        // try_send:Full → 丢本行并计数,**永不等待**(丢新 vs bg-rpc 丢旧的口径差
        // 在本类型文档里说死,桥接到 router 后以 LogFlow 丢旧为准)
        let sent = self.tx.try_send(PumpLine {
            gen,
            level,
            line: line.to_string(),
        });
        if sent.is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// 单路泵:从 `read`(匿名管道父用读端)按行读,直到 EOF / 超限 / 代际过期。
/// `sink=None` 时仍读完并丢弃(drain)—— **hanxi 未实现,百工新增**:
/// hanxi 无 OnLog 就不取管道(`instance.go:352-355`);百工的 stdio 是 spawn 期
/// 一次性建好的三管道,不 drain 则系统默认缓冲(4-8KB)写满、子进程 WriteFile 挂起,
/// 整个托管实例被一条没人看的日志卡死。sink 缺位只影响「可见性」,不影响「活着」。
/// 返回泵出(或 drain 掉)的行数,供测试与诊断。
#[cfg(windows)]
pub fn pump_one(
    mut read: std::fs::File,
    level: u8,
    gen: u64,
    current: &AtomicU64,
    sink: Option<&Arc<dyn LogSink>>,
) -> u64 {
    let mut delivered: u64 = 0;
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut chunk = [0u8; 8192];
    loop {
        match read.read(&mut chunk) {
            Ok(0) => {
                // EOF:父侧子端写端已在 spawn 时关闭(bg-win32::process::spawn),
                // 此刻能等到 EOF 本身就是那条纪律的运行时证明
                // (tests/stdio_pipes.rs 钉死)。尾部残段(无换行)也算一行 —— Go Scanner 同款。
                if !buf.is_empty() {
                    if deliver(level, gen, current, sink, &buf) {
                        delivered += 1;
                    }
                }
                return delivered;
            }
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                // 逐行切出(以 \n 为界;\r 与空行判弃在 bg-rpc push_line,泵不重复)
                while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=pos).collect();
                    if line.len() - 1 > MAX_LINE_BYTES {
                        // 单行超限 = 整泵终止(hanxi ErrTooLong 语义,见模块头注)
                        bail_overflow(level, gen, current, sink);
                        return delivered;
                    }
                    if deliver(level, gen, current, sink, &line) {
                        delivered += 1;
                    }
                    if current.load(Ordering::Acquire) != gen {
                        return delivered; // 旧代行:自然消亡(hanxi :574-577)
                    }
                }
                // 无换行的巨段:触顶即断,不把内存押给病态流
                if buf.len() > MAX_LINE_BYTES {
                    bail_overflow(level, gen, current, sink);
                    return delivered;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                // 读错误(管道被拆等):可见中断行后收泵;EOF 不进这里
                // (hanxi `instance.go:593` 把 io.EOF 排除在错误支外,同口径)
                if current.load(Ordering::Acquire) == gen {
                    if let Some(s) = sink {
                        s.emit(
                            gen,
                            level,
                            &format!("托管进程输出读取中断: {e}(本代后续输出丢弃)"),
                        );
                    }
                }
                return delivered;
            }
        }
    }
}

/// 非 Windows:匿名管道不存在,泵无从启动(Guard 侧 stdio 恒 None)。
#[cfg(not(windows))]
pub fn pump_one(
    _read: std::fs::File,
    _level: u8,
    _gen: u64,
    _current: &AtomicU64,
    _sink: Option<&Arc<dyn LogSink>>,
) -> u64 {
    0
}

/// 一行交付:代际不符 → 丢弃(旧泵自然消亡);字节→文本 lossy(Go string 从 byte
/// 切行的等价物,非法 UTF-8 不许弄死泵)。行内容**原样上交**(含尾 \n、空行),
/// 剥尾/空行弃/脱敏/截断都是 bg-rpc `LogFlow::push_line`(`flow.rs:228-240` 实况)
/// 的单点口径 —— 泵侧重复处理会制造两套判据。
fn deliver(
    level: u8,
    gen: u64,
    current: &AtomicU64,
    sink: Option<&Arc<dyn LogSink>>,
    raw: &[u8],
) -> bool {
    if current.load(Ordering::Acquire) != gen {
        return false;
    }
    if let Some(s) = sink {
        s.emit(gen, level, &String::from_utf8_lossy(raw));
    }
    true
}

/// 超限收口:代际仍对才写可见中断行(hanxi `instance.go:594-597` 写前复查同款)。
fn bail_overflow(level: u8, gen: u64, current: &AtomicU64, sink: Option<&Arc<dyn LogSink>>) {
    if current.load(Ordering::Acquire) != gen {
        return;
    }
    if let Some(s) = sink {
        s.emit(gen, level, PUMP_INTERRUPTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// 记录型 sink(测试靶):收集全部交付行。
    #[derive(Default)]
    struct Recorder(Mutex<Vec<(u64, u8, String)>>);
    impl LogSink for Recorder {
        fn emit(&self, gen: u64, level: u8, line: &str) {
            self.0.lock().unwrap().push((gen, level, line.to_string()));
        }
    }

    fn tmp_file(tag: &str, bytes: &[u8]) -> std::fs::File {
        let path = std::env::temp_dir().join(format!("bg-pump-{tag}-{}.bin", std::process::id()));
        std::fs::write(&path, bytes).expect("写靶文件");
        let f = std::fs::File::open(&path).expect("开靶文件");
        let _ = std::fs::remove_file(&path); // 句柄在,内容照读;机器上不留垃圾
        f
    }

    /// 常规多行:逐行交付,尾部无换行残段也算一行(Go Scanner 同款语义);
    /// 行内容**原样上交**(含 \n),剥尾/弃空行归 bg-rpc push_line 单点口径。
    #[test]
    fn pump_splits_lines_and_flushes_tail() {
        let rec = Arc::new(Recorder::default());
        // dyn 化交给泵(生产同款 `Arc<dyn LogSink>`),**检查走具体类型的句柄**
        // —— Arc::clone 前后两条引用指向同一 Recorder,.0 只在具体侧可见
        let sink: Arc<dyn LogSink> = rec.clone();
        let cur = AtomicU64::new(7);
        let f = tmp_file("split", b"l1\nl2\n\nl3-no-newline");
        let n = pump_one(f, LEVEL_STDOUT, 7, &cur, Some(&sink));
        assert_eq!(n, 4, "l1 / l2 / 空行 / 尾残段");
        let got = rec.0.lock().unwrap();
        assert_eq!(got[0].2, "l1\n");
        assert_eq!(got[3].2, "l3-no-newline");
        assert_eq!(got[2].2, "\n", "空行不许在泵侧被吞(那是 bg-rpc 的账)");
        assert!(got.iter().all(|(g, _, _)| *g == 7));
    }

    /// 超限行为 = **整泵终止 + 一条可见中断行**,不是截断续读
    /// (hanxi ErrTooLong 落错误支,`instance.go:593-605`;该代后续输出全丢)。
    #[test]
    fn pump_overlong_line_bails_with_visible_notice() {
        let rec = Arc::new(Recorder::default());
        let sink: Arc<dyn LogSink> = rec.clone();
        let cur = AtomicU64::new(1);
        // 一条 70KiB 无换行长流 + 后续"行":超限断泵后,后一行不许再冒头
        let mut payload = vec![b'a'; MAX_LINE_BYTES + 6 * 1024];
        payload.extend_from_slice(b"\nafter-overflow-line\n");
        let f = tmp_file("over", &payload);
        pump_one(f, LEVEL_STDERR, 1, &cur, Some(&sink));
        let got = rec.0.lock().unwrap();
        assert!(
            got.iter().any(|(_, _, l)| l.contains("读取中断") && l.contains("64KiB")),
            "缺可见中断行: {got:?}"
        );
        assert!(
            !got.iter().any(|(_, _, l)| l.contains("after-overflow")),
            "断泵后还在续读 = 不是 hanxi ErrTooLong 语义"
        );
        assert!(
            !got.iter().any(|(_, _, l)| l.len() > MAX_LINE_BYTES),
            "整行载荷不该原样入环(内存/环形双闸)"
        );
    }

    /// 代际拒旧写:current 已抬到新代,旧代泵一行都不许交
    /// (hanxi `instance.go:574-577` `e.run == run` 的整数等价;防「旧泵写新账」)。
    #[test]
    fn pump_drops_everything_for_stale_generation() {
        let rec = Arc::new(Recorder::default());
        let sink: Arc<dyn LogSink> = rec.clone();
        let cur = AtomicU64::new(42); // 场上已是 42 代
        let f = tmp_file("stale", b"ghost-a\nghost-b\n");
        let n = pump_one(f, LEVEL_STDOUT, 41, &cur, Some(&sink));
        assert_eq!(n, 0, "旧代行一条都不许交");
        assert!(rec.0.lock().unwrap().is_empty());
    }

    /// sink 缺席仍读干(drain):防「没人看日志 → 管道写满 → 被托管进程卡死」。
    /// (百工新增,见 pump_one 文档 —— 这里用普通文件当管道替身,断言读到了尾。)
    #[test]
    fn pump_drains_without_sink() {
        let cur = AtomicU64::new(1);
        let f = tmp_file("drain", b"a\nb\nc\n");
        let n = pump_one(f, LEVEL_STDOUT, 1, &cur, None);
        assert_eq!(n, 3, "无 sink 也要把行吃干净(计数=drain 行数)");
    }

    /// ChannelSink:满则丢、永不 backpressure(泵线程不许被消费端拖死)。
    #[test]
    fn channel_sink_drops_when_full_never_blocks() {
        let (sink, rx) = ChannelSink::new(4);
        for i in 0..100 {
            sink.emit(1, LEVEL_STDOUT, &format!("line-{i}"));
        }
        assert_eq!(sink.dropped_count(), 96, "满 96 条必须被丢而非阻塞");
        assert_eq!(rx.try_iter().count(), 4, "容量内的 4 条原样在");
    }
}
