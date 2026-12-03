# 百工 · 执行计划(波次细化版)

> 与 REFACTOR.md §4 的分波一致,本文细化到"任务→产出→验收"。周期按单人+AI 并行子代理(hanxi 现行协作模式)估,区间=乐观~保守。

## 里程碑总览

| 里程碑 | 内容 | 累计周期 | 判定"过线"标准 |
|---|---|---|---|
| M0 | 5 个 spike 全绿 | 第 1 周末 | S1-S5(ARCHITECTURE §8)有真机数据,选型若有翻脸在此刻翻 |
| M1 | 骨架日用 | 第 4 周末 | snipaste+everything 两模块全流程;≤8MB/≤60MB;托盘+更新雷达亮 |
| M2 | 波 1 完成 | 第 7 周末 | 12 高频托管+核心工作台;**自此可替代 hanxi 日用** |
| M3 | 波 2 完成 | 第 10 周末 | 诊断线全量;WSL 瘦身版可用 |
| M4 | 波 3 完成 | 第 12 周末 | 全模块收口(除 §5 砍项),发 v0.1 portable |
| M5 | 波 4 完成 | 第 15 周末 | NSIS+迁移向导+MCP;宣布 hanxi 冻结 |

## 波 0(第 1-4 周)骨架

| 周 | 任务 | 产出 | 验收 |
|---|---|---|---|
| 1 | spike S1-S5;workspace 落盘;bg-kernel(product/数据根/tracing) | 5 份 spike 报告进 docs/refactor/spike/ | 各 spike 有 PASS/FAIL+数据 |
| 2 | bg-win32(托盘/JobObject/CreateProcess/提权)+ bg-process Guard | 能起/杀/唤任意本机 exe | S4 复测通过;孤儿=0 |
| 3 | bg-artifact(Fetch/Tree/UnpackZip/journal)+ GitHub Spec 源 | snipaste 下载→校验→落位→启动→退出全链 | Go 版 fixture 测试全绿平移;断网/坏摘要/半包路径有用例 |
| 4 | bg-rpc + ui 骨架(theme.slint/NavRail/HostedConsole v1)+ updatewatch;**偿 UI 债 U1/U2**(ARCHITECTURE §4.1:AppWindow 改路由分页、命令总线按意图分专线) | 能看的窗口,能亮的红点;新增一页不碰根组件属性表 | M1 过线;RSS≤60MB 实测 |

**波 0 期间 hanxi 侧动作**:冻结新功能只做维护;把 35 个托管模块的 spec 所需事实(仓库/资产名/锚点/信使)从 Go 源码抽成 `spec-draft.md`(AI 并行扫库产出,机械劳动)。

## 波 1(第 5-7 周)高频核心

| 序 | 任务 | 依赖 | 备注 |
|---|---|---|---|
| 1 | everything 方言(HTTP API 搜索封装) | 波0 | 内嵌搜索页首版=列表+复制 |
| 2 | clipboard(监听链:AddClipboardFormatListener+环形账本) | 波0 | 浮层窗是第 2 个窗口形态,S2 顺带复验 |
| 3 | quickmenu 轮盘(layered 圆窗) | S2 | 失败走矩形预案 |
| 4 | frpc(项目/实例/配置生成) | 波0 | 端口冲突探测直译 |
| 5 | envcheck 六线+git 配置脱敏 | 波0 | 检测=where+版本探测,薄 |
| 6 | memo(MD 纯文本+悬浮卡) | 波0 | D3 生效 |
| 7 | openidea + windterm + termora 三托管 | 波0 引擎 | openidea spec 含双通道(带昨日 nightly 改动形态,直接受益) |
| 8 | 桌面小件 ×7(keyviz/eartrumpet/translucenttb/markeron/airsnip/quicklook/litemonitor) | 引擎 | 每周 3-4 个流水线;translucenttb 注册表面最大 |
| 9 | 搜索/导航/模块中心页 + 设置页(深浅/热键/跟随) | 6-8 | M2 过线 |

## 波 2(第 8-10 周)诊断与网络

- 快批(每个 ≤2 天,纯 Win32/CLI 直译):portkill · portscan(banner 库) · lan(ARP+mDNS) · publicip · wifi · sysinfo(WMI) · softver
- 中批(各 3-5 天):sshkeys(russh/ssh-key 选型半天) · fileshare(axum 静态+上传) · wsl 瘦版(D8 生效) · ddns-go/flclash/rustdesk/subnetdesk 方言页(D9 生效)
- 托管批(引擎流水线):dbx · gonavi · bcu · rammap · rufus · guoheview · mangodisk · piik · paseo · papertodo
- M3 过线:诊断线 16 项 + 累计 40/55 模块

## 波 3(第 11-12 周)长尾收口

- 托管批:bili23 · piclite(MSI) · recordly(NSIS) · heukms(RAR5/S3 生效) · douzy · msgboard · jsonfmt · nanazip(MSIX,D5)
- v0.1 发版:portable zip + 更新自检 + 崩溃恢复 journal 实战演练(强杀测试)
- M4 过线:49/55(减 6 砍项)

## 波 4(第 13-15 周)出口与对齐

- 迁移向导(hanxi 旧根检测/复制/报告)+ TROUBLESHOOTING 新仓起编(#0 更名坑直接预写)
- MCP server(rmcp)· NSIS 安装包 · ADR-0005(更名与数据根)· 文档站(README 重写+FACTS 再生成)
- hanxi 冻结声明 + 双根并行 4 周观察期 → M5

## 并行与文件所有权(继承 hanxi 协作规范)

- **模块集成顺序与取舍:每工具开工前先向机主报选项(保/瘦/砍 + 工作量预估),机主拍板后才动手;助手不得自选下一个集成对象(2026-12-03 定)**

- 波内"托管批"天然可派 3-4 个 AI 子代理(每代理 ≤5 模块,`crates/bg-modules/src/<id>/` 为独占目录;spec-draft.md 只读)
- 引擎层(bg-artifact/process/win32)永远主会话串行;集成测试与 xtask 生成物归主会话
- 每波收口跑 `xtask check` 全家桶一次,不许子代理独跑全量

## 回退预案

- M1 不过线(spine 崩):止损,hanxi 继续日用,重开 egui 对照 spike,项目降级为实验仓
- M2 后痛感消失(内存/体积达标)但进度落后:波 3-4 可无限期挂起,M2 状态本身即完整可用产品

## 决策登记(汇总 MODULES.md ☐ 与 REFACTOR.md §5)

> **状态(2026-12-03)**:全部暂缓,由机主后续逐步拍板;先按默认值推进,不阻塞波 0。
> 必须定案的卡点:**D1 不晚于波 1 末**(webapp 决定 HostedConsole 之外是否要窗口形态特例),**D8/D9 不晚于波 2 开工**(直接决定 wsl/rustdesk 两批的工作量)。

| 编号 | 议题 | 默认 | 状态 |
|---|---|---|---|
| D1 | webapp | 砍 | ☐ |
| D2 | wechat bot | 砍/延后 | ☐ |
| D3 | memo 富文本→纯 MD | 瘦 | ☐ |
| D4 | douzy/papertodo 长尾 | 留 | ☐ |
| D5 | nanazip MSIX | 留 | ☐ |
| D6 | heukms | 留+默认隐藏 | ☐ |
| D7 | MCP 面 | 留(波4) | ☐ |
| D8 | wsl 深操作(克隆/导入/取证/usbipd) | 推波4或砍 | ☐ |
| D9 | rustdesk/subnetdesk 重配置页 | 收为配置跳转 | ☐ |
| D10 | clipboard 图片/文件回填 | 波1 内文本先行 | ☐ |
| D11 | 更新雷达对 nightly 的点亮策略(沿用昨日 stable-only) | 保 stable-only | ☐ |
