//! 自建轨道取数通道接线集成测试(D57a,离线安全:只碰自己绑的端口)。
//!
//! 为什么单独立一个文件:`bg-modules/tests/portkill_spec.rs` 验的是**方言层的判据与形状**
//! (它拿的是假探针),本文件验的是**装配根那条真路** —— 真表能不能穿过投影件到达回执。
//! 两边不重复:一边挂了另一边不知道(档案 #12 那一族"接缝两侧各自绿")。
use std::sync::Arc;

use bg_app::bootstrap::{self, NettabProbe};
use bg_modules::portkill::{self, Engine};

/// 自己起的监听 = 唯一允许的靶子。**绝不**拿别人在用的端口当样本(那会读到机主的进程)。
fn self_bound_port() -> (u16, std::net::TcpListener) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("本机要能绑临时端口");
    let port = l.local_addr().expect("绑上了就该有地址").port();
    (port, l)
}

fn query(eng: &Engine, port: u16) -> serde_json::Value {
    portkill::reply(eng, "port.query", &serde_json::json!({ "port": port }))
        .expect("查询档的回执不该是错误(错误只留给\"四路全读不到\"那一档)")
}

#[test]
fn wired_probe_returns_real_table_not_the_unwired_receipt() {
    let (port, _keep) = self_bound_port();
    let eng = Engine::with(Arc::new(NettabProbe) as Arc<dyn portkill::PortProbe>);
    let v = query(&eng, port);
    assert_eq!(
        v["verdict"], "occupied",
        "自己正在监听 ⇒ 必须是 occupied;拿到 vacant 就是把读表失败演成\"没人占用\""
    );
    let rows = v["occupants"].as_array().expect("occupied 必须带行");
    let mine = std::process::id();
    assert!(
        rows.iter().any(|o| o["pid"] == mine),
        "本进程的 pid 必须在属主行里(实测行:{rows:?})"
    );
    assert!(
        v["says"].as_str().unwrap().contains("占用记录"),
        "话术必须来自 bg-win32 单源,不是适配层另写一句:{v}"
    );
    // 计划屏与敏感度屏不取数,但走同一个入口:接线态下也不许变成错误
    assert!(portkill::reply(&eng, "port.plan", &serde_json::json!({})).is_ok());
    assert!(portkill::reply(&eng, "port.sensitivity", &serde_json::json!({})).is_ok());
}

#[test]
fn unwired_receipt_is_still_reachable_after_wiring_exists() {
    // 接线态是**每条回执的字段**,不是全局开关的副作用:同一个方法,给 detached 引擎
    // 必须还是缺件回执(带施工单),给 wired 引擎才是真表。这条钉死"接上了就把没接的样子洗掉"。
    let (port, _keep) = self_bound_port();
    let v = query(&Engine::detached(), port);
    assert_eq!(v["verdict"], portkill::VERDICT_UNWIRED);
    assert!(
        v["missing"].is_array() && !v["missing"].as_array().unwrap().is_empty(),
        "缺件回执必须带缺什么,否则机主只知道没结果、不知道差哪一步"
    );
}

#[test]
fn assembly_root_injection_takes_effect_exactly_once() {
    // 启动路径上 `wire_native()` 的返回值是**可观测事实**(进启动日志 `native_wired`),
    // 所以它只能真说话:全部接缝第一次各生效一次,第二次全部回 0(OnceLock 不静默换引擎)。
    // 本文件是唯一调用者 ⇒ 无并发互踩。
    let root = std::env::temp_dir().join("baigong-native-wiring-test");
    let a = bootstrap::wire_native(&root);
    let b = bootstrap::wire_native(&root);
    assert_eq!(
        (a, b),
        (21, 0),
        "二十一枚接缝必须恰好各生效一次(查询 / 杀伤 / 闸目录 / 系统档案采集 / WiFi 枚举 / 环境探测 / \
         出口诊断 / 出口闸目录 / WSL 列表 / WSL 启停 / WSL 闸目录 / 局域网探测 / 局域网闸目录 / \
         局域网本机网段 / 端口扫描闸目录 / 端口扫描本机网段 / npm 执行件 / 执行闸目录 / \
         空间家底件 / 官网对照件 / markeron 信使件),\
         拿到 {a}/{b} —— 第二次还回非零就是静默换引擎,第一次回不满就是有接缝没接上"
    );
    assert!(
        portkill::has_probe(),
        "注入生效却没接线态 = set_probe 与 has_probe 读的不是同一位"
    );
    assert!(
        portkill::has_killer(),
        "杀伤接缝同理:set_killer 与 has_killer 必须读同一位(否则屏上'未接线'是假的)"
    );
    assert!(
        bg_modules::sysinfo::has_source(),
        "sysinfo 的采集接缝也一样:set_source 与 has_source 必须读同一位"
    );
    assert!(
        bg_modules::wifi::has_probe(),
        "wifi 的枚举接缝同理:set_probe 与 has_probe 必须读同一位"
    );
    assert!(
        bg_modules::publicip::has_probe() && bg_modules::publicip::has_gate(),
        "publicip 两枚(出网件 + 闸目录)必须同时接线:只接一枚 ⇒ 屏上能查但闸读不到状态"
    );
    assert!(
        bg_modules::envcheck::has_detect(),
        "envcheck 的探测接缝同理:set_detect 与 has_detect 必须读同一位"
    );
    assert!(
        bg_modules::wsl::has_source() && bg_modules::wsl::has_actions(),
        "wsl 两枚(列表件 + 启停件)必须同时接线:只接一枚 ⇒ 屏上列得出表但启停是假的缺件档"
    );
    assert!(
        bg_modules::portscan::has_gate(),
        "portscan 的闸目录必须接上:没接就恒回 `gate_unwired` fail-closed 档,\
         屏上永远扫不动——那是缺件,不是拒绝"
    );
    // 探测件**刻意不注入**:portscan 的取数就是方言层内建的 `std::net` 件(非 unsafe、非 WinAPI,
    // 不触 D60 那条被闸禁止的边)。这条断言钉的是"装配根没把内建件换成第二份实现";
    // 真要换(例如改走 WinIcmp 或加代理中继),必须连这条一起改并说明理由。
    assert!(
        !bg_modules::portscan::has_probe(),
        "portscan 的注入缝今天不许占用:内建 std::net 件恒在场,缺的只是授权"
    );
    assert!(
        bg_modules::markeron::has_messenger(),
        "markeron 的信使接缝必须真接上:没接上 `toggle_annotate` 就是缺件档,\
         接上了才轮到上游单实例协议去说话"
    );
    assert!(
        bg_modules::lan::has_probe(),
        "lan 的探测件同理:set_probe 与 has_probe 必须读同一位(未接线时屏上是缺件回执,\
         接线后必须换成真探测 —— 这一位读错就是拿缺件话术盖住真扫描)"
    );
    // 第三枚 DiskProbe 与第四枚 UpstreamProbe **都已接**（2026-12-07 批：六家官网口径逐字
    // 取证入库 ⇒ 注真解析件；未取证的家在端点表里就是没有，见下面第二条断言）。
    assert!(
        bg_modules::envcheck::has_disk(),
        "disk 接缝必须真接上:没接上屏上 `disk.usage` 走缺件档,家底那一列永远是空的"
    );
    assert!(
        bg_modules::envcheck::has_upstream(),
        "upstream 已逐家取证入库(六家 25 判据)，必须真接上:没接上屏上官网那一格永远走缺件档"
    );
    // 接的是**取证的六家**，不是"顺手把源注上"：端点表就是范围，未取证的家必须仍然为空。
    // （判据本体在 `bg-modules/tests/envcheck_upstream.rs::dispatch_refuses_sources_that_were_not_transcribed`，
    // 这里钉的是"装配根接的确实是这套表"，两边不重复也不互相顶掉。）
    for tool in ["git", "go", "node", "python", "dotnet", "java"] {
        assert!(
            !bg_modules::envcheck::upstream::plan(tool).is_empty(),
            "{tool} 已取证，端点表必须在册"
        );
    }
    for not_yet in ["npm", "pnpm", "omp", ""] {
        assert!(
            bg_modules::envcheck::upstream::plan(not_yet).is_empty(),
            "{not_yet} 未取证 ⇒ 端点表必须为空(不许被顺手接上)"
        );
    }

    // ── envcheck 装/升的执行件(D57b ⑩,2026-12-07 主会话接线)──
    use bg_modules::envcheck::exec::NpmExec as _;
    // 两条都是"接线本身"的事实;白名单闸与参数形状闸在 `bg-modules/tests/envcheck_spec.rs`
    // 已由子任务钉死,这里不抄第二份。
    assert!(
        bg_modules::envcheck::has_npm_exec(),
        "npm 执行件必须真接上:没接上屏上就是 unwired 缺件档"
    );
    // ① `npm_available()` 与**测试自己扫一遍 PATH** 的答案同值:屏上"缺 npm"那一档说的事,
    //    必须和这台机器的事实一致,不许两处各判一次各说一套(装配根的 `which_on_path` 与
    //    测试侧独立实现撞对,漂了就是当场红)
    let found = std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path).any(|dir| {
                !dir.as_os_str().is_empty()
                    && ["npm", "npm.exe", "npm.cmd", "npm.bat"]
                        .iter()
                        .any(|n| dir.join(n).is_file())
            })
        })
        .unwrap_or(false);
    assert_eq!(
        bg_app::bootstrap::EnvNpmRunner.npm_available(),
        found,
        "装配根的 npm 探测与 PATH 实扫不一致:屏上会指错方向"
    );
    // ② 可用性必须与 ① 一致:能探到就跑得回东西(这里只打 `--version`,一个字都不装);
    //    探不到就必须逐字是 hanxi `npmcmd.go:44` 那句 —— 缺件话术不许被折成"执行失败"或空 Ok
    match bg_app::bootstrap::EnvNpmRunner.run(&["--version"]) {
        Ok(text) => {
            assert!(found, "跑回了版本却探不到 npm:两档自相矛盾");
            assert!(
                !text.trim().is_empty(),
                "Ok 档给空串 = 把\"跑过\"演成\"跑成\""
            );
            // 尾 1200B 契约(npm --version 只有几十字节,这条钉的是"以后长输出也不整份上屏")
            assert!(text.len() <= 1200, "输出尾部预算没生效:{}", text.len());
        }
        Err(e) => {
            assert!(!found, "PATH 里有 npm 却报失败:{e}");
            assert_eq!(
                e, "未在 PATH 中找到 npm，请先安装 Node.js",
                "缺 npm 必须逐字用 hanxi `npmcmd.go:44` 那句,不许自造话术:{e}"
            );
        }
    }
}

/// envcheck 探测件的真机判据(**只读**:只跑 `<tool> --version` 一类自报版本,零写、零安装、零出网)。
#[test]
fn envcheck_detect_reports_four_states_without_collapsing() {
    use bg_modules::envcheck::{self, collect::Engine};
    let eng = Engine::with_detect(Arc::new(bootstrap::EnvDetectProbe));
    let v = envcheck::collect::reply(&eng, "tools.detect", &serde_json::json!({}))
        .expect("探测档的回执不该是错误");
    let tools = v["tools"].as_array().expect("必须带工具表");
    assert!(
        tools.len() >= 10,
        "十家工具一家不许少(拿到 {} 行)",
        tools.len()
    );
    let mut keys = std::collections::BTreeSet::new();
    for t in tools {
        // 键名跟着方言层走:`ToolView::to_json` 交的是 `status`(+ `statusLabel`)。
        // 判据若读一个不存在的键会拿到空串,那就成了"看着在断言、其实在比空值"。
        let k = t["status"].as_str().unwrap_or("");
        assert!(
            matches!(k, "installed" | "unreadable" | "missing" | "probe-failed"),
            "四态之外不许出现第三种说法,拿到:{k:?}"
        );
        keys.insert(k.to_string());
        // 装着的必须有版本号;没装的必须没有 —— 两边都不许用空串冒充
        if k == "installed" {
            assert!(
                !t["version"].as_str().unwrap_or("").is_empty(),
                "installed 却没有版本号:{t}"
            );
        }
        assert!(
            !t["statusLabel"].as_str().unwrap_or("").is_empty(),
            "每一档都要有一句人话(屏上不靠 hint 兜底):{t}"
        );
    }
    // 本机 git/go/node 之类至少有一家装着、一家没装:两档同时在场才算这条闸不是空转
    assert!(
        keys.len() >= 2,
        "本机不可能十家全同一种状态(拿到 {keys:?})—— 只测出一档说明判据空转"
    );
    // 未接线态仍然可达:探测件没注进来时必须回缺件清单,而不是空表
    let d = envcheck::collect::reply(&Engine::detached(), "tools.detect", &serde_json::json!({}))
        .expect("未接线是缺件回执,不是错误");
    assert!(
        d.to_string().contains("未接线") || d["missing"].is_array(),
        "缺件回执必须点名缺什么:{d}"
    );
}

/// wifi 取数件的真机判据(**只读**:只跑 `netsh wlan show ...`,零写、零改配置、零连路)。
///
/// 钉的是这一家最容易出事的那一条:**四态不许互折**。这台机器有没有无线网卡、
/// 有没有保存过配置、netsh 读不读得出,是三种不同的答案,屏上必须是三句话。
#[test]
fn wifi_probe_answers_with_one_of_the_four_states() {
    use bg_modules::wifi::{self, Engine};
    let eng = Engine::with(Arc::new(bootstrap::WifiProbeView) as Arc<dyn wifi::WifiProbe>);
    let v = wifi::reply(&eng, "wifi.query", &serde_json::json!({}))
        .expect("wifi.query 的回执不该是错误(错误只留给整条链坏了那一档)");
    let verdict = v["verdict"].as_str().unwrap_or("");
    assert!(
        matches!(verdict, "saved" | "vacant" | "no-interface" | "unreadable"),
        "四态之外不许出现第三种说法,拿到:{verdict:?}"
    );
    assert!(
        !v["says"].as_str().unwrap_or("").is_empty(),
        "每一态都必须带一句人话(单源在 bg-win32):{v}"
    );
    if verdict == "saved" {
        let rows = v["rows"].as_array().expect("saved 必须带行");
        assert!(!rows.is_empty(), "saved 却没有行 = 档位与数据自相矛盾");
        for r in rows {
            let tier = r["keyTier"].as_str().unwrap_or("");
            assert!(
                matches!(
                    tier,
                    "present" | "absent" | "protected" | "unreadable" | "refused"
                ),
                "密钥档位五档之外不许有说法,拿到:{tier:?}"
            );
            // 只有 present 才许带明文;其余档位带明文就是把"读不出"演成"读出来了"
            if tier != "present" {
                assert!(r["password"].is_null(), "{tier} 档不许带出明文密码:{r}");
            }
        }
    } else {
        assert_eq!(
            v["rows"].as_array().map(|a| a.len()).unwrap_or(0),
            0,
            "{verdict} 档还带行,就是把状态说错了"
        );
    }
    // 未接线态仍然可达:本家的裁决是**把缺件当错误上抛**(与 portkill/sysinfo 的
    // "Ok + 缺件回执"不同形制,是 wifi 方言层自己的选择,判据在 `wifi_spec.rs`)。
    // 这里跟着它断言:错误串必须点名"未接线"与缺什么,不许是一句空泛的失败。
    let e = wifi::reply(&Engine::detached(), "wifi.query", &serde_json::json!({}))
        .expect_err("未接线必须走错误通道(本家口径)");
    assert!(
        e.contains("未接线") && e.contains("query_profiles"),
        "拒语要说清缺的是哪件取数件,收到:{e}"
    );
    assert!(
        !e.contains(verdict),
        "缺件话术里不许混进真档位词:{e} vs {verdict}"
    );
}

/// sysinfo 装配根取数件的真机判据（**只读**：读注册表与 WinAPI，零写、零出网、零起进程）。
///
/// 钉的是「降级必须出声」这一族（档案 #17）：一格拿不到要带原因、原因要能上屏，
/// 结果表里**不许**出现空串或 null 冒充「读到了」。
#[test]
fn sysinfo_source_reports_with_no_silent_cells() {
    use bg_modules::sysinfo::collect::{self, Engine};
    let eng = Engine::with(Arc::new(bootstrap::Win32Source) as Arc<dyn collect::Source>);
    let v = collect::reply(
        &eng,
        "report.collect",
        &serde_json::json!({ "level": "full" }),
    )
    .expect("full 档的回执不该是错误");
    assert!(v.get("ok").is_none(), "成功回执不该带 ok:false 这一位：{v}");
    let sections = v["sections"].as_object().expect("结果表必须是对象");
    assert_eq!(
        sections.len(),
        8,
        "八段一段不许少（整段失败也要留一位 absent，不是从表里消失）"
    );
    let mut leaves = 0usize;
    let mut silent: Vec<String> = Vec::new();
    for (key, sec) in sections {
        let mut stack: Vec<(String, serde_json::Value)> = vec![(key.clone(), sec.clone())];
        while let Some((path, node)) = stack.pop() {
            match node {
                serde_json::Value::Object(map) => {
                    if let Some(a) = map.get("absent") {
                        leaves += 1;
                        // absent 必须带话：空串/缺键都算「没原因的拿不到」
                        if a.as_str().map(|s| s.trim().is_empty()).unwrap_or(true) {
                            silent.push(path);
                        }
                        continue;
                    }
                    for (k, val) in &map {
                        stack.push((format!("{path}.{k}"), val.clone()));
                    }
                }
                serde_json::Value::Array(items) => {
                    if items.is_empty() && path.ends_with("addresses") {
                        // 空数组只在这一族是合法事实（这个适配器没地址），
                        // 其余段的空数组由方言层判成失败并写进 errors，不会以空表出现
                        leaves += 1;
                        continue;
                    }
                    for (i, item) in items.iter().enumerate() {
                        stack.push((format!("{path}[{i}]"), item.clone()));
                    }
                }
                serde_json::Value::Null => silent.push(path),
                serde_json::Value::String(ref t) if t.is_empty() => silent.push(path),
                _ => leaves += 1,
            }
        }
    }
    assert!(
        silent.is_empty(),
        "这些格子既不是值也没有原因（空串或 null 冒充「读到了」）：{silent:?}"
    );
    assert!(leaves >= 20, "八段 full 档不可能只交出 {leaves} 格");
    // 采集时刻由后端给；0 意味着时钟坏到 1970 之前，那要单独说，不许当正常值
    assert!(v["collectedAtMs"].as_u64().unwrap_or(0) > 1_700_000_000_000);
}
