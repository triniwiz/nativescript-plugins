package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/17/19
 */
public enum NSCRTCRtpTransceiverDirection {
    INACTIVE("inactive"),
    RECV_ONLY("recvonly"),
    SEND_ONLY("sendonly"),
    SEND_RECV("sendrecv");
    private final String direction;

    NSCRTCRtpTransceiverDirection(String direction) {
        this.direction = direction;
    }
}
