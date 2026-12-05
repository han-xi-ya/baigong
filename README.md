# 百工 (Baigong)

Rust + Slint 重构 Hanxi。**波 0 骨架可运行,尚未完成验收**:workspace、托盘、单实例、命令事件泵、下载校验/解包/事务落位和进程托管已有实现;AirSnip 是首个贯通模块。其余功能按 [PLAN.md](docs/refactor/PLAN.md) 推进。

- 品牌:中文「百工」/ 英文 `Baigong`(《考工记》"百工之事,圣人之积也")
- 身份草案:`baigong.exe` / `io.baigong.desktop` / 数据根 `baigongdata/`
- 源项目:`E:\System\桌面\工具\hanxi`；当前源码业务身份全集53项，模块范围见功能表

## 重构动机(为什么值得再来一遍)

| 痛点 | 历史记录（本轮未复测） | 候选目标，待D18批准 |
|---|---|---|
| 体积 | exe约34.7MB（含内嵌字体） | release宿主≤15MiB，完整包另记 |
| 常驻内存 | 旧记录WebView宿主约480MB | 实际主窗空闲WS≤120MiB，采样方法见验收规范 |
| 运行时依赖 | 宿主依赖WebView2 Runtime | 百工宿主不依赖WebView2；上游依赖单独列明 |

明确不解决的:被托管工具自身的内存(如 OpenIDEA 的 1.6GB)与百工无关。

## 技术定案

- **后端**：Rust + tokio，Windows原生进程/窗口/注册表等平台层；沿用汉溪ADR-0004明文便携凭据，不恢复DPAPI机器绑定
- **UI**：Slint桌面原生渲染；现有骨架继续收口，实际边界见 [BASELINE.md](docs/refactor/BASELINE.md)
- **已排除**：Snipaste（D12）、内嵌终端；终端出口为获准的WindTerm/Termora
- **待决定**：软件包形态、网页入口、WSL深操作等，见 [DECISIONS.md](docs/refactor/DECISIONS.md)；推荐不等于批准

## 开发与验证

```powershell
cargo run -p bg-app --bin baigong
cargo xtask check
powershell -ExecutionPolicy Bypass -File scripts/preview.ps1
```

热预览首次安装或换机器时加 `-Install`。脚本固定使用 Slint Viewer 1.19.1、winit 软件渲染、`--auto-reload` 和 [ui/preview.json](ui/preview.json) 中的明确样例数据。保存 `.slint`、被导入的组件或样例 JSON 后自动刷新,无需重新编译 Rust。预览只展示 UI,安装/卸载/启停等按钮不接业务后端;后端联调仍运行实际应用。

窗口截图使用物理像素,避免 125% DPI 下误裁窗口:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/capture-window.ps1 -ProcId <应用PID> -Out <绝对PNG路径>
```

最近代码验证：托管请求、回执与下载进度通过请求编号关联，回执保留操作类型；只有总览结果更新版本表。动作成功后明确刷新状态，失败保留版本并解除禁用，同模块重复操作在 UI 和后端两处拦截。卸载确认绑定模块与版本，支持取消/Esc，运行中的自有或外部实例会阻止卸载。`cargo xtask check` 已通过；原生 AirSnip 界面验证了启动回执、确认/取消、外部实例卸载拒绝与失败恢复。联网下载测试默认跳过，现场外部实例保持存活，完整验收范围见 [PLAN.md](docs/refactor/PLAN.md)。

阶段 2 已落地：页面状态按页归属（`state.slint` 的 `enum Page` + `HostedState`/`SettingsState` global，根属性 20 → 实测 15 个 in/out + 6 个 out 派生量（2026-12-06 复核更正：原记「8」是路由/弹层核心属性的口径，不是总数；台账数字要能复跑））、设置页可用（浅色/深色/跟随系统即时生效并落盘 `state/app.json`，重启恢复，落盘失败只报错不回滚）、"打开数据目录"与日志行复制都有真实行为与反馈、首页/搜索/侧栏进入同一模块走同一条 `open` 命令。真机冒烟验证了切页、点击命中、深浅两档渲染与重启恢复（`cargo xtask check` 通过；联网下载测试默认跳过）。

阶段 4 实测数据：release exe **10.09 MB**、空闲工作集 **20 MB**（关窗后台常驻 20.4 MB）——满足"首版 ≤15 MB / 常驻 ≤120 MB"，未达架构文档的 ≤8 MB 期望（差 2.1 MB，不阻塞验收）。真机全链已在 frpc 上走通「点击安装 → 10MB 真下载 → sha256 核对 → 落位 → 总览认账 → 点击卸载 → 零残留」；首次启动、重复启动礼貌退出、关窗隐藏后台存活均已验。本轮修掉三个真缺陷（下载镜像 URL 拼错、下载被 12s 总超时掐死、关窗隐藏实际变成进程退出，档案 #19/#20/#21）。
2026-12-06 复测（资源进闸后）：release exe **12.13 MiB**（预算 15 MiB，余量 2.87，`cargo xtask gate` 里 `gate(size)` 自动判）；空闲工作集新起实例 **28.6 MiB**（专用 13.3，线程 29），已跑了 35 分钟的实例 **47.7 MiB**（专用 22.3）——预算 120 MiB，`cargo xtask perf` 自动判。两条口径都写进了数字单源表（`exe-budget-mib` / `mem-budget-mib`）。

**待你动手（地基过线的最后三条）**：① S1 中文输入法 10 条勾选（`cargo run -p bg-app --bin spike --release -- s1`）；② 托盘双击恢复 + 右键「退出」实测；③ 若要补 AirSnip 自有实例的起停+卸载闭环，需先退出你正在运行的 AirSnip（我不会代杀外部实例）。

**尚未完成的地基**：通用信使实际协议（COPYDATA/命名管道目前明确拒绝，等首个需要它的模块实证后接线；openidea 的信使声明与文档记录互相矛盾，接它之前必须先实证）、U2 结构化命令载荷、U3 文案单源、特殊包形态（MSIX/MSI/NSIS/RAR5/7z，按模块获准再接）、`Source::Channels` 取列表、`Command::Quit` 真退出语义。不能把现有测试通过等同于波 0 完成。

## 详细规划与派工材料

| 文档 | 用途 |
|---|---|
| [功能模块表](docs/refactor/MODULES.md) | 53项逐模块子功能、价值、取舍建议、复杂度、前置和验收 |
| [执行计划表](docs/refactor/PLAN.md) | 近期执行清单、6阶段、27工作包、依赖、估工与并行边界 |
| [界面导航分析](docs/refactor/UI-NAV.md) | "要不要标签页"的取证与拆包：hanxi 实际没有全局标签页；百工不友好的三条根因（首页单向门/切页丢状态/状态单例）与 N1-N7 任务 |
| [AirSnip 页重设计](docs/refactor/UI-AIRSNIP.md) | 托管工具页样板：13 条可定位根因（工具动作缺失/日志空壳/本地失败拖垮整页等）、共享壳+两页签设计、T1-T9 拆包与 D18-D23 决策点 |
| [范围决策表](docs/refactor/DECISIONS.md) | 3种范围方案、22项决策、已定事项与批准记录 |
| [模型任务卡](docs/refactor/TASKS.md) | 可复制实施/验收提示词、文件所有权与任务完成条件 |
| [独立验收标准](docs/refactor/ACCEPTANCE.md) | 正常/失败/取消场景、实际命令、证据要求与性能口径 |
| [数据迁移表](docs/refactor/DATA_MIGRATION.md) | 格式兼容、凭据、外部目录、系统副作用与回退 |
| [现状与风险基线](docs/refactor/BASELINE.md) | 已有/未接线，区分历史验证与本轮静态判断 |
| [重构总览](docs/refactor/REFACTOR.md) / [架构参考](docs/refactor/ARCHITECTURE.md) | 目标、边界及早期设计订正 |
| [数字闸门现状](docs/FACTS.md) | 旧代码规划锚点说明，不能当作源模块数或完成率 |

规划与派工材料由文档轮次维护；代码轮次（阶段 1、2、3）已完成命令回执关联、页面边界与设置页、更新雷达与失败清理，未实施新模块。模块开工前仍由机主决定范围；后续模型先读现状基线与对应任务/验收组。
