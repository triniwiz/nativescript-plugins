use std::ffi::c_void;
use std::sync::Arc;

use napi::bindgen_prelude::*;

use crate::blob::{blob_content, NSCBlob, NSCBlobReader};
use crate::ffi::*;
use crate::listener::{self, emit, tsfn, NSCListenerToken, Tsfn};
use crate::util::*;

const LAST_WRITE_WINS: u8 = 0;
const FAIL_ON_CONFLICT: u8 = 1;

#[napi(js_name = "NSCCollection")]
pub struct NSCCollection {
    pub(crate) c: *mut CBLCollection,
    pub(crate) owner: usize,
}

impl NSCCollection {
    pub fn from_owned(c: *mut CBLCollection, db: *mut CBLDatabase) -> Self {
        Self { c, owner: db as usize }
    }

    pub fn database(&self) -> *mut CBLDatabase {
        unsafe { CBLCollection_Database(self.c) }
    }

    fn check(&self, ok: bool, err: &CBLError) -> Result<(), String> {
        if ok {
            Ok(())
        } else {
            Err(cbl_error(err))
        }
    }
}

struct CollectionSink(Tsfn<Vec<String>>);
struct DocumentSink(Tsfn<String>);

unsafe extern "C" fn on_collection_change(context: *mut c_void, change: *const CBLCollectionChange) {
    let change = &*change;
    listener::lookup::<CollectionSink>(context, |sink| {
        let ids = if change.docIDs.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(change.docIDs, change.numDocs as usize).iter().map(|s| to_string(*s)).collect()
        };
        emit(&sink.0, ids);
    });
}

unsafe extern "C" fn on_document_change(context: *mut c_void, change: *const CBLDocumentChange) {
    let change = &*change;
    listener::lookup::<DocumentSink>(context, |sink| emit(&sink.0, to_string(change.docID)));
}

#[napi]
impl NSCCollection {
    #[napi(getter)]
    pub fn name(&self) -> String {
        to_string(unsafe { CBLCollection_Name(self.c) })
    }

    #[napi(getter)]
    pub fn scope_name(&self) -> String {
        let scope = Ref(unsafe { CBLCollection_Scope(self.c) });
        if scope.is_null() {
            return String::new();
        }
        to_string(unsafe { CBLScope_Name(scope.0) })
    }

    #[napi(getter)]
    pub fn count(&self) -> f64 {
        unsafe { CBLCollection_Count(self.c) as f64 }
    }

    /// `<revisionID>\n<properties JSON>`, or null when there's no such document.
    #[napi]
    pub fn get_document(&self, id: String) -> Result<Option<JsonText>, String> {
        let mut err = CBLError::default();
        let doc = Ref(unsafe { CBLCollection_GetDocument(self.c, slice(&id), &mut err) as *mut CBLDocument });
        if doc.is_null() {
            if err.code != 0 && !(err.domain == kCBLDomain && err.code == kCBLErrorNotFound) {
                return Err(cbl_error(&err));
            }
            return Ok(None);
        }
        let rev = bytes(unsafe { CBLDocument_RevisionID(doc.0) });
        let props = SliceResult(unsafe { CBLDocument_CreateJSON(doc.0) });
        let props = props.as_bytes();
        let mut out = Vec::with_capacity(props.len() + rev.len() + 3);
        out.extend_from_slice(rev);
        out.push(b'\n');
        if props.is_empty() {
            out.extend_from_slice(b"{}");
        } else {
            out.extend_from_slice(props);
        }
        Ok(Some(JsonText::Owned(out)))
    }

    /// Saves `json` as the document's properties. `revisionID` is the revision the caller's copy
    /// derives from (null for a new document); with FailOnConflict a different current revision is
    /// a conflict. Returns the new revision ID, or null on conflict.
    #[napi]
    pub fn save(
        &self,
        id: String,
        json: String,
        concurrency: u32,
        revision_id: Option<String>,
    ) -> Result<Option<String>, String> {
        let mut err = CBLError::default();
        let cc = if concurrency == FAIL_ON_CONFLICT as u32 { FAIL_ON_CONFLICT } else { LAST_WRITE_WINS };
        let doc = match revision_id.as_deref() {
            None if cc == LAST_WRITE_WINS => Ref(unsafe { CBLDocument_CreateWithID(slice(&id)) }),
            _ => {
                let existing = Ref(unsafe { CBLCollection_GetMutableDocument(self.c, slice(&id), &mut err) });
                if existing.is_null() {
                    if err.code != 0 && !(err.domain == kCBLDomain && err.code == kCBLErrorNotFound) {
                        return Err(cbl_error(&err));
                    }
                    if cc == FAIL_ON_CONFLICT && revision_id.is_some() {
                        return Ok(None);
                    }
                    Ref(unsafe { CBLDocument_CreateWithID(slice(&id)) })
                } else {
                    if cc == FAIL_ON_CONFLICT {
                        let current = bytes(unsafe { CBLDocument_RevisionID(existing.0) });
                        if revision_id.as_deref().map(str::as_bytes) != Some(current) {
                            return Ok(None);
                        }
                    }
                    existing
                }
            }
        };
        if doc.is_null() {
            return Err(invalid("Invalid document ID"));
        }
        err = CBLError::default();
        if !unsafe { CBLDocument_SetJSON(doc.0, slice(&json), &mut err) } {
            return Err(cbl_error(&err));
        }
        if !unsafe { CBLCollection_SaveDocumentWithConcurrencyControl(self.c, doc.0, cc, &mut err) } {
            if err.domain == kCBLDomain && err.code == kCBLErrorConflict {
                return Ok(None);
            }
            return Err(cbl_error(&err));
        }
        Ok(Some(to_string(unsafe { CBLDocument_RevisionID(doc.0) })))
    }

    /// False on a FailOnConflict conflict.
    #[napi]
    pub fn delete(&self, id: String, concurrency: u32, revision_id: Option<String>) -> Result<bool, String> {
        let mut err = CBLError::default();
        let doc = Ref(unsafe { CBLCollection_GetDocument(self.c, slice(&id), &mut err) as *mut CBLDocument });
        if doc.is_null() {
            if err.code == 0 {
                err.domain = kCBLDomain;
                err.code = kCBLErrorNotFound;
            }
            return Err(cbl_error(&err));
        }
        let cc = if concurrency == FAIL_ON_CONFLICT as u32 { FAIL_ON_CONFLICT } else { LAST_WRITE_WINS };
        if cc == FAIL_ON_CONFLICT {
            let current = bytes(unsafe { CBLDocument_RevisionID(doc.0) });
            if revision_id.as_deref().map(str::as_bytes) != Some(current) {
                return Ok(false);
            }
        }
        if unsafe { CBLCollection_DeleteDocumentWithConcurrencyControl(self.c, doc.0, cc, &mut err) } {
            Ok(true)
        } else if err.domain == kCBLDomain && err.code == kCBLErrorConflict {
            Ok(false)
        } else {
            Err(cbl_error(&err))
        }
    }

    #[napi]
    pub fn purge(&self, id: String) -> Result<(), String> {
        let mut err = CBLError::default();
        let ok = unsafe { CBLCollection_PurgeDocumentByID(self.c, slice(&id), &mut err) };
        self.check(ok, &err)
    }

    /// Milliseconds since the epoch, or null.
    #[napi]
    pub fn get_document_expiration(&self, id: String) -> Result<Option<f64>, String> {
        let mut err = CBLError::default();
        let ts = unsafe { CBLCollection_GetDocumentExpiration(self.c, slice(&id), &mut err) };
        if ts < 0 || (ts == 0 && err.code != 0) {
            return Err(cbl_error(&err));
        }
        Ok(if ts == 0 { None } else { Some(ts as f64) })
    }

    #[napi]
    pub fn set_document_expiration(&self, id: String, expiration: Option<f64>) -> Result<(), String> {
        let mut err = CBLError::default();
        let ts = expiration.map(|ms| ms as i64).unwrap_or(0);
        let ok = unsafe { CBLCollection_SetDocumentExpiration(self.c, slice(&id), ts, &mut err) };
        self.check(ok, &err)
    }

    /// `expressions`: comma separated SQL++ expressions.
    #[napi]
    pub fn create_value_index(&self, name: String, expressions: String) -> Result<(), String> {
        let mut err = CBLError::default();
        let config = CBLValueIndexConfiguration {
            expressionLanguage: kCBLN1QLLanguage,
            expressions: slice(&expressions),
            where_: NULL_SLICE,
        };
        let ok = unsafe { CBLCollection_CreateValueIndex(self.c, slice(&name), config, &mut err) };
        self.check(ok, &err)
    }

    #[napi]
    pub fn create_full_text_index(
        &self,
        name: String,
        expressions: String,
        ignore_accents: bool,
        language: Option<String>,
    ) -> Result<(), String> {
        let mut err = CBLError::default();
        let config = CBLFullTextIndexConfiguration {
            expressionLanguage: kCBLN1QLLanguage,
            expressions: slice(&expressions),
            ignoreAccents: ignore_accents,
            language: opt_slice(language.as_deref()),
            where_: NULL_SLICE,
        };
        let ok = unsafe { CBLCollection_CreateFullTextIndex(self.c, slice(&name), config, &mut err) };
        self.check(ok, &err)
    }

    #[napi]
    pub fn delete_index(&self, name: String) -> Result<(), String> {
        let mut err = CBLError::default();
        let ok = unsafe { CBLCollection_DeleteIndex(self.c, slice(&name), &mut err) };
        self.check(ok, &err)
    }

    #[napi]
    pub fn index_names(&self) -> Result<Vec<String>, String> {
        let mut err = CBLError::default();
        let arr = unsafe { CBLCollection_GetIndexNames(self.c, &mut err) };
        if arr.is_null() && err.code != 0 {
            return Err(cbl_error(&err));
        }
        Ok(take_string_array(arr))
    }

    /// `callback(documentIDs)` on the JS thread.
    #[napi(ts_args_type = "callback: (documentIDs: string[]) => void")]
    pub fn add_change_listener(
        &self,
        callback: Function<'_, Vec<String>, Unknown<'static>>,
    ) -> Result<NSCListenerToken, String> {
        let sink = CollectionSink(tsfn(callback).map_err(from_napi)?);
        let id = listener::register(self.owner, Arc::new(sink));
        let token = unsafe { CBLCollection_AddChangeListener(self.c, on_collection_change, id as *mut c_void) };
        listener::set_token(id, token);
        Ok(NSCListenerToken::new(id))
    }

    /// `callback(documentID)` on the JS thread.
    #[napi(ts_args_type = "id: string, callback: (documentID: string) => void")]
    pub fn add_document_change_listener(
        &self,
        id: String,
        callback: Function<'_, String, Unknown<'static>>,
    ) -> Result<NSCListenerToken, String> {
        let sink = DocumentSink(tsfn(callback).map_err(from_napi)?);
        let lid = listener::register(self.owner, Arc::new(sink));
        let token = unsafe {
            CBLCollection_AddDocumentChangeListener(self.c, slice(&id), on_document_change, lid as *mut c_void)
        };
        listener::set_token(lid, token);
        Ok(NSCListenerToken::new(lid))
    }

    /// Stores the blob in this collection's database; returns its properties as JSON.
    #[napi]
    pub fn save_blob(&self, blob: &NSCBlob) -> Result<JsonText, String> {
        blob.install(self.database())
    }

    /// Content of a blob stored in this collection's database, by its properties JSON.
    #[napi]
    pub fn blob_content(&self, properties: String) -> Result<Option<Bytes>, String> {
        blob_content(self.database(), &properties)
    }

    #[napi]
    pub fn open_blob(&self, properties: String) -> Result<Option<NSCBlobReader>, String> {
        NSCBlobReader::open(self.database(), &properties)
    }
}

impl Drop for NSCCollection {
    fn drop(&mut self) {
        release(self.c);
    }
}
