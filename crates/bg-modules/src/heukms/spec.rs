//! heukms(HEU KMS Activator)的 Spec 声明面 —— 全部差异进数据,
//! 每个非常规取值就地配"为什么 + 出处"。数值与词表单源在 [`facts`],本文件只引用。
//!
//! # 实证基线(2026-12-07 现场取证)
//! - 一手代码:`../hanxi/internal/modules/heukms/` 全目录逐文件 + `catalog.go:211-220`;
//! - 上游真身:GitHub Releases API 实测(55 条 release、iso+rar 双发资产名、
//!   63.0.0~65.0.1 共 10 条可安装行,逐值冻结在 `facts::MEASURED_*` /
//!   `facts::INSTALLABLE_TAGS`;零下载包文件);
//! - 许可证复核:仓库对象 `license:null`、`/license` 端点 404、master 根只有两 PDF +
//!   19 字节 README(`facts::LICENSE_EVIDENCE` 逐条)⇒ **无 LICENSE 是取证,不是印象**;
//!   能否收纳/分发归机主裁(D56/MODULES.md:978),本 spec 只落证据与占位。
//!
//! # 本家在引擎里的真实形状:"列得出、下得动、装不成"
//! 与果核看图(协议形状就不通)不同,本家的 GitHub 源在 fetch 层是**完整接线**的:
//! 列表、下载、官方摘要核验都能走;唯一断点是解包——`AssetRule::PortableRar5` 的
//! 执行面 `tree.rs:254-255` 今天返回 `Err("rar5 链待波3")`,`unpack.rs:280-284` 是桩,
//! 而依赖进不进归 **D65 待裁**。所以:
//! - 资产形制**如实声明** PortableRar5(`spec.rs:121` 的在册档,注释本就点名 heukms),
//!   **不拿 PortableZip 冒充**——冒充的代价是引擎真去按 zip 解 rar,
//!   得到一句指错地方的失败话术(档案 #2「拒因指错地方 = 谎报」);
//! - `require_official_digest` 置 **true**:hanxi 入列闸 ④ 的逐字对应
//!   (`remote.go:194-196` 无摘要不入列 + `manager.go:221-223` 拒无校验安装),
//!   也是 D65 记账里点名的"现成闸可用了"——2026-12-07 实测开闸后列表 =
//!   hanxi 可安装表 = 同一组 10 行(判据复算钉住),今天零代价;
//! - `tag_glob` 留 **None**:上游 tag 是纯三段数字,`*` glob 说不出段数/数字段,
//!   填 `*.*.*` 反而把 `24.4.1RP` 一类放进来(实测那批行同时无摘要,由摘要闸出局,
//!   两账重合)——表达不了的账进 [`facts::ENGINE_GAPS`] 末条,不造假闸。
//!
//! # 三条红线在本文件的化身
//! 1. **不代跑激活**:动作表里零个激活动词(`facts::FORBIDDEN_ACTIVATION_ACTION_IDS`),
//!    全部话术只说"收纳/启停/唤窗/版本",激活动作在 HEU 自己的窗口里
//!    (hanxi `module.go:4-5` 纯托管裁决)——三层扫描判据在 tests;
//! 2. **缺口不许静默**:远程安装今天走不通(解包缺件),`open_window` 的冷启动档也走不通
//!    (提权通道未接线,bcu 同口径先例)——都落在 `served` 位与 [`facts::ENGINE_GAPS`],
//!    不由话术糊过去;
//! 3. **许可证不抹白**:`license.note` 与注释只陈述取证事实与待裁状态,词表扫描
//!    禁一切"开源/可自由分发"式说法(`facts::FORBIDDEN_LICENSE_WHITWASH_CLAIMS`)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, InstallChannel, Layout, ProcessRule, ProofClass, Quirks,
    QuitSignal, RadarPolicy, Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
        // 2026-12-07 列表层两道闸(DECISIONS §6.7 第 8/9 条)。取值依据见本文件头注:
        // 形状闸 glob 表达不了("说不出段数"),摘要闸逐字对应 hanxi 入列闸 ④。
        tag_glob: None,
        require_official_digest: true,
        id: facts::ID,
        // 展示名两处同值:catalog.go:212 `Name: "HEU KMS Activator"`、module.go:54。
        name_cn: facts::NAME_CN,
        // ── 来源:GitHub Releases 单仓(hanxi version/remote.go:23-25)──
        // 这是引擎**已接线**的现实通路:列表/下载/摘要核验今天都能走,与果核的
        // Source::Channels/Site 两档缺口形态无关;逐版发布页链接也因此出得来
        // (host_view.rs:72-76 要求源是 Github——本家满足,hanxi OpenReleasePage
        // 的落点在百工由这一位覆盖,缺口账末附注)。
        source: Source::Github {
            owner: facts::REPO_OWNER.into(),
            name: facts::REPO_NAME.into(),
        },
        // ── 资产形制:恒 .rar(实测 `HEU_KMS_Activator_v<tag>.rar` 全行同制)──
        // 判据取后缀(hanxi remote.go:119-131 findHostedAsset 同款),版本段由引擎
        // pick 硬门兜第二道(spec.rs:215-240;实测资产名全带 v<tag> 段 ⇒ 恒过)。
        // iso 与 zip 家族一律不声明:iso 真实内容在 UDF 侧两方都读不到
        // (`facts::ISO_NEVER_PARSED`),zip 时代(≤40.0.0)hanxi 明说不收
        // (remote.go:120-124「只会造出"能装但没用"的假选项」)。
        // **解包执行面今天是 Err(tree.rs:254-255,见 ENGINE_GAPS 第 1 条)**:
        // 这一档声明的是"上游交付物长什么样",不是"装了就能成"。
        asset: AssetRule::PortableRar5 {
            pattern: facts::RAR_PATTERN.into(),
        },
        layout: Layout {
            // 不带尾下划线(guoheview/termora 同判据;读写兼容与两账目录名差异的
            // 逐条说明在 facts::TREE_PREFIX_NO_UNDERSCORE 注)。
            tree_prefix: facts::TREE_PREFIX_NO_UNDERSCORE.into(),
            // 锚点 = 形制推出的**当前**包内名 `HEU_KMS_Activator_v65.0.1.exe`
            // (形制一手:hanxi manager.go:25-27 实测 64.0.0 + S3.md:25 对真实包)。
            // 65.0.1 包内逐字**未取证**(没下载包文件)——这一位只能钉"当前一版",
            // 版本漂移即全断,漂移档(Glob{prefix,suffix})引擎没有(S3.md:30-32 自陈,
            // ENGINE_GAPS 第 2 条)。不填 `HEU_KMS_Activator.exe` 定名:真实包里
            // 不存在那个名字(S3.md:30 原话),填了就是把上游没有的形状写进声明面。
            anchor: facts::exe_name_for_version(facts::MEASURED_LATEST),
            fallback: None,
            // required 留空:hanxi 的布局判据是"目录内唯一/前缀筛出的那枚 exe"
            // (findHostedExe manager.go:481-507),包内其余 4 条(S3.md:22 实测 5 条目,
            // 3 条中文名)**不是**拒装面;事故 #146 纪律——只信上游真实包中央目录实测,
            // 其余条目的逐版内容未取证,列进来会把合法包误拒。
            required: Vec::new(),
            // **false**:远程解包形态恒平铺(S3.md:30「根目录平铺,无目录包装」),
            // true 与否对它无差;差在**导入链**——hanxi 收"含 exe 的单层包装目录"
            // (resolveImportExe manager.go:515-538),true 会替它拒掉一种上游实况形态。
            anchor_at_root: false,
        },
        process: ProcessRule {
            // 与 anchor 同值(MODULES §6.1 定名纪律):启动寻径 = 落位目录 + 本位全等
            // (bootstrap.rs:1981),漂移即断,见 ENGINE_GAPS 第 2 条;
            // hanxi 的探测判据是**前缀**(probe_windows.go:37-45),百工是**全等**
            // (ready.rs:15 自陈)——差异登记在缺口账第 6 条。
            exe: facts::exe_name_for_version(facts::MEASURED_LATEST),
            // 无参拉起是唯一启动语义(hanxi instance/instance.go:124-131「HEU 无 CLI
            // 启动形态,唯一启动语义即无参拉起 → 主窗口显示」)。
            args: Vec::new(),
            // 零注入:hanxi heukms 全包 `cmd.Env`/`Setenv` 零命中(实测 grep),
            // 且「不写上游配置」(prober.go:24-25)。
            env: Vec::new(),
            // 类名/标题都不填:唤窗判据是 EnumWindows 按 PID 归属直操作
            // (instance.go:163-178、close_windows.go:42-48),上游窗口类名/标题
            // 从未取证——填任何字符串都是赌。
            window_class: None,
            window_title_like: None,
            // 无互斥体可依赖(hanxi prober.go:9-11:闭源 + UPX 压段,互斥体名静态
            // 取证不可得)⇒ 填任何名字都是伪造契约。
            mutex: None,
            // 无信使:`service.go:39-40` 与 `instance.go:167-171` 双处明令
            // 「不走二次拉起信使……请勿在后续维护中"好心"改成信使」。
            messenger: None,
            // 数据不改道:HEU 的选项全在它自己界面里,hanxi 不播种不改写
            // (prober.go:24-25)⇒ DataRelocate 无物可表,quirks 不置 DATA_RELOCATE。
            data_relocate: None,
            // None = 与 hanxi closeGracePeriod 2s 等值(引擎默认档,家族基准清单里
            // heukms:29 在册,bg-artifact/src/spec.rs:418-426)。
            grace_ms: None,
            // **None = 现形状装不下,不是没有就绪面**:hanxi 就绪 = 进程名**前缀**
            // 在场(service.go:27 原注 + probe_windows.go:48-56),ReadyProbe 只有
            // 全等名/端口两因子(spec.rs:598-609)⇒ 见 facts::READY_FACTOR。
            ready_probe: None,
            // Quit 的优雅通道 = grace 窗内按自有 PID 投 WM_CLOSE
            // (close_windows.go:26-40),JobObject 强杀兜底(prober.go:27-31)。
            // 如实边界:「关窗是否即退进程」静态取证不可得(闭源 + UPX,
            // close_windows.go:28-31)⇒ 本位说的是"投得到消息",不是"必然优雅收口"。
            quit_signal: QuitSignal::WindowClose,
            settle_timeout_ms: None,
            // 默认脱管是产品事实(hanxi store.go:22 默认 false ⇒
            // Detached = !followOnExit = true,service.go:403)。授权位照 quicklook/
            // papertodo/guoheview 口径置 true;装配根 with_detached 零调用点
            // (ENGINE_GAPS 第 5 条)⇒ 话术不许承诺"随不随百工关"。
            detached_ok: true,
            // 空集:32 位 GUI 子系统程序,无控制台窗口需隐藏(instance.go:128-130
            // 「无需隐藏控制台窗口,也不做任何窗口干预」)。
            spawn_flags: SpawnFlags::empty(),
        },
        update: UpdateRule {
            // hanxi CheckUpdate 只取**首个非 IsPre** 条目比更新(check_update.go:33-36,
            // 实测 41.0.0/24.4.1* 三条 prerelease=true 不参与)⇒ StableOnly。
            radar: RadarPolicy::StableOnly,
            // 版本串 = 上游 tag 原形(纯三段数字,无 v 前缀;store.go:83-88 归一),
            // 没有要剔的后缀。
            strip_suffixes: Vec::new(),
        },
        // ── 怪癖位逐条 ──
        // ELEVATE:manifest requireAdministrator **一手实证**(PE 资源 MANIFEST/1/2052,
        //   prober.go:21-23 + close_windows.go:20-24,level=requireAdministrator、
        //   uiAccess=false)⇒ 未提权拉起直得 740 且系统不代弹 UAC。这是**运行期**轴,
        //   与 install_channel.requires_elevation(安装期轴)分家(MODULES §6.1 第 3 条)。
        // EXTERNAL_INSTANCES:`instance/instance.go:24` StateExternal + 5s 轮询
        //   (service.go:97-118)+ OpenWindow 的 external 分支(service.go:394-398)。
        // 不置 SINGLE_INSTANCE_GLOBAL:上游互斥体契约**无法实证**(闭源 + UPX,
        //   prober.go:9-11),置 true 等于宣称"有全局锁可探"——那是取证不到的事。
        // 不置 DATA_RELOCATE:零上游干预(prober.go:24-25)。
        // 不置 HIDDEN_DEFAULT:该位(bg-artifact/src/spec.rs:694)今天零消费点,
        //   置了只是装饰数据;本家的"默认隐藏"由**真有消费点的** `ENTRY.hidden`
        //   表达(build_nav_groups 读它;D6 + registry.rs:24 + host_view.rs:3413/3630)。
        // 不置 NO_KILL_ON_EXIT:托管实例恒绑 JobObject(prober.go:27-31),
        //   差别只在 followOnExit 反相的 DetachFromJob——与 quicklook 同一结论。
        quirks: Quirks::ELEVATE.union(Quirks::EXTERNAL_INSTANCES),
        // ── 动作面:逐条对 hanxi 后端方法 ⇄ 引擎 handler,不按"看着像"补钮 ──
        actions: vec![
            // 打开窗口 = hanxi OpenWindow(service.go:380-431)的四档编排:
            // starting(`:392`)/external-opened(`:394-398`)/opened(`:400-402`)/
            // started(冷启动 `:404-430`,就绪判据 = 进程出现,上限 20s)。
            // **served = Unwired(接线缺口,不是产品裁决)**:冷启动档在默认(未提权)
            // 百工**必得 740**——requireAdministrator 实证 + 系统不代弹 UAC +
            // bg_win32::elevate 零消费点(ENGINE_GAPS 第 4 条;bcu/spec.rs:204-219
            // 已裁过同形状先例「点了必然只能拿到一句拒语 = 假入口」)。
            // running/external 的纯唤窗分支今天其实可服务,但钮的主语义(把工具带起来)
            // 断了,拆半截可用比整体 Unwired 更容易被读成"能用"——按 bcu 口径整体撤下,
            // 提权链接那天改回 Wired 即回显,UI 零改动。
            ToolAction {
                id: "open_window".into(),
                label: "打开窗口".into(),
                // hanxi 的送达判据是"进程在场"回读(service.go:417 WaitReady),
                // 不是窗口置前(置前借权不闭环)⇒ StateFlip,不冒充 WindowAppears。
                proof_class: ProofClass::StateFlip,
                served: ActionSupport::Unwired,
                title_for: vec![
                    (
                        "running".into(),
                        "唤起百工自己启动的 HEU KMS Activator 窗口(按自有 PID 置前;若它当前以管理员运行而百工未提权,置前会被系统挡回)".into(),
                    ),
                    (
                        "starting".into(),
                        // service.go:392 回执原话义(启动在途,不做二次拉起——单实例
                        // 契约无法实证,instance.go:127-133)
                        "HEU KMS Activator 正在启动中,请稍候".into(),
                    ),
                    (
                        "stopped".into(),
                        "启动并打开 HEU KMS Activator 主窗口(无参拉起;上游 manifest 强制管理员权限,系统不代弹 UAC,当前百工的提权通道未接线,这颗钮今天点不动)".into(),
                    ),
                    (
                        "external".into(),
                        // 不许照抄 hanxi:那边按 PID 直唤外部窗口(service.go:394-398),
                        // 百工 Activate 只认自己启动的实例(bootstrap.rs:3091-3093 同族
                        // 拒语),外部唤窗没有执行面;且对方若以管理员跑,未提权连 Hanxi
                        // 自己都唤不动(UIPI,service.go:396-397)。
                        "场上是**你自己启动的** HEU KMS Activator,不在百工托管范围内:百工今天既不唤外部窗(引擎面只有自有实例通道)也不替你另拉一个;它若以管理员运行,未提权的百工连自有唤窗也会被系统挡回。要托管运行,先以管理员启动百工再按「启动」".into(),
                    ),
                    (
                        "failed".into(),
                        "百工启动的实例已异常退出(主程序被安全软件拦截删除是本家的已知高风险,hanxi module.go:20-21);先按「刷新」把状态读新再决定".into(),
                    ),
                ],
                ..Default::default()
            },
            // 结束外部实例(D23 声明位;三条资格判据逐条核对,判据表在
            // `crates/bg-modules/tests/terminate_action.rs`):
            // 1. quirks 含 EXTERNAL_INSTANCES(泵会报 external;5s 轮询 service.go:28/:97-118);
            // 2. process.exe 非空 ⇒ 圈外候选有坐标(按全等名探,漂移即落空——缺口账第 6 条);
            // 3. has_main_window = true ⇒ 话术走"先请它自行退出、宽限耗尽才强杀"那一档;
            //    "关窗即退"对 HEU **取证不可得**(闭源 + UPX,close_windows.go:28-31),
            //    所以这句只能说"先请",不能写成"关窗即退"(与果核的差别正在这)。
            // 外部 HEU 通常**正是**以管理员自启的(manifest 强制)⇒ 未提权百工结束不了,
            // 回执如实(bcu/spec.rs:264 同族话术先例)。
            ToolAction {
                id: "terminate_external".into(),
                label: "结束外部实例".into(),
                // 回执 TerminateReport{stage,ended,forced,survivors} 可回读,
                // Ok ≠ 成功(AlreadyGone = 本来就已退)⇒ SyncReceipt。
                proof_class: ProofClass::SyncReceipt,
                served: ActionSupport::Wired,
                scope: ActionScope::Module,
                title_for: vec![
                    (
                        "external".into(),
                        "结束**你自己启动的** HEU KMS Activator 实例:先弹确认框逐字回显它的身份(进程名、完整路径、启动时间、PID)。它是要求管理员权限运行的工具,若百工自己未提权,这一步会被系统挡回——回执会如实写明没办到,不假装结束。默认先请它自行退出(投递关窗消息;它关窗是否即退进程取证不可得),宽限耗尽才强杀兜底。场上同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个,它的子孙只报告、不结束。命中永久拒杀名单的直接拒手并念出拒因,不给强行继续的机会。实际走到哪一档以回执为准。".into(),
                    ),
                    (
                        "running".into(),
                        "这是百工自己启动的 HEU KMS Activator 实例,停它请走「退出」;这颗钮只针对你自己启动的外部实例".into(),
                    ),
                    (
                        "starting".into(),
                        "百工自己的实例正在启动;这颗钮只针对你自己启动的外部实例".into(),
                    ),
                    (
                        "quitting".into(),
                        "百工自己的实例正在收口,这颗钮只针对你自己启动的外部实例".into(),
                    ),
                    (
                        "stopped".into(),
                        "现在没检测到 HEU KMS Activator 的外部实例,没有可结束的目标(这颗钮本不该在场)——按「刷新」把状态读新(注:外部副本若换了版本或改过名,全等名探测会落空,见缺口账)".into(),
                    ),
                    (
                        "absent".into(),
                        "这一页报的是未安装,没探测到 HEU KMS Activator 实例在场;你自己启动的副本要先按「刷新」进状态表,才谈得上结束它".into(),
                    ),
                    (
                        "unconfirmed".into(),
                        "HEU KMS Activator 的场上状态没探明,先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                    ),
                    (
                        "failed".into(),
                        "这是百工启动实例的失败态,不是你自己开的外部实例;先按「刷新」把状态读新".into(),
                    ),
                ],
            },
            // 导入本机副本 = hanxi ImportLocal(service.go:282-301)+
            // 三种源形态(manager.go:338-346)。引擎 handler 在场
            // (bootstrap.rs:701 → importctl.rs)⇒ Wired。
            // **如实两处差异**(都落了缺口账,话术里点名):
            // ① 百工认锚点**全等名**——与声明的当前名不同版的原件会被整名闸拒
            // (source_no_anchor,缺口账第 2 条);hanxi 按"目录内唯一 exe/前缀筛"不收这个罪;
            // ② 百工把锚点根**整树**搬进隔离目录,hanxi「只留主程序」(缺口账第 7 条)⇒
            // 选挂载光驱根时 iso 里的旁挂条目会一并入库。
            ToolAction {
                id: "import_local".into(),
                label: "导入本地目录".into(),
                // 整树复制 + 落账由百工同步做完,版本目录出现新条目可回读;
                // 拿不到 PE FileVersion 时落 `imported-<sha256 前 12 hex>`
                // (hanxi manager.go:382-386,百工同款 importctl.rs:521-531)
                // ⇒ SyncReceipt,不写"无法确认送达"。
                proof_class: ProofClass::SyncReceipt,
                // scope = Module:版本是导入的**产出**不是宾语(宾语是源目录;
                // 与 guoheview/quicklook 同判据——挂 Version 时"本机装了、百工没装"
                // 这一档没有行可点)。
                scope: ActionScope::Module,
                served: ActionSupport::Wired,
                title_for: vec![
                    (
                        "absent".into(),
                        "收纳本机已有的 HEU KMS Activator 主程序所在目录(挂载的 iso 根、解压目录或直接放 exe 的目录皆可,hanxi service.go:282-301 同款三形态)。注意两处百工与 hanxi 的真实差异:引擎按**当前声明的包内名**认主程序,不是那一版的目录会被拒(缺动态锚点,见缺口账);搬入的是锚点所在目录的**整树**而非只留主 exe".into(),
                    ),
                    (
                        "stopped".into(),
                        "收纳本机已有的 HEU KMS Activator 主程序所在目录。它没有独立配置目录可迁移——选项全在该工具自己的界面里(百工与 hanxi 同口径:不改写上游任何设置);导入不会替你运行、也不会执行它的任何功能".into(),
                    ),
                    (
                        "running".into(),
                        // hanxi service.go:286-291 硬前置与理由原文。
                        "HEU KMS Activator 正在运行,请先退出再导入(运行中的 exe 被系统独占,拷贝必然失败)".into(),
                    ),
                    (
                        "external".into(),
                        "检测到外部 HEU KMS Activator 实例在运行,请先退出再导入(运行中的文件被系统独占,拷贝会当场失败)".into(),
                    ),
                ],
            },
            // 「打开位置」= hanxi OpenDir(service.go:356-364)→ RevealDir;
            // 引擎 handler 在(bootstrap.rs:623)。落点 = 版本隔离目录本身。
            ToolAction {
                id: "open_dir".into(),
                label: "打开位置".into(),
                // Unprovable:explorer 拉起不回话(airsnip/rufus/quicklook 同钮同档)。
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // 「打开仓库页」= hanxi RepositoryURL/OpenRepository(service.go:548/:558
            // → remote.go:35)。引擎 handler 在(bootstrap.rs:684);
            // 版本表逐行 Release 链接由 Source::Github + tag 派生(host_view.rs:72-76),
            // 覆盖 hanxi OpenReleasePage(service.go:571-589)的入口位。
            // 注意:仓库页 ≠ 许可声明——它**没有 LICENSE**(facts::LICENSE_EVIDENCE)。
            ToolAction {
                id: "open_repo".into(),
                label: "打开仓库页".into(),
                proof_class: ProofClass::Unprovable,
                ..Default::default()
            },
            // **不提供任何激活类动词**:这是本家红线第一条——收纳 + 托管启停 + 唤窗 +
            // 版本/目录,激活动作全在 HEU 自有窗口里完成(hanxi module.go:4-5)。
            // **不提供 open_config_dir**:HEU 没有可声明的配置目录(零上游干预,
            // config_dir 空串 ⇒ 该钮无宾语,host_view BAND_SLOTS 的落点规则要求展开值)。
            // **不提供 create_shortcut**:hanxi heukms 无该 RPC(全包 grep 零命中);
            // 且给一个每次启动都要 UAC 的程序建桌面快捷方式是引导差体验。
            // **不提供托盘位**:hanxi catalog Capabilities 无 tray-commands,
            // module.go:93-101 是成文的负裁决(一次性操作工具,用完即关)。
            // **不提供 set_active/uninstall 的声明**:typed 入口已覆盖(在册各家同规)。
        ],
        // **true**:上游有自有主窗口(hanxi instance.go:124-131「无参拉起 → 主窗口显示」;
        // 窗口在场判据 HasFocusableTopWindowForPIDs,close_windows.go:50-53)。
        // 连带决定 terminate_external 的"有窗档"话术分派(见该动作注 3)。
        has_main_window: true,
        // 无 stdout 面:GUI 子系统程序(32 位,instance.go:128-130),hanxi 全仓
        // StdoutPipe 只有 frpc/piik 两家,heukms 零命中(本波实测 grep)。
        has_stdout_log: false,
        // **空串**:该工具没有可声明的配置目录——hanxi「不播种/不改写上游任何配置,
        // HEU 的选项全在它自己界面里」(prober.go:24-25),上游把选项存在哪儿
        // **未取证**(闭源,静态取证不可得)⇒ 不许编一个假记号;落盘可见的目录只有
        // 版本隔离目录本体 ⇒ "打开位置"那颗钮已覆盖,不另造第二扇门(同 guoheview 判据)。
        config_dir: String::new(),
        // 上游仓库页(hanxi remote.go:35 RepoURL;消费点 service.go:548/:558)。
        // ⚠ 仓库**存在** ≠ 有许可证:master 只有两份 PDF 与 19 字节 README,
        // 无 LICENSE 文件(facts::LICENSE_EVIDENCE)——"开源仓库"式说法被词表闸禁。
        repo_url: facts::REPO_URL.into(),
        // hanxi 无建快捷方式 RPC(见动作表尾注)⇒ 空串 = 不提供该入口。
        shortcut_name: String::new(),
        // ── 落位/卸载通道 ──
        // 目标形态 = 解包便携(下载→解包→单 exe 落 versions/heukms_<ver>→JobObject 托管):
        // · 真相 DirAnchor:hanxi 已装扫描按目录 + 主 exe 定位(manager.go:125-152);
        // · hosts_process = true:instance.go:114-140 Start 绑 Job(prober.go:27-31);
        // · requires_elevation = **false(安装期轴)**:解包/复制不碰系统;
        //   运行期要管理员是 Quirks::ELEVATE 那条轴(manifest 实证),两条不合并;
        // · residue = DirOnly:hanxi Remove 委托 Tree 删目录(manager.go Remove),
        //   运行中同版本拒卸(service.go:303-322)。
        // **解包执行面今天 Err(tree.rs:254-255,ENGINE_GAPS 第 1/2 条)**——本位说的
        // 是落位语义的归属,不是"现在装得成"。
        install_channel: InstallChannel::portable_zip(),
        // **Never**:一次性操作程序,"空闲即退"语义不成立(hanxi service.go:43-44
        // 原注,rammap 同类判断)。
        idle_policy: bg_artifact::spec::IdlePolicy::Never,
        idle_requires_window_closed: false,
        // **不设功能下限闸**:hanxi 没有 minHostedVersion(全包 grep 零命中),
        // 它的版本线门槛全在"资产形制 + 摘要"两闸上(已由 require_official_digest 与
        // pick 承接);拿下限冒充形制闸是已定判据(quicklook/piclite 同口径)。
        min_version: None,
        // 进雷达:hanxi 实现了 extapi.UpdateChecker(module.go:102-106),比较核
        // check_update.go:31-51 的"廉价承诺"与百工雷达同形(复用 10 分钟缓存、不写盘)。
        // 如实注:百工侧"更新可用"今天 = 列表里出现新行,**装**要等 D65;话术不承诺
        // "点一下就更上去"。
        radar_opt_out: false,
        // **false**:取值依据是"百工不主动改写共享数据"——零上游干预(prober.go:24-25)、
        // 导入不改上游设置、启停不碰注册表。HEU **自己**在自己的窗口里对系统做了什么
        // 不归本位表达(那是它的功能,百工不代跑也不取证);本位没有反例。
        data_dir_shared_with_upstream: false,
        // 卸载告示:删目录是百工事实;运行中拒卸(service.go:303-311);
        // 工具自身窗口内做过的操作不因删目录而回退(不宣称它做过什么,只说百工不回退)。
        uninstall_advisory:
            "该版本隔离目录将被删除,不可恢复;随主程序一并搬入的文件同在目录内删除。若该工具在自己的窗口里对系统做过的任何修改,不归本卸载回退——百工只托管目录与进程,不代跑该工具的功能(先退出实例再卸载)".into(),
        // 退出告示:WM_CLOSE 尽力 + 宽限 2s + Job 兜底(instance.go:27-29/:181-188、
        // close_windows.go:26-40);「关窗即退」取证不可得(close_windows.go:28-31),
        // 所以这句必须把"不保证优雅收口"说出口;external 不越权强杀
        // (service.go:436-442 回执原文,见 facts::QUIT_EXTERNAL_MESSAGE)。
        quit_advisory:
            "退出 = 向百工启动的那个实例投递关窗消息(宽限 2 秒),收不了口由 JobObject 整树兜底——该工具关窗是否即退进程取证不可得,不承诺必然优雅。你自己启动的外部实例百工不代杀:请在它的窗口内退出。".into(),
    }
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: facts::ID,
    name_cn: facts::NAME_CN, // hanxi catalog.go:212 与 module.go:54 同值
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 搜索别名(首词恒为 id;匹配是大小写不敏感子串,不重复登记大小写两形):
    // 品牌名/厂主名从 catalog.go:212 与 remote.go:23-24 取词,中文词按 frpc「内网穿透」
    // 同族口径(机主可能按用途词搜)。
    aliases: &[
        "heukms",
        "HEU KMS Activator",
        "heu",
        "kms",
        "zbezj",
        "激活工具",
        "jihuo",
    ],
    // 默认隐藏(D6「完整托管且默认隐藏」;消费点 = build_nav_groups 的 hidden 档,
    // host_view.rs:3413 假目录同位 + :3630 分组断言。**不是** quirks 的 HIDDEN_DEFAULT
    // ——那位零消费点,见 spec.quirks 注)。
    hidden: facts::HIDDEN_BY_DEFAULT,
    // 组归属两证:hanxi catalog.go:214 `Category: "system"` +
    // module.go:65 Nav `Group: extapi.GroupSystem`(两处同词)。
    category: facts::CATEGORY,
    // D32/D41' 裁剪口径(registry.rs:29-32 唯一成文处):catalog.go:213 原文首个
    // 分隔符 =「托管 HEU KMS 激活工具」之后的「：」,其后是子功能列举 ⇒ 整段丢弃,
    // 成品即 `facts::CATALOG_DESCRIPTION_CUT`。裁掉的那半句恰好含「纯 Go 解包」——
    // 那是 hanxi 的实现事实,百工引擎今天**没有** RAR5 解包器(D65 待裁),
    // 裁剪口径在本家又一次避免悬停文案替未接线的链路背书。
    // 与 module.go:56 的 Info().Description 逐字相同(两处同源),不存在裁不裁的分叉。
    description: facts::CATALOG_DESCRIPTION_CUT,
};
