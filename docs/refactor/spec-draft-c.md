# 百工 Spec 事实草案 C —— hanxi 托管模块波 0(paseo / papertodo / bili23 / piclite / recordly / guoheview / mangodisk / douzy / heukms / piik)

> 仅供来源与协议研究，不能直接当实现/批准清单；事实冲突先核对当前源码。范围见[MODULES.md](MODULES.md)，数据政策见[DATA_MIGRATION.md](DATA_MIGRATION.md)。

> 抽取来源:hanxi 仓 `E:\System\桌面\工具\hanxi\internal\modules\`(只读,未改动任何文件)。
> 抽取日期 2026-12-03。每条事实带 `internal/modules/<id>/<file>.go:<行号>` 出处;查不到标「未知」,不猜。
> 用途:供百工(Rust)侧写 `bg-modules spec.rs` 时照抄领域事实;**不是**集成决定——regex 一律注明"百工侧要转 glob",Go 侧实现细节(接缝、stale-if-error 等)在「方言预估」里点名进不了 Spec 的部分。
> 行号基于抽取当日的工作树,hanxi 后续提交可能漂移。

---

## paseo · Paseo(coding agent 编排器)

- source: `Github{owner:"getpaseo", name:"paseo"}`(paseo/version/remote.go:26-27)
  - API 基址候选(直连+3 镜像回退):remote.go:60-65;列表页 `per_page=40` 首发 / `10` 降级,响应上限 8 MiB 带"多读 1 字节"截断识别:remote.go:29-35、54;缓存 TTL 10min:remote.go:38
  - 下载镜像 4 源(github.com + ghfast/gh-proxy/mirror.ghproxy):paseo/version/downloader.go:8-16
- asset: **PortableZip**(electron-builder win zip target,`win.target=[nsis,zip]` 双发布,v0.7.0 起每版稳定;module.go:12-14)
  - 匹配规则(原 regex,百工侧转 glob):
    - x64:`(?i)^paseo-setup-[0-9][0-9a-zA-Z.\-]*-x64\.zip$` → glob `paseo-setup-<verglob>-x64.zip`(大小写不敏感)
    - arm64:同形 `-arm64.zip`
    - 出处:paseo/version/remote.go:89-92;**必须带 `Paseo-Setup-` 前缀**——mac 产物 `Paseo-<ver>-x64.zip` 只隔一个前缀,误收即跨平台炸弹(remote.go:84-88)
  - 架构映射:GOARCH amd64→x64、arm64→arm64,其余恒不匹配(仅 Windows 托管):remote.go:75-83
- layout: tree_prefix=`paseo_`(paseo/version/manager.go:27,29,目录 `versions/paseo_X.Y.Z` 多版本隔离)
  - anchor:`Paseo.exe`(非空)+ `resources/app.asar`(Electron 双锚点):manager.go:23-24、layoutCheck 342-351
  - fallback:**无展平**——win zip 是 win-unpacked 平铺归档,中央目录实测无根目录包裹,**切勿按"包内单根目录"直觉加收割逻辑**(vscode/recordly 点名过的同一陷阱):manager.go:264-267
- process: exe=`Paseo.exe`(相对落位根;electron-builder executableName 固定 manager.go:23)
  - args:无参拉起——"Paseo 无后台启动 CLI,唯一启动语义即无参 → 主窗口显示":instance/instance.go:122-123
  - window_class:无可依赖类名——Electron 通用类 `Chrome_WidgetWin_1` 不能当身份,须 EnumWindows+进程名过滤:instance/close_windows.go:23-24、probe_windows.go:12-16
  - window_title_like:窗口判据="可见且带标题"(GetWindowTextLength>0),非固定标题串:close_windows.go:36、probe_windows.go:29-49
  - mutex:**无命名互斥体**——单实例锁按 userData 派生(%APPDATA%\Paseo),进程名+窗口是唯一可靠信号:instance/prober.go:6-7
  - messenger:**Electron second-instance(二次拉起)**,但语义特殊——上游 second-instance 是 `openAdditional` **新开窗口而非聚焦**(打包源码 dist/main.js 实证),故唤窗优先 Win32 直唤 FocusWindow,信使仅作"自有 running 态无窗"兜底,external 态绝不使用:instance/messenger.go:8-16、prober.go:16-18、module.go:22-26
  - 退出:WM_CLOSE 优雅钩子(按自有 PID 收敛,绝不按名广播),grace **8s**(daemon/PTY 收敛比 recordly 重),超时 JobObject 强杀:instance/instance.go:26-30、99-107
- update: `stable_plus_pre`——tag `^v\d+\.\d+\.\d+(?:-[0-9A-Za-z][0-9A-Za-z.\-]*)?$` 双通道入列(IsPre=Prerelease∥tag含'-'),通道裁剪在缓存 get 层(includePre):remote.go:67-70、manager.go:88-92、remote.go:225-246;CheckUpdate 只看 stable:version/check_update.go:23-34
  - 版本串噪声:tag 带 v 前缀(入库剥,目录名无 v):remote.go:237;`-beta.N` 后缀合法
- quirks:
  - `single_instance_global`:托管实例与用户自装实例共享 %APPDATA%\Paseo + ~/.paseo 数据、同锁组互斥(刻意不注入 PASEO_HOME/PASEO_ELECTRON_USER_DATA_DIR 隔离):module.go:14-19、manager.go:59-62
  - `external_instances`:冷启动竞速由 wait 退出分类"外部接管"兜底(我方第二实例拿不到锁自退 exit 0,进程树仍在=external):instance/instance.go:127-131
  - 无自动更新禁用开关可注入(上游无 RECORDLY 类 env,源码实证;升级提示条预告"走 Hanxi 版本管理"):module.go:20-24
  - `no_idle_quit`:服务型常驻——无窗运行≠空闲,agent 会话可能进行中(rustdesk 先例):module.go:28-31
  - elevate:无(用户态)
- 方言预估:hanxi 2699 行非测试 Go。进不了 Spec:supervisor wait 退出分类/externalSettle 500ms 树级静默(instance.go:20-22)、GitHub 响应截断识别+降页重试(remote.go:114-139)、stale-if-error 缓存(remote.go:203-221)、hostfeed 资产矩阵展示层(remote.go:315-323)、唤窗双通道裁决逻辑(service.OpenWindow)。
- 特殊事实:asset 名里的 "Setup" 只是上游 artifactName 模板字样,**不是安装器**——机械判名(Classify)会误标 installer,形态以安装链取证为准(解包直启):version/models.go:33-38;win zip ~180MB,fetchBudget 20min:manager.go:31。

---

## papertodo · PaperTodo(桌面便签)

- source: `Github{owner:"snownico0722", name:"PaperTodo"}`(papertodo/version/remote.go:24-25);API 镜像组同 paseo:remote.go:42-47
- asset: **裸 exe 双变体**(PortableExe,单文件绿色程序;module.go 包注释)
  - 匹配规则(原 regex,百工侧转 glob):`(?i)^papertodo-v(\d+(?:\.\d+)*)-win-x64-(self-contained|no-runtime)\.exe$`:remote.go:61
  - **精确锚定原因**:win7BestEffort 变体形如 `PaperTodo-v3.31-win7BestEffort-win-x64-self-contained.exe`(win7 段插在版本号后),后缀兜底会误纳:remote.go:55-60
  - 变体常量:`self-contained`(内嵌 .NET 10,~71MB)/ `no-runtime`(框架依赖,~2.4MB,需系统 .NET 10 桌面运行时):version/models.go:9-10;`RequiresDesktopMajor="10"`:models.go:15
  - 依赖探测(进不了 Spec 的运行时判定):直读磁盘 `C:\Program Files\dotnet\shared\Microsoft.WindowsDesktop.App`,不依赖 dotnet CLI:version/dotnet_windows.go:13-20
  - 双变体不齐的 release 不入列:remote.go:186-196
- layout: **单版本覆盖固定目录** `versions/papertodo`(installDirName):manager.go:23、设计说明 manager.go:57-63——数据文件(data.json、note-assets.lmdb、plugins/)恒在 exe 同目录,多版本目录=每次切换都要迁移用户内容,故刻意不用 Tree 模型:manager.go:61-66
  - anchor:`PaperTodo.exe`:manager.go:22
  - fallback:无;覆盖升级用 `.bak` 旧 exe 备份+失败回滚:manager.go:26
- process: exe=`PaperTodo.exe`(manager.go:22)
  - args:**命令词表信使协议**——空参数默认 show;词表 `show|open / hide / toggle / new-todo|todo / new-note|note|paper / exit|quit`(上游 src/StartupCommand.cs):instance/prober.go:22-25;百工侧实际使用:唤窗 `show`(instance/instance.go:136)、收拢 `hide`(145)、Quit 优雅通道 `exit`(101,经 SetQuitHook 收进内核 grace)
  - window_class:未知(WPF,无实证类名;本模块不靠类名判定)
  - mutex:`PaperTodo-SingleInstance-Mutex`——**裸名无 Global\ 前缀=会话 Local 命名空间**,同用户同会话 OpenMutex 可见(上游 `new Mutex(true, name)` 源码实证):instance/probe_windows.go:11-14
  - messenger:**WinCommand + NamedPipe**——WPF SingleInstanceHelper:第二实例把命令行参数经命名管道 `PaperTodo-SingleInstance-Activate` 转发主实例后自退(prober.go:20-22);信使刻意不 Wait/不进 Job,Start 后立即 Release:instance/messenger.go:11-19
  - JobObject:KILL_ON_JOB_CLOSE,"不随 Hanxi 关闭"开关经 SetAllowKillOnClose 解除:prober.go:15-17
- update: `stable_only`——parseReleasesBody 构建期即剔除 draft/**prerelease**/非规范 tag:remote.go:163-165、176-178
  - 版本串噪声:tag 形如 v3.31 / v3.2.1 **2~3 段混用**,必须数值分段比较(字典序判 v3.3>v3.31):remote.go:49-52;历史上 v2.1rc1 类 tag 带 prerelease:true 双重过滤:remote.go:51
  - **摘要降级链(家族唯一)**:集成实证期上游资产全无 digest(GitHub 2026-09 才回刷),故**不做"digest 缺失即剔除"硬过滤**——在场走内核 Fetch 硬校验,缺失走"字节数+MZ+PE 版本核对+sha256 指纹存档"降级链:models.go:23-26、remote.go:167-170
- quirks:
  - `data_relocate`:不适用(数据恒在 exe 同目录=托管目录内,卸载/覆盖必须原地保留 data.json):manager.go:25、service.go:249
  - external_instances:OpenMutex 探测不区分归属,外部主实例在场时自有拉起竞速同 paseo 家族分类
  - elevate:无;无空闲自动退出(桌面便签常驻环境型,prober.go:27-28)
  - 就绪超时的 no-runtime 专属提示文案(缺 .NET 运行库是最常见死法):service.go:579-583
- 方言预估:hanxi 2404 行。进不了 Spec:.NET 桌面运行时磁盘枚举(dotnet_windows.go 全文件)、双变体选择/持久化偏好(service.go:152-166、store.go)、digest 缺失降级下载链(manager 内 downloader 接缝 manager.go:44-47)、变体中文文案层。
- 特殊事实:单 exe 裸文件形态使"下载资产=安装产物",无解包步骤;落盘 sha256 指纹写进账本做审计/篡改感知:models.go:54。

---

## bili23 · Bili23 Downloader(B 站视频下载器)

- source: `Github{owner:"ScottSloan", name:"Bili23-Downloader"}`(bili23/version/remote.go:24-25);API 镜像组同前:remote.go:38-43
- asset: **PortableZip**
  - 匹配规则(非 regex,两级判据,百工侧转 glob):先精确 `bili23-downloader_<ver>_windows_x64_portable.zip`(lower 全等),兜底后缀 `_windows_x64_portable.zip` + 名字含版本号——天然排除 installer(.exe)、win7 变体(_for_win7)、AppImage/rpm/deb/dmg:remote.go:117-138
- layout: tree_prefix=`bili23_`(manager.go:26-28,多版本隔离目录)
  - anchor(三锚点):`Bili23.exe` + `_pystand_static.int` + `script/main.py`:manager.go:19-21、拒装判据 manager.go:264、439-443
  - fallback(导入链):用户选中解压出的外层目录时自动下钻官方顶层目录 `Bili23-Downloader/`:manager.go:461-470;解包侧同名包装目录收割展平:manager.go:22、56
- process: exe=`Bili23.exe`(Python-Static 静态解释器改壳,GUI 子系统,进程常驻;PE 里其实是 pythonw 改名壳):manager.go:19
  - args:无参拉起:instance/instance.go:135
  - window_class:**无固定类名**(Qt 动态注册类名不可依赖):probe_windows.go:15;窗口探测=EnumWindows+PID 归属过滤(可见+标题)
  - mutex:`B096F0C1-D105-4EF9-86E1-5E87DA884EA4`——上游 src/main.py APP_MUTEX_NAME CreateMutexW 持有,**与 Inno Setup 安装向导 AppMutex 同一 GUID**(setup.iss 实证):probe_windows.go:13-17
  - messenger:**QLocalServer 信使**——主实例监听 `bili23_downloader_single_instance`,二次无参拉起写 `activate` 命令唤醒主窗口后自行退出(上游 src/main.py 实证):prober.go:10-12、instance/instance.go:185-205(信使不 Wait 不进 Job:190-191)
- update: 列表保留 pre 标记(IsPre=r.Prerelease,remote.go:198),CheckUpdate 只取 stable:bili23/version/check_update.go:23-34
  - 版本串噪声:上游存在 `v2.00.7` **前导零变体**——tag 过滤只做"纯数字三段"结构闸、不做语义解析:remote.go:45-49;目录名允许前导零:manager.go:33-34
  - **PE FileVersion 恒为 Python 版本号,绝不可用作应用版本**:应用版本硬编码在 `script/util/common/config.py` 的 `app_version = "X.Y.Z"`,导入探测 regex `app_version\s*=\s*["'](\d+\.\d+\.\d+)["']`:manager.go:36-40
- quirks:
  - Quit **三态结果**(家族独一份):WM_CLOSE 后上游 closeEvent 按用户"关闭窗口"设置分派(EXIT/MINIMIZE/ALWAYS_ASK),故 exited / hidden(收入托盘)/ windowUp(弹窗询问中)如实上报,**Quit 不做 JobObject 强杀兜底**——下载器强杀中断在途任务,强杀仅在用户显式 Stop:prober.go:16-20、instance/instance.go:27-42、207-240
  - FFmpeg 转码子进程树归 JobObject:prober.go:5-7
  - 无空闲自动退出(外部无法感知任务活跃度,误杀代价高):prober.go:19-20
  - 导入防呆:禁从 Hanxi 自家托管目录导入(自我复制孤儿目录):manager.go:471-475;版本探测失败导入兜底 `imported-<sha256前12hex>`(历史时间戳形态继续收纳):manager.go:42-44
  - 低版本 Windows 异常退出文案引导"Win7 兼容版"(需 Win10 1809+):instance/instance.go:476-479
- 方言预估:hanxi 2478 行。进不了 Spec:Quit 三态分类状态机、config.py 版本正则探测、closeGrace 双阶段观察、QLocalServer 信使语义 Spec 只能记"二次无参拉起"事实、失败文案层。
- 特殊事实:`Bili23.exe` 不是常规 PE 应用而是改壳解释器——**exe 自哈希入账仅供诊断,布局正确性由三锚点背书**(zip 缺 main.py 照样跑不起来):manager.go:264、269。

---

## piclite · PicLite 图轻(图片/GIF 压缩)

- source: `Github{owner:"amiaoapp", name:"PicLite"}`(piclite/version/remote.go:24-25);API 镜像组同前:remote.go:38-43
- asset: **Msi**(Tauri/WiX 产物)
  - 匹配规则(非 regex,两级判据,百工侧转 glob):先精确 `piclite_<ver>_x64_en-us.msi`(lower 全等),兜底后缀 `_x64_en-us.msi` + 含 `_ver_`——天然排除 arm64 msi / *-setup.exe / dmg / deb / AppImage:remote.go:122-138
  - **选型史实**:上游 `PicLite-<ver>-setup.exe` 是 **perMachine NSIS,需提权+写卸载注册表,被否决**;现行取 MSI 走 `msiexec /a` 管理提取免管理员:module.go:8-9、version/models.go:10、remote.go:118-119
  - **待裁漂移**:自 v1.8.6 起上游并发 Windows portable zip,旧注释"不发便携 zip"已过时;切 zip 可去 msiexec 依赖,属产品决策**登记待裁未擅动**:remote.go:116-117
- layout: tree_prefix=`piclite_`(manager.go:28-30,多版本隔离)
  - anchor:`piclite.exe`(MSI 内单文件,Tauri 静态链接):manager.go:25、布局自检 manager.go:440-443
  - fallback:MSI 管理映像布局收割——**不硬编码 `<stage>\PFiles\PicLite` 层级**,findPayloadDir 递归定位含 exe 的目录后 copyTree 平铺(PFiles 是 Installer 对 ProgramFiles 的固定字面映射不受语言影响,PicLite 子目录名跟随 WiX INSTALLFOLDER):manager.go:390-397、486-487;映像根部自动复制的源 .msi 副本随 stage 丢弃:manager.go:396
  - 附加账本:`msi-extract.json`(提取来源细节;内核 Meta 定形无自由字段,Source 枚举只有 remote|imported 不扩第三值):manager.go:31-37
- process: exe=`piclite.exe`;args 无
  - window_class:tauri 单实例消息窗口类 `-sic`/名 `-siw` **不可当主窗口判据**——插件创建 -siw 恒置 WS_VISIBLE(靠 LAYERED 隐形),IsWindowVisible 恒真失真;主窗口判定改"按 PID 顶层窗口:可见+非 WS_EX_TOOLWINDOW+尺寸≥80×80":probe_windows.go:73-107、prober.go:26-30
  - mutex:`com.piclite.desktop-sim`——tauri-plugin-single-instance 命名规则 `{identifier}-sim`(identifier=com.piclite.desktop,未启用 semver 特性则跨版本恒定):probe_windows.go:15-20
  - messenger:**WM_COPYDATA 信使**——二次无参拉起经插件回调**无条件 show+focus** 主窗口;外部实例场合任一已装 exe 皆可充当:instance/messenger.go:8-12
  - 退出:**无优雅通道**——上游 CloseRequested 一律 prevent_close+hide 驻托盘、ExitRequested 未置 quitting 标志被 prevent_exit 拦截、无 -quit CLI;QuitHook 恒即时返错→内核跳过 grace 直接 JobObject 强杀;绝不向 -siw 投 WM_CLOSE(只会拆掉单实例协议载体):prober.go:20-25
- update: 列表保留 IsPre 标记(remote.go:199),CheckUpdate 只取 stable:piclite/version/check_update.go:23-34
  - 版本串噪声:**目录令牌与 Release.Version 均保留 `v` 前缀**(Version: r.TagName,remote.go:197)——与家族"入库剥 v"不同,别照抄兄弟模块;plainVersionRe 校验的 x.y.z 则不带 v:manager.go:42-43
- quirks:
  - `idle_quit`:**空闲自动退出**——无 Hanxi 发起操作且无可见用户窗口 3 分钟即退(30s 巡检),仅退自家托管实例:service.go:33-34、121-136、143-149
  - `single_instance_global`:tauri 插件锁,托管与外部实例同互斥体互斥
  - 数据:%APPDATA%\com.piclite.desktop(配置 app-profile.json),导入仅迁移 exe 不动数据:service.go:36-37、398
  - msiexec 外部进程:客户端返回与安装服务落盘理论有间隙,10s 防御轮询:manager.go:53-58;取消边界——msiexec 是不可中断的外部 Installer 调用:manager.go:196-198
  - WebView2 子进程树归 Job:prober.go:32-34
- 方言预估:hanxi 2373 行。进不了 Spec:`msiexec /a` 管理提取执行链(runMSIAdminInstall/buildMSIExtractCmd 注入防护,manager.go:390、60-67)、窗口形态自实现判据、空闲巡检器、导入白名单。
- 特殊事实:唯一"托管安装却不真装"的 MSI 形态——msiexec 只当解包器用,不写注册表不真安装;msiExtract 接缝刻意不进 artifact 内核(策略族阈值 ADR-0002 §3):manager.go:60-63。

---

## recordly · Recordly(录屏工具)

- source: `Github{owner:"webadderallorg", name:"Recordly"}`(recordly/version/remote.go:24-25);API 镜像组同前:remote.go:46-51
- asset: **NSIS 安装器(InstallerOnly 语义——下载后必须跑安装器)**
  - 资产名恒定裸名(非 regex,等值比对+排除,百工侧转 glob):`recordly-windows-x64.exe`(electron-builder artifactName `${productName}-windows-${arch}.${ext}` 固定,实测 46 个 release 全量一致;无 arm64 Windows 变体):remote.go:33-36、findInstallerAsset 129-135(同名排 .blockmap;mac 的 `x64.zip` 陷阱注释同族点名:remote.go:126-128)
  - 第二只眼:官方随包 `SHA256SUMS.txt` 交叉比对(清单缺失降级单一官方源;比对基准用内核 Fetch 已双核的 digest,免对 214MB 重哈希):remote.go:38-40、manager.go:158-159
- layout: **单版本固定目录** `versions/recordly`(installDirName):manager.go:24
  - **单目录根因(上游约束,非偏好)**:electron-builder NSIS oneClick 启动时按 **HKCU 卸载注册表 InstallLocation** 静默卸载"上一个安装"——多版本共存=每装一版抹掉其他版本目录;切换版本=重新安装:manager.go:30-36
  - 刻意不进 artifact.Tree(`<entry>_<version>` 模型表达不了覆盖单目录,无 staging 可登记,装配根背书清理面因此不含 recordly):manager.go:36-42
  - anchor:`Recordly.exe`(非空)+ `resources/app.asar`:manager.go:23-24、311-313
- process: exe=`Recordly.exe`(recordly/instance/probe_windows.go:14)
  - args:无参;Env 注入:`RECORDLY_DISABLE_AUTO_UPDATES=1`(updater.ts 实证官方开关,阻止 electron-updater quitAndInstall 按注册表覆写托管目录):service.go:39-41、483
  - window_class:Electron 通用 `Chrome_WidgetWin_1` 不能当身份(prober 注释与 paseo 同纪律):instance/probe_windows.go:45-48、close_windows.go:27-28
  - window_title_like:判据"可见+带标题",录制 HUD 浮层在场同样命中(录制中绝不空闲退出):probe_windows.go:42-44
  - mutex:无命名互斥体(Electron requestSingleInstanceLock 按 userData 派生,打包态强制启用):prober.go:8-10
  - messenger:**Electron second-instance(二次无参拉起)**——主实例 restoreWindowSafely(show+moveTop+focus),信使自身 app.quit;信使不注入 DISABLE_AUTO_UPDATES(拿不到锁即退,不进主流程):instance/messenger.go:8-19
  - 退出:WM_CLOSE grace **3s** + JobObject 强杀兜底:instance/instance.go:26-31、167-179
- NSIS 安装链(百工侧最要的形态事实,recordly/version/nsis_windows.go):
  - 静默命令 `installer.exe /S /D=<targetDir>`;**两个反直觉硬约束**:① `/D=` 必须命令行**最后一个参数且路径不带引号**(Go 默认 argv 拼接会给含空格路径整体加引号,NSIS 取"/D=后整段"把尾引号算进目录名→显式原始命令行绕开):nsis_windows.go:31-35、46-49;② 安装前必须过 foreignInstallLocation 卫兵——HKCU 卸载注册表若指向用户自装副本(不在托管目录),oneClick 静默卸载会连带抹掉用户安装:%APPDATA%\Recordly 数据不受影响但程序目录消失:nsis_windows.go:36-38、93-100
  - 安装超时 15min CommandContext 真杀(此前"超时文案"是死代码):nsis_windows.go:41-58
  - 退出码语义分类:1223=UAC 取消 / 5=拒绝访问 / **0xC0000005=安装器崩溃**(未签名+杀软注入,非文件占用;sha256 四层已背书完整性)/ ≥0xC0000000 其余=系统异常终止 / 其他非零=运行中实例锁文件:nsis_windows.go:63-90
  - 装后清理桌面快捷方式(用户可绕过 Hanxi 启停;best-effort 含公共桌面):nsis_windows.go:136-146
- update: `stable_plus_pre`——tag `^v\d+\.\d+\.\d+(?:-[0-9A-Za-z][0-9A-Za-z.\-]*)?$`,beta 通道(v1.3.5-beta.2)是真实可用发布,IsPre=Prerelease∥tag含'-',通道裁剪在缓存 get(includePre):remote.go:56-61、225-233、manager.go:81-85;CheckUpdate 只 stable:version/check_update.go:20-31
  - 版本串噪声(重点):**Windows PE FileVersion 承载不了 `-beta.N`**——electron-builder 抹平为 1.3.5,已装 beta 版本唯一可靠来源是落盘 `hanxi-meta.json` 记的远程 tag:manager.go:133-147;beta tag 与 PE 版本"数值核心互认"(v1.3.5 vs v1.3.5-beta.2 接受):manager.go:363;CheckUpdate 比较需处理连字符退化字典序陷阱(同核心 stable 追平 beta 漏报、beta 领先误报引导降级):check_update.go:46-52
- quirks:
  - `idle_quit`:空闲 5 分钟自动退(30s 巡检;有可见窗口/录制 HUD 不触发):service.go:36-37
  - 数据:%APPDATA%\Recordly(userData,配置与录像恒在):service.go:43-44、dataDirName="Recordly"
  - 安装器**未数字签名**(0xC0000005 归因证据链):nsis_windows.go:70-73
  - "有 git tag 但 release 从未发布"事故(v1.3.4 空壳 tag,API 404)→ **数据源铁律:以 /releases 为准,绝不拿 /tags 匹配**:manager.go:198-201、remote.go:200-205 注释
- 方言预估:hanxi 2720 行。进不了 Spec:NSIS 安装器执行族(策略族未达入内核阈值,keyviz/piclite 同判先例 manager.go:44-46)、HKCU 注册表卫兵、快捷方式清理、SHA256SUMS 拉取比对、hanxi-meta 版本解析优先级链。
- 特殊事实:本模块是"NSIS 托管"孤例——**切换版本=重装**,与 zip 家族"切版本零成本"语义根本不同,Spec 的 layout 模型必须能表达"覆盖单目录+安装器执行"才装得下它:manager.go:30-36。

---

## guoheview · 果核看图(GuoheView,RAW 图片查看器)

- source: **`Site{feed_url:"https://rj.lovestu.com/download/gh_view", manifest_url:无}`**(非 GitHub;果核自建接口,无鉴权、**无历史列表**,GET 返回当前版本 JSON;`?channel=beta` 查测试通道):guoheview/version/remote.go:25-27、77-84;官网 `https://pic.ghxi.com`(前端入口;上游未开源,没有仓库页):remote.go:28、32-33
- asset: **PortableZip**,资产名含**中文字面量**——实测形如 `GuoheView_v3.2.7.98-便携版.zip`(JSON files[] 的 name/url/size/md5 四元组):remote.go:42-45
  - 匹配规则(非 regex,百工侧转 glob):首选 `.zip` 且名字含「便携版」;兜底 `.zip` 且不含 setup/安装包:remote.go:178-191;形态词表「便携」/portable→便携、「安装包」/setup→installer(仅存世 Windows,hostfeed.Classify 对本产品实证):remote.go:149-172
- layout: tree_prefix=`guoheview_`(manager.go:30-32,多版本隔离,目录 `guoheview_3.2.7.98`)
  - anchor:`GuoheView.exe`(非空 regular;自研解码内核经 ghde.dll 等同目录 DLL 加载):manager.go:25、382-414
  - 第二语义锚:`portable.ini` 便携标记——**缺失即按损坏跳过**(意味实例会把配置写进 %APPDATA%,破坏托管隔离):manager.go:26、ListInstalled 100-110;下载链 Commit 前**补写**该文件(官方语义开关):manager.go:263-271、420-429
  - fallback:官方 zip 顶层 `GuoheViewPortable/` 包装目录收割展平(exe 所在目录为 payload 根,根外杂质不带入):manager.go:334-374
- process: exe=`GuoheView.exe`;args 无
  - **多实例应用(家族唯一)**——二次无参拉起得到独立新窗口(两进程并存);候选命名互斥体(GuoheView / MagicView / {id}-sim 等)OpenMutex 实测全部 ERROR_FILE_NOT_FOUND,**不存在可依赖的单实例锁**:instance/prober.go:9-13
  - mutex:无(同上)
  - window_class:`UiCore_Window` 是果核 core-ui 框架**共享类名,严禁用作 FindWindow 条件**(多实例与兄弟应用全撞车):prober.go:15-16、probe_windows.go:19-20;身份判据=进程名 + EnumWindows 归属过滤
  - window_title_like:判据"可见+带标题";唤窗按自有 PID 收敛(FocusMainWindow),外部实例 FocusAnyWindow 尽力而为:prober.go:28-31
  - messenger:**无信使语义**——在跑→Win32 直唤;没跑→直接拉起新托管实例:prober.go:13-17
  - 退出:关窗即退(实测 WM_CLOSE 后 3s 内实例数归零)+ 宽限 + JobObject 兜底(与 piclite"关窗藏托盘只能强杀"相反):prober.go:17-19
- update: `stable_plus_pre`(接口只发当前版,列表**至多两条**:stable + 比 stable 更新的 beta;历史版本无法远程获取是上游特性):remote.go:207-232(get 拼 fetchChannel×2 + `buildOf(beta)>buildOf(stable)` 判据)、manager.go:74-76;IsPre=channel=="beta":remote.go:139;CheckUpdate 只 stable:version/check_update.go:25-34
  - 版本串噪声:**四段号** `version + "." + version_code`(如 3.2.7.98),归一 regex `^\d+\.\d+\.\d+\.\d+$`:remote.go:39、118-122;入库带 v 前缀(`Version: "v"+build`):remote.go:137
  - **摘要弱链(家族唯一)**:官方哈希只有 **MD5**(32 hex),内核 artifact.Fetch 以 SHA-256 为唯一信任根不放宽(ADR-0002 §5 薄适配器裁定)——bespoke 下载链保留:MD5 必检+HTTPS+字节数+zip entry CRC32+解压布局自检四层兜底,弱摘要仅作完整性不作发布者信任:manager.go:44-51、remote.go:128-131、downloader.go:19-31;无 GitHub 镜像生态可回退,"候选 URL 列表"退化为同源多轮重试:downloader.go:27-31
- quirks:
  - `data_relocate`:**不适用**——portable.ini 在场时 config.ini 落 exe 同目录(程序只读不改):manager.go:26
  - `external_instances`:5s 轮询进程名校正 external/stopped;external 不越权强杀(用户自开窗口归用户,仅人性化指引):service.go:86、445
  - 自动更新:config.ini [update] 仅 min_check_interval 节流键、**无官方关闭开关**(实测键表);内置 GuoheView-Updater.exe 只在用户应用内点击后拉起,子进程由 JobObject 继承兜底;不越权改写上游配置键:prober.go:22-26
  - `no_idle_quit`:多实例模型下"托管进程活着=窗口开着=用户在看图",空闲退出只打断浏览:prober.go:20-22
  - elevate:无
- 方言预估:hanxi 2487 行。进不了 Spec:bespoke MD5 下载链(重试+取消)、双通道接口拼表+beta 数值比较、portable.ini 补写与损坏判定联动、中文资产名判型。
- 特殊事实:**Spec 的 source 字段首个非 Github 案例**——Site 源无 manifest、无分页、无历史,远程表"至多两条"是接口特性不是实现缺陷;资产名含中文「便携版」,glob 化时注意大小写与括号变体容错(remote.go:179-181)。

---

## mangodisk · MangoDisk原版GUI（存储分析/清理/系统工具）

- source: `Github{owner:"harry0703", name:"MangoDisk"}`(mangodisk/version/remote.go:23-24);API 镜像组:remote.go:32-38;下载镜像 4 源:downloader.go:14-22
- asset: **裸 PortableExe**(单文件便携版)
  - 匹配规则(非 regex,lower 全等,百工侧转 glob):`MangoDisk-<ver>-windows-portable.exe`(ver 剥 v):remote.go:107-115
- layout: tree_prefix=`mangodisk_`(manager.go:28,落位令牌剥 v 后 x.y.z,目录形状零漂移):manager.go:26-28
  - anchor:exe 以**与版本无关的定名**落盘:`MangoDisk-windows-portable.exe`(上游资产名剥版本段;ResolveExe 确定性寻径,历史目录以随行 meta 的 assetName 双轨兼容):manager.go:20-24
  - fallback:无(单 exe 无解包);导入同样归一定名复制:manager.go:310、336
  - 模块账本:`meta.module.json`(完整性巡检基线:官方/安装摘要、期望/装机大小、PE 身份、导入来源——超内核 meta.json 通用形状):manager.go:30-34
- process: exe=`MangoDisk-windows-portable.exe`
  - args:无
  - window_class:无实证类名;tauri 插件消息窗口类/名用于信号窗定位(见下),不作主窗口判据
  - mutex:`app.mangodisk.desktop-sim`(tauri-plugin-single-instance {identifier}-sim):instance/probe_windows.go:14
  - 信号窗口:类 `app.mangodisk.desktop-sic` + 名 `app.mangodisk.desktop-siw`,**FindWindowW 双条件定位隐藏信号窗口→GetWindowThreadProcessId 取主实例 PID**(external/自有按 PID 区分是内核原生语义):probe_windows.go:15-16、26、43-47
  - messenger:tauri WM_COPYDATA 式二次拉起(无参,插件回调 show+focus;与 PicLite 同族但 MangoDisk 有信号窗 PID 可问,归属更可靠):instance/messenger.go:8-12、prober.go:22-27
  - 退出:WM_CLOSE 优雅钩子(内核 Stop grace 内**经信号窗 PID**投递)+ JobObject 兜底;WebView2 子树归 Job:prober.go:15-19、30-31
- update: `stable_plus_pre`(列表保留 IsPre 标记 remote.go:165;CheckUpdate 只 stable:mangodisk/version/check_update.go:25-34);tag 严格 `^v\d+\.\d+\.\d+$`:remote.go:30
  - digest:GitHub asset.digest,**sha256Re `^[0-9a-f]{64}$` 格式闸后才入列**:remote.go:31、160-162
- quirks:
  - **PE 身份校验**(download/import/巡检三处共用):debug/pe 核 x64 机器型 + 版本对齐,`validateExecutable(path, wantVersion)`:manager.go:5、76、154、475;装机字节数与 release 声明对齐断言:manager.go:266
  - elevate:无;数据:%APPDATA% tauri 标准目录(未见改道注入,未知细节)
  - `imported-` 兜底:**无**——目录令牌只收 plainVersionRe x.y.z(无导入兜底分支,与多数家族模块不同):manager.go:39
- 方言预估:hanxi 2085 行。进不了 Spec:PE 身份校验链(debug/pe 读机)、信号窗 PID 归属探针、模块侧巡检账本 meta.module.json 形状、findPortableAsset 的 ver 一致性核验。
- 特殊事实：本模块托管MangoDisk原版GUI，扫描、清理、卸载与系统设置在上游窗口完成（源仓internal/modules/mangodisk/module.go）；不是网盘挂载模块，也不重建百工清理引擎。资产名含版本而落盘名不含，二者须区分。

---

## douzy · Douzy 全能下载器(抖音/TikTok/YouTube/Telegram/X)

- source: `Github{owner:"jiji262", name:"douyin-downloader"}`(douzy/version/remote.go:23-24);API 镜像组:remote.go:37-42;下载镜像 4 源:downloader.go:14-22
- asset: **NSIS 安装器(仅交付不托管——"下载+交还+一键拉起安装向导"即全部分际)**
  - 匹配规则(非 regex,Contains 族,百工侧转 glob):`.exe` 后缀 + 名含 `douzy-setup` + 含版本号 + 不含 blockmap:remote.go:131-142
- layout: tree_prefix=`douzy_`(dirPrefix="douzy_",manager.go:18;目录 `douzy_X.Y.Z` 存**安装包原文件**,非解包落位)
  - anchor:目录内 `*.exe` Glob 回退寻径(安装包原名保留,无定名归一):manager.go:111-117;账本 `meta.json`:manager.go:19
  - fallback:无;**本模块不做本地导入**(dirNameRe 无 imported- 分支):manager.go:25-26
- process:**无进程托管**——无 instance/ 目录、无 ResolveExe/启停/探测:exe/window_class/mutex/messenger 全部 **不适用**:
  - 理由(硬伤三连):桌面版**内测期**、Electron 壳**源码未公开**、Windows **仅 NSIS 安装版无便携 zip**——托管启停/探测/唤窗没有可靠契约,停在"版本+下载"边界不背内测黑盒运行期风险:douzy/module.go:7-13、service.go:25-28
  - 唯一"进程动作":LaunchInstaller 交互式拉起上游 NSIS 向导,**发射后不管**(不注入静默参数、不接管安装结果;"安装结果本模块无从得知"):service.go:145-162;刻意不走 explorer.exe「执行」语义(markeron 事故教训):service.go:182
- update: 列表保留 IsPre 标记(remote.go:211);**无 check_update.go——不实现 extapi.UpdateChecker(无更新雷达)**:module.go 全文无 CheckUpdate
  - 版本串噪声:tag 前缀 `desktop-vX.Y.Z`(主仓库混合 Python CLI 源码,只认 desktop-v 前缀桌面版),入库规范成 `vX.Y.Z`、Tag 字段保留原始值拼下载 URL:remote.go:46-48、186-208;downloader 注释:version 参数须传上游原始 tag:downloader.go:13
  - 校验三件套:官方 sha256(GitHub digest)+ 字节数 + **PE MZ 魔数断言**(裸安装包无 zip 布局可自检,MZ 是"非 HTML 错误页/截断残片"最低断言):manager.go:136-138、downloader.go:186-195
  - bespoke 下载链(未委托 artifact.Fetch;~147MB 单文件,无断点续传,每轮每源从头重下;ctx 全程贯穿):downloader.go:24-40
- quirks:
  - `hidden_default`:无(纯交付模块)
  - OnInit/OnDestroy 空实现,无后台协程:module.go:60-63
  - 卸载=删已下载**安装包目录**,不触已装程序:service.go:167
- 方言预估:hanxi 1046 行(家族最小)。进不了 Spec:bespoke 多源重试下载器、取消贯穿读循环、"仅版本管理"边界本身(Spec 需能表达"无 process 段"的模块形态)。
- 特殊事实:**百工 Spec 结构的试金石**——若 Spec 强制 process/layout 段非空,本模块无处安放;它证明"托管"谱系里存在纯下载形态,Spec 应允许 process 段整体缺席。

---

## heukms · HEU KMS Activator(激活工具)

- source: `Github{owner:"zbezj", name:"HEU_KMS_Activator"}`(heukms/version/remote.go:23-24);API 镜像组:remote.go:40-45;下载镜像 4 源:heukms/version/downloader.go:10-18(侦查期实测 release-assets 域名间歇 DNS 失败,多镜像是必需非锦上添花:downloader.go:5-9)
- asset: **Rar5**(百工 spike S3 已验 rar-rs 路线;hanxi 侧用 nwaples/rardecode,纯 Go、BSD-2-Clause、零传递依赖,实测解出产物哈希与上游包内更新日志逐版公布值一致:module.go:11-14)
  - 匹配规则(非 regex):首个 `.rar` 扩展名资产(equalFold 扩展,不校验名):remote.go:125-131
  - **iso 不解析**:上游 iso+rar 双发,iso 真实内容在 UDF 侧(go-diskfs 无 udf 实现、系统 bsdtar 同样读不到):remote.go:118-124、manager.go:56-58
  - zip 时代(≤40.0.0 发 zip)一律不收——三年前的版本不支持新系统与新版 Office,纳入只造"能装但没用"假选项:remote.go:121-124
  - **rar 未加密**(实测空密码即解;包内"解压密码 HEU168"是作者信息栏文字非密码,故不接密码参数,真遇加密包让 rardecode 读阶段如实报错):unpack_rar.go:5-9
- layout: tree_prefix=`heukms_`(manager.go:38-39,多版本隔离;activeVersion 以**无前缀形态** 64.0.0 入库——上游 tag 本就不带 v:store.go:15)
  - anchor(关键):**锚点是"HEU_KMS_Activator"版本前缀,非定名**——上游主 exe 文件名**随版本漂移**(实测 HEU_KMS_Activator_v64.0.0.exe),exeNamePrefix 大小写不敏感前缀匹配既是导入定位判据也是进程探测判据,**导入与运行都必须保住原名**:manager.go:24-27、findHostedExe 前缀闸 497-509(目录内多枚可执行→拒)
  - 身份闸:PE VERSION 的 FileDescription 前缀 `HEU KMS Activator`(productHint)把关"导入的确实是这个工具":manager.go:29-33
  - fallback(导入通道):挂载 iso 手取 exe / 收装机主已有主程序——"不解析 iso 路线下最顺手一径"是**挂载后虚拟光驱根目录**:manager.go:66、347
  - 解包安全闸(zip 家族 ZipSlip/炸弹/CRC 等价物):条目名清洗平铺假设(#108 实测上游 5 条目全在包根)、单条目 ≤64MiB / 总量 ≤128MiB、exe 必须唯一否则拒整包、**CRC 在 rardecode 里读满才结算→先写 .partial 读到 err==nil 才 rename**:unpack_rar.go:11-21、33-36、planRarUnpack 52-90、sanitizeRarName 99
- process: exe=`HEU_KMS_Activator_*.exe`(原名保留,相对落位根):manager.go:404
  - args:无
  - window_class:未知(闭源无法静态取证;唤窗走 EnumWindows 按 PID,不依赖类名)
  - mutex:**无(放弃 OpenMutex)**——上游闭源(master 只剩两份 PDF 与 19 字节 README)且代码段 UPX 压缩,互斥体名静态取证不可得,外部实例无从复现名称;探测=Toolhelp32 进程快照按**前缀** HEU_KMS_Activator 命中(精确名一升级就瞎;litemonitor/FlClash 同策略):instance/prober.go:5-10、instance/probe_windows.go:12-17、39
  - messenger:**不用二次拉起信使**——单实例契约无法实证,二次拉起可能另开新实例而非唤回原窗;唤窗=按 PID Win32 直操作(SW_RESTORE+借权置前台),自有/外部通用:prober.go:16-19
  - **elevate(硬事实)**:manifest `requireAdministrator` uiAccess="false"(PE 资源 MANIFEST/1/2052 实证)——未提权父进程 CreateProcess 直得 **errno 740 且系统不代弹 UAC**;文案改写 elevateHint 须在 Start wrapper 收口(RPC 错误通道与快照 Error 两条展示路径都要带上"一键提权重启"关键词,漏一条按钮就丢):prober.go:21-24、close_windows.go:20-24、54-71、instance/instance.go:74-75、143-145、heukms/module.go:16-18
  - 外部管理员实例:UIPI 隔离,未提权 Hanxi 无法置其前台,文案引导"以管理员身份重启 Hanxi":service.go:397
- update: `stable_plus_pre`(IsPre=r.Prerelease 保留:remote.go:205;CheckUpdate 只 stable:heukms/version/check_update.go:31-40)
  - 四条入选闸(draft / tag 非纯三段数字(24.4.1RP/24.4.1Beta 丢弃)/ 无 rar / 无 GitHub digest——**digest 实测 63.1.0 前为空**,无摘要不入列防"看得见点不动"行):remote.go:48-50、180-196
  - 版本串噪声:tag **无 v 前缀**(64.0.0),入库同形:remote.go:48-50、203
- quirks:
  - `single_instance_global`:未知(无 mutex 可证);external:进程名探测覆盖外部实例
  - Defender 拦截风险如实呈现(上游后期闭源、主程序无代码签名,实时保护大概率删除文件——前端提示条+异常退出文案都写明):module.go:40-42
  - 零上游干预:不播种/不改写任何配置文件(选项全在上游界面;托管只做启停+版本台账):prober.go:25-26
  - "随 Hanxi 一起关闭"默认 false 独立存活(service 层 DetachFromJob 表达):prober.go:29-30、store.go:22
  - Job 语义不依赖"上游是否派生子进程"(闭源+UPX 无法静态取证):prober.go:28-30
- 方言预估:hanxi 2660 行。进不了 Spec:RAR5 解包器本体(rardecode 三方依赖刻意不进共享内核——"通用化要等第二个消费者",unpack_rar.go:3-5)、740 特判的广播暂扣收口窗口(instance.go holdSpawnFail)、planRarUnpack 审阅纯函数、ReleasePagePrefix 逐版发布页链接(remote.go:36-38,手动取主程序落点)。
- 特殊事实:**全家族唯一 Rar5 形态**——百工 spike S3(rar-rs)已验可行;锚点设计照抄"前缀+版本漂移"事实,任何按定名的 glob/anchor 写法在此模块必瞎;`hostedForm=FormPortable` 的诚实标注纪律(rar 机械判型落 archive,形态事实靠代码取证,remote/models 注释)同样适用 rar-rs 侧:version/models.go:48-54。

---

## piik · Piik 屏幕分享(headless 服务器)

- source: `Github{owner:"TNTcraftHIM", name:"Piik"}`(piik/version/remote.go:27-28);API 镜像组:remote.go:62-68;下载镜像 4 源:downloader.go:15-31;响应截断识别+降页(perPageFirst=60/Small=20;实测总数 39 条 <60 零信息损失,注释只对本日负责):remote.go:31-40、111
- asset: **PortableZip**(Windows x64 便携)
  - 匹配规则(非 regex,裸名精确,百工侧转 glob):`piik-app-windows-amd64.zip`——**名字不含版本段、不随版本变化**(阶段 0 实证 19 连版稳定),精确比对天然排除 .sha256 sidecar(v1.2.0 起停发,且其可信度不参与任何校验链)与其他平台资产:remote.go:38-42、findPortableAsset 196-206
- layout: tree_prefix=`piik_`(manager.go:47-49;布局 `piik_1.2.0`——**目录名不带 v,展示版本号带 v**,manager.go:44-48)
  - anchor:`piik-app.exe`(非空):manager.go:20-22、469-471;**zip 根平铺,兄弟路径 runtime/ 双 exe 按 exe 所在目录相对解析——目录结构不可拆**,一切布局判定以此为前提:manager.go:20-22
  - 只看不拒的观察项:REVISION(内容读取记账、缺位记空串不拒装)、LICENSE、THIRD-PARTY-NOTICES.txt(2026-11-04 五版中央目录实测逐字一致):manager.go:24-40
  - fallback:无解包 fallback;导入=**整套迁移**(quicklook/everything 形制,runtime 子树+许可文本同搬,只搬主 exe=必炸半成品):version/importlocal.go:15-26
- process: exe=`piik-app.exe`(版本隔离目录内)
  - args:`--local --port <定值> --config <托管>/client.json --log-dir <托管>/logs`(阶段 0 实锤组参面单点拼装):instance/instance.go:269-279
  - env:`PIIK_CLIENT_GATE_NO_BROWSER=true`——机读模式总开关(stdout 打机读字段/stdin 收任意字节优雅停机/错误进 stderr 三件事全由它激活;同时闸掉上游自动拉浏览器,界面打开归 service OpenWindow):instance/instance.go:288-290、machine.go:8-24
  - window_class:**无窗口**(headless 控制台子系统;HideWindow+CREATE_NO_WINDOW 无黑框拉起):instance/child_windows.go:11-20、instance.go:331;"唤窗"语义等价物=系统浏览器打开 `http://127.0.0.1:<port>/`:machine.go:87-89
  - window_title_like:不适用
  - mutex:**无**(上游无单实例 mutex,8787 端口绑定即事实互斥;多实例可并存,同名进程在场即计入):instance/prober.go:11、probe_windows.go:13
  - messenger:无进程信使;**优雅停机通道=向 stdin 写任意字节**(上游内部 5s 预算收工),引擎 quitGrace=6s 覆盖后 JobObject 兜底(整树含 cloudflared/piik-capture 孙进程):instance/instance.go:30-35
  - 端口:默认 8787(instance.go:21),service 层"8787 起被占 +1 扫描 ≤10"试绑分配(net.ListenTCP 通配即绑即放——上游实听 0.0.0.0):service.go:82-88、518-519;就绪=端口回环拨测(TCP 握手即 LISTEN,400ms 超时)+进程双因子:probe.go:15-30、instance.go:127-131(刻意不在 Start 内等就绪)
  - 日志:stdout/stderr 双路泵进 1000 行环形缓冲(frpc 同值);**口令行 `Local access password: X` 明文进环前置换 `***`,快照账只记 PasswordSet 布尔**:instance/instance.go:23-26、machine.go:36-38、81-88
- update: `stable_only`——parseReleasesBody 构建期跳 draft/**prerelease**、且 **minHostedVersion=1.1.0 以下不入列表**(更早版本无机读模式,托管组参与退出通道全部失效,"装了也起不来——宁拒不猜"):remote.go:44-47、258-262;digest 过 sha256HexRe 格式闸:remote.go:75、269
  - **刻意不实现 extapi.UpdateChecker(仓内首例,主动裁决非欠账)**:上游日更风暴(22 版/14 天实登账)挂雷达=红点常亮轰炸;钉版本手动追,追不追由机主在版本管理页逐条手点;version 包比较链保留但不接线,后人勿当遗漏补票:module.go:6-13、service.go:464-465、912(注释警告:check_update.go:31 函数仍在)
- quirks:
  - `data_relocate`:**必须改道**——上游默认 %APPDATA%\Piik\client.json,不改道则数据外溢用户目录、删版本不干净;托管数据钉死 Hanxi 数据根 piik 子目录(client.json+logs 跨版本共享,卸载任何版本都不删数据、不提供删数据通道):instance/instance.go:60-64、service.go:90-93、917
  - `external_instances`:外部实例端口不可知(无 mutex 无从问)——候选=引擎账+默认 8787 去重拨测,external 快照给默认口是"通常占着 8787"事实的诚实表达:service.go:599、665、774
  - 网络暴露如实申明:piik 监听 0.0.0.0(同网段任何设备可访问本机分享服务与界面,LAN 邀请链接含内网 IP 原样转呈);公网邀请经 cloudflared 临时隧道(第三方边缘),隧道由 Web UI 侧发起、Hanxi 不代管不注入参数,只承担隧道子进程关进 JobObject 的回收义务:service.go:913-916
  - 子进程家族:piik-capture.exe/cloudflared.exe 异名孙进程**不得作为存在性判据**(可选载荷,仅 LAN 邀请/公网隧道开启时在场):instance/probe.go:10-14
  - errBusy:上一个受管进程未收口拒新启动(不隐式重启):instance/instance.go:42-44
- 方言预估:hanxi 3669 行(本组最大)。进不了 Spec:端口试绑分配器与双因子就绪、stdin 信令+环形日志+脱敏引擎、stdout 机读行解析(machine.go 全文件)、external 端口推断、浏览器唤起通道、"钉版本不挂雷达"的裁决本身。
- 特殊事实:**服务型骨架孤例**——无窗口无托盘无提权,"process.window_*"全段缺席而 args/env **有实值**(Spec 的 process 段要支持"命令行服务"形态而非只 Electron/桌面 GUI);托管下限 1.1.0 是**功能可用性**钉版(无机读模式=启停通道失效)而非质量偏好,Spec 需要一个 min_version 语义位:remote.go:44-47;历史教训回树证据:LICENSE/REVISION/NOTICES 曾被全钉成拒装硬条件,而上游从没有过 NOTICES 条目→远程下载链自 v1.6.5 起**没有任何版本装得起来**(校验解包全过、最后一步永久拒装)——条目名属上游文档惯例会随版漂移,拒装面必须收敛在"能不能跑"上:manager.go:29-40。

---

## 横向观察(波 0 集成决策输入)

1. **形态全集(本组 10 模块)——Spec 的 asset/layout 策略族至少要开 6 个口子**:
   PortableZip(paseo/bili23/guoheview/piik)、裸 PortableExe(papertodo/mangodisk)、**Msi+管理提取**(piclite)、**NSIS 静默安装+覆盖单目录**(recordly)、NSIS 仅交付(douzy)、**Rar5+前缀锚点**(heukms)。无两个模块的下载→落位链完全同构。
2. **heukms Rar5(百工 spike S3 已验 rar-rs)——锚点是版本前缀非定名**:上游主 exe 名随版本漂移(`HEU_KMS_Activator_v64.0.0.exe`,heukms/version/manager.go:24-27),进程探测与导入定位共用同一前缀判据(probe_windows.go:17);rar 解出的主程序必须**原名保留落位**(manager.go:404),anchor 语义在百工侧是"前缀 glob + PE FileDescription 闸(manager.go:29-33)+ 包内 exe 唯一性拒多"三件套,缺一即误纳。加密问题不存在:实测空密码即解,"解压密码 HEU168"是包内文字非密码(unpack_rar.go:5-9)——百工侧 rar-rs 同样不必接密码参数。CRC 时机陷阱照抄:错数据要在读到 EOF 才报,half-file 必须经 .partial→rename 两段落位(unpack_rar.go:18-21)。
3. **piclite MSI:托管≠安装**——`msiexec /a` 只当解包器(免管理员、不写卸载注册表),管理映像布局(PFiles/子目录)不可硬编码、按"含目标 exe 的目录"递归收割(piclite/version/manager.go:390-397);上游自 v1.8.6 已并发便携 zip,MSI→zip 的切换是**待裁产品决策**非 bug(remote.go:116-117)——百工侧若从 zip 起步,记一条"piclite 曾有 msiexec 提取形态"的演进史,别把 hanxi 现行判据当上游永恒事实。perMachine -setup.exe 被提权+注册表双否决(module.go:8-9、models.go:10):与 recordly 的 HKCU oneClick 是**两种不同的安装器之恶**。
4. **recordly NSIS 是"安装器执行"策略族的唯一完整样本**:覆盖式单目录由 HKCU 卸载注册表 oneClick 语义强制(manager.go:30-36)、`/S /D=` 必须是末参数且不可加引号(nsis_windows.go:31-35)、外部安装卫兵拦注册表指向用户自装副本(nsis_windows.go:36-38)、退出码分族解码含 0xC0000005=杀软注入崩溃非文件占用(nsis_windows.go:63-90)、装后删快捷方式(nsis_windows.go:136-146)、beta 版本 PE 承载不了靠 hanxi-meta tag(manager.go:133-147)。百工 Spec 若要表达 recordly,layout 需要"单目录+重装"变体、process 需要"安装时执行器"子段——这两处是 Spec 结构压力测试点。
5. **papertodo 双变体+命令信使**:单 release 双资产(self-contained ~71MB / no-runtime ~2.4MB)按用户偏好选择并持久化(models.go:9-10、service.go:152-166),no-runtime 有外部运行时依赖判定(.NET Desktop 10,dotnet_windows.go)——Spec 的 asset 段要支持"一版多资产+选择策略+运行时前置条件";信使是**带参数的命令词表**(show/hide/exit,papertodo/instance/prober.go:22-25、instance.go:101/136/145)经命名管道转发(probe_windows.go:11-14)——比其余模块的"无参二次拉起"高一个协议维度,messenger 字段需要 args 子段。另:它是全组唯一"digest 缺失走降级链"的模块(remote.go:167-170),百工侧若硬要求 SHA-256 信任根,历史版本表会清空——降级链是产品裁决不是实现欠账。
6. **piik 服务型+钉版本**:process 段首个"无窗口有命令行"形态(args/env/stdin 信令/端口即互斥,piik/instance/instance.go:269-290);`minHostedVersion=1.1.0` 是通道可用性下限非质量筛选(remote.go:44-47);更新雷达**主动不挂**(钉版本手追,module.go:6-13)——Spec 的 update 段要能表达"stable_only + 不追更 + 版本下限"三件事;数据改道(client.json/logs 钉进托管数据根)是服务型模块的第一义务(service.go:90-93)。
7. **信使协议全谱(供 Spec messenger 枚举)**:无参二次拉起族=paseo(openAdditional 新窗!禁 external 用,messenger.go:8-16)、recordly(second-instance 聚焦,messenger.go:8-13)、piclite/mangodisk(tauri WM_COPYDATA/信号窗,piclite messenger.go:8-12 + mangodisk probe_windows.go:14-16)、bili23(QLocalServer 写 activate,prober.go:10-12);命令词表族=papertodo(命名管道,见上);无信使族=guoheview(多实例,二次拉起=开窗)、heukms(契约无法实证,按 PID 直唤,prober.go:16-19)、piik(无窗)。"有 mutex"与"有信使"不绑定:paseo/recordly 有信使无 mutex(锁按 userData 派生),guoheview 两者皆无。
8. **探测通道决策树(百工侧 process.probe)**:命名互斥体 OpenMutex{bili23 GUID、papertodo/piclite/mangodisk 裸名/tauri -sim} > 进程名(±窗口)> 信号窗 FindWindowW 双条件{仅 mangodisk,可得 PID}> 进程名前缀{仅 heukms,防版本漂移}> 端口拨测{仅 piik}。UPX/闭源/锁按 userData 派生是三大"mutex 路线不可用"根因,各自出处已在对应节。
9. **Electron 类名炸弹重申**:paseo/recordly 双双点名 `Chrome_WidgetWin_1` 不可作身份(close_windows.go:23-24 / probe_windows.go:45),必须 EnumWindows+进程名过滤;且**WM_CLOSE 绝不可按进程名广播**——机主日常挂着同名外部实例,须按自有 PID 收敛(paseo instance.go:101-107、#148 教训)。百工侧 window_class 字段对 Electron 族一律留空,判据放 process_name+visible+title。
10. **数据落位三谱系**:改道注入=piik(仅它有官方 CLI 通道,instance.go:269-279);用户目录共享不干预=paseo(拍板:与 cc-switch 同构,零自定义行为,module.go:14-19)、piclite/recordly/mangodisk(tauri/Electron %APPDATA% 恒在);exe 同目录便携=papertodo(数据与 exe 同目录→逼出覆盖单目录)、guoheview(portable.ini 补写激活便携,manager.go:424-429)。Spec 的 data 策略若缺一维,guoheview 的"补写 portable.ini"和 piik 的"--config 改道"这类小动作就会变成无法表达的方言。
11. **进不了 Spec 的公共方言(横向汇总)**:全部模块共享的 GitHub API 镜像回退+10min 缓存+stale-if-error 属下载内核事实(bg 侧 artifact 层),各模块 remote.go 的 apiBaseURLs 常量组可合并为一份;hostfeed notesOf 展示层(paseo remote.go:315-323 等 7 处同型)是 UI 投影非 Spec;"宁拒不猜"摘要硬闸(paseo remote.go:228-231、piclite remote.go:190-194、heukms remote.go:192-196、piik remote.go:269)与 papertodo 的降级链互为镜像——Spec 需要一个显式的 digest_policy 位(hard/soft/none),否则百工侧会不自觉把降级链当 bug"修好"。
12. **模块体量对照(非测试 Go 行数,方言预估基准)**:piik 3669 > recordly 2720 > paseo 2699 > heukms 2660 > guoheview 2487 > bili23 2478 > papertodo 2404 > piclite 2373 > mangodisk 2085 > douzy 1046。行数与 Spec 可表达度大致反相关:最小的 douzy(无托管)与最大的 piik(服务型)恰好是 Spec 结构最吃力的两端。
