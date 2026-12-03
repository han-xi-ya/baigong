# 百工 · 架构与项目结构规划(不创建,仅设计)

## 1. Workspace 布局

```
baigong/
├─ Cargo.toml                  # [workspace] members = crates/*, ui/
├─ crates/
│  ├─ bg-kernel/               # product 身份、数据根解析、jsonstore、日志(slog→tracing)
│  ├─ bg-artifact/             # 托管引擎:Fetch(摘要双核)/Tree(事务目录)/UnpackZip(ZipSlip 闸)/journal
│  ├─ bg-process/              # ProcessGuard:JobObject、CreateProcess、探活、唤窗、信使
│  ├─ ├─ src/msghost.rs        #   WM_COPYDATA/命名管道信使(quicklook/papertodo/openidea 协议)
│  ├─ bg-win32/                # ★unsafe 唯一居所:托盘(Shell_NotifyIcon)/DPAPI/注册表/WMI/netsh/提权(layered window 供轮盘)
│  ├─ bg-rpc/                  # Slint↔core:Command/Event 枚举路由 + 流控(日志流背压)
│  ├─ bg-modules/              # 55 模块:每模块 mod.rs(方言 ≤300 行)+ spec.rs(声明式描述)
│  │  └─ src/lib.rs            #   Module trait + Registry(catalog.rs 对应物,含 doc_facts 单源)
│  └─ bg-app/                  # 装配根:启动序列、KeepAlive 语义对应物、退出编排、迁移向导
├─ ui/
│  ├─ ui_lib/ (slint! 宏 crate)
│  ├─ *.slint                  # main/theme/components/views 三层,组件预算 ~45
│  └─ tokens.rs                # theme.slint ↔ bg-app 深浅色持久化
└─ docs/{adr,refactor}(本文所在)
```

依赖方向:`bg-app → {bg-rpc, bg-modules, ui} → {bg-process, bg-artifact, bg-kernel} → bg-win32`。
反向 import 与跨层调用 = CI 闸门拒绝(继承 ADR-0002 共享内核门禁思路,用 `cargo-deny` + `xtask` 查环)。

## 2. 核心抽象(概念映射表)

| hanxi 概念 | 百工对应 | 变化说明 |
|---|---|---|
| `extapi.Module` 注册 | `trait Module { const SPEC: Spec; fn rpc(&self)… }` + linkme 分布式切片注册 | 55 份注册表 → `spec` 数据 + 方言 impl |
| `catalog.go` 单源 | `bg-modules::REGISTRY` const 数组 + `xtask facts` 生成 docs | doc_facts 闸门平移 |
| 932 个绑定方法 | `bg-rpc::Command` enum(~180)+ 托管三件套通用 `HostedCommand`(7) | 方法面收敛 5:1;方言才单独列 |
| 108 个 EmitEvent | `Event` enum(~60),载荷 struct | Wails 事件总线→mpsc broadcast;类型化教训(坑#9)由 enum 天然消灭 |
| `instance.Engine` | `bg-process::Guard` | JobObject 语义 1:1;外部实例分档保留 |
| `version.Manager` | `bg-artifact` + `Spec::remote()` | 35 份复制 → 1 引擎,差异全进 Spec:repo/asset_pattern/dir_prefix/layout_anchor/mirrors |
| `extapi.UpdateChecker` | `Module::update_check() -> Option<UpdateInfo>` | 雷达契约不变;ghost 状态坑(#93)进引擎默认行为 |
| KeepAlive/composables | Slint `Timer` + `changed_*` 回调纪律 | deactivated 清理教训 → 封装 `OnceTimer` RAII(drop 即停) |
| 搜索/导航/navigation.ts | `bg-rpc::search()` 合并后端账本 | 前端字典不进 Rust,导航元数据进 REGISTRY |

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
| U1 | **AppWindow 扁平巨石**:页面状态全平铺根组件,home/hosted 靠 `selected_nav >= 0` 手动互斥叠放 | main.slint:installed_versions/log_lines/progress/current_* ~15 个属性挂根上,两个 Rectangle visible 互斥 | 根只留路由枚举(`Page = Home | Hosted(id) | Settings | …`)+ 全局弹层;每页组件自带页面态,页切换 = 路由赋值 | 第 3 个页面(设置页)进来时,再加新页就是 Vue 化 |
| U2 | **stringly 命令总线**:`callback command(name, module, arg: string)` 一根线传万物 | main.slint 命令面;frpc 的 YAML 片段、备忘文章节只能塞 JSON 进 `arg` | 高频简单动词(start/stop/refresh)保留折叠总线;有载荷的操作按意图分专线 callback(`edit_config(module, key, value)` 等),bg-rpc 侧收敛进 ModuleCall | 第一个需要传结构化载荷的模块(frpc 配置编辑)接线前 |
| U3 | **文案硬编码 + `\u{…}` 转义散落**:.slint 内所有中文以码点转义写死,无单源 | main.slint/navrail.slint 多处 `"\u{767e}\u{5de5}"` | 先立 `l10n.slint` 单源 global(键→文案),组件改读键;中英双轨等 D 系列决策,不阻塞 | 设置页/多模块文案量 >10 条时 |

> 保留项(勿动):theme.slint token 单源、数据面/命令面分离、HostedConsole 通用面板复用——这三条是砍掉 170→~45 组件的结构杠杆,已验证成立。
> U1/U2 属"搬家前砌隔断":现在半天,模块装齐后十倍。**波 0 收口清单加入 U1+U2,U3 随波 1 顺手。**

## 5. 数据与迁移

```
%APPDATA%|便携根/baigongdata/
├─ versions/<module>/<entry>_<ver>/meta.json     # 引擎统一账本(继承 artifact.Meta 形状)
├─ state/<module>.json                            # 模块状态(兼容读旧 hanxi 文件)
├─ history/  logs/  credentials.json              # DPAPI 裁决维持(ADR-0004 精神)
```
- 首启:检测 `hanxi` 旧根 → 迁移向导(复制 versions 树引用不搬家、state 逐文件读旧写新、冲突给报告)。
- `DataDirName` 迁移失败绝不静默降级:面板级报错 + 一键打开两个目录(坑 #0 教训)。

## 6. 测试策略(只迁规格,不迁实现)

| 来源 | 去向 |
|---|---|
| artifact/tree 事务测试、versioncmp compare_test 向量、parseReleasesBody 各模块 fixture JSON | 平移为 Rust 单测 fixture(逐字节复用) |
| composition_contract / catalog_contract 测试 | `xtask contract` 生成同款 JSON 比对 |
| scripts/docsfacts | `xtask facts --check`(文档数字单源闸门直译) |
| 前端 spec(46k 行) | **不迁**;HostedConsole 行为用 Rust 集成测试 + 少量 Slint 预览人工验收 |
| 真机探测 | 沿用 hanxi 协作规范:并行子代理探上游 API,结论进 TROUBLESHOOTING(新仓第 0 条起编) |

## 7. 构建与发布

- `cargo dist` 或 xtask:release profile `lto=fat, strip, opt-level=s, panic=abort` → 目标 ≤8MB(字体子集 ≤2 件随包,或系统字直落)
- windows 子系统 `-C link-args=/SUBSYSTEM:WINDOWS`(同 -H windowsgui)
- 双产物:便携 zip(hanxi-exebuild 模式延续)+ NSIS;签名策略维持现状(无证)
- CI:本地 task(xtask check:gofmt 位=fmt+clippy -D+test+facts);GitHub Actions 可选(不阻断)

## 8. 风险与 spike(先于波 0)

| # | 验证项 | 判据 | 失败预案 |
|---|---|---|---|
| S1 | Slint 中文 IME(Win10/11) | 微软拼音候选窗跟随、上屏、光标 | egui 对照重选型 |
| S2 | Slint layered 透明窗(轮盘) | 圆形命中+置顶+无边框无残影 | 轮盘降级矩形窗 |
| S3 | RAR5 解包 crate | heukms 真实包全绿 | 砍 heukms 托管改导入 |
| S4 | JobObject+killed tree | 孤儿进程零残留(dlv 级验证) | windows crate 直调兜底 |
| S5 | bg-rpc 流控 | 10 万行/秒日志不 OOM 不掉帧 | 环形缓冲+采样渲染 |
