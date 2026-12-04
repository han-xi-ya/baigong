//! openidea:GitHub 单仓库,stable 与 nightly 同仓(nightly = prerelease 标签
//! `v0.1.57-nightly.20261202.2` 形态)。仓库身份 2026-12-03 实证:
//! `api.github.com/repos/l0ng-ai/openidea` → HTTP 200;
//! 曾写的 `openidea-ide/openidea(-nightly)` 双双 404,已纠正。
//! 通道口径照 hanxi `version/remote.go:233-238`:下载列表 stable 与 nightly 同列,
//! **更新雷达只认 stable**,nightly 不普遍点亮(D11)。

use async_trait::async_trait;
use bg_artifact::spec::{
    AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout, Messenger, PortableZip,
    ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Source, Spec, ToolAction, UpdateRule,
};

use crate::registry::CatalogEntry;
use crate::trait_::{Module, ModuleKind};

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| Spec {
    id: "openidea",
    name_cn: "OpenIDEA",
    source: Source::Github {
        owner: "l0ng-ai".into(),
        name: "openidea".into(),
    },
    asset: AssetRule::PortableZip {
        pattern: "openidea*windows*x64*.zip".into(),
    },
    layout: Layout {
        tree_prefix: "openidea_".into(),
        anchor: "openidea.exe".into(),
        fallback: None,
        // hanxi openidea 只按锚点定位(EXE 双锚是 paseo 那条,不适用),留空;
        // IDE 包体量大,真要自检须按上游真实 zip 中央目录实测后再加(事故 #146)
        required: Vec::new(),
        // 包装目录靠 tree_prefix="openidea_" 收割 ⇒ 两档定位,无"恒在根"硬判据(airsnip
        // manager.go:382 同族语义),flclash 那条 anchor_at_root:true 不适用
        anchor_at_root: false,
    },
    process: ProcessRule {
        exe: "openidea.exe".into(),
        args: vec![],
        window_class: None,
        window_title_like: Some("OpenIDEA".into()),
        mutex: None,
        messenger: Some(Messenger::CopyData {
            message_base: 0x8000,
        }),
        data_relocate: None,
        // 监督面取默认:grace_ms None = 家族基准 2s(openidea/instance/instance.go:30,
        // 与 airsnip/flclash 同档);quit_signal WindowClose = 家族基准(自有主窗在场,
        // 投 WM_CLOSE 是真通道而非空转,与 has_main_window:true 自洽);
        // env 空(hanxi 无注入面)、spawn_flags 空集(有窗 IDE 不需要无窗旗)
        // **ready_probe 留 None = 现形状表达不了它的就绪判据,不是"GUI 无就绪面"**
        // (纠正早期稿的说法):`openidea/service.go:29` `readyTimeout = 20 * time.Second`
        // 「冷启动就绪上限(**单实例互斥体出现**)」→ `:452` `engine.WaitReady(readyTimeout)`
        // → `instance/instance.go:198-200`「WaitReady 阻塞等待 OpenIDEA 主实例就绪
        // (单实例互斥体出现)」;超时话术 service.go:457 还点名"请确认已安装 WebView2 Runtime"。
        // 即第三类因子:**句柄/互斥体在场**,既不是进程名也不是端口 LISTEN
        // (airsnip/flclash 是进程单因子,piik 才是进程 ∧ 端口双因子)。
        // TODO(契约轮):ReadyProbe 若要覆盖 openidea 这类模块,需增"mutex 在场"因子;
        // 本轮不加位(引擎侧尚无消费点),而 `ProcessRule::mutex` 已是该句柄的声明位——
        // 就绪判据可由 bg-process 从 mutex 直接推导,别在 ReadyProbe 里抄第二份名字。
        ready_probe: None,
        // **detached_ok = true**(纠正早期稿的 false:与源码不符)——
        // `openidea/service.go:449` `Start(... Detached: !s.store.GetFollowOnExit())`、
        // `:507` 仅开关为真才联动关、`:569-570 GetFollowOnExit`
        // 「返回"随 Hanxi 退出一起关闭"开关值(默认 false)」+ SetFollowOnExit(:576 一带)。
        // 即上游产品事实是"可以不随宿主关",spec 必须授权这条 Job 变体
        // (执行面 TASKS-PIIK.md §2 #11);airsnip/flclash 同形,frpc 是唯一无此道的一家。
        detached_ok: true,
        ..Default::default()
    },
    update: UpdateRule {
        radar: RadarPolicy::StableOnly,
        strip_suffixes: vec!["-windows-x64".into()],
    },
    quirks: Quirks::EXTERNAL_INSTANCES,
    // ---- 以下为本轮能力声明(T-C),逐条注 hanxi 出处 ----
    // 唯一模块级动词 = 唤窗:RPC `OpenWindow`(openidea/service.go:413),
    // 前端钮面 openidea.ts:79「🗔 打开窗口」(emoji 不带入)。
    // hanxi 侧它就是 control.primary(openidea.ts:6 注释「动词面:OpenWindow→control.primary」),
    // 本模块没有 airsnip 那种模块自有第二动作,故列表只有一项。
    // proof_class = `WindowAppears`:唤窗的成败判据就是"主窗可见/置前"——
    // service.go:424-442 的 external 与 running 两分支都以窗口为对象(信使 show+focus 回调),
    // 可对账,故不是 airsnip 贴图那种 `Unprovable`。
    // title_for 逐字取 openidea.ts:83 的三态分叉:
    //   running→「唤起窗口」/ starting→「启动中…」/ 其余→「启动 OpenIDEA 并打开窗口」
    actions: vec![ToolAction {
        id: "open_window".into(),
        label: "打开窗口".into(),
        proof_class: ProofClass::WindowAppears,
        title_for: vec![
            ("starting".into(), "启动中…".into()),
            ("running".into(), "唤起窗口".into()),
            ("stopped".into(), "启动 OpenIDEA 并打开窗口".into()),
        ],
        // scope 不写 = Module:唤窗作用于模块,不存在"某个版本的唤窗"
        ..Default::default()
    }],
    // **有**主窗口:service.go:409-412「OpenWindow 窗口唤起编排中枢:…external…插件回调
    // show+focus 外部主窗口;running 自有实例直接信使唤窗;stopped/failed…
    // (OpenIDEA 唯一启动语义即开窗)」;唤窗靠 CopyData 信使(process.messenger)+ 标题窗
    // (process.window_title_like="OpenIDEA",无固定类名)。与 airsnip 的"无主窗口"正相反
    has_main_window: true,
    // 无 stdout 面:hanxi 全仓 StdoutPipe 只出现在 frpc(instance.go:167,172)与
    // piik(instance.go:179,183),openidea/instance 没有任何输出管道 —— 日志区不渲染
    has_stdout_log: false,
    // %APPDATA%\ai.l0ng.openidea:instance/config.go:30「appDirName 上游数据/配置目录名
    // (%APPDATA%\ai.l0ng.openidea = tauri identifier)」、:31 `appDirName = "ai.l0ng.openidea"`、
    // :43「ConfigDir … %APPDATA%\ai.l0ng.openidea；空串 = 环境无 APPDATA」;
    // service.go:382 OpenConfigDir 消费;前端 openidea.ts:148-149「🗂 数据目录」同目标,
    // :104 运行话术也点名"配置与扩展数据存于 %APPDATA%\ai.l0ng.openidea,跨版本共享"
    // —— 与安装位置无关,升级/卸载都不动它
    config_dir: "%APPDATA%\\ai.l0ng.openidea".into(),
    // version/remote.go:28-29 repoOwner="l0ng-ai"/repoName="openidea" + :56 RepoURL();
    // 仓库身份 2026-12-03 已实证(见本文件头注),曾写的 openidea-ide/* 双双 404 已纠正
    repo_url: "https://github.com/l0ng-ai/openidea".into(),
    // service.go:600 `CreateDesktopShortcut("OpenIDEA", exe, filepath.Dir(exe))`
    // (函数体起于 :590,前端入口 openidea.ts:141-145 shortcut.create)
    shortcut_name: "OpenIDEA".into(),
    // 便携解包通道:openidea*windows*x64*.zip(上游 OpenIDEA_.._windows_x64_portable.zip,
    // 见 openidea.ts:120-121 metaHints)→ 剥 `openidea_` 前缀 → 锚点 openidea.exe 落位
    // versions/openidea/<ver>/,卸载 = 删该目录(service.go:295 RemoveVersion),
    // 数据恒留 %APPDATA%(config.go:23「shared 数据模式(机主拍板)…共用 %APPDATA%\ai.l0ng.openidea」)
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 不退闲:docs/refactor/MODULES.md:34 对 openidea 的能力面原文就写着「无空闲结束」,
    // hanxi 侧 openidea 全文无 `shouldIdleQuit`(实测零命中)—— IDE 会话中有编辑未落盘,
    // 闲退是事故源。判据位随之留 false
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // 无下限闸:hanxi openidea 无 minHostedVersion;stable/nightly 两族 tag 全收,
    // 没有 piik 那种"早期版本没有机读通道所以装了也起不来"的功能断层
    min_version: None,
    // **进雷达**:openidea 实现 `extapi.UpdateChecker`(module.go:103-106),
    // 且雷达口径是 stable-only —— nightly 入列但不普遍点亮(task 书头注 + remote.go:233-238)
    radar_opt_out: false,
    // **共享数据目录=true**:instance/config.go:22-25「shared 数据模式(机主拍板)…
    // 托管实例与机主日常实例共用 %APPDATA%\ai.l0ng.openidea,接管同样作用于外部实例
    // 读取的同一份 settings.toml」;前端运行话术同调(openidea.ts:104「配置与扩展数据
    // 存于 %APPDATA%\ai.l0ng.openidea,跨版本共享」)
    data_dir_shared_with_upstream: true,
    // 卸载确认框附注,取自 hanxi 串(openidea.ts:47 description 后半句):
    // 「该版本隔离目录将被删除,不可恢复。（你的 OpenIDEA 配置在
    //  %APPDATA%\ai.l0ng.openidea,与安装位置无关,不受影响）」——
    // 与 residue=DirOnly 配套:删的是托管目录,数据与安装位置无关
    uninstall_advisory: "你的 OpenIDEA 配置在 %APPDATA%\\ai.l0ng.openidea,与安装位置无关,不受影响"
        .into(),
    // 空串:IDE 退出只影响自己,hanxi 无 QuitAdvisory(全仓唯一实现者是 piik,
    // piik/service.go:848-850)。external 档那句「外部实例请在 OpenIDEA 内自行退出」
    // (openidea.ts:88-92)属**分态话术**,由方言层按 external 分档派生,不占本字段
    quit_advisory: String::new(),
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "openidea",
    name_cn: "OpenIDEA",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["idea", "openidea", "编特"],
    hidden: false,
    category: "developer",
};

#[derive(Default)]
pub struct OpenIdea;

#[async_trait]
impl Module for OpenIdea {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Hosted
    }
    fn spec(&self) -> Option<&'static Spec> {
        Some(&SPEC)
    }
}

crate::register_module!(ENTRY, OpenIdea);
