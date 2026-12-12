//
//  NSCRTCMediaStreamTrack.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCMediaStreamTrack)
@objcMembers public class NSCRTCMediaStreamTrack: NSObject {
    private var _mediaStreamTrack: RTCMediaStreamTrack
    
    private var _settings: NSCRTCMediaTrackSettings
    
    @nonobjc public init(track: RTCMediaStreamTrack){
        self._mediaStreamTrack = track
        self._settings = NSCRTCMediaTrackSettings(id: track.trackId, type: track.kind)
    }

    static var labels: [String: String] = [:]
    static var endedTracks = Set<String>()

    static func wrap(_ track: RTCMediaStreamTrack?) -> NSCRTCMediaStreamTrack? {
        guard let track = track else {
            return nil
        }
        if let video = track as? RTCVideoTrack {
            return NSCRTCVideoTrack(video)
        }
        if let audio = track as? RTCAudioTrack {
            return NSCRTCAudioTrack(audio)
        }
        return NSCRTCMediaStreamTrack(track: track)
    }
    
    public var id: String {
        get{
            return (_mediaStreamTrack ).trackId
        }
    }
    
    public var enabled: Bool {
        get{
            return (_mediaStreamTrack ).isEnabled
        }
        set{
            (_mediaStreamTrack ).isEnabled = newValue
        }
    }
    
    public var kind: String {
        get {
            return (_mediaStreamTrack ).kind
        }
    }
    
    public var label: String {
        return NSCRTCMediaStreamTrack.labels[_mediaStreamTrack.trackId] ?? ""
    }

    public var mute: Bool {
        get{
            return !(_mediaStreamTrack ).isEnabled
        }
    }
    
    public func dispose() {
        
    }
    
    // Clones share the capturer; a capture stops with the last track mapped to it.
    public func clone() -> NSCRTCMediaStreamTrack? {
        let id = UUID().uuidString
        let factory = NSCRTCPeerConnection.factory
        let copy: RTCMediaStreamTrack
        if let video = _mediaStreamTrack as? RTCVideoTrack {
            copy = factory.videoTrack(with: video.source, trackId: id)
        } else if let audio = _mediaStreamTrack as? RTCAudioTrack {
            copy = factory.audioTrack(with: audio.source, trackId: id)
        } else {
            return nil
        }
        let source = _mediaStreamTrack.trackId
        copy.isEnabled = _mediaStreamTrack.isEnabled
        if let label = NSCRTCMediaStreamTrack.labels[source] {
            NSCRTCMediaStreamTrack.labels[id] = label
        }
        if readyState == "ended" {
            copy.isEnabled = false
            NSCRTCMediaStreamTrack.endedTracks.insert(id)
        } else if let capturer = NSCRTCMediaDevices.videoTrackcapturerMap[source] {
            NSCRTCMediaDevices.videoTrackcapturerMap[id] = capturer
        }
        return NSCRTCMediaStreamTrack.wrap(copy)
    }

    public func stop(){
        let id = _mediaStreamTrack.trackId
        _mediaStreamTrack.isEnabled = false
        NSCRTCMediaStreamTrack.endedTracks.insert(id)
        if let capturer = NSCRTCMediaDevices.videoTrackcapturerMap.removeValue(forKey: id) {
            if NSCRTCMediaDevices.videoTrackcapturerMap.values.contains(where: { $0 === capturer }) {
                return
            }
            if capturer.screenSharing {
                if #available(iOS 11.0, *) {
                    NSCRTCMediaDevices.stopDisplayMedia()
                }
            } else {
                capturer.capturer?.stopCapture()
            }
        }
    }
    
    public var  readyState: String {
        get {
            if NSCRTCMediaStreamTrack.endedTracks.contains(_mediaStreamTrack.trackId) {
                return "ended"
            }
            switch ((_mediaStreamTrack ).readyState) {
            case .live:
                return "live"
            default:
                return "ended"
            }
        }
    }
    
    public var mediaStreamTrack: RTCMediaStreamTrack {
        get {
            return (_mediaStreamTrack )
        }
    }
    
    public var settings: NSCRTCMediaTrackSettings {
        get {
            return (_settings)
        }
    }
}
