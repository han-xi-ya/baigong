//! bg-modules —— Module trait + Registry(对应 hanxi extapi.Module + catalog.go 单源)。
//!
//! 一个托管模块 = 一份 `spec.rs`(纯数据 Spec)+ 超限才写的 `mod.rs` 方言。
//! 现状统计:35 托管里约 12 个需要非空方言(ARCHITECTURE §3)。
//! 方言预算 ≤300 行由 `cargo xtask check` 的 dialect 闸门机械保证。
//!
//! 样例形态(四类各一;snipaste 已砍 D12,零方言样例看 airsnip 的 spec):
//! - **[`airsnip`]** —— 托管 + WM_COMMAND 信使方言;
//! - **[`openidea`]** —— 双通道 + COPYDATA 信使;
//! - **[`frpc`]** —— Hosted 版本面 + 方言 rpc;
//! - **[`nanazip`]** —— 包渠道形态(MSIX):已装真相 = 包注册查询,零进程托管,装卸/删缓存独立两动作。

pub mod registry;
pub mod trait_;

pub mod airsnip;
// bcu = 双层锚点(外层启动器/内层 win-x64 真身)+ 提权未接线首家:判据与实测缺口单源在 `bcu/spec.rs` 头注。
pub mod bcu;
// bili23 = B 站下载器纯托管首家(D52 批 G / MODULES 批 G-3a,2026-12-07):不内嵌、不代做下载,
// "不承诺永远能下"与"凭据不回显/不代存"是声明面硬口径,逐字段见 `bili23/spec.rs` 头注。
pub mod bili23;
// ccswitch = 便携 zip + 单实例信使唤窗首家(D52 批 B,2026-12-06):切换供应商不内嵌,
// 逐字段取证与引擎缺口清单见 `ccswitch/spec.rs` 头注;唤窗/数据目录两颗钮今天 Unwired。
pub mod ccswitch;
// envcheck = 自建轨道第五家(D57a ⑨ 检测半边):只读探测,装/升/卸整族零声明(卸未批 ⇒ 不做也不出入口)。
pub mod envcheck;
// crossdesk = 批 G-4(D56/D59):上游在 hanxi 零命中 ⇒ 事实全来自 GitHub 一手;
// 两枚列表闸第一家开非默认档(tag_glob 挡滚动 latest,require_official_digest 因 891/891 带摘要)。
pub mod crossdesk;
pub mod flclash;
pub mod frpc;
// guoheview = 自建 JSON 发布接口首家(D56 批 G-2b,2026-12-07):stable/beta 两渠道、官方只给 MD5、
// 便携 zip 解包 + 多实例无参拉起;远程链三条引擎阻塞(`Source::Channels` 未接线 / 无 JSON feed 解析器 /
// `verify_file_digest` 不认 md5)与逐字段取证见 `guoheview/spec.rs` 头注与 `facts::ENGINE_GAPS`。
pub mod guoheview;
// heukms = HEU KMS 激活工具的托管方言(D52 批 G-3b,2026-12-07):在册三家之一(`hidden` 默认隐藏、
// 搜索可达,D6);远程表按 hanxi 四闸实测只 10 行可自动安装,资产形制 `AssetRule::PortableRar5`
// 已在引擎在册,但**解包器缺**(D65 待裁 ⇒ 远程安装今天走不通,只剩本机导入)、
// 激活动作**永不代跑**(红线判据三层扫)、上游**无 LICENSE**(分发边界待裁)。
// 逐字段取证与缺口账见 `heukms/spec.rs` 头注与 `facts::ENGINE_GAPS`。
pub mod heukms;
// lan = 自建轨道第六家(D57a ⑥):局域网在线设备发现;有界并发 64 + 可取消 + 范围红线(只许私网)。
pub mod lan;
// mangodisk = 裸 EXE 逐版改名 + 三枚三哈希首家(D52 批 C,2026-12-06):扫描/清理一律不代做,
// 逐字段取证与引擎缺口清单见 `mangodisk/spec.rs` 头注。
pub mod mangodisk;
// publicip = 自建轨道第七家(D57a ⑤):多源出口 IP 诊断,逐源报告不合并;出网走注入接缝。
pub mod publicip;
// nanazip = 包渠道形态(MSIX)首家:2026-12-04 D39「只读半步」进编译(注册查询/三态/激活/雷达),
// 装卸与删缓存链 2026-12-06 批 A 已落装配根(pkgchan + hosted_action_package),进度与逐条判据单源在 `nanazip/spec.rs` 头注的接线点清单。
pub mod nanazip;
pub mod openidea;
// papertodo = 裸 EXE + 数据随套件目录首家(D52 批 C,2026-12-06):argv 词表取证与"删目录=删便签"两条红线
// 见 `papertodo/spec.rs` 头注。
pub mod papertodo;
// piik = headless 服务首家(D52 批 C,2026-12-06):无窗无托盘无提权、stdin 优雅停、界面即浏览器;
// 端口/数据目录两枚上下文与远程链两条拦路石逐字段见 `piik/spec.rs` 头注。
// piclite = MSI 管理提取首家(D56 批 G-1a,2026-12-07):托管改图工具,
// 声明面**零个图片操作动词**(压缩在 PicLite 自有窗口里跑,百工不代跑用户原图)。
pub mod piclite;
// recordly = NSIS 在线安装器首家(D52 批 G-2a,2026-12-07):`/S /D=` 静默装 + 覆盖式单目录 +
// 信使唤窗(不 Wait、不进 Job);裸名资产今天走 `AssetRule::NsisBareName` 两遍档,
// 逐字段取证与拦路石见 `recordly/spec.rs` 头注。
pub mod piik;
pub mod recordly;
// markeron = 屏幕标注(D52 批 G-1c,2026-12-07):托管启停 + 上游单实例信使切换标注;
// 信使那一枚引擎件(不受治理的一次性拉起)未接 ⇒ `toggle_annotate` 今天 Unwired,
// 逐字段取证与推算位自曝口径见 `markeron/spec.rs` 头注。
pub mod markeron;
// quicklook = 命名管道首家(D52 批 C 首件,2026-12-06):预览由机主按空格发起,百工不代发;
// 管道原语已实装但装配根零消费点 ⇒ reload 钮今天 Unwired,逐条判据见 `quicklook/spec.rs` 头注。
pub mod quicklook;
// rufus = 裸 EXE 交付形态首家(D52 批 B,2026-12-06):单文件便携 exe 经装配根
// install_bare_exe 通路落位;逐字段取证与引擎缺口清单见 `rufus/spec.rs` 头注。
pub mod rufus;
// sysinfo = 自建模块轨道第一家(D57a ①,机主批准):零进程、零落盘、零出网的只读档案。
// 轨道形状(目录条目 kind=Native + spec()=None + rpc 三动词 + 分档结果表)见 `sysinfo/spec.rs` 头注。
pub mod sysinfo;
// portkill = 自建轨第二家(D57a ②查询档):iphlpapi 四路表源只读,执行档第④批另派。
pub mod portkill;
// portscan = 自建轨道第七家(D57a ⑦,2026-12-07):高并发多端口扫描 + 轻量 banner/HTTP 指纹,
// 探测件住方言层(std::net,非 unsafe ⇒ 不触 D60 那条边),出网与范围两闸在派发之前;
// 取舍、五硬口径与未证实项见 `portscan/spec.rs` 头注与 `portscan/facts.rs`。
pub mod portscan;
// termora = 包装层固定名(tree_prefix 不许带下划线,否则远程链从第一天起全拒)首家(D52 批 B):
// 逐字段取证与凭据红线见 `termora/spec.rs` 头注;唤窗/数据目录两颗钮今天 Unwired。
pub mod termora;
// translucenttb = 包渠道形态第二家(D36/D52,2026-12-06):通用面四处仍按第一家形制硬编,装卸链今天全哑;
// 形态取舍、逐字段取证与前置批表见 `translucenttb/spec.rs` 头注。两颗钮今天 Unwired。
// wifi = 自建轨道第四家(D57a ③):已保存 WiFi 配置只读查询,密码默认遮罩、按需才给原文。
pub mod translucenttb;
pub mod wifi;
pub mod windterm;
// wsl = 自建轨道第六家(D57a ⑪ 首片):发行版列表 + 启停,启停两动词各自现调
// 能力闸;取舍、四红线与未证实项见 `wsl/spec.rs` 头注与 `wsl/facts.rs`。
pub mod wsl;

// **上面八条 `pub mod <方言>;`(2026-12-06 批 B:rufus/bcu/ccswitch 进册,计数注释别再留化石) 就是"已注册骨架模块"的唯一真相**:
// - `cargo xtask gate` 的 dialect 闸按它区分"注册中超预算 = 硬失败"与"未注册超预算 = 黄线";
// - 每目录内的 `crate::register_module!` 决定 Catalog 条数(linkme 库存量),两边必须同数;
// - `bg-app/tests/dispatch_offline.rs` 钉的骨架模块数即此处条数(测试里不许抄第二份名单)。
// 其余 52 模块目录随波次批次在此追加 MODULES.md 对应清单。

pub use registry::{CatalogEntry, KindTag, Registration, Registry, REGISTRY_PLANNED};
pub use trait_::{Module, ModuleKind, UpdateInfo};
