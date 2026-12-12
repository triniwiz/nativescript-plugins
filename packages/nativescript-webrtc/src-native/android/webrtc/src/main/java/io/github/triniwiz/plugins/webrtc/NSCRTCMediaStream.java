package io.github.triniwiz.plugins.webrtc;

import org.webrtc.AudioTrack;
import org.webrtc.MediaStream;
import org.webrtc.VideoTrack;

import java.util.ArrayList;
import java.util.List;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCMediaStream {
    private MediaStream stream;

    public NSCRTCMediaStream() {
        stream = new MediaStream(NSCUtils.getLongUUID());
    }

    public NSCRTCMediaStream(long trackId) {
        stream = new MediaStream(trackId);
    }

    NSCRTCMediaStream(MediaStream mediaStream) {
        stream = mediaStream;
    }

    public String getId() {
        return stream.getId();
    }

    public List<NSCRTCVideoTrack> getVideoTracks() {
        List<VideoTrack> tracks = stream.videoTracks;
        List<NSCRTCVideoTrack> nscVideoTracks = new ArrayList<>();
        for (VideoTrack track : tracks) {
            nscVideoTracks.add(new NSCRTCVideoTrack(track));
        }
        return nscVideoTracks;
    }

    public List<NSCRTCAudioTrack> getAudioTracks() {
        List<AudioTrack> tracks = stream.audioTracks;
        List<NSCRTCAudioTrack> nscAudioTracks = new ArrayList<>();
        for (AudioTrack track : tracks) {
            nscAudioTracks.add(new NSCRTCAudioTrack(track));
        }
        return nscAudioTracks;
    }

    public List<NSCRTCMediaStreamTrack> getTracks(){
        List<NSCRTCMediaStreamTrack> tracks = new ArrayList<>();
        for(AudioTrack track: stream.audioTracks){
            tracks.add(NSCRTCMediaStreamTrack.wrap(track));
        }
        for (VideoTrack track: stream.videoTracks){
            tracks.add(NSCRTCMediaStreamTrack.wrap(track));
        }
        return tracks;
    }
    public void addTrack(NSCRTCVideoTrack track) {
        stream.addTrack(track.videoTrack);
    }

    public void addTrack(NSCRTCAudioTrack track) {
        stream.addTrack(track.audioTrack);
    }


    public void removeTrack(NSCRTCVideoTrack track) {
        stream.removeTrack(track.videoTrack);
    }

    public void removeTrack(NSCRTCAudioTrack track) {
        stream.removeTrack(track.audioTrack);
    }

    public MediaStream getStream() {
        return stream;
    }
}
