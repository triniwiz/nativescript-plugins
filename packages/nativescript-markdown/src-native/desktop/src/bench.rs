use crate::strings::{self, alt};
use crate::{Callback, Handle, Shared, doc, export};
use markdown_core::{Document, Options};
use napi::sys::{self, Status, napi_callback_info, napi_env, napi_ref, napi_value};
use std::ffi::{CStr, c_void};
use std::ptr::null_mut;

pub struct Scratch {
    staging: napi_ref,
    staging_ptr: *mut u8,
    staging_len: usize,
}

impl Default for Scratch {
    fn default() -> Self {
        Scratch {
            staging: null_mut(),
            staging_ptr: null_mut(),
            staging_len: 0,
        }
    }
}

impl Scratch {
    pub unsafe fn release(&mut self, env: napi_env) {
        if !self.staging.is_null() {
            unsafe { sys::napi_delete_reference(env, self.staging) };
            self.staging = null_mut();
        }
    }
}

unsafe extern "C" fn noop(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe { doc(env, info, &mut [null_mut(); 1]) };
    null_mut()
}

unsafe extern "C" fn noop_info(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argc = 0;
    let mut data = null_mut();
    unsafe { sys::napi_get_cb_info(env, info, &mut argc, null_mut(), null_mut(), &mut data) };
    null_mut()
}

unsafe extern "C" fn noop_string(env: napi_env, info: napi_callback_info) -> napi_value {
    unsafe { doc(env, info, &mut [null_mut(); 2]) };
    null_mut()
}

macro_rules! ingress {
    ($name:ident, |$env:ident, $v:ident, $h:ident| $read:expr) => {
        unsafe extern "C" fn $name($env: napi_env, info: napi_callback_info) -> napi_value {
            let mut argv = [null_mut(); 2];
            unsafe {
                let Some((_busy, $h, _)) = doc($env, info, &mut argv) else {
                    return null_mut();
                };
                let $v = argv[1];
                if $read != Status::napi_ok {
                    crate::throw($env, c"expected a string");
                }
            }
            null_mut()
        }
    };
}

ingress!(push_default, |env, v, h| {
    let Handle { doc, scratch16, .. } = h;
    strings::push(env, v, doc.source_mut(), scratch16)
});
ingress!(push_whole, |env, v, h| {
    let Handle { doc, scratch16, .. } = h;
    strings::push_utf16(env, v, doc.source_mut(), scratch16)
});
ingress!(push_utf8, |env, v, h| alt::utf8(
    env,
    v,
    h.doc.source_mut(),
    true
));
ingress!(push_utf8_trusted, |env, v, h| alt::utf8(
    env,
    v,
    h.doc.source_mut(),
    false
));
ingress!(push_utf8_sized, |env, v, h| alt::utf8_sized(
    env,
    v,
    h.doc.source_mut()
));
ingress!(push_utf16_encoding_rs, |env, v, h| {
    let Handle { doc, scratch16, .. } = h;
    alt::utf16_encoding_rs(env, v, doc.source_mut(), scratch16)
});
ingress!(push_latin1, |env, v, h| alt::latin1(
    env,
    v,
    h.doc.source_mut()
));
ingress!(utf8_length, |env, v, h| alt::utf8_length(
    env,
    v,
    h.doc.source_mut()
));

/// `staging(doc, minBytes)`: an ArrayBuffer JS encodes into before `commitStaged`.
unsafe extern "C" fn staging(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 2];
    let mut out = null_mut();
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut argv) else {
            return null_mut();
        };
        let mut min = 0u32;
        sys::napi_get_value_uint32(env, argv[1], &mut min);
        let s = &mut h.bench;
        if s.staging.is_null() || s.staging_len < min as usize {
            s.release(env);
            let len = (min as usize).next_power_of_two().max(4096);
            let mut data = null_mut();
            sys::napi_create_arraybuffer(env, len, &mut data, &mut out);
            sys::napi_create_reference(env, out, 1, &mut s.staging);
            s.staging_ptr = data as *mut u8;
            s.staging_len = len;
        } else {
            sys::napi_get_reference_value(env, s.staging, &mut out);
        }
    }
    out
}

unsafe extern "C" fn commit_staged(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 2];
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut argv) else {
            return null_mut();
        };
        let mut n = 0u32;
        sys::napi_get_value_uint32(env, argv[1], &mut n);
        let bytes =
            std::slice::from_raw_parts(h.bench.staging_ptr, (n as usize).min(h.bench.staging_len));
        match std::str::from_utf8(bytes) {
            Ok(s) => h.doc.source_mut().push_str(s),
            Err(_) => h.doc.source_mut().push_str(&String::from_utf8_lossy(bytes)),
        }
    }
    null_mut()
}

unsafe extern "C" fn reset_source(env: napi_env, info: napi_callback_info) -> napi_value {
    if let Some((_busy, h, _)) = unsafe { doc(env, info, &mut [null_mut(); 1]) } {
        h.doc.source_mut().clear();
    }
    null_mut()
}

unsafe extern "C" fn source(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut out = null_mut();
    unsafe {
        let Some((_busy, h, _)) = doc(env, info, &mut [null_mut(); 1]) else {
            return null_mut();
        };
        let s = h.doc.source();
        sys::napi_create_string_utf8(env, s.as_ptr().cast(), s.len() as isize, &mut out);
    }
    out
}

/// A `napi_wrap`ped object whose method unwraps `this`, for comparing against handle lookups.
unsafe extern "C" fn unwrap_construct(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut this = null_mut();
    let mut argc = 0;
    unsafe {
        sys::napi_get_cb_info(env, info, &mut argc, null_mut(), &mut this, null_mut());
        sys::napi_wrap(
            env,
            this,
            Box::into_raw(Box::new(0u64)) as *mut c_void,
            Some(unwrap_finalize),
            null_mut(),
            null_mut(),
        );
    }
    this
}

unsafe extern "C" fn unwrap_finalize(_env: napi_env, data: *mut c_void, _hint: *mut c_void) {
    drop(unsafe { Box::from_raw(data as *mut u64) });
}

unsafe extern "C" fn unwrap_noop(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut this = null_mut();
    let mut argc = 0;
    let mut p = null_mut();
    unsafe {
        sys::napi_get_cb_info(env, info, &mut argc, null_mut(), &mut this, null_mut());
        sys::napi_unwrap(env, this, &mut p);
        std::hint::black_box(p);
    }
    null_mut()
}

pub unsafe fn define(env: napi_env, exports: napi_value, shared: *const Shared) {
    let functions: [(&CStr, Callback); 15] = [
        (c"pushWhole", push_whole),
        (c"noop", noop),
        (c"noopInfo", noop_info),
        (c"noopString", noop_string),
        (c"pushDefault", push_default),
        (c"pushUtf8", push_utf8),
        (c"pushUtf8Trusted", push_utf8_trusted),
        (c"pushUtf8Sized", push_utf8_sized),
        (c"pushUtf16EncodingRs", push_utf16_encoding_rs),
        (c"pushLatin1", push_latin1),
        (c"utf8Length", utf8_length),
        (c"staging", staging),
        (c"commitStaged", commit_staged),
        (c"resetSource", reset_source),
        (c"source", source),
    ];
    unsafe {
        for (name, f) in functions {
            export(env, exports, shared, name, f);
        }
        let props = [sys::napi_property_descriptor {
            utf8name: c"noop".as_ptr(),
            name: null_mut(),
            method: Some(unwrap_noop),
            getter: None,
            setter: None,
            value: null_mut(),
            attributes: sys::PropertyAttributes::default,
            data: null_mut(),
        }];
        let name = c"UnwrapProbe";
        let mut class = null_mut();
        sys::napi_define_class(
            env,
            name.as_ptr(),
            name.count_bytes() as isize,
            Some(unwrap_construct),
            null_mut(),
            props.len(),
            props.as_ptr(),
            &mut class,
        );
        sys::napi_set_named_property(env, exports, name.as_ptr(), class);
    }
}

/// Idiomatic napi-rs, for comparing call overhead.
#[napi]
pub struct RsDocument {
    doc: Document,
}

#[napi]
impl RsDocument {
    #[napi(constructor)]
    pub fn new() -> Self {
        RsDocument {
            doc: Document::new(Options::default()),
        }
    }

    #[napi]
    pub fn noop(&self) {}

    #[napi]
    pub fn push(&mut self, text: String) {
        let s = self.doc.source_mut();
        if s.len() > 1 << 20 {
            s.clear();
        }
        s.push_str(&text);
    }

    #[napi]
    pub fn flush(&mut self) -> f64 {
        self.doc.flush().len() as f64
    }
}

/// `kind` 1: one large code block, 2: emoji-heavy prose, else the mixed markdown corpus.
#[napi]
pub fn corpus(seed: i64, bytes: u32, kind: u32) -> String {
    let bytes = bytes as usize;
    match kind {
        1 => {
            let mut s = String::from("Here you go:\n\n```rust\n");
            while s.len() < bytes {
                s.push_str("    let value = compute(&input, 42).expect(\"ok\");\n");
            }
            s.push_str("```\n");
            s
        }
        2 => {
            let mut s = String::new();
            while s.len() < bytes {
                s.push_str("Great question 🚀✅ — here's the plan 💡: ship it 🔥👍 ");
            }
            s
        }
        _ => markdown_core::corpus::generate(seed as u64, bytes),
    }
}

/// Rust-only streaming frames (append, then flush): returns [p50, p99, max] in microseconds.
#[napi]
pub fn native_stream(seed: i64, bytes: u32) -> Vec<f64> {
    let text = markdown_core::corpus::generate(seed as u64, bytes as usize);
    let toks = markdown_core::corpus::tokens(&text, 11);
    let mut d = Document::new(Options::default());
    let mut times = Vec::with_capacity(toks.len());
    for tok in toks {
        let t = std::time::Instant::now();
        d.append(tok);
        std::hint::black_box(d.flush());
        times.push(t.elapsed().as_nanos() as f64 / 1000.0);
    }
    times.sort_unstable_by(f64::total_cmp);
    let p = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    vec![p(0.5), p(0.99), p(1.0)]
}
