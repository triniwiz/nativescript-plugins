use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use parking_lot::{Condvar, Mutex};
use pdf_core::types::{PdfNativePixelFormat, PdfNativeRenderOptions};

use crate::shared::SharedDoc;

/// Device pixels per tile side.
pub const TILE: u32 = 512;
const TILE_BYTES: usize = (TILE * TILE * 4) as usize;
const POOL_LIMIT: usize = 32;

static POOL: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

pub fn take_buffer(len: usize) -> Vec<u8> {
    if len <= TILE_BYTES {
        if let Some(mut buffer) = POOL.lock().pop() {
            buffer.resize(len, 0);
            return buffer;
        }
        let mut buffer = Vec::with_capacity(TILE_BYTES);
        buffer.resize(len, 0);
        return buffer;
    }
    vec![0; len]
}

pub fn recycle(buffer: Vec<u8>) {
    if buffer.capacity() == TILE_BYTES {
        let mut pool = POOL.lock();
        if pool.len() < POOL_LIMIT {
            pool.push(buffer);
        }
    }
}

/// Releases a platform texture handle; set once by the GTK host.
pub static TEXTURE_RELEASE: OnceLock<fn(usize)> = OnceLock::new();

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Key {
    pub page: u32,
    /// Render scale (device pixels per point) times 1000; 0 for a page preview.
    pub scale: u32,
    pub tx: u16,
    pub ty: u16,
}

impl Key {
    pub fn preview(page: u32) -> Self {
        Self { page, scale: 0, tx: 0, ty: 0 }
    }

    pub fn is_preview(&self) -> bool {
        self.scale == 0
    }
}

pub fn scale_key(scale: f32) -> u32 {
    ((scale * 1000.).round() as u32).max(1)
}

pub fn key_scale(key: u32) -> f32 {
    key as f32 / 1000.
}

pub struct Image {
    pub width: u32,
    pub height: u32,
    /// BGRA, tightly packed. `None` once uploaded to `texture`.
    pub pixels: Option<Vec<u8>>,
    pub texture: usize,
    last_used: u64,
}

impl Image {
    fn bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        if self.texture != 0 {
            if let Some(release) = TEXTURE_RELEASE.get() {
                release(self.texture);
            }
        }
        if let Some(pixels) = self.pixels.take() {
            recycle(pixels);
        }
    }
}

/// Byte-bounded LRU of rendered images. Main thread only.
pub struct Cache {
    entries: HashMap<Key, Image>,
    bytes: usize,
    budget: usize,
    clock: u64,
}

impl Cache {
    pub fn new(budget: usize) -> Self {
        Self { entries: HashMap::new(), bytes: 0, budget, clock: 0 }
    }

    pub fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    pub fn contains(&self, key: &Key) -> bool {
        self.entries.contains_key(key)
    }

    /// Looks up an image and marks it used in the current frame.
    pub fn touch(&mut self, key: &Key) -> Option<&Image> {
        let clock = self.clock;
        self.entries.get_mut(key).map(|e| {
            e.last_used = clock;
            &*e
        })
    }

    pub fn get(&self, key: &Key) -> Option<&Image> {
        self.entries.get(key)
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn get_mut(&mut self, key: &Key) -> Option<&mut Image> {
        self.entries.get_mut(key)
    }

    pub fn insert(&mut self, key: Key, width: u32, height: u32, pixels: Vec<u8>) {
        let image = Image { width, height, pixels: Some(pixels), texture: 0, last_used: self.clock };
        self.bytes += image.bytes();
        if let Some(old) = self.entries.insert(key, image) {
            self.bytes -= old.bytes();
        }
        self.evict();
    }

    fn evict(&mut self) {
        if self.bytes <= self.budget {
            return;
        }
        let mut order: Vec<(u64, Key)> = self.entries.iter().map(|(k, e)| (e.last_used, *k)).collect();
        order.sort_unstable_by_key(|(used, _)| *used);
        for (used, key) in order {
            if self.bytes <= self.budget * 3 / 4 || used == self.clock {
                break;
            }
            if let Some(e) = self.entries.remove(&key) {
                self.bytes -= e.bytes();
            }
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&Key) -> bool) {
        let bytes = &mut self.bytes;
        self.entries.retain(|k, e| {
            let kept = keep(k);
            if !kept {
                *bytes -= e.bytes();
            }
            kept
        });
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Job {
    pub key: Key,
    pub scale: f32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// `width == 0` marks a failed render.
pub struct Rendered {
    pub key: Key,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub revision: u64,
    pub layers: u8,
}

struct Queue {
    jobs: VecDeque<Job>,
    current: Option<Key>,
    doc: Option<SharedDoc>,
    revision: u64,
    background: u32,
    layers: u8,
    wake_at: Option<Instant>,
    stop: bool,
}

pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// One render thread per view: PDFium is serialized anyway, so more threads would only
/// contend for the guard.
pub struct Scheduler {
    queue: Mutex<Queue>,
    signal: Condvar,
    done: Mutex<Vec<Rendered>>,
    notified: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl Scheduler {
    pub fn start() -> Arc<Self> {
        let scheduler = Arc::new(Self {
            queue: Mutex::new(Queue {
                jobs: VecDeque::new(),
                current: None,
                doc: None,
                revision: 0,
                background: 0xFFFF_FFFF,
                layers: 3,
                wake_at: None,
                stop: false,
            }),
            signal: Condvar::new(),
            done: Mutex::new(Vec::new()),
            notified: AtomicBool::new(false),
            waker: Mutex::new(None),
        });
        let worker = scheduler.clone();
        std::thread::Builder::new()
            .name("nsc-pdf-render".into())
            .spawn(move || worker.run())
            .expect("spawn render thread");
        scheduler
    }

    pub fn set_waker(&self, waker: Option<Waker>) {
        *self.waker.lock() = waker;
    }

    pub fn set_document(&self, doc: Option<SharedDoc>, revision: u64) {
        let mut q = self.queue.lock();
        q.doc = doc;
        q.revision = revision;
        q.jobs.clear();
    }

    pub fn set_background(&self, color: u32) {
        self.queue.lock().background = color;
    }

    /// Bit 0 annotations, bit 1 form fields; drops queued jobs rendered with the old layers.
    pub fn set_layers(&self, layers: u8) {
        let mut q = self.queue.lock();
        q.layers = layers;
        q.jobs.clear();
    }

    /// Replaces the pending jobs; the one being rendered finishes.
    pub fn submit(&self, jobs: &[Job]) {
        let mut q = self.queue.lock();
        q.jobs.clear();
        let current = q.current;
        q.jobs.extend(jobs.iter().filter(|j| Some(j.key) != current).copied());
        drop(q);
        self.signal.notify_one();
    }

    pub fn pending(&self) -> usize {
        let q = self.queue.lock();
        q.jobs.len() + q.current.is_some() as usize + self.done.lock().len()
    }

    /// Wakes the host after `delay` (coalesced with earlier requests).
    pub fn wake_after(&self, delay: std::time::Duration) {
        let at = Instant::now() + delay;
        let mut q = self.queue.lock();
        if q.wake_at.is_none_or(|w| at < w) {
            q.wake_at = Some(at);
        }
        drop(q);
        self.signal.notify_one();
    }

    /// Takes finished renders; clears the notification so the next one wakes the host again.
    pub fn drain(&self, out: &mut Vec<Rendered>) {
        self.notified.store(false, Ordering::Release);
        out.append(&mut self.done.lock());
    }

    pub fn stop(&self) {
        let mut q = self.queue.lock();
        q.stop = true;
        q.jobs.clear();
        q.doc = None;
        drop(q);
        self.set_waker(None);
        self.signal.notify_one();
    }

    /// Wakes the host (coalesced until the next [Scheduler::drain]).
    pub fn notify(&self) {
        self.wake();
    }

    fn wake(&self) {
        if !self.notified.swap(true, Ordering::AcqRel) {
            let waker = self.waker.lock().clone();
            if let Some(waker) = waker {
                waker();
            }
        }
    }

    fn run(self: Arc<Self>) {
        loop {
            let (job, doc, revision, background, layers) = {
                let mut q = self.queue.lock();
                q.current = None;
                loop {
                    if q.stop {
                        return;
                    }
                    if !q.jobs.is_empty() && q.doc.is_some() {
                        break;
                    }
                    match q.wake_at {
                        Some(at) if at <= Instant::now() => {
                            q.wake_at = None;
                            drop(q);
                            self.notified.store(false, Ordering::Release);
                            self.wake();
                            q = self.queue.lock();
                        }
                        Some(at) => {
                            self.signal.wait_until(&mut q, at);
                        }
                        None => self.signal.wait(&mut q),
                    }
                }
                let job = q.jobs.pop_front().expect("job");
                q.current = Some(job.key);
                (job, q.doc.clone().expect("doc"), q.revision, q.background, q.layers)
            };
            let mut pixels = take_buffer(job.width as usize * job.height as usize * 4);
            let options = PdfNativeRenderOptions {
                format: PdfNativePixelFormat::Bgra,
                background: Some(background),
                annotations: layers & 1 != 0,
                forms: layers & 2 != 0,
                ..Default::default()
            };
            let rendered = doc
                .read(|d| {
                    d.render_tile(
                        job.key.page,
                        job.scale,
                        job.x,
                        job.y,
                        job.width,
                        job.height,
                        job.width as usize * 4,
                        &options,
                        &mut pixels,
                    )
                })
                .map(|r| r.is_ok())
                .unwrap_or(false);
            drop(doc);
            let result = if rendered {
                Rendered { key: job.key, width: job.width, height: job.height, pixels, revision, layers }
            } else {
                recycle(pixels);
                Rendered { key: job.key, width: 0, height: 0, pixels: Vec::new(), revision, layers }
            };
            self.done.lock().push(result);
            self.wake();
        }
    }
}
