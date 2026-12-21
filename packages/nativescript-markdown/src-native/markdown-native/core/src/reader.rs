//! Reference decoder for the op stream; platform readers mirror it.

use crate::encode::{TextEncoding, op};
use crate::model::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub id: u32,
    pub kind: u8,
    pub level: u8,
    pub flags: u16,
    pub size: u32,
    pub lines: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub header: Header,
    pub containers: Vec<Container>,
    pub content: Option<Content>,
}

#[derive(Default, Debug)]
pub struct Model {
    pub blocks: Vec<Block>,
}

struct Cursor<'a> {
    b: &'a [u8],
    p: usize,
    enc: TextEncoding,
}

impl Cursor<'_> {
    fn u8(&mut self) -> u8 {
        let v = self.b[self.p];
        self.p += 1;
        v
    }
    fn u16(&mut self) -> u16 {
        let v = u16::from_le_bytes([self.b[self.p], self.b[self.p + 1]]);
        self.p += 2;
        v
    }
    fn u32(&mut self) -> u32 {
        let v = u32::from_le_bytes(self.b[self.p..self.p + 4].try_into().unwrap());
        self.p += 4;
        v
    }
    fn pad(&mut self) {
        self.p = (self.p + 3) & !3;
    }
    /// Returns the decoded string and, for UTF-16, a unit -> byte offset map.
    fn text(&mut self) -> (String, Vec<u32>) {
        let n = self.u32() as usize;
        let r = match self.enc {
            TextEncoding::Utf8 => {
                let s = std::str::from_utf8(&self.b[self.p..self.p + n])
                    .unwrap()
                    .to_string();
                self.p += n;
                (s, Vec::new())
            }
            TextEncoding::Utf16 => {
                let units: Vec<u16> = (0..n).map(|_| self.u16()).collect();
                let s = String::from_utf16(&units).unwrap();
                let mut map = Vec::with_capacity(n + 1);
                let mut byte = 0u32;
                for c in s.chars() {
                    for _ in 0..c.len_utf16() {
                        map.push(byte);
                    }
                    byte += c.len_utf8() as u32;
                }
                map.push(byte);
                (s, map)
            }
        };
        self.pad();
        r
    }
}

impl Model {
    pub fn apply(&mut self, bytes: &[u8], enc: TextEncoding) {
        let mut c = Cursor {
            b: bytes,
            p: 0,
            enc,
        };
        while c.p < bytes.len() {
            let code = c.u8();
            c.pad();
            match code {
                op::RESET => self.blocks.clear(),
                op::INSERT => {
                    let at = c.u32() as usize;
                    let n = c.u32() as usize;
                    let items: Vec<Block> = (0..n)
                        .map(|_| Block {
                            header: header(&mut c),
                            containers: Vec::new(),
                            content: None,
                        })
                        .collect();
                    self.blocks.splice(at..at, items);
                }
                op::REMOVE => {
                    let at = c.u32() as usize;
                    let n = c.u32() as usize;
                    self.blocks.drain(at..at + n);
                }
                op::UPDATE => {
                    let at = c.u32() as usize;
                    let h = header(&mut c);
                    let b = &mut self.blocks[at];
                    if b.header.id != h.id {
                        b.content = None;
                    }
                    b.header = h;
                }
                op::CONTENT => {
                    let at = c.u32() as usize;
                    let id = c.u32();
                    let n = c.u32();
                    let containers = (0..n)
                        .map(|_| Container {
                            kind: c.u8(),
                            flags: c.u8(),
                            depth: c.u16(),
                            number: c.u32(),
                        })
                        .collect();
                    let content = content(&mut c);
                    let b = &mut self.blocks[at];
                    assert_eq!(b.header.id, id, "content for wrong block");
                    b.containers = containers;
                    b.content = Some(content);
                }
                op::APPEND => {
                    let at = c.u32() as usize;
                    let id = c.u32();
                    let keep_units = c.u32() as usize;
                    let keep_runs = c.u32() as usize;
                    let keep_links = c.u32() as usize;
                    let b = &mut self.blocks[at];
                    assert_eq!(b.header.id, id, "append for wrong block");
                    let old = b.content.as_mut().expect("append without content");
                    let keep = match c.enc {
                        TextEncoding::Utf8 => keep_units,
                        TextEncoding::Utf16 => {
                            let mut units = 0;
                            old.text
                                .char_indices()
                                .find(|(_, ch)| {
                                    let at_keep = units >= keep_units;
                                    units += ch.len_utf16();
                                    at_keep
                                })
                                .map_or(old.text.len(), |(i, _)| i)
                        }
                    };
                    let (rest, _) = c.text();
                    old.text.truncate(keep);
                    old.text.push_str(&rest);
                    let map = byte_map(&old.text, c.enc);
                    let back = |u: u32| if map.is_empty() { u } else { map[u as usize] };
                    old.runs.truncate(keep_runs);
                    let n = c.u32();
                    for _ in 0..n {
                        let (start, end, style, payload) = (c.u32(), c.u32(), c.u32(), c.u32());
                        old.runs.push(Run {
                            start: back(start),
                            end: back(end),
                            style,
                            payload,
                        });
                    }
                    old.links.truncate(keep_links);
                    let n = c.u32();
                    for _ in 0..n {
                        let url = c.text().0;
                        let title = c.text().0;
                        old.links.push(LinkTarget { url, title });
                    }
                }
                other => panic!("bad op {other} at {}", c.p),
            }
        }
    }
}

fn header(c: &mut Cursor) -> Header {
    let id = c.u32();
    let kind = c.u8();
    let level = c.u8();
    let flags = c.u16();
    let size = c.u32();
    let lines = c.u32();
    Header {
        id,
        kind,
        level,
        flags,
        size,
        lines,
    }
}

fn content(c: &mut Cursor) -> Content {
    let (text, map) = c.text();
    let back = |u: u32| if map.is_empty() { u } else { map[u as usize] };
    let nruns = c.u32();
    let runs = (0..nruns)
        .map(|_| {
            let start = back(c.u32());
            let end = back(c.u32());
            Run {
                start,
                end,
                style: c.u32(),
                payload: c.u32(),
            }
        })
        .collect();
    let nlinks = c.u32();
    let links = (0..nlinks)
        .map(|_| LinkTarget {
            url: c.text().0,
            title: c.text().0,
        })
        .collect();
    let lang = c.text().0;
    let cols = c.u32();
    let table = if cols == 0 {
        None
    } else {
        let head_rows = c.u32();
        let rows = c.u32();
        let aligns = (0..cols).map(|_| c.u8()).collect();
        c.pad();
        let n = c.u32();
        let cells = (0..n)
            .map(|_| Cell {
                row: c.u32(),
                col: c.u32(),
                start: back(c.u32()),
                end: back(c.u32()),
            })
            .collect();
        Some(Table {
            aligns,
            head_rows,
            rows,
            cells,
        })
    };
    Content {
        text,
        runs,
        links,
        lang: if lang.is_empty() { None } else { Some(lang) },
        table,
    }
}

/// UTF-16 unit -> byte offset for `s`; empty for UTF-8.
fn byte_map(s: &str, enc: TextEncoding) -> Vec<u32> {
    if enc == TextEncoding::Utf8 {
        return Vec::new();
    }
    let mut map = Vec::with_capacity(s.len() + 1);
    let mut byte = 0u32;
    for ch in s.chars() {
        for _ in 0..ch.len_utf16() {
            map.push(byte);
        }
        byte += ch.len_utf8() as u32;
    }
    map.push(byte);
    map
}
