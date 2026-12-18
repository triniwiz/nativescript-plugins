//! `couchbase.node` for NativeScript Linux and Windows, on Couchbase Lite C.

#[macro_use]
extern crate napi_derive;

mod blob;
mod collection;
mod database;
mod ffi;
mod listener;
mod query;
mod replicator;
mod util;

/// A new document ID in Couchbase Lite's format.
#[napi]
pub fn new_document_id() -> String {
    let doc = util::Ref(unsafe { ffi::CBLDocument_Create() });
    util::to_string(unsafe { ffi::CBLDocument_ID(doc.0) })
}

#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
