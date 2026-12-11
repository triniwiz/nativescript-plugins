package io.github.triniwiz.plugins.webrtc;

import org.webrtc.MediaStreamTrack;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCMediaStreamTrack {
    private MediaStreamTrack mediaStreamTrack;
    private NSCRTCMediaTrackSettings mediaTrackSettings;

    public NSCRTCMediaStreamTrack(MediaStreamTrack track) {
        mediaStreamTrack = track;
        mediaTrackSettings = new NSCRTCMediaTrackSettings(track.id(), track.kind());
    }

    public static interface NSCRTCMediaStreamTrackListener {
        public void onSuccess();

        public void onError(String error);
    }

    public NSCRTCMediaTrackSettings getSettings() {
        return mediaTrackSettings;
    }

    public String getId() {
        return mediaStreamTrack.id();
    }

    public boolean getEnabled() {
        return mediaStreamTrack.enabled();
    }

    public String getKind() {
        return mediaStreamTrack.kind();
    }

    public boolean getMute() {
        return mediaStreamTrack.enabled();
    }

    public void setEnabled(boolean enabled) {
        mediaStreamTrack.setEnabled(enabled);
    }

    public void dispose() {
        mediaStreamTrack.dispose();
    }

    public String getReadyState() {
        switch (mediaStreamTrack.state()) {
            case LIVE:
                return "live";
            default:
                return "ended";
        }
    }

    public MediaStreamTrack getMediaStreamTrack() {
        return mediaStreamTrack;
    }
}
