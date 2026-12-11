package io.github.triniwiz.plugins.webrtc;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCDataChannelEvent {
    public NSCRTCDataChannel channel;

    NSCRTCDataChannelEvent(NSCRTCDataChannel channel) {
        this.channel = channel;
    }
}
