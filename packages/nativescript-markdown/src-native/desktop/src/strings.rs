//! JS string -> UTF-8 appended straight onto the document source.

use napi::sys::{self, Status, napi_env, napi_status, napi_value};
use std::ptr::null_mut;

const SMALL: usize = 64;
const MIN_SCRATCH: usize = 256;
/// Scratch grown past this for one large string is released afterwards.
const MAX_SCRATCH: usize = 64 * 1024;

/// Chat tokens: one UTF-8 copy of at most `SMALL` bytes into the source. A copy that may have
/// been truncated (it stops less than one character short of the buffer) is redone by `push_utf16`.
#[inline(always)]
pub unsafe fn push(
    env: napi_env,
    v: napi_value,
    dst: &mut String,
    scratch: &mut Vec<u16>,
) -> napi_status {
    unsafe {
        let vec = dst.as_mut_vec();
        vec.reserve(SMALL);
        let old = vec.len();
        let mut n = 0usize;
        let status = sys::napi_get_value_string_utf8(
            env,
            v,
            vec.as_mut_ptr().add(old).cast(),
            SMALL,
            &mut n,
        );
        if status != Status::napi_ok {
            return status;
        }
        if n + 4 < SMALL {
            vec.set_len(old + n);
            if std::str::from_utf8(&vec[old..]).is_err() {
                let fixed = String::from_utf8_lossy(&vec[old..]).into_owned();
                vec.truncate(old);
                vec.extend_from_slice(fixed.as_bytes());
            }
            return Status::napi_ok;
        }
        push_utf16(env, v, dst, scratch)
    }
}

/// UTF-16 into `scratch` (one call when it fits, else a length query and a second call), then
/// narrowed to UTF-8 with lone surrogates replaced. Engines' own UTF-8
/// encoding is slower for anything but short strings and ASCII on x64.
#[inline(always)]
pub unsafe fn push_utf16(
    env: napi_env,
    v: napi_value,
    dst: &mut String,
    scratch: &mut Vec<u16>,
) -> napi_status {
    unsafe { with_utf16(env, v, scratch, |units| narrow(dst, units)) }
}

/// Like `push_utf16`, through the document so a surrogate pair split across chunks is joined.
#[inline(always)]
pub unsafe fn push_utf16_doc(
    env: napi_env,
    v: napi_value,
    doc: &mut markdown_core::Document,
    scratch: &mut Vec<u16>,
) -> napi_status {
    unsafe { with_utf16(env, v, scratch, |units| doc.push_utf16(units)) }
}

#[inline(always)]
unsafe fn with_utf16(
    env: napi_env,
    v: napi_value,
    scratch: &mut Vec<u16>,
    f: impl FnOnce(&[u16]),
) -> napi_status {
    unsafe {
        let cap = scratch.capacity();
        let mut n = 0usize;
        let status = sys::napi_get_value_string_utf16(env, v, scratch.as_mut_ptr(), cap, &mut n);
        if status != Status::napi_ok {
            return status;
        }
        if n + 1 >= cap {
            sys::napi_get_value_string_utf16(env, v, null_mut(), 0, &mut n);
            scratch.reserve((n + 1).max(MIN_SCRATCH));
            sys::napi_get_value_string_utf16(env, v, scratch.as_mut_ptr(), n + 1, &mut n);
        }
        f(std::slice::from_raw_parts(scratch.as_ptr(), n));
        if scratch.capacity() > MAX_SCRATCH {
            *scratch = Vec::new();
        }
        Status::napi_ok
    }
}

#[inline(always)]
fn narrow(dst: &mut String, units: &[u16]) {
    markdown_core::text::push_utf16(dst, units);
}

#[cfg(feature = "bench")]
pub mod alt {
    use super::*;

    const MIN_SPARE: usize = 64;

    /// Engines are expected to replace lone surrogates; anything else that is not UTF-8 is replaced.
    fn repair(vec: &mut Vec<u8>, from: usize) {
        if std::str::from_utf8(&vec[from..]).is_err() {
            let fixed = String::from_utf8_lossy(&vec[from..]).into_owned();
            vec.truncate(from);
            vec.extend_from_slice(fixed.as_bytes());
        }
    }

    /// UTF-8 straight into the source's spare capacity when it fits, else a length query and a
    /// second copy.
    pub unsafe fn utf8(
        env: napi_env,
        v: napi_value,
        dst: &mut String,
        validate: bool,
    ) -> napi_status {
        unsafe {
            let vec = dst.as_mut_vec();
            let old = vec.len();
            let spare = vec.capacity() - old;
            let mut n = 0usize;
            if spare >= MIN_SPARE {
                let status = sys::napi_get_value_string_utf8(
                    env,
                    v,
                    vec.as_mut_ptr().add(old).cast(),
                    spare,
                    &mut n,
                );
                if status != Status::napi_ok {
                    return status;
                }
                // A truncated copy stops less than one character (4 bytes) short of `spare - 1`.
                if n + 4 < spare {
                    vec.set_len(old + n);
                    if validate {
                        repair(vec, old);
                    }
                    return Status::napi_ok;
                }
            }
            let mut units = 0usize;
            let status = sys::napi_get_value_string_utf16(env, v, null_mut(), 0, &mut units);
            if status != Status::napi_ok {
                return status;
            }
            let size = units * 3 + 1;
            vec.reserve(size);
            sys::napi_get_value_string_utf8(env, v, vec.as_mut_ptr().add(old).cast(), size, &mut n);
            vec.set_len(old + n);
            if validate {
                repair(vec, old);
            }
            Status::napi_ok
        }
    }

    /// Length query, then one exact UTF-8 copy.
    pub unsafe fn utf8_sized(env: napi_env, v: napi_value, dst: &mut String) -> napi_status {
        unsafe {
            let vec = dst.as_mut_vec();
            let old = vec.len();
            let mut units = 0usize;
            let status = sys::napi_get_value_string_utf16(env, v, null_mut(), 0, &mut units);
            if status != Status::napi_ok {
                return status;
            }
            let size = units * 3 + 1;
            vec.reserve(size);
            let mut n = 0;
            sys::napi_get_value_string_utf8(env, v, vec.as_mut_ptr().add(old).cast(), size, &mut n);
            vec.set_len(old + n);
            repair(vec, old);
            Status::napi_ok
        }
    }

    /// UTF-16 into scratch, narrowed by encoding_rs.
    pub unsafe fn utf16_encoding_rs(
        env: napi_env,
        v: napi_value,
        dst: &mut String,
        scratch: &mut Vec<u16>,
    ) -> napi_status {
        unsafe {
            let cap = scratch.capacity();
            let mut n = 0usize;
            let status =
                sys::napi_get_value_string_utf16(env, v, scratch.as_mut_ptr(), cap, &mut n);
            if status != Status::napi_ok {
                return status;
            }
            if cap == 0 || n + 1 >= cap {
                sys::napi_get_value_string_utf16(env, v, null_mut(), 0, &mut n);
                scratch.reserve((n + 1).max(MIN_SCRATCH));
                sys::napi_get_value_string_utf16(env, v, scratch.as_mut_ptr(), n + 1, &mut n);
            }
            push_utf16(dst, std::slice::from_raw_parts(scratch.as_ptr(), n));
            Status::napi_ok
        }
    }

    /// Latin-1 copy, falling back to UTF-8 when a byte is >= 0x80. Wrong for characters above
    /// U+00FF whose low byte is ASCII, which the engine truncates silently.
    pub unsafe fn latin1(env: napi_env, v: napi_value, dst: &mut String) -> napi_status {
        unsafe {
            let vec = dst.as_mut_vec();
            let old = vec.len();
            let spare = vec.capacity() - old;
            let mut n = 0usize;
            let mut done = false;
            if spare >= MIN_SPARE {
                let status = sys::napi_get_value_string_latin1(
                    env,
                    v,
                    vec.as_mut_ptr().add(old).cast(),
                    spare,
                    &mut n,
                );
                if status != Status::napi_ok {
                    return status;
                }
                done = n + 1 < spare;
            }
            if !done {
                let status = sys::napi_get_value_string_utf16(env, v, null_mut(), 0, &mut n);
                if status != Status::napi_ok {
                    return status;
                }
                vec.reserve(n + 1);
                sys::napi_get_value_string_latin1(
                    env,
                    v,
                    vec.as_mut_ptr().add(old).cast(),
                    n + 1,
                    &mut n,
                );
            }
            vec.set_len(old + n);
            if !vec[old..].is_ascii() {
                vec.truncate(old);
                return utf8(env, v, dst, true);
            }
            Status::napi_ok
        }
    }

    /// Only the UTF-8 length query.
    pub unsafe fn utf8_length(env: napi_env, v: napi_value, _dst: &mut String) -> napi_status {
        let mut n = 0usize;
        unsafe { sys::napi_get_value_string_utf8(env, v, null_mut(), 0, &mut n) }
    }

    pub fn push_utf16(dst: &mut String, units: &[u16]) {
        unsafe {
            let vec = dst.as_mut_vec();
            vec.reserve(units.len() * 3);
            let old = vec.len();
            let out = std::slice::from_raw_parts_mut(vec.as_mut_ptr().add(old), units.len() * 3);
            let n = encoding_rs::mem::convert_utf16_to_utf8(units, out);
            vec.set_len(old + n);
        }
    }
}
