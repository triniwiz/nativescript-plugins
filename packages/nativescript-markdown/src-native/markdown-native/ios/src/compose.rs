//! C ABI for the Swift composer.

use markdown_core::compose::{Composer, Diff};

use crate::bytes;

pub struct MdnComposer {
    composer: Composer,
    text: Vec<u16>,
}

/// Spans `prefix..count - suffix` of the new highlight, borrowed until the next call; `ok` is
/// false when an edit left the text at another length than the caller expected.
#[repr(C)]
pub struct MdnComposerSpans {
    /// start, end, style, payload per span, in UTF-16 units.
    pub data: *const i32,
    pub len: usize,
    pub count: usize,
    pub prefix: usize,
    pub suffix: usize,
    pub dirty_start: usize,
    pub dirty_end: usize,
    pub ok: bool,
}

/// Replace `start..end` with `text` (borrowed until the next call), then select
/// `sel_start..sel_end`; all in UTF-16 units.
#[repr(C)]
pub struct MdnComposerEdit {
    pub start: usize,
    pub end: usize,
    pub text: *const u16,
    pub text_len: usize,
    pub sel_start: usize,
    pub sel_end: usize,
}

fn spans(c: &Composer, d: Diff, ok: bool) -> MdnComposerSpans {
    let mid = &c.spans()[d.prefix * 4..(d.count - d.suffix) * 4];
    MdnComposerSpans {
        data: mid.as_ptr(),
        len: mid.len(),
        count: d.count,
        prefix: d.prefix,
        suffix: d.suffix,
        dirty_start: d.dirty.start,
        dirty_end: d.dirty.end,
        ok,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mdn_composer_create() -> *mut MdnComposer {
    Box::into_raw(Box::new(MdnComposer {
        composer: Composer::default(),
        text: Vec::new(),
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_composer_destroy(c: *mut MdnComposer) {
    if !c.is_null() {
        drop(unsafe { Box::from_raw(c) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_composer_set_utf16(
    c: *mut MdnComposer,
    data: *const u16,
    len: usize,
) -> MdnComposerSpans {
    let c = unsafe { &mut *c };
    let d = c.composer.set_utf16(unsafe { bytes(data, len) });
    spans(&c.composer, d, true)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_composer_edit_utf16(
    c: *mut MdnComposer,
    start: usize,
    old_end: usize,
    data: *const u16,
    len: usize,
    new_length: usize,
) -> MdnComposerSpans {
    let c = unsafe { &mut *c };
    let d = c
        .composer
        .edit_utf16(start, old_end, unsafe { bytes(data, len) });
    let ok = c.composer.len_utf16() == new_length;
    spans(&c.composer, d, ok)
}

/// Returns false when the command does not apply.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mdn_composer_command(
    c: *mut MdnComposer,
    sel_start: usize,
    sel_end: usize,
    command: u32,
    arg: u32,
    url: *const u16,
    url_len: usize,
    out: *mut MdnComposerEdit,
) -> bool {
    let c = unsafe { &mut *c };
    let url = String::from_utf16_lossy(unsafe { bytes(url, url_len) });
    let Some(ed) = c
        .composer
        .command_utf16(sel_start, sel_end, command, arg, &url)
    else {
        return false;
    };
    c.text.clear();
    c.text.extend(ed.text.encode_utf16());
    unsafe {
        *out = MdnComposerEdit {
            start: ed.start,
            end: ed.end,
            text: c.text.as_ptr(),
            text_len: c.text.len(),
            sel_start: ed.sel_start,
            sel_end: ed.sel_end,
        };
    }
    true
}
