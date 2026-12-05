# 百工 · 数字单源(xtask facts 闸门的文档侧)

> 当前闸门仅比较下表与代码常量，不能证明模块清单准确或功能完成。源仓实际为53个业务身份，见 [现状基线](refactor/BASELINE.md)；旧规划锚点的正式同步由T00完成，本轮不改产品代码。

| key | 值 | 说明 |
|---|---|---|
| registry-planned | 55 | 沿用的旧规划锚点（bg-modules::REGISTRY_PLANNED），已知过期；不是源仓实际数、批准范围或完成数 |
| log-keep-files | 14 | 宿主日志保留档数上限（`bg_kernel::logging::KEEP_FILES`）；超了删最旧，按 (日期,分片) 排序，不看 mtime |
| log-max-file-bytes | 33554432 | 单个日志档上限（`MAX_FILE_BYTES` = 32 MiB）；满则同日切分片 |
| log-max-parts | 7 | 同日分片号上限（`MAX_PARTS`，即 `.1`…`.7`）；耗尽后**丢行并计数**，磁盘不会无限长 |
| log-max-line-bytes | 65536 | 单行落盘上限（`MAX_LINE_BYTES` = 64 KiB）；**先脱敏后截断**，截断留可见标记 |
| recent-max | 6 | 最近使用条数上限（`bg_app::settings::RECENT_MAX`）；对 hanxi `navGrouping.ts:76-98` 的 `recentRoutes` 同值 |
| nav-groups | 6 | 侧栏固定组数（`bg_modules::registry::GROUP_META`）；逐字对 hanxi `navigation.ts:15-21`，另有「其它」伪组不占这六格 |
| download-read-idle-secs | 15 | 下载单次读**空闲**上限秒数(`bg_artifact::fetch::DOWNLOAD_READ_IDLE_SECS`);2026-12-05 机主裁决 120→15,它同时是"卡死时点取消的最坏等待" |
| icon-stored | 4 | 图标入库轨的模块数（`bg_app::host_view::ICON_STORED`：frpc/airsnip/flclash/nanazip）；红线四家（openidea/rammap/recordly/heukms）永不进这张表 |
| mem-budget-mib | 120 | 空闲常驻工作集预算 MiB（`xtask::perf::MEM_BUDGET_MIB`，出处 README「常驻 ≤120 MB」与 D18）；`cargo xtask perf` 按它判，取 6×2s 采样的**最大值**，漂移只报告不判红。机主自己开着百工时这条会 SKIP（release 档共用互斥体），不假通过 |
| exe-budget-mib | 15 | 宿主 release exe 体积预算 MiB（`xtask::gate::EXE_BUDGET_MIB`，出处 D18 正式候选档与 README 首版目标）；`gate size` 按它判，release 产物不在就明说 SKIP 不假通过。2026-12-06 夜间批 13 后实测 12.13 MiB，余量 2.87 MiB |
| release-probe-releases | 100 | `cargo xtask release --check` 每轮只读对照的 GitHub release 条数上限（`xtask::release::RELEASES_PROBE`，即 API 的 `per_page`）；只读不发布，看的就是「最近这几条」的资产名与当前形制对不对得上，拉不满就明说只看了最近 100 条，不假装看全 |

