# AirSnip 功能页重设计（样板：托管工具页）

> 触发：机主反馈"airsnip 这个功能页面不友好，先重新设计"。
> 本文是设计方案，不含实现。取证日期 2026-12-04：百工侧每条带 `文件:行`；hanxi 侧来自只读扫描（`frontend/src/...` 与 Go 路径）。
> 结论适用于全部托管模块（能力驱动），不是给 AirSnip 开特例。
> **本稿已按 hanxi 取证推翻第一稿两处设定**（分区方式、日志区该不该存在），差异见 §七。

## 一、问题定义：为什么不友好（可定位到代码）

**一句话：现在这页是"包管理器"，而用户打开 AirSnip 是想"截个图"。**

| # | 事实 | 证据 | hanxi 对照 |
|---|---|---|---|
| G1 | **工具动作在页面上一个都没有**。AirSnip 的真动作是 截图/贴图/设置（命令 40001/40002/40003 + 判据类名），后端方言早就定义好了，但通用控制台的回调面只有 `install/uninstall/start/stop/activate/refresh/copy-line` —— 结构上表达不出"截图" | `bg-modules/src/airsnip/mod.rs:19-27` ↔ `hosted-console.slint:191-197` | 动作钮由 adapter 声明并注入插槽：`adapters/airsnip.ts:42-81` + `AirSnipView.vue:31-45` |
| G2 | **方言通道是死路**：`Command::Module` 在 UI 侧没有任何发送端 | `pump.rs`（无该分支） | 页面 `runAction → store.runSlotVerb`（`AirSnipView.vue:23-25`） |
| G3 | 就算发出去也不通：`shot/pin/settings` 返回"Guard 引擎接线待 bg-app" | `airsnip/mod.rs:47-52` | 后端有真实现与送达判据 |
| G4 | **按钮不按能力裁剪**：AirSnip 无主窗（`airsnip.hidden` 是隐藏消息窗），页面照样摆"唤窗"；frpc 无窗也摆。点了没反应 = 不友好 | `airsnip/spec.rs:32`、`frpc/spec.rs:27-28` ↔ `hosted-console.slint:264` | 按钮集合由各模块 adapter 声明，不共享一排固定钮 |
| G5 | `window_class` 一个字段同时当"消息投递目标"和"有没有主窗"，UI 无法判断该不该显示唤窗 | `bg-artifact/src/spec.rs` ProcessRule | 消息通道与主窗概念分离 |
| G6 | **未装时四个按钮全灰**，看不出"下一步是安装"；点"启动"会打一次注定失败的 RPC | `hosted-console.slint:220-241` | **N43 专治此病**：未装判定收在契约层单源（`store.ts:220-233`），且未装时点主操作**不发 RPC，直落版本页**（`store.ts:321-327` + `ManagedConsoleShell.vue:88-89`） |
| G7 | 状态只有 4 档混用，且**有落位但探活失败时仍报 `absent`**（`status` 初值 absent，probe 返回 Err 就不改）——把"读不到状态"谎报成"没装" | `bootstrap.rs` hosted_overview（`let mut status = "absent"` + `if let Ok(st) = g.probe()`） | hanxi 有 7 档（含 starting/failed/quitting），**取态失败时灯降灰标"状态暂不可确认"，不冒充实时**（`ManagedControlBar.vue:59,105-108`）；且 N43 明确"未装"与"未运行"是两条轴，不许互相顶替（`store.ts:220-233`） |
| G8 | **"运行日志"面板是空壳**：全仓没有任何生产者发 `Event::LogLine`，也没有捕获 stdout（无 CreatePipe/Stdout）。它对每个模块都恒空，对 AirSnip 更是概念错误 | grep 结果：仅 pump 消费端 + 测试；`bg-win32/process.rs` 无 stdout 管道 | **截图类工具页面刻意不放日志**（`adapter.log` 槽只有 ddnsgo/frpc 用，`adapter.ts:632-637`）；日志位排在"状态头之后、主体之前"以免淹没主操作 |
| G9 | **本地账本读失败 → 整个总览报错、版本区全空**（`tree.list()` 失败直接 `Reply::err`），远程列表也一起看不见 | `bootstrap.rs:221-224` | 本地/远程**分通道刷新、分通道报错、各自重试**（`SnipasteView.vue:57-93`："读取本地版本失败："/"获取官网版本失败："） |
| G10 | 反馈写在版本滚动区**里面**，列表一滚就看不见 | `hosted-console.slint`（消息在 ScrollView 内） | toast + 状态头 settle 后刷新快照（`store.ts:296-300,505-523`） |
| G11 | **没有"动作 → 复探判据 → 反馈"的位置**；而 PostMessage 返回 true 只证明入队，UIPI 拦截时照样"成功" | `airsnip/mod.rs:25-27`（判据类名已有，无消费方） | `instance.go:206-214`：投 40001 后**等 `airsnip.overlay` 窗真出现**才回 true；settings 以 `airsnip.settings` 在场为判据；**贴图无可对账窗 → 明说"尽力投递"不假装成功**（`prober.go:26-27`） |
| G12 | 提权失败（AirSnip 有 requireAdministrator，errno 740）只出一句错误话术，没有恢复动作 | `airsnip/spec.rs:46`（ELEVATE 怪癖位） | 失败态挂**「以管理员身份重启」一键钮**（`AirSnipView.vue:47-49`，判据 `adapter.ts:388-390`） |
| G13 | 卸载确认文案只说"将删除该版本的安装文件"，不安抚数据、不预告最后一个版本 | `pump.rs` 确认文案 | 文案含"截图保存目录与设置不受影响"（`adapters/airsnip.ts:78-86`）+ 唯一版本追加"这是最后一个版本，卸载后将回到未安装状态"（`adapter.ts:401-416`） |

MODULES.md 对 airsnip 的既定范围本来就写着"截图、剪贴板贴图、设置"，并注明"无主窗；WM_COMMAND 后复探对应窗；权限失败要明确"（`docs/refactor/MODULES.md:32`）——**页面没兑现这份承诺**。

## 二、设计原则

1. **共享壳 + 受控插槽**：一页的骨架固定为「状态头 → 主操作/工具动作 → 危险区」，业务差异只能进插槽，不许各页自造结构（对齐 hanxi 20 页收敛决策，`PLAN_WORKBENCH_MODULE_ROADMAP.md:440-455`）。
2. **能力驱动渲染**：显示什么由 spec 声明决定 —— 有主窗才有"唤窗"，有 stdout 面才有日志区，有动作表才有动作区。**宁可不显示，不可显示死按钮**（G4/G8）。
3. **状态决定主操作**：未装 → 主操作 = "去版本管理装最新版"（直落版本页，不打无谓 RPC）；已装未运行 → "启动"；运行中/外部 → 工具动作上位。
4. **动作必须有回执**：投递 → 复探判据窗 → 成功/超时反馈；**没有判据的动作（贴图）如实标"尽力投递"**，不谎报成功（G11）。
5. **本地与远程分通道**：任何一边失败只降级那一边，另一边照常显示，各自带重试（G9）。
6. **不重做视觉**：沿用现有 Theme token 与 `BaigongButton` 家族，只改结构与信息层级。

## 三、页面结构（文字线框，采纳 hanxi 的两页签形态）

```
┌ 页头 ─────────────────────────────────────────────────┐
│ AirSnip 截图                                          │
│ ● 运行中  v1.1.1  PID 8312  已运行 3 分 12 秒          │  状态头四件套
│ [ 控制台 | 版本管理 ]                                  │  两页签（固定集，不可关）
├── 控制台页签 ─────────────────────────────────────────┤
│  [ 打开设置面板 ]   ← 主钮(视觉最重)                    │
│  [ ✂ 截图 ]  [ 📌 贴图 ]                ← 工具动作槽    │
│  [ ⏻ 退出 ]                            ← 危险区，恒末位 │
│  ⓘ AirSnip 正在运行，日常截图请按上游 F1                │  banner(按状态换 tone)
│  [ 以管理员身份重启 ]（仅 740 失败态出现）               │
├── 版本管理页签 ───────────────────────────────────────┤
│  已安装 1 个版本 · 远程 15 个        [⇥ 导入本地] [↻ 刷新]│
│  ┌ v1.1.1  [使用中][官方下载]  [打开位置] [卸载] ┐      │  已装卡(当前高亮)
│  版本 | 状态 | 大小 | 发布 | 上游资产 | 操作            │  远程表六列 + 下载进度
│  ⚠ 获取远程版本失败：<原因>            [重试]          │  分通道报错
└──────────────────────────────────────────────────────┘
```

要点：

- **"用工具"和"管工具"分两页签**，而不是同屏上下两区 —— 这是 hanxi 的实际做法，也**恰好符合 UI-NAV 的页签准入规则**（D17：只允许"同模块内并列功能族"，这里就是"用/管"两族）。
- **日志区对 AirSnip 直接消失**（它没有 stdout 面），不再是"折叠"。
- 唤窗按钮对无主窗模块不出现。
- 危险区（退出/卸载）恒末位、独立色调，不与工具动作混色。

## 四、需要的数据与后端能力（含缺口）

| 需要 | 现状 | 要补 |
|---|---|---|
| 动作声明（id/中文标签/层级/判据类名/是否"尽力投递"） | 只有 `commands.table` 返回裸 id 表 | Spec 增 `actions: &[ToolAction]`；`HostedCommand` 增 `Action { id }` 类型化通道 |
| 动作执行 | `shot/pin/settings` 返回未接线 | 装配根接 `Guard::send_command` |
| **送达判据** | 无消费方 | 动作后 `wait_for_class(proof, 3s)`：出现=成功；未出现=报"上游未响应"；**无判据的动作（贴图）文案必须写"已投递（无法确认送达）"** |
| 是否有主窗 | `window_class` 混用 | ProcessRule 增 `has_main_window`（或消息窗与主窗分字段） |
| 是否有日志面 | 全仓无 LogLine 生产者、无 stdout 捕获 | Spec 增 `has_stdout_log: bool`（frpc/ddnsgo 类为真，GUI 工具为假）；为假则整区不渲染 |
| 状态档位 | 4 档混用 + 失败冒充 | 补 `starting/failed/quitting`；**取态失败 → "状态暂不可确认"灰档**，不得回落到 absent |
| 未装直达 | 四个灰按钮 | 未装时主操作 = 切到版本页签（不发注定失败的 RPC） |
| 本地/远程分通道 | 本地失败整页报错 | Overview 拆两通道：`installed_error` 与 `remote_error` 各自独立，各自可重试 |
| 提权恢复 | 只出话术 | 740 场景给「以管理员身份重启」动作（`bg-win32::elevate` 目前 NotWired，需先接） |
| 卸载文案 | 一句话 | 加"数据与设置不受影响" + 最后版本预告 |
| 导入本地包 | `HostedCommand` 无 Import | 见 D20 |
| 深链直达 | 无 | 见 D21：托盘提供"截图"（hanxi 口径：**只给 shot/launch，不给 pin 与退出**，`module.go:101-113`） |

## 五、实现拆包与成本

| 编号 | 任务 | 主要触及 | 验收判据 | 成本 |
|---|---|---|---|---|
| T1 | Spec 能力声明：`ToolAction` / `has_main_window` / `has_stdout_log`，airsnip·frpc·openidea 三份填值 | `bg-artifact/spec.rs` + 三个 `spec.rs` | 能力从 spec 单源可读；无主窗模块不显示唤窗；无日志面模块不显示日志区 | 小 |
| T2 | 方言动作接通：投递 → 复探判据 → 三态反馈；贴图如实标"无法确认送达" | `bootstrap.rs`、`envelope.rs`、`pump.rs` | 点截图后 overlay 出现=成功；3s 未出现报"上游未响应"；**任何情况下不谎报成功** | 中 |
| T3 | 控制台壳改造：状态头四件套 + 主操作/动作槽/危险区 + 两页签（用/管） | `hosted-console.slint`、`state.slint`、新 `tab-strip.slint` | 结构对所有托管模块一致；差异只来自 spec；窄窗不破版；键盘可切页签 | 中偏大 |
| T4 | 状态模型补齐：starting/failed/quitting + "状态暂不可确认"降级 | `pump.rs`、`bootstrap.rs`、`envelope.rs` | 取态失败不再冒充 absent；失败态红 banner 带原因 | 小 |
| T5 | 本地/远程分通道：各自错误、各自重试、各自进度 | `bootstrap.rs` hosted_overview、`pump.rs` | 远程挂掉仍能看到已装并可卸载；本地挂掉仍能看到远程并可下载 | 中 |
| T6 | 未装直达版本页 + 卸载文案两条补充 | `pump.rs`、`hosted-console.slint` | 未装态一眼看出下一步；确认框含数据安抚与最后版本预告 | 小 |
| T7 | 提权恢复动作（依赖 `bg-win32::elevate` 接线） | `bg-win32/elevate.rs`、`pump.rs` | 740 场景出现一键重启；取消不产生副作用 | 中 |
| T8 | 本地导入兜底（若 D20 通过） | `HostedCommand::Import`、`Tree::install` | 断网可装入，**必须过摘要闸**（坑 #17 同族） | 中 |
| T9 | 托盘"截图"直达（若 D21 通过） | `bg-app/traylink.rs` | 不开主窗也能触发截图；失败落系统通知 | 小 |

不含：视觉重做、全局标签页（见 [UI-NAV.md](UI-NAV.md)）、给不需要分区的模块硬塞页签。

## 六、需要你拍板

| 编号 | 议题 | 我的建议 | 备注 |
|---|---|---|---|
| **D18** | 用/管分**两页签**（照 hanxi）还是同屏上下两区 | **两页签** | 我第一稿建议同屏分区；取证后改口——hanxi 用页签，且这正是"同模块内并列功能族"的合法用法 |
| **D19** | 主按钮给谁 | **偏离 hanxi：给「截图」** | hanxi 把 primary 给了"打开设置面板"（`adapters/airsnip.ts:60-72`），理由是日常截图走上游 F1。但机主抱怨的正是"页面不告诉我能干什么"，把"截图"提为主钮更贴合用途。**这条是我主动偏离参照系，需要你认可** |
| **D20** | 本地导入是否本轮一起做 | **一起** | 它是断网/未装闭环的另一半 |
| **D21** | 是否给"截图"加托盘直达 | **加**，且只给 shot/launch | hanxi 刻意不给 pin 和退出（`module.go:101-113`），理由：pin 无判据、退出应交上游托盘 |
| **D22** | 动作按钮要不要图标 | **先文字** | 避开 hanxi #136"跨端图标名册不同步→静默回退"那类坑 |
| **D23** | AirSnip 页要不要保留任何日志区 | **不保留** | 它无 stdout 面；hanxi 同样不放（`adapter.log` 仅服务型模块用） |

## 七、与第一稿的差异（诚实记录）

| 我原本的设计 | 取证后的修正 | 依据 |
|---|---|---|
| 上下两区同屏 | 两页签（控制台 / 版本管理） | `ManagedConsoleShell.vue:91-99` |
| 日志区默认折叠 | 日志区**按能力直接不显示** | `adapter.ts:632-637`（仅 ddnsgo/frpc 声明 log） |
| 未装时主操作 = "安装最新版"按钮 | 未装时主操作**直落版本页**，不在控制台页铺安装钮 | `store.ts:321-327` |
| 状态 4 档够用 | 需 7 档 + "不可确认"降级档 | `ManagedControlBar.vue:56-64,105-108` |
| 动作成功=命令投递返回 ok | 动作成功=**复探判据窗出现**；无判据者如实标"尽力投递" | `instance.go:206-234`、`prober.go:26-27` |
| 版本区一张表 | 已装卡 + 远程六列表 + 分通道错误 | `ManagedVersionPanel.vue:160-357`、`SnipasteView.vue:57-93` |

## 八、明确不在这份设计内

界面视觉重做、全局标签条、模块内多页签泛滥（除"用/管"两族外一律不加）、把 AirSnip 特例硬编进通用组件、上游 F1/F3 热键接管（属上游，hanxi 也没接）。
