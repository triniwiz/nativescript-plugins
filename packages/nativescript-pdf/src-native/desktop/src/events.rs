use napi::bindgen_prelude::*;
use napi::threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode};
use parking_lot::Mutex;

/// An event for JS; only the fields that are set become properties.
#[derive(Default)]
pub struct JsEvent {
    pub kind: &'static str,
    pub page: Option<u32>,
    pub value: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub zoom: Option<f64>,
    pub count: Option<u32>,
    pub text: Option<String>,
    pub uri: Option<String>,
    /// Flat [left, top, right, bottom] rects in view space.
    pub rects: Option<Vec<f64>>,
    pub index: Option<u32>,
    pub length: Option<u32>,
    /// Destination page of a link.
    pub target: Option<u32>,
    pub cancelled: Option<bool>,
}

impl JsEvent {
    pub fn new(kind: &'static str) -> Self {
        Self { kind, ..Default::default() }
    }
}

impl ToNapiValue for JsEvent {
    unsafe fn to_napi_value(env: napi::sys::napi_env, val: Self) -> Result<napi::sys::napi_value> {
        let env_ref = Env::from_raw(env);
        let mut obj = Object::new(&env_ref)?;
        obj.set("type", val.kind)?;
        if let Some(v) = val.page {
            obj.set("page", v)?;
        }
        if let Some(v) = val.value {
            obj.set("value", v)?;
        }
        if let Some(v) = val.x {
            obj.set("x", v)?;
        }
        if let Some(v) = val.y {
            obj.set("y", v)?;
        }
        if let Some(v) = val.zoom {
            obj.set("zoom", v)?;
        }
        if let Some(v) = val.count {
            obj.set("count", v)?;
        }
        if let Some(v) = val.text {
            obj.set("text", v)?;
        }
        if let Some(v) = val.uri {
            obj.set("uri", v)?;
        }
        if let Some(v) = val.rects {
            obj.set("rects", v)?;
        }
        if let Some(v) = val.index {
            obj.set("index", v)?;
        }
        if let Some(v) = val.length {
            obj.set("length", v)?;
        }
        if let Some(v) = val.target {
            obj.set("target", v)?;
        }
        if let Some(v) = val.cancelled {
            obj.set("cancelled", v)?;
        }
        Object::to_napi_value(env, obj)
    }
}

// Weak, so a handler alone doesn't keep the process alive.
pub type Handler<T> = ThreadsafeFunction<T, Unknown<'static>, T, Status, false, true>;

pub fn handler<T: 'static + ToNapiValue>(f: Function<'_, T, Unknown<'static>>) -> Result<Handler<T>> {
    f.build_threadsafe_function::<T>().callee_handled::<false>().weak::<true>().build()
}

#[derive(Default)]
pub struct EventSink {
    handler: Mutex<Option<Handler<JsEvent>>>,
}

impl EventSink {
    pub fn set(&self, f: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        let tsfn = f.map(handler).transpose()?;
        *self.handler.lock() = tsfn;
        Ok(())
    }

    pub fn emit(&self, event: JsEvent) {
        if let Some(tsfn) = self.handler.lock().as_ref() {
            tsfn.call(event, ThreadsafeFunctionCallMode::NonBlocking);
        }
    }

    pub fn clear(&self) {
        self.handler.lock().take();
    }
}
