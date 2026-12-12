use std::sync::Arc;

use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::peer_connection::{AnswerOptions, IceGatheringState, OfferOptions, PeerConnection};
use libwebrtc::peer_connection_factory::{ContinualGatheringPolicy, IceServer, IceTransportsType, RtcConfiguration};
use libwebrtc::rtp_transceiver::RtpTransceiverInit;
use libwebrtc::session_description::SessionDescription;
use libwebrtc::MediaType;
use napi::bindgen_prelude::*;
use parking_lot::Mutex;

use crate::convert::*;
use crate::data_channel::{DataChannelInitJs, NSCRTCDataChannel};
use crate::events::{EventSink, EventValue, JsEvent};
use crate::factory;
use crate::media::{NSCMediaStream, NSCMediaStreamTrack};
use crate::rtp::{NSCRTCRtpReceiver, NSCRTCRtpSender, NSCRTCRtpTransceiver};

#[napi(object)]
pub struct IceServerJs {
    pub urls: Either<String, Vec<String>>,
    pub username: Option<String>,
    pub credential: Option<String>,
}

#[napi(object)]
#[derive(Default)]
pub struct RtcConfigurationJs {
    pub ice_servers: Option<Vec<IceServerJs>>,
    pub ice_transport_policy: Option<String>,
    pub continual_gathering: Option<bool>,
}

#[napi(object)]
pub struct SessionDescriptionJs {
    #[napi(ts_type = "'offer' | 'pranswer' | 'answer' | 'rollback'")]
    pub r#type: String,
    pub sdp: String,
}

#[napi(object)]
pub struct IceCandidateJs {
    pub candidate: String,
    pub sdp_mid: Option<String>,
    pub sdp_m_line_index: Option<i32>,
}

#[napi(object)]
#[derive(Default)]
pub struct OfferOptionsJs {
    pub ice_restart: Option<bool>,
    pub offer_to_receive_audio: Option<bool>,
    pub offer_to_receive_video: Option<bool>,
}

#[napi(object)]
#[derive(Default)]
pub struct TransceiverInitJs {
    pub direction: Option<String>,
    pub stream_ids: Option<Vec<String>>,
}

fn description_to_js(desc: &SessionDescription) -> SessionDescriptionJs {
    SessionDescriptionJs { r#type: desc.sdp_type().to_string(), sdp: desc.to_string() }
}

fn description_from_js(desc: &SessionDescriptionJs) -> Result<SessionDescription> {
    let sdp_type = sdp_type_from_str(&desc.r#type)?;
    SessionDescription::parse(&desc.sdp, sdp_type).map_err(|e| dom_error("OperationError", e))
}

fn configuration(js: RtcConfigurationJs) -> Result<RtcConfiguration> {
    let mut config = RtcConfiguration::default();
    for server in js.ice_servers.unwrap_or_default() {
        let urls = match server.urls {
            Either::A(url) => vec![url],
            Either::B(urls) => urls,
        };
        if urls.is_empty() {
            return Err(dom_error("SyntaxError", "iceServers entry has no urls"));
        }
        config.ice_servers.push(IceServer {
            urls,
            username: server.username.unwrap_or_default(),
            password: server.credential.unwrap_or_default(),
        });
    }
    config.ice_transport_type = match js.ice_transport_policy.as_deref() {
        None | Some("all") => IceTransportsType::All,
        Some("relay") => IceTransportsType::Relay,
        Some(other) => return Err(type_error(format!("Invalid iceTransportPolicy '{other}'"))),
    };
    // Gathering continually re-gathers on every network change and keeps those ports open; on a
    // console that meant ~4x the sockets the socket server polls each wakeup. Browsers gather once.
    config.continual_gathering_policy = if js.continual_gathering == Some(true) {
        ContinualGatheringPolicy::GatherContinually
    } else {
        ContinualGatheringPolicy::GatherOnce
    };
    Ok(config)
}

struct Shared {
    sink: EventSink,
    /// libwebrtc only exposes *current* descriptions; W3C `localDescription` is pending ?? current.
    pending_local: Mutex<Option<SessionDescriptionJs>>,
    pending_remote: Mutex<Option<SessionDescriptionJs>>,
}

#[napi(js_name = "NSCRTCPeerConnection")]
pub struct NSCRTCPeerConnection {
    inner: PeerConnection,
    shared: Arc<Shared>,
}

#[napi]
impl NSCRTCPeerConnection {
    #[napi(constructor)]
    pub fn new(config: Option<RtcConfigurationJs>) -> Result<Self> {
        let inner = factory()
            .create_peer_connection(configuration(config.unwrap_or_default())?)
            .map_err(|e| dom_error("InvalidAccessError", e))?;
        let shared = Arc::new(Shared {
            sink: EventSink::default(),
            pending_local: Mutex::new(None),
            pending_remote: Mutex::new(None),
        });

        let s = shared.clone();
        inner.on_connection_state_change(Some(Box::new(move |state| {
            s.sink.emit(JsEvent::new("connectionstatechange").with("state", EventValue::Str(peer_connection_state(state).into())));
        })));
        let s = shared.clone();
        inner.on_ice_connection_state_change(Some(Box::new(move |state| {
            s.sink.emit(JsEvent::new("iceconnectionstatechange").with("state", EventValue::Str(ice_connection_state(state).into())));
        })));
        let s = shared.clone();
        inner.on_ice_gathering_state_change(Some(Box::new(move |state| {
            s.sink.emit(JsEvent::new("icegatheringstatechange").with("state", EventValue::Str(ice_gathering_state(state).into())));
            if state == IceGatheringState::Complete {
                s.sink.emit(JsEvent::new("icecandidate").with("candidate", EventValue::Null));
            }
        })));
        let s = shared.clone();
        inner.on_signaling_state_change(Some(Box::new(move |state| {
            s.sink.emit(JsEvent::new("signalingstatechange").with("state", EventValue::Str(signaling_state(state).into())));
        })));
        let s = shared.clone();
        inner.on_negotiation_needed(Some(Box::new(move |_| {
            s.sink.emit(JsEvent::new("negotiationneeded"));
        })));
        let s = shared.clone();
        inner.on_ice_candidate(Some(Box::new(move |candidate| {
            s.sink.emit(
                JsEvent::new("icecandidate")
                    .with("candidate", EventValue::Str(candidate.candidate()))
                    .with("sdpMid", EventValue::Str(candidate.sdp_mid()))
                    .with("sdpMLineIndex", EventValue::Num(candidate.sdp_mline_index() as f64)),
            );
        })));
        let s = shared.clone();
        inner.on_ice_candidate_error(Some(Box::new(move |e| {
            s.sink.emit(
                JsEvent::new("icecandidateerror")
                    .with("address", EventValue::Str(e.address))
                    .with("port", EventValue::Num(e.port as f64))
                    .with("url", EventValue::Str(e.url))
                    .with("errorCode", EventValue::Num(e.error_code as f64))
                    .with("errorText", EventValue::Str(e.error_text)),
            );
        })));
        let s = shared.clone();
        inner.on_data_channel(Some(Box::new(move |channel| {
            s.sink.emit(JsEvent::new("datachannel").with("channel", EventValue::DataChannel(NSCRTCDataChannel::wrap(channel))));
        })));
        let s = shared.clone();
        inner.on_track(Some(Box::new(move |event| {
            #[cfg(feature = "cpal-audio")]
            if let libwebrtc::media_stream_track::MediaStreamTrack::Audio(audio) = &event.track {
                crate::audio_io::play_remote(audio.clone());
            }
            s.sink.emit(
                JsEvent::new("track")
                    .with("track", EventValue::Track(NSCMediaStreamTrack::from_remote_track(event.track)))
                    .with("streams", EventValue::Streams(event.streams.iter().map(NSCMediaStream::from_remote).collect()))
                    .with("receiver", EventValue::Receiver(NSCRTCRtpReceiver { inner: event.receiver }))
                    .with("transceiver", EventValue::Transceiver(NSCRTCRtpTransceiver { inner: event.transceiver })),
            );
        })));

        Ok(Self { inner, shared })
    }

    #[napi]
    pub fn set_event_handler(&self, handler: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        self.shared.sink.set(handler)
    }

    #[napi]
    pub fn set_configuration(&self, config: RtcConfigurationJs) -> Result<()> {
        self.inner.set_configuration(configuration(config)?).map_err(|e| dom_error("InvalidModificationError", e))
    }

    #[napi(ts_return_type = "Promise<SessionDescriptionJs>")]
    pub fn create_offer<'env>(&self, env: &'env Env, options: Option<OfferOptionsJs>) -> Result<PromiseRaw<'env, SessionDescriptionJs>> {
        let options = options.unwrap_or_default();
        let native = OfferOptions {
            ice_restart: options.ice_restart.unwrap_or(false),
            offer_to_receive_audio: options.offer_to_receive_audio,
            offer_to_receive_video: options.offer_to_receive_video,
        };
        let pc = self.inner.clone();
        env.spawn_future(async move {
            let desc = pc.create_offer(native).await.map_err(|e| dom_error("OperationError", e))?;
            Ok(description_to_js(&desc))
        })
    }

    #[napi(ts_return_type = "Promise<SessionDescriptionJs>")]
    pub fn create_answer<'env>(&self, env: &'env Env) -> Result<PromiseRaw<'env, SessionDescriptionJs>> {
        let pc = self.inner.clone();
        env.spawn_future(async move {
            let desc = pc.create_answer(AnswerOptions::default()).await.map_err(|e| dom_error("OperationError", e))?;
            Ok(description_to_js(&desc))
        })
    }

    #[napi(ts_return_type = "Promise<void>")]
    pub fn set_local_description<'env>(&self, env: &'env Env, description: SessionDescriptionJs) -> Result<PromiseRaw<'env, ()>> {
        let pc = self.inner.clone();
        let shared = self.shared.clone();
        // Parsed inside the future so failures reject rather than throw.
        env.spawn_future(async move {
            let native = description_from_js(&description)?;
            pc.set_local_description(native).await.map_err(|e| dom_error("InvalidStateError", e))?;
            *shared.pending_local.lock() = (description.r#type != "rollback").then_some(description);
            Ok(())
        })
    }

    #[napi(ts_return_type = "Promise<void>")]
    pub fn set_remote_description<'env>(&self, env: &'env Env, description: SessionDescriptionJs) -> Result<PromiseRaw<'env, ()>> {
        let pc = self.inner.clone();
        let shared = self.shared.clone();
        env.spawn_future(async move {
            let native = description_from_js(&description)?;
            pc.set_remote_description(native).await.map_err(|e| dom_error("InvalidStateError", e))?;
            *shared.pending_remote.lock() = (description.r#type != "rollback").then_some(description);
            Ok(())
        })
    }

    #[napi(ts_return_type = "Promise<void>")]
    pub fn add_ice_candidate<'env>(&self, env: &'env Env, candidate: Option<IceCandidateJs>) -> Result<PromiseRaw<'env, ()>> {
        let pc = self.inner.clone();
        env.spawn_future(async move {
            // Empty = end of candidates.
            let parsed = match candidate {
                Some(c) if !c.candidate.is_empty() => Some(
                    IceCandidate::parse(c.sdp_mid.as_deref().unwrap_or(""), c.sdp_m_line_index.unwrap_or(0), &c.candidate)
                        .map_err(|e| dom_error("OperationError", e))?,
                ),
                _ => None,
            };
            if let Some(candidate) = parsed {
                pc.add_ice_candidate(candidate).await.map_err(|e| dom_error("OperationError", e))?;
            }
            Ok(())
        })
    }

    #[napi(getter)]
    pub fn local_description(&self) -> Option<SessionDescriptionJs> {
        match self.inner.current_local_description() {
            Some(desc) if self.inner.signaling_state() == libwebrtc::peer_connection::SignalingState::Stable => {
                Some(description_to_js(&desc))
            }
            current => self
                .shared
                .pending_local
                .lock()
                .as_ref()
                .map(|d| SessionDescriptionJs { r#type: d.r#type.clone(), sdp: d.sdp.clone() })
                .or_else(|| current.as_ref().map(description_to_js)),
        }
    }

    #[napi(getter)]
    pub fn remote_description(&self) -> Option<SessionDescriptionJs> {
        match self.inner.current_remote_description() {
            Some(desc) if self.inner.signaling_state() == libwebrtc::peer_connection::SignalingState::Stable => {
                Some(description_to_js(&desc))
            }
            current => self
                .shared
                .pending_remote
                .lock()
                .as_ref()
                .map(|d| SessionDescriptionJs { r#type: d.r#type.clone(), sdp: d.sdp.clone() })
                .or_else(|| current.as_ref().map(description_to_js)),
        }
    }

    #[napi(getter)]
    pub fn connection_state(&self) -> &'static str {
        peer_connection_state(self.inner.connection_state())
    }

    #[napi(getter)]
    pub fn ice_connection_state(&self) -> &'static str {
        ice_connection_state(self.inner.ice_connection_state())
    }

    #[napi(getter)]
    pub fn ice_gathering_state(&self) -> &'static str {
        ice_gathering_state(self.inner.ice_gathering_state())
    }

    #[napi(getter)]
    pub fn signaling_state(&self) -> &'static str {
        signaling_state(self.inner.signaling_state())
    }

    #[napi]
    pub fn create_data_channel(&self, label: String, init: Option<DataChannelInitJs>) -> Result<NSCRTCDataChannel> {
        let channel = self
            .inner
            .create_data_channel(&label, init.unwrap_or_default().into())
            .map_err(|e| dom_error("OperationError", e))?;
        Ok(NSCRTCDataChannel::wrap(channel))
    }

    #[napi]
    pub fn add_track(&self, track: &NSCMediaStreamTrack, stream_ids: Option<Vec<String>>) -> Result<NSCRTCRtpSender> {
        let sender = self
            .inner
            .add_track(track.track.clone(), &stream_ids.unwrap_or_default())
            .map_err(|e| dom_error("InvalidAccessError", e))?;
        Ok(NSCRTCRtpSender { inner: sender })
    }

    #[napi]
    pub fn remove_track(&self, sender: &NSCRTCRtpSender) -> Result<()> {
        self.inner.remove_track(sender.inner.clone()).map_err(|e| dom_error("InvalidAccessError", e))
    }

    #[napi]
    pub fn add_transceiver(
        &self,
        track_or_kind: Either<&NSCMediaStreamTrack, String>,
        init: Option<TransceiverInitJs>,
    ) -> Result<NSCRTCRtpTransceiver> {
        let init = init.unwrap_or_default();
        let native = RtpTransceiverInit {
            direction: direction_from_str(init.direction.as_deref().unwrap_or("sendrecv"))?,
            stream_ids: init.stream_ids.unwrap_or_default(),
            send_encodings: Vec::new(),
        };
        let transceiver = match track_or_kind {
            Either::A(track) => self.inner.add_transceiver(track.track.clone(), native),
            Either::B(kind) => {
                let media = match kind.as_str() {
                    "audio" => MediaType::Audio,
                    "video" => MediaType::Video,
                    other => return Err(type_error(format!("Invalid media kind '{other}'"))),
                };
                self.inner.add_transceiver_for_media(media, native)
            }
        }
        .map_err(|e| dom_error("InvalidAccessError", e))?;
        Ok(NSCRTCRtpTransceiver { inner: transceiver })
    }

    #[napi]
    pub fn get_senders(&self) -> Vec<NSCRTCRtpSender> {
        self.inner.senders().into_iter().map(|inner| NSCRTCRtpSender { inner }).collect()
    }

    #[napi]
    pub fn get_receivers(&self) -> Vec<NSCRTCRtpReceiver> {
        self.inner.receivers().into_iter().map(|inner| NSCRTCRtpReceiver { inner }).collect()
    }

    #[napi]
    pub fn get_transceivers(&self) -> Vec<NSCRTCRtpTransceiver> {
        self.inner.transceivers().into_iter().map(|inner| NSCRTCRtpTransceiver { inner }).collect()
    }

    #[napi(ts_return_type = "Promise<Array<Record<string, any>>>")]
    pub fn get_stats<'env>(&self, env: &'env Env) -> Result<PromiseRaw<'env, Vec<serde_json::Value>>> {
        let pc = self.inner.clone();
        env.spawn_future(async move {
            let reports = pc.get_stats().await.map_err(|e| dom_error("OperationError", e))?;
            Ok(crate::stats::entries(reports))
        })
    }

    #[napi]
    pub fn restart_ice(&self) {
        self.inner.restart_ice();
    }

    #[napi]
    pub fn close(&self) {
        self.inner.close();
        self.shared.sink.close(Some(JsEvent::new("connectionstatechange").with("state", EventValue::Str("closed".into()))));
    }
}

impl Drop for NSCRTCPeerConnection {
    fn drop(&mut self) {
        // Breaks the cycle through libwebrtc's callbacks.
        self.inner.on_connection_state_change(None);
        self.inner.on_ice_connection_state_change(None);
        self.inner.on_ice_gathering_state_change(None);
        self.inner.on_signaling_state_change(None);
        self.inner.on_negotiation_needed(None);
        self.inner.on_ice_candidate(None);
        self.inner.on_ice_candidate_error(None);
        self.inner.on_data_channel(None);
        self.inner.on_track(None);
        self.inner.close();
    }
}
