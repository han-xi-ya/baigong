//! 托盘图标:UI 资产(PNG 字节)→ bg-win32 要的 RGBA 像素。
//!
//! 分工(`tray.rs` 头注 + 档案 #32「回落 = 假成功」):
//! - **bg-win32 只吃已解码像素**,不知道 UI 资产布局,也不引 PNG 解码器;
//! - 资产路径单源在 ui-lib([`ui_lib::LOGO_PNG`],与 Slint 侧 `@image-url` 同一份文件);
//! - 解码与缩放在装配根 —— 这里同时知道 UI 与 bg-win32,正是 `traylink` 那一层的职责。
//!
//! 为什么缩放:托盘按 `SM_CXSMICON` 取图标(100% → 16、150% → 24、200% → 32)。直接挂
//! 128×128 的 HICON 会让 shell 自己做 8:1 缩小,描边与圆角会糊;给等尺寸像素则不缩放。
//! 缩放用**预乘 alpha 的盒式平均**:非预乘平均会把透明像素的 (0,0,0) 混进邻域,
//! 圆角/描边处出黑边(与 `tray.rs` 里 winit 蒙版错位同一族的可见缺陷)。
//!
//! 失败口径:解码/形状不合规一律 `Err` 上抛,由 `traylink::attach` 传给 `main`
//! (托盘起不来 + 记错),**不静默退回系统占位图** —— 那正是机主抱怨的「托盘没图标」。

use anyhow::{anyhow, bail, Context};
use bg_win32::tray::IconRgba;

/// 托盘图标:解码内嵌资产并缩到系统小图标边长。
pub fn tray_icon() -> anyhow::Result<IconRgba> {
    let (w, h, rgba) = decode_rgba8(ui_lib::LOGO_PNG)?;
    prepare(w, h, rgba, target_side())
}

/// 目标边长:系统小图标边长;读不到(0)时取 32(200% 档,shell 会自己往下缩)。
fn target_side() -> u32 {
    match bg_win32::metrics::small_icon_size() {
        0 => 32,
        n => n.clamp(16, 256),
    }
}

/// 形状闸 + 缩放 + 交 bg-win32 把关。
///
/// 非正方形直接拒:托盘图标按正方形取边长,拉伸会把品牌图形压扁,而"压扁的图标"
/// 比"没图标"更难被发现是缺陷。
fn prepare(w: u32, h: u32, rgba: Vec<u8>, side: u32) -> anyhow::Result<IconRgba> {
    if w != h {
        bail!("品牌资产必须为正方形(实测 {w}×{h});托盘图标按正方形取边长");
    }
    let (ow, oh, out) = if w == side {
        (w, h, rgba)
    } else {
        (side, side, downscale(&rgba, w, h, side, side))
    };
    IconRgba::new(ow, oh, out).map_err(|e| anyhow!("托盘图标像素不合规: {e}"))
}

/// PNG → 8 位 RGBA(行主序、自顶向下、**非预乘**;即 [`IconRgba`] 的约定)。
///
/// 通道形态统一在这里展开:RGB/灰度/灰度+alpha 都补成 RGBA,调色板与低位深交给
/// `EXPAND`/`ALPHA`/`STRIP_16` 变换 —— 资产换成别的 PNG 形态时不必改调用方,
/// 也不会因为"只认 RGBA"而把托盘整个搞掉。
fn decode_rgba8(png: &[u8]) -> anyhow::Result<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::ALPHA | png::Transformations::STRIP_16,
    );
    let mut reader = decoder.read_info().context("PNG 头解析失败")?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| anyhow!("PNG 输出缓冲尺寸不可知"))?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).context("PNG 帧解码失败")?;
    let (color, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        bail!("PNG 位深须为 8 位(实测 {depth:?})");
    }
    let data = &buf[..info.buffer_size()];
    let (w, h) = (info.width, info.height);
    let px = (w as usize)
        .checked_mul(h as usize)
        .ok_or_else(|| anyhow!("PNG 尺寸溢出: {w}×{h}"))?;

    let channels = match color {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        // 调色板已被 EXPAND 展开;走到这里说明变换没生效,不许猜。
        other => bail!("PNG 色彩形态未展开: {other:?}"),
    };
    if data.len() != px * channels {
        bail!(
            "PNG 解码长度与尺寸不符: {} 字节 vs {w}×{h}×{channels}",
            data.len()
        );
    }

    let mut out = Vec::with_capacity(px * 4);
    for i in 0..px {
        let s = &data[i * channels..(i + 1) * channels];
        match channels {
            4 => out.extend_from_slice(s),
            3 => out.extend_from_slice(&[s[0], s[1], s[2], 255]),
            2 => out.extend_from_slice(&[s[0], s[0], s[0], s[1]]),
            _ => out.extend_from_slice(&[s[0], s[0], s[0], 255]),
        }
    }
    Ok((w, h, out))
}

/// 预乘 alpha 盒式平均缩放(缩小与放大同一条路径;放大时每目标像素取到的源窗口
/// 至少 1 像素,等价最近邻)。
///
/// 每一目标像素 = 源窗口内 `(r·a, g·a, b·a, a)` 的和;输出 alpha = `Σa / 像素数`,
/// 输出颜色 = `Σ(r·a) / Σa`。全透明窗口(`Σa = 0`)直接留 0,不除零、不编颜色。
fn downscale(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
    let mut out = vec![0u8; dw * dh * 4];
    for dy in 0..dh {
        let y0 = dy * sh / dh;
        let y1 = ((dy + 1) * sh).div_ceil(dh).clamp(y0 + 1, sh);
        for dx in 0..dw {
            let x0 = dx * sw / dw;
            let x1 = ((dx + 1) * sw).div_ceil(dw).clamp(x0 + 1, sw);
            let (mut sr, mut sg, mut sb, mut sa, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * sw + x) * 4;
                    let a = src[i + 3] as u64;
                    sr += src[i] as u64 * a;
                    sg += src[i + 1] as u64 * a;
                    sb += src[i + 2] as u64 * a;
                    sa += a;
                    n += 1;
                }
            }
            if sa == 0 {
                continue; // 全透明:输出已是 (0,0,0,0)
            }
            let o = (dy * dw + dx) * 4;
            out[o] = ((sr + sa / 2) / sa) as u8;
            out[o + 1] = ((sg + sa / 2) / sa) as u8;
            out[o + 2] = ((sb + sa / 2) / sa) as u8;
            out[o + 3] = ((sa + n / 2) / n) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 内嵌资产必须真的能解码成正方形 RGBA,且**有像素**(不是全透明)。
    /// 这条钉住"资产换形态/损坏"会在闸里红,而不是等到机主发现托盘又没图标。
    #[test]
    fn embedded_logo_decodes_to_square_rgba_with_pixels() {
        let (w, h, rgba) = decode_rgba8(ui_lib::LOGO_PNG).expect("内嵌 logo 必须可解码");
        assert!(w > 0 && w == h, "资产必须正方形,实测 {w}×{h}");
        assert_eq!(rgba.len(), (w as usize) * (h as usize) * 4);
        assert!(
            rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
            "解码结果全透明:资产不是可视图标"
        );
    }

    /// 交给 bg-win32 的像素必须正好是系统小图标边长(shell 不必再缩放)。
    #[test]
    fn tray_icon_lands_on_the_system_small_icon_side() {
        let icon = tray_icon().expect("托盘图标必须造得出来");
        let side = target_side();
        assert_eq!((icon.width, icon.height), (side, side));
        assert_eq!(icon.rgba.len(), (side as usize) * (side as usize) * 4);
    }

    /// 预乘平均:透明像素的 (0,0,0) 不得把邻域颜色拉暗。
    /// 非预乘平均会给出 (63,0,0,64) —— 圆角/描边处的黑边就是这么来的。
    #[test]
    fn downscale_averages_premultiplied_alpha() {
        let src = vec![
            255, 0, 0, 255, // 不透明红
            0, 0, 0, 0, // 全透明
            0, 0, 0, 0, //
            0, 0, 0, 0, //
        ];
        let out = downscale(&src, 2, 2, 1, 1);
        // 4 像素里 1 个不透明 ⇒ alpha = 255/4 ≈ 64;颜色仍是纯红(预乘除回 Σa,不是除像素数)
        assert_eq!(out, vec![255, 0, 0, 64]);
    }

    #[test]
    fn downscale_keeps_transparent_block_transparent() {
        let out = downscale(&[0u8; 4 * 4 * 4], 4, 4, 2, 2);
        assert_eq!(out, vec![0u8; 2 * 2 * 4]);
    }

    /// 非正方形资产:拒,别拉伸。
    #[test]
    fn prepare_rejects_non_square_assets() {
        let err = prepare(4, 2, vec![0u8; 4 * 2 * 4], 16).expect_err("非正方形必须拒");
        assert!(err.to_string().contains("正方形"), "报错要说清原因: {err}");
    }

    /// 无 alpha 的 PNG(资产换成 RGB 形态)也要能展开成 RGBA,不把托盘搞掉。
    #[test]
    fn decode_expands_rgb_without_alpha() {
        let mut png_bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut png_bytes, 2, 1);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("写 PNG 头");
            w.write_image_data(&[10, 20, 30, 40, 50, 60])
                .expect("写 PNG 数据");
        }
        let (w, h, rgba) = decode_rgba8(&png_bytes).expect("RGB PNG 必须可解码");
        assert_eq!((w, h), (2, 1));
        assert_eq!(
            rgba,
            vec![10, 20, 30, 255, 40, 50, 60, 255],
            "缺 alpha 必须补 255(不透明),不是补 0"
        );
    }
}
