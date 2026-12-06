//! 「结束外部实例」这颗钮的**声明面**闸(D23 铺到其它托管模块,2026-12-04)。
//!
//! ## 这里钉四件事,全程零副作用(档案 #32)
//! 1. **该不该有**:判据 = `Quirks::EXTERNAL_INSTANCES` 置位 ∧ `process.exe` 有值
//!    (见 `should_have_terminate_button`),与"模块动作表里到底有没有它"必须**双向一致** ——
//!    漏加 = 该有却没有;给没置该位的模块加 = 永远点不到的死钮(假入口的镜像形态)。
//! 2. **下发得出去**:`bg_app::host_view::action_slot` 的输入只有 `id`、`scope`(加上一张
//!    不含本 id 的 `BAND_SLOTS` 表),`capabilities` 又只下发 `served == Wired` 的条目:
//!    把这三件钉住,slot 到 `terminate` 就是唯一出路。机制本身已由 airsnip 那颗实测
//!    (`bg-app/tests/ui_navigation.rs::terminate_scenarios`),本轮引擎与泵零改动。
//! 3. **话术不谎报**:多同名实例必须说"本次只结束你选中的那一个";无窗模块不许承诺
//!    "先请它自行退出";任何一档都不许出现"成功/已杀掉"——那在 `AlreadyGone`
//!    (什么都没做)与 `survivors` 非空(没杀干净)两种真实回执下都是谎话。
//! 4. **判为不加的记录**:nanazip 未在册也未裁决,本轮没动它一行。
//!
//! ## 为什么不在这里直接读 slot
//! 依赖方向是 `bg-app → bg-modules`(`xtask/src/gate.rs` §1),本 crate 的测试**引不到**
//! `host_view::action_slot`,而把那颗钮的 id 判据抄进生产代码就是档案 #27 要防的第二份名单。
//! 故下面的 `TERMINATE_ID` 只是**契约常量**:单源仍是 `bg_app::host_view::TERMINATE_ACTION`
//! (bg-app 侧另有一条扫全模块的 SyncReceipt→重拉名单闸兜住漂移)。

use bg_artifact::spec::{
    ActionScope, ActionSupport, ProcessRule, ProofClass, Quirks, Spec, ToolAction,
};
use bg_modules::Registry;

/// 契约常量(单源 = `bg_app::host_view::TERMINATE_ACTION`;摆位 = `host_view::SLOT_TERMINATE`)。
const TERMINATE_ID: &str = "terminate_external";
/// 本轮新加声明的三个模块(airsnip 的那条是上一轮加的,文件在禁改清单里,本轮只复用不改写)。
const THIS_ROUND: &[&str] = &["openidea", "frpc", "flclash"];
/// 在册的**有托管进程形态**模块(解包/裸 EXE/双层锚点/便携 zip/命名管道/headless 服务)。
/// **名单不许手写,排除项也不许手写**:
/// - 名单以前是手抄常量表,加一家就漏一家(2026-12-06 一晚漏了 ccswitch 与 mangodisk 两次,
///   每次都靠 `declared != all_compiled().len()` 事后报红,而红的是别人的提交)⇒ 改成派生自注册表;
/// - 排除项原先写死 `id != "nanazip"` —— 那是"一家一个特例",**第二家包渠道形态
///   (translucenttb,D36)进册当天就会把这条计数判红** ⇒ 现在按**形态判据**排除:
///   `install_channel.proof() == InstalledProof::PackageRegistration` 的一律不算
///   (包渠道零托管进程,永远不该有这颗钮;该判据本身由
///   `a_module_without_the_prerequisites_must_not_declare_the_button` 逐家钉着)。
fn is_package_form(reg: &Registry, id: &str) -> bool {
    use bg_artifact::spec::InstalledProof;
    reg.get(id)
        .and_then(|m| m.spec())
        .map(|s| s.install_channel.proof() == InstalledProof::PackageRegistration)
        .unwrap_or(false)
}

fn all_compiled() -> Vec<String> {
    let reg = Registry::from_inventory();
    let mut ids: Vec<String> = reg
        .catalog()
        .iter()
        // 计数基座 = "有托管 spec 的在册模块"。两档形态判据都按**数据**排除,不立 id 名单:
        // ① 包渠道(零托管进程,永远不该有这颗钮)——原有排除;
        // ② **自建轨道(`spec()` 返回 None)**——引擎根本不接管它,启停/强杀整族没有宾语
        //    (首家 sysinfo,D57a ①)。漏掉这条 = 自建模块被算成"该有钮却没加",
        //    2026-12-07 实测一次:sysinfo 进册当天四条同红。
        .filter(|e| !is_package_form(&reg, e.id))
        .filter(|e| reg.get(e.id).and_then(|m| m.spec()).is_some())
        .map(|e| e.id.to_string())
        .collect();
    ids.sort();
    ids
}

/// 在册的**自建轨道**家数(`spec()` 缺席 = 引擎不接管;sysinfo 首家,D57a ①)。
/// 与 `package_form_count()` 同形制:按形态判据派生,不写死数字,加一家不用改这里。
fn native_form_count() -> usize {
    let reg = Registry::from_inventory();
    reg.catalog()
        .iter()
        .filter(|e| reg.get(e.id).and_then(|m| m.spec()).is_none())
        .count()
}

/// 在册的包渠道形态家数(上面那条排除的计数面,同样派生,不写死"1")。
fn package_form_count() -> usize {
    let reg = Registry::from_inventory();
    reg.catalog()
        .iter()
        .filter(|e| is_package_form(&reg, e.id))
        .count()
}

fn spec(id: impl AsRef<str>) -> Spec {
    let id: &str = id.as_ref();
    Registry::from_inventory()
        .get(id)
        .and_then(|m| m.spec())
        .unwrap_or_else(|| panic!("{id} 应有 spec(在册托管模块)"))
        .clone()
}

/// 动作表里的那一颗(判为"该有"的模块必须**恰好**声明一条)。
fn terminate_action(s: &Spec) -> Option<&ToolAction> {
    let mut hits = s.actions.iter().filter(|a| a.id == TERMINATE_ID);
    let one = hits.next()?;
    assert!(
        hits.next().is_none(),
        "{} 的 {TERMINATE_ID} 声明了多份(同一事实两处表达必然漂移)",
        s.id
    );
    Some(one)
}

/// **"该不该有"的判据**(从 spec 现有能力面推导,不是"全都加"):
/// - `EXTERNAL_INSTANCES` 没置位 ⇒ 泵永远不会报 external,出钮条件
///   (`pump::apply_overview` 的 `status == "external"` ∧ pid 在场)永不成立 ⇒ 死钮;
/// - `process.exe` 空 ⇒ 圈外候选 pid 无从枚举(`bg-process::guard::external_pids` 取
///   `exe.file_name()` 过 `pids_by_name`)⇒ 没有目标坐标,连 `probe` 都没有 pid 可喂。
///
/// **"有没有窗"刻意不在这里**:它不影响该不该有钮,只决定话术怎么写
/// (见 `windowless_modules_never_promise_a_graceful_exit`)。
fn should_have_terminate_button(s: &Spec) -> bool {
    s.quirks.contains(Quirks::EXTERNAL_INSTANCES) && !s.process.exe.trim().is_empty()
}

/// 优雅通道有没有处可投:引擎只对 `wpid == pid` 的自有窗投 WM_CLOSE,一条都投不出去时
/// `bg_win32::terminate::settle` 判 `ForceReason::NoWindow` → `TerminateStage::ForcedNoWindow`。
/// spec 侧"有窗"的三个信号(`has_main_window` / `window_class` / `window_title_like`)任一在场
/// 即算有窗 —— 与 `bg-process::guard` 的寻窗判据同形。
fn has_window_channel(s: &Spec) -> bool {
    s.has_main_window || s.process.window_class.is_some() || s.process.window_title_like.is_some()
}

#[test]
fn terminate_button_is_declared_exactly_where_external_instances_are_tracked() {
    let registry = Registry::from_inventory();
    let mut declared = 0usize;
    for entry in registry.catalog() {
        let Some(s) = registry.get(entry.id).and_then(|m| m.spec()) else {
            continue; // 无 spec 的在册条目没有动作面,谈不上这颗钮
        };
        let wants = should_have_terminate_button(s);
        let has = terminate_action(s).is_some();
        assert_eq!(
            wants,
            has,
            "{} 分叉:判据 wants={wants}(EXTERNAL_INSTANCES={}、exe={:?})但声明面 has={has} \
             —— 漏加就是该有却没有,硬加就是永远点不到的死钮",
            s.id,
            s.quirks.contains(Quirks::EXTERNAL_INSTANCES),
            s.process.exe
        );
        declared += usize::from(has);
    }
    // 形同虚设的两种情况一起拦住:一条都没扫到 / 在册八个没全上
    assert_eq!(
        declared,
        all_compiled().len(),
        "在册解包/裸 EXE/双层锚点/便携 zip 托管模块判据全过 ⇒ 都该有这颗钮(实得 {declared};名单派生自注册表,加一家不用改这里)",
    );
}

#[test]
fn a_module_without_the_prerequisites_must_not_declare_the_button() {
    let base = spec("openidea");
    assert!(
        should_have_terminate_button(&base),
        "openidea 原判据该成立(quirks 已置位、exe 已声明)"
    );

    // 反例 1:没置 EXTERNAL_INSTANCES —— 这正是 nanazip 的形状(见 `msix_question_is_recorded…`)。
    let no_flag = Spec {
        quirks: Quirks::default(),
        ..base.clone()
    };
    assert!(
        !should_have_terminate_button(&no_flag),
        "没置 EXTERNAL_INSTANCES 就不该有这颗钮(判据第 1 条:界面上永远不会出现外部实例)"
    );

    // 反例 2:没有可定位的进程身份(靠进程名枚举才拿得到候选 pid)。
    let no_exe = Spec {
        process: ProcessRule {
            exe: String::new(),
            ..base.process.clone()
        },
        ..base.clone()
    };
    assert!(
        !should_have_terminate_button(&no_exe),
        "process.exe 为空就没有目标坐标(判据第 2 条)"
    );

    // 服务型(无窗 CLI)**不**被剔除:frpc 的"有窗"这条不成立,钮照样该在 ——
    // 差异只许落在话术上,不许落在资格上。
    let frpc = spec("frpc");
    assert!(
        should_have_terminate_button(&frpc) && !has_window_channel(&frpc),
        "frpc 该有这颗钮,但它没有优雅通道"
    );
}

#[test]
fn nanazip_is_registered_but_declares_no_terminate_button() {
    // 2026-12-04:nanazip 随「只读半步」进编译(D39)。这条原先钉的是"它不在册",
    // 现在改钉它**在册之后的分档判据** —— 判据表重走过一遍,结论是不该有这颗钮:
    // ① 无 `EXTERNAL_INSTANCES` 怪癖(包渠道没有"用户自己开的那个同名进程"这一说);
    // ② `process.exe` 为空(该形态没有落位目录,连目标坐标都给不出);
    // ③ 零托管进程(`install_channel.hosts_process == false`)+ `KILL_CHANNEL = None`。
    // 硬加一颗 = 永远点不到的死钮(本文件头注第 2 条的禁止形状)。
    let registry = Registry::from_inventory();
    assert!(
        registry.get("nanazip").is_some(),
        "nanazip 应已注册(只读半步);没注册的话上面那条计数闸就是假的"
    );
    let s = spec("nanazip");
    assert!(
        !should_have_terminate_button(&s),
        "包渠道形态不该有强杀钮(EXTERNAL_INSTANCES={:?}、exe={:?})",
        s.quirks.contains(Quirks::EXTERNAL_INSTANCES),
        s.process.exe
    );
    assert!(
        s.actions.iter().all(|a| a.id != TERMINATE_ID),
        "既然判据说不要,声明面就不许出现这条动作"
    );
    // 在册模块数 = 有托管 spec 且非包渠道的家数 + 包渠道家数 + 自建(spec 缺席)家数
    // 三档全部按形态判据派生,不写死任何一档(2026-12-07:自建档进册当天,写死的 `+ 1` 会红)
    assert_eq!(
        registry.len(),
        all_compiled().len() + package_form_count() + native_form_count(),
        "在册模块数变了:判据表与这条断言要一起更新(三档形态各自派生)"
    );
    assert_eq!(
        s.install_channel.proof(),
        bg_artifact::spec::InstalledProof::PackageRegistration,
        "分档判据的源头就是这一位(装配根按它分叉)"
    );
}

/// **下发面的输入闸**(见文件头注第 2 条):这三件钉住,`capabilities` 才会把这条动作
/// 发出去、且 `slot` 只能是 `SLOT_TERMINATE`。
#[test]
fn terminate_declarations_carry_the_slot_inputs() {
    for id in THIS_ROUND {
        let s = spec(id);
        let a =
            terminate_action(&s).unwrap_or_else(|| panic!("{id} 判为该有,却没声明 {TERMINATE_ID}"));
        // ① id 逐字等于契约常量:泵与装配根都只比它,自创别名 = 出不了钮
        assert_eq!(
            a.id, TERMINATE_ID,
            "{id}:动作 id 单源 = host_view::TERMINATE_ACTION"
        );
        // ② 作用面 = Module:宾语是"正在跑的那个外部实例",与装了哪个版本无关
        //    (标成 Version 会掉进 `"row"`,那颗钮就长在版本行里了)
        assert_eq!(a.scope, ActionScope::Module, "{id}:terminate 是模块级动作");
        // ③ 能力位 = Wired:装配根确有 handler(`bootstrap::hosted_action` 的 terminate_flow
        //    分支不看模块),泵确有出钮条件 ⇒ 今天真能服务
        assert_eq!(
            a.served,
            ActionSupport::Wired,
            "{id}:引擎与泵真能服务这条,标 Unwired 就是自我阉割"
        );
        // ④ 同一颗钮只该有一个名字(每模块自造词形 = 机主学不会)
        assert_eq!(a.label, "结束外部实例", "{id}:钮名与 airsnip 那颗同词");
        // ⑤ 它不能同时占着字段带槽(`action_slot` 先查 `BAND_SLOTS`,撞上就没有 terminate 位)
        assert!(
            ![
                "open_dir",
                "open_config_dir",
                "create_shortcut",
                "open_repo"
            ]
            .contains(&a.id.as_str()),
            "{id}:terminate 不得进字段带"
        );
    }
}

/// 判据档:结果只能靠"再探测一次它还在不在"确认 ⇒ `SyncReceipt`(回执 `TerminateReport`
/// 可回读)+ 回执后重拉总览(`bootstrap::MUTATING_ACTIONS` 已含本 id,bg-app 侧
/// `mutating_actions_cover_every_sync_receipt_action` 扫全模块钉住)。**不许**填
/// `Unprovable`(那会把"没杀干净"和"已投递"混成一句),也不许自证成功。
#[test]
fn terminate_proof_class_is_the_readable_receipt() {
    for id in THIS_ROUND {
        let s = spec(id);
        let a = terminate_action(&s).expect("本轮声明的 terminate 动作");
        assert_eq!(
            a.proof_class,
            ProofClass::SyncReceipt,
            "{id}:成败看 stage 与 survivors,回执可回读,故档必须是 SyncReceipt"
        );
        assert_eq!(
            a.proof_class.phrase(),
            "已执行(后端同步回执)",
            "{id}:兜底句由引擎的档位表给,不在本 crate 重写第二份"
        );
    }
}

/// **多同名实例**的话术:`siblings` 非空时只能说"另有同名实例、本次只结束你选中的那一个"
/// —— 引擎入口只有 `token.pid` 一个坐标,代码里不存在按进程名批量杀的入口(D23)。
/// 同一条话术还要钉住"命中永久拒杀名单不给强行继续"与"结果以回执为准"。
#[test]
fn multiple_same_name_instances_are_disclosed_as_only_the_selected_one() {
    for id in THIS_ROUND {
        let s = spec(id);
        let a = terminate_action(&s).expect("本轮声明的 terminate 动作");
        let ext = a.phrase_for("external");
        assert!(
            ext.contains("本次只结束你选中的那一个"),
            "{id}:external 档必须说清只结束选中的那一个:{ext}"
        );
        assert!(
            ext.contains("同名实例不止一个时确认框会列出其余 pid"),
            "{id}:多同名实例的事实不许藏:{ext}"
        );
        assert!(
            ext.contains("子孙只报告、不结束"),
            "{id}:单目标档(`TerminateScope::Single`)不碰子孙,话术不许含糊:{ext}"
        );
        assert!(
            ext.contains("永久拒杀名单") && ext.contains("不给强行继续"),
            "{id}:命中名单是「拒手 + 拒因原文」,不是「确认后可强行继续」:{ext}"
        );
        assert!(
            ext.contains("先弹确认框") && ext.contains("完整路径"),
            "{id}:动手前回显身份是 D23 的硬要求:{ext}"
        );
        assert!(
            ext.contains("以回执为准"),
            "{id}:成败由 stage/survivors 定,话术不许自证:{ext}"
        );
    }
}

/// **无窗模块不许承诺优雅退出**:frpc 的优雅信令没有窗口可投,引擎直接落 `ForcedNoWindow`
/// (未消耗宽限)。写"默认先请它自行退出"就是做不到的承诺(任务书口径:不许承诺做不到的事)。
#[test]
fn windowless_modules_never_promise_a_graceful_exit() {
    for id in all_compiled() {
        let s = spec(&id);
        let Some(a) = terminate_action(&s) else {
            continue;
        };
        let ext = a.phrase_for("external");
        if has_window_channel(&s) {
            // 有窗 ⇒ 反过来不许假装优雅通道不存在(那会把可退的说成必杀的)
            assert!(
                !ext.contains("没有窗口可投") && !ext.contains("当场强杀"),
                "{id} 有可投的窗,话术不该假装优雅通道不存在:{ext}"
            );
            continue;
        }
        for forbidden in ["默认先请它自行退出", "默认先优雅"] {
            assert!(
                !ext.contains(forbidden),
                "{id}:无窗模块承诺了做不到的优雅退出(命中「{forbidden}」):{ext}"
            );
        }
        assert!(
            ext.contains("没有窗口可投") && ext.contains("当场强杀"),
            "{id}:无窗模块必须把「默认档实为强杀、不消耗宽限」说出口:{ext}"
        );
    }
}

/// **有窗模块的默认档是真话**:先投优雅、宽限耗尽才强杀(顺序写死在
/// `TerminateMode::GracefulThenForce`,实际走到哪一档由 `host_view::terminate_receipt` 分述)。
#[test]
fn windowed_modules_state_the_graceful_order() {
    for id in THIS_ROUND {
        let s = spec(id);
        if !has_window_channel(&s) {
            continue;
        }
        let a = terminate_action(&s).expect("本轮声明的 terminate 动作");
        let ext = a.phrase_for("external");
        assert!(
            ext.contains("默认先请它自行退出") && ext.contains("宽限耗尽才强杀"),
            "{id}:有窗就该把「先礼后兵」的顺序说清:{ext}"
        );
    }
}

/// **非 external 态不许假装有目标**:其它态的话术只能做两件事 —— 说清这颗钮不归它管
/// (`这颗钮只针对…`),或指向刷新;且不许重复"先弹确认框"这条只有在场才走得通的流程。
#[test]
fn other_states_never_promise_a_target() {
    for id in all_compiled() {
        let s = spec(&id);
        let Some(a) = terminate_action(&s) else {
            continue;
        };
        for (state, text) in &a.title_for {
            if state == "external" {
                continue;
            }
            assert!(
                !text.contains("先弹确认框"),
                "{id} 的 {state} 档许诺了一条只有在场才成立的确认流程:{text}"
            );
            let honest = ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| text.contains(m));
            assert!(honest, "{id} 的 {state} 档既没说清宾语也没指向刷新:{text}");
        }
    }
    // 状态覆盖面只钉本轮三个(airsnip 那颗是上一轮的字面量,本轮不改它的文件):
    // 漏一档就会回落到 `ProofClass::phrase()` 的「已执行(后端同步回执)」= 什么都没做却像做了。
    for id in THIS_ROUND {
        let s = spec(id);
        let a = terminate_action(&s).expect("本轮声明的 terminate 动作");
        for state in [
            "running",
            "starting",
            "quitting",
            "stopped",
            "absent",
            "unconfirmed",
            "failed",
        ] {
            assert!(
                a.title_for.iter().any(|(k, _)| k == state),
                "{id} 的 terminate 缺「{state}」档话术(回落句会谎报已执行)"
            );
        }
    }
}

/// **谎报词表**:`Ok` 不等于成功 —— `stage == AlreadyGone` 是"它本来就已经退了"、
/// `survivors` 非空是"没杀干净"(两档各由 `host_view::terminate_receipt` 分述成中性/危险档)。
/// 所以声明面任何一档都不许出现下列词,否则那两句回执一出现,钮上的话就成了谎话。
#[test]
fn terminate_phrases_never_claim_success() {
    let forbidden = [
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ];
    for id in all_compiled() {
        let s = spec(&id);
        let Some(a) = terminate_action(&s) else {
            continue;
        };
        let rows = a
            .title_for
            .iter()
            .map(|(state, text)| (state.as_str(), text.as_str()))
            .chain(std::iter::once(("兜底(未列状态)", a.proof_class.phrase())));
        for (state, text) in rows {
            for word in forbidden {
                assert!(
                    !text.contains(word),
                    "{id} 的 terminate「{state}」档出现谎报词「{word}」:{text}"
                );
            }
        }
    }
}

/// MSIX 形态该不该有这颗钮是**独立问题**,本轮不替机主决定。nanazip 的 spec 注里那句
/// 「外部实例不可见、不分档——百工只看包注册快照…置 true 等于声明一条 hanxi 没有的判据」
/// 意味着:即使它接回编译,判据第 1 条仍要等机主决定是否让百工追踪激活进程
/// (MSIX 激活进程在作业圈与句柄体系外,hanxi 明确不追)。
/// 这里只钉**现状未被越权改动**:那份 spec 既没有 terminate 声明,也没有把 quirks 位补上。
#[test]
fn msix_question_is_recorded_as_open_not_decided() {
    let src = include_str!("../src/nanazip/spec.rs");
    assert!(
        !src.contains(TERMINATE_ID),
        "nanazip 的 spec 出现了 terminate 声明:本轮未在册、也未裁决,不该有"
    );
    // 只看 `quirks:` 那一行的赋值(注释里提到该位名是允许的)
    let quirks_line = src
        .lines()
        .find(|l| l.trim_start().starts_with("quirks:"))
        .expect("nanazip spec 应有 quirks 赋值行");
    assert!(
        !quirks_line.contains("EXTERNAL_INSTANCES"),
        "nanazip 刻意不置 EXTERNAL_INSTANCES(它的 quirks 注是给这条判据的实证);改它要机主点头,得 {quirks_line}"
    );
}

/// **真机探测段(只读)——默认不跑**:
/// `cargo test -p bg-modules --test terminate_action -- --ignored --nocapture`
///
/// 为什么 `#[ignore]`:副作用红线(档案 #32)**不许真结束机主正在使用的进程**,也不该在
/// 无人看守的默认跑里拉起进程。这里只做两件零杀伤的事:
/// 1. 自己复制、自己拉起 `%WINDIR%\System32\cmd.exe` 的**一份改名副本跑两遍**(同一 exe =
///    两个同名实例,正是"场上不止一个"的形状),**自己收掉**;
/// 2. 对其中一份调 `bg_process::terminate::probe`(**只读**),验证两条话术依赖的真机事实:
///    `image_path` 回显的是真路径(确认框那句"完整路径")、`top_windows == 0`
///    (无窗 CLI 的真实形状 ⇒ 默认档落 `ForcedNoWindow`,frpc 那句"没有窗口可投、当场强杀"
///    才有依据)、`siblings_with_same_name` 含另一份的 pid 且不含自身
///    (⇒ "另有同名实例、本次只结束你选中的那一个"那句有依据)。
///
/// **强杀段不在这里跑**:`crates/bg-app/tests/terminate_real.rs`(同样是自 spawn 自清的靶子,
/// 同样 `#[ignore]`)已覆盖 `probe → terminate_external` 的真机收口;确认框与三色回执分流由
/// `crates/bg-app/tests/ui_navigation.rs::terminate_scenarios` 用合成 `TargetInfo` 钉住。
/// 本用例**绝不允许**拿 `spec.process.exe` 枚举到的机主进程动手。
#[test]
#[ignore = "会拉起进程(自 spawn 的 cmd 改名副本,自收口,零触碰机主进程);跑法:cargo test -p bg-modules --test terminate_action -- --ignored --nocapture"]
#[cfg(windows)]
fn real_probe_confirms_the_no_window_and_sibling_claims() {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};

    /// 自 spawn 自清的靶子:**同一个**改名 exe 跑两遍 ⇒ 场上确实有两个同名实例。
    /// Drop 里 kill + wait + 删文件,任何断言失败都不会留下进程或垃圾(形制照
    /// `crates/bg-app/tests/terminate_real.rs` 的 `Target`,那份是别 crate 的私有脚手架)。
    struct Targets {
        path: PathBuf,
        children: Vec<Child>,
    }
    impl Targets {
        fn spawn(path: PathBuf) -> Self {
            // CREATE_NO_WINDOW:不闪黑框,机主桌面零可见变化
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let children = (0..2)
                .map(|i| {
                    Command::new(&path)
                        .args(["/c", "ping", "-n", "30", "127.0.0.1"])
                        .creation_flags(CREATE_NO_WINDOW)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .unwrap_or_else(|e| panic!("拉起靶子副本 {i} 失败:{e}"))
                })
                .collect();
            Self { path, children }
        }
        fn pids(&self) -> Vec<u32> {
            self.children.iter().map(|c| c.id()).collect()
        }
    }
    impl Drop for Targets {
        fn drop(&mut self) {
            for c in &mut self.children {
                let _ = c.kill();
                let _ = c.wait();
            }
            for _ in 0..50 {
                if std::fs::remove_file(&self.path).is_ok() || !self.path.exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }

    // 靶子基名是同名断言的依据(身份与同名列都按实际基名算,与模块 exe 名无关:
    // 这里要验的是引擎的**形状**,不是某个模块的进程名)
    let file_name = format!("bg_probe_{}.exe", std::process::id());
    let dst = std::env::temp_dir().join(&file_name);
    let src = PathBuf::from(std::env::var("WINDIR").expect("WINDIR")).join("System32\\cmd.exe");
    std::fs::copy(&src, &dst).expect("复制 cmd.exe 改名靶子");

    let targets = Targets::spawn(dst.clone());
    let pids = targets.pids();
    let (a_pid, b_pid) = (pids[0], pids[1]);

    let info = bg_process::terminate::probe(a_pid).expect("真机只读探测必须给出身份");
    println!(
        "probe: pid={} name={} path={:?} top_windows={} siblings={:?} descendants={} \
         presence={:?} denied={:?} killable={} notes={:?}",
        info.pid,
        info.name,
        info.image_path,
        info.top_windows,
        info.siblings_with_same_name,
        info.descendants.len(),
        info.presence,
        info.denied,
        info.killable(),
        info.identity_notes,
    );

    // ① 确认框回显的路径就是靶子自己的路径(身份是取来的,不是猜的)
    assert!(
        info.image_path
            .as_deref()
            .is_some_and(|p| p.eq_ignore_ascii_case(&dst.to_string_lossy())),
        "身份路径回显不符:实际 {:?} 期望 {:?}",
        info.image_path,
        dst
    );
    // 回显的进程名取基名(确认框第一行就是它,不能是快照里的别的串)
    assert_eq!(info.name, file_name, "身份回显的进程名应是靶子基名");
    // ② 无窗靶子的顶层窗数 = 0 ⇒ 引擎默认档必落 `ForcedNoWindow`
    assert_eq!(
        info.top_windows, 0,
        "改名 cmd 副本应无自有顶层窗(它正是 frpc 那句「没有窗口可投」的真机形状)"
    );
    // ③ 同名其它实例进令牌,且**不含自身**:确认框那句"另有 N 个"的依据
    assert!(
        info.siblings_with_same_name.contains(&b_pid),
        "另一份同名副本没被列进 siblings:「另有同名实例」那句失去依据,实际 {:?}",
        info.siblings_with_same_name
    );
    assert!(
        !info.siblings_with_same_name.contains(&a_pid),
        "siblings 是「除自身外」的同名实例,把自己算进去就把 N 报大了"
    );
    // ④ 全程只读:这里**没有**任何 `terminate_*` 调用,两个副本连同临时文件由 Drop 收掉
    drop(targets);
    assert!(!dst.exists(), "临时靶子没清干净:{}", dst.display());
}
