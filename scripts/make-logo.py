#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""百工 logo 生成器 —— 纯几何路径,零字体依赖(机主 2026-12-04 纪律:图标不许靠系统字体)。

几何来源:docs/brand/options/option-a.svg(榫卯)/ option-c.svg(百工环列),
但坐标一律重切到 **16 宫格**(1 格 = 画布的 1/16),理由:

  Slint 1.19 的 Window.icon 在 Windows 上会把图重采样到 64×scale_factor 物理像素
  (i-slint-backend-winit-1.19.1/winitwindowadapter.rs:2149-2154
   icon_to_winit(icon, LogicalSize(64,64) * sf)),再经 WM_SETICON 交给系统:
  set_window_icon → ICON_SMALL(标题栏),set_taskbar_icon → ICON_BIG(任务栏)
  (winit-0.30.13/src/platform_impl/windows/window.rs:886-909)。
  128 画布上「所有边都在 8 的整数倍」⇒ 128→64→(系统缩到)16 全链路整像素对齐,
  16px 标题栏实测尺寸不糊。实测(逐像素分类探针,混档像素=白笔画与青底糊在同一格):
  100%(64→16)与 200%(128→32)混档 0 个;125%/150%/175% 有 12~38 个 —— 那是
  1 宫格在 1.25/1.5/1.75 倍下本就落在半像素上,16 宫格设计无解,拓扑不丢。

底面取浅档品牌青 #0d8284 单色(不用渐变):实测渐变把上缘抬到 #31a8a6 一档,
而白笔画正好压在上缘 —— 横梁处「白 vs 底」从 4.62:1 掉到 **2.88:1,破图形级 3:1 下限**。
单色 #0d8284:浅底 chrome 4.15:1、深底 chrome 3.91:1、纯白 caption 4.62:1,
笔画白 vs 底面 4.62:1,两边都过 3:1,故一枚资产通吃深浅两档主题。
`--rim`(内描边高光)已试过:16px 完全不起作用,32~64px 呈「贴纸边」,默认关。

出图(仓库根执行,对照图进 target/ 不进仓库):
  python scripts/make-logo.py                      # 生成 ui/ui_lib/slint/assets/logo.png
  python scripts/make-logo.py --variant c          # 换方案 C(百工环列)
  python scripts/make-logo.py --top "#42b7b4" --out ui/ui_lib/slint/assets/logo-dark.png
"""

from __future__ import annotations

import argparse
import os
from PIL import Image, ImageDraw, ImageFont

SS = 8                      # 超采样倍率:1024 画布 → BOX 面积平均降到 128
CANVAS = 128                # 交付尺寸
M = CANVAS // 16            # 1 宫格 = 8 逻辑像素(== 16px 渲染下的 1 像素)
U = M * SS                  # 1 宫格在超采样画布上的像素数

# 品牌色(theme.slint:43-45;docs/brand/options/README.md:浅 #0d8284 / 深 #42b7b4)
TEAL_LIGHT = "#0d8284"
TEAL_DARK = "#42b7b4"
FG = "#ffffff"              # 强调白(反白前景)
CHROME = {"light": "#e9f5f5", "dark": "#0b181d"}    # Theme.chrome 浅/深
PANEL = {"light": "#ffffff", "dark": "#0e1c22"}     # Theme.panel 浅/深


def rect(mods):
    """宫格坐标 (x0,y0,x1,y1) → 超采样画布整数像素盒。"""
    return [mods[0] * U, mods[1] * U, mods[2] * U, mods[3] * U]


# 形体的「骨架」:宫格矩形清单。stroke 权重全为 2 格 ⇒ 16px 下 2px,不靠字体。
VARIANTS = {
    # A 榫卯:横梁(一)+ 下垂榫头 + 凵形卯框(左墙/右墙/底板),榫头入眼未到底,留装配缝。
    # 三处对原稿 docs/brand/options/option-a.svg 的改动,均由渲图判据驱动:
    #   1) 坐标重切到 16 宫格(原稿 256 网格落在 22/44/58… ⇒ 16px 下笔画边在半像素上);
    #   2) 横梁与卯框的缝由 2 格收到 1 格(渲出来「盖」与「框」像两件互不相干的物,
    #      16px 下更像「T 加 U」;收到 1 格后整幅读作一次装配动作,缝仍清晰:探针无混档像素);
    #   3) 笔画统一 2 格 = 16px 下 2px,榫头不加粗(4 格版本在 16px 更醒目,但榫头比墙厚一倍,
    #      「器物」的重量关系被打破,原稿的 2px 均匀笔画纪律保留)。
    "a": {
        "label": "A 榫卯",
        "shapes": [
            (2, 2, 14, 4),     # 横梁
            (7, 4, 9, 9),      # 榫头(2 格宽,入卯 4 格,距底板留 3 格缝)
            (2, 5, 4, 14),     # 卯·左墙(与横梁留 1 格装配缝)
            (12, 5, 14, 14),   # 卯·右墙
            (2, 12, 14, 14),   # 卯·底板
        ],
    },
    # C 百工环列:中心枢纽 + 四枚模块对角环列(一个工具台托管群工具)
    "c": {
        "label": "C 百工环列",
        "shapes": [
            (6, 6, 10, 10),      # 枢纽
            (1, 1, 4, 4), (12, 1, 15, 4),
            (1, 12, 4, 15), (12, 12, 15, 15),
        ],
    },
}


def hex2rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def lin(c):
    c /= 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def luminance(rgb):
    r, g, b = (lin(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b):
    la, lb = luminance(hex2rgb(a) if isinstance(a, str) else a), \
             luminance(hex2rgb(b) if isinstance(b, str) else b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


def tile_mask(size, corner_mods):
    """圆角方形底(L 模式 alpha);size = 超采样画布边长,corner_mods = 圆角(宫格)。"""
    m = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(m)
    d.rounded_rectangle([0, 0, size - 1, size - 1], radius=corner_mods * U, fill=255)
    return m


def vertical_gradient(size, top, bottom):
    w, h = size
    ramp = Image.new("RGB", (1, h))
    t, b = hex2rgb(top), hex2rgb(bottom)
    px = ramp.load()
    for y in range(h):
        k = y / (h - 1) if h > 1 else 0
        px[0, y] = tuple(round(t[i] + (b[i] - t[i]) * k) for i in range(3))
    return ramp.resize((w, h), Image.NEAREST)


def build_logo(args) -> Image.Image:
    """返回超采样 RGBA,再交给 shrink 做整幅 BOX 平均。"""
    size = CANVAS * SS
    v = VARIANTS[args.variant]
    edge = args.tile_margin * U
    box = [edge, edge, size - 1 - edge, size - 1 - edge]
    corner = args.corner * U

    tile = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    base = vertical_gradient((size, size), args.top, args.bottom)
    tile.paste(base, (0, 0), tile_mask(size, args.corner))

    d = ImageDraw.Draw(tile)
    # 内描边高光:只在 ≥32px 显形,给深底一道分离边;浅底近乎隐形(不伤对比度)
    if args.rim > 0:
        rim_a = int(round(255 * args.rim))
        d.rounded_rectangle(box, radius=corner,
                            outline=(255, 255, 255, rim_a), width=U // 4)

    r = args.bar_radius * U
    for s in v["shapes"]:
        b = rect(s)
        if r > 0:
            d.rounded_rectangle(b, radius=r, fill=hex2rgb(FG) + (255,))
        else:
            d.rectangle(b, fill=hex2rgb(FG) + (255,))
    return tile


def shrink(img, w, filt=Image.BOX):
    """按目标显示宽度等比缩(画布是正方形,故等价于方形缩放)。"""
    return img.resize((w, w), filt)


def font(px):
    # Pillow 自带位图/内置 Aileron 字体:图注只是注记,与图标本体无关(本体零字体依赖)
    try:
        return ImageFont.load_default(size=px)
    except TypeError:
        return ImageFont.load_default()


def os_font(px):
    """标题栏模拟里的「百工」二字走系统雅黑 —— 那是 OS caption 文本,不是图标本体。"""
    for p in (os.path.join(os.environ.get("WINDIR", "C:\\Windows"), "Fonts", "msyh.ttc"),
              os.path.join(os.environ.get("WINDIR", "C:\\Windows"), "Fonts", "msyh.ttf")):
        if os.path.exists(p):
            return ImageFont.truetype(p, px)
    return font(px)


def proof_sheet(logo, args, path):
    """多尺寸对照:16/24/32/48/64/128 × 浅/深 chrome × (BOX 面积缩 / 双线性缩)。"""
    sizes = [16, 24, 32, 48, 64, 128]
    pad = 10
    cell_h = 128 + 44
    row_h = cell_h + 16
    W = pad * 2 + sum(max(s, 44) + pad for s in sizes)
    H = pad * 2 + row_h * 4 + 22
    sheet = Image.new("RGB", (W, H), "#f3f7f8")
    d = ImageDraw.Draw(sheet)

    # 注记用拉丁字符:Pillow 内置字体无 CJK,写成汉字会渲成豆腐块而误导判图
    # 两档缩放:BOX = 面积平均(理想),BILINEAR = 系统 caption 缩放常见近似
    bands = [("light chrome  /  BOX", CHROME["light"], "#5a6d73", False),
             ("light chrome  /  BILINEAR", CHROME["light"], "#5a6d73", True),
             ("dark chrome  /  BOX", CHROME["dark"], "#9aadb2", False),
             ("dark chrome  /  BILINEAR", CHROME["dark"], "#9aadb2", True)]
    y = pad
    for title, bg, fg, bilinear in bands:
        d.rectangle([pad, y, W - pad, y + row_h - 8], fill=bg)
        d.text((pad + 4, y + 2), title, fill=fg, font=font(11))
        x = pad + 6
        for s in sizes:
            im = shrink(logo, s, Image.BILINEAR if bilinear else Image.BOX).convert("RGBA")
            cell = Image.new("RGBA", (max(s, 44), cell_h - 24), (0, 0, 0, 0))
            ox = (cell.width - s) // 2
            cell.alpha_composite(im, (ox, 0))
            sheet.paste(cell, (x, y + 18), cell)
            d.text((x + ox - 8, y + 18 + cell_h - 38), str(s), fill=fg, font=font(11))
            x += max(s, 44) + pad
        y += row_h
    d.text((pad, H - pad - 12),
           f"variant {args.variant} · tile-margin {args.tile_margin} · corner {args.corner} · "
           f"rim {args.rim} · {args.top}→{args.bottom} · 画布 {CANVAS} 宫格 16",
           fill="#667980", font=font(11))
    sheet.save(path)
    return sheet


def titlebar_mock(logo, args, path):
    """标题栏实拍模拟:16px 图标 + 窗口标题字距(Windows caption ≈ 32px 高)。"""
    W, H = 360, 32 * 2
    out = Image.new("RGBA", (W * 2 + 24, H + 8), (0, 0, 0, 0))
    d = ImageDraw.Draw(out)
    for i, key in enumerate(["light", "dark"]):
        bg = CHROME[key]
        x0 = i * (W + 24)
        d.rectangle([x0, 4, x0 + W, 4 + H], fill=bg)
        icon = shrink(logo, 16, Image.BILINEAR).convert("RGBA")   # 系统按 16 物理/caption 取图
        out.alpha_composite(icon, (x0 + 12, 4 + (H - 16) // 2))
        d.text((x0 + 12 + 16 + 12, 4 + H // 2 - 12), "百工",
               fill="#14252c" if key == "light" else "#e8f2f3", font=os_font(13))
    out.save(path)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--variant", choices=sorted(VARIANTS), default="a")
    p.add_argument("--out", default="ui/ui_lib/slint/assets/logo.png")
    p.add_argument("--tile-margin", type=int, default=0, help="底面四周留白(宫格)")
    p.add_argument("--corner", type=int, default=3, help="底面圆角(宫格)")
    p.add_argument("--bar-radius", type=int, default=0, help="笔画圆角(宫格)")
    p.add_argument("--rim", type=float, default=0.0, help="内描边高光强度 0~1")
    p.add_argument("--top", default=TEAL_LIGHT, help="底面渐变顶色(单色时即底色)")
    p.add_argument("--bottom", default=None, help="底面渐变底色(缺省=顶色,纯平)")
    p.add_argument("--sheet-dir", default="target/logo")
    args = p.parse_args()
    if args.bottom is None:
        args.bottom = args.top

    os.makedirs(os.path.dirname(args.out) or ".", exist_ok=True)
    os.makedirs(args.sheet_dir, exist_ok=True)

    hi = shrink(build_logo(args), CANVAS, Image.BOX).convert("RGBA")
    hi.save(args.out)

    print(f"[write] {args.out}  {hi.size}")
    t, b = hex2rgb(args.top), hex2rgb(args.bottom)
    tile_mid = tuple(round((t[i] + b[i]) / 2) for i in range(3))
    for name, bg in [("light chrome", CHROME["light"]), ("dark chrome", CHROME["dark"]),
                     ("white caption", "#ffffff"), ("panel dark", PANEL["dark"])]:
        print(f"[contrast] 底面中位 vs {name}: {contrast(tile_mid, bg):.2f}:1 "
              f"(图形级下限 3:1) · 笔画白 vs 底面: "
              f"{contrast((255, 255, 255), tile_mid):.2f}:1")

    # 16/24px 结构探针:把交付图真缩到目标尺寸,逐像素归类(白笔画 W / 青底 T / 底面外 · / 混档 +)
    # 这是「16px 仍可辨」的客观判据:骨架拓扑若还在,缩糊就没发生
    for s in (16, 24):
        for bg in (CHROME["light"], CHROME["dark"]):
            print(f"[map {s}px on {bg}]")
            for line in pixel_map(hi, s, tile_mid, bg):
                print("  |" + line + "|")

    proof_sheet(hi, args, os.path.join(args.sheet_dir, "sheet.png"))
    titlebar_mock(hi, args, os.path.join(args.sheet_dir, "titlebar.png"))
    for s in (16, 24, 32, 48, 64):
        shrink(hi, s, Image.BOX).save(os.path.join(args.sheet_dir, f"logo-{s}.png"))
    print(f"[write] {args.sheet_dir}/sheet.png, titlebar.png, logo-{{16..64}}.png")


def pixel_map(logo, size, tile_rgb, bg_rgb):
    """面积平均缩到 size 后逐像素分类,返回 ASCII 行(空格=底面外,W=笔画,T=青底,+ = 混档)。"""
    small = shrink(logo, size, Image.BOX).convert("RGBA")
    base = Image.new("RGB", small.size, hex2rgb(bg_rgb) if isinstance(bg_rgb, str) else bg_rgb)
    base.paste(small, (0, 0), small)
    px = base.load()
    bg = hex2rgb(bg_rgb)
    refs = {"W": (255, 255, 255), "T": tuple(tile_rgb), ".": bg}
    out = []
    for y in range(size):
        line = ""
        for x in range(size):
            p = px[x, y]
            d = sorted((sum((p[i] - v[i]) ** 2 for i in range(3)), k) for k, v in refs.items())
            best, second = d[0], d[1]
            if best[1] == ".":
                line += " "                       # 底面之外(透出 chrome)
            elif second[0] - best[0] < 900 and {best[1], second[1]} == {"W", "T"}:
                line += "+"                       # 笔画与青底糊在同一像素
            else:
                line += best[1]
        out.append(line)
    return out


if __name__ == "__main__":
    main()
