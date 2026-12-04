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

## #25 · specimen 出图验错对象:没有导航栏的预览件让"列折叠已达标"成为假结论

**症状**:版本表子任务交回时声称"860 宽出 7 列、满足 ≥3 行 ≥5 列",证据图 `target/table-preview-860.png` 确实 7 列齐全。但主会话渲真 AppWindow(`target/final-860.png`)只有 **3 列**——机主点名的「大小、发布时间、架构」在默认窗口看不见。
**根因**(两层):
1. 它的 860 证据来自 `target/probe-preview.slint` 这类**不含左栏导航的 specimen**,整 860px 都给了表格;真窗口里 `Theme.rail_w` + 页面内边距 + 卡片内边距吃掉约 255px,表格只拿到 ~605px。**阈值是在错的容器上验证的**。
2. 更隐蔽:`main.slint:29-32` 写死 `preferred-width: 860px`,而 **`slint-viewer --size` 对它有无效**(实测 860/1000/1240 三档出图字节数完全相同 = 同一张图)。所以"换宽度验阈值"这条路径在工具层面就不成立。
**修法**:派 `TableWidthFix` 在真 AppWindow 上实测三档容器宽度、重定阈值(判据 = 默认窗口下机主点名的五列全显)、必要时改 `preferred-width`/`min-width`,并**必须交真 AppWindow 出图**。
**纪律**:① UI 验收的出图对象必须是**真实顶层组件**(带导航/边距/滚动条),specimen 只能验组件本身;② 用 `--size` 前先看组件有没有写死 `preferred-*`,写死了命令行就骗你;③ 折叠类判据绑的是**容器宽**不是窗口宽,报告里必须给实测像素数,只给"我按阈值实现了"不算证据。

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
