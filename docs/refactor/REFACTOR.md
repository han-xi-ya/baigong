# 百工重构方案(文档先行,零代码)

> 状态:规划稿 v0.2(2026-12-03)。功能盘点数据来自 hanxi 仓库实测,非估算。
> 本文档只规划结构与顺序,**不创建任何源码目录**。砍项决策点集中在 §5,勾完再开工。
>
> **文档体系**(本文件是总览,细节分流):
> - [MODULES.md](MODULES.md) —— 55 模块逐个盘点到子功能粒度,`☐` 勾选清单
> - [ARCHITECTURE.md](ARCHITECTURE.md) —— workspace 布局、概念映射表、Spec 抽象、UI 预算、测试迁移策略、spike 表
> - [PLAN.md](PLAN.md) —— 周级排期、里程碑过线标准、并行分工与回退预案、D1-D11 决策登记

---

## 1. 现状盘点(汉溪 → 百工 的迁移面)

| 维度 | 实测数据 | 迁移方式 |
|---|---|---|
| 模块总数 | 55(35 托管 + 20 自建;modpath/omp 归环境检测线) | 逐模块按波次重建(§4) |
| 托管模块 | 35 个有 `version/`(GitHub/官网版本列表+下载+校验+解包) | **模式高度重复**→ Rust 侧抽一个通用 `HostedModule` 引擎,35 款各写一份"领域描述"(仓库名/资产正则/布局锚点),不再 35 份复制粘贴 |
| 进程托管 | 30 个有 `instance/`(JobObject 启停/探活/唤窗) | 同上,抽 `ProcessGuard` 通用件 |
| Win32 触点 | 143 个 API 符号,222 文件;JobObject 是绝对主角 | `windows` crate 全量覆盖,无缺口 |
| RPC 面 | 932 绑定方法 + 108 事件 | Slint 无生成器,按模块手写 `interface`(百工侧收敛到 ≤300 个:多数 CRUD 方法可合并为通用 `ModuleCall`) |
| 前端 | 170 组件 / 61k 行 Vue | **不复用**,Slint 重建;设计 token(青绿/紧凑)移植为 Slint theme |
| 测试 | 123k 行 Go + 46k 行 TS | 只迁"行为规格"(契约测试/fixture),不迁实现 |

**百工最大的架构红利**:Go 版 35 个托管模块是"同一骨架抄 35 遍"(每个 1500~3000 行),Rust 版收为 **1 个引擎 + 35 份 TOML/代码描述**,产品代码量预计 153k→40~55k 行。

---

## 2. 目标项目结构(规划,不创建)

```
baigong/
├─ Cargo.toml                  # workspace
├─ crates/
│  ├─ bg-kernel/               # 数据根、配置、日志、product 身份
│  ├─ bg-artifact/             # ★通用托管引擎:版本树/下载/校验/解包/事务(对标 packages/go/artifact,设计直接继承)
│  ├─ bg-process/              # ★JobObject 进程守卫、探活、唤窗(对标 instance/ 共性)
│  ├─ bg-win32/                # API 集中层:托盘/DPAPI/注册表/netsh/窗口消息(unsafe 全收口于此,其余 crate 禁止)
│  ├─ bg-modules/              # 55 模块的"描述+方言":每模块一个 feature 目录,只写领域差异
│  │  └─ src/{airsnip,frpc,...}/mod.rs + spec.toml
│  ├─ bg-rpc/                  # Slint↔core 消息路由(事件流+命令,替代 wails bindings)
│  └─ bg-app/                  # 装配根:托盘、生命周期、启动恢复
├─ ui/
│  ├─ main.slint               # 窗口骨架+导航
│  ├─ theme.slint              # 青绿 token 移植(唯一视觉单源)
│  ├─ components/              # 面板/表格/徽标/进度条 ≈ 40 个(170 Vue 组件收敛,多数是同构版本表)
│  └─ views/                   # 每模块 ≤1 个 view 文件
├─ data/                       # (运行时) baigongdata/versions|state|logs
└─ docs/adr/                   # 决策记录,继承 hanxi ADR-0001~0004
```

硬性纪律(从 hanxi 教训直接继承):
1. unsafe 只准出现在 `bg-win32`;
2. 托管引擎的事务/校验逻辑只准在 `bg-artifact`,模块方言不得绕过;
3. 每模块必须暴露 `update_check()`,纳入统一更新雷达(hanxi updatewatch 模式);
4. 目录命名兼容策略:`baigongdata/` 优先,首启检测 `hanxi` 旧根给迁移向导(ADR 待立,TROUBLESHOOTING #0 的教训)。

---

## 3. UI 选型结论(已定)

Slint。三关理由:中文渲染 Rust 系最稳、retained 声明式扛得住工作台密度、有商业维护兜底。
终端砍掉后 Slint 无已知硬缺口;备忘录富文本降级为"多行纯文本+Markdown 源"(§5-D3)。

---

## 4. 重构波次(按依赖与价值排序)

> 每波都有"可运行退出标准"。波内模块可并行派工(沿用 hanxi 多代理协作规范)。
> 标注:[保]=照搬,[瘦]=功能缩减,[砍?]=进 §5 决策点,[新]=百工新增。

### 波 0 —— 骨架(无用户可见功能)
- bg-kernel / bg-win32(JobObject+提权+托盘最小集) / bg-artifact / bg-process / bg-rpc / theme.slint 移植
- 单模块打通下载→校验→解包→托管启停全链(拿 **snipaste** 当小白鼠)
- 退出标准:snipaste 全流程可用,exe ≤8MB,RSS ≤60MB

### 波 1 —— 高频工作台核心(价值密度最高,最先回本)
- 首页+导航+模块中心 [瘦:宫格改列表+折叠]、软搜索 [保]
- 版本管理面板(通用引擎 UI,一处写好全模块复用)[保]
- 更新雷达 updatewatch [保]
- 托盘+开机自启+退出编排 [保]
- 托管模块 ×12(自建用得最勤的):everything、snipaste、quicklook、keyviz、eartrumpet、translucenttb、markeron、airsnip、ccswitch、flclash、nanazip [砍? D5]、litemonitor

### 波 2 —— 网络/系统诊断(纯自建逻辑,Rust 写起来最快)
- frpc 联调 [保:核心场景,含项目/日志流]、portkill [保]、portscan [保]、lan [保]、wifi [保]、publicip [保]、sshkeys [保]、ddnsgo [保]、fileshare [瘦:只留 HTTP 快传页]
- envcheck [瘦:检测项收为 Go/Rust/Node/Python/Java/WSL 六线,余进"按需刷新"]、wsl [保]、sysinfo [保]、bcu [保]、rammap [保]、rufus [保]
- 托管模块 ×9:rustdesk、subnetdesk、windterm、termora、paseo、openidea、dbx、gonavi、heukms [砍? D6]

### 波 3 —— 效率与媒体(独立性强,可砍度最高的一波)
- clipboard [保:全局热键+历史+搜索,Rust 侧重写量小]、memo [瘦:富文本→纯 MD,D3]、msgboard [保]
- jsonfmt [保:单页,半天活]、quickmenu [保:右键菜单集成是差异化卖点]
- 媒体托管 ×8:snipaste(已在波1)、bili23、douzy [砍? D4]、piclite、recordly、guoheview、mangodisk、papertodo [砍? D4]、piik [保:屏幕分享使用场景独立]

### 波 4 —— 长尾与锦上添花
- wechat bot [砍? D2]、webapp [砍? D1]、terminal [已砍,波 0 前定]
- MCP server 面 [砍? D7]、运行时图标提取链 [保:零入库红线继承]
- NSIS/便携打包链、更新自检、崩溃恢复(journal) [保]

### 明确不进百工(hanxi 遗留,永久出局)
- 内嵌终端(xterm.js 等价)→ 唤起 WindTerm/Termora
- 一切 WebView 便利(内嵌网页视图)→ 看 D1
- iOS Safari 兼容、NAS 远端面(ADR-0003 已砍,维持)

---

## 5. 决策点(需拍板,每项给默认值)

| # | 问题 | 默认建议 | 理由 |
|---|---|---|---|
| **D1** | **webapp 模块(内嵌任意网页)** | **砍** | 百工卖点是"无 WebView 省内存";留它等于留一个 WebView2 后门。需要时开浏览器即可 |
| **D2** | **微信 ClawBot 模块** | **砍或延后到波 4 外** | 依赖微信逆向,上游一变即烂;与"工具台"主线无关 |
| **D3** | **随手记富文本** | **瘦成纯 Markdown** | Slint 无富文本编辑件;保留 MD 渲染预览即可,数据格式向后兼容迁移 |
| **D4** | **douzy / papertodo 等低频托管** | **保留**(引擎红利:每款只写 ~80 行描述) | 托管成本塌方式下降后,"砍长尾"不再省工,反而丢迁移用户 |
| **D5** | **NanaZip(MSIX 形态特例)** | **保留** | MSIX 解包链 bg-artifact 一次性支持,win32 全家桶刚需 |
| **D6** | **heukms(KMS 激活)** | **保留但默认隐藏**(搜索可达) | 灰色工具,能力在、存在感低,与 hanxi 现状一致 |
| **D7** | **MCP server 面(给 AI 用)** | **保留,波 4 末** | 你是 AI 重度工作流,百工没有 MCP 等于自断操作面;Rust 侧 `rmcp` crate 现成 |

**拍板方式:直接回复"D1 砍、D2 砍…"或"全按默认"。D1/D2 定案后波次总量才能锁死。**

---

## 6. 规模与顺序预估

| 波 | 内容 | 规模(等效) | 说明 |
|---|---|---|---|
| 0 | 骨架+引擎 | 3~4 周 | 全项目唯一"高智力密度"段,后面都是铺设 |
| 1 | 工作台核心+12 模块 | 2~3 周 | 引擎就位后,每托管模块 0.5 天 |
| 2 | 诊断 16 项+9 模块 | 2~3 周 | 纯逻辑,Rust 写得比 Go 还短 |
| 3 | 效率媒体 9+9 | 2 周 | |
| 4 | 长尾+打包+MCP | 1~2 周 | |
| **合计** | | **10~15 周**(单人+AI 并行) | 此前"8~18 人月"估算按"砍终端+引擎收敛"两条前提修正下来了 |

顺序逻辑:先让"下载-托管-版本-雷达"四大件吃满 Rust 化红利(波 0-1 结束即可日常日用),诊断类(波 2)是快钱,媒体长尾(波 3-4)随时可冻结不发版。

---

## 7. 风险台账(继承 hanxi 踩坑档案的对应条目)

| 风险 | 等级 | 缓解 |
|---|---|---|
| Slint 中文 IME 候选窗在 Win10/11 差异 | 中 | 波 0 第 1 周即 spike(#130 族同类:平台行为必须真机验) |
| JobObject + 提权 + 单实例三件套的 Rust 重踩坑 | 中 | bg-win32 集中收口;hanxi TROUBLESHOOTING #3/#4/#159 直接译成 Rust 侧测试用例 |
| WebView2 没了,frpc/日志大流量渲染路径重写 | 低 | Slint 虚拟列表 + 批量 flush,对标 hanxi 前端 perf 教训 |
| 35 款托管的资产名正则/上游变动 | 低 | spec.toml 单点维护 + fixture 快照测试(hanxi doc_facts 模式移植) |
| 双仓并行期(hanxi 继续用,baigong 追赶) | 高 | **波 1 结束前 hanxi 是唯一生产工具;百工只在波 1 后"敢日用才迁移"**——不设 deadline,按波冻结 |
| 便携数据根迁移断裂(换名/换目录) | 中 | 首启迁移向导 + 双根回退,立 ADR-0005 |
| 波 1 多页扩展时 UI 骨架烂化(AppWindow 巨石/命令总线 stringly) | 中 | 债已逐条记账:ARCHITECTURE §4.1(U1-U3);U1+U2 纳入波 0 收口,U3 随波 1 |

---

## 8. 下一步(文档定稿后)

1. 勾 §5 决策点 → 本文档升 v1.0 并锁定波次
2. 波 0 spike 清单(Slint:IME/虚拟列表/JobObject 三验)另立 `SPIKE-WAVE0.md`
3. 建 cargo workspace —— **在那之前,本仓不出现任何 .rs 文件**
