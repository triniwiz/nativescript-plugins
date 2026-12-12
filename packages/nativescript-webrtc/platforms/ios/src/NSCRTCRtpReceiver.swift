//
//  NSCRTCRtpReceiver.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC
@objc(NSCRTCRtpReceiver)
@objcMembers public class NSCRTCRtpReceiver: NSObject {
    private var _rtpReceiver: RTCRtpReceiver
    weak var connection: RTCPeerConnection?
    
    public init(rtpReceiver: RTCRtpReceiver ) {
        self._rtpReceiver = rtpReceiver
    }

    @nonobjc init(rtpReceiver: RTCRtpReceiver, connection: RTCPeerConnection) {
        self._rtpReceiver = rtpReceiver
        self.connection = connection
    }

    public func getStats(listener: @escaping (String) -> Void) {
        guard let connection = connection else {
            listener("[]")
            return
        }
        connection.statistics(for: _rtpReceiver, completionHandler: NSCUtils.statsListener(listener))
    }

    public static func capabilities(kind: String) -> String? {
        guard let kind = NSCUtils.mediaKind(kind) else {
            return nil
        }
        return NSCUtils.capabilitiesJSON(NSCRTCPeerConnection.factory.rtpReceiverCapabilities(forKind: kind))
    }
    
    
    
    public var rtpReceiver:RTCRtpReceiver {
        get{
            return _rtpReceiver
        }
    }

    public var id: String {
        return _rtpReceiver.receiverId
    }

    public var track: NSCRTCMediaStreamTrack? {
        return NSCRTCMediaStreamTrack.wrap(_rtpReceiver.track)
    }

    public var parameters: NSCRTCRtpParameters {
        return NSCRTCRtpParameters(parameters: _rtpReceiver.parameters)
    }
}
