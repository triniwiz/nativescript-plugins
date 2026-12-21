use markdown_core::corpus;
use markdown_core::reader::{Block, Model};
use markdown_core::{Document, Options, TextEncoding};

fn one_shot(text: &str, enc: TextEncoding) -> Vec<Block> {
    let mut d = Document::new(Options {
        encoding: enc,
        ..Default::default()
    });
    d.set_text(text, true);
    let mut m = Model::default();
    m.apply(d.flush(), enc);
    m.blocks
}

fn streamed(tokens: &[&str], frame: usize, enc: TextEncoding) -> Vec<Block> {
    let mut d = Document::new(Options {
        encoding: enc,
        ..Default::default()
    });
    let mut m = Model::default();
    for (i, t) in tokens.iter().enumerate() {
        d.append(t);
        if i % frame == 0 {
            m.apply(d.flush(), enc);
            assert_eq!(m.blocks.len(), d.len());
        }
    }
    d.finish();
    m.apply(d.flush(), enc);
    m.blocks
}

#[track_caller]
fn assert_same(a: &[Block], b: &[Block]) {
    assert_eq!(a.len(), b.len(), "block count");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let mut hx = x.header.clone();
        let mut hy = y.header.clone();
        hx.id = 0;
        hy.id = 0;
        assert_eq!(hx, hy, "header {i}");
        assert_eq!(x.containers, y.containers, "containers {i}");
        assert_eq!(x.content, y.content, "content {i}");
    }
}

const SAMPLES: &[&str] = &[
    "# Title\n\nSome **bold** and *it* and `code` with [link](https://x.y).\n",
    "Para\n---\n\n- a\n- b\n\n  continued\n- c\n",
    "1. one\n2. two\n   - nested **x**\n3. three\n\n> quote\n> more\n\n> [!NOTE]\n> alert\n",
    "```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\nafter\n",
    "| a | b |\n| :-- | --: |\n| 1 | **2** |\n| 3 | 4 |\n\ntext\n",
    "See [ref] and [^1].\n\n[ref]: https://example.com \"T\"\n\n[^1]: Footnote text.\n",
    "- [x] done\n- [ ] todo\n\n***\n\n$$\nx^2\n$$\n\nInline $a+b$ math 🚀 emoji ✅.\n",
    "<div>\nhtml block\n</div>\n\nline<br>break and <b>bold</b>\n",
    "- \n- item\n\nend",
];

#[test]
fn samples_stream_equals_one_shot() {
    for enc in [TextEncoding::Utf16, TextEncoding::Utf8] {
        for s in SAMPLES {
            let a = one_shot(s, enc);
            for seed in 1..20 {
                let toks = corpus::tokens(s, seed);
                for frame in [1, 3] {
                    assert_same(&a, &streamed(&toks, frame, enc));
                }
            }
            let chars: Vec<&str> = s
                .char_indices()
                .map(|(i, c)| &s[i..i + c.len_utf8()])
                .collect();
            assert_same(&a, &streamed(&chars, 1, enc));
        }
    }
}

#[test]
fn corpus_stream_equals_one_shot() {
    let text = corpus::generate(7, 120_000);
    let a = one_shot(&text, TextEncoding::Utf16);
    assert!(a.len() > 100);
    let toks = corpus::tokens(&text, 3);
    assert_same(&a, &streamed(&toks, 4, TextEncoding::Utf16));
}

#[test]
fn long_code_block_splits_into_chunks() {
    let mut s = String::from("```ts\n");
    for i in 0..300 {
        s.push_str(&format!("const v{i} = {i};\n"));
    }
    s.push_str("```\n");
    let blocks = one_shot(&s, TextEncoding::Utf16);
    assert_eq!(blocks.len(), 3);
    let joined: String = blocks
        .iter()
        .map(|b| b.content.as_ref().unwrap().text.as_str())
        .collect();
    assert_eq!(joined.lines().count(), 300);
    assert!(
        blocks
            .iter()
            .all(|b| b.content.as_ref().unwrap().lang.as_deref() == Some("ts"))
    );
}

#[test]
fn window_limits_content() {
    let text = corpus::generate(9, 60_000);
    let mut d = Document::new(Options::default());
    d.set_window(10, 20);
    d.set_text(&text, true);
    let mut m = Model::default();
    m.apply(d.flush(), TextEncoding::Utf16);
    let with: Vec<usize> = m
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.content.is_some())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(with, (10..20).collect::<Vec<_>>());
    d.set_window(15, 25);
    m.apply(d.flush(), TextEncoding::Utf16);
    for i in 20..25 {
        assert!(m.blocks[i].content.is_some());
    }
}

#[test]
fn forward_reference_resolves_once_defined() {
    let text = "Go to [site].\n\nMore text.\n\n[site]: https://example.com\n\nEnd.\n";
    let a = one_shot(text, TextEncoding::Utf16);
    let first = a[0].content.as_ref().unwrap();
    assert_eq!(first.links.len(), 1);
    let toks = corpus::tokens(text, 5);
    assert_same(&a, &streamed(&toks, 1, TextEncoding::Utf16));
}

#[test]
fn many_seeds_stream_equals_one_shot() {
    for seed in 1..=12u64 {
        let text = corpus::generate(seed * 31, 25_000);
        let a = one_shot(&text, TextEncoding::Utf16);
        for (tseed, frame) in [(seed, 1), (seed + 100, 5)] {
            let toks = corpus::tokens(&text, tseed);
            assert_same(&a, &streamed(&toks, frame, TextEncoding::Utf16));
        }
    }
}

fn code_samples() -> Vec<String> {
    let mut v = Vec::new();
    for (lines, open, close) in [
        (0, "```", "```"),
        (5, "~~~ py", "~~~~"),
        (128, "```rust", "```"),
        (256, "```ts title=x", "```"),
        (300, "````md", "````"),
        (130, "```", ""),
    ] {
        let mut s = format!("Intro\n\n{open}\n");
        for i in 0..lines {
            s.push_str(&format!("  line {i} with `ticks` and **stars**\n"));
        }
        if !close.is_empty() {
            s.push_str(close);
            s.push_str("\n\nAfter.\n");
        }
        v.push(s);
    }
    v
}

#[test]
fn code_fast_paths_match_parser() {
    for s in code_samples() {
        let expected = markdown_core::contents(&s, Default::default());
        let mut d = Document::new(Options::default());
        d.set_text(&s, true);
        let got: Vec<_> = (0..d.len()).map(|i| d.content(i).unwrap()).collect();
        assert_eq!(got, expected, "{s:.40}");
        let toks = corpus::tokens(&s, 9);
        assert_same(
            &one_shot(&s, TextEncoding::Utf16),
            &streamed(&toks, 1, TextEncoding::Utf16),
        );
        let toks = corpus::tokens(&s, 2);
        assert_same(
            &one_shot(&s, TextEncoding::Utf16),
            &streamed(&toks, 7, TextEncoding::Utf16),
        );
    }
}

#[test]
fn open_code_tail_content_tracks_stream() {
    let s = &code_samples()[4];
    let cut = s.find("After").unwrap() - 8;
    let mut d = Document::new(Options::default());
    let mut m = Model::default();
    for t in corpus::tokens(&s[..cut], 4) {
        d.append(t);
        m.apply(d.flush(), TextEncoding::Utf16);
    }
    let text: String = m
        .blocks
        .iter()
        .skip(1)
        .map(|b| b.content.as_ref().unwrap().text.clone())
        .collect();
    let body_start = s.find("````md\n").unwrap() + 7;
    assert!(
        s[body_start..cut].starts_with(&text) && text.len() + 40 > cut - body_start,
        "{} vs {}",
        text.len(),
        cut - body_start
    );
}

fn descs(
    text: &str,
    threads: usize,
    part: usize,
) -> Vec<(
    u8,
    u8,
    u16,
    Vec<markdown_core::model::Container>,
    usize,
    usize,
)> {
    let refs = markdown_core::walk::RefMap::default();
    let ctx = markdown_core::walk::WalkCtx {
        refs: &refs,
        ext: Default::default(),
        skip_table_head: false,
    };
    let w = if threads == 1 {
        markdown_core::walk::walk(text, &ctx, markdown_core::walk::Want::None)
    } else {
        markdown_core::walk::walk_parts(text, &ctx, threads, part)
    };
    let tops: Vec<usize> = w.tops.iter().map(|t| t.start).collect();
    let mut v: Vec<_> = w
        .leaves
        .iter()
        .map(|l| {
            (
                l.kind,
                l.level,
                l.flags,
                l.containers.to_vec(),
                l.start,
                l.end,
            )
        })
        .collect();
    v.push((0, 0, 0, Vec::new(), tops.len(), tops.iter().sum()));
    v
}

#[test]
fn parallel_walk_matches_sequential() {
    let mut adversarial = String::new();
    for i in 0..400 {
        adversarial.push_str(&corpus::generate(i, 2_000));
        match i % 6 {
            0 => adversarial.push_str("```\ncode\n\n\nstill code\n\n```\n\n"),
            1 => adversarial.push_str("- loose\n\n- list\n\n  continued\n\n- end\n\n"),
            2 => adversarial.push_str("    indented\n\n    code\n\n"),
            3 => adversarial.push_str("<div>\n\nhtml\n\n</div>\n\n"),
            4 => adversarial.push_str("> quote\n>\n> more\n\n"),
            _ => adversarial.push_str("1. a\n\n2. b\n\n10. c\n\n"),
        }
    }
    let mut big_fence = String::from("```\n");
    for i in 0..40_000 {
        big_fence.push_str(&format!("line {i}\n\n"));
    }
    big_fence.push_str("```\n\nafter\n");
    for text in [corpus::generate(77, 3 << 20), adversarial, big_fence] {
        let seq = descs(&text, 1, 0);
        for (threads, part) in [(2, 1 << 18), (8, 1 << 18), (64, 16 << 10), (256, 4 << 10)] {
            assert_eq!(
                descs(&text, threads, part),
                seq,
                "threads {threads} part {part}"
            );
        }
    }
}

#[test]
fn utf16_offsets_match_utf8() {
    let mut texts: Vec<String> = SAMPLES.iter().map(|s| s.to_string()).collect();
    texts.push(
        "# Plan 🚀 **ship** it\n\nCafé *naïve* 中文 `код` ~~日本~~ [🔗 link](https://x.y) 🙂**b🙂ld**🙂 x\n\n\
         | 名前 | 値 🚀 |\n|---|:-:|\n| **é** | `🙂` |\n| 中 | ü *x* |\n\n- [x] ✅ done\n- [ ] 🔥 *later*\n\n> 💡 note $x^2$ and footnote[^1]\n\n[^1]: 🦀 crab\n"
            .to_string(),
    );
    for seed in 0..6 {
        let mut s = markdown_core::corpus::generate(seed, 40_000);
        s = s.replace(" the ", " thé 🚀 ").replace("data", "数据");
        texts.push(s);
    }
    for t in &texts {
        assert_same(
            &one_shot(t, TextEncoding::Utf8),
            &one_shot(t, TextEncoding::Utf16),
        );
    }
}

#[test]
fn images_without_alt_text_keep_a_run() {
    let blocks = one_shot(
        "a ![](x.png) b ![alt](y.png) ![](z.png)\n",
        TextEncoding::Utf16,
    );
    let c = blocks[0].content.as_ref().unwrap();
    let images: Vec<(&str, &str)> = c
        .runs
        .iter()
        .filter(|r| r.style & markdown_core::model::style::IMAGE != 0)
        .map(|r| {
            (
                &c.text[r.start as usize..r.end as usize],
                c.links[r.payload as usize].url.as_str(),
            )
        })
        .collect();
    assert_eq!(
        images,
        [
            ("\u{FFFC}", "x.png"),
            ("alt", "y.png"),
            ("\u{FFFC}", "z.png")
        ]
    );
}

#[test]
fn growing_blocks_are_sent_as_appends() {
    let mut para = String::new();
    while para.len() < 40_000 {
        para.push_str("Great question 🚀✅ — here's **the plan** 💡: ship [it](https://x.y) 🔥👍 ");
    }
    para.push('\n');
    let code = format!(
        "```rust\n{}```\n",
        "let v = compute(&input, 42).expect(\"ok\"); // ünïcode 🚀\n".repeat(100)
    );
    for text in [para, code] {
        for enc in [TextEncoding::Utf16, TextEncoding::Utf8] {
            let toks = markdown_core::corpus::tokens(&text, 3);
            let mut d = Document::new(Options {
                encoding: enc,
                ..Default::default()
            });
            let mut m = Model::default();
            let mut big = 0;
            for (i, t) in toks.iter().enumerate() {
                d.append(t);
                let out = d.flush();
                if i > toks.len() / 2 && out.len() > 2048 {
                    big += 1;
                }
                m.apply(out, enc);
            }
            assert!(
                big * 50 < toks.len(),
                "{big} large flushes of {}",
                toks.len()
            );
            d.finish();
            m.apply(d.flush(), enc);
            assert_same(&one_shot(&text, enc), &m.blocks);
        }
    }
}

#[test]
fn footnote_refs_show_the_label() {
    let refs = |text: &str| -> Vec<(String, Vec<(String, String)>)> {
        one_shot(text, TextEncoding::Utf8)
            .into_iter()
            .filter_map(|b| b.content)
            .map(|c| {
                let r = c
                    .runs
                    .iter()
                    .filter(|r| r.style & markdown_core::model::style::FOOTNOTE_REF != 0)
                    .map(|r| {
                        (
                            c.text[r.start as usize..r.end as usize].to_string(),
                            c.links[r.payload as usize].url.clone(),
                        )
                    })
                    .collect();
                (c.text.clone(), r)
            })
            .collect()
    };
    let defined = refs("See **x**[^1] and [^note].\n\n[^1]: one\n[^note]: two\n");
    assert_eq!(defined[0].0, "See x1 and note.");
    assert_eq!(
        defined[0].1,
        [("1".into(), "1".into()), ("note".into(), "note".into())]
    );
    let pending = refs("See **x**[^1] and [^note].\n");
    assert_eq!(pending[0], defined[0]);

    let blocks = one_shot(
        "| a[^z] | **b** |\n|---|---|\n| [^z] | d |\n",
        TextEncoding::Utf8,
    );
    let c = blocks[0].content.as_ref().unwrap();
    let cells: Vec<&str> = c
        .table
        .as_ref()
        .unwrap()
        .cells
        .iter()
        .map(|x| &c.text[x.start as usize..x.end as usize])
        .collect();
    assert_eq!(cells, ["az", "b", "z", "d"]);
    let bold = c
        .runs
        .iter()
        .find(|r| r.style & markdown_core::model::style::STRONG != 0)
        .unwrap();
    assert_eq!(&c.text[bold.start as usize..bold.end as usize], "b");
}

#[test]
fn surrogate_pairs_split_across_utf16_chunks() {
    let text = "a 🚀 b ✅ c 🙂🙂 d\n\n| x | 🚧 |\n|---|---|\n| 🦀 | y |\n";
    let units: Vec<u16> = text.encode_utf16().collect();
    for size in 1..=7 {
        let mut d = Document::new(Options::default());
        for chunk in units.chunks(size) {
            d.push_utf16(chunk);
            d.commit();
        }
        d.finish();
        assert_eq!(d.source(), text, "chunk size {size}");
    }

    let mut d = Document::new(Options::default());
    d.push_utf16(&[0x61, 0xD83D]);
    assert!(d.holds_surrogate());
    d.push_utf16(&[]);
    d.push_utf16(&[0x62]);
    assert_eq!(d.source(), "a\u{FFFD}b");

    d.push_utf16(&[0xD83D]);
    d.source_mut().push('c');
    assert_eq!(d.source(), "a\u{FFFD}b\u{FFFD}c");

    d.push_utf16(&[0xDE80, 0xD83D]);
    d.finish();
    assert_eq!(d.source(), "a\u{FFFD}b\u{FFFD}c\u{FFFD}\u{FFFD}");

    d.push_utf16(&[0xD83D]);
    d.set_text("x", false);
    assert!(!d.holds_surrogate());
    d.push_utf16(&[0xDE80]);
    assert_eq!(d.source(), "x\u{FFFD}");
}
