# 外部托管与自建事实草案B（dbx/gonavi/bcu/rammap/rufus/rustdesk/subnetdesk/ddnsgo/fileshare）

> 本文是研究材料，fileshare为自建服务，不属于托管Spec。批准范围见[MODULES.md](MODULES.md)与[DECISIONS.md](DECISIONS.md)；现有引擎不因草案列出字段就已支持该能力。

> **数据源**:hanxi Go 源码只读侦查(E:\System\桌面\工具\hanxi\internal\modules\),每条事实带
> `internal/modules/<id>/<file>.go:<行号>` 出处;查不到写「未知」,不猜。
> **用途**:百工 Rust 重构波 0 输入,供 bg-modules spec.rs 落笔时照抄事实;不是设计文档,不做集成决定。
> **纪律**:行号以 2026-12-03 工作区状态为准;regex 原样照抄(百工侧转 glob 时注意转义差异);
> 「方言」列只标注进不了 Spec 的逻辑,收与不收是机主的事。
> 目录名对齐:任务清单写 `ddns-go`,hanxi 实际目录为 `ddnsgo`(下文以 ddnsgo 指代,模块 ID 同为 `ddnsgo`)。
> 行数口径 = 该模块非测试 Go 文件总行数(wc -l,不含 *_test.go)。

---

## dbx · DBX 数据库客户端

- **source**: `Github{owner:"t8y2", name:"dbx"}` — internal/modules/dbx/version/remote.go:27-28;API 候选前缀 直连+ghfast/gh-proxy/ghproxy.net 三镜像(internal/modules/dbx/version/remote.go:62-67);另有上游官网备位 `https://dl.dbxio.com/releases/latest/`(**侦查发现未实测**,同 digest 闸校验,internal/modules/dbx/version/downloader.go:12-15,28)。
- **asset**: PortableZip。匹配规则原 regex:`^DBX_(\d+\.\d+\.\d+)_x64-portable\.zip$`(internal/modules/dbx/version/remote.go:75),且捕获版本段必须与 tag 一致(internal/modules/dbx/version/remote.go:197-205);天然排除 arm64/setup.exe/msi/offline/win7 变体、latest.json 与同名 .sig(minisign,**不消费**,internal/modules/dbx/version/remote.go:72-74)。摘要算法:GitHub API `digest` 字段 `sha256:<hex>` 剥离前缀后过 `^[0-9a-f]{64}$` 格式闸(internal/modules/dbx/version/remote.go:43,78,261-264);**digest 缺失即不入列表**——唯一信任根,宁拒不猜(internal/modules/dbx/version/remote.go:241-244、models.go:4-10)。
- **layout**: tree_prefix `dbx_`(`<root>/dbx_<version>`,internal/modules/dbx/version/manager.go:28-31);anchor(解包后必须存在):`DBX.exe` 非空 **且** `portable.dbx` 标记同在——两条硬不变式,缺 portable.dbx 即拒装(internal/modules/dbx/version/manager.go:418-435);zip 根平铺五条目:DBX.exe/LICENSE/README.md/portable.dbx/portable-update.json(internal/modules/dbx/version/models.go:15-17)。旁证:zip 内 portable-update.json 的 `executable_sha256` 作 exe 级复核(internal/modules/dbx/version/models.go:9,manager.go:26-28)。fallback:`imported-<sha256前12hex>`(历史兼容 `imported-YYYYMMDD-HHMMSS`)兜底目录 + 导入白名单伴生文件搬运(internal/modules/dbx/version/manager.go:34-36,48-52)。
- **process**: exe `DBX.exe`(相对落位根恒平铺,internal/modules/dbx/version/manager.go:21,419-420);args 生产恒空——DBX 无任何 CLI 参数,无参拉起即开主窗(internal/modules/dbx/instance/instance.go:100-103,140);window_title_like `"DBX"`(精确标题、大小写不敏感,internal/modules/dbx/instance/probe_windows.go:28、close_windows.go:41,52-75);mutex `com.dbx.app-sim`(tauri-plugin-single-instance,identifier=com.dbx.app 派生,semver feature 未启用故跨版本恒定,internal/modules/dbx/instance/probe_windows.go:14-24);messenger **CopyData**(WM_COPYDATA):信使=同路径二次拉起,插件经隐藏消息窗(类 `com.dbx.app-sic`/名 `com.dbx.app-siw`)把首启参数转发主实例,回调无条件 show+focus(internal/modules/dbx/instance/messenger.go:10-13,25-36)。**隐藏消息窗禁止充当主窗判据**(internal/modules/dbx/instance/probe_windows.go:20-22)。启动注入 env `DBX_DATA_DIR=<Hanxi数据根>/dbx`(internal/modules/dbx/instance/instance.go:37-40,155-161;internal/modules/dbx/service.go:33-37,108)。
- **update**: stable_only——tag 恒 `^v\d+\.\d+\.\d+$`,Draft/Prerelease 整体过滤(internal/modules/dbx/version/remote.go:70,254);上游日更节奏但通道即稳定,列表按版本降序取首条(internal/modules/dbx/version/remote.go:39,275-280、check_update.go:27-52)。版本串噪声:无(vX.Y.Z 纯净,比较前 TrimPrefix "v",internal/modules/dbx/version/check_update.go:51)。
- **quirks**:
  - `single_instance_global`——互斥体主判据 + **拒探三分裁决**(held/absent/refused;ACL/高完整性他主实例拒探时兜底进程名 DBX.exe 枚举,internal/modules/dbx/instance/probe_windows.go:31-91)。
  - `data_relocate`——托管启动必注入 DBX_DATA_DIR;env 优先级压过 portable.dbx 标记与注册表装机态(上游实证),跨版本共享、删版本不丢数据(internal/modules/dbx/instance/instance.go:37-39;internal/modules/dbx/service.go:33-37)。
  - `external_instances`——上游"托管备份"计划任务以 `--managed-backup-worker` 脱出 JobObject 复拉进程:Quit 后检见同名残留如实 external 呈现+指引,**绝不越权强杀**(internal/modules/dbx/service.go:62-67,545-548,553-574、instance.go:199-205)。
  - 信使刻意不 Wait、不进 Job、不 HideWindow(接管场信使原地转正为主实例,数据改道注入必须随行,internal/modules/dbx/instance/messenger.go:15-24)。
- **方言预估**: 2789 行非测试 Go(含内核委托样板)。进不了 Spec 的:探针拒探三分裁决决策表、账本漂移护栏(mtime 闸控 exe 复算哈希,为"上游自带更新器原地换 exe"而设,internal/modules/dbx/version/models.go:45-52、manager.go:353 VerifyLedger)、`--managed-backup-worker` 外部残留甄别文案、portable-update.json 旁证复核。
- **特殊事实**: 唤窗只有信使一条路(DBX 无唤窗 CLI,上游第二实例必然让位转发,internal/modules/dbx/instance/messenger.go:10-13);WM_CLOSE 目标刻意选**可见主窗**而非 ccswitch 的隐藏消息窗实证路径(DBX 未验证后者的 CloseRequested 路由,驻托盘/弹询问场靠 2s 宽限 + JobObject 强杀兜底,SQLite WAL crash-safe,internal/modules/dbx/instance/instance.go:26-31,120-134;close_windows.go:29-32);readyTimeout 20s(service.go:29)。

---

## gonavi · GoNavi 数据库管理工具

- **source**: `Github{owner:"Syngnat", name:"GoNavi"}` — internal/modules/gonavi/version/remote.go:27-28;API 候选前缀同 dbx 四镜像族(internal/modules/gonavi/version/remote.go:50-55);**禁用上游 latest.json 内私有 VPS 镜像 URL**——下载一律 GitHub 直链+家族镜像(internal/modules/gonavi/version/downloader.go:16-28、models.go:11-12)。
- **asset**: PortableZip。原 regex:`^GoNavi-(\d+\.\d+\.\d+)-Windows-Amd64-Portable\.zip$`(internal/modules/gonavi/version/remote.go:63,实证 v0.8.9 起连续稳定,v0.8.9 之前天然无匹配→列表可为空);排除 Installer.msi / Portable.exe(SFX)/ Linux/cli 件(同注)。**摘要双源**:主源 GitHub digest `sha256:`;缺失时降级官方 `sha256sums?(\.txt)?` 附件(internal/modules/gonavi/version/remote.go:65-66,`sumsAssetRe`:270-279 记 SumsAsset 名,manager.go:208-215 下载时拉取解析,256KB 上限);**两路俱缺不入列表**(remote.go:247-251 注释、models.go:19-27)。
- **layout**: tree_prefix `gonavi_`(internal/modules/gonavi/version/manager.go:23-26);anchor:`GoNavi.exe` 存在非空**单条**即可(实证 zip 根平铺 exe+LICENSE+NOTICE;许可文本缺失不拒装,与 dbx 双不变式不同,manager.go:415-425);fallback:`imported-<sha256前12hex>`(历史时间戳形态兼容)+导入白名单 exe+LICENSE/NOTICE(manager.go:35-44、431 附近)。
- **process**: exe `GoNavi.exe`(manager.go:21);args 生产恒 nil(internal/modules/gonavi/instance/instance.go:83-86、116-131 Start,仅冒烟注 specArgs);**无 mutex 无信使**——便携态无单实例互斥体,二次拉起即多开并存(与用户意图相反),"已运行则 EnumWindows 直操作唤回",RestoreWindow=按 PID SW_RESTORE+借权置前(internal/modules/gonavi/instance/instance.go:62-72,136-146);window_title_like `"GoNavi"` 精确(internal/modules/gonavi/instance/probe_windows.go:19-22);进程名 `GoNavi.exe`(便携/MSI 同名,probe_windows.go:13-17);就绪判据=标题主窗出现(进程在场≠可交互,WebView2 初始化完才有窗,service.go:502-507 超时提示 WebView2 依赖)。
- **update**: stable_only——tag `^v\d+\.\d+\.\d+$`,**dev-latest 滚动预发布通道必须按 prerelease 过滤**(其资产与稳定版同名同形,上游实证,internal/modules/gonavi/version/remote.go:57-59、248-262;models.go:9-10)。噪声:无。
- **quirks**:
  - `external_instances`——5s 轮询进程名甄别外部实例(internal/modules/gonavi/service.go:29-30、module.go:67-71 懒激活)。
  - 数据不改道:上游恒写 `~/.gonavi`(dataDirName=".gonavi"),托管不动用户数据、不随版本目录隔离、卸载不触碰(internal/modules/gonavi/service.go:32-38、module.go:8-9)。
  - 无信使/无提权/无 WM_CLOSE 特化差异:Quit 向自有 PID 顶层窗投 WM_CLOSE,2s 宽限强杀兜底。
- **方言预估**: 2574 行非测试 Go。进不了 Spec 的:SHA256SUMS 备用摘要源的"列表层记名→下载层拉取解析"两段式、dev-latest 同名资产防混闸、~/.gonavi 共享数据目录的卸载豁免语义。
- **特殊事实**: 与 dbx 同为数据库工具但单实例形态完全不同(dbx 有 tauri 插件信使、gonavi 无——两族唤窗机制不可互抄,internal/modules/gonavi/module.go:5-6 明注"信使路线不存在");release 总数实测 88 条,per_page 降 60 会舍最早 28 条——远古版本走导入兜底(internal/modules/gonavi/version/remote.go:30-37)。

---

## bcu · BC 卸载工具(Bulk Crap Uninstaller)

- **source**: `Github{owner:"BCUninstaller", name:"Bulk-Crap-Uninstaller"}` — internal/modules/bcu/version/remote.go:24-25;**仓库有改名史**:Klocman 名下 301 到组织名下,常量记最终归属(remote.go:24 注释);API per_page=60,候选前缀同家族四镜像(remote.go:26,39-44)。
- **asset**: PortableZip **双变体**:
  - 主资产自包含便携:`(?i)^bcuninstaller_([0-9]+(?:\.[0-9]+)+)_portable(?:-x64)?\.zip$`(-x64 后缀与无后缀两形态并存,排除 setup.exe/Localisation_Pack.zip,internal/modules/bcu/version/remote.go:46-50);
  - 可选框架依赖:`(?i)^bcuninstaller_([0-9]+(?:\.[0-9]+)+)_(net[0-9]+\.[0-9]+)-windows[0-9.]+\.zip$`(捕获目标框架供 .NET 运行时推荐判断,remote.go:52-55;变体常量 internal/modules/bcu/version/models.go:36-41);fdd 缺 digest 只置空变体字段不影响主资产(remote.go:191-197)。
  - 摘要:GitHub digest,主资产缺 digest 整个 release 不入列表;5.8 时代旧资产无 digest 全数拒(remote.go:160-161、205-225)。
- **layout**: tree_prefix `bcu_`(internal/modules/bcu/version/manager.go:26-28);anchor:`BCUninstaller.exe` 存在非空(外层启动器即可,**win-x64 子层可选**——fdd 精简包无子层,manager.go:353-365);**真身锚点**:`win-x64\BCUninstaller.exe` 优先、缺失回退外层,账本 meta.Entry 与实际启动文件必须同口径(manager.go:48-55 `innerExeRel`、367-374 `entryRel`);fallback:导入=**黑名单整搬**(与 everything 白名单相反,便携目录=完整应用+BCUninstaller.settings,manager.go:40-43、405-412)。
- **process**: exe 相对落位根 `win-x64/BCUninstaller.exe`(回退 `BCUninstaller.exe`);args 空;**无 window_class 可用**——WinForms 类名不可预测,退出/探测一律 EnumWindows+PID 过滤,投 WM_CLOSE 到该 PID **全部**顶层窗(internal/modules/bcu/instance/prober.go:21-22、close_windows.go:36-46);mutex `Global\BCU-singleinstance`(EntryPoint.cs 源码常量原文,含 Global 前缀跨会话可见,internal/modules/bcu/instance/probe_windows.go:11-13);messenger **WinCommand 语义的裸进程信使**:第二实例发现互斥体被持有后 SetForegroundWindow(主进程 MainWindowHandle)即自退(~20ms 短命,无窗口时才弹错误框;刻意不 Wait/不进 Job,internal/modules/bcu/instance/messenger.go:9-28)。
- **update**: stable_plus_pre 存储、stable_only 判定——release 带 `IsPre` 标记入列表可展示,但 CheckUpdate 只取首个非预发布条目(internal/modules/bcu/version/remote.go:180-189、check_update.go:22-38)。版本串噪声:**tag 只有两段(v6.2),真实版本号在资产名**(6.2.0/6.1.0.1 三段或四段),以资产名为准、tag 按段前缀一致性校验 `matchTagPrefix`,目录/账本用无 v 完整版本号(internal/modules/bcu/version/remote.go:46-48、116-124;models.go:5-7)。
- **quirks**:
  - `elevate`——上游 app.manifest requireAdministrator:未提权 Hanxi CreateProcessW **直拒 740 且系统不代弹 UAC**(不会像 ShellExecute 那样拉起 UAC 框);Start 与信使两条路径错误文案均经 elevateHint 覆盖为"以管理员身份重新启动 Hanxi"指引(internal/modules/bcu/instance/close_windows.go:20-34、prober.go:23-26)。
  - 接力启动器坑:外层 BCUninstaller.exe(~350KB bootstrapper)拉起内层后 ~20ms 自退——以外层为锚则 supervisor 按"我方进程秒退+互斥体存活"误判 external、真身生于绑 Job 前不受管辖(2026-09-06 真机实录,internal/modules/bcu/version/manager.go:45-55、prober.go:27-33;与 rustdesk 同谱,TROUBLESHOOTING #24 家族)。
  - 刻意不空闲退出:`shouldIdleQuit` 恒 false 固化产品约束,生产不启动巡检(internal/modules/bcu/service.go:112-114);readyTimeout 25s(.NET 首启慢,service.go:29)。
- **方言预估**: 2364 行非测试 Go。进不了 Spec 的:双变体选择 + 本机 .NET 桌面运行时探测推荐(直读 `C:\Program Files\dotnet\shared\Microsoft.WindowsDesktop.App`,不依赖 dotnet CLI;主版本不跨退,8.0 目标必须 8.x,dotnet_windows.go:12-71)、740 elevateHint 文案覆盖链、外层/内层双锚点账本一致性规则、tag≠资产版本的对位算法。
- **特殊事实**: 框架依赖变体的可用性判断依赖运行时探测事实(DotnetEnv 投影,internal/modules/bcu/models.go:17-21)——这是唯一"下载哪个资产取决于本机环境"的模块;托管实例在场即蕴含 Hanxi 已提权,UIPI 不再是唤窗/关窗暗坑(prober.go:26)。

---

## rammap · RAMMap 内存观察工具

- **source**: `Site{feed_url:"https://download.sysinternals.com/files/RAMMap.zip", manifest_url:无}` — internal/modules/rammap/version/remote.go:26-29;官网工具页 `https://learn.microsoft.com/sysinternals/downloads/rammap` 仅展示用(remote.go:29、SiteURL:38)。**单源无镜像**:Sysinternals 无 GitHub 式镜像生态,第三方"加速站"多为网盘转载,篡改风险高于收益——只走官方直链(与 WindTerm 四址链的实质差异如实记录,remote.go:40-42)。
- **asset**: PortableZip(Sysinternals 同址覆盖投递容器,资产名恒 `RAMMap.zip` 无版本,remote.go:124)。匹配规则:非 regex 挑名——zip 平铺三架构 exe 同包(RAMMap.exe x86 / RAMMap64.exe x64 / RAMMap64a.exe arm64 + Eula.txt,737KB 实证,remote.go:4-6、manager.go:17-19),**按 runtime.GOARCH 取件**:x64→RAMMap64.exe,arm64→RAMMap64a.exe,x86 载荷不提供(manager.go:48-56 `payloadExeName()`)。摘要算法:**上游无官方摘要**——降级三层(bespoke 链):Content-Length 字节核对 + UnpackZip ZipSlip/炸弹/CRC32 全量闸 + 布局自检;自算 zip/exe sha256 落账本防同版本内容漂移;`verifiedHash` 恒 false、UI 如实标注"未经官方哈希校验"(manager.go:1-16、remote.go:134-135、models.go:26-28)。下载 bespoke 单源重试 3 次、流式上限、3xx 视为异常拒跟(remote.go 头注、downloader.go:17-58)。
- **layout**: tree_prefix `rammap_`+**日期令牌**(`<root>/rammap_YYYY-MM-DD/`,manager.go:41、11-14);anchor:本架构 payload exe 存在非空(manager.go:222-227、314-316);fallback:导入版本探测失败落 `imported-<内容sha256前12hex>`(历史 `imported-YYYYMMDDHHMMSS` 收纳兼容,manager.go:251-254、346-362)。
- **process**: exe `RAMMap64.exe`(或 `RAMMap64a.exe`,相对落位根平铺直在版本目录);args 空(无参数化窗口干预;**Eula 接受参数未使用**——托管实证拉起不弹 Eula 或已按行为处理,未知是否依赖运行环境,见"特殊事实");window_class 无、window_title_like 无——就绪判据="可见+带标题"顶层窗出现(启动期隐藏宿主窗/IME 窗无标题天然过滤),唤窗/关窗全按 PID 枚举,绝不按标题广播(多实例共存)(internal/modules/rammap/instance/probe_windows.go:61-106);mutex **无**——RAMMap 无单实例承诺,二次拉起各开一窗(多实例观察工具,instance.go:5-7)。
- **update**: stable_only(上游只有最新版)。版本模型特殊:**Last-Modified 日期(YYYY-MM-DD)即版本令牌**——HEAD 探测规一,日期变即上游发新,远程列表恒单条,无历史资产可回退(remote.go:5-8、46-58、82-132;models.go:5-9)。CheckUpdate=字符串字典序比较(ISO 日期序即时间序);导入件令牌(imported-*/v1.63 形)非日期形**不参与更新判定**(check_update.go:7-9、32-41)。缓存 10 分钟、HEAD 失败降级旧值 stale-if-error(remote.go:30-31、60-61)。
- **quirks**:
  - `elevate`——载荷 manifest requireAdministrator(提权三重契约 #17 同 rufus/litemonitor/bcu 家族):740 直拒、指引文案必须含"管理员"关键词喂前端 ElevateRestart 一键通道;外部提权实例 WM_CLOSE/Terminate 被 UIPI 拦,如实降级(instance.go:9-17、close_windows.go:12-14、54-60、service.go:36-42)。
  - `external_instances` + 分档强杀:external 退出走 QuitExternal **force-free 档**(零状态观察工具,WM_CLOSE 无效即直接强杀不打扰用户;按 PID 收敛投递,绝不按进程名广播误伤用户自开窗口)(instance.go:15-19、close_windows.go:25-33)。
  - `hidden_default`(负裁决)——**刻意不实现 TrayCommandsProvider**:一次性观察工具挂托盘无价值+非提权态点击必错;缺席是终裁不是遗漏,勿顺手补(module.go:15-20,2026-10-13 机主裁决)。
  - 图标不入库:`rt:rammap|i:gauge` 运行期从托管 exe 提取,失败回落矢量图标,Sysinternals 许可红线(module.go:61-64、IconSourceExe:73-75)。
- **方言预估**: 2511 行非测试 Go。进不了 Spec 的:Last-Modified→日期令牌的解析链(三种 HTTP 日期布局)、GOARCH 三分叉载荷选择、无摘要降级三层的 verifiedHash=false 标注语义、提权三重契约的 UI 文案关键词跨层契约、force-free 外部治理档。
- **特殊事实**: 许可是"免费试用件、无再分发条款"——hanxi 代下载自用边界内,二进制不入库不打包进发布物(module.go:12-13);这是九模块中唯一非 GitHub 源、唯一日期版本模型、唯一"无历史可装"的模块(选版本 UI 实为"装当前最新");readyTimeout 仅 10s(轻量 Win32 工具首窗秒开,service.go:30)。

---

## rufus · Rufus USB 启动盘制作工具

- **source**: `Github{owner:"pbatard", name:"rufus"}` — internal/modules/rufus/version/remote.go:24-25;API 四镜像候选族(remote.go:39-44,per_page=60 单档、无降页重试——与 dbx/gonavi 的 readCapped 截断识别不同,这里仍是"读满 8MiB 当正常"的旧形,remote.go:102)。
- **asset**: **单文件 exe(无 zip)**——落盘定名 `rufus.exe` 与版本无关,ResolveExe 确定性寻径+进程名探测稳定(internal/modules/rufus/version/manager.go:21)。匹配规则:先精确 `rufus-<X.Y>p.exe`,同 release 无则退一步收精确名 `rufus-<X.Y>.exe`——**实证安装版与便携版字节级同哈希**,两形态同二进制(internal/modules/rufus/version/remote.go:117-138);天然排除 `_x86.exe`/`_arm64.exe` 架构变体与 `.exe.sig`(GPG 签名,不消费)。摘要:GitHub digest sha256 必检,缺 digest 不入列表(实测该仓库全量带,remote.go:176、192-196);布局闸=**MZ 魔数断言**替代 zip 布局自检(镜像错误页伪装 exe 的最低防线,internal/modules/rufus/version/downloader.go:44-56、manager.go:254-257)。
- **layout**: tree_prefix `rufus_`(`<root>/rufus_X.Y`,manager.go:23-24);anchor:`rufus.exe` 存在 + **播种 `rufus.ini`**——上游便携开关:exe 同目录存在该文件(哪怕空)即全部设置走 ini 不落注册表(src/rufus.c 实证);种子内容 `UpdateCheckInterval = -1` 永久关闭上游内置更新检查(托管版本管理接管,双更渠道必打架,src/net.c 实证);**文件已存在绝不改写**,两处播种(安装落位定锚 + 启动前兜底),仅对托管目录生效、外部配置从不触碰(internal/modules/rufus/instance/config.go:8-49;manager.go:26-29、261)。fallback:导入候选形态闸 `(?i)^rufus(-\d[\w.]*)?\.exe$`(.sig/_x86/_arm64/自造命名拒收,manager.go:54-56)。
- **process**: exe `rufus.exe`;args 空;**mutex `Global\Rufus`**(src/rufus.c:CreateMutexA(NULL,TRUE,"Global/"+APPLICATION_NAME),APPLICATION_NAME="Rufus";对象命名空间 "/" 与 "\" 等价,按内核路径规范用反斜杠,internal/modules/rufus/instance/probe_windows.go:16-19);window_class `#32770`(主界面是系统模态对话框类,顶层枚举天然覆盖,probe_windows.go:72-73);messenger **禁用**——上游第二实例弹"已在运行"系统模态错误框而非静默让位,信使路径有害无益,唤窗只能 Win32 直操作(SW_RESTORE+借权置前,instance.go:148-153、service.go:381-406、module.go:6-7)。进程名族匹配:托管定名 rufus.exe **或** `rufus-*.exe`(外部实例常以浏览器下载原名 rufus-4.15p.exe 运行;上游 cmdline hogger `rufus.com` 不在 .exe 族内天然排除,probe_windows.go:37-39、87-95)。
- **update**: stable_only——tag 恒两段式 `^v\d+\.\d+$`(v4.15 形),beta 预发布 tag(v4.5b1 形)与非规范 tag 在解析层整体丢弃,IsPre 字段仅记录不入判定(internal/modules/rufus/version/remote.go:46-49、173-186、199;check_update.go:23-38 跳 IsPre)。噪声:无;目录/显示规范成 vX.Y(remote.go:199)。
- **quirks**:
  - `elevate`——manifest requireAdministrator 同 bcu 家族:740 直拒不代弹 UAC,elevateHint 文案含"管理员"关键词(同锁 ElevateRestart 跨层契约,internal/modules/rufus/instance/close_windows.go:20-22、52-58、prober.go:23-31)。
  - 不做空闲退出:"用完即关窗"对话框应用,进程与窗口同生共死,空闲退出语义不成立(service.go:39-40)。
  - 无 WM_CLOSE 语义分叉:Quit 向自有 PID 全部顶层窗投 WM_CLOSE,2s 宽限强杀兜底(覆盖"写盘确认对话框挂住消息循环"罕见场,instance.go:26-29、92 附近)。
- **方言预估**: 2336 行非测试 Go。进不了 Spec 的:rufus.ini 播种"存在即不改写"的幂等策略与关更新器副作用、便携/安装版同哈希退化收装逻辑、进程名族匹配(`rufus-` 前缀+.exe 后缀)、MZ 魔数断言(单文件无 zip 可检的替代闸)。
- **特殊事实**: 磁盘级写入是数据销毁最高风险,启动盘制作全程在上游 GUI——纯托管决策明注(module.go:9-11);readyTimeout 15s(单文件拉起即弹主对话框,service.go:26);唯一"两形态资产字节级同哈希"的资产学事实(remote.go:118-121)。

---

## rustdesk · RustDesk 跨公网远程桌面

- **source**: `Github{owner:"rustdesk", name:"rustdesk"}` — internal/modules/rustdesk/version/remote.go:24-25;API 四镜像族(remote.go:39-44,per_page=60 单档)。
- **asset**: **双通道双形态**:
  - 主通道 Portable = **单个自解压 exe(rust-portable packer,无 zip)**——下载落盘即安装,无解压布局自检环节;完整性=官方 digest + 字节数 + MZ 魔数三重兜底(internal/modules/rustdesk/version/models.go:5-7、manager.go:198)。匹配:先精确 `rustdesk-<X.Y.Z>-x86_64.exe`,退 fuzzy:`-x86_64.exe` 结尾+含版本+排 sciter/aarch64(remote.go:126-146);digest 缺失不入列表(remote.go:116-124、229-232)。
  - 附属通道 Msi(`rustdesk-<X.Y.Z>-x86_64.msi`,WiX perMachine,真机实证与便携成对发布):同 digest 纪律;**上游未带 msi 只置空该版本四字段,不影响版本入列**(remote.go:148-175、246-252;models.go:37-42)。
- **layout**: tree_prefix `rustdesk_`+版本号(显示规范成 vX.Y.Z——**上游 tag 无 v 前缀**,Version 加 v、Tag 留原值拼下载 URL,remote.go:46-48、234-237;manager.go:23、35 dirNameRe);anchor:**无 zip anchor 可言**——packer 外层落盘即全部,`exeName="rustdesk.exe"`(恰与内层条目同名,manager.go:22);**提取目录由内层条目名派生 `%LOCALAPPDATA%\rustdesk`**(libs/portable 源码实证 app_dir_name=内层条目名小写,probe_windows.go:28-29)。fallback:`rustdesk_imported-<sha256前12hex>`(历史时间戳兼容,imported 仅迁 exe,配置恒在 %APPDATA% 不受导入影响,manager.go:29-34;service.go:419)。
- **process**: exe 相对落位根 `rustdesk.exe`(packer 外层);args 空;window_class 无、window_title_like 无——**多会话每窗**:远控窗口每会话一窗,唤回=按自有 PID 集合唤**全部**可聚焦窗(等价托盘双击,绝不只唤首窗)(instance/focus_windows.go:9-24);mutex **无**(实例判据不是互斥体,见下);messenger 无——驻托盘无窗可唤时**派生第二个托管实例开新窗**(同一 Job,spawned-new 语义,internal/modules/rustdesk/service.go:513-521)。
  - **进程模型是最大方言**:被 Start 的是 packer 外层,解压(~25MB)并 spawn 内层后**立即退出不 wait**——cmd.Wait 返回不代表应用结束;生命周期锚点换成"**提取目录内自有进程树(父 PID 闭包)是否存活**":身份=镜像路径前缀判别(`%LOCALAPPDATA%\rustdesk\` ∪ 注册表安装目录,小写前缀,QueryFullProcessImageNameW 失败一律跳过——宁漏报不误判),归属=BFS 父链闭包 ancestors→子代(probe_windows.go:59-122、149-191、instance.go:74-83);startGrace 60s 首启解压容忍、earlyFailWait 3s、监督轮询 250/400ms(instance.go:24-37)。**安装版服务侧不受管辖**:SYSTEM 服务镜像路径在非提权 OpenProcess 不可读,权限层天然关住服务误判(probe_windows.go:59-63)。
- **update**: **未接 UpdateChecker**——rustdesk/module.go 无 CheckUpdate 方法,version 包亦无(grep 全模块无命中;与家族"托管模块第一天挂雷达"的 softver 教训纪律不一致,如实记录)。列表层含 IsPre 标记但无稳定通道过滤函数。版本串噪声:**tag 无 v 前缀**(1.4.9 形),显示/目录统一补 v(remote.go:46-48、235-237);注册表 DisplayVersion 四段"版本.构建修订号"(1.4.9.29722256),前三段才是发布版本(normalizeDisplayVersion,installed_windows.go:22-23、64、installed 版规范化见 models.go:59)。
- **quirks**:
  - `external_instances` + 双形态纳管:便携=隔离目录全托管(JobObject 联动);安装版=MSI 系统安装,Hanxi 只"取包校验→`msiexec.exe /i <msi>` 前台交互向导(30 分钟上限,UAC 由 Installer 自弹不可代答)→注册表探测核验"——**Windows 服务不归 Hanxi 管辖**(无人值守被控正是其价值),退出仅终止客户端进程树、服务不受影响,卸载引导至系统设置不代执行(version/models.go:9-12、manager.go:336-338、454-485;service.go:40-44、684-695;RustDeskView.vue:81)。
  - `single_instance` 反事实:**无单实例锁**,同机可并跑多实例(便携+安装版客户端),归属全由目录前缀裁决;退出=JobObject Terminate 整树,**无优雅通道**(WM_CLOSE 只会再藏窗、无 --quit CLI,进行中的远程会话被切断是预期语义,instance.go:338-341、391-400)。
  - 数据目录 `%APPDATA%\RustDesk` 不改道(portable 默认行为,与安装位置无关;OpenConfigDir 只读直达,service.go:35-36、455-462;ImportLocal 说明 service.go:419)。
  - 桌面快捷方式 RPC CreateDesktopShortcut(service.go:670-681)。
- **方言预估**: 3023 行非测试 Go(九模块最长)+ 前端 RustDeskView.vue **721 行**(MODULES.md:80 口径)。**这是 D9/D1 双高危模块**:
  - 进不了 Spec 的:packer 外层秒退→进程树闭包监督机(整个 engine 是手写状态机,不用 supervisor 内核,instance.go 全 566 行)、安装版注册表探测+双键位裁决(HKLM Uninstall 下 GUID 键+遗留产品名键两键并存,GUID 键无 InstallLocation,按"exe 真实存在"裁决,installed_windows.go:15-27、32-75)、msiexec 向导编排与 installExitError 语义、唤全部窗语义。
  - **重配置方言(前端)**:页面含双通道版本表(便携/安装独立进度 map kind 分流)、形态徽标、外部实例指引、安装版卸载引导等大量领域文案——但**信号服务器(rendezvous/relay)配置、永久密码、设备 ID 均不在 Hanxi 侧实现**:明文记载"连接发起、永久密码设置与自建服务器配置均在 RustDesk 自有窗口操作"(service.go:46-48)。页面 721 行的重头在版本双通道 UX,不在配置表单。
- **特殊事实**: 端口 TCP 21116/21117、AGPL-3.0、与 SubnetDesk **协议互不兼容**(ID+中继 vs 子网+账密,"组合"≠互操作,页面文案如实说明)——跨模块耦合事实,Spec 无字段可载(module.go:7-16);便携版不装服务→被控仅进程存活期可达、锁屏/安全桌面受限(module.go:15-16);readyTimeout 45s 只是 RPC 礼貌上限,超时≠失败、状态经事件自纠(service.go:27-31)。

---

## subnetdesk · SubnetDesk 局域网远程桌面

- **source**: `Github{owner:"zibo-chen", name:"SubnetDesk"}` — internal/modules/subnetdesk/version/remote.go:21(与 rustdesk 的实质差异即此;RustDesk 的独立 LAN fork,移除公网设备 ID/rendezvous/中继/云账户路径,internal/modules/subnetdesk/module.go:7-9)。镜像族/API 结构逐字同 rustdesk(diff 验证:仅 owner/name/类型名/资产前缀/tag 正则)。
- **asset**: 同 rustdesk 谱 Portable(packer 单 exe)+ Msi 附属双通道。匹配:精确 `subnetdesk-<X.Y.Z>-x86_64.exe`/fuzzy 排 sciter/aarch64(internal/modules/subnetdesk/version/remote.go:126-146);MSI `subnetdesk-<X.Y.Z>-x86_64.msi`(上游 fork 保留 RustDesk 完整 msi 工程,remote.go:148-150 注释)。摘要:GitHub digest sha256 同纪律。
- **layout**: tree_prefix `subnetdesk_`(manager.go:23);packer 外层落盘定名 `subnetdesk.exe`(manager.go:22);**提取目录 `%LOCALAPPDATA%\subnetdesk`**(内层条目被上游 flutter-build.yml **改名 SubnetDesk.exe**,app_dir_name 取内层条目名小写——这是与 rustdesk 的 layout 关键差异:rustdesk 内外同名靠目录裁决,subnetdesk 内外异名,probe_windows.go:21-31 注释+diff);anchor/fallback 同 rustdesk(imported 哈希兜底 dirNameRe,manager.go:34)。
- **process**: exe `subnetdesk.exe`;args 空;进程名初筛**双名 EqualFold**:`SubnetDesk.exe`(内层/安装版主程序)∪ `subnetdesk.exe`(外层 packer 定名)——rustdesk 只有单名,subnetdesk 因内外改名必须族收(probe_windows.go:27-29 与 diff@scanInstanceProcs);window 唤回/多会话语义、父链闭包、JobObject 强杀、无优雅通道——逐字同 rustdesk(instance.go 566 行两模块同谱,Start 亦裸 exec.Command 不用 supervisor 内核,internal/modules/subnetdesk/instance/instance.go:119-144);mutex 无;messenger 无(驻托盘→spawned-new,service.go:489 同形)。
- **update**: **同样未接 UpdateChecker**(grep 全模块无 CheckUpdate,grep 已证)。版本串噪声**与 rustdesk 相反**:SubnetDesk 上游 tag **自带 v 前缀**(vX.Y.Z),Version 直接采用、无 Tag 双字段(internal/modules/subnetdesk/version/remote.go:46-48、234 注释+diff@parseReleasesBody;models.go:26-27);nightly 为 prerelease+非 semver 双重排除(remote.go:47 注)。注册表 DisplayVersion 四段截前三段同谱(installed_windows.go:22-23)。
- **quirks**:
  - 与 rustdesk 全部同源:external 双形态纳管、msiexec 向导(30 分钟,manager.go:335-337)、服务侧不管辖、退出仅客户端树、卸载引导系统设置、桌面快捷方式(service.go:673-683)、数据目录 `%APPDATA%\SubnetDesk`(与 RustDesk 相互独立,service.go:35-36)、**无优雅通道、每会话一窗唤全部**(probe/focus 同 diff)。
  - 端口 **TCP 21118**、mDNS 发现、账密 Argon2id;与 rustdesk 端口/配置目录互不冲突可同机并行(module.go:4-14)。
- **方言预估**: 3015 行非测试 Go + 前端 SubnetDeskView.vue **731 行**(MODULES.md:80)。**刻意保持独立孪生**:"与 RustDeskView 同源孪生(LAN fork),刻意保持独立:文案/端口/配置目录不同,不合并"(SubnetDeskView.vue:4)——百工侧若做 Spec 复用,这 6000 行 Go+1452 行 Vue 是最大的一份重复-但-有实差的方言。进不了 Spec 的:同 rustdesk 全清单,另加"内层改名"导致的进程名族匹配、tag 有 v/无 v 的方向相反细节。
- **特殊事实**: D9 决策面对象即 rustdesk+subnetdesk 两页(721+731 行 Vue;MODULES.md:79-80 记"信号服务器配置/端口设置保留还是收为配置文件跳转"待裁)——但 Go 侧侦查显示:**信号服务器/密码配置从未在 Hanxi 侧实现**(service.go 明文在自有窗口操作),Vue 重头是版本双通道 UX;两模块 service 面各 21 个导出方法逐一对应(ListReleases/DownloadVersion/InstallVersion/SetActiveVersion(form)/ImportLocal/OpenUninstallSettings/CreateDesktopShortcut…,grep 已核),差异全部收敛在:owner/repo、资产前缀、exe 定名与内外名、tag 有无 v、dataDir 名、端口文案——**Spec 化可行性远高于表面行数**,重的是 packer 进程树机而非配置方言。

---

## ddnsgo · ddns-go 动态域名解析

- **source**: `Github{owner:"jeessy2", name:"ddns-go"}` — internal/modules/ddnsgo/version/remote.go:25-26;API 四镜像族(remote.go:58-63);per_page 首页 40/降级 10(60 条实测 3.8MB 距 8MiB 上限余量仅 2.2×,长公告即可越限被静默截断——readCapped 截断识别同 dbx 谱,remote.go:29-35、40-52)。
- **asset**: PortableZip。命名形 `ddns-go_<X.Y.Z>_windows_x86_64.zip`(**tag 带 v、资产名不带**):常量后缀 `_windows_x86_64.zip`(remote.go:171-174),先精确 `ddns-go_<ver>+suffix`,退 fuzzy 后缀+含版本(remote.go:176-189);天然排除 linux/darwin .tar.gz、arm64/i386 与 .msi。摘要:GitHub digest 必检,缺则不入列表(实测 v6.16.11~v6.17.6 连续 10 版全资产带,remote.go:245-249);下载校验收口 artifact.Fetch 流式+落盘双核。
- **layout**: tree_prefix `ddnsgo_`(manager.go:25-27);anchor:`ddns-go.exe` 存在非空(官方 zip 恒含;manager.go:263-267、23);zip 平铺单 exe,导入亦仅搬 exe(manager.go:342-377);fallback:imported 兜底同族(dirNameRe 形状)。
- **process**: exe `ddns-go.exe`;**args `["-l", "127.0.0.1:<port>"]`**——回环绑定,面板不外露局域网(instance.go:200、87);**env `DDNS_GO_DAEMON=1`**——上游 main.go 实证后门:跳过 kardianos/service 状态检测直跑 run();用户曾 `-s install` 装过同名 Windows 服务的话,裸启动 exe 会被劫持进 SCM 路径立即失败退出,注入后此雷区对托管启动免疫(instance.go:26-32、201);**HideWindow=true**——ddns-go 是控制台子系统程序,内核注 CREATE_NO_WINDOW 不闪黑窗(instance.go:195-202);window_class/window_title_like 无、mutex **无**(无单实例锁,进程名唯一稳定标识,flclash 同款策略,probe_windows.go:19-21);messenger 无;**就绪判据=TCP 端口拨测非进程存活**——端口绑定失败的进程会存活一分钟才退出(上游特性),Inspect 经 400ms 拨测收口端口语义(instance.go:40-42、probe_port.go:9-19)。
- **update**: stable_plus_pre 存储、stable_only 判定:tag `^v\d+\.\d+\.\d+$` 过滤 beta/nightly 非规范 tag,IsPre 入列表展示,CheckUpdate 跳 IsPre 取首稳定条(remote.go:65-66、238、254;check_update.go:23-38)。噪声:无。
- **quirks**:
  - **内嵌控制台(D1 面)**:管理界面经 **Wails 子 Webview 窗口**直达上游原生页面(独立顶层窗而非 iframe——上游会话 Cookie 无 SameSite 属性按 Lax 处理,跨站 iframe 登录态必坏,实测上游页无 frame 豁免设计,module.go:5-8);固定窗名 `ddnsgo-console`、1120×820(min 760×520)(service.go:37-43);**关窗语义=隐藏复用**(Cancel+Hide,保留 WebView2 会话 Cookie 免重复登录;旧"误关子窗牵连退出"顾虑已证伪)(service.go:552-560、577-597);URL=`http://<listenAddr>/`;external 态面板候选:设定端口优先、上游默认 9876 兜底拨测(service.go:538-549);监听地址变化经 SetURL 导航(service.go:549-574)。
  - `external_instances`——外部自启/服务形态实例识别,5s 轮询(service.go:35、store 投影;State 词表含 external,instance.go:54-63)。
  - **配置写静默期护栏**:上游 SaveConfig 为裸 os.WriteFile(非原子 tmp+rename),强杀撞上 webui 保存会**截毁用户配置文件**——Quit 前观察 mtime,距今 <1.5s 视为"正在写",推迟终止直至静默或 5s 上限(quitGrace 8s 覆盖之);Stop(0) 不等(退出通道必须限时返回)(instance.go:44-52、212-224、241-276)。
  - 上游无退出信令:quitHook 静默毕固定回执 errNoGracefulExit → 内核直接 JobObject 终止(instance.go:50-52、214)。
  - 配置无缝接管:恒用上游约定路径 `%USERPROFILE%\.ddns_go_config.yaml`,与用户自行运行的实例共享同一份配置、导入仅迁 exe(module.go:9-10;instance.go:34-36、284-290;service.go:419 同理)。
  - 端口账本:默认 9876(与上游 -l 默认一致,接管既有习惯),可设 1024~65535 下次启动生效;运行中实例不变(service.go:649-662;store.go:10-16)。
  - 环形日志 1000 行(事件 ddnsgo:instance-log,内存缓冲上界投影,instance.go:20-23、65-76)。
- **方言预估**: 2566 行非测试 Go + DdnsGoView.vue 234 行。进不了 Spec 的:DDNS_GO_DAEMON 服务劫持雷区后门、就绪=端口拨测(进程存活≠就绪的反例)、配置写静默期 mtime 观察机、子 Webview 窗隐藏复用/SetURL 导航生命周期——**内嵌控制台整层是 D1 决策对象**(MODULES.md:79 预裁:ddns-go/flclash 的"内嵌 Web 控制台"→改"唤起原生窗口/系统浏览器",同 D1 逻辑)。
- **特殊事实**: 九模块中唯一"控制台子系统程序需 HideWindow"的托管对象;唯一有**上游 SCM 服务形态共存风险**的(同名服务 ddns-go 可劫持裸启动);端口占用预检独立于 external 判定(端口被非 ddns-go 程序占用→failPortOccupied 专属文案,instance.go:183-188、466-471)。

---

## fileshare · 局域网文件快传

- **source**: `None` —— **hanxi 有此模块,但它不是外部工具托管对象**:自建 HTTP 文件/文本快传站,后端 http.Server 在 ShareConfig 指定端口监听,前端页面 `go:embed` 打进二进制(internal/modules/fileshare/module.go:1-3;web/embed.go:1-10)。无版本管理、无远程列表、无下载/校验/解包链(模块内不存在 version/ instance/ 子包,ls 实证)。
- **asset**: 不适用(无资产概念)。
- **layout**: 不适用(无落位)。
- **process**: 无外部进程;进程内 Server 生命周期=页面手动启停+OnDestroy 兜底 StopServer 防模块停用后端口仍被 Hanxi 占用(module.go:63-66、76-79;service.go:123-222)。路由面固定:`/assets/` 静态、`/` 入口、`/api/{login,config,list,download,open,upload,drop,stats}`(server.go:146-155)。配置默认:端口 80、共享目录 `~/Downloads`(不存在则家目录)、允许上传/投递/自动存随手记、口令空=免密(models.go:8-19;service.go:20-22、38-56)。口令门禁:会话 Cookie 由访问口令 HMAC 派生(无服务端会话表),HttpOnly+SameSite=Lax、30 天;免密模式登录端点明确 400 拒(server.go 头注;auth.go:3-3、18-35、39-48)。
- **update**: 不适用(无上游)。
- **quirks**:
  - 已知坑:**默认端口 80 属特权低位口,Windows 上常被 IIS/http.sys 占住**,占用排查与释放常需管理员——首启失败请改 8080 类高位口(models.go:5-8)。
  - HTTP 处理与投递回调**不走统一调用门**(非 service 方法面,auth 门禁自担;module.go:29-31、service.go:28-30 注释)。
  - 投递文本可自动存随手记(AutoSaveToMemo 钩子 SetMemoHook 由装配根布线,service.go:73-77;models.go:16)。
  - 优雅停机 3s 上限防半途上传拖住卸载(server.go:31-33)。
- **方言预估**: 1666 行非测试 Go——百工侧对应物是 axum 静态+上传的自建服务(PLAN.md:44 口径),**不是 bg-modules Spec 形状**,无一行进 Spec。
- **特殊事实**: 本节存在的意义是把"文件快传不是托管模块"钉成事实,防止后续误按 Spec 模板硬套;若百工仍要做,它是 HostedConsole/内建服务类,与 webapp(D1)同层决策。

---

## 横向观察(波 0 收口注记)

1. **GitHub Releases 家族样板高度同构**:dbx/gonavi/bcu/rufus/rustdesk/subnetdesk/ddnsgo 七枚共享同一组 API 镜像前缀(api.github.com + ghfast/gh-proxy/ghproxy.net)与同一组下载镜像前缀(ghfast/gh-proxy/mirror.ghproxy),摘要统一 GitHub `digest:"sha256:<hex>"`、统一"缺 digest 宁拒不猜",缓存统一 10min TTL + 失败降级旧缓存。**Spec 的 Github 源字段只需 owner/name + 资产 glob + tag 形状**,样板逻辑(镜像回退/限流缓存)应沉到内核,不算模块方言。
2. **D9 决策面(rustdesk/subnetdesk 重配置方言)——侦查修正预期**:两模块 Go 各 ~3000 行、Vue 各 721/731 行,表面是波 2 最重方言;但信号服务器/永久密码/设备 ID **从未在 Hanxi 侧实现**(internal/modules/rustdesk/service.go:46-48 明文"均在 RustDesk 自有窗口操作"),Vue 重头实为"便携+安装版双通道版本表 UX"。真正的重方言在:①packer 外层秒退→**进程树父链闭包**生命周期机(两模块 instance.go 各 566 行,唯一不用 supervisor 内核的托管引擎);②安装版 MSI 通道(msiexec 交互向导 + HKLM 注册表探测 + 服务侧豁免管辖 + 卸载引导);③每会话一窗唤全部窗语义。两孪生间可泛化度极高(diff 实测 remote.go 仅 6 处实质差异),**真正的 D9 问题是"双通道形态(installed)要不要进 Spec",不是"配置页保不保"**——配置页本就只在原生窗。
3. **D1 面(ddnsgo 内嵌控制台)**:唯一"托管工具 + Hanxi 内嵌 Webview 子窗"混合形态;iframe 方案已被 SameSite=Lax 实证否决(module.go:5-8),子窗隐藏复用保 Cookie 是为"免重复登录"这一条动机存在(service.go:552-557)。若 D1 按 MODULES.md:79 预裁"改唤起原生窗口/系统浏览器",整个 consoleWindow/externalConsoleCandidates/SetURL 方言(~150 行 service 层)可整体删除——这是决策收益最大的一处;rustdesk/subnetdesk/flclash 无同层依赖。
4. **提权三重契约(740 家族)**:bcu/rammap/rufus 载荷 manifest 恒 requireAdministrator——CreateProcessW 直拒 740 且系统**不代弹 UAC**,指引文案必须含"管理员"关键词(前端 ElevateRestart 一键通道的跨层契约,三处同文:internal/modules/bcu/instance/close_windows.go:29-34、rammap close_windows.go:54-60、rufus close_windows.go:52-58)。Spec 只需一个 `elevate: true` 事实,文案关键词契约是宿主侧的事。
5. **接力启动器/自解压 exe 反锚定谱**:bcu(外层 bootstrapper ~20ms 自退)与 rustdesk/subnetdesk(packer spawn 内层后**立即退出不 wait**,cmd.Wait 返回不代表应用结束)同踩"外层进程生死≠应用生死"雷(TROUBLESHOOTING #24 家族记录)。Spec 侧对应字段是 `anchor: win-x64/BCUninstaller.exe`(bcu 有解:直启内层)+ **对 packer 形态无解**——rustdesk 谱必须带"进程树闭包"引擎方言,任何假设"Spawn 的 PID 即实例"的 Spec 布局都会误判 external。
6. **信使三分天下**:WM_COPYDATA 插件转发(dbx,tauri single-instance)/ 裸进程二次拉起 SetForegroundWindow(bcu,上游自实现)/ **禁信使**(rufus 第二实例弹模态错误框、gonavi 无单实例直接多开、rustdesk 谱托盘态改派新实例)。Spec 的 messenger 字段必须允许"无信使,唤窗=EnumWindows 直操作"为第一形态,勿把 dbx 形制当默认。
7. **版本形状噪声全谱**:tag 带 v(dbx/gonavi/ddnsgo/subnetdesk)vs 不带 v(rustdesk);两段式 tag+四段式资产版本(bcu 以资产名为准+按段前缀对位)、两段式 tag 纯稳定(rufus ^v\d+\.\d+$)、日期令牌 Last-Modified(rammap,唯一无 versioncmp 可用者——字典序即序)、dev-latest 滚动通道与稳定版资产同名(gonavi 必过 prerelease 闸)。转 glob/semver 时**每一枚都要单独过一遍 tag 形状**,不存在通用正则。
8. **fileshare 是形状外样本**:自建能力非托管模块,无 Spec 落点——列出是为划界:百工 bg-modules Spec 的适用范围 = "hanxi 从外部上游取二进制并托管其进程"的模块,内建 HTTP 服务归内建能力层。
