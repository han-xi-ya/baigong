# 任务书：nanazip（MSIX 包渠道）集成

> 机主已拍板「做」（D5 定案）。本文件是 nanazip 三条子任务的唯一契约源。
> 事实全部来自 `NanaZipFacts` 对 hanxi 的只读取证，逐条带 `文件:行`；**不得凭想象改**。
> 完整取证原文在会话记录 `history://NanaZipFacts`，本文件只收实现需要的硬事实。

## 0. 全局纪律

- 不跑 `cargo build/test/clippy/fmt`（主会话统一验证）。
- **不得调用 PowerShell / `Add-AppxPackage` / `Get-AppxPackage` / `Remove-AppxPackage` / AUMID 激活**做真实系统安装。通道代码只允许：单元测试（纯解析/纯参数构造）+ 显式 `#[ignore]` 的真机用例（机主点头才跑）。
- 不碰机主浏览器；不改 hanxi 仓（只读允许）。
- 新规则注释必须写出处：hanxi `文件:行`，或「hanxi 未实现，百工新增：<理由>」。
- 严格只改各自被分配的文件。

## 1. 形态结论（决定架构，不可绕过）

hanxi 的 nanazip = **零解包落位、零进程托管**：

```
GitHub Releases(stable-only) -> 精确名 NanaZip_<tag>.msixbundle
  -> sha256(GitHub 资产 digest 字段) -> 原包整体缓存 versions/nanazip/packages/<ver>/
  -> 双层 bundle 离线核验(不解包) -> Add-AppxPackage 当前用户部署(免提权)
  -> 装后回查版本全等才算成功 -> AUMID 激活(等价点开始菜单磁贴)
  -> Remove-AppxPackage 卸载(缓存独立保留)
```

- **绝不把 msixbundle 解到 `versions/` 当便携跑**（`tree.rs` 的 zip 锚点通道对它无对应物；`tree.rs:141` 非 zip 拒绝分支就是给它准备的）。
- `layout.tree_prefix` / `anchor` / `process.exe` / `args` / `window_class` / `mutex` / `data_relocate` **全部如实留空**，Spec 里把「包渠道」立为与便携落位**平行的独立形态**，不是「锚点缺失」。
- 卸载 ≠ 删缓存：两个动作、两套文案。「缓存态冒充安装态」已在册为反例（`MODULES.md:60,134`）。

## 2. 包身份常量（钉死，换签名即换身份）

| 项 | 值 | 出处 |
|---|---|---|
| 仓库 | GitHub `M2Team/NanaZip` | `nanazip/version/remote.go:26-27,44` |
| 资产名 | 精确 `NanaZip_<tag>.msixbundle`（同 release 并列还有 `.xml`/`_Binaries.zip`/`_DebugSymbols.zip` 与 `NanaZipPreview_*` 四件，全部不取） | `remote.go:169,172-179` |
| tag 形状 | 硬闸 `^\d+\.\d+\.\d+\.\d+$`（四段） | `remote.go:33` |
| 摘要 | GitHub API 资产 `digest` 剥 `sha256:` 前缀后过 `^[0-9a-f]{64}$`；**缺失/非法则该版本整体不入列** | `remote.go:29,34,49-58,183-187` |
| 剔除预发布 | 三重闸：`Draft ∥ Prerelease ∥ 非四段 tag` | `remote.go:169` |
| Name | `40174MouriNaruto.NanaZip` | `nanazip/models.go:5-10` |
| FamilyName | `40174MouriNaruto.NanaZip_gnj4mf6z9tkrc` | 同上 |
| Publisher | `CN=E310A153-74A9-4D81-800B-857A8D58408A` | 同上 + `version/bundle.go:15-17` |
| AppID | `NanaZip.Modern` | `bundle.go:135-177` |
| AUMID | `40174MouriNaruto.NanaZip_gnj4mf6z9tkrc!NanaZip.Modern`，经 `explorer.exe shell:AppsFolder\` 激活 | `apppackage_script.go:169-190` |
| 下载镜像 | 直连 + ghfast + gh-proxy + mirror.ghproxy（**与 API 侧名单不同**：API 用 `api.github.com → ghfast.top → gh-proxy.com → ghproxy.net`） | `version/downloader.go:15-18`、`remote.go:35-40,129` |
| 超时谱 | 快照查询 20s / 激活 30s / 安装 15min / 卸载 10min / 下载 15min | `service.go:71,195,281,332`、`manager.go:32` |
| 许可 | MIT + 7-Zip/LGPL + unRAR + CC BY-ND 图标：**只能原样缓存，不得再分发或修改 bundle** | `docs/THIRD_PARTY_NOTICES.md:32-40` |

## 3. 双层核验（`MsixBundleVerify` 已在实现，口径如下）

外层 bundle（zip）→ `AppxMetadata/AppxBundleManifest.xml`；内层 `*.msix`（又是 zip）→ `AppxManifest.xml`。

- ZipSlip 闸：绝对路径 / `../` 一律拒；单条目 ≤ **128 MiB**；总解压 ≤ **512 MiB**；大小写去重。`bundle.go:18-19,50-86`
- 外层清单钉三元组 `Name` / `Publisher` / `Version == tag`。`bundle.go:93-95`
- 遍历 `Packages > Package[Type=application ∧ ResourceID==""]` 收架构；内层文件名由 manifest `FileName` 属性给出，**不可猜名**。`bundle.go:104-125,116`
- 内层二次核验：必含 `AppxManifest.xml`（重名即拒）、身份三元组全等、`ProcessorArchitecture` 与外层一致（`neutral` 除外）、`Applications` 必含 `NanaZip.Modern`。`bundle.go:135-177`
- 最后全条目回读一遍强制验 CRC32。`bundle.go:127-131`
- **架构闸必须前置**：本机无兼容架构直接拒（真机 bundle 含 x64+arm64，`meta.json:10-13`），否则 `Add-AppxPackage` 撞 `0x80073CF3` 报迷惑文案。`bundle.go:121-123`
- 核验通过后架构写入 `meta.json`；缓存清单复验走同款全链，任一不过**静默跳过该条**（宁缺毋假）。`manager.go:40-52,170-198`
- verificationMode 字面量：`github-sha256+size+zip-crc+bundle-identity+app-manifest+architecture`。`manager.go:19`
- **不要自实现 MSIX 签名校验**：Azure 短时效证书（~3 天）+ RFC3161 时间戳会让自建链误杀合法包；信任根 = GitHub digest + 清单身份 + Windows 部署栈裁决。`TROUBLESHOOTING.md:473`

## 4. PowerShell 通道（`AppPackageChannel` 契约）

hanxi 实现：一次性 PowerShell 5.1 子进程，System32 固定路径、`-EncodedCommand`（UTF-16LE Base64 脚本）、JSON over stdin、`ProtocolVersion` + `RequestID` 双匹配。
`internal/platform/windows/apppackage.go:76-81,170-205,274-276`、`apppackage_script.go:133-158`

必须照做的细节：

1. 安装：`Add-AppxPackage -Path <bundle 绝对路径> -DeferRegistrationWhenPackagesAreInUse`；降级时加 `-ForceUpdateFromAnyVersion`。`apppackage_script.go:139-151`
2. `-Path` **只认 `.msixbundle`/`.appxbundle` 绝对路径**，Go 侧 + 脚本侧双验。`apppackage.go:218-235`
3. 成功判定唯一可靠信号：**装后回查 `Get-AppxPackage` 精确匹配**（`Name`/`PackageFamilyName`/`Publisher` 全等且非 framework、非资源包）+ 版本 == 目标。`service.go:304-315`
4. 卸载：先取快照里的 `PackageFullName` → 脚本按身份精确重查 → **`PackageFullName` 不匹配即抛**（防 TOCTOU 换包）→ `Remove-AppxPackage -Package <fullName>` → 回查仍在册即失败；未装则幂等 `already-uninstalled`。`service.go:167-186,318-348`
5. 激活：先 Query 确认在册，再 `explorer.exe shell:AppsFolder\<AUMID>`；AppID 含 `!` `\` `\r` `\n` 即拒（注入面）。`apppackage.go:155-164`
6. 降级双闸：受理时 + 部署前**竞态复查询**（外部可能已抢先升级）。`service.go:144-149,291-297`
7. 单槽位互斥：同一时刻只允许一个包操作，冲突即报错；后台流程须取租约，租约取消即断下载与部署。`service.go:43-49,223-234,262-275`
8. **PS 5.1 数值坑**：`[uint32]$exception.HResult` 对负 HResult 直接溢出抛异常，导致错误响应从未送达——必须用 `Int32.ToString('X8')`；十六进制字面量 `-band` 不可靠。`TROUBLESHOOTING.md:474`、`apppackage_script.go:79-84`
9. 错误按 HResult 分类：`0x80073D02` 占用可重试 / `0x80073CF3` 依赖兼容 / `0x800B01xx` 签名 / `0x80070005` 拒绝访问。`apppackage_script.go:88-96`、`apppackage/errors.go:7-20`
10. **每次包操作 = 一次 PowerShell 冷启 ~1.4s、完整往返 ~1.8s**：能并进同一脚本分支的校验绝不拆多次调用。`TROUBLESHOOTING.md:475`
11. 全程当前用户，**不需要提权**（无 `-AllUsers`、无 `RunAs`）。`apppackage.go:83-164`
12. `Dependencies`（`-DependencyPath`）通道存在但 hanxi 从未填——NanaZip bundle 免外置依赖直装；百工可留字段位不实现。`api.go:31-39`

## 5. 进程与 UI 面（照 hanxi 的「不做」，但比它多一层诚实）

- 无 JobObject、无探活、无唤窗：hanxi 明确裁决「MSIX 安装管理型**无主窗**」，刻意不接托盘/轮盘候选。`TROUBLESHOOTING.md:1413`、`SKILL.md:121`
- 外部实例（用户自己从开始菜单开）**不可见、不分档**，hanxi 只看包注册快照。`models.go:12-30`、`service.go:351-370`
- 反面教训：MSIX 经激活通道拉起的进程天生在 JobObject 与句柄体系外，照搬「托管身份=进程句柄」会误判外部实例且无从终结。`TROUBLESHOOTING.md:1403-1404`
- **hanxi 没接更新雷达**（`UpdateChecker` 零命中，自记为欠账）。百工接 = 新增，不是移植。`PLAN_REMAINING_WORK.md:60,178`
- 百工新增：状态列要诚实区分 **未安装 / 已缓存 / 已注册 / 运行中不可知**，并在「已缓存未注册」时明确告诉用户「包已下载但没装进系统」——这正是 hanxi 台账点名的反例。

## 6. 文件所有权

| 子任务 | 只许改 | 禁止碰 |
|---|---|---|
| `MsixBundleVerify`（在跑） | 新建 `crates/bg-artifact/src/msix.rs` | `lib.rs` 及一切既有文件 |
| `AppPackageChannel` | 新建 `crates/bg-win32/src/apppackage.rs`、`crates/bg-win32/tests/apppackage.rs`；`bg-win32/src/lib.rs` 只加一行 `pub mod apppackage;` | `shell.rs`、`shortcut.rs`、`tray.rs`、其它 crate |
| `MsixInstallFlow` | `crates/bg-artifact/src/tree.rs`、`unpack.rs`、`lib.rs`（`msix` 声明 + 导出） | `msix.rs` 内部逻辑、`spec.rs`、`bg-app/**` |
| `NanaZipModule` | 新建 `crates/bg-modules/src/nanazip/{mod.rs,spec.rs}`、`crates/bg-modules/src/lib.rs` 注册行、`crates/bg-modules/tests/nanazip_spec.rs` | `bg-artifact/**`、`bg-win32/**`、`ui/**` |

## 7. 验收判据（主会话执行）

1. 闸全绿（`cargo check` 全 workspace + clippy `-D` + 全部测试 + `slint-viewer --check`）。
2. 双层核验：自造假 bundle（含 ZipSlip 条目、超限条目、身份不符、缺 `NanaZip.Modern`、架构不符）全部被拒且原因可读。
3. 通道参数构造：安装/降级/卸载/激活四条命令串与 hanxi 脚本语义逐字对齐，错误分类表有单测。
4. Spec 填值全部有出处；`tree_prefix`/`anchor`/`process.*` 留空且有注释说明「包渠道形态，无便携落位」。
5. UI：nanazip 页显示 未安装/已缓存/已注册 三态分离，卸载与删缓存是两个按钮两种文案。
6. **真机安装不在本轮验收内**，需机主另行点头。

## 8. 接线清单（2026-12-04 实测；**只记账，未批准开工**）

> 触发：机主问「NanaZip 这个模块完善需要多久？」，随后要求「这个记账，EarTrumpet、TranslucentTB 这俩也做，暂时记账」。
> 本节把"还差什么"钉成可派工的六项，并给出前置三问。**模块侧与引擎侧都已写完**，缺的是接线与证据。

### 8.1 现状（当场 grep，可复跑）

| 事实 | 判据 |
|---|---|
| **装配根对包渠道零消费** | `grep -rn "InstalledProof\|PackageRegistration\|install_channel\|hosts_process\|remove_cache\|apppackage::" crates/bg-app/src` → 零命中。今天整条装配根只会走"解包到目录"那条路 |
| **真部署链一次都没跑过** | `crates/bg-win32/tests/apppackage.rs` 12 条用例全是参数构造与拒错分类，**连一条 `#[ignore]` 门控的真装用例都没立**；§7 判据 6 当时就写明"真机安装不在本轮验收内" |
| 方言超预算黄线 | `crates/bg-modules/src/nanazip/mod.rs` = **305 行** > 300，`cargo xtask gate` 明写「接线前必须收口」 |
| 模块侧已完备 | spec 310 行（身份三元组/三态/候选闸/雷达/激活形状/卸载话术全有出处）+ 引擎侧 `packagecache`（lease→commit→plan_install→deploy→unregister）与 `apppackage`（query/install_with/uninstall/activate）均有测试 |

### 8.2 六项拆包

| # | 项 | 内容 | 人日 |
|---|---|---|---|
| 1 | 装配根六个接线点 | 即本文件 §spec.rs 头注列的 1–4 条 + 总览语义：Install/Uninstall 分叉包渠道链、`open_dir` 指缓存根、`set_active` 与 `create_shortcut` 缺席、Start/Stop 一律拒 + `Activate` 走 `apppackage::activate`、**雷达的已装版本改从包注册查询**（树里恒为空 ⇒ 雷达永哑）、总览不再假设落位目录与 active | 1.5–2 |
| 2 | 类型化命令 | `HostedCommand` 加「删缓存」动词 + `typed_hosted_call` 折叠表 + 能力位下发（不塞 stringly `arg`，与 U2 同批收） | 0.3 |
| 3 | 注册与收口 | 方言 305→≤300；`bg-modules/src/lib.rs` 注册行；`dispatch_offline` 骨架模块数断言 4→5 | 0.2 |
| 4 | 离线闸 | 注入假 `Deployer` 验编排：装失败只报"已缓存"、**缓存≠已装**、卸载不动缓存、降级/架构/发布者拒错、AUMID 注入面校验 | 0.7–1 |
| 5 | 真机 A-PACKAGE | 真装真卸 + 装后回查版本全等 + 删缓存 + 权限失败；含新立 `#[ignore]` 门控真装用例（红线 #32：写清为什么有副作用、怎么单跑、长期正解） | 0.5–1，**须机主在场** |
| 6 | 上游取证复核 | 资产名 `NanaZip_<tag>.msixbundle`、GitHub 资产 digest 的 sha256、双层 bundle 离线核验、身份三元组现值 —— spec 写满也要实测（档案 #28：拿描述当实现事实，三条全被推翻） | 0.5 |

**合计 3.5–5 人日**（主会话连续做 ≈ 1.5–2 个工作日，第 5 项另算等机主的等待）。

### 8.3 前置三问（不答就不能开工）

1. **机主机器上现在 NanaZip 是哪个渠道？** 判据要求"商店版 / 直装版 / 便携版共存分清，绝不卸商店版"（ACCEPTANCE A-PACKAGE 3）。若机器上只有商店版，需机主明确能否装一份直装版做测试或换环境。
2. **许可与再分发红线**：NanaZip 非单一 MIT（MIT + 7-Zip/LGPL + unRAR + CC BY-ND 图标）→ 只能原样缓存上游 bundle，不得修改、不得重打包、**发布物里绝不能带它的包**（§2 末行 + hanxi `THIRD_PARTY_NOTICES.md:32-40`）。
3. **"已装"的真相 = 包注册查询，不是目录存在**：hanxi 卸载后缓存仍保留（`nanazip/service.go:166,348`），"缓存目录在 = 已装"必然说谎 —— 反例已在册（MODULES.md:60,134「缓存态冒充安装态」）。

### 8.4 打通后的红利（这也是先做它的理由）

MSIX 这条路通一次，同形态后续每家降到 **0.5–1 人日**：EarTrumpet、TranslucentTB 包线都吃这条通路（见 DECISIONS.md §14 D36）。

## 9. 渠道归属实测（2026-12-04，只读；**记账，两处待确认**）

> 机主说「NanaZip 我用 hanxi 安装的 7 版本，至于 6 可能是残留」。查完的结论：**6 是残留这半对了，7 是 hanxi 装的这半，机器上的痕迹不支持。**

### 9.1 实测数据

| 项 | 实测值 |
|---|---|
| 系统在册 | `40174MouriNaruto.NanaZip` **7.0.1882.0** x64，`Status=Ok`，`IsBundle=False`，`InstallLocation=C:\Program Files\WindowsApps\40174MouriNaruto.NanaZip_7.0.1882.0_x64__gnj4mf6z9tkrc` |
| 身份对账 | 在册 `PackageFamilyName = 40174MouriNaruto.NanaZip_gnj4mf6z9tkrc` —— 与本模块 `spec.rs` 的 `PACKAGE_FAMILY` 常量**一字不差**，接管身份无需重新取证 ✅ |
| 旧根缓存 | `%APPDATA%\HubKit\versions\nanazip\packages\6.5.1800.0`（`meta.json`：`cachedAt=2026-08-29T09:37:34+08:00`、`size=11,904,122`、`sha256=0c2648eb…593012`、`architectures=[x64,arm64]`、`verificationMode=github-sha256+size+zip-crc+bundle-identity+app-manifest+architecture`） |
| hanxi 便携根缓存 | `hanxi/bin/hanxidata/versions/nanazip/packages/6.5.1800.0`（同版本一份） |
| `%APPDATA%\hanxi` 根 | 无 nanazip 缓存 |
| **7 的包文件** | 三个根 `find -iname "NanaZip_7*"` **零命中** |

### 9.2 推论与不确定性（写清边界，不装 certainty）

- hanxi 的包渠道安装流程是「先下载进自家缓存 → Add-AppxPackage」，且**缓存不随卸载删除**（hanxi `nanazip/service.go:348` 原话「已从当前用户卸载；安装包缓存仍保留」）。按此规矩，**hanxi 装过 7 就该在缓存里留下 7 的包**；实测三处都只有 6.5。
- 所以更可能是：**7 由微软商店自动更新装上**（商店版会自行跳版本，不经过 hanxi 缓存）；6.5 才是 2026-08-29 那次 HubKit/hanxi 的残留。
- **不作数的证据**：hanxi 日志只保留 8 天（`bin/hanxidata/logs` 共 8 个文件），8 月那次不在窗口内 —— 日志零命中**不能**用来否定机主的说法。
- 也可能是机主手动装过 7。**待确认（成本最低的一条）**：微软商店 → 库 → 看 NanaZip 是否显示「已安装/可更新」。显示即商店渠道。

### 9.3 渠道判据缺口（实测：现在分不出来）

想从系统侧直接分辨「商店装的」vs「下包装的」，实测**做不到**：

| 尝试 | 结果 |
|---|---|
| `InstallLocation` | 两种都在 `C:\Program Files\WindowsApps\<包>_<版本>_<架构>__<发布者哈希>`，同形 |
| `PackageFamilyName` | 同一作者签名 → **完全相同**（本例与 spec 常量全等，反而说明它不能用来分渠道） |
| 包目录结构 | `AppxMetadata/`、`AppxBlockMap.xml`、`AppxManifest.xml`、`AppxSignature.p7x` 全都在，无区分特征 |
| `Get-AppxPackage` 字段 | `Status/IsBundle/Architecture/InstallLocation` 里**没有渠道字段** |

hanxi 自己的办法很老实话：**把当时实装观察到的商店 PFN 记成常量**（`eartrumpet/models.go:17` 注释「商店 PFN 来自当时实装的 Get-AppxPackage」），不是结构判据。百工要么继承这条常量法并写明它是**观察值不是推导值**，要么另找真判据 —— **不许猜**。

### 9.4 为什么这事必须办（不是抠细节）

若 7 归商店管，那么「已装版本」会被**商店的自动升级**牵着走：商店半夜升到 7.1，百工早上按「上游最新 vs 系统在册」一比，红点自己灭了 —— 这不是百工判断对了，是**把别人的动作冒领成自己的结论**（与档案 #32「不许把 Ok 一律当成功」同一族谎报形状）。这正是 MODULES.md:52 与 A-PACKAGE 3「商店版只检测、不接管」这条红线要防的活案例。

### 9.5 接线拆两步（补进 §8.2 的工期口径）

| 步 | 内容 | 侵入性 | 人日 |
|---|---|---|---|
| 9.5a **只读半步** | 查包注册取真实在册版本、三态显示（未装/已缓存/已注册）、雷达按包注册判亮灭、AUMID 激活 | **零**（不装不卸不改系统状态，只读 + 打开软件） | **0.5** |
| 9.5b 装卸半步 | §8.2 的 1/2/4/5 项（安装链、删缓存动词、假部署器闸、真机装卸） | 会改系统包状态；**红线：绝不动在册的 7.0.1882.0**（机主日用），真装需另找目标或机主明确点头 | 3–4.5 |

**建议**：先做 9.5a。它既是接线的一半证据，也直接把 §9.2/§9.3 那两个待确认项变成界面上看得见的东西。

## 10. 渠道判据的两次失败尝试（2026-12-04 实测否证；**立一条禁令**）

§9.3 说"分不出来"之后，又试了两条看起来能用的旁证，**两条都被实测否证**。写下来是为了让后人不再浪费同一轮取证。

| 尝试 | 结果 | 为什么不算 |
|---|---|---|
| `winget list --name NanaZip` → 显示 `ID=M2Team.NanaZip 版本 7.0.1882.0 **源=winget**`；TTB 同样显示 `源=winget` | **假信号** | `%LOCALAPPDATA%\Microsoft\WinGet` 目录里 `find -iname "*nanazip*" -o -iname "*translucent*"` **零命中**，且连 `Sources` 目录都不存在 —— winget 从没为这两个包下载过任何东西。那一列只是把在册包**匹配到 winget 目录清单**的结果，不是安装来源凭证 |
| 读 `HKCU\...\Appx\AppxAllUserStore\Applications`（商店安装常留痕迹处） | **无痕迹可用** | 该键在 HKCU 下**不存在**；HKLM 侧未取（需管理员，本轮不越权） |

**立为纪律（D40）：不许拿 `winget list` 的 Source 列当安装渠道判据。** 它与档案 #28 同族 —— 把"工具的描述文本"当"实现事实"用，这次是拿 winget 的匹配结果当装机凭证。

**仍未定**：7.0.1882.0 到底谁装的。现有三条负面证据（hanxi 缓存只有 6.5、winget 零痕迹、系统侧无渠道字段）只能排除，不能指认。**唯一能定案的仍是机主本人**：微软商店 → 库 → 看 NanaZip 是否显示「已安装/可更新」，或回忆是否手动双击过 bundle 安装。

**对 D38 的影响：无。** 推荐 MSIX 形态的依据是"现在在册的就是 MSIX 包"（`Get-AppxPackage` 直接证实），与**谁装的它**无关。

## 10.5 渠道判据第三试：**成了**（2026-12-06 真机取证；**§9.3 与 §10 的"做不到"就此作废**）

§9.3 列的四条旁证确实都不作数，但当时**没试 `SignatureKind`**。2026-12-06 真部署用例把它撞出来了：

| 包 | 装机方式 | `SignatureKind` |
|---|---|---|
| NanaZip 7.0.1882.0 | 商店 | **`Store`** |
| TranslucentTB 2026.4.0.0 | 商店 | **`Store`** |
| EarTrumpet 2.3.0.20 | 直装（`Add-AppxPackage` 吃 appinstaller 清单） | **`Developer`** |

原文：`cargo test -p bg-win32 --test apppackage_real -- --ignored --nocapture` → `test result: ok. 1 passed; finished in 28.96s`（连跑三次全绿，可重复；机主零残留：`Get-AppxPackage -Name '*EarTrumpet*'` 0 条、`%LOCALAPPDATA%\Packages\*EarTrumpet*` 0 个、临时目录已删）。

**结论与用法**：
- `Store` ⇒ **百工绝不代卸**（商店版归商店管）；`Developer` ⇒ 才是百工自己装的形状，可管；其它值（`Pseudo`/读不到）⇒ **拒并说"渠道未知"**，不许当 Developer 放行。
- 这条判据让 §9.5b 装卸半步第一次有了一条**可实机验证的安全闸**，不再是纸上判据。
- **仍未定**：7.0.1882.0 当年到底谁装的（`Store` 只说明"现在在册的这个是商店签名链路的包"，不证明安装动作由商店触发）。渠道问题到此可以停止取证，成本转给产品：按 `SignatureKind` 分叉即可。

**顺带纠正两条事实**（同一轮真机撞出来的）：
1. **EarTrumpet 的真渠道不是 GitHub 资产**：它的 GitHub releases 只有 2015-2016 共 7 条且**零资产**；真包走 `https://install.eartrumpet.app/master/EarTrumpet.Package.appinstaller`（清单 MainBundle → `..._2.3.0.20_x86.appxbundle`；**x64 变体实测 HTTP 404**）。与 D36 的 appinstaller 清单通道一致 ⇒ 包渠道链必须能吃"清单 → bundle"这一形制，不许只按 `.msixbundle` 资产名写死。
2. **直装身份 ≠ 商店身份**：EarTrumpet 直装用 `CN=File-New-Project`（Family `40459File-New-Project.EarTrumpet_725pr5jq8wr8a`），商店版用 `CN=6099D0EF-…`，**同机可共存** ⇒ 接管/去重逻辑**不能只按 Name 认包**，必须用 PackageFamilyName。
3. 机主 `AppModelUnlock` 无值（**开发者模式没开**），直装照样成功 ⇒ 产品侧不必也不应放宽机主策略。

## 11. 只读半步已实施（2026-12-04，D39 → 已落地）

**做了什么**（全部有闸，`cargo xtask check` exit=0）：

| 落点 | 内容 |
|---|---|
| `bg-app/src/pkgchan.rs`（新） | 包注册查询 / 激活 / 三档拒绝的装配根面。查询面做成**可注入** `PackageProbe` —— 因为这条链最要紧的判据是「**查询失败 ≠ 未安装**」，真查询起 PowerShell 造不出故障，只有假探针能钉住（红线 #32） |
| `dispatch_hosted` 分叉 | 判据 = `install_channel.proof() == PackageRegistration`（不写 id 名单）。总览走包渠道本地轴；`Install/Uninstall/Start/Stop` 一律拒并点名"哪一半没接"；`Activate` 先 query 确认在册再执行 |
| `hosted_overview` 本地轴 | 抽成 `LocalAxis` 结构体：解包形态读账本 + active 指针 + 探活；包渠道读包注册 + 在册版本 + `unmanaged`。下游代码不分叉 |
| `instance_probe` | 包渠道直接给 `unmanaged`。**不许落到 `absent`** —— 那档在状态词表里是"还没安装",而常驻轮询与总览共用这一条判据,漏一处就是徽标每 5 秒自己说没装 |
| `radar::check_one` | 包渠道的"已装版本"取包注册查询（拿目录树判 = 永远哑），并加形态闸：资产名不精确或缺合规 sha256 的版本不许点亮 |
| UI 四键 | `manages_process`/`package_channel`/`package_phrase`/`install_wired` 下发；启停整块**不实例化**（不是灰掉）；包渠道多一颗「激活」（未在册即禁用）；版本行安装钮原位改成「装卸未接线」；页头三态话术行（话术单源在方言） |
| nanazip 注册 | `lib.rs` 注册 + 方言 305 → 214 行（三态判定链拆进 `status.rs`，**拆文件不拆判据**），`gate(dialect)` 黄线消除；`packages.remove_cache` 标 `Unwired`（未接线就不下发）并登记进 `MUTATING_ACTIONS` |

**新增闸 21 条**：`bg-modules/tests/nanazip_spec.rs` 12 条（三态链/升降序数值比较/摘要硬闸/精确名闸逐轴/雷达四档/AUMID 注入面/声明面事实/两通道话术不同字）+ `bg-app/tests/pkgchan_readonly.rs` 8 条（在册取查询而非缓存目录、查询失败不许说没装、未注册才是未安装、激活先确认、未接线拒语、缺席判据与形态对应、探活与命令走真实路径、能力面档位）+ `pkgchan` 单测 1 条。三处旧计数闸按新事实更新（4→5），`terminate_action` 那条"nanazip 不在册"改为"在册但按判据不该有强杀钮"（三条理由写进断言）。

**真机验收（只读，零侵入）**：`target/nanazip-ui.png` —— 页头 chip「不托管进程」+ 版本胶囊「7.0.1882.0」（**来自包注册查询**：百工缓存目录里只有 6.5.1800.0，正是 §9 那条"缓存≠已装"的活例）、三态话术行、只有「刷新/激活」两颗钮、版本行写「装卸未接线」、7.0.1882.0 行标「当前 + 已安装」。雷达一轮 `checked=5 hits=0 errors=0`。

**未归因现象（如实登记，不装懂）**：18:31 那次截图里出现过一颗孤立的「唤窗」与一条「唤窗中...」回执；18:44 的干净复现里两者都没有。当时机主正在同一台机器上操作百工（文件日志 18:30:43 有一次退出编排、16:41–16:45 有装 frpc/flclash 与强杀外部 FlClash 的记录），且那个实例的窗口事后处于**最小化**态。最可疑的形状是 `hosted-console.slint:268` 把 `has_main_window` 的**组件出厂值定为 true**：绑定生效前的一帧可能按出厂值渲染出唤窗钮。**尚未证实**，下一步用 specimen 离线复现（`specimens/hosted.slint` 喂假数据）而不是继续猜。

**仍欠（装卸半步，3–4.5 人日）**：§8.2 的 1/2/4/5 项 —— 安装链（lease→fetch→commit→plan_install→deploy + 装后回查版本全等）、卸载与删缓存两钮两文案、假 Deployer 编排闸、真机 A-PACKAGE（须机主在场，且**绝不动在册的 7.0.1882.0**）。
