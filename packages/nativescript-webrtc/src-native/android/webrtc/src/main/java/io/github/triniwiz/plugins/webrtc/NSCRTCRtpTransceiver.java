package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import org.webrtc.RtpTransceiver;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpTransceiver {
    private volatile RtpTransceiver rtpTransceiver;
    @Nullable
    private final NSCRTCPeerConnection owner;
    volatile boolean pinned;

    public NSCRTCRtpTransceiver(RtpTransceiver rtpTransceiver) {
        this(rtpTransceiver, null);
    }

    NSCRTCRtpTransceiver(RtpTransceiver rtpTransceiver, @Nullable NSCRTCPeerConnection owner) {
        this.rtpTransceiver = rtpTransceiver;
        this.owner = owner;
    }

    void update(RtpTransceiver transceiver) {
        if (!pinned) this.rtpTransceiver = transceiver;
    }

    void pin(RtpTransceiver transceiver) {
        this.rtpTransceiver = transceiver;
        pinned = true;
    }

    public RtpTransceiver getRtpTransceiver() {
        return rtpTransceiver;
    }

    public NSCRTCRtpTransceiverDirection getDirection() {
        try {
            NSCRTCRtpTransceiverDirection direction = NSCRTCRtpTransceiverDirection.fromNative(rtpTransceiver.getDirection());
            return direction != null ? direction : NSCRTCRtpTransceiverDirection.INACTIVE;
        } catch (IllegalStateException e) {
            return NSCRTCRtpTransceiverDirection.STOPPED;
        }
    }

    public void setDirection(NSCRTCRtpTransceiverDirection direction) {
        if (direction == null || direction == NSCRTCRtpTransceiverDirection.STOPPED) {
            throw new IllegalArgumentException("TypeError: Invalid transceiver direction.");
        }
        if (getStopped()) {
            throw new IllegalStateException("InvalidStateError: The transceiver is stopped.");
        }
        if (!rtpTransceiver.setDirection(direction.toNative())) {
            throw new IllegalStateException("InvalidStateError: Failed to set the transceiver direction.");
        }
    }

    @Nullable
    public NSCRTCRtpTransceiverDirection getCurrentDirection() {
        try {
            return NSCRTCRtpTransceiverDirection.fromNative(rtpTransceiver.getCurrentDirection());
        } catch (IllegalStateException e) {
            return null;
        }
    }

    @Nullable
    public String getMid() {
        try {
            return rtpTransceiver.getMid();
        } catch (IllegalStateException e) {
            return null;
        }
    }

    public NSCRTCRtpReceiver getReceiver() {
        if (owner != null) return owner.wrapReceiver(rtpTransceiver.getReceiver(), pinned);
        return new NSCRTCRtpReceiver(rtpTransceiver.getReceiver());
    }

    public NSCRTCRtpSender getSender() {
        if (owner != null) return owner.wrapSender(rtpTransceiver.getSender(), pinned);
        return new NSCRTCRtpSender(rtpTransceiver.getSender());
    }

    public boolean getStopped() {
        try {
            return rtpTransceiver.isStopped();
        } catch (IllegalStateException e) {
            return true;
        }
    }

    public void stop() {
        if (!getStopped()) rtpTransceiver.stopStandard();
    }
}
