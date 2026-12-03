# 托管模块 Spec 事实草案 A(波 0 · hanxi 侧)

- 数据源 = hanxi 2026-12-03 实测(源码逐文件核对,行号以当日工作区为准)
- 用途：模块来源、资产与协议研究材料；百工Spec当前不覆盖所有形态，必须按MODULES/DECISIONS批准范围、当前源码与任务卡核对，不能直接照抄或当已实现。
- 纪律 = 带出处、未知不猜。出处格式 `internal/modules/<id>/<file>.go:<行>`(相对 hanxi 仓根);共享内核事实标 `packages/go/...` 或 `internal/platform/...`
- 方言行数 = 该模块非测试 Go 代码 wc -l 总数(2026-12-03 实测)

> 业务全集与分类以[MODULES.md](MODULES.md)为准；实际能力边界见[BASELINE.md](BASELINE.md)。本文历史事实、协议摘要和工作量判断均需逐项复核。

---

## everything · Everything 搜索

- **source**: `Site{feed_url: "https://www.voidtools.com/downloads/", manifest_url: "https://www.voidtools.com/Everything-%s.sha256"}`
  - 站点基址与资产模板:`siteBase`/`downloadsPageURL`/`assetURLFormat`/`shaURLFormat` — everything/version/remote.go:24-27
  - 非 GitHub 形态:官网下载页 HTML 逐通道区块解析,资产 URL 由版本串拼模板得来 — everything/version/manager.go:46-50(包注释)
- **asset**: PortableZip,匹配规则(原 regex 照抄,百工侧转 glob 需注明 `Everything-*.x64.zip`):
  - 区块标题 `sectionTitleRe = <h2[^>]*id="dl[^"]*"[^>]*>Download Everything ([^<]+)</h2>` — everything/version/remote.go:37
  - 版本形状 `plainVersionRe = ^[0-9][0-9a-zA-Z.]+$` — everything/version/remote.go:38
  - 资产 href `assetHrefRe = href="/(Everything-[0-9][^"]*)"` — everything/version/remote.go:40-42
  - sha256 清单行 `shaEntryRe = (?m)^([0-9a-f]{64})\s+\*?([^\s]+)\s*$`,按精确资产名 `Everything-<ver>.x64.zip` 取哈希 — everything/version/remote.go:39,223-224,229-237
  - 内置快照兜底(官网不可达时,Stale=true) — everything/version/remote.go:45-56
- **layout**:
  - tree_prefix = `everything`,目录令牌保留 `v` 前缀(`everything_v1.4.1.1032`;`dirPrefix = "everything" + "_" + "v"`) — everything/version/manager.go:23-29
  - anchor = 平铺根内 `Everything.exe` 存在且非空;**大小写双候选** `exeCandidates = ["Everything.exe","everything.exe"]`(1.4 小写/1.5 大写实测) — everything/version/manager.go:34-36,363-387
  - fallback = `versionFromToken` 严格拒收无 v 前缀目录与 `everything_vimported-*` 兜底目录 — everything/version/manager.go:350-361
- **process**:
  - exe = `Everything.exe`(相对落位根,实际以磁盘条目名还原大小写) — everything/instance/probe_windows.go:21-22;everything/version/manager.go:367(锚点返回实名)
  - args = background 模式 `["-startup"]`,window 模式无参 — everything/instance/instance.go:55,145,164,169
  - window_class = 托盘通知窗 `EVERYTHING_TASKBAR_NOTIFICATION`(主判据,ES.exe 同一 IPC 通道) + 搜索主窗 `EVERYTHING`(空闲豁免) — everything/instance/prober.go:9-15
  - mutex = `EVERYTHING`(默认命名实例;`-instance` 定制实例不适用) — everything/instance/prober.go:17-19
  - messenger = **无参二次拉起**(单实例协议唤窗) + **CLI `-quit`**(优雅退出信使,注册为内核 QuitHook) — everything/instance/instance.go:12-14,132-137;everything/instance/messenger.go:9-42
  - 附加组件(非托管实例):内嵌搜索 CLI `es.exe` v1.1.0.37,独立下载自 `https://www.voidtools.com/ES-1.1.0.37.x64.zip`,放 `dataDir/everything/es/` 不进版本树 — everything/search/es.go:1-5,26-30,52-55
- **update**: stable_only(通道字段是 `Channel == "stable"`,上游无 IsPre;beta 条目如 `1.5.0.1422b` 带尾字母后缀) — everything/version/check_update.go:16-24,34;everything/version/remote.go:124-127,47-56
- **quirks**:
  - `data_relocate` 不适用;但 **PreStart 播种**:启动前改写版本目录内 `Everything.ini` 的 `show_tray_icon=0`(隐藏托盘,失败不阻断) — everything/config.go:8-20;everything/service.go:231,287
  - `single_instance_global`:否,会话级 — everything/instance/prober.go:17
  - `external_instances`:有,探针 `FindInstance` 按进程名补 PID/路径,external 分档退出走 externalquit(-quit 信使复用探针实测路径) — everything/instance/probe_windows.go:28-32,69;everything/instance/messenger.go:44-46;everything/service.go:306
  - `no_kill_on_exit` 可选:followOnExit 开关 → Detached 解除 Job 联动 — everything/instance/instance.go:22-25,85-86
  - 空闲自动退出巡检存在(搜索窗在场豁免) — everything/service.go:164;everything/instance/prober.go:27
- **方言预估**: 2941 行(非测试)。进不了 Spec 的:官网下载页 HTML 槽位解析(remote.go 整个解析层)、ES.exe 内嵌搜索组件、Everything.ini 播种、AssetNote 平台矩阵两处偏离 hostfeed 的判型(仅 Windows 族+词表判型)— everything/version/remote.go:143-184。
- **特殊事实**: ①beta 版本号带尾字母(`1.5.0.1422b`)且四段号,版本比较要按家族口径;②目录令牌 `v` 前缀与裸版本展示双向转换是历史布局约束 — everything/version/manager.go:24-25,350-355;③信使刻意不 Wait、不进 Job(勿"好心"改) — everything/instance/messenger.go:13-18;④sha256 清单每版本一份、HEAD 补 Size/Published,任一失败只降级字段不整体失败 — everything/version/remote.go:197-227。

---

## quicklook · QuickLook

- **source**: `Github{owner: "QL-Win", name: "QuickLook"}` — quicklook/version/remote.go:24-26
  - GitHub API 镜像回退链 `api.github.com → ghfast.top → gh-proxy.com → ghproxy.net` — quicklook/version/remote.go:38-44
- **asset**: PortableZip,精确小写比对 `quicklook-<ver>.zip`(同名并列 .7z/.appx/.exe/.msi 全排除),兜底宽松 `*.zip ∧ contains("quicklook-<ver>")` — quicklook/version/remote.go:117-135
  - 官方摘要=GitHub API `digest` 字段(`sha256:` 前缀剥离);缺 digest 的 release 不入列表(实测 4.1.0 起才有) — quicklook/version/remote.go:31-32,189-194
- **layout**:
  - tree_prefix = `quicklook_`(正规 `quicklook_4.5.0`;导入兜底 `imported-<sha256前12hex>` 或历史时间戳形 — `importedDirRe = ^imported-(?:[0-9a-f]{12}|\d{8}-\d{6})$`) — quicklook/version/manager.go:27-31,39-41
  - anchor = **三件套**:根内 `QuickLook.exe` 非空 + `portable.lock`(官方便携标记,配置随 exe)+ `QuickLook.Native64.dll`(原生 helper 哨兵) — quicklook/version/manager.go:22-25,518-528
  - fallback = 导入残缺包时补写 `portable.lock` 强制便携语义 — quicklook/version/manager.go:402
- **process**:
  - exe = `QuickLook.exe`,无参启动 — quicklook/version/manager.go:23;quicklook/instance/instance.go:125
  - window_class / window_title_like = 无(纯托盘应用,无设置窗唤回契约,前端提示条指引托盘左键) — quicklook/module.go:11-13
  - mutex = `QuickLook.App.Mutex`(会话级,非 Global) — quicklook/instance/probe_windows.go:11-14
  - messenger = **NamedPipe**:`\\.\pipe\QuickLook.App.Pipe.<用户SID>`,行消息 `"Quit"` / `"Reload"`(与上游 PipeMessages 逐字对齐) — quicklook/instance/pipes_windows.go:13-15,21-27;quicklook/instance/instance.go:28-33
  - 优雅退出宽限 3s 后强杀兜底;低级键盘钩子随进程终止自动摘除 — quicklook/instance/instance.go:24-26;quicklook/module.go:14-16
- **update**: stable_only(IsPre 过滤;滚动预发布 tag `"latest"`、四段 `0.3.6.1`、带 v 旧标签被 tag 规则 `plainSemverTag = ^\d+\.\d+\.\d+$` 天然挡掉,tag 无 v 前缀,版本展示保持裸号) — quicklook/version/remote.go:46-49,180-182,196;quicklook/version/check_update.go:23-24,34
- **quirks**:
  - `no_kill_on_exit`:followOnExit **默认关闭**(Detached 独立常驻,贴合开机常驻本性) — quicklook/module.go:17-18;quicklook/service.go:441,552
  - `external_instances`:有(托盘应用外部自启感知) — quicklook/instance/instance.go:21
  - 许可:GPL-3.0 纯托管不链接 — quicklook/module.go:19-20
- **方言预估**: 2363 行(非测试)。进不了 Spec 的:**解包链是 bespoke `extractAll`,刻意不委托内核 UnpackZip(ADR-0003 单家特例)**——上游官方 zip ①目录条目以反斜杠结尾(内核会把目录当 0 字节文件落、后续整包拒收)②`QuickLook.Plugin\runtimes\<rid>\lib\<tfm>\*.dll` 深树越 MAX_PATH,必须走 `\\?\` 长路径 — quicklook/version/manager.go:47-60;quicklook/version/longpath_windows.go
- **特殊事实**: 便携 zip 约 117MB(fetchBudget 10min 口径) — quicklook/version/manager.go:32-33;命名管道名含 SID,Spec 的 NamedPipe 信道要支持"前缀+当前用户SID"组装形态 — quicklook/instance/pipes_windows.go:21-27。

---

## keyviz · Keyviz

- **source**: `Github{owner: "mulaRahul", name: "keyviz"}` — keyviz/version/remote.go:24-26(API 镜像链同款 — remote.go:38-44)
- **asset**: 形态 **Msi(但不落安装,管理提取)**:精确名 `keyviz_<ver>_windows.msi`(发布 workflow 定制命名,无 tauri 默认 `_x64_en-US` 后缀;排除 macos.dmg/linux.deb/rpm),兜底 `*_windows.msi ∧ contains("_<ver>_")` — keyviz/version/remote.go:116-135
  - tag 形状 `plainSemverTag = ^v\d+\.\d+\.\d+$`(**带 v 前缀**;v2.0.0a 系列预发布天然拒收) — keyviz/version/remote.go:46-48
  - 上游 v2 正式版线**无便携 zip**(唯一 zip 停在两年前预发布) — keyviz/module.go:8-9;keyviz/version/remote.go:117-118
- **layout**:
  - tree_prefix = `keyviz_`(`keyviz_2.1.1`;导入兜底 imported- 同款正则) — keyviz/version/manager.go:27-31,46-48
  - anchor = 提取产物单 exe `keyviz.exe`;**收割方式**:payload 目录靠 `findPayloadDir` 在管理映像内搜索,**不硬编码 `PFiles\keyviz` 层级**(吸收布局漂移);映像根部自动复制的源 msi 副本随 stage 丢弃 — keyviz/version/manager.go:24-26,387-418
  - fallback = 模块侧账本 `msi-extract.json` 记提取细节(内核 Meta 无自由字段,Source 只有 remote|imported 两值不加第三枚举) — keyviz/version/manager.go:32-38,294
- **process**:
  - exe = `keyviz.exe`,生产恒无参 — keyviz/version/manager.go:26;keyviz/instance/instance.go:86-89,129
  - window_class / window_title_like = 无(设置入口只有托盘菜单左键,上游单实例回调是空函数,唤窗契约不存在) — keyviz/module.go:11-13
  - mutex = `org.keyviz-sim`(tauri-plugin-single-instance 命名规则 identifier+`-sim`) — keyviz/instance/probe_windows.go:11-16
  - messenger = **无**:退出只有上游托盘回调 process::exit(0),无任何外部优雅通道;对单实例消息窗(-siw)投 WM_CLOSE 是净损害;退出即强杀(store.json 修改即节流写盘,不丢设置) — keyviz/module.go:13-14;keyviz/instance/prober.go:23
- **update**: stable_only(IsPre 过滤 + tag 形状双闸) — keyviz/version/check_update.go:23-24,34;keyviz/version/remote.go:181-182
- **quirks**:
  - `external_instances`:有 — keyviz/module.go:71(OnInit 感知轮询)
  - `no_kill_on_exit`:followOnExit 开关,默认 false;导入仅迁移 exe — keyviz/service.go:433,492,531;keyviz/service.go:338
  - 用户数据 `%APPDATA%\org.keyviz` 不被 Hanxi 读写(不受导入影响) — keyviz/module.go:16;keyviz/service.go:338
- **方言预估**: 2150 行(非测试)。进不了 Spec 的:**MSI 管理提取执行链**(`msiexec /a <msi> /qn TARGETDIR=<stage>` 定形五元组 argv 注入防护 + Installer 服务落盘防御轮询 10s/200ms + 提取不可中途强杀) — keyviz/version/manager.go:54-68,444-459;keyviz/module.go:9-10
- **特殊事实**: asset 形态声明 Msi 但**终产物是裸 exe**——Spec 需要"提取式安装"(extract-from-MSI)这一独立动作型,不是简单 PortableZip 也不是装完即走;真机实证锚点路径 `PFiles\keyviz\keyviz.exe` 官方 digest 一致 — keyviz/version/manager.go:66-67。

---

## eartrumpet · EarTrumpet

- **source**: `Site{manifest_url: "https://install.eartrumpet.app/master/EarTrumpet.Package.appinstaller"}`(官方自托管直装渠道,appinstaller XML 频道) — eartrumpet/remote.go:14-16
  - GitHub Releases 停更 1.3.2.0 且无任何资产、无官方便携 zip/digest,故不走 releases — eartrumpet/module.go:5-8
- **asset**: 形态 **Msix(appxbundle 系统注册,非解包)**:MainBundle URI 指向官方自托管 appxbundle;硬校验:必须 https、主机必须 `install.eartrumpet.app`、清单包名/发布者必须等于钉死常量 — eartrumpet/remote.go:31-48,51-92
  - 完整性三层:appinstaller 钉死(包名+发布者+主机)→ 下载后与 **winget-pkgs 官方清单 installer.yaml 交叉比对 SHA-256**(尽力,404 即跳过)→ Add-AppxPackage 时 Windows ACS 签名校验 — eartrumpet/service.go:240-249,306-331
  - ACS 签名链实测:短时效证书(~3 天)+RFC3161 时间戳,X509 按当前时钟报 NotTimeValid 但部署栈接受 — eartrumpet/service.go:244-249
- **layout**: 无解包落位(包体交系统部署);缓存仅临时目录一次用完即删 — eartrumpet/service.go:280-287
  - 包身份常量(2026-09-03 实机核实,PFN/Publisher 与 winget 清单+线上 appinstaller 双向核对):`40459File-New-Project.EarTrumpet` / family 后缀 `_725pr5jq8wr8a` / `CN=File-New-Project, O=File-New-Project, L=Purcellville, S=Virginia, C=US` / AppID `EarTrumpet`(非 "App") — eartrumpet/models.go:16-35
  - 商店版身份 `_1sdd7yawvg6ne` + `CN=6099D0EF-...` 仅并存检测用 — eartrumpet/models.go:36-42
- **process**:
  - exe = `EarTrumpet.exe`(两渠道与 loose 版共用映像名) — eartrumpet/models.go:24-25
  - args = 无 spawn:**激活经 AUMID 由系统进程拉起**(packages.Activate),拿不到可托管直接子进程 — eartrumpet/module.go:12-14;eartrumpet/service.go:140-157
  - window_class / window_title_like = 未知(源码未定义;上游无窗口契约)
  - mutex = `Local\{程序集名}-{GUID}` 形(两渠道共享同一互斥体,同时注册同时刻仅一实例) — eartrumpet/module.go:10-11;eartrumpet/models.go:12-14
  - messenger = **无**:上游无命令行解析、无 URI 协议、无 AppInstance 重定向,第二实例遇 Mutex 直接退出 — eartrumpet/module.go:9-11
  - 运行态探测 = 进程枚举 + 安装目录前缀匹配(区分 Store/直装两渠道归属) — eartrumpet/module.go:22-23;eartrumpet/models.go:45-53
- **update**: 单一 master 直装频道(appinstaller 随上游 CI 更新);版本为四段号(如 2.3.0.20) — eartrumpet/remote.go:14-16,79-82;eartrumpet/service.go:246-248
  - **无 CheckUpdate 实现**(module.go 无 extapi.UpdateChecker) — eartrumpet/module.go(全文 94 行无 CheckUpdate)
- **quirks**:
  - `single_instance_global`:否,Local 会话级 — eartrumpet/module.go:10-11
  - **无 JobObject 绑定**:注册 windows.startupTask 的常驻托盘应用,与托管语义相反,关 Hanxi 不影响它 — eartrumpet/module.go:12-14,21-22
  - 退出 = KillVerified 指纹复核后直接终止(无优雅通道;设置事务性写盘,强杀安全;仅影响当前会话,登录自启不受影响) — eartrumpet/module.go:23-25;eartrumpet/service.go:168,198
  - 商店版并存 → 直接拒绝安装 — eartrumpet/service.go:265-271;eartrumpet/models.go:25-27(PackageSnapshot.StoreCoexist)
  - loose(Chocolatey)版配置写 `HKCU\Software\EarTrumpet`,非真便携,不纳管 — eartrumpet/module.go:15-16
- **方言预估**: 749 行(非测试)。进不了 Spec 的:appinstaller XML 解析+三重钉死校验、winget 清单交叉比对、商店并存检测、经 platform.apppackage 的 PowerShell 包操作面(Install/Query/Uninstall/Activate 全走 `powershell -EncodedCommand` 协议,stdin JSON/stdout JSON 带 RequestID 复核)— eartrumpet/remote.go:50-92;eartrumpet/service.go:306-331;internal/platform/windows/apppackage.go:155-181
- **特殊事实**: 这批里唯一"直装渠道"形态:没有 release 列表可翻页、没有资产矩阵,只有一个频道清单 URL;"版本更新"即清单 MainBundle.Version 变化。渠道真实性=域名钉死+包名发布者钉死+系统签名,三层都不是百工 asset 概念能表达的。

---

## translucenttb · TranslucentTB 透明栏

- **source**: `Github{owner: "TranslucentTB", name: "TranslucentTB"}` — translucenttb/version/remote.go:24-26(API 镜像链同款 — remote.go:41-47)
- **asset**: **双线并存**:
  - 便携线:PortableZip,后缀精确 `-portable-x64.zip`(arm64 变体 `-portable-arm64.zip`、msixbundle/appinstaller/winui appx 天然不中);**上游资产名不含版本号**,仅后缀定位 — translucenttb/version/remote.go:34-35,108-119
  - 打包线:Msix,资产名恒 `bundle.msixbundle` 精确匹配(大小写不敏感),散装 .msix(2020.2 形态)不认 — translucenttb/version/msix.go:36-40,65-70
  - tag 形状 `yearTag = ^\d{4}\.\d+$`(2022.1/2026.2) — translucenttb/version/remote.go:49-50
  - 官方 digest 硬口径:GitHub digest 机制上线前(2025.1 及更早)release 无摘要一律不入列表 — translucenttb/version/remote.go:154-158;打包线同理仅 2026.1/2026.2 起有 — translucenttb/version/msix.go:7-9
- **layout**(便携线):
  - tree_prefix = `translucenttb_`(正规 `translucenttb_2026.2`;导入兜底 `imported-<sha256前12hex>`/历史时间戳) — translucenttb/version/manager.go:27-37
  - anchor = 平铺根 `TranslucentTB.exe` 非空 + **全套伴生文件** `ExplorerHooks.dll / ExplorerTAP.dll / ProgramLog.dll / Xaml.dll / resources.pri`(2022.1~2026.2 实测恒定;缺任一透明功能不完整) — translucenttb/version/manager.go:23-26,37-45,338-357
  - fallback = 不用"必须全在预列资产清单"闸门(资产布局一变即全线拒装),改由锚点自检收口 — translucenttb/version/manager.go:250-254
  - PE FileVersion 噪声:`2026.2.0.d4636e4`(年份.序号.0.构建sha)取前两段,`fileVersionRe = ^(\d{4}\.\d+)(?:\.\d+)?(?:\.[0-9a-fA-F.]+)?$` — translucenttb/version/manager.go:31-33
- **process**(便携线):
  - exe = `TranslucentTB.exe`,生产恒无参 — translucenttb/version/manager.go:23(instance 侧同名常量 translucenttb/instance/prober.go:38);translucenttb/instance/instance.go:96-98,147
  - window_class = 托盘消息窗口 `TrayWindow`(类名)/ `TranslucentTB`(窗名,release 构建 APP_NAME)——WM_CLOSE 目标,三判据:类名+窗名 → 属主 PID==目标 → 属主映像名复核 — translucenttb/instance/close_windows.go:20-65
  - mutex = `344635E9-9AE4-4E60-B128-D53E25AB70A7`(上游 constants.hpp MUTEX_GUID,CreateMutexW 裸名=Local;2026.2 二进制字符串实证) — translucenttb/instance/probe_windows.go:17-20
  - messenger = 无参二次拉起 → 上游向主实例托盘窗投 `TTB_NewInstanceStarted` → 重放配置到任务栏(等价托盘菜单 "Reset dynamic state"),**无唤窗**(全部设置 UI 在托盘 XAML 飞控,无主设置窗) — translucenttb/instance/messenger.go:9-12;translucenttb/module.go:8-9
- **update**: stable_only(IsPre 过滤) — translucenttb/version/check_update.go:23,34
- **quirks**:
  - **双形态归属**:`isPackagedImage` 按 exe 落 `WindowsApps` 包部署位前缀判"hanxi 打包线资产",收编显示托管、归「退出」三段链(优雅+宽限+强杀兜底);真外部保留 external 且经 ForceQuitExternal(OpenProcess+TerminateProcess 身份复核)可结束 — translucenttb/instance/adoption.go:60-75;translucenttb/module.go:27-31
  - `external_instances`:有(便携双击自启同享强制结束通道) — translucenttb/module.go:31;translucenttb/service.go:595
  - MSIX 线生命周期:GetMsixState/InstallMsix/LaunchMsix/UninstallMsix/RemoveMsixCache + CleanMsixOrphan(孤儿应用数据改名隔离 `.orphan-日期` 非删除,包族名常量拼接+三道闸) — translucenttb/module.go:14-20;translucenttb/msix_orphan.go;translucenttb/service.go:821-826
  - 打包安装进度事件 `translucenttb:msix-progress`(preparing/downloading/verify-sha256/deploying/done/error) — translucenttb/module.go:24-26;translucenttb/models.go:47-57
  - 便携版仅 Win11 且依赖系统已装 WinUI 2.8/VCLibs 框架包(上游 README+dynamicdependency.cpp 实证) — translucenttb/module.go:10-11
  - 不代开 hideTray 开关(托盘飞控是唯一常规 UI,防失去入口) — translucenttb/module.go:12
  - MSIX 身份四元组(三源实证,后缀 `_v826wp6bftszj` 是部署时证书 subject 推导哈希、bundle 内无字面量不可解析,故钉常量):`28017CharlesMilette.TranslucentTB` / family / `CN=04797BBC-C7BB-462F-9B66-331C81E27C0E` / AppID `TranslucentTB` — translucenttb/models.go:5-27
  - AV 崩溃记账(注入 explorer 的 TAP/Hooks 崩了要归因) — translucenttb/service.go:139-158
- **方言预估**: 3913 行(非测试;这批最大)。进不了 Spec 的:MSIX 第二形态线全部(缓存目录 `versions/translucenttb/packages/` 与便携 Tree 同根互不踩、只缓存不解压)、孤儿数据清理三道闸、归属收编判定、msix-progress 事件、AV 崩溃归因、FileVersion 归一化。
- **特殊事实**: 唯一"同一模块双形态"样例:Spec 若一模块一 Spec 装不下;两形态**共用上游同一单实例互斥体**(后启动者信使化自退)——跨形态互斥是隐藏耦合 — translucenttb/module.go:27-29;打包线目录在便携线 Tree `dirRe` 匹配半径外 — translucenttb/version/msix.go:11-13。

---

## markeron · MarkerOn 标注

- **source**: `Github{owner: "ifer47", name: "markeron"}` — markeron/version/downloader.go:21-23(markeron 无独立 remote.go,远程解析在 downloader.go;**API 镜像链同款** — downloader.go:36-41;**下载资产镜像** `github.com/<o>/<r>/releases/download/<tag>/<asset>` + ghfast/gh-proxy/ghproxy 模板 — markeron/version/manager.go:346-351)
- **asset**: PortableZip,精确名 `MarkerOn_<ver>_x64_portable.zip`(ver 剥 v),兜底后缀 `_x64_portable.zip ∧ contains` — markeron/version/downloader.go:115-120
  - tag 形状 `plainSemverTag = ^v\d+\.\d+\.\d+$`(带 v) — markeron/version/downloader.go:43-44
  - 官方 digest:上游无独立 checksums 资产,API digest 即官方信任根 — markeron/version/downloader.go:59-61
- **layout**:
  - tree_prefix = `markeron_`(历史布局 `markeron_2.9.4` 一致) — markeron/version/manager.go:25-26
  - anchor = 平铺根 `MarkerOn.exe` 非空 + `markeron.portable`(0 字节标记,与 exe 同目录即激活便携模式;0 字节合法) — markeron/version/manager.go:22-24,298-310
- **process**:
  - exe = `MarkerOn.exe`,生产恒无参(无参即开) — markeron/version/manager.go:22;markeron/instance/instance.go:89-92,129
  - window_class / window_title_like = 无(无唤窗需求,操作语义是标注开关)
  - mutex = `com.markeron.app-sim`(上游 single_instance_win.rs `{identifier}-sim`) — markeron/instance/prober.go:5-8
  - messenger = 无参二次拉起 → **WM_COPYDATA** 转发 → 主实例执行 `toggle_drawing`(Hidden↔Drawing 标注开关) — markeron/instance/instance.go:11,147;markeron/instance/messenger.go:9-10
- **update**: stable_only(IsPre 过滤) — markeron/version/check_update.go:23-24,33-38
- **quirks**:
  - `external_instances`:有 — markeron/module.go:72-76(OnInit 外部感知)
  - `no_kill_on_exit`:followOnExit 开关 — markeron/service.go:370,432,483-493
  - 托盘命令语义刻意取"切换"非"启动"(ToggleAnnotate 复用页面同一入口) — markeron/module.go:52-63
- **方言预估**: 1845 行(非测试)。进不了 Spec 的:ToggleAnnotate 编排中枢(引擎态+互斥体+信使防抖的复合判定 — markeron/service.go:47,326-330)、信使防抖计时(toggleMu)、远程解析寄居 downloader.go 的模块自留形态。
- **特殊事实**: 信使生命周期实测账:健康主实例场 5s 内自退、挂死主实例场 **8s 后接管成新主实例**——信使即备用主,Spec 的 messenger 要允许"接管"后果 — markeron/instance/messenger.go:13-15。

---

## litemonitor · LiteMonitor

- **source**: `Github{owner: "Diorser", name: "LiteMonitor"}` — litemonitor/version/remote.go:24-26(API 镜像链同款 — remote.go:38-44)
- **asset**: PortableZip,精确名 `LiteMonitor_v<ver>-win-x64.zip`(ver 剥 v),兜底后缀 `-win-x64.zip ∧ contains(ver)` — litemonitor/version/remote.go:105-123
  - tag 形状 `^v\d+\.\d+\.\d+$`(带 v) — litemonitor/version/remote.go:46-47
- **layout**:
  - tree_prefix = `litemonitor_`(历史布局一致) — litemonitor/version/manager.go:30-34
  - **嵌套布局吸收**:官方 zip 带单层包装目录 `LiteMonitor_vX.Y.Z-win-x64/`,snipaste 同款"唯一 exe 定位 installRoot"策略;双层以下拒收,exe 多于 1 个拒收 — litemonitor/version/manager.go:54-55,378-404(resolveStagedRoot:401 "布局过深"、404 "期望唯一")
  - anchor = 双锚点:`LiteMonitor.exe` 唯一 + `resources/lang/zh.json`(**官方 zip 恒含中文语言包;settings.json 不在 zip 内、首启生成,不能作锚点**) — litemonitor/version/manager.go:26-28,407-408,489-490
  - fallback = 导入目录同样过双锚点(缺语言包=安装版残留/半残,拒收) — litemonitor/version/manager.go:489-490;ListInstalled 扫描同判 — manager.go:106,127-128
- **process**:
  - exe = `LiteMonitor.exe` — litemonitor/version/manager.go:25;litemonitor/instance/probe_windows.go:14
  - args = 无参
  - window_class / window_title_like = 不按类名;唤窗=Win32 直操作按 PID(`FocusTopWindowForPID`:可见+带标题顶层窗+IsIconic 恢复+借权置前) — litemonitor/instance/close_windows.go:38-45
  - mutex = **路径派生名** `Global\LiteMonitor_SingleInstance_{exe 目录消毒}_Mutex`——外部实例路径不可预知、名称无法复现,**OpenMutex 探测失效,进程名枚举是唯一稳定标识**(与 FlClash 同策略) — litemonitor/instance/prober.go:5-10;litemonitor/instance/probe_windows.go:20
  - messenger = 无:第二实例抢互斥体失败**静默 return,无唤窗回调**(Program.cs 实证),二次拉起路径不存在 — litemonitor/instance/prober.go:18-20
  - 优雅退出 = 按 PID 向全部顶层窗投 WM_CLOSE(上游退出菜单即 form.Close() 无拦截,关窗=退进程;隐藏窗仍有效) — litemonitor/instance/close_windows.go:25-36
- **update**: stable_only(IsPre 过滤;imported- 兜底目录不参与) — litemonitor/version/check_update.go:23,37
- **quirks**:
  - **`elevate`:上游 manifest 为 requireAdministrator**——未提权 Hanxi spawn 直得 740(不代弹 UAC),错误文案改写为"以管理员身份重启 Hanxi"指引 — litemonitor/instance/prober.go:21-22;litemonitor/instance/close_windows.go:20-22,53-62
  - **PreStart 播种**:spawn 前落 seed `settings.json = {"AutoCheckUpdate": false}`(关上游内置更新检查,双更渠道打架);**仅当文件不存在时写**,已有配置绝不改写 — litemonitor/instance/config.go:9-32;litemonitor/instance/prober.go:23-25
  - 运行时依赖:.NET 8 桌面运行时(框架依赖发布,zip 不含 runtime DLL)——直读磁盘 `C:\Program Files\dotnet\shared\Microsoft.WindowsDesktop.App` 枚举版本判在否,不依赖 dotnet CLI — litemonitor/version/dotnet_windows.go:12-25
  - `external_instances`:有;进程树含 Updater/FPS 子进程随 Job 一锅端 — litemonitor/instance/prober.go:27-29;litemonitor/service.go:402
  - `no_kill_on_exit`:followOnExit 开关 — litemonitor/service.go:402,460,532
  - 空闲豁免:存在可唤顶层窗则不空闲退 — litemonitor/instance/close_windows.go:47-51
- **方言预估**: 2456 行(非测试)。进不了 Spec 的:.NET 运行时体检线(dotnet_windows.go)、PreStart settings 播种语义("不存在才写"的尊重现状纪律)、740 提权指引文案、嵌套根定位算法。
- **特殊事实**: 这批里**唯一 requireAdministrator 的托管模块**(elevate quirk 实锤,与 airsnip/bcu 同族但独立成件);单实例互斥体 Global 前缀+路径派生的组合让 mutex 探测对外部实例天然无效 — litemonitor/instance/prober.go:6。

---

## windterm · WindTerm 终端

- **source**: `Github{owner: "kingToolbox", name: "WindTerm"}` — windterm/version/remote.go:32-34(API 镜像链同款 — remote.go:50-56)
- **asset**: PortableZip,形状 regex `(?i)^WindTerm_[\d.]+_Windows_Portable_x86_64\.zip$`(x86_32/Linux/Mac/7z 历史形态不中);先"tag 同名"精确、再形状兜底(**tag 2.6.0 挂 WindTerm_2.6.1_*.zip 的修订重传实测存在,精确名不可作硬门**) — windterm/version/remote.go:128-146
  - tag 形状 `^\d+\.\d+\.\d+$`(无 v);历史 v0.8 与预发布 `2.7-prerelease-3` 被形状拒收,**列表恒稳定通道**;展示版本统一加 `v` 前缀 — windterm/version/remote.go:58-60,10-11,187,194-195
  - **全量资产无 GitHub digest**(旧式上传不回填)——`Digest` 字段在场即升格官方摘要,当前恒缺 — windterm/version/remote.go:6-7,70-75,148-153,205-207
- **layout**:
  - tree_prefix = `windterm_` — windterm/version/manager.go:44-45
  - anchor = **包根 `WindTerm_X.Y.Z/` 包裹层保持原布局不解套**,主程序按不变式 `*/WindTerm.exe` 定位且非空 — windterm/version/manager.go:15-18,256-265
  - fallback = 自算 zip/exe 摘要落模块账本 `meta.module.json` 供重装比对(同版本异摘要防内容漂移由 Tree.Commit 收口);`verifiedHash=false` 供 UI 如实标注 — windterm/version/manager.go:10-13,48-50
- **process**:
  - exe = `WindTerm.exe`(相对落位根为 `WindTerm_X.Y.Z/WindTerm.exe`) — windterm/version/manager.go:42;windterm/instance/probe_windows.go:22
  - args = 无参
  - window_class = **禁用类名**:Qt 窗口类名随版本漂移(`Qt5XXQWindowIcon` 家族),绝不按类名 FindWindow;就绪/唤窗判据=「可见 + 带标题顶层窗口 + PID 归属」 — windterm/instance/prober.go:8-9,24-37
  - mutex = 无:**多实例应用**,二进制全量扫描无 QtSingleApplication/qipsingle/单实例互斥体痕迹,二次无参拉起得到独立新进程 — windterm/instance/prober.go:5-7;windterm/module.go:9-10
  - messenger = 无(多实例转发不存在;external 态只唤回已有窗口,**绝不代起共享同一数据目录的第二实例**——上游对并发实例数据一致性无承诺) — windterm/instance/instance.go:17-19
  - 探测一律进程名 Toolhelp32 快照 — windterm/instance/prober.go:7
- **update**: stable_only 且**事实上恒稳定通道**(预发布被 tag 形状闸直接挡在列表外,IsPre 字段保留家族契约形状、当前无消费方) — windterm/version/remote.go:10-11;windterm/version/check_update.go:23
- **quirks**:
  - `elevate`:无——主程序 manifest asInvoker(无 740 提权契约);但用户自行以管理员运行时,external 退出 UIPI 拦截如实降级 blocked — windterm/instance/prober.go:10-12;windterm/instance/instance.go:12
  - external_instances 分档:会话类"中断有实际损失",N3 终裁 **confirm-force 档**(强杀前用户明确同意);WM_CLOSE 会被活动会话断开确认框(模态)挡住,宽限超时 JobObject 强杀兜底 — windterm/module.go:12;windterm/instance/instance.go:9-16
  - `no_kill_on_exit`:followOnExit 开关(默认 false;OnDestroy 仅联动开启时终止自有实例,外部永不受影响) — windterm/service.go:373,461-478;windterm/module.go:80-85
  - **完整性降级链**(vscode 三层先例):bespoke 下载(多镜像+重试+流式上限,client 15min)→ 字节数核对(层2)→ UnpackZip 的 ZipSlip/炸弹/CRC32 全量闸门(层3)→ 布局自检(层4);digest 回填即自动升格内核 artifact.Fetch 主链 — windterm/version/manager.go:6-13,58-63,73
- **方言预估**: 2627 行(非测试)。进不了 Spec 的:降级下载链(bespoke client + digest 升格分支)、tag/资产版本错位的"版本以 tag 为准"裁决、多实例引擎的 external 归属竞态处理(退出瞬间 Toolhelp 仍列自己不误判) — windterm/instance/instance.go:5-8。
- **特殊事实**: ①许可备忘:README 自述完全免费商用、开源部分(除 thirdparty)Apache-2.0、仓库根无 LICENSE(API license null)——hanxi 仅转链不搬运 — windterm/module.go:3-7;windterm/version/remote.go:44-48;②唯一"降级完整性"家族成员,UI 必须如实标注 verifiedHash=false。

---

## termora · Termora 终端

- **source**: `Github{owner: "TermoraDev", name: "termora"}` — termora/version/remote.go:33-35(API 镜像链同款 — remote.go:47-53)
- **asset**: PortableZip,形状 regex `(?i)^termora-[\w.\-]+-windows-x86-64\.zip$`(.exe 安装器/aarch64/其它系统产物/blockmap 不中);先"tag 同名"精确、再形状兜底 — termora/version/remote.go:125-144
  - tag 形状 `^\d+\.\d+\.\d+(?:-[0-9A-Za-z][0-9A-Za-z.\-]*)?$`(**x.y.z 与 x.y.z-beta.N 双形接受**,无 v 前缀;nightly 等非规范拒收) — termora/version/remote.go:55-57
  - **全资产带 GitHub digest(sha256)→ artifact.Fetch 官方摘要主链**(无 WindTerm 降级需求) — termora/version/remote.go:4-5,71,203-205
- **layout**:
  - tree_prefix = `termora_` — termora/version/manager.go:43
  - anchor = jpackage app-image 三件套之两件套:根 `Termora/Termora.exe` 在场非空 + `Termora/app/` 目录存在(`runtime/` 缺失装上也起不动,不锚定——那是启动失败领域);**包根 `Termora/` 包裹层不解套**,ResolveExe 嵌套与平铺两形均可解析,findPayloadExe 在版本目录内定位 — termora/version/manager.go:11-15,236-251,352,410,487-492
- **process**:
  - exe = `Termora.exe`(jpackage 启动器;jvm 在进程内不产生同名子进程,winpty/conpty 异名不扰探测) — termora/instance/probe_windows.go:22;termora/instance/prober.go:9-10
  - args = 无参
  - window_class = Java AWT 恒 `SunAwtFrame`(不随版本漂移),但多窗口/隐藏工具窗并存,**绝不按类名广播**,聚焦按"PID 归属+可见+带标题" — termora/instance/prober.go:11-12
  - mutex = `termora`(会话级命名互斥体,ApplicationSingleton.kt 实证 CreateMutex(null,"termora")) — termora/instance/probe_windows.go:24-27;termora/instance/prober.go:6
  - messenger = **互斥体 tick 激活**:无参二次拉起向持锁实例发激活 tick 后自退(唤窗走信使而非 EnumWindows;与 ccswitch/everything 同族形制) — termora/instance/prober.go:7-8;termora/instance/instance.go:5-9,286-299
  - 就绪判定快路径 = MutexHeld — termora/instance/prober.go:33-34
- **update**: stable_only 名义上,但 **2.x 线全量 prerelease 标记、beta 即事实主干**——缓存恒存全量(stable+beta 双通道不裁剪,"藏起来才是欺骗"),CheckUpdate 判定点亮条件苛刻:稳定通道停在 1.0.0 旧世代,该判定长期"无法点亮"——宁可不报,绝不把 beta 追新伪装成官方更新 — termora/module.go:12-13;termora/version/remote.go:8-9,146-148,186;termora/version/check_update.go:23-25,35
- **quirks**:
  - **`data_relocate`(数据模式裁决)**:官方 portable 开关 = exe 同级 `data\` 目录(getBaseDataDir 实证);共享模式(默认)把遗留 `data\` **改名停用留档** `data.disabled-<UTC时刻>`(内容原样),portable 模式建 `data\`;落位链**不**自动建激活器,由 service.applyDataMode 启动前兑现;导入件自带 data\ 首启共享模式同样改名停用 — termora/version/manager.go:14-15,255,276-281;termora/service.go:35,380-381,500-510,558
  - `elevate`:无——主启动器 asInvoker;用户自行提权运行产生 UIPI blocked 态如实降级 — termora/module.go:13-14;termora/instance/prober.go:13-15
  - external_instances 分档:N3 终裁点名 Termora,会话类恒定 **confirm-force 档**(强杀前明确同意) — termora/module.go:13-14;termora/instance/instance.go:13-16
  - 自有 Quit 宽限 5s(关窗要落盘会话索引+确认交互,比看图/截图家族 2~2.5s 宽);活动会话下 WM_CLOSE 被模态断开确认框挡住→宽限超时 Job 强杀 — termora/instance/instance.go:54-57,17-20
  - 二次冷启动撞外部实例的 Launch gate:放任 spawn 会 tick 外部实例后 0 码退出,"没建立托管"必须如实告知 — termora/instance/instance.go:10-12
  - 整树复制保数据导入(data\ 内会话/密钥索引随目录走,导入即继承;data\ 缺失不伪造) — termora/version/manager.go:276-278
- **方言预估**: 2694 行(非测试)。进不了 Spec 的:data 激活器改名/停用编排(含留档命名 `data.disabled-*`)、Launch gate 撞外部判定、互斥体 tick 信使(区别于 WM_COPYDATA:无参数转发、纯激活语义)、jpackage 双件套锚点与 runtime 缺失免责判词。
- **特殊事实**: ①许可:AGPL-3.0 或商业许可双许可模型(README 实证),hanxi 仅转链 — termora/module.go:4-6;termora/version/remote.go:10-12;②**通道现实与 stable_only 教义冲突**:beta 是主干、稳定通道是化石,Spec 若强制 stable_only 则 Termora 永不可更新,列表展示层的"全量如实"是机主裁决 — termora/version/check_update.go:23-25。

---

## ccswitch · CC Switch

- **source**: `Github{owner: "farion1231", name: "cc-switch"}` — ccswitch/version/remote.go:25-26(注意:**仓库名带连字符 cc-switch,模块 id 与 tree 前缀是 ccswitch**,exe 名又回到 `cc-switch.exe` 连字符形) — ccswitch/version/manager.go:23,28
- **asset**: PortableZip,精确名 `CC-Switch-v<ver>-Windows-Portable.zip`(小写比对 `cc-switch-v<ver>-windows-portable.zip`,ver 剥 v 再拼回 v),兜底后缀 `-windows-portable.zip ∧ contains(ver)`——天然排除 arm64 变体(`...-Windows-arm64-Portable.zip`)、msi/sig/安装包 — ccswitch/version/remote.go:171-190
  - tag 形状 `^v\d+\.\d+\.\d+$`(带 v) — ccswitch/version/remote.go:65-66
  - **feed 体积治理**(家族独有):per_page=40 起(60 条实测约 3.4MB 距 8MiB 上限余量仅 2.4×,一次上游长公告即越限)、超限降 per_page=10;`maxFeedBytes` 8MiB 用 limit+1 截断识别,超限走哨兵 `errResponseTooLarge` **绝不把半截 JSON 交给解析层**(dbx 事故入库 ed53f90 教训) — ccswitch/version/remote.go:28-33,42-52,88-114,144-169
- **layout**:
  - tree_prefix = `ccswitch_`(历史 `ccswitch_3.20.0` / `ccswitch_imported-<时间戳>`) — ccswitch/version/manager.go:26-30
  - anchor = 平铺根 `cc-switch.exe` 非空 + `portable.ini`(官方绿色版标记:exe 同目录即**禁用内置 Updater**) — ccswitch/version/manager.go:23-24,316-327
- **process**:
  - exe = `cc-switch.exe`,生产恒无参 — ccswitch/version/manager.go:23;ccswitch/instance/instance.go:78-81,126
  - window_class = 单实例消息窗类名 `com.ccswitch.desktop-sic` / 窗名 `com.ccswitch.desktop-siw`(identifier 派生,全局唯一);主窗可见性=FindWindowW(-sic) 命中且 IsWindowVisible(关窗驻托盘时仅 hide,Find 仍命中) — ccswitch/instance/close_windows.go:19-20,34;ccswitch/instance/probe_windows.go:50-51
  - mutex = `com.ccswitch.desktop-sim`(tauri-plugin-single-instance:identifier+`-sim`,semver 特性则跨版本恒定) — ccswitch/instance/probe_windows.go:13-17
  - messenger = 无参二次拉起 → tauri-plugin-single-instance **WM_COPYDATA** 转发首次启动参数 → 回调无条件 show+focus 主窗(唤窗生产实现;主实例挂死场信使接管成新主) — ccswitch/instance/messenger.go:9-15
- **update**: stable_only(IsPre 过滤) — ccswitch/version/check_update.go:23-24,34
- **quirks**:
  - `external_instances`:有(OnInit 感知轮询) — ccswitch/module.go:61-65
  - `no_kill_on_exit`:followOnExit — ccswitch/service.go(同款开关链);数据目录 `~/.cc-switch` 上游约定**跨版本共享不迁移**,导入仅迁移 exe+便携标记 — ccswitch/service.go:35,400,453
  - 空闲自动退出巡检(主窗在场豁免) — ccswitch/service.go:153,164-165
- **方言预估**: 2237 行(非测试)。进不了 Spec 的:feed 超限降页双层重试编排(镜像回退管"源坏"、页面降级管"页大",混在一起会把限流/断网掩盖成"两轮都不行"——设计论证在码)、-sic/-siw 消息窗类名/窗名(退出投递防误中,FindWindowW 不带归属过滤的坑注记) — ccswitch/version/remote.go:92-98;ccswitch/instance/close_windows.go:34。
- **特殊事实**: 命名三层漂移是本模块最大陷阱:repo `cc-switch` / 模块 id & tree 前缀 `ccswitch` / exe `cc-switch.exe`——glob 化资产规则时任何一层拼错即全线 404。

---

## flclash · FlClash 代理

- **source**: `Github{owner: "chen08209", name: "FlClash"}` — flclash/version/remote.go:24-26(API 镜像链同款 — remote.go:38-44)
- **asset**: PortableZip,形状 regex `(?i)^flclash-([0-9]+(?:\.[0-9]+)+)-windows-amd64\.zip$`(android apk/linux deb-rpm/macos dmg/arm64 zip/setup.exe 天然排除;版本号从**资产名捕获组提取**) — flclash/version/remote.go:46-49
  - 版本规整 `plainVersionRe = ^\d+(\.\d+){1,3}$`(2~4 段纯数字,如 0.8.96/0.8.96.1) — flclash/version/remote.go:51-52
  - **tag 与资产版本必须一致**(同形,任何差异都是异常信号,直接跳过该资产);`Version` 取资产名提取值、`Tag` 另存 — flclash/version/remote.go:182-185,196-198
  - digest 覆盖度实测:GitHub 2025 年末起才为新上传资产算 digest,FlClash v0.8.85 起全量携带、更早无——过滤层即"进列表必有官方摘要"闸门 — flclash/version/remote.go:154-158
- **layout**:
  - tree_prefix = `flclash_` — flclash/version/manager.go:25-28
  - anchor = 单锚点:平铺根 `FlClash.exe` 存在、**普通文件**且非空(flutter_windows.dll/data/ 随包整体解出,锚点只认 exe) — flclash/version/manager.go:23,304-314
- **process**:
  - exe = `FlClash.exe` — flclash/version/manager.go:23;flclash/instance/probe_windows.go:14
  - args = 生产恒无参(specArgs 仅冒烟注入缝) — flclash/instance/instance.go:127
  - window_class = 不按类名;唤窗=EnumWindows 按 PID → ShowWindow(SW_RESTORE)+SetForegroundWindow,自有/外部通用 — flclash/instance/prober.go:15-17;flclash/instance/messenger.go:10-13
  - mutex = **无命名互斥体可 OpenMutex**:上游单实例=%APPDATA% 数据目录 lock 文件的 RandomAccessFile.lock(lib/common/lock.dart 实证)——进程快照枚举是唯一判据 — flclash/instance/prober.go:5-9
  - messenger = 二次拉起**只触发文件锁检查、竞败方直接 exit(0),不做任何唤窗/转发**(window.dart 实证)——信使路径刻意不接入生产唤窗链,仅作接缝保留(上游若补 show+focus 回调,切换只需换一行调用) — flclash/instance/messenger.go:1-17
  - 优雅退出 = WM_CLOSE 按 PID 投递(内核 Stop grace 窗口内);宽限 2s(覆盖"驻留托盘"设置场:WM_CLOSE 只藏窗不退进程) — flclash/instance/prober.go:16-17;flclash/instance/instance.go:26-29
- **update**: stable_only(IsPre 过滤) — flclash/version/check_update.go:23-24,34
- **quirks**:
  - **无空闲退出(产品约束固化)**:`shouldIdleQuit` 恒 false,生产不启动空闲巡检——代理通道要常驻 — flclash/service.go:117-119
  - `external_instances`:有 — flclash/module.go:66-70
  - `no_kill_on_exit`:followOnExit 开关 — flclash/service.go:431,489,521
  - 进程树含核心代理子进程,Job 绑定 KILL_ON_JOB_CLOSE 一锅端 — flclash/instance/prober.go:21-23
- **方言预估**: 2161 行(非测试;已部分委托 Wave 4 共享内核 packages/go/{artifact,supervisor},安装链 journal 事务背书 — flclash/module.go:6-7)。进不了 Spec 的:版本取自资产名捕获组+tag 一致性双闸、文件锁单实例的探测降级策略、"信使空转但保留接缝"的领域论证。
- **特殊事实**: ①版本源是**资产名而非 tag**——家族里唯一,Spec 的 asset 匹配规则要能声明"版本捕获组";②fetchBudget 15 分钟(家族多为 10) — flclash/version/manager.go:31-33;③digest 有无是 GitHub 平台 2025 年末机制分界线,不是上游行为——老版本被平台性剔除出列表。

---

## nanazip · NanaZip

- **source**: `Github{owner: "M2Team", name: "NanaZip"}` — nanazip/version/remote.go:26-27(API 镜像链同款 — remote.go:35-40)
- **asset**: 形态 **Msix(msixbundle 系统注册,非解包)**:精确名 `NanaZip_<tag>.msixbundle` — nanazip/version/remote.go:172-179
  - tag 形状 `stableVersionRe = ^\d+\.\d+\.\d+\.\d+$`(**四段号,prerelease 直接不入列**:`item.Draft || item.Prerelease || !re.Match` 三连跳) — nanazip/version/remote.go:33,169
  - 资产 URL 取 `browser_download_url`(其余模块多取 API url 302 直链) — nanazip/version/remote.go:57
  - SHA256 取 GitHub API `digest` 剥 `sha256:` 前缀 + 正则复核(`sha256Re = ^[0-9a-f]{64}$`);models.go 注释写"Release 正文声明"与实际取值(资产 digest 字段,remote.go:183-187)有出入,以代码为准 — nanazip/version/models.go:4-5;nanazip/version/remote.go:29,34,183-187
  - Size<=0 或校验不过的条目不入列;列表按 versioncmp 降序 — nanazip/version/remote.go:180-189
  - 下载镜像:direct + ghfast + gh-proxy + **mirror.ghproxy.com**(注意与其他模块 API 侧 ghproxy.net 不同名单)— nanazip/version/downloader.go:15-18
- **layout**: 无解包落位——msixbundle 整体缓存 `versions/nanazip/packages/<ver>/<资产名>`(translucenttb 打包线目录命名即对齐此先例);缓存条目与 meta.json 一一对应 — nanazip/version/manager.go:142;translucenttb/version/msix.go:11-13
  - **bundle 内容核验(代替布局锚点)**:zip 打开审 ZipSlip 路径、单条目上限 128MiB、总解压上限 512MiB,解析 AppxBundleManifest 钉死包名+发布者+版本+AppID,解出 Architecture 列表供本机匹配 — nanazip/version/bundle.go:14-20,50-70
  - verificationMode 常量:`github-sha256+size+zip-crc+bundle-identity+app-manifest+architecture` — nanazip/version/manager.go:19
- **process**:
  - exe = 无直接 spawn:`NanaZip.Modern` 经 apppackage.Activate(AUMID 激活,等价点开始菜单磁贴;Query 确认存在后,30s 超时) — nanazip/models.go:9(MainAppID);nanazip/service.go:188-204;internal/platform/windows/apppackage.go:155-164
  - 包身份常量(models.go:5-10):`40174MouriNaruto.NanaZip` / family `..._gnj4mf6z9tkrc` / `CN=E310A153-74A9-4D81-800B-857A8D58408A`(证书指纹,换签名即换身份,升级校验依赖其不变) / AppID `NanaZip.Modern`
  - 安装:`packages.Install(PackagePath, Expected=identity, ExpectedVersion, AllowDowngrade)` → PowerShell `Add-AppxPackage` 通道(-DependencyPath 透传依赖)— nanazip/service.go:101-102(runInstall);internal/platform/apppackage/api.go:37
  - 无 mutex/window/messenger 面:包形态,不托管进程
- **update**: **无 CheckUpdate 实现**——module.go 未实现 extapi.UpdateChecker(全模块无 check_update.go) — nanazip/module.go:1-43;nanazip/version/(文件清单无 check_update.go)
  - 通道事实 stable_plus_pre 被解析层裁成 **stable_only**(Prerelease 硬跳 — remote.go:169),降级需 service 层 allowDowngrade 二次确认闸 — nanazip/service.go:45-48(runInstall 注释:部署前二次查询,更高版本在场要求重新确认降级)
- **quirks**:
  - **无 JobObject、无进程托管**:OnInit/OnDestroy 均空操作,包操作由 service 自身单槽位互斥管理(operationMu+operation;revision 单调序号防乱序事件) — nanazip/module.go:38-43;nanazip/service.go:35-49
  - 异步包操作事件链:OperationProgress 阶段词 preflight → downloading/cache-commit → installing|uninstalling → 终态(Terminal 一次成功/一次失败);后台派生 goroutine 走未接门路径,生命周期由单槽互斥+JobObject 兜底 — nanazip/models.go:31-46;nanazip/service.go:37-39
  - 快照 20s 超时兜底 PowerShell 冷启动 — nanazip/service.go:68-77
- **方言预估**: 1266 行(非测试)。进不了 Spec 的:bundle 内容核验全链(zip 审计+manifest 钉死+架构匹配)、PowerShell apppackage 通道本身(JSON over stdin / UTF-16LE Base64 固定脚本 / ProtocolVersion+RequestID 双匹配防误判成功)、单槽位操作状态机与降级确认流 — internal/platform/windows/apppackage.go:169-181;nanazip/service.go:35-49,45-48。
- **特殊事实**: eartrumpet 的"包管理先例"即指本模块(translucenttb/eartrumpet 都自称对齐它)——三个 MSIX 家族成员共享 apppackage 通道但身份钉法不同:nanazip 从 GitHub releases 挑 msixbundle,eartrumpet 从 appinstaller 清单挑 appxbundle,translucenttb 两条都要;缓存目录布局 `versions/<id>/packages/<ver>/` 是 translucenttb 打包线照抄的谱系源头。

---

# 横向观察(这批 12 个里超出 Spec 抽象的形态)

1. **渠道三谱系,`source` 枚举不够用**:
   - GitHub releases API 谱系 9 家(everything 除外,见下)——同构度极高(镜像四连、digest 剥离、draft/tag/资产三重过滤),是 Spec 能吃住的主体;
   - 站点 HTML 谱系 1 家(everything:下载页区块解析+逐版本 sha256 清单,非 releases 形状,资产 URL 由模板拼) — everything/version/remote.go:34-56;
   - **系统包渠道谱系 3 家**(nanazip=GitHub msixbundle 注册、eartrumpet=appinstaller 自托管清单、translucenttb=GitHub bundle.msixbundle 第二形态线)——它们的"资产"不是下载来解包的文件而是交给 `Add-AppxPackage` 的容器,"layout/process" 两栏整体失效,判活/唤窗换成 AUMID 激活与包注册查询 — nanazip/service.go:188-204;eartrumpet/service.go:140-157。Spec 若只建 PortableZip/Msi/Nsis…+解包锚点的抽象,这三家需要独立的"包渠道"形态。

2. **双形态同模块**:translucenttb 便携线+打包线共用一个模块、一个 versions 根、**同一上游单实例互斥体**(跨形态互踩),并带归属收编判定(WindowsApps 前缀→收编显示托管) — translucenttb/module.go:14-31;translucenttb/instance/adoption.go:60-75。一模块一 Spec 装不下,要么一模块两 Spec 要么 Spec 内嵌形态数组。

3. **注册表/系统面超出文件面**:eartrumpet 的 loose 版配置在 `HKCU\Software\EarTrumpet`、直装/商店两渠道 PFN 不同、windows.startupTask 常驻 — eartrumpet/module.go:12-16;nanazip/eartrumpet 的包操作面完全经 PowerShell(依赖 powershell.exe 在场,快照 20s 超时兜底冷启动) — nanazip/service.go:68-74。Spec 的 process 字段(exe/args/信使)对这类"无自有 exe 可 spawn"的模块只剩语义空壳。

4. **超形态资产加工**:
   - keyviz:声明 Msi 但产物是**提取出的裸 exe**(`msiexec /a` 管理映像 + findPayloadDir 搜索收割) — keyviz/version/manager.go:387-418——"asset 形态"与"落位产物"是两个正交维度;
   - quicklook:**刻意不委托内核 UnpackZip**(ADR-0003 单家特例:反斜杠目录条目+长路径插件树,自留 extractAll+longpath 通道) — quicklook/version/manager.go:47-60——glob 化 layout 前必须先回答"这一家能不能走通用解包",答案是不能;
   - litemonitor/termora:单层包装目录,前者吸收解套(exe 唯一性定位根)、后者刻意不解套(保 `WindTerm_X.Y.Z/`、`Termora/` 原形) — litemonitor/version/manager.go:378-404;windterm/version/manager.go:15-18;termora/version/manager.go:11-15——tree_prefix 之外的"套层保留策略"是每家独立的领域事实。

5. **摘要信根分档**:GitHub digest 主链 10 家(缺 digest 即剔出列表:quicklook 4.1.0 前、translucenttb 2025.1 前、flclash 2025 年末机制前——**被平台机制而非上游剔除**);独立 sha256 清单 1 家(everything);**无摘要降级链** 1 家(windterm:字节数+CRC32+布局三层闸门+verifiedHash=false 如实标注) — windterm/version/manager.go:6-13。Spec 的 asset 需要一个"信任根等级"字段,否则 bg 侧会把 WindTerm 的降级链误写成强校验。

6. **版本串噪声清单**:Everything `1.4.1.1032` 四段+beta 尾字母 `1.5.0.1422b`(目录令牌还带 v 前缀) — everything/version/manager.go:24-29;QuickLook/WindTerm/Termora tag 无 v 而展示加 v(QuickLook 保持裸号) — quicklook/version/remote.go:196;windterm/version/remote.go:194-195;TranslucentTB `2026.2` 年份制+FileVersion 带构建 sha 尾巴 `2026.2.0.d4636e4` — translucenttb/version/manager.go:31-33;WindTerm **tag 与资产版本错位**(2.6.0 挂 2.6.1 资产) — windterm/version/remote.go:8-9;FlClash 版本从资产名捕获组取 — flclash/version/remote.go:46-49;NanaZip 四段号 — nanazip/version/remote.go:33。glob/regex 转写时每一处都是版本比较器的输入噪声。

7. **信使方言超出 CopyData|NamedPipe|WinCommand 三分类**:everything 的 `-quit` CLI(真 WinCommand)与无参单实例唤窗并存 — everything/instance/messenger.go:9-42;quicklook 管道名含 SID 动态拼接 — quicklook/instance/pipes_windows.go:13-27;markeron/ccswitch WM_COPYDATA 有参数转发(termora 的互斥体 tick 无参数、纯激活,同归 WM_COPYDATA 类会失真) — termora/instance/prober.go:7-8;translucenttb 的"信使"实为托盘消息窗协议(TTB_NewInstanceStarted),优雅退出还要按类名+窗名+PID 三判据防投错窗 — translucenttb/instance/close_windows.go:36-45;flclash 信使**存在但空转**(文件锁 exit(0),生产走 EnumWindows 直唤) — flclash/instance/messenger.go:1-17;litemonitor/keyviz 信使**不存在**(二次拉起静默退/空回调,唤窗只能 Win32 直操作或干脆无唤窗) — litemonitor/instance/prober.go:18-20;keyviz/module.go:11-13。

8. **quirks 面**:elevate 实锤仅 litemonitor(requireAdministrator+740 指引) — litemonitor/instance/close_windows.go:53-62;confirm-force 分档仅 windterm/termora(N3 终裁点名,会话类) — windterm/module.go:12;termora/module.go:13-14;data_relocate 仅 termora(data\ 激活器改名停用留档) — termora/service.go:500-510;PreStart 播种两家(everything ini 改值、litemonitor settings 缺失才写) — everything/config.go:20;litemonitor/instance/config.go:25-28;空闲退出国:everything/ccswitch 有、flclash 产品性禁止(恒 false) — flclash/service.go:117-119、litemonitor 的 settings.json 播种在 Spec 之外是启动前置副作用。
9. **运行时依赖预告不在资产面**:litemonitor 需 .NET 8 桌面运行时(读磁盘 dotnet shared 目录判型) — litemonitor/version/dotnet_windows.go:12-25;translucenttb 便携需 Win11+WinUI 2.8/VCLibs — translucenttb/module.go:10-11。Spec 需要 dependency 类事实位,否则波 1 的引导文案只能硬编码。
10. **CheckUpdate 契约不齐**:9 家实现 extapi.UpdateChecker,everything 用 Channel 字段替代 IsPre — everything/version/check_update.go:23-24;**eartrumpet/nanazip 无 CheckUpdate**(包渠道形态无更新感知) — eartrumpet/module.go、nanazip/module.go;termora 有实现但判定恒暗(稳定通道化石) — termora/version/check_update.go:23-25。bg 侧调度器不能假设 12 家全员可查更。
