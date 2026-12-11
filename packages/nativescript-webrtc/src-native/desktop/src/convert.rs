use libwebrtc::data_channel::DataChannelState;
use libwebrtc::media_stream_track::RtcTrackState;
use libwebrtc::peer_connection::{IceConnectionState, IceGatheringState, PeerConnectionState, SignalingState};
use libwebrtc::rtp_transceiver::RtpTransceiverDirection;
use libwebrtc::session_description::SdpType;
use napi::{Error, Result, Status};

pub fn peer_connection_state(s: PeerConnectionState) -> &'static str {
    match s {
        PeerConnectionState::New => "new",
        PeerConnectionState::Connecting => "connecting",
        PeerConnectionState::Connected => "connected",
        PeerConnectionState::Disconnected => "disconnected",
        PeerConnectionState::Failed => "failed",
        PeerConnectionState::Closed => "closed",
    }
}

pub fn ice_connection_state(s: IceConnectionState) -> &'static str {
    match s {
        IceConnectionState::New => "new",
        IceConnectionState::Checking => "checking",
        IceConnectionState::Connected => "connected",
        IceConnectionState::Completed => "completed",
        IceConnectionState::Failed => "failed",
        IceConnectionState::Disconnected => "disconnected",
        IceConnectionState::Closed => "closed",
        IceConnectionState::Max => "closed",
    }
}

pub fn ice_gathering_state(s: IceGatheringState) -> &'static str {
    match s {
        IceGatheringState::New => "new",
        IceGatheringState::Gathering => "gathering",
        IceGatheringState::Complete => "complete",
    }
}

pub fn signaling_state(s: SignalingState) -> &'static str {
    match s {
        SignalingState::Stable => "stable",
        SignalingState::HaveLocalOffer => "have-local-offer",
        SignalingState::HaveLocalPrAnswer => "have-local-pranswer",
        SignalingState::HaveRemoteOffer => "have-remote-offer",
        SignalingState::HaveRemotePrAnswer => "have-remote-pranswer",
        SignalingState::Closed => "closed",
    }
}

pub fn data_channel_state(s: DataChannelState) -> &'static str {
    match s {
        DataChannelState::Connecting => "connecting",
        DataChannelState::Open => "open",
        DataChannelState::Closing => "closing",
        DataChannelState::Closed => "closed",
    }
}

pub fn track_state(s: RtcTrackState) -> &'static str {
    match s {
        RtcTrackState::Live => "live",
        RtcTrackState::Ended => "ended",
    }
}

pub fn direction_to_str(d: RtpTransceiverDirection) -> &'static str {
    match d {
        RtpTransceiverDirection::SendRecv => "sendrecv",
        RtpTransceiverDirection::SendOnly => "sendonly",
        RtpTransceiverDirection::RecvOnly => "recvonly",
        RtpTransceiverDirection::Inactive => "inactive",
        RtpTransceiverDirection::Stopped => "stopped",
    }
}

pub fn direction_from_str(s: &str) -> Result<RtpTransceiverDirection> {
    Ok(match s {
        "sendrecv" => RtpTransceiverDirection::SendRecv,
        "sendonly" => RtpTransceiverDirection::SendOnly,
        "recvonly" => RtpTransceiverDirection::RecvOnly,
        "inactive" => RtpTransceiverDirection::Inactive,
        other => return Err(type_error(format!("Invalid RTCRtpTransceiverDirection '{other}'"))),
    })
}

pub fn sdp_type_from_str(s: &str) -> Result<SdpType> {
    s.parse::<SdpType>().map_err(|_| type_error(format!("Invalid RTCSdpType '{s}'")))
}

pub fn type_error(msg: impl Into<String>) -> Error {
    Error::new(Status::InvalidArg, msg.into())
}

/// `Name: message`, mapped to a DOMException name by the TS layer.
pub fn dom_error(name: &str, msg: impl std::fmt::Display) -> Error {
    Error::new(Status::GenericFailure, format!("{name}: {msg}"))
}
