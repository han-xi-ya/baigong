//! D33 端到端取消冒烟(**联网件**):装配根命令 → 取消位 → 引擎检查点 → 回执档位 → 零残留。
//!
//! 为什么是"发出安装后立刻取消"而不是"等第一条进度再掐":
//! 进度事件走 `Router::emit_buffered` 的环形批,投递由 UI 的 16ms 泵驱动(`pump.rs:1540`);
//! 这件不跑 UI 泵,实测两轮"45s 内一条进度都没到过订阅端、而安装回执 2.5s 就到了"——
//! 也就是说**这条通道在裸测试里不可观测**(在真应用里由泵驱动,是另一回事)。拿一个测不到的
//! 信号当门闩,验的就不是"中途取消"而是"测试跑没跑起来"。所以改成打**第一个检查点**
//! (`fetch::download_with` 的 `cancel.check()` 在预检之前、开链之前):它同样必须穿过
//! 装配根的登记表 → `Cancel` → 引擎 → `Error::Cancelled` → 话术档位 → 零残留整条链,
//! 而"块边界取消"由 `bg-artifact` 那 24 条离线闸(带变异测试)钉死。
//!
//! 隔离:versions_root / data_root / state_root 全在临时目录,**绝不碰机主的 `versions/`**。

#![cfg(windows)]

use std::sync::{Arc, Mutex};

use bg_app::{bootstrap, installctl, Core};
use bg_rpc::{Command, Event, HostedCommand, Router};

#[test]
#[ignore = "联网件:真发一次安装请求并立刻取消(cargo test -p bg-app --test install_cancel_net -- --ignored)"]
fn cancel_lands_on_the_running_request_and_leaves_nothing() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _rx) = Router::new(64);
    let tag = format!("bgcancel_net_{}", std::process::id());
    let versions = std::env::temp_dir().join(&tag);
    let core = Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: router.clone(),
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: versions.join("versions"),
        data_root: versions.join("data"),
        state_root: versions.join("state"),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    let mut sub = router.subscribe();

    rt.block_on(async {
        let req = 4242u64;
        // 1. 真开一单安装 —— **必须 spawn,不能 await**:`bootstrap::dispatch` 就是处理器
        //    本身,await 它等于等安装跑完再发取消,那验的就不是"在跑时取消"了。
        {
            let core = core.clone();
            let handle = core.runtime.handle().clone();
            handle.spawn(async move {
                bootstrap::dispatch(
                    &core,
                    Command::Hosted {
                        request_id: req,
                        module: "airsnip".into(),
                        call: HostedCommand::Install { version: None },
                    },
                )
                .await;
            });
        }
        // 2. 等这一单**登记上**再取消(不等就有竞态:任务还没跑到 `begin` 就发取消,
        //    命令面会如实回"没有在跑的安装" —— 那是对的行为,但不是本件要验的路径)。
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !installctl::has("airsnip") && std::time::Instant::now() < until {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert!(
            installctl::has("airsnip"),
            "10s 内这一单没进登记表:安装链根本没开跑(网络?派发?)"
        );
        bootstrap::dispatch(
            &core,
            Command::CancelInstall {
                module: "airsnip".into(),
            },
        )
        .await;
        // 取消命令的回执(channel = `cancel:airsnip`)也必须到,否则"按钮打空"没人知道
        let mut ack = None;
        // 3. 收终态回执:必须是**取消档**,不是"下载失败"
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
        let error = loop {
            router.pump();
            if let Some(ev) = sub.try_recv() {
                match ev {
                    Event::Reply { channel, json } if channel == "cancel:airsnip" => {
                        ack = Some(json);
                    }
                    Event::HostedReply {
                        request_id, reply, ..
                    } if request_id == req => {
                        break reply
                            .0
                            .get("error")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                    }
                    _ => {}
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "90s 内没等到终态回执(取消位没生效?回执链断了?)"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        };
        println!("取消命令回执:{ack:?}");
        println!("终态回执:{error}");
        assert!(
            ack.as_deref().is_some_and(|j| j.contains("cancelling")),
            "取消命令必须得到「已登记取消」的回执,得 = {ack:?}"
        );
        assert!(
            error.starts_with(bg_artifact::Error::CANCELLED_PREFIX),
            "取消的回执落错了档(应是取消档,不能报成故障): {error}"
        );
    });

    // 4. 零残留:下载目录空、模块目录没有半成品版本目录、journal 不留未提交事务
    let downloads = versions.join("versions/.downloads");
    let left: Vec<String> = std::fs::read_dir(&downloads)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(left.is_empty(), "取消后 .downloads 还有货: {left:?}");

    let module_dir = versions.join("versions/airsnip");
    if module_dir.exists() {
        let dirs: Vec<String> = std::fs::read_dir(&module_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            dirs.iter()
                .all(|d| !d.contains("staging") && !d.contains(".tmp")),
            "取消后模块目录留了半成品: {dirs:?}"
        );
    }
    let journal = versions.join("versions/journal.json");
    if journal.exists() {
        let raw = std::fs::read_to_string(&journal).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let ops = v
            .get("ops")
            .and_then(|o| o.as_array())
            .cloned()
            .unwrap_or_default();
        assert!(ops.is_empty(), "取消后 journal 还挂着未提交事务: {raw}");
    }
    // 5. 登记表摘牌(Ticket 的 Drop):没摘就等于下一单的取消会打到这一位上
    assert!(
        !installctl::has("airsnip"),
        "在跑登记没摘牌 = 下一单会被误伤"
    );
    let _ = std::fs::remove_dir_all(&versions);
}
