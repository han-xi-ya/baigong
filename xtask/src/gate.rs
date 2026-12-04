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
        &["bg-kernel", "bg-artifact", "bg-process", "bg-win32"],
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

pub fn facts() -> i32 {
    let root = workspace_root();
    let facts = match fs::read_to_string(root.join("docs/FACTS.md")) {
        Ok(t) => t,
        Err(_) => return report("facts", "docs/FACTS.md 缺失"),
    };
    let lib = match fs::read_to_string(root.join("crates/bg-modules/src/registry.rs")) {
        Ok(t) => t,
        Err(_) => return report("facts", "crates/bg-modules/src/registry.rs 缺失"),
    };
    let code = extract_const(&lib, "REGISTRY_PLANNED");
    let doc = extract_fact(&facts, "registry-planned");
    match (code, doc) {
        (Some(c), Some(d)) if c == d => {
            println!("gate(facts): OK (registry-planned = {c})");
            0
        }
        (c, d) => report("facts", &format!("不一致: 代码 {c:?} vs 文档 {d:?}")),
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

fn extract_const(src: &str, name: &str) -> Option<u64> {
    src.lines()
        .find(|l| l.contains("const") && l.contains(name))
        .and_then(|l| {
            l.split('=')
                .nth(1)
                .map(|r| r.chars().filter(|c| c.is_ascii_digit()).collect::<String>())
        })
        .and_then(|n| n.parse().ok())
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
