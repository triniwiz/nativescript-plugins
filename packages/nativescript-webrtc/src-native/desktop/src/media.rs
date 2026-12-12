use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use libwebrtc::media_stream::MediaStream;
use libwebrtc::media_stream_track::{MediaStreamTrack, RtcTrackState};
use libwebrtc::native::yuv_helper;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::video_frame::{I420Buffer, VideoFrame, VideoRotation};
use libwebrtc::video_source::native::NativeVideoSource;
use libwebrtc::video_source::VideoResolution;
use napi::bindgen_prelude::*;
use parking_lot::Mutex;

use crate::convert::{track_state, type_error};
use crate::events::{EventSink, JsEvent};
use crate::factory;

#[cfg(not(feature = "cpal-audio"))]
static MIC_USERS: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn new_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:x}-{:x}", nanos, COUNTER.fetch_add(1, Ordering::Relaxed))
}

#[napi(object)]
#[derive(Clone, Default)]
pub struct TrackSettings {
    pub device_id: Option<String>,
    pub group_id: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub aspect_ratio: Option<f64>,
    pub facing_mode: Option<String>,
    pub display_surface: Option<String>,
}

pub(crate) struct CaptureThread {
    pub stop: Arc<AtomicBool>,
    pub thread: Option<JoinHandle<()>>,
}

impl CaptureThread {
    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(crate) enum Source {
    Remote,
    #[cfg(not(feature = "cpal-audio"))]
    Microphone,
    #[cfg(feature = "cpal-audio")]
    CpalMicrophone(Mutex<Option<crate::audio_io::MicCapture>>),
    Camera(Mutex<Option<Box<dyn nsc_capture::CameraSession>>>),
    Display(Mutex<CaptureThread>),
    Pushed,
}

/// Creates further tracks on a source, for `clone()`.
pub(crate) enum Feed {
    Remote,
    Video(NativeVideoSource),
    Audio(libwebrtc::audio_source::native::NativeAudioSource),
    #[cfg(not(feature = "cpal-audio"))]
    DeviceAudio,
}

/// Shared by a track and its clones; the capture is released when the last live one stops.
pub(crate) struct SourceShared {
    source: Source,
    feed: Feed,
    users: AtomicUsize,
    ended: AtomicBool,
    settings: Mutex<TrackSettings>,
    tracks: Mutex<Vec<std::sync::Weak<TrackShared>>>,
}

impl SourceShared {
    fn release(&self) {
        match &self.source {
            Source::Camera(session) => {
                if let Some(mut session) = session.lock().take() {
                    session.stop();
                }
            }
            Source::Display(capture) => capture.lock().stop(),
            #[cfg(not(feature = "cpal-audio"))]
            Source::Microphone => {
                if MIC_USERS.fetch_sub(1, Ordering::SeqCst) == 1 {
                    factory().set_adm_recording_enabled(false);
                }
            }
            #[cfg(feature = "cpal-audio")]
            Source::CpalMicrophone(capture) => {
                if let Some(mut capture) = capture.lock().take() {
                    capture.stop();
                }
            }
            Source::Remote | Source::Pushed => {}
        }
    }

    /// Runs on the capture thread, so releasing the source (which joins it) is left to stop/drop.
    fn source_ended(&self) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        let tracks: Vec<_> = self.tracks.lock().iter().filter_map(|w| w.upgrade()).collect();
        for track in tracks {
            if !track.stopped.load(Ordering::SeqCst) {
                track.sink.close(Some(JsEvent::new("ended")));
            }
        }
    }
}

pub(crate) struct TrackShared {
    label: String,
    source: Arc<SourceShared>,
    stopped: AtomicBool,
    sink: EventSink,
}

impl TrackShared {
    fn stop_source(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        if self.source.users.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.source.release();
        }
    }
}

impl Drop for TrackShared {
    fn drop(&mut self) {
        self.stop_source();
    }
}

/// Events: `ended`.
#[napi(js_name = "NSCMediaStreamTrack")]
#[derive(Clone)]
pub struct NSCMediaStreamTrack {
    pub(crate) track: MediaStreamTrack,
    shared: Arc<TrackShared>,
}

/// Lets `sender.track` map back to the local track that was added.
static LOCAL_TRACKS: std::sync::LazyLock<Mutex<std::collections::HashMap<String, std::sync::Weak<TrackShared>>>> =
    std::sync::LazyLock::new(Default::default);

impl NSCMediaStreamTrack {
    pub(crate) fn new(track: MediaStreamTrack, label: String, source: Source, feed: Feed, settings: TrackSettings) -> Self {
        let source = Arc::new(SourceShared {
            source,
            feed,
            users: AtomicUsize::new(0),
            ended: AtomicBool::new(false),
            settings: Mutex::new(settings),
            tracks: Mutex::new(Vec::new()),
        });
        Self::on_source(track, label, source, false)
    }

    fn on_source(track: MediaStreamTrack, label: String, source: Arc<SourceShared>, stopped: bool) -> Self {
        if !stopped {
            source.users.fetch_add(1, Ordering::SeqCst);
        }
        let is_local = !matches!(source.source, Source::Remote);
        let shared = Arc::new(TrackShared { label, source, stopped: AtomicBool::new(stopped), sink: EventSink::default() });
        {
            let mut tracks = shared.source.tracks.lock();
            tracks.retain(|w| w.strong_count() > 0);
            tracks.push(Arc::downgrade(&shared));
        }
        if is_local {
            let mut registry = LOCAL_TRACKS.lock();
            registry.retain(|_, weak| weak.strong_count() > 0);
            registry.insert(track.id(), Arc::downgrade(&shared));
        }
        Self { track, shared }
    }

    pub(crate) fn from_remote_track(track: MediaStreamTrack) -> Self {
        let label = track.id();
        Self::new(track, label, Source::Remote, Feed::Remote, TrackSettings::default())
    }

    pub(crate) fn lookup(track: MediaStreamTrack) -> Self {
        if let Some(shared) = LOCAL_TRACKS.lock().get(&track.id()).and_then(|w| w.upgrade()) {
            return Self { track, shared };
        }
        Self::from_remote_track(track)
    }

    pub(crate) fn video_track(&self) -> Option<libwebrtc::video_track::RtcVideoTrack> {
        match &self.track {
            MediaStreamTrack::Video(v) => Some(v.clone()),
            MediaStreamTrack::Audio(_) => None,
        }
    }

    fn is_ended(&self) -> bool {
        self.shared.stopped.load(Ordering::SeqCst) || self.shared.source.ended.load(Ordering::SeqCst)
    }
}

#[napi]
impl NSCMediaStreamTrack {
    #[napi]
    pub fn set_event_handler(&self, handler: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        self.shared.sink.set(handler)
    }

    #[napi(getter)]
    pub fn id(&self) -> String {
        self.track.id()
    }

    #[napi(getter)]
    pub fn kind(&self) -> &'static str {
        match self.track {
            MediaStreamTrack::Video(_) => "video",
            MediaStreamTrack::Audio(_) => "audio",
        }
    }

    #[napi(getter)]
    pub fn label(&self) -> String {
        self.shared.label.clone()
    }

    #[napi(getter)]
    pub fn get_enabled(&self) -> bool {
        self.track.enabled()
    }

    #[napi(setter)]
    pub fn set_enabled(&self, enabled: bool) {
        self.track.set_enabled(enabled);
    }

    #[napi(getter)]
    pub fn muted(&self) -> bool {
        false
    }

    #[napi(getter)]
    pub fn ready_state(&self) -> &'static str {
        if self.is_ended() {
            return "ended";
        }
        track_state(self.track.state())
    }

    #[napi(getter)]
    pub fn remote(&self) -> bool {
        matches!(self.shared.source.source, Source::Remote)
    }

    #[napi]
    pub fn get_settings(&self) -> TrackSettings {
        self.shared.source.settings.lock().clone()
    }

    /// Remote tracks can't be cloned: libwebrtc doesn't expose their source.
    #[napi(js_name = "clone")]
    pub fn clone_track(&self) -> Result<NSCMediaStreamTrack> {
        let source = &self.shared.source;
        let id = new_id();
        let track = match &source.feed {
            Feed::Remote => {
                return Err(crate::convert::dom_error("NotSupportedError", "remote tracks can't be cloned"));
            }
            Feed::Video(video) => MediaStreamTrack::Video(factory().create_video_track(&id, video.clone())),
            Feed::Audio(audio) => MediaStreamTrack::Audio(factory().create_audio_track(&id, audio.clone())),
            #[cfg(not(feature = "cpal-audio"))]
            Feed::DeviceAudio => MediaStreamTrack::Audio(factory().create_device_audio_track(&id)),
        };
        let stopped = self.shared.stopped.load(Ordering::SeqCst);
        track.set_enabled(self.track.enabled() && !stopped);
        let clone = Self::on_source(track, self.shared.label.clone(), source.clone(), stopped);
        if stopped {
            clone.shared.sink.close(None);
        }
        Ok(clone)
    }

    /// Doesn't fire `ended`, as in browsers.
    #[napi]
    pub fn stop(&self) {
        self.shared.stop_source();
        self.track.set_enabled(false);
        self.shared.sink.close(None);
    }
}

impl NSCMediaStreamTrack {
    pub(crate) fn is_live(&self) -> bool {
        !self.is_ended() && self.track.state() == RtcTrackState::Live
    }
}

#[napi(js_name = "NSCMediaStream")]
#[derive(Clone)]
pub struct NSCMediaStream {
    id: String,
    tracks: Arc<Mutex<Vec<NSCMediaStreamTrack>>>,
}

impl NSCMediaStream {
    pub(crate) fn local(tracks: Vec<NSCMediaStreamTrack>) -> Self {
        Self { id: new_id(), tracks: Arc::new(Mutex::new(tracks)) }
    }

    pub(crate) fn from_remote(stream: &MediaStream) -> Self {
        let mut tracks: Vec<NSCMediaStreamTrack> = Vec::new();
        for t in stream.audio_tracks() {
            tracks.push(NSCMediaStreamTrack::from_remote_track(MediaStreamTrack::Audio(t)));
        }
        for t in stream.video_tracks() {
            tracks.push(NSCMediaStreamTrack::from_remote_track(MediaStreamTrack::Video(t)));
        }
        Self { id: stream.id(), tracks: Arc::new(Mutex::new(tracks)) }
    }
}

#[napi]
impl NSCMediaStream {
    #[napi(constructor)]
    pub fn new(tracks: Option<Vec<&NSCMediaStreamTrack>>) -> Self {
        Self::local(tracks.unwrap_or_default().into_iter().cloned().collect())
    }

    #[napi(getter)]
    pub fn id(&self) -> String {
        self.id.clone()
    }

    #[napi(getter)]
    pub fn active(&self) -> bool {
        self.tracks.lock().iter().any(|t| t.is_live())
    }

    #[napi]
    pub fn get_tracks(&self) -> Vec<NSCMediaStreamTrack> {
        self.tracks.lock().clone()
    }

    #[napi]
    pub fn get_audio_tracks(&self) -> Vec<NSCMediaStreamTrack> {
        self.tracks.lock().iter().filter(|t| t.kind() == "audio").cloned().collect()
    }

    #[napi]
    pub fn get_video_tracks(&self) -> Vec<NSCMediaStreamTrack> {
        self.tracks.lock().iter().filter(|t| t.kind() == "video").cloned().collect()
    }

    #[napi]
    pub fn get_track_by_id(&self, id: String) -> Option<NSCMediaStreamTrack> {
        self.tracks.lock().iter().find(|t| t.id() == id).cloned()
    }

    #[napi]
    pub fn add_track(&self, track: &NSCMediaStreamTrack) {
        let mut tracks = self.tracks.lock();
        if !tracks.iter().any(|t| t.id() == track.id()) {
            tracks.push(track.clone());
        }
    }

    #[napi]
    pub fn remove_track(&self, track: &NSCMediaStreamTrack) {
        let id = track.id();
        self.tracks.lock().retain(|t| t.id() != id);
    }
}

pub(crate) fn capture_i420(
    source: &NativeVideoSource,
    width: u32,
    height: u32,
    planes: (&[u8], &[u8], &[u8]),
    strides: (u32, u32, u32),
    timestamp_us: i64,
) {
    let mut buffer = I420Buffer::new(width, height);
    let (dst_stride_y, dst_stride_u, dst_stride_v) = buffer.strides();
    let chroma_h = height.div_ceil(2);
    let chroma_w = width.div_ceil(2);
    {
        let (dy, du, dv) = buffer.data_mut();
        copy_plane(planes.0, strides.0, dy, dst_stride_y, width, height);
        copy_plane(planes.1, strides.1, du, dst_stride_u, chroma_w, chroma_h);
        copy_plane(planes.2, strides.2, dv, dst_stride_v, chroma_w, chroma_h);
    }
    let mut frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
    frame.timestamp_us = timestamp_us;
    source.capture_frame(&frame);
}

fn copy_plane(src: &[u8], src_stride: u32, dst: &mut [u8], dst_stride: u32, width: u32, rows: u32) {
    let (w, ss, ds) = (width as usize, src_stride as usize, dst_stride as usize);
    for row in 0..rows as usize {
        let s = &src[row * ss..row * ss + w];
        dst[row * ds..row * ds + w].copy_from_slice(s);
    }
}

pub(crate) fn monotonic_us() -> i64 {
    use std::time::Instant;
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as i64
}

#[napi(js_name = "NSCRTCVideoSource")]
pub struct NSCRTCVideoSource {
    source: NativeVideoSource,
    width: u32,
    height: u32,
    is_screencast: bool,
}

#[napi]
impl NSCRTCVideoSource {
    #[napi(constructor)]
    pub fn new(width: u32, height: u32, is_screencast: Option<bool>) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(type_error("width and height must be greater than 0"));
        }
        let is_screencast = is_screencast.unwrap_or(false);
        Ok(Self {
            source: crate::new_video_source(VideoResolution { width, height }, is_screencast),
            width,
            height,
            is_screencast,
        })
    }

    #[napi]
    pub fn create_track(&self, label: Option<String>) -> NSCMediaStreamTrack {
        let label = label.unwrap_or_else(|| "pushed-video".into());
        let track = factory().create_video_track(&new_id(), self.source.clone());
        NSCMediaStreamTrack::new(
            MediaStreamTrack::Video(track),
            label,
            Source::Pushed,
            Feed::Video(self.source.clone()),
            TrackSettings {
                width: Some(self.width),
                height: Some(self.height),
                aspect_ratio: Some(self.width as f64 / self.height as f64),
                display_surface: self.is_screencast.then(|| "monitor".into()),
                ..Default::default()
            },
        )
    }

    #[napi]
    pub fn push_rgba(&self, pixels: Uint8Array, width: u32, height: u32) -> Result<()> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || pixels.len() < expected {
            return Err(type_error(format!("expected {expected} RGBA bytes for {width}x{height}")));
        }
        let mut buffer = I420Buffer::new(width, height);
        let (sy, su, sv) = buffer.strides();
        {
            let (y, u, v) = buffer.data_mut();
            // libyuv "ABGR" is R,G,B,A in memory.
            yuv_helper::abgr_to_i420(&pixels, width * 4, y, sy, u, su, v, sv, width as i32, height as i32);
        }
        let mut frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
        frame.timestamp_us = monotonic_us();
        self.source.capture_frame(&frame);
        Ok(())
    }
}

/// Interleaved 16-bit PCM in any chunk size, re-framed to 10 ms.
#[napi(js_name = "NSCRTCAudioSource")]
pub struct NSCRTCAudioSource {
    source: libwebrtc::audio_source::native::NativeAudioSource,
    sample_rate: u32,
    channels: u32,
    pending: Mutex<Vec<i16>>,
}

#[napi]
impl NSCRTCAudioSource {
    #[napi(constructor)]
    pub fn new(sample_rate: u32, channels: u32) -> Result<Self> {
        if !(8000..=192_000).contains(&sample_rate) || !sample_rate.is_multiple_of(100) || !(1..=2).contains(&channels) {
            return Err(type_error("sampleRate must be 8000-192000 (a multiple of 100) and channels 1 or 2"));
        }
        let options = libwebrtc::audio_source::AudioSourceOptions {
            echo_cancellation: false,
            noise_suppression: false,
            auto_gain_control: false,
        };
        Ok(Self {
            source: libwebrtc::audio_source::native::NativeAudioSource::new(options, sample_rate, channels, 0),
            sample_rate,
            channels,
            pending: Mutex::new(Vec::new()),
        })
    }

    #[napi]
    pub fn create_track(&self, label: Option<String>) -> NSCMediaStreamTrack {
        let track = factory().create_audio_track(&new_id(), self.source.clone());
        NSCMediaStreamTrack::new(
            MediaStreamTrack::Audio(track),
            label.unwrap_or_else(|| "pushed-audio".into()),
            Source::Pushed,
            Feed::Audio(self.source.clone()),
            TrackSettings::default(),
        )
    }

    #[napi(getter)]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[napi(getter)]
    pub fn channel_count(&self) -> u32 {
        self.channels
    }

    #[napi]
    pub fn push_pcm(&self, samples: Int16Array) -> Result<()> {
        if !samples.len().is_multiple_of(self.channels as usize) {
            return Err(type_error("sample count must be a multiple of the channel count"));
        }
        let per_frame = (self.sample_rate / 100 * self.channels) as usize;
        let mut pending = self.pending.lock();
        pending.extend_from_slice(&samples);
        let mut offset = 0;
        while pending.len() - offset >= per_frame {
            let frame = libwebrtc::audio_frame::AudioFrame {
                data: std::borrow::Cow::Borrowed(&pending[offset..offset + per_frame]),
                sample_rate: self.sample_rate,
                num_channels: self.channels,
                samples_per_channel: self.sample_rate / 100,
            };
            futures::executor::block_on(self.source.capture_frame(&frame))
                .map_err(|e| Error::from_reason(e.message))?;
            offset += per_frame;
        }
        pending.drain(..offset);
        Ok(())
    }
}

pub(crate) fn camera_track(
    device_id: Option<&str>,
    constraints: nsc_capture::CaptureConstraints,
) -> std::result::Result<NSCMediaStreamTrack, nsc_capture::CaptureError> {
    let devices = nsc_capture::enumerate_cameras()?;
    let device = match device_id {
        Some(id) => devices.iter().find(|d| d.id == id).cloned().ok_or(nsc_capture::CaptureError::NotFound)?,
        None => devices.first().cloned().ok_or(nsc_capture::CaptureError::NotFound)?,
    };
    let width = constraints.width.unwrap_or(640);
    let height = constraints.height.unwrap_or(480);
    let source = crate::new_video_source(VideoResolution { width, height }, false);
    let feed = source.clone();
    // Set once the track exists.
    let ended_target: Arc<std::sync::OnceLock<std::sync::Weak<SourceShared>>> = Default::default();
    let on_ended = {
        let target = ended_target.clone();
        Box::new(move || {
            if let Some(shared) = target.get().and_then(|w| w.upgrade()) {
                shared.source_ended();
            }
        })
    };
    let session = nsc_capture::open_camera(
        Some(&device.id),
        constraints,
        Box::new(move |frame: nsc_capture::I420Frame| {
            let cw = frame.width.div_ceil(2);
            capture_i420(
                &feed,
                frame.width,
                frame.height,
                (&frame.y, &frame.u, &frame.v),
                (frame.width, cw, cw),
                frame.timestamp_us,
            );
        }),
        on_ended,
    )?;
    let format = session.format();
    let track = factory().create_video_track(&new_id(), source.clone());
    let track = NSCMediaStreamTrack::new(
        MediaStreamTrack::Video(track),
        device.label.clone(),
        Source::Camera(Mutex::new(Some(session))),
        Feed::Video(source),
        TrackSettings {
            device_id: Some(device.id.clone()),
            group_id: Some(device.group_id.clone()),
            width: Some(format.width),
            height: Some(format.height),
            frame_rate: Some(format.frame_rate),
            aspect_ratio: Some(format.width as f64 / format.height.max(1) as f64),
            facing_mode: device.facing_mode.clone(),
            display_surface: None,
        },
    );
    let _ = ended_target.set(Arc::downgrade(&track.shared.source));
    Ok(track)
}

#[cfg(feature = "cpal-audio")]
pub(crate) fn microphone_track(device_id: Option<&str>) -> Result<NSCMediaStreamTrack> {
    let (source, capture, label) = crate::audio_io::open_microphone(device_id)
        .map_err(|e| Error::new(Status::GenericFailure, e))?;
    let track = factory().create_audio_track(&new_id(), source.clone());
    Ok(NSCMediaStreamTrack::new(
        MediaStreamTrack::Audio(track),
        label,
        Source::CpalMicrophone(Mutex::new(Some(capture))),
        Feed::Audio(source),
        TrackSettings { device_id: device_id.map(str::to_owned), ..Default::default() },
    ))
}

#[cfg(not(feature = "cpal-audio"))]
pub(crate) fn microphone_track(device_id: Option<&str>) -> Result<NSCMediaStreamTrack> {
    let factory = factory();
    if !factory.is_platform_adm_active() && !factory.acquire_platform_adm() {
        return Err(crate::convert::dom_error("NotReadableError", "the audio device module could not be started"));
    }
    let mut selected = None;
    if let Some(id) = device_id {
        if !factory.set_recording_device_by_guid(id) {
            return Err(crate::convert::dom_error("NotFoundError", format!("no microphone with id '{id}'")));
        }
        selected = Some(id.to_string());
    }
    if MIC_USERS.fetch_add(1, Ordering::SeqCst) == 0 {
        factory.set_adm_recording_enabled(true);
    }
    let track = factory.create_device_audio_track(&new_id());
    let label = match &selected {
        Some(id) => (0..factory.recording_devices().max(0) as u16)
            .find(|i| factory.recording_device_guid(*i) == *id)
            .map(|i| factory.recording_device_name(i))
            .unwrap_or_else(|| "Microphone".into()),
        None => {
            if factory.recording_devices() > 0 {
                factory.recording_device_name(0)
            } else {
                "Microphone".into()
            }
        }
    };
    Ok(NSCMediaStreamTrack::new(
        MediaStreamTrack::Audio(track),
        label,
        Source::Microphone,
        Feed::DeviceAudio,
        TrackSettings { device_id: selected, ..Default::default() },
    ))
}

pub(crate) fn display_track(frame_rate: f64, include_cursor: bool) -> Result<NSCMediaStreamTrack> {
    use libwebrtc::desktop_capturer::{DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions};

    let frame_rate = if frame_rate > 0.0 { frame_rate.min(60.0) } else { 30.0 };
    // Probed here so failures reject getDisplayMedia.
    let mut options = DesktopCapturerOptions::new(DesktopCaptureSourceType::Screen);
    options.set_include_cursor(include_cursor);
    let probe = DesktopCapturer::new(options)
        .ok_or_else(|| crate::convert::dom_error("NotSupportedError", "screen capture is not available"))?;
    let screens = probe.get_source_list();
    let screen = screens.into_iter().next();
    drop(probe);

    let source = crate::new_video_source(VideoResolution { width: 1920, height: 1080 }, true);
    let track = factory().create_video_track(&new_id(), source.clone());
    let feed = Feed::Video(source.clone());
    let stop = Arc::new(AtomicBool::new(false));
    // Set once the track exists.
    let target: Arc<std::sync::OnceLock<std::sync::Weak<SourceShared>>> = Default::default();

    let thread = {
        let stop = stop.clone();
        let target = target.clone();
        std::thread::Builder::new()
            .name("nsc-webrtc-display".into())
            .spawn(move || {
                let mut options = DesktopCapturerOptions::new(DesktopCaptureSourceType::Screen);
                options.set_include_cursor(include_cursor);
                let Some(mut capturer) = DesktopCapturer::new(options) else { return };
                let feed = source;
                capturer.start_capture(screen, move |result| {
                    let Ok(frame) = result else { return };
                    let (w, h) = (frame.width().max(0) as u32, frame.height().max(0) as u32);
                    if w == 0 || h == 0 {
                        return;
                    }
                    if let Some(shared) = target.get().and_then(|w| w.upgrade()) {
                        let mut settings = shared.settings.lock();
                        if settings.width != Some(w) || settings.height != Some(h) {
                            settings.width = Some(w);
                            settings.height = Some(h);
                            settings.aspect_ratio = Some(w as f64 / h as f64);
                        }
                    }
                    let mut buffer = I420Buffer::new(w, h);
                    let (sy, su, sv) = buffer.strides();
                    {
                        let (y, u, v) = buffer.data_mut();
                        // Desktop frames are BGRA in memory (libyuv "ARGB").
                        yuv_helper::argb_to_i420(frame.data(), frame.stride(), y, sy, u, su, v, sv, w as i32, h as i32);
                    }
                    let mut vf = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
                    vf.timestamp_us = monotonic_us();
                    feed.capture_frame(&vf);
                });
                let interval = std::time::Duration::from_secs_f64(1.0 / frame_rate);
                while !stop.load(Ordering::SeqCst) {
                    let started = std::time::Instant::now();
                    capturer.capture_frame();
                    if let Some(rest) = interval.checked_sub(started.elapsed()) {
                        std::thread::sleep(rest);
                    }
                }
            })
            .map_err(|e| crate::convert::dom_error("NotReadableError", e))?
    };

    let track = NSCMediaStreamTrack::new(
        MediaStreamTrack::Video(track),
        "Screen".into(),
        Source::Display(Mutex::new(CaptureThread { stop, thread: Some(thread) })),
        feed,
        TrackSettings { frame_rate: Some(frame_rate), display_surface: Some("monitor".into()), ..Default::default() },
    );
    let _ = target.set(Arc::downgrade(&track.shared.source));
    Ok(track)
}
