use std::ffi::c_void;
use std::sync::Arc;

use napi::bindgen_prelude::*;
use napi::sys;

use crate::ffi::*;
use crate::listener::{self, emit, tsfn, NSCListenerToken, Tsfn};
use crate::util::*;

/// Every row of a result set as one JSON array of column-name -> value objects.
pub fn results_json(rs: *mut CBLResultSet) -> Result<JsonText, String> {
    unsafe {
        let enc = FLEncoder_NewWithOptions(kFLEncodeJSON, 4096, false);
        FLEncoder_BeginArray(enc, 0);
        while CBLResultSet_Next(rs) {
            FLEncoder_WriteValue(enc, CBLResultSet_ResultDict(rs));
        }
        FLEncoder_EndArray(enc);
        let mut err = 0;
        let out = SliceResult(FLEncoder_Finish(enc, &mut err));
        FLEncoder_Free(enc);
        if out.is_null() {
            return Err(invalid("Failed to encode the query results"));
        }
        Ok(JsonText::Slice(out))
    }
}

pub enum QueryEvent {
    Results(JsonText),
    Error(CBLError),
}

impl ToNapiValue for QueryEvent {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        match val {
            QueryEvent::Results(json) => JsonText::to_napi_value(env, json),
            QueryEvent::Error(err) => js_error(env, &err),
        }
    }
}

struct QuerySink(Tsfn<QueryEvent>);

unsafe extern "C" fn on_query_change(context: *mut c_void, query: *mut CBLQuery, token: *mut CBLListenerToken) {
    listener::lookup::<QuerySink>(context, |sink| {
        let mut err = CBLError::default();
        let rs = Ref(CBLQuery_CopyCurrentResults(query, token, &mut err));
        let event = if rs.is_null() {
            QueryEvent::Error(err)
        } else {
            match results_json(rs.0) {
                Ok(json) => QueryEvent::Results(json),
                Err(_) => QueryEvent::Error(err),
            }
        };
        emit(&sink.0, event);
    });
}

#[napi(js_name = "NSCQuery")]
pub struct NSCQuery {
    q: *mut CBLQuery,
    owner: usize,
}

impl NSCQuery {
    pub fn from_owned(q: *mut CBLQuery, db: *mut CBLDatabase) -> Self {
        Self { q, owner: db as usize }
    }
}

#[napi]
impl NSCQuery {
    /// All rows as a JSON array of objects keyed by column name.
    #[napi]
    pub fn execute(&self) -> Result<JsonText, String> {
        let mut err = CBLError::default();
        let rs = Ref(unsafe { CBLQuery_Execute(self.q, &mut err) });
        if rs.is_null() {
            return Err(cbl_error(&err));
        }
        results_json(rs.0)
    }

    #[napi]
    pub fn column_names(&self) -> Vec<String> {
        let n = unsafe { CBLQuery_ColumnCount(self.q) };
        (0..n).map(|i| to_string(unsafe { CBLQuery_ColumnName(self.q, i) })).collect()
    }

    #[napi]
    pub fn explain(&self) -> String {
        SliceResult(unsafe { CBLQuery_Explain(self.q) }).into_string()
    }

    /// `parameters`: a JSON object, or null to clear.
    #[napi]
    pub fn set_parameters(&self, parameters: Option<String>) -> Result<(), String> {
        match parameters {
            Some(json) => {
                let doc = Doc::from_json(&json)?;
                let dict = unsafe { FLValue_AsDict(doc.root()) };
                if dict.is_null() {
                    return Err(invalid("Query parameters must be an object"));
                }
                unsafe { CBLQuery_SetParameters(self.q, dict) };
            }
            None => unsafe { CBLQuery_SetParameters(self.q, std::ptr::null()) },
        }
        Ok(())
    }

    /// `callback(resultsJSON | Error)` on the JS thread, whenever the results change.
    #[napi(ts_args_type = "callback: (results: string | Error) => void")]
    pub fn add_change_listener(
        &self,
        callback: Function<'_, QueryEvent, Unknown<'static>>,
    ) -> Result<NSCListenerToken, String> {
        let sink = QuerySink(tsfn(callback).map_err(from_napi)?);
        let id = listener::register(self.owner, Arc::new(sink));
        let token = unsafe { CBLQuery_AddChangeListener(self.q, on_query_change, id as *mut c_void) };
        listener::set_token(id, token);
        Ok(NSCListenerToken::new(id))
    }
}

impl Drop for NSCQuery {
    fn drop(&mut self) {
        release(self.q);
    }
}
