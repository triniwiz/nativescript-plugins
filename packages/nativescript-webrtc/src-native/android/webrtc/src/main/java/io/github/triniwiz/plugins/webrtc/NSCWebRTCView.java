package io.github.triniwiz.plugins.webrtc;

import android.content.Context;
import android.util.AttributeSet;
import android.view.Gravity;
import android.widget.FrameLayout;

import org.webrtc.MediaStream;
import org.webrtc.MediaStreamTrack;
import org.webrtc.RendererCommon;
import org.webrtc.SurfaceViewRenderer;
import org.webrtc.VideoTrack;

/**
 * Created by Osei Fortune on 8/15/18
 */
public class NSCWebRTCView extends FrameLayout {
    private final SurfaceViewRenderer renderer;
    private MediaStreamTrack track;
    private MediaStream mediaStream;

    public NSCWebRTCView(Context context, AttributeSet attrs) {
        super(context, attrs);
        renderer = new SurfaceViewRenderer(context);
        renderer.init(NSCWebRTCEglUtils.getRootEglBaseContext(), null);
        renderer.setEnableHardwareScaler(true);
        addView(renderer);
        setScaling(Scaling.FIT);
    }

    public static enum Scaling {
        FIT,
        FILL,
        NONE
    }

    public void setScaling(Scaling scaling) {
        switch (scaling) {
            case FIT:
                renderer.setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FIT);
                break;
            case FILL:
                renderer.setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FILL);
                break;
            default:
                renderer.setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_BALANCED);
                break;
        }
        int size = scaling == Scaling.FIT ? LayoutParams.WRAP_CONTENT : LayoutParams.MATCH_PARENT;
        renderer.setLayoutParams(new LayoutParams(size, size, Gravity.CENTER));
    }

    public SurfaceViewRenderer getRenderer() {
        return renderer;
    }

    public void setMirror(boolean mirror) {
        renderer.setMirror(mirror);
    }

    private void detach() {
        if (track instanceof VideoTrack && !track.isDisposed()) {
            ((VideoTrack) track).removeSink(renderer);
        }
        track = null;
    }

    private void attach(VideoTrack videoTrack) {
        detach();
        track = videoTrack;
        videoTrack.addSink(renderer);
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
        renderer.clearImage();
    }
}
