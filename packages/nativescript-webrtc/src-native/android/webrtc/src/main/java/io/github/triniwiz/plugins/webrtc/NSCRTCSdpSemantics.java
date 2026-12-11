package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/18/19
 */
public enum NSCRTCSdpSemantics {
    PLAN_B("plan-b"),
    UNIFIED_PLAN("unified-plan");
    private final String plan;

    NSCRTCSdpSemantics(String plan) {
        this.plan = plan;
    }

    @Override
    public String toString() {
        return this.plan;
    }
}
