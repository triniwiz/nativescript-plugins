use crate::encode::{Encoder, TextEncoding};
use crate::fence::{self, CodeTail, Fence};
use crate::items::ItemTail;
use crate::model::*;
use crate::para::ParaTail;
use crate::repair::repair;
use crate::walk::{Extensions, PARALLEL_PART, RefMap, WalkCtx, Want, walk, walk_parallel};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub extensions: Extensions,
    pub repair: bool,
    pub encoding: TextEncoding,
    /// Threads for loading large text; 0 picks from the available cores.
    pub threads: usize,
    /// Reparse only the open part of large streaming code blocks, lists and tables.
    pub incremental: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            extensions: Extensions::default(),
            repair: true,
            encoding: TextEncoding::Utf16,
            threads: 0,
            incremental: true,
        }
    }
}

fn threads(n: usize) -> usize {
    static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    if n > 0 {
        return n;
    }
    *CORES.get_or_init(|| {
        std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(8)
    })
}

struct Leaf {
    id: u32,
    desc: LeafDesc,
    sent: bool,
    dirty: bool,
}

struct SegCode {
    fence: Fence,
    end: usize,
    chunks: Option<Vec<(usize, u32)>>,
}

struct Segment {
    start: usize,
    end: usize,
    first_leaf: usize,
    leaf_count: usize,
    unresolved: Vec<String>,
    code: Option<SegCode>,
}

#[allow(clippy::large_enum_variant)]
enum Tail {
    Raw(usize),
    Items(ItemTail),
    Repaired(String),
    Code(CodeTail),
    Para(ParaTail),
}

pub struct Document {
    opts: Options,
    src: String,
    segments: Vec<Segment>,
    frozen_end: usize,
    tail: Tail,
    tail_first_leaf: usize,
    leaves: Vec<Leaf>,
    refs: RefMap,
    next_id: u32,
    window: (usize, usize),
    finished: bool,
    /// A high surrogate that ended the last UTF-16 chunk, held for the low half.
    high: u16,
    enc: Encoder,
    out: Vec<u8>,
}

impl Document {
    pub fn new(opts: Options) -> Self {
        Document {
            opts,
            src: String::new(),
            segments: Vec::new(),
            frozen_end: 0,
            tail: Tail::Raw(0),
            tail_first_leaf: 0,
            leaves: Vec::new(),
            refs: RefMap::default(),
            next_id: 1,
            window: (0, usize::MAX),
            finished: false,
            high: 0,
            enc: Encoder::new(opts.encoding),
            out: Vec::new(),
        }
    }

    pub fn source(&self) -> &str {
        &self.src
    }

    pub fn len(&self) -> usize {
        self.leaves.len()
    }

    pub fn is_empty(&self) -> bool {
        self.leaves.is_empty()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn leaf(&self, index: usize) -> Option<(u32, &LeafDesc)> {
        self.leaves.get(index).map(|l| (l.id, &l.desc))
    }

    /// For callers that write text in place and then call `commit`. A held high surrogate is
    /// settled as U+FFFD first.
    pub fn source_mut(&mut self) -> &mut String {
        self.settle();
        &mut self.src
    }

    /// Whether a high surrogate from the last UTF-16 chunk is waiting for its low half.
    pub fn holds_surrogate(&self) -> bool {
        self.high != 0
    }

    /// Appends UTF-16 without parsing. A surrogate pair split across chunks is joined; other lone
    /// surrogates become U+FFFD.
    pub fn push_utf16(&mut self, mut units: &[u16]) {
        if self.high != 0 {
            let Some(&low) = units.first() else { return };
            if (0xDC00..0xE000).contains(&low) {
                let c = 0x10000 + ((self.high as u32 - 0xD800) << 10) + (low as u32 - 0xDC00);
                self.src.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                units = &units[1..];
            } else {
                self.src.push('\u{FFFD}');
            }
            self.high = 0;
        }
        if let [rest @ .., last] = units
            && (0xD800..0xDC00).contains(last)
        {
            self.high = *last;
            units = rest;
        }
        crate::text::push_utf16(&mut self.src, units);
    }

    fn settle(&mut self) {
        if self.high != 0 {
            self.high = 0;
            self.src.push('\u{FFFD}');
        }
    }

    pub fn append(&mut self, chunk: &str) {
        if chunk.is_empty() {
            return;
        }
        self.settle();
        self.src.push_str(chunk);
        self.commit();
    }

    pub fn commit(&mut self) {
        self.finished = false;
        self.reflow();
    }

    pub fn finish(&mut self) {
        self.settle();
        self.finished = true;
        self.reflow();
    }

    pub fn set_text(&mut self, text: &str, finished: bool) {
        self.high = 0;
        self.src.clear();
        self.src.push_str(text);
        self.reparse(finished);
    }

    /// Starts over from the current source, for callers that fill `source_mut()` directly.
    pub fn reparse(&mut self, finished: bool) {
        self.segments.clear();
        self.frozen_end = 0;
        self.tail = Tail::Raw(0);
        self.tail_first_leaf = 0;
        self.leaves.clear();
        self.refs.clear();
        self.enc.buf.clear();
        self.enc.reset();
        self.finished = finished;
        self.reflow();
    }

    #[doc(hidden)]
    pub fn frozen_pieces(&self) -> u32 {
        match &self.tail {
            Tail::Para(pt) => pt.pieces(),
            _ => 0,
        }
    }

    pub fn set_window(&mut self, first: usize, last: usize) {
        let (a, b) = self.window;
        let b = b.min(self.leaves.len());
        for i in a..b {
            if i < first || i >= last {
                self.leaves[i].sent = false;
            }
        }
        self.window = (first, last);
    }

    fn highlight(&self) -> bool {
        self.opts.extensions.has(crate::walk::Extensions::SYNTAX_HIGHLIGHT)
    }

    fn walk_ctx(&self) -> WalkCtx<'_> {
        WalkCtx {
            refs: &self.refs,
            ext: self.opts.extensions,
            skip_table_head: false,
        }
    }

    fn reflow(&mut self) {
        if !self.finished && self.opts.incremental {
            if let Tail::Code(ct) = &mut self.tail
                && ct.advance(&self.src)
            {
                let mut new = ct.chunks.clone();
                for l in &mut new {
                    l.flags |= leaf_flags::OPEN;
                }
                self.apply(new, self.tail_first_leaf);
                return;
            }
            if let Tail::Para(pt) = &mut self.tail {
                let ctx = WalkCtx {
                    refs: &self.refs,
                    ext: self.opts.extensions,
                    skip_table_head: false,
                };
                if pt.advance(&self.src, &ctx, self.opts.repair) {
                    let mut l = pt.leaf().clone();
                    l.flags |= leaf_flags::OPEN;
                    self.apply(vec![l], self.tail_first_leaf);
                    return;
                }
            }
            if let Tail::Items(it) = &mut self.tail {
                let stable = it.stable_leaves();
                let ctx = WalkCtx {
                    refs: &self.refs,
                    ext: self.opts.extensions,
                    skip_table_head: false,
                };
                if it.advance(&self.src, &ctx, self.opts.repair) {
                    let mut new: Vec<LeafDesc> = it.leaves().skip(stable).cloned().collect();
                    for l in &mut new {
                        l.flags |= leaf_flags::OPEN;
                    }
                    self.apply(new, self.tail_first_leaf + stable);
                    return;
                }
            }
        }

        let base = self.frozen_end;
        let raw = &self.src[base..];
        let mut w = if raw.len() >= 2 * PARALLEL_PART {
            walk_parallel(raw, &self.walk_ctx(), threads(self.opts.threads))
        } else {
            walk(raw, &self.walk_ctx(), Want::None)
        };
        w.unresolved.sort_unstable_by_key(|u| u.0);
        let tops = &w.tops;
        let freeze = if self.finished {
            tops.len()
        } else {
            // A partial last line can still turn into a continuation of the block before it.
            let complete = raw.rfind('\n').map_or(0, |i| i + 1);
            let n = tops
                .iter()
                .skip(1)
                .take_while(|t| t.start < complete)
                .count();
            // A block that can't continue past a blank line is settled once one follows it.
            match tops.get(n + 1) {
                Some(next)
                    if raw[..next.start].trim_end_matches([' ', '\t']).ends_with("\n\n")
                        && w.leaves[tops[n].first_leaf..next.first_leaf].iter().all(|l| {
                            l.containers.is_empty()
                                && matches!(
                                    l.kind,
                                    kind::PARAGRAPH | kind::HEADING | kind::RULE | kind::TABLE
                                )
                        }) =>
                {
                    n + 1
                }
                _ => n,
            }
        };

        let mut new: Vec<LeafDesc> = Vec::with_capacity(w.leaves.len());
        let mut segments = Vec::with_capacity(freeze);
        let leaf_base = self.tail_first_leaf;
        let mut ur = 0;
        for i in 0..freeze {
            let s = if i == 0 { 0 } else { tops[i].start };
            let e = if i + 1 < tops.len() {
                tops[i + 1].start
            } else {
                raw.len()
            };
            let lf = tops[i].first_leaf;
            let ll = if i + 1 < tops.len() {
                tops[i + 1].first_leaf
            } else {
                w.leaves.len()
            };
            while ur < w.unresolved.len() && w.unresolved[ur].0 < s {
                ur += 1;
            }
            let mut unresolved = Vec::new();
            while ur < w.unresolved.len() && w.unresolved[ur].0 < e {
                unresolved.push(w.unresolved[ur].1.clone());
                ur += 1;
            }
            let leaves = &w.leaves[lf..ll];
            let code = if leaves
                .iter()
                .all(|l| l.kind == kind::CODE && l.flags & leaf_flags::FENCED != 0)
            {
                seg_code(&self.src, base + s, base + e, self.highlight())
            } else {
                None
            };
            segments.push(Segment {
                start: base + s,
                end: base + e,
                first_leaf: leaf_base + new.len(),
                leaf_count: ll - lf,
                unresolved,
                code,
            });
            new.extend_from_slice(leaves);
        }
        let frozen_rel = segments.last().map_or(0, |s| s.end - base);

        let mut added: Vec<String> = Vec::new();
        for d in &w.refdefs {
            if d.span.end <= frozen_rel && !self.refs.contains_key(&d.label) {
                self.refs
                    .insert(d.label.clone(), (d.dest.clone(), d.title.clone()));
                added.push(d.label.clone());
            }
        }

        let frozen_count = new.len();
        let mut tail = Tail::Raw(base + frozen_rel);
        if freeze < tops.len() {
            let t = if freeze == 0 { 0 } else { tops[freeze].start };
            let raw_tail = &raw[t..];
            let tail_leaves = &w.leaves[tops[freeze].first_leaf..];
            let fixed = if self.opts.repair && !self.finished {
                repair(raw_tail)
            } else {
                Cow::Borrowed(raw_tail)
            };
            match fixed {
                Cow::Borrowed(_) => {
                    tail = Tail::Raw(base + t);
                    new.extend_from_slice(tail_leaves);
                }
                Cow::Owned(s) => {
                    let w2 = walk(&s, &self.walk_ctx(), Want::None);
                    new.extend(w2.leaves);
                    tail = Tail::Repaired(s);
                }
            }
            if !self.finished
                && self.opts.incremental
                && !tail_leaves.is_empty()
                && tail_leaves
                    .iter()
                    .all(|l| l.kind == kind::CODE && l.flags & leaf_flags::FENCED != 0)
                && let Some(ct) = code_tail(&self.src, base + t, self.highlight())
            {
                new.truncate(frozen_count);
                new.extend(ct.chunks.iter().cloned());
                tail = Tail::Code(ct);
            }
            if !self.finished
                && self.opts.incremental
                && freeze + 1 == tops.len()
                && !matches!(tail, Tail::Code(_))
            {
                let ctx = WalkCtx {
                    refs: &self.refs,
                    ext: self.opts.extensions,
                    skip_table_head: false,
                };
                if let Some(mut it) = ItemTail::detect(&self.src, base + t, tail_leaves, &ctx)
                    && it.advance(&self.src, &ctx, self.opts.repair)
                {
                    new.truncate(frozen_count);
                    new.extend(it.leaves().cloned());
                    tail = Tail::Items(it);
                }
            }
            if !self.finished
                && self.opts.incremental
                && freeze + 1 == tops.len()
                && tail_leaves.len() == 1
                && matches!(tail, Tail::Raw(_) | Tail::Repaired(_))
            {
                let ctx = WalkCtx {
                    refs: &self.refs,
                    ext: self.opts.extensions,
                    skip_table_head: false,
                };
                if let Some(mut pt) =
                    ParaTail::detect(&self.src, base + tail_leaves[0].start, &tail_leaves[0])
                    && pt.advance(&self.src, &ctx, self.opts.repair)
                {
                    new.truncate(frozen_count);
                    new.push(pt.leaf().clone());
                    tail = Tail::Para(pt);
                }
            }
            if !self.finished {
                for l in &mut new[frozen_count..] {
                    l.flags |= leaf_flags::OPEN;
                }
            }
        }

        self.apply(new, leaf_base);
        self.frozen_end = base + frozen_rel;
        self.segments.extend(segments);
        self.tail_first_leaf = leaf_base + frozen_count;
        self.tail = tail;

        if !added.is_empty() {
            self.invalidate_refs(&added);
        }
    }

    fn apply(&mut self, new: Vec<LeafDesc>, base: usize) {
        let old = self.leaves.split_off(base);
        let common = old.len().min(new.len());
        let mut new = new.into_iter();
        let mut old_iter = old.into_iter();
        for i in 0..common {
            let mut o = old_iter.next().unwrap();
            let n = new.next().unwrap();
            let shape = o.desc.same_shape(&n);
            o.dirty |= o.desc.hash != n.hash || !shape;
            if o.desc.kind != n.kind {
                o.id = self.next_id();
                o.sent = false;
            }
            let header =
                !shape || o.desc.end - o.desc.start != n.end - n.start || o.desc.lines != n.lines;
            if header {
                self.enc.update((base + i) as u32, o.id, &n);
            }
            o.desc = n;
            self.leaves.push(o);
        }
        let removed = old_iter.len();
        if removed > 0 {
            self.enc.remove((base + common) as u32, removed as u32);
        }
        let at = self.leaves.len();
        for n in new {
            let id = self.next_id();
            self.leaves.push(Leaf {
                id,
                desc: n,
                sent: false,
                dirty: true,
            });
        }
        if self.leaves.len() > at {
            let headers: Vec<(u32, &LeafDesc)> =
                self.leaves[at..].iter().map(|l| (l.id, &l.desc)).collect();
            self.enc.insert(at as u32, &headers);
        }
    }

    fn next_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    fn invalidate_refs(&mut self, labels: &[String]) {
        for s in &self.segments {
            if s.unresolved.iter().any(|u| labels.contains(u)) {
                for l in &mut self.leaves[s.first_leaf..s.first_leaf + s.leaf_count] {
                    l.dirty = true;
                }
            }
        }
    }

    /// Pending structure ops plus content for window leaves that are new or changed.
    pub fn flush(&mut self) -> &[u8] {
        let first = self.window.0.min(self.leaves.len());
        let last = self.window.1.min(self.leaves.len());
        let want: Vec<usize> = (first..last)
            .filter(|&i| !self.leaves[i].sent || self.leaves[i].dirty)
            .collect();
        if !want.is_empty() {
            self.encode_contents(&want);
        }
        std::mem::swap(&mut self.out, &mut self.enc.buf);
        self.enc.buf.clear();
        &self.out
    }

    pub fn last_flush(&self) -> &[u8] {
        &self.out
    }

    fn encode_contents(&mut self, want: &[usize]) {
        let mut i = 0;
        while i < want.len() {
            let (first, count) = self.group(want[i]);
            let mut j = i;
            while j < want.len() && want[j] < first + count {
                j += 1;
            }
            let rel: Vec<usize> = want[i..j].iter().map(|w| w - first).collect();
            for (r, content) in self.contents(first, &rel) {
                let abs = first + r;
                let l = &mut self.leaves[abs];
                self.enc
                    .update_content(abs as u32, l.id, &l.desc.containers, content, l.sent);
                l.sent = true;
                l.dirty = false;
            }
            i = j;
        }
    }

    fn group(&self, idx: usize) -> (usize, usize) {
        if idx >= self.tail_first_leaf {
            return (
                self.tail_first_leaf,
                self.leaves.len() - self.tail_first_leaf,
            );
        }
        let s = &self.segments[self
            .segments
            .partition_point(|s| s.first_leaf + s.leaf_count <= idx)];
        (s.first_leaf, s.leaf_count)
    }

    fn contents(&mut self, first: usize, rel: &[usize]) -> Vec<(usize, Content)> {
        if first >= self.tail_first_leaf {
            let text: &str = match &self.tail {
                Tail::Code(ct) => {
                    return rel
                        .iter()
                        .filter_map(|&r| {
                            ct.chunks.get(r).map(|c| {
                                (r, fence::content(&self.src, &ct.fence, c.start, c.end, ct.states[r]))
                            })
                        })
                        .collect();
                }
                Tail::Items(it) => {
                    let ctx = WalkCtx {
                        refs: &self.refs,
                        ext: self.opts.extensions,
                        skip_table_head: false,
                    };
                    return it.contents(&self.src, &ctx, rel);
                }
                Tail::Para(pt) => {
                    let ctx = WalkCtx {
                        refs: &self.refs,
                        ext: self.opts.extensions,
                        skip_table_head: false,
                    };
                    return rel
                        .iter()
                        .filter(|&&r| r == 0)
                        .map(|&r| (r, pt.content(&ctx)))
                        .collect();
                }
                Tail::Raw(start) => &self.src[*start..],
                Tail::Repaired(s) => s,
            };
            return walk(text, &self.walk_ctx(), Want::List(rel)).contents;
        }
        let k = self
            .segments
            .partition_point(|s| s.first_leaf + s.leaf_count <= first);
        let src = &self.src;
        let seg = &mut self.segments[k];
        if let Some(code) = seg.code.as_mut() {
            let starts = code.chunks.get_or_insert_with(|| {
                fence::chunk_starts(src, &code.fence, code.fence.content_start, code.end)
            });
            if starts.len() == seg.leaf_count {
                return rel
                    .iter()
                    .map(|&r| {
                        let end = starts.get(r + 1).map_or(code.end, |s| s.0);
                        let (start, state) = starts[r];
                        (r, fence::content(src, &code.fence, start, end, state))
                    })
                    .collect();
            }
        }
        let (s, e) = (seg.start, seg.end);
        walk(&self.src[s..e], &self.walk_ctx(), Want::List(rel)).contents
    }

    pub fn content(&mut self, idx: usize) -> Option<Content> {
        if idx >= self.leaves.len() {
            return None;
        }
        let (first, _) = self.group(idx);
        self.contents(first, &[idx - first]).pop().map(|(_, c)| c)
    }
}

fn seg_code(src: &str, start: usize, end: usize, highlight: bool) -> Option<SegCode> {
    let fence = fence::open_at(&src[..end], start, highlight)?;
    let content_end = fence::content_end(src, &fence, end)?;
    if fence::unsafe_bytes(&src.as_bytes()[fence.content_start..content_end]) {
        return None;
    }
    Some(SegCode {
        fence,
        end: content_end,
        chunks: None,
    })
}

fn code_tail(src: &str, start: usize, highlight: bool) -> Option<CodeTail> {
    let fence = fence::open_at(src, start, highlight)?;
    let complete = src.rfind('\n').map_or(0, |i| i + 1);
    if complete < fence.content_start {
        return None;
    }
    let mut ct = CodeTail {
        scanned: fence.content_start,
        fence,
        chunks: Vec::new(),
        states: Vec::new(),
    };
    if ct.advance(src) { Some(ct) } else { None }
}
