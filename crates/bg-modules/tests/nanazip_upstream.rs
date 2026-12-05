//! nanazip **上游事实**的离线判据(TASKS-NANAZIP §8.2 第 6 项)。
//!
//! 钉的四件事:资产名形制、摘要口径、双层 bundle 的架构规则、身份三元组现值。
//! **零网络、零 IO**:上游事实由 2026-12-06 一次只读取证冻结成下面的表 ——
//! `GET https://api.github.com/repos/M2Team/NanaZip/releases?per_page=100`
//! (该仓库 release 总数 57 条,一页取完,即 NanaZip 全部发布史)的 `assets` 数组逐字摘录;
//! 发布正文的 `SHA-256:` 段与本机 `Get-AppxPackage` / `Get-AppxPackageManifest` 只读回查
//! 是另外两个互不为来源的证物。表里的值与代码里的常量**来源不同**,所以这些断言不是
//! 同义反复:常量漂移即红。真装/真卸不在这里验 —— 见 `crates/bg-app/tests/pkgchan_readonly.rs`
//! 与 `crates/bg-win32/tests/apppackage.rs`;本文件只管"写死的上游事实还对不对"。
//!
//! 表只做三列事实:资产名原文、GitHub `digest` 的十六进制原文(`digests: None` = 该 release
//! 的响应里**没有** `digest` 字段)、以及期望落点。体积与 `browser_download_url` 也取到了,
//! 但本文件不核它们,故不入表(免得变成无人维护的装饰数据)。
#![allow(clippy::type_complexity)]

use bg_artifact::fetch::{Asset, Release};
use bg_artifact::msix;
use bg_artifact::releaseinfo::{digest_grade, DigestGrade};
use bg_artifact::spec::glob_match;
use bg_modules::nanazip::{self, spec, Rejection};

/// 一条 release 的期望落点(期望是**判据结论**,不是源码常量复读)。
enum Expect {
    /// 四段 stable tag + 精确名命中 + 摘要合规 ⇒ 入列,并钉住命中资产与 sha256
    Listed(&'static str, &'static str),
    /// 拒于 prerelease 标志(第 2 重闸)
    Prerelease,
    /// 拒于四段 tag 形状闸(第 3 重闸)
    TagShape,
    /// 精确名与 tag 形状都过,但 GitHub 无 `digest` ⇒ 摘要硬闸拒(宁缺毋假,不降级放行)
    NoDigest,
}

struct Upstream {
    published: &'static str,
    tag: &'static str,
    prerelease: bool,
    expect: Expect,
    /// 资产名原文(顺序即 API 响应顺序)
    assets: &'static [&'static str],
    /// 与 `assets` 同序的 `digest` 十六进制原文;`None` = 整个 release 没有该字段
    digests: Option<&'static [&'static str]>,
}

/// 2026-12-06 取证冻结的 release 清单(覆盖:当前 stable 线、stable/preview 双挂的 release、
/// preview-only 线、`digest` 铺开后的首个 stable release、无摘要的旧线、
/// 以及改用包族名拼资产名的 2021-2023 历史线)。
static CORPUS: &[Upstream] = &[
    // —— 现役 stable 线:自 7.0.1832.0 起同一 release 并列挂两套通道资产 ——
    Upstream {
        published: "2026-10-26",
        tag: "7.0.1882.0",
        prerelease: false,
        expect: Expect::Listed(
            "NanaZip_7.0.1882.0.msixbundle",
            "c32c33e5a59a0d02db89f1e85889f942cd7b22ad81110289214187c20e2b6168",
        ),
        assets: &[
            "NanaZipPreview_7.0.1882.0.msixbundle",
            "NanaZipPreview_7.0.1882.0.xml",
            "NanaZipPreview_7.0.1882.0_Binaries.zip",
            "NanaZipPreview_7.0.1882.0_DebugSymbols.zip",
            "NanaZip_7.0.1882.0.msixbundle",
            "NanaZip_7.0.1882.0.xml",
            "NanaZip_7.0.1882.0_Binaries.zip",
            "NanaZip_7.0.1882.0_DebugSymbols.zip",
        ],
        digests: Some(&[
            "73ed4a546ecc792219e60447d906e18ebc35b241c48bbcc30fd2f0e2850a01da",
            "f03a1280735c0f20650b1dc0d8435eb5f1664fef75e6ac44bbd23077334967a2",
            "df087c001a332c628e10ce50b95fbbef7667e3c6a87f48640e9f75b2e2211a7b",
            "680ac0f5f8ada73b7817745de0ea4c161acbace270c6c94ea5e23bcd97f6b892",
            "c32c33e5a59a0d02db89f1e85889f942cd7b22ad81110289214187c20e2b6168",
            "34cbf10a0b737ad237eba0560e6a71b3df2b61d9bfaf4409bafbdca9a7d1c6a9",
            "19d98f24697f6115fc6e788cdf675e52b4b35be9916f91457a76dd32ef00e53a",
            "8a4b5946f3e67674ec45fbfa9fce5cb4b04ac1cc4bf2832d44120171e0221488",
        ]),
    },
    Upstream {
        published: "2026-10-22",
        tag: "7.0.1873.0",
        prerelease: false,
        expect: Expect::Listed(
            "NanaZip_7.0.1873.0.msixbundle",
            "2ffe123a634517b393ec04d54f7c1234a0ff9674ac37b119414ca6ae3c458adf",
        ),
        assets: &[
            "NanaZipPreview_7.0.1873.0.msixbundle",
            "NanaZip_7.0.1873.0.msixbundle",
            "NanaZip_7.0.1873.0.xml",
            "NanaZip_7.0.1873.0_Binaries.zip",
        ],
        digests: Some(&[
            "b04a3d4a650a1c7f2e3480b54ce9fbf9ecce3390e6a560e9abf6616bfda702ad",
            "2ffe123a634517b393ec04d54f7c1234a0ff9674ac37b119414ca6ae3c458adf",
            "6a4f3a64ee34bf176875e4af7d19d328027fa789b7e2d92b7de14d3464fdeac3",
            "31d662a88dba98aa90c5a8cb857b95faa48cd79c618b5c582f2ee013642065c0",
        ]),
    },
    Upstream {
        published: "2026-09-06",
        tag: "7.0.1832.0",
        prerelease: false,
        expect: Expect::Listed(
            "NanaZip_7.0.1832.0.msixbundle",
            "10ce4246ea9efc0dcc7780e676cdcc6c7c74eca0abeb19a5ea76f384d9be2a75",
        ),
        assets: &[
            "NanaZipPreview_7.0.1832.0.msixbundle",
            "NanaZip_7.0.1832.0.msixbundle",
            "NanaZip_7.0.1832.0_Binaries.zip",
        ],
        digests: Some(&[
            "9c562d62930ac57c70775304f8cf9646dd974cb4e30c089c7f89a95fc781aa81",
            "10ce4246ea9efc0dcc7780e676cdcc6c7c74eca0abeb19a5ea76f384d9be2a75",
            "3cfd7745e87e1b8409a467f08dafdbd51d5c666d9df82c2770d38639ad31f910",
        ]),
    },
    // —— 6.5 / 6.0 线:stable release 只挂 `NanaZip_*`(preview 在各自的 prerelease tag 上)——
    Upstream {
        published: "2026-08-06",
        tag: "6.5.1800.0",
        prerelease: false,
        expect: Expect::Listed(
            "NanaZip_6.5.1800.0.msixbundle",
            "0c2648eb0f52a52697fd9c3efa8fd292226c76817e0ce7f87444b91ed9593012",
        ),
        assets: &[
            "NanaZip_6.5.1800.0.msixbundle",
            "NanaZip_6.5.1800.0.xml",
            "NanaZip_6.5.1800.0_Binaries.zip",
            "NanaZip_6.5.1800.0_DebugSymbols.zip",
        ],
        digests: Some(&[
            "0c2648eb0f52a52697fd9c3efa8fd292226c76817e0ce7f87444b91ed9593012",
            "b15100b777df98dc8c9b722ef73f1d70506f1a2bca64bb68ef490770c0e6ec23",
            "1d88de817a934ede8c7191b37562cd0da0e4e73ab4046b37ae52fe5661774a82",
            "6ef420fae7321427918ed5f08ac9ca9d85de85f06035a8bf8e13d5b5dd7db3ef",
        ]),
    },
    // —— 2026-02-18:stable 线上 `digest` 开始在场(仓库维度自 2025-09-01 起铺开,
    // 且逐 release 齐有齐无:57 条里 23 有 / 34 无)——
    Upstream {
        published: "2026-02-18",
        tag: "6.0.1632.0",
        prerelease: false,
        expect: Expect::Listed(
            "NanaZip_6.0.1632.0.msixbundle",
            "40b2b58f6640c50c1c26ae669cddfd710394781f8535c3bfa4a80c35469d690f",
        ),
        assets: &[
            "NanaZip_6.0.1632.0.msixbundle",
            "NanaZip_6.0.1632.0.xml",
            "NanaZip_6.0.1632.0_Binaries.zip",
            "NanaZip_6.0.1632.0_DebugSymbols.zip",
        ],
        digests: Some(&[
            "40b2b58f6640c50c1c26ae669cddfd710394781f8535c3bfa4a80c35469d690f",
            "32248dc5ce0069878135ef8ce86105bdad08cdc1be3392c6e5237c0d71204fdd",
            "1d48b6135fc6395438e38eda13d591cc78c26e148b19a9862f2b922b3cfd2dab",
            "6e2cc02bce1510ae5cc4b40b418a1a17262ad0170d9516273e7b1bc073e47437",
        ]),
    },
    // —— preview 通道:四段 tag 但**只有** `NanaZipPreview_*`,靠 prerelease 标志挡 ——
    Upstream {
        published: "2026-08-06",
        tag: "7.0.1800.0",
        prerelease: true,
        expect: Expect::Prerelease,
        assets: &[
            "NanaZipPreview_7.0.1800.0.msixbundle",
            "NanaZipPreview_7.0.1800.0.xml",
            "NanaZipPreview_7.0.1800.0_Binaries.zip",
        ],
        digests: Some(&[
            "f4642a76dcd39517e03a88dce9bc3beaad0b968c0f38c995c917639343978466",
            "6329ded2f1a74c32417c73850266afd5d90bc778610e9fa9026a3627b40924fb",
            "f983362290b65fc9708c064099e3bc1047d50337e865212015f391ad2313687c",
        ]),
    },
    // —— 形制正确但 GitHub 响应没有 `digest` 字段 ⇒ 摘要硬闸拒 ——
    Upstream {
        published: "2025-02-17",
        tag: "5.0.1263.0",
        prerelease: false,
        expect: Expect::NoDigest,
        assets: &[
            "NanaZip_5.0.1263.0.msixbundle",
            "NanaZip_5.0.1263.0.xml",
            "NanaZip_5.0.1263.0_DebugSymbols.zip",
        ],
        digests: None,
    },
    Upstream {
        published: "2024-08-15",
        tag: "3.1.1080.0",
        prerelease: false,
        expect: Expect::NoDigest,
        assets: &[
            "NanaZip_3.1.1080.0.msixbundle",
            "NanaZip_3.1.1080.0.xml",
            "NanaZip_3.1.1080.0_DebugSymbols.zip",
        ],
        digests: None,
    },
    // —— 历史线 A:三段 tag + 资产版本 ≠ tag(精确名 `NanaZip_3.0.996.msixbundle` 本就不存在)——
    Upstream {
        published: "2024-05-22",
        tag: "3.0.996",
        prerelease: false,
        expect: Expect::TagShape,
        assets: &[
            "NanaZip_3.0.996.0.msixbundle",
            "NanaZip_3.0.996.0.xml",
            "NanaZip_3.0.996.0_DebugSymbols.7z",
        ],
        digests: None,
    },
    // —— 历史线 B:2021-10~2023-09 的资产名是**包族名形制**
    // `40174MouriNaruto.NanaZip_<ver>_gnj4mf6z9tkrc.msixbundle`(该形制全历史 19 条资产:
    // 6 条 stable 通道 + 13 条 preview 通道;所在 tag 一律非四段 ⇒ 形状闸先挡,精确名闸无从误放;
    // 名字里的哈希后缀同时是身份三元组的旁证)——
    Upstream {
        published: "2022-11-25",
        tag: "2.0.450",
        prerelease: false,
        expect: Expect::TagShape,
        assets: &[
            "40174MouriNaruto.NanaZip_2.0.450.0_gnj4mf6z9tkrc.msixbundle",
            "NanaZipPackage_2.0.450.0_x86_x64_arm64.msixbundle_Windows10_PreinstallKit.zip",
        ],
        digests: None,
    },
    Upstream {
        published: "2021-12-08",
        tag: "1.0",
        prerelease: false,
        expect: Expect::TagShape,
        assets: &["40174MouriNaruto.NanaZip_1.0.95.0_gnj4mf6z9tkrc.msixbundle"],
        digests: None,
    },
    // —— 历史线 C:早期只有预安装包 + 签名证书,`x86_x64_arm64` 直接写在资产名里 ——
    Upstream {
        published: "2021-09-25",
        tag: "1.0-Preview1",
        prerelease: true,
        expect: Expect::Prerelease,
        assets: &[
            "MouriNaruto.cer",
            "NanaZipPackage_1.0.25.0_x86_x64_arm64.msixbundle",
        ],
        digests: None,
    },
];

/// 当前 stable(7.0.1882.0)**发布正文**里的 SHA-256 段,逐字摘录 —— 正文成对给出
/// `- MSIX Package: NanaZip_7.0.1882.0.msixbundle` 与 `  - SHA-256: <hex>`,
/// 即"作者自己发布的校验值"这一独立来源(与 GitHub API `digest` 互不为来源)。
/// 两表按序配对(`.xml` 在正文里标作 **License XML**,`_Binaries.zip` 标作 Portable package)。
const BODY_NAMES: &[&str] = &[
    "NanaZip_7.0.1882.0.msixbundle",
    "NanaZip_7.0.1882.0.xml",
    "NanaZip_7.0.1882.0_Binaries.zip",
    "NanaZip_7.0.1882.0_DebugSymbols.zip",
    "NanaZipPreview_7.0.1882.0.msixbundle",
];
const BODY_SHA256: &[&str] = &[
    "c32c33e5a59a0d02db89f1e85889f942cd7b22ad81110289214187c20e2b6168",
    "34cbf10a0b737ad237eba0560e6a71b3df2b61d9bfaf4409bafbdca9a7d1c6a9",
    "19d98f24697f6115fc6e788cdf675e52b4b35be9916f91457a76dd32ef00e53a",
    "8a4b5946f3e67674ec45fbfa9fce5cb4b04ac1cc4bf2832d44120171e0221488",
    "73ed4a546ecc792219e60447d906e18ebc35b241c48bbcc30fd2f0e2850a01da",
];

/// 本机 2026-12-06 只读回查的在册包事实(`Get-AppxPackage -Name 40174MouriNaruto.NanaZip` 与
/// `Get-AppxPackageManifest` 的 Applications/Application@Id;`SignatureKind=Store`,
/// 版本 7.0.1882.0 == 当时的上游最新 stable tag ⇒ 代表"当前上游包"的身份面)。
const REGISTERED_FULL_NAME: &str = "40174MouriNaruto.NanaZip_7.0.1882.0_x64__gnj4mf6z9tkrc";
const REGISTERED_PUBLISHER: &str = "CN=E310A153-74A9-4D81-800B-857A8D58408A";
const REGISTERED_APP_IDS: &[&str] = &["NanaZip.Modern", "NanaZip.Console", "NanaZip.Windows"];
const REGISTERED_AUMID: &str = "40174MouriNaruto.NanaZip_gnj4mf6z9tkrc!NanaZip.Modern";

fn to_release(u: &'static Upstream) -> Release {
    Release {
        version: u.tag.to_string(),
        tag: u.tag.to_string(),
        pre_release: u.prerelease,
        published_at: Some(u.published.to_string()),
        assets: u
            .assets
            .iter()
            .enumerate()
            .map(|(i, name)| Asset {
                name: name.to_string(),
                url: format!("https://api.github.com/repos/M2Team/NanaZip/releases/assets/{i}"),
                browser: Some(format!(
                    "https://github.com/M2Team/NanaZip/releases/download/{}/{}",
                    u.tag, name
                )),
                size: None,
                digest: u.digests.map(|d| format!("sha256:{}", d[i])),
            })
            .collect(),
        notes: None,
    }
}

/// 判据 1) 资产名形制:每个入列版本的命中资产**逐字**等于 `NanaZip_<tag>.msixbundle`
/// (大小写、下划线、`.msixbundle` 后缀都是证物的一部分),且与 spec 前后缀常量拼出的
/// 形状一致;整个取证窗口里 20 个四段 stable tag 无一例外,拒因也必须落在预期的那一重闸上。
#[test]
fn asset_name_shape_matches_every_current_stable_release() {
    let mut listed = 0usize;
    for u in CORPUS {
        let r = to_release(u);
        match &u.expect {
            Expect::Listed(want, sha) => {
                let c = nanazip::stable_candidate(&r)
                    .unwrap_or_else(|e| panic!("{} 应入列,实际拒于 {e:?}", u.tag));
                assert_eq!(c.asset, *want, "{}: 命中资产名与上游逐字不符", u.tag);
                assert_eq!(
                    c.asset,
                    format!("{}{}{}", spec::ASSET_PREFIX, u.tag, spec::ASSET_SUFFIX),
                    "{}: spec 前后缀常量与上游资产名脱钩",
                    u.tag
                );
                assert_eq!(c.sha256, *sha, "{}: sha256 与 API digest 不符", u.tag);
                assert_eq!(c.version, u.tag);
                listed += 1;
            }
            other => {
                let want = match other {
                    Expect::Prerelease => Rejection::Prerelease,
                    Expect::TagShape => Rejection::TagShape,
                    Expect::NoDigest => Rejection::Digest,
                    Expect::Listed(..) => unreachable!("上面已分支"),
                };
                assert_eq!(
                    nanazip::stable_candidate(&r).err(),
                    Some(want),
                    "{}: 拒因应为 {want:?}",
                    u.tag
                );
            }
        }
    }
    assert!(listed >= 5, "入列样本太少,取证表被改瘦: {listed}");
    // 全历史没有单架构 `.msix` 件(只有 `.msixbundle`),这条也在表数据里钉住
    for x in CORPUS.iter().flat_map(|u| u.assets) {
        assert!(
            !x.to_ascii_lowercase().ends_with(".msix"),
            "上游出现了裸 .msix 单架构件,spec 的 ASSET_SUFFIX 需要重议: {x}"
        );
    }
}

/// 判据 2) 形状预筛的松紧边界:spec 的 glob 必须**只**放行 `NanaZip_*.msixbundle`,
/// 把同 release 并列的 preview 整套、历史包族名形制、`NanaZipPackage_*` 预安装包、
/// License `.xml`、`_Binaries.zip`、`_DebugSymbols.*`、`.cer` 全挡在外面。
/// (取证事实:stable 7.0.1832.0 起一个 release 就挂着两套 msixbundle —— 靠 glob 选档
/// 会拿错通道,精确名闸才是判据,glob 只是预筛。)
#[test]
fn prefilter_glob_admits_only_the_stable_bundle_shape() {
    let pat = nanazip::spec().asset.pattern();
    assert_eq!(
        pat,
        format!("{}*{}", spec::ASSET_PREFIX, spec::ASSET_SUFFIX)
    );
    let mut admitted = 0usize;
    for x in CORPUS.iter().flat_map(|u| u.assets) {
        let hit = glob_match(pat, x);
        let is_stable_bundle = x.starts_with("NanaZip_") && x.ends_with(".msixbundle");
        assert_eq!(hit, is_stable_bundle, "{x}: glob 判据走偏");
        assert!(
            !x.starts_with("NanaZipPreview_") || !hit,
            "{x}: preview 通道被 glob 放行"
        );
        assert!(
            !x.starts_with("40174MouriNaruto.") || !hit,
            "{x}: 历史包族名形制被 glob 放行"
        );
        assert!(
            !x.starts_with("NanaZipPackage_") || !hit,
            "{x}: 预安装包被 glob 放行"
        );
        if hit {
            admitted += 1;
        }
    }
    assert!(
        admitted >= 4,
        "窗口内 stable bundle 形制的资产太少,表被改瘦: {admitted}"
    );
}

/// 判据 3) 摘要口径:GitHub `digest` 与**发布正文**的 SHA-256 互不为来源却同值 ⇒ "官方摘要"成立;
/// 上游正文还按资产名成对点名(`MSIX Package:` / `License XML:` / `Portable package:`)。
/// 反过来,没有 `digest` 的旧线必须落到"无摘要"档并被硬闸整版拒 —— 不许拿别处的数补位。
#[test]
fn official_digest_is_cross_confirmed_by_release_body() {
    assert_eq!(BODY_NAMES.len(), BODY_SHA256.len());
    // 取证事实:`digest` 逐 release **齐有齐无**(57 条里 23 有 / 34 无),不存在半截在场,
    // 所以"整版不入列"这条硬闸的作用单位与上游字段的作用单位一致。
    for u in CORPUS {
        if let Some(d) = u.digests {
            assert_eq!(d.len(), u.assets.len(), "{}: digest 与资产不同序", u.tag);
        }
    }
    let current = CORPUS
        .iter()
        .find(|u| u.tag == "7.0.1882.0")
        .expect("表里要有当前 stable");
    for (name, body_hex) in BODY_NAMES.iter().zip(BODY_SHA256) {
        let api_hex = current
            .assets
            .iter()
            .position(|x| x == name)
            .and_then(|i| current.digests.map(|d| d[i]))
            .unwrap_or_else(|| panic!("正文点到 {name},API 侧却没有 digest"));
        assert_eq!(api_hex, *body_hex, "{name}: 两个独立来源不同值");
        let api_digest = format!("sha256:{api_hex}");
        assert_eq!(
            digest_grade(Some(&api_digest)),
            DigestGrade::Official,
            "{name}: 应判官方档"
        );
        assert_eq!(
            nanazip::hard_sha256(Some(&api_digest)).as_deref(),
            Some(*body_hex),
            "{name}: 硬闸应放行同一个值"
        );
    }
    for u in CORPUS {
        if matches!(u.expect, Expect::NoDigest) {
            assert!(
                u.digests.is_none(),
                "{}: 该 release 应有整版无 digest",
                u.tag
            );
            assert_eq!(digest_grade(None), DigestGrade::None, "无摘要档");
            assert!(nanazip::hard_sha256(None).is_none(), "无摘要却过了硬闸");
        }
    }
}

/// 判据 4) 双层 bundle 的架构规则:百工侧做的是**可用性判定**,不是选档 ——
/// 整包原样缓存、整包交给部署栈(x64 与 arm64 并列时由 Windows 挑内层包),
/// 所以"两个架构都在"与"只有 x64"走同一条放行路径,只有纯 arm 才拒。
/// 上游侧的架构证据只到资产名(`NanaZipPackage_<v>_x86_x64_arm64.msixbundle`,2021-2023):
/// **内层清单的架构集合本次未取证**(纪律禁止落包),故这里钉的是规则,不是上游内层事实。
#[test]
fn architecture_gate_is_availability_not_selection() {
    for (archs, ok) in [
        (
            vec!["x64".to_string(), "arm64".to_string(), "x86".to_string()],
            true,
        ),
        (vec!["arm64".to_string(), "x64".to_string()], true), // 顺序无关
        (vec!["x64".to_string()], true),
        (vec!["AMD64".to_string()], true),   // 大小写不敏感
        (vec!["neutral".to_string()], true), // 中性包恒可装
        (vec!["arm64".to_string(), "arm".to_string()], false),
        (vec!["x86".to_string()], false),
        (vec![], false),
    ] {
        assert_eq!(
            msix::matches_local_arch(&archs),
            ok,
            "架构集 {archs:?} 的可用性判定应为 {ok}"
        );
    }
    // 资产名里读得到的架构 token 必须是判定表认得的词形(上游改名会在这里露馅)
    let kit = CORPUS
        .iter()
        .flat_map(|u| u.assets)
        .find(|x| x.contains("x86_x64_arm64"))
        .expect("历史预安装包资产应带三架构名");
    let toks: Vec<String> = kit
        .split(['_', '.'])
        .filter(|t| matches!(*t, "x86" | "x64" | "arm64"))
        .map(str::to_lowercase)
        .collect();
    assert_eq!(toks, vec!["x86", "x64", "arm64"]);
    assert!(
        msix::matches_local_arch(&toks),
        "x86_x64_arm64 三架构包在 x64 机应判可用"
    );
}

/// 判据 5) 身份三元组现值:与**两个**互不为来源的证物对齐 ——
/// a. 本机在册包(Store 签名,版本 == 当前上游 stable tag)的 Publisher / Applications Id / AUMID;
/// b. 上游历史资产名 `40174MouriNaruto.NanaZip_<ver>_gnj4mf6z9tkrc.msixbundle` 里自带的
///    包名 + 发布者哈希后缀(与本机注册无关,证的是"上游侧同名同哈希")。
#[test]
fn identity_constants_match_upstream_naming_and_registration() {
    let mut legacy = 0usize;
    for x in CORPUS.iter().flat_map(|u| u.assets) {
        if let Some(head) = x.strip_suffix("_gnj4mf6z9tkrc.msixbundle") {
            assert_eq!(
                head.split('_').next().unwrap_or(head),
                spec::PACKAGE_NAME,
                "资产名前缀即包名,与常量不符: {x}"
            );
            assert_eq!(
                spec::PACKAGE_FAMILY,
                format!("{}_{}", spec::PACKAGE_NAME, "gnj4mf6z9tkrc"),
                "包族名 = 包名 + 发布者哈希后缀,与上游资产名不符"
            );
            legacy += 1;
        }
    }
    assert!(
        legacy >= 2,
        "取证表里要有包族名形制的历史资产,实际 {legacy} 条"
    );

    // a. 与本机在册包回查值对齐
    assert_eq!(spec::PUBLISHER, REGISTERED_PUBLISHER, "发布者与在册包不符");
    assert!(
        REGISTERED_APP_IDS.contains(&spec::MAIN_APP_ID),
        "主 AppID 不在当前包的 Applications 清单里"
    );
    // PackageFullName 的哈希段必须与包族名同源(注册查询给的原文)
    let after_name = REGISTERED_FULL_NAME
        .strip_prefix(&format!("{}_", spec::PACKAGE_NAME))
        .expect("PackageFullName 应以包名 + 下划线开头");
    assert!(
        after_name.ends_with(&format!("_x64__{}", "gnj4mf6z9tkrc")),
        "PackageFullName {REGISTERED_FULL_NAME} 与包族名哈希段不符"
    );

    let id = spec::identity();
    let act = nanazip::activation(&id).expect("身份常量应能构 AUMID");
    assert_eq!(act.aumid, REGISTERED_AUMID, "AUMID 与在册包实测值不符");
    assert_eq!(act.arg, format!("shell:AppsFolder\\{REGISTERED_AUMID}"));
}
