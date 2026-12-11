//
//  NSCRTCRtpSender.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCRtpSender)
@objcMembers public class NSCRTCRtpSender: NSObject {
    private var _sender: RTCRtpSender
    
    public init(sender:RTCRtpSender) {
        _sender = sender
    }
    
    public var sender:RTCRtpSender {
        get{
            return _sender
        }
    }
    
    public var dtmf: NSCRTCDTMFSender? {
        get {
            if(_sender.dtmfSender != nil){
                return NSCRTCDTMFSender(sender: _sender.dtmfSender!)
            }
            return nil
        }
    }
    
    public var id: String {
        get{
            return _sender.senderId
        }
    }
    
    public func dispose() {
        
    }
    
    public var track: NSCRTCMediaStreamTrack? {
        get {
            if(sender.track != nil){
                return NSCRTCMediaStreamTrack(track: _sender.track!)
            }
            return nil
        }
    }
    
    public var parameters: NSCRTCRtpParameters {
        get {
            return NSCRTCRtpParameters(parameters: _sender.parameters)
        }
    }
    
    public func replaceTrack(track: NSCRTCMediaStreamTrack) {
        _sender.track = track.mediaStreamTrack
    }
}
