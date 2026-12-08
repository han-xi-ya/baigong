# 踩坑档案(TROUBLESHOOTING)

**总则**:一条一坑;编号自第 0 条起,只增不改(废弃坑不删号,直接在原条 supersede 措辞);记录裸真相,不修饰、不归咎、不省略失败次数。写新条目先翻旧号,重复坑并入原条补"复发记录"。

---

## #0 · 产品身份必须单源,更名只动一处

**症状**:hanxi→百工更名,若身份散落各处(硬编码 exe 名 / APPDATA 目录名 / AppUserModelID),改一处漏一处,数据根找不到、托盘图标 UUID 断裂、单实例互斥名与旧实例冲突。
**根因**:身份常量没有唯一权威,每个消费点各自复制字面量。
**修法**:`bg_kernel::PRODUCT`(`crates/bg-kernel/src/lib.rs:15`)单源,字段含 `name_cn/name_en/exe/app_id/data_dir/legacy_data_dir`(`crates/bg-kernel/src/product.rs`)。数据根解析在 `crates/bg-kernel/src/dataroot.rs`:`resolve()` 优先便携( exe 同盘 `baigongdata/`),否则 `%APPDATA%\baigongdata`;`detect_legacy()` 首启探测旧根 `hanxi`(便携或 APPDATA,存在且非空才算),只探测报告,搬家动作在 bg-app 迁移向导(波 4)。
**纪律**:改名/换数据根只动 `PRODUCT` 这一处;新代码禁止再出现 `"baigong"` / `"hanxi"` / `"baigongdata"` 裸字面量。

## #1 · Slint global 不在入口 export 就不生成 Rust 类型

**症状**:`theme.slint` 里明明有 `export global Theme { … }`,Rust 侧 `use ui_lib::Theme` / `win.global::<Theme>()` 报 unresolved import / 类型不存在。
**根因**:Slint 编译器的 include_modules! 生成代码只为**入口 .slint 文件里被 export 的** global 生成 Rust 类型;仅在被 include 的模块里声明不够。
**修法**:入口 `ui/ui_lib/slint/main.slint:15` 加 `export { Theme } from "theme.slint";`(带注释"再导出:global 只有经入口 .slint export 才会生成 Rust 侧类型")。消费方示例:`ui/ui_lib/src/tokens.rs:16` `win.global::<Theme>()`。
**纪律**:任何想从 Rust 摸到的 global,声明处和入口 export 两处都要有;新增 global 时把 export 当声明的一部分。

## #2 · 非布局父不铺满 + 布局格内 `parent.width` 成环(本仓最贵一坑)

**症状**:右侧按钮/列表被窗口切掉一截——布局/元素明明写了,却按内容隐式宽撑开,超出窗口边界被裁。
**根因**(两层,第二层更狠):
1. `Window`、`Rectangle`、`FocusScope` 都是**非布局父**:挂在它们下面的 Layout **不**等于父尺寸,只按隐式内容宽高摆放。
2. 反过来,在**布局格里的元素**写 `width: parent.width`,会与布局自身的尺寸分配形成循环依赖——Slint 不做报错,**静默退回隐式宽**。探针实锤:页面区拿到 659px 而窗口只容 498px。
**修法**(两条路,按场景选,全仓已落地):
- **页面级容器:全显式坐标**,宽度从 root 算,不进 HorizontalLayout。见 `ui/ui_lib/slint/main.slint:53-54` 定论注释与现结构:NavRail 显式 `x: 0; width: Theme.rail_w; height: root.height;`(main.slint:55-58)、分隔条 Rectangle(main.slint:70-73)、`rootkeys := FocusScope { x: Theme.rail_w + 1px; width: Math.max(0px, root.width - Theme.rail_w - 1px); height: root.height; }`(main.slint:77-80)。
- **组件内部:布局直接挂组件根 Rectangle**,根上的子布局显式绑 parent——Rectangle 是它自己根元素的子元素,`parent` 指向组件根,合法无环。见 `components/navrail.slint:20-25`、`components/logstream.slint:21-26`、`components/hosted-console.slint:182-185`(注释"Rectangle 根的直接子布局不自动铺满(实测):显式绑 parent")、`views/home-view.slint:13-17`;非布局父(FocusScope)下的叠放页同理(`main.slint:93-96,103-106` home/hosted `width: parent.width`;`views/hosted-view.slint:26-30` console 显式铺满)。
**纪律**:宽度链只允许**一个"分配者"**——要么布局分配、要么显式绑定,混用必环;调试宽度用临时 Text 探针打印 `Math.round(x.width / 1px)` 到截图里,别猜。

**复核更正(2026-12-03)**:上述布局规则不能解释全部截图裁切,原先以 659px 页面宽和 874px 截图宽推断布局溢出时混用了不同 DPI 坐标。旧 `target/shot.ps1` 未设 DPI awareness,`GetWindowRect` 返回逻辑尺寸,而 `PrintWindow` 输出物理像素。在 DPI=120 时,旧图 874×598,正确截图为 1093×747;完整截图中右边框和徽标均存在。此处“全仓已落地”“必环”等概括不能作为已验证结论,需按具体尺寸链判断。正式取证脚本改为 `scripts/capture-window.ps1`,不得再仅凭旧截图裁切改布局。

## #3 · 布局格最小宽默认=隐式宽,整行撑不回去

**症状**:即便按 #2 绑了 `width: parent.width`,窗口拉窄时右侧元素仍被顶出去——布局拒绝收缩到内容宽度以下。
**根因**:布局内子元素默认 `min-width` = 隐式宽度(标题 Text、版本表都是内容多宽就占多宽),一条 HorizontalLayout 的各格 min-width 之和大于父宽时,整体溢出,拉伸被挤压方吃掉。
**修法**:需要被压缩的元素显式 `min-width: 0px;`,且**配合 `overflow: elide` 才真截断**(否则只是允许压缩、内容照样画出去)。已落地:`hosted-console.slint:72,164,283,292`、`hosted-console.slint:200-201`(`min-width: 0px; overflow: elide;`)、`home-view.slint:7`、`hosted-view.slint:7`。注:若该格随后被改显式定位(#2 第一条路),`width: parent.width` 的环也随之消失。
**纪律**:凡进布局的可变宽内容(文本、表格),写它的那一刻就配 `min-width: 0px`;文本格再加 `overflow: elide`。

## #4 · Slint 1.19 语法差异清单(按 Web/CSS 直觉写全是编译错)

**症状**:从 Qt/HTML/CSS 经验迁移,一行一错。
**根因**:Slint 是一门自己的窄语言,子集之外没有。
**修法**(逐条,括号内为本仓替代落地):
- 无 `Stack` 元素 → Rectangle + `visible` 互斥叠放(main.slint:94/104 home/hosted)。
- Rectangle 无单边 border(无 `border-right-*`) → 1px 分隔 Rectangle(main.slint:70-73 `Rectangle { x: Theme.rail_w; y: 0; width: 1px; height: root.height; background: Theme.border; }`)。
- Text 无 `implicit-width` → 用 `preferred-width`(hosted-console.slint:21 `vlab.preferred-width + 16px`)。
- 无 `padding-inline` → `padding-left` / `padding-right`(hosted-console.slint:104-105 等)。
- `for x in list where cond` 不存在 → 过滤在 Rust 侧做,喂两份模型(`crates/bg-app/src/pump.rs:45,208,226` filter,`pump.rs:74-75` set_installed/set_available 双 ModelRc)。
- `animate x 100ms;` 非法 → 块式 `animate x { duration: 100ms; }`(hosted-console.slint:100,262)。
- 自定义组件根无 implicit-height → 显式 `preferred-height` 转发内部布局(hosted-console.slint:71,dialog.slint:18,51,search-palette.slint:23)。
- `signal` 关键字不存在 → 用 `callback`(全仓,如 hosted-console.slint:175-180)。
- 组件根内部不能引用 `parent`(只有子元素能)→ 根上自引用用 `root.`,parent 留给子元素。
- 被引用的组件必须先于引用者声明(无前向引用)→ 文件内组件按依赖顺序排布。
- `Math.round(len)` 类型不过:length ≠ float → 写 `Math.round(len / 1px)`(#2 的 659/498 探针即此写法;本仓现存 .slint 正式件已不留 round 调用)。
- struct 字段逗号分隔(hosted-console.slint:8-13 `VersionRow { version: string, installed: bool, … }`)。
- `FocusScope` 无可赋值 `focus` 属性 → 焦点管理走窗口级/事件级(main.slint 快捷键格只挂 `key-pressed`,不写 focus)。(待复核:负向 API 断言,以编译报错为准)
**纪律**:遇 Slint 编译错先查本清单再猜;新增差异条目即时补录本条。

## #5 · windows crate 0.62 签名与 C/Win32 直觉不一致

**症状**:照 MSDN/C 原型写 windows-rs 调用,编译三连错:参数个数不对、找不到 `LocalFree`/`HLOCAL`、`PrintWindow` 不在预期模块、`.as_bool()` 不存在。
**根因**:windows crate 把 BOOL 返回值改写成 `Result<()>`,按功能而非头文件划分模块(Foundation 收纳了一批小件,PrintWindow 竟然在 Storage::Xps)。
**修法**(均已实装):
- DPAPI `CryptProtectData/CryptUnprotectData` 是 7 参、返回 `Result`(非 BOOL):`crates/bg-win32/src/dpapi.rs:60-70` 后接 `res.map_err(…)?`。
- `LocalFree`/`HLOCAL` 在 `Win32::Foundation`(dpapi.rs:36);`WAIT_OBJECT_0` 在 Foundation(process.rs:51);`ERROR_ALREADY_EXISTS` 在 Foundation(single_instance.rs:12)。
- `PrintWindow` 与 `PRINT_WINDOW_FLAGS` 在 `Win32::Storage::Xps`,常量 `PW_RENDERFULLCONTENT` 却在 `Win32::UI::WindowsAndMessaging`(window.rs:375-376, 404)。
- `SetLayeredWindowAttributes` 返回 Result,没有 `.as_bool()`(window.rs:158 `Ok(SetLayeredWindowAttributes(…))`)。
- `CreateMutexW`/`CreateProcessW` 返回 Result(single_instance.rs:18 `.map_err`,process.rs:135-151)。
**纪律**:用任何 windows API 前先 grep 本 crate 源码或已实装文件确认签名,别凭 C/MSDN 经验直接写。

## #6 · CreateProcessW 命令行必须按 MSVCRT argv 规则加引号

**症状**:S4 首轮测试 pid 文件读不到——PowerShell 子进程的 `-Command "…"` 整段引号被裸拼接打断,参数碎裂,孙进程没起来。
**根因**:命令行是一个宽字符串,由被启动方的 CRT 再按规则拆 argv;自己裸 `format!("{exe} {args}")` 拼接等于绕过这套拆义规则。
**修法**:`crates/bg-win32/src/process.rs:168` `quote_arg()`——不含空格/引号/制表原样输出;否则包引号,内部反斜杠计数,`"` 前把已积反斜杠翻倍再补一个 `\` 转义引号,串尾反斜杠翻倍(防 `"...\"` 吃掉闭合引号);spawn 在 process.rs:109-112 用它组装。S4.md 记有首轮教训原文。
**纪律**:凡向 Win32 传命令行字符串,一律走 `quote_arg`,禁止手拼;PowerShell `-Command` 参数当单个 argv 传。

## #7 · Slint 软件渲染器不给窗口置 WS_EX_LAYERED

**症状**:S2 轮盘透明窗判据:期望靠 LAYERED-alpha 做透明+残影控制,实测 `layered_native=false`——winit + renderer-software 根本不设分层样式位,透明方案落空。
**根因**:Slint 1.19 软件渲染路径不管理 WS_EX_LAYERED 样式。
**修法**:改走 `SetWindowRgn` 椭圆区域做圆形命中:`crates/bg-win32/src/window.rs:177` `set_client_circle`(`CreateEllipticRgn` + `SetWindowRgn`,window.rs:179-183)——窗外 OS 级不命中、永不合成上屏,残影无从产生;`enable_layered`(window.rs:150,LWA_ALPHA 255,实测可后置强开)留作真 alpha 渐隐动画的备选面。定论见 `docs/refactor/spike/S2.md` 关键发现 1。
**纪律**:透明/异形窗判据先实测样式位再设计降级预案;region 裁剪是 Win32 自 95 年起的确定语义,优先于合成器行为。

## #8 · logging::init 必须在 ensure_layout 之后

**症状**:release 版日志静默全丢——logs/baigong.log 不存在,启动过程零痕迹,排障两眼一抹黑。
**根因**:`logging::init(&root.logs())` 打开的文件在 `logs/` 目录里;bootstrap 若先 init 后建目录,文件开不了且(该实现下)不报错。
**修法**:`crates/bg-app/src/bootstrap.rs:21-23` 固定顺序——`root.ensure_layout()?;`(建全目录骨架,dataroot.rs `ensure_layout`)→ `bg_kernel::logging::init(&root.logs());`,并留注释"先建目录再开日志(否则 logs/ 不存在 → 文件开不了 → release 版日志静默丢)"。
**纪律**:任何"往子目录写文件"的初始化,先确认目录已由 `ensure_layout` 保证;新增日志类副作用一律排在 layout 之后。

## #9 · 单实例锁会让冒烟启动"秒退",不是窗口丢了

**症状**:自动化截图/测试时新启的 baigong.exe 一闪就没,窗口"不见了"。
**根因**:`crates/bg-win32/src/single_instance.rs` 用全局命名 Mutex(名 = `{app_id}.main`);已有实例在跑时 `acquire` 返回 `Ok(None)`,`bootstrap.rs:33-35` `if single.is_none()` → `bail!("已有百工实例在运行")`——新实例是礼貌退出,不是崩溃。
**修法**:启动测试/截图脚本前先 `taskkill /im baigong.exe /f`(或复用已运行实例)。
**纪律**:凡"进程起了又没了"先查单实例锁与退出码,再查 panic;写自动化前先杀旧实例。

## #10 · 本机屏面 BitBlt 报 err=6 是环境限制,不是代码 bug

**症状**:S2 残影判据要抓屏对比像素,GDI 屏捕(BitBlt)返回 `err=6 ERROR_INVALID_HANDLE`,连裸 PowerShell GDI 探针同样失败。
**根因**:本机无物理显示会话/虚拟显卡,屏面 DC 拿不到——环境属性,与 Slint/百工代码无关。
**修法**:残影类判据改用 `PrintWindow(PW_RENDERFULLCONTENT)`(window.rs:366-404,不受影响)+ region 命中穿透语义两条腿,不死磕 BitBlt;定论见 `docs/refactor/spike/S2.md`"环境限制(如实记)"。
**纪律**:图形取证先跑一个与业务无关的最小探针分辨"环境 vs 代码",环境缺项如实记入 spike 文档而非静默改判据。

## #11 · Rust 风格闸门(本仓 lint/评审实拦)

**症状**:四类写法过不了本仓闸门:`Box::leak` 造 'static 被打回;`OnceLock` 初始化编译期已知值被点名;`?` 塞进返回 `()` 的函数编译不过;跨 crate 引用 `bg-app` 报 crate 不存在。
**根因**:仓内纪律——不用泄漏换生命周期、能 LazyLock 不手搭 OnceLock、错误要显式上抛通道、Cargo 包名连字符在 Rust 侧转下划线。
**修法**:
- 禁 `Box::leak` 造 'static:用真实生命周期参数(`crates/bg-artifact/src/tree.rs:32` `pub struct Tree<'a>`)或 `LazyLock` static(tree.rs:312,`bg-modules/src/{airsnip,frpc,openidea}/spec.rs` 各持 `static SPEC: LazyLock<Spec>`)。
- 初始化器编译期已知 → `LazyLock`,不用 `OnceLock`(全仓现零 `OnceLock`,grep 为证)。
- `?` 用在返回 `()` 的函数里 → 先拆 `*_inner() -> Result` 版本,外壳吞错或转换(例:`crates/bg-win32/src/tray.rs:80-86` `run_pump_inner`、`tray.rs:44,288` `stop_inner`)。
- bg-app 的库名是 `bg_app`:包名 `bg-app`(crates/bg-app/Cargo.toml:2)连字符转下划线,引用写 `use bg_app::{…}`(main.rs:9)。
**纪律**:以上四条评审必查;新增同类全局静态一律 LazyLock;需要 'static 时先想生命周期,最后才考虑结构改造,`Box::leak` 永远不是答案。

## #12 · PrintWindow 与 GetWindowRect 必须使用相同 DPI 坐标

**症状**:原生窗口右侧与底部在截图中消失,安装按钮被误判为布局溢出,多轮修改没有解决。
**根因**:截图进程未声明 DPI awareness,`GetWindowRect` 被 Windows 虚拟化,截图位图按较小的逻辑尺寸分配,`PrintWindow` 却按物理像素绘制。125% 缩放时只保存了窗口左上部分。
**修法**:`scripts/capture-window.ps1` 在测量和绘制前用 `SetThreadDpiAwarenessContext(-4)` 统一到物理像素,检查 Win32 返回值并在退出时恢复线程 DPI context、释放 GDI 对象。实测 DPI=120 时完整截图为 1093×747。
**纪律**:窗口截图必须记录像素尺寸与 DPI;先确认截图完整,再分析 UI 布局。视觉验证只操作指定 PID 的应用窗口,不使用机主浏览器。

## #13 · 操作结果不能当总览，迟到进度不能重新置 busy

**症状**：启动/停止/安装/卸载成功回执不含 `releases`，旧 UI 仍按总览消费，清空版本表并把状态回退为 absent。下载进度走缓冲通道时，还可能在终结回执后到达，把页面重新锁成执行中。卸载确认旧回调误发 Quit。
**根因**：仅按 `hosted:<module>` 路由，缺少请求编号和操作类型；确认动作没有保存独立目标。
**修法**：`Command::Hosted`、`Event::HostedReply` 与 `Event::Progress` 携带请求编号，HostedReply 保留原操作；UI 仅接收匹配 pending 编号和操作的回执，仅 Overview 更新版本模型。动作成功显式请求新 Overview，旧进度不能附到新请求。UI 与后端均限制同模块并发，后端 RAII 资格在发回执前释放。确认目标保存在 Rust，取消/确认消费该目标，模态层屏蔽背景并处理 Esc。
**验证**：离线派发和原生 UI 回归覆盖成功、失败重试、重复提交、旧回执/旧进度、切页、确认取消及通道背压;AirSnip 实际界面验证运行中卸载拒绝后仍可刷新,未终止外部实例。未来新增动作必须明确其请求、结果与状态刷新方式。

## #14 · GlobalUnlock 返回 FALSE 不等于失败(剪贴板)

**症状**:`clipboard::set_text` 在真实窗口站环境下写入成功路径却报 `Win32 { api: "GlobalUnlock", code: 0 }`,剪贴板内容其实已可读出。
**根因**:`GlobalUnlock` 的返回值有歧义 —— 内存对象**本就处于未锁状态**时它也返回 FALSE,且不保证设置 last error(实测 `GetLastError()==0`)。windows 0.62 把 BOOL 直译成 `Result<()>`,于是"成功但返回 FALSE"被当成错误(坑 #5 的同一族:返回值语义 ≠ 直觉)。
**修法**:`crates/bg-win32/src/clipboard.rs` 写完后 `let _ = GlobalUnlock(hmem);` 不据其判失败;真正没解开会由随后的 `SetClipboardData` 显式报错,那条路径仍 `GlobalFree` + 上抛。所有权纪律不变:移交成功后句柄归剪贴链,不得再 Free。
**纪律**:凡 windows crate 里"BOOL→Result"的函数,先查 MSDN 是否声明"FALSE 可能非错误"(GlobalUnlock/`SetClipboardData` 一类);判据必须带 `GetLastError` 复核,不能只看返回值。测试判据见 `crates/bg-win32/tests/shell_registry_probe.rs::clipboard_set_text_roundtrip_or_env_denied`(有窗口站则回读逐字比对,无窗口站降级为"如实 Err 不 panic",同 #10 的环境限制)。

## #15 · 截图是整窗,坐标是客户区:差一个标题栏 + 边框

**症状**:用 `print_window_rgba` 截图量出按钮位置,再按同一坐标 `dispatch_event` 注入点击,整行都点不中;而侧栏(目标很高)看起来正常,于是误判"设置页按钮不接收输入"。更坏的一次:上一步恰好有相同状态,断言假绿。
**根因**:`GetWindowRect`/`PrintWindow` 覆盖**非客户区**(标题栏 + 边框),而 Slint `LogicalPosition` 以**客户区左上**为原点。本机 125% 缩放下实测偏移 = 截图逻辑坐标 −(8, 30)。
**修法**:先量客户区原点 —— 在截图上找页面底色首次出现的 (x,y)(本机实测 frame 逻辑 (8,30)),之后所有注入坐标一律减去该偏移;按钮矩形用**颜色连通盒**量(浅色档找 `#ffffff`,深色档找 panel `#0e1c22`),不要肉眼估。
**纪律**:注入点击的坐标必须写明来自"客户区"并附换算;判据必须能区分"点中了"与"状态本来就对"——先改变状态再点,看是否回到改变前(本仓用 `probe` 模式:命令强制 Dark → 点浅色 → 断言变 Light)。

## #16 · Slint 定时器回调里 panic 会把进程挂死

**症状**:冒烟件断言失败后不退出、不打印退出码,一跑就是几分钟(实测 6 分钟不退),后续命令拿到的是**上一个二进制**的结果。
**根因**:panic 在 Slint/winit 事件循环回调内 unwind 穿过 FFI 边界,循环既不继续也不终止。
**修法**:回调内**绝不 panic** —— 判据写进 `Rc<RefCell<Option<String>>>` 并 `slint::quit_event_loop()`,循环外 `run_event_loop()` 返回后再 `anyhow::ensure!` 断言;另加 tick 上限兜底超时。
**纪律**:任何驱动真实事件循环的临时件都按此写;跑冒烟前先 `taskkill` 残留同名进程并确认二进制时间戳新于源码,否则读到的是旧件结果。

## #17 · 摘要只在下载链校验 = 落位链形同虚设

**症状**:`Tree::install(archive, version, Some(digest))` 收下摘要、写进 `meta.json`,但**从不比对**。下载链(`fetch::try_download`)确实查过,所以正常路径没问题;一旦走本地导入/任何绕过下载的旁路,坏包照样落位,而 `meta.digest` 记的是"声称查过的值"——假账。
**根因**:校验写在唯一的调用方而不是被保护的边界上;参数被当成"元数据"而非"凭证"。
**修法**:`crates/bg-artifact/src/tree.rs` install 开头 `crate::fetch::verify_file_digest(archive, want)?`(算法分派与下载链同源:`"algo:hex"` 前缀优先,裸 hex = sha256;未知算法直接拒装)。开销 = 一次哈希遍历,毫秒级。
**验证**:`tree::tests::digest_gate_rejects_tampered_package_without_residue`(篡改包 → `DigestMismatch`,旧版目录不动、零 staging 残留、journal 不留账)。
**纪律**:凡是"参数里带凭证"的入口,校验必须落在被保护的函数自己身上,不能指望调用方自觉。

## #18 · 红点的权威是"本轮判定成功",不是"最后一次命中"

**症状**:伪造一条"有 99.0.0 可装"的账本 → 首帧红点亮 ✓;手动真扫描后上游根本没这版本,红点**仍然亮着**。同理装完新版红点也不灭。
**根因**:UI 只在收到 `UpdateFound` 时**加**灯,没有任何路径负责**减**灯;把"命中事件"当成了状态源,而真正的状态源应是"这一轮的判定结果"。hanxi #93 幽灵态、#149 红点永不灭都是同一条断环。
**修法**(三道,已落地):
1. 扫描收口回执是红点唯一权威:`pump.rs` 的 `"radar"` 分支遍历导航条目,命中→亮、判定成功且无命中→灭、**判定失败→保持原状**(hanxi `scheduler.go:229` "失败≠无更新")。
2. 总览自带判据:`hosted_overview` 回包带 `update` 字段(有则对象、无则 null),`apply_overview` 每次刷新都重算 → 装完自动灭灯,不需要额外"重判"钩子。
3. 账本回灌前对账剔账:`radar::restore` 丢弃"已卸载"与"已追平"的条目并回写文件,幽灵不跨重启存活。
**验证**:`ui_navigation`(亮/灭/失败保持三态)、`radar_ledger`(回灌剔账 + 落账)、真机冒烟(假红点 → 真扫描 → 灭灯 → 二次回灌不亮)。
**纪律**:任何"点亮"类状态都必须有对应的"熄灭"路径,并写清权威源;只有加没有减的状态机早晚变幽灵。

## #19 · 下载镜像前缀 ≠ API 镜像前缀(混用拼出废 URL)

**症状**:frpc 安装必失败,错误里 URL 长这样:`https://ghproxy.net/https://api.github.com/github.com/fatedier/frp/releases/download/v0.72.0/...` —— 域名段被套了两层,任何代理都不可能命中。
**根因**:`API_BASES`(列表用,形如 `https://ghproxy.net/https://api.github.com`)被复用到**资产下载**上,又对下载直链做了 `trim_start_matches("https://")` 拼接。列表是"换 API 域名",下载是"在原直链前面加代理",两者语义不同。
**修法**:`crates/bg-artifact/src/fetch.rs` 拆出 `ASSET_MIRRORS`(纯前缀表),`asset_urls()` 只做 `format!("{mirror}{browser_url}")`;`API_BASES` 只服务列表抓取。判据见 `mirror_candidates_keep_direct_first`(断言候选里不含 `api.github.com` 且原始路径完整保留)。
**纪律**:凡是"镜像/代理"类候选 URL,先分清它代理的是 API 还是文件直链;两套前缀表不得共用,新增用例必须断言 URL 形状而不只是断言"有镜像"。

## #20 · 总超时套在下载上 = 大包必死

**症状**:列表抓取正常、下载 10MB 资产时四路候选(直连 + 三镜像)全部 `Network Error: timed out reading response`,耗时恰好卡在 12s 上下。
**根因**:`get_agent()` 用 ureq 的 `.timeout(12s)` —— 那是**整请求总时长**上限,对 API 列表合适,对下载等于"12 秒内必须下完 10MB"。本机链路走代理时根本做不到,于是每次都失败,还伪装成"上游/镜像都挂了"。
**修法**:下载走独立 `download_agent()`:只设 `timeout_connect(12s)` + `timeout_read(120s)`(**单次读空闲**上限,不是总时长),链路只要还在动就继续。列表仍用 12s 总超时的 `get_agent()`。
**纪律**:超时必须分清"连接/读空闲/总时长"三种语义;给下载类调用设总时长上限前,先算一遍目标体积÷最低可接受速率。判据由真机全链冒烟提供(`装 frpc 0.72.0 → 摘要落位 → 卸载`),离线测试覆盖不了网络形状。

## #21 · 自绘托盘不保活事件循环:关窗隐藏 = 进程退出

**症状**:代码里 `on_close_requested` 明明被调用(埋点证实)、也返回了 `HideWindow`,但 7ms 后进程照常退出,且退出编排照跑(说明是循环自己结束,不是崩溃)。
**根因**:Slint 的事件循环默认"最后一个窗口关闭即退出";能保活循环的是 **Slint 自己的 `SystemTrayIcon`**。百工的托盘走 `bg_win32::tray`(裸 `Shell_NotifyIcon` + 消息窗),对 Slint 不可见 → 窗口一隐藏,循环判定"没东西了"就收摊。
**修法**(`crates/bg-app/src/main.rs`):
1. 用 `slint::run_event_loop_until_quit()` 取代 `win.run()`(它把 quit-on-last-window-closed 关掉);
2. 裸循环不再自带显示,必须显式 `win.show()?`(漏了就是"启动即不可见",实测踩过一次);
3. **降级路径必须同步改**:托盘挂不上时显式注册"关窗 → quit_event_loop",否则没有恢复入口的程序会永久隐身。
**纪律**:凡"隐藏主窗继续后台跑"的语义,要同时确认三件事——谁保活循环、谁负责显示、没有托盘时怎么退出。只改其一必留后门或死锁。

## #22 · 真机用例"永远被跳过" = 从没被测过;全局枚举判据不容并行

**症状**:`cargo xtask check` 里 `airsnip_owned_lifecycle` 突然红:CreateProcessW `code 2147942402`(0x80070002,ERROR_FILE_NOT_FOUND)。更怪的是它此前"一直绿"。
**根因**(两层,叠在一起才藏得住):
1. 用例把副本拷成 `airsnip_it.exe`,但 `rule().exe` 仍是 `"airsnip.exe"` → Guard 解析 `dir/airsnip.exe` 必失败。该断链从 81e8319 写入起就没通过过——因为机主 AirSnip 常年在场,用例头部"有用户实例在场即 SKIP"每次短路,**跳过把失败遮成了绿**。
2. 名字修好后单独跑(--test-threads=1)绿,workspace 默认并行又红:四用例全走**系统全局作用域**(按窗口类 `airsnip.hidden` 枚举、按进程名快照),owned 用例 spawn 期间,并行的"外部在场"判据把它误认成用户实例,断言随调度时序漂移。
**修法**:`crates/bg-process/tests/airsnip_real.rs` — ①owned 用例的 rule 同步指副本名 `airsnip_it.exe`;②四用例经 `REAL_LOCK` 互斥串行(同二进制内;cargo 对二进制本就顺序执行)。判据:`airsnip_real` 4 案全绿(含首次自有全链:spawn→hidden 窗→40003→settings 窗→优雅停→`airsnip_it.exe` 零残留→temp 目录删除),默认并行线程下重跑复验。
**纪律**:①环境门控的"SKIP"必须在**受控清场环境**至少真跑过一次并留证据,否则等于该断言不存在;②凡按窗口类/进程名/端口等全局作用域判"有没有外部实例"的用例,同二进制内必须串行,或把"在场"判据收紧到能排除自产副本(路径/PID 归属),二者选一。

## #23 · 优雅退出只有"按类名"一档 = 类名不可预测的应用永远被硬杀

**症状**:flclash 集成子任务交回时报:`Guard::stop` 对 FlClash 不走宽限期,直接 `kill_tree`。同形状的还有 openidea(`window_class: None` + 只有标题判据);frpc 类 CLI 也落在这条死路上(无窗可投,但同样跳优雅通道)。
**根因**:`bg-win32::window` 只有 `graceful_close_by_class(class, pid, ready_wait_ms)` 一族**按类名**的投递口,而 `Guard::stop` 的优雅通道整体包在 `if let Some(class) = self.msg_window_class()` 里 —— 类名缺失即无通道。Flutter/Tauri/Electron 的窗口类名本就不可预测(hanxi `flclash/instance/close_windows.go:21-22`;Electron 通用类 `Chrome_WidgetWin_1` 不能当身份,`docs/refactor/spec-draft-c.md:28`),于是"类名未知"被引擎误译成"没有优雅退出这回事"。
**修法**:
1. `crates/bg-win32/src/window.rs` 补按 PID 的原语:`windows_for_pid`(枚举,判据 = hanxi `winfocus_windows.go:79-88` 的"可见 + 标题非空",含最小化)、`graceful_close_by_pid`(全窗投 WM_CLOSE,逐字对齐 hanxi `postCloseByPID` 的 `wpid == pid` 归属判断,不过滤可见性)、`set_foreground_force`(AttachThreadInput 借前台特权,hanxi `foreground.go:29-53`);`focus_for_pid` 一并收口到"IsIconic 才 SW_RESTORE → 借权置前 → SwitchToThisWindow 兜底"三要素。
2. `crates/bg-process/src/guard.rs::stop` 分叉:有类名走原消息窗通道(行为不变);无类名走按 PID 全窗投递 → 等 grace → 超时才 Job 强杀。外部实例(External 分档)一律短路:不投、不关作业句柄、不谎报 Stopped。
3. 档位与出处写进常量并接上 spec:`GRACEFUL_QUIT_MS = 2000`(hanxi flclash `instance.go:26-29`,同档 airsnip/bcu/guoheview/openidea…)、`GRACEFUL_QUIT_RESIDENT_MS = 8000`(hanxi paseo `instance.go:30`;snipaste 实证 2.5s 作中间档参考);数值位 = `ProcessRule::grace_ms`(`None` 落默认档),由 `Guard::new` 直接采纳,`Guard::with_grace_ms` 只作覆盖;停机通道选择位 = `ProcessRule::quit_signal`(`WindowClose`/`StdinLine`/`Immediate`),消费点 `Guard::stop`,兜底恒为 JobObject 整树强杀。
**纪律**:①WM_CLOSE 投递**必须带 pid 归属判断**,绝不按进程名/类名广播(hanxi `docs/TROUBLESHOOTING.md:1925` #148:四个模块的按名广播把机主自启的 Paseo/CC Switch/Recordly/TranslucentTB 全关了);②"优雅退出"的原语按**身份锚**分档(类名 / PID / 标题),缺任一档就得为对应形态的上游开新产品面 —— 引擎不能只按"我们熟悉的 Win32 程序"设计;③本仓真投递回归用例在 `crates/bg-win32/tests/pid_window.rs`(只动本进程屏外自产窗;会抢前台焦点的唤窗用例 `#[ignore]`,需机主点头)。

## #24 · 同一个坏夹具:一条测试红、另一条测试"绿"——绿的那条一直在给假信心

**症状**:`cargo test -p bg-artifact --lib` = 66 passed / 1 failed。红的是 `msix::rejects_oversize_total_by_declared`,报 `invalid Zip archive: Could not find EOCD`;而**结构几乎相同的** `rejects_oversize_entry_by_declared`(单条目版)一直是绿的。
**根因**:手搓 zip 的测试夹具 `raw_zip` 在中央目录记录里写了 `nlen`(名字长度)**却没把名字字节附到记录尾部** —— 每条记录短 1~5 字节。多条目时第一条错位就打断 EOCD→中央目录链,zip 库直接拒档,**根本没走到 512MiB 总量闸**;单条目时 zip-rs 宽容地把脏名读成越界垃圾,而 Size 闸先于名字使用触发,于是"看起来过了"。
**修法**:夹具补 `central.extend_from_slice(nb)`(现 `msix.rs:776`),使 local header ↔ central 记录 ↔ EOCD 的偏移/名字/CRC 全链自洽;教训写进夹具 doc。**断言原样保留**(不许删用例、不许放宽、不许改成"靠单条目闸间接覆盖")。
**纪律**:① 自造二进制格式夹具后,必须用**第二个独立解析器**验证归档自洽(本例用 Python `zipfile` 双解析 + 手写严格遍历),不能只信"我们的代码能读";② 同族用例一条红一条绿时,**先怀疑绿的那条**——它可能只是撞在了判据顺序的前面;③ 这是 hanxi #146(把上游不存在的 `NOTICES` 钉成拒装条件,夹具照实现反推全绿,真包从没装成过)的同型病灶:**夹具永远不许照实现反推**。

## #25 · `slint-viewer --screenshot` 只认 `min-*`：所有"我在 W 宽度验过"的声明都可能是假的

**症状**:主会话与两个子任务先后基于出图尺寸下结论,结果**三方都错**:
- 主会话拿 `--size 860x560` 渲 `target/final-860.png`,量到"表宽约 605 却只出 3 列",据此判定"折叠阈值绑错元素";并把这条写进了本档案第一版。
- ControlSystem 汇报"`ui-before.png`/`ui-after.png` 是同窗同数据的 860×560 对照"。
- ReleaseTableView 拿 specimen 出 `table-preview-860.png`(确为 860×560)声称"默认窗 860 出 7 列"。

**实测**(PIL 逐张量,PNG 头即尺寸):`final-860.png`、`geo-1000.png`、`geo-1240.png`、`ui-before.png`、`ui-after.png` **全是 640×440**;只有 specimen(自带 `min-*`)才给出它声明的尺寸。三张"不同宽度"的图**字节数完全相同**就是这个原因。
**根因**:`--screenshot` 的出图尺寸取窗口 **`min-width`/`min-height`**,`--size` 与 `preferred-*` **一律忽略**;组件没有 `min-*` 时直接报 `take_snapshot() called on window with invalid size`。对照实验:`preferred-width` 改 900 → 出图仍 640;`min-width` 改 900 → 出图才 900。
**所以真缺陷是什么**(不是主会话说的"阈值绑错元素"):旧 `tier` 绑的确实是表容器实宽,旧注释里的 407/627 两个数本来就是对的。真错在**档位分组**——「架构」与「形态」被捆在同一档 690,默认窗 860 实宽 627 差 63px 够不着,于是机主点名的五列在默认尺寸永远显不齐;且 `t_full: 760` 的理由是"锚定 hanxi 表 min-width:760",属外部锚点而非推导。
**修法**(`components/version-table.slint` + `main.slint`):
1. 阈值改由**列宽算出**(`t_basic = Σ必显列 + 内衬`,之后每档 = 前档 + 新列宽 + 一个 `gap_sm`),改列宽阈值自动跟变,无魔法数;
2. 「架构」单独成档(624),使**默认窗 860(表 627)出五列**;
3. `preferred-width` 860 → **1000**(全七列需表宽 756 → 窗宽 ≥989,取整留 11px 字体度量余量),`min-width` 保持 640(表 407 ≥ 保底档 380,缩到最小优雅折三列不裁按钮);
4. 出图必须**临时改 `min-width` 再还原**,复现步骤写进 `version-table.slint` 文件头;specimen 的 `--size` 命令注释同步改为自带 `min-*`,并写明"默认窗判据不许拿本件当证据"。
**纪律**:① 任何"某宽度下的 UI 表现"结论,必须先用像素/PNG 头**验证出图尺寸本身**,不能信命令行参数;② 想按宽度取证,唯一杠杆是 `min-*`;③ 折叠类判据绑的是**容器宽**不是窗口宽,而容器宽 = 窗宽 − 导航栏 − 分隔线 − 页内衬(**实测 233px**,`Theme.rail_w` 200 + 1 + `gap_lg`×2 32),报告里必须给实测像素数;④ 主会话把错误因果写进档案后,子任务用实测推翻时**以实测为准当场改档**,不为自己的结论找补。

## #26 · `Lagged` 被 `.ok()` 吞成 `None`:一帧余批全废

**症状/根因**:`bg-rpc` 旧 `Subscriber::try_recv` 对 tokio broadcast 的 `RecvError::Lagged` 走 `.ok()`,于是 `Err(Lagged)` 变成 `None` —— 调用方 `while let Ok(ev) = sub.try_recv()` 直接退出,**当帧剩余批次一起丢掉**,且丢了多少无从知晓。
**修法**(`crates/bg-rpc/src/router.rs`):遇 `Lagged` **记账并继续循环**,新增 `Subscriber::take_lagged()` 暴露计数;环形侧另有守恒式 `delivered + hold + dropped + stale + ignored == pushed` 钉死一条不多不少。
**纪律**:① 通道错误必须分"空"与"溢出"两类语义,把溢出当空 = 静默丢数据;② 任何丢弃都必须有计数器,否则"看起来正常"就是唯一信号;③ 日志流的折叠语义要**两条对偶用例**一起钉:消费者跟得上 ⇒ `dropped == 0`(且驻留永不过 flush 阈值),消费者停顿 ⇒ `dropped > 0` 且批尾恒为最新行。只钉一条都能被"跟得上却丢数据"或"丢了却不丢最新"骗过去。

## #27 · 契约里写死代码行号 = 必然漂移的引用

**症状**:任务书与 spec 注释里大量 `fetch.rs:210`、`guard.rs:68`、`manager.go:26` 形式的行号引用。加一个字段/一行注释,行号就漂:`ProcessRule` args 透传点从 `guard.rs:68` 漂到 `:147`;`fetch.rs:210` 被 `flclash/spec.rs:10,86` 与 `flclash_spec.rs:21` 当判据引用,加 `tag` 字段后全部指错行。
**修法**:判据引用改**符号名**(`fetch::parse_releases_body`、`Guard::stop` 的 args 透传处),行号只作辅助;子任务交回时要求列出"我引用了哪些行号、是否已漂"。
**纪律**:文档可以带行号(取证需要),**代码注释里的判据引用优先用符号**;每次改结构体都要顺手 grep 一遍旧行号引用。

## #28 · 把 hanxi 的"模块描述"当"实现事实":三个模块的安装通道全写错

**症状**:主会话在派工前依据 `catalog.go` 描述与 `spec-draft-c.md` 底稿写下"piclite = MSI 静默安装,需提权,ProductCode 为真相"、"recordly = 注册表 Uninstall 项 + QuietUninstallString"、"snipaste grace 属 8s 档"。三条**全部被实测推翻**。
**根因与实况**(逐条出处):
- piclite 用 `msiexec /a <msi> /qn TARGETDIR=<stage>` **管理映像提取**,纯用户态**免提权**;hanxi 全仓**无** ProductCode 获取、无注册表读写、无 UAC 处理、无 `/L` 日志参数(`piclite/version/manager.go:450-457,124-160`)。已装真相 = Tree 扫目录 + 版本令牌形状闸 + exe 非空。
- recordly 的注册表只读 `DisplayName` + `InstallLocation` 两字段,用途是**外部安装卫兵**;`UninstallString`/`QuietUninstallString`/`DisplayVersion` **零消费点**,且**刻意不调卸载器**(子键 GUID 派生自 electron-builder appId,多版本后不可靠)(`recordly/version/nsis_windows.go:94-133`、`manager.go:322-348`)。"双通道"是**同仓库同资产名的 stable/beta**(tag 后缀区分,缓存恒存全量、get 层裁剪),不是两个仓库。
- grace 档位:snipaste 实测 **2.5s**(`snipaste/instance/instance.go:52`),8s 档只有 paseo(`paseo/instance/instance.go:30`)。
**修法**:`docs/refactor/TASKS-MEDIA.md` 已按实测重写并提交(`7a307b3`);派工前把"实现事实"与"模块描述"分栏,后者一律标待验。
**纪律**:① 集成任何上游形态前,必须实测**命令构造点、注册表/系统 API 消费点、超时与档位数值**三件事,描述文本与 `catalog.go` 的能力字符串只用于定位,不作判据;② 子任务纠正主会话的事实错误时,以源码行号为唯一权威,当场改账不改口径;③ "hanxi 没实现 X" 与 "hanxi 用 Y 实现 X" 是两个完全不同的结论,前者要写"未实现/未找到",后者要写行号。

## #29 · 进程名快照是**候选生成器**,不是在场判据:`is_alive` 说已退,名单还说在

**症状**:`airsnip_owned_lifecycle`(#22 修好名字后才真正跑起来的那条)红在最后一条"残留"断言:`g.stop()` 成功、`assert!(!is_alive(自有 pid))` 也过,紧接着 `pids_by_name("airsnip_it.exe")` 非空;而测试跑完后 `Get-CimInstance Win32_Process` 复查,机上**一个 airsnip 副本都没有** —— 残留是瞬态的。

**根因**:`pids_by_name` 把 `CreateToolhelp32Snapshot` 的命中直接当名单吐出去,函数名/注释却写着"枚举存活 PID"。快照与"在场"是两件事:①快照取到即定格,全表枚举要几毫秒,返回值天然是"几毫秒前的世界";②进程**终结过程中** `OpenProcess` 先失败(实测 err=87)而进程表项还没摘 —— `is_alive` 走的就是 `OpenProcess`,于是同一毫秒内可以"探活说没、名单说在"。真机观察(2026-12-04,自有 pid 49060):`kill_tree` 关作业后 `is_alive` 立刻翻否,而 3ms 密度的旁路观察器显示该条目仍挂在进程表上直到 ~10ms 之后才摘。
**两种解释怎么分的**:另一条假设是"airsnip 拉了 Job 没覆盖的子孙进程"。用旁路 Toolhelp 观察器(pid/ppid/threads,不开进程句柄以免污染被观察对象)跟着真跑一轮:全程**只有 pid 49060(ppid = 测试宿主)一条**,线程数 4→5→6 增长而**从未出现第二个同名 pid**,关作业后归零 → 子进程/逃逸解释被直接排除,残影解释成立(且 `jobobject.rs` 只设 `KILL_ON_JOB_CLOSE`、没开 BREAKAWAY 位,`Guard::start` 是挂起→assign→resume,孙进程按 `tests/spike_s4.rs` 与本仓新用例都验过继承)。
**反向实测同样重要**(免得把结论写歪):薄进程上"死后长期挂在表上"**不存在** —— 自然退出 / 挂起态 `TerminateProcess` / 16 进程同批被作业带走,约 400 轮 µs~5ms 粒度采样,`is_alive` 翻否后的下一张快照都不再列出该 pid;窗口只活在**终结过程中**,进程越厚(GUI 多线程)越宽,所以这条洞在 airsnip 上咬人、在 cmd 靶子上要几十轮才撞得到一次。

**修法**(只修枚举层一层,Job 侧不动):
1. `crates/bg-win32/src/process.rs`:新增三档 `Liveness`(`Alive` / `Gone` / `Unknown`)+ `keep_present` 纯函数,`pids_by_name` = 裸快照候选 `snapshot_pids_by_name` ∩ 非 `Gone`;`OpenProcess` 报 `ERROR_ACCESS_DENIED` 的候选**保守保留**(漏报外部实例 → 重复 spawn、UI 谎报 stopped、卸载卫兵放行,代价比多留一条名单大),非 5 的失败按注销处理剔除;`is_alive` 收口到同一判据源(行为逐字不变);另补 `parent_pid`(父链归因,残留是谁家的)。
2. 消费方后果写进 `Guard::external_pids` 注释:修前 `probe()` 先清 `own_pid` 再 `find_external`(`guard.rs:286-291`),`pid != mine` 的自筛失效 → 自有实例刚停那一拍分档成 **External(带一个死 pid)** → `start()` 接管死 pid 跳过 spawn、UI 琥珀徽标、卸载卫兵回"检测到运行中的外部实例"、`activate` 白唤死 pid。
3. 用例:`crates/bg-win32/tests/dead_pid_not_listed.rs`(不依赖 airsnip:改名 cmd 副本做靶子,自然退出 / 挂起态强杀 / 16 进程同批被作业带走三条路径,每轮按"真值在前、名单在后"判不变式 `名单 ⊆ 快照 ∩ 在场`,并自带独立快照枚举作见证)+ `src/process.rs` 的注入探针决策表单测(`keep_present_drops_only_confirmed_exited`,因为残影窗口是竞态,不能拿"必须撞上"当硬前提)+ `airsnip_real.rs` 残留判据改为打印 `候选 pid / 自有 pid / 父 pid / is_alive / start_time` 后再断言(断言只加严,未放宽)。

**纪律**:①凡"按名/按类枚举即视为在场"的原语,返回前必须逐个复核存活 —— 快照给候选,判据给结论,二者不许混用;②外部实例探测的 `pid != own` 自筛**不能替代**存活复核:`own_pid` 会被清空,刚死的自有 pid 正好漏进来自家冒充外人(hanxi `windterm/instance/instance.go:5-8` 的"退出瞬间 Toolhelp 仍列自己"靠调用方排除自有 pid 兜,`flclash/instance/probe_windows.go:23-40` FindPIDs 本身不复核 —— 百工不把正确性押在调用方记得排除上);③归因要用 pid/ppid/启动时间三件套当场取证,别留"看起来修好了"的绿:本坑能定因,靠的就是旁路观察器把"只有一个 pid"这件事钉死。

## #30 · 只验「编译过/测试绿」不验「文件在库里」:4 个源文件从未入库,干净克隆必炸

**症状**:主会话连续两次提交后汇报「`bg-artifact` 97/97 绿」「#29 钉死测试已加」「hex 判据分层」,闸也确实全绿。但 `git status --untracked-files=all` 查出 **4 个文件从来没进过 git**:`bg-artifact/src/releaseinfo.rs`(995 行 / 33 测,整个发布元信息层)、`bg-win32/tests/dead_pid_not_listed.rs`(355 行,#29 的钉死用例)、`bg-modules/tests/flclash_spec.rs`(322 行,flclash 的 9 条判据)、`bg-win32/tests/shortcut_url_probe.rs`(162 行)。**合计 1,834 行,其中包含一个被 `lib.rs` 里 `pub mod releaseinfo;` 引用的模块** —— 干净克隆直接编译失败。
**根因**:提交工具按**行归属**挑选内容。这些文件由子任务新建,其写入过程未被记录器捕获(`Review` 里表现为 `edits lines added by unrecorded that were never committed`、`in-scope lines rewritten afterwards by an unrecorded change`),于是被归入「非我范围」静默留在工作树外。而主会话的验证只有 `cargo test`/`clippy`/`fmt` —— **它们读的是工作树,不是 HEAD**,所以"全绿"与"漏入库"可以同时成立。
**修法**:`94b5a55` 以显式路径补入 4 个文件;并立两条常设收口动作:
1. 每次提交后跑 `git status --short --untracked-files=all`,**未跟踪项必须为 0**(明确 gitignore 的产物除外);
2. 用 `git ls-tree -r HEAD` 对照每个 `src/lib.rs` 里的 `pub mod X;`,断言 `X.rs` 或 `X/mod.rs` 在树里 —— 这条脚本化检查直接抓"模块声明在库、文件不在库"。
**纪律**:① **闸跑在工作树上,结论却当成仓库状态汇报,是本项目最容易犯的一类假信心**;任何"已入库/可复现"的表述必须来自 `git` 的视角而不是文件系统的视角;② 多代理并行写入的文件若被记录器判为 unrecorded,**不许默认丢弃**,必须逐文件确认归属后显式入库;③ 新代理/新工具链落地后,第一次交付就做"干净克隆能构建"的验证,别等到有 1,834 行悬空。

## #31 · windows crate 的 feature 需求要看**函数级 `#[cfg]`**,不是 manifest 连带链

**症状**:`bg-win32/src/spawn.rs` 报 `unresolved import ... Storage::FileSystem::WriteFile`,而 `Cargo.toml` 里 `Win32_Storage_FileSystem` 明明已开。主会话据此推断"还需要 `Win32_System_IO`"并加上;子任务反过来用 **manifest 的 feature 连带链**(`Win32_Storage_FileSystem = ["Win32_Storage"]`,不连带 IO)论证"那条是多余的、可以删"。**两边都在推,谁都没看符号本体。**
**实证**(唯一权威):`windows-0.62.2/src/Windows/Win32/Storage/FileSystem/mod.rs:2870` 是 `#[cfg(feature = "Win32_System_IO")]`,2872 行才是 `WriteFile` 本体。即该 feature 决定"这个函数有没有被生成",与 feature 之间的连带关系无关。主会话方向对、子任务的"多余"结论错,而它随后自己 grep 到函数头并纠正 —— 纠正方式正确。
**修法**:`Win32_System_Pipes` + `Win32_Storage_FileSystem` + `Win32_System_IO` 三条并列,并在 Cargo.toml 注释写明第三条的理由(函数级 cfg),避免后人再按 manifest 推断把它"优化"掉。
**纪律**:① 断言某个 Win32 符号是否可用,**grep 符号本体头上的 `#[cfg]`**,不要读 feature 连带链去推 —— 后者只回答"开 A 会不会自动开 B",不回答"B 没开时这个符号存不存在";② 同一件事上主会话与子任务各有一次推断时,**当场用一条命令取证**(本例 = 一次 grep),不要靠谁的结论更响;③ "带着它编译过了"不等于"它不需要",也不等于"它必要"——必要性的判据是符号级 cfg,充分性的判据才是编译。

## #32 · 闸跑在机主真实桌面上:三条测试有可见/侵入副作用,一条还会自我毒化

**症状**:机主报「怎么会突然打开资源管理器」。不是软件,是测试。
**排查与实况**(逐条定位到行,全部已门控):
1. `bg-win32/tests/shell_registry_probe.rs` —— `open_path_rejects_missing_and_accepts_real_temp_dir` 把**成功路径**写成"真调 `ShellExecuteW("open", %TEMP%)` 并断言 Ok"。作者注释里明知"窗口存在性在此环境验证不了",却仍把"真的开一次"当判据 ⇒ **每次 `cargo test -p bg-win32` 自动弹一个资源管理器窗口**。修法:拆成两条 —— 错误路径(零副作用)留常规闸,成功路径 `#[ignore = "会真开资源管理器窗口,需机主点头后单跑"]`。
2. 同文件 `clipboard_set_text_roundtrip_or_env_denied` —— 写真实系统剪贴板且**不还原**。资源管理器窗口只是烦人,**这条是静默丢数据**(机主刚复制的内容被换成探针字符串)。修法:`#[ignore]` + 注释写明长期正解是"先快照原内容、断言后写回",而不是加 `#[allow]` 蒙过去。
3. `bg-win32/tests/shortcut_url_probe.rs` —— `shortcut_success_creates_overwrites_and_cleans_up` 在机主**真桌面**建 `BgWin32Probe-<tag>.lnk`,用完自删。两处隐患:① 断言中途 panic 就留一个死图标;② 前置条件要求"桌面不应已有同名快捷方式",于是**一次残留会让后续每次跑都红** —— 自我毒化的闸。修法:`#[ignore]` + 长期正解写清(让 `create_desktop_shortcut` 接受目标目录注入,测试改写临时目录)。
4. 审计顺带确认**虚惊一条**:同文件 `open_url` 只测非法输入(空串、内嵌 NUL),从不真开浏览器 —— 该纪律守住了。
5. 桌面残留实测:用户桌面与公共桌面目录**均无** `BgWin32Probe*` 残留。
**修法后的闸**:`cargo test -p bg-win32 --all-targets` 全绿、`clippy -D` 零命中,常规闸不再触碰机主可见状态。第 3 条的长期正解已落地(#33):`bg_win32::shortcut::create_shortcut_in` 接受目标目录注入,成功判据搬进临时目录,真桌面只剩 `#[ignore]` 的薄封装冒烟。
**纪律**:① **凡触碰机主可见状态的测试动作(窗口、剪贴板、桌面文件、网络请求、系统包、防火墙、真起被托管 GUI)一律 `#[ignore]`**,并写明三件事:为什么有副作用、怎么单跑、长期正解是什么;② 常规闸只允许三类判据 —— 错误/拒绝路径、纯参数构造、临时目录内自造自清;③ **"有副作用才算真验证"是错的直觉**:副作用不增加判据强度,只增加对机主的伤害;④ 前置断言依赖"上一次运行没留下残留"的测试,本身就是脆弱闸,要么自清到不可能失败,要么门控;⑤ 主会话授权子任务"自己跑最小验证"时,**必须同时重申副作用红线**,否则子任务为了变绿会去调用侵入路径(本轮正是我授权它跑 `--all-targets` 后机主才看到窗口)。

**2026-12-05 追加同类事故（主会话自记）**：`cargo test -p bg-win32 -- --ignored` 做"全量复跑"时，把标了「需人工在场」的 `elevate::run_elevated_round_trip_needs_a_human` 一起扫跑了 —— 它真走了一次 `runas` 通道（0.15s 返回、无人应答、系统直接拒）。后果轻，但**性质是越线**：`#[ignore = "需人工在场"]` 的语义是"人不点头就别跑"，不是"跑跑看"。新规矩：**`--ignored` 只按具体测试名点跑，不许整批扫**。副产物是那条断言本身写死了 `UserDeclined`，而无人应答时系统给的是 `SE_ERR_ACCESSDENIED`(5) —— 已放宽为"必须是可分档的拒绝（UserDeclined 或 Denied），绝不许 Ok"，"点否/点是"两档仍只有人工在场才算验过。

## #33 · `REGDB_E_CLASSNOTREG` 报的是**我们抄错的 CLSID**,不是"系统缺 ShellLink"

**症状**:机主点「创建桌面快捷方式」,回执 `写快捷方式失败:win32 CoCreateInstance(CLSID_ShellLink) 失败: code=0x80040154`。同目录里 hanxi 建的 `Murmur.lnk`、`hanxi.exe.lnk` 活得好好的 —— 系统能力在场,却报"类未注册",方向就该往自己身上查。
**排查**:`bg-win32/src/shortcut.rs` 的 `create_link` 里就地手写了 `GUID::from_u128(0x0002_13F0_…)`,理由写在注释里:"windows 0.62 未导出该 coclass 常量(只导出接口 IID)"。这条前提是**假的**:windows 0.62 导出 coclass 常量,只是**不再带 `CLSID_` 前缀** —— `windows::Win32::UI::Shell::ShellLink`(`windows-0.62.2/src/Windows/Win32/UI/Shell/mod.rs:56159`)就是它,值 `{00021401-…}`。
**实证**(本机注册表,只读):
- `HKLM\SOFTWARE\Classes\CLSID\{00021401-0000-0000-C000-000000000046}` 默认值 `Shortcut`,`InprocServer32 = C:\Windows\System32\windows.storage.dll`,`ThreadingModel=Both` → 真类工厂;
- `{000213F0-…}` 在 `HKLM\SOFTWARE\Classes\CLSID` 与 `HKLM\SOFTWARE\Classes\Interface` **两处都没有键** → 抄来的值既不是类、本机也没登记过它。
**定因**:`CoCreateInstance` 拿第一参 rclsid 去查 `HKCR\{rclsid}\CLSID`,查不到就返回 `REGDB_E_CLASSNOTREG(0x80040154)`。ShellLink 的三个真实值是:类工厂 `{00021401-…}`(注册表名 `Shortcut`)、`IShellLinkW` IID `{000214F9-…}`、`IShellLinkA` IID `{000214EE-…}`(`windows-0.62.2` 元数据 `Shell/mod.rs:56159 / 39947 / 39201`)—— 手抄的 `{000213F0-…}` **与三者皆不同**,且在 windows 0.62 元数据全库零命中、本机两 hive 也无键:它不是类工厂,rclsid 查询必然落空。COM 初始化姿势(`CoInitializeEx` 三态:S_OK 配对 uninit / S_FALSE 同样配对 / `RPC_E_CHANGED_MODE` 借用不 uninit)本就与 hanxi `internal/platform/windows/shortcut.go:63-75` 同口径,不是嫌疑;调用线程是 std 测试线程还是 tokio worker 都一样,因为 `ThreadingModel=Both` 允许 MTA 内创建。hanxi 之所以从不踩这个坑:它压根不碰 ShellLink 的 CLSID,走 `oleutil.CreateObject("WScript.Shell")` 的 ProgID 激活 + `IDispatch` 属性写入(hanxi `shortcut.go:77-118`)。
**修法**:`create_link`/`read_link` 一律用 crate 导出的 `ShellLink` 常量,删掉手写 GUID 字面量;顺带补 `read_shortcut`(`IShellLinkW::GetPath/GetWorkingDirectory/GetDescription`)并把 `create_shortcut_in` 的目录注入做成一等入口,`create_desktop_shortcut` 退化为薄封装。回归闸:`shortcut::tests::clsid_comes_from_the_crate_not_a_hand_copied_literal` 钉住常量值与注册表一致,`bg-win32/tests/shortcut_url_probe.rs` 在临时目录里建真 .lnk 并回读三个字段(不碰机主桌面)。
**纪律**:① 报 `CLASSNOTREG` 先证"我们传的是不是注册过的 CLSID",不要先假设"系统缺件"——同机同目录有活的同类产物就是反证;② 依赖元数据生成绑定时,**断言符号存在性要按新版命名规则查**(`ShellLink` 而非 `CLSID_ShellLink`),查不到常量不等于没有常量;③ 宁可多写一个入口(目录注入)让成功判据落在临时目录,也不要留"只有真机才能验"的死结;④ 回执能说话了不等于功能通了,**每一层修复都要有下一层的证据**。

## #34 · 缓存的守卫把「使用版本」的目录烧成常量:切了 active,启动还是旧版本

**症状**:机主原话「我把 1.1.0 设置为使用版本后,再想把 1.1.1 版本设置使用,打开还是旧版本」。
**排查**:指针这一侧是对的 —— `bg-artifact/src/tree.rs` 的 `Tree::current_exe_dir()`(判据 `Tree::resolve_current`:active 优先、失效回落最新已装)每次都读盘,`set_active` 也真写了 `active.txt`。错在**消费侧**:`bg-app/src/bootstrap.rs` 的 `with_guard` / `win_command_flow` 从 `Core::guards` 取实例时,只有"表里没有"才用**当次算出的目录**建新的;表里有的那份是上一次操作建的,而 `bg_process::Guard::new` 在那一刻就把 `install_dir.join(rule.exe)` 折成了 `exe` 字段。于是缓存复用 = 目录被二次固化:`Guard::start()` spawn 的仍是旧版本的 exe,工作目录、`exe.exists()` 的 absent/stopped 判据、外部同名匹配的名字源也全跟着旧目录。
**定因形状**:**"值在创建时算对"不等于"缓存在使用时还对"**。`current_exe_dir` 的判据单源没被破坏,破坏它的是"把判据的结果存进一个按模块长期复用的对象"这一步 —— 缺陷不在指针、不在树,在装配根的缓存借出路径没有重新问一次。同类风险面还有 `hosted_uninstall`/`instance_probe` 现造的探测器(它们本来每次新建,所以不受影响)。
**修法**:借出时对齐,不做缓存作废。① `bg_process::Guard::relocate_to(&mut self, install_dir)` 把 `exe` 对齐到传入目录并作废探活缓存时间戳,**自有进程在世时直接返回 false**(句柄与 exe 归属都是那个进程的事实,改路径只会把状态判据串到别的目录上 —— 那正是"切版本切出孤儿"的形状,撞 S4 红线);② `bg-app::bootstrap::take_guard(guards, spec, exe_dir)` 成为装配根借出守卫的唯一入口,`with_guard`(启停/唤起)与 `win_command_flow`(命令钮冷启动)都先经过它。没有选"Guard 持有解析函数"那种形状:那要把版本树判读灌进 bg-process,而目录怎么算是落位面(`bg_artifact::Tree`)的事实,守卫层只该知道"我从哪个 exe 起的"。
**闸**:`guard.rs` 的 `relocate_follows_the_active_version_dir` / `relocate_never_repoints_a_live_instance`(在世自有实例用测试进程自己的 pid 表示,零真进程)/ `relocate_repoints_after_the_instance_is_gone`;`bootstrap.rs` 的 `cached_guard_follows_the_active_version_on_borrow`(设 A → 借出解析到 A,设 B → **必须是 B**)/ `take_guard_alignment_invents_no_instance` / `cached_guard_follows_the_fallback_after_active_dies`。变异验证:停用 `take_guard` 里那次 `relocate_to` → 前后两条同时红,报错就是机主看到的形状(left=1.1.0\tool.exe,right=1.1.1\tool.exe)。
**纪律**:① 任何"按 id 长期复用的执行对象"都不得持有**判据的结果快照**,要么每次借出重新对齐,要么干脆不缓存 —— 对齐点必须是唯一的入口函数,散在每个调用点迟早漏一处;② 改缓存不如改判据消费点:作废/重建缓存在有在世句柄的场合就是制造孤儿,"改一个字段"比"换一个对象"安全;③ 测试钉"必须是新值"而不是"不是旧值",否则回落实现也能蒙过断言。

## #35 · 没有常驻 ticker:外部把被托管程序退了,百工的徽标一直停在「运行」

**症状**:机主原话「我启动后,直接在外部退出截图功能,百工还是运行」。
**排查**:`pump.rs` 里"手动查更"的注释自陈「一轮扫描(启动一轮 + 手动,**无常驻 ticker**)」,`main.rs` 只在启动后 20s 跑一轮雷达 —— 说的是**更新雷达**,却被当成了整条状态面的口径。事件面上 `Event::Instance { module, state }` 在 `bg-rpc` 早就存在,`pump::apply_event` 里那一支只有一行 `tracing::debug!`,是个**空壳接收端**:没有任何东西发,也没有任何东西消费。于是"进程在外部没了"这件事没有任何观测源,徽标、PID、运行时长、「结束外部实例」那颗钮全停在陈值。
**对照 hanxi(实证,不是印象)**:hanxi **有** 5s 常驻轮询,且它管的正是这件事 —— `internal/modules/airsnip/service.go:28-31` `watchInterval = 5 * time.Second // 外部实例感知轮询间隔`,`service.go:103-126` 的 `activate()` 起 `time.NewTicker(watchInterval)`,每拍只调 `engine.RefreshExternal()`;bcu/bili23/ccswitch/dbx/ddnsgo/everything/flclash/gonavi/guoheview/heukms/keyviz/litemonitor/openidea/papertodo/paseo/piclite/piik/quicklook/recordly/rufus/rustdesk/subnetdesk/translucenttb 同一常量同一起法。它轮的是**进程探针**(`packages/go/supervisor/engine.go:324-345` classify → probe.Inspect),零磁盘 IO;"自有实例的存活由引擎 hold 的进程句柄感知,不需要轮询"(`airsnip/service.go:101-102` 原注)。不抢用户屏幕靠三道闸:① 在途不刷(`engine.go:330-332`);② 探针瞬时失败不改变状态(`:334-337`);③ **无变化不广播**(`:570-616` 的 `changed` 闸,原话如此)。另外 `GetStatus`/`dispatch` 之前各做**一次即时校正**(`service.go:393-404`、`:468-472`)。而 hanxi 的**更新**调度器才真是"无常驻":`internal/updatewatch/scheduler.go:130-132`「不注册任何周期任务」,只有 `defaultStartDelay = 60 * time.Second` 后的一次首检 —— 百工把这两条轴混成了一句话。
**修法**:补常驻实例状态轮询,形状照 hanxi 而数据面用百工自己的单源判据。`pump.rs` 新增:① `STATUS_POLL_INTERVAL = 5s`(取 hanxi 实证值)+ `PollClock::due(now_ms)` 周期判据(假时钟可钉;切片 500ms 睡眠,退出收手不必等整拍);② `observe_round(core, targets)` 逐模块现算落位目录 → `bootstrap::instance_probe`(与总览/强杀同一条探活链,不另写一份),**刻意不碰 `sizes` 的目录 walk**,并让开 `Core::hosted_inflight`(= hanxi 那三档的等价物)、`unconfirmed` 不进这一轮(= 探针瞬时失败不改状态);③ `status_events(&mut ledger, round)` 纯函数去重,账的语义是**界面上此刻显示的档**(`apply_overview` 落地时也写同一张表),不是"轮询自己上一轮读到什么"—— 否则用户手动刷新拿到的更新档会被当成"没变"永久漏掉;④ 绘制侧 `apply_instance_status` 只改实例位(徽标档/色档/PID/时长/强杀钮/版本行"在跑"圆点),在途不画、等值不写、`kill-*` 弹层私有位一个字都不碰;为让那颗钮不重拉总览就能复原,`HostedPage` 把 terminate 的**声明位**与**运行时闸**拆成 `terminate_slot` + `terminate` 两位。
**闸**:`status_events_broadcast_only_on_change`(同状态喂 5 轮只发 1 次;同 status 换 pid 仍算新事实)、`status_event_carries_only_instance_facts`(载荷只有 status/pid)、`status_round_without_reading_keeps_the_ledger`、`poll_clock_period_is_hanxi_five_seconds`(4999ms 不扫、5000ms 扫;迟到一拍不补扫)、`status_poll.rs` 四条观测侧(含"假体积槽位被覆写 = 真扫了目录"的覆写检测、在途让开、absent 档、轮询覆盖面)、`ui_navigation.rs::instance_status_poll_scenarios`(一个事件内 running→stopped 改口、**零新命令**、体积文案原封不动、身份框数据不被冲掉)。变异验证:去掉 `status_events` 的等值闸 → `status_events_broadcast_only_on_change` 红;而 `ui_navigation` 那条在变异下仍绿,证明绘制侧的等值闸独立成立(两层各有一道,不是一道的两份抄写)。
**纪律**:① **"上游没有周期任务"这种口径必须分轴核对**:hanxi 无常驻的是更新雷达,有常驻的是实例感知 —— 把一句注释的口径套到另一条轴上,就漏掉了整条状态面;② 常驻轮询的**成本判据**是"这一拍读了什么":只读进程事实(探针级)可以 5s 一遍,凡触发磁盘 walk/远端取数的都必须由事件驱动 —— 去重表要记"屏上此刻显示什么",否则要么永久漏更新,要么每拍重拉整页;③ 状态广播一律"变了才发",绘制一律"等值不写",并且轮询必须让开在途操作(引擎侧与绘制侧各一道),不然用户点下去的那一刻屏幕会自己翻脸。

## #36 · `PopupWindow` 不吃 `visible` 绑定:属性一路"真",屏上从来没有面板

**症状**：要给 N10 悬停浮层出真机图，怎么拍都没有气泡；顺带怀疑 450ms 定时器不算事件上下文。
**排查（三轮差分，全部隔离实例）**：① 真光标 `SetCursorPos` 移到行上 → 行有 hover 底色（hover 沿到了）、浮层无；② 泵定时器置 `NavTip.show = true` → 浮层无；③ 临时在 `main.slint` 的 hover 回调里**不经任何定时器**直接 `show = true` → 仍无。三轮把"定时器/焦点/第三道门"全排除后，C13 用同一控件、同一次真点击做最小复现：`visible: root.flag` 版空白，`clicked => { pop.show(); }` 版黄块当场在场。**根因**：Slint 1.19 的 `PopupWindow` 运行时面只有 `x/y/width/height/close-policy/is-open + show()/close()`，`visible` 属 window 组但不据此建窗（`builtin_elements.rs:3516`）。
**连带发现（比原问题更糟）**：同一条绑定也用在 Ctrl+K 搜索面板上 —— 也就是说**面板在真机上从未真开过**。而 PLAN §2 与阶段 4 台账里"Ctrl+K/Esc 链路已验"的验法是断言根属性 `palette_open` 翻转：属性一直是对的，屏上一直是空的。
**修法**：两个弹层都改「镜像位 + `changed 位 → show()/close()`」，`close-policy: no-auto-close` 让镜像位成为唯一真相（自动关窗会造出"属性真、屏上没有"的第三态）。代价：`no-auto-close` 之后"点面板外关闭"消失 → 用 `search-pop.is-open` **单向**同步 `palette_open = false` 补回（方向只能一个，写回环就是自我毒化）。可测位 `NavRail.viewport-height → root nav-viewport-height` 同批补上（见 #36 附带的视口回归）。
**闸**：`nav_c13.rs` 的 tip-open/palette 门逻辑断言（show/confirm/palette 全组合 + 悬停即收）+ 三帧真机图（`target/c13-palette-open.png`、`c13-palette-closed.png`、`n10-hover-bubble.png`）。
**纪律**：① **弹层/浮层/窗类验收，判据必须落在可见面**（截图或 `is-open`），属性位翻转不算证据 —— 与 #18（红点只加不灭）、#25（把显示文本当系统事实）同族，这次是"把属性当屏上"；② 取证钩子必须抓**屏幕合成面**而不是 `PrintWindow`：`PopupWindow` 是独立原生窗，不在主窗设备上下文里（`BG_SMOKE_SHOT_MODE=screen`）；③ 一句"已验"如果只验了内部状态，它比"未验"更坏 —— 后人会拿它当结论继续盖楼。

## #37 · 侧栏分组区视口被一块"时代遗物垫块"对半分:内容没超量也得滚

**症状**：加了「常用与最近」两行之后，折叠态侧栏只剩两组可见，下方约 200px 空白，滚动条轨道断在半空。
**排查**：底栏前那块 `Rectangle { vertical-stretch: 1; }` 是**平铺列表时代**的产物（当时用来把行顶上去）。两层结构下它和分组 `ScrollView` 同为 stretch=1，于是把剩余高度**对半分**：视口 ≈177px（正确 ≈340），空白全堆在没人用的地方。
**修法**：删垫块，底栏由 ScrollView 独占 stretch 沉底。
**闸**：`nav_c13.rs` 用 6 组 + 6 条 recents 假数据、768 窗高，show 一帧读 `nav-viewport-height` 断言 > 260px。**灵敏度已实测**：把垫块临时加回去 → 闸当场红「=768 窗高下 177.5px」，还原即绿 —— 不是永真断言。`win.show()` 的失败也必须响：窗没真起来时读到的布局值是 0/旧值，那条闸就"绿得没有意义"。
**纪律**：① 结构换代（平铺 → 两层）时，**旧布局里的撑位件必须重新证明它存在的理由**，留着就是隐性抢高度；② "内容多到要滚"与"视口自己缩水"要分开判据：前者允许滚动条，后者一律算回归 —— 断言写在视口高度上，不写在内容高度上。

## #38 · 「崩了就退出」被当成钩子行为，实际执行机制是编译档设置

**症状**：要把 B9 崩溃兜底做成端到端闸（以前它挂在"要机主亲眼看一下"的清单里）。钩子文本那组单元测试早就绿，所以预期是"真崩一次，进程收手、现场落盘"两条一起过。
**排查**：真 spawn 一个 debug 产物、在 **UI 线程的 Slint 定时器回调**里 `panic!`（与真实崩溃同线程同栈位）。现场行进去了 stderr，四个字段齐全 —— 但**进程 7 秒、14 秒两次取样都还在跑**，事件循环照常泵。也就是说"崩了退出"这件事在 debug 档**不成立**，而单元测试全绿，没有任何东西会响。
**根因**：`panic="abort"` 写在 `[profile.release]`。发布版一崩立刻收手靠的是这一行；钩子只负责**留现场**，不负责**让进程死**。debug 档走 unwind，panic 从定时器回调冒出来被事件循环接住，于是出现机主明确否决过的那副样子：界面还在、数据半截。
**修法**：不"顺手改行为"（把 debug 也改成 abort 会毁掉本地调试，加 `catch_unwind` 更是反方向），而是**把裁决的执行机制钉进闸门**：`gate(profile)` 逐条对值 `[profile.release]` 的五项（`panic="abort"` + 体积那四条原因项），谁改回 `unwind` 或删掉谁当场红；崩溃现场本身由 `crates/bg-app/tests/crash_scene.rs`（`#[ignore]`，真起真收）验"恰好一行、字段齐、默认钩子没被吞"。
**连带踩坑（判据形状）**：认"现场那一行"最初用 `含 "PANIC"` 作特征，结果环境变量名 `BG_SMOKE_PANIC_MS` 自己撞出第二行，`assert_eq!(len,1)` 红 —— 改成认钩子独有的 `线程=` 字段。**特征要挑"只有它有的串"**，别挑碰巧出现的词（与 #25 同一族：拿显示文本当判据）。
**纪律**：① 一条行为裁决如果**由编译档兑现**，那档就得进闸 —— 单元测试测不到它，红也不会响；② "崩了退出"与"崩了留现场"是两件事，验收要分开写，混在一条里就会出现"钩子测绿了，退出没人管"。

## #39 · 数"有没有人用它"要用符号名，用模块名会造出假案

**症状**：机主问"还剩多少账"，我照 BASELINE §2.5.2 的状态列回答"A2/A3/A4 已完"。回头抽查发现装配根里根本没有调用点，于是改成"原语已实装、零消费点"（这条改口是对的）。但同一次抽查顺手数 `jobobject::` 时得到 0，我当场把它写成"托管进程树兜底没接、宿主被强杀会留孤儿"——**这条是假的**。
**排查**：`bg-win32/src/lib.rs:56` 有 `pub use jobobject::Job;`，消费方写的是 `Job::create_kill_on_close(...)` / `job.assign(...)`（真身在 `bg-process/src/guard.rs:398` 的 `CREATE_SUSPENDED → assign → resume`，S4 流程**确实接了**）。按模块名 `jobobject::` 去 grep，永远数不到走再导出的调用点。
**修法**：判"有没有消费点"按**符号名**数，不按模块路径数。本次定稿的复核清单：`run_elevated` / `is_elevated` / `HotkeySpec` / `hotkey::spawn_in` / `send_line` / `quicklook_pipe_name` 产品侧各 0 处（A2/A3/A4 的零成立）；`Job::create_kill_on_close` 2 处（jobobject 不是缺口）；`registry::` 7 处、`notify::` 10 处、包渠道 9 处（这三行才是真"已实施"）。
**纪律**：① 一个 crate 的对外面如果走 `pub use` 再导出，**按模块名数消费点必然漏** —— 要么数类型/函数名，要么先读 `lib.rs` 的再导出表再决定 grep 什么；② "某功能没接线"这种结论比"已实施"更容易伤人（前者会催生返工与新增工期），落笔前必须自己找一遍反例，找不到反例才算数；③ 台账里"已实施"三个字要带**层次**：原语 / 装配根接线 / 屏上可见，三档分开写，混着写就会出现"A3 已实施"其实只到原语这种事。

## #40 · 取证工具必须先过"正对照"，否则会把量具故障读成产品缺陷

**症状**：N10 悬停气泡的"屏上在场"一直挂在"只能机主亲眼看一下"那批里。今晚想做一台自动量具：真起进程、真把光标移到侧栏行上、然后枚举本进程顶层窗，要求"有一扇无标题窗随文案变宽"。第一轮结果是**四个 y 坐标都没窗变宽**，看起来就像"气泡确实没出"。
**为什么这条结论当时不能签**：量具自己没被验过。三步把它拆开才看清：
1. `windows_for_pid` 的语义是"用户点得到的窗"，它**跳过空标题与不可见**的窗 —— 拿它数浮层永远数到 1 扇主窗；换成不过滤的枚举后，多出来的是 `MSCTFIME UI` / `Default IME`（IME 辅助窗，`PrintWindow` 直接失败）和一扇 **14×14 的无标题窗**。
2. 那扇 14×14 的窗**不悬停也在场**，类名查出来是 `Winit Thread Event Target`（winit 的事件窗口），根本不是浮层。
3. 于是加**正对照**：用已经证过能在屏上出图的东西当对照 —— 搜索面板（`target/c13-palette-open.png` 是它的既有证据）。结果面板开着时，枚举里**照样没有任何窗变宽**。
**结论**：Slint 的 `PopupWindow` 在 Windows 上不出现在顶层窗枚举里 ⇒ **窗口枚举这台量具看不见浮层**，它报的"没有气泡"是量具故障，不是产品事实。N10 的屏上档因此**仍未证实**（既没证有，也没证无），继续挂"要人眼看 / 需屏幕合成面取证"。今晚那台窗口枚举闸连同它的支撑口一起删掉了，不留死码。
**纪律**：① **任何新取证面，先拿一个已知成立的事实喂它**（正对照），过不了就不许用它下结论；把这条写进测试里（本例的测试就是靠 `assert!(control_hit.is_some())` 把自己否掉的）；② 判据要认**变化量**而不是绝对值 —— 常驻辅助窗的存在会让"有没有一扇 ≥60×20 的窗"这种断言既可能假阴也可能假阳；③ 顺手保留的真改进：`smoke_hover` 现在**先把本窗置前**再移光标，否则机主别的应用盖在那个点上时悬停沿根本不触发，那又是一类假阴性。

## #41 · 派工单引的是四天前的 grep 读数，三条前提当场过期

**症状**：D35 的接线清单（`TASKS-NANAZIP.md` §8.1，2026-12-04 实测）写死三条"现状"：方言 `mod.rs` = 305 行超预算、nanazip 未注册、`dispatch_offline` 的骨架模块数钉 4。2026-12-06 照这张表派工，子任务开工第一件事就是复核，三条**全部不符**：

| 派工单 | HEAD 实况 | 复核命令 |
|---|---|---|
| mod.rs 305 行 > 300 | **232 行**（305→232 早在 `9a1621d` 拆出 `status.rs` 时就做完了） | `git show 9a1621d~1:crates/bg-modules/src/nanazip/mod.rs \| wc -l` = 305；当前 `wc -l` = 232 |
| 未注册 | `bg-modules/src/lib.rs:21` 已挂 `pub mod nanazip;` | `grep -n '^pub mod ' crates/bg-modules/src/lib.rs` |
| 断言钉 4 | 已钉 **5**（只有注释还写"四骨架模块全量"） | `grep -n "骨架模块" crates/bg-app/tests/dispatch_offline.rs` |

子任务白跑一轮"收口"，实际只剩注释与措辞可修。**根因不在派工的人，在账本本身**：§8.1 那张表的标题是"当场 grep，可复跑"，但它没有"何时复跑"的约束 —— 一句"可复跑"挡不住四天的漂移。
**修法**：① 派工单里凡引用现状读数的，一律写成**命令 + 判据 + "开工前必重跑"**，并把复核写成任务第 0 步（本轮起新批任务书都这么写，`ImportLocalChain` 是第一份）；② 台账里"现状"类小节加**日期戳 + 过期条件**（哪件事一旦发生这段就作废），别再让旧读数冒充现状；③ 同批顺手纠出的两处真假话（`radar_opt_out` 注释说雷达"待接线"而 `radar.rs:148-180` 其实早走了包注册查询；`mod.rs` 头注说装配根"已截获 remove_cache"而实测零调用点）属于同一族：**注释描述的是意图，不是事实**。
**纪律**：读数是易腐品。任何"现状"陈述，要么当场重跑，要么标成历史读数并写清它哪天可能作废 —— 与 #25（工具的显示文本 ≠ 系统事实）、#28（写了 ≠ 能用）、#39（数错符号就造假案）同族，这条是**时间维度**上的那一支。

## #42 · 量具失效不报错：release 编不过，gate(size) 却照样"OK"

**症状**：08:00 收工量体积，`cargo build --release --workspace` 报 E0425 两处（`bg-app` lib），
可 `cargo run -q -p xtask -- gate` 的 `gate(size)` 一路返回 **OK**，还给出 `12.13 MiB ≤ 15 MiB` 的漂亮数字。
那个数字是**上一次成功构建留下的旧 exe** 的体积 —— 闸读文件，不负责证明文件是新鲜的。
`git log -S` 定位到坏点在 `e215651`：`pump.rs` 的 `smoke_shot` 本体没加
`#[cfg(all(debug_assertions, windows))]`，而它调用的两个编码器和 `main.rs` 的调用点都加了
⇒ debug 全绿（`cargo xtask check` 76 组 exit=0 也全绿），release 单独编不过。

**代价**：今晚所有"体积没涨"的结论都建立在旧产物上。重建后真值是 **12.48 MiB**（多 0.35 MiB），
结论方向没翻（仍在预算内），但**数字是错的**。

**纪律**：
1. 凡是"读现成产物"的闸（体积、perf 起 exe），必须先把**构建本身**纳入同一条命令链；
   构建失败就不许让闸继续报 OK —— 待办已记 `MODULES.md §6.7` 姊妹条。
2. `cargo check`/dev 测试全绿**不等于** release 可构建：cfg 分档的坏点只有 release 看得见。
   每天收尾至少跑一次 `cargo build --release --workspace`，别只在量体积那天跑。
3. 与 #25（工具的显示文本 ≠ 系统事实）、#28（写了 ≠ 能用）、#41（旧读数 ≠ 现状）同族，
   这一条是**量具维度**的：闸报"OK"不等于量的是你以为的那个东西。


## #43 负载敏感判据：红点不在 socket，在**能力闸每次现读盘**（2026-12-07 06:3x 记，06:5x 按源码改正根因）

**症状**：全量 `cargo xtask check` 报
`crates/bg-modules/tests/portscan_spec.rs::fingerprint_reserved_field_stays_empty_like_upstream` 红，
panic 在 `:1022` 的 `v["ports"].as_array().unwrap()` ⇒ `None`（回执里**连 `ports` 这一格都没有**）。
单独跑该文件 **58 passed / 0 failed**；与 `cargo build --release` 并行时红。

**我第一版根因写错了**（当时写的是"真连 `127.0.0.1:22` + 扫描吃时限，负载下超时"）。
按源码重查，**这条判据的探针是假的**（`wired(Fake::new(Behavior::AllOpen), …)`，一行 socket 都不走），
丢键来自**派发之前的能力闸读盘**，一手三处：
1. `bg-kernel/src/capswitch.rs:448-468 read_capped()`：`metadata`/`read` 除 `NotFound` 之外的 IO 错
   一律回 `Err("… 读取失败: …")`（`:463`/`:468`）；
2. 读失败 ⇒ 整体不采信 ⇒ `Decision::GrantUntrusted(reason)`（`capswitch.rs:215`，Display 在 `:234`
   「授权档不可采信,全部受闸能力拒绝 —— {r}」）—— 这是**故意的 fail-closed**，不是 bug；
3. `bg-modules/src/portscan/mod.rs:131-141 gate_refusal()` 回的是
   `{ok:false, status:"refused", stage:"gate", decision, says, noPacketsSent:true}` —— **这张表里根本没有 `ports`**。

⇒ 机器被并行构建打满时，`capswitch::check` 现读 `capabilities.json` 撞到 IO 错，方言如实回拒形，
判据却假定"永远拿到结果表"，于是 `unwrap()` 炸。**红的是判据的假设，不是产品代码，也不是网络。**

**教训（四条）**：
1. **拒形/失败档也是产品输出**：凡是"回执可能整段缺字段"的判据，必须按档判（拿到表就逐行核，
   没拿到就核"它有没有如实说清为什么没扫"），**不许 `unwrap()` 一枚可能缺席的键**。
2. **"零网络/零系统调用"这类宣称要能自证**：`portscan_spec` 头注原写"零系统调用"，而它每条判据都经
   `temp_state_root()`/`write_grants()` **真写 OS 临时盘**、能力闸**真读**那份文件 ⇒ 宣称本来就不成立。
   与档案 #28（写了 ≠ 能用）同族：**注释里的能力宣称也是"写的"**，一样要能被反例打红。
3. **修完之后**（07:2x 主会话）：通用件 `rows_or_honest_refusal(v, key)` 已推广到本文件全部走闸判据
   （含真 socket 那条），三处可崩的 `as_array().unwrap()` 换成守卫给出的表；
   **并行负载复跑两轮，各 58 passed / 0 failed**。⇒ 这一格销账，但纪律留下：**新增走闸判据必须按两档写**。
4. **量具之间会互踩**：全量 check 与 release 体积构建**不许并行**（都吃满 CPU/IO）。本轮先确认
   单跑 58 绿才没去改无辜代码 —— 但**别把"负载"当万能解释**：#43 第一版就是拿"负载"圆过去了，
   真机制是 fail-closed 读盘。
4. 与 #41（旧读数 ≠ 现状）同族的另一面：**"我当时看到的红" ≠ "红的原因"**。
   先读源码找那条路径上唯一能产出这个形状的地方，再下结论。

## #44 归因句里的"根因"没有当场证据（2026-12-07，D88 记账时自抓）

**现象**：`8966d7f` 提交信息写「今晚 git push 重试 40+ 次的根因是这台机器要靠代理/镜像出网」。
**当场复核**：`netsh winhttp show proxy` 回 `Direct access (no proxy server)`；`ProxyServer` 与 `AutoConfigURL` 两键**不存在**。⇒ 归因**错**，这台机器没有代理，推送失败与代理无关，真实根因未定（观察是 443 间歇性 reset，属链路侧）。
**错因**：先有结论再找证据。同一晚第三次犯（前两次：#43 第一版拿"负载"圆场；§48 那句"Rust 生态没有纯 Rust 的 RAR5 解码器"只查了两枚绑 C++ 的 crate 就下全称结论）。三次的共同触发条件是**赶收工时间**。
**纪律（本条新增，可判）**：**台账/提交信息里出现"根因 / 同因 / 因为"这类因果断言，必须附一条当场跑出的命令与输出**；跑不出来就写成"未定根因，观察是 X"。连带一条：D88-b 那格（引擎不读系统代理）在**没有代理的机器上永远不会暴露**，所以它的价值只能是"换网络环境的健壮性"，**不许写成今晚任何一次失败的解释**。

**#44 补一句（15:5x 当场生效一次）**：归因到某个程序之前，**必须按数据目录 / 父进程分组**——同名进程总数不是该程序的开销。实例：`msedgewebview2` 总数 24 进程 / 2,741.6 MiB，按 `--user-data-dir` 拆开后是腾讯元宝 1,484.2 MiB、**被托管的 openidea 自己** 748.9 MiB、hanxi 宿主 508.4 MiB。若按总数报"WebView 栈吃 2.7 GB"，**高估约 4 倍**，而且会把"被托管软件的开销"错记到宿主账上（正是 R14/D19 那条红线）。详见 DECISIONS.md §63.3。

**#44 补第二型（16:2x，D91 取证时自抓）**：上一型是"归因没有当场证据"，这一型是**"读数取错了位置"**。命令写成 `ERR=$(tar ... 2>&1 | head -2)` 之后读 `$?`，拿到的是管道末端 `head` 的退出码而非 `tar` 的，于是打出"报错但 exit=0"这种自相矛盾的读数——**若照它记账，会得出"bsdtar 退出码不可信"的假结论，足以否掉一整条技术路线（D65 的 0 MiB 那条）**。已重测（`2>file` 不接管道）：损坏包真实退出码 1、干净包 0。
**纪律**：**测退出码的命令不许接管道**；要看 stderr 就重定向到文件再读，`$?` 紧跟命令本体取。**读数是测出来的，取错位置测出来的数是假的。**

**#44 补第三型（12-08 15:2x，D95 记账时当场撞上）**：给待裁清单第 16 行做替换时，我**凭记忆写了匹配串**（写成「现在这答案是空的」），真实文本是另一句 ⇒ `assert` 当场失败，那一半改动没落盘（前半截 §69 已写入并已提交推送）。
**与前两型的关系**：#44 第一型是"归因没有当场证据"，第二型是"读数取错了位置"，**这一型是"改动定位凭记忆不凭现值"**——本质同一个病：**拿印象当现值**。
**当场深查后的真根因（比"凭记忆"更难看，也更有用）**：本轮 `IndexError` 不是行号记错，而是**我把文件改成了混合换行**——原文件是 CRLF，而我这两轮用三引号追加的段落内部是 LF（实测 CRLF 361 个 / 纯 LF 878 个）。脚本里 `nl = '\r\n' if '\r\n' in b else '\n'` 按"主换行符"切分，于是 `split('\r\n')` 只切出 362 段，而 `grep -n` 按 LF 数出 1239 行——**同一个"第 462 行"，两种口径，索引自然越界**。已把两个文档的换行统一回 CRLF。

**纪律**：**同一文件只许一种换行**（本仓 CRLF）；追加段必须按检测到的 `nl` 逐行拼接，不许直接塞三引号原文；跨工具引用行号前先确认口径（`grep -n` 数 LF，脚本可能数 CRLF）。断言失败后必须查清"哪一半已生效"（本轮 `git log` + `grep -c '^## 69\.'` 双证），不许盲目重跑整段脚本（会重复插入）。
**再补一句（本轮当场看到的后果）**：换行归一被提交在同一个 commit 里，`git diff --cached --stat` 报了 **1,758 行变化（882 增 / 880 删）**——整份文件被当成改动，**真实的那一行改动被彻底淹没**。
**纪律**：**换行/编码归一必须单独一个提交**（commit 信息只写这件事），真改动另起一条。否则事后翻账看不出到底改了什么，`git blame` 也会全部指向那一发归一。
## #45 手数的集合计数必错（2026-12-08，D98 记账时现读才发现）

**现象**：`§70.3` 我写"hanxi 有、百工从没做过的模块 = **24 个**"并手列了名单。用脚本现读两仓库目录算并集/差集，真值是 **26 个**，漏了 `gonavi` 与 `paseo`——**而漏掉的那个 `paseo` 恰好是本轮最有价值的一格发现（套娃：hanxi 托管着 Paseo 自己）**。**漏的不只是一个数字，漏的是风险本身。**

**错因**：**手数。** 与 #41（引旧读数派工）、§66.8（时间戳照抄上一节）同族：**拿印象当现值**。但这一型更隐蔽——**手数的错不会自己冒出来**，除非重算一遍。

**纪律（可判）**：
1. **集合类计数（并集/差集/交集、目录清单、名单）一律脚本现读**，并在台账里写清口径与剔除项；
2. 台账里凡是"N 个"后面跟着一串名字的，**N 与名单必须同批生成**，不许先写 N 再凑名单；
3. 重算后若有出入，**就地改正并留错因**（本轮 §70.3 已改，本条为登记）。

**附带收获**：正因为这次重算，才发现 `paseo` 在 hanxi 名下（`hanxi/internal/modules/paseo/service.go:479` 自陈"均为 hanxidata 托管 exe，即 hanxi 亲手所放"）——**已挂待裁清单第 17 行 D99**。
