use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use napi::bindgen_prelude::*;
use napi::threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode};

use crate::ffi::*;

// Weak: a listener alone doesn't keep the process alive.
pub type Tsfn<T> = ThreadsafeFunction<T, Unknown<'static>, T, Status, false, true>;

pub fn tsfn<T: 'static + ToNapiValue>(f: Function<'_, T, Unknown<'static>>) -> Result<Tsfn<T>> {
    f.build_threadsafe_function::<T>().callee_handled::<false>().weak::<true>().build()
}

pub trait Sink: Send + Sync {
    fn as_any(&self) -> &dyn std::any::Any;
}

impl<T: 'static + Send + Sync> Sink for T {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

struct Entry {
    sink: Arc<dyn Sink>,
    token: usize,
    owner: usize,
}

fn registry() -> &'static Mutex<HashMap<usize, Entry>> {
    static REGISTRY: OnceLock<Mutex<HashMap<usize, Entry>>> = OnceLock::new();
    REGISTRY.get_or_init(Default::default)
}

static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

/// CBL-C callbacks get the registry id as their context, never a pointer, so a callback racing
/// a removal finds nothing instead of freed memory.
pub fn register(owner: usize, sink: Arc<dyn Sink>) -> usize {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    registry().lock().unwrap().insert(id, Entry { sink, token: 0, owner });
    id
}

pub fn set_token(id: usize, token: *mut CBLListenerToken) {
    let orphan = {
        let mut reg = registry().lock().unwrap();
        match reg.get_mut(&id) {
            Some(e) => {
                e.token = token as usize;
                false
            }
            None => true,
        }
    };
    if orphan {
        unsafe { CBLListener_Remove(token) };
    }
}

pub fn lookup<T: 'static>(context: *mut c_void, f: impl FnOnce(&T)) {
    let sink = registry().lock().unwrap().get(&(context as usize)).map(|e| e.sink.clone());
    if let Some(sink) = sink {
        if let Some(t) = (*sink).as_any().downcast_ref::<T>() {
            f(t);
        }
    }
}

pub fn remove(id: usize) {
    let entry = registry().lock().unwrap().remove(&id);
    if let Some(e) = entry {
        if e.token != 0 {
            unsafe { CBLListener_Remove(e.token as *mut CBLListenerToken) };
        }
    }
}

/// Removes every listener registered against `owner` (a database), e.g. when it closes.
pub fn remove_owned_by(owner: usize) {
    let entries: Vec<Entry> = {
        let mut reg = registry().lock().unwrap();
        let ids: Vec<usize> = reg.iter().filter(|(_, e)| e.owner == owner).map(|(id, _)| *id).collect();
        ids.into_iter().filter_map(|id| reg.remove(&id)).collect()
    };
    for e in entries {
        if e.token != 0 {
            unsafe { CBLListener_Remove(e.token as *mut CBLListenerToken) };
        }
    }
}

pub fn emit<T: 'static + ToNapiValue>(tsfn: &Tsfn<T>, value: T) {
    tsfn.call(value, ThreadsafeFunctionCallMode::NonBlocking);
}

#[napi(js_name = "NSCListenerToken")]
pub struct NSCListenerToken {
    id: usize,
}

impl NSCListenerToken {
    pub fn new(id: usize) -> Self {
        Self { id }
    }
}

#[napi]
impl NSCListenerToken {
    #[napi]
    pub fn remove(&mut self) {
        if self.id != 0 {
            remove(self.id);
            self.id = 0;
        }
    }

    #[napi(getter)]
    pub fn active(&self) -> bool {
        self.id != 0 && registry().lock().unwrap().contains_key(&self.id)
    }
}
