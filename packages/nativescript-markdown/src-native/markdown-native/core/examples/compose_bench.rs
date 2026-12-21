use markdown_core::compose::Composer;
use markdown_core::corpus;
use std::time::Instant;

fn main() {
    for size in [1usize << 10, 8 << 10, 100 << 10] {
        let text = corpus::generate(3, size);
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut c = Composer::default();
        let iters = (2_000_000 / size).max(20);
        let mut full = f64::MAX;
        for _ in 0..5 {
            let t = Instant::now();
            for _ in 0..iters {
                c.set_utf16(&units);
            }
            full = full.min(t.elapsed().as_nanos() as f64 / iters as f64);
        }
        let mut row = format!("{:4} KB  full {:8.1} µs", size >> 10, full / 1e3);
        for (name, at) in [("middle", units.len() / 2), ("end", units.len())] {
            c.set_utf16(&units);
            let n = 400;
            let mut times = Vec::with_capacity(n);
            for i in 0..n {
                let ch = if i % 7 == 6 { b' ' as u16 } else { b'x' as u16 };
                let t = Instant::now();
                c.edit_utf16(at + i, at + i, &[ch]);
                times.push(t.elapsed().as_nanos() as f64);
            }
            times.sort_by(f64::total_cmp);
            row += &format!("   keystroke at {name} p50 {:7.1} µs", times[n / 2] / 1e3);
        }
        println!("{row}");
    }
}
