package io.github.triniwiz.plugins.webrtc;

import org.webrtc.DataChannel;
import org.webrtc.IceCandidate;
import org.webrtc.MediaStream;
import org.webrtc.PeerConnection;
import org.webrtc.SessionDescription;
import org.webrtc.VideoTrack;

/**
 * Created by Osei Fortune on 8/15/18
 */
public interface NSCWebRTCListener {
    void webRTCClientDidReceiveError(NSCWebRTC client, String error);

    void webRTCClientStartCallWithSdp(NSCWebRTC client, SessionDescription sdp);

    void webRTCClientDataChannelStateChanged(NSCWebRTC client, String name, DataChannel.State state);

    void webRTCClientDataChannelMessageType(NSCWebRTC client, String name, String message, NSCWebRTC.DataChannelMessageType type);

    void webRTCClientOnRemoveStream(NSCWebRTC client, MediaStream stream);

    void webRTCClientDidReceiveStream(NSCWebRTC client, MediaStream stream);

    void webRTCClientDidGenerateIceCandidate(NSCWebRTC client, IceCandidate candidate);

    void webRTCClientOnRenegotiationNeeded(NSCWebRTC client);

    void webRTCClientOnIceCandidatesRemoved(NSCWebRTC client, IceCandidate[] iceCandidates);

    void webRTCClientOnIceConnectionChange(NSCWebRTC client, PeerConnection.IceConnectionState iceConnectionState);

    void webRTCClientOnIceConnectionReceivingChange(NSCWebRTC client, boolean change);

    void webRTCClientOnIceGatheringChange(NSCWebRTC client, PeerConnection.IceGatheringState iceGatheringState);

    void webRTCClientOnSignalingChange(NSCWebRTC client, PeerConnection.SignalingState signalingState);

    void webRTCClientOnCameraSwitchDone(NSCWebRTC client, boolean done);

    void webRTCClientOnCameraSwitchError(NSCWebRTC client, String error);

    public interface GetUserMediaListener{
        void webRTCClientOnGetUserMedia(NSCWebRTC client, MediaStream stream);
        void webRTCClientOnGetUserMediaDidReceiveError(NSCWebRTC client, String error);
    }
}
