#[cfg(not(feature = "cpal-audio"))]
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use napi::bindgen_prelude::*;

use crate::convert::dom_error;
#[cfg(not(feature = "cpal-audio"))]
use crate::factory;
use crate::media::{camera_track, display_track, microphone_track, NSCMediaStream, NSCMediaStreamTrack};

#[napi(object)]
pub struct MediaDeviceInfoJs {
    pub device_id: String,
    pub group_id: String,
    #[napi(ts_type = "'audioinput' | 'audiooutput' | 'videoinput'")]
    pub kind: String,
    pub label: String,
}

/// Values are treated as ideal.
#[napi(object)]
#[derive(Default)]
pub struct TrackConstraintsJs {
    pub device_id: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub facing_mode: Option<String>,
}

#[napi(object)]
pub struct MediaStreamConstraintsJs {
    pub audio: Option<Either<bool, TrackConstraintsJs>>,
    pub video: Option<Either<bool, TrackConstraintsJs>>,
}

fn requested(value: Option<Either<bool, TrackConstraintsJs>>) -> Option<TrackConstraintsJs> {
    match value {
        None | Some(Either::A(false)) => None,
        Some(Either::A(true)) => Some(TrackConstraintsJs::default()),
        Some(Either::B(c)) => Some(c),
    }
}

fn capture_error(e: nsc_capture::CaptureError) -> Error {
    Error::new(Status::GenericFailure, e.to_string())
}

#[napi(js_name = "NSCMediaDevices")]
pub struct NSCMediaDevices;

#[napi]
impl NSCMediaDevices {
    #[napi]
    pub fn enumerate_devices() -> Result<Vec<MediaDeviceInfoJs>> {
        let mut devices = Vec::new();
        #[cfg(feature = "cpal-audio")]
        devices.extend(crate::audio_io::devices().into_iter().map(|(kind, id, label)| MediaDeviceInfoJs {
            device_id: id,
            group_id: String::new(),
            kind: kind.into(),
            label,
        }));
        #[cfg(not(feature = "cpal-audio"))]
        let factory = factory();
        #[cfg(not(feature = "cpal-audio"))]
        for i in 0..factory.recording_devices().max(0) as u16 {
            devices.push(MediaDeviceInfoJs {
                device_id: factory.recording_device_guid(i),
                group_id: String::new(),
                kind: "audioinput".into(),
                label: factory.recording_device_name(i),
            });
        }
        #[cfg(not(feature = "cpal-audio"))]
        for i in 0..factory.playout_devices().max(0) as u16 {
            devices.push(MediaDeviceInfoJs {
                device_id: factory.playout_device_guid(i),
                group_id: String::new(),
                kind: "audiooutput".into(),
                label: factory.playout_device_name(i),
            });
        }
        match nsc_capture::enumerate_cameras() {
            Ok(cameras) => devices.extend(cameras.into_iter().map(|c| MediaDeviceInfoJs {
                device_id: c.id,
                group_id: c.group_id,
                kind: "videoinput".into(),
                label: c.label,
            })),
            Err(nsc_capture::CaptureError::NotSupported) => {}
            Err(e) => return Err(capture_error(e)),
        }
        Ok(devices)
    }

    #[napi(ts_return_type = "Promise<NSCMediaStream>")]
    pub fn get_user_media<'env>(env: &'env Env, constraints: MediaStreamConstraintsJs) -> Result<PromiseRaw<'env, NSCMediaStream>> {
        let audio = requested(constraints.audio);
        let video = requested(constraints.video);
        if audio.is_none() && video.is_none() {
            return Err(Error::new(Status::InvalidArg, "TypeError: at least one of audio and video must be requested"));
        }
        env.spawn_future(async move {
            tokio::task::spawn_blocking(move || -> Result<NSCMediaStream> {
                let mut tracks: Vec<NSCMediaStreamTrack> = Vec::new();
                if let Some(c) = video {
                    let constraints = nsc_capture::CaptureConstraints {
                        width: c.width,
                        height: c.height,
                        frame_rate: c.frame_rate,
                    };
                    tracks.push(camera_track(c.device_id.as_deref(), constraints).map_err(capture_error)?);
                }
                if let Some(c) = audio {
                    match microphone_track(c.device_id.as_deref()) {
                        Ok(track) => tracks.push(track),
                        Err(e) => {
                            for t in &tracks {
                                t.stop();
                            }
                            return Err(e);
                        }
                    }
                }
                Ok(NSCMediaStream::local(tracks))
            })
            .await
            .map_err(|e| dom_error("AbortError", e))?
        })
    }

    /// Primary screen, video only.
    #[napi(ts_return_type = "Promise<NSCMediaStream>")]
    pub fn get_display_media<'env>(env: &'env Env, constraints: Option<MediaStreamConstraintsJs>) -> Result<PromiseRaw<'env, NSCMediaStream>> {
        let video = constraints.and_then(|c| requested(c.video)).unwrap_or_default();
        env.spawn_future(async move {
            tokio::task::spawn_blocking(move || -> Result<NSCMediaStream> {
                let track = display_track(video.frame_rate.unwrap_or(30.0), true)?;
                Ok(NSCMediaStream::local(vec![track]))
            })
            .await
            .map_err(|e| dom_error("AbortError", e))?
        })
    }
}
