//
//  NSCRTCMediaStream.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCMediaStream)
@objcMembers public class NSCRTCMediaStream: NSObject {
    
    private var _mediaStream: RTCMediaStream
    
    public init(mediaStream: RTCMediaStream) {
        _mediaStream = mediaStream
    }
    
    public var getId: String{
        return self._mediaStream.streamId
    }
    
    public var id: String{
        return self._mediaStream.streamId
    }
    
    public var videoTracks: Array<NSCRTCVideoTrack> {
        let tracks: Array<RTCVideoTrack> = self._mediaStream.videoTracks;
        var nscVideoTracks: Array<NSCRTCVideoTrack> = []
        for track in tracks {
            nscVideoTracks.append(NSCRTCVideoTrack(track));
        }
        return nscVideoTracks;
    }
    
    public var audioTracks: Array<NSCRTCAudioTrack> {
        let tracks: Array<RTCAudioTrack> = self._mediaStream.audioTracks
        var nscAudioTracks: Array<NSCRTCAudioTrack> = []
        for track in tracks {
            nscAudioTracks.append(NSCRTCAudioTrack(track));
        }
        return nscAudioTracks;
    }
    
    public var tracks: Array<NSCRTCMediaStreamTrack> {
        var tracks:[NSCRTCMediaStreamTrack] = []
        for track in _mediaStream.audioTracks {
            tracks.append(NSCRTCMediaStreamTrack(track: track))
        }
        
        for track in _mediaStream.videoTracks {
            tracks.append(NSCRTCMediaStreamTrack(track: track))
        }
        
        return tracks;
    }
    
    
    
    public func addTrack(withVideo track: NSCRTCVideoTrack) {
        self._mediaStream.addVideoTrack(track.videoTrack)
    }
    
    
    public func addTrack(withAudio track: NSCRTCAudioTrack) {
        self._mediaStream.addAudioTrack(track.audioTrack)
    }
    
    
    public func removeTrack(withVideo track: NSCRTCVideoTrack) {
        self._mediaStream.removeVideoTrack(track.videoTrack)
    }
    
    
    public func removeTrack(withAudio track: NSCRTCAudioTrack) {
        self._mediaStream.removeAudioTrack(track.audioTrack)
    }
    
    public var stream: RTCMediaStream {
        return self._mediaStream
    }
}
