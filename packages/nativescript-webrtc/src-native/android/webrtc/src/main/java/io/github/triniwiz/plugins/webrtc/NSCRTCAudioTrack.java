package io.github.triniwiz.plugins.webrtc;

import org.webrtc.AudioTrack;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCAudioTrack extends NSCRTCMediaStreamTrack {
    AudioTrack audioTrack;

    NSCRTCAudioTrack(AudioTrack track) {
        super(track);
        audioTrack = track;
    }

    public void stop() {
        audioTrack.setEnabled(false);
    }

    public void setEnabled(boolean enabled) {
        audioTrack.setEnabled(enabled);
    }

    public void setVolume(double volume) {
        audioTrack.setVolume(volume);
    }

    public AudioTrack getAudioTrack() {
        return audioTrack;
    }

    public void applyConstraints(NSCRTCMediaTrackConstraints constraints, NSCRTCMediaStreamTrackListener listener) {
        listener.onSuccess();
    }
}
