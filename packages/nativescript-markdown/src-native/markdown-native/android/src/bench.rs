//! Natives used only by the benchmark app.

use markdown_core::text::push_utf16;
use crate::{Handle, handle, method};
use jni::JNIEnv;
use jni::objects::JString;
use jni::sys::{JNIEnv as RawEnv, jboolean, jclass, jint, jlong, jstring};
use markdown_core::{Document, Options};
use std::ffi::{c_char, c_void};

const CLASS: &str = "io/github/triniwiz/plugins/markdown/bench/NativeBench";

/// Modified UTF-8 straight into the source; surrogate pairs and NULs are repaired in place.
pub unsafe fn read_utf8_region(env: *mut RawEnv, s: jstring, h: &mut Handle) {
    unsafe {
        let f = &**env;
        let chars = (f.GetStringLength.unwrap_unchecked())(env, s);
        let bytes = (f.GetStringUTFLength.unwrap_unchecked())(env, s).max(0) as usize;
        let v = h.doc.source_mut().as_mut_vec();
        let old = v.len();
        v.reserve(bytes + 1);
        (f.GetStringUTFRegion.unwrap_unchecked())(
            env,
            s,
            0,
            chars,
            v.as_mut_ptr().add(old) as *mut c_char,
        );
        v.set_len(old + bytes);
        if std::str::from_utf8(&v[old..]).is_err() {
            let n = fix_modified_utf8(&mut v[old..]);
            v.truncate(old + n);
        }
    }
}

pub unsafe fn read_critical(env: *mut RawEnv, s: jstring, h: &mut Handle) {
    unsafe {
        let f = &**env;
        let chars = (f.GetStringLength.unwrap_unchecked())(env, s).max(0) as usize;
        let p = (f.GetStringCritical.unwrap_unchecked())(env, s, std::ptr::null_mut());
        if p.is_null() {
            return;
        }
        push_utf16(h.doc.source_mut(), std::slice::from_raw_parts(p, chars));
        (f.ReleaseStringCritical.unwrap_unchecked())(env, s, p);
    }
}

/// Mason's `get_string_lossy`, for comparison.
pub unsafe fn read_mason(env: *mut RawEnv, s: jstring, h: &mut Handle) {
    unsafe {
        let env = JNIEnv::from_raw(env).unwrap_unchecked();
        let value = JString::from_raw(s);
        let raw = env.get_raw();
        let functions = &**raw;
        let chars = (functions.GetStringLength.unwrap_unchecked())(raw, value.as_raw());
        let bytes =
            (functions.GetStringUTFLength.unwrap_unchecked())(raw, value.as_raw()).max(0) as usize;
        let mut buf = smallvec::SmallVec::<[u8; 256]>::with_capacity(bytes + 1);
        (functions.GetStringUTFRegion.unwrap_unchecked())(
            raw,
            value.as_raw(),
            0,
            chars,
            buf.as_mut_ptr() as *mut c_char,
        );
        buf.set_len(bytes);
        if let Ok(text) = std::str::from_utf8(&buf) {
            h.doc.source_mut().push_str(text);
        } else {
            buf.push(0);
            let cstr = jni::strings::JNIStr::from_ptr(buf.as_ptr() as *const c_char);
            h.doc
                .source_mut()
                .push_str(&String::from(std::borrow::Cow::<str>::from(cstr)));
        }
    }
}

/// Rewrites modified UTF-8 (CESU-8 surrogates, C0 80 NUL) to UTF-8 in place; returns the new length.
pub fn fix_modified_utf8(b: &mut [u8]) -> usize {
    let (mut r, mut w) = (0, 0);
    let n = b.len();
    while r < n {
        let c = b[r];
        if c == 0xC0 && r + 1 < n && b[r + 1] == 0x80 {
            b[w] = 0;
            r += 2;
            w += 1;
        } else if c == 0xED && r + 2 < n && (0xA0..=0xBF).contains(&b[r + 1]) {
            let hi = decode3(&b[r..r + 3]);
            if (0xD800..0xDC00).contains(&hi)
                && r + 5 < n
                && b[r + 3] == 0xED
                && (0xB0..=0xBF).contains(&b[r + 4])
            {
                let lo = decode3(&b[r + 3..r + 6]);
                let cp = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                b[w] = 0xF0 | (cp >> 18) as u8;
                b[w + 1] = 0x80 | ((cp >> 12) & 0x3F) as u8;
                b[w + 2] = 0x80 | ((cp >> 6) & 0x3F) as u8;
                b[w + 3] = 0x80 | (cp & 0x3F) as u8;
                r += 6;
                w += 4;
            } else {
                b[w..w + 3].copy_from_slice(&[0xEF, 0xBF, 0xBD]);
                r += 3;
                w += 3;
            }
        } else {
            b[w] = c;
            r += 1;
            w += 1;
        }
    }
    w
}

#[inline]
fn decode3(b: &[u8]) -> u32 {
    ((b[0] as u32 & 0x0F) << 12) | ((b[1] as u32 & 0x3F) << 6) | (b[2] as u32 & 0x3F)
}

appender!(append_utf8, read_utf8_region);
appender!(append_critical, read_critical);
appender!(append_mason, read_mason);

extern "system" fn noop(_doc: jlong) {}

extern "system" fn noop_normal(_env: *mut RawEnv, _class: jclass, _doc: jlong) {}

extern "system" fn noop_string(_env: *mut RawEnv, _class: jclass, _doc: jlong, _s: jstring) {}

extern "system" fn corpus(
    env: *mut RawEnv,
    _class: jclass,
    seed: jlong,
    bytes: jint,
    kind: jint,
) -> jstring {
    let text = match kind {
        1 => {
            let mut s = String::from("Here you go:\n\n```rust\n");
            while s.len() < bytes as usize {
                s.push_str("    let value = compute(&input, 42).expect(\"ok\");\n");
            }
            s.push_str("```\n");
            s
        }
        2 => {
            let mut s = String::new();
            while s.len() < bytes as usize {
                s.push_str("Great question 🚀✅ — here's the plan 💡: ship it 🔥👍 ");
            }
            s
        }
        _ => markdown_core::corpus::generate(seed as u64, bytes.max(0) as usize),
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let f = &**env;
        (f.NewString.unwrap_unchecked())(env, units.as_ptr(), units.len() as jint)
    }
}

extern "system" fn bench_stream(
    env: *mut RawEnv,
    _class: jclass,
    seed: jlong,
    bytes: jint,
    incremental: jboolean,
) -> jstring {
    let text = markdown_core::corpus::generate(seed as u64, bytes.max(0) as usize);
    let toks = markdown_core::corpus::tokens(&text, 11);
    let mut d = Document::new(Options {
        incremental: incremental != 0,
        ..Options::default()
    });
    let mut times: Vec<u64> = Vec::with_capacity(toks.len());
    let start = std::time::Instant::now();
    for (i, t) in toks.iter().enumerate() {
        let a = std::time::Instant::now();
        d.append(t);
        times.push(a.elapsed().as_nanos() as u64);
        if i % 4 == 3 {
            let n = d.len();
            d.set_window(n.saturating_sub(40), usize::MAX);
            d.flush();
        }
    }
    let total = start.elapsed();
    times.sort_unstable();
    let p = |q: f64| times[((times.len() - 1) as f64 * q) as usize] as f64 / 1000.0;
    let line = format!(
        "native-only stream: append p50 {:.1}µs p99 {:.1}µs max {:.1}µs, total {:.0} ms, {} blocks",
        p(0.5),
        p(0.99),
        p(1.0),
        total.as_secs_f64() * 1000.0,
        d.len()
    );
    let units: Vec<u16> = line.encode_utf16().collect();
    unsafe { ((**env).NewString.unwrap_unchecked())(env, units.as_ptr(), units.len() as jint) }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
extern "system" fn bench_cores(env: *mut RawEnv, _class: jclass) -> jstring {
    fn per<F: FnMut() -> usize>(n: u32, mut f: F) -> (f64, usize) {
        let t = std::time::Instant::now();
        let mut v = 0;
        for _ in 0..n {
            v = std::hint::black_box(f());
        }
        (t.elapsed().as_nanos() as f64 / n as f64 / 1000.0, v)
    }
    let std_ap = per(2000, || {
        std::thread::available_parallelism().map_or(0, |n| n.get())
    });
    let onln = per(2000, || unsafe {
        libc::sysconf(libc::_SC_NPROCESSORS_ONLN) as usize
    });
    let conf = per(2000, || unsafe {
        libc::sysconf(libc::_SC_NPROCESSORS_CONF) as usize
    });
    let affinity = per(2000, || unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        if libc::sched_getaffinity(0, size_of::<libc::cpu_set_t>(), &mut set) == 0 {
            libc::CPU_COUNT(&set) as usize
        } else {
            0
        }
    });
    let line = format!(
        "std available_parallelism {:7.2} µs -> {}\nsysconf(NPROCESSORS_ONLN) {:7.2} µs -> {}\nsysconf(NPROCESSORS_CONF) {:7.2} µs -> {}\nsched_getaffinity         {:7.2} µs -> {}",
        std_ap.0, std_ap.1, onln.0, onln.1, conf.0, conf.1, affinity.0, affinity.1
    );
    let units: Vec<u16> = line.encode_utf16().collect();
    unsafe { ((**env).NewString.unwrap_unchecked())(env, units.as_ptr(), units.len() as jint) }
}

pub fn register(env: &mut JNIEnv, modern: bool) {
    let bang = |s: &str| {
        if modern {
            s.to_string()
        } else {
            format!("!{s}")
        }
    };
    let methods = [
        method(
            "nativeNoop",
            &bang("(J)V"),
            if modern {
                noop as *mut c_void
            } else {
                noop_normal as *mut c_void
            },
        ),
        method(
            "nativeNoopString",
            &bang("(JLjava/lang/String;)V"),
            noop_string as *mut c_void,
        ),
        method(
            "nativeAppendUtf8",
            &bang("(JLjava/lang/String;Z)V"),
            append_utf8 as *mut c_void,
        ),
        method(
            "nativeAppendCritical",
            &bang("(JLjava/lang/String;Z)V"),
            append_critical as *mut c_void,
        ),
        method(
            "nativeAppendMason",
            &bang("(JLjava/lang/String;Z)V"),
            append_mason as *mut c_void,
        ),
        method(
            "nativeCorpus",
            &bang("(JII)Ljava/lang/String;"),
            corpus as *mut c_void,
        ),
        #[cfg(any(target_os = "android", target_os = "linux"))]
        method(
            "nativeBenchCores",
            &bang("()Ljava/lang/String;"),
            bench_cores as *mut c_void,
        ),
        method(
            "nativeBenchStream",
            &bang("(JIZ)Ljava/lang/String;"),
            bench_stream as *mut c_void,
        ),
    ];
    if let Ok(class) = env.find_class(CLASS)
        && let Err(e) = env.register_native_methods(&class, &methods)
    {
        log::error!("markdown: bench RegisterNatives failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::fix_modified_utf8;

    fn cesu8(s: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for u in s.encode_utf16() {
            if u == 0 {
                out.extend_from_slice(&[0xC0, 0x80]);
            } else if u < 0x80 {
                out.push(u as u8);
            } else if u < 0x800 {
                out.extend_from_slice(&[0xC0 | (u >> 6) as u8, 0x80 | (u & 0x3F) as u8]);
            } else {
                out.extend_from_slice(&[
                    0xE0 | (u >> 12) as u8,
                    0x80 | ((u >> 6) & 0x3F) as u8,
                    0x80 | (u & 0x3F) as u8,
                ]);
            }
        }
        out
    }

    #[test]
    fn repairs_surrogates_and_nul() {
        for s in [
            "plain",
            "emoji 🚀✅ mix é ü 中文",
            "nul\0inside",
            "🙂",
            "a🙂b🙂",
        ] {
            let mut b = cesu8(s);
            let n = fix_modified_utf8(&mut b);
            assert_eq!(std::str::from_utf8(&b[..n]).unwrap(), s);
        }
    }

    #[test]
    fn lone_surrogate_becomes_replacement() {
        let mut b = vec![b'a', 0xED, 0xA0, 0x80, b'b'];
        let n = fix_modified_utf8(&mut b);
        assert_eq!(std::str::from_utf8(&b[..n]).unwrap(), "a\u{FFFD}b");
    }
}
