# 百工架构边界与设计参考

> 本文保留早期架构草案供参考；当前实现见 [BASELINE.md](BASELINE.md)，执行顺序见 [PLAN.md](PLAN.md)。代码已有workspace与引擎基础，不再是“不创建源码”阶段。
> 业务全集53项，广义托管/包管理34、自建19；33有版本子系统、31有进程子系统，均不代表百工完成数量。Spec示意不是已支持所有形态的实现证明。
> 已确认的凭据契约为汉溪ADR-0004明文便携、撤销DPAPI；新根策略按D13，逐格式兼容见 [DATA_MIGRATION.md](DATA_MIGRATION.md)。

## 1. Workspace 布局

```
baigong/
├─ Cargo.toml                  # [workspace] members = crates/*, ui/
├─ crates/
│  ├─ bg-kernel/               # product 身份、数据根解析、jsonstore、日志(slog→tracing)
│  ├─ bg-artifact/             # 托管引擎:Fetch(摘要双核)/Tree(事务目录)/UnpackZip(ZipSlip 闸)/journal
│  ├─ bg-process/              # ProcessGuard:JobObject、CreateProcess、探活、唤窗、信使
│  ├─ ├─ src/msghost.rs        #   WM_COPYDATA/命名管道信使(quicklook/papertodo/openidea 协议)
│  ├─ bg-win32/                # unsafe收口：托盘/注册表/进程/窗口/提权等；当前有DPAPI代码但不得据此改变已接受的凭据政策
│  ├─ bg-rpc/                  # Slint↔core命令/事件与流控；请求关联和可靠终态待T02收口
│  ├─ bg-modules/              # 已批准模块的Spec与业务；当前注册3项，不强制所有模块套托管Spec
│  │  └─ src/lib.rs            #   Module trait + Registry(catalog.rs 对应物,含 doc_facts 单源)
│  └─ bg-app/                  # 装配根:启动序列、KeepAlive 语义对应物、退出编排、迁移向导
├─ ui/
│  ├─ ui_lib/ (slint! 宏 crate)
│  ├─ *.slint                  # main/theme/components/views 三层,组件预算 ~45
│  └─ tokens.rs                # theme.slint ↔ bg-app 深浅色持久化
└─ docs/{adr,refactor}(本文所在)
```

依赖方向:`bg-app → {bg-rpc, bg-modules, ui} → {bg-process, bg-artifact, bg-kernel} → bg-win32`。
允许依赖边以 `xtask/src/gate.rs` 为当前机械权威；`cargo-deny`尚未接入，不能按已有闸门宣传。公共引擎和集成修改由主负责人串行处理。

## 2. 核心抽象(概念映射表)

| hanxi 概念 | 百工对应 | 变化说明 |
|---|---|---|
| `extapi.Module` 注册 | 当前为`Module` trait + `inventory::collect!` + `register_module!` | 使用spec()借用，非const SPEC/linkme草案 |
| `catalog.go` 单源 | `Registry::from_inventory()`及目录元数据 | facts当前仅检查旧规划数字，不会自动生成完整文档 |
| Wails绑定 | Command/HostedCommand + 模块rpc | 动作/总览分开、请求关联见T02；不以方法数目标代替行为完整 |
| Wails事件 | Event枚举与broadcast/有限环形缓冲 | 当前JSON载荷仍需按语义约束，可靠终态不能被日志丢弃策略带走 |
| `instance.Engine` | `bg-process::Guard`及模块退出/就绪政策 | Job为机制，不要求所有模块都绑定Job或随宿主退出 |
| `version.Manager` | `bg-artifact`源/信任/安装策略 + 模块Spec | 普通ZIP已有；裸EXE/包部署/固定目录等按需扩展，不是全量直译已完成 |
| `extapi.UpdateChecker` | `Module::update_check()`与公共调度 | 当前默认返回None；必须区分不支持、失败、无更新与钉版 |
| KeepAlive/composables | Slint `Timer` + `changed_*` 回调纪律 | deactivated 清理教训 → 封装 `OnceTimer` RAII(drop 即停) |
| 搜索/导航 | Registry目录元数据 + bg-app装配中的搜索 | 基础线性搜索已有；导航/历史/外部搜索各自按批准范围实现 |

## 3. Spec 声明(托管模块的全部差异面)

```rust
pub struct Spec {
    pub id: &'static str,            // "snipaste"
    pub repo: Source,                // GitHub{owner,name} | Site(feed_url) | Direct(channels…)
    pub asset: AssetRule,            // x64_portable("...zip") | Msi | Msix | Rar5 | Nsis | InstallerOnly
    pub tree_prefix: &'static str,   // "openidea_" 等
    pub layout_anchor: &'static str, // "openidea.exe" | "portable.ini"
    pub process: ProcessRule,        // exe 相对路径、args、窗口类名/mutex(唤窗)、信使协议
    pub update: UpdateRule,          // stable_only | stable_plus_pre(2026-12-03 新形态)
    pub quirks: QuirkBitset,         // elevate | single_instance_global | data_relocate | msix …
}
```
一模块 = 一份 spec + 超限才写的 `impl Module` 方言(现状统计:35 托管里约 12 个需要非空方言)。

## 4. UI 结构预算

- **theme.slint**:hanxi CSS token 直译(surface/text/state/teal 全套 ~60 变量);深浅双档 + 系统跟随;紧凑字号阶梯。
- **components(~45)**:`HostedConsole`(版本面板+控制条+进度,35 托管共用)、`ModulePage` 壳、`TrayMenu`、`SearchPalette`、`NavRail`、`LogStream`(虚拟列表+flush 批)、`VersionBadge/PreBadge/FormChip`(N13 展示层三徽标)、`ProgressButton`、`ConfirmDialog`(useConfirm 对应)、`PromptDialog`(usePrompt)……
- **views(~24)**:自建模块各一(剪贴板浮层、轮盘窗、留言板全屏窗、快传、JSON、环境、WSL 控制台、SSH 台账…);托管模块 0 新 view(全走 HostedConsole,方言页仅 frpc/paseo/rustdesk 类)。
- 窗口形态:主窗(单窗导航)、独立轮盘分层窗、剪贴板浮层窗、留言板全屏窗、设置多 tab——对应 Slint `Window`/`PopupWindow` + 必要 Win32 属性覆写(bg-win32 出)。

### 4.1 UI 债台账(2026-12-03 盘点现骨架 860 行;波 1 接第一个真模块前必偿)

| # | 债 | 现状证据 | 偿法 | 触发点 |
|---|---|---|---|---|
| U1 | **AppWindow 扁平巨石**(已偿 2026-12-03) | 旧证据:~15 个页面属性挂根,home/hosted 靠 `selected_nav >= 0` 手动互斥 | **落地形状**:`state.slint` 立 `enum Page{home,hosted,settings}` + `global HostedState`/`SettingsState`;根只留路由(`page`/`selected_nav`/`current_module*`)、共享目录数据(`nav_items`/`cards`)与全局弹层(`query`/`palette_open`/`confirm_*`);泵按页写 global。根属性 20 → 8 | ~~第 3 个页面进来时~~ 已触发并偿清 |
| U2 | **stringly 命令总线**:`callback command(name, module, arg: string)` 一根线传万物 | main.slint 命令面;frpc 的 YAML 片段、备忘文章节只能塞 JSON 进 `arg` | 高频简单动词(start/stop/refresh)保留折叠总线;有载荷的操作按意图分专线 callback(`edit_config(module, key, value)` 等),bg-rpc 侧收敛进 ModuleCall | 第一个需要传结构化载荷的模块(frpc 配置编辑)接线前 |
| U3 | **文案硬编码 + `\u{…}` 转义散落**:.slint 内所有中文以码点转义写死,无单源 | main.slint/navrail.slint 多处 `"\u{767e}\u{5de5}"` | 先立 `l10n.slint` 单源 global(键→文案),组件改读键;中英双轨等 D 系列决策,不阻塞 | 设置页/多模块文案量 >10 条时 |

> 保留项(勿动):theme.slint token 单源、数据面/命令面分离、HostedConsole 通用面板复用——这三条是砍掉 170→~45 组件的结构杠杆,已验证成立。
> U1 已于阶段 2 偿清(global 必须经入口 .slint 再导出才生成 Rust 类型,坑 #1 同样适用于 enum)。U2 触发点是 frpc 配置编辑,未到,不提前拆;U3 随波 1 顺手。

## 5. 数据与迁移（以当前源仓契约订正）

汉溪根解析为`hanxi.bind → exe同级hanxidata/`；APPDATA仅历史迁移来源，不静默兜底。百工现有解析尚不等价，D13裁决后落实。

旧根含`config.json`、`state/`、`memo/`、`clipboard/`、`versions/`、`runtime/`、`modules/`、`mcp/`等；旧统一历史为`state/history.json`。不能假设全模块均为`state/<id>.json`，也没有证据支持一个统一的`credentials.json`。

**凭据继承ADR-0004明文便携，禁止自动恢复DPAPI机器绑定。** memo为自定义frontmatter的`.md`库，不是富文本格式。旧根只读，版本目录复制/重新安装/引用须逐模块决定，不让百工卸载删除旧汉溪工作副本。

完整字段/数据归属、外部用户目录、WSL副作用、迁移状态机与回退见 [DATA_MIGRATION.md](DATA_MIGRATION.md)。迁移执行不插入当前地基阶段，但须早于日用切换。

## 6. 测试策略(只迁规格,不迁实现)

| 来源 | 去向 |
|---|---|
| artifact/tree 事务测试、versioncmp compare_test 向量、parseReleasesBody 各模块 fixture JSON | 平移为 Rust 单测 fixture(逐字节复用) |
| composition/catalog行为契约 | 按任务维护实际契约；当前没有可调用的`xtask contract`命令 |
| 文档数字检查 | 当前命令`cargo xtask facts`，只比较已有键；不是`facts --check`生成器 |
| 前端行为规格 | 迁用户行为，不搬实现测试；原生UI交互与PrintWindow取证，预览不能代替后端验收 |
| 真机探测 | 沿用 hanxi 协作规范:并行子代理探上游 API,结论进 TROUBLESHOOTING(新仓第 0 条起编) |

## 7. 构建与发布

- 当前release配置已在Cargo.toml；8MiB/60MiB为早期骨架挑战值，正式候选15MiB/120MiB须D18批准并按ACCEPTANCE测量；cargo dist未作为已有发布链验收。
- windows 子系统 `-C link-args=/SUBSYSTEM:WINDOWS`(同 -H windowsgui)
- portable优先；NSIS是否首发按批准范围；升级、数据保留、依赖和回退均需独立验收。
- CI:本地 task(xtask check:gofmt 位=fmt+clippy -D+test+facts);GitHub Actions 可选(不阻断)

## 8. 风险与 spike(先于波 0)

| # | 验证项 | 判据 | 失败预案 |
|---|---|---|---|
| S1 | Slint 中文 IME(Win10/11) | 微软拼音候选窗跟随、上屏、光标 | egui 对照重选型 |
| S2 | Slint layered 透明窗(轮盘) | 圆形命中+置顶+无边框无残影 | 轮盘降级矩形窗 |
| S3 | RAR5 解包 crate | heukms 真实包全绿 | 砍 heukms 托管改导入 |
| S4 | JobObject+killed tree | 孤儿进程零残留(dlv 级验证) | windows crate 直调兜底 |
| S5 | bg-rpc 流控 | 10 万行/秒日志不 OOM 不掉帧 | 环形缓冲+采样渲染 |
