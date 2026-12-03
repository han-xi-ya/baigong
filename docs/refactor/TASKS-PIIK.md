# 任务书：piik（屏幕分享，服务型骨架）集成

> 取证原文：`agent://PiikFacts`（逐条 `文件:行`，含表 (a) 字段映射、表 (b) 引擎能力清单）。本文件是实现契约，冲突时以取证原文为准。
> **形态结论**：piik 是**服务型**——无窗、无托盘、无提权，界面 = 引擎用系统浏览器打开的本机 HTTP 页。它不是「缺窗口的普通托管模块」，`OpenWindow` 这个动词对它要**重定义为 shell open_url**。

## 0. 纪律

- 不跑 `cargo build/test/clippy/fmt`（主会话统一验证）。
- **不得真启动 piik、不得监听端口、不得弹浏览器、不得写防火墙规则**。测试只用 `127.0.0.1:0` 让 OS 分配临时口，或纯参数校验。
- 不碰机主浏览器；不改 hanxi 仓（只读 `E:/System/桌面/工具/hanxi/internal/modules/piik/`）。
- 新规则注释必须写出处：hanxi `文件:行`，或「hanxi 未实现，百工新增：<理由>」。

## 1. 硬事实（照抄，不要重新发明）

| 项 | 值 | 出处 |
|---|---|---|
| 上游 | GitHub `TNTcraftHIM/Piik`，MIT | `remote.go:27-28,60` |
| 资产名 | **恒 `piik-app-windows-amd64.zip`——不含版本段**，19 连版稳定；裸名精确比对 | `remote.go:38-42,200-206` |
| 无关资产 | v2.2.2 起另有 `piik-<shortsha>-windows-amd64-runtime.zip`（内含 `piik-server.exe`），**不选** | `models.go:26-28` |
| 摘要 | 唯一信任根 = GitHub API `digest`（剥 `sha256:`）；**缺失/非法则该 release 整体不入列表**；上游 `.sha256` sidecar 自 v1.2.0 停发，**任何校验链不得依赖** | `remote.go:54-56,75,246-271`、`manager.go:236-241`、`models.go:14-15` |
| 预发布 | API `draft/prerelease` 直跳 + tag 必过 `^v\d+\.\d+\.\d+$` | `remote.go:258,72` |
| **功能下限** | `minHostedVersion = "1.1.0"`：**在列表层整体剔除**（宁拒不猜），数值分段比较（点名 0.10/0.9 字典序陷阱） | `remote.go:44-47,261-263`、`service.go:1029-1033` |
| 下限的两处如实缺口 | 导入本地链**不查**下限、Start 链**不查**下限——是「远程渠道可用性钉版」，非全链硬闸 | `importlocal.go:25-35`、`service.go:726-746` |
| **不挂更新雷达（产品裁决，勿补）** | 上游 22 版/14 天日更风暴，挂雷达=红点每天重亮轰炸，且与「钉版本手动追更」自相矛盾。注释原文要求「后人勿补 `CheckUpdate` 接线」；比较链保留但不接 | `module.go:6-13`、`check_update.go:31`、`THIRD_PARTY_NOTICES.md:208` |
| exe | `piik-app.exe` | `manager.go:22`、`manager.go:360-368` |
| 参数 | `--local --port <现场分配> --config <托管>/client.json --log-dir <托管>/logs` | `instance.go:271-283`、`service.go:735-744` |
| 环境变量 | 仅 `PIIK_CLIENT_GATE_NO_BROWSER=true`（三合一：stdout 机读 + stdin 优雅停 + 错误进 stderr，并闸掉上游自动拉浏览器） | `instance.go:285-291` |
| **stdin 信令** | 写一个 `'\n'` 即触发优雅停（上游收任意字节，内部 5s 预算）；强杀前先 `Close(stdin)` 给 EOF 机会；**生效确认 = 进程退出** | `instance.go:433-449,802-813` |
| 宽限 | `quitGrace = 6s`（覆盖 5s 预算 + 余量）、`settleTimeout = 10s` | `instance.go:32-38` |
| 工作目录 | 锁主 exe 所在目录；无窗拉起 `HideWindow` + `CREATE_NO_WINDOW`（防闪黑框） | `instance.go:330-331`、`child_windows.go:11-20` |
| **端口分配** | 默认 8787 起、被占 +1、候选上限 **10 个**（8787..8796），有界红线绝不无限扫；**不写配置文件、不持久化**（「落盘反而制造假账」） | `instance.go:19-22`、`service.go:80-88,554-566`、`store.go:9-16` |
| **端口即互斥** | 上游无 mutex 无 second-instance 协议；互斥 = `TcpListener::bind(0.0.0.0:p)` 即绑即放（与上游真实监听面一致，**不开 SO_REUSEADDR 豁免**）；10 口全占则报错并**点名「端口查杀」页** | `models.go:29-30`、`service.go:513-529,563-565`、`prober.go:11-14` |
| TOCTOU 如实声明 | 试绑到上游真 bind 之间可被第三者抢走，**不做重试循环假装解决**；上游 bind 失败 → 引擎落 failed → 文案点名端口 | `service.go:543-552`、`instance.go:553-557` |
| **就绪双因子** | 进程名 `piik-app.exe` 在场 **∧** 分配端口回环 TCP 可连（400ms 握手超时）；轮询 150ms，总超时 **20s**。**「进程活着」不作成功信号** | `prober.go:66-72`、`probe.go:14-30`、`service.go:76,750-758` |
| 会话面 | 开播/邀请/观众入会**全在浏览器页内**；hanxi 只做四件事：版本、起停、状态灯、打开浏览器；公网邀请由页面自拉 cloudflared，**不注入隧道参数、不做「一键开公网」** | `service.go:149-151,905-921` |
| Quit vs Stop | `Quit` = stdin `'\n'` → 6s 宽限 → JobObject 整树兜底（**孙进程 cloudflared/piik-capture 必杀**）；`Stop` = 立即强杀（不投信令不耗宽限，仅应用退出联动通道用）。二者幂等；external 态**绝不越权杀** | `instance.go:408-460`、`service.go:873-1003` |
| **QuitAdvisory** | 「优雅停 = 观众当场断播」这句话**必须在前端确认框先说** | `service.go:850-871` |
| 数据改道 | 服务型第一义务：托管目录 + 路径注入账上可见（GetStatus 有 dataDir/configPath/logDir）。照抄 `%APPDATA%` 默认落点 = 删版本不干净、路径不可迁 | `service.go:38-47,90-95,571-580` |
| 必含件（拒装面） | 只四条：主 exe 非空 + `runtime/` 目录 + `runtime/native/piik-capture.exe` + `runtime/tunnel/cloudflared.exe`；**文档族只看不拒** | `manager.go:464-489,495-505` |
| 孙进程判据 | `piik-capture`/`cloudflared` 是可选载荷，**不得作存在性判据**，只认 `piik-app.exe` | `probe.go:10-14` |
| 引擎无需新增 | 提权、防火墙（asInvoker 全程零触碰）、二维码、会话列表、公网隧道代管 | `service.go:30-32,44-46` |

## 2. 引擎能力清单（按复杂度，派工按此切）

| # | 能力 | 复杂度 | 归属 crate | 现被谁占 |
|---|---|---|---|---|
| 3 | **stdin 写端通道**（spawn 前建管、跨代持有、写 `'\n'`/Close 信令；匿名管道 + `bInheritHandle` 句柄取舍） | **大** | bg-win32 + bg-process | AppPackageChannel/PidWindowOps |
| 2 | 就绪双因子探测（进程名 ∧ 端口 LISTEN） | 中 | bg-win32 + bg-process | 同上 |
| 9 | stdout/stderr 行泵 + 环形日志（1000 行）+ 脱敏钩子 | 中 | bg-process | 同上 |
| 1 | 端口试绑分配器（+1 扫 ≤10、通配 bind 即放、失败文案点名 portkill） | 小 | bg-process | 同上 |
| 5 | 动态 args 模板（`{port}/{config}/{logdir}` 启动时刻解析） | 小-中 | bg-artifact + bg-process | SpecCapabilities |
| 4 | env 注入（追加式，继承现环境） | 小 | bg-win32 + bg-artifact | 同上 |
| 6 | `min_version` 功能下限闸（列表层出局） | 小 | bg-artifact | 同上 |
| 7 | **雷达退订位**（有版本列表但不进「可用更新」，语义须与 `Source::None` 解耦） | 小 | bg-artifact | 同上 |
| 8 | 多必含件布局自检（`required: [rel…]`） | 小 | bg-artifact | 同上 |
| 10 | external 甄别 + 端口候选拨测 + 不越权杀 | 小-中 | bg-process | PidWindowOps |
| 11 | Detached（不随宿主关）Job 变体 | 小 | bg-win32 | AppPackageChannel |
| 12 | `CREATE_NO_WINDOW`/`HideWindow` spawn 旗 | 小 | bg-win32 | 同上 |
| 13 | 数据改道执行面（建托管目录 + 路径喂 args 模板） | 小 | bg-process | PidWindowOps |
| 14 | 首装自动设 active + 末版卸空放行 | 小 | bg-artifact | SpecCapabilities |

**派工规则**：#1/#4/#6/#7/#8/#14 合成一波（`SpecGate`，等 SpecCapabilities 交回后开）；#2/#3/#5/#9/#10/#11/#12/#13 合成一波（`ServiceGuard`，等 PidWindowOps + AppPackageChannel 交回后开）；`PiikModule`（spec + 方言 + 注册）最后开，依赖前两波。

## 3. 已知事故（必须避开）

1. **#146 布局条目名虚构事故**（`TROUBLESHOOTING.md:1889-1905`）：hanxi 曾把上游从未存在的 `NOTICES` 钉成拒装硬条件 → **远程下载 + 本地导入自始没装成过一个版本**，而测试夹具照实现反推，全绿。百工侧三条纪律：① 布局条目名**只信上游包实测**（HTTP Range 取中央目录，五版逐字一致）；② 拒装面收敛到「能不能跑」四条，**文档族只看不拒**；③ 夹具必须来自真实包中央目录，不许照实现反推。
2. **#147 测试真弹 explorer 窗**（`:1908-1916`）：曾直调真 `RevealDir`。百工托管测试守「零真 GUI」红线，用包级接缝。
3. **前端契约未收口项**：事件载荷 vs GetStatus 快照字段差（裸事件缺账目位需 lastLedger 回填）、`quitting` 幻影档、「启动后上游会自动开浏览器」这句在机读模式下**不成立**（`service.go:773-776`）。
4. **版本串两种形态共存**（正规 `x.y.z` 与导入兜底 `imported-<hash>`）：数值比较与目录白名单都要收纳两种。

## 4. 验收判据（主会话执行）

1. 闸全绿。
2. 端口分配：10 口占满时报错文案点名「端口查杀」；分配结果**不落盘**（有测试钉住）。
3. 就绪：只有「进程在 ∧ 端口连得上」才算 running；单独进程在场必须判 not-ready（测试钉住，防「进程活着=成功」回归）。
4. 下限：<1.1.0 在列表层出局；导入链与 Start 链**不受闸**（照 hanxi 如实实现，注释写明这是它的缺口不是我们的偷懒）。
5. 雷达：piik 有版本列表但不进「可用更新」；`Source::None` 语义不变（不许把「不追更」实现成「没列表」）。
6. Quit：确认框先说「观众当场断播」；external 态不越权杀。
7. 必含件：四条硬拒、文档族不拒；夹具来自真实包中央目录实测。
