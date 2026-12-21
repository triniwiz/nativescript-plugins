use markdown_core::{Document, Options, TextEncoding};
use std::time::Instant;

fn main() {
    let mut s = String::new();
    while s.len() < 50_000 {
        s.push_str("Great question 🚀✅ — here's the plan 💡: ship it 🔥👍 ");
    }
    let toks = markdown_core::corpus::tokens(&s, 3);
    for (name, enc, inc) in [
        ("utf16", TextEncoding::Utf16, true),
        ("utf8", TextEncoding::Utf8, true),
        ("utf16 full reparse", TextEncoding::Utf16, false),
    ] {
        let mut d = Document::new(Options {
            encoding: enc,
            incremental: inc,
            ..Default::default()
        });
        let (mut a, mut f) = (Vec::new(), Vec::new());
        for t in &toks {
            let t0 = Instant::now();
            d.append(t);
            let t1 = Instant::now();
            std::hint::black_box(d.flush());
            a.push((t1 - t0).as_nanos() as u64);
            f.push(t1.elapsed().as_nanos() as u64);
        }
        a.sort_unstable();
        f.sort_unstable();
        let p = |v: &Vec<u64>, q: f64| v[((v.len() - 1) as f64 * q) as usize] as f64 / 1000.0;
        println!(
            "{name:20} append p50 {:6.2} p99 {:6.2} | flush p50 {:6.2} p99 {:6.2} µs  pieces {}",
            p(&a, 0.5),
            p(&a, 0.99),
            p(&f, 0.5),
            p(&f, 0.99),
            d.frozen_pieces()
        );
    }
}
