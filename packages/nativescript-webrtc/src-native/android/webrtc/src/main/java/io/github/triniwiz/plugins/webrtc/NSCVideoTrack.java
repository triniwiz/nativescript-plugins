package io.github.triniwiz.plugins.webrtc;

import org.webrtc.MediaStreamTrack;
import org.webrtc.VideoTrack;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCVideoTrack extends NSCRTCMediaStreamTrack {
    VideoTrack videoTrack;

    public NSCVideoTrack(VideoTrack track) {
        super(track);
        this.videoTrack = track;
    }

    public void setEnabled(boolean enabled) {
        videoTrack.setEnabled(enabled);
    }

    public VideoTrack getVideoTrack() {
        return videoTrack;
    }
}
