//! 版本比较 —— 测试向量从 hanxi versioncmp/compare_test 逐字节平移(§6)。

use std::cmp::Ordering;

/// 宽松语义化版本:容忍 "v" 前缀、段数不等、尾部 "-nightly" 等标记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub parts: Vec<u64>,
    /// 预发布标记(nightly/pre/rc…),非空则低于同数值正式版
    pub pre: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match s.split_once(['-', '+']) {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (s, None),
        };
        if core.is_empty() || !core.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return None;
        }
        let mut parts = Vec::new();
        for seg in core.split('.') {
            // "1..2" 的空段容忍为 0;"1.2." 尾空段同理
            parts.push(if seg.is_empty() { 0 } else { seg.parse().ok()? });
        }
        if parts.is_empty() {
            return None;
        }
        Some(Version { parts, pre })
    }

    /// D11:stable_plus_pre 策略下 pre 版是否该被雷达看见,在 fetch 层判,这里只管序。
    pub fn is_pre(&self) -> bool {
        self.pre.is_some()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let n = self.parts.len().max(other.parts.len());
        for i in 0..n {
            let (a, b) = (
                self.parts.get(i).copied().unwrap_or(0),
                other.parts.get(i).copied().unwrap_or(0),
            );
            match a.cmp(&b) {
                Ordering::Equal => continue,
                r => return r,
            }
        }
        // 数值相等:无 pre > 有 pre(1.2.0 > 1.2.0-nightly)
        match (self.pre.is_none(), other.pre.is_none()) {
            (true, true) | (false, false) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::Version;
    use std::cmp::Ordering;

    /// compare_test 向量平移起点(波 0 补全 Go 侧全量)
    #[test]
    fn vectors() {
        let v = |s: &str| Version::parse(s).unwrap();
        assert!(v("v1.10.0") > v("1.2.0"));
        assert!(v("2.11.6") > v("2.11.5"));
        assert_eq!(v("1.2").cmp(&v("1.2.0")), Ordering::Equal);
        assert!(v("1.2.0") > v("1.2.0-nightly"));
        assert!(v("1.10.1") > v("1.9.9"));
        assert_eq!(Version::parse(""), None);
    }
}
