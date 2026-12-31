
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::cell::RefCell;
use std::sync::Arc;
use std::thread::JoinHandle;

use futures::channel::oneshot;
use futures::{FutureExt, StreamExt};
use libwebrtc::native::yuv_helper;
use libwebrtc::video_frame::{BoxVideoBuffer, VideoBuffer, VideoRotation};
use libwebrtc::video_stream::native::NativeVideoStream;
use napi::bindgen_prelude::*;
use parking_lot::Mutex;

use crate::convert::type_error;
use crate::events::{EventSink, EventValue, JsEvent};
use crate::media::NSCMediaStreamTrack;
use crate::view::{self, ViewOwner, ViewShared};

#[derive(Clone)]
pub(crate) enum Pixels {
    /// Upright, tightly packed RGBA.
    Rgba(Arc<Vec<u8>>),
    #[cfg(target_os = "windows")]
    Gpu(Arc<BoxVideoBuffer>),
}

impl Default for Pixels {
    fn default() -> Self {
        Self::Rgba(Arc::default())
    }
}

#[derive(Default)]
pub(crate) struct LatestFrame {
    pub width: u32,
    pub height: u32,
    pub pixels: Pixels,
    pub id: u64,
}

impl LatestFrame {
    pub fn rgba(&mut self) -> Arc<Vec<u8>> {
        #[cfg(target_os = "windows")]
        if let Pixels::Gpu(buffer) = &self.pixels {
            let mut rgba = Vec::new();
            to_rgba(buffer, &mut rgba);
            self.pixels = Pixels::Rgba(Arc::new(rgba));
        }
        match &self.pixels {
            Pixels::Rgba(rgba) => rgba.clone(),
            #[cfg(target_os = "windows")]
            Pixels::Gpu(_) => unreachable!(),
        }
    }
}

fn to_rgba(buffer: &BoxVideoBuffer, rgba: &mut Vec<u8>) -> (u32, u32) {
    let converted;
    let i420 = match buffer.as_i420() {
        Some(b) => b,
        None => {
            converted = buffer.to_i420();
            &converted
        }
    };
    let (w, h) = (i420.width(), i420.height());
    let (sy, su, sv) = i420.strides();
    let (y, u, v) = i420.data();
    rgba.resize(w as usize * h as usize * 4, 0);
    // libyuv "ABGR" is R,G,B,A in memory.
    yuv_helper::i420_to_abgr(y, sy, u, su, v, sv, rgba, w * 4, w as i32, h as i32);
    (w, h)
}

#[cfg(target_os = "windows")]
fn stays_on_gpu(shared: &RendererShared, buffer: &BoxVideoBuffer, rotation: VideoRotation) -> bool {
    rotation == VideoRotation::VideoRotation0
        && shared.view.draws_gpu_frames()
        && buffer.as_native().is_some_and(|b| b.get_d3d11_picture().is_some())
}

pub(crate) struct RendererShared {
    pub frame: Mutex<LatestFrame>,
    sink: EventSink,
    /// Coalesces `frame` events until JS consumes one.
    notified: AtomicBool,
    frame_counter: AtomicU64,
    pub view: ViewShared,
}

struct Subscription {
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Subscription {
    fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Renders a video track. Events: `frame` (`width`, `height`, `frameId`; coalesced until the
/// next `readPixels`/`present`/`acknowledge`), `resize` (`width`, `height`).
#[napi(js_name = "NSCVideoRenderer")]
pub struct NSCVideoRenderer {
    shared: Arc<RendererShared>,
    subscription: Mutex<Option<Subscription>>,
    track_id: Mutex<Option<String>>,
    /// JS (= UI) thread only.
    owner: RefCell<ViewOwner>,
}

fn rotate_rgba(src: &[u8], w: u32, h: u32, rotation: VideoRotation) -> (Vec<u8>, u32, u32) {
    let (w, h) = (w as usize, h as usize);
    match rotation {
        VideoRotation::VideoRotation0 => (src.to_vec(), w as u32, h as u32),
        VideoRotation::VideoRotation180 => {
            let mut out = vec![0u8; src.len()];
            for (i, px) in src.chunks_exact(4).enumerate() {
                let j = w * h - 1 - i;
                out[j * 4..j * 4 + 4].copy_from_slice(px);
            }
            (out, w as u32, h as u32)
        }
        VideoRotation::VideoRotation90 | VideoRotation::VideoRotation270 => {
            // Output is h x w.
            let mut out = vec![0u8; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let (nx, ny) = if rotation == VideoRotation::VideoRotation90 { (h - 1 - y, x) } else { (y, w - 1 - x) };
                    let s = (y * w + x) * 4;
                    let d = (ny * h + nx) * 4;
                    out[d..d + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            (out, h as u32, w as u32)
        }
    }
}

impl NSCVideoRenderer {
    fn detach(&self) {
        if let Some(mut sub) = self.subscription.lock().take() {
            sub.stop();
        }
        *self.track_id.lock() = None;
    }
}

#[napi]
impl NSCVideoRenderer {
    #[napi(constructor)]
    pub fn new() -> Self {
        Self {
            shared: Arc::new(RendererShared {
                frame: Mutex::new(LatestFrame::default()),
                sink: EventSink::default(),
                notified: AtomicBool::new(false),
                frame_counter: AtomicU64::new(0),
                view: ViewShared::default(),
            }),
            subscription: Mutex::new(None),
            track_id: Mutex::new(None),
            owner: RefCell::new(ViewOwner::default()),
        }
    }

    #[napi]
    pub fn set_event_handler(&self, handler: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        self.shared.sink.set(handler)
    }

    #[napi]
    pub fn set_track(&self, track: Option<&NSCMediaStreamTrack>) -> Result<()> {
        let video = match track {
            None => {
                self.detach();
                return Ok(());
            }
            Some(t) => t.video_track().ok_or_else(|| type_error("NSCVideoRenderer needs a video track"))?,
        };
        let id = video.id();
        if self.track_id.lock().as_deref() == Some(id.as_str()) {
            return Ok(());
        }
        self.detach();

        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let shared = self.shared.clone();
        let thread = std::thread::Builder::new()
            .name("nsc-webrtc-render".into())
            .spawn(move || {
                let mut stream = NativeVideoStream::new(video);
                let mut stop_rx = stop_rx.fuse();
                futures::executor::block_on(async {
                    let mut scratch: Vec<u8> = Vec::new();
                    loop {
                        let frame = futures::select! {
                            frame = stream.next().fuse() => frame,
                            _ = stop_rx => None,
                        };
                        let Some(frame) = frame else { break };
                        #[cfg(target_os = "windows")]
                        let on_gpu = stays_on_gpu(&shared, &frame.buffer, frame.rotation);
                        #[cfg(not(target_os = "windows"))]
                        let on_gpu = false;
                        let (pixels, w, h) = if on_gpu {
                            #[cfg(target_os = "windows")]
                            {
                                let (w, h) = (frame.buffer.width(), frame.buffer.height());
                                (Pixels::Gpu(Arc::new(frame.buffer)), w, h)
                            }
                            #[cfg(not(target_os = "windows"))]
                            unreachable!()
                        } else {
                            let (w, h) = to_rgba(&frame.buffer, &mut scratch);
                            let (rgba, w, h) = rotate_rgba(&scratch, w, h, frame.rotation);
                            (Pixels::Rgba(Arc::new(rgba)), w, h)
                        };

                        let id = shared.frame_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        let resized = {
                            let mut latest = shared.frame.lock();
                            let resized = latest.width != w || latest.height != h;
                            *latest = LatestFrame { width: w, height: h, pixels, id };
                            resized
                        };
                        if resized {
                            shared.sink.emit(
                                JsEvent::new("resize")
                                    .with("width", EventValue::Num(w as f64))
                                    .with("height", EventValue::Num(h as f64)),
                            );
                        }
                        if !shared.notified.swap(true, Ordering::AcqRel) {
                            shared.sink.emit(
                                JsEvent::new("frame")
                                    .with("width", EventValue::Num(w as f64))
                                    .with("height", EventValue::Num(h as f64))
                                    .with("frameId", EventValue::Num(id as f64)),
                            );
                        }
                        view::on_frame(&shared);
                    }
                    stream.close();
                });
            })
            .map_err(|e| Error::from_reason(e.to_string()))?;

        *self.subscription.lock() = Some(Subscription { stop: Some(stop_tx), thread: Some(thread) });
        *self.track_id.lock() = Some(id);
        Ok(())
    }

    #[napi(getter)]
    pub fn video_width(&self) -> u32 {
        self.shared.frame.lock().width
    }

    #[napi(getter)]
    pub fn video_height(&self) -> u32 {
        self.shared.frame.lock().height
    }

    #[napi(getter)]
    pub fn frame_id(&self) -> f64 {
        self.shared.frame.lock().id as f64
    }

    #[napi]
    pub fn acknowledge(&self) {
        self.shared.notified.store(false, Ordering::Release);
    }

    #[napi]
    pub fn read_pixels(&self, mut dst: Uint8Array) -> bool {
        self.shared.notified.store(false, Ordering::Release);
        let rgba = self.shared.frame.lock().rgba();
        if rgba.is_empty() || dst.len() < rgba.len() {
            return false;
        }
        // SAFETY: called synchronously on the JS thread; no other view of `dst` is live in Rust.
        let out = unsafe { dst.as_mut() };
        out[..rgba.len()].copy_from_slice(&rgba);
        true
    }

    /// Linux: GtkPicture address; 0 elsewhere or without GTK.
    #[napi(getter)]
    pub fn widget(&self) -> f64 {
        view::widget(&self.shared, &mut self.owner.borrow_mut()) as f64
    }

    #[napi(getter)]
    pub fn get_mirror(&self) -> bool {
        self.shared.view.mirror.load(Ordering::Relaxed)
    }

    #[napi(setter)]
    pub fn set_mirror(&self, mirror: bool) {
        view::set_mirror(&self.shared, &self.owner.borrow(), mirror);
    }

    /// Linux only; Windows/Xbox use `Image.Stretch`.
    #[napi(getter, ts_return_type = "'contain' | 'cover' | 'fill'")]
    pub fn get_object_fit(&self) -> &'static str {
        match *self.shared.view.fit.lock() {
            nsc_view::ObjectFit::Contain => "contain",
            nsc_view::ObjectFit::Cover => "cover",
            nsc_view::ObjectFit::Fill => "fill",
        }
    }

    #[napi(setter)]
    pub fn set_object_fit(&self, #[napi(ts_arg_type = "'contain' | 'cover' | 'fill'")] fit: String) -> Result<()> {
        let fit = nsc_view::ObjectFit::parse(&fit).ok_or_else(|| type_error(format!("Invalid objectFit '{fit}'")))?;
        view::set_object_fit(&self.shared, &self.owner.borrow(), fit);
        Ok(())
    }

    /// Windows/Xbox: `key` is `NSWinRT.interop.pointerKey(source)` of a SurfaceImageSource created
    /// at the video size. Throws elsewhere.
    #[napi]
    pub fn attach_surface_image_source(&self, key: String, width: u32, height: u32) -> Result<()> {
        view::attach_surface(&self.shared, &mut self.owner.borrow_mut(), &key, width, height).map_err(Error::from_reason)
    }

    #[napi]
    pub fn detach_surface_image_source(&self) {
        view::detach_surface(&self.shared, &mut self.owner.borrow_mut());
    }

    #[napi]
    pub fn present(&self) -> Result<bool> {
        self.shared.notified.store(false, Ordering::Release);
        view::present(&self.shared, &mut self.owner.borrow_mut()).map_err(Error::from_reason)
    }

    #[napi]
    pub fn dispose(&self) {
        self.detach();
        self.shared.sink.close(None);
        self.release_view();
    }
}

impl NSCVideoRenderer {
    fn release_view(&self) {
        #[cfg(target_os = "linux")]
        {
            *self.shared.view.sink.lock() = None;
        }
        if let Ok(mut owner) = self.owner.try_borrow_mut() {
            view::detach_surface(&self.shared, &mut owner);
            *owner = ViewOwner::default();
        }
    }
}

impl Drop for NSCVideoRenderer {
    fn drop(&mut self) {
        self.detach();
        self.release_view();
    }
}
