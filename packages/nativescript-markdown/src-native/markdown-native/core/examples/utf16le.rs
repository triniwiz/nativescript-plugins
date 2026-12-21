use markdown_core::text::{push_utf16le, utf16_len};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    for (name, base) in [
        (
            "ascii",
            "The quick brown fox jumps over the lazy dog, code and bold text. ",
        ),
        (
            "emoji",
            "Great question 🚀✅ — here's the plan 💡: ship it 🔥👍 ",
        ),
        ("latin", "Café, naïve façade — über straße, déjà vu, señor "),
        ("cjk", "中文文本测试，日本語のテキスト、한국어 텍스트 "),
    ] {
        let mut s = String::new();
        while s.len() < 50_000 {
            s.push_str(base);
        }
        let mut out = Vec::with_capacity(200_000);
        let mut best = (f64::MAX, f64::MAX, f64::MAX);
        for _ in 0..200 {
            out.clear();
            let t = Instant::now();
            black_box(push_utf16le(&mut out, black_box(&s)));
            best.0 = best.0.min(t.elapsed().as_nanos() as f64);
            let t = Instant::now();
            let v: Vec<u16> = black_box(&s).encode_utf16().collect();
            black_box(v);
            best.1 = best.1.min(t.elapsed().as_nanos() as f64);
            let t = Instant::now();
            black_box(utf16_len(black_box(s.as_bytes())));
            best.2 = best.2.min(t.elapsed().as_nanos() as f64);
        }
        println!(
            "{name:6} 50 KB  push_utf16le {:7.2} µs  std encode_utf16 {:7.2} µs  utf16_len {:6.2} µs",
            best.0 / 1000.0,
            best.1 / 1000.0,
            best.2 / 1000.0
        );
    }
}
