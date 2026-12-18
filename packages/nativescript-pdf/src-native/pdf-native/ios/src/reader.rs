use crate::document::CPdfNativeDocument;
use crate::CPdfNative;
use objc2::rc::Retained;
use objc2_foundation::NSData;
use pdf_core::document::{PdfNativeDocument, PdfNativeOrientation, PdfNativePaperSize, PdfNativeUnit};
use pdf_core::interop::{error_code, error_message, outline_from_depths, pack_page_matches, PdfNativeViewDestination};
use pdf_core::pdfium_guard;
use pdf_core::types::*;
use pdf_core::viewer::PdfNativeSearchQuery;
use std::borrow::Cow;
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};

const WHITE: u32 = 0xFFFF_FFFF;

/// Options for [pdf_native_document_save_with_options] and [pdf_native_document_output].
#[repr(C)]
pub struct PdfNativeCSaveOptions {
    pub incremental: bool,
    pub remove_security: bool,
    pub encrypt: bool,
    pub user_password: *const c_char,
    pub owner_password: *const c_char,
    /// `/P` bits; see `pdf_core::types::permissions`.
    pub permissions: u32,
    /// 0 AES-256, 1 AES-128, 2 RC4.
    pub algorithm: u32,
}

/// One outline item in pre-order. `page` is -1 without a destination; NaN marks absent
/// coordinates and zoom. Coordinates are view space of the target page.
#[repr(C)]
pub struct PdfNativeCOutlineEntry {
    pub title: *const c_char,
    pub url: *const c_char,
    pub depth: u32,
    pub page: i32,
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    pub open: bool,
}

pub struct CPdfNativeSearch {
    query: PdfNativeSearchQuery,
    cancel: AtomicBool,
}

/// Receives one searched page; `packed` holds `[start, count, rect_count, (x, y, width,
/// height)...]` per match and is only valid during the call. Return false to stop.
pub type PdfNativeSearchCallback = extern "C" fn(
    context: *mut c_void,
    page_index: u32,
    packed: *const f32,
    packed_len: usize,
    match_count: u32,
    pages_searched: u32,
    page_count: u32,
) -> bool;

thread_local! {
    static RECTS: RefCell<Vec<PdfNativeRect>> = const { RefCell::new(Vec::new()) };
}

unsafe fn text<'a>(value: *const c_char) -> Option<Cow<'a, str>> {
    if value.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(value) }.to_string_lossy())
    }
}

fn into_c_string(value: String) -> *mut c_char {
    match CString::new(value) {
        Ok(value) => value.into_raw(),
        Err(e) => {
            let mut bytes = e.into_vec();
            bytes.retain(|&b| b != 0);
            CString::new(bytes).map_or(std::ptr::null_mut(), CString::into_raw)
        }
    }
}

unsafe fn document<'a>(instance: *mut CPdfNativeDocument) -> Option<&'a PdfNativeDocument<'static>> {
    if instance.is_null() {
        None
    } else {
        Some(unsafe { &(*instance).0 })
    }
}

unsafe fn document_mut<'a>(instance: *mut CPdfNativeDocument) -> Option<&'a mut PdfNativeDocument<'static>> {
    if instance.is_null() {
        None
    } else {
        Some(unsafe { &mut (*instance).0 })
    }
}

fn optional(value: f32) -> Option<f32> {
    (!value.is_nan()).then_some(value)
}

fn wrap(document: PdfNativeDocument<'_>) -> *mut CPdfNativeDocument {
    let document: PdfNativeDocument<'static> = unsafe { std::mem::transmute(document) };
    Box::into_raw(Box::new(CPdfNativeDocument(document)))
}

fn finish_open<E>(
    result: Result<PdfNativeDocument<'_>, E>,
    code: impl FnOnce(&E) -> i32,
    error: *mut i32,
) -> *mut CPdfNativeDocument {
    match result {
        Ok(document) => {
            if !error.is_null() {
                unsafe { *error = 0 };
            }
            wrap(document)
        }
        Err(e) => {
            if !error.is_null() {
                unsafe { *error = code(&e) };
            }
            std::ptr::null_mut()
        }
    }
}

/// Streams the file from disk. `error` (optional) receives 0 on success, otherwise 1 file,
/// 2 format, 3 password, 4 security or 5 other.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_open_path(
    instance: *mut CPdfNative,
    path: *const c_char,
    password: *const c_char,
    error: *mut i32,
) -> *mut CPdfNativeDocument {
    let _guard = pdfium_guard();
    unsafe {
        let Some(path) = text(path) else {
            return finish_open::<()>(Err(()), |_| 1, error);
        };
        if instance.is_null() {
            return finish_open::<()>(Err(()), |_| 5, error);
        }
        let password = text(password);
        finish_open((*instance).0.load_from_path(&path, password.as_deref()), error_code, error)
    }
}

/// Zero-copy load: `buffer` must stay valid and unchanged until the document is released.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_open_slice(
    instance: *mut CPdfNative,
    buffer: *const u8,
    length: usize,
    password: *const c_char,
    error: *mut i32,
) -> *mut CPdfNativeDocument {
    let _guard = pdfium_guard();
    unsafe {
        if instance.is_null() || buffer.is_null() || length == 0 {
            return finish_open::<()>(Err(()), |_| 2, error);
        }
        let password = text(password);
        let slice: &'static [u8] = std::slice::from_raw_parts(buffer, length);
        let pdf: &'static pdf_core::PdfNative = &(*instance).0;
        finish_open(pdf.load_from_slice(slice, password.as_deref()), error_code, error)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_set_units(instance: *mut CPdfNativeDocument, units: PdfNativeUnit) {
    let _guard = pdfium_guard();
    if let Some(document) = unsafe { document(instance) } {
        document.set_units(units);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_is_encrypted(instance: *mut CPdfNativeDocument) -> bool {
    let _guard = pdfium_guard();
    unsafe { document(instance) }.is_some_and(|d| d.is_encrypted())
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_permissions(instance: *mut CPdfNativeDocument) -> u32 {
    let _guard = pdfium_guard();
    unsafe { document(instance) }.map_or(0, |d| d.permissions())
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_page_size(
    instance: *mut CPdfNativeDocument,
    index: u32,
    width: *mut f32,
    height: *mut f32,
) -> bool {
    let _guard = pdfium_guard();
    match unsafe { document(instance) }.and_then(|d| d.page_size(index)) {
        Some(size) if !width.is_null() && !height.is_null() => {
            unsafe {
                *width = size.width;
                *height = size.height;
            }
            true
        }
        _ => false,
    }
}

/// Degrees clockwise, or -1.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_page_rotation(instance: *mut CPdfNativeDocument, index: u32) -> i32 {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.page_rotation(index).ok())
        .map_or(-1, PdfNativePageRotation::degrees)
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_set_page_rotation(
    instance: *mut CPdfNativeDocument,
    index: u32,
    degrees: i32,
) -> bool {
    let _guard = pdfium_guard();
    unsafe { document_mut(instance) }
        .is_some_and(|d| d.set_page_rotation(index, PdfNativePageRotation::from_degrees(degrees)).is_ok())
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_page_label(instance: *mut CPdfNativeDocument, index: u32) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.page_label(index))
        .map_or(std::ptr::null_mut(), into_c_string)
}

/// `size` null inserts a page of the document's default size.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_insert_page(
    instance: *mut CPdfNativeDocument,
    index: u32,
    size: *const PdfNativePaperSize,
    orientation: PdfNativeOrientation,
) -> bool {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document_mut(instance) }) else {
        return false;
    };
    if size.is_null() {
        return document.insert_page(index.min(document.page_count())).is_ok();
    }
    let paper = unsafe { *size }.to_pdfium(orientation, document.unit(), document.device_scale());
    document
        .insert_blank_page(index, paper.width().value, paper.height().value)
        .is_ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_remove_pages(instance: *mut CPdfNativeDocument, start: u32, count: u32) -> bool {
    let _guard = pdfium_guard();
    unsafe { document_mut(instance) }.is_some_and(|d| d.remove_pages(start, count).is_ok())
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_move_pages(
    instance: *mut CPdfNativeDocument,
    indices: *const u32,
    length: usize,
    destination: u32,
) -> bool {
    let _guard = pdfium_guard();
    if indices.is_null() {
        return false;
    }
    let indices = unsafe { std::slice::from_raw_parts(indices, length) };
    unsafe { document_mut(instance) }.is_some_and(|d| d.move_pages(indices, destination).is_ok())
}

/// `indices` null imports every page.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_import_pages(
    instance: *mut CPdfNativeDocument,
    source: *mut CPdfNativeDocument,
    indices: *const u32,
    length: usize,
    insert_at: u32,
) -> bool {
    let _guard = pdfium_guard();
    if instance == source {
        return false;
    }
    let (Some(target), Some(source)) = (unsafe { document_mut(instance) }, unsafe { document(source) }) else {
        return false;
    };
    let pages = (!indices.is_null()).then(|| unsafe { std::slice::from_raw_parts(indices, length) });
    target.import_pages(source, pages, insert_at).is_ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_extract_pages(
    instance: *mut CPdfNativeDocument,
    indices: *const u32,
    length: usize,
) -> *mut CPdfNativeDocument {
    let _guard = pdfium_guard();
    if indices.is_null() {
        return std::ptr::null_mut();
    }
    let indices = unsafe { std::slice::from_raw_parts(indices, length) };
    unsafe { document(instance) }
        .and_then(|d| d.extract_pages(indices).ok())
        .map_or(std::ptr::null_mut(), wrap)
}

/// Writes `x, y, width, height` (view-space points) of the last object drawn on the current page.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_last_object_bounds(instance: *mut CPdfNativeDocument, out: *mut f32) -> bool {
    let _guard = pdfium_guard();
    match unsafe { document(instance) }.and_then(|d| d.last_object_bounds().ok().flatten()) {
        Some(r) if !out.is_null() => {
            unsafe { std::slice::from_raw_parts_mut(out, 4) }.copy_from_slice(&[r.left, r.top, r.width(), r.height()]);
            true
        }
        _ => false,
    }
}

/// Writes `x, y, width, height` (view-space points) for up to `capacity` lines drawn by the last
/// text call and returns the number of lines.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_last_text_bounds(
    instance: *mut CPdfNativeDocument,
    out: *mut f32,
    capacity: usize,
) -> usize {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return 0;
    };
    let mut rects = Vec::new();
    let count = document.last_text_bounds(&mut rects).unwrap_or(0);
    if !out.is_null() && capacity > 0 {
        let out = unsafe { std::slice::from_raw_parts_mut(out, capacity.min(count) * 4) };
        for (chunk, r) in out.chunks_exact_mut(4).zip(&rects) {
            chunk.copy_from_slice(&[r.left, r.top, r.width(), r.height()]);
        }
    }
    count
}

/// The rect is view space of page `index`, in points.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_add_uri_link(
    instance: *mut CPdfNativeDocument,
    index: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    uri: *const c_char,
) -> bool {
    let _guard = pdfium_guard();
    let Some(uri) = (unsafe { text(uri) }) else {
        return false;
    };
    let rect = PdfNativeRect::new(x, y, x + width, y + height);
    unsafe { document_mut(instance) }.is_some_and(|d| d.add_uri_link(index, &rect, &uri).is_ok())
}

/// The rect and target coordinates are view space; NaN marks absent coordinates and zoom.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_add_page_link(
    instance: *mut CPdfNativeDocument,
    index: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    target_page: u32,
    target_x: f32,
    target_y: f32,
    zoom: f32,
) -> bool {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document_mut(instance) }) else {
        return false;
    };
    let destination = document.destination_from_view(&PdfNativeViewDestination {
        page_index: target_page,
        x: optional(target_x),
        y: optional(target_y),
        zoom: optional(zoom).filter(|z| *z > 0.),
    });
    let rect = PdfNativeRect::new(x, y, x + width, y + height);
    document.add_page_link(index, &rect, destination).is_ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_links_json(instance: *mut CPdfNativeDocument, index: u32) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.links_json(index).ok())
        .map_or(std::ptr::null_mut(), into_c_string)
}

/// JSON for the link under a view-space point, or null.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_link_at(
    instance: *mut CPdfNativeDocument,
    index: u32,
    x: f32,
    y: f32,
) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.link_at_point_json(index, x, y).ok().flatten())
        .map_or(std::ptr::null_mut(), into_c_string)
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_outline_json(instance: *mut CPdfNativeDocument) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }.map_or(std::ptr::null_mut(), |d| into_c_string(d.outline_json()))
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_set_outline(
    instance: *mut CPdfNativeDocument,
    entries: *const PdfNativeCOutlineEntry,
    count: usize,
) -> bool {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document_mut(instance) }) else {
        return false;
    };
    let entries = if entries.is_null() || count == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(entries, count) }
    };
    let items: Vec<(u32, PdfNativeOutlineItem)> = entries
        .iter()
        .map(|entry| {
            let title = unsafe { text(entry.title) }.unwrap_or_default().into_owned();
            let target = if entry.page >= 0 {
                PdfNativeLinkTarget::Destination(document.destination_from_view(&PdfNativeViewDestination {
                    page_index: entry.page as u32,
                    x: optional(entry.x),
                    y: optional(entry.y),
                    zoom: optional(entry.zoom).filter(|z| *z > 0.),
                }))
            } else if let Some(url) = unsafe { text(entry.url) } {
                PdfNativeLinkTarget::Uri(url.into_owned())
            } else {
                PdfNativeLinkTarget::Unsupported
            };
            let item = PdfNativeOutlineItem {
                title,
                target,
                children: Vec::new(),
                open: entry.open,
            };
            (entry.depth, item)
        })
        .collect();
    document.set_outline(outline_from_depths(items)).is_ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_metadata_json(instance: *mut CPdfNativeDocument) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }.map_or(std::ptr::null_mut(), |d| into_c_string(d.metadata_json()))
}

/// `key` indexes `PdfNativeMetadataKey` (title, author, subject, keywords, creator, producer,
/// creation date, modification date). Null `value` removes the key; dates take PDF date strings
/// (`D:YYYYMMDDHHmmSSZ`).
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_set_metadata(
    instance: *mut CPdfNativeDocument,
    key: u32,
    value: *const c_char,
) -> bool {
    let _guard = pdfium_guard();
    let Some(key) = PdfNativeMetadataKey::ALL.get(key as usize).copied() else {
        return false;
    };
    let value = unsafe { text(value) };
    unsafe { document_mut(instance) }.is_some_and(|d| d.set_metadata_value(key, value.as_deref()).is_ok())
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_page_text(instance: *mut CPdfNativeDocument, index: u32) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.page_text(index).ok())
        .map_or(std::ptr::null_mut(), into_c_string)
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_text_range(
    instance: *mut CPdfNativeDocument,
    index: u32,
    start: u32,
    count: u32,
) -> *mut c_char {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.text_range(index, start, count).ok())
        .map_or(std::ptr::null_mut(), into_c_string)
}

/// Character under a view-space point within `tolerance` points, or -1.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_char_index_at(
    instance: *mut CPdfNativeDocument,
    index: u32,
    x: f32,
    y: f32,
    tolerance: f32,
) -> i32 {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.char_index_at_point(index, x, y, tolerance).ok().flatten())
        .map_or(-1, |i| i as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_word_at(
    instance: *mut CPdfNativeDocument,
    index: u32,
    char_index: u32,
    start: *mut u32,
    count: *mut u32,
) -> bool {
    let _guard = pdfium_guard();
    match unsafe { document(instance) }.and_then(|d| d.word_at(index, char_index).ok().flatten()) {
        Some(span) if !start.is_null() && !count.is_null() => {
            unsafe {
                *start = span.start;
                *count = span.count;
            }
            true
        }
        _ => false,
    }
}

/// Writes up to `capacity` line rects as `x, y, width, height` floats and returns the total
/// number of rects, which may exceed `capacity`.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_text_rects(
    instance: *mut CPdfNativeDocument,
    index: u32,
    start: u32,
    count: u32,
    out: *mut f32,
    capacity: usize,
) -> usize {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return 0;
    };
    RECTS.with_borrow_mut(|rects| {
        let total = document.text_rects(index, start, count, rects).unwrap_or(0);
        if !out.is_null() {
            let out = unsafe { std::slice::from_raw_parts_mut(out, capacity * 4) };
            for (slot, rect) in out.chunks_exact_mut(4).zip(rects.iter()) {
                slot.copy_from_slice(&[rect.left, rect.top, rect.width(), rect.height()]);
            }
        }
        total
    })
}

/// Null for an empty query.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_search_new(query: *const c_char, match_case: bool, whole_word: bool) -> *mut CPdfNativeSearch {
    let Some(query) = (unsafe { text(query) }) else {
        return std::ptr::null_mut();
    };
    let options = PdfNativeSearchOptions {
        match_case,
        whole_word,
        consecutive: false,
    };
    PdfNativeSearchQuery::new(&query, options).map_or(std::ptr::null_mut(), |query| {
        Box::into_raw(Box::new(CPdfNativeSearch {
            query,
            cancel: AtomicBool::new(false),
        }))
    })
}

/// Thread-safe; a running [pdf_native_document_search] stops before its next page.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_search_cancel(search: *mut CPdfNativeSearch) {
    if let Some(search) = unsafe { search.as_ref() } {
        search.cancel.store(true, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_search_release(search: *mut CPdfNativeSearch) {
    if !search.is_null() {
        let _ = unsafe { Box::from_raw(search) };
    }
}

/// Searches every page from `start_page`, wrapping around, holding the PDFium guard per page
/// only; run it off the main thread. The document must outlive the call. Returns false when
/// cancelled.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_search(
    instance: *mut CPdfNativeDocument,
    search: *mut CPdfNativeSearch,
    start_page: u32,
    callback: PdfNativeSearchCallback,
    context: *mut c_void,
) -> bool {
    let (Some(document), Some(search)) = (unsafe { document(instance) }, unsafe { search.as_ref() }) else {
        return false;
    };
    let page_count = {
        let _guard = pdfium_guard();
        document.page_count()
    };
    let mut packed: Vec<f32> = Vec::new();
    let mut searched = 0;
    let summary = document.search(&search.query, start_page, Some(&search.cancel), |page| {
        searched += 1;
        packed.clear();
        pack_page_matches(page, &mut packed);
        callback(
            context,
            page.page_index,
            packed.as_ptr(),
            packed.len(),
            page.len() as u32,
            searched,
            page_count,
        )
    });
    !summary.cancelled
}

/// Renders BGRA (CoreGraphics little-endian, alpha first) with a white background into a
/// caller-owned buffer: a `width`x`height` tile whose top-left corner is pixel
/// (`origin_x`, `origin_y`) of the page rendered at `scale` pixels per point.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_render_tile(
    instance: *mut CPdfNativeDocument,
    index: u32,
    scale: f32,
    origin_x: i32,
    origin_y: i32,
    width: u32,
    height: u32,
    stride: usize,
    buffer: *mut u8,
    buffer_length: usize,
    annotations: bool,
    forms: bool,
) -> bool {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return false;
    };
    if buffer.is_null() {
        return false;
    }
    let buffer = unsafe { std::slice::from_raw_parts_mut(buffer, buffer_length) };
    let options = PdfNativeRenderOptions {
        format: PdfNativePixelFormat::Bgra,
        background: Some(WHITE),
        annotations,
        forms,
        ..Default::default()
    };
    document
        .render_tile(index, scale, origin_x, origin_y, width, height, stride, &options, buffer)
        .is_ok()
}

/// Renders the whole page scaled to `width`x`height` pixels as BGRA. Without `opaque` the
/// buffer is cleared to transparent and the output is not premultiplied.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_render_page(
    instance: *mut CPdfNativeDocument,
    index: u32,
    width: u32,
    height: u32,
    stride: usize,
    buffer: *mut u8,
    buffer_length: usize,
    annotations: bool,
    forms: bool,
    opaque: bool,
    background: u32,
) -> bool {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return false;
    };
    let Some(size) = document.page_size(index) else {
        return false;
    };
    if buffer.is_null() || size.width <= 0. {
        return false;
    }
    let buffer = unsafe { std::slice::from_raw_parts_mut(buffer, buffer_length) };
    if !opaque {
        buffer.fill(0);
    }
    let options = PdfNativeRenderOptions {
        format: PdfNativePixelFormat::Bgra,
        annotations,
        forms,
        background: opaque.then_some(background),
        ..Default::default()
    };
    document
        .render_tile(index, width as f32 / size.width, 0, 0, width, height, stride, &options, buffer)
        .is_ok()
}

unsafe fn save_options(options: *const PdfNativeCSaveOptions) -> PdfNativeSaveOptions {
    let Some(options) = (unsafe { options.as_ref() }) else {
        return PdfNativeSaveOptions::default();
    };
    let encryption = options.encrypt.then(|| PdfNativeEncryption {
        user_password: unsafe { text(options.user_password) }.unwrap_or_default().into_owned(),
        owner_password: unsafe { text(options.owner_password) }.unwrap_or_default().into_owned(),
        permissions: options.permissions,
        algorithm: match options.algorithm {
            1 => PdfNativeEncryptionAlgorithm::Aes128,
            2 => PdfNativeEncryptionAlgorithm::Rc4_128,
            _ => PdfNativeEncryptionAlgorithm::Aes256,
        },
        encrypt_metadata: true,
    });
    PdfNativeSaveOptions {
        incremental: options.incremental,
        version: None,
        remove_security: options.remove_security,
        encryption,
    }
}

/// Returns null on success, otherwise an error message to free with `pdf_native_string_release`.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_save_with_options(
    instance: *mut CPdfNativeDocument,
    path: *const c_char,
    options: *const PdfNativeCSaveOptions,
) -> *mut c_char {
    let _guard = pdfium_guard();
    let (Some(document), Some(path)) = (unsafe { document(instance) }, unsafe { text(path) }) else {
        return into_c_string("Invalid document or path".into());
    };
    match document.save_to_path(path.as_ref(), &unsafe { save_options(options) }) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => into_c_string(error_message(&e)),
    }
}

/// A retained `NSData` with the saved file, or null with `error` (optional) set to a message to
/// free with `pdf_native_string_release`.
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_document_output(
    instance: *mut CPdfNativeDocument,
    options: *const PdfNativeCSaveOptions,
    error: *mut *mut c_char,
) -> *mut c_void {
    let _guard = pdfium_guard();
    let result = match unsafe { document(instance) } {
        Some(document) => document.save(&unsafe { save_options(options) }).map_err(|e| error_message(&e)),
        None => Err("Invalid document".to_string()),
    };
    match result {
        Ok(bytes) => Retained::into_raw(NSData::from_vec(bytes)) as *mut c_void,
        Err(message) => {
            if !error.is_null() {
                unsafe { *error = into_c_string(message) };
            }
            std::ptr::null_mut()
        }
    }
}
