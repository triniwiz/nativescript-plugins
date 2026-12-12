package io.github.triniwiz.plugins.webrtc;

import android.content.Context;
import android.util.AttributeSet;

import org.webrtc.MediaStream;
import org.webrtc.MediaStreamTrack;
import org.webrtc.RendererCommon;
import org.webrtc.SurfaceViewRenderer;
import org.webrtc.VideoTrack;

/**
 * Created by Osei Fortune on 8/15/18
 */
public class NSCWebRTCView extends SurfaceViewRenderer {
    private MediaStreamTrack track;
    private MediaStream mediaStream;

    public NSCWebRTCView(Context context, AttributeSet attrs) {
        super(context, attrs);
        initialize();
    }

    public static enum Scaling {
        FIT,
        FILL,
        NONE
    }

    public void setScaling(Scaling scaling) {
        switch (scaling) {
            case FIT:
                setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FIT);
                break;
            case FILL:
                setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FILL);
                break;
            default:
                setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_BALANCED);
                break;
        }
    }

    private void initialize() {
        init(NSCWebRTCEglUtils.getRootEglBaseContext(), null);
        setEnableHardwareScaler(true);
    }

    @Override
    public void setMirror(boolean mirror) {
        super.setMirror(mirror);
    }

    private void detach() {
        if (track instanceof VideoTrack && !track.isDisposed()) {
            ((VideoTrack) track).removeSink(this);
        }
        track = null;
    }

    private void attach(VideoTrack videoTrack) {
        detach();
        track = videoTrack;
        videoTrack.addSink(this);
    }

    public void setVideoTrack(VideoTrack track) {
        attach(track);
    }

    public void setSrcObject(NSCRTCMediaStream stream) {
        setSrcObject(stream.getStream());
    }

    public void setSrcObject(MediaStream stream) {
        mediaStream = stream;
        if (mediaStream.videoTracks.size() > 0) {
            attach(mediaStream.videoTracks.get(0));
        }
    }

    public void setSrcObject(NSCRTCMediaStreamTrack track) {
        setSrcObject(track.getMediaStreamTrack());
    }

    public void setSrcObject(MediaStreamTrack track) {
        if (!(track instanceof VideoTrack)) return;
        attach((VideoTrack) track);
    }

    public void clearSrcObject() {
        detach();
        mediaStream = null;
        clearImage();
    }
}
