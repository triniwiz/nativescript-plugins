package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/7/19
 */
public enum NSCRTCIceTransportPolicy {
    ALL("all"),
    PUBLIC("public"),
    RELAY("relay");
    private final String policy;
    NSCRTCIceTransportPolicy(final String policy){
        this.policy = policy;
    }

    @Override
    public String toString() {
        return policy;
    }
}
