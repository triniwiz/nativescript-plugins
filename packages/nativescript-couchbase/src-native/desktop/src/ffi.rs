#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals, dead_code)]

use std::ffi::{c_int, c_uint, c_void};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FLSlice {
    pub buf: *const c_void,
    pub size: usize,
}

pub type FLString = FLSlice;

#[repr(C)]
pub struct FLSliceResult {
    pub buf: *const c_void,
    pub size: usize,
}

pub type FLValue = *const c_void;
pub type FLArray = *const c_void;
pub type FLDict = *const c_void;
pub type FLMutableArray = *mut c_void;
pub type FLMutableDict = *mut c_void;
pub type FLDoc = *mut c_void;
pub type FLEncoder = *mut c_void;
pub type FLError = c_int;

pub const kFLNull: c_int = 0;
pub const kFLBoolean: c_int = 1;
pub const kFLNumber: c_int = 2;
pub const kFLString: c_int = 3;
pub const kFLData: c_int = 4;
pub const kFLArray: c_int = 5;
pub const kFLDict: c_int = 6;

pub const kFLEncodeJSON: c_int = 1;

#[repr(C)]
pub struct FLArrayIterator {
    _p1: *mut c_void,
    _p2: u32,
    _p3: bool,
    _p4: *mut c_void,
}

#[repr(C)]
pub struct FLDictIterator {
    _p1: *mut c_void,
    _p2: u32,
    _p3: bool,
    _p4: *mut c_void,
    _p5: *mut c_void,
    _p6: *mut c_void,
    _p7: *mut c_void,
    _p8: c_int,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CBLError {
    pub domain: u8,
    pub code: c_int,
    pub internal_info: c_uint,
}

pub type CBLTimestamp = i64;

pub enum CBLRefCounted {}
pub enum CBLDatabase {}
pub enum CBLScope {}
pub enum CBLCollection {}
pub enum CBLDocument {}
pub enum CBLBlob {}
pub enum CBLQuery {}
pub enum CBLResultSet {}
pub enum CBLReplicator {}
pub enum CBLListenerToken {}
pub enum CBLEndpoint {}
pub enum CBLAuthenticator {}
pub enum CBLBlobReadStream {}
pub enum CBLBlobWriteStream {}

pub const kCBLDomain: u8 = 1;
pub const kCBLErrorNotFound: c_int = 7;
pub const kCBLErrorConflict: c_int = 8;
pub const kCBLErrorInvalidParameter: c_int = 9;

pub type CBLConcurrencyControl = u8;
pub type CBLQueryLanguage = u32;
pub const kCBLJSONLanguage: CBLQueryLanguage = 0;
pub const kCBLN1QLLanguage: CBLQueryLanguage = 1;

#[repr(C)]
pub struct CBLDatabaseConfiguration {
    pub directory: FLString,
    pub fullSync: bool,
}

#[repr(C)]
pub struct CBLValueIndexConfiguration {
    pub expressionLanguage: CBLQueryLanguage,
    pub expressions: FLString,
    pub where_: FLString,
}

#[repr(C)]
pub struct CBLFullTextIndexConfiguration {
    pub expressionLanguage: CBLQueryLanguage,
    pub expressions: FLString,
    pub ignoreAccents: bool,
    pub language: FLString,
    pub where_: FLString,
}

#[repr(C)]
pub struct CBLCollectionChange {
    pub collection: *const CBLCollection,
    pub numDocs: c_uint,
    pub docIDs: *const FLString,
}

#[repr(C)]
pub struct CBLDocumentChange {
    pub collection: *const CBLCollection,
    pub docID: FLString,
}

pub type CBLCollectionChangeListener = unsafe extern "C" fn(*mut c_void, *const CBLCollectionChange);
pub type CBLCollectionDocumentChangeListener = unsafe extern "C" fn(*mut c_void, *const CBLDocumentChange);
pub type CBLQueryChangeListener = unsafe extern "C" fn(*mut c_void, *mut CBLQuery, *mut CBLListenerToken);

pub type CBLReplicatorType = u8;
pub type CBLDocumentFlags = c_uint;
pub type CBLReplicationFilter = unsafe extern "C" fn(*mut c_void, *mut CBLDocument, CBLDocumentFlags) -> bool;
pub type CBLConflictResolver =
    unsafe extern "C" fn(*mut c_void, FLString, *const CBLDocument, *const CBLDocument) -> *const CBLDocument;

#[repr(C)]
pub struct CBLProxySettings {
    pub type_: u8,
    pub hostname: FLString,
    pub port: u16,
    pub username: FLString,
    pub password: FLString,
}

#[repr(C)]
pub struct CBLCollectionConfiguration {
    pub collection: *mut CBLCollection,
    pub conflictResolver: Option<CBLConflictResolver>,
    pub pushFilter: Option<CBLReplicationFilter>,
    pub pullFilter: Option<CBLReplicationFilter>,
    pub channels: FLArray,
    pub documentIDs: FLArray,
}

#[repr(C)]
pub struct CBLReplicatorConfiguration {
    pub collections: *mut CBLCollectionConfiguration,
    pub collectionCount: usize,
    pub endpoint: *mut CBLEndpoint,
    pub replicatorType: CBLReplicatorType,
    pub continuous: bool,
    pub authenticator: *mut CBLAuthenticator,
    pub context: *mut c_void,
    pub pinnedServerCertificate: FLSlice,
    pub disableAutoPurge: bool,
    pub maxAttempts: c_uint,
    pub maxAttemptWaitTime: c_uint,
    pub heartbeat: c_uint,
    pub headers: FLDict,
    pub proxy: *const CBLProxySettings,
    pub acceptParentDomainCookies: bool,
    pub trustedRootCertificates: FLSlice,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CBLReplicatorProgress {
    pub complete: f32,
    pub documentCount: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CBLReplicatorStatus {
    pub activity: u8,
    pub progress: CBLReplicatorProgress,
    pub error: CBLError,
}

#[repr(C)]
pub struct CBLReplicatedDocument {
    pub ID: FLString,
    pub flags: CBLDocumentFlags,
    pub error: CBLError,
    pub scope: FLString,
    pub collection: FLString,
}

pub type CBLReplicatorChangeListener = unsafe extern "C" fn(*mut c_void, *mut CBLReplicator, *const CBLReplicatorStatus);
pub type CBLDocumentReplicationListener =
    unsafe extern "C" fn(*mut c_void, *mut CBLReplicator, bool, c_uint, *const CBLReplicatedDocument);

extern "C" {
    pub fn _FLBuf_Release(buf: *const c_void);

    pub fn FLValue_GetType(v: FLValue) -> c_int;
    pub fn FLValue_IsInteger(v: FLValue) -> bool;
    pub fn FLValue_IsUnsigned(v: FLValue) -> bool;
    pub fn FLValue_AsBool(v: FLValue) -> bool;
    pub fn FLValue_AsInt(v: FLValue) -> i64;
    pub fn FLValue_AsUnsigned(v: FLValue) -> u64;
    pub fn FLValue_AsDouble(v: FLValue) -> f64;
    pub fn FLValue_AsString(v: FLValue) -> FLString;
    pub fn FLValue_AsData(v: FLValue) -> FLSlice;
    pub fn FLValue_AsArray(v: FLValue) -> FLArray;
    pub fn FLValue_AsDict(v: FLValue) -> FLDict;
    pub fn FLValue_ToJSON(v: FLValue) -> FLSliceResult;
    pub fn FLArray_Count(a: FLArray) -> u32;
    pub fn FLArray_Get(a: FLArray, index: u32) -> FLValue;
    pub fn FLDict_Count(d: FLDict) -> u32;
    pub fn FLDict_Get(d: FLDict, key: FLSlice) -> FLValue;
    pub fn FLArrayIterator_Begin(a: FLArray, i: *mut FLArrayIterator);
    pub fn FLArrayIterator_GetValue(i: *const FLArrayIterator) -> FLValue;
    pub fn FLArrayIterator_Next(i: *mut FLArrayIterator) -> bool;
    pub fn FLDictIterator_Begin(d: FLDict, i: *mut FLDictIterator);
    pub fn FLDictIterator_GetKeyString(i: *const FLDictIterator) -> FLString;
    pub fn FLDictIterator_GetValue(i: *const FLDictIterator) -> FLValue;
    pub fn FLDictIterator_Next(i: *mut FLDictIterator) -> bool;
    pub fn FLDictIterator_End(i: *mut FLDictIterator);
    pub fn FLValue_Release(v: FLValue);
    pub fn FLDoc_FromJSON(json: FLSlice, outError: *mut FLError) -> FLDoc;
    pub fn FLDoc_Release(doc: FLDoc);
    pub fn FLDoc_GetRoot(doc: FLDoc) -> FLValue;
    pub fn FLMutableArray_NewFromJSON(json: FLString, outError: *mut FLError) -> FLMutableArray;
    pub fn FLMutableDict_NewFromJSON(json: FLString, outError: *mut FLError) -> FLMutableDict;
    pub fn FLMutableArray_New() -> FLMutableArray;
    pub fn FLMutableArray_Append(a: FLMutableArray) -> *mut c_void;
    pub fn FLSlot_SetString(slot: *mut c_void, s: FLString);

    pub fn FLEncoder_NewWithOptions(format: c_int, reserveSize: usize, uniqueStrings: bool) -> FLEncoder;
    pub fn FLEncoder_Free(e: FLEncoder);
    pub fn FLEncoder_BeginArray(e: FLEncoder, reserve: usize) -> bool;
    pub fn FLEncoder_EndArray(e: FLEncoder) -> bool;
    pub fn FLEncoder_WriteValue(e: FLEncoder, v: FLValue) -> bool;
    pub fn FLEncoder_WriteNull(e: FLEncoder) -> bool;
    pub fn FLEncoder_WriteString(e: FLEncoder, s: FLString) -> bool;
    pub fn FLEncoder_Finish(e: FLEncoder, outError: *mut FLError) -> FLSliceResult;

    pub fn CBLError_Message(err: *const CBLError) -> FLSliceResult;
    pub fn CBL_Retain(o: *mut CBLRefCounted) -> *mut CBLRefCounted;
    pub fn CBL_Release(o: *mut CBLRefCounted);
    pub fn CBLListener_Remove(t: *mut CBLListenerToken);

    pub fn CBLDatabaseConfiguration_Default() -> CBLDatabaseConfiguration;
    pub fn CBLDatabase_Open(name: FLSlice, config: *const CBLDatabaseConfiguration, err: *mut CBLError)
        -> *mut CBLDatabase;
    pub fn CBLDatabase_Close(db: *mut CBLDatabase, err: *mut CBLError) -> bool;
    pub fn CBLDatabase_Delete(db: *mut CBLDatabase, err: *mut CBLError) -> bool;
    pub fn CBLDatabase_BeginTransaction(db: *mut CBLDatabase, err: *mut CBLError) -> bool;
    pub fn CBLDatabase_EndTransaction(db: *mut CBLDatabase, commit: bool, err: *mut CBLError) -> bool;
    pub fn CBLDatabase_Name(db: *const CBLDatabase) -> FLString;
    pub fn CBLDatabase_Path(db: *const CBLDatabase) -> FLSliceResult;
    pub fn CBLDatabase_ScopeNames(db: *const CBLDatabase, err: *mut CBLError) -> FLMutableArray;
    pub fn CBLDatabase_CollectionNames(db: *const CBLDatabase, scope: FLString, err: *mut CBLError)
        -> FLMutableArray;
    pub fn CBLDatabase_Collection(db: *const CBLDatabase, name: FLString, scope: FLString, err: *mut CBLError)
        -> *mut CBLCollection;
    pub fn CBLDatabase_CreateCollection(db: *mut CBLDatabase, name: FLString, scope: FLString, err: *mut CBLError)
        -> *mut CBLCollection;
    pub fn CBLDatabase_DeleteCollection(db: *mut CBLDatabase, name: FLString, scope: FLString, err: *mut CBLError)
        -> bool;
    pub fn CBLDatabase_DefaultCollection(db: *const CBLDatabase, err: *mut CBLError) -> *mut CBLCollection;
    pub fn CBLDatabase_CreateQuery(
        db: *const CBLDatabase,
        language: CBLQueryLanguage,
        query: FLString,
        errorPos: *mut c_int,
        err: *mut CBLError,
    ) -> *mut CBLQuery;
    pub fn CBLDatabase_GetBlob(db: *mut CBLDatabase, properties: FLDict, err: *mut CBLError) -> *const CBLBlob;
    pub fn CBLDatabase_SaveBlob(db: *mut CBLDatabase, blob: *mut CBLBlob, err: *mut CBLError) -> bool;

    pub fn CBLCollection_Name(c: *const CBLCollection) -> FLString;
    pub fn CBLCollection_Scope(c: *const CBLCollection) -> *mut CBLScope;
    pub fn CBLCollection_Database(c: *const CBLCollection) -> *mut CBLDatabase;
    pub fn CBLCollection_Count(c: *const CBLCollection) -> u64;
    pub fn CBLCollection_GetDocument(c: *const CBLCollection, id: FLString, err: *mut CBLError) -> *const CBLDocument;
    pub fn CBLCollection_GetMutableDocument(c: *mut CBLCollection, id: FLString, err: *mut CBLError)
        -> *mut CBLDocument;
    pub fn CBLCollection_SaveDocumentWithConcurrencyControl(
        c: *mut CBLCollection,
        doc: *mut CBLDocument,
        cc: CBLConcurrencyControl,
        err: *mut CBLError,
    ) -> bool;
    pub fn CBLCollection_DeleteDocumentWithConcurrencyControl(
        c: *mut CBLCollection,
        doc: *const CBLDocument,
        cc: CBLConcurrencyControl,
        err: *mut CBLError,
    ) -> bool;
    pub fn CBLCollection_PurgeDocumentByID(c: *mut CBLCollection, id: FLString, err: *mut CBLError) -> bool;
    pub fn CBLCollection_GetDocumentExpiration(c: *mut CBLCollection, id: FLSlice, err: *mut CBLError)
        -> CBLTimestamp;
    pub fn CBLCollection_SetDocumentExpiration(
        c: *mut CBLCollection,
        id: FLSlice,
        expiration: CBLTimestamp,
        err: *mut CBLError,
    ) -> bool;
    pub fn CBLCollection_CreateValueIndex(
        c: *mut CBLCollection,
        name: FLString,
        config: CBLValueIndexConfiguration,
        err: *mut CBLError,
    ) -> bool;
    pub fn CBLCollection_CreateFullTextIndex(
        c: *mut CBLCollection,
        name: FLString,
        config: CBLFullTextIndexConfiguration,
        err: *mut CBLError,
    ) -> bool;
    pub fn CBLCollection_DeleteIndex(c: *mut CBLCollection, name: FLString, err: *mut CBLError) -> bool;
    pub fn CBLCollection_GetIndexNames(c: *mut CBLCollection, err: *mut CBLError) -> FLMutableArray;
    pub fn CBLCollection_AddChangeListener(
        c: *const CBLCollection,
        listener: CBLCollectionChangeListener,
        context: *mut c_void,
    ) -> *mut CBLListenerToken;
    pub fn CBLCollection_AddDocumentChangeListener(
        c: *const CBLCollection,
        id: FLString,
        listener: CBLCollectionDocumentChangeListener,
        context: *mut c_void,
    ) -> *mut CBLListenerToken;

    pub fn CBLScope_Name(s: *const CBLScope) -> FLString;

    pub fn CBLDocument_Create() -> *mut CBLDocument;
    pub fn CBLDocument_CreateWithID(id: FLString) -> *mut CBLDocument;
    pub fn CBLDocument_ID(d: *const CBLDocument) -> FLString;
    pub fn CBLDocument_RevisionID(d: *const CBLDocument) -> FLString;
    pub fn CBLDocument_Sequence(d: *const CBLDocument) -> u64;
    pub fn CBLDocument_Properties(d: *const CBLDocument) -> FLDict;
    pub fn CBLDocument_CreateJSON(d: *const CBLDocument) -> FLSliceResult;
    pub fn CBLDocument_SetJSON(d: *mut CBLDocument, json: FLSlice, err: *mut CBLError) -> bool;

    pub fn CBLQuery_SetParameters(q: *mut CBLQuery, params: FLDict);
    pub fn CBLQuery_Execute(q: *mut CBLQuery, err: *mut CBLError) -> *mut CBLResultSet;
    pub fn CBLQuery_Explain(q: *const CBLQuery) -> FLSliceResult;
    pub fn CBLQuery_ColumnCount(q: *const CBLQuery) -> c_uint;
    pub fn CBLQuery_ColumnName(q: *const CBLQuery, index: c_uint) -> FLSlice;
    pub fn CBLQuery_AddChangeListener(
        q: *mut CBLQuery,
        listener: CBLQueryChangeListener,
        context: *mut c_void,
    ) -> *mut CBLListenerToken;
    pub fn CBLQuery_CopyCurrentResults(
        q: *const CBLQuery,
        token: *mut CBLListenerToken,
        err: *mut CBLError,
    ) -> *mut CBLResultSet;
    pub fn CBLResultSet_Next(rs: *mut CBLResultSet) -> bool;
    pub fn CBLResultSet_ResultDict(rs: *const CBLResultSet) -> FLDict;

    pub fn CBLBlob_Length(b: *const CBLBlob) -> u64;
    pub fn CBLBlob_ContentType(b: *const CBLBlob) -> FLString;
    pub fn CBLBlob_Digest(b: *const CBLBlob) -> FLString;
    pub fn CBLBlob_Properties(b: *const CBLBlob) -> FLDict;
    pub fn CBLBlob_CreateJSON(b: *const CBLBlob) -> FLSliceResult;
    pub fn CBLBlob_Content(b: *const CBLBlob, err: *mut CBLError) -> FLSliceResult;
    pub fn CBLBlob_OpenContentStream(b: *const CBLBlob, err: *mut CBLError) -> *mut CBLBlobReadStream;
    pub fn CBLBlobReader_Read(s: *mut CBLBlobReadStream, dst: *mut c_void, max: usize, err: *mut CBLError) -> c_int;
    pub fn CBLBlobReader_Close(s: *mut CBLBlobReadStream);
    pub fn CBLBlob_CreateWithData(contentType: FLString, contents: FLSlice) -> *mut CBLBlob;
    pub fn CBLBlobWriter_Create(db: *mut CBLDatabase, err: *mut CBLError) -> *mut CBLBlobWriteStream;
    pub fn CBLBlobWriter_Close(w: *mut CBLBlobWriteStream);
    pub fn CBLBlobWriter_Write(w: *mut CBLBlobWriteStream, data: *const c_void, len: usize, err: *mut CBLError)
        -> bool;
    pub fn CBLBlob_CreateWithStream(contentType: FLString, writer: *mut CBLBlobWriteStream) -> *mut CBLBlob;

    pub fn CBLEndpoint_CreateWithURL(url: FLString, err: *mut CBLError) -> *mut CBLEndpoint;
    pub fn CBLEndpoint_Free(e: *mut CBLEndpoint);
    pub fn CBLAuth_CreatePassword(username: FLString, password: FLString) -> *mut CBLAuthenticator;
    pub fn CBLAuth_CreateSession(sessionID: FLString, cookieName: FLString) -> *mut CBLAuthenticator;
    pub fn CBLAuth_Free(a: *mut CBLAuthenticator);
    pub fn CBLReplicator_Create(config: *const CBLReplicatorConfiguration, err: *mut CBLError) -> *mut CBLReplicator;
    pub fn CBLReplicator_Start(r: *mut CBLReplicator, resetCheckpoint: bool);
    pub fn CBLReplicator_Stop(r: *mut CBLReplicator);
    pub fn CBLReplicator_Status(r: *mut CBLReplicator) -> CBLReplicatorStatus;
    pub fn CBLReplicator_AddChangeListener(
        r: *mut CBLReplicator,
        listener: CBLReplicatorChangeListener,
        context: *mut c_void,
    ) -> *mut CBLListenerToken;
    pub fn CBLReplicator_AddDocumentReplicationListener(
        r: *mut CBLReplicator,
        listener: CBLDocumentReplicationListener,
        context: *mut c_void,
    ) -> *mut CBLListenerToken;
}
