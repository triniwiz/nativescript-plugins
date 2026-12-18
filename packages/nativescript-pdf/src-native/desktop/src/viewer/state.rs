use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use pdf_core::types::{PdfNativeLink, PdfNativeLinkTarget, PdfNativeRect, PdfNativeSearchOptions};
use pdf_core::viewer::PdfNativeSearchQuery;

use super::frame::{IRect, Op};
use super::layout::{Direction, Layout};
use super::tiles::{key_scale, scale_key, Cache, Job, Key, Rendered, Scheduler, Waker, TILE};
use crate::events::{EventSink, JsEvent};
use crate::shared::SharedDoc;

const PREVIEW_PX: f32 = 384.;
const TILE_BUDGET: usize = 192 << 20;
const PREVIEW_BUDGET: usize = 48 << 20;
const MAX_JOBS: usize = 160;
const PREFETCH_PAGES: usize = 2;
const SEARCH_PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const SETTLE: Duration = Duration::from_millis(140);
const MAX_LINK_PAGES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitMode {
    None,
    Width,
    Height,
    Page,
}

impl FitMode {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "none" | "actual" => Self::None,
            "width" => Self::Width,
            "height" => Self::Height,
            "page" | "auto" => Self::Page,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Width => "width",
            Self::Height => "height",
            Self::Page => "page",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostMode {
    /// Scroll lives in the view; tests and offscreen use.
    Headless,
    /// GtkAdjustments mirror the view's scroll.
    Gtk,
    /// A XAML ScrollViewer owns the scroll; changes are requested through `scrollRequest`.
    Xaml,
}

pub struct Options {
    pub direction: Direction,
    pub spacing: f32,
    pub padding: f32,
    pub page_background: u32,
    pub background: u32,
    pub border: u32,
    pub min_zoom: f32,
    pub max_zoom: f32,
    pub fit: FitMode,
    /// `min_zoom`/`max_zoom` are multiples of the fit zoom rather than absolute scales.
    pub relative_zoom: bool,
    pub paging: bool,
    pub links_enabled: bool,
    pub selection_enabled: bool,
    pub zoom_enabled: bool,
    pub double_tap_zoom_enabled: bool,
    pub scroll_enabled: bool,
    pub copy_enabled: bool,
    pub highlights_enabled: bool,
    /// Non-widget annotations in tiles and previews; see [ViewerState::set_layers].
    pub annotations: bool,
    pub forms: bool,
    pub search_color: u32,
    pub current_match_color: u32,
    pub selection_color: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            direction: Direction::Vertical,
            spacing: 8.,
            padding: 8.,
            page_background: 0xFFFF_FFFF,
            background: 0xFFE0_E0E0,
            border: 0xFFC4_C4C4,
            min_zoom: 0.1,
            max_zoom: 10.,
            fit: FitMode::Width,
            relative_zoom: false,
            paging: false,
            links_enabled: true,
            selection_enabled: true,
            zoom_enabled: true,
            double_tap_zoom_enabled: true,
            scroll_enabled: true,
            copy_enabled: true,
            highlights_enabled: true,
            annotations: true,
            forms: true,
            search_color: 0x66FF_D600,
            current_match_color: 0x8CFF_7800,
            selection_color: 0x5533_7DFF,
        }
    }
}

#[derive(Default)]
struct PageHits {
    rects: Vec<PdfNativeRect>,
    /// Per match: range into `rects`.
    ranges: Vec<(u32, u32)>,
    /// Per match: character start and count.
    chars: Vec<(u32, u32)>,
}

#[derive(Default)]
struct SearchInbox {
    generation: u64,
    pages: Vec<(u32, PageHits)>,
    searched: u32,
    page_count: u32,
    total: u32,
    done: bool,
    cancelled: bool,
}

#[derive(Default)]
struct SearchState {
    generation: u64,
    cancel: Option<Arc<AtomicBool>>,
    hits: BTreeMap<u32, PageHits>,
    total: u32,
    searched: u32,
    done: bool,
    current: Option<(u32, u32)>,
    start_page: u32,
    progress_at: Option<Instant>,
}

pub type LoadResult = std::result::Result<(SharedDoc, Vec<[f32; 2]>), String>;

#[derive(Default)]
pub struct Inbox {
    load: Mutex<Option<(u64, LoadResult)>>,
    search: Mutex<SearchInbox>,
}

#[derive(Default)]
struct Selection {
    anchor: Option<(u32, u32)>,
    focus: Option<(u32, u32)>,
    rects: Vec<(u32, PdfNativeRect)>,
}

pub struct ViewerState {
    pub doc: Option<SharedDoc>,
    revision: u64,
    pub layout: Layout,
    pub opts: Options,
    pub mode: HostMode,
    pub viewport: [f32; 2],
    pub dpr: f32,
    pub scroll: [f64; 2],
    pub zoom: f32,
    auto_fit: bool,
    render_key: u32,
    prev_key: u32,
    zoom_changed_at: Option<Instant>,
    pub tiles: Cache,
    pub previews: Cache,
    failed: HashSet<Key>,
    pub scheduler: Arc<Scheduler>,
    pub inbox: Arc<Inbox>,
    load_generation: u64,
    jobs: Vec<Job>,
    ranked: Vec<(f32, Job)>,
    rendered: Vec<Rendered>,
    pub ops: Vec<Op>,
    jobs_dirty: bool,
    current_page: u32,
    emitted_zoom: f32,
    pub events: Arc<EventSink>,
    search: SearchState,
    selection: Selection,
    links: HashMap<u32, Vec<PdfNativeLink>>,
    /// Set when the view changed scroll or zoom itself; the host mirrors it.
    pub scroll_dirty: bool,
    pub loading: bool,
}

impl ViewerState {
    pub fn new(mode: HostMode) -> Self {
        Self {
            doc: None,
            revision: 0,
            layout: Layout::default(),
            opts: Options::default(),
            mode,
            viewport: [0., 0.],
            dpr: 1.,
            scroll: [0., 0.],
            zoom: 1.,
            auto_fit: true,
            render_key: 0,
            prev_key: 0,
            zoom_changed_at: None,
            tiles: Cache::new(TILE_BUDGET),
            previews: Cache::new(PREVIEW_BUDGET),
            failed: HashSet::new(),
            scheduler: Scheduler::start(),
            inbox: Arc::new(Inbox::default()),
            load_generation: 0,
            jobs: Vec::new(),
            ranked: Vec::new(),
            rendered: Vec::new(),
            ops: Vec::new(),
            jobs_dirty: true,
            current_page: 0,
            emitted_zoom: 0.,
            events: Arc::new(EventSink::default()),
            search: SearchState::default(),
            selection: Selection::default(),
            links: HashMap::new(),
            scroll_dirty: false,
            loading: false,
        }
    }

    pub fn set_waker(&self, waker: Option<Waker>) {
        self.scheduler.set_waker(waker);
    }

    pub fn page_count(&self) -> u32 {
        self.layout.len() as u32
    }

    pub fn current_page(&self) -> u32 {
        self.current_page
    }

    /// Starts a background load; the result arrives through [ViewerState::pump].
    pub fn begin_load(&mut self, open: impl FnOnce() -> LoadResult + Send + 'static) {
        self.load_generation += 1;
        let generation = self.load_generation;
        let inbox = self.inbox.clone();
        let scheduler = self.scheduler.clone();
        self.loading = true;
        std::thread::Builder::new()
            .name("nsc-pdf-load".into())
            .spawn(move || {
                let result = open();
                *inbox.load.lock() = Some((generation, result));
                scheduler.notify();
            })
            .expect("spawn load thread");
    }

    pub fn read_sizes(doc: &SharedDoc) -> std::result::Result<Vec<[f32; 2]>, String> {
        let mut sizes = Vec::new();
        doc.read(|d| d.page_sizes(&mut sizes)).map_err(|e| e.reason.clone())?;
        Ok(sizes.iter().map(|s| [s.width, s.height]).collect())
    }

    pub fn set_document(&mut self, doc: Option<SharedDoc>, sizes: Vec<[f32; 2]>) {
        self.load_generation += 1;
        self.loading = false;
        self.cancel_search();
        self.search = SearchState::default();
        self.selection = Selection::default();
        self.links.clear();
        self.revision = doc.as_ref().map_or(0, |d| d.revision());
        self.scheduler.set_document(doc.clone(), self.revision);
        self.doc = doc;
        self.tiles.clear();
        self.previews.clear();
        self.failed.clear();
        self.layout = Layout::new(sizes, self.opts.direction, self.opts.spacing, self.opts.padding);
        self.scroll = [0., 0.];
        self.current_page = 0;
        self.auto_fit = true;
        self.render_key = 0;
        self.prev_key = 0;
        self.apply_fit();
        self.scroll_dirty = true;
        self.jobs_dirty = true;
    }

    fn relayout(&mut self, keep_page: bool) {
        let sizes = (0..self.layout.len()).map(|i| self.layout.page_size(i)).collect();
        let page = self.current_page as usize;
        self.layout = Layout::new(sizes, self.opts.direction, self.opts.spacing, self.opts.padding);
        if self.auto_fit {
            self.apply_fit();
        }
        if keep_page && page < self.layout.len() {
            self.go_to_page(page as u32, None);
        }
        self.clamp_scroll();
        self.scroll_dirty = true;
        self.jobs_dirty = true;
    }

    fn reload_after_edit(&mut self) {
        let Some(doc) = self.doc.clone() else { return };
        self.revision = doc.revision();
        let sizes = Self::read_sizes(&doc).unwrap_or_default();
        self.scheduler.set_document(Some(doc), self.revision);
        self.tiles.clear();
        self.previews.clear();
        self.failed.clear();
        self.links.clear();
        self.layout = Layout::new(sizes, self.opts.direction, self.opts.spacing, self.opts.padding);
        if self.current_page >= self.page_count() {
            self.current_page = self.page_count().saturating_sub(1);
        }
        if self.auto_fit {
            self.apply_fit();
        }
        self.clamp_scroll();
        self.scroll_dirty = true;
        self.jobs_dirty = true;
    }

    pub fn set_direction(&mut self, direction: Direction) {
        if self.opts.direction != direction {
            self.opts.direction = direction;
            self.relayout(true);
        }
    }

    pub fn set_spacing(&mut self, spacing: f32) {
        self.opts.spacing = spacing.max(0.);
        self.relayout(true);
    }

    pub fn set_fit(&mut self, fit: FitMode) {
        self.opts.fit = fit;
        self.auto_fit = true;
        let page = self.current_page;
        self.apply_fit();
        self.go_to_page(page, None);
    }

    pub fn set_zoom_limits(&mut self, min: f32, max: f32, relative: bool) {
        self.opts.min_zoom = min.max(0.01);
        self.opts.max_zoom = max.max(self.opts.min_zoom);
        self.opts.relative_zoom = relative;
        let (lo, hi) = self.zoom_bounds();
        let zoom = self.zoom.clamp(lo, hi);
        if zoom != self.zoom {
            self.set_zoom_raw(zoom, None);
            self.after_change();
        }
    }

    /// The unclamped zoom the fit mode asks for (1 without a layout or viewport).
    pub fn fit_base(&self) -> f32 {
        if self.layout.is_empty() || self.viewport[0] <= 0. || self.viewport[1] <= 0. {
            return 1.;
        }
        let [mw, mh] = self.layout.max_page_size();
        if mw <= 0. || mh <= 0. {
            return 1.;
        }
        let pad = self.opts.padding * 2.;
        let fw = (self.viewport[0] / (mw + pad)).max(0.01);
        let fh = (self.viewport[1] / (mh + pad)).max(0.01);
        match self.opts.fit {
            FitMode::None => 1.,
            FitMode::Width => fw,
            FitMode::Height => fh,
            FitMode::Page => fw.min(fh),
        }
    }

    /// Absolute [min, max] zoom.
    pub fn zoom_bounds(&self) -> (f32, f32) {
        if self.opts.relative_zoom {
            let base = self.fit_base();
            (self.opts.min_zoom * base, self.opts.max_zoom * base)
        } else {
            (self.opts.min_zoom, self.opts.max_zoom)
        }
    }

    pub fn set_colors(&mut self, page_background: Option<u32>, background: Option<u32>) {
        if let Some(c) = page_background {
            if c != self.opts.page_background {
                self.opts.page_background = c;
                self.scheduler.set_background(c | 0xFF00_0000);
                self.tiles.clear();
                self.previews.clear();
                self.jobs_dirty = true;
            }
        }
        if let Some(c) = background {
            self.opts.background = c;
        }
    }

    fn layers(&self) -> u8 {
        self.opts.annotations as u8 | (self.opts.forms as u8) << 1
    }

    /// What tiles and previews include; a change drops every cached render.
    pub fn set_layers(&mut self, annotations: bool, forms: bool) {
        if annotations == self.opts.annotations && forms == self.opts.forms {
            return;
        }
        self.opts.annotations = annotations;
        self.opts.forms = forms;
        self.scheduler.set_layers(self.layers());
        self.tiles.clear();
        self.previews.clear();
        self.failed.clear();
        self.jobs_dirty = true;
    }

    pub fn set_highlights(&mut self, enabled: bool) {
        self.opts.highlights_enabled = enabled;
        self.scheduler.notify();
    }

    /// Double-tap zoom: to 2.5x the fit zoom around the point, or back to fit when zoomed in.
    pub fn double_tap_zoom(&mut self, x: f32, y: f32) -> bool {
        if !self.opts.double_tap_zoom_enabled || self.layout.is_empty() {
            return false;
        }
        let (lo, hi) = self.zoom_bounds();
        let fit = self.fit_base().clamp(lo, hi);
        if self.zoom > fit * 1.5 {
            self.zoom_to(fit, Some([x, y]));
            self.auto_fit = true;
        } else {
            self.zoom_to((fit * 2.5).min(hi), Some([x, y]));
        }
        true
    }

    fn fit_zoom(&self) -> Option<f32> {
        if self.layout.is_empty() || self.viewport[0] <= 0. || self.viewport[1] <= 0. {
            return None;
        }
        let (lo, hi) = self.zoom_bounds();
        Some(self.fit_base().clamp(lo, hi))
    }

    fn apply_fit(&mut self) {
        if let Some(zoom) = self.fit_zoom() {
            if (zoom - self.zoom).abs() > f32::EPSILON {
                self.set_zoom_raw(zoom, Some([0., 0.]));
            }
        }
    }

    pub fn content_size(&self) -> [f64; 2] {
        let [w, h] = self.layout.content_size();
        [w as f64 * self.zoom as f64, h as f64 * self.zoom as f64]
    }

    fn center_offset(&self) -> [f64; 2] {
        let c = self.content_size();
        [((self.viewport[0] as f64 - c[0]) / 2.).max(0.), ((self.viewport[1] as f64 - c[1]) / 2.).max(0.)]
    }

    /// Viewport position of the content origin, logical pixels.
    fn origin(&self) -> [f64; 2] {
        let o = self.center_offset();
        [o[0] - self.scroll[0], o[1] - self.scroll[1]]
    }

    pub fn max_scroll(&self) -> [f64; 2] {
        let c = self.content_size();
        [(c[0] - self.viewport[0] as f64).max(0.), (c[1] - self.viewport[1] as f64).max(0.)]
    }

    fn clamp_scroll(&mut self) {
        let m = self.max_scroll();
        self.scroll = [self.scroll[0].clamp(0., m[0]), self.scroll[1].clamp(0., m[1])];
    }

    pub fn set_viewport(&mut self, width: f32, height: f32, dpr: f32) {
        let dpr = if dpr.is_finite() && dpr > 0. { dpr } else { 1. };
        if self.viewport == [width, height] && self.dpr == dpr {
            return;
        }
        let page = self.current_page;
        let was_empty = self.viewport[0] <= 0. || self.viewport[1] <= 0.;
        self.viewport = [width.max(0.), height.max(0.)];
        self.dpr = dpr;
        if self.auto_fit {
            self.apply_fit();
            if !self.layout.is_empty() && !was_empty {
                self.go_to_page(page, None);
            }
        }
        self.clamp_scroll();
        self.scroll_dirty = true;
        self.jobs_dirty = true;
    }

    /// Scroll reported by the host (no `scrollRequest` echo).
    pub fn on_host_scroll(&mut self, x: f64, y: f64) {
        self.scroll = [x, y];
        self.clamp_scroll();
        self.jobs_dirty = true;
        self.after_change();
    }

    pub fn scroll_to(&mut self, x: f64, y: f64) {
        self.scroll = [x, y];
        self.clamp_scroll();
        self.scroll_dirty = true;
        self.jobs_dirty = true;
        self.after_change();
    }

    pub fn scroll_by(&mut self, dx: f64, dy: f64) {
        self.scroll_to(self.scroll[0] + dx, self.scroll[1] + dy);
    }

    fn set_zoom_raw(&mut self, zoom: f32, anchor: Option<[f32; 2]>) {
        let (lo, hi) = self.zoom_bounds();
        let zoom = zoom.clamp(lo, hi);
        let anchor = anchor.unwrap_or([self.viewport[0] / 2., self.viewport[1] / 2.]);
        let origin = self.origin();
        let old = self.zoom as f64;
        let px = (anchor[0] as f64 - origin[0]) / old;
        let py = (anchor[1] as f64 - origin[1]) / old;
        self.zoom = zoom;
        let off = self.center_offset();
        self.scroll = [off[0] + px * zoom as f64 - anchor[0] as f64, off[1] + py * zoom as f64 - anchor[1] as f64];
        self.clamp_scroll();
        if self.render_key != 0 {
            self.zoom_changed_at = Some(Instant::now());
            self.scheduler.wake_after(SETTLE);
        }
        self.scroll_dirty = true;
        self.jobs_dirty = true;
    }

    /// User or API zoom: stops fitting on resize.
    pub fn zoom_to(&mut self, zoom: f32, anchor: Option<[f32; 2]>) {
        self.auto_fit = false;
        self.set_zoom_raw(zoom, anchor);
        self.after_change();
    }

    /// Zoom reported by the host (XAML ScrollViewer) with its scroll offsets.
    pub fn on_host_zoom(&mut self, zoom: f32, x: f64, y: f64) {
        if (zoom - self.zoom).abs() > 1e-4 {
            self.auto_fit = false;
            let (lo, hi) = self.zoom_bounds();
            self.zoom = zoom.clamp(lo, hi);
            if self.render_key != 0 {
                self.zoom_changed_at = Some(Instant::now());
                self.scheduler.wake_after(SETTLE);
            }
        }
        self.on_host_scroll(x, y);
    }

    fn main_axis(&self) -> usize {
        match self.layout.direction() {
            Direction::Vertical => 1,
            Direction::Horizontal => 0,
        }
    }

    /// Scrolls so `page` starts at the viewport edge; `point` is a view-space position inside it.
    pub fn go_to_page(&mut self, page: u32, point: Option<[f32; 2]>) {
        if self.layout.is_empty() {
            return;
        }
        let page = (page as usize).min(self.layout.len() - 1);
        let [x, y, _, _] = self.layout.page_rect(page);
        let z = self.zoom as f64;
        let off = self.center_offset();
        let main = self.main_axis();
        let gap = (self.opts.spacing as f64 / 2.).min(self.opts.padding as f64);
        let mut scroll = self.scroll;
        match point {
            Some([px, py]) => {
                scroll[0] = off[0] + (x + px) as f64 * z - if main == 0 { 0. } else { self.viewport[0] as f64 / 4. };
                scroll[1] = off[1] + (y + py) as f64 * z - if main == 1 { 0. } else { self.viewport[1] as f64 / 4. };
            }
            None => {
                let start = [x as f64 * z - gap * z, y as f64 * z - gap * z];
                scroll[main] = off[main] + start[main];
            }
        }
        self.scroll = scroll;
        self.clamp_scroll();
        self.scroll_dirty = true;
        self.jobs_dirty = true;
        self.after_change();
        self.set_current_page(page as u32);
    }

    fn set_current_page(&mut self, page: u32) {
        if page != self.current_page {
            self.current_page = page;
            let mut e = JsEvent::new("pageChanged");
            e.page = Some(page);
            self.events.emit(e);
        }
    }

    /// The page nearest the scroll position, for `pagingEnabled` snapping.
    pub fn snap_target(&self) -> Option<[f64; 2]> {
        if !self.opts.paging || self.layout.is_empty() {
            return None;
        }
        let main = self.main_axis();
        let z = self.zoom as f64;
        let off = self.center_offset();
        let position = ((self.scroll[main] - off[main] + self.viewport[main] as f64 / 2.) / z) as f32;
        let page = self.layout.page_at(position);
        let rect = self.layout.page_rect(page);
        let gap = (self.opts.spacing as f64 / 2.).min(self.opts.padding as f64);
        let mut target = self.scroll;
        target[main] = off[main] + (rect[main] as f64 - gap) * z;
        let m = self.max_scroll();
        target[main] = target[main].clamp(0., m[main]);
        ((target[main] - self.scroll[main]).abs() > 0.5).then_some(target)
    }

    pub fn visible_pages(&self) -> Range<usize> {
        let main = self.main_axis();
        let z = self.zoom as f64;
        let off = self.center_offset();
        let from = ((self.scroll[main] - off[main]) / z) as f32;
        let to = ((self.scroll[main] - off[main] + self.viewport[main] as f64) / z) as f32;
        self.layout.range(from, to)
    }

    fn after_change(&mut self) {
        if self.layout.is_empty() {
            return;
        }
        let main = self.main_axis();
        let off = self.center_offset();
        let center = ((self.scroll[main] - off[main] + self.viewport[main] as f64 / 2.) / self.zoom as f64) as f32;
        self.set_current_page(self.layout.page_at(center) as u32);
        if (self.zoom - self.emitted_zoom).abs() > 1e-4 {
            self.emitted_zoom = self.zoom;
            let mut e = JsEvent::new("zoomChanged");
            e.zoom = Some(self.zoom as f64);
            self.events.emit(e);
        }
    }

    /// Emits the pending `scrollRequest` for XAML hosts.
    pub fn flush_scroll(&mut self) {
        if self.scroll_dirty && self.mode == HostMode::Xaml {
            let mut e = JsEvent::new("scrollRequest");
            e.x = Some(self.scroll[0]);
            e.y = Some(self.scroll[1]);
            e.zoom = Some(self.zoom as f64);
            self.events.emit(e);
        }
        if self.mode != HostMode::Gtk {
            self.scroll_dirty = false;
        }
    }

    /// Applies finished renders, loads and search results. Returns whether the frame changed.
    pub fn pump(&mut self) -> bool {
        let mut changed = false;
        let loaded = self.inbox.load.lock().take();
        if let Some((generation, result)) = loaded {
            if generation == self.load_generation {
                match result {
                    Ok((doc, sizes)) => {
                        let count = sizes.len() as u32;
                        self.set_document(Some(doc), sizes);
                        let mut e = JsEvent::new("loaded");
                        e.count = Some(count);
                        self.events.emit(e);
                    }
                    Err(error) => {
                        self.loading = false;
                        let mut e = JsEvent::new("error");
                        e.text = Some(error);
                        self.events.emit(e);
                    }
                }
                changed = true;
            }
        }
        if let Some(doc) = &self.doc {
            if doc.revision() != self.revision {
                self.reload_after_edit();
                changed = true;
            }
        }
        let mut rendered = std::mem::take(&mut self.rendered);
        self.scheduler.drain(&mut rendered);
        for r in rendered.drain(..) {
            if r.revision != self.revision || r.layers != self.layers() {
                super::tiles::recycle(r.pixels);
                continue;
            }
            if r.width == 0 {
                self.failed.insert(r.key);
                continue;
            }
            if r.key.is_preview() {
                self.previews.insert(r.key, r.width, r.height, r.pixels);
            } else if r.key.scale == self.render_key || r.key.scale == self.prev_key {
                self.tiles.insert(r.key, r.width, r.height, r.pixels);
            } else {
                super::tiles::recycle(r.pixels);
                continue;
            }
            changed = true;
            self.jobs_dirty = true;
        }
        self.rendered = rendered;
        if let Some(at) = self.zoom_changed_at {
            if at.elapsed() >= SETTLE {
                self.zoom_changed_at = None;
                self.jobs_dirty = true;
                changed = true;
            }
        }
        if self.merge_search() {
            changed = true;
        }
        changed
    }

    pub fn device_scale(&self) -> f32 {
        self.zoom * self.dpr
    }

    fn update_render_key(&mut self) {
        let wanted = scale_key(self.device_scale());
        if self.render_key == wanted || (self.zoom_changed_at.is_some() && self.render_key != 0) {
            return;
        }
        self.prev_key = self.render_key;
        self.render_key = wanted;
        let (a, b) = (self.render_key, self.prev_key);
        self.tiles.retain(|k| k.scale == a || k.scale == b);
    }

    /// Page origin in device pixels (rounded so tiles land on whole pixels).
    fn page_origin(&self, page: usize, origin: [f64; 2]) -> [f32; 2] {
        let [x, y, _, _] = self.layout.page_rect(page);
        let z = self.zoom as f64;
        let d = self.dpr as f64;
        [((origin[0] + x as f64 * z) * d).round() as f32, ((origin[1] + y as f64 * z) * d).round() as f32]
    }

    fn needs_tiles(&self, page: usize, scale: f32) -> bool {
        let [w, h] = self.layout.page_size(page);
        w.max(h) * scale > PREVIEW_PX * 1.05
    }

    fn preview_job(&self, page: usize) -> Job {
        let [w, h] = self.layout.page_size(page);
        let scale = PREVIEW_PX / w.max(h).max(1.);
        Job {
            key: Key::preview(page as u32),
            scale,
            x: 0,
            y: 0,
            width: ((w * scale).round() as u32).max(1),
            height: ((h * scale).round() as u32).max(1),
        }
    }

    fn want(&self, key: &Key) -> bool {
        let cached = if key.is_preview() { self.previews.contains(key) } else { self.tiles.contains(key) };
        !cached && !self.failed.contains(key)
    }

    /// Recomputes the render queue for the current viewport.
    pub fn schedule(&mut self) {
        self.update_render_key();
        if !self.jobs_dirty || self.doc.is_none() || self.layout.is_empty() {
            return;
        }
        self.jobs_dirty = false;
        self.jobs.clear();
        let visible = self.visible_pages();
        let vw = self.viewport[0] * self.dpr;
        let vh = self.viewport[1] * self.dpr;
        let center = [vw / 2., vh / 2.];
        let origin = self.origin();
        for page in visible.clone() {
            let job = self.preview_job(page);
            if self.want(&job.key) {
                self.jobs.push(job);
            }
        }
        let key = self.render_key;
        let scale = key_scale(key);
        let current = self.device_scale();
        let factor = current / scale;
        let main = self.main_axis();
        let margin = [if main == 0 { vw / 2. } else { 0. }, if main == 1 { vh / 2. } else { 0. }];
        self.ranked.clear();
        let lo = visible.start.saturating_sub(1);
        let hi = (visible.end + 1).min(self.layout.len());
        for page in lo..hi {
            if !self.needs_tiles(page, scale) {
                continue;
            }
            let [ox, oy] = self.page_origin(page, origin);
            let [w, h] = self.layout.page_size(page);
            let pw = ((w * scale).round() as u32).max(1);
            let ph = ((h * scale).round() as u32).max(1);
            let x0 = ((-margin[0] - ox) / factor).max(0.);
            let y0 = ((-margin[1] - oy) / factor).max(0.);
            let x1 = ((vw + margin[0] - ox) / factor).min(pw as f32);
            let y1 = ((vh + margin[1] - oy) / factor).min(ph as f32);
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            for ty in (y0 as u32 / TILE)..(y1 as u32).div_ceil(TILE) {
                for tx in (x0 as u32 / TILE)..(x1 as u32).div_ceil(TILE) {
                    let k = Key { page: page as u32, scale: key, tx: tx as u16, ty: ty as u16 };
                    if !self.want(&k) {
                        continue;
                    }
                    let x = tx * TILE;
                    let y = ty * TILE;
                    let job = Job { key: k, scale, x: x as i32, y: y as i32, width: TILE.min(pw - x), height: TILE.min(ph - y) };
                    let cx = ox + (x as f32 + job.width as f32 / 2.) * factor - center[0];
                    let cy = oy + (y as f32 + job.height as f32 / 2.) * factor - center[1];
                    let inside = cx.abs() <= vw / 2. + job.width as f32 * factor && cy.abs() <= vh / 2. + job.height as f32 * factor;
                    let distance = (cx * cx + cy * cy).sqrt() + if inside { 0. } else { 1e7 };
                    self.ranked.push((distance, job));
                }
            }
        }
        self.ranked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let split = self.ranked.partition_point(|(d, _)| *d < 1e7);
        self.jobs.extend(self.ranked[..split].iter().map(|(_, j)| *j));
        let before = visible.start.saturating_sub(PREFETCH_PAGES);
        let after = (visible.end + PREFETCH_PAGES).min(self.layout.len());
        for page in (visible.end..after).chain(before..visible.start) {
            let job = self.preview_job(page);
            if self.want(&job.key) {
                self.jobs.push(job);
            }
        }
        self.jobs.extend(self.ranked[split..].iter().map(|(_, j)| *j));
        self.jobs.truncate(MAX_JOBS);
        self.scheduler.submit(&self.jobs);
    }

    /// Builds the draw list for the current viewport, in device pixels.
    pub fn build_frame(&mut self) {
        self.ops.clear();
        self.tiles.tick();
        self.previews.tick();
        if self.layout.is_empty() {
            return;
        }
        let visible = self.visible_pages();
        let origin = self.origin();
        let current = self.device_scale();
        let vw = (self.viewport[0] * self.dpr) as i32;
        let vh = (self.viewport[1] * self.dpr) as i32;
        let keys = [self.prev_key, self.render_key];
        for page in visible {
            let [ox, oy] = self.page_origin(page, origin);
            let [w, h] = self.layout.page_size(page);
            let rect = IRect::from_edges(ox, oy, ox + w * current, oy + h * current);
            let border = IRect { x: rect.x - 1, y: rect.y - 1, w: rect.w + 2, h: rect.h + 2 };
            self.ops.push(Op::Fill { rect: border, color: self.opts.border });
            self.ops.push(Op::Fill { rect, color: self.opts.page_background | 0xFF00_0000 });
            let preview = Key::preview(page as u32);
            if self.previews.touch(&preview).is_some() {
                self.ops.push(Op::Image { rect, key: preview });
            }
            for (i, key) in keys.into_iter().enumerate() {
                if key == 0 || (i == 0 && key == keys[1]) {
                    continue;
                }
                let scale = key_scale(key);
                if !self.needs_tiles(page, scale) {
                    continue;
                }
                let factor = current / scale;
                let pw = ((w * scale).round() as u32).max(1);
                let ph = ((h * scale).round() as u32).max(1);
                let x0 = ((-ox) / factor).max(0.);
                let y0 = ((-oy) / factor).max(0.);
                let x1 = ((vw as f32 - ox) / factor).min(pw as f32);
                let y1 = ((vh as f32 - oy) / factor).min(ph as f32);
                if x0 >= x1 || y0 >= y1 {
                    continue;
                }
                for ty in (y0 as u32 / TILE)..(y1 as u32).div_ceil(TILE) {
                    for tx in (x0 as u32 / TILE)..(x1 as u32).div_ceil(TILE) {
                        let k = Key { page: page as u32, scale: key, tx: tx as u16, ty: ty as u16 };
                        if self.tiles.touch(&k).is_none() {
                            continue;
                        }
                        let left = (tx * TILE) as f32;
                        let top = (ty * TILE) as f32;
                        let right = ((tx + 1) * TILE).min(pw) as f32;
                        let bottom = ((ty + 1) * TILE).min(ph) as f32;
                        let r = IRect::from_edges(ox + left * factor, oy + top * factor, ox + right * factor, oy + bottom * factor);
                        self.ops.push(Op::Image { rect: r, key: k });
                    }
                }
            }
            self.push_highlights(page as u32, [ox, oy], current);
        }
    }

    fn push_highlights(&mut self, page: u32, origin: [f32; 2], scale: f32) {
        let to_rect = |r: &PdfNativeRect| {
            IRect::from_edges(origin[0] + r.left * scale, origin[1] + r.top * scale, origin[0] + r.right * scale, origin[1] + r.bottom * scale)
        };
        if let Some(hits) = self.search.hits.get(&page).filter(|_| self.opts.highlights_enabled) {
            let current = self.search.current.filter(|(p, _)| *p == page).map(|(_, i)| i);
            for (i, &(start, len)) in hits.ranges.iter().enumerate() {
                let color = if current == Some(i as u32) { self.opts.current_match_color } else { self.opts.search_color };
                for r in &hits.rects[start as usize..(start + len) as usize] {
                    self.ops.push(Op::Fill { rect: to_rect(r), color });
                }
            }
        }
        for (p, r) in &self.selection.rects {
            if *p == page {
                self.ops.push(Op::Fill { rect: to_rect(r), color: self.opts.selection_color });
            }
        }
    }

    /// Maps a viewport point (logical pixels) to a page and its view-space coordinates.
    pub fn hit_page(&self, x: f32, y: f32) -> Option<(u32, f32, f32)> {
        if self.layout.is_empty() {
            return None;
        }
        let origin = self.origin();
        let z = self.zoom as f64;
        let cx = ((x as f64 - origin[0]) / z) as f32;
        let cy = ((y as f64 - origin[1]) / z) as f32;
        let main = if self.main_axis() == 1 { cy } else { cx };
        let range = self.layout.range(main - 1., main + 1.);
        for page in range {
            let [px, py, w, h] = self.layout.page_rect(page);
            if cx >= px && cx <= px + w && cy >= py && cy <= py + h {
                return Some((page as u32, cx - px, cy - py));
            }
        }
        None
    }

    fn page_links(&mut self, page: u32, blocking: bool) -> Option<&Vec<PdfNativeLink>> {
        if !self.links.contains_key(&page) {
            let doc = self.doc.clone()?;
            let mut links = Vec::new();
            let loaded = if blocking {
                doc.read(|d| d.page_links(page, &mut links)).ok().and_then(|r| r.ok()).is_some()
            } else {
                doc.try_read(|d| d.page_links(page, &mut links)).and_then(|r| r.ok()).is_some()
            };
            if !loaded {
                return None;
            }
            if self.links.len() >= MAX_LINK_PAGES {
                self.links.clear();
            }
            self.links.insert(page, links);
        }
        self.links.get(&page)
    }

    pub fn link_at(&mut self, x: f32, y: f32, blocking: bool) -> Option<PdfNativeLink> {
        let (page, px, py) = self.hit_page(x, y)?;
        self.page_links(page, blocking)?.iter().rev().find(|l| l.rect.contains(px, py)).cloned()
    }

    /// A click at a viewport point. Links are reported as `linkTap` (with the source page,
    /// rect and target) for the host to follow; anything else clears the selection.
    pub fn tap(&mut self, x: f32, y: f32) -> bool {
        let link = if self.opts.links_enabled { self.link_at(x, y, true) } else { None };
        if let Some(link) = link {
            let mut e = JsEvent::new("linkTap");
            e.page = self.hit_page(x, y).map(|(p, _, _)| p);
            let r = link.rect;
            e.rects = Some(vec![r.left as f64, r.top as f64, r.right as f64, r.bottom as f64]);
            match &link.target {
                PdfNativeLinkTarget::Destination(d) => {
                    e.target = Some(d.page_index);
                    e.x = d.x.map(|v| v as f64);
                    e.y = d.y.map(|v| v as f64);
                    e.zoom = d.zoom.map(|v| v as f64);
                }
                PdfNativeLinkTarget::Uri(uri) => e.uri = Some(uri.clone()),
                PdfNativeLinkTarget::External(path) => e.uri = path.clone(),
                PdfNativeLinkTarget::Unsupported => {}
            }
            self.events.emit(e);
            return true;
        }
        let had_selection = !self.selection.rects.is_empty();
        self.clear_selection();
        let mut e = JsEvent::new("tap");
        if let Some((page, px, py)) = self.hit_page(x, y) {
            e.page = Some(page);
            e.x = Some(px as f64);
            e.y = Some(py as f64);
        }
        self.events.emit(e);
        had_selection
    }

    /// `slop`: hit tolerance in view pixels.
    fn char_at(&self, x: f32, y: f32, slop: f32) -> Option<(u32, u32)> {
        let (page, px, py) = self.hit_page(x, y)?;
        let tolerance = (slop / self.zoom).max(2.);
        let doc = self.doc.as_ref()?;
        let index = doc.read(|d| d.char_index_at_point(page, px, py, tolerance)).ok()?.ok()??;
        Some((page, index))
    }

    pub fn select_begin(&mut self, x: f32, y: f32) -> bool {
        if !self.opts.selection_enabled {
            return false;
        }
        match self.char_at(x, y, 12.) {
            Some(c) => {
                self.selection.anchor = Some(c);
                self.selection.focus = Some(c);
                self.update_selection_rects();
                true
            }
            None => {
                self.clear_selection();
                false
            }
        }
    }

    pub fn select_update(&mut self, x: f32, y: f32) -> bool {
        if self.selection.anchor.is_none() {
            return false;
        }
        match self.char_at(x, y, 32.) {
            Some(c) if Some(c) != self.selection.focus => {
                self.selection.focus = Some(c);
                self.update_selection_rects();
                true
            }
            _ => false,
        }
    }

    pub fn select_end(&mut self) {
        if self.selection.anchor.is_some() {
            let mut e = JsEvent::new("selectionChanged");
            e.text = Some(self.selected_text());
            let page = self.ordered_selection().map(|((p, _), _)| p);
            e.page = page;
            e.rects = Some(
                self.selection
                    .rects
                    .iter()
                    .filter(|(p, _)| Some(*p) == page)
                    .flat_map(|(_, r)| [r.left as f64, r.top as f64, r.right as f64, r.bottom as f64])
                    .collect(),
            );
            self.events.emit(e);
        }
    }

    pub fn select_word(&mut self, x: f32, y: f32) -> bool {
        if !self.opts.selection_enabled {
            return false;
        }
        let Some((page, index)) = self.char_at(x, y, 8.) else { return false };
        let Some(doc) = self.doc.clone() else { return false };
        let Some(span) = doc.read(|d| d.word_at(page, index)).ok().and_then(|r| r.ok()).flatten() else { return false };
        self.selection.anchor = Some((page, span.start));
        self.selection.focus = Some((page, span.start + span.count.saturating_sub(1)));
        self.update_selection_rects();
        self.select_end();
        true
    }

    pub fn select_page_text(&mut self, page: u32) {
        if !self.opts.selection_enabled {
            return;
        }
        let Some(doc) = self.doc.clone() else { return };
        let count = doc.read(|d| d.char_count(page)).ok().and_then(|r| r.ok()).unwrap_or(0);
        if count == 0 {
            return;
        }
        self.selection.anchor = Some((page, 0));
        self.selection.focus = Some((page, count - 1));
        self.update_selection_rects();
        self.select_end();
    }

    pub fn clear_selection(&mut self) {
        let had = self.selection.anchor.is_some();
        self.selection = Selection::default();
        if had {
            let mut e = JsEvent::new("selectionChanged");
            e.text = Some(String::new());
            self.events.emit(e);
        }
    }

    fn ordered_selection(&self) -> Option<((u32, u32), (u32, u32))> {
        let (a, f) = (self.selection.anchor?, self.selection.focus?);
        Some(if a <= f { (a, f) } else { (f, a) })
    }

    fn update_selection_rects(&mut self) {
        self.selection.rects.clear();
        let (Some(((p0, c0), (p1, c1))), Some(doc)) = (self.ordered_selection(), self.doc.clone()) else { return };
        let mut rects = Vec::new();
        let _ = doc.read(|d| {
            for page in p0..=p1 {
                let start = if page == p0 { c0 } else { 0 };
                let end = if page == p1 { c1 + 1 } else { d.char_count(page).unwrap_or(0) };
                if end > start && d.text_rects(page, start, end - start, &mut rects).is_ok() {
                    self.selection.rects.extend(rects.iter().map(|r| (page, *r)));
                }
            }
        });
    }

    pub fn selected_text(&self) -> String {
        let (Some(((p0, c0), (p1, c1))), Some(doc)) = (self.ordered_selection(), self.doc.as_ref()) else {
            return String::new();
        };
        doc.read(|d| {
            let mut out = String::new();
            for page in p0..=p1 {
                let start = if page == p0 { c0 } else { 0 };
                let count = if page == p1 { c1 + 1 - start } else { u32::MAX };
                if page > p0 {
                    out.push('\n');
                }
                out.push_str(&d.text_range(page, start, count).unwrap_or_default());
            }
            out
        })
        .unwrap_or_default()
    }

    /// Selection rects as [page, left, top, right, bottom] in view space.
    pub fn selection_rects(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.selection.rects.len() * 5);
        for (page, r) in &self.selection.rects {
            out.extend_from_slice(&[*page as f32, r.left, r.top, r.right, r.bottom]);
        }
        out
    }

    /// Stops a running search, keeping the matches found so far.
    pub fn cancel_search(&mut self) {
        if let Some(cancel) = self.search.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn clear_search(&mut self) {
        self.cancel_search();
        let generation = self.search.generation + 1;
        self.search = SearchState { generation, ..Default::default() };
        *self.inbox.search.lock() = SearchInbox { generation, ..Default::default() };
    }

    /// Searches from `start_page` (the current page by default), wrapping around, on a separate
    /// instance of the document.
    pub fn search(&mut self, query: &str, options: PdfNativeSearchOptions, start_page: Option<u32>) {
        self.clear_search();
        let Some(doc) = self.doc.clone() else { return };
        let Some(query) = PdfNativeSearchQuery::new(query, options) else { return };
        let start_page = start_page.unwrap_or(self.current_page);
        self.search.start_page = start_page;
        let cancel = Arc::new(AtomicBool::new(false));
        self.search.cancel = Some(cancel.clone());
        let generation = self.search.generation;
        let inbox = self.inbox.clone();
        let scheduler = self.scheduler.clone();
        let start = start_page;
        std::thread::Builder::new()
            .name("nsc-pdf-view-search".into())
            .spawn(move || {
                let doc = doc.isolated().unwrap_or(doc);
                let mut last = Instant::now();
                let summary = crate::search::run(&doc, query, start, &cancel, |page, search| {
                    let mut inbox = inbox.search.lock();
                    if inbox.generation != generation {
                        return false;
                    }
                    if !page.is_empty() {
                        let mut hits = PageHits::default();
                        hits.rects.extend_from_slice(&page.rects);
                        hits.ranges.extend(page.matches.iter().map(|m| (m.rects_start, m.rects_len)));
                        hits.chars.extend(page.matches.iter().map(|m| (m.start, m.count)));
                        inbox.pages.push((page.page_index, hits));
                    }
                    inbox.searched = search.pages_searched();
                    inbox.page_count = search.page_count();
                    inbox.total = search.total_matches();
                    drop(inbox);
                    if last.elapsed() >= Duration::from_millis(32) {
                        last = Instant::now();
                        scheduler.notify();
                    }
                    true
                });
                drop(doc);
                let mut inbox = inbox.search.lock();
                if inbox.generation == generation {
                    inbox.done = true;
                    inbox.cancelled = summary.cancelled;
                    inbox.searched = summary.pages_searched;
                    inbox.total = summary.total_matches;
                    drop(inbox);
                    scheduler.notify();
                }
            })
            .expect("spawn search thread");
    }

    fn merge_search(&mut self) -> bool {
        let (pages, searched, page_count, total, done) = {
            let mut inbox = self.inbox.search.lock();
            if inbox.generation != self.search.generation || (inbox.pages.is_empty() && inbox.searched == self.search.searched && inbox.done == self.search.done) {
                return false;
            }
            (std::mem::take(&mut inbox.pages), inbox.searched, inbox.page_count, inbox.total, (inbox.done, inbox.cancelled))
        };
        let (done, cancelled) = done;
        let had = !pages.is_empty();
        for (page, hits) in pages {
            self.search.hits.insert(page, hits);
        }
        self.search.searched = searched;
        self.search.total = total;
        if had || done || self.search.progress_at.is_none_or(|at| at.elapsed() >= SEARCH_PROGRESS_INTERVAL) {
            self.search.progress_at = Some(Instant::now());
            let mut e = JsEvent::new("searchProgress");
            e.count = Some(total);
            e.value = Some(searched as f64);
            e.page = Some(page_count);
            self.events.emit(e);
        }
        if self.search.current.is_none() && had {
            self.step_match(true);
        }
        if done && !self.search.done {
            self.search.done = true;
            self.search.cancel = None;
            let mut e = JsEvent::new("searchDone");
            e.count = Some(total);
            e.cancelled = Some(cancelled);
            self.events.emit(e);
        }
        had
    }

    /// Moves to the next or previous match (wrapping) and scrolls it into view.
    pub fn step_match(&mut self, forward: bool) -> bool {
        if self.search.hits.is_empty() {
            return false;
        }
        let next = match self.search.current {
            None => {
                let from = self.search.start_page;
                self.search
                    .hits
                    .range(from..)
                    .next()
                    .or_else(|| self.search.hits.iter().next())
                    .map(|(p, _)| (*p, 0))
            }
            Some((page, index)) => {
                let len = self.search.hits.get(&page).map_or(0, |h| h.ranges.len() as u32);
                if forward {
                    if index + 1 < len {
                        Some((page, index + 1))
                    } else {
                        self.search
                            .hits
                            .range(page + 1..)
                            .next()
                            .or_else(|| self.search.hits.iter().next())
                            .map(|(p, _)| (*p, 0))
                    }
                } else if index > 0 && index <= len {
                    Some((page, index - 1))
                } else {
                    self.search
                        .hits
                        .range(..page)
                        .next_back()
                        .or_else(|| self.search.hits.iter().next_back())
                        .map(|(p, h)| (*p, h.ranges.len().saturating_sub(1) as u32))
                }
            }
        };
        let Some((page, index)) = next else { return false };
        self.search.current = Some((page, index));
        self.reveal_match(page, index);
        let ordinal: u32 = self.search.hits.range(..page).map(|(_, h)| h.ranges.len() as u32).sum::<u32>() + index;
        let mut e = JsEvent::new("searchMatch");
        e.page = Some(page);
        e.value = Some(ordinal as f64);
        e.count = Some(self.search.total);
        if let Some(hits) = self.search.hits.get(&page) {
            let (start, count) = hits.chars.get(index as usize).copied().unwrap_or_default();
            e.index = Some(start);
            e.length = Some(count);
            let (rs, rl) = hits.ranges.get(index as usize).copied().unwrap_or_default();
            let rects = hits.rects.get(rs as usize..(rs + rl) as usize).unwrap_or_default();
            e.rects = Some(rects.iter().flat_map(|r| [r.left as f64, r.top as f64, r.right as f64, r.bottom as f64]).collect());
        }
        self.events.emit(e);
        true
    }

    /// 0-based position of the current match among all matches.
    pub fn match_ordinal(&self) -> Option<u32> {
        let (page, index) = self.search.current?;
        Some(self.search.hits.range(..page).map(|(_, h)| h.ranges.len() as u32).sum::<u32>() + index)
    }

    /// Every match so far: [page, charStart, charCount, rectStart, rectCount] each, and the
    /// [left, top, right, bottom] rects they index.
    pub fn search_matches(&self) -> (Vec<u32>, Vec<f32>) {
        let mut matches = Vec::with_capacity(self.search.total as usize * 5);
        let mut rects = Vec::new();
        for (page, hits) in &self.search.hits {
            for (i, (rs, rl)) in hits.ranges.iter().enumerate() {
                let (start, count) = hits.chars.get(i).copied().unwrap_or_default();
                matches.extend_from_slice(&[*page, start, count, (rects.len() / 4) as u32, *rl]);
                for r in hits.rects.get(*rs as usize..(*rs + *rl) as usize).unwrap_or_default() {
                    rects.extend_from_slice(&[r.left, r.top, r.right, r.bottom]);
                }
            }
        }
        (matches, rects)
    }

    pub fn set_search_colors(&mut self, highlight: Option<u32>, current: Option<u32>) {
        if let Some(c) = highlight {
            self.opts.search_color = c;
        }
        if let Some(c) = current {
            self.opts.current_match_color = c;
        }
    }

    fn reveal_match(&mut self, page: u32, index: u32) {
        let Some(hits) = self.search.hits.get(&page) else { return };
        let Some(&(start, len)) = hits.ranges.get(index as usize) else { return };
        let Some(first) = hits.rects.get(start as usize) else { return };
        let bounds = hits.rects[start as usize..(start + len) as usize].iter().fold(*first, |a, r| a.union(r));
        let [x, y, _, _] = self.layout.page_rect(page as usize);
        let z = self.zoom as f64;
        let off = self.center_offset();
        let left = off[0] + (x + bounds.left) as f64 * z;
        let top = off[1] + (y + bounds.top) as f64 * z;
        let right = off[0] + (x + bounds.right) as f64 * z;
        let bottom = off[1] + (y + bounds.bottom) as f64 * z;
        let (vw, vh) = (self.viewport[0] as f64, self.viewport[1] as f64);
        let visible = left >= self.scroll[0] && right <= self.scroll[0] + vw && top >= self.scroll[1] && bottom <= self.scroll[1] + vh;
        if !visible {
            self.scroll = [(left + right) / 2. - vw / 2., (top + bottom) / 2. - vh / 2.];
            self.clamp_scroll();
            self.scroll_dirty = true;
            self.jobs_dirty = true;
            self.after_change();
        }
    }

    pub fn search_state(&self) -> (u32, u32, bool, Option<(u32, u32)>) {
        (self.search.total, self.search.searched, self.search.done, self.search.current)
    }

    pub fn dispose(&mut self) {
        self.cancel_search();
        self.scheduler.stop();
        self.events.clear();
        self.tiles.clear();
        self.previews.clear();
        self.doc = None;
    }
}
