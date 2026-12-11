package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/8/19
 */
public enum NSCRTCSdpType {
    ANSWER("answer"),
    OFFER("offer"),
    PRANSWER("pranswer"),
    ROLLBACK("rollback");

    private String type;

    NSCRTCSdpType(String type) {
        this.type = type;
    }

    @Override
    public String toString() {
        return type;
    }
}
