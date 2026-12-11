//! libwebrtc callbacks -> `handler({ type, ... })` on the JS thread.

use std::ptr;

use napi::bindgen_prelude::*;
use napi::sys;
use napi::threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode};
use parking_lot::Mutex;

use crate::data_channel::NSCRTCDataChannel;
use crate::rtp::{NSCRTCRtpReceiver, NSCRTCRtpTransceiver};
use crate::media::{NSCMediaStream, NSCMediaStreamTrack};

pub enum EventValue {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    /// Copied: external ArrayBuffers aren't available on every Node-API host.
    Bytes(Vec<u8>),
    DataChannel(NSCRTCDataChannel),
    Track(NSCMediaStreamTrack),
    Streams(Vec<NSCMediaStream>),
    Receiver(NSCRTCRtpReceiver),
    Transceiver(NSCRTCRtpTransceiver),
}

pub struct JsEvent {
    pub kind: &'static str,
    pub fields: Vec<(&'static str, EventValue)>,
}

impl JsEvent {
    pub fn new(kind: &'static str) -> Self {
        Self { kind, fields: Vec::new() }
    }

    pub fn with(mut self, key: &'static str, value: EventValue) -> Self {
        self.fields.push((key, value));
        self
    }
}

unsafe fn array_buffer(env: sys::napi_env, bytes: &[u8]) -> Result<sys::napi_value> {
    let mut data: *mut std::ffi::c_void = ptr::null_mut();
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

impl ToNapiValue for EventValue {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        match val {
            EventValue::Str(s) => String::to_napi_value(env, s),
            EventValue::Num(n) => f64::to_napi_value(env, n),
            EventValue::Bool(b) => bool::to_napi_value(env, b),
            EventValue::Null => Null::to_napi_value(env, Null),
            EventValue::Bytes(b) => array_buffer(env, &b),
            EventValue::DataChannel(v) => NSCRTCDataChannel::to_napi_value(env, v),
            EventValue::Track(v) => NSCMediaStreamTrack::to_napi_value(env, v),
            EventValue::Streams(v) => Vec::<NSCMediaStream>::to_napi_value(env, v),
            EventValue::Receiver(v) => NSCRTCRtpReceiver::to_napi_value(env, v),
            EventValue::Transceiver(v) => NSCRTCRtpTransceiver::to_napi_value(env, v),
        }
    }
}

impl ToNapiValue for JsEvent {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> Result<sys::napi_value> {
        let env_ref = Env::from_raw(env);
        let mut obj = Object::new(&env_ref)?;
        obj.set("type", val.kind)?;
        for (key, value) in val.fields {
            obj.set(key, value)?;
        }
        Object::to_napi_value(env, obj)
    }
}

// Weak, so a handler alone doesn't keep the process alive.
type Handler = ThreadsafeFunction<JsEvent, Unknown<'static>, JsEvent, Status, false, true>;

/// Buffered while no handler is set (e.g. messages before JS gets a remote channel).
const MAX_PENDING: usize = 1024;

struct SinkState {
    handler: Option<Handler>,
    pending: std::collections::VecDeque<JsEvent>,
    closed: bool,
}

pub struct EventSink {
    state: Mutex<SinkState>,
}

impl Default for EventSink {
    fn default() -> Self {
        Self { state: Mutex::new(SinkState { handler: None, pending: Default::default(), closed: false }) }
    }
}

impl EventSink {
    pub fn set(&self, handler: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        let tsfn = match handler {
            Some(f) => Some(f.build_threadsafe_function::<JsEvent>().callee_handled::<false>().weak::<true>().build()?),
            None => None,
        };
        let mut state = self.state.lock();
        if let Some(tsfn) = tsfn.as_ref() {
            for event in state.pending.drain(..) {
                tsfn.call(event, ThreadsafeFunctionCallMode::NonBlocking);
            }
        }
        state.handler = tsfn;
        Ok(())
    }

    pub fn emit(&self, event: JsEvent) {
        let mut state = self.state.lock();
        if state.closed {
            return;
        }
        match state.handler.as_ref() {
            Some(tsfn) => {
                tsfn.call(event, ThreadsafeFunctionCallMode::NonBlocking);
            }
            None => {
                if state.pending.len() == MAX_PENDING {
                    state.pending.pop_front();
                }
                state.pending.push_back(event);
            }
        }
    }

    /// Delivers `last`, then drops the handler and ignores later events.
    pub fn close(&self, last: Option<JsEvent>) {
        let mut state = self.state.lock();
        if state.closed {
            return;
        }
        if let (Some(event), Some(tsfn)) = (last, state.handler.as_ref()) {
            tsfn.call(event, ThreadsafeFunctionCallMode::NonBlocking);
        }
        state.closed = true;
        state.handler = None;
        state.pending.clear();
    }
}
