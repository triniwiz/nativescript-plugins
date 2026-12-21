//! `markdown.node` for NativeScript Linux and Windows.
//!
//! Like the Android bridge, documents are handles passed to plain functions: a handle is a slab
//! index plus generation, resolved through the function's data pointer, which avoids a
//! `napi_unwrap` per call. `create` ties the document to an owner object and frees it when that
//! is collected; `dispose` frees it early. The JS side wraps these in its MarkdownDocument class.

#[macro_use]
extern crate napi_derive;

#[cfg(feature = "bench")]
mod bench;
mod compose;
#[cfg(target_os = "linux")]
mod gtk;
mod strings;

use markdown_core::{Document, Extensions, Options, TextEncoding};
use napi::sys::{self, Status, napi_callback_info, napi_env, napi_ref, napi_value};
use std::cell::UnsafeCell;
use std::ffi::{CStr, c_void};
use std::ptr::null_mut;
use std::rc::Rc;

use markdown_core::schema::document_flags::{
    NO_REPAIR as FLAG_NO_REPAIR, SINGLE_THREAD as FLAG_SINGLE_THREAD, UTF8 as FLAG_UTF8,
};
const MIN_OUT: usize = 64 * 1024;
const GENERATION: f64 = 4294967296.0;

/// The op buffer is a JS-owned ArrayBuffer held by a strong reference, so views handed to JS
/// never dangle when it grows.
pub(crate) struct Out {
    buffer: napi_ref,
    ptr: *mut u8,
    cap: usize,
    generation: u32,
}

impl Out {
    unsafe fn grow(&mut self, env: napi_env, min: usize) -> bool {
        let cap = min.next_power_of_two().max(MIN_OUT);
        let mut data = null_mut();
        let mut ab = null_mut();
        let mut r = null_mut();
        unsafe {
            if sys::napi_create_arraybuffer(env, cap, &mut data, &mut ab) != Status::napi_ok
                || sys::napi_create_reference(env, ab, 1, &mut r) != Status::napi_ok
            {
                return false;
            }
            self.release(env);
        }
        self.buffer = r;
        self.ptr = data as *mut u8;
        self.cap = cap;
        self.generation = self.generation.wrapping_add(1);
        true
    }

    unsafe fn release(&mut self, env: napi_env) {
        if !self.buffer.is_null() {
            unsafe { sys::napi_delete_reference(env, self.buffer) };
        }
        self.buffer = null_mut();
        self.ptr = null_mut();
        self.cap = 0;
    }
}

pub(crate) struct Handle {
    pub doc: Document,
    utf8: bool,
    out: Out,
    pub scratch16: Vec<u16>,
    #[cfg(feature = "bench")]
    pub bench: bench::Scratch,
}

impl Handle {
    unsafe fn release(&mut self, env: napi_env) {
        unsafe {
            self.out.release(env);
            #[cfg(feature = "bench")]
            self.bench.release(env);
        }
    }
}

struct Slot {
    generation: u32,
    handle: Option<Box<Handle>>,
}

/// `busy` is set while a call holds a document; finalizers that run then (engines may collect
/// during any allocation) are deferred to `pending` so the document is never freed under it.
#[derive(Default)]
pub(crate) struct Slab {
    slots: Vec<Slot>,
    free: Vec<u32>,
    busy: bool,
    pending: Vec<u64>,
}

pub(crate) struct Busy {
    slab: *mut Slab,
    env: napi_env,
}

impl Busy {
    unsafe fn enter(slab: *mut Slab, env: napi_env) -> Busy {
        unsafe { (*slab).busy = true };
        Busy { slab, env }
    }
}

impl Drop for Busy {
    #[inline(always)]
    fn drop(&mut self) {
        let slab = unsafe { &mut *self.slab };
        slab.busy = false;
        if !slab.pending.is_empty() {
            while let Some(id) = slab.pending.pop() {
                unsafe { slab.remove(self.env, id) };
            }
        }
    }
}

pub(crate) type Shared = UnsafeCell<Slab>;

impl Slab {
    fn insert(&mut self, h: Box<Handle>) -> u64 {
        let index = match self.free.pop() {
            Some(i) => i,
            None => {
                self.slots.push(Slot {
                    generation: 1,
                    handle: None,
                });
                (self.slots.len() - 1) as u32
            }
        };
        let slot = &mut self.slots[index as usize];
        slot.handle = Some(h);
        (slot.generation as u64) << 32 | index as u64
    }

    unsafe fn remove(&mut self, env: napi_env, id: u64) {
        let index = id as u32;
        if let Some(slot) = self.slots.get_mut(index as usize)
            && slot.generation == (id >> 32) as u32
            && let Some(mut h) = slot.handle.take()
        {
            unsafe { h.release(env) };
            // 20 bits keep `generation << 32 | index` exact as a JS number.
            slot.generation = ((slot.generation + 1) & 0xF_FFFF).max(1);
            self.free.push(index);
        }
    }
}

macro_rules! check {
    ($e:expr) => {
        if $e != Status::napi_ok {
            return null_mut();
        }
    };
}

/// Resolves `argv[0]` to a live document; `N` counts the handle. Keep the guard alive while
/// the handle is used.
#[inline(always)]
pub(crate) unsafe fn doc<'a, const N: usize>(
    env: napi_env,
    info: napi_callback_info,
    argv: &mut [napi_value; N],
) -> Option<(Busy, &'a mut Handle, usize)> {
    let mut argc = N;
    let mut data = null_mut();
    let mut id = 0f64;
    unsafe {
        sys::napi_get_cb_info(
            env,
            info,
            &mut argc,
            argv.as_mut_ptr(),
            null_mut(),
            &mut data,
        );
        sys::napi_get_value_double(env, argv[0], &mut id);
        let slab = (*(data as *const Shared)).get();
        let id = id as u64;
        match (&mut (*slab).slots).get_mut(id as u32 as usize) {
            Some(Slot {
                generation,
                handle: Some(h),
            }) if *generation == (id >> 32) as u32 => {
                let h: *mut Handle = &mut **h;
                Some((Busy::enter(slab, env), &mut *h, argc))
            }
            _ => {
                throw(env, c"invalid or disposed markdown document");
                None
            }
        }
    }
}

pub(crate) unsafe fn throw(env: napi_env, msg: &CStr) {
    let mut pending = false;
    unsafe {
        sys::napi_is_exception_pending(env, &mut pending);
        if !pending {
            sys::napi_throw_type_error(env, null_mut(), msg.as_ptr());
        }
    }
}

#[inline(always)]
unsafe fn int(env: napi_env, v: napi_value, default: i32) -> i32 {
    let mut n = default;
    if unsafe { sys::napi_get_value_int32(env, v, &mut n) } != Status::napi_ok {
        return default;
    }
    n
}

#[inline(always)]
unsafe fn flag(env: napi_env, argc: usize, at: usize, v: napi_value, default: bool) -> bool {
    if argc <= at {
        return default;
    }
    let mut b = default;
    unsafe { sys::napi_get_value_bool(env, v, &mut b) };
    b
}

/// Reads a JS string onto the document source; `null`/`undefined` read as empty. `whole` skips
/// the short-string attempt for text that is usually long.
#[inline(always)]
unsafe fn read(env: napi_env, v: napi_value, h: &mut Handle, whole: bool) -> bool {
    let status = unsafe {
        if whole || h.doc.holds_surrogate() {
            strings::push_utf16_doc(env, v, &mut h.doc, &mut h.scratch16)
        } else {
            let old = h.doc.source().len();
            let status = strings::push(env, v, h.doc.source_mut(), &mut h.scratch16);
            // The engine's UTF-8 replaces a high surrogate ending the chunk; redo it as UTF-16.
            if status == Status::napi_ok
                && h.doc.source().len() > old
                && h.doc.source().ends_with('\u{FFFD}')
            {
                h.doc.source_mut().truncate(old);
                strings::push_utf16_doc(env, v, &mut h.doc, &mut h.scratch16)
            } else {
                status
            }
        }
    };
    if status == Status::napi_ok {
        return true;
    }
    let mut t = 0;
    unsafe {
        sys::napi_typeof(env, v, &mut t);
        if t == sys::ValueType::napi_undefined || t == sys::ValueType::napi_null {
            return true;
        }
        throw(env, c"expected a string");
    }
    false
}

/// `create(owner, extensions = -1, flags = 0)`: the document lives until `owner` is collected
/// or `dispose` is called.
unsafe extern "C" fn create(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 3];
    let mut argc = 3;
    let mut data = null_mut();
    let mut out = null_mut();
    unsafe {
        check!(sys::napi_get_cb_info(
            env,
            info,
            &mut argc,
            argv.as_mut_ptr(),
            null_mut(),
            &mut data
        ));
        let extensions = if argc > 1 { int(env, argv[1], -1) } else { -1 };
        let flags = if argc > 2 { int(env, argv[2], 0) } else { 0 };
        let opts = Options {
            extensions: if extensions < 0 {
                Extensions::default()
            } else {
                Extensions(extensions as u32)
            },
            repair: flags & FLAG_NO_REPAIR == 0,
            encoding: if flags & FLAG_UTF8 == 0 {
                TextEncoding::Utf16
            } else {
                TextEncoding::Utf8
            },
            threads: if flags & FLAG_SINGLE_THREAD != 0 {
                1
            } else {
                0
            },
            incremental: true,
        };
        let shared = data as *const Shared;
        let slab = (*shared).get();
        let _busy = Busy::enter(slab, env);
        let id = (*slab).insert(Box::new(Handle {
            doc: Document::new(opts),
            utf8: flags & FLAG_UTF8 != 0,
            out: Out {
                buffer: null_mut(),
                ptr: null_mut(),
                cap: 0,
                generation: 0,
            },
            scratch16: Vec::new(),
            #[cfg(feature = "bench")]
            bench: Default::default(),
        }));
        Rc::increment_strong_count(shared);
        let tied = sys::napi_add_finalizer(
            env,
            argv[0],
            id as usize as *mut c_void,
            Some(finalize),
            shared as *mut c_void,
            null_mut(),
        );
        if tied != Status::napi_ok {
            Rc::decrement_strong_count(shared);
            (*slab).remove(env, id);
            throw(
                env,
                c"create(owner, extensions, flags) needs an owner object",
            );
            return null_mut();
        }
        sys::napi_create_double(env, id as f64, &mut out);
    }
    out
}

unsafe extern "C" fn finalize(env: napi_env, data: *mut c_void, hint: *mut c_void) {
    let shared = hint as *const Shared;
    unsafe {
        let slab = &mut *(*shared).get();
        let id = data as usize as u64;
        if slab.busy {
            slab.pending.push(id);
        } else {
            slab.remove(env, id);
        }
        Rc::decrement_strong_count(shared);
    }
}

unsafe extern "C" fn dispose(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 1];
    let mut argc = 1;
    let mut data = null_mut();
    let mut id = 0f64;
    unsafe {
        sys::napi_get_cb_info(
            env,
            info,
            &mut argc,
            argv.as_mut_ptr(),
            null_mut(),
            &mut data,
        );
        sys::napi_get_value_double(env, argv[0], &mut id);
        (*(*(data as *const Shared)).get()).remove(env, id as u64);
    }
    null_mut()
}

/// `append(doc, text, commit = true)`
unsafe extern "C" fn append(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 3];
    unsafe {
        let Some((_busy, h, argc)) = doc(env, info, &mut argv) else {
            return null_mut();
        };
        if read(env, argv[1], h, false) && flag(env, argc, 2, argv[2], true) {
            h.doc.commit();
        }
    }
    null_mut()
}

/// `setText(doc, text, finished = true)`
unsafe extern "C" fn set_text(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 3];
    unsafe {
        let Some((_busy, h, argc)) = doc(env, info, &mut argv) else {
            return null_mut();
        };
        h.doc.source_mut().clear();
        if !read(env, argv[1], h, true) {
            h.doc.source_mut().clear();
            return null_mut();
        }
        h.doc.reparse(flag(env, argc, 2, argv[2], true));
    }
    null_mut()
}

unsafe extern "C" fn commit(env: napi_env, info: napi_callback_info) -> napi_value {
    if let Some((_busy, h, _)) = unsafe { doc(env, info, &mut [null_mut(); 1]) } {
        h.doc.commit();
    }
    null_mut()
}

unsafe extern "C" fn finish(env: napi_env, info: napi_callback_info) -> napi_value {
    if let Some((_busy, h, _)) = unsafe { doc(env, info, &mut [null_mut(); 1]) } {
        h.doc.finish();
    }
    null_mut()
}

unsafe extern "C" fn clear(env: napi_env, info: napi_callback_info) -> napi_value {
    if let Some((_busy, h, _)) = unsafe { doc(env, info, &mut [null_mut(); 1]) } {
        h.doc.set_text("", false);
    }
    null_mut()
}

/// `setWindow(doc, first, last)`; `last < 0` follows the end of the document.
unsafe extern "C" fn set_window(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 3];
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut argv) else {
            return null_mut();
        };
        let first = int(env, argv[1], 0).max(0) as usize;
        let last = int(env, argv[2], -1);
        h.doc
            .set_window(first, if last < 0 { usize::MAX } else { last as usize });
    }
    null_mut()
}

unsafe extern "C" fn length(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut out = null_mut();
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut [null_mut(); 1]) else {
            return null_mut();
        };
        sys::napi_create_uint32(env, h.doc.len() as u32, &mut out);
    }
    out
}

/// Returns `generation * 2^32 + byteLength`; a new generation means `buffer` must be fetched again.
unsafe extern "C" fn flush(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut out = null_mut();
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut [null_mut(); 1]) else {
            return null_mut();
        };
        let Handle { doc, out: o, .. } = h;
        let bytes = doc.flush();
        let len = bytes.len();
        if len > o.cap && !o.grow(env, len) {
            return null_mut();
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), o.ptr, len);
        sys::napi_create_double(env, o.generation as f64 * GENERATION + len as f64, &mut out);
    }
    out
}

unsafe extern "C" fn buffer(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut out = null_mut();
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut [null_mut(); 1]) else {
            return null_mut();
        };
        if h.out.buffer.is_null() {
            sys::napi_get_undefined(env, &mut out);
        } else {
            sys::napi_get_reference_value(env, h.out.buffer, &mut out);
        }
    }
    out
}

/// `text(doc, byteOffset, length)`: a string from the op buffer, `length` in the document's
/// output units.
unsafe extern "C" fn text(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 3];
    let mut out = null_mut();
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut argv) else {
            return null_mut();
        };
        let mut at = 0u32;
        let mut n = 0u32;
        sys::napi_get_value_uint32(env, argv[1], &mut at);
        sys::napi_get_value_uint32(env, argv[2], &mut n);
        let (at, n) = (at as usize, n as usize);
        let o = &h.out;
        if h.utf8 {
            if at + n <= o.cap {
                sys::napi_create_string_utf8(env, o.ptr.add(at).cast(), n as isize, &mut out);
            }
        } else if at % 2 == 0 && at + n * 2 <= o.cap {
            sys::napi_create_string_utf16(env, o.ptr.add(at).cast(), n as isize, &mut out);
        }
        if out.is_null() {
            throw(env, c"text range outside the op buffer");
        }
    }
    out
}

pub(crate) type Callback = unsafe extern "C" fn(napi_env, napi_callback_info) -> napi_value;

/// `math(tex, display)`: TeX laid out as paths in the `math` record format, or null when it
/// doesn't parse.
unsafe extern "C" fn math(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 2];
    let mut argc = 2;
    let mut out = null_mut();
    unsafe {
        sys::napi_get_cb_info(env, info, &mut argc, argv.as_mut_ptr(), null_mut(), null_mut());
        let mut tex = String::new();
        let mut scratch = Vec::new();
        if argc < 1 || strings::push_utf16(env, argv[0], &mut tex, &mut scratch) != Status::napi_ok {
            throw(env, c"expected a string");
            return null_mut();
        }
        match markdown_core::math::render(&tex, flag(env, argc, 1, argv[1], false)) {
            Some(b) => {
                let mut data = null_mut();
                if sys::napi_create_arraybuffer(env, b.len(), &mut data, &mut out) == Status::napi_ok {
                    std::ptr::copy_nonoverlapping(b.as_ptr(), data.cast::<u8>(), b.len());
                }
            }
            None => {
                sys::napi_get_null(env, &mut out);
            }
        }
    }
    out
}

pub(crate) unsafe fn export(
    env: napi_env,
    exports: napi_value,
    data: *const Shared,
    name: &CStr,
    f: Callback,
) {
    let mut v = null_mut();
    unsafe {
        sys::napi_create_function(
            env,
            name.as_ptr(),
            name.count_bytes() as isize,
            Some(f),
            data as *mut c_void,
            &mut v,
        );
        sys::napi_set_named_property(env, exports, name.as_ptr(), v);
    }
}

unsafe extern "C" fn cleanup(data: *mut c_void) {
    unsafe { Rc::decrement_strong_count(data as *const Shared) };
}

unsafe fn define(env: napi_env, exports: napi_value) -> napi::Result<()> {
    let shared = Rc::into_raw(Rc::new(Shared::default()));
    unsafe {
        if sys::napi_add_env_cleanup_hook(env, Some(cleanup), shared as *mut c_void)
            != Status::napi_ok
        {
            Rc::decrement_strong_count(shared);
            return Err(napi::Error::from_reason("napi_add_env_cleanup_hook failed"));
        }
        let functions: [(&CStr, Callback); 13] = [
            (c"create", create),
            (c"dispose", dispose),
            (c"append", append),
            (c"setText", set_text),
            (c"commit", commit),
            (c"finish", finish),
            (c"clear", clear),
            (c"setWindow", set_window),
            (c"length", length),
            (c"flush", flush),
            (c"buffer", buffer),
            (c"text", text),
            (c"math", math),
        ];
        for (name, f) in functions {
            export(env, exports, shared, name, f);
        }
        let mut v = null_mut();
        for (key, value) in [
            (c"FLAG_NO_REPAIR", FLAG_NO_REPAIR),
            (c"FLAG_UTF8", FLAG_UTF8),
            (c"FLAG_SINGLE_THREAD", FLAG_SINGLE_THREAD),
        ] {
            sys::napi_create_int32(env, value, &mut v);
            sys::napi_set_named_property(env, exports, key.as_ptr(), v);
        }
        #[cfg(target_os = "linux")]
        gtk::define(env, exports, shared);
        #[cfg(feature = "bench")]
        bench::define(env, exports, shared);
    }
    Ok(())
}

#[napi(module_exports)]
pub fn init(exports: napi::bindgen_prelude::Object, env: napi::Env) -> napi::Result<()> {
    use napi::JsValue;
    unsafe { define(env.raw(), exports.raw()) }
}
