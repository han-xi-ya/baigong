# 百工 · 模块盘点与取舍清单

> 数据实测自 hanxi 仓库(2026-12-03)。每模块列出子功能与 Rust 侧去向,`[保]/[瘦]/[砍]` 为默认建议,`☐` 留给你逐条勾选。
> 规模列:Go = 后端行数(不含测试),svc = 对外方法数,Vue = 前端视图行数。

**通用托管三件套**(35 个托管模块共有,只在 bg-artifact/bg-process 实现一遍,各模块不再重复列):
版本列表拉取(GitHub/官网 API + 缓存/镜像回退)· sha256 校验下载 → 解包 → 事务落位 · 本地导入兜底 · JobObject 启停/探活/唤窗 · 更新雷达 CheckUpdate · 卸载/残留清理

---

## 波 1 · 高频核心

### snipaste · Snipaste 截图 | desktop | Go 2226 / svc 26 / Vue 386
- [保] 三件套(官网免安装 zip)
- ☐ [保] 原生托盘与快捷键透传(不抢 Snipaste 自身 F1)
- 备注:波 0 小白鼠,打通全链用

### everything · Everything 搜索 | efficiency | Go 2941 / svc 31 / Vue 370
- [保] 三件套
- [瘦] 内嵌秒级搜索页 → 保留 HTTP 查询封装 + 简单结果列表(排序/过滤/复制路径;不做文件图标网格)
- ☐ 新增:直接唤起 Everything 原生窗口按钮(替代内嵌一半场景)

### clipboard · 剪贴板历史 | efficiency | Go 4526 / svc 47 / Vue 919
- [保] 文本/图片/文件三类捕获、去重、容量可调、按应用保留策略
- [瘦] 敏感来源排除+隐私遮蔽 → 首版只做"应用黑名单"一维
- [保] 全局热键浮层、顺序粘贴队列
- ☐ 决策:首版仅文本回填(hanxi v1.6 裁决),图片/文件回填是否进波 1

### quickmenu · 快捷轮盘 | desktop | Go 1501 / svc 27 / Vue 1045
- [保] 右键长按唤出圆形轮盘、分组二级子盘、独立账本条目
- 风险注:轮盘窗口是透明置顶分层窗口,Slint 侧要验证 Win32 layered window + 圆形命中(见 SPIKE S2)

### frpc · frp 联调 | network | Go 2620 / svc 30 / Vue 888
- [保] 项目管理、多实例启停、版本管理(三件套外的自研配置生成/端口映射/日志流)
- [瘦] 日志流前端虚拟列表 → Slint ListView 平移,量大时的批量 flush 教训继承

### envcheck · 开发环境检测 | system | Go 5640 / svc 37 / Vue 866
- [保] 工具链检测(含 git 全局配置脱敏查看)+ 官网版本查询
- [保] npm 全局工具一键装/更/卸(Claude Code/Codex)
- [瘦] omp 官方安装通道 → 保留(代跑 install.ps1,~300 行)
- ☐ 决策:检测项范围(hanxi 现全量;默认六线 Go/Rust/Node/Python/Java/WSL + git/npm 环境,其余按需刷新)

### memo · 随手记 | efficiency | Go 1885 / svc 34 / Vue 922
- [保] MD 便签/标签云/置顶/速记卡/全局热键悬浮
- [瘦] 富文本编辑器 → 纯 Markdown 源编辑 + 只读预览(D3)
- [保] 敏感脱敏、一键全删

### openidea · OpenIDEA | developer | Go 2416 / svc 32 / Vue 30
- [保] 三件套(GitHub,stable+nightly 双通道,昨日刚加)
- [保] settings.toml 启动前压闭自更新(TOML 编辑链 300 行)

### windterm / termora · SSH 终端托管 ×2 | developer | 2627+2694 行
- [保] 三件套 ×2;外部实例分档治理
- 注:终端砍掉后这两个托管反而更重要(替代内嵌终端的日用出口)

### 桌面小件 ×6(keyviz 2150 / eartrumpet 749 / translucenttb 3913 / markeron 1845 / airsnip 2779 / quicklook 2363 / litemonitor 2456)
- [保] 三件套;其中:
  - keyviz/piclite 为 MSI 形态(引擎支持 msiexec 静默)
  - eartrumpet 特例:官方直装渠道检测,无 version/ 目录,~400 行方言
  - translucenttb:任务栏状态重设(注册表+消息广播)为最大方言块(3913 行含注册表面)
  - quicklook 特例:命名管道优雅退出

## 波 2 · 网络与系统诊断

### wsl · WSL2 | developer | Go 7487 / svc 79 / Vue 455 ← **单模块最大**
- [瘦] 六操作控制台(启停/导出/注销…)+克隆/导入/取证/wsl.conf/瘦身 → 首版做:就绪体检、发行版列表+默认切换、.wslconfig 编辑、端口转发状态查看
- ☐ 决策 D8:usbipd-win 集成、GitHub 通道诊断、发行版克隆/导入——低频重活,建议推到波 4 或砍
- 注:79 个方法 3/4 是发行版控制台深操作;瘦身后 svc 收 ≤25

### portscan(1300/585)· portkill(487/526)· lan(533/518)· publicip(610/166)· wifi(200/409)
- [保] 全部——纯只读/轻写诊断,Rust 百行级,性价比最高
- [瘦] portscan 代理连通性测试保留,自研 banner 指纹库收常见 50 种
- [保] wifi 的 netsh 明文密码(便携明文裁决一致)

### sshkeys · SSH 密钥 | network | Go 4771 / svc 32
- [保] 台账、生成/改口令/删除(不读私钥)、公钥部署(host key 钉定)、连接测试
- 注:4771 行里大半是 crypto 与 known_hosts 处理,Rust 有 `ssh-key`/`russh` crate,预计压到 1500 行

### ddns-go(2566/234)· flclash(2161/31)· rustdesk(3023/721)· subnetdesk(3015/731)· fileshare(1666/116)· ddnsgo 内嵌 Web 控制台特例
- [保] 三件套
- [瘦] ddns-go/flclash 的"内嵌 Web 控制台"→ 改"唤起原生窗口/系统浏览器"(同 D1 逻辑)
- ☐ 决策 D9:rustdesk/subnetdesk 721+731 行 Vue 的重度方言页(信号服务器配置/端口设置)保留还是收为"配置文件跳转"

### bcu(2364)· rammap(2511)· rufus(2336)· sysinfo(970/305)· softver(2125/490)
- [保] 三件套 + sysinfo WMI 采集(`windows` crate 有 WMI 绑,直译)
- [瘦] softver"日常装机软件版本跟踪"目标集先固定微信+常用 10 款;注册表×PE 双口径直译

### 数据库 ×2(dbx 2789/gonavi 2574)
- [保] 三件套;dbx 数据改道数据根的迁移逻辑保留(~300 行)

## 波 3 · 效率与媒体长尾

### jsonfmt(1041/475)· msgboard(1070/130)· paseo(2699)· papertodo(2404)
- [保] 全部;jsonfmt"AI 一键美化"通道保留(复用 omp/Claude Code CLI 链)
- paseo 双通道版本、papertodo 双变体+命令信使为方言项

### 媒体托管 ×7:bili23(2478)· piclite(2373)· recordly(2720)· guoheview(2487)· mangodisk(2085)· douzy(1046)· heukms(2660)
- [保] 三件套;recordly NSIS 静默、heukms RAR5 解包(纯 Rust `unrar`/`rar` crate,需验证——SPIKE S3)
- [瘦] douzy 维持"仅版本管理+下载"现状(服务型骨架)
- heukms 默认隐藏(D6)

### piik · 屏幕分享 | network | Go 3669 / svc 45
- [保] 服务型骨架(端口试绑/钉版本);界面即系统浏览器页,天然无 UI 成本

## 波 4 · 长尾与出口

- ☐ **webapp**(673/343)— D1 默认**砍**:内嵌窗口=WebView2 后门
- ☐ **wechat 机器人**(2997/226)— D2 默认**砍/无限期延后**:iLink 逆向随上游腐烂
- ☐ **terminal**(728/284)— 前轮已定**永久出局**(ConPTY+xterm 等价物成本>收益;出口=windterm/termora)
- ☐ nanazip(1266/257)— D5 默认保:MSIX 引擎一次性支持
- [保] MCP server 面(D7,`rmcp` crate)· 运行时图标提取链(零入库红线)· journal 崩溃恢复 · NSIS/便携双打包链 · 更新自检

## 非模块但需重建的平台层(规模锚点)

| 件 | hanxi 规模 | 百工去向 |
|---|---|---|
| artifact 引擎(版本树/下载/解包/事务) | packages/go/artifact ~4k 行 | bg-artifact 直译,设计不变(Fetch/Tree/UnpackZip) |
| hostfeed 资产分类 | ~500 行 | 平移(展示矩阵逻辑) |
| versioncmp | ~300 行 | `Version::parse/Ord` 重写,测试向量从 compare_test 平移 |
| updatewatch 调度 | ~800 行 | tokio interval + 四维修探直译 |
| ops/journal 事务 | ~1500 行 | 直译(staging 清理) |
| 托盘+提权+单实例 | ~2k 行散布 | bg-win32 + bg-app |
| 搜索(navigator+历史) | ~1k 行 | 直译,数据格式兼容读旧 state |
