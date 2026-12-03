//! Spec —— 一个托管模块的全部差异面(ARCHITECTURE §3)。
//! 35 份复制粘贴塌缩成 35 份数据:能进 spec 的绝不进代码。

use serde::{Deserialize, Serialize};

/// 版本列表来源。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Source {
    /// GitHub Releases(owner/name + asset 正则)
    Github { owner: String, name: String },
    /// 官网列表页(HTML 链接扫描;snipaste 型)+ 可选校验清单(sha1.txt 类)
    Site {
        feed_url: String,
        manifest_url: Option<String>,
    },
    /// 多通道(stable/nightly,如 openidea;双通道形态直接受益)
    Channels { channels: Vec<Channel> },
    /// 服务型无版本面(仅钉版本安装,如 piik/douzy)
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub name: String, // "stable" | "nightly" | "preview"
    pub source: Source,
    /// D11:stable_only | stable_plus_pre
    pub radar: RadarPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RadarPolicy {
    #[default]
    StableOnly,
    StablePlusPre,
}

/// 资产形态与匹配规则。pattern = 大小写不敏感 glob(`*` 通配,其余字面;零 regex 依赖)。
/// 引擎 [`AssetRule::pick`] 是唯一执行面(纪律 2:差异只进数据)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AssetRule {
    /// zip 便携(airsnip: "airsnip-*-win-x64.zip")
    PortableZip {
        pattern: String,
    },
    Portable7z {
        pattern: String,
    },
    /// RAR5(heukms,SPIKE S3)
    PortableRar5 {
        pattern: String,
    },
    /// MSI:keyviz/piclite —— msiexec 静默装/卸,无 version/ 目录语义
    Msi {
        pattern: String,
    },
    /// NSIS:recordly —— /S 静默,注册表卸载表兜底
    Nsis {
        pattern: String,
    },
    /// MSIX:nanazip(D5)
    Msix {
        pattern: String,
    },
    /// 只有安装器:装完即走(eartrumpet 直装渠道 ~400 行方言的入口)
    InstallerOnly {
        pattern: String,
    },
}

impl AssetRule {
    /// glob 模式(各变体统一取法;InstallerOnly 无资产面时为提示串)。
    pub fn pattern(&self) -> &str {
        match self {
            AssetRule::PortableZip { pattern }
            | AssetRule::Portable7z { pattern }
            | AssetRule::PortableRar5 { pattern }
            | AssetRule::Msi { pattern }
            | AssetRule::Nsis { pattern }
            | AssetRule::Msix { pattern }
            | AssetRule::InstallerOnly { pattern } => pattern,
        }
    }

    /// 从 release 资产挑下载目标:glob 匹配 + 版本号必须出现在名字里(防下错通道)。
    pub fn pick<'a>(
        &self,
        assets: &'a [super::fetch::Asset],
        version: &str,
    ) -> Option<&'a super::fetch::Asset> {
        let pat = match self {
            AssetRule::PortableZip { pattern }
            | AssetRule::Portable7z { pattern }
            | AssetRule::PortableRar5 { pattern }
            | AssetRule::Msi { pattern }
            | AssetRule::Nsis { pattern }
            | AssetRule::Msix { pattern }
            | AssetRule::InstallerOnly { pattern } => pattern,
        };
        let ver = version.trim_start_matches('v').to_lowercase();
        assets.iter().find(|a| {
            glob_match(pat, &a.name) && (ver.is_empty() || a.name.to_lowercase().contains(&ver))
        })
    }
}

/// 大小写不敏感 glob:`*` 任意串,其余字面。星号切段:首段前缀锚定、
/// 中段顺序 find、末段后缀锚定(无星号 = 全等)。
/// 语义限制:中段不回溯——对资产名挑选足够(真选择另有版本闸+摘要校验双保险)。
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p = pattern.to_lowercase();
    let n = name.to_lowercase();
    if !p.contains('*') {
        return p == n;
    }
    let segs: Vec<&str> = p.split('*').collect();
    let mut rest = match n.strip_prefix(segs[0]) {
        Some(r) => r,
        None => return false,
    };
    for s in &segs[1..segs.len() - 1] {
        match rest.find(s) {
            Some(i) => rest = &rest[i + s.len()..],
            None => return false,
        }
    }
    rest.ends_with(segs[segs.len() - 1])
}

/// 解包后布局定位:前缀过滤 + 锚点文件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    /// 目录名前缀过滤("openidea_"),空 = 不过滤
    pub tree_prefix: String,
    /// 锚点:解包树里必须存在的文件(相对),用于剥壳定位根目录。"Snipaste.exe" | "portable.ini"
    pub anchor: String,
    /// 锚点找不到的回退(单层包装剥离后重试)
    pub fallback: Option<String>,
}

/// 进程托管规则(与 bg-process 共享的纯数据,不依赖 windows)。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessRule {
    /// 相对落位根的 exe(锚点即 exe 时同值)
    pub exe: String,
    pub args: Vec<String>,
    /// 唤窗:窗口类名(主),标题模糊(次)
    pub window_class: Option<String>,
    pub window_title_like: Option<String>,
    /// 全局单实例 mutex 名(有则 external 分档判定用)
    pub mutex: Option<String>,
    /// 信使协议(quicklook 管道 / papertodo COPYDATA)
    pub messenger: Option<Messenger>,
    /// 数据重定位(data_relocate quirk 的执行参数)
    pub data_relocate: Option<DataRelocate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Messenger {
    /// WM_COPYDATA:dwData 判别 + UTF-16 载荷(bg-process::msghost 编解码)
    CopyData { message_base: u32 },
    /// 命名管道服务端(baigong 起 server 等工具连,或反向)
    NamedPipe { name: String },
    /// 向 window_class 指定的隐藏消息窗投 WM_COMMAND(wparam=命令 ID);
    /// airsnip/snipaste 类"模拟托盘菜单点击"协议,命令 ID 表在模块方言。
    WinCommand,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataRelocate {
    /// 工具的默认数据目录(重定向前的落点)
    pub native_dir: Option<String>,
    /// 重定向手段:portable_ini | junction | env | cli_flag
    pub via: RelocateVia,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum RelocateVia {
    PortableIni,
    Junction,
    EnvVar,
    CliFlag,
}

/// 更新检查规则。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRule {
    pub radar: RadarPolicy,
    /// 版本串里要剔除的噪声("-win64" 之类)
    pub strip_suffixes: Vec<String>,
}

/// 模块怪癖位集合(hanxi 各模块 if 分支的数据化)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Quirks(u32);

impl Quirks {
    pub const ELEVATE: Quirks = Self::bit(0);
    pub const SINGLE_INSTANCE_GLOBAL: Quirks = Self::bit(1);
    pub const DATA_RELOCATE: Quirks = Self::bit(2);
    pub const EXTERNAL_INSTANCES: Quirks = Self::bit(3);
    pub const HIDDEN_DEFAULT: Quirks = Self::bit(4);
    pub const NO_KILL_ON_EXIT: Quirks = Self::bit(5);

    const fn bit(n: u32) -> Self {
        Self(1 << n)
    }
    pub const fn contains(self, other: Quirks) -> bool {
        self.0 & other.0 == other.0
    }
    pub const fn union(self, other: Quirks) -> Quirks {
        Self(self.0 | other.0)
    }
}

/// 单模块完整描述 —— bg-modules 的 spec.rs 只实例化这个结构。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spec {
    /// "snipaste" —— 兼作 versions/<id>/ 目录名与 RPC 路由键
    pub id: &'static str,
    pub name_cn: &'static str,
    pub source: Source,
    pub asset: AssetRule,
    pub layout: Layout,
    pub process: ProcessRule,
    pub update: UpdateRule,
    pub quirks: Quirks,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_matches_real_asset_shapes() {
        assert!(glob_match(
            "airsnip-*-win-x64.zip",
            "AirSnip-v1.1.1-win-x64.ZIP"
        ));
        assert!(!glob_match(
            "airsnip-*-win-x64.zip",
            "airsnip-v1.1.1-win-x64.exe"
        ));
        assert!(!glob_match("airsnip-*-win-x64.zip", "latest.json"));
        assert!(glob_match(
            "frp_*windows_amd64*.zip",
            "frp_0.61.1_windows_amd64.zip"
        ));
        assert!(glob_match("snipaste*x64*.zip", "Snipaste-210-x64.zip"));
        assert!(glob_match("latest.zip", "Latest.zip")); // 无星号全等
        assert!(!glob_match("latest.zip", "latest.zip.bak"));
    }

    #[test]
    fn pick_requires_version_in_name() {
        let mk = |n: &str| super::super::fetch::Asset {
            name: n.into(),
            url: String::new(),
            browser: None,
            size: None,
            digest: None,
        };
        let assets = vec![
            mk("airsnip-v1.1.1-win-x64.exe"),
            mk("airsnip-v1.1.1-win-x64.zip"),
            mk("latest.json"),
        ];
        let rule = AssetRule::PortableZip {
            pattern: "airsnip-*-win-x64.zip".into(),
        };
        let got = rule.pick(&assets, "v1.1.1").unwrap();
        assert_eq!(got.name, "airsnip-v1.1.1-win-x64.zip");
        assert!(
            rule.pick(&assets, "9.9.9").is_none(),
            "版本号不在名字 = 不选"
        );
    }

    #[test]
    fn quirks_bitops() {
        let q = Quirks::ELEVATE.union(Quirks::DATA_RELOCATE);
        assert!(q.contains(Quirks::ELEVATE));
        assert!(!q.contains(Quirks::SINGLE_INSTANCE_GLOBAL));
    }
}
