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
    weak var connection: RTCPeerConnection?
    
    public init(sender:RTCRtpSender) {
        _sender = sender
    }

    @nonobjc init(sender: RTCRtpSender, connection: RTCPeerConnection) {
        _sender = sender
        self.connection = connection
    }

    public func getStats(listener: @escaping (String) -> Void) {
        guard let connection = connection else {
            listener("[]")
            return
        }
        connection.statistics(for: _sender, completionHandler: NSCUtils.statsListener(listener))
    }

    public static func capabilities(kind: String) -> String? {
        guard let kind = NSCUtils.mediaKind(kind) else {
            return nil
        }
        return NSCUtils.capabilitiesJSON(NSCRTCPeerConnection.factory.rtpSenderCapabilities(forKind: kind))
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
            return NSCRTCMediaStreamTrack.wrap(_sender.track)
        }
    }
    
    public var parameters: NSCRTCRtpParameters {
        get {
            return NSCRTCRtpParameters(parameters: _sender.parameters)
        }
    }

    // RTCRtpSender only logs a rejected update, so read the encodings back to detect one.
    public func setParameters(parameters: NSCRTCRtpParameters) -> Bool {
        let wanted = parameters.parameters.encodings
        _sender.parameters = parameters.parameters
        let applied = _sender.parameters.encodings
        if applied.count != wanted.count {
            return false
        }
        for (a, b) in zip(applied, wanted) {
            if a.isActive != b.isActive || a.maxBitrateBps != b.maxBitrateBps || a.maxFramerate != b.maxFramerate || a.scaleResolutionDownBy != b.scaleResolutionDownBy {
                return false
            }
        }
        return true
    }
    
    public func replaceTrack(track: NSCRTCMediaStreamTrack?) {
        _sender.track = track?.mediaStreamTrack
    }
}
