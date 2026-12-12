package io.github.triniwiz.plugins.webrtc;

import android.content.Context;

import androidx.annotation.Nullable;

import org.webrtc.DtmfSender;
import org.webrtc.MediaStreamTrack;
import org.webrtc.RtpParameters;
import org.webrtc.RtpSender;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpSender {
    // PeerConnection.getSenders()/getTransceivers() dispose the objects they returned before,
    // so the owning connection swaps in the fresh one.
    private volatile RtpSender sender;
    private final String id;
    @Nullable
    private final NSCRTCPeerConnection owner;
    volatile boolean pinned;

    public NSCRTCRtpSender(RtpSender sender) {
        this(sender, sender.id(), null);
    }

    NSCRTCRtpSender(RtpSender sender, String id, @Nullable NSCRTCPeerConnection owner) {
        this.sender = sender;
        this.id = id;
        this.owner = owner;
    }

    void update(RtpSender sender) {
        if (!pinned) this.sender = sender;
    }

    public RtpSender getSender() {
        return sender;
    }

    @Nullable
    public NSCRTCDTMFSender getDtmf() {
        try {
            DtmfSender dtmf = sender.dtmf();
            return dtmf != null ? new NSCRTCDTMFSender(dtmf) : null;
        } catch (IllegalStateException e) {
            return null;
        }
    }

    public String getId() {
        return id;
    }

    public void dispose() {
        sender.dispose();
    }

    @Nullable
    public NSCRTCMediaStreamTrack getTrack() {
        MediaStreamTrack track = sender.track();
        if (track == null) return null;
        if (owner != null) {
            MediaStreamTrack known = owner.knownTrack(track);
            if (known != null) return NSCRTCMediaStreamTrack.wrap(known);
        }
        return track.isDisposed() ? null : NSCRTCMediaStreamTrack.wrap(track);
    }

    public void getStats(NSCRTCPeerConnection.StatsListener listener) {
        if (owner == null) {
            NSCRTCPeerConnection.postError(listener, "InvalidStateError: The sender has no peer connection.");
            return;
        }
        owner.getStats(sender, listener);
    }

    @Nullable
    public static String getCapabilities(Context context, String kind) {
        return NSCRTCRtpCapabilities.toJSON(context, kind, true);
    }

    public NSCRTCRtpParameters getParameters() {
        MediaStreamTrack track = sender.track();
        String kind = track != null && !track.isDisposed() ? track.kind() : null;
        return new NSCRTCRtpParameters(sender.getParameters(), kind);
    }

    public void setParameters(String json) {
        RtpParameters parameters = sender.getParameters();
        NSCRTCRtpParameters.applyEncodings(parameters, json);
        if (!sender.setParameters(parameters)) {
            throw new IllegalStateException("InvalidModificationError: Failed to set the sender parameters.");
        }
    }

    public void replaceTrack(@Nullable NSCRTCMediaStreamTrack track) {
        MediaStreamTrack next = track != null ? track.getMediaStreamTrack() : null;
        if (next != null && owner != null) owner.rememberTrack(next);
        if (!sender.setTrack(next, false)) {
            throw new IllegalStateException("InvalidModificationError: Failed to replace the sender's track.");
        }
    }
}
