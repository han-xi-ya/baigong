# 百工 (Baigong)

Rust + Slint 重构 Hanxi 的规划仓。**波 0 骨架已落盘**(workspace + 8 crate 边界 + Slint 三层,引擎为显式 todo 边界),功能实装按 [PLAN.md](docs/refactor/PLAN.md) 波次推进。

- 品牌:中文「百工」/ 英文 `Baigong`(《考工记》"百工之事,圣人之积也")
- 身份草案:`baigong.exe` / `io.baigong.desktop` / 数据根 `baigongdata/`
- 源项目:`E:\System\桌面\工具\hanxi`(Go 153k 行 + Vue 61k 行,55 个模块)

## 重构动机(为什么值得再来一遍)

| 痛点 | Hanxi 现状(实测 2026-12-03) | 目标 |
|---|---|---|
| 体积 | exe 34.7MB(其中内嵌字体 8.4MB) | 首版 ≤ 15MB |
| 常驻内存 | Hanxi 自身 WebView2 约 480MB | Slint 原生 ≤ 120MB |
| 运行时依赖 | WebView2 Runtime(系统组件) | 零外部运行时(字体用系统雅黑+随包子集) |

明确不解决的:被托管工具自身的内存(如 OpenIDEA 的 1.6GB)与百工无关。

## 技术定案

- **后端**:Rust + tokio;进程托管 windows crate(JobObject/CreateProcess/窗口消息);DPAPI/注册表/netsh 等价迁移
- **UI**:Slint(桌面原生渲染,无 WebView;决策依据见 REFACTOR.md §3)
- **明确砍掉**:内嵌终端(xterm.js 等价物,原生无解,唤起 WindTerm/Termora 替代)、代码编辑器面(如有)、WebView 系一切便利
- **待定砍项**:见 REFACTOR.md §5 决策点清单,共 6 项等你勾选

## 文档索引(docs/refactor/)

- [REFACTOR.md](docs/refactor/REFACTOR.md) —— 功能盘点、重构排波(含砍除建议)、目标项目结构、风险台账
- [ARCHITECTURE.md](docs/refactor/ARCHITECTURE.md) —— workspace 布局、概念映射表、Spec 抽象、UI 预算、spike 表
- [MODULES.md](docs/refactor/MODULES.md) —— 55 模块逐个盘点到子功能粒度,`☐` 勾选清单
- [PLAN.md](docs/refactor/PLAN.md) —— 周级排期、里程碑过线标准、决策登记
- [docs/FACTS.md](docs/FACTS.md) —— 数字单源(xtask facts 闸门的文档侧)
