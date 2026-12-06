//! flclash:GitHub chen08209/FlClash(FlClash 代理客户端),标准便携 zip 托管。
//! 唯一纳管资产形态 `FlClash-<ver>-windows-amd64.zip`(Flutter 自包含便携包,解压即用);
//! android apk / linux deb-rpm / macos dmg / arm64 zip / setup.exe 被后缀闸天然排除
//! (hanxi `version/remote.go:46-48`、`version/models.go:13-15`、`version/manager.go:31-33`)。
//! 全程无安装器、无系统 API、无提权(hanxi 模块内 grep registry/runas 零命中,报告 §4)。
//!
//! 上游版本号在**资产名**里而不在 tag 语义里:tag 带 v(`v0.8.96`)、资产名不带
//! (`FlClash-0.8.96-windows-amd64.zip`),两者去 v 后全等是收录闸门
//! (hanxi `version/remote.go:49,51-52,175-184`)。百工引擎 `fetch::parse_releases_body`
//! 取 `tag.trim_start_matches('v')` 为归一化版本(原 tag 并存于 `Release::tag`;
//! 行号会随扩字段漂移,此处按符号引用),
//! `AssetRule::pick` 再要求该版本出现在资产名里 —— 组合即"tag 去 v == 资产版本"的
//! 包含向表达;全等向的锚点判据现有 Spec 表达不了,见下方 TODO。

use bg_artifact::spec::{
    ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout, PortableZip,
    ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, ReadyProbe, Residue, Source, Spec,
    ToolAction, UpdateRule,
};

use crate::registry::CatalogEntry;

pub(crate) static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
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
    // TODO(引擎子任务,已转主会话排队;SpecCapabilities 回执:AssetRule 增字段会破全仓
    // 字面量,且 pick 属引擎执行面,须 fetch+pick 同步改,不归 T-C):
    // 现有 AssetRule 表达不了 hanxi remote.go:49,51-52,175-184 的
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
        // 从不回看子目录,不符即判安装无效丢弃 staging(manager.go:23,304-313 原文注释 :306)。
        anchor: "FlClash.exe".into(),
        // fallback 恒 None:本位由 anchor_at_root=true 压制(spec.rs Layout::anchor_at_root
        // 注原文「填了也不生效,免得既禁剥壳又留后门」),留 None 只为读 spec 时少一个歧义。
        fallback: None,
        // **必居根位显式化**(契约轮新增位,flclash 即该位的实证出处,字段注释逐字引
        // manager.go:304-313):true = locate_anchor 只 stat 根一次,命中即用,不命中直接
        // 拒装——单层包装收割与 fallback 一并禁用。以前靠 fallback:None 隐式表达不够硬
        // (locate_anchor 的单层扫描曾是无条件先跑),包装目录里的合法 exe 也会被丢
        // ——上游 zip 本即平铺布局,由锚点自检兜底(报告 §2)。
        anchor_at_root: true,
        // 必含件不加:hanxi checkLayout 只 stat 根部 FlClash.exe(manager.go:301-313),
        // 对 flutter_windows.dll/data/ 零拒装判据(实测平铺布局由锚点自检兜底,报告 §2)
        required: Vec::new(),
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
        // 优雅停通道 = 家族基准"按自有 PID 全窗投 WM_CLOSE"(hanxi instance.go:95、
        // 160-179 QuitHook 投递 + 2s 宽限 + Job 强杀兜底;postCloseByPID 的 `wpid==pid`
        // 归属判断 = close_windows.go:23-30,TROUBLESHOOTING.md:1932 #127 正确写法)。
        // 引擎执行面 bg-process::Guard::stop 的无类名档 graceful_close_by_pid 与此同语义,
        // WindowClose 本位不填也是默认,写死只为可读。
        quit_signal: QuitSignal::WindowClose,
        // 宽限恒 None = 引擎默认 2s(bg_process::guard::GRACEFUL_QUIT_MS,其档位出处正是
        // flclash instance.go:29)——基准源本人留 None 最诚实,方言侧禁止再造第二个常数。
        grace_ms: None,
        // 其余三位留默认:env 空=flclash 包内 Env 零命中(grep 实测;全仓注入实证在
        // piik/recordly/ddnsgo/dbx,见 spec.rs::ProcessRule::env)、
        // grace_ms 见上、spawn_flags 空=不设窗口旗(hanxi 原话
        // `flclash/instance/instance.go:122`「刻意不设置 HideWindow 等窗口干预:FlClash 是
        // GUI 子系统程序,既不产生…」与 `instance/messenger.go:28` 同文;
        // CREATE_NO_WINDOW 是 piik/frpc 的 CLI 子进程面)。
        // **就绪面有,且是单因子**:hanxi `flclash/service.go:434` 调 `engine.WaitReady(readyTimeout)`
        // (常量 `:30` 20s,超时话术 `:439`),而 `instance/instance.go:206-208` 的原注
        // 「WaitReady 阻塞等待 FlClash 实例就绪(**进程出现**),超时返回 false」——
        // 判据只有进程因子,**没有端口因子**(FlClash 监听 7890 但 hanxi 从不拨测它)。
        // 故 require_port 显式 false(= 放弃双因子,理由即这条实证),轮询取内核基准
        // 150ms(`packages/go/supervisor/engine.go:19-20`「readyPollInterval…蓝本 ddnsgo/ocr
        // 同值 150ms」,:423 消费)。拨测超时 400ms 在本档不参与判据(require_port=false)。
        // 对照:airsnip 同为进程单因子但上限 15s(service.go:29),openidea 是**互斥体**
        // 因子(instance.go:198)故现形状表达不了、留 None 并在 spec.rs 记缺口。
        ready_probe: Some(ReadyProbe {
            process_name: "FlClash.exe".into(),
            require_port: false,
            poll_ms: 150,
            timeout_ms: 20_000,
            dial_ms: 400,
        }),
        // **detached_ok = true**(纠正:本文件早期稿写 false 并称"hanxi『随 Hanxi 退出』
        // 开关在 flclash 无同款设置",与源码不符)——完整开关链在案:
        // `flclash/service.go:431` `Start(instance.StartOptions{… Detached: !s.store.GetFollowOnExit()})`、
        // `:489` 仅开关为真才联动退出、`:521-528 GetFollowOnExit`「返回"随 Hanxi 退出一起关闭"
        // 开关值(默认 false)」+ `:531-538 SetFollowOnExit`(下次启动生效)、
        // `store.go:22` 的 JSON 键 followOnExit(指针型,缺省即 false);
        // 执行侧 `instance/instance.go:50-51`「Detached 独立运行:解除 JobObject 退出联动
        // (Hanxi 关闭完全不影响工具)」→ `:128` `DetachFromJob: opts.Detached` +
        // 原注「"不随 Hanxi 关闭"开关 → SetAllowKillOnClose(false)」。
        // 前端话术同族(`flclash.ts:133-134`「已开启:Hanxi 退出时一并关闭该工具」/
        // 「已关闭:Hanxi 退出不影响该工具,继续独立运行(下次启动生效)」)。
        // 填 false 等于把这条机主可见的产品事实抹掉,并让百工的 Job 变体
        // (TASKS-PIIK.md §2 #11)在此模块永无授权。airsnip/openidea 同形,frpc 是唯一无此道的一家。
        detached_ok: true,
        ..Default::default()
    },
    update: UpdateRule {
        // stable-only:远程取列表第一个 !IsPre 条目为最新稳定版,预发布通道不点亮信号
        // (hanxi version/check_update.go:21-37);pre 直取 GitHub prerelease 布尔字段,
        // 不解析版本后缀(remote.go:55-60,168-170)。
        radar: RadarPolicy::StableOnly,
        // 版本串无噪声需剔除:flclash 版本即纯数字点分,`v` 前缀已由引擎
        // `fetch::parse_releases_body` 的 trim_start_matches('v') 剥掉(原 tag 保留在
        // `Release::tag`,拼逐版链接用 `tag_had_v()` 判档,展示层不必自己补 v);
        // hanxi check_update.go:44 的 TrimPrefix 是同效本底防御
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
    // hanxi 无 spec.actions 声明面(钮/方法散在 service 层),`import_local` 取其实证方法名。
    // 只留真正的命令动词:打开数据目录/桌面快捷方式/上游仓库已由顶层字段
    // config_dir/shortcut_name/repo_url 承担(T-A 按能力渲染,双份入口=事故;
    // SpecCapabilities 回执 2026-12-04),启停/唤窗/设使用/卸载是引擎通用面。
    // 列表里的 `terminate_external` **不是 hanxi 方法名**,是百工新增的引擎级入口声明
    // (D23,判据与话术理由见它自己那条注)。
    actions: vec![
        // service.go:336-357 导入本机已有 FlClash 目录(黑名单整搬,版本取 PE FileVersion,
        // 失败退 imported-<sha256前12> 内容哈希,manager.go:369-427)——无顶层字段对应物。
        // 判据档 = **SyncReceipt**:导入由百工侧自己复制落账,不经消息队列、不受 UIPI 影响,
        // `service.go:336-344` 同步返回 `(FlClashVersionInfo, error)`——运行中直接以 error
        // 回绝(「FlClash 正在运行，请先退出再导入」),成功即版本目录出现新条目
        // (manager.go:369-427)。这类动作**不许写"无法确认送达"**:那是对已成功的事实撒谎
        // (与 airsnip 贴图的反向纪律,ProofClass 头注两条各表)。
        ToolAction {
            id: "import_local".into(),
            label: "导入本机 FlClash".into(),
            proof_class: ProofClass::SyncReceipt,
            // 分态话术位留空:hanxi 侧导入没有 titleFor 型钮面,只有
            // `flclash.ts:123` 的 uninstallRunningHint「请先退出 FlClash」——
            // 那是**卸载**的运行中守卫话术,不属于本动作,不挪用(前端无实证 = 不编)
            title_for: Vec::new(),
            // scope 不写 = Module(flclash 本轮没有行级动作;不替没验证过的判据编值)
            // 能力位:**已接线**(2026-12-06,D52 批 B)——引擎件 `bg_app::importctl`,
            // dispatch 臂在 `bootstrap::hosted_action` 的 `"import_local"`;离线闸
            // `bg-app/tests/import_local.rs`。判据:装配根有真 handler 才许标 Wired。
            served: ActionSupport::Wired,
            ..Default::default()
        },
        // ── 结束外部实例(强杀,D23)──
        // 这条**不是 hanxi 的方法名**(上方那句"以下 id 取其实证方法名"只管 import_local):
        // 它是百工新增的引擎级入口声明,与 airsnip/openidea/frpc 走同一套平台能力
        // (`bg-process::terminate` 编排 + `bg-win32::terminate` 引擎:单目标、身份令牌、
        // 永久拒杀名单、审计),**引擎与泵零改动** —— id 判据单源
        // `bg_app::host_view::TERMINATE_ACTION`、摆位单源 `host_view::action_slot`
        // (命中该 id → `SLOT_TERMINATE`)、出场条件单源 `pump::apply_overview`
        // (`status == "external"` ∧ pid 在场)。出处 `docs/refactor/DECISIONS.md` §6 D23。
        // **flclash 该有这颗钮的判据**(三条):
        // 1. `Quirks::EXTERNAL_INSTANCES` 已置位 ⇒ external 态在这一页真会出现
        //    (hanxi `instance.go:16-26`、`service.go:94-113` 的进程名枚举甄别实证);
        // 2. `process.exe = "FlClash.exe"` ⇒ 圈外候选 pid 靠进程名枚举拿到
        //    (`bg-process::guard::external_pids` 取 `exe.file_name()`);
        // 3. `has_main_window: true` + `quit_signal = WindowClose` ⇒ 优雅通道**有处可投**
        //    (`bg_win32::terminate` 只对 `wpid == pid` 的自有窗投递;FlClash 驻托盘仍有顶层窗,
        //    `TargetInfo::top_windows` 含隐藏窗),所以"先请它自行退出、宽限耗尽才强杀"是真话。
        // **这条动作在 flclash 上尤其该有**:它同时置了 `SINGLE_INSTANCE_GLOBAL`,而单实例域是
        // `%APPDATA%\com.follow\clash` 的**文件锁**(hanxi `lib/common/lock.dart` 实证、本文件
        // `data_dir_shared_with_upstream` 那条注)—— 锁被机主自装的副本持有时,托管版新进程命中锁
        // 直接 exit(0) 被误判成启动失败,而 hanxi 侧唯一的出口是那句
        // `flclash.ts:88`「外部实例请在 FlClash 托盘退出」(只唤不杀)。这颗钮补的就是那半个出口。
        // 话术不借用那句前端文案:它是 status/tooltip 面的既有话术,与本动作的宾语不同
        // (档案 #32 的反向纪律同样成立:不许把别处的话术挪来冒充本动作的判据)。
        // 判据档 = `SyncReceipt`(同一引擎,回执 `TerminateReport` 可回读),但 **`Ok` ≠ 成功**:
        // 成败看 `stage` 与 `survivors`,`AlreadyGone` 要说"它本来就已经退了",故各档都不写
        // "已杀掉/成功结束";"它现在还在不在"由回执后重拉总览再探一次确认(本 id 已在
        // `bootstrap::MUTATING_ACTIONS`)。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            // 真能服务:动词路由不看模块(`bootstrap::hosted_action` 的 `terminate_flow` 分支),
            // `capabilities` 会下发它,泵按 external+pid 出钮 ⇒ Wired。
            // scope 不写 = Module:结束的是"正在跑的那个实例",与装了哪个版本无关。
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 FlClash 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。它一停，正在经手的代理流量会随之断开，实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 FlClash 实例，请用「停止」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 FlClash 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 FlClash 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 FlClash 实例在场；你自己装的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "FlClash 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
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
    // 便携解包通道(同 airsnip/frpc/openidea 显式四元组写法):下载 zip → UnpackZip →
    // 锚点 FlClash.exe 落位 versions/flclash/flclash_<ver>/,卸载 = 只删该目录
    // (hanxi service.go:286-306 RemoveVersion + manager.go:264-270 Tree.Remove rename 隔离;
    // %APPDATA%\com.follow\clash 订阅数据与注册表/快捷方式一律不动,报告 §6——
    // residue=DirOnly 正是"绝不清用户数据"的契约表达,mod.rs uninstall.policy 引用它)。
    // requires_elevation=false 说的是**装这一步**(解包不碰系统,hanxi 全模块无 UAC/runas);
    // hosts_process=true:锚点 exe 就是 JobObject 托管进程(hanxi instance.go 全链实证)。
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 空闲退出**恒禁止**是载网红线,显式写死不吃默认值(hanxi service.go:116-119
    // 「shouldIdleQuit 固化代理不因空闲自动退出的产品约束;生产代码不启动空闲巡检」;
    // 引擎 IdlePolicy 文档以本模块为恒不退先例,SpecCapabilities 契约轮 2026-12-04 落地)。
    idle_policy: IdlePolicy::Never,
    // Never 档无意义(不巡检),false 只为可读性
    idle_requires_window_closed: false,
    // 无功能下限闸:hanxi flclash 的 remote.go 无 minHostedVersion 型常量(全仓唯一实证
    // 是 piik remote.go:44-48)。注意 **v0.8.85 起才有官方 digest**(remote.go:156-160)
    // **不是**下限事实——min_version 语义是"装了也起不来",旧版装得上跑得动,只是摘要档
    // 按 releaseinfo::digest_grade 降级为 `digest_kind=none` 呈现、不剔出列表(对照 hanxi
    // remote.go:186-188 硬闸门 = 报告 §8.1 点名的双刃剑,百工走分级不跟抄)。
    min_version: None,
    // **进雷达**:hanxi 实现了可选契约 extapi.UpdateChecker(module.go:95-100 →
    // check_update.go:25-52,stable-only 口径已落 update.radar),不退订
    radar_opt_out: false,
    // 数据目录与上游**完全共享**(本字段最硬的一个 true):配置与文件锁都在
    // `%APPDATA%\com.follow\clash`,托管实例、机主自装副本、各版本目录读同一份
    // (hanxi `flclash/service.go:33-35` `dataDirName = "com.follow/clash"` 的 PE 拼接实证、
    // `:39-40`「配置数据在 %APPDATA% 用户目录,各版本共享」、`:370-371` OpenConfigDir 注释
    // 「用户数据目录(订阅配置 config.yaml、profiles 与数据库所在)」;
    // 单实例文件锁同域 → 见 process.mutex 注与 `instance/messenger.go:5-12`)。
    // 正因如此 Quirks::EXTERNAL_INSTANCES 是启动前必做的甄别(锁被外部副本持有 →
    // 新进程命中锁秒退被误判启动失败),谎报 false 会同时骗过接管告示与外部甄别。
    data_dir_shared_with_upstream: true,
    // 卸载确认框附注,逐字取前端 `flclash.ts:44-45` description 的工具侧半句
    // (整句「该版本隔离目录将被删除，不可恢复。\n（%APPDATA% 下的代理配置不受影响，
    // 后续版本继续共用）」;前半句属引擎通用文案,与 residue=DirOnly 配套,故不重复)
    uninstall_advisory: "（%APPDATA% 下的代理配置不受影响，后续版本继续共用）".into(),
    // 退出告示留空:hanxi flclash **未实现 QuitAdvisory**(全仓实现者只有
    // piik/service.go:848-871、dbx/service.go:531-536、gonavi/service.go:517-521 三家)。
    // 如实记账:停代理确实会断掉正在走的流量,且 `flclash.ts:88` 有 external 分叉话术
    // (「外部实例请在 FlClash 托盘退出」)、`:95` 有外部实例告警行,但那些是 **status/tooltip**
    // 面的既有文案,不是"执行前必须先说的后果预告";百工侧不替 hanxi 编一句新的
    // (该说的内容由方言层按 flclash/mod.rs 的实测话术走 statusLine 通道,不进 spec)
    quit_advisory: String::new(),
    // MSIX 包身份四元组已收进 InstallChannel::Msix 变体参数(契约轮 2026-12-04),
    // flclash 无涉。本构造子已列全字段,故不写 `..Default::default()` ——
    // clippy `useless_struct_pattern` 在闸门 `-D warnings` 下会炸。
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "flclash",
    name_cn: "FlClash 代理",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    aliases: &["flclash", "clash", "代理", "pental", "daili"],
    hidden: false,
    category: "network",
    description: "收纳 Clash 系代理客户端 FlClash", // hanxi catalog.go:165 同口径
};
