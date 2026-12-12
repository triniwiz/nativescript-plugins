package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import org.webrtc.AudioSource;
import org.webrtc.MediaSource;
import org.webrtc.MediaStreamTrack;
import org.webrtc.PeerConnectionFactory;
import org.webrtc.VideoSource;

import java.util.Collections;
import java.util.Map;
import java.util.WeakHashMap;

/** Shared by a track and its clones; the capture stops with the last live track. */
final class NSCRTCMediaSource {
    // Keyed by the Java track object: a loopback remote track shares the local track's id.
    private static final Map<MediaStreamTrack, NSCRTCMediaSource> sources = Collections.synchronizedMap(new WeakHashMap<>());

    private final PeerConnectionFactory factory;
    private final MediaSource source;
    @Nullable
    private final NSCRTCMediaDevices.NSCCapturer capturer;
    @Nullable
    private Runnable teardown;
    private int users;

    NSCRTCMediaSource(PeerConnectionFactory factory, MediaSource source, @Nullable NSCRTCMediaDevices.NSCCapturer capturer, @Nullable Runnable teardown) {
        this.factory = factory;
        this.source = source;
        this.capturer = capturer;
        this.teardown = teardown;
    }

    @Nullable
    static NSCRTCMediaSource of(MediaStreamTrack track) {
        return sources.get(track);
    }

    void attach(MediaStreamTrack track, boolean live) {
        if (live) {
            synchronized (this) {
                users++;
            }
        }
        sources.put(track, this);
    }

    void release() {
        Runnable task;
        synchronized (this) {
            if (users == 0 || --users > 0) return;
            task = teardown;
            teardown = null;
        }
        if (task != null) NSCRTCPeerConnection.executor.execute(task);
    }

    @Nullable
    synchronized NSCRTCMediaDevices.NSCCapturer liveCapturer() {
        return users > 0 ? capturer : null;
    }

    MediaStreamTrack createTrack(String id) {
        if (source instanceof VideoSource) return factory.createVideoTrack(id, (VideoSource) source);
        return factory.createAudioTrack(id, (AudioSource) source);
    }
}
