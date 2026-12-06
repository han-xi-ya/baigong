//! 通道 → 接缝的投影件:扁平化、版本线归一、严格比较与"本机线置顶"。
//!
//! 为什么单拆一枚:这四件事在旧仓分处 `remoteversion/ordering.go` 与各家的 `compare.go`,
//! 而百工的调度层只该负责"端点 + 解析";投影口径(拿哪条通道当"最新"、本机线怎么置顶)
//! 是**另一条判据链**,合在 `mod.rs` 里会让调度件与比较件互相改写而没人看得住。

use std::cmp::Ordering;

use super::{dotnet, git, go, java, node, python, Channel};

/// 通道 → 接缝要的扁平版本行(旧仓 `channels[i].Releases[0]` 的取法;顺序 = 通道序)。
pub fn flatten(channels: &[Channel], stale: bool) -> Vec<crate::envcheck::collect::Release> {
    channels
        .iter()
        .flat_map(|c| c.releases.iter())
        .map(|r| crate::envcheck::collect::Release {
            version: r.version.clone(),
            published: r.published.clone(),
            stale,
        })
        .collect()
}

/// 本机版本线(`remoteversion/ordering.go:7-11` 里 `lineOf` 的家系版本;
/// 解析不出 → 空串,调用方维持原序)。**注意与 `facts::version_line` 的差别**:
/// 那枚是屏上展示用的"取前两段"近似,这里逐字用各家 `compare.go` 的严格形态
/// (java 的 `1.8.0_402` 在旧仓归一成 `8`,近似版会给出 `1`)。
pub fn version_line(tool: &str, raw: &str) -> String {
    match tool {
        "go" => go::version_line(raw),
        "node" => node::version_line(raw),
        "python" => python::version_line(raw),
        "dotnet" => dotnet::version_line(raw),
        "java" => java::version_line(raw),
        _ => String::new(),
    }
}

/// 逐家严格比较(旧仓各家 `Compare`:任一侧解不出 → None,`relation_for` 据此落 Unknown)。
pub fn compare(tool: &str, a: &str, b: &str) -> Option<Ordering> {
    match tool {
        "git" => git::compare(a, b),
        "go" => go::compare(a, b),
        "node" => node::compare(a, b),
        "python" => python::compare(a, b),
        "dotnet" => dotnet::compare(a, b),
        "java" => java::compare(a, b),
        _ => None,
    }
}

/// 本机版本线所在的通道置顶(逐字旧仓 `remoteversion/ordering.go:7-31`:
/// 少于两条不动;本机线解不出不动;稳定移动,其余通道保持相对次序)。
pub fn prioritize_local_line(channels: &mut Vec<Channel>, local: &str, tool: &str) {
    if channels.len() < 2 {
        return;
    }
    let line = version_line(tool, local);
    if line.is_empty() {
        return;
    }
    for i in 0..channels.len() {
        let head_line = version_line(tool, channels[i].head());
        if head_line != line {
            continue;
        }
        if i == 0 {
            return;
        }
        let picked = channels.remove(i);
        channels.insert(0, picked);
        return;
    }
}
