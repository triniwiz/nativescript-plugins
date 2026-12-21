//! Natives for `NativeComposer`.

use jni::sys::{JNIEnv as RawEnv, jclass, jint, jintArray, jlong, jstring};
use markdown_core::compose::{Composer, Diff};
use std::ffi::c_void;

pub const CLASS: &str = "io/github/triniwiz/plugins/markdown/NativeComposer";

struct Handle {
    composer: Composer,
    scratch16: Vec<u16>,
}

fn handle<'a>(ptr: jlong) -> &'a mut Handle {
    unsafe { &mut *(ptr as *mut Handle) }
}

unsafe fn read(env: *mut RawEnv, s: jstring, into: &mut Vec<u16>) {
    into.clear();
    if s.is_null() {
        return;
    }
    unsafe {
        let f = &**env;
        let n = (f.GetStringLength.unwrap_unchecked())(env, s).max(0) as usize;
        into.reserve(n);
        (f.GetStringRegion.unwrap_unchecked())(env, s, 0, n as i32, into.as_mut_ptr());
        into.set_len(n);
    }
}

extern "system" fn create(_env: *mut RawEnv, _class: jclass) -> jlong {
    Box::into_raw(Box::new(Handle {
        composer: Composer::default(),
        scratch16: Vec::new(),
    })) as jlong
}

extern "system" fn destroy(_env: *mut RawEnv, _class: jclass, h: jlong) {
    if h != 0 {
        drop(unsafe { Box::from_raw(h as *mut Handle) });
    }
}

/// `[count, prefix, suffix]` followed by the changed spans as start, end, style, payload.
fn spans(env: *mut RawEnv, c: &Composer, d: Diff) -> jintArray {
    let mid = &c.spans()[d.prefix * 4..(d.count - d.suffix) * 4];
    unsafe {
        let f = &**env;
        let arr = (f.NewIntArray.unwrap_unchecked())(env, (3 + mid.len()) as i32);
        if arr.is_null() {
            return arr;
        }
        let head = [d.count as i32, d.prefix as i32, d.suffix as i32];
        (f.SetIntArrayRegion.unwrap_unchecked())(env, arr, 0, 3, head.as_ptr());
        (f.SetIntArrayRegion.unwrap_unchecked())(env, arr, 3, mid.len() as i32, mid.as_ptr());
        arr
    }
}

extern "system" fn set(env: *mut RawEnv, _class: jclass, ptr: jlong, text: jstring) -> jintArray {
    let h = handle(ptr);
    unsafe { read(env, text, &mut h.scratch16) };
    let d = h.composer.set_utf16(&h.scratch16);
    spans(env, &h.composer, d)
}

/// Replaces `start..old_end` with `text`; null when the result is not `new_length` long, so the
/// caller resends the whole text.
extern "system" fn edit(
    env: *mut RawEnv,
    _class: jclass,
    ptr: jlong,
    start: jint,
    old_end: jint,
    text: jstring,
    new_length: jint,
) -> jintArray {
    let h = handle(ptr);
    unsafe { read(env, text, &mut h.scratch16) };
    let d = h
        .composer
        .edit_utf16(start.max(0) as usize, old_end.max(0) as usize, &h.scratch16);
    if h.composer.len_utf16() != new_length.max(0) as usize {
        return std::ptr::null_mut();
    }
    spans(env, &h.composer, d)
}

/// Fills `out` with start, end, selection start, selection end and returns the replacement, or
/// null when the command does not apply.
#[allow(clippy::too_many_arguments)]
extern "system" fn command(
    env: *mut RawEnv,
    _class: jclass,
    ptr: jlong,
    sel_start: jint,
    sel_end: jint,
    cmd: jint,
    arg: jint,
    url: jstring,
    out: jintArray,
) -> jstring {
    let h = handle(ptr);
    unsafe { read(env, url, &mut h.scratch16) };
    let url = String::from_utf16_lossy(&h.scratch16);
    let Some(ed) = h.composer.command_utf16(
        sel_start.max(0) as usize,
        sel_end.max(0) as usize,
        cmd as u32,
        arg.max(0) as u32,
        &url,
    ) else {
        return std::ptr::null_mut();
    };
    let units: Vec<u16> = ed.text.encode_utf16().collect();
    unsafe {
        let f = &**env;
        let v = [ed.start, ed.end, ed.sel_start, ed.sel_end].map(|x| x as i32);
        (f.SetIntArrayRegion.unwrap_unchecked())(env, out, 0, 4, v.as_ptr());
        (f.NewString.unwrap_unchecked())(env, units.as_ptr(), units.len() as i32)
    }
}

pub fn methods() -> [jni::NativeMethod; 5] {
    use crate::method;
    [
        method("nativeCreate", "()J", create as *mut c_void),
        method("nativeDestroy", "(J)V", destroy as *mut c_void),
        method("nativeSet", "(JLjava/lang/String;)[I", set as *mut c_void),
        method(
            "nativeEdit",
            "(JIILjava/lang/String;I)[I",
            edit as *mut c_void,
        ),
        method(
            "nativeCommand",
            "(JIIIILjava/lang/String;[I)Ljava/lang/String;",
            command as *mut c_void,
        ),
    ]
}
