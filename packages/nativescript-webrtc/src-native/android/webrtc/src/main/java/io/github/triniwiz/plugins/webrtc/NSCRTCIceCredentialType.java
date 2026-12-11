package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/7/19
 */
public enum NSCRTCIceCredentialType {
    PASSWORD("password"),
    TOKEN("token");

    private final String type;

    NSCRTCIceCredentialType(final String type){
        this.type = type;
    }

    @Override
    public String toString() {
        return type;
    }
}
