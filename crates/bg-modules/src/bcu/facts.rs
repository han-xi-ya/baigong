//! bcu 方言判据 —— **全是纯函数,零 IO、零进程、零网络**(档案 #32:判据要能离线钉住)。
//!
//! 为什么这些不进 Spec:声明面(`bg_artifact::spec::Spec`)只能表达"挑哪个包、怎么起、
//! 怎么停",而 bcu 的四条上游怪癖是**判定逻辑**——
//! ① 版本号权威来源是资产名而不是 tag;② 同一 release 并挂两种形态(portable/fdd);
//! ③ 双层 exe 锚点(外层是接力启动器,绝不能当生命周期锚点);④ 官方摘要硬闸
//! (缺 sha256 整条 release 出局)。四处逐条配 hanxi/上游出处,改动前先读注释。
//!
//! 本文件被 `tests/bcu_spec.rs` 以 `#[path]` 直接编进测试 crate(bcu 还没进 `lib.rs`,
//! 注册行由主会话代加),因此**这里不许出现 `crate::` 路径**;需要 spec 的取值时
//! 用 `super::spec`(真实 crate 里 `super` = `crate::bcu`,测试 crate 里 = 测试根,两边同名兄弟模块)。

use bg_artifact::fetch::Asset;

// ── 身份与落位常量(逐条一手出处)────────────────────────────────────────
/// 版本根目录里的外层可执行文件名 = **官方接力启动器**,不是真身。
/// 一手实证(2026-12-06 GitHub Contents API 取 `publish.bat` @ tag v6.2):
/// `publish.bat:39` `copy bin\launcher\BCU-launcher.exe "%publish%\BCUninstaller.exe"`
/// ——根目录那枚 exe 是 C++ 写的 `BCU-launcher.exe` 改名的;hanxi 同口径
/// `bcu/version/manager.go:23` `exeName = "BCUninstaller.exe"`。
pub const EXE_OUTER: &str = "BCUninstaller.exe";

/// 真身相对版本根的落位路径 —— **托管启动/唤窗只准指它**。
/// 一手实证:上游 `source/BCU-launcher/main.cpp:95`
/// `p = ExePath() + L"\\win-x64\\BCUninstaller.exe";`(启动器自己也是这么找真身的);
/// 二手实证:hanxi `bcu/version/manager.go:55` `innerExeRel` + `manager.go:45-51`
/// 真机实录(2026-09-06):外层执行后拉起内层并约 20ms 自退。
/// 为什么外层不能当锚点见本文件 [`resolve_exe`] 的注释。
pub const EXE_INNER_REL: &str = "win-x64/BCUninstaller.exe";

/// 上游启动器在 32 位系统上会改挑这一枚(`main.cpp:104` `L"\\win-x86\\BCUninstaller.exe"`)。
/// **百工侧刻意不把它列进候选**:上游 `publish.bat:35` 原文「Since BCU is now on .NET8,
/// realistically only Arm64 and x64 Windows systems are supported now, so there's no
/// point in building x86」→ 6.x 的发布物里根本没有 win-x86 目录,加了就是无源之水。
/// 记在这里只为后人别把它当遗漏(5.x 时代才有的形态)。
pub const EXE_INNER_X86_REL: &str = "win-x86/BCUninstaller.exe";

/// 便携设置/卸载历史文件名。一手实证:`source/PortableSettingsProvider/PortableSettingsProvider.cs`
/// `:26` `ApplicationName => Path.GetFileNameWithoutExtension(Application.ExecutablePath)`、
/// `:97-101` `GetAppSettingsFilename() => ApplicationName + ".settings"`、
/// `:89-95` `GetAppSettingsPath() => new FileInfo(Application.ExecutablePath).DirectoryName`
/// —— **设置与卸载历史写在 exe 同目录**,这正是 hanxi `manager.go:42-43`
/// (`settingsName = "BCUninstaller.settings`,「与 exe 同目录,导入/整部迁移时一并携带」)
/// 与 `bcu.ts:113`「该版本隔离目录（含卸载历史与设置数据）将被删除，不可恢复」的上游依据。
pub const SETTINGS_NAME: &str = "BCUninstaller.settings";

/// 版本树目录前缀(hanxi `manager.go:24-28`:`treeEntryName = "bcu"`、
/// `dirPrefix = treeEntryName + "_"`,历史布局实测 `bcu_6.2.0` / `bcu_imported-<哈希>`)。
pub const TREE_PREFIX: &str = "bcu_";

/// 单实例互斥体名。**上游源码原文**,不是猜的:
/// `source/BulkCrapUninstaller/EntryPoint.cs:29`
/// `private const string MUTEX_NAME = @"Global\BCU-singleinstance";`(2026-12-06 Contents API 取回),
/// `:53` `new Mutex(true, MUTEX_NAME, out var createdNew)`;`Global` 前缀 = 跨会话可见
/// (hanxi `bcu/instance/probe_windows.go:11-13` 同值)。
pub const SINGLE_INSTANCE_MUTEX: &str = "Global\\BCU-singleinstance";

/// 上游仓库页。hanxi `bcu/version/remote.go:24-25`(owner=`BCUninstaller`/name=`Bulk-Crap-Uninstaller`,
/// 原注记「仓库已被重命名过(Klocman 名下 301 到组织名下),常量记最终归属」);
/// 2026-12-06 实测 `api.github.com/repos/BCUninstaller/Bulk-Crap-Uninstaller/releases?per_page=100`
/// → HTTP 200、72 条 release,身份成立。
pub const REPO_URL: &str = "https://github.com/BCUninstaller/Bulk-Crap-Uninstaller";

/// 冷启动就绪上限 25s(hanxi `bcu/service.go:29` `readyTimeout = 25 * time.Second`
/// 原注「自包含 .NET 首次启动慢于 tauri,放宽」;前端 `bcu.ts:187` 同口径「约 3~10 秒」+ 余量)。
/// **为什么不在 `ReadyProbe` 里表达**:bcu 的就绪因子是"互斥体在场"
/// (`service.go:453` `engine.WaitReady(readyTimeout)` → `instance/probe_windows.go:32-41` 轮询
/// `OpenMutex`),而 `ReadyProbe` 只有进程名/端口两种因子(见
/// `bg_artifact::spec::ProcessRule::ready_probe` 的"互斥体单因子本结构装不下"批注),
/// 故与 openidea 同档:句柄名进 `ProcessRule::mutex`,时长记在本方言位,等契约轮补因子。
pub const READY_TIMEOUT_MS: u64 = 25_000;

/// 外部实例感知轮询间隔(hanxi `service.go:30` `watchInterval = 5 * time.Second`;
/// 消费点 `service.go:95-108` 的 ticker → `engine.RefreshExternal()`)。
/// 百工侧的 external 校正由装配根总览轮询承担,本位是**事实记录 + 方言重入节奏**。
pub const EXTERNAL_WATCH_INTERVAL_MS: u64 = 5_000;

// ── 资产形制(实测于 2026-12-06 的 GitHub API 全量拉取,per_page=100 → 72 条)──
/// 主资产:自包含便携 zip(内嵌 .NET 8 桌面运行时,实测 79~80MB)。
/// glob 化表达 hanxi 的锚定正则 `remote.go:50`
/// `(?i)^bcuninstaller_([0-9]+(?:\.[0-9]+)+)_portable(?:-x64)?\.zip$`:
/// 中间留 `*` 是为了同时收下实测两形态 —— `BCUninstaller_6.2.0_portable.zip` 与
/// `BCUninstaller_6.0.0_portable-x64.zip`(v6.0 那一枚真带 `-x64`,见 §"实测形制全谱")。
/// **glob 比正则宽**:它放行 `_portable-any.zip` 这类上游从未产出的名字,
/// 收紧靠 [`variant_of`] + [`asset_version`] + [`official_sha256`] 三道闸(方言侧),
/// 缺口已在测试里钉成"已知边界噪声",不许当已收口。
pub const PORTABLE_PATTERN: &str = "BCUninstaller_*_portable*.zip";

/// 可选变体:框架依赖精简版(实测 10~12MB,需本机 .NET 桌面运行时)。
/// hanxi `remote.go:55` `(?i)^bcuninstaller_([0-9]+(?:\.[0-9]+)+)_(net[0-9]+\.[0-9]+)-windows[0-9.]+\.zip$`。
pub const FDD_PATTERN: &str = "BCUninstaller_*_net*-windows*.zip";

/// 一个 release 里的资产形态。bcu 是 hanxi 侧唯一把**运行时探测接进下载选型**的一家
/// (`bcu.ts:70` `hasNet8 ? 'fdd' : 'portable'`);同款探测件另两家有,但用途不同 ——
/// litemonitor `service.go:525-528`、papertodo `service.go:332-335` 只把它并入状态快照
/// (`hasDesktop8`/`hasDesktop10` 警示档,`litemonitor.ts:7`),不决定下哪个资产。
/// (改口留痕:本行原写"本项目唯一'下载哪个资产取决于本机环境'的模块",那是照抄
/// `spec-draft-b.md:63` 的口径;实测后收窄 —— 探测面另两家有,接进选型才是 bcu 独有。)
/// 正因为选型取决于本机,形态必须做成可判定的函数,而不是让 UI 猜。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// 自包含便携(`_portable.zip` / `_portable-x64.zip`)——百工今天唯一能解包落位的形态。
    Portable,
    /// 框架依赖精简版(`_net8.0-windows….zip`)。
    Fdd,
    /// 便携 7z(`_portable.7z`)。**上游 v6.3 起这是主形态,而百工解不了**
    /// (`bg-artifact/src/tree.rs:250` `AssetRule::Portable7z => Err("7z 链待波3")`)
    /// ⇒ 判得出来但不许进安装链,测试钉住这条出局。
    Portable7z,
    /// 安装版 `_setup.exe`(写系统卸载表、需提权,与"便携托管"不是一条路)。
    Installer,
    /// 汉化包 `Localisation_Pack_*.zip` / `BCU_Localisation_Pack_*` / `BCU.Localisation.Pack.*`
    /// ——实测三种写法并存,一律不是可安装资产(hanxi 靠锚定正则天然排除)。
    Localisation,
    /// 其余噪声(SHA256SUMS、签名、`BCUninstaller_X_archive.zip` 实测 2 枚)。
    Other,
}

/// 资产名 → 形态。判据逐字照 hanxi 两条正则(`remote.go:50`、`:55`)+ 实测形制全谱。
/// **大小写不敏感**(上游偶有 `Localisation_Pack` 这种首字母大写,GitHub 资产名区分大小写
/// 但形制判定不该跟着抖),与 [`bg_artifact::spec::glob_match`] 同一口径。
pub fn variant_of(name: &str) -> Variant {
    let n = name.to_ascii_lowercase();
    if ends_with_any(&n, &["_portable.zip", "_portable-x64.zip"]) {
        return Variant::Portable;
    }
    if n.ends_with("_portable.7z") {
        return Variant::Portable7z;
    }
    if fdd_shape(&n) {
        return Variant::Fdd;
    }
    if n.ends_with("_setup.exe") || n.ends_with(".exe") {
        return Variant::Installer;
    }
    if n.contains("localisation") {
        return Variant::Localisation;
    }
    Variant::Other
}

/// 精简版形制判定:`…_net<maj>.<min>-windows<build…>.zip`。
/// 目标框架要**取出来**(hanxi 把 `net[0-9]+\.[0-9]+` 作捕获组的理由:运行时推荐按主版本匹配,
/// `dotnet_windows.go:61-72` `HasDesktopRuntimeMajor` ——「.NET 运行时不跨大版本回退,
/// 装了 9.x 也跑不起来 8.0 目标」),见 [`target_framework`]。
fn fdd_shape(n: &str) -> bool {
    let Some(rest) = n.strip_prefix("bcuninstaller_") else {
        return false;
    };
    // rest = "<ver>_<framework>-windows<build>.zip"
    let Some(idx) = rest.find("_net") else {
        return false;
    };
    let tail = &rest[idx + 1..];
    tail.starts_with("net") && tail.ends_with(".zip") && tail.contains("-windows")
}

/// 从精简版资产名取目标框架(如 `net8.0`);非精简版返回 `None`。
pub fn target_framework(name: &str) -> Option<String> {
    let n = name.to_ascii_lowercase();
    if !fdd_shape(&n) {
        return None;
    }
    let rest = &n[n.find("_net")? + 1..];
    let dash = rest.find("-windows")?;
    Some(rest[..dash].to_string())
}

/// 从资产名取**完整版本号**(`6.2.0` / `6.1.0.1` / `5.9.0`)。
/// 这是 bcu 版本号的权威来源:hanxi `bcu/version/models.go:5-6` 包注释原文
/// 「tag 只有两段（v6.2），真实版本号在资产名（6.2.0 / 6.1.0.1 三段或四段），
/// 本包以资产名版本号为准、tag 只做一致性校验」。
/// **实测补充(2026-12-06 全量 72 条)**:tag 两段只占 50 条,另有 22 条是三段 tag
/// (`v5.8.3` 与资产名 `5.8.3` 全等)——"tag 恒两段"是旧版印象,别照抄。
pub fn asset_version(name: &str) -> Option<&str> {
    if !matches!(variant_of(name), Variant::Portable | Variant::Fdd) {
        return None;
    }
    // 在**原名**上切,不回声小写副本(否则返回值为局部串借用,编译不过且白拷贝一次)
    let tail = strip_prefix_ci(name, "BCUninstaller_")?;
    // portable: "6.2.0_portable.zip" → 切第一个 '_';fdd: "6.2.0_net8.0-windows….zip" 同形
    let ver = tail.split('_').next()?;
    is_plain_version(ver).then_some(ver)
}

/// 大小写不敏感的剥离前缀(返回**原串**切片,零拷贝)。
fn strip_prefix_ci<'a>(hay: &'a str, needle: &str) -> Option<&'a str> {
    if hay.len() >= needle.len() && hay.is_char_boundary(needle.len()) {
        hay[..needle.len()]
            .eq_ignore_ascii_case(needle)
            .then(|| &hay[needle.len()..])
    } else {
        None
    }
}

/// 版本形状闸:3~4 段纯数字(hanxi `remote.go:57-58` `plainVersionRe = ^\d+(\.\d+){2,3}$`)。
/// **两段名(实测 v5.8 及更早的 `BCUninstaller_5.8_portable.zip`)在这一闸出局** ——
/// 不是 bug:hanxi 用它同时筛目录名与账本令牌(`manager.go:38-40`),放宽就要在版本树上
/// 处理 `5.8` 与 `5.8.0` 同版本异目录的双记账。
pub fn is_plain_version(v: &str) -> bool {
    let mut segs = 0usize;
    for part in v.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    (3..=4).contains(&segs)
}

/// tag 与资产版本号的一致性闸(hanxi `remote.go:116-124` `matchTagPrefix` 逐字移植):
/// tag 去 `v` 后必须是资产版本号的**按段前缀**(`v6.2`→`6.2.0` ✓、`v6.1`→`6.1.0.1` ✓、
/// `v5.8.3`→`5.8.3` ✓),原注「防未来串版」。
/// 刻意不是 `contains`:`v6.2` 配 `6.20.0` 用 contains 会误放行,按段前缀不会。
pub fn tag_matches_asset(tag: &str, asset_version: &str) -> bool {
    let t = tag.trim().trim_start_matches('v');
    !t.is_empty() && (asset_version == t || asset_version.starts_with(&format!("{t}.")))
}

/// 官方摘要闸(hanxi `remote.go:31-33` `digestPrefix = "sha256:"` + `:218-221`
/// 「sha 长度不足 64 一律不选」+ `manager.go:222-227`「缺失一律拒装,不做无校验安装」)。
/// GitHub API 的 `asset.digest` 恒为 `sha256:<hex>`;实测 72 条 release 的 70 枚便携资产里
/// **只有 4 枚带 digest**(v5.8 及更早没有)——这条闸不是装饰,是版本表短的直接原因,
/// hanxi `bcu.ts:197` 的对外话术就写着「2024 年末前的旧版本无官方哈希不入列表（完整性第一优先）」。
pub fn official_sha256(digest: Option<&str>) -> Option<String> {
    let d = digest?.trim().to_ascii_lowercase();
    let hex = d.strip_prefix("sha256:").unwrap_or(&d);
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.to_string())
}

/// 一条 release 里合格的便携主资产(形制 + 版本形状 + tag 一致 + 官方摘要,四闸串起来)。
/// hanxi 的对应链:`remote.go:176-179`(主资产选不出 ⇒ **整条 release 不入列表**)+
/// `remote.go:205-225` `pickAsset`。**为什么主资产缺失不能降级成"只挂精简版"**:
/// `remote.go:174-175` 原注「首选形态的完整性不能降级」。
pub fn pick_portable<'a>(assets: &'a [Asset], tag: &str) -> Option<&'a Asset> {
    assets.iter().find(|a| {
        variant_of(&a.name) == Variant::Portable
            && asset_version(&a.name).is_some_and(|v| tag_matches_asset(tag, v))
            && official_sha256(a.digest.as_deref()).is_some()
    })
}

/// 同一 release 里合格的精简版变体(`hanxi remote.go:191-197`:不合格只把变体字段置空,
/// **不影响主资产入列表**;`version/models.go:17` 原注「digest 缺失时不提供（FddName 为空）」)。
pub fn pick_fdd<'a>(assets: &'a [Asset], tag: &str) -> Option<&'a Asset> {
    assets.iter().find(|a| {
        variant_of(&a.name) == Variant::Fdd
            && asset_version(&a.name).is_some_and(|v| tag_matches_asset(tag, v))
            && official_sha256(a.digest.as_deref()).is_some()
    })
}

/// 变体短词(展示档)。hanxi 两处同值:`bcu.ts:33-35` `variantLabel`
/// (`variant === 'fdd' ? '精简版' : '便携版'`)与 `service.go:254-258` 下载成功通知里的
/// `label := "便携版"; if p.Variant == version.VariantFdd { label = "精简版" }`。
/// 词面单源在这里,方言与装配根都引它,不再各抄一份(`bg_artifact::spec` 的"差异只进数据"同族)。
pub const VARIANT_PORTABLE_LABEL: &str = "便携版";
/// 见 [`VARIANT_PORTABLE_LABEL`](精简版 = 框架依赖变体)。
pub const VARIANT_FDD_LABEL: &str = "精简版";

/// 本机装了 .NET 8 桌面运行时 → 推荐精简版(省 ~60MB),否则自包含便携版。
/// 出处:`bcu.ts:68-70` `recommendedVariant = dotnetEnv.hasNet8 ? 'fdd' : 'portable'`、
/// `bcu/models.go:19-21` `HasNet8`「是否装有 .NET 8 桌面运行时（BCU 6.x 目标框架）」、
/// `bcu/service.go:290-299` `GetDotnetEnvironment`。
/// **实测缺口**:v5.9 的精简版目标是 `net6.0`(实测资产名 `BCUninstaller_5.9.0_net6.0-windows10.0.18362.0.zip`),
/// 而 hanxi 只报 `HasNet8` 一个布尔 ⇒ 给 5.9 推荐 fdd 时判据是错的。
/// 百工侧按 [`target_framework`] 逐资产核对,不许拿全局布尔冒充逐版本事实。
pub fn recommended_variant(has_desktop_net8: bool) -> Variant {
    if has_desktop_net8 {
        Variant::Fdd
    } else {
        Variant::Portable
    }
}

/// **双层锚点解析**:真身优先、老布局回退外层启动器。
/// 纯形状判定(真实文件探测在装配根/`tree`),便于离线钉死优先级。
/// 为什么绝不能反过来(实测教训,hanxi `manager.go:45-51` 2026-09-06 真机实录 +
/// `instance/prober.go:27-33` 同文):外层 launcher 拉起内层后约 20ms 自退,
/// 外层当锚会被 supervisor 的 external-takeover 分支误判成"外部实例接管"
/// (`packages/go/supervisor` 的 wait 分类:我方进程秒退 + 互斥体存活),
/// 而真身诞生在 JobObject 绑定之前 ⇒ `KILL_ON_JOB_CLOSE` 管不到它 ⇒ 托管能力全失。
/// 上游启动器自己也是这么找真身的:`main.cpp:95`(见 [`EXE_INNER_REL`])。
pub fn resolve_exe(has_inner: bool, has_outer: bool) -> Option<&'static str> {
    if has_inner {
        Some(EXE_INNER_REL)
    } else if has_outer {
        Some(EXE_OUTER)
    } else {
        None
    }
}

/// 空闲自动退出恒假 —— **产品裁决,不是欠账**。
/// hanxi `bcu/service.go:112-114` 原文:「shouldIdleQuit 固化 BCU 不因空闲自动退出的产品约束;
/// 生产代码不启动空闲巡检」,函数体 `return false`(与 flclash `service.go:117-119` 同族)。
/// 参数形状照 ccswitch 阈值档保留(快照/开关/时长),这样将来翻裁决时判据不用重写;
/// 签名带 `#[allow(clippy::needless_pass_by_value)]` 级别的"读而不用"是刻意的负裁决表达。
pub fn should_idle_quit(_instance_running: bool, _follow_on_exit: bool, _idle_ms: u64) -> bool {
    false
}

/// "随宿主退出"开关的默认档:关(= 工具独立运行,活过百工)。
/// hanxi `bcu/store.go:15-17` `followOnExit bool // 默认 false：独立运行,不随 Hanxi 退出`、
/// `:26` 构造时显式置 false、`service.go:450` `Start(... Detached: !s.store.GetFollowOnExit())`。
/// 与 spec.rs 的 `process.detached_ok = true` 是同一条事实的两面。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;

/// 「打开位置」的目标必须是**目录**,绝不能是 exe。
/// hanxi `bcu/service.go:377-378` 原文:「刻意不复用 AppService.OpenPath:其
/// `explorer.exe <file>` 语义在文件对象上是"执行"而非"打开"(markeron「打开安装目录」
/// 按钮的事故教训:传 exe 路径直接启动了程序)」;`:391-405` 落点是显式 `os.Stat` + `IsDir` 双验。
/// 对 bcu 这条尤其致命:目标文件就是"会改机器状态的卸载器"本身。
/// 返回 `Err(拒因)` 而不是 panic:调用方(装配根)要把拒因原样上屏。
pub fn explorer_open_target(path: &str) -> Result<&str, &'static str> {
    let p = path.trim();
    if p.is_empty() {
        return Err("目录路径不能为空");
    }
    if p.to_ascii_lowercase().ends_with(".exe") {
        return Err("目标是文件不是目录:explorer 传 exe 会执行它,不是打开它所在目录");
    }
    Ok(p)
}

/// 卸载动作**不许**出现的冒充词。bcu 的 `uninstall` 只删百工托管的版本目录
/// (hanxi `service.go:304-321` `RemoveVersion` → `version/manager.go:308-316` `Remove`
/// = Tree 的 rename 隔离后删除),**不是**把机器上的软件卸掉;
/// 真卸载发生在 BCU 自有窗口内,由用户操作(hanxi `bcu/module.go:7` 包注释原文
/// 「卸载操作在 BCU 自有窗口内完成（界面完整，无内嵌分叉）」、
/// `bcu.ts:177` 「BCU 正在运行：批量卸载在其窗口内完成」、
/// `docs/refactor/MODULES.md:58` 「保留；不用执行真实软件卸载来证明托管可用」)。
/// 测试用它扫全表话术,防"已卸载/已清除残留"这类把调起写成做成的措辞(档案 #32)。
pub const FORBIDDEN_UNINSTALL_CLAIMS: &[&str] = &[
    "已成功卸载",
    "卸载成功",
    "已卸载软件",
    "已全部卸载",
    "已清除残留",
    "残留已清理",
    "已卸载该程序",
    "保证卸载",
];

/// 卸载前必须先停实例的话术要点(hanxi `service.go:313` 「版本 %s 正在运行，请先退出」、
/// `bcu.ts:205` `uninstallRunningHint: '请先退出 BCU'`)。
pub const UNINSTALL_RUNNING_GUARD_MARK: &str = "请先退出";

/// 外部实例不被百工强杀(hanxi `service.go:470-480` `Quit` 原文:「external 状态不越权强杀
/// （互斥体探测拿不到 PID）：仅返回人性化指引」;`bcu.ts:164` external 档「外部实例请在
/// BCU 窗口内关闭」)。百工侧的强杀入口只有平台级 `terminate_external` 那一颗,
/// **通用「退出」钮对 external 态必须是指引不是动作**。
pub const EXTERNAL_QUIT_GUIDE: &str = "外部实例请在 BCU 窗口内关闭";

/// 大小写不敏感的后缀表匹配。
fn ends_with_any(hay: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| hay.ends_with(n))
}
