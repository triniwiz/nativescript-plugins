package io.github.triniwiz.plugins.webrtc;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

import androidx.annotation.Nullable;

import org.webrtc.AddIceObserver;
import org.webrtc.AudioTrack;
import org.webrtc.DataChannel;
import org.webrtc.DefaultVideoDecoderFactory;
import org.webrtc.DefaultVideoEncoderFactory;
import org.webrtc.IceCandidate;
import org.webrtc.IceCandidateErrorEvent;
import org.webrtc.MediaConstraints;
import org.webrtc.MediaStream;
import org.webrtc.MediaStreamTrack;
import org.webrtc.PeerConnection;
import org.webrtc.PeerConnectionFactory;
import org.webrtc.RTCStatsCollectorCallback;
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
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;


/**
 * Created by triniwiz on 1/7/19
 */
public class NSCRTCPeerConnection {
    private NSCRTCConfiguration configuration;
    private PeerConnection connection;
    static volatile PeerConnectionFactory factory;
    private static volatile boolean zeroPlayoutDelay;
    private Context context;
    static final ExecutorService executor = Executors.newSingleThreadExecutor();
    // WebRTC reports on its own threads; JS listeners run on the main thread.
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private NSCOnConnectionStateChangeListener onConnectionStateChangeListener;
    private NSCOnTrackListener onTrackListener;
    private NSCOnRemoveTrackListener onRemoveTrackListener;
    private NSCOnIceGatheringStateChangeListener onIceGatheringStateChangeListener;
    private NSCOnNegotiationNeededListener onNegotiationNeededListener;
    private NSCOnSignalingStateChangeListener onSignalingStateChangeListener;
    private NSCOnIceCandidateListener onIceCandidateListener;
    private NSCOnIceCandidateErrorListener onIceCandidateErrorListener;
    private NSCOnDataChannelListener onDataChannelListener;
    private NSCOnAddStreamListener onAddStreamListener;
    private NSCOnRemoveStreamListener onRemoveStreamListener;
    private NSCOnIceConnectionChangeListener onIceConnectionChangeListener;
    private Future<?> ready;
    private volatile boolean disposed;
    // Guards the maps below only; never held across a call into libwebrtc, which may hop to the
    // signaling thread while that thread is waiting on this lock in onTrack.
    private final Object lock = new Object();
    private final Map<String, NSCRTCRtpSender> senders = new HashMap<>();
    private final Map<String, NSCRTCRtpReceiver> receivers = new HashMap<>();
    private final Map<String, NSCRTCRtpTransceiver> transceivers = new HashMap<>();
    private final Map<String, List<MediaStream>> receiverStreams = new HashMap<>();
    // Track objects that outlive PeerConnection's sender/receiver lists: the app's own local
    // tracks and the remote tracks handed to onTrack.
    private final Map<String, MediaStreamTrack> tracks = new HashMap<>();
    // Signaling thread only: onTrack is followed by onAddTrack, which carries the streams.
    private RtpTransceiver pendingTrack;

    public static synchronized boolean setZeroPlayoutDelay(boolean enabled) {
        zeroPlayoutDelay = enabled;
        return factory == null;
    }

    static PeerConnectionFactory.Builder factoryBuilder() {
        PeerConnectionFactory.Builder builder = PeerConnectionFactory.builder();
        if (zeroPlayoutDelay) {
            builder.setFieldTrials("WebRTC-ForcePlayoutDelay/min_ms:0,max_ms:0/");
        }
        return builder;
    }

    // libwebrtc has to be initialized with a context before the factory is built.
    static synchronized PeerConnectionFactory ensureFactory(Context context) {
        if (factory == null) {
            PeerConnectionFactory.initialize(PeerConnectionFactory.InitializationOptions.builder(context.getApplicationContext()).createInitializationOptions());
            PeerConnectionFactory.Builder builder = factoryBuilder();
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
        }
        return factory;
    }

    private void init() {
        ready = executor.submit(() -> connection = ensureFactory(context).createPeerConnection(configuration.getConfiguration(), new PeerConnection.Observer() {
            @Override
            public void onConnectionChange(PeerConnection.PeerConnectionState newState) {
                MAIN.post(() -> {
                    if (onConnectionStateChangeListener != null) onConnectionStateChangeListener.onChange();
                });
            }

            @Override
            public void onSignalingChange(PeerConnection.SignalingState signalingState) {
                MAIN.post(() -> {
                    if (onSignalingStateChangeListener != null) onSignalingStateChangeListener.onSignalingStateChange();
                });
            }

            @Override
            public void onIceConnectionChange(PeerConnection.IceConnectionState iceConnectionState) {
                MAIN.post(() -> {
                    if (onIceConnectionChangeListener != null) onIceConnectionChangeListener.onChange();
                });
            }

            @Override
            public void onIceConnectionReceivingChange(boolean b) {
            }

            @Override
            public void onIceGatheringChange(PeerConnection.IceGatheringState iceGatheringState) {
                MAIN.post(() -> {
                    if (onIceGatheringStateChangeListener != null) onIceGatheringStateChangeListener.onIceGatheringStateChange();
                });
            }

            @Override
            public void onIceCandidate(IceCandidate iceCandidate) {
                MAIN.post(() -> {
                    if (onIceCandidateListener != null) onIceCandidateListener.onIceCandidate(new NSCRTCIceCandidate(iceCandidate));
                });
            }

            @Override
            public void onIceCandidateError(IceCandidateErrorEvent event) {
                MAIN.post(() -> {
                    if (onIceCandidateErrorListener != null) onIceCandidateErrorListener.onIceCandidateError(event.address, event.port, event.url, event.errorCode, event.errorText);
                });
            }

            @Override
            public void onIceCandidatesRemoved(IceCandidate[] iceCandidates) {

            }

            @Override
            public void onAddStream(MediaStream mediaStream) {
                MAIN.post(() -> {
                    if (onAddStreamListener != null) onAddStreamListener.onAddStream(new NSCRTCMediaStream(mediaStream));
                });
            }

            @Override
            public void onRemoveStream(MediaStream mediaStream) {
                MAIN.post(() -> {
                    if (onRemoveStreamListener != null) onRemoveStreamListener.onRemoveStream(new NSCRTCMediaStream(mediaStream));
                });
            }

            @Override
            public void onDataChannel(DataChannel dataChannel) {
                final NSCRTCDataChannelEvent event = new NSCRTCDataChannelEvent(new NSCRTCDataChannel(dataChannel));
                MAIN.post(() -> {
                    if (onDataChannelListener != null) onDataChannelListener.onDataChannel(event);
                });
            }

            @Override
            public void onRenegotiationNeeded() {
                MAIN.post(() -> {
                    if (onNegotiationNeededListener != null) onNegotiationNeededListener.onNegotiationNeeded();
                });
            }

            @Override
            public void onAddTrack(RtpReceiver rtpReceiver, MediaStream[] mediaStreams) {
                List<MediaStream> streams = mediaStreams != null ? Arrays.asList(mediaStreams) : Collections.emptyList();
                String receiverId = rtpReceiver.id();
                synchronized (lock) {
                    receiverStreams.put(receiverId, streams);
                }
                RtpTransceiver transceiver = pendingTrack;
                if (transceiver != null && receiverId.equals(transceiver.getReceiver().id())) {
                    pendingTrack = null;
                    emitTrack(transceiver, streams);
                }
            }

            @Override
            public void onRemoveTrack(RtpReceiver rtpReceiver) {
                MAIN.post(() -> {
                    if (onRemoveTrackListener != null) onRemoveTrackListener.onRemoveTrack();
                });
            }

            @Override
            public void onTrack(RtpTransceiver rtpTransceiver) {
                RtpTransceiver previous = pendingTrack;
                if (previous != null) {
                    emitTrack(previous, Collections.emptyList());
                }
                pendingTrack = rtpTransceiver;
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

    private void emitTrack(RtpTransceiver rtpTransceiver, List<MediaStream> streams) {
        NSCRTCRtpTransceiver transceiver = wrapTransceiver(rtpTransceiver, true);
        NSCRTCRtpReceiver receiver = transceiver.getReceiver();
        MediaStreamTrack track = rtpTransceiver.getReceiver().track();
        if (track != null) rememberTrack(track);
        List<NSCRTCMediaStream> list = new ArrayList<>();
        for (MediaStream stream : streams) {
            list.add(new NSCRTCMediaStream(stream));
        }
        final NSCRTCTrackEvent event = new NSCRTCTrackEvent(receiver, list, NSCRTCMediaStreamTrack.wrap(track), transceiver);
        MAIN.post(() -> {
            if (onTrackListener != null) onTrackListener.onTrack(event);
        });
    }

    @Nullable
    private PeerConnection requireConnection() {
        if (disposed) return null;
        if (connection == null && ready != null) {
            try {
                ready.get();
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } catch (ExecutionException ignored) {
            }
        }
        return disposed ? null : connection;
    }

    private PeerConnection open() {
        PeerConnection pc = requireConnection();
        if (pc == null || pc.signalingState() == PeerConnection.SignalingState.CLOSED) {
            throw new IllegalStateException("InvalidStateError: The RTCPeerConnection's signalingState is 'closed'.");
        }
        return pc;
    }

    void rememberTrack(MediaStreamTrack track) {
        if (track.isDisposed()) return;
        String id = track.id();
        synchronized (lock) {
            tracks.put(id, track);
        }
    }

    @Nullable
    MediaStreamTrack knownTrack(MediaStreamTrack track) {
        if (track.isDisposed()) return null;
        String id = track.id();
        MediaStreamTrack known;
        synchronized (lock) {
            known = tracks.get(id);
        }
        if (known == null || known == track) return known;
        if (known.isDisposed() || !known.kind().equals(track.kind())) return null;
        return known;
    }

    List<MediaStream> streamsFor(String receiverId) {
        synchronized (lock) {
            List<MediaStream> streams = receiverStreams.get(receiverId);
            return streams != null ? new ArrayList<>(streams) : Collections.emptyList();
        }
    }

    NSCRTCRtpSender wrapSender(RtpSender sender, boolean pin) {
        String id = sender.id();
        synchronized (lock) {
            NSCRTCRtpSender wrapper = senders.get(id);
            if (wrapper == null) {
                wrapper = new NSCRTCRtpSender(sender, id, this);
                senders.put(id, wrapper);
            } else {
                wrapper.update(sender);
            }
            if (pin && !wrapper.pinned) {
                wrapper.update(sender);
                wrapper.pinned = true;
            }
            return wrapper;
        }
    }

    NSCRTCRtpReceiver wrapReceiver(RtpReceiver receiver, boolean pin) {
        String id = receiver.id();
        synchronized (lock) {
            NSCRTCRtpReceiver wrapper = receivers.get(id);
            if (wrapper == null) {
                wrapper = new NSCRTCRtpReceiver(receiver, id, this);
                receivers.put(id, wrapper);
            } else {
                wrapper.update(receiver);
            }
            if (pin && !wrapper.pinned) {
                wrapper.update(receiver);
                wrapper.pinned = true;
            }
            return wrapper;
        }
    }

    NSCRTCRtpTransceiver wrapTransceiver(RtpTransceiver transceiver, boolean pin) {
        RtpSender sender = transceiver.getSender();
        RtpReceiver receiver = transceiver.getReceiver();
        // A transceiver's sender id is stable from creation; its mid is not.
        String id = sender.id();
        NSCRTCRtpTransceiver wrapper;
        synchronized (lock) {
            wrapper = transceivers.get(id);
            if (wrapper == null) {
                wrapper = new NSCRTCRtpTransceiver(transceiver, this);
                transceivers.put(id, wrapper);
            } else {
                wrapper.update(transceiver);
            }
            if (pin && !wrapper.pinned) {
                wrapper.pin(transceiver);
            }
        }
        wrapSender(sender, wrapper.pinned);
        wrapReceiver(receiver, wrapper.pinned);
        return wrapper;
    }

    public NSCRTCSessionDescription getLocalDescription() {
        PeerConnection connection = requireConnection();
        if (connection == null) return null;
        SessionDescription sdp = connection.getLocalDescription();
        if (sdp == null) return null;
        return NSCRTCSessionDescription.fromRTCSessionDescription(sdp);
    }

    public NSCRTCSessionDescription getRemoteDescription() {
        PeerConnection connection = requireConnection();
        if (connection == null) return null;
        SessionDescription sdp = connection.getRemoteDescription();
        if (sdp == null) return null;
        return NSCRTCSessionDescription.fromRTCSessionDescription(sdp);
    }

    public NSCRTCPeerConnectionState getConnectionState() {
        PeerConnection connection = requireConnection();
        if (connection == null) {
            return disposed ? NSCRTCPeerConnectionState.CLOSED : NSCRTCPeerConnectionState.NEW;
        }
        switch (connection.connectionState()) {
            case CONNECTING:
                return NSCRTCPeerConnectionState.CONNECTING;
            case CONNECTED:
                return NSCRTCPeerConnectionState.CONNECTED;
            case DISCONNECTED:
                return NSCRTCPeerConnectionState.DISCONNECTED;
            case FAILED:
                return NSCRTCPeerConnectionState.FAILED;
            case CLOSED:
                return NSCRTCPeerConnectionState.CLOSED;
            default:
                return NSCRTCPeerConnectionState.NEW;
        }
    }

    public String getIceConnectionState() {
        PeerConnection connection = requireConnection();
        if (connection == null) return disposed ? "closed" : "new";
        switch (connection.iceConnectionState()) {
            case CHECKING:
                return "checking";
            case CONNECTED:
                return "connected";
            case COMPLETED:
                return "completed";
            case FAILED:
                return "failed";
            case DISCONNECTED:
                return "disconnected";
            case CLOSED:
                return "closed";
            default:
                return "new";
        }
    }

    public String getIceGatheringState() {
        PeerConnection connection = requireConnection();
        if (connection == null) return disposed ? "complete" : "new";
        switch (connection.iceGatheringState()) {
            case GATHERING:
                return "gathering";
            case COMPLETE:
                return "complete";
            default:
                return "new";
        }
    }

    public String getSignalingState() {
        PeerConnection connection = requireConnection();
        if (connection == null) return disposed ? "closed" : "stable";
        switch (connection.signalingState()) {
            case HAVE_LOCAL_OFFER:
                return "have-local-offer";
            case HAVE_REMOTE_OFFER:
                return "have-remote-offer";
            case HAVE_LOCAL_PRANSWER:
                return "have-local-pranswer";
            case HAVE_REMOTE_PRANSWER:
                return "have-remote-pranswer";
            case CLOSED:
                return "closed";
            default:
                return "stable";
        }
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

    public static interface NSCOnIceCandidateErrorListener {
        public void onIceCandidateError(String address, int port, String url, int errorCode, String errorText);
    }

    public void setOnIceCandidateErrorListener(NSCOnIceCandidateErrorListener listener) {
        onIceCandidateErrorListener = listener;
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
            if (connection != null && !disposed) {
                connection.addIceCandidate(candidate.getIceCandidate());
            }
        });
    }

    public void addIceCandidate(NSCRTCIceCandidate candidate, CompletionListener listener) {
        executor.execute(() -> {
            if (connection == null || disposed || connection.signalingState() == PeerConnection.SignalingState.CLOSED) {
                MAIN.post(() -> listener.onError("InvalidStateError: The RTCPeerConnection's signalingState is 'closed'."));
                return;
            }
            connection.addIceCandidate(candidate.getIceCandidate(), new AddIceObserver() {
                @Override
                public void onAddSuccess() {
                    MAIN.post(listener::onSuccess);
                }

                @Override
                public void onAddFailure(String s) {
                    MAIN.post(() -> listener.onError(s));
                }
            });
        });
    }

    public NSCRTCRtpSender addTrack(NSCRTCMediaStreamTrack track, @Nullable List<String> streamIds) {
        PeerConnection pc = open();
        MediaStreamTrack mediaStreamTrack = track.getMediaStreamTrack();
        String trackId = mediaStreamTrack.id();
        for (RtpSender sender : refreshSenders(pc)) {
            MediaStreamTrack current = sender.track();
            if (current != null && !current.isDisposed() && current.id().equals(trackId)) {
                throw new IllegalStateException("InvalidAccessError: A sender already exists for the track.");
            }
        }
        rememberTrack(mediaStreamTrack);
        RtpSender sender;
        try {
            sender = pc.addTrack(mediaStreamTrack, streamIds != null ? streamIds : Collections.emptyList());
        } catch (IllegalStateException e) {
            throw new IllegalStateException("OperationError: Failed to add the track.");
        }
        return wrapSender(sender, false);
    }

    // getSenders() disposes the senders it returned last time.
    private List<RtpSender> refreshSenders(PeerConnection pc) {
        List<RtpSender> list = pc.getSenders();
        for (RtpSender sender : list) {
            String id = sender.id();
            NSCRTCRtpSender wrapper;
            synchronized (lock) {
                wrapper = senders.get(id);
            }
            if (wrapper != null) wrapper.update(sender);
        }
        return list;
    }

    public void removeTrack(NSCRTCRtpSender sender) {
        PeerConnection pc = open();
        NSCRTCRtpSender known;
        synchronized (lock) {
            known = senders.get(sender.getId());
        }
        if (known != sender) {
            throw new IllegalStateException("InvalidAccessError: The sender was not created by this connection.");
        }
        refreshSenders(pc);
        if (!pc.removeTrack(sender.getSender())) {
            throw new IllegalStateException("InvalidStateError: Failed to remove the track.");
        }
    }

    private static RtpTransceiver.RtpTransceiverInit transceiverInit(@Nullable NSCRTCRtpTransceiverDirection direction, @Nullable List<String> streamIds) {
        if (direction == NSCRTCRtpTransceiverDirection.STOPPED) {
            throw new IllegalArgumentException("TypeError: Invalid transceiver direction.");
        }
        RtpTransceiver.RtpTransceiverDirection nativeDirection = direction != null ? direction.toNative() : RtpTransceiver.RtpTransceiverDirection.SEND_RECV;
        return new RtpTransceiver.RtpTransceiverInit(nativeDirection, streamIds != null ? streamIds : Collections.emptyList());
    }

    public NSCRTCRtpTransceiver addTransceiver(NSCRTCMediaStreamTrack track, @Nullable NSCRTCRtpTransceiverDirection direction, @Nullable List<String> streamIds) {
        PeerConnection pc = open();
        RtpTransceiver.RtpTransceiverInit init = transceiverInit(direction, streamIds);
        MediaStreamTrack mediaStreamTrack = track.getMediaStreamTrack();
        rememberTrack(mediaStreamTrack);
        RtpTransceiver transceiver;
        try {
            transceiver = pc.addTransceiver(mediaStreamTrack, init);
        } catch (IllegalStateException e) {
            throw new IllegalStateException("OperationError: Failed to add the transceiver.");
        }
        return wrapTransceiver(transceiver, false);
    }

    public NSCRTCRtpTransceiver addTransceiver(String kind, @Nullable NSCRTCRtpTransceiverDirection direction, @Nullable List<String> streamIds) {
        MediaStreamTrack.MediaType type;
        if ("audio".equals(kind)) {
            type = MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO;
        } else if ("video".equals(kind)) {
            type = MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO;
        } else {
            throw new IllegalArgumentException("TypeError: Invalid media kind '" + kind + "'.");
        }
        PeerConnection pc = open();
        RtpTransceiver.RtpTransceiverInit init = transceiverInit(direction, streamIds);
        RtpTransceiver transceiver;
        try {
            transceiver = pc.addTransceiver(type, init);
        } catch (IllegalStateException e) {
            throw new IllegalStateException("OperationError: Failed to add the transceiver.");
        }
        return wrapTransceiver(transceiver, false);
    }

    public void restartIce() {
        PeerConnection pc = requireConnection();
        if (pc != null) pc.restartIce();
    }

    public void setConfiguration(NSCRTCConfiguration configuration) {
        PeerConnection pc = open();
        if (!pc.setConfiguration(configuration.getConfiguration())) {
            throw new IllegalStateException("InvalidModificationError: The configuration can't be applied.");
        }
        this.configuration = configuration;
    }

    public void close() {
        PeerConnection pc = requireConnection();
        if (pc != null) pc.close();
    }

    public static interface SdpCreateListener {
        public void onSuccess(NSCRTCSessionDescription description);

        public void onError(String error);
    }

    public static interface SdpSetListener {
        public void onSuccess();

        public void onError(String error);
    }

    public static interface CompletionListener {
        public void onSuccess();

        public void onError(String error);
    }

    public NSCRTCDataChannel createDataChannel(String label, NSCRTCDataChannelInit init) {
        PeerConnection connection = requireConnection();
        if (connection != null) {
            DataChannel channel = connection.createDataChannel(label, init.getInit());
            return channel != null ? new NSCRTCDataChannel(channel) : null;
        }
        return null;
    }

    public void dispose() {
        if (disposed) return;
        disposed = true;
        executor.execute(() -> {
            if (connection != null) {
                connection.dispose();
            }
        });
    }

    private MediaConstraints sdpConstraints(@Nullable NSCRTCMediaConstraints mediaConstraints) {
        if (mediaConstraints == null) return new MediaConstraints();
        if (!mediaConstraints.hasMandatory("OfferToReceiveVideo")) {
            mediaConstraints.mandatory.add(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveVideo", "true"));
        }

        if (!mediaConstraints.hasMandatory("OfferToReceiveAudio")) {
            mediaConstraints.mandatory.add(new NSCRTCMediaConstraints.KeyValue("OfferToReceiveAudio", "true"));
        }
        return mediaConstraints.getMediaConstraints();
    }

    private SdpObserver createObserver(SdpCreateListener listener) {
        return new SdpObserver() {
            @Override
            public void onCreateSuccess(SessionDescription sessionDescription) {
                MAIN.post(() -> listener.onSuccess(NSCRTCSessionDescription.fromRTCSessionDescription(sessionDescription)));
            }

            @Override
            public void onSetSuccess() {
            }

            @Override
            public void onCreateFailure(String s) {
                MAIN.post(() -> listener.onError(s));
            }

            @Override
            public void onSetFailure(String s) {
            }
        };
    }

    private SdpObserver setObserver(SdpSetListener listener) {
        return new SdpObserver() {
            @Override
            public void onCreateSuccess(SessionDescription sessionDescription) {
            }

            @Override
            public void onSetSuccess() {
                MAIN.post(listener::onSuccess);
            }

            @Override
            public void onCreateFailure(String s) {
            }

            @Override
            public void onSetFailure(String s) {
                MAIN.post(() -> listener.onError(s));
            }
        };
    }

    private boolean isUsable() {
        return connection != null && !disposed && connection.signalingState() != PeerConnection.SignalingState.CLOSED;
    }

    private static final String CLOSED_ERROR = "InvalidStateError: The RTCPeerConnection's signalingState is 'closed'.";

    /**
     * {@code null} constraints create a description with libwebrtc's defaults; otherwise
     * OfferToReceiveAudio/Video default to true.
     */
    public void createAnswer(@Nullable NSCRTCMediaConstraints mediaConstraints, SdpCreateListener listener) {
        executor.execute(() -> {
            if (!isUsable()) {
                MAIN.post(() -> listener.onError(CLOSED_ERROR));
                return;
            }
            connection.createAnswer(createObserver(listener), sdpConstraints(mediaConstraints));
        });
    }

    /** See {@link #createAnswer}. */
    public void createOffer(@Nullable NSCRTCMediaConstraints mediaConstraints, SdpCreateListener listener) {
        executor.execute(() -> {
            if (!isUsable()) {
                MAIN.post(() -> listener.onError(CLOSED_ERROR));
                return;
            }
            connection.createOffer(createObserver(listener), sdpConstraints(mediaConstraints));
        });
    }

    /** A {@code null} description sets an implicitly created offer or answer. */
    public void setLocalDescription(@Nullable NSCRTCSessionDescription sdp, SdpSetListener listener) {
        executor.execute(() -> {
            if (!isUsable()) {
                MAIN.post(() -> listener.onError(CLOSED_ERROR));
                return;
            }
            if (sdp == null) {
                connection.setLocalDescription(setObserver(listener));
            } else {
                connection.setLocalDescription(setObserver(listener), sdp.getSessionDescription());
            }
        });
    }

    public void setRemoteDescription(NSCRTCSessionDescription sdp, SdpSetListener listener) {
        executor.execute(() -> {
            if (!isUsable()) {
                MAIN.post(() -> listener.onError(CLOSED_ERROR));
                return;
            }
            connection.setRemoteDescription(setObserver(listener), sdp.getSessionDescription());
        });
    }

    public PeerConnection getConnection() {
        return connection;
    }

    public static interface StatsListener {
        public void onSuccess(String json);

        public void onError(String error);
    }

    private static RTCStatsCollectorCallback statsCallback(StatsListener listener) {
        return report -> {
            String json = NSCRTCStats.toJSON(report);
            MAIN.post(() -> listener.onSuccess(json));
        };
    }

    public void getStats(StatsListener listener) {
        executor.execute(() -> {
            if (connection == null || disposed) {
                postError(listener, CLOSED_ERROR);
                return;
            }
            connection.getStats(statsCallback(listener));
        });
    }

    static void postError(StatsListener listener, String error) {
        MAIN.post(() -> listener.onError(error));
    }

    // Not on the executor: getSenders()/getReceivers() there dispose the senders and receivers held here.
    void getStats(RtpSender sender, StatsListener listener) {
        PeerConnection pc = requireConnection();
        if (pc == null) {
            postError(listener, CLOSED_ERROR);
            return;
        }
        try {
            pc.getStats(sender, statsCallback(listener));
        } catch (IllegalStateException e) {
            postError(listener, "InvalidStateError: The sender is no longer usable.");
        }
    }

    void getStats(RtpReceiver receiver, StatsListener listener) {
        PeerConnection pc = requireConnection();
        if (pc == null) {
            postError(listener, CLOSED_ERROR);
            return;
        }
        try {
            pc.getStats(receiver, statsCallback(listener));
        } catch (IllegalStateException e) {
            postError(listener, "InvalidStateError: The receiver is no longer usable.");
        }
    }

    public List<NSCRTCRtpSender> getSenders() {
        List<NSCRTCRtpSender> list = new ArrayList<>();
        PeerConnection pc = requireConnection();
        if (pc == null) return list;
        for (RtpSender sender : pc.getSenders()) {
            list.add(wrapSender(sender, false));
        }
        return list;
    }

    public List<NSCRTCRtpReceiver> getReceivers() {
        List<NSCRTCRtpReceiver> list = new ArrayList<>();
        PeerConnection pc = requireConnection();
        if (pc == null) return list;
        for (RtpReceiver receiver : pc.getReceivers()) {
            list.add(wrapReceiver(receiver, false));
        }
        return list;
    }

    public List<NSCRTCRtpTransceiver> getTransceivers() {
        List<NSCRTCRtpTransceiver> list = new ArrayList<>();
        PeerConnection pc = requireConnection();
        if (pc == null) return list;
        for (RtpTransceiver transceiver : pc.getTransceivers()) {
            list.add(wrapTransceiver(transceiver, false));
        }
        return list;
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
