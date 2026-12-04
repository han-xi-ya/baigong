# 任务书：存储可观测性（机主点名四项，此前规划漏掉）

> 机主原话：「装了也不知道安装在哪里、大小多少、数据目录多少，创建桌面快捷图标，这些 hanxi 都有。你规划了吗」
> 答：没规划。本文件补齐。实测差距见 §1，全部带出处。

## 0. 纪律

- 不跑 `cargo build/test/clippy/fmt`（主会话统一验证）。
- **不得真创建桌面快捷方式、不得真打开资源管理器窗口**。快捷方式一律写到临时目录并自清；`explorer` 调用只允许构造参数、不许执行。
- 不碰机主浏览器；不改 hanxi 仓（只读允许）。
- 新规则注释必须写出处：hanxi `文件:行`，或「hanxi 未实现，百工新增：<理由>」。判据引用用符号名不用行号（档案 #27）。

## 1. 现状差距（实测）

| 项 | hanxi 实证 | 百工现状 |
|---|---|---|
| 安装位置 | `airsnip/service.go` 有 `OpenDir`；`tree.current_exe_dir()` 是真相 | `current_exe_dir()` 仅在 `bootstrap.rs` 内部用于启动与 reveal，**从不下发 UI** |
| 安装体积 | `airsnip/version/manager.go` 有目录体积统计（同族 bcu/bili23/ccswitch/dbx 也有） | **全仓零实现**（`grep -r "fn dir_size\|WalkDir\|file_size" crates/*/src/*.rs` 无命中） |
| 数据目录 | `OpenConfigDir`；路径 = `%APPDATA%\airsnip` | `config_dir` 已下发并显示路径（`host_view::capabilities` 记号展开），**无体积、无按钮** |
| 桌面快捷方式 | `CreateDesktopShortcut`，名称字面量 **「AirSnip 轻截」**，`plat.CreateDesktopShortcut("AirSnip 轻截", exe, filepath.Dir(exe))`（`service.go:672-682`）；**未装时报错含「下载」**（`service_test.go:409`） | `bg-win32/src/shortcut.rs` 185 行已实现，**`grep -rn "shortcut" crates/bg-app/src/*.rs` 零命中 = 从未接线** |
| 动作表 | airsnip 服务面含 `OpenDir`/`OpenConfigDir`/`CreateDesktopShortcut`/`OpenRepository`/`ImportLocal`/`SetActiveVersion`/`RemoveVersion`/`SetFollowOnExit` | `airsnip/spec.rs` 的 `actions` 只有 `shot`/`pin`/`settings` 三个 |

## 2. 要实现什么

### A. 体积统计（新能力，落在 bg-kernel 或 bg-artifact，二选一并说明理由）
1. `dir_size(root) -> DirStat { bytes, files, dirs, partial }`：
   - **必须不阻塞、不 panic**：单个条目权限失败/符号链接/重解析点 → 计入 `partial`（部分数据），**不许整个目录返回 Err**；
   - **有界**：条目上限 + 深度上限（数值给推导注释），超限置 `partial = true`；
   - **不跟随重解析点/符号链接**（防环）；
   - Windows 特有：`$Recycle.Bin`、`System Volume Information` 不在数据目录里，但要防 `ERROR_ACCESS_DENIED` 拖死遍历。
2. 缓存与刷新：体积统计不每次轮询都跑（磁盘扫描贵）。给出节流策略与失效条件（安装/卸载/数据写入后失效），并说明为什么不是"每次 GetStatus 都扫"。
3. 呈现口径复用 `releaseinfo::fmt_size`（含 hanxi 锁定怪癖：恰好 1MB 显示 `1024 KB`），**不许再写一套格式化**。

### B. 下发字段（bg-app）
`hosted_overview` 增：`install_dir`（展开后绝对路径）、`install_bytes`、`install_files`、`data_dir`（已有 `config_dir`，对齐命名并说明是否复用）、`data_bytes`、`data_files`、`shortcut_state`（`absent | created | stale | failed(reason)`）。
**任一拿不到就 null，不许编**；`partial=true` 时必须让 UI 能表达"这是部分统计"（下发 `install_partial`/`data_partial`）。

### C. 动作表补齐（bg-modules/airsnip/spec.rs）
按 hanxi 服务面填：`open_dir`（打开安装目录）、`open_config_dir`（打开数据目录）、`create_shortcut`（创建桌面快捷方式）、`open_repo`、`import_local`、`set_active`、`uninstall`。每条带 `proof_class` 与 `title_for` 分态话术：
- **`open_dir`/`open_config_dir` 的送达判据是"无法确认"**（explorer 拉起不返回成功语义）→ 话术必须如实「已请求打开（无法确认窗口出现）」，不许说"已打开"。
- **`create_shortcut` 未装时必须指名「请先下载」**（照 hanxi `service_test.go:409` 的口径），不许静默成功。
- 快捷方式名称走 `spec.shortcut_name`（airsnip 填「AirSnip 轻截」，出处 `service.go:682`），**不许在引擎里硬编码产品名**。

### D. 接线（bg-app → bg-win32::shortcut）
`create_shortcut` 动作路由到 `bg_win32::shortcut`，工作目录 = exe 所在目录（照 hanxi `filepath.Dir(exe)`）；同名覆盖语义（hanxi 注释「同名覆盖」）；失败分类（桌面路径取不到 / 目标 exe 不存在 / 写文件被拒）。

### E. UI（能力元信息条扩展）
现状只有一行「配置 %APPDATA%\airsnip」+「仓库」钮。要扩成：
- 安装位置：路径 + 「打开」+「复制路径」+ 体积（`1.2 GB · 348 个文件`）
- 数据目录：同上 + 体积 + **明确它是"和用户共享的"还是"托管独占的"**（`spec.data_dir_shared_with_upstream` 已有字段，终于有消费点）
- 快捷方式：状态 + 创建钮；`stale`（版本换了但快捷方式还指旧 exe）要能看出来
- `partial` 时显示「至少 N（未统计完）」而不是假装精确
- **窄窗折叠优先级**：安装位置 > 数据目录 > 快捷方式 > 仓库（折叠必须用 `if cond:` 条件实例化，档案 #25）

## 3. 验收判据（主会话执行）

1. 闸全绿。
2. 体积统计：造一个含"无权限子目录 + 符号链接 + 10 万小文件"的临时树，断言不 Err、`partial` 正确、耗时上界有实测数。
3. airsnip 页出图：能看到**装在哪、多大、数据目录多大**，三个动作钮可点（离线只验参数构造与错误分支）。
4. 快捷方式：写到临时"桌面"验证 .lnk 内容（目标 exe、工作目录、名称「AirSnip 轻截」），**不真写机主桌面**。
5. 未装状态点快捷方式 → 指名「请先下载」，不假成功。
6. `data_dir_shared_with_upstream = true` 的模块（airsnip/openidea/flclash）必须在 UI 上明说「这是与上游共享的目录，卸载不会清除你的数据」——这正是 hanxi 台账点名的"缓存态冒充安装态"反例的另一面。

## 4. 为什么此前漏掉（记账）

波 0/波 1 的规划全部围绕"托管引擎能不能跑通 + 状态有没有说谎"，`MODULES.md` 的三件套清单里写的是「版本列表/校验下载/事务落位/启停唤窗/更新雷达/卸载清理」，**没有"存储可观测性"这一项**；hanxi 侧它散落在 `OpenDir`/`OpenConfigDir`/`CreateDesktopShortcut` 三个方法里，不是独立模块，所以盘点时被"通用三件套"抽象吞掉了。
**教训**：按"能力抽象"盘点模块时，必须再拿一遍**具体页面的可见信息清单**对撞一次，否则抽象层会把"用户每天要看的那几行字"漏成不存在的功能。

## 5. 2026-12-04 补：动作的作用面（ActionScope）与回执上屏

机主实测「设为使用版本不太好用」「创建快捷方式失败」，定因是**动作链路丢掉了行上下文**，
外加回执层三处静默。修完的契约如下（后续加动作必须照这条走，不要再在 UI 或装配根挂 id 名单）：

1. **判据进 spec**：`bg_artifact::spec::ToolAction.scope: ActionScope { Module, Version }`
   （`#[serde(default)]`，默认 Module —— 漏标只会让引擎明确拒，不会把错版本设成使用版本）。
   airsnip 的 `set_active`/`uninstall`/`import_local` 标 `Version`；其余模块本轮不编判据。
2. **三处消费同一份判据**：
   - `host_view::capabilities` 下发 `actions[].scope`；
   - `pump::apply_overview` 按它把动作分流成 `HostedState.actions`（工具条）与
     `HostedState.row-actions`（版本行内，回调带该行版本号；`uninstall` 因已被
     `typed_hosted_call` 的类型化入口接管而不再出第二颗钮）；
   - `bootstrap::requires_version` 在执行前复核：`scope=Version` 而 `args` 没有 version
     → 直接拒，**删掉了原来 `or_else(current_version)` 的静默回落**。
3. **回执必须上屏**（本轮改的三处静默）：
   - pump 的 `action` 分支：模块不匹配 / id 未在 spec 声明 → 现在是红色失败档，不再 `return` 空转；
   - `module:` 回执无法解析 → 报「回执无法解析」，不再落到绿色「操作已完成」；
   - 改磁盘动作成功后的总览重拉改成 **quiet**（只刷新事实，不覆写回执条）——
     旧写法把动作那句冲成「刷新成功」，正是"失败既没上屏也没状态变化"的可见面。
4. **快捷方式失败要看得见原因**：`create_shortcut` 的失败回执同时下发
   `shortcut_state=failed` + `shortcut_reason`，泵按键在场并入页仓，字段条的 `failed` 档
   这才真被喂到（此前只有"桌面路径取不到"才会进 failed）。
5. **几何后果**：行级动作钮宽 `VCol.btn-row-act` 94 + gap 4 = 98px，`version-table.slint`
   的 `root.act-extra` 把每一档折叠下限整体右移这个数；`main.slint` 的
   preferred 1000→1080、min 640→730。**没有行级动作的模块 act-extra = 0，档位逐字不变。**
