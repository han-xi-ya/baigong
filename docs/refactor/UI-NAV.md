# 界面导航任务分析：要不要上标签页

> 触发：机主反馈"界面不人性化、不友好，换窗没必要，是不是该考虑用标签页，参考 hanxi"。
> 本文只做分析，不含实现。取证日期 2026-12-04，hanxi 侧结论来自只读扫描（每条带 `文件:行`）。

## 一、先纠正参照系：hanxi 没有全局标签页

| 层 | hanxi 实际做法 | 出处 |
|---|---|---|
| 应用级 | **单页切换**：`activeRoute` 一个字符串，主视口单出口，无标签条、无多页并存 | `frontend/src/App.vue:29,153-160` |
| 模块级 | **模块内固定页签** `MainTabNav`：每个视图自己写死 2-3 个标签，只有 key+label，**没有图标、不能关闭、不能增删** | `components/ui/MainTabNav.vue:12-13`，消费面 `FrpcProjectsView.vue:551`、`EnvCheckView.vue:493` 等 |
| 标签条能力 | 溢出滚动/拖拽排序/中键关闭/右键菜单/新建入口/快捷键：**全部未实现** | 全仓 0 命中 |
| 标签落盘 | 不落盘；连当前路由也不存，**重启恒回首页** | `App.vue:29` |

所以"参考 hanxi 做标签页"这个参照里，**hanxi 让界面显得友好的三样东西其实不是标签页**：

1. **切页不丢状态** —— `KeepAlive :max="10"`（Vue 白送）：切走是失活不是销毁，输入、进行中状态、DOM 全留。
2. **快速回页有别的办法** —— 侧栏"工作台：常用与最近使用"（`AppSidebar.vue:203-206`）+ 命令面板 Ctrl+K + 浏览态数字键 1-9 直达（`CommandPalette.vue:211-243`）+ `recentRoutes` 最多 6 条（`navGrouping.ts:76-98`）。
3. **功能区拆在模块内页签** —— 只在真需要分区的模块出现（frpc 项目/实例/日志、envcheck、sshkeys…）。

**做真标签页 = 做一个 hanxi 都没有的东西。** 而且更说明问题的是：**hanxi 被机主抱怨"不好用"时，选择的从来不是加标签**。仓内实录（`docs/plans/PLAN_REMAINING_WORK.md`）：

| 抱怨 | hanxi 的实际解法 | 出处 |
|---|---|---|
| 轮盘"实在是不好用"（字多看不清/不知选没选中/配置要跳另一页改） | 重做轮盘本身（八痛点逐条收口），不是加导航层 | `:69` |
| usbipd 难用 | 判定"病灶 = 概念负担而非功能缺失"→ 一键直通重做 | `:95` |
| 内嵌终端入口太深 | **四档入口平铺直开，原「新建」下拉退役**（机主直接要求） | `docs/PRD.md:56` |
| 找模块慢 | 命令面板 Ctrl+K + 浏览态数字键 1-9 直达；常用 + 最近使用 | `CommandPalette.vue:211-243`、`navGrouping.ts:74-96` |
| 高频动作还要先进主窗 | 干脆绕开主窗：剪贴板浮层热键、轮盘、托盘直达 | `docs/PRD.md:53,57-59` |
| 未装状态谎报"未运行" | 修状态语义 + 主操作深链直达版本页 | `:107`、`ManagedConsoleShell.vue:89` |

**全仓 grep `openTabs`/标签页：只命中模块内 `MainTabNav` 与"外部应用二次拉起=多开"的进程语义，无一处实现或规划全局标签条。** 定位句也钉在收敛方向："用一个可信入口管理常用工具"（`docs/PROJECT_STRATEGY.md:39`）。

还有一条反面证据值得警惕：**模块内页签有"吸附杂项"的实证引力** —— portscan 曾把 SSH 检查面板长在自己页签里（"再加一个 tab 也照此挂进来"），最后被迫搬出成独立模块 `sshkeys`，页签 3→2 收缩（`:1505-1507`、`docs/FACTS.md:35`）；而 WSL 页签化后，机主仍报"WSL 页签界面问题"（`PLAN_REMAINING_WORK.md:82`，只登记未修）。**说明页签不是"不友好"的解药，用错地方反而加重概念负担。**

## 二、百工现在到底哪里不友好（能定位到代码的，才叫问题）

| # | 事实 | 证据 | 严重度 |
|---|---|---|---|
| P1 | **首页是单向门**：点进任何模块后，界面上没有任何路径能回工作台。侧栏只有模块列表 + 设置，品牌"百工"不可点，`Page::Home` 只在"从设置页返回且此前没进过模块"时才可达 | `ui/ui_lib/slint/components/navrail.slint`（无首页项、brand 无 TouchArea）+ `crates/bg-app/src/pump.rs:295-299` | **这是 bug，不是体验问题** |
| P2 | **切页即丢状态**：换一个模块就把版本表、运行日志清空并重新联网拉；日志读了一半被抹掉 | `pump.rs` open 分支 `versions.clear()` / `logs.clear()` / `reset_hosted_page()` | 高（hanxi 靠 KeepAlive 没这问题） |
| P3 | **结构上只有一份托管页状态**：`HostedState` 是全局单例，不是每模块一份 → 想同屏开两个模块，物理上做不到 | `ui/ui_lib/slint/state.slint` global 单实例 | 高（是 P2 与标签页的共同根因） |
| P4 | 没有"最近使用"，也没有键盘直达；找模块只能扫侧栏 | 对照 hanxi `navGrouping.ts:76-98` | 中 |
| P5 | 操作反馈写在版本滚动区内部，列表一滚就看不见 | `components/hosted-console.slint` 消息在 ScrollView 内容里 | 低 |

**结论：P1 是缺陷，P2/P3 是与 hanxi 的真实差距。这三条修完，"不友好"的大头就没了，且都不需要标签页。**

## 三、两个方案

### 方案 A：对齐 hanxi（推荐先做，不含标签条）

| 项 | 内容 | 成本 |
|---|---|---|
| A1 | 修可达性：侧栏固定加「工作台」项（+ 品牌可点回首页）；从模块页能一步回首页 | 小 |
| A2 | **每模块状态分仓**：Rust 侧按模块持有各自的版本模型/日志/状态/进行中操作；切页不再清空，后台事件继续累积到不属于当前页的仓里；回到该页直接看现成的 | 中（架构级，唯一有风险项） |
| A3 | 最近使用（≤6，落盘）+ 命令面板数字键直达；侧栏顶部显示"常用与最近" | 小 |
| A4 | 模块内页签组件（`MainTabNav` 对应物），只给真需要分区的模块用（frpc/envcheck/sshkeys 类），**不是所有页面都挂** | 中（组件）+ 小（每模块） |

### 方案 B：真标签页（超出 hanxi）

在 A2 之上再加：标签条（可关、溢出、中键关闭、拖拽排序、上限 LRU、重启恢复）。

- **有利条件**：Slint 自带 `TabWidget`（fluent/material/qt/cupertino/cosmic 五种样式都导出，`i-slint-compiler/widgets/*/std-widgets.slint:20`），标签条、键盘 ←/→/Home/End、a11y 角色都是现成的，比从零造省一截。**但"非选中标签的内容是否留在组件树里（即状态是否天然保活）"我尚未实测**，只从源码结构推断；排期前必须先验这一条，它决定 B 的真实成本。
- **不利条件：保活模型是有价的，hanxi 为此交过的税，百工一样都得交**（且 Slint 没有框架白送）：

| hanxi 的税 | 症状 | 出处 | 百工对应要做的 |
|---|---|---|---|
| 失活页监听四斩 | B 页按 Esc 把隐藏 A 页的浮层幽灵收起 | `#117`、`useWindowKeyListener.ts:1-25` | 确认层/搜索面板按"页"归属，失活页的快捷键必须摘 |
| 切页停表铁律 | 页面切后台绝不空转（否则 N 个模块后台齐打网络） | `usePolling.ts:18-19,75-77` | 保活的模块页，其探活/刷新定时器要随失活停、激活补一帧 |
| 缓存实例的副作用回收 | 切走时 uptime 归零回仓、终端断通道不断进程 | `managed/store.ts:19`、PRD:56 | 每模块状态分仓时要定义"失活 ≠ 停止托管" |
| 双钩子重复刷新 | onMounted 后必跟 onActivated，双刷要去重 | `#11` | 切回页面不得重复发 Overview |
| 滚动语义真相 | **hanxi 没有 per-route 滚动恢复**（页面滚动住在共享 `.content-area`），只有组件内部滚动容器随缓存实例保留 | `#87`、`App.vue:24` | 别把"滚动位置记忆"当目标写进验收，那是伪需求 |

  hanxi 靠 Vue 白送 KeepAlive + 上面这几条自研纪律补漏；**百工是"缓存池 + 生命周期 + 纪律"三样都要自己写**。
- **风险**：A2 没做之前做 B，等于把"只有一份状态"的缺陷乘以标签数，状态会互相串。

### 依赖顺序（关键）

**A2 是 A 和 B 的共同前置，也是唯一动架构的一项。** 先做 A2；A1/A3 顺手就完；**B 要不要做，等 A2 落地后看"是否真需要同屏多模块"再定** —— 大概率那时痛点已经消失。

## 四、拆包（可直接派工）

| 编号 | 任务 | 主要触及 | 验收判据 | 成本 | 前置 |
|---|---|---|---|---|---|
| N1 | 侧栏加「工作台」固定项 + 品牌可点；`Page` 路由补 home 入口 | `navrail.slint`、`main.slint`、`pump.rs` | 从任意模块一步回首页；键盘可达；回归场景断言"进模块后仍能回 home" | 小 | 无 |
| N2 | 托管页状态按模块分仓（Rust 持 `module → 状态+模型`），切页不清空 | `state.slint`、`pump.rs`、`bootstrap.rs`（事件归属） | 切走再切回：版本表/日志/进行中操作仍在；日志不被抹；切回**不重复发 Overview**；A 模块的进行中操作不被 B 页回执干扰；**失活页不得有后台轮询**（对齐 hanxi"切后台绝不空转"） | 中 | 无 |
| N3 | 失活页生命周期纪律（照搬 hanxi 踩坑）：切走的页，其浮层/键盘监听不得影响当前页 | `main.slint` 弹层、`pump.rs` | 在 B 页按 Esc 不会收起隐藏 A 页留下的确认层；同一条快捷键只作用一次（hanxi #117 四斩同族） | 小 | N2 |
| N4 | 最近使用（≤6，落 `state/app.json` 或独立键）+ 侧栏"常用与最近"分区 + 命令面板 1-9 直达 | `pump.rs`、`navrail.slint`、`settings.rs` | 重启后最近使用仍在；点模块顺序变化时置顶逻辑正确 | 小 | 无 |
| N5 | 模块内页签组件（固定标签集、胶囊条、←/→ 与 Home/End 键盘导航、深浅色自适应） | 新 `components/tab-strip.slint` | 键盘可切换；深色下对比度不破；**无关闭钮**（对齐 hanxi 语义）；**准入规则写进文档：只允许"同模块内的并列功能族"，禁止吸附杂项**（hanxi portscan 塞 SSH 最终被迫搬出是实证反例） | 中 | 无 |
| N6 | 首个页签消费者：frpc（项目 / 实例 / 日志）——注意 frpc 方言本身尚未接线，此项应随 frpc 获准接入一起做 | `views/` 新方言页 | 三个页签切换不丢各自状态；不硬塞给不需要分区的模块 | 中 | N5、frpc 获准 |
| N7 | （可选，B 方案）全局标签条：可关、上限 10、中键关闭、重启恢复 | `main.slint`、`pump.rs`、`state.slint` | 见决策点 D13/D14/D16 拍板后才排期 | 大 | N2 |
| N8 | **两层导航（分组）**：侧栏单层平铺 → 六组折叠式两层（方案 A，见 §八） | `bg-modules/registry.rs`(GROUP_META 单源)、`navrail.slint`、`pump.rs`(8 个 nav 读写点 + 选中态改 id)、`state.slint`、`settings.rs`、`ui_navigation.rs` | 50 模块时一屏见底；折叠状态重启仍在；组内已装/在跑置顶；hidden 不进计数只由 Ctrl+K 穿透 | 中（0.5–1 人日；B 双栏另计 1.5–2 人日） | 无 |
| N9 | **模块真图标**：首页卡片与组内行按模块显示厂商真图标，取材直接来自 hanxi 仓（见 §九） | `ui/ui_lib/slint/assets/apps/`(入库 PNG)、`ui_lib/src/lib.rs`(id→Image 表)、`module-card.slint`、`navrail.slint`、`pump.rs`(卡片/nav 注入)、`bg-modules/registry.rs`(icon 字段或 id 直用) | 认脸可用；缺图回落 generic 矢量**不伪造**；三家 `rt:` 厂商图标**不入库**；懒激活零触发 | 小（0.3–0.5 人日）；`rt:` 提取轨另计 1–2 人日 | 无（与 N8 同期最省） |
| N10 | **悬停文字说明**：鼠标停在 nav 行上，浮出该模块一句话说明（见 §十） | `bg-modules/registry.rs`(`description` 字段)、四份 `spec.rs` 文案、`navrail.slint`(RailRow has-hover)、`state.slint`(`NavTip` global)、`main.slint`(顶层 `PopupWindow`)、`pump.rs`(文案注入 + 计时) | 悬停 300–500ms 出浮层、离开即收；**不抢焦点、不进 Tab 序**；不干扰 Ctrl+K/Esc；深浅两档各出图取证 | 小（0.5 人日） | 无（与 N8/N9 同期只动一次 RailRow） |

## 五、需要你拍板的决策点

| 编号 | 议题 | 我的默认建议 | 理由 |
|---|---|---|---|
| **D13** | 要不要上全局标签条 | **先不做**，做 N1-N4 | hanxi 没有；机主痛点 P1/P2/P3 都不需要它 |
| **D14** | 是否需要"同屏多个模块并存" | **暂不** | 目前只有 3 个模块，并存需求未验证 |
| **D15** | 切页保活上限 | **10**（照 hanxi `KeepAlive :max`） | 超上限的页销毁，避免内存无上限 |
| **D16** | 标签/页面状态是否重启恢复 | **不恢复**，只恢复"最近使用" | hanxi 明确不落盘路由，重启回首页；恢复页面会引入"幽灵页"对账成本 |
| **D17** | 模块内页签的准入规则 | **只给"同模块内并列功能族"**（frpc 项目/实例/日志这类），禁止把别的能力长进别人页签 | hanxi portscan 塞 SSH 面板 → 被迫搬出成独立模块、页签 3→2 收缩（`#117` 同文档区 :1505-1507） |
| **D30** | 两层导航的形状（详见 §八，已登记 DECISIONS.md §8） | **方案 A 折叠式两层**；默认展开策略 = **记住上次展开的组**（落盘）；组内排序 = **已装/在跑置顶** | B 双栏（56px 图标 rail + 168px 二级面板）暂不做：`Theme.rail_w` 一变，页容器实宽就变，版本表七档折叠阈值要按新实宽重算重出图（档案 #25 的实测账），买的是观感不是可用性 |

## 六、我的建议：先做 N1，再评估 N2

- **N1（首页可达）是修 bug，不该排在任何方案后面**——现在点进模块就回不了工作台，这条无论如何都要马上修。
- **N2（每模块状态分仓）才是"友好"的真正来源**，也是 A/B 共同的地板。做完 N1+N2，切页体验就和 hanxi 同级了。
- **N4（最近使用 + 数字键直达）成本最低、体感最明显**，hanxi 正是靠它分担了"多标签"要解决的需求。
- **标签条（N7）建议这轮不做**：它不解决 P1/P2/P3 任何一条，且要先实测 Slint `TabWidget` 的保活语义才谈得上估成本。

## 七、明确不在这份分析范围内

界面视觉重做、logo 定稿、拖拽分屏、多窗口、把设置页拆成多 tab —— 都不解决 P1/P2/P3，别混进这一轮。

## 八、两层导航（N8）：**2026-12-05 已实施**（方案 A 折叠式；见 BASELINE §2.5.4/§2.5.7）

> 触发：机主问「hanxi 那边是两级菜单树、两层，baigong 这边是一层，两层好改吗？工期多久」。
> 本节记的是记账期的结论 + 实测依据 + 草图 + 两个已定细节；**2026-12-05 已按本节形状实施**（实现记录见 BASELINE.md §2.5.4/§2.5.7/§2.5.11，验收见 ACCEPTANCE.md §11 A-NIGHT/08·10）。

### 8.1 结论：好改，且现在最便宜

单层的问题不是难看，是**装不下**：`Theme.row_h = 40px`（theme.slint:113），51 个候选模块 = **2040px**，窗口高 720 → 要滚 2.8 屏。两层折叠态 = 工作台 + 6 组头 + 底部块 ≈ 300px，一屏见底。现在 4 个模块看不出痛，等第 8–10 个模块接进来再改，回归断言面翻倍 —— 属于「搬家前砌隔断」那一族。

### 8.2 三条实测依据（不是推断）

| # | 事实 | 证据 |
|---|---|---|
| 1 | **数据面已经就位**：百工 `CatalogEntry.category` 的六个取值 `efficiency/desktop/network/developer/system/media`（registry.rs 注释词表）与 hanxi `GROUP_META` 六个 `NavGroup` 键逐字相同（hanxi `constants/navigation.ts:15-21`）；已注册四模块的归属与 hanxi `MODULE_GROUP` 表**全等**：frpc=`network`(该文件 :190)、flclash=`network`(:199)、airsnip=`desktop`(:225)、openidea=`developer`(:233)；百工侧对应 `crates/bg-modules/src/{frpc,flclash,airsnip,openidea}/spec.rs:217/332/540/244`（grep 实测）→ **spec 一个字不用改** | 两侧同文件行号（#27 纪律：判据优先符号名，行号只作取证） |
| 2 | **Slint 1.19 结构体字段可以是数组**（嵌套模型合法，不需要"平铺 + 分组"两份账 = 档案 #2 的同一事实两处表达）。验证方式：`state.slint` 临时加 `export struct ProbeGroup { key: string, items: [ProbeLeaf] }` → `cargo build -p ui-lib` rc=0 → 探针已还原，工作树干净 | 本次会话实测 |
| 3 | **路由不动**：`Page::hosted` 按 module id 走（`state.slint:9` 枚举 + 泵按 id 写页仓 N2），分组只是左栏的呈现层 | `main.slint:63,164` |

### 8.3 改动面（四处，带实测面积）

| # | 位置 | 内容 | 量 |
|---|---|---|---|
| 1 | `bg-modules/src/registry.rs` | `GROUP_META` 六组单源（key/title/desc/icon/order）+ category 合法性闸：未知键 → `other` 兜底组，**只进二级、不占六个栏位**（照 hanxi `navGrouping.ts:23,57-60`） | ~60 行 + 2 测 |
| 2 | `components/navrail.slint` | `for it[idx] in root.items`（现 :184）→ 组头 + 组内行；组头复用现成 `RailRow` 的焦点域写法（Tab 停得上、Enter/Space 折叠）；`Glyphs`（button.slint:79）补 6 枚 path —— hanxi 是 24 网格、百工是 16 网格，但 Slint `Path` 有 `viewbox-*`，**不用重算坐标** | ~150–180 行 |
| 3 | `bg-app/src/pump.rs` | `seed_catalog` 造分组模型（:519-538）；**8 个 `get_nav_items` 读写点**（:835/1194/1212/1444/1553/1723 + set）收进一个 `nav_write(win, module, f)` 定位器；选中态 `selected_nav: int` → `selected_module: string`（5 处 set + main.slint:64,109 + `ui_navigation.rs` 5 处断言）—— 平铺下标与嵌套模型并存必然漂，不留 | ~120–160 行 |
| 4 | 持久化 + 闸 | 折叠状态进 `state/app.json`（`settings.rs` 已有 theme/terminate_no_ask 两条键，加 `nav_open_groups`）；`ui_navigation.rs` 现有 24 处 nav 断言跟形状改 + 新增 4–6 条（分组单源/折叠持久/组计数/hidden 穿透）；出图复验（specimens + 按 #25 纪律改 `min-*` 取证） | ~200 行 |

### 8.4 两档与连带账

| 档 | 形状 | 人日 | 本会话连续做 | 连带账 |
|---|---|---|---|---|
| **A 折叠式两层**（定） | 保持 `Theme.rail_w = 200px` 单栏，组头点开是组内行 | 0.5–1 | 2–3 小时 | 页容器实宽不变 → 版本表七档折叠阈值（`version-table.slint` 由列宽推导那套）**不用重算** |
| B 对齐 hanxi 双栏 | 56px 图标 rail + 168px 二级面板 | 1.5–2 | 4–6 小时 | `rail_w` 一变，容器实宽就变（现账：窗宽 − 200 − 1 − 32 = 窗宽 − 233，#25 实测），七档阈值全部重算 + 重出图复验；另加「组内 0/1 项」窄栏观感。A 的分组单源/嵌套模型/选中态改 id 在 B 全量复用，不浪费 |

### 8.5 草图（按真实 token：chrome `#e9f5f5`、selected `#e2f1f0`、teal `#0d8284`、row_h 40、font_md 13）

```
① 首次启动（无记忆 = 全折叠）                  ② 日常（记住上次开着「网络与传输」）
┌ 百工 ────────────────┐ ┌ 首页（不动）─────┐  ┌ 百工 ────────────────┐ ┌ frpc 托管页 ───┐
│ ▣ 工作台      ←选中  │ │ 卡片流           │  │ ▣ 工作台             │ │ 版本表 / 日志  │
│──────────────────────│ │                  │  │──────────────────────│ │ （不动）       │
│ ◈ 网络与传输     2 ▸ │ └──────────────────┘  │ ◈ 网络与传输     2 ▾ │ └────────────────┘
│ ◈ 系统管理       0 ▸ │                      │   ● frp 联调    运行 │ ← 已装/在跑置顶
│ ◈ 桌面增强       1 ▸ │                      │   ◇ FlClash 代理     │ ← 未装沉底
│ ◈ 效率办公       0 ▸ │                      │ ◈ 系统管理       0 ▸ │
│ ◈ 媒体影音       0 ▸ │                      │ ◈ 桌面增强       1 ▸ │
│ ◈ 开发者工具     1 ▸ │                      │ ◈ 效率办公       0 ▸ │
│──────────────────────│                      │ ◈ 媒体影音       0 ▸ │
│  Ctrl+K 搜索         │                      │ ◈ 开发者工具     1 ▸ │
│  ⚙ 设置              │                      │──────────────────────│
└──────────────────────┘                      │  Ctrl+K · Esc 回工作台│
                                              │  ⚙ 设置              │
                                              └──────────────────────┘
③ 规则与键盘
Tab 顺序：工作台 → 组头(逐个) → 组内行(逐个) → 设置     Enter = 进页 / 折叠
计数 = 组内模块数；hidden 模块不进计数、只由 Ctrl+K 穿透
category 不认识 → other 兜底组：只出现在二级列表，不占六个栏位
焦点环同按钮档（teal α.8 浅 / α.65 深，navrail.slint:28-30 现成）
```

### 8.6 两个已定细节（机主 2026-12-04 点选）

| 项 | 定 | 落地位置 |
|---|---|---|
| 默认展开策略 | **记住上次展开的组**（落盘 `state/app.json`；无记忆时全折叠） | `settings.rs` 新键 + `pump::restore_*` 同一条恢复链（与 theme 同族，不另起机制） |
| 组内排序 | **已装/在跑置顶，未装沉底** | 判据用 `Tree` 已装事实 + 实例档，**不在 UI 侧另算**（排序输入 = 泵已有的 badge 数据源，一处一份） |

### 8.7 状态

`已实施`（2026-12-05 夜间）。形状与两处细节按 D30（`DECISIONS.md` §8）落地，拆包见 §四 N8；同族顺手项 N4（最近使用 ≤6 + 面板 1-9 直达）**同期已落**：数据口 `settings::recent_modules`/`push_recent`（MRU ≤6 落 `state/app.json`，与主题/折叠/通知四键互不抹）、数字键在 `main.slint` rootkeys（Slint 1.19 的 string 没有 `to-number`，实测后写逐位对照表，结果不足该位一律 reject）。**N4 仍欠两件**：侧栏「常用与最近」分区（navrail 侧呈现，数据已就位）、数字键的键事件注入验证（本轮没有 UI 侧注入件）。

## 九、模块真图标（N9）：**2026-12-05 已实施**（入库四张真 PNG + 三轨口径 + 红线钉闸；D42 更正过一条假归属）

> 触发：机主「要像 hanxi 那样，把每个工具的图标给加上，可以直接从 hanxi 去拿，图标往往更容易找到。这个先不做，记账即可」。
> 这条与 §八 是同一个痛点的两半：分组解决"装不下"，图标解决"认得出"。

### 9.1 hanxi 侧实测（取材源就是它，不重画）

| 事实 | 证据 |
|---|---|
| 入库真图标 **29 张 RGBA PNG**（48–64px，合计 **136K**），覆盖 29 个模块（含已砍的 snipaste，取时按百工范围筛） | `hanxi/internal/app/appicons/*.png`（`file` 抽样：airsnip 64×64、frpc 48×48） |
| 三轨口径：`app:<id>` 入库 PNG / `i:<name>` 矢量在册 / `rt:<id>\|<fallback>` 运行期本机提取 | `hanxi/frontend/src/constants/navigation.ts:256` 注释 + `MODULE_PRESENTATION` 表 |
| `rt:` 只有三家：rammap / recordly / openidea | 同文件 :278,286,311 |
| 提取服务：进程内缓存 + 源文件 size/mtime 指纹失效 + 负缓存；不可用如实回 error，前端回落矢量 | `hanxi/internal/app/runtimeicon_service.go`（115 行）+ `packages/go/peicon`（576 行 + 测试 322 行） |

### 9.2 必须继承的两条红线（不是风格问题）

1. **三家厂商图标永不入库、不随发布物分发**：只在运行期读机主本机已装的官方 exe 提取，结果**仅存进程内存**，不落盘、不进前端构建产物（hanxi `runtimeicon_service.go:6-9` 原注 + `docs/THIRD_PARTY_NOTICES.md`「运行期本机提取」节）。
2. **缺图不许伪造**：heukms 上游无 LICENSE 且主程序名带商标，hanxi 刻意不入库真图标，按纪律回落 generic 徽标（`navigation.ts` 表内原注）。百工同样：没有合规来源就画通用徽标，**不做"看起来像"的假图标**。

另有门语义一条要照搬：图标是纯展示元数据，只要求「已装 + 未停用」，**绝不触发懒激活** —— hanxi 原话「为绘一枚徽标叫醒睡眠模块（OnInit 起轮询/建资源）是不可接受的副作用」。

### 9.3 百工侧现状（实测缺口）

| 位置 | 现状 |
|---|---|
| `components/module-card.slint:22-30` `struct ModuleCard` | 字段只有 `id/name/category/status/installed/latest/pre/hidden`，**无图标位** |
| `components/navrail.slint:23-28` `struct NavItem` | `id/name/status/has_update`，**无图标位** |
| `components/button.slint:79` `global Glyphs` | 12 枚矢量 path（16 网格），没有厂商图标 |
| 资产 | 只有 `ui/ui_lib/slint/assets/logo.png`（128×128，窗口/托盘用），无 apps/ 目录 |

### 9.4 一个必须提前定的技术点（Slint 特有）

`@image-url` 是**编译期静态路径**，不能按运行期 module id 拼路径取图。两条路：

- **(a) 编译期内嵌 `id → slint::Image` 表**（默认选这条）：PNG 进 `ui/ui_lib/slint/assets/apps/<id>.png`，`ui_lib/src/lib.rs` 用 `include_bytes!` + `png` 解码 + `Image::from_rgba8` 建表（与 `trayicon.rs` 同一条解码链，已有先例）。零运行期 IO、单文件便携不破；代价 ≈ +136K 体积（相对 11.43 MiB 发布件可忽略）。
- (b) 随包 `assets/` 目录 + `Image::load_from_path`：体积最省，但**破坏单文件便携**，与百工发布形态冲突，不选。
- `rt:` 提取轨（若将来做）：需要 bg-win32 侧 PE 资源解析（对应 hanxi `peicon`）+ 进程内存缓存 + 指纹失效 + 负缓存，并**先定「运行期内存缓存」这一新形态在百工的口径**（今天所有资产都是编译期内嵌，这是新增形态，不是搬运）。

### 9.5 工期与状态

| 项 | 内容 | 量 |
|---|---|---|
| N9 主体 | 从 hanxi 取 29 张（按百工范围筛掉 snipaste 等已砍项）→ 归一尺寸/透明检查 → 内嵌表 → `ModuleCard`/`NavItem` 加 `icon` 字段 → 卡片与组内行渲染 → 缺图回落 generic | **0.3–0.5 人日** |
| N9-rt | `rt:` 三家运行期提取轨（PE 解析 + 内存缓存 + 门语义 + 回落） | **1–2 人日**，且属许可敏感面，动工前单独报一次口径 |
| 状态 | **已实施**（2026-12-05；机主 12-04 只要求记账，12-05 夜间批准开工）。与 N8 同期做最省：两层导航的组内行本来就要重排，图标位一起加，避免两次动 `NavItem` 契约 |

## 九之补、N4「命令面板 1-9 直达」：**2026-12-06 先更正为分支不可达，再追问出"这不是机主提的需求"**（见 DECISIONS D51）

机主原话：「面板1-9？这个我啥时候安排了？新加的功能吗」。查账：他提的是 D30 两层导航，`1-9 直达` 是本分析件
§四 N4 行里"顺手带上"的对齐项，引的 hanxi `CommandPalette.vue:211-243` **未经实证**。所以默认处置从"修"改成**"删"**
（等机主一个字确认）；最近使用 MRU 与「常用与最近」分区不在删除范围，那半条有独立价值。


原文写「直达逻辑已实现，缺一条自动化」。自动化闸建好后当场红：面板一开，焦点链落到
`search-palette.slint` 的 `LineEdit`，数字被当正文吃掉，`main.slint:191` 的 `rootkeys` 1-9 臂
**收不到任何键事件**。所以这条在屏上从未成立 —— 取证链与三选一修法在 D51，闸门
`crates/bg-app/tests/palette_keys.rs` 现挂 `#[ignore]` 并写明理由，裁决后零改动转绿。


## 十、悬停文字说明（N10）：**2026-12-05 已实施**（`CatalogEntry.description` 单源 + 自绘 NavTip；气泡本体真机帧仍欠）

> 触发：机主「鼠标悬浮在某个菜单上的时候，要出现文字提示，好让别人知道这个模块是干嘛的。记账」。
> 与 §八（装得下）、§九（认得出）凑成第三半：**说得清**。

### 10.1 关键事实：这条在 hanxi 是 DOM 白送的，百工白拿不到

| 侧 | 实现 | 证据 |
|---|---|---|
| hanxi | 原生 HTML `title` 属性 + 运行期模板串，WebView2/浏览器自带 OS tooltip | `AppNavRail.vue:158` `` :title="`${g.title}（${g.count} 个模块${g.hasRunning ? '，有模块运行中' : ''}）`" ``；`AppSidebar.vue:309` `` :title="`${s.title} · ${s.desc}`" ``；`AppNavRail.vue:208` `:title="n.title"` |
| 百工 | **Slint 1.19 的 `Tooltip.text` 只吃 `@markdown("字面量")`，运行期拼的句子进不去**（已实测，报 "Expected string literal"）→ Tooltip 方案作废 | `navrail.slint:9-10`（文件头）与 `:65`（RailRow 注释）；`builtin_elements.rs:3682-3686` |

作废后当时的替代是把整句挂 `accessible-description`（`navrail.slint:66-71`）—— **屏读能读到，鼠标悬停仍然什么都没有**。机主要补的正是视觉这一半，不是重复劳动。

### 10.2 实现形状（四件，全有现成先例，不需要新造机制）

| # | 件 | 现成先例 |
|---|---|---|
| 1 | `NavTip` global：`show / x / y / text` | `state.slint` 已有 `HostedState`/`SettingsState` 两档页面态（U1 偿债的落点） |
| 2 | RailRow 的悬停位：`ta.has-hover` 已在用（选中/hover 底色就靠它，`navrail.slint:78`） | 现成，加一个回调/属性即可 |
| 3 | 300–500ms 延时计时器：**drop 即停**的 RAII 定时器 `pump::OnceTimer` 已存在 | `pump.rs` OnceTimer（KeepAlive 教训的封装） |
| 4 | 浮层容器：顶层 `PopupWindow`（不抢焦点、不阻塞） | 搜索面板与确认框都是 `PopupWindow`（`main.slint:150+`） |

### 10.3 数据面缺口（实测）

`CatalogEntry` 现有字段 = `id / name_cn / kind / wave / aliases / hidden / category`（`registry.rs:16-27`），**没有 description**。
hanxi 侧有现成取材源：`internal/extapi/module.go:72` `ModuleInfo.Description` 与 `catalog.go:215`（注释写明「展示描述（与 ModuleInfo.Description 同源，模块中心卡片/搜索消费）」）→ 逐模块取一行文案即可，不新写口径。
落地：`CatalogEntry` 加 `description: &'static str`，四份已注册 spec 各补一条；其余随模块接入逐条补（每模块 +1 行，与 `spec.rs` 同文件，不新增仪式）。

### 10.4 判据与红线（动工时逐条钉，别只写"能显示"）

1. **不抢焦点、不进 Tab 序**：浮层是纯呈现，`FocusScope` 不参与；现有 Tab 链（工作台 → 行 → 设置）不得多出一站。
2. **不得干扰 `main.slint` rootkeys 的 Ctrl+K / Esc**：Esc 现在关弹层面板，浮层若吃键就把「Esc 回工作台」顶掉 —— 与 §三 N3「失活页四斩」同族坑。
3. 悬停即收 + 计时器随行走 drop 即停：不得留常驻空转定时器（hanxi「切后台绝不空转」铁律的同一判据，见 §三表）。
4. 文案单源：`description` 只在 `CatalogEntry` 一份，UI 侧不得再写第二份（档案 #2）。
5. 配色走 Theme token（`surface_2`/`border_strong`/`text_1` 一档），深浅两档各出图；**取证必须按 #25 纪律临时改 `min-*` 再还原**，否则出图尺寸是假的。
6. 首页卡片副标题可复用同一条 `description`（`module-card.slint` 现在卡片上显示的是 `category` 文本 :107）—— 一处数据两处消费，不做两份文案。

### 10.5 工期与状态

| 项 | 量 |
|---|---|
| N10 主体（字段 + 4 条文案 + NavTip + RailRow hover + PopupWindow + 计时器 + 闸与出图） | **0.5 人日** |
| 其余模块文案 | 随模块接入逐条补，每模块 +1 行（不单独排期） |
| 状态 | **已实施**（2026-12-05；机主 12-04 只要求记账，12-05 夜间批准开工）。与 N8/N9 同期做最省：三者都落在 `RailRow`/`NavItem` 这一处，分开做要动三次同一契约 |
