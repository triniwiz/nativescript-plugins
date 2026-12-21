//! A streaming tail that is one long top-level paragraph. The paragraph is cut after spaces into
//! pieces whose inline parse can no longer change; only the open piece is reparsed per append.

use crate::model::*;
use crate::repair::repair;
use crate::walk::{Extensions, WalkCtx, Want, hash, walk};
use std::borrow::Cow;

pub const MIN_TAIL: usize = 4 * 1024;
const PIECE: usize = 2 * 1024;
const SLACK: usize = 32;
/// Openers streaming repair leaves alone; frozen text may hold them until a closer shows up.
const PENDING_DOLLAR: u8 = 1;
const PENDING_ANGLE: u8 = 2;
/// Stands in for frozen text in front of the open piece.
const LEAD: &str = "x ";

pub struct ParaTail {
    start: usize,
    open: usize,
    pieces: u32,
    frozen: Content,
    frozen_hash: u64,
    pending: u8,
    next_try: usize,
    open_text: String,
    leaf: LeafDesc,
}

fn lead(pieces: u32) -> usize {
    if pieces == 0 { 0 } else { LEAD.len() }
}

fn one_paragraph(w: &crate::walk::WalkOut) -> Option<&LeafDesc> {
    match (w.tops.len(), w.leaves.as_slice()) {
        (1, [l]) if l.kind == kind::PARAGRAPH && l.containers.is_empty() => Some(l),
        _ => None,
    }
}

/// A line after the first that could turn the paragraph into a table.
fn has_delimiter_row(text: &str) -> bool {
    text.split('\n').skip(1).any(|line| {
        let t = line.trim();
        t.contains('-')
            && t.bytes()
                .all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'\t'))
    })
}

/// Pending openers when no literal delimiter in `c` can pair with later text in a way
/// streaming repair would show; otherwise the offset of the first one that can.
fn settled(c: &Content, ext: Extensions) -> Result<u8, usize> {
    const ATOMIC: u32 = style::CODE
        | style::MATH
        | style::MATH_DISPLAY
        | style::HTML
        | style::LINK
        | style::IMAGE
        | style::FOOTNOTE_REF;
    let b = c.text.as_bytes();
    let mut skip = c
        .runs
        .iter()
        .filter(|r| r.style & ATOMIC != 0)
        .map(|r| (r.start as usize, r.end as usize))
        .peekable();
    let mut brackets: Vec<usize> = Vec::new();
    let mut pending = 0;
    let mut i = 0;
    while i < b.len() {
        while let Some(&(s, e)) = skip.peek() {
            if e <= i {
                skip.next();
            } else {
                if s <= i {
                    i = e;
                }
                break;
            }
        }
        if i >= b.len() {
            break;
        }
        let next = b.get(i + 1).copied();
        let open_next = next.is_some_and(|n| !n.is_ascii_whitespace());
        match b[i] {
            b'`' => return Err(i),
            b'$' if open_next => pending |= PENDING_DOLLAR,
            b'<' if open_next => pending |= PENDING_ANGLE,
            b'*' | b'~' if open_next => return Err(i),
            b'^' if open_next && ext.has(Extensions::SUPERSCRIPT) => return Err(i),
            b'_' if open_next && !(i > 0 && b[i - 1].is_ascii_alphanumeric()) => return Err(i),
            b'|' if next == Some(b'|') && ext.has(Extensions::SPOILERS) => return Err(i),
            b'[' => brackets.push(i),
            b']' => {
                let open = brackets.pop();
                if matches!(next, Some(b'(' | b'[' | b':')) {
                    return Err(open.unwrap_or(i));
                }
            }
            _ => {}
        }
        i += 1;
    }
    match brackets.first() {
        Some(&at) => Err(at),
        None => Ok(pending),
    }
}

/// Whether `open` holds something that could close a pending opener.
fn closes_pending(pending: u8, open: &[u8]) -> bool {
    (pending & PENDING_ANGLE != 0 && memchr::memchr(b'>', open).is_some())
        || (pending & PENDING_DOLLAR != 0
            && memchr::memchr_iter(b'$', open).any(|i| i > 0 && !open[i - 1].is_ascii_whitespace()))
}

fn append(dst: &mut Content, src: Content, skip: usize) {
    const LINKED: u32 = style::HAS_PAYLOAD;
    let shift = dst.text.len() as i64 - skip as i64;
    let links = dst.links.len() as u32;
    dst.text.push_str(&src.text[skip..]);
    dst.runs.extend(src.runs.into_iter().map(|r| Run {
        start: (r.start as i64 + shift) as u32,
        end: (r.end as i64 + shift) as u32,
        payload: if r.style & LINKED != 0 {
            r.payload + links
        } else {
            r.payload
        },
        style: r.style,
    }));
    dst.links.extend(src.links);
}

impl ParaTail {
    pub fn detect(src: &str, start: usize, leaf: &LeafDesc) -> Option<ParaTail> {
        if src.len() - start < MIN_TAIL
            || leaf.kind != kind::PARAGRAPH
            || !leaf.containers.is_empty()
        {
            return None;
        }
        Some(ParaTail {
            start,
            open: start,
            pieces: 0,
            frozen: Content::default(),
            frozen_hash: 0,
            pending: 0,
            next_try: 0,
            open_text: String::new(),
            leaf: leaf.clone(),
        })
    }

    pub fn pieces(&self) -> u32 {
        self.pieces
    }

    pub fn leaf(&self) -> &LeafDesc {
        &self.leaf
    }

    /// Reparses the open piece; false when the tail is no longer one plain paragraph.
    pub fn advance(&mut self, src: &str, ctx: &WalkCtx, fix: bool) -> bool {
        let len = src.len() - self.open;
        if len >= PIECE + SLACK && len >= self.next_try {
            self.cut(src, ctx);
        }
        let open = &src[self.open..];
        if self.pieces > 0
            && (has_delimiter_row(open) || closes_pending(self.pending, open.as_bytes()))
        {
            return false;
        }
        let lead = lead(self.pieces);
        let mut text = String::with_capacity(lead + src.len() - self.open);
        if lead > 0 {
            text.push_str(LEAD);
        }
        text.push_str(&src[self.open..]);
        if fix && let Cow::Owned(s) = repair(&text) {
            text = s;
        }
        let w = walk(&text, ctx, Want::None);
        let Some(l) = one_paragraph(&w) else {
            return false;
        };
        let size = self.open - self.start + (l.end - l.start) - lead;
        self.leaf = LeafDesc {
            kind: l.kind,
            level: l.level,
            flags: l.flags,
            containers: l.containers.clone(),
            start: self.start,
            end: self.start + size,
            lines: l.lines,
            hash: l.hash ^ self.frozen_hash,
        };
        self.open_text = text;
        true
    }

    fn cut(&mut self, src: &str, ctx: &WalkCtx) {
        let lo = self.open + PIECE / 2;
        let mut hi = src.len() - SLACK;
        for _ in 0..4 {
            let Some(c) = self.candidate(src, lo, hi) else {
                break;
            };
            hi = match self.freeze(src, ctx, c) {
                Ok(()) => {
                    self.next_try = 0;
                    return;
                }
                // The blocking delimiter sits at or after `open + at` in the source.
                Err(Some(at)) => (self.open + at).min(c - 1),
                Err(None) => self.open + (c - self.open) / 2,
            };
        }
        self.next_try = (src.len() - self.open) * 3 / 2;
    }

    /// The last cut in `(lo, hi]`: after a space, before text, on a line that is settled as paragraph text.
    fn candidate(&self, src: &str, lo: usize, hi: usize) -> Option<usize> {
        let b = src.as_bytes();
        let mut c = hi;
        while c > lo {
            if matches!(b[c - 1], b' ' | b'\t')
                && !b[c].is_ascii_whitespace()
                && self.line_ok(src, c)
            {
                return Some(c);
            }
            c -= 1;
        }
        None
    }

    fn freeze(&mut self, src: &str, ctx: &WalkCtx, c: usize) -> Result<(), Option<usize>> {
        let lead = lead(self.pieces);
        let mut text = String::with_capacity(lead + c - self.open + 1);
        if lead > 0 {
            text.push_str(LEAD);
        }
        if lead > 0 && has_delimiter_row(&src[self.open..c]) {
            return Err(None);
        }
        text.push_str(&src[self.open..c]);
        text.push('x');
        let mut w = walk(&text, ctx, Want::List(&[0]));
        let Some(piece_hash) = one_paragraph(&w).map(|l| l.hash) else {
            return Err(None);
        };
        let Some((_, mut content)) = w.contents.pop() else {
            return Err(None);
        };
        let end = content.text.len() as u32;
        if !content.text.ends_with('x') || content.runs.iter().any(|r| r.end == end) {
            return Err(None);
        }
        content.text.pop();
        let mut piece = Content::default();
        append(&mut piece, content, lead);
        let pending = settled(&piece, ctx.ext).map_err(Some)?;
        self.pending |= pending;
        append(&mut self.frozen, piece, 0);
        self.frozen_hash =
            self.frozen_hash.rotate_left(5) ^ piece_hash ^ hash(&src.as_bytes()[self.open..c]);
        self.open = c;
        self.pieces += 1;
        Ok(())
    }

    /// The line holding `at` can no longer become anything but paragraph text.
    fn line_ok(&self, src: &str, at: usize) -> bool {
        let ls = memchr::memrchr(b'\n', &src.as_bytes()[self.start..at])
            .map_or(self.start, |i| self.start + i + 1);
        if ls == self.start {
            return true;
        }
        src[ls..at]
            .trim_start()
            .chars()
            .next()
            .is_some_and(|ch| ch.is_alphabetic() || !ch.is_ascii())
    }

    pub fn content(&self, ctx: &WalkCtx) -> Content {
        let mut c = self.frozen.clone();
        if let Some((_, open)) = walk(&self.open_text, ctx, Want::List(&[0])).contents.pop() {
            append(&mut c, open, lead(self.pieces));
        }
        c
    }
}
