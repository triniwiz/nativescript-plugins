use markdown_core::Extensions;
use markdown_core::compose::{Composer, Edit, cmd, command, highlight, mark};
use markdown_core::model::style;

fn spans(src: &str) -> Vec<(&str, u32)> {
    let mut out = Vec::new();
    highlight(
        src,
        Extensions(Extensions::ALL & !Extensions::SMART_PUNCTUATION),
        &mut out,
    );
    out.iter()
        .map(|s| (&src[s.start as usize..s.end as usize], s.style))
        .collect()
}

fn has(src: &str, piece: &str, bits: u32) -> bool {
    spans(src)
        .iter()
        .any(|(t, s)| *t == piece && s & bits == bits)
}

/// Applies `cmd` to `src` where `|` marks the caret or `[`/`]`-free `«»` marks a selection.
fn run(src: &str, c: u32, arg: u32, url: &str) -> String {
    let (text, s, e) = parse_sel(src);
    let ext = Extensions(Extensions::ALL & !Extensions::SMART_PUNCTUATION);
    match command(&text, s..e, c, arg, url, ext) {
        Some(ed) => show(&apply(&text, &ed), ed.sel_start, ed.sel_end),
        None => "<none>".into(),
    }
}

fn parse_sel(src: &str) -> (String, usize, usize) {
    if let Some(s) = src.find('|') {
        let t = src.replacen('|', "", 1);
        return (t, s, s);
    }
    let s = src.find('«').unwrap();
    let t = src.replacen('«', "", 1);
    let e = t.find('»').unwrap();
    (t.replacen('»', "", 1), s, e)
}

fn apply(src: &str, ed: &Edit) -> String {
    format!("{}{}{}", &src[..ed.start], ed.text, &src[ed.end..])
}

fn show(t: &str, s: usize, e: usize) -> String {
    if s == e {
        format!("{}|{}", &t[..s], &t[s..])
    } else {
        format!("{}«{}»{}", &t[..s], &t[s..e], &t[e..])
    }
}

#[test]
fn inline_markers_are_syntax() {
    let s = "Some **bold** and _it_ and `code` ~~gone~~.";
    assert!(has(s, "**", style::STRONG | mark::SYNTAX));
    assert!(has(s, "bold", style::STRONG));
    assert!(!has(s, "bold", mark::SYNTAX));
    assert!(has(s, "_", style::EMPHASIS | mark::SYNTAX));
    assert!(has(s, "`", style::CODE | mark::SYNTAX));
    assert!(has(s, "code", style::CODE));
    assert!(has(s, "~~", style::STRIKE | mark::SYNTAX));
    assert!(!spans(s).iter().any(|(t, _)| t.contains("Some")));
}

#[test]
fn links_dim_their_destination() {
    let s = "See [docs](https://x.y \"T\") and <https://a.b> and www.c.d now";
    assert!(has(s, "docs", style::LINK));
    assert!(has(s, "[", mark::SYNTAX));
    assert!(has(s, "](https://x.y \"T\")", mark::SYNTAX | mark::URL));
    assert!(has(s, "https://a.b", style::LINK));
    assert!(has(s, "<", mark::SYNTAX));
    assert!(has(s, "www.c.d", style::LINK));
    assert!(has("![alt](i.png)", "![", mark::SYNTAX));
    assert!(has("![alt](i.png)", "alt", style::IMAGE));
}

#[test]
fn blocks() {
    let s = "# Title\n\n> quote **b**\n> more\n\n- item\n- [x] done\n\n1. one\n\n```rust\nfn x() {}\n```\n\n---\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n[ref]: https://r.s\n";
    let sp = spans(s);
    assert!(has(s, "# ", mark::HEADING | mark::SYNTAX));
    assert!(
        sp.iter()
            .any(|(t, st)| *t == "Title" && st & mark::HEADING != 0)
    );
    assert!(has(s, "> ", mark::QUOTE | mark::SYNTAX));
    assert!(has(s, "b", mark::QUOTE | style::STRONG));
    assert!(has(s, "- ", mark::LIST | mark::SYNTAX));
    assert!(has(s, "[x]", mark::TASK | mark::CHECKED));
    assert!(
        sp.iter()
            .any(|(t, st)| t.contains("1. ") && st & mark::LIST != 0)
    );
    assert!(has(s, "```rust\n", mark::CODE_BLOCK | mark::SYNTAX));
    assert!(has(s, "fn x() {}\n", mark::CODE_BLOCK));
    assert!(
        sp.iter()
            .any(|(t, st)| t.starts_with("---") && st & mark::RULE != 0)
    );
    assert!(sp.iter().any(|(t, st)| t.contains('|')
        && st & (mark::TABLE | mark::SYNTAX) == mark::TABLE | mark::SYNTAX));
    assert!(
        sp.iter()
            .any(|(t, st)| t.starts_with("[ref]: https://r.s") && st & mark::URL != 0)
    );
    let mut out = Vec::new();
    highlight(s, Extensions::default(), &mut out);
    for w in out.windows(2) {
        assert!(w[0].end <= w[1].start);
    }
}

#[test]
fn heading_payload_and_quote_depth() {
    let mut out = Vec::new();
    highlight("> > ### deep", Extensions::default(), &mut out);
    let h = out
        .iter()
        .find(|s| s.style & mark::HEADING != 0 && s.style & mark::SYNTAX == 0)
        .unwrap();
    assert_eq!(h.payload & 0xF, 3);
    assert_eq!((h.payload >> 4) & 0xF, 2);
}

#[test]
fn unclosed_markers_stay_literal() {
    assert!(spans("some **bold").is_empty());
}

#[test]
fn inline_toggles() {
    assert_eq!(run("a «bold» c", cmd::STRONG, 0, ""), "a **«bold»** c");
    assert_eq!(run("a **«bold»** c", cmd::STRONG, 0, ""), "a «bold» c");
    assert_eq!(run("a «**bold**» c", cmd::STRONG, 0, ""), "a «bold» c");
    assert_eq!(run("a **bo|ld** c", cmd::STRONG, 0, ""), "a bo|ld c");
    assert_eq!(run("a |", cmd::STRONG, 0, ""), "a **|**");
    assert_eq!(run("a **|**", cmd::STRONG, 0, ""), "a |");
    assert_eq!(run("a « x »", cmd::EMPHASIS, 0, ""), "a  _«x»_ ");
    assert_eq!(run("**«bold»**", cmd::EMPHASIS, 0, ""), "**_«bold»_**");
    assert_eq!(
        run("«one\n\ntwo»", cmd::STRONG, 0, ""),
        "«**one**\n\n**two**»"
    );
    assert_eq!(
        run("«**one**\n\n**two**»", cmd::STRONG, 0, ""),
        "«one\n\ntwo»"
    );
    assert_eq!(run("«gone»", cmd::STRIKE, 0, ""), "~~«gone»~~");
    assert_eq!(run("«a`b»", cmd::CODE, 0, ""), "`` «a`b» ``");
    assert_eq!(run("`` «a`b» ``", cmd::CODE, 0, ""), "«a`b»");
    assert_eq!(run("x `co|de` y", cmd::CODE, 0, ""), "x co|de y");
}

#[test]
fn links() {
    assert_eq!(run("«docs»", cmd::LINK, 0, ""), "[docs](«url»)");
    assert_eq!(
        run("«docs»", cmd::LINK, 0, "https://d.e"),
        "[docs](https://d.e)|"
    );
    assert_eq!(run("«https://d.e»", cmd::LINK, 0, ""), "[|](https://d.e)");
    assert_eq!(run("[do|cs](https://d.e)", cmd::LINK, 0, ""), "do|cs");
}

#[test]
fn line_commands() {
    assert_eq!(run("Ti|tle", cmd::HEADING, 2, ""), "## Ti|tle");
    assert_eq!(run("## Ti|tle", cmd::HEADING, 2, ""), "Ti|tle");
    assert_eq!(run("## Ti|tle", cmd::HEADING, 1, ""), "# Ti|tle");
    assert_eq!(run("«a\nb»", cmd::QUOTE, 0, ""), "> «a\n> b»");
    assert_eq!(run("> «a\n> b»", cmd::QUOTE, 0, ""), "«a\nb»");
    assert_eq!(run("«a\nb»", cmd::BULLET, 0, ""), "- «a\n- b»");
    assert_eq!(run("- «a\n- b»", cmd::BULLET, 0, ""), "«a\nb»");
    assert_eq!(run("«a\nb»", cmd::ORDERED, 0, ""), "1. «a\n2. b»");
    assert_eq!(run("- «a\n- b»", cmd::ORDERED, 0, ""), "1. «a\n2. b»");
    assert_eq!(run("1. a\n|b", cmd::ORDERED, 0, ""), "1. a\n2. |b");
    assert_eq!(run("a|", cmd::TASK, 0, ""), "- [ ] a|");
    assert_eq!(run("- [ ] a|", cmd::TOGGLE_CHECKED, 0, ""), "- [x] a|");
    assert_eq!(run("- [x] a|", cmd::TOGGLE_CHECKED, 0, ""), "- [ ] a|");
    assert_eq!(run("- a\n- b|", cmd::INDENT, 0, ""), "- a\n  - b|");
    assert_eq!(run("- a\n  - b|", cmd::OUTDENT, 0, ""), "- a\n- b|");
    assert_eq!(
        run("text\n«let x;»", cmd::CODE_BLOCK, 0, ""),
        "text\n\n```\n«let x;»\n```"
    );
    assert_eq!(
        run("```\n«let x;»\n```", cmd::CODE_BLOCK, 0, ""),
        "«let x;»"
    );
    assert_eq!(
        run("«```js\nlet x;\n```»", cmd::CODE_BLOCK, 0, ""),
        "«let x;»"
    );
    assert_eq!(run("|", cmd::CODE_BLOCK, 0, ""), "```\n|\n```");
}

#[test]
fn newline_continues_lists_and_quotes() {
    assert_eq!(run("- a\n|", cmd::NEWLINE, 0, ""), "- a\n- |");
    assert_eq!(run("  * a\n|", cmd::NEWLINE, 0, ""), "  * a\n  * |");
    assert_eq!(run("9. a\n|", cmd::NEWLINE, 0, ""), "9. a\n10. |");
    assert_eq!(run("3) a\n|", cmd::NEWLINE, 0, ""), "3) a\n4) |");
    assert_eq!(run("- [x] a\n|", cmd::NEWLINE, 0, ""), "- [x] a\n- [ ] |");
    assert_eq!(run("> - a\n|", cmd::NEWLINE, 0, ""), "> - a\n> - |");
    assert_eq!(run("> a\n|", cmd::NEWLINE, 0, ""), "> a\n> |");
    assert_eq!(run("- a\n- \n|", cmd::NEWLINE, 0, ""), "- a\n|");
    assert_eq!(run("> a\n> \n|", cmd::NEWLINE, 0, ""), "> a\n|");
    assert_eq!(run("- a\n|b", cmd::NEWLINE, 0, ""), "- a\n- |b");
    assert_eq!(run("plain\n|", cmd::NEWLINE, 0, ""), "<none>");
    assert_eq!(run("```\n- a\n|", cmd::NEWLINE, 0, ""), "<none>");
    assert_eq!(
        run("```\n    x\n|", cmd::NEWLINE, 0, ""),
        "```\n    x\n    |"
    );
}

fn full_units(text: &str, ext: Option<Extensions>) -> Vec<i32> {
    let mut c = Composer::default();
    c.ext = ext;
    c.set_utf8(text);
    c.spans().to_vec()
}

#[test]
fn utf16_offsets() {
    let mut c = Composer::default();
    let text = "🚀 **é**";
    let units: Vec<u16> = text.encode_utf16().collect();
    let d = c.set_utf16(&units);
    assert_eq!(d.count, 3);
    assert_eq!(
        &c.spans()[..4],
        &[3, 5, (style::STRONG | mark::SYNTAX) as i32, 0]
    );
    assert_eq!(c.spans()[4..6], [5, 6]);
    let ed = c.command_utf16(5, 6, cmd::STRONG, 0, "").unwrap();
    assert_eq!(
        (ed.start, ed.end, ed.text.as_str(), ed.sel_start, ed.sel_end),
        (3, 8, "é", 3, 4)
    );
    let ed = c.command_utf16(0, 2, cmd::EMPHASIS, 0, "").unwrap();
    assert_eq!(
        (ed.start, ed.end, ed.text.as_str(), ed.sel_start, ed.sel_end),
        (0, 2, "_🚀_", 1, 3)
    );
}

#[test]
fn edits_only_report_changed_spans() {
    let mut c = Composer::default();
    let a = "# T\n\n**a** and _b_\n\n`c` end\n";
    let n0 = c.set_utf8(a).count;
    let at = a.find(" _b_").unwrap();
    let d = c.edit_utf8(at, at, "x");
    assert_eq!(d.count, n0);
    assert_eq!(d.prefix + d.suffix, n0);

    c.set_utf8("**a** **a**");
    let d = c.edit_utf8(0, 0, "**a** ");
    assert_eq!(d.prefix, 0);
    assert_eq!(d.count - d.suffix, 3);
}

#[test]
fn incremental_edits_match_a_full_highlight() {
    const SNIPPETS: &[&str] = &[
        "x",
        "word ",
        "\n",
        "\n\n",
        "**",
        "_",
        "`",
        "```\n",
        "~~~\n",
        "> ",
        "- ",
        "1. ",
        "# ",
        "---\n",
        "[ref]",
        "[ref][]",
        "[ref]: https://r.s\n",
        "[^1]",
        "\n[^1]: note\n",
        "| a | b |\n| - | - |\n",
        "<div>\n",
        "</div>\n",
        "===\n",
        "|---|\n",
        "| x |\n",
        "+++\n",
        "<!--\n",
        "-->\n",
        "<pre>\n",
        "</pre>\n",
        "2) ",
        "[^1]:",
        "\\",
        "  \n",
        "*",
        "~~",
        "$$",
        "$x$",
        "$$\n",
        "🚀",
        "é",
        "    ",
        "\t",
        "[l](u)",
        "<https://a.b>",
        "www.x.y ",
    ];
    let mut x = 0x9E3779B97F4A7C15u64;
    let mut rnd = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as usize
    };
    for round in 0..40 {
        let ext = (round % 2 == 1)
            .then_some(Extensions(Extensions::ALL & !Extensions::SMART_PUNCTUATION));
        let mut c = Composer::default();
        c.ext = ext;
        let mut text = markdown_core::corpus::generate(round, 2048);
        c.set_utf8(&text);
        for step in 0..60 {
            let at = text.floor_char_boundary(rnd(text.len() + 1));
            let del = if rnd(3) == 0 {
                text[at..].chars().take(rnd(6)).map(char::len_utf8).sum()
            } else {
                0
            };
            let ins = if rnd(4) == 0 {
                ""
            } else {
                SNIPPETS[rnd(SNIPPETS.len())]
            };
            let units: Vec<u16> = ins.encode_utf16().collect();
            let us = text[..at].encode_utf16().count();
            let ue = us + text[at..at + del].encode_utf16().count();
            text.replace_range(at..at + del, ins);
            c.edit_utf16(us, ue, &units);
            assert_eq!(c.source(), text);
            let full = full_units(&text, ext);
            if c.spans() != full {
                let (a, b) = (c.spans(), &full);
                let k = (0..a.len().min(b.len()) / 4)
                    .find(|&k| a[k * 4..k * 4 + 4] != b[k * 4..k * 4 + 4])
                    .unwrap_or(a.len().min(b.len()) / 4);
                let u16s: Vec<u16> = text.encode_utf16().collect();
                let around = |u: i32| {
                    String::from_utf16_lossy(
                        &u16s[(u as usize).saturating_sub(120)..(u as usize + 60).min(u16s.len())],
                    )
                };
                let first = if k * 4 < b.len() { b[k * 4] } else { a[k * 4] };
                panic!(
                    "round {round} step {step}: {ins:?} at {at} (del {del})\nincremental {:?}\nfull        {:?}\ntext around {first}: {:?}",
                    &a[k * 4..(k * 4 + 12).min(a.len())],
                    &b[k * 4..(k * 4 + 12).min(b.len())],
                    around(first)
                );
            }
        }
    }
}

#[test]
fn tracks_utf16_length() {
    let mut c = Composer::default();
    c.set_utf8("a🚀b");
    assert_eq!(c.len_utf16(), 4);
    c.edit_utf16(1, 3, &[]);
    assert_eq!((c.source(), c.len_utf16()), ("ab", 2));
    c.edit_utf8(1, 1, "é🚀");
    assert_eq!((c.source(), c.len_utf16()), ("aé🚀b", 5));
    c.edit_utf16(10, 20, &[b'z' as u16]);
    assert_eq!((c.source(), c.len_utf16()), ("aé🚀bz", 6));
}

#[test]
fn dirty_range_covers_changed_spans() {
    let mut c = Composer::default();
    c.set_utf8("a **b** c");
    let d = c.edit_utf8(2, 3, "");
    assert_eq!(c.source(), "a *b** c");
    assert_eq!(d.dirty, 2..6);
    let d = c.edit_utf8(8, 8, "d");
    assert_eq!(d.dirty, 8..9);
}
