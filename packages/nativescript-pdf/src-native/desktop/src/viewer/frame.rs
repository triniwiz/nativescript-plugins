use super::tiles::{Cache, Key};

/// Device pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl IRect {
    pub fn from_edges(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        let (l, t, r, b) = (left.round() as i32, top.round() as i32, right.round() as i32, bottom.round() as i32);
        Self { x: l, y: t, w: (r - l).max(0), h: (b - t).max(0) }
    }

    pub fn intersects(&self, w: i32, h: i32) -> bool {
        self.w > 0 && self.h > 0 && self.x < w && self.y < h && self.x + self.w > 0 && self.y + self.h > 0
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    /// 0xAARRGGBB, not premultiplied.
    Fill { rect: IRect, color: u32 },
    /// The cached image for `key`, stretched to `rect`.
    Image { rect: IRect, key: Key },
}

/// Software compositor for hosts that present a CPU buffer (Windows SurfaceImageSource, tests).
#[derive(Default)]
pub struct Compositor {
    columns: Vec<u32>,
}

impl Compositor {
    /// Draws `ops` into `target` (BGRA, `width * 4` stride) after clearing it to `background`.
    pub fn compose(&mut self, ops: &[Op], tiles: &Cache, previews: &Cache, target: &mut [u8], width: u32, height: u32, background: u32) {
        let (w, h) = (width as i32, height as i32);
        if target.len() < (width * height * 4) as usize {
            return;
        }
        fill(target, w, h, IRect { x: 0, y: 0, w, h }, background | 0xFF00_0000);
        for op in ops {
            match *op {
                Op::Fill { rect, color } => {
                    if rect.intersects(w, h) {
                        fill(target, w, h, rect, color);
                    }
                }
                Op::Image { rect, key } => {
                    if !rect.intersects(w, h) {
                        continue;
                    }
                    let cache = if key.is_preview() { previews } else { tiles };
                    let Some(image) = cache.get(&key) else { continue };
                    let Some(pixels) = image.pixels.as_deref() else { continue };
                    self.blit(target, w, h, rect, pixels, image.width as i32, image.height as i32);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn blit(&mut self, target: &mut [u8], tw: i32, th: i32, dst: IRect, src: &[u8], sw: i32, sh: i32) {
        let x0 = dst.x.max(0);
        let y0 = dst.y.max(0);
        let x1 = (dst.x + dst.w).min(tw);
        let y1 = (dst.y + dst.h).min(th);
        if x0 >= x1 || y0 >= y1 || sw <= 0 || sh <= 0 {
            return;
        }
        let row_bytes = (x1 - x0) as usize * 4;
        if dst.w == sw && dst.h == sh {
            for y in y0..y1 {
                let sy = (y - dst.y) as usize;
                let s = (sy * sw as usize + (x0 - dst.x) as usize) * 4;
                let d = (y as usize * tw as usize + x0 as usize) * 4;
                target[d..d + row_bytes].copy_from_slice(&src[s..s + row_bytes]);
            }
            return;
        }
        self.columns.clear();
        for x in x0..x1 {
            let sx = (((x - dst.x) as i64 * sw as i64) / dst.w as i64).clamp(0, sw as i64 - 1);
            self.columns.push(sx as u32 * 4);
        }
        for y in y0..y1 {
            let sy = (((y - dst.y) as i64 * sh as i64) / dst.h as i64).clamp(0, sh as i64 - 1) as usize;
            let src_row = &src[sy * sw as usize * 4..(sy + 1) * sw as usize * 4];
            let d = (y as usize * tw as usize + x0 as usize) * 4;
            let out = &mut target[d..d + row_bytes];
            for (o, &sx) in out.chunks_exact_mut(4).zip(self.columns.iter()) {
                let sx = sx as usize;
                o.copy_from_slice(&src_row[sx..sx + 4]);
            }
        }
    }
}

fn fill(target: &mut [u8], tw: i32, th: i32, rect: IRect, color: u32) {
    let x0 = rect.x.max(0);
    let y0 = rect.y.max(0);
    let x1 = (rect.x + rect.w).min(tw);
    let y1 = (rect.y + rect.h).min(th);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let a = color >> 24;
    let (r, g, b) = ((color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF);
    for y in y0..y1 {
        let d = (y as usize * tw as usize + x0 as usize) * 4;
        let row = &mut target[d..d + (x1 - x0) as usize * 4];
        if a == 255 {
            for px in row.chunks_exact_mut(4) {
                px.copy_from_slice(&[b as u8, g as u8, r as u8, 255]);
            }
        } else if a > 0 {
            let inv = 255 - a;
            for px in row.chunks_exact_mut(4) {
                px[0] = ((b * a + px[0] as u32 * inv + 127) / 255) as u8;
                px[1] = ((g * a + px[1] as u32 * inv + 127) / 255) as u8;
                px[2] = ((r * a + px[2] as u32 * inv + 127) / 255) as u8;
                px[3] = 255;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_and_blend() {
        let mut target = vec![0u8; 4 * 4 * 4];
        let cache = Cache::new(1 << 20);
        let ops = [
            Op::Fill { rect: IRect { x: 1, y: 1, w: 2, h: 2 }, color: 0xFFFF0000 },
            Op::Fill { rect: IRect { x: 2, y: 2, w: 5, h: 5 }, color: 0x800000FF },
        ];
        Compositor::default().compose(&ops, &cache, &Cache::new(0), &mut target, 4, 4, 0xFFFFFFFF);
        let px = |x: usize, y: usize| &target[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        assert_eq!(px(0, 0), [255, 255, 255, 255]);
        assert_eq!(px(1, 1), [0, 0, 255, 255]);
        assert_eq!(px(2, 2)[0], 128);
        assert_eq!(px(3, 3), [255, 127, 127, 255]);
    }

    #[test]
    fn scaled_blit() {
        let mut cache = Cache::new(1 << 20);
        let key = Key::preview(0);
        cache.insert(key, 2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]);
        let mut target = vec![0u8; 4 * 1 * 4];
        let ops = [Op::Image { rect: IRect { x: 0, y: 0, w: 4, h: 1 }, key }];
        Compositor::default().compose(&ops, &Cache::new(0), &cache, &mut target, 4, 1, 0);
        assert_eq!(target, [1, 2, 3, 255, 1, 2, 3, 255, 4, 5, 6, 255, 4, 5, 6, 255]);
    }
}
