# 任务书：版本表信息完整化 + flclash 集成（并行）

> 机主要求：版本列表把**版本号、状态、大小、发布时间、架构**以及其它可得信息都做出来；并集成 flclash。
> 定位：**深度参考 hanxi，且必须超过它**。本文件是唯一契约源，子任务一律以此为准，不要各自改名。
> 主会话只做接线、验证、汇报，不亲自实现。

## 0. 全局纪律（所有子任务）

- 不跑 `cargo build/test/clippy/fmt`（主会话统一验证）。
- 不碰机主浏览器；不改 hanxi 仓 `E:/System/桌面/工具/hanxi`（只读允许）。
- 不调用 PowerShell / `Add-AppxPackage` 等系统安装 API。
- 新规则必须在注释里写出处：hanxi `文件:行`，或"hanxi 未实现，百工新增：<理由>"。
- 严格只改被分配的文件；越界即事故。
- 不得为编译通过而删功能或留 `TODO`；拿不准的数据宁可 `null`/`—`，不许编。

## 1. hanxi 事实（已取证，照此实现，勿重新判断）

hanxi 共享版本表列序 = 版本 / 状态 / 大小 / 发布时间 / 上游发布 / [方言列] / 操作（`frontend/src/components/managed/ManagedVersionPanel.vue:256-264`）。

必须照抄的格式规则：

| 项 | hanxi 规则 | 出处 |
|---|---|---|
| 大小 | `0`/缺失→`—`；`>1024²` 才走 MB（**恰好 1MB 显示 `1024 KB`，点名锁定的怪癖，不修**）；KB 取整；GB/TB 一位小数 | `frontend/src/utils/format.ts:8-15` |
| 发布时间 | ISO 截前 10 位 `yyyy-MM-dd`，**不换算时区、不做相对时间** | `format.ts:32-35` |
| 版本号 | **直显原 tag，不剥 `v`**；预发布徽标来自 GitHub `prerelease` 字段，不解析后缀 | `ManagedVersionPanel.vue:268-270`、`internal/modules/openidea/version/remote.go:264-265` |
| 状态四档 | 绿已装 / 蓝脉冲下载中 / 红失败 / 灰可装 | `ManagedVersionDot.vue:28-33` |
| 下载进度 | 封顶 99%，done 恒 100 | `managedProgress.ts:24-29` |
| 上游资产 | ≤5 枚「平台 形态」chip，超出 `+N`，本托管那条主色描边，**纯展示不可点** | `ManagedVersionPanel.vue:56-64,288-304` |

**hanxi 未实现 = 百工超越点**（做这些时在注释里这样标注）：
1. CPU 架构列（hanxi 全仓无"资产名→架构"通用解析，只有 WSL 两处 `Contains("arm64")?ARM64:x64` 二档硬判，32 位包会被误标）
2. 摘要可信度列（hanxi 把"无官方 SHA-256"散在 30 个模块的错误串里，装机前看不到）
3. 逐版本的 Release 页链接（hanxi 只有整模块"打开仓库"）
4. 具体包形态档（hanxi 只到"归档/程序/安装器"五大类，看不到 zip/7z/msix）
5. 窄窗**按列优先级折叠**（hanxi 只有 `min-width:760px` + 横向滚动）
6. 本地/远程**分通道错误与各自重试**（只有 Snipaste 方言视图有）
7. 表格无障碍名（web 天然有，Slint 要主动写）

## 2. 跨任务契约（逐字一致，不得改名）

### 2.1 后端 `hosted_overview` 回包 JSON

```jsonc
{"module": "string",
 "releases": [{
   "version": "1.1.1", "tag": "v1.1.1",
   "installed": true, "is_current": false, "is_running": false, "is_pre": false,
   "has_asset": true,
   "size_bytes": 734003, "published": "2026-11-20T09:13:00Z",
   "archs": ["x64"], "form": "zip",
   "digest_kind": "official",              // official | weak | none
   "release_url": "https://github.com/o/r/releases/tag/v1.1.1",
   "note": null                             // 不可装原因，如"无匹配资产"/"仅 ARM 包"
 }],
 "installed": ["1.1.1"],
 "installed_error": null,                   // 本地账本通道错误
 "remote_error": null,                      // 远端通道错误（两者互不拖累）
 "status": "running",                       // absent|stopped|running|external|starting|failed|quitting|unconfirmed
 "pid": 8312, "uptime_secs": 192,
 "update": {"from": "1.1.1", "to": "1.2.0", "pre": false},
 "config_dir": "%APPDATA%\\airsnip",        // 被托管工具自己的配置目录
 "repo_url": "https://github.com/bd-dxg/airsnip",
 "has_main_window": false, "has_stdout_log": false,
 "actions": [{"id": "shot", "label": "截图"}]}
```

### 2.2 Slint 结构（定义在 `ui/ui_lib/slint/state.slint`）

```
export struct VersionRow {
  version: string, tag: string,
  installed: bool, is_current: bool, is_running: bool, is_pre: bool,
  size_text: string, date_text: string, arch_text: string, form_text: string,
  digest_text: string, note: string, release_url: string,
  state: int,          // 0 可安装 1 已安装 2 下载中 3 失败
  state_text: string,
  progress: int,       // -1 无进度，0..100
}

export struct ActionItem { id: string, label: string }
```

`global HostedState` 在现有字段之外**追加**（现有字段名一律不动）：

```
status_tone: int,        // 0 中性 1 绿 2 蓝 3 红 4 琥珀
pid_text: string, uptime_text: string,
installed_error: string, remote_error: string,
config_dir: string, repo_url: string,
has_main_window: bool, has_stdout_log: bool,
actions: [ActionItem]
```

### 2.3 可复用件（已入库，直接用，禁止重写逻辑）

`crates/bg-artifact/src/releaseinfo.rs`：
`NONE_TEXT`、`Arch{X64,Arm64,X86,Arm,Unknown}`+`label()`、`architectures(&[Asset])->Vec<Arch>`、
`human_size(Option<u64>)->String`、`human_date(Option<&str>)->String`、`human_date_time`、
`DigestGrade{Official,Weak,None}`+`digest_grade`+`release_digest_grade`+`digest_label`、
`form_of(&[Asset])->String`、`release_url(owner,name,version,TagForm)->Option<String>`。

`crates/bg-artifact/src/msix.rs`：另一子任务在写，**勿动**。

## 3. 任务切分与文件所有权

| 任务 | 只许改 | 交付 |
|---|---|---|
| **T-A 版本表 UI** | `ui/ui_lib/slint/state.slint`、`ui/ui_lib/slint/components/hosted-console.slint`；可新建 `components/version-table.slint`、`specimens/table.slint` | 多列表格 + 窄窗按优先级折叠列 + 圆点四态 + 行内进度封顶 99% + 无障碍名 + 辅助区按能力渲染（空/false 不渲染）+ 宽窄两张出图 |
| **T-B 装配根接线** | `crates/bg-app/src/bootstrap.rs`、`pump.rs`、`lib.rs`；可新建 `host_view.rs` | 按 §2.1 下发全部字段；`tree.list()` 失败改为 `installed_error` 不整页失败；探活失败给 `unconfirmed` 不回落 `absent`；格式化只调 releaseinfo；pump 填 VersionRow |
| **T-C Spec 能力声明** | `crates/bg-artifact/src/spec.rs` + `crates/bg-modules/src/{airsnip,frpc,openidea}/spec.rs` | 新增 `actions/has_main_window/has_stdout_log/config_dir/repo_url/shortcut_name/install_channel/package_identity`，全部有默认值不破坏现有构造；三份 spec 填值并逐条注出处 |
| **T-D flclash 取证** | 只读 hanxi | §4 全部事实 + Spec 字段映射表 |
| **T-E nanazip 取证**（已在跑） | 只读 hanxi | 已在另一任务书 |

**T-A / T-B / T-C 三者文件互不重叠，可并行。T-B 若发现 UI 字段未落地，不得去改 `.slint`，只汇报缺口。**

## 4. flclash 取证清单（T-D）

只读 `E:/System/桌面/工具/hanxi/internal/modules/flclash/`，每条带 `文件:行`：

1. **包与渠道**：GitHub owner/name；资产名形态；**版本从资产名捕获组取的规则**（`version/remote.go:46-49`）；有无官方摘要与信任档；预发布判定。
2. **落位**：解包还是直装；锚点 exe 名与层级；`tree_prefix`；包装目录保留策略。
3. **进程与生命周期**：exe 名、启动参数、窗口类名/标题（唤窗可行性）；**文件锁单实例语义**（二次拉起是 `exit(0)` 还是开新窗）；**信使为何"存在但空转"**（`instance/messenger.go:1-17`）；生产实际走 EnumWindows 直唤的细节；**空闲退出被产品性禁止**的原因（`service.go:117-119`）。
4. **数据与副作用**：订阅配置目录是否与上游共享；是否写注册表/服务；是否需提权。
5. **更新与查更**：是否实现 UpdateChecker；stable-only 口径；版本串噪声。
6. **卸载与残留**：只删目录还是还要清别的。
7. **踩坑**：`docs/TROUBLESHOOTING.md` 与模块注释里 flclash/Clash/订阅/文件锁 相关条目。
8. **风险**：百工照做会踩的坑，逐条列出。

输出附一张「百工 Spec 字段 → hanxi 实证来源」映射表（`source/asset/layout/process/update/quirks/actions/config_dir/repo_url`）。未找到的标"未实现/未找到"，**不得编造**。

## 5. 主会话验收判据（子任务不必执行，仅供对照）

1. `cargo xtask check` 全绿（4 闸门 + fmt + clippy `-D` + 全部测试）。
2. 真机出图：宽窗表格七列齐、窄窗次要列按优先级折叠、状态四档可辨。
3. 断网场景：`remote_error` 有值但已装列表与卸载仍可用。
4. 本地账本损坏场景：`installed_error` 有值但远程列表仍可用。
5. flclash：spec 填值全部有出处；集成后能走完 拉版本→下载→摘要→落位→启动→唤窗→停止→卸载。
