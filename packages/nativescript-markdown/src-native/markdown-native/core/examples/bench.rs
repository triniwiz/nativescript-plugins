use markdown_core::{Document, Options, corpus};
use std::time::{Duration, Instant};

fn mbps(bytes: usize, d: Duration) -> f64 {
    bytes as f64 / 1e6 / d.as_secs_f64()
}

fn best<F: FnMut()>(n: usize, mut f: F) -> Duration {
    (0..n)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .min()
        .unwrap()
}

fn pct(v: &mut [Duration], p: f64) -> Duration {
    v.sort();
    v[((v.len() as f64 - 1.0) * p) as usize]
}

fn stream(name: &str, text: &str, frame: usize) {
    let toks = corpus::tokens(text, 11);
    let mut d = Document::new(Options::default());
    let mut appends = Vec::with_capacity(toks.len());
    let mut flushes = Vec::new();
    let mut bytes_out = 0usize;
    let total = Instant::now();
    for (i, t) in toks.iter().enumerate() {
        let s = Instant::now();
        d.append(t);
        appends.push(s.elapsed());
        if i % frame == 0 {
            let s = Instant::now();
            let n = d.len();
            d.set_window(n.saturating_sub(40), usize::MAX);
            bytes_out += d.flush().len();
            flushes.push(s.elapsed());
        }
    }
    d.finish();
    d.flush();
    let total = total.elapsed();
    println!(
        "{name:<28} {:>6} tokens  append p50 {:>7.1?} p99 {:>7.1?} max {:>7.1?} | flush p50 {:>7.1?} p99 {:>7.1?} max {:>7.1?} | total {:>8.1?} | {} blocks, {:.1} KB/frame",
        toks.len(),
        pct(&mut appends.clone(), 0.5),
        pct(&mut appends.clone(), 0.99),
        pct(&mut appends, 1.0),
        pct(&mut flushes.clone(), 0.5),
        pct(&mut flushes.clone(), 0.99),
        pct(&mut flushes.clone(), 1.0),
        total,
        d.len(),
        bytes_out as f64 / 1024.0 / flushes.len() as f64,
    );
}

fn main() {
    println!("== full document load (block descriptors only) ==");
    for size in [1usize << 20, 10 << 20, 50 << 20] {
        let text = corpus::generate(42, size);
        let raw = best(3, || {
            let mut n = 0usize;
            for e in pulldown_cmark::Parser::new_ext(
                &text,
                markdown_core::walk::options(markdown_core::Extensions::default()),
            ) {
                n += matches!(e, pulldown_cmark::Event::Text(_)) as usize;
            }
            std::hint::black_box(n);
        });
        let mut d = Document::new(Options::default());
        d.set_window(0, 0);
        let load = best(3, || d.set_text(&text, true));
        let mid = d.len() / 2;
        d.set_window(mid, mid + 40);
        let t = Instant::now();
        let out = d.flush().len();
        let window = t.elapsed();
        println!(
            "{:>4} MB  pulldown-cmark {:>6.0} MB/s  load {:>6.0} MB/s ({:>7.1?})  {:>7} blocks  window(40) {:>7.1?} {:>6} B",
            size >> 20,
            mbps(text.len(), raw),
            mbps(text.len(), load),
            load,
            d.len(),
            window,
            out
        );
    }

    println!("\n== streaming (flush every 4 tokens, window = last 40 blocks) ==");
    stream("chat 1 MB", &corpus::generate(5, 1 << 20), 4);
    let mut code = String::from("Here you go:\n\n```rust\n");
    while code.len() < 512 << 10 {
        code.push_str("    let value = compute(&input, 42).expect(\"ok\");\n");
    }
    code.push_str("```\n");
    stream("one 512 KB code block", &code, 4);
    let mut list = String::new();
    for i in 0..3000 {
        list.push_str(&format!(
            "{}. item **{i}** with a [link](https://x.y/{i}) and text\n",
            i + 1
        ));
    }
    stream("3000-item list", &list, 4);
    let mut table = String::from("| a | b | c |\n| --- | --- | --- |\n");
    for i in 0..3000 {
        table.push_str(&format!("| {i} | **v{i}** | `c{i}` |\n"));
    }
    stream("3000-row table", &table, 4);
}
