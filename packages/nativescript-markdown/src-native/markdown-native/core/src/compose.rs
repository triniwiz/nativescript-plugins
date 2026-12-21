//! Markdown composer: style ranges over the source being typed, and editing commands.
//!
//! The composer edits markdown source directly. `highlight` styles it in place (syntax
//! characters get `mark::SYNTAX` so views can dim them) and `command` rewrites it for
//! toolbar actions and list continuation, so every platform behaves the same.

use std::ops::Range;

use std::collections::HashSet;

use pulldown_cmark::{BrokenLink, CodeBlockKind, CowStr, Event, LinkType, Parser, Tag};

use crate::model::{Content, style};
use crate::text::{push_utf16, utf16_len};
use crate::walk::{Extensions, options};

pub use crate::schema::{QUOTE_SHIFT, cmd, mark};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub style: u32,
    pub payload: u32,
}

/// Replace `start..end` of the old text with `text`; the new selection is in the new text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub sel_start: usize,
    pub sel_end: usize,
}

struct Frame {
    range: Range<usize>,
    inherit: u32,
    rest: u32,
    payload: u32,
    /// Remainder after this offset gets `URL` (link and image destinations).
    url: bool,
    covered: Vec<Range<usize>>,
}

/// Styles `src` in byte offsets: sorted, non-overlapping, unstyled text omitted.
pub fn highlight(src: &str, ext: Extensions, out: &mut Vec<Span>) {
    out.clear();
    walk(src, ext, &HashSet::new(), out, &mut Outline::default());
}

/// Top-level block starts, reference definitions and footnote definitions of a walk.
#[derive(Default)]
struct Outline {
    blocks: Vec<u32>,
    refs: Vec<(u32, String)>,
    footnotes: Vec<(u32, String)>,
}

fn label(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Appends spans for `src` to `out`, resolving references to `known` labels defined before it.
fn walk(
    src: &str,
    ext: Extensions,
    known: &HashSet<String>,
    out: &mut Vec<Span>,
    outline: &mut Outline,
) {
    let from = out.len();
    let resolve = |link: BrokenLink<'_>| -> Option<(CowStr<'_>, CowStr<'_>)> {
        (!link.reference.starts_with('^') && known.contains(&label(&link.reference)))
            .then_some((CowStr::Borrowed("#"), CowStr::Borrowed("")))
    };
    let iter =
        Parser::new_with_broken_link_callback(src, options(ext), Some(resolve)).into_offset_iter();
    for (l, def) in iter.reference_definitions().iter() {
        outline.refs.push((def.span.start as u32, label(l)));
    }
    let mut stack = vec![Frame {
        range: 0..src.len(),
        inherit: 0,
        rest: mark::SYNTAX | mark::URL,
        payload: 0,
        url: false,
        covered: Vec::new(),
    }];
    let autolinks = ext.has(Extensions::AUTOLINKS);
    let mut pool: Vec<Vec<Range<usize>>> = Vec::new();
    let mut top_end = 0;
    for (ev, r) in iter {
        let top = stack.last().unwrap();
        let (p, pl) = (top.inherit, top.payload);
        match ev {
            Event::Start(tag) => {
                if stack.len() == 1 {
                    let line = src[..r.start].rfind('\n').map_or(0, |i| i + 1);
                    if line >= top_end {
                        outline.blocks.push(line as u32);
                    }
                    top_end = top_end.max(r.end);
                }
                if let Tag::FootnoteDefinition(name) = &tag {
                    outline.footnotes.push((r.start as u32, label(name)));
                }
                let mut f = Frame {
                    range: r,
                    inherit: p,
                    rest: 0,
                    payload: pl,
                    url: false,
                    covered: pool.pop().unwrap_or_default(),
                };
                match tag {
                    Tag::Strong => f.inherit |= style::STRONG,
                    Tag::Emphasis => f.inherit |= style::EMPHASIS,
                    Tag::Strikethrough => f.inherit |= style::STRIKE,
                    Tag::Superscript => f.inherit |= style::SUPERSCRIPT,
                    Tag::Subscript => f.inherit |= style::SUBSCRIPT,
                    Tag::Link { link_type, .. } | Tag::Image { link_type, .. } => {
                        f.inherit |= if matches!(tag, Tag::Link { .. }) {
                            style::LINK
                        } else {
                            style::IMAGE
                        };
                        f.rest = p | mark::SYNTAX;
                        f.url = !matches!(link_type, LinkType::Autolink | LinkType::Email);
                    }
                    Tag::Heading { level, .. } => {
                        f.inherit |= mark::HEADING;
                        f.payload = (pl & !0xF) | level as u32;
                    }
                    Tag::BlockQuote(_) => {
                        f.inherit |= mark::QUOTE;
                        let depth = ((pl >> QUOTE_SHIFT) & 0xF) + 1;
                        f.payload = (pl & !(0xF << QUOTE_SHIFT)) | (depth.min(15) << QUOTE_SHIFT);
                    }
                    Tag::CodeBlock(_) => f.inherit |= mark::CODE_BLOCK,
                    Tag::HtmlBlock => f.inherit |= style::HTML,
                    Tag::Table(_) => f.inherit |= mark::TABLE,
                    Tag::MetadataBlock(_) => f.inherit |= mark::METADATA,
                    Tag::Item => f.rest = p | mark::LIST | mark::SYNTAX,
                    Tag::FootnoteDefinition(_) => f.rest = p | mark::FOOTNOTE | mark::SYNTAX,
                    _ => {}
                }
                if f.rest == 0 {
                    f.rest = f.inherit | mark::SYNTAX;
                }
                stack.push(f);
            }
            Event::End(_) => {
                let mut f = stack.pop().unwrap();
                remainder(src, &f, out);
                stack.last_mut().unwrap().covered.push(f.range);
                f.covered.clear();
                pool.push(f.covered);
            }
            ev => {
                match ev {
                    Event::Text(_) => {
                        if autolinks && p & (style::LINK | style::IMAGE | mark::CODE_BLOCK) == 0 {
                            text_with_autolinks(src, r.clone(), p, pl, out);
                        } else {
                            push(out, r.clone(), p, pl);
                        }
                    }
                    Event::Code(_) => delimited(src, r.clone(), b'`', p | style::CODE, pl, out),
                    Event::InlineMath(_) => {
                        delimited(src, r.clone(), b'$', p | style::MATH, pl, out)
                    }
                    Event::DisplayMath(_) => {
                        delimited(src, r.clone(), b'$', p | style::MATH_DISPLAY, pl, out)
                    }
                    Event::Html(_) | Event::InlineHtml(_) => {
                        push(out, r.clone(), p | style::HTML, pl)
                    }
                    Event::FootnoteReference(_) => {
                        push(out, r.clone(), p | style::FOOTNOTE_REF, pl)
                    }
                    Event::HardBreak => push(out, r.clone(), p | mark::SYNTAX, pl),
                    Event::Rule => push(out, r.clone(), p | mark::RULE | mark::SYNTAX, pl),
                    Event::TaskListMarker(checked) => {
                        let c = if checked { mark::CHECKED } else { 0 };
                        push(out, r.clone(), p | mark::TASK | mark::SYNTAX | c, pl)
                    }
                    _ => {}
                }
                stack.last_mut().unwrap().covered.push(r);
            }
        }
    }
    let root = stack.pop().unwrap();
    gaps(&root, |g| {
        let t = &src[g.clone()];
        let body = t.trim();
        if !body.is_empty() {
            let s = g.start + (t.len() - t.trim_start().len());
            push(out, s..s + body.len(), root.rest, 0);
        }
    });
    normalize(out, from);
}

fn push(out: &mut Vec<Span>, r: Range<usize>, style: u32, payload: u32) {
    if r.start < r.end && style != 0 {
        out.push(Span {
            start: r.start as u32,
            end: r.end as u32,
            style,
            payload,
        });
    }
}

fn gaps(f: &Frame, mut each: impl FnMut(Range<usize>)) {
    let mut at = f.range.start;
    for c in &f.covered {
        if c.start > at {
            each(at..c.start.min(f.range.end));
        }
        at = at.max(c.end);
    }
    if at < f.range.end {
        each(at..f.range.end);
    }
}

fn remainder(src: &str, f: &Frame, out: &mut Vec<Span>) {
    let text_end = if f.url {
        f.covered.last().map_or_else(
            || {
                let open = if src[f.range.start..].starts_with('!') {
                    2
                } else {
                    1
                };
                (f.range.start + open).min(f.range.end)
            },
            |c| c.end,
        )
    } else {
        usize::MAX
    };
    gaps(f, |g| {
        if g.end <= text_end {
            push(out, g, f.rest, f.payload);
        } else if g.start >= text_end {
            push(out, g, f.rest | mark::URL, f.payload);
        } else {
            push(out, g.start..text_end, f.rest, f.payload);
            push(out, text_end..g.end, f.rest | mark::URL, f.payload);
        }
    });
}

/// Code spans and math: the fence characters on both ends are syntax.
fn delimited(src: &str, r: Range<usize>, fence: u8, style: u32, pl: u32, out: &mut Vec<Span>) {
    let b = &src.as_bytes()[r.clone()];
    let open = b.iter().take_while(|&&c| c == fence).count();
    let close = b[open..].iter().rev().take_while(|&&c| c == fence).count();
    push(out, r.start..r.start + open, style | mark::SYNTAX, pl);
    push(out, r.start + open..r.end - close, style, pl);
    push(out, r.end - close..r.end, style | mark::SYNTAX, pl);
}

fn text_with_autolinks(src: &str, r: Range<usize>, p: u32, pl: u32, out: &mut Vec<Span>) {
    let b = &src.as_bytes()[r.clone()];
    if memchr::memchr2(b'.', b'@', b).is_none() {
        push(out, r, p, pl);
        return;
    }
    let mut c = Content {
        text: src[r.clone()].to_string(),
        ..Content::default()
    };
    crate::autolink::mark(&mut c);
    let mut at = r.start;
    for run in c.runs.iter().filter(|run| run.style & style::LINK != 0) {
        let (s, e) = (r.start + run.start as usize, r.start + run.end as usize);
        push(out, at..s, p, pl);
        push(out, s..e, p | style::LINK, pl);
        at = e;
    }
    push(out, at..r.end, p, pl);
}

fn normalize(out: &mut Vec<Span>, from: usize) {
    out[from..].sort_by_key(|s| (s.start, s.end));
    let mut w = from;
    let mut end = 0;
    for i in from..out.len() {
        let mut s = out[i];
        s.start = s.start.max(end);
        if s.start >= s.end {
            continue;
        }
        end = s.end;
        if w > from {
            let last = &mut out[w - 1];
            if last.end == s.start && last.style == s.style && last.payload == s.payload {
                last.end = s.end;
                continue;
            }
        }
        out[w] = s;
        w += 1;
    }
    out.truncate(w);
}

/// Runs `command` on `src` with the selection `sel` (byte offsets on char boundaries).
pub fn command(
    src: &str,
    sel: Range<usize>,
    command: u32,
    arg: u32,
    url: &str,
    ext: Extensions,
) -> Option<Edit> {
    let (s, e) = (
        sel.start.min(src.len()),
        sel.end.min(src.len()).max(sel.start.min(src.len())),
    );
    match command {
        cmd::STRONG => inline(src, s, e, "**", |t| matches!(t, Tag::Strong), ext),
        cmd::EMPHASIS => inline(src, s, e, "_", |t| matches!(t, Tag::Emphasis), ext),
        cmd::STRIKE => inline(src, s, e, "~~", |t| matches!(t, Tag::Strikethrough), ext),
        cmd::CODE => code_span(src, s, e, ext),
        cmd::LINK => link(src, s, e, url, ext),
        cmd::HEADING => lines(src, s, e, |ls| heading(ls, arg.min(6) as usize)),
        cmd::QUOTE => lines(src, s, e, quote),
        cmd::BULLET => lines(src, s, e, |ls| list(ls, Marker::Bullet)),
        cmd::ORDERED => {
            let first = previous_number(src, s).map_or(1, |n| n + 1);
            lines(src, s, e, |ls| list(ls, Marker::Ordered(first)))
        }
        cmd::TASK => lines(src, s, e, |ls| list(ls, Marker::Task)),
        cmd::CODE_BLOCK => code_block(src, s, e),
        cmd::NEWLINE => newline(src, s, ext),
        cmd::TOGGLE_CHECKED => toggle_checked(src, s),
        cmd::INDENT => lines(src, s, e, |ls| indent(ls, true)),
        cmd::OUTDENT => lines(src, s, e, |ls| indent(ls, false)),
        _ => None,
    }
}

fn replace(start: usize, end: usize, text: String, sel: Range<usize>) -> Option<Edit> {
    Some(Edit {
        start,
        end,
        text,
        sel_start: sel.start,
        sel_end: sel.end,
    })
}

/// Innermost container matching `want` whose source range or content range holds `s..e`;
/// returns (range, content range).
fn find(
    src: &str,
    s: usize,
    e: usize,
    ext: Extensions,
    want: impl Fn(&Tag) -> bool,
) -> Option<(Range<usize>, Range<usize>)> {
    let mut stack: Vec<(bool, Range<usize>, Option<Range<usize>>)> = Vec::new();
    let mut best = None;
    for (ev, r) in Parser::new_ext(src, options(ext)).into_offset_iter() {
        if r.start > e {
            break;
        }
        match ev {
            Event::Start(tag) => stack.push((want(&tag), r, None)),
            Event::End(_) => {
                let (hit, range, inner) = stack.pop().unwrap();
                let inner = inner.unwrap_or(range.start..range.start);
                if let Some(parent) = stack.last_mut() {
                    let p = parent.2.get_or_insert(range.clone());
                    p.end = range.end;
                }
                if hit
                    && range.start <= s
                    && e <= range.end
                    && (inner.start <= s && e <= inner.end || s <= inner.start && inner.end <= e)
                {
                    best = Some((range, inner));
                }
            }
            _ => {
                if let Some(parent) = stack.last_mut() {
                    let p = parent.2.get_or_insert(r.clone());
                    p.end = r.end;
                }
            }
        }
    }
    best
}

fn inside_code_block(src: &str, at: usize, ext: Extensions) -> Option<bool> {
    for (ev, r) in Parser::new_ext(src, options(ext)).into_offset_iter() {
        if let Event::Start(Tag::CodeBlock(kind)) = ev
            && (r.start < at && at < r.end
                || at == r.end && at == src.len() && !src.ends_with('\n'))
        {
            return Some(matches!(kind, CodeBlockKind::Fenced(_)));
        }
        if r.start > at {
            break;
        }
    }
    None
}

fn unwrap(src: &str, outer: Range<usize>, inner: Range<usize>, s: usize, e: usize) -> Option<Edit> {
    let open = inner.start - outer.start;
    let map = |x: usize| x.clamp(inner.start, inner.end) - open;
    replace(
        outer.start,
        outer.end,
        src[inner.clone()].to_string(),
        map(s)..map(e).max(map(s)),
    )
}

fn inline(
    src: &str,
    s: usize,
    e: usize,
    m: &str,
    want: impl Fn(&Tag) -> bool,
    ext: Extensions,
) -> Option<Edit> {
    if let Some((outer, inner)) = find(src, s, e, ext, want) {
        return unwrap(src, outer, inner, s, e);
    }
    let n = m.len();
    if s == e {
        if src[..s].ends_with(m) && src[s..].starts_with(m) {
            return replace(s - n, s + n, String::new(), s - n..s - n);
        }
        return replace(s, s, format!("{m}{m}"), s + n..s + n);
    }
    wrap_lines(src, s, e, m, m)
}

/// Wraps each non-blank line of `s..e`, trimmed, in `open`/`close`.
fn wrap_lines(src: &str, s: usize, e: usize, open: &str, close: &str) -> Option<Edit> {
    let sel = &src[s..e];
    if sel.contains('\n') {
        let wrapped = |l: &str| {
            let t = l.trim();
            t.is_empty()
                || t.len() >= open.len() + close.len() && t.starts_with(open) && t.ends_with(close)
        };
        if sel.split('\n').all(wrapped) {
            let text: Vec<String> = sel
                .split('\n')
                .map(|l| {
                    let t = l.trim();
                    if t.is_empty() {
                        return l.to_string();
                    }
                    let lead = l.len() - l.trim_start().len();
                    let inner = &t[open.len()..t.len() - close.len()];
                    format!("{}{inner}{}", &l[..lead], &l[lead + t.len()..])
                })
                .collect();
            let text = text.join("\n");
            let n = text.len();
            return replace(s, e, text, s..s + n);
        }
    }
    let mut text = String::with_capacity(sel.len() + 8);
    let mut first = None;
    let mut last = 0;
    for (i, line) in sel.split('\n').enumerate() {
        if i > 0 {
            text.push('\n');
        }
        let lead = line.len() - line.trim_start().len();
        let body = line.trim();
        if body.is_empty() {
            text.push_str(line);
            continue;
        }
        text.push_str(&line[..lead]);
        first.get_or_insert(text.len());
        text.push_str(open);
        text.push_str(body);
        text.push_str(close);
        last = text.len();
        text.push_str(&line[lead + body.len()..]);
    }
    let first = first?;
    if sel.contains('\n') {
        let n = text.len();
        return replace(s, e, text, s..s + n);
    }
    replace(s, e, text, s + first + open.len()..s + last - close.len())
}

fn code_span(src: &str, s: usize, e: usize, ext: Extensions) -> Option<Edit> {
    for (ev, r) in Parser::new_ext(src, options(ext)).into_offset_iter() {
        if r.start > e {
            break;
        }
        if let Event::Code(code) = ev
            && r.start <= s
            && e <= r.end
        {
            let b = &src.as_bytes()[r.clone()];
            let open = b.iter().take_while(|&&c| c == b'`').count();
            let inner_start = r.start + open + src[r.start + open..].find(&*code).unwrap_or(0);
            return unwrap(src, r.clone(), inner_start..inner_start + code.len(), s, e);
        }
    }
    if s == e {
        if src[..s].ends_with('`') && src[s..].starts_with('`') {
            return replace(s - 1, s + 1, String::new(), s - 1..s - 1);
        }
        return replace(s, s, "``".into(), s + 1..s + 1);
    }
    let sel = &src[s..e];
    if sel.contains('\n') {
        return code_block(src, s, e);
    }
    let ticks = longest_run(sel, b'`') + 1;
    let fence = "`".repeat(ticks);
    let pad = if ticks > 1 { " " } else { "" };
    wrap_lines(
        src,
        s,
        e,
        &format!("{fence}{pad}"),
        &format!("{pad}{fence}"),
    )
}

fn longest_run(s: &str, c: u8) -> usize {
    let (mut best, mut cur) = (0, 0);
    for &b in s.as_bytes() {
        cur = if b == c { cur + 1 } else { 0 };
        best = best.max(cur);
    }
    best
}

fn link(src: &str, s: usize, e: usize, url: &str, ext: Extensions) -> Option<Edit> {
    if let Some((outer, inner)) = find(src, s, e, ext, |t| matches!(t, Tag::Link { .. })) {
        return unwrap(src, outer, inner, s, e);
    }
    let sel = &src[s..e];
    let looks_like_url = !sel.contains(char::is_whitespace)
        && (sel.starts_with("http://") || sel.starts_with("https://") || sel.starts_with("www."));
    if looks_like_url && url.is_empty() {
        return replace(s, e, format!("[]({sel})"), s + 1..s + 1);
    }
    let dest = if url.is_empty() { "url" } else { url };
    let text = format!("[{sel}]({dest})");
    let sel_range = if url.is_empty() {
        let at = s + sel.len() + 3;
        at..at + 3
    } else if sel.is_empty() {
        s + 1..s + 1
    } else {
        s + text.len()..s + text.len()
    };
    replace(s, e, text, sel_range)
}

/// The line under the selection; a selection ending at the start of a line excludes that line.
fn line_span(src: &str, s: usize, e: usize) -> Range<usize> {
    let ls = src[..s].rfind('\n').map_or(0, |i| i + 1);
    let e = if e > s && src[..e].ends_with('\n') {
        e - 1
    } else {
        e
    };
    let le = src[e.max(ls)..]
        .find('\n')
        .map_or(src.len(), |i| e.max(ls) + i);
    ls..le
}

/// Rewrites every line touched by the selection with `f`, which receives the lines and returns
/// the new lines, or `None` for no change. The selection follows the edits.
fn lines(
    src: &str,
    s: usize,
    e: usize,
    f: impl FnOnce(&[&str]) -> Option<Vec<String>>,
) -> Option<Edit> {
    let span = line_span(src, s, e);
    let old: Vec<&str> = src[span.clone()].split('\n').collect();
    let new = f(&old)?;
    let text = new.join("\n");
    let map = |x: usize| -> usize {
        let mut o = span.start;
        let mut n = span.start;
        for (a, b) in old.iter().zip(&new) {
            if x <= o + a.len() {
                let delta = b.len() as isize - a.len() as isize;
                let col = (x - o) as isize + delta;
                return n + col.clamp(0, b.len() as isize) as usize;
            }
            o += a.len() + 1;
            n += b.len() + 1;
        }
        n - 1
    };
    let (ns, ne) = if s == e {
        let x = map(s);
        (x, x)
    } else {
        (map(s), map(e))
    };
    replace(span.start, span.end, text, ns..ne)
}

/// (leading spaces, end of the `>` markers and their spaces); the end is 0 without markers.
fn split_quote(line: &str) -> (usize, usize) {
    let b = line.as_bytes();
    let indent = b.iter().take_while(|&&c| c == b' ').count();
    let mut i = indent;
    while i < b.len() && b[i] == b'>' {
        i += 1;
        if i < b.len() && b[i] == b' ' {
            i += 1;
        }
        while i < b.len() && b[i] == b' ' && b.get(i + 1) == Some(&b'>') {
            i += 1;
        }
    }
    if i == indent {
        return (indent, 0);
    }
    (indent, i)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Marker {
    Bullet,
    Ordered(u64),
    Task,
}

/// A list marker at `line[at..]`: (kind, delimiter or bullet char, length with its space,
/// task box `[ ] ` length that follows).
fn list_marker(line: &str, at: usize) -> Option<(Marker, u8, usize, usize)> {
    let b = &line.as_bytes()[at..];
    let (kind, delim, len) = match b.first()? {
        c @ (b'-' | b'*' | b'+') => (Marker::Bullet, *c, 1),
        b'0'..=b'9' => {
            let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
            let d = *b.get(digits)?;
            if digits > 9 || !matches!(d, b'.' | b')') {
                return None;
            }
            let n = line[at..at + digits].parse().ok()?;
            (Marker::Ordered(n), d, digits + 1)
        }
        _ => return None,
    };
    match b.get(len) {
        None => return Some((kind, delim, len, 0)),
        Some(b' ' | b'\t') => {}
        _ => return None,
    }
    let len = len + 1;
    let r = &b[len..];
    let task = if r.len() >= 3
        && r[0] == b'['
        && matches!(r[1], b' ' | b'x' | b'X')
        && r[2] == b']'
        && r.get(3).is_none_or(|c| *c == b' ')
    {
        if r.len() > 3 { 4 } else { 3 }
    } else {
        0
    };
    let kind = if task > 0 && kind == Marker::Bullet {
        Marker::Task
    } else {
        kind
    };
    Some((kind, delim, len, task))
}

fn heading(old: &[&str], level: usize) -> Option<Vec<String>> {
    let all = old
        .iter()
        .filter(|l| !l.trim().is_empty())
        .all(|l| atx_level(l) == level);
    Some(
        old.iter()
            .map(|l| {
                let (indent, q) = split_quote(l);
                let body = &l[q..];
                let lv = atx_level(body);
                let rest = if lv > 0 {
                    body[lv..].trim_start_matches([' ', '\t'])
                } else {
                    body
                };
                if level == 0 || all || l.trim().is_empty() && old.len() > 1 {
                    return format!("{}{}", &l[..q.max(indent)], rest);
                }
                format!("{}{} {}", &l[..q], "#".repeat(level), rest)
            })
            .collect(),
    )
}

fn atx_level(line: &str) -> usize {
    let (_, q) = split_quote(line);
    let b = &line.as_bytes()[q..];
    let n = b.iter().take_while(|&&c| c == b'#').count();
    if (1..=6).contains(&n) && b.get(n).is_none_or(|c| *c == b' ' || *c == b'\t') {
        n
    } else {
        0
    }
}

fn quote(old: &[&str]) -> Option<Vec<String>> {
    let quoted = old
        .iter()
        .all(|l| l.trim_start().starts_with('>') || l.trim().is_empty() && old.len() > 1);
    Some(
        old.iter()
            .map(|l| {
                if quoted {
                    let t = l.trim_start();
                    match t.strip_prefix('>') {
                        Some(r) => {
                            let lead = &l[..l.len() - t.len()];
                            format!("{lead}{}", r.strip_prefix(' ').unwrap_or(r))
                        }
                        None => l.to_string(),
                    }
                } else if l.is_empty() {
                    ">".to_string()
                } else {
                    format!("> {l}")
                }
            })
            .collect(),
    )
}

fn list(old: &[&str], want: Marker) -> Option<Vec<String>> {
    let parsed: Vec<_> = old
        .iter()
        .map(|l| {
            let (_, q) = split_quote(l);
            let indent = l[q..].bytes().take_while(|&c| c == b' ').count();
            (q, indent, list_marker(l, q + indent))
        })
        .collect();
    let same = |m: Marker| match (m, want) {
        (Marker::Ordered(_), Marker::Ordered(_)) => true,
        (a, b) => a == b,
    };
    let content: Vec<_> = old
        .iter()
        .zip(&parsed)
        .filter(|(l, _)| !l.trim().is_empty() || old.len() == 1)
        .collect();
    let all = !content.is_empty()
        && content
            .iter()
            .all(|(_, (_, _, m))| m.is_some_and(|(k, ..)| same(k)));
    let mut n = match want {
        Marker::Ordered(n) => n,
        _ => 0,
    };
    Some(
        old.iter()
            .zip(&parsed)
            .map(|(l, &(q, indent, m))| {
                if l.trim().is_empty() && old.len() > 1 {
                    return l.to_string();
                }
                let at = q + indent;
                let body = match m {
                    Some((_, _, len, task)) => &l[at + len + task..],
                    None => &l[at..],
                };
                let prefix = &l[..at];
                if all {
                    return format!("{prefix}{body}");
                }
                let marker = match want {
                    Marker::Bullet => "- ".to_string(),
                    Marker::Task => "- [ ] ".to_string(),
                    Marker::Ordered(_) => {
                        n += 1;
                        format!("{}. ", n - 1)
                    }
                };
                format!("{prefix}{marker}{body}")
            })
            .collect(),
    )
}

/// The number of the ordered item on the line before `s`, at the same indentation.
fn previous_number(src: &str, s: usize) -> Option<u64> {
    let ls = src[..s].rfind('\n')?;
    let prev_start = src[..ls].rfind('\n').map_or(0, |i| i + 1);
    let prev = &src[prev_start..ls];
    let cur = &src[ls + 1..];
    let (_, q) = split_quote(prev);
    let indent = prev[q..].bytes().take_while(|&c| c == b' ').count();
    let (_, cq) = split_quote(cur);
    let cur_indent = cur[cq..].bytes().take_while(|&c| c == b' ').count();
    if indent != cur_indent {
        return None;
    }
    match list_marker(prev, q + indent)? {
        (Marker::Ordered(n), ..) => Some(n),
        _ => None,
    }
}

fn code_block(src: &str, s: usize, e: usize) -> Option<Edit> {
    let mut span = line_span(src, s, e);
    let fenced = |r: Range<usize>| src[r].trim_start().starts_with("```");
    if span.start > 0 && span.end < src.len() {
        let above = src[..span.start - 1].rfind('\n').map_or(0, |i| i + 1)..span.start - 1;
        let below = span.end + 1
            ..src[span.end + 1..]
                .find('\n')
                .map_or(src.len(), |i| span.end + 1 + i);
        if fenced(above.clone()) && src[below.clone()].trim() == "```" && !fenced(span.clone()) {
            span = above.start..below.end;
        }
    }
    let body = &src[span.clone()];
    let ls: Vec<&str> = body.split('\n').collect();
    if ls.len() >= 2 && ls[0].trim_start().starts_with("```") && ls[ls.len() - 1].trim() == "```" {
        let inner = ls[1..ls.len() - 1].join("\n");
        let start = span.start;
        let open = ls[0].len() + 1;
        let ns = s.saturating_sub(start + open).min(inner.len());
        let ne = e.saturating_sub(start + open).min(inner.len()).max(ns);
        return replace(span.start, span.end, inner, start + ns..start + ne);
    }
    let fence = "`".repeat(longest_run(body, b'`').max(2) + 1);
    let lead = if span.start > 0 && !src[..span.start].ends_with("\n\n") && !body.trim().is_empty()
    {
        "\n"
    } else {
        ""
    };
    let text = format!("{lead}{fence}\n{body}\n{fence}");
    let at = span.start + lead.len() + fence.len() + 1;
    replace(
        span.start,
        span.end,
        text,
        at + (s - span.start)..at + (e - span.start),
    )
}

fn newline(src: &str, at: usize, ext: Extensions) -> Option<Edit> {
    if at == 0 || !src[..at].ends_with('\n') {
        return None;
    }
    let prev_end = at - 1;
    let prev_start = src[..prev_end].rfind('\n').map_or(0, |i| i + 1);
    let prev = &src[prev_start..prev_end];
    let (indent, q) = split_quote(prev);
    let quote_prefix = &prev[..q];
    let li = prev[q..].bytes().take_while(|&c| c == b' ').count();
    let marker = list_marker(prev, q + li);
    if marker.is_none() && q == 0 {
        if let Some(true) = inside_code_block(src, prev_end, ext) {
            let ws = prev.len() - prev.trim_start().len();
            return (ws > 0).then(|| Edit {
                start: at,
                end: at,
                text: prev[..ws].to_string(),
                sel_start: at + ws,
                sel_end: at + ws,
            });
        }
        return None;
    }
    if inside_code_block(src, prev_end, ext).is_some() {
        return None;
    }
    match marker {
        Some((kind, delim, len, task)) => {
            let body_at = q + li + len + task;
            if prev[body_at.min(prev.len())..].trim().is_empty() {
                let s = prev_start + q + li;
                return replace(s, at, String::new(), s..s);
            }
            let next = match kind {
                Marker::Ordered(n) => format!("{}{} ", n + 1, delim as char),
                Marker::Task => format!("{} [ ] ", delim as char),
                Marker::Bullet => {
                    if task > 0 {
                        format!("{} [ ] ", delim as char)
                    } else {
                        format!("{} ", delim as char)
                    }
                }
            };
            let text = format!("{quote_prefix}{}{next}", &prev[q..q + li]);
            let n = text.len();
            replace(at, at, text, at + n..at + n)
        }
        None => {
            if prev[q..].trim().is_empty() {
                let s = prev_start + indent;
                return replace(s, at, String::new(), s..s);
            }
            let text = quote_prefix.to_string();
            let n = text.len();
            replace(at, at, text, at + n..at + n)
        }
    }
}

fn toggle_checked(src: &str, at: usize) -> Option<Edit> {
    let span = line_span(src, at, at);
    let line = &src[span.clone()];
    let (_, q) = split_quote(line);
    let li = line[q..].bytes().take_while(|&c| c == b' ').count();
    let (_, _, len, task) = list_marker(line, q + li)?;
    if task == 0 {
        return None;
    }
    let pos = span.start + q + li + len + 1;
    let mark = if src.as_bytes()[pos] == b' ' {
        "x"
    } else {
        " "
    };
    replace(pos, pos + 1, mark.into(), at..at)
}

fn indent(old: &[&str], deeper: bool) -> Option<Vec<String>> {
    let mut changed = false;
    let out = old
        .iter()
        .map(|l| {
            let (_, q) = split_quote(l);
            let li = l[q..].bytes().take_while(|&c| c == b' ').count();
            if list_marker(l, q + li).is_none() {
                return l.to_string();
            }
            changed = true;
            if deeper {
                let width = list_marker(l, q + li).map_or(2, |(_, _, len, _)| len.max(2));
                format!("{}{}{}", &l[..q], " ".repeat(width), &l[q..])
            } else {
                let width = li
                    .min(match list_marker(l, q + li) {
                        Some((Marker::Ordered(_), _, len, _)) => len,
                        _ => 2,
                    })
                    .min(li);
                let width = if width == 0 { li.min(4) } else { width };
                format!("{}{}", &l[..q], &l[q + width..])
            }
        })
        .collect();
    changed.then_some(out)
}

/// The source being composed, kept as UTF-8 for platform bridges that speak UTF-16 offsets.
/// Edits re-highlight from the top-level block before the edit rather than the whole text.
#[derive(Default)]
pub struct Composer {
    src: String,
    ascii: bool,
    spans: Vec<Span>,
    outline: Outline,
    /// Leading spans the last re-walk left untouched.
    kept: usize,
    /// Trailing spans the last re-walk moved rather than rebuilt.
    tail: Option<Tail>,
    len16: usize,
    /// start, end, style, payload per span, in UTF-16 units.
    units: Vec<i32>,
    prev: Vec<i32>,
    pub ext: Option<Extensions>,
}

/// Spans from `new` on are the old spans from `old` on, `udelta` UTF-16 units later.
#[derive(Clone, Copy)]
struct Tail {
    new: usize,
    old: usize,
    udelta: isize,
}

/// What changed between two highlights: spans `prefix..count - suffix` of the new list replace
/// spans `prefix..old_count - suffix` of the old one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub count: usize,
    pub prefix: usize,
    pub suffix: usize,
    /// UTF-16 range of the new text covering the edit and every replaced or added span; views
    /// without span objects reset it before applying the new spans.
    pub dirty: Range<usize>,
}

impl Composer {
    pub fn source(&self) -> &str {
        &self.src
    }

    /// Length of the source in UTF-16 units.
    pub fn len_utf16(&self) -> usize {
        self.len16
    }

    /// Spans as start, end, style, payload in UTF-16 units.
    pub fn spans(&self) -> &[i32] {
        &self.units
    }

    /// The viewer's extensions unless set.
    fn ext(&self) -> Extensions {
        self.ext.unwrap_or_default()
    }

    pub fn set_utf8(&mut self, text: &str) -> Diff {
        let old = utf16_len(self.src.as_bytes());
        self.src.clear();
        self.src.push_str(text);
        self.reset(old)
    }

    pub fn set_utf16(&mut self, text: &[u16]) -> Diff {
        let old = utf16_len(self.src.as_bytes());
        self.src.clear();
        push_utf16(&mut self.src, text);
        self.reset(old)
    }

    fn reset(&mut self, old_units: usize) -> Diff {
        self.ascii = self.src.is_ascii();
        self.spans.clear();
        self.outline = Outline::default();
        self.kept = 0;
        self.tail = None;
        self.len16 = utf16_len(self.src.as_bytes());
        let n = self.src.len();
        self.rehighlight(0, n, 0, 0, old_units, self.len16)
    }

    /// Replaces UTF-16 units `start..old_end` with `text` and re-highlights.
    pub fn edit_utf16(&mut self, start: usize, old_end: usize, text: &[u16]) -> Diff {
        let start = start.min(self.len16);
        let old_end = old_end.clamp(start, self.len16);
        let s = self.byte_at(start);
        let e = self.byte_at(old_end);
        let mut ins = String::with_capacity(text.len());
        push_utf16(&mut ins, text);
        self.src.replace_range(s..e, &ins);
        self.ascii = self.ascii && ins.is_ascii();
        self.len16 = self.len16 + text.len() - (old_end - start);
        let delta = ins.len() as isize - (e - s) as isize;
        self.rehighlight(s, e, delta, start, old_end, start + text.len())
    }

    /// Replaces bytes `start..old_end` with `text` and re-highlights.
    pub fn edit_utf8(&mut self, start: usize, old_end: usize, text: &str) -> Diff {
        let s = self.src.floor_char_boundary(start.min(self.src.len()));
        let e = self
            .src
            .floor_char_boundary(old_end.min(self.src.len()).max(s));
        let us = utf16_len(&self.src.as_bytes()[..s]);
        let ue = us + utf16_len(&self.src.as_bytes()[s..e]);
        self.src.replace_range(s..e, text);
        self.ascii = self.ascii && text.is_ascii();
        self.len16 = self.len16 + utf16_len(text.as_bytes()) - (ue - us);
        let delta = text.len() as isize - (e - s) as isize;
        self.rehighlight(s, e, delta, us, ue, us + utf16_len(text.as_bytes()))
    }

    fn byte_at(&self, units: usize) -> usize {
        if self.ascii {
            units.min(self.src.len())
        } else {
            unit_to_byte(&self.src, units)
        }
    }

    /// Re-highlights after bytes `start..old_end` (old offsets) became `delta` bytes longer;
    /// the UTF-16 edit range feeds the diff.
    fn rehighlight(
        &mut self,
        start: usize,
        old_end: usize,
        delta: isize,
        ustart: usize,
        uold_end: usize,
        unew_end: usize,
    ) -> Diff {
        let blocks = &self.outline.blocks;
        let k = blocks.partition_point(|&b| b as usize <= start);
        let from = if k >= 2 { blocks[k - 2] as usize } else { 0 };
        let after = blocks.partition_point(|&b| b as usize <= old_end);
        let sync = (after + 1 < blocks.len())
            .then(|| (blocks[after] as usize, blocks[after + 1] as usize));
        self.tail = None;
        let udelta = unew_end as isize - uold_end as isize;
        let bounded = sync.is_some_and(|(p, x)| self.reparse_bounded(from, p, x, delta, udelta));
        if !bounded && !self.reparse_from(from) {
            self.reparse_from(0);
        }
        std::mem::swap(&mut self.units, &mut self.prev);
        self.convert_units();
        let same_tail = self.tail.map_or(0, |t| self.spans.len() - t.new);
        diff(
            &self.prev,
            &self.units,
            self.kept,
            same_tail,
            ustart,
            uold_end,
            unew_end,
        )
    }

    /// Spans and outline for `src[from..to]` in absolute offsets. References and footnotes
    /// defined where `outside` holds (old offsets) still resolve inside the range.
    fn walk_range(
        &self,
        from: usize,
        to: usize,
        outside: impl Fn(u32) -> bool,
    ) -> (Vec<Span>, Outline) {
        let o = &self.outline;
        let known: HashSet<String> = o
            .refs
            .iter()
            .filter(|(at, _)| outside(*at))
            .map(|(_, l)| l.clone())
            .collect();
        // Footnote labels never reach the broken-link callback, so definitions elsewhere are
        // restated ahead of the slice; the comment block keeps them from absorbing its first line.
        let mut notes: Vec<&String> = o
            .footnotes
            .iter()
            .filter(|(at, _)| outside(*at))
            .map(|(_, l)| l)
            .collect();
        notes.sort();
        notes.dedup();
        let mut owned = String::new();
        let slice = if notes.is_empty() {
            &self.src[from..to]
        } else {
            for l in notes {
                owned.push_str("[^");
                owned.push_str(l);
                owned.push_str("]: x\n\n");
            }
            owned.push_str("<!-- -->\n\n");
            owned.push_str(&self.src[from..to]);
            &owned
        };
        let skip = (slice.len() - (to - from)) as u32;
        let mut outline = Outline::default();
        let mut spans = Vec::new();
        walk(slice, self.ext(), &known, &mut spans, &mut outline);
        let abs = |x: u32| x - skip + from as u32;
        spans.retain(|sp| sp.end > skip);
        for sp in &mut spans {
            sp.start = abs(sp.start.max(skip));
            sp.end = abs(sp.end);
        }
        outline.blocks.retain(|&b| b >= skip);
        outline.blocks.iter_mut().for_each(|b| *b = abs(*b));
        outline.refs.retain(|(b, _)| *b >= skip);
        outline.refs.iter_mut().for_each(|(b, _)| *b = abs(*b));
        outline.footnotes.retain(|(b, _)| *b >= skip);
        outline.footnotes.iter_mut().for_each(|(b, _)| *b = abs(*b));
        (spans, outline)
    }

    /// Whether definitions in old `[lo, hi)` carry the same labels as `fresh`.
    fn same_defs(&self, lo: usize, hi: usize, fresh: &Outline) -> bool {
        let inside = |at: &u32| (lo..hi).contains(&(*at as usize));
        let labels = |v: &mut dyn Iterator<Item = &String>| {
            let mut l: Vec<String> = v.cloned().collect();
            l.sort();
            l.dedup();
            l
        };
        let o = &self.outline;
        labels(&mut o.refs.iter().filter(|(a, _)| inside(a)).map(|(_, l)| l))
            == labels(&mut fresh.refs.iter().map(|(_, l)| l))
            && labels(
                &mut o
                    .footnotes
                    .iter()
                    .filter(|(a, _)| inside(a))
                    .map(|(_, l)| l),
            ) == labels(&mut fresh.footnotes.iter().map(|(_, l)| l))
    }

    /// Drops spans from `from` on, clipping the one that crosses it, and appends `fresh`,
    /// merging across the seam as a single walk would.
    fn splice_spans(&mut self, from: usize, fresh: impl IntoIterator<Item = Span>) {
        let keep = self.spans.partition_point(|sp| (sp.start as usize) < from);
        self.spans.truncate(keep);
        if let Some(last) = self.spans.last_mut() {
            last.end = last.end.min(from as u32);
        }
        self.kept = keep.saturating_sub(1);
        let mut fresh = fresh.into_iter();
        if let Some(first) = fresh.next() {
            match self.spans.last_mut() {
                Some(last)
                    if last.end == first.start
                        && last.style == first.style
                        && last.payload == first.payload =>
                {
                    last.end = first.end
                }
                _ => self.spans.push(first),
            }
        }
        self.spans.extend(fresh);
    }

    /// Re-walks `src[from..]`; returns false, changing nothing, when the edit added or removed a
    /// definition that text before `from` may refer to.
    fn reparse_from(&mut self, from: usize) -> bool {
        let (fresh, outline) = self.walk_range(from, self.src.len(), |at| (at as usize) < from);
        if from > 0 && !self.same_defs(from, usize::MAX, &outline) {
            return false;
        }
        self.splice_spans(from, fresh);
        let o = &mut self.outline;
        o.blocks
            .truncate(o.blocks.partition_point(|&b| (b as usize) < from));
        o.blocks.extend(outline.blocks);
        o.refs.retain(|(at, _)| (*at as usize) < from);
        o.refs.extend(outline.refs);
        o.footnotes.retain(|(f, _)| (*f as usize) < from);
        o.footnotes.extend(outline.footnotes);
        true
    }

    /// Re-walks `src[from..]` only up to old block `x`, when the walk restarts at old block `p`
    /// (the first after the edit) exactly as before and the block `p..x` comes out the same:
    /// everything from `p` on is then the old highlight moved by `delta`. Returns false,
    /// changing nothing, otherwise.
    fn reparse_bounded(
        &mut self,
        from: usize,
        p: usize,
        x: usize,
        delta: isize,
        udelta: isize,
    ) -> bool {
        let mv = |v: usize| (v as isize + delta) as usize;
        let (p2, x2) = (mv(p), mv(x));
        // A metadata fence, even inside a container, looks ahead for its closer past `x`.
        if self.ext().has(Extensions::METADATA_BLOCKS) {
            let r = &self.src.as_bytes()[from..x2];
            if memchr::memmem::find(r, b"---").is_some()
                || memchr::memmem::find(r, b"+++").is_some()
            {
                return false;
            }
        }
        let (fresh, outline) =
            self.walk_range(from, x2, |at| (at as usize) < from || at as usize >= x);
        if outline.blocks.binary_search(&(p2 as u32)).is_err()
            || fresh
                .iter()
                .any(|sp| (sp.start as usize) < p2 && sp.end as usize > p2)
            || !self.same_defs(from, x, &outline)
        {
            return false;
        }
        let ip = self.spans.partition_point(|sp| (sp.start as usize) < p);
        let ix = self.spans.partition_point(|sp| (sp.start as usize) < x);
        let split = fresh.partition_point(|sp| (sp.start as usize) < p2);
        let moved = |sp: &Span| Span {
            start: mv(sp.start as usize) as u32,
            end: mv(sp.end as usize) as u32,
            ..*sp
        };
        if fresh[split..].len() != ix - ip
            || !fresh[split..]
                .iter()
                .zip(&self.spans[ip..ix])
                .all(|(a, b)| *a == moved(b))
        {
            return false;
        }
        let mut tail: Vec<Span> = self.spans[ip..].iter().map(moved).collect();
        let mut old_index = ip;
        let mut head = fresh;
        head.truncate(split);
        if let (Some(last), Some(first)) = (head.last_mut(), tail.first())
            && last.end == first.start
            && last.style == first.style
            && last.payload == first.payload
        {
            last.end = first.end;
            tail.remove(0);
            old_index += 1;
        }
        self.splice_spans(from, head);
        let new_index = self.spans.len();
        self.spans.extend(tail);
        self.tail = Some(Tail {
            new: new_index,
            old: old_index,
            udelta,
        });
        let mvo = |v: u32| mv(v as usize) as u32;
        let o = &mut self.outline;
        let moved_blocks: Vec<u32> = o
            .blocks
            .iter()
            .filter(|&&b| b as usize >= p)
            .map(|&b| mvo(b))
            .collect();
        o.blocks.retain(|&b| (b as usize) < from);
        o.blocks
            .extend(outline.blocks.into_iter().filter(|&b| (b as usize) < p2));
        o.blocks.extend(moved_blocks);
        for (old, fresh) in [
            (&mut o.refs, outline.refs),
            (&mut o.footnotes, outline.footnotes),
        ] {
            let moved: Vec<(u32, String)> = old
                .iter()
                .filter(|(b, _)| *b as usize >= p)
                .map(|(b, l)| (mvo(*b), l.clone()))
                .collect();
            old.retain(|(b, _)| (*b as usize) < from);
            old.extend(fresh.into_iter().filter(|(b, _)| (*b as usize) < p2));
            old.extend(moved);
        }
        true
    }

    /// Converts spans to UTF-16, reusing the previous conversion of the untouched ones.
    fn convert_units(&mut self) {
        let kept = self.kept.min(self.prev.len() / 4);
        self.units.clear();
        self.units.extend_from_slice(&self.prev[..kept * 4]);
        let b = self.src.as_bytes();
        let ascii = self.ascii;
        let (mut byte, mut unit) = match kept {
            0 => (0usize, 0usize),
            k => (
                self.spans[k - 1].end as usize,
                self.prev[(k - 1) * 4 + 1] as usize,
            ),
        };
        let mut to_unit = |x: usize| -> i32 {
            if ascii {
                return x as i32;
            }
            unit += utf16_len(&b[byte..x]);
            byte = x;
            unit as i32
        };
        let fresh_end = self.tail.map_or(self.spans.len(), |t| t.new);
        for s in &self.spans[kept..fresh_end] {
            let a = to_unit(s.start as usize);
            let z = to_unit(s.end as usize);
            self.units
                .extend_from_slice(&[a, z, s.style as i32, s.payload as i32]);
        }
        if let Some(t) = self.tail {
            let d = t.udelta as i32;
            for u in self.prev[t.old * 4..].chunks_exact(4) {
                self.units
                    .extend_from_slice(&[u[0] + d, u[1] + d, u[2], u[3]]);
            }
        }
    }

    /// Runs a command with the selection in UTF-16 units; the edit comes back in UTF-16 units.
    pub fn command_utf16(
        &self,
        sel_start: usize,
        sel_end: usize,
        command: u32,
        arg: u32,
        url: &str,
    ) -> Option<Edit> {
        let s = self.byte_at(sel_start);
        let e = self.byte_at(sel_end.max(sel_start));
        let ed = self::command(&self.src, s..e, command, arg, url, self.ext())?;
        let b = self.src.as_bytes();
        let start = utf16_len(&b[..ed.start]);
        let end = start + utf16_len(&b[ed.start..ed.end]);
        let inserted = utf16_len(ed.text.as_bytes());
        let new_unit = |x: usize| -> usize {
            if x <= ed.start {
                utf16_len(&b[..x])
            } else if x <= ed.start + ed.text.len() {
                start + utf16_len(&ed.text.as_bytes()[..x - ed.start])
            } else {
                let old = x - ed.text.len() + (ed.end - ed.start);
                start + inserted + utf16_len(&b[ed.end..old])
            }
        };
        Some(Edit {
            start,
            end,
            sel_start: new_unit(ed.sel_start),
            sel_end: new_unit(ed.sel_end),
            text: ed.text,
        })
    }

    /// Like `command_utf16`, with byte offsets.
    pub fn command(
        &self,
        sel_start: usize,
        sel_end: usize,
        command: u32,
        arg: u32,
        url: &str,
    ) -> Option<Edit> {
        let s = self.src.floor_char_boundary(sel_start.min(self.src.len()));
        let e = self
            .src
            .floor_char_boundary(sel_end.min(self.src.len()).max(s));
        self::command(&self.src, s..e, command, arg, url, self.ext())
    }
}

/// Spans that ended by `start`, or began at `old_end` or later and only moved with the edit,
/// are left out, so views restyle only what changed. Offsets are UTF-16 units.
fn diff(
    old: &[i32],
    new: &[i32],
    same: usize,
    same_tail: usize,
    start: usize,
    old_end: usize,
    new_end: usize,
) -> Diff {
    let (on, nn) = (old.len() / 4, new.len() / 4);
    let mut prefix = same.min(on).min(nn);
    while prefix < on.min(nn) {
        let (a, b) = (
            &old[prefix * 4..prefix * 4 + 4],
            &new[prefix * 4..prefix * 4 + 4],
        );
        if a != b || a[1] as usize > start {
            break;
        }
        prefix += 1;
    }
    let delta = new_end as i64 - old_end as i64;
    let mut suffix = same_tail.min(on.min(nn) - prefix);
    while suffix < on.min(nn) - prefix {
        let (i, j) = ((on - 1 - suffix) * 4, (nn - 1 - suffix) * 4);
        let (a, b) = (&old[i..i + 4], &new[j..j + 4]);
        if (a[0] as usize) < old_end
            || a[0] as i64 + delta != b[0] as i64
            || a[1] as i64 + delta != b[1] as i64
            || a[2..] != b[2..]
        {
            break;
        }
        suffix += 1;
    }
    let map = |x: usize| {
        if x <= start {
            x
        } else if x >= old_end {
            (x as i64 + delta) as usize
        } else {
            new_end
        }
    };
    let (mut lo, mut hi) = (start, new_end);
    for a in old[prefix * 4..(on - suffix) * 4].chunks_exact(4) {
        lo = lo.min(map(a[0] as usize));
        hi = hi.max(map(a[1] as usize));
    }
    for b in new[prefix * 4..(nn - suffix) * 4].chunks_exact(4) {
        lo = lo.min(b[0] as usize);
        hi = hi.max(b[1] as usize);
    }
    Diff {
        count: nn,
        prefix,
        suffix,
        dirty: lo..hi,
    }
}

fn unit_to_byte(s: &str, units: usize) -> usize {
    let b = s.as_bytes();
    let (mut at, mut u) = (0, 0);
    while at + 64 <= b.len() {
        let end = s.floor_char_boundary(at + 64);
        let n = utf16_len(&b[at..end]);
        if u + n > units {
            break;
        }
        u += n;
        at = end;
    }
    for (i, c) in s[at..].char_indices() {
        if u >= units {
            return at + i;
        }
        u += c.len_utf16();
    }
    s.len()
}
