//! termora 方言的**纯判据与常量**(单源;`spec.rs` 与 `mod.rs` 只引用,不复制第二份)。
//!
//! 取证基线(2026-12-06 重跑,不采信草案 `docs/refactor/spec-draft-a.md:242-267`):
//! - 一手代码:`../hanxi/internal/modules/termora/` 全目录逐文件读
//!   (`module.go`/`service.go`/`store.go`/`version/`/`instance/`);
//! - 上游实测:GitHub API `repos/TermoraDev/termora/releases?per_page=100` →
//!   **HTTP 200 / 34 条 release**(草案 2026-09-23 记录同数,已过期风险解除);
//!   资产中央目录用 HTTP Range 只取**尾 384KiB**(v2.0.0-beta.16,经 ghfast.top 镜像,
//!   全程未下载包文件本体),350 条目全部解出;
//! - WindTerm 对照:同 API `per_page=100` → 32 条 release、26 枚 Windows 资产
//!   **digest 零在场**(对照项,详见本子任务汇报的形制对照表)。
//!
//! **实测形制(冻结为测试 fixture 的事实)**:
//! - 便携 zip 名 `termora-<tag>-windows-x86-64.zip`(连字符,不是下划线);
//!   同 release 并挂 `.exe` 安装器、`.msi`(仅 1.0.x 时代)、aarch64、Linux/Mac 产物
//!   —— 一律不入列;
//! - tag 双形 `x.y.z` 与 `x.y.z-beta.N`,**无 v 前缀**;34/34 全过形状闸(实测);
//! - **2.x 线全量 `prerelease=true`**(beta 即事实主干),1.x 全稳定;
//! - **digest 覆盖不是全量**:实测 33 枚 windows-x86-64 zip 里 17 枚带 `sha256:`
//!   —— 1.0.16 起在场,1.0.15 及更早恒缺(GitHub 不回填旧资产);
//!   草案「全资产带 digest」只对**新资产**成立,已按今日实测修正;
//! - `2.0.0-beta.6` 该版 **assets=0**(实测:占位发布,无可下载资产);
//! - zip 根**有且仅有一个条目 `Termora/`**(jpackage 包根固定名,无版本后缀),
//!   内含 `Termora/Termora.exe`(512,000B 非空)+ `Termora/app/`(jar+Termora.cfg)
//!   + `Termora/runtime/`(自带 JRE)+ `Termora/plugins/`;zip 内**没有** `data/`。

/// 上游仓库(逐字对 hanxi `version/remote.go:33-34` repoOwner/repoName)。
pub const REPO_OWNER: &str = "TermoraDev";
pub const REPO_NAME: &str = "termora";
/// hanxi `version/remote.go:38` RepoURL 拼装同源(前端「打开上游仓库」的宾语)。
pub const REPO_URL: &str = "https://github.com/TermoraDev/termora";

/// 唯一纳管资产的 glob(大小写不敏感,`bg_artifact::spec::AssetRule::PortableZip` 的词形)。
/// 对译 hanxi `version/remote.go:119-121` 的锚定正则
/// `(?i)^termora-[\w.\-]+-windows-x86-64\.zip$`:`.exe` 安装器 / `.msi` / aarch64 /
/// 其它系统产物与 blockmap 类附属天然不中。
/// **逐版改名**(名字含 tag)是资产形制本身,`AssetRule::pick` 的
/// "版本串必须出现在资产名里"闸恰好覆盖 hanxi remote.go:125-144 的"tag 同名精确"首档。
pub const PORTABLE_PATTERN: &str = "termora-*-windows-x86-64.zip";

/// jpackage 包根固定名(hanxi `version/manager.go:257` `payloadDir = "Termora"`,
/// zip 内与落位后一致;实测中央目录根条目 = `Termora/` 唯一)。
pub const WRAPPER_DIR: &str = "Termora";

/// 主启动器名(hanxi `version/manager.go:256` exeName;`instance/probe_windows.go:9`
/// exeImageName 同值)。附属 winpty/conpty/restart4j 件**刻意不列入探测面**
/// (probe_windows.go:10-13 原注:只随主进程生灭,单名锚定)。
pub const EXE_NAME: &str = "Termora.exe";

/// 解套后的必含件两件套(hanxi `version/manager.go:240-259` 布局自检):
/// `Termora.exe` 在场非空(文件档)+ `app/` 目录在场。**不锚 `runtime/`**:
/// hanxi 原注「runtime/ 缺失装上也起不动,但那是上游发布事故,字节数+摘要层已兜
/// 传输完整性,此处不重复设卡」(manager.go:240-243)。
pub const REQUIRED_AFTER_UNWRAP: &[&str] = &["Termora.exe", "app/"];

/// 版本目录前缀。**非常规取值:不带尾下划线**——这是引擎约束,不是风格:
/// `bg-artifact/src/tree.rs::locate_anchor` 对单层包装目录做**前缀过滤**
/// (tree.rs:427-431,小写 `starts_with(tree_prefix)`),而 termora 的包装层是
/// **固定名 `Termora/`(无版本后缀,实测中央目录根条目唯一)**——
/// "termora_".starts_with 判据对 "Termora" 恒假 ⇒ 若填 `"termora_"`,远程下载链与
/// "选了包装层父目录"的导入链**从第一天起全部拒装**(事故 #146「自始没装成过一个版本」
/// 的同型)。填 `"termora"` 后两形都通;读侧 `installed_dirs`(tree.rs:146-171)
/// 去前缀后再剥 `_`,**hanxi 形制的 `termora_<ver>` 目录同样可读**,向后兼容。
/// 与 hanxi 目录名(`version/manager.go:259` treeEntryName + "_")的可见差异登记在
/// spec.rs 头注,属百工侧命名细节,非红线。
pub const TREE_PREFIX: &str = "termora";

/// 导入兜底令牌前缀。**形态单源在引擎**(`bg-artifact/src/tree.rs::is_imported_token`
/// 认 `imported-<12位小写hex>` 与 `imported-<YYYYMMDD-HHMMSS>` 两形),本处只是把
/// 「termora 不造第二种兜底名」钉成可断言的常量对。hanxi 侧同款纪律:
/// `version/manager.go:439-452` importToken(PE 版本优先,取不到退 sha256 前 12 hex,
/// **历史秒级时间戳形制因跨秒会把同一文件静默装成两份而被废弃**——百工引擎认旧形只是
/// 读得懂历史,新导入一律走哈希形)。
pub const IMPORT_FALLBACK_PREFIX: &str = "imported-";

/// 单实例互斥体名(hanxi `instance/probe_windows.go:16-19`:上游 ApplicationSingleton.kt
/// `CreateMutex(null, false, "termora")`,**会话级**,探测只申请 SYNCHRONIZE)。
/// 非 `Global\` 前缀 ⇒ `Quirks::SINGLE_INSTANCE_GLOBAL` 不置位(与 ccswitch 同日同判,
/// 对照 bcu `EntryPoint.cs:29` 的 Global\ 形制)。
pub const SINGLE_INSTANCE_MUTEX: &str = "termora";

/// Java AWT 顶层窗类名(prober.go:11-12 原注:恒 SunAwtFrame 不随版本漂移,
/// **但多窗口/隐藏工具窗并存,绝不按类名广播**,聚焦按"PID 归属+可见+带标题")。
/// 本常量只进判据表与话术,spec 的 `window_class` 恒 None——按类名寻窗在 termora 上是
/// 误伤其他 Java 程序的通道(close_windows.go:21-22 原文点名)。
pub const AWT_WINDOW_CLASS: &str = "SunAwtFrame";

/// 就绪预算(hanxi `service.go:28-29` `readyTimeout = 30 * time.Second`,原注
/// 「JVM + Swing 首窗(含插件加载)慢于原生家族,30s 保守上限」)。
/// **就绪因子是互斥体在位**(`instance/prober.go:26-27` MutexHeld、
/// `probe_windows.go:52-56`「Termora 启动即持锁、窗口构建在其后……锁不会说谎」),
/// 百工 `ReadyProbe` 只有进程名/端口两因子**装不下**,spec 留 None(与 openidea/bcu 同档,
/// 缺口登记见 spec.rs process.ready_probe 注);本常量为方言投影与后续接线的事实源。
pub const READY_TIMEOUT_MS: u64 = 30_000;

/// 优雅退出宽限(hanxi `instance/instance.go:54-57` `closeGracePeriod = 5 * time.Second`,
/// 原注「比看图/截图家族(2~2.5s)宽——Termora 关窗要落盘会话索引与会话确认交互」)。
/// spec 的 `grace_ms` 引用本常量(单源),数值档在 `bg-artifact/src/spec.rs::ProcessRule::grace_ms`
/// 的实测档位谱里与 windterm 同列 5000 档。
pub const GRACE_MS: u64 = 5_000;

/// 上游绿色版**自带数据激活器**目录名(hanxi `version/manager.go:258` dataDirName、
/// `service.go:31-35` termoraDataDirName:与 exe 同级存在即数据自包含,缺失回落共享根)。
pub const DATA_DIR_NAME: &str = "data";

/// 共享模式下停用遗留 `data\` 的留档前缀 + UTC 时刻形(hanxi `service.go:528-529`:
/// `data.disabled-<20060102-150405>`,内容一个字节不动,改回原名即回退;
/// 改名失败**中止启动**——「带着半隔离半共享的不一致状态把程序拉起来,比不启动更坏」
/// `service.go:507-509`)。
pub const DATA_DISABLED_PREFIX: &str = "data.disabled-";

/// 默认共享数据根(hanxi `service.go:533-538`:os.UserHomeDir() + ".termora";
/// 实测本机 `C:\Users\Administrator\.termora` 在场,config/termora.db 为 SQLite 库)。
/// **只存路径,永不读内容**——凭据红线见 [`CREDENTIAL_DB_NOTE`]。
pub const SHARED_DATA_ROOT: &str = "~/.termora";

/// 凭据存放位置的一手实证结论(2026-12-06 本机只读取证,零内容外抄):
/// Termora 的主机列表/会话/密钥对/口令**全部**在其自有数据根的
/// `config/termora.db`(SQLite 3.x,`file` 实测;表 tb_data 行形
/// ownerType='User'、type∈{Host,KeyPair,Macro,Keymap,Snippet} 计数实测 49/1/11/3/1,
/// tb_unsafe_setting 含 `__DB_PASSWORD`/`__DB_SALT` 两条**明文库口令字段**)
/// 与 `known_hosts`。hanxi 的模块账本(`store.go:33-37` termora.json 只有
/// followOnExit/portableData 两键;`version/manager.go:264` meta.module.json 只有
/// isImport/source)与百工账本(`bg-artifact/src/tree.rs::Meta`:module/version/
/// origin/installed_at/exe/digest/imported)**都不含任何凭据字段**——账本只记路径与
/// 摘要。⇒ 百工侧红线:**账本/下发 JSON 里不许出现私钥或口令字段,也不许出现其内容**;
/// 词表见 [`FORBIDDEN_CREDENTIAL_KEYS`] 与 [`PEM_MARKERS`],判据钉在
/// `tests/termora_spec.rs`。
pub const CREDENTIAL_DB_NOTE: &str =
    "凭据只住在 Termora 自己的数据根(共享 ~/.termora 或版本 data\\),百工只存路径不存内容";

/// 凭据字段黑名单(下发 JSON/账本的**键名**维度,大小写不敏感子串判定):
/// 任何键命中即判「凭据入账本」违规。出处是机主裁决(任务书红线)+ 上条实证。
pub const FORBIDDEN_CREDENTIAL_KEYS: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "token",
    "secret",
    "privatekey",
    "private_key",
    "apikey",
    "api_key",
    "credential",
];

/// 凭据**内容**维度标记:PEM 私钥头。任何下发值字符串含即违规(零容忍,不解释)。
pub const PEM_MARKERS: &[&str] = &["-----BEGIN"];

/// 上游发布通道的今日实测档位(只作数据,不作闸):
/// - 带官方 `sha256:` digest 的最早稳定 tag(`1.0.16`);更早的 windows zip 实测全缺;
/// - hanxi 侧据此**硬拒无摘要安装**(`version/manager.go:186-191` 原文「上游未提供
///   官方 SHA-256 摘要,拒绝无校验安装」),而 `parseAssetDigest` 只认
///   `sha256`+64hex(`remote.go:214-225`);
/// - 百工引擎侧走**分级呈现**(`bg-artifact/src/releaseinfo.rs::digest_grade`),
///   无摘要档呈现「无摘要」而非剔出列表——与 flclash spec 同口径,不抄 hanxi 硬闸,
///   也不许把无摘要档谎报成官方核验。
pub const DIGEST_SINCE_TAG: &str = "1.0.16";

/// 实测**零资产**的发布(占位 release;`per_page=100` 全量遍历唯一一例):
/// 它进版本表但永远选不出下载目标,UI 行必须如实可辨(不可假装可下载)。
pub const ASSETLESS_TAG: &str = "2.0.0-beta.6";

/// hanxi tag 形状闸的镜像判据(`version/remote.go:55-57` 的
/// `^\d+\.\d+\.\d+(?:-[0-9A-Za-z][0-9A-Za-z.\-]*)?$`:x.y.z 与 x.y.z-beta.N 双形,
/// **无 v 前缀**;`v` 开头、段数不足、`+build` 之类一律拒)。
/// 全仓零 regex 依赖,这里用等价的纯手写判定(形制同 `tree.rs::is_imported_token` 的手写纪律)。
pub fn is_upstream_tag(s: &str) -> bool {
    let Some((core, pre)) = s.split_once('-') else {
        return is_three_numeric(s);
    };
    if !is_three_numeric(core) || pre.is_empty() {
        return false;
    }
    let b = pre.as_bytes();
    // 预发布段:首字符 [0-9A-Za-z],其后 [0-9A-Za-z.\-]*
    if !b[0].is_ascii_alphanumeric() {
        return false;
    }
    b[1..]
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'.' | b'-'))
}

/// `x.y.z` 三段纯数字(core 部分;对照 hanxi remote.go:55 的 `\d+\.\d+\.\d+`)。
fn is_three_numeric(s: &str) -> bool {
    let mut segs = 0usize;
    for part in s.split('.') {
        if part.is_empty() || !part.bytes().all(|c| c.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    segs == 3
}

/// hanxi `findPortableAsset`(remote.go:125-144)的两档挑选**镜像**:
/// ① 先精确"tag 同名" `termora-<tag>-windows-x86-64.zip`;② 再形状兜底
/// (glob 命中且名字含版本)。返回**选中的资产名**;引擎 `AssetRule::pick` 只有
/// 形状+contains 一档——在实测词表上两档结果重合(逐条核对钉在测试),差异档
/// (上游改名罕见场)登记在 spec.rs asset 注。
pub fn hanxi_pick_asset<'a>(names: &[&'a str], tag: &str) -> Option<&'a str> {
    let exact = format!("{REPO_NAME}-{tag}-windows-x86-64.zip");
    if let Some(hit) = names.iter().find(|n| n.eq_ignore_ascii_case(&exact)) {
        return Some(hit);
    }
    names
        .iter()
        .find(|n| {
            bg_artifact::spec::glob_match(PORTABLE_PATTERN, n)
                && n.to_lowercase().contains(&tag.to_lowercase())
        })
        .copied()
}
