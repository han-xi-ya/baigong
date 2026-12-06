//! piclite(PicLite 图轻,本地图片/GIF 压缩工具)的 Spec 声明面 —— 全部差异进数据,
//! 每个非常规取值就地配"为什么 + 出处"。
//!
//! **实证基线(2026-12-07 现场重取,不采信 `docs/refactor/spec-draft-c.md:104-127`)**:
//! - 一手代码:`../hanxi/internal/modules/piclite/` 全目录逐文件读完(`module.go`/
//!   `service.go`/`store.go`/`models.go` + `version/`5 件 + `instance/`4 件,非测试 1331 行);
//! - 上游一手实测(GitHub API,**未下载任何包文件**):
//!   `api.github.com/repos/amiaoapp/PicLite` → HTTP 200(`full_name=amiaoapp/PicLite`、
//!   `archived=false`、`license=GPL-3.0`、`pushed_at=2026-12-02`);
//!   `…/releases?per_page=100` → **83 条即全量**(第二页空,响应体 1,709,289 字节、
//!   916 枚资产);数值全部冻结在 [`facts`],本文件只引用不复述;
//!   Contents API @ main 取回 `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、
//!   `docs/MCP.md`。
//!
//! **与草案/在册读数的五处差异(实况优先,逐条已回写进下方字段注)**:
//! 1. **交付形制实测**:每条 release 恒发 `PicLite_<ver>_x64_en-US.msi`(83/83),
//!    另有 35 条并发**恒定名**的 `PicLite-Windows-x64-portable.zip`(名字里没有版本段)
//!    ⇒ 本家走 MSI 不是照抄 hanxi 的偏好,而是**引擎今天只走得住 MSI**
//!    (`AssetRule::pick` 要求版本出现在资产名里,见 [`facts::PORTABLE_ZIP_ASSET`]);
//! 2. **摘要覆盖与 windterm 相反**:实测 **916/916 全部带官方 `sha256:` digest**(0 缺失)
//!    ⇒ 不需要 `min_version` 去挡"早期没摘要"的洞,也不需要降级链;
//! 3. **draft/prerelease/tag 形状三项实测全零**(83 条 draft=0、prerelease=0、
//!    tag 全为 `vX.Y.Z`,916/916 带官方摘要)⇒ hanxi 的三道列表闸今天淘汰 0 条;
//!    百工侧的列表层两道闸本家因此**走默认档**与在册各家同形(§6.7 待办第 8/9 条的
//!    引擎缺件在本家**没有受害者**,与"windterm/piik 受害"不同档);
//! 4. **草案与 hanxi 注释的"便携线自 v1.8.6 起"是化石**:实测首现于 **v1.6.0**
//!    ([`facts::MEASURED_PORTABLE_FIRST_TAG`]);
//! 5. **本家有一条在册各家都没有的运行期事实**:上游内置更新器
//!    (`plugins.updater.endpoints` 指向自己的 `latest.json`,`installMode:"passive"`,
//!    见 [`facts::UPSTREAM_BUILT_IN_UPDATER`]),而 MSI 提取产物里**没有** ccswitch 那种
//!    `portable.ini` 官方禁用标记 ⇒ 只如实记账,不注入猜测的环境变量、不新增声明位。
//!
//! # 本模块最重要的一条纪律(批处理与用户原图)
//! PicLite 的业务是**批处理改文件**的工具:上游自带一条机器可驱动的批量面
//! (`piclite.exe --mcp` 起 stdio MCP 服务,`piclite_compress`/`piclite_convert` 的 `paths`
//! 是绝对路径数组,`docs/MCP.md:7、:16-17`)。百工**绝不代跑覆盖用户原图的动作** ——
//! 与 rufus 不碰用户磁盘、mangodisk 不代删同族。三条一手实证说明这件事在 hanxi 侧
//! 本来就不做:
//! - `piclite/module.go:6-7` 包注原文「纯托管不内嵌……**所有图片操作在 PicLite 自有窗口完成**」;
//! - `piclite/service.go:42-43`「压缩工作台本身不内嵌:打开 PicLite 自有窗口操作」;
//! - hanxi 前端的原话 `frontend/src/views/PicLiteView.vue:18`「压缩/悬浮/图床操作在
//!   PicLite 自有界面完成」。
//!
//! ⇒ 结论(逐条回答任务书的三个性质问题,证据列在 [`facts::UPSTREAM_BATCH_SURFACE`]):
//! ① 压缩是**它自己窗口内的用户操作**,hanxi 的 18 颗 Wails 绑定 RPC 逐条枚举零个图片操作动词;
//! ② 既无代跑,"覆盖原图还是另存"在百工侧就没有主语(上游自己的默认是**另存不覆盖**,
//!   `docs/MCP.md:16-19` 三条工具逐条写明);③ 批量入口**确实存在**(上游 MCP 与文件夹监测),
//! 所以声明面必须**零个此类动词并写判据** —— 照 quicklook「连 Unwired 都不标」的做法:
//! 标了就等于宣称"接上就能代跑"。判据钉在 `tests/piclite_spec.rs`,词表在
//! [`facts::FORBIDDEN_IMAGE_ACTION_IDS`] / [`facts::FORBIDDEN_IMAGE_WORDS`] /
//! [`facts::FORBIDDEN_COMPRESSION_CLAIMS`];同一性质的第二道闸是
//! `process.args` **恒空**(带 `--mcp` 启动就是"百工起的那个实例是个批量改图服务端")。
//!
//! 另两条本家专属的运行期事实:
//! - **退出即强杀**(在册第三家 `QuitSignal::Immediate`,前两家是 quicklook 与 papertodo;
//!   包渠道两家 nanazip/translucenttb 明写不选这档):
//!   上游 `prevent_close` 把关窗拦成藏进托盘、`ExitRequested` 默认拦截、无 `-quit` CLI、
//!   无命令管道(hanxi `module.go:13-16` 与 `instance/instance.go:32-45`),且**向单实例
//!   消息窗投 WM_CLOSE 是净损害**(`instance.go:42-45`)⇒ 既不声明 `window_class`,
//!   也不填 `grace_ms`;
//! - **提权与安装无关**:上游的 NSIS `-setup.exe` 是 perMachine
//!   (一手实证 `src-tauri/tauri.conf.json` `bundle.windows.nsis.installMode="perMachine"`,
//!   与 hanxi `module.go:9` 「需提权、写卸载注册表,否决」互相印证),本家取 `msiexec /a`
//!   管理提取(免管理员、不写注册表)⇒ `requires_elevation = false`;运行期也不需要管理员
//!   (hanxi piclite 全包 `elevat|管理员|runas|740` 只命中"否决 perMachine"那一处,
//!   零提权通路)⇒ `Quirks::ELEVATE` 不置位,两条轴不混(见 install_channel 注)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Layout,
    Messenger, Msi, MsiFlow, ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Source, Spec,
    ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    // 本家同档的实证:83 条 release 里 draft=0、prerelease=0、非纯语义 tag=0、无摘要=0
    // (`facts::MEASURED_*` 五枚计数,2026-12-07 API 全量)⇒ 默认档与 hanxi 的严格漏斗
    // (`remote.go:47/:174/:177/:190-195`)在今天账面上**零差异**;hanxi 的漏斗由方言层
    // [`facts::hanxi_lists`] 镜像钉住,对照闸在 `tests/piclite_spec.rs`。收紧这两枚位属
    // 引擎批(`spec_gates_default` 的 `TIGHTENED` 当前为空、点名 crossdesk 是 tag_glob
    // 第一家),本家不抢跑。
    tag_glob: None,
    require_official_digest: false,
    id: "piclite",
    // 展示名取 hanxi 两处同值的上游产品名对儿:catalog.go:369 与仓库描述原文都是
    // 「PicLite 图轻」(catalog.go:368 `Name:"PicLite"` 是英文半边)。
    name_cn: "PicLite 图轻",
    // ── 来源 ──
    // hanxi `version/remote.go:24-25` repoOwner="amiaoapp"/repoName="PicLite";
    // 2026-12-07 实测 `api.github.com/repos/amiaoapp/PicLite` → HTTP 200,`full_name` 逐字
    // 等于该拼写(未改名、未归档)。API 面(per_page/镜像回退/缓存 TTL)归 bg-artifact 通用面,
    // 模块不重复声明:hanxi 用 per_page=60(`remote.go:26`)、百工引擎恒 per_page=100,
    // 实测本家首页 83 条 / 2.04 MiB 一页装得下(`facts::MEASURED_RELEASES`)。
    source: Source::Github {
        owner: "amiaoapp".into(),
        name: "PicLite".into(),
    },
    // ── 资产形制 ──
    // MSI 是本家**唯一走得通的形态**,两条独立实证叠在一起:
    // ① 取包档:hanxi 的选包判据恒收 `PicLite_<ver>_x64_en-US.msi`
    //   (`version/remote.go:122-138` 两遍筛:lower 全等优先,后缀 `_x64_en-us.msi` ∧ 含
    //   `_<ver>_` 兜底),实测该形制 83/83 在场、每版恰一枚;
    // ② 装法档:同文件 `:114-120` 的原注说明为什么不是便携 zip —— zip 那条线可去 msiexec
    //   依赖,但"属选包判据变更的产品决策,登记待裁未擅动",百工侧同判(MODULES.md:70 D22);
    //   而**今天换 zip 在引擎上是装不上的**:`AssetRule::pick`(spec.rs:183-195)要求版本串
    //   出现在资产名里,而 `PicLite-Windows-x64-portable.zip` 是恒定名(实测),每条 release
    //   都会回"无匹配资产"—— §6.6 给 piik 记过的同一失败形制。
    // glob 取 `PicLite_*_x64_en-US.msi`:尾段锚定天然排除 `*_arm64_en-US.msi`(没有 `_x64`
    // 子串)、`*.msi.sig`(更新器签名,不是包)、`*-setup.exe`(NSIS perMachine 安装器,
    // 提权+写卸载注册表,hanxi `module.go:9` 与 `version/models.go:10` 双否)、
    // `latest.json`(内置更新器清单,实测 v2.2.3 起在场)、dmg/deb/AppImage/app.tar.gz。
    asset: AssetRule::Msi {
        pattern: facts::MSI_PATTERN.into(),
    },
    // ── 布局锚点 ──
    layout: Layout {
        // 版本目录 `piclite_<X.Y.Z>`:hanxi `version/manager.go:28-30`(treeEntryName
        // = "piclite" + dirPrefix 加下划线),原注实测历史布局 `piclite_1.4.1` /
        // `piclite_imported-<兜底 tag>`;导入兜底令牌 `imported-<sha256 前 12 hex>`
        // 百工侧由 `tree::is_imported_token`(tree.rs:370-387)认,与 hanxi
        // `manager.go:47` 的现行形制同档,不另造第二种兜底名。
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = 落位根的 `piclite.exe`(hanxi `manager.go:25`;上游 Cargo 包名同名小写)。
        anchor: facts::EXE_NAME.into(),
        // **无剥壳回退**:MSI 提取链由装配根把 payload 目录**平铺**进中转根
        // (`bootstrap.rs:2523-2526` copy_tree_children,逐字对应 hanxi
        // `manager.go:432` copyTree),中转根上直接就有那枚 exe;管理映像的
        // `PFiles\PicLite` 层级由 `bg_win32::msiexec` 递归定位(同 hanxi
        // `manager.go:416-430` findPayloadDir),不该在布局层再开第二档。
        fallback: None,
        // 必含件 = 单枚 exe,判据与 hanxi 的布局自检逐条同形:
        // `manager.go:435-439`「staging 内 piclite.exe 存在且非空,失败由调用方 discard」
        // (`os.Stat` + `IsDir()` + `Size()==0` 三连),百工侧 `check_required`
        // (tree.rs:495-527)对非目录条目判的就是"存在 + 非目录 + 非零字节"。
        // **为什么只有这一条**(事故 #146 的纪律:每一项只信上游真实包实测,不照实现反推):
        // 上游现行 main 的 `src-tauri/tauri.conf.json` 实测**没有 `bundle.externalBin` 与
        // `bundle.resources` 节点**(Contents API @ main,2026-12-07)⇒ MSI 载荷除主程序
        // 外没有第二件必含物;实测包内文件清单不可取证(任务书禁止下载包文件),所以清单
        // **不超发**,只钉已实证的那一枚。
        required: vec![facts::EXE_NAME.into()],
        // 锚点必须在根:平铺之后落位根本体就是 exe(见 fallback 注),允许剥壳等于给
        // "PFiles 里那一层"再开一扇门,而那一层已经被提取链吃掉了 —— 填 false 没有事实基础。
        anchor_at_root: true,
    },
    // ── 进程规则 ──
    process: ProcessRule {
        exe: facts::EXE_NAME.into(),
        // **恒空,而且这条是本家的红线位**:上游唯一合法的启动语义就是"开主窗口"
        // (hanxi `service.go:465` 原注「PicLite 唯一启动语义即开窗」,`:503` 直接无参
        // `engine.Start`;信使侧 `instance/messenger.go:22` 同为 `exec.Command(exe)` 无参;
        // `instance/instance.go:123-145` 的 `sup.Spec` 只带 Version/Exe/DetachFromJob)。
        // 上游另有一条机器可驱动面:`piclite.exe --mcp` 把应用变成 stdio MCP 服务器,
        // 工具面的 `paths` 是绝对路径数组(一手实证 `docs/MCP.md:7、:16-17`,详见
        // [`facts::UPSTREAM_MCP_FLAG`])⇒ **填进任何参数都等于宣称百工起的是一个批量改图
        // 的服务端**,与"所有图片操作在 PicLite 自有窗口完成"的托管性质正面冲突。
        // 判据钉在 `tests/piclite_spec.rs::args_stay_empty_so_no_machine_drivable_surface`。
        args: vec![],
        // env 零注入:hanxi piclite 全包 `cmd.Env` 零命中(实测;全仓注入实证在
        // piik/recordly/ddnsgo/dbx,不在本家)。上游也没有"关自更新"的环境变量实证
        // (见 [`facts::UPSTREAM_BUILT_IN_UPDATER`]),拿一个猜的键去注入就是假配置。
        env: Vec::new(),
        // **刻意留 None**(与 ccswitch 的 `com.ccswitch.desktop-sic` 相反,这是本家最大的一处
        // 形制差):这条消息窗类名在本家**没有可用的投递场景**,而且 hanxi 明文写着投它是净损害
        // —— `instance/instance.go:42-44` 原文「向单实例消息窗口投 WM_CLOSE 是净损害:
        // DefWindowProc 直接 DestroyWindow,既不触发退出,又拆掉单实例协议载体(后续信使失联)」;
        // `instance/probe_windows.go:73-76` 又说为什么不拿它寻主窗:「单实例插件的事件窗口
        // 恒为 WS_VISIBLE…完全无法反映主窗口显隐」。而百工侧 `process.window_class` 的**唯一
        // 消费点**正是优雅退出的类名投递通道(`bg-process::guard.rs` 的 WindowClose 档),
        // 填进来就是把一条"禁止的动作"接上 —— 本家的停法本就是 Immediate,不需要投递目标。
        window_class: None,
        // 标题寻窗被上游实证证伪:`probe_windows.go:76-77`「标题匹配同样不可取——webview 可通过
        // document.title 联动改窗口标题,PID + 形态判定才是稳定契约」;主窗标题实测是
        // 「PicLite 图轻」(`tauri.conf.json` 的 windows[0].title),但那是可变量,不是身份。
        // ⇒ 主窗在场判据走形态档(`facts::USER_WINDOW_FORM`),声明面不填模糊标题。
        window_title_like: None,
        // 单实例互斥体 = external 分档与就绪的权威信号(hanxi `instance/probe_windows.go:16-20`
        // 名值与派生说明 + `:44-51` 的 `OpenMutex(SYNCHRONIZE)` 原注「刻意只申请 SYNCHRONIZE…
        // 避免 MUTEX_ALL_ACCESS 在特殊 ACL 场景下触发 access denied 误判」)。
        // 本位同时是就绪判据的推导源(`ready_probe: None` 的理由见下)。
        mutex: Some(facts::SINGLE_INSTANCE_MUTEX.into()),
        // 信使 = "第二实例即信使":hanxi `instance/messenger.go:16-27` 拉起同路径第二实例,
        // 由上游 tauri 单实例插件经 WM_COPYDATA 转发并 show+focus 主窗(原注
        // 「外部实例场合同样成立:任一已装 exe 皆可充当信使」,消费点 `service.go:480-495`)。
        // **刻意不声明 `Messenger::CopyData`**:上游没有公开这条协议的 dwData/载荷值,
        // 猜一套就是埋雷(`bg_artifact::spec::Messenger::CopyData` 字段注「只有拿到上游
        // dwData/载荷实证的模块才准声明它(目前没有)」)。
        messenger: Some(Messenger::SecondInstance),
        // 数据**不改道**:配置恒在 `%APPDATA%\com.piclite.desktop`(hanxi `service.go:36-38`
        // 原注「配置恒在 %APPDATA%\com.piclite.desktop」+ `service.go:398` 导入区原注
        // 「配置恒在 %APPDATA%\com.piclite.desktop 不受导入影响;仅迁移 exe」),与 exe 位置无关。
        // 上游没有公开的改道通道(CLI/env 均无实证),拿 DataRelocate 去动它 = 替用户搬数据。
        data_relocate: None,
        // **留 None,不是漏填**:hanxi 侧的 2s 宽限位在 `instance/instance.go:30`,但它的
        // QuitHook 恒返 `errNoGracefulQuit`(`:32-45、:110-112`),内核按"钩子返错即强制终止"
        // 收口,预算实际不会被消耗(原注 `:26-29` 说明保留非零值只为让内核咨询钩子)。
        // 百工侧本家走 `QuitSignal::Immediate` —— 该档**不投不等直接整树终止**
        // (`bg-process::guard::stop` 的 Immediate 分支),宽限位没有消费者,填 2000 等于
        // 凭空许诺一条上游没有的优雅通道(判据 `tests/piclite_spec.rs::no_graceful_channel_means_no_grace_slot`)。
        grace_ms: None,
        // 就绪判据留 None = **现形状装不下,不是没有就绪面**:hanxi 冷启动后
        // `service.go:506` `WaitReady(20s)` 轮的是**命名互斥体在场**
        // (`instance/probe_windows.go:53-64`,100ms 一拍 + 末位复探),而 `ReadyProbe` 只有
        // 进程名/端口两种因子(字段注点名 openidea 的互斥体型"本结构装不下")
        // ⇒ 与 ccswitch/openidea/bcu/rufus 同档:句柄名进 `process.mutex`,时长记在
        // `facts::READY_TIMEOUT_MS`,方言 `lifecycle.timings` 对外投影。
        ready_probe: None,
        // **本家最非常规的一位:`Immediate`(在册第三家,前两家 quicklook/papertodo;
        // 包渠道两家明写不选这一档)**。判据是上游实证三连:`module.go:13-16` 包注「上游关窗语义是"隐藏驻托盘"且
        // ExitRequested 默认拦截,不存在任何外部优雅退出通道(无 -quit CLI、无命令管道),
        // QuitHook 即时返错使 supervisor 内核直落 JobObject 强杀」+ `instance/instance.go:42-45`
        // (WM_CLOSE 投消息窗是净损害)+ `version/models.go` 一侧无退出协议。
        // 百工执行面 `bg-process::Guard::stop` 的 Immediate 档 = 不投不等直接 Job 强杀,
        // 与 hanxi 的收敛路径逐字同形制;`bg_artifact::spec::QuitSignal::Immediate` 字段注
        // 要求"只该用于根本没有窗可投、也没有 stdin 通道"的模块 —— 本家正是:有窗但**投了
        // 只会藏窗或拆掉信使载体**,等价于没有可用通道(该差异如实写在 `quit.params` 方言键)。
        quit_signal: bg_artifact::spec::QuitSignal::Immediate,
        // 无终态回写协程需要收口(settle 位为 piik 的 stdin 信令波预留,本家无 stdin 面)。
        settle_timeout_ms: None,
        // 「随百工退出」开关实证齐备:hanxi `service.go:503` `Detached: !s.store.GetFollowOnExit()`
        // + `service.go:555-568`「联动开启才杀;关闭则完全不影响工具(Job 已解除 kill-on-close)」
        // + `store.go:18` 默认 false = 独立运行(「不随 Hanxi 退出」)。默认脱管是机主可见的
        // 产品事实,填 false 等于抹掉(airsnip/openidea/flclash/rufus/bcu/ccswitch 同族先例)。
        // 如实边界:本位在百工侧今天**不生效**(`Spec::process.detached_ok` 字段注:Job 只有
        // kill-on-close 一个构造器),填 true 表达的是上游产品事实与授权,不是"已实现"。
        detached_ok: true,
        // 空集 = 刻意不做窗口干预:hanxi 两处同文「刻意不设置 HideWindow 等窗口干预:
        // PicLite 是 GUI 子系统程序,既不产生控制台窗口,且需保留其原版行为(零 fork 承诺)」
        // (`instance/instance.go:132-133` 与 `instance/messenger.go:19-21`)。
        spawn_flags: bg_artifact::spec::SpawnFlags::empty(),
    },
    // ── 更新规则 ──
    update: UpdateRule {
        // stable_only:hanxi `version/check_update.go:23-24、:34` 取**首个非 IsPre** 条目比更新,
        // 原注「预发布通道(IsPre)不参与更新判定:beta 追新不该给用户普遍点亮信号」。
        // **实测本家的淘汰量是 0**(83 条里 prerelease=0,`facts::MEASURED_PRERELEASES`):
        // 与 ccswitch 那条"有 4 条真实淘汰对象"不同档 —— 这一位在这里表达的是**上游契约**
        // (hanxi 显式跳过 IsPre),不是"今天有噪音要挡"。不许据此把它当默认值随手填:
        // 上游哪天发预发布,这一位就是唯一防线。
        radar: RadarPolicy::StableOnly,
        // 版本串无后缀噪声:tag 实测全为 `vX.Y.Z`(83/83),资产名的版本段与 tag 剥 v 后
        // 逐字相等(`PicLite_2.2.7_x64_en-US.msi` ↔ tag `v2.2.7`,实测三档版本核对)
        // ⇒ strip_suffixes 留空。
        strip_suffixes: vec![],
    },
    // ── 怪癖位 ──
    // EXTERNAL_INSTANCES:hanxi 明确分档且**只唤不杀** —— `service.go:100-124` 起 5s 轮询
    // `RefreshExternal`、`service.go:470-490` OpenWindow 的 external 分支(回执「已唤起外部
    // 运行中的 PicLite 窗口」)、`service.go:530-534` Quit 对 external「不越权强杀(互斥体探测
    // 拿不到 PID)：仅返回人性化指引」+ 指引话术「请在 PicLite 托盘图标菜单中退出」(`:532`)、
    // `instance/instance.go:23` `StateExternal` 定义原注「外部用户自启的 PicLite 主实例
    // (非本引擎托管)」。
    // **不置 SINGLE_INSTANCE_GLOBAL**:互斥体名 `com.piclite.desktop-sim` 是裸名
    // (`{identifier}-sim`,插件 `format!("{id}-sim")` + `CreateMutexW(NULL,…)`,无 `Global\`
    // 前缀)⇒ 命名解析落在**当前会话**,跨会话副本探不到(hanxi 字面量 `probe_windows.go:19`
    // 就是裸名;与 bcu 的 `Global\BCU-singleinstance`、rufus 的 `Global/Rufus` 不同族)。
    // **不置 ELEVATE**:hanxi piclite 全包 `elevat|管理员|runas|740` 只命中"perMachine 安装器
    // 需提权,已否决"两处(`module.go:9`、`version/models.go:10`),运行面零提权路径;
    // 上游安装目录里的 exe 从普通目录启动,没有任何 requireAdministrator 实证。
    // 不置 DATA_RELOCATE(数据恒在用户目录,见 data_relocate 注)、不置 HIDDEN_DEFAULT
    // (catalog.go:370 在册且 navigation.ts:229 归 media 组,默认可见)、不置 NO_KILL_ON_EXIT
    // (本家恰恰相反:JobObject `KILL_ON_JOB_CLOSE` 是**唯一**退出手段,hanxi `module.go:13-16`)。
    quirks: Quirks::EXTERNAL_INSTANCES,
    // ── 动作面:逐条对 hanxi 后端方法,不按"看着像"补钮 ──
    // **零个图片操作动词**是本家动作表的第一判据(见文件头注的纪律),剩下的每一条
    // 都指得到 hanxi 的 RPC 导出方法,一条不多。
    actions: vec![
        // 打开窗口 = hanxi 一等动词(`service.go:466-522` OpenWindow;托盘 `module.go:91-98`
        // 「启动 PicLite」复用同一入口;Nav 页主按钮同名)。
        // **proof_class = WindowAppears**:hanxi 冷启动分支要等就绪判据落地才回执
        // (`service.go:505-514`,超时即报错并指向 WebView2),running/external 两档的对象
        // 也是窗(插件回调 show+focus)⇒ 有可回读的外部事实,不降到 Unprovable。
        // **served = Unwired(装配根现状,不是产品裁决)**:真正能唤的那条通道是
        // `Messenger::SecondInstance`,而它在引擎/装配根**零消费点**(2026-12-07 实测
        // `grep -rn "SecondInstance" crates/bg-app/src crates/bg-process/src crates/bg-win32/src`
        // → 只命中 `bg-win32/src/pipes.rs:12` 的一句注释,无任何 handler/分支)
        // ⇒ 现在接线就是"点了拿一句 unknown dialect method"的假入口(档案 #32)。
        // 与 §6.7 待办第 3 条同源(termora/ccswitch/mangodisk/quicklook 的唤窗钮同因同档)。
        ToolAction {
            id: "open_window".into(),
            label: "打开窗口".into(),
            proof_class: ProofClass::WindowAppears,
            served: ActionSupport::Unwired,
            title_for: vec![
                // starting 档:hanxi `service.go:478-479` 原注「前序 Start 仍在临界区:
                // 不做二次拉起(会产生两个进程竞速单实例锁)」+ 回执「PicLite 正在启动中，请稍候」。
                (
                    "starting".into(),
                    "启动中…（此刻再拉一个实例会与上游抢单实例锁）".into(),
                ),
                (
                    "running".into(),
                    // 实现是"拉起第二实例后回一句已唤起"(`service.go:492-496`),插件回调
                    // show+focus 才让窗真到场 ⇒ 百工侧今天没有这条通道,话术不许承诺"已置前"。
                    "唤起窗口（再拉一个同路径实例让上游单实例回调把主窗带回前台）".into(),
                ),
                (
                    "external".into(),
                    // service.go:481-490 回执 + :530-532 的"不越权强杀"指引合并:外部实例的
                    // 窗与生命周期都归用户,百工只发信号、不接管,也不代它退出。
                    "唤起你自己启动的 PicLite 窗口（百工不接管外部实例;如需彻底退出请在它的托盘菜单里操作）".into(),
                ),
                (
                    "stopped".into(),
                    // 冷启动档要说两件事:窗是否到场要回读;失败指向真前置(WebView2),
                    // 话术逐字取 hanxi `service.go:511`「等待 PicLite 就绪超时（20 秒），
                    // 请确认已安装 WebView2 Runtime」与 `module.go:6-8` 的"不内嵌"理由。
                    "启动 PicLite 并打开窗口（Tauri 程序,缺 WebView2 Runtime 会起不来;图片处理在它自己的界面里做,百工不代跑）".into(),
                ),
            ],
            ..Default::default()
        },
        // ── 结束外部实例(D23 声明位;三条资格判据逐条核对,判据表在 tests/terminate_action.rs)──
        // 1. `Quirks::EXTERNAL_INSTANCES` 已置位 ⇒ 泵真会报 external(5s 轮询 + GetStatus 复探),
        //    出钮条件成立(`pump::apply_overview` 的 external ∧ pid 在场);
        // 2. `process.exe = "piclite.exe"` ⇒ 圈外候选 pid 有坐标
        //    (`bg-process::guard::external_pids` 按 exe 名枚举);
        // 3. 有窗可投(`has_main_window=true`)⇒ "先请它自行退出、宽限耗尽才强杀"是引擎真会
        //    走的两步 —— 但**本家必须把这一步的实际结果说清**:上游拦关窗改成藏进托盘,
        //    所以"自行退出"多半落空,收口仍是强杀(hanxi `instance/instance.go:32-45` 实证)。
        // **served = Wired**:动词路由不看模块(`bootstrap::hosted_action` 的 terminate_flow
        // 分支),引擎面完整(单目标、身份回显确认框、永久拒杀名单、审计、survivors 如实分述),
        // 与 openidea/rufus/ccswitch 同判据同档。
        // 注意这条与 open_window 的差别不是笔误:强杀走的是**按 pid 的进程终止**,
        // 不依赖"能不能把窗唤回来",所以一个能服务、一个不能。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            // 成败靠回执 + 再探:TerminateReport{stage,ended,forced,survivors} 可回读,
            // `Ok` 不等于成功(AlreadyGone = 它本来就已退)⇒ SyncReceipt,不填 Unprovable。
            proof_class: ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    // 骨架取 ccswitch/rufus 同词(两份话术闸的必含件都在),本家三处实情:
                    // ① 优雅通道上游压根没有(`errNoGracefulQuit`),先礼后兵的第二步才是真收口;
                    // ② 强杀会中断它手里正在跑的那一轮图片处理(hanxi `instance.go:109` 实证
                    //    "进行中的批量压缩中断…可接受"—— 那是**后果披露**,不是百工代跑);
                    // ③ 外部副本的窗与数据都归用户,百工只结束进程,不碰它的任何文件。
                    "结束你自己启动的 PicLite 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID),默认先请它自行退出、宽限耗尽才强杀——它把关窗拦成藏进托盘(上游 prevent_close 实证),所以前一步多半只是空等宽限,收口仍是强杀;强杀会中断它手里正在处理的那一轮图片(与上游自己崩溃等价,设置不丢)。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准,百工不碰它的任何图片文件。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 PicLite 实例,请用「退出」;这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 PicLite 实例正在启动;这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 PicLite 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装,没探测到 PicLite 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "PicLite 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // 导入本机副本:hanxi 一等动词(`service.go:400-422` ImportLocal,原注「导入本地已
        // 安装的 PicLite（官方安装版目录即可：Program Files\PicLite）…仅迁移 exe」+
        // `version/manager.go:534-546` 白名单迁移(拷 exe + 写 meta.json,源目录只读);运行中拒导入 `service.go:406-409`)。
        // **served = Wired**:引擎件 `bg_app::importctl` 已落地并有装配根 handler
        // (`bootstrap::hosted_action` 的 `"import_local"` 分支)。
        // **scope = Module**:版本是导入的**产出**不是宾语(宾语是源目录),挂 Version 时
        // "本机装了、百工什么都没装"这一档根本没有行可点 —— airsnip/flclash/rufus/ccswitch
        // 同批改口,`Spec::import_local` 的口径也要求 served=Wired ⇒ scope=Module、
        // 兜底版本名只用 `imported-<sha256 前 12 hex>`(hanxi `manager.go:47` 现行形制,
        // 百工侧 `tree::is_imported_token` 已认)。
        ToolAction {
            id: "import_local".into(),
            label: "导入本地副本".into(),
            // SyncReceipt:复制 + 落账由百工同步做完,版本目录出现新条目即可回读;
            // 拿不到真 PE 版本时落 `imported-<sha256 前 12>`(hanxi `manager.go:514-526`
            // 同款派生链),所以不许写"无法确认送达"。
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    // 收纳对象与 hanxi 同口径:官方安装版目录即可(它的 exe 就是同一枚载荷);
                    // 不改它的任何数据(`service.go:398`「配置恒在 %APPDATA%\com.piclite.desktop
                    // 不受导入影响;仅迁移 exe」)——"只搬 exe"这句必须上屏,
                    // 免得用户以为百工会把它的目录整搬或接管它的设置。
                    "收纳本机已有的 PicLite 安装目录(认准里面那枚 piclite.exe);只把主程序收进托管版本表,原目录一个字节不动".into(),
                ),
                (
                    "stopped".into(),
                    "收纳本机已有的 PicLite 目录;它自己的设置恒在 %APPDATA%\\com.piclite.desktop,跨版本共享,不随这次收纳搬运".into(),
                ),
                (
                    // 运行中拒导入是硬前置:hanxi `service.go:406-409` 原文
                    // 「PicLite 正在运行，请先退出再导入」,理由「Windows 下运行中的
                    // exe 文件被独占,拷贝必然失败」(与 airsnip/flclash/ccswitch 一族同文)。
                    "running".into(),
                    "PicLite 正在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝必然失败)".into(),
                ),
                (
                    // 外部实例同样出局:hanxi `service.go:406` 判的是
                    // `StateRunning || StateExternal` 两态,不是只有托管副本。
                    "external".into(),
                    "检测到外部 PicLite 实例在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝会当场失败)".into(),
                ),
            ],
        },
        // 「打开位置」:hanxi `service.go:425-433` OpenDir → `windows.RevealDir`
        // (原注「刻意不走 explorer.exe <file> 的"执行"语义」)。引擎 handler 在
        // (`bootstrap.rs:605-612`),默认 Wired;摆位由 `host_view::BAND_SLOTS` 单源决定。
        ToolAction {
            id: "open_dir".into(),
            label: "打开位置".into(),
            // Unprovable:explorer 拉起不回话(airsnip/rufus/ccswitch 同钮同档)。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 「数据目录」= `%APPDATA%\com.piclite.desktop`:hanxi 有一等 RPC
        // (`service.go:434-451` OpenConfigDir,原注「纯托管下用户想看"数据在哪"的直达入口。
        // 只读导航,不改写」)⇒ 该有这颗钮;装配根的 `expand_config_dir` 认 `%APPDATA%` 记号
        // (2026-12-06 已补 `%USERPROFILE%`/`%LOCALAPPDATA%`),本家用的是第一档 ⇒ **Wired**。
        ToolAction {
            id: "open_config_dir".into(),
            label: "打开数据目录".into(),
            proof_class: ProofClass::Unprovable,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    // hanxi `service.go:446-449` 的如实前置:目录还没建(程序还没运行过)时
                    // 直接报"尚未创建",不拿一条不存在的路径去撞 explorer。
                    "打开 %APPDATA%\\com.piclite.desktop(它自己的设置所在;只读导航,百工不改写。程序从没运行过时这里还不存在)".into(),
                ),
                (
                    "stopped".into(),
                    "打开 %APPDATA%\\com.piclite.desktop(跨版本共享:托管副本与你自己启动的副本读同一份设置)".into(),
                ),
            ],
            ..Default::default()
        },
        // 上游仓库页:hanxi `service.go:648-669`(RepositoryURL/OpenRepository)+
        // `version/remote.go:35` RepoURL();引擎 handler 在(`bootstrap.rs:666-682`),默认 Wired。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            // Unprovable:默认浏览器拉起同样不回话(airsnip/rufus 同律)。
            proof_class: ProofClass::Unprovable,
            ..Default::default()
        },
        // 桌面快捷方式:hanxi 有该 RPC(`service.go:634-646` CreateDesktopShortcut,
        // 目标 = 当前使用版本的 exe,名字字面量 `"PicLite"` 见 `:644`;`store.go` 无关注入),
        // ⇒ 声明它不是假入口。引擎面 handler 在(`bootstrap.rs:625-665`),本家不置 ELEVATE
        // 所以那句 UAC 附注自动不说。
        // proof_class = SyncReceipt:.lnk 由百工自己写盘、可回读(已登记在
        // `bootstrap::MUTATING_ACTIONS`,判据 `storage_backend::mutating_actions_cover_every_sync_receipt_action`)。
        // **如实披露同名替换**:hanxi `service.go:633` 原注「在桌面为当前使用版本创建快捷方式
        // （同名覆盖）」⇒ 这句在动作文本里写作"同名的会被替换"(闸内禁词表扫的是动作文本,
        // 词表见 facts::FORBIDDEN_IMAGE_WORDS,本条动作不许出现"覆盖"二字)。
        ToolAction {
            id: "create_shortcut".into(),
            label: "创建桌面快捷方式".into(),
            proof_class: ProofClass::SyncReceipt,
            title_for: vec![
                (
                    "absent".into(),
                    // 目标恒是"当前使用版本"的那枚 exe(hanxi `service.go:639-644`:
                    // `resolveActiveVersion()` → `CreateDesktopShortcut("PicLite", exe, dir)`);
                    // 桌面上同名的快捷方式会被替换(上游原注「同名覆盖」,动作文本按禁词表
                    // 写作"替换"——见本文件头注的闸)。
                    "为当前使用版本在桌面建一枚「PicLite」快捷方式(上游同名 RPC 的等价入口;它指向百工托管目录里的那枚 piclite.exe,桌面上同名的会被替换)".into(),
                ),
            ],
            ..Default::default()
        },
        // **不提供任何图片操作动词**(零个压缩/格式转换/封面生成/上传/文件夹监测/MCP 服务面):
        // 见本文件头注的第一纪律。这不是"待接线的欠账",而是**红线** —— 标了 Unwired 也算
        // 宣称接上就能代跑(quicklook 同判据:`quicklook/spec.rs:371`「连标 Unwired 都不行」)。
        // **不提供 set_active / uninstall 的声明**:类型化入口已覆盖
        // (`pump::typed_hosted_call` 的 install/uninstall/refresh/activate 折叠),
        // 在册各家无一例外,不再叠第二份名单。
    ],
    // 有主窗口且它是唯一交互面:hanxi `module.go:6-7` 包注「所有图片操作在 PicLite 自有窗口
    // 完成」+ `service.go:42-43`「压缩工作台本身不内嵌」;上游一手实证
    // `src-tauri/tauri.conf.json` 的 `app.windows[0]` 有名为 main 的窗(标题「PicLite 图轻」,
    // `visible` 未显式设 = 默认可见)。本位 true 的另一重作用:它是 terminate 话术
    // "有窗可投"三判据之一(`terminate_action.rs:115` 的资格式与 `ui_navigation.rs:1498-1501`
    // 的有窗/无窗真伪闸)。
    has_main_window: true,
    // 无 stdout 面:hanxi 全仓 StdoutPipe 只有 frpc/piik 两家(`Spec::has_stdout_log` 字段注),
    // piclite/instance 零命中(实测 grep);GUI 子系统程序,日志区渲染即空壳。
    // 注:上游的 `--mcp` 走标准流(`docs/MCP.md:13`),那是**另一条服务面**,不是本家的日志面,
    // 百工既不注入该参数,也就没有 stdout 可展示。
    has_stdout_log: false,
    // 数据目录 = `%APPDATA%\com.piclite.desktop`(hanxi `service.go:36-38` 的 userDirName 原注
    // 「identifier=com.piclite.desktop → %APPDATA% 下数据目录」+ `version/models.go:36-38`
    // 「配置恒在 %APPDATA%\com.piclite.desktop,与 exe 位置无关」)。记号在装配根展得开
    // (`host_view::expand_config_dir` 认 `%APPDATA%`)⇒ 配套的 `open_config_dir` 标 Wired。
    config_dir: format!("%APPDATA%\\{}", facts::DATA_DIR_NAME),
    // `version/remote.go:35` RepoURL() = https://github.com/amiaoapp/PicLite(2026-12-07 实测 200)。
    repo_url: facts::REPO_URL.into(),
    // 快捷方式名:hanxi 调用点字面量 `CreateDesktopShortcut("PicLite", exe, dir)`
    // (`service.go:644`),与 catalog 的英文半边同值但语义不同(这是落在桌面的文件名)。
    shortcut_name: "PicLite".into(),
    // ── 落位/卸载通道 ──
    // **本家是在册第一家用 MSI 管理提取通道的模块**(声明位在 bg-artifact 里早就开好,
    // 消费点在装配根 `install_by_channel` → `install_msi`,离线闸 `bg-app/tests/install_channels.rs`)。
    // 逐条出处:
    // · flow = AdminExtract:hanxi `version/manager.go:461-483` `buildMSIExtractCmd`
    //   (argv 恒为定形五元组 `[msiexec.exe, /a, <msi>, /qn, TARGETDIR=<stage>]` + 注入防护)
    //   与 `:390-443` `extractMSI`(递归定位 payload + 平铺收割);决策原文
    //   `module.go:8-11`「上游 46 个版本均无便携 zip…仅 NSIS perMachine setup.exe
    //   （需提权、写卸载注册表,否决）与 WiX MSI。msiexec /a 管理提取免管理员、免注册表副作用
    //   拆出单 exe,已真机验证」(实测 2026-12-07 已发到 83 条,见 facts::MEASURED_RELEASES)。
    // · proof = DirAnchor:产物就是落在托管版本目录里的那枚 exe(`manager.go:25`、
    //   `manager.go:320-327` Remove 删目录),**从不读注册表** ⇒ 与 `InstalledProof::ProductCode`
    //   无关(那一档的字段注点名「hanxi 未实现 —— piclite 刻意避开这条路线」)。
    //   装配根在落位前复核这一位,填错直接拒装(`bootstrap.rs:2438-2447` require_dir_anchor)。
    // · requires_elevation = **false**(说的是**装这一步**):`/a` 管理提取免管理员、
    //   不写卸载注册表(hanxi `module.go:9`);与"应用本身要不要管理员"
    //   ([`Quirks::ELEVATE`],本家不置)是两条轴(字段注原话)。这条位一旦填 true,
    //   装配根在**任何落盘动作之前**整条拒装(`bootstrap.rs:2428-2436`「百工不代跑提权安装」),
    //   与在册各家"全 false"的现状同档。
    // · hosts_process = true:提取出的单 exe 由 JobObject 管住(`module.go:1` 包注
    //   「版本管理 + JobObject 托管启停 + 窗口唤起」+ `module.go:13-16` 的强杀路径)。
    // · residue = DirOnly:删版本目录即净,工具自有数据一律不动 —— 本家的"不动"是硬事实:
    //   配置恒在 `%APPDATA%\com.piclite.desktop`(跨版本共享、与 exe 位置无关),
    //   而管理提取**从不写卸载注册表**(`module.go:9` 的否决理由),所以不会留下陈旧卸载条目。
    install_channel: InstallChannel::Msi(Msi {
        flow: MsiFlow::AdminExtract,
        // ProductCode 烧在 MSI 内、逐版可变,且本通道**不需要**它(已装真相是目录锚点)。
        // 宁缺不编:`Msi::product_code` 字段注「hanxi 未实现该路线,故本轮没有实证值可填」。
        product_code: None,
        proof: InstalledProof::DirAnchor,
        requires_elevation: false,
        hosts_process: true,
        residue: Residue::DirOnly,
    }),
    // 空闲自动退出 180s:hanxi `service.go:33` `idleQuitAfter = 3 * time.Minute`,巡检节拍
    // `:34`(30s 一拍)消费于 `:140-161`,判据 `:164-176`,退出后的用户可见话术 `:161`
    // 「PicLite 已空闲 %d 分钟,自动退出以释放内存」。与 ccswitch 同档(家族阈值档两家),
    // 取值的存在理由见 `Spec::idle_policy` 字段注 —— 这条是上游/宿主的产品事实,不是欠账。
    idle_policy: IdlePolicy::After(facts::IDLE_QUIT_AFTER_SECS),
    // **可见窗口在场即豁免**:hanxi `service.go:153` 把 `engine.IsUserWindowOpen()`
    // 当判据输入(其原注「有可见窗口 = 用户可能正在用」在 `:147-153`),而"关窗驻托盘"**不**豁免
    // (`:146` 原注「上游"关窗驻托盘"（窗口全部隐藏）不豁免——无人操作 3 分钟即退是明确需求」)。
    // 本家的"窗口在场"判据是**形态档**而非标题档(hanxi `instance/probe_windows.go:86-108`:
    // 自有 PID ∧ IsWindowVisible ∧ 非 WS_EX_TOOLWINDOW ∧ ≥80×80,含悬浮结果窗/拖放区)。
    // 填 false 就等于把"人正在用也照退"写进声明面 —— 而这是一台**看图压图**的机器,
    // 主窗开着的时间就是它在用的时间。
    idle_requires_window_closed: true,
    // **不设功能下限闸**,三条实测理由:① 83 条 release 全部带 x64 MSI 与官方摘要,
    // 没有"早期没摘要"的洞要挡(与 rufus 相反,与 ccswitch 同档);② tag 全为纯 `vX.Y.Z`,
    // 形状噪音为零;③ hanxi 侧也没有 minHostedVersion(它的筛选全靠 tag 形状闸 `remote.go:47`
    // + 资产闸 `:177` + 摘要闸 `:190-195`,三道在实测数据上淘汰 0 条)⇒ 百工没有依据自创下限。
    // 不设两枚列表闸字段的同一套实测依据见 spec 顶部「默认档」注。
    min_version: None,
    // 进雷达:hanxi 实现了 `extapi.UpdateChecker`(`module.go:100-104` 直调
    // `version.Manager.CheckUpdate`,`check_update.go:1-8` 的"廉价承诺"契约)。
    radar_opt_out: false,
    // **与上游共享数据目录 = true**:配置恒在 `%APPDATA%\com.piclite.desktop`(上游约定,
    // 跨版本共享、与 exe 位置无关),hanxi 两处原注同口径(`service.go:36-38` userDirName 注、
    // `service.go:398` 导入区「不受导入影响;仅迁移 exe」)。⇒ 百工托管实例与机主自己
    // 启动的副本读**同一份**设置:托管侧启停/换版本会通过那份共享态作用于外面那个副本。
    // 谎报 false = 让用户以为百工只动自己那份(`Spec::data_dir_shared_with_upstream` 字段注)。
    data_dir_shared_with_upstream: true,
    // 卸载确认框附注:取 hanxi `service.go:398`(导入区原注「配置恒在 %APPDATA%\…
    // 不受导入影响;仅迁移 exe」)与 `version/manager.go:320-327`(Remove 只删版本目录)
    // 的口径,与 `residue = DirOnly` 配套:删的是版本隔离目录,设置一概不动。
    uninstall_advisory:
        "该版本隔离目录将被删除,不可恢复;PicLite 自己的设置恒在 %APPDATA%\\com.piclite.desktop,跨版本共享,卸载与导入都不会搬运或改写它".into(),
    // **退出告示(必须先说的那句)**:本家的退出**没有优雅通道** —— 上游把关窗拦成藏进托盘、
    // ExitRequested 默认拦截、无 `-quit` CLI、无命令管道(hanxi `module.go:13-16` 与
    // `instance/instance.go:32-45`),百工侧就是 JobObject 整树终止。用户必须先知道两件事:
    // ① 点了退出不会看到"它自己道别",是直接收走;② 若它手里有一轮图片处理在跑,那一轮会中断
    // (hanxi `instance/instance.go:109` 原文「进程级终止不丢设置（进行中的批量压缩中断,
    // 与上游自身崩溃等价,可接受）」)。"设置不丢"这一句也是同一行实证:配置由上游前端即时写盘
    // (`module.go:20-21`「配置前端即时写盘,不丢设置」)。
    // **不许**把它写成百工代跑了一次批处理(禁词表 FORBIDDEN_COMPRESSION_CLAIMS 扫本串)。
    quit_advisory:
        "百工托管的 PicLite 没有优雅退出通道(上游把关窗拦成藏进托盘,既无退出参数也无命令管道),退出=按 JobObject 整树直接收走;若它手里正有一轮图片在处理,那一轮会被当场中断(与它自己崩溃等价),设置不丢——上游是即时写盘的".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "piclite",
    name_cn: "PicLite 图轻", // hanxi catalog.go:368-369 的英文半边 + 上游产品名对儿「PicLite 图轻」
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名:模块 id / 上游仓库名 / 中文产品名 / 用途词(ccswitch「供应商」同族口径;
    // 首词恒为 id 本身)。
    aliases: &["piclite", "图轻", "压图", "图片压缩", "gif"],
    hidden: false,
    // 组归属三证同词:hanxi catalog.go:370 `Category: "media"` +
    // frontend/src/constants/navigation.ts:229 `piclite: 'media'` +
    // piclite/module.go:45 Nav `Group: extapi.GroupMedia`(extapi/module.go:41 = "media")。
    // 本家是百工 media 组的**首家**(此前该组空):GROUP_META 的题与描述早已备好
    // (registry.rs:146-151「媒体影音」「录屏 · 压图 · 下载」),`host_view.rs` 的分组断言
    // 需主会话补一条 `by("media") == ["piclite"]`。
    category: "media",
    // D32/D41' 裁剪口径(registry.rs:26-49 的唯一成文处):catalog.go:369 的长 Description
    // 「本地优先图片/GIF 压缩工具 PicLite 图轻：MSI 托管安装、JobObject 启停与窗口唤起」
    // 取到首个「：」为止,尾部无括号附注 ⇒ 成品(「：」后是子功能列举,按口径丢弃;
    // 斜杠是原句里的并列,不是分隔符,保留)。含空格、不复读名称 ⇒ 过 registry 的形态闸。
    description: "本地优先图片/GIF 压缩工具 PicLite 图轻",
};
