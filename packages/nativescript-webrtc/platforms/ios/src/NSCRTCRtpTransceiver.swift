//
//  NSCRTCRtpTransceiver.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCRtpTransceiver)
@objcMembers public class NSCRTCRtpTransceiver: NSObject{
    private var _rtpTransceiver: RTCRtpTransceiver
    
    
    public init(rtpTransceiver: RTCRtpTransceiver) {
        _rtpTransceiver = rtpTransceiver
    }
    
    
    public var rtpTransceiver: RTCRtpTransceiver {
        get {
            return _rtpTransceiver
        }
    }
    
    public var direction: NSCRTCRtpTransceiverDirection {
        get{
            return NSCRTCRtpTransceiverDirection.init(direction: _rtpTransceiver.direction)
        }
        set{
            var error: NSError?
            _rtpTransceiver.setDirection(newValue.rtcValue, error: &error)
            if let error = error {
                NSLog("NSCRTCRtpTransceiver: failed to set direction: %@", error.localizedDescription)
            }
        }
    }
    
    
  public var currentDirection: NSCRTCRtpTransceiverDirection {
        get{
            var direction = RTCRtpTransceiverDirection.inactive
            if(!_rtpTransceiver.currentDirection(&direction)){
                return .NONE
            }
            return NSCRTCRtpTransceiverDirection(direction: direction)
        }
    }
    
    public var mid:  String {
        get{
            return _rtpTransceiver.mid
        }
    }
    
    public var receiver:  NSCRTCRtpReceiver {
        get{
            return NSCRTCRtpReceiver(rtpReceiver: _rtpTransceiver.receiver)
        }
    }
    
    public var sender: NSCRTCRtpSender {
        get{
            return NSCRTCRtpSender(sender: _rtpTransceiver.sender)
        }
    }
    
    
    public var stopped:  Bool {
        get{
            return _rtpTransceiver.isStopped
        }
    }
    
    
    public func stop() {
        _rtpTransceiver.stopInternal()
    }
}
