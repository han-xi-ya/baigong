# AirSnip 功能页重设计（样板：托管工具页）

> 触发：机主反馈"airsnip 这个功能页面不友好"，并点名要的能力：**托管下载、启停、数据目录、创建快捷方式、版本管理、浏览器打开 GitHub 仓库**。
> 取证日期 2026-12-04。百工侧每条带 `文件:行`；hanxi 侧来自只读扫描（`frontend/src/adapters/airsnip.ts` 等）。
> **本稿第二版**：第一版把页面往"工具操作面板"方向设计（主推截图按钮）并漏了辅助卡 —— 与机主诉求和 hanxi 实现都不符，已按取证纠正，差异见 §八。

## 一、页面定位（先定性，再谈布局）

**百工的托管页 = 工具的管理台，不是工具的操作面板。** 日常截图归上游 F1/F3 热键；页面负责的是"装、更新、启停、找配置、找文档、退出时怎么办"。

hanxi 的实现印证这个分工：
- 运行态提示语直接教用户走上游热键：「AirSnip 正在运行：按 F1 截图、F3 贴图，托盘左键开设置（改键/主题/开机自启都在其内）」（`adapters/airsnip.ts:160-166`）
- 主按钮给「打开设置面板」，截图/贴图是**次级**按钮（`:60-72`、`AirSnipView.vue:31-45`）
- 冷启动提示把权限、SmartScreen、F1 与 Snipaste 冲突这些坑一次讲清（`airsnip.ts:118-127`）

## 二、问题定义：为什么不友好（可定位到代码）

### A. 你要的能力，页面上一半没有、一半语义错

| # | 你要的 | hanxi 怎么做 | 百工现状 |
|---|---|---|---|
| G1 | **数据目录** | 「📂 打开配置目录」= 打开 `%APPDATA%\airsnip`，即 config.toml 所在处，并说明"改键/主题/贴图位置都在里面"（`airsnip.ts:209-216`） | **语义错**：`OpenDataDir` 打开的是**百工自己的** `baigongdata`（`bootstrap.rs` 用 `core.data_root`），不是被托管工具的配置目录。工具配置目录在 spec 里有字段（`DataRelocate.native_dir`）但**没有任何消费方** |
| G2 | **创建快捷方式** | `CreateDesktopShortcut("AirSnip 轻截", exe, 工作目录)`，指向当前使用版本、同名覆盖、如实提示"双击仍会弹 UAC"（`service.go:670-682`、`platform/windows/platform.go:65`） | **完全没有**。bg-win32 无 IShellLink/.lnk 能力 |
| G3 | **浏览器打开 GitHub 仓库** | `repo.url()` + `OpenRepository()`，平台层有 `OpenURL`（`airsnip.ts:218-223`） | **没有**。`bg_win32::shell::open_path` 只接 `&Path`，无法开 URL；spec 里也没有仓库地址字段（只有 owner/name，未成"可点开的链接"） |
| G4 | **版本管理** | 独立页签：已装卡（当前高亮 + 使用中/运行中/本地导入/官方下载 徽标 + 设为使用/打开位置/卸载）+ 远程六列表（版本/状态点/大小/发布/上游资产/操作，含下载进度与失败重试）+ 导入本地 + 刷新远程（`ManagedVersionPanel.vue:160-357`） | 只有一张扁平表（版本 + 安装/卸载），**没有**"设为使用"、没有大小/发布时间/资产矩阵、没有下载进度落在行内、没有导入入口 |
| G5 | **启停** | 主钮启动、危险区"退出"恒末位且按状态禁用/改文案（外部实例时提示"请在 AirSnip 托盘退出"） | 四个按钮平铺同权重，**外部实例时"退出"语义没交代**（百工的 stop 对外部实例只摘分档不杀，用户看不到这条差别） |
| G6 | （你没提但同源）**随我退出** | `followOnExit` 开关，默认关，并给判断依据："AirSnip 常驻托盘待机仅 1 MB 量级，一般无需开启"（`airsnip.ts:191-206`） | **不可配置且行为相反**：百工退出时 `kill_all_guards` 无条件终结自有实例（`bootstrap.rs` kill_all_guards），等于强制"随关" |
| G7 | （同上）**受控自更新** | 每次托管启动前把 config.toml 的 `auto_check_update` 压成 false，且注释钉明"唯一被 Hanxi 写入的键"（`module.go:16`、`service.go:378`） | **没有**。MODULES.md 把"受控自更新"列为 airsnip 保留项（`:32`），页面与后端都没兑现 |

### B. 结构性缺陷（与能力无关，但同样让人难受）

| # | 事实 | 证据 |
|---|---|---|
| G8 | **"运行日志"面板是空壳**：全仓没有任何生产者发 `Event::LogLine`，也没有捕获 stdout（无 CreatePipe/Stdout 管道）。它对每个模块恒空，对截图工具更是概念错误 | grep：仅 `pump.rs:615` 消费端 + 测试；`bg-win32/process.rs` 无 stdout 管道。hanxi 侧同样**不给截图类工具放日志**（`adapter.log` 槽只有 ddnsgo/frpc 用，`adapter.ts:632-637`） |
| G9 | **按钮不按能力裁剪**：AirSnip 无主窗（`airsnip.hidden` 是隐藏消息窗），页面照样摆"唤窗"；frpc 无窗也摆 | `airsnip/spec.rs:32`、`frpc/spec.rs:27-28` ↔ `hosted-console.slint:264` |
| G10 | `window_class` 一个字段同时当"消息投递目标"和"有没有主窗"，UI 无法判断该不该显示唤窗 | `bg-artifact/src/spec.rs` ProcessRule |
| G11 | **未装时四个按钮全灰**，点"启动"打一次注定失败的 RPC | hanxi N43 专治：未装判定收在契约层单源（`store.ts:220-233`），未装时点主操作**不发 RPC，直落版本页**（`store.ts:321-327`） |
| G12 | **有落位但探活失败时报 `absent`**（status 初值 absent，probe 返回 Err 就不改）= 把"读不到"谎报成"没装" | `bootstrap.rs` hosted_overview；hanxi 有 7 档并给"状态暂不可确认"灰档，不冒充实时（`ManagedControlBar.vue:59,105-108`） |
| G13 | **本地账本读失败 → 整个总览报错、版本区全空**（`tree.list()` 失败直接 `Reply::err`），远程列表也一起看不见 | `bootstrap.rs:221-224`；hanxi 本地/远程**分通道刷新、分通道报错、各自重试**（`SnipasteView.vue:57-93`） |
| G14 | 反馈写在版本滚动区**里面**，一滚就看不见 | `hosted-console.slint`（消息在 ScrollView 内） |
| G15 | 工具动作（截图/贴图）后端方言早已定义（40001/40002 + 判据类名），但 UI 回调面表达不出来、`Command::Module` 无 UI 发送端、且 `shot/pin/settings` 返回"未接线" | `airsnip/mod.rs:19-27,47-52` ↔ `hosted-console.slint:191-197`、`pump.rs`（无 Module 分支） |
| G16 | 提权失败（requireAdministrator，errno 740）只出一句话术，没有恢复动作 | hanxi 在失败态挂「以管理员身份重启」一键钮（`AirSnipView.vue:47-49`） |
| G17 | 卸载确认只说"将删除该版本的安装文件"，不安抚数据、不预告最后一个版本 | hanxi：文案含"截图保存目录与设置不受影响"（`airsnip.ts:78-86`）+ 唯一版本追加"这是最后一个版本，卸载后将回到未安装状态"（`adapter.ts:401-416`） |

## 三、页面结构（文字线框，照 hanxi 的共享壳 + 两页签）

```
┌ 页头 ───────────────────────────────────────────────────┐
│ AirSnip 轻截                                            │
│ ● 运行中  v1.1.1  PID 8312  已运行 3 分 12 秒            │ 状态头四件套
│ ⓘ AirSnip 正在运行：按 F1 截图、F3 贴图，托盘左键开设置   │ 状态 banner(按档换色)
│ [ 控制台 | 版本管理 ]                                    │ 固定两页签，不可关
├── 控制台页签 ───────────────────────────────────────────┤
│  [ ▶ 打开设置面板 ]          ← 主钮（视觉最重）           │
│  [ ✂ 截图 ]  [ 📌 贴图 ]      ← 工具动作，次级            │
│  [ ⏻ 退出 ]                  ← 危险区，恒末位            │
│  ── 辅助 ──────────────────────────────────────────────  │
│  [ 📂 打开配置目录]  [＋ 创建桌面快捷方式]  [🌐 GitHub 仓库]│ ← 你点名的三项
│  随我退出 [开关]（关=百工退出不影响该工具；待机仅 1MB 量级）│
├── 版本管理页签 ─────────────────────────────────────────┤
│  已安装 1 个版本 · 远程 15 个      [⇥ 导入本地] [↻ 刷新远程]│
│  ┌ v1.1.1 [使用中][官方下载]  [打开位置] [卸载] ┐          │ 已装卡(当前高亮)
│  版本 | 状态 | 大小 | 发布 | 上游资产 | 操作               │ 远程表 + 行内下载进度
│  ⚠ 获取远程版本失败：<原因>              [重试]           │ 分通道报错
└─────────────────────────────────────────────────────────┘
```

设计要点：

1. **辅助卡是主角之一**，不是脚注：配置目录 / 快捷方式 / 仓库 / 随关，四项常驻控制台页签。
2. **日志区对 AirSnip 直接不渲染**（不是折叠）——它没有 stdout 面（G8）。
3. **唤窗按钮按 `has_main_window` 出现**（G9/G10）。
4. **未装时主钮文字变"下载并启动"，点击切到版本页签**，不打无谓 RPC（G11）。
5. **外部实例时"退出"改文案**为"外部实例请在 AirSnip 托盘退出"，与"百工不杀你的进程"这条红线一致（G5）。
6. 工具动作（截图/贴图）保留为次级按钮，但**如实标注送达性**：截图以 overlay 窗出现为判据；**贴图无判据 → 文案写"已投递（无法确认送达）"**，不假装成功（hanxi 同口径，`prober.go:26-27`）。

## 四、需要的后端能力（缺口清单，按优先级）

| 能力 | 现状 | 要补 | 参照 |
|---|---|---|---|
| 打开**工具**配置目录 | 只有打开百工数据根 | Spec 增 `config_dir`（或消费已有 `DataRelocate.native_dir`）+ `Command::OpenModuleConfigDir` | hanxi `OpenConfigDir` |
| 创建桌面快捷方式 | 无 | bg-win32 新增 `shortcut::create(name, target, workdir)`（IShellLinkW + .lnk 落盘，同名覆盖，返回真实路径） | hanxi `platform/windows/platform.go:65` |
| 浏览器打开仓库 | `shell::open_path` 只接 Path | 增 `shell::open_url(&str)`；Spec 增 `repo_url`（或由 owner/name 组装） | hanxi `OpenURL/OpenRepository` |
| 随我退出（可配） | 强制杀自有实例 | 每模块 `follow_on_exit` 开关（默认**关**，照 hanxi），退出编排按开关决定是否 kill | hanxi `followOnExit` |
| 受控自更新 | 无 | 启动前把工具配置的 `auto_check_update` 压 false，**只写这一个键**并记入 spec | hanxi `module.go:16` |
| 动作送达判据 | 判据类名已有，无消费 | 投递 → `wait_for_class(proof, 3s)`；无判据动作如实标注 | hanxi `instance.go:206-234` |
| 状态档与降级 | 4 档 + 谎报 absent | 补 starting/failed/quitting + "状态暂不可确认" | hanxi `ManagedControlBar.vue:56-64,105-108` |
| 本地/远程分通道 | 本地失败拖垮整页 | 两个 error 字段各自独立、各自重试 | hanxi `SnipasteView.vue:57-93` |
| 提权恢复 | 只话术 | 740 场景给「以管理员身份重启」（依赖 `bg-win32::elevate`，目前 NotWired） | hanxi `AirSnipView.vue:47-49` |
| 版本区完整度 | 扁平表 | 已装卡（设为使用/打开位置/徽标）+ 远程表（大小/发布/资产/进度/重试）+ 导入本地 | hanxi `ManagedVersionPanel.vue:160-357` |

## 五、实现拆包与成本

| 编号 | 任务 | 主要触及 | 验收判据 | 成本 |
|---|---|---|---|---|
| T1 | Spec 能力声明：`ToolAction` / `has_main_window` / `has_stdout_log` / `config_dir` / `repo_url` / `shortcut_name` | `bg-artifact/spec.rs` + 三份模块 spec | 能力从 spec 单源可读；无主窗不显示唤窗；无日志面不渲染日志区 | 小 |
| T2 | bg-win32 三个原语：`open_url`、`shortcut::create`、`open_dir`（工具配置目录语义） | `bg-win32/{shell,shortcut}.rs` | 各自失败如实报错；快捷方式同名覆盖并返回落盘路径；**不得谎报成功** | 中 |
| T3 | 辅助卡四件套（配置目录/快捷方式/仓库/随关开关） | `hosted-console.slint`、`pump.rs`、`bootstrap.rs`、`settings.rs` | 四个入口全部有真实行为与反馈；随关状态落盘并在退出编排生效 | 中 |
| T4 | 退出编排改为按 `follow_on_exit` 决定杀不杀 | `bootstrap.rs` kill_all_guards、`shutdown.rs` | 默认关时百工退出**不**结束工具；开启时一并退出且无孤儿 | 小 |
| T5 | 受控自更新：启动前压 `auto_check_update=false`（单键） | `bg-artifact` 或方言层 | 只写声明的那一个键；写失败如实报告不静默 | 中 |
| T6 | 方言动作接通 + 送达判据（含贴图"无法确认送达"话术） | `bootstrap.rs`、`envelope.rs`、`pump.rs` | 截图以 overlay 出现为成功；3s 未出现报未响应；无判据动作不假装成功 | 中 |
| T7 | 控制台壳改造：状态头四件套 + 主钮/动作槽/危险区/辅助 + 两页签 | `hosted-console.slint`、`state.slint`、新 `tab-strip.slint` | 结构对所有托管模块一致；差异只来自 spec；窄窗不破版 | 中偏大 |
| T8 | 状态模型补齐 + "状态暂不可确认"降级 | `pump.rs`、`bootstrap.rs` | 探活失败不再谎报未装；失败态 banner 带原因 | 小 |
| T9 | 本地/远程分通道错误与重试 | `bootstrap.rs`、`pump.rs` | 远程挂仍能看已装并卸载；本地挂仍能看远程并下载 | 中 |
| T10 | 未装直达版本页 + 外部实例"退出"改文案 + 卸载文案两条补充 | `pump.rs`、`hosted-console.slint` | 未装态一眼看出下一步；确认框含数据安抚与最后版本预告 | 小 |
| T11 | 版本区完整度（已装卡 + 远程六列 + 行内进度 + 导入本地） | `hosted-console.slint`、`HostedCommand::Import` | 导入包必须过摘要闸（坑 #17 同族）；下载进度落在行内 | 中偏大 |
| T12 | 提权恢复动作（依赖 elevate 接线） | `bg-win32/elevate.rs` | 740 场景出现一键重启；取消无副作用 | 中 |

不含：视觉重做、全局标签条（见 [UI-NAV.md](UI-NAV.md)）、除"用/管"之外的页签泛滥。

## 六、需要你拍板

| 编号 | 议题 | 建议 | 备注 |
|---|---|---|---|
| **D18** | 用/管分两页签 | **是**（照 hanxi） | 也符合 UI-NAV 的页签准入规则 |
| **D19** | 主按钮给谁 | **改回照 hanxi：给「打开设置面板」**，截图/贴图列次级 | 我第一稿提议把"截图"提为主钮，**已撤回**：与你的诉求（管理台定位）和 hanxi 实现都不符 |
| **D20** | 本地导入是否本轮一起做 | **一起**（T11） | 断网/未装闭环的另一半 |
| **D21** | 截图要不要托盘直达 | **要**，且只给 shot/launch | hanxi 刻意不给 pin（无判据）与退出（属上游托盘），`module.go:101-113` |
| **D22** | 按钮图标 | **先文字** | 避开 hanxi #136"图标名册不同步→静默回退" |
| **D23** | AirSnip 要不要日志区 | **不要** | 它无 stdout 面（G8） |
| **D24** | 「随我退出」默认值 | **默认关**（照 hanxi），并保留它那句话说服力 | hanxi 依据：AirSnip 待机仅 1MB 量级，一般无需 |
| **D25** | 受控自更新（压 auto_check_update）本轮做否 | **做**（T5） | MODULES.md 已把它列为 airsnip 保留项，不做就是空头承诺 |
| **D26** | 快捷方式指向"当前使用版本"还是"版本目录固定名" | **当前使用版本**（照 hanxi），文案如实提示仍弹 UAC | AirSnip 有 requireAdministrator 怪癖 |

## 七、hanxi 侧值得照抄的三条纪律

1. **能力决定渲染**：没有 stdout 面就没有日志区；没有主窗就没有唤窗。**宁可不显示，不可显示死按钮。**
2. **失败与"没有"必须分开**：取态失败 → "状态暂不可确认"，不是"未安装"；本地失败 ≠ 远程失败，各通道各自重试。
3. **不可验证的动作要如实标注**：贴图没有对账窗，就写"尽力投递"，绝不因为 PostMessage 返回 true 而报成功。

## 八、与第一稿的差异（诚实记录）

| 第一稿 | 纠正后 | 依据 |
|---|---|---|
| 主推"截图"为页面主操作 | 页面是**管理台**；主钮照 hanxi 给"打开设置面板"，截图降次级，日常走上游 F1 | 机主诉求 + `airsnip.ts:60-72,160-166` |
| 辅助能力（配置目录/快捷方式/仓库/随关）未列 | 升为**核心区块**，并发现百工这五项后端能力**一个都没有**（含"打开数据目录"语义错位） | `airsnip.ts:190-223`、`service.go:670-682` ↔ 百工 grep |
| 日志区"默认折叠" | **按能力直接不渲染** | `adapter.ts:632-637` + 百工无 LogLine 生产者 |
| 上下两区同屏 | 两页签（控制台 / 版本管理） | `ManagedConsoleShell.vue:91-99` |
| 未装时主操作="安装最新版"按钮 | 未装时主操作**直落版本页**，不发注定失败的 RPC | `store.ts:321-327` |
| 状态 4 档够用 | 需 7 档 + "不可确认"降级档 | `ManagedControlBar.vue:56-64,105-108` |
| 版本区一张扁平表即可 | 已装卡 + 远程六列 + 行内进度 + 导入本地 | `ManagedVersionPanel.vue:160-357` |
| 未涉及"随我退出"与"受控自更新" | 补为 T4/T5 + D24/D25（百工当前是**强制随关**，与 hanxi 相反） | `bootstrap.rs` kill_all_guards ↔ `airsnip.ts:191-206` |
