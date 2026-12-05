//! papertodo 的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs`/`mod.rs` 与判据
//! 只读这里,不在别处抄第二份(单源纪律同 `piik/facts.rs`、`termora/facts.rs`)。
//!
//! **实证基线(2026-12-06 重跑,不引旧读数)**:
//! - 一手代码:`../hanxi/internal/modules/papertodo/` 全目录逐文件读(`module.go` 111 行 /
//!   `service.go` 598 行 / `store.go` 84 行 / `models.go` 22 行 + `instance/` 四件 438 行 +
//!   `version/` 六件 1531 行,含测试共 4758 行),argv 取证 = 全包
//!   `grep -rn "Args|exec.Command|cmd /c|--"` 逐条落点(见下方 `COMMANDS` 与 `COLD_START_ARGS`);
//! - 前端话术:`../hanxi/frontend/src/adapters/papertodo.ts`(355 行)的 label/titleFor/
//!   确认框字面量,卸载承诺在 :164-170、:303、:309 三处同文;
//! - 上游一手(GitHub API + 指定 ref 的源码/README 读取,**全程未下载任何包文件**):
//!   `repos/snownico0722/PaperTodo/releases?per_page=100` → **21 条 release / 56 枚资产 /
//!   缺摘要 0 枚**;最新 GA = **v3.40**(2026-10-20 发布),预发布 2 条(v4.0.0-beta1/beta2);
//!   v3.40 的 `README.md:203-221` 有**公开的「启动参数」段** ⇒ 本家不是"零参数启动"的家,
//!   词表是取证结果(逐条见 `COMMANDS`);`src/StartupCommand.cs:90-95` 是那张表的源码本体;
//! - 百工侧接线现状(同日 grep 实测):`crates/bg-app/src` 对 `Messenger::SecondInstance`
//!   **零消费点**(只有 `WinCommand` 有,`bootstrap.rs:1086`/`guard.rs:838`/`importctl.rs:330`),
//!   `run_elevated`/`is_elevated` 零消费点,`Tree::uninstall` = 整目录删除(`bg-artifact/src/tree.rs:328-344`)。

// ───────────────────────────── 上游身份与资产形制 ─────────────────────────────

/// 上游仓库(hanxi `version/remote.go:24-25` `repoOwner`/`repoName`;
/// 许可证 PolyForm Noncommercial 1.0.0 + 个人职业使用附加条款,`module.go:8-12` 决策原文)。
pub const REPO_OWNER: &str = "snownico0722";
pub const REPO_NAME: &str = "PaperTodo";
/// 仓库页(hanxi `version/remote.go:36` `RepoURL()` = "https://github.com/" + owner + "/" + name;
/// 发布页 `:39` `ReleasesPageURL()` 同值再拼 "/releases/latest")。
pub const REPO_URL: &str = "https://github.com/snownico0722/PaperTodo";

/// 主入口 exe —— **与版本无关的落盘定名**(hanxi `version/manager.go:22` `exeName`)。
/// 本位同时是 `layout.anchor`(已装真相)、账本 exe、`Tree::current_exe()`(启动面)三处
/// 指向的同一个盘上文件(裸 EXE 通路的定名闸,`MODULES.md §6.1` 第 1 条)。
pub const EXE_NAME: &str = "PaperTodo.exe";

/// 百工侧版本目录前缀(引擎规则单源 `bg-artifact/src/tree.rs:389-394`
/// `installed_dir_name = layout.tree_prefix + 版本`)。
/// **与 hanxi 的落位形态不同,不是照抄**:hanxi 是**固定单目录** `versions/papertodo`
/// (`version/manager.go:23` `installDirName = "papertodo"` + `:440-442` `InstallDir()`,
/// 包注 `:57-64` 说明"单版本覆盖、数据永不迁移"的取舍),而百工引擎的目录名恒带版本段,
/// `single_version_dir` 那一档只存在于 NSIS 通道(`bg-artifact/src/spec.rs:1022-1028`)
/// ⇒ 差异的连带后果见 `DATA_*` 段与本文件尾注的 `UNINSTALL_*` 三条。
pub const TREE_PREFIX: &str = "papertodo_";

/// hanxi 侧的固定托管目录名(取证用,不是百工的落位面;`version/manager.go:23`)。
pub const HANXI_SINGLE_DIR: &str = "papertodo";

/// 托管主资产形制:**裸 EXE、名字含版本段与变体后缀**(hanxi `version/remote.go:56-61`
/// `assetRe = ^papertodo-v(\d+(?:\.\d+)*)-win-x64-(self-contained|no-runtime)\.exe$`)。
/// 百工侧只能声明一枚 glob ⇒ 取 self-contained(零依赖那版,hanxi `service.go:30`
/// `defaultVariant` 同值);no-runtime 那版在本引擎里没有"按变体挑资产"的位,
/// 缺口登记在 `spec.rs` 头注拦路石与 `mod.rs` 的 `version.contract`。
pub const ASSET_SELF_CONTAINED: &str = "PaperTodo-v*-win-x64-self-contained.exe";
/// 同发布的精简版资产(需系统 .NET 10 桌面运行时,hanxi `version/models.go:10-18`)。
pub const ASSET_NO_RUNTIME: &str = "PaperTodo-v*-win-x64-no-runtime.exe";
/// v3.0.1 及更早的老命名后缀(hanxi `version/remote.go:200-202`「变体不齐不入列表」的
/// 实测来源:2026-12-06 API 扫 v1.4~v3.0.1 全用 `-self-contained-compressed.exe` /
/// `-no-runtime-uncompressed.exe`)⇒ **更早版本是被资产名天然挡掉的,不是靠 min_version**。
pub const ASSET_LEGACY_SUFFIXES: &[&str] = &[
    "-self-contained-compressed.exe",
    "-no-runtime-uncompressed.exe",
];

/// `win7BestEffort` 变体的名字段(hanxi `version/remote.go:56-60` 原注:「锚定
/// `PaperTodo-v{版本}-win-x64-` 前缀天然排除 win7BestEffort 变体(其形如
/// `PaperTodo-v3.31-win7BestEffort-win-x64-self-contained.exe`,win7 段插在版本号之后,
/// **后缀兜底匹配会误纳**,故必须精确匹配」)。
/// 百工 glob 是"前缀锚定 + 末段后缀锚定"(`bg-artifact/src/spec.rs:174-192`),
/// **表达不出这条锚定** ⇒ 同发布里它也能被 `ASSET_SELF_CONTAINED` 命中,挑中谁取决于
/// release 资产数组顺序(2026-12-06 实测 v3.40/v3.31 均为 no-runtime → self-contained →
/// win7BestEffort,self-contained 在前)。这条是本家第一拦路石,逐字判据见
/// `tests/papertodo_spec.rs::win7_variant_is_the_asset_rule_blind_spot`。
pub const WIN7_NAME_MARK: &str = "win7BestEffort";

/// 最新 GA 版本与它的三枚真实资产(2026-12-06 `releases/latest` 逐条读取,未下载包文件;
/// 大小取 API 的 `size`,摘要取 API 的 `digest`,**56 枚资产全部带 digest,缺摘要 = 0**)。
pub const LATEST_GA_TAG: &str = "v3.40";
pub const LATEST_GA_ASSET_SC: &str = "PaperTodo-v3.40-win-x64-self-contained.exe";
pub const LATEST_GA_ASSET_NR: &str = "PaperTodo-v3.40-win-x64-no-runtime.exe";
pub const LATEST_GA_ASSET_WIN7: &str = "PaperTodo-v3.40-win7BestEffort-win-x64-self-contained.exe";
/// v3.40 self-contained 的实测字节数与官方 sha256(API 原样,判据用它钉"摘要在场即硬校验")。
pub const LATEST_GA_SC_BYTES: u64 = 71_357_792;
pub const LATEST_GA_SC_SHA256: &str =
    "efe334e7cb23437d6623b154ba9a6e79dd1368eb04b6d49b30b82517994836fd";

/// 实测发布账(2026-12-06 单页 `per_page=100` 全量):条数 / 预发布数 / 资产数 / 缺摘要数。
pub const RELEASE_COUNT: usize = 21;
pub const PRERELEASE_COUNT: usize = 2;
pub const PRERELEASE_TAGS: &[&str] = &["v4.0.0-beta1", "v4.0.0-beta2"];
pub const ASSET_COUNT: usize = 56;
pub const ASSETS_WITHOUT_DIGEST: usize = 0;
/// tag 形制闸(hanxi `version/remote.go:52` `plainTag = ^v\d+(\.\d+){1,2}$` +
/// `:180` `if r.Draft || r.Prerelease || !plainTag.MatchString(...) { continue }`):
/// draft/prerelease/非规范 tag(如 `v2.0rc`)一律不入列表 ⇒ 雷达只认 stable 是同一事实的两面。
pub const TAG_PATTERN: &str = r"^v\d+(\.\d+){1,2}$";

// ───────────────────────── argv 词表(本家的前置取证项) ─────────────────────────

/// 一条公开命令行词的目的:**词形 / 上游效果 / 出处 / hanxi 是否真的往 exe 上带它**。
///
/// 出处两路同文交叉核对(缺一不算):
/// - 上游 README(v3.40)`README.md:203-221` 的「启动参数」代码块 —— 这是**公开支持的命令行**,
///   不是实现细节;`:221`「参数可以省略 `--`,并支持少量别名(`open` = `show`,`quit` = `exit`)」、
///   `:223`「程序已经在运行时再次带参数启动不会创建第二个进程,而是把命令转发给当前实例;
///   **无参数再次启动则显示并拉回全部纸片**」;
/// - 上游源码 `src/StartupCommand.cs`(v3.40):`:90-95` 是词表本体,`:136-137` +
///   `:133-138`(`Normalize` 剥 `--`/`/` 前缀并小写)是"省略 `--` 也能用"的实现,
///   `:18-20` 是 `--language` 的三个别名;`:36-86`(`Parse`)决定谁被认成命令、谁被当选项。
///
/// `baigong_uses` 列说的是**百工/hanxi 会往这个 exe 上带哪些参数**:hanxi 只带
/// `show` / `hide` / `exit` 三枚(`instance/instance.go:99-104,135-146`),其余是上游公开面,
/// 本托管不代做(新建纸片 = 替用户造数据,超出"托管启停"边界,`service.go` 无对应 RPC)。
pub struct Command {
    /// 上游规范词形(README 那一行的写法)。
    pub word: &'static str,
    /// 源码里的全部等价词形(`StartupCommand.cs:90-95` 的 match 分支,含省略 `--` 的裸词)。
    pub aliases: &'static [&'static str],
    /// 上游效果(源码落点)。
    pub effect: &'static str,
    /// 一手出处(文件:行)。
    pub proof: &'static str,
    /// hanxi 是否把它带在 exe 上(带在哪一行)。
    pub hanxi_sends: bool,
}

/// **argv 词表(取证结果,不是发明)**:六条命令词 + 一条界面语言选项。
pub const COMMANDS: &[Command] = &[
    Command {
        word: "show",
        aliases: &["show", "open"],
        effect: "找回全部纸片(上游 `ShowAllPapers()`,`src/AppController.cs:1179-1181`)",
        proof: "README.md:208,221 / StartupCommand.cs:90 / App.xaml.cs:172(空参数转发即此档)",
        hanxi_sends: true,
    },
    Command {
        word: "hide",
        aliases: &["hide"],
        effect: "收拢全部纸片,进程继续常驻(`HideAllPapers()`,`AppController.cs:1182-1183`)",
        proof: "README.md:209 / StartupCommand.cs:91 / instance.go:143-149",
        hanxi_sends: true,
    },
    Command {
        word: "toggle",
        aliases: &["toggle"],
        effect: "有显示则全部隐藏,全隐藏则显示(`AppController.cs:1185-1193`)",
        proof: "README.md:210 / StartupCommand.cs:92",
        hanxi_sends: false,
    },
    Command {
        word: "new-todo",
        aliases: &["new-todo", "todo"],
        effect: "新建一张待办纸(`AppController.cs:1195-1197`;`CreatesPaper` 见 :34-36)",
        proof: "README.md:211 / StartupCommand.cs:93",
        hanxi_sends: false,
    },
    Command {
        word: "new-note",
        aliases: &["new-note", "note", "paper"],
        effect: "新建一张笔记纸(`AppController.cs:1198-1200`)",
        proof: "README.md:212 / StartupCommand.cs:94",
        hanxi_sends: false,
    },
    Command {
        word: "exit",
        aliases: &["exit", "quit"],
        effect: "保存状态并退出(优雅通道;`AppController.cs:1201+`)",
        proof: "README.md:213 / StartupCommand.cs:95 / instance.go:96-104(QuitHook 投 exit)",
        hanxi_sends: true,
    },
    Command {
        // 词形写成 `--language` 本体;值(`<tag>`,如 en-US/zh-CN/ja-JP/ko-KR)由上游
        // `IsSeparateOptionValue`(StartupCommand.cs:132-139)判定:以 `-`/`/` 开头就不算值
        word: "--language",
        aliases: &["language", "lang", "default-language"],
        effect: "指定本次启动的默认界面语言(仅主实例冷启动生效、不写 data.json:`App.xaml.cs:43` \
                 ApplyStartupCultureOverride;`=`/`:` 内联写法见 `StartupCommand.cs:100-128`)",
        proof: "README.md:214,219 / StartupCommand.cs:18-20,48-66",
        hanxi_sends: false,
    },
];

/// **冷启动参数 = 零参数**(本家 `spec.process.args` 的取值依据,三条同向):
/// 1. hanxi 拉起自有实例时**一个参数都不带**:`instance/instance.go:126-130` 只填
///    `sup.Spec{Version, Exe, DetachFromJob}` —— 内核 `sup.Spec` 确有 `Args []string`
///    字段(`packages/go/supervisor/supervisor.go:102`),本家留空;原注 `:111`
///    「PaperTodo **无后台启动 CLI**,启动语义即"无参拉起 → 纸片出现在桌面 + 托盘常驻"」;
/// 2. 上游侧空参数首实例 = 正常启动(`App.xaml.cs:42` `StartupCommand.Parse(e.Args)`
///    的 `defaultWhenEmpty` 是 `None`,`src/StartupCommand.cs:34-38`)⇒ 不需要也不该造词;
/// 3. 信使通道带的词只在**二次拉起**上(`App.xaml.cs:49-54`:抢不到互斥体就把自己的
///    argv 经命名管道转发给主实例后自退),不属于托管生命周期,故不进 `process.args`。
pub const COLD_START_ARGS: &[&str] = &[];

/// 上游有没有"统一的程序主窗/设置枢纽":**没有**。一手 = v3.40 `README.md:192`
/// 「PaperTodo 没有主窗口。托盘是唯一的全局入口」+ `:196`「双击托盘图标 —— 显示并拉回全部纸片」。
/// **这一位不许被读成"该进程没有窗"**:`spec.has_main_window` 的判据是"引擎有没有可投优雅信号的
/// 自有顶层窗",而纸片/胶囊/设置正是该 PID 的顶层窗(`src/AppController.cs:1179-1193` 的
/// ShowAllPapers/HideAllPapers 直接作用在窗上)⇒ 本家 `has_main_window: true` 与本位 false
/// 同时成立:"入口形状"与"窗存在性"是两件事(判据在
/// `tests/papertodo_spec.rs::windowed_app_without_a_window_lookup`)。
pub const HAS_UPSTREAM_MAIN_WINDOW_HUB: bool = false;

/// hanxi 实际带过的三枚信使参数(逐条 `exec.Command` 的落点,argv 取证的"会带哪些"那半):
/// `instance/instance.go:137` `"show"`、`:145` `"hide"`、`:101` `"exit"`;
/// 拉起本体在 `instance/messenger.go:23` `exec.Command(exe, args...)` + `:24` 把工作目录
/// 钉在 exe 所在目录 + `:25-28` Start 后立即 `Release`(不 Wait、不进 Job,原注「请勿好心
/// 改成 Wait,否则唤窗/退出链路将被拖慢」)。全模块**没有第二处**往 PaperTodo.exe 上带参数:
/// `service.go:524` 那枚 `exec.Command("explorer.exe", dir)` 的宾语是资源管理器,不是本家。
pub const MESSENGER_WORDS: &[&str] = &["show", "hide", "exit"];

/// 全模块 env 注入点数量(hanxi `internal/modules/papertodo` 全目录
/// `grep -rn "cmd.Env|Setenv|Env:"` **零命中**;内核 `supervisor.go:109-111` 的 Env 位留空
/// = "cmd.Env 保持 nil 语义")⇒ `process.env` 为空有出处,不是漏填。
pub const ENV_INJECTION_POINTS: usize = 0;

// ─────────────────── 单实例 / 信使 / 提权(三条独立取证轴) ───────────────────

/// 裸命名互斥体名(hanxi `instance/probe_windows.go:12-14` 原注「上游 SingleInstanceHelper
/// 的裸互斥体名 —— 源码实证 `new Mutex(true, name)`,**无 `Global\` 前缀即会话 Local
/// 命名空间**,同用户同会话的 Hanxi 以同名 OpenMutex 可见」;一手核对:上游
/// `App.xaml.cs:49` `new SingleInstanceHelper("PaperTodo-SingleInstance-Mutex", …)`)。
/// 非 `Global\` ⇒ 与 quicklook(`QuickLook.App.Mutex`)/termora 同档:**不置
/// `Quirks::SINGLE_INSTANCE_GLOBAL`**,那句柄的声明位就是 `process.mutex` 本身。
pub const MUTEX_NAME: &str = "PaperTodo-SingleInstance-Mutex";
/// 信使用的命名管道名(一手:`App.xaml.cs:49` 第二参数 + `src/SingleInstanceHelper.cs:49-70`
/// `SignalPrimaryInstance`(JSON 编码 argv 写入管道)与 `:100-115` 服务端读取;
/// hanxi `instance/prober.go:30-33` 同记)。百工引擎的信使档位是 `Messenger::SecondInstance`
/// (`bg-artifact/src/spec.rs:398-409`:"同路径再拉一个实例,由上游单实例插件自己转发首次参数"),
/// 与 `NamedPipe{..}` 档不同 —— 管道的服务端/载荷归上游,百工不伪造帧。
pub const PIPE_NAME: &str = "PaperTodo-SingleInstance-Activate";
/// 探针权限位(hanxi `instance/probe_windows.go:20-23`:刻意只申请 `SYNCHRONIZE`,
/// `ERROR_FILE_NOT_FOUND` 等任何失败一律视为不存在)⇒ 就绪/存活判据是**句柄在场**,
/// `ReadyProbe` 装不下这一因子(`bg-artifact/src/spec.rs:472-490` 的互斥体单因子档,
/// openidea/rufus 同判据)⇒ `ready_probe: None` 不是"没有就绪面"。
pub const READY_BY_MUTEX_ONLY: bool = true;

/// 提权取证三条:
/// 1. 上游 `app.manifest`(v3.40 原文 12 行)**只有 dpiAware/dpiAwareness 两项,
///    没有 `trustInfo`/`requestedExecutionLevel`** ⇒ Windows 默认 asInvoker;
///    构建侧 `PaperTodo.csproj:25` `<ApplicationManifest>app.manifest</ApplicationManifest>`
///    确认这份清单就是打进 exe 的那份,`:4` `OutputType=WinExe`(GUI 子系统,无控制台);
/// 2. hanxi papertodo 全包 `grep -rn "elevat|runas|requireAdministrator|740"` 零命中
///    (对照 bcu/rufus/airsnip 各家都有专职提权注释),`platform` 侧的提权通路本家一次都没调;
/// 3. 装配根 `run_elevated`/`is_elevated` 在 `crates/bg-app`/`crates/bg-process` **零消费点**
///    (`MODULES.md §6.3` 第 3 行,2026-12-06 重跑)⇒ 依赖提权的动作才需要留 `Unwired`,
///    本家六条动作没有一条以提权为实现面,故这条缺口**不降级任何动作**(任务书引擎事实 3)。
pub const ELEVATION_EVIDENCE: &str =
    "app.manifest(v3.40)无 requestedExecutionLevel ⇒ asInvoker;hanxi papertodo 全包 elevate/runas 零命中";

// ───────────────────────── 数据落点与卸载后果(最要命的一条) ─────────────────────────

/// 便签数据文件名(四件,全部落在 **exe 同目录**):
/// - `data.json` / `data.backup.json`:一手 = 上游 `src/StateStore.cs:25-27` 公有构造把
///   `dataDirectory` 取 `AppContext.BaseDirectory`,`:35-36` 拼出这两个名字(备份件即
///   hanxi 原注「写盘前自动快照备份」的落盘处,`instance/instance.go:95-97`);
///   hanxi 侧同认(`version/manager.go:25` `dataFileName = "data.json"` 原注「与 exe 同目录,
///   **卸载必须保留**」、`models.go:48` `Dir`「托管目录(exe 与 data.json 同目录)」);
/// - `note-assets.lmdb`:一手 = 上游 `src/NoteImageStore.cs:43`
///   `Path.Combine(AppContext.BaseDirectory, "note-assets.lmdb")`(图片库),
///   hanxi `version/manager.go:59` 同记;
/// - `plugins/`:hanxi `version/manager.go:59` 与 `service_surface_test.go:178-185`
///   (夹具按盘上实况造 `plugins/x.js`,验证卸载后仍在)两证。
///
/// 便携构建的解析根另有分支:`src/AppDataDirectory.cs:5-10`「Store/MSIX builds use a stable
/// writable LocalAppData directory」只在 `PAPERTODO_STORE_BUILD` 编译期开关下生效,
/// `:47` 便携路径恒 `AppContext.BaseDirectory` —— **GitHub Releases 交付的绿色 exe 属后者**,
/// 所以本家数据"随套件目录走"是一手实证,不是 MODULES.md 行口径的转述。
pub const DATA_FILES: &[&str] = &[
    "data.json",
    "data.backup.json",
    "note-assets.lmdb",
    "plugins",
];

/// hanxi 卸载的**清理名单**(`version/manager.go:344-359` 原注「只删 exe / 备份 / 历史中转残留 /
/// hanxi-meta,**刻意保留 data.json、note-assets.lmdb、plugins/ 等用户创作内容**——便签不是
/// 缓存而是数据本体,误删即事故」;`service.go:275-276` 同文;前端承诺
/// `papertodo.ts:164-170,303,309` 三处一致:「只删除程序本体与托管元信息——你的便签数据
/// 将原地保留」)。`manager.go:359` 的 `os.Remove(dir)` 在目录非空时静默失败,即"目录留着、
/// 数据留着"。
pub const UNINSTALL_VICTIMS: &[&str] = &[
    "PaperTodo.exe",
    "PaperTodo.exe.bak",
    "PaperTodo.exe.download-tmp",
    "hanxi-meta.json",
];

/// 百工引擎的卸载实际做的事(`bg-artifact/src/tree.rs:328-344` `Tree::uninstall`:
/// `std::fs::remove_dir_all(版本目录)` + 指针清空;装配根两条入口共用这一处,
/// `crates/bg-app/src/bootstrap.rs:1727-1768`)⇒ **没有"按名单删程序件、留数据件"的通路**,
/// `residue = DirOnly` 在本家因此是"目录整体没"而不是 hanxi 的"只删程序"。
/// 这条差异的机主可见后果(`spec.rs::uninstall_advisory` 承载,判据在
/// `tests/papertodo_spec.rs::deleting_the_managed_dir_deletes_the_notes`):
/// **删托管目录会连便签一起删,且不可恢复** ⇒ 话术必须先给迁出路径(那颗钮 = `open_dir`)。
pub const BAIGONG_UNINSTALL_IS_DIR_ALL: bool = true;

/// 数据是否跨版本共享:**否**。hanxi 靠固定单目录做到"升级不迁移数据"
/// (`version/manager.go:57-64` 包注 + `:449-466` `swapInExe` 只换 exe);百工引擎只有
/// "版本目录隔离"一种落位形态(`tree.rs:389-394` + `tree_prefix` 必带版本段)⇒
/// 每个托管版本各有一份 `data.json`,**切换版本 = 换一叠便签**,这是引擎档位缺口
/// (补位归属见本文件头注与交付汇报),不许拿"共享数据"的说法在话术里抹平。
pub const DATA_SHARED_ACROSS_VERSIONS: bool = false;

/// hanxi 侧"数据在册"的可回读判据(`version/manager.go:130-132,433-435`:同目录 stat
/// `data.json` 存在且非目录 ⇒ `HasData = true`;徽标文案 `papertodo.ts:297-299`
/// 「便签数据在册 / 当前没有便签数据」)。方言把它原样投影,给卸载前那句"你有没有数据"。
pub const DATA_PROOF_FILE: &str = "data.json";

// ───────────────────────────── 变体与运行时依赖 ─────────────────────────────

/// 运行库变体(hanxi `version/models.go:9-18`;持久化在 `<状态目录>/papertodo.json`
/// 的 `variant` 键,`store.go:12-24`,默认 self-contained,`service.go:30`)。
pub const VARIANT_SELF_CONTAINED: &str = "self-contained";
pub const VARIANT_NO_RUNTIME: &str = "no-runtime";
/// no-runtime 依赖的 WindowsDesktop.App 主版本(hanxi `version/models.go:13-15`
/// `RequiresDesktopMajor = "10"` 原注「.NET 运行时不跨大版本回退」;探测实现
/// `version/dotnet_windows.go:14-20` 直读 `C:\Program Files\dotnet\shared\Microsoft.WindowsDesktop.App`,
/// `:61-63` 按主版本判定,**不依赖 dotnet CLI**)。
pub const REQUIRES_DESKTOP_MAJOR: &str = "10";
/// 两版体积实测(v3.40 API 的 size:self-contained 71,357,792 B ≈ 71MB;
/// no-runtime 2,432,123 B ≈ 2.4MB;前端选项文案 `papertodo.ts:236-237` 同数)。
pub const VARIANT_SELF_CONTAINED_BYTES: u64 = 71_357_792;
pub const VARIANT_NO_RUNTIME_BYTES: u64 = 2_432_123;
/// 单次下载预算(hanxi `version/manager.go:37-39` `fetchBudget = 15 * time.Minute`,
/// 原注「self-contained 变体 ~71MB,比 zip 族模块更长」)—— 百工侧下载超时归引擎
/// (`bg-artifact/src/fetch`),本位只作体积/时长口径的取证。
pub const FETCH_BUDGET_SECS: u64 = 900;

// ───────────────────────────── 监督数值(逐条对 hanxi) ─────────────────────────────

/// 优雅退出宽限 3000ms(hanxi `instance/instance.go:26-29` `closeGracePeriod = 3 * time.Second`
/// 原注「便签含图片库落盘稍重」;消费点 `:151-157` Quit → `stopWithGrace(closeGracePeriod)`)。
/// 家族基准是 2000,本家高一档 ⇒ 必须显式声明(`bg-artifact/src/spec.rs:300-306` 的
/// 3000 档清单点名 papertodo)。
pub const GRACE_MS: u64 = 3000;
/// 冷启动就绪上限(hanxi `service.go:27` `readyTimeout = 20 * time.Second` 原注
/// 「单实例互斥体出现」;消费点 `service.go:418-423` 超时话术带变体提示)。
/// 轮询间隔 100ms 在上游探针 `instance/probe_windows.go:43`(`WaitForReady` 每 100ms 复探,
/// 末位再补一次),百工内核基准 150ms(`packages/go/supervisor/engine.go:19-20`),差异只影响
/// 检测延迟,不改判据形状 ⇒ 本位只声明超时,不声明间隔。
pub const READY_TIMEOUT_MS: u64 = 20_000;
/// 外部实例感知轮询(hanxi `service.go:28` `watchInterval = 5 * time.Second`;
/// 消费点 `service.go:95-105` activate 起 ticker 调 `engine.RefreshExternal()`)
/// ⇒ `Quirks::EXTERNAL_INSTANCES` 的实证来源:这一页真会出现 external 态。
pub const WATCH_INTERVAL_MS: u64 = 5_000;
/// 「随宿主退出」开关默认值(hanxi `store.go:19,28` `followOnExit: false // 默认 false：
/// 独立运行，不随 Hanxi 退出` + `service.go:415` `Detached: !s.store.GetFollowOnExit()`)
/// ⇒ `detached_ok: true` 的出处;前端选项文案 `papertodo.ts:322-329`。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;
