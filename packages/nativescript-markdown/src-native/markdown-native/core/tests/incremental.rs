use markdown_core::corpus;
use markdown_core::reader::{Block, Model};
use markdown_core::{Document, Options, TextEncoding};

fn model(text: &str, incremental: bool) -> Vec<Block> {
    model_with(text, Options { incremental, ..Default::default() })
}

fn model_with(text: &str, opts: Options) -> Vec<Block> {
    let mut d = Document::new(opts);
    d.set_text(text, false);
    let mut m = Model::default();
    m.apply(d.flush(), TextEncoding::Utf16);
    m.blocks
}

#[track_caller]
fn same(a: &[Block], b: &[Block], ctx: &str) {
    assert_eq!(a.len(), b.len(), "block count at {ctx}");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let hx = (x.header.kind, x.header.level, x.header.flags, x.header.size);
        let hy = (y.header.kind, y.header.level, y.header.flags, y.header.size);
        assert_eq!(hx, hy, "header {i} at {ctx}");
        assert_eq!(x.containers, y.containers, "containers {i} at {ctx}");
        if x.content != y.content {
            let (a, b) = (x.content.as_ref().unwrap(), y.content.as_ref().unwrap());
            let t = a
                .text
                .bytes()
                .zip(b.text.bytes())
                .position(|(p, q)| p != q)
                .unwrap_or(a.text.len().min(b.text.len()));
            let near = |s: &str| {
                s[s.floor_char_boundary(t.saturating_sub(40))
                    ..s.floor_char_boundary((t + 40).min(s.len()))]
                    .to_string()
            };
            let r = a.runs.iter().zip(&b.runs).position(|(p, q)| p != q);
            panic!(
                "content {i} at {ctx}: text lens {} vs {}, first diff {t}: {:?} vs {:?}; runs {} vs {}, first diff {:?}: {:?} vs {:?}; links {} vs {}",
                a.text.len(),
                b.text.len(),
                near(&a.text),
                near(&b.text),
                a.runs.len(),
                b.runs.len(),
                r,
                r.map(|r| a.runs[r]),
                r.map(|r| b.runs[r]),
                a.links.len(),
                b.links.len()
            );
        }
    }
}

fn check(text: &str, seed: u64) -> u32 {
    check_with(text, seed, Options::default())
}

fn check_with(text: &str, seed: u64, opts: Options) -> u32 {
    let toks = corpus::tokens(text, seed);
    let stride = (toks.len() / 800).max(3);
    let mut pieces = 0;
    let one_shot = Options { incremental: false, ..opts };
    let mut d = Document::new(opts);
    let mut m = Model::default();
    let mut fed = String::new();
    for (i, t) in toks.iter().enumerate() {
        d.append(t);
        fed.push_str(t);
        m.apply(d.flush(), TextEncoding::Utf16);
        pieces = pieces.max(d.frozen_pieces());
        if i % stride == 0 || i + 1 == toks.len() {
            same(
                &m.blocks,
                &model_with(&fed, one_shot),
                &format!(
                    "token {i} ({:?})",
                    &fed[fed.floor_char_boundary(fed.len().saturating_sub(60))..]
                ),
            );
        }
    }
    pieces
}

fn list(n: usize, marker: &str, extra: impl Fn(usize) -> String) -> String {
    let mut s = String::from("Intro paragraph.\n\n");
    for i in 0..n {
        s.push_str(&format!(
            "{marker} item **{i}** with [a link](https://x.y/{i}) text\n{}",
            extra(i)
        ));
    }
    s
}

#[test]
fn tight_ordered_list() {
    check(&list(160, "1.", |_| String::new()), 1);
}

#[test]
fn list_with_nested_items_and_continuations() {
    check(
        &list(120, "-", |i| {
            if i % 5 == 0 {
                "  - nested\n    lazy continuation\n".into()
            } else {
                String::new()
            }
        }),
        2,
    );
}

#[test]
fn list_turns_loose_midway() {
    check(
        &list(
            140,
            "*",
            |i| if i == 90 { "\n".into() } else { String::new() },
        ),
        3,
    );
}

#[test]
fn list_marker_change_and_end() {
    let mut s = list(100, "-", |_| String::new());
    s.push_str(&list(60, "+", |_| String::new()));
    s.push_str("\nAfter the list.\n");
    check(&s, 4);
}

#[test]
fn loose_list_items_with_blocks() {
    check(
        &list(90, "3)", |i| {
            if i % 3 == 0 {
                "\n   ```\n   code\n   ```\n\n".into()
            } else {
                "\n".into()
            }
        }),
        5,
    );
}

#[test]
fn big_table_and_end() {
    let mut s = String::from("| a | b | c |\n| :-- | :-: | --: |\n");
    for i in 0..200 {
        s.push_str(&format!("| {i} | **v{i}** | `c{i}` |\n"));
    }
    s.push_str("not a pipe row\n\nAfter.\n");
    check(&s, 6);
}

#[test]
fn final_state_matches_one_shot() {
    let mut s = list(150, "1.", |_| String::new());
    s.push_str("| a | b |\n| --- | --- |\n");
    for i in 0..150 {
        s.push_str(&format!("| {i} | x |\n"));
    }
    let mut d = Document::new(Options::default());
    let mut m = Model::default();
    for t in corpus::tokens(&s, 8) {
        d.append(t);
        m.apply(d.flush(), TextEncoding::Utf16);
    }
    d.finish();
    m.apply(d.flush(), TextEncoding::Utf16);
    let mut one = Document::new(Options::default());
    one.set_text(&s, true);
    let mut m1 = Model::default();
    m1.apply(one.flush(), TextEncoding::Utf16);
    same(&m.blocks, &m1.blocks, "finish");
}

#[test]
fn code_block_every_frame() {
    let mut s = String::from("Look:\n\n```rust\n");
    for i in 0..300 {
        s.push_str(&format!("let v{i} = **x** + `y`;\n"));
    }
    s.push_str("```\n\nDone *now*.\n");
    check(&s, 9);
}

const RISKY: &[&str] = &["$5", "a<b", "_y", "**bold", "move**"];

fn prose(n: usize, seed: u64) -> String {
    let words = [
        "Great",
        "question",
        "🚀✅",
        "—",
        "here's",
        "the",
        "plan",
        "💡:",
        "ship",
        "it",
        "🔥👍",
        "**bold",
        "move**",
        "*soft*",
        "`code span`",
        "snake_case_name",
        "$5",
        "and",
        "[1]",
        "[a link](https://x.y/z)",
        "https://example.com/a_b",
        "2 * 3",
        "~~old~~",
        "<b>tag</b>",
        "a<b",
        "x_",
        "_y",
        "[^1]",
        "naïve",
        "中文",
        "\\*",
        "&amp;",
        "www.example.org",
        "**bold move**",
    ];
    let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut s = String::new();
    for i in 0..n {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push_str(words[(x % words.len() as u64) as usize]);
        s.push(if i % 97 == 96 { '\n' } else { ' ' });
    }
    s
}

fn safe_prose(n: usize, seed: u64) -> String {
    let mut s = prose(n, seed);
    for r in RISKY {
        s = s.replace(r, "word");
    }
    s
}

#[test]
fn long_paragraph() {
    for seed in 1..3 {
        check(&prose(3000, seed), seed);
        assert!(check(&safe_prose(3000, seed), seed) > 3, "no pieces frozen");
    }
}

#[test]
fn long_paragraph_with_spanning_constructs() {
    let mut s = safe_prose(800, 7);
    s.push_str("*this emphasis opens here ");
    s.push_str(&safe_prose(600, 8).replace(['*', '_'], ""));
    s.push_str("and closes here* then `a code span ");
    s.push_str(&"word ".repeat(700));
    s.push_str("ends` and [a long link text ");
    s.push_str(&"more ".repeat(700));
    s.push_str("](https://x.y) done.\n");
    assert!(check(&s, 9) > 0, "no pieces frozen");
}

#[test]
fn long_paragraph_changes_kind() {
    let base = safe_prose(1500, 11);
    for end in [
        "\n===\n",
        "\n---\n",
        "\n|---|---|\n| a | b |\n",
        "\n\n# Heading\n\nafter\n",
        "\n- item\n",
        "\n> quote\n",
        "\n```\ncode\n```\n",
    ] {
        check(&format!("{base}{end}"), 12);
    }
}

#[test]
fn long_paragraph_after_blocks_and_finish() {
    let text = format!("# Title\n\n- a\n- b\n\n{}\n\nTail.\n", safe_prose(2500, 13));
    check(&text, 14);
    let mut d = Document::new(Options::default());
    for t in corpus::tokens(&text, 15) {
        d.append(t);
    }
    d.finish();
    let mut m = Model::default();
    m.apply(d.flush(), TextEncoding::Utf16);
    let mut one = Document::new(Options::default());
    one.set_text(&text, true);
    let mut n = Model::default();
    n.apply(one.flush(), TextEncoding::Utf16);
    same(&m.blocks, &n.blocks, "finished");
}

#[test]
fn long_paragraph_with_prices_keeps_freezing() {
    let mut s = String::new();
    for i in 0..900 {
        s.push_str(&format!(
            "item {i} costs ${} and ${}.50 today, ",
            i % 40,
            i % 9
        ));
    }
    s.push('\n');
    assert!(check(&s, 21) > 3, "no pieces frozen");
}

#[test]
fn pending_openers_that_close_later() {
    let tail = safe_prose(400, 23);
    for (opener, closer) in [
        ("price $5 then", "until x$ closes"),
        ("tag <b then", "and > ends"),
        ("($5)", "then ($6) again"),
    ] {
        let s = format!(
            "{} {opener} {} {closer} {}\n",
            safe_prose(700, 22),
            tail,
            safe_prose(300, 24)
        );
        check(&s, 25);
    }
}

#[test]
fn stray_opener_still_freezes_text_before_it() {
    let s = format!(
        "{} _stray {}\n",
        safe_prose(900, 26),
        safe_prose(900, 27).replace('_', "")
    );
    assert!(check(&s, 28) > 0, "no pieces frozen");
}

#[test]
fn emphasis_inside_link_text_is_not_closed_at_the_end() {
    let s = format!(
        "{} [a *b](https://x.y) {}\n",
        safe_prose(700, 29),
        safe_prose(700, 30)
    );
    check(&s, 31);
}

#[test]
fn highlight_state_crosses_code_chunks() {
    let mut code = String::from("```rust\n");
    for i in 0..300 {
        match i {
            120 => code.push_str("/* opened\n"),
            140 => code.push_str("closed */ let s = \"x\";\n"),
            _ => code.push_str(&format!("let v{i} = {i}; // n\n")),
        }
    }
    code.push_str("```\n\nafter\n");
    check(&code, 5);
    let blocks = model(&code, false);
    let second = blocks[1].content.as_ref().unwrap();
    let first_run = second.runs[0];
    assert_eq!(first_run.start, 0);
    assert_eq!(first_run.payload, markdown_core::schema::token::COMMENT as u32);
}

#[test]
fn spoilers_and_mentions_stream_like_one_shot() {
    use markdown_core::walk::Extensions;
    let opts = Options {
        extensions: Extensions(Extensions::DEFAULT | Extensions::SPOILERS | Extensions::MENTIONS),
        ..Default::default()
    };
    let mut long = String::new();
    for i in 0..600 {
        long.push_str(&format!("word{i} @user{i} says ||hidden {i}|| and "));
        if i % 7 == 0 {
            long.push_str("`||code||` [@link](https://x.y) ");
        }
    }
    long.push_str("||| odd || end");
    let text = format!(
        "Hi @team, see ||this||.\n\n- @a ||b||\n- [^1] ||c @d||\n\n| x | y |\n|---|---|\n| ||s|| | @m |\n\n{long}\n\n[^1]: @note ||n||\n"
    );
    let pieces = check_with(&text, 13, opts);
    assert!(pieces > 0, "long paragraph never froze");
    let blocks = model_with(&text, Options { incremental: false, ..opts });
    let first = blocks[0].content.as_ref().unwrap();
    assert_eq!(first.text, "Hi @team, see this.");
    assert_eq!(first.links[0].url, "team");
}

#[test]
fn single_line_paragraph_after_a_block_freezes() {
    let mut text = String::from("# Title\n\nIntro line.\n\n");
    for i in 0..800 {
        text.push_str(&format!("word{i} goes on "));
    }
    assert!(check(&text, 4) > 3, "no pieces frozen");
}
