//
//  NSCRTCAudioTrack.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCAudioTrack)
@objcMembers public class NSCRTCAudioTrack: NSCRTCMediaStreamTrack {
    private var _audioTrack: RTCAudioTrack
    public init(_ track: RTCAudioTrack) {
        _audioTrack = track
        super.init(track: track)
    }
    
    public var volume: Double{
        set{
            _audioTrack.source.volume = newValue
        }
        get {
           return _audioTrack.source.volume
        }
    }
    
    public var audioTrack: RTCAudioTrack {
        get{
            return _audioTrack
        }
    }
    
    public func applyConstraints(constraints: NSCRTCMediaTrackConstraints, listener: @escaping (_ error : String?) -> ()) {
        listener(nil)
    }
}
