//! flclash:GitHub chen08209/FlClash(FlClash 代理客户端),标准便携 zip 托管。
//! 唯一纳管资产形态 `FlClash-<ver>-windows-amd64.zip`(Flutter 自包含便携包,解压即用);
//! android apk / linux deb-rpm / macos dmg / arm64 zip / setup.exe 被后缀闸天然排除
//! (hanxi `version/remote.go:46-48`、`version/models.go:13-15`、`version/manager.go:31-33`)。
//! 全程无安装器、无系统 API、无提权(hanxi 模块内 grep registry/runas 零命中,报告 §4)。
//!
//! 上游版本号在**资产名**里而不在 tag 语义里:tag 带 v(`v0.8.96`)、资产名不带
//! (`FlClash-0.8.96-windows-amd64.zip`),两者去 v 后全等是收录闸门
//! (hanxi `version/remote.go:49,51-52,175-184`)。百工引擎 `fetch::parse_releases_body`
//! 取 `tag.trim_start_matches('v')` 为版本(bg-artifact/src/fetch.rs:210),
//! `AssetRule::pick` 再要求该版本出现在资产名里 —— 组合即"tag 去 v == 资产版本"的
//! 包含向表达;全等向的锚点判据现有 Spec 表达不了,见下方 TODO。

use bg_artifact::spec::{
    AssetRule, InstallChannel, Layout, PortableZip, ProcessRule, Quirks, RadarPolicy, Source, Spec, ToolAction,
    UpdateRule,
};

use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "flclash",
    // 展示名照 hanxi 模块清单 `internal/modules/flclash/module.go:40`
    name_cn: "FlClash 代理",
    // GitHub Releases API,per_page=60(hanxi version/remote.go:24-26;API 面在引擎
    // bg-artifact/src/fetch.rs,镜像回退/缓存是引擎通用面,模块不重复)
    source: Source::Github {
        owner: "chen08209".into(),
        name: "FlClash".into(),
    },
    // 唯一纳管形态(hanxi version/remote.go:46-49 的锚定正则
    // `^flclash-([0-9]+(?:\.[0-9]+)+)-windows-amd64\.zip$`,glob 化表达)。
    // TODO(SpecCapabilities): 现有 AssetRule 表达不了 hanxi remote.go:49,51-52,175-184 的
    //   完整判据 —— ①版本段必须是从资产名捕获组切出的 2~4 段**纯数字**(plainVersionRe 规整),
    //   ②与 tag 去 v 后**全等**而非包含。glob `flclash-*-windows-amd64.zip` + pick 的
    //   contains(version) 会放行边界噪声名(如 `FlClash-0.8.96beta-windows-amd64.zip`)。
    //   最小引擎改动建议:`AssetRule::PortableZip` 增可选 `anchored_version: Option<(String, String)>`
    //   (版本段前/后定界符,flclash 取 ("flclash-", "-windows-amd64")),pick 在现判据后
    //   追加「name[prefix.len() .. name.len()-suffix.len()] 全等 version 且点分纯数字」。
    //   引擎未扩前,本 spec 以 glob+contains 为准(实测上游从无非纯数字版本段,误放行为零)。
    asset: AssetRule::PortableZip {
        pattern: "flclash-*-windows-amd64.zip".into(),
    },
    layout: Layout {
        // 目录形状 `<versions根>/flclash_<version>`(hanxi version/manager.go:26-30);
        // 导入兜底形态 `flclash_imported-<tag>`(manager.go:372)同前缀,一并被过滤器收纳。
        tree_prefix: "flclash_".into(),
        // 锚点 exe 必须在版本目录**根部**:hanxi checkLayout 直接 stat staging/FlClash.exe,
        // 遇包装目录即判无效丢弃 staging(manager.go:23,301-313)——不配 fallback 剥层。
        anchor: "FlClash.exe".into(),
        fallback: None,
    },
    process: ProcessRule {
        // exe 名 = 进程名唯一稳定标识(hanxi instance/probe_windows.go:14、manager.go:23)
        exe: "FlClash.exe".into(),
        // 启动参数生产恒无参:无参即开主窗口+驻托盘,FlClash 无后台启动 CLI
        // (hanxi instance/instance.go:78-81,127;工作目录锁 exe 目录由引擎保证)
        args: vec![],
        // 不按类名/标题寻窗:Flutter 进程内注册类名不可预测(hanxi instance/instance.go:99-101)。
        // 唤窗执行面 = bg-win32::window::focus_for_pid(EnumWindows 按 PID 过滤"可见+标题非空"
        // → IsIconic 则 SW_RESTORE → 置前),逐字对应 hanxi instance/close_windows.go:33-43 +
        // platform/windows/winfocus_windows.go:79-120;判据表见本目录 mod.rs。
        window_class: None,
        window_title_like: None,
        // 单实例 = %APPDATA% 数据目录 lock 文件的文件锁(lib/common/lock.dart 实证),
        // **无命名互斥体可 OpenMutex**;竞败第二实例直接 exit(0),不唤窗不转发
        // (hanxi instance/messenger.go:5-12、version/models.go:21)。
        mutex: None,
        // 信使**刻意不接入**:spawnMessenger 拉起同路径第二实例只会触发文件锁自退,零窗口动作
        // ——与 markeron/ccswitch 的 WM_COPYDATA 语义根本不同(hanxi messenger.go:1-21,26-38;
        // 生产唤窗三分叉全走 PID 直唤,service.go:395-448)。百工侧 messenger=None 即封死该路径。
        messenger: None,
        // 数据不改道:配置与上游完全共享,见 Spec::config_dir 注释(hanxi service.go:33-42)
        data_relocate: None,
    },
    update: UpdateRule {
        // stable-only:远程取列表第一个 !IsPre 条目为最新稳定版,预发布通道不点亮信号
        // (hanxi version/check_update.go:21-37);pre 直取 GitHub prerelease 布尔字段,
        // 不解析版本后缀(remote.go:55-60,168-170)。
        radar: RadarPolicy::StableOnly,
        // 版本串无噪声需剔除:flclash 版本即纯数字点分,`v` 前缀已由引擎 fetch.rs:210
        // trim_start_matches('v') 剥掉(hanxi check_update.go:44 的 TrimPrefix 是同效本底防御)
        strip_suffixes: vec![],
    },
    // EXTERNAL_INSTANCES:托管版与用户自装 FlClash 同一份数据+同一把文件锁,启动前必须
    // 外部甄别(否则新进程命中锁秒退被误判启动失败,hanxi instance.go:16-26,275-292 五态、
    // service.go:94-113 进程名枚举 5s 轮询;external 态 Quit 不越权强杀)。
    // SINGLE_INSTANCE_GLOBAL:全局一实例(文件锁域=%APPDATA% 用户目录)。**与 airsnip 的
    // 差异**:竞败方不自灭交接指令而是直接 exit(0)(messenger.go:5-12),所以"再启动"
    // 在 flclash 上不是唤窗通道 —— 唤窗只允许 PID 直唤(mod.rs 方言判据)。
    // 无 ELEVATE:普通权限 CreateProcess 即可,模块内无 UAC/runas 代码(报告 §4)。
    quirks: Quirks::EXTERNAL_INSTANCES.union(Quirks::SINGLE_INSTANCE_GLOBAL),
    // hanxi 无 spec.actions 声明面(钮/方法散在 service 层),以下 id 取其实证方法名;
    // 启停/唤窗/设使用/卸载/打开位置是引擎通用面,不进模块动作表。
    actions: vec![
        // service.go:371-384 打开 %APPDATA%\com.follow\clash(未创建时给报错文案)
        ToolAction { id: "open_config_dir".into(), label: "打开数据目录".into() },
        // service.go:336-357 导入本机已有 FlClash 目录(黑名单整搬,版本取 PE FileVersion,
        // 失败退 imported-<sha256前12> 内容哈希,manager.go:369-427)
        ToolAction { id: "import_local".into(), label: "导入本机 FlClash".into() },
        // service.go:542-552 桌面快捷方式,名称固定
        ToolAction { id: "create_shortcut".into(), label: "桌面快捷方式".into() },
        // service.go:556-573 打开上游仓库页
        ToolAction { id: "open_repo".into(), label: "上游仓库".into() },
    ],
    // 有自有主窗口:订阅/节点配置全部在 FlClash 窗内完成,百工不内嵌操作面
    // (hanxi module.go:15-16 模块注释明言)
    has_main_window: true,
    // stdout 日志面:hanxi 未实现(GUI 子系统程序,全模块无日志采集代码)——如实 false,
    // 日志区按能力渲染(bg-artifact/src/spec.rs 对 has_stdout_log 的同款纪律)。
    has_stdout_log: false,
    // 配置目录 = %APPDATA%\com.follow\clash:path_provider 按 exe PE 版本信息拼
    // %APPDATA%\<CompanyName>\<ProductName>,上游 Runner.rc 实证 CompanyName=com.follow、
    // ProductName=clash(hanxi service.go:33-35 常量 + :371-384 解析;直觉路径
    // %APPDATA%\FlClash **不存在**,docs/TROUBLESHOOTING.md:750-767 #28 含 FlClash.lock 印证)。
    // 与上游完全共享、跨版本共享:卸载绝不清它(见 mod.rs uninstall.policy)。
    config_dir: "%APPDATA%\\com.follow\\clash".into(),
    repo_url: "https://github.com/chen08209/FlClash".into(),
    // hanxi CreateDesktopShortcut 调用点字面量 "FlClash"(service.go:542-552)
    shortcut_name: "FlClash".into(),
    // 便携 zip 解包落位,无安装器/注册表/服务/自启写入(报告 §2/§4 全目录 grep 零命中);
    // 卸载 = 只删版本目录(Tree.Remove rename 隔离,hanxi manager.go:264-270 +
    // packages/go/artifact/tree.go:344-346),与 Package 通道无涉。
    install_channel: InstallChannel::PortableZip(PortableZip::default()),
    // package_identity:MSIX 预留,flclash 无涉(默认全空)
    ..Default::default()
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "flclash",
    name_cn: "FlClash 代理",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["flclash", "clash", "代理", "pental", "daili"],
    hidden: false,
    category: "network",
};
