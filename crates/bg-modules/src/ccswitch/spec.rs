//! ccswitch(CC Switch,模型供应商切换工具)的 Spec 声明面 —— 全部差异进数据,
//! 每个非常规取值就地配"为什么 + 出处"。
//!
//! **实证基线(2026-12-06 现场重取,不采信草案 `docs/refactor/spec-draft-a.md:271-291`)**:
//! - 一手代码:`../hanxi/internal/modules/ccswitch/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/`4 件 + `instance/`5 件);
//! - 上游一手实测(GitHub API,**未下载任何包文件**):
//!   `api.github.com/repos/farion1231/cc-switch` → HTTP 200(非 archived,pushed 2026-12-05);
//!   `…/releases?per_page=100` → 100 条 + 第二页 4 条 = **104 条**,首页响应体 **4,740,441 字节**;
//!   Contents API @ tag **v4.0.48** 取回 `.github/workflows/release.yml`、
//!   `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/src/lib.rs`、
//!   `src-tauri/src/app_update.rs`、`src-tauri/wix/per-user-main.wxs`、
//!   `docs/user-manual/zh/1-getting-started/1.2-installation.md`、
//!   `docs/user-manual/zh/2-providers/2.2-switch.md`、
//!   `docs/user-manual/zh/5-faq/5.1-config-files.md`;
//!   另取 `tauri-apps/plugins-workspace@v2` 的 `plugins/single-instance/src/platform_impl/windows.rs`
//!   核对单实例三名(`-sim`/`-sic`/`-siw`)的派生方式。
//!
//! **与草案/在册读数的四处差异(实况优先,逐条已回写进下方字段注)**:
//! 1. **上游已到 v4.0.48,草案的 3.20.0 是化石**:tag 谱 v2.0.3→v4.0.48,现行 x64 便携包名
//!    形制**未变**(`CC-Switch-v<X.Y.Z>-Windows-Portable.zip`,95 条实测全等命中);
//! 2. **摘要覆盖与 rufus 相反**:95 枚 x64 便携 zip **全部**带官方 `sha256:` digest(0 缺失)
//!    ⇒ 本家不需要 `min_version` 去挡"早期没摘要"的洞;
//! 3. **交付形态实证是 zip,不是裸 exe、不是 npm 包**:`release.yml:241-272` 把
//!    `cc-switch.exe` + 上游自写的 `portable.ini` 打成平铺根 zip ⇒ 走 `InstallChannel::PortableZip`,
//!    **不占用** rufus 那条裸 EXE 通路,也不需要新通道(引擎吃不下的是"需要 node/npm 运行时的脚本型
//!    工具",而一手实证 `1.2-installation.md:20`「CC Switch 本身不需要 Node.js 或其他运行环境」
//!    把它排除掉了 —— 见 `facts::DELIVERY_FORM`);
//! 4. **单实例名不是 `Global\` 域**:插件源码 `windows.rs:88-90` 用裸名 `{id}-sim`,
//!    与 bcu(`Global\BCU-singleinstance`)/rufus(`Global/Rufus`)不同族
//!    ⇒ `Quirks::SINGLE_INSTANCE_GLOBAL` 不置位(草案把它当"同族同形制"是错的)。
//!
//! **本模块最重要的一条纪律(切换语义)**:CC Switch 的核心业务——**换供应商**——改的是
//! **用户机器上第三方工具的全局配置**(`~/.claude/settings.json`、`~/.codex/config.toml`、
//! `~/.gemini/.env`… 全表与备份策略见 `facts::SWITCH_TARGET_FILES`),不是百工的托管目录。
//! hanxi 明确不内嵌这件事:`module.go:6-7` 原文「供应商切换操作在 CC Switch 自有窗口内完成
//! （其界面已完整，内嵌重做性价比低）」+ `service.go:40-41`「切换逻辑直写用户 Claude Code/Codex
//! 配置，由原版实现最稳妥」;机主裁决同向
//! (`docs/refactor/MODULES.md:36`「保留原版 GUI，百工只管生命周期」)。
//! ⇒ 声明面**没有任何"切换供应商"的动词**,唤窗那颗钮是唯一入口;任何话术都不许写
//! "已切换/已生效"(百工从不回读 `~/.cc-switch`,冒充词表在 `facts::FORBIDDEN_SWITCH_CLAIMS`,
//! 判据钉在 `tests/ccswitch_spec.rs`)—— 与档案 #28「没回读就不许写已切换成功」同族。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, Layout, Messenger,
    ProcessRule, ProofClass, Quirks, RadarPolicy, Source, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "ccswitch",
    // 展示名照 hanxi 两处同值:catalog.go:56 `Name: "CC Switch"`、module.go:36 `Info().Name`。
    // 注意**三层命名漂移**(本模块最大陷阱,草案 :291 同判据,实测复核成立):
    // 仓库名 `cc-switch`(连字符)/ 模块 id 与树前缀 `ccswitch`(无连字符)/
    // exe 名 `cc-switch.exe`(又回到连字符)—— glob 化资产规则时任何一层拼错即全线 404。
    name_cn: "CC Switch",
    // ── 来源 ──
    // hanxi `version/remote.go:25-26` repoOwner="farion1231"/repoName="cc-switch";
    // 2026-12-06 实测 `api.github.com/repos/farion1231/cc-switch` → HTTP 200,
    // `full_name` 逐字等于该拼写(仓库未改名、未归档)。
    // API 面(per_page/镜像回退/缓存 TTL)归 bg-artifact 通用面,模块不重复声明:
    // hanxi 刻意用 per_page=40 而非 60(`remote.go:28-33` 原注「60 条实测响应约 3.4 MB
    // 距 8 MiB 上限余量仅 2.4×」),百工引擎恒 per_page=100(`fetch.rs:222`)且
    // **无响应体上限**(`get_bytes` 是 read_to_end,`fetch.rs:1577-1587`)⇒ 实测本家
    // 首页已达 4.52 MiB(余量 1.7×),这条引擎缺口登记在 `facts::MEASURED_PAGE1_BYTES` 与汇报,
    // 不在 spec 里造第二份页数控制(声明面没有"取页大小"这一位)。
    source: Source::Github {
        owner: "farion1231".into(),
        name: "cc-switch".into(),
    },
    // ── 资产形制 ──
    // PortableZip:一手实证上游确实发的是 zip 容器(`release.yml:269-270` 的
    // `Compress-Archive … -DestinationPath CC-Switch-$VERSION-Windows-Portable.zip`),
    // 与 rufus 的裸 EXE(`AssetRule::InstallerOnly`)、nanazip 的 MSIX 都是不同形态。
    // glob 取 `cc-switch-*-windows-portable.zip`(实测形制见 `facts::PORTABLE_PATTERN` 注):
    // ① 前缀锚定排除 `latest.json` 与 macOS/Linux 线;② 尾段锚定排除 arm64 变体
    // (`-windows-arm64-portable.zip`)与 msi/`.msi.sig`;③ 引擎 pick 的"版本号必须在名字里"
    // 另挡掉 8 条早期**无版本段**的 `CC-Switch-Windows-Portable.zip`(实测,把它装上等于
    // 装一份版本未知的包)。hanxi 的"全等优先 + 后缀兜底"两遍筛在这里与一遍 glob 结果恒等
    // (实测全等命中 95 / 兜底单独命中 0),差异见 `tests/ccswitch_spec.rs`。
    asset: AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    },
    // ── 布局锚点 ──
    layout: Layout {
        // 版本目录 `ccswitch_<X.Y.Z>`:hanxi `manager.go:26-30`(历史布局实测
        // `ccswitch_3.20.0` / `ccswitch_imported-<时间戳>`);导入兜底令牌 `imported-<sha256 前 12>`
        // 百工侧由 `tree::is_imported_token` 认(`tree.rs:370-387`),与 hanxi
        // `manager.go:38-41` 的现行形制同档,不另造第二种兜底名。
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = 落位根的 `cc-switch.exe`(hanxi `manager.go:23` exeName)。
        anchor: facts::EXE_NAME.into(),
        // **无剥壳回退**:上游 zip 条目是平铺根(`release.yml:270` 的 `-Path "$portableDir/*"`
        // 展开的是目录里的两枚文件,不带包装目录),hanxi 也从不回看子目录
        // (`manager.go:318-327` 直接 `os.Stat(filepath.Join(staging, exeName))`,
        // 原注「不符即判定安装无效,调用方丢弃 staging」)⇒ 填 fallback 等于给"壳里那一份"
        // 开后门,与上游打包事实相反。
        fallback: None,
        // 必含件 = exe(非零字节)+ 便携标记,逐条一手实证:
        // ① `cc-switch.exe`:hanxi `manager.go:319-322` 判"存在 + 非目录 + 非空";
        // ② `portable.ini`:hanxi `manager.go:323-325` 判存在,原注「缺失则内置 Updater 处于
        //    启用态,托管后可能被其自动更新干扰,视为安装损坏」,上游依据
        //    `app_update.rs:58-62、:78`(便携标记在场即禁内置更新器)与
        //    `per-user-main.wxs:218-220`(MSI 安装刻意**删掉**这枚标记)。
        // **不是事故 #146 的形状**:那次的错是把上游从未产出的 `NOTICES` 钉成拒装条件;
        // 这两枚都由上游打包脚本亲手放进 zip(`release.yml:254-268`),实测 95/95 在场。
        required: vec![facts::EXE_NAME.into(), facts::PORTABLE_MARK.into()],
        // 锚点必须在根:同 flclash 的先例(`tree::locate_anchor` 的 `anchor_at_root` 分支
        // 只认根上那一次)。理由见上面 fallback 注 —— 上游 zip 没有包装目录,允许剥壳
        // 就是把"壳里的一份 exe"当成合法落位。
        anchor_at_root: true,
    },
    // ── 进程规则 ──
    process: ProcessRule {
        exe: facts::EXE_NAME.into(),
        // 生产恒无参:hanxi `instance/instance.go:78-81、:126` 的 `specArgs` 字段注
        // 「真机冒烟专用注入缝:生产 CC Switch 恒无参拉起(nil,无参即开主窗口)」;
        // 上游也没有后台启动 CLI(`prober.go:2-16` 包注「CC Switch 无进程内 CLI,
        // 唯一外部契约即 tauri-plugin-single-instance」)。
        args: vec![],
        // env 零注入:hanxi ccswitch 全包 `cmd.Env` 零命中(实测;全仓注入实证在
        // piik/recordly/ddnsgo/dbx,不在本家)。
        env: Vec::new(),
        // 类名 = 单实例**消息窗**的类名(hanxi `close_windows.go:19`,派生自上游 identifier,
        // 见 `facts::SINGLE_INSTANCE_CLASS`)。**唯一用途是优雅退出的投递目标**:
        // hanxi 的 QuitHook 就是向这扇窗按自有 PID 投 WM_CLOSE(`instance.go:95-102` +
        // `close_windows.go:29-58`),百工侧 `QuitSignal::WindowClose` 的类名通道
        // (`bg-process::guard.rs:572-577` → `bg_win32::window::graceful_close_by_class`)
        // 与此逐字同形制(类名 + 自有 pid)。
        // **它不是主窗口,也永远唤不出主窗**:消息窗对用户不可见,而引擎的唤窗判据是
        // 「可见 + 标题非空」(`bg-win32::window::pid_windows` 的 focusable_only),
        // 主窗标题又恒为空串(`facts::MAIN_WINDOW_TITLE`)⇒ 这两件事合起来决定了
        // `open_window` 今天接不了(见该动作的 served 注)。
        window_class: Some(facts::SINGLE_INSTANCE_CLASS.into()),
        // 主窗 title 恒空(tauri.conf.json:13)+ 消息窗标题不是寻窗依据 ⇒ 无位可填,
        // 判据见 `facts::MAIN_WINDOW_TITLE`。
        window_title_like: None,
        // 单实例互斥体 = external 分档的权威信号(hanxi `instance/probe_windows.go:13-17`
        // + `:26-34` 的 `OpenMutex(SYNCHRONIZE)`,原注「刻意只申请 SYNCHRONIZE…避免
        // MUTEX_ALL_ACCESS 在特殊 ACL 场景下触发 access denied 误判」)。
        // 本位同时是就绪判据的推导源(`ready_probe: None` 的理由见下)。
        mutex: Some(facts::SINGLE_INSTANCE_MUTEX.into()),
        // 信使 = "第二实例即信使":hanxi `instance/messenger.go:9-27` 拉起同路径第二实例,
        // 由上游插件把首次启动参数经 WM_COPYDATA 转发并 `reveal_main_window`
        // (上游 `src-tauri/src/lib.rs:470-473、:515-524` 实证,含原注「Windows 上这个回调
        // 跑在主线程处理 WM_COPYDATA 的窗口过程里,第二个实例的 SendMessage 正等它返回」)。
        // **刻意不声明 `Messenger::CopyData`**:上游没有公开 dwData/载荷值,猜一套就是埋雷
        // (`bg_artifact::spec::Messenger::CopyData` 字段注「只有拿到上游 dwData/载荷实证的
        // 模块才准声明它(目前没有)」)。SecondInstance 这一档正是为这种形态设的位。
        messenger: Some(Messenger::SecondInstance),
        // 数据**不改道**:CC Switch 的配置恒在 `~/.cc-switch`(上游约定,跨版本共享不迁移;
        // hanxi `service.go:35-36、:351-352` 与 `version/manager.go:350-352` 原文
        // 「配置恒在 ~/.cc-switch 用户目录,与 exe 位置无关,故只需迁移 exe 与(若存在的)便携标记」)。
        // 上游自己提供"改存储位置"的开关(且要求重启、不自动搬运:
        // `docs/…/5.1-config-files.md:9`),那是**产品功能**,百工若拿 DataRelocate 去动它
        // 就是替用户搬别人的数据 ⇒ 无物可表,留 None。
        data_relocate: None,
        // 宽限 None = 吃引擎默认 2s,与 hanxi `instance/instance.go:26-29` 的
        // `closeGracePeriod = 2 * time.Second` 同值(家族基准档清单点名 ccswitch:29,
        // 见 `ProcessRule::grace_ms` 字段注)⇒ 不自钉第二常数。
        grace_ms: None,
        // 就绪判据留 None = **现形状装不下,不是没有就绪面**:hanxi 冷启动后
        // `service.go:517` `WaitReady(readyTimeout=20s)` 轮的是**命名互斥体在场**
        // (`instance/probe_windows.go:36-48`,100ms 一拍 + 末位复探),
        // 而 `ReadyProbe` 只有进程名/端口两种因子(字段注「互斥体单因子…本结构装不下」)
        // ⇒ 与 openidea/bcu/rufus 同档:句柄名进 `process.mutex`,时长记在 `facts::READY_TIMEOUT_MS`。
        ready_probe: None,
        // WM_CLOSE 是唯一优雅通道,且投递目标是**自有实例的消息窗**(见 window_class 注);
        // 上游 tauri 侧 `on_window_event` 拦 CloseRequested 后按用户托盘设置 exit(0) 或 hide
        // (hanxi `close_windows.go:29-32` 原注),驻托盘场宽限耗尽由 JobObject 整树强杀兜底
        // (`instance.go:142-148`,原注「CC Switch 数据为 SQLite WAL + config.json 原子写,
        // 进程级终止由 SQLite crash-safe 保障」—— 上游一手实证:
        // `5.1-config-files.md:29-40` 的 `cc-switch.db` 是 SQLite SSOT)。
        quit_signal: bg_artifact::spec::QuitSignal::WindowClose,
        // 无终态回写协程需要收口(settle 位为 piik 的 stdin 信令波预留,本家用不到)。
        settle_timeout_ms: None,
        // 「随百工退出」开关实证齐备:hanxi `service.go:514` `Detached: !GetFollowOnExit()` +
        // `:572-574`「联动开启才杀;关闭则完全不影响工具(Job 已解除 kill-on-close)」+
        // `store.go:17、:26` 默认 false = 独立运行。默认脱管是机主可见的产品事实,
        // 填 false 等于抹掉(airsnip/openidea/flclash/rufus/bcu 同族先例)。
        detached_ok: true,
        // 空集 = 刻意不做窗口干预:hanxi `messenger.go:17-19` 与 `instance.go:121-122` 两处
        // 同文「刻意不设 HideWindow 等窗口干预:CC Switch 是 GUI 子系统程序,既不产生控制台
        // 窗口,且需保留其原版行为(零 fork 承诺)」;上游 `src-tauri/src/main.rs:1-2` 的
        // `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` 正是"无控制台"
        // 的一手依据(与 frpc 的 CREATE_NO_WINDOW 相反,那是 CLI 才需要的)。
        spawn_flags: bg_artifact::spec::SpawnFlags::empty(),
    },
    // ── 更新规则 ──
    update: UpdateRule {
        // stable_only:hanxi `version/check_update.go:33-38` 取**首个非 IsPre** 条目比更新,
        // 原注「预发布通道（IsPre）不参与更新判定：beta 追新不该给用户普遍点亮信号」。
        // **这条闸今天有真实淘汰对象**(与 bcu 那种"实测全 false"不同):2026-12-06 实测
        // 入列的 92 条里有 4 条 `prerelease=true` 而 tag 形状合规(v4.0.0/v4.0.1/v4.0.2/v4.0.3),
        // 它们夹在稳定档中间(上界是 v4.0.4,v4.0.4 起才转稳定)⇒ "取表头"与"取首个稳定档"
        // 在 2026-10 那几天给出不同答案,判据必须留在 `facts::stable_head`。
        radar: RadarPolicy::StableOnly,
        // 版本串无后缀噪声:tag 原文就是 `vX.Y.Z`(实测 104 条里 101 条合规,3 条
        // `v3.9.0-N` 由形状闸处理,不是裁剪后缀能解决的形状),资产名的版本段与 tag 剥 v 后
        // 逐字相等(`facts::pick_portable` 的全等档)⇒ strip_suffixes 留空。
        strip_suffixes: vec![],
    },
    // ── 怪癖位 ──
    // EXTERNAL_INSTANCES:hanxi 明确分档且只唤不杀 —— `service.go:101-121` 起 5s 轮询
    // `RefreshExternal`、`:492-501` OpenWindow 的 external 分支(回执「已唤起外部运行中的
    // CC Switch 窗口」)、`:540-543` Quit 对 external「不越权强杀…仅返回人性化指引」、
    // 前端横幅 `ccswitch.ts:96-98` 同三档。
    // **不置 SINGLE_INSTANCE_GLOBAL**(与 bcu/rufus 的差别,一手实证):插件用
    // `format!("{id}-sim")` 裸名建互斥体(`plugins-workspace@v2 windows.rs:90` + `:93`
    // `CreateMutexW(null, true, …)`),没有 `Global\` 前缀 ⇒ 命名解析落在**当前会话**,
    // 跨会话副本根本探不到。置位就是把"跨会话可见"这条没有依据的判据写进声明面。
    // **不置 ELEVATE**:hanxi ccswitch 全包 `elevat|管理员|runas|740` 零命中(实测 grep),
    // 上游写入的都在用户自己的目录(`~/.cc-switch`、`~/.claude` 等),MSI 是 per-user
    // (`per-user-main.wxs` 的模板名与 `HKCU` 注册键 :221)⇒ 运行期不需要管理员。
    // 不置 DATA_RELOCATE(数据恒在用户目录,见 data_relocate 注)、不置 HIDDEN_DEFAULT
    // (catalog.go:55-58 在册且 navigation.ts:232 归 developer 组,默认可见)、
    // 不置 NO_KILL_ON_EXIT(JobObject `KILL_ON_JOB_CLOSE` 恒在,联动开关只切
    // AllowKillOnClose,见 `instance.go:18-20` 与 `service.go:572-574`;nanazip 那位讲的是
    // "激活进程在作业圈外",本家不成立)。
    quirks: Quirks::EXTERNAL_INSTANCES,
    // ── 动作面:逐条对 hanxi 后端方法,不按"看着像"补钮 ──
    actions: vec![
        // 打开窗口 = hanxi 的一等动词(`service.go:477-530` OpenWindow,前端 `ccswitch.ts:72-82`
        // control.primary「🗔 打开窗口」去 emoji,label 逐字取;titleFor 三态原文 :81)。
        // **proof_class = WindowAppears**:hanxi 冷启动分支要等就绪判据落地才回执
        // (`service.go:517-523` 超时即报错并指向 WebView2),running/external 两档的对象也是窗;
        // 百工侧"窗在场"是可回读的外部事实(`focus_for_pid` 的返回值即"找到可见+标题非空的
        // 自有窗并置前"),不是 airsnip 贴图那种无对账面的投递 ⇒ 不降到 Unprovable。
        // **served = Unwired(两处现状叠加,不是产品裁决)**:
        // ① 引擎的唤窗执行面只有"按 PID 找可见窗"一条(`bg-process::guard.rs:728-745`),
        //    而本家的常态恰恰是"进程在、窗不可见"(主窗 `visible:false` + 关窗驻托盘 +
        //    v4 的轻量模式 `lib.rs:451-455` 会**销毁**主窗),按窗寻址在此必然落空;
        // ② 真正能唤的那条通道是 `Messenger::SecondInstance`,而它在装配根/引擎**零消费点**
        //    (实测 `grep -rn "SecondInstance" crates/bg-app/src crates/bg-process/src` 只命中
        //    `WinCommand` 档)⇒ 现在接线就是"点了拿一句 unknown dialect method"的假入口
        //    (档案 #32)。`window.focus.contract` 方言方法把这两条判据原样投影出去,
        //    SecondInstance 接上的那天翻 Wired,UI 零改动。
        ToolAction {
            id: "open_window".into(),
            label: "打开窗口".into(),
            proof_class: ProofClass::WindowAppears,
            served: ActionSupport::Unwired,
            title_for: vec![
                // starting 档逐字取 ccswitch.ts:81;二次拉起在 Hanxi 侧被刻意禁止
                // (`service.go:488-490` 原注「前序 Start 仍在临界区:不做二次拉起
                // (会产生两个进程竞速单实例锁)」)。
                ("starting".into(), "启动中…（此刻再拉一个实例会与上游抢单实例锁）".into()),
                (
                    // running 档:hanxi 的实现是"拉起第二实例后回一句已唤起"(`service.go:503-507`),
                    // 插件回调 show+focus 才让窗真到场 —— 百工侧今天没有这条通道,所以话术
                    // 既许承诺"已唤起",也不许写"已切换/已生效"(见 FORBIDDEN_SWITCH_CLAIMS)。
                    "running".into(),
                    "唤起窗口（再拉一个同路径实例让上游单实例回调把主窗带回前台）".into(),
                ),
                (
                    "external".into(),
                    // service.go:500-501 回执 + ccswitch.ts:96-98 横幅合并:外部实例的窗归用户,
                    // 百工只发信号不接管(退出也只给指引 :540-543)。
                    "唤起你自己启动的 CC Switch 窗口（百工不接管外部实例;如需彻底退出请在其托盘操作）".into(),
                ),
                (
                    "stopped".into(),
                    // 冷启动档要点两件事:窗口是否出现要回读;失败指向真前置(WebView2),
                    // 话术逐字取 hanxi `service.go:522` 与 `instance/instance.go:301-305`。
                    "启动 CC Switch 并打开窗口（Tauri 程序,缺 WebView2 Runtime 会起不来）".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 结束外部实例(D23 声明位;三条资格判据逐条核对,判据表在 tests/terminate_action.rs)──
        // 1. `Quirks::EXTERNAL_INSTANCES` 已置位 ⇒ 泵真会报 external(5s 轮询 + GetStatus 复探),
        //    出钮条件成立(`pump::apply_overview` 的 external ∧ pid 在场);
        // 2. `process.exe = "cc-switch.exe"` ⇒ 圈外候选 pid 有坐标
        //    (`bg-process::guard::external_pids` 按 exe 名枚举);
        // 3. 有窗可投(`has_main_window=true` + window_class 在场)⇒ "先请它自行退出、
        //    宽限耗尽才强杀"是有据的承诺,不是对无窗模块的那种假话。
        // **served = Wired**:动词路由不看模块(`bootstrap::hosted_action` 的 terminate_flow
        // 分支),引擎面完整(单目标、身份回显确认框、永久拒杀名单、审计、survivors 如实分述),
        // 与 openidea/rufus 同判据同档。
        // 注意这条与 open_window 的差别不是笔误:强杀走的是**按 pid 的进程终止**,
        // 不依赖"能不能把窗唤回来",所以一个能服务、一个不能。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            // 成败靠回执 + 再探:TerminateReport{stage,ended,forced,survivors} 可回读,
            // `Ok` 不等于成功(AlreadyGone = 它本来就已退)⇒ SyncReceipt,不填 Unprovable。
            proof_class: ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    // 骨架取 openidea/rufus 同词(话术闸的必含件都在),本家两处实情:
                    // ① CC Switch 是**供应商配置的写入方**——强杀它不会回滚已经写进
                    //    `~/.claude`/`~/.codex` 的关键字段(上游只在第一次改写前留原件备份,
                    //    `facts::UPSTREAM_FIRST_WRITE_BACKUP`),这句必须说;
                    // ② 若它正处在路由/聚合模式,进程一死请求就回到直连
                    //    (`2.2-switch.md:102-110`),外部副本的在线状态由用户自己负责。
                    "结束你自己启动的 CC Switch 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID),默认先请它自行退出、宽限耗尽才强杀;它切换供应商写的是你机器上 Claude Code / Codex 等工具的配置文件,强杀不会把那些字段退回原样,若它在路由中,进程一死请求就回直连。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                ),
                ("running".into(), "这是百工自己启动的 CC Switch 实例,请用「退出」;这颗钮只针对你自己启动的外部实例".into()),
                ("starting".into(), "百工自己的 CC Switch 实例正在启动;这颗钮只针对你自己启动的外部实例".into()),
                ("quitting".into(), "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into()),
                ("stopped".into(), "现在没检测到 CC Switch 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into()),
                ("absent".into(), "这一页报的是未安装,没探测到 CC Switch 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into()),
                ("unconfirmed".into(), "CC Switch 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into()),
                ("failed".into(), "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into()),
            ],
            ..Default::default()
        },
        // 导入本机副本:hanxi 一等动词(`service.go:399-420` ImportLocal +
        // `version/manager.go:354-412` 白名单迁移;前端 `ccswitch.ts:54-64` prompt)。
        // **served = Wired(2026-12-06 实况)**:引擎件 `bg_app::importctl` 已落地并有
        // 装配根 handler(`bootstrap::hosted_action` 的 `"import_local"` 分支),
        // 判据 = "有真 handler 才许标",不拿旧读数写"grep 不到 handler"。
        // **scope = Module**:版本是导入的**产出**不是宾语(宾语是源目录),挂 Version 时
        // "本机装了、百工什么都没装"这一档(导入的唯一用处)根本没有行可点
        // —— airsnip/flclash/rufus 三家 2026-12-06 同批改口,理由留档在 airsnip spec。
        ToolAction {
            id: "import_local".into(),
            label: "导入本地副本".into(), // ccswitch.ts:57 标题「导入本地 CC Switch」去动词后缀
            // SyncReceipt:复制 + 落账由百工同步做完,版本目录出现新条目即可回读;
            // 拿不到真 PE 版本时落 `imported-<sha256 前 12 hex>`(hanxi `manager.go:361-372`,
            // 百工侧 `tree::is_imported_token` 认这一档)⇒ 不许写"无法确认送达"。
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    // 本家独有的一句必须说在钮上:收纳的是**绿色版目录**(带便携标记那一份),
                    // 依据 = `layout.required` 的 portable.ini 硬闸 + 上游 wxs:218-220
                    // 「MSI 安装会删掉这枚标记」。hanxi 说"安装版也可导入",但它的已装扫描
                    // 同样要求标记在场(`manager.go:106-110`),那只会造出盘上有目录、
                    // 列表里没影的幽灵安装 ⇒ 百工当场拒收并把缺的那条说出口。
                    "收纳本机已有的 CC Switch 绿色版目录(含 cc-switch.exe 与 portable.ini);供应商配置恒在 ~/.cc-switch,与导入位置无关,不随副本搬运".into(),
                ),
                (
                    "stopped".into(),
                    "收纳本机已有的 CC Switch 绿色版目录(MSI 安装目录缺便携标记,百工不收——那会落成一个不会出现在版本表里的副本)".into(),
                ),
                (
                    // 运行中拒导入是硬前置:hanxi `service.go:408-410`
                    // 「CC Switch 正在运行，请先退出再导入」,理由原文「Windows 下运行中的
                    // exe 文件被独占,拷贝必然失败」(同 airsnip/flclash 一族)。
                    "running".into(),
                    "CC Switch 正在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝必然失败)".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 CC Switch 实例在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝会当场失败)".into(),
                ),
            ],
        },
        // 「打开位置」:hanxi `service.go:424-434` OpenDir → `windows.RevealDir`
        // (原注「刻意不走 explorer.exe <file> 的"执行"语义」)。引擎 handler 在
        // (`bootstrap.rs:578-583`),默认 Wired;摆位由 `host_view::BAND_SLOTS` 单源决定。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            // Unprovable:explorer 拉起不回话(字段注纪律「打开目录/打开网页=无法确认」;
            // 引擎话术逐字「已请求打开…(无法确认窗口出现)」;airsnip/rufus 同钮同档)。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 「数据目录」= `~/.cc-switch`:hanxi 有一等 RPC(`service.go:436-451` OpenConfigDir,
        // 原注「只读导航,不改写」;前端 `ccswitch.ts:146-153`「打开 CC Switch 用户数据目录
        // (~/.cc-switch,供应商配置与工作区)」),所以**该有这颗钮**;
        // **served = Unwired 的理由是装配根展开不了这个记号**:`bg_app::host_view::expand_config_dir`
        // 只认 `%APPDATA%` 与 `%DATA_ROOT%` 两档(host_view.rs:526-565,未知记号直接返回 null),
        // 而本家的数据目录在**用户主目录**下的 `.cc-switch`(hanxi 用 `os.UserHomeDir()`,
        // 上游 `5.1-config-files.md:7-9`)⇒ 填 `%APPDATA%\..` 之类半截拼法是"拿半截路径去撞
        // explorer"的红线,不填 config_dir 又是谎报"没有独立配置目录"。
        // 取舍:`config_dir` 如实写 `%USERPROFILE%\.cc-switch`(见该字段注),本动作在装配根
        // 收下这一档记号之前**不下发**(能力位判据与 `host_view::serviceable` 同一处)。
        // **2026-12-06 改口:装配根已补 `%USERPROFILE%`/`%LOCALAPPDATA%` 两枚记号**
        // (`host_view::expand_config_dir`,判据 `config_dir_expansion_is_all_or_nothing` 两头都钉),
        // 拦路石消失 ⇒ 翻 Wired。上游确有这条服务面(`service.go:436-451` 的 OpenConfigDir),
        // 不翻就是"指得到实现却不标可用"的反向谎报(今晚 bcu 同案)。
        ToolAction {
            id: "open_config_dir".into(),
            label: "打开数据目录".into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    "打开 ~/.cc-switch(供应商配置、数据库与备份所在;只读导航,百工不改写它)".into(),
                ),
                (
                    "stopped".into(),
                    "打开 ~/.cc-switch(跨版本共享:托管副本与你自己启动的副本读同一份配置)".into(),
                ),
            ],
            ..Default::default()
        },
        // 上游仓库页:hanxi `service.go:658-680`(RepositoryURL/OpenRepository)+
        // `remote.go:55 RepoURL()`;引擎 handler 在(`bootstrap.rs:641-653`),默认 Wired。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            // Unprovable:默认浏览器拉起同样不回话(airsnip/rufus 同律)。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 桌面快捷方式:hanxi 有该 RPC(`service.go:643-656` CreateDesktopShortcut,
        // 目标 = 当前使用版本的 exe,名字字面量 `"CC Switch"`;前端 `ccswitch.ts:140-145`)
        // ⇒ 声明它不是假入口。引擎面 handler 在(`bootstrap.rs:584-639`,含"指向当前使用版本"
        // 与 UAC 附注的按 quirks 派生),本家不置 ELEVATE 所以那句附注自动不说。
        // proof_class = SyncReceipt:.lnk 由百工自己写盘、可回读(与 `MUTATING_ACTIONS`
        // 已登记 `create_shortcut` 同口径)。
        ToolAction {
            id: "create_shortcut".into(),
            label: "创建桌面快捷方式".into(),
            proof_class: ProofClass::SyncReceipt,
            title_for: vec![
                (
                    "absent".into(),
                    "为当前使用版本在桌面建一枚「CC Switch」快捷方式(上游同名 RPC 的等价入口;它指向百工托管目录里的那枚 exe)".into(),
                ),
            ],
            ..Default::default()
        },
        // **不提供 set_active/uninstall 的声明**:类型化入口已覆盖
        // (`pump::typed_hosted_call` 的 install/uninstall/refresh/activate 折叠),
        // 在册六家无一例外,不再叠第二份名单。
        // **不提供任何"切换供应商 / 改配置 / 回滚配置"的动词**:见本文件头注的纪律 ——
        // 那件事的宾语是用户机器上别人的配置文件,hanxi 不做、机主裁决也不做,
        // 声明它(哪怕标 Unwired)就是把"百工代改配置"当成待接线的欠账挂在那里。
    ],
    // 有主窗口且它是唯一交互面:hanxi `module.go:6-7` 包注「供应商切换操作在 CC Switch
    // 自有窗口内完成（其界面已完整，内嵌重做性价比低）」;上游 `tauri.conf.json:12-15` 有
    // 名为 main 的 webview 窗(`facts::MAIN_WINDOW_TITLE`/`VISIBLE_AT_START` 两条实证)。
    // 本位 true 的另一重作用:它是 terminate 话术"有窗可投"三判据之一(`terminate_action.rs:69-72`)。
    has_main_window: true,
    // 无 stdout 面:hanxi 全仓 StdoutPipe 只有 frpc/piik 两家(`Spec::has_stdout_log` 字段注
    // 实证清单),ccswitch/instance 零命中(实测 grep);GUI 子系统程序,日志区渲染即空壳。
    has_stdout_log: false,
    // 数据目录 = 用户主目录下的 `.cc-switch`(hanxi `service.go:453-459` 用
    // `os.UserHomeDir()`,上游 `5.1-config-files.md:7-9`)。
    // **非常规取值:这一档今天装配根展不开**——`host_view::expand_config_dir` 只认
    // `%APPDATA%`/`%DATA_ROOT%`(未知记号 → 整键 null,「不得拿半截路径去撞 explorer」),
    // 所以本位的含义是"事实 + 待收口的记号表",配套动作 `open_config_dir` 标 `Unwired`;
    // 不拿 `%APPDATA%\..\..\.cc-switch` 冒充(那是靠环境巧合拼路径,且 APPDATA 未设时
    // 会拼出一个不存在的位置),也不留空串谎报"本家没有独立配置目录"。
    config_dir: format!("%USERPROFILE%\\{}", facts::DATA_DIR_NAME),
    // `remote.go:55` RepoURL() = https://github.com/farion1231/cc-switch(2026-12-06 实测 200)。
    repo_url: facts::REPO_URL.into(),
    // 快捷方式名:hanxi 调用点字面量 `CreateDesktopShortcut("CC Switch", exe, dir)`
    // (`service.go:655`),与 name_cn 同值但语义不同(这是落在桌面的文件名)。
    shortcut_name: "CC Switch".into(),
    // ── 落位/卸载通道 ──
    // 便携解包:上游给的是 zip 容器,解包后按锚点落 `versions/ccswitch_<X.Y.Z>/`,
    // 进程由 JobObject 托管(hanxi `module.go:4` 包注「解压隔离安装、JobObject 托管生命周期」)。
    // 四档语义取 PortableZip 的默认值,逐条有出处:
    // · 真相 = DirAnchor:`manager.go:94-116` 按目录扫描 + exe/标记双 stat(`facts::PORTABLE_MARK` 注);
    // · hosts_process = true:`instance/instance.go:106-129` 起进程并绑 Job
    //   (`:18-20` 包注「绑定 JobObject(KILL_ON_JOB_CLOSE)…杜绝孤儿驻留」);
    // · requires_elevation = false:下载 + 解包不碰系统,且百工装配根对 true 直接拒装
    //   (`bootstrap.rs:2279-2284`「百工不代跑提权安装——未接线」),运行期也不需要
    //   (见 quirks 注,两条轴的分离判据同 rufus);
    // · residue = DirOnly:删版本目录即净,工具自有数据一律不动 —— 本家的"不动"是**硬事实**:
    //   供应商配置恒在 `~/.cc-switch`(跨版本共享不迁移,`manager.go:350-352`),
    //   卸载一个托管版本不会碰它,`uninstall_advisory` 把这句原样说给用户。
    install_channel: InstallChannel::portable_zip(),
    // 空闲自动退出 180s:hanxi `service.go:32` `idleQuitAfter = 3 * time.Minute`,
    // 巡检 `:123-134`(30s 一拍)+ 判据 `:144-172`;退出后的用户可见话术 `:161`
    // 「已自动退出…CC Switch 已空闲 3 分钟,自动退出以释放内存」。
    // 这是家族里**唯一真正用 `IdlePolicy::After` 的在用模块**(flclash/bcu 是恒不退,
    // airsnip/frpc/openidea/rufus 连 shouldIdleQuit 都没有),阈值档的存在理由见
    // `Spec::idle_policy` 字段注。
    idle_policy: IdlePolicy::After(facts::IDLE_QUIT_AFTER_SECS),
    // 主窗在场即豁免:hanxi `service.go:153` 把 `engine.IsMainWindowOpen()` 当判据输入,
    // `:169-171` 原文「主窗口开着 = 用户可能正在用」;而"关窗驻托盘"**不**豁免
    // (`:146` 原注,探针 `probe_windows.go:50-64` 用 FindWindowW(-sic) + IsWindowVisible)。
    // 填 false 就等于把"人正在用也照退"写进声明面 —— 与上游"托盘里能直接切换供应商"
    // (`2.2-switch.md:48-70`)的常态用法正面冲突。
    idle_requires_window_closed: true,
    // **不设功能下限闸**:hanxi 无 minHostedVersion(版本筛选全靠 tag 形状闸
    // `remote.go:65-66` + 资产闸 `:239-242` + 摘要闸 `:243-248`)。
    // 三条实测理由:① 摘要覆盖 95/95,不需要拿下限冒充摘要洞(与 rufus 相反);
    // ② 3 条 `v3.9.0-N` 是**形状**问题不是功能断层,`min_version` 挡不住它反而会误伤整条 3.x 线;
    // ③ v4.0.0 起换了配置形态(JSON → SQLite 在 v3.7.0,`5.1-config-files.md:444-450`),
    //   但 hanxi 对 3.x 与 4.x 一视同仁地托管,百工没有依据自创下限。
    min_version: None,
    // 进雷达:hanxi 实现了 `extapi.UpdateChecker`(`module.go:100-108` 直调
    // `version.Manager.CheckUpdate`,`check_update.go:16-21` 的"廉价承诺"契约)。
    radar_opt_out: false,
    // **与上游共享数据目录 = true**,而且这一位在本家比任何一家都重要:
    // `~/.cc-switch` 是上游约定的**全局单份**数据(SQLite SSOT + live-state + 供应商配置),
    // hanxi 原注三处同口径(`service.go:35-36`「provider 配置、备份恒在 ~/.cc-switch…跨版本共享
    // 不迁移」、`version/manager.go:350-352`「配置恒在 ~/.cc-switch 用户目录,与 exe 位置无关」、
    // `manager.go:388-394` 导入只搬 exe 与标记);上游一手实证 `5.1-config-files.md:7-9、:30-32`
    // 甚至写明崩溃后靠 `live-state.json` 恢复配置文件状态。
    // ⇒ 托管实例与机主自己启动的副本读写**同一份**数据库;百工的"切版本/启动/退出"
    // 都会通过那份共享状态作用于外面那个副本。谎报 false = 让用户以为百工只动自己那份
    // (与 airsnip 的两条如实边界同族,`Spec::data_dir_shared_with_upstream` 字段注)。
    data_dir_shared_with_upstream: true,
    // 卸载确认框附注:逐字取 hanxi 前端实证文案(`ccswitch.ts:44-48` 的确认框 description)——
    // 「该版本隔离目录将被删除，不可恢复。（你的 ~/.cc-switch 供应商配置不受影响，后续版本继续共用）」,
    // 按本仓口径去掉换行与全角括号附注的套叠,保留"不受影响/继续共用"两个事实。
    // 与 `residue = DirOnly` 配套:删的是版本目录,供应商数据(以及上游写在
    // `~/.cc-switch/backups/` 的备份)一概不动。
    uninstall_advisory:
        "该版本隔离目录将被删除,不可恢复;你的 ~/.cc-switch 供应商配置不受影响,后续版本继续共用"
            .into(),
    // **退出告示(必须先说的那句)**:上游一手实证 `docs/user-manual/zh/2-providers/2.2-switch.md:102-110`
    // 「路由和聚合需要 CC Switch 保持运行。退出 CC Switch 时会自动回到直连,下次启动再接上」
    // —— 这句话不说,用户点完"退出"看到的是自己的请求突然不再走本机路由/聚合,
    // 与 piik「优雅停 = 当场断播」同族(hanxi `piik/service.go:848-850` 的纪律,
    // 由 `Spec::quit_advisory` 字段注收口)。第二层后果也点名:切换写出去的配置字段
    // **不随退出回滚**(百工从不回读,更不许自称回滚过)。
    quit_advisory:
        "退出 CC Switch 会让正在生效的路由/聚合模式当场回到直连;已经写进各工具配置文件的关键字段不会退回原样(~/.cc-switch 里第一次改写前的原件备份由上游自管)".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "ccswitch",
    name_cn: "CC Switch", // hanxi catalog.go:56 与 module.go:36 `Info().Name` 同值
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:模块 id / 上游仓库名(带连字符)/ 产品名 / 用途词(frpc「内网穿透」同族口径;
    // 首词恒为 id 本身)。三层命名漂移见 spec 头注,三个拼法都得能搜到。
    aliases: &[
        "ccswitch",
        "cc-switch",
        "cc switch",
        "供应商",
        "模型供应商",
        "claude",
        "codex",
    ],
    hidden: false,
    // 组归属双证:hanxi catalog.go:58 `Category: "developer"` +
    // frontend/src/constants/navigation.ts:232 `ccswitch: 'developer'`
    // (+ module.go:45 Nav `Group: GroupDeveloper`,三处同词)。
    category: "developer",
    // D32/D41' 裁剪口径(registry.rs:26-38 的唯一成文处):catalog.go:57 的长 Description
    // 「收纳 Claude Code / Codex 多供应商切换工具 CC Switch：版本管理、JobObject 托管启停与窗口唤起」
    // 取到首个「：」为止,尾部无括号附注 ⇒ 成品:
    description: "收纳 Claude Code / Codex 多供应商切换工具 CC Switch",
};
