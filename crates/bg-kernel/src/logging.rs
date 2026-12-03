//! tracing 初始化:slog→tracing 的落点(ARCHITECTURE §1)。
//! 日志文件进 `logs/`,轮转策略(KeepAlive 对应物)归 bg-app 退出编排。

use std::path::Path;

pub fn init(log_dir: Option<&Path>) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,bg_app=debug"));
    let registry = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false);
    // 波 0 接 tracing-appender 的滚动文件到 logs/;骨架先 stderr。
    let _ = log_dir;
    let _ = registry.try_init();
}
