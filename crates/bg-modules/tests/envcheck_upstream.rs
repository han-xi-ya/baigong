//! envcheck **官网上游事实**的离线判据(任务 ⑨ 的"逐家抄完"半边)。
//!
//! ## 这里钉什么
//! 六家(git / go / node / python / dotnet / java)的**解析层**:把一次只读取证冻结下来的
//! 站点原文片段喂进 `bg_modules::envcheck::upstream::*`,核两件事 ——
//! ① 解析出的版本集合与 hanxi 的"什么算正式版"口径一致;② 反例(预发布 / 旧分支 /
//! 非官方形态 / 别的 OS 的包)必须出局。外加端点表逐字对旧仓常量,以及**未取证的两家
//! (npmregistry / omp)必须在调度面被拒**——不许"顺手注一个 GitHub 源"当覆盖。
//!
//! ## 零网络、零 IO
//! 照 `tests/nanazip_upstream.rs` 的形制:上游响应在 2026-12-07 用 curl 只读抓取一次,
//! 逐字冻结成下面的常量;测试本身不碰网络。抓取命令与**原始响应字节数**记在每条常量上方,
//! 裁剪口径也写在同一处(裁的是与本家解析无关的字段/行数,不是改值)。
//!
//! ## 为什么期望值是手算的
//! 每条断言的期望都按旧仓 `*version/remote.go` + `compare.go` 的规则手算(文件头注逐条给了
//! `文件:行`),不是把代码的输出抄回去:表里的值来自站点,期望来自旧仓口径,两者来源不同 ⇒
//! 解析器写错就红。

#![allow(dead_code)]

use bg_modules::envcheck::upstream::{self, Channel, Row};

/// 取证当天。node 的 schedule 与 dotnet 的 eol 判定都吃这个数,所以**必须钉死**;
/// 用 `time::now` 会让判据随日历漂(旧仓用 now 是产品行为,判据不能跟)。
const TODAY: &str = "2026-12-07";

/// 取证 2026-12-07 05:4x(本机直连,无代理):
/// · `curl -sS -H "Accept: application/vnd.github+json" -H "X-GitHub-Api-Version: 2022-11-28" "https://api.github.com/repos/git-for-windows/git/releases?per_page=10"` → HTTP 200 / **781,634 B**(10 行,含 4 行 `prerelease:true` 的 rc);
/// · 同端点 `?per_page=100` → HTTP 200 / **5,786,751 B**(100 行),其中 `untagged-8231769e9b878a01c378`(`prerelease:true`,tag 里没有 `.windows.`)取自这一份。
/// 入库份 = 上述两份真实响应里 **9 个元素的逐字段摘录**,只留本家解析读的四个键
/// (`tag_name`/`draft`/`prerelease`/`published_at`),值一字未改;`assets`/`body`/`html_url`
/// 等与解析无关的键整键删掉。**裁前 781,634 B → 裁后 954 B**(判据复跑仍绿)。
/// 没裁进表的事实:整个 feed 里没有 `draft:true` 的行(GitHub 对未认证请求不返回草稿),
/// 所以"草稿出局"那一支只有代码路径、没有实测证据 —— 见汇报的"未证实"栏。
const GIT_JSON: &str = r#"[{"tag_name":"v2.98.0-rc0.windows.1","draft":false,"prerelease":true,"published_at":"2026-12-03T18:14:19Z"},{"tag_name":"v2.56.1.windows.2","draft":false,"prerelease":false,"published_at":"2026-11-30T18:16:21Z"},{"tag_name":"v2.56.1.windows.1","draft":false,"prerelease":false,"published_at":"2026-11-10T22:13:20Z"},{"tag_name":"v2.56.0.windows.4","draft":false,"prerelease":false,"published_at":"2026-10-26T07:05:26Z"},{"tag_name":"v2.56.0.windows.3","draft":false,"prerelease":false,"published_at":"2026-10-22T19:10:21Z"},{"tag_name":"v2.56.0.windows.2","draft":false,"prerelease":false,"published_at":"2026-10-05T21:42:10Z"},{"tag_name":"v2.56.0.windows.1","draft":false,"prerelease":false,"published_at":"2026-09-28T20:34:41Z"},{"tag_name":"v2.56.0-rc2.windows.1","draft":false,"prerelease":true,"published_at":"2026-09-22T21:27:39Z"},{"tag_name":"untagged-8231769e9b878a01c378","draft":false,"prerelease":true,"published_at":"2026-03-10T17:46:43Z"}]"#;

/// 取证 2026-12-07:`curl -sS "https://go.dev/dl/?mode=json"` → HTTP 200 / **22,898 B**(真实 2 条通道,每条挂 `files[]` 数组);
/// 反例那两条来自 `curl -sS "https://go.dev/dl/?mode=json&include=all"` → HTTP 200 / **2,279,774 B**(371 行,其中 84 行 `stable:false`),取 `go1.27rc3` / `go1.26rc1` 逐字原值。
/// 入库份 = 4 个元素的 `{version, stable}` 两键摘录(旧仓 `remote.go:21-24` 只读这两键),`files[]` 整键删掉。
/// **裁前 22,898 B + 2,279,774 B → 裁后 154 B**。
const GO_JSON: &str = r#"[{"version":"go1.27.4","stable":true},{"version":"go1.26.11","stable":true},{"version":"go1.27rc3","stable":false},{"version":"go1.26rc1","stable":false}]"#;

/// 取证 2026-12-07:`curl -sS "https://nodejs.org/dist/index.json"` → HTTP 200 / **339,616 B**(886 行)。
/// 入库份 = 数组按**原序**取的 13 个元素(v27 两条 alpha、v26 六条、v25 两条、v24 两条、v22 一条),
/// 每个元素只留旧仓读的三键 `version`/`date`/`lts`(`files`/`security` 等整键删掉),值未改。
/// **裁前 339,616 B → 裁后 756 B**。选这 13 条的理由:它们同时覆盖
/// "多段 alpha 行出局"、"同 major 里 lts:false 的行不得当 LTS"、"多条 LTS 线取最大 major"三支。
const NODE_INDEX: &str = r#"[{"version":"v27.0.0-alpha.0.2.0","date":"2026-11-25","lts":false},{"version":"v27.0.0-alpha.0.1.1","date":"2026-11-16","lts":false},{"version":"v26.14.0","date":"2026-11-30","lts":"Lithium"},{"version":"v26.13.1","date":"2026-11-10","lts":"Lithium"},{"version":"v26.13.0","date":"2026-10-28","lts":"Lithium"},{"version":"v26.12.1","date":"2026-10-21","lts":false},{"version":"v26.12.0","date":"2026-10-14","lts":false},{"version":"v26.11.1","date":"2026-10-07","lts":false},{"version":"v25.9.0","date":"2026-03-31","lts":false},{"version":"v25.8.2","date":"2026-03-24","lts":false},{"version":"v24.23.0","date":"2026-11-30","lts":"Krypton"},{"version":"v24.22.3","date":"2026-11-10","lts":"Krypton"},{"version":"v22.23.5","date":"2026-11-11","lts":"Jod"}]"#;

/// 取证 2026-12-07:`curl -sS "https://raw.githubusercontent.com/nodejs/Release/main/schedule.json"` → HTTP 200 / **3,254 B**(27 个键)。
/// 入库份 = `v22`…`v27` 六个键的**逐字原值**(含 v27 的 `alpha`/空 `maintenance`/空 `codename` 形态)。
/// 裁掉的 v0.8…v21 全是 `today >= end` 的死线(旧仓在 `remote.go:125` 就 continue),对本家判据无影响。
/// **裁前 3,254 B → 裁后 594 B**。
const NODE_SCHEDULE: &str = r#"{"v22":{"start":"2024-04-24","lts":"2024-10-29","maintenance":"2025-10-21","end":"2027-04-30","codename":"Jod"},"v23":{"start":"2024-10-16","maintenance":"2025-04-01","end":"2025-06-01"},"v24":{"start":"2025-05-06","lts":"2025-10-28","maintenance":"2026-10-20","end":"2028-04-30","codename":"Krypton"},"v25":{"start":"2025-10-15","maintenance":"2026-04-01","end":"2026-06-01"},"v26":{"start":"2026-05-05","lts":"2026-10-28","maintenance":"2027-10-20","end":"2029-04-30","codename":"Lithium"},"v27":{"alpha":"2026-10-28","start":"2027-04-22","lts":"2027-10-20","end":"2030-04-30","codename":""}}"#;

/// 取证 2026-12-07:
/// · `curl -sS "https://www.python.org/api/v2/downloads/release/?is_published=true&pre_release=false"` → HTTP 200 / **101,980 B**(283 行)—— 旧仓那颗端点,取 9 行;
/// · `curl -sS "https://www.python.org/api/v2/downloads/release/?is_published=true"` → HTTP 200 / **180,285 B**(506 行,其中 223 行 `pre_release:true`)—— 取 `Python 3.15.0rc3` 一行做预发布反例(实测确认该 feed 里 0 行 `is_published:false`,所以"未发布"那一闸没有真证据,见汇报"未证实"栏)。
/// 入库份 = 10 个元素的 `{name, is_published, pre_release, release_date}` 四键摘录,值逐字未改。
/// **裁前 101,980 B + 180,285 B → 裁后 1,049 B**。
const PY_RELEASES: &str = r#"[{"name":"Python 3.15.2","is_published":true,"pre_release":false,"release_date":"2026-10-25T04:15:38Z"},{"name":"Python 3.15.0","is_published":true,"pre_release":false,"release_date":"2026-10-09T13:54:59Z"},{"name":"Python 3.14.3","is_published":true,"pre_release":false,"release_date":"2026-02-03T18:27:43Z"},{"name":"Python 3.13.7","is_published":true,"pre_release":false,"release_date":"2025-08-14T18:06:18Z"},{"name":"Python 3.12.11","is_published":true,"pre_release":false,"release_date":"2025-06-03T18:18:29Z"},{"name":"Python 3.11.13","is_published":true,"pre_release":false,"release_date":"2025-06-03T19:30:22Z"},{"name":"Python 3.9.25","is_published":true,"pre_release":false,"release_date":"2025-10-31T19:03:29Z"},{"name":"Python 2.7.18","is_published":true,"pre_release":false,"release_date":"2020-04-20T14:18:29Z"},{"name":"Python install manager 26.4","is_published":true,"pre_release":false,"release_date":"2026-10-09T14:58:02Z"},{"name":"Python 3.15.0rc3","is_published":true,"pre_release":true,"release_date":"2026-10-02T20:49:02Z"}]"#;

/// 取证 2026-12-07:`curl -sSL "https://devguide.python.org/versions/"` → HTTP 200 / **125,309 B**。
/// 入库份 = 其中 `<section id="supported-versions">…</section>` 整段**逐字原样**(旧仓的六条扫描规则
/// 恰好只吃这一段:区块 → tbody → tr → td → 去标签 → 折叠空白)。**裁前 125,309 B → 裁后 2,618 B**。
/// 为什么这一家必须留 HTML 而不能抽成表(其他五家都抽了):它的口径正是"表格结构漂了就报错"——
/// 抽成表就把 ⑧"列数必须恰好 6"、⑨"`main` 行出局"、⑩"`feature` 状态出局"、"EOL 无效即报错"
/// 四条判据一起废掉,那才是掺假。裁到 2,617 B 已是这段 DOM 的最小完整闭包。
const PY_LIFECYCLE_HTML: &str = r##"<section id="supported-versions">
<h2>Supported versions<a class="headerlink" href="#supported-versions" title="Link to this heading">¶</a></h2>
<p>Dates shown in <em>italic</em> are scheduled and can be adjusted.</p>
<div class="table-wrapper docutils container">
<table class="docutils align-default" style="width: 100%">
<thead>
<tr class="row-odd"><th class="head"><p>Branch</p></th>
<th class="head"><p>Schedule</p></th>
<th class="head"><p>Status</p></th>
<th class="head"><p>First release</p></th>
<th class="head"><p>End of life</p></th>
<th class="head"><p>Release manager</p></th>
</tr>
</thead>
<tbody>
<tr class="row-even"><td><p>main</p></td>
<td><p><span class="target" id="index-0"></span><a class="pep reference external" href="https://peps.python.org/pep-0826/"><strong>PEP 826</strong></a></p></td>
<td><p>feature</p></td>
<td><p><em>2027-10-06</em></p></td>
<td><p><em>2032-10</em></p></td>
<td><p>Savannah Ostrowski</p></td>
</tr>
<tr class="row-odd"><td><p>3.15</p></td>
<td><p><span class="target" id="index-1"></span><a class="pep reference external" href="https://peps.python.org/pep-0790/"><strong>PEP 790</strong></a></p></td>
<td><p>bugfix</p></td>
<td><p>2026-10-09</p></td>
<td><p><em>2031-10</em></p></td>
<td><p>Hugo van Kemenade</p></td>
</tr>
<tr class="row-even"><td><p>3.14</p></td>
<td><p><span class="target" id="index-2"></span><a class="pep reference external" href="https://peps.python.org/pep-0745/"><strong>PEP 745</strong></a></p></td>
<td><p>bugfix</p></td>
<td><p>2025-10-07</p></td>
<td><p><em>2030-10</em></p></td>
<td><p>Hugo van Kemenade</p></td>
</tr>
<tr class="row-odd"><td><p>3.13</p></td>
<td><p><span class="target" id="index-3"></span><a class="pep reference external" href="https://peps.python.org/pep-0719/"><strong>PEP 719</strong></a></p></td>
<td><p>security</p></td>
<td><p>2024-10-07</p></td>
<td><p><em>2029-10</em></p></td>
<td><p>Thomas Wouters</p></td>
</tr>
<tr class="row-even"><td><p>3.12</p></td>
<td><p><span class="target" id="index-4"></span><a class="pep reference external" href="https://peps.python.org/pep-0693/"><strong>PEP 693</strong></a></p></td>
<td><p>security</p></td>
<td><p>2023-10-02</p></td>
<td><p><em>2028-10</em></p></td>
<td><p>Thomas Wouters</p></td>
</tr>
<tr class="row-odd"><td><p>3.11</p></td>
<td><p><span class="target" id="index-5"></span><a class="pep reference external" href="https://peps.python.org/pep-0664/"><strong>PEP 664</strong></a></p></td>
<td><p>security</p></td>
<td><p>2022-10-24</p></td>
<td><p><em>2027-10</em></p></td>
<td><p>Pablo Galindo Salgado</p></td>
</tr>
</tbody>
</table>
</div>
</section>"##;

/// 取证 2026-12-07:`curl -sS "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json"` → HTTP 200 / **6,968 B**(14 条版本线)。
/// 入库份 = 前 4 条线的**逐字原值**,每条只留旧仓读的 8 个键(`channel-version`/`latest-release`/
/// `latest-release-date`/`support-phase`/`release-type`/`latest-runtime`/`latest-sdk`/`eol-date`,
///  删掉 `releases.json` 一类支持链接键)。**裁前 6,968 B → 裁后 844 B**。
/// 这 4 条正好覆盖 active+sts / active+lts / eol+sts / eol+lts ⇒ "保留"与"出局"两支都有实测证据。
/// 今天这份索引里**已经没有** `support-phase:"preview"` 的线(preview 那一支见下一份历史快照)。
const DOTNET_INDEX: &str = r#"{"releases-index":[{"channel-version":"11.0","latest-release":"11.0.0","latest-release-date":"2026-11-10","support-phase":"active","release-type":"sts","latest-runtime":"11.0.0","latest-sdk":"11.0.100","eol-date":"2028-11-14"},{"channel-version":"10.0","latest-release":"10.0.15","latest-release-date":"2026-11-10","support-phase":"active","release-type":"lts","latest-runtime":"10.0.15","latest-sdk":"10.0.404","eol-date":"2028-11-14"},{"channel-version":"9.0","latest-release":"9.0.23","latest-release-date":"2026-11-10","support-phase":"eol","release-type":"sts","latest-runtime":"9.0.23","latest-sdk":"9.0.321","eol-date":"2026-11-10"},{"channel-version":"8.0","latest-release":"8.0.34","latest-release-date":"2026-11-10","support-phase":"eol","release-type":"lts","latest-runtime":"8.0.34","latest-sdk":"8.0.428","eol-date":"2026-11-10"}]}"#;

/// 取证 2026-12-07:`curl -sS "https://raw.githubusercontent.com/dotnet/core/f4283cb70a0481d431be42031639f7b5f7b29ab4/release-notes/releases-index.json"` → HTTP 200 / **6,872 B**。
/// 这是 2026-06-09 提交在 dotnet/core 里的**同一份索引的历史快照**(旧仓 `remote.go:18-19` 的注释
/// 写明 CDN 那份与 dotnet/core 的 release-notes 同源);为什么要另取这一份:今天的在线索引里
/// 已经没有 `support-phase:"preview"` 线,preview 出局那一支就只能靠合成行 —— 有了它,这一支是真证据。
/// 入库份 = 前 4 条线(11.0 preview / 10.0 active / 9.0 maintenance / 8.0 maintenance)的同 8 键逐字原值。
/// **裁前 6,872 B → 裁后 899 B**。
const DOTNET_INDEX_JUN: &str = r#"{"releases-index":[{"channel-version":"11.0","latest-release":"11.0.0-preview.5","latest-release-date":"2026-06-09","support-phase":"preview","release-type":"sts","latest-runtime":"11.0.0-preview.5.26302.115","latest-sdk":"11.0.100-preview.5.26302.115","eol-date":""},{"channel-version":"10.0","latest-release":"10.0.9","latest-release-date":"2026-06-09","support-phase":"active","release-type":"lts","latest-runtime":"10.0.9","latest-sdk":"10.0.301","eol-date":"2028-11-14"},{"channel-version":"9.0","latest-release":"9.0.17","latest-release-date":"2026-06-09","support-phase":"maintenance","release-type":"sts","latest-runtime":"9.0.17","latest-sdk":"9.0.315","eol-date":"2026-11-10"},{"channel-version":"8.0","latest-release":"8.0.28","latest-release-date":"2026-06-09","support-phase":"maintenance","release-type":"lts","latest-runtime":"8.0.28","latest-sdk":"8.0.422","eol-date":"2026-11-10"}]}"#;

/// 取证 2026-12-07:`curl -sS "https://api.adoptium.net/v3/info/available_releases"` → HTTP 200 / **428 B**。
/// 入库份 = 旧仓读的两键 `most_recent_feature_release`(27)/`most_recent_lts`(25)逐字原值。
/// **裁前 428 B → 裁后 55 B**(响应里还有 `available_lts_releases`/`tip_version` 等键,本家不读)。
const JAVA_INFO: &str = r#"{"most_recent_feature_release":27,"most_recent_lts":25}"#;

/// 取证 2026-12-07:`curl -sS "https://api.adoptium.net/v3/assets/feature_releases/25/ga?architecture=x64&heap_size=normal&image_type=jdk&jvm_impl=hotspot&os=windows&page=0&page_size=20&project=jdk&sort_method=DEFAULT&sort_order=DESC&vendor=eclipse"` → HTTP 200 / **29,649 B**(8 行)。
/// 入库份 = 前 2 行的逐字摘录,每行只留旧仓读的键:`release_name`/`release_type`/`timestamp`/`vendor`/
/// `version_data.{major,openjdk_version,optional}` + `binaries[]` 首条的
/// `{architecture,image_type,jvm_impl,os,project}`(每行本来只有 1 条 windows 包)。**裁前 29,649 B → 裁后 587 B**。
const JAVA_25_PAGE: &str = r#"[{"release_name":"jdk-25.0.5.1+2","release_type":"ga","timestamp":"2026-11-18T19:34:09Z","vendor":"eclipse","version_data":{"major":25,"openjdk_version":"25.0.5.1+2-LTS","optional":"LTS"},"binaries":[{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"windows","project":"jdk"}]},{"release_name":"jdk-25.0.5+8","release_type":"ga","timestamp":"2026-10-22T08:18:33Z","vendor":"eclipse","version_data":{"major":25,"openjdk_version":"25.0.5+8-LTS","optional":"LTS"},"binaries":[{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"windows","project":"jdk"}]}]"#;

/// 取证 2026-12-07:同上端点把 feature 换成 27 → HTTP 200 / **10,958 B**(3 行)。
/// 入库份 = 3 行**全留**(`27.0.1.1+4` / `27.0.1.0` / `27+35`),因为判据要钉"页内取第一条通过的行"
/// —— 三条都在,头一条才是答案。键同上一份。**裁前 10,958 B → 裁后 861 B**。
const JAVA_27_PAGE: &str = r#"[{"release_name":"jdk-27.0.1.1+4","release_type":"ga","timestamp":"2026-11-18T10:08:11Z","vendor":"eclipse","version_data":{"major":27,"openjdk_version":"27.0.1.1+4","optional":null},"binaries":[{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"windows","project":"jdk"}]},{"release_name":"jdk-27.0.1.0.2+1","release_type":"ga","timestamp":"2026-10-24T11:36:00Z","vendor":"eclipse","version_data":{"major":27,"openjdk_version":"27.0.1.0","optional":null},"binaries":[{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"windows","project":"jdk"}]},{"release_name":"jdk-27+35","release_type":"ga","timestamp":"2026-09-21T10:22:53Z","vendor":"eclipse","version_data":{"major":27,"openjdk_version":"27+35","optional":null},"binaries":[{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"windows","project":"jdk"}]}]"#;

/// 取证 2026-12-07:同一端点把 `os=windows` 换成 `os=linux` → HTTP 200 / **21,688 B**。
/// 入库份 = 首行(`jdk-25.0.5.1+2`,其 `binaries[]` 只有 `os:"linux"` 一条),键同上。**裁前 21,688 B → 裁后 294 B**。
/// 这条是**真实响应**,不是合成行:同一个 release 在 windows 查询下过闸、在 linux 查询下不过闸,
/// 钉的正是 `validRelease` 里"必须有 windows/x64/jdk/hotspot 包"那一闸(旧仓 `remote.go:186-191`)。
const JAVA_25_LINUX_PAGE: &str = r#"[{"release_name":"jdk-25.0.5.1+2","release_type":"ga","timestamp":"2026-11-18T19:34:09Z","vendor":"eclipse","version_data":{"major":25,"openjdk_version":"25.0.5.1+2-LTS","optional":"LTS"},"binaries":[{"architecture":"x64","image_type":"jdk","jvm_impl":"hotspot","os":"linux","project":"jdk"}]}]"#;
// ── git ────────────────────────────────────────────────────────────────────

/// 判据:实测 fixture 解析出的版本集合与 hanxi 口径一致。
/// 手算过程(`gitversion/remote.go:99-120` + `compare.go:8`):真实 9 行里
/// 4 行 `prerelease=true`(rc/untagged)出局,余 5 行全带 `.windows.<非零>`,
/// 降序后正好 `maxReleaseCount = 5`,发布日期取 `published_at` 的 UTC 日。
#[test]
fn git_releases_match_hanxi_stable_gate() {
    let rows = upstream::git::releases(GIT_JSON).expect("真实响应里必有 Git for Windows 正式版");
    let got: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.version.as_str(), r.published.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("2.56.1.windows.2", "2026-11-30"),
            ("2.56.1.windows.1", "2026-11-10"),
            ("2.56.0.windows.4", "2026-10-26"),
            ("2.56.0.windows.3", "2026-10-22"),
            ("2.56.0.windows.2", "2026-10-05"),
        ],
        "git 正式版集合/顺序/发布日期必须与旧仓口径逐字一致"
    );
}

/// 反例:预发布行(`v2.98.0-rc0.windows.1` 等)与无 `.windows.` 的行必须出局;
/// 只剩预发布行时报错而不是 Ok(空) —— 红线③。
#[test]
fn git_drops_prerelease_and_non_windows_rows() {
    let rows = upstream::git::releases(GIT_JSON).unwrap();
    for row in &rows {
        assert!(!row.version.contains("-rc"), "rc 行进来了: {}", row.version);
        assert!(
            row.version.contains(".windows."),
            "非 windows 行进来了: {}",
            row.version
        );
    }
    assert_eq!(rows.len(), 5, "maxReleaseCount=5 的截断位");
    // 真实响应里唯一不带 .windows. 的行(untagged-…,prerelease=true)绝不该出现
    assert!(!rows.iter().any(|r| r.version.contains("untagged")));
    // 只剩被筛掉的行 ⇒ Err(不是空表)
    let only_rc = r#"[{"tag_name":"v2.56.0-rc2.windows.1","draft":false,"prerelease":true,"published_at":"2026-09-22T21:27:39Z"}]"#;
    let err = upstream::git::releases(only_rc).unwrap_err();
    assert_eq!(err, "Git for Windows 官网稳定版本列表为空");
    // 没有 .windows. 的裸上游 tag 与零修订号:形状合、闸不合,同样出局
    let bare = r#"[{"tag_name":"v2.52.0","draft":false,"prerelease":false,"published_at":"2025-05-14T00:00:00Z"},
                   {"tag_name":"v2.52.0.windows.0","draft":false,"prerelease":false,"published_at":"2025-05-14T00:00:00Z"},
                   {"tag_name":"v2.51.0","draft":true,"prerelease":false,"published_at":"2025-01-01T00:00:00Z"}]"#;
    let err = upstream::git::releases(bare).unwrap_err();
    assert_eq!(
        err, "Git for Windows 官网稳定版本列表为空",
        "裸 tag / windows.0 / draft 三行都得出局"
    );
}

// ── go ─────────────────────────────────────────────────────────────────────

/// 判据:go.dev 的真实两通道 → stable=1.27.4 / oldstable=1.26.11,
/// 且**没有发布日期**(旧仓不读 files[],published 逐字空串)。
#[test]
fn go_channels_match_hanxi_stable_flag() {
    let channels = upstream::go::channels(GO_JSON).expect("真实响应有两条稳定通道");
    let got: Vec<(&str, &str, &str, &str)> = channels
        .iter()
        .map(|c| {
            (
                c.key.as_str(),
                c.label.as_str(),
                c.head(),
                c.releases[0].published.as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("stable", "Stable", "1.27.4", ""),
            ("oldstable", "Oldstable", "1.26.11", ""),
        ],
        "go 通道键/名/版本/空发布日期"
    );
}

/// 反例:`go1.27rc3` / `go1.26rc1` 两行(实测自 include=all 的真实响应,`stable:false`)
/// 既不进通道,也不许把 oldstable 顶成 rc 线;只剩 rc ⇒ Err。
#[test]
fn go_drops_rc_rows_and_caps_at_two_lines() {
    let channels = upstream::go::channels(GO_JSON).unwrap();
    assert_eq!(channels.len(), 2);
    for c in &channels {
        assert!(!c.head().contains("rc"), "rc 线进来了: {}", c.head());
    }
    let only_rc = r#"[{"version":"go1.27rc3","stable":false}]"#;
    assert_eq!(
        upstream::go::channels(only_rc).unwrap_err(),
        "Go 官网响应中未找到稳定版本"
    );
    // 形状闸第二道:stable:true 但形态带 rc 后缀 —— 形状不合也出局(旧仓两道都在)
    let sneaky = r#"[{"version":"go1.28rc1","stable":true}]"#;
    assert!(
        upstream::go::channels(sneaky).is_err(),
        "带后缀的形态不该算正式版"
    );
}

// ── node ───────────────────────────────────────────────────────────────────

/// 判据:真实 index + 真实 schedule + 今天=2026-12-07 → 只有 LTS 一条通道
/// (v26 的 lts 日 2026-10-28 已过 ⇒ LTS=v26;v27 的 start 是 2027-04-22 ⇒ 还没开线,
///  v25 的 end 是 2026-06-01 ⇒ 已收线,所以今天**没有** Current 通道)。
#[test]
fn node_fixture_lts_channel_on_capture_day() {
    let channels = upstream::node::channels(NODE_INDEX, NODE_SCHEDULE, TODAY).unwrap();
    let got: Vec<(&str, &str, &str, &str)> = channels
        .iter()
        .map(|c| {
            (
                c.key.as_str(),
                c.label.as_str(),
                c.detail.as_str(),
                c.head(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [("lts", "LTS", "Lithium · Active LTS", "26.14.0")],
        "取证当天的 node 通道事实"
    );
    assert_eq!(channels[0].releases[0].published, "2026-11-30");
}

/// 反例:`v27.0.0-alpha.0.2.0` 这类多段行不得成 Current 通道;同 major 里 `lts:false`
/// 的行(v26.12.1 等)不得顶替带 LTS 代号的行;换一天(2026-06-01)v24 才是 LTS、
/// v26 变 Current,再晚一天到 2027-11-01 全部收线 ⇒ Err 而不是空表。
#[test]
fn node_rejects_alpha_lines_and_non_lts_rows() {
    let channels = upstream::node::channels(NODE_INDEX, NODE_SCHEDULE, TODAY).unwrap();
    for c in &channels {
        for r in &c.releases {
            assert!(
                !r.version.starts_with("27."),
                "alpha 行进来了: {}",
                r.version
            );
            assert!(
                !r.version.starts_with("25."),
                "已收线的 25 进了通道: {}",
                r.version
            );
        }
    }
    assert_eq!(
        channels[0].head(),
        "26.14.0",
        "LTS 必须取带代号的那行,不是 26.12.1"
    );
    // 2026-06-01:v24 LTS(Krypton · Active)+ v26 Current
    let two = upstream::node::channels(NODE_INDEX, NODE_SCHEDULE, "2026-06-01").unwrap();
    let keys: Vec<&str> = two.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["lts", "current"]);
    assert_eq!(two[0].head(), "24.23.0");
    assert_eq!(two[0].detail, "Krypton · Active LTS");
    assert_eq!(two[1].head(), "26.14.0");
    assert_eq!(two[1].detail, "最新功能通道");
    // 真实反例:索引里 v26 最高那条若换成 lts:false(26.12.1 那批),LTS 行必须往下找带代号的
    let demoted = r#"[{"version":"v26.12.1","date":"2026-10-21","lts":false},
                      {"version":"v26.13.0","date":"2026-10-28","lts":"Lithium"}]"#;
    let c = upstream::node::channels(demoted, NODE_SCHEDULE, TODAY).unwrap();
    assert_eq!(c[0].head(), "26.13.0", "lts:false 的行不能当 LTS");
    // 全线收工 ⇒ Err(旧仓 remote.go:101-103)
    assert_eq!(
        upstream::node::channels(NODE_INDEX, NODE_SCHEDULE, "2029-01-01").unwrap_err(),
        "Node.js 官网响应中未找到 LTS 或 Current 版本"
    );
}

// ── python ─────────────────────────────────────────────────────────────────

/// 判据:真实发布表 → 严格按数值降序的 3.x 正式三段版;2.7.18 / install manager /
/// `3.15.0rc3` 三类真实行全部出局(旧仓 `remote.go:128-138`)。
#[test]
fn python_release_catalog_matches_hanxi_final_name_gate() {
    let rows = upstream::python::releases(PY_RELEASES).unwrap();
    let got: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r.version.as_str(), r.published.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("3.15.2", "2026-10-25"),
            ("3.15.0", "2026-10-09"),
            ("3.14.3", "2026-02-03"),
            ("3.13.7", "2025-08-14"),
            ("3.12.11", "2025-06-03"),
            ("3.11.13", "2025-06-03"),
            ("3.9.25", "2025-10-31"),
        ],
        "python 正式版集合(2.x / install manager / rc 必须出局)"
    );
}

/// 反例:预发布行即便 `is_published=true` 也不能进(实测行 `Python 3.15.0rc3`)。
/// 只喂预发布行 ⇒ Err;名称不是整串 `Python X.Y.Z` 也算不上正式版。
#[test]
fn python_drops_pre_release_and_loose_names() {
    let rows = upstream::python::releases(PY_RELEASES).unwrap();
    assert!(
        !rows.iter().any(|r| r.version.starts_with("2.")),
        "2.x 进来了"
    );
    assert!(
        !rows.iter().any(|r| r.published.is_empty()),
        "日期解不出还留着行"
    );
    let only_pre = r#"[{"name":"Python 3.15.0rc3","is_published":true,"pre_release":true,"release_date":"2026-10-02T20:49:02Z"},
                       {"name":"Python 3.16.0a2","is_published":true,"pre_release":true,"release_date":"2026-11-10T18:49:50Z"}]"#;
    assert_eq!(
        upstream::python::releases(only_pre).unwrap_err(),
        "Python 官方响应中未找到正式版本"
    );
    // 名称带后缀但 pre_release 标记为 false(站点的自述不可信时,形状闸仍在)
    let lying = r#"[{"name":"Python 3.15.0rc1","is_published":true,"pre_release":false,"release_date":"2026-09-01T00:00:00Z"}]"#;
    assert!(
        upstream::python::releases(lying).is_err(),
        "rc 名称不能当正式版"
    );
    // 两段名(`Python 3.15`)不算补丁版
    let two_seg = r#"[{"name":"Python 3.15","is_published":true,"pre_release":false,"release_date":"2026-10-09T13:54:59Z"}]"#;
    assert!(
        upstream::python::releases(two_seg).is_err(),
        "两段名不算正式版本行"
    );
}

/// 判据:真实 devguide 的生命周期表 → 五条受支持 minor(main 行出局,feature 状态出局),
/// 按 minor 降序,EOL 取表内原值(旧仓 `remote.go:154-192`)。
#[test]
fn python_lifecycle_table_matches_devguide() {
    let lcs = upstream::python::lifecycles(PY_LIFECYCLE_HTML).unwrap();
    let got: Vec<(&str, &str, &str)> = lcs
        .iter()
        .map(|l| (l.minor.as_str(), l.status.as_str(), l.end_of_life.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("3.15", "bugfix", "2031-10"),
            ("3.14", "bugfix", "2030-10"),
            ("3.13", "security", "2029-10"),
            ("3.12", "security", "2028-10"),
            ("3.11", "security", "2027-10"),
        ],
        "生命周期表口径:main/feature 行出局"
    );
}

/// 判据:通道 = 最新稳定版 + 本机 minor 线(仍受支持才挂),话术与旧仓逐字同。
/// 本机 3.15.2 时不重复挂同版本(`remote.go:78-80`)。
#[test]
fn python_channels_follow_local_minor_line() {
    let catalog = upstream::python::catalog(PY_RELEASES, PY_LIFECYCLE_HTML).unwrap();
    let channels = upstream::python::channels("3.12.1", &catalog);
    let got: Vec<(&str, &str, &str, &str)> = channels
        .iter()
        .map(|c| {
            (
                c.key.as_str(),
                c.label.as_str(),
                c.detail.as_str(),
                c.head(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "stable",
                "Latest stable",
                "Python.org 最新正式 CPython",
                "3.15.2"
            ),
            (
                "python-3.12",
                "Python 3.12",
                "Security fixes · EOL 2028-10",
                "3.12.11"
            ),
        ],
        "python 双通道形态"
    );
    // 本机 3.14.x:挂 bugfix 线的话术(与 security 线只差前缀)
    let bug = upstream::python::channels("3.14.0", &catalog);
    assert_eq!(bug[1].key, "python-3.14");
    assert_eq!(bug[1].detail, "Bugfix · EOL 2030-10");
    assert_eq!(bug[1].head(), "3.14.3");
    // 本机已在最新 minor:同版本不重复挂
    let one = upstream::python::channels("3.15.2", &catalog);
    assert_eq!(one.len(), 1, "stable 与本机 minor 同版本时只留一条");
    assert_eq!(one[0].head(), "3.15.2");
}

/// 反例:生命周期表**结构漂移一律 Err**(列数变了 / 表里没有正式通道),
/// 不静默给半张表(旧仓 `remote.go:168-171,192-194`)。
#[test]
fn python_lifecycle_structure_drift_is_an_error() {
    let missing = r#"<html><body><p>没有那个区块</p></body></html>"#;
    assert_eq!(
        upstream::python::lifecycles(missing).unwrap_err(),
        "缺少 supported-versions 区块"
    );
    let five_cols = r#"<section id="supported-versions"><table><tbody>
        <tr><td>3.12</td><td>PEP 693</td><td>security</td><td>2028-10</td></tr>
        </tbody></table></section>"#;
    assert_eq!(
        upstream::python::lifecycles(five_cols).unwrap_err(),
        "受支持版本表格列数变化: 4"
    );
    let only_main = r#"<section id="supported-versions"><table><tbody>
        <tr><td>main</td><td>PEP 826</td><td>feature</td><td>2027-10-06</td><td>2032-10</td><td>人</td></tr>
        </tbody></table></section>"#;
    assert_eq!(
        upstream::python::lifecycles(only_main).unwrap_err(),
        "受支持版本表格中没有正式版本通道"
    );
    // EOL 那格是 "tbd" → 日期无效,报错而不是把该行丢掉
    let bad_date = r#"<section id="supported-versions"><table><tbody>
        <tr><td>3.12</td><td>PEP 693</td><td>security</td><td>2026-10-01</td><td>tbd</td><td>人</td></tr>
        </tbody></table></section>"#;
    let err = upstream::python::lifecycles(bad_date).unwrap_err();
    assert!(err.contains("生命周期日期无效"), "{err}");
}

// ── dotnet ─────────────────────────────────────────────────────────────────

/// 判据:真实 releases-index(2026-12-07)→ 只剩 11.0(STS · 活跃)与 10.0(LTS · 活跃),
/// 9.0/8.0 的 `support-phase:"eol"` 整线出局;版本号取 `latest-runtime`,不是 SDK 号。
#[test]
fn dotnet_channels_match_supported_lines() {
    let channels = upstream::dotnet::channels(DOTNET_INDEX, TODAY).unwrap();
    let got: Vec<(&str, &str, &str, &str)> = channels
        .iter()
        .map(|c| {
            (
                c.key.as_str(),
                c.label.as_str(),
                c.detail.as_str(),
                c.head(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "dotnet-11.0",
                ".NET 11.0",
                "STS · 活跃支持 · SDK 11.0.100 · 支持至 2028-11-14",
                "11.0.0"
            ),
            (
                "dotnet-10.0",
                ".NET 10.0",
                "LTS · 活跃支持 · SDK 10.0.404 · 支持至 2028-11-14",
                "10.0.15"
            ),
        ],
        "dotnet 受支持线口径"
    );
    assert_eq!(channels[0].releases[0].published, "2026-11-10");
}

/// 反例:preview 线整条出局(实测 2026-06-09 那份索引里 11.0 是 `support-phase:"preview"`、
/// `latest-runtime:"11.0.0-preview.5.26302.115"`);maintenance 线保留;
/// `eol-date` 已过的线按 today 出局(同一份索引换到 2026-12-07,9.0/8.0 因 2026-11-10 过期而消失)。
#[test]
fn dotnet_drops_preview_lines_and_expired_eol() {
    let at_jun = upstream::dotnet::channels(DOTNET_INDEX_JUN, "2026-06-09").unwrap();
    let keys: Vec<&str> = at_jun.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(
        keys,
        ["dotnet-10.0", "dotnet-9.0", "dotnet-8.0"],
        "preview 的 11.0 必须出局"
    );
    assert_eq!(
        at_jun[1].detail,
        "STS · 维护支持 · SDK 9.0.315 · 支持至 2026-11-10"
    );
    assert_eq!(
        at_jun[0].head(),
        "10.0.9",
        "取 latest-runtime,不是 latest-sdk"
    );
    // 同一份索引,今天看 9.0/8.0 的 eol 已过
    let at_today = upstream::dotnet::channels(DOTNET_INDEX_JUN, TODAY).unwrap();
    let keys: Vec<&str> = at_today.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["dotnet-10.0"], "eol-date 已过的线要出局");
    // 结构漂移一律 Err(旧仓 remote.go:102-133)
    let unknown_phase = DOTNET_INDEX.replace(
        "\"support-phase\":\"active\"",
        "\"support-phase\":\"golden\"",
    );
    let err = upstream::dotnet::channels(&unknown_phase, TODAY).unwrap_err();
    assert!(
        err.contains("support-phase") && err.contains("无法识别"),
        "{err}"
    );
    let bad_runtime = DOTNET_INDEX.replace(
        "\"latest-runtime\":\"11.0.0\"",
        "\"latest-runtime\":\"11.0.0-preview.5\"",
    );
    let err = upstream::dotnet::channels(&bad_runtime, TODAY).unwrap_err();
    assert!(err.contains("不是正式版本"), "{err}");
    let dup = format!(
        "{{\"releases-index\":[{},{}]}}",
        r#"{"channel-version":"11.0","latest-release":"11.0.0","latest-release-date":"2026-11-10","support-phase":"active","release-type":"sts","latest-runtime":"11.0.0","latest-sdk":"11.0.100","eol-date":""}"#,
        r#"{"channel-version":"11.0","latest-release":"11.0.1","latest-release-date":"2026-11-10","support-phase":"active","release-type":"sts","latest-runtime":"11.0.1","latest-sdk":"11.0.101","eol-date":""}"#
    );
    let err = upstream::dotnet::channels(&dup, TODAY).unwrap_err();
    assert!(err.contains("重复出现"), "{err}");
    let all_eol = r#"{"releases-index":[{"channel-version":"6.0","latest-release":"6.0.36","latest-release-date":"2024-11-12","support-phase":"eol","release-type":"lts","latest-runtime":"6.0.36","latest-sdk":"","eol-date":"2024-11-12"}]}"#;
    assert_eq!(
        upstream::dotnet::channels(all_eol, TODAY).unwrap_err(),
        ".NET 发布索引中没有受支持的版本线"
    );
}

// ── java ───────────────────────────────────────────────────────────────────

/// 判据:真实的 available_releases → 取 25(LTS)与 27(feature)两条线;
/// 真实的两页 GA → Java 27 / Java 25 两条通道,版本号取 `openjdk_version` 原串,
/// 日期取 timestamp 的 UTC 日,话术 `LTS|Feature · Temurin JDK HotSpot GA`。
#[test]
fn java_channels_match_adoptium_pages() {
    let features = upstream::java::features(JAVA_INFO).unwrap();
    assert_eq!(
        features,
        [25, 27],
        "features = [most_recent_lts, most_recent_feature_release]"
    );
    let channels = upstream::java::channels(&[(25, JAVA_25_PAGE), (27, JAVA_27_PAGE)]).unwrap();
    let got: Vec<(&str, &str, &str, &str)> = channels
        .iter()
        .map(|c| {
            (
                c.key.as_str(),
                c.label.as_str(),
                c.detail.as_str(),
                c.head(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "27",
                "Java 27",
                "Feature · Temurin JDK HotSpot GA",
                "27.0.1.1+4"
            ),
            (
                "25",
                "Java 25",
                "LTS · Temurin JDK HotSpot GA",
                "25.0.5.1+2-LTS"
            ),
        ],
        "java 通道按 feature 降序,话术取 version_data.optional"
    );
    assert_eq!(channels[0].releases[0].published, "2026-11-18");
    // 页内取第一条通过校验的行(DESC ⇒ 最新 GA),第 2/3 条留在原地
    assert_eq!(
        upstream::java::channel(25, JAVA_25_PAGE)
            .unwrap()
            .unwrap()
            .head(),
        "25.0.5.1+2-LTS"
    );
}

/// 反例:同一条 release 换到别的 feature 问(问 21 却拿 25 的行)必须出局;
/// 只给 linux 包(实测 `os=linux` 那份真实响应)⇒ 没有 windows/x64/jdk/hotspot 那条
/// binaries,整行出局,全线为空时 Err 而不是空表。
#[test]
fn java_rejects_other_feature_and_other_os_packages() {
    assert!(
        upstream::java::channel(21, JAVA_25_PAGE).unwrap().is_none(),
        "major 不等于所问 feature 的行不能要"
    );
    assert!(
        upstream::java::channel(25, JAVA_25_LINUX_PAGE)
            .unwrap()
            .is_none(),
        "只有 linux 包的行不能要"
    );
    let err = upstream::java::channels(&[(25, JAVA_25_LINUX_PAGE)]).unwrap_err();
    assert_eq!(err, "Adoptium 响应中未找到 Temurin JDK HotSpot GA 版本");
    // vendor / release_type 两道闸(形状取自真实响应,值改写 —— 实测端点已按 query 筛过,
    // 站点不会给别的 vendor,所以这两条是**构造反例**,不是抓来的证据)
    let other_vendor = JAVA_25_PAGE.replace("\"vendor\":\"eclipse\"", "\"vendor\":\"amazon\"");
    assert!(
        upstream::java::channel(25, &other_vendor)
            .unwrap()
            .is_none(),
        "非 eclipse 的行不能要"
    );
    let beta = JAVA_25_PAGE.replace("\"release_type\":\"ga\"", "\"release_type\":\"beta\"");
    assert!(
        upstream::java::channel(25, &beta).unwrap().is_none(),
        "非 ga 的行不能要"
    );
    // 通道信息残缺 → Err(旧仓 remote.go:135-137)
    assert_eq!(
        upstream::java::features(r#"{"most_recent_feature_release":0,"most_recent_lts":25}"#)
            .unwrap_err(),
        "Adoptium 发布通道响应不完整"
    );
}

/// 判据(形态归一):JEP223 严格串 —— 旧式 `1.8.0_402` 归一到 feature 8,
/// `-LTS` 尾巴与 `+b`/`-b` build 段都吃掉;非正式版形态一律解不出。
#[test]
fn java_version_line_and_compare_handle_legacy_forms() {
    assert_eq!(upstream::java::version_line("1.8.0_402"), "8");
    assert_eq!(upstream::java::version_line("25.0.5.1+2-LTS"), "25");
    assert_eq!(upstream::java::version_line("27.0.1.1+4"), "27");
    assert_eq!(
        upstream::java::version_line("1.8.0_402-ea"),
        "",
        "带 -ea 的形态不算正式版"
    );
    assert_eq!(upstream::java::version_line(""), "");
    use std::cmp::Ordering;
    assert_eq!(
        upstream::java::compare("1.8.0_402", "8.0.402"),
        Some(Ordering::Equal)
    );
    assert_eq!(
        upstream::java::compare("25.0.5", "25.0.5.1"),
        Some(Ordering::Less)
    );
    assert_eq!(
        upstream::java::compare("27+35", "27.0.0+35"),
        Some(Ordering::Equal)
    );
    assert_eq!(upstream::java::compare("21.0.2", "not-a-version"), None);
}

// ── 端点表 / 调度面 ────────────────────────────────────────────────────────

/// 判据:六家的端点、固定头与正文上限逐字对旧仓常量(装配根落适配器时不必再抄一遍)。
#[test]
fn plan_carries_hanxi_endpoint_shapes_verbatim() {
    let expect = [
        (
            "git",
            "https://api.github.com/repos/git-for-windows/git/releases?per_page=10",
            4u64 << 20,
        ),
        ("go", "https://go.dev/dl/?mode=json", 1u64 << 20),
        (
            "dotnet",
            "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json",
            256u64 << 10,
        ),
    ];
    for (tool, url, max) in expect {
        let plan = upstream::plan(tool);
        assert_eq!(plan.len(), 1, "{tool} 第一批应只有一颗端点");
        assert_eq!(plan[0].url, url, "{tool} 端点漂了");
        assert_eq!(plan[0].max_bytes, max, "{tool} 正文上限漂了");
    }
    let node = upstream::plan("node");
    assert_eq!(
        node.iter().map(|r| r.url.as_str()).collect::<Vec<_>>(),
        [
            "https://nodejs.org/dist/index.json",
            "https://raw.githubusercontent.com/nodejs/Release/main/schedule.json"
        ]
    );
    assert_eq!(node[1].max_bytes, 512 << 10);
    let py = upstream::plan("python");
    assert_eq!(
        py.iter().map(|r| r.url.as_str()).collect::<Vec<_>>(),
        [
            "https://www.python.org/api/v2/downloads/release/?is_published=true&pre_release=false",
            "https://devguide.python.org/versions/"
        ]
    );
    assert_eq!(
        py[0].headers,
        &[("Accept", "application/json")][..],
        "发布 API 的 Accept"
    );
    assert_eq!(
        py[1].headers,
        &[("Accept", "text/html")][..],
        "生命周期页是 HTML,不是 JSON"
    );
    assert_eq!(
        upstream::plan("git")[0].headers,
        &[
            ("Accept", "application/vnd.github+json"),
            ("X-GitHub-Api-Version", "2022-11-28")
        ][..],
        "GitHub 的两枚固定头"
    );
    assert_eq!(
        upstream::plan("java")[0].max_bytes,
        64 << 10,
        "通道信息那颗的上限"
    );
    assert_eq!(
        upstream::java::info_endpoint(),
        "https://api.adoptium.net/v3/info/available_releases"
    );
    assert_eq!(
        upstream::java::feature_endpoint(25),
        "https://api.adoptium.net/v3/assets/feature_releases/25/ga?architecture=x64&heap_size=normal&image_type=jdk&jvm_impl=hotspot&os=windows&page=0&page_size=20&project=jdk&sort_method=DEFAULT&sort_order=DESC&vendor=eclipse"
    );
    // 下载页常量(屏上"去下载"跳转用)
    assert_eq!(
        upstream::download_page("git"),
        Some("https://git-scm.com/download/win")
    );
    assert_eq!(upstream::download_page("go"), Some("https://go.dev/dl/"));
    assert_eq!(
        upstream::download_page("node"),
        Some("https://nodejs.org/en/download")
    );
    assert_eq!(
        upstream::download_page("python"),
        Some("https://www.python.org/downloads/windows/")
    );
    assert_eq!(
        upstream::download_page("dotnet"),
        Some("https://dotnet.microsoft.com/download/dotnet")
    );
    assert_eq!(
        upstream::download_page("java"),
        Some("https://adoptium.net/temurin/releases/")
    );
}

/// 判据:调度面只认抄完的六家。未取证的家(npm/omp/protoc/…)**必须**报"未取证",
/// 而不是回空表或退化成 GitHub 源 —— 这正是 `native_wiring.rs` 里那条 `!has_upstream()`
/// 现在还不能翻的原因。
#[test]
fn dispatch_refuses_sources_that_were_not_transcribed() {
    for tool in ["npm", "pnpm", "omp", "protoc-gen-go-grpc", ""] {
        assert!(upstream::plan(tool).is_empty(), "{tool} 没有取证过的端点表");
        let err = upstream::parse(tool, TODAY, "", &[String::new()]).unwrap_err();
        assert!(err.contains("未取证的官网源"), "{tool}: {err}");
    }
    // 已知家但响应没抓够 → 也是 Err(不许拿半份数据演"没有新版")
    let err = upstream::parse("node", TODAY, "", &[String::from("[]")]).unwrap_err();
    assert!(err.contains("官网响应不足"), "{err}");
}

/// 判据:`parse` 把六家的原文串成通道,`flatten` 交出接缝要的扁平版本行。
#[test]
fn dispatch_parses_every_transcribed_site_and_flattens_for_the_seam() {
    // git
    let reading = upstream::parse("git", TODAY, "", &[GIT_JSON.to_string()]).unwrap();
    assert_eq!(reading.channels.len(), 1);
    assert_eq!(reading.channels[0].head(), "2.56.1.windows.2");
    assert!(reading.pending.is_none());
    // go
    let reading = upstream::parse("go", TODAY, "", &[GO_JSON.to_string()]).unwrap();
    assert_eq!(reading.channels.len(), 2);
    // node / python / dotnet
    let reading = upstream::parse(
        "node",
        TODAY,
        "",
        &[NODE_INDEX.to_string(), NODE_SCHEDULE.to_string()],
    )
    .unwrap();
    assert_eq!(reading.channels[0].key, "lts");
    let reading = upstream::parse(
        "python",
        TODAY,
        "3.12.1",
        &[PY_RELEASES.to_string(), PY_LIFECYCLE_HTML.to_string()],
    )
    .unwrap();
    assert_eq!(reading.channels.len(), 2);
    let reading = upstream::parse("dotnet", TODAY, "", &[DOTNET_INDEX.to_string()]).unwrap();
    assert_eq!(reading.channels[0].key, "dotnet-11.0");
    // java 的第一批只给"要抓哪两条线"
    let reading = upstream::parse("java", TODAY, "", &[JAVA_INFO.to_string()]).unwrap();
    assert_eq!(reading.pending.as_deref(), Some(&[25u64, 27][..]));
    // flatten → collect 的接缝形状(顺序 = 通道序,头版本在首)
    let channels = upstream::parse(
        "python",
        TODAY,
        "3.12.1",
        &[PY_RELEASES.to_string(), PY_LIFECYCLE_HTML.to_string()],
    )
    .unwrap()
    .channels;
    let flat = upstream::ordering::flatten(&channels, true);
    let got: Vec<(&str, bool)> = flat.iter().map(|r| (r.version.as_str(), r.stale)).collect();
    assert_eq!(got, [("3.15.2", true), ("3.12.11", true)]);
}

/// 判据:本机线置顶(旧仓 `remoteversion/ordering.go:7-31`)—— 少于两条不动,
/// 本机线解不出不动,命中第 i 条时稳定地把第 i 条挪到最前。
#[test]
fn local_line_prioritization_moves_only_the_matching_channel() {
    let channels = upstream::parse("java", TODAY, "", &[JAVA_INFO.to_string()])
        .unwrap()
        .pending;
    assert_eq!(channels, Some(vec![25, 27]));
    let mut chs = upstream::java::channels(&[(25, JAVA_25_PAGE), (27, JAVA_27_PAGE)]).unwrap();
    upstream::ordering::prioritize_local_line(&mut chs, "1.8.0_402", "java");
    assert_eq!(
        chs.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
        ["27", "25"],
        "本机 8 线在这两页里不存在,顺序不动"
    );
    upstream::ordering::prioritize_local_line(&mut chs, "25.0.4", "java");
    assert_eq!(
        chs.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
        ["25", "27"]
    );
    // 解不出本机线 → 不动
    upstream::ordering::prioritize_local_line(&mut chs, "", "java");
    assert_eq!(
        chs.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(),
        ["25", "27"]
    );
    // 一条通道时不动(少于两条直接返回)
    let mut single = upstream::go::channels(GO_JSON).unwrap();
    single.truncate(1);
    upstream::ordering::prioritize_local_line(&mut single, "1.26.1", "go");
    assert_eq!(single[0].key, "stable");
}

/// 判据:各家的严格版本口径互不串线(旧仓每家一枚 `Compare`;这里钉的是百工的
/// `upstream::compare`,屏上关系那一档仍由 `collect.rs::upstream_query` 用 `facts` 算)。
#[test]
fn per_site_compare_does_not_borrow_another_sites_shape() {
    use std::cmp::Ordering;
    // git 的四元组:`.windows.2` 比 `.windows.1` 新
    assert_eq!(
        upstream::ordering::compare("git", "2.56.1.windows.2", "2.56.1.windows.1"),
        Some(Ordering::Greater)
    );
    // go:两段形态补零可比
    assert_eq!(
        upstream::ordering::compare("go", "1.26", "1.26.0"),
        Some(Ordering::Equal)
    );
    assert_eq!(
        upstream::ordering::compare("go", "1.9.0", "1.26.0"),
        Some(Ordering::Less),
        "不许退成字典序"
    );
    // python:两段按 X.Y.0 参与比较;rc 形态解不出
    assert_eq!(
        upstream::ordering::compare("python", "3.12", "3.12.0"),
        Some(Ordering::Equal)
    );
    assert_eq!(
        upstream::ordering::compare("python", "3.12.1", "3.12.1rc1"),
        None
    );
    // dotnet:预发布后缀一律解不出
    assert_eq!(
        upstream::ordering::compare("dotnet", "11.0.0-preview.5", "11.0.0"),
        None
    );
    assert_eq!(
        upstream::ordering::compare("dotnet", "10.0.15", "9.0.17"),
        Some(Ordering::Greater)
    );
    // node:代号后缀解不出
    assert_eq!(
        upstream::ordering::compare("node", "26.14.0", "26.14.0-lithium"),
        None
    );
    // 未取证的家一律 None(不能让屏上"看起来能比")
    assert_eq!(upstream::ordering::compare("npm", "1.2.3", "1.2.4"), None);
    assert_eq!(upstream::ordering::version_line("npm", "1.2.3"), "");
}

/// 判据:解析层的行是**归一后**的形态(旧仓各家 `fmt.Sprintf("%d.%d.%d", …)`),
/// 站点原串的 `v` / `go` 前缀与补丁缺段都不留。
#[test]
fn rows_are_canonical_not_raw_tags() {
    let rows = upstream::git::releases(GIT_JSON).unwrap();
    assert!(
        rows.iter().all(|r| !r.version.starts_with('v')),
        "git 的 v 前缀应被去掉"
    );
    let chs = upstream::go::channels(GO_JSON).unwrap();
    assert!(
        chs.iter().all(|c| !c.head().starts_with("go")),
        "go 的 go 前缀应被去掉"
    );
    let nodes = upstream::node::channels(NODE_INDEX, NODE_SCHEDULE, TODAY).unwrap();
    assert!(
        nodes.iter().all(|c| !c.head().starts_with('v')),
        "node 的 v 前缀应被去掉"
    );
    // 归一后的三段形态
    let rows: Vec<Row> = upstream::python::releases(PY_RELEASES).unwrap();
    assert!(rows.iter().all(|r| r.version.matches('.').count() == 2));
    // Channel 的 head() 对空通道给空串(旧仓 `len(Releases)==0` 时的同款取法)
    let empty = Channel {
        key: "x".into(),
        label: "X".into(),
        detail: String::new(),
        releases: Vec::new(),
    };
    assert_eq!(empty.head(), "");
}

/// 反例/补档:两条**真实 fixture 触发不到**的分支,用合成行钉住,并标明合成:
/// · node 的 `Maintenance LTS` 话术(旧仓 `remote.go:152-157`)—— 真实 schedule 里
///   v26 的 maintenance 是 2027-10-20,而 v27 的 lts(2027-10-20)一旦到日就会把 LTS 线
///   顶到 27(真实索引里 27 只有 alpha 行,直接 Err),所以这一档在真实数据下够不着;
/// · dotnet 的 `eol-date` 为空时 detail 不带"支持至"那截(旧仓 `remote.go:190-201`)。
/// schedule/index 的形状与键完全照真实响应,只把日期改成够得着的值。
#[test]
fn maintenance_lts_wording_and_eol_less_detail_need_synthetic_dates() {
    let sched = r#"{"v26":{"start":"2026-05-05","lts":"2026-10-28","maintenance":"2026-11-01","end":"2029-04-30","codename":"Lithium"}}"#;
    let chs = upstream::node::channels(NODE_INDEX, sched, "2026-12-07").unwrap();
    assert_eq!(chs.len(), 1, "合成 schedule 只留 v26 一条活线");
    assert_eq!(chs[0].detail, "Lithium · Maintenance LTS");
    assert_eq!(chs[0].head(), "26.14.0");

    let no_eol = DOTNET_INDEX.replace("\"eol-date\":\"2028-11-14\"", "\"eol-date\":\"\"");
    let chs = upstream::dotnet::channels(&no_eol, TODAY).unwrap();
    assert_eq!(
        chs[0].detail, "STS · 活跃支持 · SDK 11.0.100",
        "无 eol-date 就不该有\"支持至\"那截"
    );
    assert_eq!(chs[0].releases[0].published, "2026-11-10");
}

/// 判据:dotnet 的 `latest-release-date` 若是 RFC3339 全串,要归一成 UTC 日期
/// (两份真实快照都只给 ISO 日期,这一档够不着 ⇒ 用改写值的同一行钉形状)。
#[test]
fn dotnet_release_date_accepts_rfc3339_and_rejects_garbage() {
    let iso = DOTNET_INDEX.replace(
        "\"latest-release-date\":\"2026-11-10\"",
        "\"latest-release-date\":\"2026-11-10T09:00:00Z\"",
    );
    let chs = upstream::dotnet::channels(&iso, TODAY).unwrap();
    assert_eq!(
        chs[0].releases[0].published, "2026-11-10",
        "RFC3339 → UTC 日期"
    );
    let junk = DOTNET_INDEX.replace(
        "\"latest-release-date\":\"2026-11-10\"",
        "\"latest-release-date\":\"10 Nov 2026\"",
    );
    let err = upstream::dotnet::channels(&junk, TODAY).unwrap_err();
    assert!(err.contains("不是可识别的发布日期"), "{err}");
}

/// 判据:`latest-runtime` 缺失时回退 `latest-release`(旧仓 `remote.go:122-125`),
/// 回退后仍按严格三段闸判。两份真实索引每条都有 latest-runtime ⇒ 这一支也只能用改写行。
#[test]
fn dotnet_runtime_falls_back_to_latest_release_when_missing() {
    let fallback = DOTNET_INDEX.replace("\"latest-runtime\":\"11.0.0\"", "\"latest-runtime\":\"\"");
    let chs = upstream::dotnet::channels(&fallback, TODAY).unwrap();
    assert_eq!(chs[0].head(), "11.0.0", "回退到 latest-release");
    let bad = DOTNET_INDEX
        .replace("\"latest-runtime\":\"11.0.0\"", "\"latest-runtime\":\"\"")
        .replace(
            "\"latest-release\":\"11.0.0\"",
            "\"latest-release\":\"11.0.0-rc1\"",
        );
    let err = upstream::dotnet::channels(&bad, TODAY).unwrap_err();
    assert!(err.contains("不是正式版本"), "{err}");
}
