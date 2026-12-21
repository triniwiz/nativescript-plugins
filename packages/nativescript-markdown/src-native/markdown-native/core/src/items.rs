//! A streaming tail that is one large top-level list or table: only the last item (or row group)
//! is reparsed per append. Earlier units keep their descriptors.

use crate::model::*;
use crate::repair::repair;
use crate::walk::{WalkCtx, Want, walk};
use std::borrow::Cow;

/// Below this the plain tail reparse is already cheap.
pub const MIN_TAIL: usize = 4 * 1024;

pub enum Shape {
    Table { header: String },
    List { marker: u8, start: u32, loose: bool },
}

pub struct Unit {
    pub start: usize,
    pub leaves: Vec<LeafDesc>,
}

pub struct ItemTail {
    pub shape: Shape,
    pub units: Vec<Unit>,
    /// Text the last unit was walked from (with the synthesized header, repaired).
    pub last_text: String,
}

fn line_end(src: &str, from: usize) -> Option<usize> {
    memchr::memchr(b'\n', &src.as_bytes()[from..]).map(|i| from + i + 1)
}

fn list_marker(src: &str, at: usize) -> Option<u8> {
    let line = &src[at..];
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let b = t.as_bytes();
    match b.first()? {
        c @ (b'-' | b'*' | b'+') => Some(*c),
        _ => {
            let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
            match b.get(d) {
                Some(c @ (b'.' | b')')) if d > 0 && d <= 9 => Some(*c),
                _ => None,
            }
        }
    }
}

fn top_item(l: &LeafDesc) -> bool {
    l.containers
        .first()
        .is_some_and(|c| c.kind == container::LIST_ITEM && c.depth == 0)
}

fn innermost_item_is_top(l: &LeafDesc) -> bool {
    l.containers
        .iter()
        .filter(|c| c.kind == container::LIST_ITEM)
        .count()
        == 1
        && top_item(l)
}

fn loose_in(leaves: &[LeafDesc]) -> bool {
    leaves.iter().any(|l| {
        l.kind == kind::PARAGRAPH && innermost_item_is_top(l) && l.flags & leaf_flags::TIGHT == 0
    })
}

fn ends_blank(src: &str, at: usize) -> bool {
    let b = &src.as_bytes()[..at];
    let Some(last) = b.len().checked_sub(1) else {
        return false;
    };
    match memchr::memrchr(b'\n', &b[..last]) {
        Some(i) => src[i + 1..last].trim().is_empty(),
        None => src[..last].trim().is_empty(),
    }
}

impl ItemTail {
    /// Builds the incremental state for a tail starting at `start` whose leaves are `leaves`.
    pub fn detect(src: &str, start: usize, leaves: &[LeafDesc], ctx: &WalkCtx) -> Option<ItemTail> {
        if src.len() - start < MIN_TAIL || leaves.is_empty() {
            return None;
        }
        if leaves
            .iter()
            .all(|l| l.kind == kind::TABLE && l.containers.is_empty())
        {
            let h_end = line_end(src, start)?;
            let d_end = line_end(src, h_end)?;
            let header = src[start..d_end].to_string();
            let w = walk(&src[start..], ctx, Want::None);
            if w.tops.len() != 1 {
                return None;
            }
            let mut units = Vec::new();
            for (i, l) in w.leaves.into_iter().enumerate() {
                let s = if i == 0 {
                    start
                } else {
                    start + line_start(&src[start..], l.start)
                };
                units.push(Unit {
                    start: s,
                    leaves: vec![l],
                });
            }
            let mut t = ItemTail {
                shape: Shape::Table { header },
                units,
                last_text: String::new(),
            };
            t.last_text = t.synth(src, t.units.len() - 1, src.len());
            return Some(t);
        }
        if leaves.iter().all(top_item) {
            let marker = list_marker(src, start)?;
            let w = walk(&src[start..], ctx, Want::None);
            if w.tops.len() != 1 || w.items.is_empty() {
                return None;
            }
            let first = w.leaves.first()?.containers[0].number;
            let loose = loose_in(&w.leaves);
            let mut units: Vec<Unit> = w
                .items
                .iter()
                .map(|&p| Unit {
                    start: start + p,
                    leaves: Vec::new(),
                })
                .collect();
            let mut u = 0;
            for l in w.leaves {
                let item_first = l.containers[0].flags & container_flags::FIRST != 0;
                if item_first && !units[u].leaves.is_empty() {
                    u += 1;
                }
                units.get_mut(u)?.leaves.push(l);
            }
            if units.iter().any(|u| u.leaves.is_empty()) {
                return None;
            }
            let mut t = ItemTail {
                shape: Shape::List {
                    marker,
                    start: first,
                    loose,
                },
                units,
                last_text: String::new(),
            };
            t.last_text = t.synth(src, t.units.len() - 1, src.len());
            return Some(t);
        }
        None
    }

    pub fn leaf_count(&self) -> usize {
        self.units.iter().map(|u| u.leaves.len()).sum()
    }

    pub fn stable_leaves(&self) -> usize {
        self.units[..self.units.len() - 1]
            .iter()
            .map(|u| u.leaves.len())
            .sum()
    }

    pub fn leaves(&self) -> impl Iterator<Item = &LeafDesc> {
        self.units.iter().flat_map(|u| u.leaves.iter())
    }

    fn synth(&self, src: &str, unit: usize, end: usize) -> String {
        let s = self.units[unit].start;
        match &self.shape {
            Shape::Table { header } if unit > 0 => {
                let mut t = String::with_capacity(header.len() + end - s);
                t.push_str(header);
                t.push_str(&src[s..end]);
                t
            }
            _ => src[s..end].to_string(),
        }
    }

    fn ctx<'a>(&self, unit: usize, base: &WalkCtx<'a>) -> WalkCtx<'a> {
        WalkCtx {
            refs: base.refs,
            ext: base.ext,
            skip_table_head: unit > 0 && matches!(self.shape, Shape::Table { .. }),
        }
    }

    /// Reparses the last unit after an append. Returns false when the block may have ended or
    /// changed shape; the caller then reparses the whole tail.
    pub fn advance(&mut self, src: &str, ctx: &WalkCtx, repair_on: bool) -> bool {
        let last = self.units.len() - 1;
        let start = self.units[last].start;
        let raw = self.synth(src, last, src.len());
        let text = if repair_on {
            match repair(&raw) {
                Cow::Borrowed(_) => raw,
                Cow::Owned(s) => s,
            }
        } else {
            raw
        };
        let uctx = self.ctx(last, ctx);
        let w = walk(&text, &uctx, Want::None);
        if w.tops.len() != 1 || w.leaves.is_empty() {
            return false;
        }
        let mut fresh: Vec<Unit> = Vec::new();
        match &self.shape {
            Shape::Table { header } => {
                if !w
                    .leaves
                    .iter()
                    .all(|l| l.kind == kind::TABLE && l.containers.is_empty())
                {
                    return false;
                }
                let skip = if last > 0 { header.len() } else { 0 };
                for (i, mut l) in w.leaves.into_iter().enumerate() {
                    if i == 0 {
                        l.start = l.start.max(skip);
                    }
                    let s = if i == 0 {
                        start
                    } else {
                        start + line_start(&text, l.start) - skip
                    };
                    fresh.push(Unit {
                        start: s,
                        leaves: vec![l],
                    });
                }
            }
            Shape::List {
                marker,
                start: first,
                loose,
            } => {
                if list_marker(src, start) != Some(*marker) || !w.leaves.iter().all(top_item) {
                    return false;
                }
                if !*loose && (loose_in(&w.leaves) || (last > 0 && ends_blank(src, start))) {
                    return false;
                }
                let mut u = 0usize;
                for (k, l) in w.leaves.into_iter().enumerate() {
                    let item_first = l.containers[0].flags & container_flags::FIRST != 0;
                    if k == 0 || (item_first && !fresh[u].leaves.is_empty()) {
                        if k > 0 {
                            u += 1;
                        }
                        let s = match w.items.get(u) {
                            Some(&p) => start + p,
                            None => return false,
                        };
                        fresh.push(Unit {
                            start: s,
                            leaves: Vec::new(),
                        });
                    }
                    fresh[u].leaves.push(l);
                }
                let number = |i: usize| first.saturating_add(i as u32);
                for (i, unit) in fresh.iter_mut().enumerate() {
                    for l in &mut unit.leaves {
                        if l.containers[0].flags & container_flags::ORDERED != 0 {
                            l.containers[0].number = number(last + i);
                        }
                        if *loose && l.kind == kind::PARAGRAPH && innermost_item_is_top(l) {
                            l.flags &= !leaf_flags::TIGHT;
                        }
                    }
                }
                if fresh
                    .iter()
                    .skip(1)
                    .any(|u| list_marker(src, u.start) != Some(*marker))
                {
                    return false;
                }
            }
        }
        self.units.truncate(last);
        self.units.extend(fresh);
        self.last_text = if self.units.len() - 1 == last {
            text
        } else {
            let raw = self.synth(src, self.units.len() - 1, src.len());
            match repair_on.then(|| repair(&raw)) {
                Some(Cow::Owned(s)) => s,
                _ => raw,
            }
        };
        true
    }

    /// Content for tail leaves `rel` (indices within the tail).
    pub fn contents(&self, src: &str, ctx: &WalkCtx, rel: &[usize]) -> Vec<(usize, Content)> {
        let mut out = Vec::new();
        let mut base = 0;
        let last = self.units.len() - 1;
        let mut i = 0;
        for (u, unit) in self.units.iter().enumerate() {
            let n = unit.leaves.len();
            let mut want = Vec::new();
            while i < rel.len() && rel[i] < base + n {
                want.push(rel[i] - base);
                i += 1;
            }
            if !want.is_empty() {
                let text: Cow<str> = if u == last {
                    Cow::Borrowed(&self.last_text)
                } else {
                    Cow::Owned(self.synth(src, u, self.units[u + 1].start))
                };
                let uctx = self.ctx(u, ctx);
                for (r, c) in walk(&text, &uctx, Want::List(&want)).contents {
                    out.push((base + r, c));
                }
            }
            base += n;
            if i >= rel.len() {
                break;
            }
        }
        out
    }
}

fn line_start(text: &str, pos: usize) -> usize {
    match memchr::memrchr(b'\n', &text.as_bytes()[..pos.min(text.len())]) {
        Some(i) => i + 1,
        None => 0,
    }
}
