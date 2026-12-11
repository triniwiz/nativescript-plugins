//
//  NSCRTCDataChannelEvent.swift
//  WebRTC
//
//  Created by Osei Fortune on 1/23/19.
//  Copyright © 2019 Osei Fortune. All rights reserved.
//

import Foundation
import WebRTC

@objc(NSCRTCDataChannelEvent)
@objcMembers public class NSCRTCDataChannelEvent: NSObject {
    public var _channel:NSCRTCDataChannel
    
    public init(channel: NSCRTCDataChannel) {
        _channel = channel;
    }
    
    public var channel: NSCRTCDataChannel {
        get {
            return _channel
        }
    }
}
