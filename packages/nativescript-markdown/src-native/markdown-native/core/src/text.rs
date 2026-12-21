pub fn push_utf8(dst: &mut String, b: &[u8]) {
    match std::str::from_utf8(b) {
        Ok(s) => dst.push_str(s),
        Err(_) => dst.push_str(&String::from_utf8_lossy(b)),
    }
}

/// Short ASCII gaps between non-ASCII units are cheaper copied one by one than narrowed.
const GAP: usize = 8;

/// Lone surrogates become U+FFFD.
pub fn push_utf16(dst: &mut String, units: &[u16]) {
    let v = unsafe { dst.as_mut_vec() };
    v.reserve(units.len() * 3);
    let n = units.len();
    let mut i = 0;
    unsafe {
        let src = units.as_ptr();
        let base = v.as_mut_ptr().add(v.len());
        let mut out = base;
        while i < n {
            if n - i < 16 {
                while i < n {
                    encode(src, &mut i, n, &mut out);
                }
                break;
            }
            let k = narrow_ascii(src.add(i), out, n - i);
            i += k;
            out = out.add(k);
            loop {
                while i < n && *src.add(i) >= 0x80 {
                    encode(src, &mut i, n, &mut out);
                }
                let stop = (i + GAP).min(n);
                while i < stop && *src.add(i) < 0x80 {
                    *out = *src.add(i) as u8;
                    out = out.add(1);
                    i += 1;
                }
                if i == n || *src.add(i) < 0x80 {
                    break;
                }
            }
        }
        let len = v.len() + out.offset_from(base) as usize;
        v.set_len(len);
    }
}

#[inline(always)]
unsafe fn encode(src: *const u16, i: &mut usize, n: usize, out: &mut *mut u8) {
    unsafe {
        let o = *out;
        let u = *src.add(*i) as u32;
        *i += 1;
        if u < 0x80 {
            *o = u as u8;
            *out = o.add(1);
        } else if u < 0x800 {
            *o = 0xC0 | (u >> 6) as u8;
            *o.add(1) = 0x80 | (u & 0x3F) as u8;
            *out = o.add(2);
        } else if u & 0xF800 != 0xD800 {
            *o = 0xE0 | (u >> 12) as u8;
            *o.add(1) = 0x80 | ((u >> 6) & 0x3F) as u8;
            *o.add(2) = 0x80 | (u & 0x3F) as u8;
            *out = o.add(3);
        } else if u < 0xDC00 && *i < n && *src.add(*i) & 0xFC00 == 0xDC00 {
            let cp = 0x10000 + ((u - 0xD800) << 10) + (*src.add(*i) as u32 - 0xDC00);
            *i += 1;
            *o = 0xF0 | (cp >> 18) as u8;
            *o.add(1) = 0x80 | ((cp >> 12) & 0x3F) as u8;
            *o.add(2) = 0x80 | ((cp >> 6) & 0x3F) as u8;
            *o.add(3) = 0x80 | (cp & 0x3F) as u8;
            *out = o.add(4);
        } else {
            *o = 0xEF;
            *o.add(1) = 0xBF;
            *o.add(2) = 0xBD;
            *out = o.add(3);
        }
    }
}

/// Narrows the leading ASCII units while 16 or more remain; returns how many were written.
/// Whole 16-byte blocks are stored, so `out` needs room for 3 bytes per remaining unit.
#[inline(always)]
unsafe fn narrow_ascii(src: *const u16, out: *mut u8, n: usize) -> usize {
    let mut i = 0;
    unsafe {
        #[cfg(target_arch = "aarch64")]
        {
            use std::arch::aarch64::*;
            let max = vdupq_n_u16(0x7F);
            while i + 16 <= n {
                let a = vld1q_u16(src.add(i));
                let b = vld1q_u16(src.add(i + 8));
                vst1q_u8(out.add(i), vcombine_u8(vmovn_u16(a), vmovn_u16(b)));
                if vmaxvq_u16(vorrq_u16(a, b)) < 0x80 {
                    i += 16;
                    continue;
                }
                let high = vcombine_u8(vmovn_u16(vcgtq_u16(a, max)), vmovn_u16(vcgtq_u16(b, max)));
                let bits = vget_lane_u64(
                    vreinterpret_u64_u8(vshrn_n_u16(vreinterpretq_u16_u8(high), 4)),
                    0,
                );
                return i + (bits.trailing_zeros() / 4) as usize;
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            use std::arch::x86_64::*;
            let high = _mm_set1_epi16(0xFF80u16 as i16);
            let zero = _mm_setzero_si128();
            while i + 16 <= n {
                let a = _mm_loadu_si128(src.add(i) as *const __m128i);
                let b = _mm_loadu_si128(src.add(i + 8) as *const __m128i);
                _mm_storeu_si128(out.add(i) as *mut __m128i, _mm_packus_epi16(a, b));
                let ascii = _mm_movemask_epi8(_mm_packs_epi16(
                    _mm_cmpeq_epi16(_mm_and_si128(a, high), zero),
                    _mm_cmpeq_epi16(_mm_and_si128(b, high), zero),
                )) as u32;
                if ascii == 0xFFFF {
                    i += 16;
                    continue;
                }
                return i + (!ascii).trailing_zeros() as usize;
            }
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        while i + 16 <= n {
            let u = *src.add(i);
            if u >= 0x80 {
                break;
            }
            *out.add(i) = u as u8;
            i += 1;
        }
    }
    i
}

/// Appends `s` as UTF-16LE; returns whether it was all ASCII.
pub fn push_utf16le(out: &mut Vec<u8>, s: &str) -> bool {
    let b = s.as_bytes();
    let n = b.len();
    out.reserve(n * 2);
    let mut ascii = true;
    let mut i = 0;
    unsafe {
        let src = b.as_ptr();
        let base = out.as_mut_ptr().add(out.len());
        let mut w = base;
        while i < n {
            let k = widen_ascii(src.add(i), w, n - i);
            i += k;
            w = w.add(k * 2);
            let stop = (i + 16).min(n);
            while i < stop {
                let c = *src.add(i) as u32;
                let (cp, len) = if c < 0x80 {
                    (c, 1)
                } else if c < 0xE0 {
                    (((c & 0x1F) << 6) | (*src.add(i + 1) as u32 & 0x3F), 2)
                } else if c < 0xF0 {
                    (
                        ((c & 0x0F) << 12)
                            | ((*src.add(i + 1) as u32 & 0x3F) << 6)
                            | (*src.add(i + 2) as u32 & 0x3F),
                        3,
                    )
                } else {
                    (
                        ((c & 0x07) << 18)
                            | ((*src.add(i + 1) as u32 & 0x3F) << 12)
                            | ((*src.add(i + 2) as u32 & 0x3F) << 6)
                            | (*src.add(i + 3) as u32 & 0x3F),
                        4,
                    )
                };
                i += len;
                if cp < 0x10000 {
                    ascii &= cp < 0x80;
                    (w as *mut [u8; 2]).write_unaligned((cp as u16).to_le_bytes());
                    w = w.add(2);
                } else {
                    ascii = false;
                    let v = cp - 0x10000;
                    (w as *mut [u8; 2]).write_unaligned((0xD800 | (v >> 10) as u16).to_le_bytes());
                    (w.add(2) as *mut [u8; 2])
                        .write_unaligned((0xDC00 | (v & 0x3FF) as u16).to_le_bytes());
                    w = w.add(4);
                }
            }
        }
        let len = out.len() + w.offset_from(base) as usize;
        out.set_len(len);
    }
    ascii
}

/// UTF-16 length of valid UTF-8.
pub fn utf16_len(b: &[u8]) -> usize {
    let unit = |c: u8| ((c as i8) >= -0x40) as u8 + (c >= 0xF0) as u8;
    let mut chunks = b.chunks_exact(64);
    let mut n = 0usize;
    for chunk in &mut chunks {
        let mut acc = 0u8;
        for &c in chunk {
            acc += unit(c);
        }
        n += acc as usize;
    }
    n + chunks
        .remainder()
        .iter()
        .map(|&c| unit(c) as usize)
        .sum::<usize>()
}

/// Widens leading 16-byte ASCII blocks to UTF-16LE; returns how many bytes were consumed.
#[inline(always)]
unsafe fn widen_ascii(src: *const u8, out: *mut u8, n: usize) -> usize {
    let mut i = 0;
    unsafe {
        #[cfg(target_arch = "aarch64")]
        {
            use std::arch::aarch64::*;
            let zero = vdupq_n_u8(0);
            while i + 16 <= n {
                let a = vld1q_u8(src.add(i));
                if vmaxvq_u8(a) >= 0x80 {
                    break;
                }
                vst2q_u8(out.add(i * 2), uint8x16x2_t(a, zero));
                i += 16;
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            use std::arch::x86_64::*;
            let zero = _mm_setzero_si128();
            while i + 16 <= n {
                let a = _mm_loadu_si128(src.add(i) as *const __m128i);
                if _mm_movemask_epi8(a) != 0 {
                    break;
                }
                _mm_storeu_si128(out.add(i * 2) as *mut __m128i, _mm_unpacklo_epi8(a, zero));
                _mm_storeu_si128(
                    out.add(i * 2 + 16) as *mut __m128i,
                    _mm_unpackhi_epi8(a, zero),
                );
                i += 16;
            }
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        while i + 16 <= n {
            let chunk = &*(src.add(i) as *const [u8; 16]);
            if chunk.iter().fold(0u8, |a, &c| a | c) >= 0x80 {
                break;
            }
            for k in 0..16 {
                *out.add((i + k) * 2) = chunk[k];
                *out.add((i + k) * 2 + 1) = 0;
            }
            i += 16;
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_roundtrip() {
        for s in [
            "",
            "abc",
            "abcdefghi🚀",
            "🚀abcdefgh",
            "é ü 中文 🙂🙂 x",
            "a\u{FFFD}b",
            &"x".repeat(70),
            &format!("{}é{}", "a".repeat(40), "b".repeat(40)),
        ] {
            let units: Vec<u16> = s.encode_utf16().collect();
            let mut out = String::new();
            push_utf16(&mut out, &units);
            assert_eq!(out, s);
        }
        let mut out = String::new();
        push_utf16(&mut out, &[0x61, 0xD800, 0x62]);
        assert_eq!(out, "a\u{FFFD}b");
    }

    #[test]
    fn utf16_matches_std() {
        let mut x = 0x2545F4914F6CDD1Du64;
        for (len, spread) in (0..300).flat_map(|n| [(n, 8), (n, 64)]) {
            let units: Vec<u16> = (0..len)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    match x % spread {
                        0 => 0xD800 + (x >> 8) as u16 % 0x800,
                        1 => 0x80 + (x >> 8) as u16 % 0x780,
                        2 => 0x800 + (x >> 8) as u16 % 0xD000,
                        _ => (x >> 8) as u16 % 0x80,
                    }
                })
                .collect();
            let mut out = String::from("p");
            push_utf16(&mut out, &units);
            assert_eq!(out, format!("p{}", String::from_utf16_lossy(&units)));
        }
    }

    #[test]
    fn utf16le_matches_std() {
        let mut x = 0x9E3779B97F4A7C15u64;
        let pieces = ["a", "bc ", "é", "中", "🚀", "**", "\n", "0123456789abcdef"];
        for len in 0..400 {
            let mut s = String::new();
            for _ in 0..len {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                s.push_str(pieces[(x % pieces.len() as u64) as usize]);
            }
            let mut out = vec![7u8];
            let ascii = push_utf16le(&mut out, &s);
            let want: Vec<u8> = std::iter::once(7u8)
                .chain(s.encode_utf16().flat_map(|u| u.to_le_bytes()))
                .collect();
            assert_eq!(out, want);
            assert_eq!(ascii, s.is_ascii());
            assert_eq!(utf16_len(s.as_bytes()), s.encode_utf16().count());
        }
    }

    #[test]
    fn utf8_lossy() {
        let mut out = String::from("x");
        push_utf8(&mut out, b"a\xFFb");
        assert_eq!(out, "xa\u{FFFD}b");
    }
}
