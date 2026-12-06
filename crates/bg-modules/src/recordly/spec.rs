//! recordly(开源录屏工具 Recordly)的声明面 —— 托管家族**第一件 NSIS 在线安装器形态**
//! (`InstallChannel::Nsis` 的首家实证用户;引擎通道结构体自设计起就以本家为原型,
//! 字段注逐条引 hanxi 行号,`bg-artifact/src/spec.rs` Nsis 段)。
//!
//! **实证基线(2026-12-07 重跑,`../hanxi/internal/modules/recordly/` 逐文件读 +
//! GitHub API 实测;数值单源在 `facts.rs`)**:
//! - **装法**:上游 Windows 只发 electron-builder NSIS 在线安装器,`/S /D=<目录>`
//!   静默装(hanxi `nsis_windows.go:33/:52`;两条反直觉硬约束——`/D=` 恒末位、
//!   整体不加引号——照抄 :35-37 原注);百工执行面已接线
//!   (`bg-app::bootstrap::install_nsis` + `bg_win32::nsis`,argv 形状闸同文件);
//! - **单版本目录**:oneClick 按 HKCU 卸载注册表连带静默卸载上一安装
//!   (`manager.go:30-33`),托管收敛为固定 `versions/recordly` 覆盖式单目录
//!   ⇒ `single_version_dir: true` + 外部安装卫兵(`nsis_windows.go:39-42/:94-131`);
//!   **百工差异(如实登记,不粉饰)**:装配根在该形态下**不覆盖重装**——重装 =
//!   先走卸载链(带运行中保护)再装(`bootstrap.rs` install_nsis 尾注),
//!   hanxi 的"切版本 = 覆盖重装"在百工今天要走两步;
//! - **裸名拦路石**:资产名 `Recordly-windows-x64.exe` 实测 49/49 版一字不差、
//!   **没有版本段**(`facts::INSTALLER_ASSET_MEASURED`),而 `AssetRule::pick` 的
//!   版本段硬门只对 `PortableZipBareName`/`MsixConstAsset` 开口
//!   (`bg-artifact/src/spec.rs` pick 注)⇒ **远程下载链今天必回「无匹配资产」**,
//!   本地导入链不经 pick、是唯一能把东西装进托管根的通路(同 piik 单遍时代的
//!   拦路石 2,修法在引擎侧给 NSIS 开裸名档,见交付 R 条目)。
//!   hanxi 列表闸「无 win-x64 exe 资产/无官方摘要不入列」的实证账在
//!   `remote.go:214-224`;空壳 tag 铁律 `remote.go:199-201`。
//! - **双通道**:stable/beta 同仓同一枚恒定资产名,分流在 tag 后缀 + prerelease 旗
//!   两层(hanxi `remote.go:55-57/:138/:229`)。本家用 `Source::Github` 单源全量 +
//!   `update.radar = StableOnly`,**不用 `Source::Channels`**——fetch 层对它明写
//!   「未接线(暂无模块使用)」(`bg-artifact/src/fetch.rs:298-305`),填了版本表
//!   当场取不到列表(同 bcu/spec.rs:65 的裁决先例)。
//! - **顶层 `tag_glob` 必须留 `None`**:该闸"只留非预发布 ∧ 过 glob"
//!   (`bg-artifact/src/spec.rs` tag_glob 注),填任何值都会把 beta 通道整条杀掉
//!   ——与目录册「双通道版本管理」(catalog.go:465)正面冲突;
//! - **`require_official_digest: true`**:照 hanxi 列表闸「无官方摘要不入列表」
//!   (`remote.go:221-224`;2026-12-07 实测 exe 资产 49/49 带 digest,与现状零差,
//!   但档位必须按 hanxi 口径声明)。粒度差如实记:hanxi 核**安装器资产**的摘要,
//!   引擎核**任一资产**(`fetch::list_verdict` 注),今天同集合放行(全 release 的
//!   资产都带 sha256,实测)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, Nsis, NsisUninstall, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy,
    Residue, Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-07 列表闸两枚声明位(§6.7 第 8/9 条):形状闸**刻意留 None**(填了
    // 就杀光 beta 通道,见判据 beta_rows_stay_in_list_and_digestless_rows_drop);
    // 摘要闸**刻意置 true**(hanxi「无官方摘要不入列表」口径,remote.go:221-224)。
    tag_glob: None,
    require_official_digest: true,
        id: "recordly",
        // 展示名照 hanxi 两处同值:catalog.go:464 `Name: "Recordly"` 与
        // module.go:42 `Info().Name`(ccswitch 同判据;Nav Title「Recordly 录屏」
        // 是导航面另一档字面量,不拿来当展示名)。
        name_cn: facts::CATALOG_NAME,
        // ── 来源 ──
        // GitHub 单仓(hanxi version/remote.go:24-25;双通道靠 IsPre 标记分流,
        // 缓存恒存全量 remote.go:138)。Channels 档不可用:fetch 层未接线,
        // 见本文件头注。
        source: Source::Github {
            owner: facts::REPO_OWNER.into(),
            name: facts::REPO_NAME.into(),
        },
        // ── 资产形制 ──
        // **无星号精确名 = 全等档**(glob_match 无 `*` 即大小写不敏感全等,
        // bg-artifact/spec.rs:270-279),与 hanxi `strings.EqualFold` 的匹配判据同形
        // (remote.go:131)。实测 49/49 版同名(`facts::INSTALLER_ASSET_MEASURED`),
        // 名字里没有版本段 ⇒ 单遍时代 pick 恒回「无匹配资产」,远程链只剩本地导入一条路。
        // **2026-12-07 主会话办结**:走 `AssetRule::NsisBareName`(两遍档,纪律与 piik 那档逐条
        // 相同 —— 第一遍硬门一位不松、第二遍只在无通配符精确名上走)。本家 pattern 是精确名
        // `Recordly-windows-x64.exe`(无 `*`/`?`)⇒ 落在允许兜底的那一侧。
        // 同名并列的 `.exe.blockmap`/`-windows-x64.zip`/dmg/AppImage/yml 全矩阵
        // 逐名核对仍选不中(`facts::MEASURED_ASSET_MATRIX` 18 枚,判据钉在 tests)。
        asset: AssetRule::NsisBareName {
            pattern: facts::INSTALLER_ASSET_MEASURED.into(),
        },
        layout: Layout {
            // 百工账本目录名 = `recordly_<版本>`(装配根 NSIS 通路的落位事实:
            // install_nsis 经 place_via_channel 把锚点根提升成正式版本目录,
            // bootstrap.rs install_nsis 段)。hanxi 侧是固定 `versions/recordly`
            // 单目录(manager.go:25/:78)——两账的映射与"重装需先卸"登记在头注。
            tree_prefix: "recordly_".into(),
            // 锚点即主 exe(hanxi manager.go:23 exeName;ListInstalled 的已装真相
            // 就是 stat 它非空普通文件 :97-102)。
            anchor: facts::EXE_NAME.into(),
            fallback: None,
            // **拒装必含件 = 锚点之外这一条**:Electron 主包 `resources/app.asar`
            // (hanxi manager.go:24 `asarRelPath` + :311-318 `layoutCheck` 双锚:
            // 「exe 非空 + Electron 主包存在」;ListInstalled 同闸 :103-104)。
            // 只有两条是 hanxi 实证的拒装面;快捷方式/账本文件**不是**闸
            // (事故 #146 纪律:必含件只信上游真实包实测,不照实现反推)。
            required: vec![facts::ASAR_REL_PATH.into()],
            // NSIS 装完的 Electron 布局恒在 InstallLocation 根(实测包形制即
            // Recordly.exe 与 resources/ 平铺根,hanxi layoutCheck 直接
            // `os.Stat(dir/Recordly.exe)` 从不回看子包层)⇒ 锚点在本体,不许剥壳。
            anchor_at_root: true,
        },
        process: ProcessRule {
            exe: facts::EXE_NAME.into(),
            // **无参拉起是唯一启动语义**(hanxi instance/instance.go:127-129 原注
            // 「Recordly 无后台启动 CLI,唯一启动语义即无参拉起 → 主窗口显示」;
            // service.go:479-486 冷启动分支 StartOptions 只带 Version/Exe/Env/Detached,
            // 无 Args 面)。
            args: vec![],
            // **只注入这一枚**:上游官方开关,阻断 electron-updater 的
            // quitAndInstall 覆写托管目录(hanxi service.go:39-41 原注「updater.ts
            // 实证」;注入点 service.go:479-485 冷启动分支,落 instance.go:151 Env 通道;
            // 引擎执行面 bg-process/src/guard.rs:392 `env: self.rule.env.clone()`
            // 追加式已接线)。信使进程**不注入**——拿不到锁即退,不进主流程
            // (messenger.go:21-22 原注),那是启动链的分档细节,不进 spec。
            env: vec![(
                facts::DISABLE_UPDATE_ENV_KEY.into(),
                facts::DISABLE_UPDATE_ENV_VALUE.into(),
            )],
            // 类名/标题**都不填**:Electron 的窗口类名是 Chromium 通用的
            // **Chrome_WidgetWin_1**,与一切 Chromium 应用共享,**按它寻窗会误伤用户
            // 浏览器窗**(hanxi probe_windows.go:44-46 原注、close_windows.go:22-33
            // 事故点名 #148)。窗面判据恒为「进程名 Recordly.exe ∧ 可见+标题非空顶层窗」
            // (probe_windows.go:42-43),标题值上游不固定 ⇒ 无可声明的字符串。
            window_class: None,
            window_title_like: None,
            // **互斥体:无**。Electron 单实例锁按 userData 派生、无可依赖的固定
            // 命名 mutex(hanxi prober.go:7-9 原注「进程名+窗口是唯一可靠信号,
            // paseo 同族」)。
            mutex: None,
            // **第二实例即信使**:同 exe 再拉一个,上游 single-instance 回调把
            // second-instance 事件转给主实例并 show+moveTop+focus,信使自退
            // (hanxi messenger.go:7-15、instance.go:156-159;与 openidea 同一
            // 机制同一档形制,百工侧 `Messenger::SecondInstance`)。
            // 生命周期红线同 openidea:不经 Guard、不进 Job、Start 后即 Release。
            messenger: Some(Messenger::SecondInstance),
            // **数据不改道**:配置与录像恒在 `%APPDATA%\Recordly`(hanxi
            // service.go:46-47 `dataDirName` 原注、manager.go:391-394「数据恒在
            // userData,与 exe 位置无关」)——托管/外部实例读**同一份**,
            // 共享事实由顶层 `data_dir_shared_with_upstream: true` 承载;
            // 没有"重定向前的落点→托管落点"的迁移面,DataRelocate 无物可表。
            data_relocate: None,
            // **3000ms**:hanxi instance/instance.go:31 `closeGracePeriod`
            // (「Electron 关闭要跑 before-quit 清理:杀采集子进程、还原光标、
            // 收导出流,比原生应用慢一档」)。引擎档位谱 3000 档点名 recordly:31,
            // 自钉与留默认是两回事——本家默认 2000,必须显式填。
            grace_ms: Some(facts::CLOSE_GRACE_MS),
            // **就绪判据留 None = 现形状装不下,不是没有就绪面**:本家的就绪信号是
            // **主窗口在场**(hanxi service.go:33 readyTimeout 原注「Electron 主窗口
            // 出现」、:487 WaitReady、probe_windows.go:30-55 的 150ms 轮询),
            // 而 ReadyProbe 只有进程名 ∧ 端口两类因子(rufus 的"句柄因子"同判据,
            // bg-artifact spec.rs ReadyProbe 注)。"进程在场"在本家是**假就绪**:
            // 主进程先于窗口存在且 Electron 首启慢,这正是 hanxi 把上限放宽到 30s 的理由。
            ready_probe: None,
            // WM_CLOSE 是唯一优雅通道:上游 Windows **无托盘**(shouldUseTray 仅
            // Linux,close_windows.go:36-38 实证)、无 CLI 退出信使(prober.go:29-30),
            // 主窗口关闭 → window-all-closed → app.quit;投递只认自有 PID
            // (close_windows.go:42-58),宽限耗尽 Job 整树强杀兜底(instance.go:167-178)。
            quit_signal: QuitSignal::WindowClose,
            // 无 stdin/stdout 面,强杀后无另设收口预算(与 rufus/openidea 同档)。
            settle_timeout_ms: None,
            // 「随宿主退出」开关实证齐备:hanxi store.go:22 followOnExit **默认 false**
            // (「独立运行,不随 Hanxi 退出」)、service.go:484 `Detached: !GetFollowOnExit()`、
            // :533-546 shutdown「联动开启才杀;关闭则 Job 已解除 kill-on-close」。
            // 本位是授权位(rufus/piik 同纪律):true = 允许百工按开关走 detached 变体。
            detached_ok: true,
            // **空集 = 刻意不干预窗口**:Recordly 是 GUI 子系统 Electron 程序,
            // 无控制台可闪、主窗即交付面,加隐藏旗与上游行为对不上(hanxi
            // messenger.go:16-18 同款「零 fork 承诺」论证;instance.go:65 Detached
            // 注仅涉 Job 变体,不涉窗口旗)。
            spawn_flags: SpawnFlags::empty(),
        },
        update: UpdateRule {
            // **只认 stable**(hanxi check_update.go:20-21 原文「预发布通道(IsPre)
            // 不参与更新判定……beta 追新不该给用户普遍点亮信号」+ :26-35 取
            // ListRemote(false) 首个非预发布;实测稳定头 v1.4.0,
            // `facts::MEASURED_STABLE_HEAD`)。
            radar: RadarPolicy::StableOnly,
            // 无噪声后缀可剔:tag 原文带 v、目录名去 v 由引擎统一处理
            // (hanxi manager.go:204-206 安装目录记 vX.Y.Z 于 hanxi-meta,同族口径)。
            strip_suffixes: vec![],
        },
        // ── 怪癖位 ──
        // **EXTERNAL_INSTANCES 置位**:五态词表 + 5s 专职轮询(hanxi
        // instance/instance.go:18-24、service.go:34/:105-140);OpenWindow 的
        // external 分档唤外部窗(service.go:459-467)、Quit 对 external 不越权
        // (service.go:509-511)、Remove/Import 见外部实例即拒(service.go:375-377/:390-392)。
        // **不置 SINGLE_INSTANCE_GLOBAL**:无可探测的命名互斥体(见 process.mutex 注,
        // Electron 锁按 userData 派生,与 openidea 的 tauri 命名锁不同族)。
        // **不置 ELEVATE**:HKCU per-user 安装(卫兵开 CURRENT_USER,nsis_windows.go:98)、
        // 上游无提权面;1223 话术管的是**安装器弹 UAC 被取消**的残余场(electron-builder
        // oneClick 正常场不提权),不是运行期清单要求管理员。
        // **不置 DATA_RELOCATE / HIDDEN_DEFAULT / NO_KILL_ON_EXIT**:不改道(见
        // data_relocate 注)、在册页默认可见(catalog.go:463-475)、Job KILL_ON_JOB_CLOSE
        // 恒在仅随 Detached 开关解除退出联动(service.go:12-13、prober.go:21-23)。
        quirks: Quirks::EXTERNAL_INSTANCES,
        // ── 动作面 ──(通用启停是泵的类型化入口,不进声明;逐条给 hanxi 出处与 served 判据)
        actions: vec![
            // **打开窗口 = 本家第一动词**:hanxi OpenWindow 编排中枢
            // (service.go:443-497:starting 分档不二次拉起防竞速、external 信使唤外部窗、
            // running 信使唤自有窗、stopped/failed 无参冷启动 + WaitReady(30s))。
            // 引擎等价面:HostedCommand::{Start,Activate} 类型化入口 +
            // Guard 的 SecondInstance 唤窗(与 openidea 同形);
            // served 默认 Wired(泵.rs:1143-1145 同 rufus 判据)。
            ToolAction {
                id: "open_window".into(),
                label: "打开窗口".into(),
                // 送达对账 = 窗真在:冷启动判据链即「等到主窗口出现」
                // (hanxi service.go:487-494),running/external 唤窗的目标也是窗
                // ⇒ WindowAppears(与 rufus/openidea 同类)。
                proof_class: ProofClass::WindowAppears,
                scope: ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    (
                        "starting".into(),
                        "Recordly 正在启动中,请稍候(此刻再拉会撞上游单实例锁产生竞速)".into(),
                    ), // service.go:455-458 回执原语义
                    (
                        "running".into(),
                        "唤起 Recordly 窗口(信使=同 exe 二次拉起,上游单实例回调转交后自退,不会多开)".into(),
                    ), // service.go:470-473
                    (
                        "external".into(),
                        "唤起外部运行中的 Recordly 窗口(你自己启动的那一份;百工只唤窗,不接管也不终止它)".into(),
                    ), // service.go:465-467 回执「已唤起外部运行中的 Recordly 窗口」
                    (
                        "stopped".into(),
                        "启动 Recordly 并显示主窗口(无参拉起是唯一启动语义;首启 Electron 慢,上限 30 秒)".into(),
                    ), // service.go:475-496 + readyTimeout 原注
                    (
                        "absent".into(),
                        "尚未安装 Recordly,请先在线安装或导入本地副本".into(),
                    ), // service.go:554 拒语原句骨架
                ],
            },
            // ── 结束外部实例(平台级强杀钮,D23)──
            // 出场判据成立:EXTERNAL_INSTANCES 已置 + process.exe 有值;
            // 本家有窗通道(has_main_window=true)⇒ 先礼后兵话术是真话
            // (引擎只对自有 PID 的窗投优雅档:terminate_action.rs has_window_channel
            // 与 ui_navigation terminate 闸同判据;hanxi 的 Quit 对 external 刻意
            // 不越权,service.go:509-511,这颗钮是百工新增的显式用户动作)。
            ToolAction {
                id: "terminate_external".into(),
                label: "结束外部实例".into(),
                proof_class: ProofClass::SyncReceipt,
                served: ActionSupport::Wired,
                // scope 不写 = Module:宾语是"场上那个外部实例",与装了哪个版本无关
                title_for: vec![
                    (
                        "external".into(),
                        "结束你自己启动的 Recordly 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID),默认先请它自行退出、宽限耗尽才强杀;它若在录制,终止会中断录制现场,确认框会一并提示。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个;它的渲染/GPU/采集 helper 属于子进程树,子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                    ),
                    ("running".into(), "这是百工自己启动的 Recordly 实例,请用「退出」;这颗钮只针对你自己启动的外部实例".into()),
                    ("starting".into(), "百工自己的 Recordly 实例正在启动;这颗钮只针对你自己启动的外部实例".into()),
                    ("quitting".into(), "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into()),
                    ("stopped".into(), "现在没检测到 Recordly 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into()),
                    ("absent".into(), "这一页报的是未安装,没探测到 Recordly 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into()),
                    ("unconfirmed".into(), "Recordly 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into()),
                    ("failed".into(), "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into()),
                ],
                ..Default::default()
            },
            // ── 导入本地整套(hanxi 一等动词:manager.go:388-441 ImportLocal)──
            // **只支持整套 Electron 目录,不支持裸安装器**(oneClick 静默装会按
            // 注册表连带卸载其他安装位置,导入语义下不可控, 
            // manager.go:391-393 原注)。引擎面 importctl::import 已接线
            // (bootstrap.rs:663 臂,同 piik 判据);运行中/外部实例在场即拒
            // (hanxi service.go:390-392,引擎写盘前守 live_instance 同判据)。
            ToolAction {
                id: "import_local".into(),
                label: "导入本地整套".into(),
                proof_class: ProofClass::SyncReceipt,
                scope: ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    ("absent".into(), "收纳本机已有的 Recordly 安装目录(整套 Electron 目录:Recordly.exe + resources/app.asar 缺任一即整包拒收,点名缺哪条;裸 NSIS 安装器不收)".into()),
                    ("stopped".into(), "把本机已有的 Recordly 安装目录整套搬入托管位置;配置与录像在 %APPDATA%\\Recordly,与导入无关,不动也不带".into()),
                    ("running".into(), "Recordly 正在运行,请先退出再导入(Windows 下运行中的 exe 被独占,拷贝必然失败;hanxi service.go:390-392 同判据)".into()),
                    ("external".into(), "检测到你自己启动的 Recordly 实例在场,请先在它那一侧退出再导入(百工不与它并存写同一份落位)".into()),
                ],
            },
            // ── 打开安装目录(hanxi service.go:402-410 OpenDir,收口 windows.RevealDir,
            // 不走 explorer 的"执行"语义)──引擎 "open_dir" 臂在场(bootstrap.rs:605)。
            ToolAction {
                id: "open_dir".into(),
                label: "打开安装目录".into(),
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // ── 打开数据目录(hanxi service.go:412-426 OpenConfigDir:%APPDATA%\Recordly,
            // 「配置与录像库所在」纯托管直达入口;未创建时如实报错不静默建目录)──
            // 引擎 "open_config_dir" 臂在场(bootstrap.rs:613),路径与下发键 config_dir
            // 同源(expand_config_dir);未安装的拒语由同臂 missing 话术承接。
            ToolAction {
                id: "open_config_dir".into(),
                label: "打开数据目录".into(),
                proof_class: ProofClass::Unprovable,
                title_for: vec![
                    ("absent".into(), "Recordly 数据目录尚未创建(程序还未运行过)——百工不替它建空目录充数".into()),
                ],
                ..Default::default()
            },
            // ── 打开上游仓库页(hanxi service.go:603-625 RepositoryURL/OpenRepository)──
            ToolAction {
                id: "open_repo".into(),
                label: "打开仓库页".into(),
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // ── 创建桌面快捷方式(hanxi service.go:594-601 CreateDesktopShortcut,
            // 名字恒 "Recordly" :599;装后清理 :135-158 删掉上游顺手建的那些,
            // 这颗钮是**显式替代**——service.go:588 原注)。
            // 引擎 "create_shortcut" 臂在场(bootstrap.rs:625,写 .lnk 可回读;
            // MUTATING_ACTIONS 已含该动词,storage_backend 闸同向)。
            ToolAction {
                id: "create_shortcut".into(),
                label: "创建桌面快捷方式".into(),
                proof_class: ProofClass::SyncReceipt,
                title_for: vec![
                    ("absent".into(), "尚未安装任何版本,没有可指向的程序(请先在线安装或导入)".into()),
                ],
                ..Default::default()
            },
        ],
        // **有主窗口**:本家交付面就是 Recordly 自有窗口,「操作全程在 Recordly
        // 自有窗口完成」(hanxi module.go:6-7 纯托管决策原文);唤窗链全建在窗上。
        has_main_window: true,
        // **无 stdout 面**:hanxi 全仓 StdoutPipe 只有 frpc/piik 两条(spec.rs 字段注
        // 实证清单),recordly/instance 零命中;Electron GUI 进程,日志区渲染即空壳。
        has_stdout_log: false,
        // 上游 userData 目录 = `%APPDATA%\Recordly`(hanxi service.go:47 dataDirName +
        // :412-426 OpenConfigDir;配置与录像恒在这,跨版本共享、卸载不动)。
        // 记号用 `%APPDATA%`(不迁移,不是百工数据根的改道型)。
        config_dir: "%APPDATA%\\Recordly".into(),
        // hanxi version/remote.go:44 RepoURL() 拼出的同一个值(2026-12-07 实测 200)。
        repo_url: facts::REPO_URL.into(),
        // 桌面快捷方式名(hanxi service.go:599 CreateDesktopShortcut 的调用点字面量
        // "Recordly";与 name_cn 同值,语义不同——这是落在桌面的文件名)。
        shortcut_name: "Recordly".into(),
        // ── 落位/卸载通道:本家是 InstallChannel::Nsis 的首家实证用户 ──
        install_channel: InstallChannel::Nsis(Nsis {
            // 静默参数:与引擎单源形状逐字同(装闸在 bootstrap.rs install_nsis 头段:
            // 声明 ≠ "/S /D=" 即拒装)。hanxi 原始命令行的引号纪律见 facts 注。
            silent_args: facts::SILENT_ARGS_SHAPE.into(),
            // 已装真相 = 托管目录锚点(hanxi manager.go:97-104/:327-328:已装判定
            // 全程 stat Recordly.exe,从不读注册表;RegistryUninstall 档在本家
            // 只是卫兵数据源,不是真相——spec.rs InstalledProof 字段注的如实批注)。
            proof: InstalledProof::DirAnchor,
            // 外部安装卫兵比对名(hanxi nsis_windows.go:114 EqualFold "Recordly";
            // 空串=不做卫兵,本家**必须做**——oneClick 抹用户自装副本是红线,
            // manager.go:215-221 DownloadContext 第 2 步原文)。
            guard_display_name: facts::GUARD_DISPLAY_NAME.into(),
            // oneClick ⇒ 固定单版本目录(hanxi manager.go:30-33;切换版本=重装,
            // 百工侧重装需先卸,差异登记在本文件头注)。
            single_version_dir: true,
            // 卸载 = 只删自家托管目录,**不跑 Uninstall.exe**(hanxi manager.go:321-325
            // 三条原注;引擎 `NsisUninstall::QuietUninstallString` 档在 hanxi 零消费点,
            // 不许"顺手"翻到那一档——误伤自装副本的风险论证原文在那)。
            uninstall: NsisUninstall::DirOnly,
            // 装后清理安装器顺手建的快捷方式(hanxi nsis_windows.go:135-158:
            // 它们指向托管目录、可绕过百工启停;best-effort,拿不到的路径静默跳过)。
            strip_shortcuts: true,
            // 安装期不要 UAC:HKCU per-user 安装(卫兵键 CURRENT_USER,
            // nsis_windows.go:98);装配根对 requires_elevation=true 的通道直接拒装
            // (bootstrap.rs install_by_channel 头段「百工不代跑提权安装——未接线」),
            // 填错整条链当场出局。
            requires_elevation: false,
            // 有进程托管面:JobObject 启停 + 窗口唤起是本页核心(hanxi module.go:1
            // 包名原文「版本管理 + JobObject 托管启停 + 窗口唤起」)。
            hosts_process: true,
            // 残留语义:删托管目录后**卸载表条目与失效快捷方式会留下**——hanxi
            // 定性"无害陈旧数据"(manager.go:324),%APPDATA%\Recordly 配置录像不动
            // (:325)。与 uninstall=DirOnly 配套(引擎字段注的原配档)。
            residue: Residue::DirKeepsRegistry,
        }),
        // ── 空闲策略:阈值档 + 窗口豁免,两条都是 hanxi 实证 ──
        // 5 分钟无百工发起操作且无可见窗 ⇒ 自动退出自有实例(hanxi service.go:36
        // idleQuitAfter、:152-167 idleCheck 巡检 + 通知「已空闲 %d 分钟,自动退出以
        // 释放内存」、:170-180 shouldIdleQuit 纯函数)。
        idle_policy: IdlePolicy::After(facts::IDLE_QUIT_AFTER_S),
        // **窗口豁免是判定的一部分**(hanxi service.go:156-157/:173-175:有可见窗
        // = 用户可能正在用/正在录,**录制 HUD 浮层在场同样命中——录制中绝不退出**;
        // 仅自有实例,external 不动 :171)。
        idle_requires_window_closed: true,
        // **无功能下限闸**:hanxi recordly 全模块无 minHostedVersion(实测 grep 零命中,
        // 版本筛选全靠 tag 形制闸 remote.go:58 + 资产/摘要闸 :214-224)。
        min_version: None,
        // **进雷达**:hanxi recordly 实现了 extapi.UpdateChecker(module.go:103-108
        // 直调 version.Manager.CheckUpdate;check_update.go 用本包 semver.Compare
        // 而非 versioncmp——beta 后缀参与比较,:42-49 原注,PE 抹平版经 hanxi-meta
        // tag 权威回填)。radar_opt_out=false 与 update.radar=StableOnly 是两条轴:
        // 列表照收 beta(通道显示),红点只认 stable(check_update.go:20-21)。
        radar_opt_out: false,
        // **与上游共享数据 = true**:托管实例与用户自装/自启的副本读**同一份**
        // %APPDATA%\Recordly(hanxi manager.go:391-394「数据恒在 userData,与 exe
        // 位置无关;Electron 程序目录内没有用户数据」)——托管侧改写配置/录像库
        // 同样作用于外面那个。谎报 false = 隐瞒连带后果(airsnip 先例同判据;
        // 外部安装卫兵话术「配置与录像不受影响」manager.go:221 同一条事实的另一侧)。
        data_dir_shared_with_upstream: true,
        // 卸载确认框附注:hanxi 两条原文的骨架(卫兵串 manager.go:219-221 +
        // Remove 注 :321-325),按百工口径改姓,**不新增承诺**:
        // 「配置与录像不受影响」与「卸载表条目残留是无害陈旧数据」都是实证事实。
        uninstall_advisory: "只删除百工托管目录本体;Recordly 的配置与录像(%APPDATA%\\Recordly)不受影响,卸载表条目与失效快捷方式会作为陈旧数据留下(刻意不跑系统卸载器,避免误伤你自己安装的副本)。".into(),
        // **退出告示留空 = hanxi 未实现该面**(引擎字段注的合法取值之一:
        // 「空串 = 该模块退出无外部可见后果,或 hanxi 未实现该面」)。如实登记两处
        // 相邻事实:录制中退出的后果话术 hanxi **没有**一等位(idle 通知只说
        // 「释放内存」service.go:165;录制风险写进了 terminate_external 的 external
        // 档——那条有确认框可挂)。留空不是欠账漏填,补它要先补 hanxi 侧实证。
        quit_advisory: String::new(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "recordly",
    // hanxi catalog.go:464 Name 与 module.go:42 Info().Name 同值「Recordly」
    // (Nav Title「Recordly 录屏」module.go:60 是导航面另一档,不参与展示名裁决)。
    name_cn: facts::CATALOG_NAME,
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:英文原名/拼音/用途词(首词恒为 id;与 rufus/piik 同族口径)
    aliases: &[
        "recordly",
        "录屏",
        "luping",
        "录制",
        "screen record",
        "screencast",
    ],
    hidden: false,
    // hanxi catalog.go:467 Category = "media"(与 module.go:60 Nav GroupMedia 同词)
    // ⇒ 落「媒体影音」栏(registry GROUP_META;在册第二家,首家 piclite)。
    category: facts::CATALOG_CATEGORY,
    // hanxi catalog.go:465 原句按 registry.rs:29-32 口径**裁**:取到最先出现的
    // 「：」为止,其后「双通道版本管理、NSIS 静默安装、JobObject 启停与窗口唤起」
    // 是子功能列举,整段丢弃(与 rufus :477/piik :381 同口径;句内无括号,
    // 无「尾部括号附注丢不丢」的第二问)。
    description: facts::CATALOG_DESCRIPTION_TRIMMED,
};
