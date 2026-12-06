
> **§7.6-1 开工前必须先解的一个结（05:2x 主会话核过，别到手上才发现）**：
> markeron 的奇偶账按现形制**做不出来**。装配根往方言层补事实只有一条通用通道 ——
> `bootstrap.rs:265-290` 那一支把 `exe` 注进 args，注释里明写"**按 id 点名就是 §6.7 那一族要防的写法**"。
> 而"哪些模块要机主侧状态"（markeron 要 drawing，别的不要）本质是**按 id 的名单**：
> 照 `exe` 那样无条件注入 `drawing` 会污染全部托管家（判据 `non_catalog_id_refuses…` 那一族会红），
> 照 id 点名就是把刚拆掉的硬编再写回来。
> ⇒ 正解是给方言层加一枚**声明位**（本家要哪几件"装配根才有的事实"，像 `exe` 一样由 spec 声明、
> 由装配根按声明供给），三处落点：`bg-artifact::spec`（新字段）+ `bootstrap` 供给支 + `markeron/spec` 声明。
> 这是**引擎件**（约 1 人日），不是"顺手补个账"，所以没在今晚做，别当漏做记账。
# 百工功能模块与取舍总表

> 版本：2026-12-03。源码身份全集 53 项，全部逐项列出。表内“建议”“优先级”“复杂度”是规划判断，不是机主批准；除已排除项，具体实施范围见 [DECISIONS.md](DECISIONS.md) 的批准记录。
> **2026-12-06 机主点名批准 16 家开工（DECISIONS D52）**：openidea、ccswitch、windterm、termora、flclash、frpc、markeron、quicklook、eartrumpet、translucenttb、bcu、rufus、nanazip、piik、mangodisk、papertodo。执行按形态凑批（批 A MSIX / 批 B zip 便携 / 批 C 信使服务 / 批 D XL 与依赖 A5 的）。
> 当前百工注册 5 项（AirSnip 截图、FlClash 代理、frp 联调、NanaZip 压缩、OpenIDEA；显示名逐字取 `spec.rs` 的 `name_cn`，2026-12-06 复核更正，原文只列了三家），完成边界见 [BASELINE.md](BASELINE.md)。下面列的是源功能与建议去向，不能读成已完成清单。

## 1. 读表规则与计数

| 口径 | 数量 | 解释 |
|---|---:|---|
| 源仓业务身份全集 | 53 | 以 `../hanxi/internal/app/catalog.go` 为准 |
| 广义第三方程序托管/包管理 | 34 | 包括 frpc 的托管部分、EarTrumpet 的系统包管理 |
| 自建业务 | 19 | 包括 fileshare、envcheck、WSL；frpc 不重复计算 |
| 有版本子系统 | 33 | 广义 34 减 EarTrumpet；不能与上两行相加 |
| 有进程子系统 | 31 | 广义 34 减 EarTrumpet、NanaZip、Douzy |
| 已排除 | 2 | Snipaste（D12）、内嵌终端；仍留行防止被重新迁入 |
| 余下候选 | 51 | 候选不等于批准数，webapp/wechat 等仍待裁决 |

旧仓文档的“20 自建”是 `53 - 33 个版本面` 的补集统计，包含没有 version/ 的 EarTrumpet；本表为功能决策改用 34/19，避免将 EarTrumpet 当自建业务。`modpath`、空 `omp/` 不入业务表，已移除的 OCR/VSCode 不重新加入。

**优先级建议**：P0 = 首批候选或已集成能力收口；P1 = 常用扩展；P2 = 需要时再做。优先级不构成自动实施授权。

**复杂度建议**：S = 普通声明适配；M = 有专属数据/唤窗；L = 安装形态、多窗口或明显状态编排；XL = 多条生命周期/多实例业务。指公共能力具备后的增量，不代表固定行数；共享能力缺失时须加上 T10/T11/T13 等前置。

表中“验收”引用 [ACCEPTANCE.md](ACCEPTANCE.md)。所有真实程序类按自身适用能力验 A-HOST，不能给无进程/无更新源的模块伪造启停或更新。

## 2. 第三方托管与混合模块（34 项）

### 2.1 高频工作台与开发工具（14 项）

| 模块 ID / 用户价值 | 源功能与必须保留的子能力 | 关键特例 / 数据边界 | 建议取舍 | 优先/复杂度 | 工作包 / 验收 |
|---|---|---|---|---|---|
| airsnip / 截图、贴图 | 版本下载/导入、启停、截图、剪贴板贴图、设置、受控自更新 | 无主窗；WM_COMMAND 后复探对应窗；权限失败要明确；F1 冲突；现有 Rust 方言仍未全部接通 | 保留；先收口已有示范链 | P0 / L | T09；A-HOST、A-AIRSNIP |
| everything / 索引文件搜索 | 主程序版本/通道、原生唤窗、ES 组件管理、查询、复制路径/打开位置 | **ES.exe 窗口消息 IPC，非 HTTP 搜索服务**；ES 独立版本；官网专用列表与逐版摘要；索引尚未就绪要报原因 | 可缩成原生唤窗；若选内嵌搜索须保留 ES 查询闭环，不做图标网格 | P0 / L | T09；A-HOST、A-EVERYTHING |
| openidea / IDE | stable/nightly、安装/导入、活动版、启停/唤窗、启动前控制自更新 | 数据共享 `%APPDATA%/ai.l0ng.openidea`；nightly 展示与 stable 红点分开；无空闲结束 | 保留；Channels 与 TOML 受控键先补齐 | P0 / M | T14、T03；A-HOST、A-UPDATE |
| ccswitch / 模型供应商切换 | 版本、导入、活动版、唤窗、数据入口 | `~/.cc-switch` 共享；Tauri 信使；portable 锚点；删版本不删供应商数据 | 保留原版 GUI，百工只管生命周期 | P0 / M | T14；A-HOST |
| windterm / SSH 等终端 | ZIP 版本、整套导入、启动/唤窗、会话数据保留 | 多实例 Qt，无信使；会话随程序目录；缺官方摘要要如实分级；外部会话结束属显式操作 | 保留，作为外部终端出口之一 | P0 / L | T14；A-HOST、A-PROC |
| termora / SSH/SFTP | app-image 版本、导入、数据模式、启停/唤窗、运行时判定 | 自带 JRE；默认共享 `~/.termora`，便携 data/ 是用户选择；pre 版本可能为实际主干 | 保留；不自动新建便携 data/ 导致会话“消失” | P0 / L | T14；A-HOST、A-PROC |
| paseo / Agent 编排 | stable/beta、版本、导入、启停、唤窗 | 共享 `%APPDATA%/Paseo` 与 `~/.paseo`；二次启动可能新窗；无窗 daemon/agent 不等于闲置 | 保留；不得按闲置结束任务 | P1 / L | T14；A-HOST、A-PROC |
| dbx / 数据库 GUI | 版本/导入、活动版、启停/唤窗、数据目录 | portable.dbx 锚点；`DBX_DATA_DIR` 稳定数据根；备份 worker 可能独立，不能按同名进程广播终止 | 保留；数据改道是必需业务契约 | P1 / L | T14；A-HOST、A-PROC |
| gonavi / 数据库 GUI | 版本/导入、启动、直接唤窗 | `~/.gonavi` 共享；无单实例协议，二次启动会多开；摘要按其真实来源 | 保留；不要复制 DBX 的数据改道 | P1 / M | T14；A-HOST |
| flclash / 代理客户端 | ZIP 版本、整套导入、启停、直接唤窗 | 文件锁单实例，二次拉起不唤窗；共享上游订阅目录；配置在原生 GUI 操作 | 保留原版入口；不另造内嵌 Web 控制台 | P0 / M | T14；A-HOST |
| frpc / 多项目穿透联调 | 版本绑定、项目 CRUD、TOML 双向转换、多实例、状态、日志、token | 每项目 Guard；token按ADR-0004明文便携且不进日志，runtime配置停止/重启清扫；版本面不能替代业务 | 保留核心；高日志虚拟化，复杂配置按批准范围 | P0 / XL | T15；A-FRPC、A-HOST |
| ddnsgo / 动态域名 | 版本、启停、监听端口、就绪检测、打开上游控制台 | `DDNS_GO_DAEMON`、回环监听、端口就绪；共享用户配置；写配置静默期；旧内嵌子窗改外部浏览器须裁决 | 保留服务；建议浏览器管理，不重写上游 Web UI | P1 / L | T14、D1；A-HOST、A-PROC |
| rustdesk / 公网远控 | 便携版本、导入、启停、唤窗；安装版管理另选 | 自解包启动器秒退，须跟真实进程树；共享远控数据；系统服务不得默认为自有进程 | portable 先行；MSI 管理按 D9 | P1 / L | T12；A-REMOTE、A-HOST |
| subnetdesk / LAN 远控 | 便携版本、导入、启停、唤窗；安装版管理另选 | 独立 LAN fork，与 RustDesk 身份/配置/协议不同；接力进程；互不误杀 | portable 先行；共享机制不合并身份 | P1 / L | T12；A-REMOTE、A-HOST |

### 2.2 桌面增强与系统工具（11 项）

| 模块 ID / 用户价值 | 源功能与必须保留的子能力 | 关键特例 / 数据边界 | 建议取舍 | 优先/复杂度 | 工作包 / 验收 |
|---|---|---|---|---|---|
| keyviz / 按键可视化 | 版本、导入、启停、状态、设置入口说明 | MSI **管理提取 `/a`**，不是系统静默安装 `/i`；无远程设置协议；配置在 APPDATA | 需要演示再选；保留真实提取形态 | P1 / L | T10、T14；A-FORMS、A-HOST |
| eartrumpet / 每应用音量 | 官方直装检测、最新版、安装更新、AUMID 启动、退出、卸载、商店版冲突说明 | appinstaller→appxbundle→系统注册；无 Job；不随宿主退出；商店版只检测 | 包管理链具备后保留；可选择仅外部入口 | P1 / L | T11、T14；A-PACKAGE |
| translucenttb / 任务栏透明 | portable 版本、启停、状态重设；MSIX 安装/激活/缓存/卸载；孤儿数据隔离 | portable/MSIX 双形态共用单实例；WinUI 依赖；孤儿数据改名备份；注册态、缓存态、运行态分开 | 建议先选一种形态，第二形态另批 | P1 / XL | T11、T14；A-PACKAGE、A-HOST |
| markeron / 屏幕标注 | 版本、活动版、启停、切换标注 | portable 锚点；信使动作是“切换标注”，不是简单显示主窗 | 保留；页面/轮盘/托盘同一动作 | P0 / M | T14；A-HOST |
| quicklook / 空格预览 | 官方 ZIP/导入、启停、探活、Quit/Reload | 管道含 SID；长路径/反斜杠目录；无远程设置窗口协议；默认驻留政策不能被统一 kill 覆盖 | 保留；随退出政策按 D21 | P0 / L | T04、T14；A-HOST、A-PROC |
| litemonitor / 硬件监控条 | ZIP/整套导入、启停、直接唤窗、依赖提示 | 包装目录、themes/plugins/settings 一起保留；.NET 与权限需实际检测；指标由上游提供 | 保留原版 GUI；不新增百工指标引擎 | P0 / M | T14；A-HOST |
| bcu / 应用卸载器 | portable/fdd 变体、版本、导入、启动/唤窗、运行时检测 | 管理员；外层短命启动器，应直启内层稳定 EXE；数据随套件 | 保留；不用执行真实软件卸载来证明托管可用 | P1 / M | T14；A-HOST、A-PROC |
| rammap / 内存观察 | 官方同址最新版、日期令牌、导入、启动/退出、更新 | Last-Modified 日期不是 semver；无官方 SHA 不得虚标；按架构选 EXE；管理员 | 保留；不在宿主内复刻内存操作 | P1 / M | T14；A-HOST、A-UPDATE |
| rufus / USB 启动盘 | 便携单 EXE 版本、导入、启动、直接唤窗、受控 ini | 管理员；第二实例会弹错；裸 EXE；写盘由上游交互，验收不碰用户磁盘 | 保留工具托管，不加百工一键写盘 | P1 / M | T10、T14；A-FORMS、A-HOST |
| nanazip / 系统压缩工具 | stable 包、可信缓存、部署/更新/降级确认、卸载、取消、包状态 | msixbundle 身份/发布者/版本/架构；AUMID；无 Job；删除缓存不等于卸载 | D5 决定完整部署或外部入口 | P1 / L | T11；A-PACKAGE |
| mangodisk / 存储分析、清理及系统工具 GUI | 官方版本、单 EXE 落位、活动版、启停/唤窗、PE 身份验证 | **不是百工自建扫描/清理引擎**；单 EXE、落盘定名、Tauri 信号窗；旧 spec 草案把业务解释为网盘挂载不应照抄 | 如需则托管原版 GUI；不复刻其扫描清理 | P2 / M | T10、T14；A-HOST、A-FORMS |

### 2.3 效率、媒体及长尾（9 项，含一个已排除）

| 模块 ID / 用户价值 | 源功能与必须保留的子能力 | 关键特例 / 数据边界 | 建议取舍 | 优先/复杂度 | 工作包 / 验收 |
|---|---|---|---|---|---|
| papertodo / 桌面便签 | self-contained/no-runtime、导入、升级/回滚、show/hide/exit | 固定目录；便签/附件/LMDB/插件与 EXE 同级，卸载只移程序；命名管道；依赖判定 | 需要上游便签才选；不能按普通 ZIP 估工 | P2 / L | T10、T14、D4；A-HOST、A-FORMS |
| bili23 / B站下载 | 版本、整套导入、唤窗、普通退出结果、显式强制结束 | Qt 本地信使；普通退出可能隐藏/询问，不偷偷强杀；PE 版本是 Python 版本，不能拿它认应用版 | 保留需明确退出政策 | P2 / L | T14；A-HOST、A-PROC |
| piclite / 图片与 GIF 压缩 | 版本、提取/导入、启停、原生唤窗 | 旧仓 MSI 管理提取；新上游 ZIP 是否采用按 D22；配置保持、关窗托盘语义 | 有需求保留；可批准改用 portable 资产降低成本 | P2 / L | T10、T14、D22；A-FORMS、A-HOST |
| recordly / 录屏 | stable/beta、安装/覆盖升级、整套导入、启停、helper 回收 | 真正执行 NSIS；固定单目录和 HKCU 安装状态；外部安装卫兵；禁上游自更新 | 后置，选中才做完整 NSIS 契约 | P2 / L | T13、T14；A-FORMS、A-HOST |
| guoheview / RAW 看图 | 官网当前 stable/beta、下载、导入回滚、唤窗/独立新窗 | 私有 JSON、MD5；无完整远端历史；多实例；portable.ini；不按闲置关图 | 需要再选；列表不伪造历史和 SHA256 | P2 / M | T14；A-HOST |
| douzy / 下载器安装包交付 | 列发布、下载校验、下载存档、拉起安装向导 | **没有进程托管**、没有本地导入；清缓存不卸程序；不是服务型 headless 模块 | D4：保留交付小功能或后置 | P2 / S | T14；A-FORMS |
| piik / 屏幕分享服务 | 版本/导入、端口分配、启停、机读状态、外部浏览器、数据目录 | headless；runtime/采集/隧道整套；stdin 退出；开界面不冷启服务；钉版不追更 | 需要分享才保留；不能按“无 UI 成本”忽略服务状态 | P1 / L | T14；A-HOST、A-PROC |
| heukms / 上游工具托管 | 有摘要的 RAR 版、动态 EXE 锚点、导入、提权、启停 | RAR5、按前缀且唯一定位、身份核验；样本 spike 成功不代表产品接线；图标用原专属策略 | D6：不迁/导入/完整托管，由机主定 | P2 / L | T13、T14；A-FORMS、A-HOST |
| snipaste / 截图贴图 | 源仓官网版本、SHA1 清单、导入与独立驻留仍在 | 百工不集成；保留官网解析 fixture 不等于保留模块入口 | **已排除 D12** | 不排期 | A-EXCLUDED |

## 3. 自建业务模块（19 项）

> **批准状态（2026-12-06 08:40 当场对表；下表逐行"优先/复杂度"不变，别把批准读成开工）**
> - **已批准、记账未开工（9 项）**：portkill、portscan、lan、publicip、wifi、fileshare（D53 网络类六项）+ sysinfo、envcheck、wsl（D54 系统类三项）⇒ 排期见 §6 批 E / 批 F。
> - **仍未批准（9 项）**：clipboard、memo、quickmenu、sshkeys、softver、jsonfmt、msgboard、webapp(D1)、wechat(D2)。
> - **已排除（1 项）**：terminal（内嵌终端）。
> 三笔共同固定开销（自建轨道零先例 / UI 新形状 / 按能力开关默认关）**必须先立再动任何一项**，明细见 D53/D54。


每项完整来源为旧仓 `internal/modules/<id>/`。模块表中的服务方法不是迁移目标，用户可观察的工作流才是；不能把不同 RPC 合成一种方法后漏掉输入验证与错误语义。

| 模块 ID / 用户价值 | 子功能拆分（可单独取舍） | 建议首批范围与可后置项 | 必须保留的数据/行为 | 优先/复杂度 | 工作包 / 验收 |
|---|---|---|---|---|---|
| clipboard / 剪贴板历史 | 文本/图片/文件采集、去重、容量/来源策略、搜索、遮罩、热键浮层、队列粘贴、回填 | 建议文本回填先行；非文本采集/回填分别选 D10，隐私 D16 不静默缩减 | 历史类型、blob 引用、敏感标记；监听启停；焦点切换；重启队列策略明确 | P0 / XL | T16；A-CLIP |
| memo / 随手记 | 文本/Markdown、标签、置顶、颜色、检索、速记浮层、热键、遮罩、导出、历史恢复、全删 | 现有即文本源编辑与Markdown子集预览；百工首批范围按D3；没有富文本转换工程 | `.md`文件库与旧JSON兼容；正文CRLF、元数据保留；汇总导出不当备份；坏条目隔离 | P0 / M | T17、D3/D16；A-MEMO |
| quickmenu / 快捷轮盘 | 右键长按、短按回放、移动让位、任务栏旁路、圆形命中、分组子盘、条目账本 | 高频价值高但平台交互复杂；是否保留轮盘或改普通菜单需裁决 | 不吞正常右键/拖拽；条目启动走共享派发器；不复制托盘条目实现 | P0 / L | T22；A-WHEEL |
| envcheck / 环境检测与工具安装 | 本地路径/版本、官方版本、Git脱敏、npm白名单装升卸、OMP首装/自更/修复/卸载/PATH、空间检测 | 检测先行，写操作独立批准；旧detect有git/go/node/npm/pnpm/python/java/dotnet/omp/protoc-gen-go-grpc，Rust/WSL不是该表既有项 | missing/unknown/error分开；安装退码/取消/PATH真实；卸载保留`~/.omp`；磁盘部分结果可见 | P0 / L | T19；A-SYSTEM |
| portkill / 端口占用与释放 | TCP/UDP v4/v6、PID/路径/启动时间、显式结束、提权 helper | 保完整指纹复核；无“顺手杀全部” | 查询到执行之间 PID 复用；UAC 取消；自有/系统/用户进程边界 | P0 / L | T18；A-KILL |
| portscan / 网络测试 | TCP 扫描、常用预设、banner/HTTP 识别、代理连通性与出口核验、取消 | 保现有可证明的轻量指纹；不承诺 Nmap；代理拨号不退化直连 | 并发/时间/输入有界；任务隔离与取消；错误不伪报 closed | P1 / L | T18、D17；A-NET |
| lan / 局域网扫描 | CIDR/范围、网卡选择、可达性、ARP/MAC、备注、取消 | 保 ICMP/ARP；mDNS/主机名若无实现则不写进完成清单 | 多网卡、离线/超时、备注持久化；IP 变更不串历史 | P1 / M | T18、D17；A-NET |
| publicip / IP 诊断 | 多源 v4/v6、公网出口、缓存、ping/tracert | 保出口查询；长时诊断可后置 | 来源分歧/IPv6 不可用/超时明确；不把空值显示“成功” | P1 / M | T18；A-NET |
| wifi / 已保存 WiFi | profile 枚举、SSID、按需显示密钥、复制 | 保只读查询；多语言输出按实际支持标识 | netsh 失败与无条目区别；密钥不进日志/默认预览；权限失败可见 | P1 / M | T18；A-NET |
| sshkeys / SSH 台账 | 本地密钥发现/公钥、生成/改口令、删除/导出、部署、host key、连接测试 | 台账/检测优先；写操作按批准范围逐项实现 | 私钥可在生成/认证流程内部使用，但不可通过日志/MCP/结果泄露；host key 变化不能默许 | P1 / XL | T19；A-SSH |
| sysinfo / 系统档案 | 硬件/系统/磁盘/网卡/显示器、分档报告、缓存；其他维护动作需单列 | 只读报告先行；内存清理等写动作不捆绑 | 单项采集失败不伪造字段；单位/架构正确；导出有明确范围 | P1 / M | T19；A-SYSTEM |
| softver / 软件版本 | 当前微信3.x/4.x注册表与PE双探测、官网版本/直链、目录位置/体积、安装包下载定位 | 保现有微信目标；新增常用十款属于额外需求，逐源批准 | 已下载不等于已安装；部分/取消扫描；无官方摘要不虚称SHA256；不自动运行安装包 | P1 / L | T19；A-SYSTEM |
| wsl / WSL 工作台 | 体检、发行版、默认切换、.wslconfig/wsl.conf、启停、导入导出/克隆、瘦身、端口转发、USB | D8 分只读/配置写/动盘/USB；不自动全迁 | 写前备份、分发名、UAC、VHDX 与版本差异；无真机证据不签动盘能力 | P1 / XL | T20；A-WSL |
| fileshare / 局域网快传 | 进程内 HTTP、目录浏览、下载/Range、上传/投递、口令门禁、文本分享、随手记联动 | 快传核心保留；联动和页面花样可后置；不能把“只留页面”当完成 | 根目录边界、文件名/覆盖、口令、半传输、停止释放端口；不是托管 Spec | P1 / L | T21；A-SHARE |
| jsonfmt / JSON 工具 | 校验、美化/压缩、错误位置、本地转换；外部 CLI AI 处理 | 本地能力先行；AI 按 D20 | 原文不因失败损坏；大数/Unicode 语义；大文本取消/响应性 | P1 / M | T21；A-JSON |
| msgboard / 桌面留言板 | 全屏离岗牌、正文/字号、预设、指定屏或全屏组、热键/托盘/轮盘、挂牌防休眠、屏幕变化重挂 | 保需要的窗口与多屏范围；不是锁屏或访问控制；缩减按批准项 | 显式空热键、EveryScreen/屏幕字段保留；组窗口原子挂撤；停用释放全部窗口与防休眠 | P2 / M | T17；A-BOARD |
| webapp / 网页入口 | URL 条目、独立窗口、默认打开行为、托盘入口 | D1 建议只保 URL 账本/外部浏览器，或不迁；内嵌模式需重开架构决策 | URL/名称迁移；没有 WebView 时不伪造内嵌开关 | P2 / L（内嵌更高） | T21、D1；A-OPTIONAL |
| wechat / 微信机器人 | 网关账号、收发、多媒体附件、监听、凭据与连接状态 | D2 建议后置或不迁；保留则单独估完整链 | 凭据、协议变化、掉线、附件路径/生命周期；不能用空状态页代替机器人 | P2 / XL | T21、D2；A-OPTIONAL |
| terminal / 内嵌终端 | 源仓 ConPTY/会话/终端渲染 | **已排除**；出口为外部 WindTerm/Termora | 不重新引入隐藏 WebView 或半成品终端 | 不排期 | A-EXCLUDED |

## 4. 非业务模块的平台能力（18项，不计入53）

| 平台能力 | 首批必需行为 | 可后置部分 | 所属任务 / 验收 |
|---|---|---|---|
| 产品身份与数据之家 | 单源身份、根目录显式、绑定/失败处理 | 多种新存储模式需另批 | T01；A-ROOT |
| 配置与 schema | 原子覆盖、损坏隔离、默认/迁移、并发约束 | 复杂导入导出 UI | T01、T24；A-STORE |
| 日志与错误 | 强制脱敏、错误码/动作/重试提示、轮转 | 高级日志可视检索 | T01、T06；A-LOG |
| 命令与操作生命周期 | 请求关联、任务终态、取消、队满、页面隔离 | 非必要复杂通用总线 | T02、T06；A-RPC |
| 上游源与信任 | 资产选择、摘要分档、镜像/缓存、版本族 | 未选中上游的格式 | T03；A-ARTIFACT |
| 资产与事务 | 现批 ZIP、staging/commit、失败清理、卸载锁 | MSI/MSIX/NSIS/RAR 随选中模块 | T03、T10/T11/T13；A-FORMS |
| 进程生命周期 | Job、自有/外部、就绪、信使、退出政策 | 未选服务类型 | T04、T05；A-PROC |
| 模块中心 | 身份/分类、启用停用、后台监听归属 | 完整 receipts 体验按 D14 | T07；A-PLATFORM |
| 搜索与导航 | 同一注册元数据、别名、结果激活、焦点 | 历史排序扩展 | T06、T07；A-UI |
| 托盘与启动器 | exe/命令/路由/分组共用派发，关窗隐藏/退出区分 | 高级用户菜单编辑 | T07；A-PLATFORM |
| 系统集成 | 单实例唤窗、提权、自启、热键冲突、目录打开 | 额外 shell 集成 | T04、T07；A-WIN |
| 更新雷达 | 模块能力声明、stable/通道策略、缓存/失败 | 上游不支持者不造查更 | T08；A-UPDATE |
| 主题与基础 UI | 深浅/系统跟随、紧凑布局、列表、确认与错误 | 双语等新产品需求 | T06、T07；A-UI |
| 图标 | 通用回退、允许资产与运行时提取边界 | 精致品牌与更多图标 | T14、T25；A-RELEASE |
| MCP | 业务 API 复用、无头、授权/遮罩、工具真实行为 | 客户端向导和新工具逐批 | T23；A-MCP |
| 迁移与发布 | 旧根只读、冲突报告、可重入、portable、升级/回退 | NSIS 及自动升级按范围 | T24、T25；A-MIGRATE、A-RELEASE |
| 数据快照与恢复 | 源白名单config/state/memo、恢复先于store加载、便签热恢复 | 全量离机备份需另批；clipboard/MCP/外部目录不在旧快照白名单 | T01、T24；A-STORE、A-MIGRATE |
| 通知与操作历史 | UI/原生通知回正确路由、portkill等历史、失败不发成功 | 更多历史检索与通知偏好 | T07、T18；A-PLATFORM、A-KILL |

## 5. 软件形态与依赖对照（排期时先查）

| 形态 | 代表模块 | 前置机制 | 不可误做 |
|---|---|---|---|
| 普通 ZIP | AirSnip、CC Switch、OpenIDEA 等 | 下载/摘要/锚点/事务/Guard | 枚举存在即当接通；缺摘要一概假 SHA256 |
| 独立下载组件 | Everything 的 ES.exe | 组件版本与索引可用性 | 要求用户启 HTTP 搜索服务 |
| 裸 EXE | Rufus、MangoDisk；PaperTodo 有固定数据目录 | PE/文件身份、定名/动态名、复制事务 | 当 ZIP 解包；删目录连数据一起删 |
| MSI 管理提取 | Keyviz、旧 PicLite | `/a` 提取、搜索载荷、运行时检测 | 换成 `/i` 全局安装 |
| MSIX / appinstaller | NanaZip、EarTrumpet、TTB 包线 | 身份/发布者/架构、部署、注册查询、AUMID | unzip 后直接运行；缓存态冒充安装态 |
| NSIS 执行安装 | Recordly | 固定目录、注册状态、外部安装保护、参数契约 | 套多版本树，覆盖用户自装副本 |
| NSIS 仅交付 | Douzy | 可信下载、拉起交互向导 | 管理安装器进程就声称管理了应用 |
| RAR5 | HEU | 读路径安全、完整 CRC、动态唯一锚点 | 单样本 spike 代替产品接线和全部形态验证 |
| 接力自解包 | RustDesk、SubnetDesk | 真实进程树闭包、归属判定 | 以最初父 PID 死活判断应用是否结束 |
| headless 服务 | Piik；frpc 多项目；ddns-go | 就绪判据、端口/日志、数据、优雅停机 | 无窗即空闲；有进程即服务就绪 |

## 6. 机主取舍用批次填写表

| 批次 | 选中模块 ID | 选中的子功能 | 明确不含 | 关键 D 项 | 实施/验收人 | 状态 |
|---|---|---|---|---|---|---|
| 地基收口 | 既有 AirSnip 示范链及公共能力 | 按 PLAN 近期清单 1—4 | 新模块、迁移执行、MCP、打包扩张 | D11/D18/D21 等涉及项逐项锁定 | 待分派 | 待实施/验收 |
| 批 B（zip/便携形态，**2026-12-06 开工，已交 7 家**） | openidea、ccswitch、windterm、termora、flclash、markeron、bcu、rufus、eartrumpet(便携侧)、translucenttb(便携侧)、mangodisk | 各家 spec 声明面 + 方言 + 注册 + 离线判据 | 真机装卸验收（须机主在场）、迁移执行、MCP | D52；rufus/bcu 依赖提权通路（`bg_win32::elevate` 原语已实装、**装配根零消费点** ⇒ 相关能力位必须留 `Unwired`） | **已交并入库**：rufus `81ff923`、bcu `71d41ba`、ccswitch `272cde2`、mangodisk `15c9489`、termora+windterm `c2326fc`（flclash 的 `import_local` 同批翻 Wired）；**未做**：openidea（前置 A5 未接）、markeron（前置 A4 未接，不许开工）、eartrumpet/translucenttb 便携侧（随 MSIX 批次） | 逐家"今天能不能真装上"见 **§6.6**；`lib.rs`/`registry.rs`/`host_view.rs`/`pump.rs` 归主会话串行代改 |
| 批 C/D（信使/服务 + 长尾，**批 C 三家已全部交完**） | quicklook、piik、papertodo、frpc、openidea(A5 依赖)、heukms、guoheview、recordly、piclite、douzy、paseo、dbx、gonavi、ddnsgo、rustdesk、subnetdesk、keyviz、litemonitor、rammap、portscan、portkill、envcheck、lan、jsonfmt、memo、msgboard、modpath、omp、fileshare、publicip、wechat、terminal | headless 服务状态、信使/管道原语消费点、argv 词表 | 未批的迁移执行与 MCP；**papertodo 的 argv 词表已取证办结**（七个词逐条上游一手，冷启动仍零参数） | D52；批 D 里 openidea 的前置是 A5 `Source::Channels`（仍未接）；**markeron 的前置是 A4 `msghost::encode_copydata`（仍未接，不许开工）** | **已交并入库**：quicklook `2649ef2`（19 条）、piik `6247453`（17 条）、papertodo `aeda3a9`（14 条）、translucenttb `0eec70b`（29 条，包渠道第二家）；**未开工**：frpc 多项目（hanxi 侧 1659 行，一夜做不完，硬做只留半截桩）、长尾批 | 逐家实况见 **§6.6/§6.7**；在册 **15 家**（`grep -c '^pub mod ' lib.rs` 去 registry/trait_） |
| 批 G（托管标的再批七项，**piclite 已入库、crossdesk 在飞，余五项未开工**，D56；进度逐条见 §7.3） | recordly、guoheview、bili23、heukms、piclite、markeron、crossdesk(新) | 各家 spec 声明面 + 方言 + 注册 + 离线判据 | markeron 必须先接 A4 `msghost::encode_copydata`（前置算进本家工作包）；heukms 的 RAR5 只有 spike 样本、许可证需单独裁；crossdesk 在 hanxi 无参照 ⇒ 取证先行，主仓许可证 NOASSERTION 未定前不许谈再分发 | **D56**；未裁：crossdesk 伴生 server/web 是否一并托管、guoheview 要不要接管文件关联 | 未派工 | **记账**；顺序 G-1(piclite **在飞** → A4 接线 → markeron) → G-2(recordly,guoheview) → G-3(bili23,heukms) → **G-4 crossdesk：取证已完成**（`spec-draft-crossdesk.md`，许可证阻塞解除见 D59），现在卡在引擎缺 tag 形状闸（挡不住那条挂 528 个资产的滚动 `latest`）⇒ 等 `ListShapeGates` 交付后建批 |
| 批 E（自建·网络类六项，**portkill ②查询档 + ④执行档已入库，余四项未开工；顺序由 D57a 定为 ②③④⑤⑥⑦⑧**） | portkill、portscan、lan、publicip、wifi、fileshare | 端口占用查询与释放、TCP/HTTP/代理探测、局域网可达性与 ARP/MAC、公网出口诊断、已保存 WiFi 只读查询、局域网快传 | 系统信息类不在本行（见批 F）；mDNS/主机名上游没实现就不写进完成清单；不承诺 Nmap；无"顺手杀全部" | **D53**（范围批准）；未裁：顺序、能力开关层形状、portkill 是否照旧仓"刻意不进面板" | 在飞：SysinfoNative(①)、PortkillQuery(②)、PicliteWire(G-1a 托管)、CrossdeskEvidence(G-4 取证)；**⓪ 能力开关层已办结**（`7706475`，形状见 D58） | **⓪ 已落地**：`bg_kernel::capswitch`（默认全关只关执行面 / 授权档与偏好档物理分离 / 杀伤双闸 / 坏档现形 / 无缓存第二真值 / 七键进面板但面板永不写总闸）。**今天只有开机日志一个消费者**，执行闸随 ②④⑤⑥⑦⑧⑨⑩⑪ 各自落地接上；接不上闸就不许翻 Wired。其余档：①②在飞，③–⑧未派工；工期粗估见 D53 |
| 批 F（自建·系统类三项，**sysinfo=① 已入库（屏上仍是缺件回执，等 bg-win32 十项原语）；envcheck=⑨⑩、wsl=⑪ 未开工**） | sysinfo、envcheck、wsl | 硬件/系统/磁盘/网卡/显示器只读报告；开发工具链版本检测；WSL 发行版与集成特性（按子能力切片逐片批准） | envcheck 写半边（npm 白名单装升卸、OMP 首装/自更/PATH）未裁要不要；wsl 不许一次吞 7487 行；外部配置不清空、不可取消段不许伪报取消 | **D54**（范围批准）；未裁：envcheck 写半边、wsl 切片切法 | 未派工 | **记账**：与批 E 共用同一笔轨道/开关层开销；envcheck 写半边按 D57b 只批"装/升"，**"卸"未批即不做也不出入口** |
| MSIX 批次（**2026-12-06 已开工**，D52 批准） | nanazip（D35）、eartrumpet、translucenttb（D36） | 包渠道安装/激活/卸载/缓存分离、三态文案、雷达改从包注册查询；TTB 另含框架包依赖检测与孤儿数据四条判据 | 迁移执行、MCP、商店版管理（只检测不接管）、把上游 bundle 打进发布物 | D5、D35、D36；TTB 还欠「先选便携还是 MSIX」这一道取舍 | MsixWiring（装配根接线，**已交并入库 `c8aeb1c`/`71d41ba`**）+ RealPackageGate（真部署用例，**已交 `00217c9`**）+ UpstreamEvidence（上游取证，**已交 `00bf01e`**） | **装卸半步已落地**：真装链实机跑通（EarTrumpet 装→回查全等→卸，零残留）；渠道判据立住（`SignatureKind` Store/Developer，TASKS-NANAZIP §10.5）并进了数据面（`apppackage::Package.signature_kind` + 三谓词）；装配根四动词分叉（`hosted_action_package`）+ 27 条离线编排闸；删缓存三处齐（类型化命令 / 泵两处 `pump.rs:1137-1141`+`:1441-1443` / balloon 两处 `:1950-1955`+`:2022-2027`）；能力位 `packages.remove_cache` 已翻 Wired ⇒「删除安装包缓存」那颗钮**自动出场**（`row-actions` 按 slot 分流，UI 零名单）；`install_chain_wired` 的"包渠道=没接"硬编码已改口。**仍欠（未证实）**：真机装/卸/删缓存全链（须机主在场）、`DeferRegistrationWhenPackagesAreInUse`、取消通道、AUMID 激活真机验证、降级 UI（`allow_downgrade` 恒 false）、EarTrumpet 的 appinstaller→`.appxbundle` 形制吃不进现缓存名闸（`msix::expected_asset_name` 写死 `.msixbundle`）。**已销**：通用删缓存操作原先住在 nanazip 方言里（`nanazip::cache`/`remove_cached` 纯转发），`6247453` 已改成装配根按 `spec.id` 派生缓存根并删掉三个零调用转发；`d1010ac` 又把 `terminate_action` 的排除项从写死 `"nanazip"` 改成按 `InstalledProof::PackageRegistration` 派生 —— 第二家包渠道进册不再撞这两处 |

后续模型应先读对应模块行、任务卡和验收组，再核对旧源码。spec-draft 中“照抄即可”、全部同构、业务名称及协议摘要都可能过时；必须以准确来源与批准语义实现。

### 6.1 2026-12-06 夜里落地的三条引擎事实（销账附证据，`71d41ba`/`c8aeb1c`/`00217c9`）

| 事实 | 为什么值得单独记 | 判据在哪 |
|---|---|---|
| 裸 EXE 落位**按 `spec.process.exe` 定名**，不再要求资产名 == anchor 全等 | 逐版改名的交付（`rufus-4.16p.exe`）在旧规则下**永远过不了 `has_anchor`** ⇒ 装上了也当"未装"，三处真相分家。hanxi 同口径（`manager.go:21/:231/:275`，实测它**不用 glob 回退**，任务书那句是错的） | `bg-app/tests/bare_exe_naming.rs` 12 条（含"在册真 spec 装真资产名"与两版并列可切指针）；扩展名不同族仍拒（`.zip` 洗不成 `.exe`） |
| `imported-<sha256 前 12 hex>` / `imported-<8位-6位>` 是**合法已装档** | 只认 `Version::parse` 会造出"盘上有、账本有、版本表里没有"，`set_active` 还回"未装版本" —— 静默谎报 | `bg-artifact/src/tree.rs::is_imported_token` + `installed_dirs_admits_imported_token`（8 个坏形状全拒；真版本仍排在令牌前） |
| `SignatureKind` 能分商店版与直装版（`Store` / `Developer`） | §9.3/§10 四条旁证都否证过，这条是**真机撞出来的**；装卸链的安全闸从此可实机验证，不再靠常量名单 | `apppackage::{SIGNATURE_STORE, SIGNATURE_SIDELOAD, is_store_signature, …}` + `msix_orchestration.rs` 的 `store_signed_package_is_never_uninstalled/overwritten`、`only_developer_signature_is_allowed_to_uninstall`；台账 TASKS-NANAZIP §10.5 |

**同夜纠出的一类测试病（不是代码 bug，是"绿得没有意义"）**：`pkgchan_readonly` 把已接线的"安装/卸载"仍圈在未接线名单里，靠 `refuse` 措辞里那句"已接的是 安装 / 卸载…"**恒真通过**；`bcu_spec` 有一条拿常量做断言。两处都改成断言真事实，并给 `refuse` 加 `debug_assert` + `#[should_panic]`：已接线的动词走到"还没做"那句拒语上就当场炸（档案 #39/#41 同族）。


### 6.2 批次排序的当场实测（2026-12-06，主会话；**引这段前先重跑**，见踩坑档案 #41）

| 项 | 实测读数 | 对排期的影响 |
|---|---|---|
| frpc 多项目 | hanxi 侧 `internal/modules/frpc/` 仅 `store.go`+`service.go`+`instance/*.go` 就 **1659 行**（不含 `version/`）；百工侧方言 `bg-modules/src/frpc/mod.rs:33` 的 `projects.list` 是**桩**（返回 `{projects: [], wired: false}`），且**全仓无消费点**（`grep projects.list crates/bg-app ui` 零命中） | 批 D 的 XL 件，**今晚不开**：一个夜里做不完 store+instance+配置生成三件，硬做只会留半截桩。桩本身没上屏 ⇒ 不构成谎报，但台账不许写"已接" |
| 提权通路 | `bg_win32::elevate` 的 `run_elevated`/`is_elevated` 产品侧**零消费点**（2026-12-06 复核） | rufus/bcu 这类"管理员才动得了"的模块，能力位必须留 `Unwired` 直到装配根接上；先接通路再接模块，否则屏上会出现按下去没反应的钮 |
| 页签件（N5） | `tab-strip.slint` 已交付并带 `TabStripProbe` 验收件，**产品路径无人实例化**（组件文件自述：`:279`） | frpc 多项目是它的第一个消费方 ⇒ 页签件在 frpc 之前仍是"已实施、无消费点"，不许按完成算 |

### 6.3 台账纪律（2026-12-06 05:10 主会话实测；**引用前先重跑**，档案 #41）

| 判据 | 实测命令 | 现值 | 影响 |
|---|---|---|---|
| 在册模块数 | `grep -c '^pub mod [a-z]' crates/bg-modules/src/lib.rs` 去掉 registry/trait_ | **7**（airsnip/bcu/flclash/frpc/nanazip/openidea/rufus） | 六处计数闸同源：`registry.rs` 两处、`dispatch_offline`、`ui_navigation` 的 `declaring+silent`、`terminate_action::ALL_COMPILED`(+1 包渠道)、`host_view` 假目录。加一家要**一次改全**，漏一处就红一条 |
| 能力位翻向 | `grep -rn 'id: "import_local"' crates/bg-modules/src/*/spec.rs` | 四家声明（airsnip/flclash/rufus/bcu），**全部 Wired + scope=Module** | **教训：翻向要按"全表扫这个动词"做，不许按模块名单点名。** 上一提交翻了 3 家、漏了随后落地的 bcu ⇒ "指得到实现却不标 Wired"是反向谎报；`scope` 留 `Version` 更糟 —— `requires_version` 先把没宾语的请求拒掉，钮下发了也点不通 |
| 提权通路 | `grep -rn 'run_elevated\|is_elevated' crates/bg-app crates/bg-process` | **零消费点**（只有 bg-win32 的定义） | 依赖提权的动作（如 bcu 的 `open_window`）能力位留 `Unwired`；**与提权无关的动作不许被这条误伤** —— 判据是"这条动作的实现面在不在"，指不到实现位置才 `Unwired` |
| `requires_elevation` 全表 | `grep -n 'requires_elevation' crates/bg-modules/src/*/spec.rs` | **七家全 false**（airsnip/bcu/flclash/frpc/nanazip/openidea/rufus 逐行实测） | 这一位说的是"**装这一步**要不要管理员"，与"应用本身要不要管理员"（`Quirks::ELEVATE`）是两条轴（`spec::PortableZip::requires_elevation` 头注原话）。混了就会造出"装配根整条拒装"那种事故；rufus/bcu 两家同批接入，口径一致，无需裁决 |
| `detached_ok` 全表 | `grep -n 'detached_ok' crates/bg-modules/src/*/spec.rs` | true = airsnip/bcu/flclash/openidea/rufus；**false 只有两家且各有硬因**：frpc 全模块 Detached/FollowOnExit 零命中（`frpc/spec.rs:60`）、nanazip 从不 spawn 受管进程（`nanazip/spec.rs:204`） | "默认就脱管"是机主可见的产品事实（上游开关默认 false ⇒ 冷启动即解除 JobObject 联动）；本可以脱管的模块填 false 等于把可见事实抹掉。这条是 BcuWire 全表实测后纠出来的，主会话第一版把它错记成 `requires_elevation`（**同一份 grep 结果读错列**，正是 #41 说的"读数要写清算的是哪一列"） |
| 子任务临时物 | `git status --short` 里的 `?? .omgtmp/`、`?? .tmp-probe/` | 在飞件的取证中间物 | **不许提交、不许代删**（可能正在用）；交付时由子任务自己清，取证物一律落 OS 临时目录而非仓库 |

**#41 的一个细化（04:57–05:10 两次同族误判）**：现状类断言有两个失效方向 ——
① 引**四天前**的读数（派工单那次）；② 引**别人正在改的中途快照**当终态（BcuWire 报"rufus 填 true"那次：
它 04:2x 读的是 RufusWire 未提交的 diff，随后 RufusWire 自己把它改成了 false）。
两个方向的修法一样：**出手前当场重测，并写清测的是工作区还是 HEAD**（`git show HEAD:<文件>` 与 `<文件>` 是两个事实）。

### 6.4 共用工作区的两条硬规矩（2026-12-06 05:30 主会话，两条都是当场踩出来的）

1. **在飞的测试文件必须随时可编译** —— `tests/` 是自动发现的：文件在场就进构建图。
   今晚 `crates/bg-modules/tests/windterm_spec.rs` 半成品编译不过（E0106/E0716 四条），后果不是"它自己红"，
   而是 `cargo test -p bg-modules`（不带 `--test`）**整 crate 编不过**，连带挡住主会话集成验证、
   `cargo xtask check`，以及**另外三个在飞子任务**（它们会看到别人的错误、误判成自己的回归）。
   做法二选一：边写边保证每轮至少编得过（判据可以红）；或半成品先放 OS 临时目录，最后一轮再落进 `tests/`。
   `#[path]` 把 spec/facts 编进测试 crate 时最容易撞 E0106/E0716，对照 `bcu_spec.rs`/`ccswitch_spec.rs` 顶部写法。
2. **内容定位的改动一律走 `edit`，`sed` 只用于不含 `&` 的模式替换** —— 主会话用 `sed` 改 `host_view.rs` 的
   `full()` 那一行时，替换串里的 `&FRPC` 被 sed 解释成"整个匹配"，一行炸成 717 字符的重复垃圾。
   已按行号重写修回并全文件扫过（`awk length>300`）无残留。**同族**：今晚还有一次 `write` 覆盖
   `MODULES.md`（靠 `git checkout` 救回）—— 结论同一条：**静态文件改动要用能预览 diff 的工具，不要用 shell 拼接**。

### 6.5 在册 11 家与"名单不许手写"（2026-12-06 06:05 主会话实测，`grep -c '^pub mod ' lib.rs` 去 registry/trait_）

批 B 收口：airsnip / bcu / ccswitch / flclash / frpc / mangodisk / nanazip / openidea / rufus / termora / windterm。
**加一家的固定动作清单**（今晚每家都走一遍，漏一项就红一条）：

| # | 落点 | 现在还要手改吗 |
|---|---|---|
| 1 | `bg-modules/src/lib.rs` 的 `pub mod <id>;` | 是（唯一单源） |
| 2 | `registry.rs` 两处数量 + id 名单 + description 抽样（逐字核对 hanxi `catalog.go` 那一行） | 是 |
| 3 | `host_view.rs` 假目录条目 + `full()` + 分组断言 | 是 |
| 4 | `dispatch_offline.rs` 计数、`ui_navigation.rs` 的 `declaring+silent` | 是 |
| 5 | `terminate_action.rs` 的 `ALL_COMPILED` | **不再手写** —— 06:05 起从 `Registry::from_inventory()` 派生（只排除包渠道 nanazip）。今晚 ccswitch/mangodisk 各漏一次，都是事后靠断言报红、而红的是别人的提交，所以把这张表删了 |

**两处"同名不同表"的坑（今晚各踩一次）**：
① terminate 话术的词表有**两份**，`bg-modules/tests/terminate_action.rs` 与 `bg-app/tests/ui_navigation.rs` 各一份，
后者更严 —— termora 自查只过了前者，集成时缺"永久拒杀名单 / 不给强行继续"两条披露被当场打回。
**子任务自查必须两份都跑**（下一批任务书已加这条）。
② description 裁剪口径会把长句裁到只剩几个字（mangodisk 裁完是 "MangoDisk 原版 GUI"），
与 name_cn 高度相似 ⇒ 原有"说明不许复读名称"那条 `!= name_cn` 挡不住冒充，已补一条**形态闸**（必须含空格）。

### 6.6 批 B 收口 + 批 C 前两家（2026-12-06 07:10 主会话实测；**在册 13 家，`grep -c '^pub mod ' lib.rs` 去 registry/trait_**）

| 家 | 形态首家 | 入库 | 判据 | 今天能不能真装上 |
|---|---|---|---|---|
| rufus | 裸 EXE 逐版改名 | `81ff923` | 17 | **能**（定名落位通路当晚补通，`bare_exe_naming.rs` 12 条） |
| bcu | 双层锚点 | `71d41ba` | 22 | 能（zip 线断在 v6.2，v6.3 起上游改发 `.7z` 而引擎不解 7z ⇒ 合格 release 恰 4 条） |
| ccswitch | 便携 zip + 阈值空闲档 | `272cde2` | 19 | 能（真前置是 WebView2，便携包里没有 ⇒ 只在方言如实报缺口） |
| mangodisk | 裸 EXE + 三枚三哈希 | `15c9489` | 17 | 能（挑错资产 = 装错东西，精确名闸是唯一防线） |
| termora | 包装层固定名 | `c2326fc` | 22 | 能（`tree_prefix` 不许带下划线，否则远程链从第一天起全拒装） |
| windterm | 便携 zip + 凭据红线 | `c2326fc` | 29 | **部分**：tag↔资产版本错位的 2.3.0/2.4.0/2.6.0 装不了（`AssetRule::pick` 单遍闸），2.5.0/2.7.0 能 |
| quicklook | 命名管道 | `2649ef2` | 19 | 能装；**预览不该有钮**（机主按空格触发），管道原语实装但装配根零消费点 |
| piik | headless 服务 | `6247453` | 17 | **不能远程装**（资产名恒裸名不带版本 ⇒ 选择核必回"无匹配资产"）；本地导入是唯一通路；v1.1.0~1.5.0 八版包带 `./` 条目会被 ZipSlip 拒 |

**批 C 三家（quicklook/piik/papertodo）里前两家已交，papertodo 在飞**；
`markeron` 的前置**已在 2026-12-07 纠正**（不是 `send_copydata`，缺的是「不受治理的一次性拉起」那一枚引擎件，见 §6.7 第 4 条与 D69 前后记录），本家方言层 + 38 条判据**已入库**，那颗 `toggle_annotate` 钮今天 `Unwired`；`frpc 多项目`仍**不开**（hanxi 侧 1659 行）。

**新立的前置批（translucenttb 装卸半步的开工条件，TtbWire 07:00 实测预警，四处 nanazip 硬编）**：

| # | 落点 | 现状行为 | TTB 实际形制 | 后果 |
|---|---|---|---|---|
| 1 | `bg-artifact/src/msix.rs::expected_asset_name` | 写死 `NanaZip_<v>.msixbundle` | 恒为 `bundle.msixbundle` | 缓存层精确名闸直接拒收 |
| 2 | `bg-artifact/src/packagecache.rs::check_version_shape` | 写死四段数字 | tag 两段 | 缓存目录段不合形 ⇒ 删缓存/安装都过不去 |
| 3 | `bg-win32/apppackage` 装后回查 | 版本区分大小写全等 | 两段 tag | 回查判"不等"⇒ 按失败收敛（明明装上了） |
| 4 | `bg-artifact/src/spec.rs::AssetRule::pick` | 要求版本出现在资产名里 | 资产名不带版本 | 远端列表"无匹配资产" |

⇒ 四处都在引擎批，**今晚不修**（一小时做不完四件带闸的引擎改动，硬做只留半截）；
TTB 本轮只交声明面 + 离线判据，两个动作一律 `Unwired` 并点名挡在哪一行。

### 6.7 今晚留下的引擎待办（逐条带"有实现吗 / 有消费点吗"，不许被"已实施"三字糊过去）

| # | 事项 | 实现面 | 消费点 | 谁受害 |
|---|---|---|---|---|
| 1 | ~~包渠道通用面四处按第一家形制硬编~~ **已办结（`8145eb6`，2026-12-06 08:15）**：精确名按 spec 派生、版本段数派生、回查归一"只补不做前缀"、pick 加"名不含版本"声明位（默认=现状 ⇒ 第一家零差异）、方言闸按 spec/proof 分派并钉"nanazip 候选集逐字不变" | 四家全通 | translucenttb 两颗钮已翻 Wired（**真机段仍未证实**，本机商店版红线） | 后续 eartrumpet 直接吃到 |
| 2 | `bg_win32::elevate`（`run_elevated`/`is_elevated`） | 已实装 | **装配根零消费点** | rufus/bcu 的提权档只能给指引 |
| 3 | `Messenger::SecondInstance` | 已实装 | **bg-process/bg-app 零消费点** | termora/ccswitch/mangodisk/quicklook 的唤窗钮只能 `Unwired` |
| 4 | `msghost::encode_copydata` | 已实装 | **未接线**（消费点只有它自己的测试；`window::send_copydata` 仍是 `Err(NotWired)`、零调用者） | **不再挡 markeron**（2026-12-07 一手取证：hanxi 的"信使"只是再拉起同路径 exe，WM_COPYDATA 由上游自身在收）；本家真正缺的是 R7 那枚 `spawn_untracked`，见 §7.4 |
| 5 | `bg_win32::pipes`（命名管道 send/quit/reload） | 已实装且自环验通过（A-NIGHT/14） | **装配根零消费点**；`QuitSignal` 谱里连管道档都没有 | quicklook 的 `reload` 钮、优雅退出 |
| 6 | `Guard::with_detached` | 已实装 | **零调用**，且退出无条件 `graceful_stop_all` | "默认独立常驻"这条红线只有声明位没有实现面（quicklook/piik 受害最重） |
| 7 | ~~`expand_config_dir` 只认 `%APPDATA%`/`%DATA_ROOT%`~~ **已办结（2026-12-07 08:20 主会话）**：实装 = 四枚记号 `%APPDATA%`/`%DATA_ROOT%`/`%USERPROFILE%`/`%LOCALAPPDATA%`（`host_view.rs:527-539` 的注释把"缺记号 ⇒ `config_dir` 整键 null ⇒ 那颗钮整件缺席 ⇒ 三不像"这条因果写死在那儿）；**判据本轮补上**（此前只有实现没有判据，也算半条欠账）：`host_view::config_dir_expansion_tests` 2 条 —— 四枚记号逐个真展（含 ccswitch/termora 那种"主目录下点目录"的尾巴形制）+ 未知记号/缺尾百分号/空串/纯空白四种一律 null；实测 `cargo test -q -p bg-app --lib` **121 绿** | 已实装 | 有 | 原受害面（ccswitch/termora/mangodisk 的"打开数据目录"缺席）已消 |
| 8 | ~~列表层"无官方摘要即出局"档~~ **已办结（`48aa076`，2026-12-07 02:05）**：实装 = `Spec::require_official_digest`（默认 `false` = 现状逐字）；消费点 = `fetch::gate_releases_detailed`/`list_verdict` → `bootstrap`/`radar`/`selfupdate` 三条路**零改动自动吃到**（`gate_releases` 签名未变）；实测 = windterm 32→32、piik 53→51、nanazip 57→57 逐字一致，`bg-artifact/tests/list_gates.rs` 全绿。**在册 18 家今天没有一家开 `true`**（`spec_gates_default.rs` 全表扫 + `TIGHTENED` 名单为空 ⇒ 开了必须登记理由） | 已实装 | 有（三道消费点共用一份判据） | 原受害面已消；**注意**：这一位现在是"装了没人用"，第一家要它的是 windterm/piik，等真机验收后再收紧 |
| 9 | ~~tag 形状闸~~ **已办结（`48aa076`）**：实装 = `Spec::tag_glob: Option<String>`，语法**逐字复用 `Channel::tag_glob` 那枚 `glob_match`**（没有第二套匹配语义）；固定序 预发布 → 形状；出局必须带拒因 `TagShape`，不是静默少一条；消费点同上。**第一个消费者 = piclite（`None`，实测三闸淘汰 0 条 ⇒ 零差异账）**；crossdesk 才是预定要开 `Some` 的那一家（上游有一条挂 528 枚资产的滚动 `latest`，D59） | 已实装 | 有 | 原受害面已消；**在册无一家开 `Some`**（同上全表扫） |
| 10 | `AssetRule::pick` 单遍"版本必须在名里" —— **半办结（2026-12-07 03:00 主会话）**：**piik 半边已修**，**windterm 半边明确不修**（见下）。实装 = 新增独立形制 `AssetRule::PortableZipBareName { pattern }`（`bg-artifact/src/spec.rs`），`pick` 走两遍：**第一遍一位不松**（glob ∧ 名字含版本段），落空才走第二遍纯 glob；**第二遍只在无通配符的精确名上走**（`!pat.contains('*') && !pat.contains('?')` 当场判）。为什么单开形制而不是给 `PortableZip` 加 `version_gate` 开关：加字段要动全部在册 spec 字面量（今晚真踩过一次，整树红约 20 分钟、四家停摆），而"版本必须在名里"对绝大多数上游正是**防错版硬门**；默认档零差。为什么不放宽 windterm：它 pattern 带 `*`，兜底会把 `WindTerm_2.6.0_Prerelease_11_…` 选成稳定版——hanxi 靠 regex 的 `[\d.]+` 段天然挡掉（`remote.go:128-129`），引擎只有 glob 挡不住；**正解 = 引擎侧新增一枚资产名收紧位（等价 regex/版本相等闸），这条账仍挂着**，也不许拿 `min_version` 冒充该闸（那是功能断层语义） | 已实装 | 有，两处判据：① 引擎侧 `spec.rs::tests::bare_name_variant_falls_back_only_after_a_strict_first_pass` 4 段（第一遍优先 / 带 `*` 不许兜底 / 精确裸名兜中 / **默认档零差不许放宽**）—— 这条是**当场抓住实现错误**的产物：第一版把 `bare_name` 短路进第一遍，于是 `app-9.9.9.zip` 被选成 `2.9.0` 的资产，判据直接把它按住；② 方言侧 `piik_spec.rs::bare_asset_name_defeats_pick_but_not_the_glob` 口径已翻（原来钉"恒 `None`＝拦路石"，现钉"第二遍兜中"并保留"命中名确实不含版本段"的证据）。原 `fetch.rs:1652 pick_requires_version_in_name` 钉的是默认档，未动、仍绿 | windterm 三个版本（2.3.0/2.4.0/2.6.0）**今天仍装不了**（受害面不变，理由与正解已钉在 `windterm/spec.rs:75-87` 与判据里）；piik 远程下载链**不再全哑**（51/53 条 release 的裸名资产现在挑得中）。实测：`cargo test -q -p bg-artifact` **138 绿**、`-p bg-modules --lib` 15 绿、`--test piik_spec` **17 绿**、`--test windterm_spec` **29 绿** |

| 11 | ~~`bootstrap::run_capped` 的超时那一支谎报成功~~ **已办结（2026-12-07 06:0x 主会话）**：实装 = 返回型从 `(bool, String)` 改成 `(bool, String, bool)`（超时位带出），超时那一支先 `kill` 再 join 两个读线程拿到**已收到的部分**、回 `Ok((false, partial, true))`；预算从写死的常量改成入参（`ENV_PROBE_IDLE_MS` 由两个调用点传入），为的是判据能用 200 毫秒预算打一个 5 秒 ping，而不是让测试等满 15 秒。消费点：`EnvDetectProbe::run_version` 超时改回 `Err("{exe} 探测超时（15000 毫秒没回）")`（屏上从"版本空白"变成"探测超时"）、`git_config` 新增 `Ok((_, text, true)) => G::Failed{ timed_out: true }` 一档（方言层 `collect.rs:390` 早就预留了 `timed_out` 位，是装配根一直在喂 false）。判据 `bootstrap::tests::run_capped_reports_the_timeout_bit_instead_of_fake_success`（三条：成功位必须假、超时位必须真、预算必须生效——不许等满子进程自己的 5 秒）；实测 `cargo test -q -p bg-app --lib` **123 绿**、`-p bg-modules --lib` 30 绿、`--test envcheck_spec` 45 绿、`clippy -p bg-app --lib --tests` 0 条、`gate` ALL OK | 已实装 | 有（两处调用点 + 一条判据） | 原受害面已消；**同族第 12 条（`which_on_path` 扩展名顺序）仍未办** |
| 12 | ~~`bootstrap::which_on_path` 先试无扩展名~~ **已办结（2026-12-07 04:3x 主会话）**：实装 = 顺序改成**可执行优先** `.exe → .cmd → .bat → ""`（裸名留最后兜底，POSIX 风格 PATH 里真有可直接执行的裸名仍找得到，不许堵死）；同时把"顺序"与"要不要经 `cmd /C`"两件事收进**一枚** `which_shape_in(path, name) -> Option<(PathBuf, bool)>`，`which_on_path_in`（纯函数，判据吃它，不改进程 PATH）与 `npm_executable()`（npm 执行件用，带 wrap 位）都是它的薄封装 —— 原来 npm 那一侧自己排了一遍 `.cmd → .exe → .bat → ""`，那是**同一规则的第二遍**，改一处漏一处就是本条要修的族 | 已实装 | 有：`EnvDetectProbe::which`、`git_config`、`EnvNpmRunner::npm_available/run` 三处消费；判据 `bootstrap::tests::which_prefers_the_executable_shape_over_a_bare_script`（fixture 同时放 `npm` 裸名脚本与 `npm.cmd`，必须回 `.cmd`；再钉"只剩裸名时仍找得到"与"带路径分隔符一律不认"两件事） | 原受害面（npm 一侧）已由 `npm_executable()` 绕开过，现在**所有**走 PATH 探测的工具一起受益；实测 `cargo test -q -p bg-app --lib` **124 绿**、`--test native_wiring` 6 绿（含真机 `npm --version` 那一档）、`-p bg-modules --lib` 30 绿、`--test envcheck_spec` 45 绿、`clippy -p bg-app --lib --tests` 0 条 |

**规矩**：以上任何一条写进台账或提交信息时，必须同时回答"实装了吗、谁在调用"。今晚已经三次
靠这条抓出自己人的假话（`remove_cached` 注释说装配根已截获而实测零调用、`install_chain_wired`
接完还返回 false、`ALL_COMPILED` 派生了但排除项仍手写）。

## 7. 2026-12-06 夜间批次收口（D52 队列，08:00 停工线）

**在册 15 家**（`grep -c '^pub mod ' crates/bg-modules/src/lib.rs` 去 registry/trait_，06:35 实测）：
airsnip / bcu / ccswitch / flclash / frpc / mangodisk / nanazip / openidea / papertodo / piik /
quicklook / rufus / termora / translucenttb / windterm。

**今晚新增 8 家**：bcu、ccswitch、mangodisk、papertodo、piik、quicklook、termora、translucenttb、windterm、rufus
（逐家 sha 见 §6.6/批 C 行；判据总数：rufus 17 + bcu 22 + ccswitch 19 + mangodisk 17 + termora 22 +
windterm 29 + quicklook 19 + piik 17 + papertodo 14 + translucenttb 29 = **193 条新离线判据**）。

**引擎侧落地**：MSIX 包渠道装卸链装配根（27 条编排闸 + 真机装/卸跑通 EarTrumpet 零残留）、
`SignatureKind` 渠道判据进数据面、导入本机副本链（`importctl`，13 条集成测试 + 12 条单测）、
裸 EXE 逐版改名按定名落位（12 条）、`imported-<12hex>` 认作合法已装档、
缓存根与方言闸排除项都改成按 spec/proof 派生（不再按 id 名单点名）、
`%USERPROFILE%`/`%LOCALAPPDATA%` 两枚记号 + ccswitch 数据目录钮进场。

**收工量具（新鲜 release 产物，非旧 exe —— 见踩坑档案 #42）**：
- 体积：`gate(size): OK (宿主 exe 12.48 MiB ≤ 预算 15 MiB，余量 2.52 MiB)`；
  profile 五条（strip/opt-level=s/lto=fat/codegen-units=1/panic=abort）齐。
- 内存：`cargo xtask perf` 工作集 max **28.9 MiB**（首 23.1 / 末 28.9，漂移 +5.8 MiB 只报告不判红）、
  专用 13.9 MiB、线程 29，预算 120 MiB 内 OK。机主自己开着百工时该命令会 SKIP，本轮是临时数据根跑的。
- 全量：`cargo xtask check` **exit=0**（76 组 test result 全 ok，fmt/clippy 零告警）。

**没做完的（如实，不宣称完成）**：
1. **批 D 未开工**：frpc 多项目（hanxi 侧 1659 行，一夜做不完，硬做只留半截桩；百工侧 `frpc/mod.rs:33`
   的 `projects.list` 仍是返回空表的桩，**全仓零消费点** ⇒ 屏上不会出现假数据,但也不算做完）、
   A5 `Source::Channels`（`fetch.rs:189` 至今显式拒"暂无模块使用"）。
   **纠正一处旧框架（档案 #41 同族:把四天前写的"前置"当现状）**：`openidea` 早在册且**不欠 A5** ——
   它的 stable/nightly 用 `Source::Github` + prerelease 标签 + 雷达 StableOnly 就表达完了
   （`openidea/spec.rs:1-6`，照 hanxi `remote.go:233-238` 口径），动作表里**零条 Unwired**。
   所以待办清单里"openidea IDE（排在 A5 之后）"这条是错的，已删。
2. **markeron 已开工并入库**（2026-12-07 批 G-1c）：前置纠正见 §6.7 第 4 条与 `66f90c1`；今天 `toggle_annotate` 因缺 `spawn_untracked` 保持 `Unwired`（缺件档 + 三处禁完成断言，判据 11/30/36）。
3. **translucenttb 的装卸链今天全哑**：四处引擎硬编 + 方言闸按 id 点名（清单见 §6.7 与 `translucenttb/spec.rs` 头注）；
   在飞子任务 `TtbPrereqBatch` 正在打通这四处，**收口时未交付 ⇒ 未入库**，工作区里它改的文件不要当成果算。
4. **真机验收段全部未做**（须机主在场）：八家新模块的下载→落位→启动→唤窗→卸载；
   TTB 本机是商店版，红线禁止拿它当装卸靶。
5. §6.7 十条引擎待办里，今晚只办了第 7 条（记号）与第 1 条的一半（派生排除项）；其余八条原样挂着。

### 7.1 收口后追加（08:15）：§6.7 第 1 条办结，包渠道第二家不再全哑

`8145eb6`（TtbPrereqBatch，主会话独立复核 `cargo xtask check` exit=0 / 76 组全 ok）：
四处"按第一家形制硬编"打通 + 方言闸按 spec/proof 分派。三条口径值得留档：
- **默认值 = 现状**：新增的声明位（段数、"名不含版本"形态）不填就是今天的行为 ⇒ 第一家零差异，
  不是"改完再回归"，是**改动本身不可能影响没填的模块**。
- **归一 ≠ 放宽**：回查版本比较只补零（`2026.4` ↔ `2026.4.0.0`），`2026.5` 仍判不等；
  前缀匹配那种"看着像就算等"是把防线改成装饰，判据两头都钉。
- **分派必须逐字对照**：`dialect_dispatch_keeps_nanazip_candidates_byte_identical` 钉的是
  "按 id 点名改成按形态分派之后，第一家的候选集一条没少" —— 这类改动最坏的失败模式是静默少几条。

**今晚到此收口**：在册 15 家、新增 10 家（含 193 条离线判据）、MSIX 装卸链 + 导入链 + 裸 EXE 定名 +
两枚记号落地；未做批 D 三家与长尾批，真机验收段除 EarTrumpet 一条外全部未跑（须机主在场）。

### 7.2 包渠道"办结"的准确边界（08:20，别把 §6.7 第 1 条读成整条链齐了）

四处硬编 + 方言闸分派已入库（`8145eb6`），但 TTB 装卸链**仍欠三件**，逐条带"有没有消费点"：

| 欠项 | 实现面 | 消费点 | 现状口径 |
|---|---|---|---|
| `msix.clean_orphan`（孤儿数据改名隔离） | 方言判据有（`facts` 四档 + 三道闸） | **装配根零执行面**（全用户探测/目录指纹/rename 隔离都没接） | 那颗钮继续 `Unwired`；判据表已把"不许弹指向不存在之物的钮"钉住 |
| 框架包依赖检测 | `facts::check_framework_deps`（Name 全等 + 数字位比较 + Unknown 档） | **`preflight_install` 里没有调用点** | 只查不装的"查"有形状、还没跑；装到缺依赖的机器上今天只会撞上游 CF3 错 |
| 三态类型/`hard_sha256`/`activation` | 全通 | 有，但**仍住在 `bg_modules::nanazip::status`**（`pkgchan.rs:36` import） | 通用面引某一家类型 = 档案 #2 的另一种形态；提升成 `bg_artifact::pkgstatus` 是独立一批，不顺手做 |

**另记一条既有偶发**（非今晚引入、也非今晚修）：`bg-win32 --lib` 的 `iconfile::imp::calibration::*` 在全量并发跑时出现过
`FindResourceExW code 1813`，单跑与随后连续多次全量均绿 —— 判为真机资源探测的争用抖动，不当回归，但**别把它当不存在**：
下次全量若红，先单跑复现再决定，不许直接放宽那道闸。


### 7.3 夜间批次 2026-12-07 12:55 收口（在册 **23 家**，逐项带实测）

| 事项 | 状态 | 实测证据（当场跑的，不是引用） |
|---|---|---|
| 引擎两道列表闸（§6.7 第 8/9 条） | **已入库** `48aa076` | `cargo xtask check` exit=0；`list_gates.rs` 绿；windterm 32→32 / piik 53→51 / nanazip 57→57 逐字一致 |
| 依赖边裁决 `bg-modules ↛ bg-win32` | **已入库** `48aa076` | `cargo run -q -p xtask -- gate` → `gate(layers): OK (边表内)`；三处口径矛盾（边表允许 / Cargo.toml 从不声明 / `bootstrap.rs` 注释禁止）统一为"禁止且机器可验" |
| 自建轨道首家 sysinfo | **已入库** `2b8cff0` | `sysinfo_spec` 23 条绿；本机只读实测原文在提交信息里（BaseBoard 子键本机不存在、`DriverDate` 是 REG_SZ、CentralProcessor 子键数 ≠ 插槽数） |
| 自建轨道第二家 portkill 查询档 | **已入库** `2b8cff0` | `nettab` 20 条绿 + `portkill_spec` 绿；真机自靶实测（在听 → occupied + 本进程 pid；空闲 → vacant 四路全成功） |
| portkill 第④档（执行档：双闸 + 一次性令牌 + 三指纹） | **已入库**（本轮） | `cargo test -q -p bg-modules --test portkill_spec` **24 条全绿**（含 `real_clock_token_expires` 真等 1.15s 的真实时间轴）；`clippy -p bg-win32 --all-targets` 0 条 |
| 自建轨道装配根接线 | **四枚接缝全接**：查询 `set_probe` / 杀伤 `set_killer` / 闸目录 `set_gate_state_root` / 系统档案 `set_source`；`wire_native(state_root)` 回生效数进启动日志 `native_wired` | `native_wiring.rs` **3 条绿**（自绑端口 → `occupied` + 本进程 pid 命中；detached 引擎仍回缺件回执；`wire_native` 三枚接缝恰好各生效一次 `a=3,b=0`）；`bootstrap::project_view` 离线 3 条绿 |
| 自建轨道结果表页（NativeReport + NativeState + 泵投影） | **已入库**（本轮） | `cargo test -q -p ui-lib` 全绿；`cargo test -q -p bg-app --lib` **118 绿**（含 6 条投影判据）；`ui_navigation` OK |
| 设置页「能力授权」区（⓪-b） | **已入库**（本轮） | `settings_caps` **5 条绿**（十一行键序、只读档无钮、总闸缺文件=tone1 与不可采信=tone2 分档、坏档仍给钮给出路、无键切换拒手不建文件）；`cargo test -q -p bg-kernel` 全绿；`clippy -p bg-app -p bg-kernel` 0 条 |
| wifi（③，自建轨道第四家） | **已入库** | `bg-win32 --test wifi` **21 绿**、`bg-modules --test wifi_spec` **11 绿**、`bg-app --lib` **121 绿**、`native_wiring` **5 绿**（新增一条真机只读：四态之一 + 非 present 档必不带明文）；`gate` ALL OK；`clippy -p bg-app -p bg-win32` 本批 0 条。集成时修掉一处 API 形状错：`ProfileView.key_says` 原声明 `&'static str`，但 `KeyState::says` 有两档要拼原始错误文本 ⇒ 改成 `String`（让所有权跟着话术单源走，而不是在适配层重写一遍话术） |
| envcheck（⑨，自建第五家） | **已入库** | `envcheck_spec` **28 绿**、`bg-modules --lib` 15 绿、`bg-app --lib` 121 绿、`gate` ALL OK；`clippy -p bg-modules --lib` 0 条（集成时代它清掉 5 处 `doc_lazy_continuation` + 1 处 `useless format!` + 4 处 `map_or` + 1 处 10 参数 `allow`）。**只接了 `DetectProbe` 一枚**：`DiskProbe`/`UpstreamProbe` 的目录表与工具→上游对照表还没照一手抄完 ⇒ 那两格走缺件档，且判据断言 `!has_disk() && !has_upstream()`（"顺手注一个凭印象的实现"会先红） |
| lan（⑥）+ publicip（⑤）（自建第六、七家） | **已入库** | `lan_spec` **27 绿**、`publicip_spec` **27 绿**、`bg-app --lib` 121 绿、`dispatch_offline` 23、`registry` 两处计数 23、`gate` ALL OK。lan 的**范围红线是百工自立的一条收紧**（hanxi 侧没有）：RFC1918 ∪ 回环 ∪ 链路本地 ∪ 本机段以外一律拒，`8.8.8.0/24` 在派发前被拒、探针零调用 |
| publicip 的出网件 | **已接** | 引擎新开 `bg_artifact::fetch::http_get_text(url, cancel, max_bytes, user_agent)` + `GetFail{Timeout,Failed}`（ureq 只在这层在册，装配根另拉一条就是两套 HTTP 栈）；`bg-artifact` **137+8+9 全绿**、`clippy` 0 条；判据 `http_get_text_refuses_before_socket_when_cancelled` 钉"取消在任何 socket 之前 + 不许被判成超时"。**弱判据如实**：ureq 2.12 不交出底层 io 的 ErrorKind ⇒ 超时分类靠 `kind()==Io` + message 含 "timed"，真机超时样本未吃到 |
| 结果表页的「无输入区」出口 | **已补** | `NativeReport` 原来只有"输入区 + 查询钮"一条出口 ⇒ publicip/envcheck 这类**无输入区**页面在屏上没有任何办法发起查询；而"打开页面就自动出网"不能接受（闸默认关，自动查只会把"没授权"当首屏）。补页头 `refresh` 钮：`refresh-label` 为空 ⇒ 整件不实例化；泵侧 `native-refresh` 沿用页面已有输入，不悄悄换目标 |
| WM_COPYDATA（G-1b，markeron 前置） | **已入库**（子任务已不在 roster，主会话代收尾） | `cargo test -q -p bg-process` **6 组全绿**；`clippy -p bg-process --all-targets` 0 条（代清 4 处 `doc_lazy_continuation` + 1 处 `needless as_bytes`，缩进按 clippy 实测调到 5 空格：3 空格报"without indentation"、6 空格报"overindented"，**不猜**）。协议实证：markeron 走 WM_COPYDATA，判别码与载荷编码逐字取自 hanxi `markeron/instance/messenger.go` |
| portscan（⑦） | **在飞**（第一家在写出任何文件之前被配额打断，已重开） | 未收口 ⇒ 不写进已办 |
| lan 的取数件（ARP + ICMP） | **在飞** | `lan` 方言层已入库但 `LanProbe` **未注入** ⇒ 屏上是缺件回执。一手口径：hanxi `lan/service.go:282`（扫前拉 ARP 表）/`:331`（ICMP 超时 1200ms）/`:387`（扫完再拉一次补 MAC） |
| wsl 首片（⑪） | **在飞** | 未收口 ⇒ 不写进已办 |
| piclite（批 G-1a，MSI 管理提取首家） | **已入库**（本轮，在册第 18 家；`tag_glob`/`require_official_digest` 两枚都取**默认档**，实测三闸淘汰 0 条 = 零差异账） | `piclite_spec` **23 条绿**；`registry` 17→18 两处 + `dispatch_offline` 18 + `ui_navigation` 16 + `host_view` media 组首家断言 |
| crossdesk（批 G-4，**在册第 19 家**） | **已入库** | `crossdesk_spec` **20 条全绿**；`spec_gates_default` 11 绿（`TIGHTENED` 从空表变一行 = crossdesk）；`registry` 19 处计数；`bg-app --lib` 119 绿、`dispatch_offline` 19、`ui_navigation` 17；`clippy -p bg-modules -p bg-app` 0 条。**两枚列表闸的第一家非默认消费者**：`tag_glob="v*.*.*"` 实测 57 条 → Listed 55 / TagShape 2（`latest` 挂 528 枚资产 + `android-` 前缀），四类合法变体零误伤 |
| sysinfo 十项 Win32 原语（bg-win32） | **已入库** | `cargo test -q -p bg-win32` → **23 个测试二进制全 ok**；`clippy --all-targets` 0 条；`fmt --check` 0 处 Diff；`gate` ALL OK。**零语义变化复核**：`registry.rs`/`volume.rs` 只有追加，`lib.rs` 只加三行 `pub mod` ⇒ 在册调用路径一行没动 |
| sysinfo 装配根 `Source` 适配器 | **已入库**（本轮，07:30→08:20） | `bg-app::bootstrap::Win32Source` 八段全实现；真机判据 `sysinfo_source_reports_with_no_silent_cells` **绿**（本机只读跑一趟 full 档：八段齐、叶子数 ≥20、**零空串零 null**、每个 absent 都带原因）；`native_wiring` 从 3 条变 **4 条绿**（`wire_native` 断言改成 `(4, 0)`）；`cargo test -q -p bg-app --lib` 119 绿、`clippy -p bg-app -p bg-win32 --all-targets` 0 条、`gate` ALL OK |

**"已实施"三问自查（本轮每一条都答了）**：实装了吗 / 谁在调用 / 有没有判据钉着。
两条本轮新立的禁令已进 DECISIONS（D62 判据不许靠"算出来的坐标去点"、D63 能力授权区的形状）。

**下一批第一件（envcheck `UpstreamProbe`，别按"顺手就能接"理解）**
主会话 2026-12-07 13:20 取证：hanxi 的官网版本**不是 GitHub releases**，而是**每工具一套站点/API**——
`dotnetversion/remote.go:20-21`（builds.dotnet.microsoft.com 的 release-metadata + 下载页）、
`gitversion/remote.go:17`（git-scm.com/download/win）、`goversion/remote.go:16`（go.dev/dl/）、
`javaversion/remote.go:17-18`（**api.adoptium.net/v3** API + adoptium.net 页）、
`nodeversion/remote.go:18-20`（nodejs.org/dist/index.json）、`npmregistry/remote.go:19`（registry.npmjs.org）、
`ompversion/remote.go:19`（omp.sh）+ `ompofficial/official.go:79`（github.com/can1357/oh-my-pi）、
`pythonversion/remote.go:19-20`（devguide.python.org/versions + python.org/downloads/windows）。
⇒ **`bg_artifact::fetch::releases_blocking(Source::Github)` 覆盖不了这一族**，别以为注一个 GitHub 源就完事；
每套站点要各自的解析与"什么算正式版"口径（引擎侧 `parse_site_page` 是起点，不是答案）。
`DiskProbe` 同理：目录表一手在 `../hanxi/internal/modules/envcheck/diskusage/`，照抄才算接。

**本轮办结：sysinfo `Source` 适配器（主会话活）** —— 三条硬口径都落到代码里并有判据：
① 八段任何一段"枚举到 0 个对象"一律回 `Err(原因)` 而不是 `Ok(空表)`（`CentralProcessor` 零子键 /
   GPU 实例键无驱动描述 / 零活动显示器 / 零逻辑盘 / 零适配器 —— 五处都是这么写的，
   因为"这台机器不可能一个都没有"，空表就是把读失败演成没有）；
② 缺格一律 `Fact::Absent(原因档)`，屏上不许出现空串或 0 冒充值；
③ `Found` 四档（值 / 键没 / 值没 / 类型不合）逐档映射，字符串格也拿到了这四档 ——
   为此在 `bg-win32/src/registry.rs` **新开一口** `get_string_found`：
   既有 `get_string` 把三种"没拿到"全折成 `Ok(None)`，而它的既有消费点（主题探测/自启回读）依赖那个形状，
   **改它 = 把一处改动摊给所有人**，所以开新口而不是改旧口（注释里写明了这条取舍）。

**顺带纠出的两处一手错**（都有实测支撑，写在装配根注释里）：
- `DISPLAY_DEVICE_PRIMARY_DEVICE` 真值 **0x4**（hanxi 用 0x2 ⇒ 它主屏格恒假；本机活动屏 flags=0x5）。
- `is64Bit` 那一格：hanxi 用 `GOARCH ∨ IsWow64Process(自身)` 说的是**进程**；本家取
  `GetNativeSystemInfo`/`IsWow64Process2` 的**机器**档，并写明两套码族（本机 `0x8664` vs `9`）不混用。

**未证实项（本轮，单列不装完成）**
0. **今晚新增的两块屏（自建结果表页、能力授权区）至今没在真屏上看过**（机主实例占着单实例互斥体）；
   体积数仍是 12-06 06:42 的旧产物、内存实测仍 SKIP。
1. portkill ④ 的 **bg-win32 真机三条**（自靶全环杀 / pid4 名单拒 / 指纹不符即拒且子靶存活）——子任务被配额打断，没跑完。
2. sysinfo 的 `Source` 已接并真机跑过一趟 full 档；但**逐格与 hanxi 屏面对账没做**（本家纠出的两处一手错已点名，其余格子的取值口径只跟一手代码对、没跟旧屏面对）。
3. `host_view` 假目录与真 ENTRY 的 name_cn/description **没有任何断言在比对**（今晚两次靠人肉发现漂字）。
4. `NativeReport` 的十条呈现纪律由**一个测试函数**覆盖 —— 这不是偷懒，是判据环境的硬约束：
   winit 事件循环每进程只能起一次（`tab_strip.rs:14` 与 `nav_c13.rs` 同坑，那两个也是各一个 `#[test]`）。
   §1–§10 → 断言块的对照表写在 `native_report.rs` 文件头。**代价如实**：某条纪律挂了，输出只给文件行号，
   要人工回看是哪一条；下一轮可以把每个块改成具名闭包，让 panic 前一行打印纪律号（不改测试语义）。
5. piclite 真机 MSI 提取未跑；上游自更新在托管目录是否点亮未实测。
6. **在册数写错过一次派工**：给三家子任务的判据数写成 `22 行 / 19 家`，真值是 **21 行**（换算式 21 = 19 家 + `registry` + `trait_`）。已逐家发更正，今后派工单**必须附换算式**（档案 #41 同族）。
7. **今晚新增的两块屏（自建结果表页、能力授权区）没有在真屏上看过**：机主实例占着单实例互斥体，第二个实例必须退出 ⇒ `cargo xtask perf` 今天 SKIP、release exe 也换不掉（体积数 12.48 MiB 是 12-06 06:42 的旧产物）。判据都是无头 `dispatch_event` 跑的，**渲染效果未证**。

### 7.4 2026-12-07 03:00–03:4x 本轮（主会话；wsl 首片入库 + §6.7 第 10 条半办结）

> **时刻口径**：本节各条的 `03:x` 是按 `date` 实测填的先后段（03:00 开工、03:4x 收尾），
> 早先草稿里写的 04:0x/04:2x/04:5x/05:1x/05:4x 是**我按感觉估的假时刻**，已全部改回实测区间。
> 提交信息里若还留着估错的分，以这里为准 —— 台账不许带假时刻（销账要附证据，时刻也是证据）。

**在册 24 家**（判据当场重跑，不引 §7.3 的旧读数）：`grep -c '^pub mod ' crates/bg-modules/src/lib.rs` = **26 行**（= registry/trait_ + 24 家）、`registry.rs` 两处 `arr.len()/reg.len()` = **24**、`bg-app/tests/dispatch_offline.rs` = **24**、`bg-win32/src/lib.rs` = 31 行。

| 事项 | 状态 | 实测证据（本轮跑的原文） |
|---|---|---|
| §6.7 第 10 条（挑包两遍 / 裸名资产） | **半办结**（piik 半边修，windterm 半边明确不修） | 见该条正文；`cargo test -q -p bg-artifact` **138 绿**、`--test piik_spec` **17 绿**、`--test windterm_spec` **29 绿**、`-p bg-modules --lib` 15 绿 |
| wsl 首片（⑪，自建轨道第六家） | **已入库**（方言层 + 取数件由子任务写，注册/接线/台账由主会话做） | `cargo test -q -p bg-win32 --test wsl` **24 绿**；`cargo test -q -p bg-modules --test wsl_spec` **17 绿**；`-p bg-modules --lib` 15 绿（含 registry 24 家 + wsl description 抽样）；`-p bg-app --lib` **121 绿**；`--test native_wiring` **6 绿**；`cargo clippy -q -p bg-win32 --lib` **0 条**；`cargo run -q -p xtask -- gate` **ALL OK** |
| wsl 的消费点（"已实施"三问：实装/谁调用/有无判据） | **三枚接缝全接** | `bootstrap::wire_native` 新增 `wsl::set_source(WslListView)` / `set_actions(WslActionView)` / `set_gate_state_root`，返回值 **8 → 11**，由 `native_wiring.rs::assembly_root_injection_takes_effect_exactly_once` 钉住（第二次必须回 0 = OnceLock 不静默换引擎）；屏面出口 = `host_view::native_page("wsl")`（`wsl.plan` / `wsl.list`、无输入区、`auto_query: true`）+ 假目录 `WSL` 条目 + developer 组名单加 `"wsl"` |
| 适配层的取舍 | **只搬运，不重写话术** | `WslListView`/`WslActionView` 的 verdict/stage/says 全部取 `bg_win32::wsl::{ListOutcome::verdict,says, ActionReceipt::says}` 单源；`running_from_list` 只在 `Installed(_, true)` 才为真（启发降级自曝位不许演成名单实证）；`issued`/`confirmed` 两位分立原样搬运 |

**wsl 首片的未证实项（单列，不装完成）**：
1. **启停没在真机上跑过** —— 机主本机唯一在册发行版是 Debian，不是测试靶子，也没自建测试版；命令形状逐字对齐 hanxi `wsl/distro.go:384/:436/:467/:431`，形状对、结果未证。
2. "已装零发行版"的**中文提示标记**（`NO_DISTRO_MARKERS` 里两条中文）按 hanxi 界面语料预置，本机未证实；英文两条是实证。
3. **每版单飞互斥**（hanxi `tryBeginDistroOp`）首片没做 ⇒ 同一发行版连点两次启停会发两次请求；归下一批。
4. `capswitch::Capability::Wsl` 仍是**一枚 Mutate 键**（capswitch.rs:96/:126/:140/:170 实测）；子任务提的"拆 `wsl_start`/`wsl_stop` 两枚 + 留 `Wsl` 墓碑防存量档未知键连坐"**没做**，属 bg-kernel 改动，本轮按现键跑（方言层两个动词各自现调 `check`，所以撤权即时生效这条是真的，只是两动词共享一个开关）。
5. 结果表页在真屏上仍未看过（沿用 §7.3 未证实项 0，本轮没改变这个状态）。
6. **`wsl.start`/`wsl.stop` 在屏上没有出口**（本轮 03:4x 复核交付汇报 R3 时抓到）：结果表页只有
   `query`/`refresh`/`copy_value`/`section_selected` 四条回调，**没有行内动作位**；而"有输入区就重查"
   那条通用路把参数键**硬编成 `port`**（`pump.rs:1373-1383`，portkill 的形状），第二家接上去就发错 args。
   ⇒ 方言层与取数件齐、RPC 路能发（`wsl.start` 带发行版名），界面上今天只能看列表。
   账与最小形制三条已记 **DECISIONS D69**（只记账未批准开工）；`host_view::native_page("wsl")`
   的注释里同处留了指向，不许后人把这条读成"已接线"。

**本轮纠出的一条一手错判（markeron 的前置，别按 §6.7 第 4 条的字面理解）**
主会话 2026-12-07 03:1x 取证 hanxi `internal/modules/markeron/`：
- `instance/messenger.go:19-27` `spawnMessenger` 做的事是**再拉起一个同路径 MarkerOn.exe**
  （`cmd.Start()` 后立即 `Process.Release()`，刻意不 Wait、不进 Job、不设 HideWindow），
  WM_COPYDATA 那一跳是 **MarkerOn 自己的单实例协议**在收，hanxi 一行 COPYDATA 都没写；
- `instance/instance.go:11` 与 `:147` 的原注同口径（"短命二次拉起经 WM_COPYDATA 转发"= 转发由对端做）。
⇒ 结论两条：
1. **`bg_win32::window::send_copydata` 不是 markeron 的前置**。它今天仍是 `Err(NotWired)`、零调用者
   （实测 `grep -rn "send_copydata" crates/` 只有定义那一行），而 `msghost::encode_copydata` 的
   消费点只有它自己的测试 —— §6.7 第 4 条"未接线"这句**事实没错，但用它挡 markeron 是挡错了**；
2. markeron 真正缺的是**"不受治理的一次性拉起"**（不 Wait / 不进 Job / 立即 Release）+
   `Drawing` 奇偶推算的**如实降级**（hanxi `instance.go:81` 原注：用户直接按快捷键会失同步，
   "仅自有实例可信"）。这两条归 markeron 那一批做，前置判据 = 引擎有没有一枚 untracked spawn；
   在册两家（ccswitch/piclite）**刻意不声明 `Messenger::CopyData`** 的理由（上游没公开 dwData/载荷）
   仍然成立，不许被这条纠正带偏去猜协议。

**wsl 那行的图标不是回落盒（03:3x 主会话）**：hanxi 两证同词（`wsl/module.go:43` 与
`navigation.ts:313` 都是 `i:terminal`），但百工矢量池原本**没有** `terminal` 这一枚 ⇒ 光加
`icon_track` 臂只会悄悄落回 `i:box`（正是档案 #17 那种"看着没坏其实没接线"）。本轮四处一起收编：
`button.slint` 的 `BtnGlyph.terminal` + `commands()` path（16 网格 / 1.5 描边：窗廓 + 提示符 `>` +
光标横线，与 `window` 那枚的"标题带 + 中间竖笔"刻意区分）+ `by_name` 名 + `host_view::ICON_ATLAS`
放行 + `registry::icon_track("wsl") = "i:terminal"`。判据两处：`registry.rs::icon_track_three_rails_and_license_lines`
钉住轨值，`nav_c13.rs` 的在册名循环钉住"path 表里有非空 path"（名单不抄第二份）。
实测：`cargo test -q -p ui-lib --test nav_c13` 1 绿（含 slint 构建）、`-p bg-app --test ui_navigation`
15 绿、`-p bg-modules --lib` 15 绿、`cargo clippy -q -p bg-app --lib` 0 条。
**体积影响未复测**（沿用 03:0x 的 `gate(size)` 读数 12.48 MiB；一枚 path 字符串的量级在 08:00 收口复测里一并看）。

**⑥ lan 的取数件接线（03:3x 主会话；这一家从"缺件回执"变成真扫描）**
子任务交付 `bg-win32/src/lanprobe.rs`（`GetIpNetTable2` 邻居表 + `IcmpSendEcho2` 探测，四态分家）
+ `tests/lanprobe.rs` 24 条判据；主会话代做注册与注入三处：`bg-win32/src/lib.rs` 加 `pub mod lanprobe;`、
`bootstrap::LanProbeEngine`（`LanProbe` 实现）、`wire_native` 三枚注入（探测件 / 闸目录 / 本机网段清单），
`native_wiring` 的注入计数 **11 → 14**，并新增两条接线态断言（`wsl::has_source()+has_actions()`、
`lan::has_probe()` —— 钉的是"set 与 has 读同一位"，读错就是拿缺件话术盖住真扫描）。

三条**有意的形制偏离**（不是漏做，逐条写进代码注释）：
1. hanxi 的 MAC 口径是"扫前拉一次 + 扫完再拉一次补 MAC"（`lan/service.go:282`/`:387`），本家接缝只有
   `probe(ip)` 一颗、没有整趟扫描的起止钩子 ⇒ 改成 **≤1s 的 ARP 缓存**，`Alive` 而缓存没命中时立刻强拉一次；
   读表失败返回空表**且不写缓存**（写进去会把一次 IO 抖动放大成"整趟都没 MAC"的假象）。
2. 取消：方言层 worker 在**领活之前**就查取消位（`lan/scan.rs::worker`，命中即不再派发），适配层这一眼
   只管"探测在飞时按了取消"的尾巴 ⇒ 返回 `Refused` 而不是 `NoResponse`（没发出去的探测不许计成"发了但没人应"）。
3. `set_local_nets` 是 `OnceLock` ⇒ 本机网段清单是**启动时刻的快照**，中途换网/插拔不自动更新，重启才重取；
   读表失败 = 空清单，范围红线只按公共那几条放行（**fail-closed**，不因为取数失败就放行公网段）。

实测：`cargo test -q -p bg-win32 --lib` **119 绿**、`--test lanprobe` **24 绿**、`--test wsl` 24 绿；
`cargo test -q -p bg-app --test native_wiring` **6 绿**；`cargo clippy -q -p bg-win32 --lib --test lanprobe --test wsl`
与 `-p bg-app --lib --tests` 均 **0 条**；`cargo run -q -p xtask -- gate` **ALL OK**。
**未证实**：真机整趟扫描没跑过（`lanprobe` 的判据里有真机 ARP 条目与网关 ping rtt 原文，但"64 并发跑完一个 /24"
这一整条链只在假探针下验过；真机整趟归机主下次开屏时看）。

**⑦ portscan 注册接线（03:3x 主会话；在册 24 → 25 家）**
子任务交付 `bg-modules/src/portscan/`（8 件：mod/spec/facts/scan/redline/ports/proxy/net/view）
+ `tests/portscan_spec.rs` **58 条判据**；主会话代做注册与接线：`lib.rs` 加 `pub mod portscan;`、
`registry.rs` 两处计数 24→25 + id 名单 + description 抽样（**整句照录，登记无偏离**：全句无
「。/；/：」可裁，"不含 Nmap"是限定语不是尾部附注）+ `icon_track("portscan") = "i:search"`
（hanxi `module.go:67`；`search` 已在矢量池与 `ICON_ATLAS` ⇒ **无字形缺口**，与 lan 的 radar、
portkill 的 x-octagon 两笔缺口不同）、`host_view` 三处（`native_page("portscan")` + 假目录条目 +
network 组名单）、`dispatch_offline` 24→25、`wire_native` 注两枚（闸目录 + 本机网段清单）。

**探测件刻意不注入**（判据 `assembly_root_injection_takes_effect_exactly_once` 里钉死
`!portscan::has_probe()`）：本家的取数就是方言层内建的 `std::net` 件——非 unsafe、非 WinAPI，
不触 D60 那条被闸禁止的边；注入缝留着是给测试与"以后真要换件"用的，装配根今天不许占用它。

**顺手收掉一处"同一规则写两遍"**：lan 与 portscan 都要"本机网段清单"，两家的形状是同一
`(first,last)` 的两个别名（`lan::subnet::Range` / `portscan::redline::Net`）。抽成
`bootstrap::local_v4_ranges()` 一枚，两家各自映射 ⇒ 改一处漏一处的坑（§6.7 同族）从根上堵掉。
注入计数 **14 → 16**。

实测：`cargo test -q -p bg-modules --lib` **27 绿**（15 条注册表/裁剪 + portscan 内建 12 条）、
`--test portscan_spec` **58 绿**、`-p bg-app --lib` **121 绿**、`--test native_wiring` **6 绿**、
`--test dispatch_offline` 5 绿、`--test ui_navigation` exit=0（自带场景清单，含 network 组名单与
假目录↔真 ENTRY 对账）、`cargo clippy -q -p bg-app --lib --tests` 与 `-p bg-modules --lib --test portscan_spec`
**0 条**、fmt 两包干净、`cargo run -q -p xtask -- gate` **ALL OK**。

**portscan 的未证实项（子任务列全，照抄不美化）**：TLS 端口的协议核验未做（无 TLS 栈，屏上点名
"加密服务判不了"）；扫描经代理中继**未实施**（带 `proxyUrl` 的扫描当场拒并说原因，不静默降级）；
出口端点明文 HTTP 的真实响应形态未真机验；域名/IPv6 目标不支持（要先发 DNS 才知公私，红线会形同虚设）；
公网代理地址体检受范围红线拦下；**屏上第一帧没看过**（要等真屏，档案 #47 同族：属性面绿≠屏上绿）；
与 hanxi 屏面逐格对账未做。

**批 G-2a recordly 入库 + 引擎补上 NSIS 裸名档（03:4x 主会话；在册 26 家）**
子任务交付 `bg-modules/src/recordly/{facts,spec,mod}.rs` + `tests/recordly_spec.rs`（19 条判据，含
反例突变实测：改 `/q /D=` 与 idle 180 都当场变红）；主会话代做注册（`lib.rs` / `registry.rs` 两处
25→26 + id 名单 + description 抽样「托管开源录屏工具 Recordly」按「：」裁前段 +
`icon_track("recordly") = "rt:recordly|i:video"`）与四处联动（`spec_gates_default` 的 `TIGHTENED`
加行 = `require_official_digest` 开闸且 `tag_glob` **必须留 None**（填了会杀光 beta 通道，目录册
「双通道版本管理」当场作废）、`dispatch_offline` 25→26、`ui_navigation` 17→18 + 注释名单、
`host_view` 假目录 `RECORDLY` + media 组名单 `["piclite","recordly"]`）。

**引擎侧办结 §6.7 第 10 条的 NSIS 半边**：新增 `AssetRule::NsisBareName { pattern }`，纪律与
`PortableZipBareName` **逐条相同**（第一遍硬门一位不松；第二遍只在无通配符精确名上走）。
一手实证：上游 49/49 个 release 的安装器同名 `Recordly-windows-x64.exe`、名字里没有版本段
⇒ 单遍时代远程链恒回「无匹配资产」，只有本地导入装得上。recordly 的 pattern 是精确名 ⇒ 落在允许兜底那一侧。
判据三处：引擎 `spec.rs::tests::bare_name_variant_falls_back_only_after_a_strict_first_pass`
补 NSIS 三段（兜底命中 / 带 `*` 不许兜底 / **默认档 `Nsis` 零差**）；方言侧
`recordly_spec.rs::bare_asset_name_defeats_pick_but_not_the_glob` 按子任务预留的口径翻档
（它原来钉"恒 `is_none()` = 拦路石"，并写明"若引擎补裸名档这里翻成 Some 当场变红，逼 spec 头注与汇报同步"
—— 本轮就是按它这句话同步的），并新增"默认档反向零差"与"通配符边界"两段。

实测：`cargo test -q -p bg-artifact --lib` **138 绿**、`-p bg-modules --lib` 30 绿、
`--test recordly_spec` **19 绿**、`--test spec_gates_default` 2 绿、`--test terminate_action` 11 绿；
`-p bg-app --lib` 121 绿、`--test dispatch_offline` 5 绿、`--test ui_navigation` exit=0；
clippy bg-artifact/bg-modules/bg-app（scoped）**0 条**；`gate` **ALL OK**。

**recordly 待机主裁的点**（详见 DECISIONS D70）：① 上游 AGPL-3.0 + 品牌署名附加条款，百工今天
= 纯托管（只下载运行官方原版，不链接、不内嵌、不分发；厂商图标只走运行期本机提取，永不入库）——
**若分发物要携带任何 Recordly 资产需另行批准**；② 实测 v2.0.0-beta 线起上游提供官方便携 zip
（278 MB 级），改吃 zip 可绕开 NSIS 的注册表/快捷方式副作用，但会换掉"覆盖式单目录"语义——
今天维持 NSIS（同 hanxi），翻不翻由机主定；③ 文件关联/录屏操作一概不接管（全程在 Recordly 自有窗口）。

**批 G-2b guoheview 入库（03:4x 主会话；在册 27 家）——但它的远程链今天接不通，账要写清**
子任务交付 `bg-modules/src/guoheview/{facts,spec,mod}.rs` + `tests/guoheview_spec.rs`
（26 个测试函数 / **32 条判据**，反例自证：填 `require_official_digest=true`、把 `tree_prefix` 换成
hanxi 下划线形、把 `open_repo` 换成设默认关联 ⇒ 5 条当场变红）。主会话代做注册：`lib.rs` 注册行、
`registry.rs` 两处 26→27 + id 名单 + description 抽样（按「：」裁前段，长句只有一个分隔符）、
`dispatch_offline` 26→27、`ui_navigation` 18→19（托管进程形态十五家）、`host_view` 假目录
`GUOHEVIEW` + desktop 组名单。**图标轨不加臂**：hanxi Nav 图标是 `app:guoheview`，厂商图标入库受
D31 约束且 `ui/**` 本批不在写入面 ⇒ 今天按 `_ => "i:box"` 回落，**如实回落，不假装登记过**。

**这条必须写在显眼处（"已实施三问"里"谁在调用"这一问的答案是"没人"）**：
guoheview 的**远程版本/下载链今天接不通**，三条引擎阻塞逐字记在 `facts::ENGINE_GAPS`，由判据
`engine_gap_ledger_records_every_blocker` 钉住不许静默：
1. `Source::Channels` 未接线（`bg-artifact/src/fetch.rs:298-307` 的注释早就点名"guoheview 型是第一个真消费者"）；
   本家的发布面是**自建 JSON 接口两渠道**（stable/beta，至多两条、无历史），不是 GitHub releases，
   拿 `Source::Github` 或 `Source::Site` 冒充就是把协议写错；
2. 无 JSON feed 解析器（现有 `parse_site_page` 只扫 HTML `<a href>`）；要的形状是
   `version + "." + version_code → Release{version, tag:"", assets[].digest:"md5:<hex>"}`；
3. `verify_file_digest`（`fetch.rs:1614-1660`）只认 sha1/sha256，其余"未知算法 = 拒装" ⇒
   官方只给 **MD5** 的这家今天要么不校验、要么装不了。
另有四条实现缺口（唤窗 external 两支、`portable.ini` 补写、`Guard::with_detached` 装配根调用点、
图标轨）在 D71 里等机主裁。**⇒ guoheview 现在的可用面 = 声明面 + 本地导入 + 已装档读；
"从网上列版本并下载"这一格不许说成已做。**

实测：`cargo test -q -p bg-modules --lib` 30 绿、`--test guoheview_spec` **32 绿**、
`--test spec_gates_default` 2 绿、`--test terminate_action` 11 绿；`-p bg-app --lib` 121 绿、
`--test dispatch_offline` 5 绿、`--test native_wiring` 6 绿、`--test ui_navigation` exit=0；
clippy bg-modules（lib+guoheview_spec）与 bg-app（lib+tests）**0 条**；fmt 干净；`gate` **ALL OK**。

**wsl 能力键拆两枚 + 伞键降墓碑（03:4x 主会话；§7.4 未证实项 4 就此销账）**
交付汇报 R4 那条（"启停两动词各批各闸，键拆 `wsl_start`/`wsl_stop`，伞键留位防连坐"）落地，
五处一起动，缺一处就是半截：
- `bg-kernel/src/capswitch.rs`：`WslStart`/`WslStop` 两枚 Mutate 键 + `Wsl` 降**墓碑**
  （新增 `Capability::is_tombstone()`；盘名 `"wsl"` **保留** —— 删键会让存量档撞
  `unknown_grant_key_fails_closed_for_entire_file`，整份授权档不采信、**全部**受闸能力连坐）；
  `ALL`/`tier`/`key`/`label_cn` 四处同步，词表自曝"已拆两枚,仅存量兼容,不再消费"。
- `bg-app/src/settings.rs`：墓碑行 **`key` 置 None ⇒ 屏上看得见、点不动**（D63① 同一族：
  每一颗钮都必须有人消费）；`toggle_capability("wsl")` 明确拒，拒语点名该切哪两枚。
- `bg-modules/src/wsl/mod.rs`：`gate_decision(eng, cap)` 带变体入参，`gate_and_act` 按
  `start` 选 `WslStart`、否则 `WslStop` —— 两动词各用自己的键，仍然每次现读盘、不共享不缓存。
- 判据四处：`capswitch.rs::disk_keys_roundtrip_and_unique` 受闸键 **7 → 9**（并写明"九枚键
  ≠ 九枚在用的档"）；`bg-kernel/tests/capswitch.rs` 新增
  `tombstone_keeps_its_disk_key_but_owns_no_button`（墓碑名单**必须点名**、盘名还认、两枚真键不许被标成墓碑、
  词表必须含"已拆"）+ 档位表两行；`bg-app/tests/settings_caps.rs` 行数 **11 → 13**、键序表里
  墓碑那一格改 `-`、"有档无钮"只允许墓碑一种情形且必须自曝、新增 `toggle_capability("wsl")` 拒切换
  与两枚真键可切换；`bg-modules/tests/wsl_spec.rs` 新增
  `legacy_umbrella_grant_authorizes_nothing_but_keeps_the_file_legal`（① 只勾伞键 ⇒ 启停都拒；
  ② 该文件仍合法 ⇒ 别的真键不连坐；③ 只勾 `wsl_start` ⇒ 启放行、停仍拒），并把三份授权档
  fixture 从伞键改成两枚真键、两处 `check(Capability::Wsl)` 改成各自那枚。

实测：`cargo test -q -p bg-kernel` **18 绿**（+3 份测试文件全绿）；`-p bg-modules --lib` 30 绿、
`--test wsl_spec` **18 绿**、`--test terminate_action` 11 绿、`--test spec_gates_default` 2 绿；
`-p bg-app --lib` 121 绿、`--test settings_caps` 5 绿、`--test native_wiring` 6 绿、
`--test dispatch_offline` 5 绿；`clippy -p bg-kernel --all-targets` 与 `-p bg-app --lib --tests` **0 条**；
`cargo run -q -p xtask -- gate` → `gate: ALL OK`。
**仍未证实**：真机启停没跑过（本机唯一在册发行版 Debian 不是靶子）；这条与"屏上没有启停钮"（D69）
是两件不同的事，别混着销账。

**D69 办结（03:5x 主会话）：结果表页有行内动作了，wsl 的两颗钮第一次真长在屏上**
四条改动一起落，缺一条就是半截：
- `native-report.slint`：`NativeRow` 加 `actions: [NrRowAction]`，行尾按数组长度长钮；
  `callback row_action(method, arg-key, arg-value)` + 出口函数 `act-row(i, which)` +
  Probe 侧 `probe-row-action(i, which)`（**屏上那颗钮与判据走同一个函数**，同 `copy-row` 纪律）；
  `NativeReportProbe` 补 `callback row_action` 转发（Rust 侧只能拿到壳件声明的回调）。
- `hosted-view.slint` / `main.slint`：新增 `callback native-row-action(三段)` 一路透到泵 ——
  **不塞进 `command` 的 `arg`/`ctx`**：参数值是机主/上游给的名字（发行版名、工具名），
  拿分隔符打包就是给注入开门。
- `host_view`：`NativePageDesc` 新增 `arg_key` 一位（8 家逐个表态：portkill `port`、lan `target`、
  其余无输入区给 `""`）；`pump::row_actions()` 定下发契约
  `actions:[{label,method,argKey,argValue}]`，三段缺一律丢那颗钮（宁可不长，也不长一颗"点了不知道发什么"的钮）。
- `pump`：`NativeCell` 从三元组换成结构体（带 `actions`），`native_row_action()` 折成
  `Command::Module{method, args:{key:value}}`，只搬运不判定；`native_query` 与 `native-refresh`
  **两处硬编 `port`** 改成取形状位。
- 方言侧：`wsl::row_actions()` 给每行两颗钮（启动/停止），方法名与参数键都取本家常量
  （`spec::ACTION_VERBS` / `spec::ARG_NAME_KEY`），**不按 running 摘钮** —— 运行中的发行版点"启动"
  会拿到 `already_running`（issued=false，不谎报发起），这比"屏上少一颗钮、机主以为功能没做"诚实。

判据四处（含两条抓现行）：`ui/ui_lib/tests/native_report.rs` §11 段（两段原文送出 / 空数组行不发号 /
越界不发号 —— 本文件的硬约束是"每进程只能起一次窗"，所以并进既有测试函数，不另开 `#[test]`）；
`pump::tests::row_actions_project_and_incomplete_ones_are_dropped`（三段不齐的三颗丢掉、
`argValue` 空串合法）；`pump::tests::sysinfo_*`（无 `actions` 键的行零钮，零差）；
`ui_navigation::native_row_action_scenarios`（① 三段原文 → `Command::Module`；② 畸形三段不投递；
③ lan 的查询与刷新都回填 `target` 且**不许再多出 `port`**；③' portkill 仍回填 `port` 零差）；
`wsl_spec::rows_carry_two_action_buttons_with_the_dialect_own_keys`（钮数、方法 ∈ 本家动词表、
键名 == `ARG_NAME_KEY`、值 == 行原文名；非 installed 三档零行零钮）。

实测：`cargo test -q -p bg-app --lib` **122 绿**、`--test ui_navigation` exit=0（含新场景）、
`--test dispatch_offline` 5 绿、`--test native_wiring` 6 绿、`--test settings_caps` 5 绿；
`cargo test -q -p ui-lib --test native_report` 1 绿、`--test nav_c13` 1 绿；
`-p bg-modules --test wsl_spec` **19 绿**；`clippy -p bg-app --lib --tests`、
`-p bg-modules --lib --test wsl_spec`、`-p ui-lib --lib` 全 **0 条**；`gate` 9 行 OK 零 FAIL。

**办结的两条边界（不许吹成整条链齐了）**：① `portscan.scan` 要两枚参数（`target`+`ports`），
结果表页只有一格输入区 ⇒ 本家屏上今天**仍没有扫描出口**，能用的路是 RPC；
② 真屏没看过（机主实例占着，本轮全是离线判据 —— 档案 #47 同族：属性面绿 ≠ 屏上绿）。

**批 G-1c markeron 入库（04:3x 主会话；在册 28 家）——信使那颗钮今天 Unwired，账写清**
子任务交付 `bg-modules/src/markeron/{mod,spec,facts}.rs` + `tests/markeron_spec.rs`（**38 条判据**，
13/13 反例突变全命中：关摘要闸 / 改 WindowClose / 把 Unwired 标成 Wired / `measured:true` /
改声明 CopyData / 关 anchor_at_root / external 话术越权 / 已接档说"已切换" / external 也翻奇偶 /
卸载吞掉"不可恢复" / 撤窗台账 / `is_state` 恒真 / external 也说"仅自有实例可信"）。
主会话代做注册：`lib.rs` 注册行、`registry.rs` 两处 27→28 + id 名单 + description 抽样
（「收纳屏幕标注工具 MarkerOn」按「：」裁首段；**这层裁剪还挡掉一件事**：原句后半带
"标注开关/快捷键"一类动作面，而那颗钮今天 Unwired ⇒ 照抄就等于宣称屏上能切）、
`spec_gates_default` 的 `TIGHTENED` 加行（`require_official_digest` 开闸 = hanxi 本就"缺失一律拒装"
+ 实测 83/83 带 sha256 且本机下载件 sha256sum 逐字全等；`tag_glob` **必须留 None**：151/151 条 tag
已是 `^vX.Y.Z$`，引擎 glob 说不出段数，填它只是假动作）、`dispatch_offline` 27→28、
`ui_navigation` 19→20 + 注释名单、`host_view` 假目录 `MARKERON` + desktop 组名单。
图标轨**不加臂**（`app:markeron` 入库受 D31 约束，要三处同步 + 资产搬运 ⇒ 今天按 `i:box` 如实回落）。

**这颗钮为什么还不能按**（缺件档，不是桩）：引擎侧没有"不受治理的一次性拉起" ——
`Messenger::SecondInstance` 在 bg-app/bg-process **零消费点**（本波实测），`Guard::start` 恒建 Job
（`bg-process/src/guard.rs:361-372`）。子任务给的 R7 建议签名：
`bg_process::spawn_untracked(exe, working_dir) -> Result<u32>`（`suspend_for_job=false` + 立即 drop 句柄，
绝不 assign Job、绝不 wait —— hanxi `messenger.go:12-18` 原注「请勿好心改成 Wait」）；
`bg_win32::process::spawn` 已能表达该语义但**没有收口封装与调用点**。R8 的装配根半边
（`hosted_action` 加 `toggle_annotate` 分支 + `set_messenger` 注入 + drawing 奇偶账归装配根 +
800ms `settleDelay`）同理未做。**接线当天只需把 `served: Unwired` 翻成 `Wired`，UI 零改动。**

实测：`cargo test -q -p bg-modules --test markeron_spec` **38 绿**、`--lib` 30 绿、
`--test spec_gates_default` 2 绿、`--test terminate_action` 11 绿、`--test envcheck_spec` 45 绿；
`-p bg-app --lib` 122 绿、`--test dispatch_offline` 5 绿、`--test native_wiring` 6 绿、
`--test ui_navigation` exit=0；`cargo clippy -q -p bg-modules --all-targets` **0 条**；
`cargo run -q -p xtask -- gate` → **`gate: ALL OK`**（此前 `wsl/mod.rs` 顶破 300 行那条已由 `524c999` 修掉）。

**需机主裁的（子任务原列五条，一条没替机主选）**：① 信使路线 (A) hanxi 同形二次拉起（需 R7 引擎件）
还是 (B) 直投 WM_COPYDATA 帧（dwData 1542 与 UTF-8 载荷已一手实证，但要改 `send_copydata` 签名的
UTF-16 假设，且 fork 面变大）；② 全局快捷键 `Ctrl+Shift+D` 接管 / 共存 / 只给钮 + 指引
（不接管则推算位天然脱同步 —— 这正是判据 6/7 要自曝的原因）；③ 便携 `data\` 与百工版本隔离冲突
（上游姿势"覆盖 exe 保留 data"，百工按 `markeron_<ver>/` ⇒ 切版本 = 换配置）；
④ 厂商图标是否入库（上游 MIT 已实测，但 D31 那条红线口径是机主的话）；
⑤ `terminate_external` 这颗钮留不留（markeron 会真报 external，按全表判据它必须在册）。

**⑩ envcheck 装与升接线（04:1x 主会话；在册 28 家不变，执行面从"缺件"变"能装能升"）**
子任务交付 `envcheck/exec.rs`（npm 白名单装/升方言层，17 条新判据）+ `facts.rs` 的
`NPM_CATALOG`（两条逐字对 hanxi `npmtool/catalog.go:25-28`）与 `DISK_RULES`（十五条目录规则 ×
七字段逐字对 `diskusage/diskusage.go:139-263`）；`envcheck_spec` **45 绿**（含 13 条既有检测段一字未改）。
主会话接线两枚 + 一处 async 修正：
- `bootstrap::EnvNpmRunner`（`NpmExec` 实现）：10 分钟总预算（`npmcmd.go:18/:39`，**与只读探测的
  15 秒空闲档故意不同**，理由写在注释里）、env 追加 `npm_config_progress=false`/`npm_config_fund=false`
  （`:46-47`）、stdout+stderr 合并后**只留尾 1200B**（`:50-64`/`:93-120`，按字节切再退回 UTF-8 边界）、
  四条失败话术逐字照抄（`:44`/`:60`/`:70`/`:73`）；**超时走 Err**，不跟着抄 `run_capped` 的假成功（见 §6.7 第 11 条）。
- `wire_native` 注 `set_npm_exec` + `set_exec_gate_root`，注入计数 **16 → 18**；
  `DiskProbe`/`UpstreamProbe` **仍不注入**（表已照一手做成 facts 单源，适配器还没写 ⇒ 保持缺件档，
  `native_wiring` 里那条 `!has_disk() && !has_upstream()` 断言原样留着，不许"顺手注一个凭印象的实现"）。
- `envcheck::rpc` 的 `npm.*` 一支改 `tokio::task::spawn_blocking`：装/升是**最长 10 分钟**的同步子进程，
  绝不能在 async 任务上干等（会把这一家占住的 worker 整段锁死，别的模块回执排队）；
  为此 `bg-modules/Cargo.toml` 把 tokio 从 dev-dependency 提为 dependency ——
  **`gate(size)` 实测零增长**（tokio 本就被 bg-app/bg-process 链进产物，这一位不新增依赖闭包）。

接线时当场撞到两条现行缺陷，都进了 §6.7 待办表（不是顺手改掉，是要连判据一起复核的活）：
第 11 条 `run_capped` 超时谎报成功；第 12 条 `which_on_path` 先试无扩展名 ⇒ 拿到 Node 那个
`npm` shell 脚本就 `CreateProcessW`，实测 `os error 193`「%1 不是有效的 Win32 应用程序」。
npm 一侧由新写的 `npm_executable()` 绕开（`.cmd/.exe/.bat` 优先，`.cmd/.bat` 经 `cmd /C`，
同 hanxi `npmcmd.go:79-90`）；其它工具仍可能踩，改法与第 11 条同批。

实测（最后一次编辑后，含真机一档）：`cargo test -q -p bg-app --test native_wiring` **6 绿** ——
其中新增断言 `npm_available()` 与测试侧**独立扫 PATH** 同值、`run(&["--version"])` 真跑一次
（本机 Node v24.21.0，`E:\Program Files\nodejs\npm.cmd` 命中 ⇒ 走 `cmd /C` 档），
失败话术必须逐字是 hanxi 那句；`-p bg-app --lib` 122 绿、`--test dispatch_offline` 5 绿、
`--test settings_caps` 5 绿、`--test ui_navigation` exit=0；`-p bg-modules --lib` 30 绿、
`--test envcheck_spec` **45 绿**、`spec_gates_default` 2 绿、`terminate_action` 11 绿；
clippy bg-app/bg-modules（scoped）**0 条**；`cargo run -q -p xtask -- gate` → **`gate: ALL OK`**（零违规、零黄线）。

**仍未做（如实）**：① `DiskProbe`/`UpstreamProbe` 适配器（表已就位，缺装配根那一半）；
② npm 装/升**没有进度事件**（hanxi 有 `envcheck:npm-tool-*` 事件流，百工内核还没有子能力事件通道
⇒ 屏上按下后要等终态，最长 10 分钟）；③ claude/codex 不在检测表 ⇒ 装完屏上看不到版本变化；
④ omp 官方脚本装/更/修通道未派工（hanxi `service.go:426-544`）；⑤ 装/升与"卸"共用 `envcheck` 一枚键
（机主只批了装/升；按 wsl 先例拆 `EnvcheckInstall`/`EnvcheckUpgrade` 需 bg-kernel 键表派工）。

**批 G-3a bili23 入库（06:3x 主会话；在册 29 家）——B 站下载器"纯托管"这条边界第一次成文**
子任务交付 `bg-modules/src/bili23/{facts,spec,mod}.rs`（421/418/131 行）+ `tests/bili23_spec.rs`
（806 行 / **14 个测试函数**，两条反例突变命中：把资产档改裸名档 → 判据 2 红；running 档剥掉
"也不承诺永远能下" → 判据 7 红）。主会话代做注册：`lib.rs` 注册行、`registry.rs` 两处 28→29 +
id 名单 + description 抽样（「收纳开源 B 站视频下载器 Bili23 Downloader」按「：」裁首段，
其后机制列举整段丢弃 —— **裁的第二层作用**：百工不内嵌下载、不代做下载，照抄整句会被读成
"这里能下视频"）、`spec_gates_default` 的 `TIGHTENED` 加行（`tag_glob` + `require_official_digest`，
**差额账写在行里**：13 条 v1.63~v1.70.4 的旧资产形制行引擎列表层拦不住）、
`dispatch_offline` 28→29、`ui_navigation` 20→21（bili23 落 declaring 支）、`host_view` 假目录
`BILI23` + media 组名单 `["bili23","piclite","recordly"]`。图标轨**不加臂**（`app:bili23` 入库要
ui 资产，按 ccswitch/piclite 先例今天落 `i:box`）。

三条硬口径值得单独点名（都是"负声明"，比功能声明更容易被后人吹掉）：
1. **不承诺永远能下**：判据 8 逐串扫，**每一处「永远能下」必须以「不承诺」领起**（剥掉前缀即红），
   running/external/stopped 三档话术都得带"窗口 + 不承诺"；
2. **凭据零代存、零回显**：载荷（args/env 恒空 + 动作 id 无凭据动词）、日志/事件
   （`has_stdout_log=false` + STATUS/QUIT_OUTCOME 字段表逐条无凭据位）、回执（序列化 spec 全部
   字符串无 `SESSDATA`/`bili_jct`/… 字段名，更无 `X=` 值形）**三处分开扫**；
   上游实际是 **DPAPI 加密落盘**（`src/util/common/config.py:311-321`/`:455-484` 实读），
   比机主"允许明文存"的底线更严 ⇒ 百工维持"永不提供 Cookie 输入/导出面"这条**负裁决**；
3. **不内嵌下载动词**：`download_video` 一类方法在方言 rpc 表里**机械拒**（判据 14），
   六颗在册动词全是 facts 复读投影。

实测（最后一次编辑后）：`cargo test -q -p bg-modules --lib` 30 绿、`--test bili23_spec` **14 绿**、
`spec_gates_default` 2 绿、`terminate_action` 11 绿；`-p bg-app --lib` 123 绿、`dispatch_offline` 5 绿、
`native_wiring` 6 绿、`settings_caps` 5 绿、`ui_navigation` exit=0；clippy bg-modules（lib+bili23_spec）
与 bg-app（lib+tests）**0 条**；fmt 干净；`gate` → **`gate: ALL OK`**（零违规零黄线）。

**bili23 的拦路石与遗留（登记在 spec 头注，无桩）**：① 引擎列表层无「资产形制」闸 ⇒ 13 条旧形制行
入表、下载恒回「无匹配资产」（判据 5 按**今天引擎行为**钉死，补闸那天该判据变红逼销账）；
② `QuitSignal` 没有"优雅不兜底"档 ⇒ 通用「退出」宽限耗尽会整树终止，与 hanxi「Quit 三态绝不强杀」
相反，`grace` 一位也装不下第二相 25s —— 已如实写进 `quit_advisory` 与 rpc 投影，停机编排归后续波；
③ `open_window` 今天 `Unwired`（托盘态寻窗落空 + `SecondInstance` 零消费点两条叠加）；
④ 图标 `app:` 轨待 ui 资产波；⑤ 上游可选 MCP 服务器（默认关、需 mcp_token）本期不接，只在凭据面记账。

### 7.5 2026-12-07 夜批收口（04:2x–08:00 线，主会话；**在册 29 家**）

**今晚这一段（03:00 起）净入册 6 家**：wsl 首片（⑪）、portscan（⑦）、recordly（G-2a）、
guoheview（G-2b）、markeron（G-1c）、bili23（G-3a）；另办结/新落地：§6.7 第 10 条半办结
（piik 裸名两遍档 + NSIS 同族档）、第 11 条办结（探测超时不再谎报成功）、D69 办结（结果表页
行内动作钮）、wsl 能力键拆两枚 + 墓碑降位、lan 取数件接线（⑥ 从缺件变真扫描）。

**全量闸（此刻没有子任务在飞，第一次能跑干净）**
`cargo xtask check` → **exit=0**，`test result: ok` **106 组**，零 FAILED、零 `error[`、零 fmt `Diff in`、零 gate 违规。
（对照：03:1x 那一次全量 check 是红的，红点在他人在飞的 `bg-win32/tests/lanprobe.rs` 未注册与
`portscan` 目录的 fmt/clippy 上 —— 当时只能用 scoped 命令自证，现在全量绿了才算真绿。）

**在册计数判据（全部当场重跑，不引上文读数）**
`grep -c '^pub mod ' crates/bg-modules/src/lib.rs` = **31**（= 29 家 + registry + trait_）；
`registry.rs` 两处 `arr.len()/reg.len()` = **29**；`dispatch_offline.rs` = **29**；
`ui_navigation` 的 `declaring + silent` = **21**（托管形态 19 家 + 包渠道 2 家）；
`capswitch` 受闸键 **9** 枚（其中 1 枚是墓碑 `wsl`）、设置面板 **13** 行；
`bootstrap::wire_native` 注入 **20** 枚接缝（`native_wiring` 钉数；本轮一路是
16 → 18（npm 执行件 + 执行闸目录）→ 19（DiskProbe）→ 20（markeron 信使件）,
每加一枚都同批改那条计数断言,不留"注了没人点"的账）。

**体积（新鲜产物，两条读数分开）**
- 原位复测**失败**且原因可查：`cargo build --release --workspace` →
  `error: failed to remove file target\release\baigong.exe：拒绝访问 (os error 5)`；
  `Get-Process baigong` 查到 **PID 16992，StartTime 2026-12-06 23:56:44** —— 机主正开着百工，
  产物被锁。所以 `gate(size)` 那句 `12.48 MiB` 量的是 **12-06 06:42 的旧产物**（当时在册 15 家），
  **不许当今晚的数用**（踩坑档案 #42 同族：拿旧 exe 报新账）。
- 另起一份干净构建实测：`CARGO_TARGET_DIR=target/relchk cargo build --release -p bg-app` →
  **exit=0**，产物 `target/relchk/release/baigong.exe` = **14,068,736 B = 13.42 MiB**，时间戳 12-07 04:28。
- 对照账：**15 家 12.48 MiB（12-06 06:42）→ 29 家 13.42 MiB（12-07 04:28）**，
  14 家共涨 **0.94 MiB**，平均 **≈ 69 KiB/家**；预算 15 MiB，**余量 1.58 MiB**。
  按这个斜率，再收 20 家约 +1.4 MiB —— 会在预算线上撞一次，届时要么裁预算、要么裁形制
  （比如把方言层的字面量表挪进 `include_bytes!` 之类的做法逐批审）。
  临时目录 `target/relchk` 测完即删（不留第二份 target 污染磁盘）。
- **收口前再测一次（04:54，含 D69 行内动作、markeron 信使件、envcheck 两枚接线之后的代码）**：
  `CARGO_TARGET_DIR=target/relchk2 cargo build --release -p bg-app` → exit=0，
  产物 **14,080,512 B = 13.43 MiB**（比 04:28 那次 +0.01 MiB —— 今晚后半这批接线基本不涨体积）；
  预算 15 MiB，**余量 1.57 MiB**。`target/relchk2` 同样测完即删。
- **D73 之后再测一次（05:1x，含确认闸 + portscan 形状修正 + 不变判据）**：
  `CARGO_TARGET_DIR=target/relchk3 cargo build --release -p bg-app` → exit=0，
  仍是 **13.43 MiB**（这一批纯逻辑改动量不出体积差）；`target/relchk3` 测完即删。
  全量闸同批复跑：`cargo xtask check` → **exit=0 / 106 组 `test result: ok` / 零 fmt diff / 零违规**。
- **heukms 入库后再测一发（06:09，在册 30 家）**：`CARGO_TARGET_DIR=target/relchk4 cargo build --release -p bg-app`
  → exit=0（3m28s，含 slint 重编），产物 **13.47 MiB** ⇒ 比 29 家那发 **+0.04 MiB**，预算 15 MiB **余量 1.53**；
  `target/relchk4` 测完即删。⇒ "加一家方言层值多少体积"这一格现在有数了：**约 0.04 MiB**（facts 840 行 +
  spec 432 行 + 方言 193 行全是常量与声明，无新依赖）。
- **官网对照接线之后再测（06:3x，含 `EnvUpstream` + `http_get_text_pinned` + 六家解析层）**：
  `CARGO_TARGET_DIR=target/relchk5 cargo build --release -p bg-app` → exit=0，**13.56 MiB**
  （比 30 家那发 13.47 **+0.09 MiB**，预算 15 MiB **余量 1.44**）；`target/relchk5` 测完即删。
  全量闸同批复跑：`cargo xtask check` → **exit=0 / 108 组 `test result: ok`**。
  **注意**：上一发全量 check（06:2x）曾报 `portscan_spec::fingerprint_reserved_field…` 红，
  单跑 58 绿、并行跑 release 构建时红 ⇒ 判为**负载敏感**（踩坑档案 #43），不是代码坏了；
  这一发是**独占机器**跑的，红点没有复现 ⇒ 结论按 #43 记。
- **内存：今晚三次都 SKIP**（04:2x 与 05:1x 各一次），原文一致 ——
  `perf: SKIP —— 进程起来 1.5 秒就退了（退出码 Some(1)）… 机主自己开着百工：release 档共用同一个互斥体，
  第二个实例必须退出`（06:09 第三次原文同）。**⇒ 今晚没有新的内存读数**，上一个实测值是 12-06 收口那次 max 工作集 28.9 MiB
  （预算 120 MiB）。这条不是"测了没问题"，是"没测成"；机主退出旧实例后 `cargo xtask perf` 随时能跑。

**内存**：`cargo xtask perf` → **SKIP**，原文：
`perf: SKIP —— 进程 10656 起来 1.5 秒就退了（退出码 Some(1)）。绝大多数原因是机主自己开着百工：
release 档共用同一个互斥体，第二个实例必须退出。`
⇒ **今晚没有新的内存读数**；上一个实测值是 12-06 收口那次的 max 工作集 28.9 MiB（预算 120 MiB）。
这条不是"测了没问题"，是"没测成"——机主退出旧实例后随时可跑。

**envcheck 的第三枚接缝 DiskProbe 接线（04:3x 主会话；"家底那一列"从缺件变有数）**
目录表是子任务上一轮照一手抄好的（`facts::DISK_RULES` 十五条 × 七字段，判据
`disk_rules_reproduce_hanxi_directory_table_exactly` 逐字对源），本轮补的是装配根那半边：

- `bootstrap::disk_resolve(rule, exe, env, cmd)` —— **三档取数的纯函数版**：env → 工具自述命令 →
  回退配方，每档拿不到就降下一档；三档全空 ⇒ `None`（这一行**不列**，不写空串、不写假路径）。
  命令档的**读法与失败话术拦截放在这个纯函数内部**（`FirstLineGuarded` 拦 "not found"/"Usage:"/
  前缀 "Unknown"；`CutAfterColon` 取首个冒号后 + trim），注入的 `cmd` 只负责"跑出原始文本" ——
  读法藏在适配器里就钉不住判据，这是本轮重构的一次真实来回（第一版把读法放在外面，
  判据当场测不出"失败话术被当成路径"）。
- 回退配方六支照 hanxi 各 `resolve*` 尾支逐个落：`ExeDir` / `ExeDirJoin` / `LocalAppDataJoin` /
  `HomeJoin`（家目录拿不到 ⇒ 该行不列，`resolveJava:222`）/ `GopathJoin`（GOPATH 按平台分隔符切**首段**
  → 否则 `HOME/go`，`resolveGo:156`）/ `TwoUpIf` 两支门**不许合并**（`ExeNamed` 看 exe 基名、
  `RootHas` 看 marker 在场，不命中都退回 exe 同级）。
- 度量走 `bg_kernel::dirstats::dir_size_with`，三个预算**引用 facts 常量**：单目录 8s
  （`diskusage.go:47`）、推导命令 5s 子超时（`defaultRun:331-333`）、整场 30s
  （`diskusage_service.go:17`）；整场预算耗尽时**行照列、值不度量**，`partial:true` +
  note 写"这一行没有度量"（不是静默 0）。目录不在场 ⇒ `exists:false` + note
  "这一档没有家底，不是 0 字节"（灰列语义，hanxi `collectWith` 同纪律）。
- `wire_native` 注 `set_disk(EnvDiskProbe)`，注入计数 **18 → 19**；`native_wiring` 里那条
  `!has_disk()` 翻成正面断言（"没接上屏上家底那一列永远是空的"），
  **`!has_upstream()` 原样留着** —— 官网那一族每家一套站点/API（§7.3 末段八家取证），
  没逐家抄完之前不许注，这条断言就是防"顺手注一个凭印象的实现"的。

判据 `bootstrap::tests::disk_resolve_follows_env_then_cmd_then_fallback`（离线吃假 env/假命令，
不跑任何真工具）钉五件事：① env 命中时命令档被调用即 `unreachable!`；② env 空 ⇒ 命令档命中；
②' 三条失败话术各自都必须降第三档；③ `CutAfterColon` 取冒号后并 trim；④ `TwoUpIf` 两支门
（名单内取上两级 / 名单外退回 exe 同级）；⑤ 三档全空 ⇒ `None`。

实测（最后一次编辑后）：`cargo test -q -p bg-app --lib` **125 绿**（+1 新判据）、
`--test native_wiring` 6 绿；`-p bg-modules --lib` 30 绿、`--test envcheck_spec` 45 绿；
`cargo clippy -q -p bg-app --lib --tests` 0 条；fmt 干净；`gate` → `gate: ALL OK`。
**未证实**：真机 `disk.usage` 那一屏没跑过（判据全是离线的三档形状与预算口径；机主退出旧实例后
`cargo xtask perf` 与屏面同批看）。

**markeron 的信使件落地（04:4x 主会话；那颗钮从"哑"变"能按"，`served` 翻 Wired 而 `proof` 不翻）**
缺的那一枚引擎件按子任务 R7 的建议签名落地，**没有按 id 点名**：

1. **新文件 `crates/bg-process/src/messenger.rs`** —— `spawn_untracked(exe) -> crate::Result<u32>`：
   `suspend_for_job: false`（不挂起 ⇒ 不走 `Job::assign → resume` 那条 S4 流程）、`new_group: true`、
   `env` 空、`hide_window: false`（hanxi 原注写明 GUI 子系统程序**不设窗口干预**，保留原版行为）、
   `with_stdio: false`，返回后 **`drop(spawned)`** 把进程/线程句柄立即交回
   （= hanxi `cmd.Process.Release()`）。只回 pid，**接口上没有任何可等待的东西** ——
   hanxi `messenger.go:12-18` 的原注警告「请勿好心改成 Wait，否则冷启动链路将被拖慢」，
   这条由判据 `the_signature_hands_out_only_a_pid` 用函数指针签名在**编译期**钉住。
   另两条判据：不存在的路径必须 `Err` 且原因非空（不演成 Ok(0)、不 panic）；
   缺省工作目录 = exe 同级（hanxi `cmd.Dir = filepath.Dir(exe)`），根路径没有父目录 ⇒ None（不拿 "." 冒充）。
2. **装配根补 args 是通用的，不点名模块**：`Command::Module` 那一支在引擎面没接管时，
   把 `Tree::current_exe()` 得到的**当前版本可执行路径**塞进 `args.exe`（已有 `exe` 字符串时**不覆盖**，
   显式值赢过装配根默认值）。安全性实测过：在册方言**没有一家**按"未知参数键"整体拒
   （只有 lan/portscan 两家扫 args 的键，且都在自建轨、不走这一支）。
   ⇒ markeron 的 `toggle` 拿到 exe，其余家忽略这个键。
3. **注入**：`bootstrap::MarkerMessengerView` 实现方言层 trait（只搬运错误原文，不加话术、不重试），
   `wire_native` 注 `markeron::set_messenger`，计数 **19 → 20**；`native_wiring` 加
   `has_messenger()` 正面断言。
4. **声明面翻位只翻该翻的那一枚**：`served: Unwired → Wired`（引擎有 handler 了），
   `proof_class` **保持 Unprovable** —— 拉起信使 ≠ 确知标注切换成功（上游主实例自己翻态，
   用户按快捷键还会让推算位脱同步，`instance.go:81` 原注）。
   判据 `toggle_action_is_unwired_not_fake_green` 改名成
   `toggle_action_is_wired_but_still_unprovable`，注释写明本闸的重点就是防"翻 served 时顺手翻 proof"；
   缺件档那条判据（11）与"已接档只说投递"那条（12）**一字未动**，仍绿。
5. 台账叙事同步：`facts::MESSENGER_MISSING`/`WIRING_ITEMS`/`mod.rs` 头注/`spec.rs` 头注里
   "引擎今天没有这一枚"的说法改成"已接；缺件档留给启动路径没跑到/非 Windows 的真路"，
   `WIRING_ITEMS` 第三条（drawing 奇偶账的持有者）**仍是未做的账**，没跟着吹。

实测（最后一次编辑后）：`cargo test -q -p bg-process` **6 组全 ok**（新模块 3 条判据在内）；
`-p bg-modules --lib` 30 绿、`--test markeron_spec` **38 绿**、`terminate_action` 11 绿、`spec_gates_default` 2 绿；
`-p bg-app --lib` 125 绿、`--test native_wiring` 6 绿（含 20 枚计数与 `has_messenger()`）、
`--test dispatch_offline` 5 绿、`--test settings_caps` 5 绿、`--test ui_navigation` exit=0；
`clippy` bg-app（lib+tests）/ bg-process（all-targets）/ bg-modules（lib+markeron_spec）**0 条**；
fmt 三包干净；`cargo run -q -p xtask -- gate` → `gate: ALL OK`。

**没做也不吹的**：① drawing 奇偶账与 outcome 三档的装配根持有者（R8 的③，方言层不持账，
接线后屏上仍只说"已拉起信使"）；② `settleDelay` 800ms（hanxi `service.go:355-358`：刚冷启动就点钮时
补足消息窗注册缓冲）—— 没接是因为它要挂在 `hosted_action` 的启动档判断上，而那条判断需要实例状态机
在场，本轮没做就**不做半截**；③ 真机验证：本机没装 MarkerOn，整条链只在判据面绿，
屏上按一次会真起一个二次实例这件事**没实测过**。

**再抓一处我自己造的错（04:5x）：portscan 的页面形状自相矛盾**
`native_page("portscan")` 我写的是"有输入区 + `query_method: portscan.scan`"，而 `arg_key` 留空
（因为本家 scan 要 `target` + `ports` 两枚参数，一格塞不下，不该假装能塞）。后果是具体的：
`native_query` 走的是 `json!({ desc.arg_key: text })` ⇒ 空键名发出 `{"": 整串输入}`，
方言层只看到"缺 target"，**屏上表现就是"按了永远报参数错"**。

修法：portscan 那页改成**只走无参的三颗声明档**（`portscan.plan`，零出网不过闸，
`auto_query: true`，刷新话术"重新载入计划屏"），扫描/代理体检今天仍只有 RPC 路（D69 续条不变）。

同批新加一条**不变判据** `host_view::tests::native_page_shapes_are_coherent`，四条一起钉：
① `input_label` 非空 ⇔ `arg_key` 非空（这条就是抓住上面那处的）；
② `auto_query: true` 的页，其 `query_method` 的**动词段**不许是动作档（scan/start/stop/install/
uninstall/terminate/kill）—— 打开页面就主动出网或改本机不可接受；
③ 在册 8 家自建模块都必须有形状（漏一家就是空白页）；④ `plan_method`/`query_method`/`refresh_label`
不许空串。
判据自己也被反例修过一次：第一版拿整个方法名做子串匹配，`portscan.plan` 因为模块名前缀里带
"scan" 被误判 —— 动词段取 `rsplit('.')` 之后才对。**判据也要经得起反例，这条记下来。**

实测：`cargo test -q -p bg-app --lib` **126 绿**（+1 不变判据）、`--test ui_navigation` exit=0、
`--test dispatch_offline` 5 绿、`--test native_wiring` 6 绿；`clippy -p bg-app --lib --tests` 0 条；
`gate` → `gate: ALL OK`。

**D69 续之二：不可逆动作的确认闸落地（05:0x 主会话），wsl 的「停止」按下去先问一句**
D67 当时写的是"结果表页没有行内动作机制"，D69 把钮长出来之后，这条就变成下一个问题：
**不可逆动作不许一点就发**。本轮按 D67 原文的第三段实施（"确认归动作自己的声明"）：

- 下发契约加两位（仍由方言层给，泵与组件都不发明）：`"confirm": true` + `"confirmBody": "…"`。
  `pump::RowAction` 加 `confirm` 位；`find_row_action()` 从**这一页缓存的回执**里按
  (method, argKey, argValue) 三段全等找回那颗钮 —— 递归扫"对象里带 actions 数组"的节点，
  泵**不按模块认形状**（各家回执字段名不同：`rows` / `usage` / 分段数组），免得又写一份 if 名单。
- `native_row_action` 分成两段：要确认 ⇒ **不发**，只开框（`confirm_kind = 3` + 正文）；
  不要确认 ⇒ 直接 `dispatch_row_action`。确认框点「好」走的**还是同一个投递函数**，
  命令形状与非确认路逐字相同（不分叉第二条投递路）。
- 待确认位**另开一位** `Requests::pending_row_action`，与卸载的 `confirmation` 分开：
  合成一位就会互相顶掉（开过卸载框再点行内钮，确认时发的是哪一个说不清）。
  「取消」把两位一起清 —— 取消就是什么都没发，不许留一个待确认请求等下次误点。
- **缺正文就拒到底**：方言层写了 `confirm: true` 却没给 `confirmBody` ⇒ 不开空框、不投递，
  告警条 tone=2 说清缺件。防的是"框开出来一句人话都没有"。
- wsl 侧：「停止」带 confirm + 指名道姓的正文（`facts::STOP_CONFIRM_BODY`，`\u{0}` 占位符换成
  **行原文的发行版名**；内容逐条对 `wsl --terminate` 的实际后果：未存盘工作会丢、终端/服务断开、
  数据本身无损可再启动，但这一次中断无法撤回）。「启动」**不带** confirm（可逆动作被确认框淹掉，
  机主会开始无脑点确认，那才是真风险）。正文是百工新增文案（hanxi 那页没这颗钮，确认框在 Vue 模板里），
  没冒充旧仓措辞。

判据三处：`wsl_spec::rows_carry_two_action_buttons_with_the_dialect_own_keys` 加"哪颗该拦、哪颗不该拦"
一段（并验正文指名道姓 + 含"未保存""无法撤回"）——**反例突变实测**：给「启动」也加 `confirm: true`
⇒ 该判据当场 FAILED（`wsl_spec.rs:966`），还原后 19 绿；`ui_navigation::native_row_action_confirm_scenarios`
四条（不发只开框 / 取消后零命令且不留待确认 / 确认后命令逐字相同 / 缺正文拒到底不开假框），
走真投递路（回执经 `module:wsl` 通道进泵、缓存进页仓、再投影），不伸手进私有字段。
**这条判据自身也被反例修过一次**：第一版没先 `open` 页面就发回执 ⇒ `native.is_native` 没置位、
回执走通用分支不缓存，确认闸读不到动作，测试表现为"竟然直接投递了"；补上开页清命令后才绿。

实测（最后一次编辑后）：`cargo test -q -p bg-app --lib` 126 绿、`--test ui_navigation` exit=0、
`--test native_wiring` 6 绿、`--test dispatch_offline` 5 绿、`--test settings_caps` 5 绿；
`-p bg-modules --lib` 30 绿、`--test wsl_spec` **19 绿**、`--test terminate_action` 11 绿；
`clippy -p bg-app --lib --tests` 0 条；fmt 两包干净；`gate` → `gate: ALL OK`。

- **呈现层半边补一格（05:1x）**：`nav_c13` 的浮层门闸原来只验 `kind=2` 是模态，现加 `kind=3`
  ——门写的是 `confirm_kind != 0`，新档"天然过"，而"天然过"正是最容易漏的地方（谁改成
  `== 1 || == 2` 就没人发现）。**两次反例突变实测**：① 门写成 `!= 3` ⇒ 红在 `nav_c13.rs:101`
  （kind=2 先塌，没隔离到新那条）；② 门写成 `== 0 || == 3`（把新档当"没有模态"）⇒ **红在
  `nav_c13.rs:106`**，正是这条新判据的报错文案。还原后 `cargo test -p ui-lib --test nav_c13` 1 绿，
  `main.slint` 工作树干净。⇒ 这一格从"属性层推断"升成"渲染趟实测"，但**仍不等于前台实拍**
  （PopupWindow 不吃 visible 绑定那条老注记在 `main.slint` 根因位，档案 #47 同族）。

**没跟着做的**（别误读成整批都齐了）：托管家族的卸载/强杀确认**一字未动**（它们本来就是确认路，
kind=1/2 各走各位）；`lan`/`portscan` 的扫描动作今天没有 confirm 声明（扫描是可重复的只读探测，
不属于"不可逆"）；`markeron` 的信使钮不拦（拉起二次实例可逆，且上游自己会翻态）。

### 7.6 下一批的入口清单（05:2x 主会话整理；每条都是"现在卡在哪一格"，不是愿望单）

| 序 | 事项 | 现在卡在哪一格（实测/取证过的位置） | 第一件该做的事 |
|---|---|---|---|
| 1 | **markeron 的 drawing 奇偶账** | 信使件已接、钮已 Wired，但"标注态"仍是**推算**：装配根没有持有 `drawing` 位与 outcome 三档的地方（`facts::OUTCOME_OWNER` 记着归属）。hanxi 对应物 `instance/instance.go:81`、`:160-162`、`:218-224` | 在 `bg-app` 侧给 markeron 建一份**实例内**的奇偶账（随 Guard 换代复位），回执才谈得上 `toggled/external-toggled`；同时补 `settleDelay` 800ms（hanxi `service.go:355-358`） |
| 2 | **portscan 的屏上扫描出口** | 结果表页只有一格输入区，`portscan.scan` 要 `target` + `ports` 两枚（`portscan/mod.rs:184-185`）；今天那页只走无参三颗声明档 **量价已开（DECISIONS §53，逐处行号在册）：加第二格输入 = 4 个面约 12 处 + 三处判据同步 ≈ 0.5 人日；另一条 = 1 行裁 RPC-only。** | 二选一：给 `NativePageDesc` 加"第二格输入"的形状位（UI + 泵 + 组件三处，同 D69 的量级），或裁"portscan 就是 RPC-only"并把它从导航里摘掉（**别留一格假输入框**） |
| 3 | **§6.7 第 10 条的 windterm 半边** | 引擎列表层没有"资产名收紧位"：windterm 的 pattern 带 `*`，兜底会把 `…_Prerelease_11_…` 选成稳定版（`windterm/spec.rs:75-87` 已把理由钉死） | 给 `AssetRule` 加一枚**资产名版本收紧位**（等价 hanxi regex 的 `[\d.]+` 段），而不是把硬门拆了；加完 `windterm_spec` 那三条错位 tag 的判据要翻 |
| 4 | **guoheview 远程链三件套** | `Source::Channels` 未接线（`fetch.rs:298-307` 注释点名它）、无 JSON feed 解析器（`parse_site_page` 只扫 `<a href>`）、`verify_file_digest` 不认 md5（`fetch.rs:1614-1660`） **md5 那一格单独量过了（DECISIONS §52）：显示/分级面今天已认 md5（`releaseinfo.rs:399`），缺的只是校验分支（`fetch.rs:1650` 落 else 拒装），补 = 12 行 + `md-5` 净增 0.01 MiB ⇒ 要裁的是政策不是代价。** | **先裁 D71-③**（md5 三选一），三件是一套，接一件就是死代码 |
| 5 | **envcheck 的 omp/npmregistry 两家官网对照** | 本轮只交六家（git/go/node/python/dotnet/java），`ompversion`/`ompofficial`/`npmregistry` 未做；`UpstreamProbe` 注入要等**能注的那批**齐 | 补三家或裁"这三位不做官网对照"；注 `set_upstream` 时同步翻 `native_wiring` 的 `!has_upstream()` |
| 6 | **heukms** | RAR5 解包器缺（D65 待裁）；许可证/分发边界待裁 **三条路全部实测（DECISIONS §48 + §51）：A `unrar` +0.26 MiB 带 UnRAR 许可义务、构建机要 C++；B `rar-rs` BSD-2 纯 Rust 但 +1.95 MiB 顶破 15 MiB 预算；C 不做远程链。** | 裁 D65 加不加 `rar` 依赖（**体积代价要实测**，别照抄"应该没涨"） |
| 7 | **fileshare ⑧** | 要新增 HTTP 服务端 + 内嵌资源（D66 待裁），整家未开工 **服务端代价已实测（DECISIONS §49）：A `tiny_http` +0.36 MiB/6 枚依赖（无 multipart）；B `axum`+multipart +0.65 MiB/61 枚锁定。** | 裁 D66；批了再派，别半路加依赖 |
| 8 | **内存这一格** | 今晚两次 `cargo xtask perf` 都 SKIP（机主实例占互斥体），**没有新读数** | 机主退出旧实例后跑一次 `cargo xtask perf`；29 家之后的第一个内存基线 |
| 9 | **真屏验收** | 今晚所有屏面改动（D69 行内钮、D73 确认框、wsl/lan/portscan/envcheck 页）都只有离线判据，**没在真屏看过**（档案 #47 同族） | 机主在场时开一次百工，逐屏看：wsl 列表 + 启停 + 停止确认框、局域网扫描、端口扫描计划屏、envcheck 装升与家底、设置页 13 行（含 wsl 两枚新键与那枚墓碑） |

### 7.7 heukms 入库（05:54，D52 批 G-3b）：在册 29→30 家，远程链按缺口如实登记

**这家是什么**：HEU KMS 激活工具的托管方言（默认隐藏、搜索可达，D6 的在册口径）。
交付面 `crates/bg-modules/src/heukms/{facts,spec,mod}.rs`（方言层 193 行，闸 ≤300）+ `tests/heukms_spec.rs`（20 判据）。

**三条红线都落成了判据，不是话术**：
1. **不代跑激活**：三层扫（动作 id 词表 / 话术告示 / **序列化后的整张声明面**）零"已激活/激活成功/替你激活/一键激活/代激活"；
   激活动作全部留在上游自己窗口里。反例突变：往声明面注入"一键激活" ⇒ 判据当场红。
2. **远程链不通就说不通**：`AssetRule::PortableRar5` 是引擎在册形制（`bg-artifact/src/spec.rs:121`），
   但**解包器缺**（D65）⇒ `facts::ENGINE_GAPS` 逐条 + 判据钉"缺口账不许被静默"，屏上不许出现"已装好/可自动安装"这类完成断言。
   实测远程表：55 条 release 只有 **10 条**可自动安装（其余 21 条 rar 无官方摘要、24 条 zip 时代、2 条坏形状 tag）。
3. **上游无 LICENSE 不许被抹成开源**：`license.note` 带一手取证（license 字段 null + /license 端点 404 +
   仓库根只有两枚 PDF 与 19 字节 README），并写明"分发边界待机主裁"。

**集成时抓到一条子任务没申报的闸**（逐条复跑的价值所在）：`spec_gates_default.rs:75` 全表扫当场红 ——
heukms 把 `require_official_digest` 置 true 却没在 `TIGHTENED` 登记理由。已补登记：这是 hanxi 入列闸④
「无官方摘要不入列表」的逐字对应（开闸 = 把 45 条挡在列表外，与 hanxi 同结果，不是百工自创门槛）；
并且**写清 `tag_glob` 必须留 None**：`24.4.1RP`/`24.4.1Beta` 这类坏形状靠摘要闸出局，填 glob 会把拒因从
"无摘要"改写成"形状不符"，机主看到的拒绝理由就与事实不符。

**数量面（实测行号，别再引旧清单）**：`lib.rs` `pub mod` 31→32；`registry.rs:394/:601` 29→30；
id 名单加 `"heukms"`；description 抽样加 `desc("heukms") == "托管 HEU KMS 激活工具"`（裁剪在本家多挡一件事：
被裁掉的后半句含"纯 Go 解包"，那是 hanxi 的实现事实，百工没有 RAR5 解包器 ⇒ 照抄整句就是替不通的链路背书）；
`host_view.rs` 假目录 HEUKMS 与真 ENTRY 逐字对齐（`name_cn "HEU KMS"→"HEU KMS Activator"`、aliases 空→7 枚）
并从 `FAKE_ONLY` 摘掉 `"heukms"`；`dispatch_offline.rs:49` 29→30；`ui_navigation.rs:1698` `declaring+silent` 21→22。

**实测（最后一次编辑后）**：bg-modules `--lib` 32 绿、`heukms_spec` 20 绿、`spec_gates_default` 2 绿、
`terminate_action` 11 绿(+1 ignored)；bg-app `--lib` 126 绿、`native_wiring` 6 绿、`dispatch_offline` 5 绿、
`settings_caps` 5 绿、`ui_navigation` exit=0；`clippy -p bg-modules -p bg-app --all-targets` 0 条；fmt 干净；
`gate: ALL OK`。提交 `22fd2c9` 已推。

**没做的（别当成做了）**：
- heukms 的**真装/真卸/真启动一次都没跑** ⇒ "65.0.1 包内文件名形制"与"上游 PDF 许可条款内容"两格**未取证**；
- **屏上没有 heukms 这一家**：它 `hidden=true`，只走搜索可达；要进导航得先裁"闭源无 LICENSE 的工具要不要摆在明面"；
- 远程安装今天**点不动**（D65 未裁 ⇒ 三条路的代价在 DECISIONS §48/§51 量开，等机主选）。

### 7.8 envcheck 官网对照接线办结（06:2x，D57a ⑨ 上半的**下半**）：屏上"官网那一格"从此吃真数据

上一条（`256eda5`）交付解析层时明写"未接线"。这一条接上，`50e066a` 已推。**"已实施"从此有消费点**：

| 件 | 落在哪 | 一手出处 |
|---|---|---|
| 逐跳复验的出网件 | `bg-artifact/src/fetch.rs::http_get_text_pinned`（`redirects(0)` + 最多 4 跳 + 每跳先验 https ∧ host 白名单） | 旧仓 `remoteversion/http.go:33-44` 的约束；跳数上限同源 |
| 读循环单拆共用 | `read_capped_text`（自动跟随版与复验版**同一份**取消/上限/超时语义） | 防"一条链会取消、另一条不会"的两张账 |
| 出网件与缓存 | `bg-app/src/bootstrap.rs::EnvUpstream`（按工具分桶、TTL **10 分钟**、过期重取失败 ⇒ 旧数据 + 每行 `stale=true`、从未成功过才 Err） | `remoteversion/cache.go:10-11`、`:44-52`、`:36`（期内零网络） |
| host 白名单 | `bootstrap.rs::UPSTREAM_ALLOWED_HOSTS`（11 枚，逐家点名到 `*version/remote.go:行`） | 本机 grep hanxi 六家端点常量，**不是记忆** |
| 不占 worker | `envcheck/mod.rs` 的 `upstream.query` 走 `spawn_blocking` | 与 npm 执行件同一纪律 |
| 范围闸 | `native_wiring.rs`：六家端点表必须非空；**npm/pnpm/omp/空串必须仍为空** | 判据本体 `envcheck_upstream.rs::dispatch_refuses_sources_that_were_not_transcribed` |

**三条有意偏差（写在代码注释里，这里再记一次账）**：
1. **这一路今天不可取消** —— 接缝签名 `releases(tool)` 里没有 `Cancel`，适配器只能每颗新造永不置位的 Cancel。
   ⇒ 屏上"取消"对官网查询不生效，**不许谎称生效**；要修得先扩接缝签名（动 `collect.rs` 会牵既有判据）。
2. **本机线置顶不复现** —— 接缝拿不到"你装的是哪条线"，传空串 ⇒ `prioritize_local_line` 不动顺序
   （既有判据钉的正是"解不出就不动"这个行为，所以这不是漏做，是能力面缺一格）。
3. **超限口径不同** —— 旧仓 Content-Length 预检报错，百工截断并如实标注 ⇒ 超大响应截成半截 JSON 落解析 Err。
   方向一致（都不演"没有新版"），**原因串不同**，别按旧仓原文猜屏上文案。

**日期这一格顺手纠了我自己一处错**：`civil_from_days` 的判据常量我先手抄了三个天数
（11052/19774/47483），跑判据前用 `datetime` 现算才发现**错了两个**（实际 11016/19782/47540）。
⇒ 台账纪律：**判据里的常量必须由算式现生成**，手抄的"我记得这天是第几天"就是档案 #41 的同族。

**实测（最后一次编辑后）**：bg-app `--lib` 127 绿、`native_wiring` 6 绿；bg-modules `--lib` 32 绿、
`envcheck_spec` 47 绿、`envcheck_upstream` 25 绿；三包 `clippy --all-targets` 0 条、fmt 干净、`gate: ALL OK`。
**真网一趟没跑**（离线判据不碰网络；接线后的端到端读数待机主在场时验，届时看屏上"官网"列与 `stale` 标注）。

### 7.6 更新（06:36 主会话；上面那张表**别单独引**，这几行已被今晚推进过）

| 原表行 | 现在的真实状态（实测/提交号） | 还欠什么 |
|---|---|---|
| 5（guoheview 三件套） | 前提**实测坐实**：端点今天 200、`data.files[].md5` 在场（§56）；md5 那一格的代价也量开了（§52：12 行 + 0.01 MiB） | 只差机主裁 D71-③(a/b/c)。**裁了才动**，三件套接一件就是死代码 |
| 6（heukms） | **已入库**（`22fd2c9`，在册 30 家；§7.7）：20 判据、三条红线判据化、`spec_gates_default` 那格集成时抓到并补登记 | 远程安装仍点不动（等 D65 三选一，代价见 §48/§51）；屏上看不到它（hidden，摆不摆明面等裁）；两格未取证（包内名 / PDF 条款） |
| 7（fileshare ⑧） | 服务端代价**已实测**（§49：A +0.36 MiB/6 枚，B +0.65 MiB/61 枚） | 等裁 D66。批了必须同时落"默认关 + 屏上写明可见范围 + 退出即关"，**少一件都不许开工** |
| 9（真屏验收） | 未变：今晚所有屏面改动（D69 行内钮、D73 确认框、wsl/lan/portscan/envcheck 页、heukms）**都没在真屏看过** | 机主在场开一次百工逐屏看 |
| **新增 A** | **envcheck 官网对照已接线**（`50e066a` + §7.8）：六家真数据、TTL 10 分钟、stale-if-error、逐跳复验 | **真网端到端一趟没跑**（离线判据不碰网络）；三条有意偏差待裁：不可取消 / 本机线置顶不复现 / 超限口径不同 |
| **新增 B** | envcheck 官网**剩三家**未取证：`npmregistry`（缺"按包名分桶"的接缝形状）、`ompversion`/`ompofficial`（没抓到真实响应） | 补三家或裁"这三位不做官网对照"；端点表为空 = 今天拒得干净（`native_wiring` 两条范围闸钉住） |
| **新增 C** | **`portscan_spec` 一条判据负载敏感**（踩坑档案 #43，**根因已按源码改正**）：不是 socket、不是超时——探针是假的；红在**能力闸每次现读 `capabilities.json`**（`capswitch.rs:448-468` IO 错 ⇒ `GrantUntrusted` ⇒ `portscan/mod.rs:131-141` 回拒形，那张表**没有 `ports`**）⇒ 判据 `unwrap()` 炸。单跑 58 绿 | **判据半边已修净（`f484654`，07:10）**：新增两档共用件 `fingerprint_reserved_field_by_tier`（`portscan_spec.rs:1038`）——① 拿到 `ports` 逐行核一条不放宽（并先钉"complete 档不许空表"，否则逐行核空转成假绿）；② `ports` 缺席不红，但必须核它如实说清没扫成（`ok:false`/`status:"refused"`/`stage` 只能是方言那四档之一/`noPacketsSent:true`/各档拒因字段不许空串糊）。头注也已点名两条真 socket 判据 + 承认"零系统调用"原本就不成立。**四处同形制已全部照搬完（07:2x，`85a4131`）**：通用件 `rows_or_honest_refusal(v, key)` 套到 counts 那族、`zero_open_is_a_honest_result_not_an_error`、`a_new_scan_replaces_the_previous_one`、`proxy_ok_requires_an_egress_ip_not_just_a_handshake` 与真 socket 那条 `real_probe_scans_only_this_machine`；三处 `as_array().unwrap()` 换成守卫给出的表，并钉"complete 档不许是空表"。并行负载复跑两轮各 58 绿、clippy 0 条、fmt 干净。纪律保留：新增走闸判据必须按两档写（`presets`/`deviations` 走的是不过闸的只读档，今天不受影响）
| **新增 D** | recordly 安装物形制存疑：v1.4.0 的 `windows-x64.exe` = **185,307,721 B** + blockmap + latest.yml ⇒ 更像 NSIS **全量包**，与台账转抄 hanxi 的"在线安装器"不自洽 | 未下载核验 ⇒ 记"疑似全量包，未证实"。真要销这格需要一次带 size/哈希的下载取证（要机主放行） |

## 7.9 本批收口（2026-12-07 07:1x，机主指令"干到 08:00"）

**收口实测（全部当场重跑，非引旧读数）**
- 全量闸：`cargo xtask check` → **exit=0**，`test result: ok` **108 组**，零 FAILED / 零 fmt diff / 零 gate 违规。
- 体积：`CARGO_TARGET_DIR=target/relfinal cargo build --release -p bg-app` → exit=0，**13.56 MiB**
  （预算 15 MiB，**余量 1.44**）；`target/relfinal` 测完即删。自 06:33 那发起**没动过产品代码**
  （之后入库的只有注释、判据与文档），所以两发同值不是巧合，是"确实没长"。
- 内存：**今晚六次全 SKIP**，原文每次一致（进程 1.5 秒退出、码 `Some(1)`，release 档互斥体被机主实例占住）。
  ⇒ **本批没有新的内存读数**；上一个实测值仍是 12-06 收口那次 max 工作集 28.9 MiB（预算 120 MiB）。
  这一格不是"测了没问题"，是"没测成"。机主退出旧实例后 `cargo xtask perf` 随时能跑。

**本批账面**：在册 **30 家**（新入库 heukms）；`Capability::ALL` 13 档 = 设置面板 13 行，
其中落盘键 9 枚（`capswitch.rs:501` 判据逐名点名）、真正被动词 check 的 8 枚、只读档无键无钮、
墓碑 `wsl` 占盘名但不给钮（`settings.rs:197`）。

**本批办结（都有实测证据，逐条见 §7.5–§7.8 与 DECISIONS §48–§56）**
1. D73 不可逆动作确认闸 + 呈现层门闸补 `kind=3`（两次反例突变，红点落在新判据本身）。
2. heukms 方言层入库（20 判据、三条红线判据化、集成时抓到一格未申报的列表闸）。
3. envcheck 官网对照：六家解析层入库 **并接线办结**（逐跳复验出网件 + TTL 缓存 + stale-if-error +
   `spawn_blocking` + 端点表范围闸）。
4. portscan 负载敏感判据修净（两档如实判 + 头注把"零网络/零系统调用"的宣称改准）。
5. 待裁清单里 **六条从"没信息"变成"带数字的选项"**：D64、D65（三条路）、D66（两方案）、
   D71-③（12 行 + 0.01 MiB）、D69 续（4 面 12 处 ≈ 0.5 人日）、D71-c/d/e（三条价差）。
6. 二次取证改掉两处**我们自己写错的口径**（recordly 许可、crossdesk 许可），并改正我自己
   一小时内发布的两处错（"Rust 没有纯 Rust RAR5 解码器"、#43 的根因）。

**没做完的（留在队列里，逐条有落点，不宣称完成）**
- **屏面验收**：今晚所有屏面改动（行内钮、确认框、wsl/lan/portscan/envcheck 页、heukms）**一次都没在真屏看过**；
  官网对照**真网端到端也没跑过**（离线判据不碰网络）。⇒ §7.6 第 9 行。
- **portscan **四处同形制已全部照搬完（07:2x，`85a4131`）**：通用件 `rows_or_honest_refusal(v, key)` 套到 counts 那族、`zero_open_is_a_honest_result_not_an_error`、`a_new_scan_replaces_the_previous_one`、`proxy_ok_requires_an_egress_ip_not_just_a_handshake` 与真 socket 那条 `real_probe_scans_only_this_machine`；三处 `as_array().unwrap()` 换成守卫给出的表，并钉"complete 档不许是空表"。并行负载复跑两轮各 58 绿、clippy 0 条、fmt 干净。纪律保留：新增走闸判据必须按两档写（`presets`/`deviations` 走的是不过闸的只读档，今天不受影响）
- **envcheck 剩三家官网未取证**（npmregistry 缺按包名分桶的接缝形状、ompversion/ompofficial 没抓到响应）；
  接线带来的三条有意偏差（不可取消 / 本机线置顶不复现 / 超限口径不同）待裁。⇒ §7.8。
- **heukms 两格未取证**：65.0.1 包内文件名形制（不解包取不到，按规矩也不下它的档）、
  上游 PDF 许可条款（负面取证已完成：license API 404 + 根清单只有两枚 PDF + 19 字节 README）。
- **recordly 安装物形制存疑**：v1.4.0 的 windows-x64.exe 是 185,307,721 B + blockmap + latest.yml，
  与转抄 hanxi 的"在线安装器"不自洽 ⇒ 记"疑似 NSIS 全量包，未证实"（没下载核验）。
- **markeron 奇偶账**：查明缺的是 `Spec` 声明位（不是漏做，见 §7.6 那条前置注），未开工。
- **待裁的六条**：D64/D65/D66/D71-③/D69续/D71-c/d/e —— 现在每条都带代价数字，等机主选。
- **派出去没交回来的**：`台账事实审计`（只读复核我今晚写的每一条行号与数量）跑到收口仍在进行、
  没出终报 ⇒ **它的结论一个都没引**，本批所有数字都是我自己或取证件当场重跑出来的。

### 7.10 #43 这一族的**范围界定**（07:3x 主会话，收工前最后一趟扫）

portscan 那条修完之后，我把同一缺陷（**走闸回执 + `unwrap()` 可能缺席的字段**）扫到其余五个模块的判据面，
用"有没有真的带权调用过方言"做判据，**范围收窄到 8 处、两个文件**：

| 判据文件 | 带权（`Some(true)`）调用次数 | 是否暴露 | 依据 |
|---|---|---|---|
| `portscan_spec.rs` | — | **已修净**（`85a4131`，两轮并行负载各 58 绿） | 通用件 `rows_or_honest_refusal` |
| `lan_spec.rs` | **6** | **暴露，待修** | lan 方言有 `gate_refusal`（`lan/mod.rs:106-113`：`stage:"gate"` + `noPacketsSent:true`，**没有** `rows`/`devices` 那一格）⇒ 负载下派发前被拒，判据若 `unwrap()` 结果表就会假红 |
| `wsl_spec.rs` | **2** | **暴露，待修** | 同上形状（wsl 的启停/列表都过闸） |
| `publicip_spec.rs` | 0 | 不暴露 | 该文件不带着权调方言，测的是解析与逐源形状 |
| `envcheck_spec.rs` | 0 | 不暴露 | 同上（npm 白名单/参数形状/闸目录各测各的层） |
| `portkill_spec.rs` | 0 | 不暴露 | 同上（二段式令牌/指纹在 exec 层内部造状态，不走带权 reply） |

**待修的两条纪律**（交接给下一批，别重新发现）：
1. `lan_spec` 那 6 处、`wsl_spec` 那 2 处照搬 `rows_or_honest_refusal(v, key)` 形制：拿到表逐行核，
   没拿到就核"拒得如实"（`ok:false`/`status:"refused"`/`stage` 是方言那几档之一/`noPacketsSent:true`/拒因不许空串糊），
   然后当场结束本条。**注意 lan 的拒形里没有 `rows` 这一格**（键名以各方言 `mod.rs` 的拒形为准，别照抄 portscan）。
2. **新增走闸判据必须按两档写** —— 这条比上一句更重要：今天没暴露的三个文件，
   只要哪天有人加一条"带权调用 + 读回执"的判据，就自动变成新的 #43。

**为什么这一趟没直接改掉那 8 处**：离 08:00 只剩十几分钟，改一半收工比不改更糟
（判据文件处于"部分两档、部分仍 unwrap"的混合态，下一个人更难判断哪些可信）。
范围、形状、键名差异都已写在这里，动手是 20 分钟的活。

## 7.11 审计件交回来的 14 条纠偏清单（07:5x 收工前登记；**两条会误导裁决的已当场复算**）

只读审计件跑满 2 小时交回终报（结论此前一个都没引，现在登记）。总评：这份台账的失真形状是
**行号随入库漂移 + 个别证据数字串台**，不是结论造假——所有"零消费点"断言逐条 grep 属实、
点名判据真实有牙、数量线（24→30 家、接缝 8→20、declaring 15→22、键 7→9）与 git 各 era 闭合。

**我已当场复算并确认属实的两条（会直接误导裁决，最优先）**
1. **§49 B 行「`Cargo.lock` 现在 518 枚」错了**：`grep -c ''[[package]]'' Cargo.lock` = **549**；
   518 是 `grep ''^name = '' | sort -u | wc -l` 的**去重名数**（同名多版本条目分开计）。
   ⇒ 这条是给机主裁 **D66 依赖面**用的数，**低报 31 枚有实际影响**，引数前先按 549 看。
2. **§53「RPC 路 569 条实测在册」串了台**：569 是 12-05 夜批的**全量测试通过数**
   （`ACCEPTANCE.md:280`：569 passed / 0 failed / 23 ignored），不是 RPC 方法数；
   portscan 方言在册动词实测 **6 颗**（`portscan/mod.rs:151-156`）+ 判据 58 条绿。
   ⇒ "扫描今天能用"本身为真，但**证据数字张冠李戴**。

**其余 12 条（行号漂移 / 计数口径 / 未锁快照），登记待下一批照单改**
- §55 两处 `host_view.rs:3642` → 实为 **:3654**（:3642 是另一条分组断言，漂 12 行超 ±3）。
- §55「`ui/ui_lib/assets` 下无 recordly 像素」→ **该目录不存在**；像素在 `ui/ui_lib/slint/assets/apps/`，
  实测只有 frpc/airsnip/flclash/nanazip 四枚、确无 recordly ⇒ **结论不变，路径写错**。
- §7.7「`spec_gates_default.rs:75` 当场红」→ 红的断言在 **:85-92**（:75 是读数行）。
- §7.7「`registry.rs:394` 与 `:601`」→ 后者实为 **:608**（:601 是 id 名单里的 `"guoheview"` 行）。
- §7.7 实测段「bg-modules `--lib` 32 绿」→ 按提交面应是 **30**，多出的 2 条来自**当时在飞的
  `envcheck/upstream/util.rs`** ⇒ 这就是"工作树在飞内容污染读数"的形状；引 `--lib` 数前先看工作树。
- §50「grep 关联字样只命中 `bg-win32/src/elevate.rs:27-52`」→ **复现不出**（elevate.rs 零命中，
  实测命中集只有 guoheview 的 facts/spec）；elevate.rs 那几档错误分类内容真实存在，
  但**不在这条 grep 的命中面**里 ⇒ 措辞要分开。"不接管"的结论本身仍然对。
- §7.4「`bg-win32/src/lib.rs` = 31 行」→ 同批加了 `pub mod lanprobe;`，实为 **32**（31 是 lanprobe 未入时）。
- §7.4「portscan 交付 **8 件**」→ 入库提交处该目录 **9 件**（`view.rs` 同批就在，且同节别处还在引用它）。
- §7.4「guoheview_spec **26 个测试函数** / 32 条判据」→ 顶层测试函数 **28** 个（28 `#[test]` + 4 `#[tokio::test]` = 32 条执行）。
- §7.4/§7.5「`DISK_RULES` 十五条 × **七字段**」→ `DirRule` 实为 **8 字段**（tool/kind/label/verdict/env_keys/cmd/read/fallback）。
- §7.4 wsl 图标段「`nav_c13.rs` 在册名循环**不抄第二份名单**」→ 那里是**手抄的 7 个名字面量**，
  恰是其自称"不许抄第二份"的反面 ⇒ 措辞要改成"名单硬编在测试里，加字形须三处同步"。
- §7.4 未证实项 1「命令形状对 `distro.go:384`」→ echo 探针在 **:377**（:384 是 openFolder 收尾行）；
  `:436` → 实际 :437（±3 内算对）。`bg-win32/wsl.rs` 头注抄了同样两个号，要一起改。
- §54 三条"现值"（:601 / declaring==21 / FAKE_ONLY 含 heukms）在 §54 自身提交处**逐字为真**，
  但台账用"现"字**没锁提交号** ⇒ heukms 入库后三处全漂。**纪律：引"现值"必须带提交号。**

**审计件另外两条知会**：它跑 HEAD 全量时 `portscan_spec` 那条**偶发红过一次**（紧接三次单跑 + 两次整包全绿）
⇒ 与档案 #43 同一机制，账是诚实的、修法已落地（`85a4131`），它跑的是修之前的 HEAD。
探针目录（`$HOME/rarcost-probe`/`rars`/`httpcost`/`md5cost`/`target/relchk*`）**确认已按声明删净**，
所以 §48/§49/§51/§52 的探针数字**无法在不重下依赖的前提下复测**——这一点它如实标了"无法核验"，没硬判。

## 7.12 fileshare ⑧ 的**裁前取证**（08:0x 主会话；只读，未动代码、未新增依赖、未开监听）

D66 还挂着，但"批了照哪张图做"这件事不需要裁决就能先取证。hanxi 侧 `internal/modules/fileshare/`
实测（11 个 go 文件 + `web/` 内嵌 dist）：

| 事实 | 一手出处 | 对百工的意义 |
|---|---|---|
| 端口**不是定死的**：`server.Start()` 自己选，选完回写 `s.config.Port` | `service.go:174`、`:180` | 屏上"监听在哪"必须是**运行时现值**，不许烤成常量（烤了就谎报） |
| 接入点是一枚**列表**：`GetNetworkEndpoints` 按网卡枚举，回环那几条的 URL 是 `http://127.0.0.1:<port>` | `service.go:280`、`:294`、`:299`、`:309` | ⇒ **可见范围必须逐条列出来**（哪张网卡、哪个 URL），而不是笼统一句"局域网可访问" |
| **明文 http，没有 https** | 同上（URL 字面量 `http://`） | 这是必须上屏的产品事实：同网段能连 = 内容也在网段里裸跑。机主裁 D66 时应连同这一条一起裁 |
| 前端是一张**内嵌页**：`web.DistFS.ReadFile("index.html")` + `/assets/…` | `server.go:265`、`:270`；`server_test.go:39` 断言 body 含 `/assets/` | 这就是 D66 里"内嵌资源"那一格的本体：不是可选装饰，是**上传页的唯一入口** |
| hanxi 自己的判据**不真监听**：`httptest.NewRequest` + `httptest.NewRecorder` + `mux.ServeHTTP` | `server_test.go:70-72` | ⇒ 百工的判据面可以**零真监听**（内存里打路由），真监听只留在装配根一处。这条把"批了就必须真开端口才能验"的门槛降下来了 |

**所以 D66 的实际选择比 §49 写得更具体**：批 ⇒ ① 能力闸默认关（沿用 ⓪ 那一族）、② 屏上逐条列接入点 + 明写"明文 http"、③ 退出即关监听、④ 判据走 httptest 形制不真占端口；
不批 ⇒ ⑧ 整家不做（今天连方言层都没起，**不会留半截桩**）。两条都干净，唯独"批了但不列接入点、不说明文"不是选项。
