//! 总览下发装配(§2.1 纯映射):fetch::Release / 本地账本行 / Spec 能力面 → JSON。
//! 零网络、零格式化重复:信息列判据一律走 [`bg_artifact::releaseinfo`],
//! 本文件只决定"发不发、发哪个键"(§0 纪律:格式化只调 releaseinfo)。
//! 唯一的系统调用例外:[`uptime_secs`] 读进程启动时刻(GetProcessTimes,本地、只读、
//! 无 IPC);其余函数仍是纯映射,可在无进程环境下逐条断言。

use bg_artifact::fetch::Release;
use bg_artifact::releaseinfo::{
    architectures, form_of, release_digest_grade, release_url, DigestGrade,
};
use bg_artifact::spec::{Source, Spec};
use bg_win32::terminate::TargetInfo;
use serde_json::{json, Value};

/// 远端 release 行(§2.1 `releases[]`)。
///
/// `tag` = [`bg_artifact::fetch::Release::tag`] 原值透传(fetch 层已保留 `tag_name`,
/// 改造前在此恒 null)。空 tag(官网页解析行、无 tag 概念的上游)→ 发 null,
/// UI 按 §2.2 回落直显 version,不造 `v` 前缀假账。
/// `release_url` = [`release_url`] 拼接结果,判据见 [`release_page_url`]。
///
/// `is_pre` 照 hanxi:徽标只认 GitHub `prerelease` 字段,不解析版本后缀
/// (`ManagedVersionPanel.vue:268-270`、`openidea/version/remote.go:264-265`)。
pub fn release_row(
    spec: &Spec,
    r: &Release,
    installed: bool,
    is_current: bool,
    running: bool,
) -> Value {
    let chosen = spec.asset.pick(&r.assets, &r.version);
    let archs: Vec<&str> = architectures(&r.assets)
        .into_iter()
        .map(|a| a.label())
        .collect();
    // note = 不可装原因(§2.1):已装/可装都不标注;"仅 ARM 包"只在全部资产都是
    // ARM 档时给,混发 x64 却没匹配上的是 pattern 问题,归"无匹配资产"。
    let arm_only = !archs.is_empty() && archs.iter().all(|a| *a == "arm64" || *a == "arm");
    let note = match (installed, chosen) {
        (false, None) if arm_only => Some("仅 ARM 包"),
        (false, None) => Some("无匹配资产"),
        _ => None,
    };
    json!({
        "version": r.version,
        "tag": text_or_null(r.tag.as_str()),
        "installed": installed,
        "is_current": is_current,
        "is_running": is_current && running,
        "is_pre": r.pre_release,
        "has_asset": chosen.is_some(),
        // 大小取"将被安装的那个资产"(chosen),不取全 release 合计
        "size_bytes": chosen.and_then(|a| a.size),
        "published": r.published_at,
        "archs": archs,
        "form": form_of(&r.assets),
        "digest_kind": digest_kind(r),
        "release_url": release_page_url(spec, r),
        "note": note,
    })
}

/// 空串/未知 → null(§2.1 的"拿不到就 null"口径;Slint 侧按"空不渲染")。
fn text_or_null(s: &str) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        json!(s)
    }
}

/// 逐版 Release 网页地址(§1 超越点 3:`releaseinfo::release_url`,hanxi 只有整模块
/// 「打开仓库」)。判据三条,任一不过即 null:
/// 1. **源必须是 GitHub**:`Source::Github{owner,name}` 之外(官网页 `Source::Site`、
///    无版本面 `Source::None`)拼出来的是假地址;`Source::Channels` 的多通道在 fetch 层
///    尚未接线(`fetch.rs` releases_blocking 显式 Err),行内也没有"属于哪个通道"的标记,
///    替它挑一个 owner/name 就是猜。
///    注:`spec.repo_url` 不参与 —— 它可以是任意 forge 地址,而 `release_url` 只会拼
///    `https://github.com/...`(它自己的注释点名 owner/name 来自 Spec 字面量)。
/// 2. **原 tag 必须在**:空 tag 时无从还原前缀形态。
/// 3. **拼完必须回验**结果以原 tag 结尾:`release_url` 只认「带不带 v」两档,且内部
///    会再剥一次 `v`/`V`(`releaseinfo.rs:543`),`vv1.2.3` / `V1.2.3` 这类还原不回去的
///    形态会拼出另一个地址 —— 它自己写着"绝不猜"(`releaseinfo.rs:525-527`),
///    所以这里对不上号就发 null,而不是赌一个。
fn release_page_url(spec: &Spec, r: &Release) -> Value {
    let (owner, name) = match &spec.source {
        Source::Github { owner, name } => (owner.as_str(), name.as_str()),
        _ => return Value::Null,
    };
    if r.tag.is_empty() {
        return Value::Null;
    }
    let url = release_url(owner, name, &r.version, r.tag_had_v());
    if url.is_empty() || !url.ends_with(r.tag.as_str()) {
        return Value::Null;
    }
    json!(url)
}

/// §2.1 `note` 的下限闸出局原因(spec.rs::min_version 注释边界③:
/// 「展示层若把出局原因说给用户,走 note 字段,不要静默吞掉」)。
///
/// 远端侧低于下限的行已在**列表层**被 [`bg_artifact::fetch::gate_releases`] 整体出局
/// (hanxi piik `version/remote.go:44-47,261-263`「宁拒不猜」同位),行都不存在、无从标注;
/// 这条注释落在**本地账本兜底行**上:导入链与 Start 链不受闸(hanxi 的如实缺口,
/// `spec.rs::min_version` 批注第②条),低于下限的已装/导入旧版本仍会经 `local_row` 进表 ——
/// 不静默吞的最低要求是**给行注因**,而不是替 hanxi 把行也藏掉。
/// 返回 None = 未设下限或该版本不在闸下。短话术对齐 note 列既有条目("无匹配资产")。
pub fn min_floor_note(spec: &Spec, version: &str) -> Option<String> {
    let floor = spec.min_version.as_deref()?;
    if spec.below_min_version(version) {
        Some(format!("低于托管下限 {floor}"))
    } else {
        None
    }
}

/// 仅本地账本有的行(远端没有该版本:导入兜底 / 断网时已装)。
///
/// 信息列全 null 的依据(不编造):`is_pre` 徽标来自上游 prerelease 字段
/// (§1 锁定规则),本地无上游证据 → 恒 false(承原实现口径);`Meta.origin`
/// 存的是摘要而非资产名(`tree.rs:162` install 写 `origin=digest`),
/// 无法回推 arch/form;`published` 是上游发布时间,拿 `installed_at` 冒充是假账。
/// `tag`/`release_url` 同样 null:[`bg_artifact::tree::Meta`] 里**没有 tag 字段**
/// (只有 version + origin + digest),导入兜底行的 version 本身可能是
/// `imported-<hash>` 这类内容哈希形态 —— 它不是 git tag,拼出的 Release 地址必是假账。
/// **note 是唯一非 null 例外**:模块设了下限且本版本在闸下时注出出局原因
/// (见 [`min_floor_note`];hanxi piik remote.go:44-47「宁拒不猜」的展示面)。
pub fn local_row(spec: &Spec, version: &str, is_current: bool, running: bool) -> Value {
    json!({
        "version": version,
        "tag": Value::Null,
        "installed": true,
        "is_current": is_current,
        "is_running": is_current && running,
        "is_pre": false,
        "has_asset": false,
        "size_bytes": Value::Null,
        "published": Value::Null,
        "archs": [],
        "form": Value::Null,
        "digest_kind": "none",
        "release_url": Value::Null,
        "note": min_floor_note(spec, version),
    })
}

/// 摘要信任档 → §2.1 线上键(`official | weak | none`),判据在 releaseinfo。
pub fn digest_kind(r: &Release) -> &'static str {
    match release_digest_grade(&r.assets) {
        DigestGrade::Official => "official",
        DigestGrade::Weak => "weak",
        DigestGrade::None => "none",
    }
}

/// 实例运行时长(§2.1 `uptime_secs`)。**两路数据源,pid 侧优先:**
/// 1. `bg_win32::process::start_time(pid)` —— GetProcessTimes(hanxi
///    `internal/platform/windows/process.go:68-77` 同款口径)。它是**这个 pid** 的时刻,
///    与回包里的 `pid` 天然一致;外部实例(机主自己开的,Guard 没有记录)也只能走这条。
/// 2. `launched_at` —— [`bg_process::Guard::launched_at`] 自记的 spawn 时刻,**只在**
///    pid 侧取不到时兜底(受保护进程开不到查询句柄、pid 缺省但自有实例仍有记录)。
///    把它排在前面会串号:自有实例刚退出、探针改报外部实例 pid 的那一拍,
///    `pid` 与 Guard 自记时刻属于两个不同进程,算出来的是别人的运行时长。
///
/// 必须为 null 的情形(不许编):两路都没有、`start_time` 报错(不存在/无权限/已退/API
/// 失败)、算出的时刻在未来(系统时钟回拨,`SystemTime::elapsed()` 返回 Err)。
/// **hanxi 未实现,百工新增**:§2.1 `uptime_secs` 是百工新增字段,hanxi 面板没有运行
/// 时长(hanxi 只在杀进程指纹校验里读启动时刻,`cmd/hanxi/main.go:145-152`)。
pub fn uptime_secs(pid: Option<u64>, launched_at: Option<std::time::SystemTime>) -> Value {
    let from_pid = match pid.and_then(|p| u32::try_from(p).ok()) {
        Some(p) => match bg_win32::process::start_time(p) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::debug!(pid = p, %e, "启动时刻取不到:回落 Guard 自记时刻");
                None
            }
        },
        // 没有 pid(未运行/未探到)就没有可问的对象;>u32 的异形数不是 Windows pid,不截断
        None => None,
    };
    let Some(started) = from_pid.or(launched_at) else {
        return Value::Null;
    };
    match started.elapsed() {
        Ok(d) => json!(d.as_secs()),
        // 未来时刻 = 时钟异常,不报负数、不报 0
        Err(_) => Value::Null,
    }
}

/// 仓库地址的唯一判据(下发键 `capabilities.repo_url` + 「打开仓库」动作的目标)。
///
/// 1. [`Spec::repo_url`] 非空 → 用它(airsnip/openidea/frpc 三家的出处见各自 spec.rs 注,
///    如 airsnip `version/remote.go:24-25,36 RepoURL()`);
/// 2. 缺省时从 [`Source::Github`] 的 owner/name 直拼 —— 与
///    [`bg_artifact::releaseinfo::release_url`] 同源的地址,不是猜;
/// 3. 其余源(`Site`/`None`/`Channels`)没有仓库可言 → None(**不许编**一个)。
pub fn repo_url_of(spec: &Spec) -> Option<String> {
    let explicit = spec.repo_url.trim();
    if !explicit.is_empty() {
        return Some(explicit.to_string());
    }
    match &spec.source {
        Source::Github { owner, name } => Some(format!("https://github.com/{owner}/{name}")),
        _ => None,
    }
}

/// 「存储字段带」原位承载的动作:**这张表就是字段带入口的唯一清单**。
///
/// 形状 = `(spec 动作 id, 下发给 UI 的槽位名)`。槽位名进
/// `capabilities.actions[].slot`,pump 据此把能力位翻成 HostedState 的四个布尔位,
/// UI 只读布尔位决定那一组/那颗原位钮画不画 —— 界面里**没有任何动作 id 名单**
/// (2026-12-04 撤掉的 `hosted-console.slint::BandActions.claimed()` 就是那份名单,
/// 它同时混了"摆位"与"引擎未接线"两根轴,且只作用于工具条,挡不住版本行内的钮)。
///
/// 判据链:动作能不能出现 = [`bg_artifact::spec::ToolAction::served`](能力位,单源);
/// 出现在哪 = 本表 ∪ [`bg_artifact::spec::ActionScope`](行级/全局)。两条轴各有一处,不交叉。
///
/// 槽位名**只有这里有字面量**(见下面 `SLOT_*` 常量):泵与 UI 都只引用常量,不再抄第二份
/// 字符串(2026-12-04 收口 —— 泵原先自带六个 `SLOT_*` 字面量,字面量漂一个字就是
/// "那颗钮静默消失",比"位置不对"更难发现)。
pub const SLOT_TOOLBAR: &str = "toolbar";
pub const SLOT_ROW: &str = "row";
pub const SLOT_BAND_INSTALL: &str = "band_install";
pub const SLOT_BAND_DATA: &str = "band_data";
pub const SLOT_BAND_SHORTCUT: &str = "band_shortcut";
pub const SLOT_BAND_REPO: &str = "band_repo";

pub const BAND_SLOTS: &[(&str, &str)] = &[
    ("open_dir", SLOT_BAND_INSTALL),
    ("open_config_dir", SLOT_BAND_DATA),
    ("create_shortcut", SLOT_BAND_SHORTCUT),
    ("open_repo", SLOT_BAND_REPO),
];

/// 该形态的**装卸链是否已接线**(2026-12-04,D39 只读半步)。
///
/// 为什么需要这一位而不是让 UI 按形态自己猜:包渠道(MSIX)的安装/卸载链还没接
/// (TASKS-NANAZIP §8 的 1/2 项),此时摆出「安装」钮,点了只能拿一句拒语 ——
/// 与既有纪律「明知未接线还标成可用就是谎报」同一条(`ActionSupport::Unwired`)。
/// 接线完成后把本函数改成"按通道的实际实现档判定"即可,UI 与泵零改动。
pub fn install_chain_wired(spec: &Spec) -> bool {
    // 2026-12-06 改口:D35/D36 的包渠道装卸链已落装配根(`pkgchan::install_from_bundle`/
    // `uninstall`/`remove_cache` + `bootstrap::hosted_action_package`,离线闸
    // `bg-app/tests/msix_orchestration.rs` 27 条)。这条判据原先硬编码成"包渠道 = 没接",
    // 那是 D39 只读半步时期的实况;**继续返回 false 就变成反向谎报**(把能用的说成不能用)。
    // 判据的正确形状 = 实现面在场,而实现面是编译期在场的(装配根直接调 pkgchan),
    // 所以这里对两种形态都放行。函数保留的理由:它是 UI/泵读这一事实的**唯一入口**
    // (`bootstrap.rs` 下发键 `install_wired`),将来某家真要按模块收口,改这一处。
    let _ = spec;
    true
}

/// 单条动作的能力位读数(**比较只写在这一处**):`Wired` = 有真 handler。
fn is_wired(a: &bg_artifact::spec::ToolAction) -> bool {
    a.served == bg_artifact::spec::ActionSupport::Wired
}

/// 这条动作今天能不能服务(判据单源 = [`bg_artifact::spec::ToolAction::served`] 经 [`is_wired`])。
/// 未在动作表里声明过的动词一律 `false`:没答应过的东西没有"能服务"这一说。
/// 消费点:能力区下发过滤(`capabilities`)与执行面拒绝(`bootstrap::hosted_action`)。
pub fn serviceable(spec: &Spec, method: &str) -> bool {
    spec.actions.iter().any(|a| a.id == method && is_wired(a))
}

/// 动作的渲染槽位(下发键 `capabilities.actions[].slot`)。
/// 取值:`"band_install"`/`"band_data"`/`"band_shortcut"`/`"band_repo"`(字段带原位,
/// 见 [`BAND_SLOTS`])、`"row"`(版本行内,`ActionScope::Version`)、
/// [`SLOT_TERMINATE`](外部实例强杀那颗钮,出场条件见它自己的注释)、`"toolbar"`(工具条)。
/// 先查字段带表再查作用面:字段带的四颗钮都是"作用于模块"的,但它们的**位置**由表定,
/// 不该同时出现在工具条上(重复入口 = 两套摆位)。
pub fn action_slot(a: &bg_artifact::spec::ToolAction) -> &'static str {
    if let Some((_, slot)) = BAND_SLOTS.iter().find(|(id, _)| *id == a.id.as_str()) {
        return slot;
    }
    // 强杀那颗钮不进通用工具条列表:它的出场条件是「外部实例在场 + 拿到了 pid」,
    // 由泵算完这两个事实才决定(判据见 [`SLOT_TERMINATE`] 的注释与 `pump::apply_overview`)。
    if a.id == TERMINATE_ACTION {
        return SLOT_TERMINATE;
    }
    match a.scope {
        bg_artifact::spec::ActionScope::Version => SLOT_ROW,
        bg_artifact::spec::ActionScope::Module => SLOT_TOOLBAR,
    }
}

/// `repo_url` 的**显示分段**:`(前段, 尾段)`。不是第二个真相源 —— 两者都只从
/// [`repo_url_of`] 那一个值切出来,复制与打开用的仍是完整的 `repo_url` 键。
///
/// 为什么要切:Slint 1.19 的字符串没有 `substring`/`indexOf`
/// (同结论见 `ui/ui_lib/slint/components/version-table.slint:120` 的注释),UI 侧做不了
/// 「保留头 `https://host/` 与尾 `owner/repo`、中间省略」的排法;而 `overflow: elide`
/// 只会尾部省略,窄窗恰好把最有信息量的 `owner/repo` 吃掉(2026-12-04 真窗出图判据)。
/// 切成两段后,布局里让**前段可缩到零**、**尾段钉住**,自然就是中段省略。
///
/// 尾段取**最后两个非空路径段**(owner/repo 这一层);不足两段 = 没有可省的中段,
/// 整串进尾段(裸主机 `https://example.com` 就是这么处理的);末尾的 `/` 不参与分段。
pub fn repo_display(url: &str) -> (String, String) {
    let body = url.trim_end_matches('/');
    let segs: Vec<&str> = body.split('/').collect();
    let filled: Vec<usize> = segs
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(i, _)| i)
        .collect();
    if filled.len() < 2 {
        return (String::new(), body.to_string());
    }
    // 分段点 = 倒数第二个非空段的起点(它之前的每个段各带一个 '/')
    let tail_start = filled[filled.len() - 2];
    let head_end: usize = segs[..tail_start].iter().map(|s| s.len() + 1).sum();
    (body[..head_end].to_string(), body[head_end..].to_string())
}

/// Spec 能力面(§2.1 顶层 `config_dir/repo_url/has_main_window/has_stdout_log/actions`)。
///
/// T-C(§3)在 bg-artifact::spec 上增字段(T-C 已确认五字段原名 +
/// `#[serde(default)]`),布尔位仍走 serde 缝:按契约字段名从序列化结果取值——
/// 未落地/形状不符出 null(能力区按 §2.2"空/false 不渲染")。
/// `repo_url` 本轮起改走 [`repo_url_of`](同一个值还要给「打开仓库」动作用,
/// 两处一份判据,不许各拼各的);`repo_host`/`repo_slug` 是**同一个值的显示分段**
/// (判据见 [`repo_display`]),不给执行路径用。
///
/// `actions[]` 本轮起**改读类型化 `spec.actions`**(ToolAction 字段已在
/// bg-artifact/src/spec.rs 定稿,不再经 serde 缝),每行新增三键:
/// - `proof_class`:送达判据档(serde 变体名,如 `"SyncReceipt"`);
/// - `phrase`:[`bg_artifact::spec::ProofClass::phrase`] 通用回执话术——
///   「判据未回读之前,百工没有资格宣布成功」(spec.rs:687-693 头注,五条都不含"成功");
/// - `title_for`:`[状态, 话术]` 有序对数组,分态话术(hanxi 适配器 `titleFor(state)`
///   闭包的数据化,airsnip.ts:29,49-66 实证)。**D25 起执行面也是它的读者**:
///   消息窗命令钮的回执按实例状态取这里的句子(`bootstrap::COMMAND_STATES` 列出执行面
///   会产出的档,缺档时装配根只回"spec 未声明该档话术"而不借用「已投递」——
///   见 `bootstrap::command_state_line`),话术因此一份声明两处用,不会两处各写一套。
///
/// **能力位闸门(2026-12-04)**:`actions[]` 只下发 [`serviceable`] 为真的动作。
/// 未接线(如 airsnip/flclash 的 `import_local`)的 id 从不进模型 —— 工具条与版本行
/// 共用这一份过滤,不再有"某一处漏挡"的形态;执行侧同一判据见
/// `bootstrap::hosted_action`。
///
/// UI 现有消费面(ActionItem)只读 id/label,新键对 pump 的旧解析零破坏;
/// 回执话术的消费点在 `crate::pump`(module: 回执分支按 phrase 落屏)。
pub fn capabilities(spec: &Spec, data_root: &std::path::Path) -> Value {
    let sv = serde_json::to_value(spec).unwrap_or_else(|e| {
        tracing::warn!(%e, "spec 序列化失败:能力区按 null 下发");
        Value::Null
    });
    let flag = |key: &str| -> Value {
        match sv.get(key).and_then(|v| v.as_bool()) {
            Some(b) => json!(b),
            None => Value::Null,
        }
    };
    let url = repo_url_of(spec);
    let repo_url = match &url {
        Some(u) => json!(u),
        None => Value::Null,
    };
    // 显示分段与 repo_url 同生同灭:没有地址就没有分段(null),UI 整组不渲染
    let (repo_host, repo_slug) = match &url {
        Some(u) => {
            let (host, slug) = repo_display(u);
            (json!(host), json!(slug))
        }
        None => (Value::Null, Value::Null),
    };
    let actions: Vec<Value> = spec
        .actions
        .iter()
        .filter(|a| is_wired(a))
        .map(|a| {
            json!({
                "id": a.id,
                "label": a.label,
                // **作用面**(判据单源 = `ToolAction::scope`,2026-12-04):`"version"` = 行级动作,
                // 必须带 `args["version"]`;`"module"` = 全局动作,不带版本。UI 与装配根都只读
                // 这一个键,不许再各自挂动作 id 名单(见 bg_artifact::spec::ActionScope 头注)。
                "scope": a.scope.key(),
                // **摆位**(判据单源 = [`action_slot`],2026-12-04):工具条 / 版本行 / 字段带原位。
                // pump 把它翻成 HostedState 的模型分流 + 四个能力布尔位,UI 零 id 名单。
                "slot": action_slot(a),
                // 判据档三键(出处见函数头注;宁缺勿假 = proof_class 序列化的
                // 兜底档取 Unprovable,它正是"如实承认无法确认"的安全默认)
                "proof_class": serde_json::to_value(a.proof_class)
                    .unwrap_or_else(|_| json!("Unprovable")),
                "phrase": a.proof_class.phrase(),
                "title_for": a
                    .title_for
                    .iter()
                    .map(|(state, text)| json!([state, text]))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "config_dir": expand_config_dir(sv.get("config_dir").and_then(|v| v.as_str()), data_root),
        "repo_url": repo_url,
        // 仓库地址的显示分段(同一值的纯渲染预处理,判据与理由见 [`repo_display`];
        // 复制/打开走 `repo_url`,泵不拼接)
        "repo_host": repo_host,
        "repo_slug": repo_slug,
        "has_main_window": flag("has_main_window"),
        "has_stdout_log": flag("has_stdout_log"),
        // **共享数据目录的附注**(TASKS-STORAGE §3.6:机主点名必须有这句话)。
        // 判据单源 = [`Spec::data_dir_shared_with_upstream`];话术见 [`SHARED_DATA_NOTE`]。
        // 刻意同时下发"布尔位"与"成品句子":布尔位给 UI 做条件实例化(档案 #25 的
        // `if cond:` 折叠纪律),句子给最终显示 —— 不让 UI 自造第二套口径。
        "data_dir_shared": flag("data_dir_shared_with_upstream"),
        "data_dir_note": if spec.data_dir_shared_with_upstream {
            json!(SHARED_DATA_NOTE)
        } else {
            Value::Null
        },
        "actions": actions,
    })
}

/// 「这是与上游共享的目录」这句话的唯一副本(下发键 `capabilities.data_dir_note`)。
///
/// **hanxi 未实现成串,百工新增**:事实依据在 hanxi 侧是散的 ——
/// airsnip `internal/modules/airsnip/instance/config.go:24-27` 原文「配置文件是上游的
/// **全局单文件**,改写同样作用于用户自己独立安装/外部启动的 AirSnip(它们读同一份
/// config.toml)——这不是 Hanxi 越界,是上游把配置做成了全局态」;
/// openidea `instance/config.go:23`「shared 数据模式(机主拍板)…共用 %APPDATA%\ai.l0ng.openidea」;
/// flclash `service.go:300-303` 卸载只删版本目录、明确不清 %APPDATA%。
/// 三家都真,但没有任何一处把这件事**说给用户**——百工把它做成一句固定附注,
/// 因为"卸载不会清除你的数据"是用户决定敢不敢点卸载的唯一依据(台账点名的
/// "缓存态冒充安装态"反例的另一面:共享态被说成托管独占)。
pub const SHARED_DATA_NOTE: &str = "这是与上游共享的目录，卸载不会清除你的数据";

/// [`storage`] 的装配入参:全是"装配根已经取到的事实",本模块不做任何 IO。
///
/// 任一 Option 为 None → 对应键组整组 null(不许下发半组数,理由见 [`storage`] 头注)。
pub struct StorageObs<'a> {
    /// `Tree::current_exe_dir()` 的展开绝对路径;None = 没装/判不了
    pub install_dir: Option<&'a std::path::Path>,
    /// 安装目录度量(装配根带缓存地扫,见 bg-app::sizes)
    pub install: Option<&'a bg_kernel::dirstats::DirStat>,
    /// 数据目录度量(量的就是 `config_dir` 那个目录)
    pub data: Option<&'a bg_kernel::dirstats::DirStat>,
    /// `(状态键, 失败原因, 账本指向)`,由 `crate::shortcut::State::view` 产出;
    /// **`None` = 本模块没有"桌面快捷方式"这一说**(能力位里没有 `create_shortcut`,
    /// 见 `crate::host_view::BAND_SLOTS`),与 `absent`(有这一位、只是没建过)是两回事:
    /// 前者三个键一起 null,后者发 `"absent"`。把"不适用"报成"未创建"就是谎报。
    pub shortcut: Option<(&'static str, Option<&'a str>, Option<&'a str>)>,
}

/// 由 [`StorageObs`] 产出下发键(§2 B 的字段清单:install_dir / install_bytes /
/// install_files / install_partial / data_bytes / data_files / data_partial /
/// shortcut_state + 三个辅助键)。
///
/// **仍然是纯映射**:磁盘扫描与桌面探测都在装配根 `bootstrap::hosted_overview` 里做完,
/// 这里只决定"发不发、发哪个键、叫什么名"(§0 纪律:格式化只调 releaseinfo)。
///
/// # 命名与既有键的关系
/// - 数据目录**不新发 `data_dir` 键**:路径已有单源 `config_dir`(经 [`expand_config_dir`]
///   展开、pump 已在消费),再加一个同值键就是两个真相源;体积三位用 `data_*` 前缀,
///   是因为任务书按"数据目录多大"点名,而它量的就是 `config_dir` 那个目录。
/// - `install_dir` 是**新增**路径键:它不是配置目录,是 `Tree::current_exe_dir()` 的落位根
///   (机主原话「装了也不知道安装在哪里」的那一位),此前从未下发。
/// - 体积格式化走 [`bg_artifact::releaseinfo::human_size`](任务书点名的 `fmt_size` 在本仓的
///   实名,含 hanxi 锁定怪癖:恰好 1MB 显示 `1024 KB`),**不另写一套**。
///
/// # 必须为 null 的情形(不许编)
/// - `install_dir`:未装、或版本树枚举失败 → null(此时 `install_*` 整组 null);
/// - `install_bytes`/`install_files`/`install_partial`/`install_size_text`:扫不出来
///   (blocking 任务失败/根目录读不开)→ null。**扫到空目录**时 bytes=0 是真 0,
///   数字照发、呈现串按 hanxi falsy 口径出「—」(`releaseinfo::human_size`),
///   UI 要区分"空目录"与"不知道"就看 `install_bytes` 是不是 null;
/// - `data_*`:spec 没写 config_dir、记号展不开(APPDATA 缺失)、或该目录不存在 → 整组 null
///   (目录不存在时不报"0 字节",那会把"没有数据"说成"数据是空的");
/// - `*_partial`:对应体积为 null 时同为 null —— 没有数就谈不上"是不是部分统计";
/// - `shortcut_reason`/`shortcut_target`:只在 `failed` / `stale` 两档有值;
/// - `shortcut_*` 整组 null:模块没有 `create_shortcut` 能力位(见 [`StorageObs::shortcut`]),
///   这是"不适用",不是"未创建"。
pub fn storage(obs: &StorageObs) -> Value {
    // 路径位:装在哪必须原样给(含分隔符的字面路径,UI 只做显示与复制,不二次加工)
    let install_dir = match obs.install_dir {
        Some(p) => text_or_null(&p.to_string_lossy()),
        None => Value::Null,
    };
    let size_group = |st: Option<&bg_kernel::dirstats::DirStat>| -> (Value, Value, Value, Value) {
        match st {
            // 拿不到 = 四个键一起 null(下发半组数会让 UI 把"没扫"渲染成"0 字节 0 文件")
            None => (Value::Null, Value::Null, Value::Null, Value::Null),
            Some(s) => (
                json!(s.bytes),
                json!(s.files),
                json!(s.partial),
                text_or_null(&bg_artifact::releaseinfo::human_size(Some(s.bytes))),
            ),
        }
    };
    let (install_bytes, install_files, install_partial, install_size_text) =
        size_group(obs.install);
    let (data_bytes, data_files, data_partial, data_size_text) = size_group(obs.data);
    let (shortcut_state, shortcut_reason, shortcut_target) = match obs.shortcut {
        // 不适用 = 三位一起 null(下发半组就是编数,理由见 [`StorageObs::shortcut`])
        None => (Value::Null, Value::Null, Value::Null),
        Some((state, reason, target)) => (
            json!(state),
            reason.map(|s| json!(s)).unwrap_or(Value::Null),
            target.map(|s| json!(s)).unwrap_or(Value::Null),
        ),
    };
    json!({
        "install_dir": install_dir,
        "install_bytes": install_bytes,
        "install_files": install_files,
        "install_partial": install_partial,
        "install_size_text": install_size_text,
        "data_bytes": data_bytes,
        "data_files": data_files,
        "data_partial": data_partial,
        "data_size_text": data_size_text,
        // `failed(reason)` 拆成 state + reason 两键:状态位必须是 UI 能 switch 的稳定枚举,
        // 把动态原因拼进字符串会让 UI 只剩前缀匹配一条路(档案 #25 的条件实例化同理)。
        "shortcut_state": shortcut_state,
        "shortcut_reason": shortcut_reason,
        "shortcut_target": shortcut_target,
    })
}

/// config_dir 记号展开(T-C↔T-B 契约:spec 存记号,**装配根负责展开**)。
/// `%APPDATA%` → 环境变量的漫游配置根(airsnip/openidea 型,工具自己的配置目录);
/// `%DATA_ROOT%` → 百工数据根(bg-kernel::dataroot 解析,T-C 注 frpc 出处
/// `hanxi/internal/modules/frpc/service.go:53` + `settings/paths.go:264`);
/// `%USERPROFILE%` / `%LOCALAPPDATA%` —— **2026-12-06 补的两枚**:上游把数据放在这两个根的工具
/// (ccswitch `~/.cc-switch`、termora `~/.termora`、mangodisk `%LOCALAPPDATA%\app.mangodisk.desktop`)
/// 原先在这里**展不开**,后果不是报错而是**那颗钮整件缺席**(`config_dir` 整键 null ⇒ UI"空不渲染"),
/// 也就是"上游有这条服务面、百工有 spec、屏上没入口"的三不像。补记号是**最小改法**:
/// 不加记号而让模块自己拼绝对路径 = 拿半截环境变量撞 explorer,那条纪律不许破。
/// 任一记号展不开(如 APPDATA 未设)、展开后仍残留 `%…%`、或原文为空 →
/// 整键 null:「打开配置目录」钮按 §2.2"空不渲染"隐藏,
/// **不得拿半截路径撞 explorer**(T-C 引 `hanxi airsnip/instance/config.go:39-41` 同纪律;
/// 本仓 `OpenDataDir` 也只传存在的目录,见 bootstrap.rs Command::OpenDataDir 注释)。
pub(crate) fn expand_config_dir(raw: Option<&str>, data_root: &std::path::Path) -> Value {
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Value::Null;
    };
    let appdata = std::env::var("APPDATA").ok();
    let userprofile = std::env::var("USERPROFILE").ok();
    let localappdata = std::env::var("LOCALAPPDATA").ok();
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        match rest[i + 1..].find('%') {
            Some(j) => {
                let token = &rest[i + 1..i + 1 + j];
                let filled = match token {
                    "APPDATA" => appdata.as_deref(),
                    "DATA_ROOT" => Some(data_root.to_str().unwrap_or_default()),
                    "USERPROFILE" => userprofile.as_deref(),
                    "LOCALAPPDATA" => localappdata.as_deref(),
                    _ => None,
                }
                .filter(|v| !v.is_empty());
                match filled {
                    Some(v) => out.push_str(v),
                    // 未知记号/环境缺失:宁可不渲染,不半截下发
                    None => return Value::Null,
                }
                rest = &rest[i + 1 + j + 1..];
            }
            None => return Value::Null,
        }
    }
    out.push_str(rest);
    json!(out)
}

// ─────────────────── 外部实例强杀:确认框载荷 + 回执话术单源 ───────────────────
//
// 任务书 `docs/refactor/TASKS-TERMINATE.md` §2/§3。这一节是**纯映射**(与文件头口径一致):
// 引擎层(`bg-win32::terminate` + 编排 `bg-process::terminate`)给事实,这里只决定
// "说哪句话、发哪个键",不碰进程、不判权限。
//
// 三条硬口径(逐条来自引擎头注 `bg_win32::terminate::terminate_target` 的返回口径):
// - `Err(..)` = **根本没动手** → 五档错误各说各的话,不许合并成"失败";
// - `Ok(report)` = 已动手或确认无需动手 → 成败看 `stage` + `ended/forced/skipped/survivors/failures`;
// - 「部分子孙杀不掉」不升格成 Err,所以**回执必须把 survivors 念出来**,不能只报"成功"。

/// 「结束外部实例」这颗钮的动作 id(**单源在此**):spec 声明面、装配根路由、泵的能力位
/// 回落都读这一个常量,不在 UI 里出现 id 字面量(档案 #27:判据引用用符号名)。
pub const TERMINATE_ACTION: &str = "terminate_external";
/// 该动作的渲染槽位(下发键 `capabilities.actions[].slot` 的取值之一)。
/// 刻意**不**落在 `toolbar`:工具条那颗钮的条件是"外部实例在场",由泵把 pid/状态一起
/// 算完才决定(见 `pump::apply_overview` 的 `terminate` 位),混进通用动作列表就丢掉了
/// 这个条件,变成一颗"没外部实例也能点"的假钮(档案 #32)。
pub const SLOT_TERMINATE: &str = "terminate";
/// 审计的 `actor` 位(引擎不猜,见 `bg_win32::terminate::AuditRecord::actor` 的注释):
/// 谁按的钮 —— 托管页控制台,固定串,历史日志按它筛。
pub const TERMINATE_ACTOR: &str = "ui:hosted-console";

/// uptime 文案。**hanxi 未实现,百工新增**(§2.1 `uptime_secs` 为百工新增字段,
/// 无既有词形可抄):分钟/小时粗粒度。数据源见 [`uptime_secs`]
/// (GetProcessTimes 或 Guard 自记时刻);拿不到即空串,调用侧按"空不渲染"隐藏本行。
/// (2026-12-04 自 `pump.rs` 搬入:强杀确认框也要同一份"它跑了多久",两处一份词形。)
pub fn human_uptime(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} 秒")
    } else if secs < 3600 {
        format!("{} 分", secs / 60)
    } else {
        format!("{} 小时 {} 分", secs / 3600, (secs % 3600) / 60)
    }
}

/// 启动时刻的人话形制:`2026-12-04 09:12`,取不到 → 空串(空 = UI 那一行整行缺席)。
///
/// **口径是 UTC**(尾缀 ` UTC` 明写):本机没有可用的时区换算通道 ——
/// `bg-artifact::tree::now_rfc3339` 同样按 UTC 落账,而换算要 Win32 的
/// `GetLocalTime`/`GetDynamicTimeZoneInformation`,那在禁改的 `bg-win32` 里。
/// 宁可标着 UTC 说真话,也不发一个不带时区的裸钟面假装是本地时间。
/// 绝对时刻 + [`human_uptime`] 的相对时长**同时给出**:同名多实例时只有钟面分得开,
/// 而"跑了多久"才是机主判断"是不是我早上开的那个"的直觉量。
fn started_at_text(t: Option<std::time::SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let Ok(d) = t.duration_since(std::time::SystemTime::UNIX_EPOCH) else {
        // 早于 1970 = 时钟异常,不编一个日期
        return String::new();
    };
    let secs = d.as_secs() as i64;
    let (y, mo, da) = civil_from_days(secs / 86400);
    let sod = secs.rem_euclid(86400);
    format!(
        "{y:04}-{mo:02}-{da:02} {:02}:{:02} UTC",
        sod / 3600,
        sod % 3600 / 60
    )
}

/// Howard Hinnant `civil_from_days`(z 天数 → 年月日)。与
/// `bg-artifact::tree::now_rfc3339` 同一算法(那份是私有的,这里引不到;抄录在此并注明出处,
/// 不另发明第三份日期数学)。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 探测回执 → 确认框渲染载荷(**键名逐字照 `TargetInfo` 的字段**,泵只搬运不加工)。
///
/// 为什么要装配根先渲染一遍:`TargetInfo` 里是 `SystemTime`/`Option<String>`/`Vec<u32>`,
/// 而 Slint 1.19 的字符串没有 `substring`/格式化能力(同 `repo_display` 的既有结论),
/// 数值与时刻的加工只能在这一层做完。缺档一律空串 / 0 / 空表,**不填猜测值**。
pub fn terminate_probe(info: &TargetInfo) -> Value {
    let started = started_at_text(info.started_at);
    let running_for = info
        .started_at
        .and_then(|t| t.elapsed().ok())
        .map(|d| human_uptime(d.as_secs()))
        .unwrap_or_default();
    json!({
        "stage": "probe",
        "pid": info.pid.to_string(),
        "name": info.name,
        "image_path": info.image_path.clone().unwrap_or_default(),
        "started_at": started,
        "running_for": running_for,
        "parent_pid": info.parent_pid.map(|p| p.to_string()).unwrap_or_default(),
        // 同名**其它**实例(引擎已排除自身并逐个复核存活):计数与清单都给,
        // 计数进框上的那句话,清单给"场上还有谁"那一行
        "siblings": info.siblings_with_same_name.len(),
        "sibling_pids": join_pids(&info.siblings_with_same_name),
        "descendants": info
            .descendants
            .iter()
            .map(|d| json!({ "pid": d.pid.to_string(), "name": d.name, "depth": d.depth }))
            .collect::<Vec<_>>(),
        // 顶层窗数 = 优雅通道有没有处可投(0 = 投了也没用,引擎会落回强杀档)
        "top_windows": info.top_windows,
        "presence": presence_key(info.presence),
        // 确认框上屏的那句话(原始键给机器/审计,人话键给 UI —— 泵不自己翻译)
        "presence_text": terminate_presence_text(presence_key(info.presence)),
        "denied": info
            .denied
            .as_ref()
            .map(|d| d.to_string())
            .unwrap_or_default(),
        "identity_notes": info.identity_notes.join("；"),
        // 引擎自己的判据(`TargetInfo::killable`),泵不再重算一遍(档案 #2)
        "killable": info.killable(),
        "grace_text": grace_text(bg_win32::terminate::DEFAULT_GRACE_MS),
    })
}

fn join_pids(pids: &[u32]) -> String {
    pids.iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join("、")
}

/// `Presence` → 线上键(小写下划线,与 §2.1 那些状态词同一词形;UI 直显靠 [`terminate_presence_text`])。
fn presence_key(p: bg_win32::terminate::Presence) -> &'static str {
    use bg_win32::terminate::Presence;
    match p {
        Presence::Alive => "alive",
        Presence::Gone => "gone",
        Presence::Denied => "denied",
        Presence::ClockSkew => "clock_skew",
    }
}

/// 在场档的人话(确认框那一行);未知键直显原串,不假装认识(同 `status_text` 的兜底纪律)。
pub fn terminate_presence_text(key: &str) -> String {
    match key {
        "alive" => "在场".to_string(),
        "gone" => "已经退出".to_string(),
        "denied" => "在场但读不到(权限不足)".to_string(),
        "clock_skew" => "在场,但启动时刻算不出来".to_string(),
        other => other.to_string(),
    }
}

/// 宽限档的话术(`grace_ms` → 「约 2 秒」)。数值来自引擎常量,不在 UI 里写死。
fn grace_text(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} 毫秒")
    } else {
        let s = ms as f64 / 1000.0;
        let t = if s.fract() == 0.0 {
            format!("{}", s as u64)
        } else {
            format!("{s:.1}")
        };
        format!("约 {t} 秒")
    }
}

/// 探测之后泵该走哪一步(**分流判据单源在此**,泵与测试共用,不分叉)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminateGate {
    /// 命中永久拒杀名单:**不出确认框**,红字回执说清为什么拒(任务书 §2 最后一行)
    Refused(String),
    /// 没法杀 / 不必杀(已退出、读不到身份、无权限):同样不出框,话说清下一步
    NothingToDo(String),
    /// 这个模块已勾过「以后不再问」:直接执行,回执仍要完整(§2 第三行)
    Direct,
    /// 默认档:弹确认框,指名道姓
    Ask,
}

/// 分流:`probe` 回执载荷 + 该模块是否已勾「不再问」。
///
/// 判据顺序照引擎 `TargetInfo::killable()`(名单 → 身份 → 在场)与 §2 表格,
/// **拒杀名单先于一切**:命中就不给"强行继续"的机会。
pub fn terminate_gate(payload: &Value, no_ask: bool) -> TerminateGate {
    let pid = payload["pid"].as_str().unwrap_or_default();
    let name = payload["name"].as_str().unwrap_or_default();
    let denied = payload["denied"].as_str().unwrap_or_default();
    if !denied.is_empty() {
        return TerminateGate::Refused(format!("百工拒绝结束 pid {pid}（{name}）：{denied}"));
    }
    if payload["killable"].as_bool() != Some(true) {
        let reason = match payload["presence"].as_str().unwrap_or_default() {
            // 收行口径:它已经退了,这**不是**一次失败的强杀
            "gone" => {
                format!("pid {pid}（{name}）已经不在了，百工什么都没做。按「刷新」把状态读新即可。")
            }
            // 无权限:本层没有提权通道,只能这么说(错误档 `AccessDenied` 同话术方向)
            "denied" => format!(
                "读不到 pid {pid} 的身份（权限不足），看不清它是谁，所以不杀。\
                 要结束它请以管理员权限重新运行百工。"
            ),
            _ => format!(
                "pid {pid}（{name}）的身份不够确认（路径读不出来），看不清它是谁，所以不杀。\
                 按「刷新」再试一次。"
            ),
        };
        return TerminateGate::NothingToDo(reason);
    }
    if no_ask {
        TerminateGate::Direct
    } else {
        TerminateGate::Ask
    }
}

/// 五档错误的各自话术(**不许合并**;错误码原值随文案一起上屏,可诊断)。
/// 出处:任务书 §3「失败回执要带错误码原值(可诊断),但外层是人话」。
pub fn terminate_error_text(err: &bg_win32::terminate::TerminateError) -> String {
    use bg_win32::terminate::TerminateError as E;
    match err {
        // 收行:别说"杀失败"
        E::NotFound { .. } => format!("它本来就已经退了，没有要结束的东西了。原话：{err}"),
        // 本层没有提权通道(提权在 bg-win32::elevate,不在本轮接线范围),只能问
        E::AccessDenied { .. } => format!(
            "权限不足，百工这一层没法结束它——需要以管理员权限重新运行百工。原话：{err}"
        ),
        // 拒杀名单:拒因原文照抄(任务书「显示拒因原文，不许强行继续」)
        E::Protected { .. } => format!("百工拒绝结束它：{err}"),
        E::IdentityUnavailable { .. } => format!("看不清它是谁，所以不杀。{err}"),
        // PID 复用:确认框期间那个人已经换人坐着了
        E::IdentityMismatch { .. } => format!(
            "它已经不是确认时看到的那个进程了（疑似 PID 复用），已中止。请先按「刷新」重新扫描后再试。原话：{err}"
        ),
        E::Win32 { .. } => format!("系统调用失败（已带错误码）：{err}"),
        E::Unsupported => "这台机器上没有这套进程身份数据源（仅 Windows 支持）。".to_string(),
    }
}

/// `Ok(report)` 的完整回执(任务书 §2 第三行:哪些 pid、路径、**是否走了强杀分支**)。
/// 返回 `(话术, NoteBar 色档)`;色档口径同 `feedback.slint::NoteBar`:
/// 0 中性 1 危险 2 进行中 3 成功。
///
/// **不许把 Ok 一律当成功**:`AlreadyGone` 要说"它本来就已经退了"(中性档),
/// `survivors`/`failures` 非空要说"没杀干净"(危险档),即便引擎回的是 Ok。
///
/// **两档窗数不是一回事**(真机 2026-12-04 的 airsnip 回执:`top_windows: 0`、
/// `posted_windows: 3`、`stage: ExitedGracefully`、`waited_ms: 7`):
/// - `info.top_windows` 取 [`bg_win32::window::windows_for_pid`] = **可见 + 标题非空**的过滤档
///   (与唤窗同一判据,`crates/bg-win32/src/window.rs:751-758`),给"有没有窗可唤"用;
/// - `report.posted_windows` 取 `graceful_close_by_pid` → `pid_windows(pid, false)` =
///   **不过滤可见性/标题**(`window.rs:772-778`,判据出处 hanxi flclash
///   `instance/close_windows.go:23-30`:消息窗、隐藏辅助窗也要收到退出信号)。
///
/// 所以隐藏消息窗型的程序(airsnip 的 `airsnip.hidden`)可以"探测到 0 个"却投中 3 个。
/// **`top_windows` 只能用于展示,不参与"要不要等宽限"的决定**(见 [`grace_skipped`])。
pub fn terminate_receipt(
    info: &TargetInfo,
    report: &bg_win32::terminate::TerminateReport,
) -> (String, i32) {
    use bg_win32::terminate::TerminateStage as S;
    let target = format!("pid {}（{}）", report.pid, info.name);
    let path = info
        .image_path
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|p| format!("，路径 {p}"))
        .unwrap_or_default();
    let waited = report.waited_ms.to_string();
    let head = match report.stage {
        S::AlreadyGone => (
            format!("{target}{path} 在你点确认之前就已经退了，百工没有动它。"),
            0,
        ),
        S::ExitedGracefully => (
            format!(
                "已请 {target}{path} 自行退出，它在{}内自己退了 —— 没有强杀（未调用 TerminateProcess）。",
                match report.mode.grace_ms() {
                    Some(ms) => format!(" {} 宽限", grace_text(ms)),
                    None => " 宽限期".to_string(),
                }
            ),
            3,
        ),
        S::ForcedImmediate => (
            format!(
                "已按你的要求**立即强杀** {target}{path}：跳过宽限、没投优雅退出信号，直接 TerminateProcess。它没机会保存任何未存盘的东西。"
            ),
            3,
        ),
        S::ForcedNoWindow => (
            format!(
                "{target}{path} 的优雅退出信号一个都没投出去（投中 {} 个窗口，探测到顶层窗 {} 个）→ 已强杀结束（没消耗宽限）。它可能确实没有自有窗口，也可能是百工与它完整性不同、投递被系统拦下——两档窗数的过滤口径不同，见函数头注。",
                report.posted_windows, info.top_windows
            ),
            3,
        ),
        S::ForcedAfterGrace => (
            format!(
                "{target}{path} 收到优雅退出信号后没退（等了 {waited} 毫秒）→ 已强杀结束。"
            ),
            3,
        ),
    };
    let mut lines: Vec<String> = vec![head.0];
    let mut tone = head.1;

    // 整树才会出现多 pid;单目标档 ended 就是那一个,不复读一遍目标本身
    if report.ended.len() > 1 {
        lines.push(format!("实际结束的 pid：{}", join_pids(&report.ended)));
    }
    if !report.forced.is_empty() {
        lines.push(format!(
            "其中被 TerminateProcess 带走的：{}",
            join_pids(&report.forced)
        ));
    }
    if !report.skipped.is_empty() {
        let detail = report
            .skipped
            .iter()
            .map(|(pid, why)| format!("pid {pid} — {why}"))
            .collect::<Vec<_>>()
            .join("；");
        lines.push(format!(
            "命中永久拒杀名单、没有动的 {} 个：{detail}",
            report.skipped.len()
        ));
    }
    if !report.survivors.is_empty() {
        let detail = report
            .survivors
            .iter()
            .map(|r| format!("pid {}（{}）— {}", r.pid, r.name, r.why))
            .collect::<Vec<_>>()
            .join("；");
        lines.push(format!(
            "仍在场的 {} 个：{detail}。默认只结束你点名的那一个，子孙只报告、不动手。",
            report.survivors.len()
        ));
        // 有剩 = 这件事没做完,不许留在绿色档里
        tone = 1;
    }
    if !report.failures.is_empty() {
        let detail = report
            .failures
            .iter()
            .map(|(pid, why)| format!("pid {pid} — {why}"))
            .collect::<Vec<_>>()
            .join("；");
        lines.push(format!("这几个没杀干净：{detail}"));
        tone = 1;
    }
    (lines.join("\n"), tone)
}

/// 这趟**有没有跳过优雅宽限**。判据只取回执里的事实:用户点的档位(`mode`)与内核
/// 实际走到的终态(`stage`),终态里代表"没等宽限"的只有 `ForcedImmediate`(Immediate 档)
/// 与 `ForcedNoWindow`(一个窗都没投出去,`bg-win32::terminate::next_step` 的
/// `posted_windows == 0` 分支,照 hanxi `packages/go/supervisor/engine.go:286-293`)。
///
/// **绝不允许由 `TargetInfo.top_windows` 推导**(真机 2026-12-04:airsnip `top_windows: 0`
/// 而 `posted_windows: 3`、7ms 优雅退出 —— 探测走"可见+标题"过滤、投递不过滤,
/// 两个数不是同一个问题)。拿 0 个顶层窗去决定"不必等宽限",等于把一件 7 毫秒就能
/// 自己退干净的事硬杀成 TerminateProcess,正是本项目"把没做成说成做成"的反面:
/// **把本可优雅的说成必须暴力**。测试
/// `crates/bg-app/src/host_view.rs` 的 `grace_skip_never_keys_on_top_window_count` 钉住它。
pub fn grace_skipped(report: &bg_win32::terminate::TerminateReport) -> bool {
    use bg_win32::terminate::TerminateMode as M;
    use bg_win32::terminate::TerminateStage as S;
    matches!(report.mode, M::Immediate)
        || matches!(report.stage, S::ForcedImmediate | S::ForcedNoWindow)
}

/// 回执末行「策略：…」的括号段:mode 标签之外,**宽限是被谁跳过的**要说得出口。
/// `ForcedNoWindow` 下 mode 标签仍是 `graceful_then_force` —— 只念标签会让用户以为
/// 百工等满了宽限,而实际是投递结果(0 个窗)让它直接落到强杀。
pub fn terminate_policy_note(report: &bg_win32::terminate::TerminateReport) -> String {
    use bg_win32::terminate::TerminateStage as S;
    if !report.stage.forced() {
        return "（未动用强杀）".to_string();
    }
    match report.stage {
        S::ForcedNoWindow => format!(
            "（走了强杀分支：优雅信令一个都没投出去，没等宽限；实际投递 {} 个窗口）",
            report.posted_windows
        ),
        S::ForcedAfterGrace => format!("（走了强杀分支：宽限 {}ms 耗尽）", report.waited_ms),
        _ => "（走了强杀分支）".to_string(),
    }
}

/// 「策略」整行 + 载荷位 `skipped_grace` 的**唯一装配点**:句子与布尔位必须出自同一次判定,
/// 不在装配根另算一遍(那会出现"话术说没杀干净、位上说跳过宽限"的两种账)。
///
/// `info` 在这里**只用于展示性核对**:它的 `top_windows` 是"可见+有标题"那一档的探测数,
/// 与投递档的 `posted_windows` 不是一个量(见 [`terminate_receipt`] 头注的真机形状:
/// `top_windows: 0` / `posted_windows: 3` / 7ms 优雅退出)。
/// **谁拿 `info.top_windows == 0` 去决定跳过宽限,就把隐藏消息窗型的程序(airsnip)硬杀了** ——
/// `grace_skip_never_keys_on_top_window_count` 会在这种写法下红。
pub fn terminate_policy(
    info: &TargetInfo,
    report: &bg_win32::terminate::TerminateReport,
) -> (String, bool) {
    let _ = info; // 窗数不参与本判定;这一位留着是为了让判据的**入参形状**说明它不该被用
    let line = format!(
        "策略：{}{}",
        report.mode.label(),
        terminate_policy_note(report)
    );
    (line, grace_skipped(report))
}

#[cfg(test)]
mod tests {

    /// **形状自洽闸**(2026-12-07 主会话,抓的是我自己刚写的一处错):
    /// ① `input_label` 非空 ⇔ `arg_key` 非空 —— 有输入区就必须知道回填哪个参数键,
    ///    否则查询钮发的是 `{"": text}`,方言层只看到"缺参数"(portscan 那一格就是这么错的);
    /// ② `auto_query: true` 的页,其 `query_method` **不许是动作档**(名字里带 scan/start/stop/
    ///    install 一律不许自动跑) —— 打开页面就主动出网/改本机是不可接受的;
    /// ③ 在册每一家自建模块都必须在这张表里有形状(漏一家的屏就是空白页);
    /// ④ `plan_method`/`query_method`/`refresh_label` 一个都不许是空串。
    #[test]
    fn native_page_shapes_are_coherent() {
        let ids = [
            "sysinfo", "portkill", "wifi", "envcheck", "publicip", "lan", "portscan", "wsl",
        ];
        for id in ids {
            let d = native_page(id).unwrap_or_else(|| panic!("{id} 在自建轨却没有页面形状"));
            assert!(!d.plan_method.is_empty(), "{id} 没有计划屏方法");
            assert!(!d.query_method.is_empty(), "{id} 没有查询方法");
            assert!(!d.refresh_label.is_empty(), "{id} 刷新钮没有话术");
            assert_eq!(
                !d.input_label.is_empty(),
                !d.arg_key.is_empty(),
                "{id}: 有输入区就必须给参数键(否则查询钮发 `{{\"\": text}}`),\\
                 没有输入区就不许留键名 —— input_label={:?} arg_key={:?}",
                d.input_label,
                d.arg_key
            );
            if d.auto_query {
                // 只看**动词那一段**(`portscan.plan` 的动词是 plan,模块名前缀里带
                // "scan" 不算 —— 第一版在这里误判过一次,判据本身也要经得起反例)
                let verb = d
                    .query_method
                    .rsplit('.')
                    .next()
                    .unwrap_or("")
                    .to_lowercase();
                for bad in [
                    "scan",
                    "start",
                    "stop",
                    "install",
                    "uninstall",
                    "terminate",
                    "kill",
                ] {
                    assert!(
                        verb != bad && !verb.contains(bad),
                        "{id} 打开页面就自动跑 `{}` —— 动作档不许自动",
                        d.query_method
                    );
                }
            }
        }
    }
    use super::*;
    use bg_artifact::fetch::Asset;
    use bg_artifact::spec::Source;

    fn asset(name: &str, size: Option<u64>, digest: Option<&str>) -> Asset {
        Asset {
            name: name.into(),
            url: format!("https://example.invalid/{name}"),
            browser: None,
            size,
            digest: digest.map(str::to_string),
        }
    }

    // 用真 airsnip spec(经 bg-modules 公开口),不手抄 Spec 字面量:
    // T-C 给 Spec 增字段后本测试照常编译。
    fn gh_spec() -> &'static Spec {
        bg_modules::airsnip::spec()
    }

    fn release(version: &str, assets: Vec<Asset>) -> Release {
        // GitHub 常态:tag 带 v(fetch 层保留原值,version 是剥 v 后的比较用值)
        release_tagged(version, &format!("v{version}"), assets)
    }

    fn release_tagged(version: &str, tag: &str, assets: Vec<Asset>) -> Release {
        Release {
            version: version.into(),
            tag: tag.into(),
            pre_release: false,
            published_at: Some("2026-11-20T09:13:00Z".into()),
            notes: None,
            assets,
        }
    }

    #[test]
    fn remote_row_matches_contract_shape() {
        let spec = gh_spec();
        let r = release(
            "1.1.1",
            vec![asset(
                "airsnip-v1.1.1-win-x64.zip",
                Some(734003),
                Some("sha256:aa"),
            )],
        );
        let row = release_row(spec, &r, true, true, true);
        assert_eq!(row["version"], "1.1.1");
        assert_eq!(row["tag"], "v1.1.1", "原 tag 透传(fetch 已保留)");
        assert_eq!(
            row["release_url"],
            "https://github.com/bd-dxg/airsnip/releases/tag/v1.1.1"
        );
        assert_eq!(row["size_bytes"], 734003);
        assert_eq!(row["published"], "2026-11-20T09:13:00Z");
        assert_eq!(row["archs"], json!(["x64"]));
        assert_eq!(row["form"], "zip");
        assert_eq!(row["digest_kind"], "official");
        assert_eq!(row["is_running"], true);
        assert!(row["note"].is_null());
    }

    #[test]
    fn remote_row_uninstallable_notes() {
        let spec = gh_spec();
        // 全 ARM 资产 → 仅 ARM 包
        let arm = release(
            "1.2.0",
            vec![asset("airsnip-v1.2.0-linux-arm64.zip", None, None)],
        );
        assert_eq!(
            release_row(spec, &arm, false, false, false)["note"],
            "仅 ARM 包"
        );
        // 有 x64 资产但 pattern 不中 → 无匹配资产
        let miss = release(
            "1.3.0",
            vec![asset("airsnip-v1.3.0-win-x64.exe", None, None)],
        );
        assert_eq!(
            release_row(spec, &miss, false, false, false)["note"],
            "无匹配资产"
        );
        // 已装 → 不标注
        assert!(release_row(spec, &miss, true, false, false)["note"].is_null());
        // 不运行 → is_running 恒 false(即便 current)
        assert_eq!(
            release_row(spec, &miss, true, true, false)["is_running"],
            false
        );
    }

    #[test]
    fn local_row_has_no_invented_info() {
        let row = local_row(gh_spec(), "0.14.0", true, false);
        assert_eq!(row["installed"], true);
        assert_eq!(row["is_current"], true);
        assert_eq!(row["is_running"], false);
        assert!(row["tag"].is_null(), "本地账本无 tag 字段 → null");
        assert!(
            row["release_url"].is_null(),
            "tag 未知 → 两种拼法都是猜,不拼"
        );
        assert!(row["size_bytes"].is_null());
        assert!(row["published"].is_null());
        assert_eq!(row["archs"], json!([]));
        assert!(row["form"].is_null());
        assert_eq!(row["digest_kind"], "none");
    }

    /// 导入兜底行(`imported-<hash>` 版本形态):账本里没有 tag,连 version 都不是
    /// git tag —— 两列一律 null,UI 回落直显 version。
    #[test]
    fn imported_shaped_local_row_stays_null() {
        let row = local_row(gh_spec(), "imported-3f2a1b9c8d7e", true, true);
        assert_eq!(row["version"], "imported-3f2a1b9c8d7e");
        assert!(row["tag"].is_null());
        assert!(row["release_url"].is_null());
    }

    /// 下限闸的 note 面(spec.rs::min_version 边界③「出局原因走 note,不许静默吞」):
    /// 低于下限的本地兜底行注因;达标行/未设闸行仍 null。比较语义走
    /// [`bg_artifact::spec::Spec::below_min_version`](数值分段、解析不了即出局)。
    #[test]
    fn local_row_notes_below_floor() {
        let gated = Spec {
            min_version: Some("1.1.0".into()),
            ..gh_spec().clone()
        };
        assert_eq!(
            local_row(&gated, "1.0.9", false, false)["note"],
            json!("低于托管下限 1.1.0")
        );
        assert!(
            local_row(&gated, "1.1.0", false, false)["note"].is_null(),
            "下限本身是闭下界,不出局"
        );
        assert!(local_row(&gated, "1.2.0", false, false)["note"].is_null());
        assert!(
            !local_row(&gated, "imported-3f2a1b9c8d7e", false, false)["note"].is_null(),
            "解析不了的版本串按宁拒不猜同样出局(出处 piik remote.go:258-260)"
        );
        assert!(
            local_row(gh_spec(), "0.0.1", false, false)["note"].is_null(),
            "不设下限 = 恒不注"
        );
    }

    /// tag → release_url 全形态:带 v / 不带 v / 导入兜底形状 / 还原不回去的异形 /
    /// 空 tag / 非 GitHub 源。判据在 [`release_page_url`](拼完回验是否以原 tag 结尾)。
    #[test]
    fn tag_shapes_drive_release_url() {
        let spec = gh_spec();
        let cases = [
            // (version, tag, 期望 URL 尾段;None = 期望 null)
            ("1.1.1", "v1.1.1", Some("v1.1.1")),
            ("1.2.3", "1.2.3", Some("1.2.3")),
            // 上游 tag 字面就是 imported-<hash>:原值即真值,链接按它拼(不猜前缀)
            (
                "imported-3f2a1b9c8d7e",
                "imported-3f2a1b9c8d7e",
                Some("imported-3f2a1b9c8d7e"),
            ),
            ("1.2.0-beta.1", "v1.2.0-beta.1", Some("v1.2.0-beta.1")),
            // 剥不出"v + version"的异形 tag:宁可不给链接
            ("3.0.0", "vv3.0.0", None),
            ("V2.0.0", "V2.0.0", None),
            // 原值丢失(旧缓存/异形源):空 tag
            ("1.0.0", "", None),
        ];
        for (version, tag, want) in cases {
            let row = release_row(
                spec,
                &release_tagged(version, tag, vec![]),
                false,
                false,
                false,
            );
            assert_eq!(
                row["tag"],
                if tag.is_empty() {
                    Value::Null
                } else {
                    json!(tag)
                },
                "tag 列必须原值透传({version}/{tag})"
            );
            match want {
                Some(tail) => {
                    let url = row["release_url"].as_str().unwrap_or_default();
                    assert!(
                        url.ends_with(tail)
                            && url.starts_with("https://github.com/bd-dxg/airsnip/releases/tag/"),
                        "{version}/{tag} → 链接形态不符:{url:?}"
                    );
                }
                // 空串也算拼出来了(§2.3 release_url 空输入回空串)→ 同样不许下发
                None => assert!(
                    row["release_url"].is_null(),
                    "{version}/{tag} 不该有 Release 链接,实得 {:?}",
                    row["release_url"]
                ),
            }
        }
    }

    /// 非 GitHub 源(Site/None):官网页 URL 不是 Release 页,逐版链接恒 null。
    #[test]
    fn non_github_source_has_no_release_url() {
        for source in [
            Source::Site {
                feed_url: "https://www.snipaste.com/download.html".into(),
                manifest_url: None,
            },
            Source::None,
        ] {
            let spec = Spec {
                source,
                ..gh_spec().clone()
            };
            let r = release_tagged("2.11.3", "v2.11.3", vec![]);
            let row = release_row(&spec, &r, false, false, false);
            assert_eq!(row["tag"], "v2.11.3", "tag 原值与源型无关,照样透传");
            assert!(
                row["release_url"].is_null(),
                "{:?} 不该拼出 GitHub 链接",
                row["release_url"]
            );
        }
    }

    /// uptime:两路数据源任一命中即出数;都没命中/时钟异常 → null(不编 0)。
    #[test]
    fn uptime_null_unless_a_real_start_moment_exists() {
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        // launched_at 命中(过去的时刻)→ 直接出数,不问 pid
        let past = UNIX_EPOCH + Duration::from_secs(192);
        assert!(
            uptime_secs(None, Some(past)).is_number(),
            "有时刻就必须有数"
        );
        // 没有任何数据源 → null
        assert!(uptime_secs(None, None).is_null(), "无 pid 无时刻 → null");
        // pid 0 必打不开(Windows)/非 Windows 无数据源 → null,不许当 0 秒
        assert!(uptime_secs(Some(0), None).is_null());
        // 未来时刻:时钟回拨/改表,不报负数也不报 0
        let future = SystemTime::now() + Duration::from_secs(3600);
        assert!(uptime_secs(Some(0), Some(future)).is_null());
    }

    /// 串号防线:`pid` 侧的启动时刻**优先于** Guard 自记时刻。自有实例刚退出、探针
    /// 改报外部实例 pid 的那一拍,两者属于不同进程 —— 数必须来自 pid,不来自旧记录。
    #[cfg(windows)]
    #[test]
    fn pid_start_time_wins_over_stale_launched_at() {
        use std::time::{Duration, UNIX_EPOCH};
        let stale = UNIX_EPOCH + Duration::from_secs(192);
        let v = uptime_secs(Some(u64::from(std::process::id())), Some(stale));
        let secs = v
            .as_u64()
            .unwrap_or_else(|| panic!("活 pid 必须有数,实得 {v}"));
        // 旧记录(UNIX_EPOCH+192s)算出来是 57 年量级;测试进程不可能跑了一年
        assert!(
            secs < 60 * 60 * 24 * 366,
            "取到的是旧实例的时刻({secs} 秒)→ pid 侧没优先"
        );
    }

    /// 活实例的 pid 走系统口径:自身进程必有启动时刻(零真 GUI、不起托管程序)。
    #[cfg(windows)]
    #[test]
    fn uptime_from_live_pid_uses_start_time() {
        let v = uptime_secs(Some(u64::from(std::process::id())), None);
        assert!(v.is_number(), "自身 pid 的 uptime 必须是数,实得 {v}");
        assert!(v.as_u64().unwrap() < 60 * 60 * 24 * 366);
    }

    #[test]
    fn capabilities_flow_or_null() {
        let root = std::path::Path::new("D:\\bg-data");
        // T-C 字段未落地:文本/布尔走 null,repo_url 从 Github 源回退,actions 空数组
        let cap = capabilities(gh_spec(), root);
        assert_eq!(cap["repo_url"], "https://github.com/bd-dxg/airsnip");
        assert!(cap["has_main_window"].is_null() || cap["has_main_window"].is_boolean());
        assert!(cap["has_stdout_log"].is_null() || cap["has_stdout_log"].is_boolean());
        assert!(cap["actions"].is_array());
        // 无版本面模块没有 GitHub 仓库可言 → repo_url null(除非 spec 自带)
        let none_spec = Spec {
            source: Source::None,
            ..gh_spec().clone()
        };
        let cap = capabilities(&none_spec, root);
        assert!(
            cap["repo_url"].is_null() || cap["repo_url"].as_str().is_some_and(|s| !s.is_empty()),
            "Source::None 只允许 spec 显式 repo_url,不编造"
        );
    }

    /// §2.1 `actions[]` 的判据三键(AppWiring 接线轮):proof_class/phrase/title_for
    /// 从类型化 ToolAction 原样下发。话术单源在 spec.rs::ProofClass::phrase ——
    /// 「五条都不含"成功"二字」(判据未回读不宣布成功),UI 不许自造第二套口径。
    #[test]
    fn capabilities_actions_carry_proof_fields() {
        let root = std::path::Path::new("D:\\bg-data");
        // flclash 的唯一动作 import_local **已接线**(2026-12-06 批 B:引擎件 importctl +
        // bootstrap 的 `"import_local"` 臂)⇒ 这颗钮现在必须下发。留这条断言的理由不是
        // 怀旧:它是"能力位不是 airsnip 专用黑名单"的反证位 —— 判据翻向时这里必须跟着翻,
        // 否则等于拿旧读数当现状(踩坑档案 #41)。
        let cap = capabilities(bg_modules::flclash::spec(), root);
        assert!(
            cap["actions"]
                .as_array()
                .expect("actions 必须是数组")
                .iter()
                .any(|a| a["id"] == "import_local"),
            "已接线的 flclash import_local 必须下发(判据单源 = ToolAction::served):{}",
            cap["actions"]
        );
        assert!(
            bg_modules::flclash::spec()
                .actions
                .iter()
                .any(|a| a.id == "import_local"),
            "flclash 仍在**声明面**留着这条动作(它是 hanxi 已有的服务面,台账不许丢)"
        );
        // airsnip 的命令钮三颗:判据档与分态话术都原样下发(D25 接线轮的下游依赖)
        let cap = capabilities(gh_spec(), root);
        let row = |id: &str| -> serde_json::Value {
            cap["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == id)
                .unwrap_or_else(|| panic!("airsnip 应下发 {id} 动作"))
                .clone()
        };
        // **可对账 / 不可对账在这一层就要看得出**:shot/settings 带窗判据,pin 不带
        // (判据出处 hanxi `airsnip/instance/prober.go:24-27`,2026-12-04 回正:
        // 截图等 `airsnip.overlay` 在场、设置面板等 `airsnip.settings` 在场,贴图无独立窗可对账)
        let settings = row("settings");
        assert_eq!(settings["proof_class"], "WindowAppears");
        assert_eq!(settings["phrase"], "已投递(等待目标窗出现确认)");
        let shot = row("shot");
        assert_eq!(
            shot["proof_class"], "WindowAppears",
            "截图的送达判据就是 overlay 窗在场(spec.rs 的 shot 条目引 prober.go:24-27)"
        );
        assert_eq!(shot["phrase"], "已投递(等待目标窗出现确认)");
        // **贴图已从 airsnip 声明面移除**(机主 2026-12-04 原话:「不要贴图按钮」)。
        // 下发面因此也不许有它 —— 与上面 ④ 快捷方式同一处理方式:声明面收、能力面留。
        // Unprovable 那一档的分流判据**没有丢 coverage**:它由
        // `bootstrap::proof_gate_follows_spec_not_dialect_table` 用合成条目继续钉住
        // (那条测试不依赖 airsnip 是否声明 pin)。
        let published: Vec<&str> = cap["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap_or_default())
            .collect();
        assert!(
            !published.contains(&"pin"),
            "airsnip 不该再下发 pin 动作(机主已要求去掉贴图钮):{published:?}"
        );
        assert!(
            !bg_modules::airsnip::spec()
                .actions
                .iter()
                .any(|a| a.id == "pin"),
            "airsnip 声明面必须已经没有 pin —— 只藏钮不删声明,下一个人会以为漏接"
        );
        assert!(
            shot["title_for"].as_array().is_some_and(|v| !v.is_empty()),
            "airsnip shot 的分态话术不该在装配根被丢掉"
        );
        let pair = &shot["title_for"][0];
        assert!(
            pair[0].is_string() && pair[1].is_string(),
            "title_for 必须是 [状态, 话术] 对: {pair}"
        );
        // 装配根会按状态取话术的档(`bootstrap::COMMAND_STATES`)必须已在下发面上,
        // 否则点了钮只能拿到 phrase_for 的兜底句"已投递"—— 那是没投递分支上的假话。
        for state in crate::bootstrap::COMMAND_STATES {
            assert!(
                shot["title_for"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p[0].as_str() == Some(*state)),
                "shot 缺 {state} 档话术"
            );
            assert!(
                settings["title_for"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p[0].as_str() == Some(*state)),
                "settings 缺 {state} 档话术"
            );
        }
    }

    #[test]
    fn config_dir_expansion_is_all_or_nothing() {
        let root = std::path::Path::new("D:\\bg-data");
        // 百工数据根记号:确定性展开
        assert_eq!(
            expand_config_dir(Some("%DATA_ROOT%\\runtime\\frpc"), root),
            json!("D:\\bg-data\\runtime\\frpc")
        );
        // 未知记号/断链 % 一律整键 null(不半截下发)
        assert!(expand_config_dir(Some("%FOO%\\x"), root).is_null());
        assert!(expand_config_dir(Some("no-close-%TOKEN"), root).is_null());
        assert!(expand_config_dir(Some(""), root).is_null());
        assert!(expand_config_dir(None, root).is_null());
        // %APPDATA% 与环境一致:设了就能展,没设整键 null
        let expanded = expand_config_dir(Some("%APPDATA%\\airsnip"), root);
        match std::env::var("APPDATA") {
            Ok(v) if !v.is_empty() => assert_eq!(expanded, json!(format!("{v}\\airsnip"))),
            _ => assert!(expanded.is_null()),
        }
        // 无记号的字面路径原样通过
        assert_eq!(
            expand_config_dir(Some("D:\\tools\\cfg"), root),
            json!("D:\\tools\\cfg")
        );
        // 2026-12-06 补的两枚记号:与各自环境变量一致,没设就整键 null(同 APPDATA 那档口径)。
        // 这两枚不是"锦上添花":ccswitch/termora/mangodisk 的数据根就在这两个位置下,
        // 记号展不开的**表现是那颗钮整件消失**,不是报错 —— 所以判据也必须两头都钉。
        let up = expand_config_dir(Some("%USERPROFILE%\\.cc-switch"), root);
        match std::env::var("USERPROFILE") {
            Ok(v) if !v.is_empty() => assert_eq!(up, json!(format!("{v}\\.cc-switch"))),
            _ => assert!(up.is_null()),
        }
        let la = expand_config_dir(Some("%LOCALAPPDATA%\\app.mangodisk.desktop"), root);
        match std::env::var("LOCALAPPDATA") {
            Ok(v) if !v.is_empty() => assert_eq!(la, json!(format!("{v}\\app.mangodisk.desktop"))),
            _ => assert!(la.is_null()),
        }
        // 混用两枚记号 + 中间夹字面量:必须全展开,任一展不开就整键 null
        let both = expand_config_dir(Some("%LOCALAPPDATA%\\%APPDATA%\\x"), root);
        match (std::env::var("LOCALAPPDATA"), std::env::var("APPDATA")) {
            (Ok(a), Ok(b)) if !a.is_empty() && !b.is_empty() => {
                assert_eq!(both, json!(format!("{a}\\{b}\\x")))
            }
            _ => assert!(both.is_null()),
        }
    }

    fn stat(bytes: u64, files: u64, partial: bool) -> bg_kernel::dirstats::DirStat {
        bg_kernel::dirstats::DirStat {
            bytes,
            files,
            dirs: 1,
            skipped: if partial { 1 } else { 0 },
            partial,
        }
    }

    /// **拿不到就 null 的整组性**:一个数都没有时,除了状态位其余全 null ——
    /// 不许下发 `install_bytes: 0` 这种"看起来像事实"的编造。
    #[test]
    fn storage_is_all_null_when_nothing_is_known() {
        let v = storage(&StorageObs {
            install_dir: None,
            install: None,
            data: None,
            shortcut: Some(("absent", None, None)),
        });
        for key in [
            "install_dir",
            "install_bytes",
            "install_files",
            "install_partial",
            "install_size_text",
            "data_bytes",
            "data_files",
            "data_partial",
            "data_size_text",
            "shortcut_reason",
            "shortcut_target",
        ] {
            assert!(v[key].is_null(), "{key} 无观测时必须 null,实得 {}", v[key]);
        }
        assert_eq!(v["shortcut_state"], "absent");
    }

    /// 有观测时逐键给数;呈现串走 releaseinfo::human_size(含 hanxi 锁定怪癖:
    /// 恰好 1MB → `1024 KB`),**这里没有第二套格式化**。
    #[test]
    fn storage_ships_sizes_and_the_hanzi_size_quirk() {
        let dir = std::path::Path::new("D:\\bg\\versions\\airsnip\\0.14.0");
        let v = storage(&StorageObs {
            install_dir: Some(dir),
            install: Some(&stat(1024 * 1024, 348, false)),
            data: Some(&stat(5 * 1024 * 1024 * 1024, 20, true)),
            shortcut: Some(("created", None, None)),
        });
        assert_eq!(v["install_dir"], "D:\\bg\\versions\\airsnip\\0.14.0");
        assert_eq!(v["install_bytes"], 1024 * 1024);
        assert_eq!(v["install_files"], 348);
        assert_eq!(v["install_partial"], false);
        assert_eq!(v["install_size_text"], "1024 KB", "hanxi 怪癖必须原样透出");
        assert_eq!(v["data_partial"], true, "部分统计必须让 UI 能表达");
        assert_eq!(v["data_size_text"], "5.0 GB");
        assert_eq!(v["shortcut_state"], "created");
        assert!(v["shortcut_reason"].is_null());
        assert!(v["shortcut_target"].is_null());
    }

    /// 路径已知但扫不出来(spawn_blocking 失败/目录读不开):路径照发、数字整组 null。
    /// 这条是"假成功"病灶的正面防线 —— 有路径不等于有体积。
    #[test]
    fn storage_path_known_but_unmeasured() {
        let v = storage(&StorageObs {
            install_dir: Some(std::path::Path::new("D:\\x")),
            install: None,
            data: None,
            shortcut: Some((
                "failed",
                Some("桌面路径取不到：SHGetFolderPathW code=1"),
                None,
            )),
        });
        assert_eq!(v["install_dir"], "D:\\x");
        assert!(v["install_bytes"].is_null() && v["install_partial"].is_null());
        assert_eq!(v["shortcut_state"], "failed");
        assert!(v["shortcut_reason"]
            .as_str()
            .is_some_and(|s| s.contains("桌面路径取不到")));
    }

    /// stale 必须把"账本指向哪里"一起带下去(UI 要说"还指向 0.14.0")。
    #[test]
    fn storage_stale_carries_recorded_target() {
        let v = storage(&StorageObs {
            install_dir: Some(std::path::Path::new("D:\\v\\0.15.0")),
            install: Some(&stat(10, 1, false)),
            data: None,
            shortcut: Some(("stale", None, Some("D:\\v\\0.14.0\\airsnip.exe"))),
        });
        assert_eq!(v["shortcut_state"], "stale");
        assert_eq!(v["shortcut_target"], "D:\\v\\0.14.0\\airsnip.exe");
        assert!(v["shortcut_reason"].is_null());
    }

    /// §3.6:共享数据目录的模块必须拿到那句附注;不共享的拿到 null(不渲染)。
    #[test]
    fn shared_data_dir_note_follows_the_spec_flag() {
        let root = std::path::Path::new("D:\\bg-data");
        // airsnip 真 spec:data_dir_shared_with_upstream = true(config.go:24-27 实证)
        let cap = capabilities(gh_spec(), root);
        assert_eq!(cap["data_dir_shared"], true);
        assert_eq!(cap["data_dir_note"], json!(SHARED_DATA_NOTE));
        assert!(SHARED_DATA_NOTE.contains("卸载不会清除你的数据"));
        assert!(SHARED_DATA_NOTE.contains("共享"));
        // 独占档(false)→ 整键 null,UI 按"空不渲染"隐藏
        let owned = Spec {
            data_dir_shared_with_upstream: false,
            ..gh_spec().clone()
        };
        let cap = capabilities(&owned, root);
        assert_eq!(cap["data_dir_shared"], false);
        assert!(
            cap["data_dir_note"].is_null(),
            "不共享不许念这句: {}",
            cap["data_dir_note"]
        );
    }

    // ── 能力位闸门(2026-12-04):未接线的动作 id 根本不出现在下发列表里 ──

    /// **不在能力位里的 id 不许下发**(任务书验收 4 的第一条)。判据单源 =
    /// [`bg_artifact::spec::ToolAction::served`] → [`serviceable`];`actions[]` 是 UI
    /// 唯一的动作消费面,它过滤掉了,工具条与版本行就**共用同一个判据**(旧
    /// `hosted-console.slint::BandActions.claimed()` 只挡工具条,是那颗必败钮漏进
    /// 版本行的根因)。
    ///
    /// 靶子从"某家模块今天恰好有一条 Unwired"换成**当场构造**:2026-12-06 批 B 把
    /// airsnip/flclash/rufus 的 `import_local` 全翻成 Wired 之后,在册模块里已经没有
    /// Unwired 动作可借 —— 借不到不等于闸没了,所以这里自己造一条。
    /// (踩坑档案 #41 的反面用法:判据不许寄生在别人的现状读数的缝隙里。)
    #[test]
    fn capabilities_publish_only_serviceable_actions() {
        let mut spec = bg_modules::airsnip::spec().clone();
        let target = spec
            .actions
            .iter_mut()
            .find(|a| a.id == "import_local")
            .expect("airsnip 声明面必须留着 import_local(台账不许丢)");
        target.served = bg_artifact::spec::ActionSupport::Unwired;
        let spec = &spec;
        let cap = capabilities(spec, std::path::Path::new("D:\\bg-data"));
        let rows = cap["actions"].as_array().expect("actions 必须是数组");
        let ids: Vec<&str> = rows.iter().filter_map(|r| r["id"].as_str()).collect();
        // ① 声明面确有 Unwired 动作(本轮的靶子就是它)
        let unwired: Vec<&str> = spec
            .actions
            .iter()
            .filter(|a| a.served == bg_artifact::spec::ActionSupport::Unwired)
            .map(|a| a.id.as_str())
            .collect();
        assert_eq!(
            unwired,
            vec!["import_local"],
            "构造的未接线动作必须逐条可枚举(这条是闸的前提,不是模块现状)"
        );
        // ② 它们一条都不在下发列表里
        for id in &unwired {
            assert!(
                !ids.contains(id),
                "未接线的 {id} 不许出现在下发列表:{ids:?}"
            );
            assert!(!serviceable(spec, id), "{id} 不该被判成可服务");
        }
        // ③ 已接线的照常下发,且条数与声明面的 Wired 数严格相等(不是"少了几条也算过")
        let wired = spec
            .actions
            .iter()
            .filter(|a| a.served == bg_artifact::spec::ActionSupport::Wired)
            .count();
        assert_eq!(ids.len(), wired, "下发条数 = 能力位为 Wired 的条数");
        for id in [
            "shot",
            "settings",
            "open_dir",
            "open_config_dir",
            "open_repo",
            "set_active",
            "uninstall",
        ] {
            assert!(ids.contains(&id), "已接线的 {id} 必须在下发列表:{ids:?}");
            assert!(serviceable(spec, id), "{id} 应判为可服务");
        }
        // ④ 快捷方式既不在声明面也不在下发面(机主 2026-12-04 原话:airsnip 不需要桌面快捷图标)
        assert!(
            !spec.actions.iter().any(|a| a.id == "create_shortcut"),
            "airsnip 不得声明 create_shortcut"
        );
        assert!(!ids.contains(&"create_shortcut"));
        assert!(!serviceable(spec, "create_shortcut"));
        // ⑤ 没在动作表里出现过的动词同样不服务(防"引擎会做所以允许")
        assert!(!serviceable(spec, "shutdown_everything"));
    }

    /// 摆位键 `slot` 必须是 UI 唯一读取的那一键,且字段带四槽与工具条/行内互斥:
    /// 同一颗钮不可能既在字段带原位又在工具条(旧写法靠 UI 名单去重,名单漏一条就重复)。
    #[test]
    fn capabilities_publish_the_band_slot_key() {
        let cap = capabilities(bg_modules::airsnip::spec(), std::path::Path::new("D:\\d"));
        let rows = cap["actions"].as_array().expect("actions 必须是数组");
        let slot = |id: &str| -> String {
            rows.iter()
                .find(|r| r["id"] == id)
                .unwrap_or_else(|| panic!("下发里缺 {id}"))
                .get("slot")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("{id} 没下发 slot(UI 就只能靠 id 名单猜摆位)"))
                .to_string()
        };
        assert_eq!(slot("open_dir"), "band_install");
        assert_eq!(slot("open_config_dir"), "band_data");
        assert_eq!(slot("open_repo"), "band_repo");
        assert_eq!(slot("set_active"), "row", "行级动作进行内槽");
        assert_eq!(slot("shot"), "toolbar", "全局动作进工具条槽");
        // uninstall 是 Version 作用面,槽位仍是 row:类型化入口的去重留在泵里
        // (`has_typed_hosted_call`),不在这里改判据
        assert_eq!(slot("uninstall"), "row");
        // 字段带槽必须都在 BAND_SLOTS 表上(表是字段带入口的唯一清单)
        for (id, name) in BAND_SLOTS {
            assert!(
                ["band_install", "band_data", "band_shortcut", "band_repo"].contains(name),
                "{id} 的槽位名 {name} 不在泵认的词汇表里"
            );
        }
    }

    /// `repo_host`/`repo_slug` 是 `repo_url` 的**显示分段**,不是第二个真相源:
    /// ① 两者都从同一个 `repo_url_of(spec)` 切出来;② `repo_url` 缺席(非 GitHub 源)
    /// 时三条键一起 null;③ 分段拼回去等于原值(证明零加工)。
    #[test]
    fn repo_display_segments_derive_from_the_single_repo_url() {
        let root = std::path::Path::new("D:\\d");
        let cap = capabilities(bg_modules::airsnip::spec(), root);
        let url = cap["repo_url"].as_str().expect("airsnip 有仓库地址");
        assert_eq!(url, "https://github.com/bd-dxg/airsnip");
        let host = cap["repo_host"].as_str().expect("前段");
        let slug = cap["repo_slug"].as_str().expect("尾段");
        assert_eq!(host, "https://github.com/");
        assert_eq!(
            slug, "bd-dxg/airsnip",
            "尾段必须是 owner/repo(窄窗靠它认仓库)"
        );
        assert_eq!(
            format!("{host}{slug}"),
            url,
            "分段只是显示预处理,不得增删字符"
        );
        // 没有仓库地址的模块:**两条都得空** —— `repo_url_of` 的判据是「① spec.repo_url
        // 非空就用它;② 否则从 Github 源拼;③ 其余源没有仓库可言」。只换 source 不清
        // repo_url 时,airsnip 那条显式地址照样有效(判据 ①,不是 bug),故两条一起清。
        for source in [
            Source::Site {
                feed_url: "https://www.snipaste.com/download.html".into(),
                manifest_url: None,
            },
            Source::None,
        ] {
            let spec = Spec {
                source,
                repo_url: String::new(),
                ..gh_spec().clone()
            };
            let cap = capabilities(&spec, root);
            assert!(
                cap["repo_url"].is_null(),
                "{:?} 不该有仓库地址",
                spec.source
            );
            assert!(cap["repo_host"].is_null() && cap["repo_slug"].is_null());
        }
    }

    /// 分段函数的异形输入(单测钉边界,UI 不需要再兜一层):
    /// 只有一层(裸主机)整串进尾段 = 不省略;多层路径取最后两段;末尾斜杠不参与分段。
    #[test]
    fn repo_display_splits_on_the_last_two_segments() {
        let cases = [
            (
                "https://github.com/bd-dxg/airsnip",
                "https://github.com/",
                "bd-dxg/airsnip",
            ),
            ("https://example.com", "", "https://example.com"),
            ("https://gitee.com/a/b/c", "https://gitee.com/a/", "b/c"),
            // 末尾斜杠:先剥掉再分,不产生空尾段
            (
                "https://github.com/bd-dxg/airsnip/",
                "https://github.com/",
                "bd-dxg/airsnip",
            ),
            // 无斜杠的怪值:没有可省的中段,整串进尾段
            ("airsnip", "", "airsnip"),
            ("", "", ""),
        ];
        for (url, host, slug) in cases {
            let got = repo_display(url);
            assert_eq!(
                (got.0.as_str(), got.1.as_str()),
                (host, slug),
                "分段不符:{url}"
            );
            assert_eq!(
                format!("{}{}", got.0, got.1).trim_end_matches('/'),
                url.trim_end_matches('/'),
                "{url} 分段必须无损"
            );
        }
    }

    // ── 外部实例强杀:确认框载荷 / 分流 / 五档错误 / 回执五档(合成身份,零真进程) ──
    //
    // 副作用红线(档案 #32):这一批**全部用合成 `TargetInfo`**,不 spawn 不结束任何进程。
    // 真靶子的端到端用例在 `crates/bg-app/tests/terminate_flow.rs`,且 `#[ignore]`。

    fn fake_target(pid: u32, name: &str, path: Option<&str>) -> TargetInfo {
        TargetInfo {
            pid,
            name: name.to_string(),
            image_path: path.map(str::to_string),
            started_at: Some(
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
            ),
            parent_pid: Some(4321),
            siblings_with_same_name: Vec::new(),
            descendants: Vec::new(),
            presence: bg_win32::terminate::Presence::Alive,
            top_windows: 2,
            denied: None,
            identity_notes: Vec::new(),
        }
    }

    fn fake_report(
        stage: bg_win32::terminate::TerminateStage,
        ended: &[u32],
        forced: &[u32],
        survivors: &[(&str, &str)],
        failures: &[(&str, &str)],
    ) -> bg_win32::terminate::TerminateReport {
        bg_win32::terminate::TerminateReport {
            pid: 4321,
            stage,
            mode: bg_win32::terminate::TerminateMode::GracefulThenForce { grace_ms: 2000 },
            scope: bg_win32::terminate::TerminateScope::Single,
            posted_windows: if stage == bg_win32::terminate::TerminateStage::ExitedGracefully {
                1
            } else {
                0
            },
            waited_ms: 120,
            ended: ended.to_vec(),
            forced: forced.to_vec(),
            skipped: Vec::new(),
            survivors: survivors
                .iter()
                .map(|(name, why)| bg_win32::terminate::ResidualProc {
                    pid: 9001,
                    name: name.to_string(),
                    why: why.to_string(),
                })
                .collect(),
            failures: failures
                .iter()
                .map(|(pid, why)| (pid.parse().expect("pid"), why.to_string()))
                .collect(),
            descendants: Vec::new(),
        }
    }

    #[test]
    fn probe_payload_carries_the_identity_four_set() {
        let mut info = fake_target(4321, "airsnip_it.exe", Some("d:\\bg\\airsnip.exe"));
        info.siblings_with_same_name = vec![4400, 4401];
        info.descendants = vec![bg_win32::terminate::DescendantProc {
            pid: 9001,
            depth: 1,
            name: "ping.exe".into(),
        }];
        let v = terminate_probe(&info);
        // 指名道姓四件套(任务书 §2):进程名 / 完整路径 / 启动时间 / PID
        assert_eq!(v["name"], "airsnip_it.exe");
        assert_eq!(v["image_path"], "d:\\bg\\airsnip.exe");
        assert_eq!(v["pid"], "4321");
        assert_eq!(
            v["started_at"], "2023-11-14 22:13 UTC",
            "启动时刻要给人看的形制,不是 unix 秒"
        );
        assert_eq!(v["siblings"], 2, "另有 N 个同名实例在场");
        assert_eq!(v["sibling_pids"], "4400、4401");
        assert_eq!(v["descendants"].as_array().unwrap().len(), 1);
        assert_eq!(v["descendants"][0]["name"], "ping.exe");
        assert_eq!(v["top_windows"], 2);
        assert_eq!(v["presence"], "alive");
        assert_eq!(v["killable"], true);
        assert_eq!(v["denied"], "", "没命中名单就是空串(UI 据此不渲染拒因行)");
        assert_eq!(v["grace_text"], "约 2 秒");
    }

    /// 缺档不编:路径读不到 / 时刻读不到 / 无父 pid 时,对应键一律空串。
    #[test]
    fn probe_payload_leaves_missing_identity_empty() {
        let mut info = fake_target(7, "svchost.exe", None);
        info.started_at = None;
        info.parent_pid = None;
        info.presence = bg_win32::terminate::Presence::Denied;
        info.identity_notes = vec!["QueryFullProcessImageNameW code=0x00000005".into()];
        let v = terminate_probe(&info);
        assert_eq!(v["image_path"], "");
        assert_eq!(v["started_at"], "");
        assert_eq!(v["running_for"], "");
        assert_eq!(v["parent_pid"], "");
        assert_eq!(v["presence"], "denied");
        assert_eq!(v["killable"], false, "路径取不到 → 引擎判不可杀,泵不重算");
        assert!(v["identity_notes"].as_str().unwrap().contains("0x00000005"));
    }

    /// 错误五档各说各的话(**不许合并**);任务书 §3 要求外层人话、原值可诊断。
    #[test]
    fn each_error_arm_gets_its_own_words() {
        use bg_win32::terminate::TerminateError as E;
        let cases = [
            (
                E::NotFound {
                    pid: 4321,
                    code: Some(0xC0000008),
                },
                "本来就已经退",
            ),
            (
                E::AccessDenied { pid: 4321, code: 5 },
                "以管理员权限重新运行",
            ),
            (
                E::Protected {
                    pid: 4,
                    reason: bg_win32::terminate::DenyReason::ReservedPid {
                        pid: 4,
                        name: "System",
                    },
                },
                "拒绝结束",
            ),
            (
                E::IdentityUnavailable {
                    pid: 4321,
                    missing: "完整路径读不出来",
                },
                "看不清它是谁",
            ),
            (
                E::IdentityMismatch {
                    pid: 4321,
                    detail: "启动时刻已变".into(),
                },
                "重新扫描",
            ),
            (
                E::Win32 {
                    api: "TerminateProcess",
                    pid: 4321,
                    code: 5,
                },
                "系统调用失败",
            ),
        ];
        let mut texts = Vec::new();
        for (err, must) in &cases {
            let t = terminate_error_text(err);
            assert!(t.contains(must), "{err} 的话术该含「{must}」：{t}");
            texts.push(t);
        }
        // 五档不许撞成同一句(合并 = 机主看不出该做什么)
        for i in 0..texts.len() {
            for j in (i + 1)..texts.len() {
                assert_ne!(texts[i], texts[j], "错误档 {i}/{j} 话术撞车");
            }
        }
        // AccessDenied 要带上原始错误码(可诊断),且**不许**谎称已经杀了
        assert!(
            terminate_error_text(&cases[1].0).contains("code=0x00000005"),
            "错误码原值必须留在回执里"
        );
        for t in &texts {
            assert!(
                !t.contains("已成功结束") && !t.contains("杀成功"),
                "没动手的档位不能说成杀成功:{t}"
            );
        }
    }

    /// 回执五档 + "部分没杀干净不升格成 Err,但 UI 必须念出来"。
    #[test]
    fn receipt_follows_stage_and_survivors_not_just_ok() {
        use bg_win32::terminate::TerminateStage as S;
        let info = fake_target(4321, "airsnip_it.exe", Some("d:\\bg\\airsnip_it.exe"));

        let (gone, tone) =
            terminate_receipt(&info, &fake_report(S::AlreadyGone, &[], &[], &[], &[]));
        assert!(
            gone.contains("已经退了") && gone.contains("没有动它"),
            "{gone}"
        );
        assert_eq!(tone, 0, "AlreadyGone 不是成功也不是失败:中性档");

        let (nice, tone) = terminate_receipt(
            &info,
            &fake_report(S::ExitedGracefully, &[4321], &[], &[], &[]),
        );
        assert!(
            nice.contains("自己退了") && nice.contains("没有强杀") && nice.contains("约 2 秒"),
            "{nice}"
        );
        assert_eq!(tone, 3);

        // ForcedNoWindow 的成因必须落在**投递结果**上,不许写成"它没有顶层窗口"
        // (那是探测档的数,与投递档不是一条判据)
        let (nowin, _) = terminate_receipt(
            &info,
            &fake_report(S::ForcedNoWindow, &[4321], &[4321], &[], &[]),
        );
        assert!(
            nowin.contains("一个都没投出去")
                && nowin.contains("强杀")
                && nowin.contains("投中 0 个"),
            "{nowin}"
        );
        assert!(
            !nowin.contains("没有自己的顶层窗口"),
            "不许拿探测窗数当强杀成因:{nowin}"
        );

        let (after, _) = terminate_receipt(
            &info,
            &fake_report(S::ForcedAfterGrace, &[4321], &[4321], &[], &[]),
        );
        assert!(
            after.contains("等了 120 毫秒") && after.contains("强杀"),
            "{after}"
        );

        let (imm, _) = terminate_receipt(
            &info,
            &fake_report(S::ForcedImmediate, &[4321], &[4321], &[], &[]),
        );
        assert!(
            imm.contains("立即强杀") && imm.contains("跳过宽限"),
            "{imm}"
        );
        // 回执要说清"结束的是哪一个"(§3):pid + 名字 + 路径
        for t in [&nice, &imm, &nowin, &after] {
            assert!(
                t.contains("pid 4321")
                    && t.contains("airsnip_it.exe")
                    && t.contains("d:\\bg\\airsnip_it.exe"),
                "回执必须带身份: {t}"
            );
        }

        // Ok 但没杀干净 → 危险档 + survivors 原文上屏(不许只报成功)
        let (dirty, tone) = terminate_receipt(
            &info,
            &fake_report(
                S::ForcedImmediate,
                &[4321],
                &[4321],
                &[("ping.exe", "句柄仍存活")],
                &[],
            ),
        );
        assert!(
            dirty.contains("仍在场") && dirty.contains("ping.exe") && dirty.contains("句柄仍存活"),
            "{dirty}"
        );
        assert_eq!(tone, 1, "有剩就不许是绿色成功档");

        let (partial, tone) = terminate_receipt(
            &info,
            &fake_report(
                S::ForcedImmediate,
                &[4321],
                &[4321],
                &[],
                &[("9002", "code=0x00000005")],
            ),
        );
        assert!(
            partial.contains("没杀干净") && partial.contains("9002"),
            "{partial}"
        );
        assert_eq!(tone, 1);
    }

    /// **跳过宽限的判据不得来自 `top_windows`**(真机 2026-12-04 的 airsnip 回执:
    /// `top_windows: 0`、`posted_windows: 3`、`stage: ExitedGracefully`、`waited_ms: 7`)。
    ///
    /// 两条窗数不是一条判据:探测档 `windows_for_pid` 过滤"可见+有标题",投递档
    /// `graceful_close_by_pid` 不过滤(隐藏消息窗也要收到 WM_CLOSE)。谁要是写
    /// `info.top_windows == 0 → 跳过宽限`,对 airsnip 这类"只有隐藏消息窗"的程序就是
    /// **把 7ms 能优雅退出的进程硬杀**——本测试在这种写法下必须红。
    #[test]
    fn grace_skip_never_keys_on_top_window_count() {
        use bg_win32::terminate::TerminateStage as S;
        // 真机形状:探测说"没有可见顶层窗",投递却投中了 3 个,7ms 就自己退了
        let mut info = fake_target(4321, "airsnip.exe", Some("d:\\bg\\airsnip.exe"));
        info.top_windows = 0;
        let mut graceful = fake_report(S::ExitedGracefully, &[4321], &[], &[], &[]);
        graceful.posted_windows = 3;
        graceful.waited_ms = 7;
        assert_eq!(info.top_windows, 0, "靶子就是「零可见窗」那一档");
        assert!(
            !grace_skipped(&graceful),
            "top_windows=0 而 posted_windows=3 时宽限没有被跳过,判据取投递结果"
        );
        // 装配点也吃 info(窗数就在手边),这条断言挡的就是"顺手拿 top_windows 决定"的写法
        let (line, skipped) = terminate_policy(&info, &graceful);
        assert!(!skipped, "零可见窗 + 投中 3 个 = 没跳过宽限:{line}");
        assert!(
            line.contains("graceful_then_force") && line.contains("（未动用强杀）"),
            "{line}"
        );
        let (text, _) = terminate_receipt(&info, &graceful);
        assert!(
            text.contains("没有强杀") && !text.contains("没处可投"),
            "回执不许拿探测窗数编出「没处可投」:{text}"
        );

        // 反证:真没投出去一个(posted_windows=0 → ForcedNoWindow)才算跳过宽限,
        // 且成因说的是**投递结果**,不是窗数
        let mut starved = fake_report(S::ForcedNoWindow, &[4321], &[4321], &[], &[]);
        starved.posted_windows = 0;
        starved.waited_ms = 0;
        assert!(grace_skipped(&starved), "一个都没投出去就是没等宽限");
        // 与上面同一个 info(top_windows 仍是 0)推出**相反**结论:差异全在投递结果上
        let (line, skipped) = terminate_policy(&info, &starved);
        assert!(skipped, "posted_windows=0 才算跳过宽限:{line}");
        assert!(
            line.contains("一个都没投出去") && line.contains("投递 0 个"),
            "跳过宽限要说清是被投递结果跳过的:{line}"
        );

        // 同一份 info(top_windows 仍是 0)在 Immediate 档下才算"按用户要求跳过"——
        // 判据来自 mode/stage,与窗数无关:两个 case 的窗数一样,结论却相反
        let mut immediate = fake_report(S::ForcedImmediate, &[4321], &[4321], &[], &[]);
        immediate.mode = bg_win32::terminate::TerminateMode::Immediate;
        immediate.posted_windows = 0;
        assert!(grace_skipped(&immediate));
        assert_eq!(terminate_policy_note(&immediate), "（走了强杀分支）");
        // 宽限耗尽的强杀**不算跳过**:等满了才动手,话术要把这段时间念出来
        let mut exhausted = fake_report(S::ForcedAfterGrace, &[4321], &[4321], &[], &[]);
        exhausted.posted_windows = 3;
        exhausted.waited_ms = 2000;
        assert!(!grace_skipped(&exhausted), "等满宽限后强杀不是跳过宽限");
        assert!(
            terminate_policy_note(&exhausted).contains("宽限 2000ms 耗尽"),
            "{:}",
            terminate_policy_note(&exhausted)
        );
    }

    /// 分流判据:拒杀名单与"看不清身份"都不出确认框;只有可杀 + 没勾过才 Ask。
    #[test]
    fn gate_refuses_and_silences_but_never_kills_blindly() {
        let mut denied = fake_target(4, "System", Some("System"));
        denied.denied = Some(bg_win32::terminate::DenyReason::ReservedPid {
            pid: 4,
            name: "System",
        });
        let v = terminate_probe(&denied);
        match terminate_gate(&v, true) {
            // 已勾「不再问」也必须先过名单闸:记住的是"少问一次",不是"绕过名单"
            TerminateGate::Refused(t) => {
                assert!(t.contains("pid 4") && t.contains("永久拒杀"), "{t}");
            }
            other => panic!("拒杀名单命中要出拒语,得 {other:?}"),
        }

        let mut blind = fake_target(4321, "x.exe", None);
        blind.presence = bg_win32::terminate::Presence::Denied;
        let v = terminate_probe(&blind);
        assert!(
            matches!(terminate_gate(&v, false), TerminateGate::NothingToDo(t) if t.contains("看不清它是谁")),
            "读不到身份要走「所以不杀」那句"
        );

        let mut gone = fake_target(4321, "x.exe", Some("d:\\x.exe"));
        gone.presence = bg_win32::terminate::Presence::Gone;
        let v = terminate_probe(&gone);
        assert!(
            matches!(terminate_gate(&v, false), TerminateGate::NothingToDo(t) if t.contains("已经不在了")),
            "已退的要走收行那句(不是杀失败)"
        );

        let ok = terminate_probe(&fake_target(4321, "a.exe", Some("d:\\a.exe")));
        assert_eq!(terminate_gate(&ok, false), TerminateGate::Ask, "默认必问");
        assert_eq!(
            terminate_gate(&ok, true),
            TerminateGate::Direct,
            "勾过的模块直接执行"
        );
    }

    #[test]
    fn grace_and_presence_words_are_distinct() {
        assert_eq!(grace_text(0), "0 毫秒");
        assert_eq!(grace_text(800), "800 毫秒");
        assert_eq!(grace_text(2000), "约 2 秒");
        assert_eq!(grace_text(1500), "约 1.5 秒");
        for key in ["alive", "gone", "denied", "clock_skew"] {
            assert!(
                !terminate_presence_text(key).is_empty(),
                "{key} 要说得出人话"
            );
        }
        assert_eq!(
            terminate_presence_text("weird"),
            "weird",
            "未知档直显原串,不假装认识"
        );
    }
}

// ══ C13(N8+N9,D30'/D40'):两层导航模型装配 ══════════════════════════════
//
// 落点在此而非 pump:本段是**纯映射**(目录账 → 呈现账),与本文件既有职责同族
// (§0 纪律);分组键表在 bg-modules registry(GROUP_META 单源,对齐 hanxi
// navigation.ts:16-21)。泵经接线清单只调这里给出的几个入口 —— UI 侧不再有任何
// 平铺下标账(档案 #2:同一事实两处表达必漂)。

use std::rc::Rc;

use bg_modules::registry as navreg;
use bg_modules::CatalogEntry;
use slint::{Model, ModelRc, SharedString, VecModel};
use ui_lib::{AppWindow, NavGroup as UiNavGroup, NavItem as UiNavItem};

/// 图标图柄在册名(= ui_lib button.slint `BtnGlyph` 的字符串面)。
/// 「名 → path」查找表住在 UI(D40':装配根不许在 UI 里挂 id→图 名单);
/// 这张表管装配根侧的**取值合法性** —— 不在册的名字一个都不下发,回 generic。
const ICON_ATLAS: &[&str] = &[
    "refresh",
    "play",
    "stop",
    "window",
    "download",
    "trash",
    "settings",
    "search",
    "check",
    "alert",
    "inbox",
    "link",
    "workbench",
    // wsl 行用(hanxi `navigation.ts:313` + `wsl/module.go:43` 两证同词 `i:terminal`)
    "terminal",
    "logs",
    "about",
    "toolbox",
    "box",
    // N8 尾巴(2026-12-06 收编):组头六枚 hanxi 矢量名。名单本身**单源在
    // `bg_modules::registry::GROUP_META.icon`**(这里只是放行),「名 → path」表在
    // `navrail.slint::GroupGlyphs`(D40' 口径:查找表住 UI)。三处任一漂字 = 组头
    // 悄悄回落成通用盒,所以判据同表验:`icon_tracks_resolve_and_never_blank` 逐名
    // 断言 `group_icon(meta.icon) == meta.icon`。
    "globe",
    "cpu",
    "layout",
    "check-square",
    "film",
    "code",
];

/// 缺图回落档(hanxi `FALLBACK_MODULE_ICON = i:box` 同口径)。
/// D31 红线之一:「缺图就空白」静默不许存在 —— 后端这里 + UI `Glyphs.by_name`
/// 双保险,判据同一句:未命中一律 generic。
const ICON_GENERIC: &str = "box";

/// 入库轨命中表(`app:<id>` 的 <id> 列)= **百工已注册且不在红线名单**的四张
/// (D31 原文:DECISIONS.md §9 —— 取材 hanxi `internal/app/appicons/`,它已把这批
/// 官方图标随其发布物分发,许可口径照抄;红线三家 openidea/rammap/recordly 与
/// heukms **永不入这张表**,registry 侧闸 `icon_track_three_rails_and_license_lines`
/// 钉住轨值,这里钉住命中)。像素编译期内嵌于 `ui/ui_lib/slint/components/app-icons.slint`
/// (D29 托盘同路:不落地、不运行时读文件);本表与 NavPhotos 的 has()/photo() 臂
/// 三处同名清单 = 同一条闸测逐一对账(built_items_carry_resolved_icons),漂一处即红。
const ICON_STORED: &[&str] = &["frpc", "airsnip", "flclash", "nanazip"];

/// 三轨解析(入库 `app:` / 矢量 `i:` / 运行期 `rt:`,hanxi navigation.ts:256 口径):
/// · `app:<id>`:命中 [`ICON_STORED`] → 放行 `app:<id>`;未命中(= 今天全部)→ generic。
/// · `i:<name>`:在册 → 名直放;不在册(hanxi 组表那批 globe/cpu/… 未收编)→ generic。
/// · `rt:<id>|<fb>`:运行期提取轨**本轮不实现**(D31 许可敏感面 + 未批开工);
///   按 `|` 后声明的回落档走同一条解析 —— 将来实现时只改「命中分支多一种来源」,
///   口径与值面不变,且提取结果仅存进程内存、不落盘(hanxi runtimeicon_service.go:6-9)。
fn resolve_icon_track(track: &str) -> String {
    if let Some(rest) = track.strip_prefix("rt:") {
        return resolve_icon_track(rest.split('|').nth(1).unwrap_or("i:box"));
    }
    if let Some(app) = track.strip_prefix("app:") {
        return if ICON_STORED.contains(&app) {
            format!("app:{app}")
        } else {
            ICON_GENERIC.to_string()
        };
    }
    let glyph = track.strip_prefix("i:").unwrap_or(track);
    if ICON_ATLAS.contains(&glyph) {
        glyph.to_string()
    } else {
        ICON_GENERIC.to_string()
    }
}

/// module id → 可渲染图柄名(`NavItem.icon` / `ModuleCard.icon` 的值面)。
/// 轨值单源 [`navreg::icon_track`](bg-modules registry);这里是解析层。
pub fn nav_icon(id: &str) -> String {
    resolve_icon_track(navreg::icon_track(id))
}

/// 组表图柄(hanxi GROUP_META.icon 是 `i:` 轨裸名)→ 同一解析链。
pub fn group_icon(hanxi_icon: &str) -> String {
    resolve_icon_track(&format!("i:{hanxi_icon}"))
}

/// 组内排序档(D30/D40':已装/在跑置顶、未装沉底)。输入 = NavItem.status 字符串面
/// = 泵已有徽标数据源(§8.6-2:判据不在 UI 侧另算,这里只是把档序定死)。
/// `unmanaged` = 包渠道已注册但没有可托管进程:排「已装未运行」之后、未装之前 ——
/// 说它"在跑"或"未装"都是谎报(判据 bg_app::pkgchan::STATUS_UNMANAGED)。
/// unknown 沉底不置顶:拿不准的东西不许占住机主第一眼的位置。
pub fn nav_rank(status: &str) -> u8 {
    match status {
        "running" => 0,
        "external" => 1,
        "stopped" => 2,
        "unmanaged" => 3,
        "absent" => 4,
        _ => 5,
    }
}

/// 稳定排序:档位 → id(目录本就按 id 收集;同档定序 = 断言钉得住的形状)。
fn nav_sort(items: &mut [UiNavItem]) {
    items.sort_by_key(|it| (nav_rank(&it.status), it.id.to_string()));
}

fn is_open(open_groups: &[String], key: &str) -> bool {
    open_groups.iter().any(|k| k == key)
}

/// 模块归属组的**唯一判据**(hidden 一律「其它」,其余 category 经 group_key 兜底)。
/// build_nav_groups 的装桶与泵侧"选中即展开所在组"都走这里 —— 两处各算一份必漂(档案 #2)。
pub fn module_group_key(category: &str, hidden: bool) -> &'static str {
    if hidden {
        navreg::GROUP_OTHER
    } else {
        navreg::group_key(category)
    }
}

fn nav_item(e: &CatalogEntry) -> UiNavItem {
    UiNavItem {
        id: e.id.into(),
        name: e.name_cn.into(),
        // 初值同旧 seed(absent);真实档位由总览/轮询经 nav_paint 落位
        status: "absent".into(),
        has_update: false,
        icon: nav_icon(e.id).into(),
        // D32 单源直送(裁剪口径成文在 bg-modules registry 字段 doc,泵与 UI 都不再截)
        description: e.description.into(),
        // N9 尾 `rt:` 运行期像素档:读进程级缓存(启动时在 seed_catalog **之前**刷过,
        // 所以这里读到的是终态;之后装/卸由泵调 refresh + nav_paint_runtime 改行)。
        // 缓存里没有 = false = 走入库轨/矢量档,不空白。
        runtime_icon: crate::runtimeicons::cache()
            .image_for(e.id)
            .unwrap_or_default(),
        has_runtime_icon: crate::runtimeicons::cache().has(e.id),
    }
}

/// N9 尾:把运行期图标像素落到侧栏那一格(与 [`nav_paint`] 同一行定位法)。
///
/// 只改 `runtime_icon` / `has_runtime_icon` 两格,**不碰**状态、红点、说明 ——
/// 一份改动一个字段面,免得改图标顺手把状态档写歪(档案 #2 同族)。
/// 返回"侧栏里有没有这一行":搜索穿透/隐藏条目可能不在模型里,调用侧据此决定要不要只刷卡片。
pub fn nav_paint_runtime(win: &AppWindow, module: &str, image: Option<slint::Image>) {
    let has = image.is_some();
    let blank = slint::Image::default();
    let mut touched_group = false;
    for (_g, rows_rc) in nav_rows(win) {
        let Some(rows) = vec_model(&rows_rc) else {
            continue;
        };
        let Some(i) =
            (0..rows.row_count()).find(|&i| rows.row_data(i).is_some_and(|it| it.id == module))
        else {
            continue;
        };
        let Some(mut it) = rows.row_data(i) else {
            return;
        };
        if it.has_runtime_icon == has
            && (has || it.runtime_icon == blank.clone()/* 两边都是空像 = 没变化 */)
        {
            // 值面相同就不 set_row_data:每次重设都会让该行重绘一遍
            continue;
        }
        it.has_runtime_icon = has;
        it.runtime_icon = image.clone().unwrap_or_default();
        rows.set_row_data(i, it);
        touched_group = true;
    }
    // 「常用与最近」是另一份模型(同一模块可能同时在两处),同一判据再走一遍
    let recents = win.get_recent_items();
    if let Some(i) =
        (0..recents.row_count()).find(|&i| recents.row_data(i).is_some_and(|it| it.id == module))
    {
        if let Some(mut it) = recents.row_data(i) {
            if it.has_runtime_icon != has {
                it.has_runtime_icon = has;
                it.runtime_icon = image.clone().unwrap_or_default();
                recents.set_row_data(i, it);
            }
        }
    }
    if !touched_group {
        tracing::debug!(
            module,
            "rt: 侧栏没有该模块的行(隐藏条目或目录变了),只刷卡片"
        );
    }
}

/// 侧栏两层模型构建(pump::seed_catalog 建组唯一入口)。
/// · 六组固定,空组也在场:计数 0 是可见事实(D30 草图 ①,藏空组 = 六个栏位
///   的数目撒谎;hanxi GROUP_META 同口径)。
/// · hidden 条目归「其它」伪组、置尾(D30 更正;不再只靠搜索穿透 —— 搜索仍可达)。
/// · `open_groups` = settings.nav_open_groups 的名单:**无记忆(默认空)→ 全折叠**;
///   写过后重启回灌 → 点名的组展开。落盘口在 settings.rs(接线清单),这里只做
///   「名单 → 模型位」的映射,键全程是组 key —— 没有任何下标参与持久化。
pub fn build_nav_groups(
    entries: &[&'static CatalogEntry],
    open_groups: &[String],
) -> Vec<UiNavGroup> {
    let mut buckets: Vec<Vec<UiNavItem>> = navreg::GROUP_META.iter().map(|_| Vec::new()).collect();
    let mut other: Vec<UiNavItem> = Vec::new();
    for e in entries {
        let item = nav_item(e);
        let key = module_group_key(e.category, e.hidden);
        match navreg::GROUP_META.iter().position(|g| g.key == key) {
            Some(i) => buckets[i].push(item),
            // module_group_key 已把 hidden/未知 category 都兜到 other;此臂纯防御
            None => other.push(item),
        }
    }
    let mut groups: Vec<UiNavGroup> = Vec::with_capacity(navreg::GROUP_META.len() + 1);
    for (meta, mut items) in navreg::GROUP_META.iter().zip(buckets) {
        nav_sort(&mut items);
        groups.push(UiNavGroup {
            key: meta.key.into(),
            title: meta.title.into(),
            icon: group_icon(meta.icon).into(),
            open: is_open(open_groups, meta.key),
            items: ModelRc::from(Rc::new(VecModel::from(items))),
        });
    }
    if !other.is_empty() {
        nav_sort(&mut other);
        groups.push(UiNavGroup {
            key: navreg::GROUP_OTHER.into(),
            title: navreg::GROUP_OTHER_TITLE.into(),
            icon: group_icon(navreg::GROUP_OTHER).into(),
            open: is_open(open_groups, navreg::GROUP_OTHER),
            items: ModelRc::from(Rc::new(VecModel::from(other))),
        });
    }
    groups
}

/// 各组行模型句柄(`ModelRc<NavItem>` 可 Clone;具体写经 `as_any().downcast_ref::<
/// VecModel<_>>()` —— Slint 1.19 的官方取回路子(model.rs:826 示例;实测
/// `TryFrom<ModelRc> for Rc<VecModel>` **不存在**,SelfVersionFace 报的那条 E0277
/// 就是它)。泵侧 nav 读写的唯一入口:模型换嵌套后,泵不再自存平铺账。
fn nav_rows(win: &AppWindow) -> Vec<(UiNavGroup, ModelRc<UiNavItem>)> {
    let groups = win.get_nav_groups();
    (0..groups.row_count())
        .filter_map(|i| groups.row_data(i))
        .map(|g| {
            let items = g.items.clone();
            // **拿不到 VecModel 不许静默跳过**(档案 #18:静默 = 红点悄悄不再亮、
            // 状态悄悄不再改):这里出声,调用侧的 skip 才不是哑巴。
            if vec_model(&items).is_none() {
                tracing::error!(key = %g.key, "nav 组行模型 downcast 失败 —— 不是 VecModel?");
            }
            (g, items)
        })
        .collect()
}

/// Slint 1.19 正规取回法:model.rs:826 示例的 `as_any().downcast_ref::<VecModel<_>>()`
/// (实测 `TryFrom<ModelRc<T>> for Rc<VecModel<T>>` 不存在,E0277 已记档)。
fn vec_model(rows: &ModelRc<UiNavItem>) -> Option<&VecModel<UiNavItem>> {
    rows.as_any().downcast_ref::<VecModel<UiNavItem>>()
}

/// 导航行的状态/更新位**唯一写入体**(总览落地、实例轮询、雷达收口共用,
/// 与旧 set_badge_status/set_update_flag 同一判据,只搬位不改义)。
/// · 等值不写(5s 轮询等值 set_row_data = 白重绘,绘制侧闸同族);
/// · 状态变导致档位移动才重排组内(`set_vec` 仅在实际换序时发);
/// · has_update 只动词/点,不动位置(红点三态亮/灭/失败保持的账在泵,这里只落值)。
pub fn nav_paint(win: &AppWindow, module: &str, status: Option<&str>, has_update: Option<bool>) {
    for (_g, rows_rc) in nav_rows(win) {
        let Some(rows) = vec_model(&rows_rc) else {
            continue;
        };
        let Some(i) =
            (0..rows.row_count()).find(|&i| rows.row_data(i).is_some_and(|it| it.id == module))
        else {
            continue; // 一个模块只属于一个组;没在这组就下一组
        };
        let Some(mut it) = rows.row_data(i) else {
            return;
        };
        let mut touched = false;
        if let Some(s) = status {
            if it.status != s {
                it.status = s.into();
                touched = true;
            }
        }
        if let Some(u) = has_update {
            if it.has_update != u {
                it.has_update = u;
                touched = true;
            }
        }
        if !touched {
            return;
        }
        rows.set_row_data(i, it);
        if status.is_some() {
            let items: Vec<UiNavItem> = rows.iter().collect();
            let mut sorted = items.clone();
            nav_sort(&mut sorted);
            let moved = items.iter().zip(sorted.iter()).any(|(a, b)| a.id != b.id);
            if moved {
                rows.set_vec(sorted);
            }
        }
        // N4:「常用与最近」分区行与组内行**同一徽标账**(同一模块在两处显示同一状态;
        // 分区不参与组内排序 —— MRU 序就是它的序)。只扫一遍,等值不写(同上红线)。
        let recents = win.get_recent_items();
        if let Some(rc) = vec_model(&recents) {
            for i in 0..rc.row_count() {
                let Some(mut r) = rc.row_data(i) else {
                    continue;
                };
                if r.id != module {
                    continue;
                }
                let mut rtouched = false;
                if let Some(s) = status {
                    if r.status != s {
                        r.status = s.into();
                        rtouched = true;
                    }
                }
                if let Some(u) = has_update {
                    if r.has_update != u {
                        r.has_update = u;
                        rtouched = true;
                    }
                }
                if rtouched {
                    rc.set_row_data(i, r);
                }
                break;
            }
        }
        return;
    }
}

/// 选中模块**所在组**的键(扫模型行,不查第二份目录账)。
/// 泵 `open` 臂据此自动展开所在组:判据 = 且只是选中模块所在的那一组;
/// 无选中(首页/设置页)时这一臂根本不被调用,任何组都不动。
/// 展开同时落盘(visited 组留在记忆名单,与机主手折同一口径 —— 手折也落盘)。
pub fn group_key_of_module(win: &AppWindow, module: &str) -> Option<String> {
    nav_rows(win).into_iter().find_map(|(g, rows_rc)| {
        vec_model(&rows_rc)
            .filter(|rows| rows.iter().any(|it| it.id == module))
            .map(|_| g.key.to_string())
    })
}

/// N4「常用与最近」行模型:MRU 名单(ids,settings::recent_modules 的读侧唯一入口)
/// → NavItem 列表。口径三条:
/// · **顺序 = 名单顺序**(最近在前),不在名单的模块不出现;
/// · 名单里的 id 不在目录(卸载模块/坏档残留)→ **直接丢弃**,不给空壳行
///   (hanxi navGrouping.ts:76-98 同判据:MRU 只作视图,不作存在性证明);
/// · 条数上限由 settings 侧 RECENT_MAX(≤6)保证,这里不再截第二刀(档案 #2)。
pub fn recent_items(entries: &[&'static CatalogEntry], ids: &[String]) -> Vec<ui_lib::NavItem> {
    ids.iter()
        .filter_map(|id| entries.iter().find(|e| e.id == id.as_str()))
        .map(|e| nav_item(e))
        .collect()
}

/// 泵侧一行式重建:读 MRU 名单 + 目录 → 写 `recent_items` 模型。
/// seed 与 open 臂(push_recent 之后)各调一次;名单是持久偏好,每次整体重建
/// 比逐位增量便宜且没有中间态(≤6 行,set_recent_items 一次换整表)。
pub fn paint_recents(
    win: &AppWindow,
    entries: &[&'static CatalogEntry],
    state_root: &std::path::Path,
) {
    let ids = crate::settings::recent_modules(state_root);
    win.set_recent_items(ModelRc::from(Rc::new(VecModel::from(recent_items(
        entries, &ids,
    )))));
}

/// 折叠回灌:组头开合位写回模型(toggle 臂 = settings 落盘 + 这一行,顺序不敏感)。
/// 整组行模型是同一个 `Rc<VecModel>` 句柄,重建组行只重画表头,组内行不重建。
pub fn nav_set_open(win: &AppWindow, key: &str, open: bool) {
    let groups = win.get_nav_groups();
    let Some(i) =
        (0..groups.row_count()).find(|&i| groups.row_data(i).is_some_and(|g| g.key == key))
    else {
        return;
    };
    let Some(mut g) = groups.row_data(i) else {
        return;
    };
    if g.open != open {
        g.open = open;
        groups.set_row_data(i, g);
    }
}

/// 显示名单源(侧栏行 = 目录条目):`open` 臂与「不再问」名单都从这里取名。
pub fn nav_name(win: &AppWindow, module: &str) -> Option<SharedString> {
    nav_rows(win).into_iter().find_map(|(_g, rows_rc)| {
        vec_model(&rows_rc).and_then(|rows| {
            rows.iter()
                .find(|it| it.id == module)
                .map(|it| it.name.clone())
        })
    })
}

/// 侧栏全部行 id(雷达收口的扫描集:红点 亮/灭/失败保持 三态的账从这里数)。
pub fn nav_ids(win: &AppWindow) -> Vec<String> {
    nav_rows(win)
        .into_iter()
        // 闭包内 collect 成 owned Vec 再交出去(rows 是闭包局部,迭代器不许逃逸)
        .flat_map(|(_g, rows_rc)| {
            vec_model(&rows_rc)
                .map(|rows| {
                    rows.iter()
                        .map(|it| it.id.to_string())
                        .collect::<Vec<String>>()
                })
                .unwrap_or_default()
        })
        .collect()
}

/// 模块是否在栏上(设置页「关闭设置回哪页」的存在性判据:平铺下标没了,查
pub fn nav_contains(win: &AppWindow, module: &str) -> bool {
    nav_name(win, module).is_some()
}

// ── 自建轨道(D57a):页面形状描述 ────────────────────────────────────────

/// 自建模块的**页面描述**:泵与视图只读这一份,不在别处抄第二张表(档案 #2)。
///
/// 为什么在装配根而不是方言层:方言层交的是判据与数据形状(`report.plan` 里那份字段表),
/// "这一页要不要输入区、点了钮发哪条方法"是**屏上的形状**,归呈现装配面。
pub struct NativePageDesc {
    /// 打开这一页时先拉一次的计划屏(纯数据,不取数)。
    pub plan_method: &'static str,
    /// 输入区送出去时调的方法(无输入区时 = 刷新钮调的方法)。
    pub query_method: &'static str,
    /// 输入区表题;**空串 = 这一页没有输入区**(整件不实例化,不是灰掉一颗假钮)。
    pub input_label: &'static str,
    /// 打开页面就自动跑一次查询(sysinfo:只读、零副作用 ⇒ 自动;
    /// portkill:要机主先给端口 ⇒ 不自动,免得屏上凭空出现"别人进程"的清单)。
    pub auto_query: bool,
    /// 刷新钮的话术(单源在此,泵与 UI 都不另写)。
    pub refresh_label: &'static str,
    /// 有输入区时,刷新重查要回填的**参数键名**(照本家 `reply` 里 `args.get(...)` 的那一枚);
    /// 空串 = 这一页的查询不带参数(整份 args 就是 `{}`)。
    ///
    /// 为什么这位在装配根:泵原来在 `native-refresh` 那一支把键名**硬编成 `port`** ——
    /// 那是 portkill 的形状,lan 的输入区(键名 `target`)一按刷新就发错 args(本轮翻 wsl 出口时
    /// 顺手抓到的现行案例)。形状在装配根单源,泵只搬运,不再按模块猜。
    pub arg_key: &'static str,
}

/// 在册自建模块的页面描述。**判据 = 注册表里的 `kind`**,不是 id 名单:
/// 名单会漂(新加一家忘了登记就静默没有页面),而 `kind()` 是模块自己声明的事实。
/// 返回 `None` 的两种情况必须可区分:① 这模块不是自建轨;② 是自建轨但**还没给它形状**
/// —— 后者是缺口,泵要把它如实上屏(见 `pump::open_native`),不许演成"这页没东西"。
pub fn native_page(id: &str) -> Option<NativePageDesc> {
    match id {
        "sysinfo" => Some(NativePageDesc {
            plan_method: "report.plan",
            query_method: "report.collect",
            input_label: "",
            auto_query: true,
            refresh_label: "重新采集",
            // 无输入区 ⇒ 刷新不带任何参数(args 恒 `{}`)
            arg_key: "",
        }),
        "envcheck" => Some(NativePageDesc {
            plan_method: "env.plan",
            // 首屏只跑"本地探测"那一档(零出网、零子进程外的动作);官网那一格要 tool 参数,
            // 由行内动作触发,不是页面级输入区
            query_method: "tools.detect",
            input_label: "",
            auto_query: true,
            refresh_label: "重新检测",
            // 无输入区 ⇒ 刷新不带任何参数(args 恒 `{}`)
            arg_key: "",
        }),
        "publicip" => Some(NativePageDesc {
            plan_method: "ip.plan",
            query_method: "ip.query",
            // **无输入区**:这一家一次问全部源,目标不是用户可填的参数
            input_label: "",
            // 打开页面**不自动出网** —— 能力闸默认关,自动查只会把"没授权"当首屏;
            // 显式出口是页头那颗「重新查询」(native-refresh)
            auto_query: false,
            refresh_label: "重新查询",
            // 无输入区 ⇒ 刷新不带任何参数(args 恒 `{}`)
            arg_key: "",
        }),
        "lan" => Some(NativePageDesc {
            plan_method: "lan.plan",
            query_method: "lan.scan",
            // 百工新增文案(hanxi 那页的目标输入框在 Vue 模板里,不是后端事实)⇒ 单源在这一行
            input_label: "目标网段（仅私有网段，如 192.168.1.0/24）",
            auto_query: false,
            refresh_label: "重新扫描",
            // lan 的输入区回填 `target`(方言层 `args.get("target")`)
            arg_key: "target",
        }),
        "wifi" => Some(NativePageDesc {
            plan_method: "wifi.plan",
            query_method: "wifi.query",
            // 无输入区:这一家一次就枚举全部已保存配置(hanxi 的按 SSID 查密码是同一趟的细化档,
            // 屏上先给整表,细化档等结果表页有行内动作位再说 —— 不为了"看着功能多"加假输入框)
            input_label: "",
            auto_query: true,
            refresh_label: "重新枚举",
            // 无输入区 ⇒ 刷新不带任何参数(args 恒 `{}`)
            arg_key: "",
        }),
        "wsl" => Some(NativePageDesc {
            plan_method: "wsl.plan",
            // 一次全量列表(`wsl.list` 内部三路取数归一),没有"目标参数"可填 ⇒ 无输入区
            // (话术单源 = 方言层 DECL,`wsl/spec.rs:287` 那段注释写死 `input_label:""`)
            query_method: "wsl.list",
            input_label: "",
            // 只读取数、零出网、不经授权闸(sysinfo/wifi/envcheck 同判)⇒ 打开页面就列
            auto_query: true,
            refresh_label: "重新枚举",
            // 无输入区 ⇒ 刷新不带任何参数(args 恒 `{}`)
            arg_key: "",
            // **屏上今天只有列表这一条出口**:`wsl.start`/`wsl.stop` 两颗钮未做 ——
            // 结果表页没有行内动作机制(只有 query/refresh/copy 三条回调),输入区那条通用路
            // 还把参数键硬编成 `port`(pump.rs:1373-1383),给 wsl 用就是发错形状。
            // 账与前置见 DECISIONS D67;今天能用的路 = RPC(`wsl.start` 带发行版名)。
        }),
        "portscan" => Some(NativePageDesc {
            plan_method: "portscan.plan",
            // 屏上今天**只走无参的那三颗**:`portscan.plan` / `.sensitivity` / `.presets`
            // (全部零出网、不过闸,见 `portscan/spec.rs::DECLARATION_VERBS`)。
            query_method: "portscan.plan",
            input_label: "",
            auto_query: true,
            refresh_label: "重新载入计划屏",
            // **扫描与代理体检在屏上没有出口**:`portscan.scan` 要两枚参数
            // (`target` + `ports`,mod.rs:184-185),而结果表页只有一格输入区 ⇒
            // 不做"一个框塞两个参数"的假形状(那是拿分隔符打包,见 `arg_key` 字段注)。
            // 今天能用的路 = RPC。账并到 D69 续条。
            // (2026-12-07 04:5x 修:这里原来写的是"输入区 + query_method=scan"——那一格会把机主
            //  输入的整串当 `{"": text}` 发出去,方言层只看到"缺 target",屏上表现就是
            //  "按了永远报参数错"。这条错是新加的不变判据 `native_page_shapes_are_coherent`
            //  当场抓住的:有输入区就必须知道回填哪个参数键。)
            arg_key: "",
        }),
        "portkill" => Some(NativePageDesc {
            plan_method: "port.plan",
            query_method: "port.query",
            // 百工新增文案(hanxi 那页的表题在 Vue 模板里,不是后端事实)⇒ 单源在这一行,
            // 别处再出现"端口"两个字就是第二套话术。
            input_label: "端口号（1-65535）",
            auto_query: false,
            refresh_label: "重新查询",
            // portkill 的输入区回填 `port`(方言层 `args.get("port")`)
            arg_key: "port",
        }),
        _ => None,
    }
}

// ── 记号展开(§6.7 第 7 条的判据半边)────────────────────────────────────
// 这一族出事的样子不是报错,而是**那颗钮整件缺席**:记号展不开 ⇒ `config_dir` 整键 null
// ⇒ UI 按"空不渲染"隐藏入口 ⇒ 机主看到"上游有这条服务面、百工有 spec、屏上没入口"的三不像。
#[cfg(test)]
mod config_dir_expansion_tests {
    use super::expand_config_dir;
    use serde_json::Value;

    fn env_set(k: &str) -> bool {
        std::env::var(k).ok().filter(|v| !v.is_empty()).is_some()
    }

    #[test]
    fn the_four_tokens_expand_or_the_whole_key_goes_null() {
        let root = std::path::Path::new("D:\\bgdata");
        // 四枚记号逐个真展:展出来的必须是**环境变量的值**,不是留着的 `%…%`
        for (token, var, tail) in [
            ("%APPDATA%\\Foo", "APPDATA", "Foo"),
            ("%LOCALAPPDATA%\\Foo", "LOCALAPPDATA", "Foo"),
            // ccswitch / termora 的真实形制是"用户主目录下的点目录"(`~/.cc-switch`),尾巴带点:
            // 三枚记号各用各的尾巴,是为了让"展到一半"这类错在**每一种形制**上都必须被抓到
            ("%USERPROFILE%\\.cc-switch", "USERPROFILE", ".cc-switch"),
        ] {
            let got = expand_config_dir(Some(token), root);
            if env_set(var) {
                let s = got.as_str().unwrap_or_default().to_string();
                assert!(
                    s.starts_with(&std::env::var(var).unwrap()),
                    "{token} 没展成环境变量的值:{s:?}"
                );
                assert!(s.ends_with(tail), "{token} 尾巴丢了:{s:?}");
                assert!(!s.contains('%'), "{token} 展到一半就下发:{s:?}");
            } else {
                assert_eq!(got, Value::Null, "{var} 没设时整键必须 null,不许半截下发");
            }
        }
        // `%DATA_ROOT%` 不依赖环境:永远展成百工数据根
        let s = expand_config_dir(Some("%DATA_ROOT%\\frpc"), root)
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(
            s.starts_with("D:\\bgdata") && s.ends_with("frpc"),
            "%DATA_ROOT% 展成 {s:?}"
        );
    }

    #[test]
    fn unknown_or_broken_tokens_never_reach_the_screen() {
        let root = std::path::Path::new("D:\\bgdata");
        // 未知记号 / 缺尾百分号 / 原文空 / 纯空白:四种都只能得到一个 null
        for raw in [
            Some("%NOSUCHVAR%\\x"),
            Some("%APPDATA"),
            Some(""),
            Some("   "),
            None,
        ] {
            assert_eq!(
                expand_config_dir(raw, root),
                Value::Null,
                "{raw:?} 不许展成任何东西(半截路径撞 explorer)"
            );
        }
    }
}

/// 折叠记忆回归的纯函数替身:settings 读到的名单 → 组的开合序列
/// (泵接线后此式必须与 build_nav_groups 的 open 位逐组相等;测试不必先建窗)。
#[cfg(test)]
pub fn nav_open_pattern(groups: &[UiNavGroup]) -> Vec<(&'static str, bool)> {
    groups
        .iter()
        .map(|g| {
            let k: &'static str = match g.key.as_str() {
                "other" => navreg::GROUP_OTHER,
                k => navreg::GROUP_META
                    .iter()
                    .find(|m| m.key == k)
                    .map(|m| m.key)
                    .unwrap_or(navreg::GROUP_OTHER),
            };
            (k, g.open)
        })
        .collect()
}

/// **C13 呈现层回归闸**(任务书验收 ①②④;③ 悬停文案在 ui_lib NavWords 侧,
/// description 已按 D41' 裁决取消 —— 词表闸随 UI 侧)。
#[cfg(test)]
mod nav_presentation_tests {
    use super::*;
    use bg_modules::KindTag;

    // 假目录(生产里是 const ENTRY;测试用 const 同型构造,零 IO)
    const FRPC: CatalogEntry = CatalogEntry {
        id: "frpc",
        name_cn: "frp 联调",
        kind: KindTag::Hosted,
        wave: 1,
        // 与真 ENTRY 同值(`frpc/spec.rs:219`)。这条是**新闸抓出来的漂字**
        // (`fake_catalog_mirrors_the_real_registry_word_for_word`):假目录此前一直是空别名,
        // 于是"按 frp / 内网穿透 搜得到"这件事在判据里从来没被覆盖过。
        aliases: &["frp", "frpc", "内网穿透"],
        hidden: false,
        category: "network",
        description: "管理 frp 内网穿透项目、多实例进程与本地版本",
    };
    const FLCLASH: CatalogEntry = CatalogEntry {
        id: "flclash",
        name_cn: "FlClash 代理",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["flclash", "clash", "代理", "pental", "daili"],
        hidden: false,
        category: "network",
        description: "收纳 Clash 系代理客户端 FlClash",
    };
    const AIRSNIP: CatalogEntry = CatalogEntry {
        id: "airsnip",
        name_cn: "AirSnip 截图",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["airsnip", "jietu", "截图", "jieping"],
        hidden: false,
        category: "desktop",
        description: "托管 1 MB 原生截图标注工具 AirSnip",
    };
    const OPENIDEA: CatalogEntry = CatalogEntry {
        id: "openidea",
        name_cn: "OpenIDEA",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["idea", "openidea", "编特"],
        hidden: false,
        category: "developer",
        description: "收纳 OpenIDEA（Rust 内核、IntelliJ 风格 IDE）",
    };
    const NANAZIP: CatalogEntry = CatalogEntry {
        id: "nanazip",
        name_cn: "NanaZip 压缩",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["nanazip", "nana", "压缩", "解压", "归档", "msix"],
        hidden: false,
        // 分组两证同词:hanxi catalog.go:322 Category="desktop" + navigation.ts:211 nanazip:'desktop'。
        // **原先这份假目录写的是 "system",两处上游证据都不支持** —— 2026-12-06 集成 translucenttb
        // 时逐条回查 catalog 才发现(同一个 fixture 里 bcu/rufus 才是 system,两证均同)。
        category: "desktop",
        description: "安装、升级和卸载 NanaZip 官方 stable MSIX 完整版",
    };
    const RUFUS: CatalogEntry = CatalogEntry {
        id: "rufus",
        name_cn: "Rufus 启动盘",
        kind: KindTag::Hosted,
        wave: 1,
        // 与真 ENTRY 同值(`rufus/spec.rs` 的 ENTRY.aliases)——由镜像闸统一补上
        aliases: &["rufus", "usb", "qdongpan", "启动盘", "u盘"],
        hidden: false,
        category: "system",
        // 单源 = hanxi catalog.go:477 按 registry 的裁剪口径预裁(「：」后丢弃);
        // 泵不再截第二次(D32 纪律,判据在 bg-modules/src/registry.rs 的 description 字段 doc)。
        description: "托管 USB 启动盘制作工具 Rufus",
    };
    const BCU: CatalogEntry = CatalogEntry {
        id: "bcu",
        name_cn: "BC 卸载工具",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &[
            "bcu",
            "bcuninstaller",
            "bulk crap uninstaller",
            "卸载",
            "卸载器",
        ],
        hidden: false,
        category: "system",
        // 单源 = hanxi catalog.go:33 按 registry 的裁剪口径预裁(「：」后丢弃);
        // 泵不再截第二次(D32 纪律,判据在 bg-modules/src/registry.rs 的 description 字段 doc)。
        description: "收纳批量卸载工具 Bulk Crap Uninstaller",
    };
    const CCSWITCH: CatalogEntry = CatalogEntry {
        id: "ccswitch",
        name_cn: "CC Switch",
        kind: KindTag::Hosted,
        wave: 1,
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
        // 分组三处同词:hanxi catalog.go:58 + navigation.ts:232 + module.go:45
        category: "developer",
        // 单源 = hanxi catalog.go:57 按 registry 的裁剪口径预裁(「：」后丢弃;
        // 斜杠是原句并列不是分隔符,保留)。
        description: "收纳 Claude Code / Codex 多供应商切换工具 CC Switch",
    };
    const MANGODISK: CatalogEntry = CatalogEntry {
        id: "mangodisk",
        name_cn: "MangoDisk",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["mangodisk", "存储分析", "磁盘清理", "cunchufenxi", "qingli"],
        hidden: false,
        // 分组三证:hanxi catalog.go:275 + navigation.ts:213 + module.go:40 GroupDesktop
        category: "desktop",
        // 单源 = hanxi catalog.go:273 按 registry 的裁剪口径预裁(「：」后是子功能列举,丢弃;
        // 裁完只剩六字 —— 短不是错,判据是"逐字取自原句首段",见 registry.rs 那条形态闸)。
        description: "MangoDisk 原版 GUI",
    };
    const TERMORA: CatalogEntry = CatalogEntry {
        id: "termora",
        name_cn: "Termora 终端",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["termora", "ssh", "sftp", "终端", "zhongduan"],
        hidden: false,
        // 分组两证:hanxi catalog.go:574 + module.go:56
        category: "developer",
        // 单源 = hanxi catalog.go:573 按 registry 的裁剪口径预裁(「：」后丢弃;协议并列是身份,留)
        description: "托管 Termora SSH/Sftp 终端",
    };
    const WINDTERM: CatalogEntry = CatalogEntry {
        id: "windterm",
        name_cn: "WindTerm 终端",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["windterm", "wind", "ssh", "terminal", "zhongduan", "终端"],
        hidden: false,
        // 分组两证:hanxi catalog.go:634 + module.go:56
        category: "developer",
        // 单源 = hanxi catalog.go:633 按 registry 的裁剪口径预裁(同上)
        description: "托管 WindTerm SSH/Sftp/Shell/Telnet/Serial 终端",
    };
    const QUICKLOOK: CatalogEntry = CatalogEntry {
        id: "quicklook",
        name_cn: "QuickLook",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &[
            "quicklook",
            "quick look",
            "空格",
            "空格预览",
            "预览",
            "yulan",
        ],
        hidden: false,
        // 分组两证:hanxi catalog.go:430 + module.go Nav Group(desktop)
        category: "desktop",
        // 单源 = hanxi catalog.go:429 按 registry 的裁剪口径预裁(「：」后丢弃)。
        description: "开源空格秒预览工具 QuickLook",
    };
    const PIIK: CatalogEntry = CatalogEntry {
        id: "piik",
        name_cn: "Piik 屏幕分享",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &[
            "piik",
            "屏幕分享",
            "投屏",
            "pingmu",
            "fenxiang",
            "screen share",
        ],
        hidden: false,
        // 分组单证:hanxi catalog.go:382 category = "network"(服务型也归网络组,
        // 与"无窗即不是一类"无关 —— 组是机主可见的检索面,不是实现形态的镜像)
        category: "network",
        // 单源 = hanxi catalog.go:381 按 registry 的裁剪口径预裁(取最先出现的「：」;
        // 原句有两个「：」,括号内那个不参与)。
        description: "托管 headless 屏幕分享服务器 Piik",
    };
    const TRANSLUCENTTB: CatalogEntry = CatalogEntry {
        id: "translucenttb",
        name_cn: "TranslucentTB 透明栏",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["translucenttb", "ttb", "透明", "任务栏", "透明栏", "msix"],
        hidden: false,
        // 分组三证同词:hanxi catalog.go:587 + navigation.ts:214 + module.go:75(GroupDesktop)
        category: "desktop",
        // 单源 = hanxi catalog.go:585 按 registry 的裁剪口径预裁(「：」后丢弃)
        description: "收纳任务栏透明工具 TranslucentTB",
    };
    const PAPERTODO: CatalogEntry = CatalogEntry {
        id: "papertodo",
        name_cn: "PaperTodo 便签",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &[
            "papertodo",
            "便签",
            "桌面便签",
            "bieqian",
            "note",
            "todo",
            "sticky",
        ],
        hidden: false,
        // 分组单证:hanxi catalog.go:346 category = "efficiency"(与 module.go:68 Nav Group 同组)
        category: "efficiency",
        // 单源 = hanxi catalog.go:345 按 registry 的裁剪口径预裁(「：」后是子功能列举,丢弃)
        description: "托管桌面便签 PaperTodo",
    };
    // ── 自建轨道两家(D57a ①②;kind=Native、无 Spec、无进程面)──
    // 假目录必须**与真注册同形制**,否则"分组不漏件"这条闸只覆盖托管模块(档案 #41:
    // 判据不许寄生在"别人恰好没加"的缝隙里)。
    const SYSINFO: CatalogEntry = CatalogEntry {
        id: "sysinfo",
        // 与真 ENTRY 同值(sysinfo/spec.rs:195 取 hanxi module.go 的 Nav Title「系统信息」;
        // 本 fixture 的展示名一律镜像真 ENTRY —— 两边漂字就是档案 #2,只是这条现在没人验)
        name_cn: "系统信息",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "sysinfo",
            "系统信息",
            "系统档案",
            "软硬件",
            "硬件",
            "cpu",
            "内存",
            "显卡",
            "显示器",
            "磁盘",
            "网卡",
        ],
        hidden: false,
        // 分组三证:hanxi catalog.go:550 + navigation.ts:235 + module.go:49(GroupSystem)
        category: "system",
        description: "本机软硬件静态档案一览",
    };
    const PORTKILL: CatalogEntry = CatalogEntry {
        id: "portkill",
        name_cn: "释放端口",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "portkill",
            "端口",
            "释放端口",
            "端口占用",
            "占用端口",
            "端口查询",
            "port",
        ],
        hidden: false,
        // 分组两证:catalog.go:394 + navigation.ts:203
        category: "system",
        // 登记在案的裁剪偏离(理由见 bg-modules/src/registry.rs 同处注释与 portkill/spec.rs 头注)
        description: "按端口定位占用进程 —— 查询档只读",
    };
    const ENVCHECK: CatalogEntry = CatalogEntry {
        id: "envcheck",
        // 与真 ENTRY 逐字同值(`bg-modules/src/envcheck/spec.rs` 的 ENTRY)
        name_cn: "开发环境检测",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "envcheck",
            "开发环境检测",
            "环境检测",
            "工具链",
            "git",
            "go",
            "node",
            "java",
            "python",
            "dotnet",
            "npm",
            "omp",
        ],
        hidden: false,
        // 分组三证:hanxi catalog.go:129 "system" + navigation.ts:208 + 模块侧 Nav 组表
        category: "system",
        // 登记在案的裁剪偏离(理由见 bg-modules/src/registry.rs 同处注释)
        description: "检测本机开发工具链（含 git 全局配置脱敏查看），查询官网版本",
    };
    const LAN: CatalogEntry = CatalogEntry {
        id: "lan",
        name_cn: "局域网扫描",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "lan",
            "局域网",
            "扫描",
            "网段",
            "subnet",
            "设备发现",
            "在线设备",
            "arp",
            "ping",
            "lan-scan",
        ],
        hidden: false,
        // 分组:hanxi catalog.go:249 Category + navigation.ts 同词
        category: "network",
        // 整句照录(无「。/；/：」可裁),理由见 bg-modules/src/registry.rs 同处注释
        description: "扫描局域网在线设备、备注设备信息并快速复制 IP",
    };
    const PUBLICIP: CatalogEntry = CatalogEntry {
        id: "publicip",
        name_cn: "IP 查看",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "publicip", "公网", "公网IP", "出口IP", "外网IP", "IP查看", "ip", "egress",
        ],
        hidden: false,
        category: "network",
        // 登记在案的裁剪偏离(原句在 `publicip/spec.rs` 的 DECL.description_full)
        description: "查看公网 IPv4/IPv6 —— 多源出口诊断，逐源报告不合并",
    };
    const WIFI: CatalogEntry = CatalogEntry {
        id: "wifi",
        // 与真 ENTRY 逐字同值(`bg-modules/src/wifi/spec.rs` 的 ENTRY;名字与说明都取 hanxi 原句)
        name_cn: "WiFi 密码",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "wifi",
            "wlan",
            "无线",
            "无线网络",
            "WiFi 密码",
            "wifi密码",
            "已保存网络",
            "wlan密码",
        ],
        hidden: false,
        // 分组两证:hanxi catalog.go 的 Category + navigation.ts 的组表(自建条目与托管条目同组混排)
        category: "network",
        description: "查看本机已保存的 Wi-Fi 网络明文密码",
    };
    const WSL: CatalogEntry = CatalogEntry {
        id: "wsl",
        // 与真 ENTRY 逐字同值(`bg-modules/src/wsl/spec.rs` 的 ENTRY;名字取 hanxi catalog.go:644)
        name_cn: "WSL2",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "wsl",
            "wsl2",
            "子系统",
            "linux",
            "发行版",
            "WSL 发行版",
            "虚拟机平台",
            "debian",
            "ubuntu",
        ],
        hidden: false,
        // 分组证据:hanxi catalog.go:646 Category = "developer"
        category: "developer",
        // 登记在案的裁剪偏离(整句是旧仓全功能面,首片只批列表+启停;理由见 registry.rs 同处)
        description: "Windows Subsystem for Linux —— 本家仅列表与启停(首片)",
    };
    const PORTSCAN: CatalogEntry = CatalogEntry {
        id: "portscan",
        // 与真 ENTRY 逐字同值(`bg-modules/src/portscan/spec.rs` 的 ENTRY;名字取 hanxi catalog.go:404)
        name_cn: "网络测试",
        kind: KindTag::Native,
        wave: 1,
        aliases: &[
            "portscan",
            "网络测试",
            "端口扫描",
            "扫描",
            "banner",
            "指纹",
            "代理",
            "连通性",
            "出口",
            "tcp",
        ],
        hidden: false,
        // 分组证据:hanxi catalog.go:406 "network"(与 lan/publicip/portkill/wifi 同组)
        category: "network",
        // 整句照录(无「。/；/：」可裁,"不含 Nmap"是限定语不是尾部附注),理由见 registry.rs 同处
        description:
            "高并发多端口扫描与自研轻量 Banner / HTTP 服务指纹（不含 Nmap），另含代理连通性测试",
    };
    const CROSSDESK: CatalogEntry = CatalogEntry {
        id: "crossdesk",
        // 与真 ENTRY 逐字同值(`bg-modules/src/crossdesk/spec.rs` 的 ENTRY)——由镜像闸钉着
        name_cn: "CrossDesk 远程桌面",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["crossdesk", "远程桌面", "yuancheng", "remote", "desktop"],
        hidden: false,
        // 分组证据:hanxi 零命中本家 ⇒ 取 rustdesk 同族(rustdesk 在 catalog.go 归 network);
        // 取材口径的登记偏离见 `bg-modules/src/registry.rs` 的 description 抽样处
        category: "network",
        description: "一款支持 Web 客户端访问的轻量级跨平台远程桌面软件",
    };
    const PICLITE: CatalogEntry = CatalogEntry {
        id: "piclite",
        // 与真 ENTRY 逐字同值(bg-modules/src/piclite/spec.rs 的 ENTRY)
        name_cn: "PicLite 图轻",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &["piclite", "图轻", "压图", "图片压缩", "gif"],
        hidden: false,
        // 分组三证:hanxi catalog.go:370 + navigation.ts:229 + piclite/module.go 的 Nav Group;
        // 本家是 media 组**首家**(此前该组空,组位在 GROUP_META 早就备好)
        category: "media",
        // 单源 = hanxi catalog.go:369 按 registry 的裁剪口径预裁(「：」后丢弃;斜杠并列留)
        description: "本地优先图片/GIF 压缩工具 PicLite 图轻",
    };
    const RECORDLY: CatalogEntry = CatalogEntry {
        id: "recordly",
        // 与真 ENTRY 逐字同值(bg-modules/src/recordly/spec.rs 的 ENTRY;名字两证
        // hanxi catalog.go:464 与 module.go:42 同值「Recordly」,Nav Title「Recordly 录屏」是导航面另一档)
        name_cn: "Recordly",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &[
            "recordly",
            "录屏",
            "luping",
            "录制",
            "screen record",
            "screencast",
        ],
        hidden: false,
        // 分组两证:hanxi catalog.go:467 "media" + module.go:60 Nav GroupMedia(在册第二家)
        category: "media",
        // 按「：」裁到前段(其后是子功能列举,整段丢弃;口径见 registry.rs 同处)
        description: "托管开源录屏工具 Recordly",
    };
    const GUOHEVIEW: CatalogEntry = CatalogEntry {
        id: "guoheview",
        // 与真 ENTRY 逐字同值(bg-modules/src/guoheview/spec.rs 的 ENTRY;两证 catalog.go:200 +
        // module.go:54 同值「果核看图」)
        name_cn: "果核看图",
        kind: KindTag::Hosted,
        wave: 1,
        // 首词恒为 id;MagicView 是**历史名**(module.go:1 包注「原 MagicView」),机主可能按旧名搜
        aliases: &[
            "guoheview",
            "magicview",
            "果核看图",
            "果核",
            "看图",
            "guohe",
            "kantu",
            "图片查看器",
        ],
        hidden: false,
        // 组归属两证:hanxi catalog.go:202 "desktop" + module.go:65 Nav GroupDesktop
        category: "desktop",
        // 按「：」裁到前段(长句只有一个分隔符,其后子功能列举整段丢弃;理由见 registry.rs 同处)
        description: "果核看图 GuoheView 极速 RAW 图片查看器",
    };
    const BILI23: CatalogEntry = CatalogEntry {
        id: "bili23",
        // 与真 ENTRY 逐字同值(bg-modules/src/bili23/spec.rs 的 ENTRY;名字 catalog.go:44)
        name_cn: "Bili23 Downloader",
        kind: KindTag::Hosted,
        wave: 1,
        // 首词恒为 id;用途词与口语词是百工自造(hanxi 无别名表),不含厂商机制词
        aliases: &[
            "bili23",
            "Bili23 Downloader",
            "B站",
            "bilibili",
            "视频下载",
            "下视频",
            "弹幕",
        ],
        hidden: false,
        // 分组三证:hanxi catalog.go:46 "media" + module.go:59 Nav GroupMedia + navigation.ts:230
        category: "media",
        // 按「：」裁到首段(其后是机制列举);裁的另一层作用:百工不内嵌下载、不代做下载,
        // 照抄整句会被读成"这里能下视频"(理由见 registry.rs 同处)
        description: "收纳开源 B 站视频下载器 Bili23 Downloader",
    };
    const MARKERON: CatalogEntry = CatalogEntry {
        id: "markeron",
        // 与真 ENTRY 逐字同值(bg-modules/src/markeron/spec.rs 的 ENTRY;名字两证
        // hanxi catalog.go:284 与 module.go:33 同值「MarkerOn 标注」)
        name_cn: "MarkerOn 标注",
        kind: KindTag::Hosted,
        wave: 1,
        // 别名是**百工自造**(hanxi 无 MODULE_ALIASES 表;同先例 piclite/crossdesk)
        aliases: &[
            "markeron",
            "标注",
            "批注",
            "屏幕标注",
            "biaozhu",
            "annotate",
        ],
        hidden: false,
        // 分组两证:hanxi catalog.go:286 "desktop" + navigation.ts:210 同词
        category: "desktop",
        // 按「：」裁到首段;这层裁剪还挡掉一件事:原句后半带"标注开关/快捷键"一类动作面,
        // 而本家那颗钮今天 Unwired ⇒ 照抄就等于宣称屏上能切(理由见 registry.rs 同处)
        description: "收纳屏幕标注工具 MarkerOn",
    };
    const HEUKMS: CatalogEntry = CatalogEntry {
        id: "heukms",
        // 与真 ENTRY 逐字同值(`bg-modules/src/heukms/spec.rs::ENTRY`,字段取自 facts:
        // NAME_CN=catalog.go:212、CATEGORY=catalog.go:214+module.go:65 两证、
        // CATALOG_DESCRIPTION_CUT=catalog.go:213 按「：」裁到前段)
        name_cn: "HEU KMS Activator",
        kind: KindTag::Hosted,
        wave: 1,
        aliases: &[
            "heukms",
            "HEU KMS Activator",
            "heu",
            "kms",
            "zbezj",
            "激活工具",
            "jihuo",
        ],
        // 默认隐藏(D6),消费点 = build_nav_groups 的 hidden 档 ⇒ 落"其它"桶
        hidden: true,
        category: "system",
        description: "托管 HEU KMS 激活工具",
    };
    const TOYS: CatalogEntry = CatalogEntry {
        id: "toymod",
        name_cn: "未登记分类",
        kind: KindTag::Native,
        wave: 2,
        aliases: &[],
        hidden: false,
        category: "toys",
        description: "玩具",
    };
    fn full() -> Vec<&'static CatalogEntry> {
        vec![
            &FRPC,
            &FLCLASH,
            &AIRSNIP,
            &OPENIDEA,
            &NANAZIP,
            &RUFUS,
            &BCU,
            &CCSWITCH,
            &MANGODISK,
            &TERMORA,
            &TRANSLUCENTTB,
            &WINDTERM,
            &QUICKLOOK,
            &PIIK,
            &PAPERTODO,
            &SYSINFO,
            &PORTKILL,
            &PICLITE,
            &CROSSDESK,
            &WIFI,
            &LAN,
            &PUBLICIP,
            &ENVCHECK,
            &WSL,
            &PORTSCAN,
            &RECORDLY,
            &GUOHEVIEW,
            &MARKERON,
            &BILI23,
            &HEUKMS,
            &TOYS,
        ]
    }
    fn item(id: &str, status: &str) -> UiNavItem {
        UiNavItem {
            id: id.into(),
            name: id.into(),
            status: status.into(),
            has_update: false,
            icon: ICON_GENERIC.into(),
            description: "".into(),
            // N9 尾 `rt:` 运行期像素档:测试里的行一律不走像素档(缓存空 = 矢量回落),
            // 字段必须显式给,免得以后有人拿默认值当"已经测过图标链"。
            runtime_icon: Default::default(),
            has_runtime_icon: false,
        }
    }

    /// **闸①(N8 折叠记忆)**:无记忆名单 = 全折叠;写过后重启(再 load 名单回灌)
    /// = 只有点名的组在场展开。钉住的失败模式:把「默认展开第一组」写进装配根
    /// (机主要的是记住,不是猜)、名单键漂成下标(嵌套模型下必漂)、坏档清不掉。
    #[test]
    fn fold_memory_no_default_and_rehydrate() {
        let g = build_nav_groups(&full(), &[]);
        assert!(g.iter().all(|x| !x.open), "无记忆必须全折叠(D30)");

        let g2 = build_nav_groups(&full(), &["network".to_string()]);
        let pat = nav_open_pattern(&g2);
        assert_eq!(pat.iter().filter(|(_, o)| *o).count(), 1);
        assert_eq!(pat[0], ("network", true), "记住的是被点名的组,不是首个");

        // 「其它」组同样在记忆名单里(键 = other;组 key 全程参与,零下标)
        let g3 = build_nav_groups(&full(), &["other".to_string(), "media".to_string()]);
        let pat = nav_open_pattern(&g3);
        assert_eq!(
            pat,
            vec![
                ("network", false),
                ("system", false),
                ("desktop", false),
                ("efficiency", false),
                ("media", true),
                ("developer", false),
                ("other", true),
            ]
        );
    }

    /// **闸②(N8 组内排序)**:已装/在跑置顶、未装沉底,用假状态表钉死。
    /// 钉住的失败模式:排序输入被挪回 UI 侧另算(§8.6 判据单源)、unknown 抢占
    /// 置顶(拿不准的东西占第一眼位置)、同档乱序(每轮重排会抖)。
    #[test]
    fn group_sort_running_first_absent_last() {
        let mut items = vec![
            item("z-absent", "absent"),
            item("a-run", "running"),
            item("m-stop", "stopped"),
            item("b-ext", "external"),
            item("u-unk", "unknown"),
            item("n-unm", "unmanaged"),
        ];
        nav_sort(&mut items);
        let order: Vec<String> = items.iter().map(|i| i.id.to_string()).collect();
        assert_eq!(
            order,
            ["a-run", "b-ext", "m-stop", "n-unm", "z-absent", "u-unk"]
        );
        // 同档按 id 定序(稳定 = 断言钉得住,泵每拍重排也不抖)
        let mut tie = vec![item("bbb", "absent"), item("aaa", "absent")];
        nav_sort(&mut tie);
        assert_eq!(
            (tie[0].id.to_string(), tie[1].id.to_string()),
            ("aaa".into(), "bbb".into())
        );
        // 建组即有序:目录 id 序经排序后仍是档位 → id 的字典序账。
        let g = build_nav_groups(&full(), &[]);
        let net = g.iter().find(|x| x.key == "network").unwrap();
        // 成员数**派生自假目录**,不写死数字 —— 写死的那版今晚被 piik 进组打红一次,
        // 而这条断言的本意是"分组没有漏件/多件",不是"网络组恰好两家"。
        let expected = full()
            .iter()
            .filter(|e| e.category == "network" && !e.hidden)
            .count();
        assert!(
            expected >= 3,
            "假目录里 network 组少于三家 = 这条闸退化成永真,换派生判据前先补样本"
        );
        assert_eq!(
            net.items.row_count(),
            expected,
            "网络组成员数必须等于假目录里 category=network 的条数"
        );
    }

    /// **N8 分组与「其它」段**:六组固定在场(空组计数 0 也显 —— 藏空组 = 栏位数
    /// 撒谎);组中文题来自 registry 单源(UI 不硬编);hidden 归「其它」置尾,
    /// 未知 category 同兜;无 hidden/未知项时「其它」整段缺席(不留空壳组)。
    #[test]
    fn six_fixed_groups_other_last_membership() {
        let g = build_nav_groups(&full(), &[]);
        let keys: Vec<String> = g.iter().map(|x| x.key.to_string()).collect();
        assert_eq!(
            keys,
            [
                "network",
                "system",
                "desktop",
                "efficiency",
                "media",
                "developer",
                "other"
            ]
        );
        assert_eq!(
            g[0].title, "网络与传输",
            "组题单源 = registry::GROUP_META(hanxi 逐字)"
        );
        let by = |k: &str| -> Vec<String> {
            g.iter()
                .find(|x| x.key == k)
                .map(|x| x.items.iter().map(|i| i.id.to_string()).collect())
                .unwrap_or_default()
        };
        assert_eq!(
            by("network"),
            [
                "crossdesk",
                "flclash",
                "frpc",
                "lan",
                "piik",
                "portscan",
                "publicip",
                "wifi"
            ],
            "同组按 id 字典序;piik 是 headless 服务但归网络组(catalog.go:382 单证)"
        );
        assert_eq!(
            by("system"),
            ["bcu", "envcheck", "portkill", "rufus", "sysinfo"],
            "system 组两证同词(catalog.go:34/478 + navigation.ts:204/207;自建两家 sysinfo/portkill \n            按 catalog.go:550/394 也归 system ⇒ 自建条目与托管条目同组混排,组是检索面不是形态镜像);hidden 不进六组"
        );
        assert_eq!(
            by("desktop"),
            [
                "airsnip",
                "guoheview",
                "mangodisk",
                "markeron",
                "nanazip",
                "quicklook",
                "translucenttb"
            ],
            "同组按 id 字典序(nav_sort 实证),加一家不用改顺序;两家包渠道形态都归 desktop(两证)"
        );
        assert_eq!(
            by("developer"),
            ["ccswitch", "openidea", "termora", "windterm", "wsl"]
        );
        assert_eq!(
            by("efficiency"),
            ["papertodo"],
            "效率办公组首家(catalog.go:346);此前这里是空组 —— 空组仍须在场且计数 0,那条判据不变"
        );
        assert_eq!(
            by("media"),
            ["bili23", "piclite", "recordly"],
            "同组按 id 字典序;piclite 是首家(此前空组),recordly 第二家(catalog.go:467 + module.go:60 两证)"
        );
        let mut other = by("other");
        other.sort();
        assert_eq!(other, ["heukms", "toymod"], "其它 = hidden + 未知 category");
        // 六组计数之和 + 其它 = 目录数(一条都不丢、一条都不双计)
        let counted: usize = g.iter().map(|x| x.items.row_count()).sum();
        assert_eq!(counted, full().len());

        let plain = build_nav_groups(&[&FRPC, &AIRSNIP], &[]);
        assert_eq!(plain.len(), 6, "无 hidden/未知分类 → 不给空的「其它」壳");
    }

    /// **闸④(N9 图标三轨口径 + 真图标在场)**(D31 原文):
    /// ① 在册且非红线的四个模块必须命中**真图标**(`app:<id>`,NavPhotos 有像素)——
    ///    拿空轨/generic 冒充在册就是这条要红的;
    /// ② 红线名单(openidea/rammap/recordly/heukms)解析值**永不是 app: 轨**,
    ///    openidea 走 rt: 声明回落 → 未在册矢量 → generic;
    /// ③ 任何 id 解析非空(「缺图就空白」静默不存在),组头同样收口 generic。
    #[test]
    fn icon_tracks_resolve_and_never_blank() {
        // ① 入库轨四张:值面必须就是 app:<id>(UI 的 NavPhotos 命中同一串)
        for id in ["frpc", "airsnip", "flclash", "nanazip"] {
            assert_eq!(
                nav_icon(id),
                format!("app:{id}"),
                "在册非红线模块必须出真图标"
            );
        }
        // ② 红线族:永不 app: 轨;openidea = rt: 声明回落 → i:code
        //   (2026-12-06 组头六枚收编后,`code` 已在放行名单里,这一档不再折成 generic;
        //    与开发者工具组头共用同一枚正是回落本意,不是碰撞 —— 判据 registry :190)
        assert_eq!(nav_icon("openidea"), "code");
        for redline in ["rammap", "recordly", "heukms"] {
            assert!(!nav_icon(redline).starts_with("app:"), "{redline} 不许入库");
            assert_eq!(nav_icon(redline), ICON_GENERIC);
        }
        // ③ 未登记 id 也在轨上,一律 generic 非空
        assert_eq!(nav_icon("whoever"), ICON_GENERIC);
        // 在册名直放(固定件五枚 + 既有档)
        for n in ["workbench", "settings", "logs", "about", "toolbox"] {
            assert_eq!(resolve_icon_track(&format!("i:{n}")), n);
        }
        // 组头:hanxi 六枚矢量名 2026-12-06 已收编进图柄池 → 逐名原样放行,
        // 不再折成 generic。名单漂一个字这里就红(单源在 GROUP_META.icon)。
        for meta in navreg::GROUP_META {
            assert_eq!(
                group_icon(meta.icon),
                meta.icon,
                "组 {} 的图标口径",
                meta.key
            );
        }
        assert_eq!(group_icon(navreg::GROUP_OTHER), ICON_GENERIC);
        // 形状留位:三轨口径下任何轨值解析出的 icon 永不为空串
        let tracks = ["app:nope", "rt:x|i:nope", "rt:noPipe", "i:", "", "box"];
        for t in tracks {
            assert!(!resolve_icon_track(t).is_empty(), "轨值 {t:?} 解析成了空白");
        }
        // 入库清单与红线名单互斥(哪天有人往 ICON_STORED 塞红线家,这条直接红)
        assert_eq!(
            ICON_STORED,
            ["frpc", "airsnip", "flclash", "nanazip"].as_slice()
        );
        for redline in ["openidea", "rammap", "recordly", "heukms"] {
            assert!(!ICON_STORED.contains(&redline), "{redline} 按 D31 永不入库");
        }
        // 三处清单对账:ICON_STORED ⊂ NavPhotos.has() 臂(app-icons.slint,集成闸在 ui_lib
        // c13_nav_presentation_gates 逐名验 photo 尺寸>0);这里钉 registry 轨值一侧
        for id in ICON_STORED {
            assert_eq!(
                navreg::icon_track(id),
                format!("app:{id}"),
                "registry 轨值与入库表漂了"
            );
        }
        // 已注册的全部 id:解析值非空(注册表一侧的「不空白」总账)
        let ids = navreg_registry_ids();
        assert!(ids.iter().all(|id| !nav_icon(id).is_empty()));
    }

    /// 假目录 + 真注册表混合的 id 集(断言「注册表里每个 id 都有轨值且非空」)。
    fn navreg_registry_ids() -> Vec<String> {
        bg_modules::Registry::from_inventory()
            .catalog()
            .into_iter()
            .map(|e| e.id.to_string())
            .collect()
    }

    /// **N8 自动展开判据闸**(机主 2026-12-05 经主会话点名要钉的不变量):
    /// 选中模块所在组 = 且仅是 `module_group_key` 的那一个 —— 泵 `open` 臂
    /// 只准展开它;首页/设置页(无选中)不调这条定位器,任何组都不动。
    /// 钉住的失败模式:自动展开取错组(取了首组/取了别的组)、一个模块出现在
    /// 两个组里(双计)、hidden 模块的所在组与装桶判据漂成两份(档案 #2)。
    #[test]
    fn selected_module_group_is_unique_and_matches_membership() {
        let g = build_nav_groups(&full(), &[]);
        for e in full() {
            let key = module_group_key(e.category, e.hidden);
            let hits: Vec<String> = g
                .iter()
                .filter(|x| x.items.iter().any(|i| i.id == e.id))
                .map(|x| x.key.to_string())
                .collect();
            assert_eq!(
                hits,
                vec![key.to_string()],
                "{} 的所在组必须唯一且等于成员判据",
                e.id
            );
        }
        // hidden 的所在组 = other,绝不落进六组(装桶与定位器同一口径)
        assert_eq!(module_group_key("system", true), navreg::GROUP_OTHER);
        assert_eq!(module_group_key("developer", false), "developer");
        assert_eq!(module_group_key("toys", false), navreg::GROUP_OTHER);
    }

    /// **N4 闸:「常用与最近」名单 → 行模型**。钉住的失败模式:
    /// MRU 顺序被目录序顶掉(分区就该念"最近")、名单里的陌生 id 渲成空壳行
    /// (拿视图当存在性证明)、分区行图标/说明与组内行不同源(两处徽标漂移)。
    #[test]
    fn recent_items_follow_mru_and_drop_unknown() {
        let ids = || vec!["frpc".to_string(), "airsnip".to_string()];
        let r = recent_items(&full(), &ids());
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].id, "frpc", "顺序 = MRU 序(最近在前)");
        assert_eq!(r[1].id, "airsnip");
        // 与组内行同源:图标/说明 = 同一解析函数产物
        assert_eq!(r[0].icon, nav_icon("frpc"));
        assert!(!r[0].description.is_empty());
        // 陌生 id(卸载残留/坏档)整行丢弃,不给空壳
        let mut dirty = ids();
        dirty.push("ghost".to_string());
        let r2 = recent_items(&full(), &dirty);
        assert_eq!(r2.len(), 2);
        assert!(r2.iter().all(|x| x.id != "ghost"));
        // 空名单 = 空表(UI 侧整段不实例化)
        assert_eq!(recent_items(&full(), &[]).len(), 0);
    }

    /// N9 建组时 icon 字段的值面:逐行下发解析值(不是轨值,也不是空)。
    #[test]
    fn built_items_carry_resolved_icons() {
        let g = build_nav_groups(&full(), &[]);
        // N8 尾巴(2026-12-06 收编):组头图标不再是通用盒 —— 逐组必须等于解析值,
        // 且六枚真名一律不折回 generic。名单对 `GROUP_META` 单源查,不在这里抄第二份。
        for x in &g {
            let want = navreg::GROUP_META
                .iter()
                .find(|m| m.key == x.key.as_str())
                .map(|m| group_icon(m.icon));
            if let Some(want) = want {
                assert_eq!(
                    x.icon.as_str(),
                    want.as_str(),
                    "组 {} 表头图标必须 = 解析值",
                    x.key
                );
                assert_ne!(
                    x.icon.as_str(),
                    ICON_GENERIC,
                    "组 {} 已收编,不该再是通用盒",
                    x.key
                );
            }
            assert!(!x.icon.is_empty(), "组 {} 表头图标空白", x.key);
            for it in x.items.iter() {
                assert!(!it.icon.is_empty(), "{} 行图标空白", it.id);
                assert!(!it.description.is_empty(), "{} 悬停说明空壳", it.id);
                let want = nav_icon(&it.id);
                assert_eq!(it.icon, want.as_str(), "行图标必须 = nav_icon 解析值");
                assert_eq!(it.status, "absent", "seed 初值与旧 seed_catalog 同档");
            }
        }
        // 真图标在场(不许整轨 generic 冒充「做过 N9」):app: 前缀的行 = 有像素的入库档
        let stored = g
            .iter()
            .flat_map(|x| x.items.iter())
            .filter(|it| it.icon.starts_with("app:"))
            .count();
        assert_eq!(stored, ICON_STORED.len(), "入库轨命中数必须等于入库清长度");
    }

    /// 假目录里**允许**存在、但真注册表还没有的条目(提前测分组/导航面的计划项)。
    /// 加一家真模块进来时,它必须从这个名单消失(否则下面那条闸会报"两边共同覆盖太少")。
    const FAKE_ONLY: &[&str] = &["toymod"];

    #[test]
    fn fake_catalog_mirrors_the_real_registry_word_for_word() {
        // 假目录是**测试替身**,替的是真注册表:展示名/说明/分组/形态/别名/隐藏位必须逐字同值。
        // 今晚两次靠人肉发现漂字(sysinfo 的展示名、piclite 的行号),所以这条从"人核对"升级成闸。
        // 只比**两边都在场**的那些:假目录刻意不含全部在册模块(它测的是分组与导航面),
        // 但反过来不许成立 —— 假目录里出现一个真注册表没有的 id,就是替身造了个假模块。
        let reg = bg_modules::Registry::from_inventory();
        let real: std::collections::HashMap<&str, &bg_modules::CatalogEntry> =
            reg.catalog().into_iter().map(|e| (e.id, e)).collect();
        let mut compared = 0usize;
        for fake in full() {
            let Some(r) = real.get(fake.id) else {
                // 假目录允许带**没在册**的条目(它要提前测分组与导航面),但那份名单必须是
                // 显式、有限、写死的 —— 否则"造一个假模块"就变成静默的常态。
                assert!(
                    FAKE_ONLY.contains(&fake.id),
                    "假目录条目 “{}” 既不在真注册表、也不在点名认可的未在册名单里 \
                     ⇒ 分组/导航判据在测一个没人承认的模块",
                    fake.id
                );
                continue;
            };
            compared += 1;
            assert_eq!(fake.name_cn, r.name_cn, "{} 的展示名漂了", fake.id);
            assert_eq!(
                fake.description, r.description,
                "{} 的一句话说明漂了",
                fake.id
            );
            assert_eq!(fake.category, r.category, "{} 的分组漂了", fake.id);
            assert_eq!(fake.aliases, r.aliases, "{} 的搜索别名漂了", fake.id);
            assert_eq!(fake.hidden, r.hidden, "{} 的隐藏位漂了", fake.id);
            assert_eq!(fake.wave, r.wave, "{} 的批次号漂了", fake.id);
            let _ = &fake.kind;
        }
        assert!(
            compared >= 15,
            "两边共同覆盖的条目太少(拿到 {compared}),这条闸会空转"
        );
    }
}
