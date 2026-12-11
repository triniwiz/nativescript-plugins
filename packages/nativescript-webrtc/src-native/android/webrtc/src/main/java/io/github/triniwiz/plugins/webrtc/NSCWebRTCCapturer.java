package io.github.triniwiz.plugins.webrtc;

import android.content.Context;
import android.content.pm.PackageManager;
import androidx.annotation.Nullable;
import androidx.core.content.ContextCompat;

import org.webrtc.CameraEnumerationAndroid;
import org.webrtc.CameraVideoCapturer;
import org.webrtc.SurfaceTextureHelper;
import org.webrtc.VideoSource;

/**
 * Created by Osei Fortune on 8/15/18
 */
public class NSCWebRTCCapturer {
    private CameraVideoCapturer videoCapturer;
    private VideoSource videoSource;
    private CameraEnumerationAndroid.CaptureFormat format;
    private NSCWebRTC webRTC;

    public boolean hasPermission(Context context) {
        return (ContextCompat.checkSelfPermission(context, android.Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) && (ContextCompat.checkSelfPermission(context, android.Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED);
    }


    public NSCWebRTCCapturer(NSCWebRTC webRTC, CameraVideoCapturer videoCapturer) {
        this.videoCapturer = videoCapturer;
        this.webRTC = webRTC;
    }

    public void startVideo(Context context) {
        videoCapturer.initialize(SurfaceTextureHelper.create("nscWebRTCVideoCapturer", NSCWebRTCEglUtils.getRootEglBaseContext()), context, videoSource.getCapturerObserver());
        videoCapturer.startCapture(format.width, format.height, format.framerate.max);
    }

    public void setVideoSource(VideoSource videoSource) {
        this.videoSource = videoSource;
    }

    public void setFormat(CameraEnumerationAndroid.CaptureFormat format) {
        this.format = format;
    }

    public void stopVideo() {
        try {
            videoCapturer.stopCapture();
        } catch (InterruptedException e) {

        }
    }

    public void toggleCamera() {
        videoCapturer.switchCamera(new CameraVideoCapturer.CameraSwitchHandler() {
            @Override
            public void onCameraSwitchDone(boolean b) {
                if (webRTC != null && webRTC.getListener() != null) {
                    webRTC.getListener().webRTCClientOnCameraSwitchDone(webRTC, b);
                }
            }

            @Override
            public void onCameraSwitchError(String s) {
                if (webRTC != null && webRTC.getListener() != null) {
                    webRTC.getListener().webRTCClientOnCameraSwitchError(webRTC, s);
                }
            }
        });
    }

}
