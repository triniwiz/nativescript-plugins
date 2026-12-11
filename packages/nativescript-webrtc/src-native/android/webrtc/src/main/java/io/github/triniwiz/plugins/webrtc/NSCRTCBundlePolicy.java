package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/7/19
 */
public enum NSCRTCBundlePolicy {
    BALANCED("balanced"),
    MAX_COMPAT("max-compat"),
    MAX_BUNDLE("max-bundle");

    private final String policy;


    NSCRTCBundlePolicy(final String policy){
        this.policy = policy;
    }

    @Override
    public String toString() {
        return policy;
    }
}