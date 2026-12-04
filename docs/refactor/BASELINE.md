# 百工重构现状基线与风险清单

> 版本：2026-12-03，规划交付快照。本文依据源码静态核查及仓内既有 spike 报告；本轮没有重新运行产品测试、联网安装或性能测量。历史报告中的 PASS 不代表当前整机验收通过。
> 主执行入口：[PLAN.md](PLAN.md)；功能范围：[MODULES.md](MODULES.md)；范围裁决：[DECISIONS.md](DECISIONS.md)。

## 1. 事实口径与证据顺序

1. 汉溪当前实现：旧仓 `internal/app/catalog.go`、各模块源码、`scripts/fixture/module_catalog.json`；旧仓路径为本仓同级 `../hanxi/`，非相对本文目录。
2. 百工当前实现：本仓源码和 Cargo 清单。注释、枚举变体、按钮、模块注册均不能单独证明功能完成。
3. 已执行验证：`spike/S1.md` 至 `spike/S5.md` 中记录的环境、命令、输出与限制。
4. 本轮建议：PLAN、MODULES、TASKS、ACCEPTANCE、DECISIONS 中明确标为建议或待决策的内容。
5. 早期 REFACTOR/ARCHITECTURE 与 spec-draft 为设计和事实材料；发生冲突时，先回源码，再更新本基线。不得把旧计划当成用户最新裁决。

旧仓业务目录生成表：**53 个业务模块**。具有 `version/` 的 **33 个**，具有 `instance/` 的 **31 个**。这些集合互相重叠，不得相加。EarTrumpet 无上述子目录但仍有外部软件包管理能力；frpc 同时含版本托管和自建业务。`modpath` 为辅助包，空 `omp/` 为遗留目录；OCR、VSCode 已移出当前目录表，不重新列为待迁移模块。依据：旧仓 `docs/FACTS.md` §一、§二及 `internal/app/catalog.go`。

百工 `REGISTRY_PLANNED = 55` 与 `docs/FACTS.md` 的 55 目前只是沿用的旧规划锚点，**不是当前源仓模块数，也不是已完成数量**。后续 T00 负责按批准范围同步代码与数字闸门，本轮只修正文档解释。

### 已确认的兼容约束

- 旧数据根为`hanxi.bind → 同级hanxidata/`；绑定重启生效且不搬家；APPDATA仅历史迁移来源。
- 源仓ADR-0004已接受明文便携并撤销DPAPI。frpc当前token、微信凭据、剪贴板/便签正文不受DPAPI保护；历史frpc的`dpapi:`值按失效清空并重填，不能承诺自动解密。百工虽然有DPAPI原语，也不构成改变这条裁决的依据。
- memo当前为`memo/<id>.md`的自定义frontmatter加原样正文，旧版为`state/memo.json`。原UI已是文本源编辑与Markdown子集预览，不存在已证实的富文本库转换需求。
- sysinfo源实现为注册表/WinAPI/标准库；softver当前只跟踪微信两代；envcheck的现有探测项不等于早期设想的Rust/WSL六线。
- MCP实际11工具、9有效授权键，读侧容忍OCR墓碑；普通授权与独立破坏性总闸分开。快照白名单不等于全量备份。逐项数据与外部副作用见[DATA_MIGRATION.md](DATA_MIGRATION.md)。

## 2. 百工已有内容与完成边界

| 能力 | 当前证据 | 当前可确认的边界 | 下一步 |
|---|---|---|---|
| workspace | `Cargo.toml`、`crates/*`、`ui/ui_lib`、`xtask` | 7 个 `bg-*` crate + UI crate + xtask，共 9 个 workspace 成员 | 保留边界，先修约束与实际实现差异 |
| 产品身份 | `bg-kernel/src/lib.rs::PRODUCT` | 身份常量已集中；旧根名仍写作 `hanxi` | 改迁移识别前先落实真实旧根与绑定规则 |
| 数据根 | `bg-kernel/src/dataroot.rs` | 仅当同级新根已存在才选便携，否则转 APPDATA；不读 `hanxi.bind` | T01；与汉溪当前“绑定→同级、禁止静默兜底”契约不等价 |
| JSON 存储 | `bg-kernel/src/jsonstore.rs` | 有临时文件与 rename、有读旧写新辅助函数 | 核验 Windows 覆盖、并发写、失败恢复；不是完整迁移向导 |
| 日志 | `bg-kernel/src/logging.rs` | tracing 初始化，release 单文件追加 | 缺旧仓强制脱敏、按日轮转与保留期等价面 |
| Win32 | `bg-win32/src/` | JobObject、进程、窗口、DPAPI、单实例、托盘等已有实现 | 每个业务入口仍需证明实际接线；不因文件存在认定全覆盖 |
| 下载 | `bg-artifact/src/fetch.rs` | GitHub / 通用站点源、缓存、镜像和摘要路径已有代码 | `Channels/None` 当前返回未接线；站点源不等于已支持 Everything 专用页；**无用户强制取消**：只有 `timeout_connect` + `timeout_read` 空闲档（fetch.rs:551,564-565），一旦开跑只能到完成或超时；UI 侧也没有取消钮（`version-table.slint`/`hosted-console.slint` 内 `cancel/取消` 零命中）。仓内现有两处 cancel 语义都**不是**下载取消：强杀确认框的"取消 = 身份票作废"（`bootstrap.rs:646-650`）、MSIX 包通道 lease（`packagecache.rs:299-311`，形状可抄）。见 D33 / T02 |
| 资产形态 | `bg-artifact/src/spec.rs`、`tree.rs`、`unpack.rs` | Spec 有多种枚举；Tree 主安装路径目前只接 ZIP | 裸 EXE、7z、MSI 管理提取、MSIX 部署、NSIS、RAR 按批准模块补齐 |
| 安装事务 | `bg-artifact/src/tree.rs`、`journal.rs` | staging、落位、meta、恢复已有基础 | 并发 journal、提交中断、路径来源和卸载运行中版本需专门验收；**"哪一步之后不可取消"尚未定义**（T02 表里已列"取消生效点和不可取消段"，但下载/解包段没有检查点，见 D33） |
| 进程守卫 | `bg-process/src/guard.rs` | 自有/外部分档、Job、探活、WM_COMMAND、退出宽限 | 参数/env、stdin/日志、不同信使、接力进程、退出政策尚不可一概宣称支持 |
| 信使编解码 | `bg-process/src/msghost.rs` | 两个函数仍为 `todo!("波0")` | T04；不得从 UI 暴露会 panic 的协议入口 |
| RPC | `bg-rpc/src/{envelope,router,flow}.rs` | 命令、事件、广播、有限环形缓冲已有 | 关联 ID、过期回执、广播落后与可靠终态需明确契约 |
| UI | `ui/ui_lib/slint/main.slint` | 首页与托管页、导航、搜索、确认弹层已有 | 根组件仍平铺页面态；单个字符串回调；设置页尚未成立 |
| UI 回调 | `bg-app/src/pump.rs::wire_commands` | 托管动作有路由；已有跨模块晚到事件隔离用例 | `settings` 目前映射为 SetTheme(System)，`confirm-ok` 映射 Quit；须按真实意图重接 |
| 平台派发 | `bg-app/src/bootstrap.rs::dispatch` | 目录/基础搜索/托管链已有；部分平台命令只回执 | 更新雷达只返回 queued；主题仅记录日志；OpenDataDir 未接线；Quit 回执不等于退出编排 |
| 模块注册 | `bg-modules/src/lib.rs` | 注册 AirSnip、frpc、OpenIDEA 三项 | 三项注册均不等于三个产品模块完成 |
| AirSnip | `airsnip/{mod,spec}.rs`、`tests/airsnip_net.rs`、`bg-process/tests/airsnip_real.rs` | 下载与 Guard 真链有测试载体；命令表已有 | 方言 `shot/pin/settings` 仍回 `ok:false`，完整 UI 命令须另验 |
| frpc | `frpc/mod.rs` | 有托管 Spec、方言方法骨架 | 项目列表为 `wired:false`，启停/日志为边界回执；项目业务未完成 |
| OpenIDEA | `openidea/{mod,spec}.rs` | Spec 和模块入口已有 | Channels 下载未接线；启动前 settings.toml 方言仍未落地 |
| 质量闸门 | `xtask/src/{main,gate}.rs` | gate / facts / fmt / clippy / test 命令存在 | `facts` 当前只校对旧规划数字；`contract`、`facts --check` 不属于现有命令 |

## 2.5 地基加项证据（2026-12-04 实测；决策见 DECISIONS.md §12 D34）

> 上面 §2 是 **2026-12-03 的规划交付快照**，其中若干行已被后续提交推翻，先订正再列加项（档案 #30 的病灶就是"闸跑在工作树上、结论却当仓库状态汇报"，本节的每条都是当场 grep 出来的，命令可复跑）。

### 2.5.1 §2 过期行订正（今日实证）

| §2 原行 | 原话 | 今日事实 |
|---|---|---|
| UI | 「根组件仍平铺页面态…设置页尚未成立」 | U1 已偿：`state.slint` 立 `enum Page` + `HostedState`/`SettingsState`，根属性 20 → 8；设置页真实存在（`views/settings-view.slint` + `Page::Settings`）。PLAN §2 已勾 |
| 平台派发 | 「更新雷达只返回 queued；主题仅记录日志；OpenDataDir 未接线；Quit 回执不等于退出编排」 | 四条全变：雷达真扫描 + 落账回灌 + 亮/灭/失败保持三态；主题真落盘 `state/app.json` 且启动恢复；`OpenDataDir` 走 `shell::open_path` 真打开、失败如实报错；**`Command::Quit` 已接真退出**（`Event::Quit` → 泵收循环 → `shutdown::orchestrate`），另有 `baigong --quit` 跨进程干净退出（提交 `38d3178`、`02e728c`） |
| 信使编解码 | 「两个函数仍为 `todo!("波0")`」 | 已改明确拒绝 + 用例 `unwired_messengers_refuse_instead_of_panicking`；确认零调用方 |
| 模块注册 | 「注册 AirSnip、frpc、OpenIDEA 三项」 | 运行时 `modules=4`（+ flclash）；nanazip 目录已写但**未注册** |
| AirSnip | 「方言 `shot/pin/settings` 仍回 `ok:false`」 | shot/settings 已接通并带复探判据（`WindowAppears`，D25 + 提交 `8a66381`/`eea639e`）；**pin 已从声明面撤下**（D28），能力留在方言台账 |

### 2.5.2 地基加项（实测零命中，附复跑判据）

| # | 缺项 | 实测证据（grep 零命中即缺） | 卡谁 | 量 |
|---|---|---|---|---|
| A1 | 安装器形态**消费通路**（MSI 提取 / NSIS 执行 / MSIX 部署 / 裸 EXE 复制） | **2026-12-04 更新**：MSIX 的**只读半条已通**（`bg-app/src/pkgchan.rs`:包注册查询/三态/激活/雷达，nanazip 已注册，`gate(dialect)` 黄线随方言拆文件消除）；**装、卸、删缓存仍零消费** —— `grep -rn "msiexec::\|nsis::\|apppackage::" crates/bg-app/src` 只命中 `pkgchan` 的 query/activate 两处，`install_with`/`uninstall`/`remove_cached` 无调用点 | keyviz/piclite/recordly/eartrumpet/translucenttb/rufus/mangodisk 的装卸；nanazip 的装卸 | 每种第一次 1.5–2.5 人日，之后同类每模块 0.5–1 |
| A2 | 提权通道 | `elevate.rs:10,16` 两条 `NotWired`（runas / 令牌查询） | 需管理员运行的工具；airsnip 已有 `ELEVATE` 怪癖位但只走特判话术 | 0.5 |
| A3 | **全局热键** | `grep -rn "RegisterHotKey\|hotkey" crates ui` 零命中（只有注释提上游 F1） | clipboard 浮层、quickmenu 轮盘、任何"不进主窗就触发" | 0.5–1 |
| A4 | COPYDATA / 命名管道信使 | `msghost.rs` 明确拒绝；`pipes.rs:16,23,30` 三条 `NotWired`；openidea 的协议声明与引擎注记**互相矛盾，未实证** | openidea/papertodo/piik | 每种 0.5–1 + 取证 0.5 |
| A5 | `Source::Channels` 多通道取列表 | `fetch.rs:189` 显式拒「暂无模块使用」 | openidea stable/nightly | 0.5 |
| A6 | 7z / RAR5 落位链 | `tree.rs:232-235` 两条显式拒（`unpack_rar5` 签名存在但 `_rar/_dest` 未用，unpack.rs:119） | heukms | 0.5–1 |
| A7 | 注册表读写 + 开机自启 | `registry.rs:15,21,27,76` 四条 `NotWired` | 自启开关、改注册表类工具 | 0.5 |
| B8 | 下载**取消 / 同址重试 / 断点续传 / 磁盘余量预检** | `fetch.rs` 只有 `timeout_connect`+`timeout_read`（:551,564-565）；`grep retry\|Range:` 零命中；`grep GetDiskFreeSpace` 零命中。**注意别误读**：镜像回退是有的（`ASSET_MIRRORS` :397-398 + 单测 :661），缺的是同址重试与中断 | 所有大包；D33 | 1–1.5 |
| B9 | **崩溃兜底** | `grep panic::set_hook\|catch_unwind` 零命中；发布版 GUI 子系统无控制台 → panic = 进程无声消失，日志可能一行都没有（档案 #16 已有"回调内 panic 挂死进程"实证） | 日用可信度 | 0.5 |
| B10 | 日志轮转 / 保留期 / 脱敏 | `logging.rs:3` 自陈「骨架期单文件」；`grep rotate\|脱敏\|redact` 零命中；hanxi 侧脱敏是强制项 | 日用（日志无限长） | 0.5–1 |
| B11 | 凭据存储口径 | `dpapi` 原语已实装但**无消费方**；旧仓 ADR-0004 已撤销 DPAPI（本文 §1 兼容约束） | frpc token、凭据类模块 | 0.5 |
| B12 | 系统通知面 | `grep ToastNotification\|NIF_INFO` 零命中；现在只有页内回执（`feedback.slint`），人不在窗口前就看不见结果 | 长任务（下载/安装/扫描） | 0.5 |
| C13 | 呈现层四件 | 见 DECISIONS D30/D31/D32 与本文下方 N8–N10/N4 记账 | 模块上到 8–10 个后不可用 | ~2 |
| C14 | **自身升级 + 版本可见面** | `crates/bg-app` **无 build.rs**、无 winresource → exe 无 VERSION_INFO；`CARGO_PKG_VERSION` 只出现在 HTTP UA（`fetch.rs:552,566`）；界面无版本号；无"检查百工自己有没有新版"代码路径 | 发布与升级自检（M4/T25） | 1 |
| C15 | 数据迁移向导 | `dataroot.rs` 只探测 `legacy` 并报告，搬家动作零实现（设计在 DATA_MIGRATION.md） | 从 hanxi 切换日用 | 1.5–2 |
| C16 | 正式安装包链 | 便携 zip 已能出（`target/dist/baigong-0.0.1-win-x64-portable.zip` + sha256），NSIS 与升级校验未做 | 对外发布 | 1 |
| C17 | MCP 无头服务 | 零实现（D7 默认后置） | AI 工作流 | 1.5–2 |

### 2.5.3 结论口径

- **只当 zip 工具台**：A/B 基本不用碰，加 B9 + B8（1.5 人日）即可放心日用。
- **要替代 hanxi 日用**：A 挑你要的形态 + B 全量 + C13/C15 ≈ **14–19 人日**，其中一半可跟着模块批次顺手做，不必单独停下来修地基。
- 建议顺序：**B9 → B8 → A1（挑 MSIX，NanaZip 代码已写完，接上就是白捡一个模块）→ A3 → 开模块批次 → B10/B11/B12 + C13 → C15/C16**。

## 3. 既有 spike 的证据级别

| 验证项 | 仓内记录 | 可以复用的结论 | 不能据此签收的部分 |
|---|---|---|---|
| S1 中文 IME | 待机主真机勾选 | 探针和用例已准备 | Windows 10/11 候选窗、组合输入、DPI 尚无完整签收 |
| S2 异形轮盘 | region 方案 PASS，屏面捕获有限制 | Win32 圆形区域、置顶、无边框和命中有报告 | 真实右键钩子、拖拽让位、混合 DPI、屏幕残影仍需人工场景 |
| S3 RAR5 | 单份真实包 PASS | 该样本可由试验库读取与解包 | 产品依赖未接线；不能外推所有 RAR、路径策略或许可证结论 |
| S4 JobObject | 真实进程树 PASS | 挂 Job 后父孙进程在关闭时结束 | 所有上游、提权、重启交接、允许驻留策略不在这个用例内 |
| S5 流控 | 纯 Rust 传输面 PASS | 有限缓冲与泵耗时已有记录 | 报告明确未接真实 Slint 渲染，不能声称 UI 不掉帧已通过 |

## 4. 优先风险登记

严重度：P0 = 数据/进程归属/关键契约错误，阻断相关能力交付；P1 = 用户功能闭环缺失；P2 = 可后置体验。以下是静态发现或待验证风险，不冒充本轮复现结果。

| ID | 级别 | 事实或风险 | 后果 | 责任任务 |
|---|---|---|---|---|
| R01 | P0 | 旧根识别 `hanxi` 与真实 `hanxidata` / `hanxi.bind` 不一致 | 误判无数据、产生第二数据之家 | T01、T24 |
| R02 | P0 | journal.finish 按枚举 discriminant 批量移除同类条目，无操作唯一标识 | 同类并发事务可能互相销账 | T02、T03 |
| R03 | P0 | 安装派发可并发；临时目录、目标与 journal 协调契约尚未完整建立 | 同模块重复安装或跨模块同名资产冲突 | T02、T03 |
| R04 | P0 | 外部实例、共享用户数据、接力启动器行为不同 | 误杀用户实例、状态误判或配置损坏 | T04、T05、T12、T20 |
| R05 | P0 | 旧仓日志强制脱敏在百工尚无等价证明 | frpc token、SSH 密码或剪贴板敏感内容进入日志 | T01、T15、T17 |
| R06 | P1 | 枚举声明被误当安装能力已实现 | 模块“接好 Spec”后安装直接失败 | T03、T10、T11、T13 |
| R07 | P1 | 回执缺明确请求关联；队满目前仅告警，广播落后被转为 None | 按钮长期忙、回执乱序或终态丢失 | T02、T06 |
| R08 | P1 | 设置/确认 UI 与派发语义尚不匹配 | 按钮无效或执行错误意图 | T06、T07 |
| R09 | P1 | 更新雷达当前仅 queued 回执，默认 update_check 返回 None | 表面有入口而无真实更新检测 | T08 |
| R10 | P1 | 无运行中卸载、版本切换与 Guard 绑定的完整约束 | 运行 EXE 被删、切版后仍绑定旧路径 | T03、T05 |
| R11 | P1 | 将 MSIX、MSI 提取、NSIS 安装统一叫“解包” | 系统注册/用户自装副本/卸载语义丢失 | T10、T11、T12 |
| R12 | P1 | 迁移与打包曾被排到全部功能之后 | 已能运行但不能安全接替汉溪 | T24 必须早于日用切换 |
| R13 | P1 | 旧文档有 55/35、过时波次及 Snipaste 目标 | 模型按不同范围实施或验收 | T00，本轮文档已订正 |
| R14 | P1 | 首版宿主无 WebView 不代表被托管软件无 WebView | 性能目标和运行时声明失真 | T25、D18、D19 |
| R15 | P2 | 300 行闸门只查 mod.rs，不能证明模块复杂度低 | 拆文件绕闸、错误压缩业务设计 | T00：按职责审查，禁止为过闸堆进单文件或隐藏实现 |

## 5. 本轮交付的验证边界

本轮交付是计划与决策材料。完成条件为：53 个源模块均有去向，已裁决事项被保留；每个执行任务有前置、文件边界、可观察验收；文档相对链接、任务/验收引用和模块清单进行机械核对。没有产品行为改动，因此不把运行 cargo 全套或重跑已有用户观测作为本轮签收条件。

后续实施者必须重新记录自己执行过的命令、退出码、截图与跳过项；不得引用本计划文字代替执行证据。

