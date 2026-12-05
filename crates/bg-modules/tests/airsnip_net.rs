//! airsnip 真链验证(GitHub API → 挑资产 → 下载 zip → 摘要核 → 事务落位 → 锚点 exe 在场)。
//! 联网件:默认跳过;手动 `cargo test -p bg-artifact --release --test airsnip_net -- --ignored`。
//! 判据 = M1 "snipaste 全链"同款,拿 airsnip 先吃(用户钦点)。

#![cfg(windows)]

use bg_artifact::fetch;
use bg_artifact::spec::Source;
use bg_artifact::tree::Tree;

fn gh() -> Source {
    Source::Github {
        owner: "bd-dxg".into(),
        name: "airsnip".into(),
    }
}

#[test]
#[ignore = "联网件:cargo test -p bg-modules --release --test airsnip_net -- --ignored"]
fn airsnip_full_chain_from_github() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        // 1) 列表(API+镜像+缓存,降序)
        let list = fetch::releases(&gh()).await.expect("releases");
        assert!(!list.is_empty());
        println!(
            "LIST n={} latest={} pre={}",
            list.len(),
            list[0].version,
            list[0].pre_release
        );
        assert!(
            list[0].version.chars().next().unwrap().is_ascii_digit(),
            "tag 已剥 v 前缀"
        );

        // 2) 挑资产:引擎 pick(spec 的 glob + 版本闸)
        let latest = &list[0];
        let spec = bg_modules::airsnip::spec();
        let asset = spec
            .asset
            .pick(&latest.assets, &latest.version)
            .expect("pick 失败");
        println!(
            "ASSET {} sha={:?} browser={:?}",
            asset.name,
            asset.digest.as_deref().map(|s| &s[..19]),
            asset.browser.as_deref().map(|u| &u[..38.min(u.len())])
        );
        assert!(
            asset
                .digest
                .as_deref()
                .is_some_and(|d| d.starts_with("sha256:")),
            "GitHub digest 缺失(摘要双核之核一)"
        );

        // 3) 下载(镜像兜底;进度打头几条)
        let root = std::env::temp_dir().join(format!("bgnet_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let zip = root.join(&asset.name);
        let url = asset.browser.clone().unwrap_or_else(|| asset.url.clone());
        let mut shown = 0u32;
        // D33/B8 新签名:取消位 + 策略(联网件按生产默认档,预检留默认 = 无探针跳过)
        let cancel = bg_artifact::Cancel::new();
        let opts = fetch::DownloadOpts::default();
        fetch::download_blocking(
            &url,
            asset.digest.as_deref(),
            &zip,
            &cancel,
            &opts,
            |done, total| {
                if shown < 3 {
                    let t = if total == 0 {
                        "?".to_string()
                    } else {
                        total.to_string()
                    };
                    println!("PROGRESS {done}/{t}");
                    shown += 1;
                }
            },
        )
        .expect("download");
        println!("DOWNLOADED {} bytes", zip.metadata().unwrap().len());

        // 4) 事务落位(Tree::install:staging→锚点剥壳→rename→meta.json)
        let t = Tree::open(root.join("versions"), spec);
        let dest = t
            .install(
                &zip,
                &latest.version,
                asset.digest.as_deref(),
                &cancel,
                Default::default(),
            )
            .expect("install");
        let exe = dest.join(&spec.process.exe);
        assert!(exe.exists(), "锚点 exe 未落位");
        let head = std::fs::read(&exe).unwrap();
        assert_eq!(&head[..2], b"MZ", "锚点非 PE");
        let metas = t.list().unwrap();
        assert_eq!(metas[0].version, latest.version);
        println!(
            "INSTALLED exe={} meta版本={}",
            exe.display(),
            metas[0].version
        );

        let _ = std::fs::remove_dir_all(&root);
        println!("CHAIN-DONE version={}", latest.version);
    });
}
