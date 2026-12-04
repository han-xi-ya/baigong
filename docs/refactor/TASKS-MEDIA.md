# 任务书：媒体影音 4 托管模块集成 + 并行排期

> 机主要求：集成 hanxi「媒体影音」（`catalog.go` 里 `Category: "media"` 恰好 4 个），并给出排期。
> **并发纪律（机主定的硬约束）：主会话同时在跑的子任务不超过 8 个。** 派工前先数，满了就排队，不许超发。

## 1. 目标模块与形态（实测，非推测）

| 模块 | hanxi 描述 | 能力面 | 引擎形态 | 上游 |
|---|---|---|---|---|
| **bili23** | B 站视频下载器 | hosted-versions + managed-process + tray | **便携 zip**（现有引擎够用） | GitHub `ScottSloan/Bili23-Downloader` |
| **piclite** | PicLite 图轻（图片/GIF 压缩） | hosted-versions + managed-process + tray | **MSI 管理映像提取**（`msiexec /a … TARGETDIR=`，**免提权、无 ProductCode、不注册系统**）→ copyTree 平铺成便携目录 | GitHub `amiaoapp/PicLite`，资产 `piclite_<ver>_x64_en-us.msi` |
| **recordly** | 开源录屏 | hosted-versions + managed-process + tray | **NSIS 静默安装**（`/S /D=<dir>`）+ 托管进程 + **stable/beta 双通道**（同仓库同资产名，tag 后缀区分，用户可切换并持久化） | GitHub `webadderallorg/Recordly`，资产名恒定 `recordly-windows-x64.exe` |
| **douzy** | Douzy 全能下载器 | **仅 hosted-versions** | **只下载+校验+拉起安装向导**，不接管进程与安装结果 | GitHub `jiji262/douyin-downloader`，资产 `douzy-setup*.exe` |

事实底稿：`docs/refactor/spec-draft-c.md`（bili23:77、piclite:104、recordly:133、douzy:224），需逐条对 hanxi 源码复核。

## 2. 引擎缺口（这一批的真正成本）

4 个模块里只有 bili23 走现成的 zip 通道。其余三个要求**安装通道抽象**，与 nanazip 的 MSIX 是同一族：

| 缺口 | 影响模块 | 说明 |
|---|---|---|
| `install_channel` 枚举（PortableZip / Msix / Msi / Nsis / InstallerLaunch） | piclite / recordly / douzy / nanazip | **已派 SpecCapabilities 扩契约**，一次到位，不许只留 MSIX |
| 「已装」真相来源显式建模 | 全部非 zip 形态 | 目录锚点 / 包注册 / ProductCode / 注册表 Uninstall 项 / **不可知**。**严禁「缓存目录存在 = 已装」**（台账在册反例） |
| MSI **管理映像提取**通道（`msiexec /a <msi> /qn TARGETDIR=<stage>` 定形五元组，**免提权**；payload 从"含 piclite.exe 的目录"递归定位后 copyTree 平铺；另有模块账 `msi-extract.json` 六字段） | piclite | bg-win32 新通道。**不是** `/i /qn` 系统安装 |
| NSIS 静默通道（`/S /D=<dir>`；注册表 `HKCU\…\Uninstall\<子键>` **只读 `DisplayName` + `InstallLocation` 两字段，当外部安装卫兵用**；**刻意不调卸载器**——子键 GUID 派生自 electron-builder appId，多版本后指向哪套不可靠） | recordly | bg-win32 新通道。`UninstallString`/`QuietUninstallString`/`DisplayVersion` 在 hanxi **零消费点** |
| 多版本源（一个模块两个上游渠道） | recordly | **已建模**：`Source::Channels{Vec<Channel{name,source,radar}>}`。recordly = 同仓库同资产名，`IsPre = Prerelease ∥ tag含'-'`，缓存恒存全量、切通道在 get 层裁剪不重拉，beta 不点亮雷达 |
| 「已下载未安装、结果不可知」的 UI 诚实态 | douzy | 不得显示成已装。拉起方式 = `exec.Command + Start`（CreateProcess 直启，**非 ShellExecute**），不 Wait、不绑 JobObject、不探测生命周期；落位前三重校验 = 字节数==API size → 官方 sha256 → **MZ 魔数** |

## 3. 排期（并发 ≤8，按依赖与出活速度）

| 波 | 内容 | 并发占用 | 出口判据 |
|---|---|---|---|
| **M-A（在跑）** | 版本表 UI/接线、Spec 能力声明、msix 核验、piik 取证、控件体系 | 6/8 | 闸全绿 + 控件图机主认可 |
| **M-B（本波，已派）** | `FlclashModule`（纯 spec+方言，零引擎改动，最快闭环）、`MediaFacts`（4 模块安装链取证复核） | 8/8 满 | flclash 全链可用；媒体安装链事实落档 |
| **M-C** | `InstallerChannel`（bg-win32：MSI + NSIS 静默，含注册表/ProductCode 真相查询）、`MsixInstallFlow`（bg-artifact 包缓存通道） | 排队至 M-B 交回 | 参数构造与 hanxi 逐字对齐；真机安装**不在验收内** |
| **M-D** | `Bili23Module`、`PicliteModule`、`RecordlyModule`、`DouzyModule`（四路并行，各占一份 spec + 方言 + 注册） | 4 路 | 四页状态语义正确：未下载/已缓存/已安装/运行中 四态分离 |
| **M-E** | 媒体页 UI 接线 + 更新雷达四维修探覆盖 + 全闸回归 | 2 路 | `cargo xtask check` 全家桶一次通过 |

**硬规则**：任一时刻在跑子任务 >8 即违规；M-C 必须等 M-B 至少交回 2 个才开；M-D 依赖 M-C 的通道落地（bili23 除外，它不依赖）。

## 4. 验收判据（主会话统一执行）

1. 闸全绿：`cargo check` 全 workspace + clippy `-D` + 全部测试 + `slint-viewer --check`。
2. bili23：走通 拉版本 -> 下载 -> 摘要 -> 解包落位（`bili23_` 前缀、锚点 exe 在版本目录根）-> 启动 -> 唤窗 -> 停止 -> 卸载。
3. piclite/recordly：安装参数构造与 hanxi **逐字对齐**（`/a … TARGETDIR=` 定形五元组、`"<installer>" /S /D=<dir>`），注入面拒绝清单有测试；**「已装」真相按实测各归各位** —— piclite = Tree 扫目录 + 版本令牌形状闸 + exe 非空（**hanxi 无 ProductCode、无注册表、免提权**），recordly = 托管目录本身 + 注册表**只当外部安装卫兵**（只读 `DisplayName`/`InstallLocation`，读失败一律放行）。~~已装判定走 ProductCode / 注册表~~（**此条为误记，2026-12-04 由 `InstallerChannel` 实测推翻，见档案 #28/#31**）；卸载与删缓存分离。
4. douzy：只下载 + 校验 + 拉起向导；UI 明确显示「安装结果不可知」，绝不误报已装。
5. recordly 双通道：两个上游渠道在版本表可分辨，不混成一个列表。
6. 全部 Spec 填值逐条有 hanxi 出处；未实现的如实标空 + 注释理由。
7. **真机安装/提权动作需机主另行点头**，不在自动验收内。

## 5. 已知坑（照抄 hanxi 前必须避开）

- **包装目录陷阱**：win zip 常是 `win-unpacked` 平铺归档，中央目录无根包裹，**切勿按「包内单根目录」直觉加收割逻辑**（`spec-draft-c.md:25`，vscode/recordly 点名过同一陷阱）。
- **digest 硬过滤是双刃剑**：flclash 只有 v0.8.85 起资产带官方摘要，更早版本被整条滤掉。百工有 `digest_kind=none` 档，应**降级展示**而非静默剔空整表。
- **信使空转**：flash/piik 这类上游单实例是文件锁，二次拉起直接 `exit(0)`，唤窗必须 EnumWindows 按 PID 直唤，照抄「二次拉起=唤窗」模板会得到无声响假按钮。
- **idle 退出别"补全"**：代理/常驻型工具 `shouldIdleQuit` 恒 false 是产品决策，不是欠账。
- **MSIX/MSI 激活的进程在 JobObject 与句柄体系外**，照搬「托管身份=进程句柄」会误判外部实例且无从终结。
