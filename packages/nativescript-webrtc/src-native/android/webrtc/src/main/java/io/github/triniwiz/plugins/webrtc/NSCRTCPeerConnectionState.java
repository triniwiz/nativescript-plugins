package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/8/19
 */
public enum NSCRTCPeerConnectionState {
    NEW("new"),
    CONNECTING("connecting"),
    CONNECTED("connected"),
    DISCONNECTED("disconnected"),
    FAILED("failed"),
    CLOSED("closed");
    private String state;

    NSCRTCPeerConnectionState(String state) {
        this.state = state;
    }

    @Override
    public String toString() {
        return state;
    }
}
