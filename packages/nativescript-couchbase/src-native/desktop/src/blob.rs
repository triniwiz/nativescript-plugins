use std::cell::Cell;
use std::ffi::c_void;
use std::io::Read;
use std::ptr;

use napi::bindgen_prelude::*;

use crate::ffi::*;
use crate::util::*;

/// A blob not yet stored in a database: in-memory content, or a file streamed in when saved.
#[napi(js_name = "NSCBlob")]
pub struct NSCBlob {
    blob: Cell<*mut CBLBlob>,
    path: Option<String>,
    content_type: String,
}

impl NSCBlob {
    pub fn install(&self, db: *mut CBLDatabase) -> Result<JsonText, String> {
        let mut err = CBLError::default();
        if self.blob.get().is_null() {
            let path = self.path.as_deref().ok_or_else(|| invalid("Blob has no content"))?;
            let mut file = std::fs::File::open(path).map_err(|e| invalid(&format!("{path}: {e}")))?;
            let writer = unsafe { CBLBlobWriter_Create(db, &mut err) };
            if writer.is_null() {
                return Err(cbl_error(&err));
            }
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = match file.read(&mut buf) {
                    Ok(n) => n,
                    Err(e) => {
                        unsafe { CBLBlobWriter_Close(writer) };
                        return Err(invalid(&format!("{path}: {e}")));
                    }
                };
                if n == 0 {
                    break;
                }
                if !unsafe { CBLBlobWriter_Write(writer, buf.as_ptr() as *const c_void, n, &mut err) } {
                    unsafe { CBLBlobWriter_Close(writer) };
                    return Err(cbl_error(&err));
                }
            }
            let blob = unsafe { CBLBlob_CreateWithStream(slice(&self.content_type), writer) };
            if blob.is_null() {
                return Err(invalid("Failed to create the blob"));
            }
            self.blob.set(blob);
        }
        if !unsafe { CBLDatabase_SaveBlob(db, self.blob.get(), &mut err) } {
            return Err(cbl_error(&err));
        }
        Ok(JsonText::Slice(SliceResult(unsafe { CBLBlob_CreateJSON(self.blob.get()) })))
    }
}

#[napi]
impl NSCBlob {
    #[napi(factory)]
    pub fn from_data(content_type: String, data: Uint8Array) -> Result<Self, String> {
        let blob = unsafe {
            CBLBlob_CreateWithData(
                slice(&content_type),
                FLSlice { buf: data.as_ptr() as *const c_void, size: data.len() },
            )
        };
        if blob.is_null() {
            return Err(invalid("Failed to create the blob"));
        }
        Ok(Self { blob: Cell::new(blob), path: None, content_type })
    }

    #[napi(factory)]
    pub fn from_file(content_type: String, path: String) -> Result<Self, String> {
        match std::fs::metadata(&path) {
            Ok(m) if m.is_file() => Ok(Self { blob: Cell::new(ptr::null_mut()), path: Some(path), content_type }),
            _ => Err(invalid(&format!("{path}: no such file"))),
        }
    }

    #[napi(getter)]
    pub fn content_type(&self) -> String {
        self.content_type.clone()
    }

    #[napi(getter)]
    pub fn length(&self) -> f64 {
        let blob = self.blob.get();
        if !blob.is_null() {
            return unsafe { CBLBlob_Length(blob) as f64 };
        }
        self.path.as_deref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len() as f64).unwrap_or(0.0)
    }

    /// The blob's metadata as JSON; null for a file blob that hasn't been saved yet.
    #[napi]
    pub fn properties(&self) -> Option<JsonText> {
        let blob = self.blob.get();
        if blob.is_null() {
            return None;
        }
        Some(JsonText::Slice(SliceResult(unsafe { CBLBlob_CreateJSON(blob) })))
    }

    #[napi]
    pub fn content(&self) -> Result<Bytes, String> {
        let blob = self.blob.get();
        if blob.is_null() {
            let path = self.path.as_deref().unwrap_or_default();
            return std::fs::read(path).map(Bytes).map_err(|e| invalid(&format!("{path}: {e}")));
        }
        let mut err = CBLError::default();
        let content = SliceResult(unsafe { CBLBlob_Content(blob, &mut err) });
        if content.is_null() && err.code != 0 {
            return Err(cbl_error(&err));
        }
        Ok(Bytes(content.as_bytes().to_vec()))
    }
}

impl Drop for NSCBlob {
    fn drop(&mut self) {
        release(self.blob.get());
    }
}

fn get_blob(db: *mut CBLDatabase, properties: &str) -> Result<Option<Ref<CBLBlob>>, String> {
    let doc = Doc::from_json(properties)?;
    let dict = unsafe { FLValue_AsDict(doc.root()) };
    if dict.is_null() {
        return Err(invalid("Blob properties must be an object"));
    }
    let mut err = CBLError::default();
    let blob = unsafe { CBLDatabase_GetBlob(db, dict, &mut err) } as *mut CBLBlob;
    if blob.is_null() {
        if err.code != 0 && !(err.domain == kCBLDomain && err.code == kCBLErrorNotFound) {
            return Err(cbl_error(&err));
        }
        return Ok(None);
    }
    Ok(Some(Ref(blob)))
}

pub fn blob_content(db: *mut CBLDatabase, properties: &str) -> Result<Option<Bytes>, String> {
    let Some(blob) = get_blob(db, properties)? else {
        return Ok(None);
    };
    let mut err = CBLError::default();
    let content = SliceResult(unsafe { CBLBlob_Content(blob.0, &mut err) });
    if content.is_null() && err.code != 0 {
        return Err(cbl_error(&err));
    }
    Ok(Some(Bytes(content.as_bytes().to_vec())))
}

#[napi(js_name = "NSCBlobReader")]
pub struct NSCBlobReader {
    blob: Option<Ref<CBLBlob>>,
    stream: *mut CBLBlobReadStream,
}

impl NSCBlobReader {
    pub fn open(db: *mut CBLDatabase, properties: &str) -> Result<Option<Self>, String> {
        let Some(blob) = get_blob(db, properties)? else {
            return Ok(None);
        };
        let mut err = CBLError::default();
        let stream = unsafe { CBLBlob_OpenContentStream(blob.0, &mut err) };
        if stream.is_null() {
            return Err(cbl_error(&err));
        }
        Ok(Some(Self { blob: Some(blob), stream }))
    }
}

#[napi]
impl NSCBlobReader {
    /// Up to `maxLength` bytes, or null at the end of the stream.
    #[napi]
    pub fn read(&mut self, max_length: Option<u32>) -> Result<Option<Bytes>, String> {
        if self.stream.is_null() {
            return Ok(None);
        }
        let mut buf = vec![0u8; max_length.unwrap_or(64 * 1024).max(1) as usize];
        let mut err = CBLError::default();
        let n = unsafe { CBLBlobReader_Read(self.stream, buf.as_mut_ptr() as *mut c_void, buf.len(), &mut err) };
        if n < 0 {
            return Err(cbl_error(&err));
        }
        if n == 0 {
            self.close();
            return Ok(None);
        }
        buf.truncate(n as usize);
        Ok(Some(Bytes(buf)))
    }

    #[napi]
    pub fn close(&mut self) {
        if !self.stream.is_null() {
            unsafe { CBLBlobReader_Close(self.stream) };
            self.stream = ptr::null_mut();
        }
        self.blob = None;
    }
}

impl Drop for NSCBlobReader {
    fn drop(&mut self) {
        self.close();
    }
}
