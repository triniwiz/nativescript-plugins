//! Top-level fenced code handled without the parser: an open fence in the streaming tail
//! and code chunk content sliced straight from the source.

use crate::model::*;
use crate::highlight::{self, Lang};
use crate::walk::{CODE_CHUNK_LINES, code_state_hash, hash};

#[derive(Clone, Debug)]
pub struct Fence {
    pub ch: u8,
    pub len: usize,
    pub lang: Option<String>,
    pub content_start: usize,
    pub lexer: Option<&'static Lang>,
}

impl Fence {
    pub fn lang_hash(&self) -> u64 {
        self.lang
            .as_deref()
            .map_or(0, |l| hash(l.as_bytes()).rotate_left(7))
    }
}

/// A column-0 opening fence on the first non-blank line at `from`, with an info string the
/// parser would pass through unchanged.
pub fn open_at(src: &str, from: usize, highlight: bool) -> Option<Fence> {
    let b = src.as_bytes();
    let mut p = from;
    loop {
        let nl = memchr::memchr(b'\n', &b[p..])? + p;
        let line = &src[p..nl];
        if line.trim().is_empty() {
            p = nl + 1;
            continue;
        }
        let ch = *line.as_bytes().first()?;
        if ch != b'`' && ch != b'~' {
            return None;
        }
        let len = line.bytes().take_while(|&c| c == ch).count();
        if len < 3 {
            return None;
        }
        let info = line[len..].trim();
        if (ch == b'`' && info.contains('`'))
            || info.contains('\\')
            || info.contains('&')
            || info.contains('\r')
        {
            return None;
        }
        let l = info
            .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
            .next()
            .unwrap_or("");
        return Some(Fence {
            ch,
            len,
            lexer: if highlight { highlight::lang_for(l) } else { None },
            lang: if l.is_empty() {
                None
            } else {
                Some(l.to_string())
            },
            content_start: nl + 1,
        });
    }
}

pub fn is_closing(line: &str, f: &Fence) -> bool {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return false;
    }
    let n = t.bytes().take_while(|&c| c == f.ch).count();
    n >= f.len && t[n..].trim().is_empty()
}

pub fn unsafe_bytes(s: &[u8]) -> bool {
    memchr::memchr2(b'\r', b'\0', s).is_some()
}

/// End of the content: start of the closing fence line, or `end` if unterminated.
pub fn content_end(src: &str, f: &Fence, end: usize) -> Option<usize> {
    let mut p = f.content_start;
    while p < end {
        let nl = memchr::memchr(b'\n', &src.as_bytes()[p..end]).map_or(end, |i| p + i + 1);
        if is_closing(&src[p..nl], f) {
            return Some(p);
        }
        p = nl;
    }
    Some(end)
}

/// Chunk boundaries matching the walker, with the lexer state at each: a new chunk starts after
/// every CODE_CHUNK_LINES newlines, but only when more bytes follow.
pub fn chunk_starts(src: &str, f: &Fence, start: usize, end: usize) -> Vec<(usize, u32)> {
    let mut out = vec![(start, 0)];
    let mut n = 0u32;
    let mut from = start;
    let mut state = 0;
    for i in memchr::memchr_iter(b'\n', &src.as_bytes()[start..end]) {
        n += 1;
        if n == CODE_CHUNK_LINES {
            n = 0;
            let next = start + i + 1;
            if next < end {
                if let Some(l) = f.lexer {
                    state = highlight::lex(l, &src[from..next], state, 0, None);
                }
                from = next;
                out.push((next, state));
            }
        }
    }
    out
}

pub fn chunk_desc(src: &str, f: &Fence, start: usize, end: usize, first: bool, state: u32) -> LeafDesc {
    let bytes = &src.as_bytes()[start..end];
    let mut flags = leaf_flags::FENCED;
    if first {
        flags |= leaf_flags::FIRST_CHUNK;
    }
    LeafDesc {
        kind: kind::CODE,
        level: 0,
        flags,
        containers: Containers::new(),
        start,
        end,
        lines: memchr::memchr_iter(b'\n', bytes).count() as u32,
        hash: hash(bytes) ^ f.lang_hash() ^ code_state_hash(state),
    }
}

pub fn content(src: &str, f: &Fence, start: usize, end: usize, state: u32) -> Content {
    let mut runs = Vec::new();
    if let Some(l) = f.lexer {
        highlight::lex(l, &src[start..end], state, 0, Some(&mut runs));
    }
    Content {
        text: src[start..end].to_string(),
        runs,
        lang: f.lang.clone(),
        ..Default::default()
    }
}

/// Streaming state for a tail that is one open top-level fence.
pub struct CodeTail {
    pub fence: Fence,
    pub scanned: usize,
    pub chunks: Vec<LeafDesc>,
    /// Lexer state where each chunk starts.
    pub states: Vec<u32>,
}

impl CodeTail {
    /// Advances over newly appended text. Returns false when the fence closed or the text needs
    /// the parser, in which case the caller falls back to a full tail reparse.
    pub fn advance(&mut self, src: &str) -> bool {
        let complete = src.rfind('\n').map_or(0, |i| i + 1).max(self.scanned);
        let mut p = self.scanned;
        while p < complete {
            let nl =
                memchr::memchr(b'\n', &src.as_bytes()[p..complete]).map_or(complete, |i| p + i + 1);
            if is_closing(&src[p..nl], &self.fence) {
                return false;
            }
            p = nl;
        }
        if unsafe_bytes(&src.as_bytes()[self.scanned..]) {
            return false;
        }
        self.scanned = complete;
        let partial = src[complete..].trim_start();
        let visible =
            if !partial.is_empty() && partial.bytes().all(|c| c == self.fence.ch || c == b' ') {
                complete
            } else {
                src.len()
            };
        self.rebuild(src, visible);
        true
    }

    pub fn rebuild(&mut self, src: &str, visible: usize) {
        let cs = self.fence.content_start;
        let restart = self.chunks.pop().map_or(cs, |c| c.start.max(cs));
        let mut state = self.states.pop().unwrap_or(0);
        let mut p = restart;
        loop {
            let mut n = 0u32;
            let mut q = visible;
            for i in memchr::memchr_iter(b'\n', &src.as_bytes()[p..visible]) {
                n += 1;
                if n == CODE_CHUNK_LINES {
                    q = p + i + 1;
                    break;
                }
            }
            if q > visible {
                q = visible;
            }
            self.chunks
                .push(chunk_desc(src, &self.fence, p, q, p == cs, state));
            self.states.push(state);
            if q >= visible {
                break;
            }
            if let Some(l) = self.fence.lexer {
                state = highlight::lex(l, &src[p..q], state, 0, None);
            }
            p = q;
        }
        let last = self.chunks.len() - 1;
        self.chunks[last].flags |= leaf_flags::LAST_CHUNK;
    }
}
