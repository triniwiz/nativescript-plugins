use std::collections::HashMap;

use libwebrtc::data_channel::DataChannelState;
use libwebrtc::stats::{self, dictionaries as d, RtcStats};
use serde_json::{Map, Number, Value};

trait Member {
    fn member(self) -> Option<Value>;
}

impl Member for String {
    fn member(self) -> Option<Value> {
        (!self.is_empty()).then_some(Value::String(self))
    }
}

impl Member for bool {
    fn member(self) -> Option<Value> {
        Some(Value::Bool(self))
    }
}

macro_rules! integer_member {
    ($($t:ty),*) => {$(
        impl Member for $t {
            fn member(self) -> Option<Value> {
                Some(Value::Number(self.into()))
            }
        }
    )*};
}
integer_member!(u32, u64, i32, i64);

impl Member for f64 {
    fn member(self) -> Option<Value> {
        Number::from_f64(self).map(Value::Number)
    }
}

impl<T: Member> Member for Option<T> {
    fn member(self) -> Option<Value> {
        self.and_then(Member::member)
    }
}

impl Member for HashMap<String, f64> {
    fn member(self) -> Option<Value> {
        Some(Value::Object(self.into_iter().filter_map(|(k, v)| Some((k, v.member()?))).collect()))
    }
}

macro_rules! enum_member {
    ($t:ty { $($variant:ident => $name:literal),* $(,)? }) => {
        impl Member for $t {
            fn member(self) -> Option<Value> {
                Some(Value::String(match self { $(<$t>::$variant => $name),* }.into()))
            }
        }
    };
}

enum_member!(stats::QualityLimitationReason { None => "none", Cpu => "cpu", Bandwidth => "bandwidth", Other => "other" });
enum_member!(stats::IceRole { Unknown => "unknown", Controlling => "controlling", Controlled => "controlled" });
enum_member!(stats::DtlsTransportState { New => "new", Connecting => "connecting", Connected => "connected", Closed => "closed", Failed => "failed" });
enum_member!(stats::IceTransportState {
    New => "new",
    Checking => "checking",
    Connected => "connected",
    Completed => "completed",
    Disconnected => "disconnected",
    Failed => "failed",
    Closed => "closed",
});
enum_member!(stats::DtlsRole { Client => "client", Server => "server", Unknown => "unknown" });
enum_member!(stats::IceCandidatePairState {
    Frozen => "frozen",
    Waiting => "waiting",
    InProgress => "in-progress",
    Failed => "failed",
    Succeeded => "succeeded",
});
enum_member!(stats::IceCandidateType { Host => "host", Srflx => "srflx", Prflx => "prflx", Relay => "relay" });
enum_member!(stats::IceServerTransportProtocol { Udp => "udp", Tcp => "tcp", Tls => "tls" });
enum_member!(stats::IceTcpCandidateType { Active => "active", Passive => "passive", So => "so" });
enum_member!(DataChannelState { Connecting => "connecting", Open => "open", Closing => "closing", Closed => "closed" });

/// serde's `camelCase` renaming, reversed.
fn camel_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for c in name.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

fn put(out: &mut Map<String, Value>, name: &str, value: impl Member) {
    if let Some(value) = value.member() {
        out.insert(camel_case(name), value);
    }
}

macro_rules! members {
    ($out:expr, $value:expr => $ty:path { $($field:ident),* $(,)? }) => {{
        let $ty { $($field),* } = $value;
        $( put($out, stringify!($field), $field); )*
    }};
}

fn entry(report: RtcStats) -> Option<Value> {
    let mut out = Map::new();
    let (kind, rtc) = match report {
        RtcStats::Codec(stats::CodecStats { rtc, codec }) => {
            members!(&mut out, codec => d::CodecStats {
                payload_type, transport_id, mime_type, clock_rate, channels, sdp_fmtp_line,
            });
            // Only audio codecs have channels.
            if out.get("channels") == Some(&Value::from(0)) {
                out.remove("channels");
            }
            ("codec", rtc)
        }
        RtcStats::InboundRtp(stats::InboundRtpStats { rtc, stream, received, inbound }) => {
            rtp_stream(&mut out, stream);
            received_rtp_stream(&mut out, received);
            members!(&mut out, inbound => d::InboundRtpStreamStats {
                track_identifier, mid, remote_id, frames_decoded, key_frames_decoded, frames_rendered, frames_dropped,
                frame_width, frame_height, frames_per_second, qp_sum, total_decode_time, total_inter_frame_delay,
                total_squared_inter_frame_delay, pause_count, total_pause_duration, freeze_count, total_freeze_duration,
                last_packet_received_timestamp, header_bytes_received, packets_discarded, fec_bytes_received,
                fec_packets_received, fec_packets_discarded, bytes_received, nack_count, fir_count, pli_count,
                total_processing_delay, estimated_playout_timestamp, jitter_buffer_delay, jitter_buffer_target_delay,
                jitter_buffer_emitted_count, jitter_buffer_minimum_delay, total_samples_received, concealed_samples,
                silent_concealed_samples, concealment_events, inserted_samples_for_deceleration,
                removed_samples_for_acceleration, audio_level, total_audio_energy, total_samples_duration,
                frames_received, decoder_implementation, playout_id, power_efficient_decoder,
                frames_assembled_from_multiple_packets, total_assembly_time, retransmitted_packets_received,
                retransmitted_bytes_received, rtx_ssrc, fec_ssrc,
            });
            ("inbound-rtp", rtc)
        }
        RtcStats::OutboundRtp(stats::OutboundRtpStats { rtc, stream, sent, outbound }) => {
            rtp_stream(&mut out, stream);
            sent_rtp_stream(&mut out, sent);
            members!(&mut out, outbound => d::OutboundRtpStreamStats {
                mid, media_source_id, remote_id, rid, header_bytes_sent, retransmitted_packets_sent,
                retransmitted_bytes_sent, rtx_ssrc, target_bitrate, total_encoded_bytes_target, frame_width,
                frame_height, frames_per_second, frames_sent, huge_frames_sent, frames_encoded, key_frames_encoded,
                qp_sum, total_encode_time, total_packet_send_delay, quality_limitation_reason,
                quality_limitation_durations, quality_limitation_resolution_changes, nack_count, fir_count, pli_count,
                encoder_implementation, power_efficient_encoder, active, scalibility_mode,
            });
            if let Some(mode) = out.remove("scalibilityMode") {
                out.insert("scalabilityMode".into(), mode);
            }
            ("outbound-rtp", rtc)
        }
        RtcStats::RemoteInboundRtp(stats::RemoteInboundRtpStats { rtc, stream, received, remote_inbound }) => {
            rtp_stream(&mut out, stream);
            received_rtp_stream(&mut out, received);
            members!(&mut out, remote_inbound => d::RemoteInboundRtpStreamStats {
                local_id, round_trip_time, total_round_trip_time, fraction_lost, round_trip_time_measurements,
            });
            ("remote-inbound-rtp", rtc)
        }
        RtcStats::RemoteOutboundRtp(stats::RemoteOutboundRtpStats { rtc, stream, sent, remote_outbound }) => {
            rtp_stream(&mut out, stream);
            sent_rtp_stream(&mut out, sent);
            members!(&mut out, remote_outbound => d::RemoteOutboundRtpStreamStats {
                local_id, remote_timestamp, reports_sent, round_trip_time, total_round_trip_time,
                round_trip_time_measurements,
            });
            ("remote-outbound-rtp", rtc)
        }
        RtcStats::MediaSource(stats::MediaSourceStats { rtc, source, audio, video }) => {
            let kind = source.kind.clone();
            members!(&mut out, source => d::MediaSourceStats { track_identifier, kind });
            if kind == "audio" {
                members!(&mut out, audio => d::AudioSourceStats {
                    audio_level, total_audio_energy, total_samples_duration, echo_return_loss,
                    echo_return_loss_enhancement, dropped_samples_duration, dropped_samples_events,
                    total_capture_delay, total_samples_captured,
                });
            } else {
                members!(&mut out, video => d::VideoSourceStats { width, height, frames, frames_per_second });
            }
            ("media-source", rtc)
        }
        RtcStats::MediaPlayout(stats::MediaPlayoutStats { rtc, audio_playout }) => {
            members!(&mut out, audio_playout => d::AudioPlayoutStats {
                kind, synthesized_samples_duration, synthesized_samples_events, total_samples_duration,
                total_playout_delay, total_samples_count,
            });
            ("media-playout", rtc)
        }
        RtcStats::PeerConnection(stats::PeerConnectionStats { rtc, pc }) => {
            members!(&mut out, pc => d::PeerConnectionStats { data_channels_opened, data_channels_closed });
            ("peer-connection", rtc)
        }
        RtcStats::DataChannel(stats::DataChannelStats { rtc, dc }) => {
            members!(&mut out, dc => d::DataChannelStats {
                label, protocol, data_channel_identifier, state, messages_sent, bytes_sent, messages_received,
                bytes_received,
            });
            ("data-channel", rtc)
        }
        RtcStats::Transport(stats::TransportStats { rtc, transport }) => {
            members!(&mut out, transport => d::TransportStats {
                packets_sent, packets_received, bytes_sent, bytes_received, ice_role, ice_local_username_fragment,
                dtls_state, ice_state, selected_candidate_pair_id, local_certificate_id, remote_certificate_id,
                tls_version, dtls_cipher, dtls_role, srtp_cipher, selected_candidate_pair_changes,
            });
            ("transport", rtc)
        }
        RtcStats::CandidatePair(stats::CandidatePairStats { rtc, candidate_pair }) => {
            members!(&mut out, candidate_pair => d::CandidatePairStats {
                transport_id, local_candidate_id, remote_candidate_id, state, nominated, packets_sent,
                packets_received, bytes_sent, bytes_received, last_packet_sent_timestamp,
                last_packet_received_timestamp, total_round_trip_time, current_round_trip_time,
                available_outgoing_bitrate, available_incoming_bitrate, requests_received, requests_sent,
                responses_received, responses_sent, consent_requests_sent, packets_discarded_on_send,
                bytes_discarded_on_send,
            });
            ("candidate-pair", rtc)
        }
        RtcStats::LocalCandidate(stats::LocalCandidateStats { rtc, local_candidate }) => {
            ice_candidate(&mut out, local_candidate);
            ("local-candidate", rtc)
        }
        RtcStats::RemoteCandidate(stats::RemoteCandidateStats { rtc, remote_candidate }) => {
            ice_candidate(&mut out, remote_candidate);
            ("remote-candidate", rtc)
        }
        RtcStats::Certificate(stats::CertificateStats { rtc, certificate }) => {
            members!(&mut out, certificate => d::CertificateStats {
                fingerprint, fingerprint_algorithm, base64_certificate, issuer_certificate_id,
            });
            ("certificate", rtc)
        }
        RtcStats::Stream(stats::StreamStats { rtc, stream }) => {
            let d::StreamStats { id: _, stream_identifier } = stream;
            put(&mut out, "stream_identifier", stream_identifier);
            ("stream", rtc)
        }
        RtcStats::Track => return None,
    };
    let d::RtcStats { id, timestamp } = rtc;
    let mut entry = Map::with_capacity(out.len() + 3);
    entry.insert("id".into(), Value::String(id));
    entry.insert("type".into(), Value::String(kind.into()));
    // libwebrtc reports microseconds.
    entry.insert("timestamp".into(), (timestamp as f64 / 1000.0).member()?);
    entry.extend(out);
    Some(Value::Object(entry))
}

fn rtp_stream(out: &mut Map<String, Value>, value: d::RtpStreamStats) {
    members!(out, value => d::RtpStreamStats { ssrc, kind, transport_id, codec_id });
}

fn received_rtp_stream(out: &mut Map<String, Value>, value: d::ReceivedRtpStreamStats) {
    members!(out, value => d::ReceivedRtpStreamStats { packets_received, packets_lost, jitter });
}

fn sent_rtp_stream(out: &mut Map<String, Value>, value: d::SentRtpStreamStats) {
    members!(out, value => d::SentRtpStreamStats { packets_sent, bytes_sent });
}

fn ice_candidate(out: &mut Map<String, Value>, value: d::IceCandidateStats) {
    members!(out, value => d::IceCandidateStats {
        transport_id, address, port, protocol, candidate_type, priority, url, relay_protocol, foundation,
        related_address, related_port, username_fragment, tcp_type, network_type,
    });
    if !out.contains_key("relatedAddress") {
        out.remove("relatedPort");
    }
}

pub(crate) fn entries(reports: Vec<RtcStats>) -> Vec<Value> {
    reports.into_iter().filter_map(entry).collect()
}
