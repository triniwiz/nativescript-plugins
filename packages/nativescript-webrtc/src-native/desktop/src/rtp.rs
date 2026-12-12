use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::rtp_parameters::{Priority, RtpCapabilities, RtpCodecCapability, RtpEncodingParameters, RtpParameters};
use libwebrtc::rtp_transceiver::RtpTransceiverDirection;
use libwebrtc::MediaType;
use libwebrtc::rtp_receiver::RtpReceiver;
use libwebrtc::rtp_sender::RtpSender;
use libwebrtc::rtp_transceiver::RtpTransceiver;
use napi::bindgen_prelude::*;

use crate::convert::{direction_to_str, dom_error};
use crate::factory;
use crate::media::{NSCMediaStream, NSCMediaStreamTrack};

#[napi(object)]
pub struct RtpCodecParametersJs {
    pub payload_type: u32,
    pub mime_type: String,
    pub clock_rate: Option<f64>,
    pub channels: Option<u32>,
}

#[napi(object)]
pub struct RtpEncodingParametersJs {
    pub rid: Option<String>,
    pub active: Option<bool>,
    pub max_bitrate: Option<f64>,
    pub max_framerate: Option<f64>,
    pub scale_resolution_down_by: Option<f64>,
    pub priority: Option<String>,
    pub scalability_mode: Option<String>,
}

#[napi(object)]
pub struct RtpParametersJs {
    pub codecs: Vec<RtpCodecParametersJs>,
    pub encodings: Vec<RtpEncodingParametersJs>,
    pub rtcp_cname: String,
    pub rtcp_reduced_size: bool,
}

#[napi(object)]
pub struct RtpCodecCapabilityJs {
    pub mime_type: String,
    pub clock_rate: u32,
    pub channels: Option<u32>,
    pub sdp_fmtp_line: Option<String>,
}

#[napi(object)]
pub struct RtpHeaderExtensionCapabilityJs {
    pub uri: String,
}

#[napi(object)]
pub struct RtpCapabilitiesJs {
    pub codecs: Vec<RtpCodecCapabilityJs>,
    pub header_extensions: Vec<RtpHeaderExtensionCapabilityJs>,
}

fn media_type(kind: &str) -> Option<MediaType> {
    match kind {
        "audio" => Some(MediaType::Audio),
        "video" => Some(MediaType::Video),
        _ => None,
    }
}

fn capabilities_to_js(c: RtpCapabilities) -> RtpCapabilitiesJs {
    RtpCapabilitiesJs {
        codecs: c
            .codecs
            .into_iter()
            .map(|c| RtpCodecCapabilityJs {
                mime_type: c.mime_type,
                clock_rate: c.clock_rate.unwrap_or_default() as u32,
                channels: c.channels.map(u32::from),
                sdp_fmtp_line: c.sdp_fmtp_line,
            })
            .collect(),
        header_extensions: c
            .header_extensions
            .into_iter()
            .filter(|h| h.direction != RtpTransceiverDirection::Stopped)
            .map(|h| RtpHeaderExtensionCapabilityJs { uri: h.uri })
            .collect(),
    }
}

/// The spec's codec dictionary match.
fn codec_matches(native: &RtpCodecCapability, js: &RtpCodecCapabilityJs) -> bool {
    native.mime_type.eq_ignore_ascii_case(&js.mime_type)
        && native.clock_rate == Some(js.clock_rate as u64)
        && native.channels.map(u32::from) == js.channels
        && native.sdp_fmtp_line == js.sdp_fmtp_line
}

fn priority_to_str(p: Priority) -> &'static str {
    match p {
        Priority::VeryLow => "very-low",
        Priority::Low => "low",
        Priority::Medium => "medium",
        Priority::High => "high",
    }
}

fn priority_from_str(s: &str) -> Option<Priority> {
    Some(match s {
        "very-low" => Priority::VeryLow,
        "low" => Priority::Low,
        "medium" => Priority::Medium,
        "high" => Priority::High,
        _ => return None,
    })
}

fn encoding_to_js(e: &RtpEncodingParameters) -> RtpEncodingParametersJs {
    RtpEncodingParametersJs {
        rid: (!e.rid.is_empty()).then(|| e.rid.clone()),
        active: Some(e.active),
        max_bitrate: e.max_bitrate.map(|v| v as f64),
        max_framerate: e.max_framerate,
        scale_resolution_down_by: e.scale_resolution_down_by,
        priority: Some(priority_to_str(e.priority).into()),
        scalability_mode: e.scalability_mode.clone(),
    }
}

fn parameters_to_js(p: &RtpParameters) -> RtpParametersJs {
    RtpParametersJs {
        codecs: p
            .codecs
            .iter()
            .map(|c| RtpCodecParametersJs {
                payload_type: c.payload_type as u32,
                mime_type: c.mime_type.clone(),
                clock_rate: c.clock_rate.map(|v| v as f64),
                channels: c.channels.map(|v| v as u32),
            })
            .collect(),
        encodings: p.encodings.iter().map(encoding_to_js).collect(),
        rtcp_cname: p.rtcp.cname.clone(),
        rtcp_reduced_size: p.rtcp.reduced_size,
    }
}

#[napi(js_name = "NSCRTCRtpSender")]
#[derive(Clone)]
pub struct NSCRTCRtpSender {
    pub(crate) inner: RtpSender,
}

#[napi]
impl NSCRTCRtpSender {
    #[napi(getter)]
    pub fn track(&self) -> Option<NSCMediaStreamTrack> {
        self.inner.track().map(NSCMediaStreamTrack::lookup)
    }

    #[napi]
    pub fn replace_track(&self, track: Option<&NSCMediaStreamTrack>) -> Result<()> {
        self.inner.set_track(track.map(|t| t.track.clone())).map_err(|e| dom_error("InvalidModificationError", e))
    }

    #[napi]
    pub fn get_parameters(&self) -> RtpParametersJs {
        parameters_to_js(&self.inner.parameters())
    }

    #[napi]
    pub fn get_capabilities(kind: String) -> Option<RtpCapabilitiesJs> {
        Some(capabilities_to_js(factory().get_rtp_sender_capabilities(media_type(&kind)?)))
    }

    #[napi(ts_return_type = "Promise<Array<Record<string, any>>>")]
    pub fn get_stats<'env>(&self, env: &'env Env) -> Result<PromiseRaw<'env, Vec<serde_json::Value>>> {
        let sender = self.inner.clone();
        env.spawn_future(async move {
            let reports = sender.get_stats().await.map_err(|e| dom_error("OperationError", e))?;
            Ok(crate::stats::entries(reports))
        })
    }

    /// Encodings are matched by index.
    #[napi]
    pub fn set_parameters(&self, parameters: RtpParametersJs) -> Result<()> {
        let mut native = self.inner.parameters();
        if parameters.encodings.len() != native.encodings.len() {
            return Err(dom_error("InvalidModificationError", "the number of encodings can't change"));
        }
        for (dst, src) in native.encodings.iter_mut().zip(parameters.encodings) {
            if let Some(v) = src.active {
                dst.active = v;
            }
            dst.max_bitrate = src.max_bitrate.map(|v| v.max(0.0) as u64);
            dst.max_framerate = src.max_framerate;
            dst.scale_resolution_down_by = src.scale_resolution_down_by;
            if let Some(p) = src.priority.as_deref().and_then(priority_from_str) {
                dst.priority = p;
            }
            if src.scalability_mode.is_some() {
                dst.scalability_mode = src.scalability_mode;
            }
        }
        self.inner.set_parameters(native).map_err(|e| dom_error("InvalidModificationError", e))
    }
}

#[napi(js_name = "NSCRTCRtpReceiver")]
#[derive(Clone)]
pub struct NSCRTCRtpReceiver {
    pub(crate) inner: RtpReceiver,
}

#[napi]
impl NSCRTCRtpReceiver {
    #[napi(getter)]
    pub fn track(&self) -> Option<NSCMediaStreamTrack> {
        self.inner.track().map(NSCMediaStreamTrack::from_remote_track)
    }

    #[napi(getter)]
    pub fn stream_ids(&self) -> Vec<String> {
        self.inner.stream_ids()
    }

    #[napi]
    pub fn get_streams(&self) -> Vec<NSCMediaStream> {
        self.inner.streams().iter().map(NSCMediaStream::from_remote).collect()
    }

    #[napi]
    pub fn get_parameters(&self) -> RtpParametersJs {
        parameters_to_js(&self.inner.parameters())
    }

    #[napi]
    pub fn get_capabilities(kind: String) -> Option<RtpCapabilitiesJs> {
        Some(capabilities_to_js(factory().get_rtp_receiver_capabilities(media_type(&kind)?)))
    }

    #[napi(ts_return_type = "Promise<Array<Record<string, any>>>")]
    pub fn get_stats<'env>(&self, env: &'env Env) -> Result<PromiseRaw<'env, Vec<serde_json::Value>>> {
        let receiver = self.inner.clone();
        env.spawn_future(async move {
            let reports = receiver.get_stats().await.map_err(|e| dom_error("OperationError", e))?;
            Ok(crate::stats::entries(reports))
        })
    }
}

#[napi(js_name = "NSCRTCRtpTransceiver")]
#[derive(Clone)]
pub struct NSCRTCRtpTransceiver {
    pub(crate) inner: RtpTransceiver,
}

#[napi]
impl NSCRTCRtpTransceiver {
    #[napi(getter)]
    pub fn mid(&self) -> Option<String> {
        self.inner.mid()
    }

    #[napi(getter)]
    pub fn direction(&self) -> &'static str {
        direction_to_str(self.inner.direction())
    }

    #[napi(getter)]
    pub fn current_direction(&self) -> Option<&'static str> {
        self.inner.current_direction().map(direction_to_str)
    }

    #[napi(getter)]
    pub fn stopped(&self) -> bool {
        self.inner.direction() == libwebrtc::rtp_transceiver::RtpTransceiverDirection::Stopped
    }

    #[napi(getter)]
    pub fn sender(&self) -> NSCRTCRtpSender {
        NSCRTCRtpSender { inner: self.inner.sender() }
    }

    #[napi(getter)]
    pub fn receiver(&self) -> NSCRTCRtpReceiver {
        NSCRTCRtpReceiver { inner: self.inner.receiver() }
    }

    #[napi]
    pub fn stop(&self) -> Result<()> {
        self.inner.stop().map_err(|e| dom_error("InvalidStateError", e))
    }

    /// Empty resets to the defaults.
    #[napi]
    pub fn set_codec_preferences(&self, codecs: Vec<RtpCodecCapabilityJs>) -> Result<()> {
        let kind = match self.inner.receiver().track() {
            Some(MediaStreamTrack::Audio(_)) => MediaType::Audio,
            Some(MediaStreamTrack::Video(_)) => MediaType::Video,
            None => return Err(dom_error("InvalidStateError", "the transceiver has no receiver track")),
        };
        let available = factory().get_rtp_receiver_capabilities(kind).codecs;
        let preferred = codecs
            .iter()
            .map(|codec| {
                available.iter().find(|c| codec_matches(c, codec)).cloned().ok_or_else(|| {
                    dom_error("InvalidModificationError", format!("{} is not a supported codec", codec.mime_type))
                })
            })
            .collect::<Result<Vec<_>>>()?;
        self.inner.set_codec_preferences(preferred).map_err(|e| dom_error("InvalidModificationError", e))
    }
}
