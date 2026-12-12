package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import org.webrtc.AudioTrack;
import org.webrtc.MediaStreamTrack;
import org.webrtc.VideoTrack;

import java.util.Collections;
import java.util.Map;
import java.util.Set;
import java.util.WeakHashMap;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCMediaStreamTrack {
    // Keyed by the Java track object: a loopback remote track shares the local track's id.
    static final Map<MediaStreamTrack, String> labels = Collections.synchronizedMap(new WeakHashMap<>());
    static final Set<MediaStreamTrack> ended = Collections.synchronizedSet(Collections.newSetFromMap(new WeakHashMap<>()));

    private MediaStreamTrack mediaStreamTrack;
    private NSCRTCMediaTrackSettings mediaTrackSettings;

    public NSCRTCMediaStreamTrack(MediaStreamTrack track) {
        mediaStreamTrack = track;
        mediaTrackSettings = new NSCRTCMediaTrackSettings(track.id(), track.kind());
    }

    @Nullable
    public static NSCRTCMediaStreamTrack wrap(@Nullable MediaStreamTrack track) {
        if (track == null) return null;
        if (track instanceof VideoTrack) return new NSCRTCVideoTrack((VideoTrack) track);
        if (track instanceof AudioTrack) return new NSCRTCAudioTrack((AudioTrack) track);
        return new NSCRTCMediaStreamTrack(track);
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

    public String getLabel() {
        String label = labels.get(mediaStreamTrack);
        return label != null ? label : "";
    }

    public boolean getMute() {
        return false;
    }

    public void setEnabled(boolean enabled) {
        mediaStreamTrack.setEnabled(enabled);
    }

    public void stop() {
        if (mediaStreamTrack.isDisposed()) return;
        ended.add(mediaStreamTrack);
        mediaStreamTrack.setEnabled(false);
    }

    public void dispose() {
        mediaStreamTrack.dispose();
    }

    public String getReadyState() {
        if (mediaStreamTrack.isDisposed() || ended.contains(mediaStreamTrack)) return "ended";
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
