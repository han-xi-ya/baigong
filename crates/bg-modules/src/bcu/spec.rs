//! bcu(Bulk Crap Uninstaller,批量卸载工具)的声明面 —— 全部差异进数据,出处逐条落 `文件:行`。
//!
//! **实证基线(2026-12-06 重取,不采信草案)**:
//! - 一手代码:`../hanxi/internal/modules/bcu/`(`module.go`/`service.go`/`store.go`/`models.go`
//!   + `version/`+ `instance/` 全目录逐文件读完);
//! - 上游实测:GitHub API `repos/BCUninstaller/Bulk-Crap-Uninstaller/releases?per_page=100`
//!   → **HTTP 200 / 72 条 release 全量**(未下载任何包文件),另有 Contents API 取回
//!   `source/BulkCrapUninstaller/EntryPoint.cs`、`source/app.manifest`、
//!   `source/BCU-launcher/main.cpp`、`source/PortableSettingsProvider/PortableSettingsProvider.cs`、
//!   `publish.bat`(均 @ tag v6.2)做一手形制核对;
//! - 实测便携资产名全谱:`BCUninstaller_<ver>_portable.zip` ×65、`..._portable-x64.zip` ×1(v6.0)、
//!   `..._portable.7z` ×4(v6.3/v5.2/v5.1/v5.0);带官方 `sha256:` digest 的便携资产**只有 4 枚**
//!   → 过完 hanxi 四闸(形制 + 3~4 段版本 + tag 按段前缀 + 官方摘要)后**合格 release 恰 4 条**:
//!   v6.2/6.2.0、v6.1/6.1.0.1、v6.0/6.0.0、v5.9/5.9.0。
//! - **与草案的两处过期**(`docs/refactor/spec-draft-b.md:52` 说主资产"自包含便携 zip",
//!   `MODULES.md:58` 说"portable/fdd 变体"):上游**最新发布 v6.3(2026-09-07)的便携包是 `.7z`**,
//!   zip 线断在 v6.2;而百工引擎今天解不了 7z(`bg-artifact/src/tree.rs:250`
//!   `AssetRule::Portable7z => Err("7z 链待波3")`)⇒ 本 spec 只声明 zip 便携为主资产,
//!   `.7z` 由方言 [`super::facts::Variant::Portable7z`] 判得出、**但不进安装链**,
//!   实况与缺口钉在 `tests/bcu_spec.rs`。
//!
//! **本模块最重要的一条纪律(卸载语义)**:bcu 的"卸载"有两件事,绝不许混成一件 ——
//! ① 百工删自己托管的版本目录(hanxi `service.go:304-321` `RemoveVersion` →
//!   `version/manager.go:308-316` `Remove` = Tree 的 rename 隔离后删除);
//! ② 用户真卸载机器上的软件 —— **发生在 BCU 自有窗口内,hanxi/百工都不代跑**:
//!   `bcu/module.go:7` 包注释原文「卸载操作在 BCU 自有窗口内完成（界面完整，无内嵌分叉）」、
//!   `service.go:34-36`「批量卸载操作不内嵌：打开 BCU 自有窗口操作（界面完整，卸载流程涉及
//!   多种权限与清理策略，由原版实现最稳妥）」、`bcu.ts:177`「批量卸载在其窗口内完成」。
//!   机主裁决同向:`docs/refactor/MODULES.md:58`「**保留；不用执行真实软件卸载来证明托管可用**」。
//!   ⇒ 声明面因此**没有任何"卸载某软件/清理残留"的动词**,`uninstall` 那一条的宾语是版本目录;
//!   ProofClass 与话术一律按 `bg_artifact::spec` 头注的"不许把调起写成做成"纪律落,
//!   冒充词表在 [`super::facts::FORBIDDEN_UNINSTALL_CLAIMS`]。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, PortableZip, ProcessRule, ProofClass, Quirks, QuitSignal, RadarPolicy, Residue,
    Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "bcu",
    // 展示名照 hanxi 模块清单:catalog.go:32 与 module.go:36 `Info().Name` 同值
    name_cn: "BC 卸载工具",
    // GitHub Releases(hanxi version/remote.go:24-25;原注「仓库已被重命名过（Klocman 名下
    // 301 到组织名下），常量记最终归属」——2026-12-06 实测该组织路径 HTTP 200 成立)。
    // API 面(per_page/镜像回退/10min 缓存/限流降级)是 bg-artifact 通用面,模块不重复:
    // hanxi remote.go:26 用 per_page=60,百工引擎统一取值,差异不必进 spec。
    source: Source::Github {
        owner: "BCUninstaller".into(),
        name: "Bulk-Crap-Uninstaller".into(),
    },
    // 主资产 = 自包含便携 zip(形制与实测谱见本文件头注)。
    // **非常规取值:刻意不收 `.7z`**。理由不是"上游没有",而是"百工解不了":
    // tree.rs:250 对 Portable7z 直接 `Err("7z 链待波3")`,而 `Spec::asset` 只有**一枚**规则,
    // 声明成 7z 会让 65 枚 zip 资产(含今天全部合格的 4 条 release)整体出局、声明成 zip 只丢
    // v6.3 一条 —— 取后者,并把丢掉的这条钉在测试与头注里,7z 链落地时一并翻。
    // **不用 `Source::Channels` 表达 portable/fdd 两变体**:Channel 的语义是"两条上游发布流,
    // 版本表按渠道分列"(spec.rs:19-27 头注、`Channel::name` 的"同版本两列可分辨"),
    // 而 bcu 是**同一条 release 上并挂两种形态**,hanxi 侧也是"每行两把下载钮 + `version|variant`
    // 复合进度键"(`bcu.ts:7-9` 裁决原文)—— 摊成两列会把一行拆成两行,与上游事实相反。
    // 形态判定住在方言 `facts::variant_of` / `pick_portable` / `pick_fdd`(四闸逐条实测)。
    asset: AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    },
    layout: Layout {
        // hanxi version/manager.go:24-28:`treeEntryName = "bcu"`、`dirPrefix = treeEntryName + "_"`;
        // 历史布局实测 `bcu_6.2.0` / `bcu_imported-<sha256 前 12>`(同注释)
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = **外层启动器**:hanxi `manager.go:356-365` `checkLayout` 逐字就是
        // `os.Stat(filepath.Join(staging, exeName))` + 「存在/非目录/普通文件/非空」四判,
        // 判据原文「不符即判定安装无效,调用方丢弃 staging」。它**从不看子层**——
        // 子层可选(fdd 精简包无 win-x64 布局,`manager.go:357-358` 原注),所以拒装闸只能压外层。
        anchor: facts::EXE_OUTER.into(),
        // 同上:hanxi 只 stat 根,单层包装目录里的合法 exe 它也会丢掉 ⇒ 百工侧显式禁剥壳,
        // 与 flclash 那条同档(`flclash/spec.rs` 的 anchor_at_root 判据链)
        anchor_at_root: true,
        fallback: None,
        // **必含件留空 = 只信锚点那一条**。bcu 另有两条实测在场件:`win-x64\BCUninstaller.exe`
        // (上游 `publish.bat:39` + `main.cpp:95` 实证)与 `BCUninstaller.settings`
        // (上游 `PortableSettingsProvider.cs:89-101`,但它是**首启后**才生成的,
        // hanxi `manager.go:100-102` 原注「settings 缺失属首启未配置,正常」⇒ 绝不能当拒装闸)。
        // 事故 #146 的纪律:每一项只信真实包中央目录实测,而我本轮**没有下载包文件**
        // (任务书禁止),所以不钉 `win-x64/...` 进拒装表——宁可少拒,不可照实现反推夹具。
        required: Vec::new(),
    },
    process: ProcessRule {
        // **非常规取值:process.exe ≠ layout.anchor(内层真身,不是外层锚点)**。
        // 这是 bcu 最容易写错的一位,三处同源证据:
        // ① 上游 `source/BCU-launcher/main.cpp:95` 启动器自己拼 `ExePath() + "\\win-x64\\BCUninstaller.exe"`;
        // ② 上游 `publish.bat:39` 把 C++ 启动器改名成根目录那枚 `BCUninstaller.exe`;
        // ③ hanxi `version/manager.go:45-55`(`innerExeRel`)+ `instance/prober.go:27-33`
        //   真机实录(2026-09-06):外层约 20ms 接力自退,以外层为锚会被 supervisor 的
        //   external-takeover 分支误判成 external,而真身诞生在 JobObject 绑定之前 ⇒
        //   `KILL_ON_JOB_CLOSE` 管不到 ⇒ 托管能力全失;`manager.go:367-374` `entryRel` 把
        //   账本 `meta.Entry` 也钉在同一枚内层上(「账本锚点与实际被托管启动的文件必须一致」)。
        // 老布局/精简包无子层时回退外层:该判定在 `facts::resolve_exe`,不在这里重复一份。
        exe: facts::EXE_INNER_REL.into(),
        // **无参启动**:BCU 唯一启动语义即"无参拉起 → 主窗口显示"
        // (hanxi `service.go:409-413`「stopped/failed：解析 active 版本直接无参启动」、
        // `instance/prober.go:21-22`「BCU 无后台启动 CLI」)。
        // 上游另有 `/startupmanager`、`/sm` 两个开关(实测 `EntryPoint.cs:66-70`),
        // 那是 BCU 自己的启动项管理窗,不属于"收纳主程序"的托管语义 ⇒ 不带。
        args: vec![],
        // 无注入环境(hanxi bcu 全模块 `cmd.Env` 零命中;`instance/messenger.go:23` 只设 `cmd.Dir`)
        env: vec![],
        // **无固定窗口类名、标题也不可信**:hanxi `instance/prober.go:21-22` 原文
        // 「WinForms 窗口类名不可预测,只能按 PID 枚举顶层窗口判断(EnumWindows)」,
        // `close_windows.go:40-48` 的 WM_CLOSE 同样是"按 PID 投全部顶层窗"。
        // 百工侧 `bg-process::Guard` 在 class/title 皆 None 时正走 `graceful_close_by_pid`
        // 全窗投递(`spec.rs::ProcessRule::quit_signal` 的 WindowClose 档说明)⇒ 语义对齐,
        // 两个位都留 None 而不是编一个类名当锚。
        window_class: None,
        window_title_like: None,
        // 单实例互斥体 = 上游源码常量原文(实测 `EntryPoint.cs:29`),external/stopped 校正只认它
        // (hanxi `probe_windows.go:11-27` 只申请 SYNCHRONIZE 的 `OpenMutex`;
        //  `service.go:400-407` GetStatus 先做一次静止态外部校正,补 5s 轮询的间隙)
        mutex: Some(facts::SINGLE_INSTANCE_MUTEX.into()),
        // 信使 = **"第二实例即信使"**:实测 `EntryPoint.cs:53-58` 第二实例拿到
        // `createdNew == false` 后 `HandleBeingSecondInstance(); return;`,而 `:115-131` 的实现是
        // 按 `MainModule.FileName` 相同找到主进程后 `SetForegroundWindow(MainWindowHandle)`,
        // 主窗不在场才弹「BCU is already running」错误框(`:135-140`)。
        // hanxi 侧同形:`instance/messenger.go:9-28`(`exec.Command(exe)` + Start 后即
        // `Process.Release()`,**刻意不 Wait、不进 Job**,原注「请勿好心改成 Wait」)。
        // 与 dbx 的 WM_COPYDATA 插件转发、rufus 的"禁信使"是三种形制(spec-draft-b.md:181),
        // bcu 属第二种 ⇒ `SecondInstance`,不伪造上游私有帧。
        messenger: Some(Messenger::SecondInstance),
        // **不改道**:便携设置随 exe 目录走,上游自己定落点(实测 `EntryPoint.cs:41`
        // `Directory.SetCurrentDirectory(Program.AssemblyLocation.FullName)` +
        // `PortableSettingsProvider.cs:89-95` 取 exe 所在目录);hanxi 只做"工作目录钉 exe 目录"
        // (`version/manager.go:52-53`「直启内层不改变便携设置落点」),没有重定向面
        data_relocate: None,
        // 优雅宽限 = 家族基准 2s,留 None:hanxi `bcu/instance/instance.go:26-28`
        // `closeGracePeriod = 2 * time.Second`「Quit 的 WM_CLOSE 优雅退出宽限:超时则 JobObject
        // 强杀兜底」——与 airsnip/flclash 等同档(`spec.rs::ProcessRule::grace_ms` 的实测档位谱),
        // 填数值等于把默认值抄第二份
        grace_ms: None,
        // 优雅通道 = WM_CLOSE 按自有 PID 投全部顶层窗(hanxi `instance/instance.go:94-99`
        // 的 `SetQuitHook` → `close_windows.go:40-48` `postCloseByPID`;FormClosing 正常收口:
        // 设置落盘、互斥体释放、退出码 0),超时由 JobObject 强杀兜底 ⇒ 家族默认档
        quit_signal: QuitSignal::WindowClose,
        // 就绪因子是"互斥体在场"(`service.go:453` WaitReady → `probe_windows.go:32-41`),
        // `ReadyProbe` 只有进程名/端口两因子 ⇒ 装不下,与 openidea 同档留 None,
        // 由 bg-process 从上面的 `mutex` 推导;25s 预算记在 `facts::READY_TIMEOUT_MS`
        ready_probe: None,
        // 无收口等待面:百工 `Guard` 没有 wait 监督协程(`spec.rs::ProcessRule::settle_timeout_ms`
        // 的"当前无消费点"批注),bcu 也不需要 piik 那种终态回写
        settle_timeout_ms: None,
        // **默认就脱管**:"随 Hanxi 退出一起关闭"开关默认 false(hanxi `store.go:17、:26`),
        // `service.go:450` `Start(... Detached: !s.store.GetFollowOnExit())` ⇒ 冷启动即解除
        // JobObject 退出联动。**全表实测(2026-12-06,6 家在册)**:true = airsnip/flclash/
        // openidea/rufus/bcu;**false 只有两家且各有硬因** —— frpc 全模块 Detached/FollowOnExit
        // 零命中(`frpc/spec.rs:54-60`),nanazip 从不 spawn 受管进程(`nanazip/spec.rs:201-204`);
        // 本模块填 false 等于把机主可见的产品事实抹掉
        detached_ok: true,
        // **刻意不设任何窗口旗**:hanxi `instance/instance.go:127-128` 原文「刻意不设置
        // HideWindow 等窗口干预:BCU 是 GUI 子系统程序,既不产生控制台窗口,且需保留其原版
        // 行为(零 fork 承诺)」;`messenger.go:16、:25-27` 同文。与 frpc 的 CREATE_NO_WINDOW 正相反
        spawn_flags: SpawnFlags::empty(),
    },
    update: UpdateRule {
        // 存储收 stable+pre、判定只看 stable:hanxi `remote.go:184` 把 `Prerelease` 原样入账
        // (`IsPre`),而 `check_update.go:22-38` 只取**首个非预发布**条目比更新,原文
        // 「预发布通道（IsPre）不参与更新判定：beta 追新不该给用户普遍点亮信号」。
        // 实测 72 条 release 全部 `prerelease=false`(v6.3..v3.4.1),今天这条闸没有实际淘汰对象,
        // 但它是上游行为,不是猜测
        radar: RadarPolicy::StableOnly,
        // 版本串无后缀噪声:版本号取自**资产名**且形如 `6.2.0`/`6.1.0.1`(`facts::asset_version`),
        // `-win-x64` 那类噪声在资产名后缀里而不在版本串里;`strip_suffixes` 是版本串的裁剪位,
        // 留空。实测另有 22 条三段 tag(v5.8.3 型)与 50 条两段 tag(v6.2 型)并存 ——
        // tag 形状不统一由 `facts::tag_matches_asset` 的按段前缀闸收,不靠裁剪后缀
        strip_suffixes: vec![],
    },
    // ELEVATE:上游清单强制管理员 —— **一手实测** `source/app.manifest:19` 的生效声明(`:11-13` 只是 `<!-- -->` 注释里的选项清单,
    // 别把它当依据)`requestedExecutionLevel level="requireAdministrator"` 两处;后果见 hanxi
    // `instance/close_windows.go:20-34`(CreateProcessW 直得裸 errno 740,**不代弹 UAC**,
    // 指引文案必须含「管理员」关键词喂前端 ElevateRestart 一键通道)与 `prober.go:23-26`。
    // SINGLE_INSTANCE_GLOBAL:`Global\` 前缀跨会话可见(实测 EntryPoint.cs:29),
    // 外部副本一样持锁 ⇒ 任何动作都要经"当前在场那个"。
    // EXTERNAL_INSTANCES:hanxi 明确分档并只唤不杀(`service.go:95-108` 后台 5s 探测、
    // `:470-480` Quit 对 external「不越权强杀…仅返回人性化指引」、`bcu.ts:164/175` 三档话术)
    quirks: Quirks::ELEVATE
        .union(Quirks::SINGLE_INSTANCE_GLOBAL)
        .union(Quirks::EXTERNAL_INSTANCES),
    // ---- 动作面:逐条对 hanxi 后端方法,不按"看着像"补钮 ----
    actions: vec![
        // 打开窗口:hanxi `service.go:414-467` `OpenWindow()`(前端 `bcu.ts:146-156`
        // control.primary「🗔 打开窗口」,`disabledFor: state === 'starting'`,
        // titleFor 三态原文:running→「唤起窗口」/ starting→「启动中…」/ 其余→「启动 BCU 并打开主窗口」)。
        // **proof_class = Unprovable(非常规,故意比 openidea 低一档)**:
        // hanxi 在 running/external 两分支只是拉起第二实例后回一句「已唤起 BCU 窗口」
        // (`service.go:438-443`),既不等也不验 —— 上游第二实例发完信号 ~20ms 自退
        // (`EntryPoint.cs:53-58`),`SetForegroundWindow` 有没有真把窗口带到前台**没有外部事实可对账**;
        // 冷启动分支虽有互斥体复探(`service.go:453-458`),但那证的是"实例在场"不是"窗口在前台"。
        // 取 `WindowAppears` 会要求一个可复探的类名,而 bcu 恰恰没有(prober.go:21-22)⇒
        // 按 `ProofClass` 头注的红线:无判据就只能承认无法确认,不许自证成功。
        // **served = Unwired(本轮实测的接线缺口,不是产品裁决)**:
        // 两条路径都要提权 —— BCU 清单 requireAdministrator(实测 app.manifest:19,:11-13 是注释菜单),
        // 未提权的百工拉起它直得 740 且系统不代弹 UAC(hanxi `close_windows.go:20-22`),
        // 外部实例常由用户以管理员自启,拉起信使同样被 740 直拒(`instance/instance.go:152-158`)。
        // 而 `bg_win32::elevate` 原语**今天零消费点**(实测:`crates/bg-app/src`/`bg-process/src`
        // 里 `elevate` 只出现在 host_view 的"本层没有提权通道(提权在 bg-win32::elevate,
        // 不在本轮接线范围)"注释与 bg-process::guard 的 740 文案函数(其注释点名"hanxi
        // elevateHint 语义"),没有 hanxi 那种 ElevateRestart 一键通道
        // (`hanxi/frontend/src/components/ElevateRestart.vue:73-77` + `BCUView.vue:97 needsElevate`)。
        // ⇒ 点了必然只能拿到一句拒语 = 假入口(档案 #32),按 `ActionSupport::Unwired` 的用法
        // 把钮整件撤下;提权链在装配根接上的那天,把本位改回 `Wired` 即回显,UI 零改动。
        ToolAction {
            id: "open_window".into(),
            label: "打开窗口".into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Unwired,
            title_for: vec![
                (
                    "starting".into(),
                    "启动中…（前序拉起还在临界区,此刻二次启动会撞单实例锁,hanxi 同档直接不回动作）".into(),
                ),
                (
                    "running".into(),
                    "唤起窗口（再拉一个同路径实例发单实例信号,它随即自退；窗口是否真到前台无法回读）".into(),
                ),
                (
                    "external".into(),
                    "唤起你自己启动的 BCU 窗口（百工不接管外部实例,只发信号；它若以管理员运行,未提权时系统直拒）".into(),
                ),
                (
                    "stopped".into(),
                    "启动 BCU 并打开主窗口（上游 manifest 强制管理员权限,系统不代弹 UAC；当前百工的提权通道未接线,这颗钮今天点不动）".into(),
                ),
                (
                    "failed".into(),
                    "上一次拉起失败（多为未提权被系统直拒）；提权通道接线后可重试".into(),
                ),
            ],
            // scope 不写 = Module:唤窗作用于"当前在场那个实例",与装了哪个版本无关
            ..Default::default()
        },
        // ── 结束外部实例(平台级强杀钮,D23)──
        // 出场判据两条都成立:`Quirks::EXTERNAL_INSTANCES` 已置位(上面那条注) + `process.exe`
        // 有值 ⇒ `crates/bg-modules/tests/terminate_action.rs::should_have_terminate_button`
        // 双向一致(漏加=该有却没有,硬加=永远点不到的死钮)。判据表与话术红线同该文件。
        // **与 hanxi 的「退出」钮互斥**:hanxi 的 Quit 对 external 态刻意不越权强杀
        // (`service.go:470-480`「互斥体探测拿不到 PID…仅返回人性化指引」),这颗钮是百工新增的
        // **显式用户动作**(机主原话「有外部实例运行的时候,支持强杀」),不是 hanxi 的 Quit。
        // **served = Wired 的理由**(与 open_window 相反,必须说清):这颗钮不需要提权通道就能服务
        // ——执行面是平台级 `bg-process::terminate` + `bg-win32::terminate`(bootstrap 有
        // `terminate_flow` 分支,不看模块),而"外部那个 BCU 是管理员启动的、本进程结束不了它"
        // 是引擎如实回 `failures` 的场景,不是"没接线"。故话术里点名这一档,不承诺一定办得到。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 BCU 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀。它是管理员权限运行的，若百工自己未提权，这一步会被系统挡回——回执会如实写明没办到，不假装结束。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。卸载进行中的现场不会被这里回滚，实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 BCU 实例，停它请走「退出」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 BCU 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 BCU 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 BCU 实例在场；你自己启动的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "BCU 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // 打开位置:hanxi `service.go:379-395` `OpenDir(dir)`(前端 `bcu.ts` 走面板默认「打开位置」;
        // `service.go:377-378` 那段"刻意不复用 OpenPath"的事故教训见 `facts::explorer_open_target`)。
        // 百工侧这颗钮开的是当前使用版本的落位根(`bootstrap` 的 open_dir 分支 = reveal_dir(exe_dir)),
        // 与 install_dir 下发同一个值。判据档 = Unprovable:explorer 拉起不回话。
        ToolAction {
            id: "open_dir".into(),
            label: "打开安装目录".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可打开的位置（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "在资源管理器中打开该版本的目录（BCUninstaller.exe 与 BCUninstaller.settings 都在这里；只发请求，无法确认窗口出现）".into(),
                ),
                (
                    "running".into(),
                    "在资源管理器中打开该版本的目录（设置与卸载历史随套件同目录；只发请求，无法确认窗口出现）".into(),
                ),
            ],
            // served 不写 = Wired:装配根 `hosted_action` 有 open_dir 分支(reveal_dir)
            ..Default::default()
        },
        // 设为使用版本:hanxi `service.go:326-336` `SetActiveVersion(v)`(先 `ResolveExe` 校验
        // 已装再落盘,`store.go:57-61`);`GetActiveVersion` 空串 = 未指定,冷启动自动回退最新已装
        // (`service.go:516-531` resolveActiveVersion 自愈档)。判据档 = SyncReceipt(写指针 + 可回读)。
        // scope = Version:hanxi 那一侧钮长在版本行、自带版本(`managedCommon.ts` 同形),
        // 缺版本一律拒,不回落"当前版本再设一遍"的假成功(见 `ActionScope` 头注的定因)。
        ToolAction {
            id: "set_active".into(),
            label: "设为使用版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，无从设为使用版本（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "把该版本设为使用版本（启动、唤窗与快捷方式都以它为准）".into(),
                ),
                (
                    "running".into(),
                    "把该版本设为使用版本（正在跑的实例不受影响，下次启动才换人）".into(),
                ),
            ],
            ..Default::default() // served 默认 Wired:bootstrap 有 set_active 分支
        },
        // 卸载(百工侧语义):**删的是百工托管的版本目录,不是卸载机器上的软件**。
        // hanxi `service.go:304-321` `RemoveVersion(v)`:运行中的同名版本直接以 error 回绝
        // 「版本 %s 正在运行，请先退出」→ `manager.go:308-316` `Remove` → Tree 的
        // rename 隔离后删除;卸掉的正是当前设定版本时清空指针(`service.go:317-320`)。
        // 确认框词面逐字取 `bcu.ts:111-113`:title「确定卸载 BCU ${version}？」、
        // description「该版本隔离目录（含卸载历史与设置数据）将被删除，不可恢复。」
        // 判据档 = SyncReceipt:目录消失是可回读事实(百工自己同步做完,不经消息队列)。
        // **label 刻意与 airsnip 的「卸载当前版本」不同词形**:bcu 这个名字旁边就是"卸载软件"的
        // 语义场,钮面必须先说清宾语是版本;同一动词的版本表类型化入口由泵去重
        // (`pump::has_typed_hosted_call`),这里不重复出第二颗。
        ToolAction {
            id: "uninstall".into(),
            label: "卸载该版本（只删托管目录）".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可卸载的托管目录".into(),
                ),
                (
                    "stopped".into(),
                    "删除该版本的隔离目录（含 BCUninstaller.exe、随包运行时、设置与卸载历史），不可恢复；你在 BCU 里卸载掉的软件不受影响".into(),
                ),
                (
                    "running".into(),
                    "版本正在运行，请先退出再卸载（运行中的 exe 被系统独占，删除必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 BCU 实例在场，请先在 BCU 窗口内关闭再卸载该版本".into(),
                ),
            ],
            ..Default::default() // served 默认 Wired:bootstrap 有 uninstall 分支
        },
        // 导入本机已有 BCU 便携安装:hanxi `service.go:354-377` `ImportLocal(srcDir)` →
        // `manager.go:409-481`(黑名单整搬:exe + 随包运行时 + BCUninstaller.settings + cache,
        // 只跳 `.tmp`/`~*`/`*-wal`/`*-shm`/`desktop.ini`/`thumbs.db` 与 meta.json,`manager.go:488-501`;
        // 版本探测失败退 `imported-<sha256 前 12 hex>` 内容哈希兜底,`manager.go:417-426`)。
        // **与 everything 的白名单收纳正相反**(`manager.go:405-408` 原文「这里"整套搬"才是用户预期语义」),
        // 词面 `bcu.ts:125-126`:「请输入 BCU 便携目录完整路径（含 BCUninstaller.exe）」+
        // 「将整套迁入：exe + 运行时 + BCUninstaller.settings 卸载历史均保留」。
        // **运行中与 external 都拒导入**(hanxi `service.go:359-362`,原注「Windows 下运行中的
        // exe 文件被独占，拷贝必然失败」)⇒ 分态话术承载它。
        // **served = Wired、scope = Module(2026-12-06 同批 `importctl` 落地后改口)**:
        // 交付快照早于装配根那半条链,当时如实写的是 Unwired/Version;现在实现面在场 ——
        // `bootstrap.rs` 的 `"import_local"` 臂 → `bg_app::importctl::import`,
        // 收纳口径 `importctl.rs` 的黑名单整搬 + 递归整树与 hanxi `manager.go:488-501` 同形,
        // 已装去重(`已安装 X，请先卸载再导入`)与"版本探测失败退 `imported-<12hex>`"两条也都在引擎里。
        // **指得到实现却不标 Wired 就是反向谎报**(把能用的说成不能用,与 `install_chain_wired`
        // 那一处同案);scope 留 Version 更糟:`requires_version` 会先把没宾语的请求拒掉,
        // 钮下发了也点不通 —— 版本是导入的**产出**不是宾语(airsnip/flclash/rufus 三家同日同判)。
        ToolAction {
            id: "import_local".into(),
            label: "导入本机已有版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    "收纳本机已有的 BCU 便携目录（含 BCUninstaller.exe）：整套迁入，exe、随包运行时与 BCUninstaller.settings 卸载历史均保留".into(),
                ),
                (
                    "stopped".into(),
                    "把本机已有的 BCU 便携目录整套迁入（不做白名单筛选；同版本已安装会明确拒，不覆盖）".into(),
                ),
                (
                    "running".into(),
                    "BCU 正在运行，请先退出再导入（运行中的 exe 被系统独占，拷贝必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 BCU 实例在场，请先关闭它再导入（同上：被独占的 exe 拷不动，外部实例百工不代杀）".into(),
                ),
            ],
        },
        // 打开上游仓库:hanxi `service.go:597-604` `OpenRepository()`(后端 `RepositoryURL()`
        // `:588-595` → `version.RepoURL()` `remote.go:36`)。判据档 = Unprovable:浏览器拉起不回话,
        // 引擎回执原话「已请求用默认浏览器打开仓库页面（无法确认页面出现）」(bootstrap:641-651)。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "用默认浏览器打开 BCUninstaller/Bulk-Crap-Uninstaller 仓库页（只发请求，无法确认页面出现）".into(),
                ),
                (
                    "stopped".into(),
                    "用默认浏览器打开上游仓库页（只发请求，无法确认页面出现）".into(),
                ),
                (
                    "running".into(),
                    "用默认浏览器打开上游仓库页（只发请求，无法确认页面出现）".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module
        },
        // 桌面快捷方式:hanxi `service.go:573-584` `CreateDesktopShortcut()` →
        // `plat.CreateDesktopShortcut("BC 卸载工具", exe, filepath.Dir(exe))`(`:582`,
        // 名字与 `module.go:36` 的模块名同值);exe 由 `resolveActiveVersion` 现解(= 当前使用版本)。
        // **百工侧这条是真能服务的**(bootstrap:600-640 有 create_shortcut 分支),
        // 且该分支正是 `Quirks::ELEVATE` 在装配根的**唯一现存消费点**:回执里那句
        // 「该上游 exe 要求管理员权限，双击仍会弹 UAC」由 `bootstrap::hosted_action` 的 create_shortcut 分支读 quirks 决定 ——
        // 也就是说:快捷方式这一条不需要提权通道(建 .lnk 是普通文件写),
        // 但它必须带着"双击会撞 UAC"的真话上屏,这正是本模块把 ELEVATE 写进 quirks 的回报。
        // 注意快捷方式指向的是**内层真身**(hanxi 传的是 resolveActiveVersion 的 exe,
        // 即 `ResolveExe` 的 win-x64 档,`manager.go:319-333`),不是外层启动器。
        ToolAction {
            id: "create_shortcut".into(),
            label: "创建桌面快捷方式".into(),
            proof_class: ProofClass::SyncReceipt,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可指向的程序（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "为当前使用版本在桌面建「BC 卸载工具」快捷方式（指向 win-x64 真身；上游清单要求管理员，双击会弹 UAC）".into(),
                ),
                (
                    "running".into(),
                    "为当前使用版本在桌面建「BC 卸载工具」快捷方式（同名覆盖；正在跑的实例不受影响）".into(),
                ),
            ],
            ..Default::default() // scope 默认 Module:指向的是"当前使用版本",不指名版本
        },
    ],
    // **有主窗口**:BCU 是 .NET 8 WinForms GUI 程序,无后台形态(hanxi `instance/prober.go:21-22`
    // 「BCU 无托盘、无 CLI 退出;…退出与窗口探测一律走 EnumWindows + 进程 PID 过滤」、
    // `service.go:409-413`「BCU 唯一启动语义即开窗」;上游实测 `EntryPoint.cs:69-72`
    // `Application.Run(mainForm)`)。窗口探测按 PID 枚举,所以 class/title 两位是 None
    // 而不是 false——见上面 process 段的注释。
    has_main_window: true,
    // 无 stdout 面:hanxi 全仓 StdoutPipe 只有 frpc 与 piik 两家,bcu 的 spawn 既不接管道
    // 也不重定向(`instance/messenger.go:22-28`、supervisor 默认继承),GUI 子系统程序
    // 不产生控制台窗(`instance/instance.go:127-128`)⇒ 日志区不渲染
    has_stdout_log: false,
    // **空串 = 没有"独立于套件"的配置目录**。bcu 的设置与卸载历史就在版本目录里:
    // 一手实测 `PortableSettingsProvider.cs:89-95`(`GetAppSettingsPath` = exe 所在目录)+
    // `:97-101`(`GetAppSettingsFilename` = exe 名 + ".settings")⇒ `BCUninstaller.settings`
    // 与 exe 同目录(hanxi `manager.go:42-43` 同判;`bcu.ts:177` 「设置数据（BCUninstaller.settings）
    // 保存在版本目录内」;`MODULES.md:58` 残留列「数据随套件」)。
    // hanxi 也没有 OpenConfigDir 这个 RPC(它有的是 `OpenDir(dir)`,service.go:379)——
    // 填 `%APPDATA%\...` 就是替上游编一个不存在的门,故留空,入口不渲染
    config_dir: String::new(),
    repo_url: facts::REPO_URL.into(),
    // 桌面文件名取 hanxi 调用点字面量 `service.go:583` `"BC 卸载工具"`
    // (与 name_cn 同值但语义独立:改展示名不该顺手改掉用户桌面上那个文件)
    shortcut_name: "BC 卸载工具".into(),
    // 便携解包通道(hanxi:自包含便携 zip → 解包 → 落 `bcu_<ver>/` → JobObject 托管)。
    // **requires_elevation = false 说的是"装这一步"**:下载 + 官方摘要核验 + 解包 + 原子落位
    // 全在百工数据根内,不写注册表、不碰 Program Files(hanxi `module.go:5-7`「解压隔离安装」、
    // `manager.go:174-305` 全链无系统 API);运行期要管理员是 `Quirks::ELEVATE` 那条轴
    // (见 `bg_artifact::spec::PortableZip::requires_elevation` 的"两条轴别混"原文)。
    // **同批 rufus 也是 false**(`rufus/spec.rs:316`,其注释同样点名"装配根对
    // requires_elevation=true 的分支…"这条双向实据)——两家口径一致,无需裁决。
    // 改口留痕:本子任务初稿在此写过"rufus 填 true,请主会话裁决",那读的是 RufusWire
    // 当时**未提交的工作区版本**;入库态从来是 false。踩坑档案 #41 的同族错法(拿别人的
    // 汇报文本或中途快照当现状),现状一律按文件实测。
    // **proof = DirAnchor**:已装真相是版本目录里的锚点在场(hanxi `manager.go:103-150`
    // `ListInstalled` 扫版本树 + 外层 exe 非空才算数,损坏安装跳过),**绝不读系统卸载表**——
    // bcu 自己就是个卸载器,机器上的软件清单不是百工的已装事实(见本文件头注的纪律)。
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 不退闲:hanxi `service.go:112-114` 把"不因空闲自动退出"固化成 `shouldIdleQuit` 恒 false,
    // 原注「生产代码不启动空闲巡检」(与 flclash `service.go:117-119` 同族的**负裁决**,
    // 不是欠账:TASKS-MEDIA §5 已知坑第 4 条点名的就是别顺手补全)。
    // 附带事实:hanxi bcu 确实有"窗口是否可见"的探测能力(`instance/instance.go:219-225`
    // `IsMainWindowOpen` + `close_windows.go:50-58` 按 PID 枚举),它是给阈值档当豁免信号的,
    // bcu 用不上 —— 见下一位
    idle_policy: IdlePolicy::Never,
    // Never 档下本位无意义(不巡检);填 true 会让后人误以为存在阈值判据。
    // 真改成 `After(secs)` 那天要同时把 `IsMainWindowOpen` 接上(`spec.rs::IdlePolicy` 的
    // ccswitch/everything 实证链)
    idle_requires_window_closed: false,
    // 无下限闸:hanxi bcu 的 remote.go 全文无 minHostedVersion(实测零命中,全仓唯一实证是 piik 1.1.0),
    // 它的"宁拒不猜"是**摘要闸 + 形制闸 + tag 一致闸**三道(`remote.go:160-161、174-179、205-225`),
    // 不是版本下限。百工侧也不许拿 min_version 去表达"最新那条是 7z 所以不要"——
    // 那是形制问题,用版本下限会把 v6.2 以下一起误杀
    min_version: None,
    // **进雷达**:bcu 实现了可选契约 `extapi.UpdateChecker`(hanxi `module.go:96-98`
    // 「CheckUpdate 实现 extapi.UpdateChecker 可选契约:宿主更新感知调度器直调」→
    // `version/check_update.go:25-51`),与 piik 的"刻意不挂"正相反,故不退订。
    // 但要把预期钉死:雷达比的是"列表内 stable 最新 vs 本机已装最新",而列表只有 4 条
    // (见本文件头注),**上游真实的 v6.3 因为换了 .7z 根本不在表里** ⇒ 它永远不会为 6.3 亮红点。
    // 这是形制缺口的后果,不是雷达的 bug;7z 链落地后自动愈合
    radar_opt_out: false,
    // **false = 数据不跨副本共享**,与 airsnip 的"上游全局单文件"正相反:
    // bcu 的设置随托管目录走(实测 `PortableSettingsProvider.cs:89-95` 取 exe 所在目录;
    // hanxi `manager.go:42-43` 与导入链 `manager.go:405-408` 都按"整套搬"处理),
    // 每个版本目录各一份 ⇒ 百工改的是自己那份,不会连带用户自装副本。
    // 代价反向记在残留与卸载话术上:删目录会连卸载历史一起没(见 uninstall_advisory)
    data_dir_shared_with_upstream: false,
    // 卸载确认框附注,**逐字取自 hanxi 前端串**(`bcu.ts:113` description 整句,
    // 标题词面 `:112`「确定卸载 BCU ${version}？」)。
    // 与 `residue = DirOnly` 配套但含义更狠:bcu 的 DirOnly **不是**"工具自有数据一律不动"
    // (airsnip/openidea 那句安抚话术在 bcu 上是假话)——设置与卸载历史就在托管目录里,
    // 删了就没了,而且没有第二份(实测 PortableSettingsProvider 取 exe 目录)。
    // 表里只有 DirOnly/DirKeepsRegistry/PackageUnregisterKeepCache/CacheOnly 四档,
    // 后三档说的都是"系统里留不留东西",没有"数据随目录一起没"这一位 ⇒ 取语义最近的
    // DirOnly(删落位目录即净,系统不留卸载表条目),并把差异写在本串里;
    // 表达缺口已进本轮汇报的契约项
    uninstall_advisory: "该版本隔离目录（含卸载历史与设置数据）将被删除，不可恢复。".into(),
    // **空串 = hanxi 侧没有这条串可依,百工不替它编**。
    // 事实是"退出确有后果,但话术不在 QuitAdvisory 位上":hanxi 全仓 QuitAdvisory 实现者只有
    // piik/dbx/gonavi 三家,bcu 无(`service.go:470-480` 的 Quit 只回 `QuitOutcome.Message`);
    // 它的分态话术在 `bcu.ts:164`(external→「外部实例请在 BCU 窗口内关闭」、
    // 其余→「关闭窗口消息（挂起时强杀兜底）」),按 `bg_artifact::spec::quit_advisory` 头注的分工,
    // 这类分态文案由方言层/`ToolAction::title_for` 承载,不占本字段。
    // 另注:真正"改机器状态"的高危动作(批量卸载)根本不在百工的执行面里 —— 它在 BCU
    // 自有窗口内由用户操作(hanxi `module.go:7`、`MODULES.md:58`),所以百工侧没有
    // "不可取消段"可言;BCU 窗口内的确认与进度归上游 UI,百工既不枚举也不代跑卸载器
    quit_advisory: String::new(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "bcu",
    name_cn: "BC 卸载工具", // hanxi internal/app/catalog.go:32 与 module.go:36 同值
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 别名:官方产品名(Bulk Crap Uninstaller,实测仓库名同词)+ 程序名 + 中文口语
    aliases: &[
        "bcu",
        "bcuninstaller",
        "bulk crap uninstaller",
        "卸载",
        "卸载器",
    ],
    hidden: false,
    // 分组照 hanxi 两处同值:catalog.go:34 `Category: "system"`、
    // frontend/src/constants/navigation.ts:204 `bcu: 'system'` → 百工「系统管理」组
    category: "system",
    // D32/D41' 裁剪式:catalog.go:33 的长 Description 取到第一个「：」为止
    // (registry.rs:28-37 的唯一成文口径),尾部无括号附注
    description: "收纳批量卸载工具 Bulk Crap Uninstaller",
};
