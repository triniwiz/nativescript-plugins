use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use napi::bindgen_prelude::*;
use parking_lot::Mutex;
use pdf_core::document::PdfNativeDocument;
use pdf_core::{pdfium_guard, try_pdfium_guard};

use crate::util::closed;

/// A document shared by JS, the render worker and background tasks. Every access holds the
/// global PDFium guard first, then the document lock, so the two never invert.
pub struct DocCell {
    doc: Mutex<Option<PdfNativeDocument<'static>>>,
    revision: AtomicU64,
    source: Mutex<Source>,
}

/// Where a document came from, so a second instance can be opened for background work.
#[derive(Clone, Default)]
struct Source {
    path: Option<String>,
    password: Option<String>,
}

// Access is serialized by the PDFium guard and the document lock.
unsafe impl Send for DocCell {}
unsafe impl Sync for DocCell {}

pub type SharedDoc = Arc<DocCell>;

impl DocCell {
    pub fn new(doc: PdfNativeDocument<'static>) -> SharedDoc {
        Arc::new(Self { doc: Mutex::new(Some(doc)), revision: AtomicU64::new(0), source: Mutex::new(Source::default()) })
    }

    pub fn opened(doc: PdfNativeDocument<'static>, path: Option<String>, password: Option<String>) -> SharedDoc {
        Arc::new(Self { doc: Mutex::new(Some(doc)), revision: AtomicU64::new(0), source: Mutex::new(Source { path, password }) })
    }

    /// A separate instance of this document for background work such as search, so the objects
    /// PDFium parses along the way are freed with it rather than held by this one. Reopens the
    /// source file when the document is unchanged, otherwise a serialized copy.
    pub fn isolated(&self) -> Result<SharedDoc> {
        let pdf = crate::pdf()?;
        let source = self.source.lock().clone();
        if let Some(path) = source.path.as_deref().filter(|_| self.revision() == 0) {
            let _guard = pdfium_guard();
            if let Ok(doc) = pdf.load_from_path(path, source.password.as_deref()) {
                return Ok(DocCell::new(doc));
            }
        }
        let _guard = pdfium_guard();
        let bytes = {
            let doc = self.doc.lock();
            doc.as_ref().ok_or_else(closed)?.save(&Default::default()).map_err(crate::util::pdf_error)?
        };
        let doc = pdf.load_from_vec(bytes, source.password.as_deref()).map_err(crate::util::pdf_error)?;
        Ok(DocCell::new(doc))
    }

    pub fn read<R>(&self, f: impl FnOnce(&PdfNativeDocument<'static>) -> R) -> Result<R> {
        let _guard = pdfium_guard();
        let doc = self.doc.lock();
        doc.as_ref().map(f).ok_or_else(closed)
    }

    /// `None` when another thread holds PDFium or the document is closed.
    pub fn try_read<R>(&self, f: impl FnOnce(&PdfNativeDocument<'static>) -> R) -> Option<R> {
        let _guard = try_pdfium_guard()?;
        let doc = self.doc.try_lock()?;
        doc.as_ref().map(f)
    }

    /// Mutable access that isn't a content edit (e.g. drawing units).
    pub fn configure<R>(&self, f: impl FnOnce(&mut PdfNativeDocument<'static>) -> R) -> Result<R> {
        let _guard = pdfium_guard();
        let mut doc = self.doc.lock();
        Ok(f(doc.as_mut().ok_or_else(closed)?))
    }

    pub fn write<R>(&self, f: impl FnOnce(&mut PdfNativeDocument<'static>) -> R) -> Result<R> {
        let _guard = pdfium_guard();
        let mut doc = self.doc.lock();
        let doc = doc.as_mut().ok_or_else(closed)?;
        let result = f(doc);
        self.revision.fetch_add(1, Ordering::Release);
        Ok(result)
    }

    /// Runs `f` with this document and `other` (which may be the same cell) borrowed together.
    pub fn with_source<R>(
        &self,
        other: &DocCell,
        f: impl FnOnce(&mut PdfNativeDocument<'static>, Option<&PdfNativeDocument<'static>>) -> R,
    ) -> Result<R> {
        let _guard = pdfium_guard();
        let same = std::ptr::eq(self, other);
        let mut doc = self.doc.lock();
        let source = if same { None } else { Some(other.doc.lock()) };
        let target = doc.as_mut().ok_or_else(closed)?;
        let result = match &source {
            Some(source) => f(target, Some(source.as_ref().ok_or_else(closed)?)),
            None => f(target, None),
        };
        self.revision.fetch_add(1, Ordering::Release);
        Ok(result)
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn is_closed(&self) -> bool {
        let _guard = pdfium_guard();
        self.doc.lock().is_none()
    }

    pub fn close(&self) {
        let _guard = pdfium_guard();
        let doc = self.doc.lock().take();
        drop(doc);
        self.revision.fetch_add(1, Ordering::Release);
    }
}

impl Drop for DocCell {
    fn drop(&mut self) {
        let _guard = pdfium_guard();
        drop(self.doc.get_mut().take());
    }
}
