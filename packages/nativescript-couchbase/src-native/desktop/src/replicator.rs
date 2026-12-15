use std::ffi::{c_uint, c_void};
use std::ptr;
use std::sync::Arc;

use napi::bindgen_prelude::*;
use napi::sys;

use crate::collection::NSCCollection;
use crate::ffi::*;
use crate::listener::{self, emit, tsfn, NSCListenerToken, Tsfn};
use crate::util::*;

pub struct Status(CBLReplicatorStatus);

impl ToNapiValue for Status {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        let s = val.0;
        let env_ref = Env::from_raw(env);
        let mut obj = Object::new(&env_ref)?;
        obj.set("activity", s.activity as u32)?;
        obj.set("complete", s.progress.complete as f64)?;
        obj.set("documentCount", s.progress.documentCount as f64)?;
        if s.error.code != 0 {
            let e = js_error(env, &s.error)?;
            obj.set("error", Unknown::from_raw_unchecked(env, e))?;
        } else {
            obj.set("error", Null)?;
        }
        Object::to_napi_value(env, obj)
    }
}

pub struct ReplicatedDocument {
    id: String,
    flags: u32,
    scope: String,
    collection: String,
    error: CBLError,
}

pub struct DocumentsEvent {
    push: bool,
    documents: Vec<ReplicatedDocument>,
}

impl ToNapiValue for DocumentsEvent {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        let env_ref = Env::from_raw(env);
        let mut obj = Object::new(&env_ref)?;
        obj.set("push", val.push)?;
        let mut docs = env_ref.create_array(val.documents.len() as u32)?;
        for (i, d) in val.documents.into_iter().enumerate() {
            let mut o = Object::new(&env_ref)?;
            o.set("id", d.id)?;
            o.set("flags", d.flags)?;
            o.set("scope", d.scope)?;
            o.set("collection", d.collection)?;
            if d.error.code != 0 {
                let e = js_error(env, &d.error)?;
                o.set("error", Unknown::from_raw_unchecked(env, e))?;
            } else {
                o.set("error", Null)?;
            }
            docs.set(i as u32, o)?;
        }
        obj.set("documents", docs)?;
        Object::to_napi_value(env, obj)
    }
}

struct StatusSink(Tsfn<Status>);
struct DocumentsSink(Tsfn<DocumentsEvent>);

unsafe extern "C" fn on_status(context: *mut c_void, _r: *mut CBLReplicator, status: *const CBLReplicatorStatus) {
    let status = *status;
    listener::lookup::<StatusSink>(context, |sink| emit(&sink.0, Status(status)));
}

unsafe extern "C" fn on_documents(
    context: *mut c_void,
    _r: *mut CBLReplicator,
    push: bool,
    count: c_uint,
    docs: *const CBLReplicatedDocument,
) {
    listener::lookup::<DocumentsSink>(context, |sink| {
        let documents = if docs.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(docs, count as usize)
                .iter()
                .map(|d| ReplicatedDocument {
                    id: to_string(d.ID),
                    flags: d.flags,
                    scope: to_string(d.scope),
                    collection: to_string(d.collection),
                    error: d.error,
                })
                .collect()
        };
        emit(&sink.0, DocumentsEvent { push, documents });
    });
}

struct CollectionConfig {
    collection: *mut CBLCollection,
    channels: FLMutableArray,
    document_ids: FLMutableArray,
}

fn string_array(values: Option<Vec<String>>) -> FLMutableArray {
    match values {
        Some(values) if !values.is_empty() => unsafe {
            let arr = FLMutableArray_New();
            for v in &values {
                FLSlot_SetString(FLMutableArray_Append(arr), slice(v));
            }
            arr
        },
        _ => ptr::null_mut(),
    }
}

/// Configured with the setters, then `create()`; the setters have no effect afterwards.
#[napi(js_name = "NSCReplicator")]
pub struct NSCReplicator {
    endpoint: *mut CBLEndpoint,
    auth: *mut CBLAuthenticator,
    collections: Vec<CollectionConfig>,
    headers: FLMutableDict,
    pinned_cert: Vec<u8>,
    replicator_type: u8,
    continuous: bool,
    disable_auto_purge: bool,
    accept_parent_domain_cookies: bool,
    heartbeat: u32,
    max_attempts: u32,
    max_attempt_wait_time: u32,
    repl: *mut CBLReplicator,
    owner: usize,
}

impl NSCReplicator {
    fn free_config(&mut self) {
        unsafe {
            CBLEndpoint_Free(self.endpoint);
            CBLAuth_Free(self.auth);
            for c in self.collections.drain(..) {
                release(c.collection);
                FLValue_Release(c.channels as FLValue);
                FLValue_Release(c.document_ids as FLValue);
            }
            FLValue_Release(self.headers as FLValue);
        }
        self.endpoint = ptr::null_mut();
        self.auth = ptr::null_mut();
        self.headers = ptr::null_mut();
    }

    fn replicator(&self) -> Result<*mut CBLReplicator, String> {
        if self.repl.is_null() {
            Err(invalid("The replicator hasn't been created"))
        } else {
            Ok(self.repl)
        }
    }
}

#[napi]
impl NSCReplicator {
    /// `type`: 0 push and pull, 1 push, 2 pull.
    #[napi(constructor)]
    pub fn new(url: String, replicator_type: u32, continuous: bool) -> Result<Self, String> {
        let mut err = CBLError::default();
        let endpoint = unsafe { CBLEndpoint_CreateWithURL(slice(&url), &mut err) };
        if endpoint.is_null() {
            return Err(cbl_error(&err));
        }
        Ok(Self {
            endpoint,
            auth: ptr::null_mut(),
            collections: Vec::new(),
            headers: ptr::null_mut(),
            pinned_cert: Vec::new(),
            replicator_type: replicator_type.min(2) as u8,
            continuous,
            disable_auto_purge: false,
            accept_parent_domain_cookies: false,
            heartbeat: 0,
            max_attempts: 0,
            max_attempt_wait_time: 0,
            repl: ptr::null_mut(),
            owner: 0,
        })
    }

    #[napi]
    pub fn add_collection(
        &mut self,
        collection: &NSCCollection,
        channels: Option<Vec<String>>,
        document_ids: Option<Vec<String>>,
    ) {
        self.owner = collection.owner;
        self.collections.push(CollectionConfig {
            collection: retain(collection.c),
            channels: string_array(channels),
            document_ids: string_array(document_ids),
        });
    }

    #[napi]
    pub fn set_basic_auth(&mut self, username: String, password: String) {
        unsafe {
            CBLAuth_Free(self.auth);
            self.auth = CBLAuth_CreatePassword(slice(&username), slice(&password));
        }
    }

    #[napi]
    pub fn set_session_auth(&mut self, session_id: String, cookie_name: Option<String>) {
        unsafe {
            CBLAuth_Free(self.auth);
            self.auth = CBLAuth_CreateSession(slice(&session_id), opt_slice(cookie_name.as_deref()));
        }
    }

    /// `headers`: a JSON object of header name -> value.
    #[napi]
    pub fn set_headers(&mut self, headers: String) -> Result<(), String> {
        let mut err = 0;
        let dict = unsafe { FLMutableDict_NewFromJSON(slice(&headers), &mut err) };
        if dict.is_null() {
            return Err(invalid("Headers must be a JSON object"));
        }
        unsafe { FLValue_Release(self.headers as FLValue) };
        self.headers = dict;
        Ok(())
    }

    #[napi]
    pub fn set_auto_purge(&mut self, enabled: bool) {
        self.disable_auto_purge = !enabled;
    }

    #[napi]
    pub fn set_heartbeat(&mut self, seconds: u32) {
        self.heartbeat = seconds;
    }

    #[napi]
    pub fn set_max_attempts(&mut self, attempts: u32) {
        self.max_attempts = attempts;
    }

    #[napi]
    pub fn set_max_attempt_wait_time(&mut self, seconds: u32) {
        self.max_attempt_wait_time = seconds;
    }

    #[napi]
    pub fn set_accept_parent_domain_cookies(&mut self, accept: bool) {
        self.accept_parent_domain_cookies = accept;
    }

    #[napi]
    pub fn set_pinned_server_certificate(&mut self, certificate: Uint8Array) {
        self.pinned_cert = certificate.to_vec();
    }

    #[napi]
    pub fn create(&mut self) -> Result<(), String> {
        if !self.repl.is_null() {
            return Ok(());
        }
        let mut collections: Vec<CBLCollectionConfiguration> = self
            .collections
            .iter()
            .map(|c| CBLCollectionConfiguration {
                collection: c.collection,
                conflictResolver: None,
                pushFilter: None,
                pullFilter: None,
                channels: c.channels as FLArray,
                documentIDs: c.document_ids as FLArray,
            })
            .collect();
        let config = CBLReplicatorConfiguration {
            collections: collections.as_mut_ptr(),
            collectionCount: collections.len(),
            endpoint: self.endpoint,
            replicatorType: self.replicator_type,
            continuous: self.continuous,
            authenticator: self.auth,
            context: ptr::null_mut(),
            pinnedServerCertificate: FLSlice {
                buf: if self.pinned_cert.is_empty() { ptr::null() } else { self.pinned_cert.as_ptr() as *const c_void },
                size: self.pinned_cert.len(),
            },
            disableAutoPurge: self.disable_auto_purge,
            maxAttempts: self.max_attempts,
            maxAttemptWaitTime: self.max_attempt_wait_time,
            heartbeat: self.heartbeat,
            headers: self.headers as FLDict,
            proxy: ptr::null(),
            acceptParentDomainCookies: self.accept_parent_domain_cookies,
            trustedRootCertificates: NULL_SLICE,
        };
        let mut err = CBLError::default();
        let repl = unsafe { CBLReplicator_Create(&config, &mut err) };
        if repl.is_null() {
            return Err(cbl_error(&err));
        }
        self.repl = repl;
        self.free_config();
        Ok(())
    }

    #[napi]
    pub fn start(&self, reset_checkpoint: Option<bool>) -> Result<(), String> {
        unsafe { CBLReplicator_Start(self.replicator()?, reset_checkpoint.unwrap_or(false)) };
        Ok(())
    }

    #[napi]
    pub fn stop(&self) -> Result<(), String> {
        unsafe { CBLReplicator_Stop(self.replicator()?) };
        Ok(())
    }

    /// `{ activity, complete, documentCount, error }`; activity: 0 stopped, 1 offline,
    /// 2 connecting, 3 idle, 4 busy.
    #[napi(getter, ts_return_type = "{ activity: number; complete: number; documentCount: number; error: Error | null }")]
    pub fn status(&self) -> Result<Status, String> {
        Ok(Status(unsafe { CBLReplicator_Status(self.replicator()?) }))
    }

    #[napi(ts_args_type = "callback: (status: { activity: number; complete: number; documentCount: number; error: Error | null }) => void")]
    pub fn add_change_listener(
        &self,
        callback: Function<'_, Status, Unknown<'static>>,
    ) -> Result<NSCListenerToken, String> {
        let repl = self.replicator()?;
        let sink = StatusSink(tsfn(callback).map_err(from_napi)?);
        let id = listener::register(self.owner, Arc::new(sink));
        let token = unsafe { CBLReplicator_AddChangeListener(repl, on_status, id as *mut c_void) };
        listener::set_token(id, token);
        Ok(NSCListenerToken::new(id))
    }

    #[napi(ts_args_type = "callback: (event: { push: boolean; documents: { id: string; flags: number; scope: string; collection: string; error: Error | null }[] }) => void")]
    pub fn add_document_listener(
        &self,
        callback: Function<'_, DocumentsEvent, Unknown<'static>>,
    ) -> Result<NSCListenerToken, String> {
        let repl = self.replicator()?;
        let sink = DocumentsSink(tsfn(callback).map_err(from_napi)?);
        let id = listener::register(self.owner, Arc::new(sink));
        let token = unsafe { CBLReplicator_AddDocumentReplicationListener(repl, on_documents, id as *mut c_void) };
        listener::set_token(id, token);
        Ok(NSCListenerToken::new(id))
    }
}

impl Drop for NSCReplicator {
    fn drop(&mut self) {
        self.free_config();
        release(self.repl);
    }
}
