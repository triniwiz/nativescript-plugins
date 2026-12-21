//! Opt-in chat syntax: `||spoilers||` and `@mentions`, applied to finished leaf content.

use crate::model::*;
use crate::walk::{remove_ranges, shift_pos, split_insert_run};

/// Spans that keep their text literal.
const LITERAL: u32 = style::CODE | style::MATH | style::MATH_DISPLAY | style::HTML;

fn literal_at(c: &Content, at: usize, mask: u32) -> bool {
    c.runs
        .iter()
        .any(|r| r.start as usize <= at && at < r.end as usize && r.style & mask != 0)
}

fn cell_of(c: &Content, at: usize) -> Option<usize> {
    c.table.as_ref().map(|t| {
        t.cells
            .iter()
            .position(|cell| (cell.start as usize) <= at && at < cell.end as usize)
            .unwrap_or(usize::MAX)
    })
}

/// Pairs `||` delimiters left to right like emphasis (no space inside either one), drops them and
/// marks the text between as SPOILER.
pub fn spoilers(c: &mut Content) {
    let b = c.text.as_bytes();
    if memchr::memmem::find(b, b"||").is_none() {
        return;
    }
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let mut open: Option<usize> = None;
    let mut i = 0;
    while let Some(off) = memchr::memmem::find(&b[i..], b"||") {
        let at = i + off;
        i = at + 2;
        if literal_at(c, at, LITERAL) {
            continue;
        }
        let opens = b.get(at + 2).is_some_and(|c| !c.is_ascii_whitespace());
        let closes = at > 0 && !b[at - 1].is_ascii_whitespace();
        match open {
            Some(s) if closes && at > s + 2 && cell_of(c, s) == cell_of(c, at) => {
                pairs.push((s as u32, at as u32));
                open = None;
            }
            _ if opens => open = Some(at),
            _ => {}
        }
    }
    if pairs.is_empty() {
        return;
    }
    let cut: Vec<(u32, u32)> = pairs.iter().flat_map(|&(s, e)| [(s, s + 2), (e, e + 2)]).collect();
    remove_ranges(c, &cut);
    for &(s, e) in &pairs {
        overlay(&mut c.runs, shift_pos(&cut, s + 2), shift_pos(&cut, e), style::SPOILER);
    }
}

/// Adds `style` to every run over `start..end`, filling gaps with new runs; payloads are kept.
fn overlay(runs: &mut Vec<Run>, start: u32, end: u32, style: u32) {
    let mut out = Vec::with_capacity(runs.len() + 4);
    let mut at = start;
    for r in runs.drain(..) {
        if r.end <= start || r.start >= end {
            if r.start >= end && at < end {
                out.push(Run { start: at, end, style, payload: 0 });
                at = end;
            }
            out.push(r);
            continue;
        }
        if r.start > at {
            out.push(Run { start: at, end: r.start, style, payload: 0 });
        }
        if r.start < start {
            out.push(Run { end: start, ..r });
        }
        out.push(Run {
            start: r.start.max(start),
            end: r.end.min(end),
            style: r.style | style,
            ..r
        });
        if r.end > end {
            out.push(Run { start: end, ..r });
        }
        at = r.end.min(end).max(at);
    }
    if at < end {
        out.push(Run { start: at, end, style, payload: 0 });
    }
    *runs = out;
}

#[inline]
fn handle_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// Marks `@handle` as MENTION with a links entry holding the handle.
pub fn mentions(c: &mut Content) {
    const BLOCKING: u32 = LITERAL | style::LINK | style::IMAGE | style::FOOTNOTE_REF;
    let b = c.text.as_bytes();
    if memchr::memchr(b'@', b).is_none() {
        return;
    }
    let mut found: Vec<(usize, usize)> = Vec::new();
    for at in memchr::memchr_iter(b'@', b) {
        if at > 0 && (handle_char(b[at - 1]) || matches!(b[at - 1], b'@' | b'.' | b'/' | b'-' | b'\\')) {
            continue;
        }
        if found.last().is_some_and(|f| f.1 > at) {
            continue;
        }
        let mut e = at + 1;
        while e < b.len() && (handle_char(b[e]) || matches!(b[e], b'.' | b'-')) {
            e += 1;
        }
        while e > at + 1 && matches!(b[e - 1], b'.' | b'-') {
            e -= 1;
        }
        if e == at + 1 || !handle_char(b[at + 1]) || literal_at(c, at, BLOCKING) {
            continue;
        }
        found.push((at, e));
    }
    for (s, e) in found {
        let idx = c.links.len() as u32;
        c.links.push(LinkTarget {
            url: c.text[s + 1..e].to_string(),
            title: String::new(),
        });
        split_insert_run(
            &mut c.runs,
            Run {
                start: s as u32,
                end: e as u32,
                style: style::MENTION,
                payload: idx,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(text: &str, runs: Vec<Run>) -> Content {
        Content {
            text: text.to_string(),
            runs,
            ..Default::default()
        }
    }

    fn spans(c: &Content, s: u32) -> Vec<&str> {
        c.runs
            .iter()
            .filter(|r| r.style & s != 0)
            .map(|r| &c.text[r.start as usize..r.end as usize])
            .collect()
    }

    #[test]
    fn spoilers_pair_and_drop_delimiters() {
        let mut c = content("a ||secret|| b ||two words|| || || c||", vec![]);
        spoilers(&mut c);
        assert_eq!(c.text, "a secret b two words || || c||");
        assert_eq!(spans(&c, style::SPOILER), ["secret", "two words"]);
    }

    #[test]
    fn spoilers_keep_inner_styles_and_skip_code() {
        let mut c = content(
            "||x bb y|| ||c||",
            vec![
                Run { start: 4, end: 6, style: style::STRONG, payload: 0 },
                Run { start: 11, end: 16, style: style::CODE, payload: 0 },
            ],
        );
        spoilers(&mut c);
        assert_eq!(c.text, "x bb y ||c||");
        assert_eq!(spans(&c, style::SPOILER), ["x ", "bb", " y"]);
        assert_eq!(spans(&c, style::STRONG), ["bb"]);
        assert_eq!(spans(&c, style::CODE), ["||c||"]);
    }

    #[test]
    fn spoiler_over_link_keeps_its_payload() {
        let mut c = content("||go||", vec![Run { start: 2, end: 4, style: style::LINK, payload: 3 }]);
        spoilers(&mut c);
        assert_eq!(c.runs, [Run { start: 0, end: 2, style: style::LINK | style::SPOILER, payload: 3 }]);
    }

    #[test]
    fn mentions() {
        let mut c = content("hi @ann, cc @bob.smith. mail a@b.c and @ and @x @_ok", vec![]);
        let x = c.text.find("@x").unwrap() as u32;
        c.runs.push(Run { start: x, end: x + 2, style: style::CODE, payload: 0 });
        super::mentions(&mut c);
        assert_eq!(spans(&c, style::MENTION), ["@ann", "@bob.smith", "@_ok"]);
        let urls: Vec<&str> = c.links.iter().map(|l| l.url.as_str()).collect();
        assert_eq!(urls, ["ann", "bob.smith", "_ok"]);
    }
}
