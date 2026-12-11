package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import java.util.HashMap;
import java.util.Map;

/**
 * Created by triniwiz on 1/9/19
 */
public class NSCRTCMediaTrackConstraints {
    private Map<String, Object> constraints;

    public NSCRTCMediaTrackConstraints(@Nullable Map<String, Object> constraints) {
        if (constraints != null) {
            this.constraints = constraints;
        } else {
            this.constraints = new HashMap<>();
        }
    }

    public void setFacingMode(String mode) {
        constraints.put("facingMode", mode);
    }

    public String getFacingMode() {
        return (String) constraints.get("facingMode");
    }
}
