package io.github.triniwiz.plugins.webrtc;

import android.content.Context;

import androidx.annotation.Nullable;

import org.webrtc.MediaStream;
import org.webrtc.MediaStreamTrack;
import org.webrtc.RtpReceiver;

import java.util.ArrayList;
import java.util.List;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpReceiver {
    private volatile RtpReceiver rtpReceiver;
    private final String id;
    @Nullable
    private final NSCRTCPeerConnection owner;
    volatile boolean pinned;

    public NSCRTCRtpReceiver(RtpReceiver rtpReceiver) {
        this(rtpReceiver, rtpReceiver.id(), null);
    }

    NSCRTCRtpReceiver(RtpReceiver rtpReceiver, String id, @Nullable NSCRTCPeerConnection owner) {
        this.rtpReceiver = rtpReceiver;
        this.id = id;
        this.owner = owner;
    }

    void update(RtpReceiver receiver) {
        if (!pinned) this.rtpReceiver = receiver;
    }

    public RtpReceiver getRtpReceiver() {
        return rtpReceiver;
    }

    public String getId() {
        return id;
    }

    @Nullable
    public NSCRTCMediaStreamTrack getTrack() {
        MediaStreamTrack track = rtpReceiver.track();
        if (track == null) return null;
        if (owner != null) {
            MediaStreamTrack known = owner.knownTrack(track);
            if (known != null) return NSCRTCMediaStreamTrack.wrap(known);
        }
        return track.isDisposed() ? null : NSCRTCMediaStreamTrack.wrap(track);
    }

    public List<NSCRTCMediaStream> getStreams() {
        List<NSCRTCMediaStream> list = new ArrayList<>();
        if (owner != null) {
            for (MediaStream stream : owner.streamsFor(id)) {
                list.add(new NSCRTCMediaStream(stream));
            }
        }
        return list;
    }

    public void getStats(NSCRTCPeerConnection.StatsListener listener) {
        if (owner == null) {
            NSCRTCPeerConnection.postError(listener, "InvalidStateError: The receiver has no peer connection.");
            return;
        }
        owner.getStats(rtpReceiver, listener);
    }

    @Nullable
    public static String getCapabilities(Context context, String kind) {
        return NSCRTCRtpCapabilities.toJSON(context, kind, false);
    }

    public NSCRTCRtpParameters getParameters() {
        MediaStreamTrack track = rtpReceiver.track();
        String kind = track != null && !track.isDisposed() ? track.kind() : null;
        return new NSCRTCRtpParameters(rtpReceiver.getParameters(), kind);
    }
}
