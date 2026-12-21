use jni::sys::{
    JNI_VERSION_1_6, JNIEnv as RawEnv, jboolean, jclass, jint, jlong, jobject, jstring,
};
use jni::{JNIEnv, JavaVM, NativeMethod};
use markdown_core::{Document, Extensions, Options, TextEncoding};
use std::ffi::c_void;

mod compose;
mod strings;

const CLASS: &str = "io/github/triniwiz/plugins/markdown/NativeMarkdown";
const ANDROID_O: i32 = 26;

pub(crate) struct Handle {
    pub doc: Document,
    out: Vec<u8>,
    generation: u32,
    pub scratch16: Vec<u16>,
    staging: Vec<u8>,
}

#[inline]
pub(crate) fn handle<'a>(ptr: jlong) -> &'a mut Handle {
    unsafe { &mut *(ptr as *mut Handle) }
}

macro_rules! critical {
    ($name:ident, $normal:ident, ($($a:ident : $t:ty),*) $(-> $r:ty)? $body:block) => {
        extern "system" fn $name($($a: $t),*) $(-> $r)? $body
        extern "system" fn $normal(_env: *mut RawEnv, _class: jclass, $($a: $t),*) $(-> $r)? {
            $name($($a),*)
        }
    };
}

critical!(create, create_normal, (extensions: jint, flags: jint) -> jlong {
    let opts = Options {
        extensions: if extensions < 0 { Extensions::default() } else { Extensions(extensions as u32) },
        repair: flags & 1 == 0,
        encoding: if flags & 2 == 0 { TextEncoding::Utf16 } else { TextEncoding::Utf8 },
        threads: if flags & 4 != 0 { 1 } else { 0 },
        incremental: true,
    };
    let h = Box::new(Handle {
        doc: Document::new(opts),
        out: Vec::with_capacity(64 * 1024),
        generation: 1,
        scratch16: Vec::new(),
        staging: Vec::new(),
    });
    Box::into_raw(h) as jlong
});

critical!(destroy, destroy_normal, (doc: jlong) {
    if doc != 0 {
        drop(unsafe { Box::from_raw(doc as *mut Handle) });
    }
});

critical!(finish, finish_normal, (doc: jlong) {
    handle(doc).doc.finish();
});

critical!(commit, commit_normal, (doc: jlong) {
    handle(doc).doc.commit();
});

critical!(clear, clear_normal, (doc: jlong) {
    handle(doc).doc.set_text("", false);
});

critical!(set_window, set_window_normal, (doc: jlong, first: jint, last: jint) {
    let last = if last < 0 { usize::MAX } else { last as usize };
    handle(doc).doc.set_window(first.max(0) as usize, last);
});

critical!(length, length_normal, (doc: jlong) -> jint {
    handle(doc).doc.len() as jint
});

// Returns generation << 32 | len; a new generation means the reader must fetch nativeBuffer again.
critical!(flush, flush_normal, (doc: jlong) -> jlong {
    let h = handle(doc);
    let bytes = h.doc.flush();
    if bytes.len() > h.out.capacity() {
        h.out = Vec::with_capacity(bytes.len().next_power_of_two());
        h.generation = h.generation.wrapping_add(1);
    }
    h.out.clear();
    h.out.extend_from_slice(bytes);
    ((h.generation as i64) << 32) | h.out.len() as i64
});

critical!(commit_staged, commit_staged_normal, (doc: jlong, len: jint, commit: jboolean) {
    let h = handle(doc);
    let bytes = &h.staging[..len.max(0) as usize];
    match std::str::from_utf8(bytes) {
        Ok(s) => h.doc.source_mut().push_str(s),
        Err(_) => h.doc.source_mut().push_str(&String::from_utf8_lossy(bytes)),
    }
    if commit != 0 {
        h.doc.commit();
    }
});

extern "system" fn buffer(mut env: JNIEnv, _class: jclass, doc: jlong) -> jobject {
    let h = handle(doc);
    match unsafe { env.new_direct_byte_buffer(h.out.as_mut_ptr(), h.out.capacity()) } {
        Ok(b) => b.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

extern "system" fn staging(mut env: JNIEnv, _class: jclass, doc: jlong, min: jint) -> jobject {
    let h = handle(doc);
    let min = min.max(0) as usize;
    if h.staging.len() < min {
        h.staging = vec![0; min.next_power_of_two()];
    }
    match unsafe { env.new_direct_byte_buffer(h.staging.as_mut_ptr(), h.staging.len()) } {
        Ok(b) => b.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

#[macro_export]
macro_rules! appender {
    ($name:ident, $read:path) => {
        extern "system" fn $name(
            env: *mut RawEnv,
            _class: jclass,
            doc: jlong,
            s: jstring,
            commit: jboolean,
        ) {
            if s.is_null() {
                return;
            }
            let h = handle(doc);
            unsafe { $read(env, s, h) };
            if commit != 0 {
                h.doc.commit();
            }
        }
    };
}

appender!(append, strings::read);

#[cfg(feature = "bench")]
mod bench;

extern "system" fn set_text(
    env: *mut RawEnv,
    _class: jclass,
    doc: jlong,
    s: jstring,
    finished: jboolean,
) {
    let h = handle(doc);
    h.doc.source_mut().clear();
    if !s.is_null() {
        unsafe { strings::read(env, s, h) };
    }
    h.doc.reparse(finished != 0);
}

extern "system" fn math(
    env: *mut jni::sys::JNIEnv,
    _class: jclass,
    tex: jni::sys::jstring,
    display: jni::sys::jboolean,
) -> jni::sys::jbyteArray {
    if tex.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let f = &**env;
        let n = (f.GetStringLength.unwrap_unchecked())(env, tex).max(0) as usize;
        let mut units = vec![0u16; n];
        (f.GetStringRegion.unwrap_unchecked())(env, tex, 0, n as i32, units.as_mut_ptr());
        let Some(b) = markdown_core::math::render(&String::from_utf16_lossy(&units), display != 0)
        else {
            return std::ptr::null_mut();
        };
        let arr = (f.NewByteArray.unwrap_unchecked())(env, b.len() as i32);
        if !arr.is_null() {
            (f.SetByteArrayRegion.unwrap_unchecked())(env, arr, 0, b.len() as i32, b.as_ptr().cast());
        }
        arr
    }
}

pub(crate) fn method(name: &str, sig: &str, ptr: *mut c_void) -> NativeMethod {
    NativeMethod {
        name: name.into(),
        sig: sig.into(),
        fn_ptr: ptr,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn JNI_OnLoad(vm: JavaVM, _reserved: *mut c_void) -> jint {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    let Ok(mut env) = vm.get_env() else {
        return JNI_VERSION_1_6;
    };
    let sdk = env
        .find_class("android/os/Build$VERSION")
        .and_then(|c| env.get_static_field(c, "SDK_INT", "I"))
        .and_then(|v| v.i())
        .unwrap_or(0);
    let modern = sdk >= ANDROID_O;
    let bang = |s: &str| {
        if modern {
            s.to_string()
        } else {
            format!("!{s}")
        }
    };

    macro_rules! crit {
        ($name:literal, $sig:literal, $f:ident, $n:ident) => {
            method(
                $name,
                &bang($sig),
                if modern {
                    $f as *mut c_void
                } else {
                    $n as *mut c_void
                },
            )
        };
    }
    macro_rules! fast {
        ($name:literal, $sig:literal, $f:ident) => {
            method($name, &bang($sig), $f as *mut c_void)
        };
    }

    let methods = [
        crit!("nativeCreate", "(II)J", create, create_normal),
        crit!("nativeDestroy", "(J)V", destroy, destroy_normal),
        crit!("nativeFinish", "(J)V", finish, finish_normal),
        crit!("nativeCommit", "(J)V", commit, commit_normal),
        crit!("nativeClear", "(J)V", clear, clear_normal),
        crit!("nativeSetWindow", "(JII)V", set_window, set_window_normal),
        crit!("nativeLength", "(J)I", length, length_normal),
        crit!("nativeFlush", "(J)J", flush, flush_normal),
        crit!(
            "nativeCommitStaged",
            "(JIZ)V",
            commit_staged,
            commit_staged_normal
        ),
        fast!("nativeBuffer", "(J)Ljava/nio/ByteBuffer;", buffer),
        fast!("nativeStaging", "(JI)Ljava/nio/ByteBuffer;", staging),
        fast!("nativeAppend", "(JLjava/lang/String;Z)V", append),
        fast!("nativeSetText", "(JLjava/lang/String;Z)V", set_text),
        fast!("nativeMath", "(Ljava/lang/String;Z)[B", math),
    ];
    if let Ok(class) = env.find_class(CLASS)
        && let Err(e) = env.register_native_methods(&class, &methods)
    {
        log::error!("markdown: RegisterNatives failed: {e}");
    }
    if let Ok(class) = env.find_class(compose::CLASS)
        && let Err(e) = env.register_native_methods(&class, &compose::methods())
    {
        log::error!("markdown: RegisterNatives for the composer failed: {e}");
    }
    #[cfg(feature = "bench")]
    bench::register(&mut env, modern);
    JNI_VERSION_1_6
}
