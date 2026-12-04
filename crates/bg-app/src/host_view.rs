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
pub const BAND_SLOTS: &[(&str, &str)] = &[
    ("open_dir", "band_install"),
    ("open_config_dir", "band_data"),
    ("create_shortcut", "band_shortcut"),
    ("open_repo", "band_repo"),
];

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
/// 见 [`BAND_SLOTS`])、`"row"`(版本行内,`ActionScope::Version`)、`"toolbar"`(工具条)。
/// 先查字段带表再查作用面:字段带的四颗钮都是"作用于模块"的,但它们的**位置**由表定,
/// 不该同时出现在工具条上(重复入口 = 两套摆位)。
pub fn action_slot(a: &bg_artifact::spec::ToolAction) -> &'static str {
    if let Some((_, slot)) = BAND_SLOTS.iter().find(|(id, _)| *id == a.id.as_str()) {
        return slot;
    }
    match a.scope {
        bg_artifact::spec::ActionScope::Version => "row",
        bg_artifact::spec::ActionScope::Module => "toolbar",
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
/// - `title_for`:`[状态, 话术]` 有序对数组,分态钮面话术(hanxi 适配器 `titleFor(state)`
///   闭包的数据化,airsnip.ts:29,49-66 实证)。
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
/// `hanxi/internal/modules/frpc/service.go:53` + `settings/paths.go:264`)。
/// 任一记号展不开(如 APPDATA 未设)、展开后仍残留 `%…%`、或原文为空 →
/// 整键 null:「打开配置目录」钮按 §2.2"空不渲染"隐藏,
/// **不得拿半截路径撞 explorer**(T-C 引 `hanxi airsnip/instance/config.go:39-41` 同纪律;
/// 本仓 `OpenDataDir` 也只传存在的目录,见 bootstrap.rs Command::OpenDataDir 注释)。
pub(crate) fn expand_config_dir(raw: Option<&str>, data_root: &std::path::Path) -> Value {
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Value::Null;
    };
    let appdata = std::env::var("APPDATA").ok();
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

#[cfg(test)]
mod tests {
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
        // flclash 的唯一一个动作 import_local 能力位是 Unwired(2026-12-04 与 airsnip 同档,
        // hanxi service.go:336-344 的同步回执在 BG 侧还没有实现)→ **整条下发列表为空**。
        // 这条断言同时证明能力位不是"airsnip 专用黑名单":换个模块,同一条判据照样挡。
        let cap = capabilities(bg_modules::flclash::spec(), root);
        assert!(
            !cap["actions"]
                .as_array()
                .expect("actions 必须是数组")
                .iter()
                .any(|a| a["id"] == "import_local"),
            "未接线的 flclash import_local 不得下发:{}",
            cap["actions"]
        );
        assert!(
            bg_modules::flclash::spec()
                .actions
                .iter()
                .any(|a| a.id == "import_local"),
            "flclash 仍在**声明面**留着这条动作(它是 hanxi 已有的服务面,台账不许丢)"
        );
        // airsnip:shot = WindowAppears 且带分态话术(airsnip.ts:49-56 数据化)
        let cap = capabilities(gh_spec(), root);
        let shot = cap["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "shot")
            .expect("airsnip 应有 shot 动作");
        assert_eq!(shot["proof_class"], "WindowAppears");
        assert_eq!(shot["phrase"], "已投递(等待目标窗出现确认)");
        assert!(
            shot["title_for"].as_array().is_some_and(|v| !v.is_empty()),
            "airsnip shot 的分态话术不该在装配根被丢掉"
        );
        let pair = &shot["title_for"][0];
        assert!(
            pair[0].is_string() && pair[1].is_string(),
            "title_for 必须是 [状态, 话术] 对: {pair}"
        );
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
    #[test]
    fn capabilities_publish_only_serviceable_actions() {
        let spec = bg_modules::airsnip::spec();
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
            "airsnip 未接线的动作必须逐条可枚举(改成 Wired 前先补 handler)"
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
            "pin",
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
}
