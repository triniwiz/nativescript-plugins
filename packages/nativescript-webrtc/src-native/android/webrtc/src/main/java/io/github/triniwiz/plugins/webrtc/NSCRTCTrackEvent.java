package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import java.util.List;

/**
 * Created by triniwiz on 1/8/19
 */
public class NSCRTCTrackEvent {
    private NSCRTCRtpReceiver receiver;
    private List<NSCRTCMediaStream> streams;
    private NSCRTCMediaStreamTrack mediaTrack;
    private NSCRTCRtpTransceiver transceiver;

    NSCRTCTrackEvent(NSCRTCRtpReceiver receiver, List<NSCRTCMediaStream> streams, @Nullable NSCRTCMediaStreamTrack mediaTrack, @Nullable NSCRTCRtpTransceiver transceiver) {
        this.receiver = receiver;
        this.streams = streams;
        this.mediaTrack = mediaTrack;
        this.transceiver = transceiver;
    }

    public NSCRTCMediaStreamTrack getMediaTrack() {
        return mediaTrack;
    }

    public NSCRTCRtpReceiver getReceiver() {
        return receiver;
    }

    public NSCRTCRtpTransceiver getTransceiver() {
        return transceiver;
    }

    public List<NSCRTCMediaStream> getStreams() {
        return streams;
    }

}
