//
//  NSCRTCTrackEvent.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCTrackEvent)
@objcMembers public class NSCRTCTrackEvent: NSObject {
    private var _receiver: NSCRTCRtpReceiver
    private var _streams: Array<NSCRTCMediaStream>?
    private var _mediaTrack: NSCRTCMediaStreamTrack?
    private var _transceiver: NSCRTCRtpTransceiver?
    
    public init(receiver: NSCRTCRtpReceiver, streams: Array<NSCRTCMediaStream>?, mediaTrack: NSCRTCMediaStreamTrack?, transceiver: NSCRTCRtpTransceiver?) {
        self._receiver = receiver
        self._streams = streams
        self._mediaTrack = mediaTrack
        self._transceiver = transceiver
    }
    
    
    public var mediaTrack: NSCRTCMediaStreamTrack?{
        get {
            return _mediaTrack
        }
    }
    
    public var receiver: NSCRTCRtpReceiver {
        get{
            return _receiver
        }
    }
    
    public var transceiver: NSCRTCRtpTransceiver? {
        get{
            return _transceiver
        }
    }
    
   
    public var streams:Array<NSCRTCMediaStream>? {
        get{
            return _streams
        }
    }
}
