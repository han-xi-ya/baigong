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
| A1 | 安装器形态**消费通路**（**2026-12-06 MSI / NSIS / 裸 EXE 三条已接线，见 §2.5.12；只剩 MSIX 装卸待 D35 批准**） | **2026-12-04 更新**：MSIX 的**只读半条已通**（`bg-app/src/pkgchan.rs`:包注册查询/三态/激活/雷达，nanazip 已注册，`gate(dialect)` 黄线随方言拆文件消除）；**装、卸、删缓存仍零消费** —— `grep -rn "msiexec::\|nsis::\|apppackage::" crates/bg-app/src` 只命中 `pkgchan` 的 query/activate 两处，`install_with`/`uninstall`/`remove_cached` 无调用点 | keyviz/piclite/recordly/eartrumpet/translucenttb/rufus/mangodisk 的装卸；nanazip 的装卸 | 每种第一次 1.5–2.5 人日，之后同类每模块 0.5–1 |
| A2 | 提权通道（**2026-12-05 原语已实装，装配根零消费点**，见 §2.5.5 与下方口径补注） | 原实测：`elevate.rs:10,16` 两条 `NotWired`（runas / 令牌查询） | 需管理员运行的工具；airsnip 已有 `ELEVATE` 怪癖位但只走特判话术 | 0.5 |
| A3 | **全局热键**（**2026-12-05 原语已实装，装配根零消费点**，见 §2.5.4 与下方口径补注） | 原实测：`grep -rn "RegisterHotKey\|hotkey" crates ui` 零命中（只有注释提上游 F1） | clipboard 浮层、quickmenu 轮盘、任何"不进主窗就触发" | 0.5–1 |
| A4 | COPYDATA / 命名管道信使（**2026-12-05 取证完成 + quicklook 客户端原语已实装，装配根零消费点**，见 §2.5.10 与 DECISIONS D46） | 原实测：`msghost.rs` 明确拒绝；`pipes.rs` 三条 `NotWired`；openidea 声明与引擎注记互相矛盾。现：取证定案（三家两类），`pipes.rs` 客户端 `send_line`/`current_user_sid`/`quicklook_quit`/`quicklook_reload` 已实现并自环验通；`PipeServer` 仍 `NotWired`（无人要百工当服务端）；COPYDATA 编解码仍显式拒（没有任何模块需要百工自己拼帧） | quicklook 优雅退出/重载（模块本身仍未获准接入）；papertodo 走 `SecondInstance`+argv，不在本行 | 原估每种 0.5–1 + 取证 0.5 → 取证已花掉；papertodo 剩 argv 词表设计 |
| A5 | `Source::Channels` 多通道取列表 | `fetch.rs:189` 显式拒「暂无模块使用」 | openidea stable/nightly | 0.5 |
| A6 | 7z / RAR5 落位链 | `tree.rs:232-235` 两条显式拒（`unpack_rar5` 签名存在但 `_rar/_dest` 未用，unpack.rs:119） | heukms | 0.5–1 |
| A7 | 注册表读写 + 开机自启（**2026-12-05 已实施**，见 §2.5.5） | 原实测：`registry.rs:15,21,27,76` 四条 `NotWired` | 自启开关、改注册表类工具 | 0.5 |
| B8 | 下载**取消 / 同址重试 / 断点续传 / 磁盘余量预检**（**2026-12-05 已实施**；断点续传 **2026-12-06 补齐，见 §2.5.12**） | 原实测：`fetch.rs` 只有 `timeout_connect`+`timeout_read`（:551,564-565）；`grep retry\|Range:` 零命中；`grep GetDiskFreeSpace` 零命中。**注意别误读**：镜像回退是有的（`ASSET_MIRRORS` :397-398 + 单测 :661），缺的是同址重试与中断 | 所有大包；D33 | 1–1.5 |
| B9 | **崩溃兜底**（**2026-12-05 已实施**，见 §2.5.4） | 原实测：`grep panic::set_hook\|catch_unwind` 零命中；发布版 GUI 子系统无控制台 → panic = 进程无声消失，日志可能一行都没有（档案 #16 已有"回调内 panic 挂死进程"实证） | 日用可信度 | 0.5 |
| B10 | 日志轮转 / 保留期 / 脱敏（**2026-12-05 已实施**，见 §2.5.4） | 原实测：`logging.rs:3` 自陈「骨架期单文件」；`grep rotate\|脱敏\|redact` 零命中；hanxi 侧脱敏是强制项 | 日用（日志无限长） | 0.5–1 |
| B11 | 凭据存储口径（**2026-12-05 定案：明文便携，不引入机器绑定**，见 DECISIONS D48③） | 原实测：`dpapi` 原语已实装但**无消费方**；旧仓 ADR-0004 已撤销 DPAPI。现口径写进 `dpapi.rs` 头注（历史件，不是待接能力） | frpc token、凭据类模块 | 0（已裁，无需实现） |
| B12 | 系统通知面（**2026-12-05 已实施**，见 §2.5.4） | 原实测：`grep ToastNotification\|NIF_INFO` 零命中；现在只有页内回执（`feedback.slint`），人不在窗口前就看不见结果 | 长任务（下载/安装/扫描） | 0.5 |
| C13 | 呈现层四件（**2026-12-05 已实施，本行 2026-12-06 销账**） | 原记账：DECISIONS D30/D31/D32 与 N8–N10/N4。现落地实测：`registry.rs` 有 `GROUP_META`（两层导航 N8）与 `description`（悬停说明 N10）、`main.slint`/`state.slint` 有 `NavTip`、`settings.rs` 有 `recent_modules`（最近使用 N4）、`assets/apps/` 入库 4 张真 PNG（真图标 N9） | 模块上到 8–10 个后不可用 | **0**；剩两条尾巴另计：N10 气泡真机目测、N4 数字键 1–9 注入自动化（合 ~0.2） |
| C14 | **自身升级 + 版本可见面**（**2026-12-05 已实施**，见 §2.5.6） | 原实测：`crates/bg-app` **无 build.rs**、无 winresource → exe 无 VERSION_INFO；`CARGO_PKG_VERSION` 只出现在 HTTP UA（`fetch.rs:552,566`）；界面无版本号；无"检查百工自己有没有新版"代码路径 | 发布与升级自检（M4/T25） | 1 |
| C15 | 数据迁移向导 | `dataroot.rs` 只探测 `legacy` 并报告，搬家动作零实现（设计在 DATA_MIGRATION.md） | 从 hanxi 切换日用 | 1.5–2 |
| C16 | 正式安装包链 | 便携 zip 已能出（`target/dist/baigong-0.0.1-win-x64-portable.zip` + sha256），NSIS 与升级校验未做 | 对外发布 | 1 |
| C17 | MCP 无头服务 | 零实现（D7 默认后置） | AI 工作流 | 1.5–2 |

**口径补注（2026-12-06 实测，防"已实施"被读成"能用"）**：A2 / A3 / A4 三行的"已实施"只到**原语**为止 —— 装配根消费点实测为零：`grep -rn "hotkey::|elevate::|pipes::|msghost::" crates/bg-app/src` 四类各 **0 处**命中（bg-win32 自己的单测/集成测试不算消费方）。接线要等首个真需要它的模块获准（提权 = 要管理员跑的工具；热键 = clipboard 浮层 / quickmenu 轮盘；管道 = quicklook 本身）。对照三行是**真接通**的：A7 注册表 7 处、B12 通知 10 处、包渠道 9 处。**这条补注的来历**：机主问"还剩多少账"时，我按这些行回答过"A2/A3/A4 已完" —— 那不算错，但也不算对上，差的就是没把"有没有人用它"一起说。与档案 #28（把"写了"当"能用"）同族；复核口径本身踩的坑记在踩坑档案 **#39**（按模块名数消费点会漏走 `pub use` 再导出的调用点，`jobobject` 差点被误判成缺口）。

**复核口径要用符号名，不要用模块名**（本条补注自己差点造的假案）：按 `jobobject::` 数消费点会得到 0，看起来像"Job Object 兜底没接"—— 实际 `bg-win32/src/lib.rs:56` 把 `Job` 再导出了，产品侧走的是 `Job::create_kill_on_close`（实测 **2 处**，在 `bg-process/src/guard.rs:398` 的 `CREATE_SUSPENDED → assign → resume` 那条 S4 流程里，真接了）。换成符号名复核，上面四类的零才算数：`run_elevated` / `is_elevated` / `HotkeySpec` / `hotkey::spawn_in` / `send_line` / `quicklook_pipe_name` 产品侧各 **0 处**。
### 2.5.3 结论口径

- **只当 zip 工具台**：A/B 基本不用碰，加 B9 + B8（1.5 人日）即可放心日用。
- **要替代 hanxi 日用**：A 挑你要的形态 + B 全量 + C13/C15 ≈ **14–19 人日**，其中一半可跟着模块批次顺手做，不必单独停下来修地基。
- 建议顺序：**B9 → B8 → A1（挑 MSIX，NanaZip 代码已写完，接上就是白捡一个模块）→ A3 → 开模块批次 → B10/B11/B12 + C13 → C15/C16**。

### 2.5.4 2026-12-05 夜间批 1 · D33 + B8/B9/B10/B12 + A3 原语（A 波三个子任务 + 主会话接线）

> 派工形态：5 个子任务封顶（A 波 3 + B 波 2），装配根接线与记账收归主会话。本节只写**已落地并有离线闸**的部分；真机项单列，不许拿离线绿充真机绿。

| 项 | 落点 | 新增离线闸 | 仍欠 |
|---|---|---|---|
| B9 崩溃兜底 | `bg-kernel/src/logging.rs`：`panic_payload_text`/`panic_report`/`install_panic_hook`；钩子在 `bg-app/src/main.rs:18` 作**第一句**装 | `bg-kernel/tests/stability_floor.rs` 10 条（四类载荷、一行折叠、真落盘、**钩子绝不等待**、release 专属 init 接线） | release `panic="abort"` 下不可恢复（实测退出码 `0xC0000409`，现场能落档但进程照收）；改 `unwind` 需机主裁决 |
| B10 轮转/脱敏 | 同上：档名 `app-YYYY-MM-DD.log`、同日分片 `.1…7`、`KEEP_FILES=14`、`MAX_FILE_BYTES=32MiB`、超限**丢行并计数**；`redact_line`/`sanitize_line`（脱敏→截断固定先序） | 同一文件内：跨日轮转删最旧、上限守恒（盘上行数 + dropped == 投入行数）、假密钥读回落盘文件断言不存在 | 磁盘硬顶 14×32 MiB=448 MiB（旧口径无限长）；脱敏名单含 `key`/`auth`，配置 dump 会连带打码 |
| B10 时区 | `bg-win32/src/time.rs` 新口 `local_offset_min()`（`GetDynamicTimeZoneInformation` 一次，缓存）；`main.rs` 在 `logging::init` **之前**注入 | 纯函数表 4 条（含南半球 `DaylightBias<0`、标准时生效、上界哨兵 `-24*60`） | 非 Windows 回落 0（=UTC），本机时区**待人工复核** |
| B8+D33 下载取消/重试/预检 | `bg-artifact`：`cancel.rs`(`Cancel`)、`fetch.rs`(`Transport`/`Fail` 档位/`DownloadOpts`/`DiskBudget` 两档/短读闸/每个失败出口删 `.part`)、`unpack.rs`(`Gate`+`Rollback`+64KiB 流式拷贝)、`journal.rs::abort`、`tree.rs::install(+cancel,+disk)`；**装配根**`bg-app/src/installctl.rs`（按模块登记的 `Ticket`，Drop 摘牌）+ `Command::CancelInstall` + 版本行同位「取消」钮 + `request_id` 唯一临时名 | 24 条（取消→`Cancelled`+零残留、摘要对也不许盖过取消、只对瞬时档重试、退避边界被叫醒、预检不足 `opens==0` 不落一个字节、条目中段取消回滚且**调用方原有文件不碰**、ZipSlip 也回滚、取消后 `journal.json` 消失）；另做了变异测试（删检查点确有闸红） | **断点续传未做**（与"取消即删半件"正面冲突，需远端支持探测 + 半文件指纹账 + 段摘要三件配套）；MSIX/MSI/NSIS/rar5 通道无取消位；`remove_cache` 未接线。**2026-12-05 追加（D48①）**：读空闲档 120 → 15 s，卡死场景下取消的最坏等待随之变成 15 s；该常数已进 `gate(facts)` 第 9 个数字 + 单测 `read_idle_timeout_is_the_owners_fifteen_seconds` 双钉（改成 20 当场报不一致） |
| B12 系统通知 | `bg-win32/src/notify.rs`（`NIF_INFO` 复用托盘已挂图标；`preflight` 纯闸；无图标如实 `Err`）+ `pump.rs::balloon()` 三个消费点（装卸成功、装卸失败/**取消**分档、检查更新收口） | 6 条（空/NUL/63/64/255/256 字符边界、三档 flags、未 attach 必须 Err 且零调用、假类名如实 Err） | 气泡**真机零次**（离线证不了"看得见"，须机主在场跑一次）；设置页「长任务完成时才通知」开关未做 |
| A3 全局热键 | `bg-win32/src/hotkey.rs`（专属隐藏消息窗线程 + `WM_HOTKEY` 分发 + `Registration` RAII + `unregister_all`） | 6 条（`FromStr` 别名表、位运算、冲突档 1409/87/123 三张分类表、Drop 只发一次、`unregister_all` 幂等、重复注册走 `Reason::Occupied`（系统报 1409，本层不预先代劳猜占用）） | **无消费方**（clipboard 浮层/quickmenu 轮盘未批准，不硬造入口）；`register_blocking` 与真触发 `#[ignore]` 待真机 |
| 卷余量探针 | `bg-win32/src/volume.rs`（`GetDiskFreeSpaceExW` + `Room` 四档判定 + `classify` 码表） | 3 条（非零读数、不存在路径报 Err 不报 0、四档算术含"恰好等于需要"边界） | — |

**脱敏单源收口（本轮挖出的第二条假账）**：`Router::set_mask` / `LogFlow::set_mask` 接缝一直存在，但**全仓除自身定义与自测外零调用点** → 托管进程输出的 token/口令明文进环形缓冲、进事件、进 UI，绕过 `flow.rs:9`「明文不得进事件」的契约。已在 `main.rs` 给每个在册模块装同一份 `bg_kernel::logging::redact_line`（规则集住底层，层方向成立）。

### 2.5.5 2026-12-05 夜间批 2 · A2 提权 / A7 注册表读写（主会话自做，无子任务）

| 项 | 落点 | 判据 | 实测 |
|---|---|---|---|
| A2 提权 | `bg-win32/src/elevate.rs` 重写（原两条 `NotWired`）：`run_elevated`（`ShellExecuteW "runas"`）、`is_elevated`（伪句柄 `-1` + `TokenElevation`，不引 `Win32_System_Services`，D18）、`Reason` 分档（**`SE_ERR_ABORT`=31 → `UserDeclined`，拒 UAC 不是故障**）、`to_command_line` | `command_line_rules_are_explicit`、`quoting_round_trips_through_the_windows_parser`（**对表 `CommandLineToArgvW` 真解析器**）、`decline_is_not_a_failure`、`target_validation_rejects_empty_and_nul`、`is_elevated_answers_instead_of_guessing` | 离线 5 绿；真 UAC 件按纪律 `#[ignore]`（弹框不许进自动化）。**判据抓到两条真分歧**：`say "hi" there` 按 C 运行时规则转义后回来变 3 个 token；`my dir\` 的尾反斜杠翻倍被原样还成两枚 → 含双引号、以及"含空白又尾反斜杠"的参数**一律拒**，不做"看起来对"的转义 |
| A7 注册表 | `bg-win32/src/registry.rs`：`set_string`/`get_string`/`delete_value`（HKCU `REG_SZ`，写长度含结束 NUL）+ `set_autostart`/`get_autostart`（HKCU `...\CurrentVersion\Run`，值名由装配根传 `PRODUCT.name_en`）+ `run_value_data`（含空白才加引号）；`system_uses_light_theme` 原样保留 | `hklm_writes_are_refused`（**HKLM 写在任何系统调用之前拒**）、`empty_and_nul_are_rejected_before_the_api`、`run_data_quotes_only_when_needed`、`autostart_value_name_is_validated`、`registry_round_trip_leaves_nothing_behind` | 离线 4 绿；真机往返件跑通：写→读回一字不差→删→`None`→重复删幂等→`RegDeleteTreeW` 连根拔。**零残留用 `reg query HKCU\Software\BaigongProbe` 外部复核：键已不存在**。首版两处错被判据打回：① 以为"子键不存在"该 `Err`（实际与 `system_uses_light_theme` 同口径 = `Ok(None)`，"没配过"不是故障）；② `RegDeleteKeyExW` 删嵌套键失败被 `let _ =` 吞掉 → 真留了残键，改成 `RegDeleteTreeW` + **把"零残留"写成断言而不是注释** |


### 2.5.6 2026-12-05 夜间批 3 · C14 自身版本可见面 + 升级自检（子任务 SelfVersionFace）

| 面 | 落点 | 实测证据 |
|---|---|---|
| VERSION_INFO 注入 | 新增 `crates/bg-app/build.rs`（260 行，**零新依赖**）：版本取 `CARGO_PKG_VERSION`、产品身份**从 `bg-kernel/src/lib.rs` 文本里抠 `PRODUCT` 的 `name_en/name_cn/exe`**（单源不复制）→ 生成 `OUT_DIR/baigong_version.rc` → 调本机 `rc.exe` → `.res` → 只对**由 `PRODUCT.exe` 剥后缀得到的那个 bin** 下 `cargo:rustc-link-arg-bin` | `cargo build --release` 出 `target/release/baigong.exe` **12,239,872 B ≈ 11.67 MiB**（D18 预算 15 MiB 有余量，资源体本身 544 B）；PowerShell `(Get-Item …).VersionInfo` 真读到 `FileVersion/ProductVersion = 0.0.1`、`ProductName/FileDescription = Baigong`、`OriginalFilename = baigong.exe`、`Language = 中文(简体，中国)`。**选型是实测出来的**：本机 `rc.exe` 只有一份且在 PATH 之外（`Windows Kits\10\bin\10.0.26100.0\x64`），故 build.rs 按 `BAIGONG_RC_EXE → PATH → WindowsSdkDir → Windows Kits\10\bin\*{x64,x86}` 找；`winresource`/`embed-manifest` 内部同样是"拼 .rc + 调 rc.exe"，外部工具一个不省只多两个仓外 crate → 否决；已验 `.rsrc` 不被 `strip = true` 抹掉（profile 改了要复测） |
| 降级档位 | **两档分治**：找不到 rc.exe（或非 msvc 目标）= **不阻断构建** + `cargo:warning` + 把 `skipped:<原因>` 经 `BAIGONG_WINRES` 回传，最终原样出现在设置页的 `exe_stamp`；rc.exe 在位却编不出 `.res` = **硬失败 panic** | 缺 SDK 的开发机不该被"右键属性有没有版本号"这件事打断，但**它自己不静默**（skipped 原因上屏、进回归闸输出）；工具在位而失败是真 bug,必须炸 |
| 版本单源 | `bg-kernel/src/lib.rs` 加 `pub const VERSION: &str = env!("CARGO_PKG_VERSION")`（家仍在 `Cargo.toml [workspace.package]`，这里是投影；消费面四个） | `version_has_a_single_source`（VERSION 不再是 CARGO_PKG_VERSION 的投影 = 有人抄了第二份号；UA 同源） |
| 判新链 | 新增 `crates/bg-app/src/selfupdate.rs`（272 行）：`check()` 唯一联网入口、`classify()` 纯判据、**六档** `Status`（`up_to_date / update_available / update_no_asset / empty_release / unreachable / indeterminate`）、`self_version_json()`（设置页一行）、`repo_page()` 派生 | 复用 `fetch::releases` / `gate_releases` / `versioncmp::Version` / `releaseinfo::release_url`，**不另写 HTTP**；12 条离线闸（零网络零时钟），含 `same_or_older_is_uptodate`（`v` 前缀、`1.2==1.2.0==1.2.0.0` 补零噪声、`1.10>1.9` 不许按字符串比）、`unreachable_and_empty_are_distinct_and_never_claim_latest`（**不可达 ≠ 空列表**，两者 `has_update` 必须是 `null` 而不是 `false` —— 档案 #18 本体）、`unparsable_data_is_indeterminate_not_uptodate`、`release_page_link_never_guesses`（空 tag 不出链接）、`every_status_has_its_own_wording`（六档话术互不相同） |

**两条待办（不在本节承诺内）**：① ~~`SELF_REPO` 是推定值~~ **2026-12-05 已定案：`han-xi-ya/baigong`（D49）**，git 远端 `origin` 同址；改的确实只有一行常量，API 源与网页链接自动跟上。② 版本号仍是 `0.0.1`，`check()` 永远同版：T25 打 tag 前必须有人真去改 `[workspace.package] version`，否则这条链看起来在跑、其实一步都没走。

### 2.5.7 2026-12-05 夜间批 4 · N4 数据半 + B12 开关 + C14 界面接线 + N8 补口 + 取证钩子（主会话自做）

| 项 | 落点 | 判据 | 真机实测 |
|---|---|---|---|
| N4 最近使用 | `settings.rs`：`recent_modules`（MRU ≤6，`RECENT_MAX` 对 hanxi `navGrouping.ts:76-98` 同值）+ `push_recent`（读最新→改一位→整体写回，队首已命中不写盘）；泵 open 臂记一次 | `recent_is_mru_capped_and_deduped`（队首=最近、重复不产生第二份、超限**截尾**、等值不脏盘用 mtime 钉）、`recent_survives_other_writers`（与主题/折叠/通知三键互不抹） | 临时 APPDATA 起真程序，连开 airsnip→frpc：`app.json` 落 `recent_modules: ["frpc","airsnip"]` + `nav_open_groups:["desktop"]` + `notify_terminal:true` 同档共存 |
| N4 数字键直达 | `main.slint` rootkeys：面板在场时 1–9 → 第 N 条结果（Slint 1.19 的 string **没有** `to-number`，实测报错后改成逐位对照表；结果不足该位一律 reject，不猜） | 静态判据 + 待补 UI 侧注入件（键事件注入不在本轮范围） | **未做真机注入验证**（如实记） |
| B12 通知开关 | `settings.rs::notify_terminal`（出厂开）+ `Command::SetNotifyTerminal` + 设置页那颗「关闭/开启通知」；`balloon()` 先查开关再查托盘 | 开关落盘失败**不回滚界面**（与主题同口径）；UI 不乐观改档，只在成功后写 | `target/smoke-settings.png` 可见该组在场、钮面为「关闭通知」（= 当前为开） |
| C14 界面接线 | `Command::CheckSelfUpdate` → `selfupdate::check()`；泵写 `SettingsState.self-version/self-stamp/self-check-*/self-checking`；进设置页重读一次 | 判"能不能说已是最新"只看 `determinate` 档；`unreachable/indeterminate` 转红，**不许**写成"已是最新" | `target/c14-selfupdate.png`：点检后停在「检查中…/正在检查百工自身的新版…」——**9 秒还没回来**（GitHub API 走镜像回退慢），说明在途档是必要的，也说明这条链的真机终态**本轮没拿到** |
| N8 补口 | 泵 open 臂自动展开选中模块所在组（`host_view::group_key_of_module` + 与手折同一条落盘口）；home/settings 不碰 | `ui_navigation.rs` 新增段：无记忆全折叠 → `open:airsnip` 后**只有** desktop 为 true、其余五组不动、且 `app.json` 同档；回首页/进设置不改折叠档 | 该段随 `cargo test -p bg-app --test ui_navigation` 绿 |
| 取证钩子 | `BG_SMOKE_COMMAND`（时序投递，走产品同一 `invoke_command`）、`BG_SMOKE_SHOT[_MS]`（`PrintWindow` 抓**自己 pid** 的窗）、`BG_DEBUG_INSTANCE_SUFFIX`（互斥体加尾巴，调试构建专用） | 见 DECISIONS D44 三条红线 | 本轮全部界面证据都由它产出；顺带纠正一次误判：`d33-cancelled.png` 里"网络与传输像展开了"其实是**组头 hover 底色**，六组当时全折叠（C13 逐帧核过） |

**D33 真机终态（补 §2.5.4 那句"仍欠"）**：`target/d33-cancelled.png` = 点取消后回执条「已请求取消：等当前这一段收手，已下载的部分会被清干净」（中性绿档，行仍是「下载中」+「取消」）；`target/d33-cancelled-final.png` = 终态「安装：已取消安装 1.1.1」，行回到「可安装」、**没有红行**，`versions/airsnip` 整件不存在、`.downloads` 空、退出编排报「journal 干净」。同帧还量出那条待裁项的实感：取消位在 02:25:08 已置，链路停在 0% 时**直到 26 秒后**才轮到检查点落定 —— 读空闲超时 120 s 太长这条不是理论问题。

**`gate(facts)` 扩到 8 个数字单源（2026-12-05）**：原来只核 `registry-planned` 一个数。现在把**屏上会说话的数**全部纳进对照表 —— `log-keep-files 14` / `log-max-file-bytes 33554432` / `log-max-parts 7` / `log-max-line-bytes 65536` / `recent-max 6` / `nav-groups 6` / `icon-stored 4` / `registry-planned 55`（`xtask/src/gate.rs` 的 `FACT_TABLE`，文档侧 `docs/FACTS.md`）。两种取法：`Const`（读 `const NAME = 表达式`，支持 `32 * 1024 * 1024` 这类 RHS —— 旧实现"把行里数字串起来"会算出 3210241024，**闸门自己算错**就是另一种假账）与 `Count/QuotedItems`（在声明块内数条目，限定块内是必要的：整文件数 `GroupMeta {` 会把结构体定义本身算进去，6 组变 7）。**变异测试**：把 `RECENT_MAX` 改成 7 → 闸门报「代码 Some(7) vs 文档 Some(6)」并 exit 1；改回 → 8/8 OK。

### 2.5.8 2026-12-05 夜间批 5 · A7 的消费方：开机自启做到界面上（主会话自做）

| 面 | 落点 | 判据 | 真机实测 |
|---|---|---|---|
| 命令面 | `Command::SetAutostart { on }`（channel `autostart`）→ `bootstrap` 调 `bg_win32::registry::set_autostart(on, 值名, current_exe)`，**回执带注册表回读到的 target**，不拿请求参数冒充结果 | 值名单源 = `bg_kernel::PRODUCT.name_en`；调试构建允许 `BG_AUTOSTART_VALUE_NAME` 换探针名（冒烟不动机主真实自启项、也不在测试里留一条指向 `target/debug` 的 Run 项） | 探针名 `BaigongProbe`：开 → `reg query HKCU\...\Run` 出现 `BaigongProbe REG_SZ E:\...\target\debug\baigong.exe`；关 → 条目消失（`grep -i baigong` 零命中 = 零残留） |
| 界面 | 设置页「关于与更新」组加一行：钮面 `开启自启/关闭自启`，**同行显示回读到的指向**；`fill_self_page` 每次进设置页回读一次 | 档位一律来自注册表回读，不读内存里"上次点了什么"（机主可能用安装器/注册表编辑器改过）；**读失败不折成 `false`**，而是把错误原文写进 target 位并置 `on=false`（"不知道"≠"没配"） | `target/a7-autostart-on.png`：屏上「开机自启：E:\System\桌面\工具\baigong\target\debug\baigong.exe」+ 绿条同句；`target/a7-autostart-off.png` 关档 |
| 参数档 | `parse_switch_arg`（通知与自启共用一份） | `switch_arg_accepts_only_on_off`：只认 `on/off`，`""`/`true`/`ON`/`0`/`1`/`关` 一律拒并如实回执 | 离线绿 |

**顺带订正一条我自己的误判**（记进档案口径）：为了拍 N10 悬停浮层，我做了三帧差分 —— 真光标移到行上（行有 hover 底色 = hover 沿到了）、泵 450ms 定时器置 `NavTip.show`、以及临时在 `main.slint` 的 hover 回调里**不经定时器**直接 `show = true`，**三帧都没有浮层**。所以"定时器算不算事件上下文"不是根因，问题在 `tip-pop := PopupWindow` 自身（未定位，已交 C13 归属方）。临时诊断改动已还原（`grep TEMP-DIAG` 零命中），新增的取证钩子 `BG_SMOKE_HOVER` / `BG_SMOKE_SHOT_MODE=screen` 保留 —— 结论：**PrintWindow 拍不到独立原生窗，浮层必须抓屏幕合成面**。

### 2.5.9 2026-12-05 夜间批 6 · N4 界面半 + 脱敏接线证明 + A4 取证（主会话自做）

| 项 | 落点 | 判据 | 实测 |
|---|---|---|---|
| N4 侧栏「常用与最近」 | `navrail.slint` 分区（工作台之下、分组之上，空名单整段不实例化）+ `host_view::recent_items/paint_recents` + 泵两处接线（seed 后、open 臂 `push_recent` 后各一行） | `recent_items_follow_mru_and_drop_unknown`（MRU 序、陌生 id 丢弃、不二次截断） | `target/n4-recents.png`：分区在场、两行按 MRU 序、真图标。**同时抓出一个回归**（见下表末行） |
| 脱敏接线证明（补 §2.5.4 那条假账的**反向缺口**：装了钩子但没人证明装的是规则而不是恒等函数） | `dispatch_offline.rs` 新增两条 | `module_log_lines_are_redacted_by_the_shared_rule`（与 `main.rs` 同装法：`Arc::new(redact_line)` → `emit_buffered(LogLine)` → `pump()` → 事件里无明文、有 `***`）、`unmasked_flow_passes_lines_through_unchanged`（默认恒等确实存在，否则前一条绿得没有意义） | 离线绿（`cargo test -p bg-app --test dispatch_offline` 5 passed） |
| A4 信使取证（原估"每种 0.5–1 + 取证 0.5"里那 0.5 已花掉） | 逐家读 hanxi：quicklook = 真命名管道（`pipes_windows.go:15` 名 + `instance.go:28-34` 词表 `Quit`/`Reload` + 失败回落强杀）；papertodo / openidea = **第二实例信使**（`messenger.go`，papertodo 另带 argv `show/hide/exit`） | 结论写进 `msghost.rs` 头注与 DECISIONS D46；**作废两条旧字面量**（「papertodo WM_COPYDATA」「openidea 端口探活」） | 静态取证（三家都未获准接入，本轮不改代码）；`encode_copydata` 继续显式拒绝 |
| 真链复跑（D33/B8 新签名的消费方） | `bg-modules/tests/airsnip_net.rs`（我补的两个参数） | 联网件 `#[ignore]` | `cargo test -p bg-modules --release --test airsnip_net -- --ignored` → **1 passed**：`LIST n=20 latest=1.1.1` → 三条 PROGRESS → `DOWNLOADED 1082066 bytes` → `INSTALLED exe=...\1.1.1\airsnip.exe meta版本=1.1.1` → `CHAIN-DONE` |
| **回归（未修，交 C13）** | 加了「常用与最近」后，分组区 ScrollView **视口没铺到底栏**：名单 2 条时只剩两组可见、底部约 200px 留白、滚动条轨道在中间；名单为空时也只到五组（第六组「开发者工具」已在可视区外） | 要求：视口高度 = 窗口高 − 上固定段 − 底栏；内容超出才允许滚动；并补一条属性层高断言（6 组 + 6 条 recents 假数据下仍成立） | 证据 `target/smoke-settings.png` vs `target/n4-recents.png`；D30 的"折叠态一屏见底"承诺被这条吃掉，属呈现层回归 |

### 2.5.10 2026-12-05 夜间批 7 · A4 的 quicklook 管道客户端：从"未实证"到"自环验通"（主会话自做）

| 面 | 落点 | 判据 | 实测 |
|---|---|---|---|
| 客户端投递 | `bg-win32/src/pipes.rs` 重写：`send_line(name, payload, dial)` = **`WaitNamedPipeW`(带超时) → `CreateFileW(GENERIC_WRITE, OPEN_EXISTING)` → `WriteFile` 整行 → 短写即错**；`Fail::{NoServer,Busy,Timeout,Other}` 分档（2/3→NoServer，231→Busy，121/1460→Timeout） | `failure_tiers_are_distinct`（三档互不相同 + 非 win32 错误不许猜档）、`names_and_payloads_are_validated_first`（前缀/NUL/256 上限/空载荷全在前置拒）、`send_line_fails_honestly_when_no_server` | `cargo test -p bg-win32 --lib pipes` → 4 passed / 1 ignored |
| 管道全名 | `current_user_sid()`（`OpenProcessToken` 伪句柄 + `GetTokenInformation(TokenUser)` + `ConvertSidToStringSidW`，串必 `LocalFree`）+ `quicklook_pipe_name()` = 前缀 + SID（逐字对 hanxi `pipes_windows.go:15,21-38`） | `sid_and_quicklook_pipe_name_are_real`（SID 形状 `S-1-…`、全名 = 前缀+SID、拼出来的名字必须过自己的校验） | 本机绿。取错 SID 的失败模式是"永远 NoServer"而不是崩溃，所以这条单独可测 |
| 送达证明 | `#[ignore]` 自环件：测试内自己起一个一次性命名管道服务端（`CreateNamedPipeW`+`ConnectNamedPipe`+`ReadFile`，私有名带 pid，不碰任何上游实例），客户端投 `Quit` | `send_line_delivers_to_a_real_pipe_server`：服务端收到的字符串必须**等于** `Quit`（不是"收到了点什么"） | `cargo test -p bg-win32 --lib pipes -- --ignored` → **1 passed**（0.15s） |
| 依赖口径 | `bg-win32/Cargo.toml` 加一格 `Win32_Security_Authorization`（`ConvertSidToStringSidW` 所在格） | 同一个 advapi32（注册表/令牌早就 link 了它）→ **零新 DLL、零新 crate**，D18 无感；`GetCurrentProcess` 走伪句柄 `-1`，刻意不引 `Win32_System_Services` | `cargo clippy -p bg-win32 --all-targets -- -D warnings` 干净；`cargo test -p bg-win32` → **169 passed / 0 failed / 13 ignored** |

**仍未接线（如实）**：`PipeServer`（百工当服务端）与 `encode_copydata` 保持显式 `NotWired`/拒绝 —— 取证结论是**没有任何模块**要求这两样；quicklook 模块本身还没被机主批准接入，所以本批只交付地基，不硬造消费方。

### 2.5.11 2026-12-05 夜间批 8 · 呈现层两条回归修掉 + 一条纪律事故（回归由 C13 修，判据与取证在主会话）

| 项 | 病灶与修法 | 判据 | 实测 |
|---|---|---|---|
| 侧栏分组区视口缩水 | 底栏前的 `Rectangle { vertical-stretch: 1; }` 垫块是**平铺列表时代遗物**：两层结构下它与分组 ScrollView 同为 stretch=1，把剩余高度**对半分**（视口 ≈177px、底部悬空白、滚动条断在半空）。删垫块，底栏由 ScrollView 独占 stretch 沉底 | `nav_c13.rs` 新闸：6 组 + 6 条 recents 假数据、768 窗高，show 一帧读布局断言视口 > 260px（正确 ≈340）。**灵敏度已验**：把垫块临时加回去 → 当场红「=768 窗高下 177.5px」；还原 → 绿。不是永真断言 | `target/n4-recents-fixed.png`：常用与最近 2 行 + 六组同屏、底栏贴底、无中段留白 |
| Ctrl+K 搜索面板 | D47 根因（`PopupWindow` 不吃 `visible`）修好后**史上第一次真开**；`no-auto-close` 丢掉"点面板外关闭"用 `is-open` **单向**同步（弹窗→根属性，无回环）补回 | 属性层门断言（show/confirm/palette 全组合）+ 两帧真机 | `target/c13-palette-open.png`（面板在场）、`target/c13-palette-closed.png`（点外面真关） |
| **纪律事故（自记）** | 我用 `cargo test -p bg-win32 -- --ignored` 做"全量复跑"时，把标了「需人工在场」的 `elevate::run_elevated_round_trip_needs_a_human` 一起扫跑了 —— 它弹了一次 UAC 路径（0.15s 返回，无人应答，系统直接拒）。**后果不严重但性质是越线**：`#[ignore = "需人工在场"]` 的语义是"人不点头就别跑"，不是"跑跑看" | 该件的断言随之放宽：无人应答时拿到的是 `SE_ERR_ACCESSDENIED`(5) 而非 `SE_ERR_ABORT`(31)，所以只要求"落在可分档的拒绝上（UserDeclined 或 Denied），绝不许 Ok"；"点否 = UserDeclined / 点是 = 真启动"两档**仍只有人工在场才算验过** | `cargo test -p bg-win32 --lib elevate` → 5 passed / 1 ignored；**新规矩：`-- --ignored` 只按具体测试名点跑，不许整批扫** |

### 2.5.12 2026-12-06 夜间批 9 · A1 三形态接线 + B8 断点续传 + D45 取消入口 + N8 尾图标 + 体积闸（4 个子任务 + 主会话收口）

| 面 | 落点 | 实测证据（判据名 / 命令 / 结果） |
|---|---|---|
| A1 安装形态消费通路（MSI / NSIS / 裸 EXE） | `bg-app/src/bootstrap.rs`：`hosted_install` 按 `InstallChannel` 分支，新增 `install_by_channel` / `install_msi` / `install_nsis` / `install_bare_exe` + 共用事务 `place_via_channel`（journal 记账 → 通道填 staging → 锚点剥壳 → 必含件自检 → 提升 → 写账本 → 销账，失败零残留）；执行面走可注入的 `InstallerExec`（真机 `win32_installer()`，测试注入假档） | `cargo test -p bg-app --test install_channels` **30 passed / 0 failed**。含：MSI argv 定形（`/a` 非 `/i`、`TARGETDIR=` 末位单 token）、NSIS `/D=` 末位不带引号（带空格与中文路径整条只一对引号）、裸 EXE 原名落位、`decode_exit` 六档互不相同、**UAC 取消码 1223 报失败而不是报"已取消"**、卫兵命中拒装发生在安装器启动之前、`check_inert_path` 拒非干净绝对路径、三形态共用磁盘预检、摘要不符在碰盘之前出局、**同址重敲与"取消即零残留"在不可取消段不伪报**（`cancel_during_the_nsis_run_completes_and_is_not_reported_as_cancelled`）。未接线的两档说人话拒：MSI `SilentInstall`（要提权+ProductCode 记账）与 `Msix`（装卸待 D35，红线：不碰在册 NanaZip） |
| A1 单源收口（主会话） | `bg_artifact::tree::installed_dir_name` 由私有改公开；装配根原来抄的那份改成**同物别名**（`version_dir_name` 只是转发） | 命名规则此前有两处字面量（`tree.rs` 与 `bootstrap.rs` 各一份 `format!("{}{}", tree_prefix, version)`）；写进去的目录与读出来的账必须同一个函数算 —— 现在结构上不可能分家 |
| B8 断点续传 | `bg-artifact/src/fetch.rs`（+668/-63）：`ResumeProbe` 探一次 `bytes=0-0`（206 才算支持，200 就整件重下且**不再发分段请求**）、`<半件>.part.resume.json` 指纹账（bytes/total/validator，走 `jsonstore` 原子写）、认领三方互证 `ledger_claims`、续传轮先把半件前缀喂哈希器再接流、`sweep_half` 把件+账+`.json.tmp` 一起清 | `cargo test -p bg-artifact` lib **129 passed** + 新建 `tests/resume.rs` **9 passed**（本地 `TcpListener` 造 206/200/416/中途掐线四档；含 `cancel_inside_resume_segment_wipes_half_and_ledger` 用脚本机关钉"段中取消"，不靠线程抢时序）；`DOWNLOAD_READ_IDLE_SECS` 与镜像回退段一字未动，既有 `classification_tables`/`read_idle_timeout_*`/`cancel_*` 全数原样通过 |
| B8 装配根侧（主会话） | 半件名从 `{request_id}-{资产名}` 改成 **`{模块}__{版本}__{资产名}`**；新增 `sweep_other_versions`（换版本清旧账，只碰三种后缀，别的模块与非半件文件一律不动） | 带 request_id 的名字每次重启都换 = 引擎侧指纹账永远认领不上，"重启续传"只剩半条。撞名由三条兜住：`hosted_inflight` 同模块只一单、`installctl::begin` 覆盖前先把残位置成取消、跨模块有前缀。判据 `half_file_names_are_stable_per_target_and_old_versions_get_swept`（`cargo test -p bg-app --lib` 92 passed 含此条） |
| D45 `Install{version: None}` 的取消入口 | 新事件 `bg_rpc::Event::InstallTarget{request_id,module,version}`（**不往 `Progress` 塞版本号**：那是"下了多少"的事实）；泵记进 `PendingRequest.installing`；`paint_install_rows` 以回灌值优先、请求值兜底；发射点在 `hosted_install` 定出 `want_ver` 之后、下载之前 | `cargo test -p bg-app --test d45_install_target` 1 passed（三场景：只发进度不标行 / 旧请求号不作数 / 定版后那一行必须「下载中」且取消投递通）。**变异验证**：把优先级撤掉（只用请求里的版本号）→ 红在「定版后那一行必须是下载中档（实测 1.1.1 仍是"可安装"）」，正是机主看到的缺口形状 |
| N8 尾：组头六枚矢量图标 | `navrail.slint` 新增 `export global GroupGlyphs`（六枚 16 网格描边 path，名→表住 UI）；`RailRow` 两级查找（先池后 `Glyphs`，未命中回 generic 不空白）；`main.slint` 再导出；`host_view::ICON_ATLAS` 放行六名（名单单源仍是 `registry::GROUP_META.icon`） | `cargo test -p bg-app --test ui_navigation`（新增 `group_glyph_scenarios`：逐名验在册名必有非空 path、六枚两两不等、未命中五档全拒、下发面图标非空）+ `cargo test -p bg-modules --lib` 8 passed。**两条旧断言翻案**：`icon_tracks_resolve_and_never_blank` 组头段由「全折 generic」改为逐名等于解析值；`built_items_carry_resolved_icons` 同步（此前它把"六枚共用一颗盒"钉成了正确行为） |
| 体积闸（新增第 5 道闸） | `xtask/src/gate.rs::size()` + `EXE_BUDGET_MIB=15` 单源；`docs/FACTS.md` 第 10 个数 `exe-budget-mib` | `cargo run -q -p xtask -- gate` → `gate(size): OK (宿主 exe 12.13 MiB ≤ 预算 15 MiB,余量 2.87 MiB)`（批 13 复测；批 9 为 12.02、批前 11.94 ⇒ 批 9 增量 +0.08、批 12/13 增量 +0.11，与"每千行约 0.05 MiB"的实测速率对得上）；产物不在就明说 SKIP 不假通过。**变异验证**：预算改 11 → `gate(size)` 报超 0.94 MiB（当时产物 11.94 MiB） 且 `gate(facts)` 报「代码 11 vs 文档 15」，两条都红 |
| N4 更正（**不是完成项，是新缺陷**） | 见 DECISIONS D51：面板一开焦点链落到 `LineEdit`，数字被当正文吃掉，`rootkeys` 的 1-9 直达分支**收不到任何键事件** | 取证四组探针（已还原）；闸门 `crates/bg-app/tests/palette_keys.rs`（9 位逐位直达 / 越界与修饰键拒接 / 关板不动作）已建好，现挂 `#[ignore]` 并把理由写进 ignore 串，等机主裁决（纯数字 / 空查询时纯数字 / Ctrl+数字）后**零改动转绿** |

**本批合计口径**：`cargo xtask check` **EXIT=0**，**616 passed / 0 failed / 24 ignored**（上一批 570/0/23；净增 46 条测试、1 条 ignore）。挂账进度：A1 三形态与 B8 断点续传**从"欠"变"已实施"**，N8 尾图标**销账**，D45**销账**，N4 尾巴**改判成缺陷**（见 D51）。

### 2.5.13 2026-12-06 夜间批 10 · 把两条"只能你人在电脑前看一眼"做成闸 + 一条裁决的执行机制现形（主会话自做）

| 面 | 落点 | 实测证据 |
|---|---|---|
| 崩溃现场端到端 | 新钩子 `BG_SMOKE_PANIC_MS`（**debug 专用**，`main.rs`：在 UI 线程的 Slint 定时器回调里 `panic!`，与真实崩溃同线程同栈位）+ 新闸 `crates/bg-app/tests/crash_scene.rs`（`#[ignore]`，真 spawn 真收尸，`APPDATA` 指临时根） | `cargo test -p bg-app --test crash_scene -- --ignored` **1 passed**。现场行实测全文：`ERROR PANIC 线程=main 位置=crates\bg-app\src\main.rs:192:21 载荷=BG_SMOKE_PANIC_MS 现场标记 crash-exit-marker 回溯=不可得(未设 RUST_BACKTRACE=1;发布版还多一层 panic=abort+strip,真机要栈请设该环境变量复现)`。闸验三件事：现场**恰好一行**（钩子二次 panic 会"abort 里再 abort、一行不落"，正是要防的形状）、四个字段齐、默认钩子没被吞。**判据形状踩坑一次**：最初用 `含 "PANIC"` 认行，结果环境变量名 `BG_SMOKE_PANIC_MS` 自己撞出第二行 → 改成认钩子独有的 `线程=` 字段 |
| **裁决 D48② 的执行机制现形**（本批最有价值的一条） | 实测：**debug 档 UI 线程 panic 后进程不退出** —— 7 秒、14 秒两次取样都仍在场，事件循环继续跑；发布版立刻收手，靠的是 `[profile.release] panic = "abort"`，**不是** panic 钩子 | 这条差异以前没人写过。含义：机主那句「程序崩了要退出」现在由**编译档设置**兑现；谁把 `panic` 改回 unwind、或在 UI 线程包一层 `catch_unwind`，裁决就静默失效，而全工作区 616 条测试一条都不会响。于是把它钉进闸门（下一行） |
| 新闸门 `gate(profile)` | `xtask/src/gate.rs::profile()` + `PROFILE_REQUIRED` 五条：`panic="abort"`（D48②）、`strip=true` / `opt-level="s"` / `lto="fat"` / `codegen-units=1`（`gate(size)` 那个数的原因）；只读 `[profile.release] **这一段**（不把 `[profile.dev]` 的值当它的） | `cargo run -q -p xtask -- gate` 五行逐条 OK。**变异验证**：`panic` 改 `"unwind"` → `gate(profile): 违规 —— panic 不是 "abort"(实测 panic = "unwind")，机主裁决 D48②…`，`gate` 退出码 1；改回后全绿 |
| 正式版日志档名（原"要机主看一眼"项） | 真跑一次 release 产物（`APPDATA` 指临时根，12 秒后由测试方收掉自己起的进程） | 实测落点 `baigongdata/logs/app-2026-12-06.log`（**日期档名 = 本地当天**，与 `log_date(secs, local_offset_min())` 同口径），1530 字节，首两行 `data root ... kind=Roaming legacy=None` / `registry collected modules=5 planned=55`，行内时间戳带 `+08:00`；`grep -icE "token|password|secret"` = 0（脱敏闸在位）。**这条不需要机主眼睛了** |
| 本批合计 | —— | `cargo xtask check` **EXIT=0**：**616 passed / 0 failed / 25 ignored**（新增 `crash_scene` 一条，默认不跑） |

### 2.5.14 2026-12-06 夜间批 11 · 内存预算进闸（主会话自做）

| 面 | 落点 | 实测证据 |
|---|---|---|
| 常驻内存闸 | 新子命令 `cargo xtask perf`（`xtask/src/perf.rs`）：真起**发布产物**（临时 `APPDATA` 根，自收尸），静置 8s 后 6×2s 采样，取**工作集最大值**判 `MEM_BUDGET_MIB=120`；漂移只报告不判红（6×2s 测不出慢性泄漏，拿它判红会把启动期正常涨落误杀） | 实测：`perf: 6 次采样（17.4s 窗口）工作集 max=28.6 MiB 首=22.7 末=28.6 漂移=+5.9 MiB；专用 max=13.3 MiB；线程=29` → `OK（余量 91.6 MiB）`。对照：机主那个跑了 35 分钟的实例 47.7 MiB / 专用 22.3（同一口径两个数，见 §2.5.12 与本节） |
| 为什么不并进 `check` | 它要真起 GUI 并采样十几秒，还会与**机主自己开着的实例**撞单实例互斥体（release 档无调试旁路，第二个实例必须退出 —— 这是故意的） | 实测撞过一次：第一次跑 `perf` 时我自己留下的三个隔离实例还活着，它直接判 SKIP 而不是拿别人的进程凑数；收干净后才出数。**机主在跑 = SKIP 并说原因，不假通过** |
| 采样器踩坑（值得留档） | PowerShell 的 `` `t `` 制表符转义**在单引号串里不生效**：上一版脚本 `'{0}`t{1}`t{2}'` 拿回来的是字面量 `22.6`t9`t25` —— 三个数挤成一行，按制表符切不开，采样整条判不了 | 改成**一行一个值**（不靠输出面分隔符），并加 4 条 xtask 单测钉住输出形状：三行认得、`22.6`t9`t25` 这种挤成一行必须判"读不出"（不许猜出 22.6 继续算）、行数不够/多了/不是数一律 `None`、脚本里不许再出现反引号转义。`cargo test -p xtask` 4 passed |
| 数字单源 | `docs/FACTS.md` 第 11 个数 `mem-budget-mib = 120`（值在 `xtask::perf::MEM_BUDGET_MIB`） | `gate(facts): OK (11 个数字单源全对)` |
| 本批合计 | —— | `cargo xtask check` **EXIT=0**：**620 passed / 0 failed / 25 ignored**；闸门六道（方向/unsafe/方言/体积/release档/数字）+ 手动 `perf` |

### 2.5.15 2026-12-06 夜间批 11 收尾 · 图柄查找规则收口成一个函数（主会话自做，机主截图前抓到的分叉）

| 面 | 落点 | 实测证据 |
|---|---|---|
| 分叉怎么来的 | 今晚把组头六枚名放行进 `ICON_ATLAS` 后，`nav_icon("openidea")` 从 `box` 升到 `code`。侧栏 `RailRow` 写的是**两级分派**（先 `GroupGlyphs` 后 `Glyphs`），首页 `module-card` 写的是**单级**（只 `Glyphs`）—— 同一个模块在同一屏两张脸：组头尖括号、卡片通用盒 | 截图对比：`target/navB-groups.png`（浅色，OpenIDEA 卡片 = 盒）与 `target/navC-groups-dark.png`（深色同样 = 盒；顺带证明六枚组头在深色下都可辨、主题持久化回执"主题已保存，重启后仍然有效"也在帧里） |
| 收口 | `GroupGlyphs` 从 `navrail.slint` **搬进** `button.slint`（表内容与口径一字未改），新增 `export global IconLookup.commands(name)` = 唯一分派规则；`RailRow` 与 `module-card` 都改调它；`main.slint` 再导出改源并带上 `IconLookup` | 修后截图 `target/navD-card-fixed.png`：OpenIDEA 卡片与开发者工具组头**同一枚**尖括号。判据补进 `ui_navigation::group_glyph_scenarios` 第④段：池内名经 `IconLookup` 与直接查池结果必须相等、非池名必须等于 `Glyphs` 档、陌生名必须落 generic box 不为空 |
| 为什么值得单独记一节 | 这是"同一规则写两遍"的**现行案例**：两处都当时正确，改动其中一处依赖的事实（一个解析值升进池子）后立刻分叉，而且**没有任何测试会红** —— 直到有人看图。与档案 #2 同族 | `cargo test -p bg-app --test ui_navigation` 绿；`cargo xtask check` **EXIT=0，620 passed / 0 failed / 25 ignored** |

### 2.5.16 2026-12-06 夜间批 12 · C15 只读预检半条：从"库里有"做到"屏上能用"（子任务 + 主会话接线）

| 面 | 落点 | 实测证据 |
|---|---|---|
| 引擎三步（只读） | 新 `bg_kernel::preflight`：`PreflightRequest` / `PreflightReport`(schema v1) / `Surfaces`+`Live` / `Probe`。**碰磁盘的唯一通道是 `Probe`**，只有 metadata / read_dir / 有界头部读 / canonicalize 四类只读口，模块里没有任何写 API | `cargo test -p bg-kernel` → lib 13 + preflight 13 + stability_floor 10 全绿；`cargo clippy -p bg-kernel --all-targets` 零警告。只读性由 `read_only_preflight_leaves_source_untouched` 逐字节 + mtime 钉 |
| 发现只探约定位置 | env 显式指定 / exe 同级 `hanxi.bind` 绑定指针 / HKCU Run 约定值名派生的 exe 目录 / `%APPDATA%` 约定目录名 / exe 同级已知目录名；**约定清单为空 → 报「没找到候选」，绝不因此扫盘** | `discover_with_absent_convention_roots_reports_none_found_without_scanning`（访问计数恰等于注入条数）+ `full_run_only_opens_paths_under_injected_roots`（访问审计 ⊆ 基座）+ `convention_specs_ignores_relative_env_source_and_scans_nothing` |
| 预检四档不许谎报 | `target_independence` / `disk_room` / `target_path` / `running_writers` 四条固定判据，每条配反向测试 | 余量探不到 → 报「未知」不是「够」(`precheck_disk_unknown_is_never_enough`)；写入者探针不可用 ≠ 没人在写 (`precheck_writer_probe_unknown_never_claims_clean`)，另配 `precheck_all_clear_reaches_green` 防反向谎报；目标与源同根/嵌套 → 拒 |
| 脱敏 | 复用**同一条** `logging::redact_line` 闸，不另造第二套 | `report_never_contains_secret_values_from_source_files`：config 密钥值 / 夹 token 的外部引用路径 / memo 正文三处埋雷，报告全文零命中，并断言 `token=***` 出现证明闸真开火 |
| 装配根接线（主会话） | `Command::MigrationPreflight` → `bootstrap` 走 `spawn_blocking`（盘点要遍历目录树，不能占 dispatch 线程，与 `observe_sizes`/`terminate_flow` 同形制）→ 回执 `channel="migration-preflight"`；两件产出：一行话+明细进回执，机器可读清单落 `state/migration-preflight.json` | 端到端实测（隔离 `APPDATA` + 调试实例 + 烟测点按钮）：屏上「发现 0 个源根 · 注意 0 条 · 未指定目标(仅发现+盘点)」，清单落盘 1636 字节，报告里写明「探了 3 个约定位置…未遍历全盘」。截图 `target/pf-settings.png` |
| 屏上形制 | 设置页「数据目录」组加一颗**「只读预检」**（动词开头 + 把"只读"写在脸上，机主第一次看到"迁移"字样时必须知道点它不动任何数据）；结果一行空串时整段不渲染（与 `terminate-no-ask` 同缺席口径，档案 #25） | 判据 `migration_preflight_scenarios`（`cargo test -p bg-app --test ui_navigation` 绿）：投递唯一、一行话原样上屏（UI 不重拼句子）、忙态解除、失败红字点名原因**且清空 headline**（不许留上次成功话术冒充跑过） |
| 仍未做（如实） | 搬家/转换/暂存/提交/回退（§4 第 4-9 步）**一条都没做** —— 要机主批准；屏上那颗按钮只出报告，不产生任何写入 | `PreflightReport.precheck` 在未指定目标时为「未指定目标」档；`MigrationPlan` 结构在，消费方为零 |

### 2.5.17 2026-12-06 夜间批 12/13 · N5 页签件 + N9 尾 `rt:` 提取轨 + T25 发布链检查面 + 台账复核改口（4 个子任务 + 主会话接线）

| 面 | 落点 | 实测证据 |
|---|---|---|
| N5 模块内页签组件 | 新 `ui/ui_lib/slint/components/tab-strip.slint`：`TabStrip`（胶囊条）+ `TabStripProbe`（Window 壳件，判据用）。对外 API = `in [Tab] tabs` / `in-out int current` / `in bool focusable` / `callback selected(index)`；**唯一账本**：按一下就生效，不留"高亮/生效"两套状态 | `cargo test -p ui-lib --test tab_strip` 1 passed。钉住：空/单/多三档渲染面（空档 `natural_height==0`、六键全 Rejected 零发号；单档四键退化为 `[0,0,0,0]` 不假造他位）、←/→ 首尾环移、Home/End、`last_emit==current==shown` 三处同账、陌生键 Rejected、Ctrl+← 不接单且松开恢复、Tab 停靠点、**深浅两档六色两两不等 + WCAG**（选中/未选字底 ≥4.5、焦点环合成后 ≥3.0、描边 ≥1.15）、12 枚长签 @320 窗真溢出后四处断言选中那颗几何全在视口内。`cargo build -p ui-lib` **零 warning**（裸组件导出会触发 `doesn't inherit Window` = `clippy -D` 连累全工程，故只导 Probe） |
| N9 尾 `rt:` 提取轨（原语） | 新 `bg_win32::iconfile::from_pe_file(path, size) -> Result<IconRgba, ExtractError>` + `MAX_ICON_SIDE=256`。路线 `LoadLibraryExW(DATAFILE)` → 枚举 `RT_GROUP_ICON` → 挑组挑档（同尺寸先比色深）→ `CreateIconFromResourceEx` → `DrawIconEx` → 32bpp DIB → `GetDIBits` → 显式 BGRA→RGBA | `cargo test -p bg-win32` lib **119** + `tests/iconfile.rs` **10** + `tests/iconfile_gdi_handles.rs` **1** 全绿；clippy 零警告；`gate(unsafe)` 仍 OK。七档失败无静默（含 `EmptyPixels`：全透明按缺图报错，D31 红线）。真 PE 实测 cmd/notepad/shell32 各档出真像素；**自家 `baigong.exe` 与 kernel32/msvcrt/win32u 都是 `NoIconResource`** —— 宿主自己不嵌图标，正是这条轨存在的现场证据。只读可证（长度/mtime/创建时间不变）；GDI/USER 连抓 64 次 + 换档 + 换文件 + 两条失败档 → 4→4、2→2 零漂移 |
| N9 尾（缓存与两处显示面，主会话接线） | 新 `bg_app::runtimeicons`：进程级 `static CACHE`（`Mutex<BTreeMap>` + `const fn empty()` —— `RwLock::new`/`HashMap::new` 都不是 const fn，这是编译要求不是风格）；`PixelIcon::to_image()` 只在 UI 侧读那一格时转 `slint::Image`（`Image` 内含 `*mut ()`，非 `Send/Sync`，进不了全局）。`NavItem`/`ModuleCard` 各加 `runtime_icon` + `has_runtime_icon` 两格；优先级 **运行期 > 入库轨 > 矢量**；刷新口 `nav_paint_runtime`（侧栏组行 + 「常用与最近」两份模型）与 `paint_card_runtime`（卡片），装/卸成功当刻由泵调 `refresh_runtime_icon` 一次刷两处 | 判据：`runtimeicons` 6 条（增减严格跟装/没装、真 PE 像素形状、字节→Image 保尺寸与 alpha、**半截像素必须被拒**不许截一半或猜尺寸、同目标逐字节确定、路径不在不污染缓存）；`ui_navigation::runtime_icon_paint_scenarios` 逐字段对撞（只改图标两格，`status`/`icon`/`description`/红点一字未动；撤像素回落矢量**不空白**；陌生 id 不波及他行）。**变异验证**：往 `nav_paint_runtime` 里加一行 `it.status = "running"` → 当场红「刷新图标不许动 status 格」，撤掉即绿 |
| T25 发布链检查面 | `selfupdate.rs`：`SELF_ASSET_TMPL="baigong-{version}.zip"` / `SELF_TAG_TMPL` / `VERSION_SLOT` 三常量单源 + 纯函数（`render_tmpl/self_asset_name/is_self_asset/pick_self_asset`）；`classify` **只认形制内资产**，对不上落 `update_no_asset` 并点名期望名（绝不"取第一个"）。新 `xtask/src/release.rs`：`cargo xtask release --check` 八项检查（版本号非占位 / 五处同源 / 产物过体积闸 / perf 预算 / tag 形制 / 资产形制对得上仓里 release / 本地版号抬过远端），只读不发布 | `cargo test -p bg-app --test self_version` **16 passed**（含表驱动：`baigong.exe`/`notes.txt`/`Baigong-9.9.9.zip`/`.msi`/`baigong-.zip` 全不命中；垃圾在前正主在后必须挑中形制那个）；`cargo test -p xtask` **24 passed**；数字单源第 12 个 `release-probe-releases=100`。**实改验红**：把模板改成 `"baigong-0.0.9.zip"` → 同源项 + 形制表两条红，改回即绿。当前 `release --check` 报的真缺口：版本号仍是占位 `0.0.1`（D43② 未裁）、真仓 `han-xi-ya/baigong` **零条 release** ⇒ 形制从没被真发布验证过（⑦⑧如实标"未测"，不算通过） |
| 台账复核改口（只读审计 + 主会话落笔） | 三处过期声明按实测改口：① PLAN 的 N4「数字键直达已落地」→ 直达半条不成立（指向 D51）；② PLAN 的 C13 行「`rt:` 提取轨只留形状不实现」→ 已实现（本节）；③ README「根属性 20→8」→ 实测 15 个 in/out + 6 个 out 派生，原数字是"路由/弹层核心属性"口径不是总数；另 MODULES 在册数 3→5（显示名逐字取 `spec.rs` 的 `name_cn`）。`registry.rs` 里"ICON_ATLAS 尚未登记这六个名"的注释也已过期，改成现状并指明 path 表新住址 | 复核方法本身记进踩坑档案 **#39**：数消费点要用**符号名**不能用模块名（`jobobject::` 数得 0 差点造出"Job Object 兜底没接"的假案，实际 `bg-process/src/guard.rs:398` 的 S4 流程真接了） |
| 本批合计 | —— | `cargo xtask check` **EXIT=0**：**689 passed / 0 failed / 25 ignored**（批 9 前 570 → 批 9 后 620 → 本批 689）；闸门六道 + 手动 `perf` + `release --check`。**这条数字差点是假的**：本节初稿写的是 646，那是**跑全量之前凭感觉填的**；实测回来 689 才改。这正是 §2.5.2 口径补注与档案 #39 反复警告的错法，本轮自己又犯了一次，所以把犯错过程留在账上而不是悄悄改掉 |

### 2.5.18 2026-12-06 夜间批 14 · 给 N10 气泡做自动取证件：失败并已删除（主会话自做）

| 面 | 做了什么 | 实测与结论 |
|---|---|---|
| 目标 | 把"悬停出气泡"从"只能机主亲眼看一下"变成自动闸：真起调试产物 → 真光标移到侧栏行 → 枚举本进程顶层窗 → 要求某扇无标题窗随文案**变宽** | 第一轮四个 y（60/91/121/205/300 扫过）都"没有窗变宽"，看着像缺陷坐实 |
| 量具自校验（关键一步） | 加**正对照**：同一轮里用已证过能出图的搜索面板（`target/c13-palette-open.png`）当对照 | 面板开着时枚举里**照样没有任何窗变宽** ⇒ 量具看不见浮层：Slint `PopupWindow` 在 Windows 上不出现在顶层窗枚举里。另两处量具坑：`windows_for_pid` 过滤空标题（数不到辅助窗）；不过滤后数到的 14×14 无标题窗类名是 `Winit Thread Event Target`，不是浮层 |
| 处置 | **测试文件与支撑口一起删除**（`nav_tip_window.rs`、`window::all_top_windows_for_pid`、`smoke_shot` 的 `all` 档），不留死码也不留一台会撒谎的闸 | `cargo test -p bg-win32 --lib` 119 passed；`cargo build -p bg-win32 -p bg-app` 零警告 |
| 保留的真改进 | `smoke_hover` 现在**先把本窗置前**再移光标（`set_foreground_force`） | 不置前时机主别的应用盖在那个点上，悬停沿根本不触发 —— 那是一类假阴性。今晚的屏幕合成面截图就拍到过机主的浏览器而不是百工（`target/c14-selfupdate-realrepo.png` 同族现象） |
| 仍未证实 | **N10 气泡在屏上到底出不出**：今晚既没证成也没证否 | 继续挂"要人眼看"；可行的取证配方仍是**屏幕合成面**（`BG_SMOKE_SHOT_MODE=screen`），代价是会拍到机主桌面其他内容 —— 要自动化的话需要一条"只裁本窗邻域"的配方，属未排期的活 |

### 2.5.19 2026-12-06 夜间批 15 · 28 分钟内存长采样：空闲常驻**不涨**（回答机主"后续会继续增长吗"）

| 面 | 实测 |
|---|---|
| 采样 | `cargo xtask perf --soak 28`：真起发布产物（临时数据根），每 60 秒采一次，共 28 次，窗口 1653.9 秒 |
| 序列（MiB，工作集） | 22.6 → 28.1 → 28.1 → 28.1 → 28.1 → 28.2 → 28.3 → 28.3 → 28.2 → 28.2 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 → 28.3 |
| 结论 | **启动后第 1 分钟涨 5.5 MiB（首帧渲染 + 总览装配 + 雷达第一轮），之后 26 分钟纹丝不动**：后半程区间 28.3–28.3 MiB，**跨度 0.0 MiB**。专用工作集 max 12.5 MiB，线程 19。预算 120 MiB，余量 91.7 MiB |
| 这条能说明什么 / 不能说明什么 | **能说明**：空闲常驻没有慢性泄漏，机主看到的"19.9/28 MB"那一档不会随挂机时长爬。**不能说明**：① 反复开很多模块页之后的增长（页仓按模块常驻，日志每模块硬上限 500 行，理论上限约 +1–3 MiB，未实测）；② 窗口最大化后的增长（软件渲染器帧缓冲随屏幕尺寸走，2560×1440 时预计工作集翻倍级，未实测）；③ 被托管软件自己的内存（那是另一些进程，不在这个数里） |
| 与体积那条对照 | 体积：12.13 MiB（预算 15，余量 2.87）；每千行自家代码约 +0.05 MiB（12-03 的 10.09 → 现在 12.13，同期第三方包数 549→549 一字未动）。内存这边**几乎不随功能涨**，涨的主要是窗口尺寸与开过的页数 |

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


