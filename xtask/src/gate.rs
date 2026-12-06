//! 机械闸门(ARCHITECTURE §1、§6;REFACTOR §2 硬性纪律):
//! 1. layers —— crate 间 path 依赖必须落在有向边表内,反向/跨层 = 失败;
//! 2. unsafe —— `unsafe` 关键字只允许出现在 crates/bg-win32/src;
//! 3. dialect —— bg-modules 每模块 mod.rs 行数 ≤ 300(spec.rs 不计);
//! 4. facts —— docs/FACTS.md 数字与代码内常量一致(单源闸门)。

use std::fs;
use std::path::{Path, PathBuf};

/// crate → 允许直接依赖的内部 crate。依赖方向:
/// bg-app → {bg-rpc, bg-modules, ui} → {bg-process, bg-artifact, bg-kernel} → bg-win32
const LAYERS: &[(&str, &[&str])] = &[
    ("bg-win32", &[]),
    ("bg-kernel", &["bg-win32"]),
    ("bg-artifact", &["bg-kernel", "bg-win32"]),
    ("bg-process", &["bg-kernel", "bg-win32", "bg-artifact"]),
    (
        "bg-modules",
        // **刻意不含 bg-win32**(2026-12-07 裁决,起因是 SysinfoNative 报出的口径自相矛盾:
        // 这张表原先允许 bg-modules → bg-win32,而 `bg-modules/Cargo.toml` 从未声明它,
        // `bootstrap.rs` 的注释又写着「bg-modules 不依赖 bg-win32(依赖方向纪律)」——
        // 三处说法不一,而"允许但没人用"的边等于**没裁决**:下一家自建模块想直接调 WinAPI
        // 就会撞上"闸允许、注释禁止"的两头堵。
        // 定案:**方言层只交判据与形状,取数件住在装配根(bg-app),经注入的 `Source` 接缝进来**
        // (sysinfo 已按此形制交付:缺件清单在 `sysinfo/collect.rs`,注入面在 `mod.rs::set_source`)。
        // 好处是判据永远可离线测(不需要真机、不需要 unsafe 出现在方言层);
        // 代价是每加一家自建模块,装配根要接一条取数通道 —— 这是**该付的**代价,不是绕行理由。)
        &["bg-kernel", "bg-artifact", "bg-process"],
    ),
    ("bg-rpc", &["bg-kernel", "bg-modules"]),
    ("ui-lib", &[]),
    (
        "bg-app",
        &[
            "bg-kernel",
            "bg-artifact",
            "bg-process",
            "bg-win32",
            "bg-modules",
            "bg-rpc",
            "ui-lib",
        ],
    ),
    ("xtask", &[]),
];

const UNSAFE_ALLOWED: &str = "crates/bg-win32/";
const DIALECT_CAP: usize = 300;

pub fn layers() -> i32 {
    let root = workspace_root();
    let mut bad = 0usize;
    for (name, allowed) in LAYERS {
        let manifest = match member_manifest(&root, name) {
            Some(m) => m,
            None => continue, // 成员尚未建立则跳过
        };
        let text = fs::read_to_string(&manifest).unwrap_or_default();
        for line in text.lines() {
            let line = line.trim();
            for (other, _) in LAYERS {
                if other == name {
                    continue;
                }
                let declared = line.starts_with(&format!("{other} ="))
                    || line.starts_with(&format!("{other}."));
                if declared && !allowed.contains(other) {
                    println!("LAYER VIOLATION: {name} → {other} 不在允许边表");
                    bad += 1;
                }
            }
        }
    }
    verdict("layers", bad, "边表内")
}

pub fn unsafe_gate() -> i32 {
    let root = workspace_root();
    let mut hits = Vec::new();
    // xtask 是开发工具自身(源码必然含 unsafe 字面量),不在产品扫描面
    let mut dirs = vec![root.join("crates"), root.join("ui")];
    while let Some(dir) = dirs.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let rel = p.strip_prefix(&root).unwrap_or(&p);
                let rel = rel.to_string_lossy().replace('\\', "/");
                if rel.starts_with(UNSAFE_ALLOWED) {
                    continue; // bg-win32 是 unsafe 唯一居所
                }
                let text = fs::read_to_string(&p).unwrap_or_default();
                for (i, line) in text.lines().enumerate() {
                    let t = line.trim_start();
                    if (t.starts_with("unsafe ")
                        || t.starts_with("unsafe{")
                        || t.contains("unsafe extern"))
                        && !t.starts_with("//")
                    {
                        hits.push(format!("{rel}:{}", i + 1));
                    }
                }
            }
        }
    }
    for h in &hits {
        println!("UNSAFE OUTSIDE bg-win32: {h}");
    }
    verdict("unsafe", hits.len(), "bg-win32 收口")
}

pub fn dialect() -> i32 {
    let root = workspace_root();
    let modules = root.join("crates/bg-modules/src");
    let Ok(rd) = fs::read_dir(&modules) else {
        println!("gate(dialect): 跳过(bg-modules/src 不存在)");
        return 0;
    };
    // 预算闸的约束对象是**真参与编译的方言**。未注册的目录(暂停中的半成品,如 nanazip)
    // 既不该让闸长期红并掩盖真问题,也不该被静默放过让债务消失 ——
    // 所以拆两档:注册中且超预算 = 违规(硬失败);未注册且超预算 = 显式警告,
    // 并点名"接线前必须收口"。判据来自 lib.rs 的 `pub mod <name>;`(编译真相)。
    let lib = fs::read_to_string(modules.join("lib.rs")).unwrap_or_default();
    let mut over = 0usize;
    let mut deferred = Vec::new();
    for e in rd.flatten() {
        let d = e.path();
        if !d.is_dir() {
            continue;
        }
        let name = d
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let registered = lib.contains(&format!("pub mod {name};"));
        let modrs = d.join("mod.rs");
        if let Ok(text) = fs::read_to_string(&modrs) {
            let n = text.lines().count();
            if n > DIALECT_CAP {
                let rel = modrs.strip_prefix(&root).unwrap_or(&modrs);
                if registered {
                    println!(
                        "DIALECT OVER BUDGET: {}/mod.rs = {n} 行 (> {DIALECT_CAP})",
                        rel.parent().unwrap_or(rel).display()
                    );
                    over += 1;
                } else {
                    deferred.push(format!("{} = {n} 行", rel.display()));
                }
            }
        }
    }
    if !deferred.is_empty() {
        println!(
            "gate(dialect): 未注册目录超预算,不计违规但**接线前必须收口**:{}",
            deferred.join("; ")
        );
    }
    verdict("dialect", over, &format!("≤{DIALECT_CAP} 行"))
}

/// 宿主体积预算(MiB)。**单源就在这儿**,文档侧由 `facts` 闸对表(键 `exe-budget-mib`)。
/// 出处:DECISIONS D18 的正式候选档「宿主 release exe ≤15 MiB」与 README 的首版目标。
/// 为什么值得钉:2026-12-05 实测 11.94 MiB,离预算只剩 3 MiB,而剩下 34 个托管标的按
/// 实测速率(12-03 的 10.09 → 现在的 11.94,同期第三方包数 549→549 一字未动,
/// 所以 +1.85 MiB 全是自家代码,折 ~0.05 MiB/千行)还要再加约 2 MiB —— 预算不是宽裕。
const EXE_BUDGET_MIB: u64 = 15;

/// 宿主 release 产物的体积闸。
///
/// 纪律:**产物不在就明说跳过**,不拿"没测到"当通过,也不因此把 `check` 判红
/// (`cargo xtask check` 不构建 release,构建是发布动作,不该由闸门逼出来)。
pub fn size() -> i32 {
    let root = workspace_root();
    let exe = root.join("target/release/baigong.exe");
    let bytes = match fs::metadata(&exe) {
        Ok(m) => m.len(),
        Err(_) => {
            println!(
                "gate(size): SKIP —— {} 不在(先跑 cargo build --release -p bg-app 才会测)",
                exe.display()
            );
            return 0;
        }
    };
    let budget = EXE_BUDGET_MIB * 1024 * 1024;
    let mib = bytes as f64 / (1024.0 * 1024.0);
    if bytes > budget {
        println!(
            "gate(size): 违规 —— 宿主 exe {mib:.2} MiB 超预算 {EXE_BUDGET_MIB} MiB(超出 {:.2} MiB)",
            mib - EXE_BUDGET_MIB as f64
        );
        return 1;
    }
    println!(
        "gate(size): OK (宿主 exe {mib:.2} MiB ≤ 预算 {EXE_BUDGET_MIB} MiB,余量 {:.2} MiB)",
        (budget - bytes) as f64 / (1024.0 * 1024.0)
    );
    0
}

/// release 编译档的五条设定 —— 每一条都有下游闸门或机主裁决靠它，改了就红。
///
/// 为什么值得钉：
/// - `panic = "abort"` 是机主裁决 D48②「程序崩了要退出」的**唯一执行机制**。
///   实测(2026-12-06,`tests/crash_scene.rs`)：debug 档走 unwind，UI 线程 panic 后
///   事件循环**继续跑**(14 秒仍在场)；发布版一崩立刻收手，靠的就是这一行。
///   谁"好心"把它改成 unwind 或加 `catch_unwind`，那条裁决就静默失效 —— 所以钉在这儿。
/// - `strip` / `opt-level="s"` / `lto="fat"` / `codegen-units=1` 是 `gate(size)`
///   那个数(实测 12.02 MiB ≤ 15 MiB)的前提。体积闸只测**结果**，这里钉**原因**：
///   少一条就会涨约 1–3 MiB，等 `gate(size)` 响的时候已经分不清是谁干的。
const PROFILE_REQUIRED: &[(&str, &str, &str)] = &[
    (
        "panic",
        "\"abort\"",
        "机主裁决 D48②：崩了就退出，不硬撑着装死",
    ),
    ("strip", "true", "符号表不进产物(gate(size) 的前提)"),
    ("opt-level", "\"s\"", "体积优先档(gate(size) 的前提)"),
    (
        "lto",
        "\"fat\"",
        "跨 crate 内联 + 死代码消除(gate(size) 的前提)",
    ),
    (
        "codegen-units",
        "1",
        "单码制单元,lto 才吃得干净(gate(size) 的前提)",
    ),
];

/// release 档闸门：`[profile.release]` 五条设定逐条对值。
pub fn profile() -> i32 {
    let root = workspace_root();
    let text = match fs::read_to_string(root.join("Cargo.toml")) {
        Ok(t) => t,
        Err(_) => return report("profile", "根 Cargo.toml 读不到"),
    };
    // 只认 [profile.release] 这一段(别把 [profile.dev] 的值当成它的)
    let block = match text
        .split("\n[profile")
        .find(|chunk| chunk.starts_with(".release]"))
    {
        Some(b) => b,
        None => return report("profile", "Cargo.toml 里没有 [profile.release] 段"),
    };
    let mut bad = 0usize;
    for (key, want, why) in PROFILE_REQUIRED {
        let line = block
            .lines()
            .find(|l| l.trim_start().starts_with(&format!("{key} =")));
        match line {
            Some(l) if l.split_once('=').map(|(_, v)| v.trim()) == Some(*want) => {
                println!("gate(profile): {key} = {want} OK —— {why}")
            }
            Some(l) => {
                bad += 1;
                println!(
                    "gate(profile): 违规 —— {key} 不是 {want}(实测 `{}`)，{why}",
                    l.trim()
                );
            }
            None => {
                bad += 1;
                println!("gate(profile): 违规 —— [profile.release] 里没有 {key}，{why}");
            }
        }
    }
    verdict("profile", bad, "release 档五条设定齐")
}

/// 数字单源对照表:`docs/FACTS.md` 的 key ↔ 代码里的常量/条目数。
///
/// 为什么值得把这些数纳进闸门:它们全是**屏上会说话**的数(日志保留几档、最近使用几条、
/// 侧栏几个组、入库几张图标)。文档与代码漂一个,机主按文档排期就排错 —— 与档案 #25
/// ("把工具的显示文本当系统事实")同族,只是方向反过来:这次是代码漂了没人响。
enum Src {
    /// `const NAME: _ = <表达式>;` 取 RHS 求值(支持十进制字面量与 `*`)
    Const(&'static str),
    /// 在 `NAME = …;` 这个声明块内数 `marker` 出现的次数(数组条目/结构体条目)。
    /// 必须限定在块内:整文件数 `GroupMeta {` 会把结构体定义本身也算进去(6 组 → 7)。
    Count(&'static str, &'static str),
    /// 声明块内 `"…"` 字符串常量的个数(数引号除以 2,比挑一个分隔符稳)。
    QuotedItems(&'static str),
}

const FACT_TABLE: &[(&str, &str, Src)] = &[
    (
        "registry-planned",
        "crates/bg-modules/src/registry.rs",
        Src::Const("REGISTRY_PLANNED"),
    ),
    (
        "log-keep-files",
        "crates/bg-kernel/src/logging.rs",
        Src::Const("KEEP_FILES"),
    ),
    (
        "log-max-file-bytes",
        "crates/bg-kernel/src/logging.rs",
        Src::Const("MAX_FILE_BYTES"),
    ),
    (
        "log-max-parts",
        "crates/bg-kernel/src/logging.rs",
        Src::Const("MAX_PARTS"),
    ),
    (
        "log-max-line-bytes",
        "crates/bg-kernel/src/logging.rs",
        Src::Const("MAX_LINE_BYTES"),
    ),
    (
        "download-read-idle-secs",
        "crates/bg-artifact/src/fetch.rs",
        Src::Const("DOWNLOAD_READ_IDLE_SECS"),
    ),
    (
        "recent-max",
        "crates/bg-app/src/settings.rs",
        Src::Const("RECENT_MAX"),
    ),
    (
        "nav-groups",
        "crates/bg-modules/src/registry.rs",
        Src::Count("GROUP_META", "key: \""),
    ),
    (
        "icon-stored",
        "crates/bg-app/src/host_view.rs",
        Src::QuotedItems("ICON_STORED"),
    ),
    (
        "exe-budget-mib",
        "xtask/src/gate.rs",
        Src::Const("EXE_BUDGET_MIB"),
    ),
    (
        "mem-budget-mib",
        "xtask/src/perf.rs",
        Src::Const("MEM_BUDGET_MIB"),
    ),
    (
        "release-probe-releases",
        "xtask/src/release.rs",
        Src::Const("RELEASES_PROBE"),
    ),
];

pub fn facts() -> i32 {
    let root = workspace_root();
    let facts = match fs::read_to_string(root.join("docs/FACTS.md")) {
        Ok(t) => t,
        Err(_) => return report("facts", "docs/FACTS.md 缺失"),
    };
    let mut bad = 0usize;
    let mut cache: Vec<(String, String)> = Vec::new();
    for (key, rel, kind) in FACT_TABLE {
        let src = match cache.iter().find(|(p, _)| p == rel) {
            Some((_, t)) => t.clone(),
            None => match fs::read_to_string(root.join(rel)) {
                Ok(t) => {
                    cache.push((rel.to_string(), t.clone()));
                    t
                }
                Err(_) => {
                    bad += 1;
                    eprintln!("gate(facts): {rel} 缺失(key = {key})");
                    continue;
                }
            },
        };
        let code = match kind {
            Src::Const(name) => extract_expr(&src, name),
            Src::Count(decl, marker) => count_in_block(&src, decl, marker),
            Src::QuotedItems(decl) => count_in_block(&src, decl, "\"").map(|n| n / 2),
        };
        let doc = extract_fact(&facts, key);
        match (code, doc) {
            (Some(c), Some(d)) if c == d => println!("gate(facts): {key} = {c} OK"),
            (c, d) => {
                bad += 1;
                eprintln!("gate(facts): {key} 不一致: 代码 {c:?} vs 文档 {d:?}({rel})");
            }
        }
    }
    if bad == 0 {
        println!("gate(facts): OK ({} 个数字单源全对)", FACT_TABLE.len());
        0
    } else {
        report("facts", &format!("{bad} 个数字与文档不一致"))
    }
}

fn verdict(gate: &str, violations: usize, ok_msg: &str) -> i32 {
    if violations == 0 {
        println!("gate({gate}): OK ({ok_msg})");
        0
    } else {
        println!("gate({gate}): {violations} 处违规");
        1
    }
}

fn report(gate: &str, msg: &str) -> i32 {
    eprintln!("gate({gate}): {msg}");
    1
}

fn extract_fact(src: &str, key: &str) -> Option<u64> {
    let line = src.lines().find(|l| l.contains(key))?;
    let cells: Vec<&str> = line
        .split('|')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    // 表格行: | key | 值 | 说明 | → cells[0]=key, cells[1]=值
    let cell = cells.get(1)?.trim_matches('`');
    let num: String = cell.chars().filter(|c| c.is_ascii_digit()).collect();
    num.parse().ok()
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn member_manifest(root: &Path, crate_name: &str) -> Option<PathBuf> {
    [
        root.join("crates").join(crate_name).join("Cargo.toml"),
        root.join("ui").join(crate_name).join("Cargo.toml"),
        root.join(crate_name).join("Cargo.toml"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

/// 取 `const NAME … = RHS;` 的 RHS 并求值。支持十进制字面量(含 `_` 分隔)与 `*`。
/// 旧实现是"把行里所有数字字符连起来",遇到 `32 * 1024 * 1024` 会得出 3210241024 ——
/// 那正是本闸门要防的漂移的反面:闸门自己算错。
fn extract_expr(src: &str, name: &str) -> Option<u64> {
    let line = src
        .lines()
        .find(|l| l.contains("const") && l.contains(name) && l.contains('='))?;
    let rhs = line.split('=').skip(1).collect::<Vec<_>>().join("=");
    let rhs = rhs.split(';').next().unwrap_or("").trim();
    let mut acc: u64 = 1;
    let mut cur = String::new();
    let mut expect_factor = true;
    for tok in rhs.split_whitespace() {
        if tok == "*" {
            expect_factor = true;
            continue;
        }
        if !expect_factor {
            return None; // 两个数连着写:表达式不认识,宁可报不一致
        }
        cur.clear();
        for c in tok.chars() {
            if c.is_ascii_digit() {
                cur.push(c);
            } else if c != '_' {
                return None; // 不是纯数字(引用了别的常量/函数),不猜
            }
        }
        let n: u64 = cur.parse().ok()?;
        acc *= n;
        expect_factor = false;
    }
    if expect_factor {
        None // 末尾挂了个 `*`
    } else {
        Some(acc)
    }
}

/// 在 `NAME` 的声明(到第一个 `];` 或行尾 `;`)范围内数 `marker`。
/// 找不到声明就返回 None → 闸门报"不一致",而不是悄悄数 0 蒙过去。
fn count_in_block(src: &str, decl: &str, marker: &str) -> Option<u64> {
    let at = src.find(decl)?;
    let tail = &src[at..];
    let end = tail
        .find("];")
        .unwrap_or_else(|| tail.find(';').unwrap_or(tail.len().min(4000)));
    Some(tail[..end].matches(marker).count() as u64)
}
