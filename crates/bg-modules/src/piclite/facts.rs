//! piclite(PicLite 图轻,本地图片/GIF 压缩工具)的方言判据 —— **全是纯函数与冻结事实,
//! 零 IO、零进程、零网络**(档案 #32:判据必须能在没有上游的机器上复跑)。
//!
//! # 为什么这些不进 Spec
//! 声明面只会说"挑哪个包、怎么起、怎么停",本家有四条装不进字段的事实 ——
//! ① **业务性质线**:图片压缩/转换/封面是上游自有界面的功能,百工侧零个此类动词
//!   (禁词表与判据见 [`FORBIDDEN_IMAGE_WORDS`] 一侧);
//! ② 上游资产矩阵(83 条 release / 916 枚资产逐字实测)与 hanxi 两遍筛、引擎一遍 glob
//!   的对账(便携 zip 线**恒定名不带版本**,引擎选不出来);
//! ③ 无优雅退出通道这一事实链(上游 prevent_close + 无 CLI + 无命令管道 ⇒
//!   `QuitSignal::Immediate`,在册第三家);
//! ④ 上游自带的两条**机器可驱动面**(`--mcp` stdio 服务与内置 updater)——它们决定了
//!   `process.args` 恒空与"托管副本可能被自更新改写"这两条登记。
//!
//! 本文件被 `tests/piclite_spec.rs` 以 `#[path]` 直接编进测试 crate(piclite 的
//! `pub mod piclite;` 注册行由主会话代加,lib.rs 归他人),因此**这里不许出现 `crate::`
//! 路径**;需要 spec 取值时用 `super::spec`(真实 crate 里 `super` = `crate::piclite`,
//! 测试 crate 里 = 测试根,两边都是同名兄弟模块 —— bcu/ccswitch 同法)。

use bg_artifact::fetch::Asset;

// ── 身份与落位常量(逐条一手出处)──────────────────────────────────────

/// 上游 Tauri identifier。一手实证(2026-12-07 Contents API 取 `src-tauri/tauri.conf.json`
/// @ main):`"identifier": "com.piclite.desktop"`;二手实证:hanxi
/// `piclite/service.go:36-38` 原注「上游为 tauri 应用,identifier=com.piclite.desktop →
/// %APPDATA% 下数据目录(实例区注释实证,配置恒在 %APPDATA%\com.piclite.desktop)」。
pub const UPSTREAM_IDENTIFIER: &str = "com.piclite.desktop";

/// 单实例互斥体名 = `{identifier}-sim`。一手实证:上游依赖
/// `tauri-plugin-single-instance = "2"`(`src-tauri/Cargo.toml:44`),插件 Windows 实现用
/// `format!("{id}-sim")` 裸名 `CreateMutexW`(同一插件在 ccswitch 上已取过源码逐行实证,
/// 见 `crates/bg-modules/src/ccswitch/facts.rs::SINGLE_INSTANCE_MUTEX` 注);
/// 二手实证:hanxi `piclite/instance/probe_windows.go:16-20` `mutexName = "com.piclite.desktop-sim"`
/// + 原注「本模块另经一次性 OpenMutex 实测确认名称命中」。
///
/// **命名域是会话内而非全局**(名里没有 `Global\` 前缀)⇒ `Quirks::SINGLE_INSTANCE_GLOBAL`
/// 不置位,判据钉在 `tests/piclite_spec.rs::mutex_is_session_scoped_so_global_bit_stays_clear`。
pub const SINGLE_INSTANCE_MUTEX: &str = "com.piclite.desktop-sim";

/// 版本树目录前缀。hanxi `piclite/version/manager.go:28-30`:`treeEntryName = "piclite"`、
/// `dirPrefix = treeEntryName + "_"`,原注「<root>/piclite_<version>,与历史布局
/// piclite_1.4.1 / piclite_imported-<时间戳> 一致」。百工侧目录名唯一出处是
/// `bg_artifact::tree::installed_dir_name`(= `tree_prefix` + 版本原文),逐字同形。
/// **为什么本家可以带下划线而 termora 不行**(`termora/spec.rs:19-21`):下划线形在
/// `locate_anchor` 的包装层过滤(tree.rs:430-436)里只影响"根上没锚点时回看子目录"那一档,
/// 而本家的 MSI 提取链由装配根 `copy_tree_children` **平铺**(bootstrap.rs:2523-2526),
/// 落位根本体就有 exe,`anchor_at_root=true` 下那一档根本不跑(推演钉在
/// `tests/piclite_spec.rs::tree_prefix_matches_hanxi_layout_and_does_not_gate_the_msi_path`)。
pub const TREE_PREFIX: &str = "piclite_";

/// 落位主程序名。一手实证(2026-12-07):`src-tauri/Cargo.toml:2` `[package] name = "piclite"`
/// 且全文件**无 `[[bin]]` 段**(实测)⇒ tauri 产出的主程序就是裸名 `piclite.exe`;
/// hanxi `version/manager.go:25` `exeName = "piclite.exe"`(原注「MSI 内单文件,静态链接」)、
/// 定位段 `manager.go:335-343` `ResolveExe` 同值。
/// **对照**:上游文档里便携版的可执行体写作 `PicLite.exe`(`docs/MCP.md:13`「Windows command
/// 指向安装目录的 `piclite.exe` 或便携版 `PicLite.exe`」)——两种交付形制的**大小写不同**,
/// 引擎的锚点/账本比对是大小写不敏感的(`tree.rs::has_anchor` :461-468、
/// `bootstrap::ledger_exe_name` :2956-2969),故本家取 MSI 那条线的**小写原形**。
pub const EXE_NAME: &str = "piclite.exe";

/// 托管资产 glob(唯一执行面 `bg_artifact::spec::AssetRule::pick`:大小写不敏感 glob
/// ∧ 版本号必须出现在资产名里)。一手形制实测:83 条 release **每一条**都发且只发一枚
/// `PicLite_<ver>_x64_en-US.msi`(2026-12-07 API 全量,计数见 [`MEASURED_MSI_ASSETS`])。
/// 天然排除:`_arm64_en-US.msi`(尾段要求 `_x64_en-US.msi`,`arm64` 里没有 `_x64`)、
/// `*_x64_en-US.msi.sig`(更新器签名,不是包)、`-setup.exe`(NSIS perMachine 安装器)、
/// `latest.json`(内置更新器清单)、`PicLite-Windows-*-portable.zip`(恒定名,见
/// [`PORTABLE_ZIP_ASSET`])、dmg/deb/AppImage/app.tar.gz(非 Windows)。
pub const MSI_PATTERN: &str = "PicLite_*_x64_en-US.msi";

/// 上游便携线资产名(v1.6.0 起并发,实测恒定名**不带版本号**)。
/// 本家**不用它**,理由是一条引擎事实而不是产品偏好:`AssetRule::pick`
/// (bg-artifact/src/spec.rs:183-195)对非 `MsixConstAsset` 的形制要求"版本串出现在资产名里",
/// 而这个名字对任何版本都不含版本 ⇒ 每条 release 都回"无匹配资产",远程链从第一天起全哑
/// (与 §6.6 记的 piik 同一失败形制)。切换到 zip 需要先给引擎加"名不含版本"声明位,
/// 那属引擎批 + 选包判据变更(见 [`PORTABLE_PENDING_DECISION`])。
pub const PORTABLE_ZIP_ASSET: &str = "PicLite-Windows-x64-portable.zip";

/// "MSI → 便携 zip 切换"这件事的台账身份:hanxi 自己把它登记成**待裁产品决策**而非 bug
/// (`piclite/version/remote.go:114-120` 原注「切换到便携 zip 可去 msiexec 依赖,属选包判据
/// 变更的产品决策,登记待裁未擅动」),百工侧同判(MODULES.md:70「新上游 ZIP 是否采用按 D22」)。
/// 本 spec 因此**照 hanxi 现行判据取 MSI**,不把"换成 zip"当顺手能改的事。
pub const PORTABLE_PENDING_DECISION: &str =
    "MSI→portable zip 切换 = 待裁(D22)+ 引擎缺件(pick 的版本名闸)";

/// 上游仓库页。hanxi `piclite/version/remote.go:35` `RepoURL()`;2026-12-07 实测
/// `api.github.com/repos/amiaoapp/PicLite` → HTTP 200、`full_name` 逐字等于该拼写、
/// `archived=false`、`pushed_at=2026-12-02T06:00:11Z`、license `GPL-3.0`。
pub const REPO_URL: &str = "https://github.com/amiaoapp/PicLite";

/// 上游许可证(GPL-3.0)。托管口径下**不触发再分发义务**:百工从上游 GitHub Releases
/// 现拉现装,发布物里没有 PicLite 的任何一个字节。此位是给"将来若改成随包分发"留的闸,
/// 判据钉在 `tests/piclite_spec.rs::hosting_does_not_repackage_the_upstream`。
pub const UPSTREAM_LICENSE: &str = "GPL-3.0";

/// 被托管工具自己的数据目录名(%APPDATA% 下)。hanxi `service.go:36-38` `userDirName` +
/// `service.go:434-451` `OpenConfigDir`(经 `modpath.UserConfigDir(userDirName)`,原注
/// 「只读导航,不改写」);导入链原注 `service.go:398`「配置恒在 %APPDATA%\com.piclite.desktop
/// 不受导入影响;仅迁移 exe」⇒ 跨版本共享、与 exe 位置无关。
pub const DATA_DIR_NAME: &str = "com.piclite.desktop";

// ── 节奏常数(hanxi 侧的时长,声明面装不下的那部分记在这里)──────────────

/// 冷启动就绪上限 20s:hanxi `piclite/service.go:30` `readyTimeout = 20 * time.Second`
/// (原注「冷启动就绪上限(单实例互斥体出现)」),消费点 `service.go:503-514`,超时话术
/// `service.go:511`「等待 PicLite 就绪超时(20 秒),请确认已安装 WebView2 Runtime」。
/// **为什么不进 `ReadyProbe`**:因子是"命名互斥体在场"(`instance/probe_windows.go:44-51`
/// `OpenMutex(SYNCHRONIZE)` + `:53-64` 100ms 一拍轮询、末位复探),而 `ReadyProbe` 只有
/// 进程名/端口两种因子(`spec.rs::ReadyProbe` 字段注「互斥体单因子…本结构装不下」)
/// ⇒ 与 ccswitch/openidea/bcu/rufus 同档:句柄名进 `process.mutex`,时长留在这里。
pub const READY_TIMEOUT_MS: u64 = 20_000;

/// 外部实例感知轮询 5s:hanxi `service.go:31` `watchInterval = 5 * time.Second`,
/// 消费点 `service.go:100-119` `activate()`(`RefreshExternal`),`GetStatus` 另做一次即时
/// 复探补轮询间隙(`service.go:452-461`)。
pub const EXTERNAL_WATCH_INTERVAL_MS: u64 = 5_000;

/// 空闲自动退出阈值 180s:hanxi `service.go:33` `idleQuitAfter = 3 * time.Minute`
/// (原注「无 Hanxi 发起操作且无可见用户窗口」),判据 `service.go:164-176` `shouldIdleQuit`,
/// 消费点 `service.go:147-161`,话术原文 `service.go:161`「PicLite 已空闲 %d 分钟,
/// 自动退出以释放内存」。与 ccswitch 同值同形(家族阈值档两家)。
pub const IDLE_QUIT_AFTER_SECS: u64 = 180;

/// 空闲巡检节拍 30s:hanxi `service.go:34` `idleCheckTick = 30 * time.Second`。
pub const IDLE_CHECK_TICK_SECS: u64 = 30;

/// hanxi 交给内核的 grace 预算 2s:`instance/instance.go:30` `quitGraceWindow = 2 * time.Second`,
/// 但**实际不会被消耗**——`QuitHook` 恒返 `errNoGracefulQuit`(`instance.go:32-45、:110-112`),
/// 内核按"钩子返错即直接强制终止"收口;原注写明保留非零值只是为了让内核确实咨询钩子
/// (`instance.go:26-29`「grace==0 会跳过钩子调用,"通道不存在"的显式声明就退化成永不执行的死代码」)。
/// ⇒ 百工侧 `process.grace_ms` 留 `None`(与 `QuitSignal::Immediate` 一起读:Immediate 档
/// 不投不等,宽限位没有消费者),**不许**因为这里有个 2s 就把 `grace_ms` 填成 2000。
pub const HANXI_QUIT_GRACE_WINDOW_MS: u64 = 2_000;

// ── 上游实测账(2026-12-07 GitHub API 全量;零包文件下载)─────────────────

/// 实测 release 条数:`releases?per_page=100` 第一页 83 条即全量(第二页空)。
pub const MEASURED_RELEASES: usize = 83;
/// 实测资产总数(83 条 release 的 `assets` 求和)。
pub const MEASURED_ASSETS: usize = 916;
/// 实测带官方 `digest`(`sha256:` 前缀)的资产数 —— **916/916,零缺失**。
/// hanxi `version/remote.go:188-195` 的原注「GitHub 自 2024 年起所有新资产均带 digest,
/// 本仓库实测全量覆盖」当场复验成立。
pub const MEASURED_ASSETS_WITH_DIGEST: usize = 916;
/// 实测 `PicLite_<ver>_x64_en-US.msi` 枚数 = 83(每条 release 恰一枚,无缺位、无重复)。
pub const MEASURED_MSI_ASSETS: usize = 83;
/// 实测 `PicLite-Windows-x64-portable.zip` 枚数 = 35(= 有便携线的 release 条数)。
pub const MEASURED_PORTABLE_ZIPS: usize = 35;
/// 实测 `prerelease=true` 条数 = **0**;`draft=true` 条数 = **0**;
/// tag 非 `vX.Y.Z` 的条数 = **0**(谱系 v0.5.0 → v2.2.7,全为纯语义 tag)。
/// ⇒ hanxi 的三道列表闸(`remote.go:47` tag 形状 + `:174` draft + `:179` 无 MSI 出局)
///   在实测数据上的淘汰量全是 0,百工侧不需要 `min_version` 去补任何一个洞。
pub const MEASURED_PRERELEASES: usize = 0;
/// 实测 draft 条数(见 [`MEASURED_PRERELEASES`] 注)。
pub const MEASURED_DRAFTS: usize = 0;
/// 实测非纯语义 tag 条数(见 [`MEASURED_PRERELEASES`] 注)。
pub const MEASURED_NON_SEMVER_TAGS: usize = 0;
/// 便携线首现版本(实测):`v1.6.0`(2026-09-xx 起并发)。
/// **与 hanxi 注释的分歧**:hanxi `version/remote.go:115` 写的是「上游自 v1.8.6 起已并发
/// Windows portable zip」,实测 v1.6.0 就带了 ⇒ 一手数据优先,登记在交付汇报。
pub const MEASURED_PORTABLE_FIRST_TAG: &str = "v1.6.0";
/// 最新 release tag(实测 2026-12-07)。
pub const MEASURED_LATEST_TAG: &str = "v2.2.7";
/// 最新 release 的 MSI 包体积与官方摘要(逐字取自 API,给"装得上"提供一版可核对的量):
/// MSI 17,199,104 字节;管理提取产物是单 exe(Tauri 静态链接),展开后体积量级同档。
pub const MEASURED_LATEST_MSI_BYTES: u64 = 17_199_104;
/// 最新 release MSI 的官方 digest(API 原样串)。
pub const MEASURED_LATEST_MSI_DIGEST: &str =
    "sha256:81bf2a3e0c88839e5ec19582181b6cdf0fd5704eb1cf768e13fd055aec2ac4a9";

/// 实测资产行(逐字取自 2026-12-07 API 响应,`tests/piclite_spec.rs` 的表驱动夹具)。
/// 三档代表性:最早版(v0.5.0,**无 arm64 msi、无便携线**)、便携线首版(v1.6.0,
/// 12 枚含恒定名 zip)、最新版(v2.2.7,23 枚含 `.sig` 与 `latest.json`)。
pub const MEASURED_ROWS: &[(&str, &[&str])] = &[
    (
        "v0.5.0",
        &[
            "PicLite_0.5.0_aarch64.AppImage",
            "PicLite_0.5.0_aarch64.dmg",
            "PicLite_0.5.0_amd64.AppImage",
            "PicLite_0.5.0_amd64.deb",
            "PicLite_0.5.0_arm64.deb",
            "PicLite_0.5.0_x64-setup.exe",
            "PicLite_0.5.0_x64.dmg",
            "PicLite_0.5.0_x64_en-US.msi",
        ],
    ),
    (
        "v1.6.0",
        &[
            "PicLite-Windows-arm64-portable.zip",
            "PicLite-Windows-x64-portable.zip",
            "PicLite_1.6.0_aarch64.AppImage",
            "PicLite_1.6.0_aarch64.dmg",
            "PicLite_1.6.0_amd64.AppImage",
            "PicLite_1.6.0_amd64.deb",
            "PicLite_1.6.0_arm64-setup.exe",
            "PicLite_1.6.0_arm64.deb",
            "PicLite_1.6.0_arm64_en-US.msi",
            "PicLite_1.6.0_x64-setup.exe",
            "PicLite_1.6.0_x64.dmg",
            "PicLite_1.6.0_x64_en-US.msi",
        ],
    ),
    (
        "v2.2.7",
        &[
            "latest.json",
            "PicLite-Windows-arm64-portable.zip",
            "PicLite-Windows-x64-portable.zip",
            "PicLite_2.2.7_aarch64.app.tar.gz",
            "PicLite_2.2.7_aarch64.app.tar.gz.sig",
            "PicLite_2.2.7_aarch64.AppImage",
            "PicLite_2.2.7_aarch64.AppImage.sig",
            "PicLite_2.2.7_aarch64.dmg",
            "PicLite_2.2.7_amd64.AppImage",
            "PicLite_2.2.7_amd64.AppImage.sig",
            "PicLite_2.2.7_amd64.deb",
            "PicLite_2.2.7_arm64-setup.exe",
            "PicLite_2.2.7_arm64-setup.exe.sig",
            "PicLite_2.2.7_arm64.deb",
            "PicLite_2.2.7_arm64_en-US.msi",
            "PicLite_2.2.7_arm64_en-US.msi.sig",
            "PicLite_2.2.7_x64-setup.exe",
            "PicLite_2.2.7_x64-setup.exe.sig",
            "PicLite_2.2.7_x64.app.tar.gz",
            "PicLite_2.2.7_x64.app.tar.gz.sig",
            "PicLite_2.2.7_x64.dmg",
            "PicLite_2.2.7_x64_en-US.msi",
            "PicLite_2.2.7_x64_en-US.msi.sig",
        ],
    ),
];

/// 把 [`MEASURED_ROWS`] 的一行造成引擎的 `Asset` 表(digest 一律给 API 原样的 `sha256:` 形制,
/// 因为实测本仓库 916/916 都带;需要"无摘要"反例的用例自己把它抹掉)。
pub fn assets_of(version: &str) -> Vec<Asset> {
    MEASURED_ROWS
        .iter()
        .find(|(tag, _)| *tag == version)
        .map(|(_, names)| {
            names
                .iter()
                .map(|name| Asset {
                    name: (*name).to_string(),
                    url: format!(
                        "https://api.github.com/repos/amiaoapp/PicLite/releases/assets/{name}"
                    ),
                    browser: None,
                    size: Some(MEASURED_LATEST_MSI_BYTES),
                    // 摘要一律给 API 原样的 `sha256:` 形制(实测 916/916 在场);
                    // 需要"无摘要/怪摘要"反例的用例自己把它改掉,不在夹具里预置假形制。
                    digest: Some(format!("sha256:{}", "0".repeat(64))),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// hanxi 的选包判据(hanxi `version/remote.go:122-138` `findMSIAsset` 的两遍筛)镜像,
/// 用来对照"引擎一遍 glob"与"hanxi 两遍精确名"在实测数据上是否同解:
/// ① 全等档 `piclite_<ver>_x64_en-us.msi`(lower 全等);
/// ② 兜底档 后缀 `_x64_en-us.msi` ∧ 含 `_<ver>_`。
/// 返回资产名;两档都落空 → `None`(hanxi 侧该 release 直接不入列表)。
pub fn hanxi_find_msi<'a>(names: &'a [&'a str], version: &str) -> Option<&'a str> {
    let ver = version.trim_start_matches('v');
    let need = format!("piclite_{ver}_x64_en-us.msi").to_lowercase();
    let lower = |s: &str| s.to_lowercase();
    names
        .iter()
        .find(|n| lower(n) == need)
        .or_else(|| {
            names.iter().find(|n| {
                let l = lower(n);
                l.ends_with("_x64_en-us.msi") && l.contains(&format!("_{ver}_"))
            })
        })
        .copied()
}

/// hanxi 的**官方摘要形制闸**镜像(`version/remote.go:190-195`):
/// `sha := strings.TrimPrefix(strings.ToLower(arch.Digest), digestPrefix)` → `len(sha) != 64`
/// 即 `continue`(该 release 不入列表)。三条边界照抄,不许在镜像里加严:
/// ① **前缀不是必须**(`TrimPrefix` 剥不到就原样量长度);② **字符集不校验**(非十六进制的
/// 64 位照样过闸);③ 空串/短串一律出局。
/// 也就是说这一档只挡"上游没给摘要"这一件事,字节级的核对在**下载链**
/// (hanxi 委托 `artifact.Fetch` 的官方摘要双核;百工侧 `bootstrap.rs:2422-2426` 的
/// `if let Some(want) => fetch::verify_file_digest`)——这个分工必须在判据里说清,
/// 否则下一个人会拿列表闸当完整性保证。
pub fn hanxi_accepts_digest(digest: &str) -> bool {
    let lower = digest.to_lowercase();
    let sha = lower.strip_prefix("sha256:").unwrap_or(&lower);
    sha.chars().count() == 64
}

/// tag 形状闸镜像(hanxi `version/remote.go:47` `^v\d+\.\d+\.\d+$`):
/// 只收**小写 v + 三段十进制**,其余一律不入列表。
pub fn plain_semver_tag(tag: &str) -> bool {
    let Some(body) = tag.strip_prefix('v') else {
        return false;
    };
    let parts: Vec<&str> = body.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// hanxi 的列表闸镜像(`version/remote.go:172-201` `parseReleasesBody`),四道全收:
/// draft / 非纯语义 tag / 无 x64 MSI 资产 / 官方摘要不合形制 ⇒ 不入列表。
/// 摘要档直接从**选中的那枚资产**读,所以本函数吃的是引擎形状的 `Asset` 表(实测夹具)。
/// 百工列表层**没有**后两道(§6.7 待办第 8/9 条实测:无摘要出局档与 tag 形状闸都"无"),
/// 本函数用来把"差异有没有实际淘汰对象"算出来 —— 实测答案是 0(全 83 条都过)。
/// **预发布不参与本闸**:hanxi 把 IsPre 标记保留进列表(`remote.go:199`),只在更新判定时
/// 剔除(`check_update.go:33-38`,镜像在 [`stable_head`]);实测 83 条里 prerelease 为 0。
pub fn hanxi_lists(assets: &[Asset], tag: &str, draft: bool) -> bool {
    if draft || !plain_semver_tag(tag) {
        return false;
    }
    let names: Vec<&str> = assets.iter().map(|a| a.name.as_str()).collect();
    let Some(hit) = hanxi_find_msi(&names, tag) else {
        return false;
    };
    let digest = assets
        .iter()
        .find(|a| a.name == hit)
        .and_then(|a| a.digest.as_deref())
        .unwrap_or("");
    hanxi_accepts_digest(digest)
}

/// 稳定档取头(hanxi `version/check_update.go:33-38`「取首个非 IsPre 条目」)镜像:
/// 列表按发布时间倒序,雷达比的是**第一条非预发布**。
pub fn stable_head<'a>(tags: &'a [(&'a str, bool)]) -> Option<&'a str> {
    tags.iter().find(|(_, pre)| !*pre).map(|(t, _)| *t)
}

/// 空闲退出判据(hanxi `service.go:164-176` `shouldIdleQuit` 的纯函数镜像):
/// 在跑 ∧ 非外部 ∧ 无可见用户窗口 ∧ 闲够阈值 —— 四条缺一条就不退。
/// 上游"关窗驻托盘"**不豁免**(`service.go:146` 原注「上游关窗语义是"隐藏驻托盘"…
/// 不豁免——无人操作 3 分钟即退是明确需求」),豁免的是**可见窗口在场**(`:153`)。
pub fn should_idle_quit(state: &str, external: bool, window_open: bool, idle_secs: u64) -> bool {
    state == "running" && !external && !window_open && idle_secs >= IDLE_QUIT_AFTER_SECS
}

/// 可见用户窗口的在场判据(hanxi `instance/probe_windows.go:86-108` `IsMainWindowOpen`)
/// —— **形态判据,不是标题判据**:同属自有 PID ∧ 可见 ∧ 非 `WS_EX_TOOLWINDOW` ∧ 宽高各 ≥80px。
/// 原注点名两条不可用的替代路线(`:73-76`):「单实例插件的事件窗口恒为 WS_VISIBLE…
/// 完全无法反映主窗口显隐」与「标题匹配同样不可取——webview 可通过 document.title 联动改窗口标题」。
/// ⇒ 百工侧 `process.window_class` / `window_title_like` **都留 None**:前者会被当成
/// 优雅退出的投递目标(而投给消息窗是净损害,见 [`NO_GRACEFUL_QUIT_REASON`]),
/// 后者是上游明确证伪的寻窗方式。
pub const USER_WINDOW_FORM: &str = "自有 PID ∧ IsWindowVisible ∧ 非 WS_EX_TOOLWINDOW ∧ ≥80×80";

/// "上游没有优雅退出通道"这条裁决的原文摘要(hanxi `piclite/module.go:13-16` 包注 +
/// `instance/instance.go:32-45` `errNoGracefulQuit`):
/// 「上游关窗语义是"隐藏驻托盘"且 ExitRequested 默认拦截,不存在任何外部优雅退出通道
/// (无 -quit CLI、无命令管道)」;`instance.go:42-45` 另写死一条**禁止**的替代:
/// 「向单实例消息窗口投 WM_CLOSE 是净损害:DefWindowProc 直接 DestroyWindow,既不触发退出,
/// 又拆掉单实例协议载体」。⇒ `process.quit_signal = Immediate`,且**不声明 window_class**。
pub const NO_GRACEFUL_QUIT_REASON: &str =
    "上游 prevent_close 把关窗拦成藏进托盘 + ExitRequested 默认拦截 + 无 -quit CLI + 无命令管道";

// ── 上游自带的两条机器可驱动面(决定了本家的两条硬规矩)─────────────────

/// 上游 MCP 服务的启动旗:`piclite.exe --mcp` 把应用变成 stdio MCP 服务器
/// (一手实证 `docs/MCP.md:3、:7、:13`:「PicLite 2.0 内置本地 MCP 服务,复用桌面压缩引擎,
/// 无需打开界面……服务不会自动启动」、「args 为 ["--mcp"]」、「Windows 使用标准流启动,
/// 禁止通过图形界面双击 --mcp」)。
/// 工具面实测(`docs/MCP.md:16-19`):`piclite_compress` / `piclite_convert` 的 `paths` 是
/// **绝对路径数组**(批量),`piclite_create_cover` 接受本机图片绝对路径。
/// ⇒ 百工侧两条硬规矩:
/// ① `process.args` **恒空** —— 带 `--mcp` 启动就等于"百工启动的那个实例是一个批量改图
///   的服务端",与本家的托管性质正面冲突(启动无参的实证:hanxi `service.go:465` 原注
///   「PicLite 唯一启动语义即开窗」+ `instance/messenger.go:22` `exec.Command(exe)` 无参
///   + `instance/instance.go:123-145` `Start` 的 `sup.Spec` 只带 Version/Exe/DetachFromJob);
///
/// ② 声明面**零个**压缩/转换/封面动词(见 [`FORBIDDEN_IMAGE_WORDS`])。
pub const UPSTREAM_MCP_FLAG: &str = "--mcp";

/// 上游内置更新器插件的一手实证:`src-tauri/Cargo.toml:45` `tauri-plugin-updater = "2"` +
/// `src-tauri/tauri.conf.json` `plugins.updater.endpoints =
/// ["https://github.com/amiaoapp/PicLite/releases/latest/download/latest.json"]`、
/// `plugins.updater.windows.installMode = "passive"`。
/// 与实测的交付面吻合:每条 release 附带 `*.sig`(更新器签名)与 4 条 `latest.json`(清单)。
/// **为什么这是一条必须登记的事实**:托管副本一旦被上游自更新改写,`versions/piclite_<ver>/`
/// 里那枚 exe 的字节就不再等于账本里记的官方摘要(百工的已装真相是**目录锚点**,
/// 摘要只记账不复核)。百工侧今天没有"禁用上游自更新"的通用档:
/// - ccswitch 有官方便携标记 `portable.ini`(`ccswitch/facts.rs::PORTABLE_MARK`)可当拒装闸,
///   本家**没有**对应标记(MSI 提取产物只有 exe);
/// - 也没有任何"托管实例关自更新"的 CLI/env 实证(`docs/MCP.md` 只讲 MCP,不讲 updater)。
///
/// ⇒ 本轮**不新增声明位、不注入猜测的环境变量**,只把风险如实记账(`updater.risk`
///   方言键 + 交付汇报的"未证实项":真机上 updater 是否在托管目录里点亮,未实测)。
pub const UPSTREAM_BUILT_IN_UPDATER: &str =
    "tauri-plugin-updater + plugins.updater.endpoints(latest.json)";

// ── 红线词表(批处理/覆盖原图类动作:零声明、零话术)────────────────────

/// **不许出现在本模块动作 id 上的动词**。判据形状照 quicklook「连 Unwired 都不标」的做法:
/// 标了(哪怕标 `Unwired`)就等于宣称"接上就能代跑",而代跑的对象是**用户的一叠原图**。
/// hanxi 侧的实证是它压根没有这类 RPC:`piclite/service.go` 的 18 颗 Wails 绑定方法逐条枚举
/// (ListReleases/ListInstalledVersions/DownloadVersion/RemoveVersion/SetActiveVersion/
/// GetActiveVersion/ImportLocal/OpenDir/OpenConfigDir/GetStatus/OpenWindow/Quit/Shutdown/
/// GetFollowOnExit/SetFollowOnExit/CreateDesktopShortcut/RepositoryURL/OpenRepository —— 上列
/// 即全部导出面,私有 activate/touch/idleCheck 不经 Wails 绑定)**零个图片操作动词**;
/// `piclite/module.go:6-7` 包注原文「纯托管不内嵌……**所有图片操作在 PicLite 自有窗口完成**」;
/// `piclite/service.go:42-43` 同文重申「压缩工作台本身不内嵌」;
/// hanxi 前端原话 `frontend/src/views/PicLiteView.vue:18`「压缩/悬浮/图床操作在 PicLite
/// 自有界面完成」。
pub const FORBIDDEN_IMAGE_ACTION_IDS: &[&str] = &[
    "compress",
    "compress_images",
    "batch_compress",
    "convert",
    "convert_format",
    "resize",
    "optimize",
    "inspect",
    "create_cover",
    "upload",
    "upload_image_host",
    "monitor_folder",
    "start_mcp",
    "serve_mcp",
    "set_quality",
    "enable_autostart",
    "register_hotkey",
];

/// **不许出现在任何动作文本(id / label / title_for 全状态)里的词**。
/// 注意覆盖面是"动作面"而不是整份 spec:`name_cn` 与目录里的 `description` 里出现
/// "压缩"是产品身份(hanxi catalog.go:369 原句),不是宣称百工代跑。
pub const FORBIDDEN_IMAGE_WORDS: &[&str] = &[
    "压缩",
    "批量",
    "覆盖",
    "另存",
    "图床",
    "封面",
    "转换",
    "缩略",
    "无损",
    "剪贴板",
    "文件夹监测",
    "快捷键",
    "自启",
    "MCP",
    "mcp",
];

/// **冒充词表**:百工从不回读用户的图片目录,所以这些"做完了"的句式在任何面向用户的
/// 文本里都不许出现(含 quit/uninstall 告示)。与档案 #28「没回读就不许写已切换成功」、
/// ccswitch 的 `FORBIDDEN_SWITCH_CLAIMS` 同族。
pub const FORBIDDEN_COMPRESSION_CLAIMS: &[&str] = &[
    "已压缩",
    "压缩完成",
    "已批量",
    "批量处理完成",
    "覆盖原图",
    "原图已被覆盖",
    "已覆盖",
    "已另存",
    "已上传图床",
    "已转换格式",
    "已生成封面",
    "已缩略",
];

/// 上游自带的"批量改文件"能力的一句话事实(取证用,不是本家的动作面)。
/// 三条一手依据(`docs/MCP.md:16-19`):
/// `piclite_compress`「paths 为绝对路径数组……**默认原目录另存,源文件不会被覆盖**」、
/// `piclite_convert`「默认另存,不覆盖源图」、`piclite_create_cover`「输出文件冲突时自动加序号,
/// 不覆盖源图」;另证 hanxi `instance/instance.go:109` 原注「进行中的批量压缩中断,
/// 与上游自身崩溃等价,可接受」——批量压缩在 upstream 是**真实存在的运行态**。
pub const UPSTREAM_BATCH_SURFACE: &str =
    "上游有批量入口(MCP paths 数组 / 文件夹监测 / 剪贴板监听),且默认另存不覆盖源图;百工侧零动词、零话术";
