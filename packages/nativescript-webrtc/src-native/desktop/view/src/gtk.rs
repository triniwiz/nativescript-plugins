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
    dmabuf: Option<DmaBufApi>,
}

#[allow(clippy::type_complexity)]
struct DmaBufApi {
    new: unsafe extern "C" fn() -> GPointer,
    set_display: unsafe extern "C" fn(GPointer, GPointer),
    set_width: unsafe extern "C" fn(GPointer, u32),
    set_height: unsafe extern "C" fn(GPointer, u32),
    set_fourcc: unsafe extern "C" fn(GPointer, u32),
    set_modifier: unsafe extern "C" fn(GPointer, u64),
    set_n_planes: unsafe extern "C" fn(GPointer, u32),
    set_fd: unsafe extern "C" fn(GPointer, u32, c_int),
    set_offset: unsafe extern "C" fn(GPointer, u32, u32),
    set_stride: unsafe extern "C" fn(GPointer, u32, u32),
    build: unsafe extern "C" fn(GPointer, GDestroyNotify, GPointer, *mut GPointer) -> GPointer,
    display_get_default: unsafe extern "C" fn() -> GPointer,
    g_clear_error: unsafe extern "C" fn(*mut GPointer),
    color: Option<ColorApi>,
    matrix: Option<MatrixApi>,
}

#[repr(C)]
struct Rect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

struct MatrixApi {
    snapshot_new: unsafe extern "C" fn() -> GPointer,
    push_color_matrix: unsafe extern "C" fn(GPointer, GPointer, GPointer),
    append_texture: unsafe extern "C" fn(GPointer, GPointer, *const Rect),
    pop: unsafe extern "C" fn(GPointer),
    free_to_paintable: unsafe extern "C" fn(GPointer, *const [f32; 2]) -> GPointer,
    matrix_alloc: unsafe extern "C" fn() -> GPointer,
    matrix_init_from_float: unsafe extern "C" fn(GPointer, *const [f32; 16]) -> GPointer,
    matrix_free: unsafe extern "C" fn(GPointer),
    vec4_alloc: unsafe extern "C" fn() -> GPointer,
    vec4_init: unsafe extern "C" fn(GPointer, f32, f32, f32, f32) -> GPointer,
    vec4_free: unsafe extern "C" fn(GPointer),
}

struct ColorApi {
    set_color_state: unsafe extern "C" fn(GPointer, GPointer),
    params_new: unsafe extern "C" fn() -> GPointer,
    set_color_primaries: unsafe extern "C" fn(GPointer, u32),
    set_transfer_function: unsafe extern "C" fn(GPointer, u32),
    set_matrix_coefficients: unsafe extern "C" fn(GPointer, u32),
    set_range: unsafe extern "C" fn(GPointer, c_int),
    build_color_state: unsafe extern "C" fn(GPointer, *mut GPointer) -> GPointer,
    color_state_unref: unsafe extern "C" fn(GPointer),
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
unsafe fn dmabuf_api() -> Option<DmaBufApi> {
    Some(DmaBufApi {
        new: required!(c"gdk_dmabuf_texture_builder_new"),
        set_display: required!(c"gdk_dmabuf_texture_builder_set_display"),
        set_width: required!(c"gdk_dmabuf_texture_builder_set_width"),
        set_height: required!(c"gdk_dmabuf_texture_builder_set_height"),
        set_fourcc: required!(c"gdk_dmabuf_texture_builder_set_fourcc"),
        set_modifier: required!(c"gdk_dmabuf_texture_builder_set_modifier"),
        set_n_planes: required!(c"gdk_dmabuf_texture_builder_set_n_planes"),
        set_fd: required!(c"gdk_dmabuf_texture_builder_set_fd"),
        set_offset: required!(c"gdk_dmabuf_texture_builder_set_offset"),
        set_stride: required!(c"gdk_dmabuf_texture_builder_set_stride"),
        build: required!(c"gdk_dmabuf_texture_builder_build"),
        display_get_default: required!(c"gdk_display_get_default"),
        g_clear_error: required!(c"g_clear_error"),
        color: color_api(),
        matrix: matrix_api(),
    })
}

#[allow(clippy::missing_transmute_annotations)]
unsafe fn matrix_api() -> Option<MatrixApi> {
    Some(MatrixApi {
        snapshot_new: required!(c"gtk_snapshot_new"),
        push_color_matrix: required!(c"gtk_snapshot_push_color_matrix"),
        append_texture: required!(c"gtk_snapshot_append_texture"),
        pop: required!(c"gtk_snapshot_pop"),
        free_to_paintable: required!(c"gtk_snapshot_free_to_paintable"),
        matrix_alloc: required!(c"graphene_matrix_alloc"),
        matrix_init_from_float: required!(c"graphene_matrix_init_from_float"),
        matrix_free: required!(c"graphene_matrix_free"),
        vec4_alloc: required!(c"graphene_vec4_alloc"),
        vec4_init: required!(c"graphene_vec4_init"),
        vec4_free: required!(c"graphene_vec4_free"),
    })
}

#[allow(clippy::missing_transmute_annotations)]
unsafe fn color_api() -> Option<ColorApi> {
    Some(ColorApi {
        set_color_state: required!(c"gdk_dmabuf_texture_builder_set_color_state"),
        params_new: required!(c"gdk_cicp_params_new"),
        set_color_primaries: required!(c"gdk_cicp_params_set_color_primaries"),
        set_transfer_function: required!(c"gdk_cicp_params_set_transfer_function"),
        set_matrix_coefficients: required!(c"gdk_cicp_params_set_matrix_coefficients"),
        set_range: required!(c"gdk_cicp_params_set_range"),
        build_color_state: required!(c"gdk_cicp_params_build_color_state"),
        color_state_unref: required!(c"gdk_color_state_unref"),
    })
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
            dmabuf: dmabuf_api(),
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

pub struct GpuFrame {
    pub fourcc: u32,
    pub width: u32,
    pub height: u32,
    pub planes: u32,
    pub modifier: u64,
    pub fds: [c_int; 4],
    pub offsets: [u32; 4],
    pub strides: [u32; 4],
    pub bt709: bool,
    pub full_range: bool,
    pub owner: Arc<dyn std::any::Any + Send + Sync>,
}

enum Pending {
    Pixels(Frame),
    Gpu(GpuFrame),
}

pub fn draws_gpu_frames() -> bool {
    api().is_some_and(|api| api.dmabuf.is_some())
}

struct Inner {
    /// Owned reference; 0 once released.
    picture: AtomicUsize,
    pending: Mutex<Option<Pending>>,
    gpu_failed: AtomicBool,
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
                gpu_failed: AtomicBool::new(false),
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
        self.queue(Pending::Pixels(frame));
    }

    pub fn push_gpu(&self, frame: GpuFrame) -> bool {
        if self.inner.gpu_failed.load(Ordering::Relaxed) {
            return false;
        }
        self.queue(Pending::Gpu(frame));
        true
    }

    fn queue(&self, frame: Pending) {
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

unsafe extern "C" fn release_owner(data: GPointer) {
    drop(Box::from_raw(data as *mut Arc<dyn std::any::Any + Send + Sync>));
}

unsafe fn color_state(api: &DmaBufApi, color: &ColorApi, frame: &GpuFrame, object_unref: unsafe extern "C" fn(GPointer)) -> GPointer {
    const BT709: u32 = 1;
    const BT601: u32 = 6;
    const SRGB_TRANSFER: u32 = 13;
    let params = (color.params_new)();
    (color.set_color_primaries)(params, BT709);
    (color.set_transfer_function)(params, SRGB_TRANSFER);
    (color.set_matrix_coefficients)(params, if frame.bt709 { BT709 } else { BT601 });
    (color.set_range)(params, frame.full_range as c_int);
    let mut error = std::ptr::null_mut();
    let state = (color.build_color_state)(params, &mut error);
    (api.g_clear_error)(&mut error);
    object_unref(params);
    state
}

const BT601_TO_BT709: [f32; 16] = [
    1.08640, 0.09655, -0.01411, 0.0,
    -0.07235, 0.84505, -0.02769, 0.0,
    -0.01405, 0.05840, 1.04180, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

unsafe fn as_bt709(matrix: &MatrixApi, texture: GPointer, width: f32, height: f32) -> GPointer {
    let snapshot = (matrix.snapshot_new)();
    let colors = (matrix.matrix_init_from_float)((matrix.matrix_alloc)(), &BT601_TO_BT709);
    let offset = (matrix.vec4_init)((matrix.vec4_alloc)(), 0.0, 0.0, 0.0, 0.0);
    (matrix.push_color_matrix)(snapshot, colors, offset);
    (matrix.append_texture)(snapshot, texture, &Rect { x: 0.0, y: 0.0, width, height });
    (matrix.pop)(snapshot);
    (matrix.matrix_free)(colors);
    (matrix.vec4_free)(offset);
    (matrix.free_to_paintable)(snapshot, &[width, height])
}

unsafe fn present_gpu(api: &Api, picture: GPointer, frame: GpuFrame) -> bool {
    let Some(dmabuf) = api.dmabuf.as_ref() else { return false };
    let builder = (dmabuf.new)();
    (dmabuf.set_display)(builder, (dmabuf.display_get_default)());
    (dmabuf.set_width)(builder, frame.width);
    (dmabuf.set_height)(builder, frame.height);
    (dmabuf.set_fourcc)(builder, frame.fourcc);
    (dmabuf.set_modifier)(builder, frame.modifier);
    (dmabuf.set_n_planes)(builder, frame.planes);
    for plane in 0..frame.planes.min(4) {
        (dmabuf.set_fd)(builder, plane, frame.fds[plane as usize]);
        (dmabuf.set_offset)(builder, plane, frame.offsets[plane as usize]);
        (dmabuf.set_stride)(builder, plane, frame.strides[plane as usize]);
    }
    if let Some(color) = &dmabuf.color {
        let state = color_state(dmabuf, color, &frame, api.g_object_unref);
        if !state.is_null() {
            (color.set_color_state)(builder, state);
            (color.color_state_unref)(state);
        }
    }
    let owner = Box::into_raw(Box::new(frame.owner)) as GPointer;
    let mut error = std::ptr::null_mut();
    let texture = (dmabuf.build)(builder, release_owner, owner, &mut error);
    (api.g_object_unref)(builder);
    if texture.is_null() {
        log::warn!("nsc-view: GTK does not take the decoder's pictures; drawing copies instead");
        (dmabuf.g_clear_error)(&mut error);
        release_owner(owner);
        return false;
    }
    let corrected = match &dmabuf.matrix {
        Some(matrix) if frame.bt709 && dmabuf.color.is_none() => {
            as_bt709(matrix, texture, frame.width as f32, frame.height as f32)
        }
        _ => std::ptr::null_mut(),
    };
    (api.gtk_picture_set_paintable)(picture, if corrected.is_null() { texture } else { corrected });
    if !corrected.is_null() {
        (api.g_object_unref)(corrected);
    }
    (api.g_object_unref)(texture);
    true
}

unsafe extern "C" fn present(data: GPointer) -> GBoolean {
    let inner = &*(data as *const Inner);
    inner.queued.store(false, Ordering::Release);
    let frame = inner.pending.lock().unwrap_or_else(|e| e.into_inner()).take();
    let picture = inner.picture.load(Ordering::Acquire);
    let (Some(api), Some(frame)) = (api(), frame) else { return G_SOURCE_REMOVE };
    let frame = match frame {
        Pending::Pixels(frame) => frame,
        Pending::Gpu(frame) => {
            if picture != 0 && !present_gpu(api, picture as GPointer, frame) {
                inner.gpu_failed.store(true, Ordering::Relaxed);
            }
            return G_SOURCE_REMOVE;
        }
    };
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
