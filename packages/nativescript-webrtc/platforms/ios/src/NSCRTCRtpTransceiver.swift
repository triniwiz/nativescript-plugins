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
    
    public var mid:  String? {
        get{
            // nil before negotiation even though the header declares it nonnull.
            let mid: String? = _rtpTransceiver.mid
            if let mid = mid, !mid.isEmpty {
                return mid
            }
            return nil
        }
    }

    public var kind: String {
        return _rtpTransceiver.mediaType == .video ? "video" : "audio"
    }

    // Returns an error ("<DOMException name>: <message>") or nil.
    public func updateDirection(_ direction: String) -> String? {
        let value: RTCRtpTransceiverDirection
        switch direction {
        case "sendrecv":
            value = .sendRecv
        case "sendonly":
            value = .sendOnly
        case "recvonly":
            value = .recvOnly
        case "inactive":
            value = .inactive
        default:
            return "TypeError: invalid direction '\(direction)'"
        }
        if _rtpTransceiver.isStopped {
            return "InvalidStateError: the transceiver is stopped"
        }
        var error: NSError?
        _rtpTransceiver.setDirection(value, error: &error)
        if let error = error {
            return NSCUtils.domError(error, fallback: "InvalidStateError")
        }
        return nil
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
