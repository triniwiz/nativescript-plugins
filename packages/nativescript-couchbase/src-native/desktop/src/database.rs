use std::ptr;

use napi::bindgen_prelude::*;

use crate::collection::NSCCollection;
use crate::ffi::*;
use crate::listener;
use crate::query::NSCQuery;
use crate::util::*;

#[napi(js_name = "NSCDatabase")]
pub struct NSCDatabase {
    pub(crate) db: *mut CBLDatabase,
    name: String,
}

impl NSCDatabase {
    fn collection_result(&self, c: *mut CBLCollection, err: &CBLError) -> Result<Option<NSCCollection>, String> {
        if c.is_null() {
            if err.code != 0 {
                return Err(cbl_error(err));
            }
            return Ok(None);
        }
        Ok(Some(NSCCollection::from_owned(c, self.db)))
    }
}

#[napi]
impl NSCDatabase {
    #[napi(constructor)]
    pub fn new(name: String, directory: Option<String>) -> Result<Self, String> {
        let mut config = unsafe { CBLDatabaseConfiguration_Default() };
        if let Some(dir) = directory.as_deref() {
            if !dir.is_empty() {
                let _ = std::fs::create_dir_all(dir);
                config.directory = slice(dir);
            }
        }
        let mut err = CBLError::default();
        let db = unsafe { CBLDatabase_Open(slice(&name), &config, &mut err) };
        if db.is_null() {
            return Err(cbl_error(&err));
        }
        Ok(Self { db, name })
    }

    #[napi(getter)]
    pub fn name(&self) -> String {
        self.name.clone()
    }

    #[napi(getter)]
    pub fn path(&self) -> String {
        SliceResult(unsafe { CBLDatabase_Path(self.db) }).into_string()
    }

    #[napi]
    pub fn close(&self) -> Result<(), String> {
        listener::remove_owned_by(self.db as usize);
        let mut err = CBLError::default();
        if unsafe { CBLDatabase_Close(self.db, &mut err) } {
            Ok(())
        } else {
            Err(cbl_error(&err))
        }
    }

    #[napi]
    pub fn delete(&self) -> Result<(), String> {
        listener::remove_owned_by(self.db as usize);
        let mut err = CBLError::default();
        if unsafe { CBLDatabase_Delete(self.db, &mut err) } {
            Ok(())
        } else {
            Err(cbl_error(&err))
        }
    }

    #[napi]
    pub fn begin_transaction(&self) -> Result<(), String> {
        let mut err = CBLError::default();
        if unsafe { CBLDatabase_BeginTransaction(self.db, &mut err) } {
            Ok(())
        } else {
            Err(cbl_error(&err))
        }
    }

    #[napi]
    pub fn end_transaction(&self, commit: bool) -> Result<(), String> {
        let mut err = CBLError::default();
        if unsafe { CBLDatabase_EndTransaction(self.db, commit, &mut err) } {
            Ok(())
        } else {
            Err(cbl_error(&err))
        }
    }

    #[napi]
    pub fn default_collection(&self) -> Result<NSCCollection, String> {
        let mut err = CBLError::default();
        let c = unsafe { CBLDatabase_DefaultCollection(self.db, &mut err) };
        self.collection_result(c, &err)?.ok_or_else(|| cbl_error(&err))
    }

    #[napi]
    pub fn get_collection(&self, name: String, scope: Option<String>) -> Result<Option<NSCCollection>, String> {
        let mut err = CBLError::default();
        let c = unsafe { CBLDatabase_Collection(self.db, slice(&name), opt_slice(scope.as_deref()), &mut err) };
        self.collection_result(c, &err)
    }

    #[napi]
    pub fn create_collection(&self, name: String, scope: Option<String>) -> Result<NSCCollection, String> {
        let mut err = CBLError::default();
        let c = unsafe { CBLDatabase_CreateCollection(self.db, slice(&name), opt_slice(scope.as_deref()), &mut err) };
        self.collection_result(c, &err)?.ok_or_else(|| cbl_error(&err))
    }

    #[napi]
    pub fn delete_collection(&self, name: String, scope: Option<String>) -> Result<(), String> {
        let mut err = CBLError::default();
        if unsafe { CBLDatabase_DeleteCollection(self.db, slice(&name), opt_slice(scope.as_deref()), &mut err) } {
            Ok(())
        } else {
            Err(cbl_error(&err))
        }
    }

    #[napi]
    pub fn scope_names(&self) -> Result<Vec<String>, String> {
        let mut err = CBLError::default();
        let arr = unsafe { CBLDatabase_ScopeNames(self.db, &mut err) };
        if arr.is_null() && err.code != 0 {
            return Err(cbl_error(&err));
        }
        Ok(take_string_array(arr))
    }

    #[napi]
    pub fn collection_names(&self, scope: Option<String>) -> Result<Vec<String>, String> {
        let mut err = CBLError::default();
        let arr = unsafe { CBLDatabase_CollectionNames(self.db, opt_slice(scope.as_deref()), &mut err) };
        if arr.is_null() && err.code != 0 {
            return Err(cbl_error(&err));
        }
        Ok(take_string_array(arr))
    }

    /// `language`: 1 SQL++ (default), 0 the JSON query schema.
    #[napi]
    pub fn create_query(&self, query: String, language: Option<u32>) -> Result<NSCQuery, String> {
        let mut err = CBLError::default();
        let mut pos = -1;
        let q = unsafe {
            CBLDatabase_CreateQuery(self.db, language.unwrap_or(kCBLN1QLLanguage), slice(&query), &mut pos, &mut err)
        };
        if q.is_null() {
            let mut e = cbl_error(&err);
            if pos >= 0 {
                e.reason = format!("{} (at position {})", e.reason, pos);
            }
            return Err(e);
        }
        Ok(NSCQuery::from_owned(q, self.db))
    }
}

impl Drop for NSCDatabase {
    fn drop(&mut self) {
        release(self.db);
        self.db = ptr::null_mut();
    }
}
