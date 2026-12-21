//! Java String -> UTF-8 appended straight onto the document source.

use crate::Handle;
use jni::sys::{JNIEnv as RawEnv, jstring};

pub unsafe fn read(env: *mut RawEnv, s: jstring, h: &mut Handle) {
    unsafe {
        let f = &**env;
        let chars = (f.GetStringLength.unwrap_unchecked())(env, s).max(0) as usize;
        h.scratch16.clear();
        h.scratch16.reserve(chars);
        (f.GetStringRegion.unwrap_unchecked())(env, s, 0, chars as i32, h.scratch16.as_mut_ptr());
        h.scratch16.set_len(chars);
        let Handle { doc, scratch16, .. } = h;
        doc.push_utf16(scratch16);
    }
}
