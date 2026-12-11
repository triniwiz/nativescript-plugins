package io.github.triniwiz.plugins.webrtc;

import org.webrtc.RtpReceiver;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpReceiver {
    private RtpReceiver rtpReceiver;

    public NSCRTCRtpReceiver(RtpReceiver rtpReceiver) {
        this.rtpReceiver = rtpReceiver;
    }

    public RtpReceiver getRtpReceiver() {
        return rtpReceiver;
    }
}
