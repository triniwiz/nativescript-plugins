use jni::objects::{JByteArray, JByteBuffer, JClass, JFloatArray, JIntArray, JObject, JObjectArray, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jlong, jobject, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;
use ndk::bitmap::{AndroidBitmap, BitmapFormat};
use pdf_core::document::{
    PdfNativeDocument, PdfNativeOrientation, PdfNativePaperSize, PdfNativeStandardPaperSize, PdfNativeUnit,
};
use pdf_core::interop::{error_code, error_message, outline_from_depths, pack_page_matches, PdfNativeViewDestination};
use pdf_core::types::*;
use pdf_core::viewer::PdfNativeSearchQuery;
use pdf_core::{pdfium_guard, PdfNative};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

const WHITE: u32 = 0xFFFF_FFFF;
/// `nativeRenderTile` flags, matching `PdfDocument.RENDER_*`.
const RENDER_ANNOTATIONS: jint = 1;
const RENDER_FORMS: jint = 2;
const METADATA_KEYS: [PdfNativeMetadataKey; 8] = PdfNativeMetadataKey::ALL;

pub struct SearchHandle {
    query: PdfNativeSearchQuery,
    cancel: AtomicBool,
}

thread_local! {
    static RECTS: RefCell<(Vec<PdfNativeRect>, Vec<f32>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

unsafe fn document<'a>(instance: jlong) -> Option<&'a PdfNativeDocument<'static>> {
    (instance != 0).then(|| unsafe { &*(instance as *const PdfNativeDocument<'static>) })
}

unsafe fn document_mut<'a>(instance: jlong) -> Option<&'a mut PdfNativeDocument<'static>> {
    (instance != 0).then(|| unsafe { &mut *(instance as *mut PdfNativeDocument<'static>) })
}

fn string(env: &mut JNIEnv, value: &JString) -> Option<String> {
    if value.is_null() {
        return None;
    }
    env.get_string(value).ok().map(|s| s.to_string_lossy().into_owned())
}

fn java_string(env: &mut JNIEnv, value: Option<String>) -> jstring {
    value
        .and_then(|value| env.new_string(value).ok())
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

fn optional(value: f32) -> Option<f32> {
    (!value.is_nan()).then_some(value)
}

fn boolean(value: bool) -> jboolean {
    if value { JNI_TRUE } else { JNI_FALSE }
}

fn indices(env: &mut JNIEnv, array: &JIntArray) -> Option<Vec<u32>> {
    if array.is_null() {
        return None;
    }
    let length = env.get_array_length(array).ok()? as usize;
    let mut raw = vec![0; length];
    env.get_int_array_region(array, 0, &mut raw).ok()?;
    Some(raw.into_iter().map(|i| i.max(0) as u32).collect())
}

fn into_handle(document: PdfNativeDocument<'_>) -> jlong {
    Box::into_raw(Box::new(document)) as jlong
}

/// Document pointer (may be negative with tagged pointers), or -1..-5 for an error: 1 file, 2 format,
/// 3 password, 4 security, 5 other.
fn opened<E>(result: Result<PdfNativeDocument<'_>, E>, code: impl FnOnce(&E) -> i32) -> jlong {
    match result {
        Ok(document) => into_handle(document),
        Err(e) => -(code(&e) as jlong),
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_Pdf_nativeOpenPath(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    path: JString,
    password: JString,
) -> jlong {
    let _guard = pdfium_guard();
    if instance == 0 {
        return -5;
    }
    let instance = unsafe { &*(instance as *const PdfNative) };
    let password = string(&mut env, &password);
    match string(&mut env, &path) {
        Some(path) => opened(instance.load_from_path(&path, password.as_deref()), error_code),
        None => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_Pdf_nativeOpenBuffer(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    buffer: JByteBuffer,
    password: JString,
) -> jlong {
    let _guard = pdfium_guard();
    if instance == 0 {
        return -5;
    }
    let instance = unsafe { &*(instance as *const PdfNative) };
    let password = string(&mut env, &password);
    match (env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) {
        (Ok(address), Ok(capacity)) if !address.is_null() && capacity > 0 => {
            let bytes = unsafe { std::slice::from_raw_parts(address as *const u8, capacity) };
            opened(instance.load_from_bytes(bytes, password.as_deref()), error_code)
        }
        _ => -2,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_Pdf_nativeOpenBytes(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    bytes: JByteArray,
    password: JString,
) -> jlong {
    let _guard = pdfium_guard();
    if instance == 0 {
        return -5;
    }
    let instance = unsafe { &*(instance as *const PdfNative) };
    let password = string(&mut env, &password);
    match env.convert_byte_array(&bytes) {
        Ok(data) if !data.is_empty() => opened(instance.load_from_vec(data, password.as_deref()), error_code),
        _ => -2,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSetUnits(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    units: jint,
) {
    let _guard = pdfium_guard();
    if let Some(document) = unsafe { document(instance) } {
        document.set_units(match units {
            1 => PdfNativeUnit::Points,
            2 => PdfNativeUnit::Cm,
            3 => PdfNativeUnit::Inches,
            _ => PdfNativeUnit::Mm,
        });
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeIsEncrypted(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jboolean {
    let _guard = pdfium_guard();
    boolean(unsafe { document(instance) }.is_some_and(|d| d.is_encrypted()))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativePermissions(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jint {
    let _guard = pdfium_guard();
    unsafe { document(instance) }.map_or(0, |d| d.permissions() as jint)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativePageSize(
    env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    out: JFloatArray,
) -> jboolean {
    let _guard = pdfium_guard();
    match unsafe { document(instance) }.and_then(|d| d.page_size(index.max(0) as u32)) {
        Some(size) => boolean(env.set_float_array_region(&out, 0, &[size.width, size.height]).is_ok()),
        None => JNI_FALSE,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativePageRotation(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
) -> jint {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.page_rotation(index.max(0) as u32).ok())
        .map_or(-1, PdfNativePageRotation::degrees)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSetPageRotation(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    degrees: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    boolean(unsafe { document_mut(instance) }.is_some_and(|d| {
        d.set_page_rotation(index.max(0) as u32, PdfNativePageRotation::from_degrees(degrees))
            .is_ok()
    }))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativePageLabel(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
) -> jstring {
    let _guard = pdfium_guard();
    let label = unsafe { document(instance) }.and_then(|d| d.page_label(index.max(0) as u32));
    java_string(&mut env, label)
}

/// `size_type` 0 is a standard size given in millimetres, 1 a custom size in document units.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeInsertPage(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    has_size: jboolean,
    size_type: jint,
    width: jfloat,
    height: jfloat,
    orientation: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document_mut(instance) }) else {
        return JNI_FALSE;
    };
    let index = (index.max(0) as u32).min(document.page_count());
    if has_size == JNI_FALSE {
        return boolean(document.insert_page(index).is_ok());
    }
    let size = match size_type {
        0 => PdfNativePaperSize::StandardPaper(
            PdfNativeStandardPaperSize::from_mm_dimensions(width.floor() as u32, height.floor() as u32)
                .unwrap_or(PdfNativeStandardPaperSize::A4),
        ),
        _ => PdfNativePaperSize::Custom(width, height),
    };
    let orientation = if orientation == 0 {
        PdfNativeOrientation::Landscape
    } else {
        PdfNativeOrientation::Portrait
    };
    let paper = size.to_pdfium(orientation, document.unit(), document.device_scale());
    boolean(
        document
            .insert_blank_page(index, paper.width().value, paper.height().value)
            .is_ok(),
    )
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeRemovePages(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    start: jint,
    count: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    boolean(unsafe { document_mut(instance) }.is_some_and(|d| {
        d.remove_pages(start.max(0) as u32, count.max(0) as u32).is_ok()
    }))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeMovePages(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    pages: JIntArray,
    destination: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(pages) = indices(&mut env, &pages) else {
        return JNI_FALSE;
    };
    boolean(unsafe { document_mut(instance) }.is_some_and(|d| d.move_pages(&pages, destination.max(0) as u32).is_ok()))
}

/// Null `pages` imports every page.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeImportPages(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    source: jlong,
    pages: JIntArray,
    insert_at: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    if instance == source {
        return JNI_FALSE;
    }
    let pages = indices(&mut env, &pages);
    let (Some(target), Some(source)) = (unsafe { document_mut(instance) }, unsafe { document(source) }) else {
        return JNI_FALSE;
    };
    boolean(target.import_pages(source, pages.as_deref(), insert_at.max(0) as u32).is_ok())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeExtractPages(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    pages: JIntArray,
) -> jlong {
    let _guard = pdfium_guard();
    let Some(pages) = indices(&mut env, &pages) else {
        return 0;
    };
    unsafe { document(instance) }
        .and_then(|d| d.extract_pages(&pages).ok())
        .map_or(0, into_handle)
}

/// Writes `x, y, width, height` (view-space points) of the last object on the current page.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeLastObjectBounds(
    env: JNIEnv,
    _class: JClass,
    instance: jlong,
    out: JFloatArray,
) -> jboolean {
    let _guard = pdfium_guard();
    match unsafe { document(instance) }.and_then(|d| d.last_object_bounds().ok().flatten()) {
        Some(r) => boolean(
            env.set_float_array_region(&out, 0, &[r.left, r.top, r.width(), r.height()])
                .is_ok(),
        ),
        None => JNI_FALSE,
    }
}

/// `x, y, width, height` (view-space points) per line drawn by the last text call.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeLastTextBounds(
    env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jobject {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return std::ptr::null_mut();
    };
    RECTS.with_borrow_mut(|(rects, packed)| {
        rects.clear();
        packed.clear();
        if document.last_text_bounds(rects).is_err() {
            return std::ptr::null_mut();
        }
        for r in rects.iter() {
            packed.extend_from_slice(&[r.left, r.top, r.width(), r.height()]);
        }
        match env.new_float_array(packed.len() as i32) {
            Ok(array) => {
                let _ = env.set_float_array_region(&array, 0, packed);
                array.into_raw()
            }
            Err(_) => std::ptr::null_mut(),
        }
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeIsModified(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jboolean {
    boolean(unsafe { document(instance) }.is_some_and(|d| d.is_modified()))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeAddUriLink(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    x: jfloat,
    y: jfloat,
    width: jfloat,
    height: jfloat,
    uri: JString,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(uri) = string(&mut env, &uri) else {
        return JNI_FALSE;
    };
    let rect = PdfNativeRect::new(x, y, x + width, y + height);
    boolean(unsafe { document_mut(instance) }.is_some_and(|d| d.add_uri_link(index.max(0) as u32, &rect, &uri).is_ok()))
}

/// Target coordinates are view space; NaN marks absent coordinates and zoom.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeAddPageLink(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    x: jfloat,
    y: jfloat,
    width: jfloat,
    height: jfloat,
    target_page: jint,
    target_x: jfloat,
    target_y: jfloat,
    zoom: jfloat,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document_mut(instance) }) else {
        return JNI_FALSE;
    };
    let destination = document.destination_from_view(&PdfNativeViewDestination {
        page_index: target_page.max(0) as u32,
        x: optional(target_x),
        y: optional(target_y),
        zoom: optional(zoom).filter(|z| *z > 0.),
    });
    let rect = PdfNativeRect::new(x, y, x + width, y + height);
    boolean(document.add_page_link(index.max(0) as u32, &rect, destination).is_ok())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeLinksJson(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
) -> jstring {
    let _guard = pdfium_guard();
    let json = unsafe { document(instance) }.and_then(|d| d.links_json(index.max(0) as u32).ok());
    java_string(&mut env, json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeLinkAt(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    x: jfloat,
    y: jfloat,
) -> jstring {
    let _guard = pdfium_guard();
    let json = unsafe { document(instance) }.and_then(|d| d.link_at_point_json(index.max(0) as u32, x, y).ok().flatten());
    java_string(&mut env, json)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeOutlineJson(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jstring {
    let _guard = pdfium_guard();
    let json = unsafe { document(instance) }.map(|d| d.outline_json());
    java_string(&mut env, json)
}

/// Pre-order items; `pages[i]` is -1 without a destination and `coordinates` holds x, y and
/// zoom per item (view space, NaN when absent).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSetOutline(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    titles: JObjectArray,
    urls: JObjectArray,
    depths: JIntArray,
    pages: JIntArray,
    coordinates: JFloatArray,
    open: jni::objects::JBooleanArray,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document_mut(instance) }) else {
        return JNI_FALSE;
    };
    let count = env.get_array_length(&titles).unwrap_or(0) as usize;
    let mut depth_values = vec![0; count];
    let mut page_values = vec![-1; count];
    let mut coordinate_values = vec![f32::NAN; count * 3];
    let mut open_values = vec![JNI_FALSE; count];
    if count > 0
        && (env.get_int_array_region(&depths, 0, &mut depth_values).is_err()
            || env.get_int_array_region(&pages, 0, &mut page_values).is_err()
            || env.get_float_array_region(&coordinates, 0, &mut coordinate_values).is_err()
            || env.get_boolean_array_region(&open, 0, &mut open_values).is_err())
    {
        return JNI_FALSE;
    }
    let mut items = Vec::with_capacity(count);
    for i in 0..count {
        let title = env
            .get_object_array_element(&titles, i as i32)
            .ok()
            .and_then(|o| string(&mut env, &JString::from(o)))
            .unwrap_or_default();
        let url = env
            .get_object_array_element(&urls, i as i32)
            .ok()
            .and_then(|o| string(&mut env, &JString::from(o)));
        let target = if page_values[i] >= 0 {
            PdfNativeLinkTarget::Destination(document.destination_from_view(&PdfNativeViewDestination {
                page_index: page_values[i] as u32,
                x: optional(coordinate_values[i * 3]),
                y: optional(coordinate_values[i * 3 + 1]),
                zoom: optional(coordinate_values[i * 3 + 2]).filter(|z| *z > 0.),
            }))
        } else if let Some(url) = url {
            PdfNativeLinkTarget::Uri(url)
        } else {
            PdfNativeLinkTarget::Unsupported
        };
        items.push((
            depth_values[i].max(0) as u32,
            PdfNativeOutlineItem {
                title,
                target,
                children: Vec::new(),
                open: open_values[i] != JNI_FALSE,
            },
        ));
    }
    boolean(document.set_outline(outline_from_depths(items)).is_ok())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeMetadataJson(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jstring {
    let _guard = pdfium_guard();
    let json = unsafe { document(instance) }.map(|d| d.metadata_json());
    java_string(&mut env, json)
}

/// `key` follows `PdfNativeMetadataKey`; null `value` removes it. Dates take PDF date strings.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSetMetadata(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    key: jint,
    value: JString,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(key) = METADATA_KEYS.get(key.max(0) as usize).copied() else {
        return JNI_FALSE;
    };
    let value = string(&mut env, &value);
    boolean(unsafe { document_mut(instance) }.is_some_and(|d| d.set_metadata_value(key, value.as_deref()).is_ok()))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativePageText(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
) -> jstring {
    let _guard = pdfium_guard();
    let text = unsafe { document(instance) }.and_then(|d| d.page_text(index.max(0) as u32).ok());
    java_string(&mut env, text)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeTextRange(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    start: jint,
    count: jint,
) -> jstring {
    let _guard = pdfium_guard();
    let text = unsafe { document(instance) }
        .and_then(|d| d.text_range(index.max(0) as u32, start.max(0) as u32, count.max(0) as u32).ok());
    java_string(&mut env, text)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeCharIndexAt(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    x: jfloat,
    y: jfloat,
    tolerance: jfloat,
) -> jint {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.char_index_at_point(index.max(0) as u32, x, y, tolerance).ok().flatten())
        .map_or(-1, |i| i as jint)
}

/// `start << 32 | count`, or -1.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeWordAt(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    char_index: jint,
) -> jlong {
    let _guard = pdfium_guard();
    unsafe { document(instance) }
        .and_then(|d| d.word_at(index.max(0) as u32, char_index.max(0) as u32).ok().flatten())
        .map_or(-1, |span| ((span.start as jlong) << 32) | span.count as jlong)
}

/// Fills `out` with up to `out.size / 4` rects (`x, y, width, height`) and returns the total.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeTextRects(
    env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    start: jint,
    count: jint,
    out: JFloatArray,
) -> jint {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return 0;
    };
    let capacity = env.get_array_length(&out).unwrap_or(0).max(0) as usize / 4;
    RECTS.with_borrow_mut(|(rects, floats)| {
        let total = document
            .text_rects(index.max(0) as u32, start.max(0) as u32, count.max(0) as u32, rects)
            .unwrap_or(0);
        floats.clear();
        for rect in rects.iter().take(capacity) {
            pdf_core::interop::push_rect(floats, rect);
        }
        if !floats.is_empty() {
            let _ = env.set_float_array_region(&out, 0, floats);
        }
        total as jint
    })
}

/// 0 for an empty query.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSearchNew(
    mut env: JNIEnv,
    _class: JClass,
    query: JString,
    match_case: jboolean,
    whole_word: jboolean,
) -> jlong {
    let Some(query) = string(&mut env, &query) else {
        return 0;
    };
    let options = PdfNativeSearchOptions {
        match_case: match_case != JNI_FALSE,
        whole_word: whole_word != JNI_FALSE,
        consecutive: false,
    };
    PdfNativeSearchQuery::new(&query, options).map_or(0, |query| {
        Box::into_raw(Box::new(SearchHandle {
            query,
            cancel: AtomicBool::new(false),
        })) as jlong
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSearchCancel(
    _env: JNIEnv,
    _class: JClass,
    search: jlong,
) {
    if search != 0 {
        unsafe { &*(search as *const SearchHandle) }.cancel.store(true, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSearchRelease(
    _env: JNIEnv,
    _class: JClass,
    search: jlong,
) {
    if search != 0 {
        let _ = unsafe { Box::from_raw(search as *mut SearchHandle) };
    }
}

/// Calls `callback.onPage(page, packed, pagesSearched, pageCount)` for every page, from
/// `start_page` wrapping around; `packed` is null for pages without matches. The PDFium guard
/// is held per page only. Returns false when cancelled.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSearch(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    search: jlong,
    start_page: jint,
    callback: JObject,
) -> jboolean {
    let Some(document) = (unsafe { document(instance) }) else {
        return JNI_FALSE;
    };
    if search == 0 || callback.is_null() {
        return JNI_FALSE;
    }
    let handle = unsafe { &*(search as *const SearchHandle) };
    let Ok(class) = env.get_object_class(&callback) else {
        return JNI_FALSE;
    };
    let Ok(method) = env.get_method_id(&class, "onPage", "(I[FII)Z") else {
        return JNI_FALSE;
    };
    let page_count = {
        let _guard = pdfium_guard();
        document.page_count() as jint
    };
    let mut packed: Vec<f32> = Vec::new();
    let mut searched = 0;
    let summary = document.search(&handle.query, start_page.max(0) as u32, Some(&handle.cancel), |page| {
        searched += 1;
        let data = if page.is_empty() {
            JObject::null()
        } else {
            packed.clear();
            pack_page_matches(page, &mut packed);
            match env.new_float_array(packed.len() as i32) {
                Ok(array) => {
                    let _ = env.set_float_array_region(&array, 0, &packed);
                    JObject::from(array)
                }
                Err(_) => return false,
            }
        };
        let keep_going = unsafe {
            env.call_method_unchecked(
                &callback,
                method,
                jni::signature::ReturnType::Primitive(jni::signature::Primitive::Boolean),
                &[
                    JValue::Int(page.page_index as jint).as_jni(),
                    JValue::Object(&data).as_jni(),
                    JValue::Int(searched).as_jni(),
                    JValue::Int(page_count).as_jni(),
                ],
            )
        }
        .and_then(|v| v.z())
        .unwrap_or(false);
        if !data.is_null() {
            let _ = env.delete_local_ref(data);
        }
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
            return false;
        }
        keep_going
    });
    boolean(!summary.cancelled)
}

fn render_into_bitmap(
    env: &JNIEnv,
    bitmap: &JObject,
    render: impl FnOnce(u32, u32, usize, &mut [u8]) -> bool,
) -> bool {
    let bitmap = unsafe { AndroidBitmap::from_jni(env.get_raw(), bitmap.as_raw()) };
    let Ok(info) = bitmap.get_info() else {
        return false;
    };
    if info.format() != BitmapFormat::RGBA_8888 {
        return false;
    }
    let Ok(pixels) = bitmap.lock_pixels() else {
        return false;
    };
    let length = info.height() as usize * info.stride() as usize;
    let buffer = unsafe { std::slice::from_raw_parts_mut(pixels as *mut u8, length) };
    let rendered = render(info.width(), info.height(), info.stride() as usize, buffer);
    let _ = bitmap.unlock_pixels();
    rendered
}

/// Renders the part of page `index` at `scale` pixels per point whose top-left corner is pixel
/// (`origin_x`, `origin_y`) into the whole bitmap, RGBA on white.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeRenderTile(
    env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    bitmap: JObject,
    scale: jfloat,
    origin_x: jint,
    origin_y: jint,
    flags: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return JNI_FALSE;
    };
    let options = PdfNativeRenderOptions {
        format: PdfNativePixelFormat::Rgba,
        annotations: flags & RENDER_ANNOTATIONS != 0,
        forms: flags & RENDER_FORMS != 0,
        background: Some(WHITE),
        ..Default::default()
    };
    boolean(render_into_bitmap(&env, &bitmap, |width, height, stride, buffer| {
        document
            .render_tile(index.max(0) as u32, scale, origin_x, origin_y, width, height, stride, &options, buffer)
            .is_ok()
    }))
}

/// Renders the whole page scaled to the bitmap. Without `opaque` the bitmap is cleared and the
/// result premultiplied, as `Bitmap` expects.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeRenderPage(
    env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
    bitmap: JObject,
    annotations: jboolean,
    forms: jboolean,
    opaque: jboolean,
    background: jint,
) -> jboolean {
    let _guard = pdfium_guard();
    let Some(document) = (unsafe { document(instance) }) else {
        return JNI_FALSE;
    };
    let index = index.max(0) as u32;
    let Some(size) = document.page_size(index).filter(|s| s.width > 0.) else {
        return JNI_FALSE;
    };
    let opaque = opaque != JNI_FALSE;
    let options = PdfNativeRenderOptions {
        format: PdfNativePixelFormat::Rgba,
        annotations: annotations != JNI_FALSE,
        forms: forms != JNI_FALSE,
        background: opaque.then_some(background as u32),
        ..Default::default()
    };
    boolean(render_into_bitmap(&env, &bitmap, |width, height, stride, buffer| {
        if !opaque {
            buffer.fill(0);
        }
        let ok = document
            .render_tile(index, width as f32 / size.width, 0, 0, width, height, stride, &options, buffer)
            .is_ok();
        if ok && !opaque {
            for row in buffer.chunks_exact_mut(stride) {
                for pixel in row[..width as usize * 4].chunks_exact_mut(4) {
                    let a = pixel[3] as u16;
                    if a < 255 {
                        for c in &mut pixel[..3] {
                            *c = ((*c as u16 * a + 127) / 255) as u8;
                        }
                    }
                }
            }
        }
        ok
    }))
}

fn save_options(
    env: &mut JNIEnv,
    incremental: jboolean,
    remove_security: jboolean,
    encrypt: jboolean,
    user_password: &JString,
    owner_password: &JString,
    permissions: jint,
    algorithm: jint,
) -> PdfNativeSaveOptions {
    let encryption = (encrypt != JNI_FALSE).then(|| PdfNativeEncryption {
        user_password: string(env, user_password).unwrap_or_default(),
        owner_password: string(env, owner_password).unwrap_or_default(),
        permissions: permissions as u32,
        algorithm: match algorithm {
            1 => PdfNativeEncryptionAlgorithm::Aes128,
            2 => PdfNativeEncryptionAlgorithm::Rc4_128,
            _ => PdfNativeEncryptionAlgorithm::Aes256,
        },
        encrypt_metadata: true,
    });
    PdfNativeSaveOptions {
        incremental: incremental != JNI_FALSE,
        version: None,
        remove_security: remove_security != JNI_FALSE,
        encryption,
    }
}

/// Null on success, otherwise an error message.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSaveWithOptions(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    path: JString,
    incremental: jboolean,
    remove_security: jboolean,
    encrypt: jboolean,
    user_password: JString,
    owner_password: JString,
    permissions: jint,
    algorithm: jint,
) -> jstring {
    let _guard = pdfium_guard();
    let options = save_options(
        &mut env,
        incremental,
        remove_security,
        encrypt,
        &user_password,
        &owner_password,
        permissions,
        algorithm,
    );
    let message = match (unsafe { document(instance) }, string(&mut env, &path)) {
        (Some(document), Some(path)) => document.save_to_path(&path, &options).err().map(|e| error_message(&e)),
        _ => Some("Invalid document or path".to_string()),
    };
    java_string(&mut env, message)
}

/// The saved file in a new direct `ByteBuffer`; throws `java.io.IOException` on failure.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeOutput(
    mut env: JNIEnv,
    _class: JClass,
    instance: jlong,
    incremental: jboolean,
    remove_security: jboolean,
    encrypt: jboolean,
    user_password: JString,
    owner_password: JString,
    permissions: jint,
    algorithm: jint,
) -> jobject {
    let _guard = pdfium_guard();
    let options = save_options(
        &mut env,
        incremental,
        remove_security,
        encrypt,
        &user_password,
        &owner_password,
        permissions,
        algorithm,
    );
    let result = match unsafe { document(instance) } {
        Some(document) => document.save(&options).map_err(|e| error_message(&e)),
        None => Err("Invalid document".to_string()),
    };
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(message) => {
            let _ = env.throw_new("java/io/IOException", message);
            return std::ptr::null_mut();
        }
    };
    let buffer = env
        .call_static_method(
            "java/nio/ByteBuffer",
            "allocateDirect",
            "(I)Ljava/nio/ByteBuffer;",
            &[JValue::Int(bytes.len() as jint)],
        )
        .and_then(|v| v.l());
    let Ok(buffer) = buffer else {
        return std::ptr::null_mut();
    };
    let buffer = JByteBuffer::from(buffer);
    match env.get_direct_buffer_address(&buffer) {
        Ok(address) if !address.is_null() => {
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), address, bytes.len()) };
            buffer.into_raw()
        }
        _ => {
            let _ = env.throw_new("java/io/IOException", "Unable to allocate the output buffer");
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeSetPage(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
    index: jint,
) {
    let _guard = pdfium_guard();
    if let Some(document) = unsafe { document_mut(instance) } {
        document.set_page(index.max(0) as u32);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_triniwiz_plugins_pdf_PdfDocument_nativeCurrentPage(
    _env: JNIEnv,
    _class: JClass,
    instance: jlong,
) -> jint {
    let _guard = pdfium_guard();
    unsafe { document(instance) }.map_or(0, |d| d.current_page() as jint)
}
