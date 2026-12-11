//! GTK 4 isn't linked; the host has it loaded, so symbols are resolved with `dlsym(RTLD_DEFAULT)`.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::ObjectFit;

type GBoolean = c_int;
type GPointer = *mut c_void;
type GSourceFunc = unsafe extern "C" fn(GPointer) -> GBoolean;
type GDestroyNotify = unsafe extern "C" fn(GPointer);

const GDK_MEMORY_R8G8B8A8: c_int = 5;
/// Ahead of GTK's redraw.
const G_PRIORITY_HIGH_IDLE: c_int = 100;
const G_SOURCE_REMOVE: GBoolean = 0;

#[allow(clippy::type_complexity)]
struct Api {
    gtk_is_initialized: unsafe extern "C" fn() -> GBoolean,
    gtk_picture_new: unsafe extern "C" fn() -> GPointer,
    gtk_picture_set_paintable: unsafe extern "C" fn(GPointer, GPointer),
    gtk_picture_set_can_shrink: unsafe extern "C" fn(GPointer, GBoolean),
    /// GTK 4.8+.
    gtk_picture_set_content_fit: Option<unsafe extern "C" fn(GPointer, c_int)>,
    /// Deprecated in 4.8; the fallback for older GTK.
    gtk_picture_set_keep_aspect_ratio: Option<unsafe extern "C" fn(GPointer, GBoolean)>,
    gdk_memory_texture_new: unsafe extern "C" fn(c_int, c_int, c_int, GPointer, usize) -> GPointer,
    g_bytes_new_with_free_func: unsafe extern "C" fn(*const c_void, usize, GDestroyNotify, GPointer) -> GPointer,
    g_bytes_unref: unsafe extern "C" fn(GPointer),
    g_object_ref_sink: unsafe extern "C" fn(GPointer) -> GPointer,
    g_object_unref: unsafe extern "C" fn(GPointer),
    g_idle_add_full: unsafe extern "C" fn(c_int, GSourceFunc, GPointer, GDestroyNotify) -> u32,
}

unsafe fn symbol(name: &CStr) -> Option<*mut c_void> {
    let address = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr() as *const c_char);
    (!address.is_null()).then_some(address)
}

macro_rules! required {
    ($name:literal) => {
        std::mem::transmute::<*mut c_void, _>(symbol($name)?)
    };
}

macro_rules! optional {
    ($name:literal) => {
        symbol($name).map(|address| std::mem::transmute::<*mut c_void, _>(address))
    };
}

#[allow(clippy::missing_transmute_annotations)]
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        Some(Api {
            gtk_is_initialized: required!(c"gtk_is_initialized"),
            gtk_picture_new: required!(c"gtk_picture_new"),
            gtk_picture_set_paintable: required!(c"gtk_picture_set_paintable"),
            gtk_picture_set_can_shrink: required!(c"gtk_picture_set_can_shrink"),
            gtk_picture_set_content_fit: optional!(c"gtk_picture_set_content_fit"),
            gtk_picture_set_keep_aspect_ratio: optional!(c"gtk_picture_set_keep_aspect_ratio"),
            gdk_memory_texture_new: required!(c"gdk_memory_texture_new"),
            g_bytes_new_with_free_func: required!(c"g_bytes_new_with_free_func"),
            g_bytes_unref: required!(c"g_bytes_unref"),
            g_object_ref_sink: required!(c"g_object_ref_sink"),
            g_object_unref: required!(c"g_object_unref"),
            g_idle_add_full: required!(c"g_idle_add_full"),
        })
    })
    .as_ref()
}

pub fn available() -> bool {
    api().is_some_and(|api| unsafe { (api.gtk_is_initialized)() } != 0)
}

#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

struct Inner {
    /// Owned reference; 0 once released.
    picture: AtomicUsize,
    pending: Mutex<Option<Frame>>,
    queued: AtomicBool,
    mirror: AtomicBool,
}

/// GTK main thread only; frames go through [`FrameSink`] from any thread.
pub struct PictureView {
    inner: Arc<Inner>,
}

#[derive(Clone)]
pub struct FrameSink {
    inner: Arc<Inner>,
}

impl PictureView {
    pub fn new() -> Option<Self> {
        if !available() {
            return None;
        }
        let api = api()?;
        let picture = unsafe {
            let picture = (api.gtk_picture_new)();
            if picture.is_null() {
                return None;
            }
            (api.g_object_ref_sink)(picture);
            (api.gtk_picture_set_can_shrink)(picture, 1);
            picture
        };
        let view = Self {
            inner: Arc::new(Inner {
                picture: AtomicUsize::new(picture as usize),
                pending: Mutex::new(None),
                queued: AtomicBool::new(false),
                mirror: AtomicBool::new(false),
            }),
        };
        view.set_object_fit(ObjectFit::Contain);
        Some(view)
    }

    pub fn widget(&self) -> usize {
        self.inner.picture.load(Ordering::Acquire)
    }

    pub fn set_object_fit(&self, fit: ObjectFit) {
        let (Some(api), picture) = (api(), self.widget()) else { return };
        if picture == 0 {
            return;
        }
        let picture = picture as GPointer;
        unsafe {
            if let Some(set_content_fit) = api.gtk_picture_set_content_fit {
                let value = match fit {
                    ObjectFit::Fill => 0,
                    ObjectFit::Contain => 1,
                    ObjectFit::Cover => 2,
                };
                set_content_fit(picture, value);
            } else if let Some(set_keep_aspect_ratio) = api.gtk_picture_set_keep_aspect_ratio {
                // GTK < 4.8 has no cover; it letterboxes instead.
                set_keep_aspect_ratio(picture, (fit != ObjectFit::Fill) as GBoolean);
            }
        }
    }

    pub fn set_mirror(&self, mirror: bool) {
        self.inner.mirror.store(mirror, Ordering::Relaxed);
    }

    pub fn sink(&self) -> FrameSink {
        FrameSink { inner: self.inner.clone() }
    }
}

impl FrameSink {
    pub fn push(&self, frame: Frame) {
        let Some(api) = api() else { return };
        *self.inner.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
        if self.inner.queued.swap(true, Ordering::AcqRel) {
            return;
        }
        let data = Arc::into_raw(self.inner.clone()) as GPointer;
        unsafe { (api.g_idle_add_full)(G_PRIORITY_HIGH_IDLE, present, data, release_inner) };
    }
}

impl Drop for PictureView {
    fn drop(&mut self) {
        let picture = self.inner.picture.swap(0, Ordering::AcqRel);
        if let (Some(api), true) = (api(), picture != 0) {
            unsafe {
                (api.gtk_picture_set_paintable)(picture as GPointer, std::ptr::null_mut());
                (api.g_object_unref)(picture as GPointer);
            }
        }
    }
}

unsafe extern "C" fn release_inner(data: GPointer) {
    drop(Arc::from_raw(data as *const Inner));
}

unsafe extern "C" fn release_arc_bytes(data: GPointer) {
    drop(Box::from_raw(data as *mut Arc<Vec<u8>>));
}

unsafe extern "C" fn release_vec_bytes(data: GPointer) {
    drop(Box::from_raw(data as *mut Vec<u8>));
}

unsafe extern "C" fn present(data: GPointer) -> GBoolean {
    let inner = &*(data as *const Inner);
    inner.queued.store(false, Ordering::Release);
    let frame = inner.pending.lock().unwrap_or_else(|e| e.into_inner()).take();
    let picture = inner.picture.load(Ordering::Acquire);
    let (Some(api), Some(frame)) = (api(), frame) else { return G_SOURCE_REMOVE };
    let len = frame.width as usize * frame.height as usize * 4;
    if picture == 0 || frame.width == 0 || frame.height == 0 || frame.rgba.len() < len {
        return G_SOURCE_REMOVE;
    }

    let bytes = if inner.mirror.load(Ordering::Relaxed) {
        let mut flipped = Vec::new();
        crate::copy_rgba(&frame.rgba, frame.width, frame.height, true, false, &mut flipped);
        let flipped = Box::into_raw(Box::new(flipped));
        (api.g_bytes_new_with_free_func)((*flipped).as_ptr() as *const c_void, len, release_vec_bytes, flipped as GPointer)
    } else {
        let pixels = Box::into_raw(Box::new(frame.rgba));
        (api.g_bytes_new_with_free_func)((*pixels).as_ptr() as *const c_void, len, release_arc_bytes, pixels as GPointer)
    };
    let texture = (api.gdk_memory_texture_new)(
        frame.width as c_int,
        frame.height as c_int,
        GDK_MEMORY_R8G8B8A8,
        bytes,
        frame.width as usize * 4,
    );
    (api.g_bytes_unref)(bytes);
    if texture.is_null() {
        log::warn!("nsc-view: gdk_memory_texture_new failed for {}x{}", frame.width, frame.height);
        return G_SOURCE_REMOVE;
    }
    (api.gtk_picture_set_paintable)(picture as GPointer, texture);
    (api.g_object_unref)(texture);
    G_SOURCE_REMOVE
}
