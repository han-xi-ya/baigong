//! windterm 方言的**纯判据与常量** —— 逐条一手出处,零 IO、零进程、零网络。
//!
//! 为什么判据住在这里而不是 `mod.rs`:xtask 的 dialect 闸只数 `mod.rs` 的行数
//! (`xtask/src/gate.rs::DIALECT_CAP`,bcu 同族先例),把判据写进 `mod.rs` 就得为预算
//! 删注释;本文件不受预算约束,**注释一条不许少**。
//!
//! 一手来源:`../hanxi/internal/modules/windterm/`(`module.go`/`service.go`/`store.go`
//! /`models.go` + `version/` + `instance/` 逐文件读完),上游实测走 GitHub API
//! (`kingToolbox/WindTerm` releases `per_page=100`,**未下载任何包文件**)。

use serde_json::Value;

// ---------- 命名与布局(定名关系的单源) ----------

/// 主程序名:**版本无关**,资产名带版本而 exe 名不带。
/// hanxi `version/manager.go:42`(`exeName = "WindTerm.exe"`)与
/// `instance/probe_windows.go:22`(`exeImageName = "WindTerm.exe"`,实测 2.7.0 便携包)同值
/// ⇒ 百工侧 `layout.anchor`、`process.exe`、外部实例进程名三者同字面量。
pub const EXE_NAME: &str = "WindTerm.exe";

/// 百工版本目录前缀(`versions/windterm/windterm_<ver>`):照 hanxi
/// `version/manager.go:44-45`(`treeEntryName = "windterm"` → `<root>/windterm_<version>`)。
pub const TREE_PREFIX: &str = "windterm_";

/// 上游 zip 的**包根包裹层**目录名前缀(`WindTerm_2.7.0/`):hanxi
/// `version/manager.go:15-18`(实测 2.7.0)+ `:415-428`(`findPayloadExe` 按通配
/// `WindTerm_*/WindTerm.exe` 定位)。目录名段取的是**资产版本**而非 tag
/// (tag 2.6.0 的包根是 `WindTerm_2.6.1/`,见 [`asset_version`])。
pub const WRAPPER_PREFIX: &str = "WindTerm_";

/// 纳管资产形态 glob(百工引擎 `AssetRule::PortableZip` 只吃 glob)。
/// 照 hanxi `version/remote.go:128-129` 的
/// `(?i)^WindTerm_[\d.]+_Windows_Portable_x86_64\.zip$` 转写;
/// **glob 比那条 regex 宽**(`*` 会吞掉 `_Prerelease_3` 这类中段),差额由
/// [`matches_hanxi_portable_regex`] 与版本闸兜住,判据见 `tests/windterm_spec.rs`。
pub const PORTABLE_PATTERN: &str = "WindTerm_*_Windows_Portable_x86_64.zip";

/// 上游会话/凭据数据目录名(2.4.0 起):官方 release notes 2.4.0 段原文
/// 「[APP] **Supports specifying the path of the `.wind` profiles folder**…」+
/// 维护者在 discussion #635 的答复「Replace the new `.wind/profiles` folder with the
/// old `profiles` folder」。**本常量只用于"声明面不许出现它"的反向判据**
/// (见 [`leaks_data_path`]),百工从不读写这个目录。
pub const DATA_MARKER: &str = ".wind";

/// 数据目录内**不许进百工声明面**的路径段/文件名(全部取自上游 release notes 与
/// hanxi 包注释的实证名词,不是猜的):`profiles`/`vdefault` 见 2.4.0 notes 的
/// `.wind/profiles`;`user.keys`/`user.sessions` 见 issue #2738 与维护者答复里
/// 「all the sessions and configuration」所指的 profiles 内容物。
pub const DATA_PATH_TOKENS: &[&str] = &[
    ".wind",
    "profiles",
    "vdefault",
    "user.keys",
    "user.sessions",
    "windterm.ini",
];

// ---------- 时长档(与 hanxi 常数一一对应) ----------

/// 冷启动就绪上限:hanxi `service.go:28-30`(`readyTimeout = 20 * time.Second`,
/// 原注「Qt 全家桶(4900+ 文件、含内嵌 vcxsrv/winpty 资源加载)首窗出现明显慢于
/// 极速内核家族,20s 保守上限」)。
pub const READY_TIMEOUT_MS: u64 = 20_000;

/// 就绪轮询间隔:hanxi `instance/probe_windows.go:75`(`time.Sleep(150 * time.Millisecond)`),
/// 与百工 `ReadyProbe::dual_factor` 的内核基准同值(`packages/go/supervisor/engine.go:19-20`)。
pub const READY_POLL_MS: u64 = 150;

/// 优雅退出宽限:hanxi `instance/instance.go:52-55`(`closeGracePeriod = 5 * time.Second`,
/// 原注「比看图/截图家族(2~2.5s)宽——WindTerm 关窗要落盘会话索引与会话确认交互」)。
/// 百工侧 `process.grace_ms` 必须与本值同数(测试逐条对账),方言不许再造第二份常数。
pub const GRACE_MS: u64 = 5_000;

// ---------- 凭据红线 ----------

/// **账本键名禁词表**(大小写不敏感):SSH 终端会碰主机列表/私钥/密码,机主裁决
/// 「密码、token 这类东西不许明文存」(`docs/refactor/DECISIONS.md` D 项)。
/// 百工侧的执行形态不是"加密存",而是**根本不存**:任何进百工账本/声明面的 JSON
/// 都不许出现下面这些键名(扫描器 [`credential_hits`] 逐键名比对)。
pub const CREDENTIAL_KEY_NAMES: &[&str] = &[
    "password",
    "passwd",
    "pass",
    "passphrase",
    "privatekey",
    "private_key",
    "privkey",
    "secret",
    "token",
    "apikey",
    "api_key",
    "credential",
    "credentials",
    "id_rsa",
    "id_ed25519",
    "identityfile",
    "authorized_keys",
    "pubkey",
    "sessionkey",
    "masterpassword",
    "master_password",
];

/// **凭据材料特征串**:出现在任何字符串值里都算越界(PEM 头/OpenSSH 公钥前缀/
/// bcrypt 前缀)。这些是形状特征,与"提到私钥两个字"无关 —— 话术里说"密钥索引数据"
/// 是必要告知,不算命中。
pub const SECRET_MATERIAL_MARKERS: &[&str] = &[
    "BEGIN OPENSSH PRIVATE KEY",
    "BEGIN RSA PRIVATE KEY",
    "BEGIN DSA PRIVATE KEY",
    "BEGIN EC PRIVATE KEY",
    "BEGIN ENCRYPTED PRIVATE KEY",
    "BEGIN PRIVATE KEY",
    "ssh-rsa AAAA",
    "ssh-ed25519 AAAA",
    "ssh-dss AAAA",
    "$2b$",
    "$2a$",
];

/// hanxi 侧 windterm 的**全部本地账本键**(实测两份 JSON 结构,零凭据):
/// - `<stateDir>/windterm.json`:`store.go:21-24`(`activeVersion`、`followOnExit`);
/// - 版本目录 `meta.module.json`:`version/manager.go:496-502`
///   (`source`、`isImport`、`verifiedHash`、`zipSize`、`computedSHA`)。
///
/// 本表是**扩面上限**:百工侧要新增账本键时,先证明它不在这两份之外携带任何内容。
pub const HANXI_LEDGER_KEYS: &[&str] = &[
    "activeVersion",
    "followOnExit",
    "source",
    "isImport",
    "verifiedHash",
    "zipSize",
    "computedSHA",
];

/// 递归扫描 JSON:**键名**命中 [`CREDENTIAL_KEY_NAMES`]、**字符串值**命中
/// [`SECRET_MATERIAL_MARKERS`] 都记一条命中(返回命中说明,空 = 干净)。
/// 数组逐个下钻;对象键名按小写比对(上游 JSON 是 camelCase/snake_case 混形,
/// 大小写不敏感才不会给"Password"留后门)。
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

/// 这段文本是不是**指到了数据目录内部**(路径段/文件名命中 [`DATA_PATH_TOKENS`])。
/// 判据目的:百工的声明面只许出现"程序锚点"和"目录记号",连凭据文件的**路径**
/// 都不进 —— hanxi 侧同样如此(`service.go:507-520` 的 `OpenDir` 收的是版本目录,
/// 它没有 ConfigDir/读 profiles 的任何 RPC)。
pub fn leaks_data_path(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    DATA_PATH_TOKENS
        .iter()
        .any(|token| lower.contains(&token.to_ascii_lowercase()))
}

// ---------- 版本与资产形制 ----------

/// 大小写不敏感剥前缀(glob 与 hanxi 的 `(?i)` 同口径)。
fn strip_prefix_ci<'h>(hay: &'h str, needle: &str) -> Option<&'h str> {
    if hay.len() < needle.len() || !hay.is_char_boundary(needle.len()) {
        return None;
    }
    let (head, tail) = hay.split_at(needle.len());
    head.eq_ignore_ascii_case(needle).then_some(tail)
}

/// 大小写不敏感剥后缀。
fn strip_suffix_ci<'h>(hay: &'h str, needle: &str) -> Option<&'h str> {
    if hay.len() < needle.len() {
        return None;
    }
    let split = hay.len() - needle.len();
    if !hay.is_char_boundary(split) {
        return None;
    }
    hay[split..]
        .eq_ignore_ascii_case(needle)
        .then_some(&hay[..split])
}

/// hanxi `version/remote.go:128-129` 那条 regex 的等价判据(**不收**中段带
/// `_Prerelease_N` 的名字)。glob 比它宽,所以百工侧多出来的这一段由本函数兜住:
/// 若哪天上游在同一 release 里混挂预发布资产名,本判据仍能识破。
pub fn matches_hanxi_portable_regex(name: &str) -> bool {
    let Some(body) = strip_prefix_ci(name, WRAPPER_PREFIX) else {
        return false;
    };
    let Some(body) = strip_suffix_ci(body, "_Windows_Portable_x86_64.zip") else {
        return false;
    };
    !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// 从资产名切出版本段(`WindTerm_2.6.1_Windows_Portable_x86_64.zip` → `2.6.1`)。
/// 上游**版本口径以 tag 为准、资产名只做定位**是 hanxi 的裁决
/// (`version/remote.go:8-9`「tag 与资产文件名版本存在错位(tag 2.6.0 挂
/// WindTerm_2.6.1_*.zip,上游修订重传不改 tag)」),本函数负责把那个错位**量出来**。
pub fn asset_version(name: &str) -> Option<&str> {
    let rest = strip_prefix_ci(name, WRAPPER_PREFIX)?;
    let end = rest.find('_')?;
    let ver = &rest[..end];
    (!ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit() || b == b'.')).then_some(ver)
}

/// tag 与资产版本是否一致(tag 允许带/不带 `v`)。
pub fn tag_matches_asset(tag: &str, asset_name: &str) -> bool {
    let tag = tag.trim().trim_start_matches(['v', 'V']);
    asset_version(asset_name) == Some(tag)
}

/// hanxi `version/remote.go:58-60` 的稳定通道 tag 形状闸
/// (`plainSemverTag = ^\d+\.\d+\.\d+$`,原注「WindTerm 上游 tag 无 v 前缀,如 2.7.0;
/// v0.8 历史 tag 与 2.7-prerelease-3 预发布 tag 均被形状过滤拒收」)。
/// **百工引擎侧今天没有这一位**(`fetch::parse_releases_body` 只滤 draft),
/// 所以本函数是方言的判定核,缺口记在 `spec.rs::min_version` 注与交付汇报。
pub fn is_stable_tag_shape(tag: &str) -> bool {
    let mut segments = tag.split('.');
    segments.all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        && tag.matches('.').count() == 2
}

/// 展示版本归一:照 hanxi `version/manager.go:396-413`(`normalizeVersion`)——
/// 剥一层既有前导 `v`/`V`,**含点段**统一补小写 `v`;无点段(`imported-<12hex>` 兜底令牌)
/// 保持裸形,绝不产出 `vvimported-`。百工侧账本存的是去 v 的归一值
/// (`fetch::parse_releases_body` 的 `tag.trim_start_matches('v')`),展示走本函数。
pub fn display_version(token: &str) -> String {
    let trimmed = token.trim();
    let body = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
    if body.is_empty() || !body.contains('.') {
        return body.to_string();
    }
    format!("v{body}")
}

/// 包根包裹目录名(hanxi `findPayloadExe` 的通配命中形):
/// `WindTerm_<资产版本>`。**注意段取自资产版本**——tag 2.6.0 的包根是 `WindTerm_2.6.1`,
/// 所以任何把 `WindTerm_<tag>` 写死的落位路径都注定在某些版本上失败
/// (百工侧靠剥壳 + 版本无关锚点绕开,见 `spec.rs` 的 layout/process 注)。
pub fn wrapper_dir_name(asset_version: &str) -> String {
    format!("{WRAPPER_PREFIX}{asset_version}")
}

// ---------- 话术事实(方言 RPC 与判据共用,避免第二来源) ----------

/// 上游清单档:`asInvoker`(无 740 提权契约)。出处 hanxi
/// `instance/prober.go:10-12`(「主程序 manifest 为 asInvoker(无 740 提权契约)」)与
/// `version/manager.go:16`(「主程序 WindTerm.exe(asInvoker manifest,无提权要求)」)。
pub const MANIFEST: &str = "asInvoker";

/// 提权链在百工侧的现状:`bg_win32::elevate` 的 `run_elevated`/`is_elevated`
/// 产品侧零消费点(2026-12-06 复核,`docs/refactor/MODULES.md` §6.2 同记)。
/// windterm 因 asInvoker **不需要**它,所以本位不是"欠接线"而是"本家用不上";
/// 声明面因此**不许**出现任何以提权为前置的动词。
pub const ELEVATE_WIRED: bool = false;

/// 外部实例以管理员运行时的如实降级(hanxi `service.go:451-452` 的 `MethodBlocked`
/// 话术 + `instance/instance.go:12`「提权目标 UIPI 拦截如实降级(blocked)」)。
pub const EXTERNAL_ELEVATED_GUIDANCE: &str =
    "该 WindTerm 以管理员权限运行,百工无法代为终止;请在它自己的窗口内退出。";

/// 提权话术的反面清单:任何一档都不许说成"百工已/将替你提权"(档案 #32 同族)。
pub const FORBIDDEN_ELEVATE_CLAIMS: &[&str] =
    &["已为你提权", "已代为提权", "百工将自动重启为管理员"];

/// confirm-force 档的风险告知(逐字取 hanxi `service.go:34` 的 `externalQuitRisk`;
/// N3 终裁把 windterm 归"中断有实际损失"的会话类:`module.go:12`、`instance.go:9-16`)。
pub const EXTERNAL_QUIT_RISK: &str = "该 WindTerm 是在百工之外自行启动的：优雅退出未生效，强制结束将立即断开其全部活动 SSH 会话并丢失终端现场。";

/// 交付完整性档:上游 releases **全量无 GitHub digest**(2026-12-06 实测 32 个 release、
/// 逐资产 `digest` 字段全缺),故远程安装的 `verifiedHash` 恒 false,完整性走
/// hanxi `version/manager.go:6-13` 的降级链(字节数 + zip CRC + 布局自检 + 自算摘要入账)。
pub const OFFICIAL_DIGEST_PRESENT: bool = false;
pub const VERIFIED_HASH: bool = false;

/// 降级链的四层名(逐条对应 hanxi `version/manager.go:6-13` 的包注释,
/// 百工侧的执行面归属在 `spec.rs` 的 install_channel/actions 注里逐条落)。
pub const INTEGRITY_LAYERS: &[&str] = &[
    "下载链:多镜像回退 + 每址重试 + 流式字节上限",
    "字节数核对(声明 content-length 与实际收数不符即拒)",
    "解包闸门(ZipSlip/条目数炸弹/CRC32 逐条校验)",
    "布局自检(包内必须有 WindTerm.exe 且非空)",
];
