//! crossdesk(kunkundi/crossdesk,轻量跨平台远程桌面;D56 批 G-4 / D57c / D59)的
//! 判据与常数单源 —— 本家 **hanxi 全仓零命中 crossdesk**(D57c),所有事实来自上游一手。
//!
//! **实证基线(2026-12-07 本任务复跑,草案只当线索;档案 #41)**
//! - `GET /repos/kunkundi/crossdesk` → HTTP 200,`license.spdx_id = NOASSERTION`
//!   (探测假象,见 [`LICENSE`]),default_branch=dev,⭐12023;
//! - `GET /repos/kunkundi/crossdesk/releases?per_page=100` → **57 条(draft 0、prerelease 0)、
//!   891 个资产、无 digest 的资产 0 个**(212/212 是草案当时快照,同向零缺);
//!   滚动条目 `latest` 一条挂 **528 个资产**,`prerelease=false`;
//! - 一手行号本次逐条重验,**两处漂移就地纠正**(其余与草案 §2–§6 一致):
//!   `README_EN.md` 在 dev 上已是指向 `README.md` 的一行存根 ⇒ 许可证/签名/双架构宣称
//!   实际在 `README.md:90、407、411-413`;`docs/USER_GUIDE_EN.md` 配置行号 :316→**:315**、
//!   服务 CLI 区 :440/:494-515→**:461、476、506-508**;`config_center.h` 路径已移到
//!   `apps/desktop/src/config_center/`(本次该路径拉取未成,9099 一笔维持草案账、标待复核)。
//! - 复跑命令原样见草案 §11(全部只读,未下载任何包文件)。
//!
//! **依赖边(DECISIONS D56 裁决②)**:本文件只交判据与形状;HKLM 探测、凭据管理器、
//! 进程/端口的**取数与执行**住在装配根(bg-app/bg-win32),经注入接缝进来 ——
//! `xtask/src/gate.rs` 禁止 bg-modules → bg-win32。

use serde_json::Value;

// ---------- 身份与来源 ----------

pub const REPO_OWNER: &str = "kunkundi";
pub const REPO_NAME: &str = "crossdesk";
pub const REPO_URL: &str = "https://github.com/kunkundi/crossdesk";
/// 仓库 API `description` 字段中文原句(GET /repos/kunkundi/crossdesk,2026-12-07 实测)
/// —— description 取材口径(本家无 hanxi catalog 行可抄):只用上游原句,D32 裁到「。」。
pub const REPO_DESCRIPTION_ZH: &str = "一款支持 Web 客户端访问的轻量级跨平台远程桌面软件";
/// README_ZH.md:3 同句的网页侧镜像;本次该文件拉取连续 RST(网络抖动),行号未复核 ⇒ 未证实项。
pub const README_ZH_CLAIM: &str = "README_ZH.md 头部同句(草案 :406 账);本波未复核行号";

// ---------- 交付形制(草案 §2,本波逐条复验) ----------

pub const EXE_NAME: &str = "CrossDesk.exe";
/// 伴随服务进程名。**仅作 external 识别,不受管辖、不随宿主杀**
/// (`CrossDeskService` 按需启动:nsis_script.nsi:18、355;豁免口径抄 rustdesk 家,
/// docs/refactor/spec-draft-b.md:108「安装版服务侧不受管辖」)。
pub const SERVICE_EXE: &str = "crossdesk_service.exe";
/// 会话辅助进程名,同上仅识别。
pub const SESSION_HELPER_EXE: &str = "crossdesk_session_helper.exe";
/// 崩溃恢复 daemon = 主程序自身带旗的子进程(runtime_daemon.cpp:16、180-216:
/// 1s 重启延迟、先 SetEvent 等待、超时才 TerminateProcess)。它是托管实例的子代,
/// 归 JobObject 整树收口;它**不是**服务。
pub const DAEMON_FLAG: &str = "--windows-daemon";

/// 百工托管的进程名(唯一)。**服务侧两枚不在其列** —— 判据
/// [`is_service_side`] 为真者一律不受管辖(红线②声明面闸的被扫对象就是这张表)。
pub const MANAGED_PROCESSES: &[&str] = &[EXE_NAME];

/// 进程名是否属托管面(大小写不敏感)。
pub fn is_managed_process(name: &str) -> bool {
    MANAGED_PROCESSES
        .iter()
        .any(|m| m.eq_ignore_ascii_case(name))
}

/// 进程名是否属"仅识别、不管辖"的服务侧(大小写不敏感)。
pub fn is_service_side(name: &str) -> bool {
    name.eq_ignore_ascii_case(SERVICE_EXE) || name.eq_ignore_ascii_case(SESSION_HELPER_EXE)
}

/// 解包树目录名前缀(草案 §8 `tree_prefix = crossdesk_`;兼作
/// `tree::locate_anchor` 的单层包装收割过滤,windterm 同族用法)。
pub const TREE_PREFIX: &str = "crossdesk_";
/// 便携资产形制:**只声明 x64 便携 zip**(D59 主会话默认②"便携 zip 先行";
/// 实测名 `crossdesk-win-x64-portable-v1.7.8-20261201.zip` —— 名字里带 `v` 前缀段,
/// 但 `AssetRule::pick` 的版本包含判据取剥 v 的归一版本串,子串照样命中,实测 32 行全配中)。
pub const PORTABLE_PATTERN: &str = "crossdesk-win-x64-portable-*.zip";
/// 安装版 NSIS exe 的形制(`crossdesk-win-x64-v1.7.8-20261201.exe`,56/57 行在场)。
/// **只登记识别,不进 spec** —— 便携先行裁决下百工不代装安装版:它会注册服务
/// (按需启动)、写 HKLM,且 LogonUI 凭据提供程序落 `$SYSDIR`(nsis_script.nsi:154-157),
/// 正是 D59 默认②"收益低而风险高"那半边。
pub const INSTALLER_PATTERN: &str = "crossdesk-win-x64-*.exe";

/// **tag 形状闸(本家 = `Spec::tag_glob` 的第一消费者,DECISIONS §6.7 第 9 条)**:
/// `v*.*.*` = "v 前缀 ∧ 至少两个点段"。判定走引擎唯一一枚
/// [`bg_artifact::spec::glob_match`](大小写不敏感;tag 空回落归一化 version ——
/// 语法逐字沿用 `Channel::tag_glob`,**不发明第二套匹配**)。
///
/// 两面都钉死(57 条逐条 in/out 在 `tests/crossdesk_spec.rs` 跑表):
/// - **出局 2 条**:`latest`(滚动条目,挂 528 个历年资产;GitHub flag=false ⇒ 光靠
///   预发布剔重挡不住,必须形状闸 —— 引擎注释点名的正是本家)与
///   `android-v1.6.0-20261002`(平台前缀行,草案 §8 裁决排除)。两者拒因都是
///   `TagShape`,**不是静默少两条**;
/// - **入列 55 条**:主形制 `vX.Y.Z-YYYYMMDD`、变体 `-N-` 重发(实测 3 条)、
///   `-YYYYMMDD-<7位hash>`(实测 20 条)、`beta`(实测 5 条,flag=false ⇒ 属"含 `-`
///   ≠ 预发布"的引擎论证本体)、裸形 `v1.0.0`(无日期段的初版,5 个资产里含
///   `crossdesk-win-x64-1.0.0.exe` —— 它是 23 条"仅 exe"合法版本之一,误伤即谎报)。
///
/// glob 表达不了的账如实登记(引擎字段注同文):`*` 说不出"数字段"——
/// 假想形如 `vX.Y.Z-betaSN` 的行会照常入列;本家**不另加第二道方言闸**(单源纪律:
/// 形状账只在引擎列表层结一次),上游现行 57 条里没有这种行,出现时按资产闸
/// "无匹配资产"如实降级。
/// **边界**:tag 空回落归一化 version,而归一值不补 `v` ⇒ 无 tag 行(站点形)对本 pattern
/// 恒拿 TagShape;GitHub 源恒带 tag,本家不受影响(方向钉在测试,不是巧合)。
pub const TAG_GLOB: &str = "v*.*.*";

/// 滚动条目(陷阱本体):tag 与实测资产数,判据 `latest_exits_with_named_reason` 用。
pub const ROLLING_LATEST_TAG: &str = "latest";
pub const ROLLING_LATEST_ASSETS: usize = 528;

/// tag 形制账(草案 §2;计数 = 本波 57 条逐形制清点,21+3+25+5+1=55 入列 + 2 出局)。
pub const TAG_SHAPES: &[(&str, &str, usize)] = &[
    ("vX.Y.Z-YYYYMMDD", "主形制", 21),
    ("vX.Y.Z-1-YYYYMMDD", "重发变体(-N-)", 3),
    ("vX.Y.Z-YYYYMMDD-<7hex>", "提交戳变体", 25),
    ("vX.Y.Z-beta-<7hex>", "beta 变体(flag=false)", 5),
    ("v1.0.0", "无日期段初版", 1),
    ("latest", "滚动条目 ⇒ 出局(528 资产)", 1),
    ("android-*", "平台前缀 ⇒ 出局(草案 §8)", 1),
];

// ---------- 架构账(红线⑤:文档与货架不符,档案 #40 族) ----------

/// 上游文档宣称:README.md:90「x64 and x86. Installer and portable packages for both
/// architectures」+ BUILD_EN.md:32-35 x86 便携构建段(草案引 :42-52 已漂移)。
pub const ARCH_CLAIM: &str = "README.md:90 / BUILD_EN.md:32-35 宣称 x64+x86 双架构";
/// 实测 57 条货架:**32 位 x86 Windows 资产 = 0**(唯一含 "x86" 的名字是
/// `crossdesk-win-x86_64-0.0.1.exe` —— 远古 0.0.1 的 x64 命名噪声,草案 §2 同判)。
pub const ARCH_MEASURED_X86_WIN_ASSETS: usize = 0;
/// 一句话账(进声明面注释与 rpc 输出,供"为什么 spec 只写 x64"回读):
pub const ARCH_DISCREPANCY: &str =
    "官方文档说的 ≠ 货架上有的:文档宣称 x64+x86(README.md:90),实测 57 条 x86 Windows 资产=0 ⇒ 声明面只写 x64";

// ---------- 完整性(D59/§6.7 第 8 条:本家是 require_official_digest 的开闸论证体) ----------

/// 本波实测:57 条 891 资产**全部**带 GitHub `digest: sha256:`(草案 212/212 为当时
/// 快照,方向一致:零缺)。无任何 `.sha256/.sig/.asc` sidecar ⇒ 信任根只有这一枚。
pub const OFFICIAL_DIGEST_COVERAGE: &str = "891/891(2026-12-07 复测;草案快照 212/212 同向)";
/// `require_official_digest = true` 的"哪天上游漏挂摘要"答案(必须落成判据,不许口头):
/// 该行**整行在列表层出局**,拒因逐字 = `GateVerdict::Digest::phrase` 的
/// 「无官方摘要,不入列表」——机主看到的是"出局 + 点名原因",**不是**一条挂着徽章
/// 仍可被不校验安装的版本行。为什么值得收紧:本包是**会写服务/HKLM/LogonUI 的安装家族**
/// 的执行体,无信任根的代装等于拿机主的登录面赌上游手滑;而开闸代价实测为零
/// (57/57 行一条都不会被这条闸剔掉)。
pub const DIGEST_GATE_ANSWER: &str =
    "上游漏挂摘要 ⇒ 该行列表层出局、拒因「无官方摘要,不入列表」;不列出、不供装、不静默";
pub const GATE_VERDICT_DIGEST_PHRASE: &str = "无官方摘要,不入列表";
pub const GATE_VERDICT_SHAPE_PHRASE: &str = "tag 形状不符合声明,不入列表";

// ---------- 许可证与签名(草案 §1,D59 解除阻塞) ----------

pub const LICENSE: &str = "GPL-3.0-only/LICENSE:1-2 SPDX 头(README.md:407 同文);API 报 NOASSERTION 是被文件头两行标题打断的探测假象";
/// ≤`v1.3.6` = LGPL-3.0、`v1.4.0-20260727` 起 = GPL 全文(D59 默认③:**入账不入 spec**
/// —— 记在这里与草案 §1,真出现"给用户看许可文本"的场景按版分界说话)。
pub const LICENSE_VERSION_SPLIT: &str = "≤v1.3.6 LGPL-3.0 → v1.4.0-20260727 起 GPL-3.0-only";
pub const SIGNING: &str = "官方 Windows 包由 SignPath Foundation 签名(README.md:411-413)";
pub const HOSTED_VERDICT: &str =
    "托管结论:只代管上游官方安装包、不打进百工发布物 = 无障碍(D59;D31 红线同向,分发义务不触发)";

// ---------- 进程/服务/唤窗模型(草案 §3;本家最深的地方) ----------

/// 单实例锁:`Global\CrossDesk.<SID>.<role>`,**按用户隔离**(SID 段),
/// 崩溃自动释放、无 PID 文件(single_instance.cpp:40-63;role ∈ launcher/client/service-cli)。
/// `ProcessRule::mutex` 留 None 的理由就在这条动态段上 —— 句柄名含 SID,静态声明位
/// 装不下一个字面量;**且它不是全局锁**,`Quirks::SINGLE_INSTANCE_GLOBAL` 不置。
pub const MUTEX_PATTERN: &str = "Global\\CrossDesk.<SID>.<role>";
pub const MUTEX_ROLES: &[&str] = &["launcher", "client", "service-cli"];

/// 唤窗语义(与 rustdesk **相反**,草案 §7 判定"不能照抄"):二次启动命中锁后
/// **把激活转发给已运行实例、自己退出**(single_instance.cpp:60-62 返回 kAlreadyRunning,
/// 及 `apps/desktop/src/platform/instance_activation.h` 的激活接收器)。
/// 接收器注释原话:
///   "Created only by the interactive GUI... remain pending until the UI is ready to show itself"
/// ⇒ 百工侧正确形状 = 引擎再 launch 一次 exe = `Messenger::SecondInstance` 同族语义。
pub const ACTIVATION_MODEL: &str = "二次启动 → 转发激活 → 自退(per-user 锁);不产生第二个常驻实例";
/// 声明面不许出现的唤窗谎话形状(rustdesk 的 spawned-new 语义严禁抄进本家)。
pub const FORBIDDEN_ACTIVATE_CLAIMS: &[&str] = &[
    "派生第二实例开新窗",
    "再起一个实例",
    "又起了一个实例",
    "spawned-new",
];

/// 退出模型:关主窗 = **仅隐藏驻托盘**(USER_GUIDE_EN.md:166、180 原句 "Closing the
/// main window hides it and keeps the app running"),托盘退出走 SDL_EVENT_QUIT 优雅路径;
/// WM_CLOSE 在本家**不是**可靠退出通道 ⇒ quit_signal 取家族基准 WindowClose 只是"先请它
/// 自行退出"的投递段,宽限耗尽必落 JobObject 强杀 —— 这句实话写在 quit_advisory,不装优雅。
pub const EXIT_MODEL: &str = "主窗 WM_CLOSE = 藏窗不退程序(托盘型);优雅退出只有托盘菜单路径";

// ---------- 凭据与数据落点(草案 §4;**D48③ 的"明文便携"在本家不适用**) ----------

/// 记住的连接密码/解锁密码:**Windows 凭据管理器**(`CredWriteW`,CRED_TYPE_GENERIC,
/// CRED_PERSIST_LOCAL_MACHINE;credential_store.cpp:15-38)——明文不落文件,百工不代读写。
pub const CREDMAN: &str =
    "连接/解锁密码存 Windows 凭据管理器(GENERIC + PERSIST_LOCAL_MACHINE),明文不落文件";
/// 数据落点**路径**登记表(红线:只存路径,绝不抄内容;`unattended_config.cpp:180-182`
/// 实证 `status.json` 把 device_id 与 password 明文写入 —— 那是 SYSTEM 域文件,百工**不读不抄**)。
pub const DATA_PATHS: &[(&str, &str)] = &[
    (
        "设置/连接记录(安装版)",
        "%LOCALAPPDATA%\\CrossDesk\\cache\\config.ini(USER_GUIDE_EN.md:315)",
    ),
    (
        "便携版数据",
        "与 CrossDesk.exe 同级的 data/ 目录(USER_GUIDE_EN.md:315);托管实例即落在 versions/crossdesk/crossdesk_<ver>/ 内",
    ),
    (
        "LAN 直连身份(密文文件)",
        "identity.json + password-key(32B owner-only ACL;lan_identity.cpp:78-94,草案 §4)",
    ),
    (
        "无人值守(SYSTEM 域,百工不读)",
        "%ProgramData%\\CrossDeskUnattended\\* + HKLM\\SOFTWARE\\CrossDesk\\Unattended(nsis_script.nsi:359、381)",
    ),
    (
        "HKCU 键",
        "HKCU\\Software\\CrossDesk(草案 §6 残留档)",
    ),
];
/// 明令**不读**的落点(unattended 域含明文 device_id+password 行,凭据管理器条目同理)。
pub const NEVER_READ: &[&str] = &[
    "%ProgramData%\\CrossDeskUnattended\\status.json",
    "Windows 凭据管理器条目内容",
    "password-key 文件内容",
];
/// 百工账本允许出现的键(引擎通用集,同 windterm 口径):没有一处装得下凭据。
pub const LEDGER_KEYS: &[&str] = &[
    "module",
    "version",
    "origin",
    "installed_at",
    "exe",
    "digest",
    "imported",
];
/// 凭据键名词表(声明面/rpc 输出扫描器 [`credential_hits`] 的键名档;与 windterm 同纪律)。
pub const CREDENTIAL_KEY_NAMES: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "secret",
    "token",
    "apikey",
    "api_key",
    "credential",
    "credentials",
    "credentialblob",
    "device_id",
    "identityfile",
    "sessionkey",
    "private_key",
];
/// 凭据材料特征串(值档):PEM/密钥环前缀 —— 命中即越界。
pub const SECRET_MATERIAL_MARKERS: &[&str] = &[
    "BEGIN OPENSSH PRIVATE KEY",
    "BEGIN RSA PRIVATE KEY",
    "BEGIN PRIVATE KEY",
    "CRED_TYPE_GENERIC",
    "CredReadW",
    "CredWriteW",
];
/// 递归扫描 JSON:键名命中 [`CREDENTIAL_KEY_NAMES`]、字符串值命中
/// [`SECRET_MATERIAL_MARKERS`] 都算命中(空 = 干净)。`DATA_PATHS` 里的**路径**
/// 不算命中 —— 本家红线是"只存路径、绝不抄内容",路径在场正是合规形状。
pub fn credential_hits(value: &Value) -> Vec<String> {
    let mut hits = Vec::new();
    walk(value, "$", &mut hits);
    hits
}

fn walk(value: &Value, path: &str, hits: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if CREDENTIAL_KEY_NAMES
                    .iter()
                    .any(|bad| key.to_ascii_lowercase() == *bad)
                {
                    hits.push(format!("{path}.{key} 键名即凭据字段"));
                }
                walk(child, &format!("{path}.{key}"), hits);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                walk(child, &format!("{path}[{i}]"), hits);
            }
        }
        Value::String(text) => {
            let upper = text.to_ascii_uppercase();
            if let Some(marker) = SECRET_MATERIAL_MARKERS
                .iter()
                .find(|m| upper.contains(&m.to_ascii_uppercase()))
            {
                hits.push(format!("{path} 值含凭据材料特征 {marker:?}"));
            }
        }
        _ => {}
    }
}

// ---------- 卸载 / 残留 / purge(草案 §6;红线④) ----------

/// 安装态探测锚点(nsis_script.nsi:14 `!define UNINSTALL_REG_KEY "CrossDesk"` 字面、
/// :182-190 写、草案 §6 复核):
/// **执行件在装配根**(gate 禁 bg-modules → bg-win32),本家常数只是判据单源。
pub const HKLM_UNINSTALL_ANCHOR: &str =
    "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\CrossDesk";
pub const HKLM_UNINSTALL_VALUES: &[&str] = &[
    "DisplayName",
    "UninstallString",
    "DisplayVersion",
    "InstallLocation",
];
/// 卸载模型:托管便携版卸 = 删落位目录(引擎 typed 入口);**系统安装版百工不代跑** ——
/// 它的 uninstall.exe 会删 `$SYSDIR\\crossdesk_unlock.dll`、注销 LogonUI 凭据提供程序、
/// sc delete 服务,**可能要求重启**(nsis_script.nsi:241-243、284),一律引导系统入口。
pub const UNINSTALL_MODEL: &str =
    "便携落位目录引擎自删;安装版卸载引导「设置-应用」,百工绝不代跑(会删 $SYSDIR 文件、可能要重启)";
/// purge 项**只登记不实施**(照 sysinfo `MAINTENANCE_REGISTERED` 形制:第三元素 = 未接线)。
/// 上游实证:`--purge-local-data` 由 NSIS 卸载器**勾选才跑**(默认不勾、静默恒保留;
/// nsis_script.nsi:254 ExecWait)。它删的正是装着 identity.json/password-key 的数据目录。
pub const PURGE_REGISTERED: &[(&str, &str, bool)] = &[(
    "purge.local_data",
    "清理 CrossDesk 本地数据(上游卸载器的可选勾选;nsis_script.nsi:254)",
    false,
)];
pub const PURGE_REFUSAL: &str =
    "本地数据清理只登记不实施:该项属上游卸载勾选语义、删的是含身份文件的用户数据目录,未获单列批准不代跑";
/// 卸载残留档(草案 §6;官方明说 CredMan 条目可能残留,驱动只删自己装的那个 ——
/// `usbmmidd_v2` 以 HKLM `UsbmmiddDriverInstalled` 为凭,FAQ.md:84、135)。
pub const RESIDUE: &[&str] = &[
    "HKCU\\Software\\CrossDesk",
    "%ProgramData%\\CrossDeskUnattended",
    "%LOCALAPPDATA%\\CrossDesk",
    "便携 data/",
    "CredMan 条目(官方自述可能残留)",
    "虚拟显示器驱动挂起删除(需重启)",
];

// ---------- 端口与出网(草案 §5) ----------

/// 直连被控端 TCP 口(第一候选;占用则系统分配并保存 —— USER_GUIDE_EN.md:73、82)。
pub const PORT_DIRECT: u16 = 52888;
/// 离线判据(草案明标**推断**):直连模式不依赖云端信令 ⇒ 取"52888 监听存活"档,
/// 启动即发的官方版本检查(PRIVACY.md,请求不带设备 ID)**白名单化、不判失败**。
pub const OFFLINE_GUESS: &str = "离线判据=TCP 52888 监听存活(推断);官方版本检查出网白名单化";
/// 信令/中继(草案 §5;`config_center.h` 已迁 `apps/desktop/src/config_center/`,
/// 本波该路径拉取未成 ⇒ **9099 数值待复核**,照草案挂账)。
pub const SIGNAL_UNVERIFIED: &str = "ID 模式信令 wss api.crossdesk.cn:9099(草案 §5,路径漂移待复核)";

// ---------- 服务侧禁词(红线②声明面闸的被扫词表) ----------

/// 上游 CLI 的全套服务/无人值守动词(USER_GUIDE_EN.md:461、476、506-508)。
/// 这些词**只许作为禁词表出现**:声明面(actions/rpc 面/args)命中任何一个 = 谎报管辖。
pub const SERVICE_WORDS: &[&str] = &[
    "--service-install",
    "--service-start",
    "--service-stop",
    "--service-status",
    "--service-ping",
    "--service-uninstall",
    "--unattended-enable",
    "--unattended-disable",
    "--unattended-status",
];

// ---------- 日志面(草案 §4 末行;红线⑥) ----------

/// 官方自述:诊断日志导出 ZIP "contains unredacted logs"(USER_GUIDE_EN.md:349)。
/// ⇒ 百工侧**不代跑导出**(没有 export 动词),更**不把上游日志接进百工日志面**
/// (`has_stdout_log = false`;需要日志时只给 open_dir 路径指引,由用户在上游界面自决)。
pub const LOG_EXPORT_WARNING: &str =
    "官方自述导出 ZIP 含未脱敏日志(USER_GUIDE_EN.md:349)⇒ 百工不代跑导出、不接日志面,只给路径指引";
