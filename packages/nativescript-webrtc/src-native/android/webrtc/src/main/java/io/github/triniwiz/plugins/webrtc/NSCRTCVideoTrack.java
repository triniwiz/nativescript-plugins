package io.github.triniwiz.plugins.webrtc;

import android.util.Log;

import org.webrtc.CameraVideoCapturer;
import org.webrtc.VideoTrack;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCVideoTrack extends NSCRTCMediaStreamTrack {
    VideoTrack videoTrack;
    NSCRTCMediaTrackSettings settings;
    public NSCRTCVideoTrack(VideoTrack track) {
        super(track);
        this.videoTrack = track;
        settings = new NSCRTCMediaTrackSettings(videoTrack.id(), "video");
    }

    public void stop() {
        videoTrack.setEnabled(false);
    }

    public NSCRTCMediaTrackSettings getSettings(){
        return settings;
    }

    public void setEnabled(boolean enabled) {
        videoTrack.setEnabled(enabled);
    }

    public VideoTrack getVideoTrack() {
        return videoTrack;
    }

    public void applyConstraints(NSCRTCMediaTrackConstraints constraints, NSCRTCMediaStreamTrackListener listener) {
        if (constraints.getFacingMode() != null) {
            String facingMode = constraints.getFacingMode();
            boolean useFrontCamera = facingMode == null || !facingMode.equals("environment");
            NSCRTCMediaDevices.NSCCapturer capturer = NSCRTCMediaDevices.videoTrackcapturerMap.get(videoTrack.id());
            if (capturer != null) {
                if (!capturer.getPosition().equals(constraints.getFacingMode())) {
                    if (capturer.getCapturer() != null) {
                        capturer.getCapturer().switchCamera(new CameraVideoCapturer.CameraSwitchHandler() {
                            @Override
                            public void onCameraSwitchDone(boolean b) {
                                capturer.setPosition(useFrontCamera ? "user" : "environment");
                                NSCRTCMediaDevices.videoTrackcapturerMap.put(videoTrack.id(), capturer);
                                listener.onSuccess();
                            }

                            @Override
                            public void onCameraSwitchError(String s) {
                                listener.onError(s);
                            }
                        });
                    }
                }

            }
        }
    }
}
