//! 能力授权区(D57a ⓪-b)的装配口判据:屏上十一行与总闸那一行**必须说真话**。
//!
//! 为什么单独一个文件:这一组的价值全在"档位不可折叠"——把"没授权 / 授权档不可采信 /
//! 总闸关着"三件事说成一句"失败",机主就只能猜(§0 不许谎报)。这些判据吃临时目录,
//! **绝不碰真机的 `state/`**(那是机主的授权账,测试无权改)。
use bg_app::settings;
use std::path::{Path, PathBuf};

fn tmp(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("baigong-caps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("临时目录要能建");
    p
}

fn write(root: &Path, name: &str, body: &str) {
    std::fs::write(root.join(name), body).expect("临时文件要能写");
}

#[test]
fn rows_are_declaration_order_and_readonly_rows_have_no_button() {
    let root = tmp("order");
    let (rows, master) = settings::capability_rows(&root);
    // 十三档,顺序 = Capability::ALL(只读 → 出网 → 改本机 → 杀伤)
    assert_eq!(rows.len(), 13, "十三档一档不许少:{rows:?}");
    assert_eq!(
        rows.iter()
            .map(|r| r.key.unwrap_or("-").to_string())
            .collect::<Vec<_>>(),
        vec![
            "-",
            "-",
            "-",
            "-",
            "publicip",
            "portscan",
            "lan",
            "fileshare",
            "envcheck",
            // wsl 是**墓碑**:盘名保留(存量档不许连坐),但装配口把 key 置 None ⇒
            // 这一行在屏上"看得见、点不动"。它不许翻回有钮形状(那是一颗没人消费的钮,D63①)
            "-",
            "wsl_start",
            "wsl_stop",
            "portkill"
        ],
        "键序漂了就是屏上顺序漂了;新增一档必须在这里显式表态,不许静默插队"
    );
    for r in rows.iter().take(4) {
        assert!(
            r.key.is_none() && r.action.is_none(),
            "只读档不许有钮:{}",
            r.label
        );
        assert!(
            r.state.contains("只读"),
            "只读档要说清为什么没有钮,不许留空白:{}",
            r.state
        );
    }
    for r in &rows[4..] {
        if r.key.is_none() {
            // 唯一允许"有档无钮"的非只读形状 = 墓碑,且词表必须自曝拆给了谁
            assert!(
                r.label.contains("已拆"),
                "非只读档没钮只有一种合法情形(墓碑),词表必须自曝:{}",
                r.label
            );
            assert!(
                r.action.is_none(),
                "墓碑行永远不许长出钮(点它改的是一个零消费点的键):{}",
                r.label
            );
            continue;
        }
        assert!(r.action.is_some(), "有键的那几行必须给钮:{}", r.label);
        assert!(!r.label.is_empty());
    }
    // 墓碑也不许被 RPC/其它入口切:切换它 = 改一个不再被任何动词 check 的键
    let err = settings::toggle_capability(&root, "wsl").expect_err("墓碑键必须拒切换");
    assert!(
        err.contains("wsl_start") && err.contains("wsl_stop"),
        "拒语要点名拆出来的两枚,机主才知道该切哪两枚:{err}"
    );
    // 拆出来的两枚是真键:能切、切完回读得到自己的档
    for k in ["wsl_start", "wsl_stop"] {
        let back = settings::toggle_capability(&root, k).expect("两枚真键必须可切换");
        assert!(!back.is_empty(), "{k} 的回执话术为空");
    }
    // 默认态:文件不存在 ⇒ 总闸是"缺文件=默认关"这一档,不是坏档、也不是"开着"
    assert!(
        master.state.contains("文件不存在") && master.tone == 1,
        "缺文件要说成缺文件(tone=1),不许说成关(tone=2)或开:{}",
        master.state
    );
    assert!(
        rows[4..].iter().all(|r| !r.on),
        "默认全关是裁决,不是实现细节:任何一行亮着就是有人偷偷开了"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn granting_a_network_cap_opens_it_without_touching_the_master_gate() {
    let root = tmp("grant-net");
    let (rows, _) = settings::capability_rows(&root);
    let before = rows.iter().find(|r| r.key == Some("publicip")).unwrap();
    assert!(!before.on && before.action == Some("授权"));
    let state = settings::toggle_capability(&root, "publicip").expect("切换要成");
    assert!(state.contains("已放行"), "回执要说现在的档位,收到:{state}");
    let after = settings::capability_rows(&root)
        .0
        .into_iter()
        .find(|r| r.key == Some("publicip"))
        .unwrap();
    assert!(
        after.on && after.action == Some("撤权"),
        "钮面要说下一步做什么"
    );
    // 再点一次回到关(幂等性由回读保证,不是由"我点了什么"保证)
    let back = settings::toggle_capability(&root, "publicip").unwrap();
    assert!(back.contains("未授权"), "撤权后档位要说未授权,收到:{back}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn kill_tier_never_opens_while_the_master_gate_is_absent() {
    // 这是"总闸只读显示"那条裁决的机器面:键开了也不放行,而且屏上必须说清是谁拦的
    let root = tmp("kill-gate");
    settings::toggle_capability(&root, "portkill").unwrap();
    let rows = settings::capability_rows(&root).0;
    let r = rows.iter().find(|x| x.key == Some("portkill")).unwrap();
    assert!(!r.on, "总闸文件不存在时杀伤档不许亮");
    assert!(
        r.state.contains("杀伤总闸"),
        "必须点名是总闸拦的,不许折成一句未授权:{}",
        r.state
    );
    // 总闸开 + 键开 ⇒ 才放行
    write(
        &root,
        "destructive.json",
        "{\"version\":1,\"enabled\":true}",
    );
    let rows = settings::capability_rows(&root).0;
    let r = rows.iter().find(|x| x.key == Some("portkill")).unwrap();
    assert!(r.on, "两把闸齐开就该放行,拦在门外才是假话:{}", r.state);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn untrusted_grant_file_shows_its_own_truth_and_still_offers_a_way_out() {
    // 坏档必须现形(档案 #17 那一族:读不出就当没有),而且**钮还在** ——
    // 机主要能从坏档里走出来;但状态列必须把"为什么全关"说清。
    let root = tmp("untrusted");
    write(&root, "capabilities.json", "{ this is not json ");
    let (rows, _) = settings::capability_rows(&root);
    let r = rows.iter().find(|x| x.key == Some("portscan")).unwrap();
    assert!(!r.on);
    assert!(
        r.state.contains("不可采信"),
        "坏档要说不可采信,不许说未授权:{}",
        r.state
    );
    assert!(r.action.is_some(), "坏档时钮必须还在,否则机主没有出路");
    // 总闸同族:坏档是红档(tone=2),与"缺文件"(tone=1)分得开
    write(&root, "destructive.json", "not json at all");
    let master = settings::capability_rows(&root).1;
    assert_eq!(master.tone, 2, "总闸不可采信必须是红档:{}", master.state);
    assert!(master.state.contains("不可采信"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn toggling_a_readonly_capability_is_refused_and_writes_nothing() {
    let root = tmp("readonly-refuse");
    // 只读档天生无键:拒,而不是"改了一个不存在的东西"
    for key in ["sysinfo", "portkillquery", "", "nope"] {
        let e = settings::toggle_capability(&root, key).expect_err("这些都必须拒");
        assert!(e.contains("不是能力键"), "拒语要说清为什么,收到:{e}");
    }
    assert!(
        !root.join("capabilities.json").exists(),
        "拒手不许顺手把文件建出来(空文件会改变下一次读取的档位)"
    );
    let _ = std::fs::remove_dir_all(&root);
}
