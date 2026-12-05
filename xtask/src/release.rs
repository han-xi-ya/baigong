//! `cargo xtask release --check` —— 发布链(T25)的**检查面**:只读、只报、不发布。
//!
//! 为什么单独一条命令而不并进 `cargo xtask check`:这条要看 GitHub(只读)、看 git
//! (只读)、看 release 产物在不在 —— 全是"取决于环境"的事实。`check` 是离线全绿的东西,
//! 把这些塞进去等于给闸门加了个随机红源(与 `perf` 同一条道理,见 `perf.rs` 头注)。
//!
//! 四条纪律:
//! 1. **一个发布动作都不做**:不打 tag、不 push、不建 Release、不改版本号、不上传任何东西。
//!    命令面只认 `--check`,裸调用 `cargo xtask release` 直接拒(误触 = 机主以为发了)。
//! 2. **不抄第二份事实**:仓库地址、资产名形制、tag 形制三条常量一律从
//!    `crates/bg-app/src/selfupdate.rs` 的源码文本**读**出来(那边才是单源,见其红线 4);
//!    这里一个仓库字面量、一个资产名都不写。
//! 3. **测不到就说测不到**:产物不在、离线、无 curl、还没打过 tag —— 一律记 `未测`,
//!    末行点名"未测不算通过"。绝不把"没查"折算成"查过且没问题"(档案 #17/#18 同族病)。
//! 4. **perf 默认不跑**:那条要真起 release 产物,而 release 档与机主开着的百工**共用单实例
//!    互斥体** —— 撞上就是误判(起不来=红)兼干扰机主。默认记未测,要跑得显式 `--with-perf`。

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{gate, perf};

/// 每轮只读对照的 release 条数上限(GitHub `per_page`)。**单源就在这儿**,
/// 文档侧由 `facts` 闸对表(键 `release-probe-releases`)。
/// 为什么要有上限也为什么要钉:形制对照看的是"最近发的那几条",拉全量既慢又会被限流;
/// 100 条 ≫ 实际发过的条数,超了就说"只看了最近 100 条",不假装看全。
pub const RELEASES_PROBE: u64 = 100;

/// 占位版号:从没真发过版的工程就是这个号。它出现在产物上 = 这条发布链没被真发布验证过。
const PLACEHOLDER_VERSION: &str = "0.0.1";

/// 形制模板里代表版本号的那个占位符(与 `selfupdate::VERSION_SLOT` 同值;这里读不到那个
/// crate,所以逐字从 selfupdate.rs 的源码里把它抠出来,这个字面量只是**检索键**)。
const VERSION_SLOT: &str = "{version}";

/// 一条检查的结论。三档,**互不折算**:`Unmeasured` 尤其不许当 `Ok` 用。
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// 查过了,事实站在"可以发"这一边
    Ok,
    /// 查过了,事实就是缺口(修它才能发)
    Gap,
    /// 这次没查到 / 查不了:说清为什么,并且**不算通过**
    Unmeasured,
}

#[derive(Debug, Clone)]
struct Item {
    name: &'static str,
    state: State,
    detail: String,
}

impl Item {
    fn ok(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            state: State::Ok,
            detail: detail.into(),
        }
    }
    fn gap(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            state: State::Gap,
            detail: detail.into(),
        }
    }
    fn unmeasured(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            state: State::Unmeasured,
            detail: detail.into(),
        }
    }
}

/// 命令面。`args` 是 `release` 之后的参数。
pub fn run(args: &[String]) -> i32 {
    let mut check = false;
    let mut with_perf = false;
    let mut offline = false;
    for a in args {
        match a.as_str() {
            "--check" => check = true,
            "--with-perf" => with_perf = true,
            "--offline" => offline = true,
            other => {
                eprintln!("release: 不认的参数 `{other}`");
                return usage();
            }
        }
    }
    if !check {
        eprintln!(
            "release: 这条命令**只检查、不发布**。要检查请写 `cargo xtask release --check`。"
        );
        return usage();
    }

    let root = workspace_root();
    println!("cargo xtask release --check —— 发布链检查面(零发布动作)");
    println!(
        "本轮口径:远端只读对照 {} / perf 预算 {}(gate(size)、perf 自己那行输出照旧夹在下面)",
        if offline {
            "按 --offline **跳过**"
        } else {
            "联网读 GitHub(只 GET,不写)"
        },
        if with_perf {
            "要跑(真起 release 产物)"
        } else {
            "**默认不跑**"
        }
    );
    let items = collect(&root, with_perf, offline);
    println!("\n逐项结论:");
    for it in &items {
        let mark = match it.state {
            State::Ok => "[通过]",
            State::Gap => "[红]  ",
            State::Unmeasured => "[未测]",
        };
        println!("  {mark} {} —— {}", it.name, it.detail);
    }
    let (passed, gaps, unknown) = tally(&items);
    match (gaps, unknown) {
        (0, 0) => {
            println!("release --check: ALL OK({passed} 项全过,可以交给机主手工发布)",);
            0
        }
        _ => {
            println!(
                "release --check: {passed} 项通过 / {gaps} 项红 / {unknown} 项未测(共 {} 项)",
                items.len()
            );
            if gaps > 0 {
                println!("  红项是真缺口:按上面每条的点名修完再发。");
            }
            if unknown > 0 {
                let names: Vec<&str> = names_of(&items, State::Unmeasured);
                println!("  未测清单(没查成 = **不算通过**):{}", names.join("、"));
                if offline {
                    println!(
                        "    其中远端那几条是 `--offline` 主动跳过的:去掉它联网读一次才算查过。"
                    );
                }
                if !with_perf {
                    println!(
                        "    「perf 预算(空闲常驻)」是默认不跑(那条要与机主实例抢互斥体):加 `--with-perf` 跑一次才算查过。"
                    );
                }
                println!("  未测不许折算成通过,也不许为了让汇总变绿把检查项删掉。");
            }
            1
        }
    }
}

/// 汇总三档计数。**未测单独一档**,永不并进 `ok`(判据:一条也没测过 ≠ 全过)。
fn tally(items: &[Item]) -> (usize, usize, usize) {
    let gaps = items.iter().filter(|i| i.state == State::Gap).count();
    let unknown = items
        .iter()
        .filter(|i| i.state == State::Unmeasured)
        .count();
    (items.len() - gaps - unknown, gaps, unknown)
}

/// 点名某一档的检查项(汇总行下的"未测清单"用它,不手写名单)。
fn names_of(items: &[Item], state: State) -> Vec<&'static str> {
    items
        .iter()
        .filter(|i| i.state == state)
        .map(|i| i.name)
        .collect()
}

fn usage() -> i32 {
    eprintln!("usage: cargo xtask release --check [--offline] [--with-perf]");
    eprintln!("       --offline   跳过 GitHub 只读对照(离线跑,那两项记未测)");
    eprintln!("       --with-perf 真起 release 产物跑 perf(会与机主实例抢互斥体,自己看着办)");
    2
}

/// 逐项判定(把 IO 都收在这儿,下面的判据函数全是纯的、可注入、可单测)。
fn collect(root: &Path, with_perf: bool, offline: bool) -> Vec<Item> {
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).ok();
    let manifest = read("Cargo.toml");
    let self_src = read("crates/bg-app/src/selfupdate.rs");
    let fetch_src = read("crates/bg-artifact/src/fetch.rs");
    let kernel_src = read("crates/bg-kernel/src/lib.rs");
    let ws = manifest.as_deref().and_then(workspace_version);

    let mut items = Vec::new();
    items.push(check_sources_present(
        &self_src,
        &fetch_src,
        &kernel_src,
        ws.is_some(),
    ));
    // ① 版本号还是占位吗
    items.push(check_placeholder(ws.as_deref()));
    // ② 五处版本脸:形制常量在位且带槽(逐值对撞在 bg-app 的 self_version 闸里)
    let tmpl = self_src.as_deref().and_then(single_source);
    let copied = copied_versions(&member_manifests(root), ws.as_deref().unwrap_or(""));
    items.push(check_faces(
        &tmpl,
        ws.as_deref(),
        fetch_src.as_deref(),
        kernel_src.as_deref(),
        &copied,
    ));
    // ③ release 产物存在且过体积闸
    items.push(check_artifact(root));
    // ④ perf 预算
    items.push(check_perf(root, with_perf));
    // ⑤ tag 名与版本一致
    items.push(check_tags(root, tmpl.as_ref(), ws.as_deref()));
    // ⑥⑦ 远端事实:资产形制对得上吗、本地版号抬过了吗
    let remote = match (offline, tmpl.as_ref(), ws.as_deref()) {
        (true, _, _) => Err("按 --offline 跳过(没看远端)".to_string()),
        (false, None, _) => Err("读不到发布仓 SELF_REPO,无从发只读请求".to_string()),
        (false, Some(_), None) => {
            Err("读不到 [workspace.package] version,远端清单没法定位对照".to_string())
        }
        (false, Some(t), Some(v)) => match fetch_remote(&t.repo, &ua(v)) {
            Ok(body) => Ok(parse_releases(&body)),
            Err(e) => Err(e),
        },
    };
    let remote_items = judge_remote(&remote, tmpl.as_ref(), ws.as_deref());
    items.extend(remote_items);
    items
}

// ============================================================ ① 占位版号

/// 纯判据:版号是不是还在占位档、能不能当版号用。
fn check_placeholder(ws: Option<&str>) -> Item {
    let name = "版本号不是占位";
    let Some(ws) = ws else {
        return Item::gap(name, "根 Cargo.toml 读不到 [workspace.package] version");
    };
    if ws == PLACEHOLDER_VERSION {
        return Item::gap(
            name,
            format!("还是占位 {ws} —— 真发一次就得抬号(且 D43② 未裁:抬到哪一档由机主定)"),
        );
    }
    match numbers(ws) {
        Some(_) => Item::ok(name, ws.to_string()),
        None => Item::gap(
            name,
            format!("{ws} 不是可比对的版号(versioncmp 会判 indeterminate)"),
        ),
    }
}

// ============================================================ ② 形制单源在位

/// 从 selfupdate.rs 源码文本抠出的**三条单源**(这里不写第二份)。
#[derive(Clone)]
struct Faces {
    /// `SELF_REPO` 的 owner/name,拼成 "owner/name" 供只读 API 用
    repo: String,
    asset_tmpl: String,
    tag_tmpl: String,
}

/// 纯判据:三条单源都在位、两条形制都带 `{version}` 槽。
/// 槽没了 = 版号被抄进形制里,抬版号时资产名不会跟着走(自检从此恒落 update_no_asset)。
fn single_source(self_src: &str) -> Option<Faces> {
    let repo = self_repo(self_src)?;
    let asset_tmpl = const_str(self_src, "SELF_ASSET_TMPL")?.to_string();
    let tag_tmpl = const_str(self_src, "SELF_TAG_TMPL")?.to_string();
    let (owner, name) = repo;
    Some(Faces {
        repo: format!("{owner}/{name}"),
        asset_tmpl,
        tag_tmpl,
    })
}

fn check_faces(
    tmpl: &Option<Faces>,
    ws: Option<&str>,
    fetch_src: Option<&str>,
    kernel_src: Option<&str>,
    copied: &[String],
) -> Item {
    let name = "版本五处同源";
    let Some(f) = tmpl else {
        return Item::gap(name, "selfupdate.rs 里读不到 SELF_REPO / SELF_ASSET_TMPL / SELF_TAG_TMPL(单源被挪走了,本闸要看新出处)");
    };
    if !copied.is_empty() {
        return Item::gap(
            name,
            format!("有成员包抄了自己的版本号:{}", copied.join("; ")),
        );
    }
    let mut missing = Vec::new();
    for (what, t) in [
        ("SELF_ASSET_TMPL", &f.asset_tmpl),
        ("SELF_TAG_TMPL", &f.tag_tmpl),
    ] {
        if !t.contains(VERSION_SLOT) {
            missing.push(format!("{what} = \"{t}\" 不含 {VERSION_SLOT}"));
        }
    }
    if !missing.is_empty() {
        return Item::gap(
            name,
            format!("{} —— 版号被抄成了第二份", missing.join("; ")),
        );
    }
    let ua_ok = fetch_src.is_some_and(|s| {
        let faces = ua_faces(s);
        !faces.is_empty() && faces.iter().all(|face| face == "$env")
    });
    if !ua_ok {
        return Item::gap(
            name,
            "bg-artifact/src/fetch.rs 的 UA 不再走 env!(\"CARGO_PKG_VERSION\")(抄了号或出处被挪走)",
        );
    }
    // 界面与判新共用的那个号必须是老家的编译期投影;抄成字面量就有了第二份真相
    if !kernel_src
        .is_some_and(|s| s.contains(r#"pub const VERSION: &str = env!("CARGO_PKG_VERSION");"#))
    {
        return Item::gap(
            name,
            "bg_kernel::VERSION 不再是 CARGO_PKG_VERSION 的投影(抄了字面量,或那份源码读不到)",
        );
    }
    let v = ws.unwrap_or("<无版号>");
    Item::ok(
        name,
        format!(
            "老家 {v} → 资产名 `{}` / tag `{}` / UA 全从它派生(逐值对撞由 `cargo test -p bg-app --test self_version` 钉)",
            render(&f.asset_tmpl, v),
            render(&f.tag_tmpl, v)
        ),
    )
}

// ============================================================ ③ 产物 + 体积

/// 纯判据:产物在不在(不在就别拿 `gate size` 的 SKIP 当通过)。
fn artifact_present(exe_exists: bool) -> Item {
    let name = "release 产物在位";
    if exe_exists {
        Item::ok(name, "target/release/baigong.exe 在")
    } else {
        Item::gap(
            name,
            "target/release/baigong.exe 不在 —— 发布前得先 `cargo build --release --workspace`",
        )
    }
}

fn check_artifact(root: &Path) -> Item {
    let present = artifact_present(root.join("target/release/baigong.exe").is_file());
    if present.state != State::Ok {
        return present;
    }
    // 体积这条规则的**单源是 `gate::size`**(预算数在 gate.rs),这里只转述它的结论。
    let code = gate::size();
    if code == 0 {
        Item::ok(
            "发布产物过体积闸",
            "gate(size) 判绿(预算数与实测值见上面那行 gate(size))",
        )
    } else {
        Item::gap("发布产物过体积闸", "gate(size) 判红(上面已点名超了多少)")
    }
}

// ============================================================ ④ perf 预算

fn check_perf(root: &Path, with_perf: bool) -> Item {
    let name = "perf 预算(空闲常驻)";
    if !with_perf {
        return Item::unmeasured(
            name,
            "本次没跑:perf 要真起 release 产物,而 release 档与机主开着的百工共用单实例互斥体。要测就加 --with-perf(先确认机主没开着百工)",
        );
    }
    if !root.join("target/release/baigong.exe").is_file() {
        return Item::unmeasured(name, "release 产物不在,无从采样");
    }
    let budget = perf::MEM_BUDGET_MIB;
    if perf::run(&[]) == 0 {
        Item::ok(name, format!("空闲工作集 ≤ 预算 {budget} MiB"))
    } else {
        Item::gap(
            name,
            format!("perf 判红或未测(见上面 perf 的输出;预算 {budget} MiB)"),
        )
    }
}

// ============================================================ ⑤ tag 形制

/// 纯判据:git 的两份只读回显 + 期望 tag → 结论。
/// `head_tags` = `git tag --points-at HEAD`;`all_tags` = `git tag --list`。
fn judge_tags(
    intended: Option<&str>,
    head_tags: &[String],
    all_tags: &[String],
    ws: Option<&str>,
) -> Item {
    let name = "tag 名与版本一致";
    let Some(want) = intended else {
        return Item::gap(name, "读不到 SELF_TAG_TMPL,无从算出该打的 tag");
    };
    let stray: Vec<&String> = head_tags.iter().filter(|t| t.as_str() != want).collect();
    if !stray.is_empty() {
        return Item::gap(
            name,
            format!(
                "HEAD 上的 tag 是 {},而版本 {ws:?} 该配 `{want}` —— 两者必须同一个号",
                stray
                    .iter()
                    .map(|s| format!("`{s}`"))
                    .collect::<Vec<_>>()
                    .join("、")
            ),
        );
    }
    // 号还是占位档时,派生出的 tag 也跟着不成事实:说破,别让它读起来像"可以打 v0.0.1"
    let caveat = if ws == Some(PLACEHOLDER_VERSION) {
        format!("(注:{PLACEHOLDER_VERSION} 是占位号,首发要先抬号,tag 跟着形制走)")
    } else {
        String::new()
    };
    if head_tags.is_empty() && all_tags.is_empty() {
        return Item::ok(
            name,
            format!("仓里还没有 tag(没发过版);发布时打 `{want}`{caveat}"),
        );
    }
    Item::ok(
        name,
        format!(
            "HEAD ↔ `{want}` 一致(本地共 {} 条 tag;本命令只读,不打不删){caveat}",
            all_tags.len()
        ),
    )
}

fn check_tags(root: &Path, tmpl: Option<&Faces>, ws: Option<&str>) -> Item {
    let name = "tag 名与版本一致";
    let Some(f) = tmpl else {
        return Item::gap(name, "读不到 SELF_TAG_TMPL,无从算出该打的 tag");
    };
    let want = ws.map(|v| render(&f.tag_tmpl, v));
    let (head, all) = match (
        git(root, &["tag", "--points-at", "HEAD"]),
        git(root, &["tag", "--list"]),
    ) {
        (Ok(h), Ok(a)) => (split_lines(&h), split_lines(&a)),
        (Err(e), _) | (Ok(_), Err(e)) => return Item::unmeasured(name, e),
    };
    judge_tags(want.as_deref(), &head, &all, ws)
}

// ============================================================ ⑥⑦ 远端只读对照

/// 纯判据:远端 release 清单 ↔ 资产形制 / 本地版号。
/// 三条红线:**零 release 不等于形制对得上**;挑不到命中包不等于"随便一个 zip 也行";
/// 本地版号没抬过远端最高,发出去自检也只会判"已是最新"。
fn judge_remote(
    remote: &Result<Vec<Remote>, String>,
    tmpl: Option<&Faces>,
    ws: Option<&str>,
) -> Vec<Item> {
    let shape = "资产形制对得上仓里现有 release";
    let lift = "本地版号抬过了远端最新";
    let list = match remote {
        Ok(list) => list,
        Err(e) => {
            return vec![
                Item::unmeasured(shape, format!("没看到远端:{e}")),
                Item::unmeasured(lift, format!("没看到远端:{e}")),
            ];
        }
    };
    let Some(f) = tmpl else {
        return vec![
            Item::gap(shape, "读不到 SELF_ASSET_TMPL,无从对照"),
            Item::gap(lift, "读不到 SELF_TAG_TMPL,无从对照"),
        ];
    };
    if list.is_empty() {
        return vec![
            Item::unmeasured(
                shape,
                format!(
                    "{} 一条 release 都没有 —— 形制从没被真发布验证过;首发请按 `{}` 命名资产(自检那边现在恒落 empty_release)",
                    f.repo,
                    render(&f.asset_tmpl, ws.unwrap_or("<示例版号>"))
                ),
            ),
            Item::unmeasured(lift, format!("{} 没有可比对的 release", f.repo)),
        ];
    }
    // 逐条认:tag 合形制才谈版本(不合形制的 tag 一律不猜它的号)
    let mut hits = 0usize;
    let mut misses = Vec::new();
    let mut odd_tags = 0usize;
    let mut best: Option<(String, String)> = None; // (版号, tag)
    for r in list {
        let Some(v) = tag_version(&f.tag_tmpl, &r.tag) else {
            odd_tags += 1;
            continue;
        };
        if r.assets.iter().any(|a| asset_matches(&f.asset_tmpl, v, a)) {
            hits += 1;
        } else {
            misses.push(format!(
                "{}({} 个资产,没一个叫 `{}`)",
                r.tag,
                r.assets.len(),
                render(&f.asset_tmpl, v)
            ));
        }
        if best
            .as_ref()
            .is_none_or(|(bv, _)| cmp_version(v, bv) == Some(Ordering::Greater))
        {
            best = Some((v.to_string(), r.tag.clone()));
        }
    }
    let shape_item = match (hits, &misses) {
        (0, _) if misses.is_empty() => Item::unmeasured(
            shape,
            format!(
                "远端 {odd_tags} 条 release 的 tag 全不合 `{}` 形制,抠不出版号,无从对照",
                f.tag_tmpl
            ),
        ),
        (0, _) => Item::gap(
            shape,
            format!(
                "已发的 release 没有一个带形制内的自身包:{} —— 自检会恒落 update_no_asset,要么按 `{}` 改名,要么改那一行形制",
                misses.join(";"),
                f.asset_tmpl
            ),
        ),
        (h, _) => Item::ok(
            shape,
            format!(
                "{} 条带形制内的包 / {} 条没有{}(最多对照最近 {RELEASES_PROBE} 条)",
                h,
                misses.len(),
                if misses.is_empty() {
                    String::new()
                } else {
                    format!(",缺的是:{}", misses.join(";"))
                }
            ),
        ),
    };
    let lift_item = match (best.as_ref().map(|(v, _)| v.as_str()), ws) {
        (Some(top), Some(cur)) => match cmp_version(cur, top) {
            Some(Ordering::Greater) => Item::ok(lift, format!("本地 {cur} > 远端最高 {top}")),
            Some(Ordering::Equal) => Item::gap(
                lift,
                format!(
                    "远端最新就是 {cur}(tag {})—— 这次发布没抬版号,自检仍会判\"已是最新\"",
                    best.as_ref().map(|(_, t)| t.clone()).unwrap_or_default()
                ),
            ),
            Some(Ordering::Less) => Item::gap(
                lift,
                format!("本地 {cur} 比远端最高 {top} 还低 —— 发出去判新永远是同版/更旧"),
            ),
            None => Item::unmeasured(lift, format!("版号 {cur} 与 {top} 比对不了(段数/字符不成)")),
        },
        (None, _) => Item::unmeasured(
            lift,
            format!(
                "远端 {} 条里没有 tag 合 `{}` 形制的版本,无从比对",
                list.len(),
                f.tag_tmpl
            ),
        ),
        (_, None) => Item::gap(lift, "读不到本地版号"),
    };
    vec![shape_item, lift_item]
}

/// 从 GitHub 拿回 release 清单原文(纯 IO,只读;测试永不走这条)。
fn fetch_remote(repo: &str, ua: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page={RELEASES_PROBE}");
    let out = Command::new("curl")
        .args([
            "-sS",
            "--fail",
            "--max-time",
            "20",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {ua}"),
            &url,
        ])
        .output()
        .map_err(|e| format!("curl 跑不了(没网/没这个工具):{e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("只读请求没成:{err}(仓不存在或匿名限流)"));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("响应不是 UTF-8:{e}"))
}

/// UA 串:产品侧那条是 `baigong/<CARGO_PKG_VERSION>`(同源),这里在同一前缀后加一段
/// `-release-check`,让 GitHub 日志分得清"这是检查面在读,不是客户端在下载"。
fn ua(version: &str) -> String {
    format!("baigong/{version}-release-check")
}

// ============================================================ 只读解析工具(纯函数)

/// 一条远端 release:我们只关心 tag 原值与资产名清单。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Remote {
    tag: String,
    assets: Vec<String>,
}

/// 不引 JSON 依赖,手抠 `tag_name` + `assets[].name`。
/// 为什么敢手抠:只取三个字符串字段,且**失败就返回空**——空清单在判据里落"未测",
/// 不会假装"对得上"。
fn parse_releases(json: &str) -> Vec<Remote> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some((tag, after_tag)) = string_field(json, "tag_name", pos) {
        let at = match json[after_tag..].find("\"assets\"") {
            Some(rel) => rel + after_tag,
            None => break,
        };
        match asset_names(json, at) {
            Some((assets, next)) => {
                out.push(Remote { tag, assets });
                pos = next;
            }
            None => break,
        }
    }
    out
}

/// `"assets"` 命中处之后那个数组里所有 `"name"` 值(按括号深度配对,不靠字段顺序猜)。
fn asset_names(src: &str, at: usize) -> Option<(Vec<String>, usize)> {
    let open = src[at..].find('[')?.checked_add(at)?;
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    let mut names = Vec::new();
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let (lit, end) = string_literal(src, i + 1)?;
                if lit == "name" {
                    if let Some((val, val_end)) = value_string_after(src, end) {
                        names.push(val);
                        i = val_end;
                        continue;
                    }
                }
                i = end;
            }
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some((names, i));
                }
            }
            _ => i += 1,
        }
    }
    None
}

/// 从开引号之后读一段字符串字面量,返回 (未转义原文, 闭引号后的下标)。
fn string_literal(src: &str, from: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let mut out = String::new();
    let mut i = from;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some((out, i + 1)),
            b'\\' => {
                let c = src[i + 1..].chars().next()?;
                out.push(c);
                i += 1 + c.len_utf8();
            }
            _ => {
                let c = src[i..].chars().next()?;
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    None
}

/// 跳过空白与冒号后读一个字符串值。
fn value_string_after(src: &str, from: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let mut i = from;
    while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b':') {
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    string_literal(src, i + 1)
}

/// `"key":"value"` → (值, 值闭引号后的下标)。
fn string_field(src: &str, key: &str, from: usize) -> Option<(String, usize)> {
    let quoted = format!("\"{key}\"");
    let at = src[from..].find(quoted.as_str())?.checked_add(from)?;
    let (_, after_key) = string_literal(src, at + 1)?;
    value_string_after(src, after_key)
}

/// 取 `const NAME: &str = "…";` 的字面量(单行内)。读不到 → None,调用方判红。
fn const_str<'a>(src: &'a str, name: &str) -> Option<&'a str> {
    let line = src
        .lines()
        .find(|l| l.contains("const") && l.contains(name) && l.contains('"'))?;
    line.split_once(name)?.1.split('"').nth(1)
}

/// 取 `pub const SELF_REPO: (&str, &str) = ("owner", "name");` 的两段。
fn self_repo(src: &str) -> Option<(String, String)> {
    let line = src
        .lines()
        .find(|l| l.contains("const SELF_REPO") && l.contains('='))?;
    let rhs = line.split_once('=').map(|(_, v)| v)?;
    let mut parts = rhs
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .take(2);
    Some((parts.next()?, parts.next()?))
}

/// 工作区成员包的 manifest 文本(`who` 用目录名,给文案定位用)。
fn member_manifests(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["crates", "ui"] {
        let Ok(rd) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path().join("Cargo.toml");
            if p.is_file() {
                out.push((
                    format!("{dir}/{}", e.file_name().to_string_lossy()),
                    std::fs::read_to_string(&p).unwrap_or_default(),
                ));
            }
        }
    }
    out.push((
        "xtask".to_string(),
        std::fs::read_to_string(root.join("xtask/Cargo.toml")).unwrap_or_default(),
    ));
    out
}

/// 成员包自带且与老家不同的版本号(继承 `version.workspace = true` 不算抄)。
fn copied_versions(members: &[(String, String)], ws: &str) -> Vec<String> {
    members
        .iter()
        .filter_map(|(who, text)| {
            package_literal_version(text)
                .filter(|v| v != ws)
                .map(|v| format!("{who} 自带 version = \"{v}\"(老家是 {ws})"))
        })
        .collect()
}

/// TOML 段体(容忍文件就以该段开头)。
fn toml_block(text: &str, header: &str) -> Option<String> {
    let padded = format!("\n{text}");
    padded
        .split("\n[")
        .find(|b| b.starts_with(header))
        .map(str::to_string)
}

/// 版本老家:根 Cargo.toml 的 `[workspace.package] version`。
fn workspace_version(manifest: &str) -> Option<String> {
    let block = toml_block(manifest, "workspace.package]")?;
    let line = block
        .lines()
        .find(|l| l.trim_start().starts_with("version ="))?;
    line.split('"').nth(1).map(str::to_string)
}

/// `[package]` 段里写死的 version(继承 → None)。
fn package_literal_version(manifest: &str) -> Option<String> {
    let block = toml_block(manifest, "package]")?;
    let line = block
        .lines()
        .find(|l| l.trim_start().starts_with("version ="))?;
    if line.contains("workspace") {
        return None;
    }
    line.split('"').nth(1).map(str::to_string)
}

/// UA 那张脸:每条 `"baigong/…"` 取一次;走 env 投影记 `$env`,写死号原样带出。
fn ua_faces(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(at) = rest.find("\"baigong/") {
        let tail = &rest[at + "\"baigong/".len()..];
        let end = tail.find(')').unwrap_or_else(|| tail.len().min(120));
        let expr = &tail[..end];
        out.push(if expr.contains("CARGO_PKG_VERSION") {
            "$env".to_string()
        } else {
            literal_dotted(expr).unwrap_or_else(|| "读不出号".to_string())
        });
        rest = tail;
    }
    out
}

/// 抠出第一段 `数字.数字[.数字…]`(UA 里写死的号就是这形状;单段 `1` 不算号)。
fn literal_dotted(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut dots = 0usize;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            if bytes[i] == b'.' {
                dots += 1;
            }
            i += 1;
        }
        let token = &s[start..i];
        let ok = dots >= 1
            && token
                .split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
        if ok {
            return Some(token.to_string());
        }
    }
    None
}

// ============================================================ 形制对撞(与产品同语义)

/// 模板实例化(镜像 `selfupdate::render_tmpl`:xtask 不许依赖产品 crate)。
fn render(tmpl: &str, version: &str) -> String {
    tmpl.replace(VERSION_SLOT, version)
}

/// 前后缀逐字对撞取中段;对不上或中段为空一律 None。
fn slot_core<'a>(s: &'a str, tmpl: &str) -> Option<&'a str> {
    let (head, tail) = tmpl.split_once(VERSION_SLOT)?;
    let mid = s.strip_prefix(head)?.strip_suffix(tail)?;
    (!mid.is_empty()).then_some(mid)
}

/// tag 原值 → 版号(不合形制不猜)。
fn tag_version<'a>(tmpl: &str, tag: &'a str) -> Option<&'a str> {
    slot_core(tag, tmpl)
}

/// 资产名是不是"这条 release 自己的百工包":形制对上 **且** 名字里的号等于该版号。
fn asset_matches(tmpl: &str, version: &str, name: &str) -> bool {
    match tmpl.split_once(VERSION_SLOT) {
        Some((_, _)) => slot_core(name, tmpl).is_some_and(|v| v == version),
        None => name == tmpl,
    }
}

/// 版号取段(剥 `-`/`+` 之后的预发布标记)。读不出 → None。
fn numbers(version: &str) -> Option<Vec<u64>> {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<u64> = core
        .split('.')
        .map(str::trim)
        .map(|p| p.parse::<u64>().ok())
        .collect::<Option<Vec<u64>>>()?;
    (!parts.is_empty()).then_some(parts)
}

/// 段数不等补零比较(只为报缺口服务;产品判新的唯一出处仍是
/// `bg_artifact::versioncmp::Version`,那条链 30 余个托管标的在用)。
fn cmp_version(a: &str, b: &str) -> Option<Ordering> {
    let (x, y) = (numbers(a)?, numbers(b)?);
    let n = x.len().max(y.len());
    for i in 0..n {
        let (l, r) = (
            x.get(i).copied().unwrap_or(0),
            y.get(i).copied().unwrap_or(0),
        );
        if l != r {
            return Some(l.cmp(&r));
        }
    }
    Some(Ordering::Equal)
}

/// 单源没在位时的说明项(判据函数读不到常量 = 出处被挪走,当场红)。
fn check_sources_present(
    self_src: &Option<String>,
    fetch_src: &Option<String>,
    kernel_src: &Option<String>,
    have_ws: bool,
) -> Item {
    let name = "五处源码读得到";
    let mut missing = Vec::new();
    for (what, got) in [
        ("Cargo.toml [workspace.package]", have_ws),
        ("crates/bg-app/src/selfupdate.rs", self_src.is_some()),
        ("crates/bg-artifact/src/fetch.rs", fetch_src.is_some()),
        ("crates/bg-kernel/src/lib.rs", kernel_src.is_some()),
    ] {
        if !got {
            missing.push(what);
        }
    }
    if missing.is_empty() {
        Item::ok(name, "四份出处都在")
    } else {
        Item::gap(name, format!("读不到:{}", missing.join("、")))
    }
}

/// 只读 git(`-C root`)。任何失败都成 Err(调用方落未测,不猜)。
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git 跑不了:{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` 没成:{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn split_lines(s: &str) -> Vec<String> {
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask 在 workspace 目录下")
        .to_path_buf()
}

// ============================================================ 离线闸(注入文本,零网络零 git)

#[cfg(test)]
mod tests {
    use super::*;

    /// 真形制常量长什么样,测试里只当**输入**用(不反过来当判据的第二份出处)。
    const ASSET: &str = "baigong-{version}.zip";
    const TAG: &str = "v{version}";
    /// ② 那一脸的**正确**形态(注入用,不是第二份真相)。
    const KERNEL_SRC: &str = r#"pub const VERSION: &str = env!("CARGO_PKG_VERSION");"#;
    /// UA 那一脸的正确形态。
    const UA_SRC: &str = r#".user_agent(concat!("baigong/", env!("CARGO_PKG_VERSION")))"#;
    const SELF_SRC: &str = concat!(
        "pub const SELF_REPO: (&str, &str) = (\"han-xi-ya\", \"baigong\");\n",
        "pub const VERSION_SLOT: &str = \"{version}\";\n",
        "pub const SELF_ASSET_TMPL: &str = \"baigong-{version}.zip\";\n",
        "pub const SELF_TAG_TMPL: &str = \"v{version}\";\n",
    );

    // ------------------------------------------------------------ 形制对撞

    #[test]
    fn asset_matcher_accepts_only_the_exact_form() {
        let v = "9.9.9";
        let want = render(ASSET, v);
        assert!(asset_matches(ASSET, v, &want), "该命中自己渲染出的名字");
        for miss in [
            "baigong.exe",
            "notes.txt",
            "Baigong-9.9.9.zip",
            "baigong-9.9.9.msi",
            "baigong-1.0.0.zip",
            "baigong-.zip",
            "",
        ] {
            assert!(!asset_matches(ASSET, v, miss), "`{miss}` 不该被认成自身包");
        }
    }

    #[test]
    fn a_retyped_template_follows_from_the_one_line() {
        // 机主把形制换成 `Baigong-Setup-{version}.exe` 后,判据必须跟着换(不是还认旧的)
        let retyped = "Baigong-Setup-{version}.exe";
        assert!(asset_matches(retyped, "1.2.0", "Baigong-Setup-1.2.0.exe"));
        assert!(!asset_matches(retyped, "1.2.0", "baigong-1.2.0.zip"));
        assert_eq!(tag_version("rel-{version}", "rel-1.2.0"), Some("1.2.0"));
    }

    #[test]
    fn a_fixed_length_template_still_matches_by_name() {
        // 定长形制(名字不带版本):逐字相等即命中,版本由 Release 自己说话
        assert!(asset_matches(
            "baigong-latest.zip",
            "1.2.0",
            "baigong-latest.zip"
        ));
        assert!(!asset_matches(
            "baigong-latest.zip",
            "1.2.0",
            "baigong-latest.zip.sig"
        ));
    }

    #[test]
    fn tags_outside_the_form_have_no_version() {
        assert_eq!(tag_version(TAG, "v1.2.3"), Some("1.2.3"));
        assert_eq!(tag_version(TAG, "1.2.3"), None, "不带 v 的 tag 不猜它的号");
        assert_eq!(tag_version(TAG, "nightly-2026"), None);
    }

    // ------------------------------------------------------------ 单源抠取

    #[test]
    fn faces_are_read_out_of_the_products_single_source() {
        let f = single_source(SELF_SRC).expect("三条单源常量都在位");
        assert_eq!(f.repo, "han-xi-ya/baigong");
        assert_eq!(f.asset_tmpl, ASSET);
        assert_eq!(f.tag_tmpl, TAG);
    }

    #[test]
    fn a_moved_single_source_goes_red_instead_of_quiet() {
        // 常量被删走 / 版号被抄死,都必须被抓住(不许"读不到就当通过")
        assert!(single_source("这里什么都没定义").is_none());
        let drifted = SELF_SRC.replace("baigong-{version}.zip", "baigong-0.0.9.zip");
        let f = single_source(&drifted).expect("读得到这行");
        assert_eq!(
            check_faces(&Some(f), Some("0.0.1"), Some(UA_SRC), Some(KERNEL_SRC), &[],).state,
            State::Gap,
            "形制抄死了号,同源项必须红"
        );
        // 五条都对得上时必须是绿(否则这条判据就成了永红,谁也不会再看它)
        let good = single_source(SELF_SRC).expect("读得到");
        let item = check_faces(
            &Some(good.clone()),
            Some("0.2.0"),
            Some(UA_SRC),
            Some(KERNEL_SRC),
            &[],
        );
        assert_eq!(item.state, State::Ok);
        assert!(
            item.detail.contains("baigong-0.2.0.zip") && item.detail.contains("v0.2.0"),
            "该把派生出的名字打出来给人看: {}",
            item.detail
        );
        // UA 一条都读不到(出处被挪走)同样不许绿
        assert_eq!(
            check_faces(
                &Some(good.clone()),
                Some("0.2.0"),
                Some("这里没有 UA"),
                Some(KERNEL_SRC),
                &[]
            )
            .state,
            State::Gap
        );
        // bg_kernel::VERSION 抄成字面量 → 红
        assert_eq!(
            check_faces(
                &Some(good.clone()),
                Some("0.2.0"),
                Some(UA_SRC),
                Some("pub const VERSION: &str = \"0.2.0\";"),
                &[]
            )
            .state,
            State::Gap,
            "② 那一脸被抄成字面量时必须红"
        );
        // 成员包自带号 → 红
        assert_eq!(
            check_faces(
                &Some(good),
                Some("0.2.0"),
                Some(UA_SRC),
                Some(KERNEL_SRC),
                &["crates/bg-kernel 自带 version = \"0.1.0\"".to_string()],
            )
            .state,
            State::Gap
        );
    }

    #[test]
    fn a_hardcoded_ua_face_is_not_the_env_projection() {
        let ok = r#".user_agent(concat!("baigong/", env!("CARGO_PKG_VERSION")))"#;
        assert_eq!(ua_faces(ok), vec!["$env".to_string()]);
        assert_eq!(ua_faces(r#".user_agent("baigong/1.2.3")"#), vec!["1.2.3"]);
        assert_eq!(ua_faces("没有 UA"), Vec::<String>::new());
    }

    #[test]
    fn version_lives_in_the_workspace_and_nobody_copies_it() {
        let root = "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.0.1\"\nedition = \"2021\"\n";
        assert_eq!(workspace_version(root).as_deref(), Some("0.0.1"));
        assert_eq!(
            package_literal_version("[package]\nversion.workspace = true\n"),
            None
        );
        assert_eq!(
            package_literal_version("[package]\nname = \"x\"\nversion = \"9.9.9\"\n").as_deref(),
            Some("9.9.9")
        );
        // 成员包继承老家 → 不算抄;自带别的号 → 点名(同源项据此红)
        let members = vec![
            (
                "crates/bg-app".to_string(),
                "[package]\nversion.workspace = true\n".to_string(),
            ),
            (
                "crates/bg-kernel".to_string(),
                "[package]\nversion = \"0.0.2\"\n".to_string(),
            ),
        ];
        let copied = copied_versions(&members, "0.0.1");
        assert_eq!(copied.len(), 1, "{copied:?}");
        assert!(copied[0].contains("crates/bg-kernel") && copied[0].contains("0.0.2"));
    }

    // ------------------------------------------------------------ 占位版号

    #[test]
    fn the_placeholder_version_is_reported_as_a_gap() {
        assert_eq!(
            check_placeholder(Some(PLACEHOLDER_VERSION)).state,
            State::Gap
        );
        assert_eq!(check_placeholder(Some("0.2.0")).state, State::Ok);
        assert_eq!(check_placeholder(Some("nightly-2026")).state, State::Gap);
        assert_eq!(check_placeholder(None).state, State::Gap);
    }

    // ------------------------------------------------------------ tag 一致性

    #[test]
    fn a_tag_that_disagrees_with_the_version_is_a_gap() {
        let t = |s: &str| s.to_string();
        // HEAD 上挂着别的号 → 红
        assert_eq!(
            judge_tags(
                Some("v0.2.0"),
                &[t("v0.1.9")],
                &[t("v0.1.9")],
                Some("0.2.0")
            )
            .state,
            State::Gap
        );
        // HEAD 上就是它 → 绿
        assert_eq!(
            judge_tags(
                Some("v0.2.0"),
                &[t("v0.2.0")],
                &[t("v0.2.0"), t("v0.1.9")],
                Some("0.2.0")
            )
            .state,
            State::Ok
        );
        // 一条 tag 都没有(还没发过版)→ 绿,并把该打的名字点名
        let item = judge_tags(Some("v0.2.0"), &[], &[], Some("0.2.0"));
        assert_eq!(item.state, State::Ok);
        assert!(
            item.detail.contains("v0.2.0"),
            "该说清发布时打哪个 tag: {}",
            item.detail
        );
        // 期望 tag 算不出来(单源被挪走)→ 红,不猜
        assert_eq!(judge_tags(None, &[], &[], Some("0.2.0")).state, State::Gap);
    }

    // ------------------------------------------------------------ 远端清单解析

    fn payload() -> String {
        // 手写的 GitHub API 形状:release 标题也叫 `name`,它在 `assets` 之前 ——
        // 解析必须只吃数组里的 name,不能把标题当资产。
        String::from(
            r#"[{
              "tag_name": "v0.3.0",
              "name": "百工 0.3.0",
              "assets": [
                {"name": "baigong-0.3.0.zip", "size": 1, "label": "带[括号]的注记"},
                {"name": "sha256.txt", "size": 2}
              ],
              "body": "{\"tag_name\":\"假装的嵌套写法\"}"
            },{
              "tag_name": "v0.2.0",
              "name": "上一版",
              "assets": [
                {"name": "baigong.exe"},
                {"name": "Baigong-0.2.0.zip"}
              ]
            }]"#,
        )
    }

    #[test]
    fn remote_releases_parse_without_a_json_dep() {
        let list = parse_releases(&payload());
        assert_eq!(list.len(), 2, "{list:?}");
        assert_eq!(list[0].tag, "v0.3.0");
        assert_eq!(list[0].assets, vec!["baigong-0.3.0.zip", "sha256.txt"]);
        assert_eq!(list[1].tag, "v0.2.0");
        assert_eq!(list[1].assets, vec!["baigong.exe", "Baigong-0.2.0.zip"]);
        // 读不成 JSON 形状 → 空清单,判据据此落未测(绝不"对得上")
        assert_eq!(parse_releases(r#"{"message":"Not Found"}"#), Vec::new());
    }

    fn faces(asset: &str, tag: &str, repo: &str) -> Faces {
        Faces {
            repo: repo.to_string(),
            asset_tmpl: asset.to_string(),
            tag_tmpl: tag.to_string(),
        }
    }

    #[test]
    fn releases_missing_the_shape_are_named_while_a_shaped_one_counts() {
        let list = parse_releases(&payload());
        let items = judge_remote(&Ok(list), Some(&faces(ASSET, TAG, "o/r")), Some("0.1.0"));
        let shape = &items[0];
        assert_eq!(
            shape.state,
            State::Ok,
            "0.3.0 那条带了形制内的包: {}",
            shape.detail
        );
        assert!(
            shape.detail.contains("1 条带"),
            "该给出命中条数: {}",
            shape.detail
        );
        assert!(
            shape.detail.contains("v0.2.0"),
            "缺的那条要指名: {}",
            shape.detail
        );
    }

    #[test]
    fn every_release_missing_the_shape_is_a_red() {
        let json =
            r#"[{"tag_name":"v1.0.0","assets":[{"name":"baigong.exe"},{"name":"notes.txt"}]}]"#;
        let items = judge_remote(
            &Ok(parse_releases(json)),
            Some(&faces(ASSET, TAG, "o/r")),
            Some("0.9.0"),
        );
        assert_eq!(items[0].state, State::Gap);
        assert!(
            items[0].detail.contains("baigong-1.0.0.zip"),
            "缺口文案要点名期望的包名: {}",
            items[0].detail
        );
    }

    #[test]
    fn an_empty_or_unreachable_remote_is_unmeasured_not_pass() {
        let f = faces(ASSET, TAG, "han-xi-ya/baigong");
        for (case, remote) in [
            ("零 release", Ok(Vec::new())),
            ("离线", Err("curl 跑不了:没网".to_string())),
        ] {
            let items = judge_remote(&remote, Some(&f), Some("0.2.0"));
            for it in &items {
                assert_eq!(
                    it.state,
                    State::Unmeasured,
                    "{case} 时 {} 不许算通过",
                    it.name
                );
            }
        }
    }

    #[test]
    fn a_release_that_does_not_lift_the_version_is_a_gap() {
        let json = r#"[{"tag_name":"v0.5.0","assets":[{"name":"baigong-0.5.0.zip"}]}]"#;
        let list = parse_releases(json);
        let lift = |cur: &str| {
            judge_remote(
                &Ok(list.clone()),
                Some(&faces(ASSET, TAG, "o/r")),
                Some(cur),
            )[1]
            .clone()
        };
        // 本地没抬过远端最高 → 发出去自检仍判"已是最新"
        assert_eq!(lift("0.3.0").state, State::Gap);
        assert_eq!(lift("0.5.0").state, State::Gap, "同号发布也是缺口");
        assert_eq!(lift("0.5.1").state, State::Ok);
    }

    #[test]
    fn version_compare_is_numeric_not_lexicographic() {
        use Ordering::*;
        assert_eq!(cmp_version("1.10.0", "1.9.9"), Some(Greater));
        assert_eq!(cmp_version("1.2", "1.2.0"), Some(Equal), "缺段补零");
        assert_eq!(cmp_version("0.0.1", "0.0.2"), Some(Less));
        assert_eq!(cmp_version("weird", "1.0.0"), None, "读不出号就说读不出");
        assert_eq!(numbers("1.2.3-rc.1").as_deref(), Some(&[1u64, 2, 3][..]));
    }

    #[test]
    fn missing_product_sources_are_reported_not_skipped() {
        let all = check_sources_present(
            &Some(String::new()),
            &Some(String::new()),
            &Some(String::new()),
            true,
        );
        assert_eq!(all.state, State::Ok);
        let gone = check_sources_present(&None, &Some(String::new()), &None, false);
        assert_eq!(gone.state, State::Gap);
        assert!(
            gone.detail.contains("selfupdate.rs"),
            "该点名缺了谁: {}",
            gone.detail
        );
    }

    #[test]
    fn absent_release_artifact_is_a_gap_not_a_size_skip() {
        // gate(size) 对"产物不在"是 SKIP(返回 0);发布检查不许把它读成通过
        assert_eq!(artifact_present(false).state, State::Gap);
        assert_eq!(artifact_present(true).state, State::Ok);
    }

    #[test]
    fn unmeasured_never_counts_as_passed() {
        let items = vec![
            Item::ok("占位", "x"),
            Item::gap("产物", "x"),
            Item::unmeasured("perf", "x"),
            Item::unmeasured("远端形制", "x"),
        ];
        // 未测既不并进"通过"也不算"红":它是第三档,单独点名
        assert_eq!(tally(&items), (1, 1, 2));
        assert_eq!(
            names_of(&items, State::Unmeasured),
            vec!["perf", "远端形制"]
        );
        // 一条都没测成 → 通过数必须是 0(没查 ≠ 查过且没问题)
        assert_eq!(tally(&[Item::unmeasured("e", "")]), (0, 0, 1));
        assert_eq!(tally(&[]), (0, 0, 0));
        assert_eq!(
            names_of(&[Item::ok("f", "")], State::Unmeasured),
            Vec::<&'static str>::new()
        );
    }

    #[test]
    fn bare_release_call_refuses_to_publish() {
        // 没有 --check 的任何形态都不该走到"发布"这条路 —— 本命令面根本没有发布动作,
        // 这里钉的是"参数写错时返回 2 并打印用法",不是 0。
        assert_eq!(run(&[]), 2);
        assert_eq!(run(&["--please".to_string()]), 2);
    }
}
