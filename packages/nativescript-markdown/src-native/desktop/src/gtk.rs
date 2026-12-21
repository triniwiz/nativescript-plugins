//! Math for GTK 4: a widget that draws laid-out TeX with cairo, either alone (display math) or
//! over the spaces its only child, a label, reserves with Pango shape attributes (inline math).
//! GtkLabel is final, so the drawing lives in this parent. GTK, Pango and cairo are looked up in
//! the running process, so the module doesn't link them.

use markdown_core::schema::{layout, math_paint, math_verb};
use napi::sys::{self, Status, napi_callback_info, napi_env, napi_value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

type P = *mut c_void;
type GType = usize;

const PANGO_SCALE: f64 = 1024.0;
/// GObjectClass.dispose and GtkWidgetClass.css_changed and snapshot; GTK 4 keeps its class
/// structs ABI-stable.
const DISPOSE: usize = 40;
const CSS_CHANGED: usize = 304;
const SNAPSHOT: usize = 320;
/// Marks an index whose TeX is display style.
const DISPLAY: u32 = 1 << 31;
/// U+FFFC, the placeholder each inline formula takes in the label's text.
const PLACEHOLDER_BYTES: u32 = 3;

#[repr(C)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[repr(C)]
#[derive(Default)]
struct PangoRect {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

#[repr(C)]
struct PangoAttribute {
    klass: P,
    start_index: c_uint,
    end_index: c_uint,
}

#[repr(C)]
struct TypeQuery {
    ty: GType,
    name: *const c_char,
    class_size: c_uint,
    instance_size: c_uint,
}

unsafe extern "C" {
    fn dlsym(handle: P, name: *const c_char) -> P;
}

macro_rules! api {
    ($($name:ident: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Api {
            $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        fn load() -> Option<Api> {
            unsafe {
                Some(Api {
                    $($name: {
                        let p = dlsym(null_mut(), concat!(stringify!($name), "\0").as_ptr().cast());
                        if p.is_null() {
                            return None;
                        }
                        std::mem::transmute::<P, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(p)
                    },)*
                })
            }
        }
    };
}

api! {
    g_type_from_name: fn(*const c_char) -> GType;
    g_type_query: fn(GType, *mut TypeQuery);
    g_type_register_static_simple: fn(GType, *const c_char, c_uint, P, c_uint, P, c_uint) -> GType;
    g_type_class_peek_parent: fn(P) -> P;
    g_object_new_with_properties: fn(GType, c_uint, P, P) -> P;
    g_object_ref_sink: fn(P) -> P;
    g_quark_from_static_string: fn(*const c_char) -> u32;
    g_object_get_qdata: fn(P, u32) -> P;
    g_object_set_qdata_full: fn(P, u32, P, P);
    gtk_widget_get_type: fn() -> GType;
    gtk_widget_get_width: fn(P) -> c_int;
    gtk_widget_get_first_child: fn(P) -> P;
    gtk_widget_set_parent: fn(P, P);
    gtk_widget_unparent: fn(P);
    gtk_widget_set_layout_manager: fn(P, P);
    gtk_widget_set_size_request: fn(P, c_int, c_int);
    gtk_widget_queue_draw: fn(P);
    gtk_widget_translate_coordinates: fn(P, P, f64, f64, *mut f64, *mut f64) -> c_int;
    gtk_bin_layout_new: fn() -> P;
    gtk_label_get_layout: fn(P) -> P;
    gtk_label_get_layout_offsets: fn(P, *mut c_int, *mut c_int);
    gtk_label_set_attributes: fn(P, P);
    gtk_snapshot_append_cairo: fn(P, *const Rect) -> P;
    pango_attr_list_new: fn() -> P;
    pango_attr_list_unref: fn(P);
    pango_attr_list_insert: fn(P, P);
    pango_attr_shape_new: fn(*const PangoRect, *const PangoRect) -> P;
    pango_layout_index_to_pos: fn(P, c_int, *mut PangoRect);
    pango_layout_index_to_line_x: fn(P, c_int, c_int, *mut c_int, *mut c_int);
    pango_layout_get_iter: fn(P) -> P;
    pango_layout_iter_next_line: fn(P) -> c_int;
    pango_layout_iter_get_baseline: fn(P) -> c_int;
    pango_layout_iter_free: fn(P);
    cairo_destroy: fn(P);
    cairo_translate: fn(P, f64, f64);
    cairo_scale: fn(P, f64, f64);
    cairo_new_path: fn(P);
    cairo_move_to: fn(P, f64, f64);
    cairo_line_to: fn(P, f64, f64);
    cairo_curve_to: fn(P, f64, f64, f64, f64, f64, f64);
    cairo_close_path: fn(P);
    cairo_set_source_rgba: fn(P, f64, f64, f64, f64);
    cairo_set_line_width: fn(P, f64);
    cairo_fill: fn(P);
    cairo_stroke: fn(P);
}

struct Gtk {
    api: Api,
    ty: GType,
    quark: u32,
    /// GTK 4.10+.
    widget_color: Option<unsafe extern "C" fn(P, *mut [f32; 4])>,
}

static GTK: OnceLock<Option<Gtk>> = OnceLock::new();
static PARENT_SNAPSHOT: AtomicUsize = AtomicUsize::new(0);
static PARENT_DISPOSE: AtomicUsize = AtomicUsize::new(0);
static PARENT_CSS_CHANGED: AtomicUsize = AtomicUsize::new(0);

fn gtk() -> Option<&'static Gtk> {
    GTK.get_or_init(|| {
        let api = load()?;
        unsafe {
            let mut ty = (api.g_type_from_name)(c"NscMarkdownMath".as_ptr());
            if ty == 0 {
                let parent = (api.gtk_widget_get_type)();
                let mut q = TypeQuery { ty: 0, name: null(), class_size: 0, instance_size: 0 };
                (api.g_type_query)(parent, &mut q);
                ty = (api.g_type_register_static_simple)(
                    parent,
                    c"NscMarkdownMath".as_ptr(),
                    q.class_size,
                    class_init as P,
                    q.instance_size,
                    null_mut(),
                    0,
                );
            }
            let quark = (api.g_quark_from_static_string)(c"nsc-markdown-math".as_ptr());
            let p = dlsym(null_mut(), c"gtk_widget_get_color".as_ptr());
            let widget_color = (!p.is_null()).then(|| std::mem::transmute::<P, unsafe extern "C" fn(P, *mut [f32; 4])>(p));
            Some(Gtk { api, ty, quark, widget_color })
        }
    })
    .as_ref()
}

/// TeX laid out in em, in the core's `math` record format.
struct Math {
    bytes: Vec<u8>,
    width: f64,
    height: f64,
    depth: f64,
}

struct Host {
    /// Null for display math, which the widget draws alone.
    label: P,
    /// ARGB for parts without their own color; 0 uses `css`.
    color: u32,
    /// The widget's CSS color, read when its style changes; reading it while drawing drops the frame.
    css: u32,
    /// Pixels per em.
    size: f64,
    /// Byte offsets of the placeholders in the label's text, with their math.
    items: Vec<(u32, Rc<Math>)>,
}

thread_local! {
    /// Inline and display layouts by TeX.
    static CACHE: RefCell<[HashMap<String, Option<Rc<Math>>>; 2]> = RefCell::new([HashMap::new(), HashMap::new()]);
}

fn math(tex: &str, display: bool) -> Option<Rc<Math>> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let c = &mut c[display as usize];
        if let Some(m) = c.get(tex) {
            return m.clone();
        }
        if c.len() >= 512 {
            c.clear();
        }
        let m = markdown_core::math::render(tex, display).map(|bytes| {
            let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as f64;
            Rc::new(Math {
                width: f(layout::math::WIDTH),
                height: f(layout::math::HEIGHT),
                depth: f(layout::math::DEPTH),
                bytes,
            })
        });
        c.insert(tex.to_owned(), m.clone());
        m
    })
}

/// Runs on the first instance, after `gtk()` has registered the type.
unsafe extern "C" fn class_init(klass: P, _data: P) {
    let Some(g) = gtk() else { return };
    let api = &g.api;
    unsafe {
        let parent = (api.g_type_class_peek_parent)(klass) as *const u8;
        PARENT_SNAPSHOT.store(*(parent.add(SNAPSHOT) as *const usize), Ordering::Relaxed);
        PARENT_DISPOSE.store(*(parent.add(DISPOSE) as *const usize), Ordering::Relaxed);
        PARENT_CSS_CHANGED.store(*(parent.add(CSS_CHANGED) as *const usize), Ordering::Relaxed);
        *(klass.cast::<u8>().add(CSS_CHANGED) as *mut usize) = css_changed as unsafe extern "C" fn(P, P) as usize;
        *(klass.cast::<u8>().add(SNAPSHOT) as *mut usize) = snapshot as unsafe extern "C" fn(P, P) as usize;
        *(klass.cast::<u8>().add(DISPOSE) as *mut usize) = dispose as unsafe extern "C" fn(P) as usize;
    }
}

unsafe extern "C" fn dispose(obj: P) {
    unsafe {
        if let Some(g) = gtk() {
            let child = (g.api.gtk_widget_get_first_child)(obj);
            if !child.is_null() {
                (g.api.gtk_widget_unparent)(child);
            }
        }
        let parent: unsafe extern "C" fn(P) = std::mem::transmute(PARENT_DISPOSE.load(Ordering::Relaxed));
        parent(obj);
    }
}

unsafe extern "C" fn css_changed(widget: P, change: P) {
    unsafe {
        let parent: unsafe extern "C" fn(P, P) = std::mem::transmute(PARENT_CSS_CHANGED.load(Ordering::Relaxed));
        parent(widget, change);
        let Some(g) = gtk() else { return };
        let (Some(get), Some(host)) = (g.widget_color, ((g.api.g_object_get_qdata)(widget, g.quark) as *mut Host).as_mut()) else {
            return;
        };
        let mut c = [0f32; 4];
        get(widget, &mut c);
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        let css = b(c[3]) << 24 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]);
        if css != host.css {
            host.css = css;
            (g.api.gtk_widget_queue_draw)(widget);
        }
    }
}

unsafe extern "C" fn free_host(data: P) {
    drop(unsafe { Box::from_raw(data as *mut Host) });
}

unsafe extern "C" fn snapshot(widget: P, snapshot: P) {
    unsafe {
        let parent: unsafe extern "C" fn(P, P) = std::mem::transmute(PARENT_SNAPSHOT.load(Ordering::Relaxed));
        parent(widget, snapshot);
        let Some(g) = gtk() else { return };
        let host = (g.api.g_object_get_qdata)(widget, g.quark) as *const Host;
        let Some(host) = host.as_ref() else { return };
        let api = &g.api;
        let color = match (host.color, host.css) {
            (0, 0) => 0xff00_0000,
            (0, css) => css,
            (c, _) => c,
        };
        if host.label.is_null() {
            let Some((_, m)) = host.items.first() else { return };
            let width = (api.gtk_widget_get_width)(widget) as f64;
            let natural = m.width * host.size;
            let size = if natural > width && natural > 0.0 { host.size * width / natural } else { host.size };
            draw(api, snapshot, m, (width - m.width * size) / 2.0, 0.0, size, color);
            return;
        }
        let layout = (api.gtk_label_get_layout)(host.label);
        let (mut ox, mut oy) = (0, 0);
        (api.gtk_label_get_layout_offsets)(host.label, &mut ox, &mut oy);
        let (mut lx, mut ly) = (0.0, 0.0);
        (api.gtk_widget_translate_coordinates)(host.label, widget, 0.0, 0.0, &mut lx, &mut ly);
        let (ox, oy) = (lx + ox as f64, ly + oy as f64);
        let iter = (api.pango_layout_get_iter)(layout);
        let mut at = 0;
        let mut pos = PangoRect::default();
        for (index, m) in &host.items {
            let (mut line, mut x) = (0, 0);
            (api.pango_layout_index_to_pos)(layout, *index as c_int, &mut pos);
            (api.pango_layout_index_to_line_x)(layout, *index as c_int, 0, &mut line, &mut x);
            while at < line && (api.pango_layout_iter_next_line)(iter) != 0 {
                at += 1;
            }
            let baseline = (api.pango_layout_iter_get_baseline)(iter) as f64 / PANGO_SCALE;
            let left = ox + pos.x.min(pos.x + pos.width) as f64 / PANGO_SCALE;
            draw(api, snapshot, m, left, oy + baseline - m.height * host.size, host.size, color);
        }
        (api.pango_layout_iter_free)(iter);
    }
}

unsafe fn draw(api: &Api, snapshot: P, m: &Math, x: f64, top: f64, size: f64, color: u32) {
    let b = &m.bytes;
    let u = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let f = |at: usize| f32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as f64;
    let bounds = Rect {
        x: (x - 2.0) as f32,
        y: (top - 2.0) as f32,
        w: (m.width * size + 4.0) as f32,
        h: ((m.height + m.depth) * size + 4.0) as f32,
    };
    unsafe {
        let cr = (api.gtk_snapshot_append_cairo)(snapshot, &bounds);
        (api.cairo_translate)(cr, x, top);
        (api.cairo_scale)(cr, size, size);
        let mut at = layout::math::SIZE;
        for _ in 0..u(layout::math::ITEMS) {
            let verbs = u(at + layout::math_item::VERBS) as usize;
            let points = u(at + layout::math_item::POINTS) as usize;
            let own = u(at + layout::math_item::COLOR);
            let c = if own != 0 { own } else { color };
            let channel = |shift: u32| ((c >> shift) & 0xff) as f64 / 255.0;
            (api.cairo_set_source_rgba)(cr, channel(16), channel(8), channel(0), channel(24));
            let vs = at + layout::math_item::SIZE;
            let mut p = vs + verbs.div_ceil(4) * 4;
            let mut pt = || {
                let v = (f(p), f(p + 4));
                p += 8;
                v
            };
            let (mut cx, mut cy) = (0.0, 0.0);
            (api.cairo_new_path)(cr);
            for k in 0..verbs {
                match b[vs + k] {
                    math_verb::MOVE => {
                        (cx, cy) = pt();
                        (api.cairo_move_to)(cr, cx, cy);
                    }
                    math_verb::LINE => {
                        (cx, cy) = pt();
                        (api.cairo_line_to)(cr, cx, cy);
                    }
                    math_verb::QUAD => {
                        let (qx, qy) = pt();
                        let (ex, ey) = pt();
                        (api.cairo_curve_to)(
                            cr,
                            cx + 2.0 / 3.0 * (qx - cx),
                            cy + 2.0 / 3.0 * (qy - cy),
                            ex + 2.0 / 3.0 * (qx - ex),
                            ey + 2.0 / 3.0 * (qy - ey),
                            ex,
                            ey,
                        );
                        (cx, cy) = (ex, ey);
                    }
                    math_verb::CUBIC => {
                        let (ax, ay) = pt();
                        let (bx, by) = pt();
                        (cx, cy) = pt();
                        (api.cairo_curve_to)(cr, ax, ay, bx, by, cx, cy);
                    }
                    _ => (api.cairo_close_path)(cr),
                }
            }
            if u(at + layout::math_item::KIND) as u8 == math_paint::STROKE {
                (api.cairo_set_line_width)(cr, f(at + layout::math_item::STROKE));
                (api.cairo_stroke)(cr);
            } else {
                (api.cairo_fill)(cr);
            }
            at = vs + verbs.div_ceil(4) * 4 + points * 8;
        }
        (api.cairo_destroy)(cr);
    }
}

unsafe fn address(env: napi_env, v: napi_value) -> P {
    let mut n = 0u64;
    let mut lossless = false;
    unsafe { sys::napi_get_value_bigint_uint64(env, v, &mut n, &mut lossless) };
    n as usize as P
}

/// `gtkMath(label?)`: a new math widget, holding `label` as its only child when given. The caller
/// owns the returned reference (adopt it with `g_object_unref`).
unsafe extern "C" fn create(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 1];
    let mut argc = 1;
    let mut out = null_mut();
    unsafe {
        sys::napi_get_cb_info(env, info, &mut argc, argv.as_mut_ptr(), null_mut(), null_mut());
        let Some(g) = gtk() else {
            super::throw(env, c"GTK 4 is not loaded");
            return null_mut();
        };
        let api = &g.api;
        let label = if argc > 0 { address(env, argv[0]) } else { null_mut() };
        let w = (api.g_object_ref_sink)((api.g_object_new_with_properties)(g.ty, 0, null_mut(), null_mut()));
        if !label.is_null() {
            (api.gtk_widget_set_layout_manager)(w, (api.gtk_bin_layout_new)());
            (api.gtk_widget_set_parent)(label, w);
        }
        let host = Box::new(Host { label, color: 0, css: 0, size: 16.0, items: Vec::new() });
        (api.g_object_set_qdata_full)(w, g.quark, Box::into_raw(host) as P, free_host as P);
        sys::napi_create_bigint_uint64(env, w as usize as u64, &mut out);
    }
    out
}

/// `gtkMathSet(widget, color, size, indexes, texs)`: the math to draw, `size` pixels per em in
/// ARGB `color` (0 for the widget's own). With a label, `indexes` are the byte offsets of the U+FFFC placeholders in its
/// text, each `| DISPLAY` for display style; the label reserves their space. Alone, the widget
/// draws `texs[0]` centered, shrinking it to fit.
unsafe extern "C" fn set(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 5];
    let mut argc = 5;
    unsafe {
        sys::napi_get_cb_info(env, info, &mut argc, argv.as_mut_ptr(), null_mut(), null_mut());
        let Some(g) = gtk() else { return null_mut() };
        let api = &g.api;
        let w = address(env, argv[0]);
        let Some(host) = ((api.g_object_get_qdata)(w, g.quark) as *mut Host).as_mut() else {
            super::throw(env, c"not a math widget");
            return null_mut();
        };
        let mut color = 0u32;
        sys::napi_get_value_uint32(env, argv[1], &mut color);
        let mut size = 16.0;
        sys::napi_get_value_double(env, argv[2], &mut size);
        let mut ty = 0;
        let mut len = 0usize;
        let mut data = null_mut();
        let mut ab = null_mut();
        let mut offset = 0usize;
        sys::napi_get_typedarray_info(env, argv[3], &mut ty, &mut len, &mut data, &mut ab, &mut offset);
        let indexes = if data.is_null() { &[][..] } else { std::slice::from_raw_parts(data as *const u32, len) };
        let mut n = 0u32;
        sys::napi_get_array_length(env, argv[4], &mut n);
        let mut items = Vec::with_capacity(n as usize);
        let mut tex = String::new();
        let mut scratch = Vec::new();
        for i in 0..(n as usize).min(indexes.len()) {
            let mut v = null_mut();
            sys::napi_get_element(env, argv[4], i as u32, &mut v);
            tex.clear();
            if super::strings::push_utf16(env, v, &mut tex, &mut scratch) != Status::napi_ok {
                continue;
            }
            if let Some(m) = math(&tex, indexes[i] & DISPLAY != 0) {
                items.push((indexes[i] & !DISPLAY, m));
            }
        }
        host.color = color;
        host.size = size;
        host.items = items;
        if host.label.is_null() {
            let h = host.items.first().map_or(0.0, |(_, m)| (m.height + m.depth) * size);
            (api.gtk_widget_set_size_request)(w, -1, h.ceil() as c_int);
        } else {
            let list = (api.pango_attr_list_new)();
            for (index, m) in &host.items {
                let r = PangoRect {
                    x: 0,
                    y: (-m.height * size * PANGO_SCALE).round() as c_int,
                    width: (m.width * size * PANGO_SCALE).round() as c_int,
                    height: ((m.height + m.depth) * size * PANGO_SCALE).round() as c_int,
                };
                let attr = (api.pango_attr_shape_new)(&r, &r) as *mut PangoAttribute;
                (*attr).start_index = *index;
                (*attr).end_index = index + PLACEHOLDER_BYTES;
                (api.pango_attr_list_insert)(list, attr as P);
            }
            (api.gtk_label_set_attributes)(host.label, list);
            (api.pango_attr_list_unref)(list);
        }
        (api.gtk_widget_queue_draw)(w);
    }
    null_mut()
}

/// `gtkMathOk(tex, display)`: whether the TeX parses; the layout stays cached for `gtkMathSet`.
unsafe extern "C" fn ok(env: napi_env, info: napi_callback_info) -> napi_value {
    let mut argv = [null_mut(); 2];
    let mut argc = 2;
    let mut out = null_mut();
    unsafe {
        sys::napi_get_cb_info(env, info, &mut argc, argv.as_mut_ptr(), null_mut(), null_mut());
        let mut tex = String::new();
        let mut scratch = Vec::new();
        let parsed = super::strings::push_utf16(env, argv[0], &mut tex, &mut scratch) == Status::napi_ok
            && math(&tex, super::flag(env, argc, 1, argv[1], false)).is_some();
        sys::napi_get_boolean(env, parsed, &mut out);
    }
    out
}

pub(crate) unsafe fn define(env: napi_env, exports: napi_value, data: *const super::Shared) {
    unsafe {
        super::export(env, exports, data, c"gtkMath", create);
        super::export(env, exports, data, c"gtkMathSet", set);
        super::export(env, exports, data, c"gtkMathOk", ok);
        let mut v = null_mut();
        sys::napi_create_uint32(env, DISPLAY, &mut v);
        sys::napi_set_named_property(env, exports, c"MATH_DISPLAY".as_ptr(), v);
    }
}
