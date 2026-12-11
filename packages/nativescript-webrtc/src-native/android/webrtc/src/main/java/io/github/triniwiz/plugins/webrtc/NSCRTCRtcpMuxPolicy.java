package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/7/19
 */
public enum NSCRTCRtcpMuxPolicy {
    NEGOTIATE("negotiate"),
    REQUIRE("require");

    private final String policy;

    NSCRTCRtcpMuxPolicy(final String policy) {
        this.policy = policy;
    }

    @Override
    public String toString() {
        return policy;
    }
}
