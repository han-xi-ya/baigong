//! termora(Termora SSH/Sftp 终端)的声明面 —— 全部差异进数据,出处逐条落 `文件:行`。
//!
//! **实证基线(2026-12-06 重跑,草案 `docs/refactor/spec-draft-a.md:242-267` 只作线索)**:
//! - 一手代码:`../hanxi/internal/modules/termora/` 全目录逐文件读(`module.go`/
//!   `service.go`/`store.go`/`version/`/`instance/`);
//! - 上游实测:GitHub API `repos/TermoraDev/termora/releases?per_page=100` → 34 条;
//!   便携 zip 中央目录 HTTP Range 取尾 384KiB 解出(v2.0.0-beta.16;全程未下载包文件);
//! - **与草案的三处过期/纠正**:
//!   ① 草案「全资产带 GitHub digest」只对 **1.0.16 起**成立——实测 33 枚 windows zip
//!   仅 17 枚带 `sha256:`(GitHub 不回填旧资产;hanxi 侧因此硬拒 ≤1.0.15 安装,
//!   `version/manager.go:186-191`);百工走分级呈现不抄硬闸(flclash 同口径);
//!   ② 草案未记 `2.0.0-beta.6` **零资产**占位发布(实测;它进列表但无下载目标);
//!   ③ 草案「包根 `Termora/` 包裹层**不解套**」是 hanxi 的落位偏好,**百工引擎的
//!   `locate_anchor` 只有"根命中"与"单层包装提升为根"两档**(tree.rs:404-448),
//!   没有"保套"档 ⇒ 本 spec 取提升档(解套),功能等价实证:jpackage 启动器按
//!   exe 同级的 `app/`+`runtime/` 相对定位,提升后两目录仍与 exe 同级;数据激活器
//!   `data\` 判据也是"与 exe 同级"(hanxi `service.go:510-512 filepath.Dir(exe)`),
//!   解套与否不改变任何一条上游语义。**目录前缀因此必须取 `"termora"` 而非
//!   `"termora_"`**——包装层固定名 `Termora` 过不了引擎的 `starts_with(tree_prefix)`
//!   过滤(tree.rs:427-431),填下划线形会让远程下载链从第一天起全部拒装
//!   (事故 #146 同型;逐条推演钉在 `tests/termora_spec.rs::tree_prefix_passes_wrapper_filter`)。
//! - **与 windterm 的形制对照**(同为 SSH 终端族,交付形制**不同档**,逐条实测):
//!   资产名 `termora-<tag>-windows-x86-64.zip`(连字符)vs `WindTerm_<ver>_Windows_Portable_x86_64.zip`
//!   (下划线);digest **17/33 在场** vs windterm **0/26 全缺**(完整性链档位不同:termora
//!   可走官方摘要主链,windterm 必须降级链);包装层 `Termora/`**固定名** vs
//!   `WindTerm_X.Y.Z/`**带版本**(直接导致两家 tree_prefix 的取值都不同,见上③);
//!   **单实例互斥体+信使 tick** vs **多实例零信使**(hanxi termora `prober.go:8-10` vs
//!   windterm `prober.go:5-7`);tag 收 `x.y.z(-beta.N)` 双形 vs 只收 `x.y.z`;
//!   tag/资产版本恒一致 vs windterm 实测错位(2.6.0 tag 挂 2.6.1 资产)。
//!   同档的只有:zip 便携通道、裸名 exe 锚点、5s 宽限、confirm-force 档、asInvoker、
//!   detached_ok(家族开关)、数据根在工具自有目录(非 %APPDATA%)。
//!
//! **凭据红线(机主裁决:密码/token 之类不许明文存)**:实证见 `facts::CREDENTIAL_DB_NOTE`
//! ——主机列表/私钥/口令全部住在 Termora 自有数据根的 `config/termora.db`(SQLite)内,
//! hanxi 与百工的账本都只有路径与摘要、零凭据字段。本 spec 的 `config_dir` 因此**留空**
//! (其唯一可用记号 %APPDATA%/%DATA_ROOT% 都指不到 `~/.termora`,装配根的
//! `host_view::expand_config_dir` 对未知记号回 null、钮不渲染——红线纪律"不得拿半截
//! 路径去撞 explorer"的同族),`data_relocate` 只声明路径形制。判据(下发 JSON 与账本
//! 零凭据字段)钉在 `tests/termora_spec.rs::no_credential_fields_anywhere`。

use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, DataRelocate, IdlePolicy, InstallChannel,
    InstalledProof, Layout, Messenger, PortableZip, ProcessRule, ProofClass, Quirks, QuitSignal,
    RadarPolicy, RelocateVia, Residue, Source, SpawnFlags, Spec, ToolAction, UpdateRule,
};

use super::facts;
use crate::registry::CatalogEntry;

pub static SPEC: std::sync::LazyLock<Spec> = std::sync::LazyLock::new(|| {
    Spec {
    // 2026-12-06 列表层两道闸(§6.7 第 8/9 条)的**默认档**:形状不收紧、摘要降级展示不剔
    // —— 与这两枚字段进引擎之前的行为逐字相同(在册各家今天都不需要收紧,谁要收紧谁自己改)。
    tag_glob: None,
    require_official_digest: false,
    id: "termora",
    // 展示名取 hanxi Nav Title(`module.go:56`「Termora 终端」;catalog.go:572 的
    // Name 只有裸词 "Termora")。取名档同 rufus(module.go Nav Title 先例)。
    name_cn: "Termora 终端",
    // GitHub Releases(hanxi version/remote.go:33-35;per_page 引擎统一 100,
    // bg-artifact/src/fetch.rs:222,hanxi 用 60 不构成本模块差异)
    source: Source::Github {
        owner: "TermoraDev".into(),
        name: "termora".into(),
    },
    // 唯一纳管形态:连字符形便携 zip(形制与拒绝谱见 facts::PORTABLE_PATTERN 注;
    // 实测 34 release 全谱核对,2026-12-06 per_page=100)。
    // hanxi 的"tag 同名精确 → 形状兜底"两档(remote.go:125-144)在引擎里塌缩成
    // glob+contains 一档:实测词表(逐枚核对 33 枚 windows zip)两档选择结果**重合**
    // ——资产名版本段恒等于 tag,contains 不会越界误选;镜像两档语义的判据函数在
    // facts::hanxi_pick_asset,对照表钉在测试。上游若改名(罕见场),引擎档退化行为
    // 与 flclash spec 记过的是同一个 TODO(anchored_version 位,已转主会话排队)。
    asset: AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    },
    layout: Layout {
        // **不带尾下划线**——取值理由的完整推演在 facts::TREE_PREFIX 注(引擎包装层
        // 过滤约束);读侧兼容 hanxi 形制目录(去前缀后再剥 '_')。
        tree_prefix: facts::TREE_PREFIX.into(),
        // 锚点 = jpackage 启动器裸文件名(has_anchor 只认 file_name 相等,
        // tree.rs:461-469 —— 路径分隔符进不了 anchor 位,这也是"保套"表达不了的根因)。
        anchor: facts::EXE_NAME.into(),
        // **anchor_at_root = false(非常规:与 bcu/flclash 的 true 相反)**——termora 的
        // zip 根上没有 exe,唯一条目是包装层 `Termora/`(中央目录实测);false 让
        // locate_anchor 走单层收割把包装层提升为根。true 会让**每一次远程安装都拒装**
        // (根上恒无锚点)。fallback 恒 None:包装层收割靠的是 tree_prefix+锚点在场,
        // 不需要也不应再有第二档锚名。
        anchor_at_root: false,
        fallback: None,
        // 两件套拒装闸,逐字对 hanxi `version/manager.go:240-259`:
        // `Termora.exe` 在场非空(文件档)+ `app/` 目录在场(目录档,声明为带 '/' 的
        // 条目走 check_required 的目录判据,tree.rs:495-527)。**不加 runtime/**:
        // hanxi 刻意不锚(「runtime/ 缺失装上也起不动……此处不重复设卡」:240-243),
        // plugins/ 实测在场但 hanxi 不设闸,事故 #146 纪律:不照实现反推多加。
        required: facts::REQUIRED_AFTER_UNWRAP.iter().copied().map(str::to_string).collect(),
    },
    process: ProcessRule {
        // 解套档下 exe 直落版本根(见本文件头注③);名 = 进程名唯一稳定标识
        // (hanxi probe_windows.go:9-13,附属 pty/重启件异名不扰探测)
        exe: facts::EXE_NAME.into(),
        // 生产无参拉起(hanxi service.go:381 Start 走 resolveActiveVersion 的裸 exe;
        // 二次无参拉起另有信使语义,见 messenger 注)
        args: vec![],
        // 无注入环境(hanxi termora 全模块 `cmd.Env` 零命中,2026-12-06 grep 实测)
        env: vec![],
        // **类名两位都留 None(非常规:值有恒定的 SunAwtFrame 却刻意不填)**——
        // hanxi 原注「多窗口/隐藏工具窗并存,**绝不按类名广播**」(prober.go:11-12)、
        // close_windows.go:21-22(按类名广播会误伤其他 Java 程序窗口);聚焦一律
        // "PID 归属+可见+带标题"(winfocus 族)。百工 `Guard::activate` 的无类名档
        // (focus_for_pid,guard.rs:740-745)正是同一判据的执行面 ⇒ 填类名反而是歧路。
        window_class: None,
        window_title_like: None,
        // 单实例互斥体:会话级命名对象(hanxi probe_windows.go:16-19,上游
        // ApplicationSingleton.kt CreateMutex(null,false,"termora"));就绪快判同源
        // (prober.go:33-34 MutexHeld)。非 Global\ 前缀 ⇒ SINGLE_INSTANCE_GLOBAL 不置位。
        mutex: Some(facts::SINGLE_INSTANCE_MUTEX.into()),
        // 信使 = **第二实例即信使**(上游形制实证):无参二次拉起向持锁实例发激活 tick
        // 后自退(hanxi prober.go:8-10、instance.go:5-9、286-299「Start+Release 不 Wait
        // 不进 Job,勿好心改之」)——与 openidea/bcu 同枚举档,**与 flclash 的
        // messenger=None 正相反**(flclash 竞败方 exit(0) 零动作,termora 竞败方激活主窗)。
        // **接线现状如实记账(2026-12-06 实测)**:bg-app/bg-process 只消费 WinCommand 档
        // (bootstrap.rs:1086、importctl.rs:330、guard.rs:838),`SecondInstance` 拉起面
        // 在装配根**零消费点**——本位声明的是上游事实与授权(同 detached_ok 的
        // "声明侧先于实现侧"纪律),唤窗今天在百工侧走通用「唤窗」钮(PID 直唤,
        // hanxi 同族的降级档);tick 通道接线后零改动生效。
        messenger: Some(Messenger::SecondInstance),
        // **数据模式裁决**(本模块独有的 quirk,hanxi 全仓仅 termora 有 `data_relocate`
        // 族实装):官方绿色版开关 = exe 同级 `data\` 在场即自带数据根,缺失回落共享根
        // `~/.termora`(hanxi service.go:34-35、500-510 applyDataMode:独立档幂等建目录,
        // 共享档把遗留 `data\` **改名停用留档** `data.disabled-<UTC>`,内容零改动,
        // 改名失败中止启动 :533-539)。via 取 PortableIni 档="exe 同级激活器目录"语义
        // (RelocateVia 四档里唯一同形的;不是 junction/env/cli 中的任何一种,逐字对
        // 上游 getBaseDataDir 的绿色版检测,hanxi manager.go 头注实证)。
        // **引擎零消费点(如实,2026-12-06 grep)**:data_relocate 位今天无人执行,
        // 本声明 = 领域事实 + 接线授权;裁决动作在 hanxi 是 service 层 RPC
        // (Get/SetPortableData,store.go:19-27 只存布尔),百工侧对应入口在装配根接线后
        // 才有资格出钮 —— 本轮 actions **不出这颗钮**(指不到实现面的动词不进声明,
        // 与"提权不误伤无关动作"同一条判据的对称面),方言只投影判据表(rpc)。
        data_relocate: Some(DataRelocate {
            native_dir: Some(facts::SHARED_DATA_ROOT.into()),
            via: RelocateVia::PortableIni,
        }),
        // 宽限 5s(非默认档,数值单源 facts::GRACE_MS;hanxi instance/instance.go:54-57
        // 原注「关窗要落盘会话索引与会话确认交互,比看图/截图家族宽」;档位谱
        // spec.rs::ProcessRule::grace_ms 的 5000 档点名 termora/windterm 两家)
        grace_ms: Some(facts::GRACE_MS),
        // **留 None = 现形状表达不了就绪判据**(不是"没有就绪面"):hanxi 的就绪快路径
        // 是**互斥体在位**(prober.go:26-27、33-34:「Termora 启动即持锁、窗口构建在其后
        // ——锁不会说谎」,JVM 首窗判据易抖),ReadyProbe 只有进程名/端口两因子装不下
        // (openidea/bcu 同档,spec.rs::ProcessRule::ready_probe 注逐字点过)。
        // 句柄名在上面的 mutex 位,bg-process 接"句柄因子"时从那里推导;30s 预算在
        // facts::READY_TIMEOUT_MS。引擎 today 的 None 档行为("本代 spawn 过即账",
        // guard.rs:668-672)比 hanxi 的锁判定弱一档,差异如实记在这里,不谎称等价。
        ready_probe: None,
        // 优雅通道 = WM_CLOSE 按自有 PID 投可见带标题顶层窗(hanxi
        // close_windows.go:26-45 postCloseForPID,`wpid==pid` 归属判定;活动会话下
        // 模态断开确认框会挡住 WM_CLOSE → 宽限耗尽 Job 强杀兜底,instance.go:22-25)。
        quit_signal: QuitSignal::WindowClose,
        // 无收口等待面:百工 Guard 无 wait 监督协程(spec.rs::ProcessRule::settle_timeout_ms
        // 的"当前无消费点"批注),hanxi termora 也没有 piik 式终态回写预算
        settle_timeout_ms: None,
        // 家族开关默认脱管(hanxi store.go:19-27 followOnExit 默认 false +
        // service.go:386 `Detached: !s.store.GetFollowOnExit()`;OnDestroy 仅联动开启时
        // 终止自有实例,module.go:73-78)。填 false 等于抹掉机主可见的产品事实
        //(airsnip/flclash/bcu 同判;唯一 false 的是 frpc)
        detached_ok: true,
        // **不设窗口旗**:GUI 子系统程序,hanxi spawn 链零 HideWindow/CREATE_NO_WINDOW
        // (全模块 grep 实测,见本文件头注);两旗是 piik/frpc 的 CLI 子进程面
        spawn_flags: SpawnFlags::empty(),
    },
    update: UpdateRule {
        // 判定只看 stable(hanxi version/check_update.go:23-45:取首个非 IsPre 条目;
        // 原注「Termora 的现实是该判定长期无法点亮(稳定通道停在 1.0.x 旧世代、主干
        // 全在 beta)——宁可不报,绝不把 beta 追新伪装成官方更新」)。
        // **列表层不裁剪**:radar 的 StableOnly 只约束更新点亮(bg-app/radar.rs:78-81),
        // fetch::gate_releases 只过 min_version 闸(fetch.rs:151-169)——beta 恒全量在册,
        // 与 hanxi remote.go:146-148「缓存恒存全量,藏起来才是欺骗」同向。
        // IsPre 直取 GitHub prerelease 布尔(fetch.rs:283;实测 2.x 线 16/16 全 true)。
        radar: RadarPolicy::StableOnly,
        // 版本串无噪声可裁:tag 无 v 前缀、无构建尾巴;展示补 v 是 hanxi UI 习惯
        // (manager.go normalizeVersion),百工引擎 tag 原样入表,不在 strip 位造假
        strip_suffixes: vec![],
    },
    // EXTERNAL_INSTANCES:外部实例分档是 N3 终裁点名项(hanxi module.go:13-14 包注、
    // instance/instance.go:12-16「会话类恒定 confirm-force 档」、service.go:338 启动门
    // 「放任 spawn 会 tick 外部实例后 0 码退出,'没建立托管'必须如实告知」)。
    // DATA_RELOCATE:见 process.data_relocate 注(全仓唯一实装者)。
    // **不置 SINGLE_INSTANCE_GLOBAL**:互斥体会话级非 Global\(facts 注;ccswitch 同日
    // 同判,对照 bcu 的 Global\ 实证)。**不置 ELEVATE**:主启动器 asInvoker
    // (hanxi module.go:13 包注、prober.go:13-15),无 740 契约——**且安装链零提权**
    // (解包落位都在百工数据根内);用户自行提权运行产生 UIPI 拦截态属 external
    // 退出话术(facts/mod.rs 判据表),不是本位管的。
    quirks: Quirks::EXTERNAL_INSTANCES.union(Quirks::DATA_RELOCATE),
    // 动作面只收"除通用启停外"的动词(ToolAction 头注;启停/唤窗是引擎类型化面
    // pump.rs:1142-1144,**不重复声明 open_window**——双份入口=T-A 点名的事故形制,
    // 且 hanxi 的 OpenWindow 首选信使 tick 通道在百工侧零消费,声明了反而是假入口)。
    actions: vec![
        // service.go:246-258 ImportLocal → manager.go:271-293:整树复制保数据
        // (data\ 内会话/密钥索引随目录走,导入即继承;data\ 缺失不伪造,manager.go:271-278)。
        // **served = Wired、scope = Module(2026-12-06 引擎事实 #2)**:实现面
        // `bg_app::importctl::import`(bootstrap.rs:662 的 "import_local" 臂),
        // 版本是导入的**产出**不是宾语;拿不到版本落 `imported-<sha256 前 12 hex>`
        // (tree.rs::is_imported_token 已认,termora 不造第二种兜底名)。
        // 与 hanxi 的两处形状差异如实记:① hanxi 导入链**无运行中守卫**
        //   (service.go:246-258 不查实例),百工引擎在写盘前守卫 live_instance
        //   (importctl.rs「守卫在任何一个字节写盘之前」)——更严,不是更谎;
        // ② hanxi 版本令牌 PE 档会剪尾 .0(3~4 段归一,manager.go:462-476),
        //   百工引擎取 2~4 段原形不剪(importctl.rs::clean_version)——同内容同令牌的
        //   核心纪律两家一致,尾零形制差登记在此,不做第二套兜底名。
        ToolAction {
            id: "import_local".into(),
            label: "导入本机 Termora".into(),
            // 导入由百工同步复制落账,成功即版本目录出现新条目(SyncReceipt 档,
            // flclash/bcu 同判;「不许写无法确认送达」的同源纪律)
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Module,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "absent".into(),
                    "收纳本机已有的 Termora 便携目录（含 Termora.exe 的 jpackage 解压件）：整树迁入，data\\ 内的会话与密钥索引随目录走，导入即继承".into(),
                ),
                (
                    "stopped".into(),
                    "把本机已有的 Termora 便携目录整套迁入（同版本已安装会明确拒，不覆盖；导入件自带 data\\ 时，默认共享模式下首次启动会把它改名停用留档，内容不删）".into(),
                ),
                (
                    "running".into(),
                    "Termora 正在运行，请先退出再导入（运行中的 exe 被系统独占，拷贝必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 Termora 实例在场，请先关闭它再导入（同上：被独占的 exe 拷不动；百工不代杀外部实例）".into(),
                ),
            ],
        },
        // ── 结束外部实例(平台级强杀钮,D23;与 flclash/bcu 同批声明)──
        // 出场三判据全成立:① EXTERNAL_INSTANCES 已置位(上注);② process.exe 有值
        // ⇒ 圈外候选按名枚举;③ has_main_window + quit_signal=WindowClose ⇒ 优雅通道
        // 有处可投(bg_win32::terminate 只投 wpid==pid 自有窗,驻留/多窗都在场可对账)。
        // **termora 专属的一条硬事实进话术**:会话类工具,N3 终裁点名 confirm-force——
        // 强杀前必须经用户明确同意,后果是断开其全部活动 SSH 会话(hanxi service.go:38-40
        // externalQuitRisk 原文;title 取该条+百工 terminate_flow 的两步协议口径)。
        ToolAction {
            id: "terminate_external".into(),
            label: "结束外部实例".into(),
            proof_class: ProofClass::SyncReceipt,
            served: ActionSupport::Wired,
            title_for: vec![
                (
                    "external".into(),
                    "结束你自己启动的 Termora 实例：先弹确认框逐字回显它的身份（进程名、完整路径、启动时间、PID），默认先请它自行退出、宽限耗尽才强杀——它是会话类工具，强杀会立即断开其全部活动 SSH 会话并丢失终端现场。同名实例不止一个时确认框会列出其余 pid——本次只结束你选中的那一个，它的子孙只报告、不结束。它若以管理员运行而百工未提权，这一步会被系统挡回，回执如实写明。命中永久拒杀名单的直接拒手并念出拒因，不给强行继续的机会。它一停，正在进行的 SSH 会话随之断开，实际走到哪一档以回执为准。".into(),
                ),
                (
                    "running".into(),
                    "这是百工自己启动的 Termora 实例，请用「停止」；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "starting".into(),
                    "百工自己的 Termora 实例正在启动；这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "quitting".into(),
                    "百工自己的实例正在收口，这颗钮只针对你自己启动的外部实例".into(),
                ),
                (
                    "stopped".into(),
                    "现在没检测到 Termora 的外部实例，没有可结束的目标（这颗钮本不该在场）——按「刷新」把状态读新".into(),
                ),
                (
                    "absent".into(),
                    "这一页报的是未安装，没探测到 Termora 实例在场；你自己装的副本要先按「刷新」进状态表，才谈得上结束它".into(),
                ),
                (
                    "unconfirmed".into(),
                    "Termora 的场上状态没探明，先按「刷新」重新扫描——看不清有没有目标就不该动手".into(),
                ),
                (
                    "failed".into(),
                    "这是百工启动实例的失败态，不是你自己开的外部实例；先按「刷新」把状态读新".into(),
                ),
            ],
            ..Default::default()
        },
        // 设为使用版本:hanxi service.go:294-311 SetActiveVersion(ResolveExe 校验
        // payload 在场才落盘,store 的 active 键;空=未指定,冷启动回退最新已装)。
        // scope=Version:hanxi 的钮长在版本行自带宾语(managedCommon.ts 同形),
        // 缺版本一律拒,不回落"当前版本又设一遍"的假成功(ActionScope 头注定因)。
        ToolAction {
            id: "set_active".into(),
            label: "设为使用版本".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，无从设为使用版本（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "把该版本设为使用版本（启动、快捷入口与数据模式裁决都以它为准）".into(),
                ),
                (
                    "running".into(),
                    "把该版本设为使用版本（正在跑的实例不受影响，下次启动才换人）".into(),
                ),
            ],
            ..Default::default() // served 默认 Wired:bootstrap:689 有 set_active 臂
        },
        // 卸载(宾语=托管版本目录):hanxi service.go:266-292 RemoveVersion——运行中同名
        // 版本拒卸(「Windows 下运行中的 exe 被独占」同族理由)、卸掉当前设定版本时
        // 清空指针。话术逐字取前端 termora.ts:84 的 description(hanxi 唯一成文串):
        // termora 的 DirOnly **不是**"用户数据一律不动"——独立模式的 data\ 就在版本目录里,
        // 删了随目录一起没(共享模式的 ~/.termora 才是"不动的那份")。
        ToolAction {
            id: "uninstall".into(),
            label: "卸载该版本（只删托管目录）".into(),
            proof_class: ProofClass::SyncReceipt,
            scope: ActionScope::Version,
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可卸载的托管目录".into(),
                ),
                (
                    "stopped".into(),
                    "删除该版本的隔离目录（若该版本带 data\\ 或 data.disabled-* 独立数据副本，会一并删除，不可恢复；共享模式的 ~/.termora 不受影响）".into(),
                ),
                (
                    "running".into(),
                    "版本正在运行，请先退出再卸载（运行中的 exe 被系统独占，删除必然失败）".into(),
                ),
                (
                    "external".into(),
                    "检测到外部 Termora 实例在场，请先在 Termora 窗口内退出再卸载该版本".into(),
                ),
            ],
            ..Default::default() // served 默认 Wired:bootstrap:704 有 uninstall 臂
        },
        // 打开位置:hanxi service.go:614-627 OpenDir(dir)(前端 termora.ts:102-105 的
        // 行钮 openDir 调它,宾语=版本目录)。百工侧 = reveal_dir(exe_dir),装配根
        // bootstrap:585 有臂 ⇒ Wired。**开的是托管版本目录,不是 ~/.termora**——
        // 数据根的"打开数据目录"钮(OpenDataDir,service.go:577-594)因 config_dir
        // 记号装不下 ~/.termora 而暂不出(见 Spec::config_dir 注),两扇门不许混。
        ToolAction {
            id: "open_dir".into(),
            label: "打开安装目录".into(),
            proof_class: ProofClass::Unprovable, // explorer 拉起不回话(三家同判)
            title_for: vec![
                (
                    "absent".into(),
                    "尚未安装任何版本，没有可打开的位置（请先下载或导入）".into(),
                ),
                (
                    "stopped".into(),
                    "在资源管理器中打开该版本的托管目录（Termora.exe 与 app\\、runtime\\ 都在这里；只发请求，无法确认窗口出现）".into(),
                ),
                (
                    "running".into(),
                    "在资源管理器中打开该版本的托管目录（若启用了独立数据模式，data\\ 也在这里；只发请求，无法确认窗口出现）".into(),
                ),
            ],
            ..Default::default() // served 默认 Wired
        },
        // 打开上游仓库:hanxi service.go:629-651 RepositoryURL/OpenRepository
        // (version.RepoURL remote.go:41-42)。Unprovable:浏览器拉起不回话(同批三家同判)。
        ToolAction {
            id: "open_repo".into(),
            label: "打开上游仓库".into(),
            proof_class: ProofClass::Unprovable,
            title_for: vec![
                (
                    "absent".into(),
                    "用默认浏览器打开 TermoraDev/termora 仓库页（只发请求，无法确认页面出现）".into(),
                ),
                (
                    "stopped".into(),
                    "用默认浏览器打开上游仓库页（只发请求，无法确认页面出现）".into(),
                ),
                (
                    "running".into(),
                    "用默认浏览器打开上游仓库页（只发请求，无法确认页面出现）".into(),
                ),
            ],
            ..Default::default()
        },
    ],
    // Swing 主窗在场(hanxi instance/prober.go:11-12 聚焦判据、service.go:340-374
    // OpenWindow 全链以窗为宾语;SSH/Sftp 会话全部在自有窗口完成,module.go:3-6 包注
    // 「内嵌重做无收益」——百工同样不内嵌,DECISIONS.md:33 外窗裁决同向)。
    has_main_window: true,
    // 无 stdout 面:hanxi termora 的 spawn 不接管道(全仓 StdoutPipe 只有 frpc/piik 两家),
    // GUI 子系统程序 ⇒ 日志区不渲染
    has_stdout_log: false,
    // **留空(非常规:明明有数据根却不填)**——三条实证:
    // ① 真数据根 = `~/.termora`(共享模式,service.go:533-538)或版本目录 data\
    //   (独立模式),前者不在 config_dir 记号词汇表(%APPDATA%/%DATA_ROOT%,
    //   host_view.rs:525-528)之内;② 装配根对展不开的记号回 null、钮不渲染,填了
    //   `%USERPROFILE%\.termora` 只会得到"静默无钮"的假配置;③「不得拿半截路径去撞
    //   explorer」红线(airsnip config.go:53-54 同纪律)。
    // 记号位缺口(%USERPROFILE%)已登记进本子任务汇报的契约项;数据目录入口今天
    // 只在方言判据表(rpc data_mode.info)里如实说"没有这颗钮"。
    config_dir: String::new(),
    repo_url: facts::REPO_URL.into(),
    // **不留快捷方式名**:hanxi termora **没有**建快捷方式链(全模块
    // CreateDesktopShortcut 零命中,2026-12-06 grep;catalog capabilities 也只有
    // hosted-versions/managed-process/tray-commands,catalog.go:576)——填了就是
    // 替上游编一扇不存在的门(air/bcu 的对照位:它们有调用点字面量才填)
    shortcut_name: String::new(),
    // 便携解包通道四元组:已装真相=版本目录锚点在场(hanxi manager.go:105-120
    // ListInstalled 扫树+payload exe 非空才算数,损坏安装跳过);卸载=rename 隔离后
    // 删除只删目录(service.go:266-292);requires_elevation=false 说的是**装这一步**
    // (解包落位全在百工数据根,asInvoker,模块内无 registry/runas 命中);
    // hosts_process=true:JobObject 托管 Termora.exe(instance/ 全链实证)。
    install_channel: InstallChannel::PortableZip(PortableZip {
        proof: InstalledProof::DirAnchor,
        hosts_process: true,
        requires_elevation: false,
        residue: Residue::DirOnly,
    }),
    // 不退闲:hanxi termora 全模块 shouldIdleQuit 零命中(实测;会话类工具"没人点就退"
    // = 断线,与 flclash 的恒不退同族且更不言自明)。Never 是现状+产品语义的双重如实。
    idle_policy: IdlePolicy::Never,
    idle_requires_window_closed: false,
    // 无下限闸:hanxi termora remote.go 无 minHostedVersion 型常量(grep 实测,全仓
    // 唯一实证仍是 piik)。**摘要覆盖差(≤1.0.15 无 digest)不是下限事实**:旧版装得
    // 上跑得动,只是百工侧按 digest_grade 呈现「无摘要」(facts::DIGEST_SINCE_TAG 注;
    // hanxi 侧对它们硬拒装 manager.go:186-191,差异同 flclash 口径——不抄硬闸不谎报)。
    min_version: None,
    // **进雷达**:hanxi 实现了 extapi.UpdateChecker(module.go:88-95 → check_update.go),
    // 不退订;但按 check_update.go:23-25 的原注预期钉死:稳定通道停在 1.0.x 旧世代,
    // 该点亮长期偏暗——这是通道现实,不是雷达 bug,UI 不许拿 beta 追新点亮"官方更新"。
    radar_opt_out: false,
    // **true(最硬的一位)**:默认共享模式下,托管实例与用户自装的 Termora 读同一份
    // `~/.termora`(hanxi service.go:34-35、500-510;MODULES.md:38「默认共享 ~/.termora,
    // 便携 data/ 是用户选择」;本机实测该目录在场且含 49 台主机记录——路径取证,零内容
    // 外抄)。谎报 false 会同时骗过卸载告示(residue 删的不是自己那份)与接管告示,
    // 也埋掉 N3 外部甄别的动机(单实例互斥体被外部副本持有 → 冷启动撞门,service.go:338)。
    data_dir_shared_with_upstream: true,
    // 卸载确认框附注,**逐字取 hanxi 前端 termora.ts:84** 的 description 主干
    // (title「确定卸载 Termora ${version}？」属引擎通用串;soleNote 是运行期条件句不进):
    // termora 的托管目录里可能带着 data\(会话与密钥索引)——这句不写就是谎报残留。
    uninstall_advisory: "该版本托管目录（内含 data\\ 会话与密钥索引数据）将被整体删除，不可恢复。\n如需保留会话数据，请先「打开位置」手动迁出。".into(),
    // 退出前置告示:取 hanxi 前端 termora.ts:132-133 running 档原文(该模块 QuitAdvisory
    // RPC 未实现——全仓实现者只有 piik/dbx/gonavi 三家,这句是 hanxi 自己成文的
    // "关窗会发生什么",不是百工编的)。external 档分态话术(模态断开确认框挡 WM_CLOSE、
    // confirm-force)由方言判据表承载,不塞回本字段(quit_advisory 头注的分工)。
    quit_advisory: "关闭托管窗口（活动会话会被要求确认断开；挂起时宽限后强杀兜底）".into(),
}
});

pub(crate) const ENTRY: CatalogEntry = CatalogEntry {
    id: "termora",
    // Nav Title(module.go:56);catalog.go:572 的 Name 是裸词 "Termora"
    name_cn: "Termora 终端",
    kind: crate::registry::KindTag::Hosted,
    wave: 1,
    // 别名:产品名 + 用途词(注册表搜索面,D6 隐藏与此无关——catalog 在册可见,
    // catalog.go:571-579 无 hidden 裁决)
    aliases: &["termora", "ssh", "sftp", "终端", "zhongduan"],
    hidden: false,
    // 分组照 hanxi 两处同值:catalog.go:574 `Category: "developer"`、
    // module.go:56 `Group: extapi.GroupDeveloper`(Nav 注「开发者组排序接 windterm 之后」)
    category: "developer",
    // D32/D41' 裁剪式:catalog.go:573 原句「托管 Termora SSH/Sftp 终端：版本管理、
    // JobObject 启停与外部实例分档治理」取到首个「：」为止(registry.rs:28-37 唯一成文口径)
    description: "托管 Termora SSH/Sftp 终端",
};
