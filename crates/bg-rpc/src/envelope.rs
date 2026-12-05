//! 消息面单源:Command/Event/HostedCommand。
//! 骨架期只立"通用三件套 + 平台命令",方言命令经 Command::Module 路由到模块。

use serde::{Deserialize, Serialize};

/// UI → core。返回走 [`Reply`](经 Event::Reply 异步投递,见 bg-app dispatch)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    // ── 平台级 ────────────────────────────────
    /// 模块目录(首页/导航/搜索数据源)
    Catalog,
    /// 全局搜索(navigator + 历史合并,§2)
    Search { query: String, limit: u32 },
    /// 更新雷达手动刷新
    CheckAllUpdates,
    /// 深浅色/跟随系统持久化
    SetTheme { mode: ThemeMode },
    /// 退出编排(托盘退出/关窗行为分流)
    Quit { force: bool },
    /// 打开数据目录(坑#0:迁移失败面板的一键出口)
    OpenDataDir,
    /// 取消在跑的下载/安装(D33)。**只翻取消位**,停手由引擎在下一个检查点自己做;
    /// 该模块没有在跑的单时如实回执失败,不代答成功。
    CancelInstall { module: String },
    /// 检查百工自身有没有新版(C14;设置页「关于与更新」那一组)。
    CheckSelfUpdate,
    /// 数据迁移**只读预检**(C15 半条;设置页「数据目录」那一组)。
    /// 三步全只读:发现候选根 → 盘点 → 预检;搬家/转换/提交/回退**不在这一条**,
    /// 要机主批准(DECISIONS D1/§DATA_MIGRATION §4)。回执带一行话 + 明细行,
    /// 机器可读清单由装配根落 `state/migration-preflight.json`。
    MigrationPreflight,
    /// 开/关「长任务完成时发系统通知」(B12;落 `state/app.json`)。
    SetNotifyTerminal { on: bool },
    /// 开/关开机自启(A7;HKCU `...\Run` 只写自己那一个值名,不碰 HKLM)。
    SetAutostart { on: bool },

    // ── 托管三件套:35 模块共用(module 为路由键) ──
    Hosted {
        request_id: u64,
        module: String,
        call: HostedCommand,
    },

    // ── 方言:每模块超限才新增,路由到 Module::rpc ──
    Module {
        module: String,
        method: String,
        args: serde_json::Value,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

/// 托管模块通用操作面(对应 hanxi 每模块重复的 20+ 方法,收敛为 7)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostedCommand {
    /// 已装版本 + 可用版本合并视图(HostedConsole 数据)
    Overview,
    ListRemote,
    Install {
        version: Option<String>,
    },
    Uninstall {
        version: String,
    },
    /// **删除安装包缓存**(包渠道形态独有的第四个动词,与 `Uninstall` 两个动作两套文案)。
    ///
    /// 出处:hanxi `nanazip/service.go:207` 的 `RemoveCachedPackage` —— 通用装卸动词里
    /// 没有对应物,故在此单列一个**类型化**变体,不塞 stringly `arg`
    /// (与 `Uninstall{version}` 同形:宾语必须在场)。
    ///
    /// 语义边界(红线,`TASKS-NANAZIP §1/§7` 判据 5、`DECISIONS.md` D36/D40):
    /// - 只删 `versions/<module>/packages/<version>/` 那一份**原包缓存**,整目录 RemoveAll;
    /// - **绝不碰包注册** —— 系统里装没装、卸没卸不受影响,也不许"顺手"替用户卸载;
    ///   反向同理:`Uninstall` 绝不顺手删缓存(hanxi `service.go:166,348` 卸载后缓存保留);
    /// - `version` 是必填宾语:空串一律拒(删全部 = 猜宾语 = 假成功同族),幂等档由
    ///   执行面回 `false`(本来就没有那一份)而不是报删掉了。
    RemoveCache {
        version: String,
    },
    Start,
    Stop,
    Activate,
}

/// core → UI 事件(载荷 struct;mpsc broadcast,§2)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Event {
    /// 平台/方言命令回执(channel = 命令类别)。
    Reply { channel: String, json: String },
    /// 托管回执保留请求标识与操作类型，失败也走同一关联。
    HostedReply {
        request_id: u64,
        module: String,
        call: HostedCommand,
        reply: Reply,
    },
    /// 实例状态变化(徽标/按钮态)
    Instance {
        module: String,
        state: serde_json::Value,
    },
    /// 下载/解包进度(LogStream/ProgressButton 数据)
    Progress {
        request_id: u64,
        task: String,
        module: String,
        done: u64,
        total: u64,
        desc: String,
    },
    /// **引擎定出了要装哪个版本**(D45)。
    ///
    /// 为什么要单独一条:`Install { version: None }` 是"装最新"这一档 —— 版本号是引擎
    /// 在远端列表闸之后才算出来的(`bootstrap.rs` 的 `want_ver`),提交请求时界面手里没有。
    /// 于是版本行既显不出「下载中」,也就没有那颗取消钮(取消本身按模块走
    /// `Command::CancelInstall { module }`,不需要版本号,缺的只是"哪一行在动")。
    /// 进度事件不带版本号(那是"下了多少"的事实,不是"在下哪版"),所以这里发一条离散事实,
    /// 由泵记进页仓去标行。定不出版本的发射点不发这条,界面退化成不标行 —— 不谎报。
    InstallTarget {
        request_id: u64,
        module: String,
        version: String,
    },
    /// 日志流一行(frpc/托管 stdout;经 flow 批处理)
    LogLine {
        module: String,
        level: u8,
        line: String,
    },
    /// 更新雷达结果
    UpdateFound {
        module: String,
        from: String,
        to: String,
        pre: bool,
    },
    /// 模块自定义事件(方言页订阅)
    Module {
        module: String,
        name: String,
        payload: serde_json::Value,
    },
    /// 全局 toast/错误通道(迁移失败面板级报错的载体)
    Notice { level: u8, text: String },
    /// **收事件循环**:`Command::Quit` 的执行面。泵在 UI 线程收到后 `quit_event_loop`,
    /// 主函数随后的 `shutdown::orchestrate` 才是真退出(kill_tree → journal → 托盘收线程)。
    /// 为什么走事件面而不是在 dispatch 里直接退:`quit_event_loop` 必须在事件循环线程调用,
    /// 而 dispatch 跑在 tokio worker 上(档案 #16 同一族的线程归属问题)。
    Quit { force: bool },
}

/// 命令回执:同步返回体(区别于 Event 流)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reply(pub serde_json::Value);

impl Reply {
    pub fn ok<T: Serialize>(v: &T) -> Self {
        Reply(serde_json::to_value(v).unwrap_or(serde_json::Value::Null))
    }

    pub fn err(msg: impl std::fmt::Display) -> Self {
        Reply(serde_json::json!({ "error": msg.to_string() }))
    }

    pub fn is_err(&self) -> bool {
        self.0.get("error").is_some()
    }
}
