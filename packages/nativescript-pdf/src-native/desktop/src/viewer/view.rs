use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use napi::bindgen_prelude::*;

use super::frame::Compositor;
use super::layout::Direction;
use super::state::{FitMode, HostMode, ViewerState};
use crate::document::{search_options, NSCPdfDocument};
use crate::events::JsEvent;
use crate::shared::{DocCell, SharedDoc};
use crate::util::{f32_list, pdf_error, u32_list, F32List, NSCPdfLink, U32List};

pub type SharedState = Rc<RefCell<ViewerState>>;

/// The PDFView renderer. On Linux `widget` is a GtkScrolledWindow hosting the page canvas; on
/// Windows the JS layer builds the XAML tree and calls `present()` on `frame` events; elsewhere
/// (tests) frames are composed into a buffer with `renderFrame()`.
///
/// Events (`setEventHandler`): `loaded` (count), `error` (text), `pageChanged` (page),
/// `zoomChanged` (zoom), `linkTap` (page | uri), `tap` (page, x, y), `selectionChanged` (text),
/// `searchProgress` (count, value = pages searched, page = page count), `searchDone` (count),
/// `searchMatch` (page, value = match ordinal, count), `scrollRequest` (x, y, zoom; Windows),
/// `frame` (Windows and offscreen).
#[napi(js_name = "NSCPdfView")]
pub struct NSCPdfView {
    state: SharedState,
    compositor: RefCell<Compositor>,
    frame: RefCell<Vec<u8>>,
    frame_size: RefCell<(u32, u32)>,
    #[cfg(target_os = "linux")]
    gtk: RefCell<Option<super::gtk::GtkHost>>,
    #[cfg(target_os = "windows")]
    surface: RefCell<Option<super::xaml::SurfaceView>>,
}

fn default_mode() -> HostMode {
    #[cfg(target_os = "linux")]
    if super::gtk::available() {
        return HostMode::Gtk;
    }
    #[cfg(target_os = "windows")]
    return HostMode::Xaml;
    #[allow(unreachable_code)]
    HostMode::Headless
}

impl NSCPdfView {
    fn after_api(&self) {
        let mode = self.state.borrow().mode;
        match mode {
            HostMode::Gtk => {
                #[cfg(target_os = "linux")]
                if let Some(host) = self.gtk.borrow().as_ref() {
                    host.sync();
                    return;
                }
                self.state.borrow_mut().scroll_dirty = false;
                self.state.borrow().scheduler.notify();
            }
            HostMode::Xaml | HostMode::Headless => {
                let mut state = self.state.borrow_mut();
                state.flush_scroll();
                state.scheduler.notify();
            }
        }
    }

    fn open(&self, open: impl FnOnce() -> Result<SharedDoc> + Send + 'static) {
        self.state.borrow_mut().begin_load(move || {
            let doc = open().map_err(|e| e.reason.clone())?;
            let sizes = ViewerState::read_sizes(&doc)?;
            Ok((doc, sizes))
        });
    }
}

#[napi]
impl NSCPdfView {
    /// `mode`: `gtk`, `xaml` or `offscreen`; defaults to the platform's.
    #[napi(constructor)]
    pub fn new(mode: Option<String>) -> Result<Self> {
        crate::pdf()?;
        let mode = match mode.as_deref() {
            Some("offscreen") | Some("headless") => HostMode::Headless,
            Some("xaml") => HostMode::Xaml,
            Some("gtk") => HostMode::Gtk,
            _ => default_mode(),
        };
        let state = ViewerState::new(mode);
        if mode != HostMode::Gtk {
            let events = state.events.clone();
            state.set_waker(Some(Arc::new(move || events.emit(JsEvent::new("frame")))));
        }
        Ok(Self {
            state: Rc::new(RefCell::new(state)),
            compositor: RefCell::new(Compositor::default()),
            frame: RefCell::new(Vec::new()),
            frame_size: RefCell::new((0, 0)),
            #[cfg(target_os = "linux")]
            gtk: RefCell::new(None),
            #[cfg(target_os = "windows")]
            surface: RefCell::new(None),
        })
    }

    #[napi(ts_args_type = "handler: ((event: { type: string; page?: number; value?: number; x?: number; y?: number; zoom?: number; count?: number; text?: string; uri?: string }) => void) | null")]
    pub fn set_event_handler(&self, handler: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        let events = self.state.borrow().events.clone();
        events.set(handler)
    }

    #[napi(getter)]
    pub fn mode(&self) -> &'static str {
        match self.state.borrow().mode {
            HostMode::Gtk => "gtk",
            HostMode::Xaml => "xaml",
            HostMode::Headless => "offscreen",
        }
    }

    /// The GtkWidget* to embed (Linux), 0 elsewhere.
    #[napi(getter)]
    pub fn widget(&self) -> f64 {
        #[cfg(target_os = "linux")]
        {
            if self.state.borrow().mode != HostMode::Gtk {
                return 0.;
            }
            let mut gtk = self.gtk.borrow_mut();
            if gtk.is_none() {
                *gtk = super::gtk::GtkHost::new(self.state.clone());
            }
            gtk.as_ref().map_or(0., |h| h.widget() as f64)
        }
        #[cfg(not(target_os = "linux"))]
        0.
    }

    #[napi]
    pub fn set_document(&self, document: Option<&NSCPdfDocument>) -> Result<()> {
        match document {
            Some(doc) => {
                let shared = doc.inner.clone();
                let sizes = ViewerState::read_sizes(&shared).map_err(Error::from_reason)?;
                let count = sizes.len() as u32;
                let mut state = self.state.borrow_mut();
                state.set_document(Some(shared), sizes);
                let mut e = JsEvent::new("loaded");
                e.count = Some(count);
                state.events.emit(e);
            }
            None => self.state.borrow_mut().set_document(None, Vec::new()),
        }
        self.after_api();
        Ok(())
    }

    /// Opens and lays out the file on a background thread; `loaded` or `error` follows.
    #[napi]
    pub fn load_file(&self, path: String, password: Option<String>) -> Result<()> {
        let pdf = crate::pdf()?;
        self.open(move || {
            let _guard = pdf_core::pdfium_guard();
            let doc = pdf.load_from_path(&path, password.as_deref()).map_err(pdf_error)?;
            Ok(DocCell::new(doc))
        });
        Ok(())
    }

    #[napi]
    pub fn load_bytes(&self, data: Uint8Array, password: Option<String>) -> Result<()> {
        let pdf = crate::pdf()?;
        self.open(move || {
            let data = data.to_vec();
            let _guard = pdf_core::pdfium_guard();
            let doc = pdf.load_from_vec(data, password.as_deref()).map_err(pdf_error)?;
            Ok(DocCell::new(doc))
        });
        Ok(())
    }

    #[napi(getter)]
    pub fn loading(&self) -> bool {
        self.state.borrow().loading
    }

    #[napi(getter)]
    pub fn document(&self) -> Option<NSCPdfDocument> {
        self.state.borrow().doc.clone().map(NSCPdfDocument::from_shared)
    }

    #[napi(getter)]
    pub fn page_count(&self) -> u32 {
        self.state.borrow().page_count()
    }

    #[napi(getter)]
    pub fn current_page(&self) -> u32 {
        self.state.borrow().current_page()
    }

    /// Viewport size in logical pixels and the device pixel ratio.
    #[napi]
    pub fn set_viewport(&self, width: f64, height: f64, scale: Option<f64>) {
        let dpr = scale.unwrap_or(self.state.borrow().dpr as f64) as f32;
        self.state.borrow_mut().set_viewport(width as f32, height as f32, dpr);
        self.after_api();
    }

    /// Scroll reported by a host scroller (XAML ScrollViewer), in logical pixels.
    #[napi]
    pub fn set_host_scroll(&self, x: f64, y: f64, zoom: Option<f64>) {
        let mut state = self.state.borrow_mut();
        match zoom {
            Some(z) => state.on_host_zoom(z as f32, x, y),
            None => state.on_host_scroll(x, y),
        }
        state.scheduler.notify();
    }

    #[napi]
    pub fn scroll_to(&self, x: f64, y: f64) {
        self.state.borrow_mut().scroll_to(x, y);
        self.after_api();
    }

    #[napi]
    pub fn scroll_by(&self, dx: f64, dy: f64) {
        self.state.borrow_mut().scroll_by(dx, dy);
        self.after_api();
    }

    #[napi(getter)]
    pub fn scroll_x(&self) -> f64 {
        self.state.borrow().scroll[0]
    }

    #[napi(getter)]
    pub fn scroll_y(&self) -> f64 {
        self.state.borrow().scroll[1]
    }

    /// Scrollable content size at the current zoom, logical pixels.
    #[napi(getter)]
    pub fn content_width(&self) -> f64 {
        self.state.borrow().content_size()[0]
    }

    #[napi(getter)]
    pub fn content_height(&self) -> f64 {
        self.state.borrow().content_size()[1]
    }

    /// Content size at zoom 1 (points), for host scrollers that apply the zoom themselves.
    #[napi]
    pub fn base_content_size(&self) -> Vec<f64> {
        let [w, h] = self.state.borrow().layout.content_size();
        vec![w as f64, h as f64]
    }

    #[napi(getter)]
    pub fn zoom(&self) -> f64 {
        self.state.borrow().zoom as f64
    }

    /// Zooms around a viewport point (defaults to the center).
    #[napi]
    pub fn zoom_to(&self, zoom: f64, x: Option<f64>, y: Option<f64>) {
        let anchor = match (x, y) {
            (Some(x), Some(y)) => Some([x as f32, y as f32]),
            _ => None,
        };
        self.state.borrow_mut().zoom_to(zoom as f32, anchor);
        self.after_api();
    }

    /// `relative`: limits are multiples of the fit zoom (iOS/Android semantics).
    #[napi]
    pub fn set_zoom_limits(&self, min: f64, max: f64, relative: Option<bool>) {
        self.state.borrow_mut().set_zoom_limits(min as f32, max as f32, relative.unwrap_or(false));
        self.after_api();
    }

    /// The zoom the fit mode currently asks for, ignoring limits.
    #[napi(getter)]
    pub fn fit_zoom(&self) -> f64 {
        self.state.borrow().fit_base() as f64
    }

    /// Absolute [min, max] zoom.
    #[napi]
    pub fn zoom_bounds(&self) -> Vec<f64> {
        let (lo, hi) = self.state.borrow().zoom_bounds();
        vec![lo as f64, hi as f64]
    }

    #[napi(getter)]
    pub fn min_zoom(&self) -> f64 {
        self.state.borrow().opts.min_zoom as f64
    }

    #[napi(getter)]
    pub fn max_zoom(&self) -> f64 {
        self.state.borrow().opts.max_zoom as f64
    }

    /// `x`/`y`: a view-space point on the page to bring into view.
    #[napi]
    pub fn go_to_page(&self, page: u32, x: Option<f64>, y: Option<f64>) {
        let point = match (x, y) {
            (Some(x), Some(y)) => Some([x as f32, y as f32]),
            _ => None,
        };
        self.state.borrow_mut().go_to_page(page, point);
        self.after_api();
    }

    /// `none`, `width`, `height` or `page`.
    #[napi]
    pub fn set_fit_mode(&self, mode: String) -> Result<()> {
        let fit = FitMode::parse(&mode).ok_or_else(|| Error::from_reason(format!("unknown fit mode '{mode}'")))?;
        self.state.borrow_mut().set_fit(fit);
        self.after_api();
        Ok(())
    }

    #[napi(getter)]
    pub fn fit_mode(&self) -> &'static str {
        self.state.borrow().opts.fit.name()
    }

    /// `vertical` or `horizontal`.
    #[napi]
    pub fn set_scroll_direction(&self, direction: String) {
        let direction = if direction == "horizontal" { Direction::Horizontal } else { Direction::Vertical };
        self.state.borrow_mut().set_direction(direction);
        self.after_api();
    }

    #[napi(getter)]
    pub fn scroll_direction(&self) -> &'static str {
        match self.state.borrow().opts.direction {
            Direction::Vertical => "vertical",
            Direction::Horizontal => "horizontal",
        }
    }

    #[napi(setter)]
    pub fn set_paging_enabled(&self, value: bool) {
        self.state.borrow_mut().opts.paging = value;
    }

    #[napi(getter)]
    pub fn get_paging_enabled(&self) -> bool {
        self.state.borrow().opts.paging
    }

    /// Gap between pages, in points.
    #[napi(setter)]
    pub fn set_page_spacing(&self, value: f64) {
        self.state.borrow_mut().set_spacing(value as f32);
        self.after_api();
    }

    #[napi(getter)]
    pub fn get_page_spacing(&self) -> f64 {
        self.state.borrow().opts.spacing as f64
    }

    /// 0xAARRGGBB colors; `null` leaves a color unchanged.
    #[napi]
    pub fn set_colors(&self, page_background: Option<u32>, background: Option<u32>) {
        self.state.borrow_mut().set_colors(page_background, background);
        self.after_api();
    }

    /// The scroll offset `pagingEnabled` would settle on, or null.
    #[napi]
    pub fn snap_target(&self) -> Option<Vec<f64>> {
        self.state.borrow().snap_target().map(|t| t.to_vec())
    }

    /// `flags`: 1 match case, 2 whole word.
    #[napi]
    pub fn search(&self, query: String, flags: Option<u32>, start_page: Option<u32>) {
        self.state.borrow_mut().search(&query, search_options(flags), start_page);
        self.after_api();
    }

    /// Stops a running search and keeps its matches.
    #[napi]
    pub fn cancel_search(&self) {
        self.state.borrow_mut().cancel_search();
    }

    #[napi]
    pub fn search_matches(&self) -> NSCPdfViewMatches {
        let (matches, rects) = self.state.borrow().search_matches();
        NSCPdfViewMatches { matches: u32_list(matches), rects: f32_list(rects) }
    }

    /// 0xAARRGGBB.
    #[napi]
    pub fn set_search_colors(&self, highlight: Option<u32>, current: Option<u32>) {
        self.state.borrow_mut().set_search_colors(highlight, current);
        self.after_api();
    }

    #[napi(getter)]
    pub fn get_links_enabled(&self) -> bool {
        self.state.borrow().opts.links_enabled
    }

    #[napi(setter)]
    pub fn set_links_enabled(&self, value: bool) {
        self.state.borrow_mut().opts.links_enabled = value;
    }

    #[napi(getter)]
    pub fn get_text_selection_enabled(&self) -> bool {
        self.state.borrow().opts.selection_enabled
    }

    #[napi(setter)]
    pub fn set_text_selection_enabled(&self, value: bool) {
        let mut state = self.state.borrow_mut();
        state.opts.selection_enabled = value;
        if !value {
            state.clear_selection();
        }
        drop(state);
        self.after_api();
    }

    /// Pinch and ctrl+wheel zoom; `zoomTo` still works.
    #[napi(getter)]
    pub fn get_zoom_enabled(&self) -> bool {
        self.state.borrow().opts.zoom_enabled
    }

    #[napi(setter)]
    pub fn set_zoom_enabled(&self, value: bool) {
        self.state.borrow_mut().opts.zoom_enabled = value;
        self.after_api();
    }

    #[napi(getter)]
    pub fn get_double_tap_zoom_enabled(&self) -> bool {
        self.state.borrow().opts.double_tap_zoom_enabled
    }

    #[napi(setter)]
    pub fn set_double_tap_zoom_enabled(&self, value: bool) {
        self.state.borrow_mut().opts.double_tap_zoom_enabled = value;
    }

    /// User scrolling; `goToPage`, `scrollTo` and match navigation still scroll.
    #[napi(getter)]
    pub fn get_scroll_enabled(&self) -> bool {
        self.state.borrow().opts.scroll_enabled
    }

    #[napi(setter)]
    pub fn set_scroll_enabled(&self, value: bool) {
        self.state.borrow_mut().opts.scroll_enabled = value;
        self.after_api();
    }

    /// Ctrl+C on the Linux host; the selection still works without it.
    #[napi(getter)]
    pub fn get_copy_enabled(&self) -> bool {
        self.state.borrow().opts.copy_enabled
    }

    #[napi(setter)]
    pub fn set_copy_enabled(&self, value: bool) {
        self.state.borrow_mut().opts.copy_enabled = value;
    }

    #[napi(getter)]
    pub fn get_search_highlights_enabled(&self) -> bool {
        self.state.borrow().opts.highlights_enabled
    }

    #[napi(setter)]
    pub fn set_search_highlights_enabled(&self, value: bool) {
        self.state.borrow_mut().set_highlights(value);
        self.after_api();
    }

    #[napi(getter)]
    pub fn get_annotations_enabled(&self) -> bool {
        self.state.borrow().opts.annotations
    }

    #[napi(getter)]
    pub fn get_forms_enabled(&self) -> bool {
        self.state.borrow().opts.forms
    }

    /// Non-widget annotations and form fields in the rendered pages; a change re-renders.
    #[napi]
    pub fn set_layers(&self, annotations: bool, forms: bool) {
        self.state.borrow_mut().set_layers(annotations, forms);
        self.after_api();
    }

    /// Zooms to 2.5x the fit zoom around a viewport point, or back to fit; false when disabled.
    #[napi]
    pub fn double_tap_zoom(&self, x: f64, y: f64) -> bool {
        let zoomed = self.state.borrow_mut().double_tap_zoom(x as f32, y as f32);
        if zoomed {
            self.after_api();
        }
        zoomed
    }

    #[napi]
    pub fn search_next(&self) -> bool {
        let moved = self.state.borrow_mut().step_match(true);
        self.after_api();
        moved
    }

    #[napi]
    pub fn search_previous(&self) -> bool {
        let moved = self.state.borrow_mut().step_match(false);
        self.after_api();
        moved
    }

    #[napi]
    pub fn clear_search(&self) {
        self.state.borrow_mut().clear_search();
        self.after_api();
    }

    /// [total matches, pages searched, done (0/1), current page, current index, ordinal]; -1 when
    /// there is no current match.
    #[napi]
    pub fn search_state(&self) -> Vec<f64> {
        let state = self.state.borrow();
        let (total, searched, done, current) = state.search_state();
        let (page, index) = current.map_or((-1., -1.), |(p, i)| (p as f64, i as f64));
        let ordinal = state.match_ordinal().map_or(-1., |o| o as f64);
        vec![total as f64, searched as f64, done as u8 as f64, page, index, ordinal]
    }

    /// A click at a viewport point; links are reported as `linkTap` for the host to follow.
    #[napi]
    pub fn tap(&self, x: f64, y: f64) -> bool {
        let hit = self.state.borrow_mut().tap(x as f32, y as f32);
        self.after_api();
        hit
    }

    #[napi]
    pub fn link_at(&self, x: f64, y: f64) -> Option<NSCPdfLink> {
        self.state.borrow_mut().link_at(x as f32, y as f32, true).as_ref().map(NSCPdfLink::from)
    }

    /// [page, x, y] in view space for a viewport point, or null.
    #[napi]
    pub fn hit_test(&self, x: f64, y: f64) -> Option<Vec<f64>> {
        self.state.borrow().hit_page(x as f32, y as f32).map(|(p, x, y)| vec![p as f64, x as f64, y as f64])
    }

    #[napi]
    pub fn select_begin(&self, x: f64, y: f64) -> bool {
        let hit = self.state.borrow_mut().select_begin(x as f32, y as f32);
        self.after_api();
        hit
    }

    #[napi]
    pub fn select_update(&self, x: f64, y: f64) -> bool {
        let changed = self.state.borrow_mut().select_update(x as f32, y as f32);
        self.after_api();
        changed
    }

    #[napi]
    pub fn select_end(&self) {
        self.state.borrow_mut().select_end();
    }

    #[napi]
    pub fn select_word(&self, x: f64, y: f64) -> bool {
        let hit = self.state.borrow_mut().select_word(x as f32, y as f32);
        self.after_api();
        hit
    }

    /// Selects all text on `page` (the current page by default).
    #[napi]
    pub fn select_page(&self, page: Option<u32>) {
        let mut state = self.state.borrow_mut();
        let page = page.unwrap_or_else(|| state.current_page());
        state.select_page_text(page);
        drop(state);
        self.after_api();
    }

    #[napi]
    pub fn clear_selection(&self) {
        self.state.borrow_mut().clear_selection();
        self.after_api();
    }

    #[napi(getter)]
    pub fn selected_text(&self) -> String {
        self.state.borrow().selected_text()
    }

    /// [page, left, top, right, bottom] per rect, view space.
    #[napi]
    pub fn selection_rects(&self) -> F32List {
        f32_list(self.state.borrow().selection_rects())
    }

    /// Applies finished renders and results; true when the frame changed.
    #[napi]
    pub fn pump(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let changed = state.pump();
        state.schedule();
        state.flush_scroll();
        changed
    }

    /// Renders in-flight plus queued jobs.
    #[napi(getter)]
    pub fn pending(&self) -> u32 {
        self.state.borrow().scheduler.pending() as u32
    }

    /// Composes the current frame. On Windows it is drawn into the attached SurfaceImageSource;
    /// returns whether anything was drawn.
    #[napi]
    pub fn present(&self) -> Result<bool> {
        let (width, height, background) = {
            let mut state = self.state.borrow_mut();
            state.pump();
            state.schedule();
            state.flush_scroll();
            state.build_frame();
            let w = (state.viewport[0] * state.dpr).round() as u32;
            let h = (state.viewport[1] * state.dpr).round() as u32;
            (w, h, state.opts.background)
        };
        if width == 0 || height == 0 {
            return Ok(false);
        }
        let mut frame = self.frame.borrow_mut();
        frame.resize((width * height * 4) as usize, 0);
        {
            let state = self.state.borrow();
            self.compositor.borrow_mut().compose(&state.ops, &state.tiles, &state.previews, &mut frame, width, height, background);
        }
        *self.frame_size.borrow_mut() = (width, height);
        #[cfg(target_os = "windows")]
        if let Some(surface) = self.surface.borrow_mut().as_mut() {
            return surface.present(width, height, &frame).map_err(Error::from_reason);
        }
        Ok(true)
    }

    /// The last composed frame (BGRA) and its size: { width, height, data }.
    #[napi]
    pub fn render_frame(&self) -> Result<NSCPdfFrame> {
        self.present()?;
        let (width, height) = *self.frame_size.borrow();
        Ok(NSCPdfFrame { width, height, data: Uint8Array::new(self.frame.borrow().clone()), ops: self.state.borrow().ops.len() as u32 })
    }

    /// Windows: draw into the SurfaceImageSource behind `pointerKey` (device pixels).
    #[napi]
    pub fn attach_surface(&self, pointer_key: String, width: u32, height: u32) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            *self.surface.borrow_mut() = None;
            *self.surface.borrow_mut() = Some(super::xaml::SurfaceView::attach(&pointer_key, width, height).map_err(Error::from_reason)?);
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (pointer_key, width, height);
            Err(Error::from_reason("SurfaceImageSource views are only available on Windows"))
        }
    }

    #[napi]
    pub fn detach_surface(&self) {
        #[cfg(target_os = "windows")]
        {
            *self.surface.borrow_mut() = None;
        }
    }

    /// Cache and queue statistics: [tiles, tile bytes, previews, preview bytes, pending].
    #[napi]
    pub fn stats(&self) -> Vec<f64> {
        let state = self.state.borrow();
        vec![
            state.tiles.len() as f64,
            state.tiles.bytes() as f64,
            state.previews.len() as f64,
            state.previews.bytes() as f64,
            state.scheduler.pending() as f64,
        ]
    }

    #[napi]
    pub fn dispose(&self) {
        #[cfg(target_os = "linux")]
        if let Some(host) = self.gtk.borrow_mut().take() {
            host.dispose();
        }
        #[cfg(target_os = "windows")]
        {
            *self.surface.borrow_mut() = None;
        }
        self.state.borrow_mut().dispose();
    }
}

impl Drop for NSCPdfView {
    fn drop(&mut self) {
        self.dispose();
    }
}

/// [page, charStart, charCount, rectStart, rectCount] per match and the rects they index.
#[napi(object, object_from_js = false)]
pub struct NSCPdfViewMatches {
    pub matches: U32List,
    pub rects: F32List,
}

#[napi(object)]
pub struct NSCPdfFrame {
    pub width: u32,
    pub height: u32,
    pub data: Uint8Array,
    pub ops: u32,
}
