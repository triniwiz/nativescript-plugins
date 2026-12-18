use crate::document::PdfNativeDocument;
use crate::pages::{CachedPage, PageGeometry};
use crate::pdfium_guard;
use crate::types::*;
use pdfium_render::prelude::*;
use std::collections::HashSet;
use std::ffi::{c_int, c_ulong, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

const PDFACTION_GOTO: c_ulong = 1;
const PDFACTION_REMOTEGOTO: c_ulong = 2;
const PDFACTION_URI: c_ulong = 3;
const PDFACTION_LAUNCH: c_ulong = 4;
const PDFACTION_EMBEDDEDGOTO: c_ulong = 5;

const PDFDEST_VIEW_FITH: c_ulong = 3;
const PDFDEST_VIEW_FITV: c_ulong = 4;
const PDFDEST_VIEW_FITR: c_ulong = 5;
const PDFDEST_VIEW_FITBH: c_ulong = 7;
const PDFDEST_VIEW_FITBV: c_ulong = 8;

const FPDF_MATCHCASE: c_ulong = 0x1;
const FPDF_MATCHWHOLEWORD: c_ulong = 0x2;
const FPDF_CONSECUTIVE: c_ulong = 0x4;

const FPDF_ANNOT: c_int = 0x01;
const FPDF_LCD_TEXT: c_int = 0x02;
const FPDF_GRAYSCALE: c_int = 0x08;
const FPDF_REVERSE_BYTE_ORDER: c_int = 0x10;
const FPDF_RENDER_LIMITEDIMAGECACHE: c_int = 0x200;
const FPDF_PRINTING: c_int = 0x800;
const FPDF_RENDER_NO_SMOOTHTEXT: c_int = 0x1000;
const FPDF_RENDER_NO_SMOOTHIMAGE: c_int = 0x2000;
const FPDF_RENDER_NO_SMOOTHPATH: c_int = 0x4000;
const FPDFBITMAP_BGRA: c_int = 4;

const MAX_OUTLINE_DEPTH: usize = 64;

/// A prepared query: the UTF-16 encoding is done once and reused for every page.
#[derive(Debug, Clone)]
pub struct PdfNativeSearchQuery {
    utf16: Vec<u16>,
    flags: c_ulong,
}

impl PdfNativeSearchQuery {
    /// `None` for an empty query.
    pub fn new(text: &str, options: PdfNativeSearchOptions) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let mut utf16: Vec<u16> = text.encode_utf16().collect();
        utf16.push(0);
        let mut flags = 0;
        if options.match_case {
            flags |= FPDF_MATCHCASE;
        }
        if options.whole_word {
            flags |= FPDF_MATCHWHOLEWORD;
        }
        if options.consecutive {
            flags |= FPDF_CONSECUTIVE;
        }
        Some(Self { utf16, flags })
    }
}

/// Pull-based document search: each [PdfNativeSearch::next_page] call searches exactly one page,
/// starting at `start_page` and wrapping around, so callers control pacing and cancellation.
#[derive(Debug, Clone)]
pub struct PdfNativeSearch {
    query: PdfNativeSearchQuery,
    start: u32,
    total: u32,
    searched: u32,
    matches: u32,
}

impl PdfNativeSearch {
    pub fn new(query: PdfNativeSearchQuery, start_page: u32, page_count: u32) -> Self {
        Self {
            query,
            start: if page_count == 0 {
                0
            } else {
                start_page % page_count
            },
            total: page_count,
            searched: 0,
            matches: 0,
        }
    }

    pub fn query(&self) -> &PdfNativeSearchQuery {
        &self.query
    }

    pub fn pages_searched(&self) -> u32 {
        self.searched
    }

    pub fn page_count(&self) -> u32 {
        self.total
    }

    pub fn total_matches(&self) -> u32 {
        self.matches
    }

    pub fn is_finished(&self) -> bool {
        self.searched >= self.total
    }

    /// Searches the next page into `out` (cleared first). Returns `Ok(None)` once every page has
    /// been visited. Pages that fail to load yield an empty result rather than an error.
    pub fn next_page(
        &mut self,
        document: &PdfNativeDocument,
        out: &mut PdfNativePageMatches,
    ) -> Option<u32> {
        if self.is_finished() {
            return None;
        }
        let index = (self.start + self.searched) % self.total;
        self.searched += 1;
        if document.search_page(index, &self.query, out).is_err() {
            out.clear();
            out.page_index = index;
        }
        self.matches += out.len() as u32;
        Some(index)
    }
}

#[inline]
fn utf16_to_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Reads a PDFium "returns byte length including the UTF-16LE terminator" string.
fn read_utf16_bytes(
    scratch: &mut Vec<u16>,
    mut read: impl FnMut(*mut c_void, c_ulong) -> c_ulong,
) -> Option<String> {
    let bytes = read(std::ptr::null_mut(), 0) as usize;
    if bytes <= 2 {
        return None;
    }
    let units = bytes.div_ceil(2);
    scratch.clear();
    scratch.resize(units, 0);
    let written = read(scratch.as_mut_ptr() as *mut c_void, (units * 2) as c_ulong) as usize;
    if written == 0 {
        return None;
    }
    Some(utf16_to_string(&scratch[..written.div_ceil(2).min(units)]))
}

fn read_byte_string(mut read: impl FnMut(*mut c_void, c_ulong) -> c_ulong) -> Option<String> {
    let len = read(std::ptr::null_mut(), 0) as usize;
    if len <= 1 {
        return None;
    }
    let mut buffer = vec![0u8; len];
    let written = read(buffer.as_mut_ptr() as *mut c_void, len as c_ulong) as usize;
    buffer.truncate(written.min(len));
    while buffer.last() == Some(&0) {
        buffer.pop();
    }
    Some(String::from_utf8_lossy(&buffer).into_owned())
}

fn read_destination(
    bindings: &dyn PdfiumLibraryBindings,
    document: FPDF_DOCUMENT,
    dest: FPDF_DEST,
) -> Option<PdfNativeDestination> {
    if dest.is_null() {
        return None;
    }
    let page = unsafe { bindings.FPDFDest_GetDestPageIndex(document, dest) };
    if page < 0 {
        return None;
    }
    let mut destination = PdfNativeDestination::page(page as u32);
    let (mut has_x, mut has_y, mut has_zoom) = (0, 0, 0);
    let (mut x, mut y, mut zoom) = (0f32, 0f32, 0f32);
    if bindings.is_true(unsafe { bindings.FPDFDest_GetLocationInPage(
        dest,
        &mut has_x,
        &mut has_y,
        &mut has_zoom,
        &mut x,
        &mut y,
        &mut zoom,
    ) }) {
        destination.x = bindings.is_true(has_x).then_some(x);
        destination.y = bindings.is_true(has_y).then_some(y);
        destination.zoom = (bindings.is_true(has_zoom) && zoom > 0.).then_some(zoom);
    } else {
        let mut count: c_ulong = 0;
        let mut params = [0f32; 4];
        match unsafe { bindings.FPDFDest_GetView(dest, &mut count, params.as_mut_ptr()) } {
            PDFDEST_VIEW_FITH | PDFDEST_VIEW_FITBH if count >= 1 => destination.y = Some(params[0]),
            PDFDEST_VIEW_FITV | PDFDEST_VIEW_FITBV if count >= 1 => destination.x = Some(params[0]),
            PDFDEST_VIEW_FITR if count >= 4 => {
                destination.x = Some(params[0]);
                destination.y = Some(params[3]);
            }
            _ => {}
        }
    }
    Some(destination)
}

fn action_target(
    bindings: &dyn PdfiumLibraryBindings,
    document: FPDF_DOCUMENT,
    action: FPDF_ACTION,
) -> PdfNativeLinkTarget {
    if action.is_null() {
        return PdfNativeLinkTarget::Unsupported;
    }
    match unsafe { bindings.FPDFAction_GetType(action) } {
        PDFACTION_GOTO => read_destination(
            bindings,
            document,
            unsafe { bindings.FPDFAction_GetDest(document, action) },
        )
        .map_or(
            PdfNativeLinkTarget::Unsupported,
            PdfNativeLinkTarget::Destination,
        ),
        PDFACTION_URI => {
            read_byte_string(|buf, len| unsafe { bindings.FPDFAction_GetURIPath(document, action, buf, len) })
                .map_or(PdfNativeLinkTarget::Unsupported, PdfNativeLinkTarget::Uri)
        }
        PDFACTION_REMOTEGOTO | PDFACTION_LAUNCH => {
            PdfNativeLinkTarget::External(read_byte_string(|buf, len| {
                unsafe { bindings.FPDFAction_GetFilePath(action, buf, len) }
            }))
        }
        PDFACTION_EMBEDDEDGOTO => PdfNativeLinkTarget::External(None),
        _ => PdfNativeLinkTarget::Unsupported,
    }
}

fn link_target(
    bindings: &dyn PdfiumLibraryBindings,
    document: FPDF_DOCUMENT,
    link: FPDF_LINK,
) -> PdfNativeLinkTarget {
    match read_destination(
        bindings,
        document,
        unsafe { bindings.FPDFLink_GetDest(document, link) },
    ) {
        Some(destination) => PdfNativeLinkTarget::Destination(destination),
        None => action_target(bindings, document, unsafe { bindings.FPDFLink_GetAction(link) }),
    }
}

fn link_rect(
    bindings: &dyn PdfiumLibraryBindings,
    link: FPDF_LINK,
    geometry: &PageGeometry,
) -> PdfNativeRect {
    let mut rect = FS_RECTF {
        left: 0.,
        top: 0.,
        right: 0.,
        bottom: 0.,
    };
    unsafe { bindings.FPDFLink_GetAnnotRect(link, &mut rect) };
    geometry.rect_to_view(rect.left, rect.top, rect.right, rect.bottom)
}

#[inline]
fn is_word_char(bindings: &dyn PdfiumLibraryBindings, text: FPDF_TEXTPAGE, index: c_int) -> bool {
    let code = unsafe { bindings.FPDFText_GetUnicode(text, index) };
    char::from_u32(code).is_some_and(|c| c.is_alphanumeric() || c == '_')
}

#[inline]
fn loose_char_box(
    bindings: &dyn PdfiumLibraryBindings,
    text: FPDF_TEXTPAGE,
    index: c_int,
) -> Option<FS_RECTF> {
    let mut rect = FS_RECTF {
        left: 0.,
        top: 0.,
        right: 0.,
        bottom: 0.,
    };
    bindings
        .is_true(unsafe { bindings.FPDFText_GetLooseCharBox(text, index, &mut rect) })
        .then_some(rect)
}

fn collect_text_rects(
    bindings: &dyn PdfiumLibraryBindings,
    text: FPDF_TEXTPAGE,
    geometry: &PageGeometry,
    start: c_int,
    count: c_int,
    out: &mut Vec<PdfNativeRect>,
) -> usize {
    let rects = unsafe { bindings.FPDFText_CountRects(text, start, count) };
    let before = out.len();
    out.reserve(rects.max(0) as usize);
    for i in 0..rects {
        let (mut left, mut top, mut right, mut bottom) = (0f64, 0f64, 0f64, 0f64);
        if bindings.is_true(unsafe { bindings.FPDFText_GetRect(
            text,
            i,
            &mut left,
            &mut top,
            &mut right,
            &mut bottom,
        ) }) {
            out.push(geometry.rect_to_view(left as f32, top as f32, right as f32, bottom as f32));
        }
    }
    out.len() - before
}

impl<'a> PdfNativeDocument<'a> {
    #[inline]
    pub(crate) fn raw(&self) -> (&'a dyn PdfiumLibraryBindings, FPDF_DOCUMENT) {
        let bindings = self.document.bindings();
        (bindings, bindings.get_handle_from_document(&self.document))
    }

    fn with_page<R>(
        &self,
        index: u32,
        f: impl FnOnce(&dyn PdfiumLibraryBindings, &mut CachedPage, &mut Vec<u16>) -> R,
    ) -> Result<R, PdfiumError> {
        self.commit_edits(Some(index));
        let (bindings, document) = self.raw();
        self.pages
            .lock()
            .with_page(bindings, document, index, |page, scratch| {
                f(bindings, page, scratch)
            })
    }

    fn with_text_page<R>(
        &self,
        index: u32,
        f: impl FnOnce(&dyn PdfiumLibraryBindings, FPDF_TEXTPAGE, &PageGeometry, &mut Vec<u16>) -> R,
    ) -> Result<R, PdfiumError> {
        self.with_page(index, |bindings, page, scratch| {
            let text = page.text_page(bindings)?;
            Ok(f(bindings, text, &page.geometry, scratch))
        })?
    }

    /// Cached per page; does not add the page to the page cache.
    pub(crate) fn page_geometry(&self, index: u32) -> Result<PageGeometry, PdfiumError> {
        if let Some(geometry) = self.geometry.lock().pages.get(index as usize).copied().flatten() {
            return Ok(geometry);
        }
        let (bindings, document) = self.raw();
        let geometry = self
            .pages
            .lock()
            .with_page_uncached(bindings, document, index, |page, _| page.geometry)?;
        let mut cache = self.geometry.lock();
        let slot = index as usize;
        if cache.pages.len() <= slot {
            cache.pages.resize(slot + 1, None);
        }
        cache.pages[slot] = Some(geometry);
        Ok(geometry)
    }

    /// Fills the geometry cache from the file's page tree in one pass; pages whose computed size
    /// disagrees with PDFium's are left to be loaded.
    pub(crate) fn prefetch_geometry(&self) {
        let mut cache = self.geometry.lock();
        if cache.file_done {
            return;
        }
        cache.file_done = true;
        let Some(boxes) = self.path_.as_deref().and_then(crate::pagetree::read_page_boxes) else {
            return;
        };
        if boxes.len() != self.page_count() as usize {
            return;
        }
        let known = std::mem::take(&mut cache.pages);
        cache.pages = boxes
            .iter()
            .enumerate()
            .map(|(i, raw)| {
                if let Some(Some(geometry)) = known.get(i) {
                    return Some(*geometry);
                }
                let geometry = PageGeometry::from_box(raw);
                let size = self.page_size(i as u32)?;
                ((size.width - geometry.width).abs() < 0.01
                    && (size.height - geometry.height).abs() < 0.01)
                    .then_some(geometry)
            })
            .collect();
    }

    pub fn page_count(&self) -> u32 {
        let (bindings, document) = self.raw();
        unsafe { bindings.FPDF_GetPageCount(document) }.max(0) as u32
    }

    /// View-space size (rotation applied), read without parsing page content.
    pub fn page_size(&self, index: u32) -> Option<PdfNativeSize> {
        let (bindings, document) = self.raw();
        let mut size = FS_SIZEF {
            width: 0.,
            height: 0.,
        };
        bindings
            .is_true(unsafe { bindings.FPDF_GetPageSizeByIndexF(document, index as c_int, &mut size) })
            .then_some(PdfNativeSize {
                width: size.width,
                height: size.height,
            })
    }

    /// Appends every page size to `out` after clearing it.
    pub fn page_sizes(&self, out: &mut Vec<PdfNativeSize>) {
        out.clear();
        let count = self.page_count();
        out.reserve(count as usize);
        for index in 0..count {
            out.push(self.page_size(index).unwrap_or_default());
        }
    }

    pub fn page_rotation(&self, index: u32) -> Result<PdfNativePageRotation, PdfiumError> {
        self.page_geometry(index)
            .map(|geometry| PdfNativePageRotation::from_quarter_turns(geometry.rotation))
    }

    pub fn page_label(&self, index: u32) -> Option<String> {
        let (bindings, document) = self.raw();
        let mut scratch = Vec::new();
        read_utf16_bytes(&mut scratch, |buf, len| {
            unsafe { bindings.FPDF_GetPageLabel(document, index as c_int, buf, len) }
        })
    }

    /// PDF user space to view space.
    pub fn page_to_view(&self, index: u32, x: f32, y: f32) -> Result<(f32, f32), PdfiumError> {
        self.page_geometry(index).map(|geometry| geometry.to_view(x, y))
    }

    /// View space to PDF user space.
    pub fn view_to_page(&self, index: u32, x: f32, y: f32) -> Result<(f32, f32), PdfiumError> {
        self.page_geometry(index).map(|geometry| geometry.to_page(x, y))
    }

    /// View-space bounds of the most recently added object on the current drawing page.
    pub fn last_object_bounds(&self) -> Result<Option<PdfNativeRect>, PdfiumError> {
        let index = self.data.lock().current_page;
        let read = |page: &PdfPage| -> Result<Option<(PdfQuadPoints, PageGeometry)>, PdfiumError> {
            let objects = page.objects();
            let count = objects.len();
            if count == 0 {
                return Ok(None);
            }
            let bindings = self.document.bindings();
            let geometry = PageGeometry::load(bindings, bindings.get_handle_from_page(page));
            Ok(Some((objects.get(count - 1)?.bounds()?, geometry)))
        };
        let found = match self.edit.lock().as_ref().filter(|e| e.index == index) {
            Some(edit) => read(&edit.page)?,
            None => read(&self.document.pages().get(index)?)?,
        };
        Ok(found.map(|(quad, geometry)| {
            geometry.rect_to_view(
                quad.left().value,
                quad.top().value,
                quad.right().value,
                quad.bottom().value,
            )
        }))
    }

    /// View-space bounds of each line drawn by the last `add_text`, on the current page.
    pub fn last_text_bounds(&self, out: &mut Vec<PdfNativeRect>) -> Result<usize, PdfiumError> {
        out.clear();
        let data = self.data.lock();
        if data.last_text.is_empty() {
            return Ok(0);
        }
        let index = data.current_page;
        let edit = self.edit.lock();
        let geometry = match edit.as_ref().filter(|e| e.index == index) {
            Some(edit) => {
                let bindings = self.document.bindings();
                PageGeometry::load(bindings, bindings.get_handle_from_page(&edit.page))
            }
            None => {
                drop(edit);
                self.page_geometry(index as u32)?
            }
        };
        out.extend(
            data.last_text
                .iter()
                .map(|r| geometry.rect_to_view(r.left, r.top, r.right, r.bottom)),
        );
        Ok(out.len())
    }

    /// Number of parsed pages kept open for rendering and text queries (default 4, 0 disables).
    pub fn set_page_cache_capacity(&self, capacity: usize) {
        let bindings = self.document.bindings();
        self.pages.lock().set_capacity(bindings, capacity);
    }

    pub fn page_cache_capacity(&self) -> usize {
        self.pages.lock().capacity()
    }

    pub fn clear_page_cache(&self) {
        let bindings = self.document.bindings();
        self.pages.lock().clear(bindings);
    }

    pub fn char_count(&self, index: u32) -> Result<u32, PdfiumError> {
        self.with_text_page(index, |bindings, text, _, _| {
            unsafe { bindings.FPDFText_CountChars(text) }.max(0) as u32
        })
    }

    pub fn page_text(&self, index: u32) -> Result<String, PdfiumError> {
        self.text_range(index, 0, u32::MAX)
    }

    /// `count` is clamped to the end of the page.
    pub fn text_range(&self, index: u32, start: u32, count: u32) -> Result<String, PdfiumError> {
        self.with_text_page(index, |bindings, text, _, scratch| {
            let total = unsafe { bindings.FPDFText_CountChars(text) }.max(0) as u32;
            if start >= total {
                return String::new();
            }
            let count = count.min(total - start);
            scratch.clear();
            scratch.resize(count as usize + 1, 0);
            let written = unsafe { bindings.FPDFText_GetText(
                text,
                start as c_int,
                count as c_int,
                scratch.as_mut_ptr(),
            ) };
            utf16_to_string(&scratch[..(written.max(0) as usize).min(scratch.len())])
        })
    }

    /// Text inside a view-space rect.
    pub fn text_in_rect(&self, index: u32, rect: &PdfNativeRect) -> Result<String, PdfiumError> {
        self.with_text_page(index, |bindings, text, geometry, scratch| {
            let r = geometry.rect_to_page(rect);
            let (l, t, rr, b) = (r.left as f64, r.top as f64, r.right as f64, r.bottom as f64);
            let len = unsafe { bindings.FPDFText_GetBoundedText(text, l, t, rr, b, std::ptr::null_mut(), 0) };
            if len <= 0 {
                return String::new();
            }
            scratch.clear();
            scratch.resize(len as usize + 1, 0);
            let written =
                unsafe { bindings.FPDFText_GetBoundedText(text, l, t, rr, b, scratch.as_mut_ptr(), len + 1) };
            utf16_to_string(&scratch[..(written.max(0) as usize).min(scratch.len())])
        })
    }

    /// Character under a view-space point, within `tolerance` points.
    pub fn char_index_at_point(
        &self,
        index: u32,
        x: f32,
        y: f32,
        tolerance: f32,
    ) -> Result<Option<u32>, PdfiumError> {
        self.with_text_page(index, |bindings, text, geometry, _| {
            let (px, py) = geometry.to_page(x, y);
            let tolerance = tolerance.max(0.) as f64;
            let found = unsafe { bindings
                .FPDFText_GetCharIndexAtPos(text, px as f64, py as f64, tolerance, tolerance) };
            (found >= 0).then_some(found as u32)
        })
    }

    /// Loose (font-height) box of one character, suited to selection highlighting.
    pub fn char_box(
        &self,
        index: u32,
        char_index: u32,
    ) -> Result<Option<PdfNativeRect>, PdfiumError> {
        self.with_text_page(index, |bindings, text, geometry, _| {
            loose_char_box(bindings, text, char_index as c_int)
                .map(|r| geometry.rect_to_view(r.left, r.top, r.right, r.bottom))
        })
    }

    /// Loose boxes for every character on the page, indexed by character index.
    pub fn char_boxes(
        &self,
        index: u32,
        out: &mut Vec<PdfNativeRect>,
    ) -> Result<usize, PdfiumError> {
        out.clear();
        self.with_text_page(index, |bindings, text, geometry, _| {
            let count = unsafe { bindings.FPDFText_CountChars(text) }.max(0);
            out.reserve(count as usize);
            for i in 0..count {
                out.push(
                    loose_char_box(bindings, text, i)
                        .map(|r| geometry.rect_to_view(r.left, r.top, r.right, r.bottom))
                        .unwrap_or_default(),
                );
            }
            out.len()
        })
    }

    /// Line-merged rects covering a character range; appends to `out` after clearing it.
    pub fn text_rects(
        &self,
        index: u32,
        start: u32,
        count: u32,
        out: &mut Vec<PdfNativeRect>,
    ) -> Result<usize, PdfiumError> {
        out.clear();
        self.with_text_page(index, |bindings, text, geometry, _| {
            let total = unsafe { bindings.FPDFText_CountChars(text) }.max(0) as u32;
            if start >= total || count == 0 {
                return 0;
            }
            let count = count.min(total - start);
            collect_text_rects(
                bindings,
                text,
                geometry,
                start as c_int,
                count as c_int,
                out,
            )
        })
    }

    /// The word (alphanumeric run) containing `char_index`.
    pub fn word_at(
        &self,
        index: u32,
        char_index: u32,
    ) -> Result<Option<PdfNativeTextSpan>, PdfiumError> {
        self.with_text_page(index, |bindings, text, _, _| {
            let total = unsafe { bindings.FPDFText_CountChars(text) };
            let at = char_index as c_int;
            if at >= total || !is_word_char(bindings, text, at) {
                return None;
            }
            let mut start = at;
            while start > 0 && is_word_char(bindings, text, start - 1) {
                start -= 1;
            }
            let mut end = at + 1;
            while end < total && is_word_char(bindings, text, end) {
                end += 1;
            }
            Some(PdfNativeTextSpan {
                start: start as u32,
                count: (end - start) as u32,
            })
        })
    }

    /// Every word on the page with its bounding box; appends to `out` after clearing it.
    pub fn word_boxes(
        &self,
        index: u32,
        out: &mut Vec<PdfNativeWordBox>,
    ) -> Result<usize, PdfiumError> {
        out.clear();
        self.with_text_page(index, |bindings, text, geometry, _| {
            let total = unsafe { bindings.FPDFText_CountChars(text) }.max(0);
            let mut current: Option<(c_int, FS_RECTF)> = None;
            let flush = |out: &mut Vec<PdfNativeWordBox>, start: c_int, end: c_int, r: FS_RECTF| {
                out.push(PdfNativeWordBox {
                    start: start as u32,
                    count: (end - start) as u32,
                    rect: geometry.rect_to_view(r.left, r.top, r.right, r.bottom),
                });
            };
            for i in 0..total {
                if is_word_char(bindings, text, i) {
                    let b = loose_char_box(bindings, text, i);
                    match (&mut current, b) {
                        (Some((_, r)), Some(b)) => {
                            r.left = r.left.min(b.left);
                            r.right = r.right.max(b.right);
                            r.top = r.top.max(b.top);
                            r.bottom = r.bottom.min(b.bottom);
                        }
                        (None, b) => {
                            current = Some((
                                i,
                                b.unwrap_or(FS_RECTF {
                                    left: 0.,
                                    top: 0.,
                                    right: 0.,
                                    bottom: 0.,
                                }),
                            ))
                        }
                        _ => {}
                    }
                } else if let Some((start, r)) = current.take() {
                    flush(out, start, i, r);
                }
            }
            if let Some((start, r)) = current.take() {
                flush(out, start, total, r);
            }
            out.len()
        })
    }

    /// Searches one page into `out` (cleared first). Does not add the page to the page cache.
    pub fn search_page(
        &self,
        index: u32,
        query: &PdfNativeSearchQuery,
        out: &mut PdfNativePageMatches,
    ) -> Result<usize, PdfiumError> {
        out.clear();
        out.page_index = index;
        self.commit_edits(Some(index));
        let (bindings, document) = self.raw();
        let mut cache = self.pages.lock();
        cache.with_page_uncached(bindings, document, index, |page, _| {
            let text = page.text_page(bindings)?;
            let handle = unsafe { bindings.FPDFText_FindStart(text, query.utf16.as_ptr(), query.flags, 0) };
            if !handle.is_null() {
                while bindings.is_true(unsafe { bindings.FPDFText_FindNext(handle) }) {
                    let start = unsafe { bindings.FPDFText_GetSchResultIndex(handle) };
                    let count = unsafe { bindings.FPDFText_GetSchCount(handle) };
                    if start < 0 || count <= 0 {
                        continue;
                    }
                    let rects_start = out.rects.len() as u32;
                    let rects_len = collect_text_rects(
                        bindings,
                        text,
                        &page.geometry,
                        start,
                        count,
                        &mut out.rects,
                    ) as u32;
                    out.matches.push(PdfNativeTextMatch {
                        start: start as u32,
                        count: count as u32,
                        rects_start,
                        rects_len,
                    });
                }
                unsafe { bindings.FPDFText_FindClose(handle) };
            }
            Ok(out.matches.len())
        })?
    }

    /// Streams results page by page from `start_page`, wrapping around. `on_page` runs for every
    /// page (including pages without matches, for progress) and returns `false` to stop. The
    /// global PDFium guard is held per page only, so other threads interleave between pages.
    pub fn search(
        &self,
        query: &PdfNativeSearchQuery,
        start_page: u32,
        cancel: Option<&AtomicBool>,
        mut on_page: impl FnMut(&PdfNativePageMatches) -> bool,
    ) -> PdfNativeSearchSummary {
        let mut search = PdfNativeSearch::new(query.clone(), start_page, self.page_count());
        let mut results = PdfNativePageMatches::default();
        let mut cancelled = false;
        loop {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                cancelled = true;
                break;
            }
            let next = {
                let _guard = pdfium_guard();
                search.next_page(self, &mut results)
            };
            if next.is_none() {
                break;
            }
            if !on_page(&results) {
                cancelled = !search.is_finished();
                break;
            }
        }
        PdfNativeSearchSummary {
            pages_searched: search.pages_searched(),
            total_matches: search.total_matches(),
            cancelled,
        }
    }

    /// Link annotations on the page; appends to `out` after clearing it.
    pub fn page_links(
        &self,
        index: u32,
        out: &mut Vec<PdfNativeLink>,
    ) -> Result<usize, PdfiumError> {
        out.clear();
        let document = self.raw().1;
        self.with_page(index, |bindings, page, _| {
            let mut position: c_int = 0;
            let mut link: FPDF_LINK = std::ptr::null_mut();
            while bindings.is_true(unsafe { bindings.FPDFLink_Enumerate(page.page, &mut position, &mut link) })
            {
                if link.is_null() {
                    continue;
                }
                out.push(PdfNativeLink {
                    rect: link_rect(bindings, link, &page.geometry),
                    target: link_target(bindings, document, link),
                });
            }
            out.len()
        })
    }

    /// Topmost link annotation under a view-space point.
    pub fn link_at_point(
        &self,
        index: u32,
        x: f32,
        y: f32,
    ) -> Result<Option<PdfNativeLink>, PdfiumError> {
        let document = self.raw().1;
        self.with_page(index, |bindings, page, _| {
            let (px, py) = page.geometry.to_page(x, y);
            let link = unsafe { bindings.FPDFLink_GetLinkAtPoint(page.page, px as f64, py as f64) };
            (!link.is_null()).then(|| PdfNativeLink {
                rect: link_rect(bindings, link, &page.geometry),
                target: link_target(bindings, document, link),
            })
        })
    }

    /// Allocation-free variant of [PdfNativeDocument::link_at_point] for hover feedback.
    pub fn has_link_at_point(&self, index: u32, x: f32, y: f32) -> Result<bool, PdfiumError> {
        self.with_page(index, |bindings, page, _| {
            let (px, py) = page.geometry.to_page(x, y);
            !unsafe { bindings
                .FPDFLink_GetLinkAtPoint(page.page, px as f64, py as f64) }
                .is_null()
        })
    }

    /// URLs written in the page text; appends to `out` after clearing it.
    pub fn page_web_links(
        &self,
        index: u32,
        out: &mut Vec<PdfNativeWebLink>,
    ) -> Result<usize, PdfiumError> {
        out.clear();
        self.with_text_page(index, |bindings, text, geometry, scratch| {
            let links = unsafe { bindings.FPDFLink_LoadWebLinks(text) };
            if links.is_null() {
                return 0;
            }
            for i in 0..unsafe { bindings.FPDFLink_CountWebLinks(links) } {
                let len = unsafe { bindings.FPDFLink_GetURL(links, i, std::ptr::null_mut(), 0) };
                if len <= 0 {
                    continue;
                }
                scratch.clear();
                scratch.resize(len as usize, 0);
                let written = unsafe { bindings.FPDFLink_GetURL(links, i, scratch.as_mut_ptr(), len) };
                let url = utf16_to_string(&scratch[..(written.max(0) as usize).min(scratch.len())]);
                let (mut start, mut count) = (0, 0);
                unsafe { bindings.FPDFLink_GetTextRange(links, i, &mut start, &mut count) };
                let mut rects = Vec::new();
                for r in 0..unsafe { bindings.FPDFLink_CountRects(links, i) } {
                    let (mut left, mut top, mut right, mut bottom) = (0f64, 0f64, 0f64, 0f64);
                    if bindings.is_true(unsafe { bindings.FPDFLink_GetRect(
                        links,
                        i,
                        r,
                        &mut left,
                        &mut top,
                        &mut right,
                        &mut bottom,
                    ) }) {
                        rects.push(geometry.rect_to_view(
                            left as f32,
                            top as f32,
                            right as f32,
                            bottom as f32,
                        ));
                    }
                }
                out.push(PdfNativeWebLink {
                    url,
                    start: start.max(0) as u32,
                    count: count.max(0) as u32,
                    rects,
                });
            }
            unsafe { bindings.FPDFLink_CloseWebLinks(links) };
            out.len()
        })
    }

    /// The bookmark tree as stored in the document (pending outline edits are not reflected).
    pub fn outline(&self) -> Vec<PdfNativeOutlineItem> {
        let (bindings, document) = self.raw();
        let mut visited = HashSet::new();
        let mut scratch = Vec::new();
        let mut out = Vec::new();
        read_outline_level(
            bindings,
            document,
            std::ptr::null_mut(),
            0,
            &mut visited,
            &mut scratch,
            &mut out,
        );
        out
    }

    /// Info-dictionary values, with pending `set_metadata` edits applied.
    pub fn metadata(&self) -> PdfNativeMetadata {
        let mut metadata = PdfNativeMetadata::default();
        for key in PdfNativeMetadataKey::ALL {
            metadata.set(key, self.metadata_value(key));
        }
        metadata
    }

    pub fn metadata_value(&self, key: PdfNativeMetadataKey) -> Option<String> {
        if let Some(pending) = self.pending.metadata_value(key) {
            return pending.map(str::to_string);
        }
        let (bindings, document) = self.raw();
        let mut scratch = Vec::new();
        read_utf16_bytes(&mut scratch, |buf, len| {
            unsafe { bindings.FPDF_GetMetaText(document, key.pdf_key(), buf, len) }
        })
        .filter(|v| !v.is_empty())
    }

    /// See [permissions]; all bits are set for unencrypted documents.
    pub fn permissions(&self) -> u32 {
        let (bindings, document) = self.raw();
        unsafe { bindings.FPDF_GetDocPermissions(document) as u32 }
    }

    /// Standard security handler revision, `None` when the document is not encrypted.
    pub fn security_handler_revision(&self) -> Option<i32> {
        let (bindings, document) = self.raw();
        let revision = unsafe { bindings.FPDF_GetSecurityHandlerRevision(document) };
        (revision >= 0).then_some(revision)
    }

    pub fn is_encrypted(&self) -> bool {
        self.security_handler_revision().is_some()
    }

    /// Pixel size of the whole page at `scale`; tiles passed to [PdfNativeDocument::render_tile]
    /// are cut from this virtual bitmap.
    pub fn rendered_page_size(&self, index: u32, scale: f32) -> Option<(u32, u32)> {
        self.page_size(index).map(|size| {
            (
                ((size.width * scale).round() as u32).max(1),
                ((size.height * scale).round() as u32).max(1),
            )
        })
    }

    /// Renders a `width`×`height` pixel tile whose top-left corner sits at pixel
    /// (`origin_x`, `origin_y`) of the page rendered at `scale` (pixels per point). Only the
    /// tile is rasterized, so memory stays bounded at any zoom. `stride` is bytes per row
    /// (>= width * 4) and `buffer` must hold `stride * height` bytes.
    pub fn render_tile(
        &self,
        index: u32,
        scale: f32,
        origin_x: i32,
        origin_y: i32,
        width: u32,
        height: u32,
        stride: usize,
        options: &PdfNativeRenderOptions,
        buffer: &mut [u8],
    ) -> Result<(), PdfiumError> {
        let row = width as usize * 4;
        if width == 0
            || height == 0
            || stride < row
            || buffer.len() < stride * (height as usize - 1) + row
        {
            return Err(PdfiumError::DataBufferLengthMismatch);
        }
        if !(scale.is_finite() && scale > 0.) {
            return Err(PdfiumError::InvalidTransformationMatrix);
        }
        let flags = render_flags(options);
        let form = if options.forms {
            self.document.form().map(|form| self.document.bindings().get_handle_from_form(form))
        } else {
            None
        };
        self.with_page(index, |bindings, page, _| {
            let page_width = ((page.geometry.width * scale).round() as c_int).max(1);
            let page_height = ((page.geometry.height * scale).round() as c_int).max(1);
            let bitmap = unsafe { bindings.FPDFBitmap_CreateEx(
                width as c_int,
                height as c_int,
                FPDFBITMAP_BGRA,
                buffer.as_mut_ptr() as *mut c_void,
                stride as c_int,
            ) };
            if bitmap.is_null() {
                return Err(PdfiumError::PdfiumLibraryInternalError(
                    PdfiumInternalError::Unknown,
                ));
            }
            if let Some(color) = options.background {
                let color = match options.format {
                    PdfNativePixelFormat::Bgra => color,
                    PdfNativePixelFormat::Rgba => {
                        (color & 0xFF00_FF00) | ((color >> 16) & 0xFF) | ((color & 0xFF) << 16)
                    }
                };
                unsafe { bindings.FPDFBitmap_FillRect(
                    bitmap,
                    0,
                    0,
                    width as c_int,
                    height as c_int,
                    color as FPDF_DWORD,
                ) };
            }
            unsafe { bindings.FPDF_RenderPageBitmap(
                bitmap,
                page.page,
                -origin_x,
                -origin_y,
                page_width,
                page_height,
                0,
                flags,
            ) };
            if let Some(form) = form {
                unsafe { bindings.FPDF_FFLDraw(
                    form,
                    bitmap,
                    page.page,
                    -origin_x,
                    -origin_y,
                    page_width,
                    page_height,
                    0,
                    flags,
                ) };
            }
            unsafe { bindings.FPDFBitmap_Destroy(bitmap) };
            Ok(())
        })?
    }

    /// Size that fits the page into `max_width`×`max_height` preserving aspect ratio.
    pub fn thumbnail_size(
        &self,
        index: u32,
        max_width: u32,
        max_height: u32,
    ) -> Option<(u32, u32)> {
        let size = self.page_size(index)?;
        let scale = thumbnail_scale(size, max_width, max_height)?;
        Some((
            ((size.width * scale).round() as u32).clamp(1, max_width),
            ((size.height * scale).round() as u32).clamp(1, max_height),
        ))
    }

    /// Renders the whole page scaled to fit `max_width`×`max_height` into a tightly packed
    /// buffer (stride = width * 4) and returns the size used. Size the buffer with
    /// [PdfNativeDocument::thumbnail_size], or pass `max_width * max_height * 4` bytes.
    pub fn render_thumbnail(
        &self,
        index: u32,
        max_width: u32,
        max_height: u32,
        options: &PdfNativeRenderOptions,
        buffer: &mut [u8],
    ) -> Result<(u32, u32), PdfiumError> {
        let size = self
            .page_size(index)
            .ok_or(PdfiumError::PageIndexOutOfBounds)?;
        let scale = thumbnail_scale(size, max_width, max_height)
            .ok_or(PdfiumError::DataBufferLengthMismatch)?;
        let (width, height) = self
            .thumbnail_size(index, max_width, max_height)
            .ok_or(PdfiumError::PageIndexOutOfBounds)?;
        self.render_tile(
            index,
            scale,
            0,
            0,
            width,
            height,
            width as usize * 4,
            options,
            buffer,
        )?;
        Ok((width, height))
    }
}

fn thumbnail_scale(size: PdfNativeSize, max_width: u32, max_height: u32) -> Option<f32> {
    if max_width == 0 || max_height == 0 || size.width <= 0. || size.height <= 0. {
        return None;
    }
    Some((max_width as f32 / size.width).min(max_height as f32 / size.height))
}

fn render_flags(options: &PdfNativeRenderOptions) -> c_int {
    let mut flags = 0;
    if options.annotations {
        flags |= FPDF_ANNOT;
    }
    if options.lcd_text {
        flags |= FPDF_LCD_TEXT;
    }
    if options.grayscale {
        flags |= FPDF_GRAYSCALE;
    }
    if options.format == PdfNativePixelFormat::Rgba {
        flags |= FPDF_REVERSE_BYTE_ORDER;
    }
    if options.limited_image_cache {
        flags |= FPDF_RENDER_LIMITEDIMAGECACHE;
    }
    if options.printing {
        flags |= FPDF_PRINTING;
    }
    if options.no_smooth_text {
        flags |= FPDF_RENDER_NO_SMOOTHTEXT;
    }
    if options.no_smooth_image {
        flags |= FPDF_RENDER_NO_SMOOTHIMAGE;
    }
    if options.no_smooth_path {
        flags |= FPDF_RENDER_NO_SMOOTHPATH;
    }
    flags
}

fn read_outline_level(
    bindings: &dyn PdfiumLibraryBindings,
    document: FPDF_DOCUMENT,
    parent: FPDF_BOOKMARK,
    depth: usize,
    visited: &mut HashSet<usize>,
    scratch: &mut Vec<u16>,
    out: &mut Vec<PdfNativeOutlineItem>,
) {
    let mut item = unsafe { bindings.FPDFBookmark_GetFirstChild(document, parent) };
    while !item.is_null() {
        if !visited.insert(item as usize) {
            break;
        }
        let title = read_utf16_bytes(scratch, |buf, len| {
            unsafe { bindings.FPDFBookmark_GetTitle(item, buf, len) }
        })
        .unwrap_or_default();
        let target = match read_destination(
            bindings,
            document,
            unsafe { bindings.FPDFBookmark_GetDest(document, item) },
        ) {
            Some(destination) => PdfNativeLinkTarget::Destination(destination),
            None => action_target(bindings, document, unsafe { bindings.FPDFBookmark_GetAction(item) }),
        };
        let mut children = Vec::new();
        if depth < MAX_OUTLINE_DEPTH {
            read_outline_level(
                bindings,
                document,
                item,
                depth + 1,
                visited,
                scratch,
                &mut children,
            );
        }
        out.push(PdfNativeOutlineItem {
            title,
            target,
            children,
            open: unsafe { bindings.FPDFBookmark_GetCount(item) } > 0,
        });
        item = unsafe { bindings.FPDFBookmark_GetNextSibling(document, item) };
    }
}

