use markdown_core::{Document, Extensions, Options, corpus, walk};
use std::time::Instant;

fn best<F: FnMut()>(mut f: F) -> f64 {
    (0..7)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64()
        })
        .fold(f64::MAX, f64::min)
}

fn main() {
    let text = corpus::generate(42, 10 << 20);
    let mb = text.len() as f64 / 1e6;
    let opts = walk::options(Extensions::default());
    let raw = best(|| {
        for e in pulldown_cmark::Parser::new_ext(&text, opts) {
            std::hint::black_box(e);
        }
    });
    let offs = best(|| {
        for e in pulldown_cmark::Parser::new_ext(&text, opts).into_offset_iter() {
            std::hint::black_box(e);
        }
    });
    let refs = walk::RefMap::default();
    let ctx = walk::WalkCtx {
        refs: &refs,
        ext: Extensions::default(),
        skip_table_head: false,
    };
    let w = best(|| {
        std::hint::black_box(walk::walk(&text, &ctx, walk::Want::None));
    });
    let mut d = Document::new(Options::default());
    d.set_window(0, 0);
    let doc = best(|| d.set_text(&text, true));
    println!("pulldown iter        {:6.0} MB/s", mb / raw);
    println!("pulldown offset iter {:6.0} MB/s", mb / offs);
    println!("walk (descriptors)   {:6.0} MB/s", mb / w);
    println!("document set_text    {:6.0} MB/s", mb / doc);
    for t in [2usize, 4, 8] {
        let mut d = Document::new(Options {
            threads: t,
            ..Options::default()
        });
        d.set_window(0, 0);
        let s = best(|| d.set_text(&text, true));
        println!("set_text {t} threads   {:6.0} MB/s", mb / s);
    }
    let one = Options {
        threads: 1,
        ..Options::default()
    };
    let mut d = Document::new(one);
    d.set_window(0, 0);
    let s = best(|| d.set_text(&text, true));
    println!("set_text 1 thread    {:6.0} MB/s", mb / s);
}
