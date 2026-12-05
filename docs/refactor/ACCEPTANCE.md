# 百工独立验收标准与证据清单

> 本文是未来实施后的验收规范，不是已执行测试报告。验收输入必须包含批准范围、目标代码版本、环境和实现交付；没有批准范围不能根据建议表自行补全需求。
> 场景命中哪些能力就验哪些组；N/A 必须引用排除/后置批准记录。受环境限制的必验项填 NOT-RUN，不算通过。

## 1. 结论与否决条件

| 结论 | 条件 |
|---|---|
| PASS / 通过 | 批准范围内必验项全部通过，证据可定位；临时副作用已收口 |
| FAIL / 退回修复 | 存在确定错误、数据/进程归属违规、关键行为缺失或范围被静默缩减 |
| NOT-RUN / 未验 | 环境/样本/权限/人工条件不足；明确阻断哪项能力，不代填 PASS |
| N/A / 不适用 | 机主已批准本批不包含该能力，附批准记录；不能用来遮盖未完成 |

以下任一发生，相关任务不能签收：数据丢失/损坏或坏库被空覆盖；误杀外部/系统进程；凭据/敏感正文外发或进日志；动作回执伪成功；挂按钮但无真实行为；只接 Spec/枚举/注册；失败后永久忙态；必须真机的能力只有 mock/fixture 证明。

发布签收还要求：没有未解决的范围内 P0/P1，必要的人机交互证据齐备，性能在批准预算内。P2 若接受带入必须有机主接受记录，验收者不自行豁免。

## 2. 环境与证据格式

每次记录 Windows 版本/构建、CPU/内存、架构、权限、DPI/显示器、渲染后端、release/debug、目标版本、数据根和样本来源。样本不含真实 token/私钥/用户剪贴板正文；敏感替代串需能触发对应规则。

每个用例记录：

| 字段 | 内容 |
|---|---|
| 用例 | 验收组 + 序号，如 A-RPC/03 |
| 前置 | 批准单、数据根、已装版本、权限、外部实例与服务 |
| 操作 | 实际执行步骤，足够让另一模型复现 |
| 预期/实际 | UI、磁盘、进程/网络三侧必要事实，不能只附控制台 PASS |
| 证据 | 命令与退出码、日志片段/截图路径、摘要/计数；敏感内容遮盖 |
| 结论 | PASS/FAIL/NOT-RUN/N-A；失败关联任务与影响 |
| 清理 | 进程、端口、临时根、包/注册表/配置/热键/钩子恢复情况 |

代码审查发现的静态风险标“静态证据”；旧 spike 标“历史执行证据”；只有本次观察标“本次实测”。不混写。

### 2.5 取证钩子（2026-12-05 新增；**只在调试构建存在**，决策见 DECISIONS D44）

"必须人手点一下才有"的界面档，一律用这四个环境变量取证，别再手搓一次性脚本：

| 变量 | 语义 | 红线 |
|---|---|---|
| `BG_SMOKE_COMMAND="名[:arg]|@毫秒 名[:arg]"` | 按时序把 UI 命令投进**产品同一条** `invoke_command` 链（`wire_commands` 的 `on_command`） | 只投递命令，不绕过任何判据；不是"直接改属性"的捷径 |
| `BG_SMOKE_SHOT=<路径>` + `BG_SMOKE_SHOT_MS=<延时>` | 到点抓主窗成 PNG（默认 `PrintWindow` = 窗口内容面） | 句柄**只取自己 pid 的窗**（`windows_for_pid`）；按标题找会在两实例并存时拍到别人的窗 |
| `BG_SMOKE_SHOT_MODE=screen` | 改抓**屏幕合成面**（`capture_rect_rgba`） | 弹层/浮层是独立原生窗，`PrintWindow` 拍不到 —— 取证 `PopupWindow` 必须走这一档（档案 #36） |
| `BG_SMOKE_HOVER="x,y@延时"` + `BG_SMOKE_HOVER_KEEP_MS` | 把真光标移到主窗客户区某点触发 hover 沿，到点自动还回原位 | 只用于"真鼠标才有"的沿；移走前记下原位置，取证不许把机主鼠标停在别人按钮上 |
| `BG_DEBUG_INSTANCE_SUFFIX=<尾巴>` | 给单实例互斥体名加尾巴，让冒烟实例与机主日用实例并存 | 发布构建无此代码；启动会 WARN 一条；两实例共写同一棵 `versions/` 的后果由操作者承担 |
| `BG_AUTOSTART_VALUE_NAME=<值名>` | 自启写盘用探针值名而非产品名 | 冒烟绝不改机主真实 `HKCU\...\Run` 的自启项 |

**配套规矩（都是踩过之后写下来的）**：

1. **隔离数据根**：取证一律 `APPDATA=<临时目录>` 起进程，跑完连目录一起删；验收记录里写清用的是临时根，不拿机主日用数据当样本。
2. **`--ignored` 只按测试名点跑，不许整批扫**：`#[ignore = "需人工在场"]` 的语义是"人不点头就别跑"（事故见 TROUBLESHOOTING #32 追加条）。
3. **弹层/浮层类判据必须落在可见面**：截图或 `is-open`，属性位翻转不算证据（#36）。
4. **`win.show()` 之类布局前置调用不许吞错**：窗没真起来时读到的布局值是 0/旧值，那条闸就"绿得没有意义"（#37）。

## 3. 现有可用命令与边界

下列命令已按 Cargo/xtask 定义核对，**本规划轮未执行**。实施者选择命中的窄检查；集成人最后一次全套。普通 `cargo test --workspace` 不是纯离线无界面测试：存在原生 UI harness 和条件执行的本机 AirSnip 测试，运行前核实上下文。

| 目的 | 现有命令 | 前置/解释 |
|---|---|---|
| 方向/unsafe/方言闸门 | `cargo xtask gate` | 不构建所有业务能力，不证明运行正确 |
| 规划数字一致 | `cargo xtask facts` | 当前仅校对 registry-planned；55 仍为旧锚点，T00 才同步；不是模块完成率检查 |
| artifact 离线逻辑 | `cargo test -p bg-artifact --lib` | 必要时追加实际测试过滤词；不自动覆盖所有安装器 |
| RPC 离线逻辑 | `cargo test -p bg-rpc --lib` | T02 修改后还需集成/UI 场景 |
| 派发回路 | `cargo test -p bg-app --test dispatch_offline` | 现有目录/错误/命令表路径；不是整机主链 |
| 原生导航隔离 | `cargo test -p bg-app --test ui_navigation` | harness=false；需可用 Windows 图形会话 |
| JobObject 进程树 | `cargo test -p bg-win32 --release --test spike_s4 -- --nocapture` | 启动并结束测试自己的进程树；不拿用户进程做样本 |
| RPC 高吞吐 | `cargo test -p bg-app --release --test spike_s5 -- --nocapture` | 只证明传输面，另验实际 Slint 日志页面 |
| AirSnip 联网下载链 | `cargo test -p bg-modules --release --test airsnip_net -- --ignored --nocapture` | 联网、下载临时包；旧测试顶部注释包名不准，以所属 bg-modules 为准 |
| AirSnip 本机 Guard | `cargo test -p bg-process --test airsnip_real -- --nocapture` | 目前硬编码本机安装路径，且有条件提前返回；必须记录每个分支是否真执行，不能只看退出码 |
| 中文输入人工探针 | `cargo run -p bg-app --bin spike --release -- s1` | 按 spike/S1 用例人工验；不能用截图证明候选窗动态行为 |
| 异形窗口探针 | `cargo run -p bg-app --bin spike --release -- s2` | 保留报告的屏面捕获限制；产品轮盘还需真实钩子验收 |
| 构建宿主候选 | `cargo build -p bg-app --bin baigong --release` | 体积只取此候选 exe；不能拿 spike/debug 数据代替 |
| 启动真实产品 | `cargo run -p bg-app --bin baigong --release` | 用隔离验收根；先查是否已有实例，不默认 taskkill 用户进程 |
| UI 静态热预览 | `powershell -ExecutionPolicy Bypass -File scripts/preview.ps1` | 需 slint-viewer；只有样式/布局，无后台证明 |
| 窗口截图 | `powershell -ExecutionPolicy Bypass -File scripts/capture-window.ps1 -ProcId 12345 -Out E:\temp\baigong.png` | 12345 替换为本次测试进程 PID；目录先存在；物理像素 PrintWindow |
| 批次全套 | `cargo xtask check` | gate→facts→fmt→clippy→workspace test；由集成人执行一次 |

不存在的命令不得写成已执行：当前没有 `xtask contract`，也没有有效的 `xtask facts --check` 专门分支。新验证若需要新增 harness，应由对应任务实现后更新这里。

## 4. 公共能力验收组

### A-DOC：范围、来源、任务覆盖

1. 源 catalog 的 53 个 ID 与 MODULES 一一对应，无重复/漏项；34/19 与 33/31 口径能区分。
2. Snipaste/terminal 保持排除；默认建议均未伪装成批准；当前第一优先与 PLAN 一致。
3. 本批每个批准模块/子功能均能追溯任务、依赖、验收、数据归属；文档相对链接存在。
4. 代码数字与 FACTS 语义一致；不通过修改统计方式虚增完成率。

### A-ROOT：数据之家

1. 裸 exe、同级根、显式绑定、BOM/CRLF、空绑定、相对路径、断盘/只读/同名文件，各自按批准 D13 产生唯一根或明确错误。
2. 绑定改动重启后生效；换绑不暗中搬家，不在运行中部分模块换根。
3. 旧 `hanxi.bind`、同级 `hanxidata` 被正确识别；APPDATA 旧家和退役 `data/` 按各自政策处理，不当成新兜底。
4. 打开数据目录实际打开当前根；失败指向正确路径；不能在意外工作目录偷偷新建空库。

### A-STORE：原子持久化与损坏

1. 连续覆盖现有 JSON/文本文件后重启，最后提交可读；覆盖失败旧文件保持，UI/内存不切到未保存值。
2. 单任务崩溃、同文件并发写、满盘/只读/文件占用，不留被当作正式库的半文件；临时文件与恢复策略明确。
3. 损坏、缺文件、显式空值、旧 schema、未知字段分别处理；严格库禁止空覆盖，设置默认不能复活用户清空条目。
4. 不重复写整库制造无必要 IO；单条便签失败不损坏其余条目。

### A-LOG：日志与错误

1. 测试 token/password/URL 凭据等分别进入结构化字段和自由文本，日志与 UI 错误均按规则脱敏；不使用真实凭据。
2. 跨日/保留期、不可写目录、文件占用下有确定可见行为，不递归告警或无限增长。
3. errors 明确区分未安装、无权限、上游不可达、取消、损坏、队满；失败不投成功通知。
4. MCP stdout 不出现 tracing、启动横幅或普通文本。

### A-RPC：请求、回执、忙态与时序

1. Overview 填好版本表后分别启动/停止/安装/卸载，动作回执不清空版本表；成功后状态自动同步。
2. 同模块先发慢总览再发新总览，旧回执晚到不覆盖新版本/状态；跨模块迟到事件也不污染当前页。
3. 安装期间切页、返回、重复点击、启动与卸载冲突，任务关联和 UI 忙态正确；失败后能重试。
4. 命令队列满、广播消费者落后、窗口关闭时结果到达，不能静默丢终态或永久禁用按钮。
5. 取消只作用对应任务；终态恰好一次；不可取消提交段明确呈现，不报已取消但继续偷偷提交。
6. 卸载弹层捕获原模块/版本；打开后切页或刷新版本，确认不误卸新目标；取消无副作用、确认不发 Quit。

### A-ARTIFACT：下载、校验、事务

1. 真实源 fixture 覆盖 stable/pre/资产缺失/不同架构/异常版本；正确选择资产，标签与资产版本差异按模块规则。
2. 断网、短读、HTTP 错误页、坏摘要、坏 ZIP/CRC、无锚点，均不生成可运行的“已安装”状态；旧版本完整。
3. ZIP 绝对路径、盘符、`..`、Windows 反斜杠、特殊链接/路径形态不能逃出目标；解包资源上限明确。
4. 同模块重复安装/卸载被序列化或拒绝；不同模块同名资产隔离；journal 只完成本操作，不销他人条目。
5. 在下载/解包/rename/写 meta/销账等关键点中断并重启，恢复后没有半包冒充完整安装；正式文件/旧版本不误删。
6. 运行中卸载、切活动版本与 Guard 路径绑定规则一致；卸载范围不触及保留用户数据。

### A-WIN：平台原语

1. 带空格、中文、空参数、引号、尾反斜杠的 argv 按预期到达目标，不能变成 shell 注入或参数碎裂。
2. 单实例二次启动聚焦原窗并有确定退出；提权成功/取消/失败均不丢路由、不制造双实例或死锁。
3. COPYDATA/管道/WM_COMMAND 对正确 PID/身份发送，超时/无窗有错误；实际目标行为证明送达。
4. 句柄、消息循环、托盘、钩子、热键正常退出释放；unsafe 边界闸门通过。

### A-PROC：归属、就绪与退出

1. 无实例冷启动、自有实例重复启动、外部同名实例、异路径/改名副本分别分档；停止自有实例不影响外部。
2. Job 继承覆盖必要子孙；接力父进程退出后真正工作进程仍正确显示；退出时按批准政策收回自有树。
3. 窗、端口、协议 Ready 各按模块验证；进程活但绑定失败不能报 Ready；无窗 daemon 不能报闲置结束。
4. args/env/stdin 与 stdout/stderr 接通；服务日志/状态只归属正确模块/实例。
5. 普通退出、强制结束、隐藏到托盘、不随宿主退出分别验；会话/录制/下载进行中不能被未经批准的 idle/kill 政策截断。
6. 版本切换后 Guard 不再指旧路径；上游共享用户数据与自有程序目录分开；任意用户 exe 不纳入 Job。

### A-UI：实际原生交互

1. 首页/搜索/侧栏进入同一模块；Ctrl+K、Esc、确认/取消、键盘与鼠标、焦点往返行为一致。
2. 640×440 最小逻辑窗与常用尺寸、100/125/150/200% DPI、长标题/长路径/长版本列表，按钮不裁切，内容可达。
3. 中文输入按 S1：组合、翻页、Esc、退格、长文、切应用、混合 DPI；记录人工结果。
4. 加第三个页面后根只承担全局路由/弹层；各页状态隔离、错误保留、结构化输入不靠任意 JSON 字符串塞进通用 arg。
5. 同一场景用 release 产品截图；热预览和测试假载荷只能作为辅助。

### A-PLATFORM：设置、生命周期与入口

1. 浅/深/系统主题立即生效并重启恢复；系统主题变更订阅随退出清理。
2. 首次启动、二次启动、关窗隐藏、托盘恢复/退出、自启开关与实际系统项一致；取消提权无伪成功。
3. 模块停用释放监听/任务/热键/窗口；重启不复活已停用/逻辑卸载项；安装/启用/运行三态明确。
4. 托盘与轮盘共用 exe/command/route/group 行为，但两份菜单独立；参数/分组/停用过滤正确。
5. 热键冲突保旧键，修改失败不只保存字符串；空热键、注销失败、重复注册有明确实际状态。

### A-UPDATE：雷达与版本政策

1. Stable 有新版、只有 nightly、当前已最新、未安装、钉版、无更新能力，各呈现正确，不把 None 当无更新成功。
2. 手动与周期同时触发不重复风暴；单模块失败不终止其他结果；缓存过期/失败状态可见。
3. 模块更新后红点/列表自动刷新；版本政策支持真实日期/四段/beta 规则；退出停止调度。

## 5. 托管特例验收组

### A-HOST：每个批准托管子单的共同门槛

1. 目录/搜索/页面/托盘中批准入口一致，未支持动作不显示可用；更新与导入按模块能力判 N/A。
2. 实际列版本→选择正确资产→下载校验→落位/部署→运行/就绪→唤窗/功能动作→停止/驻留→卸载/清缓存，按模块适用步骤完整执行。
3. 至少一条该模块主要失败路径、已有外部实例路径、升级/删除版本后数据保留路径。
4. 本地导入若在范围内，用完整套件/错误身份/缺锚点样本；没有导入能力的 Douzy 不硬造接口。
5. 专属策略逐项证明：OpenIDEA 通道和受控 TOML；MarkerOn 切换标注；DBX 数据改道/Gonavi 不改道；Termora 数据模式；QuickLook 管道与默认驻留等，不能只复跑一套通用启动测试。

### A-AIRSNIP：现有示范链

1. 从实际 UI 发截图、贴图、设置，复探 overlay/pin/settings，不用 commands.table 或 PostMessage 成功代替动作。
2. 权限失败有实际指引；已有外部托盘实例只唤/发获准命令，不结束用户实例；优雅退出后复查实际状态。
3. 版本表、进度、错误、切页与卸载确认完整；受控自更新键不覆盖上游无关设置。

### A-EVERYTHING：搜索

1. 原生唤起范围：已有索引窗口可达，无重复实例；ES 搜索范围：ES 缺失/可用、Everything 未就绪分别表现。
2. 中文、空格、引号路径，文件/目录、排序过滤、复制路径/打开位置/文件已消失可观察。
3. 不要求启 HTTP 搜索服务；MCP 查询不得自动安装 ES 或冷启动索引程序。

### A-FORMS：特殊资产

1. 裸 EXE 验 PE/产品/版本和落盘名；升级保留用户文件；可选 7z/RAR 验完整读取、坏 CRC、路径和唯一锚点。
2. MSI `/a` 提取落正确载荷，不生成普通系统安装项；变体/运行时提示真实；不能用 `/i` 偷换。
3. Recordly NSIS 固定目录、参数、外部安装卫兵、升级/失败回退、快捷方式和自更新策略；不误动另一安装。
4. Douzy 的下载态、清缓存与交互安装向导正确，不把安装器运行误称应用托管。
5. PaperTodo 更版/变体/回滚后正文、附件、数据库均在；删程序范围不删用户内容。

### A-PACKAGE：系统应用包

1. 缓存成功但部署失败时只报已缓存；实际系统查询证明注册成功；架构、发布者、包身份、版本拒错。
2. AUMID 激活、升级/降级确认、卸载、取消、安装限制与权限失败分别验。
3. 商店版/直装版/portable 共存分清；移除目标渠道不动其他渠道；TTB 单实例与孤儿数据备份可恢复。
4. 关闭宿主不默认终结系统包进程；清包缓存不等于卸载。

### A-REMOTE：远控孪生

1. 包装 EXE 退出后真正远控进程继续显示，系统安装服务/外部实例/百工自有实例归属正确。
2. RustDesk 与 SubnetDesk 并行时不串配置、不串 PID、不互相结束；便携功能限制明确。
3. 若批准 MSI，再验注册表探测、启动/卸载引导与系统服务保护；未批准不显示假管理入口。

## 6. 自建业务验收组

| 验收组 | 必验场景与可观察结果 |
|---|---|
| A-FRPC | 两项目各绑不同版本独立启停；TOML 导入再生成保持批准字段；端口冲突/认证失败可见；日志/状态不串实例；项目坏库不空覆盖；明文 token 仅按 ADR 落指定库且不进日志；历史 `dpapi:` 作废提示重填；停止/退出/崩溃恢复清扫受管 runtime 配置 |
| A-CLIP | 文本/图片/文件按批准范围采集、去重与显示；index/blobs 同步；钉选/手建条目不被容量策略误淘汰；敏感/来源排除生效；浮层记原目标、文本回填/粘贴焦点正确，不重复自采；注入失败提示手动粘贴；队列删除联动；停用/退出释放监听/热键；图片/文件采集不能代替其回填验收 |
| A-MEMO | `.md` frontmatter 的 ID/标题/JSON数组标签/颜色/置顶/遮罩/时间完整；正文 CRLF/代码/空行字节往返；旧 JSON→文件库断点恢复；一条坏文件不清全库；只读/满盘保存不换内存；快记/热键/搜索/删除/恢复 UI 同步；遮罩条目不进 MCP；汇总导出不当备份 |
| A-BOARD | 全屏/单屏/多屏、指定字号/文本、混合 DPI/负坐标、拔插显示器、Esc/热键撤牌；快速反复切换；停用/退出关闭全部窗和释放防休眠；明确是留言牌而非锁屏 |
| A-NET | portscan：可控开放/关闭/超时端口、代理认证/路由/出口分歧、取消不报全完成；LAN：多网卡/受控小网段、ICMP受限/ARP、MAC备注；publicip：双栈/代理/全源失败/缓存强刷；WiFi：中英/特殊SSID/无服务/无权限区别空表、密钥不进日志；仅测本批批准且可控目标 |
| A-KILL | 用本次创建的可牺牲 TCP/UDP v4/v6 监听进程；查询保存 PID/路径/启动时间，结束前复核；PID/路径/启动时间变化、UAC取消、权限不足、目标提前退出、关键/本宿主保护均有真实结果；成功后复查端口；不能用任意日用进程代测 |
| A-SYSTEM | envcheck：多 PATH/缺工具/stub/不同 Java来源、local与remote失败分开；安装通道若选验白名单/取消/PATH/卸载保留 `~/.omp`；sysinfo：字段失败入Errors、单位/多屏多网卡准确；softver：微信两代注册表×PE分歧、目录部分扫描、官方包断流/无摘要如实显示，不自动安装；新增目标需额外批准 |
| A-SSH | 钥匙环读公钥/本地解析不泄露私钥；加密/未加密格式与 OpenSSH 互通；主机账/密钥文件/hostkey pins 分开；Include 编辑保用户原配置；生成/改口令/删除与占用/Junction围栏；部署重复不损 authorized_keys；host key 变化在发送凭据前拒绝；真实认证用验收账号并记录副作用 |
| A-WSL | 只读：系统能力/版本/发行版/默认/旧转发USB账；配置写：备份/语法失败/保存复核；动盘：可恢复测试发行版上导出/导入/克隆/注销/瘦身、空间不足/失败回退；转发只动自有账，USB 拔插/重启；无适用真机则对应能力 NOT-RUN，不以离线桩通过 |
| A-SHARE | 宿主启停与访客网页双面；选目录之外不可读写，含穿越/junction；Range/大文件/中断/取消/重名并发不覆盖；访问口令启用与禁用、变更后旧会话失效；多网卡/端口占用/防火墙；投递到memo成功/不可用反馈；停止后端口释放，用户上传文件保留；访客页面由授权测试会话/人工手机验证，不操作机主浏览器 |
| A-JSON | 标量/对象/数组、键顺序、重复键提示、19位整数与指数原字面量、Unicode、错误位置、大小/深度限制；失败不损原文；AI 若选，显式触发、CLI 缺失/超时/取消/非JSON、服务单飞和子进程收口；不得自动外发输入 |
| A-WHEEL | 普通短右键不吞、长按阈值、移动让位、任务栏旁路、管理员窗、双层/拍平分组；圆边命中、负坐标/混合 DPI/边缘防溢、真实残影人工检查；Wheel/Tray 独立保存、共用派发；停用摘钩、用户任意exe独立驻留 |
| A-OPTIONAL | webapp 若仅网址启动器：条目ID/名称/URL/顺序/空数组、外部打开与失败，不宣称登录态迁移；如选内嵌先重开架构验收。wechat若选：验收账号扫码/过期/多账号不串、重连、token更新、媒体/临时附件回收、用户另存件保留；未批准可N/A |
| A-EXCLUDED | Snipaste/terminal 没有百工入口、后台初始化、恢复任务或依赖旁路；外部终端出口按已批准模块可达；不删除旧仓/用户工程数据 |

## 7. A-MCP：AI 接入专项

1. 11 个源工具映射清楚：7 查询、2 扫描、2 portkill；批准缩减时按清单精确排除，无业务实现的工具不注册。
2. 9 个有效授权键，读侧容忍 OCR 墓碑；缺文件默认关，坏版本/未知键/尾随垃圾/超限整档拒绝；每次调用重读；GUI 改普通开关不丢 portkill 值。
3. memo masked、clipboard sensitive 整条排除；输出脱敏与载荷预算、显式截断；文件搜索不自动启程序/装组件。
4. GUI 与无头进程可并存；无头无主窗/托盘/钩子，stdout 只出 JSON-RPC；启动初始化哪些目录/日志会写盘列明，不能声称整个进程绝对零落盘。
5. 扫描保持 MCP 自身限额：端口去重最多256、60秒、部分结果 completed=false；LAN最多1024地址、256设备；不偷偷放出GUI所有参数。
6. portkill 四道门：模块/普通授权、独立 destructive 总闸、120秒一次性 token、执行时指纹与关键进程保护；撤权/总闸变化、过期/重放/未知 token、目标变化、无权限 need_elevate（不代 UAC）、执行失败消费语义与审计。
7. 客户端 JSON/TOML 配置保留无关字段；已有服务器、路径转义、缺文件/坏配置/只读、备份恢复、自检均验。
8. access 实时撤权与跨进程模块停用分别验；若后者仅启动时快照，必须如实限制，不能直接承诺即时一致。

## 8. A-MIGRATE：数据迁移与回退

按 [DATA_MIGRATION.md](DATA_MIGRATION.md) 逐数据类型执行，至少覆盖：

1. 默认旧根/绑定旧根、版本树/状态平铺旧版、memo文件与旧JSON、clipboard index+blobs、模块账/MCP授权、外部数据依赖；先 dry-run 报告。
2. 空新根、同ID冲突、坏单文件、磁盘不足、中文长路径、junction/锁文件、转换失败/进程中断；旧根摘要和时间未改，成功条目可复核。
3. 已存在的新数据不覆盖；中断后重入不重复/漏项；不能因部分失败显示“迁移完成”。
4. frpc 历史 DPAPI 仅按失效契约处理；当前明文凭据便携，遮罩非加密；不输出明文迁移日志。
5. 新旧版本目录形状/文件名不兼容时转换或明确拒绝；不能只共享旧树引用却让卸载删除源仓文件。
6. 回退到旧汉溪仍能读原数据；新根回退步骤明确；多机外部共享目录和 SSH/WSL 系统副作用不由“复制主根”假包办。

## 9. A-RELEASE：发布与升级

1. 固定版本与 release 构建，portable 在无开发工具链、无宿主 WebView2 前提下能启动；字体/图标/配置等随包或系统依赖完整列明。
2. 宿主无 WebView2 与上游仍需 Electron/.NET/JRE/WebView2 分开说明；没有安装全部上游不影响宿主首启。
3. 干净目录启动、覆盖程序升级、已有根保留、迁移失败/更新失败/回退、版本自检、单实例/托盘行为通过。
4. NSIS 若批准，装卸范围、目录不可写、已有数据、快捷方式/自启/升级与取消均验；卸载不默认删用户数据。
5. 第三方声明、图标边界和运行期提取遵守源仓专属规则；不把 RAR spike 中未核实的许可描述当发布结论。

## 10. A-PERF：资源与响应性

下面阈值为 **D18 待批准候选**。机主确定后填写正式门槛；不能在结果出来后改口径躲过失败。

| 项目 | 测量场景/方法 | 候选门槛或记录要求 |
|---|---|---|
| exe 体积 | release `baigong.exe` 磁盘字节，MiB = bytes/1048576；另列完整包体积 | 宿主 ≤15 MiB；旧骨架 ≤8 MiB 为挑战值 |
| 空闲内存 | 真实主窗、选定模块已加载、后台稳定30秒后，固定间隔采60秒；记录 WorkingSet与Private Bytes | WS中位数≤120 MiB；最大值和Private Bytes一起报告；旧60 MiB为挑战值 |
| 上游隔离 | 分别记录宿主PID与每个上游进程树 | 不把上游内存合到宿主，也不隐去总工作流成本 |
| 启动 | 首次/有缓存各5次，进程启动至首窗可交互，报告环境与中位数/最大值 | 建议热启动中位数≤2秒；网络探测不得阻塞首窗 |
| 空闲CPU | 同一稳定场景，按整机CPU比例测60秒 | 建议均值≤1%；记录核心数/后台任务 |
| 日志压力 | 真实Slint LogStream，以10万行/秒输入持续30秒，记录缓冲上限/丢弃计数/内存/输入延迟 | 不OOM、缓冲有界、尾态不丢；建议交互延迟P95≤100ms；不能只取纯RPC泵耗时 |
| 生命周期增长 | 同模块切页/窗口开关/启停50轮，观察句柄、线程、WS/Private Bytes趋势 | 不线性无界增长；缓存回收策略写明，不能仅凭一次峰值宣称泄漏 |

内存采样结束后再做下一场景，避免并行下载/编译干扰；数值记录原始样本和聚合方式。没有可用性能工具时先记录可取得的指标，其余 NOT-RUN，不编造响应时间。

## 11. A-NIGHT：2026-12-05 夜间批次验收记录

> 统一前置：`APPDATA=<一次性临时目录>` + `BG_DEBUG_INSTANCE_SUFFIX=<尾巴>` 起**隔离调试实例**（DECISIONS D44 的取证钩子），机主日用实例（pid 6984，旧构建）全程未被结束、未被写入；`BG_AUTOSTART_VALUE_NAME=BaigongProbe` 让自启写盘落在探针值名上。
> 全量闸门：`cargo xtask check` → **EXIT=0，569 passed / 0 failed / 23 ignored**；`gate` 四闸 OK（facts 含 8 个数字单源）；release `baigong.exe` = **12,521,984 B = 11.94 MiB**（D18 预算 ≤15 MiB）。

| 用例 | 前置 | 操作 | 预期/实际 | 证据 | 结论 | 清理 |
|---|---|---|---|---|---|---|
| A-NIGHT/01 下载中途取消 | 隔离实例，fresh 数据根，airsnip 未装 | `BG_SMOKE_COMMAND="open:airsnip\|@1200 install:1.1.1"`，`BG_SMOKE_SHOT_MS=2600`（即开跑后约 1.4s）抓帧 | 预期：版本行显「下载中 + 百分比」且操作列那颗钮变「取消」。**实际相符**（v1.1.1 行「下载中 0%」+ 蓝点 + 进度条 + 钮面「取消」） | `target/d33-downloading.png` | PASS | 临时根随进程退出删除 |
| A-NIGHT/02 取消的档位与零残留 | 同上 | `…\|@5200 cancel-install`，7s 抓帧；随后查盘 | 预期：回执是**取消档**、不标红、界面回到可操作、磁盘零残留。**实际**：绿条「已请求取消…」→ 终态「安装：已取消安装 1.1.1」，行回到「可安装」无红行；`versions/airsnip` 整件不存在、`.downloads` 空、退出编排报「journal 干净」 | `target/d33-cancelled.png`、`d33-cancelled-final.png`；`install_cancel_net --ignored` 断言同三件 | PASS | 同上 |
| A-NIGHT/03 取消响应时延（**已知短板**） | 同上，链路停在 0%（无字节到达） | 02:25:08 置取消位，观察终态 | 预期「随时可取消」；实际**位已置但直到读空闲超时档才落定**（26s 后仍未终态，超时上限 120s）。引擎闸只覆盖"块边界"，链路不吐字节时够不着 | 本轮实测记录 + `fetch.rs` 的 `DOWNLOAD_READ_IDLE_SECS=120` | **PASS**（时延档已于 2026-12-05 由机主拍定 15 s 并落地，见 A-NIGHT/17） | 无残留 |
| A-NIGHT/04 开机自启开关 | 探针值名 `BaigongProbe` | `settings → autostart-toggle:on` → `reg query HKCU\...\Run` → `:off` → 再查 | 预期：开 = 条目存在且指向当前 exe；关 = 条目消失。实际相符（`BaigongProbe REG_SZ …\target\debug\baigong.exe`；关后 grep 零命中）；设置页同行显示**回读到的指向** | `target/a7-autostart-on.png`、`a7-autostart-off.png`、`reg query` 输出 | PASS | 探针值名已删；机主真实 Run 项未被触碰 |
| A-NIGHT/05 通知开关真的接在投递口上 | 隔离实例 | 关开关后走终态路径 | 预期：关了就不投递（不是"投了但看不见"）。实际由 `notify_allowed` 判定，闸 `notify_switch_gates_the_balloon_path` 红过再修（开关落盘对但没读 = 装饰品） | 闸名单 + `dispatch_offline::notify_terminal_roundtrip_is_persisted_and_reported` | PASS（**气泡是否真弹出 = NOT-RUN**，需人眼） | 无 |
| A-NIGHT/06 自身版本可见面 | release 构建 | 右键属性 + PowerShell 读 `VersionInfo`；设置页读版本行 | 预期：`FileVersion/ProductVersion=0.0.1`、`ProductName=Baigong`、`OriginalFilename=baigong.exe`；设置页显示同源版本且 `exe_stamp=embedded`（不显示 skipped 后缀）。实际相符 | PowerShell 输出 + `target/smoke-settings.png`；闸 `generated_res_carries_the_same_version` 解 `.res` 字节 | PASS | 无 |
| A-NIGHT/07 自检新版不可达档（**2026-12-05 已升级为真仓验证，见 A-NIGHT/18**） | 隔离实例，`SELF_REPO` 当时为推定值 | `settings → check-self-update`，45s 抓帧 | 预期：不可达必须说"查不到"，**不得**说"已是最新"。实际：红字「远端不可达,无法判断（下载失败: …all mirrors failed…timed out reading response）」，`has_update` 为 `null` | `target/c14-selfupdate-final.png`；闸 `unreachable_and_empty_are_distinct_and_never_claim_latest` | PASS（同时证明 `SELF_REPO` 推定值不对 → 待裁决） | 无 |
| A-NIGHT/08 搜索面板史上第一次真开/真关 | 隔离实例 | Ctrl+K 开面板 → 面板外点一下 | 预期：面板真出现在屏上、点外面真关。实际相符（根因 = `PopupWindow` 不吃 `visible`，见 #36；`is-open` 单向同步补回点外关闭） | `target/c13-palette-open.png`、`c13-palette-closed.png` | PASS | 无 |
| A-NIGHT/09 悬停浮层 | 隔离实例，真光标 `SetCursorPos` 到 FlClash 行 | hover → 泵 450ms → 气泡 | 预期：气泡显示该模块**一句话说明**（来自 `CatalogEntry.description`，不是合成句）。实际相符：「FlClash 代理 · 收纳 Clash 系代理客户端 FlClash」，行右缘定位 | `target/n10-hover-bubble.png`；闸 `description_single_source_sampled_against_hanxi` | PASS | 光标已还回原位；临时根已删 |
| A-NIGHT/10 两层导航与视口高度（含一条"复核后追加发现→已修"的往返） | 隔离实例，fresh 折叠记忆 | `open:frpc\|@1200 open:flclash\|@2400 home` | 预期：无记忆全折叠；open 后**只**展开所在组；视口不再被垫块对半分。**实际：这三条都成立**（网络与传输展开、其余保持折叠、视口 ≈340px）。**但主会话逐像素复核该帧后另发现一条呈现缺陷**（已修，见结论）：分组区内容**从底栏文字底下穿过去**——「开发者工具 1 ▸」那一行正压在「Ctrl+K 搜索 / Esc 回工作台」两行提示上（747px 窗高、2 条 recents、六组全在的场景）。也就是 ScrollView 的裁剪矩形延伸到了底栏之下，而不是在底栏上沿收口 | `target/n4-recents-fixed.png`（缺陷本体在这帧里）、`target/n4-recents-fixed2.png`（修后同场景：底栏「Ctrl+K 搜索 / Esc 回工作台 / 设置」三行文字干净无叠字，分组内容在底栏上沿收口，末组「开发者工具」改为滚动可达）、`target/c13-palette-open.png`（576px 窗高下同样只到第五组） | **PASS**：缩水与穿底两条都修掉。闸从"单眼下界"升级成**四边夹逼**（`vh = vb − vy` 自洽 + `vh > 260` 防缩水 + `vb` 抵达底栏块首 ±3px + `vb ≤ 底栏文字上沿`），灵敏度已验（把垫块加回去当场红 177.5px） | 无 |
| A-NIGHT/11 最近使用 MRU 与共存 | 隔离实例 | 连开 airsnip→frpc 后读 `app.json` | 预期：队首=最近、≤6、与主题/折叠/通知四键互不抹。实际相符（`recent_modules:["frpc","airsnip"]` + `nav_open_groups` + `notify_terminal` 同档） | 闸 `recent_is_mru_capped_and_deduped`、`recent_survives_other_writers`；`app.json` 原文 | PASS（数字键 1–9 的**键事件注入** = NOT-RUN） | 临时根已删 |
| A-NIGHT/12 托管进程输出脱敏 | 无 UI | 与 `main.rs` 同装法灌一行假密钥 | 预期：事件里无明文、保留键名与 `***`；未装钩子时原样透传（证明规则来自装配而非硬编） | 闸 `module_log_lines_are_redacted_by_the_shared_rule` / `unmasked_flow_passes_lines_through_unchanged` | PASS | 无 |
| A-NIGHT/13 提权参数块对表系统解析器 | 无 UI | 自拼参数块交回 `CommandLineToArgvW` 逐格还原 | 预期：往返一致；两侧规则分歧的输入必须拒。实际相符（该闸当场抓出两回：`say "hi" there` 变三 token、`my dir\` 翻倍被原样还成两枚） | 闸 `quoting_round_trips_through_the_windows_parser`、`command_line_rules_are_explicit` | PASS（真 UAC 弹窗档 = **NOT-RUN，需人工在场**） | 无 |
| A-NIGHT/14 命名管道客户端自环 | 一次性私有管道名（不碰任何上游实例） | 测试内自建服务端 → `send_line("Quit")` | 预期：服务端收到的字符串**等于** `Quit`；无服务端时如实失败并落 NoServer/Timeout/Busy 之一 | 闸 `send_line_delivers_to_a_real_pipe_server`（`--ignored` 按名点跑）、`send_line_fails_honestly_when_no_server`、`sid_and_quicklook_pipe_name_are_real` | PASS | 管道随进程关闭 |
| A-NIGHT/16 日志档名按机主日历（tz 注入端到端） | 需要 **release 构建真跑一次** | 期望：本地凌晨 03:0x 跑出的档名是 `app-2026-12-05.log` 而不是 `-12-04` | 三块拼图各自绿：① `local_offset_matches_the_os_local_clock`（与 OS 两把钟逐分钟一致，本机 UTC+8 → 480）② release 专属闸 `init_wires_dated_file_and_redaction` ③ `main.rs` 在 `logging::init` **之前**注入偏置（两行，静态核对）。**没拼起来的那一块**：调试构建根本不写文件档（文件汇只在 `not(debug_assertions)` 分支），而 release 实例与机主日用实例共用同一个全局互斥体 `{app_id}.main` —— 跑它会唤到机主的窗，本轮按红线不碰。现场核对：机主日用实例是 **B10 之前的旧构建**，它仍写单文件 `%APPDATA%\baigongdata\logs\baigong.log`（不是日期档）—— 也就是说"旧档名 + 无保留上限"这一条在机主机器上今天还是事实，本批的日期档只在新一轮构建里生效 | 上述闸名 + 旧档实测 | **NOT-RUN**（差一次 release 实拍）。机主让位后一条命令即可收口：`APPDATA=<临时目录> target\\release\\baigong.exe` 跑 5 秒，看 `logs/` 里的档名 | 无 |
| A-NIGHT/15 注册表往返零残留 | HKCU 自建探针键 `Software\BaigongProbe\<pid>` | 写→读回→删→重复删幂等→`RegDeleteTreeW` 连根拔 | 预期：读回一字不差（含结束 NUL 口径）、重复删幂等、探针键彻底消失。实际相符，且用 `reg query` 外部复核 | 闸 `registry_round_trip_leaves_nothing_behind`（按名点跑）+ `reg query` 输出 | PASS | 探针键已删（首版曾留残键，被"零残留写成断言"抓出） |

| A-NIGHT/17 读空闲档 15 s（机主裁决落地） | 无网络依赖 | 改常数 + 两道防漂 | 预期：① 常数 = 15；② 空闲超时仍属**瞬时档**（超时后重敲，不是"这趟白下了"）；③ 有人把它改回大数必须当场响。实际相符 | 闸 `read_idle_timeout_is_the_owners_fifteen_seconds`；`gate(facts)` 第 9 个数字 `download-read-idle-secs=15`，**变异验证**：临时改 20 → 报「代码 Some(20) vs 文档 Some(15)」并 exit 1，改回 → 9/9 OK | PASS | 无

| A-NIGHT/18 自检新版打到真仓（D49 定案后复跑） | 隔离实例，`SELF_REPO = han-xi-ya/baigong` | `settings → check-self-update`，20s 抓帧 | 预期：仓连上了但一条 release 都没有 → 必须落 `empty_release` 档，说"没有任何版本记录"并带出仓地址；**不得**转红（那不是故障），**更不得**说"已是最新"。实际相符：灰字「远端没有任何版本记录（https://github.com/han-xi-ya/baigong 没有任何 release）」 | `target/n8-settings-page.png`（同帧还带出六组全折叠的出厂态）；闸 `unreachable_and_empty_are_distinct_and_never_claim_latest` | PASS | 临时根已删 |

### 11.3 2026-12-06 夜间批 12/13（N5 页签件 / N9 尾 `rt:` 提取轨 / T25 发布链 / 台账复核改口）

| 用例 | 前置 | 动作/判据 | 预期与实测 | 结论 | 备注 |
|---|---|---|---|---|---|
| A-NIGHT/30 N5 页签组件（离线） | 无网络、无消费者（frpc 未获准 = 预期） | `cargo test -p ui-lib --test tab_strip` + `cargo build -p ui-lib`（零 warning）+ clippy | 预期：空/单/多三档渲染面、←/→ 首尾环移、Home/End、`last_emit==current==shown` 同账、陌生键 Rejected、深浅两档六色两两不等且 WCAG 达标、真溢出时选中那颗几何全在视口内、UI 内零显示字符串 | 实测 1 passed；`cargo build -p ui-lib` 零 warning；clippy `-D warnings` 干净 | 首个消费者接线样例已随子任务汇报归档；真机截图属 N6 复验面，本批未出 |
| A-NIGHT/31 N9 尾 `rt:` 提取轨（原语 + 两处显示面同源） | 只读本机真 PE，零写入零临时件 | `cargo test -p bg-win32`（lib 119 + iconfile 10 + gdi 1）；`cargo test -p bg-app --lib runtimeicons`（6）；`ui_navigation::runtime_icon_paint_scenarios` | 预期：尺寸=请求、alpha 有非零、七档失败无静默（**全透明必须报错**）、只读可证（长度/mtime/创建时间不变）、GDI/USER 零漂移；刷新面**只改图标两格**，撤像素回落矢量不空白，陌生 id 不波及他行 | 实测全绿。**变异验证**：往刷新函数塞一行 `it.status = "running"` → 当场红「刷新图标不许动 status 格」 | 现场证据：自家 `baigong.exe` 与 kernel32/msvcrt/win32u 都是 `NoIconResource` —— 宿主不嵌图标，正是这条轨要存在的理由 |
| A-NIGHT/32 T25 发布链检查面 | 只读 GitHub API；不发布不打 tag 不改版本号 | `cargo test -p bg-app --test self_version`（16）+ `cargo test -p xtask`（24）+ `cargo xtask release --check` | 预期：资产形制表驱动（`baigong.exe`/`notes.txt`/大小写错/`.msi`/`baigong-.zip` 全不命中且落 `update_no_asset` 并点名期望名）；五处版本同源；「未测」不得算进"通过" | 实测 16 + 24 绿；`release --check` 报真缺口：**版本号仍是占位 0.0.1**（D43② 未裁）、真仓零条 release ⇒ 形制从没被真发布验证过（⑦⑧如实"未测"）。**实改验红**：模板改 `baigong-0.0.9.zip` → 同源项 + 形制表两条红 | 数字单源第 12 个 `release-probe-releases=100`；首发资产必须逐字叫 `baigong-<版本>.zip` |
| A-NIGHT/33 台账复核改口（只读审计） | 无 | 按符号名数消费点，逐条对撞 PLAN/README/MODULES 的"已实施"声明 | 实测改口四处：PLAN 的 N4「直达已落地」→ 直达半条不成立（指 D51）；PLAN 的 C13「`rt:` 只留形状不实现」→ 已实现；README「根属性 20→8」→ 实测 15 个 in/out + 6 个 out 派生；MODULES 在册 3 家 → 5 家（显示名逐字取 `spec.rs` 的 `name_cn`）。**审计方法本身差点造假案**：按模块名数 `jobobject::` 得 0，会误判"进程树兜底没接"，实际 S4 流程真接了 → 方法记进档案 #39 | PASS | 复核口径：数消费点用符号名，不用模块名 |

### 11.2 2026-12-06 夜间批 9（A1 三形态 / B8 续传 / D45 / N8 尾 / 体积闸 / N4 改判）

| 用例 | 前置 | 动作/判据 | 预期与实测 | 证据 | 结论 | 备注 |
|---|---|---|---|---|---|---|
| A-NIGHT/19 三种安装形态离线判据 | 无网络、无真安装器（执行面注入假档） | `cargo test -p bg-app --test install_channels` | 预期：argv/命令行定形、退出码六档互不相同、卫兵命中拒装发生在安装器启动前、不可取消段不伪报、失败零残留 | 实测 **30 passed / 0 failed** | PASS | 真机另欠三项：真 msiexec 提一次、真 NSIS 装一次（到底套几层目录）、HKCU 卫兵真表扫描 |
| A-NIGHT/20 断点续传四档服务器 | 本地 `TcpListener` 假服务器 | `cargo test -p bg-artifact`（含新建 `tests/resume.rs`） | 预期：206 才续、200 整下且不再发分段请求、416 作废半件整下、中途掐线续到精确字节、段中取消件与账一起清、伪造前缀被摘要抓到 | 实测 lib **129 passed** + resume **9 passed**（重复 3 轮无 flake） | PASS | `DOWNLOAD_READ_IDLE_SECS=15` 一字未动（数字闸仍钉着） |
| A-NIGHT/21 `Install{version:None}` 的取消入口（D45 销账） | 隔离临时数据根，无网络 | `cargo test -p bg-app --test d45_install_target` | 预期：只发进度不标行、旧请求号不作数、引擎定版后那一行必须「下载中」且取消投递通、带版本入口不退化 | 实测 1 passed；**变异验证**：撤掉回灌优先级 → 红在「定版后那一行必须是下载中档（实测 1.1.1 仍是"可安装"）」 | PASS | 取消契约未动（`CancelInstall{module}` 按模块，不需要版本号） |
| A-NIGHT/22 组头六枚矢量图标（N8 尾销账） | 无 | `cargo test -p bg-app --test ui_navigation`（`group_glyph_scenarios`）+ `cargo test -p bg-modules --lib` | 预期：在册六名各有非空 path 且两两不等；未命中名（含 `app:` 轨、带 `i:` 前缀、尾空格）一律拒；下发面图标非空；openidea 行图标从 box 变 code | 实测 ui_navigation ok、bg-modules 8 passed；`built_items_carry_resolved_icons` 与 `icon_tracks_resolve_and_never_blank` 两条旧断言已按新行为翻案 | PASS（离线） | **屏上真机目测仍欠**：六枚在深浅两主题下是否可辨、与 workbench 那枚是否看得出区别 —— 归机主 |
| A-NIGHT/23 体积进自动闸（新增第 5 道闸） | 需 release 产物 | `cargo run -q -p xtask -- gate` + `... -- facts` | 预期：`gate(size)` 报实测 MiB 与余量；产物不在明说 SKIP 不假通过；`exe-budget-mib` 进数字单源表（第 10 个） | 实测 `gate(size): OK (宿主 exe 12.02 MiB ≤ 15 MiB,余量 2.98 MiB)`；**变异验证**：预算改 11 → size 报超预算（当时产物 11.94 MiB，超 0.94 MiB）且 facts 报「代码 11 vs 文档 15」，两条都红 | PASS | 内存预算（空闲 ≤120 MiB）仍**没有**自动闸，只有文档记录 |
| A-NIGHT/25 崩溃现场端到端 + 裁决执行机制 | debug 产物真 spawn（临时 APPDATA，自收尸） | `cargo test -p bg-app --test crash_scene -- --ignored --nocapture` | 预期：现场恰好一行、含 标记/线程/位置/回溯 四字段、默认钩子不被吞 | 实测 1 passed；现场行全文见 BASELINE §2.5.13。**同时实测出一条以前没写过的差异**：debug 档 panic 后进程**不退出**（7s/14s 两次取样仍在场），"崩了就退出"实际由 release 的 `panic="abort"` 兑现 | PASS | 该设置由 `gate(profile)` 钉住，见 A-NIGHT/26 |
| A-NIGHT/26 release 编译档进闸 + 正式版日志档名实测 | 需 release 产物（`gate(size)` 同前置） | `cargo run -q -p xtask -- gate`；另真跑一次 release 产物看落盘 | 预期：`[profile.release]` 五条逐条对值（panic=abort / strip / opt-level=s / lto=fat / codegen-units=1）；日志档名 = `app-<本地当天>.log` | 实测五行全 OK；产物日志 `baigongdata/logs/app-2026-12-06.log`（1530 字节，时间戳带 +08:00，敏感键名零命中）。**变异验证**：`panic` 改 `"unwind"` → `gate(profile)` 违规且 `gate` 退出码 1，改回全绿 | PASS | 以前这条挂在"要机主亲眼看一下"清单里，现在两条都不用人眼了 |
| A-NIGHT/27 常驻内存进闸 | 需 release 产物；**机主自己不能开着百工**（撞互斥体会 SKIP） | `cargo xtask perf` | 预期：真起发布产物、静置 8s、6×2s 采样取工作集最大值判 120 MiB；漂移只报告；读不到进程时把退码/同名进程/采样器原始输出/它自己的日志尾部一起端出来，不半截话 | 实测 max=**28.6 MiB**（专用 13.3，线程 29，漂移 +5.9）→ OK 余量 91.4 MiB。采样器自身踩过一次形状坑（PowerShell 单引号里 `` `t `` 不转义 → 三个数挤成一行），已改成一行一个值并加 4 条 xtask 单测钉住 | PASS | 撞机主实例时判 SKIP 并说明原因，不假通过；长跑实例参照值 47.7 MiB（专用 22.3） |
| A-NIGHT/28 图柄查找规则只有一份（分叉修复） | 无 | 三帧截图对比 + `cargo test -p bg-app --test ui_navigation`（`group_glyph_scenarios` 第④段） | 预期：同一个模块的解析值在侧栏行与首页卡片上必须是**同一枚图**；池内名经 `IconLookup` 与直接查池同值；非池名落 `Glyphs`；陌生名落 generic box 不为空 | 修前实测分叉（`target/navB-groups.png` 卡片=通用盒、组头=尖括号）；修后同帧一致（`target/navD-card-fixed.png`）。深色另有一帧 `target/navC-groups-dark.png`，六枚组头都可辨 | PASS | 顺带把"主题深浅两档"这条人工项用图证掉了（回执"主题已保存，重启后仍然有效"也在帧里） |
| A-NIGHT/29 C15 只读预检端到端（引擎 13 条 + 界面链） | 隔离 `APPDATA`，无网络 | `cargo test -p bg-kernel`；`cargo test -p bg-app --test ui_navigation`；真点一次设置页「只读预检」并看落盘清单 | 预期：只探约定位置不扫盘、只读可证（逐字节+mtime 不变）、余量/写入者探不到时报「未知」不报「够/没人写」、报告经同一道脱敏闸、屏上一行话来自装配根、失败清空上次成功话术、清单落 `state/migration-preflight.json` | 实测 bg-kernel 13+13+10 全绿、clippy 零警告；端到端屏上「发现 0 个源根 · 注意 0 条 · 未指定目标(仅发现+盘点)」，清单 1636 字节 | PASS | 搬家那半条（§4 第 4-9 步）一条没做，要机主批准；`MigrationPlan` 消费方为零 |
| A-NIGHT/34 N10 悬停气泡的屏上在场（自动取证尝试） | 真起调试产物 + 真光标移到侧栏行（悬停前先置前） | 窗口枚举量具 + **正对照**（同轮开搜索面板） | 预期：悬停时某扇无标题窗随文案变宽 ≥40px；对照时刻搜索面板那扇也必须变宽 | 实测**两个时刻都没有任何窗变宽**；正对照同样失败 ⇒ 量具看不见 Slint 浮层（`PopupWindow` 不在顶层窗枚举里；14×14 那扇是 `Winit Thread Event Target`）。**结论：N10 屏上档仍未证实，既没证有也没证否** | **NOT-RUN**（不是 FAIL） | 量具与支撑口已删除，不留死码；保留 `smoke_hover` 置前改进；方法记进踩坑档案 **#40** |
| A-NIGHT/35 空闲常驻内存的长窗口观测（28 分钟） | 需 release 产物；机主不能开着百工（会 SKIP） | `cargo xtask perf --soak 28` | 预期：给出逐次序列与后半程区间跨度；后半程跨度小 = 涨到头了 | 实测 22.6 → 28.1（第 1 分钟）→ 之后 26 分钟恒 28.2–28.3；**后半程跨度 0.0 MiB**；专用 max 12.5；线程 19；预算 120 MiB 余量 91.7 | PASS | 只答"空闲不泄漏"；开很多页、最大化窗口、被托管软件自身内存三项**不在本条覆盖面**，已在 BASELINE §2.5.19 写清 |
| A-NIGHT/24 命令面板 1-9 直达（**由"已实施"改判为缺陷**） | 隔离临时数据根，键事件经 `Window::dispatch_event_with_result` 注入 | `cargo test -p bg-app --test palette_keys`（现挂 `#[ignore]`） | 预期（原设计）：面板在场按 1..9 逐位直达、越界拒接、关板不动作 | 实测**场景1 第一键即红**：面板一开焦点链落到 `LineEdit`，数字被当正文吃掉，`rootkeys` 的 1-9 臂收不到键事件；探针四组取证已还原 | **FAIL → 记账 D51** | 修法三选一待机主裁决；闸门已写好，裁决后**零改动转绿**。不许为凑绿改断言 |

**一条未复现的观察（不当结论，只留档）**：A-NIGHT/18 之前那一帧（`target/c14-selfupdate-realrepo.png`，同一条命令、同样的全新 APPDATA）里，我读到侧栏有四个组呈展开态、桌面增强下显 AirSnip 行、开发者工具下显 OpenIDEA 行；随后用**完全相同的命令**复跑两次（`target/n8-settings-page.png` 与 `target/n8-fresh-profile.png`）都是六组全折叠、且 `app.json` 一次都没被写过（`nav_open_groups` 出厂为空）。两次复现不出来，所以**不记为缺陷**，只记在这里：若日后再现，先查 `nav_set_open` 的调用来源，而不是先怀疑渲染。


**这批的三条"结论降级"记录**（不写就等于是掩盖）：① 阶段 4 台账里"Ctrl+K/Esc 已验"自本日起降级为**当时未验**（只验了属性，屏上没有面板）；② N9 图标在子任务交付时一度按假归属做成"全部 generic"，已按 D31/D42 纠正后才有 A-NIGHT/09 那一帧；③ 本轮**没有任何**"气泡真弹出/真被看见"的证据（离线与 API 返回码都证不了呈现），A-NIGHT/05 的目测档保持 NOT-RUN，等机主在场一次。
