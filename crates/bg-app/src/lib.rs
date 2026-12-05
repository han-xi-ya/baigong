//! 全局核心(库面入口:集成测试与 main 共用)。

use std::sync::{Arc, Mutex};

/// 全局核心:tokio 运行时(命令 dispatch 协程宿主)+ 路由 + 注册表 + 落位根 + Guard 表。
pub struct Core {
    pub runtime: tokio::runtime::Runtime,
    pub router: Arc<bg_rpc::Router>,
    pub registry: Arc<bg_modules::Registry>,
    /// versions/ 根(bg-artifact::Tree 的 root)
    pub versions_root: std::path::PathBuf,
    /// 数据根(设置落盘 = `<data>/state/app.json`;"打开数据目录"的目标)
    pub data_root: std::path::PathBuf,
    /// state/ 根(应用设置落盘)
    pub state_root: std::path::PathBuf,
    /// 每模块至多一个自有实例(Guard);frpc 多实例波 1 按项目分键
    pub guards: Arc<Mutex<std::collections::HashMap<String, bg_process::Guard>>>,
    /// 托管请求按模块互斥，包含只读总览；资格在回执发出前释放。
    pub hosted_inflight: Mutex<std::collections::HashSet<String>>,
    /// **强杀身份令牌**(`module id → probe 出来的 TargetInfo`)。
    ///
    /// 为什么放在装配根:`bg_process::terminate::terminate_external` 的入参是 `&TargetInfo`
    /// 而**没有 `Deserialize`** —— 令牌不能序列化过线程边界,只能由探测它的那个线程留着,
    /// 确认时原地取用(引擎头注「没探测过就没法调用」这条类型约束的落地位置)。
    /// 泵(UI 线程)只拿到探测回执的**渲染载荷**,拿不到令牌本身,因此
    /// 「没探测就杀不了」在跨线程这一层也成立:没有这条记录,执行面直接拒。
    /// 生命周期:`probe` 落一份(覆盖旧的)→ `confirm` 取走(`take`,一次性)→ 取消/换目标即清。
    pub kill_tokens: Mutex<std::collections::HashMap<String, bg_win32::terminate::TargetInfo>>,
    /// 雷达周期调度收手信号(退出编排置位;runtime drop 是兜底)
    pub radar_stop: Arc<std::sync::atomic::AtomicBool>,
}

pub mod bootstrap;
pub mod host_view;
/// 导入本机已装副本的引擎件(D52 批 B):源目录闸 + 复制事务 + 账本落笔 + 话术单源。
/// dispatch 臂在 `bootstrap::hosted_action` 的 `"import_local"`;能力位由各模块 spec 的
/// `ToolAction::served` 决定(装配根不另起名单)。
pub mod importctl;
/// D33 在跑安装的取消位登记表(装配根一半;引擎侧消费位在 bg-artifact)。
pub mod installctl;
pub mod pkgchan;
pub mod pump;
pub mod radar;
/// N9 尾 `rt:` 运行期提取轨的装配根侧缓存（像素只存内存，一个字节都不落盘）。
pub mod runtimeicons;
/// C14:自身版本可见面 + 有无新版自检(exe 的 VERSION_INFO 由本 crate build.rs 注入)
pub mod selfupdate;
pub mod settings;
pub mod shortcut;
pub mod shutdown;
pub mod sizes;
pub mod trayicon;
pub mod traylink;
