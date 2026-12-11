package io.github.triniwiz.plugins.webrtc;

import org.webrtc.RtpSender;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpSender {
    private RtpSender sender;

    public NSCRTCRtpSender(RtpSender sender) {
        this.sender = sender;
    }

    public RtpSender getSender() {
        return sender;
    }

    public NSCRTCDTMFSender getDtmf() {
        return new NSCRTCDTMFSender(sender.dtmf());
    }

    public String getId() {
        return sender.id();
    }

    public void dispose() {
        sender.dispose();
    }

    public NSCRTCMediaStreamTrack getTrack() {
        return new NSCRTCMediaStreamTrack(sender.track());
    }

    public NSCRTCRtpParameters getParameters() {
        return new NSCRTCRtpParameters(sender.getParameters());
    }

    public void replaceTrack(NSCRTCMediaStreamTrack track) {
        sender.setTrack(track.getMediaStreamTrack(), false);
    }
}
