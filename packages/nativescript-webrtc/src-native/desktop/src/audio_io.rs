//! Device audio through cpal instead of libwebrtc's platform ADM, which a UWP container can't use
//! (`IMMDeviceEnumerator`, msdmo, avrt). cpal opens WASAPI with `ActivateAudioInterfaceAsync`.
//! Without the platform ADM, webrtc-sys's playout pump keeps feeding remote audio sinks.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use futures::StreamExt;
use libwebrtc::audio_frame::AudioFrame;
use libwebrtc::audio_source::native::NativeAudioSource;
use libwebrtc::audio_source::AudioSourceOptions;
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::audio_track::RtcAudioTrack;
use libwebrtc::media_stream_track::RtcTrackState;
use parking_lot::Mutex;

/// Bounds latency when the output device drains slower than the network delivers.
const MAX_QUEUED_MS: usize = 200;

static RECEIVED_SAMPLES: AtomicU64 = AtomicU64::new(0);
static RENDERED_SAMPLES: AtomicU64 = AtomicU64::new(0);

#[napi(object)]
pub struct AudioDebugStats {
    pub output_open: bool,
    pub voices: u32,
    pub received_samples: f64,
    pub rendered_samples: f64,
}

#[napi(js_name = "nscAudioDebugStats")]
pub fn audio_debug_stats() -> AudioDebugStats {
    let mixer = MIXER.get().cloned().flatten();
    AudioDebugStats {
        output_open: mixer.is_some(),
        voices: mixer.map_or(0, |m| m.voices.lock().len() as u32),
        received_samples: RECEIVED_SAMPLES.load(Ordering::Relaxed) as f64,
        rendered_samples: RENDERED_SAMPLES.load(Ordering::Relaxed) as f64,
    }
}

struct Voice {
    samples: Mutex<VecDeque<f32>>,
    alive: AtomicBool,
}

struct Mixer {
    sample_rate: u32,
    channels: u16,
    voices: Mutex<Vec<Arc<Voice>>>,
}

impl Mixer {
    fn mix(&self, out: &mut [f32]) {
        RENDERED_SAMPLES.fetch_add(out.len() as u64, Ordering::Relaxed);
        out.fill(0.0);
        let mut voices = self.voices.lock();
        voices.retain(|voice| {
            let mut samples = voice.samples.lock();
            let n = out.len().min(samples.len());
            for (o, s) in out.iter_mut().zip(samples.drain(..n)) {
                *o += s;
            }
            voice.alive.load(Ordering::Relaxed) || !samples.is_empty()
        });
        for o in out.iter_mut() {
            *o = o.clamp(-1.0, 1.0);
        }
    }
}

fn write_output<T: SizedSample + FromSample<f32>>(mixer: &Mixer, scratch: &mut Vec<f32>, data: &mut [T]) {
    scratch.resize(data.len(), 0.0);
    mixer.mix(scratch);
    for (d, s) in data.iter_mut().zip(scratch.iter()) {
        *d = T::from_sample(*s);
    }
}

fn build_output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mixer>,
) -> Result<cpal::Stream, cpal::Error> {
    let mut scratch = Vec::new();
    device.build_output_stream::<T, _, _>(
        config,
        move |data, _| write_output(&mixer, &mut scratch, data),
        |e| log::warn!("webrtc audio output error: {e}"),
        None,
    )
}

/// cpal streams aren't `Send` everywhere, so a dedicated thread owns the output stream.
static MIXER: OnceLock<Option<Arc<Mixer>>> = OnceLock::new();

fn mixer() -> Option<Arc<Mixer>> {
    MIXER
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Option<Arc<Mixer>>>();
            let spawned = std::thread::Builder::new().name("nsc-webrtc-playout".into()).spawn(move || {
                let opened = (|| -> Result<(cpal::Stream, Arc<Mixer>), String> {
                    let host = cpal::default_host();
                    let device = host.default_output_device().ok_or("no audio output device")?;
                    let supported = device.default_output_config().map_err(|e| e.to_string())?;
                    let mut config = supported.config();
                    // NativeAudioStream produces at most stereo.
                    config.channels = config.channels.clamp(1, 2);
                    let mixer = Arc::new(Mixer { sample_rate: config.sample_rate, channels: config.channels, voices: Mutex::new(Vec::new()) });
                    let stream = match supported.sample_format() {
                        SampleFormat::F32 => build_output::<f32>(&device, config, mixer.clone()),
                        SampleFormat::I16 => build_output::<i16>(&device, config, mixer.clone()),
                        SampleFormat::I32 => build_output::<i32>(&device, config, mixer.clone()),
                        other => return Err(format!("unsupported output sample format {other:?}")),
                    }
                    .map_err(|e| e.to_string())?;
                    stream.play().map_err(|e| e.to_string())?;
                    Ok((stream, mixer))
                })();
                match opened {
                    Ok((_stream, mixer)) => {
                        let _ = tx.send(Some(mixer));
                        loop {
                            std::thread::park();
                        }
                    }
                    Err(e) => {
                        log::warn!("webrtc: remote audio will not play: {e}");
                        let _ = tx.send(None);
                    }
                }
            });
            match spawned {
                Ok(_) => rx.recv().ok().flatten(),
                Err(_) => None,
            }
        })
        .clone()
}

pub(crate) fn play_remote(track: RtcAudioTrack) {
    let Some(mixer) = mixer() else { return };
    let voice = Arc::new(Voice { samples: Mutex::new(VecDeque::new()), alive: AtomicBool::new(true) });
    mixer.voices.lock().push(voice.clone());
    let max_queued = mixer.sample_rate as usize * mixer.channels as usize * MAX_QUEUED_MS / 1000;
    let spawned = std::thread::Builder::new().name("nsc-webrtc-remote-audio".into()).spawn(move || {
        let mut stream = NativeAudioStream::new(track.clone(), mixer.sample_rate as i32, mixer.channels as i32);
        crate::runtime().block_on(async {
            loop {
                match tokio::time::timeout(Duration::from_millis(250), stream.next()).await {
                    Ok(Some(frame)) => {
                        if !track.enabled() || frame.num_channels != mixer.channels as u32 {
                            continue;
                        }
                        RECEIVED_SAMPLES.fetch_add(frame.data.len() as u64, Ordering::Relaxed);
                        let mut samples = voice.samples.lock();
                        samples.extend(frame.data.iter().map(|s| *s as f32 / 32768.0));
                        if samples.len() > max_queued {
                            let excess = samples.len() - max_queued;
                            samples.drain(..excess);
                        }
                    }
                    Ok(None) => break,
                    Err(_) => {}
                }
                if track.state() == RtcTrackState::Ended {
                    break;
                }
            }
        });
        stream.close();
        voice.alive.store(false, Ordering::Relaxed);
    });
    if spawned.is_err() {
        log::warn!("webrtc: could not start remote audio playback thread");
    }
}

pub(crate) struct MicCapture {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MicCapture {
    pub(crate) fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

impl Drop for MicCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

/// `NativeAudioSource` without a queue needs exactly 10 ms frames.
struct MicFeed {
    source: NativeAudioSource,
    sample_rate: u32,
    channels: usize,
    pending: Vec<i16>,
}

impl MicFeed {
    fn push<T: SizedSample>(&mut self, data: &[T])
    where
        f32: FromSample<T>,
    {
        let per_frame = (self.sample_rate / 100) as usize;
        for chunk in data.chunks(self.channels) {
            let sum: f32 = chunk.iter().map(|s| f32::from_sample(*s)).sum();
            let mono = (sum / chunk.len() as f32).clamp(-1.0, 1.0);
            self.pending.push((mono * 32767.0) as i16);
            if self.pending.len() == per_frame {
                let frame = AudioFrame {
                    data: Cow::Borrowed(&self.pending[..]),
                    sample_rate: self.sample_rate,
                    num_channels: 1,
                    samples_per_channel: per_frame as u32,
                };
                let _ = futures::executor::block_on(self.source.capture_frame(&frame));
                self.pending.clear();
            }
        }
    }
}

fn build_input<T: SizedSample>(device: &cpal::Device, config: cpal::StreamConfig, mut feed: MicFeed) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    device.build_input_stream::<T, _, _>(
        config,
        move |data, _| feed.push(data),
        |e| log::warn!("webrtc audio input error: {e}"),
        None,
    )
}

fn find_input(host: &cpal::Host, device_id: Option<&str>) -> Option<cpal::Device> {
    match device_id {
        None | Some("") | Some("default") => host.default_input_device(),
        Some(id) => host.input_devices().ok()?.find(|d| d.id().ok().is_some_and(|d| d.to_string() == id)),
    }
}

pub(crate) fn open_microphone(device_id: Option<&str>) -> Result<(NativeAudioSource, MicCapture, String), String> {
    let device_id = device_id.map(str::to_owned);
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let (tx, rx) = mpsc::channel::<Result<(NativeAudioSource, String), String>>();
    let thread = std::thread::Builder::new()
        .name("nsc-webrtc-mic".into())
        .spawn(move || {
            let opened = (|| -> Result<(cpal::Stream, NativeAudioSource, String), String> {
                let host = cpal::default_host();
                let device = find_input(&host, device_id.as_deref()).ok_or_else(|| match &device_id {
                    Some(id) => format!("NotFoundError: no microphone with id '{id}'"),
                    None => "NotFoundError: no microphone".to_string(),
                })?;
                let label = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Microphone".into());
                let supported = device.default_input_config().map_err(|e| format!("NotReadableError: {e}"))?;
                let config = supported.config();
                let options = AudioSourceOptions { echo_cancellation: true, noise_suppression: true, auto_gain_control: true };
                let source = NativeAudioSource::new(options, config.sample_rate, 1, 0);
                let feed = MicFeed {
                    source: source.clone(),
                    sample_rate: config.sample_rate,
                    channels: config.channels.max(1) as usize,
                    pending: Vec::with_capacity(config.sample_rate as usize / 100),
                };
                let stream = match supported.sample_format() {
                    SampleFormat::F32 => build_input::<f32>(&device, config, feed),
                    SampleFormat::I16 => build_input::<i16>(&device, config, feed),
                    SampleFormat::I32 => build_input::<i32>(&device, config, feed),
                    other => return Err(format!("NotReadableError: unsupported input sample format {other:?}")),
                }
                // Missing microphone capability/consent fails here.
                .map_err(|e| format!("NotReadableError: {e}"))?;
                stream.play().map_err(|e| format!("NotReadableError: {e}"))?;
                Ok((stream, source, label))
            })();
            match opened {
                Ok((stream, source, label)) => {
                    let _ = tx.send(Ok((source, label)));
                    while !thread_stop.load(Ordering::SeqCst) {
                        std::thread::park_timeout(Duration::from_millis(200));
                    }
                    drop(stream);
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                }
            }
        })
        .map_err(|e| format!("NotReadableError: {e}"))?;
    match rx.recv() {
        Ok(Ok((source, label))) => Ok((source, MicCapture { stop, thread: Some(thread) }, label)),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            let _ = thread.join();
            Err("NotReadableError: microphone thread exited during setup".into())
        }
    }
}

/// `(kind, id, label)`
pub(crate) fn devices() -> Vec<(&'static str, String, String)> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    let mut add = |kind: &'static str, devices: Option<Vec<cpal::Device>>| {
        for device in devices.unwrap_or_default() {
            let Ok(id) = device.id() else { continue };
            let label = device.description().map(|d| d.name().to_string()).unwrap_or_default();
            out.push((kind, id.to_string(), label));
        }
    };
    add("audioinput", host.input_devices().ok().map(|d| d.collect()));
    add("audiooutput", host.output_devices().ok().map(|d| d.collect()));
    out
}
