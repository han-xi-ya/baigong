# crossdesk 取证草案（D56 批 G-4 / D57c；2026-12-07 00:35 主会话据 CrossdeskEvidence 汇报整理）

> **性质**：这是**取证记录 + spec 取值草案**，不是已批准实现。机主批准的是"做 crossdesk"（D56），
> 身份确认见 D57c，本文回答"它到底是什么形状、百工能不能接、接之前缺什么"。
> **旧仓无参照**：hanxi 全仓零命中 crossdesk ⇒ 本文所有事实都来自上游一手（GitHub API / raw 源码 / 文档），
> 与 rustdesk 的对照逐条标注"可抄 / 真差异"。
> **引用本文前先重跑**（踩坑档案 #41）：上游 tag/资产/许可证都可能变；每条都附了复跑命令。

## 0. 身份

| 项 | 值 | 出处 |
|---|---|---|
| 上游 | `kunkundi/crossdesk`（C++，⭐≈12005，default_branch=**dev**，2026-12 仍活跃） | `GET /repos/kunkundi/crossdesk` |
| 机主确认 | 「是那个远程桌面。对的」（D57c） | DECISIONS D57c |
| 伴生仓 | `crossdesk-server`(⭐259, LGPL-3.0)、`crossdesk-web-client`(⭐116, LGPL-3.0)、引擎 `minirtc`(⭐179, LGPL-3.0) | `GET /repos/kunkundi/{各仓}` |

## 1. 许可证（D57c 的阻塞项：已解除）

- **现行 = `GPL-3.0-only`**，无附加条款。一手：`LICENSE` 前两行 `CrossDesk / SPDX-License-Identifier: GPL-3.0-only`（blob `06e546f3`，35198B）；`README_EN.md:407`、`README_ZH.md:406` 同文。
- **GitHub API 报 `NOASSERTION` 是探测假象**（文件头两行标题打断识别），不是"没放许可证"：`GET /repos/kunkundi/crossdesk/license` → `spdx=NOASSERTION, path=LICENSE, size=35198`。
- **按版分界**：≤`v1.3.6` 是 LGPL-3.0（blob `02bbb60b`），`v1.4.0-20260727` 起换 GPL 全文（blob `f288702d`），2026-10-26 `dad83846` 只补 SPDX 头。`main` 分支是旧 LGPL 的化石分支，**tag 全部切自 dev，以 tag 上的 LICENSE 为准**。
- 官方 Windows 包由 **SignPath Foundation** 签名（`README_EN.md:404-416`）。
- **两个问题分别回答**：
  - **作为托管标的（只代管上游官方安装包、不打进百工发布物）：可以。** GPL-3.0-only 不限制下载/代管/自用；分发义务只在向第三方提供副本时触发。与 rustdesk（AGPL-3.0，同样只托管）口径一致。
  - **再分发：法律上允许但须随附许可文本 + 源码获取途径（第 6 条），且历史版本存在 LGPL/GPL 分界。** 百工现状（D31 红线：只代管、不打包）**不触发**该义务。

## 2. Windows 交付形制

| 项 | 实测 | 出处 |
|---|---|---|
| release 条数 | **57**（单页取全），draft 0、prerelease 0 | `GET /releases?per_page=100` |
| **滚动条目陷阱** | 其中**一条 `latest`** 是持续更新的滚动 release，**挂 528 个资产**（历年全部二进制）⇒ 版本枚举**必须排除**，否则列出一堆非版本条目 | 同上 |
| tag 形制 | `vX.Y.Z-YYYYMMDD` 为主，变体有 `-N-`（重发）、`-YYYYMMDD-<7位hash>`、`beta`、`android-` 前缀 1 条 | 同上 |
| 安装包 | `crossdesk-win-x64-<tag版本串>.exe`（NSIS） | 资产名逐条 |
| 便携 | `crossdesk-win-x64-portable-<tag版本串>.zip`（v1.2.3 起 zip+exe 成对 = 32 条；更早 23 条仅 exe） | 同上 |
| **无** .msi / .7z / 自解包 | 全量 grep 命中 0 | 同上 |
| **文档与货架不符** | README/BUILD 宣称 x64+x86 双架构，实测 57 条里 **x86 Windows 资产 = 0**（`win-x86_64` 只是远古 0.0.1 命名噪声）⇒ spec 按 x64 匹配 | `README_EN.md:90`、`docs/BUILD_EN.md:42-52` vs 资产全表 |
| 摘要 | **212/212 = 100%** 带 GitHub `digest: sha256:`；无任何 `.sha256/.sig/.asc` sidecar | `assets[].digest` 聚合 |

## 3. 进程 / 服务模型（本家最深的地方，别按普通 GUI 应用建批）

- **GUI 客户端驻托盘**：关主窗 = 隐藏不退程序；托盘右键"退出程序"（`USER_GUIDE_EN.md:166,180`；`win_tray.cpp:68-113`）。
- **有系统服务** `CrossDeskService`：安装版默认注册为**按需启动**（锁屏/安全桌面转发）；无人值守转开机启动；CLI 全套 `--service-install/start/stop/status/ping/uninstall`、`--unattended-enable/disable/status`（`USER_GUIDE_EN.md:440,494-515`；`nsis_script.nsi:18,166,343-374`）。配套 `crossdesk_service.exe`、`crossdesk_session_helper.exe`。
- **第三个常驻形态**：崩溃恢复 daemon = `CrossDesk.exe --windows-daemon` 子进程，1s 重启延迟、事件句柄继承（`runtime_daemon.cpp:16,180-216`）。
- **单实例**：`Global\CrossDesk.<SID>.<role>`（role∈launcher/client/service-cli，按用户隔离，崩溃自动释放、无 PID 文件）；二次启动**把激活转发给已运行实例后自退** ⇒ **与 rustdesk"派生第二实例开新窗"语义相反**，百工侧"再 launch 一次 exe"即等价唤窗（`single_instance.cpp:44-63`、`instance_activation.h:22-52`）。
- **退出是优雅的**（托盘回调走 SDL_EVENT_QUIT；daemon 先 SetEvent 等待、超时才 TerminateProcess）。
- **深系统写入（关键风险）**：装**虚拟显示器驱动** `usbmmidd_v2`（HKLM 记 `UsbmmiddDriverInstalled`）；x64 安装版把 **LogonUI 凭据提供程序 `crossdesk_unlock.dll` 写进 `$SYSDIR`** 并注册 HKLM CLSID + Credential Providers（`nsis_script.nsi:15-16,154-157,241-243,415-420`；`FAQ.md:84,135`）。⇒ 卸载可能要求重启，百工**绝不代跑**这类动作。

## 4. 数据与凭据落点（**D48③"明文便携"在这里不适用**）

| 落点 | 内容 | 出处 |
|---|---|---|
| `%LOCALAPPDATA%\CrossDesk\cache\config.ini`（安装版）；便携版 = exe 旁 `data/` | 设置、连接记录 | `USER_GUIDE_EN.md:316` |
| **Windows 凭据管理器**（`CredWriteW`，GENERIC，PERSIST_LOCAL_MACHINE） | 记住的连接密码/解锁密码，**明文不落文件** | `credential_store.cpp:19,33-38` |
| `identity.json` + `password-key`（32B 随机密钥文件，owner-only ACL；密码 AES 加密） | LAN 直连身份 | `lan_identity.cpp:78-94` |
| `%ProgramData%\CrossDeskUnattended\*`（PRIVATE 目录，仅管理员+SYSTEM）+ `HKLM\SOFTWARE\CrossDesk\Unattended` | 无人值守；**`status.json` 把 device_id 与 password 明文写入** | `shared_identity.cpp:18-19`、`unattended_config.cpp:22-31,163-186` |
| 日志可导出 ZIP，官方自述 **"contains unredacted logs"** | **密钥进日志风险**（代码层未见脱敏证据） | `USER_GUIDE_EN.md:348-350` |

**百工侧判定**：凭据分散在 CredMan / ACL 私有目录 / 密文文件三处 ⇒ **"只存路径、不抄内容"够用**；
**不许把它的凭据"搬平"成百工式明文便携**（D48③ 说的是百工自己的账本，不是替上游改存储模型）；
`status.json` 属 SYSTEM 域文件，百工不读不抄。日志含凭据这一条 ⇒ 百工侧**不许把上游日志接进百工日志面**（待判）。

## 5. 端口与出网

- 直连被控端 **TCP 52888**（占用则 OS 分配并保存），媒体走 ICE 协商的**动态 UDP**；官方明言"仅放行协商 TCP 端口不足"（`USER_GUIDE_EN.md:82-88`）。
- ID 模式：信令 `wss api.crossdesk.cn:9099`；P2P 失败按配置回退 **TURN 中继**；自托管 = 信令 + Coturn + 媒体 UDP 段（`config_center.h:210,212`、`SELF_HOSTING_EN.md:25-32`）。
- **启动即向官方版本服务发检查请求**（即便自托管也打官方接口；请求不带设备 ID）（`PRIVACY.md`）。
- **离线自证可行**：直连模式明确不依赖云端信令 ⇒ 建议离线判据取"52888 监听存活"，并把版本检查出网**白名单化**，不误判成在线依赖（判据本身是**推断**）。

## 6. 卸载与残留

- 官方卸载 = NSIS 自带 `$INSTDIR\uninstall.exe`；HKLM `...\Uninstall\CrossDesk` 有 `DisplayName/UninstallString/DisplayVersion/InstallLocation` ⇒ **百工探测安装态的正规锚点**（`nsis_script.nsi:180-191`）。
- 卸载流程会：查杀自身进程 → 删任务计划项 → **删凭据提供程序注册与 `$SYSDIR\crossdesk_unlock.dll`（可能要求重启）** → `--service-uninstall`/sc delete →（勾选才）`--purge-local-data` → 删目录 → 删注册表两键（`nsis_script.nsi:202-288`）。
- **默认保留全部本地数据**（勾选框默认不勾；**静默卸载恒保留**）；官方明说 **CredMan 条目可能残留**；驱动只删自己装的那个（以 HKLM 标记为凭）。
- 残留档（对齐百工"残留档"口径）：HKCU `Software\CrossDesk`、`%ProgramData%\CrossDeskUnattended`、`%LOCALAPPDATA%\CrossDesk`、便携 `data/`、CredMan 条目、驱动挂起删除（需重启）。

## 7. 与 rustdesk 的逐条对照（可抄 / 真差异）

| 维度 | rustdesk | crossdesk | 判定 |
|---|---|---|---|
| 许可证 | AGPL-3.0 | GPL-3.0-only（≤v1.3.6 为 LGPL） | 托管结论同族**可抄**；按版分界要**记账**（真差异） |
| 交付形制 | 自解包单 exe + MSI 附属，tag 无 v 前缀 | NSIS exe + 普通 zip 双通道、无 MSI、tag 带日期、**多一条 528 资产的滚动 latest** | **不能照抄**：rustdesk 的"外层秒退→父链闭包监督"这里不存在（zip 解包直接跑），但新增"排除 latest"的坑 |
| 进程模型 | 无单实例锁，唤窗 = 派生第二实例 | 有 per-user 单实例锁，二次启动 = 转发激活后自退 | **唤窗语义相反，不能照抄** |
| 服务 | 安装版 SYSTEM 服务不受管辖 | 按需服务 + daemon 子进程 | "服务侧豁免管辖"**可抄** |
| 凭据 | `%APPDATA%\RustDesk` 配置文件含密码 | CredMan + ACL 文件 + ProgramData | "只存路径不抄内容"**可抄**，路径全不同 |
| 卸载 | MSI 安装、引导系统卸载 | NSIS uninstall.exe + HKLM 锚点 + 可选 purge 勾选 | "不代执行卸载、引导系统入口"**可抄**；探测安装态用注册表更干净 |
| 端口 | TCP 21116/21117 | TCP 52888 协商 + 动态 UDP（+9099 信令） | 判据**形态**可抄，数值全换 |

## 8. spec 取值草案（**仅草案，未实现**）

```
source   = Github{ owner: "kunkundi", name: "crossdesk" }
版本通道  = 排除 tag `latest` 与 `android-*`；匹配 ^v\d+\.\d+\.\d+(-\d+)?-\d{8}(-[0-9a-f]{7,8})?$
资产      = 安装 crossdesk-win-x64-<tag>.exe（NSIS）/ 便携 crossdesk-win-x64-portable-<tag>.zip
完整性    = GitHub asset.digest（sha256，实测 100% 覆盖）；无 digest 不入列
anchor    = CrossDesk.exe（与 process.exe 同名）；tree_prefix = crossdesk_
进程      = CrossDesk.exe；crossdesk_service.exe / crossdesk_session_helper.exe 仅作 external 识别，
            服务不受管辖、不随宿主杀
唤窗      = 再 launch 一次 exe（上游单实例转发激活），**不许**声明 SecondInstance 之外的信使协议
数据目录  = 不改道、只存路径：%LOCALAPPDATA%\CrossDesk、%ProgramData%\CrossDeskUnattended、便携 data/
安装态探测 = HKLM\...\Uninstall\CrossDesk 的 InstallLocation/DisplayVersion
卸载      = 引导系统卸载入口，**百工不代跑**（会删 $SYSDIR 文件、可能要求重启）
离线判据  = TCP 52888 监听存活（推断）；官方版本检查出网白名单化，不判失败
```

## 9. 建批前还缺什么（**当前真正的阻塞项已换成引擎**）

1. **引擎缺"tag 形状闸"**（`MODULES.md §6.7` 第 9 条）：今天列表层只过 draft ⇒ 无法排除滚动 `latest`（528 资产）与 `android-*`/beta 行。
   **已在建**：子任务 `ListShapeGates`（2026-12-07 00:35 开工），交付后 crossdesk 才可能建批。
2. **引擎缺"无官方摘要即出局"档**（§6.7 第 8 条）：crossdesk 今天 100% 有摘要，所以**不卡它**，但 windterm/piik 卡。同批解决。
3. **待机主裁三件**（D57c 遗留）：① 伴生仓 server/web-client 要不要一并托管；② 档位取"安装+便携双通道"还是仅便携先行；③ ≤v1.3.6 的 LGPL/GPL 分界要不要入账本。

## 10. 未取到清单（诚实边界）

1. `--purge-local-data` 的逐项删除清单（只有文档级范围描述，未读实现源码定位）。
2. 便携 zip 的内部目录结构（未下载包文件，仅 `pkg.ps1:91-107` 打包脚本 + 文档推断）。
3. `crossdesk_service.exe` 的 SCM 注册参数细节（未读 `crossdesk_service.rc`）。
4. 官网 `crossdesk.cn` 的 `version.json` 发布通道内容（超出"GitHub 侧"边界）。
5. 维护者在 issue/讨论区对许可证的直接表态 —— **不存在**（无人问过，不是缺口）。
6. 上游日志是否实际混入过凭据（"unredacted logs" 是上游自述，代码级脱敏逻辑未逐一审计）。

## 11. 复跑命令（取证的原始命令，全部只读）

```bash
curl -sS https://api.github.com/repos/kunkundi/crossdesk
curl -sS "https://api.github.com/repos/kunkundi/crossdesk/releases?per_page=100"
curl -sS "https://api.github.com/repos/kunkundi/crossdesk/license"
curl -sS "https://api.github.com/repos/kunkundi/crossdesk/contents/LICENSE?ref=dev"   # 换 ref 逐 tag 验许可证分界
curl -sS "https://api.github.com/repos/kunkundi/crossdesk/commits?path=LICENSE&sha=dev"
curl -sS "https://api.github.com/repos/kunkundi/crossdesk/git/trees/dev?recursive=1"
# raw 一手（节选）
raw.githubusercontent.com/kunkundi/crossdesk/dev/LICENSE
raw.githubusercontent.com/kunkundi/crossdesk/dev/docs/USER_GUIDE_EN.md
raw.githubusercontent.com/kunkundi/crossdesk/dev/apps/desktop/scripts/windows/nsis_script.nsi
raw.githubusercontent.com/kunkundi/crossdesk/dev/apps/desktop/src/platform/windows/single_instance.cpp
raw.githubusercontent.com/kunkundi/crossdesk/dev/apps/desktop/src/common/credential_store.cpp
raw.githubusercontent.com/kunkundi/crossdesk/dev/apps/desktop/src/platform/windows/service/unattended_config.cpp
```
