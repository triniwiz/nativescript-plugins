package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import org.webrtc.RtpTransceiver;

/**
 * Created by triniwiz on 1/17/19
 */
public enum NSCRTCRtpTransceiverDirection {
    INACTIVE("inactive"),
    RECV_ONLY("recvonly"),
    SEND_ONLY("sendonly"),
    SEND_RECV("sendrecv"),
    STOPPED("stopped");
    private final String direction;

    NSCRTCRtpTransceiverDirection(String direction) {
        this.direction = direction;
    }

    public String getValue() {
        return direction;
    }

    @Nullable
    public static NSCRTCRtpTransceiverDirection fromValue(@Nullable String value) {
        if (value == null) return null;
        for (NSCRTCRtpTransceiverDirection d : values()) {
            if (d.direction.equals(value)) return d;
        }
        return null;
    }

    @Nullable
    static NSCRTCRtpTransceiverDirection fromNative(@Nullable RtpTransceiver.RtpTransceiverDirection direction) {
        if (direction == null) return null;
        switch (direction) {
            case SEND_RECV:
                return SEND_RECV;
            case SEND_ONLY:
                return SEND_ONLY;
            case RECV_ONLY:
                return RECV_ONLY;
            case STOPPED:
                return STOPPED;
            default:
                return INACTIVE;
        }
    }

    RtpTransceiver.RtpTransceiverDirection toNative() {
        switch (this) {
            case SEND_RECV:
                return RtpTransceiver.RtpTransceiverDirection.SEND_RECV;
            case SEND_ONLY:
                return RtpTransceiver.RtpTransceiverDirection.SEND_ONLY;
            case RECV_ONLY:
                return RtpTransceiver.RtpTransceiverDirection.RECV_ONLY;
            case STOPPED:
                return RtpTransceiver.RtpTransceiverDirection.STOPPED;
            default:
                return RtpTransceiver.RtpTransceiverDirection.INACTIVE;
        }
    }
}
