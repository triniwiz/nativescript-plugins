package io.github.triniwiz.plugins.webrtc;

import org.webrtc.MediaStreamTrack;

/**
 * Created by triniwiz on 2019-05-23
 */
public class NSCRTCMediaTrackSettings {
    private final MediaStreamTrack track;
    private final String type;

    NSCRTCMediaTrackSettings(MediaStreamTrack track, String type) {
        this.track = track;
        this.type = type;
    }

    private NSCRTCMediaDevices.NSCCapturer getCapturer() {
        NSCRTCMediaSource source = NSCRTCMediaSource.of(track);
        return source != null ? source.liveCapturer() : null;
    }

    private boolean isVideo() {
        return type.equals("video");
    }

    public int getWidth() {
        if (isVideo()) {
            if (getCapturer() != null) {
                return getCapturer().getWidth();
            }
            return 0;
        }
        return 0;
    }

    public int getHeight() {
        if (isVideo()) {
            if (getCapturer() != null) {
                return getCapturer().getHeight();
            }
            return 0;
        }
        return 0;
    }

    public int getFrameRate() {
        if (isVideo()) {
            if (getCapturer() != null) {
                return getCapturer().getFrameRate();
            }
            return 0;
        }
        return 0;
    }

    public int getAspectRatio() {
        if (isVideo()) {
            if (getCapturer() != null) {
                return getCapturer().getAspectRatio();
            }
            return 0;
        }
        return 0;
    }

    public String facingMode() {
        if (isVideo()) {
            if (getCapturer() != null) {
                return getCapturer().getPosition();
            }
            return "";
        }
        return "";
    }
}
