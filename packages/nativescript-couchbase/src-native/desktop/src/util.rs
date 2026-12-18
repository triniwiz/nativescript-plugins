use std::ffi::c_void;
use std::ptr;

use napi::bindgen_prelude::*;
use napi::sys;

use crate::ffi::*;

pub fn slice(s: &str) -> FLSlice {
    FLSlice { buf: s.as_ptr() as *const c_void, size: s.len() }
}

pub fn opt_slice(s: Option<&str>) -> FLSlice {
    match s {
        Some(s) => slice(s),
        None => FLSlice { buf: ptr::null(), size: 0 },
    }
}

pub const NULL_SLICE: FLSlice = FLSlice { buf: ptr::null(), size: 0 };

pub fn bytes<'a>(s: FLSlice) -> &'a [u8] {
    if s.buf.is_null() || s.size == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(s.buf as *const u8, s.size) }
    }
}

pub fn to_string(s: FLSlice) -> String {
    String::from_utf8_lossy(bytes(s)).into_owned()
}

/// Owns an `FLSliceResult` and releases it on drop.
pub struct SliceResult(pub FLSliceResult);

impl SliceResult {
    pub fn as_bytes(&self) -> &[u8] {
        bytes(FLSlice { buf: self.0.buf, size: self.0.size })
    }

    pub fn is_null(&self) -> bool {
        self.0.buf.is_null()
    }

    pub fn into_string(self) -> String {
        String::from_utf8_lossy(self.as_bytes()).into_owned()
    }
}

impl Drop for SliceResult {
    fn drop(&mut self) {
        if !self.0.buf.is_null() {
            unsafe { _FLBuf_Release(self.0.buf) };
        }
    }
}

/// A UTF-8 buffer handed to JS as a string without an intermediate `String`.
pub enum JsonText {
    Slice(SliceResult),
    Owned(Vec<u8>),
}

impl JsonText {
    fn as_bytes(&self) -> &[u8] {
        match self {
            JsonText::Slice(s) => s.as_bytes(),
            JsonText::Owned(v) => v,
        }
    }
}

impl ToNapiValue for JsonText {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        let b = val.as_bytes();
        let mut out = ptr::null_mut();
        check_status!(
            sys::napi_create_string_utf8(env, b.as_ptr() as *const _, b.len() as isize, &mut out),
            "Failed to create string"
        )?;
        Ok(out)
    }
}

impl TypeName for JsonText {
    fn type_name() -> &'static str {
        "String"
    }

    fn value_type() -> ValueType {
        ValueType::String
    }
}

pub fn domain_name(domain: u8) -> &'static str {
    match domain {
        1 => "CouchbaseLite",
        2 => "POSIX",
        3 => "SQLite",
        4 => "Fleece",
        5 => "Network",
        6 => "WebSocket",
        7 => "MbedTLS",
        _ => "Unknown",
    }
}

pub fn error_message(err: &CBLError) -> String {
    let msg = SliceResult(unsafe { CBLError_Message(err) });
    if msg.is_null() {
        format!("{} error {}", domain_name(err.domain), err.code)
    } else {
        msg.into_string()
    }
}

pub type E = Error<String>;

/// `error.code` is `<domain>.<code>`, e.g. `CouchbaseLite.8` for a conflict.
pub fn cbl_error(err: &CBLError) -> E {
    Error::new(format!("{}.{}", domain_name(err.domain), err.code), error_message(err))
}

pub fn from_napi(e: Error) -> E {
    Error::new(e.status.as_ref().to_string(), e.reason)
}

pub fn invalid(msg: &str) -> E {
    Error::new("InvalidArg".to_string(), msg.to_string())
}

/// Releases a ref-counted CBL object on drop.
pub struct Ref<T>(pub *mut T);

impl<T> Ref<T> {
    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }
}

impl<T> Drop for Ref<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CBL_Release(self.0 as *mut CBLRefCounted) };
        }
    }
}

pub fn retain<T>(p: *mut T) -> *mut T {
    unsafe { CBL_Retain(p as *mut CBLRefCounted) as *mut T }
}

pub fn release<T>(p: *mut T) {
    if !p.is_null() {
        unsafe { CBL_Release(p as *mut CBLRefCounted) };
    }
}

/// An `FLMutableArray` of strings, as returned by the name-listing functions.
pub fn take_string_array(arr: FLMutableArray) -> Vec<String> {
    if arr.is_null() {
        return Vec::new();
    }
    let n = unsafe { FLArray_Count(arr) };
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(to_string(unsafe { FLValue_AsString(FLArray_Get(arr, i)) }));
    }
    unsafe { FLValue_Release(arr as FLValue) };
    out
}

pub struct Doc(pub FLDoc);

impl Doc {
    pub fn from_json(json: &str) -> Result<Doc, String> {
        let mut err = 0;
        let doc = unsafe { FLDoc_FromJSON(slice(json), &mut err) };
        if doc.is_null() {
            return Err(invalid("Invalid JSON"));
        }
        Ok(Doc(doc))
    }

    pub fn root(&self) -> FLValue {
        unsafe { FLDoc_GetRoot(self.0) }
    }
}

impl Drop for Doc {
    fn drop(&mut self) {
        unsafe { FLDoc_Release(self.0) };
    }
}

/// Copied into a new ArrayBuffer: external buffers aren't available on every Node-API host.
pub struct Bytes(pub Vec<u8>);

pub unsafe fn array_buffer(env: sys::napi_env, bytes: &[u8]) -> Result<sys::napi_value> {
    let mut data: *mut c_void = ptr::null_mut();
    let mut value = ptr::null_mut();
    check_status!(
        sys::napi_create_arraybuffer(env, bytes.len(), &mut data, &mut value),
        "Failed to create ArrayBuffer"
    )?;
    if !bytes.is_empty() {
        ptr::copy_nonoverlapping(bytes.as_ptr(), data as *mut u8, bytes.len());
    }
    Ok(value)
}

impl ToNapiValue for Bytes {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        array_buffer(env, &val.0)
    }
}

impl TypeName for Bytes {
    fn type_name() -> &'static str {
        "ArrayBuffer"
    }

    fn value_type() -> ValueType {
        ValueType::Object
    }
}

pub unsafe fn js_error(env: sys::napi_env, err: &CBLError) -> Result<sys::napi_value> {
    let e = cbl_error(err);
    let code = String::to_napi_value(env, e.status)?;
    let msg = String::to_napi_value(env, e.reason)?;
    let mut out = ptr::null_mut();
    check_status!(sys::napi_create_error(env, code, msg, &mut out), "Failed to create Error")?;
    Ok(out)
}

unsafe impl Send for SliceResult {}
