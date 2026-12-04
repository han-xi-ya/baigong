//! frpc 的版本面:GitHub 通道 fatedier/frp;多实例 + 外部实例分档。

use bg_artifact::spec::{
    AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout, PortableZip, ProcessRule,
    Quirks, QuitSignal, RadarPolicy, Residue, Source, SpawnFlags, Spec, UpdateRule,
};

use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "frpc",
    name_cn: "frp 联调",
    source: Source::Github {
        owner: "fatedier".into(),
        name: "frp".into(),
    },
    asset: AssetRule::PortableZip {
        pattern: "frp_*windows_amd64*.zip".into(),
    },
    layout: Layout {
        tree_prefix: "frp_".into(),
        anchor: "frpc.exe".into(),
        fallback: None,
        // hanxi frpc 只按锚点定位,不拒多件(包内 frps.exe/frpc.toml 不是托管判据),留空
        required: Vec::new(),
        // 包装目录靠 tree_prefix="frp_" 收割,收完 exe 在根;无"恒在根"硬判据实证 ⇒ false
        anchor_at_root: false,
    },
    process: ProcessRule {
        exe: "frpc.exe".into(),
        args: vec!["-c".into(), "frpc.toml".into()],
        window_class: None,
        window_title_like: None,
        mutex: None,
        messenger: None,
        data_relocate: None,
        // **无窗启动旗**:hanxi frpc/instance/child_windows.go:11-19 逐字为
        // `CREATE_NO_WINDOW = 0x08000000` + `STARTUPINFO{HideWindow: true}`
        // (原注「不为子进程分配新控制台窗口;HideWindow 让窗口保持隐藏」),
        // 与 has_main_window:false 是同一事实的两侧(声明侧 + 执行侧),必须一起填
        spawn_flags: SpawnFlags::CREATE_NO_WINDOW.union(SpawnFlags::HIDE_WINDOW),
        // **优雅停通道 = 无**:CLI 无顶层窗可投 WM_CLOSE、也无 stdin 机读通道
        // (对照 piik 靠 instance.go:285-291 的 env 键激活 stdin,frpc 全仓无此道)。
        // 保持默认 WindowClose 只是"投 0 个窗 → 不耗宽限 → 立即强杀"
        // (`bg-process::Guard::stop` 的投递计数门控),净效果与 Immediate 同;
        // 故这里如实留默认,不用枚举假装出一条不存在的优雅通道
        env: vec![],
        grace_ms: None,
        quit_signal: QuitSignal::WindowClose,
        ready_probe: None,
        settle_timeout_ms: None,
        // **detached_ok = false:四家里唯一无此道的一家**(airsnip/openidea/flclash/piik
        // 都有 GetFollowOnExit 开关链,见 bg-artifact/src/spec.rs::ProcessRule::detached_ok)
        // —— frpc 全模块 `Detached`/`FollowOnExit` 零命中,停止直接
        // `job.Terminate(1)`(兜底 `cmd.Process.Kill()`,`frpc/instance/instance.go:233-239`),
        // 语义就是"百工收口即终止";多实例的项目级生命周期由 service.go:402/462 的
        // Start/StopProject 管,不存在"独立活过宿主"的产品形态。
        detached_ok: false,
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec![],
    },
    // EXTERNAL_INSTANCES:frpc 常由用户自起,只唤不杀
    quirks: Quirks::EXTERNAL_INSTANCES,
    // ---- 以下为本轮能力声明(T-C),逐条注 hanxi 出处 ----
    // 模块级**无自有命令**:hanxi frpc 的动作面全在项目级(StartProject service.go:402、
    // StopProject :462、GetProjectLogs :497,前端 FrpcProjectsView.vue:321/:330 按项目调用),
    // 模块层没有"一键 X"动词可声明 —— 空列表即"命令钮槽不渲染"(T-A 判据),
    // 不是欠账:照 airsnip 那样硬凑一个模块级"启动"反而会绕过项目选择器。
    actions: vec![],
    // 无窗口可唤:启动子进程时 CREATE_NO_WINDOW + HideWindow 明确不给控制台窗
    // (frpc/instance/child_windows.go:11「CREATE_NO_WINDOW 不为子进程分配新控制台窗口;
    // HideWindow 让窗口保持隐藏」、:13 常量、:17-19 赋值),process 里 window_class/
    // window_title_like 也全为 None —— CLI 常驻型,唤窗无意义
    has_main_window: false,
    // **有** stdout 面:instance.go:167 StdoutPipe、:172 StderrPipe,:210 `go in.pump(run, stdout)`,
    // :7 包注释「实例进程的 stdout/stderr 汇入内存环形日志(保留最近 1000 行)」;
    // 出口是 service.go:92 emitInstanceLog 推流 + :497 GetProjectLogs 补历史。
    // 全仓只有本模块与 piik(instance.go:179,183)有这条面,日志区因此必须按能力渲染
    has_stdout_log: true,
    // 实例配置目录 = 百工数据根下 runtime\frpc:hanxi 侧 service.go:38「runDir 实例配置落盘目录
    // (RuntimeDir)」、:53 `filepath.Join(paths.RuntimeDir(), "frpc")`、
    // :137「OpenConfigDir 打开 frpc 实例配置目录(Hanxi RuntimeDir/frpc,各项目启动时生成的
    // TOML 落盘处)…frpc 为 CLI 托管无自有用户数据」;RuntimeDir 即数据根/runtime
    // (settings/paths.go:264)。故这里用 `%DATA_ROOT%` 记号而不是 `%APPDATA%`:
    // 它不是上游工具的配置,是百工侧产物目录(如实标出,免得 UI 把它当工具自己的配置吹)。
    // 另注:hanxi 前端并未接这个入口(FrpcProjectsView 无 OpenConfigDir 调用),后端 RPC 实证在案
    config_dir: "%DATA_ROOT%\\runtime\\frpc".into(),
    // version/downloader.go:20-21 `repoOwner = "fatedier"` / `repoName = "frp"`;
    // hanxi frpc 侧没有 RepositoryURL()(全仓 grep 无),仓库链接由百工从 owner/name 组装
    repo_url: "https://github.com/fatedier/frp".into(),
    // 无桌面快捷方式:hanxi frpc 未实现 —— service.go 方法清单里没有 CreateDesktopShortcut
    // (airsnip:672、openidea:590 都有,frpc 无),且它是"项目 + 配置文件"驱动,
    // 一个裸 exe 快捷方式跳不出任何项目语义。留空 = 入口不渲染
    shortcut_name: String::new(),
    // 便携解包通道:frp_*windows_amd64*.zip → 剥 `frp_` 前缀包装目录 → 锚点 frpc.exe
    // 落位 versions/frpc/<ver>/,卸载 = 删该目录(service.go:254 RemoveVersion);
    // 有进程托管面(JobObject 启停 + 多实例),安装期不碰系统故免提权
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 不退闲:隧道常驻是 frpc 的存在理由,闲退 = 把用户的内网穿透掐断;
    // hanxi frpc 全文无 `shouldIdleQuit`(实测零命中,对照 ccswitch service.go:32、
    // everything service.go:36 的 3 分钟阈值档 —— 那两类才有 After(180))
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // 无下限闸:hanxi frpc 无 minHostedVersion;frp 各版 CLI 参数稳定,
    // `-c frpc.toml` 的启动面没有"装了也起不来"的历史段
    min_version: None,
    // **退订雷达(按现状如实记)**:frpc 有远程版本列表(service.go:99 ListReleases),
    // 但全仓 `func (m *Module) CheckUpdate` 实现者清单里没有 frpc
    // (airsnip/module.go:115-119、openidea/module.go:103-106 都有)——
    // hanxi 从未给 frpc 接更新雷达。**这是缺席还是裁决,源码未置一词**:
    // 百工侧先照现状置 true(不点亮),若机主要求 frpc 追更再翻成 false 并补 UpdateChecker。
    // 这个位存在的理由正在这:`bg_app::radar::pick_update` 现在只认 `Source::None` 早退,
    // 不显式声明就会给 frpc 点亮一个 hanxi 并不有的红点。
    radar_opt_out: true,
    // **共享数据目录=false**:frpc 没有"上游自己的用户数据"可言
    // (hanxi service.go:137 原文「frpc 为 CLI 托管无自有用户数据,此目录即 Hanxi 侧
    // 全部可看数据」;TOML 由百工按项目生成落 `%DATA_ROOT%\runtime\frpc`,service.go:53)
    // ⇒ 接管与卸载都不会碰用户自装副本的配置文件(与 airsnip 的全局单文件正相反)
    data_dir_shared_with_upstream: false,
    // 空串 = 无告示可说:hanxi frpc 前端(FrpcProjectsView.vue)没有卸载附注串
    // (删项目走通用确认框,只报项目名),百工不许替它编一句
    uninstall_advisory: String::new(),
    // 空串,**这是如实的缺口、不是"无后果"**:停 frpc 实例确有外部可见后果
    // (穿透隧道断开、远端不再可达),但 hanxi 全仓只有 piik 实现了 QuitAdvisory
    // (piik/service.go:848-850「优雅停 = 当场断播」),frpc 侧零话术串可依。
    // 按纪律不编文案 ⇒ 留空;若机主要求提示,先由方言侧定稿话术再回填本字段
    quit_advisory: String::new(),
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "frpc",
    name_cn: "frp 联调",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["frp", "frpc", "内网穿透"],
    hidden: false,
    category: "network",
};
