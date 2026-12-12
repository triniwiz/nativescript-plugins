package io.github.triniwiz.plugins.webrtc;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.Build;
import android.util.DisplayMetrics;
import android.os.Handler;
import android.os.Looper;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.core.content.ContextCompat;

import com.google.gson.Gson;

import org.webrtc.AudioSource;
import org.webrtc.AudioTrack;
import org.webrtc.Camera1Enumerator;
import org.webrtc.Camera2Enumerator;
import org.webrtc.CameraEnumerationAndroid;
import org.webrtc.CameraEnumerator;
import org.webrtc.CameraVideoCapturer;
import org.webrtc.CapturerObserver;
import org.webrtc.MediaConstraints;
import org.webrtc.MediaStream;
import org.webrtc.PeerConnectionFactory;
import org.webrtc.ScreenCapturerAndroid;
import org.webrtc.Size;
import org.webrtc.SurfaceTextureHelper;
import org.webrtc.VideoCapturer;
import org.webrtc.VideoFrame;
import org.webrtc.VideoProcessor;
import org.webrtc.VideoSink;
import org.webrtc.VideoSource;
import org.webrtc.VideoTrack;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Created by triniwiz on 1/8/19
 */
public class NSCRTCMediaDevices {
    private static final int DEFAULT_HEIGHT = 480;
    private static final int DEFAULT_WIDTH = 640;
    private static final int DEFAULT_FPS = 15;
    public static final int WEBRTC_SCREEN_PERMISSIONS_REQUEST_CODE = 5179;
    static final String AUDIO_DEVICE_ID = "audio-1";
    static final String AUDIO_LABEL = "Audio";
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    static Map<String, CameraVideoCapturer> capturerMap = new HashMap<>();
    static Map<String, NSCCapturer> videoTrackcapturerMap = new HashMap<>();

    public static interface GetUserMediaListener {
        public void onSuccess(NSCRTCMediaStream mediaStream);

        public void onError(String error);
    }

    static class NSCCapturer {
        private CameraVideoCapturer capturer;
        private String position;
        private int width;
        private int height;
        private int frameRate;
        private int aspectRatio;
        private VideoTrack track;
        private SurfaceTextureHelper surfaceTextureHelper;

        NSCCapturer(CameraVideoCapturer capturer, String position) {
            this.capturer = capturer;
            this.position = position;
        }

        public CameraVideoCapturer getCapturer() {
            return capturer;
        }

        public String getPosition() {
            return position;
        }

        public void setPosition(String position) {
            this.position = position;
        }

        public void setWidth(int width) {
            this.width = width;
        }

        public int getWidth() {
            return width;
        }

        public void setHeight(int height) {
            this.height = height;
        }

        public int getHeight() {
            return height;
        }

        public void setAspectRatio(int aspectRatio) {
            this.aspectRatio = aspectRatio;
        }

        public int getAspectRatio() {
            return aspectRatio;
        }

        public void setFrameRate(int frameRate) {
            this.frameRate = frameRate;
        }

        public int getFrameRate() {
            return frameRate;
        }

        VideoTrack getTrack() {
            return track;
        }

        void release() {
            try {
                capturer.stopCapture();
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            capturer.dispose();
            capturerMap.remove(capturer.toString());
            if (surfaceTextureHelper != null) {
                surfaceTextureHelper.dispose();
                surfaceTextureHelper = null;
            }
        }
    }

    public static void stopCapturers() {
        for (NSCCapturer entry : videoTrackcapturerMap.values()) {
            entry.getCapturer().dispose();
        }
        videoTrackcapturerMap.clear();
    }

    /** Web-style constraint values: a plain value, `{ exact, ideal, max, min }` or a list (first entry). */
    @Nullable
    static Object constraintValue(@Nullable Map<String, Object> constraints, String key) {
        if (constraints == null) return null;
        Object value = constraints.get(key);
        if (value instanceof Map) {
            Map<?, ?> map = (Map<?, ?>) value;
            value = null;
            for (String k : new String[]{"exact", "ideal", "max", "min"}) {
                if (map.get(k) != null) {
                    value = map.get(k);
                    break;
                }
            }
        }
        if (value instanceof List) {
            List<?> list = (List<?>) value;
            value = list.isEmpty() ? null : list.get(0);
        }
        return value;
    }

    static boolean isExact(@Nullable Map<String, Object> constraints, String key) {
        if (constraints == null) return false;
        Object value = constraints.get(key);
        return value instanceof Map && ((Map<?, ?>) value).get("exact") != null;
    }

    @Nullable
    static Integer intConstraint(@Nullable Map<String, Object> constraints, String key) {
        Object value = constraintValue(constraints, key);
        if (value instanceof Number) return (int) Math.round(((Number) value).doubleValue());
        if (value instanceof String) {
            try {
                return (int) Math.round(Double.parseDouble((String) value));
            } catch (NumberFormatException ignored) {
            }
        }
        return null;
    }

    @Nullable
    static String stringConstraint(@Nullable Map<String, Object> constraints, String key) {
        Object value = constraintValue(constraints, key);
        if (value == null) return null;
        if (value instanceof Number && ((Number) value).doubleValue() == Math.floor(((Number) value).doubleValue())) {
            return String.valueOf(((Number) value).longValue());
        }
        return value.toString();
    }

    private static CameraEnumerator cameraEnumerator(Context context) {
        if (Camera2Enumerator.isSupported(context)) {
            return new Camera2Enumerator(context);
        }
        return new Camera1Enumerator(false);
    }

    public static List<String> enumerateDevices(Context context) {
        List<String> devices = new ArrayList<>();
        Gson gson = new Gson();
        if(ContextCompat.checkSelfPermission(context, android.Manifest.permission.CAMERA) == android.content.pm.PackageManager.PERMISSION_GRANTED){
            CameraEnumerator enumerator = cameraEnumerator(context);
            String[] deviceInfos = enumerator.getDeviceNames();
            for (int i = 0; i < deviceInfos.length; i++) {
                HashMap<String, String> device = new HashMap<>();
                if (enumerator.isFrontFacing(deviceInfos[i])) {
                    device.put("facing", "front");
                } else {
                    device.put("facing", "environment");
                }

                device.put("deviceId", "" + i);
                device.put("groupId", "");
                device.put("label", deviceInfos[i]);
                device.put("kind", "videoinput");
                devices.add(gson.toJson(device));
            }
        }


        HashMap<String, String> audio = new HashMap<>();
        audio.put("deviceId", AUDIO_DEVICE_ID);
        audio.put("groupId", "");
        audio.put("label", AUDIO_LABEL);
        audio.put("kind", "audioinput");
        devices.add(gson.toJson(audio));
        return devices;
    }

    private static MediaConstraints audioSourceConstraints() {
        MediaConstraints audioConstraints = new MediaConstraints();
        audioConstraints.optional.add(new MediaConstraints.KeyValuePair("googNoiseSuppression", "true"));
        audioConstraints.optional.add(new MediaConstraints.KeyValuePair("googEchoCancellation", "true"));
        audioConstraints.optional.add(new MediaConstraints.KeyValuePair("echoCancellation", "true"));
        audioConstraints.optional.add(new MediaConstraints.KeyValuePair("googEchoCancellation2", "true"));
        audioConstraints.optional.add(new MediaConstraints.KeyValuePair("googDAEchoCancellation", "true"));
        return audioConstraints;
    }

    @Nullable
    private static String selectCamera(CameraEnumerator enumerator, @Nullable Map<String, Object> video) {
        String[] deviceNames = enumerator.getDeviceNames();
        if (deviceNames.length == 0) {
            throw new IllegalStateException("NotFoundError: No camera available.");
        }
        String deviceId = stringConstraint(video, "deviceId");
        if (deviceId != null && !deviceId.isEmpty()) {
            for (int i = 0; i < deviceNames.length; i++) {
                if (deviceId.equals(String.valueOf(i)) || deviceId.equals(deviceNames[i])) {
                    return deviceNames[i];
                }
            }
            if (isExact(video, "deviceId")) {
                throw new IllegalStateException("OverconstrainedError: No camera matches deviceId '" + deviceId + "'.");
            }
        }
        String facingMode = stringConstraint(video, "facingMode");
        boolean wantBack = "environment".equals(facingMode);
        for (String name : deviceNames) {
            if (wantBack ? enumerator.isBackFacing(name) : enumerator.isFrontFacing(name)) {
                return name;
            }
        }
        if (facingMode != null && isExact(video, "facingMode")) {
            throw new IllegalStateException("OverconstrainedError: No camera matches facingMode '" + facingMode + "'.");
        }
        return deviceNames[0];
    }

    private static boolean granted(Context context, String permission) {
        return ContextCompat.checkSelfPermission(context, permission) == android.content.pm.PackageManager.PERMISSION_GRANTED;
    }

    private static String errorMessage(Throwable e, String fallbackName) {
        String message = e.getMessage() != null ? e.getMessage() : e.toString();
        return message.matches("^[A-Za-z]+Error: [\\s\\S]*") ? message : fallbackName + ": " + message;
    }

    public static void getUserMedia(Context context, NSCRTCMediaStreamConstraints constraints, GetUserMediaListener listener) {
        NSCRTCPeerConnection.executor.execute(() -> {
            AudioTrack audioTrack = null;
            try {
                if (!constraints.isAudioEnabled && !constraints.isVideoEnabled) {
                    throw new IllegalArgumentException("TypeError: At least one of audio and video must be requested.");
                }
                if ((constraints.isVideoEnabled && !granted(context, Manifest.permission.CAMERA))
                        || (constraints.isAudioEnabled && !granted(context, Manifest.permission.RECORD_AUDIO))) {
                    throw new IllegalStateException("NotAllowedError: Permission denied.");
                }
                PeerConnectionFactory factory = NSCRTCPeerConnection.ensureFactory(context);
                MediaStream localStream = factory.createLocalMediaStream(NSCUtils.getUUID());

                CameraEnumerator enumerator = null;
                String selectedDevice = null;
                if (constraints.isVideoEnabled) {
                    enumerator = cameraEnumerator(context);
                    selectedDevice = selectCamera(enumerator, constraints.videoConstraints);
                }

                if (constraints.isAudioEnabled) {
                    AudioSource audioSource = factory.createAudioSource(audioSourceConstraints());
                    audioTrack = factory.createAudioTrack(NSCUtils.getUUID(), audioSource);
                    Object volume = constraints.audioConstraints != null ? constraints.audioConstraints.get("volume") : null;
                    if (volume instanceof Number) {
                        audioTrack.setVolume(((Number) volume).doubleValue());
                    }
                    NSCRTCMediaStreamTrack.labels.put(audioTrack, AUDIO_LABEL);
                    new NSCRTCMediaSource(factory, audioSource, null, null).attach(audioTrack, true);
                    localStream.addTrack(audioTrack);
                }

                if (constraints.isVideoEnabled) {
                    Map<String, Object> video = constraints.videoConstraints;
                    Integer width = intConstraint(video, "width");
                    Integer height = intConstraint(video, "height");
                    Integer frameRate = intConstraint(video, "frameRate");
                    int w = width != null && width > 0 ? width : DEFAULT_WIDTH;
                    int h = height != null && height > 0 ? height : DEFAULT_HEIGHT;
                    int f = frameRate != null && frameRate > 0 ? frameRate : DEFAULT_FPS;

                    CameraVideoCapturer capturer = enumerator.createCapturer(selectedDevice, null);
                    if (capturer == null) {
                        throw new IllegalStateException("NotReadableError: Could not open camera '" + selectedDevice + "'.");
                    }
                    VideoSource videoSource = factory.createVideoSource(false);
                    String videoTrackId = NSCUtils.getUUID();
                    VideoTrack videoTrack = factory.createVideoTrack(videoTrackId, videoSource);

                    SurfaceTextureHelper helper = SurfaceTextureHelper.create(Thread.currentThread().getName(), NSCWebRTCEglUtils.getRootEglBaseContext());
                    capturer.initialize(helper, context, videoSource.getCapturerObserver());

                    List<Size> sizeList = new ArrayList<>();
                    List<CameraEnumerationAndroid.CaptureFormat.FramerateRange> fpsRange = new ArrayList<>();
                    List<CameraEnumerationAndroid.CaptureFormat> formatList = enumerator.getSupportedFormats(selectedDevice);
                    if (formatList != null) {
                        for (CameraEnumerationAndroid.CaptureFormat format : formatList) {
                            sizeList.add(new Size(format.width, format.height));
                            fpsRange.add(new CameraEnumerationAndroid.CaptureFormat.FramerateRange(format.framerate.min, format.framerate.max));
                        }
                    }
                    int captureWidth = w;
                    int captureHeight = h;
                    int captureFps = f;
                    if (!sizeList.isEmpty()) {
                        Size closestSize = CameraEnumerationAndroid.getClosestSupportedSize(sizeList, w, h);
                        captureWidth = closestSize.width;
                        captureHeight = closestSize.height;
                    }
                    if (!fpsRange.isEmpty()) {
                        // Ranges are in fps * 1000.
                        int max = CameraEnumerationAndroid.getClosestSupportedFramerateRange(fpsRange, f).max;
                        captureFps = max > 1000 ? Math.min(f, max / 1000) : Math.min(f, max);
                    }
                    capturer.startCapture(captureWidth, captureHeight, captureFps);

                    NSCCapturer nscCapturer = new NSCCapturer(capturer, enumerator.isBackFacing(selectedDevice) ? "environment" : "user");
                    nscCapturer.track = videoTrack;
                    nscCapturer.surfaceTextureHelper = helper;
                    nscCapturer.setWidth(captureWidth);
                    nscCapturer.setHeight(captureHeight);
                    nscCapturer.setFrameRate(captureFps);
                    nscCapturer.setAspectRatio(captureHeight > 0 ? captureWidth / captureHeight : 0);
                    capturerMap.put(capturer.toString(), capturer);
                    videoTrackcapturerMap.put(videoTrackId, nscCapturer);
                    new NSCRTCMediaSource(factory, videoSource, nscCapturer, () -> {
                        videoTrackcapturerMap.remove(videoTrackId);
                        nscCapturer.release();
                    }).attach(videoTrack, true);
                    NSCRTCMediaStreamTrack.labels.put(videoTrack, selectedDevice);
                    localStream.addTrack(videoTrack);
                }

                NSCRTCMediaStream nscMediaStream = new NSCRTCMediaStream(localStream);
                MAIN.post(() -> listener.onSuccess(nscMediaStream));
            } catch (Throwable e) {
                if (audioTrack != null) audioTrack.setEnabled(false);
                String message = errorMessage(e, "NotReadableError");
                MAIN.post(() -> listener.onError(message));
            }
        });
    }

    public static void getDisplayMedia(Context context, NSCRTCMediaStreamConstraints constraints, GetUserMediaListener listener) {
        if (!(context instanceof Activity)) {
            MAIN.post(() -> listener.onError("InvalidStateError: getDisplayMedia needs a foreground Activity."));
            return;
        }
        MediaProjectionManager manager = (MediaProjectionManager) context.getSystemService(Context.MEDIA_PROJECTION_SERVICE);
        if (manager == null) {
            MAIN.post(() -> listener.onError("NotSupportedError: Screen capture is not available."));
            return;
        }
        NSCRTCApplicationHelper.getInstance().onResult(WEBRTC_SCREEN_PERMISSIONS_REQUEST_CODE, new NSCRTCApplicationHelper.Callback() {
            @Override
            public void onPermissionResult(int requestCode, @NonNull String[] permissions, @NonNull int[] grantResults) {
            }

            @Override
            public void onResult(int requestCode, int resultCode, @Nullable Intent data) {
                if (resultCode != Activity.RESULT_OK || data == null) {
                    MAIN.post(() -> listener.onError("NotAllowedError: Screen capture was denied."));
                    return;
                }
                NSCRTCPeerConnection.executor.execute(() -> {
                    try {
                        PeerConnectionFactory factory = NSCRTCPeerConnection.ensureFactory(context);
                        MediaStream localStream = factory.createLocalMediaStream(NSCUtils.getUUID());
                        DisplayMetrics metrics = context.getResources().getDisplayMetrics();
                        Map<String, Object> video = constraints.videoConstraints;
                        Integer width = intConstraint(video, "width");
                        Integer height = intConstraint(video, "height");
                        Integer frameRate = intConstraint(video, "frameRate");
                        int w = width != null && width > 0 ? width : metrics.widthPixels;
                        int h = height != null && height > 0 ? height : metrics.heightPixels;
                        int f = frameRate != null && frameRate > 0 ? frameRate : 30;

                        VideoSource videoSource = factory.createVideoSource(true);
                        ScreenCapturerAndroid capturer = new ScreenCapturerAndroid(data, new MediaProjection.Callback() {
                            @Override
                            public void onStop() {
                                super.onStop();
                            }
                        });
                        SurfaceTextureHelper helper = SurfaceTextureHelper.create(Thread.currentThread().getName(), NSCWebRTCEglUtils.getRootEglBaseContext());
                        capturer.initialize(helper, context, videoSource.getCapturerObserver());
                        capturer.startCapture(w, h, f);
                        VideoTrack videoTrack = factory.createVideoTrack(NSCUtils.getUUID(), videoSource);
                        new NSCRTCMediaSource(factory, videoSource, null, () -> {
                            capturer.stopCapture();
                            capturer.dispose();
                            helper.dispose();
                        }).attach(videoTrack, true);
                        NSCRTCMediaStreamTrack.labels.put(videoTrack, "Screen");
                        localStream.addTrack(videoTrack);

                        if (constraints.isAudioEnabled) {
                            AudioSource audioSource = factory.createAudioSource(audioSourceConstraints());
                            AudioTrack audioTrack = factory.createAudioTrack(NSCUtils.getUUID(), audioSource);
                            NSCRTCMediaStreamTrack.labels.put(audioTrack, AUDIO_LABEL);
                            new NSCRTCMediaSource(factory, audioSource, null, null).attach(audioTrack, true);
                            localStream.addTrack(audioTrack);
                        }

                        NSCRTCMediaStream nscMediaStream = new NSCRTCMediaStream(localStream);
                        MAIN.post(() -> listener.onSuccess(nscMediaStream));
                    } catch (Throwable e) {
                        String message = errorMessage(e, "NotReadableError");
                        MAIN.post(() -> listener.onError(message));
                    }
                });
            }
        });
        ((Activity) context).startActivityForResult(manager.createScreenCaptureIntent(), WEBRTC_SCREEN_PERMISSIONS_REQUEST_CODE);
    }
}
