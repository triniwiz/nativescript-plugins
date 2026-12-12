package io.github.triniwiz.plugins.webrtc;

import android.os.Handler;
import android.os.Looper;

import org.webrtc.CameraVideoCapturer;
import org.webrtc.VideoTrack;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCVideoTrack extends NSCRTCMediaStreamTrack {
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    VideoTrack videoTrack;
    NSCRTCMediaTrackSettings settings;

    public NSCRTCVideoTrack(VideoTrack track) {
        super(track);
        this.videoTrack = track;
        settings = new NSCRTCMediaTrackSettings(videoTrack.id(), "video");
    }

    private NSCRTCMediaDevices.NSCCapturer localCapturer() {
        NSCRTCMediaDevices.NSCCapturer capturer = NSCRTCMediaDevices.videoTrackcapturerMap.get(videoTrack.id());
        return capturer != null && capturer.getTrack() == videoTrack ? capturer : null;
    }

    @Override
    public void stop() {
        super.stop();
        NSCRTCMediaDevices.NSCCapturer capturer = localCapturer();
        if (capturer != null) {
            NSCRTCMediaDevices.videoTrackcapturerMap.remove(videoTrack.id());
            NSCRTCPeerConnection.executor.execute(capturer::release);
        }
    }

    public NSCRTCMediaTrackSettings getSettings() {
        return settings;
    }

    public void setEnabled(boolean enabled) {
        videoTrack.setEnabled(enabled);
    }

    public VideoTrack getVideoTrack() {
        return videoTrack;
    }

    public void applyConstraints(NSCRTCMediaTrackConstraints constraints, NSCRTCMediaStreamTrackListener listener) {
        NSCRTCMediaDevices.NSCCapturer capturer = localCapturer();
        if (capturer == null || capturer.getCapturer() == null) {
            MAIN.post(listener::onSuccess);
            return;
        }
        Integer width = constraints.getInt("width");
        Integer height = constraints.getInt("height");
        Integer frameRate = constraints.getInt("frameRate");
        if (width != null || height != null || frameRate != null) {
            int w = width != null ? width : capturer.getWidth();
            int h = height != null ? height : capturer.getHeight();
            int f = frameRate != null ? frameRate : capturer.getFrameRate();
            capturer.getCapturer().changeCaptureFormat(w, h, f);
            capturer.setWidth(w);
            capturer.setHeight(h);
            capturer.setFrameRate(f);
            capturer.setAspectRatio(h > 0 ? w / h : 0);
        }
        String facingMode = constraints.getFacingMode();
        if (facingMode == null || facingMode.equals(capturer.getPosition())) {
            MAIN.post(listener::onSuccess);
            return;
        }
        boolean useFrontCamera = !facingMode.equals("environment");
        capturer.getCapturer().switchCamera(new CameraVideoCapturer.CameraSwitchHandler() {
            @Override
            public void onCameraSwitchDone(boolean isFrontCamera) {
                capturer.setPosition(useFrontCamera ? "user" : "environment");
                MAIN.post(listener::onSuccess);
            }

            @Override
            public void onCameraSwitchError(String s) {
                MAIN.post(() -> listener.onError("OverconstrainedError: " + s));
            }
        });
    }
}
