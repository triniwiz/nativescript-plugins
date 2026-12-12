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
    
    public init(rtpReceiver: RTCRtpReceiver ) {
        self._rtpReceiver = rtpReceiver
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
