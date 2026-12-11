//! Video views: a GtkPicture on Linux, a XAML SurfaceImageSource on Windows/Xbox.

#[cfg(target_os = "linux")]
pub mod gtk;
#[cfg(target_os = "windows")]
pub mod xaml;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectFit {
    #[default]
    Contain,
    Cover,
    Fill,
}

impl ObjectFit {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "contain" => Self::Contain,
            "cover" => Self::Cover,
            "fill" => Self::Fill,
            _ => return None,
        })
    }
}

pub fn parse_pointer_key(key: &str) -> Option<usize> {
    let key = key.trim();
    let address = match key.strip_prefix("0x").or_else(|| key.strip_prefix("0X")) {
        Some(hex) => usize::from_str_radix(hex, 16).ok(),
        None => key.parse().ok(),
    }?;
    (address != 0).then_some(address)
}

pub fn copy_rgba(src: &[u8], width: u32, height: u32, mirror: bool, to_bgra: bool, dst: &mut Vec<u8>) {
    let (w, h) = (width as usize, height as usize);
    let len = w * h * 4;
    debug_assert!(src.len() >= len);
    dst.resize(len, 0);
    if !mirror && !to_bgra {
        dst.copy_from_slice(&src[..len]);
        return;
    }
    for y in 0..h {
        let row = &src[y * w * 4..(y + 1) * w * 4];
        let out = &mut dst[y * w * 4..(y + 1) * w * 4];
        for x in 0..w {
            let sx = if mirror { w - 1 - x } else { x };
            let p = &row[sx * 4..sx * 4 + 4];
            let o = &mut out[x * 4..x * 4 + 4];
            if to_bgra {
                o.copy_from_slice(&[p[2], p[1], p[0], p[3]]);
            } else {
                o.copy_from_slice(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_keys() {
        assert_eq!(parse_pointer_key("0x10"), Some(16));
        assert_eq!(parse_pointer_key(" 4096 "), Some(4096));
        assert_eq!(parse_pointer_key("0"), None);
        assert_eq!(parse_pointer_key("nope"), None);
    }

    #[test]
    fn object_fit() {
        assert_eq!(ObjectFit::parse("cover"), Some(ObjectFit::Cover));
        assert_eq!(ObjectFit::parse("scale-down"), None);
    }

    #[test]
    fn copy_mirror_and_swizzle() {
        // 2x1: red, blue.
        let src = [255, 0, 0, 255, 0, 0, 255, 255];
        let mut dst = Vec::new();
        copy_rgba(&src, 2, 1, false, false, &mut dst);
        assert_eq!(dst, src);
        copy_rgba(&src, 2, 1, true, false, &mut dst);
        assert_eq!(dst, [0, 0, 255, 255, 255, 0, 0, 255]);
        copy_rgba(&src, 2, 1, false, true, &mut dst);
        assert_eq!(dst, [0, 0, 255, 255, 255, 0, 0, 255]);
        copy_rgba(&src, 2, 1, true, true, &mut dst);
        assert_eq!(dst, [255, 0, 0, 255, 0, 0, 255, 255]);
    }
}
