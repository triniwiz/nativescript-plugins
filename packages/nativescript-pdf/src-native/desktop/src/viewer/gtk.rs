//! The Linux view: a GtkScrolledWindow around `NSCPdfCanvas`, a GtkWidget subclass implementing
//! GtkScrollable that snapshots cached tiles as GdkTextures. Uses only GTK 4.6 API.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use super::frame::Op;
use super::tiles::TEXTURE_RELEASE;
use super::view::SharedState;

type GType = usize;
type GPointer = *mut c_void;
type GBoolean = c_int;
type GCallback = unsafe extern "C" fn();

#[repr(C)]
struct GTypeQuery {
    type_: GType,
    type_name: *const c_char,
    class_size: c_uint,
    instance_size: c_uint,
}

#[repr(C)]
struct GInterfaceInfo {
    interface_init: Option<unsafe extern "C" fn(GPointer, GPointer)>,
    interface_finalize: Option<unsafe extern "C" fn(GPointer, GPointer)>,
    interface_data: GPointer,
}

#[repr(C)]
struct GdkRgba {
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
}

#[repr(C)]
struct GrapheneRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[link(name = "gtk-4")]
#[link(name = "gobject-2.0")]
#[link(name = "glib-2.0")]
extern "C" {
    fn g_type_register_static_simple(
        parent: GType,
        name: *const c_char,
        class_size: c_uint,
        class_init: unsafe extern "C" fn(GPointer, GPointer),
        instance_size: c_uint,
        instance_init: unsafe extern "C" fn(GPointer, GPointer),
        flags: c_int,
    ) -> GType;
    fn g_type_from_name(name: *const c_char) -> GType;
    fn g_type_query(type_: GType, query: *mut GTypeQuery);
    fn g_type_add_interface_static(instance_type: GType, interface_type: GType, info: *const GInterfaceInfo);
    fn g_type_class_peek_parent(klass: GPointer) -> GPointer;
    fn g_object_class_override_property(klass: GPointer, property_id: c_uint, name: *const c_char);
    fn g_object_new_with_properties(type_: GType, n: c_uint, names: *const *const c_char, values: GPointer) -> GPointer;
    fn g_object_ref_sink(object: GPointer) -> GPointer;
    fn g_object_ref(object: GPointer) -> GPointer;
    fn g_object_unref(object: GPointer);
    fn g_signal_connect_data(
        instance: GPointer,
        signal: *const c_char,
        handler: GCallback,
        data: GPointer,
        destroy: GPointer,
        flags: c_int,
    ) -> c_ulong;
    fn g_signal_handler_disconnect(instance: GPointer, id: c_ulong);
    fn g_value_get_object(value: GPointer) -> GPointer;
    fn g_value_set_object(value: GPointer, object: GPointer);
    fn g_value_get_enum(value: GPointer) -> c_int;
    fn g_value_set_enum(value: GPointer, v: c_int);
    fn g_idle_add_full(priority: c_int, func: unsafe extern "C" fn(GPointer) -> GBoolean, data: GPointer, notify: GPointer) -> c_uint;
    fn g_timeout_add_full(
        priority: c_int,
        interval: c_uint,
        func: unsafe extern "C" fn(GPointer) -> GBoolean,
        data: GPointer,
        notify: GPointer,
    ) -> c_uint;
    fn g_source_remove(id: c_uint) -> GBoolean;
    fn g_bytes_new_with_free_func(data: *const c_void, size: usize, free: unsafe extern "C" fn(GPointer), user: GPointer) -> GPointer;
    fn g_bytes_unref(bytes: GPointer);

    fn gtk_is_initialized() -> GBoolean;
    fn gtk_widget_get_type() -> GType;
    fn gtk_scrollable_get_type() -> GType;
    fn gtk_scrolled_window_new() -> GPointer;
    fn gtk_scrolled_window_set_child(window: GPointer, child: GPointer);
    fn gtk_scrolled_window_set_policy(window: GPointer, hpolicy: c_int, vpolicy: c_int);
    fn gtk_scrolled_window_set_kinetic_scrolling(window: GPointer, kinetic: GBoolean);
    fn gtk_widget_queue_draw(widget: GPointer);
    fn gtk_widget_get_width(widget: GPointer) -> c_int;
    fn gtk_widget_get_height(widget: GPointer) -> c_int;
    fn gtk_widget_get_scale_factor(widget: GPointer) -> c_int;
    fn gtk_widget_set_overflow(widget: GPointer, overflow: c_int);
    fn gtk_widget_set_focusable(widget: GPointer, focusable: GBoolean);
    fn gtk_widget_grab_focus(widget: GPointer) -> GBoolean;
    fn gtk_widget_set_hexpand(widget: GPointer, expand: GBoolean);
    fn gtk_widget_set_vexpand(widget: GPointer, expand: GBoolean);
    fn gtk_widget_add_controller(widget: GPointer, controller: GPointer);
    fn gtk_widget_set_cursor_from_name(widget: GPointer, name: *const c_char);
    fn gtk_widget_get_clipboard(widget: GPointer) -> GPointer;
    fn gtk_adjustment_configure(adj: GPointer, value: f64, lower: f64, upper: f64, step: f64, page_inc: f64, page_size: f64);
    fn gtk_adjustment_get_value(adj: GPointer) -> f64;
    fn gtk_snapshot_append_color(snapshot: GPointer, color: *const GdkRgba, bounds: *const GrapheneRect);
    fn gtk_snapshot_append_texture(snapshot: GPointer, texture: GPointer, bounds: *const GrapheneRect);
    fn gdk_memory_texture_new(width: c_int, height: c_int, format: c_int, bytes: GPointer, stride: usize) -> GPointer;
    fn gdk_clipboard_set_text(clipboard: GPointer, text: *const c_char);
    fn gtk_gesture_click_new() -> GPointer;
    fn gtk_gesture_drag_new() -> GPointer;
    fn gtk_gesture_zoom_new() -> GPointer;
    fn gtk_gesture_single_set_button(gesture: GPointer, button: c_uint);
    fn gtk_gesture_drag_get_start_point(gesture: GPointer, x: *mut f64, y: *mut f64) -> GBoolean;
    fn gtk_gesture_get_bounding_box_center(gesture: GPointer, x: *mut f64, y: *mut f64) -> GBoolean;
    fn gtk_gesture_set_state(gesture: GPointer, state: c_int) -> GBoolean;
    fn gtk_event_controller_scroll_new(flags: c_int) -> GPointer;
    fn gtk_event_controller_motion_new() -> GPointer;
    fn gtk_event_controller_key_new() -> GPointer;
    fn gtk_event_controller_get_current_event_state(controller: GPointer) -> c_uint;
    fn gtk_event_controller_get_current_event_device(controller: GPointer) -> GPointer;
    fn gdk_device_get_source(device: GPointer) -> c_int;
}

const OFF_SET_PROPERTY: usize = 24;
const OFF_GET_PROPERTY: usize = 32;
const OFF_DISPOSE: usize = 40;
const OFF_FINALIZE: usize = 48;
const OFF_SIZE_ALLOCATE: usize = 200;
const OFF_MEASURE: usize = 232;
const OFF_SNAPSHOT: usize = 320;

const PROP_HADJUSTMENT: c_uint = 1;
const PROP_VADJUSTMENT: c_uint = 2;
const PROP_HSCROLL_POLICY: c_uint = 3;
const PROP_VSCROLL_POLICY: c_uint = 4;

const GDK_MEMORY_B8G8R8A8_PREMULTIPLIED: c_int = 0;
const GDK_CONTROL_MASK: c_uint = 1 << 2;
const GDK_SOURCE_TOUCHSCREEN: c_int = 3;
const GTK_OVERFLOW_HIDDEN: c_int = 1;
const GTK_EVENT_SEQUENCE_DENIED: c_int = 2;
const GTK_EVENT_CONTROLLER_SCROLL_BOTH_AXES: c_int = 3;
const GTK_POLICY_AUTOMATIC: c_int = 1;
const GTK_POLICY_EXTERNAL: c_int = 3;
const G_PRIORITY_HIGH_IDLE: c_int = 100;
const G_PRIORITY_DEFAULT: c_int = 0;
const G_SOURCE_REMOVE: GBoolean = 0;
const G_SOURCE_CONTINUE: GBoolean = 1;
const KEY_A: c_uint = 0x061;
const KEY_C: c_uint = 0x063;
const KEY_ESCAPE: c_uint = 0xff1b;

const SNAP_DELAY_MS: c_uint = 160;
const SNAP_DURATION: Duration = Duration::from_millis(180);

pub fn available() -> bool {
    unsafe { gtk_is_initialized() != 0 }
}

struct TypeInfo {
    type_: GType,
    data_offset: usize,
}

static TYPE: OnceLock<TypeInfo> = OnceLock::new();
static mut PARENT_CLASS: GPointer = std::ptr::null_mut();

fn canvas_type() -> &'static TypeInfo {
    TYPE.get_or_init(|| unsafe {
        let mut query = GTypeQuery { type_: 0, type_name: std::ptr::null(), class_size: 0, instance_size: 0 };
        g_type_query(gtk_widget_get_type(), &mut query);
        let data_offset = (query.instance_size as usize).next_multiple_of(std::mem::align_of::<usize>());
        let existing = g_type_from_name(c"NSCPdfCanvas".as_ptr());
        let type_ = if existing != 0 {
            existing
        } else {
            let t = g_type_register_static_simple(
                gtk_widget_get_type(),
                c"NSCPdfCanvas".as_ptr(),
                query.class_size,
                class_init,
                (data_offset + std::mem::size_of::<usize>()) as c_uint,
                instance_init,
                0,
            );
            let info = GInterfaceInfo { interface_init: Some(scrollable_init), interface_finalize: None, interface_data: std::ptr::null_mut() };
            g_type_add_interface_static(t, gtk_scrollable_get_type(), &info);
            t
        };
        let _ = TEXTURE_RELEASE.set(release_texture);
        TypeInfo { type_, data_offset }
    })
}

fn release_texture(texture: usize) {
    unsafe { g_object_unref(texture as GPointer) };
}

unsafe fn set_slot(klass: GPointer, offset: usize, f: *const c_void) {
    *((klass as *mut u8).add(offset) as *mut *const c_void) = f;
}

unsafe extern "C" fn scrollable_init(_iface: GPointer, _data: GPointer) {}

unsafe extern "C" fn class_init(klass: GPointer, _data: GPointer) {
    PARENT_CLASS = g_type_class_peek_parent(klass);
    set_slot(klass, OFF_SET_PROPERTY, set_property as *const c_void);
    set_slot(klass, OFF_GET_PROPERTY, get_property as *const c_void);
    set_slot(klass, OFF_DISPOSE, dispose as *const c_void);
    set_slot(klass, OFF_FINALIZE, finalize as *const c_void);
    set_slot(klass, OFF_SIZE_ALLOCATE, size_allocate as *const c_void);
    set_slot(klass, OFF_MEASURE, measure as *const c_void);
    set_slot(klass, OFF_SNAPSHOT, snapshot as *const c_void);
    g_object_class_override_property(klass, PROP_HADJUSTMENT, c"hadjustment".as_ptr());
    g_object_class_override_property(klass, PROP_VADJUSTMENT, c"vadjustment".as_ptr());
    g_object_class_override_property(klass, PROP_HSCROLL_POLICY, c"hscroll-policy".as_ptr());
    g_object_class_override_property(klass, PROP_VSCROLL_POLICY, c"vscroll-policy".as_ptr());
}

struct CanvasData {
    host: Option<Rc<Host>>,
    hadj: GPointer,
    vadj: GPointer,
    hid: c_ulong,
    vid: c_ulong,
    hpolicy: c_int,
    vpolicy: c_int,
}

unsafe fn data_slot(instance: GPointer) -> *mut *mut CanvasData {
    (instance as *mut u8).add(canvas_type().data_offset) as *mut *mut CanvasData
}

unsafe fn data<'a>(instance: GPointer) -> Option<&'a mut CanvasData> {
    let ptr = *data_slot(instance);
    (!ptr.is_null()).then(|| &mut *ptr)
}

unsafe fn host(instance: GPointer) -> Option<Rc<Host>> {
    data(instance).and_then(|d| d.host.clone())
}

unsafe extern "C" fn instance_init(instance: GPointer, _klass: GPointer) {
    *data_slot(instance) = Box::into_raw(Box::new(CanvasData {
        host: None,
        hadj: std::ptr::null_mut(),
        vadj: std::ptr::null_mut(),
        hid: 0,
        vid: 0,
        hpolicy: 0,
        vpolicy: 0,
    }));
}

unsafe fn set_adjustment(instance: GPointer, vertical: bool, adj: GPointer) {
    let Some(d) = data(instance) else { return };
    let (slot, id) = if vertical { (&mut d.vadj, &mut d.vid) } else { (&mut d.hadj, &mut d.hid) };
    if *slot == adj {
        return;
    }
    if !slot.is_null() {
        if *id != 0 {
            g_signal_handler_disconnect(*slot, *id);
        }
        g_object_unref(*slot);
    }
    *slot = adj;
    *id = 0;
    if !adj.is_null() {
        g_object_ref_sink(adj);
        *id = g_signal_connect_data(
            adj,
            c"value-changed".as_ptr(),
            std::mem::transmute::<unsafe extern "C" fn(GPointer, GPointer), GCallback>(on_value_changed),
            instance,
            std::ptr::null_mut(),
            0,
        );
    }
    if let Some(h) = d.host.clone() {
        h.sync();
    }
}

unsafe extern "C" fn set_property(object: GPointer, id: c_uint, value: GPointer, _pspec: GPointer) {
    match id {
        PROP_HADJUSTMENT => set_adjustment(object, false, g_value_get_object(value)),
        PROP_VADJUSTMENT => set_adjustment(object, true, g_value_get_object(value)),
        PROP_HSCROLL_POLICY => {
            if let Some(d) = data(object) {
                d.hpolicy = g_value_get_enum(value);
            }
        }
        PROP_VSCROLL_POLICY => {
            if let Some(d) = data(object) {
                d.vpolicy = g_value_get_enum(value);
            }
        }
        _ => {}
    }
}

unsafe extern "C" fn get_property(object: GPointer, id: c_uint, value: GPointer, _pspec: GPointer) {
    let Some(d) = data(object) else { return };
    match id {
        PROP_HADJUSTMENT => g_value_set_object(value, d.hadj),
        PROP_VADJUSTMENT => g_value_set_object(value, d.vadj),
        PROP_HSCROLL_POLICY => g_value_set_enum(value, d.hpolicy),
        PROP_VSCROLL_POLICY => g_value_set_enum(value, d.vpolicy),
        _ => {}
    }
}

type ObjectFn = unsafe extern "C" fn(GPointer);

unsafe fn parent_slot<T>(offset: usize) -> Option<T> {
    if PARENT_CLASS.is_null() {
        return None;
    }
    let f = *((PARENT_CLASS as *const u8).add(offset) as *const *const c_void);
    (!f.is_null()).then(|| std::mem::transmute_copy(&f))
}

unsafe extern "C" fn dispose(object: GPointer) {
    set_adjustment(object, false, std::ptr::null_mut());
    set_adjustment(object, true, std::ptr::null_mut());
    if let Some(d) = data(object) {
        if let Some(h) = d.host.take() {
            h.canvas.set(std::ptr::null_mut());
        }
    }
    if let Some(parent) = parent_slot::<ObjectFn>(OFF_DISPOSE) {
        parent(object);
    }
}

unsafe extern "C" fn finalize(object: GPointer) {
    let slot = data_slot(object);
    if !(*slot).is_null() {
        drop(Box::from_raw(*slot));
        *slot = std::ptr::null_mut();
    }
    if let Some(parent) = parent_slot::<ObjectFn>(OFF_FINALIZE) {
        parent(object);
    }
}

unsafe extern "C" fn measure(
    _widget: GPointer,
    _orientation: c_int,
    _for_size: c_int,
    minimum: *mut c_int,
    natural: *mut c_int,
    minimum_baseline: *mut c_int,
    natural_baseline: *mut c_int,
) {
    *minimum = 0;
    *natural = 0;
    *minimum_baseline = -1;
    *natural_baseline = -1;
}

unsafe extern "C" fn size_allocate(widget: GPointer, width: c_int, height: c_int, _baseline: c_int) {
    if let Some(h) = host(widget) {
        let scale = gtk_widget_get_scale_factor(widget).max(1) as f32;
        h.state.borrow_mut().set_viewport(width as f32, height as f32, scale);
        h.sync();
    }
}

unsafe extern "C" fn snapshot(widget: GPointer, snapshot: GPointer) {
    if let Some(h) = host(widget) {
        h.snapshot(widget, snapshot);
    }
}

fn rgba(color: u32) -> GdkRgba {
    GdkRgba {
        red: ((color >> 16) & 0xFF) as f32 / 255.,
        green: ((color >> 8) & 0xFF) as f32 / 255.,
        blue: (color & 0xFF) as f32 / 255.,
        alpha: (color >> 24) as f32 / 255.,
    }
}

unsafe extern "C" fn free_pixels(data: GPointer) {
    super::tiles::recycle(*Box::from_raw(data as *mut Vec<u8>));
}

unsafe fn make_texture(width: u32, height: u32, pixels: Vec<u8>) -> GPointer {
    let len = pixels.len();
    let boxed = Box::into_raw(Box::new(pixels));
    let bytes = g_bytes_new_with_free_func((*boxed).as_ptr() as *const c_void, len, free_pixels, boxed as GPointer);
    let texture = gdk_memory_texture_new(width as c_int, height as c_int, GDK_MEMORY_B8G8R8A8_PREMULTIPLIED, bytes, width as usize * 4);
    g_bytes_unref(bytes);
    texture
}

thread_local! {
    static HOSTS: RefCell<HashMap<u64, Weak<Host>>> = RefCell::new(HashMap::new());
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct Snap {
    from: [f64; 2],
    to: [f64; 2],
    start: Instant,
}

struct Host {
    id: u64,
    state: SharedState,
    scrolled: Cell<GPointer>,
    canvas: Cell<GPointer>,
    syncing: Cell<bool>,
    zoom_start: Cell<f32>,
    pointer: Cell<[f64; 2]>,
    drag_start: Cell<[f64; 2]>,
    dragged: Cell<bool>,
    selecting: Cell<bool>,
    link_cursor: Cell<bool>,
    snap_timer: Cell<c_uint>,
    snap_tick: Cell<c_uint>,
    snap: RefCell<Option<Snap>>,
    /// The scrolled window's policy matches this `scrollEnabled` value.
    scroll_applied: Cell<bool>,
}

unsafe extern "C" fn idle_wake(data: GPointer) -> GBoolean {
    let id = data as u64;
    if let Some(h) = HOSTS.with(|hosts| hosts.borrow().get(&id).and_then(Weak::upgrade)) {
        h.wake();
    }
    G_SOURCE_REMOVE
}

unsafe fn connect(instance: GPointer, signal: &std::ffi::CStr, handler: *const c_void, data: GPointer) {
    g_signal_connect_data(instance, signal.as_ptr(), std::mem::transmute::<*const c_void, GCallback>(handler), data, std::ptr::null_mut(), 0);
}

impl Host {
    fn canvas_ptr(&self) -> GPointer {
        self.canvas.get()
    }

    fn queue_draw(&self) {
        let canvas = self.canvas_ptr();
        if !canvas.is_null() {
            unsafe { gtk_widget_queue_draw(canvas) };
        }
    }

    fn wake(&self) {
        let (changed, dirty) = {
            let mut s = self.state.borrow_mut();
            let changed = s.pump();
            s.schedule();
            (changed, s.scroll_dirty)
        };
        if dirty {
            self.sync();
        } else if changed {
            self.queue_draw();
        }
    }

    /// Mirrors the view's scroll and content size into the adjustments, then redraws.
    fn sync(&self) {
        let canvas = self.canvas_ptr();
        if canvas.is_null() {
            return;
        }
        let (content, scroll, viewport, scroll_enabled) = {
            let mut s = self.state.borrow_mut();
            s.scroll_dirty = false;
            (s.content_size(), s.scroll, s.viewport, s.opts.scroll_enabled)
        };
        if scroll_enabled != self.scroll_applied.get() {
            self.scroll_applied.set(scroll_enabled);
            let scrolled = self.scrolled.get();
            if !scrolled.is_null() {
                let policy = if scroll_enabled { GTK_POLICY_AUTOMATIC } else { GTK_POLICY_EXTERNAL };
                unsafe {
                    gtk_scrolled_window_set_policy(scrolled, policy, policy);
                    gtk_scrolled_window_set_kinetic_scrolling(scrolled, scroll_enabled as GBoolean);
                }
            }
        }
        let Some(d) = (unsafe { data(canvas) }) else { return };
        let (hadj, vadj) = (d.hadj, d.vadj);
        self.syncing.set(true);
        unsafe {
            let (vw, vh) = (viewport[0] as f64, viewport[1] as f64);
            if !hadj.is_null() {
                gtk_adjustment_configure(hadj, scroll[0], 0., content[0].max(vw), 40., vw * 0.9, vw);
            }
            if !vadj.is_null() {
                gtk_adjustment_configure(vadj, scroll[1], 0., content[1].max(vh), 40., vh * 0.9, vh);
            }
        }
        self.syncing.set(false);
        self.queue_draw();
    }

    unsafe fn snapshot(&self, widget: GPointer, snapshot: GPointer) {
        let scale = gtk_widget_get_scale_factor(widget).max(1) as f32;
        let (w, h) = (gtk_widget_get_width(widget) as f32, gtk_widget_get_height(widget) as f32);
        let mut s = self.state.borrow_mut();
        if s.dpr != scale || s.viewport != [w, h] {
            s.set_viewport(w, h, scale);
        }
        s.pump();
        s.schedule();
        s.build_frame();
        let background = rgba(s.opts.background | 0xFF00_0000);
        gtk_snapshot_append_color(snapshot, &background, &GrapheneRect { x: 0., y: 0., width: w, height: h });
        let inv = 1. / s.dpr;
        let ops = std::mem::take(&mut s.ops);
        for op in &ops {
            match *op {
                Op::Fill { rect, color } => {
                    let bounds = GrapheneRect { x: rect.x as f32 * inv, y: rect.y as f32 * inv, width: rect.w as f32 * inv, height: rect.h as f32 * inv };
                    gtk_snapshot_append_color(snapshot, &rgba(color), &bounds);
                }
                Op::Image { rect, key } => {
                    let cache = if key.is_preview() { &mut s.previews } else { &mut s.tiles };
                    let Some(image) = cache.get_mut(&key) else { continue };
                    if image.texture == 0 {
                        let Some(pixels) = image.pixels.take() else { continue };
                        image.texture = make_texture(image.width, image.height, pixels) as usize;
                    }
                    if image.texture == 0 {
                        continue;
                    }
                    let bounds = GrapheneRect { x: rect.x as f32 * inv, y: rect.y as f32 * inv, width: rect.w as f32 * inv, height: rect.h as f32 * inv };
                    gtk_snapshot_append_texture(snapshot, image.texture as GPointer, &bounds);
                }
            }
        }
        s.ops = ops;
        let dirty = s.scroll_dirty;
        drop(s);
        if dirty {
            let id = self.id;
            g_idle_add_full(G_PRIORITY_HIGH_IDLE, idle_sync, id as GPointer, std::ptr::null_mut());
        }
    }

    fn schedule_snap(&self) {
        if !self.state.borrow().opts.paging {
            return;
        }
        unsafe {
            let previous = self.snap_timer.replace(0);
            if previous != 0 {
                g_source_remove(previous);
            }
            let id = g_timeout_add_full(G_PRIORITY_DEFAULT, SNAP_DELAY_MS, snap_timeout, self.id as GPointer, std::ptr::null_mut());
            self.snap_timer.set(id);
        }
    }

    fn start_snap(&self) {
        self.snap_timer.set(0);
        let Some(target) = self.state.borrow().snap_target() else { return };
        let from = self.state.borrow().scroll;
        *self.snap.borrow_mut() = Some(Snap { from, to: target, start: Instant::now() });
        if self.snap_tick.get() == 0 {
            let id = unsafe { g_timeout_add_full(G_PRIORITY_DEFAULT, 16, snap_step, self.id as GPointer, std::ptr::null_mut()) };
            self.snap_tick.set(id);
        }
    }

    fn step_snap(&self) -> bool {
        let Some((from, to, t)) = self.snap.borrow().as_ref().map(|s| (s.from, s.to, s.start.elapsed().as_secs_f64() / SNAP_DURATION.as_secs_f64())) else {
            self.snap_tick.set(0);
            return false;
        };
        let t = t.min(1.);
        let eased = 1. - (1. - t).powi(3);
        self.state.borrow_mut().scroll_to(from[0] + (to[0] - from[0]) * eased, from[1] + (to[1] - from[1]) * eased);
        self.sync();
        if t >= 1. {
            *self.snap.borrow_mut() = None;
            self.snap_tick.set(0);
            return false;
        }
        true
    }
}

unsafe extern "C" fn idle_sync(data: GPointer) -> GBoolean {
    let id = data as u64;
    if let Some(h) = HOSTS.with(|hosts| hosts.borrow().get(&id).and_then(Weak::upgrade)) {
        h.sync();
    }
    G_SOURCE_REMOVE
}

unsafe extern "C" fn snap_timeout(data: GPointer) -> GBoolean {
    let id = data as u64;
    if let Some(h) = HOSTS.with(|hosts| hosts.borrow().get(&id).and_then(Weak::upgrade)) {
        h.start_snap();
    }
    G_SOURCE_REMOVE
}

unsafe extern "C" fn snap_step(data: GPointer) -> GBoolean {
    let id = data as u64;
    match HOSTS.with(|hosts| hosts.borrow().get(&id).and_then(Weak::upgrade)) {
        Some(h) if h.step_snap() => G_SOURCE_CONTINUE,
        Some(h) => {
            h.snap_tick.set(0);
            G_SOURCE_REMOVE
        }
        None => G_SOURCE_REMOVE,
    }
}

unsafe extern "C" fn on_value_changed(_adj: GPointer, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    if h.syncing.get() {
        return;
    }
    if !h.state.borrow().opts.scroll_enabled {
        h.sync();
        return;
    }
    let Some(d) = data(canvas) else { return };
    let x = if d.hadj.is_null() { 0. } else { gtk_adjustment_get_value(d.hadj) };
    let y = if d.vadj.is_null() { 0. } else { gtk_adjustment_get_value(d.vadj) };
    {
        let mut s = h.state.borrow_mut();
        s.on_host_scroll(x, y);
        s.schedule();
    }
    h.queue_draw();
    if h.snap.borrow().is_none() {
        h.schedule_snap();
    }
}

unsafe extern "C" fn on_zoom_begin(gesture: GPointer, _sequence: GPointer, canvas: GPointer) {
    if let Some(h) = host(canvas) {
        if !h.state.borrow().opts.zoom_enabled {
            gtk_gesture_set_state(gesture, GTK_EVENT_SEQUENCE_DENIED);
            return;
        }
        h.zoom_start.set(h.state.borrow().zoom);
    }
}

unsafe extern "C" fn on_zoom_scale(gesture: GPointer, scale: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    if !h.state.borrow().opts.zoom_enabled {
        return;
    }
    let (mut x, mut y) = (0., 0.);
    let anchor = (gtk_gesture_get_bounding_box_center(gesture, &mut x, &mut y) != 0).then_some([x as f32, y as f32]);
    h.state.borrow_mut().zoom_to(h.zoom_start.get() * scale as f32, anchor);
    h.sync();
}

unsafe extern "C" fn on_scroll(controller: GPointer, _dx: f64, dy: f64, canvas: GPointer) -> GBoolean {
    let Some(h) = host(canvas) else { return 0 };
    if gtk_event_controller_get_current_event_state(controller) & GDK_CONTROL_MASK == 0 {
        return (!h.state.borrow().opts.scroll_enabled) as GBoolean;
    }
    if !h.state.borrow().opts.zoom_enabled {
        return 1;
    }
    let [x, y] = h.pointer.get();
    let zoom = h.state.borrow().zoom * (-dy * 0.15).exp() as f32;
    h.state.borrow_mut().zoom_to(zoom, Some([x as f32, y as f32]));
    h.sync();
    1
}

unsafe extern "C" fn on_motion(_controller: GPointer, x: f64, y: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    h.pointer.set([x, y]);
    if h.selecting.get() {
        return;
    }
    let over = {
        let mut s = h.state.borrow_mut();
        s.opts.links_enabled && s.link_at(x as f32, y as f32, false).is_some()
    };
    if over != h.link_cursor.get() {
        h.link_cursor.set(over);
        let name: *const c_char = if over { c"pointer".as_ptr() } else { std::ptr::null() };
        gtk_widget_set_cursor_from_name(canvas, name);
    }
}

unsafe extern "C" fn on_pressed(gesture: GPointer, n_press: c_int, x: f64, y: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    gtk_widget_grab_focus(canvas);
    if n_press != 2 {
        return;
    }
    let device = gtk_event_controller_get_current_event_device(gesture);
    if !device.is_null() && gdk_device_get_source(device) == GDK_SOURCE_TOUCHSCREEN {
        if h.state.borrow_mut().double_tap_zoom(x as f32, y as f32) {
            h.sync();
        }
    } else if h.state.borrow().opts.selection_enabled {
        h.state.borrow_mut().select_word(x as f32, y as f32);
        h.queue_draw();
    }
}

unsafe extern "C" fn on_released(_gesture: GPointer, n_press: c_int, x: f64, y: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    if n_press == 1 && !h.dragged.get() {
        h.state.borrow_mut().tap(x as f32, y as f32);
        h.sync();
    }
}

unsafe extern "C" fn on_drag_begin(gesture: GPointer, x: f64, y: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    h.dragged.set(false);
    let device = gtk_event_controller_get_current_event_device(gesture);
    if !h.state.borrow().opts.selection_enabled || (!device.is_null() && gdk_device_get_source(device) == GDK_SOURCE_TOUCHSCREEN) {
        gtk_gesture_set_state(gesture, GTK_EVENT_SEQUENCE_DENIED);
        return;
    }
    h.drag_start.set([x, y]);
    let hit = h.state.borrow_mut().select_begin(x as f32, y as f32);
    h.selecting.set(hit);
    h.queue_draw();
}

unsafe extern "C" fn on_drag_update(gesture: GPointer, dx: f64, dy: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    if dx.abs() + dy.abs() > 3. {
        h.dragged.set(true);
    }
    if !h.selecting.get() {
        return;
    }
    let (mut sx, mut sy) = (0., 0.);
    if gtk_gesture_drag_get_start_point(gesture, &mut sx, &mut sy) == 0 {
        [sx, sy] = h.drag_start.get();
    }
    if h.state.borrow_mut().select_update((sx + dx) as f32, (sy + dy) as f32) {
        h.queue_draw();
    }
}

unsafe extern "C" fn on_drag_end(_gesture: GPointer, _dx: f64, _dy: f64, canvas: GPointer) {
    let Some(h) = host(canvas) else { return };
    if h.selecting.replace(false) && h.dragged.get() {
        h.state.borrow_mut().select_end();
    }
}

unsafe extern "C" fn on_key(_controller: GPointer, keyval: c_uint, _keycode: c_uint, state: c_uint, canvas: GPointer) -> GBoolean {
    let Some(h) = host(canvas) else { return 0 };
    let ctrl = state & GDK_CONTROL_MASK != 0;
    match keyval {
        KEY_C | 0x043 if ctrl => {
            if !h.state.borrow().opts.copy_enabled {
                return 0;
            }
            let text = h.state.borrow().selected_text();
            if text.is_empty() {
                return 0;
            }
            if let Ok(text) = CString::new(text) {
                gdk_clipboard_set_text(gtk_widget_get_clipboard(canvas), text.as_ptr());
            }
            1
        }
        KEY_A | 0x041 if ctrl && h.state.borrow().opts.selection_enabled => {
            let page = h.state.borrow().current_page();
            h.state.borrow_mut().select_page_text(page);
            h.queue_draw();
            1
        }
        KEY_ESCAPE => {
            h.state.borrow_mut().clear_selection();
            h.queue_draw();
            1
        }
        _ => 0,
    }
}

/// Owns the GtkScrolledWindow handed to NativeScript.
pub struct GtkHost {
    host: Rc<Host>,
}

impl GtkHost {
    pub fn new(state: SharedState) -> Option<Self> {
        if !available() {
            return None;
        }
        let info = canvas_type();
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let host = Rc::new(Host {
            id,
            state: state.clone(),
            scrolled: Cell::new(std::ptr::null_mut()),
            canvas: Cell::new(std::ptr::null_mut()),
            syncing: Cell::new(false),
            zoom_start: Cell::new(1.),
            pointer: Cell::new([0., 0.]),
            drag_start: Cell::new([0., 0.]),
            dragged: Cell::new(false),
            selecting: Cell::new(false),
            link_cursor: Cell::new(false),
            snap_timer: Cell::new(0),
            snap_tick: Cell::new(0),
            snap: RefCell::new(None),
            scroll_applied: Cell::new(true),
        });
        HOSTS.with(|hosts| hosts.borrow_mut().insert(id, Rc::downgrade(&host)));
        unsafe {
            let canvas = g_object_new_with_properties(info.type_, 0, std::ptr::null(), std::ptr::null_mut());
            if canvas.is_null() {
                return None;
            }
            g_object_ref_sink(canvas);
            if let Some(d) = data(canvas) {
                d.host = Some(host.clone());
            }
            host.canvas.set(canvas);
            gtk_widget_set_overflow(canvas, GTK_OVERFLOW_HIDDEN);
            gtk_widget_set_focusable(canvas, 1);
            gtk_widget_set_hexpand(canvas, 1);
            gtk_widget_set_vexpand(canvas, 1);

            let zoom = gtk_gesture_zoom_new();
            connect(zoom, c"begin", on_zoom_begin as *const c_void, canvas);
            connect(zoom, c"scale-changed", on_zoom_scale as *const c_void, canvas);
            gtk_widget_add_controller(canvas, zoom);

            let scroll = gtk_event_controller_scroll_new(GTK_EVENT_CONTROLLER_SCROLL_BOTH_AXES);
            connect(scroll, c"scroll", on_scroll as *const c_void, canvas);
            gtk_widget_add_controller(canvas, scroll);

            let motion = gtk_event_controller_motion_new();
            connect(motion, c"motion", on_motion as *const c_void, canvas);
            gtk_widget_add_controller(canvas, motion);

            let click = gtk_gesture_click_new();
            gtk_gesture_single_set_button(click, 1);
            connect(click, c"pressed", on_pressed as *const c_void, canvas);
            connect(click, c"released", on_released as *const c_void, canvas);
            gtk_widget_add_controller(canvas, click);

            let drag = gtk_gesture_drag_new();
            gtk_gesture_single_set_button(drag, 1);
            connect(drag, c"drag-begin", on_drag_begin as *const c_void, canvas);
            connect(drag, c"drag-update", on_drag_update as *const c_void, canvas);
            connect(drag, c"drag-end", on_drag_end as *const c_void, canvas);
            gtk_widget_add_controller(canvas, drag);

            let key = gtk_event_controller_key_new();
            connect(key, c"key-pressed", on_key as *const c_void, canvas);
            gtk_widget_add_controller(canvas, key);

            let scrolled = gtk_scrolled_window_new();
            g_object_ref_sink(scrolled);
            gtk_scrolled_window_set_child(scrolled, canvas);
            g_object_unref(canvas);
            host.scrolled.set(scrolled);
        }
        state.borrow().set_waker(Some(Arc::new(move || unsafe {
            g_idle_add_full(G_PRIORITY_HIGH_IDLE, idle_wake, id as GPointer, std::ptr::null_mut());
        })));
        host.sync();
        Some(Self { host })
    }

    pub fn widget(&self) -> usize {
        self.host.scrolled.get() as usize
    }

    pub fn sync(&self) {
        self.host.sync();
    }

    pub fn dispose(self) {
        let host = self.host;
        HOSTS.with(|hosts| hosts.borrow_mut().remove(&host.id));
        host.state.borrow().set_waker(None);
        unsafe {
            for timer in [host.snap_timer.replace(0), host.snap_tick.replace(0)] {
                if timer != 0 {
                    g_source_remove(timer);
                }
            }
            let canvas = host.canvas.replace(std::ptr::null_mut());
            if !canvas.is_null() {
                g_object_ref(canvas);
                if let Some(d) = data(canvas) {
                    d.host = None;
                }
                g_object_unref(canvas);
            }
            let scrolled = host.scrolled.replace(std::ptr::null_mut());
            if !scrolled.is_null() {
                g_object_unref(scrolled);
            }
        }
    }
}
