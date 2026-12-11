//! Pixel conversion to tightly packed I420 (BT.601 limited range, what libwebrtc expects).
//!
//! Every converter takes explicit strides, handles odd widths/heights (chroma is
//! `(w + 1) / 2` x `(h + 1) / 2`, edge pixels are replicated when subsampling), and returns
//! `None` instead of panicking when the source is too short for the stated geometry.

#![cfg_attr(not(any(target_os = "linux", target_os = "windows")), allow(dead_code))]

use crate::I420Frame;

#[inline]
fn chroma_dims(width: usize, height: usize) -> (usize, usize) {
    (width.div_ceil(2), height.div_ceil(2))
}

/// Allocates a zero-timestamp packed I420 frame.
pub(crate) fn alloc_i420(width: u32, height: u32) -> I420Frame {
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = chroma_dims(w, h);
    I420Frame {
        width,
        height,
        y: vec![0; w * h],
        u: vec![128; cw * ch],
        v: vec![128; cw * ch],
        timestamp_us: 0,
    }
}

/// True when `rows` rows of `row_bytes` bytes at `stride` fit in `len` bytes.
#[inline]
fn fits(len: usize, stride: usize, row_bytes: usize, rows: usize) -> bool {
    if rows == 0 {
        return true;
    }
    stride >= row_bytes
        && stride
            .checked_mul(rows - 1)
            .and_then(|n| n.checked_add(row_bytes))
            .is_some_and(|need| need <= len)
}

fn copy_plane(src: &[u8], stride: usize, width: usize, rows: usize, dst: &mut [u8]) -> bool {
    if !fits(src.len(), stride, width, rows) || dst.len() < width * rows {
        return false;
    }
    for r in 0..rows {
        dst[r * width..(r + 1) * width].copy_from_slice(&src[r * stride..r * stride + width]);
    }
    true
}

fn valid_dims(width: u32, height: u32) -> bool {
    width > 0 && height > 0
}

/// Packed YUYV (YUY2) 4:2:2 to I420. `stride` is bytes per source row (>= `ceil(w/2) * 4`).
pub(crate) fn yuyv_to_i420(src: &[u8], stride: usize, width: u32, height: u32) -> Option<I420Frame> {
    if !valid_dims(width, height) {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = chroma_dims(w, h);
    let row_bytes = cw * 4;
    if !fits(src.len(), stride, row_bytes, h) {
        return None;
    }
    let mut f = alloc_i420(width, height);
    for row in 0..h {
        let s = &src[row * stride..row * stride + row_bytes];
        let d = &mut f.y[row * w..(row + 1) * w];
        for (x, out) in d.iter_mut().enumerate() {
            // Macropixel: Y0 U Y1 V
            *out = s[(x / 2) * 4 + (x & 1) * 2];
        }
    }
    for cy in 0..ch {
        let r0 = 2 * cy;
        let r1 = (r0 + 1).min(h - 1);
        let s0 = &src[r0 * stride..r0 * stride + row_bytes];
        let s1 = &src[r1 * stride..r1 * stride + row_bytes];
        let du = &mut f.u[cy * cw..(cy + 1) * cw];
        let dv = &mut f.v[cy * cw..(cy + 1) * cw];
        for cx in 0..cw {
            let i = cx * 4;
            du[cx] = ((s0[i + 1] as u16 + s1[i + 1] as u16 + 1) >> 1) as u8;
            dv[cx] = ((s0[i + 3] as u16 + s1[i + 3] as u16 + 1) >> 1) as u8;
        }
    }
    Some(f)
}

/// NV12 (Y plane + interleaved UV plane) to I420.
pub(crate) fn nv12_to_i420(
    y: &[u8],
    y_stride: usize,
    uv: &[u8],
    uv_stride: usize,
    width: u32,
    height: u32,
) -> Option<I420Frame> {
    if !valid_dims(width, height) {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = chroma_dims(w, h);
    if !fits(uv.len(), uv_stride, cw * 2, ch) {
        return None;
    }
    let mut f = alloc_i420(width, height);
    if !copy_plane(y, y_stride, w, h, &mut f.y) {
        return None;
    }
    for cy in 0..ch {
        let s = &uv[cy * uv_stride..cy * uv_stride + cw * 2];
        let du = &mut f.u[cy * cw..(cy + 1) * cw];
        let dv = &mut f.v[cy * cw..(cy + 1) * cw];
        for cx in 0..cw {
            du[cx] = s[cx * 2];
            dv[cx] = s[cx * 2 + 1];
        }
    }
    Some(f)
}

/// Planar I420 with arbitrary strides to tightly packed I420.
#[allow(clippy::too_many_arguments)]
pub(crate) fn i420_to_packed(
    y: &[u8],
    y_stride: usize,
    u: &[u8],
    u_stride: usize,
    v: &[u8],
    v_stride: usize,
    width: u32,
    height: u32,
) -> Option<I420Frame> {
    if !valid_dims(width, height) {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = chroma_dims(w, h);
    let mut f = alloc_i420(width, height);
    let ok = copy_plane(y, y_stride, w, h, &mut f.y)
        && copy_plane(u, u_stride, cw, ch, &mut f.u)
        && copy_plane(v, v_stride, cw, ch, &mut f.v);
    ok.then_some(f)
}

/// Contiguous planar I420 buffer (Y, then U, then V) with Y stride `y_stride` and chroma
/// stride `c_stride`, as produced by V4L2 `YU12` and MF `I420`/`IYUV`.
pub(crate) fn i420_contiguous_to_packed(
    data: &[u8],
    y_stride: usize,
    c_stride: usize,
    width: u32,
    height: u32,
) -> Option<I420Frame> {
    let h = height as usize;
    let ch = h.div_ceil(2);
    let u_off = y_stride.checked_mul(h)?;
    let v_off = u_off.checked_add(c_stride.checked_mul(ch)?)?;
    i420_to_packed(
        data,
        y_stride,
        data.get(u_off..)?,
        c_stride,
        data.get(v_off..)?,
        c_stride,
        width,
        height,
    )
}

/// Byte layout of an RGB source for [`rgb_to_i420`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RgbLayout {
    Rgb,
    Rgba,
}

impl RgbLayout {
    fn bpp(self) -> usize {
        match self {
            RgbLayout::Rgb => 3,
            RgbLayout::Rgba => 4,
        }
    }
}

// BT.601 limited range, same fixed-point coefficients as libyuv's RGBToY/U/V.
#[inline]
fn rgb_y(r: i32, g: i32, b: i32) -> u8 {
    ((66 * r + 129 * g + 25 * b + 0x1080) >> 8) as u8
}
#[inline]
fn rgb_u(r: i32, g: i32, b: i32) -> u8 {
    ((112 * b - 74 * g - 38 * r + 0x8080) >> 8) as u8
}
#[inline]
fn rgb_v(r: i32, g: i32, b: i32) -> u8 {
    ((112 * r - 94 * g - 18 * b + 0x8080) >> 8) as u8
}

/// RGB / RGBA (alpha ignored) to I420. Chroma is computed from the 2x2 block average.
pub(crate) fn rgb_to_i420(src: &[u8], stride: usize, layout: RgbLayout, width: u32, height: u32) -> Option<I420Frame> {
    if !valid_dims(width, height) {
        return None;
    }
    let (w, h) = (width as usize, height as usize);
    let (cw, ch) = chroma_dims(w, h);
    let bpp = layout.bpp();
    if !fits(src.len(), stride, w * bpp, h) {
        return None;
    }
    let px = |x: usize, y: usize| -> (i32, i32, i32) {
        let i = y * stride + x * bpp;
        (src[i] as i32, src[i + 1] as i32, src[i + 2] as i32)
    };
    let mut f = alloc_i420(width, height);
    for y in 0..h {
        let d = &mut f.y[y * w..(y + 1) * w];
        for (x, out) in d.iter_mut().enumerate() {
            let (r, g, b) = px(x, y);
            *out = rgb_y(r, g, b);
        }
    }
    for cy in 0..ch {
        let y0 = 2 * cy;
        let y1 = (y0 + 1).min(h - 1);
        for cx in 0..cw {
            let x0 = 2 * cx;
            let x1 = (x0 + 1).min(w - 1);
            let (mut r, mut g, mut b) = (0, 0, 0);
            for (xx, yy) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                let p = px(xx, yy);
                r += p.0;
                g += p.1;
                b += p.2;
            }
            let (r, g, b) = ((r + 2) >> 2, (g + 2) >> 2, (b + 2) >> 2);
            f.u[cy * cw + cx] = rgb_u(r, g, b);
            f.v[cy * cw + cx] = rgb_v(r, g, b);
        }
    }
    Some(f)
}

/// Decodes one MJPEG frame (baseline/progressive JPEG; UVC frames without DHT use the
/// standard Huffman tables) and converts it to I420.
pub(crate) fn mjpeg_to_i420(data: &[u8]) -> Result<I420Frame, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    use zune_jpeg::JpegDecoder;

    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGB)
        .set_strict_mode(false);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(data), options);
    let pixels = decoder.decode().map_err(|e| format!("MJPEG decode failed: {e:?}"))?;
    let info = decoder.info().ok_or_else(|| "MJPEG decode produced no header info".to_string())?;
    let (w, h) = (info.width as u32, info.height as u32);
    let layout = match decoder.output_colorspace() {
        Some(ColorSpace::RGBA) => RgbLayout::Rgba,
        Some(ColorSpace::RGB) | None => RgbLayout::Rgb,
        Some(other) => return Err(format!("MJPEG decoded to unexpected colorspace {other:?}")),
    };
    rgb_to_i420(&pixels, w as usize * layout.bpp(), layout, w, h)
        .ok_or_else(|| format!("MJPEG decode returned a short buffer for {w}x{h}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a YUYV image where Y = x + 10*y, U = 100 + cx + 10*y, V = 200 - cx - 10*y.
    fn make_yuyv(w: usize, h: usize, stride: usize) -> Vec<u8> {
        let cw = w.div_ceil(2);
        let mut buf = vec![0xEEu8; stride * h];
        for y in 0..h {
            for cx in 0..cw {
                let i = y * stride + cx * 4;
                buf[i] = (2 * cx + 10 * y) as u8;
                buf[i + 1] = (100 + cx + 10 * y) as u8;
                buf[i + 2] = (2 * cx + 1 + 10 * y) as u8;
                buf[i + 3] = (200 - cx - 10 * y) as u8;
            }
        }
        buf
    }

    #[test]
    fn yuyv_even_and_odd() {
        for &(w, h) in &[(4usize, 2usize), (5, 3), (1, 1), (3, 4)] {
            let stride = w.div_ceil(2) * 4 + 8; // padded rows
            let src = make_yuyv(w, h, stride);
            let f = yuyv_to_i420(&src, stride, w as u32, h as u32).expect("convert");
            let (cw, ch) = chroma_dims(w, h);
            assert_eq!(f.y.len(), w * h);
            assert_eq!(f.u.len(), cw * ch);
            assert_eq!(f.v.len(), cw * ch);
            for y in 0..h {
                for x in 0..w {
                    assert_eq!(f.y[y * w + x], (x + 10 * y) as u8, "Y at {x},{y} for {w}x{h}");
                }
            }
            for cy in 0..ch {
                let r0 = 2 * cy;
                let r1 = (r0 + 1).min(h - 1);
                for cx in 0..cw {
                    let u0 = 100 + cx + 10 * r0;
                    let u1 = 100 + cx + 10 * r1;
                    assert_eq!(f.u[cy * cw + cx] as usize, (u0 + u1).div_ceil(2));
                    let v0 = 200 - cx - 10 * r0;
                    let v1 = 200 - cx - 10 * r1;
                    assert_eq!(f.v[cy * cw + cx] as usize, (v0 + v1).div_ceil(2));
                }
            }
        }
    }

    #[test]
    fn yuyv_rejects_short_input() {
        assert!(yuyv_to_i420(&[0; 7], 4, 2, 2).is_none());
        assert!(yuyv_to_i420(&[0; 8], 2, 2, 2).is_none()); // stride < row bytes
        assert!(yuyv_to_i420(&[0; 8], 4, 0, 2).is_none());
    }

    #[test]
    fn nv12_odd() {
        let (w, h) = (5usize, 3usize);
        let (cw, ch) = chroma_dims(w, h);
        let ys = 8;
        let uvs = 8;
        let mut yp = vec![0u8; ys * h];
        for y in 0..h {
            for x in 0..w {
                yp[y * ys + x] = (x + 10 * y) as u8;
            }
        }
        let mut uvp = vec![0u8; uvs * ch];
        for cy in 0..ch {
            for cx in 0..cw {
                uvp[cy * uvs + cx * 2] = (50 + cx + 10 * cy) as u8;
                uvp[cy * uvs + cx * 2 + 1] = (150 + cx + 10 * cy) as u8;
            }
        }
        let f = nv12_to_i420(&yp, ys, &uvp, uvs, w as u32, h as u32).unwrap();
        for y in 0..h {
            for x in 0..w {
                assert_eq!(f.y[y * w + x], (x + 10 * y) as u8);
            }
        }
        for cy in 0..ch {
            for cx in 0..cw {
                assert_eq!(f.u[cy * cw + cx], (50 + cx + 10 * cy) as u8);
                assert_eq!(f.v[cy * cw + cx], (150 + cx + 10 * cy) as u8);
            }
        }
        // Last UV row lacks one byte.
        assert!(nv12_to_i420(&yp, ys, &uvp[..uvs + cw * 2 - 1], uvs, w as u32, h as u32).is_none());
    }

    #[test]
    fn i420_strided_to_packed_odd() {
        let (w, h) = (3usize, 5usize);
        let (cw, ch) = chroma_dims(w, h);
        let (ys, cs) = (4usize, 4usize);
        let mut buf = vec![0xAAu8; ys * h + 2 * cs * ch];
        for y in 0..h {
            for x in 0..w {
                buf[y * ys + x] = (x + 10 * y) as u8;
            }
        }
        let u_off = ys * h;
        let v_off = u_off + cs * ch;
        for cy in 0..ch {
            for cx in 0..cw {
                buf[u_off + cy * cs + cx] = (60 + cx + 10 * cy) as u8;
                buf[v_off + cy * cs + cx] = (160 + cx + 10 * cy) as u8;
            }
        }
        let f = i420_contiguous_to_packed(&buf, ys, cs, w as u32, h as u32).unwrap();
        assert_eq!(f.y.len(), w * h);
        assert_eq!(f.u.len(), cw * ch);
        for y in 0..h {
            for x in 0..w {
                assert_eq!(f.y[y * w + x], (x + 10 * y) as u8);
            }
        }
        for cy in 0..ch {
            for cx in 0..cw {
                assert_eq!(f.u[cy * cw + cx], (60 + cx + 10 * cy) as u8);
                assert_eq!(f.v[cy * cw + cx], (160 + cx + 10 * cy) as u8);
            }
        }
        // The last V row needs only `cw` bytes, not a full stride...
        let tight = buf.len() - (cs - cw);
        assert!(i420_contiguous_to_packed(&buf[..tight], ys, cs, w as u32, h as u32).is_some());
        // ...but one byte less is too short.
        assert!(i420_contiguous_to_packed(&buf[..tight - 1], ys, cs, w as u32, h as u32).is_none());
    }

    #[test]
    fn rgb_reference_colors() {
        // (r, g, b) -> (y, u, v), BT.601 limited range.
        let cases = [
            ((0, 0, 0), (16, 128, 128)),
            ((255, 255, 255), (235, 128, 128)),
            ((255, 0, 0), (82, 90, 240)),
            ((0, 255, 0), (144, 54, 34)),
            ((0, 0, 255), (41, 240, 110)),
        ];
        for ((r, g, b), (ey, eu, ev)) in cases {
            for &(w, h) in &[(2usize, 2usize), (3, 3), (1, 1), (5, 2)] {
                for layout in [RgbLayout::Rgb, RgbLayout::Rgba] {
                    let bpp = layout.bpp();
                    let stride = w * bpp + 3;
                    let mut src = vec![0u8; stride * h];
                    for y in 0..h {
                        for x in 0..w {
                            let i = y * stride + x * bpp;
                            src[i] = r;
                            src[i + 1] = g;
                            src[i + 2] = b;
                            if bpp == 4 {
                                src[i + 3] = 7;
                            }
                        }
                    }
                    let f = rgb_to_i420(&src, stride, layout, w as u32, h as u32).unwrap();
                    let (cw, ch) = chroma_dims(w, h);
                    assert_eq!(f.u.len(), cw * ch);
                    assert!(f.y.iter().all(|&v| (v as i32 - ey).abs() <= 1), "Y {:?} vs {ey}", f.y);
                    assert!(f.u.iter().all(|&v| (v as i32 - eu).abs() <= 1), "U {:?} vs {eu}", f.u);
                    assert!(f.v.iter().all(|&v| (v as i32 - ev).abs() <= 1), "V {:?} vs {ev}", f.v);
                }
            }
        }
    }

    #[test]
    fn rgb_odd_edge_chroma_uses_edge_pixels() {
        // 3x1: last chroma sample covers only the last (white) pixel.
        let src = [0u8, 0, 0, 0, 0, 0, 255, 255, 255];
        let f = rgb_to_i420(&src, 9, RgbLayout::Rgb, 3, 1).unwrap();
        assert_eq!(f.y, vec![16, 16, 235]);
        assert_eq!(f.u, vec![128, 128]);
        assert_eq!(f.v, vec![128, 128]);
        assert!(rgb_to_i420(&src[..8], 9, RgbLayout::Rgb, 3, 1).is_none());
    }

    #[test]
    fn mjpeg_decodes_odd_sized_frame() {
        // 17x9 JPEG, 4:2:0, left half pure red (x < 8), right half pure blue.
        let data = include_bytes!("../testdata/red_blue_17x9.jpg");
        let f = mjpeg_to_i420(data).expect("decode");
        assert_eq!((f.width, f.height), (17, 9));
        assert_eq!(f.y.len(), 17 * 9);
        assert_eq!(f.u.len(), 9 * 5);
        assert_eq!(f.v.len(), 9 * 5);
        // Sample away from the colour edge to avoid JPEG ringing.
        let y_red = f.y[4 * 17 + 2] as i32;
        let y_blue = f.y[4 * 17 + 14] as i32;
        assert!((y_red - 82).abs() <= 6, "red Y {y_red}");
        assert!((y_blue - 41).abs() <= 6, "blue Y {y_blue}");
        let v_red = f.v[2 * 9 + 1] as i32;
        let u_blue = f.u[2 * 9 + 7] as i32;
        assert!(v_red > 220, "red V {v_red}");
        assert!(u_blue > 220, "blue U {u_blue}");
    }

    #[test]
    fn mjpeg_garbage_is_an_error() {
        assert!(mjpeg_to_i420(&[0xFF, 0xD8, 0x00, 0x01, 0x02]).is_err());
        assert!(mjpeg_to_i420(&[]).is_err());
    }
}
