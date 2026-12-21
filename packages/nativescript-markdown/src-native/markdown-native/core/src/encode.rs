use crate::model::*;
use crate::text::{push_utf16le, utf16_len};

pub use crate::schema::op;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextEncoding {
    Utf8,
    Utf16,
}

/// Little-endian op stream; strings and text are padded to 4 bytes so readers can view them in place.
pub struct Encoder {
    pub buf: Vec<u8>,
    pub encoding: TextEncoding,
    /// Sorted (byte, unit) pairs for run and cell offsets; empty when offsets are already units.
    units: Vec<(u32, u32)>,
    offsets: Vec<u32>,
    cache: Cached,
    sent: Option<Sent>,
}

/// The last large content sent, so the next one for the same block can go out as an APPEND.
struct Sent {
    id: u32,
    containers: Vec<Container>,
    content: Content,
}

const APPEND_MIN: usize = 1024;

/// UTF-16 of the settled part of the last large block, so a growing block only encodes its new text.
#[derive(Default)]
struct Cached {
    id: u32,
    text: String,
    bytes: Vec<u8>,
}

const CACHE_MIN: usize = 8 * 1024;
/// Recent text that repair and partial input may still rewrite.
const CACHE_OPEN: usize = 1024;

impl Encoder {
    pub fn new(encoding: TextEncoding) -> Self {
        Encoder {
            buf: Vec::with_capacity(16 * 1024),
            encoding,
            units: Vec::new(),
            offsets: Vec::new(),
            cache: Cached::default(),
            sent: None,
        }
    }

    #[inline]
    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    #[inline]
    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    #[inline]
    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    #[inline]
    fn pad(&mut self) {
        while !self.buf.len().is_multiple_of(4) {
            self.buf.push(0);
        }
    }

    fn op(&mut self, code: u8) {
        self.u8(code);
        self.pad();
    }

    pub fn reset(&mut self) {
        self.op(op::RESET);
        self.sent = None;
    }

    pub fn insert(&mut self, at: u32, leaves: &[(u32, &LeafDesc)]) {
        self.op(op::INSERT);
        self.u32(at);
        self.u32(leaves.len() as u32);
        for (id, l) in leaves {
            self.header(*id, l);
        }
    }

    pub fn remove(&mut self, at: u32, count: u32) {
        self.op(op::REMOVE);
        self.u32(at);
        self.u32(count);
    }

    pub fn update(&mut self, at: u32, id: u32, leaf: &LeafDesc) {
        self.op(op::UPDATE);
        self.u32(at);
        self.header(id, leaf);
    }

    fn header(&mut self, id: u32, l: &LeafDesc) {
        self.u32(id);
        self.u8(l.kind);
        self.u8(l.level);
        self.u16(l.flags);
        self.u32((l.end - l.start) as u32);
        self.u32(l.lines);
    }

    /// Writes CONTENT, or APPEND when the receiver still holds what was last sent for `id`.
    pub fn update_content(
        &mut self,
        at: u32,
        id: u32,
        containers: &[Container],
        c: Content,
        receiver_has: bool,
    ) {
        let sent = self.sent.take();
        if receiver_has
            && let Some(prev) = &sent
            && prev.id == id
            && prev.containers == containers
            && prev.content.lang == c.lang
            && prev.content.table.is_none()
            && c.table.is_none()
            && self.append(at, id, &prev.content, &c)
        {
        } else {
            self.content(at, id, containers, &c);
        }
        if c.text.len() >= APPEND_MIN {
            self.sent = Some(Sent {
                id,
                containers: containers.to_vec(),
                content: c,
            });
        } else if sent.as_ref().is_some_and(|s| s.id != id) {
            self.sent = sent;
        }
    }

    fn append(&mut self, at: u32, id: u32, prev: &Content, c: &Content) -> bool {
        const LINKED: u32 = style::HAS_PAYLOAD;
        let keep = c
            .text
            .floor_char_boundary(common_prefix(prev.text.as_bytes(), c.text.as_bytes()));
        if keep < 64 || keep * 2 < c.text.len() {
            return false;
        }
        let links = prev
            .links
            .iter()
            .zip(&c.links)
            .take_while(|(a, b)| a == b)
            .count();
        let runs = prev
            .runs
            .iter()
            .zip(&c.runs)
            .take_while(|(a, b)| {
                a == b
                    && a.end as usize <= keep
                    && (a.style & LINKED == 0 || (a.payload as usize) < links)
            })
            .count();
        let keep_units = match self.encoding {
            TextEncoding::Utf8 => keep,
            TextEncoding::Utf16 => utf16_len(&c.text.as_bytes()[..keep]),
        };
        self.op(op::APPEND);
        self.u32(at);
        self.u32(id);
        self.u32(keep_units as u32);
        self.u32(runs as u32);
        self.u32(links as u32);
        let rest = &c.text[keep..];
        self.units.clear();
        match self.encoding {
            TextEncoding::Utf8 => {
                self.u32(rest.len() as u32);
                self.buf.extend_from_slice(rest.as_bytes());
            }
            TextEncoding::Utf16 => {
                let len_at = self.buf.len();
                self.u32(0);
                let start = self.buf.len();
                push_utf16le(&mut self.buf, rest);
                let n = (self.buf.len() - start) / 2;
                self.buf[len_at..len_at + 4].copy_from_slice(&(n as u32).to_le_bytes());
                if keep_units + n != c.text.len() {
                    self.map_offsets(c);
                }
            }
        }
        self.pad();
        self.u32((c.runs.len() - runs) as u32);
        for r in &c.runs[runs..] {
            self.u32(self.map(r.start));
            self.u32(self.map(r.end));
            self.u32(r.style);
            self.u32(r.payload);
        }
        self.u32((c.links.len() - links) as u32);
        for l in &c.links[links..] {
            self.string(&l.url);
            self.string(&l.title);
        }
        true
    }

    pub fn content(&mut self, at: u32, id: u32, containers: &[Container], c: &Content) {
        self.op(op::CONTENT);
        self.u32(at);
        self.u32(id);
        self.u32(containers.len() as u32);
        for k in containers {
            self.u8(k.kind);
            self.u8(k.flags);
            self.u16(k.depth);
            self.u32(k.number);
        }
        self.text_with_runs(id, c);
        self.u32(c.links.len() as u32);
        for l in &c.links {
            self.string(&l.url);
            self.string(&l.title);
        }
        self.string(c.lang.as_deref().unwrap_or(""));
        match &c.table {
            None => self.u32(0),
            Some(t) => {
                self.u32(t.aligns.len() as u32);
                self.u32(t.head_rows);
                self.u32(t.rows);
                for a in &t.aligns {
                    self.u8(*a);
                }
                self.pad();
                self.u32(t.cells.len() as u32);
                for cell in &t.cells {
                    self.u32(cell.row);
                    self.u32(cell.col);
                    self.u32(self.map(cell.start));
                    self.u32(self.map(cell.end));
                }
            }
        }
    }

    /// Writes text, then runs and later cell offsets in the output's units.
    fn text_with_runs(&mut self, id: u32, c: &Content) {
        match self.encoding {
            TextEncoding::Utf8 => {
                self.units.clear();
                self.u32(c.text.len() as u32);
                self.buf.extend_from_slice(c.text.as_bytes());
                self.pad();
            }
            TextEncoding::Utf16 => {
                let len_at = self.buf.len();
                self.u32(0);
                let start = self.buf.len();
                self.utf16_text(id, &c.text);
                let units = ((self.buf.len() - start) / 2) as u32;
                self.units.clear();
                if units as usize != c.text.len() {
                    self.map_offsets(c);
                }
                self.buf[len_at..len_at + 4].copy_from_slice(&units.to_le_bytes());
                self.pad();
            }
        }
        self.u32(c.runs.len() as u32);
        for r in &c.runs {
            self.u32(self.map(r.start));
            self.u32(self.map(r.end));
            self.u32(r.style);
            self.u32(r.payload);
        }
    }

    fn utf16_text(&mut self, id: u32, text: &str) {
        let start = self.buf.len();
        let k = &mut self.cache;
        if text.len() < CACHE_MIN {
            push_utf16le(&mut self.buf, text);
            return;
        }
        let hit =
            k.id == id && !k.text.is_empty() && text.as_bytes().starts_with(k.text.as_bytes());
        if hit {
            self.buf.extend_from_slice(&k.bytes);
            push_utf16le(&mut self.buf, &text[k.text.len()..]);
        } else {
            push_utf16le(&mut self.buf, text);
            k.id = id;
            k.text.clear();
            k.bytes.clear();
        }
        let keep = text.floor_char_boundary(text.len() - CACHE_OPEN);
        let from = k.text.len();
        if keep > from {
            let a = start + k.bytes.len();
            let b = a + 2 * utf16_len(&text.as_bytes()[from..keep]);
            k.bytes.extend_from_slice(&self.buf[a..b]);
            k.text.push_str(&text[from..keep]);
        }
    }

    fn map_offsets(&mut self, c: &Content) {
        let mut offsets = std::mem::take(&mut self.offsets);
        offsets.clear();
        for r in &c.runs {
            offsets.push(r.start);
            offsets.push(r.end);
        }
        if let Some(t) = &c.table {
            for cell in &t.cells {
                offsets.push(cell.start);
                offsets.push(cell.end);
            }
        }
        offsets.sort_unstable();
        offsets.dedup();
        let b = c.text.as_bytes();
        let (mut pos, mut unit) = (0usize, 0u32);
        for &o in &offsets {
            unit += utf16_len(&b[pos..o as usize]) as u32;
            pos = o as usize;
            self.units.push((o, unit));
        }
        self.offsets = offsets;
    }

    #[inline]
    fn map(&self, byte: u32) -> u32 {
        if self.units.is_empty() {
            return byte;
        }
        match self.units.binary_search_by_key(&byte, |p| p.0) {
            Ok(i) => self.units[i].1,
            Err(_) => byte,
        }
    }

    fn string(&mut self, s: &str) {
        match self.encoding {
            TextEncoding::Utf8 => {
                self.u32(s.len() as u32);
                self.buf.extend_from_slice(s.as_bytes());
            }
            TextEncoding::Utf16 => {
                let len_at = self.buf.len();
                self.u32(0);
                let mut n = 0u32;
                for u in s.encode_utf16() {
                    self.u16(u);
                    n += 1;
                }
                self.buf[len_at..len_at + 4].copy_from_slice(&n.to_le_bytes());
            }
        }
        self.pad();
    }
}

fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let n = a.len().min(b.len());
    let mut i = 0;
    while i + 32 <= n && a[i..i + 32] == b[i..i + 32] {
        i += 32;
    }
    while i < n && a[i] == b[i] {
        i += 1;
    }
    i
}
