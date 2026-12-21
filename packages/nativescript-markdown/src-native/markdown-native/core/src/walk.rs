use crate::model::*;
use pulldown_cmark::{
    BlockQuoteKind, BrokenLink, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd,
};
use rustc_hash::FxHashMap;
use std::ops::Range;
use xxhash_rust::xxh3::{Xxh3, xxh3_64};

pub const CODE_CHUNK_LINES: u32 = 128;

/// Mixed into a code chunk's hash so a change in the lexer state it starts in redraws it.
#[inline]
pub fn code_state_hash(state: u32) -> u64 {
    (state as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}
pub const TABLE_CHUNK_ROWS: u32 = 64;

pub type RefMap = FxHashMap<String, (String, String)>;

pub(crate) fn normalize_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut space = false;
    for c in label.trim().chars() {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        for l in c.to_lowercase() {
            out.push(l);
        }
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct Top {
    pub start: usize,
    pub first_leaf: usize,
}

pub struct RefDef {
    pub label: String,
    pub dest: String,
    pub title: String,
    pub span: Range<usize>,
}

#[derive(Default)]
pub struct WalkOut {
    pub leaves: Vec<LeafDesc>,
    pub tops: Vec<Top>,
    pub contents: Vec<(usize, Content)>,
    pub refdefs: Vec<RefDef>,
    pub unresolved: Vec<(usize, String)>,
    /// Line starts of items in top-level lists.
    pub items: Vec<usize>,
}

pub enum Want<'a> {
    None,
    All,
    Range(Range<usize>),
    List(&'a [usize]),
}

impl Want<'_> {
    #[inline]
    fn has(&self, i: usize) -> bool {
        match self {
            Want::None => false,
            Want::All => true,
            Want::Range(r) => r.contains(&i),
            Want::List(l) => l.binary_search(&i).is_ok(),
        }
    }
}

enum Frame {
    Quote {
        alert: u8,
    },
    List {
        ordered: bool,
        next: u64,
    },
    Item {
        number: u32,
        ordered: bool,
        task: Option<bool>,
        leaves: u32,
    },
    Footnote {
        leaves: u32,
    },
    Other,
}

struct LeafBuild {
    kind: u8,
    level: u8,
    flags: u16,
    start: usize,
    end: usize,
    lines: u32,
    only_display_math: bool,
    has_inline: bool,
    links: u64,
    code_hash: Option<Box<Xxh3>>,
    /// Lexer state where this code chunk starts.
    code_state: u32,
    content: Option<ContentBuilder>,
}

#[derive(Default)]
struct ContentBuilder {
    c: Content,
    cell_start: u32,
}

impl ContentBuilder {
    #[inline]
    fn push(&mut self, s: &str, style: u32, payload: u32) {
        if s.is_empty() {
            return;
        }
        let start = self.c.text.len() as u32;
        self.c.text.push_str(s);
        let end = self.c.text.len() as u32;
        if style == 0 {
            return;
        }
        if let Some(last) = self.c.runs.last_mut()
            && last.end == start
            && last.style == style
            && last.payload == payload
        {
            last.end = end;
            return;
        }
        self.c.runs.push(Run {
            start,
            end,
            style,
            payload,
        });
    }
}

struct Inline {
    counts: [u16; 14],
    bits: u32,
    payload: Vec<u32>,
}

impl Inline {
    fn new() -> Self {
        Inline {
            counts: [0; 14],
            bits: 0,
            payload: Vec::new(),
        }
    }
    #[inline]
    fn bit(style: u32) -> usize {
        style.trailing_zeros() as usize
    }
    fn on(&mut self, style: u32) {
        self.counts[Self::bit(style)] += 1;
        self.bits |= style;
    }
    fn off(&mut self, style: u32) {
        let c = &mut self.counts[Self::bit(style)];
        *c = c.saturating_sub(1);
        if *c == 0 {
            self.bits &= !style;
        }
    }
    #[inline]
    fn style(&self) -> u32 {
        self.bits
    }
    #[inline]
    fn payload(&self) -> u32 {
        self.payload.last().copied().unwrap_or(0)
    }
}

fn html_tag_style(tag: &str) -> Option<(u32, bool)> {
    let t = tag
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_end_matches('/');
    let (close, name) = match t.strip_prefix('/') {
        Some(n) => (true, n),
        None => (false, t),
    };
    let name = name.split(|c: char| c.is_whitespace()).next().unwrap_or("");
    let style = match name.to_ascii_lowercase().as_str() {
        "b" | "strong" => style::STRONG,
        "i" | "em" => style::EMPHASIS,
        "u" | "ins" => style::UNDERLINE,
        "s" | "del" | "strike" => style::STRIKE,
        "sub" => style::SUBSCRIPT,
        "sup" => style::SUPERSCRIPT,
        "code" | "kbd" | "samp" => style::CODE,
        "mark" => style::MARK,
        _ => return None,
    };
    Some((style, close))
}

fn is_br(tag: &str) -> bool {
    let t = tag
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_end_matches('/')
        .trim();
    t.eq_ignore_ascii_case("br")
}

#[inline]
pub(crate) fn hash(bytes: &[u8]) -> u64 {
    xxh3_64(bytes)
}

fn line_start(text: &str, pos: usize) -> usize {
    match memchr::memrchr(b'\n', &text.as_bytes()[..pos]) {
        Some(i) => i + 1,
        None => 0,
    }
}

/// New-style footnotes leave undefined `[^label]` as text.
fn mark_footnote_refs(c: &mut Content) {
    let bytes = c.text.as_bytes();
    if memchr::memmem::find(bytes, b"[^").is_none() {
        return;
    }
    let mut found: Vec<(u32, u32)> = Vec::new();
    let mut i = 0;
    while let Some(off) = memchr::memmem::find(&bytes[i..], b"[^") {
        let s = i + off;
        let mut e = s + 2;
        while e < bytes.len()
            && bytes[e] != b']'
            && !bytes[e].is_ascii_whitespace()
            && bytes[e] != b'['
        {
            e += 1;
        }
        if e < bytes.len() && bytes[e] == b']' && e > s + 2 {
            let inside_styled = c.runs.iter().any(|r| {
                (r.start as usize) < e + 1
                    && (r.end as usize) > s
                    && r.style & (style::CODE | style::MATH | style::LINK | style::FOOTNOTE_REF)
                        != 0
            });
            if !inside_styled {
                found.push((s as u32, (e + 1) as u32));
            }
            i = e + 1;
        } else {
            i = s + 2;
        }
    }
    if found.is_empty() {
        return;
    }
    let cut: Vec<(u32, u32)> = found
        .iter()
        .flat_map(|&(s, e)| [(s, s + 2), (e - 1, e)])
        .collect();
    let labels: Vec<String> = found
        .iter()
        .map(|&(s, e)| c.text[(s + 2) as usize..(e - 1) as usize].to_string())
        .collect();
    remove_ranges(c, &cut);
    for (&(s, e), url) in found.iter().zip(labels) {
        let idx = c.links.len() as u32;
        c.links.push(LinkTarget {
            url,
            title: String::new(),
        });
        split_insert_run(
            &mut c.runs,
            Run {
                start: shift_pos(&cut, s),
                end: shift_pos(&cut, e),
                style: style::FOOTNOTE_REF,
                payload: idx,
            },
        );
    }
}

/// Where `pos` lands once the sorted `cut` ranges are removed.
pub(crate) fn shift_pos(cut: &[(u32, u32)], pos: u32) -> u32 {
    let mut removed = 0;
    for &(a, b) in cut {
        if pos <= a {
            break;
        }
        removed += pos.min(b) - a;
    }
    pos - removed
}

/// Removes the sorted, disjoint `cut` ranges from the text, moving runs and table cells with it.
pub(crate) fn remove_ranges(c: &mut Content, cut: &[(u32, u32)]) {
    let gone: u32 = cut.iter().map(|&(a, b)| b - a).sum();
    let mut text = String::with_capacity(c.text.len() - gone as usize);
    let mut at = 0usize;
    for &(a, b) in cut {
        text.push_str(&c.text[at..a as usize]);
        at = b as usize;
    }
    text.push_str(&c.text[at..]);
    c.text = text;
    for r in c.runs.iter_mut() {
        r.start = shift_pos(cut, r.start);
        r.end = shift_pos(cut, r.end);
    }
    c.runs.retain(|r| r.end > r.start);
    if let Some(t) = c.table.as_mut() {
        for cell in t.cells.iter_mut() {
            cell.start = shift_pos(cut, cell.start);
            cell.end = shift_pos(cut, cell.end);
        }
    }
}

/// Numbers links by first use so content does not depend on the order they were found in.
fn canonical_links(c: &mut Content) {
    const LINKED: u32 = style::HAS_PAYLOAD;
    if c.links.is_empty() {
        return;
    }
    let mut next = 0u32;
    let mut seen = 0u64;
    let in_order = c.links.len() <= 64
        && c.runs.iter().filter(|r| r.style & LINKED != 0).all(|r| {
            let bit = 1u64 << r.payload;
            if seen & bit != 0 {
                return true;
            }
            seen |= bit;
            next += 1;
            r.payload == next - 1
        });
    if in_order && next as usize == c.links.len() {
        return;
    }
    let mut map = vec![u32::MAX; c.links.len()];
    let mut order = Vec::with_capacity(c.links.len());
    for r in &mut c.runs {
        if r.style & LINKED != 0 {
            let p = r.payload as usize;
            if map[p] == u32::MAX {
                map[p] = order.len() as u32;
                order.push(p);
            }
            r.payload = map[p];
        }
    }
    let mut old: Vec<Option<LinkTarget>> = c.links.drain(..).map(Some).collect();
    c.links = order.into_iter().filter_map(|p| old[p].take()).collect();
}

pub(crate) fn split_insert_run(runs: &mut Vec<Run>, new: Run) {
    let mut out = Vec::with_capacity(runs.len() + 2);
    let mut placed = false;
    for r in runs.drain(..) {
        if r.end <= new.start || r.start >= new.end {
            if !placed && r.start >= new.end {
                out.push(new);
                placed = true;
            }
            out.push(r);
            continue;
        }
        if r.start < new.start {
            out.push(Run {
                end: new.start,
                ..r
            });
        }
        if !placed {
            out.push(Run {
                style: r.style | new.style,
                payload: new.payload,
                ..new
            });
            placed = true;
        }
        if r.end > new.end {
            out.push(Run {
                start: new.end,
                ..r
            });
        }
    }
    if !placed {
        out.push(new);
    }
    *runs = out;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extensions(pub u32);

impl Extensions {
    #[inline]
    pub fn has(self, f: u32) -> bool {
        self.0 & f != 0
    }
}

impl Default for Extensions {
    fn default() -> Self {
        Extensions(Self::DEFAULT)
    }
}

pub fn options(ext: Extensions) -> Options {
    let map = [
        (Extensions::TABLES, Options::ENABLE_TABLES),
        (Extensions::FOOTNOTES, Options::ENABLE_FOOTNOTES),
        (Extensions::STRIKETHROUGH, Options::ENABLE_STRIKETHROUGH),
        (Extensions::TASKLISTS, Options::ENABLE_TASKLISTS),
        (Extensions::MATH, Options::ENABLE_MATH),
        (Extensions::ALERTS, Options::ENABLE_GFM),
        (
            Extensions::HEADING_ATTRIBUTES,
            Options::ENABLE_HEADING_ATTRIBUTES,
        ),
        (Extensions::SUPERSCRIPT, Options::ENABLE_SUPERSCRIPT),
        (Extensions::SUBSCRIPT, Options::ENABLE_SUBSCRIPT),
        (
            Extensions::DEFINITION_LISTS,
            Options::ENABLE_DEFINITION_LIST,
        ),
        (Extensions::WIKILINKS, Options::ENABLE_WIKILINKS),
        (
            Extensions::SMART_PUNCTUATION,
            Options::ENABLE_SMART_PUNCTUATION,
        ),
        (
            Extensions::METADATA_BLOCKS,
            Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
                | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS,
        ),
    ];
    let mut o = Options::empty();
    for (f, opt) in map {
        if ext.has(f) {
            o |= opt;
        }
    }
    o
}

struct Walker<'w> {
    text: &'w str,
    ext: Extensions,
    want: Want<'w>,
    out: WalkOut,
    frames: Vec<Frame>,
    depth: u32,
    leaf: Option<LeafBuild>,
    inline: Inline,
    table_row: u32,
    table_col: u32,
    table_aligns: Vec<u8>,
    table_split: bool,
    in_table_head: bool,
    in_image: u32,
    /// Content length where each open image's alt text starts.
    image_at: Vec<usize>,
    code_lang: Option<String>,
    lexer: Option<&'static crate::highlight::Lang>,
    lex_state: u32,
    /// Text of a code chunk that has no content built.
    lex_buf: String,
    skip_head: bool,
}

impl<'w> Walker<'w> {
    fn containers(&self) -> Containers {
        let mut v = Containers::new();
        let mut depth: u16 = 0;
        for f in &self.frames {
            match f {
                Frame::Quote { alert } => {
                    v.push(Container {
                        kind: container::QUOTE,
                        flags: alert << crate::schema::ALERT_SHIFT,
                        depth,
                        number: 0,
                    });
                    depth += 1;
                }
                Frame::Item {
                    number,
                    ordered,
                    task,
                    leaves,
                } => {
                    let mut flags = 0;
                    if *ordered {
                        flags |= container_flags::ORDERED;
                    }
                    if *leaves == 0 {
                        flags |= container_flags::FIRST;
                    }
                    if let Some(checked) = task {
                        flags |= container_flags::TASK;
                        if *checked {
                            flags |= container_flags::CHECKED;
                        }
                    }
                    v.push(Container {
                        kind: container::LIST_ITEM,
                        flags,
                        depth,
                        number: *number,
                    });
                    depth += 1;
                }
                Frame::Footnote { leaves } => {
                    let flags = if *leaves == 0 {
                        container_flags::FIRST
                    } else {
                        0
                    };
                    v.push(Container {
                        kind: container::FOOTNOTE,
                        flags,
                        depth,
                        number: 0,
                    });
                    depth += 1;
                }
                _ => {}
            }
        }
        v
    }

    fn begin_leaf(&mut self, kind: u8, level: u8, flags: u16, start: usize, end: usize) {
        let idx = self.out.leaves.len();
        let content = if self.want.has(idx) {
            Some(ContentBuilder::default())
        } else {
            None
        };
        self.leaf = Some(LeafBuild {
            kind,
            level,
            flags,
            start,
            end,
            lines: 0,
            only_display_math: false,
            has_inline: false,
            links: 0,
            code_hash: if kind == kind::CODE {
                Some(Box::default())
            } else {
                None
            },
            code_state: self.lex_state,
            content,
        });
    }

    fn end_leaf(&mut self) {
        let Some(mut b) = self.leaf.take() else {
            return;
        };
        if b.kind == kind::CODE
            && let Some(lang) = self.lexer
        {
            // Off-screen chunks are lexed only for the state the next chunk starts in.
            if let Some(cb) = b.content.as_mut() {
                self.lex_state =
                    crate::highlight::lex(lang, &cb.c.text, b.code_state, 0, Some(&mut cb.c.runs));
            } else if b.flags & leaf_flags::LAST_CHUNK == 0 {
                self.lex_state = crate::highlight::lex(lang, &self.lex_buf, b.code_state, 0, None);
            }
            self.lex_buf.clear();
        }
        if b.kind == kind::PARAGRAPH && b.only_display_math {
            b.kind = kind::MATH;
        }
        let containers = self.containers();
        for f in self.frames.iter_mut().rev() {
            match f {
                Frame::Item { leaves, .. } | Frame::Footnote { leaves } => {
                    *leaves += 1;
                    break;
                }
                _ => {}
            }
        }
        let mut end = b.end.max(b.start).min(self.text.len());
        if b.kind != kind::CODE {
            let t = self.text.as_bytes();
            while end > b.start && matches!(t[end - 1], b'\n' | b'\r' | b' ' | b'\t') {
                end -= 1;
            }
        }
        let idx = self.out.leaves.len();
        self.out.leaves.push(LeafDesc {
            kind: b.kind,
            level: b.level,
            flags: b.flags,
            containers,
            start: b.start,
            end,
            lines: b.lines,
            hash: match b.code_hash {
                Some(h) => {
                    h.digest()
                        ^ self
                            .code_lang
                            .as_deref()
                            .map_or(0, |l| hash(l.as_bytes()).rotate_left(7))
                        ^ code_state_hash(b.code_state)
                }
                None => hash(&self.text.as_bytes()[b.start..end]) ^ b.links,
            },
        });
        if let Some(mut cb) = b.content.take() {
            if b.kind != kind::CODE && b.kind != kind::HTML {
                if self.ext.has(Extensions::FOOTNOTES) {
                    mark_footnote_refs(&mut cb.c);
                }
                if self.ext.has(Extensions::SPOILERS) {
                    crate::social::spoilers(&mut cb.c);
                }
                if self.ext.has(Extensions::AUTOLINKS) {
                    crate::autolink::mark(&mut cb.c);
                }
                if self.ext.has(Extensions::MENTIONS) {
                    crate::social::mentions(&mut cb.c);
                }
                canonical_links(&mut cb.c);
            }
            self.out.contents.push((idx, cb.c));
        }
    }

    fn content_len(&self) -> usize {
        self.leaf
            .as_ref()
            .and_then(|l| l.content.as_ref())
            .map_or(0, |c| c.c.text.len())
    }

    fn ensure_implicit(&mut self, range: &Range<usize>) {
        if self.leaf.is_none() {
            self.begin_leaf(
                kind::PARAGRAPH,
                0,
                leaf_flags::TIGHT,
                range.start,
                range.end,
            );
        }
    }

    fn top_start(&mut self, pos: usize) {
        if self.depth == 0 {
            self.out.tops.push(Top {
                start: line_start(self.text, pos),
                first_leaf: self.out.leaves.len(),
            });
        }
    }

    fn inline_text(&mut self, s: &str, range: &Range<usize>, extra: u32) {
        if self.skip_head && self.in_table_head {
            return;
        }
        self.ensure_implicit(range);
        let style = self.inline.style() | extra;
        let payload = self.inline.payload();
        let leaf = self.leaf.as_mut().unwrap();
        leaf.end = leaf.end.max(range.end);
        if extra == style::MATH_DISPLAY {
            leaf.only_display_math = !leaf.has_inline && leaf.kind == kind::PARAGRAPH;
        } else if leaf.only_display_math && !s.trim().is_empty() {
            leaf.only_display_math = false;
        }
        leaf.has_inline = true;
        if let Some(cb) = leaf.content.as_mut() {
            cb.push(s, style, payload);
        }
    }

    fn code_text(&mut self, s: &str, range: &Range<usize>) {
        let exact = s.len() == range.len();
        let mut rest = s;
        let mut off = range.start;
        while !rest.is_empty() {
            if self.leaf.as_ref().unwrap().lines >= CODE_CHUNK_LINES {
                self.split_code_chunk(off);
            }
            let leaf = self.leaf.as_mut().unwrap();
            let room = CODE_CHUNK_LINES - leaf.lines;
            let mut taken = rest.len();
            let mut nl = 0u32;
            for pos in memchr::memchr_iter(b'\n', rest.as_bytes()) {
                nl += 1;
                if nl == room {
                    taken = pos + 1;
                    break;
                }
            }
            let (piece, tail) = rest.split_at(taken);
            leaf.lines += nl;
            if exact {
                if leaf.end <= leaf.start {
                    leaf.start = off;
                }
                leaf.end = off + piece.len();
            } else {
                leaf.end = leaf.end.max(range.end);
            }
            if let Some(h) = leaf.code_hash.as_mut() {
                h.update(piece.as_bytes());
            }
            if let Some(cb) = leaf.content.as_mut() {
                cb.push(piece, 0, 0);
            }
            if self.lexer.is_some() && leaf.content.is_none() {
                self.lex_buf.push_str(piece);
            }
            off += piece.len();
            rest = tail;
        }
    }

    fn split_code_chunk(&mut self, at: usize) {
        let flags = self.leaf.as_ref().unwrap().flags & !leaf_flags::FIRST_CHUNK;
        let lang = self.code_lang.clone();
        self.end_leaf();
        self.begin_leaf(kind::CODE, 0, flags, at, at);
        if let Some(cb) = self.leaf.as_mut().unwrap().content.as_mut() {
            cb.c.lang = lang;
        }
    }
}

pub struct WalkCtx<'a> {
    pub refs: &'a RefMap,
    pub ext: Extensions,
    /// The text starts with a synthesized table header that must not be emitted.
    pub skip_table_head: bool,
}

pub fn walk(text: &str, ctx: &WalkCtx, want: Want) -> WalkOut {
    let mut unresolved: Vec<(usize, String)> = Vec::new();
    let refs = ctx.refs;
    let callback = |link: BrokenLink<'_>| -> Option<(CowStr<'_>, CowStr<'_>)> {
        let key = normalize_label(&link.reference);
        match refs.get(&key) {
            Some((dest, title)) => Some((CowStr::from(dest.clone()), CowStr::from(title.clone()))),
            None => {
                unresolved.push((link.span.start, key));
                None
            }
        }
    };
    let parser = Parser::new_with_broken_link_callback(text, options(ctx.ext), Some(callback));
    let mut iter = parser.into_offset_iter();
    let mut w = Walker {
        text,
        ext: ctx.ext,
        want,
        out: WalkOut::default(),
        frames: Vec::with_capacity(8),
        depth: 0,
        leaf: None,
        inline: Inline::new(),
        table_row: 0,
        table_col: 0,
        table_aligns: Vec::new(),
        table_split: false,
        in_table_head: false,
        in_image: 0,
        image_at: Vec::new(),
        code_lang: None,
        lexer: None,
        lex_state: 0,
        lex_buf: String::new(),
        skip_head: ctx.skip_table_head,
    };
    for (label, def) in iter.reference_definitions().iter() {
        w.out.refdefs.push(RefDef {
            label: normalize_label(label),
            dest: def.dest.to_string(),
            title: def.title.as_deref().unwrap_or("").to_string(),
            span: def.span.clone(),
        });
    }
    for (event, range) in &mut iter {
        w.event(event, range);
    }
    w.end_leaf();
    drop(iter);
    let mut out = w.out;
    out.unresolved = unresolved;
    out
}

impl<'w> Walker<'w> {
    fn event(&mut self, event: Event<'_>, range: Range<usize>) {
        if let Some(l) = self.leaf.as_mut()
            && matches!(
                event,
                Event::Start(_) | Event::End(_) | Event::TaskListMarker(_)
            )
            && range.start >= l.start
        {
            l.end = l.end.max(range.end);
        }
        match event {
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag, range),
            Event::Text(s) => {
                if self.leaf.as_ref().is_some_and(|l| l.kind == kind::CODE) {
                    self.code_text(&s, &range);
                } else if self.leaf.as_ref().is_some_and(|l| l.kind == kind::HTML) {
                    let leaf = self.leaf.as_mut().unwrap();
                    leaf.end = leaf.end.max(range.end);
                    if let Some(cb) = leaf.content.as_mut() {
                        cb.push(&s, 0, 0);
                    }
                } else {
                    self.inline_text(&s, &range, 0);
                }
            }
            Event::Code(s) => self.inline_text(&s, &range, style::CODE),
            Event::InlineMath(s) => self.inline_text(&s, &range, style::MATH),
            Event::DisplayMath(s) => self.inline_text(&s, &range, style::MATH_DISPLAY),
            Event::Html(s) => {
                if self.leaf.is_none() {
                    self.top_start(range.start);
                    self.begin_leaf(kind::HTML, 0, 0, range.start, range.end);
                }
                let leaf = self.leaf.as_mut().unwrap();
                leaf.end = leaf.end.max(range.end);
                if let Some(cb) = leaf.content.as_mut() {
                    cb.push(&s, 0, 0);
                }
            }
            Event::InlineHtml(s) => {
                if is_br(&s) {
                    self.inline_text("\n", &range, 0);
                } else if let Some((st, close)) = html_tag_style(&s) {
                    if close {
                        self.inline.off(st);
                    } else {
                        self.inline.on(st);
                    }
                }
            }
            Event::FootnoteReference(label) => {
                self.ensure_implicit(&range);
                let leaf = self.leaf.as_mut().unwrap();
                leaf.end = leaf.end.max(range.end);
                leaf.has_inline = true;
                leaf.only_display_math = false;
                if let Some(cb) = leaf.content.as_mut() {
                    let idx = cb.c.links.len() as u32;
                    cb.c.links.push(LinkTarget {
                        url: label.to_string(),
                        title: String::new(),
                    });
                    let style = self.inline.style() | style::FOOTNOTE_REF;
                    cb.push(&label, style, idx);
                }
            }
            Event::SoftBreak => self.inline_text(" ", &range, 0),
            Event::HardBreak => self.inline_text("\n", &range, 0),
            Event::Rule => {
                self.end_leaf();
                self.top_start(range.start);
                self.begin_leaf(kind::RULE, 0, 0, range.start, range.end);
                self.end_leaf();
            }
            Event::TaskListMarker(checked) => {
                for f in self.frames.iter_mut().rev() {
                    if let Frame::Item { task, .. } = f {
                        *task = Some(checked);
                        break;
                    }
                }
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        match tag {
            Tag::Paragraph => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.begin_leaf(kind::PARAGRAPH, 0, 0, range.start, range.end);
            }
            Tag::Heading { level, .. } => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.begin_leaf(kind::HEADING, level as u8, 0, range.start, range.end);
            }
            Tag::CodeBlock(k) => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                let (fenced, lang) = match k {
                    CodeBlockKind::Fenced(info) => {
                        let l = info
                            .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
                            .next()
                            .unwrap_or("");
                        (
                            true,
                            if l.is_empty() {
                                None
                            } else {
                                Some(l.to_string())
                            },
                        )
                    }
                    CodeBlockKind::Indented => (false, None),
                };
                let mut flags = leaf_flags::FIRST_CHUNK;
                if fenced {
                    flags |= leaf_flags::FENCED;
                }
                self.lex_state = 0;
                self.lexer = if self.ext.has(Extensions::SYNTAX_HIGHLIGHT) {
                    lang.as_deref().and_then(crate::highlight::lang_for)
                } else {
                    None
                };
                self.begin_leaf(kind::CODE, 0, flags, range.start, range.start);
                self.code_lang = lang.clone();
                if let Some(cb) = self.leaf.as_mut().unwrap().content.as_mut() {
                    cb.c.lang = lang;
                }
            }
            Tag::HtmlBlock => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.begin_leaf(kind::HTML, 0, 0, range.start, range.end);
            }
            Tag::Table(aligns) => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.table_aligns = aligns
                    .iter()
                    .map(|a| match a {
                        pulldown_cmark::Alignment::None => 0,
                        pulldown_cmark::Alignment::Left => 1,
                        pulldown_cmark::Alignment::Center => 2,
                        pulldown_cmark::Alignment::Right => 3,
                    })
                    .collect();
                self.table_row = 0;
                self.table_col = 0;
                self.table_split = false;
                let first = if self.skip_head {
                    0
                } else {
                    leaf_flags::FIRST_CHUNK
                };
                self.begin_table(first, range.start);
            }
            Tag::TableHead => {
                self.in_table_head = true;
                self.table_col = 0;
            }
            Tag::TableRow => {
                if self.table_split {
                    self.table_split = false;
                    if let Some(l) = self.leaf.as_mut() {
                        l.end = range.start;
                    }
                    self.end_leaf();
                    self.begin_table(0, range.start);
                    self.table_row = 0;
                }
                self.table_col = 0;
            }
            Tag::TableCell => {
                if let Some(cb) = self.leaf.as_mut().and_then(|l| l.content.as_mut()) {
                    cb.cell_start = cb.c.text.len() as u32;
                }
            }
            Tag::BlockQuote(kind) => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                let alert = match kind {
                    None => 0,
                    Some(BlockQuoteKind::Note) => 1,
                    Some(BlockQuoteKind::Tip) => 2,
                    Some(BlockQuoteKind::Important) => 3,
                    Some(BlockQuoteKind::Warning) => 4,
                    Some(BlockQuoteKind::Caution) => 5,
                };
                self.frames.push(Frame::Quote { alert });
            }
            Tag::List(start) => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.frames.push(Frame::List {
                    ordered: start.is_some(),
                    next: start.unwrap_or(1),
                });
            }
            Tag::Item => {
                self.end_leaf();
                if self.frames.len() == 1 && matches!(self.frames[0], Frame::List { .. }) {
                    self.out.items.push(line_start(self.text, range.start));
                }
                self.depth += 1;
                let (ordered, number) = match self.frames.last_mut() {
                    Some(Frame::List { ordered, next }) => {
                        let n = *next;
                        *next += 1;
                        (
                            *ordered,
                            if *ordered {
                                n.min(u32::MAX as u64) as u32
                            } else {
                                0
                            },
                        )
                    }
                    _ => (false, 0),
                };
                self.frames.push(Frame::Item {
                    number,
                    ordered,
                    task: None,
                    leaves: 0,
                });
            }
            Tag::FootnoteDefinition(_) => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.frames.push(Frame::Footnote { leaves: 0 });
            }
            Tag::DefinitionList | Tag::DefinitionListTitle | Tag::DefinitionListDefinition => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.frames.push(Frame::Other);
            }
            Tag::MetadataBlock(_) => {
                self.end_leaf();
                self.top_start(range.start);
                self.depth += 1;
                self.frames.push(Frame::Other);
            }
            Tag::Emphasis => self.inline.on(style::EMPHASIS),
            Tag::Strong => self.inline.on(style::STRONG),
            Tag::Strikethrough => self.inline.on(style::STRIKE),
            Tag::Superscript => self.inline.on(style::SUPERSCRIPT),
            Tag::Subscript => self.inline.on(style::SUBSCRIPT),
            Tag::Link {
                dest_url, title, ..
            } => {
                self.ensure_implicit(&range);
                let idx = self.push_link(&dest_url, &title);
                self.inline.on(style::LINK);
                self.inline.payload.push(idx);
            }
            Tag::Image {
                dest_url, title, ..
            } => {
                self.ensure_implicit(&range);
                let idx = self.push_link(&dest_url, &title);
                self.inline.on(style::IMAGE);
                self.inline.payload.push(idx);
                self.in_image += 1;
                let at = self.content_len();
                self.image_at.push(at);
            }
        }
    }

    fn push_link(&mut self, url: &str, title: &str) -> u32 {
        if let Some(l) = self.leaf.as_mut() {
            l.links = l.links.rotate_left(5)
                ^ hash(url.as_bytes())
                ^ hash(title.as_bytes()).rotate_left(17);
        }
        match self.leaf.as_mut().and_then(|l| l.content.as_mut()) {
            Some(cb) => {
                let idx = cb.c.links.len() as u32;
                cb.c.links.push(LinkTarget {
                    url: url.to_string(),
                    title: title.to_string(),
                });
                idx
            }
            None => 0,
        }
    }

    fn end(&mut self, tag: TagEnd, range: Range<usize>) {
        match tag {
            TagEnd::Table => {
                if let Some(l) = self.leaf.as_mut() {
                    l.flags |= leaf_flags::LAST_CHUNK;
                }
                self.end_leaf();
                self.depth = self.depth.saturating_sub(1);
            }
            TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::HtmlBlock => {
                if let Some(l) = self.leaf.as_mut() {
                    l.end = l.end.max(range.end);
                }
                self.end_leaf();
                self.depth = self.depth.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                if let Some(l) = self.leaf.as_mut() {
                    l.flags |= leaf_flags::LAST_CHUNK;
                    l.end = l.end.max(range.end);
                }
                self.end_leaf();
                self.code_lang = None;
                self.lexer = None;
                self.lex_state = 0;
                self.depth = self.depth.saturating_sub(1);
            }
            TagEnd::TableHead if self.skip_head => {
                self.in_table_head = false;
            }
            TagEnd::TableHead => {
                self.in_table_head = false;
                self.table_row += 1;
                if let Some(t) = self.table_mut() {
                    t.head_rows = 1;
                    t.rows += 1;
                }
            }
            TagEnd::TableRow => {
                self.table_row += 1;
                if let Some(t) = self.table_mut() {
                    t.rows += 1;
                }
                if self.table_row >= TABLE_CHUNK_ROWS {
                    self.table_split = true;
                }
            }
            TagEnd::TableCell if self.skip_head && self.in_table_head => {}
            TagEnd::TableCell => {
                let (row, col) = (self.table_row, self.table_col);
                self.table_col += 1;
                if let Some(cb) = self.leaf.as_mut().and_then(|l| l.content.as_mut()) {
                    let start = cb.cell_start;
                    let end = cb.c.text.len() as u32;
                    if let Some(t) = cb.c.table.as_mut() {
                        t.cells.push(Cell {
                            row,
                            col,
                            start,
                            end,
                        });
                    }
                }
            }
            TagEnd::BlockQuote(_)
            | TagEnd::List(_)
            | TagEnd::FootnoteDefinition
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::MetadataBlock(_) => {
                self.end_leaf();
                self.frames.pop();
                self.depth = self.depth.saturating_sub(1);
            }
            TagEnd::Item => {
                if self
                    .frames
                    .last()
                    .is_some_and(|f| matches!(f, Frame::Item { leaves: 0, .. }))
                    && self.leaf.is_none()
                {
                    self.begin_leaf(
                        kind::PARAGRAPH,
                        0,
                        leaf_flags::TIGHT,
                        range.start,
                        range.end,
                    );
                }
                self.end_leaf();
                self.frames.pop();
                self.depth = self.depth.saturating_sub(1);
            }
            TagEnd::Emphasis => self.inline.off(style::EMPHASIS),
            TagEnd::Strong => self.inline.off(style::STRONG),
            TagEnd::Strikethrough => self.inline.off(style::STRIKE),
            TagEnd::Superscript => self.inline.off(style::SUPERSCRIPT),
            TagEnd::Subscript => self.inline.off(style::SUBSCRIPT),
            TagEnd::Link => {
                self.inline.off(style::LINK);
                self.inline.payload.pop();
            }
            TagEnd::Image => {
                if self
                    .image_at
                    .pop()
                    .is_some_and(|at| at == self.content_len())
                {
                    self.inline_text("\u{FFFC}", &range, 0);
                }
                self.inline.off(style::IMAGE);
                self.inline.payload.pop();
                self.in_image = self.in_image.saturating_sub(1);
            }
        }
    }

    fn begin_table(&mut self, flags: u16, at: usize) {
        self.begin_leaf(kind::TABLE, 0, flags, at, at);
        let aligns = self.table_aligns.clone();
        if let Some(cb) = self.leaf.as_mut().unwrap().content.as_mut() {
            cb.c.table = Some(Table {
                aligns,
                ..Default::default()
            });
        }
    }

    fn table_mut(&mut self) -> Option<&mut Table> {
        self.leaf
            .as_mut()
            .and_then(|l| l.content.as_mut())
            .and_then(|c| c.c.table.as_mut())
    }
}

pub const PARALLEL_PART: usize = 256 * 1024;

/// `walk(text, ctx, Want::None)` across threads. Parts split after blank lines; each seam is
/// confirmed by reparsing the block before it together with the block after it, and on a
/// mismatch everything from that block on is walked sequentially.
pub fn walk_parallel(text: &str, ctx: &WalkCtx, threads: usize) -> WalkOut {
    walk_parts(text, ctx, threads, PARALLEL_PART)
}

pub fn walk_parts(text: &str, ctx: &WalkCtx, threads: usize, min_part: usize) -> WalkOut {
    let parts = threads.min(text.len() / min_part.max(1));
    if parts <= 1 {
        return walk(text, ctx, Want::None);
    }
    let b = text.as_bytes();
    let mut bounds = vec![0usize];
    for k in 1..parts {
        let target = (text.len() * k / parts).max(*bounds.last().unwrap());
        if let Some(at) = seam(b, target, min_part)
            && at < text.len()
            && at > *bounds.last().unwrap()
        {
            bounds.push(at);
        }
    }
    bounds.push(text.len());
    if bounds.len() <= 2 {
        return walk(text, ctx, Want::None);
    }

    let outs: Vec<WalkOut> = std::thread::scope(|sc| {
        let handles: Vec<_> = bounds
            .windows(2)
            .map(|w| {
                let part = &text[w[0]..w[1]];
                sc.spawn(move || walk(part, ctx, Want::None))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut outs = outs.into_iter();
    let mut out = outs.next().unwrap();
    for (k, part) in outs.enumerate() {
        let base = bounds[k + 1];
        let next_end = bounds[k + 2];
        let Some(last) = out.tops.last().copied() else {
            out = rewalk(out, text, 0, next_end, ctx);
            continue;
        };
        let l = last.start;
        let valid = match part.tops.first() {
            None => false,
            Some(first) => {
                let p = base + first.start;
                let e = part.tops.get(1).map_or(next_end, |t| base + t.start);
                let v = walk(&text[l..e], ctx, Want::None);
                v.tops.len() >= 2
                    && l + v.tops[1].start == p
                    && v.tops[1].first_leaf == out.leaves.len() - last.first_leaf
            }
        };
        if !valid {
            out = rewalk(out, text, l, next_end, ctx);
            continue;
        }
        let leaf_base = out.leaves.len();
        out.leaves.extend(part.leaves.into_iter().map(|mut d| {
            d.start += base;
            d.end += base;
            d
        }));
        out.tops.extend(part.tops.into_iter().map(|t| Top {
            start: t.start + base,
            first_leaf: t.first_leaf + leaf_base,
        }));
        out.refdefs.extend(part.refdefs.into_iter().map(|mut d| {
            d.span = d.span.start + base..d.span.end + base;
            d
        }));
        out.unresolved
            .extend(part.unresolved.into_iter().map(|(p, l)| (p + base, l)));
        out.items.extend(part.items.into_iter().map(|p| p + base));
    }
    out
}

/// After a blank line, prefer a line that can only start a top-level block (heading or plain text
/// at column 0); fall back to any blank line.
fn seam(b: &[u8], from: usize, min_part: usize) -> Option<usize> {
    let window = (from + min_part / 4).min(b.len());
    let mut p = from;
    let mut any = None;
    while let Some(off) = memchr::memmem::find(&b[p..window], b"\n\n") {
        let at = p + off + 2;
        any.get_or_insert(at);
        if let Some(&c) = b.get(at)
            && (c == b'#' || c.is_ascii_alphabetic())
        {
            return Some(at);
        }
        p = at - 1;
    }
    any.or_else(|| memchr::memmem::find(&b[from..], b"\n\n").map(|off| from + off + 2))
}

/// Replaces everything from top-level block start `from` with a sequential walk of `text[from..end]`.
fn rewalk(mut out: WalkOut, text: &str, from: usize, end: usize, ctx: &WalkCtx) -> WalkOut {
    let keep_tops = out.tops.partition_point(|t| t.start < from);
    let keep_leaves = out
        .tops
        .get(keep_tops)
        .map_or(out.leaves.len(), |t| t.first_leaf);
    out.tops.truncate(keep_tops);
    out.leaves.truncate(keep_leaves);
    out.refdefs.retain(|d| d.span.start < from);
    out.unresolved.retain(|(p, _)| *p < from);
    out.items.retain(|p| *p < from);
    let rest = walk(&text[from..end], ctx, Want::None);
    let leaf_base = out.leaves.len();
    out.leaves.extend(rest.leaves.into_iter().map(|mut d| {
        d.start += from;
        d.end += from;
        d
    }));
    out.tops.extend(rest.tops.into_iter().map(|t| Top {
        start: t.start + from,
        first_leaf: t.first_leaf + leaf_base,
    }));
    out.refdefs.extend(rest.refdefs.into_iter().map(|mut d| {
        d.span = d.span.start + from..d.span.end + from;
        d
    }));
    out.unresolved
        .extend(rest.unresolved.into_iter().map(|(p, l)| (p + from, l)));
    out.items.extend(rest.items.into_iter().map(|p| p + from));
    out
}
