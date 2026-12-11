package io.github.triniwiz.plugins.webrtc;

import org.webrtc.RtpParameters;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpParameters {
    RtpParameters parameters;

    public NSCRTCRtpParameters(RtpParameters parameters) {
        this.parameters = parameters;
    }

    public RtpParameters getParameters() {
        return parameters;
    }
}
