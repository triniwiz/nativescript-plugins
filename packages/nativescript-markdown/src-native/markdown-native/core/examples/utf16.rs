use markdown_core::text::push_utf16;
use std::hint::black_box;
use std::time::Instant;

fn rs(dst: &mut String, units: &[u16]) {
    let v = unsafe { dst.as_mut_vec() };
    let old = v.len();
    v.reserve(units.len() * 3);
    unsafe {
        let out = std::slice::from_raw_parts_mut(v.as_mut_ptr().add(old), units.len() * 3);
        let n = encoding_rs::mem::convert_utf16_to_utf8(units, out);
        v.set_len(old + n);
    }
}

fn main() {
    let ascii = "The quick brown fox jumps over the lazy dog, `code` and **bold** text. ";
    let emoji = "Great question 🚀✅ — here's the plan 💡: ship it 🔥👍 ";
    let accents = "Café, naïve façade — über straße, déjà vu, señor ";
    let cjk = "中文文本测试，日本語のテキスト、한국어 텍스트 ";
    for (name, base) in [
        ("ascii", ascii),
        ("emoji", emoji),
        ("latin", accents),
        ("cjk", cjk),
    ] {
        for size in [8usize, 64, 512, 4096, 65536] {
            let mut s = String::new();
            while s.len() < size {
                s.push_str(base);
            }
            let s: String = s
                .chars()
                .scan(0, |n, c| {
                    *n += c.len_utf8();
                    (*n <= size.max(4)).then_some(c)
                })
                .collect();
            let units: Vec<u16> = s.encode_utf16().collect();
            let iters = (4_000_000 / size).max(200);
            let mut best = [f64::MAX; 2];
            for _ in 0..7 {
                for (k, f) in [push_utf16 as fn(&mut String, &[u16]), rs]
                    .iter()
                    .enumerate()
                {
                    let mut dst = String::with_capacity(size * 3 + 16);
                    let t = Instant::now();
                    for _ in 0..iters {
                        dst.clear();
                        f(&mut dst, black_box(&units));
                        black_box(&dst);
                    }
                    best[k] = best[k].min(t.elapsed().as_nanos() as f64 / iters as f64);
                }
            }
            println!(
                "{name:6} {size:6} B   ours {:9.1} ns   encoding_rs {:9.1} ns",
                best[0], best[1]
            );
        }
    }
}
