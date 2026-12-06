//! `bg_win32::wsl` 的**离线判据闸**(表驱动,零系统调用)+ 真机只读实测。
//!
//! # 钉什么(逐条对任务书)
//! - 解码判别:无 BOM UTF-16LE(本机实测形)/ UTF-8 / 奇长/无 NUL 兜底——
//!   **不许照抄 wifi 的 BOM 判据**(wsl.exe 重定向无 BOM,实测字节钉死);
//! - `-l -v` 表格解析:本机原文样本 + 中文系统形 + 帮助文本(未装形态)零行 +
//!   结构双保险(表尾非 1/2 不是表行);
//! - 名单解析:NUL/换行双分隔(本机 `-q` 实测只带 CRLF,hanxi 双分隔兼容);
//! - 四件事四套话术:`installed/vacant/not-installed/unreadable` 四档 says 互不相同,
//!   各点名自己不是什么;启发降级必须自曝底细;
//! - 白名单字符闸:当场拒、拒语不回显载荷;
//! - **红线 3**:issued && !confirmed 的三档 says **字面不含**任何完成断言
//!   (已启动/已关闭/已停止/已终止/已到位);
//! - 真机段:只跑 `-l -v`/`-l -q`/`-l -q --running`(只读),档位如实打印不锁死本机形态;
//!   **启停不拿机主现有发行版做靶子**(任务书边界),本闸不真跑。
#![allow(dead_code)] // 启停/确认轮询等 cfg(windows) 通路今天刻意不真跑(红线:无自建靶子),
                     // 注册进 lib.rs 后它们是 pub API 不再报死码;测试 crate 里先按豁免形制放行。

// `pub mod wsl;`(bg-win32/src/lib.rs)归主会话代加(MODULES §6.5/任务书边界);
// 本闸照 bg-win32/tests/wifi.rs 的形制用 #[path] 把源文件编进测试 crate,
// 注册当天换成 `use bg_win32::wsl::{…}` 即可,判据一字不改。
#[path = "../src/wsl.rs"]
mod wsl;

use wsl::{
    classify_listing, decode_wsl_output, distro_arg_allowed, normalize, parse_lv, parse_quiet,
    state_says_running, ActionReceipt, Distro, ListOutcome, Listing, NO_DISTRO_MARKERS,
};

fn utf16le(s: &str) -> Vec<u8> {
    let mut v = Vec::new();
    for u in s.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

// ---------------------------------------------------------------------------
// 解码:本机实测形 + 兜底路径
// ---------------------------------------------------------------------------

#[test]
fn decodes_bomless_utf16le_machine_shape() {
    // 本机取证(2026-12-07):`wsl -l -v` 重定向 = 无 BOM UTF-16LE,
    // 首 12 字节 `20 00 20 00 4e 00 41 00 4d 00 45 00`。
    let raw =
        utf16le("  NAME      STATE           VERSION\r\n\r\n* Debian    Running         2\r\n");
    assert_eq!(
        &raw[0..12],
        &[0x20, 0, 0x20, 0, b'N', 0, b'A', 0, b'M', 0, b'E', 0]
    );
    let text = decode_wsl_output(&raw);
    assert!(
        text.contains("Debian"),
        "无 BOM UTF-16LE 必须解出原名:{text:?}"
    );
    assert!(!text.contains('\u{0}'), "解码后不许残留 NUL");
}

#[test]
fn decodes_utf8_and_edge_shapes() {
    // UTF-8 形(含 NUL 之外的多字节)。
    let utf8 = "* Ubuntu    已停止         2\r\n".as_bytes();
    assert!(decode_wsl_output(utf8).contains("已停止"));
    // 空缓冲 = 空串(交由 classify 走"读不出",不冒充名单)。
    assert_eq!(decode_wsl_output(b""), "");
    // 奇数长度含 NUL:不满足「偶长」判据 → 走 UTF-8 lossy,不 panic。
    let odd = [0x4eu8, 0x00, 0x41];
    let _ = decode_wsl_output(&odd);
    // BOM LE:FF FE + 内容(含 NUL 偶长 → UTF-16LE 剥 BOM)。
    let mut bom = vec![0xFFu8, 0xFE];
    bom.extend(utf16le("NAME"));
    assert_eq!(decode_wsl_output(&bom), "NAME");
}

#[test]
fn cjk_heavy_output_still_decodes_as_utf16() {
    // hanxi wslcli.go:56-58 的证伪实录:中文提示行 NUL 占比低,占比阈值法会误判——
    // 「含 NUL 且偶长」一条必须扛住。
    let zh = utf16le("未安装任何发行版。可通过运行 wsl.exe --install 来解决。");
    // 全 ASCII 位置在中文行里仍带 NUL → 判别为 UTF-16LE。
    let text = decode_wsl_output(&zh);
    assert!(
        text.contains("未安装任何发行版"),
        "CJK 行不得被误判成单字节:{text:?}"
    );
}

// ---------------------------------------------------------------------------
// -l -v 表格解析(样本 = 本机原文)
// ---------------------------------------------------------------------------

const LV_EN: &str = "NAME      STATE           VERSION\n\n* Debian    Running         2\n  Ubuntu    Stopped         2\n";
const LV_ZH: &str = "名称       状态           版本\n\n* Ubuntu    正在运行         2\n  Debian    已停止           1\n";
const LV_MULTIWORD: &str = "  Ubuntu 24.04 LTS    Running         2\n";
const LV_HELP_UNINSTALLED: &str = "版权所有 (c) Microsoft Corporation。保留所有权利。\n\n用法: wsl.exe [Argument] [Options...] [CommandLine]\n\n运行 Linux 二进制文件的参数:\n\n    --install [Distro] [Options...]\n        安装并将功能更新为最新...\n";

#[test]
fn lv_parses_machine_shape_verbatim() {
    let rows = parse_lv(LV_EN);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "Debian");
    assert_eq!(rows[0].state, "Running");
    assert_eq!(rows[0].version, "2");
    assert!(rows[0].default, "`*` 前缀必须落成默认位");
    assert_eq!(rows[1].name, "Ubuntu");
    assert!(!rows[1].default);
}

#[test]
fn lv_parses_zh_and_multiword_names() {
    let rows = parse_lv(LV_ZH);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].state, "正在运行");
    assert!(rows[0].default);
    // 单空格保留在列内:多词发行版名不得被折列。
    let rows = parse_lv(LV_MULTIWORD);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Ubuntu 24.04 LTS");
    assert_eq!(rows[0].state, "Running");
}

#[test]
fn lv_help_text_parses_to_zero_rows() {
    // 未装形态 = 帮助文本:表尾非 1/2 的行天然落空(hanxi 双保险),**不是**解析失败。
    assert!(parse_lv(LV_HELP_UNINSTALLED).is_empty());
}

#[test]
fn lv_rejects_malformed_structures() {
    // 表尾版本列不是 1/2 → 不是表行(帮助/漂移行防线)。
    assert!(parse_lv("Foo    Running    3\n").is_empty());
    // 只有一列 → 不成行。
    assert!(parse_lv("justname\n").is_empty());
    // 守卫串行:带 wsl.exe 的名字行不得进表。
    assert!(parse_lv("wsl.exe    Running    2\n").is_empty());
}

// ---------------------------------------------------------------------------
// -q 名单(NUL/换行双分隔)
// ---------------------------------------------------------------------------

#[test]
fn quiet_splits_on_nul_and_newline() {
    // 本机实测形(2026-12-07,`wsl -l -q` 重定向 = "Debian\r\n" UTF-16LE,无 NUL)。
    assert_eq!(parse_quiet("Debian\r\n"), vec!["Debian".to_string()]);
    // NUL 分隔形(hanxi distro.go:137-144 的跨版本口径)。
    assert_eq!(
        parse_quiet("Ubuntu\x00Debian\x00"),
        vec!["Ubuntu".to_string(), "Debian".to_string()]
    );
    // 混合 + 空段。
    assert_eq!(
        parse_quiet("\n A \x00\r\nB"),
        vec!["A".to_string(), "B".to_string()]
    );
    assert!(parse_quiet("").is_empty());
}

#[test]
fn state_heuristic_only_two_words() {
    assert!(state_says_running("Running"));
    assert!(state_says_running("running"));
    assert!(state_says_running("正在运行"));
    assert!(!state_says_running("Stopped"));
    assert!(!state_says_running("Stopping"));
    assert!(!state_says_running("已停止"));
}

// ---------------------------------------------------------------------------
// 字符闸(拒语不回显载荷在方言层,这里钉判定面)
// ---------------------------------------------------------------------------

#[test]
fn arg_gate_rejects_shapes_never_content() {
    assert!(!distro_arg_allowed(""));
    assert!(!distro_arg_allowed("   "));
    assert!(!distro_arg_allowed("a\nb"));
    assert!(!distro_arg_allowed("a\0b"));
    assert!(!distro_arg_allowed("a\tb"));
    assert!(!distro_arg_allowed("\u{7}x"));
    assert!(!distro_arg_allowed(&"x".repeat(257)));
    // 在册合法形:空格、点、连字符、CJK。
    assert!(distro_arg_allowed("Ubuntu 24.04 LTS"));
    assert!(distro_arg_allowed("Debian"));
    assert!(distro_arg_allowed("我的发行版"));
}

// ---------------------------------------------------------------------------
// classify_listing:三档证据 + 缺证据一律 Unreadable(红线 4 的引擎侧)
// ---------------------------------------------------------------------------

#[test]
fn classify_rows_win_over_everything() {
    let l = classify_listing(true, LV_EN);
    assert!(matches!(l, Listing::Distros(v) if v.len() == 2));
}

#[test]
fn classify_not_installed_needs_help_shape_and_install_hint() {
    // 确证没装:wsl.exe 以非零码吐帮助(--install + wsl.exe/Copyright 形状)。
    let l = classify_listing(false, LV_HELP_UNINSTALLED);
    assert!(matches!(l, Listing::NotInstalled));
    // 只有 --install 没有帮助形状、且非零码:证据不足 → 读不出,**不许**冒充"没装"。
    let l = classify_listing(false, "some --install mention without shape");
    assert!(matches!(l, Listing::Unreadable(_)));
}

#[test]
fn classify_vacant_needs_marker_or_zero_exit() {
    // 确证"已装零发行版":提示行标记在场(双语表逐条走通)。
    for m in NO_DISTRO_MARKERS {
        let l = classify_listing(true, m);
        assert!(matches!(l, Listing::NoDistro), "标记 {m} 必须落 NoDistro");
    }
    // exit 0 但什么标记都没有:不冒充 0 个,也不冒充没装。
    let l = classify_listing(true, "");
    assert!(matches!(l, Listing::Unreadable(_)));
    // 非零码 + 既无帮助形状又无提示标记:读不出。
    let l = classify_listing(false, "random failure text");
    assert!(matches!(l, Listing::Unreadable(_)));
}

#[test]
fn unreadable_detail_is_bounded_and_flat() {
    let huge = format!("x\n{}", "y\n".repeat(300));
    match classify_listing(true, &huge) {
        Listing::Unreadable(d) => {
            assert!(
                d.chars().count() <= 161,
                "detail 必须封顶:{}",
                d.chars().count()
            );
            assert!(!d.contains('\n'), "detail 必须单行化(日志面纪律)");
        }
        other => panic!("应落 Unreadable,实得 {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// normalize:名单证据优先,通道缺席回退必须留痕(四态不互折的归一层)
// ---------------------------------------------------------------------------

#[test]
fn running_set_is_the_only_truth_when_available() {
    let rows = parse_lv(LV_ZH); // 状态列"正在运行"/"已停止"(中文启发也能对上,这里测折叠序)
                                // 名单说 Debian 不在跑、Ubuntu 在跑 → 以名单为准,状态列文本必须让位。
    let out = normalize(&rows, Some(&["Ubuntu".to_string()]), None);
    assert!(out.iter().find(|d| d.name == "Ubuntu").unwrap().running);
    assert!(
        !out.iter().find(|d| d.name == "Debian").unwrap().running,
        "名单证据在场时,启发值不得覆盖名单"
    );
}

#[test]
fn heuristic_fallback_when_no_running_channel() {
    let rows = parse_lv(LV_EN);
    // 名单不可得 → 状态列启发(呈现层由此决定自曝底细)。
    let out = normalize(&rows, None, None);
    assert!(out.iter().find(|d| d.name == "Debian").unwrap().running);
    assert!(!out.iter().find(|d| d.name == "Ubuntu").unwrap().running);
    // 名单给**空**(读通、0 个在跑)≠ 读不出:全员必须停止,启发不得翻案。
    let out = normalize(&rows, Some(&[]), None);
    assert!(out.iter().all(|d| !d.running), "空名单是实证,不是缺证据");
}

#[test]
fn default_prefer_quiet_head_with_star_fallback() {
    let rows = parse_lv(LV_EN); // Debian 带 `*`
                                // -q 首行是 Ubuntu → 默认位翻到 Ubuntu(`*` 让位,hanxi distro.go:104-106 同序)。
    let out = normalize(
        &rows,
        None,
        Some(&["Ubuntu".to_string(), "Debian".to_string()]),
    );
    assert!(out.iter().find(|d| d.name == "Ubuntu").unwrap().is_default);
    assert!(!out.iter().find(|d| d.name == "Debian").unwrap().is_default);
    // -q 缺席 → 回退 `*`。
    let out = normalize(&rows, None, None);
    assert!(out.iter().find(|d| d.name == "Debian").unwrap().is_default);
}

// ---------------------------------------------------------------------------
// says 词表:四档互不折叠 + 降级自曝(红线 4)
// ---------------------------------------------------------------------------

#[test]
fn the_four_verdicts_never_collapse_into_each_other() {
    let rows: Vec<Distro> = normalize(&parse_lv(LV_EN), Some(&["Debian".to_string()]), None);
    let says = [
        ListOutcome::Installed(rows.clone(), true).says(),
        ListOutcome::Vacant.says(),
        ListOutcome::NotInstalled.says(),
        ListOutcome::Unreadable("x".into()).says(),
    ];
    // 互不相同。
    for i in 0..says.len() {
        for j in (i + 1)..says.len() {
            assert_ne!(says[i], says[j], "档位话术撞车:{i}={j}");
        }
    }
    // 每档点名自己不是什么(§0 头号禁句防线)。
    assert!(says[0].contains("名单"), "installed 必须点名判据来源");
    assert!(
        says[1].contains("不是没装") && says[1].contains("读不出"),
        "vacant 必须与两档分家"
    );
    assert!(
        says[2].contains("本机形态") && says[2].contains("不是查询失败"),
        "not-installed 不是失败"
    );
    assert!(says[3].contains("不等于没装"), "unreadable 绝不演成没装");
}

#[test]
fn heuristic_mode_says_so_out_loud() {
    let rows: Vec<Distro> = normalize(&parse_lv(LV_EN), None, None);
    // 名单通道不可得的降级必须自曝(不许悄悄演成名单实证)。
    let s = ListOutcome::Installed(rows.clone(), false).says();
    assert!(s.contains("启发"), "降级档必须点名启发来源:{s}");
    assert!(s.contains("--running"), "必须点名缺的是哪条通道:{s}");
    // 反向钉:实证档的话术不许出现"启发"字样(两态话术互不混写)。
    let s = ListOutcome::Installed(rows, true).says();
    assert!(!s.contains("启发"), "实证档不得自降:{s}");
}

// ---------------------------------------------------------------------------
// ActionReceipt:红线 3 的词表闸
// ---------------------------------------------------------------------------

/// issued=true && confirmed=false 的三档,任何"完成断言"词都不许出现在 says 里。
const COMPLETION_ASSERTIONS: &[&str] = &["已启动", "已关闭", "已停止", "已终止", "已到位"];

#[test]
fn unconfirmed_receipt_never_claims_closure() {
    for stage in ["issued_unconfirmed", "exec_failed", "run_timeout"] {
        let r = ActionReceipt {
            issued: true,
            confirmed: false,
            stage,
            detail: "d".into(),
        };
        let s = r.says();
        for bad in COMPLETION_ASSERTIONS {
            assert!(
                !s.contains(bad),
                "未确认档 {stage} 的 says 含完成断言\u{201c}{bad}\u{201d}:{s}"
            );
        }
        assert!(
            s.contains("已发出"),
            "红线 3:必须先说\u{201c}请求已发出\u{201d}:{s}"
        );
    }
}

#[test]
fn receipt_stages_are_pairwise_distinct_and_honest() {
    let mk = |stage: &'static str| {
        ActionReceipt {
            issued: !matches!(
                stage,
                "already_running"
                    | "already_stopped"
                    | "not_in_list"
                    | "name_rejected"
                    | "roster_unreadable"
            ),
            confirmed: matches!(
                stage,
                "confirmed_running" | "confirmed_stopped" | "already_running" | "already_stopped"
            ),
            stage,
            detail: String::new(),
        }
        .says()
    };
    let stages = [
        "already_running",
        "already_stopped",
        "confirmed_running",
        "confirmed_stopped",
        "issued_unconfirmed",
        "exec_failed",
        "run_timeout",
        "not_in_list",
        "name_rejected",
        "roster_unreadable",
    ];
    for (i, a) in stages.iter().enumerate() {
        for b in &stages[i + 1..] {
            assert_ne!(mk(a), mk(b), "{a} 与 {b} 的话术撞了");
        }
    }
    // "本来就在目标态"两档必须点名"没有发起任何请求"(红线 3 的反向:没做事别说得像做了)。
    assert!(mk("already_running").contains("没有发起"));
    assert!(mk("already_stopped").contains("没有发起"));
    // 名单两档绝不互折:拒发起的两条理由分文不同。
    assert!(mk("not_in_list").contains("名单"));
    assert!(mk("roster_unreadable").contains("fail-closed"));
    // 未登记档位走兜底句(不产第二套话术)。
    let u = ActionReceipt {
        issued: false,
        confirmed: false,
        stage: "made_up",
        detail: String::new(),
    }
    .says();
    assert!(u.contains("未登记词表"));
}

#[test]
fn confirmed_running_carries_the_idle_fallback_caveat() {
    // hanxi distro.go:441 的平台语义原注必须进话术:确认在场 ≠ 常亮运行。
    let s = ActionReceipt {
        issued: true,
        confirmed: true,
        stage: "confirmed_running",
        detail: String::new(),
    }
    .says();
    assert!(s.contains("回落"), "确认档必须讲清空闲回落的平台语义:{s}");
}

// ---------------------------------------------------------------------------
// 常量表自钉:命令面六条之外没有第七条(红线 1 的表形闸)
// ---------------------------------------------------------------------------

#[test]
fn command_surface_contains_only_list_and_start_stop() {
    let banned = [
        "--set-default",
        "--set-version",
        "--export",
        "--import",
        "--unregister",
        "--manage",
        "--mount",
        "--shutdown",
        "--install",
        "wsl.conf",
    ];
    for c in wsl::WSL_COMMANDS {
        for b in banned {
            assert!(!c.contains(b), "命令面表 {c} 混进了禁区动词 {b}");
        }
    }
    assert_eq!(
        wsl::WSL_COMMANDS.len(),
        5,
        "首片命令面恒五式(列表三路 + 启 + 停)"
    );
}

// ---------------------------------------------------------------------------
// 真机只读实测(零写、零启停;档位如实打印,不锁死本机形态)
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn real_machine_readonly_listing() {
    // 只读三命令走真路(任务书允许);启停不真跑——机主现有发行版不是靶子。
    let got = wsl::list_distros();
    match got {
        Ok(o) => {
            println!("verdict={} says={}", o.verdict(), o.says());
            for d in o.distros() {
                println!("row: {d}");
            }
            // 档位词必须落四键之一(取值域在这里钉死;真机形态不锁死断言)。
            assert!(
                ["installed", "vacant", "not-installed", "unreadable"].contains(&o.verdict()),
                "档位词越界:{}",
                o.verdict()
            );
        }
        Err(e) => {
            // Err 侧只许是执行故障原文(wsl.exe 不存在是"没装"最硬确证,原文上屏)。
            println!("spawn-side: {e}");
        }
    }
}
