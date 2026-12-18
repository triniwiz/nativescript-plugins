//! Page boxes and rotation read straight from a file's page tree, so geometry for many pages
//! (outline and link destinations) doesn't make PDFium parse each page's content. Files that can't
//! be read this way, such as encrypted ones whose page tree sits in object streams, return `None`
//! and callers load pages instead.

use crate::source::PositionalFile;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;

const MAX_DEPTH: usize = 32;
const MAX_OBJECT_WINDOW: usize = 1 << 20;

/// Crop box (clipped to the media box) and quarter turns, as PDFium computes them.
#[derive(Debug, Copy, Clone, PartialEq)]
pub(crate) struct RawPageBox {
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
    pub rotation: i32,
}

#[derive(Debug, Clone, PartialEq)]
enum Obj {
    Null,
    Bool,
    Num(f64),
    Name(Vec<u8>),
    Str,
    Array(Vec<Obj>),
    Dict(Vec<(Vec<u8>, Obj)>),
    Ref(u32),
}

impl Obj {
    fn get(&self, key: &[u8]) -> Option<&Obj> {
        match self {
            Obj::Dict(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn num(&self) -> Option<f64> {
        match self {
            Obj::Num(n) => Some(*n),
            _ => None,
        }
    }
}

struct Lexer<'b> {
    buf: &'b [u8],
    pos: usize,
}

#[inline]
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | b'\0')
}

#[inline]
fn is_delimiter(c: u8) -> bool {
    matches!(c, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl<'b> Lexer<'b> {
    fn new(buf: &'b [u8], pos: usize) -> Self {
        Self { buf, pos }
    }

    fn skip_space(&mut self) {
        while let Some(&c) = self.buf.get(self.pos) {
            if is_space(c) {
                self.pos += 1;
            } else if c == b'%' {
                while let Some(&c) = self.buf.get(self.pos) {
                    if c == b'\r' || c == b'\n' {
                        break;
                    }
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    fn keyword(&mut self, word: &[u8]) -> bool {
        self.skip_space();
        if self.buf[self.pos.min(self.buf.len())..].starts_with(word) {
            self.pos += word.len();
            true
        } else {
            false
        }
    }

    fn token(&mut self) -> &'b [u8] {
        let start = self.pos;
        while let Some(&c) = self.buf.get(self.pos) {
            if is_space(c) || is_delimiter(c) {
                break;
            }
            self.pos += 1;
        }
        &self.buf[start..self.pos]
    }

    fn unsigned(&mut self) -> Option<u64> {
        self.skip_space();
        let token = self.token();
        if token.is_empty() || !token.iter().all(u8::is_ascii_digit) {
            return None;
        }
        token
            .iter()
            .try_fold(0u64, |n, d| n.checked_mul(10)?.checked_add((d - b'0') as u64))
    }

    fn number(token: &[u8]) -> Option<f64> {
        if token.is_empty()
            || !token
                .iter()
                .all(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.'))
        {
            return None;
        }
        let (negative, digits) = match token[0] {
            b'-' => (true, &token[1..]),
            b'+' => (false, &token[1..]),
            _ => (false, token),
        };
        let mut value = 0f64;
        let mut scale = 0f64;
        for &c in digits {
            match c {
                b'0'..=b'9' => {
                    if scale > 0. {
                        value += (c - b'0') as f64 / scale;
                        scale *= 10.;
                    } else {
                        value = value * 10. + (c - b'0') as f64;
                    }
                }
                b'.' if scale == 0. => scale = 10.,
                _ => {}
            }
        }
        Some(if negative { -value } else { value })
    }

    /// Parses one object; `None` on malformed input or when it runs past the buffer.
    fn object(&mut self, depth: usize) -> Option<Obj> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_space();
        let c = *self.buf.get(self.pos)?;
        match c {
            b'/' => {
                self.pos += 1;
                let raw = self.token();
                let mut name = Vec::with_capacity(raw.len());
                let mut i = 0;
                while i < raw.len() {
                    if raw[i] == b'#' && i + 2 < raw.len() {
                        let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok();
                        if let Some(byte) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                            name.push(byte);
                            i += 3;
                            continue;
                        }
                    }
                    name.push(raw[i]);
                    i += 1;
                }
                Some(Obj::Name(name))
            }
            b'(' => {
                self.pos += 1;
                let mut level = 1;
                while level > 0 {
                    match *self.buf.get(self.pos)? {
                        b'\\' => self.pos += 1,
                        b'(' => level += 1,
                        b')' => level -= 1,
                        _ => {}
                    }
                    self.pos += 1;
                }
                Some(Obj::Str)
            }
            b'<' if self.buf.get(self.pos + 1) == Some(&b'<') => {
                self.pos += 2;
                let mut entries = Vec::new();
                loop {
                    self.skip_space();
                    match *self.buf.get(self.pos)? {
                        b'>' => {
                            if self.buf.get(self.pos + 1) != Some(&b'>') {
                                return None;
                            }
                            self.pos += 2;
                            return Some(Obj::Dict(entries));
                        }
                        b'/' => {
                            let Obj::Name(key) = self.object(depth + 1)? else {
                                return None;
                            };
                            let value = self.object(depth + 1)?;
                            entries.push((key, value));
                        }
                        _ => return None,
                    }
                }
            }
            b'<' => {
                self.pos += 1;
                while *self.buf.get(self.pos)? != b'>' {
                    self.pos += 1;
                }
                self.pos += 1;
                Some(Obj::Str)
            }
            b'[' => {
                self.pos += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_space();
                    if *self.buf.get(self.pos)? == b']' {
                        self.pos += 1;
                        return Some(Obj::Array(items));
                    }
                    items.push(self.object(depth + 1)?);
                }
            }
            _ => {
                let token = self.token();
                match token {
                    b"null" => Some(Obj::Null),
                    b"true" | b"false" => Some(Obj::Bool),
                    _ => {
                        let value = Self::number(token)?;
                        if token.iter().all(u8::is_ascii_digit) {
                            let save = self.pos;
                            if self.unsigned().is_some() && self.keyword(b"R") {
                                return Some(Obj::Ref(value as u32));
                            }
                            self.pos = save;
                        }
                        Some(Obj::Num(value))
                    }
                }
            }
        }
    }
}

#[derive(Copy, Clone)]
enum Entry {
    Offset(u64),
    Compressed(u32, u32),
}

type ObjectStream = Rc<(Vec<u8>, Vec<(u32, usize)>)>;

struct Reader {
    file: PositionalFile,
    entries: Entries,
    streams: RefCell<HashMap<u32, Option<ObjectStream>>>,
    /// Object streams can't be read without decrypting; plain objects only encrypt strings.
    encrypted: bool,
}

/// Cross-reference entries by object number; newer sections are read first and win.
#[derive(Default)]
struct Entries(Vec<Option<Entry>>);

impl Entries {
    fn get(&self, id: u32) -> Option<Entry> {
        self.0.get(id as usize).copied().flatten()
    }

    fn set_if_absent(&mut self, id: u32, entry: Entry) {
        let slot = id as usize;
        if slot > 50_000_000 {
            return;
        }
        if self.0.len() <= slot {
            self.0.resize(slot + 1, None);
        }
        self.0[slot].get_or_insert(entry);
    }
}

impl Reader {
    fn read_at(&self, offset: u64, len: usize) -> Option<Vec<u8>> {
        let len = len.min(self.file.len().saturating_sub(offset) as usize);
        let mut buf = vec![0u8; len];
        let mut filled = 0;
        while filled < len {
            match self.file.read_at(&mut buf[filled..], offset + filled as u64) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        buf.truncate(filled);
        Some(buf)
    }

    /// The object at `offset` and, for streams, its raw data.
    fn indirect_at(&self, offset: u64, want_stream: bool) -> Option<(Obj, Option<Vec<u8>>)> {
        let mut window = 4096;
        loop {
            let buf = self.read_at(offset, window)?;
            let complete = buf.len() < window;
            let mut lexer = Lexer::new(&buf, 0);
            let parsed = lexer
                .unsigned()
                .and_then(|_| lexer.unsigned())
                .filter(|_| lexer.keyword(b"obj"))
                .and_then(|_| lexer.object(0));
            if let Some(obj) = parsed {
                if !want_stream {
                    return Some((obj, None));
                }
                if !lexer.keyword(b"stream") {
                    return None;
                }
                if buf.get(lexer.pos) == Some(&b'\r') {
                    lexer.pos += 1;
                }
                if buf.get(lexer.pos) == Some(&b'\n') {
                    lexer.pos += 1;
                }
                let length = match obj.get(b"Length")? {
                    Obj::Num(n) => *n as usize,
                    Obj::Ref(id) => self.resolve(*id, 1)?.num()? as usize,
                    _ => return None,
                };
                let data = self.read_at(offset + lexer.pos as u64, length)?;
                return (data.len() == length).then_some((obj, Some(data)));
            }
            if complete || window >= MAX_OBJECT_WINDOW {
                return None;
            }
            window *= 4;
        }
    }

    fn resolve(&self, id: u32, depth: usize) -> Option<Obj> {
        if depth > MAX_DEPTH {
            return None;
        }
        match self.entries.get(id)? {
            Entry::Offset(offset) => self.indirect_at(offset, false).map(|(obj, _)| obj),
            Entry::Compressed(_, _) if self.encrypted => None,
            Entry::Compressed(stream, index) => {
                let cached = self.streams.borrow().get(&stream).cloned();
                let decoded = match cached {
                    Some(decoded) => decoded,
                    None => {
                        let decoded = self.decode_object_stream(stream).map(Rc::new);
                        self.streams.borrow_mut().insert(stream, decoded.clone());
                        decoded
                    }
                }?;
                let (data, offsets) = &*decoded;
                let &(number, start) = offsets.get(index as usize)?;
                if number != id {
                    return None;
                }
                Lexer::new(data, start).object(0)
            }
        }
    }

    fn decode_object_stream(&self, id: u32) -> Option<(Vec<u8>, Vec<(u32, usize)>)> {
        let Entry::Offset(offset) = self.entries.get(id)? else {
            return None;
        };
        let (dict, data) = self.indirect_at(offset, true)?;
        let data = decode(&dict, data?)?;
        let count = dict.get(b"N")?.num()? as usize;
        let first = dict.get(b"First")?.num()? as usize;
        let mut lexer = Lexer::new(&data, 0);
        let mut offsets = Vec::with_capacity(count);
        for _ in 0..count {
            let number = lexer.unsigned()? as u32;
            let start = lexer.unsigned()? as usize;
            offsets.push((number, first + start));
        }
        Some((data, offsets))
    }

    fn deref<'o>(&self, obj: &'o Obj, scratch: &'o mut Option<Obj>) -> Option<&'o Obj> {
        match obj {
            Obj::Ref(id) => {
                *scratch = Some(self.resolve(*id, 0)?);
                scratch.as_ref()
            }
            other => Some(other),
        }
    }

    fn rect(&self, obj: Option<&Obj>) -> Option<[f32; 4]> {
        let mut scratch = None;
        let Obj::Array(items) = self.deref(obj?, &mut scratch)? else {
            return None;
        };
        if items.len() != 4 {
            return None;
        }
        let mut out = [0f32; 4];
        for (slot, item) in out.iter_mut().zip(items) {
            let mut scratch = None;
            *slot = self.deref(item, &mut scratch)?.num()? as f32;
        }
        Some(out)
    }
}

fn decode(dict: &Obj, data: Vec<u8>) -> Option<Vec<u8>> {
    let filter = match dict.get(b"Filter") {
        None => return Some(data),
        Some(Obj::Name(name)) => name.as_slice(),
        Some(Obj::Array(items)) if items.len() == 1 => match &items[0] {
            Obj::Name(name) => name.as_slice(),
            _ => return None,
        },
        _ => return None,
    };
    if filter != b"FlateDecode" {
        return None;
    }
    let inflated = miniz_oxide::inflate::decompress_to_vec_zlib(&data)
        .ok()
        .or_else(|| miniz_oxide::inflate::decompress_to_vec(data.get(2..)?).ok())?;
    let params = match dict.get(b"DecodeParms") {
        Some(Obj::Array(items)) => items.first(),
        other => other,
    };
    let predictor = params
        .and_then(|p| p.get(b"Predictor"))
        .and_then(Obj::num)
        .unwrap_or(1.) as u32;
    if predictor < 10 {
        return (predictor == 1).then_some(inflated);
    }
    let columns = params
        .and_then(|p| p.get(b"Columns"))
        .and_then(Obj::num)
        .unwrap_or(1.) as usize;
    unpredict_png(&inflated, columns)
}

/// Reverses PNG row filters (one byte per sample, as cross-reference streams use).
fn unpredict_png(data: &[u8], columns: usize) -> Option<Vec<u8>> {
    let row = columns + 1;
    if columns == 0 || data.len() % row != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() / row * columns);
    let mut previous = vec![0u8; columns];
    for chunk in data.chunks_exact(row) {
        let (kind, src) = (chunk[0], &chunk[1..]);
        let mut line = vec![0u8; columns];
        for i in 0..columns {
            let left = if i > 0 { line[i - 1] } else { 0 };
            let up = previous[i];
            let up_left = if i > 0 { previous[i - 1] } else { 0 };
            line[i] = match kind {
                0 => src[i],
                1 => src[i].wrapping_add(left),
                2 => src[i].wrapping_add(up),
                3 => src[i].wrapping_add(((left as u16 + up as u16) / 2) as u8),
                4 => {
                    let p = left as i16 + up as i16 - up_left as i16;
                    let (pa, pb, pc) = ((p - left as i16).abs(), (p - up as i16).abs(), (p - up_left as i16).abs());
                    let predicted = if pa <= pb && pa <= pc {
                        left
                    } else if pb <= pc {
                        up
                    } else {
                        up_left
                    };
                    src[i].wrapping_add(predicted)
                }
                _ => return None,
            };
        }
        out.extend_from_slice(&line);
        previous = line;
    }
    Some(out)
}

fn find_startxref(reader: &Reader) -> Option<u64> {
    let len = reader.file.len();
    let tail = 2048.min(len);
    let buf = reader.read_at(len - tail, tail as usize)?;
    let at = buf.windows(9).rposition(|w| w == b"startxref")?;
    Lexer::new(&buf, at + 9).unsigned()
}

/// Reads one cross-reference section at `offset`, keeping entries already set by newer sections.
/// Returns its trailer dictionary.
fn read_xref_section(reader: &mut Reader, offset: u64) -> Option<Obj> {
    let head = reader.read_at(offset, 4)?;
    if head == b"xref" {
        read_xref_table(reader, offset)
    } else {
        read_xref_stream(reader, offset)
    }
}

fn read_xref_table(reader: &mut Reader, offset: u64) -> Option<Obj> {
    let mut window = 64 * 1024;
    loop {
        let buf = reader.read_at(offset, window)?;
        let complete = buf.len() < window;
        let mut lexer = Lexer::new(&buf, 4);
        let mut found = Vec::new();
        let parsed = (|| {
            loop {
                lexer.skip_space();
                if lexer.keyword(b"trailer") {
                    return lexer.object(0);
                }
                let start = lexer.unsigned()? as u32;
                let count = lexer.unsigned()? as u32;
                for i in 0..count {
                    let position = lexer.unsigned()?;
                    lexer.unsigned()?;
                    lexer.skip_space();
                    let kind = *lexer.buf.get(lexer.pos)?;
                    lexer.pos += 1;
                    if kind == b'n' {
                        found.push((start + i, position));
                    }
                }
            }
        })();
        if let Some(trailer) = parsed {
            for (id, position) in found {
                reader.entries.set_if_absent(id, Entry::Offset(position));
            }
            if let Some(stream) = trailer.get(b"XRefStm").and_then(Obj::num) {
                read_xref_stream(reader, stream as u64);
            }
            return Some(trailer);
        }
        if complete || window >= 64 * MAX_OBJECT_WINDOW {
            return None;
        }
        window *= 4;
    }
}

fn read_xref_stream(reader: &mut Reader, offset: u64) -> Option<Obj> {
    let (dict, data) = reader.indirect_at(offset, true)?;
    let data = decode(&dict, data?)?;
    let Obj::Array(widths) = dict.get(b"W")? else {
        return None;
    };
    let widths: Vec<usize> = widths.iter().map(|w| w.num().map(|n| n as usize)).collect::<Option<_>>()?;
    if widths.len() != 3 || widths.iter().any(|&w| w > 8) {
        return None;
    }
    let row: usize = widths.iter().sum();
    let size = dict.get(b"Size")?.num()? as u32;
    let ranges: Vec<(u32, u32)> = match dict.get(b"Index") {
        Some(Obj::Array(items)) => items
            .chunks_exact(2)
            .map(|pair| Some((pair[0].num()? as u32, pair[1].num()? as u32)))
            .collect::<Option<_>>()?,
        _ => vec![(0, size)],
    };
    let field = |bytes: &[u8], default: u64| -> u64 {
        if bytes.is_empty() {
            default
        } else {
            bytes.iter().fold(0u64, |n, &b| (n << 8) | b as u64)
        }
    };
    let mut rows = data.chunks_exact(row.max(1));
    for (start, count) in ranges {
        for i in 0..count {
            let entry = rows.next()?;
            let (a, rest) = entry.split_at(widths[0]);
            let (b, c) = rest.split_at(widths[1]);
            let id = start + i;
            match field(a, 1) {
                1 => reader.entries.set_if_absent(id, Entry::Offset(field(b, 0))),
                2 => reader
                    .entries
                    .set_if_absent(id, Entry::Compressed(field(b, 0) as u32, field(c, 0) as u32)),
                _ => {}
            }
        }
    }
    Some(dict)
}

/// Every page's box in page-tree order, or `None` when the file can't be read this way.
pub(crate) fn read_page_boxes(path: &Path) -> Option<Vec<RawPageBox>> {
    let mut reader = Reader {
        file: PositionalFile::open(path).ok()?,
        entries: Entries::default(),
        streams: RefCell::new(HashMap::new()),
        encrypted: false,
    };
    let mut offset = find_startxref(&reader)?;
    let mut seen = HashSet::new();
    let mut root = None;
    while seen.insert(offset) {
        let trailer = read_xref_section(&mut reader, offset)?;
        if root.is_none() {
            reader.encrypted = trailer.get(b"Encrypt").is_some();
            root = match trailer.get(b"Root") {
                Some(Obj::Ref(id)) => Some(*id),
                _ => return None,
            };
        }
        match trailer.get(b"Prev").and_then(Obj::num) {
            Some(prev) => offset = prev as u64,
            None => break,
        }
    }
    let catalog = reader.resolve(root?, 0)?;
    let Some(Obj::Ref(pages)) = catalog.get(b"Pages") else {
        return None;
    };
    let mut out = Vec::new();
    let mut visited = HashSet::new();
    walk(&reader, *pages, None, None, 0, 0, &mut visited, &mut out)?;
    Some(out)
}

#[allow(clippy::too_many_arguments)]
fn walk(
    reader: &Reader,
    id: u32,
    media: Option<[f32; 4]>,
    crop: Option<[f32; 4]>,
    rotate: i64,
    depth: usize,
    visited: &mut HashSet<u32>,
    out: &mut Vec<RawPageBox>,
) -> Option<()> {
    if depth > MAX_DEPTH || !visited.insert(id) {
        return None;
    }
    let node = reader.resolve(id, 0)?;
    let media = reader.rect(node.get(b"MediaBox")).or(media);
    let crop = reader.rect(node.get(b"CropBox")).or(crop);
    let rotate = match node.get(b"Rotate") {
        Some(value) => {
            let mut scratch = None;
            reader.deref(value, &mut scratch)?.num()? as i64
        }
        None => rotate,
    };
    let is_page = match node.get(b"Type") {
        Some(Obj::Name(name)) => name == b"Page",
        _ => node.get(b"Kids").is_none(),
    };
    if is_page {
        out.push(page_box(media, crop, rotate));
        return Some(());
    }
    let mut scratch = None;
    let Obj::Array(kids) = reader.deref(node.get(b"Kids")?, &mut scratch)? else {
        return None;
    };
    for kid in kids {
        let Obj::Ref(kid) = kid else {
            return None;
        };
        walk(reader, *kid, media, crop, rotate, depth + 1, visited, out)?;
    }
    Some(())
}

fn normalize(r: [f32; 4]) -> [f32; 4] {
    [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]
}

fn page_box(media: Option<[f32; 4]>, crop: Option<[f32; 4]>, rotate: i64) -> RawPageBox {
    let empty = |r: &[f32; 4]| r[0] >= r[2] || r[1] >= r[3];
    let media = media.map(normalize).filter(|r| !empty(r)).unwrap_or([0., 0., 612., 792.]);
    let bbox = match crop.map(normalize).filter(|r| !empty(r)) {
        Some(c) => {
            let r = [c[0].max(media[0]), c[1].max(media[1]), c[2].min(media[2]), c[3].min(media[3])];
            if empty(&r) { [0.; 4] } else { r }
        }
        None => media,
    };
    RawPageBox {
        left: bbox[0],
        bottom: bbox[1],
        right: bbox[2],
        top: bbox[3],
        rotation: ((rotate / 90) % 4 + 4) as i32 % 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_objects() {
        let mut lexer = Lexer::new(b"<< /Type /Page /Kids [3 0 R 4 0 R] /MediaBox [0 0 612.5 -7] /T (a\\)b(c)) /H <00ff> /N#20x 1 >>", 0);
        let obj = lexer.object(0).unwrap();
        assert_eq!(obj.get(b"Type"), Some(&Obj::Name(b"Page".to_vec())));
        assert_eq!(obj.get(b"Kids"), Some(&Obj::Array(vec![Obj::Ref(3), Obj::Ref(4)])));
        assert_eq!(
            obj.get(b"MediaBox"),
            Some(&Obj::Array(vec![Obj::Num(0.), Obj::Num(0.), Obj::Num(612.5), Obj::Num(-7.)]))
        );
        assert_eq!(obj.get(b"N x"), Some(&Obj::Num(1.)));
    }

    #[test]
    fn png_up_predictor() {
        let data = [2, 1, 2, 2, 1, 1];
        assert_eq!(unpredict_png(&data, 2).unwrap(), vec![1, 2, 2, 3]);
    }

    #[test]
    fn boxes_follow_pdfium() {
        let b = page_box(Some([0., 0., 600., 800.]), Some([10., 20., 700., 300.]), -90);
        assert_eq!(b, RawPageBox { left: 10., bottom: 20., right: 600., top: 300., rotation: 3 });
        assert_eq!(page_box(None, None, 450).rotation, 1);
    }
}
