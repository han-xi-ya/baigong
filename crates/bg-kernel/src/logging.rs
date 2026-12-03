//! 日志初始化:slog→tracing 落点(ARCHITECTURE §1)。
//! 发布版 = 文件(logs/baigong.log,追加);调试版 = stderr(控制台在,便于 tail)。
//! 轮转策略(KeepAlive 对应物)归退出编排;骨架期单文件。

use std::path::Path;

pub fn init(log_dir: &Path) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,bg_app=debug"));
    let sub = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false);

    #[cfg(debug_assertions)]
    {
        let _ = log_dir;
        let _ = sub.try_init();
    }
    #[cfg(not(debug_assertions))]
    {
        // GUI 子系统无控制台:日志进文件;开不了退回 stderr(宁丢不炸)
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_dir.join("baigong.log"))
        {
            Ok(file) => {
                let _ = sub
                    .with_writer(LogFile(std::sync::Mutex::new(file)))
                    .try_init();
            }
            Err(_) => {
                let _ = sub.try_init();
            }
        }
    }
}

#[cfg(not(debug_assertions))]
struct LogFile(std::sync::Mutex<std::fs::File>);

/// 每事件持自己的句柄克隆(append 语义保证追加原子;无生命周期魔法)。
#[cfg(not(debug_assertions))]
struct LogWriter(std::fs::File);

#[cfg(not(debug_assertions))]
impl std::io::Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

#[cfg(not(debug_assertions))]
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogFile {
    type Writer = LogWriter;
    fn make_writer(&'a self) -> LogWriter {
        // try_clone 失败(罕见):吞进 NUL,宁丢日志不断链
        match self.0.lock().expect("log mutex").try_clone() {
            Ok(f) => LogWriter(f),
            Err(_) => {
                LogWriter(std::fs::File::create(std::path::Path::new("NUL")).expect("NUL writable"))
            }
        }
    }
}
