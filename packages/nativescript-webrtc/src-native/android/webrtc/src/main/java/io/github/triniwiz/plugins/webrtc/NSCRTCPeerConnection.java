package io.github.triniwiz.plugins.webrtc;

import android.content.Context;
import android.util.Log;

import org.webrtc.AudioTrack;
import org.webrtc.DataChannel;
import org.webrtc.DefaultVideoDecoderFactory;
import org.webrtc.DefaultVideoEncoderFactory;
import org.webrtc.IceCandidate;
import org.webrtc.MediaConstraints;
import org.webrtc.MediaStream;
import org.webrtc.MediaStreamTrack;
import org.webrtc.PeerConnection;
import org.webrtc.PeerConnectionFactory;
import org.webrtc.RtpReceiver;
import org.webrtc.RtpSender;
import org.webrtc.RtpTransceiver;
import org.webrtc.SdpObserver;
import org.webrtc.SessionDescription;
import org.webrtc.SoftwareVideoDecoderFactory;
import org.webrtc.SoftwareVideoEncoderFactory;
import org.webrtc.VideoDecoderFactory;
import org.webrtc.VideoEncoderFactory;
import org.webrtc.VideoTrack;
import org.webrtc.audio.AudioDeviceModule;
import org.webrtc.audio.JavaAudioDeviceModule;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

import static android.content.ContentValues.TAG;

/**
 * Created by triniwiz on 1/7/19
 */
public class NSCRTCPeerConnection {
    private NSCRTCConfiguration configuration;
    private PeerConnection connection;
    static PeerConnectionFactory factory;
    private Context context;
    static final ExecutorService executor = Executors.newSingleThreadExecutor();
    private NSCOnConnectionStateChangeListener onConnectionStateChangeListener;
    private NSCOnTrackListener onTrackListener;
    private NSCOnRemoveTrackListener onRemoveTrackListener;
    private NSCOnIceGatheringStateChangeListener onIceGatheringStateChangeListener;
    private NSCOnNegotiationNeededListener onNegotiationNeededListener;
    private NSCOnSignalingStateChangeListener onSignalingStateChangeListener;
    private NSCOnIceCandidateListener onIceCandidateListener;
    private NSCOnDataChannelListener onDataChannelListener;
    private NSCOnAddStreamListener onAddStreamListener;
    private NSCOnRemoveStreamListener onRemoveStreamListener;
    private NSCOnIceConnectionChangeListener onIceConnectionChangeListener;
    private Map<String, RtpReceiver> remoteReceivers = new HashMap<>();
    private Map<String, RtpTransceiver> remoteTransceivers = new HashMap<>();

    static {
        initFactory();
    }

    private static void initFactory() {
        executor.execute(() -> {
            PeerConnectionFactory.Builder builder = PeerConnectionFactory.builder();
            PeerConnectionFactory.Options options = new PeerConnectionFactory.Options();
            builder.setOptions(options);
            VideoEncoderFactory encoderFactory;
            VideoDecoderFactory decoderFactory;
            if (NSCWebRTCEglUtils.getRootEglBaseContext() != null) {
                encoderFactory = new DefaultVideoEncoderFactory(NSCWebRTCEglUtils.getRootEglBaseContext(), true, true);
                decoderFactory = new DefaultVideoDecoderFactory(NSCWebRTCEglUtils.getRootEglBaseContext());
            } else {
                encoderFactory = new SoftwareVideoEncoderFactory();
                decoderFactory = new SoftwareVideoDecoderFactory();
            }

            builder.setVideoDecoderFactory(decoderFactory);
            builder.setVideoEncoderFactory(encoderFactory);
            factory = builder.createPeerConnectionFactory();
        });
    }

    private void init() {
        executor.execute(() -> connection = factory.createPeerConnection(configuration.getConfiguration(), new PeerConnection.Observer() {
            @Override
            public void onConnectionChange(PeerConnection.PeerConnectionState newState) {
                if (onConnectionStateChangeListener != null) {
                    onConnectionStateChangeListener.onChange();
                }
            }

            @Override
            public void onSignalingChange(PeerConnection.SignalingState signalingState) {
                if (onSignalingStateChangeListener != null) {
                    onSignalingStateChangeListener.onSignalingStateChange();
                }
            }

            @Override
            public void onIceConnectionChange(PeerConnection.IceConnectionState iceConnectionState) {
                if (onIceConnectionChangeListener != null) {
                    onIceConnectionChangeListener.onChange();
                }
            }

            @Override
            public void onIceConnectionReceivingChange(boolean b) {
            }

            @Override
            public void onIceGatheringChange(PeerConnection.IceGatheringState iceGatheringState) {
                if (onIceGatheringStateChangeListener != null) {
                    onIceGatheringStateChangeListener.onIceGatheringStateChange();
                }
            }

            @Override
            public void onIceCandidate(IceCandidate iceCandidate) {
                if (onIceCandidateListener != null) {
                    onIceCandidateListener.onIceCandidate(new NSCRTCIceCandidate(iceCandidate));
                }
            }

            @Override
            public void onIceCandidatesRemoved(IceCandidate[] iceCandidates) {

            }

            @Override
            public void onAddStream(MediaStream mediaStream) {
                if (onAddStreamListener != null) {
                    onAddStreamListener.onAddStream(new NSCRTCMediaStream(mediaStream));
                }
            }

            @Override
            public void onRemoveStream(MediaStream mediaStream) {
                if (onRemoveStreamListener != null) {
                    onRemoveStreamListener.onRemoveStream(new NSCRTCMediaStream(mediaStream));
                }
            }

            @Override
            public void onDataChannel(DataChannel dataChannel) {
                if (onDataChannelListener != null) {
                    onDataChannelListener.onDataChannel(new NSCRTCDataChannelEvent(new NSCRTCDataChannel(dataChannel)));
                }
            }

            @Override
            public void onRenegotiationNeeded() {
                if (onNegotiationNeededListener != null) {
                    onNegotiationNeededListener.onNegotiationNeeded();
                }
            }

            @Override
            public void onAddTrack(RtpReceiver rtpReceiver, MediaStream[] mediaStreams) {
                // Unified Plan reports remote tracks through onTrack below.
                remoteReceivers.put(NSCUtils.getUUID(), rtpReceiver);
            }

            @Override
            public void onTrack(RtpTransceiver rtpTransceiver) {
                remoteTransceivers.put(NSCUtils.getUUID(), rtpTransceiver);
                if (onTrackListener != null) {
                    NSCRTCTrackEvent event = new NSCRTCTrackEvent(new NSCRTCRtpReceiver(rtpTransceiver.getReceiver()), null, new NSCRTCMediaStreamTrack(rtpTransceiver.getReceiver().track()), new NSCRTCRtpTransceiver(rtpTransceiver));
                    onTrackListener.onTrack(event);
                }
            }
        }));
    }

    public NSCRTCPeerConnection(Context context) {
        this.context = context;
        configuration = new NSCRTCConfiguration();
        init();
    }

    public NSCRTCPeerConnection(Context context, NSCRTCConfiguration configuration) {
        this.context = context;
        this.configuration = configuration;
        init();
    }

    public NSCRTCSessionDescription getLocalDescription() {
        if (connection == null) return null;
        SessionDescription sdp = connection.getLocalDescription();
        if (sdp == null) return null;
        return NSCRTCSessionDescription.fromRTCSessionDescription(sdp);
    }

    public NSCRTCSessionDescription getRemoteDescription() {
        if (connection == null) return null;
        SessionDescription sdp = connection.getRemoteDescription();
        if (sdp == null) return null;
        return NSCRTCSessionDescription.fromRTCSessionDescription(sdp);
    }

    public NSCRTCPeerConnectionState getConnectionState() {
        if (connection != null) {
            switch (connection.iceConnectionState()) {
                case NEW:
                    return NSCRTCPeerConnectionState.NEW;
                case CLOSED:
                    return NSCRTCPeerConnectionState.CLOSED;
                case FAILED:
                    return NSCRTCPeerConnectionState.FAILED;
                case CHECKING:

                case COMPLETED:

                case CONNECTED:
                    return NSCRTCPeerConnectionState.CONNECTED;
                case DISCONNECTED:
                    return NSCRTCPeerConnectionState.DISCONNECTED;
            }
        }
        return NSCRTCPeerConnectionState.NEW;
    }

    public static interface NSCOnIceConnectionChangeListener {
        public void onChange();
    }

    public void setOnIceConnectionChange(NSCOnIceConnectionChangeListener listener) {
        onIceConnectionChangeListener = listener;
    }

    public static interface NSCOnConnectionStateChangeListener {
        public void onChange();
    }

    public void setOnConnectionStateChange(NSCOnConnectionStateChangeListener listener) {
        onConnectionStateChangeListener = listener;
    }

    public static interface NSCOnTrackListener {
        public void onTrack(NSCRTCTrackEvent event);
    }

    public void setOnTrackListener(NSCOnTrackListener listener) {
        onTrackListener = listener;
    }

    public static interface NSCOnRemoveTrackListener {
        public void onRemoveTrack();
    }

    public void setOnRemoveTrackListener(NSCOnRemoveTrackListener listener) {
        onRemoveTrackListener = listener;
    }

    public static interface NSCOnRemoveStreamListener {
        public void onRemoveStream(NSCRTCMediaStream stream);
    }

    public void setOnRemoveStreamListener(NSCOnRemoveStreamListener listener) {
        onRemoveStreamListener = listener;
    }

    public static interface NSCOnIceGatheringStateChangeListener {
        public void onIceGatheringStateChange();
    }

    public void setOnIceGatheringStateChangeListener(NSCOnIceGatheringStateChangeListener listener) {
        onIceGatheringStateChangeListener = listener;
    }

    public static interface NSCOnAddStreamListener {
        public void onAddStream(NSCRTCMediaStream stream);
    }

    public void setOnAddStreamListener(NSCOnAddStreamListener listener) {
        onAddStreamListener = listener;
    }

    public static interface NSCOnNegotiationNeededListener {
        public void onNegotiationNeeded();
    }

    public void setOnNegotiationNeededListener(NSCOnNegotiationNeededListener listener) {
        onNegotiationNeededListener = listener;
    }

    public static interface NSCOnSignalingStateChangeListener {
        public void onSignalingStateChange();
    }

    public void setOnSignalingStateChangeListener(NSCOnSignalingStateChangeListener listener) {
        onSignalingStateChangeListener = listener;
    }

    public static interface NSCOnIceCandidateListener {
        public void onIceCandidate(NSCRTCIceCandidate candidate);
    }

    public void setOnIceCandidateListener(NSCOnIceCandidateListener listener) {
        onIceCandidateListener = listener;
    }

    public static interface NSCOnDataChannelListener {
        public void onDataChannel(NSCRTCDataChannelEvent event);
    }

    public void setOnDataChannelListener(NSCOnDataChannelListener listener) {
        onDataChannelListener = listener;
    }

    public List<NSCRTCIceServer> getDefaultIceServers() {
        List<NSCRTCIceServer> list = new ArrayList<>();
        String[] defaultIceServers = new String[]{
                "stun:stun.l.google.com:19302",
                "stun:stun1.l.google.com:19302",
                "stun:stun2.l.google.com:19302",
                "stun:stun3.l.google.com:19302",
                "stun:stun4.l.google.com:19302"
        };
        for (String server : defaultIceServers) {
            list.add(new NSCRTCIceServer(server));
        }
        return list;
    }

    public void addIceCandidate(NSCRTCIceCandidate candidate) {
        executor.execute(() -> {
            if (connection != null) {
                connection.addIceCandidate(candidate.getIceCandidate());
            }
        });
    }

    public void addTrack(NSCRTCMediaStreamTrack track, List<String> streamIds) {
        executor.execute(() -> {
            if (connection != null) {
                connection.addTrack(track.getMediaStreamTrack(), streamIds);
            }
        });
    }

    public void close() {
        executor.execute(() -> {
            if (connection != null) {
                connection.close();
            }
        });
    }

    public static interface SdpCreateListener {
        public void onSuccess(NSCRTCSessionDescription description);

        public void onError(String error);
    }

    public static interface SdpSetListener {
        public void onSuccess();

        public void onError(String error);
    }

    public NSCRTCDataChannel createDataChannel(String label, NSCRTCDataChannelInit init) {
        if (connection != null) {
            DataChannel channel = connection.createDataChannel(label, init.getInit());
            return new NSCRTCDataChannel(channel);
        }
        return null;
    }

    public void dispose() {
        executor.execute(() -> {
            if (connection != null) {
                connection.dispose();
            }
        });
    }

    public void createAnswer(NSCRTCMediaConstraints mediaConstraints, SdpCreateListener listener) {
        executor.execute(() -> {
            if (connection != null) {

                if (!mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "true")) || !mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "false"))) {
                    mediaConstraints.mandatory.add(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "true"));
                }

                if (!mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "true")) || !mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "false"))) {
                    mediaConstraints.mandatory.add(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "true"));
                }

                connection.createAnswer(new SdpObserver() {
                    @Override
                    public void onCreateSuccess(SessionDescription sessionDescription) {
                        listener.onSuccess(NSCRTCSessionDescription.fromRTCSessionDescription(sessionDescription));
                    }

                    @Override
                    public void onSetSuccess() {

                    }

                    @Override
                    public void onCreateFailure(String s) {
                        listener.onError(s);
                    }

                    @Override
                    public void onSetFailure(String s) {

                    }
                }, mediaConstraints.getMediaConstraints());
            }
        });
    }

    public void createOffer(NSCRTCMediaConstraints mediaConstraints, SdpCreateListener listener) {
        executor.execute(() -> {
            if (connection != null) {

                if (!mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "true")) || !mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "false"))) {
                    mediaConstraints.mandatory.add(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "true"));
                }

                if (!mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "true")) || !mediaConstraints.mandatory.contains(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "false"))) {
                    mediaConstraints.mandatory.add(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "true"));
                }

                connection.createOffer(new SdpObserver() {
                    @Override
                    public void onCreateSuccess(SessionDescription sessionDescription) {
                        listener.onSuccess(NSCRTCSessionDescription.fromRTCSessionDescription(sessionDescription));
                    }

                    @Override
                    public void onSetSuccess() {

                    }

                    @Override
                    public void onCreateFailure(String s) {
                        listener.onError(s);
                    }

                    @Override
                    public void onSetFailure(String s) {
                    }
                }, mediaConstraints.getMediaConstraints());
            }
        });
    }

    public void setLocalDescription(NSCRTCSessionDescription sdp, SdpSetListener listener) {
        executor.execute(() -> {
            if (connection != null) {
                connection.setLocalDescription(new SdpObserver() {
                    @Override
                    public void onCreateSuccess(SessionDescription sessionDescription) {

                    }

                    @Override
                    public void onSetSuccess() {
                        listener.onSuccess();
                    }

                    @Override
                    public void onCreateFailure(String s) {

                    }

                    @Override
                    public void onSetFailure(String s) {
                        listener.onError(s);
                    }
                }, sdp.getSessionDescription());
            }
        });
    }

    public void setRemoteDescription(NSCRTCSessionDescription sdp, SdpSetListener listener) {
        executor.execute(() -> {
            if (connection != null) {
                connection.setRemoteDescription(new SdpObserver() {
                    @Override
                    public void onCreateSuccess(SessionDescription sessionDescription) {

                    }

                    @Override
                    public void onSetSuccess() {
                        listener.onSuccess();
                    }

                    @Override
                    public void onCreateFailure(String s) {

                    }

                    @Override
                    public void onSetFailure(String s) {
                        listener.onError(s);
                    }
                }, sdp.getSessionDescription());
            }
        });
    }

    public PeerConnection getConnection() {
        return connection;
    }

    public List<NSCRTCRtpSender> getSenders() {
        List<NSCRTCRtpSender> senders = new ArrayList<>();
        for (RtpSender sender : connection.getSenders()) {
            senders.add(new NSCRTCRtpSender(sender));
        }
        return senders;
    }

    AudioDeviceModule createJavaAudioDevice() {
        return JavaAudioDeviceModule.builder(context)
                .setSamplesReadyCallback(new JavaAudioDeviceModule.SamplesReadyCallback() {
                    @Override
                    public void onWebRtcAudioRecordSamplesReady(JavaAudioDeviceModule.AudioSamples audioSamples) {

                    }
                })
                .setUseHardwareAcousticEchoCanceler(true)
                .setUseHardwareNoiseSuppressor(true)
                .setAudioRecordErrorCallback(new JavaAudioDeviceModule.AudioRecordErrorCallback() {
                    @Override
                    public void onWebRtcAudioRecordInitError(String s) {

                    }

                    @Override
                    public void onWebRtcAudioRecordStartError(JavaAudioDeviceModule.AudioRecordStartErrorCode audioRecordStartErrorCode, String s) {

                    }

                    @Override
                    public void onWebRtcAudioRecordError(String s) {

                    }
                })
                .setAudioTrackErrorCallback(new JavaAudioDeviceModule.AudioTrackErrorCallback() {
                    @Override
                    public void onWebRtcAudioTrackInitError(String s) {

                    }

                    @Override
                    public void onWebRtcAudioTrackStartError(JavaAudioDeviceModule.AudioTrackStartErrorCode audioTrackStartErrorCode, String s) {

                    }

                    @Override
                    public void onWebRtcAudioTrackError(String s) {

                    }
                })
                .createAudioDeviceModule();
    }

}
