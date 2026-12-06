//! C13 呈现层回归闸(UI 侧;集成测试独立进程,lib.rs 一个字节不碰)。
//!
//! · N10/D32 原文:悬停主文案 = **name · description**(description 单源 =
//!   bg_modules::CatalogEntry.description);合成句(名字 · 组中文 · 状态)只作
//!   description 缺席时的兜底 —— 钉「拿状态句冒充说明」与「悬停出空字」。
//!   屏读句(tip)与悬停句互不覆盖(D32 §10.4)。
//! · N9/D31 原文:入库轨四张在 NavPhotos 表上有**像素**(photo 尺寸 > 0),
//!   has()/photo() 两臂与 bg-app ICON_STORED 逐名对账;矢量五枚 + generic 逐枚
//!   有 path;未知名回 box —— 钉「缺图就空白」静默。
//! winit 事件循环**每进程一次**(实测第二次 `AppWindow::new()` 报
//! "EventLoop can't be recreated"),三半合用同一个窗、同一个测试函数。

use slint::{ComponentHandle, Image};
use std::rc::Rc;

use slint::{ModelRc, VecModel};
use ui_lib::{AppWindow, BtnGlyph, Glyphs, NavGroup, NavItem, NavPhotos, NavTip, NavWords};

fn item(status: &str, up: bool, desc: &str) -> NavItem {
    NavItem {
        id: "x".into(),
        name: "frp 联调".into(),
        status: status.into(),
        has_update: up,
        icon: "box".into(),
        description: desc.into(),
        // N9 尾 `rt:` 两格:本闸只验入库轨与矢量档,运行期像素一律关着
        // (缓存里有像素时 NavPhotos/Path 两档会被让位,那是另一条判据,见 bg-app 侧)
        runtime_icon: Default::default(),
        has_runtime_icon: false,
    }
}

fn photo_size(p: &Image) -> f32 {
    let s = p.size();
    s.width as f32
}

#[test]
fn c13_nav_presentation_gates() {
    let win = AppWindow::new().unwrap();
    let w = win.global::<NavWords>();

    // ── N10/D32:主文案 = name · description(说明在场就答「这模块是干嘛的」)──
    assert_eq!(
        w.invoke_hover_text(
            item(
                "running",
                false,
                "管理 frp 内网穿透项目、多实例进程与本地版本"
            ),
            "网络与传输".into()
        ),
        "frp 联调 · 管理 frp 内网穿透项目、多实例进程与本地版本"
    );
    // 兜底档只给没有 description 的行(未注册/占位行),三件套合成
    assert_eq!(
        w.invoke_hover_text(item("running", false, ""), "网络与传输".into()),
        "frp 联调 · 网络与传输 · 运行中"
    );
    // 六档状态逐一在场;unmanaged 必须点名(落兜底句 = 对 MSIX 包撒谎)
    assert_eq!(w.invoke_state_word("external".into()), "外部运行中");
    assert_eq!(w.invoke_state_word("stopped".into()), "已装未运行");
    assert_eq!(
        w.invoke_state_word("unmanaged".into()),
        "系统包 · 不托管进程"
    );
    assert_eq!(w.invoke_state_word("absent".into()), "未安装");
    assert_eq!(w.invoke_state_word("unknown".into()), "状态未知");
    // 兜底档里「有更新」顶掉状态词(机主最关心的先说)
    assert!(w
        .invoke_hover_text(item("stopped", true, ""), "桌面增强".into())
        .contains("有更新可装"));
    // 任何输入都不给空串(空 = 悬停什么都不出,红线)
    assert!(!w
        .invoke_hover_text(item("whatever", false, ""), "".into())
        .is_empty());
    // 屏读句(tip)与悬停句(hover_text)互不覆盖:同输入两个不同产物仍在
    assert_ne!(
        w.invoke_tip(item("running", false, "d")),
        w.invoke_hover_text(item("running", false, "d"), "n".into())
    );
    // 组头档:计数现场从模型派生,0 也要念出来(空组是事实不是缺数据)
    assert_eq!(
        w.invoke_group_tip("媒体影音".into(), 0),
        "媒体影音 · 0 个模块"
    );

    // ── N10 浮层门闸(属性层):tip-open = show && 无模态 && 无面板 ──
    // 钉住 main.slint「根因注记」的镜像位逻辑:Slint 1.19 PopupWindow 不吃 visible
    // 绑定(最小复现实测),开启只走 changed tip-open → show()/close()。
    // **属性真 ≠ 屏上可见** —— 后者需前台实拍(配方见 main.slint 注记 + 回执);
    // 这里能钉的是:门逻辑三输入互斥齐全,模态/面板在场时浮层永不被请求打开。
    assert!(!win.get_tip_open(), "出厂:show 未置,浮层不请求");
    win.global::<NavTip>().set_show(true);
    assert!(
        win.get_tip_open(),
        "show 置真 → 镜像位真(泵定时器到点的等价态)"
    );
    win.set_confirm_kind(2);
    assert!(!win.get_tip_open(), "模态在场:浮层门必须关(D32 红线 2)");
    // D73 新增的第三档(行内不可逆动作的确认框)也必须被这道门认出来。
    // 门写的是 `confirm_kind != 0`,加档天然过 —— 但"天然过"正是最容易漏的地方:
    // 当年有人把它写成 `== 1 || == 2`,行内确认框一开,悬停浮层就叠在模态上。
    win.set_confirm_kind(3);
    assert!(
        !win.get_tip_open(),
        "kind=3 也是模态:浮层门必须关(否则确认框上叠悬停字)"
    );
    win.set_confirm_kind(0);
    win.set_palette_open(true);
    assert!(!win.get_tip_open(), "搜索面板在场:不叠字");
    win.set_palette_open(false);
    assert!(win.get_tip_open(), "两门皆开 → 恢复请求");
    win.global::<NavTip>().set_show(false);
    assert!(!win.get_tip_open(), "悬停即收:show 清位后镜像位必假");

    // ── N8 高度闸:分组视口铺到底栏(recents 时代回归,主会话真机图证)──
    // 病灶:底栏垫块与 ScrollView 同为 vertical-stretch=1,剩余高度被**对半分** ——
    // 视口 ≈ 一半、底部悬空白、滚动条断在半空。判据:**视口本身不许缩水**,
    // 内容超过视口才允许出滚动条。这里把 recents 塞满(6 条)+ 六组在场,
    // 768 窗高下固定段实测 ≈ 424px(工作台 40 + recents 头 16+6 行 + 底栏 ~80 +
    // 内衬/间距),视口应剩 ≈ 340;bug 形状只给 ≈ 170 —— 下限 260 抓得住形状,
    // 又不会被字体度量误差误杀。
    // 布局只在渲染趟赋值,故本闸 show 一帧读值即 hide(属性层断言,不截屏)。
    {
        win.window()
            .set_size(slint::LogicalSize::new(1080.0, 768.0));
        let many = (0..6)
            .map(|i| NavItem {
                id: format!("r{i}").into(),
                name: format!("最近 {i}").into(),
                status: "stopped".into(),
                has_update: false,
                icon: "box".into(),
                description: "说明".into(),
                runtime_icon: Default::default(),
                has_runtime_icon: false,
            })
            .collect::<Vec<_>>();
        win.set_recent_items(ModelRc::from(Rc::new(VecModel::from(many))));
        let rows: ModelRc<NavItem> =
            Rc::new(VecModel::from(vec![item("running", false, "说明")])).into();
        win.set_nav_groups(ModelRc::from(Rc::new(VecModel::from(vec![NavGroup {
            key: "network".into(),
            title: "网络与传输".into(),
            icon: "box".into(),
            open: false,
            items: rows,
        }]))));
        // show/hide 的失败必须响:布局只在渲染趟里赋值,窗没真起来时
        // `get_nav_viewport_height()` 拿到的是 0 或旧值 —— 那时这条闸会"绿得没有意义"。
        win.show().expect("窗起不来 = 视口高度这条闸根本没在测");
        let vh = win.get_nav_viewport_height();
        let vy = win.get_nav_viewport_y();
        let vb = win.get_nav_viewport_bottom();
        let by = win.get_nav_bottom_block_y();
        win.hide().expect("hide 失败说明窗状态机不对,同样不许静默");
        // 自洽:同一趟读数必须满足 vh = vb − vy(否则三个透传值来自不同布局趟,
        // 下面所有上下界断言都失去意义 —— 这条先钉住,才轮到钉几何)。
        assert!(
            (vh - (vb - vy)).abs() < 0.5,
            "视口三值不自洽:height {vh} vs bottom−y = {}−{} = {}",
            vb,
            vy,
            vb - vy
        );
        // 下界(缩水病,对半分形状 ≈170):
        assert!(
            vh > 260.0,
            "分组视口缩水了(=768 窗高下 {vh}px;对半分 bug 形状 ≈170,正确 ≈340)"
        );
        // 上界(穿底病,A-NIGHT/10 复核:半裁组行贴着捷径文字带 = 叠字观感):
        // 视口下沿不得越过底栏上沿(1px 容差;收口条 gap_sm 在场时余量更大)。
        assert!(
            by >= vb - 1.0,
            "分组内容穿进底栏区:视口下沿 {vb} > 底栏上沿 {by}"
        );
        // 上下界夹逼(主会话点名的判据,全部用同一趟实测几何,不引第二份算术账):
        // ① 贴住:视口下沿必须**抵达**底栏块首(收口条上沿),容差 = railvl 间距 2px + 1px
        //    度量误差 —— 对半分/任何缩水都到不了这条线;
        // ② 不穿:视口下沿不得越过捷径文字上沿(穿底病,A-NIGHT/10 复核形状)。
        // 「视口高 == 窗高 − 上固定段 − 底栏高」的恒等式在这两处成立时自动成立
        // (vh = vb − vy 是同一趟读数),故不再单列一条会因收口条/间距失配的脆断言。
        assert!(
            vb >= by - 3.0,
            "视口缩水,没贴住底栏块:下沿 {vb} < 块首 {by} − 容差"
        );
        assert!(
            vb <= win.get_nav_bottom_text_y() + 0.5,
            "分组内容穿进底栏文字带:视口下沿 {vb} 越过了捷径文字上沿"
        );
    }

    // ── N9/D31:入库轨真图标四张在表且有像素(拿空轨冒充 N9 = 这条红)──
    let g = win.global::<NavPhotos>();
    for id in ["frpc", "airsnip", "flclash", "nanazip"] {
        let name = format!("app:{id}");
        assert!(
            g.invoke_has(name.clone().into()),
            "{name} 在 bg-app ICON_STORED 里却不在 NavPhotos.has() 臂(三处清单漂了)"
        );
        assert!(
            photo_size(&g.invoke_photo(name.into())) > 0.0,
            "{id} 的 photo 臂没有像素(@image-url 内嵌失败?)",
        );
    }
    // 未命中入库轨 → has false,消费方换挂矢量图柄;两臂永不同时渲染,不空白
    assert!(!g.invoke_has("box".into()));
    assert!(!g.invoke_has("app:openidea".into()), "红线家不许有入库臂");

    // ── N9/D31:矢量档五枚固定件 + 既有 + generic 逐枚有 path ──
    let gl = win.global::<Glyphs>();
    for n in [
        "workbench",
        "settings",
        "logs",
        "about",
        "toolbox",
        "box",
        "terminal",
    ] {
        let p = gl.invoke_commands(gl.invoke_by_name(n.into()));
        assert!(!p.is_empty(), "图柄 {n} 没进 path 表(渲染就是一格空气)");
    }
    // 未知名/空名/漏网轨值一律回 box —— 「缺图就空白」静默不存在
    assert_eq!(gl.invoke_by_name("nope".into()), BtnGlyph::Box);
    assert_eq!(gl.invoke_by_name("".into()), BtnGlyph::Box);
    assert_eq!(
        gl.invoke_by_name("app:nope".into()),
        BtnGlyph::Box,
        "漏网的轨值也不空白"
    );
    assert!(!gl.invoke_commands(BtnGlyph::Box).is_empty());
}
