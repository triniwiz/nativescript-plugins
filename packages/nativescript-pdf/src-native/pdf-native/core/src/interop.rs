//! Glue shared by the platform bindings: view-space destinations, JSON for cold-path results
//! (1-based pages, view-space rects as `{x, y, width, height}`) and packed search results.

use crate::document::PdfNativeDocument;
use crate::types::*;
use pdfium_render::prelude::{PdfiumError, PdfiumInternalError};
use std::fmt::Write;

/// A destination whose coordinates are view space of its page.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PdfNativeViewDestination {
    pub page_index: u32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub zoom: Option<f32>,
}

impl<'a> PdfNativeDocument<'a> {
    pub fn destination_to_view(&self, destination: &PdfNativeDestination) -> PdfNativeViewDestination {
        let mut out = PdfNativeViewDestination {
            page_index: destination.page_index,
            x: None,
            y: None,
            zoom: destination.zoom,
        };
        if destination.x.is_none() && destination.y.is_none() {
            return out;
        }
        if let Ok(geometry) = self.page_geometry(destination.page_index) {
            let (x, y) = geometry.to_view(
                destination.x.unwrap_or(geometry.left),
                destination.y.unwrap_or(geometry.top),
            );
            let (has_x, has_y) = if geometry.rotation % 2 == 1 {
                (destination.y.is_some(), destination.x.is_some())
            } else {
                (destination.x.is_some(), destination.y.is_some())
            };
            out.x = has_x.then_some(x);
            out.y = has_y.then_some(y);
        }
        out
    }

    /// The target page must exist; coordinates are dropped otherwise.
    pub fn destination_from_view(&self, destination: &PdfNativeViewDestination) -> PdfNativeDestination {
        let mut out = PdfNativeDestination {
            page_index: destination.page_index,
            x: None,
            y: None,
            zoom: destination.zoom,
        };
        if destination.x.is_none() && destination.y.is_none() {
            return out;
        }
        if let Ok(geometry) = self.page_geometry(destination.page_index) {
            let (x, y) = geometry.to_page(destination.x.unwrap_or(0.), destination.y.unwrap_or(0.));
            let (has_x, has_y) = if geometry.rotation % 2 == 1 {
                (destination.y.is_some(), destination.x.is_some())
            } else {
                (destination.x.is_some(), destination.y.is_some())
            };
            out.x = has_x.then_some(x);
            out.y = has_y.then_some(y);
        }
        out
    }

    /// `[{page, rect, url?, destination?}]`; launch and unsupported actions carry neither target.
    pub fn links_json(&self, index: u32) -> Result<String, PdfiumError> {
        let mut links = Vec::new();
        self.page_links(index, &mut links)?;
        if links.iter().filter(|l| is_positioned(&l.target)).count() > PREFETCH_THRESHOLD {
            self.prefetch_geometry();
        }
        let mut out = String::with_capacity(16 + links.len() * 96);
        out.push('[');
        for (i, link) in links.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            self.write_link(&mut out, index, link);
        }
        out.push(']');
        Ok(out)
    }

    pub fn link_at_point_json(&self, index: u32, x: f32, y: f32) -> Result<Option<String>, PdfiumError> {
        Ok(self.link_at_point(index, x, y)?.map(|link| {
            let mut out = String::with_capacity(128);
            self.write_link(&mut out, index, &link);
            out
        }))
    }

    /// `[{title, open, url?, destination?, children?}]`.
    pub fn outline_json(&self) -> String {
        let outline = self.outline();
        if positioned_targets(&outline) > PREFETCH_THRESHOLD {
            self.prefetch_geometry();
        }
        let mut out = String::with_capacity(64 + outline.len() * 96);
        self.write_outline(&mut out, &outline);
        out
    }

    /// Info-dictionary values; dates are ISO 8601 strings.
    pub fn metadata_json(&self) -> String {
        let metadata = self.metadata();
        let mut out = String::with_capacity(256);
        out.push('{');
        let mut first = true;
        for (key, name) in [
            (PdfNativeMetadataKey::Title, "title"),
            (PdfNativeMetadataKey::Subject, "subject"),
            (PdfNativeMetadataKey::Author, "author"),
            (PdfNativeMetadataKey::Keywords, "keywords"),
            (PdfNativeMetadataKey::Creator, "creator"),
            (PdfNativeMetadataKey::Producer, "producer"),
        ] {
            if let Some(value) = metadata.get(key) {
                write_key(&mut out, &mut first, name);
                write_str(&mut out, value);
            }
        }
        for (key, name) in [
            (PdfNativeMetadataKey::CreationDate, "creationDate"),
            (PdfNativeMetadataKey::ModificationDate, "modificationDate"),
        ] {
            if let Some(date) = metadata.get(key).and_then(PdfNativeDate::parse) {
                write_key(&mut out, &mut first, name);
                write_iso_date(&mut out, &date);
            }
        }
        out.push('}');
        out
    }

    fn write_link(&self, out: &mut String, index: u32, link: &PdfNativeLink) {
        out.push_str("{\"page\":");
        let _ = write!(out, "{}", index + 1);
        out.push_str(",\"rect\":");
        write_rect(out, &link.rect);
        self.write_target(out, &link.target);
        out.push('}');
    }

    fn write_target(&self, out: &mut String, target: &PdfNativeLinkTarget) {
        match target {
            PdfNativeLinkTarget::Uri(url) => {
                out.push_str(",\"url\":");
                write_str(out, url);
            }
            PdfNativeLinkTarget::Destination(destination) => {
                out.push_str(",\"destination\":");
                write_destination(out, &self.destination_to_view(destination));
            }
            PdfNativeLinkTarget::External(_) | PdfNativeLinkTarget::Unsupported => {}
        }
    }

    fn write_outline(&self, out: &mut String, items: &[PdfNativeOutlineItem]) {
        out.push('[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"title\":");
            write_str(out, &item.title);
            out.push_str(if item.open { ",\"open\":true" } else { ",\"open\":false" });
            self.write_target(out, &item.target);
            if !item.children.is_empty() {
                out.push_str(",\"children\":");
                self.write_outline(out, &item.children);
            }
            out.push('}');
        }
        out.push(']');
    }
}

/// Above this many positioned destinations, page geometry is read from the page tree in one go.
const PREFETCH_THRESHOLD: usize = 8;

fn is_positioned(target: &PdfNativeLinkTarget) -> bool {
    matches!(target, PdfNativeLinkTarget::Destination(d) if d.x.is_some() || d.y.is_some())
}

fn positioned_targets(items: &[PdfNativeOutlineItem]) -> usize {
    items
        .iter()
        .map(|item| is_positioned(&item.target) as usize + positioned_targets(&item.children))
        .sum()
}

/// Stable codes for open failures: 1 file, 2 format, 3 password, 4 security, 5 other.
pub fn error_code(error: &PdfiumError) -> i32 {
    match error {
        PdfiumError::IoError(_) | PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FileError) => 1,
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError) => 2,
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => 3,
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::SecurityError) => 4,
        _ => 5,
    }
}

/// A readable message that does not depend on `Debug` formatting, which release builds may strip.
pub fn error_message(error: &PdfiumError) -> String {
    match error {
        PdfiumError::IoError(e) => e.to_string(),
        PdfiumError::PageIndexOutOfBounds => "Page index out of bounds".into(),
        PdfiumError::PdfiumLibraryInternalError(e) => match e {
            PdfiumInternalError::FileError => "Unable to read the file",
            PdfiumInternalError::FormatError => "Invalid or corrupt PDF",
            PdfiumInternalError::PasswordError => "Incorrect password",
            PdfiumInternalError::SecurityError => "Unsupported security handler",
            PdfiumInternalError::PageError => "Unable to load the page",
            PdfiumInternalError::Unknown => "PDFium failed",
        }
        .into(),
        _ => "PDF operation failed".into(),
    }
}

/// Builds a tree from a pre-order list where each item carries its depth (0 at the top level).
pub fn outline_from_depths(
    items: impl IntoIterator<Item = (u32, PdfNativeOutlineItem)>,
) -> Vec<PdfNativeOutlineItem> {
    fn attach(
        item: PdfNativeOutlineItem,
        open: &mut [PdfNativeOutlineItem],
        roots: &mut Vec<PdfNativeOutlineItem>,
    ) {
        match open.last_mut() {
            Some(parent) => parent.children.push(item),
            None => roots.push(item),
        }
    }
    let mut roots = Vec::new();
    let mut open: Vec<PdfNativeOutlineItem> = Vec::new();
    for (depth, item) in items {
        while open.len() > depth as usize {
            let done = open.pop().unwrap();
            attach(done, &mut open, &mut roots);
        }
        open.push(item);
    }
    while let Some(done) = open.pop() {
        attach(done, &mut open, &mut roots);
    }
    roots
}

/// Appends one page of matches to `out` as `[start, count, rect_count, (x, y, width, height)...]`
/// per match and returns the number of floats written.
pub fn pack_page_matches(matches: &PdfNativePageMatches, out: &mut Vec<f32>) -> usize {
    let before = out.len();
    out.reserve(matches.matches.len() * 3 + matches.rects.len() * 4);
    for m in &matches.matches {
        out.push(m.start as f32);
        out.push(m.count as f32);
        out.push(m.rects_len as f32);
        for rect in matches.rects_for(m) {
            push_rect(out, rect);
        }
    }
    out.len() - before
}

#[inline]
pub fn push_rect(out: &mut Vec<f32>, rect: &PdfNativeRect) {
    out.push(rect.left);
    out.push(rect.top);
    out.push(rect.width());
    out.push(rect.height());
}

fn write_key(out: &mut String, first: &mut bool, key: &str) {
    if !*first {
        out.push(',');
    }
    *first = false;
    out.push('"');
    out.push_str(key);
    out.push_str("\":");
}

fn write_num(out: &mut String, value: f32) {
    if value.is_finite() {
        let _ = write!(out, "{value}");
    } else {
        out.push('0');
    }
}

fn write_rect(out: &mut String, rect: &PdfNativeRect) {
    out.push_str("{\"x\":");
    write_num(out, rect.left);
    out.push_str(",\"y\":");
    write_num(out, rect.top);
    out.push_str(",\"width\":");
    write_num(out, rect.width());
    out.push_str(",\"height\":");
    write_num(out, rect.height());
    out.push('}');
}

fn write_destination(out: &mut String, destination: &PdfNativeViewDestination) {
    let _ = write!(out, "{{\"page\":{}", destination.page_index + 1);
    if let Some(x) = destination.x {
        out.push_str(",\"x\":");
        write_num(out, x);
    }
    if let Some(y) = destination.y {
        out.push_str(",\"y\":");
        write_num(out, y);
    }
    if let Some(zoom) = destination.zoom {
        out.push_str(",\"zoom\":");
        write_num(out, zoom);
    }
    out.push('}');
}

fn write_iso_date(out: &mut String, date: &PdfNativeDate) {
    let _ = write!(
        out,
        "\"{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        date.year, date.month, date.day, date.hour, date.minute, date.second
    );
    let offset = date.utc_offset_minutes;
    if offset == 0 {
        out.push_str("Z\"");
    } else {
        let sign = if offset < 0 { '-' } else { '+' };
        let offset = offset.unsigned_abs();
        let _ = write!(out, "{sign}{:02}:{:02}\"", offset / 60, offset % 60);
    }
}

pub fn write_str(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
