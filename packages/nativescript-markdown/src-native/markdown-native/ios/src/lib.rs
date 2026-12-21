//! C ABI for the Swift framework. Every `doc` must come from `mdn_create` and not yet be
//! destroyed, and every pointer/length pair must be valid for reads.
#![allow(clippy::missing_safety_doc)]

use markdown_core::{Document, Extensions, Options, TextEncoding};

use markdown_core::text as strings;

#[cfg(feature = "bench")]
mod bench;
pub mod compose;

pub const MDN_FLAG_NO_REPAIR: i32 = 1;
pub const MDN_FLAG_UTF8: i32 = 2;
pub const MDN_FLAG_SINGLE_THREAD: i32 = 4;

pub struct MdnDocument {
    doc: Document,
}

/// Borrowed view of the last flush; valid until the next `mdn_flush` or `mdn_destroy`.
#[repr(C)]
pub struct MdnBytes {
    pub data: *const u8,
    pub len: usize,
}

#[inline]
unsafe fn handle<'a>(doc: *mut MdnDocument) -> &'a mut MdnDocument {
    unsafe { &mut *doc }
}

#[inline]
unsafe fn bytes<'a, T>(data: *const T, len: usize) -> &'a [T] {
    if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, len) }
    }
}

/// `extensions < 0` selects the default set.
#[unsafe(no_mangle)]
pub extern "C" fn mdn_create(extensions: i32, flags: i32) -> *mut MdnDocument {
    let opts = Options {
        extensions: if extensions < 0 {
            Extensions::default()
        } else {
            Extensions(extensions as u32)
        },
        repair: flags & MDN_FLAG_NO_REPAIR == 0,
        encoding: if flags & MDN_FLAG_UTF8 == 0 {
            TextEncoding::Utf16
        } else {
            TextEncoding::Utf8
        },
        threads: if flags & MDN_FLAG_SINGLE_THREAD != 0 {
            1
        } else {
            0
        },
        incremental: true,
    };
    Box::into_raw(Box::new(MdnDocument {
        doc: Document::new(opts),
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_destroy(doc: *mut MdnDocument) {
    if !doc.is_null() {
        drop(unsafe { Box::from_raw(doc) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_append_utf8(
    doc: *mut MdnDocument,
    data: *const u8,
    len: usize,
    commit: bool,
) {
    let h = unsafe { handle(doc) };
    strings::push_utf8(h.doc.source_mut(), unsafe { bytes(data, len) });
    if commit {
        h.doc.commit();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_append_utf16(
    doc: *mut MdnDocument,
    data: *const u16,
    len: usize,
    commit: bool,
) {
    let h = unsafe { handle(doc) };
    h.doc.push_utf16(unsafe { bytes(data, len) });
    if commit {
        h.doc.commit();
    }
}

/// Space for `max` UTF-8 bytes at the end of the source; follow with `mdn_append_reserved`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_reserve(doc: *mut MdnDocument, max: usize) -> *mut u8 {
    let v = unsafe { handle(doc).doc.source_mut().as_mut_vec() };
    v.reserve(max);
    unsafe { v.as_mut_ptr().add(v.len()) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_append_reserved(doc: *mut MdnDocument, len: usize, commit: bool) {
    let h = unsafe { handle(doc) };
    let v = unsafe { h.doc.source_mut().as_mut_vec() };
    let old = v.len();
    let added =
        unsafe { std::slice::from_raw_parts(v.as_ptr().add(old), len.min(v.capacity() - old)) };
    if std::str::from_utf8(added).is_ok() {
        unsafe { v.set_len(old + added.len()) };
    } else {
        let fixed = String::from_utf8_lossy(added).into_owned();
        h.doc.source_mut().push_str(&fixed);
    }
    if commit {
        h.doc.commit();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_commit(doc: *mut MdnDocument) {
    unsafe { handle(doc) }.doc.commit();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_finish(doc: *mut MdnDocument) {
    unsafe { handle(doc) }.doc.finish();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_clear(doc: *mut MdnDocument) {
    unsafe { handle(doc) }.doc.set_text("", false);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_set_text_utf8(
    doc: *mut MdnDocument,
    data: *const u8,
    len: usize,
    finished: bool,
) {
    let h = unsafe { handle(doc) };
    let b = unsafe { bytes(data, len) };
    match std::str::from_utf8(b) {
        Ok(s) => h.doc.set_text(s, finished),
        Err(_) => {
            h.doc.source_mut().clear();
            strings::push_utf8(h.doc.source_mut(), b);
            h.doc.reparse(finished);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_set_text_utf16(
    doc: *mut MdnDocument,
    data: *const u16,
    len: usize,
    finished: bool,
) {
    let h = unsafe { handle(doc) };
    h.doc.source_mut().clear();
    h.doc.push_utf16(unsafe { bytes(data, len) });
    h.doc.reparse(finished);
}

/// `last < 0` follows the end of the document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_set_window(doc: *mut MdnDocument, first: i32, last: i32) {
    let last = if last < 0 { usize::MAX } else { last as usize };
    unsafe { handle(doc) }
        .doc
        .set_window(first.max(0) as usize, last);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_length(doc: *mut MdnDocument) -> u32 {
    unsafe { handle(doc) }.doc.len() as u32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_flush(doc: *mut MdnDocument) -> MdnBytes {
    let b = unsafe { handle(doc) }.doc.flush();
    MdnBytes {
        data: b.as_ptr(),
        len: b.len(),
    }
}

/// TeX laid out as paths in the `math` record format; `data` is null when it doesn't parse.
/// Release with `mdn_math_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_math_utf8(tex: *const u8, len: usize, display: bool) -> MdnBytes {
    let tex = String::from_utf8_lossy(unsafe { bytes(tex, len) });
    match markdown_core::math::render(&tex, display) {
        Some(b) => {
            let b = Box::leak(b.into_boxed_slice());
            MdnBytes {
                data: b.as_ptr(),
                len: b.len(),
            }
        }
        None => MdnBytes {
            data: std::ptr::null(),
            len: 0,
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_math_free(b: MdnBytes) {
    if !b.data.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(b.data as *mut u8, b.len)) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use markdown_core::corpus;
    use markdown_core::reader::{Block, Model};

    fn model(doc: *mut MdnDocument, m: &mut Model, enc: TextEncoding) {
        let b = unsafe { mdn_flush(doc) };
        m.apply(unsafe { bytes(b.data, b.len) }, enc);
    }

    fn same(a: &[Block], b: &[Block]) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            let (mut hx, mut hy) = (x.header.clone(), y.header.clone());
            hx.id = 0;
            hy.id = 0;
            assert_eq!(hx, hy);
            assert_eq!(x.containers, y.containers);
            assert_eq!(x.content, y.content);
        }
    }

    #[test]
    fn utf16_stream_equals_utf8_one_shot() {
        let text = corpus::generate(7, 64 << 10);
        let toks = corpus::tokens(&text, 3);
        for (flags, enc) in [
            (0, TextEncoding::Utf16),
            (MDN_FLAG_UTF8, TextEncoding::Utf8),
        ] {
            let a = mdn_create(-1, flags);
            let mut ma = Model::default();
            for (i, t) in toks.iter().enumerate() {
                let units: Vec<u16> = t.encode_utf16().collect();
                unsafe { mdn_append_utf16(a, units.as_ptr(), units.len(), true) };
                if i % 4 == 3 {
                    model(a, &mut ma, enc);
                }
            }
            unsafe { mdn_finish(a) };
            model(a, &mut ma, enc);

            let b = mdn_create(-1, flags);
            let mut mb = Model::default();
            unsafe { mdn_set_text_utf8(b, text.as_ptr(), text.len(), true) };
            model(b, &mut mb, enc);
            same(&ma.blocks, &mb.blocks);
            assert_eq!(unsafe { mdn_length(a) } as usize, ma.blocks.len());
            unsafe {
                mdn_destroy(a);
                mdn_destroy(b);
            }
        }
    }
}
