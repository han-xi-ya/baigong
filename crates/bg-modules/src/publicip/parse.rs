//! 正文 → IP 的提取件(对应 hanxi `service.go:243-256` 的两条解析支)。
//!
//! 纯函数、零 IO、零依赖(仓里没有 regex 可用,也不该为两行模式引一枚——手写的
//! 边界规则比正则更贴"不造假"这条红线)。**与旧仓的两条已裁偏差**:
//! 1. v4:旧仓 `FindString` 会在数字串 `1234.5.6.7` 里从第 2 位起抠出 `234.5.6.7`
//!    (RE2 最左回溯;`service.go:87`),百工要求候选段**左边不接数字/点**——
//!    把 `1234` 折成 `234` 是拿脏输入编地址,与"绝不静默吞错"(:195)同一族的
//!    反向问题:**绝不静默造对**;
//! 2. v6:旧仓靠 `net.ParseIP` + `To4()==nil` 双判(`service.go:252-254`),其中
//!    `::ffff:1.2.3.4` 这类 **IPv4 映射/兼容形态** Go 判成"To4 非空"而被拒——
//!    本件等价复现:前 6 组全零且第 7 组 ∈ {0, 0xffff} 一律不算 v6(它是 v4 换了身衣服)。
//!
//! 提取规则对齐旧仓:文本里**第一个**合法候选即返回(旧仓 v4 取首个 regex 命中 :243-247,
//! v6 逐词扫取首个 ParseIP 通过者 :249-256);旧仓 v4 的"首个 regex 命中但不合法就整体
//! 失败"(FindString 只取第一发)百工改成"首个**合法**命中"(对 `999.1.1.1 后面跟 1.2.3.4`
//! 这类正文更宽容,不改变任何真源的行为——偏差记入汇报)。

/// 从任意正文提取第一个合法 IPv4(点分四段,每段 1-3 位十进制且 ≤255;
/// 段与段之间必须紧跟点、整体两侧不得粘连数字或点——见文件头注偏差 ①)。
pub fn extract_ipv4(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // 候选起点:左侧必须是数字/点以外的东西(或串首)。
        if i > 0 && (b[i - 1].is_ascii_digit() || b[i - 1] == b'.') {
            i += 1;
            continue;
        }
        if let Some((addr, end)) = scan_v4_at(b, i) {
            // 候选段尾:右侧不得粘连数字或点(`1.2.3.40000` 不算命中 1.2.3.400 之外的东西)。
            if end < b.len() && (b[end].is_ascii_digit() || b[end] == b'.') {
                i = end;
                continue;
            }
            return Some(addr);
        }
        // 起点不合法:跳到本段(数字+点)结尾再找下一个起点。
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
            i += 1;
        }
    }
    None
}

/// 自 `start` 起读"数字.数字.数字.数字"(每段 1-3 位、值 ≤255),返回(规范化串, 尾偏移)。
fn scan_v4_at(b: &[u8], start: usize) -> Option<(String, usize)> {
    let mut pos = start;
    let mut octets: Vec<String> = Vec::with_capacity(4);
    for n in 0..4usize {
        let mut digits = 0usize;
        let mut val = 0u16;
        while pos < b.len() && b[pos].is_ascii_digit() && digits < 3 {
            val = val * 10 + (b[pos] - b'0') as u16;
            digits += 1;
            pos += 1;
        }
        if digits == 0 || val > 255 {
            return None;
        }
        // 三位以上数字开头(如 `1234.`)在旧仓会被回溯成 `234.`——本件不回溯(偏差 ①):
        // 消费掉连续数字后若仍留数字,判该候选非法。
        if pos < b.len() && b[pos].is_ascii_digit() {
            return None;
        }
        octets.push(val.to_string());
        // 前三段后必须有点;最后一段后不要求(尾侧粘连由调用方判)。
        if n < 3 {
            if pos >= b.len() || b[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
    }
    Some((octets.join("."), pos))
}

/// 从任意正文提取第一个合法 IPv6(对齐旧仓 `:249-251`:按空白切词,逐词剥
/// `[](),:;"'` 再解析;含冒号的词才进解析)。返回**规范化**(小写、去前导零、
/// 最长零段压 `::`)的字符串;IPv4 映射/兼容形态按偏差 ② 拒。
pub fn extract_ipv6(text: &str) -> Option<String> {
    for word in text.split_whitespace() {
        let token = word.trim_matches(|c: char| "[](),:;\"'".contains(c));
        if token.is_empty() || !token.contains(':') {
            continue;
        }
        if let Some(groups) = parse_ipv6_groups(token) {
            if is_v4_shaped(groups) {
                continue;
            }
            return Some(canonical_v6(groups));
        }
    }
    None
}

/// 词法级 IPv6 解析:至多一个 `::`;每组 1-4 位十六进制;末组可为嵌入的
/// 点分四段(占两组,`1:2:3:4:5:6:1.2.3.4` 形);总组数必须恰好补足 8。
fn parse_ipv6_groups(s: &str) -> Option<[u16; 8]> {
    if s.contains('%') {
        // zone ID(fe80::1%eth0):旧仓 net.ParseIP 同样拒(:252),照办。
        return None;
    }
    let (head, tail) = match s.split_once("::") {
        Some((h, t)) => {
            if t.contains("::") {
                return None; // 两个 `::`
            }
            let head = parse_groups(h)?;
            let tail = if t.is_empty() {
                Vec::new()
            } else {
                parse_groups(t)?
            };
            if head.len() + tail.len() >= 8 {
                return None; // `::` 至少替一组
            }
            (head, tail)
        }
        None => {
            let head = parse_groups(s)?;
            if head.len() != 8 {
                return None;
            }
            (head, Vec::new())
        }
    };
    let mut out = [0u16; 8];
    for (i, g) in head.iter().enumerate() {
        out[i] = *g;
    }
    let skip = 8 - tail.len();
    for (i, g) in tail.iter().enumerate() {
        out[skip + i] = *g;
    }
    Some(out)
}

/// 解析 `:` 分隔的组串(允许空串 = 零组);末元素可为点分四段(展开成两组)。
fn parse_groups(s: &str) -> Option<Vec<u16>> {
    if s.is_empty() {
        return Some(Vec::new());
    }
    let parts: Vec<&str> = s.split(':').collect();
    let mut out: Vec<u16> = Vec::with_capacity(parts.len() + 1);
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() {
            return None; // 非 `::` 形态的空组(`1::2::3` 已在外层挡,`1::2:` 落这里)
        }
        if p.contains('.') {
            // 只允许出现在**整个串的最末**且为合法 v4(旧仓 To16 语义等价)。
            if i + 1 != parts.len() {
                return None;
            }
            let v4 = extract_ipv4(p)?;
            let mut oct = [0u8; 4];
            for (slot, seg) in v4.split('.').enumerate() {
                oct[slot] = seg.parse::<u8>().ok()?;
            }
            out.push(((oct[0] as u16) << 8) | oct[1] as u16);
            out.push(((oct[2] as u16) << 8) | oct[3] as u16);
            continue;
        }
        if p.len() > 4 || !p.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        out.push(u16::from_str_radix(p, 16).ok()?);
    }
    Some(out)
}

/// 偏差 ②:前 6 组全零且第 7 组 ∈ {0(兼容), 0xffff(映射)} ⇒ 这"v6"其实是 v4,
/// 旧仓 `To4()==nil` 同款拒判(`service.go:252-253`)。
fn is_v4_shaped(g: [u16; 8]) -> bool {
    g[..6].iter().all(|x| *x == 0) && (g[6] == 0 || g[6] == 0xffff)
}

/// 规范化输出:小写、去前导零、**最长**(同长取最先)≥2 组零段压 `::`
/// (Go `net.IP.String` 的选段规则)。
fn canonical_v6(g: [u16; 8]) -> String {
    let mut best = (usize::MAX, 0usize);
    let mut i = 0usize;
    while i < 8 {
        if g[i] == 0 {
            let mut j = i;
            while j < 8 && g[j] == 0 {
                j += 1;
            }
            if j - i >= 2 && (best.0 == usize::MAX || j - i > best.1) {
                best = (i, j - i);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let hex = |gs: &[u16]| -> String {
        gs.iter()
            .map(|x| format!("{x:x}"))
            .collect::<Vec<String>>()
            .join(":")
    };
    if best.0 == usize::MAX {
        return hex(&g);
    }
    // `::` 两侧各按组拼;任一侧为空时天然得 "::x" / "x::" / "::"(全零)。
    format!("{}::{}", hex(&g[..best.0]), hex(&g[best.0 + best.1..]))
}
