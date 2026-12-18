use crate::types::PdfNativeRect;
use pdfium_render::prelude::*;
use std::ffi::c_int;
use std::ptr::null_mut;

pub(crate) const DEFAULT_PAGE_CACHE_CAPACITY: usize = 4;

/// Maps between PDF user space and view space, mirroring PDFium's display matrix.
#[derive(Debug, Copy, Clone, PartialEq)]
pub(crate) struct PageGeometry {
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
    pub rotation: i32,
    pub width: f32,
    pub height: f32,
}

impl PageGeometry {
    pub fn load(bindings: &dyn PdfiumLibraryBindings, page: FPDF_PAGE) -> Self {
        let mut bbox = FS_RECTF {
            left: 0.,
            top: 0.,
            right: 0.,
            bottom: 0.,
        };
        if !bindings.is_true(unsafe { bindings.FPDF_GetPageBoundingBox(page, &mut bbox) }) {
            bbox.right = unsafe { bindings.FPDF_GetPageWidthF(page) };
            bbox.top = unsafe { bindings.FPDF_GetPageHeightF(page) };
        }
        let (left, right) = (bbox.left.min(bbox.right), bbox.left.max(bbox.right));
        let (bottom, top) = (bbox.bottom.min(bbox.top), bbox.bottom.max(bbox.top));
        let rotation = unsafe { bindings.FPDFPage_GetRotation(page) }.rem_euclid(4);
        let (w, h) = (right - left, top - bottom);
        let (width, height) = if rotation % 2 == 1 { (h, w) } else { (w, h) };
        Self {
            left,
            bottom,
            right,
            top,
            rotation,
            width,
            height,
        }
    }

    pub fn from_box(b: &crate::pagetree::RawPageBox) -> Self {
        let (w, h) = (b.right - b.left, b.top - b.bottom);
        let (width, height) = if b.rotation % 2 == 1 { (h, w) } else { (w, h) };
        Self {
            left: b.left,
            bottom: b.bottom,
            right: b.right,
            top: b.top,
            rotation: b.rotation,
            width,
            height,
        }
    }

    #[inline]
    pub fn to_view(&self, x: f32, y: f32) -> (f32, f32) {
        match self.rotation {
            1 => (y - self.bottom, x - self.left),
            2 => (self.right - x, y - self.bottom),
            3 => (self.top - y, self.right - x),
            _ => (x - self.left, self.top - y),
        }
    }

    #[inline]
    pub fn to_page(&self, vx: f32, vy: f32) -> (f32, f32) {
        match self.rotation {
            1 => (vy + self.left, vx + self.bottom),
            2 => (self.right - vx, vy + self.bottom),
            3 => (self.right - vy, self.top - vx),
            _ => (vx + self.left, self.top - vy),
        }
    }

    #[inline]
    pub fn rect_to_view(&self, left: f32, top: f32, right: f32, bottom: f32) -> PdfNativeRect {
        let (x0, y0) = self.to_view(left, top);
        let (x1, y1) = self.to_view(right, bottom);
        PdfNativeRect {
            left: x0.min(x1),
            top: y0.min(y1),
            right: x0.max(x1),
            bottom: y0.max(y1),
        }
    }

    #[inline]
    pub fn rect_to_page(&self, rect: &PdfNativeRect) -> FS_RECTF {
        let (x0, y0) = self.to_page(rect.left, rect.top);
        let (x1, y1) = self.to_page(rect.right, rect.bottom);
        FS_RECTF {
            left: x0.min(x1),
            top: y0.max(y1),
            right: x0.max(x1),
            bottom: y0.min(y1),
        }
    }
}

#[derive(Debug)]
pub(crate) struct CachedPage {
    pub index: u32,
    pub page: FPDF_PAGE,
    pub text: FPDF_TEXTPAGE,
    pub geometry: PageGeometry,
}

impl CachedPage {
    fn load(
        bindings: &dyn PdfiumLibraryBindings,
        document: FPDF_DOCUMENT,
        index: u32,
    ) -> Result<Self, PdfiumError> {
        if index >= unsafe { bindings.FPDF_GetPageCount(document) }.max(0) as u32 {
            return Err(PdfiumError::PageIndexOutOfBounds);
        }
        let page = unsafe { bindings.FPDF_LoadPage(document, index as c_int) };
        if page.is_null() {
            return Err(PdfiumError::PdfiumLibraryInternalError(
                PdfiumInternalError::PageError,
            ));
        }
        Ok(Self {
            index,
            page,
            text: null_mut(),
            geometry: PageGeometry::load(bindings, page),
        })
    }

    pub fn text_page(
        &mut self,
        bindings: &dyn PdfiumLibraryBindings,
    ) -> Result<FPDF_TEXTPAGE, PdfiumError> {
        if self.text.is_null() {
            self.text = unsafe { bindings.FPDFText_LoadPage(self.page) };
            if self.text.is_null() {
                return Err(PdfiumError::PdfiumLibraryInternalError(
                    PdfiumInternalError::Unknown,
                ));
            }
        }
        Ok(self.text)
    }

    fn close(&mut self, bindings: &dyn PdfiumLibraryBindings) {
        if !self.text.is_null() {
            unsafe { bindings.FPDFText_ClosePage(self.text) };
            self.text = null_mut();
        }
        if !self.page.is_null() {
            unsafe { bindings.FPDF_ClosePage(self.page) };
            self.page = null_mut();
        }
    }
}

/// Geometry per page index, filled from the file's page tree while the document is unedited and
/// otherwise from loaded pages.
#[derive(Debug, Default)]
pub(crate) struct GeometryCache {
    pub pages: Vec<Option<PageGeometry>>,
    /// The page tree was read, or edits mean it no longer describes the document.
    pub file_done: bool,
}

/// Bounded LRU of open pages (and their text pages); the most recently used entry is last.
#[derive(Debug)]
pub(crate) struct PageCache {
    entries: Vec<CachedPage>,
    capacity: usize,
    pub utf16: Vec<u16>,
}

unsafe impl Send for PageCache {}

impl PageCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            capacity,
            utf16: Vec::new(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn set_capacity(&mut self, bindings: &dyn PdfiumLibraryBindings, capacity: usize) {
        self.capacity = capacity;
        while self.entries.len() > capacity {
            let mut entry = self.entries.remove(0);
            entry.close(bindings);
        }
    }

    /// Runs `f` on page `index`, keeping it open afterwards when the cache has room.
    pub fn with_page<R>(
        &mut self,
        bindings: &dyn PdfiumLibraryBindings,
        document: FPDF_DOCUMENT,
        index: u32,
        f: impl FnOnce(&mut CachedPage, &mut Vec<u16>) -> R,
    ) -> Result<R, PdfiumError> {
        if let Some(pos) = self.entries.iter().position(|e| e.index == index) {
            let last = self.entries.len() - 1;
            if pos != last {
                self.entries[pos..].rotate_left(1);
            }
            let entry = &mut self.entries[last];
            return Ok(f(entry, &mut self.utf16));
        }

        let mut entry = CachedPage::load(bindings, document, index)?;
        if self.capacity == 0 {
            let result = f(&mut entry, &mut self.utf16);
            entry.close(bindings);
            return Ok(result);
        }
        if self.entries.len() >= self.capacity {
            let mut evicted = self.entries.remove(0);
            evicted.close(bindings);
        }
        self.entries.push(entry);
        let entry = self.entries.last_mut().unwrap();
        Ok(f(entry, &mut self.utf16))
    }

    /// Like [PageCache::with_page] but never inserts or reorders, so bulk scans don't evict
    /// the viewer's working set.
    pub fn with_page_uncached<R>(
        &mut self,
        bindings: &dyn PdfiumLibraryBindings,
        document: FPDF_DOCUMENT,
        index: u32,
        f: impl FnOnce(&mut CachedPage, &mut Vec<u16>) -> R,
    ) -> Result<R, PdfiumError> {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.index == index) {
            return Ok(f(entry, &mut self.utf16));
        }
        let mut entry = CachedPage::load(bindings, document, index)?;
        let result = f(&mut entry, &mut self.utf16);
        entry.close(bindings);
        Ok(result)
    }

    pub fn invalidate(&mut self, bindings: &dyn PdfiumLibraryBindings, index: u32) {
        if let Some(pos) = self.entries.iter().position(|e| e.index == index) {
            let mut entry = self.entries.remove(pos);
            entry.close(bindings);
        }
    }

    pub fn clear(&mut self, bindings: &dyn PdfiumLibraryBindings) {
        for entry in self.entries.iter_mut() {
            entry.close(bindings);
        }
        self.entries.clear();
    }
}
