use crate::PdfNative;
use crate::document::PdfNativeDocument;
use crate::pages::PageGeometry;
use crate::types::*;
use pdfium_render::prelude::*;
use std::ffi::{c_int, c_ulong, c_void};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const FPDF_ANNOT_LINK: FPDF_ANNOTATION_SUBTYPE = 2;
const FPDF_ANNOT_FLAG_PRINT: c_int = 1 << 2;
const FPDF_INCREMENTAL: FPDF_DWORD = 1;
const FPDF_REMOVE_SECURITY: FPDF_DWORD = 3;

pub(crate) const GOTO_MARKER_PREFIX: &str = "nsc-goto-";

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone)]
pub(crate) struct PendingGoTo {
    pub marker: String,
    pub destination: PdfNativeDestination,
}

/// Edits PDFium cannot express, applied to its output at save time.
#[derive(Debug, Default)]
pub(crate) struct PendingEdits {
    /// Outer `None`: untouched; `Some(None)`: remove the key.
    pub metadata: [Option<Option<String>>; 8],
    pub outline: Option<Vec<PdfNativeOutlineItem>>,
    pub goto_links: Vec<PendingGoTo>,
    next_link_id: u32,
}

impl PendingEdits {
    pub fn metadata_value(&self, key: PdfNativeMetadataKey) -> Option<Option<&str>> {
        self.metadata[key as usize].as_ref().map(|v| v.as_deref())
    }

    pub fn is_empty(&self) -> bool {
        self.outline.is_none()
            && self.goto_links.is_empty()
            && self.metadata.iter().all(Option::is_none)
    }
}

fn unsupported(what: &str) -> PdfiumError {
    PdfiumError::IoError(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("{what} requires the pdf-core `postprocess` feature"),
    ))
}

fn pdfium_failure() -> PdfiumError {
    PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::Unknown)
}

#[repr(C)]
struct FileWrite<'w> {
    base: FPDF_FILEWRITE,
    writer: &'w mut dyn Write,
    error: Option<io::Error>,
}

unsafe extern "C" fn write_block(
    this: *mut FPDF_FILEWRITE,
    data: *const c_void,
    size: c_ulong,
) -> c_int {
    let ext = unsafe { &mut *(this as *mut FileWrite) };
    if size == 0 {
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, size as usize) };
    match ext.writer.write_all(bytes) {
        Ok(()) => 1,
        Err(e) => {
            ext.error = Some(e);
            0
        }
    }
}

impl PdfNative {
    pub fn create_empty_document(&self) -> Result<PdfNativeDocument<'static>, PdfiumError> {
        let document = self.pdf.create_new_pdf()?;
        Ok(PdfNativeDocument::from_document(
            self, document, None, None, false,
        ))
    }
}

impl<'a> PdfNativeDocument<'a> {
    fn page_index_checked(&self, index: u32) -> Result<c_int, PdfiumError> {
        if index < self.page_count() {
            Ok(index as c_int)
        } else {
            Err(PdfiumError::PageIndexOutOfBounds)
        }
    }

    fn after_structure_change(&mut self) {
        self.invalidate_pages();
        let count = self.page_count();
        let data = self.data.get_mut();
        if count == 0 {
            data.current_page = 0;
        } else if data.current_page as u32 >= count {
            data.current_page = (count - 1) as PdfPageIndex;
        }
    }

    fn with_raw_page_mut<R>(
        &mut self,
        index: u32,
        f: impl FnOnce(&dyn PdfiumLibraryBindings, FPDF_PAGE, &PageGeometry) -> Result<R, PdfiumError>,
    ) -> Result<R, PdfiumError> {
        let index = self.page_index_checked(index)?;
        self.invalidate_page(index as PdfPageIndex);
        let (bindings, document) = self.raw();
        let page = unsafe { bindings.FPDF_LoadPage(document, index) };
        if page.is_null() {
            return Err(PdfiumError::PdfiumLibraryInternalError(
                PdfiumInternalError::PageError,
            ));
        }
        let geometry = PageGeometry::load(bindings, page);
        let result = f(bindings, page, &geometry);
        unsafe { bindings.FPDF_ClosePage(page) };
        result
    }

    /// Inserts a blank page of `width`×`height` points at `index` (clamped to the page count)
    /// and makes it the current drawing page.
    pub fn insert_blank_page(
        &mut self,
        index: u32,
        width: f32,
        height: f32,
    ) -> Result<(), PdfiumError> {
        let index = index.min(self.page_count());
        self.close_edit_page();
        let (bindings, document) = self.raw();
        let page = unsafe { bindings.FPDFPage_New(document, index as c_int, width as f64, height as f64) };
        if page.is_null() {
            return Err(pdfium_failure());
        }
        unsafe { bindings.FPDF_ClosePage(page) };
        self.after_structure_change();
        self.data.get_mut().current_page = index as PdfPageIndex;
        Ok(())
    }

    pub fn remove_page(&mut self, index: u32) -> Result<(), PdfiumError> {
        let index = self.page_index_checked(index)?;
        self.close_edit_page();
        let (bindings, document) = self.raw();
        unsafe { bindings.FPDFPage_Delete(document, index) };
        self.after_structure_change();
        Ok(())
    }

    /// Removes `count` pages starting at `start` (clamped to the page count).
    pub fn remove_pages(&mut self, start: u32, count: u32) -> Result<(), PdfiumError> {
        self.page_index_checked(start)?;
        let end = start.saturating_add(count).min(self.page_count());
        self.close_edit_page();
        let (bindings, document) = self.raw();
        for index in (start..end).rev() {
            unsafe { bindings.FPDFPage_Delete(document, index as c_int) };
        }
        self.after_structure_change();
        Ok(())
    }

    pub fn set_page_rotation(
        &mut self,
        index: u32,
        rotation: PdfNativePageRotation,
    ) -> Result<(), PdfiumError> {
        self.invalidate_geometry();
        self.with_raw_page_mut(index, |bindings, page, _| {
            unsafe { bindings.FPDFPage_SetRotation(page, rotation as c_int) };
            Ok(())
        })
    }

    /// Moves the pages at `indices` (in that order) so they start at `destination` in the
    /// resulting document. Indices must be unique and in range.
    pub fn move_pages(&mut self, indices: &[u32], destination: u32) -> Result<(), PdfiumError> {
        let count = self.page_count();
        if indices.is_empty() {
            return Ok(());
        }
        if indices.iter().any(|&i| i >= count)
            || destination as usize + indices.len() > count as usize
        {
            return Err(PdfiumError::PageIndexOutOfBounds);
        }
        let raw: Vec<c_int> = indices.iter().map(|&i| i as c_int).collect();
        self.close_edit_page();
        let (bindings, document) = self.raw();
        let ok = bindings.is_true(unsafe { bindings.FPDF_MovePages(
            document,
            raw.as_ptr(),
            raw.len() as c_ulong,
            destination as c_int,
        ) });
        self.after_structure_change();
        if ok { Ok(()) } else { Err(pdfium_failure()) }
    }

    /// `order[i]` is the current index of the page that should end up at position `i`;
    /// it must be a permutation of all page indices.
    pub fn reorder_pages(&mut self, order: &[u32]) -> Result<(), PdfiumError> {
        let count = self.page_count() as usize;
        if order.len() != count {
            return Err(PdfiumError::PageIndexOutOfBounds);
        }
        let mut seen = vec![false; count];
        for &i in order {
            match seen.get_mut(i as usize) {
                Some(s) if !*s => *s = true,
                _ => return Err(PdfiumError::PageIndexOutOfBounds),
            }
        }
        self.move_pages(order, 0)
    }

    /// Copies pages from `source` (all pages when `pages` is `None`) to `insert_at`
    /// (clamped to the page count).
    pub fn import_pages(
        &mut self,
        source: &PdfNativeDocument,
        pages: Option<&[u32]>,
        insert_at: u32,
    ) -> Result<(), PdfiumError> {
        let source_count = source.page_count();
        let raw: Option<Vec<c_int>> = match pages {
            Some(pages) => {
                if pages.iter().any(|&p| p >= source_count) {
                    return Err(PdfiumError::PageIndexOutOfBounds);
                }
                Some(pages.iter().map(|&p| p as c_int).collect())
            }
            None => None,
        };
        let insert_at = insert_at.min(self.page_count());
        self.close_edit_page();
        source.commit_edits(None);
        let (bindings, document) = self.raw();
        let (_, source_document) = source.raw();
        let (ptr, len) = match raw.as_ref() {
            Some(raw) => (raw.as_ptr(), raw.len() as c_ulong),
            None => (std::ptr::null(), 0),
        };
        let ok = bindings.is_true(unsafe { bindings.FPDF_ImportPagesByIndex(
            document,
            source_document,
            ptr,
            len,
            insert_at as c_int,
        ) });
        self.after_structure_change();
        if ok { Ok(()) } else { Err(pdfium_failure()) }
    }

    pub fn import_page_range(
        &mut self,
        source: &PdfNativeDocument,
        start: u32,
        count: u32,
        insert_at: u32,
    ) -> Result<(), PdfiumError> {
        let end = start.saturating_add(count).min(source.page_count());
        if start >= end {
            return Err(PdfiumError::PageIndexOutOfBounds);
        }
        let pages: Vec<u32> = (start..end).collect();
        self.import_pages(source, Some(&pages), insert_at)
    }

    pub fn append_document(&mut self, source: &PdfNativeDocument) -> Result<(), PdfiumError> {
        let end = self.page_count();
        self.import_pages(source, None, end)
    }

    /// A new document holding copies of `pages`, in that order.
    pub fn extract_pages(&self, pages: &[u32]) -> Result<PdfNativeDocument<'static>, PdfiumError> {
        let mut target = self.pdf_.create_empty_document()?;
        self.commit_edits(None);
        target.import_pages(self, Some(pages), 0)?;
        let (bindings, document) = self.raw();
        let (_, target_document) = target.raw();
        unsafe { bindings.FPDF_CopyViewerPreferences(target_document, document) };
        Ok(target)
    }

    pub fn extract_page_range(
        &self,
        start: u32,
        count: u32,
    ) -> Result<PdfNativeDocument<'static>, PdfiumError> {
        let end = start.saturating_add(count).min(self.page_count());
        if start >= end {
            return Err(PdfiumError::PageIndexOutOfBounds);
        }
        let pages: Vec<u32> = (start..end).collect();
        self.extract_pages(&pages)
    }

    fn create_link_annotation(
        &mut self,
        index: u32,
        rect: &PdfNativeRect,
        configure: impl FnOnce(&dyn PdfiumLibraryBindings, FPDF_ANNOTATION) -> bool,
    ) -> Result<(), PdfiumError> {
        self.with_raw_page_mut(index, |bindings, page, geometry| {
            let annotation = unsafe { bindings.FPDFPage_CreateAnnot(page, FPDF_ANNOT_LINK) };
            if annotation.is_null() {
                return Err(pdfium_failure());
            }
            let page_rect = geometry.rect_to_page(rect);
            let ok = bindings.is_true(unsafe { bindings.FPDFAnnot_SetRect(annotation, &page_rect) })
                && bindings.is_true(unsafe { bindings.FPDFAnnot_SetBorder(annotation, 0., 0., 0.) })
                && bindings.is_true(unsafe { bindings.FPDFAnnot_SetFlags(annotation, FPDF_ANNOT_FLAG_PRINT) })
                && configure(bindings, annotation);
            unsafe { bindings.FPDFPage_CloseAnnot(annotation) };
            if ok { Ok(()) } else { Err(pdfium_failure()) }
        })
    }

    /// Adds a link annotation over a view-space rect that opens `uri`.
    pub fn add_uri_link(
        &mut self,
        index: u32,
        rect: &PdfNativeRect,
        uri: &str,
    ) -> Result<(), PdfiumError> {
        self.create_link_annotation(index, rect, |bindings, annotation| {
            bindings.is_true(unsafe { bindings.FPDFAnnot_SetURI(annotation, uri) })
        })
    }

    /// Adds a link annotation over a view-space rect that jumps to `destination`. The
    /// destination page index refers to the page order at save time.
    pub fn add_page_link(
        &mut self,
        index: u32,
        rect: &PdfNativeRect,
        destination: PdfNativeDestination,
    ) -> Result<(), PdfiumError> {
        if !cfg!(feature = "postprocess") {
            return Err(unsupported("internal links"));
        }
        let marker = format!("{GOTO_MARKER_PREFIX}{}", self.pending.next_link_id);
        self.create_link_annotation(index, rect, |bindings, annotation| {
            bindings.is_true(unsafe { bindings.FPDFAnnot_SetStringValue_str(annotation, "NM", &marker) })
        })?;
        self.pending.next_link_id += 1;
        self.pending.goto_links.push(PendingGoTo {
            marker,
            destination,
        });
        Ok(())
    }

    /// Replaces the document outline at save time; an empty list removes it. Destination page
    /// indices refer to the page order at save time.
    pub fn set_outline(&mut self, items: Vec<PdfNativeOutlineItem>) -> Result<(), PdfiumError> {
        if !cfg!(feature = "postprocess") {
            return Err(unsupported("outline writing"));
        }
        self.pending.outline = Some(items);
        Ok(())
    }

    /// Sets every `Some` field; `None` fields are left unchanged.
    pub fn set_metadata(&mut self, metadata: &PdfNativeMetadata) -> Result<(), PdfiumError> {
        for key in PdfNativeMetadataKey::ALL {
            if let Some(value) = metadata.get(key) {
                self.set_metadata_value(key, Some(value))?;
            }
        }
        Ok(())
    }

    /// `None` removes the key.
    pub fn set_metadata_value(
        &mut self,
        key: PdfNativeMetadataKey,
        value: Option<&str>,
    ) -> Result<(), PdfiumError> {
        if !cfg!(feature = "postprocess") {
            return Err(unsupported("metadata writing"));
        }
        self.pending.metadata[key as usize] = Some(value.map(str::to_string));
        Ok(())
    }

    fn needs_postprocess(&self, options: &PdfNativeSaveOptions) -> bool {
        options.encryption.is_some() || !self.pending.is_empty()
    }

    /// Writes PDFium's serialization of the document to `writer` without buffering it whole.
    pub(crate) fn write_pdfium(
        &self,
        writer: &mut dyn Write,
        options: &PdfNativeSaveOptions,
    ) -> Result<(), PdfiumError> {
        self.commit_edits(None);
        let flags = if options.encryption.is_some() || options.remove_security {
            FPDF_REMOVE_SECURITY
        } else if options.incremental && self.loaded {
            FPDF_INCREMENTAL
        } else {
            0
        };
        let mut file_write = FileWrite {
            base: FPDF_FILEWRITE {
                version: 1,
                WriteBlock: Some(write_block),
            },
            writer,
            error: None,
        };
        let (bindings, document) = self.raw();
        let target = &mut file_write as *mut FileWrite as *mut FPDF_FILEWRITE;
        let ok = match options.version {
            Some(version) => unsafe { bindings.FPDF_SaveWithVersion(document, target, flags, version) },
            None => unsafe { bindings.FPDF_SaveAsCopy(document, target, flags) },
        };
        if let Some(error) = file_write.error.take() {
            return Err(PdfiumError::IoError(error));
        }
        if bindings.is_true(ok) {
            Ok(())
        } else {
            Err(pdfium_failure())
        }
    }

    fn save_into(
        &self,
        writer: &mut dyn Write,
        options: &PdfNativeSaveOptions,
    ) -> Result<(), PdfiumError> {
        if !self.needs_postprocess(options) {
            return self.write_pdfium(writer, options);
        }
        #[cfg(feature = "postprocess")]
        {
            let mut bytes = Vec::new();
            self.write_pdfium(&mut bytes, options)?;
            let source_encrypted =
                self.is_encrypted() && options.encryption.is_none() && !options.remove_security;
            let password = if source_encrypted {
                self.password_.as_deref()
            } else {
                None
            };
            crate::postprocess::apply(bytes, password, &self.pending, options, writer)
        }
        #[cfg(not(feature = "postprocess"))]
        {
            Err(unsupported("encryption"))
        }
    }

    pub fn save(&self, options: &PdfNativeSaveOptions) -> Result<Vec<u8>, PdfiumError> {
        let mut bytes = Vec::new();
        self.save_into(&mut bytes, options)?;
        Ok(bytes)
    }

    /// Writes to a temporary file next to `path` and renames it into place, so saving over the
    /// file the document streams from is safe.
    pub fn save_to_path(
        &self,
        path: impl AsRef<Path>,
        options: &PdfNativeSaveOptions,
    ) -> Result<(), PdfiumError> {
        let path = path.as_ref();
        let name = path
            .file_name()
            .ok_or(PdfiumError::UnrecognizedPath)?
            .to_string_lossy();
        let temp: PathBuf = path.with_file_name(format!(
            ".{name}.{}.{}.tmp",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| {
            let file = File::create(&temp).map_err(PdfiumError::IoError)?;
            let mut writer = BufWriter::with_capacity(256 * 1024, file);
            self.save_into(&mut writer, options)?;
            let file = writer
                .into_inner()
                .map_err(|e| PdfiumError::IoError(e.into_error()))?;
            file.sync_data().map_err(PdfiumError::IoError)?;
            drop(file);
            std::fs::rename(&temp, path).map_err(PdfiumError::IoError)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }
}
